//! `zt-digest bridge`: the port of `scripts/book-digest/bridge-compiler.ps1`. It plans, checks,
//! publishes, and explicitly applies report-first cross-book Bridges. Every step prints compact
//! JSON last. Plan, precheck, report, and preview never edit Cards.
//!
//!   plan      shares one fenced tree corpus and D7 index across batch entries, then freezes
//!             each book's candidates in plans/<plan_id>/plan.json and writes one job per twelve sources.
//!   precheck  checks judge answers (<Work>\out\<Job>.json) against the frozen plan (BR1-BR9)
//!   lookup    reads bounded Card evidence from the active frozen plan
//!   bundle-project  writes compact worker packets and shared dictionaries to a separate output directory
//!   report    publishes reports/<report_id>/proposals.json and selects it through current.json.
//!   apply     with -ReportId and -Accept / -AcceptEarlier: previews the accepted proposals;
//!             with -Apply also writes them (guarded edits, journal in state.json) and verifies
//!
//! One process holds one `zt mcp` for its reads and writes; above 40 calls, up to six threads
//! read 40-call chunks at once, each on its own `zt mcp`. zt-check runs in-process. Job files name
//! their self-check as `zt-digest bridge -Step precheck …` (no pwsh). The instruction file
//! dsh-bridge-instructions.zh.md is copied from ZT_DIGEST_SCRIPTS (the forwarder sets it) or from
//! the scripts\book-digest folder of the repository this binary was built from.

mod answer;
mod apply;
pub(crate) use apply::{keep_bridge_lines, without_bridge_lines};
use crate::canon;
mod report;
#[cfg(test)]
use report::write_immutable_json;
pub(crate) use report::{publication_counts, read_publication_journal};

use crate::args::Args;
use crate::audit::{self, book_of::{self, BookIndex}};
use crate::card::relatedness::{CompactRelatedness, CompactRelatednessBuilder, CompactScratch};
use crate::check::Check;
use crate::ps::{self, ps_array, ps_count, ps_items, s, truthy};
use crate::util;
use crate::zt::Zt;
use aho_corasick::AhoCorasick;
use anyhow::{Context, Result, bail};
use canon::{is_refusal, ordinal_cmp, refuse};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use zt_check::{core::Limits, text::TitleContext};
use zt_check::mcp::{reply_error, reply_json};

const PARAMS: [&str; 22] = ["Step", "Staging", "CitationKey", "Work", "Profile", "MaxSources", "Candidates", "Books", "Job", "ReportId", "Accept", "AcceptEarlier", "Report", "At", "BatchFile", "SourceBooks", "Jobs", "Source", "Addresses", "MaxBytes", "Spec", "OutDir"];
const READ_TOOLS: [&str; 5] = ["list_trees", "get_tree", "get_cards", "get_card", "export_corpus"];
const CORPUS_MAX_ROWS: usize = 4096;
const CORPUS_MAX_BYTES: usize = 8_388_608;
const JOB_PROMPT: &str = "按任务文件完成桥接判断，运行 SELF-CHECK，只回复一行 JSON。";
const PROJECTION_HEADER: &str = "Projection: bridge-compact-v2";
const BUNDLE_PROJECTION: &str = "bridge-compact-v3";
const DEFAULT_CHUNK_BYTES: usize = 43_000;
const DEFAULT_LOOKUP_BYTES: usize = 12_000;
const CANDIDATE_FIELDS: [&str; 5] = ["workspace", "book", "type", "form", "facet"];
const CANDIDATE_DIGEST_BYTES: usize = 850;
const CHUNK: usize = 40;
const WORKERS: usize = 6;
/// The most current candidates one projection of a selected report returns (§12.2, D293).
const PROJECT_MAX: usize = 20;
const PLAN_CACHE_ENTRIES: usize = 16;
const PLAN_CACHE_BYTES: usize = 64 * 1024 * 1024;

struct CachedPlan {
    path: PathBuf,
    sha256: String,
    bytes: usize,
    value: Arc<Value>,
}

static PLAN_CACHE: Mutex<VecDeque<CachedPlan>> = Mutex::new(VecDeque::new());

struct StagedPlan {
    file: tempfile::NamedTempFile,
    id: String,
    renewed: bool,
    sha256: String,
}

static WS_NEWLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\r?\n\s*").unwrap());
static JOB_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^br-[0-9]{3}$").unwrap());
static TERM_ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*\|\s*([^|]+)\|").unwrap());
static TERM_RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[-: ]+$").unwrap());
static TERM_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(术语|词语|term)$").unwrap());
static NAME_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[：:]").unwrap());
static LINE_BREAKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\r\n]+").unwrap());

// --- PowerShell values -------------------------------------------------------------------------

/// `$object.name`: the member, or null.
pub(super) fn get<'a>(v: &'a Value, name: &str) -> &'a Value {
    v.get(name).unwrap_or(&Value::Null)
}

/// `[string]$object.name`.
pub(super) fn field_of(v: &Value, name: &str) -> String {
    s(get(v, name))
}

/// `$value -ceq 'text'`.
pub(super) fn ceq(v: &Value, text: &str) -> bool {
    match v {
        Value::Null | Value::Array(_) | Value::Object(_) => false,
        other => s(other) == text,
    }
}

/// `$a -ceq $b` for two values.
pub(super) fn ceqv(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Null, _) | (_, Value::Null) => false,
        (Value::String(x), Value::String(y)) => x == y,
        (x, y) => ceq(x, &s(y)),
    }
}

/// `$value -cin @(...)`.
pub(super) fn cin(v: &Value, list: &[&str]) -> bool {
    list.iter().any(|item| ceq(v, item))
}

/// `$value -ne 1` (a number compares as a number, text as text).
pub(super) fn ne_one(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64() != Some(1.0),
        Value::String(t) => t != "1",
        Value::Bool(b) => !b,
        _ => true,
    }
}

/// `$_.Exception.Message`.
pub(super) fn message(error: &anyhow::Error) -> String {
    format!("{error:#}")
}

/// `Body-Text`: `[string]` with CRLF and CR made LF.
pub(super) fn body_text(v: &Value) -> String {
    s(v).replace("\r\n", "\n").replace('\r', "\n")
}

/// The default `Invoke-ZtCheck -Json` check of an entry array, with no supplied title context.
pub(super) fn zt_check_json(entries: Vec<Value>, setting: &str) -> Result<Vec<String>> {
    let defaults = Check::default();
    let limits = Limits {
        max_sentences: defaults.max_sentences,
        max_chars: defaults.max_chars,
        max_steps: defaults.max_steps,
        max_explain_sentences: defaults.max_explain_sentences,
        max_explain_chars: defaults.max_explain_chars,
        min_idea_chars: defaults.min_idea_chars,
        max_idea_chars: defaults.max_idea_chars,
        min_reason: defaults.min_reason,
        ..Limits::default()
    };
    let lines = match zt_check::check::run_json_entries(entries, Arc::new(TitleContext::default()), setting, &defaults.level, limits) {
        Ok(lines) => lines,
        Err(error) => bail!("zt-check did not run: {error:#}"),
    };
    if !lines.iter().any(|l| l.starts_with("faults: ") && !l[8..].is_empty() && l[8..].chars().all(|c| c.is_ascii_digit())) {
        bail!("zt-check did not run: {}", lines.join(" | "));
    }
    Ok(lines)
}

/// `Endpoint`: the frozen snapshot of a Card: its fields, category, inferred book, fingerprint,
/// Links (not broken), and model.
pub(super) fn endpoint(card: &Value, index: &BookIndex) -> Value {
    let mut record = Map::new();
    for name in ["address", "workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title", "body"] {
        record.insert(name.into(), get(card, name).clone());
    }
    let address = field_of(card, "address");
    record.insert("category".into(), index.category.get(&address).map_or(Value::Null, |c| json!(c)));
    record.insert("book".into(), index.book_of.get(&address).map_or(Value::Null, |b| json!(b)));
    record.insert("title".into(), json!(body_text(get(card, "title"))));
    record.insert("body".into(), json!(body_text(get(card, "body"))));
    let mut snapshot = Value::Object(record);
    snapshot["fingerprint"] = json!(endpoint_fingerprint(&snapshot, &snapshot["body"]));
    snapshot["links"] = Value::Array(endpoint_links(card));
    if let Some(id) = card.get("card_id").filter(|id| id.is_string()) {
        snapshot["card_id"] = id.clone();
    }
    snapshot["model"] = get(card, "model").clone();
    snapshot
}

fn endpoint_fingerprint(card: &Value, body: &Value) -> String {
    let mut values: Vec<_> = ["workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title"]
        .iter().map(|&key| &card[key]).collect();
    values.push(body);
    format!("sha256:{}", canon::hash_value(&json!(values)))
}

pub(super) fn bridge_schema(value: &Value) -> bool {
    !ne_one(&value["schema"]) || value["schema"].as_u64() == Some(2)
}

fn pointer_field<'a>(pointer: &'a Value, name: &str) -> Result<&'a str> {
    match pointer.get(name) {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(value)) => Ok(value),
        _ => Err(refuse(format!("invalid Bridge current.json {name}"))),
    }
}

/// Resolve the active plan and report for both Bridge and ledger adoption.
pub(crate) fn current_artifact_paths(work: &Path, pointer: &Value) -> Result<(PathBuf, Option<PathBuf>)> {
    if !pointer.is_object() {
        return Err(refuse("invalid Bridge current.json"));
    }
    let plan_path = pointer_field(pointer, "plan_path")?;
    let report_path = pointer_field(pointer, "report_path")?;
    let report_id = pointer_field(pointer, "report_id")?;
    let legacy_plan = plan_path.is_empty();
    let legacy_report = report_path.is_empty() && !report_id.is_empty();
    let plan = work.join(if legacy_plan { "plan.json" } else { plan_path });
    let report = if legacy_report {
        Some(work.join("proposals.json"))
    } else {
        // A plan-only pointer can coexist with a stale root report.
        (!report_path.is_empty()).then(|| work.join(report_path))
    };
    let incomplete = || refuse("Bridge current.json refers to an incomplete generation");
    if !plan.is_file() || report.as_ref().is_some_and(|path| !path.is_file()) {
        return Err(incomplete());
    }
    // A fallback is valid only when the selected artifacts belong to a legacy generation.
    if legacy_plan || legacy_report {
        if pointer["schema"] == 2 {
            return Err(incomplete());
        }
        for path in std::iter::once(&plan).chain(report.iter()) {
            let artifact = canon::read_json(&path.display().to_string())?;
            if artifact["schema"] != 1 {
                return Err(incomplete());
            }
        }
    }
    Ok((plan, report))
}

/// Resolve compact evidence at the point of use, leaving the fingerprinted JSON untouched.
fn frozen_model<'a>(artifact: &'a Value, card: &'a Value) -> &'a Value {
    if artifact["schema"] == 2 {
        card["model_ref"].as_str().and_then(|head| artifact["model_shapes"].get(head)).unwrap_or(&Value::Null)
    } else {
        &card["model"]
    }
}

fn model_setting(model: &Value) -> &str {
    model["setting"].as_str().or_else(|| model["build"]["setting"].as_str()).unwrap_or_default()
}

fn has_terms(cards: &Map<String, Value>, at: &str) -> bool {
    !at.is_empty() && cards.get(at).is_some_and(|c| s(get(c, "body")).contains("术语表"))
}

pub(super) fn validate_model_refs(artifact: &Value) -> Result<()> {
    if artifact["schema"] != 2 {
        return Ok(());
    }
    let shapes = artifact["model_shapes"].as_object().context("Bridge schema 2 omitted model_shapes")?;
    let cards = artifact["cards"].as_object().context("Bridge schema 2 omitted cards")?;
    for (head, shape) in shapes {
        if head.is_empty() || shape["head"] != *head
            || !shape.get("setting").is_some_and(|setting| setting.is_null() || setting.is_string())
            || shape.get("head_card_id").is_some_and(|id| id.as_str().is_none_or(str::is_empty))
            || !shape["members"].as_array().is_some_and(|members| {
                members.iter().all(Value::is_string)
                    && members.windows(2).all(|pair| ordinal_cmp(pair[0].as_str().unwrap(), pair[1].as_str().unwrap()).is_lt())
            })
            || !shape["faults"].as_array().is_some_and(|faults| faults.iter().all(Value::is_string))
        {
            return Err(refuse(format!("invalid Bridge model shape for {head}")));
        }
    }
    for (at, card) in cards {
        match card.get("model_ref") {
            Some(Value::Null) => {}
            Some(Value::String(head)) if shapes.contains_key(head) => {}
            _ => return Err(refuse(format!("dangling or invalid Bridge model_ref at {at}"))),
        }
        if card.get("model").is_some() {
            return Err(refuse(format!("embedded model in Bridge schema 2 Card {at}")));
        }
    }
    Ok(())
}

fn freeze_model(card: &mut Value, source: &Value, shapes: &mut Map<String, Value>) -> Result<()> {
    let mut shape = if let Some(reference) = card.get("model_ref") {
        match reference {
            Value::Null => Value::Null,
            Value::String(head) => source["model_shapes"].get(head)
                .with_context(|| format!("dangling Bridge model_ref {head}"))?.clone(),
            _ => return Err(refuse("invalid Bridge model_ref")),
        }
    } else {
        let model = card.as_object_mut().context("invalid Bridge endpoint")?.shift_remove("model").unwrap_or_default();
        if let Some(head) = model["head"]["address"].as_str().filter(|head| !head.is_empty()) {
            let mut shape = apply::model_shape(&model);
            shape["head"] = json!(head);
            shape["setting"] = model["build"]["setting"].clone();
            let id = model["head"]["card_id"].as_str().or_else(|| {
                (card["address"] == head).then(|| card["card_id"].as_str()).flatten()
            });
            if let Some(id) = id.filter(|id| !id.is_empty()) {
                shape["head_card_id"] = json!(id);
            }
            shape
        } else {
            Value::Null
        }
    };
    let Some(head) = shape["head"].as_str().map(str::to_owned) else {
        card["model_ref"] = Value::Null;
        return Ok(());
    };
    if let Some(saved) = shapes.get_mut(&head) {
        let has_conflicting_id = shape["head_card_id"].is_string() && saved["head_card_id"].is_string()
            && shape["head_card_id"] != saved["head_card_id"];
        if has_conflicting_id || ["members", "faults", "setting"].iter().any(|field| shape[*field] != saved[*field]) {
            return Err(refuse(format!("conflicting Bridge model shapes for {head}")));
        }
        if saved["head_card_id"].is_null() && shape["head_card_id"].is_string() {
            saved["head_card_id"] = shape["head_card_id"].take();
        }
    } else {
        shapes.insert(head.clone(), shape);
    }
    card["model_ref"] = json!(head);
    Ok(())
}

fn insert_setting(cards: &mut Map<String, Value>, available: &Map<String, Value>, at: &str) {
    if !at.is_empty() && !cards.contains_key(at) && let Some(setting) = available.get(at) {
        let mut setting = setting.clone();
        setting.as_object_mut().expect("frozen setting is an object").shift_remove("model");
        setting["model_ref"] = Value::Null;
        cards.insert(at.to_owned(), setting);
    }
}

fn retain_fallback(
    cards: &mut Map<String, Value>, term_cards: &Map<String, Value>, term_tables: &Map<String, Value>,
    fallbacks: &mut Map<String, Value>, book: &str, setting: &str,
) {
    if !has_terms(cards, setting) && let Some(at) = term_tables.get(book).and_then(Value::as_str) {
        insert_setting(cards, term_cards, at);
        fallbacks.insert(book.to_owned(), json!(at));
    }
}

fn endpoint_links(card: &Value) -> Vec<Value> {
    if let Some(outbound) = card.get("outbound") {
        ps_array(outbound).iter().filter(|o| !truthy(get(o, "broken"))).map(|o| get(o, "address").clone()).collect()
    } else {
        ps_array(get(card, "links"))
    }
}

/// Why a projected endpoint is no longer the one the report froze: a compared field (workspace,
/// tree, kind, type, facet, emphasis, level, form, title), its inferred book, or its authored
/// fingerprint changed, or the report never snapshotted it. This is the apply path's own endpoint
/// check (`selection_states`), reused so a projection and an apply agree on what is current
/// (§10.3, D258; S20-AC04). Generated Reverse links are outside the fingerprint: only authored
/// text changes it.
fn changed_endpoint(card: &Value, snapshot: Option<&Value>, index: &BookIndex) -> Option<String> {
    let address = field_of(card, "address");
    let Some(snapshot) = snapshot else {
        return Some(format!("missing endpoint {address} in the report"));
    };
    let now = endpoint(card, index);
    if !ceq(get(snapshot, "address"), &address)
        || snapshot.get("card_id").is_some_and(|id| id != &now["card_id"])
    {
        return Some(format!("changed endpoint {address} identity"));
    }
    for name in ["workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title"] {
        if !ceqv(get(&now, name), get(snapshot, name)) {
            return Some(format!("changed endpoint {address} {name}"));
        }
    }
    if !ceqv(get(&now, "book"), get(snapshot, "book")) {
        return Some(format!("changed endpoint {address} book"));
    }
    if !ceqv(get(&now, "fingerprint"), get(snapshot, "fingerprint")) {
        return Some(format!("changed body or endpoint {address}"));
    }
    None
}

/// `Substantive`: a Regular Card that a Bridge may join.
fn substantive(card: &Value, index: &BookIndex) -> bool {
    ceq(get(card, "kind"), "regular")
        && index.category.get(&field_of(card, "address")).is_some_and(|c| ["idea", "event", "finding", "model", "part"].contains(&c.as_str()))
        && !ceq(get(card, "form"), "theory")
        && !answer::NOTATION.is_match(&field_of(card, "title"))
}

/// `Source-Rank`: formal models, concept models, other models, Ideas, Findings, the rest.
fn source_rank(card: &Value) -> i64 {
    if ceq(get(card, "type"), "model") {
        return if ceq(get(card, "level"), "formal") {
            0
        } else if ceq(get(card, "level"), "concept") {
            1
        } else {
            2
        };
    }
    if ceq(get(card, "type"), "idea") {
        return 3;
    }
    if ceq(get(card, "type"), "finding") {
        return 4;
    }
    5
}

/// `PS-Literal`.
fn ps_literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The folder of the PowerShell scripts: ZT_DIGEST_SCRIPTS, else this repository's scripts\book-digest.
fn scripts_dir() -> String {
    if let Ok(dir) = std::env::var("ZT_DIGEST_SCRIPTS")
        && !dir.is_empty()
    {
        return dir.trim_end_matches(['\\', '/']).to_string();
    }
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = crate_dir.parent().and_then(Path::parent).unwrap_or(crate_dir);
    repo.join("scripts").join("book-digest").display().to_string()
}

/// Frozen Card bodies typically use bold section labels. Also accept Markdown headings.
fn candidate_heading(line: &str) -> Option<(&str, &str)> {
    if let Some((label, rest)) = line.strip_prefix("**").and_then(|line| line.split_once("**")) {
        let label = label.trim();
        let rest = rest.trim_start();
        let name = label.trim_end_matches([':', '：']).trim_end();
        if let Some(content) = rest.strip_prefix([':', '：']) {
            return Some((name, content.trim_start()));
        }
        if rest.is_empty() || name != label {
            return Some((name, rest));
        }
    }
    let (marks, label) = line.split_once(' ')?;
    (marks.len() <= 6 && marks.starts_with('#') && marks.bytes().all(|mark| mark == b'#'))
        .then_some((label.trim(), ""))
}

fn clip_candidate_section(section: &str, limit: usize) -> &str {
    if section.len() <= limit {
        return section;
    }
    let mut end = limit;
    while !section.is_char_boundary(end) {
        end -= 1;
    }
    let prefix = &section[..end];
    // Prefer a complete sentence or line when it uses at least half of the space available.
    let complete = prefix.rmatch_indices(['。', '！', '？', '\n']).next()
        .map(|(at, boundary)| &prefix[..at + boundary.len()])
        .filter(|complete| complete.len() >= limit / 2);
    complete.unwrap_or(prefix).trim_end()
}

fn candidate_digest(body: &str) -> String {
    const SEPARATOR: &str = "\n\n";
    const OMITTED: &str = "（摘要省略了部分正文，可按下方定位核对。）";

    let mut sections: Vec<(&str, Vec<&str>)> = vec![("", Vec::new())];
    for line in body.lines().map(str::trim) {
        if let Some((heading, content)) = candidate_heading(line) {
            sections.push((heading, vec![content]));
        } else {
            sections.last_mut().unwrap().1.push(line);
        }
    }

    let mut omitted = false;
    let mut parts = [Vec::new(), Vec::new(), Vec::new()];
    for (heading, lines) in sections {
        if matches!(heading.split(['：', ':']).next().unwrap_or(heading),
            "推导" | "推导过程" | "步骤" | "证明" | "证明过程" | "论证" | "结构"
        ) {
            omitted |= lines.iter().any(|line| !line.is_empty());
            continue;
        }
        let mut prose = Vec::new();
        let mut facts = Vec::new();
        let mut summary_columns = None;
        for line in lines {
            if !line.starts_with('|') {
                summary_columns = None;
                prose.push(line.to_string());
                continue;
            }

            // Keep the compiler's compact formal results and empirical estimates in prose form.
            // The existing cell parser preserves pipes inside Card links and escaped Markdown.
            let cells = zt_check::formal::split_table_cells(line);
            match cells.as_slice() {
                ["估计", "值", "不确定性", "规格"] => summary_columns = Some(["值", "不确定性", "规格"]),
                ["结果", "逻辑力度", "作用域 / 条件", "依据状态"] => {
                    summary_columns = Some(["逻辑力度", "作用域 / 条件", "依据状态"]);
                }
                [name, first, second, third] => {
                    if let Some([a, b, c]) = summary_columns {
                        if !cells.iter().all(|cell| TERM_RULE.is_match(cell)) {
                            facts.push(format!("- {name}。{a}：{first}。{b}：{second}。{c}：{third}"));
                        }
                    } else {
                        omitted = true;
                    }
                }
                _ => {
                    summary_columns = None;
                    omitted = true;
                }
            }
        }
        let prose = prose.join("\n");
        let prose = prose.trim();
        if !facts.is_empty() {
            let facts = facts.join("\n");
            let section = if prose.is_empty() && !heading.is_empty() { format!("**{heading}**\n{facts}") } else { facts };
            parts[0].push(section);
        }
        if prose.is_empty() {
            continue;
        }
        let priority = match heading {
            "结论" | "主要结论" | "发现" | "主要发现" | "结果" | "主要结果" | "数值结果"
            | "逻辑力度" | "作用域 / 条件" | "依据状态" | "估计" | "主要估计" | "估计值" | "值"
            | "不确定性" | "置信区间" | "规格" | "识别假设" | "条件" | "适用条件" | "作用域" => 0,
            "" | "主张" | "论点" | "命题" | "陈述" | "问题" | "研究问题" | "定义" | "机制"
            | "估计对象" | "估计量" | "设计" | "比较" | "变异来源" | "假设" | "假说"
            | "局限" | "威胁" | "外部有效性" | "边界" | "起点" | "前提" | "原语与判据" | "依据" => 1,
            _ => 2,
        };
        let section = if heading.is_empty() { prose.to_string() } else { format!("**{heading}**\n{prose}") };
        parts[priority].push(section);
    }

    let size = |section: &String| section.len() + SEPARATOR.len();
    // Charge each emitted part one separator, including the first. The extra allowance cancels it.
    let mut budget = CANDIDATE_DIGEST_BYTES + SEPARATOR.len();
    omitted |= parts.iter().flatten().map(size).sum::<usize>() > budget;
    if omitted {
        budget -= OMITTED.len() + SEPARATOR.len();
    }
    let mut digest = Vec::new();
    for group in &parts {
        let count = group.len();
        let mut remaining: usize = group.iter().map(size).sum();
        for (index, section) in group.iter().enumerate() {
            remaining -= size(section);
            // Reserve space for later sections so a long first section cannot crowd out conditions.
            let share = (budget / (count - index)).max(budget.saturating_sub(remaining));
            let excerpt = clip_candidate_section(section, share.saturating_sub(SEPARATOR.len()));
            if !excerpt.is_empty() {
                digest.push(excerpt);
                budget -= excerpt.len() + SEPARATOR.len();
            }
        }
    }
    if omitted {
        digest.push(OMITTED);
    }
    digest.join(SEPARATOR)
}

/// `[IO.Path]::GetFullPath`.
fn full_path(path: &str) -> String {
    std::path::absolute(path).map(|p| p.display().to_string()).unwrap_or_else(|_| path.to_string())
}

fn save_bridge_json(path: &str, value: &Value) -> Result<()> {
    util::write_atomic(path, &ps::json_pretty(value))
}

fn frozen_source<'a>(plan: &'a Value, at: &str) -> Result<&'a Value> {
    plan["sources"].as_array().and_then(|sources| sources.iter().find(|s| s["address"] == at))
        .ok_or_else(|| refuse(format!("source `{at}` is not in the frozen plan")))
}

fn frozen_card<'a>(plan: &'a Value, at: &str) -> Result<&'a Value> {
    plan["cards"].get(at).filter(|card| card.is_object())
        .ok_or_else(|| refuse(format!("Card `{at}` is not in the frozen plan")))
}

fn bounded_lookup(mut result: Value, addresses: &[String], max_bytes: usize) -> Result<String> {
    let full = serde_json::to_string(&result)?;
    if full.len() <= max_bytes {
        return Ok(full);
    }
    let total_bytes = full.len();
    let bodies: Vec<Value> = addresses.iter().map(|at| result["cards"][at]["body"].take()).collect();
    result["truncated"] = json!(true);
    result["total_bytes"] = json!(total_bytes);
    for at in addresses.iter().rev() {
        if serde_json::to_string(&result)?.len() <= max_bytes {
            break;
        }
        result["cards"].as_object_mut().expect("lookup cards").shift_remove(at);
    }
    while serde_json::to_string(&result)?.len() > max_bytes {
        if result["sources"].as_array_mut().expect("lookup sources").pop().is_none() {
            let minimal = json!({"truncated":true, "total_bytes":total_bytes}).to_string();
            if minimal.len() > max_bytes {
                return Err(refuse(format!("-MaxBytes must be at least {} for this lookup", minimal.len())));
            }
            return Ok(minimal);
        }
    }
    for (at, body) in addresses.iter().zip(&bodies) {
        let Some(card) = result["cards"].get_mut(at) else { continue };
        card["body"] = body.clone();
        let size = serde_json::to_string(&result)?.len();
        if size > max_bytes {
            let body = body.as_str().unwrap_or_default();
            let encoded_size = serde_json::to_string(body)?.len();
            let allowance = max_bytes.saturating_sub(size.saturating_sub(encoded_size));
            let mut prefix = String::new();
            let mut size = 2;
            for ch in body.chars().take(allowance) {
                size += match ch {
                    '"' | '\\' | '\n' | '\r' | '\t' | '\u{08}' | '\u{0c}' => 2,
                    '\u{00}'..='\u{1f}' => 6,
                    _ => ch.len_utf8(),
                };
                if size > allowance {
                    break;
                }
                prefix.push(ch);
            }
            result["cards"][at]["body"] = if allowance < 2 { Value::Null } else { json!(prefix) };
            break;
        }
    }
    Ok(serde_json::to_string(&result)?)
}

fn candidate_direction(plan: &Value, source: &str, candidate: &Value) -> Result<String> {
    if let Some(direction) = candidate["direction"].as_str() {
        return Ok(direction.into());
    }
    let at = field_of(candidate, "address");
    let source_card = frozen_card(plan, source)?;
    let target = frozen_card(plan, &at)?;
    let (new, earlier) = pair_directions(source, &at, source_card, target, &plan["citation_key"], &plan["renewal"]);
    Ok(match (new, earlier) {
        (true, true) => "new,earlier",
        (true, false) => "new",
        (false, true) => "earlier",
        (false, false) => "none",
    }.into())
}

fn pair_directions(source: &str, at: &str, source_card: &Value, target: &Value, key: &Value, renewal: &Value) -> (bool, bool) {
    let any_pair = renewal.is_null() || ps_items(&renewal["judge_sources"]).iter().any(|p| p["address"] == source);
    let allowed = |carrier: &str, target: &str| any_pair || ps_items(&renewal["proposals"]).iter().any(|p| {
        p["source"] == source && p["carrier"] == carrier && p["target"] == target
    });
    let new = answer::carrier_allowed(source_card) && !ceqv(&target["book"], key) && allowed(source, at);
    let earlier = answer::unit_head(source_card) && answer::carrier_allowed(target)
        && cin(&target["type"], &["idea", "model"]) && truthy(&target["book"])
        && !ceqv(&target["book"], key) && allowed(at, source);
    (new, earlier)
}

fn bundle_project(spec: &Value, out_dir: &Path) -> Result<Value> {
    let bundle_id = spec["bundle_id"].as_str().filter(|id| !id.trim().is_empty()).context("bundle-project needs bundle_id")?;
    let jobs = spec["jobs"].as_array().filter(|jobs| !jobs.is_empty()).context("bundle-project needs a nonempty jobs array")?;
    let budget = spec.get("max_chunk_bytes").map(|value| {
        value.as_u64().and_then(|n| usize::try_from(n).ok()).context("max_chunk_bytes must be a positive integer")
    }).transpose()?.unwrap_or(DEFAULT_CHUNK_BYTES);
    let header = format!("# Bridge shared candidates\n\nOwner: Xingtong Chen\nProjection: {BUNDLE_PROJECTION}\n\n");
    let block_budget = budget.checked_sub(header.len()).filter(|&bytes| bytes > 0)
        .ok_or_else(|| refuse("max_chunk_bytes is too small for a shared candidate file"))?;
    let mut candidates: Vec<(Value, usize)> = Vec::new();
    let mut distinct: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut job_packets = Vec::new();
    let mut job_files = Vec::new();
    // Pin one verified generation per work folder for this bundle only. A new
    // invocation always reads and hashes the file even when length/mtime match.
    let last_job: HashMap<_, _> = jobs.iter().enumerate().filter_map(|(i, job)| {
        Some(((job["work"].as_str()?, job["book"].as_str()?), i))
    }).collect();
    let mut generations = HashMap::new();
    for (i, job) in jobs.iter().enumerate() {
        let required = |key: &str| job[key].as_str().filter(|value| !value.trim().is_empty())
            .with_context(|| format!("bundle job {} needs {key}", i + 1));
        let (book, work, id) = (required("book")?, required("work")?, required("job")?);
        let (bridge, plan) = match generations.entry((work, book)) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let bridge = Bridge::frozen_work(work, book)?;
                let plan = bridge.load_plan()?;
                entry.insert((bridge, plan))
            }
        };
        let plan = plan.as_ref();
        let plan_id = field_of(&plan, "plan_id");
        if job.get("plan_id").is_some_and(|expected| expected != &json!(plan_id)) {
            return Err(refuse(format!("bundle job {book}/{id} plan_id does not match active plan `{plan_id}`")));
        }
        let assignment = Bridge::frozen_assignment(&plan, id)?;
        let mut job_candidates = HashSet::new();
        let mut packet = format!(
            "# Bridge job {id}\n\nOwner: Xingtong Chen\nProjection: {BUNDLE_PROJECTION}\nBundle: {}\nPlan: {plan_id}\nBook: {book}\nProfile: {}\nSnapshot: {}\nOutput: {}\n",
            json!(bundle_id), field_of(&plan, "profile"), ps_literal(&bridge.plan_file), ps_literal(&bridge.job_path("out", id, "json")),
        );
        packet.push_str("\nUse only the listed candidates for each source. Resolve C/M IDs in the shared files. new = source carries the Link, earlier = candidate carries the Link under the earlier-carrier exception. Submit Card addresses in the answer.\n");
        for address in ps_items(&assignment["sources"]) {
            let at = s(&address);
            let source = frozen_source(&plan, &at)?;
            let card = frozen_card(&plan, &at)?;
            let body = card["body"].as_str().unwrap_or_default();
            let clipped = clip_candidate_section(body, budget.min(4_000));
            packet.push_str(&format!("\n## Source {at} — {} ({}, {})\n\n{clipped}\n", field_of(card, "title"), field_of(card, "type"), field_of(card, "form")));
            if clipped.len() < body.len() {
                packet.push_str("\n[Source body clipped.]\n");
            }
            packet.push_str(&format!("\nEvidence: cards[{}].body in Snapshot; or `zt-digest bridge -Step lookup -Work {} -Addresses {}`.\n\nCandidates:\n",
                json!(at), ps_literal(&bridge.work), ps_literal(&at)));
            for candidate in ps_items(&source["candidates"]) {
                let address = field_of(&candidate, "address");
                let card = frozen_card(&plan, &address)?;
                let fingerprint = card["fingerprint"].as_str().map(str::to_owned)
                    .unwrap_or_else(|| endpoint_fingerprint(card, &card["body"]));
                let ids = distinct.entry((address.clone(), fingerprint)).or_default();
                let index = match ids.iter().copied().find(|&index| candidates[index].0 == *card) {
                    Some(index) => index,
                    None => {
                        let index = candidates.len();
                        candidates.push((card.clone(), 0));
                        ids.push(index);
                        index
                    }
                };
                if job_candidates.insert(index) {
                    candidates[index].1 += 1;
                }
                let via: Vec<String> = ps_items(&candidate["via"]).iter().map(s).collect();
                let direction = candidate_direction(&plan, &at, &candidate)?;
                packet.push_str(&format!("- C{:02} {address}; via={}; direction={direction}\n", index + 1, via.join(",")));
            }
        }
        packet.push_str(&format!("\nCandidate evidence: use the same Snapshot or lookup -Work {} -Addresses with the candidate's exact address.\n\nSELF-CHECK: zt-digest bridge -Step precheck -Work {} -Job {id}\n",
            ps_literal(&bridge.work), ps_literal(&bridge.work)));
        let file = out_dir.join(format!("job-{:02}-{id}.md", i + 1));
        job_files.push(json!({"book":book, "work":bridge.work, "job":id, "plan_id":plan_id, "file":file, "bytes":packet.len()}));
        job_packets.push((file, packet));
        if last_job[&(work, book)] == i { generations.remove(&(work, book)); }
    }

    let mut metadata = HashMap::new();
    let mut blocks = Vec::new();
    let mut digests = Vec::new();
    let mut dedup_saved_bytes = 0;
    for (i, (card, uses)) in candidates.iter().enumerate() {
        let values = CANDIDATE_FIELDS.map(|field| {
            let value = field_of(card, field);
            if value.is_empty() {
                return "null".into();
            }
            let next = metadata.len() + 1;
            let id = metadata.entry(value.clone()).or_insert_with(|| {
                let mut block = format!("- M{next:02} = {}\n", json!(value));
                if block.len() > block_budget {
                    block = format!("- M{next:02} = [See frozen Card metadata via lookup.]\n");
                }
                blocks.push(block);
                next
            });
            format!("M{id:02}")
        });
        let address = field_of(card, "address");
        let prefix = format!("\n### C{:02} {address} — {}\n\nMetadata (workspace, book, type, form, facet): [{}]\n\n",
            i + 1, field_of(card, "title"), values.join(", "));
        let digest = candidate_digest(&field_of(card, "body"));
        let suffix = format!("\n\nEvidence: cards[{}].body in the referring job's Snapshot.\n", json!(address));
        let omitted = "\n[Digest clipped. See frozen evidence.]\n";
        let block = if prefix.len() + digest.len() + suffix.len() <= block_budget {
            format!("{prefix}{digest}{suffix}")
        } else if let Some(room) = block_budget.checked_sub(prefix.len() + suffix.len() + omitted.len()) {
            format!("{prefix}{}{omitted}{suffix}", clip_candidate_section(&digest, room))
        } else {
            format!("\n### C{:02}\n[See the referring job's address and frozen evidence.]\n", i + 1)
        };
        dedup_saved_bytes += (*uses - 1) * block.len();
        digests.push(block);
    }
    blocks.extend(digests);
    let mut chunks = Vec::new();
    let mut chunk = header.clone();
    for block in blocks {
        if block.len() > block_budget {
            return Err(refuse("max_chunk_bytes is too small for a compact candidate or metadata entry"));
        }
        if chunk.len() + block.len() > budget {
            chunks.push(std::mem::replace(&mut chunk, header.clone()));
        }
        chunk.push_str(&block);
    }
    if chunk.len() > header.len() {
        chunks.push(chunk);
    }
    let shared_bytes: usize = chunks.iter().map(String::len).sum();
    let total_bytes = shared_bytes + job_packets.iter().map(|(_, packet)| packet.len()).sum::<usize>();
    std::fs::create_dir_all(out_dir)?;
    let mut shared_files = Vec::new();
    for (i, chunk) in chunks.iter().enumerate() {
        let path = out_dir.join(format!("shared-cands-{:02}.md", i + 1));
        util::write_atomic(&path, chunk)?;
        shared_files.push(path);
    }
    for (path, packet) in job_packets {
        util::write_atomic(path, &packet)?;
    }
    Ok(json!({"ok":true, "step":"bundle-project", "projection":BUNDLE_PROJECTION, "bundle_id":bundle_id,
        "shared_files":shared_files, "job_files":job_files, "shared_bytes":shared_bytes,
        "total_bytes":total_bytes, "dedup_saved_bytes":dedup_saved_bytes, "distinct_candidates":candidates.len()}))
}

/// The reads of one batch on one `zt mcp`, as `Invoke-ZtDirect` made them: the answers that are
/// JSON objects. Ok(Err(message)) when a call failed; Err when `zt mcp` itself failed.
fn read_batch(zt: &mut Zt, calls: &[Value]) -> Result<std::result::Result<Vec<Value>, String>> {
    let mut values = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        let arguments = call.get("arguments").filter(|a| !a.is_null()).cloned().unwrap_or(json!({}));
        let reply = zt.request(&field_of(call, "tool"), arguments)?;
        if let Some(message) = reply_error(&reply) {
            return Ok(Err(format!("zt-mcp failed: {i} error {}", WS_NEWLINE.replace_all(&message, " "))));
        }
        match reply_json(&reply) {
            Ok(value) if value.is_object() => values.push(value),
            _ => return Ok(Err(format!("zt-mcp {i}: Bridge read answer is not a JSON object"))),
        }
    }
    Ok(Ok(values))
}

/// `Invoke-Zt` with reads only: a batch that hit a dead server runs again on a new one.
fn read_retry(zt: &mut Option<Zt>, calls: &[Value]) -> std::result::Result<Vec<Value>, String> {
    for attempt in 0..2 {
        if zt.is_none() || attempt == 1 {
            *zt = None;
            if attempt == 1 {
                crate::zt::evict_pooled();
            }
            match crate::zt::start() {
                Ok(started) => *zt = Some(started),
                Err(e) => return Err(format!("{e:#}")),
            }
        }
        match read_batch(zt.as_mut().expect("started"), calls) {
            Ok(result) => return result,
            Err(e) if attempt == 1 => return Err(format!("{e:#}")),
            Err(_) => {}
        }
    }
    Err("zt mcp closed".into())
}

fn math_priorities(reports: &[Value]) -> HashMap<String, i64> {
    let mut priority = HashMap::new();
    for report in reports {
        if ceq(get(report, "form"), "theory") {
            let mut ats = ps_array(&report["math"]["main_results"]);
            ats.extend(ps_array(&report["math"]["objects"]));
            for at in ats {
                if truthy(&at) {
                    priority.insert(s(&at), 0);
                }
            }
        }
    }
    for report in reports {
        let at = s(&report["head"]["address"]);
        if priority.contains_key(&at) {
            continue;
        }
        let load = &report["math"]["load"];
        if ceq(get(report, "form"), "definition") {
            priority.insert(at, 1);
        } else if cin(get(report, "form"), &["axiom", "theorem", "proposition", "lemma", "corollary"]) && load.as_f64().is_some_and(|n| n >= 2.0) {
            priority.insert(at, 2);
        }
    }
    priority
}

#[derive(Debug)]
struct RevisionDrift;

impl std::fmt::Display for RevisionDrift {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Bridge archive changing view: revision differs between reads")
    }
}

impl std::error::Error for RevisionDrift {}

fn retry_view<T>(mut read: impl FnMut(&mut Option<String>) -> Result<T>) -> Result<T> {
    let mut archive_id = None;
    for attempt in 1..=3 {
        match read(&mut archive_id) {
            Err(error) if error.is::<RevisionDrift>() && attempt < 3 => {}
            result => return result,
        }
    }
    unreachable!("the third read returns its result")
}

/// Every read must describe the same archive and revision, including reads on worker clients.
struct ReadFence {
    identity: Value,
    revision: u64,
}

impl ReadFence {
    fn from_view(view: &Value) -> Result<Self> {
        let identity = get(view, "archive_identity");
        if identity["id"].as_str().is_none_or(str::is_empty) {
            bail!("incomplete Bridge view: missing archive identity");
        }
        let revision = view["archive_revision"].as_u64().context("incomplete Bridge view: missing archive revision")?;
        Ok(Self { identity: identity.clone(), revision })
    }

    fn pin(&self, archive_id: &mut Option<String>) -> Result<()> {
        let id = self.identity["id"].as_str().expect("fenced archive id");
        if archive_id.get_or_insert_with(|| id.to_string()).as_str() != id {
            bail!("Bridge archive identity changed between read attempts");
        }
        Ok(())
    }

    fn check(&self, view: &Value) -> Result<()> {
        let observed = Self::from_view(view)?;
        if observed.identity["id"] != self.identity["id"] {
            bail!("Bridge archive identity differs between reads");
        }
        if observed.revision != self.revision {
            return Err(RevisionDrift.into());
        }
        Ok(())
    }
}

fn decode_endpoints(mut view: Value, addresses: &[String], required: bool) -> Result<Vec<Value>> {
    let missing = view["missing"].as_array().context("get_cards omitted missing addresses")?;
    let mut accounted = HashSet::new();
    let requested: HashSet<&str> = addresses.iter().map(String::as_str).collect();
    for at in missing {
        let at = at.as_str().context("get_cards returned a malformed missing address")?;
        if !requested.contains(at) || !accounted.insert(at.to_string()) {
            bail!("get_cards returned an unexpected or duplicate missing address {at}");
        }
        if required {
            bail!("missing Bridge endpoint {at}");
        }
    }
    if view["complete"] != json!(missing.is_empty()) {
        bail!("incomplete get_cards reply: inconsistent complete flag");
    }
    let cards = view["cards"].as_array_mut().context("get_cards omitted its cards")?;
    for card in cards.iter() {
        let at = card["requested"].as_str().context("get_cards omitted the requested address")?;
        if !requested.contains(at) || !accounted.insert(at.to_string()) {
            bail!("get_cards returned an unexpected or duplicate endpoint {at}");
        }
    }
    if accounted.len() != requested.len() {
        bail!("get_cards omitted requested Bridge endpoints");
    }
    Ok(std::mem::take(cards))
}

// Same segment order and raw-address tie-break as the archive's model::address_order.
fn address_key(address: &str) -> (Vec<(u8, u64, &str)>, &str) {
    let segments = address.split(['/', '|']).map(|segment| match segment.parse::<u64>() {
        Ok(value) => (0, value, ""),
        Err(_) => (1, segment.len() as u64, segment),
    }).collect();
    (segments, address)
}

fn corpus_in_tree_order(trees: &[Value], mut cards: HashMap<String, Vec<Value>>) -> Result<Vec<Value>> {
    let mut ordered = Vec::new();
    for tree in trees {
        let name = tree["tree"].as_str().context("list_trees omitted a tree name")?;
        let root = tree["root"].as_str().context("list_trees omitted a tree root")?;
        let mut rows = cards.remove(name).with_context(|| format!("Bridge corpus omitted tree {name}"))?;
        if tree["count"].as_u64() != Some(rows.len() as u64)
            || !rows.iter().any(|row| row["address"] == root && row["title"] == tree["title"]
                && row["workspace"] == tree["workspace"])
        {
            bail!("incomplete Bridge corpus for tree {name}");
        }
        rows.sort_by(|a, b| address_key(a["address"].as_str().expect("checked address"))
            .cmp(&address_key(b["address"].as_str().expect("checked address"))));
        ordered.append(&mut rows);
    }
    if !cards.is_empty() {
        bail!("Bridge corpus returned trees absent from list_trees");
    }
    Ok(ordered)
}

struct Corpus {
    fence: ReadFence,
    tree_count: usize,
    summaries: Vec<Value>,
    sources_by_book: HashMap<String, Vec<usize>>,
    index: BookIndex,
    by_address: HashMap<String, usize>,
    eligible: HashSet<String>,
    facets: HashSet<String>,
    adjacent: HashMap<String, HashSet<String>>,
    term_hits: HashMap<String, Vec<usize>>,
    terms_by_book: HashMap<String, Vec<String>>,
    term_tables: Map<String, Value>,
    term_cards: Map<String, Value>,
    relatedness: CompactRelatedness,
}

impl Corpus {
    fn new(fence: ReadFence, tree_count: usize, index: BookIndex, summaries: Vec<Value>, term_reads: &[Value]) -> Result<Self> {
        let mut by_address = HashMap::new();
        let mut eligible = HashSet::new();
        let mut facets = HashSet::new();
        let mut adjacent: HashMap<String, HashSet<String>> = HashMap::new();
        let mut sources_by_book: HashMap<String, Vec<usize>> = HashMap::new();
        let mut texts = Vec::with_capacity(summaries.len());
        let mut relatedness = CompactRelatednessBuilder::default();
        for (i, card) in summaries.iter().enumerate() {
            let address = field_of(card, "address");
            if by_address.insert(address.clone(), i).is_some() {
                return Err(refuse(format!("Duplicate Bridge summary address {address}")));
            }
            if substantive(card, &index) {
                eligible.insert(address.clone());
            }
            if truthy(get(card, "facet")) {
                facets.insert(address.clone());
            }
            if card["workspace"] == "agent" && eligible.contains(&address) && !facets.contains(&address)
                && let Some(book) = index.book_of.get(&address) {
                sources_by_book.entry(book.clone()).or_default().push(i);
            }
            let folded_address = address.to_lowercase();
            for link in ps_items(get(card, "links")) {
                let target = s(&link).to_lowercase();
                adjacent.entry(folded_address.clone()).or_default().insert(target.clone());
                adjacent.entry(target).or_default().insert(folded_address.clone());
            }
            let title = field_of(card, "title");
            let excerpt = field_of(card, "excerpt");
            texts.push(fold_search(&format!("{title} {excerpt}")));
            relatedness.push_doc(address, &format!("{title} {title} {excerpt}"));
        }
        let mut term_tables = Map::new();
        let mut term_cards = Map::new();
        let mut terms_by_book: HashMap<String, Vec<String>> = HashMap::new();
        let mut seen_terms = HashMap::<String, HashSet<String>>::new();
        for card in term_reads {
            let at = field_of(card, "address");
            term_cards.insert(at.clone(), endpoint(card, &index));
            let Some(book) = index.book_of.get(&at) else { continue };
            term_tables.insert(book.clone(), json!(at));
            for line in field_of(card, "body").lines() {
                if let Some(c) = TERM_ROW.captures(line) {
                    let term = c[1].trim();
                    if ps::len16(term) >= 2 && !TERM_RULE.is_match(term) && !TERM_HEAD.is_match(term)
                        && seen_terms.entry(book.clone()).or_default().insert(term.to_string())
                    {
                        terms_by_book.entry(book.clone()).or_default().push(term.to_string());
                    }
                }
            }
        }
        Ok(Self {
            term_hits: literal_hits(
                terms_by_book.values().flatten().map(String::as_str)
                    .chain(summaries.iter().filter(|card| card["type"] == "model")
                        .filter_map(|card| model_name(card["title"].as_str()?))),
                &texts,
            )?,
            fence, tree_count, summaries, sources_by_book, index, by_address, eligible, facets, adjacent,
            terms_by_book, term_tables, term_cards, relatedness: relatedness.finish(80),
        })
    }

    fn summary(&self, address: &str) -> &Value {
        &self.summaries[self.by_address[address]]
    }

    fn summary_opt(&self, address: &str) -> Option<&Value> {
        self.by_address.get(address).map(|&index| &self.summaries[index])
    }

    fn candidates(
        &self, source: &Value, key: &str, books: &HashSet<&str>, limit: usize,
        scratch: &mut CompactScratch,
    ) -> Vec<Value> {
        let at = field_of(source, "address");
        let model = source["type"] == "model";
        let neighbors = self.adjacent.get(&at.to_lowercase());
        let allowed = |target: &str| {
            let book = self.index.book_of.get(target).map(String::as_str);
            target != at && book != Some(key) && self.eligible.contains(target)
                && !zt_check::mcp::scope::is_topic_address(target)
                && (!model || !self.facets.contains(target))
                && (books.is_empty() || book.is_some_and(|b| !b.is_empty() && books.contains(b)))
                && !neighbors.is_some_and(|links| links.contains(&target.to_lowercase()))
        };
        let related = self.relatedness.find_with_scratch(&at, limit, |id| !allowed(id), scratch);
        let related_set: HashSet<_> = related.iter().map(String::as_str).collect();
        let source_index = self.by_address[&at];
        let mut own = HashSet::new();
        for term in self.terms_by_book.get(key).into_iter().flatten() {
            if self.term_hits[&fold_search(term)].binary_search(&source_index).is_ok() {
                own.insert(term.as_str());
            }
        }
        if model && let Some(name) = source["title"].as_str().and_then(model_name) {
            own.insert(name);
        }
        let mut counts = HashMap::<&str, i64>::new();
        for term in own {
            for &i in &self.term_hits[&fold_search(term)] {
                let target = self.summaries[i]["address"].as_str().expect("summary address");
                if allowed(target) {
                    *counts.entry(target).or_default() += 1;
                }
            }
        }
        let mut candidates: Vec<Value> = related.iter().map(|target| {
            let via = if counts.contains_key(target.as_str()) { vec!["relatedness", "term"] } else { vec!["relatedness"] };
            json!({"address": target, "via": via})
        }).collect();
        let mut term_only: Vec<_> = counts.into_iter().filter(|(target, _)| !related_set.contains(target)).collect();
        term_only.sort_by(|(a, ac), (b, bc)| bc.cmp(ac).then_with(|| ordinal_cmp(a, b)));
        candidates.extend(term_only.into_iter().take(2).map(|(address, _)| json!({"address": address, "via": ["term"]})));
        candidates
    }
}

fn model_name(title: &str) -> Option<&str> {
    let name = NAME_END.splitn(title, 2).next().unwrap_or_default().trim();
    (ps::len16(name) >= 2).then_some(name)
}

fn literal_hits<'a>(
    literals: impl Iterator<Item = &'a str>, texts: &[String],
) -> Result<HashMap<String, Vec<usize>>> {
    let patterns = canon::sort_unique_cs(literals.map(fold_search));
    if patterns.is_empty() {
        return Ok(HashMap::new());
    }
    let matcher = AhoCorasick::new(&patterns).context("could not index Bridge literals")?;
    let mut hits = vec![Vec::new(); patterns.len()];
    for (index, text) in texts.iter().enumerate() {
        // The old substring search counted each literal once per Card, including
        // literals nested inside each other and aliases that fold to the same bytes.
        for found in matcher.find_overlapping_iter(text) {
            let posting = &mut hits[found.pattern().as_usize()];
            if posting.last() != Some(&index) {
                posting.push(index);
            }
        }
    }
    Ok(patterns.into_iter().zip(hits).collect())
}

fn renewal_candidates(renewal: &Value, source: &str, corpus: &Corpus, books: &HashSet<&str>) -> Vec<Value> {
    let mut candidates = Vec::new();
    for proposal in ps_items(get(renewal, "proposals")).into_iter().filter(|p| ceq(get(p, "source"), source)) {
        let other = if ceq(get(&proposal, "carrier"), source) { "target" } else { "carrier" };
        candidates.push(json!({"address": proposal[other], "via": ["renewal"]}));
    }
    let mut seen = HashSet::new();
    candidates.retain(|candidate| {
        let at = field_of(candidate, "address");
        let book = corpus.index.book_of.get(&at);
        corpus.eligible.contains(&at)
            && (books.is_empty() || book.is_some_and(|b| books.contains(b.as_str())))
            && !corpus.adjacent.get(&source.to_lowercase()).is_some_and(|links| links.contains(&at.to_lowercase()))
            && seen.insert(at)
    });
    candidates
}

// Simple upper-case folding matches the original ordinal term search.
fn fold_search(text: &str) -> String {
    text.chars().map(|c| {
        let mut upper = c.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(u), None) if u.len_utf16() == c.len_utf16() => u,
            _ => c,
        }
    }).collect()
}

#[derive(Default)]
pub(super) struct Bridge {
    step: String,
    staging: String,
    key: String,
    work: String,
    profile: String,
    max_sources: i64,
    candidates: i64,
    books: Vec<String>,
    job: String,
    jobs: String,
    report_id: String,
    accept: String,
    accept_earlier: String,
    apply: bool,
    /// `project`: the selected immutable report and the Card its read-only projection answers for.
    report: String,
    at: String,
    plan_file: String,
    proposal_file: String,
    pointer_plan_id: String,
    pointer_report_id: String,
    pointer_has_plan: bool,
    pointer_state_path: Option<String>,
    zt: Option<Zt>,
    renew: bool,
    current: Value,
    job_work: String,
}

impl Bridge {
    /// `Read-Zt`: reads only, every answer in call order. Above 40 calls, up to six workers read
    /// 40-call chunks at once, each on its own `zt mcp`; a chunk that fails fails the read.
    fn read_zt(&mut self, calls: &[Value]) -> Result<Vec<Value>> {
        for call in calls {
            let tool = field_of(call, "tool");
            if !READ_TOOLS.contains(&tool.as_str()) {
                bail!("Bridge read step refuses {tool}");
            }
        }
        if calls.is_empty() {
            return Ok(Vec::new());
        }
        if calls.len() > CHUNK {
            let chunks: Vec<(usize, &[Value])> = calls.chunks(CHUNK).enumerate().map(|(k, c)| (k * CHUNK, c)).collect();
            let workers = WORKERS.min(chunks.len());
            let next = std::sync::atomic::AtomicUsize::new(0);
            let work = |zt: &mut Option<Zt>| -> Vec<(usize, std::result::Result<Vec<Value>, String>)> {
                let mut got = Vec::new();
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((start, part)) = chunks.get(k) else { break };
                    got.push((*start, read_retry(zt, part)));
                }
                got
            };
            let main = &mut self.zt;
            let mut results: Vec<(usize, std::result::Result<Vec<Value>, String>)> = std::thread::scope(|scope| {
                let handles: Vec<_> = (1..workers)
                    .map(|_| {
                        scope.spawn(|| {
                            let mut own: Option<Zt> = None;
                            work(&mut own)
                        })
                    })
                    .collect();
                let mut all = work(main);
                for h in handles {
                    all.extend(h.join().unwrap_or_default());
                }
                all
            });
            results.sort_by_key(|(start, _)| *start);
            if results.len() != chunks.len() {
                bail!("incomplete Bridge read chunks");
            }
            let mut ordered = Vec::with_capacity(calls.len());
            for ((start, result), (_, part)) in results.into_iter().zip(&chunks) {
                match result {
                    Ok(values) if values.len() == part.len() => ordered.extend(values),
                    Ok(_) => bail!("incomplete Bridge read chunk {start}: "),
                    Err(error) => bail!("incomplete Bridge read chunk {start}: {error}"),
                }
            }
            return Ok(ordered);
        }
        let values = match read_retry(&mut self.zt, calls) {
            Ok(values) => values,
            Err(error) => bail!(error),
        };
        if values.len() != calls.len() {
            bail!("incomplete Bridge read");
        }
        Ok(values)
    }

    fn read_one(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        self.read_zt(&[json!({"tool": tool, "arguments": arguments})])?
            .pop().context("missing Bridge archive reply")
    }

    fn read_fence(&mut self) -> Result<ReadFence> {
        let view = self.read_one("get_cards", json!({"addresses": [], "view": "text"}))?;
        ReadFence::from_view(&view)
    }

    fn close_fence(&mut self, fence: &ReadFence) -> Result<()> {
        fence.check(&self.read_one("get_cards", json!({"addresses": [], "view": "text"}))?)
    }

    fn list_trees(&mut self, fence: &ReadFence) -> Result<Vec<Value>> {
        let view = self.read_one("list_trees", json!({}))?;
        fence.check(&view)?;
        let trees = view["trees"].as_array().context("list_trees omitted its trees")?;
        Ok(trees.iter().filter(|t| t["kind"] != "connection").cloned().collect())
    }

    fn read_trees(&mut self, trees: &[&str], fence: &ReadFence) -> Result<Vec<Value>> {
        let calls: Vec<Value> = trees.iter().map(|tree| json!({"tool": "get_tree", "arguments": {"tree": tree}})).collect();
        let views = self.read_zt(&calls)?;
        let mut drifted = false;
        for view in &views {
            match fence.check(view) {
                Err(error) if error.is::<RevisionDrift>() => drifted = true,
                result => result?,
            }
        }
        if drifted {
            return Err(RevisionDrift.into());
        }
        let mut summaries = Vec::new();
        for (tree, mut detail) in trees.iter().zip(views) {
            if detail["tree"] != *tree || detail["complete"] != true {
                bail!("incomplete Bridge tree read for {tree}");
            }
            let cards = detail["cards"].as_array_mut().context("get_tree omitted its cards")?;
            summaries.append(cards);
        }
        Ok(summaries)
    }

    fn export_bridge_corpus(&mut self, trees: &[Value], fence: &ReadFence) -> Result<Vec<Value>> {
        const PROFILE: &str = "bridge_corpus";
        let mut cursor = Value::Null;
        let mut seen_cursors = HashSet::new();
        let mut total = None;
        let mut addresses = HashSet::new();
        let mut ids = HashSet::new();
        let mut cards = HashMap::<String, Vec<Value>>::new();
        loop {
            let mut page = self.read_one("export_corpus", json!({
                "profile": PROFILE, "cursor": cursor, "max_rows": CORPUS_MAX_ROWS, "max_bytes": CORPUS_MAX_BYTES,
            }))?;
            fence.check(&page)?;
            let count = page["total"].as_u64().context("Bridge corpus omitted total")?;
            let complete = page["complete"].as_bool().context("Bridge corpus omitted complete")?;
            let next = page.get("next_cursor").context("Bridge corpus omitted next_cursor")?.clone();
            let rows = page["rows"].as_array_mut().context("Bridge corpus omitted rows")?;
            let rows = std::mem::take(rows);
            if page["schema"] != 1 || page["profile"] != PROFILE
                || *total.get_or_insert(count) != count || page["returned"].as_u64() != Some(rows.len() as u64)
                || rows.len() > CORPUS_MAX_ROWS || (!complete && rows.is_empty())
            {
                bail!("inconsistent Bridge corpus page");
            }
            for row in rows {
                let at = row["address"].as_str().filter(|at| !at.is_empty()).context("Bridge corpus omitted a Card address")?;
                let id = row["card_id"].as_str().filter(|id| !id.is_empty()).context("Bridge corpus omitted a Card identity")?;
                let tree = row["tree"].as_str().filter(|tree| !tree.is_empty()).context("Bridge corpus omitted a Card tree")?;
                if !addresses.insert(at.to_owned()) || !ids.insert(id.to_owned()) {
                    bail!("duplicate Bridge corpus address or identity at {at}");
                }
                if !row["links"].is_array() || !row["kinds"].is_object() || !row["inbound"].is_u64()
                    || ["workspace", "kind", "title", "type", "excerpt"].iter().any(|field| !row[*field].is_string())
                    || ["facet", "emphasis", "level", "form", "parent", "edge", "restatement", "term"]
                        .iter().any(|field| row.get(*field).is_none())
                {
                    bail!("incomplete Bridge corpus Card {at}");
                }
                cards.entry(tree.to_owned()).or_default().push(row);
            }
            let returned = addresses.len() as u64;
            if complete {
                if !next.is_null() || returned != count {
                    bail!("incomplete Bridge corpus export");
                }
                return corpus_in_tree_order(trees, cards);
            }
            let token = next.as_str().filter(|token| !token.is_empty()).context("invalid Bridge corpus cursor")?;
            if returned >= count || !seen_cursors.insert(token.to_owned()) {
                bail!("Bridge corpus cursor did not advance toward its total");
            }
            cursor = next;
        }
    }

    /// The text projection retains the exact authored body and links. Fetch the model
    /// projection only for model endpoints, on the same fenced view.
    fn read_endpoints(
        &mut self, addresses: &[String], fence: &ReadFence, required: bool, models: bool,
    ) -> Result<Vec<Value>> {
        let mut cards = Vec::new();
        for chunk in addresses.chunks(CHUNK) {
            let mut args = json!({"addresses": chunk, "view": "text"});
            if self.zt.as_ref().is_some_and(|zt| zt.supports_corpus_export()) {
                args["canonical_links"] = json!(true);
            }
            let view = self.read_one("get_cards", args)
                .context("Bridge endpoint read failed")?;
            fence.check(&view)?;
            cards.extend(decode_endpoints(view, chunk, required)?);
        }
        if models {
            self.attach_endpoint_models(&mut cards, fence)?;
        }
        Ok(cards)
    }

    fn read_full_models(&mut self, addresses: &[String], fence: &ReadFence) -> Result<HashMap<String, (Value, Value)>> {
        let mut models = HashMap::new();
        for chunk in addresses.chunks(CHUNK) {
            let zt = self.zt.as_mut().context("Bridge archive client is missing")?;
            let (read, identity) = zt.cards_with_identity(chunk, "full").context("Bridge model endpoint read failed")?;
            fence.check(&json!({"archive_identity": identity, "archive_revision": read.archive_revision}))?;
            for mut card in read.cards {
                let at = field_of(&card, "requested");
                if card["requested"] != card["address"] {
                    bail!("Bridge archive changing view: model endpoint moved at {at}");
                }
                models.insert(at, (card["card_id"].take(), card["model"].take()));
            }
        }
        Ok(models)
    }

    fn attach_endpoint_models(&mut self, cards: &mut [Value], fence: &ReadFence) -> Result<()> {
        let models = || cards.iter().filter(|card| card["type"] == "model");
        let parts = canon::sort_unique_cs(models().filter(|card| truthy(&card["facet"])).map(|card| field_of(card, "address")));
        // A Part can prefer a head reached by a Link in another tree. The full bulk
        // projection supplies that preference even when none of our endpoints is its head.
        let mut full = self.read_full_models(&parts, fence)?;
        let mut groups = std::collections::BTreeMap::<&str, std::collections::BTreeSet<&str>>::new();
        for card in models() {
            let at = card["address"].as_str().context("Bridge Model endpoint omitted its address")?;
            if let Some((_, part)) = full.get(at) {
                if let Some(head) = part["head"]["address"].as_str() {
                    groups.entry(head.split('/').next().expect("head address")).or_default().insert(head);
                }
            } else {
                let tree = card["tree"].as_str().context("Bridge Model endpoint omitted its tree")?;
                groups.entry(tree).or_default().insert(at);
            }
        }
        let mut heads = HashMap::new();
        for (tree, addresses) in groups {
            let reports = self.read_model_heads(tree, &addresses.into_iter().collect::<Vec<_>>(), fence)?;
            heads.extend(reports.into_iter().map(|model| (field_of(&model["head"], "address"), model)));
        }
        let unresolved = canon::sort_unique_cs(models().map(|card| field_of(card, "address"))
            .filter(|at| !heads.contains_key(at) && !full.contains_key(at)));
        full.extend(self.read_full_models(&unresolved, fence)?);
        for card in cards.iter_mut().filter(|card| card["type"] == "model") {
            let at = field_of(card, "address");
            if let Some((id, raw)) = full.get(&at) {
                if id != &card["card_id"] {
                    bail!("Bridge archive changing view: model endpoint identity changed at {at}");
                }
                let head = field_of(&raw["head"], "address");
                card["model"] = if let Some(model) = heads.get(&head) {
                    if apply::model_shape(raw) != apply::model_shape(model) || model_setting(raw) != model_setting(model) {
                        return Err(refuse(format!("conflicting Bridge model shapes for {head}")));
                    }
                    model.clone()
                } else {
                    raw.clone()
                };
            } else {
                let model = &heads[&at];
                if let Some(id) = model["head"]["card_id"].as_str() && card["card_id"] != id {
                    bail!("Bridge archive changing view: model endpoint identity changed at {at}");
                }
                card["model"] = model.clone();
            }
        }
        Ok(())
    }

    fn read_model_heads(&mut self, tree: &str, heads: &[&str], fence: &ReadFence) -> Result<Vec<Value>> {
        let Some(zt) = self.zt.as_mut() else { bail!("Bridge archive client is missing") };
        let mut models = Vec::new();
        // Some endpoint projections cannot be served by the bulk tool. Keep its normal
        // size backoff and fall back only for explicitly missing or oversized endpoints.
        for chunk in heads.chunks(CHUNK) {
            let mut pending = chunk.to_vec();
            while !pending.is_empty() {
                let mut unavailable = Vec::new();
                let result = audit::read_tree_models(tree, &pending, CHUNK, Some(fence.revision), true, &mut |tool, args| {
                    let singleton = args["heads"].as_array().filter(|heads| heads.len() == 1).map(|heads| s(&heads[0]));
                    let reply = zt.request(tool, args)?;
                    let view = reply_json(&reply).ok();
                    if reply_error(&reply).is_none() {
                        let view = view.as_ref().context("Bridge model read omitted its view")?;
                        fence.check(view)?;
                        unavailable.extend(ps_items(&view["missing"]).iter().map(s));
                    } else if view.is_some_and(|v| v["code"] == "read_limit") {
                        unavailable.extend(singleton);
                    }
                    Ok(reply)
                });
                match result {
                    Ok(Some(reports)) => {
                        models.extend(reports);
                        break;
                    }
                    Ok(None) => return Ok(models),
                    Err(error) => {
                        let before = pending.len();
                        pending.retain(|at| !unavailable.iter().any(|missing| missing.as_str() == *at));
                        if pending.len() == before {
                            return Err(error);
                        }
                    }
                }
            }
        }
        Ok(models)
    }

    /// Load the frozen plan, its Citation key, and its content fingerprint.
    fn load_plan(&self) -> Result<Arc<Value>> {
        let path = Path::new(&self.plan_file);
        if !path.is_file() {
            bail!("Cannot find path '{}' because it does not exist.", self.plan_file);
        }
        // Match Read-Json's errors and decoding. Hash the actual read, even when metadata matches.
        let bytes = std::fs::read(path).map_err(|error| anyhow::anyhow!("{error}"))?;
        let len = bytes.len();
        let canonical_path = path.canonicalize().ok();
        let sha256 = canon::sha256_hex(&bytes);
        let cached = canonical_path.as_ref().and_then(|path| {
            let mut cache = PLAN_CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let at = cache.iter().position(|entry| &entry.path == path && entry.sha256 == sha256)?;
            let entry = cache.remove(at)?;
            let value = Arc::clone(&entry.value);
            cache.push_back(entry);
            Some(value)
        });
        let hit = cached.is_some();
        let value = match cached {
            Some(value) => value,
            None => Arc::new(canon::parse_json(&String::from_utf8_lossy(&bytes))?),
        };
        drop(bytes);
        let key = get(&value, "citation_key");
        if !bridge_schema(&value)
            || key.as_str().is_none_or(|key| key.trim().is_empty())
            || (!self.key.is_empty() && !ceq(key, &self.key))
        {
            return Err(refuse("invalid plan schema or Citation key"));
        }
        if !self.pointer_plan_id.is_empty() && value["plan_id"] != self.pointer_plan_id {
            return Err(refuse("mismatched Bridge generation: plan_id differs from current.json"));
        }
        if !hit {
            if !ceq(get(&value, "plan_id"), &format!("p-{}", canon::content_hash(&value, &["plan_id", "created_at"]))) {
                return Err(refuse("plan fingerprint does not match its frozen content"));
            }
            validate_model_refs(&value)?;
            if let Some(path) = canonical_path {
                let mut cache = PLAN_CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                cache.retain(|entry| entry.path != path);
                let mut retained_bytes: usize = cache.iter().map(|entry| entry.bytes).sum();
                // Keep the newest generation even if it alone exceeds the byte budget.
                while !cache.is_empty() && (cache.len() >= PLAN_CACHE_ENTRIES || retained_bytes.saturating_add(len) > PLAN_CACHE_BYTES) {
                    if let Some(entry) = cache.pop_front() {
                        retained_bytes -= entry.bytes;
                    }
                }
                cache.push_back(CachedPlan { path, sha256, bytes: len, value: Arc::clone(&value) });
            }
        }
        Ok(value)
    }

    fn frozen_work(work: &str, key: &str) -> Result<Self> {
        let mut bridge = Self { work: full_path(work), key: key.into(), ..Self::default() };
        bridge.init_paths()?;
        Ok(bridge)
    }

    fn frozen_assignment<'a>(plan: &'a Value, id: &str) -> Result<&'a Value> {
        if !JOB_ID.is_match(id) {
            return Err(refuse(format!("invalid job id `{id}`")));
        }
        let jobs = plan["jobs"].as_array().context("invalid frozen job list")?;
        let mut matches = jobs.iter().filter(|job| job["id"] == id);
        let assignment = matches.next().ok_or_else(|| refuse(format!("job `{id}` is not in the frozen plan")))?;
        if matches.next().is_some() {
            return Err(refuse(format!("job `{id}` is repeated in the frozen plan")));
        }
        Ok(assignment)
    }

    fn precheck(&self, lines: &mut Vec<String>) -> Result<i32> {
        let plan = self.load_plan()?;
        let jobs = if self.jobs.is_empty() { vec![self.job.as_str()] } else { self.jobs.split(',').map(str::trim).collect() };
        let mut seen = HashSet::new();
        let mut assignments = Vec::new();
        for &job in &jobs {
            if !seen.insert(job) {
                return Err(refuse(format!("repeated job id `{job}`")));
            }
            assignments.push(Self::frozen_assignment(&plan, job)?);
        }
        let mut blocking = Vec::new();
        let mut advisories = Vec::new();
        for (job, assignment) in jobs.iter().zip(assignments) {
            let path = self.job_path("out", job, "json");
            match canon::read_json(&path) {
                Ok(answer) => {
                    let checked = answer::test_answer(&answer, &plan, assignment)?;
                    blocking.extend(checked.faults);
                    advisories.extend(checked.advisories);
                }
                Err(error) => blocking.push(format!("BR1 {job} {}", LINE_BREAKS.replace_all(&message(&error), " "))),
            }
        }
        let n = blocking.len();
        let advice = advisories.len();
        lines.extend(blocking);
        lines.extend(advisories);
        lines.push(format!("faults: {n}"));
        let mut summary = json!({"ok": n == 0, "step": "precheck", "jobs": jobs, "faults": n,
            "advisories": advice, "status": if n == 0 { "done" } else { "failed" }});
        if jobs.len() == 1 {
            summary["job"] = json!(jobs[0]);
        }
        lines.push(ps::json_compact(&summary));
        Ok(if n == 0 { 0 } else { 1 })
    }

    fn lookup(&self, job: &str, source: &str, addresses: &str, max_bytes: usize) -> Result<String> {
        let plan = self.load_plan()?;
        let mut wanted_sources = Vec::new();
        if !job.is_empty() {
            wanted_sources.extend(ps_items(&Self::frozen_assignment(&plan, job)?["sources"]).iter().map(s));
        }
        if !source.is_empty() {
            wanted_sources.push(source.into());
        }
        let mut wanted = Vec::new();
        let mut sources = Vec::new();
        for at in canon::sort_unique_cs(wanted_sources) {
            let entry = frozen_source(&plan, &at)?;
            wanted.push(at);
            wanted.extend(ps_items(&entry["candidates"]).iter().map(|c| field_of(c, "address")));
            sources.push(entry.clone());
        }
        if !addresses.is_empty() {
            for at in addresses.split(',').map(str::trim) {
                if at.is_empty() {
                    return Err(refuse("-Addresses requires nonempty comma-separated Card addresses"));
                }
                wanted.push(at.into());
            }
        }
        if wanted.is_empty() {
            return Err(refuse("lookup needs -Job, -Source or -Addresses"));
        }
        let addresses = canon::sort_unique_cs(wanted);
        let mut cards = Map::new();
        for at in &addresses {
            let card = frozen_card(&plan, at)?;
            let fields = ["address", "workspace", "book", "tree", "kind", "type", "category",
                "form", "level", "facet", "title", "fingerprint", "body"];
            let evidence = fields.into_iter().filter_map(|field| {
                card.get(field).map(|value| (field.to_string(), value.clone()))
            }).collect();
            cards.insert(at.clone(), Value::Object(evidence));
        }
        let result = json!({"ok":true, "step":"lookup", "plan_id":plan["plan_id"], "sources":sources, "cards":cards, "truncated":false});
        bounded_lookup(result, &addresses, max_bytes)
    }

    /// `Ensure-PlanFiles`: refresh worker instructions and materialize missing or stale job packets.
    fn ensure_plan_files(&self, plan: &Value) -> Result<()> {
        let job_work = self.job_directory();
        for dir in [self.work.clone(), ps::join_path(job_work, "jobs"), ps::join_path(job_work, "out"), ps::join_path(&self.work, "tmp")] {
            std::fs::create_dir_all(&dir)?;
        }
        let instructions = ps::join_path(&self.work, "dsh-bridge-instructions.zh.md");
        let current = util::read_text(ps::join_path(&scripts_dir(), "dsh-bridge-instructions.zh.md"))?;
        if !ps::exists(&instructions) || std::fs::read(&instructions)?.as_slice() != current.as_bytes() {
            util::write_atomic(&instructions, &current)?;
        }
        let allow = ps::join_path(&self.work, "read-only.allow.txt");
        if !ps::exists(&allow) {
            std::fs::write(&allow, "")?;
        }
        let plan_header = format!("Plan: {}", field_of(plan, "plan_id"));
        for entry in ps_items(get(plan, "jobs")) {
            let id = field_of(&entry, "id");
            let path = self.job_path("jobs", &id, "md");
            if ps::exists(&path) {
                let packet = util::read_text(&path)?;
                let mut header = packet.lines().skip(2);
                if header.next() == Some(PROJECTION_HEADER) && header.next() == Some(plan_header.as_str()) {
                    continue;
                }
            }
            util::write_atomic(&path, &self.job_text(plan, &entry))?;
        }
        Ok(())
    }

    /// The text of one judge job file.
    fn job_text(&self, plan: &Value, entry: &Value) -> String {
        let id = field_of(entry, "id");
        let cards = get(plan, "cards");
        let mut text = format!(
            "# Bridge job {id}\n\n{PROJECTION_HEADER}\nPlan: {}\nProfile: {}\nSnapshot: {}\nOutput: {}\nOwner: Xingtong Chen\n",
            field_of(plan, "plan_id"),
            field_of(plan, "profile"),
            ps_literal(&self.plan_file),
            ps_literal(&self.job_path("out", &id, "json"))
        );
        let mut targets = Vec::new();
        let mut local_ids = HashMap::new();
        for address in ps_items(get(entry, "sources")) {
            let address = s(&address);
            let source = cards.get(&address).cloned().unwrap_or(Value::Null);
            let candidates = ps_items(get(plan, "sources")).into_iter().find(|p| ceq(get(p, "address"), &address)).map(|p| get(&p, "candidates").clone()).unwrap_or(Value::Null);
            text.push_str(&format!(
                "\n## Source {address} — {} ({}, {})\n{}\n\nCandidates:\n",
                field_of(&source, "title"),
                field_of(&source, "type"),
                field_of(&source, "form"),
                field_of(&source, "body")
            ));
            for candidate in ps_items(&candidates) {
                let at = field_of(&candidate, "address");
                let Some(c) = cards.get(&at).filter(|card| card.is_object()) else { continue };
                let local_id = local_ids.entry(at.clone()).or_insert_with(|| {
                    targets.push((at.clone(), c));
                    targets.len()
                });
                let via: Vec<String> = ps_items(get(&candidate, "via")).iter().map(s).collect();
                text.push_str(&format!("- C{:02} {at}; via={}\n", *local_id, via.join(",")));
            }
        }
        text.push_str("\n## 冻结候选卡片\n");
        let metadata: Vec<_> = targets.iter().map(|(_, card)| CANDIDATE_FIELDS.map(|field| field_of(card, field))).collect();
        let mut counts = HashMap::new();
        for value in metadata.iter().flatten().map(String::as_str) {
            *counts.entry(value).or_insert(0) += 1;
        }
        let mut dictionary = HashMap::new();
        if !targets.is_empty() {
            text.push_str("\n元数据依次为 workspace、book、type、form、facet。M 编号引用本任务的字典，null 表示空值。\n");
        }
        for value in metadata.iter().flatten().map(String::as_str) {
            if !value.is_empty() && counts[value] > 1 && !dictionary.contains_key(value) {
                let key = dictionary.len() + 1;
                dictionary.insert(value, key);
                text.push_str(&format!("- M{key} = {}\n", json!(value)));
            }
        }
        for (index, ((address, card), fields)) in targets.into_iter().zip(&metadata).enumerate() {
            let values = fields.iter().map(|value| match dictionary.get(value.as_str()) {
                Some(key) => format!("M{key}"),
                None if value.is_empty() => "null".into(),
                None => json!(value).to_string(),
            }).collect::<Vec<_>>().join(", ");
            text.push_str(&format!(
                "\n### C{:02} {address} — {}\n\n元数据：[{values}]\n\n{}\n\n证据：cards[{}].body\n",
                index + 1,
                field_of(card, "title"),
                candidate_digest(&field_of(card, "body")),
                json!(address)
            ));
        }
        text.push_str(&format!(
            "\nSELF-CHECK: zt-digest bridge -Step precheck -Staging {} -CitationKey {} -Work {} -Job {id}\n",
            ps_literal(&self.staging),
            ps_literal(&self.key),
            ps_literal(&self.work)
        ));
        text
    }

    /// `Plan-Result`: the plan step's last line; the jobs whose answer does not pass yet.
    fn plan_result(&self, plan: &Value) -> Result<Value> {
        let mut jobs: Vec<Value> = Vec::new();
        let resume_judges = if ps::exists(&self.proposal_file) {
            let report = self.load_published_with_plan(Some(plan))?;
            report::judge_incomplete(&report) && !report::has_apply_journal(&self.get_state(&report)?)
        } else {
            true
        };
        if resume_judges {
            self.ensure_plan_files(plan)?;
            for entry in ps_items(get(plan, "jobs")) {
                let id = field_of(&entry, "id");
                let answer = self.job_path("out", &id, "json");
                if ps::exists(&answer)
                    && let Ok(check) = canon::read_json(&answer).and_then(|a| answer::test_answer(&a, plan, &entry))
                    && check.faults.is_empty()
                {
                    continue;
                }
                jobs.push(json!({
                    "id": get(&entry, "id"),
                    "files": [ps::join_path(&self.work, "dsh-bridge-instructions.zh.md"), self.job_path("jobs", &id, "md")],
                    "prompt": JOB_PROMPT
                }));
            }
        }
        Ok(json!({ "ok": true, "step": "plan", "status": "done", "plan_id": get(plan, "plan_id"),
                   "key": self.key, "work": self.work, "plan_path": self.plan_file, "renewed": !plan["renewal"].is_null(),
                   "selected": plan["counts"]["selected"],
                   "no_candidates": ps_count(get(plan, "no_candidates")), "jobs": jobs }))
    }

    /// The options a plan freezes.
    fn options(&self) -> Value {
        json!({ "max_sources": self.max_sources, "candidates": self.candidates, "books": self.books })
    }

    fn read_corpus(&mut self, archive_id: &mut Option<String>) -> Result<Corpus> {
        let fence = self.read_fence()?;
        fence.pin(archive_id)?;
        let trees = self.list_trees(&fence)?;
        let names = trees.iter().map(|t| t["tree"].as_str().context("list_trees omitted a tree name"))
            .collect::<Result<Vec<_>>>()?;
        let summaries = if self.zt.as_ref().is_some_and(|zt| zt.supports_corpus_export()) {
            self.export_bridge_corpus(&trees, &fence)?
        } else {
            self.read_trees(&names, &fence)?
        };
        let index = book_of::book_index(&trees, &summaries);
        let term_cards: Vec<String> = summaries.iter()
            .filter(|c| c["workspace"] == "agent" && index.category.get(&field_of(c, "address")).is_some_and(|k| k == "terms")
                && (c["type"] != "term" || c["term_role"].as_str().is_none_or(|role| role == "list")))
            .map(|c| field_of(c, "address")).collect();
        let term_reads = self.read_endpoints(&term_cards, &fence, true, false)?;
        self.close_fence(&fence)?;
        Corpus::new(fence, trees.len(), index, summaries, &term_reads)
    }

    fn build_plan(
        &mut self, corpus: &Corpus, renewal: &Value,
        scratch: &mut CompactScratch,
    ) -> Result<Value> {
        if !corpus.index.book_set.contains(&self.key) {
            return Err(refuse("Citation key is not an existing agent Literature tree"));
        }
        for book in &self.books {
            if !corpus.index.book_set.contains(book) {
                return Err(refuse(format!("unknown target book {book}")));
            }
        }
        let renewal_sources: HashSet<_> = ps_items(get(renewal, "proposals")).iter()
            .map(|p| field_of(p, "source")).collect();
        let math = self.profile == "math";
        let priority = if math && renewal.is_null() {
            let heads: Vec<_> = corpus.summaries.iter().filter(|c| {
                let at = c["address"].as_str().unwrap_or_default();
                c["workspace"] == "agent" && corpus.index.book_of.get(at) == Some(&self.key)
                    && c["type"] == "model" && !truthy(&c["facet"]) && truthy(&c["form"])
            }).filter_map(|c| c["address"].as_str()).collect();
            let tree = self.key.clone();
            let mut models = self.read_model_heads(&tree, &heads, &corpus.fence)?;
            let served: HashSet<_> = models.iter().map(|model| field_of(&model["head"], "address")).collect();
            for at in heads.into_iter().filter(|at| !served.contains(*at)) {
                let full = self.read_one("get_card", json!({"at": at}))?;
                corpus.fence.check(&full)?;
                if full["address"] != at || full["model"]["head"]["address"] != at {
                    bail!("incomplete Bridge model head {at}");
                }
                models.push(full["model"].clone());
            }
            math_priorities(&models)
        } else {
            HashMap::new()
        };

        let mut ordered = Vec::new();
        for &i in corpus.sources_by_book.get(&self.key).into_iter().flatten() {
            let card = &corpus.summaries[i];
            let at = card["address"].as_str().unwrap_or_default();
            if !renewal.is_null() && !renewal_sources.contains(at) { continue; }
            let order = if math && renewal.is_null() {
                let Some(rank) = priority.get(at).filter(|_| answer::unit_head(card)) else { continue };
                format!("{rank:02}|{at}")
            } else {
                let inbound = if card["type"] == "idea" { i32::MAX as i64 - ps::int(get(card, "inbound"))? } else { 0 };
                format!("{:02}|{inbound:010}|{at}", source_rank(card))
            };
            ordered.push((order, card));
        }
        ordered.sort_by(|a, b| ordinal_cmp(&a.0, &b.0));
        let cut = if renewal.is_null() { (self.max_sources as usize).min(ordered.len()) } else { ordered.len() };
        let books: HashSet<&str> = self.books.iter().map(String::as_str).collect();
        let mut selected = Vec::new();
        let mut none = Vec::new();
        let mut wanted = Vec::new();
        let mut seen = HashSet::new();
        for (_, source) in &ordered[..cut] {
            let at = field_of(source, "address");
            let candidates = if renewal.is_null() {
                corpus.candidates(source, &self.key, &books, self.candidates as usize, scratch)
            } else {
                renewal_candidates(renewal, &at, corpus, &books)
            };
            if candidates.is_empty() {
                none.push(json!(at));
            }
            for endpoint in std::iter::once(at.clone()).chain(candidates.iter().map(|c| field_of(c, "address"))) {
                if seen.insert(endpoint.clone()) {
                    wanted.push(endpoint);
                }
            }
            selected.push(json!({"address": at, "candidates": candidates}));
        }

        let mut cards = Map::new();
        let mut model_shapes = Map::new();
        for card in self.read_endpoints(&wanted, &corpus.fence, true, true)? {
            let address = field_of(&card, "requested");
            let summary = corpus.summary(&address);
            if summary["card_id"].is_string() && card["card_id"] != summary["card_id"] {
                bail!("selected Card identity changed during planning: {address}");
            }
            for name in ["address", "workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title"] {
                if !ceqv(get(&card, name), get(summary, name)) {
                    bail!("selected Card changed during planning: {address} {name}");
                }
            }
            let mut record = endpoint(&card, &corpus.index);
            record["kinds"] = get(summary, "kinds").clone();
            freeze_model(&mut record, &Value::Null, &mut model_shapes)?;
            cards.insert(address, record);
        }
        let mut carriers = HashSet::new();
        let key = json!(self.key);
        for entry in &selected {
            let source = entry["address"].as_str().expect("selected source");
            for candidate in entry["candidates"].as_array().expect("selected candidates") {
                let at = candidate["address"].as_str().expect("candidate address");
                let (new, earlier) = pair_directions(source, at, &cards[source], &cards[at], &key, renewal);
                if new && !(cards[source]["type"] == "model" && truthy(&cards[at]["facet"])) {
                    carriers.insert(source);
                }
                if earlier {
                    carriers.insert(at);
                }
            }
        }
        let carrier_settings: Vec<_> = canon::sort_unique_cs(carriers.into_iter().map(str::to_owned))
            .iter().map(|at| {
                let card = &cards[at];
                let shape = card["model_ref"].as_str().and_then(|head| model_shapes.get(head)).unwrap_or(&Value::Null);
                (field_of(card, "book"), model_setting(shape).to_owned())
            }).collect();
        let settings = canon::sort_unique_cs(carrier_settings.iter().map(|(_, at)| at)
            .filter(|at| !at.is_empty() && !cards.contains_key(at.as_str()) && !corpus.term_cards.contains_key(at.as_str()))
            .cloned());
        for card in self.read_endpoints(&settings, &corpus.fence, false, false)? {
            // A missing or moved setting is unavailable at its frozen address.
            if card["requested"] == card["address"] {
                let mut setting = endpoint(&card, &corpus.index);
                freeze_model(&mut setting, &Value::Null, &mut model_shapes)?;
                cards.insert(field_of(&card, "address"), setting);
            }
        }
        self.close_fence(&corpus.fence)?;
        let mut term_tables = Map::new();
        for (book, setting) in carrier_settings {
            insert_setting(&mut cards, &corpus.term_cards, &setting);
            retain_fallback(&mut cards, &corpus.term_cards, &corpus.term_tables, &mut term_tables, &book, &setting);
        }
        let with: Vec<&Value> = selected.iter().filter(|s| ps_count(get(s, "candidates")) > 0).collect();
        let jobs: Vec<Value> = with.chunks(12).enumerate().map(|(k, part)| {
            json!({"id": format!("br-{:03}", k + 1), "sources": part.iter().map(|s| get(s, "address")).collect::<Vec<_>>()})
        }).collect();
        let omitted: Vec<Value> = ordered[cut..].iter().map(|(_, c)| json!({"address": get(c, "address"), "title": get(c, "title")})).collect();
        let book_title = corpus.by_address.get(&self.key).map(|&i| field_of(&corpus.summaries[i], "title")).unwrap_or_default();
        let empty_reason = if cut > 0 { "" }
        else if !renewal.is_null() { "No unresolved source remains eligible." }
        else if math { "No qualifying mathematical unit head: theory main results/objects, definitions, or units with load at least two." }
        else { "No eligible substantive source Card for this book." };
        let mut plan = json!({
            "schema": 2, "citation_key": self.key, "profile": self.profile, "options": self.options(),
            "counts": {"eligible": ordered.len(), "selected": cut, "omitted": ordered.len() - cut},
            "cards": cards, "model_shapes": model_shapes, "term_tables": term_tables, "sources": selected,
            "jobs": jobs, "no_candidates": none, "omitted_sources": omitted, "book_title": book_title,
            "read_coverage": {"archive_identity": corpus.fence.identity, "archive_revision": corpus.fence.revision,
                              "trees": corpus.tree_count, "summaries": corpus.summaries.len(), "endpoints": wanted.len(),
                              "term_tables": corpus.term_cards.len(), "model_settings": settings.len(), "complete": true},
            "empty_reason": empty_reason
        });
        if !renewal.is_null() {
            plan["renewal"] = renewal.clone();
        }
        validate_model_refs(&plan)?;
        plan["plan_id"] = json!(format!("p-{}", canon::hash_value(&plan)));
        plan["created_at"] = json!(canon::utc_now_o());
        Ok(plan)
    }

    fn setup_work(&mut self) -> Result<()> {
        self.staging = full_path(&self.staging);
        if self.work.is_empty() {
            self.work = ps::join_path(&self.staging, "bridge");
        }
        self.work = full_path(&self.work);
        let manifest = ps::join_path(&self.staging, "manifest.json");
        if ps::exists(&manifest) && !ceq(get(&canon::read_json(&manifest)?, "citation_key"), &self.key) {
            return Err(refuse("manifest Citation key disagrees with request"));
        }
        Ok(())
    }

    fn work_lock(&self) -> Result<std::fs::File> {
        std::fs::create_dir_all(&self.work)?;
        apply::open_lock(&ps::join_path(&self.work, "apply.lock"))
            .map_err(|_| refuse("another apply or plan owns this report lock"))
    }

    fn init_paths(&mut self) -> Result<()> {
        let pointer = ps::join_path(&self.work, "current.json");
        if ps::exists(&pointer) {
            self.current = canon::read_json(&pointer)?;
            self.bind_current_paths()?;
        } else {
            self.current = Value::Null;
            self.plan_file = ps::join_path(&self.work, "plan.json");
            self.proposal_file = ps::join_path(&self.work, "proposals.json");
            self.pointer_plan_id.clear();
            self.pointer_report_id.clear();
            self.pointer_has_plan = false;
            self.pointer_state_path = None;
        }
        self.job_work = if self.has_history() {
            Path::new(&self.plan_file).parent().context("missing Bridge plan directory")?.display().to_string()
        } else {
            self.work.clone()
        };
        Ok(())
    }

    fn bind_current_paths(&mut self) -> Result<()> {
        let work = Path::new(&self.work);
        let (plan, report) = current_artifact_paths(work, &self.current)?;
        let state_path = pointer_field(&self.current, "state_path")?;
        self.pointer_plan_id = pointer_field(&self.current, "plan_id")?.to_owned();
        self.pointer_report_id = pointer_field(&self.current, "report_id")?.to_owned();
        self.pointer_has_plan = true;
        self.pointer_state_path = (!state_path.is_empty()).then(|| work.join(state_path).display().to_string());
        self.plan_file = plan.display().to_string();
        self.proposal_file = report.map(|path| path.display().to_string()).unwrap_or_default();
        Ok(())
    }

    fn has_history(&self) -> bool {
        self.current["history"].as_array().is_some_and(|history| !history.is_empty())
    }

    fn job_directory(&self) -> &str {
        if self.job_work.is_empty() { &self.work } else { &self.job_work }
    }

    fn job_path(&self, folder: &str, id: &str, extension: &str) -> String {
        Path::new(self.job_directory()).join(folder).join(format!("{id}.{extension}")).display().to_string()
    }

    fn save_pointer(&self) -> Result<()> {
        save_bridge_json(&ps::join_path(&self.work, "current.json"), &self.current)
    }

    fn stage_plan(&self, plan: Value) -> Result<StagedPlan> {
        let text = ps::json_pretty(&plan);
        let id = field_of(&plan, "plan_id");
        let renewed = !plan["renewal"].is_null();
        drop(plan);
        let mut file = tempfile::Builder::new().prefix(".bridge-plan-").tempfile_in(&self.work)?;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        Ok(StagedPlan { file, id, renewed, sha256: canon::sha256_hex(text.as_bytes()) })
    }

    fn validate_existing_plan(path: &str, id: &str) -> Result<()> {
        let existing = canon::read_json(path)?;
        if existing["plan_id"].as_str() != Some(id)
            || id != format!("p-{}", canon::content_hash(&existing, &["plan_id", "created_at"]))
        {
            bail!("Bridge immutable artifact already exists with different content: {path}");
        }
        Ok(())
    }

    fn install_staged_plan(file: tempfile::NamedTempFile, path: &str, id: &str) -> Result<()> {
        if ps::exists(path) {
            return Self::validate_existing_plan(path, id);
        }
        match file.persist_noclobber(path) {
            Ok(_) => Ok(()),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => Self::validate_existing_plan(path, id),
            Err(error) => Err(error.error.into()),
        }
    }

    fn publish_staged_plan(&mut self, staged: StagedPlan) -> Result<Value> {
        let StagedPlan { mut file, id, renewed, sha256 } = staged;
        let mut bytes = Vec::new();
        file.as_file_mut().rewind()?;
        file.as_file_mut().read_to_end(&mut bytes)?;
        if canon::sha256_hex(&bytes) != sha256 {
            return Err(refuse("plan fingerprint does not match its frozen content"));
        }
        let dir = Path::new(&self.work).join("plans").join(&id);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("plan.json").display().to_string();
        Self::install_staged_plan(file, &path, &id)?;
        let mut history = ps_items(get(&self.current, "history"));
        if renewed {
            history.push(self.report_history_entry()?);
        }
        self.current = json!({
            "plan_id": id, "plan_path": path, "report_id": null, "report_path": null,
            "state_path": null, "history": history,
        });
        self.bind_current_paths()?;
        self.job_work = if renewed { dir.display().to_string() } else { self.work.clone() };
        // Only job rendering and replay checks need the parsed plan after publication.
        let plan: Value = serde_json::from_slice(&bytes)?;
        if plan["schema"] == 1 && !self.has_history() {
            let legacy = ps::join_path(&self.work, "plan.json");
            if ps::exists(&legacy) {
                Self::validate_existing_plan(&legacy, &id)?;
            } else {
                let mut copy = tempfile::NamedTempFile::new_in(&self.work)?;
                copy.write_all(&bytes)?;
                copy.as_file().sync_all()?;
                Self::install_staged_plan(copy, &legacy, &id)?;
            }
        }
        self.save_pointer()?;
        drop(bytes);
        self.plan_result(&plan)
    }

    fn stage_plan_batch(
        books: &mut [Self], pending: &[(usize, Value)], mut client: Option<Zt>,
        mut build: impl FnMut(&mut Self, &Value) -> Result<Value>,
        close_fence: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<Vec<(usize, StagedPlan)>> {
        let mut staged = Vec::with_capacity(pending.len());
        for (i, renewal) in pending {
            let book = &mut books[*i];
            book.zt = client.take();
            let plan = build(book, renewal);
            client = book.zt.take();
            staged.push((*i, book.stage_plan(plan?)?));
        }
        if let Some((first, _)) = pending.first() {
            let book = &mut books[*first];
            book.zt = client;
            let closed = close_fence(book);
            drop(book.zt.take());
            closed?;
        }
        // The unpublished temporary files are removed if a build or the fence returns an error.
        Ok(staged)
    }

    fn plan_batch(books: &mut [Self]) -> Result<Vec<Value>> {
        for book in books.iter_mut() {
            book.setup_work()?;
        }
        let mut works = HashSet::new();
        for book in books.iter() {
            if !works.insert(book.work.to_lowercase()) {
                return Err(refuse("duplicate Bridge batch work folder"));
            }
        }
        let _locks = books.iter().map(Self::work_lock).collect::<Result<Vec<_>>>()?;
        let mut pending = Vec::new();
        let mut results = vec![Value::Null; books.len()];
        for (i, book) in books.iter_mut().enumerate() {
            book.init_paths()?;
            let renewal = book.renewal_input()?;
            if renewal.is_null() && ps::exists(&book.plan_file) {
                let plan = book.load_plan()?;
                if !ceq(get(&plan, "profile"), &book.profile)
                    || canon::canonical_json(get(&plan, "options")) != canon::canonical_json(&book.options())
                {
                    return Err(refuse(format!("frozen plan inputs differ for {}; use a fresh output folder", book.key)));
                }
                results[i] = book.plan_result(&plan)?;
            } else {
                pending.push((i, renewal));
            }
        }
        if let Some((first, _)) = pending.first() {
            let staged = retry_view(|archive_id| {
                let corpus = books[*first].read_corpus(archive_id)?;
                let client = books[*first].zt.take();
                let mut scratch = CompactScratch::default();
                Self::stage_plan_batch(books, &pending, client, |book, renewal| {
                    let mut renewal = renewal.clone();
                    if !renewal.is_null() {
                        if let Some(id) = renewal["archive_identity"]["id"].as_str()
                            && !ceq(&corpus.fence.identity["id"], id)
                        {
                            bail!("Bridge report belongs to a different archive");
                        }
                        let pairs = ps_items(&renewal["verified_prior"]);
                        renewal["verified_prior"] = json!(report::distinct_pairs(pairs.into_iter().filter(|pair| {
                            apply::prior_relation(pair, |at| corpus.summary_opt(at))
                        })));
                    }
                    book.build_plan(&corpus, &renewal, &mut scratch)
                }, |book| book.close_fence(&corpus.fence))
            })?;
            // Fail closed before publishing any new plan if any read changed views.
            for (i, plan) in staged {
                results[i] = books[i].publish_staged_plan(plan)?;
            }
        }
        Ok(results)
    }

    /// The steps after the parameters are bound (the script's `try` block). Returns the lines
    /// to print and the exit code.
    fn run(&mut self, lines: &mut Vec<String>) -> Result<i32> {
        if self.step == "project" {
            let projected = self.project()?;
            lines.push(ps::json_compact(&projected));
            return Ok(0);
        }
        if self.step == "plan" {
            let result = Self::plan_batch(std::slice::from_mut(self))?;
            lines.push(ps::json_compact(&result[0]));
            return Ok(0);
        }
        self.setup_work()?;
        let _lock = if self.step == "report" || (self.step == "apply" && self.apply) {
            Some(self.work_lock()?)
        } else {
            None
        };
        self.init_paths()?;
        if self.step == "precheck" {
            return self.precheck(lines);
        }
        if self.step == "report" {
            let published = if ps::exists(&self.proposal_file) {
                let plan = self.pointer_has_plan.then(|| self.load_plan()).transpose()?;
                let report = self.load_published_with_plan(plan.as_deref())?;
                if report::judge_incomplete(&report) && !report::has_apply_journal(&self.get_state(&report)?) {
                    let plan = match plan { Some(plan) => plan, None => self.load_plan()? };
                    self.publish_report(&plan)?
                } else {
                    report
                }
            } else {
                self.publish_report(self.load_plan()?.as_ref())?
            };
            let path = self.immutable_report_path(&published)?;
            let state = self.get_state(&published)?;
            self.render_report(&published, &state)?;
            let mut summary = self.report_summary(&published, &state, "report");
            summary["report_path"] = json!(path);
            lines.push(ps::json_compact(&summary));
            return Ok(0);
        }
        if self.step == "apply" {
            let published = self.load_published()?;
            if self.apply && published["status"] != "done" && !report::has_apply_journal(&self.get_state(&published)?) {
                return Err(refuse("Bridge judging must complete before apply"));
            }
            let chosen = self.select_proposals(&published)?;
            if self.apply {
                // The script also read the preview's context here and did not use it with -Apply:
                // apply reads its own context under the lock, so the tool reads the trees once less.
                let state = self.apply_selected(&chosen, &published)?;
                let mut summary = self.report_summary(&published, &state, "apply");
                let report_path = self.immutable_report_path(&published)?;
                summary["report_path"] = json!(report_path);
                // A prepared run binds the verified outcomes to the report's immutable path.
                summary["complete"] = json!(summary["status"] == "done");
                if summary["complete"] == true && ps::exists(&ps::join_path(&self.staging, "ledger.sqlite3")) {
                    let published = crate::finalize::publish_bridge_stage(&self.staging, &report_path)?;
                    if published["complete"].is_boolean() {
                        summary["complete"] = published["complete"].clone();
                    }
                    summary["publication"] = json!({"unit": published["unit"], "revision": published["revision"],
                        "coverage": published["coverage"], "bridge_counts": published["bridge_counts"]});
                }
                lines.push(ps::json_compact(&summary));
                return Ok(0);
            }
            let state = self.get_state(&published)?;
            let mut wanted: Vec<String> = Vec::new();
            for bridge in &chosen {
                for at in [field_of(bridge, "carrier"), field_of(bridge, "target")] {
                    if !wanted.contains(&at) {
                        wanted.push(at);
                    }
                }
            }
            let ctx = self.current_context(&wanted)?;
            ctx.check_archive(&published)?;
            let outcomes = self.selection_states(&chosen, &published, &state, &ctx);
            let mut summary = self.report_summary(&published, &state, "apply");
            summary["preview"] = json!(true);
            summary["counts"]["selected"] = json!(chosen.len());
            let blocked = outcomes.iter().any(|o| cin(get(o, "status"), &["stale", "conflict", "written_unverified"]));
            summary["outcomes"] = Value::Array(outcomes);
            if blocked {
                summary["ok"] = json!(false);
                summary["status"] = json!("partial");
            }
            lines.push(ps::json_compact(&summary));
            return Ok(0);
        }
        unreachable!("validated Bridge step")
    }

    /// `Project-Context`: the endpoint Cards of one projection and the book index it compares
    /// them against — the tree list (which trees are agent Literature trees) and each endpoint's
    /// own Card. It deliberately does not read a whole tree's summaries the way an apply does: a
    /// big book tree can exceed the MCP reply bound, and a projection needs only each endpoint's
    /// own attributed book and its own fields.
    fn projection_context(&mut self, addresses: &[String]) -> Result<(HashMap<String, Value>, BookIndex)> {
        let fence = self.read_fence()?;
        let trees = self.list_trees(&fence)?;
        let cards: HashMap<_, _> = self.read_endpoints(addresses, &fence, false, false)?
            .into_iter().map(|card| (field_of(&card, "requested"), card)).collect();
        self.close_fence(&fence)?;
        let mut summaries: Vec<Value> = Vec::new();
        for (at, card) in &cards {
            let links = endpoint_links(card);
            summaries.push(json!({
                "address": at,
                "tree": get(card, "tree"),
                "workspace": get(card, "workspace"),
                "kind": get(card, "kind"),
                "type": get(card, "type"),
                "links": links,
            }));
        }
        let index = book_of::book_index(&trees, &summaries);
        Ok((cards, index))
    }

    /// `Project-Report`: the read-only nearby-candidate projection of one selected immutable
    /// report (§10.3, D258; the GUI's optional distant source, S20-AC02/AC04/AC05). It re-reads
    /// the report's own endpoints through `zt mcp`, reuses the report-id schema check and the
    /// apply path's endpoint fingerprints, and returns only the proposals that name the requested
    /// Card and are still current. It writes no Card, runs no judge, and publishes no report.
    fn project(&mut self) -> Result<Value> {
        let published = canon::read_json(&self.report)
            .map_err(|e| refuse(format!("the selected report cannot be read: {e:#}")))?;
        report::validate_published(&published)?;
        let at = self.at.trim().to_string();
        if at.is_empty() || at.chars().count() > 512 {
            return Err(refuse("invalid Card address for the projection"));
        }
        let report_id = get(&published, "report_id").clone();
        let snapshots = get(&published, "cards");
        let proposals = ps_items(get(&published, "proposals"));
        let mut named: Vec<(String, Value)> = Vec::new();
        let mut total = 0usize;
        for proposal in &proposals {
            let carrier = field_of(proposal, "carrier");
            let target = field_of(proposal, "target");
            let other = if carrier == at {
                Some(target)
            } else if target == at {
                Some(carrier)
            } else {
                None
            };
            let Some(other) = other.filter(|other| !other.is_empty()) else { continue };
            total += 1;
            if named.len() < PROJECT_MAX {
                named.push((other, proposal.clone()));
            }
        }
        let mut candidates: Vec<Value> = Vec::new();
        let mut stale: Vec<Value> = Vec::new();
        if !named.is_empty() {
            let mut addresses = vec![at.clone()];
            for (other, _) in &named {
                if !addresses.contains(other) {
                    addresses.push(other.clone());
                }
            }
            let (cards, index) = self.projection_context(&addresses)?;
            for (other, proposal) in &named {
                let mut why = None;
                for address in [&at, other] {
                    let Some(card) = cards.get(address) else {
                        why = Some(format!("missing endpoint {address}"));
                        break;
                    };
                    if let Some(reason) = changed_endpoint(card, snapshots.get(address), &index) {
                        why = Some(reason);
                        break;
                    }
                }
                let Some(why) = why else {
                    candidates.push(json!({
                        "report": report_id,
                        "proposal": get(proposal, "id"),
                        "target": other,
                        "relation": get(proposal, "kind"),
                        "sentence": get(proposal, "sentence"),
                        "section": get(proposal, "section"),
                        "carrier": get(proposal, "carrier"),
                        "focus": if ceq(get(proposal, "carrier"), &at) { "carrier" } else { "target" },
                    }));
                    continue;
                };
                stale.push(json!({ "proposal": get(proposal, "id"), "target": other, "why": why }));
            }
        }
        let status = if candidates.is_empty() {
            if named.is_empty() { "not_in_report" } else { "stale" }
        } else {
            "done"
        };
        let counts = json!({
            "proposals": proposals.len(),
            "at": total,
            "current": candidates.len(),
            "stale": stale.len(),
            "omitted": total.saturating_sub(named.len()),
        });
        Ok(json!({
            "ok": true,
            "step": "project",
            "status": status,
            "report_id": report_id,
            "citation_key": get(&published, "citation_key"),
            "at": at,
            "candidates": candidates,
            "stale": stale,
            "counts": counts,
            "bounds": { "candidates_max": PROJECT_MAX },
        }))
    }
}

/// `zt-digest bridge`. For a source batch, use `-SourceBooks key1,key2` with
/// `-Staging <path-with-{key}>` and optionally `-Work <path-with-{key}>`.
/// Work defaults to the bridge directory under each resolved staging folder.
/// `-Books` filters candidate target books for each source.
pub fn cli(argv: &[String]) -> Result<i32> {
    let a = Args::parse(&util::bind_positional(argv, &PARAMS)?, &PARAMS, &["Apply", "Renew"])?;
    // `project` is the read-only projection of one selected report: it takes that report and the
    // Card to answer for instead of a staging folder and a Citation key (§10.3, D258).
    let project = a.str("Step") == "project";
    let lookup = a.str("Step") == "lookup";
    let bundle = a.str("Step") == "bundle-project";
    let mut bridge = Bridge {
        step: a.str("Step"),
        staging: a.str("Staging"),
        key: a.str("CitationKey"),
        work: a.str("Work"),
        profile: a.str_or("Profile", "book"),
        max_sources: 0,
        candidates: 0,
        books: Vec::new(),
        job: a.str("Job"),
        jobs: a.str("Jobs"),
        report_id: a.str("ReportId"),
        accept: a.str("Accept"),
        accept_earlier: a.str("AcceptEarlier"),
        apply: a.flag("Apply"),
        report: a.str("Report"),
        at: a.str("At"),
        renew: a.flag("Renew"),
        ..Bridge::default()
    };
    let batch_file = a.str("BatchFile");
    let source_books = a.str("SourceBooks");
    let work_precheck = bridge.step == "precheck" && !a.has("Staging") && a.has("Work");
    let required: &[&str] = if project {
        &["Step", "Report", "At"]
    } else if bundle {
        &["Step", "Spec", "OutDir"]
    } else if lookup || work_precheck {
        &["Step", "Work"]
    } else if !batch_file.is_empty() {
        &["Step"]
    } else if a.has("SourceBooks") {
        &["Step", "Staging", "SourceBooks"]
    } else {
        &["Step", "Staging", "CitationKey"]
    };
    let mut lines: Vec<String> = Vec::new();
    let options = (|| -> Result<()> {
        for name in required {
            if a.required(name)?.is_empty() {
                bail!("Cannot bind argument to parameter '{name}' because it is an empty string.");
            }
        }
        if !["plan", "precheck", "report", "apply", "project", "lookup", "bundle-project"].contains(&bridge.step.as_str()) {
            return Err(refuse("unknown Bridge step"));
        }
        if !batch_file.is_empty() && (bridge.step != "plan" || a.has("Staging") || a.has("CitationKey") || a.has("Work") || bridge.renew) {
            return Err(refuse("-BatchFile is for plan only and supplies each book's key, staging, work, and renew"));
        }
        if a.has("SourceBooks") && (bridge.step != "plan" || a.has("BatchFile") || a.has("CitationKey")) {
            return Err(refuse("-SourceBooks is for plan only and replaces -CitationKey or -BatchFile"));
        }
        if bridge.renew && bridge.step != "plan" {
            return Err(refuse("-Renew is for the Bridge plan step"));
        }
        if bridge.step == "precheck"
            && (a.has("Jobs") && (a.has("Job") || bridge.jobs.trim().is_empty()))
        {
            return Err(refuse("supply either -Job or a nonempty -Jobs list"));
        }
        if lookup || bundle {
            if bridge.apply {
                return Err(refuse("-Apply is unavailable for read-only Bridge projections"));
            }
        }
        if project || lookup || bundle {
            return Ok(());
        }
        if !["book", "math"].contains(&bridge.profile.as_str()) {
            return Err(refuse("unknown Bridge profile"));
        }
        bridge.max_sources = canon::integer_option(&a.str_or("MaxSources", "60"), "MaxSources", 1, 120)?;
        bridge.candidates = canon::integer_option(&a.str_or("Candidates", "5"), "Candidates", 1, 8)?;
        let mut books: Vec<String> = a.str("Books").split(',').map(|b| b.trim().to_string()).filter(|b| !b.is_empty()).collect();
        books.sort_by(|x, y| ordinal_cmp(x, y));
        bridge.books = books;
        Ok(())
    })();
    let result = options.and_then(|()| {
        if bundle {
            let spec = canon::read_json(&a.str("Spec"))?;
            let dir = full_path(&a.str("OutDir"));
            lines.push(ps::json_compact(&bundle_project(&spec, Path::new(&dir))?));
            return Ok(0);
        }
        if lookup {
            let max = a.str_or("MaxBytes", &DEFAULT_LOOKUP_BYTES.to_string()).parse::<usize>()
                .ok().filter(|&n| n > 0).ok_or_else(|| refuse("-MaxBytes must be a positive integer"))?;
            let frozen = Bridge::frozen_work(&bridge.work, &bridge.key)?;
            lines.push(frozen.lookup(&bridge.job, &a.str("Source"), &a.str("Addresses"), max)?);
            return Ok(0);
        }
        if work_precheck {
            let mut frozen = Bridge::frozen_work(&bridge.work, &bridge.key)?;
            frozen.job.clone_from(&bridge.job);
            frozen.jobs.clone_from(&bridge.jobs);
            return frozen.precheck(&mut lines);
        }
        if batch_file.is_empty() && source_books.is_empty() {
            return bridge.run(&mut lines);
        }
        let input = if source_books.is_empty() {
            canon::read_json(&batch_file)?
        } else {
            let keys: Vec<_> = source_books.split(',').map(str::trim).collect();
            if keys.len() > 1 && (!bridge.staging.contains("{key}") || (a.has("Work") && !bridge.work.contains("{key}"))) {
                return Err(refuse("multiple -SourceBooks require -Staging and any -Work to contain {key}; -Books filters targets"));
            }
            let mut seen = HashSet::new();
            let mut rows = Vec::new();
            for key in keys {
                let mut components = Path::new(key).components();
                if !matches!(components.next(), Some(std::path::Component::Normal(name)) if name == std::ffi::OsStr::new(key))
                    || components.next().is_some() || key.contains(['/', '\\', ':'])
                    || !seen.insert(key.to_lowercase())
                {
                    return Err(refuse("-SourceBooks requires distinct, nonempty comma-separated Citation keys"));
                }
                rows.push(json!({
                    "key": key, "staging": bridge.staging.replace("{key}", key),
                    "work": bridge.work.replace("{key}", key), "renew": bridge.renew,
                }));
            }
            json!(rows)
        };
        let rows = input.as_array().context("-BatchFile must contain an array")?;
        let mut books = Vec::with_capacity(rows.len());
        for row in rows {
            let key = row["key"].as_str().filter(|v| !v.trim().is_empty()).context("Bridge batch entry needs key")?;
            let staging = row["staging"].as_str().filter(|v| !v.trim().is_empty()).context("Bridge batch entry needs staging")?;
            let work = row.get("work").map(|v| v.as_str().context("Bridge batch work must be a path")).transpose()?.unwrap_or_default();
            let renew = row.get("renew").map(|v| v.as_bool().context("Bridge batch renew must be a boolean")).transpose()?.unwrap_or(false);
            books.push(Bridge {
                step: "plan".into(), staging: staging.into(), key: key.into(), work: work.into(), renew,
                profile: bridge.profile.clone(), max_sources: bridge.max_sources, candidates: bridge.candidates,
                books: bridge.books.clone(), ..Bridge::default()
            });
        }
        let path_args: Vec<_> = books.iter().flat_map(|book| {
            let work = if book.work.is_empty() { &book.staging } else { &book.work };
            ["-Staging".to_string(), book.staging.clone(), "-Work".to_string(), work.to_string()]
        }).collect();
        // The ordinary CLI discovers the box pin from its paths before opening MCP.
        // The batch manifest supplies those paths and must agree on a single box.
        zt_check::mcp::boxpin::apply(&path_args)?;
        let plans = Bridge::plan_batch(&mut books)?;
        lines.push(ps::json_compact(&json!({"ok": true, "step": "plan", "status": "done", "books": plans})));
        Ok(0)
    });
    let code = match result {
        Ok(code) => code,
        Err(error) => {
            let text = message(&error);
            // A projection's input refusal is a report status the reader can show and fall back
            // from (S20-AC06); an operational failure is its own status.
            let status = if project && is_refusal(&error) { "invalid_report" } else { "failed" };
            let mut failure = json!({ "ok": false, "step": bridge.step, "status": status, "errors": [text] });
            if bridge.step == "precheck" {
                lines.push(format!("BR1 {}", LINE_BREAKS.replace_all(&text, " ")));
                lines.push("faults: 1".into());
                failure["faults"] = json!(1);
                failure["advisories"] = json!(0);
                let jobs: Vec<&str> = if bridge.jobs.is_empty() {
                    (!bridge.job.is_empty()).then_some(bridge.job.as_str()).into_iter().collect()
                } else {
                    bridge.jobs.split(',').map(str::trim).collect()
                };
                if jobs.len() == 1 {
                    failure["job"] = json!(jobs[0]);
                }
                failure["jobs"] = json!(jobs);
            }
            lines.push(ps::json_compact(&failure));
            if is_refusal(&error) { 1 } else { 2 }
        }
    };
    drop(bridge);
    util::print_lines(&lines)?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_candidates_match_reference_ranking_and_strict_book_filter() {
        use crate::card::relatedness::Relatedness;

        let fixture = [
            ("New/1|a", Some("New"), "model", false, "控制权 policy：机制", "控制权实行 POLICY", vec![]),
            ("New/1|b", Some("New"), "idea", false, "控制权 policy", "政策", vec![]),
            ("Old/1|a", Some("Old"), "idea", false, "控制权 policy", "机制", vec![]),
            ("Old/1|b", Some("Old"), "idea", false, "控制权 POLICY", "政策", vec![]),
            ("Old/1|c", Some("Old"), "idea", false, "控制权 policy", "机制", vec!["New/1|a"]),
            ("Old/1|d", Some("Old"), "model", true, "控制权 policy", "政策", vec![]),
            ("Other/1|a", Some("Other"), "idea", false, "policy rules", "实体", vec![]),
            ("Human/1|a", None, "idea", false, "控制权 policy", "机制", vec![]),
            ("Old/1|e", Some("Old"), "idea", false, "流动性和市场", "无共同政策", vec![]),
        ];
        let summaries: Vec<_> = fixture.iter().map(|(at, _, kind, facet, title, excerpt, links)| json!({
            "address": at, "type": kind, "facet": if *facet { "推导" } else { "" },
            "title": title, "excerpt": excerpt, "links": links, "kind": "regular",
        })).collect();
        let index = BookIndex {
            category: fixture.iter().map(|(at, _, kind, facet, ..)| {
                ((*at).to_string(), if *facet { "part".to_string() } else { (*kind).to_string() })
            }).collect(),
            book_of: fixture.iter().filter_map(|(at, book, ..)| book.map(|b| ((*at).to_string(), b.to_string())))
                .chain([("New/terms".to_string(), "New".to_string())]).collect(),
            book_set: HashSet::new(), books: Vec::new(),
        };
        let terms = [json!({"address":"New/terms","body":"| 术语 | 含义 |\n| --- | --- |\n| 控制权 | 甲 |\n| policy | 乙 |"})];
        let corpus = Corpus::new(ReadFence { identity: json!({"id":"a"}), revision: 1 }, 4, index, summaries, &terms).unwrap();
        let docs: Vec<_> = fixture.iter().map(|(at, _, _, _, title, excerpt, _)| {
            ((*at).to_string(), format!("{title} {title} {excerpt}"))
        }).collect();
        let reference = Relatedness::new(&docs, 80);
        let source = corpus.summary("New/1|a");
        let mut scratch = CompactScratch::default();
        for books in [HashSet::new(), HashSet::from(["Old"])] {
            let allowed: HashSet<_> = fixture.iter().filter(|(_, book, _, facet, _, _, links)| {
                *book != Some("New") && !*facet && !links.contains(&"New/1|a")
                    && (books.is_empty() || book.is_some_and(|b| books.contains(b)))
            }).map(|(at, ..)| *at).collect();
            let ranked = reference.find("New/1|a", 1, |id| !allowed.contains(id));
            let mut term_matches = Vec::new();
            for (at, _, _, _, title, excerpt, _) in fixture.iter().filter(|(at, ..)| allowed.contains(at)) {
                let doc = format!("{title} {excerpt}");
                let count = ["控制权", "policy", "控制权 policy"].iter()
                    .filter(|term| canon::contains_ignore_case(&doc, term)).count();
                if count > 0 {
                    term_matches.push((at.to_string(), count));
                }
            }
            let mut expected: Vec<_> = ranked.iter().map(|at| {
                let mut via = vec!["relatedness"];
                if term_matches.iter().any(|(target, _)| target == at) { via.push("term"); }
                json!({"address": at, "via": via})
            }).collect();
            term_matches.retain(|(at, _)| !ranked.contains(at));
            term_matches.sort_by(|(a, ac), (b, bc)| bc.cmp(ac).then_with(|| ordinal_cmp(a, b)));
            expected.extend(term_matches.into_iter().take(2).map(|(at, _)| json!({"address":at,"via":["term"]})));
            let actual = corpus.candidates(source, "New", &books, 1, &mut scratch);
            assert_eq!(actual, expected);
            if !books.is_empty() {
                assert!(actual.iter().all(|candidate| corpus.index.book_of.get(candidate["address"].as_str().unwrap()).is_some_and(|b| b == "Old")));
            }
        }
    }

    #[test]
    fn fence_rejects_revision_and_archive_identity_drift() {
        let start = json!({"archive_identity":{"id":"one","path":"box"},"archive_revision":9});
        let fence = ReadFence::from_view(&start).unwrap();
        assert!(fence.check(&start).is_ok());
        assert!(fence.check(&json!({"archive_identity":{"id":"one","path":"other"},"archive_revision":9})).is_ok());
        assert!(fence.check(&json!({"archive_revision":9})).is_err());
        let drift = fence.check(&json!({"archive_identity":{"id":"one"},"archive_revision":10})).unwrap_err();
        assert!(drift.is::<RevisionDrift>());
        let mismatch = fence.check(&json!({"archive_identity":{"id":"two"},"archive_revision":10})).unwrap_err();
        assert!(!mismatch.is::<RevisionDrift>());
    }

    #[test]
    fn revision_retries_stop_after_three_reads_and_keep_the_first_archive_id() {
        let mut reads = 0;
        let result: Result<()> = retry_view(|archive_id| {
            reads += 1;
            let fence = ReadFence::from_view(&json!({"archive_identity":{"id":"one"},"archive_revision":reads}))?;
            fence.pin(archive_id)?;
            Err(RevisionDrift.into())
        });
        assert!(result.unwrap_err().is::<RevisionDrift>());
        assert_eq!(reads, 3);

        let mut reads = 0;
        let result: Result<()> = retry_view(|archive_id| {
            reads += 1;
            let fence = ReadFence::from_view(&json!({"archive_identity":{"id":reads.to_string()},"archive_revision":reads}))?;
            fence.pin(archive_id)?;
            Err(RevisionDrift.into())
        });
        assert!(!result.unwrap_err().is::<RevisionDrift>());
        assert_eq!(reads, 2);
    }

    #[test]
    fn omitted_bulk_rows_are_failures_even_when_missing_endpoints_are_allowed() {
        let addresses = ["Old/1".to_string()];
        assert!(decode_endpoints(json!({"cards":[],"missing":["Old/1"],"complete":false}), &addresses, false).unwrap().is_empty());
        assert!(decode_endpoints(json!({"cards":[],"missing":[],"complete":true}), &addresses, false).is_err());
    }

    #[test]
    fn math_bridge_reports_keep_the_per_head_priorities() {
        let heads = ["Book/1", "Book/2", "Book/3", "Book/4", "Book/5", "Book/6"];
        let report = |at, form, math| json!({
            "head": {"address": at}, "form": form, "math": math, "parts": [], "build": {},
        });
        let reports = [
            report(heads[0], "theorem", json!({"load": 1})),
            report(heads[1], "definition", json!({})),
            report(heads[2], "definition", json!({})),
            report(heads[3], "lemma", json!({"load": 2})),
            report(heads[4], "axiom", json!({"load": 1})),
            report(heads[5], "theory", json!({"main_results": [heads[0]], "objects": [heads[1]]})),
        ];
        assert_eq!(math_priorities(&reports), HashMap::from([
            (heads[0].to_owned(), 0), (heads[1].to_owned(), 0),
            (heads[2].to_owned(), 1), (heads[3].to_owned(), 2),
        ]));
    }

    #[test]
    fn endpoints_fingerprint_their_fields() {
        let trees = vec![json!({ "tree": "Old", "kind": "literature", "workspace": "agent" })];
        let summary = json!({ "address": "Old/1|a", "tree": "Old", "kind": "regular", "type": "idea", "workspace": "agent", "links": [] });
        let index = book_of::book_index(&trees, &[summary]);
        let card = json!({ "address": "Old/1|a", "workspace": "agent", "tree": "Old", "kind": "regular", "type": "idea", "title": "标题",
                           "body": "a\r\nb", "outbound": [{ "address": "0/1" }, { "address": "0/2", "broken": true }], "model": null });
        let e = endpoint(&card, &index);
        assert_eq!(e["body"], json!("a\nb"));
        assert_eq!(e["category"], json!("idea"));
        assert_eq!(e["book"], json!("Old"));
        assert_eq!(e["links"], json!(["0/1"]));
        let keys: Vec<&String> = e.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["address", "workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title", "body", "category", "book", "fingerprint", "links", "model"]);
        let values = json!(["agent", "Old", "regular", "idea", null, null, null, null, "标题", "a\nb"]);
        assert_eq!(e["fingerprint"], json!(format!("sha256:{}", canon::sha256_hex(ps::json_compact(&values).as_bytes()))));
    }

    #[test]
    fn a_projected_endpoint_is_stale_when_its_snapshot_changed() {
        let index = BookIndex { category: HashMap::new(), book_of: HashMap::new(), books: Vec::new(), book_set: HashSet::new() };
        let card = json!({ "address": "Old/1", "workspace": "agent", "tree": "Old", "kind": "regular", "type": "idea",
                           "facet": null, "emphasis": null, "level": null, "form": null, "title": "标题", "body": "正文",
                           "outbound": [], "model": null });
        let snapshot = endpoint(&card, &index);
        assert_eq!(changed_endpoint(&card, Some(&snapshot), &index), None);
        let mut changed = card.clone();
        changed["title"] = json!("另一个标题");
        assert_eq!(changed_endpoint(&changed, Some(&snapshot), &index), Some("changed endpoint Old/1 title".into()));
        let mut changed = card.clone();
        changed["body"] = json!("另一段正文");
        assert_eq!(changed_endpoint(&changed, Some(&snapshot), &index), Some("changed body or endpoint Old/1".into()));
        // Generated Reverse-link churn changes neither the authored body nor the fingerprint.
        let mut reverse = card.clone();
        reverse["inbound"] = json!([{ "address": "0/9" }]);
        assert_eq!(changed_endpoint(&reverse, Some(&snapshot), &index), None);
        assert_eq!(changed_endpoint(&card, None, &index), Some("missing endpoint Old/1 in the report".into()));
    }

    #[test]
    fn job_files_include_distinct_frozen_candidates_and_name_the_self_check() {
        let bridge = Bridge {
            step: "plan".into(),
            staging: "D:\\s".into(),
            key: "New2026".into(),
            work: "D:\\s\\bridge".into(),
            profile: "book".into(),
            max_sources: 60,
            candidates: 5,
            books: Vec::new(),
            job: String::new(),
            report_id: String::new(),
            accept: String::new(),
            accept_earlier: String::new(),
            apply: false,
            report: String::new(),
            at: String::new(),
            plan_file: "D:\\s\\bridge\\plan.json".into(),
            ..Bridge::default()
        };
        let plan = json!({
            "plan_id": "p-1", "profile": "book",
            "cards": {
                "0/1": { "address": "0/1", "title": "源", "type": "idea", "form": null, "body": "正文" },
                "0/2": { "address": "0/2", "title": "另一来源", "type": "idea", "body": "另一段正文" },
                "Old/1|a": { "address": "Old/1|a", "title": "候选", "type": "model", "form": "formal",
                    "facet": "推导", "workspace": "agent", "book": "Old",
                    "body": "**步骤**\n省略的计算步骤。\n\n**结论**\n冻结正文的结论 [[North/1]]。" },
                "Old/1|b": { "address": "Old/1|b", "title": "第二候选", "type": "finding",
                    "workspace": "agent", "book": "Old", "body": "第二候选的冻结正文。" },
                "Old/1|c": { "address": "Old/1|c", "title": "候选", "body": "未选中卡片的正文。" }
            },
            "sources": [
                { "address": "0/1", "candidates": [{ "address": "Old/1|a", "via": ["relatedness", "term"],
                    "title": "候选列表中的标题", "body": "候选列表中的正文。" }] },
                { "address": "0/2", "candidates": [{ "address": "Old/1|a", "via": ["relation"] },
                    { "address": "Old/1|b", "via": ["term"] }] }
            ]
        });
        let text = bridge.job_text(&plan, &json!({ "id": "br-001", "sources": ["0/1", "0/2"] }));
        assert!(text.starts_with(&format!("# Bridge job br-001\n\n{PROJECTION_HEADER}\nPlan: p-1\nProfile: book\nSnapshot: 'D:\\s\\bridge\\plan.json'\nOutput: 'D:\\s\\bridge\\out\\br-001.json'\n")));
        assert!(text.contains("\n## Source 0/1 — 源 (idea, )\n正文\n\nCandidates:\n- C01 Old/1|a; via=relatedness,term\n"));
        assert!(text.contains("\n## Source 0/2 — 另一来源 (idea, )\n另一段正文\n\nCandidates:\n- C01 Old/1|a; via=relation\n- C02 Old/1|b; via=term\n"));
        assert!(!text.contains("ConvertFrom-Json -AsHashtable"), "{text}");
        let (_, appendix) = text.split_once("\n## 冻结候选卡片").expect("inline candidate appendix");
        assert!(appendix.starts_with('\n'), "{appendix}");
        let blocks: Vec<&str> = appendix.split("\n### ").skip(1).collect();
        assert_eq!(blocks.len(), 2, "{appendix}");
        let first = blocks.iter().find(|block| block.starts_with("C01 Old/1|a — 候选\n")).expect("one block for the shared candidate");
        for value in ["冻结正文的结论 [[North/1]]。", r#"cards["Old/1|a"].body"#] {
            assert!(first.split_once('\n').unwrap().1.contains(value), "missing {value} in {first}");
        }
        let second = blocks.iter().find(|block| block.starts_with("C02 Old/1|b — 第二候选\n")).expect("the second distinct candidate");
        assert!(second.contains("第二候选的冻结正文。"), "{second}");
        for unexpected in ["候选列表中的标题", "候选列表中的正文。", "未选中卡片的正文。", "省略的计算步骤。"] {
            assert!(!appendix.contains(unexpected), "{appendix}");
        }
        assert!(text.ends_with("\nSELF-CHECK: zt-digest bridge -Step precheck -Staging 'D:\\s' -CitationKey 'New2026' -Work 'D:\\s\\bridge' -Job br-001\n"));
    }

    fn compact_bridge_projection_fixture(work: &Path) -> (Bridge, Value) {
        let bridge = Bridge {
            staging: work.display().to_string(),
            key: "New2026".into(),
            work: work.display().to_string(),
            profile: "book".into(),
            max_sources: 60,
            candidates: 5,
            plan_file: work.join("plan.json").display().to_string(),
            ..Bridge::default()
        };
        let mut formal = String::from(
            "**主张**\n\n提前公布评分规则可以减少无效投入。\n\n\
             **推导**\n\n**步骤**\n\n",
        );
        for n in 1..=48 {
            formal.push_str(&format!(
                "{n}. 逐项展开恒等式第 {n:02} 步。把前一行的中间项重新代入成本函数，再把同类项移到等号右侧并记录每项系数。\n"
            ));
        }
        formal.push_str("\n**结论**\n\n均衡中的无效投入减少一半。\n\n| 原始网格行 | 中间量 | 系数 |\n| --- | --- | --- |\n");
        for n in 1..=36 {
            formal.push_str(&format!("| 原始网格行 {n:02} | 中间项 {n} | {n} |\n"));
        }
        formal.push_str("\n**设定**\n\n");
        formal.push_str(&"每一期重新核算内部成本并审查上一期的决策。".repeat(80));
        formal.push_str("\n\n**条件**\n\n不同类型必须面对同一评分规则。");
        assert!(formal.chars().count() > 2_500, "formal fixture must exceed 2,500 characters");
        let empirical = "**估计对象**\n\n首批参与企业的平均处理效应。\n\n\
                         **估计**\n\n无效投入减少 4.2 个百分点。\n\n\
                         | 估计 | 值 | 不确定性 | 规格 |\n\
                         | --- | --- | --- | --- |\n\
                         | [[Old2020/1|b|a]] 无效投入 | -4.2 | 标准误 0.8 | 城市固定效应 |\n\n\
                         **局限**\n\n样本只覆盖试点城市。";
        let trees = ["New2026", "Old2020"].map(|tree| {
            json!({"tree": tree, "kind": "literature", "workspace": "agent"})
        });
        let raw_cards = [
            ("New2026/1|a", "New2026", "idea", None, "评分规则", "规则公布的时点。"),
            ("New2026/1|b", "New2026", "idea", None, "试点比较", "试点与未试点企业。"),
            ("Old2020/1|a", "Old2020", "model", Some("formal"), "投入选择的均衡推导", formal.as_str()),
            ("Old2020/1|b", "Old2020", "model", Some("empirical"), "规则公布的试点估计", empirical),
            ("Old2020/1|c", "Old2020", "idea", None, "成本分摊", "企业承担自己的成本。"),
            ("Old2020/1|d", "Old2020", "idea", None, "决策时点", "策略在公布后确定。"),
            ("Old2020/1|e", "Old2020", "idea", None, "样本范围", "试点先覆盖中型企业。"),
        ].map(|(address, tree, kind, form, title, body)| json!({
            "address": address, "tree": tree, "type": kind, "form": form,
            "kind": "regular", "workspace": "agent", "title": title, "body": body,
        }));
        let index = book_of::book_index(&trees, &raw_cards);
        let cards: Map<String, Value> = raw_cards.iter().map(|card| {
            (field_of(card, "address"), endpoint(card, &index))
        }).collect();
        let ranked = [
            json!({"address":"Old2020/1|a", "via":["relatedness", "term"]}),
            json!({"address":"Old2020/1|b", "via":["relatedness"]}),
            json!({"address":"Old2020/1|c", "via":["relatedness"]}),
            json!({"address":"Old2020/1|d", "via":["relatedness"]}),
            json!({"address":"Old2020/1|e", "via":["relatedness"]}),
        ];
        let mut reordered = ranked.clone();
        reordered.swap(0, 1);
        reordered[1]["via"] = json!(["relatedness"]);
        let mut plan = json!({
            "schema": 1, "citation_key": bridge.key, "profile": bridge.profile, "options": bridge.options(),
            "counts": {"eligible": 2, "selected": 2, "omitted": 0}, "no_candidates": [],
            "cards": cards,
            "sources": [
                {"address": "New2026/1|a", "candidates": ranked},
                {"address": "New2026/1|b", "candidates": reordered},
            ],
            "jobs": [{"id": "br-001", "sources": ["New2026/1|a", "New2026/1|b"]}],
        });
        plan["plan_id"] = json!(format!("p-{}", canon::hash_value(&plan)));
        plan["created_at"] = json!("2026-12-28T00:00:00.0000000Z");
        write_immutable_json(&bridge.plan_file, &plan, "plan_id").unwrap();
        (bridge, plan)
    }

    fn stamp_plan(plan: &mut Value) {
        plan["plan_id"] = json!(format!("p-{}", canon::content_hash(plan, &["plan_id", "created_at"])));
    }

    #[test]
    fn frozen_plan_memo_rechecks_bytes_even_when_size_and_mtime_match() {
        let dir = tempfile::tempdir().unwrap();
        let (bridge, _) = judging_fixture(dir.path());
        let first = bridge.load_plan().unwrap();
        assert!(Arc::ptr_eq(&first, &bridge.load_plan().unwrap()));
        let foreign = Bridge { key: "DifferentBook".into(), plan_file: bridge.plan_file.clone(), ..Bridge::default() };
        assert_eq!(message(&foreign.load_plan().unwrap_err()), message(&refuse("invalid plan schema or Citation key")));

        let path = &bridge.plan_file;
        let modified = std::fs::metadata(path).unwrap().modified().unwrap();
        let bytes = std::fs::read_to_string(path).unwrap();
        let changed = bytes.replacen("\"eligible\": 2", "\"eligible\": 3", 1);
        assert_ne!(bytes, changed);
        std::fs::write(path, &changed).unwrap();
        std::fs::File::options().write(true).open(path).unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(modified)).unwrap();
        let metadata = std::fs::metadata(path).unwrap();
        assert_eq!(metadata.len(), bytes.len() as u64);
        assert_eq!(metadata.modified().unwrap(), modified);
        assert_eq!(message(&bridge.load_plan().unwrap_err()),
            message(&refuse("plan fingerprint does not match its frozen content")));

        std::fs::write(path, "{").unwrap();
        assert_eq!(message(&bridge.load_plan().unwrap_err()), message(&canon::read_json(path).unwrap_err()));
    }

    #[test]
    fn batch_stages_each_plan_and_discards_all_staging_on_closing_fence_drift() {
        let dir = tempfile::tempdir().unwrap();
        let mut books = ["New2026", "Old2020"].map(|key| {
            let work = dir.path().join(key);
            std::fs::create_dir(&work).unwrap();
            Bridge { key: key.into(), work: work.display().to_string(), ..Bridge::default() }
        });
        let works = books.each_ref().map(|book| PathBuf::from(&book.work));
        let first_pointer = works[0].join("current.json");
        std::fs::write(&first_pointer, b"existing pointer").unwrap();
        let pending = [(0, Value::Null), (1, Value::Null)];
        let fence = ReadFence { identity: json!({"id":"archive"}), revision: 7 };
        let staged = Bridge::stage_plan_batch(&mut books, &pending, None, |book, _| {
            if book.key == "Old2020" {
                assert_eq!(std::fs::read_dir(&works[0]).unwrap().count(), 2, "first plan is already on disk");
            }
            let mut plan = json!({"schema":1, "citation_key":book.key, "cards":{"fixture":{"body":"x".repeat(16_384)}}});
            stamp_plan(&mut plan);
            Ok(plan)
        }, |_| {
            assert_eq!(std::fs::read_dir(&works[1]).unwrap().count(), 1, "second plan is already on disk");
            for work in &works {
                assert!(!work.join("plans").exists());
                assert!(!work.join("plan.json").exists());
            }
            assert!(!works[1].join("current.json").exists());
            fence.check(&json!({"archive_identity":fence.identity, "archive_revision":8}))
        });
        assert!(matches!(staged, Err(error) if error.is::<RevisionDrift>()));
        assert_eq!(std::fs::read(&first_pointer).unwrap().as_slice(), b"existing pointer");
        assert_eq!(std::fs::read_dir(&works[0]).unwrap().count(), 1);
        assert_eq!(std::fs::read_dir(&works[1]).unwrap().count(), 0);
    }

    #[test]
    fn fenced_batch_publishes_from_staged_files_after_building_all_plans() {
        let dir = tempfile::tempdir().unwrap();
        let mut books = ["New2026", "Old2020"].map(|key| {
            let work = dir.path().join(key);
            std::fs::create_dir(&work).unwrap();
            Bridge { key: key.into(), work: work.display().to_string(), ..Bridge::default() }
        });
        let pending = [(0, Value::Null), (1, Value::Null)];
        let staged = Bridge::stage_plan_batch(&mut books, &pending, None, |book, _| {
            let mut plan = json!({"schema":1, "citation_key":book.key, "counts":{"selected":0},
                "no_candidates":[], "jobs":[], "cards":{"fixture":{"body":book.key}}});
            stamp_plan(&mut plan);
            Ok(plan)
        }, |_| Ok(())).unwrap();

        assert!(books.iter().all(|book| !Path::new(&book.work).join("current.json").exists()));
        for (i, plan) in staged {
            let staged_bytes = std::fs::read(plan.file.path()).unwrap();
            let book = &mut books[i];
            let summary = book.publish_staged_plan(plan).unwrap();
            let work = Path::new(&book.work);
            let pointer = canon::read_json(&work.join("current.json").display().to_string()).unwrap();
            assert_eq!(pointer["plan_id"], summary["plan_id"]);
            assert_eq!(summary["selected"], 0);
            assert_eq!(std::fs::read(&book.plan_file).unwrap(), staged_bytes);
            assert_eq!(std::fs::read(work.join("plan.json")).unwrap(), staged_bytes);
        }
    }

    pub(super) fn judging_fixture(work: &Path) -> (Bridge, Value) {
        let (bridge, mut plan) = compact_bridge_projection_fixture(work);
        let mut jobs = Vec::new();
        for (i, source) in ["New2026/1|a", "New2026/1|b"].into_iter().enumerate() {
            jobs.push(json!({"id":format!("br-{:03}", i + 1), "sources":[source]}));
        }
        plan["jobs"] = json!(jobs);
        stamp_plan(&mut plan);
        canon::save_json(&bridge.plan_file, &plan).unwrap();
        std::fs::create_dir_all(work.join("out")).unwrap();
        for assignment in plan["jobs"].as_array().unwrap() {
            let id = field_of(assignment, "id");
            let source = assignment["sources"][0].as_str().unwrap();
            let answer = json!({"schema":1, "plan_id":plan["plan_id"], "job":id, "sources":[
                {"source":source, "none":"", "bridges":[{"carrier":source, "target":"Old2020/1|c",
                    "word":"对应", "sentence":"对应 [[Old2020/1|c]]：两张卡解释同一项价格机制。",
                    "why":"两张卡解释同一项价格机制。"}]}
            ]});
            canon::save_json(&bridge.job_path("out", &id, "json"), &answer).unwrap();
        }
        (bridge, plan)
    }

    #[test]
    fn grouped_precheck_aggregates_severities_and_keeps_single_job_compatible() {
        let dir = tempfile::tempdir().unwrap();
        let (mut bridge, _) = judging_fixture(dir.path());
        bridge.jobs = "br-001, br-002".into();
        let advice = "bridge-draft R6 (advisory) uses another term";
        let fault = "bridge-draft R6 uses another term: sentence (advisory) text";
        for (checker_lines, code, counts) in [
            (vec![advice], 0, (0, 2)),
            (vec![advice, fault], 1, (2, 2)),
            (vec!["bridge-draft R6 uses another term"], 1, (2, 0)),
        ] {
            let mut lines = Vec::new();
            assert_eq!(answer::with_sentence_lines(&checker_lines, || bridge.precheck(&mut lines)).unwrap(), code);
            let summary: Value = serde_json::from_str(lines.last().unwrap()).unwrap();
            assert_eq!(summary["jobs"], json!(["br-001","br-002"]));
            assert!(summary.get("job").is_none());
            assert_eq!(summary["faults"], counts.0);
            assert_eq!(summary["advisories"], counts.1);
            assert_eq!(summary["ok"], code == 0);
            assert_eq!(lines[lines.len() - 2], format!("faults: {}", counts.0));
            if counts == (2, 2) {
                assert!(lines[0].ends_with(fault) && lines[2].ends_with(advice));
            }
        }
        for invalid in ["br-001,br-999", "br-001,../bad", "br-001,br-001"] {
            bridge.jobs = invalid.into();
            assert!(bridge.precheck(&mut Vec::new()).is_err());
        }
        bridge.jobs.clear();
        bridge.job = "br-001".into();
        let mut lines = Vec::new();
        assert_eq!(answer::with_sentence_lines(&[advice], || bridge.precheck(&mut lines)).unwrap(), 0);
        let summary: Value = serde_json::from_str(lines.last().unwrap()).unwrap();
        assert_eq!(summary["job"], "br-001");
        assert_eq!(summary["jobs"], json!(["br-001"]));
        let argv = ["-Step", "precheck", "-Work", &bridge.work, "-Jobs", "br-001,br-002"]
            .map(str::to_owned);
        assert_eq!(answer::with_sentence_lines(&[advice], || cli(&argv)).unwrap(), 0);
        assert_eq!(answer::with_sentence_lines(&[fault], || cli(&argv)).unwrap(), 1);
    }

    #[test]
    fn current_pointer_falls_back_to_legacy_plan_and_report_paths() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().to_str().unwrap();
        let plan_path = dir.path().join("plan.json");
        let report_path = dir.path().join("proposals.json");
        let mut plan = json!({"schema": 1, "citation_key": "Book2020"});
        stamp_plan(&mut plan);
        canon::save_json(plan_path.to_str().unwrap(), &plan).unwrap();
        canon::save_json(report_path.to_str().unwrap(), &json!({"schema": 1,
            "plan_id": plan["plan_id"], "report_id": "r1"})).unwrap();
        for pointer in [
            json!({"schema": 1, "plan_id": plan["plan_id"], "report_id": "r1"}),
            json!({"schema": 1, "plan_id": plan["plan_id"], "report_id": "r1",
                "plan_path": null, "report_path": null}),
        ] {
            canon::save_json(dir.path().join("current.json").to_str().unwrap(), &pointer).unwrap();
            let bridge = Bridge::frozen_work(work, "Book2020").unwrap();
            assert_eq!(bridge.load_plan().unwrap()["plan_id"], plan["plan_id"]);
            assert_eq!(Path::new(&bridge.proposal_file).canonicalize().unwrap(), report_path.canonicalize().unwrap());
        }

        let plan_only = json!({"plan_id": plan["plan_id"], "plan_path": "plan.json"});
        canon::save_json(dir.path().join("current.json").to_str().unwrap(), &plan_only).unwrap();
        assert!(Bridge::frozen_work(work, "Book2020").unwrap().proposal_file.is_empty());
    }

    #[test]
    fn current_pointer_refuses_schema_two_generations_with_missing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().to_str().unwrap();
        let save = |name: &str, value: Value| {
            canon::save_json(dir.path().join(name).to_str().unwrap(), &value).unwrap();
        };
        save("plan.json", json!({"schema": 2}));
        save("current.json", json!({"plan_path": null}));
        let error = Bridge::frozen_work(work, "Book2020").err().unwrap();
        assert!(message(&error).contains("incomplete generation"));

        save("proposals.json", json!({"schema": 1}));
        save("current.json", json!({"plan_path": "plan.json", "report_id": "r1"}));
        let error = Bridge::frozen_work(work, "Book2020").err().unwrap();
        assert!(message(&error).contains("incomplete generation"));

        save("plan.json", json!({"schema": 1}));
        save("proposals.json", json!({"schema": 2}));
        let error = Bridge::frozen_work(work, "Book2020").err().unwrap();
        assert!(message(&error).contains("incomplete generation"));

        save("proposals.json", json!({"schema": 1}));
        save("current.json", json!({"schema": 2, "report_id": "r1"}));
        let error = Bridge::frozen_work(work, "Book2020").err().unwrap();
        assert!(message(&error).contains("incomplete generation"));
    }

    #[test]
    fn lookup_reads_the_active_frozen_generation_and_bounds_escaped_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let (legacy, mut plan) = compact_bridge_projection_fixture(dir.path());
        let address = "New2026/1|a";
        let body = "新一代的证据 \"引号\"\n\t".repeat(1_000);
        plan["cards"][address]["body"] = json!(body);
        stamp_plan(&mut plan);
        let generation = dir.path().join("plans").join(field_of(&plan, "plan_id")).join("plan.json");
        write_immutable_json(generation.to_str().unwrap(), &plan, "plan_id").unwrap();
        let current = dir.path().join("current.json");
        canon::save_json(current.to_str().unwrap(), &json!({"plan_path":generation,"history":[{}]})).unwrap();
        let bridge = Bridge::frozen_work(&legacy.work, "").unwrap();
        let full = bridge.lookup("", "", address, 100_000).unwrap();
        let clipped = bridge.lookup("", "", address, 512).unwrap();
        let result: Value = serde_json::from_str(&clipped).unwrap();
        assert!(clipped.len() <= 512);
        assert_eq!(result["plan_id"], plan["plan_id"]);
        assert_eq!(result["truncated"], true);
        assert_eq!(result["total_bytes"], full.len());
        let prefix = result["cards"][address]["body"].as_str().unwrap();
        assert!(!prefix.is_empty() && body.starts_with(prefix));
        assert_eq!(clipped, bridge.lookup("", "", address, 512).unwrap());
        let job: Value = serde_json::from_str(&bridge.lookup("br-001", "", "", 100_000).unwrap()).unwrap();
        assert_eq!(job["sources"].as_array().unwrap().len(), 2);
        assert!(job["cards"]["Old2020/1|a"]["body"].is_string());
        assert!(!dir.path().join("tmp").exists());
    }

    #[test]
    fn bundle_projects_distinct_fingerprints_with_frozen_eligibility_and_chunk_limits() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("first");
        let second = dir.path().join("second");
        let (bridge, mut plan) = judging_fixture(&first);
        let (other, mut changed) = judging_fixture(&second);
        plan["sources"][0]["candidates"] = json!([{"address":"Old2020/1|a","via":["term"]}]);
        plan["sources"][1]["candidates"] = json!([{"address":"Old2020/1|a","via":["relatedness"]}]);
        changed["sources"][0]["candidates"] = plan["sources"][0]["candidates"].clone();
        changed["cards"]["Old2020/1|a"]["body"] = json!("冻结候选现在使用不同的证据。");
        let changed_card = &changed["cards"]["Old2020/1|a"];
        changed["cards"]["Old2020/1|a"]["fingerprint"] = json!(endpoint_fingerprint(changed_card, &changed_card["body"]));
        let source = "New2026/1|a";
        plan["cards"][source]["body"] = json!("本书的证据。".repeat(900));
        plan["cards"][source]["type"] = json!("model");
        plan["cards"][source]["form"] = json!("theorem");
        plan["renewal"] = json!({"proposals":[{"source":source,"carrier":"Old2020/1|a","target":source}],
            "judge_sources":[{"address":"New2026/1|b"}]});
        for (bridge, plan) in [(&bridge, &mut plan), (&other, &mut changed)] {
            stamp_plan(plan);
            canon::save_json(&bridge.plan_file, plan).unwrap();
        }
        let canonical = first.join("jobs/br-001.md");
        util::write_text(&canonical, "canonical packet").unwrap();
        let out_dir = dir.path().join("projection");
        let mut spec = json!({"bundle_id":"br-1", "max_chunk_bytes":480, "jobs":[
            {"book":bridge.key, "work":bridge.work, "job":"br-001", "plan_id":plan["plan_id"]},
            {"book":bridge.key, "work":bridge.work, "job":"br-002"},
            {"book":other.key, "work":other.work, "job":"br-001", "plan_id":changed["plan_id"]}
        ]});
        let output = bundle_project(&spec, &out_dir).unwrap();
        assert_eq!(output["distinct_candidates"], 2);
        assert!(output["dedup_saved_bytes"].as_u64().unwrap() > 0);
        let mut shared = String::new();
        let shared_files = output["shared_files"].as_array().unwrap();
        assert!(shared_files.len() > 1);
        assert!(Path::new(shared_files[0].as_str().unwrap()).ends_with("shared-cands-01.md"));
        for file in shared_files {
            let chunk = std::fs::read_to_string(file.as_str().unwrap()).unwrap();
            assert!(chunk.len() <= 480 && !chunk.starts_with('\u{feff}'));
            shared.push_str(&chunk);
        }
        assert_eq!(shared.matches("### C01").count(), 1);
        assert_eq!(shared.matches("### C02").count(), 1);
        assert!(shared.contains("M01") && shared.contains("Digest clipped"));
        let jobs = output["job_files"].as_array().unwrap();
        for (row, direction) in jobs.iter().zip([
            "C01 Old2020/1|a; via=term; direction=earlier",
            "C01 Old2020/1|a; via=relatedness; direction=new",
            "C02 Old2020/1|a; via=term; direction=new",
        ]) {
            let packet = std::fs::read_to_string(row["file"].as_str().unwrap()).unwrap();
            assert!(packet.contains(direction), "{packet}");
            assert!(packet.contains(row["plan_id"].as_str().unwrap()));
            assert_eq!(row["bytes"], packet.len());
            assert_eq!(packet.matches("; direction=").count(), 1);
        }
        let projected = std::fs::read_to_string(jobs[0]["file"].as_str().unwrap()).unwrap();
        assert!(projected.contains("Source body clipped") && projected.contains("-Step lookup"));
        assert!(projected.contains(&ps_literal(&bridge.job_path("out", "br-001", "json"))));
        assert_eq!(std::fs::read_to_string(&canonical).unwrap(), "canonical packet");
        spec["jobs"][2]["plan_id"] = json!("p-incorrect");
        let refused_dir = dir.path().join("refused");
        assert!(bundle_project(&spec, &refused_dir).unwrap_err().to_string().contains("plan_id"));
        assert!(!refused_dir.exists());
    }

    fn assert_frozen_bridge_projection_plan(bridge: &Bridge, plan: &Value, plan_bytes: &[u8]) {
        assert_eq!(std::fs::read(&bridge.plan_file).unwrap().as_slice(), plan_bytes, "plan.json bytes changed");
        let saved = bridge.load_plan().unwrap();
        assert_eq!(saved["options"]["candidates"], json!(5));
        assert_eq!(saved["options"]["max_sources"], json!(60));
        assert_eq!(saved["sources"], plan["sources"], "frozen candidate order or provenance changed");
        for (address, card) in plan["cards"].as_object().unwrap() {
            assert_eq!(saved["cards"][address.as_str()]["fingerprint"], card["fingerprint"], "endpoint {address}");
        }
    }

    #[test]
    fn p3_10_bridge_projects_compact_frozen_candidates_without_changing_plan() {
        let work = tempfile::tempdir().unwrap();
        let (bridge, plan) = compact_bridge_projection_fixture(work.path());
        let plan_bytes = std::fs::read(&bridge.plan_file).unwrap();
        // Opening a frozen plan through the CLI also checks that its 5/60 options match the defaults.
        assert_eq!(cli(&[
            "-Step".into(), "plan".into(), "-CitationKey".into(), bridge.key.clone(),
            "-Staging".into(), bridge.staging.clone(), "-Work".into(), bridge.work.clone(),
        ]).unwrap(), 0);
        let packet = std::fs::read_to_string(bridge.job_path("jobs", "br-001", "md")).unwrap();
        assert_frozen_bridge_projection_plan(&bridge, &plan, &plan_bytes);
        let (sources, appendix) = packet.split_once("\n## 冻结候选卡片").expect("frozen candidate appendix");
        assert!(appendix.starts_with('\n'), "expected the frozen candidate heading on its own line");
        assert!(sources.lines().any(|line| line == PROJECTION_HEADER), "missing compact projection header");

        let mut source_lists = sources.split("\n## Source ").skip(1);
        for (source, ids, leading_via) in [
            ("New2026/1|a", ["C01", "C02", "C03", "C04", "C05"], "relatedness,term"),
            ("New2026/1|b", ["C02", "C01", "C03", "C04", "C05"], "relatedness"),
        ] {
            let section = source_lists.next().expect("one section per source");
            assert!(section.starts_with(source), "unexpected source section: {section}");
            let (_, candidates) = section.split_once("\nCandidates:\n").expect("source candidate list");
            let rows: Vec<_> = candidates.lines().map_while(|line| line.strip_prefix("- ")).collect();
            assert_eq!(rows.len(), ids.len(), "candidate count for {source}");
            for (rank, (row, id)) in rows.iter().zip(ids).enumerate() {
                assert!(row.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word == id), "expected {id} at rank {} for {source}: {row}", rank + 1);
                let via = if rank == 0 { leading_via } else { "relatedness" };
                assert_eq!(row.split_once("via=").map(|(_, value)| value.trim()), Some(via));
            }
        }
        assert!(source_lists.next().is_none());

        let blocks: Vec<_> = appendix.split("\nSELF-CHECK:").next().unwrap().split("\n### ").skip(1).collect();
        assert_eq!(blocks.len(), 5, "one appendix block per distinct candidate");
        for (block, (address, id)) in blocks.iter().zip([
            ("Old2020/1|a", "C01"), ("Old2020/1|b", "C02"), ("Old2020/1|c", "C03"),
            ("Old2020/1|d", "C04"), ("Old2020/1|e", "C05"),
        ]) {
            let heading = block.lines().next().unwrap();
            assert!(heading.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word == id), "missing {id} in {heading}");
            assert!(block.contains(address), "missing candidate address {address}");
            let title = plan["cards"][address]["title"].as_str().unwrap();
            assert!(block.contains(title), "missing candidate title {title}");
            assert_eq!(packet.matches(title).count(), 1, "duplicated candidate title {title}");
        }
        let formal = blocks[0];
        let empirical = blocks[1];
        for fact in ["提前公布评分规则可以减少无效投入", "均衡中的无效投入减少一半", "不同类型必须面对同一评分规则"] {
            assert!(formal.contains(fact), "formal digest lost {fact}");
        }
        for omitted in ["逐项展开恒等式第 24 步", "逐项展开恒等式第 48 步", "| --- | --- | --- |", "| 原始网格行 36 |", "| 估计 | 值 | 不确定性 | 规格 |"] {
            assert!(!packet.contains(omitted), "packet inlined {omitted}");
        }
        assert!(formal.contains(r#"cards["Old2020/1|a"].body"#), "missing exact locator for omitted frozen evidence");
        assert!(formal.contains("摘要省略了部分正文"), "missing omission note");
        // Allow room for the heading, metadata, and locator around a digest targeting 600–900 characters.
        assert!(formal.chars().count() <= 1_050, "formal candidate block is oversized");
        for fact in ["首批参与企业的平均处理效应", "无效投入减少 4.2 个百分点", "样本只覆盖试点城市",
            "[[Old2020/1|b|a]] 无效投入", "值：-4.2", "不确定性：标准误 0.8", "规格：城市固定效应"] {
            assert!(empirical.contains(fact), "empirical digest lost {fact}");
        }
    }

    #[test]
    fn p3_10_bridge_resume_reemits_oversized_legacy_packet_without_changing_plan() {
        let work = tempfile::tempdir().unwrap();
        let (bridge, plan) = compact_bridge_projection_fixture(work.path());
        let plan_bytes = std::fs::read(&bridge.plan_file).unwrap();
        bridge.ensure_plan_files(&bridge.load_plan().unwrap()).unwrap();
        let packet_path = bridge.job_path("jobs", "br-001", "md");
        let fresh = std::fs::read_to_string(&packet_path).unwrap();

        let full_body = plan["cards"]["Old2020/1|a"]["body"].as_str().unwrap();
        let legacy = format!(
            "# Bridge job br-001\n\nOwner: Xingtong Chen\n\n## 冻结候选卡片\n\n### Old2020/1|a\n\n{full_body}\n"
        );
        std::fs::write(&packet_path, legacy).unwrap();
        bridge.ensure_plan_files(&bridge.load_plan().unwrap()).unwrap();

        let refreshed = std::fs::read_to_string(&packet_path).unwrap();
        assert!(refreshed == fresh, "resume did not replace the oversized packet with the current projection");
        assert!(refreshed.lines().any(|line| line == PROJECTION_HEADER));

        let plan_header = format!("Plan: {}", plan["plan_id"].as_str().unwrap());
        let wrong_plan = fresh.replacen(&plan_header, "Plan: p-stale", 1);
        let instructions = work.path().join("dsh-bridge-instructions.zh.md");
        std::fs::write(&packet_path, wrong_plan).unwrap();
        std::fs::write(&instructions, "旧任务指令\n").unwrap();
        bridge.ensure_plan_files(&bridge.load_plan().unwrap()).unwrap();

        assert!(std::fs::read_to_string(&packet_path).unwrap() == fresh, "resume did not replace the wrong-plan packet");
        let current = util::read_text(ps::join_path(&scripts_dir(), "dsh-bridge-instructions.zh.md")).unwrap();
        assert_eq!(std::fs::read_to_string(&instructions).unwrap(), current);
        assert_frozen_bridge_projection_plan(&bridge, &plan, &plan_bytes);
    }

    #[test]
    fn p4_11_bridge_refreshes_v1_and_preserves_current_v2_packets() {
        let work = tempfile::tempdir().unwrap();
        let (bridge, plan) = compact_bridge_projection_fixture(work.path());
        let plan_bytes = std::fs::read(&bridge.plan_file).unwrap();
        let plan_header = format!("Plan: {}", plan["plan_id"].as_str().unwrap());
        let v2_header = format!("# Bridge job br-001\n\nProjection: bridge-compact-v2\n{plan_header}\n");
        let jobs = work.path().join("jobs");
        std::fs::create_dir(&jobs).unwrap();
        let packet_path = jobs.join("br-001.md");
        std::fs::write(&packet_path, format!(
            "# Bridge job br-001\n\nProjection: bridge-compact-v1\n{plan_header}\nOwner: Xingtong Chen\n\n旧候选摘要\n"
        )).unwrap();

        bridge.ensure_plan_files(&bridge.load_plan().unwrap()).unwrap();
        let refreshed = std::fs::read_to_string(&packet_path).unwrap();
        assert_frozen_bridge_projection_plan(&bridge, &plan, &plan_bytes);
        assert!(refreshed.starts_with(&v2_header), "resume kept the v1 packet with a matching Plan header");
        let rendered = bridge.job_text(&plan, &plan["jobs"][0]);
        assert!(rendered.starts_with(&v2_header), "job_text did not emit the v2 header");
        assert_eq!(refreshed, rendered);

        let old_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::File::options().write(true).open(&packet_path).unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(old_time)).unwrap();
        let modified = std::fs::metadata(&packet_path).unwrap().modified().unwrap();
        bridge.ensure_plan_files(&bridge.load_plan().unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(&packet_path).unwrap(), refreshed);
        assert_eq!(std::fs::metadata(&packet_path).unwrap().modified().unwrap(), modified,
            "resume rewrote the current packet with a matching Plan header");
        assert_frozen_bridge_projection_plan(&bridge, &plan, &plan_bytes);
    }

    #[test]
    fn p4_11_bridge_candidate_digest_caps_utf8_bytes_and_keeps_decisive_facts() {
        let background = "企业每期重新核算内部成本并审查上一期的决策。".repeat(38);
        let formal = format!(
            "**设定**\n{background}\n\n**结果**\n\n\
             | 结果 | 逻辑力度 | 作用域 / 条件 | 依据状态 |\n\
             | --- | --- | --- | --- |\n\
             | 均衡唯一 | 充分条件 | 成本函数严格凸 | 已证 |"
        );
        let empirical = format!(
            "**设定**\n{background}\n\n**估计**\n\n\
             | 估计 | 值 | 不确定性 | 规格 |\n\
             | --- | --- | --- | --- |\n\
             | 政策效应 | -4.2 | 标准误 0.8 | 城市固定效应 |\n\n\
             **识别假设**\n若无政策，两组维持平行趋势。"
        );
        let cases: [(&str, String, &[&str]); 2] = [
            ("formal", formal, &["均衡唯一", "充分条件", "成本函数严格凸", "已证"]),
            ("empirical", empirical, &["政策效应", "-4.2", "标准误 0.8", "城市固定效应", "两组维持平行趋势"]),
        ];
        let mut sizes = Vec::new();
        for (form, body, facts) in cases {
            assert!((2_500..=3_100).contains(&body.len()), "{form} fixture must exercise multibyte clipping");
            let digest = candidate_digest(&body);
            for &fact in facts {
                assert!(digest.contains(fact), "{form} digest lost {fact}: {digest}");
            }
            sizes.push((form, digest.len()));
        }
        assert!(sizes.iter().all(|(_, bytes)| *bytes <= 850), "850-byte candidate budget exceeded: {sizes:?}");
    }

    #[test]
    fn p4_11_bridge_shares_packet_metadata_and_keeps_exact_frozen_locators() {
        let bridge = Bridge { plan_file: "frozen/plan.json".into(), ..Bridge::default() };
        let mut plan = json!({
            "plan_id": "p-dictionary", "profile": "book",
            "cards": {"New/1": {"title": "源", "type": "idea", "body": "源卡正文。"}},
            "sources": [{"address": "New/1", "candidates": [
                {"address": "7/1|a", "via": ["relatedness"]},
                {"address": "7/1|b", "via": ["term"]},
                {"address": "7/1|c", "via": ["relation"]},
            ]}],
        });
        let endpoints = [
            ("C01", "7/1|a", "最低成本的条件", "内点解存在。"),
            ("C02", "7/1|b", "投入选择的条件", "最优投入为正。"),
            ("C03", "7/1|c", "均衡存在的条件", "固定点存在。"),
        ];
        for (_, address, title, body) in endpoints {
            plan["cards"][address] = json!({
                "address": address, "title": title, "body": body,
                "workspace": "human", "book": "CommonBook2026", "type": "model",
                "form": "formal", "facet": "判别条件",
            });
        }
        let packet = bridge.job_text(&plan, &json!({"id": "br-001", "sources": ["New/1"]}));
        for (id, address, title, body) in endpoints {
            assert!(packet.contains(&format!("- {id} {address}; via=")), "missing source reference for {address}");
            let heading = format!("\n### {id} {address} — {title}\n");
            let block = packet.split_once(&heading).expect("exact frozen endpoint heading").1
                .split("\n### ").next().unwrap();
            let locator = format!("cards[{}].body", json!(address));
            assert_eq!(packet.matches(&locator).count(), 1, "missing or repeated frozen locator for {address}");
            assert!(block.contains(&locator) && block.contains(body), "{address} lost its frozen evidence");
        }
        // Count values across the packet without fixing the dictionary's notation or placement.
        for value in ["human", "CommonBook2026", "model", "formal", "判别条件"] {
            assert_eq!(packet.matches(value).count(), 1, "shared metadata value {value} must be stored once");
        }
    }

    #[test]
    fn values_compare_as_powershell_compares_them() {
        assert!(ceq(&json!("a"), "a") && !ceq(&json!("A"), "a") && !ceq(&Value::Null, ""));
        assert!(ceqv(&Value::Null, &Value::Null) && !ceqv(&json!(""), &Value::Null));
        assert!(!ne_one(&json!(1)) && !ne_one(&json!(1.0)) && ne_one(&json!("x")) && ne_one(&Value::Null));
        assert_eq!(source_rank(&json!({ "type": "model", "level": "formal" })), 0);
        assert_eq!(source_rank(&json!({ "type": "event" })), 5);
    }

    #[test]
    fn bridge_literals_preserve_overlapping_unicode_matches_and_folded_aliases() {
        let terms = ["政策", "政策政策", "Policy", "POLICY", "ßa", "ssa"];
        let docs = ["政策政策政策 policy", "SSA ßa", "prepolicy"].map(fold_search);
        let hits = literal_hits(terms.into_iter(), &docs).unwrap();
        for term in terms {
            let term = fold_search(term);
            let expected: Vec<_> = docs.iter().enumerate()
                .filter_map(|(index, text)| text.contains(&term).then_some(index)).collect();
            assert_eq!(hits[&term], expected);
        }
        assert_eq!(hits.len(), 5);
    }

    #[test]
    fn schema_two_freezes_one_shape_per_head_and_refuses_conflicting_evidence() {
        let mut shapes = Map::new();
        let model = json!({"head":{"address":"Old/1|a"},"parts":[{"address":"b"},{"address":"a"},{"address":"b"}],
            "build":{"setting":"a","closure":[{"from":"a","to":"b"}],"reach_in":[{"from":"b"}],
                     "forward":[{"to":"c"}],"unanchored":[{"unit":"d"}],"beyond_level":[{"address":"e"}]}});
        let mut part = json!({"address":"a","model":model});
        freeze_model(&mut part, &Value::Null, &mut shapes).unwrap();
        let mut head = json!({"address":"Old/1|a","card_id":"stable-head","model":model});
        freeze_model(&mut head, &Value::Null, &mut shapes).unwrap();
        assert!(part.get("model").is_none() && head.get("model").is_none());
        assert_eq!(part["model_ref"], head["model_ref"]);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes["Old/1|a"]["head_card_id"], "stable-head");
        assert_eq!(shapes["Old/1|a"]["members"], json!(["a", "b"]));
        assert_eq!(shapes["Old/1|a"]["faults"], json!([
            "closure|a|b||", "reach_in|b|||", "forward||c||", "unanchored|||d|", "beyond_level||||e",
        ]));

        for (field, changed) in [("setting", json!("different")), ("faults", json!([])), ("head_card_id", json!("other"))] {
            let mut artifact = json!({"model_shapes":shapes});
            artifact["model_shapes"]["Old/1|a"][field] = changed;
            let error = freeze_model(&mut head, &artifact, &mut shapes).unwrap_err();
            assert!(message(&error).contains("conflicting Bridge model shapes"));
        }
    }

    #[test]
    fn schema_two_readers_hash_the_frozen_artifact_before_resolving_a_dangling_ref() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.json").display().to_string();
        let bridge = Bridge { plan_file: path.clone(), key: "New".into(), ..Bridge::default() };
        let mut artifact = json!({"schema":2,"citation_key":"New",
            "cards":{"New/1":{"model_ref":"New/1"}},"model_shapes":{}});
        artifact["plan_id"] = json!("p-unverified");
        canon::save_json(&path, &artifact).unwrap();
        assert!(message(&bridge.load_plan().unwrap_err()).contains("plan fingerprint"));
        stamp_plan(&mut artifact);
        canon::save_json(&path, &artifact).unwrap();
        assert!(message(&bridge.load_plan().unwrap_err()).contains("dangling or invalid Bridge model_ref"));
        artifact["report_id"] = json!(format!("r-{}", canon::content_hash(&artifact, &["report_id", "created_at"])));
        assert!(message(&report::validate_published(&artifact).unwrap_err()).contains("dangling or invalid Bridge model_ref"));
        artifact["model_shapes"]["New/1"] = json!({"head":"New/1","setting":null,"members":[],"faults":[]});
        stamp_plan(&mut artifact);
        canon::save_json(&path, &artifact).unwrap();
        let loaded = bridge.load_plan().unwrap();
        assert_eq!(frozen_model(&loaded, &loaded["cards"]["New/1"])["head"], "New/1");
        assert!(loaded["cards"]["New/1"].get("model").is_none());
    }
}
