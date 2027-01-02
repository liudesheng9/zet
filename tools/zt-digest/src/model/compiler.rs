//! `zt-digest model` (model-compiler.ps1): the deterministic half of the
//! book digest's model compiler. Sonnet plans each model (plan.json);
//! DeepSeek writes briefs, Card bodies, charts, Derivation parts, and reviews;
//! this tool does everything between them without a model.
//!
//!   zt-digest model -Step brief|validate|apply|derive|review|split|close|report|resume
//!                         |explain|explain-check|explain-apply|explain-report
//!                   -Work <folder> [-Staging <folder>] [-Models a,b] [-Plan <file>] [-Need a=N;b=M]
//!                   [-Changed] [-Rebuild] [-IndependentReview] [-Batch] [-Level concept|formal|empirical]
//!                   [-MaxSentences 12] [-MaxChars 400]
//!                   [-MaxSteps 6] [-MaxExplainSentences 16] [-MaxExplainChars 600] [-MaxParts 0]
//!                   [-BriefDoc f] [-FillDoc f] [-ReviewDoc f] [-Job <id>] [-File <file>]
//!
//!   zt-digest model -Step fill -Staging <folder> -BatchesFile <file> -RenewUnits <file>
//!
//! One batch shares the work folder -Work: state.json and one folder per model
//! (<slug>: the address with / \ | replaced by _). Every step prints compact
//! JSON last, except validate and explain-check, which print fault lines and
//! `faults: N`. The steps, the files, and the job texts are the script's; see
//! docs/wiki/digest-scripts.md and docs/wiki/zt-digest.md.

use crate::ps::{self, CiMap, each, list, pipe, s, truthy};
use super::text::{self, derives, line_of, ref_of};
use super::{Scripts, context, get_model, read_calls};
use crate::args::Args;
use crate::calls;
use crate::check::Check;
use crate::ledger::batch::is_transport_fault;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}

pattern!(SLUG, r"[\\/|]");
pattern!(CITATION_KEY, r"^[A-Za-z][A-Za-z0-9_-]{0,127}$");
pattern!(RESERVED_CITATION_KEY, r"(?i)^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$");
pattern!(OTHER_REF, r"(?i)^(.+)#(.+)$");
pattern!(
    CONNECTION_HANDLE,
    r"^(?:[A-Za-z][A-Za-z0-9_-]{0,127})?~([1-9][0-9]*)#([1-9][0-9]*)$"
);
pattern!(RESERVED_CONNECTION_PREFIX, r"(?i)^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])~");
pattern!(OK_LINE, r"(?i)^\d+ ok (.+)$");
pattern!(ERROR_LINE, r"(?i)^\d+ error (.*)$");
pattern!(SETTING_OR_PREMISES, r"(?i)设定|前提|premises");
pattern!(SOURCE_REF, r"(?i)^(.+?):(\d+)(?:-(\d+))?$");
pattern!(TABLE_EDGE, r"(?i)<table\b|</table\s*>");
pattern!(TABLE_CAPTION, r"(?i)^\s*(?:\*\*)?(?:表|table)\s*(?:[a-z]?\d+|[ivxlc]+\b)");
pattern!(TABLE_NOTE, r"(?i)^\s*(?:(?:注|附注|说明|资料来源|数据来源|来源|notes?|source)\s*[：:.]|\\?\*+\s*p\s*[<＜])");
pattern!(EQUATION_TAG, r"\\tag\*?\s*\{([^{}]+)\}|[（(]([A-Za-z]?\d+(?:[.\-]\d+)*[A-Za-z′']*)[）)]");
pattern!(FIGURE_PREFIX, r"(?i)^\s*(图|Figure|Fig\.)\s*");
pattern!(TODO_BODY, r"(?i)^\s*待写\s*$");
// A whole 待写 line, or an unwritten line of a setting's **直觉** section (`- 是什么：待写`).
pattern!(TODO_LINE, r"(?i)(^|\n)\s*(-\s*(是什么|为什么需要|怎样进入模型)\s*[：:]\s*)?待写\s*($|\n)");
// An unwritten 直觉 line alone: `intuition_entries` sends it back, so `unwritten_entries` reads the body without it.
pattern!(INTUITION_TODO, r"(?m)^\s*-\s*(是什么|为什么需要|怎样进入模型)\s*[：:]\s*待写\s*$");
pattern!(CHART, r"(?i)```chart");
pattern!(FAULTS_LINE, r"(?i)^faults: \d+");
pattern!(FAULTS_PREFIX, r"(?i)^faults: ");
pattern!(STYLE_FAULT, r"(?i)^(\S+) (R\d+ .*)$");
pattern!(REFUSED, r"(?i)^(\S+): ");
pattern!(LIST_ITEM, r"(?i)^\s*-");
pattern!(COMMA, r",");

const STEPS: [&str; 17] = [
    "brief", "fill", "validate", "plan-status", "apply", "derive", "review", "review-audit", "split", "close", "defer", "report", "resume", "explain", "explain-check",
    "explain-apply", "explain-report",
];
/// Folds one move map (old address → new address, every Card a write renumbered) into the run's
/// renames (address when the run began → address now).
fn track_renames(renamed: &mut BTreeMap<String, String>, map: &Map<String, Value>) {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for current in renamed.values_mut() {
        if let Some(to) = map.get(current.as_str()).and_then(Value::as_str) {
            seen.insert(current.clone());
            *current = to.to_string();
        }
    }
    for (from, to) in map {
        if !seen.contains(from) && !renamed.contains_key(from)
            && let Some(to) = to.as_str()
        {
            renamed.insert(from.clone(), to.to_string());
        }
    }
}

/// Where a Card the plan named stands now.
#[cfg(test)]
fn current_address(renamed: &BTreeMap<String, String>, at: &str) -> String {
    renamed.get(at).cloned().unwrap_or_else(|| at.to_string())
}

/// One model's folder and artifact stem: the address with `\`, `/` and `|` replaced by `_`.
/// Adoption reads the retained plans and states by the same name the compiler writes them.
pub(crate) fn slug_of(address: &str) -> String {
    SLUG.replace_all(address, "_").into_owned()
}
/// A premise that states a mathematical unit (a Model Card with a unit form) is cited, not taken in.
const UNIT_FORMS: [&str; 6] = ["definition", "axiom", "theorem", "proposition", "lemma", "corollary"];

fn is_math_unit_structure(st: &Value) -> bool {
    !st["form"].is_null() && !s(&st["form"]).trim().is_empty()
}
/// The CRLF line end the ported PowerShell job texts kept.
const CR: &str = "\r\n";

#[derive(Clone)]
struct Params {
    step: String,
    work: String,
    staging: String,
    models: String,
    plan: String,
    need: String,
    changed: bool,
    rebuild: bool,
    /// close only: when nothing goes back to a writer, the batch report runs in the same process.
    report: bool,
    /// review only: the reviewer is its own conversation (`<slug>:review`) instead of the model's.
    independent_review: bool,
    /// split only: fail with non-zero exit if any pending formal review JSON is missing, invalid, or incomplete.
    strict_audit: bool,
    /// explain only (§3.7): the batch's own explain round — one job per model continuing `<slug>:brief`,
    /// with the architect's design entry from `plan.json`.
    batch: bool,
    level: String,
    max_sentences: i64,
    max_chars: i64,
    max_steps: i64,
    max_explain_sentences: i64,
    max_explain_chars: i64,
    max_parts: i64,
    job: String,
    file: String,
}

#[derive(Clone)]
struct BatchSpec {
    work: String,
    models: String,
    need: String,
    jobs_file: String,
}

pub(crate) struct FillPermit {
    pub(crate) model: String,
    pub(crate) unit: String,
    pub(crate) token: i64,
    pub(crate) work_dir: String,
    pub(crate) plan_sha256: String,
}

#[derive(Clone)]
struct Docs {
    brief: String,
    fill: String,
    review: String,
    explain: String,
    /// The empirical path's brief and evidence review (docs/empirical-models-proposal.md §8.2).
    brief_empirical: String,
    review_empirical: String,
}

struct Compiler {
    p: Params,
    zt: Option<Zt>,
    state: Value,
    state_file: String,
    /// `$Helper`, `$PSCommandPath`, `$Check`: the names job files carry.
    helper: String,
    check: String,
    docs: Docs,
    explain_args: String,
    limits: String,
    unit_cache: HashMap<String, bool>,
    figures: Option<CiMap<Value>>,
    /// What the accepted plan's source faults recorded, for the step's own report line.
    source_report: Option<Value>,
    /// plan.json per model folder, as Get-PlanPart reads it (the step never writes it).
    plans: HashMap<String, Value>,
    /// Every Card this run renumbered: its address when the run began → its address now. A plan names
    /// the Cards it merges by their addresses at planning time (ebrill2001modern pilot 2026-11-09).
    /// Multi-batch mode suppresses per-batch stdout and captures the last JSON object here.
    silent_out: bool,
    last_out: Option<Value>,
    brief_cache: Option<context::BriefBatchCache>,
    model_cache: CiMap<Value>,
    card_cache: CiMap<Value>,
    preexisting_ops: HashSet<(String, String)>,
    receipt_addresses: CiMap<ReceiptAddresses>,
    #[cfg(test)]
    archive_call: Option<Box<dyn FnMut(&str, Value) -> Result<Value>>>,
}

struct SourceSpan {
    file: String,
    start: usize,
    end: usize,
}

impl SourceSpan {
    fn parse(reference: &str) -> Result<Self> {
        let fields = SOURCE_REF.captures(reference.trim())
            .with_context(|| format!("invalid source reference {reference:?}"))?;
        let file = fields[1].trim().replace('\\', "/");
        let start = fields[2].parse::<usize>().with_context(|| format!("invalid source {reference}"))?;
        let end = fields.get(3).map_or(Ok(start), |m| m.as_str().parse::<usize>())
            .with_context(|| format!("invalid source {reference}"))?;
        if file.is_empty() || start == 0 || end < start {
            bail!("invalid source range {reference}");
        }
        Ok(Self { file, start, end })
    }
}

// Line numbers are one-based and inclusive throughout packet construction.
struct SourceFile {
    lines: Vec<String>,
    blocks: Vec<(usize, usize)>,
}

impl SourceFile {
    fn read(path: &str) -> Result<Self> {
        let lines = ps::read_lines(path)?;
        let mut blocks = Vec::new();
        let mut table: Option<usize> = None;
        let mut equation = None;
        let mut fence: Option<&str> = None;
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if let Some(marker) = fence {
                if trimmed.starts_with(marker) {
                    fence = None;
                }
                continue;
            }
            if trimmed.starts_with("~~~") || trimmed.starts_with("\x60\x60\x60") {
                fence = Some(&trimmed[..3]);
                continue;
            }
            let number = index + 1;
            for edge in TABLE_EDGE.find_iter(line) {
                if edge.as_str().starts_with("</") {
                    if let Some(open) = table.take() {
                        let start = (open.saturating_sub(4)..open)
                            .rev().find(|&i| TABLE_CAPTION.is_match(&lines[i])).unwrap_or(open);
                        let end = (index + 1..lines.len().min(index + 5))
                            .filter(|&i| TABLE_NOTE.is_match(&lines[i])).last().unwrap_or(index);
                        blocks.push((start + 1, end + 1));
                    }
                } else {
                    table.get_or_insert(index);
                }
            }
            for _ in line.match_indices("$$") {
                if let Some(open) = equation.take() {
                    blocks.push((open, number));
                } else {
                    equation = Some(number);
                }
            }
        }
        if let Some(open) = table {
            bail!("invalid source: unclosed table in {path} at line {}", open + 1);
        }
        if let Some(open) = equation {
            bail!("invalid source: unclosed display equation in {path} at line {open}");
        }
        Ok(Self { lines, blocks })
    }

    fn expand(&self, span: &SourceSpan) -> Result<(usize, usize)> {
        let (mut start, mut end) = (span.start, span.end);
        if end > self.lines.len() {
            bail!("source {}:{start}-{end} out of bounds ({} lines)", span.file, self.lines.len());
        }
        loop {
            let previous = (start, end);
            for &(first, last) in &self.blocks {
                if first <= end && start <= last {
                    start = start.min(first);
                    end = end.max(last);
                }
            }
            if previous == (start, end) {
                return Ok(previous);
            }
        }
    }
}

struct SourceExcerpt {
    key: String,
    file: String,
    start: usize,
    end: usize,
}

fn pinned_equations(part: &Value, spans: &[SourceSpan], inventory: &Value, emitted: &mut HashSet<String>) -> String {
    let mut references = strings(&part["inventory_refs"]);
    references.extend(strings(&part["obligations"]));
    references.push(s(&part["inventory_ref"]));
    let mut tags = HashSet::new();
    for field in ["from", "to"] {
        for tag in EQUATION_TAG.captures_iter(&s(&part[field])) {
            let value = tag.get(1).or_else(|| tag.get(2)).unwrap();
            tags.insert(ps::key(value.as_str().trim()));
        }
    }
    let mut text = String::new();
    for eq in list(&inventory["equations"]) {
        let id = s(&eq["id"]);
        let file = s(&eq["file"]).replace('\\', "/");
        let start = eq["start_line"].as_u64().unwrap_or_default() as usize;
        let end = eq["end_line"].as_u64().unwrap_or_default() as usize;
        let tag = s(&eq["tag"]);
        let selected = ps::is_in(&id, &references) || spans.iter().any(|span| {
            ps::eq(&span.file, &file)
                && (span.start <= end && start <= span.end || tags.contains(&ps::key(&tag)))
        });
        if !selected || id.is_empty() {
            continue;
        }
        if text.is_empty() {
            text.push_str("\r\n### 固定原式\r\n\r\n");
        }
        if emitted.insert(id.clone()) {
            text += &format!("[{id}] {file}:{start}-{end}，标签 {tag}\r\n\r\n");
            text += "$$";
            text += &s(&eq["tex"]);
            text += "$$\r\n\r\n";
        } else {
            text += &format!("见 [{id}]\r\n");
        }
    }
    text
}

struct ReceiptAddresses {
    by_id: HashMap<String, String>,
    missing_card_ids: bool,
}

const BUILD_BATCH_ITEMS: usize = 64;
const BUILD_BATCH_BYTES: usize = 900 * 1024;

#[derive(Default)]
struct BuildBatch {
    ops: Vec<Value>,
    bytes: usize,
}

/// What explain-apply would do with one job's result file.
#[derive(Default)]
struct ExplainCheck {
    faults: CiMap<String>,
    candidates: Vec<Candidate>,
    blocked: Vec<String>,
    refused: Vec<String>,
    kept: Vec<String>,
}

struct Candidate {
    address: String,
    title: String,
    facet: String,
    body: String,
    old: String,
    base: String,
}

fn edit_base(card: &Value) -> Result<&str> {
    card["text"].as_str().context("Card read omitted the authored text needed to guard an edit")
}

const SPLIT_DERIVATION_PURPOSE: &str = "目的：待写。\n\n";

fn check_split_skeleton_body(address: &str, current: &str, initial: &str, skeleton: &str) -> Result<bool> {
    let normalize = |body: &str| body.trim().replace("\r\n", "\n");
    let current = normalize(current);
    let initial = normalize(initial);
    let skeleton = normalize(skeleton);
    if current == skeleton {
        Ok(false)
    } else if current == initial
        || initial.strip_prefix(SPLIT_DERIVATION_PURPOSE) == Some(current.as_str())
        || skeleton.strip_prefix(SPLIT_DERIVATION_PURPOSE) == Some(current.as_str())
    {
        Ok(true)
    } else {
        bail!("split Card {address} was modified outside split recovery; refusing to overwrite");
    }
}

/// What a split hands to the conversation that continues.
struct Follow {
    model: String,
    job: Option<String>,
    text: String,
    ids: Vec<String>,
    /// Explicit repair targets, including a faulty head even when it already has a writer.
    cards: Vec<String>,
    /// Structured close diagnostics, keyed by the repair address.
    fault_kinds: Vec<(String, &'static str)>,
}

/// Adds one follow-up to the conversation it belongs to (`new:<model>` when no job wrote it yet).
fn add_follow(follow: &mut CiMap<Follow>, r: Follow) {
    let key = r.job.clone().unwrap_or_else(|| format!("new:{}", r.model));
    let (text, mut ids, mut cards, mut fault_kinds) = match follow.get(&key) {
        Some(was) => (was.text.clone(), was.ids.clone(), was.cards.clone(), was.fault_kinds.clone()),
        None => (String::new(), Vec::new(), Vec::new(), Vec::new()),
    };
    for i in r.ids {
        if !ids.contains(&i) {
            ids.push(i);
        }
    }
    for a in r.cards {
        if !cards.contains(&a) {
            cards.push(a);
        }
    }
    fault_kinds.extend(r.fault_kinds);
    let entry = Follow { model: r.model, job: r.job, text: format!("{text}{}\n", r.text), ids, cards, fault_kinds };
    follow.insert(&key, entry);
}

struct FormalInputs {
    head_body: String,
    cards: Vec<(String, String, String, Vec<String>)>,
    inv: Option<Value>,
    inventory_fault: Option<String>,
}

#[derive(Debug)]
struct CloseFault {
    address: String,
    kinds: Vec<&'static str>,
    text: String,
}

#[derive(Default)]
struct FaultGroup {
    kinds: Vec<&'static str>,
    lines: Vec<String>,
}

impl FaultGroup {
    fn push(&mut self, kind: &'static str, line: String) {
        if !self.kinds.contains(&kind) {
            self.kinds.push(kind);
        }
        self.lines.push(line);
    }

    fn render(self, address: String, heading: &str, keep: &str) -> CloseFault {
        let bullets = self.lines.iter().map(|line| format!("- {line}")).collect::<Vec<_>>().join("\n");
        let text = format!("## 修正：[[{address}]]\n\n{heading}：\n{bullets}\n{keep}\n");
        CloseFault { address, kinds: self.kinds, text }
    }
}

fn diagnostic_kind(d: &zt_check::core::Diagnostic) -> &'static str {
    match d.rule.as_str() {
        "R22" => "math",
        "R14" => "derivation",
        "EM4" => "identification",
        "EM1" | "EM2" | "EM3" if d.fault != "missing_labels" => "empirical_content",
        "FM3" => super::formal::formal_fault_kind(d),
        _ => "format",
    }
}

fn gate_kind(key: &str) -> &'static str {
    match key {
        "cite" => "cite",
        "first" => "first",
        "unused" => "unused",
        "equation" | "math" => "math",
        "assumption" | "stated" | "conditions" => "conditions",
        "variant_change" | "spec_in_chapter" | "spec_unbound" => "spec_unbound",
        "uncovered" | "symbol_uncovered" => "symbol_uncovered",
        "forward" | "unanchored" | "setting_dependency" | "criterion_unbound"
        | "proof_unbound" | "experiment_unbound" | "start" | "dependency" => "dependency",
        _ => "format",
    }
}

impl CloseFault {
    fn notes(kind: &'static str, notes: Vec<(String, String)>) -> Vec<Self> {
        notes.into_iter().map(|(address, text)| Self { address, kinds: vec![kind], text }).collect()
    }

    fn substantive(&self) -> bool {
        self.kinds.iter().any(|&kind| matches!(kind,
            "dependency" | "setting_dependency" | "criterion_unbound" | "result_unbound"
            | "proof_unbound" | "experiment_unbound" | "symbol_uncovered" | "printed_mismatch"
            | "math" | "derivation" | "conditions" | "logical_force" | "justification"
            | "number_fidelity" | "estimate_unbound" | "spec_unbound" | "test_unbound"
            | "variable_uncovered" | "identification" | "empirical_content"
        ))
    }
}

// The native build report combines attribution and justification under result_unbound.
// Separate the two at the raw fault boundary, before formatting any repair notes.
fn attribution_only(fix: &str) -> bool {
    (fix.contains("source attribution") || fix.contains("来源：") || fix.contains("来源:"))
        && !fix.contains("justification") && !fix.contains("依据") && !fix.contains("证明")
}

fn extract_backtick_after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    let rest = text.split_once(marker)?.1;
    let end = rest.find('`')?;
    let value = rest[..end].trim();
    (!value.is_empty()).then_some(value)
}

fn companion_role_target<'a>(name: &str, fix: &'a str) -> Option<&'a str> {
    match name {
        "proof_unbound" => extract_backtick_after(fix, "is filed under Result `"),
        "symbol_uncovered" => extract_backtick_after(fix, "has no row in `"),
        _ => None,
    }
}

fn role_faults(
    model: &str,
    build: &Value,
    empirical: bool,
    own_addrs: &BTreeSet<String>,
) -> Vec<CloseFault> {
    let keys: &[&str] = if empirical {
        &["estimate_unbound", "spec_unbound", "test_unbound", "variable_uncovered", "beyond_level"]
    } else {
        &["formal_shape", "setting_dependency", "criterion_unbound", "result_unbound",
          "proof_unbound", "experiment_unbound", "symbol_uncovered"]
    };
    let mut entries = Vec::new();
    for &name in keys {
        for fault in list(&build[name]) {
            let address = s(&fault["address"]);
            let fix = s(&fault["fix"]);
            if address.is_empty() || fix.is_empty() {
                continue;
            }
            let kind = if name == "result_unbound" && attribution_only(&fix) {
                "result_source"
            } else {
                name
            };
            let label = if empirical { "实证模型" } else { "形式模型" };
            let text = format!(
                "## 修正：[[{address}]]\n\n构建检查（{label} [[{model}]]）：\n- {fix}\n不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n"
            );
            entries.push(CloseFault { address: address.clone(), kinds: vec![kind], text });
            if let Some(companion) = companion_role_target(name, &fix)
                && !ps::eq(companion, &address)
                && let Some(owned) = own_addrs.iter().find(|o| ps::eq(o, companion))
            {
                let ctext = format!(
                    "## 修正：[[{owned}]]\n\n构建检查（{label} [[{model}]]）：\n- {fix}\n不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n"
                );
                entries.push(CloseFault { address: owned.clone(), kinds: vec![kind], text: ctext });
            }
        }
    }
    entries
}

fn rereview_entry_parts(raw: &str) -> Option<(&str, &str)> {
    let (model, id) = raw.rsplit_once('#')?;
    let (model, id) = (model.trim(), id.trim());
    (!model.is_empty() && !id.is_empty()).then_some((model, id))
}

/// The 修正 notes for one model's build faults that a writer can repair in the Card it wrote:
/// (the Card the fault sits in, the note). A closure or forward fault is almost always a sentence
/// that says 依赖 in the wrong direction or about a Card outside the model (grossman2002integration
/// trial 6: a Model Card that "依赖" four Idea Cards of its group, and a 解读 line
/// "依赖这两个方向的 [[later part]] …" meaning the later part uses this one).
/// atkinson2015lectures (2026-11-01): a batch folder is named after its first model, so a rebuild whose first model
/// was also the first model of a finished batch reuses that folder and its state. The brief begins the batch's own
/// work order with the models it was given: the finished models leave the order (no later step writes or reports
/// them; the fill line of 13 models had overflowed its 400 characters), and their entries and step evidence stay
/// in `models`, which their completions read.
fn begin_batch_order(state: &mut Value, models: &[String]) {
    let kept: Vec<String> = list(&state["order"]).into_iter().map(s).filter(|m| models.iter().any(|x| ps::eq(x, m))).collect();
    state["order"] = json!(kept);
}

/// `-Step defer`: the models of a batch that `model-deps` released to wait leave the batch's order, so no
/// later step (apply, derive, review, split, close, report) writes or reports them, and their status is
/// `deferred`. Their plans are the caller's to set aside. Returns the models it deferred, in order.
fn defer_models(state: &mut Value, models: &[String]) -> Vec<String> {
    let order: Vec<String> = list(&state["order"]).into_iter().map(s).collect();
    let deferred: Vec<String> = order.iter().filter(|m| models.iter().any(|d| ps::eq(d, m))).cloned().collect();
    state["order"] = json!(order.iter().filter(|m| !deferred.contains(m)).collect::<Vec<_>>());
    for model in &deferred {
        state["models"][model]["status"] = json!("deferred");
    }
    deferred
}

fn close_entries(model: &str, build: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let keep = "不要增删其余内容，不要移动卡片。改完照常运行 CHECK。";
    for f in list(&build["closure"]) {
        let (from, to) = (s(&f["from"]), s(&f["to"]));
        out.push((from.clone(), format!(
            "## 修正：[[{from}]]\n\n构建检查（闭合）：这张卡有一句话写它依赖 [[{to}]]，而 [[{to}]] 不在本模型 [[{model}]] 里。原句：{}\n把这句改成不表示依赖的说法，句首用「参照」「对应」「对照」或「例示」，意思不变。这句话里不要留下任何读作依赖的词：依赖、依据、基于、建立在、取自、沿用、承接、用到、借用、代入、推导自。模型只依赖自己的分卡。{keep}\n",
            s(&f["note"])
        )));
    }
    for f in list(&build["forward"]) {
        let (from, to) = (s(&f["from"]), s(&f["to"]));
        out.push((from.clone(), format!(
            "## 修正：[[{from}]]\n\n构建检查（顺序）：这张卡有一句话以「依赖」指向构建顺序在后的 [[{to}]]，读作本卡依赖后面的卡。原句：{}\n若意思是后面的卡用到本卡，把句子改成「[[{to}]] 用到本卡的……」（链接放在句首）或「引出 [[{to}]]：……」。若本卡确实要用 [[{to}]] 的内容，改为依赖前面给出这项内容的那张分卡。{keep}\n",
            s(&f["note"])
        )));
    }
    for f in list(&build["reach_in"]) {
        let from = s(&f["from"]);
        out.push((from.clone(), format!(
            "## 修正：[[{from}]]\n\n构建检查（越界引用）：{}\n原句：{}\n按这个建议只改这句话。{keep}\n",
            s(&f["fix"]),
            s(&f["note"])
        )));
    }
    let setting = s(&build["setting"]);
    for f in list(&build["unanchored"]) {
        let at = s(&f["address"]);
        let anchor = if setting.is_empty() { String::new() } else { format!("，例如「依赖 [[{setting}]]：用到……」") };
        out.push((at.clone(), format!(
            "## 修正：[[{at}]]\n\n构建检查（未接上）：这张分卡没有依赖本模型里在它之前的任何分卡。{}\n加一句依赖它真正用到的前面那张分卡的话{anchor}，说明用到什么。{keep}\n",
            s(&f["fix"])
        )));
    }
    out
}

/// The 修正 notes for the supplied-step markers `model-finish` refuses: a marker is exactly
/// （补：书中未写） or （补：书中略去）; a writer that appends a note inside it (grossman2002integration
/// trial 7: 「（补：书中略去：两式相除）」) gets the Card back with the two allowed forms.
/// The planned Links a written part does not author: for each planned part this build wrote (not taken,
/// not existing), every `rests` and `of` reference that resolves to a part of this model must appear as a
/// relation from that part. `model-finish` refuses the model for each missing one (`does not author the
/// Link to … its accepted plan requires`), and before this nothing sent them back: on
/// grossman2002integration trial 10 close reported no fault and model-finish refused `7|a` because
/// `7|a|a|5` lacked its Link to `3|a|a|2`.
fn planned_link_entries(
    model: &str,
    plan_parts: &[Value],
    ids: &Value,
    models: &Value,
    resolve: &dyn Fn(&str) -> Option<String>,
    parts: &BTreeSet<String>,
    pairs: &BTreeSet<(String, String)>,
    rests: &BTreeSet<(String, String)>,
    formal_model: bool,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    // #197: the model's takes. Only a rests-on Link takes a shared part in, so a planned relation to a take
    // is authored by a rests-on Link alone; a `参照` leaves the take outside the build order.
    let taken: BTreeSet<String> = plan_parts
        .iter()
        .filter(|p| truthy(&p["take"]))
        .map(|p| s(&ids[&s(&p["id"])]))
        .filter(|a| !a.is_empty() && !a.contains('#'))
        .collect();
    for part in plan_parts {
        let id = s(&part["id"]);
        // A refilled part is rewritten by this build, so it authors its planned Links like a new one.
        if id.is_empty() || truthy(&part["take"]) || (truthy(&part["existing"]) && !truthy(&part["refill"])) {
            continue;
        }
        let address = s(&ids[&id]);
        if address.is_empty() || address.contains('#') {
            continue;
        }
        // Single authoritative relation-requirements extractor (Astra #1):
        // in Level 2 formal models, plain `of`/`after` are placement-only unless `kind` is explicitly set.
        let wanted = super::formal::planned_relations(part, formal_model);
        for (reference, why) in wanted {
            let Some(target) = resolve(&reference) else { continue };
            let take = taken.contains(&target);
            if ps::eq(&target, model) || (!parts.contains(&target) && !take) {
                continue;
            }
            let mut pieces = reference_pieces(ids, models, &reference);
            if pieces.is_empty() {
                pieces.push(target.clone());
            }
            let authored = if take { rests } else { pairs };
            if pieces.iter().any(|piece| authored.contains(&(address.clone(), piece.clone()))) {
                continue;
            }
            let reason = if why.is_empty() { String::new() } else { format!("计划写的关系：{why}。") };
            if take {
                out.push((address.clone(), format!(
                    "## 修正：[[{address}]]\n\n构建检查（计划的取用）：模型 [[{model}]] 的计划取用 [[{target}]]，并要求这张分卡依赖它。{reason}本模型没有分卡依赖 [[{target}]]，所以它不在模型里。在用到它的那句话里写「依赖 [[{target}]]：用到……」；「参照」「对应」只是提到，不会把它取进本模型。不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n"
                )));
                continue;
            }
            let split = if pieces.len() > 1 {
                let named: Vec<String> = pieces.iter().map(|p| format!("[[{p}]]")).collect();
                format!("[[{target}]] 已拆成 {}，Link 到给出所用结果的那一张即可。", named.join("、"))
            } else {
                String::new()
            };
            out.push((address.clone(), format!(
                "## 修正：[[{address}]]\n\n构建检查（计划的关系）：模型 [[{model}]] 的计划要求这张分卡写出它与 [[{target}]] 的关系，正文里还没有这条 Link。{reason}{split}\n在用到 [[{target}]] 的那句话里放上这条 Link，关系词紧贴在 Link 前（例如「依赖 [[{target}]]：用到……」），说明用到什么。不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n"
            )));
        }
    }
    out
}

/// The 修正 notes for the setting, assumption and definition parts this build wrote whose **直觉** section is
/// missing or not fully written (zt-digest 0.52.0). A part another model lends, or an existing part the plan
/// keeps, is not this build's to explain; an unwritten part (`待写`) goes back as a whole, not here. A setting
/// that `split` cut into pieces explains itself once, on its first piece; the later pieces continue it.
fn intuition_entries(plan_parts: &[Value], ids: &Value, st: &Value, empirical: bool) -> Vec<(String, String)> {
    let bodies: BTreeMap<String, String> = list(&st["parts"]).into_iter().map(|p| (s(&p["address"]), s(&p["body"]))).collect();
    let mut out = Vec::new();
    for part in plan_parts {
        let id = s(&part["id"]);
        if id.is_empty() || truthy(&part["take"]) || (truthy(&part["existing"]) && !truthy(&part["refill"])) || !text::wants_intuition(part, empirical) {
            continue;
        }
        let address = s(&ids[&id]);
        let Some(body) = bodies.get(&address) else { continue };
        if TODO_BODY.is_match(body) {
            continue;
        }
        if let Some(lack) = text::intuition_fault(body) {
            out.push((address.clone(), format!(
                    "## 修正：[[{address}]]\n\n构建检查（直觉）：{lack}。这张卡设定一个对象，读者先要知道它是什么、为什么需要它、它怎样进入模型。在设定内容之后、符号表和术语表之前写出这一节：\n\n**直觉**\n- 是什么：……\n- 为什么需要：……\n- 怎样进入模型：……\n\n按填写说明的“讲清设定”一节写。不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n"
            )));
        }
    }
    out
}

/// The 修正 notes for the parts this build owns that are still unwritten (`待写`) at close: each goes back to
/// the conversation that should have written it, with the plan's title, content and source. Before this an
/// unwritten part had no way back after its fill: rotunno2026industrial/4|a part O (line `off`) stayed 待写
/// through the close round, the model reached `reviewed` with `todo: 1`, and model-finish refused it. A part
/// whose only 待写 lines are its **直觉** goes back through [`intuition_entries`]; a taken part belongs to its
/// home model, and an existing part the plan keeps is not this build's.
fn unwritten_entries(plan_parts: &[Value], ids: &Value, st: &Value) -> Vec<(String, String)> {
    let bodies: BTreeMap<String, String> = list(&st["parts"]).into_iter().map(|p| (s(&p["address"]), s(&p["body"]))).collect();
    let mut out = Vec::new();
    for part in plan_parts {
        let id = s(&part["id"]);
        if id.is_empty() || truthy(&part["take"]) || (truthy(&part["existing"]) && !truthy(&part["refill"])) {
            continue;
        }
        let address = s(&ids[&id]);
        let Some(body) = bodies.get(&address) else { continue };
        if !TODO_LINE.is_match(&INTUITION_TODO.replace_all(body, "")) {
            continue;
        }
        let sources: Vec<String> = pipe(&part["src"]).into_iter().map(s).filter(|x| !x.is_empty()).collect();
        let kind = if derives(part) { "这是一张推导分卡：按填写说明的推导格式写出思路、起点、步骤、结果和解读，" } else { "" };
        out.push((address.clone(), format!(
            "## 修正：[[{address}]]\n\n构建检查（未写）：这张分卡还是「待写」，模型缺了它就不完整。{kind}按计划写出它，读原文后再写：\n\n- 分面：{}\n- 标题：{}\n- 内容：{}\n- 来源：{}\n\n照填写说明写全这张卡（设定、假设、定义卡连同 **直觉** 一节），保留它已有的链接。不要改别的卡，不要移动卡片。写完照常运行 CHECK。\n",
            s(&part["facet"]),
            s(&part["title"]),
            s(&part["spec"]),
            if sources.is_empty() { "见计划".to_string() } else { sources.join("、") }
        )));
    }
    out
}

/// The addresses of a planned part and of the pieces `split` cut it into (`D11`, `D11~2`, `D11~3`, and a piece
/// split again, `D11~2~2`), in id order; empty for an id this model does not map (a taken `K/3|a#X`). A
/// planned relation to a split part is authored by a Link to any of its pieces: the last one holds the result.
pub(crate) fn split_pieces(ids: &Value, id: &str) -> Vec<String> {
    let prefix = format!("{id}~");
    let Some(map) = ids.as_object() else { return Vec::new() };
    let mut keys: Vec<&String> = map.keys().filter(|k| *k == id || k.starts_with(&prefix)).collect();
    keys.sort();
    keys.into_iter().map(|k| s(&map[k])).filter(|a| !a.is_empty() && !a.contains('#')).collect()
}

/// A take target that is a whole model: a Model Card with no facet (a model's head, never one of its parts).
fn whole_model_take(card: &Value) -> bool {
    truthy(card) && ps::eq(&s(&card["type"]), "model") && !truthy(&card["facet"])
}

/// The pieces of a planned reference: an own id reads this model's map, `<model>#<id>` reads that model's map in
/// the compiler state (`models`); empty when neither maps it (a reference to an earlier batch keeps its one address).
pub(crate) fn reference_pieces(own: &Value, models: &Value, reference: &str) -> Vec<String> {
    match reference.split_once('#') {
        Some((other, part)) => split_pieces(&models[other]["ids"], part),
        None => split_pieces(own, reference),
    }
}

/// The text of one 结构 line: the plan's use or title with each semicolon written as a comma. The compiler
/// writes these lines itself, so a `；` the architect put into a part's use would be an R3 fault in a done Model
/// Card that the bounded correction may not reopen (grossman2002integration trial 10: `8|a`'s 共用 line).
fn structure_text(text: &str) -> String {
    text.replace('；', "，").replace(';', ",")
}

fn marker_entries(st: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cards: Vec<(String, String)> = vec![(s(&st["head"]["address"]), s(&st["head"]["body"]))];
    for p in list(&st["parts"]) {
        cards.push((s(&p["address"]), s(&p["body"])));
    }
    for (at, body) in cards {
        if at.is_empty() || crate::model::source_review::markers_ok(&body) {
            continue;
        }
        out.push((at.clone(), format!(
            "## 修正：[[{at}]]\n\n构建检查（补出标记）：这张卡有一个以「（补」开头的标记写错了。标记只能原样写成「{}」或「{}」，括号里不加别的字；要说明的话写在标记前面的句子里。只改标记，不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n",
            crate::model::source_review::MARKERS[0],
            crate::model::source_review::MARKERS[1]
        )));
    }
    out
}

/// The Model Card's `**引入**` section (#212, docs/model-shared-blocks-proposal.md D1): one line per taken
/// part, `(block, address, use)`; `整块` takes the Card with its block, `单卡` the Card alone. `None` when the
/// model takes nothing.
fn import_section(takes: &[(bool, String, String)]) -> Option<String> {
    // atkinson2015lectures (2026-11-01): a take that resolved to no address is its bare plan id (a model whose
    // apply failed has an empty part map); written as `[[TN]]` it made the archive refuse the whole batch's edit.
    let takes: Vec<&(bool, String, String)> = takes.iter().filter(|(_, address, _)| address.contains('/')).collect();
    if takes.is_empty() {
        return None;
    }
    let lines = takes
        .iter()
        .map(|(block, address, used)| {
            format!("- {} [[{address}]]：{}", if *block { "整块" } else { "单卡" }, structure_text(used))
        })
        .collect::<Vec<_>>();
    Some(format!("**引入**\n\n{}", lines.join("\n")))
}

/// A Model Card body whose `**引入**` section reads `wanted` (placed before `结构` when the body has none);
/// `None` when it already does.
fn imports_rebuilt(body: &str, wanted: &str) -> Option<String> {
    if text::get_section(body, "引入").as_deref() == Some(wanted) {
        return None;
    }
    if text::get_section(body, "引入").is_none()
        && let Some(at) = body.find("**结构**")
    {
        return Some(format!("{}{wanted}\n\n{}", &body[..at], &body[at..]));
    }
    Some(text::set_section(body, "引入", wanted))
}


/// The 修正 notes for the parts the source review records as `supplied` (a step the book does not
/// give) whose body carries neither established marker: `model-finish` refuses them (grossman2002integration
/// trial 7: 8|a part `D1`). `review` is the model's source-review artifact, `ids` the plan-id → address map.
fn supplied_entries(review: &Value, ids: &Value, st: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in list(&review["parts"]) {
        if !ps::eq(&s(&part["outcome"]), "supplied") {
            continue;
        }
        let at = s(&ids[s(&part["part"]).as_str()]);
        if at.is_empty() {
            continue;
        }
        let body = list(&st["parts"]).into_iter().find(|p| ps::eq(&s(&p["address"]), &at)).map(|p| s(&p["body"])).unwrap_or_default();
        if crate::model::source_review::supplied_marked(&body) {
            continue;
        }
        out.push((at.clone(), format!(
            "## 修正：[[{at}]]\n\n构建检查（补出标记）：来源复核把这张分卡记为书中没有、由本模型补出的步骤，但正文里没有补出标记。在补出的那一句后面加「{}」（书里没有写）或「{}」（书里略过了），标记原样写，括号里不加别的字。不要增删其余内容，不要移动卡片。改完照常运行 CHECK。\n",
            crate::model::source_review::MARKERS[0],
            crate::model::source_review::MARKERS[1]
        )));
    }
    out
}

/// One split or fix verdict, by model and plan id.
struct Action {
    model: String,
    id: String,
    verdict: String,
    parts: i64,
    cuts: Vec<Value>,
    reason: Value,
    r2_formal: bool,
}

/// Classify recorded formal rereview reasons for evaluation only.
fn r2_formal_defect(reason: &str) -> &'static str {
    let reason = reason.to_lowercase();
    let mentions = |phrases: &[&str]| phrases.iter().any(|phrase| reason.contains(phrase));
    if mentions(&["positivity", "strictly positive", "正性", "严格为正", "分母为正"]) {
        "missing_positivity"
    } else if mentions(&["circular", "循环"]) && mentions(&["iff", "if and only if", "当且仅当", "充要", "等价"]) {
        "circular_iff"
    } else if mentions(&["modal scope", "modal inference", "same decision maker", "模态", "同一决策者"]) {
        "modal_scope"
    } else if mentions(&["boundary", "边界", "端点"]) && mentions(&["regularity", "differentiab", "可微", "连续", "正则"]) {
        "boundary_regularity"
    } else if mentions(&["notation drift", "inconsistent notation", "记号不一致", "符号不一致", "记号漂移"]) {
        "notation_drift"
    } else {
        "other"
    }
}

pub fn cli(argv: &[String]) -> Result<i32> {
    Ok(cli_inner(argv, false, None, None)?.0)
}

/// Runs one `model` compiler step in-process with `silent_out = true`, an optional pre-opened `Zt`,
/// and an optional pre-validated `state.json` snapshot (eliminating TOCTOU state re-reads, H7/H-new).
pub(crate) fn run_silent_with_zt_and_state(
    argv: &[String],
    pre_zt: Option<Zt>,
    preloaded_state: Option<Value>,
) -> Result<(i32, Value)> {
    cli_inner(argv, true, pre_zt, preloaded_state)
}

fn cli_inner(
    argv: &[String],
    silent_out: bool,
    pre_zt: Option<Zt>,
    preloaded_state: Option<Value>,
) -> Result<(i32, Value)> {
    let a = Args::parse(
        argv,
        &[
            "Step",
            "Work",
            "Staging",
            "Models",
            "Plan",
            "Need",
            "Level",
            "MaxSentences",
            "MaxChars",
            "MaxSteps",
            "MaxExplainSentences",
            "MaxExplainChars",
            "MaxParts",
            "BriefDoc",
            "FillDoc",
            "ReviewDoc",
            "Job",
            "File",
            "BatchesFile",
            "RenewUnits",
        ],
        &["Changed", "Rebuild", "Report", "IndependentReview", "Batch", "StrictAudit"],
    )?;
    let step = a.choice("Step", &STEPS)?;
    if step == "validate" {
        validate_selector(&a.str("Plan"), &a.str("Job"))?;
    }
    if a.has("Models")
        && matches!(step.as_str(), "apply" | "defer" | "fill")
        && a.str("Models").split(',').all(|m| m.trim().is_empty())
    {
        bail!("-Step {step} requires a non-empty selection when -Models is supplied");
    }
    let has_batches = a.has("BatchesFile");
    if step == "validate" && a.has("Job") && has_batches {
        bail!("model -Step validate -Job requires -Work");
    }
    if has_batches && a.has("Work") {
        bail!("-Work and -BatchesFile are mutually exclusive");
    }
    let work = if has_batches {
        String::new()
    } else {
        if step == "fill" {
            bail!("model -Step fill requires -BatchesFile");
        }
        let w = a.required("Work")?;
        if w.is_empty() {
            bail!("Cannot bind argument to parameter 'Work' because it is an empty string.");
        }
        let wp = absolutize_work(&w);
        wp
    };
    let batches_file = a.str("BatchesFile");
    let renew_units = a.str("RenewUnits");
    let p = Params {
        step,
        work,
        staging: a.str("Staging"),
        models: a.str("Models"),
        plan: a.str("Plan"),
        need: a.str("Need"),
        changed: a.flag("Changed"),
        report: a.flag("Report"),
        independent_review: a.flag("IndependentReview"),
        strict_audit: a.flag("StrictAudit"),
        batch: a.flag("Batch"),
        rebuild: a.flag("Rebuild"),
        level: a.str("Level"),
        max_sentences: a.int_or("MaxSentences", 12)?,
        max_chars: a.int_or("MaxChars", 400)?,
        max_steps: a.int_or("MaxSteps", 6)?,
        max_explain_sentences: a.int_or("MaxExplainSentences", 16)?,
        max_explain_chars: a.int_or("MaxExplainChars", 600)?,
        max_parts: a.int_or("MaxParts", 0)?,
        job: a.str("Job"),
        file: a.str("File"),
    };
    let scripts = Scripts::find();
    let or = |given: String, name: &str| if given.is_empty() { scripts.file(name) } else { given };
    let docs = Docs {
        brief: or(a.str("BriefDoc"), "dsh-brief-instructions.zh.md"),
        fill: or(a.str("FillDoc"), "dsh-fill-instructions.zh.md"),
        review: or(a.str("ReviewDoc"), "dsh-review-instructions.zh.md"),
        explain: scripts.file("dsh-explain-instructions.zh.md"),
        brief_empirical: scripts.file("dsh-empirical-brief-instructions.zh.md"),
        review_empirical: scripts.file("dsh-empirical-review-instructions.zh.md"),
    };
    let explain_args = format!("-MaxExplainSentences {} -MaxExplainChars {}", p.max_explain_sentences, p.max_explain_chars);
    // Writers check their own new Cards, so a Derivation part must have its 思路 and 解读 (R15).
    let limits = format!(
        "--max-sentences {} --max-chars {} --max-steps {} --max-explain-sentences {} --max-explain-chars {} --require-explain",
        p.max_sentences, p.max_chars, p.max_steps, p.max_explain_sentences, p.max_explain_chars
    );
    // R328 (§15.2): the steps that allocate a model job or write Model Cards into the book's
    // Literature tree stop before their first file or Card when that tree is locked by the owner.
    // `close` and `report` write Model Cards (`refresh_shared`, `complete_structures`), so they
    // preflight too whenever `-Staging` names a book.
    if has_batches {
        let code = run_batches(p, &docs, &explain_args, &limits, &scripts.helper, &batches_file, &renew_units)?;
        return Ok((code, json!({})));
    }
    let zt = if p.step == "validate" {
        pre_zt
    } else if matches!(
        p.step.as_str(),
        "brief" | "apply" | "derive" | "review" | "split" | "close" | "report" | "resume" | "explain" | "explain-apply"
    ) {
        let key = (!p.staging.trim().is_empty()).then(|| staging_citation_key(&p.staging)).transpose()?;
        let mut client = match pre_zt {
            Some(client) => client,
            None => crate::zt::start()?,
        };
        if let Some(key) = key
            && let Some(refusal) = crate::lockcheck::preflight_strict(&mut client, "model", &p.step, &key)?
        {
            return Ok((crate::lockcheck::stop("model", &refusal)?, refusal));
        }
        Some(client)
    } else {
        None
    };
    let mut c = new_compiler_with_state(p, docs, explain_args, limits, scripts.helper, zt, silent_out, preloaded_state)?;
    let code = c.run_step()?;
    Ok((code, c.last_out.unwrap_or_else(|| json!({}))))
}

fn validate_selector(plan: &str, job: &str) -> Result<()> {
    if plan.trim().is_empty() == job.trim().is_empty() {
        bail!("model -Step validate requires exactly one of -Plan or -Job");
    }
    Ok(())
}

fn new_compiler(
    p: Params,
    docs: Docs,
    explain_args: String,
    limits: String,
    helper: String,
    zt: Option<Zt>,
    silent_out: bool,
) -> Result<Compiler> {
    new_compiler_with_state(p, docs, explain_args, limits, helper, zt, silent_out, None)
}

#[allow(clippy::too_many_arguments)]
fn new_compiler_with_state(
    p: Params,
    docs: Docs,
    explain_args: String,
    limits: String,
    helper: String,
    zt: Option<Zt>,
    silent_out: bool,
    preloaded_state: Option<Value>,
) -> Result<Compiler> {
    std::fs::create_dir_all(&p.work)?;
    let state_file = ps::join(&p.work, "state.json");
    let state = match preloaded_state {
        Some(st) => st,
        None if ps::exists(&state_file) => util::read_json(&state_file)?,
        None => json!({ "order": [], "models": {}, "jobs": {}, "rereview": [], "reviews": [], "seq": 0 }),
    };
    let preexisting_ops = state["models"].as_object().into_iter().flatten().flat_map(|(model, state)| {
        state["ops"].as_object().into_iter().flatten().map(move |(key, _)| (model.to_lowercase(), key.clone()))
    }).collect();
    Ok(Compiler {
        helper,
        check: "zt-check".into(),
        p,
        zt,
        state,
        state_file,
        docs,
        explain_args,
        limits,
        unit_cache: HashMap::new(),
        figures: None,
        source_report: None,
        plans: HashMap::new(),
        silent_out,
        last_out: None,
        brief_cache: None,
        model_cache: CiMap::new(),
        card_cache: CiMap::new(),
        preexisting_ops,
        receipt_addresses: CiMap::new(),
        #[cfg(test)]
        archive_call: None,
    })
}

fn absolutize_work(raw: &str) -> String {
    let wp = std::path::Path::new(raw);
    if wp.is_absolute() {
        raw.to_string()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(wp).to_string_lossy().into_owned())
            .unwrap_or_else(|_| raw.to_string())
    }
}

fn norm_fs_key(path: &str) -> String {
    let resolved = std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| std::path::PathBuf::from(path));
    resolved
        .to_string_lossy()
        .replace('/', "\\")
        .trim_start_matches("\\\\?\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn norm_work_key(path: &str) -> String {
    norm_fs_key(path)
}

fn staging_citation_key(staging: &str) -> Result<String> {
    let manifest = crate::organize::common::manifest(staging)?;
    let key = manifest["citation_key"].as_str()
        .filter(|key| CITATION_KEY.is_match(key) && !RESERVED_CITATION_KEY.is_match(key))
        .with_context(|| format!("manifest.json in {staging} requires a valid citation_key"))?;
    Ok(key.to_string())
}

fn validate_batches_manifest(
    step: &str,
    staging: &str,
    batches_file: &str,
) -> Result<(String, Vec<BatchSpec>)> {
    if !matches!(
        step,
        "brief" | "fill" | "derive" | "review" | "review-audit" | "split" | "close" | "report" | "explain" | "explain-apply"
    ) {
        bail!("-BatchesFile supports brief, fill, derive, review, review-audit, split, close, report, explain, explain-apply (not {step})");
    }
    if staging.trim().is_empty() {
        bail!("-BatchesFile requires an explicit -Staging folder");
    }
    let key = staging_citation_key(staging)?;
    let raw = util::read_json(batches_file).with_context(|| format!("invalid -BatchesFile {batches_file}"))?;
    let items = raw.as_array().context("-BatchesFile must be a JSON array")?;
    let mut specs = Vec::with_capacity(items.len());
    let mut seen_works: HashSet<String> = HashSet::new();
    let mut seen_jobs_files: HashSet<String> = HashSet::new();
    let mut seen_models: HashSet<String> = HashSet::new();
    let key_prefix = format!("{}/", key.to_ascii_lowercase());
    let requires_existing_state = matches!(
        step,
        "fill" | "derive" | "review" | "review-audit" | "split" | "close" | "report" | "explain" | "explain-apply"
    );
    for (idx, item) in items.iter().enumerate() {
        let obj = item.as_object().with_context(|| format!("-BatchesFile entry {idx} must be an object"))?;
        let raw_work = obj.get("work").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if raw_work.is_empty() {
            bail!("-BatchesFile entry {idx} is missing a non-empty `work` path");
        }
        let work = absolutize_work(raw_work);
        let wkey = norm_work_key(&work);
        if !seen_works.insert(wkey.clone()) {
            bail!("-BatchesFile lists duplicate `work` folder `{work}`");
        }
        let jobs_file = obj.get("jobs_file").and_then(Value::as_str).map(str::trim).unwrap_or("").to_string();
        if !jobs_file.is_empty() {
            let jkey = norm_fs_key(&jobs_file);
            if !seen_jobs_files.insert(jkey.clone()) {
                bail!("-BatchesFile lists colliding `jobs_file` `{jobs_file}`");
            }
            if jkey == norm_fs_key(&ps::join(&work, "state.json"))
                || std::path::Path::new(&jobs_file).file_name().is_some_and(|n| n.eq_ignore_ascii_case("plan.json") || n.eq_ignore_ascii_case("state.json"))
            {
                bail!("-BatchesFile `jobs_file` `{jobs_file}` cannot target state.json or plan.json");
            }
        }
        let mut model_vec: Vec<String> = Vec::new();
        if let Some(mv) = obj.get("models") {
            if let Some(arr) = mv.as_array() {
                for m in arr {
                    let s_m = m.as_str().map(str::trim).unwrap_or("");
                    if !s_m.is_empty() {
                        model_vec.push(s_m.to_string());
                    }
                }
            } else if let Some(csv) = mv.as_str() {
                for s_m in csv.split(',').map(str::trim).filter(|x| !x.is_empty()) {
                    model_vec.push(s_m.to_string());
                }
            } else if !mv.is_null() {
                bail!("-BatchesFile entry {idx} `models` must be an array or comma-separated string");
            }
        }
        if (matches!(step, "brief" | "fill" | "explain") || obj.contains_key("models")) && model_vec.is_empty() {
            bail!("-BatchesFile entry {idx} ({work}) requires a non-empty `models` list for -Step {step}");
        }
        let state_path = ps::join(&work, "state.json");
        let state_order: Vec<String> = if ps::exists(&state_path) {
            let st = util::read_json(&state_path)
                .with_context(|| format!("-BatchesFile entry {idx}: invalid state.json in {work}"))?;
            if !st.is_object() {
                bail!("-BatchesFile entry {idx}: state.json in {work} must be an object");
            }
            list(&st["order"]).into_iter().map(s).filter(|m| !m.is_empty()).collect()
        } else {
            if requires_existing_state {
                bail!("-BatchesFile entry {idx}: `-Step {step}` requires existing `{state_path}`");
            }
            Vec::new()
        };
        let mut check_models: Vec<String> = Vec::new();
        for m in model_vec.iter().chain(state_order.iter()) {
            if !check_models.iter().any(|x| ps::eq(x, m)) {
                check_models.push(m.clone());
            }
        }
        for m in &check_models {
            let low = m.to_ascii_lowercase();
            if !low.starts_with(&key_prefix) {
                bail!("-BatchesFile entry {idx} model `{m}` (or state order) does not belong to `{key}`");
            }
            if !seen_models.insert(low) {
                bail!("-BatchesFile assigns model `{m}` to more than one batch");
            }
        }
        let need = obj.get("need").and_then(Value::as_str).unwrap_or("").to_string();
        specs.push(BatchSpec {
            work,
            models: model_vec.join(","),
            need,
            jobs_file,
        });
    }
    Ok((key, specs))
}

fn load_renew_units_map(path: &str) -> Result<(Vec<(String, i64)>, HashMap<String, String>)> {
    let raw = util::read_json(path).with_context(|| format!("invalid -RenewUnits {path}"))?;
    let items = if let Some(arr) = raw.as_array() {
        arr
    } else if let Some(arr) = raw.get("units").and_then(Value::as_array) {
        arr
    } else {
        bail!("-RenewUnits must contain a JSON array of units");
    };
    let mut pairs = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut unit_to_model = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        let obj = item.as_object().with_context(|| format!("-RenewUnits entry {idx} must be an object"))?;
        let id = obj.get("id").or_else(|| obj.get("unit")).and_then(Value::as_str).map(str::trim).unwrap_or("").to_string();
        if id.is_empty() {
            bail!("-RenewUnits entry {idx} has an empty unit id");
        }
        if !seen_ids.insert(id.clone()) {
            bail!("-RenewUnits entry {idx} duplicates unit id `{id}`");
        }
        let token = obj
            .get("token")
            .and_then(Value::as_i64)
            .filter(|t| *t > 0)
            .with_context(|| format!("-RenewUnits entry {idx} (`{id}`) must carry positive integer `token`"))?;
        let model = obj
            .get("inputs")
            .and_then(|inp| inp.get("header").or_else(|| inp.get("model")))
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if !model.is_empty() {
            unit_to_model.insert(id.clone(), model);
        }
        pairs.push((id, token));
    }
    Ok((pairs, unit_to_model))
}

fn run_batches(
    base_p: Params,
    docs: &Docs,
    explain_args: &str,
    limits: &str,
    helper: &str,
    batches_file: &str,
    renew_units: &str,
) -> Result<i32> {
    let (key, specs) = validate_batches_manifest(&base_p.step, &base_p.staging, batches_file)?;
    if specs.is_empty() {
        if base_p.step == "fill" {
            bail!("fill requires at least one batch in -BatchesFile");
        }
        util::print_line(&ps::json_compact(&json!({
            "ok": true,
            "step": base_p.step,
            "batches": [],
            "jobs": [],
        })))?;
        return Ok(0);
    }

    let is_fill = base_p.step == "fill";
    if is_fill && renew_units.trim().is_empty() {
        anyhow::bail!("model -Step fill -BatchesFile requires -RenewUnits");
    }
    let mut zt = crate::zt::start()?;
    let mut has_renew = false;
    let mut renewed_models: HashSet<String> = HashSet::new();
    let mut released_models: HashSet<String> = HashSet::new();
    let mut model_claims: HashMap<String, (String, i64)> = HashMap::new();
    let mut cached_prepared: Option<crate::ledger::Prepared> = None;
    let mut renew_summary = Value::Null;
    if !renew_units.trim().is_empty() {
        has_renew = true;
        let (pairs, mut unit_to_model) = load_renew_units_map(renew_units)?;
        if !pairs.is_empty() {
            let token_by_unit: HashMap<&str, i64> = pairs.iter().map(|(u, t)| (u.as_str(), *t)).collect();
            let p = crate::ledger::Prepared::read(&base_p.staging, &mut zt)?;
            // Bind every unit in -RenewUnits against the ledger's frozen `inputs_json` (refuse mismatches).
            let conn = crate::ledger::connect(&p.out.join("ledger.sqlite3"), false)?;
            for (uid, _) in &pairs {
                let row = conn.query_row(
                    "SELECT layer, inputs_json FROM units WHERE id=?1",
                    [uid],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                );
                let (layer, raw_inp) = match row {
                    Ok(row) => row,
                    Err(rusqlite::Error::QueryReturnedNoRows) => continue,
                    Err(error) => return Err(error.into()),
                };
                if is_fill && layer != "models" {
                    bail!("-RenewUnits entry `{uid}` belongs to ledger layer `{layer}`, not `models`");
                }
                let inputs: Value = serde_json::from_str(&raw_inp)?;
                let db_model = inputs.get("header").or_else(|| inputs.get("model"))
                    .and_then(Value::as_str).map(str::trim).filter(|m| !m.is_empty());
                if let Some(db_model) = db_model {
                    if let Some(json_model) = unit_to_model.get(uid)
                        && !ps::eq(json_model, db_model)
                    {
                        bail!("-RenewUnits entry `{uid}` claims model `{json_model}` but ledger records `{db_model}`");
                    }
                    unit_to_model.insert(uid.clone(), db_model.to_string());
                } else if is_fill {
                    bail!("-RenewUnits entry `{uid}` has no frozen model address");
                }
            }
            let res = if is_fill {
                crate::ledger::renew_batch_with_lease(&p, &pairs, 7200)?
            } else {
                crate::ledger::renew_batch(&p, &pairs)?
            };
            for ren in list(&res["renewed"]) {
                let uid = s(&ren["unit"]);
                if let Some(m) = unit_to_model.get(&uid) {
                    let low = m.to_ascii_lowercase();
                    renewed_models.insert(low.clone());
                    if let Some(&tok) = token_by_unit.get(uid.as_str())
                        && model_claims.insert(low, (uid.clone(), tok)).is_some()
                        && is_fill
                    {
                        bail!("more than one renewed unit claims model `{m}`");
                    }
                }
            }
            for rel in list(&res["released"]) {
                let uid = s(&rel["unit"]);
                if let Some(m) = unit_to_model.get(&uid) {
                    released_models.insert(m.to_ascii_lowercase());
                }
            }
            cached_prepared = Some(p);
            renew_summary = res;
        }
    }

    if is_fill && cached_prepared.is_none() {
        cached_prepared = Some(crate::ledger::Prepared::read(&base_p.staging, &mut zt)?);
    }

    let needs_lock_preflight = matches!(
        base_p.step.as_str(),
        "brief" | "fill" | "derive" | "review" | "split" | "close" | "report" | "explain" | "explain-apply"
    );
    let mut batch_results: Vec<Value> = Vec::with_capacity(specs.len());
    let mut all_jobs: Vec<Value> = Vec::new();
    let mut all_ok = true;
    let is_brief = base_p.step == "brief";
    let mut brief_cache = is_brief.then(context::BriefBatchCache::default);
    let mut unlocked_view: Option<(Value, u64)> = None;

    for (idx, spec) in specs.iter().enumerate() {
        let p = Params {
            work: spec.work.clone(),
            models: if !spec.models.is_empty() { spec.models.clone() } else { base_p.models.clone() },
            need: if !spec.need.is_empty() { spec.need.clone() } else { base_p.need.clone() },
            ..base_p.clone()
        };
        // Compute effective models of this batch (`spec.models` / `base_p.models` / `state.order`) before execution.
        let mut batch_models: Vec<String> = p
            .models
            .split(',')
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_string)
            .collect();
        let st_path = ps::join(&spec.work, "state.json");
        if !is_fill && ps::exists(&st_path)
            && let Ok(st) = util::read_json(&st_path)
        {
            for m in list(&st["order"]).into_iter().map(s).filter(|m| !m.is_empty()) {
                if !batch_models.iter().any(|x| ps::eq(x, &m)) {
                    batch_models.push(m);
                }
            }
        }

        if has_renew {
            let stale = batch_models.iter().any(|m| {
                let low = m.to_ascii_lowercase();
                released_models.contains(&low)
                    || (needs_lock_preflight && !renewed_models.contains(&low))
            });
            if stale {
                all_ok = false;
                batch_results.push(json!({
                    "work": spec.work,
                    "status": "stale_claim",
                    "error": "claimed model unit was released, expired, or missing from renewed claims before batch step",
                }));
                continue;
            }
        }

        let mut brief_backups: Vec<(String, Option<String>)> = Vec::new();
        if is_brief {
            brief_backups.push((
                st_path.clone(),
                if ps::exists(&st_path) { Some(std::fs::read_to_string(&st_path)?) } else { None },
            ));
            for m in &batch_models {
                let m_dir = ps::join(&spec.work, &slug_of(m));
                for fname in ["context.md", "brief-job.md", "tables.json", "inventory.json", "read-only.allow.txt"] {
                    let fpath = ps::join(&m_dir, fname);
                    brief_backups.push((
                        fpath.clone(),
                        if ps::exists(&fpath) { Some(std::fs::read_to_string(&fpath)?) } else { None },
                    ));
                }
            }
        }
        let restore_brief_backups = |backups: &[(String, Option<String>)]| -> Result<()> {
            for (path, prev) in backups {
                match prev {
                    Some(text) => util::write_atomic(path, text)?,
                    None => {
                        if ps::exists(path) {
                            let _ = std::fs::remove_file(path);
                        }
                    }
                }
            }
            Ok(())
        };
        let max_attempts = if is_brief { 2 } else { 1 };
        let mut attempt = 0;
        let mut finished_batch: Option<Result<(i32, Value)>> = None;
        let mut early_return: Option<i32> = None;

        while attempt < max_attempts {
            attempt += 1;
            let mut view_before: Option<(Value, u64)> = None;
            if is_brief {
                match zt.archive_view() {
                    Ok(view) => {
                        if let Some(rev) = view["archive_revision"].as_u64() {
                            let id = view["archive_identity"].clone();
                            if let Some(cache) = brief_cache.as_mut() {
                                cache.sync_archive_view(rev, &id);
                            }
                            view_before = Some((id, rev));
                        }
                    }
                    Err(err) => {
                        if is_transport_fault(&err) {
                            batch_results.push(json!({
                                "work": spec.work,
                                "status": "transport_fault",
                                "error": format!("{err:#}"),
                            }));
                            for rem in &specs[idx + 1..] {
                                batch_results.push(json!({ "work": rem.work, "status": "not_run" }));
                            }
                            let out = json!({
                                "ok": false,
                                "step": base_p.step,
                                "stop_reason": "transport",
                                "error": format!("{err:#}"),
                                "renew": renew_summary,
                                "batches": batch_results,
                                "jobs": all_jobs,
                            });
                            util::print_line(&ps::json_compact(&out))?;
                            return Ok(1);
                        }
                        finished_batch = Some(Err(err));
                        break;
                    }
                }
            }

            let skip_preflight = is_brief
                && view_before.is_some()
                && unlocked_view.as_ref() == view_before.as_ref();
            if needs_lock_preflight && !skip_preflight {
                let pf_res = crate::lockcheck::preflight_strict(&mut zt, "model", &base_p.step, &key);
                match pf_res {
                    Ok(Some(refusal)) => {
                        batch_results.push(json!({ "work": spec.work, "status": "locked", "refusal": refusal }));
                        for rem in &specs[idx + 1..] {
                            batch_results.push(json!({ "work": rem.work, "status": "not_run" }));
                        }
                        let code = crate::lockcheck::refusal_code(&refusal);
                        let out = json!({
                            "ok": false,
                            "step": base_p.step,
                            "code": code,
                            "refusal": refusal,
                            "renew": renew_summary,
                            "batches": batch_results,
                            "jobs": all_jobs,
                        });
                        util::print_line(&ps::json_compact(&out))?;
                        early_return = Some(crate::lockcheck::LOCKED_EXIT);
                        break;
                    }
                    Ok(None) => {
                        if is_brief {
                            unlocked_view = view_before.clone();
                        }
                    }
                    Err(err) => {
                        if is_transport_fault(&err) {
                            batch_results.push(json!({
                                "work": spec.work,
                                "status": "transport_fault",
                                "error": format!("{err:#}"),
                            }));
                            for rem in &specs[idx + 1..] {
                                batch_results.push(json!({ "work": rem.work, "status": "not_run" }));
                            }
                            let out = json!({
                                "ok": false,
                                "step": base_p.step,
                                "stop_reason": "transport",
                                "error": format!("{err:#}"),
                                "renew": renew_summary,
                                "batches": batch_results,
                                "jobs": all_jobs,
                            });
                            util::print_line(&ps::json_compact(&out))?;
                            return Ok(1);
                        }
                        finished_batch = Some(Err(err));
                        break;
                    }
                }
            }

            let mut taken_zt = Some(zt);
            let mut taken_cache = brief_cache.take();
            let step_res: Result<(i32, Value)> = if is_fill {
                run_fill_batch(
                    &p,
                    spec,
                    docs,
                    explain_args,
                    limits,
                    helper,
                    &mut taken_zt,
                    cached_prepared.as_ref().expect("fill batch Prepared"),
                    &model_claims,
                )
            } else {
                (|| {
                    let mut c = new_compiler(
                        p.clone(),
                        docs.clone(),
                        explain_args.to_string(),
                        limits.to_string(),
                        helper.to_string(),
                        taken_zt.take(),
                        true,
                    )?;
                    c.brief_cache = taken_cache.take();
                    let rc_res = c.run_step();
                    taken_zt = c.zt.take();
                    taken_cache = c.brief_cache.take();
                    let rc = rc_res?;
                    let last = c.last_out.unwrap_or_else(|| json!({}));
                    Ok((rc, last))
                })()
            };
            zt = match taken_zt {
                Some(client) => client,
                None => crate::zt::start()?,
            };
            brief_cache = taken_cache;

            if is_brief {
                let view_changed = match (&step_res, &view_before) {
                    (Err(err), _) if format!("{err:#}").contains("read_view_changed") => true,
                    (Ok(_), Some((id_b, rev_b))) => match zt.archive_view() {
                        Ok(view_after) => {
                            view_after["archive_revision"].as_u64() != Some(*rev_b)
                                || view_after["archive_identity"] != *id_b
                        }
                        Err(err) if is_transport_fault(&err) => {
                            restore_brief_backups(&brief_backups)?;
                            finished_batch = Some(Err(err));
                            break;
                        }
                        Err(_) => true,
                    },
                    _ => false,
                };
                if view_changed {
                    restore_brief_backups(&brief_backups)?;
                    if let Some(cache) = brief_cache.as_mut() {
                        cache.invalidate_archive();
                    }
                    unlocked_view = None;
                    if attempt < max_attempts {
                        continue;
                    }
                    if step_res.is_ok() {
                        finished_batch = Some(Err(anyhow::anyhow!(
                            "read_view_changed: archive view changed during brief batch `{}`",
                            spec.work
                        )));
                        break;
                    }
                }
            }

            if let Ok((_, last)) = &step_res
                && !spec.jobs_file.is_empty()
            {
                let jobs = last.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default();
                if let Some(parent) = std::path::Path::new(&spec.jobs_file).parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent)?;
                }
                util::write_atomic(&spec.jobs_file, &serde_json::to_string_pretty(&jobs)?)?;
            }
            finished_batch = Some(step_res);
            break;
        }

        if let Some(code) = early_return {
            return Ok(code);
        }
        let step_res = finished_batch.expect("batch executed");
        match step_res {
            Ok((rc, last)) => {
                let jobs = last.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default();
                all_jobs.extend(jobs);
                let ok_batch = rc == 0 && last.get("ok") != Some(&json!(false));
                if !ok_batch {
                    all_ok = false;
                }
                batch_results.push(json!({
                    "work": spec.work,
                    "status": if ok_batch { "ok" } else { "failed" },
                    "rc": rc,
                    "jobs_file": if spec.jobs_file.is_empty() { Value::Null } else { json!(spec.jobs_file) },
                    "result": last,
                }));
            }
            Err(err) => {
                if let Some(refusal) = crate::lockcheck::stopped_refusal(&err) {
                    batch_results.push(json!({ "work": spec.work, "status": "locked", "refusal": refusal }));
                    for rem in &specs[idx + 1..] {
                        batch_results.push(json!({ "work": rem.work, "status": "not_run" }));
                    }
                    let code = crate::lockcheck::refusal_code(&refusal);
                    let out = json!({
                        "ok": false,
                        "step": base_p.step,
                        "code": code,
                        "refusal": refusal,
                        "renew": renew_summary,
                        "batches": batch_results,
                        "jobs": all_jobs,
                    });
                    util::print_line(&ps::json_compact(&out))?;
                    return Ok(crate::lockcheck::LOCKED_EXIT);
                }
                if is_transport_fault(&err) || err.is::<MergeLedgerFailure>() {
                    let (status, reason) = if err.is::<MergeLedgerFailure>() {
                        ("merge_ledger_failed", "merge_ledger")
                    } else {
                        ("transport_fault", "transport")
                    };
                    batch_results.push(json!({
                        "work": spec.work,
                        "status": status,
                        "error": format!("{err:#}"),
                    }));
                    for rem in &specs[idx + 1..] {
                        batch_results.push(json!({ "work": rem.work, "status": "not_run" }));
                    }
                    let out = json!({
                        "ok": false,
                        "step": base_p.step,
                        "stop_reason": reason,
                        "error": format!("{err:#}"),
                        "renew": renew_summary,
                        "batches": batch_results,
                        "jobs": all_jobs,
                    });
                    util::print_line(&ps::json_compact(&out))?;
                    return Ok(1);
                }
                all_ok = false;
                batch_results.push(json!({
                    "work": spec.work,
                    "status": "failed",
                    "error": format!("{err:#}"),
                }));
            }
        }
    }

    let out = json!({
        "ok": all_ok,
        "step": base_p.step,
        "renew": renew_summary,
        "batches": batch_results,
        "jobs": all_jobs,
    });
    util::print_line(&ps::json_compact(&out))?;
    Ok(if all_ok { 0 } else { 1 })
}

#[allow(clippy::too_many_arguments)]
fn run_fill_batch(
    p: &Params,
    spec: &BatchSpec,
    docs: &Docs,
    explain_args: &str,
    limits: &str,
    helper: &str,
    taken_zt: &mut Option<crate::zt::Zt>,
    prep: &crate::ledger::Prepared,
    model_claims: &HashMap<String, (String, i64)>,
) -> Result<(i32, Value)> {
    let run_fresh = |step_p: Params,
                     zt_slot: &mut Option<crate::zt::Zt>,
                     f: &dyn Fn(&mut Compiler) -> Result<Value>|
     -> Result<Value> {
        let mut c = new_compiler(
            step_p,
            docs.clone(),
            explain_args.to_string(),
            limits.to_string(),
            helper.to_string(),
            zt_slot.take(),
            true,
        )?;
        let res = f(&mut c);
        *zt_slot = c.zt.take();
        res
    };

    // Stage 1: read-only plan-status (includes BOM, formal plan_faults, cross_plan_ownership_faults).
    let status_out = run_fresh(
        Params { step: "plan-status".to_string(), ..p.clone() },
        taken_zt,
        &|c| {
            c.step_plan_status()?;
            Ok(c.last_out.take().unwrap_or_else(|| json!({})))
        },
    )?;
    let plans: Vec<Value> = list(&status_out["plans"]).into_iter().cloned().collect();
    let leaf = ps::leaf(&spec.work);
    let drive_dir = if !spec.jobs_file.is_empty() && !ps::parent(&spec.jobs_file).is_empty() {
        ps::parent(&spec.jobs_file)
    } else {
        ps::join(&ps::join(&p.staging, "models"), "drive")
    };
    if !drive_dir.is_empty() && !leaf.is_empty() {
        std::fs::create_dir_all(&drive_dir)?;
        util::write_atomic(
            ps::join(&drive_dir, &format!("plan-status.{leaf}.json")),
            &serde_json::to_string_pretty(&plans)?,
        )?;
    }


    let wanted = p.models.split(',').map(str::trim).filter(|m| !m.is_empty()).collect::<Vec<_>>();
    let permits = fill_permits(&wanted, &status_out, &p.work, model_claims)?;
    let plan_failed: Vec<String> = plans.iter()
        .filter(|row| row["status"] == "failed")
        .map(|row| s(&row["model"]))
        .collect();
    let mut blocked: HashSet<String> = plans.iter()
        .filter(|row| row["status"] != "planned")
        .map(|row| s(&row["model"]).to_ascii_lowercase())
        .collect();
    let mut producers = HashMap::new();
    for permit in &permits {
        let path = ps::join(&permit.work_dir, "plan.json");
        let bytes = std::fs::read(&path)?;
        if crate::canon::sha256_hex(&bytes) != permit.plan_sha256 {
            bail!("{}: plan changed after plan-status", permit.model);
        }
        let plan: Value = serde_json::from_slice(&bytes)?;
        let model = permit.model.to_ascii_lowercase();
        if plan["status"] == "skip" {
            blocked.insert(model.clone());
        }
        let refs = crate::ledger::plan_cross_refs(&plan)?;
        let edges = refs.iter().map(String::as_str).chain(list(&plan["imports"]).into_iter().filter_map(Value::as_str))
            .map(|r| r.split('#').next().unwrap_or("").trim().to_ascii_lowercase())
            .filter(|r| !r.is_empty() && r != &model)
            .collect();
        producers.insert(model, edges);
    }
    propagate_fill_blocks(&producers, &mut blocked);

    // The explicit ledger API reads state beside each plan. Give it the eligible producers;
    // the authoritative compiler state stays in the batch folder and receives only checked refs.
    let staging = std::fs::canonicalize(&p.staging)?;
    let batch_state = util::read_json(&ps::join(&p.work, "state.json"))?;
    let mut order = permits.iter().map(|permit| permit.model.clone()).collect::<Vec<_>>();
    for model in list(&batch_state["order"]).into_iter().map(s) {
        let entry = &batch_state["models"][&model];
        if !wanted.iter().any(|w| ps::eq(w, &model))
            && entry["resumed"] == true
            && ps::is_in(&s(&entry["status"]), &["built", "derived", "reviewed"])
            && entry["ids"].as_object().is_some_and(|ids| !ids.is_empty())
        {
            let plan = ps::join(&ps::join(&p.work, &slug_of(&model)), "plan.json");
            if Compiler::file_hash(&plan).ok().is_some_and(|hash| entry["plan_hash"].as_str() == Some(hash.as_str())) {
                order.push(model);
            }
        }
    }
    let ledger_state = ps::json_pretty(&json!({"order": order, "models": {}}));
    for permit in &permits {
        let dir = std::fs::canonicalize(&permit.work_dir)?;
        if !dir.starts_with(&staging) || dir.file_name().and_then(|n| n.to_str()) != Some(slug_of(&permit.model).as_str()) {
            bail!("model work directory is outside its staging scope: {}", permit.work_dir);
        }
        util::write_atomic(ps::join(&permit.work_dir, "state.json"), &ledger_state)?;
    }

    let mut deferred = BTreeMap::new();
    let mut pending: Vec<&FillPermit> = permits.iter().collect();
    while !pending.is_empty() {
        let targets = pending.iter().map(|permit| {
            (permit.unit.clone(), permit.token, Some(permit.work_dir.as_str()))
        }).collect::<Vec<_>>();
        let deps = crate::ledger::finish_batch::model_deps_batch_with_work(
            prep, taken_zt.as_mut().context("fill batch has no ZT client")?, &targets, &blocked,
        )?;
        let results = deps["results"].as_array().context("model-deps reply has no results array")?;
        let expected_units: HashSet<&str> = targets.iter().map(|(unit, _, _)| unit.as_str()).collect();
        let mut by_unit = HashMap::new();
        for row in results {
            let unit = row["unit"].as_str().context("model-deps row has no unit")?;
            if !expected_units.contains(unit) || by_unit.insert(unit, row).is_some() {
                bail!("unexpected or repeated model-deps result for `{unit}`");
            }
        }
        for permit in pending {
            let row = by_unit.get(permit.unit.as_str()).copied().unwrap_or(&Value::Null);
            let model = permit.model.to_ascii_lowercase();
            let blocked_by_producer = producers[&model].iter().any(|other| blocked.contains(other));
            if !fill_admitted(permit, row) || blocked_by_producer {
                let waiting = row["ok"] == true && row["waiting"] == true
                    || blocked_by_producer && fill_admitted(permit, row);
                deferred.insert(permit.model.clone(), if waiting { "waiting" } else { "refused" });
            }
        }
        let checked_blocked = blocked.clone();
        blocked.extend(deferred.keys().map(|m| m.to_ascii_lowercase()));
        propagate_fill_blocks(&producers, &mut blocked);
        // A newly refused producer invalidates earlier admissions of its dependents.
        // Give the ledger the expanded exclusion set before setting those plans aside.
        pending = permits.iter().filter(|permit| {
            let model = permit.model.to_ascii_lowercase();
            blocked.contains(&model) && !checked_blocked.contains(&model)
                && !deferred.contains_key(&permit.model)
        }).collect();
    }
    if !deferred.is_empty() {
        let models = deferred.keys().cloned().collect::<Vec<_>>().join(",");
        run_fresh(
            Params { step: "defer".to_string(), models, ..p.clone() },
            taken_zt,
            &|c| {
                c.step_defer()?;
                Ok(c.last_out.take().unwrap_or(Value::Null))
            },
        )?;
    }

    let admitted: Vec<FillPermit> = permits.into_iter()
        .filter(|permit| !deferred.contains_key(&permit.model))
        .collect();
    let applied = if admitted.is_empty() {
        json!({"models": [], "jobs": []})
    } else {
        run_fresh(
            Params { step: "apply".to_string(), ..p.clone() },
            taken_zt,
            &|c| c.apply_fill(&admitted),
        )?
    };
    let built = |model: &Value| list(&applied["models"]).iter().any(|row| {
        row["model"] == *model && row["status"] == "built"
    });
    let derive = plans.iter().any(|p| built(&p["model"]) && p["derivations"].as_u64().unwrap_or(0) > 0);
    let review = plans.iter().any(|p| built(&p["model"]) && p["review"] == true);
    let mut failed = plan_failed;
    failed.extend(list(&applied["models"]).into_iter()
        .filter(|row| row["status"] == "failed").map(|row| s(&row["model"])));
    let statuses = plans.iter().map(|row| {
        let model = s(&row["model"]);
        let status = if built(&row["model"]) || deferred.contains_key(&model) {
            "planned"
        } else if failed.contains(&model) {
            "failed"
        } else {
            "skipped"
        };
        format!("{model}:{status}")
    }).collect::<Vec<_>>().join(";");
    let deferred = deferred.iter().map(|(m, why)| format!("{m}:{why}")).collect::<Vec<_>>().join(";");
    // A failed sibling remains visible in the status rows; successful builds still need writers.
    let ok = failed.is_empty();
    Ok((if ok { 0 } else { 1 }, json!({
        "ok": ok, "step": "fill", "plans": plans.len(), "derive": derive, "review": review,
        "deferred": deferred, "statuses": statuses, "failed": failed.join(","),
        "jobs": applied["jobs"], "models": applied["models"],
    })))
}

fn fill_permits(
    wanted: &[&str],
    status: &Value,
    work_dir: &str,
    claims: &HashMap<String, (String, i64)>,
) -> Result<Vec<FillPermit>> {
    if wanted.is_empty() || work_dir.trim().is_empty() || status["ok"] != true {
        bail!("fill requires an explicit model selection, work directory and a successful plan-status reply");
    }
    let plans = status["plans"].as_array().context("plan-status has no plans array")?;
    if plans.len() != wanted.len() {
        bail!("fill selection and plan-status disagree");
    }
    let mut seen = HashSet::new();
    let mut units = HashSet::new();
    let mut permits = Vec::new();
    let mut row_faults = 0u64;
    for row in plans {
        let model = row["model"].as_str().context("plan-status row has no model")?;
        let key = model.to_ascii_lowercase();
        if !wanted.iter().any(|w| ps::eq(w, model)) || !seen.insert(key.clone()) {
            bail!("invalid plan-status row for `{model}`");
        }
        let (unit, token) = claims.get(&key).filter(|(unit, token)| !unit.is_empty() && *token > 0)
            .with_context(|| format!("fill has no valid renewed claim for `{model}`"))?;
        if !units.insert(unit.as_str()) {
            bail!("fill claim `{unit}` covers more than one model");
        }
        let faults = row["faults"].as_u64().with_context(|| format!("missing fault count for `{model}`"))?;
        row_faults = row_faults.checked_add(faults).context("plan-status fault count overflow")?;
        match row["status"].as_str() {
            Some("skipped" | "failed") => continue,
            Some("planned") if faults == 0 => {}
            Some("planned") => bail!("plan-status reports faults for fill permit `{model}`"),
            _ => bail!("missing or unknown plan-status for `{model}`"),
        }
        let plan_sha256 = row["plan_hash"].as_str().filter(|hash| !hash.trim().is_empty())
            .with_context(|| format!("fill has no plan hash for `{model}`"))?;
        permits.push(FillPermit {
            model: model.to_string(), unit: unit.clone(), token: *token,
            work_dir: ps::join(work_dir, &slug_of(model)), plan_sha256: plan_sha256.to_string(),
        });
    }
    if status["planned"].as_u64() != Some(permits.len() as u64) {
        bail!("planned models and fill permits disagree");
    }
    if status["faults"].as_u64() != Some(row_faults) {
        bail!("plan-status aggregate faults disagrees with per-model faults");
    }
    Ok(permits)
}

fn tree_card_addresses(tree: &Value) -> Result<HashSet<String>> {
    if tree["complete"] != true {
        bail!("get_tree reply is incomplete");
    }
    tree["cards"].as_array().context("get_tree reply has no cards array")?.iter()
        .map(|card| card["address"].as_str().filter(|a| !a.is_empty()).map(str::to_owned)
            .context("get_tree row has no Card address"))
        .collect()
}

fn filing_address_for_id<'a>(card: &'a Value, card_id: &str, tree: &str) -> Option<&'a str> {
    if card["card_id"].as_str() != Some(card_id) || card["status"] != "live" {
        return None;
    }
    card["coordinates"].as_array()?.iter().find_map(|coord| {
        if coord["status"] != "live"
            || !coord["tree"].as_str().is_some_and(|name| ps::eq(name, tree))
            || !coord["is_filing"].as_bool().unwrap_or(coord["kind"] == "filing")
        {
            return None;
        }
        let address = if tree.contains('~') {
            // A native Card's editable handle differs from its navigation path.
            coord["home_address"].as_str()
        } else {
            coord["coord"].as_str()
        };
        address.filter(|at| !at.is_empty())
    })
}

fn receipt_moves(receipt: &Value) -> Result<BTreeMap<String, String>> {
    if receipt["moved"].is_null() {
        return Ok(BTreeMap::new());
    }
    serde_json::from_value(receipt["moved"].clone()).context("invalid part receipt move map")
}

fn merge_receipt_moves(op: &Value, receipt: &Value) -> Result<BTreeMap<String, String>> {
    let from = op["call"]["arguments"]["at"].as_str().context("merge is missing the source address")?;
    let target = op["call"]["arguments"]["into"].as_str().context("merge is missing the target address")?;
    if !list(&receipt["deleted"]).iter().any(|address| address.as_str() == Some(from)) {
        bail!("merge receipt did not delete {from}");
    }
    let mut all_moves = receipt_moves(receipt)?;
    // All keys name pre-write addresses. Resolve the target once in this receipt's view,
    // so a retry after further renumbering publishes the same relocation payload.
    let into = all_moves.get(target).map_or(target, String::as_str).to_owned();
    all_moves.insert(from.to_owned(), into);
    Ok(all_moves)
}

fn part_op_requests(key: &str, op: &Value) -> Result<Vec<(String, Value)>> {
    let mut call = op["call"].as_object().context("part operation has no saved request")?.clone();
    let mut requests = Vec::new();
    if let Some(guard) = call.remove("anchor_guard") {
        requests.push((format!("{key}-anchor"), guard));
    }
    requests.push((key.to_string(), Value::Object(call)));
    Ok(requests)
}

#[derive(Debug)]
struct MergeLedgerFailure;

impl std::fmt::Display for MergeLedgerFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("record model address changes in the run ledger")
    }
}

fn fill_admitted(permit: &FillPermit, row: &Value) -> bool {
    row["unit"].as_str() == Some(permit.unit.as_str())
        && row["ok"].as_bool() == Some(true)
        && row["waiting"].as_bool() == Some(false)
        && row["state"].as_str() == Some("claimed")
        && !permit.plan_sha256.trim().is_empty()
        && row["plan_hash"].as_str() == Some(permit.plan_sha256.as_str())
        && (row["error"].is_null() || row["error"].as_str() == Some(""))
}

fn propagate_fill_blocks(producers: &HashMap<String, Vec<String>>, blocked: &mut HashSet<String>) {
    loop {
        let waiting = producers.iter()
            .filter(|(model, edges)| !blocked.contains(*model) && edges.iter().any(|other| blocked.contains(other)))
            .map(|(model, _)| model.clone()).collect::<Vec<_>>();
        if waiting.is_empty() {
            break;
        }
        blocked.extend(waiting);
    }
}

impl Compiler {
    fn run_step(&mut self) -> Result<i32> {
        match self.p.step.as_str() {
            "brief" => self.step_brief()?,
            "validate" => self.step_validate()?,
            "apply" => self.step_apply()?,
            "derive" => self.step_derive()?,
            "review" => {
                self.prefetch_tree_models(&self.order())?;
                self.step_review(Self::model_of)?;
            }
            "review-audit" => return self.step_review_audit(),
            "split" => return self.step_split(),
            "close" => self.step_close()?,
            "defer" => self.step_defer()?,
            "plan-status" => self.step_plan_status()?,
            "report" => self.step_report()?,
            "resume" => self.step_resume()?,
            "explain" => self.step_explain()?,
            "explain-check" => self.step_explain_check()?,
            "explain-apply" => self.step_explain_apply()?,
            _ => self.step_explain_report()?,
        }
        Ok(0)
    }
}

/// `$items += $value` on a state list: the old list (nulls dropped) plus the value.
fn plus(old: &Value, more: impl IntoIterator<Item = Value>) -> Value {
    let mut out: Vec<Value> = list(old).into_iter().cloned().collect();
    out.extend(more);
    Value::Array(out)
}

fn strings(v: &Value) -> Vec<String> {
    pipe(v).into_iter().map(s).collect()
}

/// Check one rendered `plan.json` text field with the exact shared `zt_check::text` R22 helpers.
fn check_math_field(faults: &mut Vec<String>, label: &str, value: &str) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return;
    }
    if zt_check::text::open_math(trimmed) {
        faults.push(format!("{label}: leaves an inline formula open (odd number of $)"));
    }
    for tag in zt_check::text::inline_tag_in_math(trimmed) {
        faults.push(format!(
            "{label}: inline formula uses {tag} (\\tag is allowed only in $$...$$ display blocks)"
        ));
    }
    for tok in zt_check::text::bare_latex_in_prose(trimmed) {
        faults.push(format!(
            "{label}: contains bare LaTeX '{tok}' outside $...$; wrap math expressions in $...$"
        ));
    }
}

/// Validate every `plan.json` field that the model compiler renders verbatim into Cards, using the
/// shared `zt_check::text` helpers so architect validation enforces the same math rules as R22.
pub(crate) fn plan_math_faults(plan: &Value) -> Vec<String> {
    let mut faults = super::formal::plan_control_char_faults(plan);
    for field in ["title", "card", "estimand"] {
        check_math_field(&mut faults, &format!("plan.{field}"), &s(&plan[field]));
    }
    for (i, div) in list(&plan["divisions"]).iter().enumerate() {
        check_math_field(&mut faults, &format!("plan.divisions[{i}].name"), &s(&div["name"]));
    }
    for (i, tag) in pipe(&plan["family_tags"]).iter().enumerate() {
        check_math_field(&mut faults, &format!("plan.family_tags[{i}]"), &s(tag));
    }
    let part_ids: HashSet<String> = list(&plan["parts"])
        .iter()
        .map(|p| ps::key(&s(&p["id"])))
        .filter(|id| !id.is_empty())
        .collect();
    for (i, row) in list(&plan["symbols"]).iter().enumerate() {
        let cells = pipe(row);
        for col in [0usize, 1usize] {
            if let Some(cell) = cells.get(col) {
                check_math_field(&mut faults, &format!("plan.symbols[{i}][{col}]"), &s(cell));
            }
        }
        if let Some(cell) = cells.get(2) {
            let val = s(cell);
            if !val.trim().is_empty() && !part_ids.contains(&ps::key(val.trim())) {
                check_math_field(&mut faults, &format!("plan.symbols[{i}][2]"), &val);
            }
        }
    }
    for (i, row) in list(&plan["terms"]).iter().enumerate() {
        for (col, cell) in pipe(row).iter().enumerate() {
            check_math_field(&mut faults, &format!("plan.terms[{i}][{col}]"), &s(cell));
        }
    }
    for (i, row) in list(&plan["variables"]).iter().enumerate() {
        let cells = pipe(row);
        for col in 0..4usize {
            if let Some(cell) = cells.get(col) {
                check_math_field(&mut faults, &format!("plan.variables[{i}][{col}]"), &s(cell));
            }
        }
    }
    for (idx, part) in list(&plan["parts"]).iter().enumerate() {
        let raw_id = s(&part["id"]);
        let id = if raw_id.is_empty() { format!("#{}", idx + 1) } else { raw_id };
        for field in ["title", "facet", "use", "scope", "from", "to", "why", "regressor", "source_label"] {
            check_math_field(&mut faults, &format!("part {id}.{field}"), &s(&part[field]));
        }
        for (j, rest) in list(&part["rests"]).iter().enumerate() {
            let cells = pipe(rest);
            if let Some(why) = cells.get(1) {
                check_math_field(&mut faults, &format!("part {id}.rests[{j}][1]"), &s(why));
            }
        }
        if part["change"].is_object() {
            check_math_field(&mut faults, &format!("part {id}.change.text"), &s(&part["change"]["text"]));
        }
        if part["terms"].is_object() {
            for key in ["outcome", "regressor", "fe", "controls", "sample", "estimator", "se"] {
                match &part["terms"][key] {
                    Value::Array(items) => {
                        for (k, item) in items.iter().enumerate() {
                            check_math_field(&mut faults, &format!("part {id}.terms.{key}[{k}]"), &s(item));
                        }
                    }
                    other => {
                        check_math_field(&mut faults, &format!("part {id}.terms.{key}"), &s(other));
                    }
                }
            }
        }
        for (j, just) in list(&part["justifications"]).iter().enumerate() {
            check_math_field(
                &mut faults,
                &format!("part {id}.justifications[{j}].extra_assumptions"),
                &s(&just["extra_assumptions"]),
            );
            let loc = s(&just["location"]).to_lowercase();
            let jref = s(&just["ref"]);
            let is_local_part_id = loc == "local" && !jref.starts_with("inline:") && !jref.starts_with('§');
            if !is_local_part_id {
                check_math_field(&mut faults, &format!("part {id}.justifications[{j}].ref"), &jref);
            }
        }
        let eq = s(&part["equation"]);
        let eq_trim = eq.trim();
        if !eq_trim.is_empty() {
            if eq_trim.contains("$$") {
                faults.push(format!(
                    "part {id}.equation: omit $$ delimiters (the compiler wraps empirical equation in $$ ... $$)"
                ));
            } else if zt_check::text::broken_display(&format!("$$ {eq_trim} $$")) {
                faults.push(format!(
                    "part {id}.equation: produces a broken display formula when wrapped in $$ ... $$"
                ));
            }
        }
    }
    faults
}

/// True when a Derivation part's `to` field actually states a mathematical expression rather than
/// only a prose reference label like `式 (18) 与 (19)`.
fn has_math_expr(to: &str) -> bool {
    to.chars().any(|c| matches!(c, '$' | '=' | '\\' | '<' | '>' | '≤' | '≥' | '≠' | '≈' | '∼' | '∝' | '∈' | '→' | '⇒' | '⟺' | '≡'))
}

/// Format a `close` 修正 note for blocking R2 (>40 char) faults on the Model Card head itself.
fn head_r2_note(model: &str, diagnostics: &[zt_check::core::Diagnostic]) -> Option<String> {
    let r2: Vec<String> = diagnostics
        .iter()
        .filter(|d| d.blocking() && d.rule == "R2" && ps::eq(&d.address, model))
        .map(|d| format!("R2 {}", d.message))
        .collect();
    if r2.is_empty() {
        return None;
    }
    Some(format!(
        "## 修正：[[{model}]]\n\n构建检查（模型头卡短句 R2）：这张模型卡正文有以下句子超过 40 个汉字：\n{}\n把上述长句拆成 40 字以内的短句，保留全部问题、概要、数据、样本、比较对象、单位、限定条件和既有链接；不要改动 **结构**、**引入**、**分部**、**主要估计** 等脚本节，不要移动卡片。改完照常运行 CHECK。\n",
        r2.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")
    ))
}

/// Group blocking diagnostics by owned card, excluding checks already run locally.
fn skip_shared_close_entries(
    model: &str,
    own_addrs: &BTreeSet<String>,
    diagnostics: &[zt_check::core::Diagnostic],
    skip_fm: bool,
    skip_em: bool,
) -> Vec<CloseFault> {
    let mut out = Vec::new();
    if let Some(text) = head_r2_note(model, diagnostics) {
        out.push(CloseFault { address: model.to_string(), kinds: vec!["format"], text });
    }
    let mut by_card: BTreeMap<String, FaultGroup> = BTreeMap::new();
    for d in diagnostics.iter().filter(|d| d.blocking()) {
        let head = ps::eq(&d.address, model);
        if !head && !own_addrs.iter().any(|o| ps::eq(o, &d.address)) {
            continue;
        }
        let include = match d.rule.as_str() {
            "R2" if head => false,
            rule if rule.starts_with('R') => true,
            rule if rule.starts_with("FM") => !skip_fm,
            rule if rule.starts_with("EM") => !skip_em,
            _ => false,
        };
        if include {
            by_card.entry(d.address.clone()).or_default()
                .push(diagnostic_kind(d), format!("{} {}", d.rule, d.message));
        }
    }
    let heading = format!("构建检查（--skip-shared 公式与卡片格式，模型 [[{model}]]）");
    let keep = "不要增删其余内容，不要移动卡片。改完照常运行 CHECK。";
    out.extend(by_card.into_iter().map(|(addr, group)| group.render(addr, &heading, keep)));
    out
}

fn settings_fault_symbols(fault: &Value) -> Vec<String> {
    let mut symbols = list(&fault["symbols"]).into_iter().filter_map(Value::as_str)
        .map(str::trim).filter(|symbol| !symbol.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    if symbols.is_empty()
        && let Some(symbol) = fault["symbol"].as_str().map(str::trim).filter(|symbol| !symbol.is_empty())
    {
        symbols.push(symbol.to_owned());
    }
    symbols
}

const SETTINGS_NOTATION_FAULTS: [&str; 3] = ["first", "unused", "uncovered"];

fn enrich_settings_notation(report: &mut Value, notation: &str, body: &str) {
    let rows = body.lines().filter_map(|line| {
        let parsed = zt_check::post_digest::settings::notation_rows(line);
        (!parsed.is_empty()).then_some((line, parsed))
    }).collect::<Vec<_>>();
    for kind in SETTINGS_NOTATION_FAULTS {
        if let Some(faults) = report[kind].as_array_mut() {
            for fault in faults {
                let symbols = settings_fault_symbols(fault);
                let relevant = rows.iter().filter(|(_, parsed)| {
                    parsed.iter().any(|row| row.symbols.iter().any(|symbol| symbols.contains(symbol)))
                }).map(|(line, _)| *line).collect::<Vec<_>>();
                fault["notation_rows"] = json!(relevant);
                if kind == "uncovered" {
                    fault["equation_card"] = fault["card"].clone();
                    fault["symbols"] = json!(symbols);
                    fault["notation_card"] = json!(notation);
                }
            }
        }
    }
}

/// Convert blocking faults from `zt-check --model <head> --settings --format json` into `close`
/// 修正 notes (S7), routing every fault to an owned card (falling back to notation/setting/head)
/// so no blocking `--settings` fault is silently dropped.
fn settings_close_entries(
    model: &str,
    own_addrs: &BTreeSet<String>,
    report: &Value,
) -> Vec<CloseFault> {
    if report["ok"].as_bool() == Some(true) {
        return Vec::new();
    }
    let is_empirical = ps::eq(&s(&report["level"]), "empirical");
    let keys: &[&str] = if is_empirical {
        &[
            "place",
            "uncovered",
            "unused",
            "variant_change",
            "spec_in_chapter",
            "equation",
            "assumption",
            "start",
            "order",
            "roles",
        ]
    } else {
        &[
            "missing",
            "place",
            "outside",
            "inside",
            "stated",
            "notation",
            "start",
            "misfiled",
            "order",
            "uncovered",
            "unused",
            "first",
            "format",
            "repeat",
            "cite",
        ]
    };
    let notation_target = if is_empirical {
        s(&report["variables"])
    } else {
        s(&report["notation_card"])
    };
    let root_target = if is_empirical {
        s(&report["data"])
    } else {
        s(&report["setting"])
    };
    let resolve_owned = |cand: &str| -> String {
        if !cand.is_empty() && (ps::eq(cand, model) || own_addrs.iter().any(|o| ps::eq(o, cand))) {
            return cand.to_string();
        }
        if !root_target.is_empty() && own_addrs.iter().any(|o| ps::eq(o, &root_target)) {
            return root_target.clone();
        }
        model.to_string()
    };
    let mut by_card: BTreeMap<String, FaultGroup> = BTreeMap::new();
    for k in keys {
        for f in list(&report[k]) {
            let mut fix = s(&f["fix"]);
            if fix.is_empty() {
                continue;
            }
            if *k == "cite" && let Some(line) = f["line"].as_str().filter(|line| !line.is_empty()) {
                fix += &format!("。原句：{line}");
            }
            if *k == "uncovered" {
                let equation = f["equation_card"].as_str().unwrap_or_else(|| f["card"].as_str().unwrap_or_default());
                if !equation.is_empty() {
                    fix += &format!("\n  方程卡：[[{equation}]]");
                }
                let symbols = settings_fault_symbols(f);
                if !symbols.is_empty() {
                    fix += &format!("\n  缺少符号：{}", symbols.iter().map(|symbol| format!("`{symbol}`")).collect::<Vec<_>>().join("、"));
                }
                let notation = f["notation_card"].as_str().unwrap_or(&notation_target);
                if !notation.is_empty() {
                    fix += &format!("\n  记号卡：[[{notation}]]");
                }
            }
            for row in list(&f["notation_rows"]).into_iter().filter_map(Value::as_str) {
                fix += &format!("\n  记号行：{row}");
            }
            let kind = match *k {
                "roles" => gate_kind(&s(&f["kind"])),
                "first" if matches!(f["kind"].as_str(), Some("math" | "equation")) => "math",
                "format" if f["what"] == "depends" => "dependency",
                key => gate_kind(key),
            };
            if *k == "first" {
                let reads = s(&f["reads"]);
                if !reads.is_empty() {
                    fix += &format!("。首次出现：[[{reads}]]");
                }
                for target in [&notation_target, &reads] {
                    if let Some(owned) = own_addrs.iter().find(|at| ps::eq(at, target)) {
                        let notes = by_card.entry(owned.clone()).or_default();
                        let note = format!("first: {fix}");
                        if !notes.lines.contains(&note) {
                            notes.push(kind, note);
                            if kind != "first" && !notes.kinds.contains(&"first") {
                                notes.kinds.push("first");
                            }
                        }
                    }
                }
                continue;
            }
            let raw_card = s(&f["card"]);
            let target = if !raw_card.is_empty() {
                resolve_owned(&raw_card)
            } else if matches!(*k, "notation" | "unused") && !notation_target.is_empty() {
                resolve_owned(&notation_target)
            } else {
                resolve_owned(&root_target)
            };
            let line = format!("{k}: {fix}");
            by_card.entry(target.clone()).or_default().push(kind, line.clone());
            if *k == "uncovered"
                && !notation_target.is_empty()
                && !ps::eq(&target, &notation_target)
                && let Some(owned_notation) = own_addrs.iter().find(|o| ps::eq(o, &notation_target))
            {
                let notes = by_card.entry(owned_notation.clone()).or_default();
                if !notes.lines.contains(&line) {
                    notes.push(kind, line);
                }
            }
        }
    }
    // Fail-closed: if `ok == false` even when detailed fix entries were absent, route a blocking note to head.
    if by_card.is_empty() && report["ok"].as_bool() == Some(false) {
        by_card
            .entry(model.to_string())
            .or_default()
            .push("format", "settings_blocking: --settings 检查未通过（请检查本模型设定与记号卡）。".to_string());
    }
    let keep = "不要增删其余内容，不要移动卡片（如涉及卡片归档位置问题请在回报中说明）。改完照常运行 CHECK。";
    let heading = format!("构建检查（--settings 设定与记号，模型 [[{model}]]）");
    by_card.into_iter().map(|(at, group)| group.render(at, &heading, keep)).collect()
}

/// Convert blocking faults from `zt-check --model <head> --network` into `close` 修正 notes (S7),
/// avoiding duplication of formal Layer 1 faults already reported by `formal::role_entries`.
fn network_close_entries(
    model: &str,
    own_addrs: &BTreeSet<String>,
    st: &Value,
    report: &zt_check::post_digest::network::NetworkReport,
    skip_layer1_formal: bool,
) -> Vec<CloseFault> {
    if report.ok {
        return Vec::new();
    }
    let mut block_head: BTreeMap<String, String> = BTreeMap::new();
    for b in list(&st["blocks"]) {
        let id = s(&b["id"]);
        let head = s(&b["head"]);
        if !id.is_empty() && !head.is_empty() {
            block_head.insert(id, head);
        }
    }
    let resolve_owned = |cand: &str| -> String {
        if !cand.is_empty() && (ps::eq(cand, model) || own_addrs.iter().any(|o| ps::eq(o, cand))) {
            return cand.to_string();
        }
        model.to_string()
    };
    let mut by_card: BTreeMap<String, FaultGroup> = BTreeMap::new();
    for f in &report.forward {
        let fix = s(&f["fix"]);
        if fix.is_empty() {
            continue;
        }
        let cards: Vec<String> = list(&f["cards"]).into_iter().map(s).filter(|c| !c.is_empty()).collect();
        if cards.is_empty() {
            by_card.entry(model.to_string()).or_default().push("dependency", format!("forward: {fix}"));
        } else {
            for c in cards {
                by_card.entry(resolve_owned(&c)).or_default().push("dependency", format!("forward: {fix}"));
            }
        }
    }
    for u in &report.unanchored {
        let fix = s(&u["fix"]);
        if fix.is_empty() {
            continue;
        }
        let b_id = s(&u["block"]);
        let head = block_head.get(&b_id).map(String::as_str).unwrap_or("");
        by_card.entry(resolve_owned(head)).or_default().push("dependency", format!("unanchored: {fix}"));
    }
    for l in &report.leads {
        let fix = s(&l["fix"]);
        if fix.is_empty() {
            continue;
        }
        let b_id = s(&l["block"]);
        let head = block_head.get(&b_id).map(String::as_str).unwrap_or("");
        by_card.entry(resolve_owned(head)).or_default().push("format", format!("lead: {fix}"));
    }
    for p in &report.parts {
        let fix = s(&p["fix"]);
        let addr = s(&p["address"]);
        if !fix.is_empty() {
            by_card.entry(resolve_owned(&addr)).or_default().push(gate_kind(&s(&p["kind"])), format!("parts: {fix}"));
        }
    }
    const LAYER1_KINDS: [&str; 7] = [
        "formal_shape",
        "setting_dependency",
        "criterion_unbound",
        "result_unbound",
        "proof_unbound",
        "experiment_unbound",
        "symbol_uncovered",
    ];
    let mut filtered_layer1 = 0;
    for f in &report.formal {
        let kind = s(&f["kind"]);
        if skip_layer1_formal && LAYER1_KINDS.contains(&kind.as_str()) {
            filtered_layer1 += 1;
            continue;
        }
        let fix = s(&f["fix"]);
        let card = s(&f["card"]);
        if !fix.is_empty() {
            let tag = if kind == "result_unbound" {
                if attribution_only(&fix) { "result_source" } else { "result_unbound" }
            } else {
                gate_kind(&kind)
            };
            by_card.entry(resolve_owned(&card)).or_default().push(tag, format!("{kind}: {fix}"));
        }
    }
    let explained_by_layer1 = filtered_layer1 > 0
        && filtered_layer1 == report.formal.len()
        && report.forward.is_empty()
        && report.unanchored.is_empty()
        && report.parts.is_empty()
        && report.leads.is_empty();
    // An unexplained failure still needs a blocking note on the head.
    if by_card.is_empty() && !report.ok && !explained_by_layer1 {
        by_card
            .entry(model.to_string())
            .or_default()
            .push("format", "network_blocking: --network 检查未通过（请检查模型主干依赖与导语）。".to_string());
    }
    let keep = "不要增删其余内容，不要移动卡片。改完照常运行 CHECK。";
    let heading = format!("构建检查（--network 主干与直觉导语，模型 [[{model}]]）");
    by_card.into_iter().map(|(at, group)| group.render(at, &heading, keep)).collect()
}

/// Returns `true` when `path` begins with a UTF-8 BOM (`EF BB BF`).
fn has_utf8_bom(path: &str) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut prefix = [0u8; 3];
    matches!(file.read_exact(&mut prefix), Ok(()) if prefix == [0xEF, 0xBB, 0xBF])
}

fn staged_section_files(staging: &str, mut own: Vec<String>) -> Vec<String> {
    if staging.is_empty() {
        return own;
    }
    let mut rest: Vec<String> = std::fs::read_dir(std::path::Path::new(staging).join("sections"))
        .map(|entries| entries.filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    rest.retain(|name| name.ends_with(".md") && name != "index.md" && !own.contains(name));
    rest.sort();
    own.extend(rest);
    own
}

fn book_table_index(staging: &std::path::Path) -> Result<Value> {
    let path = staging.join("models").join("tables-index.json");
    let mut files = Vec::new();
    match std::fs::read_dir(staging.join("sections")) {
        Ok(entries) => for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") && name != "index.md" {
                let file = format!("sections/{name}");
                let source = std::fs::read_to_string(entry.path()).with_context(|| format!("read staged {file}"))?;
                files.push((file, source));
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => return Err(error.into()),
    }
    let back = crate::prepare::BACK_MATTER;
    match std::fs::read_to_string(staging.join(back)) {
        Ok(source) => files.push((back.to_string(), source)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => return Err(error).with_context(|| format!("read staged {back}")),
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let inputs = files.iter().map(|(file, source)| (file, crate::canon::sha256_hex(source.as_bytes()))).collect::<Vec<_>>();
    let fingerprint = crate::canon::sha256_hex(&serde_json::to_vec(&inputs)?);
    let manifest = staging.join("manifest.json");
    let source_sha = if manifest.is_file() { util::read_json(&manifest)?["source_sha256"].clone() } else { Value::Null };
    let read_index = || -> Result<Value> {
        let index = util::read_json(&path)?;
        if index["version"] != 1 || index["staged_source_fingerprint"].as_str() != Some(fingerprint.as_str())
            || index["source_sha256"] != source_sha
            || !index["sections"].as_object().is_some_and(|sections| {
                sections.len() == files.len() && files.iter().all(|(file, _)| sections.get(file).is_some_and(Value::is_array))
            })
        {
            bail!("{}: table index fingerprint or format differs from staged source; prepare a fresh staging directory", path.display());
        }
        Ok(index)
    };
    let replace_old = path.is_file();
    if replace_old {
        let index = read_index()?;
        if index["parser_version"] == super::tables::PARSER_VERSION {
            return Ok(index);
        }
    }
    let sections: serde_json::Map<String, Value> = files.iter().map(|(file, source)| {
        (file.clone(), json!(super::tables::extract(source, file)))
    }).collect();
    let index = json!({
        "version": 1, "parser_version": super::tables::PARSER_VERSION,
        "source_sha256": source_sha, "staged_source_fingerprint": fingerprint, "sections": sections,
    });
    let parent = path.parent().expect("models directory");
    std::fs::create_dir_all(parent)?;
    if replace_old {
        util::write_atomic(&path, &serde_json::to_string_pretty(&index)?)?;
        return Ok(index);
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(temp.as_file_mut(), &index)?;
    match temp.persist_noclobber(&path) {
        Ok(_) => Ok(index),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => read_index(),
        Err(error) => Err(error.into()),
    }
}

fn model_table_view(index: &Value, model: &str, own: &[&str]) -> Value {
    let sections = index["sections"].as_object().expect("validated table index sections");
    let back = crate::prepare::BACK_MATTER;
    let mut section_labels = HashSet::new();
    let mut tables = Vec::new();
    let mut append = |file: &str, priority| {
        for table in sections.get(file).and_then(Value::as_array).into_iter().flatten() {
            if let Some(label) = table["label"].as_str().map(super::tables::table_label) {
                if file == back {
                    if section_labels.contains(&label) {
                        continue;
                    }
                } else {
                    section_labels.insert(label);
                }
            }
            let mut table = table.clone();
            table["priority"] = json!(priority);
            tables.push(table);
        }
    };
    let mut seen = HashSet::new();
    for name in own {
        let file = format!("sections/{}", name.trim_start_matches("sections/"));
        if seen.insert(file.clone()) {
            append(&file, 0);
        }
    }
    for file in sections.keys().filter(|file| file.as_str() != back && !seen.contains(*file)) {
        append(file, 1);
    }
    append(back, 2);
    json!({ "model": model, "parser_version": index["parser_version"],
        "staged_source_fingerprint": index["staged_source_fingerprint"], "tables": tables })
}

fn empirical_section_locator(staging: &str, tables: Option<&Value>) -> String {
    let files = staged_section_files(staging, Vec::new());
    if files.is_empty() {
        return String::new();
    }
    let root = std::path::Path::new(staging);
    let figures = util::read_json(root.join("figures.json")).unwrap_or_default();
    let figures: HashMap<_, _> = list(&figures["figures"]).into_iter()
        .filter_map(|figure| Some((figure["name"].as_str()?, figure))).collect();
    let tables = tables.map(|tables| list(&tables["tables"])).unwrap_or_default();
    let mut index = String::new();
    for name in files {
        let file = format!("sections/{name}");
        let Ok(source) = std::fs::read_to_string(root.join(&file)) else { continue };
        let heading = source.lines().map(|line| line.trim_start_matches('\u{feff}').trim_start())
            .find_map(|line| line.starts_with('#').then(|| line.trim_start_matches('#').trim()))
            .unwrap_or_default();
        index += &format!("- `{file}` {heading}");

        let mut locators = Vec::new();
        let mut seen_figures = HashSet::new();
        for (i, line) in source.lines().enumerate() {
            let line = line.trim().trim_start_matches(['#', '*']).trim_start();
            let mut labels: Vec<_> = crate::figures::labels(line).into_iter().take(1)
                .map(|label| format!("图 {label}")).collect();
            if let Some(figure) = crate::figures::image_name(line)
                .and_then(|name| figures.get(name.as_str()).copied())
            {
                if let Some(label) = pipe(&figure["labels"]).first() {
                    labels.push(format!("图 {}", s(label)));
                }
                if truthy(&figure["cite"]) {
                    labels.push(s(&figure["cite"]));
                }
            }
            locators.extend(labels.into_iter().filter(|label| seen_figures.insert(label.clone()))
                .map(|label| (i + 1, label)));
        }
        locators.extend(tables.iter().copied().filter(|table| s(&table["file"]).replace('\\', "/") == file).filter_map(|table| {
            Some((table["line"].as_u64()? as usize, table["label"].as_str()?.to_string()))
        }));
        locators.sort_by_key(|(line, _)| *line);
        if !locators.is_empty() {
            let items: Vec<_> = locators.into_iter().map(|(line, label)| format!("{label}（第 {line} 行）")).collect();
            index += &format!(" · {}", items.join("、"));
        }
        index += "\n";
    }
    if index.is_empty() {
        return index;
    }
    format!("\n## 同书 `sections/` 只读定位\n\n暂存目录：`{staging}`\n\n仅在已附原文或表格不足时，只读查阅同书交叉引用的小节、表格或图。表号重复时先核对本组的表。\n\n{index}")
}

impl Compiler {
    /// The most numbered steps one Derivation part holds: zt-check holds a Model part to twice the
    /// base `MaxSteps` (`zt_check::core::loosen`, rule version 6). The base still goes to zt-check,
    /// which doubles it itself; the plan check and the reviewer see the doubled number.
    fn part_steps(&self) -> i64 {
        zt_check::core::loosen(self.p.max_steps, true)
    }

    // --- the archive ----------------------------------------------------------------------------

    fn zt(&mut self) -> Result<&mut Zt> {
        if self.zt.is_none() {
            self.zt = Some(crate::zt::start()?);
        }
        Ok(self.zt.as_mut().expect("started"))
    }

    fn reads(&mut self, calls: &[(&str, Value)]) -> Result<Vec<Value>> {
        #[cfg(test)]
        if let Some(call) = self.archive_call.as_mut() {
            return calls.iter().map(|(tool, args)| call(tool, args.clone())).collect();
        }
        read_calls(self.zt()?, calls)
    }

    fn archive_read(&mut self, tool: &str, args: Value) -> Result<Value> {
        #[cfg(test)]
        if let Some(call) = self.archive_call.as_mut() {
            return call(tool, args);
        }
        super::read_one(self.zt()?, tool, args)
    }

    fn prefetch_tree_models(&mut self, heads: &[String]) -> Result<()> {
        let Some(first) = heads.first() else { return Ok(()) };
        let tree = first.split('/').next().unwrap_or_default();
        let mut cache = self.brief_cache.take().unwrap_or_default();
        #[cfg(test)]
        let mocked = self.archive_call.is_some();
        #[cfg(not(test))]
        let mocked = false;
        if mocked {
            let view = self.archive_read("get_tree_models", context::tree_model_args(tree, heads))?;
            cache.store_heads(heads, &view)?;
        } else {
            cache.prefetch_heads(self.zt()?, tree, heads)?;
        }
        if self.p.step == "brief" {
            self.brief_cache = Some(cache);
        } else {
            self.model_cache = cache.models_by_head;
            self.card_cache = cache.head_cards_by_addr;
        }
        Ok(())
    }

    fn ensure_tree_models(&mut self, heads: &[String]) -> Result<()> {
        if heads.iter().any(|at| !self.cached_models().contains(at)) {
            self.prefetch_tree_models(heads)?;
        }
        Ok(())
    }

    fn cached_models(&self) -> &CiMap<Value> {
        self.brief_cache.as_ref().map_or(&self.model_cache, |cache| &cache.models_by_head)
    }

    fn cached_cards(&self) -> &CiMap<Value> {
        self.brief_cache.as_ref().map_or(&self.card_cache, |cache| &cache.head_cards_by_addr)
    }

    fn invalidate_model_reads(&mut self) {
        self.card_cache = CiMap::new();
        self.model_cache = CiMap::new();
        self.unit_cache.clear();
        if let Some(cache) = self.brief_cache.as_mut() {
            cache.invalidate_archive();
        }
    }

    fn card(&mut self, at: &Value) -> Result<Value> {
        if let Some(card) = at.as_str().and_then(|at| self.cached_cards().get(at)) {
            return Ok(card.clone());
        }
        self.archive_read("get_card", json!({"at": at}))
    }

    /// A Card that the archive does not hold is `None`, not a transport failure.
    fn card_or_missing(&mut self, address: &str) -> Result<Option<Value>> {
        match self.card(&json!(address)) {
            Ok(card) if truthy(&card) => Ok(Some(card)),
            Ok(_) => Ok(None),
            Err(error) if format!("{error:#}").contains("does not exist") => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn model_of(&mut self, at: &Value) -> Result<Value> {
        if let Some(model) = at.as_str().and_then(|at| self.cached_models().get(at)) {
            return Ok(model.clone());
        }
        #[cfg(test)]
        if let Some(call) = self.archive_call.as_mut() {
            return call("get_model", json!({"at": at}));
        }
        get_model(self.zt()?, at)
    }

    /// `Invoke-Write`: writes through the helper with -Moves; every address the
    /// state holds follows each moved map. Returns the addresses of `N ok` lines.
    fn write(&mut self, calls: Vec<Value>) -> Result<Vec<String>> {
        self.invalidate_model_reads();
        if calls.iter().any(|call| call["tool"] != "edit_card") {
            self.receipt_addresses = CiMap::new();
        }
        #[cfg(test)]
        if let Some(call_archive) = self.archive_call.as_mut() {
            return calls.into_iter().map(|call| {
                let result = call_archive(call["tool"].as_str().unwrap(), call["arguments"].clone())?;
                Ok(s(&result["address"]))
            }).collect();
        }
        let moves = ps::join(&self.p.work, "moves.tmp");
        let _ = std::fs::remove_file(&moves);
        let mut options = calls::Options::new();
        options.moves = moves.clone();
        let result = calls::run(self.zt()?, &calls, &mut options);
        if ps::exists(&moves) {
            for line in ps::read_lines(&moves)? {
                if !line.trim().is_empty() {
                    let entry: Value = serde_json::from_str(&line)?;
                    self.update_moved(&entry["moved"]);
                }
            }
        }
        let (done, failure) = result.context("zt helper failed")?;
        let mut addresses = Vec::new();
        for d in &done {
            if let Some(c) = OK_LINE.captures(&d.line) {
                addresses.push(c[1].trim().to_string());
            }
        }
        if let Some(failure) = failure {
            if let Some(refusal) = failure.refusal.as_ref().filter(|r| crate::lockcheck::is_planning_stop(r)) {
                return Err(anyhow::Error::new(crate::lockcheck::Stopped(refusal.clone())));
            }
            let lines = failure.lines();
            if let Some(c) = ERROR_LINE.captures(&lines[0]) {
                bail!("zt: {}", &c[1]);
            }
            bail!("zt helper failed: {}", lines.join(" | "));
        }
        Ok(addresses)
    }

    fn edits(&mut self, calls: Vec<Value>) -> Result<()> {
        if !calls.is_empty() {
            self.write(calls)?;
        }
        Ok(())
    }

    /// `Update-Moved`: part ids and job addresses follow a moved map.
    fn update_moved(&mut self, map: &Value) {
        let Some(map) = map.as_object().filter(|m| !m.is_empty()) else { return };
        self.receipt_addresses = CiMap::new();
        self.invalidate_model_reads();
        if let Some(models) = self.state["models"].as_object_mut() {
            for m in models.values_mut() {
                if m["building"] == true {
                    let mut renames = serde_json::from_value(m["build_renames"].clone()).unwrap_or_default();
                    track_renames(&mut renames, map);
                    m["build_renames"] = json!(renames);
                }
                if let Some(ids) = m["ids"].as_object_mut() {
                    for value in ids.values_mut() {
                        let a = s(value);
                        if !a.is_empty()
                            && let Some(to) = map.get(&a)
                        {
                            *value = to.clone();
                        }
                    }
                }
            }
        }
        if let Some(jobs) = self.state["jobs"].as_object_mut() {
            for job in jobs.values_mut() {
                let moved: Vec<Value> = pipe(&job["addresses"])
                    .into_iter()
                    .map(|a| match a.as_str().and_then(|t| map.get(t).filter(|_| truthy(a))) {
                        Some(to) => to.clone(),
                        None => a.clone(),
                    })
                    .collect();
                if job.is_object() {
                    job["addresses"] = Value::Array(moved);
                }
            }
        }
    }

    // --- state ----------------------------------------------------------------------------------

    fn save_state(&self) -> Result<()> {
        util::write_atomic(&self.state_file, &ps::json_pretty(&self.state))
    }

    fn out_last(&mut self, value: &Value) -> Result<()> {
        self.last_out = Some(value.clone());
        if !self.silent_out {
            util::print_line(&ps::json_compact(value))?;
        }
        Ok(())
    }

    fn slug(address: &str) -> String {
        slug_of(address)
    }

    fn dir(&self, model: &str) -> String {
        ps::join(&self.p.work, &Self::slug(model))
    }

    fn m(&self, model: &str) -> &Value {
        &self.state["models"][model]
    }

    fn m_mut(&mut self, model: &str) -> &mut Value {
        if !self.state["models"].is_object() {
            self.state["models"] = json!({});
        }
        &mut self.state["models"][model]
    }

    fn order(&self) -> Vec<String> {
        list(&self.state["order"]).into_iter().map(s).collect()
    }

    /// The command evidence of one step: which command ran, when, and its exact facts.
    /// A completion verifier reads these facts instead of trusting an agent's prose.
    fn record_step(&mut self, model: &str, name: &str, facts: Value) {
        let mut facts = facts;
        facts["at"] = json!(crate::canon::utc_now_o());
        if !self.state["models"][model]["steps"].is_object() {
            self.state["models"][model]["steps"] = json!({});
        }
        self.state["models"][model]["steps"][name] = facts;
    }

    /// The SHA-256 of one file's actual bytes (the accepted plan's identity).
    fn file_hash(path: &str) -> Result<String> {
        Ok(crate::canon::sha256_hex(&std::fs::read(path)?))
    }

    /// The plan's parts, by id, from the model's own plan.json.
    fn plan(&mut self, model: &str) -> Result<Value> {
        let path = ps::join(&self.dir(model), "plan.json");
        if !self.plans.contains_key(&path) {
            let plan = util::read_json(&path)?;
            self.plans.insert(path.clone(), plan);
        }
        Ok(self.plans[&path].clone())
    }

    /// The model's `tables.json` (an empirical model's brief writes it), if there is one.
    fn tables_of(&self, model: &str) -> Option<Value> {
        let path = ps::join(&self.dir(model), "tables.json");
        if ps::exists(&path) { util::read_json(&path).ok() } else { None }
    }

    /// Resume review from current parser evidence, preserving the brief's section priorities.
    fn review_tables_of(&self, model: &str) -> Result<Option<Value>> {
        let Some(tables) = self.tables_of(model) else { return Ok(None) };
        if tables["parser_version"].as_u64().is_some_and(|version| version >= super::tables::PARSER_VERSION) {
            return Ok(Some(tables));
        }
        let staging = self.run_folder();
        if staged_section_files(&staging, Vec::new()).is_empty() {
            return Ok(Some(tables));
        }
        let own: Vec<_> = tables["tables"].as_array().into_iter().flatten()
            .filter(|table| table["priority"].as_u64().unwrap_or(0) == 0)
            .filter_map(|table| table["file"].as_str()?.strip_prefix("sections/"))
            .collect();
        let path = ps::join(&self.dir(model), "tables.json");
        let index = book_table_index(std::path::Path::new(&staging))
            .with_context(|| format!("refresh table evidence for {model}"))?;
        let view = model_table_view(&index, model, &own);
        util::write_atomic(&path, &serde_json::to_string_pretty(&view)?)?;
        Ok(Some(view))
    }

    /// The model's pinned `inventory.json` (a formal model's brief writes it), surfacing parse
    /// errors explicitly rather than silently skipping Layer 3 validation (Astra #12) and merging
    /// optional reader-curated `obligations.json` (Astra H3).
    fn inventory_result(&self, model: &str) -> std::result::Result<Option<Value>, String> {
        let dir = self.dir(model);
        let path = ps::join(&dir, "inventory.json");
        if !ps::exists(&path) {
            return Ok(None);
        }
        let mut inv = util::read_json(&path)
            .map_err(|e| format!("inventory_invalid: `{path}` could not be parsed as JSON: {e:#}"))?;
        let ob_path = ps::join(&dir, "obligations.json");
        super::inventory::merge_obligations_file(&mut inv, &ob_path)?;
        Ok(Some(inv))
    }

    fn inventory_of(&self, model: &str) -> Option<Value> {
        self.inventory_result(model).ok().flatten()
    }

    fn inventory_required_for(&self, model: &str, staging: Option<&str>) -> bool {
        ps::exists(&ps::join(&self.dir(model), "brief.md"))
            || staging.is_some_and(|st| std::path::Path::new(&ps::join(st, "sections")).is_dir())
    }

    /// Build an effective plan parts list that includes any split pieces recorded in `m["added"]`
    /// right after their predecessor, inheriting `src` from their origin part and updating any
    /// subsequent Side part's `after` pointer (Astra #7).
    fn effective_plan_parts(&self, model: &str, plan: &Value) -> Vec<Value> {
        let mut parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
        let Some(added_map) = self.m(model)["added"].as_object() else {
            return parts;
        };
        if added_map.is_empty() {
            return parts;
        }
        let mut added_entries: Vec<(String, Value)> = added_map
            .iter()
            .filter(|(_, v)| v.is_object())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        // Sort by base id then numeric suffix (`~2`, `~3`, ...) so chained splits insert in order.
        added_entries.sort_by(|a, b| {
            let key = |id: &str| {
                if let Some((base, suf)) = id.rsplit_once('~') {
                    (base.to_string(), suf.parse::<u64>().unwrap_or(u64::MAX))
                } else {
                    (id.to_string(), 0)
                }
            };
            key(&a.0).cmp(&key(&b.0))
        });
        for (new_id, mut entry) in added_entries {
            if parts.iter().any(|p| ps::eq(&s(&p["id"]), &new_id)) {
                continue;
            }
            let base_id = new_id.split_once('~').map(|(b, _)| b).unwrap_or(&new_id);
            if entry["src"].is_null()
                && let Some(origin) = parts.iter().find(|p| ps::eq(&s(&p["id"]), base_id))
            {
                entry["src"] = origin["src"].clone();
            }
            let pred_id = if truthy(&entry["after"]) {
                s(&entry["after"])
            } else {
                base_id.to_string()
            };
            if ps::eq(&s(&entry["line"]), "side") && !pred_id.is_empty() {
                for p in &mut parts {
                    if ps::eq(&s(&p["after"]), &pred_id) && !ps::eq(&s(&p["id"]), &new_id) {
                        p["after"] = json!(new_id);
                    }
                }
            }
            match parts.iter().position(|p| ps::eq(&s(&p["id"]), &pred_id)) {
                Some(idx) => parts.insert(idx + 1, entry),
                None => parts.push(entry),
            }
        }
        parts
    }

    /// Level 2 formal close-round card checks: FM1–FM6 and pinned `inventory.json` equation fidelity.
    /// Checks ONLY the model's own filed parts (never borrowed `take` cards from other models, Astra #15),
    /// scoping equation tags to each part's pinned `src` file(s) and surfacing corrupt/missing inventory (Astra H2/H4).
    fn formal_check_inputs(&mut self, model: &str, st: &Value) -> Result<FormalInputs> {
        let mut own = Vec::new();
        let mut src_files_by_addr: CiMap<Vec<String>> = CiMap::new();
        for id in ps::keys(&self.m(model)["ids"]) {
            let p = self.plan_part(model, &id)?;
            if p.as_ref().is_some_and(|p| truthy(&p["take"])) {
                continue;
            }
            let addr = self.id_address(model, &id);
            if !addr.is_empty() && !addr.contains('#') {
                own.push(addr.clone());
                if let Some(part) = p {
                    let spans: Vec<String> = pipe(&part["src"]).into_iter().map(s).filter(|x| !x.is_empty()).collect();
                    let files = super::inventory::src_files_of_spans(&spans);
                    if !files.is_empty() {
                        src_files_by_addr.insert(&addr, files);
                    }
                }
            }
        }
        let folder = self.run_folder();
        let staging = (!folder.is_empty()).then_some(folder.as_str());
        let (inv, inventory_fault) = match self.inventory_result(model) {
            Ok(None) if self.inventory_required_for(model, staging) => (
                None,
                Some("inventory_missing: formal model requires pinned inventory.json; re-extract inventory before finish.".to_string()),
            ),
            Ok(inv) => (inv, None),
            Err(msg) => (None, Some(msg)),
        };
        let head_body = s(&st["head"]["body"]);
        let cards: Vec<(String, String, String, Vec<String>)> = list(&st["parts"])
            .into_iter()
            .filter(|p| ps::is_in(&s(&p["address"]), &own))
            .map(|p| {
                let addr = s(&p["address"]);
                let files = src_files_by_addr.get(&addr).cloned().unwrap_or_default();
                (addr, s(&p["facet"]), s(&p["body"]), files)
            })
            .collect();
        Ok(FormalInputs { head_body, cards, inv, inventory_fault })
    }

    fn formal_check(&mut self, model: &str, st: &Value) -> Result<Vec<CloseFault>> {
        let inputs = self.formal_check_inputs(model, st)?;
        let mut out: Vec<_> = super::formal::formal_faults_scoped(
            model, &inputs.head_body, &inputs.cards, inputs.inv.as_ref(),
        )
        .into_iter()
        .map(|(address, kinds, text)| CloseFault { address, kinds, text })
        .collect();
        if let Some(msg) = inputs.inventory_fault {
            out.push(CloseFault {
                address: model.to_string(),
                kinds: vec!["format"],
                text: format!("## 修正：[[{model}]]\n\n清单检查（模型 [[{model}]]）：\n- {msg}\n"),
            });
        }
        Ok(out)
    }

    /// Every number of the source lines the plan's parts name, and of the model's tables: what
    /// the evidence check reads an empirical card's numbers against.
    fn source_numbers(&mut self, model: &str, tables: Option<&Value>) -> Result<BTreeSet<String>> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        if let Some(tables) = tables {
            out.extend(super::tables::table_numbers(tables));
        }
        let plan = self.plan(model)?;
        for p in list(&plan["parts"]) {
            for r in list(&p["src"]) {
                let r = s(r);
                let Some(c) = SOURCE_REF.captures(&r) else { continue };
                let file = c[1].to_string();
                let from: usize = c[2].parse().unwrap_or(1);
                let to: usize = c.get(3).and_then(|t| t.as_str().parse().ok()).unwrap_or(from);
                let path = if ps::rooted(&file) { file } else { ps::join(&self.run_folder(), &file) };
                if let Ok(lines) = ps::read_lines(&path) {
                    let text = lines.iter().skip(from.saturating_sub(1)).take(to + 1 - from.min(to)).cloned().collect::<Vec<_>>().join("\n");
                    out.extend(super::tables::numbers(&text));
                }
            }
        }
        // The Model Card's estimand and the plan's interpretation are the architect's words, not
        // numbers to check; the brief and context pack are not a source either.
        Ok(out)
    }

    /// The evidence check of one empirical model (docs/empirical-models-proposal.md §8.2 step 6):
    /// number fidelity and the EM card rules of its own parts, as 修正 notes.
    fn evidence_check(&mut self, model: &str, st: &Value) -> Result<Vec<CloseFault>> {
        let heading = format!("实证检查（模型 [[{model}]]）");
        let keep = "不要增删其余内容，不要移动卡片。改完照常运行 CHECK。";
        Ok(self.evidence_groups(model, st)?.into_iter()
            .map(|(address, group)| group.render(address, &heading, keep))
            .collect())
    }

    fn evidence_groups(&mut self, model: &str, st: &Value) -> Result<Vec<(String, FaultGroup)>> {
        let own: Vec<String> = self.m(model)["ids"].as_object().map(|ids| ids.values().map(s).collect()).unwrap_or_default();
        let tables = self.review_tables_of(model)?;
        let source = self.source_numbers(model, tables.as_ref())?;
        let plan = self.plan(model)?;
        let design = super::empirical::designs(&plan).join(",");
        let check = zt_check::core::Check::new(zt_check::core::Limits::default(), false, "");
        let mut out = Vec::new();
        for part in list(&st["parts"]) {
            let address = s(&part["address"]);
            if !ps::is_in(&address, &own) {
                continue;
            }
            let facet = s(&part["facet"]);
            let body = s(&part["body"]);
            let mut group = FaultGroup::default();
            if let Some(planned) = list(&plan["parts"]).into_iter().find(|part| {
                part["cell"].is_object() && ps::eq(&self.id_address(model, &s(&part["id"])), &address)
            }) {
                let issue = if let Some(tables) = tables.as_ref().filter(|tables| tables["tables"].is_array()) {
                    let estimate = text::get_section(&body, "估计").unwrap_or_default();
                    super::empirical::table_evidence_issue(planned, tables, &estimate)
                } else {
                    Some(format!("无法读取表格证据 `{}`。请重新生成表格证据后核对估计。",
                        ps::join(&self.dir(model), "tables.json")))
                };
                if let Some(issue) = issue {
                    group.push("number_fidelity", issue);
                }
            }
            let wrong = super::empirical::unfaithful(&facet, &body, &source);
            if !wrong.is_empty() {
                group.push("number_fidelity", format!(
                    "数字核对：这张卡的数字 {} 不在它的原文行里，也不在本模型的原书表格里。每个数字都从原文或表格抄录；脚本写好的数字行原样保留。抄错的改对，原文没有的删去。",
                    wrong.join("、")
                ));
            }
            let entry = json!({
                "address": address, "type": "model", "category": "part", "facet": facet,
                "level": "empirical", "design": design, "title": "", "body": body,
            });
            for d in check.report(&[entry]).into_iter().filter(|d| d.rule.starts_with("EM")) {
                let kind = if d.blocking() { diagnostic_kind(&d) } else { "format" };
                let advisory = if d.blocking() { "" } else { "(advisory) " };
                group.push(kind, format!("卡片格式：{} {advisory}{}", d.rule, d.message));
            }
            if !group.lines.is_empty() {
                out.push((address, group));
            }
        }
        Ok(out)
    }

    const EMPIRICAL_REVIEW_PROMPT: &str = "按以上说明核对这一组卡，改正原文不支持的地方，把一行 JSON 写入结果文件，再回复同一行 JSON。";

    fn empirical_review_job(&self, assignment: &Value, prompt: &str) -> Value {
        let mut job = json!({
            "id": assignment["id"],
            "model": assignment["model"],
            "review_kind": "empirical",
            "output": assignment["output"],
            "addresses": assignment["addresses"],
            "allow": assignment["allow"],
            "files": [self.docs.review_empirical, ps::join(&self.dir(&s(&assignment["model"])), "setting.md"), assignment["file"]],
            "prompt": prompt,
        });
        if truthy(&assignment["post_close"]) {
            job["post_close"] = json!(true);
        }
        if !s(&assignment["source_stage"]).is_empty() {
            job["source_stage"] = assignment["source_stage"].clone();
        }
        job
    }

    /// Only a complete pending assignment at the current address covers a rereview obligation.
    fn pending_empirical_ids(&self, model: &str) -> HashSet<String> {
        let mut covered = HashSet::new();
        for packet in list(&self.state["pending_reviews"]) {
            if packet["review_kind"] != "empirical" || !ps::eq(&s(&packet["model"]), model)
                || !packet["changed"].is_boolean() || !truthy(&packet["round"])
                || ["id", "file", "output", "allow"].iter().any(|field| s(&packet[*field]).trim().is_empty())
            {
                continue;
            }
            let ids = strings(&packet["ids"]);
            let addresses = strings(&packet["addresses"]);
            if ids.len() != addresses.len() || ids.is_empty() || ids.len() > 12 {
                continue;
            }
            for (id, address) in ids.iter().zip(addresses) {
                if !address.is_empty() && ps::eq(&self.id_address(model, id), &address) {
                    covered.insert(ps::key(id));
                }
            }
        }
        covered
    }

    /// Independent evidence reviews of at most twelve cards, each with its own receipt.
    fn evidence_review_jobs(&mut self, model: &str) -> Result<Vec<Value>> {
        let plan = self.plan(model)?;
        let changed_ids: HashSet<String> = list(&self.state["rereview"])
            .into_iter()
            .filter_map(Value::as_str)
            .filter_map(rereview_entry_parts)
            .filter(|(head, _)| ps::eq(head, model))
            .map(|(_, id)| ps::key(id))
            .collect();
        let mut seen = HashSet::new();
        let mut parts = Vec::new();
        for p in self.effective_plan_parts(model, &plan) {
            if truthy(&p["take"]) {
                continue;
            }
            let id = p["id"].as_str().filter(|id| !id.trim().is_empty())
                .with_context(|| format!("{model}: empirical review part has no ID"))?;
            self.m(model)["ids"][id].as_str()
                .with_context(|| format!("{model}#{id}: missing empirical review address"))?;
            let address = self.resolve(&json!(id), model)
                .with_context(|| format!("{model}#{id}: unresolved empirical review address"))?;
            let has_location = address.split_once('/').is_some_and(|(tree, local)| !tree.is_empty() && !local.is_empty());
            if !has_location || address.chars().any(char::is_whitespace) || address.contains('#') {
                bail!("{model}#{id}: invalid empirical review address {address:?}");
            }
            if !seen.insert(ps::key(&address)) {
                bail!("{model}#{id}: duplicate empirical review address {address}");
            }
            if self.p.changed && !changed_ids.contains(&ps::key(id)) {
                continue;
            }
            parts.push(p);
        }
        let pending: Vec<Value> = list(&self.state["pending_reviews"])
            .into_iter()
            .filter(|p| p["review_kind"] == "empirical" && ps::eq(&s(&p["model"]), model))
            .cloned()
            .collect();
        let mut jobs = Vec::new();
        for packet in pending {
            let mut assigned = Vec::new();
            for id in strings(&packet["ids"]) {
                assigned.push(self.plan_part(model, &id)?
                    .with_context(|| format!("{model}: missing pending review part {id}"))?);
            }
            let group = packet["group"].as_u64().zip(packet["groups"].as_u64());
            let addresses = strings(&packet["addresses"]);
            self.resolve_job_addresses(model, &assigned, &addresses)?;
            let text = self.empirical_review_text(model, &plan, &assigned, &addresses, group)?;
            self.write_job_markdown(&packet, &text)?;
            jobs.push(self.empirical_review_job(&packet, Self::EMPIRICAL_REVIEW_PROMPT));
        }
        // A partial audit can accept one packet while another remains pending.
        let mut covered = self.pending_empirical_ids(model);
        if !self.p.changed {
            for packet in list(&self.m(model)["steps"]["review"]["empirical_packets"]) {
                if packet["changed"] != true {
                    covered.extend(strings(&packet["ids"]).into_iter().map(|id| ps::key(&id)));
                }
            }
        }
        parts.retain(|part| !covered.contains(&ps::key(&s(&part["id"]))));

        let close_queued = strings(&self.state["close_rereview"]);
        let total = parts.len().div_ceil(12);
        for (k, chunk) in parts.chunks(12).enumerate() {
            let ids: Vec<Value> = chunk.iter().map(|part| part["id"].clone()).collect();
            let is_post_close = self.p.changed && ids.iter().any(|id| {
                let key = format!("{model}#{}", s(id));
                ps::is_in(&key, &close_queued)
            });
            let addresses = ids.iter().map(|id| self.resolve(id, model)).collect::<Result<Vec<_>>>()?;
            let text = self.empirical_review_text(model, &plan, chunk, &addresses, Some((k as u64 + 1, total as u64)))?;
            let mut job = self.new_job(model, "e", ids, &text, Self::EMPIRICAL_REVIEW_PROMPT)?;
            let packet = self.state["pending_reviews"].as_array_mut().unwrap().last_mut().unwrap();
            packet["group"] = json!(k + 1);
            packet["groups"] = json!(total);
            if is_post_close {
                job["source_stage"] = json!("close");
                job["post_close"] = json!(true);
                packet["source_stage"] = json!("close");
                packet["post_close"] = json!(true);
            }
            jobs.push(job);
        }
        Ok(jobs)
    }

    fn empirical_review_text(
        &mut self, model: &str, plan: &Value, parts: &[Value], addresses: &[String], group: Option<(u64, u64)>,
    ) -> Result<String> {
        if parts.is_empty() || parts.len() != addresses.len() {
            bail!("{model}: incomplete empirical review assignment");
        }
        let (sources, appendix) = self.source_packet(parts, &Value::Null)?;
        let calls = addresses.iter().map(|at| ("get_card", json!({"at": at}))).collect::<Vec<_>>();
        let cards = self.reads(&calls)?;
        let mut text = match group {
            Some((number, total)) => format!("## 第 {number} 组，共 {total} 组\n\n"),
            None => String::new(),
        };
        text += concat!(
            "以本任务所附的当前正文为核对依据。卡片读回、标题更正和数字问题的处理以本任务为准。\n",
            "只修改 ALLOW 内有原文依据的正文或事实性标题。原表与脚本解析的单元格一致时，可更正显著性、方向、单位和不确定性类型等措辞。保留分面、链接和脚本数字行。\n",
            "将下列工具调用数组一次传给 HELPER（`zt-digest call - -Allow \"<ALLOW 文件路径>\"`）。只提交需要修改的字段，例如只改标题时省略 body。\n\n",
            "```json\n[{\"tool\":\"edit_card\",\"arguments\":{\"at\":\"<分卡地址>\",\"body\":\"<完整正文>\",\"title\":\"<更正后的标题>\"}}]\n```\n\n",
            "改过卡时，用 CHECK 对改过的地址进行 `zt-check --addresses` 核对，直至 `faults: 0`。\n",
            "数值不一致、无依据的数字、OCR 存疑、单元格有歧义、结构问题、缺卡、缺失原文或超出 ALLOW 的修复，均须计入 open（`open > 0`）。在 notes 写明卡地址、表号、行列和具体差异，供上游更正表格证据并重新生成相关估计。\n",
            "将一行 JSON 写入结果文件并回复同一行，其中 checked 是本次核对地址数，例如 `{\"checked\":1,\"fixed\":0,\"open\":0,\"notes\":\"\"}`。\n\n",
        );
        for ((address, card), source) in addresses.iter().zip(cards).zip(sources) {
            let body = card["body"].as_str().with_context(|| format!("{address}: live review card omitted its body"))?;
            text += &format!("## [[{address}]] {}（{}）\n\n{body}\n\n", s(&card["title"]), s(&card["facet"]));
            if source.is_empty() {
                text += "（规划没有给出原文行：按本任务附上的原书表格核对。）\n\n";
            } else {
                text += &format!("### 原文\n\n{source}\n");
            }
        }
        let mut context = plan.clone();
        let specifications: BTreeSet<_> = parts.iter()
            .flat_map(|part| [s(&part["specification"]), s(&part["base"])])
            .filter(|id| !id.is_empty()).collect();
        let mut context_parts = parts.to_vec();
        for part in list(&plan["parts"]) {
            let id = s(&part["id"]);
            if specifications.contains(&id) && !parts.iter().any(|picked| picked["id"] == id) {
                context_parts.push(part.clone());
                let at = self.resolve(&part["id"], model)?;
                text += &format!("### 只读规格 [[{at}]] {}\n\n", s(&part["title"]));
                if truthy(&part["equation"]) {
                    text += &format!("$$ {} $$\n\n", s(&part["equation"]));
                }
                for (field, label) in [("spec", "规格范围"), ("terms", "估计项"), ("change", "相对基准的改动")] {
                    if truthy(&part[field]) {
                        text += &format!("- {label}：{}\n", s(&part[field]));
                    }
                }
                text += "\n";
            }
        }
        context["parts"] = json!(context_parts);
        let tables = self.review_tables_of(model)?;
        text += &super::empirical::setting_text(&context, model, &|id| self.resolve(&json!(id), model), tables.as_ref())?;
        text += &appendix;
        let staging = self.run_folder();
        let locator_tables = match tables {
            Some(tables) => Some(tables),
            None if !staging.is_empty() && std::path::Path::new(&staging).join("sections").is_dir() => {
                let index = book_table_index(std::path::Path::new(&staging))?;
                Some(model_table_view(&index, model, &[]))
            }
            None => None,
        };
        text += &empirical_section_locator(&staging, locator_tables.as_ref());
        Ok(text)
    }

    fn next_seq(&mut self) -> String {
        let n = ps::int(&self.state["seq"]).unwrap_or(0) + 1;
        self.state["seq"] = json!(n);
        ps::d2(n)
    }

    /// `$m.ids[$id]` as text.
    fn id_address(&self, model: &str, id: &str) -> String {
        s(&self.m(model)["ids"][id])
    }

    // --- Locations ------------------------------------------------------------------------------


    fn tree_addresses(&mut self, address: &str) -> Result<HashSet<String>> {
        let tree = address.split('/').next().unwrap_or_default();
        let answer = self.reads(&[("get_tree", json!({ "tree": tree }))])?;
        tree_card_addresses(answer.first().unwrap_or(&Value::Null))
            .with_context(|| format!("read addresses of tree {tree}"))
    }

    fn has_successors(address: &str, set: &HashSet<String>) -> Result<bool> {
        let next = address.rsplit_once(['/', '|']).and_then(|(parent, slot)| {
            let slot = slot.parse::<u64>().ok()?.checked_add(1)?;
            let separator = if address[parent.len()..].starts_with('/') { '/' } else { '|' };
            Some(format!("{parent}{separator}{slot}"))
        });
        let child = format!("{address}|");
        Ok(next.is_some_and(|next| set.contains(&next)) || set.iter().any(|a| a.starts_with(&child)))
    }

    /// The batch checks the anchor's identity at its address before writing the part.
    /// insert_card takes a literal `before`; only move_card accepts `after` in a batch.
    fn create_part_call(&mut self, mut fields: Value, relation: &str, anchor: &str) -> Result<Value> {
        if anchor.is_empty() {
            bail!("model part placement has no anchor");
        }
        let mut anchor_guard = Value::Null;
        let before = match relation {
            "before" => Some(anchor.to_string()),
            "after" => {
                let card = self.card(&json!(anchor))?;
                if card["address"].as_str() != Some(anchor) {
                    bail!("could not read placement anchor {anchor}");
                }
                let card_id = card["card_id"].as_str().filter(|id| !id.is_empty())
                    .context("placement anchor has no Card id")?;
                anchor_guard = json!({
                    "tool": "edit_card",
                    "arguments": {
                        "at": anchor, "card_id": card_id,
                        "base_fingerprint": calls::authored_fingerprint(&card),
                    },
                });
                match card.get("direct") {
                    Some(Value::Null) => None,
                    Some(next) => Some(next["address"].as_str().filter(|a| !a.is_empty())
                        .context("invalid Direct successor in get_card")?.to_string()),
                    None => bail!("get_card omitted the Direct successor of {anchor}"),
                }
            }
            "side_of" => None,
            _ => bail!("unknown model part placement {relation}"),
        };
        let mut call = if let Some(before) = before {
            fields["before"] = json!(before);
            json!({"tool": "insert_card", "arguments": fields})
        } else {
            fields["at"] = json!(anchor);
            fields["kind"] = json!(if relation == "side_of" { "side" } else { "direct" });
            json!({"tool": "create_successor", "arguments": fields})
        };
        if !anchor_guard.is_null() {
            call["anchor_guard"] = anchor_guard;
        }
        Ok(call)
    }

    fn build_address(&self, model: &str, original: &str) -> String {
        if self.m(model)["building"] == true {
            if let Some(address) = self.m(model)["build_renames"][original].as_str() {
                return address.to_string();
            }
        }
        original.to_string()
    }

    fn part_op_key(&self, model: &str, plan_hash: &str, kind: &str, id: &str) -> String {
        let scope = self.run_folder();
        let scope = if scope.is_empty() { &self.p.work } else { &scope };
        format!(
            "model-{}/{}/1/{}/{}",
            crate::canon::sha256_hex(norm_fs_key(scope).as_bytes()),
            crate::canon::sha256_hex(model.to_ascii_lowercase().as_bytes()),
            kind,
            crate::canon::hash_value(&json!([plan_hash, id])),
        )
    }

    /// The exact request is saved before it can reach the archive. Replaying it by key returns
    /// the receipt for a committed write, even if the original reply never reached the compiler.
    fn write_part_op(&mut self, model: &str, key: &str, id: &str, call: Value) -> Result<String> {
        if self.m(model)["ops"][key].is_null() {
            let m = self.m_mut(model);
            if m["ids"][id].is_null() {
                m["ids"][id] = Value::Null;
            }
            m["ops"][key] = json!({"part_id": id, "call": call});
            self.save_state()?;
        }
        self.finish_part_op(model, key)
    }

    fn finish_part_op(&mut self, model: &str, key: &str) -> Result<String> {
        let op = self.m(model)["ops"][key].clone();
        let id = op["part_id"].as_str().context("part operation has no planned ID")?;
        if op["complete"] == true {
            if self.preexisting_part_op(model, key) {
                let card_id = op["card_id"].as_str().context("completed part operation lacks a Card id")?;
                return self.receipt_card_address(model, card_id);
            }
            return self.m(model)["ids"][id].as_str().or_else(|| op["address"].as_str())
                .map(str::to_owned).context("completed part operation lacks an address");
        }
        let receipt = self.part_op_receipt(model, key, &op)?;
        let card_id = receipt["card_id"].as_str().filter(|id| !id.is_empty())
            .context("part operation receipt has no Card id")?;
        let address = receipt["address"].as_str().filter(|at| !at.is_empty())
            .context("part operation receipt has no address")?;
        let all_moves = receipt_moves(&receipt).context(MergeLedgerFailure)?;
        self.record_part_moves(key, &all_moves, receipt["archive_revision"].as_u64())
            .context(MergeLedgerFailure)?;
        self.update_moved(&json!(all_moves));
        let address = if self.preexisting_part_op(model, key) {
            self.receipt_card_address(model, card_id)?
        } else {
            address.to_string()
        };
        let m = self.m_mut(model);
        m["ids"][id] = json!(address);
        m["ops"][key]["card_id"] = json!(card_id);
        m["ops"][key]["address"] = json!(address);
        m["ops"][key]["complete"] = json!(true);
        self.save_state()?;
        Ok(address)
    }

    fn preexisting_part_op(&self, model: &str, key: &str) -> bool {
        self.preexisting_ops.contains(&(model.to_lowercase(), key.to_string()))
    }

    fn part_op_receipt(&mut self, model: &str, key: &str, op: &Value) -> Result<Value> {
        if !op["receipt"].is_null() {
            return Ok(op["receipt"].clone());
        }
        let requests = part_op_requests(key, op)?;
        // Replayed guard edits assert the old anchor, which may legitimately have changed
        // since placement. Use the saved placement receipt and verify its Card by identity.
        let replay = self.saved_part_replay(model, key, op)?;
        let receipt = if let Some(receipt) = replay {
            receipt
        } else if requests.len() == 1 && requests[0].1["tool"] == "delete_card" {
            let args = &requests[0].1["arguments"];
            let from = args["at"].as_str().context("merge is missing the source address")?;
            let into = args["into"].as_str().context("merge is missing the target address")?;
            self.invalidate_model_reads();
            self.receipt_addresses = CiMap::new();
            calls::invoke_identified_single_delete(
                self.zt()?, key, from, into, op["source_id"].as_str(), op["target_id"].as_str(),
            )?
        } else {
            self.invalidate_model_reads();
            if matches!(op["call"]["tool"].as_str(), Some("move_card" | "insert_card")) {
                self.receipt_addresses = CiMap::new();
            }
            let rows = calls::invoke_identified_keys(self.zt()?, &requests)?;
            rows.last().filter(|r| r["op_key"].as_str() == Some(key) && r["result"].is_object())
                .context("part write returned no matching operation receipt")?["result"].clone()
        };
        self.m_mut(model)["ops"][key]["receipt"] = receipt.clone();
        self.save_state()?;
        Ok(receipt)
    }

    fn apply_part_batch(&mut self, items: &[Value], preview: bool) -> Result<Vec<(bool, Value)>> {
        let mut request = json!({"items": items});
        if preview {
            request["preview"] = json!(true);
        } else {
            self.invalidate_model_reads();
        }
        #[cfg(test)]
        let reply = if let Some(call) = self.archive_call.as_mut() {
            call("apply_batch", request)?
        } else {
            let raw = self.zt()?.request("apply_batch", request)?;
            calls::identified_batch_reply(raw, "invalid model batch reply")?
        };
        #[cfg(not(test))]
        let reply = {
            let raw = self.zt()?.request("apply_batch", request)?;
            calls::identified_batch_reply(raw, "invalid model batch reply")?
        };
        for row in list(&reply["refusals"]) {
            let refusal = &row["refusal"];
            if crate::lockcheck::is_planning_stop(refusal) {
                return Err(crate::lockcheck::Stopped(refusal.clone()).into());
            }
        }
        if (preview && (reply["preview"] != true || reply["applied"] != false || reply["complete"] != true))
            || (!preview && (reply["preview"] == true || reply["applied"] == false))
        {
            bail!("part batch refused: {}", util::compact(&reply["refusals"]));
        }
        let rows = reply["results"].as_array().filter(|rows| rows.len() == items.len())
            .context("part batch returned a different number of results")?;
        rows.iter().zip(items).map(|(row, item)| {
            if row["op_key"] != item["op_key"] || row["client_ref"] != item["client_ref"] || !row["result"].is_object() {
                bail!("part batch returned a mismatched result for {}", s(&item["op_key"]));
            }
            let replayed = row["replayed"].as_bool().context("part batch result lacks a replay flag")?;
            Ok((replayed, row["result"].clone()))
        }).collect()
    }

    fn preview_batch_replay(&mut self, items: &[Value]) -> Result<Vec<Option<Value>>> {
        Ok(self.apply_part_batch(items, true)?.into_iter()
            .map(|(replayed, result)| replayed.then_some(result)).collect())
    }

    fn saved_part_replay(&mut self, model: &str, key: &str, op: &Value) -> Result<Option<Value>> {
        if !op["receipt"].is_null() {
            return Ok(Some(op["receipt"].clone()));
        }
        if !self.preexisting_part_op(model, key) {
            return Ok(None);
        }
        let items: Vec<Value> = part_op_requests(key, op)?.into_iter().enumerate().map(|(i, (op_key, call))| {
            json!({"op_key": op_key, "client_ref": i.to_string(), "tool": call["tool"], "arguments": call["arguments"]})
        }).collect();
        Ok(self.preview_batch_replay(&items)?.pop().flatten())
    }

    fn finish_merge_receipt(&mut self, model: &str, key: &str, op: &Value, receipt: &Value) -> Result<()> {
        let all_moves = merge_receipt_moves(op, receipt).context(MergeLedgerFailure)?;
        self.record_part_moves(key, &all_moves, receipt["archive_revision"].as_u64())
            .context(MergeLedgerFailure)?;
        let target_id = op["target_id"].as_str().context("merge is missing the target Card id")?;
        if self.preexisting_part_op(model, key) {
            self.receipt_card_address(model, target_id)?;
        }
        self.update_moved(&json!(all_moves));
        let op = &mut self.m_mut(model)["ops"][key];
        op["receipt"] = receipt.clone();
        op["complete"] = json!(true);
        self.save_state()
    }

    fn record_part_moves(
        &mut self, key: &str, all_moves: &BTreeMap<String, String>, commit_revision: Option<u64>,
    ) -> Result<()> {
        let staging = self.run_folder();
        if !staging.is_empty() && !all_moves.is_empty() {
            // Keep existing archive keys replayable. Their full length exceeds the ledger's
            // 200-byte limit, so name the relocation by a stable hash of the archive key.
            let op_key = format!("model-{}", crate::canon::sha256_hex(key.as_bytes()));
            crate::ledger::record_moves_with_op_revision(
                &staging, self.zt()?, all_moves, Some(&op_key), commit_revision,
            )?;
        }
        Ok(())
    }

    fn receipt_card_address(&mut self, model: &str, card_id: &str) -> Result<String> {
        let tree = if model.contains('~') {
            model.split(['#', '/']).next().unwrap_or_default()
        } else {
            model.split('/').next().unwrap_or_default()
        };
        if !self.receipt_addresses.contains(tree) {
            let result = self.archive_read("export_titles", json!({"tree": tree, "workspace": "agent"}))?;
            let titles = result["titles"].as_array().context("export_titles omitted titles")?;
            let mut addresses = ReceiptAddresses { by_id: HashMap::new(), missing_card_ids: false };
            for row in titles {
                let Some(id) = row["card_id"].as_str().filter(|id| !id.is_empty()) else {
                    addresses.missing_card_ids = true;
                    continue;
                };
                let at = row["address"].as_str().filter(|at| !at.is_empty()).context("export_titles omitted address")?;
                addresses.by_id.insert(id.to_string(), at.to_string());
            }
            self.receipt_addresses.insert(tree, addresses);
        }
        let addresses = self.receipt_addresses.get(tree).expect("loaded receipt addresses");
        if let Some(address) = addresses.by_id.get(card_id) {
            return Ok(address.clone());
        }
        if !addresses.missing_card_ids {
            bail!("no live filing coordinate for Card {card_id} in the tree of {model}");
        }
        let card = self.archive_read("list_coordinates", json!({"card_id": card_id}))?;
        filing_address_for_id(&card, card_id, tree)
            .map(str::to_owned)
            .with_context(|| format!("no live filing coordinate for Card {card_id} in the tree of {model}"))
    }

    // --- plans ----------------------------------------------------------------------------------

    /// `Resolve-Ref`: a plan id, `<other model>#<id>`, or an address.
    fn resolve(&self, r: &Value, model: &str) -> Result<String> {
        let r = s(r);
        if let Some(c) = OTHER_REF.captures(&r) {
            let other = &self.state["models"][&c[1]];
            if truthy(other) && other["ids"].as_object().is_some_and(|ids| ids.contains_key(&c[2])) {
                return Ok(s(&other["ids"][&c[2]]));
            }
            // A planned model takes precedence over a native Card Handle with the same spelling.
            if self.state["models"].get(&c[1]).is_none()
                && CONNECTION_HANDLE.captures(&r).is_some_and(|handle| {
                    handle[1].parse::<i64>().is_ok() && handle[2].parse::<i64>().is_ok()
                })
                && !RESERVED_CONNECTION_PREFIX.is_match(&r)
            {
                return Ok(r);
            }
            bail!("reference {r}: model {} has no part {} yet", &c[1], &c[2]);
        }
        let m = self.m(model);
        if m["ids"].as_object().is_some_and(|ids| ids.contains_key(&r)) {
            let value = s(&m["ids"][&r]);
            // a take of a part that another model of the batch planned
            if value.contains('#') {
                return self.resolve(&Value::String(value), model);
            }
            return Ok(value);
        }
        Ok(r)
    }

    fn unit(&mut self, address: &str) -> bool {
        if let Some(known) = self.unit_cache.get(address) {
            return *known;
        }
        let card = self.card(&json!(address)).unwrap_or(Value::Null);
        let is = truthy(&card)
            && ps::eq(&s(&card["type"]), "model")
            && !truthy(&card["facet"])
            && ps::is_in(&s(&card["form"]), &UNIT_FORMS);
        self.unit_cache.insert(address.to_string(), is);
        is
    }

    /// `Get-FigureLine`: the Markdown of a book figure by its label, from figures.json.
    fn figure_line(&mut self, label: &str) -> Result<Value> {
        if self.figures.is_none() {
            let mut lines = CiMap::new();
            // Without -Staging (the architect's validate), the nearest folder above -Work that holds figures.json.
            let mut file = if self.p.staging.is_empty() { String::new() } else { ps::join(&self.p.staging, "figures.json") };
            if self.p.staging.is_empty() {
                let mut dir = ps::parent(&self.p.work);
                while !dir.is_empty() && !ps::exists(&ps::join(&dir, "figures.json")) {
                    dir = ps::parent(&dir);
                }
                if !dir.is_empty() {
                    file = ps::join(&dir, "figures.json");
                }
            }
            if !file.is_empty() && ps::exists(&file) {
                let figures = util::read_json(&file)?;
                for figure in each(&figures["figures"]) {
                    for l in pipe(&figure["labels"]) {
                        if !lines.contains(&s(l)) {
                            lines.insert(&s(l), figure["line"].clone());
                        }
                    }
                }
            }
            self.figures = Some(lines);
        }
        let key = FIGURE_PREFIX.replace(label, "").trim().to_string();
        Ok(self.figures.as_ref().and_then(|f| f.get(&key)).cloned().unwrap_or(Value::Null))
    }

    /// `Test-Plan`: one fault per line; none for a plan the apply step can build.
    fn test_plan(&mut self, plan: &Value, structure: &Value, model: &str) -> Result<Vec<String>> {
        let mut faults = division_faults(plan);
        if !ps::eq(&s(&plan["model"]), model) || plan["model"].is_null() {
            faults.push(format!("plan.model is '{}', expected '{model}'", s(&plan["model"])));
        }
        if ps::eq(&s(&plan["status"]), "skip") && !plan["status"].is_null() {
            return Ok(faults);
        }
        let level = s(&plan["level"]);
        let formal = ps::eq(&level, "formal") && !plan["level"].is_null();
        let is_math_unit = is_math_unit_structure(structure);
        let formal_model = super::formal::is_formal_model(plan, is_math_unit);
        let concept = ps::eq(&level, "concept") && !plan["level"].is_null();
        let empirical = ps::eq(&level, "empirical") && !plan["level"].is_null();
        if !formal && !concept && !empirical {
            faults.push("level must be concept, formal or empirical".into());
        }
        // The Model Card job and a concept model's setting.md carry nothing else about the model.
        if s(&plan["card"]).trim().is_empty() {
            faults.push("card is missing: what the Model Card must say (the question, the summary, the outside links to keep)".into());
        }
        let parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
        let mut ids: CiMap<usize> = CiMap::new();
        let members: HashSet<String> = list(&structure["parts"]).iter().map(|p| s(&p["address"])).collect();
        for (i, p) in parts.iter().enumerate() {
            let index = i + 1;
            if !truthy(&p["id"]) {
                faults.push(format!("part {index} has no id"));
                continue;
            }
            let id = s(&p["id"]);
            if ids.contains(&id) {
                faults.push(format!("id {id} is used twice"));
            }
            ids.insert(&id, index);
            for label in pipe(&p["figure"]).into_iter().filter(|l| truthy(l)) {
                if !truthy(&self.figure_line(&s(label))?) {
                    faults.push(format!(
                        "part {id}: figure '{}' is not a book figure ZET holds (figures.json lists them); draw it with a chart instead",
                        s(label)
                    ));
                }
            }
            if ["existing", "take", "move"].iter().filter(|k| truthy(&p[**k])).count() > 1 {
                faults.push(format!("{id}: give only one of existing, take, move"));
            }
            // atkinson2015lectures (2026-11-01): a take of another model's Model Card itself maps the id to no
            // part, and model-finish refused the model ("mapped but belongs to no model") after the whole build.
            if truthy(&p["take"]) && !s(&p["take"]).contains('#') {
                let card = self.card(&p["take"]).unwrap_or(Value::Null);
                if whole_model_take(&card) && !self.unit(&s(&p["take"])) {
                    faults.push(format!(
                        "take {id} ({}): that is a Model Card, not a part; take the one part this model uses (its address, or <model>#<id>), or drop the take and refer to the model with a Link in prose",
                        s(&p["take"])
                    ));
                }
            }
            let line = line_of(p);
            if !ps::is_in(&line, &["main", "side", "off", "shared"]) {
                faults.push(format!("{id}: line must be main, side, or off"));
            }
            if ps::eq(&line, "side") && !formal_model && !truthy(&p["of"]) {
                faults.push(format!("{id}: a side part needs of (the part it belongs beside)"));
            }
            if ref_of(p) == "new" {
                if !truthy(&p["facet"]) {
                    faults.push(format!("{id}: a new part needs a facet"));
                } else if ps::len16(&s(&p["facet"])) > 32 {
                    faults.push(format!("{id}: facet is longer than 32 characters"));
                }
                if !truthy(&p["title"]) {
                    faults.push(format!("{id}: a new part needs a title"));
                }
                if !truthy(&p["spec"]) && !derives(p) && !(formal_model && super::formal::role(p) == Some(zt_check::formal::FormalRole::Notation)) {
                    faults.push(format!("{id}: a new part needs spec (what it must state)"));
                }
            }
            if derives(p) {
                if concept {
                    faults.push(format!("{id}: a concept model has no Derivation parts"));
                }
                if !formal_model && !ps::eq(&line, "main") {
                    faults.push(format!("{id}: a Derivation part stands on the main line"));
                }
                if truthy(&p["facet"]) && !ps::starts_with(&s(&p["facet"]), "推导") {
                    faults.push(format!("{id}: a Derivation part's facet starts with 推导"));
                }
                if !truthy(&p["to"]) {
                    faults.push(format!("{id}: a Derivation part needs to (its result equation)"));
                } else if !has_math_expr(&s(&p["to"])) {
                    faults.push(format!(
                        "{id}: to '{}' must state the result equation in math (e.g. $$...$$), not only a reference label",
                        s(&p["to"])
                    ));
                }
                if truthy(&p["steps"]) && ps::gt(&p["steps"], self.part_steps()) {
                    faults.push(format!(
                        "{id}: {} steps is over MaxSteps {}; make it a chain of Derivation parts",
                        s(&p["steps"]),
                        self.part_steps()
                    ));
                }
            }
            if truthy(&p["existing"]) && !members.contains(&self.build_address(model, &s(&p["existing"]))) {
                faults.push(format!("{id}: existing {} is not a part of this model", s(&p["existing"])));
            }
        }
        let main: Vec<&Value> = parts.iter().filter(|p| ps::eq(&line_of(p), "main")).collect();
        for k in 0..main.len() {
            let p = main[k];
            if derives(p) && !truthy(&p["from"]) && list(&p["rests"]).is_empty() && !(k > 0 && derives(main[k - 1])) {
                faults.push(format!("{}: the first Derivation part of a chain needs from or rests (its starting point)", s(&p["id"])));
            }
        }
        if formal {
            if main.is_empty() {
                faults.push("a formal model needs a main line".into());
            } else if !SETTING_OR_PREMISES.is_match(&s(&main[0]["facet"])) && !truthy(&main[0]["existing"]) {
                faults.push("the first main-line part is the setting (facet 设定; a mathematical unit: 前提)".into());
            }
            let borrows_or_takes_notation = formal_model
                && parts.iter().any(|p| {
                    truthy(&p["borrows_notation"])
                        || (truthy(&p["take"]) && super::formal::role(p) == Some(zt_check::formal::FormalRole::Notation))
                });
            if list(&plan["symbols"]).is_empty() && !borrows_or_takes_notation {
                faults.push("a formal model needs symbols (the setting's symbol table)".into());
            }
            if list(&plan["terms"]).is_empty() && !borrows_or_takes_notation {
                faults.push("a formal model needs terms (the setting's term table)".into());
            }
        }
        if concept && parts.iter().filter(|p| !truthy(&p["take"])).count() > 4 {
            faults.push("a concept model has at most four parts".into());
        }
        // premises: earlier in the build order, and members
        let mut position: CiMap<usize> = CiMap::new();
        for (k, p) in main.iter().enumerate() {
            if p["id"].is_null() {
                bail!("Index operation failed; the array index evaluated to null.");
            }
            position.insert(&s(&p["id"]), k);
        }
        for p in &parts {
            let id = s(&p["id"]);
            if truthy(&p["of"]) && !ids.contains(&s(&p["of"])) && !members.contains(&s(&p["of"])) {
                faults.push(format!("{id}: of '{}' is not a part of this plan", s(&p["of"])));
            }
            for r in list(&p["rests"]) {
                let reference = s(&ps::at(&pipe(r), 0));
                if reference.is_empty() {
                    continue;
                }
                if ids.contains(&reference) {
                    if let (Some(at), Some(of)) = (position.get(&reference), position.get(&id))
                        && at >= of
                    {
                        faults.push(format!("forward: {id} rests on {reference}, which comes later in the build order"));
                    }
                } else if reference.contains('#') {
                    // R233: the reference is a producer dependency, not a source-order preference.
                    // It resolves after `model-deps` registers the producer and its checked part;
                    // an earlier batch's model is as valid as one planned in this batch.
                    if self.resolve(&Value::String(reference.clone()), model).is_err() {
                        faults.push(format!(
                            "{id}: {reference} names no checked part; register the producer dependency with model-deps before fill"
                        ));
                    }
                } else if !members.contains(&reference) && !ps::eq(&reference, model) && !self.unit(&reference) {
                    faults.push(format!(
                        "closure: {id} rests on {reference}, which is outside the model; take it in (an import), move it in, or write a variant that specializes it; restate it only when it is no part of a model"
                    ));
                }
            }
        }
        // every filed part is accounted for, and kept main-line parts keep their order
        let mut listed: HashSet<String> = HashSet::new();
        for p in &parts {
            if truthy(&p["existing"]) {
                listed.insert(self.build_address(model, &s(&p["existing"])));
            }
        }
        for m in list(&plan["merge"]) {
            if truthy(&m["from"]) {
                listed.insert(self.build_address(model, &s(&m["from"])));
            }
        }
        // An interrupted build that already wrote `plan_hash` and allocated own new part(s)
        // in `self.m(model)["ids"]` must accept those checkpointed allocations on retry of the exact same plan.
        let own_plan_path = ps::join(&self.dir(model), "plan.json");
        if ps::exists(&own_plan_path)
            && let Ok(cur_bytes) = std::fs::read(&own_plan_path)
            && crate::canon::sha256_hex(&cur_bytes) == s(&self.m(model)["plan_hash"])
            && let Some(ids_obj) = self.m(model)["ids"].as_object()
        {
            let own_prefix = format!("{}|", model.to_lowercase());
            for v in ids_obj.values() {
                let addr = s(v);
                if addr.to_lowercase().starts_with(&own_prefix) {
                    listed.insert(addr);
                }
            }
        }
        for p in pipe(&structure["parts"]).into_iter().filter(|p| !ps::is_false(&p["filed"])) {
            if !listed.contains(&s(&p["address"])) {
                faults.push(format!(
                    "existing part {} ({}) is not in the plan: list it with existing, or merge it",
                    s(&p["address"]),
                    s(&p["facet"])
                ));
            }
        }
        let current_main: Vec<String> =
            pipe(&structure["build"]["order"]).into_iter().filter(|o| ps::eq(&s(&o["line"]), "main")).map(|o| s(&o["address"])).collect();
        let kept_main: Vec<String> = main.iter().filter(|p| truthy(&p["existing"]))
            .map(|p| self.build_address(model, &s(&p["existing"]))).collect();
        let in_order: Vec<String> = current_main.iter().filter(|a| ps::is_in(a, &kept_main)).cloned().collect();
        if !ps::eq(&in_order.join(","), &kept_main.join(",")) {
            faults.push(format!("kept main-line parts must stay in their order: {}", in_order.join(", ")));
        }
        if lacks_main_line(structure, &current_main, &main) {
            faults.push("the model has parts but no main line: list the part that should become the setting as existing, line main".into());
        }
        // §3.7: the architect designs the explanations of every chain of Derivation parts, so a
        // missing design is a plan fault and never a gap the writer fills alone.
        faults.extend(Self::plan_explain_faults(plan));
        faults.extend(plan_math_faults(plan));
        for m in list(&plan["merge"]) {
            if !ids.contains(&s(&m["into"])) && !members.contains(&s(&m["into"])) {
                faults.push(format!("merge into '{}' is not a part", s(&m["into"])));
            }
        }
        if !list(&plan["merge"]).is_empty() {
            let tree = self.tree_addresses(model)?;
            let mut merge_plan = plan.clone();
            if let Some(merges) = merge_plan["merge"].as_array_mut() {
                let plan_hash = s(&self.m(model)["plan_hash"]);
                merges.retain_mut(|merge| {
                    let original = s(&merge["from"]);
                    let key = self.part_op_key(model, &plan_hash, "merge-cleanup", &original);
                    if self.m(model)["building"] == true && !self.m(model)["ops"][&key].is_null() {
                        return false;
                    }
                    merge["from"] = json!(self.build_address(model, &original));
                    true
                });
            }
            faults.extend(Self::merge_faults(&merge_plan, &tree)?);
        }
        faults.extend(Self::take_faults(plan));
        // Level 3: the empirical plan schema (docs/empirical-models-proposal.md §8.3).
        if empirical {
            let tables = self.tables_of(model);
            faults.extend(super::empirical::plan_faults(plan, tables.as_ref()));
        }
        // Level 2 formal economic model: strict role, placement, justification, and inventory gates (docs/formal-models-proposal.md §8).
        if formal_model {
            let folder = self.run_folder();
            let staging = (!folder.is_empty()).then_some(folder.as_str());
            match self.inventory_result(model) {
                Ok(Some(inv)) => {
                    faults.extend(super::formal::plan_faults(plan, Some(&inv), staging));
                }
                Ok(None) => {
                    if self.inventory_required_for(model, staging) {
                        faults.push("inventory_missing: formal model requires pinned inventory.json beside brief.md; run brief extraction before validate".into());
                    }
                    faults.extend(super::formal::plan_faults(plan, None, staging));
                }
                Err(msg) => {
                    faults.push(msg);
                    faults.extend(super::formal::plan_faults(plan, None, staging));
                }
            }
        }
        Ok(faults)
    }

    /// #197: the takes no part of the plan uses. A taken part joins the model only through a rests-on
    /// Link (or as the part a side part is `of`), so a take nothing names stays outside the build order and
    /// `model-finish` refuses the model ("mapped but belongs to no model").
    fn take_faults(plan: &Value) -> Vec<String> {
        let parts = list(&plan["parts"]);
        let mut used: HashSet<String> = HashSet::new();
        for p in &parts {
            for r in list(&p["rests"]) {
                used.insert(s(&ps::at(&pipe(r), 0)));
            }
            for field in ["of", "after", "criterion", "calibration", "borrows_notation"] {
                if truthy(&p[field]) {
                    used.insert(s(&p[field]));
                }
            }
            for a in pipe(&p["assumptions"]) {
                let aid = s(a);
                if !aid.is_empty() {
                    used.insert(aid);
                }
            }
        }
        let mut faults: Vec<String> = parts
            .iter()
            .filter(|p| truthy(&p["take"]) && !used.contains(&s(&p["id"])))
            .map(|p| {
                format!(
                    "take {} ({}): no part rests on it; a taken part joins the model only through rests, so name it in the rests of the part that uses it, or drop the take and refer to it with a Link in prose",
                    s(&p["id"]),
                    s(&p["take"])
                )
            })
            .collect();
        // autor2004will: `5#S` named the model by a number; the build then failed. The model before `#` is its
        // Model Card's address (`<key>/<location>#<id>`).
        for p in parts.iter().filter(|p| truthy(&p["take"])) {
            let take = s(&p["take"]);
            if let Some((model, _)) = take.split_once('#')
                && !model.contains('/')
            {
                faults.push(format!(
                    "take {} ({take}): `{model}` is no Model Card address; write the other model's address before #, as in <key>/5|a#S",
                    s(&p["id"])
                ));
            }
        }
        faults
    }

    /// #197: the merges the build cannot carry out. `apply` deletes a merged part only when it has no
    /// successor (a delete takes its successors with it); any other merge leaves the part in the model
    /// without a plan id, and `model-finish` refuses the model at the end of the batch.
    fn merge_faults(plan: &Value, tree: &HashSet<String>) -> Result<Vec<String>> {
        let mut faults = Vec::new();
        for m in list(&plan["merge"]) {
            let from = s(&m["from"]);
            if !tree.contains(&from) {
                faults.push(format!("merge from {from}: the source is missing from the tree"));
            } else if Self::has_successors(&from, tree)? {
                faults.push(format!(
                    "merge from {from}: it has successors, so it cannot be deleted; list it with existing (refill: true to rewrite it) instead"
                ));
            }
        }
        Ok(faults)
    }

    /// `Get-PlanPart`: a part of the model's plan.json, or a part a split added.
    fn plan_part(&mut self, model: &str, id: &str) -> Result<Option<Value>> {
        let path = ps::join(&self.dir(model), "plan.json");
        if !self.plans.contains_key(&path) {
            let plan = util::read_json(&path)?;
            self.plans.insert(path.clone(), plan);
        }
        if let Some(p) = list(&self.plans[&path]["parts"]).into_iter().find(|p| !p["id"].is_null() && ps::eq(&s(&p["id"]), id)) {
            return Ok(Some(p.clone()));
        }
        // a part a split added: it continues its origin
        let added = &self.m(model)["added"];
        if truthy(added) && !added[id].is_null() {
            return Ok(Some(added[id].clone()));
        }
        Ok(None)
    }

    // --- skeleton bodies ------------------------------------------------------------------------

    /// `Format-Link`: `<word> [[target]]：why。`
    fn link(&self, r: &Value, model: &str, default: &str) -> Result<String> {
        let items = pipe(r);
        let target = self.resolve(&ps::at(&items, 0), model)?;
        let why = if items.len() > 1 { s(items[1]) } else { String::new() };
        let kind = if items.len() > 2 && truthy(items[2]) { s(items[2]) } else { default.to_string() };
        let word = text::link_word(&kind);
        let why = if why.is_empty() { String::new() } else { format!("：{}", why.trim_end_matches('。')) };
        Ok(format!("{word} [[{target}]]{why}。"))
    }

    /// Plan id -> (k, n, tos): every maximal contiguous run of Derivation parts on the plan's
    /// main line (math units) or any Side branch (Level 2 formal models, breaking at non-Derivation steps like `论证`).
    fn plan_chains(plan: &Value) -> CiMap<(usize, usize, Vec<String>)> {
        super::formal::plan_chains(plan)
    }

    /// §3.7 & P2b-2: every maximal contiguous Derivation chain (main line or Side branch),
    /// each as its plan ids in build order.
    fn plan_derivation_chains(plan: &Value) -> Vec<Vec<String>> {
        super::formal::plan_derivation_chains(plan)
    }

    /// §3.7: the architect's `explain` design of every chain of Derivation parts — the chain's route,
    /// and each part's shows, notes and meaning. The batch's explain job writes 思路/说明/解读 from this
    /// entry, so a chain without one, or an incomplete one, is a plan fault (the writer must not invent
    /// the design alone).
    fn plan_explain_faults(plan: &Value) -> Vec<String> {
        let mut faults = Vec::new();
        let chains = Self::plan_derivation_chains(plan);
        let entries: Vec<Value> = list(&plan["explain"]).into_iter().cloned().collect();
        for chain in &chains {
            let named = chain.join(",");
            let Some(entry) = entries.iter().find(|e| pipe(&e["chain"]).into_iter().map(s).collect::<Vec<_>>() == *chain) else {
                faults.push(format!(
                    "chain {named} has no explain entry: design the chain's route and each part's shows, notes and meaning (model-architect.md)"
                ));
                continue;
            };
            if s(&entry["route"]).trim().is_empty() {
                faults.push(format!("explain chain {named}: route is empty (the key move of the whole chain, and why it works)"));
            }
            let designed: Vec<Value> = list(&entry["parts"]).into_iter().cloned().collect();
            for id in chain {
                let Some(part) = designed.iter().find(|p| ps::eq(&s(&p["id"]), id)) else {
                    faults.push(format!("explain chain {named}: part {id} has no shows, notes and meaning"));
                    continue;
                };
                for field in ["shows", "meaning"] {
                    if s(&part[field]).trim().is_empty() {
                        faults.push(format!("explain chain {named}: part {id} has no {field}"));
                    }
                }
                if !part["notes"].is_null() && !part["notes"].is_string() {
                    faults.push(format!("explain chain {named}: part {id}: notes must be one string of the steps that need a 说明 line"));
                }
            }
            for part in &designed {
                let id = s(&part["id"]);
                if !id.is_empty() && !chain.contains(&id) {
                    faults.push(format!("explain chain {named}: part {id} is not in the chain"));
                }
            }
        }
        for entry in &entries {
            let ids: Vec<String> = pipe(&entry["chain"]).into_iter().map(s).collect();
            if !ids.is_empty() && !chains.contains(&ids) {
                faults.push(format!(
                    "explain entry names chain {}, which is not a chain of Derivation parts",
                    ids.join(",")
                ));
            }
        }
        faults
    }

    /// §3.7: the design section of a batch explain job, for every plan chain that still has a part to
    /// write. A missing entry here is a stale plan (the plan's own rules refuse it): the writer is never
    /// asked to invent the design alone.
    fn explain_design(&mut self, model: &str, missing: &[String]) -> Result<String> {
        let plan_path = ps::join(&self.dir(model), "plan.json");
        let plan = util::read_json(&plan_path).with_context(|| format!("no plan.json holds the explain design of {model}"))?;
        let entries: Vec<Value> = list(&plan["explain"]).into_iter().cloned().collect();
        let ids = self.m(model)["ids"].clone();
        let mut out = String::new();
        let mut eff_plan = plan.clone();
        eff_plan["parts"] = Value::Array(self.effective_plan_parts(model, &plan));
        for chain in Self::plan_derivation_chains(&eff_plan) {
            let addresses: Vec<String> = chain.iter().map(|id| s(&ids[id])).collect();
            if !addresses.iter().any(|a| ps::is_in(a, missing)) {
                continue;
            }
            let base_chain: Vec<String> = {
                let mut v = Vec::new();
                for id in &chain {
                    let b = id.split_once('~').map(|(x, _)| x).unwrap_or(id).to_string();
                    if !v.contains(&b) {
                        v.push(b);
                    }
                }
                v
            };
            let named = chain.join(",");
            let entry = entries
                .iter()
                .find(|e| {
                    let ec: Vec<String> = pipe(&e["chain"]).into_iter().map(s).collect();
                    ec == chain || ec == base_chain
                })
                .with_context(|| format!("plan.json of {model} has no explain entry for chain {named}; the plan must be designed again"))?;
            if out.is_empty() {
                out = "## 解释设计（Sonnet 建筑师为本模型写下的；照它写思路、说明和解读）\n\n".into();
            }
            out += &format!("### 链 {named}\n\n全链路线：{}\n", s(&entry["route"]));
            for id in &chain {
                let base_id = id.split_once('~').map(|(x, _)| x).unwrap_or(id);
                if let Some(part) = list(&entry["parts"]).into_iter().find(|p| ps::eq(&s(&p["id"]), id) || ps::eq(&s(&p["id"]), base_id)) {
                    out += &format!("- [[{}]] {}\n", s(&ids[id]), s(&part["shows"]));
                    let notes = s(&part["notes"]);
                    if !notes.trim().is_empty() {
                        out += &format!("  - 需要说明的步骤：{}\n", notes.trim());
                    }
                    out += &format!("  - 结果的解读：{}\n", s(&part["meaning"]));
                }
            }
            out += "\n";
        }
        Ok(out)
    }

    /// One explain job for one model (§3.7, mode `explain`): every Derivation part that still lacks
    /// 思路 or 解读, in its chain's order, with the compiler's position line and (with `-Batch`) the
    /// architect's design entry, continuing the model's own conversation.
    fn step_explain(&mut self) -> Result<()> {
        self.explain_state();
        let mut jobs = Vec::new();
        let mut left: i64 = if self.p.max_parts > 0 { self.p.max_parts } else { i32::MAX as i64 };
        let mut pending: CiMap<bool> = CiMap::new();
        for k in ps::keys(&self.state["explain"]["jobs"]) {
            let j = &self.state["explain"]["jobs"][&k];
            let done = strings(&j["done"]);
            for a in pipe(&j["addresses"]) {
                if !ps::is_in(&s(a), &done) {
                    pending.insert(&s(a), true);
                }
            }
        }
        for model in self.model_list() {
            if left <= 0 {
                break;
            }
            let st = self.model_of(&json!(model))?;
            if !truthy(&st["head"]) || (ps::eq(&s(&st["level"]), "concept") && !st["level"].is_null()) {
                continue;
            }
            let bodies = Self::bodies_of(&st);
            let mut titles: CiMap<String> = CiMap::new();
            for p in list(&st["parts"]) {
                titles.insert(&s(&p["address"]), s(&p["title"]));
            }
            let body = |a: &str| bodies.get(a).cloned().unwrap_or_default();
            let own = Self::own_derivations(&st)?;
            // A part whose 思路 is not where the current chain puts it is unfinished too: the
            // writer's answer rewrites the position line from the chain (R301).
            let misplaced: Vec<String> = Self::misplaced(&st, &own, &body);
            let missing: Vec<String> = own
                .iter()
                .filter(|a| (!text::explained(&body(a)) || misplaced.contains(a)) && !pending.contains(a))
                .cloned()
                .collect();
            if missing.is_empty() {
                continue;
            }
            let dir = self.dir(&model);
            if !ps::is_in(&model, &strings(&self.state["explain"]["models"])) {
                let mut models: Vec<Value> = pipe(&self.state["explain"]["models"]).into_iter().cloned().collect();
                models.push(json!(model));
                self.state["explain"]["models"] = Value::Array(models);
            }
            self.state["explain"]["settings"][&model] = json!(s(&st["build"]["setting"]));
            let setting = self.card(&st["build"]["setting"])?;
            util::write_text(
                ps::join(&dir, "setting.md"),
                &format!("# 本模型的设定：[[{}]] {}\n\n{}\n", s(&setting["address"]), s(&setting["title"]), s(&setting["body"])),
            )?;
            let mut context = "无".to_string();
            if !self.p.staging.is_empty() {
                // Its own file: the brief's context.md is the source review's evidence, which
                // model-finish checks byte for byte, and §3.7 runs this round before the finish.
                context = ps::join(&dir, "explain-context.md");
                if self.context(&model, &context).is_err() {
                    context = "无".into();
                }
            }
            let head = self.card(&json!(model))?;
            let mut head_body = s(&head["body"]);
            if ps::len16(&head_body) > 3000 {
                head_body = ps::cut16(&head_body, 3000) + "……";
            }
            // §3.7: the batch's job carries the architect's design of every chain it writes.
            let design = if self.p.batch { self.explain_design(&model, &missing)? } else { String::new() };
            let todo: Vec<String> = missing.iter().take(left as usize).cloned().collect();
            left -= todo.len() as i64;
            let seq = self.next_seq();
            let id = format!("{}:x{seq}", Self::slug(&model));
            let out = ps::join(&ps::join(&self.p.work, "out"), &format!("explain-{seq}.json"));
            let file = ps::join(&dir, &format!("explain-{seq}.md"));
            let mut text = format!(
                "# 讲解任务 {id}\n\n结果文件: {out}\nSELF-CHECK: {}\n上下文包: {context}\n模型卡: [[{model}]] {}\n\n## 模型卡的正文\n\n{head_body}\n\r\n",
                self.explain_check_command(&id),
                s(&head["title"])
            );
            text += &design;
            let around = |at: &Value| -> Option<(String, String, String)> {
                if !truthy(at) {
                    return None;
                }
                let a = s(at);
                let b = body(&a);
                if b.is_empty() {
                    return None;
                }
                Some((a.clone(), titles.get(&a).cloned().unwrap_or_default(), b))
            };
            let mut positions = Map::new();
            for c in proof_chains(&st["build"]) {
                let parts: Vec<String> = pipe(&c["parts"]).into_iter().map(s).filter(|a| ps::is_in(a, &own)).collect();
                let want: Vec<String> = parts.iter().filter(|a| ps::is_in(a, &todo)).cloned().collect();
                if want.is_empty() {
                    continue;
                }
                let tos: Vec<String> = parts.iter().map(|a| text::result_of(&body(a))).collect();
                if let Some((a, t, b)) = around(&c["after"]) {
                    text += &format!("## 链之前的分卡（推导从它出发）：[[{a}]] {t}\n\n{b}\n\r\n");
                }
                let n = parts.len();
                for a in &want {
                    let k = (ps::index_of(&parts, a) + 1) as usize;
                    positions.insert(a.clone(), json!(text::chain_line(k, n, &tos)));
                    let place = if n >= 2 { format!("（第 {k} 张，共 {n} 张）") } else { String::new() };
                    text += &format!("## 推导分卡 [[{a}]] {}{place}\n\n{}\n\r\n", titles.get(a).cloned().unwrap_or_default(), body(a));
                }
                if let Some((a, t, b)) = around(&c["before"]) {
                    text += &format!("## 链之后的分卡（它用推导的结果）：[[{a}]] {t}\n\n{b}\n\r\n");
                }
            }
            // A Derivation part no chain holds (a split can leave one beside the chain): still its own job part.
            let loose: Vec<String> = todo.iter().filter(|a| !positions.contains_key(*a)).cloned().collect();
            for a in &loose {
                positions.insert(a.clone(), json!(""));
                text += &format!("## 推导分卡 [[{a}]] {}\n\n{}\n\r\n", titles.get(a).cloned().unwrap_or_default(), body(a));
            }
            util::write_text(&file, &text)?;
            let mut job_bodies = Map::new();
            for a in &todo {
                job_bodies.insert(a.clone(), json!(body(a)));
            }
            let mut job = json!({
                "id": id,
                "files": [self.docs.explain, ps::join(&dir, "setting.md"), file],
                "prompt": format!("按以上说明写出结果文件 {out}，最后只回复一行 JSON。"),
            });
            // §3.7: the batch's explain job continues the model's conversation; a lost session runs
            // once from the instruction files and the job file.
            if self.p.batch {
                job["continue"] = json!(format!("{}:brief", Self::slug(&model)));
                job["fallback"] = json!([self.docs.explain, ps::join(&dir, "setting.md"), file]);
            }
            self.state["explain"]["jobs"][&id] = json!({
                "model": model, "file": file, "out": out, "addresses": todo, "done": [], "round": 1,
                "bodies": job_bodies, "positions": positions,
            });
            jobs.push(job);
        }
        std::fs::create_dir_all(ps::join(&self.p.work, "out"))?;
        self.save_state()?;
        // Measure-Object -Sum: a double.
        let parts = jobs.iter().fold(0.0_f64, |sum, j| sum + pipe(&self.state["explain"]["jobs"][s(&j["id"])]["addresses"]).len() as f64);
        self.out_last(&json!({ "jobs": jobs, "parts": parts }))
    }

    /// `Get-Skeleton`: the body a new part starts with.
    fn skeleton(&self, part: &Value, plan: &Value, model: &str, previous: Option<&Value>, is_math_unit: bool) -> Result<String> {
        let formal_model = super::formal::is_formal_model(plan, is_math_unit);
        let mut links = Vec::new();
        for r in list(&part["rests"]).into_iter().filter(|r| truthy(&ps::at(&pipe(r), 0))) {
            links.push(self.link(r, model, "rests")?);
        }
        // In a Level 2 formal model, a filing edge (`of` or `after`) never by itself licenses a
        // premise/illustrates Link unless `kind` is explicitly provided (proposal §8.4).
        if truthy(&part["of"]) && (!formal_model || truthy(&part["kind"])) {
            let kind = if truthy(&part["kind"]) { s(&part["kind"]) } else { "illustrates".into() };
            links.insert(0, self.link(&json!([part["of"], part["why"], kind]), model, "rests")?);
        }
        // Level 3: the role's sections, with the numbers from the source's tables.
        if super::empirical::is_empirical(plan) && !derives(part) {
            let tables = self.tables_of(model);
            let resolve = |id: &str| self.resolve(&json!(id), model);
            return super::empirical::skeleton(part, plan, &links, &resolve, tables.as_ref());
        }
        // Level 2 formal economic model: role skeletons (<head>|a|a 符号表与读法, 判据, 结果, 论证, 校准, 数值实验).
        if formal_model && !derives(part) {
            let resolve = |id: &str| self.resolve(&json!(id), model);
            return super::formal::skeleton(part, plan, &links, &resolve);
        }
        if derives(part) {
            let mut start: Vec<String> = links.iter().map(|l| format!("- {l}")).collect();
            if let Some(prev) = previous.filter(|p| derives(p)) {
                start.insert(
                    0,
                    format!(
                        "- 依赖上一步 [[{}]] 的结果：{}。",
                        self.resolve(&prev["id"], model)?,
                        text::inline(&s(&prev["to"]))
                    ),
                );
            }
            if truthy(&part["from"]) {
                start.push(format!("- 从 {} 出发。", text::inline(&s(&part["from"]))));
            }
            let chains = Self::plan_chains(plan);
            let position = chains.get(&s(&part["id"])).map(|(k, n, tos)| text::chain_line(*k, *n, tos)).unwrap_or_default();
            let idea = [position.as_str(), "待写"].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("\n");
            return Ok(format!(
                "**思路**\n{idea}\n\n**起点**\n{}\n\n**步骤**\n待写\n\n**结果**\n{}\n\n**解读**\n待写",
                start.join("\n"),
                s(&part["to"])
            ));
        }
        let mut body = links;
        body.push(String::new());
        body.push("待写".into());
        let mut body = body.join("\n");
        // A setting, an assumption or a definition explains itself: what it is, why the model needs it, how it enters.
        if text::wants_intuition(part, false) {
            body += &format!("\n\n{}", text::intuition_skeleton());
        }
        // Mathematical units (`form` set) keep their symbol and term tables inside `前提`.
        if is_math_unit && ps::eq(&s(&plan["level"]), "formal") && text::is_setting_facet(&s(&part["facet"])) && ps::eq(&line_of(part), "main") {
            body += &format!("\n\n{}", text::tables(plan));
        }
        Ok(body.trim().to_string())
    }

    /// `Get-StructureList`: the Model Card's 结构 list, one line per part of its own; a taken part is an
    /// `**引入**` line instead (`imports_of`, #212).
    fn structure_list(&self, plan: &Value, model: &str) -> Result<String> {
        let mut lines = Vec::new();
        for p in list(&plan["parts"]) {
            let address = self.resolve(&p["id"], model)?;
            let m = self.m(model);
            if truthy(&p["take"]) {
                continue;
            } else {
                let id = s(&p["id"]);
                let core = if ps::eq(&s(&p["emphasis"]), "core") { "（核心）" } else { "" };
                lines.push(format!("- {} [[{address}]]{core}：{}", s(&m["facets"][&id]), structure_text(&s(&m["titles"][&id]))));
            }
        }
        Ok(format!("**结构**\n\n{}", lines.join("\n")))
    }

    /// The Model Card's `**引入**` section from the plan's takes at their current addresses (#212):
    /// `"block": true` takes the Card with its block (整块); `None` when the plan takes nothing.
    fn imports_of(&self, plan: &Value, model: &str) -> Result<Option<String>> {
        let mut takes = Vec::new();
        for p in list(&plan["parts"]).into_iter().filter(|p| truthy(&p["take"])) {
            takes.push((truthy(&p["block"]), self.resolve(&p["id"], model)?, s(&p["use"])));
        }
        Ok(import_section(&takes))
    }

    /// A body with the plan's `**引入**` section, and without the legacy （共用） lines of its 结构 list that the
    /// section replaces; `None` when there is nothing to change.
    fn with_imports(&self, body: &str, plan: &Value, model: &str) -> Result<Option<String>> {
        let Some(wanted) = self.imports_of(plan, model)? else { return Ok(None) };
        let mut out = imports_rebuilt(body, &wanted).unwrap_or_else(|| body.to_string());
        if let Some(section) = text::get_section(&out, "结构")
            && section.contains("（共用）")
        {
            let kept = section.lines().filter(|l| !l.contains("（共用）")).collect::<Vec<_>>().join("\n");
            out = text::set_section(&out, "结构", &kept);
        }
        Ok((out != body).then_some(out))
    }

    /// `Update-ChainLines`: the position lines of every chain of a model's own parts.
    fn update_chain_lines(&mut self, model: &str) -> Result<()> {
        let st = self.model_of(&json!(model))?;
        let mut bodies: CiMap<String> = CiMap::new();
        for p in list(&st["parts"]) {
            bodies.insert(&s(&p["address"]), s(&p["body"]));
        }
        let shared: Vec<String> =
            pipe(&st["build"]["order"]).into_iter().filter(|o| ps::eq(&s(&o["line"]), "shared")).map(|o| s(&o["address"])).collect();
        let mut edits = Vec::new();
        for c in list(&st["build"]["chains"]) {
            let parts: Vec<String> = pipe(&c["parts"]).into_iter().map(s).filter(|a| !ps::is_in(a, &shared)).collect();
            let body = |a: &str| bodies.get(a).cloned().unwrap_or_default();
            let tos: Vec<String> = parts.iter().map(|a| text::result_of(&body(a))).collect();
            for k in 1..=parts.len() {
                let old = body(&parts[k - 1]);
                let new = text::set_chain_line(&old, &text::chain_line(k, parts.len(), &tos));
                if !ps::eq(&new, old.trim()) {
                    let card = self.card(&json!(parts[k - 1]))?;
                    if card["body"].as_str() != Some(old.as_str()) {
                        bail!("{} changed while updating chain positions", parts[k - 1]);
                    }
                    edits.push(json!({ "tool": "edit_card", "arguments": { "at": parts[k - 1], "body": new, "base": edit_base(&card)? } }));
                }
            }
        }
        self.edits(edits)
    }

    // --- job files ------------------------------------------------------------------------------

    /// Collect the complete job before assigning IDs. A later span can bridge two earlier excerpts.
    fn source_packet(&self, parts: &[Value], inventory: &Value) -> Result<(Vec<String>, String)> {
        self.source_packet_with_limit(parts, inventory, None)
    }

    fn source_packet_with_limit(&self, parts: &[Value], inventory: &Value, limit: Option<usize>) -> Result<(Vec<String>, String)> {
        let staging = self.run_folder();
        let mut files: HashMap<String, SourceFile> = HashMap::new();
        let mut excerpts: Vec<SourceExcerpt> = Vec::new();
        let mut references = Vec::new();
        for part in parts {
            let mut spans = Vec::new();
            for reference in each(&part["src"]) {
                let raw = s(reference);
                let span = SourceSpan::parse(&raw)?;
                let path = if ps::rooted(&span.file) {
                    span.file.clone()
                } else {
                    if staging.is_empty() {
                        bail!("missing staging folder for source {raw}");
                    }
                    ps::join(&staging, &span.file)
                };
                let key = norm_fs_key(&path);
                if let std::collections::hash_map::Entry::Vacant(entry) = files.entry(key.clone()) {
                    let file = SourceFile::read(&path)
                        .with_context(|| format!("missing or invalid source {raw}"))?;
                    entry.insert(file);
                }
                let (mut start, mut end) = files[&key].expand(&span)?;
                let mut first = excerpts.len();
                let mut index = 0;
                while index < excerpts.len() {
                    let excerpt = &excerpts[index];
                    if excerpt.key != key || excerpt.start > end || start > excerpt.end {
                        index += 1;
                        continue;
                    }
                    first = first.min(index);
                    start = start.min(excerpt.start);
                    end = end.max(excerpt.end);
                    excerpts.remove(index);
                }
                excerpts.insert(first, SourceExcerpt { key: key.clone(), file: span.file.clone(), start, end });
                spans.push((span, key));
            }
            references.push(spans);
        }
        let mut appendix = String::new();
        if !excerpts.is_empty() {
            appendix.push_str("\r\n## 共享原文附录\r\n\r\n");
        }
        for (i, excerpt) in excerpts.iter().enumerate() {
            let lines = &files[&excerpt.key].lines[excerpt.start - 1..excerpt.end];
            if limit.is_some_and(|max| lines.iter().map(|line| ps::len16(line) + 1).sum::<usize>() > max) {
                appendix += &format!("### [S{:02}] {}:{}-{}\r\n\r\n复核摘录超出长度上限，省略本段，请按上述行号查阅原文。\r\n\r\n",
                    i + 1, excerpt.file, excerpt.start, excerpt.end);
                continue;
            }
            appendix += &format!(
                "### [S{:02}] {}:{}-{}\r\n\r\n~~~text\r\n{}\r\n~~~\r\n\r\n",
                i + 1, excerpt.file, excerpt.start, excerpt.end, lines.join("\n"),
            );
        }
        let mut emitted = HashSet::new();
        let mut blocks = Vec::new();
        for (part, refs) in parts.iter().zip(references) {
            let mut text = String::new();
            let mut spans = Vec::new();
            for (span, key) in refs {
                let index = excerpts.iter().position(|e| {
                    e.key == key && e.start <= span.start && span.end <= e.end
                }).context("source excerpt lost its assigned span")?;
                let citation = format!("- [S{:02}] {}:{}-{}\r\n", index + 1, span.file, span.start, span.end);
                if !text.contains(&citation) {
                    text += &citation;
                }
                spans.push(span);
            }
            text += &pinned_equations(part, &spans, inventory, &mut emitted);
            blocks.push(text);
        }
        Ok((blocks, appendix))
    }

    #[cfg(test)]
    fn source_lines(&self, refs: &[&Value]) -> Result<String> {
        let (_, appendix) = self.source_packet(&[json!({"src": refs})], &Value::Null)?;
        Ok(appendix)
    }

    fn writer_packet(&mut self, model: &str, parts: &[Value], bodies: bool) -> Result<String> {
        let plan = self.plan(model)?;
        let formal = super::formal::is_formal_model(&plan, truthy(&self.m(model)["math_unit"]));
        let proof_plan = formal.then(|| self.effective_proof_plan(model, &plan));
        let named = self.planned_assumptions(model, &plan)?;
        let review = self.recorded_source_parts(model, &plan)?;
        let inventory = self.inventory_result(model).map_err(anyhow::Error::msg)?.unwrap_or_default();
        let sourced = parts.iter().map(|part| Self::with_recorded_source_spans(part, review.get(&s(&part["id"]))))
            .collect::<Vec<_>>();
        let (sources, appendix) = self.source_packet(&sourced, &inventory)?;
        let addresses = parts.iter().map(|part| self.resolve(&part["id"], model)).collect::<Result<Vec<_>>>()?;
        let calls = addresses.iter().map(|at| ("get_card", json!({"at": at}))).collect::<Vec<_>>();
        let cards = self.reads(&calls)?;
        let mut text = Self::assumption_address_table(&named);
        let mut formal_parts = CiMap::new();
        for (n, ((part, source), card)) in parts.iter().zip(sources).zip(&cards).enumerate() {
            text += &self.part_block(n + 1, part, model, card, bodies && !formal)?;
            let entry = review.get(&s(&part["id"]));
            if let Some(effective) = &proof_plan {
                formal_parts.insert(&addresses[n], part.clone());
                let proof = super::formal::proof_obligation_block(
                    effective, part, &|id| self.resolve(&json!(id), model), &named, entry,
                )?;
                if !proof.is_empty() {
                    text += &format!("\n{proof}\n");
                }
            } else if let Some(entry) = entry {
                text += &Self::source_decision_text(entry);
            }
            if !source.is_empty() {
                text += "\r\n### 原文\r\n\r\n";
                text += &source;
            }
            text += "\n";
        }
        if let Some(effective) = &proof_plan {
            let dependencies = self.formal_premise_addresses(model, effective, &formal_parts)?;
            text += &self.read_only_bodies(model, &Value::Null, &addresses, dependencies)?;
        }
        text += &appendix;
        Ok(text)
    }

    fn recorded_source_parts(&self, model: &str, plan: &Value) -> Result<BTreeMap<String, Value>> {
        let dir = self.dir(model);
        if std::path::Path::new(&ps::join(&dir, "source-review.json")).try_exists()? {
            let plan_hash = match self.m(model)["plan_hash"].as_str().filter(|hash| !hash.is_empty()) {
                Some(hash) => hash.to_owned(),
                None => Self::file_hash(&ps::join(&dir, "plan.json"))?,
            };
            super::source_review::read_verified_recorded_parts(&dir, model, &plan_hash)
        } else {
            Ok(list(&plan["source_review"]).into_iter().filter_map(|entry| {
                entry["part"].as_str().map(|id| (id.to_owned(), entry.clone()))
            }).collect())
        }
    }

    fn source_decision_text(entry: &Value) -> String {
        format!("\n- 来源复核：`{}`。{}\n", s(&entry["outcome"]), s(&entry["note"]))
    }

    fn with_recorded_source_spans(part: &Value, entry: Option<&Value>) -> Value {
        let mut part = part.clone();
        if let Some(entry) = entry {
            let spans = list(&entry["spans"]).into_iter().filter_map(|span| span["text"].as_str()).collect::<Vec<_>>();
            if !spans.is_empty() {
                part["src"] = json!(spans);
            }
        }
        part
    }

    fn effective_proof_plan(&self, model: &str, plan: &Value) -> Value {
        let mut effective = plan.clone();
        effective["parts"] = Value::Array(self.effective_plan_parts(model, plan));
        effective
    }

    fn formal_premise_addresses(
        &self, model: &str, effective: &Value, targets: &CiMap<Value>,
    ) -> Result<Vec<String>> {
        let parts = list(&effective["parts"]);
        let mut context = targets.clone();
        for (_, part) in targets.iter().filter(|(_, part)| {
            super::formal::is_deriving_part(part)
                || super::formal::role(part) == Some(zt_check::formal::FormalRole::Argument)
        }) {
            if let Some(claim) = super::formal::owning_claim(part, &parts) {
                let address = self.resolve(&claim["id"], model)?;
                context.insert(&address, claim.clone());
            }
        }
        let mut addresses = self.review_dependencies(model, &Value::Null, &context)
            .into_iter().map(|(_, target)| target).collect::<Vec<_>>();
        for chain in Self::plan_derivation_chains(effective) {
            for pair in chain.windows(2) {
                if targets.contains(&self.id_address(model, &pair[1])) {
                    addresses.push(self.resolve(&json!(pair[0]), model)?);
                }
            }
        }
        Ok(addresses)
    }

    fn planned_assumptions(&self, model: &str, plan: &Value) -> Result<BTreeMap<String, Vec<String>>> {
        let state = self.m(model);
        let mut rows = Vec::new();
        for part in self.effective_plan_parts(model, plan) {
            let id = s(&part["id"]);
            if id.is_empty() || !truthy(&state["ids"][&id]) || truthy(&part["take"]) {
                continue;
            }
            let address = self.resolve(&part["id"], model)?;
            let facet = s(&part["facet"]);
            let title = s(&part["title"]);
            if address.contains('/') && !address.contains('#') && !facet.starts_with("符号") && !title.starts_with("符号") {
                rows.push((address, facet, title));
            }
        }
        Ok(zt_check::post_digest::settings::collect_named_assumptions(&rows))
    }

    fn assumption_address_table(named: &BTreeMap<String, Vec<String>>) -> String {
        if named.is_empty() {
            return String::new();
        }
        let mut text = String::from("\n## 已分配的假设地址\n\n");
        for (label, addresses) in named {
            for address in addresses {
                text += &format!("- 假设 {label} → [[{address}]]\n");
            }
        }
        text + "\n"
    }

    fn read_only_bodies(
        &mut self, model: &str, snapshot: &Value, assigned: &[String], dependencies: Vec<String>,
    ) -> Result<String> {
        let mut seen = HashSet::new();
        let mut text = String::new();
        for at in dependencies {
            if !at.contains('/') || at.contains('#') || ps::eq(&at, model)
                || ps::is_in(&at, assigned) || !seen.insert(ps::key(&at))
            {
                continue;
            }
            let card = self.repair_card(snapshot, &at)?;
            if text.is_empty() {
                text += "\n## 只读依赖\n\n";
            }
            text += &format!("### [[{at}]] {}\n\n{}\n\n", s(&card["title"]), s(&card["body"]));
        }
        Ok(text)
    }

    fn job_check_command(&self, id: &str) -> String {
        format!(
            "zt-digest model -Step validate -Work \"{}\" -Job \"{id}\" -Staging \"{}\"",
            self.p.work, self.run_folder(),
        )
    }

    /// New-Job: a job file with its HEADER lines and its allow file.
    fn new_job(&mut self, model: &str, round: &str, ids: Vec<Value>, text: &str, prompt: &str) -> Result<Value> {
        let seq = self.next_seq();
        let id = format!("{}:{round}{seq}", Self::slug(model));
        let dir = self.dir(model);
        let file = ps::join(&dir, &format!("job-{round}{seq}.md"));
        let allow = ps::change_extension(&file, ".allow.txt");
        let addresses = ids.iter().map(|i| self.resolve(i, model)).collect::<Result<Vec<_>>>()?;
        util::write_text(&allow, &(addresses.join("\n") + "\n"))?;
        let assignment = json!({
            "model": model, "round": round, "ids": ids,
            "addresses": addresses, "allow": allow, "file": file,
        });
        let mut packet = assignment.clone();
        packet["id"] = json!(id);
        if round == "e" {
            packet["output"] = json!(ps::change_extension(&file, ".json"));
        }
        self.write_job_markdown(&packet, text)?;
        if !self.state["jobs"].is_object() {
            self.state["jobs"] = json!({});
        }
        self.state["jobs"][&id] = assignment;
        if round == "e" {
            packet["round"] = json!(seq);
            packet["review_kind"] = json!("empirical");
            packet["changed"] = json!(self.p.changed);
            let job = self.empirical_review_job(&packet, prompt);
            self.state["pending_reviews"] = plus(&self.state["pending_reviews"], [packet]);
            return Ok(job);
        }
        Ok(json!({ "id": id, "files": [self.docs.fill, ps::join(&dir, "setting.md"), file], "prompt": prompt }))
    }

    fn write_job_markdown(&self, packet: &Value, text: &str) -> Result<()> {
        let id = s(&packet["id"]);
        let model = s(&packet["model"]);
        let allow = s(&packet["allow"]);
        let level = s(&self.m(&model)["level"]);
        let kind = if ps::eq(&level, "concept") {
            "概念模型"
        } else if ps::eq(&level, "empirical") {
            "实证模型"
        } else {
            "形式模型"
        };
        let check = if truthy(&packet["output"]) {
            format!("zt-check --addresses \"{}\" {}", strings(&packet["addresses"]).join(","), self.limits)
        } else if matches!(packet["round"].as_str(), Some("f" | "d")) {
            self.job_check_command(&id)
        } else {
            self.check.clone()
        };
        let mut head = format!(
            "# 任务 {id}\n\nHELPER: {}\nCHECK: {}\nALLOW: {allow}\nLIMITS: {}\n模型卡: [[{model}]]（{kind}）\n\n",
            self.helper, check, self.limits
        );
        if let Some(output) = packet["output"].as_str() {
            head += &format!("结果文件: {output}\n\n");
        }
        util::write_atomic(s(&packet["file"]), &(head + text))
    }

    /// `Get-Premises`: the premise lines, with their bodies for a Derivation job.
    fn premises(&mut self, part: &Value, model: &str, bodies: bool) -> Result<String> {
        let mut lines = Vec::new();
        for r in list(&part["rests"]) {
            let items = pipe(r);
            if !truthy(&ps::at(&items, 0)) {
                continue;
            }
            let address = self.resolve(&ps::at(&items, 0), model)?;
            let why = if items.len() > 1 { s(items[1]) } else { String::new() };
            lines.push(format!("- [[{address}]]：{why}"));
        }
        let rests = list(&part["rests"]).into_iter().cloned().collect::<Vec<_>>();
        if !bodies || rests.is_empty() {
            return Ok(lines.join("\n"));
        }
        let mut calls = Vec::new();
        for r in &rests {
            calls.push(("get_card", json!({ "at": self.resolve(&ps::at(&pipe(r), 0), model)? })));
        }
        let cards = self.reads(&calls)?;
        let mut text = lines.join("\n") + "\n\n前提卡的正文（已写好，供你引用其中的式子）：\n";
        for c in cards {
            let mut b = s(&c["body"]);
            if ps::len16(&b) > 1500 {
                b = ps::cut16(&b, 1500) + "……";
            }
            text += &format!("\n#### [[{}]] {}\n{b}\n", s(&c["address"]), s(&c["title"]));
        }
        Ok(text)
    }

    /// `Get-PartBlock`: one part's block in a fill or Derivation job.
    fn part_block(&mut self, n: usize, part: &Value, model: &str, card: &Value, bodies: bool) -> Result<String> {
        let address = self.resolve(&part["id"], model)?;
        let current = card["body"].as_str().with_context(|| format!("{address}: live part omitted its body"))?;
        let mut b = String::new();
        let line = |b: &mut String, text: &str| {
            b.push_str(text);
            b.push_str("\r\n");
        };
        line(&mut b, &format!("## 分卡 {n}：[[{address}]]"));
        line(&mut b, "");
        let emphasis = if ps::eq(&s(&part["emphasis"]), "core") {
            "（核心）"
        } else if ps::eq(&s(&part["emphasis"]), "aside") {
            "（旁注）"
        } else {
            ""
        };
        let facet = card["facet"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| part["facet"].as_str().unwrap_or_default());
        let title = card["title"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| part["title"].as_str().unwrap_or_default());
        line(&mut b, &format!("- 分面：{facet}{emphasis}"));
        line(&mut b, &format!("- 标题：{title}"));
        let plan = self.plan(model).unwrap_or(Value::Null);
        let mut protected = None;
        if super::empirical::is_empirical(&plan) {
            if part["cell"].is_object() && truthy(&part["specification"]) {
                let spec = self.resolve(&part["specification"], model)?;
                protected = super::empirical::kept_lines(part, self.tables_of(model).as_ref(), &spec);
                line(&mut b, "- 保留下方当前正文中 **估计** 一节内脚本写好的数字行。正文的显著性、方向、单位和不确定性类型按原表及表注表述。若数字行与原表不符，报告表号、行列和差异，供上游更正表格证据并重新生成估计。");
            }
            if let Some(marker) = super::empirical::supplied_spec_marker(&plan, &s(&part["id"]))
                && current.contains(marker)
            {
                line(&mut b, "- 保留估计式旁原样写好的补出标记。");
            }
            for (field, label) in [("magnitude", "量级（架构师的设计）"), ("meaning", "为什么（架构师的设计）")] {
                if truthy(&part[field]) {
                    line(&mut b, &format!("- {label}：{}", s(&part[field])));
                }
            }
            if truthy(&part["change"]) {
                line(&mut b, &format!("- 相对基准的改动（{}）：{}", s(&part["change"]["kind"]), s(&part["change"]["text"])));
            }
        }
        if truthy(&part["spec"]) {
            line(&mut b, &format!("- 要陈述的内容：{}", s(&part["spec"])));
        }
        if derives(part) {
            let steps = if truthy(&part["steps"]) { format!("，约 {} 步", s(&part["steps"])) } else { String::new() };
            line(&mut b, &format!("- 推导：从起点写到结果 {}{steps}。骨架里已写好起点和结果。", text::inline(&s(&part["to"]))));
            line(&mut b, "- 解释：写思路、步骤下的说明和解读（见“讲清推导”）。思路的位置行原样保留。");
            // A chain member starts from the result of the part before it (main line or Side `after`).
            let before = if truthy(&part["after"]) {
                self.plan_part(model, &s(&part["after"]))?
            } else {
                let main = strings(&Value::Array(list(&self.m(model)["main"]).into_iter().cloned().collect()));
                let k = ps::index_of(&main, &s(&part["id"]));
                if k > 0 { self.plan_part(model, &main[(k - 1) as usize])? } else { None }
            };
            if let Some(before) = before.filter(|b| derives(b) && truthy(&b["to"])) {
                line(&mut b, &format!("- 起点：上一步 [[{}]] 的结果 {}", self.resolve(&before["id"], model)?, text::inline(&s(&before["to"]))));
            }
            if truthy(&part["from"]) {
                line(&mut b, &format!("- 从 {} 出发。", text::inline(&s(&part["from"]))));
            }
        }
        let formal_model = super::formal::is_formal_model(&plan, truthy(&self.m(model)["math_unit"]));
        if formal_model {
            if truthy(&part["source_kind"]) || truthy(&part["logical_force"]) {
                line(
                    &mut b,
                    &format!(
                        "- 结论属性：source_kind={}，source_label={}，logical_force={}（严格按原文力度陈述，不得升级）。",
                        s(&part["source_kind"]),
                        if truthy(&part["source_label"]) { s(&part["source_label"]) } else { "未编号".into() },
                        s(&part["logical_force"])
                    ),
                );
            }
            if truthy(&part["inventory_ref"]) {
                line(&mut b, &format!("- 源清单引用：{}", s(&part["inventory_ref"])));
            }
        }
        let premises = self.premises(part, model, bodies)?;
        if !premises.is_empty() {
            line(&mut b, "- 前提：");
            line(&mut b, &premises);
        }
        if truthy(&part["of"]) && (!formal_model || truthy(&part["kind"])) {
            let kind = if truthy(&part["kind"]) { s(&part["kind"]) } else { "illustrates".into() };
            line(&mut b, &format!("- 它站在 [[{}]] 旁边（{kind}）。", self.resolve(&part["of"], model)?));
        }
        if truthy(&part["chart"]) {
            line(&mut b, &format!("- 图表：{}", s(&part["chart"])));
        }
        for label in pipe(&part["figure"]).into_iter().filter(|l| truthy(l)) {
            let figure = self.figure_line(&s(label))?;
            if truthy(&figure) {
                line(&mut b, &format!("- 书中的原图（把这一行原样放进正文，单独成段）：`{}`", s(&figure)));
            } else {
                line(&mut b, &format!("- 书中的图 {}：ZET 没有它的原图，按原文用图表画出。", s(label)));
            }
        }
        let old = &self.m(model)["old"];
        let was = if truthy(old) { old[&s(&part["id"])].clone() } else { Value::Null };
        let previous_body = |body: &str| {
            body.lines().filter(|line| {
                !protected.as_deref().is_some_and(|kept| kept.lines().any(|number| number == *line)
                    && current.lines().any(|written| written == *line))
            }).collect::<Vec<_>>().join("\n")
        };
        if truthy(&was) && s(&was) != current {
            let mut was = previous_body(&s(&was));
            if ps::len16(&was) > 6000 {
                was = ps::cut16(&was, 6000) + "……";
            }
            line(&mut b, "");
            line(&mut b, "### 本卡原来的正文（按新骨架和要陈述的内容改写，可用的式子、例子和图表留用）");
            line(&mut b, &was);
        }
        if truthy(&part["old"]) && s(&part["old"]) != current {
            line(&mut b, "");
            line(&mut b, "### 已有内容（并入本卡，按新骨架改写）");
            line(&mut b, &previous_body(&s(&part["old"])));
        }
        b += &format!("\n### 分卡当前正文\n\n{current}\n");
        Ok(b)
    }

    /// Runs model-context in-process (the script ran model-context.ps1 as a child).
    fn context(&mut self, model: &str, out: &str) -> Result<()> {
        let staging = self.p.staging.clone();
        context::build(self.zt()?, &staging, model, out).map(|_| ())
    }

    fn model_list(&self) -> Vec<String> {
        COMMA.split(&self.p.models).map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect()
    }

    // --- steps ----------------------------------------------------------------------------------

    /// R247: the accepted plan's checked source review, recorded beside the plan. It names the
    /// exact source spans the architect reviewed per part and refuses a written part it cannot
    /// account for, so the whole-book Card cycle can report coverage without a second review.
    fn source_review(&mut self, plan: &Value, model: &str, plan_path: &str) -> (Value, Vec<String>) {
        let plan_hash = Self::file_hash(plan_path).unwrap_or_default();
        let brief = self.m(model)["steps"]["brief"].clone();
        let dir = self.dir(model);
        let staging = self.run_folder();
        let review = crate::model::source_review::Review {
            staging: &staging,
            dir: &dir,
            model,
            plan_path,
            plan_hash: &plan_hash,
            context: &s(&brief["context"]),
            context_hash: &s(&brief["context_hash"]),
        };
        crate::model::source_review::record(&review, plan)
    }

    fn step_brief(&mut self) -> Result<()> {
        let mut jobs = Vec::new();
        let mut skipped = Vec::new();
        let mut resumed: Vec<Value> = Vec::new();
        let mut table_index = None;
        let models = self.model_list();
        self.prefetch_tree_models(&models)?;
        begin_batch_order(&mut self.state, &models);
        for model in models {
            let st = self.model_of(&json!(model))?;
            // An unwritten placeholder keeps a model unbuilt even when it has many parts (R235).
            // The run report's own test: a skeleton section or title (`**陈述**：待写。`) is unwritten too.
            let todo = unwritten(&st["head"]) || pipe(&st["parts"]).into_iter().any(unwritten);
            let built = built_as_is(&model, &st, todo);
            let same_level = self.p.level.is_empty() || (!st["level"].is_null() && ps::eq(&s(&st["level"]), &self.p.level));
            if built && !self.p.rebuild && same_level && !failed_build_elsewhere(&self.p.work, &model) {
                skipped.push(model);
                continue;
            }
            // An accepted build whose only gap is unwritten parts is resumed, never re-planned (R235): the first
            // missing part's own round (fill or derive) goes out with the briefs, and the batch's close rounds and
            // report then run over the model like any other. rotunno2026industrial/4|a (2026-11-13): part O stayed
            // 待写 after the build, and a reopened model would otherwise be briefed, planned and filled again.
            let accepted = ps::is_in(&s(&self.m(&model)["status"]), &["built", "derived", "reviewed"])
                && self.m(&model)["ids"].as_object().is_some_and(|ids| !ids.is_empty())
                && ps::exists(&ps::join(&self.dir(&model), "plan.json"));
            if todo && accepted && !self.p.rebuild && same_level {
                if !ps::is_in(&model, &self.order()) {
                    self.state["order"] = plus(&self.state["order"], [json!(model)]);
                }
                let report = self.resume_model(&model, &mut jobs)?;
                self.m_mut(&model)["resumed"] = json!(true);
                resumed.push(json!({ "model": model, "round": report["round"], "missing": list(&report["missing"]).len() }));
                continue;
            }
            let dir = self.dir(&model);
            let order = self.order();
            if !ps::is_in(&model, &order) {
                self.state["order"] = plus(&self.state["order"], [json!(model)]);
            }
            *self.m_mut(&model) =
                json!({ "level": st["level"], "status": "brief", "ids": {}, "titles": {}, "derive": [], "main": [], "split": 0, "steps": {} });
            let context = ps::join(&dir, "context.md");
            let staging = self.run_folder();
            let mut zt_opt = self.zt.take();
            if zt_opt.is_none() {
                zt_opt = Some(crate::zt::start()?);
            }
            let zt_ref = zt_opt.as_mut().expect("started");
            let build_res = context::build_with_cache(zt_ref, &staging, &model, &context, self.brief_cache.as_mut());
            self.zt = zt_opt;
            let summary = match build_res {
                Ok(summary) => summary,
                Err(err) => bail!("model-context.ps1 failed for {model}: {err:#}"),
            };
            // An empirical model reads the source's tables by script (docs/empirical-models-proposal.md
            // §8.2 step 1): every table of its group's section files, with its file and line.
            let empirical = if self.p.level.is_empty() { ps::eq(&s(&st["level"]), "empirical") } else { ps::eq(&self.p.level, "empirical") };
            let concept_brief = if self.p.level.is_empty() { ps::eq(&s(&st["level"]), "concept") && !st["level"].is_null() } else { ps::eq(&self.p.level, "concept") };
            let tables_file = ps::join(&dir, "tables.json");
            let inventory_file = ps::join(&dir, "inventory.json");
            let mut has_inventory = false;
            if empirical {
                if table_index.is_none() {
                    if staging.is_empty() {
                        bail!("{model}: empirical table indexing needs the prepared staging directory");
                    }
                    table_index = Some(book_table_index(std::path::Path::new(&staging))?);
                }
                let names: Vec<_> = pipe(&summary["sections"]).into_iter().filter_map(Value::as_str).collect();
                let view = model_table_view(table_index.as_ref().expect("loaded book table index"), &model, &names);
                util::write_atomic(&tables_file, &serde_json::to_string_pretty(&view)?)?;
            } else if !concept_brief && !is_math_unit_structure(&st) && !staging.is_empty() {
                // Formal model staged source inventory (docs/formal-models-proposal.md §8.3):
                // deterministic extraction of display equations, \tag{n}, named statements, spans & hashes.
                let names = staged_section_files(&staging, pipe(&summary["sections"]).into_iter().map(s).collect());
                let mut sec_texts: Vec<(String, String)> = Vec::new();
                for name in &names {
                    let rel = format!("sections\\{name}");
                    let raw_opt = if let Some(cache) = self.brief_cache.as_mut() {
                        cache.read_raw_file(&staging, &rel).ok().flatten()
                    } else {
                        std::fs::read_to_string(ps::join(&staging, &rel)).ok()
                    };
                    if let Some(text) = raw_opt {
                        sec_texts.push((format!("sections/{name}"), text));
                    }
                }
                let back = crate::prepare::BACK_MATTER;
                let back_opt = if let Some(cache) = self.brief_cache.as_mut() {
                    cache.read_raw_file(&staging, back).ok().flatten()
                } else {
                    std::fs::read_to_string(ps::join(&staging, back)).ok()
                };
                if let Some(text) = back_opt {
                    sec_texts.push((back.to_string(), text));
                }
                if !sec_texts.is_empty() {
                    let manifest = if let Some(cache) = self.brief_cache.as_mut() {
                        cache.manifest(&staging).ok().flatten()
                    } else {
                        util::read_json(&ps::join(&staging, "manifest.json")).ok()
                    };
                    let work_id = manifest.as_ref().and_then(|m| m.get("work_id"));
                    let file_id = manifest.as_ref().and_then(|m| m.get("file_id"));
                    let src_sha = manifest.as_ref().and_then(|m| m["source_sha256"].as_str());
                    let inv = super::inventory::build_inventory(&model, work_id, file_id, src_sha, &sec_texts);
                    util::write_text(&inventory_file, &serde_json::to_string_pretty(&inv)?)?;
                    has_inventory = true;
                }
            }
            let context_hash = Self::file_hash(&context)?;
            let read_only = ps::join(&dir, "read-only.allow.txt");
            util::write_text(&read_only, "")?;
            let brief = ps::join(&dir, "brief.md");
            let job = ps::join(&dir, "brief-job.md");
            let level = if truthy(&st["level"]) { s(&st["level"]) } else { "未定".into() };
            let asked = if self.p.level.is_empty() { String::new() } else { format!("\n本次指定层级: {}", self.p.level) };
            let extra_file = if empirical {
                format!("表格文件: {tables_file}\n表号重复时可用 `sections/sNN.md:行号#表 1` 指定原表。表的数字和不确定性以所选单元格为准。\n")
            } else if has_inventory {
                format!("清单文件: {inventory_file}\n")
            } else {
                String::new()
            };
            let dep_index = s(&summary["dependency_index"]);
            let dependency_file = if dep_index.trim().is_empty() {
                String::new()
            } else {
                format!("依赖索引: {dep_index}\n")
            };
            util::write_text(
                &job,
                &format!(
                    "# 简报任务：[[{model}]]\n\nHELPER: {}（只读：每条命令末尾加 -Allow \"{read_only}\"）\n上下文包: {context}\n简报文件: {brief}\n现在的层级: {level}{asked}\n分卡数: {}\n{extra_file}{dependency_file}",
                    self.helper,
                    list(&st["parts"]).len(),
                ),
            )?;
            jobs.push(json!({
                "id": format!("{}:brief", Self::slug(&model)),
                "files": [if empirical { self.docs.brief_empirical.clone() } else { self.docs.brief.clone() }, job],
                "prompt": format!("按以上说明写出简报文件 {brief}，最后只回复一行 JSON。"),
            }));
            // The source review is part of the brief: its evidence is the exact context pack,
            // which carries the selected source sections, and the instruction file the writer read.
            self.record_step(
                &model,
                "brief",
                json!({"context":context,"context_hash":context_hash,"job":job,"job_hash":Self::file_hash(&job)?,"level":st["level"]}),
            );
        }
        self.save_state()?;
        self.out_last(&json!({ "jobs": jobs, "skipped": skipped, "resumed": resumed }))
    }

    /// A writer checks only its assigned cards. Other parts can still be skeletons at this point.
    fn formal_job_hypotheses(&mut self, model: &str, st: &Value, plan: &Value) -> Result<BTreeSet<String>> {
        use zt_check::formal::FormalRole;

        let head_body = match st["head"]["body"].as_str() {
            Some(body) => body.to_owned(),
            None => s(&self.card(&json!(model))?["body"]),
        };
        let mut labels = super::formal::declared_hypotheses(&head_body, None);
        let setting = s(&st["build"]["setting"]);
        let mut assumptions = CiMap::new();
        for part in list(&plan["parts"]) {
            if super::formal::role(part) == Some(FormalRole::Assumption) {
                let at = self.id_address(model, &s(&part["id"]));
                if !at.is_empty() {
                    assumptions.insert(&at, part);
                }
            }
        }
        for card in list(&st["parts"]) {
            let at = s(&card["address"]);
            let role = super::formal::role(card);
            let assumption = assumptions.get(&at).copied()
                .or_else(|| (role == Some(FormalRole::Assumption)).then_some(card));
            if at.is_empty() || (at != setting && role != Some(FormalRole::Setting) && assumption.is_none()) {
                continue;
            }
            let body = match card["body"].as_str() {
                Some(body) => body.to_owned(),
                None => s(&self.card(&json!(at))?["body"]),
            };
            labels.extend(super::formal::declared_hypotheses(&body, assumption));
            if assumption.is_some() {
                labels.extend(super::formal::declared_hypotheses("", Some(card)));
            }
        }
        Ok(labels)
    }

    fn proof_result_hypotheses(
        &mut self, st: &Value, address: &str, body: &str, planned_owner: Option<&str>,
    ) -> Result<BTreeSet<String>> {
        let results: Vec<&str> = list(&st["parts"]).into_iter().filter_map(|card| {
            let at = card["address"].as_str().filter(|at| !at.is_empty())?;
            (super::formal::role(card) == Some(zt_check::formal::FormalRole::Result)
                || planned_owner.is_some_and(|owner| ps::eq(owner, at))).then_some(at)
        }).collect();
        let owner = planned_owner.and_then(|owner| results.iter().copied().find(|at| ps::eq(owner, at))).or_else(|| {
            address.match_indices('|').rev().find_map(|(offset, _)| {
                results.iter().copied().find(|at| ps::eq(at, &address[..offset]))
            })
        });
        let links = zt_check::text::link_occurrences(body);
        let mut labels = BTreeSet::new();
        for at in results {
            if !owner.is_some_and(|owner| ps::eq(owner, at)) && !links.iter().any(|link| {
                link.form == zt_check::text::LinkForm::Ordinary && ps::eq(link.target, at)
            }) {
                continue;
            }
            let result = self.repair_card(st, at)?;
            let statement = crate::math::body_section(&s(&result["body"]), "陈述");
            labels.extend(super::formal::declared_hypotheses(&statement, None));
        }
        Ok(labels)
    }

    fn formal_job_proof_faults(
        &mut self, model: &str, st: &Value, plan: &Value, cards: &[Value],
        owned_ids: &CiMap<String>, source_review: &BTreeMap<String, Value>,
    ) -> Result<Vec<String>> {
        let mut faults = Vec::new();
        let mut known_hypotheses = None;
        let parts = list(&plan["parts"]);
        let first_derivations: BTreeSet<String> = super::formal::plan_derivation_chains(plan).into_iter()
            .filter_map(|chain| chain.into_iter().next()).collect();

        // The split review may choose an intermediate endpoint. Only the final piece must
        // still end at the original endpoint. A split without a cut leaves that intermediate open.
        let m = self.m(model);
        let main = strings(&m["main"]);
        let mut split_from = CiMap::new();
        let mut split_to = CiMap::new();
        for piece in &parts {
            let id = s(&piece["id"]);
            if !m["added"][&id].is_object() || !super::formal::is_deriving_part(piece) {
                continue;
            }
            let previous = piece["after"].as_str().filter(|id| !id.is_empty())
                .or_else(|| main.iter().position(|at| at == &id).and_then(|i| i.checked_sub(1))
                    .map(|i| main[i].as_str()));
            if let Some(previous) = previous {
                split_from.insert(&id, previous.to_string());
                split_to.insert(previous, piece["from"].clone());
            }
        }

        for card in cards {
            let at = s(&card["address"]);
            let Some(id) = owned_ids.get(&at) else { continue };
            if card["filed"] == false || list(&st["build"]["order"]).iter().any(|row| {
                row["line"] == "shared" && ps::eq(&s(&row["address"]), &at)
            }) {
                continue;
            }
            let Some(part) = parts.iter().copied().find(|part| ps::eq(&s(&part["id"]), id)) else { continue };
            let Some(role) = super::formal::proof_role(part) else { continue };
            let body = s(&card["body"]);
            let mut part = part.clone();
            if let Some(to) = split_to.get(id) {
                part["to"] = to.clone();
            }
            if let Some(previous) = split_from.get(id) {
                part["rests"] = plus(&part["rests"], [json!([previous, "接着上一步的结果"])]);
            }
            let first_side = ps::eq(&s(&part["line"]), "side") && first_derivations.contains(id);
            let resolve = |reference: &str| {
                let pieces = reference_pieces(&self.m(model)["ids"], &self.state["models"], reference);
                if !pieces.is_empty() {
                    return pieces;
                }
                self.resolve(&json!(reference), model).ok().filter(|at| {
                    at.contains('/') && !at.chars().any(char::is_whitespace)
                }).into_iter().collect()
            };
            let checks = super::formal::proof_body_faults(&part, role, &body, first_side, source_review.get(id), &resolve);
            faults.extend(checks.into_iter().map(|fault| format!("{at}: {fault}")));

            let cited = super::formal::cited_hypotheses(&body);
            if !cited.is_empty() {
                if known_hypotheses.is_none() {
                    known_hypotheses = Some(self.formal_job_hypotheses(model, st, plan)?);
                }
                let known = known_hypotheses.as_ref().expect("loaded hypotheses");
                let local = if role == zt_check::formal::FormalRole::Result {
                    super::formal::declared_hypotheses(&crate::math::body_section(&body, "陈述"), None)
                } else {
                    let owner = super::formal::owning_claim(&part, &parts)
                        .filter(|claim| super::formal::role(claim) == Some(zt_check::formal::FormalRole::Result))
                        .map(|claim| self.resolve(&claim["id"], model)).transpose()?;
                    self.proof_result_hypotheses(st, &at, &body, owner.as_deref().filter(|at| !at.is_empty()))?
                };
                for label in cited.difference(known).filter(|label| !local.contains(*label)) {
                    faults.push(format!("{at}: 引用了未声明的假设 ({label})。请核对设定、陈述及其假设分卡。"));
                }
            }
            for kind in ["proof_unbound", "result_unbound"] {
                for fault in list(&st["build"][kind]).into_iter().filter(|f| ps::eq(&s(&f["address"]), &at)) {
                    let fix = s(&fault["fix"]);
                    let owner_unfinished = companion_role_target(kind, &fix).is_some_and(|owner| {
                        list(&st["parts"]).into_iter().any(|card| card["address"] == owner && unwritten(card))
                    });
                    if !fix.is_empty() && !owner_unfinished {
                        faults.push(format!("{at}: {kind} {fix}"));
                    }
                }
            }
        }
        Ok(faults)
    }

    fn validate_job(&mut self) -> Result<()> {
        let id = &self.p.job;
        let job = self.state["jobs"].get(id).with_context(|| format!("unknown model job {id}"))?;
        let model = s(&job["model"]);
        let addresses = strings(&job["addresses"]);
        let assigned_ids = strings(&job["ids"]);
        let derive = job["round"] != "f";
        if model.is_empty() || addresses.is_empty() || !matches!(job["round"].as_str(), Some("f" | "d" | "ms" | "mc")) {
            bail!("{id}: expected a writer or repair job with assigned addresses");
        }
        let plan = self.plan(&model)?;
        let mut st = self.model_of(&json!(model))?;
        let level = s(&plan["level"]);
        let formal = super::formal::is_formal_model(&plan, is_math_unit_structure(&st) || truthy(&self.m(&model)["math_unit"]));
        let setting = s(&st["build"]["setting"]);
        let effective = self.effective_proof_plan(&model, &plan);
        let mut owned_ids = CiMap::new();
        for part in list(&effective["parts"]) {
            let part_id = s(&part["id"]);
            let address = self.id_address(&model, &part_id);
            if !address.is_empty() && ps::is_in(&part_id, &assigned_ids) && !truthy(&part["take"]) {
                owned_ids.insert(&address, part_id);
            }
        }
        let source_review = self.recorded_source_parts(&model, &plan)?;
        let mut setting_rows = Vec::new();
        let mut citation_cards = HashSet::new();
        if formal {
            for row in list(&st["build"]["order"]) {
                let at = s(&row["address"]);
                if at.is_empty() {
                    continue;
                }
                let card = list(&st["parts"]).into_iter().find(|card| card["address"] == at);
                let field = |name: &str| {
                    card.and_then(|current| current[name].as_str()).filter(|s| !s.is_empty())
                        .unwrap_or_else(|| row[name].as_str().unwrap_or_default()).to_owned()
                };
                let facet = field("facet");
                let title = field("title");
                let in_setting = at == setting || at.strip_prefix(&setting).and_then(|rest| rest.strip_prefix('|'))
                    .and_then(|rest| rest.as_bytes().first()).is_some_and(u8::is_ascii_lowercase);
                let notation = facet.starts_with("符号") || title.starts_with("符号");
                if row["line"] != "shared" && !(in_setting && notation) {
                    citation_cards.insert(at.clone());
                }
                // The collector names only assumptions, which are a subset of audit_formal's setting members.
                if in_setting && !notation {
                    setting_rows.push((at, facet, title));
                }
            }
        }
        let named = zt_check::post_digest::settings::collect_named_assumptions(&setting_rows);
        let mut terms = None;
        if !setting.is_empty() && !ps::is_in(&setting, &addresses) {
            let card = self.card(&json!(setting))?;
            terms = Some(s(&card["body"]));
        }
        let mut cards = Vec::new();
        let mut parts = Vec::new();
        let mut faults = Vec::new();
        for address in &addresses {
            let head = ps::eq(address, &model);
            let card = if head {
                Some(&st["head"])
            } else {
                list(&st["parts"]).into_iter().find(|p| ps::eq(&s(&p["address"]), address))
            };
            let Some(card) = card.filter(|p| p.is_object()) else {
                faults.push(format!("{address}: missing assigned card"));
                continue;
            };
            let mut card = card.clone();
            // get_model can return only references. Read the authored text for assigned cards.
            if !card["body"].is_string() {
                let live = self.card(&json!(address))?;
                card["body"] = live["body"].clone();
                card["title"] = live["title"].clone();
            }
            if ps::eq(address, &setting) {
                terms = Some(s(&card["body"]));
            }
            let body = s(&card["body"]);
            if body.trim().is_empty() || unwritten(&card) {
                if derive || !zt_check::core::is_derivation_facet(&s(&card["facet"])) {
                    faults.push(format!("{address}: assigned card is unfinished"));
                }
                continue;
            }
            let part_id = if head { Some("card") } else { owned_ids.get(address).map(String::as_str) };
            if let Some(part_id) = part_id {
                let [one, two] = super::source_review::MARKERS;
                if !super::source_review::markers_ok(&body) {
                    faults.push(format!("{address}: 补出标记写错了。使用 {one} 或 {two}。"));
                } else if source_review.get(part_id).is_some_and(|entry| entry["outcome"] == "supplied")
                    && !super::source_review::supplied_marked(&body)
                {
                    faults.push(format!("{address}: 来源复核为 supplied，正文里没有补出标记。使用 {one} 或 {two}。"));
                }
                if citation_cards.contains(address) {
                    for (key, line, target) in zt_check::post_digest::settings::unresolved_assumption_citations(address, &body, &named) {
                        faults.push(format!("{address}: cite: 假设 {key} 须在同一行链接到 [[{target}]]。原句：{line}"));
                    }
                }
            }
            card["address"] = json!(address);
            card["type"] = json!("model");
            card["level"] = json!(level);
            if head {
                card["has_parts"] = json!(!list(&st["parts"]).is_empty());
                card["form"] = st["form"].clone();
                st["head"] = card.clone();
            } else {
                parts.push(card.clone());
            }
            cards.push(card);
        }
        let limits = zt_check::core::Limits {
            max_sentences: self.p.max_sentences,
            max_chars: self.p.max_chars,
            max_steps: self.p.max_steps,
            max_explain_sentences: self.p.max_explain_sentences,
            max_explain_chars: self.p.max_explain_chars,
            ..Default::default()
        };
        let check = zt_check::core::Check::new(limits, derive, &level).with_terms(terms.as_deref());
        faults.extend(check.report(&cards).into_iter()
            .filter(|d| d.blocking() && d.rule.starts_with('R'))
            .map(|d| d.line()));

        if formal {
            faults.extend(self.formal_job_proof_faults(&model, &st, &effective, &cards, &owned_ids, &source_review)?);
        }
        // The close checks use the same plan and inventory, scoped here to the completed packet.
        st["parts"] = Value::Array(parts);
        let assigned = |address: &str| cards.iter().any(|card| ps::eq(&s(&card["address"]), address));
        if formal {
            let inputs = self.formal_check_inputs(&model, &st)?;
            for (address, diagnostics) in super::formal::formal_diagnostics_scoped(
                &model, &inputs.head_body, &inputs.cards, inputs.inv.as_ref(),
            ) {
                if assigned(&address) {
                    faults.extend(diagnostics.into_iter().map(|(_, message)| format!("{address} {message}")));
                }
            }
            if assigned(&model) && let Some(msg) = inputs.inventory_fault {
                faults.push(format!("{model} {msg}"));
            }
        } else if super::empirical::is_empirical(&plan) {
            for (address, group) in self.evidence_groups(&model, &st)? {
                if assigned(&address) {
                    faults.extend(group.lines.into_iter().map(|line| format!("{address} {line}")));
                }
            }
        }
        faults.push(format!("faults: {}", faults.len()));
        util::print_lines(&faults)
    }

    fn step_validate(&mut self) -> Result<()> {
        validate_selector(&self.p.plan, &self.p.job)?;
        if !self.p.job.trim().is_empty() {
            return self.validate_job();
        }
        let mut bom_faults = Vec::new();
        if has_utf8_bom(&self.p.plan) {
            bom_faults.push("plan.json has a UTF-8 BOM; write UTF-8 without BOM".to_string());
        }
        let plan = util::read_json(&self.p.plan)?;
        let st = self.model_of(&plan["model"])?;
        let model = s(&plan["model"]);
        if plan["model"].is_null() {
            bail!("Exception calling \"Contains\" with \"1\" argument(s): \"Value cannot be null. (Parameter 'key')\"");
        }
        if !self.state["models"].as_object().is_some_and(|m| m.contains_key(&model)) {
            self.state["order"] = plus(&self.state["order"], [plan["model"].clone()]);
            *self.m_mut(&model) = json!({ "ids": {}, "titles": {} });
        }
        // The architect's source observations go into the run's retained record before the plan's
        // own structure is judged: a bad observation names its entry and counts as a plan fault.
        let path = self.p.plan.clone();
        let mut faults = bom_faults;
        faults.extend(self.record_source_faults(&plan, &path));
        let (reviewed, review_faults) = self.source_review(&plan, &model, &path);
        faults.extend(review_faults);
        faults.extend(self.test_plan(&plan, &st, &model)?);
        let mut lines = Vec::new();
        if let Some(report) = &self.source_report {
            lines.push(format!(
                "source-faults: {} recorded, {} source faults in {}",
                s(&report["recorded"]),
                s(&report["faults"]),
                s(&report["report"])
            ));
        }
        lines.push(format!(
            "source-review: {} {} parts in {}",
            if reviewed["complete"] == json!(true) { "complete" } else { "incomplete" },
            s(&reviewed["parts"]),
            s(&reviewed["path"])
        ));
        lines.extend(faults.clone());
        lines.push(format!("faults: {}", faults.len()));
        util::print_lines(&lines)
    }

    /// The folder of the prepared run: `-Staging`, or the nearest folder above `-Work` that holds
    /// its manifest.json (the architect validates without `-Staging`).
    fn run_folder(&self) -> String {
        if !self.p.staging.is_empty() {
            return self.p.staging.clone();
        }
        let mut dir = ps::parent(&self.p.work);
        while !dir.is_empty() && !ps::exists(&ps::join(&dir, "manifest.json")) {
            dir = ps::parent(&dir);
        }
        dir
    }

    /// Records one plan's `source_faults` in the run's retained source-fault record and renders
    /// its report (design 11.6, R312). Returns one plan fault per reason it could not.
    fn record_source_faults(&mut self, plan: &Value, origin: &str) -> Vec<String> {
        let entries: Vec<Value> = list(&plan["source_faults"]).into_iter().cloned().collect();
        if entries.is_empty() {
            return Vec::new();
        }
        let folder = self.run_folder();
        if folder.is_empty() {
            return vec!["source_faults: no prepared run folder holds manifest.json, so the fault record has no staging folder".into()];
        }
        let identity = match crate::faults::identity(&folder) {
            Ok(identity) => identity,
            Err(error) => return vec![format!("source_faults: {error:#}")],
        };
        let normalized = match crate::faults::entries_in(&folder, &identity, &entries, origin) {
            Ok(entries) => entries,
            Err(error) => return vec![format!("source_faults: {error:#}")],
        };
        match crate::faults::record(&folder, &identity, normalized) {
            Ok(summary) => {
                self.source_report = Some(summary);
                Vec::new()
            }
            Err(error) => vec![format!("source_faults: {error:#}")],
        }
    }

    fn handle_apply_result(&mut self, model: &str, res: Result<Vec<Value>>) -> Result<Vec<Value>> {
        match res {
            Ok(built) => Ok(built),
            Err(error) => {
                if crate::lockcheck::stopped_refusal(&error).is_some() || is_transport_fault(&error)
                    || error.is::<MergeLedgerFailure>()
                {
                    return Err(error);
                }
                let m = self.m_mut(model);
                m["status"] = json!("failed");
                m["error"] = json!(format!("{error:#}"));
                Ok(Vec::new())
            }
        }
    }

    fn step_apply(&mut self) -> Result<()> {
        let models = self.model_list();
        self.step_apply_only((!models.is_empty()).then_some(models.as_slice()), None)
    }

    fn apply_fill(&mut self, permits: &[FillPermit]) -> Result<Value> {
        let order = self.order();
        let mut models = HashSet::new();
        let mut units = HashSet::new();
        for permit in permits {
            if permit.work_dir != self.dir(&permit.model) || permit.token <= 0 || permit.unit.is_empty()
                || permit.plan_sha256.trim().is_empty()
                || !order.iter().any(|m| ps::eq(m, &permit.model))
                || !units.insert(permit.unit.as_str())
                || !models.insert(permit.model.to_ascii_lowercase())
            {
                bail!("invalid fill permit for `{}`", permit.model);
            }
        }
        for permit in permits {
            let state = util::read_json(&ps::join(&permit.work_dir, "state.json"))?;
            let refs = &state["models"][&permit.model]["refs"];
            for reference in refs.as_object().into_iter().flat_map(|refs| refs.values()) {
                let producer = reference["model"].as_str().context("model-deps ref has no producer")?;
                let part = reference["part"].as_str().context("model-deps ref has no part")?;
                let address = reference["address"].as_str().filter(|a| !a.is_empty())
                    .context("model-deps ref has no resolved address")?;
                self.m_mut(producer)["ids"][part] = json!(address);
            }
            self.m_mut(&permit.model)["refs"] = refs.clone();
        }
        // Validate the whole admitted set before the first archive write. A preview can
        // discover a lost receipt from an earlier attempt without committing a pending write.
        let state = self.state.clone();
        let checked = permits.iter().map(|permit| {
            let review = self.preflight_fill_plan(permit)?;
            Ok((permit.model.to_ascii_lowercase(), (permit.plan_sha256.as_str(), review)))
        }).collect::<Result<HashMap<_, _>>>();
        self.state = state;
        let checked = checked?;
        let models = permits.iter().map(|p| p.model.clone()).collect::<Vec<_>>();
        self.step_apply_only(Some(&models), Some(&checked))?;
        self.last_out.take().context("fill apply produced no result")
    }

    fn preflight_fill_plan(&mut self, permit: &FillPermit) -> Result<Value> {
        let model = &permit.model;
        let path = ps::join(&permit.work_dir, "plan.json");
        let bytes = std::fs::read(&path).with_context(|| format!("read fill plan for {model}"))?;
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) || crate::canon::sha256_hex(&bytes) != permit.plan_sha256 {
            bail!("fill plan for {model} changed after plan-status or has a UTF-8 BOM");
        }
        let status = s(&self.m(model)["status"]);
        let same_plan = self.m(model)["plan_hash"].as_str() == Some(permit.plan_sha256.as_str());
        if ps::eq(&status, "built") {
            if !same_plan || self.m(model)["fill_jobs"].as_array().is_none_or(Vec::is_empty) {
                bail!("built model {model} has a changed plan or missing saved fill jobs");
            }
            return Ok(Value::Null);
        }
        if !ps::is_in(&status, &["brief", "planned", "failed"])
            || (self.m(model)["building"] == true && !same_plan)
        {
            bail!("fill permit for {model} no longer has an eligible plan");
        }
        let plan: Value = serde_json::from_slice(&bytes).with_context(|| format!("{path} is not valid JSON"))?;
        if same_plan {
            self.preflight_build_replays(model, &plan, &permit.plan_sha256)?;
        }
        let structure = self.model_of(&json!(model))?;
        let mut faults = self.test_plan(&plan, &structure, model)?;
        faults.extend(self.record_source_faults(&plan, &path));
        let (review, review_faults) = self.source_review(&plan, model, &path);
        faults.extend(review_faults);
        if !faults.is_empty() {
            bail!("fill plan faults for {model}: {}", faults.join("; "));
        }
        Ok(review)
    }

    fn preflight_build_replays(&mut self, model: &str, plan: &Value, plan_hash: &str) -> Result<()> {
        let pending = self.pending_build_ops(model)?;
        if !pending.is_empty() {
            let items = Self::build_batch_items(&pending);
            let receipts = self.preview_batch_replay(&items)?;
            for (op, receipt) in pending.iter().zip(receipts).filter_map(|(op, receipt)| receipt.map(|r| (op, r))) {
                self.update_moved(&receipt["moved"]);
                let card_id = receipt["card_id"].as_str().context("replayed build part lacks a Card id")?;
                let address = self.receipt_card_address(model, card_id)?;
                self.m_mut(model)["ids"][&s(&op["part_id"])] = json!(address);
            }
        }
        let placements = list(&plan["parts"]).into_iter().map(|p| ("build-place", s(&p["id"])));
        let merges = list(&plan["merge"]).into_iter().map(|m| ("merge-cleanup", s(&m["from"])));
        for (step, id) in placements.chain(merges) {
            let key = self.part_op_key(model, plan_hash, step, &id);
            let op = self.m(model)["ops"][&key].clone();
            if op.is_null() || op["complete"] == true || !op["client_ref"].is_null() {
                continue;
            }
            let receipt = self.saved_part_replay(model, &key, &op)?;
            let Some(receipt) = receipt else { continue };
            if step == "merge-cleanup" {
                self.update_moved(&json!(merge_receipt_moves(&op, &receipt)?));
            } else {
                let card_id = receipt["card_id"].as_str().filter(|id| !id.is_empty())
                    .context("part operation receipt has no Card id")?;
                self.update_moved(&receipt["moved"]);
                let address = self.receipt_card_address(model, card_id)?;
                self.m_mut(model)["ids"][&id] = json!(address);
            }
        }
        Ok(())
    }

    fn pending_build_ops(&self, model: &str) -> Result<Vec<Value>> {
        let Some(batch) = self.m(model).get("pending_build_batch") else { return Ok(Vec::new()) };
        let keys = batch.as_array().filter(|keys| !keys.is_empty() && keys.len() <= BUILD_BATCH_ITEMS)
            .context("invalid pending model build batch")?;
        keys.iter().enumerate().map(|(i, key)| {
            let key = key.as_str().context("pending build batch lacks an operation key")?;
            let op = &self.m(model)["ops"][key];
            let client_ref = format!("p{i}");
            if !self.preexisting_part_op(model, key) || op["op_key"].as_str() != Some(key)
                || op["client_ref"].as_str() != Some(client_ref.as_str()) || op["complete"] == true
                || op["call"]["tool"] != "create_successor" || !op["part_id"].is_string()
            {
                bail!("invalid saved placement batch for {model}: {key}");
            }
            Ok(op.clone())
        }).collect()
    }

    fn build_batch_items(ops: &[Value]) -> Vec<Value> {
        ops.iter().map(|op| json!({
            "op_key": op["op_key"], "client_ref": op["client_ref"],
            "tool": op["call"]["tool"], "arguments": op["call"]["arguments"],
        })).collect()
    }

    fn flush_build_batch(&mut self, model: &str, batch: &mut BuildBatch) -> Result<()> {
        if batch.ops.is_empty() {
            return Ok(());
        }
        let m = self.m_mut(model);
        m["pending_build_batch"] = json!(batch.ops.iter().map(|op| &op["op_key"]).collect::<Vec<_>>());
        for op in &batch.ops {
            m["ops"][&s(&op["op_key"])] = op.clone();
        }
        self.save_state()?;
        self.finish_build_batch(model, &batch.ops)?;
        *batch = BuildBatch::default();
        Ok(())
    }

    fn finish_build_batch(&mut self, model: &str, ops: &[Value]) -> Result<()> {
        let items = Self::build_batch_items(ops);
        let rows = self.apply_part_batch(&items, false)?;
        if rows.iter().any(|(replayed, _)| !replayed) {
            self.receipt_addresses = CiMap::new();
        }
        // Validate every receipt before updating any binding or recording any ledger moves.
        let receipts = rows.iter().map(|(_, receipt)| {
            let address = receipt["address"].as_str().filter(|at| !at.is_empty()).context("build receipt lacks an address")?;
            let card_id = receipt["card_id"].as_str().filter(|id| !id.is_empty()).context("build receipt lacks a Card id")?;
            Ok((address, card_id, receipt_moves(receipt)?))
        }).collect::<Result<Vec<_>>>()?;
        for ((op, (_, receipt)), (address, card_id, moves)) in ops.iter().zip(&rows).zip(receipts) {
            let key = op["op_key"].as_str().context("build operation lacks a key")?;
            let id = op["part_id"].as_str().context("build operation lacks a part id")?;
            self.record_part_moves(key, &moves, receipt["archive_revision"].as_u64()).context(MergeLedgerFailure)?;
            self.update_moved(&json!(moves));
            let m = self.m_mut(model);
            m["ids"][id] = json!(address);
            let saved = &mut m["ops"][key];
            saved["receipt"] = receipt.clone();
            saved["card_id"] = json!(card_id);
            saved["address"] = json!(address);
            saved["complete"] = json!(true);
        }
        self.m_mut(model).as_object_mut().expect("build state").remove("pending_build_batch");
        self.save_state()
    }

    fn step_apply_only(
        &mut self,
        filter: Option<&[String]>,
        fill_plans: Option<&HashMap<String, (&str, Value)>>,
    ) -> Result<()> {
        let mut jobs = Vec::new();
        let mut models = Vec::new();
        let order = self.order();
        if let Some(allowed) = filter
            && (allowed.is_empty() || allowed.iter().any(|m| !order.iter().any(|o| ps::eq(o, m))))
        {
            bail!("apply requires a non-empty selection of models in this batch");
        }
        for model in order {
            if let Some(allowed) = filter
                && !allowed.iter().any(|wanted| ps::eq(wanted, &model))
            {
                continue;
            }
            let plan_path = ps::join(&self.dir(&model), "plan.json");
            let status = s(&self.m(&model)["status"]);
            let fill_plan = fill_plans.and_then(|map| map.get(&model.to_ascii_lowercase()));
            let exp_hash = fill_plan.map(|(hash, _)| *hash);
            if fill_plans.is_some() && ps::eq(&status, "built") {
                if !ps::exists(&plan_path) {
                    let m = self.m_mut(&model);
                    m["status"] = json!("failed");
                    m["error"] = json!("built model missing plan.json on batch retry");
                    models.push(json!({ "model": model, "status": "failed", "error": m["error"] }));
                    self.save_state()?;
                    continue;
                }
                let plan_bytes = std::fs::read(&plan_path)?;
                let cur_hash = crate::canon::sha256_hex(&plan_bytes);
                if exp_hash.is_some_and(|exp| !exp.is_empty() && cur_hash != exp)
                    || cur_hash != s(&self.m(&model)["plan_hash"])
                {
                    let m = self.m_mut(&model);
                    m["status"] = json!("failed");
                    m["error"] = json!("plan changed after build");
                    models.push(json!({ "model": model, "status": "failed", "error": m["error"] }));
                    self.save_state()?;
                    continue;
                }
                let Some(saved) = self.m(&model)["fill_jobs"].as_array().filter(|arr| !arr.is_empty()).cloned() else {
                    let m = self.m_mut(&model);
                    m["status"] = json!("failed");
                    m["error"] = json!("built model lacks saved fill_jobs for batch replay");
                    models.push(json!({ "model": model, "status": "failed", "error": m["error"] }));
                    self.save_state()?;
                    continue;
                };
                for job in &saved {
                    self.refresh_fill_job(&model, &s(&job["id"]))?;
                }
                jobs.extend(saved);
                models.push(json!({ "model": model, "status": "built", "error": Value::Null }));
                continue;
            }
            let eligible_status = if fill_plans.is_some() {
                ps::is_in(&status, &["brief", "planned", "failed"])
            } else {
                ps::is_in(&status, &["brief", "planned"])
            };
            if !ps::exists(&plan_path) || !eligible_status {
                if fill_plans.is_some() {
                    bail!("fill permit for `{model}` no longer has an eligible plan");
                }
                continue;
            }
            let res = self.build_model(&model, exp_hash, fill_plan.map(|(_, review)| review));
            jobs.extend(self.handle_apply_result(&model, res)?);
            let m = self.m(&model);
            models.push(json!({ "model": model, "status": m["status"], "error": m["error"] }));
            self.save_state()?;
        }
        self.save_state()?;
        self.out_last(&json!({ "jobs": jobs, "models": models }))
    }

    #[allow(clippy::too_many_arguments)]
    fn place_build_part(
        &mut self, model: &str, plan_hash: &str, part: &Value, plan: &Value, formal_model: bool,
        relation: &str, reference: &Value, batch: &mut BuildBatch,
    ) -> Result<()> {
        let id = s(&part["id"]);
        let key = self.part_op_key(model, plan_hash, "build-place", &id);
        let moved = truthy(&part["move"]);
        let mut fields = json!({
            "title": part["title"], "facet": part["facet"], "type": "model",
            "body": if formal_model { super::formal::initial_skeleton(part, plan) } else { "待写".to_string() },
        });
        if truthy(&part["emphasis"]) {
            fields["emphasis"] = part["emphasis"].clone();
        } else if derives(part) && !ps::eq(&line_of(part), "off") {
            fields["emphasis"] = json!("aside");
        }
        let bytes = ["title", "body"].iter().map(|field| fields[*field].as_str().map_or(0, str::len)).sum::<usize>();
        let reference_text = s(reference);
        let local_id = reference_text.split_once('#').filter(|(head, _)| *head == model)
            .map_or(reference_text.as_str(), |(_, id)| id);
        if !moved && relation != "before" && bytes > BUILD_BATCH_BYTES {
            bail!("model part {id} exceeds {BUILD_BATCH_BYTES} authored bytes");
        }
        if moved || relation == "before" || batch.ops.len() == BUILD_BATCH_ITEMS || batch.bytes + bytes > BUILD_BATCH_BYTES {
            self.flush_build_batch(model, batch)?;
        }
        let mut pending_anchor = batch.ops.iter().find(|op| op["part_id"].as_str() == Some(local_id))
            .map(|op| format!("@@{}", s(&op["client_ref"])));
        if relation == "after" && (pending_anchor.is_none() || batch.ops.iter().any(|op| {
            let args = &op["call"]["arguments"];
            args["kind"] == "direct" && args["at"].as_str() == pending_anchor.as_deref()
        })) {
            // An anchor outside the chunk may already have a Direct successor. Resolve it
            // after the earlier placements and keep insertions on the confirmed path.
            self.flush_build_batch(model, batch)?;
            pending_anchor = None;
        }
        let anchor = match pending_anchor.as_ref() {
            Some(anchor) => anchor.clone(),
            None => self.resolve(reference, model)?,
        };
        if anchor.is_empty() {
            bail!("model part {id} has no placement anchor");
        }
        let call = if moved {
            let at = self.id_address(model, &id);
            if at.is_empty() {
                bail!("model part {id} has no source address");
            }
            let mut args = json!({"at": at});
            args[relation] = json!(anchor);
            if ps::eq(&line_of(part), "main") {
                let tree = self.tree_addresses(&at)?;
                args["alone"] = json!(!tree.iter().any(|a| a.starts_with(&format!("{at}|"))));
            }
            json!({"tool": "move_card", "arguments": args})
        } else {
            if pending_anchor.is_some() && relation == "after" {
                fields["at"] = json!(anchor);
                fields["kind"] = json!("direct");
                json!({"tool": "create_successor", "arguments": fields})
            } else {
                self.create_part_call(fields, relation, &anchor)?
            }
        };
        if call["tool"] == "create_successor" && call["anchor_guard"].is_null() {
            batch.ops.push(json!({"part_id": id, "op_key": key, "client_ref": format!("p{}", batch.ops.len()), "call": call}));
            batch.bytes += bytes;
            return Ok(());
        }
        let address = self.write_part_op(model, &key, &id, call)?;
        if moved {
            let m = self.m_mut(model);
            m["moved"] = plus(&m["moved"], [json!(format!("{} -> {address}", s(&part["move"])))]);
        }
        Ok(())
    }

    /// `Build-Model`: validates the plan, builds the skeleton, writes setting.md,
    /// and returns the round-1 fill jobs.
    fn build_model(&mut self, model: &str, expected_plan_hash: Option<&str>, fill_review: Option<&Value>) -> Result<Vec<Value>> {
        let dir = self.dir(model);
        let plan_path = ps::join(&dir, "plan.json");
        let plan_bytes = std::fs::read(&plan_path)?;
        if plan_bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            let m = self.m_mut(model);
            m["status"] = json!("failed");
            m["error"] = json!("plan faults: plan.json has a UTF-8 BOM; write UTF-8 without BOM");
            return Ok(Vec::new());
        }
        let plan_hash = crate::canon::sha256_hex(&plan_bytes);
        if let Some(exp) = expected_plan_hash
            && !exp.is_empty()
            && plan_hash != exp
        {
            let m = self.m_mut(model);
            m["status"] = json!("failed");
            m["error"] = json!("plan changed between plan-status and apply");
            return Ok(Vec::new());
        }
        let plan: Value = serde_json::from_slice(&plan_bytes)
            .with_context(|| format!("{plan_path} is not valid JSON"))?;
        let same_plan = self.m(model)["plan_hash"].as_str() == Some(plan_hash.as_str());
        if self.m(model)["building"] == true && !same_plan {
            bail!("plan changed during an interrupted model build");
        }
        if same_plan {
            let pending = self.pending_build_ops(model)?;
            if !pending.is_empty() {
                self.finish_build_batch(model, &pending)?;
            }
            // A committed merge may already have shifted the placements below. Apply its
            // historical map before refreshing the IDs of those placements by identity.
            for merge in list(&plan["merge"]) {
                let key = self.part_op_key(model, &plan_hash, "merge-cleanup", &s(&merge["from"]));
                let op = self.m(model)["ops"][&key].clone();
                if !op.is_null() && op["complete"] != true
                    && let Some(receipt) = self.saved_part_replay(model, &key, &op)?
                {
                    self.finish_merge_receipt(model, &key, &op, &receipt)?;
                }
            }
            let mut ops = list(&plan["parts"]).into_iter().filter_map(|part| {
                let id = s(&part["id"]);
                let key = self.part_op_key(model, &plan_hash, "build-place", &id);
                let op = &self.m(model)["ops"][&key];
                (!op.is_null()).then_some((op["complete"] == true, id, key))
            }).collect::<Vec<_>>();
            // Reconcile the pending write's move map before resolving any completed Card identity.
            ops.sort_by_key(|(complete, _, _)| *complete);
            for (_, id, key) in ops {
                let at = self.finish_part_op(model, &key)?;
                self.m_mut(model)["ids"][&id] = json!(at);
            }
        }
        let st = self.model_of(&json!(model))?;
        let faults = self.test_plan(&plan, &st, model)?;
        if !faults.is_empty() {
            let m = self.m_mut(model);
            m["status"] = json!("failed");
            m["error"] = json!(format!("plan faults: {}", faults.join("; ")));
            return Ok(Vec::new());
        }
        // An accepted plan's source observations are recorded here too, so a run whose architect
        // skipped `validate` still keeps them.
        let plan_path = plan_path.clone();
        // R247: the accepted plan's source review is recorded beside the plan, and a written part
        // this build cannot account for keeps the model unbuilt.
        let reviewed = if let Some(review) = fill_review {
            review.clone()
        } else {
            let source_faults = self.record_source_faults(&plan, &plan_path);
            if !source_faults.is_empty() {
                let m = self.m_mut(model);
                m["status"] = json!("failed");
                m["error"] = json!(format!("source faults: {}", source_faults.join("; ")));
                return Ok(Vec::new());
            }
            let (review, review_faults) = self.source_review(&plan, model, &plan_path);
            if !review_faults.is_empty() {
                let m = self.m_mut(model);
                m["status"] = json!("failed");
                m["error"] = json!(format!("source review: {}", review_faults.join("; ")));
                return Ok(Vec::new());
            }
            review
        };
        self.m_mut(model)["source_review"] = reviewed.clone();
        self.record_step(model, "source_review", reviewed);
        if ps::eq(&s(&plan["status"]), "skip") && !plan["status"].is_null() {
            self.m_mut(model)["status"] = json!("skipped");
            return Ok(Vec::new());
        }
        // The accepted plan's identity: a later completion verifier binds its own evidence to it.
        if !same_plan {
            let m = self.m_mut(model);
            m["build_renames"] = json!({});
            m["merge_sources"] = json!({});
        }
        self.m_mut(model)["moved"] = json!([]);
        self.m_mut(model)["plan_hash"] = json!(plan_hash);
        self.m_mut(model)["building"] = json!(true);
        self.m_mut(model)["plan"] = json!({"path":plan_path,"sha256":plan_hash});
        self.record_step(model, "plan", json!({"plan":plan_path,"plan_hash":plan_hash,"faults":0,"level":plan["level"]}));
        self.m_mut(model)["level"] = plan["level"].clone();
        let mut parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
        // An empirical part rests on what its role names (an estimate on its specification, a variant
        // on its base, a test on its assumption): the compiler writes those Links itself.
        let empirical = super::empirical::is_empirical(&plan);
        if empirical {
            for p in parts.iter_mut() {
                let mut rests: Vec<Value> = list(&p["rests"]).into_iter().cloned().collect();
                for (id, why) in super::empirical::role_rests(p) {
                    if !rests.iter().any(|r| ps::eq(&s(&ps::at(&pipe(r), 0)), &id)) {
                        rests.push(json!([id, why]));
                    }
                }
                p["rests"] = Value::Array(rests);
            }
        }
        let is_math_unit = is_math_unit_structure(&st);
        let formal_model = super::formal::is_formal_model(&plan, is_math_unit);
        let mut known: CiMap<Value> = CiMap::new();
        for p in list(&st["parts"]) {
            known.insert(&s(&p["address"]), p.clone());
        }
        // Preserve already-allocated live archive addresses on retry so an interrupted build does
        // not orphan Cards and allocate duplicates (Astra H8).
        let prev_ids = if same_plan { self.m(model)["ids"].as_object().cloned().unwrap_or_default() } else { Map::new() };
        let live_addrs = if same_plan && !prev_ids.is_empty() { self.tree_addresses(model)? } else { HashSet::new() };
        let own_prefix = format!("{}|", model.to_lowercase());
        let mut reused: HashSet<String> = HashSet::new();
        let mut ids = Map::new();
        let mut titles = Map::new();
        let mut facets = Map::new();
        for p in &parts {
            let id = s(&p["id"]);
            let r = ref_of(p);
            let key = self.part_op_key(model, &plan_hash, "build-place", &id);
            let placed = same_plan && self.m(model)["ops"][&key]["complete"] == true;
            if let Some(prev_addr) = prev_ids.get(&id).and_then(Value::as_str)
                && (placed || (r == "new" && prev_addr.to_lowercase().starts_with(&own_prefix)))
                && live_addrs.contains(prev_addr)
            {
                ids.insert(id.clone(), json!(prev_addr));
                if r == "move" {
                    let moved = json!(format!("{} -> {prev_addr}", s(&p["move"])));
                    let m = self.m_mut(model);
                    m["moved"] = plus(&m["moved"], [moved]);
                }
                reused.insert(id.clone());
            } else if r != "new" {
                let address = self.resolve(&Value::String(s(&p[r])), model)?;
                let address = if r == "take" && s(&p[r]).contains('#') { address } else {
                    self.build_address(model, &address)
                };
                ids.insert(id.clone(), json!(address));
            } else {
                ids.insert(id.clone(), Value::Null);
            }
            let was = ids.get(&id).and_then(Value::as_str).and_then(|a| known.get(a));
            let pick = |field: &str| {
                if truthy(&p[field]) {
                    p[field].clone()
                } else if let Some(w) = &was {
                    w[field].clone()
                } else {
                    json!("")
                }
            };
            titles.insert(id.clone(), pick("title"));
            facets.insert(id, pick("facet"));
        }
        {
            let m = self.m_mut(model);
            m["ids"] = Value::Object(ids);
            m["titles"] = Value::Object(titles);
            m["facets"] = Value::Object(facets);
        }
        // Material of merged parts goes into the job of the part that takes it in.
        for mg in list(&plan["merge"]) {
            let original = s(&mg["from"]);
            let mut card = self.m(model)["merge_sources"][&original].clone();
            if card.is_null() {
                let from = self.build_address(model, &original);
                let live = self.card(&json!(from))?;
                card = json!({"title": live["title"], "body": live["body"]});
                self.m_mut(model)["merge_sources"][&original] = card.clone();
            }
            if let Some(into) = parts.iter_mut().find(|p| !p["id"].is_null() && ps::eq(&s(&p["id"]), &s(&mg["into"])) && !mg["into"].is_null())
            {
                let merged = format!("[[{}]] {}\n{}", s(&mg["from"]), s(&card["title"]), s(&card["body"]));
                let joined = [into["old"].clone(), json!(merged)].into_iter().filter(truthy).map(|v| s(&v)).collect::<Vec<_>>().join("\n\n");
                into["old"] = json!(joined);
            }
        }
        let defer_formal_level = formal_model && !list(&st["parts"]).is_empty();
        let mut edit = json!({ "at": model });
        if !defer_formal_level {
            edit["level"] = plan["level"].clone();
        }
        if truthy(&plan["title"]) {
            edit["title"] = plan["title"].clone();
        } else {
            let card = self.card(&json!(model))?;
            if let Some(title) = cleared_title(&s(&card["title"])) {
                // A unit skeleton's title (`4.1 幂法则：待写`) never survives a build the architect left untitled.
                edit["title"] = json!(title);
                edit["base"] = json!(edit_base(&card)?);
            }
        }
        if edit.as_object().is_some_and(|o| o.len() > 1) {
            self.edits(vec![json!({ "tool": "edit_card", "arguments": edit })])?;
        }

        // Main line, in build order. A new part goes before the next kept part, or after the last one.
        let main: Vec<usize> = (0..parts.len()).filter(|&i| ps::eq(&line_of(&parts[i]), "main")).collect();
        let mut batch = BuildBatch::default();
        let mut previous: Option<usize> = None;
        for (k, &index) in main.iter().enumerate() {
            let part = &parts[index];
            let id = s(&part["id"]);
            if !truthy(&part["existing"]) && !reused.contains(&id) {
                let anchor = main[k + 1..].iter().find(|&&i| truthy(&parts[i]["existing"]));
                let (relation, anchor) = if let Some(&kept) = anchor {
                    ("before", parts[kept]["id"].clone())
                } else if let Some(prev) = previous {
                    ("after", parts[prev]["id"].clone())
                } else {
                    ("side_of", json!(model))
                };
                self.place_build_part(model, &plan_hash, part, &plan, formal_model, relation, &anchor, &mut batch)?;
            }
            previous = Some(index);
        }
        // Side parts follow their placement dependencies before off parts are filed at the head.
        let side_order = super::formal::side_placement_order(&parts)
            .map_err(|stuck| anyhow::anyhow!("placement cycle in side parts: {}", stuck.join(", ")))?;
        for i in side_order {
            let part = &parts[i];
            if truthy(&part["existing"]) || reused.contains(&s(&part["id"])) {
                continue;
            }
            let (relation, anchor) = if formal_model && truthy(&part["after"]) {
                ("after", &part["after"])
            } else {
                ("side_of", &part["of"])
            };
            self.place_build_part(model, &plan_hash, part, &plan, formal_model, relation, anchor, &mut batch)?;
        }
        for part in &parts {
            if ps::eq(&line_of(part), "off") && !truthy(&part["existing"]) && !reused.contains(&s(&part["id"])) {
                self.place_build_part(model, &plan_hash, part, &plan, formal_model, "side_of", &json!(model), &mut batch)?;
            }
        }
        self.flush_build_batch(model, &mut batch)?;
        // Merged parts: only a part without successors can go (a delete takes its successors with it).
        for mg in list(&plan["merge"]) {
            let original = s(&mg["from"]);
            let key = self.part_op_key(model, &plan_hash, "merge-cleanup", &original);
            if self.m(model)["ops"][&key]["complete"] == true {
                continue;
            }
            let op = &self.m(model)["ops"][&key];
            let from = op["call"]["arguments"]["at"].as_str().map(str::to_owned)
                .unwrap_or_else(|| self.build_address(model, &original));
            let set = self.tree_addresses(model)?;
            if !set.contains(&from) {
                bail!("merge source {from} is missing from the tree of {model}");
            }
            if Self::has_successors(&from, &set)? {
                let note = format!("not merged: {from} has successors");
                let m = self.m_mut(model);
                m["notes"] = plus(&m["notes"], [json!(note)]);
                continue;
            }
            if self.m(model)["ops"][&key].is_null() {
                let source = self.card(&json!(from))?;
                if source["address"].as_str() != Some(from.as_str()) {
                    bail!("could not read merge source {from}");
                }
                let source_id = source["card_id"].as_str().filter(|id| !id.is_empty())
                    .context("merge source has no Card id")?;
                let into = self.resolve(&mg["into"], model)?;
                let target = self.card(&json!(into))?;
                let target_id = target["card_id"].as_str().filter(|id| !id.is_empty())
                    .context("merge target has no Card id")?;
                self.m_mut(model)["ops"][&key] = json!({
                    "part_id": mg["into"], "source_id": source_id, "target_id": target_id,
                    "call": {"tool": "delete_card", "arguments": {"at": from, "into": into}},
                });
                self.save_state()?;
            }
            let op = self.m(model)["ops"][&key].clone();
            let receipt = self.part_op_receipt(model, &key, &op)?;
            // The run ledger follows the merge, so its receipts never name a Card that is gone.
            self.finish_merge_receipt(model, &key, &op, &receipt)?;
        }
        // A refilled part loses its body to the skeleton: keep the old body for the job that rewrites it.
        if !same_plan {
            self.m_mut(model)["old"] = json!({});
        }
        let refill: Vec<&Value> = parts.iter().filter(|p| {
            (truthy(&p["existing"]) || truthy(&p["move"])) && truthy(&p["refill"])
        }).collect();
        let mut refill_bases = CiMap::new();
        if !refill.is_empty() {
            let mut calls = Vec::new();
            for p in &refill {
                calls.push(("get_card", json!({ "at": self.resolve(&p["id"], model)? })));
            }
            let cards = self.reads(&calls)?;
            for (p, card) in refill.iter().zip(cards) {
                let id = s(&p["id"]);
                refill_bases.insert(&id, edit_base(&card)?.to_string());
                let body = s(&card["body"]);
                if truthy(&p["existing"]) && !body.trim().is_empty() && !TODO_BODY.is_match(&body)
                    && self.m(model)["old"][&id].is_null()
                {
                    self.m_mut(model)["old"][&id] = json!(body);
                }
            }
            self.save_state()?;
        }
        // Skeleton bodies, now that every address is final.
        let mut edits = Vec::new();
        let mut prev: Option<Value> = None;
        for p in &parts {
            if truthy(&p["take"]) {
                continue;
            }
            let address = self.resolve(&p["id"], model)?;
            let step_prev: Option<Value> = if formal_model && truthy(&p["after"]) {
                let aid = s(&p["after"]);
                parts.iter().find(|cand| ps::eq(&s(&cand["id"]), &aid)).cloned()
            } else {
                prev.clone()
            };
            if truthy(&p["existing"]) || truthy(&p["move"]) {
                let mut change = Map::new();
                change.insert("at".into(), json!(address));
                for f in ["title", "facet", "emphasis"] {
                    if truthy(&p[f]) {
                        change.insert(f.into(), p[f].clone());
                    }
                }
                if truthy(&p["refill"]) {
                    change.insert("body".into(), json!(self.skeleton(p, &plan, model, step_prev.as_ref(), is_math_unit)?));
                    change.insert("base".into(), json!(refill_bases.get(&s(&p["id"])).context("missing refill edit base")?));
                }
                if change.len() > 1 {
                    edits.push(json!({ "tool": "edit_card", "arguments": change }));
                }
            } else {
                edits.push(json!({ "tool": "edit_card", "arguments": { "at": address, "body": self.skeleton(p, &plan, model, step_prev.as_ref(), is_math_unit)? } }));
            }
            if ps::eq(&line_of(p), "main") {
                prev = Some(p.clone());
            }
        }
        let card = self.card(&json!(model))?;
        let structure = self.structure_list(&plan, model)?;
        let mut body = text::set_section(&s(&card["body"]), "结构", &structure);
        if empirical {
            let tables = self.tables_of(model);
            let resolve = |id: &str| self.resolve(&json!(id), model);
            for (name, content) in super::empirical::head_sections(&plan, &resolve, tables.as_ref())? {
                body = text::set_section(&body, &name, &format!("**{name}**\n{content}"));
            }
        } else if formal_model {
            let has_problem = zt_check::formal::section(&body, "问题").is_some()
                || body.lines().any(|l| {
                    let t = l.trim_start();
                    t.starts_with("问题：") || t.starts_with("问题:")
                });
            if !has_problem {
                let prompt_q = if truthy(&plan["card"]) {
                    s(&plan["card"])
                } else {
                    "待写（一句话说明本模型要回答的核心经济问题）。".to_string()
                };
                body = format!("**问题**\n{prompt_q}\n\n{body}");
            }
            let resolve = |id: &str| self.resolve(&json!(id), model);
            for (name, content) in super::formal::head_sections(&plan, &resolve)? {
                body = text::set_section(&body, &name, &format!("**{name}**\n{content}"));
            }
        }
        if let Some(with) = self.with_imports(&body, &plan, model)? {
            body = with;
        }
        if let Some(divisions) = divisions_section(&plan, |id| self.resolve(&json!(id), model))? {
            body = text::set_section(&body, "分部", &divisions);
        }
        let mut head_edit = json!({ "at": model, "body": body, "base": edit_base(&card)? });
        if defer_formal_level {
            head_edit["level"] = plan["level"].clone();
        }
        edits.push(json!({ "tool": "edit_card", "arguments": head_edit }));
        self.edits(edits)?;
        {
            let main_ids: Vec<Value> = main.iter().map(|&i| parts[i]["id"].clone()).collect();
            let derive_ids: Vec<Value> = parts.iter().filter(|p| derives(p)).map(|p| p["id"].clone()).collect();
            let m = self.m_mut(model);
            m["main"] = Value::Array(main_ids);
            m["derive"] = Value::Array(derive_ids);
            m["math_unit"] = json!(is_math_unit);
            m["status"] = json!("built");
        }

        // setting.md opens every DeepSeek job of this model, after the shared instructions.
        let formal = ps::eq(&s(&plan["level"]), "formal");
        let setting = main.first().map(|&i| parts[i].clone()).unwrap_or(Value::Null);
        let mut setting_text = if empirical {
            let tables = self.tables_of(model);
            let resolve = |id: &str| self.resolve(&json!(id), model);
            super::empirical::setting_text(&plan, model, &resolve, tables.as_ref())?
        } else if formal_model {
            let inv = self.inventory_of(model);
            let resolve = |id: &str| self.resolve(&json!(id), model);
            super::formal::setting_text(&plan, model, &resolve, inv.as_ref())?
        } else if formal {
            format!(
                "# 本模型的设定：[[{}]] {}\n\n{}\n\n{}\n",
                self.resolve(&setting["id"], model)?,
                s(&setting["title"]),
                s(&setting["spec"]),
                text::tables(&plan)
            )
        } else {
            format!("# 本模型（概念模型）：[[{model}]]\n\n{}\n", s(&plan["card"]))
        };
        if !formal_model {
            setting_text += &Self::assumption_address_table(&self.planned_assumptions(model, &plan)?);
        }
        util::write_text(ps::join(&dir, "setting.md"), &setting_text)?;

        // Round 1: ONE job per model holding the Model Card and every part that is not a Derivation
        // part, in build order, continuing the model's conversation (`<slug>:brief`, #194).
        let todo: Vec<Value> = parts
            .iter()
            .filter(|p| {
                !truthy(&p["take"])
                    && !derives(p)
                    && (!(truthy(&p["existing"]) || truthy(&p["move"])) || truthy(&p["refill"]))
                    && !(empirical && super::empirical::role(p) == Some(zt_check::empirical::EmpiricalRole::Variables))
            })
            .cloned()
            .collect();
        let head_job = self.fill_job(model, &plan, &todo)?;
        let jobs = vec![head_job];
        self.m_mut(model)["fill_jobs"] = Value::Array(jobs.clone());
        let fill_addresses = todo.iter().filter_map(|p| self.m(model)["ids"].get(s(&p["id"])).map(s)).collect::<Vec<_>>();
        self.record_step(
            model,
            "apply",
            json!({"plan_hash":plan_hash,"parts":parts.len(),"fill":fill_addresses,"jobs":jobs.len(),"faults":0}),
        );
        self.m_mut(model)["building"] = json!(false);
        Ok(jobs)
    }

    fn step_derive(&mut self) -> Result<()> {
        let mut jobs = Vec::new();
        for model in self.order() {
            let m = self.m(&model);
            if !ps::eq(&s(&m["status"]), "built") || list(&m["derive"]).is_empty() {
                continue;
            }
            let main_fallback: Vec<Value> = list(&self.m(&model)["main"]).into_iter().cloned().collect();
            // Branch-aware Derivation chains in build order (including split pieces via effective_plan_parts, Astra #7).
            let mut chains: Vec<Vec<Value>> = Vec::new();
            if let Ok(plan) = self.plan(&model) {
                let mut eff = plan.clone();
                eff["parts"] = Value::Array(self.effective_plan_parts(&model, &plan));
                for chain_ids in Self::plan_derivation_chains(&eff) {
                    let mut parts_in_chain = Vec::new();
                    for id in chain_ids {
                        if let Some(p) = self.plan_part(&model, &id)? {
                            parts_in_chain.push(p);
                        }
                    }
                    if !parts_in_chain.is_empty() {
                        chains.push(parts_in_chain);
                    }
                }
            } else {
                let mut ids: Vec<Value> = main_fallback;
                ids.push(json!(""));
                let mut chain = Vec::new();
                for id in ids {
                    let p = if truthy(&id) { self.plan_part(&model, &s(&id))? } else { None };
                    if let Some(p) = p.filter(derives) {
                        chain.push(p);
                        continue;
                    }
                    if !chain.is_empty() {
                        chains.push(std::mem::take(&mut chain));
                    }
                }
            }
            let before = jobs.len();
            // One job per model holds every chain in order, continuing the model's conversation (#194).
            let parts: Vec<Value> = chains.into_iter().flatten().collect();
            if !parts.is_empty() {
                let text = self.writer_packet(&model, &parts, true)?;
                let plan_ids = parts.iter().map(|part| part["id"].clone()).collect();
                let mut job = self.new_job(&model, "d", plan_ids, &text, "按以上说明完成你的推导分卡，最后每张分卡回复一行 JSON。")?;
                self.continue_model(&mut job, &model, &self.docs.fill)?;
                jobs.push(job);
            }
            let jobs_now = jobs.len() - before;
            self.m_mut(&model)["status"] = json!("derived");
            self.record_step(&model, "derive", json!({"jobs":jobs_now,"parts":list(&self.m(&model)["derive"]).len()}));
        }
        self.save_state()?;
        self.out_last(&json!({ "jobs": jobs }))
    }

    /// `review` (#194): one job per model. By default it continues the model's conversation, and its
    /// job file tells the reviewer to re-read the stored Derivation Cards from the archive instead of
    /// trusting its memory. With `-IndependentReview` the first round is a new conversation
    /// (`<slug>:review`) whose job file carries the Card bodies, and a later round continues it.
    fn step_review(&mut self, read_model: fn(&mut Self, &Value) -> Result<Value>) -> Result<()> {
        let mut jobs = Vec::new();
        let independent = self.p.independent_review;
        let mut covered_rereviews: Vec<(String, String)> = Vec::new();
        for model in self.order() {
            let status = s(&self.m(&model)["status"]);
            let is_empirical_model = ps::eq(&s(&self.m(&model)["level"]), "empirical");
            let is_formal_model_hint = ps::eq(&s(&self.m(&model)["level"]), "formal")
                && !truthy(&self.m(&model)["math_unit"]);
            // A model resumed for unwritten parts keeps its review unless it has resumed derivations,
            // still needs its first formal review, or carries outstanding rereview targets.
            let needs_first_formal_review = is_formal_model_hint
                && !ps::eq(&s(&self.m(&model)["status"]), "reviewed")
                && !self.m(&model)["steps"]["review"].is_object();
            let rereview_ids: Vec<String> = list(&self.state["rereview"])
                .into_iter()
                .filter_map(Value::as_str)
                .filter_map(rereview_entry_parts)
                .filter(|(m, _)| ps::eq(m, &model))
                .map(|(_, id)| id.to_string())
                .collect();
            let has_outstanding_rereview = !rereview_ids.is_empty();
            let empirical_ready = is_empirical_model
                && (list(&self.state["pending_reviews"]).into_iter().any(|p| {
                    p["review_kind"] == "empirical" && ps::eq(&s(&p["model"]), &model)
                }) || if self.p.changed {
                    has_outstanding_rereview && ps::is_in(&status, &["built", "derived", "reviewed"])
                } else {
                    ps::is_in(&status, &["built", "derived"])
                });
            if truthy(&self.m(&model)["resumed"])
                && !ps::eq(&status, "derived")
                && !needs_first_formal_review
                && !has_outstanding_rereview
                && !empirical_ready
            {
                continue;
            }
            let mut scheduled_evidence = false;
            if empirical_ready {
                let evidence_jobs = self.evidence_review_jobs(&model)?;
                scheduled_evidence = !evidence_jobs.is_empty();
                if scheduled_evidence && ps::eq(&status, "reviewed") {
                    let status = if list(&self.m(&model)["derive"]).is_empty() { "built" } else { "derived" };
                    self.m_mut(&model)["status"] = json!(status);
                }
                let covered = self.pending_empirical_ids(&model);
                for id in &rereview_ids {
                    if covered.contains(&ps::key(id)) {
                        covered_rereviews.push((model.clone(), id.clone()));
                    }
                }
                jobs.extend(evidence_jobs);
                if self.p.changed {
                    continue;
                }
            }
            let m = self.m(&model);
            let review_ready = if is_formal_model_hint {
                ps::is_in(&s(&m["status"]), &["built", "derived", "reviewed"])
            } else {
                (scheduled_evidence || ps::is_in(&s(&m["status"]), &["derived", "reviewed"]))
                    && !list(&m["derive"]).is_empty()
            };
            if !review_ready {
                continue;
            }
            let st = read_model(self, &json!(model))?;
            let is_formal_model = ps::eq(&s(&st["level"]), "formal") && !is_math_unit_structure(&st);
            let mut bodies: CiMap<Value> = CiMap::new();
            for p in list(&st["parts"]) {
                bodies.insert(&s(&p["address"]), p.clone());
            }
            // Only the model's own parts: a shared part belongs to its home model.
            let mut touched = Vec::new();
            let mut own = Vec::new();
            let mut src_by_addr: CiMap<Vec<String>> = CiMap::new();
            let mut review_parts = CiMap::new();
            for id in ps::keys(&self.m(&model)["ids"]) {
                let p = self.plan_part(&model, &id)?;
                if !p.as_ref().is_some_and(|p| truthy(&p["take"])) {
                    let addr = self.id_address(&model, &id);
                    if ps::is_in(&id, &rereview_ids) {
                        touched.push(addr.clone());
                    }
                    own.push(addr.clone());
                    if let Some(p) = p {
                        review_parts.insert(&addr, p.clone());
                        let spans: Vec<String> = pipe(&p["src"]).into_iter().map(s).filter(|x| !x.is_empty()).collect();
                        if !spans.is_empty() {
                            src_by_addr.insert(&addr, spans);
                        }
                    }
                }
            }
            // A round that continues a conversation re-reads the Cards from the archive (its memory may
            // hold an older body); a new conversation gets the bodies in its job file.
            let continuing = !independent || self.p.changed;
            let mut chains: Vec<(Vec<String>, String, String)> = Vec::new();
            for c in proof_chains(&st["build"]) {
                let parts: Vec<String> = pipe(&c["parts"]).into_iter().map(s).filter(|a| ps::is_in(a, &own)).collect();
                if parts.is_empty() {
                    continue;
                }
                if self.p.changed && !parts.iter().any(|a| ps::is_in(a, &touched)) {
                    continue;
                }
                chains.push((parts, s(&c["after"]), s(&c["before"])));
            }
            // Astra #3: for Level 2 formal models, explicitly assign every owned `结果` and `论证` card (so
            // Spence-style argument-only models and Result clauses receive their own verdicts too).
            let mut extra_claims: Vec<String> = Vec::new();
            if is_formal_model {
                let chain_set: BTreeSet<String> = chains.iter().flat_map(|(p, _, _)| p.iter().cloned()).collect();
                for o in list(&st["build"]["order"]) {
                    let addr = s(&o["address"]);
                    if !ps::is_in(&addr, &own) || chain_set.contains(&addr) {
                        continue;
                    }
                    let facet = s(&o["facet"]);
                    if matches!(
                        zt_check::formal::role_of(&facet),
                        Some(zt_check::formal::FormalRole::Result | zt_check::formal::FormalRole::Argument)
                    ) {
                        if self.p.changed && !ps::is_in(&addr, &touched) {
                            continue;
                        }
                        if !extra_claims.contains(&addr) {
                            extra_claims.push(addr);
                        }
                    }
                }
            }
            let before = jobs.len();
            // Collect all review units and chunk into <= 12 cards per job (proposal §8.6 / Astra #3).
            let mut all_targets: Vec<String> = Vec::new();
            for (parts, _, _) in &chains {
                for a in parts {
                    if !all_targets.contains(a) {
                        all_targets.push(a.clone());
                    }
                }
            }
            for a in &extra_claims {
                if !all_targets.contains(a) {
                    all_targets.push(a.clone());
                }
            }
            let chunk_size = if is_formal_model { 12 } else { all_targets.len().max(1) };
            for chunk in all_targets.chunks(chunk_size) {
                if chunk.is_empty() {
                    continue;
                }
                let chunk_vec: Vec<String> = chunk.to_vec();
                // Trim each chain strictly to this chunk's cards so continuing packets stay <= 12 cards (Astra M2).
                let chunk_chains: Vec<(Vec<String>, String, String)> = chains
                    .iter()
                    .filter_map(|(p, after, before)| {
                        let pts: Vec<String> = p.iter().filter(|a| chunk_vec.contains(a)).cloned().collect();
                        (!pts.is_empty()).then(|| (pts, after.clone(), before.clone()))
                    })
                    .collect();
                let (criteria, context) = if is_formal_model {
                    self.formal_review_context(&model, &st, &chunk_vec, &extra_claims, &review_parts)?
                } else {
                    (Vec::new(), String::new())
                };
                let seq = self.next_seq();
                let dir = self.dir(&model);
                let out = ps::join(&dir, &format!("review-{seq}.json"));
                let id = if independent {
                    if self.p.changed { format!("{}:review+{seq}", Self::slug(&model)) } else if jobs.len() == before { format!("{}:review", Self::slug(&model)) } else { format!("{}:review+{seq}", Self::slug(&model)) }
                } else {
                    format!("{}:r{seq}", Self::slug(&model))
                };
                let mut text = format!(
                    "# 复核任务 {id}\n\n结果文件: {out}\nMaxSteps: {}\n模型卡: [[{model}]]\n\r\n",
                    self.part_steps()
                );
                if is_formal_model {
                    text += "## 条款核对清单（形式模型必检，见 formal-models-proposal.md §8.6）\r\n\r\n";
                    text += "1. **条件完整性**：核对每个假设、参数限制、体制限定与关键词（如 separately、仅针对观测到的信号、实际发生收入）是否完整保留在结果卡 **陈述** 中，无遗漏条件。\r\n";
                    text += "2. **逻辑力度忠实度**：必要条件不得升级为充分或充要条件；存在性不得升级为唯一性；局部线性化结论不得升级为全局结论；猜想不得升级为定理；数值结果不得表述为解析定理。\r\n";
                    text += "3. **依据诚实度**：外部引证（如 [4]、在线补充材料）或启发式推导不得伪装为完整局部证明；启发式推导额外引入的强假设必须明示。\r\n\r\n";
                }
                if continuing {
                    text += CR;
                    text += &self.review_reread_text(&chunk_vec, &chunk_chains, &criteria, self.p.changed && is_formal_model)?;
                    let claim_addrs: Vec<&String> = chunk_vec.iter().filter(|a| extra_claims.contains(a)).collect();
                    if !claim_addrs.is_empty() {
                        text += "\r\n## 要复核的结果与论证分卡\r\n\r\n";
                        for a in claim_addrs {
                            let src_note = src_by_addr.get(a).map(|v| format!("（原书：{}）", v.join(", "))).unwrap_or_default();
                            text += &format!("- [[{a}]]{src_note}\r\n");
                        }
                    }
                } else {
                    text += CR;
                    let mut shown = chunk_vec.clone();
                    shown.extend(criteria.iter().cloned());
                    for (_, after, before) in &chunk_chains {
                        for (label, at) in [("链之前的分卡（推导从它出发）", after), ("链之后的分卡（它用推导的结果）", before)] {
                            if !at.is_empty() && !ps::is_in(at, &shown)
                                && let Some(b) = bodies.get(at).filter(|b| truthy(b))
                            {
                                shown.push(at.clone());
                                text += &format!("## {label}：[[{}]] {}\n\n{}\n\r\n", at, s(&b["title"]), s(&b["body"]));
                            }
                        }
                    }
                    for a in &chunk_vec {
                        let b = bodies.get(a).cloned().unwrap_or(Value::Null);
                        let src_note = src_by_addr.get(a).map(|v| format!("\n来源定位：{}\n", v.join(", "))).unwrap_or_default();
                        text += &format!("## 推导分卡 [[{a}]] {}{src_note}\n{}\n\r\n", s(&b["title"]), s(&b["body"]));
                    }
                }
                text += &context;
                let assigned_addrs = chunk_vec;
                let assigned_ids: Vec<String> = assigned_addrs
                    .iter()
                    .filter_map(|a| {
                        ps::keys(&self.m(&model)["ids"])
                            .into_iter()
                            .find(|id| ps::eq(&s(&self.m(&model)["ids"][id]), a))
                    })
                    .collect();
                let file = ps::join(&dir, &format!("review-{seq}.md"));
                util::write_text(&file, &text)?;
                let mut addr_to_id = Map::new();
                for (a, id_val) in assigned_addrs.iter().zip(assigned_ids.iter()) {
                    addr_to_id.insert(a.to_ascii_lowercase(), json!(id_val));
                }
                let mut job = json!({
                    "id": id,
                    "review_kind": "formal",
                    "output": out,
                    "addresses": assigned_addrs,
                    "files": [self.docs.review, ps::join(&dir, "setting.md"), file],
                    "prompt": format!("按以上说明复核这些分卡（含条款核对与推导核对），把结果写进 {out}，最后只回复一行 JSON。"),
                });
                let close_queued = strings(&self.state["close_rereview"]);
                let is_post_close = self.p.changed && assigned_ids.iter().any(|id| {
                    let key = format!("{model}#{id}");
                    ps::is_in(&key, &close_queued)
                });
                if is_post_close {
                    job["source_stage"] = json!("close");
                    job["post_close"] = json!(true);
                }
                if continuing {
                    let into = if independent { format!("{}:review", Self::slug(&model)) } else { format!("{}:brief", Self::slug(&model)) };
                    job["continue"] = json!(into);
                    job["fallback"] = json!([self.docs.review, ps::join(&dir, "setting.md"), file]);
                }
                let full_out = ps::full_name(&out);
                let mut pending: Vec<Value> = list(&self.state["pending_reviews"])
                    .into_iter()
                    .filter(|x| !ps::eq(&s(&x["output"]), &full_out))
                    .cloned()
                    .collect();
                let mut pending_entry = json!({
                    "output": full_out,
                    "model": model,
                    "round": seq,
                    "addresses": assigned_addrs,
                    "ids": assigned_ids,
                    "address_to_id": Value::Object(addr_to_id),
                });
                if self.p.changed && is_formal_model && !is_post_close {
                    pending_entry["r2_formal"] = json!(true);
                }
                if is_post_close {
                    pending_entry["source_stage"] = json!("close");
                    pending_entry["post_close"] = json!(true);
                }
                pending.push(pending_entry);
                self.state["pending_reviews"] = Value::Array(pending);
                covered_rereviews.extend(assigned_ids.into_iter().map(|id| (model.clone(), id)));
                jobs.push(job);
            }
            let scheduled = jobs.len() - before;
            // Never mark a model `reviewed` on a 0-job round unless it is a `-Changed` no-op
            // on an already-reviewed model (Astra H7).
            if !is_empirical_model
                && (scheduled > 0 || (self.p.changed && ps::eq(&s(&self.m(&model)["status"]), "reviewed")))
            {
                self.m_mut(&model)["status"] = json!("reviewed");
                self.record_step(&model, "review", json!({"jobs":scheduled,"changed":self.p.changed,"rounds":1}));
            }
        }
        for queue_key in ["rereview", "close_rereview"] {
            if let Some(entries) = self.state.get_mut(queue_key).and_then(Value::as_array_mut) {
                entries.retain(|entry| {
                    !entry.as_str().and_then(rereview_entry_parts).is_some_and(|(model, id)| {
                        covered_rereviews.iter().any(|(covered_model, covered_id)| {
                            ps::eq(covered_model, model) && ps::eq(covered_id, id)
                        })
                    })
                });
            }
        }
        self.save_state()?;
        self.out_last(&json!({ "jobs": jobs }))
    }

    /// The directed links used by both claim context and rereview routing.
    fn review_dependencies(&self, model: &str, st: &Value, parts: &CiMap<Value>) -> Vec<(String, String)> {
        let mut links = Vec::new();
        for relation in list(&st["relations"]) {
            links.push((s(&relation["from"]), s(&relation["to"])));
        }
        for (at, part) in parts.iter() {
            let mut refs: Vec<String> = super::formal::planned_relations(part, true)
                .into_iter().map(|(id, _)| id).collect();
            for field in ["criterion", "of", "after", "conditions", "assumptions"] {
                refs.extend(list(&part[field]).into_iter().map(s));
            }
            for justification in list(&part["justifications"]) {
                let loc = s(&justification["location"]);
                let force = s(&justification["force"]);
                let jref = s(&justification["ref"]);
                if loc.eq_ignore_ascii_case("local")
                    && !force.eq_ignore_ascii_case("omitted")
                    && !jref.is_empty()
                    && !jref.starts_with("inline:")
                    && !jref.starts_with('§')
                {
                    refs.push(jref);
                }
            }
            for reference in refs {
                if let Ok(target) = self.resolve(&json!(reference), model)
                    && !target.is_empty()
                {
                    links.push((at.clone(), target));
                }
            }
        }
        for chain in proof_chains(&st["build"]) {
            let steps = strings(&chain["parts"]);
            if let Some(first) = steps.first() {
                links.push((first.clone(), s(&chain["after"])));
            }
            for pair in steps.windows(2) {
                links.push((pair[1].clone(), pair[0].clone()));
            }
            if let Some(last) = steps.last() {
                links.push((s(&chain["before"]), last.clone()));
            }
        }
        links
    }

    fn formal_review_context(
        &mut self, model: &str, st: &Value, assigned: &[String], claims: &[String], parts: &CiMap<Value>,
    ) -> Result<(Vec<String>, String)> {
        let selected: Vec<Value> = assigned.iter().filter(|at| claims.contains(at))
            .filter_map(|at| parts.get(at).cloned()).collect();
        let links = self.review_dependencies(model, st, parts);
        let mut reachable = assigned.to_vec();
        let mut index = 0;
        while index < reachable.len() {
            for (from, to) in &links {
                if ps::eq(from, &reachable[index]) && !to.is_empty() && !ps::is_in(to, &reachable) {
                    reachable.push(to.clone());
                }
            }
            index += 1;
        }
        let mut criteria = Vec::new();
        let mut context = String::new();
        for at in &reachable[assigned.len()..] {
            let facet = parts.get(at).map(|p| s(&p["facet"])).unwrap_or_else(|| {
                list(&st["parts"]).into_iter().find(|p| ps::eq(&s(&p["address"]), at))
                    .map(|p| s(&p["facet"])).unwrap_or_default()
            });
            if zt_check::formal::role_of(&facet) == Some(zt_check::formal::FormalRole::Criterion) {
                let card = self.repair_card(st, at)?;
                context += &format!("\r\n### 只读判据 [[{at}]] {}\r\n\r\n{}\r\n", s(&card["title"]), s(&card["body"]));
                criteria.push(at.clone());
            }
        }
        let (_, appendix) = self.source_packet_with_limit(&selected, &Value::Null, Some(2400))?;
        context += &appendix;
        Ok((criteria, context))
    }

    /// The job text of a review that continues a conversation: the reviewer must read the stored Cards
    /// back from the archive, because the conversation's memory may hold a body a fix or split replaced.
    fn review_reread_text(
        &self, assigned: &[String], chains: &[(Vec<String>, String, String)], criteria: &[String], bulk: bool,
    ) -> Result<String> {
        let mut addresses = assigned.to_vec();
        let mut around: Vec<(&str, String)> = Vec::new();
        for (_, after, before) in chains {
            for (label, at) in [("链之前的分卡（推导从它出发）", after), ("链之后的分卡（它用推导的结果）", before)] {
                if !at.is_empty() && !ps::is_in(at, &addresses) {
                    addresses.push(at.clone());
                    around.push((label, at.clone()));
                }
            }
        }
        for at in criteria {
            if !ps::is_in(at, &addresses) {
                addresses.push(at.clone());
            }
        }
        let calls = if bulk {
            vec![json!({"tool": "get_cards", "arguments": {"addresses": addresses}})]
        } else {
            addresses.iter().map(|at| json!({"tool": "get_card", "arguments": {"at": at}})).collect()
        };
        let batch = serde_json::to_string(&calls)?;
        let mut text = format!(
            "先运行以下命令，从档案读回待复核分卡和相关分卡的当前正文。不要凭记忆复核。\r\n\r\n```powershell\r\n@'\r\n{batch}\r\n'@ | zt-digest call -\r\n```\r\n",
        );
        let mut listed = HashSet::new();
        if !chains.is_empty() {
            text += "\r\n## 要复核的推导分卡\r\n\r\n";
            for (parts, _, _) in chains {
                for at in parts {
                    if listed.insert(at) {
                        text += &format!("- [[{at}]]\r\n");
                    }
                }
            }
        }
        for (label, at) in around {
            text += &format!("\r\n## {label}：[[{at}]]\r\n");
        }
        Ok(text)
    }

    /// `Find-Owner`: the model and plan id of a part this batch built (never a shared part).
    fn find_owner(&mut self, address: &str) -> Result<Option<(String, String)>> {
        for model in self.order() {
            if let Some(found) = self.find_model_owner(&model, address)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Resolves a part address strictly within one named `model` (excluding taken shared parts).
    fn find_model_owner(&mut self, model: &str, address: &str) -> Result<Option<(String, String)>> {
        for id in ps::keys(&self.m(model)["ids"]) {
            let value = &self.m(model)["ids"][&id];
            if value.is_null() || !ps::eq(&s(value), address) {
                continue;
            }
            let p = self.plan_part(model, &id)?;
            if p.is_some_and(|p| truthy(&p["take"])) {
                continue;
            }
            return Ok(Some((model.to_string(), id)));
        }
        Ok(None)
    }

    /// `Find-Job`: the last job of the model that holds the id.
    fn find_job(&self, model: &str, id: &str) -> Option<String> {
        let mut found = None;
        for k in ps::keys(&self.state["jobs"]) {
            let j = &self.state["jobs"][&k];
            if j["round"] != "e" && ps::eq(&s(&j["model"]), model) && !j["model"].is_null() && ps::is_in(id, &strings(&j["ids"])) {
                found = Some(k);
            }
        }
        found
    }

    /// `Split-Part`: inserts the new parts after the part (on either `main` or a Side proof branch,
    /// preserving `id`'s `card_id` and middle-of-branch continuations per §8.5 Invariant 4),
    /// re-points downstream premise links (next step or parent Result endpoint), updates the 结构 list,
    /// and says what the conversation must do.
    fn split_part(&mut self, model: &str, id: &str, count: i64, cuts: &[Value], reason: &Value) -> Result<Follow> {
        let orig_part = self.plan_part(model, id)?;
        let is_side = orig_part
            .as_ref()
            .is_some_and(|p| ps::eq(&line_of(p), "side"));

        let at = self.id_address(model, id);
        let card = self.card(&json!(at))?;
        if at.is_empty() || card["address"].as_str() != Some(at.as_str()) {
            bail!("could not read split source {model}#{id}");
        }
        let derive = truthy(&card["facet"]) && ps::starts_with(&s(&card["facet"]), "推导");
        let main = strings(&self.m(model)["main"]);
        let main_index = ps::index_of(&main, id);
        let plan_hash = Self::file_hash(&ps::join(&self.dir(model), "plan.json"))?;
        let request = json!({"plan_sha256": plan_hash, "count": count, "cuts": cuts, "reason": reason});
        if self.m(model)["pending_splits"][id].is_null() {
            let next = if main_index >= 0 {
                main.get((main_index + 1) as usize).cloned()
            } else if is_side {
                let direct = s(&card["direct"]["address"]);
                ps::keys(&self.m(model)["ids"]).into_iter()
                    .find(|cand| !direct.is_empty() && ps::eq(&self.id_address(model, cand), &direct))
            } else {
                None
            };
            let base = id.split_once('~').map(|(base, _)| base).unwrap_or(id);
            let ids = (2..).map(|n| format!("{base}~{n}"))
                .filter(|new_id| self.m(model)["ids"].get(new_id.as_str()).is_none())
                .take((count - 1) as usize).collect::<Vec<_>>();
            let fin = if derive { text::result_of(&s(&card["body"])) } else { String::new() };
            self.m_mut(model)["pending_splits"][id] = json!({
                "request": request, "ids": ids, "next": next, "final_result": fin,
            });
            self.save_state()?;
        }
        let pending = self.m(model)["pending_splits"][id].clone();
        if pending["request"] != request {
            bail!("split request changed during an interrupted split of {model}#{id}");
        }
        let new = strings(&pending["ids"]);
        if new.len() != (count - 1) as usize {
            bail!("interrupted split of {model}#{id} has missing planned IDs");
        }
        let next = pending["next"].as_str();
        let fin = s(&pending["final_result"]);
        let cuts: Vec<Value> = cuts.iter().filter(|c| !c.is_null()).cloned().collect();
        let cut = |i: i64| if i >= 0 { cuts.get(i as usize).cloned().unwrap_or(Value::Null) } else { Value::Null };
        let mut prev_id = id.to_string();
        for (index, new_id) in new.iter().enumerate() {
            let k = index as i64 + 2;
            let mut facet = format!("{}（{k}/{count}）", s(&card["facet"]));
            if ps::len16(&facet) > 32 {
                facet = ps::cut16(&facet, 32);
            }
            let title = format!("{}（{k}/{count}）", s(&card["title"]));
            let is_argument = zt_check::formal::role_of(&facet) == Some(zt_check::formal::FormalRole::Argument);
            let init_split_body = if derive {
                format!("{SPLIT_DERIVATION_PURPOSE}**思路**\n待写\n\n**起点**\n- 待写\n\n**步骤**\n待写\n\n**结果**\n待写\n\n**解读**\n待写")
            } else if is_argument {
                "目标：待写。\n\n**依据**\n- 待写\n\n**论证**\n待写\n\n**结论**\n待写".to_string()
            } else {
                super::formal::initial_skeleton(&json!({ "facet": facet }), &json!({}))
            };
            let mut fields = Map::new();
            fields.insert("title".into(), json!(title));
            fields.insert("facet".into(), json!(facet));
            fields.insert("type".into(), json!("model"));
            fields.insert("body".into(), json!(init_split_body));
            if truthy(&card["emphasis"]) {
                fields.insert("emphasis".into(), card["emphasis"].clone());
            }

            let key = self.part_op_key(model, &plan_hash, "split-place", new_id);
            let address = if !self.m(model)["ops"][&key].is_null() {
                self.finish_part_op(model, &key)?
            } else {
                let (relation, anchor) = if let Some(next) = next {
                    ("before", self.id_address(model, next))
                } else {
                    ("after", self.id_address(model, &prev_id))
                };
                let call = self.create_part_call(Value::Object(fields), relation, &anchor)?;
                self.write_part_op(model, &key, new_id, call)?
            };
            self.m_mut(model)["ids"][new_id.as_str()] = json!(address);
            self.m_mut(model)["titles"][new_id.as_str()] = json!(title);
            let from = if truthy(&cut(k - 2)) { s(&cut(k - 2)) } else { "（上一张卡选定的中间结论）".into() };
            let to = if k == count {
                fin.clone()
            } else if truthy(&cut(k - 1)) {
                s(&cut(k - 1))
            } else {
                "（由你选定的中间结论）".into()
            };
            let prev_address = self.id_address(model, &prev_id);
            // The position line of 思路 comes from Update-ChainLines once every new part exists.
            let start = if derive {
                let inline_from = text::inline(&from);
                format!("{SPLIT_DERIVATION_PURPOSE}**思路**\n待写\n\n**起点**\n- 依赖上一步 [[{prev_address}]] 的结果：{inline_from}。\n\n**步骤**\n待写\n\n**结果**\n{to}\n\n**解读**\n待写")
            } else if is_argument {
                format!("目标：待写（接着 [[{prev_address}]] 确立后续结论）。\n\n**依据**\n- 依赖上一步 [[{prev_address}]]。\n\n**论证**\n待写\n\n**结论**\n待写")
            } else {
                format!("依赖上一步 [[{prev_address}]]：本卡接着上一张卡写。\n\n待写")
            };
            let mut added_entry = json!({
                "id": new_id, "facet": facet, "title": title, "derive": derive, "to": to,
                "line": if is_side { "side" } else { "main" },
                "spec": format!("接着 [[{prev_address}]] 写。"),
            });
            if derive && truthy(&cut(k - 2)) {
                added_entry["from"] = cut(k - 2);
            }
            if let Some(ref orig) = orig_part
                && !orig["src"].is_null()
            {
                added_entry["src"] = orig["src"].clone();
            }
            if is_side {
                added_entry["after"] = json!(prev_id);
            }
            self.m_mut(model)["added"][new_id.as_str()] = added_entry;
            // Persist the new ID and any renamed addresses immediately after archive allocation (Astra #2).
            self.save_state()?;
            let split_card = self.card(&json!(address))?;
            let current_body = split_card["body"].as_str().context("split Card read omitted its body")?;
            if check_split_skeleton_body(&address, current_body, &init_split_body, &start)? {
                self.edits(vec![json!({ "tool": "edit_card", "arguments": {
                    "at": address, "body": start, "base": edit_base(&split_card)?
                } })])?;
            }
            prev_id = new_id.clone();
            if main_index >= 0 && !main.contains(new_id) {
                let mut list_now: Vec<Value> = list(&self.m(model)["main"]).into_iter().cloned().collect();
                let at = (main_index + k - 1) as usize;
                if at > list_now.len() {
                    bail!("Exception calling \"Insert\" with \"2\" argument(s): \"Index must be within the bounds of the List.\"");
                }
                list_now.insert(at, json!(new_id));
                self.m_mut(model)["main"] = Value::Array(list_now);
            }
            if derive && !strings(&self.m(model)["derive"]).contains(new_id) {
                let m = self.m_mut(model);
                m["derive"] = plus(&m["derive"], [json!(new_id)]);
            }
        }
        let mut edits = Vec::new();
        let own_address = self.id_address(model, id);
        if derive && !cuts.is_empty() {
            // The part now ends at the first cut: its 结果 is the cut, and its 解读 must be written again.
            let card = self.card(&json!(own_address))?;
            let body = s(&card["body"]);
            let mut sections = text::split_sections(&body);
            for sec in &mut sections {
                if ps::eq(&sec.head, "结果") {
                    sec.lines = vec![s(&cuts[0])];
                }
                if ps::eq(&sec.head, "解读") {
                    sec.lines = vec!["待写".into()];
                }
            }
            edits.push(json!({ "tool": "edit_card", "arguments": { "at": own_address, "body": text::join_sections(&sections), "base": edit_base(&card)? } }));
        }
        if derive {
            let last = new.last().map(|n| self.id_address(model, n)).unwrap_or_default();
            if !last.is_empty() {
                let own_link = format!("[[{own_address}]]");
                let last_link = format!("[[{last}]]");
                let premise_cues = ["依赖", "基于", "沿用", "用到", "代入", "上一步", "起点", "依据", "由"];
                let dep_cues = ["依赖", "基于", "沿用", "用到", "由"];
                // Rewrite downstream premise references across ALL owned non-`take` cards of this
                // model (both the immediate `next` step AND any other downstream consumer in the
                // model), skipping imported `take` cards and keeping `见 [[own_address]]` route roots
                // intact (Astra H9).
                for cand_id in ps::keys(&self.m(model)["ids"]) {
                    if ps::eq(&cand_id, id) || new.iter().any(|n| ps::eq(n, &cand_id)) {
                        continue;
                    }
                    if self.plan_part(model, &cand_id)?.is_some_and(|p| truthy(&p["take"])) {
                        continue;
                    }
                    let is_next = next.is_some_and(|n| ps::eq(n, &cand_id));
                    let cand_at = self.m(model)["ids"][&cand_id].clone();
                    if let Ok(cand_card) = self.card(&cand_at) {
                        let cues: &[&str] = if is_next { &premise_cues } else { &dep_cues };
                        let old_body = s(&cand_card["body"]);
                        let body = old_body
                            .split('\n')
                            .map(|line| {
                                if line.contains(&own_link)
                                    && !line.contains(&format!("见 {own_link}"))
                                    && cues.iter().any(|cue| line.contains(cue))
                                {
                                    line.replace(&own_link, &last_link)
                                } else {
                                    line.to_string()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\n");
                        if body != old_body {
                            edits.push(json!({
                                "tool": "edit_card",
                                "arguments": { "at": cand_at, "body": body, "base": edit_base(&cand_card)? }
                            }));
                        }
                    }
                }
            }
        }
        // the 结构 list names the new parts right after the part they continue
        let head = self.card(&json!(model))?;
        let mut lines: Vec<String> = s(&head["body"]).replace('\r', "").split('\n').map(str::to_string).collect();
        let link = format!("[[{own_address}]]");
        let at = lines.iter().rposition(|l| l.contains(&link) && LIST_ITEM.is_match(l));
        if let Some(at) = at {
            let added: Vec<String> = new
                .iter()
                .filter(|n| {
                    let link = format!("[[{}]]", self.id_address(model, n));
                    !lines.iter().any(|line| LIST_ITEM.is_match(line) && line.contains(&link))
                })
                .map(|n| {
                    let a = &self.m(model)["added"][n];
                    format!("- {} [[{}]]：{}", s(&a["facet"]), self.id_address(model, n), s(&a["title"]))
                })
                .collect();
            lines.splice(at + 1..at + 1, added);
            edits.push(json!({ "tool": "edit_card", "arguments": { "at": model, "body": lines.join("\n"), "base": edit_base(&head)? } }));
        }
        self.edits(edits)?;
        if pending["finished"] != true {
            let m = self.m_mut(model);
            m["split"] = json!(ps::int(&m["split"]).unwrap_or(0) + 1);
            m["pending_splits"][id]["finished"] = json!(true);
        }
        self.record_step(model, "split", json!({"id":id,"parts":count,"added":new.len()}));
        let reviewable = derive || ps::eq(&s(&self.m(model)["level"]), "empirical")
            || matches!(zt_check::formal::role_of(&s(&card["facet"])), Some(
                zt_check::formal::FormalRole::Argument | zt_check::formal::FormalRole::Result
            ));
        let mut again = Vec::new();
        if reviewable {
            again.push(json!(format!("{model}#{id}")));
            again.extend(new.iter().map(|n| json!(format!("{model}#{n}"))));
        }
        let rereview = strings(&self.state["rereview"]);
        self.state["rereview"] = plus(&self.state["rereview"], again.into_iter().filter(|v| !rereview.contains(&s(v))));
        // The repair owns the new pieces. The original writer's allow file is historical.
        let job = self.find_job(model, id);
        let own_address = self.id_address(model, id);
        let reason_text = if truthy(reason) { format!("（{}）", s(reason)) } else { String::new() };
        let mut text = format!("## 修正：[[{own_address}]]\n\n### 拆分要求\n\n拆成 {count} 张{reason_text}\n\n");
        let upto = if derive && !cuts.is_empty() { text::inline(&s(&cuts[0])) } else { "你选的中间结论".into() };
        text += &format!("- [[{own_address}]]：只写到 {upto}。{}\n", if derive { "它的解读已清空：按新的结果重写。" } else { "" });
        if derive {
            text += "- 每张推导分卡写自己的思路、说明和解读。思路的位置行由脚本写好，原样保留。\n";
        }
        for n in &new {
            let a = self.m(model)["added"][n].clone();
            let to = if truthy(&a["to"]) { text::inline(&s(&a["to"])) } else { "你选的中间结论".into() };
            text += &format!("- [[{}]]：{}，从上一张的结果写到 {to}。标题可改成本卡的结论。\n", self.id_address(model, n), s(&a["title"]));
        }
        let mut ids = vec![id.to_string()];
        ids.extend(new);
        Ok(Follow { model: model.to_string(), job, text, ids, cards: Vec::new(), fault_kinds: Vec::new() })
    }

    fn validate_empirical_review_receipt(receipt: &Value, expected: &[String]) -> Result<()> {
        let count = |name: &str| {
            receipt[name].as_u64().with_context(|| format!("{name} must be a nonnegative integer"))
        };
        let checked = count("checked")?;
        let fixed = count("fixed")?;
        let open = count("open")?;
        let notes = receipt["notes"].as_str().context("notes must be a string")?;
        let distinct = expected.iter().map(|at| ps::key(at)).collect::<HashSet<_>>().len() as u64;
        if checked != distinct {
            bail!("checked {checked} cards, expected {distinct} distinct assigned addresses");
        }
        if fixed > checked || open > checked - fixed {
            bail!("fixed plus open exceeds checked");
        }
        if open > 0 {
            if notes.trim().is_empty() {
                bail!("notes must explain the {open} open cards");
            }
            bail!("{open} cards still open: {notes}");
        }
        if let Some(reason) = super::empirical::unresolved_receipt_note(notes) {
            bail!("empirical receipt reports open: 0 but {reason}: {notes}");
        }
        Ok(())
    }

    fn audit_and_collect_reviews(&mut self, strict: bool) -> Result<(Vec<String>, Vec<Value>, Vec<Action>, Vec<String>, [usize; 3])> {
        let mut audit_errors: Vec<String> = Vec::new();
        let mut orphans: Vec<Value> = Vec::new();
        let mut actions: Vec<Action> = Vec::new();
        let mut consumed: Vec<String> = Vec::new();
        let mut counts = [0usize; 3]; // ok, fix, split
        let already_done = strings(&Value::Array(list(&self.state["reviews"]).into_iter().cloned().collect()));

        struct Target {
            output: String,
            model: Option<String>,
            empirical: bool,
            r2_formal: bool,
            expected: Vec<String>,
            address_to_id: HashMap<String, String>,
        }
        let mut targets: Vec<Target> = Vec::new();
        let mut models_with_pending: HashSet<String> = HashSet::new();
        for p in list(&self.state["pending_reviews"]) {
            let output = s(&p["output"]);
            let empirical = p["review_kind"] == "empirical";
            if empirical && output.is_empty() {
                audit_errors.push(format!("{}: empirical review assignment has no receipt path", s(&p["id"])));
            }
            if output.is_empty() || ps::is_in(&output, &already_done) {
                continue;
            }
            let model = s(&p["model"]);
            if !model.is_empty() {
                models_with_pending.insert(model.to_ascii_lowercase());
            }
            let expected = list(&p["addresses"]).into_iter().map(s).filter(|a| !a.is_empty()).collect();
            let mut address_to_id = HashMap::new();
            if let Some(obj) = p["address_to_id"].as_object() {
                for (k, v) in obj {
                    if let Some(id_s) = v.as_str() {
                        address_to_id.insert(k.to_ascii_lowercase(), id_s.to_string());
                    }
                }
            }
            targets.push(Target {
                output,
                model: (!model.is_empty()).then_some(model),
                empirical,
                r2_formal: p["r2_formal"] == true,
                expected,
                address_to_id,
            });
        }
        for model in self.order() {
            // In strict mode, ignore unassigned stray `review-*.json` files if this model already tracks `pending_reviews`.
            if strict && models_with_pending.contains(&model.to_ascii_lowercase()) {
                continue;
            }
            let dir = self.dir(&model);
            for name in ps::child_files(&dir, "review-", ".json") {
                let full = ps::full_name(&ps::join(&dir, &name));
                if ps::is_in(&full, &already_done) || targets.iter().any(|t| ps::eq(&t.output, &full)) {
                    continue;
                }
                targets.push(Target {
                    output: full,
                    model: Some(model.clone()),
                    empirical: false,
                    r2_formal: false,
                    expected: Vec::new(),
                    address_to_id: HashMap::new(),
                });
            }
        }

        let mut action_keys: Vec<(String, String)> = Vec::new();
        for t in targets {
            let path = std::path::Path::new(&t.output);
            if !path.is_file() {
                if strict || t.empirical || !t.expected.is_empty() {
                    audit_errors.push(format!(
                        "{}: missing review file {}",
                        t.model.as_deref().unwrap_or("review"),
                        t.output
                    ));
                }
                continue;
            }
            let parsed = match util::read_json(&t.output) {
                Ok(v) => v,
                Err(e) => {
                    let msg = format!("{}: invalid JSON in {}: {e:#}", t.model.as_deref().unwrap_or("review"), t.output);
                    if strict || t.empirical {
                        audit_errors.push(msg);
                    } else {
                        orphans.push(json!(msg));
                    }
                    continue;
                }
            };
            if t.empirical {
                match Self::validate_empirical_review_receipt(&parsed, &t.expected) {
                    Ok(()) => consumed.push(t.output),
                    Err(err) => audit_errors.push(format!(
                        "{}: invalid empirical review receipt {}: {err:#}",
                        t.model.as_deref().unwrap_or("review"),
                        t.output,
                    )),
                }
                continue;
            }
            let Some(items) = parsed.as_array() else {
                let msg = format!("{}: review JSON must be a list: {}", t.model.as_deref().unwrap_or("review"), t.output);
                if strict {
                    audit_errors.push(msg);
                } else {
                    orphans.push(json!(msg));
                }
                continue;
            };
            let mut file_ok = true;
            let mut seen_addrs: Vec<String> = Vec::new();
            for (idx, v) in items.iter().enumerate() {
                let Some(obj) = v.as_object() else {
                    if strict {
                        audit_errors.push(format!("{}: entry {idx} in {} is not an object", t.model.as_deref().unwrap_or("review"), t.output));
                        file_ok = false;
                    }
                    continue;
                };
                let addr = obj.get("address").and_then(Value::as_str).map(str::trim).unwrap_or("").to_string();
                let verdict_str = obj.get("verdict").and_then(Value::as_str).unwrap_or("");
                if addr.is_empty() || !matches!(verdict_str, "ok" | "fix" | "split") {
                    if strict {
                        audit_errors.push(format!(
                            "{}: malformed verdict entry {idx} in {} (address={addr:?}, verdict={verdict_str:?})",
                            t.model.as_deref().unwrap_or("review"),
                            t.output
                        ));
                        file_ok = false;
                    }
                    continue;
                }
                if seen_addrs.iter().any(|x| ps::eq(x, &addr)) {
                    if strict {
                        audit_errors.push(format!("{}: duplicate verdict for `{addr}` in {}", t.model.as_deref().unwrap_or("review"), t.output));
                        file_ok = false;
                    }
                    continue;
                }
                seen_addrs.push(addr.clone());
                if !t.expected.is_empty() && !t.expected.iter().any(|e| ps::eq(e, &addr)) {
                    if strict {
                        audit_errors.push(format!("{}: unexpected address `{addr}` in {}", t.model.as_deref().unwrap_or("review"), t.output));
                        file_ok = false;
                    } else {
                        orphans.push(json!(addr));
                    }
                    continue;
                }
                match verdict_str {
                    "ok" => counts[0] += 1,
                    "fix" | "split" => {
                        if verdict_str == "fix" {
                            counts[1] += 1;
                        } else {
                            counts[2] += 1;
                        }
                        let reason_ok = obj.get("reason").and_then(Value::as_str).is_some_and(|r| !r.trim().is_empty());
                        if strict && !reason_ok {
                            audit_errors.push(format!("{}: `{addr}` verdict `{verdict_str}` is missing a non-empty `reason` in {}", t.model.as_deref().unwrap_or("review"), t.output));
                            file_ok = false;
                            continue;
                        }
                        let mut parts_n = 0i64;
                        let mut cuts_vec: Vec<Value> = Vec::new();
                        if verdict_str == "split" {
                            let p_ok = obj.get("parts").and_then(Value::as_i64).filter(|n| *n >= 2);
                            if strict && p_ok.is_none() {
                                audit_errors.push(format!("{}: `{addr}` split requires integer `parts >= 2` in {}", t.model.as_deref().unwrap_or("review"), t.output));
                                file_ok = false;
                                continue;
                            }
                            parts_n = p_ok.unwrap_or_else(|| ps::int(&v["parts"]).unwrap_or(0));
                            let cuts_arr = obj.get("cuts").and_then(Value::as_array);
                            let expected_cuts = usize::try_from(parts_n.saturating_sub(1)).unwrap_or(0);
                            let cuts_valid = cuts_arr.is_some_and(|arr| {
                                arr.len() == expected_cuts
                                    && arr.iter().all(|c| c.as_str().is_some_and(|cs| !cs.trim().is_empty()))
                            });
                            if strict && !cuts_valid {
                                audit_errors.push(format!("{}: `{addr}` split with parts={parts_n} requires {expected_cuts} non-empty `cuts` in {}", t.model.as_deref().unwrap_or("review"), t.output));
                                file_ok = false;
                                continue;
                            }
                            if let Some(arr) = cuts_arr {
                                cuts_vec = arr.clone();
                            }
                        }
                        let owner = match &t.model {
                            Some(m) => {
                                if let Some(mapped_id) = t.address_to_id.get(&addr.to_ascii_lowercase()) {
                                    let exists = !self.m(m)["ids"][mapped_id].is_null();
                                    let is_take = self.plan_part(m, mapped_id)?.is_some_and(|p| truthy(&p["take"]));
                                    if exists && !is_take {
                                        Some((m.clone(), mapped_id.clone()))
                                    } else {
                                        None
                                    }
                                } else {
                                    self.find_model_owner(m, &addr)?
                                }
                            }
                            None => self.find_owner(&addr)?,
                        };
                        match owner {
                            Some((owner_model, id)) => {
                                if action_keys.iter().any(|(m, i)| ps::eq(m, &owner_model) && ps::eq(i, &id)) {
                                    if strict {
                                        audit_errors.push(format!("{owner_model}: conflicting verdicts for part `{id}` (`{addr}`)"));
                                        file_ok = false;
                                    }
                                    continue;
                                }
                                action_keys.push((owner_model.clone(), id.clone()));
                                actions.push(Action {
                                    model: owner_model,
                                    id,
                                    verdict: verdict_str.to_string(),
                                    parts: parts_n,
                                    cuts: cuts_vec,
                                    reason: v["reason"].clone(),
                                    r2_formal: t.r2_formal,
                                });
                            }
                            None => {
                                let msg = format!("{}: `{addr}` is not owned by this model/batch", t.model.as_deref().unwrap_or("review"));
                                if strict {
                                    audit_errors.push(msg);
                                    file_ok = false;
                                } else {
                                    orphans.push(json!(addr));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            for exp in &t.expected {
                if !seen_addrs.iter().any(|x| ps::eq(x, exp)) {
                    audit_errors.push(format!(
                        "{}: omitted assigned address `{exp}` in {}",
                        t.model.as_deref().unwrap_or("review"),
                        t.output
                    ));
                    file_ok = false;
                }
            }
            if file_ok {
                consumed.push(t.output);
            }
        }
        Ok((audit_errors, orphans, actions, consumed, counts))
    }

    fn consume_reviews(&mut self, consumed: &[String]) {
        if consumed.is_empty() {
            return;
        }
        let mut reviews: Vec<Value> = list(&self.state["reviews"]).into_iter().cloned().collect();
        for path in consumed {
            if !reviews.iter().any(|r| ps::eq(&s(r), path)) {
                reviews.push(json!(path));
            }
        }
        self.state["reviews"] = Value::Array(reviews);
        let (accepted, remaining): (Vec<Value>, Vec<Value>) = list(&self.state["pending_reviews"])
            .into_iter()
            .cloned()
            .partition(|p| consumed.iter().any(|c| ps::eq(&s(&p["output"]), c)));
        self.state["pending_reviews"] = Value::Array(remaining);
        let mut by_model: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for p in accepted.into_iter().filter(|p| p["review_kind"] == "empirical") {
            by_model.entry(s(&p["model"])).or_default().push(json!({
                "output": p["output"], "ids": p["ids"], "addresses": p["addresses"], "changed": p["changed"],
            }));
        }
        for (model, packets) in by_model {
            let previous = &self.m(&model)["steps"]["review"];
            let mut review = if previous.is_object() { previous.clone() } else { json!({}) };
            let packets = plus(&review["empirical_packets"], packets);
            review["jobs"] = json!(list(&packets).len());
            review["evidence"] = json!(true);
            review["empirical_packets"] = packets;
            self.record_step(&model, "review", review);
            let awaiting_empirical_receipt = list(&self.state["pending_reviews"]).into_iter().any(|p| {
                p["review_kind"] == "empirical" && ps::eq(&s(&p["model"]), &model)
            });
            if !awaiting_empirical_receipt {
                self.m_mut(&model)["status"] = json!("reviewed");
            }
        }
    }

    fn step_review_audit(&mut self) -> Result<i32> {
        // Ownership comes from the saved review assignments and plan IDs. This audit needs no archive read.
        let (audit_errors, _, actions, mut consumed, counts) = self.audit_and_collect_reviews(true)?;
        let verdicts = json!({ "ok": counts[0], "fix": counts[1], "split": counts[2] });
        let mut r2_defects = BTreeMap::<&str, usize>::new();
        for action in actions.iter().filter(|action| action.r2_formal && action.verdict != "ok") {
            *r2_defects.entry(r2_formal_defect(&s(&action.reason))).or_default() += 1;
        }
        let needs_split = counts[1] + counts[2] > 0;
        if !audit_errors.is_empty() || needs_split {
            // Empirical fixes are already applied by the reviewer. Formal actions still go through split.
            let pending = list(&self.state["pending_reviews"]);
            consumed.retain(|output| pending.iter().any(|p| {
                p["review_kind"] == "empirical" && ps::eq(&s(&p["output"]), output)
            }));
        }
        if !consumed.is_empty() {
            self.consume_reviews(&consumed);
            self.save_state()?;
        }
        if !audit_errors.is_empty() {
            self.out_last(&json!({
                "ok": false,
                "step": "review-audit",
                "verdicts": verdicts,
                "r2_formal_defects": r2_defects,
                "needs_split": false,
                "audit_errors": audit_errors,
            }))?;
            return Ok(1);
        }
        self.out_last(&json!({
            "ok": true,
            "step": "review-audit",
            "verdicts": verdicts,
            "r2_formal_defects": r2_defects,
            "needs_split": needs_split,
            "audit_errors": [],
        }))?;
        Ok(0)
    }

    fn step_split(&mut self) -> Result<i32> {
        // job id (or new:<model>) -> what its conversation must do next
        let mut follow: CiMap<Follow> = CiMap::new();
        let strict = self.p.strict_audit;
        // Name every target by its model and id first: a split renumbers the addresses after it.
        let mut need_actions: Vec<Action> = Vec::new();
        let mut seen_need_keys: Vec<(String, String)> = Vec::new();
        let mut need_orphans: Vec<Value> = Vec::new();
        let mut need_errors: Vec<String> = Vec::new();
        for pair in self.p.need.split(';').filter(|p| !p.trim().is_empty()).map(str::to_string).collect::<Vec<_>>() {
            let mut it = pair.splitn(2, '=');
            let address = it.next().unwrap_or_default().to_string();
            let count = it.next().map(|c| Value::String(c.to_string())).unwrap_or(Value::Null);
            let parts_n = ps::int(&count)?;
            if self.p.strict_audit && parts_n < 2 {
                need_errors.push(format!("-Need `{address}` requires parts >= 2"));
                continue;
            }
            match self.find_owner(address.trim())? {
                Some((model, id)) => {
                    if seen_need_keys.iter().any(|(m, i)| ps::eq(m, &model) && ps::eq(i, &id)) {
                        let msg = format!("{model}: duplicate -Need target `{address}` (`{model}#{id}`)");
                        if strict {
                            need_errors.push(msg);
                        } else {
                            bail!("{msg}");
                        }
                    } else {
                        seen_need_keys.push((model.clone(), id.clone()));
                        need_actions.push(Action {
                            model,
                            id,
                            verdict: "split".into(),
                            parts: parts_n,
                            cuts: Vec::new(),
                            reason: json!("写不下"),
                            r2_formal: false,
                        });
                    }
                }
                None => {
                    if self.p.strict_audit {
                        need_errors.push(format!("-Need address `{address}` is not owned by this batch"));
                    } else {
                        need_orphans.push(json!(address));
                    }
                }
            }
        }
        let (mut audit_errors, mut orphans, rev_actions, consumed, _) = self.audit_and_collect_reviews(strict)?;
        audit_errors.extend(need_errors);
        orphans.extend(need_orphans);
        for na in &need_actions {
            if rev_actions.iter().any(|ra| ps::eq(&ra.model, &na.model) && ps::eq(&ra.id, &na.id)) {
                audit_errors.push(format!("{}: conflicting -Need and review action for part `{}`", na.model, na.id));
            }
        }
        if strict && !audit_errors.is_empty() {
            self.out_last(&json!({
                "ok": false,
                "step": "split",
                "audit_errors": audit_errors,
                "jobs": [],
                "orphans": orphans,
            }))?;
            return Ok(1);
        }
        let mut actions = need_actions;
        actions.extend(rev_actions);

        let mut resplit: Vec<String> = Vec::new();
        for a in actions {
            if ps::eq(&a.verdict, "split") && a.parts >= 2 {
                let r = self.split_part(&a.model, &a.id, a.parts, &a.cuts, &a.reason)?;
                resplit.push(a.model.clone());
                add_follow(&mut follow, r);
            } else {
                self.state["rereview"] = plus(&self.state["rereview"], [json!(format!("{}#{}", a.model, a.id))]);
                let job = self.find_job(&a.model, &a.id);
                let at = self.resolve(&json!(a.id), &a.model)?;
                let text = format!("## 修正：[[{at}]]\n\n{}\n", s(&a.reason));
                add_follow(&mut follow, Follow { model: a.model.clone(), job, text, ids: vec![a.id.clone()],
                    cards: Vec::new(), fault_kinds: Vec::new() });
            }
        }
        // A split changes the length of its chain: every member gets its new position line.
        let mut seen = Vec::new();
        for model in resplit {
            if !seen.contains(&model) {
                seen.push(model.clone());
                self.update_chain_lines(&model)?;
            }
        }
        // A split renumbers the parts after it: the 共用 lines of the other models follow.
        if !seen.is_empty() {
            self.refresh_shared_for(&seen)?;
        }
        let jobs = self.follow_jobs(&follow)?;
        self.consume_reviews(&consumed);
        for model in &seen {
            self.m_mut(model)["pending_splits"] = json!({});
        }
        self.save_state()?;
        self.out_last(&json!({ "ok": true, "jobs": jobs, "orphans": orphans }))?;
        Ok(0)
    }

    /// `close`: the build faults each model of the batch still has after its last fill, derive or
    /// split (closure, forward, reach-in, unanchored) go back once, as 修正 notes, to the model's own
    /// conversation (#194); the note carries the allow list of the job that wrote the Card, or a new
    /// job of the model's conversation whose allow list names the Card. `model-finish` refuses a model
    /// with any of these faults, and before this step nothing sent them back (a concept model has no
    /// review round at all). A fault in a Card of another model (a shared part of a model this batch
    /// does not hold) is listed under `unowned`.
    /// `-Step defer -Models "a,b"`: a model `model-deps` released to wait (a part it takes from a model of
    /// another batch is not built yet) leaves this batch before the fill, and its plan.json is set aside as
    /// plan-deferred.json, so the batch that claims it again plans it afresh and the ledger finds one plan.
    /// On grossman2002integration trial 9 the fill held jobs for all four models of a batch after three of
    /// them had been released to wait: they would have been written without a claim and built again later.
    fn step_defer(&mut self) -> Result<()> {
        let wanted = self.model_list();
        if wanted.is_empty() {
            bail!("defer requires a non-empty -Models selection");
        }
        let deferred = defer_models(&mut self.state, &wanted);
        for model in &deferred {
            let plan = ps::join(&self.dir(model), "plan.json");
            if ps::exists(&plan) {
                let aside = ps::join(&self.dir(model), "plan-deferred.json");
                std::fs::rename(&plan, &aside).with_context(|| format!("set aside the plan of {model}"))?;
            }
            let at = crate::canon::utc_now_o();
            self.state["models"][model]["deferred_at"] = json!(at);
        }
        self.save_state()?;
        self.out_last(&json!({"ok": true, "step": "defer", "deferred": deferred, "order": self.state["order"]}))
    }

    /// `-Step plan-status` (docs/workflow-simplicity-proposal.md S10): read-only. What the architect planned,
    /// read from the files it wrote: one entry per model of the batch, in order, with `status` (planned when its
    /// plan.json exists and passes the plan's own rules, skipped when the brief skipped it, else failed),
    /// `level`, `parts`, `derivations` (the parts with `derive: true`) and, for a plan that breaks a rule, its
    /// `faults` count and first `fault` (§3.7: a chain without the architect's `explain` entry is a fault, so
    /// the batch never builds it and asks a writer to invent the design). The model layer chooses fill-only or
    /// derive-and-review from this line, never from the architect's answer.
    fn step_plan_status(&mut self) -> Result<()> {
        let mut plans = Vec::new();
        let mut formal_plans: Vec<(String, Value)> = Vec::new();
        let folder = self.run_folder();
        let staging = (!folder.is_empty()).then_some(folder.as_str());
        let wanted = self.model_list();
        for model in self.order() {
            if !wanted.is_empty() && !wanted.iter().any(|w| ps::eq(w, &model)) {
                continue;
            }
            let path = ps::join(&self.dir(&model), "plan.json");
            let status = s(&self.m(&model)["status"]);
            if ps::exists(&path) {
                let plan_bytes = std::fs::read(&path)?;
                let has_bom = plan_bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
                let clean = plan_bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&plan_bytes);
                let plan: Value = serde_json::from_slice(clean).with_context(|| format!("{model}: plan.json is not JSON"))?;
                let parts = list(&plan["parts"]);
                let derivations = parts.iter().filter(|p| super::formal::is_deriving_part(p)).count();
                // A plan the batch must not build: a skip is the architect's own decision, a fault is not.
                let mut faults = if has_bom {
                    vec!["plan.json has a UTF-8 BOM; write UTF-8 without BOM".to_string()]
                } else {
                    Vec::new()
                };
                let is_math_unit = self
                    .model_of(&json!(model))
                    .map(|st| is_math_unit_structure(&st))
                    .unwrap_or_else(|_| truthy(&self.m(&model)["math_unit"]));
                let formal_model = super::formal::is_formal_model(&plan, is_math_unit);
                let empirical_model = super::empirical::is_empirical(&plan);
                if !(ps::eq(&s(&plan["status"]), "skip") && !plan["status"].is_null()) {
                    faults.extend(Self::plan_explain_faults(&plan));
                    faults.extend(plan_math_faults(&plan));
                    if formal_model {
                        match self.inventory_result(&model) {
                            Ok(Some(inv)) => faults.extend(super::formal::plan_faults(&plan, Some(&inv), staging)),
                            Ok(None) => {
                                if self.inventory_required_for(&model, staging) {
                                    faults.push("inventory_missing: formal model requires pinned inventory.json beside brief.md".into());
                                }
                                faults.extend(super::formal::plan_faults(&plan, None, staging));
                            }
                            Err(msg) => {
                                faults.push(msg);
                                faults.extend(super::formal::plan_faults(&plan, None, staging));
                            }
                        }
                        formal_plans.push((model.clone(), plan.clone()));
                    }
                }
                let status = if faults.is_empty() { "planned" } else { "failed" };
                let plan_hash = if faults.is_empty() { crate::canon::sha256_hex(&plan_bytes) } else { String::new() };
                let needs_review = empirical_model || formal_model || derivations > 0;
                plans.push(json!({
                    "model": model, "status": status, "level": plan["level"], "math_unit": is_math_unit,
                    "parts": parts.len(), "derivations": derivations, "review": needs_review,
                    "plan_hash": plan_hash,
                    "faults": faults.len(), "fault": faults.first().cloned().unwrap_or_default(),
                }));
            } else {
                plans.push(json!({"model": model, "status": if ps::eq(&status, "skipped") { "skipped" } else { "failed" }, "parts": 0, "derivations": 0, "review": false, "faults": 0}));
            }
        }
        // Cross-model ownership conflict check across formal plans in the batch (Astra H3).
        if formal_plans.len() >= 2 {
            let refs: Vec<(String, &Value)> = formal_plans.iter().map(|(m, p)| (m.clone(), p)).collect();
            for (conflict_model, msg) in super::inventory::cross_plan_ownership_faults(&refs) {
                if let Some(row) = plans.iter_mut().find(|r| ps::eq(&s(&r["model"]), &conflict_model)) {
                    let prev_faults = row["faults"].as_u64().unwrap_or(0);
                    row["faults"] = json!(prev_faults + 1);
                    if s(&row["fault"]).is_empty() {
                        row["fault"] = json!(msg);
                    }
                    row["status"] = json!("failed");
                }
            }
        }
        let planned = plans.iter().filter(|p| p["status"] == json!("planned")).count();
        let derive = plans
            .iter()
            .filter(|p| p["status"] == json!("planned"))
            .any(|p| p["derivations"].as_u64().unwrap_or(0) > 0);
        let review = plans
            .iter()
            .filter(|p| p["status"] == json!("planned"))
            .any(|p| p["review"] == json!(true));
        let faults = plans.iter().filter_map(|p| p["faults"].as_u64()).sum::<u64>();
        self.out_last(&json!({"ok": true, "step": "plan-status", "planned": planned, "derive": derive, "review": review, "faults": faults, "plans": plans}))
    }

    fn queue_close_reviews(&mut self, model: &str, st: &Value, parts: &[Value], faults: &[CloseFault]) {
        let empirical = ps::eq(&s(&st["build"]["level"]), "empirical");
        let mut affected: Vec<String> = faults.iter().filter(|fault| fault.substantive())
            .map(|fault| fault.address.clone()).collect();
        if affected.is_empty() {
            return;
        }
        let mut owned = CiMap::new();
        let mut targets = Vec::new();
        for part in parts {
            let id = s(&part["id"]);
            let address = self.id_address(model, &id);
            if id.is_empty() || address.is_empty() || address.contains('#') || truthy(&part["take"]) {
                continue;
            }
            owned.insert(&address, part.clone());
            let role = zt_check::formal::role_of(&s(&part["facet"]));
            if matches!(role, Some(zt_check::formal::FormalRole::Notation | zt_check::formal::FormalRole::Criterion)) {
                continue;
            }
            if empirical || derives(part) || matches!(role, Some(
                zt_check::formal::FormalRole::Result | zt_check::formal::FormalRole::Argument
                | zt_check::formal::FormalRole::Derivation
            )) {
                targets.push((id, address));
            }
        }
        if !empirical {
            // A changed premise needs a verdict on the claim or chain that depends on it.
            let links = self.review_dependencies(model, st, &owned);
            let mut index = 0;
            while index < affected.len() {
                for (from, to) in &links {
                    if ps::eq(to, &affected[index]) && !from.is_empty() && !ps::is_in(from, &affected) {
                        affected.push(from.clone());
                    }
                }
                index += 1;
            }
        }
        let mut queued = strings(&self.state["rereview"]);
        let mut close_queued = strings(&self.state["close_rereview"]);
        for (id, address) in targets {
            let key = format!("{model}#{id}");
            if ps::is_in(&address, &affected) {
                if !ps::is_in(&key, &queued) {
                    self.state["rereview"] = plus(&self.state["rereview"], [json!(key)]);
                    queued.push(key.clone());
                }
                if !ps::is_in(&key, &close_queued) {
                    self.state["close_rereview"] = plus(&self.state["close_rereview"], [json!(key)]);
                    close_queued.push(key);
                }
            }
        }
    }

    fn step_close(&mut self) -> Result<()> {
        let heads = self.order();
        self.prefetch_tree_models(&heads)?;
        let refreshed = self.refresh_shared_for(&[])?;
        if refreshed > 0 {
            self.prefetch_tree_models(&heads)?;
        }
        if self.sync_empirical_head_titles()? > 0 {
            self.prefetch_tree_models(&heads)?;
        }
        self.snapshot_structures()?;
        let mut follow: CiMap<Follow> = CiMap::new();
        let mut unowned: Vec<Value> = Vec::new();
        let mut faults = 0usize;
        for model in self.order() {
            let st = self.model_of(&json!(model))?;
            let mut entries = CloseFault::notes("dependency", close_entries(&model, &st["build"]));
            entries.extend(CloseFault::notes("marker", marker_entries(&st)));
            let is_failed = ps::eq(&s(&self.m(&model)["status"]), "failed");
            let is_empirical = ps::eq(&s(&st["build"]["level"]), "empirical");
            let is_math_unit = is_math_unit_structure(&st);
            let is_formal_econ = ps::eq(&s(&st["build"]["level"]), "formal") && !is_math_unit;
            let own_addrs: BTreeSet<String> = self.m(&model)["ids"]
                .as_object()
                .map(|m| m.values().map(s).filter(|a| !a.is_empty() && !a.contains('#')).collect())
                .unwrap_or_default();
            // Level 3: the role faults of the build report and the evidence check.
            let mut ran_evidence = false;
            if is_empirical {
                entries.extend(role_faults(&model, &st["build"], true, &own_addrs));
                if ps::exists(&ps::join(&self.dir(&model), "plan.json")) {
                    entries.extend(self.evidence_check(&model, &st)?);
                    ran_evidence = true;
                }
            }
            // Level 2 formal economic model: Layer 1 role/graph faults + FM1–FM6 + inventory fidelity.
            if is_formal_econ {
                entries.extend(role_faults(&model, &st["build"], false, &own_addrs));
                if ps::exists(&ps::join(&self.dir(&model), "plan.json")) {
                    entries.extend(self.formal_check(&model, &st)?);
                }
            }
            // S7: Enforce head R2 + --skip-shared (R22, FM1–FM6, EM1–EM5), --settings, and --network
            // inside models-close so new formal-v2 and empirical models retire separate Stages 2–3.
            if !is_failed {
                entries.extend(self.skip_shared_entries(&model, &own_addrs, is_formal_econ, ran_evidence)?);
                if is_formal_econ || is_empirical {
                    entries.extend(self.settings_gate_entries(&model, &own_addrs, &st)?);
                    entries.extend(self.network_gate_entries(&model, &own_addrs, &st, is_formal_econ));
                }
            }
            let plan_path = ps::join(&self.dir(&model), "plan.json");
            if ps::exists(&plan_path)
                && let Ok(plan) = util::read_json(&plan_path)
            {
                let own = self.m(&model)["ids"].clone();
                let refs = self.m(&model)["refs"].clone();
                let models = self.state["models"].clone();
                let resolve = |reference: &str| -> Option<String> {
                    if let Some((other, part)) = reference.split_once('#') {
                        let from_state = s(&models[other]["ids"][part]);
                        if !from_state.is_empty() {
                            return Some(from_state);
                        }
                        let from_refs = s(&refs[reference]["address"]);
                        return (!from_refs.is_empty()).then_some(from_refs);
                    }
                    let own_id = s(&own[reference]);
                    if !own_id.is_empty() {
                        return if own_id.contains('#') { None } else { Some(own_id) };
                    }
                    Some(reference.to_string())
                };
                let parts: BTreeSet<String> = list(&st["parts"]).into_iter().map(|p| s(&p["address"])).filter(|a| !a.is_empty()).collect();
                let pairs: BTreeSet<(String, String)> = list(&st["relations"]).into_iter().map(|r| (s(&r["from"]), s(&r["to"]))).collect();
                let rests: BTreeSet<(String, String)> = list(&st["relations"])
                    .into_iter()
                    .filter(|r| ps::eq(&s(&r["kind"]), "rests-on"))
                    .map(|r| (s(&r["from"]), s(&r["to"])))
                    .collect();
                let plan_parts: Vec<Value> = self.effective_plan_parts(&model, &plan);
                let formal_model = super::formal::is_formal_model(&plan, is_math_unit);
                entries.extend(CloseFault::notes("dependency",
                    planned_link_entries(&model, &plan_parts, &own, &models, &resolve, &parts, &pairs, &rests, formal_model)));
                let empirical = super::empirical::is_empirical(&plan);
                if formal_model || empirical || is_math_unit {
                    self.queue_close_reviews(&model, &st, &plan_parts, &entries);
                }
                entries.extend(CloseFault::notes("unwritten", unwritten_entries(&plan_parts, &own, &st)));
                entries.extend(CloseFault::notes("intuition", intuition_entries(&plan_parts, &own, &st, empirical)));
            }
            let review_path = ps::join(&self.dir(&model), "source-review.json");
            if ps::exists(&review_path)
                && let Ok(review) = util::read_json(&review_path)
            {
                let ids = self.m(&model)["ids"].clone();
                entries.extend(CloseFault::notes("source_review", supplied_entries(&review, &ids, &st)));
            }
            for CloseFault { address: at, kinds, text } in entries {
                faults += 1;
                let (job, ids) = if ps::eq(&at, &model) {
                    (self.head_job(&model), Vec::new())
                } else if let Some((_, id)) = self.find_model_owner(&model, &at)? {
                    (self.find_job(&model, &id), vec![id])
                } else {
                    unowned.push(json!({ "model": model, "card": at }));
                    continue;
                };
                let fault_kinds = kinds.into_iter().map(|kind| (at.clone(), kind)).collect();
                add_follow(&mut follow, Follow { model: model.clone(), job, text, ids, cards: vec![at], fault_kinds });
            }
        }
        let jobs = self.follow_jobs(&follow)?;
        self.save_state()?;
        // `status` names the outcome, so a relay never reads the clean line (no jobs, no faults) as a failed
        // no-op (acemoglu2025nobel trial 1, close 2 of the formal batch).
        let pending_reviews = list(&self.state["pending_reviews"]).len();
        let rereview = list(&self.state["rereview"]).len();
        let awaiting_review = pending_reviews > 0 || rereview > 0;
        let status = if !jobs.is_empty() { "follow_up" }
            else if faults > 0 || !unowned.is_empty() || awaiting_review { "unresolved" }
            else { "clean" };
        let mut line = json!({
            "status": status, "jobs": jobs, "faults": faults, "unowned": unowned,
            "refreshed": refreshed, "rereview": rereview, "pending_reviews": pending_reviews
        });
        // -Report: a close round that sends nothing back is the batch's last round, so its report runs here
        // and needs no step of its own (P7 of docs/digest-claude-token-proposal.md). A round that sends
        // follow-ups reports nothing yet: the workflow runs close again, or the report step after its last round.
        if self.p.report && !awaiting_review && line["jobs"].as_array().is_some_and(Vec::is_empty) {
            line["report"] = self.report_line()?;
        }
        self.out_last(&line)
    }

    /// Rebuilds the 共用 lines of every Model Card of the batch from its plan's taken parts and the
    /// current address map. A split in one model renumbers its later parts, and the 结构 list of another
    /// model that takes one of them in kept the old address (grossman2002integration trial 7: 3|a named
    /// `2|a|a|12` for π_m after a split in 2|a moved it to `2|a|a|13`, and model-finish refused 3|a).
    /// An empty filter refreshes every importer during close or report.
    fn refresh_shared_for(&mut self, changed_models: &[String]) -> Result<usize> {
        let mut edits = Vec::new();
        let mut importing = Vec::new();
        let changed = changed_models.iter().map(|model| model.to_ascii_lowercase()).collect::<Vec<_>>();
        for model in self.order() {
            if !ps::exists(&ps::join(&self.dir(&model), "plan.json")) {
                continue;
            }
            // A model whose build failed has no part map to rebuild its imports from; its card stays as it is.
            if ps::eq(&s(&self.m(&model)["status"]), "failed") {
                continue;
            }
            let plan = self.plan(&model)?;
            if list(&plan["parts"]).into_iter().any(|p| {
                if !truthy(&p["take"]) {
                    return false;
                }
                if changed.is_empty() {
                    return true;
                }
                let take = s(&p["take"]).to_ascii_lowercase();
                match take.split_once('#') {
                    Some((source, _)) => changed.iter().any(|head| head == source),
                    None => changed.iter().any(|head| {
                        take.strip_prefix(head.as_str()).is_some_and(|suffix| suffix.starts_with('|'))
                    }),
                }
            }) {
                importing.push((model, plan));
            }
        }
        self.ensure_tree_models(&importing.iter().map(|(model, _)| model.clone()).collect::<Vec<_>>())?;
        for (model, plan) in importing {
            let card = self.card(&json!(model))?;
            let body = s(&card["body"]);
            if let Some(rebuilt) = self.with_imports(&body, &plan, &model)? {
                edits.push(json!({ "tool": "edit_card", "arguments": { "at": model, "body": rebuilt, "base": edit_base(&card)? } }));
            }
        }
        let n = edits.len();
        self.edits(edits)?;
        Ok(n)
    }

    /// #197: puts the compiler's 结构 list back on a Model Card whose list does not name every mapped part.
    /// The model's one fill job writes the Model Card too, so a writer may drop the list (or a line of it)
    /// before `close` records it, and `model-finish` refuses a list that misses a part. The list is rebuilt
    /// from the plan and the part map, each split piece after the part it continues; the rest of the body stays.
    fn complete_structures(&mut self) -> Result<usize> {
        let mut edits = Vec::new();
        for model in self.order() {
            let Ok(plan) = self.plan(&model) else { continue };
            let addresses: Vec<String> = self.m(&model)["ids"]
                .as_object()
                .map(|ids| ids.values().map(s).filter(|a| !a.is_empty() && !a.contains('#')).collect())
                .unwrap_or_default();
            if addresses.is_empty() {
                continue;
            }
            let card = self.card(&json!(model))?;
            let body = s(&card["body"]);
            let section = text::get_section(&body, "结构").unwrap_or_default() + &text::get_section(&body, "引入").unwrap_or_default();
            if addresses.iter().all(|a| section.contains(&format!("[[{a}]]"))) {
                let synced = self.empirical_head_with_live_titles(&model, &body)?;
                if synced != body {
                    edits.push(json!({ "tool": "edit_card", "arguments": { "at": model, "body": synced, "base": edit_base(&card)? } }));
                }
                continue;
            }
            let rebuilt = self.structure_list(&plan, &model)?;
            let mut lines: Vec<String> = rebuilt.split('\n').map(str::to_string).collect();
            let main = strings(&self.m(&model)["main"]);
            for (k, id) in main.iter().enumerate() {
                let added = self.m(&model)["added"][id].clone();
                if !added.is_object() || k == 0 {
                    continue;
                }
                let link = format!("[[{}]]", self.id_address(&model, &main[k - 1]));
                let line = format!("- {} [[{}]]：{}", s(&added["facet"]), self.id_address(&model, id), s(&added["title"]));
                match lines.iter().rposition(|l| l.contains(&link)) {
                    Some(at) => lines.insert(at + 1, line),
                    None => lines.push(line),
                }
            }
            // Also preserve Side-branch split pieces, ordered so each `after` predecessor
            // is inserted before its successor piece (e.g. `D1` -> `D1~2` -> `D1~3`).
            if let Some(added_map) = self.m(&model)["added"].as_object().cloned() {
                let mut side_added: Vec<(String, Value)> = added_map
                    .into_iter()
                    .filter(|(_, v)| v.is_object() && ps::eq(&s(&v["line"]), "side") && truthy(&v["after"]))
                    .collect();
                side_added.sort_by(|a, b| a.0.cmp(&b.0));
                let mut inserted: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
                for _ in 0..=side_added.len() {
                    let mut progressed = false;
                    for (id, added) in &side_added {
                        if inserted.contains(id) {
                            continue;
                        }
                        let prev = s(&added["after"]);
                        let prev_addr = self.id_address(&model, &prev);
                        let addr = self.id_address(&model, id);
                        if addr.is_empty() || lines.iter().any(|l| l.contains(&format!("[[{addr}]]"))) {
                            inserted.insert(id.clone());
                            progressed = true;
                            continue;
                        }
                        let link = format!("[[{prev_addr}]]");
                        if let Some(at) = lines.iter().rposition(|l| l.contains(&link)) {
                            let line = format!("- {} [[{addr}]]：{}", s(&added["facet"]), s(&added["title"]));
                            lines.insert(at + 1, line);
                            inserted.insert(id.clone());
                            progressed = true;
                        }
                    }
                    if !progressed {
                        break;
                    }
                }
                for (id, added) in &side_added {
                    if inserted.contains(id) {
                        continue;
                    }
                    let addr = self.id_address(&model, id);
                    if !addr.is_empty() && !lines.iter().any(|l| l.contains(&format!("[[{addr}]]"))) {
                        lines.push(format!("- {} [[{addr}]]：{}", s(&added["facet"]), s(&added["title"])));
                    }
                }
            }
            let list = lines.join("\n");
            let list = list.strip_prefix("**结构**\n\n").unwrap_or(&list).to_string();
            let body = text::set_section(&body, "结构", &format!("**结构**\n\n{list}"));
            let body = self.with_imports(&body, &plan, &model)?.unwrap_or(body);
            let body = self.empirical_head_with_live_titles(&model, &body)?;
            edits.push(json!({ "tool": "edit_card", "arguments": { "at": model, "body": body, "base": edit_base(&card)? } }));
        }
        let n = edits.len();
        self.edits(edits)?;
        Ok(n)
    }

    fn sync_empirical_head_titles(&mut self) -> Result<usize> {
        let mut edits = Vec::new();
        for model in self.order() {
            if self.m(&model)["level"] != "empirical" {
                continue;
            }
            let head = self.card(&json!(model))?;
            let original = s(&head["body"]);
            let body = self.empirical_head_with_live_titles(&model, &original)?;
            if body != original {
                edits.push(json!({ "tool": "edit_card", "arguments": { "at": model, "body": body, "base": edit_base(&head)? } }));
            }
        }
        let edits_count = edits.len();
        self.edits(edits)?;
        Ok(edits_count)
    }

    fn empirical_head_with_live_titles(&mut self, model: &str, body: &str) -> Result<String> {
        if self.m(model)["level"] != "empirical" {
            return Ok(body.to_owned());
        }
        let structure = text::get_section(body, "结构");
        let estimates = text::get_section(body, "主要估计");
        if structure.is_none() && estimates.is_none() {
            return Ok(body.to_owned());
        }
        let snapshot = self.model_of(&json!(model))?;
        let owned = self.m(model)["ids"].as_object().into_iter().flatten()
            .map(|(_, address)| s(address)).collect::<Vec<_>>();
        let mut titles = CiMap::new();
        for part in list(&snapshot["parts"]) {
            let address = s(&part["address"]);
            if !ps::is_in(&address, &owned) {
                continue;
            }
            let mut title = s(&part["title"]);
            if title.is_empty() {
                title = s(&self.card(&json!(address))?["title"]);
            }
            if !title.is_empty() {
                titles.insert(&address, title);
            }
        }
        let mut result = body.to_owned();
        if let Some(section) = structure {
            let lines = section.lines().map(|line| {
                if line.trim_start().starts_with("- ")
                    && let Some((prefix, link)) = line.split_once("[[")
                    && let Some((address, tail)) = link.split_once("]]")
                    && let Some((marker @ ("" | "（核心）"), _)) = tail.split_once('：')
                    && let Some(title) = titles.get(address)
                {
                    return format!("{prefix}[[{address}]]{marker}：{}", structure_text(title));
                }
                line.to_owned()
            }).collect::<Vec<_>>().join("\n");
            if lines != section {
                result = text::set_section(&result, "结构", &lines);
            }
        }
        if let Some(section) = estimates {
            let lines = section.lines().map(|line| {
                if line.trim_start().starts_with('|')
                    && let Some(cell) = zt_check::formal::split_table_cells(line).first().copied()
                    && let Some((address, _)) = cell.strip_prefix("[[").and_then(|rest| rest.split_once("]]"))
                    && let Some(title) = titles.get(address)
                {
                    let cell_with_title = format!("[[{address}]] {}", super::empirical::table_cell(title));
                    return line.replacen(cell, &cell_with_title, 1);
                }
                line.to_owned()
            }).collect::<Vec<_>>().join("\n");
            if lines != section {
                result = text::set_section(&result, "主要估计", &lines);
            }
        }
        Ok(result)
    }

    /// Keeps each Model Card's 结构 list as the compiler wrote it across a close round: `close` records the
    /// list, and `report` puts it back when a writer re-sent the whole body from an older copy.
    fn snapshot_structures(&mut self) -> Result<()> {
        for model in self.order() {
            let card = self.card(&json!(model))?;
            if let Some(section) = text::get_section(&s(&card["body"]), "结构") {
                self.m_mut(&model)["structure_close"] = json!(section);
            }
            if let Some(section) = text::get_section(&s(&card["body"]), "引入") {
                self.m_mut(&model)["imports_close"] = json!(section);
            }
        }
        Ok(())
    }

    fn restore_structures(&mut self) -> Result<usize> {
        let mut edits = Vec::new();
        for model in self.order() {
            let kept = s(&self.m(&model)["structure_close"]);
            if kept.is_empty() {
                continue;
            }
            let card = self.card(&json!(model))?;
            let body = s(&card["body"]);
            let mut fixed = body.clone();
            if text::get_section(&fixed, "结构").as_deref() != Some(kept.as_str()) {
                fixed = text::set_section(&fixed, "结构", &kept);
            }
            let imports = s(&self.m(&model)["imports_close"]);
            if !imports.is_empty()
                && let Some(rebuilt) = imports_rebuilt(&fixed, &imports)
            {
                fixed = rebuilt;
            }
            fixed = self.empirical_head_with_live_titles(&model, &fixed)?;
            if fixed != body {
                edits.push(json!({ "tool": "edit_card", "arguments": { "at": model, "body": fixed, "base": edit_base(&card)? } }));
            }
            self.m_mut(&model)["structure_close"] = Value::Null;
            self.m_mut(&model)["imports_close"] = Value::Null;
        }
        let n = edits.len();
        self.edits(edits)?;
        Ok(n)
    }

    /// The job that wrote a model's Model Card (the model's one fill job): the last job whose
    /// addresses name it.
    fn head_job(&self, model: &str) -> Option<String> {
        let mut found = None;
        for k in ps::keys(&self.state["jobs"]) {
            let j = &self.state["jobs"][&k];
            if ps::eq(&s(&j["model"]), model) && strings(&j["addresses"]).iter().any(|a| ps::eq(a, model)) {
                found = Some(k);
            }
        }
        found
    }

    /// Blocking head R2 + `--skip-shared` (`R22`, `FM1`–`FM6`, `EM1`–`EM5`) faults returned as `close` 修正 notes (S7).
    fn skip_shared_entries(
        &mut self,
        model: &str,
        own_addrs: &BTreeSet<String>,
        skip_fm: bool,
        skip_em: bool,
    ) -> Result<Vec<CloseFault>> {
        let check = Check {
            model: model.to_string(),
            skip_shared: true,
            max_sentences: self.p.max_sentences,
            max_chars: self.p.max_chars,
            max_steps: self.p.max_steps,
            max_explain_sentences: self.p.max_explain_sentences,
            max_explain_chars: self.p.max_explain_chars,
            ..Check::default()
        };
        let args = check.args();
        let zt = self.zt()?;
        let report = util::retry_changing_view(
            true,
            &util::CHANGING_VIEW_WAITS,
            |s| std::thread::sleep(std::time::Duration::from_secs(s)),
            || zt_check::check::run(&args, Some(&mut **zt)),
        )?;
        Ok(skip_shared_close_entries(model, own_addrs, &report.diagnostics, skip_fm, skip_em))
    }

    /// In-process `zt-check --model <head> --settings` gate inside `step_close` (S7).
    fn settings_gate_entries(
        &mut self,
        model: &str,
        own_addrs: &BTreeSet<String>,
        st: &Value,
    ) -> Result<Vec<CloseFault>> {
        if !st["build"]["order"].is_array() {
            return Ok(vec![CloseFault {
                address: model.to_string(),
                kinds: vec!["format"],
                text: format!(
                    "## 修正：[[{model}]]\n\n构建检查（--settings 设定与记号，模型 [[{model}]]）：\n- settings_payload_missing: get_model 缺少 build.order，无法完成设定门禁检查。\n"
                ),
            }]);
        }
        let (lines, _exit, _count) = zt_check::post_digest::settings::run_live(self.zt()?, model, false, true)?;
        let raw = lines.join("\n");
        let mut report: Value = serde_json::from_str(&raw)?;
        let notation = if report["level"] == "empirical" { s(&report["variables"]) } else { s(&report["notation_card"]) };
        if !notation.is_empty() && SETTINGS_NOTATION_FAULTS.iter().any(|kind| !list(&report[*kind]).is_empty()) {
            let card = self.repair_card(st, &notation)?;
            enrich_settings_notation(&mut report, &notation, &s(&card["body"]));
        }
        Ok(settings_close_entries(model, own_addrs, &report))
    }

    /// In-process `zt-check --model <head> --network` gate inside `step_close` (S7).
    fn network_gate_entries(
        &self,
        model: &str,
        own_addrs: &BTreeSet<String>,
        st: &Value,
        skip_layer1_formal: bool,
    ) -> Vec<CloseFault> {
        if !st["blocks"].is_array() || !st["block_edges"].is_array() {
            return vec![CloseFault {
                address: model.to_string(),
                kinds: vec!["format"],
                text: format!(
                    "## 修正：[[{model}]]\n\n构建检查（--network 主干与直觉导语，模型 [[{model}]]）：\n- network_payload_missing: get_model 缺少 blocks 或 block_edges，无法完成主干门禁检查。\n"
                ),
            }];
        }
        let report = zt_check::post_digest::network::analyse(st);
        network_close_entries(model, own_addrs, st, &report, skip_layer1_formal)
    }

    /// Read one compact packet per model, using current ownership and the live model snapshot.
    fn follow_jobs(&mut self, follow: &CiMap<Follow>) -> Result<Vec<Value>> {
        let mut groups = CiMap::new();
        for (_, entry) in follow.iter() {
            add_follow(&mut groups, Follow {
                model: entry.model.clone(), job: None, text: entry.text.clone(),
                ids: entry.ids.clone(), cards: entry.cards.clone(), fault_kinds: entry.fault_kinds.clone(),
            });
        }
        let mut jobs = Vec::new();
        for (_, group) in groups.iter() {
            let model = &group.model;
            let st = self.model_of(&json!(model))?;
            let mut ids = Vec::new();
            let mut addresses = Vec::new();
            let mut parts = Vec::new();
            let mut targets = group.ids.clone();
            for address in &group.cards {
                if ps::eq(address, model) {
                    if !ps::is_in(model, &addresses) {
                        addresses.push(model.clone());
                    }
                } else if let Some((_, id)) = self.find_model_owner(model, address)? {
                    if !ps::is_in(&id, &targets) {
                        targets.push(id);
                    }
                }
            }
            for id in targets {
                let Some(part) = self.plan_part(model, &id)? else { continue };
                let address = self.id_address(model, &id);
                if truthy(&part["take"]) || address.is_empty() || address.contains('#')
                    || ps::eq(&address, model) || ps::is_in(&address, &addresses)
                    || list(&st["parts"]).iter().any(|p| ps::eq(&s(&p["address"]), &address) && p["filed"] == false)
                {
                    continue;
                }
                ids.push(id);
                addresses.push(address);
                parts.push(part);
            }
            if addresses.is_empty() {
                bail!("{model}: repair has no owned targets");
            }
            let seq = self.next_seq();
            let round = if self.p.step == "split" { "ms" } else { "mc" };
            let id = format!("{}:{round}{seq}", Self::slug(model));
            let file = ps::join(&self.dir(model), &format!("follow-{seq}.md"));
            let allow = ps::change_extension(&file, ".allow.txt");
            let check = self.job_check_command(&id);
            let mut text = format!(
                "# 补充任务 {id}\n\nHELPER: {}\nCHECK: {check}\nALLOW: {allow}\nLIMITS: {}\n模型卡: [[{model}]]\n\n",
                self.helper, self.limits,
            );
            let mut notes: CiMap<Vec<String>> = CiMap::new();
            for section in group.text.split("## 修正：[[") {
                if let Some((at, fault)) = section.split_once("]]") {
                    let mut items = notes.get(at).cloned().unwrap_or_default();
                    items.push(fault.trim().to_owned());
                    notes.insert(at, items);
                }
            }
            let kinds_at = |address: &str| group.fault_kinds.iter()
                .filter_map(|(at, kind)| ps::eq(at, address).then_some(*kind)).collect::<BTreeSet<_>>();
            let full_context = |address: &str| {
                let kinds = kinds_at(address);
                kinds.is_empty() || kinds.iter().any(|&kind| !matches!(kind, "marker" | "source_review" | "cite" | "first" | "unused"))
            };
            let plan = if round == "ms" || group.fault_kinds.iter().any(|(_, kind)| *kind == "source_review") {
                Some(self.plan(model)?)
            } else {
                None
            };
            let proof_plan = plan.as_ref().filter(|plan| {
                round == "ms" && super::formal::is_formal_model(
                    plan, is_math_unit_structure(&st) || truthy(&self.m(model)["math_unit"]),
                )
            }).map(|plan| self.effective_proof_plan(model, plan));
            let formal = proof_plan.is_some()
                || (!is_math_unit_structure(&st) && !truthy(&self.m(model)["math_unit"])
                    && [&st["level"], &st["build"]["level"], &self.m(model)["level"]]
                        .iter().any(|level| ps::eq(&s(level), "formal")));
            if formal {
                text += "本任务内嵌快照是修复的起点。正文未变时，无需用 get_card 或 get_cards 重新读取正文。\n\n";
                text += "将 JSON 操作列表传给以下命令。将 <ALLOW> 替换为本任务的 ALLOW 文件路径。\n\n";
                text += "```text\nzt-digest call - -Allow <ALLOW> -OperationPrefix <run>/<unit>/<revision>/<step>\n```\n\n";
                text += "每项 edit_card 的 arguments 填写目标地址 at、下方的 base_fingerprint 和修订后的完整 body。";
                text += "重试同一份已接受的操作列表时复用同一个前缀。修复方案变更后提高 revision。前缀不得含尝试次数。\n\n";
            }
            let review = plan.as_ref().map(|plan| self.recorded_source_parts(model, plan)).transpose()?.unwrap_or_default();
            let named = if let Some(effective) = &proof_plan {
                self.planned_assumptions(model, effective)?
            } else {
                BTreeMap::new()
            };
            let mut affected = CiMap::new();
            for part in &parts {
                affected.insert(&self.id_address(model, &s(&part["id"])), part.clone());
            }
            let mut dependencies = if let Some(effective) = &proof_plan {
                self.formal_premise_addresses(model, effective, &affected)?
            } else {
                Vec::new()
            };
            if addresses.iter().any(|address| full_context(address)) {
                for (from, to) in self.review_dependencies(model, &st, &affected) {
                    if ps::is_in(&from, &addresses) && full_context(&from) {
                        dependencies.push(to);
                    } else if ps::is_in(&to, &addresses) && full_context(&to) {
                        dependencies.push(from);
                    }
                }
            }
            for address in &addresses {
                text += &format!("## 修正：[[{address}]]\n\n");
                if let Some(faults) = notes.get(address) {
                    text += &faults.join("\n\n");
                    text += "\n\n";
                }
                let kinds = kinds_at(address);
                if formal || kinds != BTreeSet::from(["unused"]) || ps::is_in(address, &dependencies) {
                    // The model projection omits authored metadata needed by the edit receipt guard.
                    let card = if formal { self.card(&json!(address))? } else { self.repair_card(&st, address)? };
                    let body = if formal {
                        card["body"].as_str().with_context(|| format!("{address}: repair Card omitted body"))?
                    } else {
                        card["body"].as_str().unwrap_or_default()
                    };
                    if formal {
                        if let Some(title) = card["title"].as_str() {
                            text += &format!("title: {title}\n");
                        }
                        let fingerprint = calls::authored_fingerprint(&card);
                        text += &format!("base_fingerprint: {fingerprint}\n\n");
                    }
                    text += &format!("### 当前正文\n\n{body}\n\n");
                }
                let part = affected.get(address);
                let entry = part.and_then(|part| review.get(&s(&part["id"])));
                if let (Some(effective), Some(part)) = (&proof_plan, part) {
                    let proof = super::formal::proof_obligation_block(
                        effective, part, &|id| self.resolve(&json!(id), model), &named, entry,
                    )?;
                    if !proof.is_empty() {
                        text += &format!("\n{proof}\n\n");
                    }
                } else if kinds.contains("source_review") && let Some(entry) = entry {
                    text += &Self::source_decision_text(entry);
                }
            }

            text += &self.read_only_bodies(model, &st, &addresses, dependencies)?;
            let mut sourced = Vec::new();
            for (address, part) in affected.iter() {
                if full_context(address) {
                    sourced.push(part.clone());
                } else if kinds_at(address).contains("source_review") {
                    sourced.push(Self::with_recorded_source_spans(part, review.get(&s(&part["id"]))));
                }
            }
            if !sourced.is_empty() {
                text += "## 固定原式与原文\n\n";
                let inventory = self.inventory_result(model).map_err(anyhow::Error::msg)?.unwrap_or_default();
                let (sources, appendix) = self.source_packet(&sourced, &inventory)?;
                for (part, source) in sourced.iter().zip(sources) {
                    if !source.is_empty() {
                        let at = self.id_address(model, &s(&part["id"]));
                        text += &format!("### [[{at}]]\n\n{source}\n");
                    }
                }
                text += &appendix;
            }
            util::write_text(&allow, &(addresses.join("\n") + "\n"))?;
            util::write_text(&file, &text)?;
            self.state["jobs"][&id] = json!({
                "model": model, "round": round, "ids": ids, "addresses": addresses, "file": file, "allow": allow,
            });
            jobs.push(json!({
                "id": id, "continue": format!("{}:brief", Self::slug(model)),
                "files": [file], "fallback": [file],
                "prompt": "按修正要求只修改 ALLOW 中的分卡，完成后运行 CHECK，最后每张分卡回复一行 JSON。",
            }));
        }
        Ok(jobs)
    }

    fn repair_card(&mut self, st: &Value, address: &str) -> Result<Value> {
        if let Some(card) = std::iter::once(&st["head"]).chain(list(&st["parts"]))
            .find(|p| ps::eq(&s(&p["address"]), address) && p["body"].is_string())
        {
            return Ok(card.clone());
        }
        self.card(&json!(address))
    }

    fn step_report(&mut self) -> Result<()> {
        let line = self.report_line()?;
        self.out_last(&line)
    }

    /// The batch report: report.json with every part, and the short line a relay reads.
    fn report_line(&mut self) -> Result<Value> {
        // A close writer may have re-sent a whole Model Card from an older copy: its 结构 list goes back
        // to the one the compiler wrote, and the 共用 lines follow the current addresses.
        let heads = self.order();
        self.ensure_tree_models(&heads)?;
        if self.restore_structures()? > 0 {
            self.prefetch_tree_models(&heads)?;
        }
        if self.complete_structures()? > 0 {
            self.prefetch_tree_models(&heads)?;
        }
        if self.refresh_shared_for(&[])? > 0 {
            self.prefetch_tree_models(&heads)?;
        }
        let mut reports = Vec::new();
        for model in self.order() {
            let st = self.model_of(&json!(model))?;
            let mut style: i64 = 0;
            if !list(&st["parts"]).is_empty() {
                // Shared parts belong to their home models, which this batch does not change.
                let check = Check {
                    model: model.clone(),
                    skip_shared: true,
                    max_sentences: self.p.max_sentences,
                    max_chars: self.p.max_chars,
                    max_steps: self.p.max_steps,
                    max_explain_sentences: self.p.max_explain_sentences,
                    max_explain_chars: self.p.max_explain_chars,
                    ..Check::default()
                };
                let lines = check.run(self.zt()?)?;
                let last = lines.iter().filter(|l| FAULTS_LINE.is_match(l)).next_back().cloned().unwrap_or_default();
                style = if last.is_empty() { -1 } else { ps::int(&json!(FAULTS_PREFIX.replace(&last, "").into_owned()))? };
            }
            let mut kinds: CiMap<i64> = CiMap::new();
            for r in list(&st["relations"]) {
                let k = s(&r["kind"]);
                let n = kinds.get(&k).copied().unwrap_or(0);
                kinds.insert(&k, n + 1);
            }
            let kinds: Map<String, Value> = kinds.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
            let order = list(&st["build"]["order"]);
            let chains = list(&st["build"]["chains"]);
            let m = self.m(&model).clone();
            let status = s(&m["status"]);
            let status = if ps::is_in(&status, &["failed", "skipped"]) && !m["status"].is_null() {
                m["status"].clone()
            } else if ps::eq(&status, "brief") && !m["status"].is_null() {
                json!("failed")
            } else {
                json!("done")
            };
            let parts: Vec<Value> = order
                .iter()
                .map(|o| json!({ "address": o["address"], "facet": o["facet"], "emphasis": o["emphasis"], "line": o["line"] }))
                .collect();
            let charts = pipe(&st["parts"]).into_iter().filter(|p| CHART.is_match(&s(&p["body"]))).count();
            let todo: Vec<Value> = pipe(&st["parts"]).into_iter().filter(|p| TODO_LINE.is_match(&s(&p["body"]))).map(|p| p["address"].clone()).collect();
            let total = order.iter().filter(|o| truthy(&o["derivation"]) && !ps::eq(&s(&o["line"]), "shared")).count();
            let longest = chains.iter().map(|c| ps::int(&c["length"]).unwrap_or(0)).chain([0]).max().unwrap_or(0);
            let shared = order.iter().filter(|o| ps::eq(&s(&o["line"]), "shared") && !o["line"].is_null()).count();
            let count = |v: &Value| list(v).len();
            let build = &st["build"];
            let issues: Vec<Value> = pipe(&st["issues"])
                .into_iter()
                .map(|i| match i {
                    Value::String(t) => json!(t),
                    other => json!(ps::json_compact(other)),
                })
                .collect();
            let formal_faults = count(&build["formal_shape"])
                + count(&build["setting_dependency"])
                + count(&build["criterion_unbound"])
                + count(&build["result_unbound"])
                + count(&build["proof_unbound"])
                + count(&build["experiment_unbound"])
                + count(&build["symbol_uncovered"]);
            reports.push(json!({
                "model": model,
                "level": st["level"],
                "status": status,
                "error": m["error"],
                "parts": parts,
                "relations": count(&st["relations"]),
                "kinds": kinds,
                "neighbours": count(&st["neighbours"]),
                "loose": count(&st["loose"]),
                "charts": charts,
                "todo": todo,
                "derivations": {
                    "total": total,
                    "explained": Self::explained_of(&st)?.len(),
                    "chains": chains.iter().filter(|c| c["length"].as_f64().is_some_and(|l| l >= 2.0)).count(),
                    "longest": longest,
                },
                "split": ps::int(&m["split"]).unwrap_or(0),
                "moved": list(&m["moved"]),
                "shared": shared,
                "tolerated": count(&build["tolerated"]),
                "style": style,
                "faults": {
                    "closure": count(&build["closure"]),
                    "forward": count(&build["forward"]),
                    "unanchored": count(&build["unanchored"]),
                    "beyond_level": count(&build["beyond_level"]),
                    "empirical": count(&build["empirical_shape"]) + count(&build["estimate_unbound"]) + count(&build["spec_unbound"]) + count(&build["test_unbound"]) + count(&build["variable_uncovered"]),
                    "formal": formal_faults,
                },
                "issues": issues,
                "notes": list(&m["notes"]),
            }));
            self.record_step(
                &model,
                "report",
                json!({
                    "status":s(&self.m(&model)["status"]),
                    "parts":reports.last().map(|r| list(&r["parts"]).len()).unwrap_or(0),
                    "todo":todo.len(),
                    "derivations":total,
                    "explained":Self::explained_of(&st)?.len(),
                    "style":style,
                    "build_faults":count(&build["closure"])+count(&build["forward"])+count(&build["unanchored"])+count(&build["beyond_level"])+formal_faults
                }),
            );
        }
        self.save_state()?;
        // The full report (every part with its facet) goes to report.json; the printed line is relayed
        // by an agent and carries counts only. On grossman2002integration trial 12 the relay cut three
        // models' part lists to a note, and the models stage threw on it.
        let file = ps::join(&self.p.work, "report.json");
        util::write_text(&file, &ps::json_pretty(&json!({ "models": reports })))?;
        let brief: Vec<Value> = reports.iter().map(Self::brief_report).collect();
        Ok(json!({ "models": brief, "file": file }))
    }

    /// One model's report line for the relay: the part list becomes its count and its core count,
    /// the moved Cards their count.
    fn brief_report(report: &Value) -> Value {
        let mut brief = report.clone();
        let parts = list(&report["parts"]);
        brief["parts"] = json!(parts.len());
        brief["core"] = json!(parts.iter().filter(|p| ps::eq(&s(&p["emphasis"]), "core")).count());
        brief["moved"] = json!(list(&report["moved"]).len());
        brief
    }

    // --- resume ---------------------------------------------------------------------------------

    /// R235/R236: finish a model that a stopped batch left partly written. The accepted plan
    /// and its part map are reused; only the first missing step's own work is offered, in build
    /// order, so a later fill never starts from a premise that is still `待写`.
    fn step_resume(&mut self) -> Result<()> {
        let mut jobs = Vec::new();
        let mut reports = Vec::new();
        for model in self.model_list() {
            let report = self.resume_model(&model, &mut jobs)?;
            reports.push(report);
            self.save_state()?;
        }
        self.save_state()?;
        self.out_last(&json!({ "models": reports, "jobs": jobs }))
    }

    fn resume_model(&mut self, model: &str, jobs: &mut Vec<Value>) -> Result<Value> {
        let plan_path = ps::join(&self.dir(model), "plan.json");
        if !ps::exists(&plan_path) {
            bail!("{model}: no accepted plan at {plan_path}; plan and build the model first");
        }
        let state = self.m(model).clone();
        let status = s(&state["status"]);
        if !ps::is_in(&status, &["built", "derived", "reviewed"]) {
            bail!(
                "{model}: no accepted build in state.json (status `{status}`); plan and build the model first"
            );
        }
        let ids = state["ids"]
            .as_object()
            .filter(|ids| !ids.is_empty())
            .with_context(|| format!("{model}: no accepted part map; plan and build the model first"))?;
        let plan = self.plan(model)?;
        if !ps::eq(&s(&plan["model"]), model) {
            bail!("{model}: the accepted plan describes `{}`", s(&plan["model"]));
        }
        let plan_hash = Self::file_hash(&plan_path)?;
        if truthy(&state["plan_hash"]) && !ps::eq(&s(&state["plan_hash"]), &plan_hash) {
            bail!("{model}: plan.json changed after the accepted build; keep the accepted plan or start a deliberate rebuild");
        }
        let structure = self.model_of(&json!(model))?;
        let order: Vec<String> = list(&structure["build"]["order"])
            .into_iter()
            .map(|o| s(&o["address"]))
            .collect();
        let mut reused = serde_json::Map::new();
        let mut missing: Vec<String> = Vec::new();
        let mut fill: Vec<String> = Vec::new();
        let mut derive: Vec<String> = Vec::new();
        let mut missing_id = std::collections::BTreeMap::new();
        let plan_parts = self.effective_plan_parts(model, &plan);
        for part in &plan_parts {
            let id = s(&part["id"]);
            if id.is_empty() {
                continue;
            }
            let address = match ids.get(&id) {
                Some(value) => s(value),
                None => String::new(),
            };
            if address.is_empty() {
                bail!("{model}: plan id `{id}` has no address in the part map");
            }
            let card = match self.card_or_missing(&address)? {
                Some(card) => card,
                None => bail!("missing part: plan id `{id}` names `{address}`, which the archive does not hold; keep the accepted part map or rebuild the model as a new revision"),
            };
            let expected = if truthy(&state["facets"][&id]) { s(&state["facets"][&id]) } else { s(&part["facet"]) };
            let actual = s(&card["facet"]);
            if !expected.trim().is_empty() && !ps::eq(actual.trim(), expected.trim()) {
                bail!("stale part: `{address}` has facet `{actual}`, the accepted plan says `{expected}`; keep the accepted plan's part or re-plan the model");
            }
            let written = !unwritten(&card);
            if written {
                reused.insert(address.clone(), json!(crate::calls::authored_fingerprint(&card)));
                continue;
            }
            missing.push(address.clone());
            missing_id.insert(address.clone(), id);
            if truthy(&part["take"]) {
                continue;
            }
            if derives(part) {
                derive.push(address);
            } else {
                fill.push(address);
            }
        }
        // A shared part belongs to its home model: this model waits instead of writing it.
        for address in &missing {
            if let Some(id) = missing_id.get(address)
                && plan_parts.iter().any(|p| ps::eq(&s(&p["id"]), id) && truthy(&p["take"]))
            {
                bail!("shared part {address} (plan id `{id}`) is still unwritten in its home model; finish that model instead of writing its Card here");
            }
        }
        let head_card = match self.card_or_missing(model)? {
            Some(card) => card,
            None => bail!("missing part: the Model Card `{model}` is gone; keep the accepted part map or rebuild the model as a new revision"),
        };
        let head_missing = unwritten(&head_card) || s(&head_card["body"]).trim().is_empty();
        if !head_missing {
            reused.insert(model.to_string(), json!(crate::calls::authored_fingerprint(&head_card)));
        }
        let from = if head_missing {
            Some(model.to_string())
        } else {
            order.iter().find(|address| missing.iter().any(|m| m == *address)).cloned()
        };
        if from.is_none() && !missing.is_empty() {
            bail!("{model}: the part map names Cards the checked model does not hold; rebuild the model as a new revision");
        }
        let mut emitted = Vec::new();
        let mut round = "none";
        let mut emitted_fill: Vec<String> = Vec::new();
        let mut emitted_derive: Vec<String> = Vec::new();
        if head_missing {
            round = "fill";
            // #194: one job per model holds the Model Card and every missing fill part, continuing the
            // model's conversation; a resume's own batch has no session table, so the job runs once from
            // its fallback files.
            let start = from.as_ref().and_then(|first| fill.iter().position(|a| a == first)).unwrap_or(0);
            let mut todo: Vec<Value> = Vec::new();
            for address in fill.iter().skip(start) {
                let id = missing_id.get(address).context("missing part map id")?;
                let part = plan_parts.iter().find(|p| ps::eq(&s(&p["id"]), id)).context("missing plan part")?;
                todo.push(part.clone());
            }
            let job = self.resume_fill_job(model, &plan, &todo, true)?;
            let addresses = self.state["jobs"][s(&job["id"])]["addresses"].clone();
            for address in list(&addresses) {
                emitted_fill.push(s(address));
            }
            emitted.push(json!({"tool":"fill","job":job["id"],"addresses":addresses}));
            jobs.push(job);
        } else if let Some(first) = from.clone() {
            if fill.iter().any(|a| *a == first) {
                round = "fill";
                let start = fill.iter().position(|a| *a == first).unwrap_or(0);
                let mut parts = Vec::new();
                for address in fill.iter().skip(start) {
                    let key: &str = address;
                    let id = missing_id.get(key).context("missing part map id")?;
                    let part = plan_parts.iter().find(|p| ps::eq(&s(&p["id"]), id)).context("missing plan part")?;
                    parts.push(part.clone());
                }
                let job = self.resume_fill_job(model, &plan, &parts, false)?;
                let addresses = self.state["jobs"][s(&job["id"])]["addresses"].clone();
                for address in list(&addresses) {
                    emitted_fill.push(s(address));
                }
                emitted.push(json!({"tool":"fill","job":job["id"],"addresses":addresses}));
                jobs.push(job);
            } else {
                round = "derive";
                let start = derive.iter().position(|a| *a == first).unwrap_or(0);
                let mut parts = Vec::new();
                for address in derive.iter().skip(start) {
                    let key: &str = address;
                    let id = missing_id.get(key).context("missing part map id")?;
                    let part = plan_parts.iter().find(|p| ps::eq(&s(&p["id"]), id)).context("missing plan part")?;
                    parts.push(part.clone());
                }
                let text = self.writer_packet(model, &parts, true)?;
                let plan_ids = parts.iter().map(|part| part["id"].clone()).collect();
                let mut job = self.new_job(model, "d", plan_ids, &text, "按以上说明完成你的推导分卡，最后每张分卡回复一行 JSON。")?;
                self.continue_model(&mut job, model, &self.docs.fill)?;
                let addresses = self.state["jobs"][s(&job["id"])]["addresses"].clone();
                for address in list(&addresses) {
                    emitted_derive.push(s(address));
                }
                emitted.push(json!({"tool":"derive","job":job["id"],"addresses":addresses}));
                jobs.push(job);
            }
        }
        let complete = !head_missing && missing.is_empty();
        let status_now = if round == "derive" { "derived".to_string() } else { status.clone() };
        if status_now != status {
            self.m_mut(model)["status"] = json!(status_now);
        }
        self.record_step(
            model,
            "resume",
            json!({"round":round,"from":from,"missing":missing.len(),"fill":emitted_fill.len(),"derive":emitted_derive.len(),"reused":reused.len(),"complete":complete,"jobs":emitted.len()}),
        );
        Ok(json!({
            "model": model,
            "status": self.m(model)["status"],
            "plan_hash": plan_hash,
            "from": from,
            "missing": missing,
            "fill": emitted_fill,
            "derive": emitted_derive,
            "reused": reused,
            "complete": complete,
            "round": round,
            "jobs": emitted,
        }))
    }

    /// The Model Card's block in the model's one fill job.
    fn head_text(&mut self, model: &str, plan: &Value) -> Result<String> {
        let card = self.card(&json!(model))?;
        let id_values: Vec<String> = self.m(model)["ids"].as_object().map(|ids| ids.values().map(s).collect()).unwrap_or_default();
        let outside: Vec<String> = pipe(&card["outbound"])
            .into_iter()
            .filter(|o| !truthy(&o["broken"]) && !ps::is_in(&s(&o["address"]), &id_values))
            .map(|o| format!("- [[{}]] {}", s(&o["address"]), s(&o["title"])))
            .collect();
        let mut card_text = format!("## 模型卡：[[{model}]] {}\n\n- 要写：问题、概要（三到五句）、结构、关联、来源。保留 **结构** 一节原样。\n- 内容：{}\n", s(&card["title"]), s(&plan["card"]));
        if !outside.is_empty() {
            card_text += &format!("- 保留这些模型外的链接，每个放进一句说明关系的话，句首用「参照」「对应」「对照」或「例示」，不用「依赖」「基于」（模型只依赖自己的分卡）：\n{}\n", outside.join("\n"));
        }
        if ps::eq(&s(&plan["level"]), "concept") {
            card_text += "- 概念模型：用文字说清问题、机制和结论，不写推导。\n";
        }
        if ps::eq(&s(&plan["level"]), "empirical") {
            card_text += "- 实证模型：写 **问题**、**数据**（一两句）、**关联**、来源。**估计对象** 和 **主要估计** 两节由脚本写好，原样保留。**设计** 一节第一行冒号前的设计类型原样保留，冒号后写一两句比较（谁和谁比，变异从哪里来）。\n";
        }
        if super::formal::is_formal_model(plan, truthy(&self.m(model)["math_unit"])) {
            card_text += "- 形式模型：写 **问题**、**原语与判据**（两三句，链接核心判据卡）、**关联**、来源。**目标对象与标签**、**主要结果**、**结构**（及 **引入**、**分部**）由脚本写好，原样保留。\n";
        }
        let current = s(&card["body"]);
        if !current.is_empty() {
            card_text += &format!("\n### 模型卡现在的正文\n\n{current}\n");
        }
        Ok(card_text)
    }

    const FILL_PROMPT: &str = "按以上说明完成你的任务，最后每张分卡回复一行 JSON。";

    fn fill_packet(&mut self, model: &str, plan: &Value, parts: &[Value], head: bool) -> Result<String> {
        let mut text = if head { self.head_text(model, plan)? + "\n" } else { String::new() };
        text += &self.writer_packet(model, parts, false)?;
        Ok(text)
    }

    /// Round 1 of a model: ONE job holding the Model Card and every part the plan fills, in build
    /// order, continuing the model's conversation (#194). Its allow list names the Model Card and
    /// every part, and the state's `jobs` map records them, so `close` still finds both.
    fn fill_job(&mut self, model: &str, plan: &Value, todo: &[Value]) -> Result<Value> {
        self.allocate_fill_job(model, plan, todo, true)
    }

    fn allocate_fill_job(&mut self, model: &str, plan: &Value, todo: &[Value], head: bool) -> Result<Value> {
        let text = self.fill_packet(model, plan, todo, head)?;
        let ids: Vec<Value> = todo.iter().map(|p| p["id"].clone()).collect();
        let mut job = self.new_job(model, "f", ids, &text, Self::FILL_PROMPT)?;
        if head {
            let job_id = s(&job["id"]);
            let mut addresses = vec![model.to_owned()];
            addresses.extend(strings(&self.state["jobs"][&job_id]["addresses"]));
            self.state["jobs"][&job_id]["addresses"] = json!(addresses);
            let allow = s(&self.state["jobs"][&job_id]["allow"]);
            util::write_text(&allow, &(addresses.join("\n") + "\n"))?;
        }
        self.continue_model(&mut job, model, &self.docs.fill)?;
        Ok(job)
    }

    fn refresh_fill_job(&mut self, model: &str, id: &str) -> Result<()> {
        let mut packet = self.state["jobs"][id].clone();
        if packet["round"] != "f" || packet["model"] != model {
            bail!("{model}: missing saved fill assignment {id}");
        }
        packet["id"] = json!(id);
        let plan = self.plan(model)?;
        let mut parts = Vec::new();
        for part_id in strings(&packet["ids"]) {
            parts.push(self.plan_part(model, &part_id)?
                .with_context(|| format!("{model}: missing saved fill part {part_id}"))?);
        }
        let addresses = strings(&packet["addresses"]);
        let head = addresses.first().is_some_and(|at| ps::eq(at, model));
        let part_addresses = if head { &addresses[1..] } else { addresses.as_slice() };
        let resolved = self.resolve_job_addresses(model, &parts, part_addresses)?;
        let authorized = head.then_some(model).into_iter().chain(resolved.iter().map(String::as_str))
            .collect::<Vec<_>>().join("\n") + "\n";
        let allow = packet["allow"].as_str().context("saved fill assignment has no ALLOW path")?;
        let text = self.fill_packet(model, &plan, &parts, head)?;
        let needs_write = match std::fs::read(allow) {
            Ok(bytes) => bytes.as_slice() != authorized.as_bytes(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Err(error) => return Err(error).with_context(|| format!("read saved fill ALLOW {allow}")),
        };
        if needs_write {
            util::write_atomic(allow, &authorized)?;
        }
        self.write_job_markdown(&packet, &text)
    }

    fn resolve_job_addresses(&self, model: &str, parts: &[Value], addresses: &[String]) -> Result<Vec<String>> {
        if parts.len() != addresses.len() {
            bail!("{model}: saved job has mismatched plan IDs and ALLOW addresses");
        }
        let mut resolved = Vec::with_capacity(parts.len());
        for (part, address) in parts.iter().zip(addresses) {
            let current = self.resolve(&part["id"], model)?;
            if truthy(&part["take"]) || !ps::eq(&current, address) {
                bail!("{model}: saved job no longer owns {address}");
            }
            resolved.push(current);
        }
        Ok(resolved)
    }

    fn resume_fill_job(&mut self, model: &str, plan: &Value, parts: &[Value], head: bool) -> Result<Value> {
        let ids = json!(parts.iter().map(|p| &p["id"]).collect::<Vec<_>>());
        let mut addresses = if head { vec![model.to_owned()] } else { Vec::new() };
        for part in parts {
            addresses.push(self.resolve(&part["id"], model)?);
        }
        let addresses = json!(addresses);
        let saved = self.state["jobs"].as_object().into_iter().flatten().find_map(|(id, job)| {
            (job["model"] == model && job["round"] == "f" && job["ids"] == ids && job["addresses"] == addresses)
                .then(|| (id.clone(), job["file"].clone()))
        });
        let Some((id, file)) = saved else {
            return self.allocate_fill_job(model, plan, parts, head);
        };
        self.refresh_fill_job(model, &id)?;
        let mut job = json!({
            "id": id, "files": [self.docs.fill, ps::join(&self.dir(model), "setting.md"), file],
            "prompt": Self::FILL_PROMPT,
        });
        self.continue_model(&mut job, model, &self.docs.fill)?;
        Ok(job)
    }

    /// A content job that continues the model's conversation: `continue` names the brief's job id,
    /// and `fallback` holds the files of a fresh conversation when that session is gone (#194).
    fn continue_model(&self, job: &mut Value, model: &str, first: &str) -> Result<()> {
        let job_id = s(&job["id"]);
        let dir = self.dir(model);
        job["continue"] = json!(format!("{}:brief", Self::slug(model)));
        job["fallback"] = json!([first, ps::join(&dir, "setting.md"), self.state["jobs"][&job_id]["file"]]);
        Ok(())
    }

    // --- explain --------------------------------------------------------------------------------

    /// `Get-OwnDerivations`: the model's own filed Derivation parts, in build order (M7).
    fn own_derivations(st: &Value) -> Result<Vec<String>> {
        own_derivations_strict(st)
    }

    /// The own Derivation parts whose 思路 does not start with the chain position line the
    /// current chain and results give them. A chain of one part needs no position line.
    fn misplaced(st: &Value, own: &[String], body: &dyn Fn(&str) -> String) -> Vec<String> {
        stale_positions(&st["build"], own, body)
    }

    fn bodies_of(st: &Value) -> CiMap<String> {
        let mut bodies = CiMap::new();
        for p in list(&st["parts"]) {
            bodies.insert(&s(&p["address"]), s(&p["body"]));
        }
        bodies
    }

    /// `Get-Explained`.
    fn explained_of(st: &Value) -> Result<Vec<String>> {
        let bodies = Self::bodies_of(st);
        Ok(Self::own_derivations(st)?
            .into_iter()
            .filter(|a| text::explained(&bodies.get(a).cloned().unwrap_or_default()))
            .collect())
    }

    /// `Get-ExplainCheckCommand`: the SELF-CHECK line of an explain job file.
    fn explain_check_command(&self, id: &str) -> String {
        format!(
            "zt-digest model -Step explain-check -Work \"{}\" -Job \"{id}\" -MaxSentences {} -MaxChars {} -MaxSteps {} {}",
            self.p.work, self.p.max_sentences, self.p.max_chars, self.p.max_steps, self.explain_args
        )
    }

    /// `Get-ExplainState`.
    fn explain_state(&mut self) {
        if !truthy(&self.state["explain"]) {
            self.state["explain"] = json!({ "models": [], "settings": {}, "jobs": {}, "refused": {}, "blocked": {} });
        }
    }

    /// `Test-ExplainJob`: what explain-apply would do with one job's result
    /// file, without a write.
    fn test_explain_job(&mut self, id: &str, file: &str) -> Result<ExplainCheck> {
        self.explain_state();
        let j = self.state["explain"]["jobs"][id].clone();
        if !truthy(&j) {
            bail!("no explain job {id}");
        }
        let mut r = ExplainCheck::default();
        let done = strings(&j["done"]);
        let todo: Vec<String> = pipe(&j["addresses"]).into_iter().map(s).filter(|a| !ps::is_in(a, &done)).collect();
        if todo.is_empty() {
            return Ok(r);
        }
        let mut entries: Vec<Value> = Vec::new();
        if ps::exists(file) {
            match util::read_json(file) {
                Ok(v) => entries = pipe(&v).into_iter().cloned().collect(),
                Err(e) => {
                    for a in &todo {
                        r.faults.insert(a, format!("the result file is not a JSON array: {e:#}"));
                    }
                }
            }
        } else {
            for a in &todo {
                r.faults.insert(a, "no result file".into());
            }
        }
        let calls: Vec<(&str, Value)> = todo.iter().map(|a| ("get_card", json!({ "at": a }))).collect();
        let mut cards: CiMap<Value> = CiMap::new();
        for c in self.reads(&calls)? {
            cards.insert(&s(&c["address"]), c);
        }
        for a in &todo {
            if r.faults.contains(a) {
                continue;
            }
            let Some(e) = entries.iter().find(|e| truthy(e) && ps::eq(&s(&e["address"]), a)) else {
                r.faults.insert(a, "no entry for this part in the result file".into());
                continue;
            };
            if truthy(&e["blocked"]) {
                r.blocked.push(format!("{a}: {}", s(&e["blocked"])));
                continue;
            }
            let card = cards.get(a).cloned().unwrap_or(Value::Null);
            let body = s(&card["body"]);
            if body.trim() != s(&j["bodies"][a]).trim() {
                r.refused.push(format!("{a}: the part changed after its job"));
                continue;
            }
            if s(&e["idea"]).trim().is_empty() || s(&e["meaning"]).trim().is_empty() {
                r.faults.insert(a, "idea and meaning must not be empty".into());
                continue;
            }
            let new = text::add_explanation(&body, &s(&e["idea"]), &e["notes"], &s(&e["meaning"]), &s(&j["positions"][a]));
            if text::core(&new) != text::core(&body) {
                r.refused.push(format!("{a}: inserting the explanation would change 起点, a step, or 结果"));
                continue;
            }
            r.candidates.push(Candidate { address: a.clone(), title: s(&card["title"]), facet: s(&card["facet"]), body: new, old: body, base: edit_base(&card)?.to_string() });
        }
        if r.candidates.is_empty() {
            return Ok(r);
        }
        // The new bodies pass R2 to R19; the setting gives the term table (R6). Only a fault the
        // explanation adds counts: a fault the old body already has stays and is reported as kept.
        let model_addr = s(&j["model"]);
        let setting = s(&self.state["explain"]["settings"][&model_addr]);
        let setting_card = if setting.is_empty() { Value::Null } else { self.card(&json!(setting))? };
        let (model_level, model_form) = self
            .model_of(&json!(model_addr))
            .map(|st| (st["level"].clone(), st["form"].clone()))
            .unwrap_or_else(|_| (self.m(&model_addr)["level"].clone(), Value::Null));
        let old_items: Vec<Value> = r
            .candidates
            .iter()
            .map(|c| json!({ "address": c.address, "title": c.title, "body": c.old, "facet": c.facet, "level": model_level, "form": model_form }))
            .collect();
        let new_items: Vec<Value> = r
            .candidates
            .iter()
            .map(|c| json!({ "address": c.address, "title": c.title, "body": c.body, "facet": c.facet, "level": model_level, "form": model_form }))
            .collect();
        let old = self.style_faults(old_items, "old.json", false, &setting, &setting_card)?;
        let all = self.style_faults(new_items, "new.json", true, &setting, &setting_card)?;
        let mut pass = Vec::new();
        for c in std::mem::take(&mut r.candidates) {
            let mut before: Vec<String> = old.get(&c.address).cloned().unwrap_or_default();
            let now: Vec<String> = all.get(&c.address).cloned().unwrap_or_default();
            let mut added = Vec::new();
            for f in &now {
                match before.iter().position(|b| b == f) {
                    Some(i) => {
                        before.remove(i);
                    }
                    None => added.push(f.clone()),
                }
            }
            let was: Vec<String> = now.iter().filter(|f| !ps::is_in(f, &added)).cloned().collect();
            if !was.is_empty() {
                r.kept.push(format!("{}: {}", c.address, was.join(" | ")));
            }
            if !added.is_empty() {
                r.faults.insert(&c.address, added.join(" | "));
            } else {
                pass.push(c);
            }
        }
        r.candidates = pass;
        Ok(r)
    }

    /// The R faults zt-check finds in these entries (with the setting for its term table).
    fn style_faults(&mut self, items: Vec<Value>, name: &str, explain: bool, setting: &str, setting_card: &Value) -> Result<CiMap<Vec<String>>> {
        let mut to_check = items;
        if !setting.is_empty() {
            to_check.push(json!({
                "address": setting,
                "title": s(&setting_card["title"]),
                "body": s(&setting_card["body"]),
                "facet": s(&setting_card["facet"]),
            }));
            // P2b-1: include `<setting>|a` (formal notation card) and its 1-hop `沿用 [[...]]`
            // borrowed notation card when present so R6 reads the exact same term table (Astra #11).
            let notation_addr = format!("{setting}|a");
            if let Ok(notation_card) = self.card(&json!(notation_addr))
                && !s(&notation_card["body"]).is_empty()
            {
                let nb = s(&notation_card["body"]);
                to_check.push(json!({
                    "address": notation_addr,
                    "title": s(&notation_card["title"]),
                    "body": nb,
                    "facet": s(&notation_card["facet"]),
                }));
                if zt_check::text::term_table(&nb).is_empty() {
                    for borrowed in zt_check::formal::borrowed_notation_targets(&nb) {
                        if let Ok(bcard) = self.card(&json!(borrowed))
                            && !zt_check::text::term_table(&s(&bcard["body"])).is_empty()
                        {
                            to_check.push(json!({
                                "address": borrowed,
                                "title": s(&bcard["title"]),
                                "body": s(&bcard["body"]),
                                "facet": s(&bcard["facet"]),
                            }));
                            break;
                        }
                    }
                }
            }
        }
        let temp = std::env::temp_dir().display().to_string();
        let entries_file = ps::join(&temp, &format!("explain-{}-{name}", std::process::id()));
        util::write_text(&entries_file, &ps::json_pretty(&Value::Array(to_check)))?;
        let check = Check {
            json: entries_file.clone(),
            setting: setting.to_string(),
            max_sentences: self.p.max_sentences,
            max_chars: self.p.max_chars,
            max_steps: self.p.max_steps,
            max_explain_sentences: self.p.max_explain_sentences,
            max_explain_chars: self.p.max_explain_chars,
            require_explain: explain,
            ..Check::default()
        };
        // zt-check failing to run is an error: nothing unchecked is written.
        let checked = check.run(self.zt()?);
        let _ = std::fs::remove_file(&entries_file);
        let mut out: CiMap<Vec<String>> = CiMap::new();
        for line in checked? {
            if let Some(c) = STYLE_FAULT.captures(&line)
                && !ps::eq(&c[1], setting)
            {
                let mut faults = out.get(&c[1]).cloned().unwrap_or_default();
                faults.push(c[2].to_string());
                out.insert(&c[1], faults);
            }
        }
        Ok(out)
    }

    fn step_explain_check(&mut self) -> Result<()> {
        self.explain_state();
        let job = self.p.job.clone();
        if job.is_empty() || !self.state["explain"]["jobs"].as_object().is_some_and(|j| j.contains_key(&job)) {
            bail!("explain-check needs -Job <an explain job id>");
        }
        let file = if self.p.file.is_empty() {
            resolve_explain_out_path(&self.p.work, &s(&self.state["explain"]["jobs"][&job]["out"]))?
        } else {
            self.p.file.clone()
        };
        let r = self.test_explain_job(&job, &file)?;
        let mut lines = Vec::new();
        for (a, f) in r.faults.iter() {
            lines.push(format!("{a} explain {f}"));
        }
        for t in &r.refused {
            lines.push(REFUSED.replace(t, "${1} refused ").into_owned());
        }
        for t in &r.blocked {
            lines.push(format!("(blocked, not counted) {t}"));
        }
        for t in &r.kept {
            lines.push(format!("(kept: the old body has these faults; not yours, not counted) {t}"));
        }
        for c in &r.candidates {
            lines.push(format!("{} ok", c.address));
        }
        lines.push(format!("faults: {}", r.faults.len() + r.refused.len()));
        util::print_lines(&lines)
    }

    fn step_explain_apply(&mut self) -> Result<()> {
        self.explain_state();
        let mut applied = 0usize;
        let mut refused: Vec<(String, String)> = Vec::new();
        let mut blocked: Vec<(String, String)> = Vec::new();
        let mut jobs = Vec::new();
        let mut edits = Vec::new();
        let mut done: Vec<(String, String)> = Vec::new();
        let mut kept: Vec<String> = Vec::new();
        let first = |t: &str| t.split(": ").next().unwrap_or_default().to_string();
        for id in ps::keys(&self.state["explain"]["jobs"]) {
            let j = self.state["explain"]["jobs"][&id].clone();
            let jdone = strings(&j["done"]);
            if !pipe(&j["addresses"]).into_iter().any(|a| !ps::is_in(&s(a), &jdone)) {
                continue;
            }
            let model = s(&j["model"]);
            let out_file = resolve_explain_out_path(&self.p.work, &s(&j["out"]))?;
            let r = self.test_explain_job(&id, &out_file)?;
            kept.extend(r.kept.iter().cloned());
            for t in &r.blocked {
                blocked.push((model.clone(), t.clone()));
                done.push((id.clone(), first(t)));
            }
            for t in &r.refused {
                refused.push((model.clone(), t.clone()));
                done.push((id.clone(), first(t)));
            }
            for c in &r.candidates {
                edits.push(json!({ "tool": "edit_card", "arguments": { "at": c.address, "body": c.body, "base": c.base } }));
                applied += 1;
                done.push((id.clone(), c.address.clone()));
            }
            if r.faults.is_empty() {
                continue;
            }
            // §3.7: a refused part goes back to the same conversation, at most three rounds.
            if ps::int(&j["round"]).unwrap_or(0) >= 3 {
                for (a, f) in r.faults.iter() {
                    refused.push((model.clone(), format!("{a}: {f}")));
                    done.push((id.clone(), a.clone()));
                }
                continue;
            }
            // Once per round: the same conversation rewrites the refused parts into a new result file
            // (§3.7: at most three rounds, so round 2 and round 3 each get one follow-up).
            let round = ps::int(&j["round"]).unwrap_or(1) + 1;
            let seq = self.next_seq();
            let out = ps::join(&ps::join(&self.p.work, "out"), &format!("explain-{seq}.json"));
            self.state["explain"]["jobs"][&id]["round"] = json!(round);
            self.state["explain"]["jobs"][&id]["out"] = json!(out);
            let dir = self.dir(&model);
            let follow = ps::join(&dir, &format!("explain-follow-{seq}.md"));
            let lines: Vec<String> = r.faults.iter().map(|(a, f)| format!("- [[{a}]]：{f}")).collect();
            util::write_text(
                &follow,
                &format!(
                    "# 补充任务（改正这些分卡的解释）\n\n新的结果文件: {out}\nSELF-CHECK: {}\n\n脚本没有写入下面的分卡。改正每张分卡的问题，只为它们写新的结果文件。写完后运行 SELF-CHECK，直到最后一行是 `faults: 0`：\n\n{}\n",
                    self.explain_check_command(&id),
                    lines.join("\n")
                ),
            )?;
            jobs.push(json!({
                "id": format!("{id}+{round}"),
                "continue": id,
                "files": [follow],
                "fallback": [self.docs.explain, ps::join(&dir, "setting.md"), s(&j["file"]), follow],
                "prompt": "按以上补充说明改正，写出新的结果文件，最后只回复一行 JSON。",
            }));
        }
        for chunk in edits.chunks(25) {
            self.edits(chunk.to_vec())?;
        }
        for (job, address) in &done {
            let list_now: Vec<Value> = pipe(&self.state["explain"]["jobs"][job]["done"]).into_iter().cloned().chain([json!(address)]).collect();
            self.state["explain"]["jobs"][job]["done"] = Value::Array(list_now);
        }
        for (field, items) in [("refused", &refused), ("blocked", &blocked)] {
            for (model, text) in items {
                let mut now: Vec<Value> = pipe(&self.state["explain"][field][model]).into_iter().filter(|v| truthy(v)).cloned().collect();
                now.push(json!(text));
                self.state["explain"][field][model] = Value::Array(now);
            }
        }
        self.save_state()?;
        self.out_last(&json!({
            "applied": applied,
            "refused": refused.iter().map(|(_, t)| t).collect::<Vec<_>>(),
            "blocked": blocked.iter().map(|(_, t)| t).collect::<Vec<_>>(),
            "kept": kept,
            "jobs": jobs,
        }))
    }

    fn step_explain_report(&mut self) -> Result<()> {
        self.explain_state();
        let mut reports = Vec::new();
        for model in strings(&Value::Array(pipe(&self.state["explain"]["models"]).into_iter().cloned().collect())) {
            let st = self.model_of(&json!(model))?;
            let own = Self::own_derivations(&st)?;
            let explained = Self::explained_of(&st)?;
            let missing: Vec<String> = own.iter().filter(|a| !ps::is_in(a, &explained)).cloned().collect();
            let pick = |field: &str| -> Vec<Value> { pipe(&self.state["explain"][field][&model]).into_iter().filter(|v| truthy(v)).cloned().collect() };
            reports.push(json!({
                "model": model,
                "derivations": own.len(),
                "explained": explained.len(),
                "missing": missing,
                "refused": pick("refused"),
                "blocked": pick("blocked"),
            }));
        }
        self.out_last(&json!({ "models": reports }))
    }
}

/// `Get-OwnDerivations`: the model's own filed Derivation parts, in build order (M7).
/// Shared by `step_explain`, `explained_of`, `step_explain_report`, and `model_explain` so
/// planning, apply, and recheck agree on one strict predicate: requires `build.order` and `parts`
/// arrays, explicit boolean `filed` on every part (`filed == true` to qualify), explicit boolean
/// `derivation` (`derivation == true`), and an explicit non-empty non-shared `line`.
pub(crate) fn own_derivations_strict(st: &Value) -> Result<Vec<String>> {
    let order = st
        .get("build")
        .and_then(|b| b.get("order"))
        .and_then(Value::as_array)
        .context("get_model answer lacks `build.order` array")?;
    let parts = st
        .get("parts")
        .and_then(Value::as_array)
        .context("get_model answer lacks `parts` array")?;
    let mut filed_parts: HashSet<String> = HashSet::new();
    for (idx, p) in parts.iter().enumerate() {
        let Some(obj) = p.as_object() else {
            bail!("get_model answer parts[{idx}] must be a JSON object");
        };
        let Some(addr) = obj.get("address").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            bail!("get_model answer parts[{idx}] lacks non-empty string `address`");
        };
        let Some(filed) = obj.get("filed").and_then(Value::as_bool) else {
            bail!("get_model answer parts[{idx}] (`{addr}`) lacks boolean `filed`");
        };
        if filed {
            filed_parts.insert(addr.to_string());
        }
    }
    let mut out = Vec::new();
    for (idx, o) in order.iter().enumerate() {
        let Some(obj) = o.as_object() else {
            bail!("get_model answer build.order[{idx}] must be a JSON object");
        };
        let Some(addr) = obj.get("address").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            bail!("get_model answer build.order[{idx}] lacks non-empty string `address`");
        };
        let deriv = match obj.get("derivation") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                bail!("get_model answer build.order[{idx}] (`{addr}`) has non-boolean `derivation`");
            }
        };
        let Some(line) = obj.get("line").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            bail!("get_model answer build.order[{idx}] (`{addr}`) lacks non-empty string `line`");
        };
        if deriv && !line.eq_ignore_ascii_case("shared") && filed_parts.contains(addr) {
            out.push(addr.to_string());
        }
    }
    Ok(out)
}

/// Resolves a saved explain job's `out` path without depending on the resume process's working
/// directory (M3): absolute paths pass through, unambiguous `out/<file>` relative paths resolve
/// inside `work`, and ambiguous relative paths (e.g. `..` traversal or a cwd-relative prefix
/// like `old-work/out/explain-1.json`) are refused before apply.
pub(crate) fn resolve_explain_out_path(work: &str, raw_out: &str) -> Result<String> {
    let trimmed = raw_out.trim();
    if trimmed.is_empty() {
        bail!("saved explain job has empty `out` path");
    }
    let p = std::path::Path::new(trimmed);
    if p.is_absolute() {
        return Ok(trimmed.to_string());
    }
    let mut comps = Vec::new();
    for c in p.components() {
        match c {
            std::path::Component::Normal(seg) => comps.push(seg.to_string_lossy().into_owned()),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                bail!(
                    "saved explain job `out` path `{trimmed}` escapes work directory `{work}`; refusing ambiguous relative path"
                );
            }
        }
    }
    if comps.len() == 2 && comps[0].eq_ignore_ascii_case("out") {
        let work_path = std::path::Path::new(work);
        let base = if work_path.is_absolute() {
            work_path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(work_path))
                .unwrap_or_else(|_| work_path.to_path_buf())
        };
        return Ok(base.join("out").join(&comps[1]).to_string_lossy().into_owned());
    }
    bail!(
        "saved explain job `out` path `{trimmed}` is relative and depends on launch working directory; refusing ambiguous resume against work directory `{work}` (re-run plan or make `out` absolute)"
    )
}

/// The Derivation chains of a model: the runs of zt's `build.chains` (main and shared lines), and
/// every Side-line proof chain as zt-model-restructure files it: a Derivation part X, then its
/// continuations X|1, X|2, … while they are Side-line Derivation parts. A chain may start at X|1
/// when X is no Derivation part (a proof hung under a setting or a result). Each chain is
/// `{parts, after, before}` like a zt chain: `after` is the card it hangs under, `before` the card
/// that ends it, when the model has one.
pub(crate) fn proof_chains(build: &Value) -> Vec<Value> {
    let mut chains: Vec<Value> = list(&build["chains"]).into_iter().cloned().collect();
    // Deduplicate against Side chains already emitted by `src/model.rs` `build_report` (F4).
    let mut seen_parts: HashSet<String> = HashSet::new();
    for c in &chains {
        for a in pipe(&c["parts"]) {
            seen_parts.insert(s(a).to_ascii_lowercase());
        }
    }
    let side: Vec<String> = list(&build["order"])
        .into_iter()
        .filter(|o| truthy(&o["derivation"]) && ps::eq(&s(&o["line"]), "side"))
        .map(|o| s(&o["address"]))
        .collect();
    let known: Vec<String> = list(&build["order"]).into_iter().map(|o| s(&o["address"])).collect();
    let numbered = |a: &str| -> Option<(String, u64)> {
        let (prefix, last) = a.rsplit_once('|')?;
        last.parse::<u64>().ok().map(|n| (prefix.to_string(), n))
    };
    let previous = |a: &str| -> Option<String> { numbered(a).map(|(prefix, n)| if n > 1 { format!("{prefix}|{}", n - 1) } else { prefix }) };
    let next = |a: &str| -> String {
        match numbered(a) {
            Some((prefix, n)) => format!("{prefix}|{}", n + 1),
            None => format!("{a}|1"),
        }
    };
    for head in &side {
        if seen_parts.contains(&head.to_ascii_lowercase()) {
            continue;
        }
        if previous(head).is_some_and(|p| ps::is_in(&p, &side)) {
            continue;
        }
        let mut parts = vec![head.clone()];
        let mut at = next(head);
        while ps::is_in(&at, &side) && !ps::is_in(&at, &parts) {
            parts.push(at.clone());
            at = next(&at);
        }
        for p in &parts {
            seen_parts.insert(p.to_ascii_lowercase());
        }
        let after = previous(head).or_else(|| head.rsplit_once('|').map(|(p, _)| p.to_string()));
        let before = ps::is_in(&at, &known).then_some(at);
        chains.push(json!({ "parts": parts, "length": parts.len(), "after": after, "before": before }));
    }
    chains
}

/// The own Derivation parts whose 思路 does not start with the position line their chain
/// (`proof_chains`) and its current results give them: a stale or missing line in a chain of two
/// or more, and any position line, in either wording, on a part that stands alone. Adoption counts
/// them as an explanation need exactly as the explain step does.
pub(crate) fn stale_positions(build: &Value, own: &[String], body: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut chained: Vec<String> = Vec::new();
    for c in proof_chains(build) {
        let parts: Vec<String> = pipe(&c["parts"]).into_iter().map(s).filter(|a| ps::is_in(a, own)).collect();
        let tos: Vec<String> = parts.iter().map(|a| text::result_of(&body(a))).collect();
        for (index, a) in parts.iter().enumerate() {
            let expected = text::chain_line(index + 1, parts.len(), &tos);
            let found = text::position_of(&body(a));
            let stale = if expected.is_empty() { text::is_position_line(&found) } else { found != expected };
            if stale && !ps::is_in(a, &out) {
                out.push(a.clone());
            }
            chained.push(a.clone());
        }
    }
    for a in own.iter().filter(|a| !ps::is_in(a, &chained)) {
        if text::is_position_line(&text::position_of(&body(a))) && !ps::is_in(a, &out) {
            out.push(a.clone());
        }
    }
    out
}

/// The no-main-line fault of `test_plan`: the model's own parts have no main line, yet the plan
/// adds a new main-line part. Only filed parts count; a part filed under another model and joined
/// by a Link belongs to its home model, so a model whose only members are linked parts has none.
fn lacks_main_line(structure: &Value, current_main: &[String], main: &[&Value]) -> bool {
    let has_filed = pipe(&structure["parts"]).into_iter().any(|p| !ps::is_false(&p["filed"]));
    current_main.is_empty() && has_filed && main.iter().any(|p| !truthy(&p["existing"]))
}

/// #204 (B6): the faults of the plan's `divisions` (the model's parts, 分部): each needs a name and
/// a `start` that is the id of a main-line part of the plan.
fn division_faults(plan: &Value) -> Vec<String> {
    let mut faults = Vec::new();
    let parts = list(&plan["parts"]);
    for (i, d) in list(&plan["divisions"]).iter().enumerate() {
        let start = s(&d["start"]);
        if s(&d["name"]).trim().is_empty() {
            faults.push(format!("division {} has no name", i + 1));
            continue;
        }
        match parts.iter().find(|p| ps::eq(&s(&p["id"]), &start)) {
            None => faults.push(format!("division {}: start {start} is no part of the plan", i + 1)),
            Some(p) if !ps::eq(&text::line_of(p), "main") => {
                faults.push(format!("division {}: start {start} is not on the main line; a division starts at a main-line part", i + 1))
            }
            Some(_) => {}
        }
    }
    faults
}

/// #204 (B6): the Model Card's 分部 section from the plan's `divisions`, or `None` without any.
fn divisions_section(plan: &Value, resolve: impl Fn(&str) -> Result<String>) -> Result<Option<String>> {
    let divisions = list(&plan["divisions"]);
    if divisions.is_empty() {
        return Ok(None);
    }
    let mut lines = Vec::new();
    for d in divisions {
        lines.push(format!("- {}：[[{}]] 起", s(&d["name"]).trim(), resolve(&s(&d["start"]))?));
    }
    Ok(Some(format!("**分部**\n\n{}", lines.join("\n"))))
}

/// furceri2026divide (2026-11-14): models 7|a, 8|a and 9|a had every part and no 待写, but their build in an
/// earlier batch had `failed`; a new batch's brief skipped them as built and the finish refused them again. The
/// newest other batch state (`models\*\state.json` beside this batch) that names the model decides: a status
/// other than a completed build (`built`, `derived`, `reviewed`) keeps the model unbuilt.
fn failed_build_elsewhere(work: &str, model: &str) -> bool {
    let own = std::path::Path::new(work);
    let Some(root) = own.parent() else { return false };
    let Ok(entries) = std::fs::read_dir(root) else { return false };
    let mut latest: Option<(std::time::SystemTime, String)> = None;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() || dir.file_name() == own.file_name() {
            continue;
        }
        let file = dir.join("state.json");
        let Ok(meta) = std::fs::metadata(&file) else { continue };
        let Ok(time) = meta.modified() else { continue };
        let Ok(state) = util::read_json(&file) else { continue };
        let Some(models) = state["models"].as_object() else { continue };
        let Some(entry) = models.iter().find(|(k, _)| ps::eq(k, model)).map(|(_, v)| v) else { continue };
        if latest.as_ref().is_none_or(|(t, _)| time > *t) {
            latest = Some((time, s(&entry["status"])));
        }
    }
    latest.is_some_and(|(_, status)| !ps::is_in(&status, &["built", "derived", "reviewed"]))
}

/// Whether the brief may skip a model as already built: parts of its own, self-sufficient, nothing beyond its
/// level, nothing unwritten. deming2015growing/13|a (2026-11-21): the Model Card had no part of its own, but its
/// head linked the main-text chapter `2|b|a|2`; `get_model` listed that chapter among `parts` (a false share), the
/// brief skipped the model as built and the finish refused it with "no accepted plan". Only the parts filed under
/// the Model Card count, as in the model listing (`list::own_parts`).
fn built_as_is(model: &str, st: &Value, todo: bool) -> bool {
    let b = &st["build"];
    let no_formal_faults = b["formal_structured"] != json!(false)
        && [
            "import_target",
            "import_cycle",
            "formal_shape",
            "setting_dependency",
            "criterion_unbound",
            "result_unbound",
            "proof_unbound",
            "experiment_unbound",
            "symbol_uncovered",
        ]
        .iter()
        .all(|k| list(&b[*k]).is_empty());
    super::list::own_parts(model, &pipe(&st["parts"])) > 0
        && truthy(&b["self_sufficient"])
        && list(&b["beyond_level"]).is_empty()
        && no_formal_faults
        && !todo
}

#[cfg(test)]
mod built_tests {
    use super::built_as_is;
    use serde_json::json;

    #[test]
    fn a_model_whose_only_part_is_another_models_chapter_is_not_built() {
        let st = |parts: serde_json::Value| json!({"parts": parts, "build": {"self_sufficient": true, "beyond_level": []}});
        let shared = st(json!([{"address": "K/2|b|a|2"}]));
        assert!(!built_as_is("K/13|a", &shared, false), "a false share is not a part of the model");
        let own = st(json!([{"address": "K/13|a|a"}, {"address": "K/2|b|a|2"}]));
        assert!(built_as_is("K/13|a", &own, false));
        assert!(!built_as_is("K/13|a", &own, true), "an unwritten part keeps the model unbuilt");
    }
}

#[cfg(test)]
mod failed_build_tests {
    use super::failed_build_elsewhere;

    #[test]
    fn a_model_whose_latest_other_batch_build_failed_is_not_built() {
        let root = tempfile::tempdir().unwrap();
        let write = |dir: &str, body: &str, age: u64| {
            let d = root.path().join(dir);
            std::fs::create_dir_all(&d).unwrap();
            let f = d.join("state.json");
            std::fs::write(&f, body).unwrap();
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            std::fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
        };
        write("m-old", r#"{"models":{"K/7|a":{"status":"failed"},"K/8|a":{"status":"failed"}}}"#, 7200);
        write("m-new", r#"{"models":{"K/8|a":{"status":"reviewed"}}}"#, 3600);
        let own = root.path().join("m-this");
        std::fs::create_dir_all(&own).unwrap();
        let work = own.to_string_lossy().to_string();
        assert!(failed_build_elsewhere(&work, "K/7|a"), "the only build failed");
        assert!(failed_build_elsewhere(&work, "k/7|A"), "addresses compare without case");
        assert!(!failed_build_elsewhere(&work, "K/8|a"), "a newer reviewed build wins over an older failed one");
        assert!(!failed_build_elsewhere(&work, "K/9|a"), "a model no batch names keeps the listing's verdict");
        // The batch's own state is this run's, never the earlier verdict.
        write("m-this", r#"{"models":{"K/9|a":{"status":"failed"}}}"#, 0);
        assert!(!failed_build_elsewhere(&work, "K/9|a"));
    }
}

/// Whether a Card still holds a placeholder: the compiler's own `待写` lines (with the setting intuition
/// lines) or the run report's skeleton sections and titles, so skip, resume and finish agree.
fn unwritten(card: &Value) -> bool {
    TODO_LINE.is_match(&s(&card["body"])) || crate::report::is_placeholder(&s(&card["title"]), &s(&card["body"]))
}

/// A skeleton title without its placeholder (`4.1 幂法则：待写` → `4.1 幂法则`), or `None` when the title
/// is written already or nothing would remain.
pub(crate) fn cleared_title(title: &str) -> Option<String> {
    let t = title.trim();
    let rest = t
        .strip_suffix("（待写）")
        .or_else(|| t.strip_suffix("待写").and_then(|r| r.trim_end().strip_suffix(['：', ':'])))?;
    let rest = rest.trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn book_table_index_keeps_chapters_scoped_and_empty_sections_authoritative() {
        let work = tempfile::tempdir().unwrap();
        let root = work.path();
        std::fs::create_dir(root.join("sections")).unwrap();
        let source = |value: &str, note: &str| {
            format!("# Chapter\n\n表 1\n\n| Variable | A |\n| --- | --- |\n| X | {value} |\n\n注：{note}。")
        };
        let first = "sections/s01.md";
        let second = "sections/s02.md";
        let empty = "sections/s03.md";
        std::fs::write(root.join(first), source("0.42 (0.11)", "括号内为标准误")).unwrap();
        let other = source("0.84 (3.2)", "括号内为 t 值");
        std::fs::write(root.join(second), format!("{other}\n\n{}", other.replace("表 1", "表 III"))).unwrap();
        std::fs::write(root.join(empty), "# Empty\n").unwrap();
        let back = source("1.34", "");
        std::fs::write(root.join(crate::prepare::BACK_MATTER),
            format!("{back}\n\n{}\n\n{}", back.replace("表 1", "表 2"), back.replace("表 1", "Table iii"))).unwrap();

        let index = super::book_table_index(root).unwrap();
        let file = root.join("models/tables-index.json");
        assert_eq!(super::book_table_index(root).unwrap(), index);
        let mut stale = index.clone();
        stale.as_object_mut().unwrap().remove("parser_version");
        stale["sections"][first] = json!([]);
        std::fs::write(&file, stale.to_string()).unwrap();
        assert_eq!(super::book_table_index(root).unwrap(), index);
        let saved = std::fs::read(&file).unwrap();
        let regenerated = crate::util::read_json(&file).unwrap();
        assert_eq!(regenerated, index);
        assert_eq!(index["sections"][empty], serde_json::json!([]));
        let model_view = |names: &[&str]| super::model_table_view(&index, "test", names);
        let first_view = model_view(&["s01.md"]);
        assert_eq!(first_view["parser_version"], super::super::tables::PARSER_VERSION);
        let resolve = super::super::tables::resolve_cell;
        let a = resolve(&first_view, "表 1", "X", "A").unwrap();
        let b = resolve(&model_view(&["s02.md"]), "Table 1", "X", "A").unwrap();
        assert_eq!((a["value"].as_str(), a["uncertainty_kind"].as_str()), (Some("0.42"), Some("se")));
        assert_eq!((b["value"].as_str(), b["uncertainty_kind"].as_str()), (Some("0.84"), Some("t")));
        assert_eq!(a["source"]["file"], first);
        assert_eq!(b["source"]["file"], second);
        assert_eq!(resolve(&first_view, "sections/s02.md:5#表 1", "X", "A").unwrap(), b);
        assert_eq!(index["sections"][crate::prepare::BACK_MATTER].as_array().unwrap().len(), 3);
        assert!(resolve(&first_view, "back-matter.zh.md#表 1", "X", "A").is_err());
        assert!(resolve(&first_view, "back-matter.zh.md#Table III", "X", "A").is_err());
        assert_eq!(resolve(&first_view, "III", "X", "A").unwrap()["file"], second);
        assert_eq!(resolve(&first_view, "2", "X", "A").unwrap()["file"], crate::prepare::BACK_MATTER);
        assert!(resolve(&model_view(&["s03.md"]), "1", "X", "A").unwrap_err().contains("ambiguous"));
        let same_priority = model_view(&["s01.md", "s02.md"]);
        assert!(resolve(&same_priority, "1", "X", "A").unwrap_err().contains("ambiguous"));
        assert_eq!(resolve(&same_priority, "sections/s01.md:5#表 1", "X", "A").unwrap(), a);
        assert_eq!(resolve(&same_priority, "sections/s02.md:5#表 1", "X", "A").unwrap(), b);
        assert!(resolve(&first_view, "1", "X extra", "A").is_err());

        std::fs::write(root.join(empty), source("0.99", "")).unwrap();
        let locator = super::empirical_section_locator(root.to_str().unwrap(), Some(&first_view));
        assert!(!locator.lines().find(|line| line.contains(empty)).unwrap().contains("表 1"));
        assert!(super::book_table_index(root).unwrap_err().to_string().contains("fingerprint"));
        assert_eq!(std::fs::read(file).unwrap(), saved);
    }
    #[test]
    fn split_recovery_edits_only_the_initial_body() {
        let address = "k/1|a";
        let initial = "Starting point\nPlaceholder";
        let skeleton = "Starting point\nDepends on the previous Card";
        let check = |body| super::check_split_skeleton_body(address, body, initial, skeleton);

        assert!(check("  Starting point\r\nPlaceholder\r\n").unwrap());
        assert!(!check("\r\nStarting point\r\nDepends on the previous Card  ").unwrap());
        assert_eq!(
            check("Edited by another writer").unwrap_err().to_string(),
            "split Card k/1|a was modified outside split recovery; refusing to overwrite"
        );
        let purpose = "目的：待写。\n\n";
        let initial_with_purpose = format!("{purpose}{initial}");
        let start_with_purpose = format!("{purpose}{skeleton}");
        let recover = |body| super::check_split_skeleton_body(address, body, &initial_with_purpose, &start_with_purpose);
        assert!(recover(initial).unwrap());
        assert!(recover(skeleton).unwrap());
        assert!(recover(&initial_with_purpose).unwrap());
        assert!(!recover(&start_with_purpose).unwrap());
        assert!(recover("目的：解释机制。\n\nStarting point\nPlaceholder").is_err());
    }

    #[test]
    fn staged_model_preflight_requires_a_valid_manifest_citation_key() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().to_str().unwrap();
        let path = dir.path().join("manifest.json");
        assert!(super::staging_citation_key(staging).is_err());
        for manifest in [
            json!({}), json!({"citation_key":1}), json!({"citation_key":" "}),
            json!({"citation_key":"K/1"}), json!({"citation_key":"Lpt1"}),
        ] {
            std::fs::write(&path, manifest.to_string()).unwrap();
            assert!(super::staging_citation_key(staging).unwrap_err().to_string().contains("citation_key"));
        }
        std::fs::write(&path, r#"{"citation_key":"K_1"}"#).unwrap();
        assert_eq!(super::staging_citation_key(staging).unwrap(), "K_1");
    }

    #[test]
    fn a_unit_skeleton_head_is_unwritten_for_skip_and_resume() {
        // Astra round 6: the body-only test took `**陈述**：待写。` as written, so a partly built unit was skipped.
        assert!(super::unwritten(&json!({"title":"4.1 幂法则：待写","body":"**陈述**：待写。"})));
        assert!(super::unwritten(&json!({"title":"幂法则","body":"**陈述**：待写。"})));
        assert!(super::unwritten(&json!({"title":"假设","body":"- 是什么：待写
- 为什么需要：x"})));
        assert!(!super::unwritten(&json!({"title":"幂法则","body":"**陈述**：若 $y=x^n$……"})));
    }

    #[test]
    fn a_skeleton_title_loses_its_placeholder_when_the_plan_names_none() {
        assert_eq!(super::cleared_title("4.1 幂法则：待写").as_deref(), Some("4.1 幂法则"));
        assert_eq!(super::cleared_title("理论：第 4 章（待写）").as_deref(), Some("理论：第 4 章"));
        assert_eq!(super::cleared_title("幂法则：若 y=xⁿ 则 dy/dx=nxⁿ⁻¹"), None, "a written title stays");
        assert_eq!(super::cleared_title("：待写"), None, "nothing left is no title");
    }

    use super::{close_entries, division_faults, divisions_section, import_section, imports_rebuilt, intuition_entries, lacks_main_line, marker_entries, supplied_entries, track_renames, current_address, unwritten_entries, TODO_LINE};
    use std::collections::BTreeMap;
    use serde_json::json;

    // 0.52.0: every setting, assumption and definition part this build writes carries a written **直觉**;
    // close sends one 修正 note per part that lacks it, and an unwritten 直觉 line keeps the part unwritten.
    #[test]
    fn a_setting_part_without_a_written_intuition_goes_back_to_its_writer() {
        let parts = vec![
            json!({"id": "S", "facet": "设定", "line": "main"}),
            json!({"id": "A1", "facet": "假设 1", "line": "side"}),
            json!({"id": "D", "facet": "定义", "line": "side"}),
            json!({"id": "R", "facet": "结果：命题 1", "line": "side"}),
            json!({"id": "T", "facet": "设定", "take": true}),
            json!({"id": "E", "facet": "设定", "existing": true}),
        ];
        // `S~2` is a piece `split` cut from S: it continues S, whose first piece holds the one 直觉.
        let ids = json!({"S": "K/1|a|a", "S~2": "K/1|a|a|e", "A1": "K/1|a|a|a", "D": "K/1|a|a|b", "R": "K/1|a|a|c", "T": "C/2|a|a", "E": "K/1|a|a|d"});
        let written = "**直觉**\n- 是什么：员工分配努力。\n- 为什么需要：没有它就没有权衡。\n- 怎样进入模型：第 2 章用它。";
        let st = json!({"parts": [
            {"address": "K/1|a|a", "body": format!("设定内容。\n\n{written}")},
            {"address": "K/1|a|a|a", "body": "假设内容。\n\n**直觉**\n- 是什么：待写\n- 为什么需要：待写\n- 怎样进入模型：待写"},
            {"address": "K/1|a|a|b", "body": "定义内容，没有直觉。"},
            {"address": "K/1|a|a|c", "body": "结果。"},
            {"address": "C/2|a|a", "body": "他人的设定。"},
            {"address": "K/1|a|a|d", "body": "保留的旧设定。"},
            {"address": "K/1|a|a|e", "body": "依赖上一步 [[K/1|a|a]]：本卡接着上一张卡写。设定的后半。"},
        ]});
        let notes = intuition_entries(&parts, &ids, &st, false);
        let at: Vec<&str> = notes.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(at, ["K/1|a|a|a", "K/1|a|a|b"], "{notes:?}");
        assert!(notes[0].1.contains("缺少写好的「是什么」「为什么需要」「怎样进入模型」行") && notes[0].1.contains("**直觉**"), "{}", notes[0].1);
        assert!(notes[1].1.contains("没有 **直觉** 一节"), "{}", notes[1].1);
        assert!(intuition_entries(&parts, &ids, &st, true).is_empty(), "an empirical model's parts follow their roles");
        // An unwritten 直觉 line keeps the part unwritten; the empirical skeleton's labelled 待写 lines do not match.
        assert!(TODO_LINE.is_match("内容。\n\n**直觉**\n- 是什么：待写\n- 为什么需要：好。"));
        assert!(!TODO_LINE.is_match(&format!("内容。\n\n{written}")));
        assert!(!TODO_LINE.is_match("- 值：待写（从原文抄录）"));
    }

    // rotunno2026industrial/4|a (2026-11-13): part O (line `off`, 校准与求解) was in the fill job, the writer
    // left it 待写, the close round sent no note for it, and the model reached `reviewed` with `todo: 1`, which
    // model-finish refuses. Close sends every part this build owns that is still unwritten back to its writer,
    // with the plan's title, content and source; a part whose only 待写 lines are its 直觉 goes back through
    // `intuition_entries`, and a taken or kept part is not this build's.
    #[test]
    fn an_unwritten_part_goes_back_to_its_writer_at_close() {
        let parts = vec![
            json!({"id": "S", "facet": "设定", "line": "main", "title": "设定"}),
            json!({"id": "O", "facet": "校准与求解", "line": "off", "emphasis": "aside", "title": "校准与求解：十国加 ROW、20 个部门、迭代算法", "spec": "十国加 ROW、20 部门、2015 年基年", "src": ["sections/s04.md:75-98"]}),
            json!({"id": "D1", "facet": "推导", "line": "side", "derive": true, "title": "第一步", "spec": "从需求推出份额", "src": ["sections/s03.md:10-20"]}),
            json!({"id": "A1", "facet": "假设 1", "line": "side", "title": "假设"}),
            json!({"id": "T", "facet": "设定", "take": true}),
            json!({"id": "E", "facet": "设定", "existing": true}),
        ];
        let ids = json!({"S": "K/4|a|a", "O": "K/4|a|b", "D1": "K/4|a|a|1", "A1": "K/4|a|a|a", "T": "C/2|a|a", "E": "K/4|a|a|b"});
        let st = json!({"parts": [
            {"address": "K/4|a|a", "body": "设定内容。\n\n**直觉**\n- 是什么：甲。\n- 为什么需要：乙。\n- 怎样进入模型：丙。"},
            {"address": "K/4|a|b", "body": "待写"},
            {"address": "K/4|a|a|1", "body": "**思路**\n待写\n\n**起点**\n- 依赖上一步 [[K/4|a|a]] 的结果：份额。\n\n**步骤**\n待写\n\n**结果**\n份额\n\n**解读**\n待写"},
            {"address": "K/4|a|a|a", "body": "假设内容。\n\n**直觉**\n- 是什么：待写\n- 为什么需要：待写\n- 怎样进入模型：待写"},
            {"address": "C/2|a|a", "body": "待写"},
            {"address": "K/4|a|a|b", "body": "待写"},
        ]});
        let notes = unwritten_entries(&parts, &ids, &st);
        let at: Vec<&str> = notes.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(at, ["K/4|a|b", "K/4|a|a|1"], "{notes:?}");
        let o = &notes[0].1;
        assert!(o.starts_with("## 修正：[[K/4|a|b]]"), "{o}");
        assert!(o.contains("待写") && o.contains("校准与求解：十国加 ROW、20 个部门、迭代算法") && o.contains("十国加 ROW、20 部门、2015 年基年") && o.contains("sections/s04.md:75-98"), "{o}");
        assert!(notes[1].1.contains("从需求推出份额") && notes[1].1.contains("推导"), "{}", notes[1].1);
        // A Model Card's own parts written in full send nothing.
        let done = json!({"parts": [{"address": "K/4|a|b", "body": "十国加 ROW，20 个部门。"}]});
        assert!(unwritten_entries(&parts[1..2], &ids, &done).is_empty());
    }

    // #204 (B6): the architect's divisions (the model's parts, 分部) start at main-line parts; the
    // compiler writes them as the Model Card's 分部 section, which the GUI reads as range blocks.
    #[test]
    fn divisions_start_at_main_line_parts_and_become_the_parts_section() {
        let plan = json!({
            "parts": [
                {"id": "S", "facet": "设定", "line": "main"},
                {"id": "C1", "facet": "第 1 章：生产", "line": "main"},
                {"id": "R1", "facet": "结果：效率", "line": "side", "under": "C1"},
                {"id": "C2", "facet": "第 2 章：均衡", "line": "main"}
            ],
            "divisions": [
                {"name": "第一部分 构件", "start": "S"},
                {"name": "第二部分 均衡", "start": "C2"}
            ]
        });
        assert!(division_faults(&plan).is_empty(), "{:?}", division_faults(&plan));
        let section = divisions_section(&plan, |id| Ok(format!("K/4|a|{id}"))).unwrap().unwrap();
        assert_eq!(section, "**分部**\n\n- 第一部分 构件：[[K/4|a|S]] 起\n- 第二部分 均衡：[[K/4|a|C2]] 起");
        let bad = json!({
            "parts": plan["parts"],
            "divisions": [{"name": "第一部分", "start": "R1"}, {"name": "", "start": "C2"}, {"name": "第三部分", "start": "X"}]
        });
        let faults = division_faults(&bad);
        assert_eq!(faults.len(), 3, "{faults:?}");
        assert!(faults[0].contains("R1") && faults[0].contains("main line"));
        assert!(divisions_section(&json!({"parts": []}), |id| Ok(id.to_string())).unwrap().is_none(), "no divisions, no section");
    }

    // `close`: each build fault becomes one 修正 note for the Card it sits in.
    #[test]
    fn each_build_fault_becomes_a_note_for_its_own_card() {
        let build = json!({
            "setting": "B/1|a|a",
            "closure": [{ "from": "B/1|a", "to": "B/1|e", "note": "依赖 「B/1|e」：部门多。", "fix": "move it in" }],
            "forward": [{ "from": "B/1|a|a|6", "to": "B/1|a|a|13", "note": "依赖这两个方向的 「x」 比较利润。", "fix": "reorder" }],
            "unanchored": [{ "address": "B/1|a|a|3", "title": "t", "fix": "rest on an earlier part" }],
            "reach_in": [], "beyond_level": [{ "address": "B/1|a|a|9", "fix": "not a build fault close repairs" }],
        });
        let notes = close_entries("B/1|a", &build);
        let cards: Vec<&str> = notes.iter().map(|(at, _)| at.as_str()).collect();
        assert_eq!(cards, vec!["B/1|a", "B/1|a|a|6", "B/1|a|a|3"]);
        assert!(notes[0].1.starts_with("## 修正：[[B/1|a]]") && notes[0].1.contains("[[B/1|e]]") && notes[0].1.contains("参照"));
        // grossman2002integration trial 17: a writer turned 「时序沿用 [[2|a]]」 into 「信息沿用 [[2|a]]」, still a
        // rests-on sentence; the note names the words that read as rests-on, so the writer drops them.
        assert!(notes[0].1.contains("沿用") && notes[0].1.contains("用到") && notes[0].1.contains("基于"), "{}", notes[0].1);
        assert!(notes[1].1.contains("[[B/1|a|a|13]] 用到本卡") && notes[1].1.contains("依赖这两个方向"));
        assert!(notes[2].1.contains("依赖 [[B/1|a|a]]"));
        assert!(close_entries("B/1|a", &json!({})).is_empty(), "a model with no build faults gets no note");
    }

    // `close`: a supplied-step marker with a note inside it goes back to its Card; a clean one does not.
    #[test]
    fn a_malformed_marker_becomes_a_note_for_its_card() {
        let st = json!({
            "head": { "address": "B/1|a", "body": "问题。（补：书中未写）" },
            "parts": [
                { "address": "B/1|a|a", "body": "步骤。（补：书中略去：两式相除）" },
                { "address": "B/1|a|a|1", "body": "步骤。（补：书中略去）" }
            ]
        });
        let notes = marker_entries(&st);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].0, "B/1|a|a");
        assert!(notes[0].1.contains("（补：书中未写）") && notes[0].1.contains("（补：书中略去）"));
    }

    // `close`: a part the source review records as supplied needs a marker; one that has it, or a part
    // reviewed as supported, gets no note.
    #[test]
    fn a_supplied_part_without_a_marker_becomes_a_note() {
        let review = json!({ "parts": [
            { "part": "D1", "outcome": "supplied" },
            { "part": "D2", "outcome": "supplied" },
            { "part": "S", "outcome": "supported" }
        ] });
        let ids = json!({ "D1": "B/8|a|a|1", "D2": "B/8|a|a|2", "S": "B/8|a|a" });
        let st = json!({ "parts": [
            { "address": "B/8|a|a|1", "body": "补出的一步。" },
            { "address": "B/8|a|a|2", "body": "补出的一步（补：书中略去）。" },
            { "address": "B/8|a|a", "body": "设定。" }
        ] });
        let notes = supplied_entries(&review, &ids, &st);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].0, "B/8|a|a|1");
        assert!(notes[0].1.contains("补出标记"));
    }

    // #212 (I7 of #205): a taken part is an **引入** line, not a （共用） line of the 结构 list: 单卡 for one
    // Card, 整块 when the plan takes the Card with its block; a model that takes nothing has no section.
    #[test]
    fn a_taken_part_is_an_import_line() {
        let section = import_section(&[
            (false, "B/2|a|a|12".to_string(), "π_m (6)；用于定价".to_string()),
            (true, "C/4|a|a".to_string(), "他书的设定".to_string()),
        ])
        .unwrap();
        assert_eq!(section, "**引入**

- 单卡 [[B/2|a|a|12]]：π_m (6)，用于定价
- 整块 [[C/4|a|a]]：他书的设定");
        assert!(import_section(&[]).is_none());
    }

    // #212: after a split renumbers a taken part, the 引入 lines follow the plan's current addresses; a
    // section that already reads so is left alone.
    #[test]
    fn import_lines_follow_the_taken_parts() {
        let body = "问题：x

**引入**

- 单卡 [[B/2|a|a|12]]：π_m (6)

**结构**

- 设定 [[B/3|a|a]]：设定";
        let wanted = import_section(&[(false, "B/2|a|a|13".to_string(), "π_m (6)".to_string())]).unwrap();
        let rebuilt = imports_rebuilt(body, &wanted).unwrap();
        assert_eq!(rebuilt, "问题：x

**引入**

- 单卡 [[B/2|a|a|13]]：π_m (6)

**结构**

- 设定 [[B/3|a|a]]：设定");
        assert!(imports_rebuilt(&rebuilt, &wanted).is_none(), "nothing to do");
        // atkinson2015lectures: a take that resolved to its bare plan id is no import line.
        assert_eq!(
            import_section(&[(false, "TN".to_string(), "记号".to_string()), (false, "B/2|a|a|13".to_string(), "π_m (6)".to_string())]).unwrap(),
            "**引入**\n\n- 单卡 [[B/2|a|a|13]]：π_m (6)"
        );
        assert!(import_section(&[(false, "TN".to_string(), "记号".to_string())]).is_none());
        // A Model Card without the section (an older build) gets it before 结构.
        let old = "问题：x

**结构**

- 设定 [[B/3|a|a]]：设定";
        assert!(imports_rebuilt(old, &wanted).unwrap().contains("**引入**

- 单卡 [[B/2|a|a|13]]"));
    }

    // -Step defer: the released models leave the order (every later step iterates it) and read deferred;
    // a model the batch does not hold is ignored.
    /// ebrill2001modern pilot (2026-11-09): an insert renumbers later Cards twice in one apply; a merge
    /// still finds the Card the plan named.
    #[test]
    fn a_merged_card_is_found_after_the_inserts_renumbered_it() {
        let mut renamed = BTreeMap::new();
        let first = json!({"K/5|a|a|1": "K/5|a|a|2", "K/5|a|a|2": "K/5|a|a|3", "K/5|a|a|2|b|a|a": "K/5|a|a|3|b|a|a"});
        track_renames(&mut renamed, first.as_object().unwrap());
        let second = json!({"K/5|a|a|3": "K/5|a|a|4", "K/5|a|a|3|b|a|a": "K/5|a|a|4|b|a|a"});
        track_renames(&mut renamed, second.as_object().unwrap());
        assert_eq!(current_address(&renamed, "K/5|a|a|2|b|a|a"), "K/5|a|a|4|b|a|a");
        assert_eq!(current_address(&renamed, "K/5|a|a|2"), "K/5|a|a|4");
        assert_eq!(current_address(&renamed, "K/5|a|a|1"), "K/5|a|a|2");
        assert_eq!(current_address(&renamed, "K/9"), "K/9");
    }

    #[test]
    fn deferred_models_leave_the_batch_order() {
        let mut state = json!({"order": ["K/2|a", "K/3|a", "K/4|a"], "models": {"K/2|a": {"status": "planned"}, "K/3|a": {"status": "planned"}, "K/4|a": {"status": "planned"}}});
        let deferred = super::defer_models(&mut state, &["k/3|A".to_string(), "K/4|a".to_string(), "K/9|a".to_string()]);
        assert_eq!(deferred, vec!["K/3|a".to_string(), "K/4|a".to_string()]);
        assert_eq!(state["order"], json!(["K/2|a"]));
        // atkinson2015lectures: a rebuild that reuses a finished batch's folder begins its own order; the finished
        // model keeps its state entry.
        let mut reused = json!({"order":["K/51|a","K/52|a","K/53|a"],"models":{"K/52|a":{"status":"reviewed","steps":{"report":{}}}}});
        super::begin_batch_order(&mut reused, &["K/51|a".to_string(), "K/60|a".to_string()]);
        assert_eq!(reused["order"], json!(["K/51|a"]));
        assert_eq!(reused["models"]["K/52|a"]["status"], json!("reviewed"));
        assert_eq!(state["models"]["K/3|a"]["status"], json!("deferred"));
        assert_eq!(state["models"]["K/2|a"]["status"], json!("planned"));
    }

    // close: a planned rests-on Link a written part does not author goes back to its writer; one the part
    // authors, one to a target outside the model, and a taken part ask for nothing.
    #[test]
    fn a_missing_planned_link_is_a_close_entry() {
        use std::collections::BTreeSet;

        let plan_parts = vec![
            json!({"id":"E","rests":[["F","用到均衡条件"],["G","用到定义"]]}),
            json!({"id":"H","take":"K/3|a#X"}),
            json!({"id":"F"}),
        ];
        let ids = json!({"E":"K/7|a|a|5","F":"K/3|a|a|2","G":"K/7|a|a|1","H":"K/3|a#X"});
        let resolve = |r: &str| -> Option<String> { let v = ids[r].as_str().unwrap_or_default().to_string(); if v.is_empty() || v.contains('#') { None } else { Some(v) } };
        let parts: BTreeSet<String> = ["K/7|a|a|5", "K/7|a|a|1", "K/3|a|a|2"].into_iter().map(String::from).collect();
        let pairs: BTreeSet<(String, String)> = [("K/7|a|a|5".to_string(), "K/7|a|a|1".to_string())].into_iter().collect();
        let entries = super::planned_link_entries("K/7|a", &plan_parts, &ids, &json!({}), &resolve, &parts, &pairs, &pairs, true);
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0].0, "K/7|a|a|5");
        assert!(entries[0].1.contains("[[K/3|a|a|2]]") && entries[0].1.contains("用到均衡条件"));
    }

    // atkinson2015lectures: the architect took `K/48|a` (another model's Model Card) as a shared part; the take
    // mapped to no part and model-finish refused the model after the whole build. A model head is a Model Card
    // without a facet; its parts carry one.
    #[test]
    fn a_take_of_a_whole_model_is_told_apart_from_a_take_of_a_part() {
        assert!(super::whole_model_take(&json!({"type":"model","facet":null,"title":"资产组合弹性模型"})));
        assert!(!super::whole_model_take(&json!({"type":"model","facet":"命题"})));
        assert!(!super::whole_model_take(&json!({"type":"idea"})));
        assert!(!super::whole_model_take(&serde_json::Value::Null));
    }

    // #197 pilot: a refilled part kept its old `参照 [[K/5|a|a|4]]` where the plan says it rests on the taken
    // definition (G3 = K/5|a#DEF). Only a rests-on Link takes a shared part in, so the take was outside the
    // build order and model-finish refused the model ("mapped but belongs to no model"). Close sends it back.
    #[test]
    fn a_refilled_part_that_only_refers_to_its_take_is_a_close_entry() {
        use std::collections::BTreeSet;

        let plan_parts = vec![
            json!({"id":"G3","take":"K/5|a#DEF"}),
            json!({"id":"COR","existing":"K/7|a|a|3","refill":true,"rests":[["G3","用到两类技术的定义"]]}),
            json!({"id":"KEEP","existing":"K/7|a|a|4","rests":[["G3","用到定义"]]}),
        ];
        let ids = json!({"G3":"K/5|a|a|4","COR":"K/7|a|a|3","KEEP":"K/7|a|a|4"});
        let resolve = |r: &str| -> Option<String> { ids[r].as_str().map(str::to_string) };
        let parts: BTreeSet<String> = ["K/7|a|a|3", "K/7|a|a|4"].into_iter().map(String::from).collect();
        let refers: BTreeSet<(String, String)> = [("K/7|a|a|3".to_string(), "K/5|a|a|4".to_string())].into_iter().collect();
        let entries = super::planned_link_entries("K/7|a", &plan_parts, &ids, &json!({}), &resolve, &parts, &refers, &BTreeSet::new(), true);
        assert_eq!(entries.len(), 1, "the refilled part goes back, the kept part does not: {entries:?}");
        assert_eq!(entries[0].0, "K/7|a|a|3");
        assert!(entries[0].1.contains("依赖 [[K/5|a|a|4]]") && entries[0].1.contains("参照"), "{}", entries[0].1);
        assert!(super::planned_link_entries("K/7|a", &plan_parts, &ids, &json!({}), &resolve, &parts, &refers, &refers, true).is_empty(), "a rests-on Link to the take authors it");
    }

    // #197 pilot: the architect merged `7|b|a|6` into a take; the apply step skipped the merge because the
    // part has a successor, the part stayed unmapped, and model-finish refused `7|b` and `8|a`. plan-status
    // refuses a merge that the build cannot carry out, so the architect revises the plan first.
    #[test]
    fn a_merge_of_a_part_with_successors_is_a_plan_fault() {
        use std::collections::HashSet;

        let plan = json!({"merge":[{"from":"K/7|b|a|6","into":"G5"},{"from":"K/7|b|a|9","into":"E2"}]});
        let tree: HashSet<String> = ["K/7|b", "K/7|b|a", "K/7|b|a|6", "K/7|b|a|7", "K/7|b|a|9"].into_iter().map(String::from).collect();
        let faults = super::Compiler::merge_faults(&plan, &tree).unwrap();
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("K/7|b|a|6") && faults[0].contains("existing"), "{}", faults[0]);
    }

    // #197 pilot run 5: `3|a` took `2|a#D5` "for comparison" and no part rested on it, so the take stayed
    // outside the build order and model-finish refused the model. A take joins a model only through a
    // rests-on Link, so a take that no part names in `rests` or `of` is a plan fault.
    #[test]
    fn a_take_no_part_rests_on_is_a_plan_fault() {
        let plan = json!({"parts":[
            {"id":"S","line":"main"},
            {"id":"TS","take":"K/2|a#S"},
            {"id":"TD","take":"K/2|a#D5"},
            {"id":"TX","take":"K/2|a#X"},
            {"id":"D1","line":"main","rests":[["TS","用到设定"]]},
            {"id":"N","line":"side","of":"TX"}
        ]});
        let faults = super::Compiler::take_faults(&plan);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("TD") && faults[0].contains("rests"), "{}", faults[0]);
    }

    // autor2004will (2026-11-09): `9|a` took `5#S` and `5#R`, a batch number for the model, the plan validated,
    // and the build failed ("model 5 has no part S yet"). The model before `#` is its Model Card's address.
    #[test]
    fn a_take_that_names_no_model_address_is_a_plan_fault() {
        let plan = json!({"parts":[
            {"id":"TS","take":"5#S"},
            {"id":"TR","take":"K/2|a#R"},
            {"id":"D1","line":"main","rests":[["TS","用到设定"],["TR","用到结果"]]}
        ]});
        let faults = super::Compiler::take_faults(&plan);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("TS") && faults[0].contains("5#S") && faults[0].contains("address"), "{}", faults[0]);
    }

    // A split Derivation part is one planned target in several pieces (`D11`, `D11~2`, `D11~3`): a Link to
    // any piece authors the planned relation. grossman2002integration trial 16: `7|a|a|19` rested on the
    // chain's last piece `7|a|a|18` (it holds the result it uses), close sent it back for `7|a|a|16`, and
    // model-finish refused `7|a`; `8|a` the same way. A prefix of another id (`D1` for `D11`) is no piece.
    #[test]
    fn a_link_to_any_piece_of_a_split_part_authors_its_planned_link() {
        use std::collections::BTreeSet;

        let ids = json!({"D1":"K/7|a|a|1","D11":"K/7|a|a|16","D11~2":"K/7|a|a|17","D11~3":"K/7|a|a|18","SC":"K/7|a|a|19"});
        assert_eq!(super::split_pieces(&ids, "D11"), vec!["K/7|a|a|16", "K/7|a|a|17", "K/7|a|a|18"]);
        assert_eq!(super::split_pieces(&ids, "D1"), vec!["K/7|a|a|1"]);
        assert!(super::split_pieces(&ids, "K/3|a#X").is_empty());

        let plan_parts = vec![json!({"id":"SC","rests":[["D11","用到交点的移动"]]}), json!({"id":"D11"})];
        let resolve = |r: &str| -> Option<String> { ids[r].as_str().map(str::to_string) };
        let parts: BTreeSet<String> = ["K/7|a|a|16", "K/7|a|a|17", "K/7|a|a|18", "K/7|a|a|19"].into_iter().map(String::from).collect();
        let to_last: BTreeSet<(String, String)> = [("K/7|a|a|19".to_string(), "K/7|a|a|18".to_string())].into_iter().collect();
        assert!(super::planned_link_entries("K/7|a", &plan_parts, &ids, &json!({}), &resolve, &parts, &to_last, &to_last, true).is_empty());
        let none = BTreeSet::new();
        let entries = super::planned_link_entries("K/7|a", &plan_parts, &ids, &json!({}), &resolve, &parts, &none, &none, true);
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(entries[0].1.contains("[[K/7|a|a|16]]") && entries[0].1.contains("[[K/7|a|a|18]]"), "{}", entries[0].1);
    }

    // A reference to another model's part (`K/2|a#D`) whose part `split` cut into pieces is met by a Link to any
    // piece, read from that model's own map (grossman2002integration trial 19: model-finish refused `3|a` because
    // `3|a|a|4` linked a later piece of `2|a`'s split derivation, not `2|a|a|14`).
    #[test]
    fn a_reference_to_another_models_split_part_takes_any_piece() {
        let own = json!({"P":"K/3|a|a|4"});
        let models = json!({"K/2|a": {"ids": {"D":"K/2|a|a|14","D~2":"K/2|a|a|15","D1":"K/2|a|a|2"}}});
        assert_eq!(super::reference_pieces(&own, &models, "K/2|a#D"), vec!["K/2|a|a|14", "K/2|a|a|15"]);
        assert_eq!(super::reference_pieces(&own, &models, "P"), vec!["K/3|a|a|4"]);
        assert!(super::reference_pieces(&own, &models, "K/9|a#D").is_empty());
    }

    // A 结构 line never carries a semicolon (R3 in a done Model Card).
    #[test]
    fn a_structure_line_writes_a_semicolon_as_a_comma() {
        assert_eq!(super::structure_text("用到议价份额 ω；本模型放宽其假设"), "用到议价份额 ω，本模型放宽其假设");
        assert_eq!(super::structure_text("a; b"), "a, b");
    }

    #[test]
    fn linked_parts_do_not_need_a_main_line() {
        let linked = json!({ "parts": [{ "address": "b/7|a|a|1", "filed": false }] });
        let new_part = json!({ "id": "S", "line": "main" });
        assert!(!lacks_main_line(&linked, &[], &[&new_part]));
        let filed = json!({ "parts": [{ "address": "b/8|a|a", "filed": true }] });
        assert!(lacks_main_line(&filed, &[], &[&new_part]));
        let kept = json!({ "id": "S", "existing": "b/8|a|a", "line": "main" });
        assert!(!lacks_main_line(&filed, &[], &[&kept]));
        assert!(!lacks_main_line(&filed, &["b/8|a|a".to_string()], &[&new_part]));
    }

    #[test]
    fn derivation_to_must_contain_a_math_expression() {
        assert!(super::has_math_expr("$$x^k = \\theta^k (\\dots) \\quad (18)$$"));
        assert!(super::has_math_expr("P ≤ L"));
        assert!(!super::has_math_expr("式 (18) 与 (19)"));
        assert!(!super::has_math_expr("命题 1"));
    }

    fn test_diagnostic(address: &str, rule: &str, fault: &str, message: &str) -> zt_check::core::Diagnostic {
        zt_check::core::Diagnostic {
            address: address.to_owned(),
            rule: rule.to_owned(),
            fault: fault.to_owned(),
            key: fault.to_owned(),
            message: message.to_owned(),
            severity: zt_check::core::Severity::Block,
            legacy: false,
            subcase: false,
            scope: zt_check::core::Scope::Local,
        }
    }

    #[test]
    fn head_r2_note_returns_only_blocking_head_r2_lines() {
        let head = "klette2004innovating/3|a";
        let mut lines = vec![
            test_diagnostic(head, "R2", "sentence_length", "(63 characters > 40) 长句一…"),
            test_diagnostic("klette2004innovating/3|a|a|2", "R2", "sentence_length", "(45 characters > 40) 分卡长句…"),
            test_diagnostic(head, "R20", "reference", "local reference…"),
            test_diagnostic(head, "R2", "sentence_length", "advisory"),
        ];
        lines[3].severity = zt_check::core::Severity::Advise;
        let note = super::head_r2_note("klette2004innovating/3|a", &lines).expect("head R2 note");
        assert!(note.contains("模型头卡短句 R2"), "{note}");
        assert!(note.contains("R2 (63 characters > 40)"), "{note}");
        assert!(!note.contains("分卡长句"), "{note}");
        assert!(!note.contains("R20"), "{note}");
        assert!(!note.contains("advisory"), "{note}");
        assert!(super::head_r2_note("klette2004innovating/3|a", &[]).is_none());
    }

    #[test]
    fn s7_close_entries_surface_skip_shared_settings_and_network_blocking_faults() {
        let model = "K/3|a";
        let own = std::collections::BTreeSet::from([
            "K/3|a|a".to_string(),
            "K/3|a|a|a".to_string(),
            "K/3|a|a|1".to_string(),
        ]);

        // 1. --skip-shared catches head R2 + owned R22/FM/EM (and respects skip_fm/skip_em + advisory)
        let mut lines = vec![
            test_diagnostic(model, "R2", "sentence_length", "(52 characters > 40) 长句…"),
            test_diagnostic("K/3|a|a", "R22", "bare_latex", "bare LaTeX \\alpha outside math"),
            test_diagnostic("K/3|a|a|1", "FM3", "missing_labels", "missing **陈述**"),
            test_diagnostic("K/3|a|a|1", "EM5", "causal", "causal verb"),
            test_diagnostic("Other/9|a", "R22", "bare_latex", "borrowed card bare LaTeX"),
        ];
        lines[3].severity = zt_check::core::Severity::Advise;
        let ss = super::skip_shared_close_entries(model, &own, &lines, false, false);
        assert!(ss.iter().any(|f| f.address == "K/3|a" && f.text.contains("模型头卡短句 R2")), "{ss:?}");
        assert!(ss.iter().any(|f| f.address == "K/3|a|a" && f.text.contains("R22 bare LaTeX")), "{ss:?}");
        assert!(ss.iter().any(|f| f.address == "K/3|a|a|1" && f.text.contains("FM3")), "{ss:?}");
        assert!(!ss.iter().any(|f| f.address == "Other/9|a"), "must ignore non-owned borrowed cards");
        assert!(!ss.iter().any(|f| f.text.contains("EM5")), "must ignore advisory lines");
        let ss_dedup = super::skip_shared_close_entries(model, &own, &lines, true, true);
        assert!(!ss_dedup.iter().any(|f| f.text.contains("FM3")), "skip_fm avoids double-reporting formal_check");
        assert!(ss_dedup.iter().any(|f| f.address == "K/3|a|a" && f.text.contains("R22")), "R22 still emitted");

        // 2. --settings routes blocking faults (notation/first/start/inside) to owned cards and ignores ok=true
        let clean_settings = json!({"ok": true, "setting": "K/3|a|a", "notation_card": "K/3|a|a|a"});
        assert!(super::settings_close_entries(model, &own, &clean_settings).is_empty());
        let bad_settings = json!({
            "ok": false,
            "setting": "K/3|a|a",
            "notation_card": "K/3|a|a|a",
            "first": [{"symbol": "\\beta", "fix": "the notation row for $\\beta$ lacks a 首次出现 Link"}],
            "inside": [{"card": "K/3|a|a|1", "fix": "校准 card is filed inside the setting tree"}],
            "balance": [{"card": "K/3|a|a", "fix": "advisory heavy card"}]
        });
        let se = super::settings_close_entries(model, &own, &bad_settings);
        assert!(se.iter().any(|f| f.address == "K/3|a|a|a" && f.text.contains("first:")), "{se:?}");
        assert!(se.iter().any(|f| f.address == "K/3|a|a|1" && f.text.contains("inside:")), "{se:?}");
        assert!(!se.iter().any(|f| f.text.contains("advisory heavy")), "balance is advice, not blocking");

        // 3. --network routes missing lead & forward faults to their owned cards
        let st = json!({
            "level": "empirical",
            "blocks": [
                {"id": "b1", "kind": "chapter", "head": "K/3|a|a", "facet": "数据", "title": "数据", "lead": "", "members": 2, "children": []},
                {"id": "b2", "kind": "chapter", "head": "K/3|a|a|1", "facet": "设计", "title": "设计", "lead": "短", "members": 1, "children": []}
            ],
            "block_edges": [],
            "build": {"order": [], "parts": []}
        });
        let net_rep = zt_check::post_digest::network::analyse(&st);
        assert!(!net_rep.ok);
        let ne = super::network_close_entries(model, &own, &st, &net_rep, false);
        assert!(ne.iter().any(|f| f.address == "K/3|a|a" && f.text.contains("lead:")), "{ne:?}");
        assert!(ne.iter().any(|f| f.address == "K/3|a|a|1" && f.text.contains("unanchored:") && f.text.contains("lead:")), "{ne:?}");
    }

    #[test]
    fn network_gate_suppresses_only_already_routed_layer_one_faults() {
        let work = tempfile::tempdir().unwrap();
        let compiler = scaffold_compiler(work.path());
        let model = "K/3|a";
        let part = "K/3|a|a";
        let own = std::collections::BTreeSet::from([part.to_string()]);
        let st = json!({
            "level": "formal",
            "blocks": [],
            "block_edges": [],
            "build": {
                "result_unbound": [{"address": part, "fix": "tie the result to its premise"}],
                "symbol_uncovered": [{"address": part, "fix": "define the symbol"}],
            },
        });
        let direct = compiler.network_gate_entries(model, &own, &st, false);
        assert_eq!(direct.len(), 1, "{direct:?}");
        assert_eq!(direct[0].address, part);
        assert!(direct[0].text.contains("result_unbound:"), "{direct:?}");
        assert!(direct[0].text.contains("symbol_uncovered:"), "{direct:?}");

        use zt_check::post_digest::network::NetworkReport;
        let routed = zt_check::post_digest::network::analyse(&st);
        for report in [
            NetworkReport { ok: false, ..NetworkReport::default() },
            NetworkReport { forward: vec![json!({})], ..routed.clone() },
            NetworkReport { unanchored: vec![json!({})], ..routed.clone() },
            NetworkReport { parts: vec![json!({})], ..routed.clone() },
            NetworkReport { leads: vec![json!({})], ..routed.clone() },
            NetworkReport {
                formal: [routed.formal.clone(), vec![json!({"kind": "result_sections"})]].concat(),
                ..routed.clone()
            },
        ] {
            let entries = super::network_close_entries(model, &own, &st, &report, true);
            assert_eq!(entries.len(), 1, "{report:?}: {entries:?}");
            assert_eq!(entries[0].address, model);
            assert!(entries[0].text.contains("network_blocking:"), "{entries:?}");
        }

        let entries = compiler.network_gate_entries(model, &own, &st, true);
        assert!(entries.is_empty(), "Layer 1 already routes both faults: {entries:?}");
    }

    #[test]
    fn settings_first_faults_reach_both_owned_cards_once_without_borrowed_targets() {
        let notation = "K/1|a|a";
        let reads = "K/1|a|b";
        let own = std::collections::BTreeSet::from([notation.to_string(), reads.to_string()]);
        let report = json!({
            "ok": false, "level": "formal", "notation_card": notation,
            "first": [
                {"reads": reads, "fix": "define alpha here"},
                {"reads": notation, "fix": "define beta here"},
                {"reads": "Other/1|a", "fix": "point to the shared card"},
                {"reads": reads, "fix": "define alpha here"},
            ],
        });
        let entries = super::settings_close_entries(BUILD_HEAD, &own, &report);
        assert_eq!(entries.len(), 2, "{entries:?}");
        let notes = entries.iter().map(|f| (f.address.as_str(), f.text.as_str())).collect::<BTreeMap<_, _>>();
        for target in [notation, reads] {
            assert_eq!(notes[target].matches("first: define alpha here").count(), 1, "{entries:?}");
        }
        assert_eq!(notes[notation].matches("first: define beta here").count(), 1);
        assert!(notes[notation].contains("point to the shared card"));
        assert!(!notes[reads].contains("define beta here"));
        assert!(!notes[reads].contains("point to the shared card"));
    }

    fn packet_fixture(work: &std::path::Path, level: &str, parts: &[super::Value]) -> super::Compiler {
        let mut compiler = scaffold_compiler(work);
        compiler.p.staging = work.to_str().unwrap().to_owned();
        compiler.state["order"] = json!([BUILD_HEAD]);
        compiler.state["models"][BUILD_HEAD] = json!({
            "level": level, "status": "built", "ids": {"A": "K/1|a|a", "B": "K/1|a|b"},
            "main": ["A", "B"], "derive": [],
        });
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        std::fs::create_dir_all(&dir).unwrap();
        let plan = json!({"model": BUILD_HEAD, "level": level, "card": "问题", "parts": parts});
        std::fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
        compiler.archive_call = Some(Box::new(|tool, args| {
            assert_eq!(tool, "get_card");
            Ok(json!({"address": args["at"], "title": "模型", "body": "问题。"}))
        }));
        compiler
    }

    fn packet_markdown(compiler: &super::Compiler, job: &super::Value) -> String {
        let id = job["id"].as_str().unwrap();
        let file = compiler.state["jobs"][id]["file"].as_str().unwrap();
        std::fs::read_to_string(file).unwrap().replace("\r\n", "\n")
    }

    fn live_packet_archive(
        compiler: &mut super::Compiler,
        model: super::Value,
    ) -> std::rc::Rc<std::cell::RefCell<super::Value>> {
        let live = std::rc::Rc::new(std::cell::RefCell::new(model));
        let archive = live.clone();
        compiler.archive_call = Some(Box::new(move |tool, args| {
            let model = archive.borrow();
            let head = &model["head"];
            let address = head["address"].as_str().unwrap();
            match tool {
                "get_model" => {
                    assert_eq!(args["at"], address);
                    Ok(model.clone())
                }
                "get_card" => Ok(std::iter::once(head)
                    .chain(model["parts"].as_array().unwrap())
                    .find(|card| card["address"] == args["at"])
                    .unwrap_or_else(|| panic!("unknown fixture card: {args}"))
                    .clone()),
                "get_tree_models" => Ok(json!({
                    "tree": address.split('/').next().unwrap(),
                    "complete": true, "archive_revision": 42, "archive_identity": "fixture",
                    "missing": [], "models": [&*model], "head_cards": {(address): head},
                })),
                _ => panic!("unexpected archive call: {tool} {args}"),
            }
        }));
        live
    }

    fn packet_plan_hash(compiler: &mut super::Compiler) -> String {
        let path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("plan.json");
        let hash = crate::canon::sha256_hex(&std::fs::read(path).unwrap());
        compiler.state["models"][BUILD_HEAD]["plan_hash"] = json!(hash);
        hash
    }

    fn validation_output(compiler: &mut super::Compiler, job: &super::Value) -> String {
        compiler.p.step = "validate".into();
        compiler.p.job = job["id"].as_str().unwrap().to_owned();
        let capture = crate::util::begin_capture(crate::util::DEFAULT_CAPTURE_CAP);
        compiler.step_validate().unwrap();
        capture.finish().stdout
    }

    #[test]
    fn writer_validation_checks_assigned_markers_and_skips_future_derivations() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "facet": "设定", "title": "价格"}),
            json!({"id": "B", "facet": "推导", "title": "需求推导", "derive": true, "to": "$x=1$"}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["B"]);
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "价格模型", "body": "价格随需求变动。"},
            "level": "formal", "build": {"level": "formal"},
            "parts": [
                {"address": "K/1|a|a", "title": "价格", "facet": "设定", "body": "需求增加时，价格上升。"},
                {"address": "K/1|a|b", "title": "需求推导", "facet": "推导", "body": "待写"},
            ],
        }));
        // A resumed fill packet may carry an allocated derivation placeholder.
        let job = compiler.new_job(BUILD_HEAD, "f", vec![json!("A"), json!("B")], "", "").unwrap();
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        let hash = packet_plan_hash(&mut compiler);
        let review_path = dir.join("source-review.json");
        let write_review = |outcome: &str| {
            std::fs::write(&review_path, json!({"schema_version": 1, "kind": "model_source_review",
                "model": BUILD_HEAD, "complete": true, "plan": {"path": dir.join("plan.json"), "sha256": hash}, "parts": [
                {"part": "A", "outcome": outcome, "note": "价格关系由模型补出。"},
                {"part": "B", "outcome": "supplied", "note": "推导将在下一轮完成。"},
            ]}).to_string()).unwrap();
        };
        write_review("supported");
        live.borrow_mut()["parts"][0]["body"] = json!("需求增加时，价格上升。（补：书中未写/略去）");
        let malformed = validation_output(&mut compiler, &job);
        write_review("supplied");
        live.borrow_mut()["parts"][0]["body"] = json!("需求增加时，价格上升。");
        let missing = validation_output(&mut compiler, &job);
        live.borrow_mut()["parts"][0]["body"] = json!("需求增加时，价格上升。（补：书中未写）");
        let complete = validation_output(&mut compiler, &job);

        assert_eq!(complete.lines().last(), Some("faults: 0"), "{complete}");
        for (report, expected) in [(&malformed, "写错"), (&missing, "没有补出标记")] {
            assert_eq!(report.lines().last(), Some("faults: 1"), "{report}");
            assert!(report.contains("K/1|a|a") && report.contains("补出标记") && report.contains(expected), "{report}");
            assert!(!report.contains("K/1|a|b"), "{report}");
        }
    }

    #[test]
    fn writer_validation_refuses_incomplete_or_mismatched_source_review() {
        let work = tempfile::tempdir().unwrap();
        let parts = [json!({"id": "A", "facet": "设定", "title": "价格"})];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "价格模型", "body": "价格随需求变动。"},
            "build": {"level": "formal"},
            "parts": [{"address": "K/1|a|a", "title": "价格", "facet": "设定", "body": "需求增加时，价格上升。"}],
        }));
        let job = compiler.new_job(BUILD_HEAD, "f", vec![json!("A")], "", "").unwrap();
        compiler.p.step = "validate".into();
        compiler.p.job = job["id"].as_str().unwrap().to_owned();
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        let hash = packet_plan_hash(&mut compiler);
        let stale_hash = "0".repeat(64);
        // Exercise both the raw plan hash fallback and the saved accepted hash.
        for (complete, recorded_hash, saved_hash) in [
            (false, hash.as_str(), super::Value::Null),
            (true, stale_hash.as_str(), json!(hash)),
        ] {
            compiler.state["models"][BUILD_HEAD]["plan_hash"] = saved_hash;
            std::fs::write(dir.join("source-review.json"), json!({
                "schema_version": 1, "kind": "model_source_review", "model": BUILD_HEAD,
                "complete": complete, "plan": {"path": dir.join("plan.json"), "sha256": recorded_hash},
                "parts": [],
            }).to_string()).unwrap();
            let error = compiler.step_validate().expect_err("invalid recorded source review passed validation");
            assert!(format!("{error:#}").contains("source-review"), "{error:#}");
        }
    }

    #[test]
    fn writer_validation_requires_a_same_line_link_to_an_allocated_assumption() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "line": "main", "facet": "设定", "title": "价格"}),
            json!({"id": "B", "line": "side", "of": "A", "facet": "假设 7", "title": "假设 1：需求变动"}),
            json!({"id": "N", "line": "side", "of": "A", "facet": "符号表与读法", "title": "假设 3：符号记法"}),
            json!({"id": "O", "line": "main", "facet": "假设 99", "title": "假设 99：另一章的条件"}),
            json!({"id": "S", "line": "main", "facet": "背景", "title": "共用的背景"}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        let assumption = "K/1|a|a|b";
        let notation = "K/1|a|a|a";
        let other_chapter = "K/1|a|3";
        let shared = "K/2|a|a";
        compiler.state["models"][BUILD_HEAD]["ids"] = json!({
            "A": "K/1|a|a", "B": assumption, "N": notation, "O": other_chapter, "S": shared,
        });
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "价格模型", "body": "价格随需求变动。"},
            "level": "formal", "build": {"level": "formal", "setting": "K/1|a|a", "order": [
                {"address": "K/1|a|a", "line": "main", "facet": "设定"},
                {"address": notation, "line": "side", "facet": "符号表与读法"},
                {"address": assumption, "line": "side", "facet": "假设 7"},
                {"address": other_chapter, "line": "main", "facet": "假设 99"},
                {"address": shared, "line": "shared", "facet": "背景"},
            ]},
            "parts": [
                {"address": "K/1|a|a", "title": "价格", "facet": "设定", "body": "价格上升。"},
                {"address": assumption, "title": "假设 1：需求变动", "facet": "假设 7",
                 "body": "**起点**\n- 原始假设。\n\n**假设**\n假设 1 规定需求随价格变动。"},
                {"address": notation, "title": "假设 3：符号记法", "facet": "符号表与读法", "body": "根据假设 1 记号。"},
                {"address": other_chapter, "title": "假设 99：另一章的条件", "facet": "假设 99", "body": "在另一章使用。"},
                {"address": shared, "title": "共用的背景", "facet": "背景", "body": "根据假设 1，需求发生变化。"},
            ],
        }));
        let job = compiler.new_job(BUILD_HEAD, "f", vec![json!("A")], "", "").unwrap();
        let check = |compiler: &mut super::Compiler, body: &str| {
            live.borrow_mut()["parts"][0]["body"] = json!(body);
            validation_output(compiler, &job)
        };
        let bare = check(&mut compiler, "根据假设 1，价格上升。");
        let other_line = check(&mut compiler, &format!("根据假设 1，价格上升。\n\n参照 [[{assumption}]]：需求变动。"));
        let linked = check(&mut compiler, &format!("根据假设 1 [[{assumption}]]，价格上升。"));
        let unallocated = check(&mut compiler, "根据假设 90，价格上升。");
        let outside = check(&mut compiler, "根据假设 99，价格上升。");
        let facet_label = check(&mut compiler, "根据假设 7，价格上升。");
        let notation_title = check(&mut compiler, "根据假设 3，价格上升。");
        let self_job = compiler.new_job(BUILD_HEAD, "f", vec![json!("B")], "", "").unwrap();
        let self_reference = validation_output(&mut compiler, &self_job);
        for id in ["N", "S"] {
            let excluded = compiler.new_job(BUILD_HEAD, "f", vec![json!(id)], "", "").unwrap();
            let report = validation_output(&mut compiler, &excluded);
            assert!(!report.contains("cite:"), "audit-excluded card {id} was checked for citations: {report}");
        }
        for report in [&linked, &unallocated, &outside, &facet_label, &notation_title, &self_reference] {
            assert_eq!(report.lines().last(), Some("faults: 0"), "{report}");
        }
        for report in [&bare, &other_line] {
            assert_eq!(report.lines().last(), Some("faults: 1"), "{report}");
            assert!(report.contains("K/1|a|a") && report.contains("假设 1") && report.contains(&format!("[[{assumption}]]")), "{report}");
        }
    }

    #[test]
    fn evidence_check_reports_missing_or_unreadable_tables_for_cell_owned_parts() {
        let work = tempfile::tempdir().unwrap();
        let part = json!({"id": "A", "facet": "估计：企业规模",
            "cell": {"table": "表 2", "row": "规模", "col": "1"}});
        let mut compiler = packet_fixture(work.path(), "empirical", &[part]);
        let table_path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("tables.json");
        let address = "K/1|a|a";
        let state = json!({"parts": [{"address": address, "facet": "估计：企业规模",
            "body": "**估计**\n\n- 值：0.014。"}]});
        for content in [None, Some("not JSON"), Some(r#"{"tables":null}"#)] {
            if let Some(content) = content {
                std::fs::write(&table_path, content).unwrap();
            }
            let faults = compiler.evidence_check(BUILD_HEAD, &state).unwrap();
            assert!(faults.iter().any(|fault| fault.address == address
                && fault.kinds.contains(&"number_fidelity")
                && fault.text.contains("无法读取表格证据")
                && fault.text.contains("tables.json")), "{faults:?}");
        }
    }

    #[test]
    fn resumed_empirical_review_refreshes_legacy_tables_and_preserves_section_priority() {
        let work = tempfile::tempdir().unwrap();
        let part = json!({"id": "A", "facet": "估计：企业规模",
            "cell": {"table": "表 2", "row": "规模", "col": "1"}});
        let mut compiler = packet_fixture(work.path(), "empirical", &[part]);
        let table_path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("tables.json");
        let old_source = "表 2\n| 变量 | (1) |\n| --- | --- |\n| 规模 | 0.42 |";
        let mut old_tables = super::super::tables::extract(old_source, "sections/s02.md");
        old_tables[0]["priority"] = json!(0);
        let stale = json!({"model": BUILD_HEAD, "parser_version": 1, "tables": old_tables});
        std::fs::write(&table_path, stale.to_string()).unwrap();
        assert_eq!(compiler.review_tables_of(BUILD_HEAD).unwrap(), Some(stale.clone()));
        assert_eq!(crate::util::read_json(&table_path).unwrap(), stale);

        let sections = work.path().join("sections");
        std::fs::create_dir_all(&sections).unwrap();
        std::fs::write(sections.join("s01.md"), old_source.replace("0.42", "0.84")).unwrap();
        std::fs::write(sections.join("s02.md"), format!("{old_source}\n| t value | (1.9) |")).unwrap();
        let state = json!({"parts": [{"address": "K/1|a|a", "facet": "估计：企业规模",
            "body": "**估计**\n\n- 值：0.42。\n- t 统计量：1.9。\n- 显著性：表中没有标星。"}]});
        let mut unversioned = stale.clone();
        unversioned.as_object_mut().unwrap().remove("parser_version");
        for cached in [stale, unversioned] {
            std::fs::write(&table_path, cached.to_string()).unwrap();
            let faults = compiler.evidence_check(BUILD_HEAD, &state).unwrap();
            assert!(!faults.iter().any(|fault| fault.kinds.contains(&"number_fidelity")), "{faults:?}");
            let tables = crate::util::read_json(&table_path).unwrap();
            assert_eq!(tables["parser_version"], super::super::tables::PARSER_VERSION);
            let cell = super::super::tables::resolve_cell(&tables, "表 2", "规模", "1").unwrap();
            assert_eq!(cell["file"], "sections/s02.md");
            assert_eq!(cell["se"], "1.9");
            assert_eq!(cell["uncertainty_kind"], "t");
        }
    }

    #[test]
    fn initial_fill_inlines_the_full_head_and_exact_part_skeletons() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "facet": "样本", "title": "样本：职位描述", "rests": [["D", "样本取自职位描述"]]}),
            json!({"id": "B", "facet": "估计：企业规模", "title": "样本内的规模系数",
                "specification": "S", "cell": {"table": "表 2", "row": "规模", "col": "1"}}),
            json!({"id": "D", "facet": "数据", "title": "数据：职位描述"}),
            json!({"id": "S", "facet": "规格：基准", "title": "规格：规模系数"}),
        ];
        let mut compiler = packet_fixture(work.path(), "empirical", &parts);
        compiler.state["models"][BUILD_HEAD]["ids"]["D"] = json!("K/1|a|c");
        compiler.state["models"][BUILD_HEAD]["ids"]["S"] = json!("K/1|a|d");
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        let raw_table = "表 2：规模系数\n\n<table><tr><td></td><td>(1)</td></tr><tr><td>规模</td><td>0.014***(0.003)</td></tr></table>\n";
        let tables = super::super::tables::extract(raw_table, "table.md");
        std::fs::write(dir.join("tables.json"), json!({"tables": tables}).to_string()).unwrap();
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let sample = compiler.skeleton(&parts[0], &plan, BUILD_HEAD, None, false).unwrap();
        let estimate = compiler.skeleton(&parts[1], &plan, BUILD_HEAD, None, false).unwrap();
        let full_structure = "**结构**\n\n- 样本 [[K/1|a|a]]：职位描述\n- 估计 [[K/1|a|b]]：规模系数";
        let main_estimate = "**主要估计**\n\n| [[K/1|a|b]] 规模系数 | 0.014 | 标准误 0.003 | [[K/1|a|d]] 表 2 |";
        let long_prose = "职位描述提供可比较的数据。📄\n".repeat(320);
        assert!(long_prose.encode_utf16().count() > 4000);
        let head = format!("**问题**\n\n{long_prose}\n长正文结束标记。\n\n{full_structure}\n\n{main_estimate}");
        live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "企业规模模型", "body": head},
            "parts": [
                {"address": "K/1|a|a", "title": parts[0]["title"], "facet": parts[0]["facet"], "body": sample},
                {"address": "K/1|a|b", "title": parts[1]["title"], "facet": parts[1]["facet"], "body": estimate},
                {"address": "K/1|a|c", "title": parts[2]["title"], "facet": parts[2]["facet"], "body": "职位描述提供数据。"},
                {"address": "K/1|a|d", "title": parts[3]["title"], "facet": parts[3]["facet"], "body": "估计规模系数。"},
            ],
        }));
        assert!(sample.contains("**起点**") && sample.contains("[[K/1|a|c]]"), "{sample}");
        let number = "- 值：0.014。";
        assert!(estimate.contains(number), "{estimate}");
        let job = compiler.fill_job(BUILD_HEAD, &plan, &parts[..2]).unwrap();
        let packet = packet_markdown(&compiler, &job);
        assert!(packet.contains("长正文结束标记。"), "fill packet truncated the long head");
        assert!(packet.contains(&head), "fill packet changed the committed head body");
        assert!(packet.contains(sample.trim()), "fill packet changed the sample skeleton: {packet}");
        assert!(packet.contains(estimate.trim()), "fill packet changed the estimate skeleton: {packet}");
        assert_eq!(packet.matches(number).count(), 1, "{packet}");
    }

    #[test]
    fn saved_fill_replay_refreshes_live_cards_without_reallocating_the_job() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "facet": "机制", "title": "价格"}),
            json!({"id": "B", "facet": "结论", "title": "需求"}),
        ];
        let mut compiler = packet_fixture(work.path(), "concept", &parts);
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "价格模型", "body": "原始模型正文。"},
            "parts": [
                {"address": "K/1|a|a", "title": "价格", "facet": "机制", "body": "原始分卡正文。"},
                {"address": "K/1|a|b", "title": "需求", "facet": "结论", "body": "待写"},
            ],
        }));
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let hash = packet_plan_hash(&mut compiler);
        let initial = compiler.fill_job(BUILD_HEAD, &plan, &parts).unwrap();
        let id = initial["id"].as_str().unwrap();
        compiler.state["models"][BUILD_HEAD]["fill_jobs"] = json!([initial]);
        let saved = compiler.state["jobs"].clone();
        let allow = saved[id]["allow"].as_str().unwrap();
        let original_allow = std::fs::read(allow).unwrap();
        compiler.save_state().unwrap();
        let model_dir = compiler.dir(BUILD_HEAD);
        // The fill coordinator supplies the per-model ledger projection before applying a permit.
        std::fs::write(std::path::Path::new(&model_dir).join("state.json"),
            json!({"order": [BUILD_HEAD], "models": {}}).to_string()).unwrap();

        live.borrow_mut()["head"]["body"] = json!("续写后模型正文。");
        live.borrow_mut()["parts"][0]["body"] = json!("续写后分卡正文。");
        let replay = compiler.apply_fill(&[super::FillPermit {
            model: BUILD_HEAD.into(),
            unit: "model-unit".into(),
            token: 1,
            work_dir: model_dir,
            plan_sha256: hash.clone(),
        }]).unwrap();
        assert_eq!(replay["jobs"].as_array().unwrap().len(), 1, "{replay}");
        assert_eq!(replay["jobs"][0]["id"], id);
        assert_eq!(compiler.state["jobs"], saved);
        assert_eq!(std::fs::read(allow).unwrap(), original_allow);
        assert_eq!(compiler.state["models"][BUILD_HEAD]["plan_hash"], hash);
        let text = packet_markdown(&compiler, &replay["jobs"][0]);
        for body in ["续写后模型正文。", "续写后分卡正文。"] {
            assert!(text.contains(body), "replayed fill omitted {body}: {text}");
        }
        assert!(!text.contains("原始模型正文。") && !text.contains("原始分卡正文。"), "{text}");
    }

    #[test]
    fn saved_fill_replay_repairs_allow_after_an_assigned_card_moves() {
        let work = tempfile::tempdir().unwrap();
        let parts = [json!({"id": "A", "facet": "机制", "title": "价格"})];
        let mut compiler = packet_fixture(work.path(), "concept", &parts);
        let previous = "K/1|a|a";
        let moved = "K/1|a|c";
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "价格模型", "body": "价格随需求变动。"},
            "parts": [{"address": previous, "title": "价格", "facet": "机制", "body": "需求增加时，价格上升。"}],
        }));
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let hash = packet_plan_hash(&mut compiler);
        let initial = compiler.fill_job(BUILD_HEAD, &plan, &parts).unwrap();
        let id = initial["id"].as_str().unwrap();
        compiler.state["models"][BUILD_HEAD]["fill_jobs"] = json!([initial]);
        let allow = compiler.state["jobs"][id]["allow"].as_str().unwrap().to_owned();
        let model_dir = compiler.dir(BUILD_HEAD);
        std::fs::write(std::path::Path::new(&model_dir).join("state.json"),
            json!({"order": [BUILD_HEAD], "models": {}}).to_string()).unwrap();
        live.borrow_mut()["parts"][0]["address"] = json!(moved);
        compiler.update_moved(&json!({(previous): moved}));
        let saved_jobs = compiler.state["jobs"].clone();
        assert_eq!(saved_jobs[id]["addresses"], json!([BUILD_HEAD, moved]));
        assert_eq!(std::fs::read_to_string(&allow).unwrap(), format!("{BUILD_HEAD}\n{previous}\n"));
        compiler.save_state().unwrap();

        let replay = compiler.apply_fill(&[super::FillPermit {
            model: BUILD_HEAD.into(), unit: "model-unit".into(), token: 1,
            work_dir: model_dir, plan_sha256: hash.clone(),
        }]).unwrap();
        assert_eq!(replay["jobs"], json!([initial]));
        assert_eq!(compiler.state["jobs"], saved_jobs);
        assert_eq!(compiler.state["models"][BUILD_HEAD]["plan_hash"], hash);
        assert_eq!(std::fs::read_to_string(&allow).unwrap(), format!("{BUILD_HEAD}\n{moved}\n"));
        let packet = packet_markdown(&compiler, &replay["jobs"][0]);
        assert!(packet.contains(&format!("## 分卡 1：[[{moved}]]")), "{packet}");
        assert!(!packet.contains(&format!("[[{previous}]]")), "{packet}");
    }

    #[test]
    fn resumed_fill_subset_refreshes_live_partial_text_and_reuses_its_scope() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "facet": "机制", "title": "价格"}),
            json!({"id": "B", "facet": "结论", "title": "需求"}),
        ];
        let mut compiler = packet_fixture(work.path(), "concept", &parts);
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "价格模型", "body": "这个模型说明价格的变化。"},
            "parts": [
                {"address": "K/1|a|a", "title": "价格", "facet": "机制", "body": "已完成的机制正文。"},
                {"address": "K/1|a|b", "title": "需求", "facet": "结论", "body": "待写"},
            ],
            "build": {"level": "concept", "order": [{"address": "K/1|a|a"}, {"address": "K/1|a|b"}]},
        }));
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let hash = packet_plan_hash(&mut compiler);
        let initial = compiler.fill_job(BUILD_HEAD, &plan, &parts).unwrap();
        compiler.state["models"][BUILD_HEAD]["fill_jobs"] = json!([initial]);
        compiler.p.step = "resume".into();
        compiler.p.models = BUILD_HEAD.into();
        compiler.step_resume().unwrap();
        let initial_resume = compiler.last_out.clone().unwrap();
        let first = initial_resume["models"][0].clone();
        let jobs = initial_resume["jobs"].as_array().unwrap();
        assert_eq!(first["round"], "fill");
        assert_eq!(first["fill"], json!(["K/1|a|b"]));
        assert_eq!(first["plan_hash"], hash);
        assert_eq!(jobs.len(), 1);
        let saved = compiler.state["jobs"].clone();
        let id = jobs[0]["id"].as_str().unwrap().to_string();
        let allow = saved[&id]["allow"].as_str().unwrap().to_string();
        let original_allow = std::fs::read_to_string(&allow).unwrap();
        assert_eq!(original_allow.lines().collect::<Vec<_>>(), ["K/1|a|b"]);

        live.borrow_mut()["parts"][1]["body"] = json!("**结论**\n需求的方向已经核对。\n\n待写");
        compiler.step_resume().unwrap();
        let resumed = compiler.last_out.as_ref().unwrap();
        let retry = &resumed["models"][0];
        let retry_jobs = resumed["jobs"].as_array().unwrap();
        assert_eq!(retry["plan_hash"], hash);
        assert_eq!(retry["fill"], first["fill"]);
        assert_eq!(retry_jobs.len(), 1);
        let text = packet_markdown(&compiler, &retry_jobs[0]);
        assert!(text.contains("需求的方向已经核对。"), "{text}");
        assert!(!text.contains("已完成的机制正文。"), "{text}");
        assert_eq!(retry_jobs[0]["id"], id);
        assert_eq!(compiler.state["jobs"], saved);
        assert_eq!(std::fs::read_to_string(allow).unwrap(), original_allow);
        assert_eq!(compiler.state["models"][BUILD_HEAD]["plan_hash"], hash);
    }

    #[test]
    fn empirical_review_initial_pending_and_changed_packets_use_live_card_text() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "facet": "数据", "title": "规划中的数据标题"}),
            json!({"id": "B", "facet": "设计", "title": "规划中的设计标题"}),
        ];
        let mut compiler = packet_fixture(work.path(), "empirical", &parts);
        let hash = packet_plan_hash(&mut compiler);
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "职位描述模型"},
            "parts": [
                {"address": "K/1|a|a", "title": "在档标题：职位描述", "facet": "数据",
                    "body": "第一稿已经核对样本来源。"},
                {"address": "K/1|a|b", "title": "在档标题：企业间比较", "facet": "设计",
                    "body": "本设计比较不同规模的企业。"},
            ],
        }));
        compiler.p.step = "review".into();
        let read_formal = |_: &mut super::Compiler, _: &super::Value| -> anyhow::Result<super::Value> {
            panic!("empirical review needs no formal proof chain")
        };
        compiler.step_review(read_formal).unwrap();
        let initial = compiler.last_out.as_ref().unwrap()["jobs"][0].clone();
        let first_text = packet_markdown(&compiler, &initial);
        let first_allow = std::fs::read(initial["allow"].as_str().unwrap()).unwrap();
        let initial_jobs = compiler.state["jobs"].clone();
        let initial_pending = compiler.state["pending_reviews"].clone();

        live.borrow_mut()["parts"][0]["body"] = json!("重发前改写了样本来源。");
        compiler.step_review(read_formal).unwrap();
        let replayed = &compiler.last_out.as_ref().unwrap()["jobs"];
        assert_eq!(replayed, &json!([initial]));
        let replayed_text = packet_markdown(&compiler, &replayed[0]);
        assert_eq!(compiler.state["jobs"], initial_jobs);
        assert_eq!(compiler.state["pending_reviews"], initial_pending);
        assert_eq!(std::fs::read(initial["allow"].as_str().unwrap()).unwrap(), first_allow);

        std::fs::write(initial["output"].as_str().unwrap(), r#"{"checked":2,"fixed":0,"open":0,"notes":""}"#).unwrap();
        assert_eq!(compiler.step_review_audit().unwrap(), 0);
        live.borrow_mut()["parts"][0]["body"] = json!("改动复核前更新了样本来源。");
        compiler.p.changed = true;
        compiler.state["rereview"] = json!(["K/1|a#A"]);
        compiler.step_review(read_formal).unwrap();
        let changed = compiler.last_out.as_ref().unwrap()["jobs"][0].clone();
        let changed_text = packet_markdown(&compiler, &changed);
        assert_ne!(changed["id"], initial["id"]);
        assert_eq!(changed["addresses"], json!(["K/1|a|a"]));
        let changed_allow = std::fs::read_to_string(changed["allow"].as_str().unwrap()).unwrap();
        assert_eq!(changed_allow.lines().collect::<Vec<_>>(), ["K/1|a|a"]);
        let changed_jobs = compiler.state["jobs"].clone();
        let changed_pending = compiler.state["pending_reviews"].clone();

        live.borrow_mut()["parts"][0]["body"] = json!("改动复核重发前再次更新了样本来源。");
        compiler.step_review(read_formal).unwrap();
        let changed_replay = &compiler.last_out.as_ref().unwrap()["jobs"];
        assert_eq!(changed_replay, &json!([changed]));
        let changed_replay_text = packet_markdown(&compiler, &changed_replay[0]);
        assert_eq!(compiler.state["jobs"], changed_jobs);
        assert_eq!(compiler.state["pending_reviews"], changed_pending);
        assert_eq!(std::fs::read_to_string(changed["allow"].as_str().unwrap()).unwrap(), changed_allow);
        assert_eq!(compiler.state["models"][BUILD_HEAD]["plan_hash"], hash);

        for (text, body) in [
            (&first_text, "第一稿已经核对样本来源。"),
            (&replayed_text, "重发前改写了样本来源。"),
            (&changed_text, "改动复核前更新了样本来源。"),
            (&changed_replay_text, "改动复核重发前再次更新了样本来源。"),
        ] {
            assert!(text.lines().any(|line| line.contains("[[K/1|a|a]]") && line.contains("在档标题：职位描述") && line.contains("数据")), "{text}");
            assert!(text.contains(body), "review packet omitted {body}: {text}");
            assert!(text.contains("zt-check --addresses"), "{text}");
            assert!(!text.contains("-Step validate"), "{text}");
            assert!(!text.contains("先用一条命令从档案读回本消息列出的每张卡"), "{text}");
        }
        for text in [&first_text, &replayed_text] {
            assert!(text.lines().any(|line| line.starts_with("CHECK: zt-check --addresses \"K/1|a|a,K/1|a|b\"")), "{text}");
            assert!(text.lines().any(|line| line.contains("[[K/1|a|b]]") && line.contains("在档标题：企业间比较") && line.contains("设计")), "{text}");
            assert!(text.contains("本设计比较不同规模的企业。"), "{text}");
        }
        for text in [&changed_text, &changed_replay_text] {
            assert!(text.lines().any(|line| line.starts_with("CHECK: zt-check --addresses \"K/1|a|a\"")), "{text}");
        }
        assert!(!changed_text.contains("本设计比较不同规模的企业。"), "{changed_text}");
        assert!(!replayed_text.contains("第一稿已经核对样本来源。"), "{replayed_text}");
        assert!(!changed_replay_text.contains("改动复核前更新了样本来源。"), "{changed_replay_text}");
    }

    #[test]
    fn empirical_review_lists_same_book_sections_for_read_only_evidence() {
        let work = tempfile::tempdir().unwrap();
        let sections = work.path().join("sections");
        std::fs::create_dir(&sections).unwrap();
        for (file, heading, caption) in [
            ("s01.md", "样本构造", "表 1：变量定义"),
            ("s02.md", "基准规格", "表 2：基准估计"),
            ("s03.md", "替代工具变量", "表 3：稳健性检验"),
        ] {
            let source = format!(
                "## {heading}\n参见本书其他节及表 3。\n\n{caption}\n\n| 变量 | (1) |\n| --- | --- |\n| 样本 | 78001 |\n\n这段长正文只应在按需查阅时读到。\n"
            );
            std::fs::write(sections.join(file), source).unwrap();
        }
        let parts = [json!({"id": "A", "facet": "数据", "src": ["sections/s01.md:2"]})];
        let mut compiler = packet_fixture(work.path(), "empirical", &parts);
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let packet = compiler.empirical_review_text(BUILD_HEAD, &plan, &parts, &["K/1|a|a".into()], None).unwrap();

        for expected in [
            "sections/s01.md", "样本构造", "表 1",
            "sections/s02.md", "基准规格", "表 2",
            "sections/s03.md", "替代工具变量", "表 3",
        ] {
            assert!(packet.contains(expected), "locator omitted {expected}: {packet}");
        }
        assert!(!packet.contains("78001") && !packet.contains("这段长正文只应在按需查阅时读到"), "{packet}");
        assert!(packet.lines().any(|line| line.contains("只读")
            && (line.contains("同书") || line.contains("本书"))
            && ["查阅", "核对", "查证"].iter().any(|word| line.contains(*word))), "{packet}");
        assert!(packet.replace(' ', "").contains("open>0"), "{packet}");
        for (blocker, terms) in [
            ("unsupported numbers", &["无依据", "无证据", "无原文支持", "数字无来源", "数字无从核实"][..]),
            ("structural defects", &["结构问题", "结构缺陷", "结构错误"]),
            ("missing cards", &["缺卡", "缺失卡片", "缺少卡片", "卡片缺失"]),
            ("out-of-scope repairs", &["越权", "超出", "ALLOW 之外", "ALLOW 外"]),
        ] {
            assert!(terms.iter().any(|term| packet.contains(*term)), "missing {blocker}: {packet}");
        }
    }

    #[test]
    fn empirical_receipt_rejects_open_ocr_numbers_reported_as_closed() {
        let one = ["K/1|a|a".to_owned()];
        let two = ["K/1|a|a".to_owned(), "K/1|a|b".to_owned()];
        let mismatched_cell = json!({"checked": 1, "fixed": 0, "open": 0,
            "notes": "表2数字行与原书OCR数字不一致，未修复"});
        let partially_fixed = json!({"checked": 2, "fixed": 1, "open": 0,
            "notes": "标题已改，但脚本数字行仍有OCR错误未修正"});
        let corrected = json!({"checked": 1, "fixed": 1, "open": 0,
            "notes": "已修正标题中的因果动词；OCR错误已修正"});

        super::Compiler::validate_empirical_review_receipt(&corrected, &one).unwrap();
        let accepted: Vec<_> = [(&mismatched_cell, one.as_slice()), (&partially_fixed, two.as_slice())]
            .into_iter()
            .filter(|(receipt, addresses)| super::Compiler::validate_empirical_review_receipt(receipt, addresses).is_ok())
            .collect();
        assert!(accepted.is_empty(), "accepted receipts with unresolved number defects: {accepted:?}");
    }

    #[test]
    fn close_followup_limits_marker_context_and_preserves_proof_evidence_and_rereview() {
        let work = tempfile::tempdir().unwrap();
        let target = "K/1|a|b";
        let premise = "K/1|a|a";
        let dependent = "K/1|a|c";
        let parts = [
            json!({"id": "A", "facet": "背景", "title": "前提"}),
            json!({"id": "B", "facet": "推导", "title": "边界推导", "derive": true,
                "src": ["proof.md:1"], "rests": [["A", "推导使用该前提"]]}),
            json!({"id": "C", "facet": "推导", "title": "后续推导", "derive": true,
                "rests": [["B", "后续推导使用该结果"]]}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.p.step = "close".into();
        // The mock provides the model snapshot and build diagnostics. The settings and
        // network gates use a live zt client, so exercise their classification separately.
        compiler.state["models"][BUILD_HEAD]["status"] = json!("failed");
        compiler.state["models"][BUILD_HEAD]["ids"]["C"] = json!(dependent);
        let source = "书中把边界与内点分两种情形证明。";
        std::fs::write(work.path().join("proof.md"), source).unwrap();
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "边界模型",
                "body": "**问题**\n何时有解？\n\n**目标对象与标签**\nchoice-optimum\n\n**原语与判据**\n比较可行解。\n\n**主要结果**\n内点有解。\n\n**结构**\n分开考察两种情况。"},
            "level": "formal", "build": {"level": "formal", "order": []},
            "parts": [
                {"address": premise, "title": "前提", "facet": "背景", "body": "完整前提：参数只取可行域内的值。"},
                {"address": target, "title": "边界推导", "facet": "推导", "body": "把参数分成两种情况。（补：书中未写/略去）"},
                {"address": dependent, "title": "后续推导", "facet": "推导", "body": "完整后续推导：在内点代入边界证明的结果。"},
            ],
            "relations": [
                {"from": target, "to": premise, "kind": "rests-on"},
                {"from": dependent, "to": target, "kind": "rests-on"},
            ],
        }));
        let marker = marker_entries(&live.borrow());
        assert_eq!(marker.len(), 1);
        assert!(!super::CloseFault::notes("marker", marker)[0].substantive());
        for kind in ["cite", "unused"] {
            let settings = super::settings_close_entries(BUILD_HEAD, &[target.to_owned()].into_iter().collect(),
                &json!({"ok": false, (kind): [{"card": target, "fix": "补齐假设链接或删除未使用的记号。"}]}));
            assert_eq!(settings.len(), 1);
            assert!(!settings[0].substantive());
        }
        compiler.step_close().unwrap();
        let out = compiler.last_out.as_ref().unwrap();
        assert_eq!(out["faults"], 1, "{out}");
        assert_eq!(out["rereview"], 0, "{out}");
        let marker_text = repair_packet(&out["jobs"][0], &[target]);

        live.borrow_mut()["parts"][1]["body"] = json!("把参数分成两种情况。（补：书中未写）");
        let mut archive = live.borrow_mut();
        archive["build"]["proof_unbound"] = json!([{"address": target, "fix": "证明缺少边界条件。"}]);
        let proof = super::role_faults(BUILD_HEAD, &archive["build"], false, &std::collections::BTreeSet::new());
        assert_eq!(proof.len(), 1);
        assert!(proof[0].substantive());
        drop(archive);
        compiler.step_close().unwrap();
        let out = compiler.last_out.as_ref().unwrap();
        assert_eq!(out["faults"], 1, "{out}");
        let proof_text = repair_packet(&out["jobs"][0], &[target]);
        assert_eq!(compiler.state["rereview"], json!(["K/1|a#B", "K/1|a#C"]));
        assert!(marker_text.contains("补出标记") && marker_text.contains("（补：书中略去）"), "{marker_text}");
        assert!(proof_text.contains("证明缺少边界条件。"), "{proof_text}");
        for evidence in ["完整前提：参数只取可行域内的值。", "完整后续推导：在内点代入边界证明的结果。", source] {
            assert!(proof_text.contains(evidence), "missing substantive evidence {evidence}: {proof_text}");
            assert!(!marker_text.contains(evidence), "unrelated evidence {evidence}: {marker_text}");
        }
    }

    #[test]
    fn close_routes_proof_unbound_and_uncovered_to_companion_owned_cards() {
        let own: std::collections::BTreeSet<String> = [
            "K/1|d|a", "K/1|d|a|a", "K/1|d|a|1|c", "K/1|d|a|1|c|a",
        ].into_iter().map(String::from).collect();
        let build = json!({
            "proof_unbound": [{
                "address": "K/1|d|a|1|c|a",
                "fix": "`K/1|d|a|1|c|a` is filed under Result `K/1|d|a|1|c` but is not on any local proof route declared in `K/1|d|a|1|c`'s `**依据**`"
            }],
            "symbol_uncovered": [{
                "address": "K/1|d|a",
                "fix": "symbol `p` in a display equation of `K/1|d|a` has no row in `K/1|d|a|a` (`符号表与读法`): add `p` with its meaning and first-use Link"
            }, {
                "address": "K/1|d|a",
                "fix": "symbol `q` in a display equation of `K/1|d|a` has no row in `K/0|a|a` (`符号表与读法`): add `q` with its meaning and first-use Link"
            }]
        });
        let faults = super::role_faults("K/1|d", &build, false, &own);
        let addrs: Vec<&str> = faults.iter().map(|f| f.address.as_str()).collect();
        assert!(addrs.contains(&"K/1|d|a|1|c|a") && addrs.contains(&"K/1|d|a|1|c"), "{addrs:?}");
        assert!(addrs.contains(&"K/1|d|a") && addrs.contains(&"K/1|d|a|a"), "{addrs:?}");
        assert!(!addrs.contains(&"K/0|a|a"), "borrowed notation must not become unowned: {addrs:?}");

        let settings = super::settings_close_entries("K/1|d", &own, &json!({
            "ok": false,
            "level": "formal",
            "setting": "K/1|d|a",
            "notation_card": "K/1|d|a|a",
            "uncovered": [{"card": "K/1|d|a", "fix": "`p` has no row in `K/1|d|a|a`"}]
        }));
        let saddrs: Vec<&str> = settings.iter().map(|f| f.address.as_str()).collect();
        assert_eq!(saddrs, vec!["K/1|d|a", "K/1|d|a|a"]);
    }

    #[test]
    fn settings_uncovered_faults_show_the_equation_symbols_and_relevant_notation_rows() {
        let notation = "K/1|a|a";
        let equation = "K/1|a|b";
        let own = [notation.to_owned(), equation.to_owned()].into_iter().collect();
        let alpha_row = r"| $\alpha$ | 截距 | [[K/1|a|c]] |";
        let beta_row = r"| $\beta$ | 系数 | [[K/1|a|d]] |";
        for fault in [
            json!({"card": equation, "symbols": ["\\alpha", "\\beta"], "fix": "补齐符号。"}),
            json!({"card": equation, "symbol": "\\alpha", "fix": "补齐符号。"}),
        ] {
            let plural = fault["symbols"].is_array();
            let mut report = json!({"ok": false, "level": "formal", "notation_card": notation,
                "uncovered": [fault]});
            super::enrich_settings_notation(&mut report, notation,
                &format!("{alpha_row}\n{beta_row}\n| $z$ | 无关符号 |"));
            let entries = super::settings_close_entries(BUILD_HEAD, &own, &report);
            assert_eq!(entries.len(), 2, "{entries:?}");
            for entry in entries {
                for evidence in [format!("方程卡：[[{equation}]]"), format!("记号卡：[[{notation}]]"),
                    r"缺少符号：`\alpha`".to_string(), format!("记号行：{alpha_row}")] {
                    assert!(entry.text.contains(&evidence), "missing {evidence}: {}", entry.text);
                }
                assert_eq!(entry.text.contains(r"`\beta`"), plural);
                assert_eq!(entry.text.contains(beta_row), plural);
                assert!(!entry.text.contains("无关符号"));
            }
        }
    }

    #[test]
    fn formal_fill_derive_and_split_repair_embed_structured_proof_obligations() {
        let work = tempfile::tempdir().unwrap();
        let claim = "共同支撑集内部的条件分布可识别。";
        let qualifier = "阈值处无原子";
        let note = "原书略去阈值处的代数变换。";
        let source = "Theorem 1. 共同支撑集内部的条件分布可识别。\n限制：阈值处无原子。\n$$x = a \\tag{7}$$\n$$y = b \\tag{8}$$\n";
        std::fs::write(work.path().join("proof.md"), source).unwrap();
        let source_item = super::super::inventory::extract_file(source, "proof.md");
        let theorem = source_item["items"][0]["id"].as_str().unwrap();
        let eq = source_item["equations"][1]["id"].as_str().unwrap();
        let parts = [
            json!({"id": "A", "line": "main", "facet": "假设 1", "title": "假设 1：共同支撑"}),
            json!({"id": "B", "line": "main", "facet": "结果：识别", "title": "识别结论", "spec": claim,
                "assumptions": ["A"], "rests": [["A", "限定支撑集"]], "source_kind": "theorem", "source_label": "Theorem 1",
                "logical_force": "identification", "inventory_ref": theorem, "src": ["proof.md:1-2"],
                "justifications": [{"force": "heuristic", "location": "local", "ref": "D", "extra_assumptions": qualifier}]}),
            json!({"id": "D", "line": "side", "of": "B", "facet": "推导", "title": "推导：识别",
                "derive": true, "spec": claim, "assumptions": ["A"], "rests": [["A", "限定支撑集"]],
                "source_kind": "equation", "source_label": "(8)", "logical_force": "identification",
                "justifications": [{"force": "heuristic", "location": "local", "ref": "A", "extra_assumptions": qualifier}],
                "inventory_ref": eq, "src": ["proof.md:2-4"], "from": "$x = a$", "to": "$y = b$"}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.state["models"][BUILD_HEAD]["ids"]["D"] = json!("K/1|a|a|1");
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["D"]);
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        std::fs::write(dir.join("inventory.json"), json!({
            "schema_version": 1, "model": BUILD_HEAD, "files": [source_item],
            "equations": source_item["equations"], "items": source_item["items"], "obligations": [],
        }).to_string()).unwrap();
        let hash = packet_plan_hash(&mut compiler);
        std::fs::write(dir.join("source-review.json"), json!({"schema_version": 1, "kind": "model_source_review",
            "model": BUILD_HEAD, "complete": true, "plan": {"path": dir.join("plan.json"), "sha256": hash}, "parts": [
            {"part": "A", "outcome": "supported", "note": "原文限定了共同支撑。"},
            {"part": "B", "outcome": "narrowed", "note": "识别只在共同支撑集内部成立。"},
            {"part": "D", "outcome": "supplied", "note": note},
        ]}).to_string()).unwrap();
        let premise_body = format!("**假设**\n{}\n前提全文结束标记。", "在共同支撑内比较两组。\n".repeat(160));
        assert!(premise_body.encode_utf16().count() > 1500);
        let long_opening = "共同支撑集决定可比较的样本范围。📄\n".repeat(320);
        assert!(long_opening.encode_utf16().count() > 4000);
        let tail = "形式模型长正文结束标记。";
        let main_results = format!("**主要结果**\n{claim}");
        let structure = "**结构**\n- 结果 [[K/1|a|b]]：识别结论";
        let head = format!("**问题**\n何时能识别条件分布？\n\n{long_opening}{tail}\n\n**目标对象与标签**\nidentification\n\n{main_results}\n\n{structure}");
        live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "识别模型", "body": head},
            "parts": [
                {"address": "K/1|a|a", "title": parts[0]["title"], "facet": parts[0]["facet"], "body": premise_body},
                {"address": "K/1|a|b", "title": parts[1]["title"], "facet": parts[1]["facet"], "body": claim},
                {"address": "K/1|a|a|1", "title": parts[2]["title"], "facet": parts[2]["facet"], "body": "用共同支撑作变换。"},
            ],
        }));
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let fill = compiler.fill_job(BUILD_HEAD, &plan, &parts[1..2]).unwrap();
        let fill_text = packet_markdown(&compiler, &fill);
        assert!(fill_text.contains(tail), "formal fill truncated the head body");
        assert!(fill_text.contains(&main_results), "formal fill dropped or changed **主要结果**");
        assert!(fill_text.contains(structure), "formal fill dropped or changed **结构**");
        compiler.p.step = "derive".into();
        compiler.step_derive().unwrap();
        let derive_job = &compiler.last_out.as_ref().unwrap()["jobs"][0];
        let derive_text = packet_markdown(&compiler, derive_job);
        compiler.p.step = "split".into();
        let mut follow = crate::ps::CiMap::new();
        super::add_follow(&mut follow, super::Follow {
            model: BUILD_HEAD.into(), job: None, ids: vec!["D".into()], cards: vec!["K/1|a|a|1".into()],
            text: "## 修正：[[K/1|a|a|1]]\n\n说明阈值处需要的条件。\n".into(),
            fault_kinds: Vec::new(),
        });
        let repair_jobs = compiler.follow_jobs(&follow).unwrap();
        let repair = repair_packet(&repair_jobs[0], &["K/1|a|a|1"]);

        let mut missing = Vec::new();
        for (role, packet, required) in [
            ("mw", &fill_text, vec![theorem, "Theorem 1", "识别只在共同支撑集内部成立。"]),
            ("md", &derive_text, vec![eq, "(8)", "x = a", "y = b", note]),
            ("ms", &repair, vec![eq, "(8)", "x = a", "y = b", note]),
        ] {
            for value in [claim, qualifier, "[[K/1|a|a]]", premise_body.as_str()].into_iter().chain(required) {
                if !packet.contains(value) {
                    missing.push((role, value.lines().next().unwrap()));
                }
            }
            let obligation = packet.lines().position(|line| {
                ["证明义务", "论证义务", "proof obligation"].into_iter().any(|label| line.to_lowercase().contains(label))
            });
            let Some(obligation) = obligation else {
                missing.push((role, "structured proof obligations"));
                continue;
            };
            let obligations = packet.lines().skip(obligation + 1).take_while(|line| !line.starts_with("## "))
                .collect::<Vec<_>>().join("\n");
            for (field, alternatives) in [
                ("named hypothesis", ["假设 1", "Hypothesis 1", "Assumption 1"]),
                ("logical force", ["identification", "逻辑力度", "识别性"]),
                ("heuristic justification status", ["heuristic", "启发式", "启发性"]),
            ] {
                if !alternatives.into_iter().any(|label| obligations.contains(label)) {
                    missing.push((role, field));
                }
            }
            for value in [claim, qualifier, "[[K/1|a|a]]"] {
                if !obligations.contains(value) {
                    missing.push((role, value));
                }
            }
        }
        assert!(missing.is_empty(), "missing formal proof obligations: {missing:?}");
    }

    #[test]
    fn third_split_derivation_inherits_the_parent_claim_in_derive_and_repair() {
        let work = tempfile::tempdir().unwrap();
        let claim = "阈值没有原子时，条件分布可识别。";
        let assumption = "K/1|a|a";
        let result = "K/1|a|b";
        let first = "K/1|a|b|a";
        let second = "K/1|a|b|a|1";
        let third = "K/1|a|b|a|2";
        let parts = [
            json!({"id": "A", "line": "main", "facet": "假设 1", "title": "假设 1：无原子"}),
            json!({"id": "R", "line": "main", "facet": "结果：识别", "title": "识别结论",
                "spec": claim, "assumptions": ["A"], "source_kind": "theorem",
                "source_label": "Theorem 2", "logical_force": "identification"}),
            json!({"id": "D", "line": "side", "of": "R", "facet": "推导", "title": "推导：第一步", "derive": true}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        let built = &mut compiler.state["models"][BUILD_HEAD];
        built["ids"] = json!({"A": assumption, "R": result, "D": first, "D~2": second, "D~3": third});
        built["derive"] = json!(["D", "D~2", "D~3"]);
        built["added"] = json!({
            "D~2": {"id": "D~2", "line": "side", "after": "D", "facet": "推导", "title": "推导：第二步", "derive": true},
            "D~3": {"id": "D~3", "line": "side", "after": "D~2", "facet": "推导", "title": "推导：第三步", "derive": true},
        });
        live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "识别模型", "body": "识别条件分布。"},
            "level": "formal", "build": {"level": "formal"},
            "parts": [
                {"address": assumption, "title": "假设 1：无原子", "facet": "假设 1", "body": "阈值没有原子。"},
                {"address": result, "title": "识别结论", "facet": "结果：识别", "body": claim},
                {"address": first, "title": "推导：第一步", "facet": "推导", "body": "从阈值开始。"},
                {"address": second, "title": "推导：第二步", "facet": "推导", "body": "从左侧逼近阈值。"},
                {"address": third, "title": "推导：第三步", "facet": "推导", "body": "识别目标分布。"},
            ],
        }));
        let plan_path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("plan.json");
        let plan_bytes = std::fs::read(&plan_path).unwrap();
        compiler.p.step = "derive".into();
        compiler.step_derive().unwrap();
        let job = &compiler.last_out.as_ref().unwrap()["jobs"][0];
        let derive_packet = packet_markdown(&compiler, job);
        let third_derive_block = derive_packet.split_once(&format!("## 分卡 3：[[{third}]]")).unwrap().1;

        compiler.p.step = "split".into();
        let mut follow = crate::ps::CiMap::new();
        super::add_follow(&mut follow, super::Follow {
            model: BUILD_HEAD.into(), job: None, ids: vec!["D~3".into()], cards: vec![third.into()],
            text: format!("## 修正：[[{third}]]\n\n说明最后一步使用的条件。\n"),
            fault_kinds: Vec::new(),
        });
        let jobs = compiler.follow_jobs(&follow).unwrap();
        let repair = repair_packet(&jobs[0], &[third]);
        for packet in [third_derive_block, repair.as_str()] {
            let obligations = packet.split_once("**证明义务与条件清单**").unwrap().1
                .split("\n## ").next().unwrap();
            for expected in [
                format!("所属结论：[[{result}]]"),
                format!("所属结论的主张：{claim}"),
                format!("所属结论的必要假设：假设 1 → [[{assumption}]]"),
                "所属结论的原文条目编号：Theorem 2".to_owned(),
                "所属结论的逻辑力度：identification".to_owned(),
            ] {
                assert!(obligations.contains(&expected), "{expected} missing from {obligations}");
            }
        }
        assert_eq!(std::fs::read(&plan_path).unwrap(), plan_bytes);
    }

    #[test]
    fn imbens_r4_counterexample_keeps_both_fixes_pending_until_repair_is_routed() {
        let work = tempfile::tempdir().unwrap();
        let model = "imbens2009recent/8|b";
        let result = "imbens2009recent/8|b|a|2|b";
        let derivation = "imbens2009recent/8|b|a|2|b|a";
        let mut compiler = scaffold_compiler(work.path());
        compiler.p.step = "review-audit".into();
        compiler.p.strict_audit = true;
        let dir = std::path::PathBuf::from(compiler.dir(model));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plan.json"), json!({"model": model, "level": "formal", "parts": [
            {"id": "R", "line": "main", "facet": "结果：识别"},
            {"id": "D", "line": "side", "of": "R", "facet": "推导", "derive": true},
        ]}).to_string()).unwrap();
        let review = dir.join("review-41.json");
        let counterexample = "$h_0(u,0)=u$，$h_1(u,1)=u$ 当 $u<1$，在 $u\\ge 1$ 时为 $u+1$。";
        let result_reason = format!("{counterexample} 陈述缺少左连续或阈值处无原子的条件。");
        let derivation_reason = format!("{counterexample} 无法从现有前提推出左连续，须说明无原子条件。");
        std::fs::write(&review, json!([
            {"address": result, "verdict": "fix", "reason": result_reason},
            {"address": derivation, "verdict": "fix", "reason": derivation_reason},
        ]).to_string()).unwrap();
        compiler.state["order"] = json!([model]);
        compiler.state["models"][model] = json!({"status": "reviewed", "level": "formal",
            "ids": {"R": result, "D": derivation}, "main": ["R"], "derive": ["D"]});
        compiler.state["pending_reviews"] = json!([{
            "model": model, "round": 4, "output": review, "addresses": [result, derivation],
            "ids": ["R", "D"], "address_to_id": {(result): "R", (derivation): "D"},
        }]);
        let pending = compiler.state["pending_reviews"].clone();
        let (errors, orphans, actions, _, counts) = compiler.audit_and_collect_reviews(true).unwrap();
        assert!(errors.is_empty() && orphans.is_empty(), "{errors:?} {orphans:?}");
        assert_eq!(counts, [0, 2, 0]);
        assert_eq!(actions.len(), 2);
        for (id, reason) in [("R", &result_reason), ("D", &derivation_reason)] {
            let action = actions.iter().find(|a| a.id == id).unwrap();
            assert_eq!(action.model, model);
            assert_eq!(action.verdict, "fix");
            assert_eq!(action.reason.as_str(), Some(reason.as_str()));
        }
        assert_eq!(compiler.step_review_audit().unwrap(), 0);
        assert_eq!(compiler.last_out.as_ref().unwrap()["needs_split"], true);
        assert_eq!(compiler.state["pending_reviews"], pending);
        assert_eq!(compiler.state["reviews"], json!([]));

        let result_card = json!({"address": result, "facet": "结果：识别", "body": "条件分布可以识别。"});
        live_packet_archive(&mut compiler, json!({
            "head": {"address": model},
            "parts": [
                result_card,
                {"address": derivation, "facet": "推导", "body": "令阈值从左侧逼近。"},
            ],
        }));
        compiler.p.step = "split".into();
        assert_eq!(compiler.step_split().unwrap(), 0);
        let out = compiler.last_out.as_ref().unwrap();
        assert_eq!(out["jobs"].as_array().unwrap().len(), 1, "{out}");
        let job = &out["jobs"][0];
        let packet = packet_markdown(&compiler, job);
        assert!(packet.contains(&result_reason) && packet.contains(&derivation_reason), "{packet}");
        assert!(packet.contains("### 当前正文\n\n条件分布可以识别。"), "{packet}");
        assert!(packet.contains(&format!("base_fingerprint: {}", crate::calls::authored_fingerprint(&result_card))), "{packet}");
        assert!(!packet.lines().any(|line| line.starts_with("title:")), "{packet}");
        let allowed = &compiler.state["jobs"][job["id"].as_str().unwrap()]["addresses"];
        assert_eq!(allowed.as_array().unwrap().len(), 2);
        assert!(allowed.as_array().unwrap().contains(&json!(result)));
        assert!(allowed.as_array().unwrap().contains(&json!(derivation)));
        assert_eq!(compiler.state["pending_reviews"], json!([]));
        let rereview = compiler.state["rereview"].as_array().unwrap();
        assert_eq!(rereview.len(), 2);
        for id in ["R", "D"] {
            assert!(rereview.contains(&json!(format!("{model}#{id}"))));
        }
    }

    fn assert_shared_source_packet(text: &str) {
        let heading = "## 共享原文附录";
        assert_eq!(text.matches(heading).count(), 1, "{text}");
        let (parts, appendix) = text.split_once(heading).unwrap();
        let (_, first) = parts.split_once("[[K/1|a|a]]").unwrap();
        let (first, second) = first.split_once("[[K/1|a|b]]").unwrap();
        for (block, start, end) in [(first, "2", "4"), (second, "3", "5")] {
            assert!(block.contains("[S01]") && block.contains("z.md"), "{block}");
            assert!(block.contains(&format!("{start}-{end}")) || block.contains(&format!("{start}–{end}")), "{block}");
        }
        assert!(first.contains("[S02]") && second.contains("[S02]"), "{parts}");
        assert!(!parts.contains("shared-line") && !parts.contains("other-file"), "{parts}");
        assert!(appendix.find("[S01]").unwrap() < appendix.find("[S02]").unwrap(), "{appendix}");
        for line in ["shared-line-2", "shared-line-3", "shared-line-4", "shared-line-5", "other-file"] {
            assert_eq!(appendix.matches(line).count(), 1, "{appendix}");
        }
        assert!(!appendix.contains("outside-span"), "{appendix}");
        assert!(!appendix.contains("## 分卡") && !appendix.contains("## [["), "{appendix}");
    }

    #[test]
    fn fill_derive_and_empirical_review_share_overlapping_sources_in_first_reference_order() {
        for kind in ["fill", "derive", "empirical"] {
            let work = tempfile::tempdir().unwrap();
            std::fs::write(work.path().join("z.md"), "outside-span\nshared-line-2\nshared-line-3\nshared-line-4\nshared-line-5\noutside-span\n").unwrap();
            std::fs::write(work.path().join("a.md"), "other-file\n").unwrap();
            let mut parts = [
                json!({"id": "A", "line": "main", "facet": "数据", "src": ["z.md:2-4", "a.md:1"]}),
                json!({"id": "B", "line": "main", "facet": "设计", "src": ["z.md:3-5", "a.md:1-1"]}),
            ];
            if kind == "derive" {
                for part in &mut parts {
                    part["facet"] = json!("推导");
                    part["derive"] = json!(true);
                    part["to"] = json!("$x=1$");
                }
            }
            let level = if kind == "empirical" { "empirical" } else { "formal" };
            let mut compiler = packet_fixture(work.path(), level, &parts);
            let job = match kind {
                "fill" => {
                    let plan = compiler.plan(BUILD_HEAD).unwrap();
                    compiler.fill_job(BUILD_HEAD, &plan, &parts).unwrap()
                }
                "derive" => {
                    compiler.state["models"][BUILD_HEAD]["derive"] = json!(["A", "B"]);
                    compiler.step_derive().unwrap();
                    compiler.last_out.as_ref().unwrap()["jobs"][0].clone()
                }
                _ => compiler.evidence_review_jobs(BUILD_HEAD).unwrap().remove(0),
            };
            assert_shared_source_packet(&packet_markdown(&compiler, &job));
        }
    }

    #[test]
    fn source_lines_keep_complete_long_tables_with_caption_headers_and_notes() {
        let work = tempfile::tempdir().unwrap();
        let compiler = packet_fixture(work.path(), "empirical", &[]);
        let table = format!(
            "表 1. 样本\n<table>\n<tr><th>列标题</th></tr>\n<tr><td>{}末行</td></tr>\n</table>\n注：标准误按企业聚类。",
            "𠀀".repeat(6200),
        );
        std::fs::write(work.path().join("table.md"), &table).unwrap();
        for span in ["table.md:1-6", "table.md:4-4"] {
            let source = compiler.source_lines(&[&json!(span)]).unwrap().replace("\r\n", "\n");
            assert!(!source.contains("……"), "{span}: source was truncated");
            assert!(source.contains(&table), "{span}: incomplete table");
        }
    }

    #[test]
    fn source_lines_expand_interior_equation_spans_and_keep_later_references() {
        let work = tempfile::tempdir().unwrap();
        let compiler = packet_fixture(work.path(), "formal", &[]);
        let equation = "$$\n\\begin{aligned}\nx &= y + z \\\\\ny &= 2z\n\\end{aligned}\n$$";
        std::fs::write(work.path().join("eq.md"), format!("before\n{equation}\nafter")).unwrap();
        std::fs::write(work.path().join("next.md"), "next passage").unwrap();
        let refs = json!(["eq.md:4-4", "next.md:1"]);
        let source = compiler.source_lines(&crate::ps::list(&refs)).unwrap().replace("\r\n", "\n");
        assert!(source.contains(equation), "{source}");
        assert!(source.contains("next passage"), "{source}");
        assert!(!source.contains("before") && !source.contains("after"), "{source}");
    }

    #[test]
    fn source_lines_diagnose_missing_malformed_and_out_of_bounds_references() {
        let work = tempfile::tempdir().unwrap();
        let compiler = packet_fixture(work.path(), "formal", &[]);
        std::fs::write(work.path().join("short.md"), "one line\n").unwrap();
        for span in ["absent.md:2-4", "short.md:bad", "short.md:2-3", "short.md:1-8", "short.md:3-1"] {
            let result = compiler.source_lines(&[&json!(span)]);
            let diagnostic = match result {
                Err(err) => format!("{err:#}"),
                Ok(text) => text,
            };
            let (file, range) = span.split_once(':').unwrap();
            assert!(diagnostic.contains(file), "{span}: {diagnostic}");
            for coordinate in range.split('-') {
                assert!(diagnostic.contains(coordinate), "{span}: {diagnostic}");
            }
            assert!(
                ["missing", "invalid", "outside", "bounds", "找不到", "无效", "越界", "缺失", "超出", "错误"]
                    .iter().any(|reason| diagnostic.to_lowercase().contains(reason)),
                "{span}: expected an explicit reason, got {diagnostic}",
            );
        }
    }

    fn pinned_packet_fixture(work: &std::path::Path, derive: bool) -> super::Compiler {
        let source = "前提\n$$x = a \\tag{7}$$\n结论\n$$y = b \\tag{8}$$\n$$z = c \\tag{9}$$\n";
        let other = "$$x = wrong \\tag{7}$$";
        std::fs::write(work.join("s01.md"), source).unwrap();
        std::fs::write(work.join("s02.md"), other).unwrap();
        let mut parts = [
            json!({"id": "A", "line": "main", "facet": "设定", "src": ["s01.md:1"], "inventory_ref": "eq:s01:1"}),
            json!({"id": "B", "line": "main", "facet": "结果", "src": ["s01.md:4"], "inventory_refs": ["eq:s01:1"]}),
        ];
        if derive {
            for part in &mut parts {
                part["facet"] = json!("推导");
                part["derive"] = json!(true);
                part["from"] = json!(r"$$x = a \tag{7}$$");
                part["to"] = json!(r"$$z = c \tag{9}$$");
            }
            parts[0].as_object_mut().unwrap().remove("inventory_ref");
            parts[1].as_object_mut().unwrap().remove("inventory_refs");
        }
        let mut compiler = packet_fixture(work, "formal", &parts);
        if derive {
            compiler.state["models"][BUILD_HEAD]["derive"] = json!(["A", "B"]);
        }
        let first = super::super::inventory::extract_file(source, "s01.md");
        let second = super::super::inventory::extract_file(other, "s02.md");
        let mut inventory = json!({
            "schema_version": 1, "model": BUILD_HEAD, "files": [first, second],
            "equations": first["equations"], "items": [], "obligations": [],
        });
        inventory["equations"].as_array_mut().unwrap().extend(second["equations"].as_array().unwrap().iter().cloned());
        let path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("inventory.json");
        std::fs::write(path, inventory.to_string()).unwrap();
        compiler
    }

    #[test]
    fn fill_pins_explicit_and_intersecting_equations_and_reuses_their_ids() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = pinned_packet_fixture(work.path(), false);
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let job = compiler.fill_job(BUILD_HEAD, &plan, plan["parts"].as_array().unwrap()).unwrap();
        let text = packet_markdown(&compiler, &job);
        let body = text.split("## 共享原文附录").next().unwrap();
        let (first, second) = body.split_once("## 分卡 2").unwrap();
        assert!(first.contains("### 固定原式") && first.contains("[eq:s01:1]"), "{first}");
        assert!(first.contains("s01.md") && first.contains("2") && first.contains(r"$$x = a \tag{7}$$"), "{first}");
        assert!(second.contains("[eq:s01:1]") && second.contains("[eq:s01:2]"), "{second}");
        assert!(second.contains(r"$$y = b \tag{8}$$"), "{second}");
        assert_eq!(body.matches(r"$$x = a \tag{7}$$").count(), 1, "{body}");
        assert!(!body.contains("[eq:s01:3]") && !body.contains("wrong"), "{body}");
    }

    #[test]
    fn derive_pins_from_and_to_tags_only_in_the_assigned_source_file() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = pinned_packet_fixture(work.path(), true);
        compiler.step_derive().unwrap();
        let job = &compiler.last_out.as_ref().unwrap()["jobs"][0];
        let text = packet_markdown(&compiler, job);
        let (first, second) = text.split_once("## 分卡 2").unwrap();
        let pinned = first.split_once("### 固定原式");
        assert!(pinned.is_some(), "{first}");
        let pinned = pinned.unwrap().1;
        for (id, tex) in [("[eq:s01:1]", r"$$x = a \tag{7}$$"), ("[eq:s01:3]", r"$$z = c \tag{9}$$")] {
            assert!(pinned.contains(id) && pinned.contains(tex), "{pinned}");
            assert!(second.contains(id), "{second}");
        }
        assert!(!text.contains("[eq:s02:1]") && !text.contains("wrong"), "{text}");
        assert!(second.contains("[eq:s01:2]"), "{second}");
    }

    #[test]
    fn fill_and_derive_check_headers_validate_the_exact_job_in_its_staging_folder() {
        let work = tempfile::tempdir().unwrap();
        let root = work.path().join("model work");
        for derive in [false, true] {
            let dir = root.join(if derive { "derive" } else { "fill" });
            std::fs::create_dir_all(&dir).unwrap();
            let mut compiler = pinned_packet_fixture(&dir, derive);
            let job = if derive {
                compiler.step_derive().unwrap();
                compiler.last_out.as_ref().unwrap()["jobs"][0].clone()
            } else {
                let plan = compiler.plan(BUILD_HEAD).unwrap();
                compiler.fill_job(BUILD_HEAD, &plan, plan["parts"].as_array().unwrap()).unwrap()
            };
            let text = packet_markdown(&compiler, &job);
            let check = text.lines().find_map(|line| line.strip_prefix("CHECK: ")).unwrap();
            let id = job["id"].as_str().unwrap();
            assert!(check.contains("zt-digest model -Step validate"), "{check}");
            assert!(check.contains(&format!("-Work \"{}\"", compiler.p.work)), "{check}");
            assert!(check.contains(&format!("-Staging \"{}\"", compiler.p.staging)), "{check}");
            assert!(check.contains(&format!("-Job \"{id}\"")) || check.contains(&format!("-Job {id}")), "{check}");
            assert!(!check.contains("-Plan"), "{check}");
        }
    }

    #[test]
    fn validate_requires_exactly_one_of_plan_or_job_before_archive_reads() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = packet_fixture(work.path(), "formal", &[]);
        compiler.p.step = "validate".into();
        let plan = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("plan.json");
        std::fs::write(&plan, json!({"model": BUILD_HEAD, "status": "skip"}).to_string()).unwrap();
        let reads = std::rc::Rc::new(std::cell::Cell::new(0));
        let observed = reads.clone();
        compiler.archive_call = Some(Box::new(move |_, _| {
            observed.set(observed.get() + 1);
            Ok(json!({"level": "formal", "parts": []}))
        }));
        for both in [false, true] {
            if both {
                compiler.p.plan = plan.to_str().unwrap().to_owned();
                compiler.p.job = "K_1_a:f01".into();
            }
            let result = compiler.step_validate();
            assert!(result.is_err(), "ambiguous validate arguments: {result:?}");
            let error = result.unwrap_err().to_string();
            assert!(error.contains("Plan") && error.contains("Job"), "{error}");
            assert_eq!(reads.get(), 0);
        }
    }

    #[test]
    fn validate_job_reports_formal_proof_dependencies_endpoints_and_unknown_hypotheses() {
        let work = tempfile::tempdir().unwrap();
        let mut derivation = json!({"id": "B", "line": "side", "of": "R", "facet": "推导：倍增",
            "title": "倍增关系的推导", "derive": true, "to": "$$y = 4$$"});
        let setting = json!({"id": "A", "line": "main", "facet": "设定", "title": "基础参数"});
        let result = json!({"id": "R", "line": "main", "facet": "结果：倍增", "title": "倍增关系"});
        let mut compiler = packet_fixture(work.path(), "formal", &[setting.clone(), result.clone(), derivation.clone()]);
        let at = "K/1|a|b|1";
        compiler.state["models"][BUILD_HEAD]["ids"] = json!({"A": "K/1|a|a", "B": at, "R": "K/1|a|b"});
        compiler.state["models"][BUILD_HEAD]["main"] = json!(["A", "R"]);
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["B"]);
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "倍增模型", "body": "**陈述**\n- (H1) 基础参数为正。"},
            "level": "formal",
            "parts": [
                {"address": "K/1|a|a", "facet": "设定", "title": "基础参数", "body": "**设定**\n- (H1) $x = 2$。"},
                {"address": at, "facet": "推导：倍增", "title": "倍增关系的推导", "body": "待写"},
                {"address": "K/1|a|b", "facet": "结果：倍增", "title": "倍增关系", "body": "**陈述**\n倍增量为 $y = 4$。"},
            ],
            "build": {"level": "formal", "setting": "K/1|a|a", "order": [
                {"address": "K/1|a|a", "line": "main"}, {"address": "K/1|a|b", "line": "main"},
                {"address": at, "line": "side"},
            ]},
        }));
        let derive = compiler.new_job(BUILD_HEAD, "d", vec![json!("B")], "", "").unwrap();
        let fill = compiler.new_job(BUILD_HEAD, "f", vec![json!("B")], "", "").unwrap();
        let plan_path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("plan.json");
        let body = |start: &str, endpoint: &str| format!(
            "目的：求出倍增量。\n\n**思路**\n把参数代入倍增关系。\n\n**起点**\n- {start}\n\n**步骤**\n1. 将基础参数代入 $y = 2x$。\n   说明：倍增关系把参数乘以二。\n\n**结果**\n$$y = {endpoint}$$\n\n**解读**\n倍增量由基础参数决定。"
        );
        let validate = |compiler: &mut super::Compiler, start: &str, endpoint: &str, job: &super::Value| {
            live.borrow_mut()["parts"][1]["body"] = json!(body(start, endpoint));
            validation_output(compiler, job)
        };
        let write_plan = |compiler: &mut super::Compiler, part: &super::Value| {
            let plan = json!({"model": BUILD_HEAD, "level": "formal", "parts": [setting, result, part]});
            std::fs::write(&plan_path, plan.to_string()).unwrap();
            compiler.plans.clear();
        };
        let mut missed = Vec::new();

        // A first Side derivation can start from either an explicit formula or a rests-on Card.
        derivation["from"] = json!("$x = 2$");
        write_plan(&mut compiler, &derivation);
        let from_only = validate(&mut compiler, "基础参数满足 $x = 2$。", "4", &derive);
        assert_eq!(from_only.lines().last(), Some("faults: 0"), "{from_only}");
        let missing_from = validate(&mut compiler, "基础参数为正。", "4", &derive);
        if !missing_from.lines().any(|line| line.contains(at) && line.replace(' ', "").contains("x=2")
            && (line.contains("起点") || line.contains("from")))
        {
            missed.push(("missing planned starting equation", missing_from));
        }

        derivation.as_object_mut().unwrap().remove("from");
        derivation["rests"] = json!([["A", "以基础参数为前提"]]);
        write_plan(&mut compiler, &derivation);
        let start = "依赖 [[K/1|a|a]]：基础参数满足 $x = 2$。";
        let rests_only = validate(&mut compiler, start, "4", &derive);
        assert_eq!(rests_only.lines().last(), Some("faults: 0"), "{rests_only}");

        for (fault, report, reference, labels) in [
            ("missing rests-on Link", validate(&mut compiler, "基础参数满足 $x = 2$。", "4", &derive), "K/1|a|a", &["起点", "依赖", "rests"][..]),
            ("wrong endpoint", validate(&mut compiler, start, "6", &derive), "y=4", &["结果", "终点", "endpoint", "`to`"]),
            ("unknown hypothesis", validate(&mut compiler, "依赖 [[K/1|a|a]]：由 (H9) 得 $x = 2$。", "4", &derive), "H9", &["假设", "hypothesis", "hypotheses"]),
        ] {
            if !report.lines().any(|line| line.contains(at) && line.replace(' ', "").contains(reference)
                && labels.iter().any(|label| line.to_lowercase().contains(*label)))
            {
                missed.push((fault, report));
            }
        }
        derivation["from"] = json!("$x = 2$");
        write_plan(&mut compiler, &derivation);
        for valid in ["基础参数满足 $x = 2$。", "依赖 [[K/1|a|a]]：基础参数给出倍增关系的起点。"] {
            let report = validate(&mut compiler, valid, "4", &derive);
            assert_eq!(report.lines().last(), Some("faults: 0"), "{report}");
        }
        live.borrow_mut()["parts"][1]["body"] = json!("待写");
        let unfinished_fill = validation_output(&mut compiler, &fill);
        assert_eq!(unfinished_fill.lines().last(), Some("faults: 0"), "{unfinished_fill}");
        assert!(missed.is_empty(), "missing pre-R1 proof diagnostics: {missed:?}");
    }

    #[test]
    fn validate_job_resolves_hypotheses_from_the_owning_or_cited_result() {
        let work = tempfile::tempdir().unwrap();
        let owner = "K/1|a|a";
        let other = "K/1|a|b";
        let first = "K/1|a|a|1";
        let continuation = "K/1|a|a|2";
        let citing = "K/1|a|b|1";
        let parts = [
            json!({"id": "R", "line": "main", "facet": "结果：倍增"}),
            json!({"id": "Q", "line": "main", "facet": "结果：边界"}),
            json!({"id": "D", "line": "side", "of": "R", "facet": "推导：倍增", "derive": true}),
            json!({"id": "E", "line": "side", "after": "D", "facet": "推导：倍增", "derive": true}),
            json!({"id": "F", "line": "side", "of": "Q", "facet": "推导：倍增", "derive": true}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.state["models"][BUILD_HEAD]["ids"] = json!({"R": owner, "Q": other, "D": first, "E": continuation, "F": citing});
        compiler.state["models"][BUILD_HEAD]["main"] = json!(["R", "Q"]);
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["D", "E", "F"]);
        let body = "目的：求出倍增量。\n\n**思路**\n把参数代入倍增关系。\n\n**起点**\n- 由 (H1) 得 $x = 2$。\n\n**步骤**\n1. 将参数代入 $y = 2x$。\n   说明：倍增关系把参数乘以二。\n\n**结果**\n$$y = 4$$\n\n**解读**\n倍增量由基础参数决定。";
        let citing_body = body.replace("由 (H1) 得", &format!("见 [[{owner}]] 的 (H1)，得"));
        let live = live_packet_archive(&mut compiler, json!({
            "head": {"address": BUILD_HEAD, "title": "倍增模型", "body": "本模型研究倍增关系。"},
            "level": "formal",
            "parts": [
                {"address": owner, "facet": "结果：倍增", "body": "**陈述**\n- (H1) 基础参数为二。"},
                {"address": other, "facet": "结果：边界", "body": "**陈述**\n- (H9) 边界参数为零。"},
                {"address": first, "facet": "推导：倍增", "title": "倍增关系的推导", "body": body},
                {"address": continuation, "facet": "推导：倍增", "title": "倍增关系的推导", "body": body},
                {"address": citing, "facet": "推导：倍增", "title": "倍增关系的推导", "body": citing_body},
            ],
            "build": {"level": "formal"},
        }));
        let job = compiler.new_job(BUILD_HEAD, "d", vec![json!("D"), json!("E"), json!("F")], "", "").unwrap();
        let valid = validation_output(&mut compiler, &job);
        assert_eq!(valid.lines().last(), Some("faults: 0"), "{valid}");

        live.borrow_mut()["parts"][2]["body"] = json!(body.replace("(H1)", "(H9)"));
        let invalid = validation_output(&mut compiler, &job);
        assert!(invalid.lines().any(|line| line.starts_with(first) && line.contains("未声明的假设 (H9)")), "{invalid}");
    }

    #[test]
    fn validate_job_reads_assigned_cards_without_consuming_state_or_rewriting_the_plan() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "line": "main", "facet": "设定", "title": "价格"}),
            json!({"id": "B", "line": "main", "facet": "推导", "derive": true, "to": "$x=1$"}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["B"]);
        let plan = compiler.plan(BUILD_HEAD).unwrap();
        let job = compiler.fill_job(BUILD_HEAD, &plan, &parts[..1]).unwrap();
        compiler.p.step = "validate".into();
        compiler.p.job = job["id"].as_str().unwrap().to_owned();
        compiler.save_state().unwrap();
        let state = compiler.state.clone();
        let saved = std::fs::read(&compiler.state_file).unwrap();
        let plan_path = std::path::PathBuf::from(compiler.dir(BUILD_HEAD)).join("plan.json");
        let original_plan = std::fs::read(&plan_path).unwrap();
        let reads = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let observed = reads.clone();
        compiler.archive_call = Some(Box::new(move |tool, args| {
            observed.borrow_mut().push((tool.to_owned(), args["at"].clone()));
            let head = json!({"address": BUILD_HEAD, "title": "价格模型", "body": "价格随需求变动。", "type": "model", "level": "formal"});
            let part = json!({"address": "K/1|a|a", "title": "价格", "facet": "设定", "body": "需求增加时，价格上升。", "type": "model"});
            match tool {
                "get_model" => Ok(json!({"head": head, "level": "formal", "parts": [
                    part, {"address": "K/1|a|b", "facet": "推导", "body": "待写"}
                ], "build": {"level": "formal"}})),
                "get_card" if args["at"] == BUILD_HEAD => Ok(head),
                "get_card" if args["at"] == "K/1|a|a" => Ok(part),
                _ => panic!("unexpected archive access: {tool} {args}"),
            }
        }));
        let result = compiler.step_validate();
        assert!(result.is_ok(), "job validation must dispatch without -Plan: {result:?}");
        assert!(reads.borrow().iter().any(|(tool, at)| tool == "get_model" || at == "K/1|a|a"));
        assert_eq!(compiler.state, state);
        assert_eq!(std::fs::read(&compiler.state_file).unwrap(), saved);
        assert_eq!(std::fs::read(&plan_path).unwrap(), original_plan);
    }

    fn repair_packet(job: &super::Value, expected: &[&str]) -> String {
        let files = job["files"].as_array().expect("repair files");
        assert_eq!(files.len(), 1, "{job}");
        let path = std::path::Path::new(files[0].as_str().unwrap());
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("follow-") && name.ends_with(".md"), "{name}");
        if let Some(fallback) = job["fallback"].as_array() {
            assert!(fallback.contains(&files[0]), "{job}");
            assert!(fallback.iter().all(|f| !f.as_str().unwrap().contains("job-")), "{job}");
        }
        let note = std::fs::read_to_string(path).unwrap();
        for header in ["HELPER:", "CHECK:", "ALLOW:", "LIMITS:", "模型卡: [[K/1|a]]"] {
            assert!(note.lines().any(|line| line.starts_with(header)), "missing {header}: {note}");
        }
        let allow = note.lines().find_map(|line| line.strip_prefix("ALLOW: ")).unwrap();
        assert_eq!(std::path::Path::new(allow), path.with_extension("allow.txt").as_path());
        let allowed = std::fs::read_to_string(allow).unwrap();
        assert_eq!(allowed.lines().count(), expected.len(), "{allowed}");
        assert!(allowed.lines().all(|at| expected.contains(&at)), "{allowed}");
        note
    }

    #[test]
    fn fix_repair_uses_live_owned_targets_and_only_relevant_read_only_evidence() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = pinned_packet_fixture(work.path(), false);
        compiler.p.step = "split".into();
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        let path = dir.join("plan.json");
        let mut plan = crate::util::read_json(path.to_str().unwrap()).unwrap();
        plan["parts"][1]["rests"] = json!([["A", "前提"], ["A", "同一前提"]]);
        plan["parts"].as_array_mut().unwrap().extend([
            json!({"id": "C", "facet": "定义", "src": ["s01.md:5"]}),
            json!({"id": "T", "take": "Other/1|a"}),
        ]);
        std::fs::write(&path, plan.to_string()).unwrap();
        compiler.state["models"][BUILD_HEAD]["ids"]["C"] = json!("K/1|a|c");
        compiler.state["models"][BUILD_HEAD]["ids"]["T"] = json!("Other/1|a");
        let historical = dir.join("job-f01.allow.txt");
        let original = "K/1|a\nK/1|a|a\nK/1|a|old\nK/1|a|c\nOther/1|a\n";
        std::fs::write(&historical, original).unwrap();
        compiler.state["jobs"]["writer"] = json!({
            "model": BUILD_HEAD, "round": "f", "ids": ["A", "B", "C"],
            "addresses": [BUILD_HEAD, "K/1|a|a", "K/1|a|old", "K/1|a|c"],
            "file": dir.join("job-f01.md"), "allow": historical,
        });
        compiler.archive_call = Some(Box::new(|tool, args| {
            let cards = json!([
                {"address": "K/1|a|a", "title": "设定", "body": "PREMISE-LIVE"},
                {"address": "K/1|a|b", "title": "预览标题", "body": "PREVIEW"},
                {"address": "K/1|a|c", "title": "定义", "body": "UNRELATED-LIVE"},
                {"address": "Other/1|a", "title": "借用", "body": "BORROWED-LIVE"},
            ]);
            match tool {
                "get_model" => Ok(json!({"head": {"address": BUILD_HEAD}, "parts": cards,
                    "relations": [{"from": "K/1|a|b", "to": "K/1|a|a", "kind": "rests-on"}],
                    "build": {"level": "formal", "order": []}})),
                "get_card" if args["at"] == "K/1|a|b" => Ok(json!({
                    "address": "K/1|a|b", "title": "结果：准确标题", "body": "TARGET-LIVE",
                    "type": "model", "facet": "结果：命题 1", "emphasis": "core", "bibtex": "exact metadata",
                })),
                "get_card" => Ok(cards.as_array().unwrap().iter()
                    .find(|card| card["address"] == args["at"]).cloned().unwrap_or_default()),
                _ => panic!("unexpected repair call: {tool}"),
            }
        }));
        let mut follow = crate::ps::CiMap::new();
        super::add_follow(&mut follow, super::Follow {
            model: BUILD_HEAD.into(), job: Some("writer".into()), ids: vec!["B".into()],
            cards: vec!["K/1|a|b".into(), "Other/1|a".into()],
            text: "## 修正：[[K/1|a|b]]\n\n核对条件 x > 0。\n".into(),
            fault_kinds: Vec::new(),
        });
        let jobs = compiler.follow_jobs(&follow).unwrap();
        assert_eq!(jobs.len(), 1);
        let note = repair_packet(&jobs[0], &["K/1|a|b"]);
        assert!(note.contains("## 修正：[[K/1|a|b]]") && note.contains("核对条件 x > 0。"), "{note}");
        assert!(note.contains("### 当前正文") && note.contains("TARGET-LIVE"), "{note}");
        let authored = json!({
            "address": "K/1|a|b", "title": "结果：准确标题", "body": "TARGET-LIVE",
            "type": "model", "facet": "结果：命题 1", "emphasis": "core", "bibtex": "exact metadata",
        });
        assert!(note.contains("title: 结果：准确标题"), "{note}");
        assert!(note.contains(&format!("base_fingerprint: {}", crate::calls::authored_fingerprint(&authored))), "{note}");
        assert!(note.contains("本任务内嵌快照是修复的起点") && note.contains("无需用 get_card 或 get_cards"), "{note}");
        assert!(note.contains("zt-digest call - -Allow <ALLOW> -OperationPrefix <run>/<unit>/<revision>/<step>"), "{note}");
        assert!(note.contains("复用同一个前缀") && note.contains("提高 revision") && note.contains("不得含尝试次数"), "{note}");
        let follow_files = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().path())
            .filter(|path| path.file_name().unwrap().to_string_lossy().starts_with("follow-"))
            .collect::<Vec<_>>();
        let packet = std::path::Path::new(jobs[0]["files"][0].as_str().unwrap());
        assert_eq!(follow_files.len(), 2, "{follow_files:?}");
        assert!(follow_files.contains(&packet.to_path_buf()) && follow_files.contains(&packet.with_extension("allow.txt")));
        assert!(note.contains("## 只读依赖") && note.contains("## 固定原式与原文"), "{note}");
        assert_eq!(note.matches("PREMISE-LIVE").count(), 1, "{note}");
        assert!(note.contains("[eq:s01:2]") && note.contains(r"$$y = b \tag{8}$$"), "{note}");
        assert!(!note.contains("UNRELATED-LIVE") && !note.contains("[eq:s01:3]"), "{note}");
        assert_eq!(std::fs::read_to_string(historical).unwrap(), original);

        compiler.p.step = "close".into();
        let close = compiler.follow_jobs(&follow).unwrap();
        let close_packet = repair_packet(&close[0], &["K/1|a|b"]);
        assert!(close[0]["id"].as_str().unwrap().contains(":mc"));
        assert!(close_packet.contains("title: 结果：准确标题") && close_packet.contains("TARGET-LIVE"), "{close_packet}");
        assert!(close_packet.contains(&crate::calls::authored_fingerprint(&authored)) && close_packet.contains("-OperationPrefix"), "{close_packet}");
    }

    #[test]
    fn r2_formal_reasons_are_classified_for_evaluation() {
        for (reason, expected) in [
            ("Division requires strict positivity", "missing_positivity"),
            ("循环地把 iff 当作前提", "circular_iff"),
            ("Same decision maker is needed for the modal inference", "modal_scope"),
            ("Differentiability fails at the boundary", "boundary_regularity"),
            ("Notation drift between equations", "notation_drift"),
            ("The cited theorem has another restriction", "other"),
        ] {
            assert_eq!(super::r2_formal_defect(reason), expected, "{reason}");
        }
    }

    #[test]
    fn split_repair_preserves_historical_allow_and_scopes_the_new_piece() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = packet_fixture(work.path(), "concept", &[
            json!({"id": "A", "line": "main", "facet": "机制", "title": "价格"}),
            json!({"id": "B", "line": "main", "facet": "结论", "title": "需求"}),
        ]);
        compiler.p.step = "split".into();
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        let allow = dir.join("job-f01.allow.txt");
        let original = "K/1|a\nK/1|a|a\nK/1|a|b\n";
        std::fs::write(&allow, original).unwrap();
        compiler.state["jobs"]["writer"] = json!({
            "model": BUILD_HEAD, "round": "f", "ids": ["A", "B"],
            "addresses": [BUILD_HEAD, "K/1|a|a", "K/1|a|b"],
            "file": dir.join("job-f01.md"), "allow": allow,
        });
        let hash = super::Compiler::file_hash(dir.join("plan.json").to_str().unwrap()).unwrap();
        let key = compiler.part_op_key(BUILD_HEAD, &hash, "split-place", "A~2");
        compiler.state["models"][BUILD_HEAD]["ops"][&key] = json!({
            "part_id": "A~2", "complete": true, "address": "K/1|a|a|1",
        });
        compiler.archive_call = Some(Box::new(|tool, args| {
            let at = args["at"].as_str().unwrap_or_default();
            match tool {
                "get_card" => {
                    let body = match at {
                        "K/1|a|a" => "价格变动。".to_string(),
                        "K/1|a|a|1" => "依赖上一步 [[K/1|a|a]]：本卡接着上一张卡写。\n\n待写".to_string(),
                        _ => "需求变动。".to_string(),
                    };
                    Ok(json!({"address": at, "facet": "机制", "title": "价格", "body": body, "text": body}))
                }
                "get_model" => Ok(json!({"head": {"address": BUILD_HEAD}, "parts": [], "build": {"order": []}})),
                _ => panic!("unexpected split replay call: {tool}"),
            }
        }));
        let repair = compiler.split_part(BUILD_HEAD, "A", 2, &[], &json!("过长")).unwrap();
        assert_eq!(std::fs::read_to_string(&allow).unwrap(), original);
        let mut follow = crate::ps::CiMap::new();
        super::add_follow(&mut follow, repair);
        let jobs = compiler.follow_jobs(&follow).unwrap();
        let note = repair_packet(&jobs[0], &["K/1|a|a", "K/1|a|a|1"]);
        assert!(note.contains("### 拆分要求") && note.contains("过长"), "{note}");
        assert!(note.contains("### 当前正文") && note.contains("价格变动。"), "{note}");
        assert_eq!(std::fs::read_to_string(allow).unwrap(), original);
    }

    #[test]
    fn empirical_reviewers_are_never_selected_as_repair_writers() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = empirical_review_compiler(work.path(), "close");
        compiler.state["jobs"]["reviewer"] = json!({
            "round": "e", "model": BUILD_HEAD, "ids": ["A", "B"],
        });
        compiler.state["jobs"]["author"] = json!({
            "round": "f", "model": BUILD_HEAD, "ids": ["A"],
        });
        assert_eq!(compiler.find_job(BUILD_HEAD, "A").as_deref(), Some("author"));
        assert_eq!(compiler.find_job(BUILD_HEAD, "B"), None);
    }

    fn selective_review_fixture(work: &std::path::Path, changed: bool) -> super::Compiler {
        let parts = [
            json!({"id": "S", "facet": "设定"}),
            json!({"id": "C", "facet": "判据：最优选择"}),
            json!({"id": "D1", "facet": "推导", "derive": true, "src": ["proof.md:1"]}),
            json!({"id": "D2", "facet": "推导", "derive": true, "src": ["proof.md:1"]}),
            json!({"id": "R", "facet": "结果：命题", "rests": [["C", "按判据"]], "src": ["claims.md:1-2"]}),
            json!({"id": "A", "facet": "论证：命题", "rests": [["C", "按判据"]], "src": ["claims.md:2-3"]}),
        ];
        let mut compiler = packet_fixture(work, "formal", &parts);
        compiler.p.step = "review".into();
        compiler.p.independent_review = true;
        compiler.p.changed = changed;
        compiler.state["models"][BUILD_HEAD]["ids"] = json!({
            "S": "K/1|a|s", "C": "K/1|a|c", "D1": "K/1|a|d", "D2": "K/1|a|e",
            "R": "K/1|a|r", "A": "K/1|a|a",
        });
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["D1", "D2"]);
        if changed {
            compiler.state["models"][BUILD_HEAD]["status"] = json!("reviewed");
            compiler.state["rereview"] = json!(["K/1|a#R", "K/1|a#A"]);
        }
        std::fs::write(work.join("proof.md"), "PURE-ALGEBRA-PROSE").unwrap();
        std::fs::write(work.join("claims.md"), "RESULT-SOURCE\nSHARED-SOURCE\nARGUMENT-SOURCE").unwrap();
        compiler
    }

    fn selective_review_model(_: &mut super::Compiler, _: &super::Value) -> anyhow::Result<super::Value> {
        let parts = json!([
            {"address": "K/1|a|s", "facet": "设定", "body": "NEIGHBOR-BODY"},
            {"address": "K/1|a|c", "facet": "判据：最优选择", "body": "CRITERION-BODY"},
            {"address": "K/1|a|d", "facet": "推导", "body": "DERIVE-ONE"},
            {"address": "K/1|a|e", "facet": "推导", "body": "DERIVE-TWO"},
            {"address": "K/1|a|r", "facet": "结果：命题", "body": "RESULT-BODY"},
            {"address": "K/1|a|a", "facet": "论证：命题", "body": "ARGUMENT-BODY"},
        ]);
        Ok(json!({
            "level": "formal", "parts": parts,
            "relations": [
                {"from": "K/1|a|r", "to": "K/1|a|c", "kind": "rests-on"},
                {"from": "K/1|a|a", "to": "K/1|a|c", "kind": "rests-on"},
            ],
            "build": {"order": parts, "chains": [
                {"parts": ["K/1|a|d"], "after": "K/1|a|s", "before": "K/1|a|r"},
                {"parts": ["K/1|a|e"], "after": "K/1|a|s", "before": "K/1|a|r"},
            ]},
        }))
    }

    #[test]
    fn independent_formal_review_deduplicates_neighbors_and_excludes_assigned_targets() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = selective_review_fixture(work.path(), false);
        compiler.step_review(selective_review_model).unwrap();
        let job = &compiler.last_out.as_ref().unwrap()["jobs"][0];
        assert_eq!(job["addresses"], json!(["K/1|a|d", "K/1|a|e", "K/1|a|r", "K/1|a|a"]));
        let text = std::fs::read_to_string(job["files"][2].as_str().unwrap()).unwrap();
        for body in ["NEIGHBOR-BODY", "RESULT-BODY", "ARGUMENT-BODY", "DERIVE-ONE", "DERIVE-TWO"] {
            assert_eq!(text.matches(body).count(), 1, "{body}: {text}");
        }
        assert!(!text.contains("链之后的分卡（它用推导的结果）：[[K/1|a|r]]"), "{text}");
    }

    #[test]
    fn formal_review_shares_claim_sources_and_keeps_criterion_out_of_verdict_targets() {
        for changed in [false, true] {
            let work = tempfile::tempdir().unwrap();
            let mut compiler = selective_review_fixture(work.path(), changed);
            compiler.step_review(selective_review_model).unwrap();
            let job = &compiler.last_out.as_ref().unwrap()["jobs"][0];
            let text = std::fs::read_to_string(job["files"][2].as_str().unwrap()).unwrap();
            assert!(!text.contains("PURE-ALGEBRA-PROSE"), "{text}");
            for passage in ["RESULT-SOURCE", "SHARED-SOURCE", "ARGUMENT-SOURCE", "CRITERION-BODY"] {
                assert_eq!(text.matches(passage).count(), 1, "{passage}: {text}");
            }
            assert!(text.contains("[[K/1|a|c]]"), "{text}");
            assert!(!text.lines().any(|line| {
                (line.starts_with("## 推导分卡") || line.starts_with("- [[") || line.starts_with("## [["))
                    && line.contains("[[K/1|a|c]]")
            }), "{text}");
            let expected = if changed {
                json!(["K/1|a|r", "K/1|a|a"])
            } else {
                json!(["K/1|a|d", "K/1|a|e", "K/1|a|r", "K/1|a|a"])
            };
            assert_eq!(job["addresses"], expected);
            assert_eq!(compiler.state["pending_reviews"][0]["addresses"], expected);
        }
    }

    fn mock_close_snapshot(compiler: &mut super::Compiler, build: super::Value, parts: super::Value) {
        compiler.p.step = "close".into();
        // Isolate the snapshot/plan checks from the live zt-check gates.
        compiler.state["models"][BUILD_HEAD]["status"] = json!("failed");
        compiler.archive_call = Some(Box::new(move |tool, args| {
            let head = json!({"address": BUILD_HEAD, "title": "模型", "body": "HEAD-LIVE"});
            let model = json!({"head": head, "level": build["level"], "parts": parts, "build": build});
            match tool {
                "get_tree_models" => Ok(json!({
                    "tree": "K", "complete": true, "archive_revision": 42, "archive_identity": "fixture",
                    "missing": [], "models": [model], "head_cards": {(BUILD_HEAD): head},
                })),
                "get_model" => Ok(model),
                "get_card" if args["at"] == BUILD_HEAD => Ok(head),
                "get_card" => Ok(parts.as_array().unwrap().iter()
                    .find(|part| part["address"] == args["at"]).cloned().unwrap_or_default()),
                _ => panic!("unexpected close call: {tool}"),
            }
        }));
    }

    #[test]
    fn close_scopes_a_head_only_repair_even_when_the_fill_writer_owned_every_card() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = packet_fixture(work.path(), "concept", &[
            json!({"id": "A", "facet": "机制"}), json!({"id": "B", "facet": "结论"}),
        ]);
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        let allow = dir.join("job-f01.allow.txt");
        std::fs::write(&allow, "K/1|a\nK/1|a|a\nK/1|a|b\n").unwrap();
        compiler.state["jobs"]["writer"] = json!({
            "model": BUILD_HEAD, "round": "f", "ids": ["A", "B"],
            "addresses": [BUILD_HEAD, "K/1|a|a", "K/1|a|b"],
            "file": dir.join("job-f01.md"), "allow": allow,
        });
        mock_close_snapshot(&mut compiler, json!({
            "level": "concept", "order": [],
            "closure": [{"from": BUILD_HEAD, "to": "K/2|a", "note": "head dependency fault"}],
        }), json!([]));
        compiler.step_close().unwrap();
        let line = compiler.last_out.as_ref().unwrap();
        assert_eq!(line["jobs"].as_array().unwrap().len(), 1, "{line}");
        let note = repair_packet(&line["jobs"][0], &[BUILD_HEAD]);
        assert!(note.contains("head dependency fault") && note.contains("HEAD-LIVE"), "{note}");
    }

    #[test]
    fn close_distinguishes_attribution_from_justification_and_routes_support_to_claims() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = packet_fixture(work.path(), "formal", &[
            json!({"id": "A", "facet": "结果：命题一"}),
            json!({"id": "B", "facet": "结果：命题二"}),
            json!({"id": "C", "facet": "判据：选择"}),
            json!({"id": "R", "facet": "论证：命题三", "rests": [["C", "按判据"]]}),
        ]);
        compiler.state["models"][BUILD_HEAD]["ids"]["C"] = json!("K/1|a|c");
        compiler.state["models"][BUILD_HEAD]["ids"]["R"] = json!("K/1|a|r");
        compiler.state["rereview"] = json!(["K/2|a#D"]);
        let parts = json!([
            {"address": "K/1|a|a", "facet": "结果：命题一", "body": "**陈述**\n命题 1：在给定条件下，解具有唯一性。\n**为什么**\n理由。\n**依据**\n外部证明 [4]。"},
            {"address": "K/1|a|b", "facet": "结果：命题二", "body": "**陈述**\n条件。\n**为什么**\n理由。\n**依据**\n来源：第一章。"},
            {"address": "K/1|a|c", "facet": "判据：选择", "body": "选择判据。"},
            {"address": "K/1|a|r", "facet": "论证：命题三", "body": "论证。"},
        ]);
        mock_close_snapshot(&mut compiler, json!({
            "level": "formal", "order": parts,
            "result_unbound": [
                {"address": "K/1|a|a", "fix": "source attribution (来源：)"},
                {"address": "K/1|a|b", "fix": "a declared justification disposition in **依据**"},
            ],
            "criterion_unbound": [{"address": "K/1|a|c", "fix": "判据缺少条件"}],
        }), parts);
        compiler.step_close().unwrap();
        let saved = crate::util::read_json(&compiler.state_file).unwrap();
        let entries = saved["rereview"].as_array().unwrap();
        assert_eq!(entries.len(), 3, "{entries:?}");
        for key in ["K/2|a#D", "K/1|a#B", "K/1|a#R"] {
            assert!(entries.contains(&json!(key)), "{entries:?}");
        }
    }

    #[test]
    fn close_routes_substantive_fm3_faults_even_when_result_attribution_is_missing() {
        let work = tempfile::tempdir().unwrap();
        let cases = [
            ("A", "K/1|a|a", "命题 1：在给定条件下，解具有唯一性。", "外部证明 [4]。"),
            ("B", "K/1|a|b", "命题 2：在给定条件下，解随价格变化。", "外部证明 [4]。"),
            ("C", "K/1|a|c", "命题 3：解具有唯一性。", "外部证明 [4]。"),
            ("D", "K/1|a|d", "命题 4：解随价格变化。", "理由见正文。"),
        ];
        let plan: Vec<_> = cases.iter().map(|(id, _, _, _)| json!({"id": id, "facet": "结果：命题"})).collect();
        let mut compiler = packet_fixture(work.path(), "formal", &plan);
        let mut parts = Vec::new();
        let mut missing_sources = Vec::new();
        for (id, address, statement, basis) in cases {
            compiler.state["models"][BUILD_HEAD]["ids"][id] = json!(address);
            parts.push(json!({
                "address": address, "facet": "结果：命题",
                "body": format!("**陈述**\n{statement}\n\n**为什么**\n价格决定选择。\n\n**依据**\n{basis}"),
            }));
            missing_sources.push(json!({"address": address, "fix": "source attribution (来源：)"}));
        }
        let build = json!({"level": "formal", "order": parts, "result_unbound": missing_sources});
        let st = json!({"head": {"address": BUILD_HEAD}, "build": build, "parts": parts});
        let faults = compiler.formal_check(BUILD_HEAD, &st).unwrap();
        let combined = faults.iter().find(|fault| fault.address == "K/1|a|d").unwrap();
        for kind in ["logical_force", "conditions", "justification"] {
            assert!(combined.kinds.contains(&kind), "{:?}", combined.kinds);
        }
        mock_close_snapshot(&mut compiler, build, json!(parts));
        compiler.step_close().unwrap();
        assert_eq!(compiler.state["rereview"], json!(["K/1|a#B", "K/1|a#C", "K/1|a#D"]));
    }

    #[test]
    fn grouped_card_diagnostics_preserve_independent_substantive_kinds() {
        let address = "K/1|a|a";
        let own = std::collections::BTreeSet::from([address.to_owned()]);
        let diagnostics = [
            test_diagnostic(address, "R22", "bare_latex", "bare LaTeX"),
            test_diagnostic(address, "R14", "steps", "too many steps"),
            test_diagnostic(address, "R2", "sentence_length", "sentence too long"),
            test_diagnostic(address, "EM2", "no_value", "missing estimate"),
            test_diagnostic(address, "EM4", "missing_labels", "识别假设"),
            test_diagnostic(address, "FM3", "no_scope", "scope"),
            test_diagnostic(address, "FM3", "no_logical_force", "force"),
            test_diagnostic(address, "FM3", "local_proof_unlinked", "proof"),
            test_diagnostic(address, "FM3", "no_justification", "basis"),
        ];
        let faults = super::skip_shared_close_entries(BUILD_HEAD, &own, &diagnostics, false, false);
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].kinds, [
            "math", "derivation", "format", "empirical_content", "identification",
            "conditions", "logical_force", "justification",
        ]);
        assert!(faults[0].text.contains("R2 sentence too long"));
        assert!(faults[0].text.contains("FM3 proof") && faults[0].text.contains("FM3 basis"));

        let labels = [test_diagnostic(address, "EM2", "missing_labels", "missing estimate")];
        let faults = super::skip_shared_close_entries(BUILD_HEAD, &own, &labels, false, false);
        assert!(!faults[0].substantive());

        let cards = [(
            address.to_owned(),
            "结果：命题".to_owned(),
            "**陈述**\n命题 4：解随价格变化。\n\n**为什么**\n价格决定选择。\n\n**依据**\n理由见正文。".to_owned(),
            Vec::new(),
        )];
        let formal = super::super::formal::formal_faults_scoped(BUILD_HEAD, "", &cards, None);
        let (_, kinds, _) = formal.iter().find(|(at, _, _)| at == address).unwrap();
        for kind in ["logical_force", "conditions", "justification"] {
            assert!(kinds.contains(&kind), "{kinds:?}");
        }
    }

    #[test]
    fn close_queues_printed_mismatch_by_stable_id_after_address_shift() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = pinned_packet_fixture(work.path(), true);
        compiler.state["models"][BUILD_HEAD]["ids"]["A"] = json!("K/1|a|a|3");
        let parts = json!([{"address": "K/1|a|a|3", "facet": "推导", "body": r"$$x = wrong \tag{7}$$"}]);
        mock_close_snapshot(&mut compiler, json!({
            "level": "formal", "order": parts, "chains": [{"parts": ["K/1|a|a|3"]}],
        }), parts);
        compiler.step_close().unwrap();
        assert_eq!(compiler.state["rereview"], json!(["K/1|a#A"]));
    }

    #[test]
    fn empirical_close_routes_number_and_spec_faults_to_changed_receipt_jobs() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = packet_fixture(work.path(), "empirical", &[
            json!({"id": "A", "facet": "估计：系数", "src": ["data.md:1"]}),
            json!({"id": "B", "facet": "规格：基准", "src": ["data.md:1"]}),
        ]);
        std::fs::write(work.path().join("data.md"), "系数为 0.014。").unwrap();
        let parts = json!([
            {"address": "K/1|a|a", "facet": "估计：系数", "body": "系数为 0.099。"},
            {"address": "K/1|a|b", "facet": "规格：基准", "body": "基准规格。"},
        ]);
        mock_close_snapshot(&mut compiler, json!({
            "level": "empirical", "order": parts,
            "spec_unbound": [{"address": "K/1|a|b", "fix": "规格缺少识别依据"}],
        }), parts);
        compiler.step_close().unwrap();
        let entries = compiler.state["rereview"].as_array().unwrap();
        assert_eq!(entries.len(), 2, "{entries:?}");
        assert!(entries.contains(&json!("K/1|a#A")) && entries.contains(&json!("K/1|a#B")));
        compiler.state["models"][BUILD_HEAD]["status"] = json!("reviewed");
        compiler.p.step = "review".into();
        compiler.p.changed = true;
        compiler.step_review(|_, _| panic!("empirical evidence review needs no formal chain")).unwrap();
        assert_eq!(compiler.state["pending_reviews"][0]["changed"], true);
        assert_eq!(compiler.state["pending_reviews"][0]["ids"], json!(["A", "B"]));
        assert_eq!(compiler.state["rereview"], json!([]));
    }

    #[test]
    fn changed_empirical_review_registers_new_targets_alongside_an_earlier_pending_packet() {
        for status in ["built", "derived", "reviewed"] {
            let work = tempfile::tempdir().unwrap();
            let mut compiler = empirical_review_compiler(work.path(), "review");
            compiler.p.changed = true;
            compiler.state["models"][BUILD_HEAD]["status"] = json!(status);
            compiler.state["models"][BUILD_HEAD]["ids"]["T"] = json!("Other/1|a");
            let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
            std::fs::write(dir.join("plan.json"), json!({"parts": [
                {"id": "A", "facet": "数据"}, {"id": "B", "facet": "设计"},
                {"id": "T", "take": "Other/1|a"},
            ]}).to_string()).unwrap();
            compiler.state["rereview"] = json!(["K/1|a#A"]);
            compiler.step_review(|_, _| panic!("empirical review needs no formal chain")).unwrap();
            let earlier = compiler.state["pending_reviews"][0].clone();
            assert_eq!(earlier["ids"], json!(["A"]));
            assert_eq!(earlier["changed"], true);
            compiler.state["models"][BUILD_HEAD]["status"] = json!(status);
            compiler.state["rereview"] = json!(["K/1|a#B", "K/1|a#T", "K/1|a#missing", "K/2|a#D"]);
            compiler.step_review(|_, _| panic!("empirical review needs no formal chain")).unwrap();
            let saved = crate::util::read_json(&compiler.state_file).unwrap();
            let pending = saved["pending_reviews"].as_array().unwrap();
            assert_eq!(pending.len(), 2, "{status}: {saved}");
            assert!(pending.contains(&earlier));
            let new = pending.iter().find(|p| p["ids"] == json!(["B"])).unwrap();
            assert_eq!(new["changed"], true);
            assert_eq!(new["addresses"], json!(["K/1|a|b"]));
            assert_ne!(new["output"], earlier["output"]);
            assert!(new["output"].as_str().unwrap().ends_with(".json"));
            let jobs = compiler.last_out.as_ref().unwrap()["jobs"].as_array().unwrap();
            assert!(jobs.iter().any(|j| j["output"] == new["output"] && j["review_kind"] == "empirical"));
            assert_eq!(saved["rereview"], json!(["K/1|a#T", "K/1|a#missing", "K/2|a#D"]));
        }
    }

    #[test]
    fn zero_fault_close_with_outstanding_reviews_cannot_report_clean_or_complete() {
        for outstanding in ["pending_reviews", "rereview"] {
            let work = tempfile::tempdir().unwrap();
            let mut compiler = scaffold_compiler(work.path());
            compiler.p.report = true;
            compiler.state["order"] = json!([BUILD_HEAD]);
            compiler.state["models"][BUILD_HEAD] = json!({"level": "formal", "ids": {"R": "K/1|a|r"}});
            mock_close_snapshot(&mut compiler, json!({"level": "formal", "order": []}), json!([]));
            compiler.state[outstanding] = if outstanding == "rereview" {
                json!(["K/1|a#R"])
            } else {
                json!([{"model": BUILD_HEAD, "ids": ["R"], "addresses": ["K/1|a|r"], "output": "review-01.json"}])
            };
            let before = compiler.state[outstanding].clone();
            compiler.step_close().unwrap();
            let line = compiler.last_out.as_ref().unwrap();
            assert_eq!(line["faults"], 0, "{line}");
            assert_eq!(line["jobs"], json!([]), "{line}");
            assert_ne!(line["status"], "clean", "{outstanding}: {line}");
            assert!(line["report"].is_null(), "{outstanding}: {line}");
            assert_eq!(compiler.state[outstanding], before);
            assert!(!work.path().join("report.json").exists());
        }
    }

    fn test_params(step: &str, work: &str, staging: &str) -> super::Params {
        super::Params {
            step: step.to_string(),
            work: work.to_string(),
            staging: staging.to_string(),
            models: String::new(),
            plan: String::new(),
            need: String::new(),
            changed: false,
            rebuild: false,
            report: false,
            independent_review: false,
            strict_audit: false,
            batch: false,
            level: String::new(),
            max_sentences: 6,
            max_chars: 180,
            max_steps: 5,
            max_explain_sentences: 2,
            max_explain_chars: 120,
            max_parts: 3,
            job: String::new(),
            file: String::new(),
        }
    }

    fn test_docs() -> super::Docs {
        super::Docs {
            brief: "b".into(),
            fill: "f".into(),
            review: "r".into(),
            explain: "e".into(),
            brief_empirical: "be".into(),
            review_empirical: "re".into(),
        }
    }

    const BUILD_HEAD: &str = "K/1|a";
    const BUILD_ADDRESSES: [&str; 4] = ["K/1|a|a", "K/1|a|a|1", "K/1|a|a|a", "K/1|a|b"];

    fn scaffold_compiler(work: &std::path::Path) -> super::Compiler {
        let mut params = test_params("apply", work.to_str().unwrap(), "");
        params.max_parts = 4;
        super::new_compiler(params, test_docs(), String::new(), String::new(), String::new(), None, true).unwrap()
    }

    fn write_scaffold_plan(compiler: &mut super::Compiler) {
        compiler.state["order"] = json!([BUILD_HEAD]);
        compiler.state["models"][BUILD_HEAD] = json!({"status": "planned"});
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        std::fs::create_dir_all(&dir).unwrap();
        let parts = json!([
            {"id": "S", "line": "side", "of": "A", "title": "Side", "facet": "背景", "spec": "Write the context"},
            {"id": "A", "title": "First", "facet": "机制", "spec": "Describe the first step"},
            {"id": "O", "line": "off", "title": "Off", "facet": "局限", "spec": "Describe the limitation"},
            {"id": "B", "title": "Second", "facet": "结论", "spec": "Describe the conclusion"},
        ]);
        std::fs::write(dir.join("plan.json"), json!({
            "model": BUILD_HEAD, "level": "concept", "title": "Model", "card": "The question", "parts": parts,
        }).to_string()).unwrap();
    }

    #[derive(Default)]
    struct ScaffoldArchive {
        items: Vec<super::Value>,
        allocations: usize,
        requests: Vec<String>,
        lose_reply: bool,
    }

    fn attach_scaffold_archive(compiler: &mut super::Compiler, archive: &std::rc::Rc<std::cell::RefCell<ScaffoldArchive>>) {
        let archive = archive.clone();
        let state_file = compiler.state_file.clone();
        compiler.archive_call = Some(Box::new(move |tool, args| {
            let mut archive = archive.borrow_mut();
            archive.requests.push(tool.to_string());
            Ok(match tool {
                "get_model" => {
                    assert_eq!(args["at"], BUILD_HEAD);
                    let parts: Vec<_> = BUILD_ADDRESSES[..archive.allocations].iter()
                        .map(|at| json!({"address": at, "filed": true})).collect();
                    let order: Vec<_> = BUILD_ADDRESSES[..archive.allocations].iter().zip(["main", "main", "side", "off"])
                        .map(|(at, line)| json!({"address": at, "line": line})).collect();
                    json!({"head": {"address": BUILD_HEAD}, "parts": parts, "build": {"order": order}})
                }
                "get_card" => {
                    if args["at"] == BUILD_HEAD {
                        json!({"address": BUILD_HEAD, "title": "Model", "body": "The question", "text": "# Model\n\nThe question"})
                    } else {
                        let index = BUILD_ADDRESSES[..archive.allocations].iter().position(|at| args["at"] == *at)
                            .unwrap_or_else(|| panic!("unknown scaffold card: {args}"));
                        let part = &archive.items[index]["arguments"];
                        json!({"address": args["at"], "title": part["title"], "facet": part["facet"], "body": part["body"]})
                    }
                }
                "edit_card" => json!({"address": args["at"]}),
                "apply_batch" => {
                    assert_ne!(args["preview"], true, "ordinary placements must use native replay");
                    let items = args["items"].as_array().unwrap();
                    let addresses: Vec<_> = items.iter().map(|i| i["arguments"]["at"].as_str().unwrap()).collect();
                    assert_eq!(addresses, [BUILD_HEAD, "@@p0", "@@p0", BUILD_HEAD]);
                    let kinds: Vec<_> = items.iter().map(|i| i["arguments"]["kind"].as_str().unwrap()).collect();
                    assert_eq!(kinds, ["side", "direct", "side", "side"]);
                    let saved = crate::util::read_json(&state_file).unwrap();
                    let model = &saved["models"][BUILD_HEAD];
                    assert_eq!(model["building"], true);
                    let replayed = !archive.items.is_empty();
                    for (index, (item, id)) in items.iter().zip(["A", "B", "S", "O"]).enumerate() {
                        assert_eq!(item["client_ref"], json!(format!("p{index}")));
                        let key = item["op_key"].as_str().unwrap();
                        assert_eq!(model["pending_build_batch"][index], key);
                        assert_eq!(model["ops"][key]["part_id"], id);
                        assert_eq!(model["ops"][key]["call"]["arguments"], item["arguments"]);
                        assert!(model["ids"][id].is_null());
                    }
                    if replayed {
                        assert_eq!(&archive.items, items);
                    } else {
                        archive.items = items.clone();
                        archive.allocations += items.len();
                    }
                    if archive.lose_reply {
                        archive.lose_reply = false;
                        anyhow::bail!("connection closed after the batch committed");
                    }
                    let results: Vec<_> = items.iter().zip(BUILD_ADDRESSES).enumerate().map(|(i, (item, at))| json!({
                        "op_key": item["op_key"], "client_ref": item["client_ref"], "replayed": replayed,
                        "result": {"card_id": format!("card-{i}"), "address": at},
                    })).collect();
                    json!({"results": results})
                }
                "export_titles" => {
                    assert_eq!(args, json!({"tree": "K", "workspace": "agent"}));
                    let titles: Vec<_> = BUILD_ADDRESSES.iter().enumerate()
                        .map(|(i, at)| json!({"card_id": format!("card-{i}"), "address": at})).collect();
                    json!({"titles": titles})
                }
                "get_tree" => {
                    let cards: Vec<_> = BUILD_ADDRESSES.iter().map(|at| json!({"address": at})).collect();
                    json!({"complete": true, "cards": cards})
                }
                _ => panic!("unexpected archive call {tool}: {args}"),
            })
        }));
    }

    fn assert_scaffold_receipts(compiler: &super::Compiler, archive: &ScaffoldArchive) {
        let saved = crate::util::read_json(&compiler.state_file).unwrap();
        let model = &saved["models"][BUILD_HEAD];
        assert!(model.get("pending_build_batch").is_none());
        for (i, (id, at)) in ["A", "B", "S", "O"].into_iter().zip(BUILD_ADDRESSES).enumerate() {
            let op = &model["ops"][archive.items[i]["op_key"].as_str().unwrap()];
            assert_eq!(op["complete"], true);
            assert_eq!(op["card_id"], json!(format!("card-{i}")));
            assert_eq!(op["receipt"]["address"], at);
            assert_eq!(op["address"], at);
            assert_eq!(model["ids"][id], at);
        }
        assert_eq!(archive.allocations, BUILD_ADDRESSES.len());
    }

    #[test]
    fn fresh_model_build_batches_ordinary_parts_and_uses_receipt_addresses() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = scaffold_compiler(work.path());
        write_scaffold_plan(&mut compiler);
        let archive = std::rc::Rc::new(std::cell::RefCell::new(ScaffoldArchive::default()));
        attach_scaffold_archive(&mut compiler, &archive);
        assert_eq!(compiler.build_model(BUILD_HEAD, None, Some(&json!({}))).unwrap().len(), 1);
        let archive = archive.borrow();
        assert_scaffold_receipts(&compiler, &archive);
        assert_eq!(archive.requests.iter().filter(|tool| *tool == "apply_batch").count(), 1);
        assert!(!archive.requests.iter().any(|tool| matches!(tool.as_str(), "get_tree" | "export_titles" | "list_coordinates")));
    }

    #[test]
    fn interrupted_model_batch_replays_every_saved_client_ref_and_receipt() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = scaffold_compiler(work.path());
        write_scaffold_plan(&mut compiler);
        let archive = std::rc::Rc::new(std::cell::RefCell::new(ScaffoldArchive {
            lose_reply: true, ..ScaffoldArchive::default()
        }));
        attach_scaffold_archive(&mut compiler, &archive);
        let lost = compiler.build_model(BUILD_HEAD, None, Some(&json!({}))).unwrap_err();
        assert!(lost.to_string().contains("after the batch committed"));
        drop(compiler);

        let mut resumed = scaffold_compiler(work.path());
        attach_scaffold_archive(&mut resumed, &archive);
        assert_eq!(resumed.build_model(BUILD_HEAD, None, Some(&json!({}))).unwrap().len(), 1);
        let archive = archive.borrow();
        assert_scaffold_receipts(&resumed, &archive);
        assert_eq!(archive.requests.iter().filter(|tool| *tool == "apply_batch").count(), 2);
        assert_eq!(archive.requests.iter().filter(|tool| *tool == "export_titles").count(), 1);
        assert!(!archive.requests.iter().any(|tool| tool == "list_coordinates"));
    }

    #[test]
    fn fix_only_split_skips_refreshing_shared_cards() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = scaffold_compiler(work.path());
        write_scaffold_plan(&mut compiler);
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        std::fs::write(dir.join("plan.json"), json!({"parts": [
            {"id": "A"}, {"id": "I", "take": "K/2|a|a", "use": "Imported premise"},
        ]}).to_string()).unwrap();
        let review = dir.join("review-01.json");
        std::fs::write(&review, json!([{ "address": BUILD_ADDRESSES[0], "verdict": "fix", "reason": "Clarify the definition" }]).to_string()).unwrap();
        compiler.state["models"][BUILD_HEAD]["ids"] = json!({"A": BUILD_ADDRESSES[0], "I": "K/2|a|a"});
        compiler.archive_call = Some(Box::new(|tool, args| {
            let part = json!({"address": BUILD_ADDRESSES[0], "title": "Definition", "body": "Current definition."});
            match tool {
                "get_card" if args["at"] == BUILD_ADDRESSES[0] => Ok(part),
                "get_model" => Ok(json!({
                    "head": {"address": BUILD_HEAD}, "parts": [part],
                    "build": {"level": "concept", "order": []},
                })),
                _ => panic!("fix-only split must not refresh shared cards or write: {tool} {args}"),
            }
        }));
        assert_eq!(compiler.step_split().unwrap(), 0);
        assert_eq!(compiler.state["rereview"], json!([format!("{BUILD_HEAD}#A")]));
        assert_eq!(compiler.last_out.as_ref().unwrap()["jobs"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn close_reads_one_snapshot_for_structures_faults_and_report() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = scaffold_compiler(work.path());
        compiler.p.report = true;
        compiler.state["order"] = json!([BUILD_HEAD, "K/2|a"]);
        compiler.state["models"] = json!({(BUILD_HEAD): {"status": "failed"}, "K/2|a": {"status": "failed"}});
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = calls.clone();
        let body = "**结构**\n\nA retained section.";
        compiler.archive_call = Some(Box::new(move |tool, args| {
            assert_eq!(tool, "get_tree_models");
            assert_eq!(args, json!({"tree": "K", "heads": [BUILD_HEAD, "K/2|a"], "include_bodies": true}));
            count.set(count.get() + 1);
            let models: Vec<_> = [BUILD_HEAD, "K/2|a"].into_iter().map(|at| json!({
                "head": {"address": at, "body": body}, "parts": [], "build": {"order": [], "level": "concept"},
            })).collect();
            Ok(json!({"tree": "K", "complete": true, "archive_revision": 42, "archive_identity": "fixture",
                "missing": [], "models": models, "head_cards": {
                    (BUILD_HEAD): {"address": BUILD_HEAD, "body": body}, "K/2|a": {"address": "K/2|a", "body": body},
                },
            }))
        }));
        compiler.step_close().unwrap();
        assert_eq!(calls.get(), 1);
        assert!(compiler.m(BUILD_HEAD)["structure_close"].is_null(), "the report restored the saved section");
        let line = compiler.last_out.as_ref().unwrap();
        assert_eq!(line["status"], "clean");
        assert_eq!(line["report"]["models"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn resolve_distinguishes_connection_handles_from_plan_references() {
        let work = tempfile::tempdir().unwrap();
        let model = "Hart1995/2";
        let mut compiler = super::new_compiler(
            test_params("apply", work.path().to_str().unwrap(), ""),
            test_docs(), String::new(), String::new(), String::new(), None, true,
        ).unwrap();
        compiler.state["models"] = json!({
            "Hart1995/2": {"ids": {"D11~2": "Hart1995/2|b", "external": "Hart1995~1#4"}},
            "Other2020/2": {"ids": {"D11~2": "Other2020/2|b"}},
        });
        for address in ["Hart1995~1", "Hart1995~1#4", "~1#4"] {
            assert_eq!(compiler.resolve(&json!(address), model).unwrap(), address);
        }
        assert_eq!(compiler.resolve(&json!("external"), model).unwrap(), "Hart1995~1#4");
        assert_eq!(compiler.resolve(&json!("D11~2"), model).unwrap(), "Hart1995/2|b");
        assert_eq!(compiler.resolve(&json!("Other2020/2#D11~2"), model).unwrap(), "Other2020/2|b");
        for reference in ["Hart1995~01#4", "Hart1995~1#0", "COM1~1#4", "Other2020/2#missing"] {
            assert!(compiler.resolve(&json!(reference), model).is_err(), "{reference}");
        }

        compiler.state["models"]["Hart1995~1"] = json!({"ids": {"4": "Hart1995~1#7"}});
        assert_eq!(compiler.resolve(&json!("Hart1995~1#4"), model).unwrap(), "Hart1995~1#7");
        assert!(compiler.resolve(&json!("Hart1995~1#5"), model).is_err());
    }

    #[test]
    fn has_utf8_bom_detects_only_leading_ef_bb_bf() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain.json");
        let bom = dir.path().join("bom.json");
        std::fs::write(&plain, b"{\"ok\":true}").unwrap();
        let mut with_bom = vec![0xEF, 0xBB, 0xBF];
        with_bom.extend_from_slice(b"{\"ok\":true}");
        std::fs::write(&bom, with_bom).unwrap();
        assert!(!super::has_utf8_bom(plain.to_str().unwrap()));
        assert!(super::has_utf8_bom(bom.to_str().unwrap()));
    }


    #[test]
    fn fill_requires_one_claim_and_hash_for_each_selected_plan() {
        let model = "K/2|a";
        let status = json!({
            "ok": true, "faults": 0, "planned": 1,
            "plans": [{"model": model, "status": "planned", "faults": 0, "plan_hash": "sha"}],
        });
        let claims = std::collections::HashMap::from([(model.to_ascii_lowercase(), ("models/a@1".to_string(), 7))]);
        let permits = super::fill_permits(&[model], &status, "work", &claims).unwrap();
        assert_eq!(permits.len(), 1);
        assert_eq!(permits[0].model, model);
        assert_eq!(permits[0].work_dir, crate::ps::join("work", "K_2_a"));
        assert_eq!(permits[0].token, 7);
        assert!(super::fill_permits(&[], &status, "work", &claims).is_err());
        assert!(super::fill_permits(&["K/3|a"], &status, "work", &claims).is_err());
        assert!(super::fill_permits(&[model, "K/3|a"], &status, "work", &claims).is_err());
        assert!(super::fill_permits(&[model], &status, "", &claims).is_err());
        assert!(super::fill_permits(&[model], &status, "work", &Default::default()).is_err());

        for (field, bad) in [("faults", json!(1)), ("planned", json!(0))] {
            let mut invalid = status.clone();
            invalid[field] = bad;
            assert!(super::fill_permits(&[model], &invalid, "work", &claims).is_err());
        }
        for (field, bad) in [("faults", json!(1)), ("plan_hash", json!(""))] {
            let mut invalid = status.clone();
            invalid["plans"][0][field] = bad;
            assert!(super::fill_permits(&[model], &invalid, "work", &claims).is_err());
        }

        let mut claims = claims;
        claims.insert("k/3|a".to_owned(), ("models/b@1".to_owned(), 8));
        let mut status = status;
        status["plans"].as_array_mut().unwrap().push(json!({
            "model": "K/3|a", "status": "failed", "faults": 1,
        }));
        status["faults"] = json!(1);
        let permits = super::fill_permits(&[model, "K/3|a"], &status, "work", &claims).unwrap();
        assert_eq!(permits.len(), 1);
        assert_eq!(permits[0].model, model);
    }

    #[test]
    fn ledger_admission_is_bound_to_the_claimed_state_and_exact_plan() {
        let permit = super::FillPermit {
            model: "K/2|a".into(), unit: "models/a@1".into(), token: 7,
            work_dir: "work".into(), plan_sha256: "sha".into(),
        };
        let proof = json!({
            "unit": permit.unit, "ok": true, "waiting": false, "state": "claimed", "plan_hash": "sha",
        });
        assert!(super::fill_admitted(&permit, &proof));
        for (field, bad) in [
            ("unit", json!("models/b@1")), ("ok", json!(false)), ("waiting", json!(true)),
            ("waiting", json!(null)), ("state", json!("registered")), ("state", json!("unknown")),
            ("state", json!(null)), ("plan_hash", json!("")), ("plan_hash", json!("other")),
            ("error", json!("refused")),
        ] {
            let mut invalid = proof.clone();
            invalid[field] = bad;
            assert!(!super::fill_admitted(&permit, &invalid), "{invalid}");
        }
        assert!(!super::fill_admitted(&permit, &serde_json::Value::Null));
    }

    #[test]
    fn blocked_fill_producers_stop_their_transitive_consumers() {
        let producers = std::collections::HashMap::from([
            ("k/3|a".into(), vec!["k/2|a".into()]),
            ("k/4|a".into(), vec!["k/3|a".into()]),
            ("k/5|a".into(), vec!["k/9|a".into()]),
        ]);
        let mut blocked = std::collections::HashSet::from(["k/2|a".into()]);
        super::propagate_fill_blocks(&producers, &mut blocked);
        assert_eq!(blocked, std::collections::HashSet::from(["k/2|a".into(), "k/3|a".into(), "k/4|a".into()]));
    }

    #[test]
    fn malformed_tree_reads_cannot_authorize_placement() {
        for reply in [
            json!(null),
            json!({"cards": []}),
            json!({"complete": false, "cards": []}),
            json!({"complete": true, "cards": {}}),
            json!({"complete": true, "cards": [{}]}),
        ] {
            assert!(super::tree_card_addresses(&reply).is_err(), "{reply}");
        }
        let tree = json!({"complete": true, "cards": [
            {"address": "K/2"}, {"address": "K/3"}, {"address": "K/2|a|1"}, {"address": "K/2|a|2"}
        ]});
        let addresses = super::tree_card_addresses(&tree).unwrap();
        assert!(super::Compiler::has_successors("K/2", &addresses).unwrap());
        assert!(super::Compiler::has_successors("K/2|a|1", &addresses).unwrap());
        assert!(!super::Compiler::has_successors("K/2|a|2", &addresses).unwrap());
    }

    #[test]
    fn a_receipt_follows_the_live_filing_coordinate_in_the_model_tree() {
        let mut card = json!({
            "card_id": "written", "status": "live", "home": "K/2|a|2",
            "coordinates": [
                {"coord": "K/2|a|1", "status": "live", "tree": "K", "is_filing": false},
                {"coord": "K/2|a|2", "status": "live", "tree": "K", "is_filing": true},
            ],
        });
        assert_eq!(super::filing_address_for_id(&card, "written", "K"), Some("K/2|a|2"));
        assert_eq!(super::filing_address_for_id(&card, "missing", "K"), None);
        card["coordinates"][1]["tree"] = json!("Other");
        assert_eq!(super::filing_address_for_id(&card, "written", "K"), None);
    }

    #[test]
    fn an_attached_subtree_receipt_uses_the_filing_handle() {
        let card = json!({
            "card_id": "native", "status": "live",
            "coordinates": [{"coord": "Hart1995~1/2", "home_address": "Hart1995~1#4",
                             "status": "live", "tree": "Hart1995~1", "is_filing": true}],
        });
        assert_eq!(super::filing_address_for_id(&card, "native", "Hart1995~1"), Some("Hart1995~1#4"));
    }

    #[test]
    fn merge_receipt_redirects_to_the_target_after_collateral_moves() {
        let op = json!({"call": {"arguments": {"at": "K/2|b", "into": "K/2|c"}}});
        let receipt = json!({
            "deleted": ["K/2|b"], "moved": {"K/2|c": "K/2|b", "K/2|d": "K/2|c"}
        });
        let moves = super::merge_receipt_moves(&op, &receipt).unwrap();
        assert_eq!(moves.len(), 3);
        assert_eq!(moves["K/2|b"], "K/2|b");
        assert_eq!(moves["K/2|c"], "K/2|b");
        assert_eq!(moves["K/2|d"], "K/2|c");
    }

    #[test]
    fn validate_batches_manifest_checks_duplicates_overlap_and_required_models() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("manifest.json"), r#"{"citation_key":"K"}"#).unwrap();
        let w1 = dir.path().join("b1");
        let w2 = dir.path().join("b2");
        let mf = dir.path().join("batches.json");

        // Duplicate work directory
        std::fs::write(&mf, serde_json::to_string(&json!([
            {"work": w1.to_str().unwrap(), "models": ["K/1|a"]},
            {"work": w1.to_str().unwrap(), "models": ["K/2|a"]},
        ])).unwrap()).unwrap();
        let err = super::validate_batches_manifest("brief", staging.to_str().unwrap(), mf.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("duplicate"), "{err}");

        // Overlapping model assignment across batches
        std::fs::write(&mf, serde_json::to_string(&json!([
            {"work": w1.to_str().unwrap(), "models": ["K/1|a"]},
            {"work": w2.to_str().unwrap(), "models": ["K/1|a"]},
        ])).unwrap()).unwrap();
        let err = super::validate_batches_manifest("brief", staging.to_str().unwrap(), mf.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("more than one batch"), "{err}");

        // Continuation step requires existing state.json
        let err = super::validate_batches_manifest("derive", staging.to_str().unwrap(), mf.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("requires existing"), "{err}");

        // Colliding or unsafe jobs_file rejected
        let shared_jobs = dir.path().join("jobs.json");
        std::fs::write(&mf, serde_json::to_string(&json!([
            {"work": w1.to_str().unwrap(), "models": ["K/1|a"], "jobs_file": shared_jobs.to_str().unwrap()},
            {"work": w2.to_str().unwrap(), "models": ["K/2|a"], "jobs_file": shared_jobs.to_str().unwrap()},
        ])).unwrap()).unwrap();
        let err = super::validate_batches_manifest("brief", staging.to_str().unwrap(), mf.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("colliding"), "{err}");
        std::fs::write(&mf, serde_json::to_string(&json!([
            {"work": w1.to_str().unwrap(), "models": ["K/1|a"], "jobs_file": w1.join("state.json").to_str().unwrap()},
        ])).unwrap()).unwrap();
        let err = super::validate_batches_manifest("brief", staging.to_str().unwrap(), mf.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("state.json or plan.json"), "{err}");

        // Missing models for brief
        std::fs::write(&mf, serde_json::to_string(&json!([
            {"work": w1.to_str().unwrap()}
        ])).unwrap()).unwrap();
        let err = super::validate_batches_manifest("brief", staging.to_str().unwrap(), mf.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("requires a non-empty `models`"), "{err}");

        for empty in [json!([]), json!(" , "), json!(null)] {
            std::fs::write(&mf, json!([{"work": w1, "models": empty}]).to_string()).unwrap();
            let err = super::validate_batches_manifest("fill", staging.to_str().unwrap(), mf.to_str().unwrap())
                .err().unwrap().to_string();
            assert!(err.contains("requires a non-empty `models`"), "{err}");
        }

        // Valid manifest
        std::fs::write(&mf, serde_json::to_string(&json!([
            {"work": w1.to_str().unwrap(), "models": ["K/1|a"]},
            {"work": w2.to_str().unwrap(), "models": "K/2|a,K/3|a"},
        ])).unwrap()).unwrap();
        let (key, specs) = super::validate_batches_manifest("brief", staging.to_str().unwrap(), mf.to_str().unwrap()).unwrap();
        assert_eq!(key, "K");
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[1].models, "K/2|a,K/3|a");
    }

    fn changed_review_compiler(work: &std::path::Path, status: &str, rereview: serde_json::Value) -> super::Compiler {
        let mut params = test_params("review", work.to_str().unwrap(), "");
        params.changed = true;
        params.independent_review = true;
        let mut compiler = super::new_compiler(
            params, test_docs(), String::new(), String::new(), String::new(), None, true,
        ).unwrap();
        compiler.state["order"] = json!(["K/1|a"]);
        compiler.state["models"] = json!({
            "K/1|a": {
                "resumed": true, "status": status, "level": "formal", "derive": ["D1"],
                "ids": {"D1": "K/1|a|a|1"},
            },
        });
        compiler.state["rereview"] = rereview;
        let model_dir = work.join(super::slug_of("K/1|a"));
        std::fs::create_dir_all(&model_dir).unwrap();
        std::fs::write(model_dir.join("plan.json"), json!({
            "parts": [{"id": "D1", "facet": "推导", "derive": true}],
        }).to_string()).unwrap();
        compiler
    }

    #[test]
    fn changed_review_schedules_resumed_derivation_and_preserves_other_models_rereview() {
        for entry in ["K/1|a#D1", " k/1|a # d1 "] {
            let work = tempfile::tempdir().unwrap();
            let mut compiler = changed_review_compiler(work.path(), "reviewed", json!([entry, "K/2|b#D2"]));
            compiler.step_review(|_, at| {
                assert_eq!(at.as_str(), Some("K/1|a"));
                Ok(json!({
                    "level": "formal",
                    "build": {"chains": [{"parts": ["K/1|a|a|1"]}]},
                }))
            }).unwrap();

            let response = compiler.last_out.as_ref().unwrap();
            let jobs = response["jobs"].as_array().unwrap();
            assert_eq!(jobs.len(), 1);
            assert_eq!(jobs[0]["addresses"], json!(["K/1|a|a|1"]));
            let saved = crate::util::read_json(&compiler.state_file).unwrap();
            let pending = saved["pending_reviews"].as_array().unwrap();
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0]["model"], "K/1|a");
            assert_eq!(pending[0]["ids"], json!(["D1"]));
            assert_eq!(pending[0]["addresses"], jobs[0]["addresses"]);
            assert_eq!(saved["rereview"], json!(["K/2|b#D2"]));
        }
    }

    #[test]
    fn changed_review_preserves_rereview_when_the_resumed_model_is_not_ready() {
        let work = tempfile::tempdir().unwrap();
        let rereview = json!(["K/1|a#D1", "K/1|a#   ", 123]);
        let mut compiler = changed_review_compiler(work.path(), "brief", rereview.clone());
        compiler.step_review(|_, _| panic!("a model in brief status must not be read for review")).unwrap();

        assert_eq!(compiler.last_out.as_ref().unwrap()["jobs"], json!([]));
        let saved = crate::util::read_json(&compiler.state_file).unwrap();
        assert!(crate::ps::list(&saved["pending_reviews"]).is_empty());
        assert_eq!(saved["rereview"], rereview);
    }

    fn assert_review_reread_batch(job: &serde_json::Value, expected: &[&str]) {
        let file = job["files"].as_array().unwrap().last().unwrap().as_str().unwrap();
        let text = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        let command = text.split_once("\n'@ | zt-digest call -");
        assert!(command.is_some(), "review job lacks the batch read command:\n{text}");
        let here_string = command.unwrap().0.rsplit_once("\n@'\n");
        assert!(here_string.is_some(), "review job lacks a PowerShell here-string:\n{text}");
        let batch = here_string.unwrap().1;
        let calls = serde_json::from_str::<Vec<serde_json::Value>>(batch);
        assert!(calls.is_ok(), "invalid batch JSON {calls:?}:\n{batch}");
        let calls = calls.unwrap();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0]["tool"], "get_cards", "{calls:?}");
        let batch_addresses = calls[0]["arguments"]["addresses"].as_array().expect("get_cards addresses");
        assert_eq!(batch_addresses.len(), expected.len(), "{calls:?}");
        let addresses: std::collections::BTreeSet<&str> = batch_addresses.iter()
            .map(|at| at.as_str().expect("get_cards address")).collect();
        assert_eq!(addresses, expected.iter().copied().collect::<std::collections::BTreeSet<_>>());
        assert!(!text.contains("<地址>"), "{text}");
        assert!(!text.contains("这次复核接着你写这些分卡的对话"), "{text}");
    }

    #[test]
    fn changed_formal_review_uses_one_bulk_reread_for_cards_neighbors_and_criteria() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = selective_review_fixture(work.path(), true);
        compiler.state["rereview"] = json!(["K/1|a#D1", "K/1|a#A"]);
        compiler.step_review(selective_review_model).unwrap();
        let jobs = compiler.last_out.as_ref().unwrap()["jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 1, "{jobs:?}");
        let job = &jobs[0];
        let file = job["files"].as_array().unwrap().last().unwrap().as_str().unwrap();
        let text = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        let (command, _) = text.split_once("\n'@ | zt-digest call -").expect("live reread command");
        let (_, batch) = command.rsplit_once("\n@'\n").expect("reread here-string");
        let calls: Vec<super::Value> = serde_json::from_str(batch).unwrap();

        assert_eq!(job["addresses"], json!(["K/1|a|d", "K/1|a|a"]));
        assert_eq!(calls.len(), 1, "expected one bulk read: {calls:?}");
        assert_eq!(calls[0]["tool"], "get_cards", "{calls:?}");
        let addresses = calls[0]["arguments"]["addresses"].as_array().expect("bulk addresses");
        let expected = ["K/1|a|d", "K/1|a|a", "K/1|a|s", "K/1|a|r", "K/1|a|c"];
        assert_eq!(addresses.len(), expected.len(), "{calls:?}");
        for address in expected {
            assert!(addresses.iter().any(|at| at.as_str() == Some(address)), "missing {address}: {calls:?}");
        }
    }

    #[test]
    fn changed_claim_only_formal_review_emits_an_exact_reread_batch() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = changed_review_compiler(
            work.path(), "reviewed", json!(["K/1|a#R", "K/1|a#A"]),
        );
        compiler.state["models"]["K/1|a"]["derive"] = json!([]);
        compiler.state["models"]["K/1|a"]["ids"] = json!({"R": "K/1|a|b", "A": "K/1|a|c"});
        let dir = work.path().join(super::slug_of("K/1|a"));
        std::fs::write(dir.join("plan.json"), json!({
            "parts": [{"id": "R", "facet": "结果：命题"}, {"id": "A", "facet": "论证：命题"}],
        }).to_string()).unwrap();
        compiler.step_review(|_, _| Ok(json!({
            "level": "formal",
            "build": {"chains": [], "order": [
                {"address": "K/1|a|b", "facet": "结果：命题"},
                {"address": "K/1|a|c", "facet": "论证：命题"},
            ]},
        }))).unwrap();

        let jobs = compiler.last_out.as_ref().unwrap()["jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0]["addresses"], json!(["K/1|a|b", "K/1|a|c"]));
        assert_review_reread_batch(&jobs[0], &["K/1|a|b", "K/1|a|c"]);
    }

    #[test]
    fn changed_formal_review_rereads_chain_support_and_assigned_claims() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = changed_review_compiler(
            work.path(), "reviewed", json!(["K/1|a#D1", "K/1|a#R"]),
        );
        compiler.state["models"]["K/1|a"]["ids"] = json!({"D1": "K/1|a|a|1", "R": "K/1|a|b"});
        let dir = work.path().join(super::slug_of("K/1|a"));
        std::fs::write(dir.join("plan.json"), json!({
            "parts": [{"id": "D1", "facet": "推导", "derive": true}, {"id": "R", "facet": "结果：命题"}],
        }).to_string()).unwrap();
        compiler.step_review(|_, _| Ok(json!({
            "level": "formal",
            "build": {
                "chains": [{"parts": ["K/1|a|a|1"], "after": "K/1|a|a", "before": "K/1|a|d"}],
                "order": [{"address": "K/1|a|b", "facet": "结果：命题"}],
            },
        }))).unwrap();

        let jobs = compiler.last_out.as_ref().unwrap()["jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0]["addresses"], json!(["K/1|a|a|1", "K/1|a|b"]));
        assert_review_reread_batch(&jobs[0], &["K/1|a|a|1", "K/1|a|a", "K/1|a|d", "K/1|a|b"]);
    }

    fn empirical_review_compiler(work: &std::path::Path, step: &str) -> super::Compiler {
        let mut compiler = super::new_compiler(
            test_params(step, work.to_str().unwrap(), ""),
            test_docs(), String::new(), String::new(), String::new(), None, true,
        ).unwrap();
        compiler.state["order"] = json!(["K/1|a"]);
        compiler.state["models"] = json!({
            "K/1|a": {
                "level": "empirical", "status": "built",
                "ids": {"A": "K/1|a|a", "Alias": "K/1|a|a", "B": "K/1|a|b"},
            },
        });
        compiler.archive_call = Some(Box::new(|tool, args| {
            assert_eq!(tool, "get_card");
            Ok(json!({"address": args["at"], "title": "样本", "facet": "数据", "body": "已核对样本。"}))
        }));
        std::fs::create_dir_all(compiler.dir("K/1|a")).unwrap();
        compiler
    }

    #[test]
    fn empirical_review_planning_rejects_missing_empty_and_unresolved_owned_addresses() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = empirical_review_compiler(work.path(), "review");
        let plan = json!({"parts": [
            {"id": "A", "facet": "数据"},
            {"id": "Borrowed", "facet": "设计", "take": true},
        ]});
        let plan_path = work.path().join(super::slug_of("K/1|a")).join("plan.json");
        std::fs::write(plan_path, plan.to_string()).unwrap();
        let jobs = compiler.evidence_review_jobs("K/1|a").unwrap();
        assert_eq!(jobs.len(), 1);
        let id = jobs[0]["id"].as_str().unwrap();
        assert_eq!(compiler.state["jobs"][id]["ids"], json!(["A"]));

        let mut skipped = Vec::new();
        for (case, address) in [
            ("missing", None),
            ("null", Some(json!(null))),
            ("empty", Some(json!(""))),
            ("whitespace", Some(json!("   "))),
            ("unresolved", Some(json!("Other/2#MISSING"))),
        ] {
            let work = tempfile::tempdir().unwrap();
            let mut compiler = empirical_review_compiler(work.path(), "review");
            let mut plan = plan.clone();
            plan["parts"].as_array_mut().unwrap().push(json!({"id": "Broken", "facet": "估计"}));
            let plan_path = work.path().join(super::slug_of("K/1|a")).join("plan.json");
            std::fs::write(plan_path, plan.to_string()).unwrap();
            if let Some(address) = address {
                compiler.state["models"]["K/1|a"]["ids"]["Broken"] = address;
            }
            if compiler.evidence_review_jobs("K/1|a").is_ok() {
                skipped.push(case);
            }
        }
        assert!(skipped.is_empty(), "review plans accepted invalid addresses: {skipped:?}");
    }

    fn empirical_assignment(
        work: &std::path::Path,
        round: &str,
        ids: &[&str],
        addresses: &[&str],
        changed: bool,
    ) -> serde_json::Value {
        let slug = super::slug_of("K/1|a");
        let dir = work.join(&slug);
        json!({
            "id": format!("{slug}:e{round}"),
            "model": "K/1|a",
            "review_kind": "empirical",
            "round": round,
            "file": dir.join(format!("job-e{round}.md")),
            "output": dir.join(format!("job-e{round}.json")),
            "allow": dir.join(format!("job-e{round}.allow.txt")),
            "ids": ids,
            "addresses": addresses,
            "changed": changed,
        })
    }

    #[test]
    fn empirical_review_audit_preserves_assignments_for_missing_invalid_and_open_receipts() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = empirical_review_compiler(work.path(), "review-audit");
        let assignment = empirical_assignment(work.path(), "01", &["A"], &["K/1|a|a"], false);
        let output = assignment["output"].as_str().unwrap();
        let pending = json!([assignment]);
        compiler.state["pending_reviews"] = pending.clone();
        for (case, receipt) in [
            ("missing", None),
            ("invalid JSON", Some(r#"{"checked":"#)),
            ("checked count mismatch", Some(r#"{"checked":0,"fixed":0,"open":0,"notes":""}"#)),
            ("checked boolean", Some(r#"{"checked":true,"fixed":0,"open":0,"notes":""}"#)),
            ("fixed boolean", Some(r#"{"checked":1,"fixed":false,"open":0,"notes":""}"#)),
            ("open boolean", Some(r#"{"checked":1,"fixed":0,"open":false,"notes":""}"#)),
            ("negative", Some(r#"{"checked":1,"fixed":-1,"open":0,"notes":""}"#)),
            ("fractional", Some(r#"{"checked":1,"fixed":0.5,"open":0,"notes":""}"#)),
            ("numeric string", Some(r#"{"checked":"1","fixed":0,"open":0,"notes":""}"#)),
            ("fixed exceeds checked", Some(r#"{"checked":1,"fixed":2,"open":0,"notes":""}"#)),
            ("missing notes", Some(r#"{"checked":1,"fixed":0,"open":0}"#)),
            ("open with blank notes", Some(r#"{"checked":1,"fixed":0,"open":1,"notes":"  "}"#)),
            ("open with a reason", Some(r#"{"checked":1,"fixed":0,"open":1,"notes":"source missing"}"#)),
            ("formal verdict array", Some(r#"[{"address":"K/1|a|a","verdict":"ok"}]"#)),
        ] {
            if let Some(receipt) = receipt {
                std::fs::write(output, receipt).unwrap();
            }
            assert_eq!(compiler.step_review_audit().unwrap(), 1, "{case}");
            assert_eq!(compiler.state["pending_reviews"], pending, "{case}");
            assert_eq!(compiler.state["reviews"], json!([]), "{case}");
            assert_ne!(compiler.m("K/1|a")["status"], "reviewed", "{case}");
        }
    }

    #[test]
    fn initial_empirical_review_retry_reuses_only_the_unaccepted_thirteenth_part() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = empirical_review_compiler(work.path(), "review");
        let mut parts = Vec::new();
        let mut ids = serde_json::Map::new();
        for n in 1..=13 {
            let id = format!("P{n:02}");
            ids.insert(id.clone(), json!(format!("K/1|a|a|{n}")));
            parts.push(json!({"id": id, "facet": "数据", "title": format!("数据 {n}")}));
        }
        compiler.state["models"][BUILD_HEAD]["ids"] = super::Value::Object(ids);
        let dir = std::path::PathBuf::from(compiler.dir(BUILD_HEAD));
        std::fs::write(dir.join("plan.json"), json!({"model": BUILD_HEAD, "level": "empirical", "parts": parts}).to_string()).unwrap();
        compiler.step_review(|_, _| panic!("empirical review needs no formal chain")).unwrap();
        let jobs = compiler.last_out.as_ref().unwrap()["jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 2);
        let first = jobs[0].clone();
        let second = jobs[1].clone();
        assert_eq!(first["addresses"].as_array().unwrap().len(), 12);
        assert_eq!(second["addresses"], json!(["K/1|a|a|13"]));
        let receipt = |job: &super::Value, checked, open| {
            let data = json!({"checked": checked, "fixed": 0, "open": open, "notes": "source check"});
            std::fs::write(job["output"].as_str().unwrap(), data.to_string()).unwrap();
        };
        receipt(&first, 12, 0);
        receipt(&second, 1, 1);
        assert_eq!(compiler.step_review_audit().unwrap(), 1);
        let saved = crate::util::read_json(&compiler.state_file).unwrap();
        assert_eq!(saved["reviews"], json!([first["output"]]));
        assert_eq!(saved["pending_reviews"].as_array().unwrap().len(), 1);
        assert_eq!(saved["pending_reviews"][0]["ids"], json!(["P13"]));
        assert_ne!(saved["models"][BUILD_HEAD]["status"], "reviewed");

        let mut retry = empirical_review_compiler(work.path(), "review");
        retry.state = saved.clone();
        retry.step_review(|_, _| panic!("empirical review needs no formal chain")).unwrap();
        assert_eq!(retry.last_out.as_ref().unwrap()["jobs"], json!([second]));
        assert_eq!(retry.state["pending_reviews"], saved["pending_reviews"]);
        assert_eq!(retry.state["reviews"], saved["reviews"]);
        receipt(&second, 1, 0);
        assert_eq!(retry.step_review_audit().unwrap(), 0);
        let packets = &retry.state["models"][BUILD_HEAD]["steps"]["review"]["empirical_packets"];
        assert_eq!(packets.as_array().unwrap().len(), 2);
        assert_eq!(packets[0]["ids"].as_array().unwrap().len(), 12);
        assert_eq!(packets[1]["ids"], json!(["P13"]));
        assert_eq!(retry.m(BUILD_HEAD)["status"], "reviewed");

        retry.p.changed = true;
        retry.state["rereview"] = json!(["K/1|a#P01"]);
        retry.step_review(|_, _| panic!("empirical review needs no formal chain")).unwrap();
        assert_eq!(retry.state["pending_reviews"][0]["ids"], json!(["P01"]));
        assert_eq!(retry.state["pending_reviews"][0]["changed"], true);
    }

    #[test]
    fn empirical_review_audit_waits_for_all_packets_and_preserves_initial_coverage() {
        let work = tempfile::tempdir().unwrap();
        let mut compiler = empirical_review_compiler(work.path(), "review-audit");
        let first = empirical_assignment(work.path(), "01", &["A", "Alias"], &["K/1|a|a", "K/1|a|a"], false);
        let second = empirical_assignment(work.path(), "02", &["B"], &["K/1|a|b"], false);
        let changed = empirical_assignment(work.path(), "03", &["A"], &["K/1|a|a"], true);
        compiler.state["pending_reviews"] = json!([first, second]);

        let write_receipt = |assignment: &serde_json::Value| {
            let output = assignment["output"].as_str().unwrap();
            std::fs::write(output, json!({"checked": 1, "fixed": 1, "open": 0, "notes": ""}).to_string()).unwrap();
        };
        write_receipt(&first);
        let (errors, _, actions, consumed, _) = compiler.audit_and_collect_reviews(true).unwrap();
        assert!(!errors.is_empty(), "the second receipt is missing");
        assert!(actions.is_empty(), "empirical fixes must not create formal actions");
        assert_eq!(consumed, vec![first["output"].as_str().unwrap().to_owned()], "{errors:?}");
        compiler.consume_reviews(&consumed);
        assert_eq!(compiler.state["pending_reviews"], json!([second]));
        assert_ne!(compiler.m("K/1|a")["status"], "reviewed");

        write_receipt(&second);
        assert_eq!(compiler.step_review_audit().unwrap(), 0);
        assert_eq!(compiler.m("K/1|a")["status"], "reviewed");

        compiler.state["pending_reviews"] = json!([changed]);
        write_receipt(&changed);
        assert_eq!(compiler.step_review_audit().unwrap(), 0);
        let state = crate::util::read_json(&compiler.state_file).unwrap();
        assert_eq!(state["pending_reviews"], json!([]));
        assert_eq!(state["reviews"], json!([first["output"], second["output"], changed["output"]]));
        assert_eq!(state["models"]["K/1|a"]["status"], "reviewed");
        let packets = state["models"]["K/1|a"]["steps"]["review"]["empirical_packets"].as_array().unwrap();
        assert_eq!(packets.len(), 3, "{packets:?}");
        for assignment in [&first, &second, &changed] {
            let packet = packets.iter().find(|p| p["output"] == assignment["output"]).unwrap();
            for field in ["ids", "addresses", "changed"] {
                assert_eq!(packet[field], assignment[field], "{field}: {packet}");
            }
        }
    }

    #[test]
    fn audit_and_collect_reviews_validates_strictly_and_preserves_state_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let staging = dir.path().join("staging");
        let slug = super::slug_of("K/1|a");
        let mdir = work.join(&slug);
        std::fs::create_dir_all(&mdir).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(mdir.join("plan.json"), serde_json::to_string(&json!({
            "model": "K/1|a",
            "level": "formal",
            "parts": [
                {"id": "S", "line": "main", "facet": "设定"},
                {"id": "D1", "line": "side", "facet": "推导", "derive": true},
            ]
        })).unwrap()).unwrap();
        let rev_path = crate::ps::full_name(mdir.join("review-1.json").to_str().unwrap());
        let state_val = json!({
            "order": ["K/1|a"],
            "models": {
                "K/1|a": {
                    "ids": {"S": "K/1|a|a", "D1": "K/1|a|a|1"},
                    "status": "reviewed"
                }
            },
            "jobs": {},
            "rereview": [],
            "reviews": [],
            "pending_reviews": [{
                "output": rev_path,
                "model": "K/1|a",
                "round": 1,
                "addresses": ["K/1|a|a|1"],
                "ids": ["D1"]
            }],
            "seq": 1
        });
        std::fs::write(work.join("state.json"), serde_json::to_string_pretty(&state_val).unwrap()).unwrap();

        let make = |step: &str, strict_audit: bool| {
            let mut p = test_params(step, work.to_str().unwrap(), staging.to_str().unwrap());
            p.strict_audit = strict_audit;
            super::new_compiler(p, test_docs(), "-MaxExplainSentences 2".into(), "--max-steps 5".into(), "h".into(), None, true).unwrap()
        };

        // (a) missing review file fails strict audit
        let mut c = make("review-audit", true);
        let (errs, _, _, _, _) = c.audit_and_collect_reviews(true).unwrap();
        assert!(errs.iter().any(|e| e.contains("missing review file")), "{errs:?}");

        // (b) non-array JSON fails strict audit
        std::fs::write(&rev_path, r#"{"not":"an array"}"#).unwrap();
        let mut c = make("review-audit", true);
        let (errs, _, _, _, _) = c.audit_and_collect_reviews(true).unwrap();
        assert!(errs.iter().any(|e| e.contains("must be a list")), "{errs:?}");

        // (c) unexpected / omitted assigned address fails strict audit
        std::fs::write(&rev_path, serde_json::to_string(&json!([
            {"address": "K/9|a|a|1", "verdict": "ok"}
        ])).unwrap()).unwrap();
        let mut c = make("split", true);
        let rc = c.step_split().unwrap();
        assert_eq!(rc, 1, "strict split must fail on unexpected/omitted address");
        let saved_after_fail: serde_json::Value = crate::util::read_json(work.join("state.json").to_str().unwrap()).unwrap();
        assert!(crate::ps::list(&saved_after_fail["reviews"]).is_empty(), "reviews must stay unconsumed on audit error");
        assert_eq!(crate::ps::list(&saved_after_fail["pending_reviews"]).len(), 1);

        // (d) bad split (parts < 2 or wrong cuts.len) fails strict audit
        std::fs::write(&rev_path, serde_json::to_string(&json!([
            {"address": "K/1|a|a|1", "verdict": "split", "parts": 2, "cuts": [], "reason": "too long"}
        ])).unwrap()).unwrap();
        let mut c = make("review-audit", true);
        let rc = c.step_review_audit().unwrap();
        assert_eq!(rc, 1);

        // (e) valid fix/split collects expected Actions without errors
        std::fs::write(&rev_path, serde_json::to_string(&json!([
            {"address": "K/1|a|a|1", "verdict": "split", "parts": 2, "cuts": ["split here"], "reason": "two steps"}
        ])).unwrap()).unwrap();
        let mut c = make("review-audit", true);
        let (errs, _, actions, consumed, counts) = c.audit_and_collect_reviews(true).unwrap();
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(counts, [0, 0, 1]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].verdict, "split");
        assert_eq!(actions[0].parts, 2);
        assert_eq!(consumed, vec![rev_path.clone()]);
        assert_eq!(c.step_review_audit().unwrap(), 0);
        // Needs split still leaves pending_reviews for step_split to consume!
        let saved_mid: serde_json::Value = crate::util::read_json(work.join("state.json").to_str().unwrap()).unwrap();
        assert_eq!(crate::ps::list(&saved_mid["pending_reviews"]).len(), 1);

        // (f) all-ok consumes pending_reviews during review-audit
        std::fs::write(&rev_path, serde_json::to_string(&json!([
            {"address": "K/1|a|a|1", "verdict": "ok"}
        ])).unwrap()).unwrap();
        let mut c = make("review-audit", true);
        assert_eq!(c.step_review_audit().unwrap(), 0);
        let saved_ok: serde_json::Value = crate::util::read_json(work.join("state.json").to_str().unwrap()).unwrap();
        assert!(crate::ps::list(&saved_ok["pending_reviews"]).is_empty());
        assert_eq!(crate::ps::list(&saved_ok["reviews"]).len(), 1);
    }

    #[test]
    fn load_renew_units_map_validates_entries_strictly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("units.json");

        std::fs::write(&path, r#"[{"id":"","token":1}]"#).unwrap();
        assert!(super::load_renew_units_map(path.to_str().unwrap()).is_err());

        std::fs::write(&path, r#"[{"id":"u1","token":0}]"#).unwrap();
        assert!(super::load_renew_units_map(path.to_str().unwrap()).is_err());

        std::fs::write(&path, r#"[{"id":"u1","token":1},{"id":"u1","token":2}]"#).unwrap();
        assert!(super::load_renew_units_map(path.to_str().unwrap()).is_err());

        std::fs::write(&path, serde_json::to_string(&json!({
            "units": [{"id": "u1", "token": 7, "inputs": {"header": "K/1|a"}}]
        })).unwrap()).unwrap();
        let (pairs, map) = super::load_renew_units_map(path.to_str().unwrap()).unwrap();
        assert_eq!(pairs, vec![("u1".to_string(), 7)]);
        assert_eq!(map.get("u1").map(String::as_str), Some("K/1|a"));
    }

    #[test]
    fn step_split_rejects_duplicate_need_targets() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let staging = dir.path().join("staging");
        let mdir = work.join(super::slug_of("K/1|a"));
        std::fs::create_dir_all(&mdir).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(mdir.join("plan.json"), serde_json::to_string(&json!({
            "model": "K/1|a",
            "level": "formal",
            "parts": [{"id": "D1", "line": "side", "facet": "推导", "derive": true}]
        })).unwrap()).unwrap();
        std::fs::write(work.join("state.json"), serde_json::to_string(&json!({
            "order": ["K/1|a"],
            "models": {"K/1|a": {"ids": {"D1": "K/1|a|a|1"}, "status": "reviewed"}},
            "jobs": {},
            "rereview": [],
            "reviews": [],
            "pending_reviews": [],
            "seq": 1
        })).unwrap()).unwrap();

        let mut p = test_params("split", work.to_str().unwrap(), staging.to_str().unwrap());
        p.need = "K/1|a|a|1=2;K/1|a|a|1=3".to_string();
        p.strict_audit = true;
        let mut c = super::new_compiler(p, test_docs(), "-MaxExplainSentences 2".into(), "--max-steps 5".into(), "h".into(), None, true).unwrap();
        assert_eq!(c.step_split().unwrap(), 1);
        let last = c.last_out.as_ref().unwrap();
        let errs = last["audit_errors"].as_array().unwrap();
        assert!(errs.iter().any(|e| e.as_str().unwrap_or("").contains("duplicate -Need")), "{errs:?}");

        let mut p2 = test_params("split", work.to_str().unwrap(), staging.to_str().unwrap());
        p2.need = "K/1|a|a|1=2;K/1|a|a|1=3".to_string();
        p2.strict_audit = false;
        let mut c2 = super::new_compiler(p2, test_docs(), "-MaxExplainSentences 2".into(), "--max-steps 5".into(), "h".into(), None, true).unwrap();
        assert!(c2.step_split().is_err());
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn step_split_writes_purpose_before_idea_in_both_new_derivation_bodies() {
        const TEST: &str = "model::compiler::tests::step_split_writes_purpose_before_idea_in_both_new_derivation_bodies";
        const WORK: &str = "ZT_DIGEST_SPLIT_TEST_WORK";
        const EXE: &str = "ZT_DIGEST_SPLIT_TEST_EXE";
        const MCP: &str = "ZT_DIGEST_SPLIT_TEST_MCP";
        const FIRST: &str = "K/1|a|a";
        const SECOND: &str = "K/1|a|b";
        let Some(work) = std::env::var_os(WORK).map(std::path::PathBuf::from) else {
            // Keep the stand-in MCP executable scoped to this test's subprocess.
            let work = tempfile::tempdir().unwrap();
            let exe = std::env::current_exe().unwrap();
            #[cfg(windows)]
            let (name, script) = ("split-mcp.cmd", format!("@echo off\r\nset \"{MCP}=1\"\r\n\"%{EXE}%\" --exact {TEST} --nocapture\r\n"));
            #[cfg(unix)]
            let (name, script) = ("split-mcp", format!("#!/bin/sh\nexport {MCP}=1\nexec \"${EXE}\" --exact {TEST} --nocapture\n"));
            let shim = work.path().join(name);
            std::fs::write(&shim, script).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o700)).unwrap();
            }
            let output = std::process::Command::new(&exe).args(["--exact", TEST, "--nocapture"])
                .env(WORK, work.path()).env(EXE, &exe).env_remove(MCP).env("ZT_CHECK_ZT", shim)
                .output().unwrap();
            assert!(output.status.success(), "stdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            assert!(work.path().join("split-created.json").is_file(), "split fixture never created a Card");
            return;
        };

        let initial_file = work.join("split-created.json");
        if std::env::var_os(MCP).is_some() {
            use std::io::{self, BufRead, Write};
            let mut stdout = io::stdout().lock();
            writeln!(stdout).unwrap();
            stdout.flush().unwrap();
            let mut cards = std::collections::BTreeMap::new();
            for line in io::stdin().lock().lines() {
                let request: super::Value = serde_json::from_str(&line.unwrap()).unwrap();
                let Some(id) = request.get("id") else { continue };
                let params = &request["params"];
                let args = &params["arguments"];
                let result = match (request["method"].as_str(), params["name"].as_str()) {
                    (Some("initialize"), _) => json!({"serverInfo": {"name": "split-fixture"}}),
                    (Some("tools/call"), Some("apply_batch")) => {
                        let items = args["items"].as_array().unwrap();
                        let mut receipts = Vec::new();
                        for item in items {
                            let mut card = item["arguments"].clone();
                            let (address, card_id) = match item["tool"].as_str() {
                                Some("edit_card") => {
                                    card = crate::util::read_json(work.join("split-anchor.json")).unwrap();
                                    (FIRST, "original")
                                }
                                Some("create_successor") => (SECOND, "split"),
                                _ => panic!("unexpected split write: {item}"),
                            };
                            card["address"] = json!(address);
                            card["card_id"] = json!(card_id);
                            card["workspace"] = json!("agent");
                            if address == SECOND {
                                card["text"] = card["body"].clone();
                            std::fs::write(&initial_file, card.to_string()).unwrap();
                            }
                            receipts.push(json!({"op_key": item["op_key"], "client_ref": item["client_ref"], "replayed": false,
                                "result": {"address": address, "card_id": card_id, "after_fingerprint": crate::calls::authored_fingerprint(&card)}}));
                            cards.insert(address, card);
                        }
                        json!({"structuredContent": {"results": receipts}})
                    }
                    (Some("tools/call"), Some("get_cards")) => {
                        let rows: Vec<_> = args["addresses"].as_array().unwrap().iter()
                            .map(|at| &cards[at.as_str().unwrap()]).collect();
                        json!({"structuredContent": {"cards": rows, "missing": [], "complete": true,
                            "archive_revision": 1, "archive_identity": {"id": "split-fixture"}}})
                    }
                    _ => panic!("unexpected split MCP request: {request}"),
                };
                writeln!(stdout, "{}", json!({"jsonrpc": "2.0", "id": id, "result": result})).unwrap();
                stdout.flush().unwrap();
            }
            return;
        }

        let parts = [json!({"id": "D", "line": "main", "facet": "推导：倍增", "title": "倍增关系",
            "derive": true, "from": "$x = 2$", "to": "$$y = 4$$"})];
        let mut compiler = packet_fixture(&work, "formal", &parts);
        compiler.p.step = "split".into();
        compiler.p.need = format!("{FIRST}=2");
        compiler.state["models"][BUILD_HEAD]["ids"] = json!({"D": FIRST});
        compiler.state["models"][BUILD_HEAD]["main"] = json!(["D"]);
        compiler.state["models"][BUILD_HEAD]["derive"] = json!(["D"]);

        let original = "目的：求出倍增量。\n\n**思路**\n先代入基础参数。\n\n**结果**\n$$y = 4$$";
        let anchor = json!({"address": FIRST, "card_id": "original", "direct": null, "type": "model",
            "facet": "推导：倍增", "title": "倍增关系", "body": original, "text": original});
        std::fs::write(work.join("split-anchor.json"), anchor.to_string()).unwrap();
        let updated = std::rc::Rc::new(std::cell::RefCell::new(super::Value::Null));
        let live_body = updated.clone();
        let created = initial_file.clone();
        compiler.archive_call = Some(Box::new(move |tool, args| {
            let head = json!({"address": BUILD_HEAD, "title": "倍增模型", "body": "求参数的倍增量。"});
            let second = || -> anyhow::Result<super::Value> {
                let mut card = crate::util::read_json(&created)?;
                if live_body.borrow().is_string() {
                    card["body"] = live_body.borrow().clone();
                    card["text"] = card["body"].clone();
                }
                Ok(card)
            };
            match tool {
                "get_card" if args["at"] == FIRST => Ok(anchor.clone()),
                "get_card" if args["at"] == SECOND => second(),
                "get_card" if args["at"] == BUILD_HEAD => Ok(head),
                "get_model" => Ok(json!({"head": head, "level": "formal", "parts": [anchor, second()?],
                    "build": {"order": [], "chains": []}})),
                "edit_card" if args["at"] == SECOND => {
                    *live_body.borrow_mut() = args["body"].clone();
                    Ok(json!({"address": SECOND}))
                }
                _ => panic!("unexpected split archive call: {tool} {args}"),
            }
        }));

        assert_eq!(compiler.step_split().unwrap(), 0);
        assert_eq!(compiler.state["models"][BUILD_HEAD]["main"], json!(["D", "D~2"]));
        let initial = crate::util::read_json(&initial_file).unwrap();
        let start = updated.borrow();
        let start = start.as_str().expect("split wrote a start body");
        assert!(start.contains("[[K/1|a|a]]") && start.contains("$$y = 4$$"), "{start}");
        let purpose_then_idea = |body: &str| {
            let mut lines = body.lines().filter(|line| !line.trim().is_empty());
            lines.next() == Some("目的：待写。") && lines.next() == Some("**思路**")
        };
        assert!(purpose_then_idea(initial["body"].as_str().unwrap()) && purpose_then_idea(start),
            "expected purpose before idea in the creation and start bodies\ncreation: {}\nstart:\n{start}", initial["body"]);
    }

    #[test]
    fn audit_and_collect_reviews_uses_address_to_id_after_address_shift() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let staging = dir.path().join("staging");
        let mdir = work.join(super::slug_of("K/1|a"));
        std::fs::create_dir_all(&mdir).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(mdir.join("plan.json"), serde_json::to_string(&json!({
            "model": "K/1|a",
            "level": "formal",
            "parts": [
                {"id": "D1", "line": "side", "facet": "推导", "derive": true},
                {"id": "D2", "line": "side", "facet": "推导", "derive": true}
            ]
        })).unwrap()).unwrap();
        let rev_path = crate::ps::full_name(mdir.join("review-1.json").to_str().unwrap());
        std::fs::write(&rev_path, serde_json::to_string(&json!([
            {"address": "K/1|a|a|2", "verdict": "fix", "reason": "clarify"}
        ])).unwrap()).unwrap();
        // Simulate address shift after an earlier split: D2 moved to |3, while pending_reviews remembered |2 -> D2.
        std::fs::write(work.join("state.json"), serde_json::to_string(&json!({
            "order": ["K/1|a"],
            "models": {"K/1|a": {"ids": {"D1": "K/1|a|a|1", "D1~2": "K/1|a|a|2", "D2": "K/1|a|a|3"}, "status": "reviewed"}},
            "jobs": {},
            "rereview": [],
            "reviews": [],
            "pending_reviews": [{
                "output": rev_path,
                "model": "K/1|a",
                "round": 1,
                "addresses": ["K/1|a|a|2"],
                "address_to_id": {"k/1|a|a|2": "D2"}
            }],
            "seq": 1
        })).unwrap()).unwrap();

        let mut p = test_params("review-audit", work.to_str().unwrap(), staging.to_str().unwrap());
        p.strict_audit = true;
        let mut c = super::new_compiler(p, test_docs(), "-MaxExplainSentences 2".into(), "--max-steps 5".into(), "h".into(), None, true).unwrap();
        let (errs, _, actions, _, _) = c.audit_and_collect_reviews(true).unwrap();
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].id, "D2");
    }

    #[test]
    fn handle_apply_result_propagates_fatal_errors_without_marking_failed() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(work.join("state.json"), serde_json::to_string(&json!({
            "order": ["K/1|a"],
            "models": {"K/1|a": {"ids": {}, "status": "planned"}},
            "jobs": {},
            "rereview": [],
            "reviews": [],
            "pending_reviews": [],
            "seq": 0
        })).unwrap()).unwrap();

        let p = test_params("apply", work.to_str().unwrap(), staging.to_str().unwrap());
        let mut c = super::new_compiler(p, test_docs(), "-MaxExplainSentences 2".into(), "--max-steps 5".into(), "h".into(), None, true).unwrap();

        let tf_err = anyhow::Error::from(zt_check::mcp::TransportFault {
            code: "transport_closed",
            operation: "get_card".into(),
            child_pid: 42,
            cleanup_confirmed: true,
            cause: "closed".into(),
        });
        assert!(c.handle_apply_result("K/1|a", Err(tf_err)).is_err());
        assert_eq!(c.m("K/1|a")["status"], "planned");

        let ledger_error = anyhow::anyhow!("ledger unavailable").context(super::MergeLedgerFailure);
        let error = c.handle_apply_result("K/1|a", Err(ledger_error)).unwrap_err();
        assert!(error.is::<super::MergeLedgerFailure>());
        assert_eq!(c.m("K/1|a")["status"], "planned");

        let soft_err = anyhow::anyhow!("bad plan syntax");
        assert!(c.handle_apply_result("K/1|a", Err(soft_err)).unwrap().is_empty());
        assert_eq!(c.m("K/1|a")["status"], "failed");
    }

    #[test]
    fn derivation_skeleton_inlines_previous_to_and_from_without_raw_display_or_tags() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(work.join("state.json"), serde_json::to_string(&json!({
            "order": ["K/1|a"],
            "models": {"K/1|a": {"ids": {"D1": "K/1|a|a|1", "D2": "K/1|a|a|2"}, "status": "planned"}},
            "jobs": {},
            "rereview": [],
            "reviews": [],
            "pending_reviews": [],
            "seq": 0
        })).unwrap()).unwrap();

        let p = test_params("apply", work.to_str().unwrap(), staging.to_str().unwrap());
        let c = super::new_compiler(p, test_docs(), "-MaxExplainSentences 2".into(), "--max-steps 5".into(), "h".into(), None, true).unwrap();
        let prev = json!({
            "id": "D1", "line": "side", "of": "R1", "derive": true, "facet": "推导：第一步",
            "to": r"$$\phi_1 = \frac{\lambda_H}{\lambda_H + 2\lambda_L} \tag {10}$$"
        });
        let curr = json!({
            "id": "D2", "line": "side", "after": "D1", "derive": true, "facet": "推导：第二步",
            "from": r"$$x = y \tag*{2}$$",
            "to": r"$$\phi_2 = 1 - \phi_1 \tag {11}$$"
        });
        let plan = json!({ "model": "K/1|a", "level": "formal", "parts": [prev.clone(), curr.clone()] });
        let body = c.skeleton(&curr, &plan, "K/1|a", Some(&prev), false).unwrap();
        let start_section = super::text::get_section(&body, "起点").expect("起点 section");
        assert!(!start_section.contains("$$"), "起点 must not embed raw $$ inline: {start_section}");
        assert!(!start_section.contains("\\tag"), "起点 must not embed \\tag inline: {start_section}");
        assert!(start_section.contains(r"$\phi_1 = \frac{\lambda_H}{\lambda_H + 2\lambda_L} \quad (10)$"), "{start_section}");
        assert!(start_section.contains(r"- 从 $x = y \quad 2$ 出发。"), "{start_section}");
        // Result section preserves display math and its original \tag verbatim.
        let result_section = super::text::get_section(&body, "结果").expect("结果 section");
        assert!(result_section.contains(r"$$\phi_2 = 1 - \phi_1 \tag {11}$$"), "{result_section}");
    }

    #[test]
    fn plan_math_faults_catches_bare_latex_and_inline_tags_on_rendered_plan_fields() {
        let bad = json!({
            "model": "K/1|a",
            "level": "formal",
            "title": r"当 \pi\in(0,1) 时的均衡",
            "card": r"问题：求解 \lambda > 0 的最优解。",
            "estimand": r"估计 \beta_{it} 对产出的影响",
            "divisions": [{"name": r"第一部分 \alpha 设定", "start": "S0"}],
            "symbols": [[r"\nu", "稳态份额", "S0"], ["$x$", r"产出 q_{ijt}", "S0"]],
            "variables": [["$y_{it}$", r"当 \gamma > 0 时", "对数", "数据", "S0"]],
            "parts": [
                {
                    "id": "R1",
                    "line": "side",
                    "of": "C1",
                    "facet": r"结果：\theta 阈值",
                    "title": r"结果：条件 $x = 1 \tag {2}$ 成立",
                    "scope": r"仅在 \rho > 0 下",
                    "rests": [["S0", r"用到 \sigma_i^{2}"]],
                    "justifications": [{"force": "heuristic", "location": "local", "ref": "D1", "extra_assumptions": r"\mu 连续"}]
                },
                {
                    "id": "D1",
                    "line": "side",
                    "of": "R1",
                    "derive": true,
                    "facet": "推导：求解",
                    "title": "推导：一步求解",
                    "from": r"条件 \delta = 0",
                    "to": r"\lambda = 1"
                },
                {
                    "id": "S0",
                    "line": "main",
                    "facet": "规格：基准",
                    "title": "规格：基准",
                    "equation": r"y_{it} = \beta x_{it} + \varepsilon_{it} \tag{7}",
                    "terms": {
                        "outcome": r"产出 y_{it}",
                        "regressor": "$x_{it}$",
                        "fe": [r"固定效应 \alpha_i", "年份"],
                        "se": "稳健"
                    },
                    "change": {"kind": "controls", "text": r"加入 \tau_{t}"}
                }
            ]
        });
        let faults = super::plan_math_faults(&bad).join("\n");
        for expected in [
            "plan.title",
            "plan.card",
            "plan.estimand",
            "plan.divisions[0].name",
            "plan.symbols[0][0]",
            "plan.symbols[1][1]",
            "plan.variables[0][1]",
            "part R1.facet",
            "part R1.title",
            "part R1.scope",
            "part R1.rests[0][1]",
            "part R1.justifications[0].extra_assumptions",
            "part D1.from",
            "part D1.to",
            "part S0.terms.outcome",
            "part S0.terms.fe[0]",
            "part S0.change.text",
        ] {
            assert!(faults.contains(expected), "missing fault for `{expected}` in:\n{faults}");
        }
        // Valid empirical bare TeX `equation` with `\tag{7}` must NOT be flagged!
        assert!(!faults.contains("part S0.equation"), "valid empirical equation must pass:\n{faults}");

        // Double-wrapped empirical `equation` (`$$...$$`) IS caught as broken display.
        let double_eq = json!({
            "model": "K/2|a",
            "level": "empirical",
            "parts": [{"id": "S0", "facet": "规格：基准", "title": "规格", "equation": "$$y = x$$"}]
        });
        let df = super::plan_math_faults(&double_eq).join("\n");
        assert!(df.contains("part S0.equation"), "double-wrapped equation must be flagged:\n{df}");

        // Readable Unicode `to` (`P ≤ L`) and properly wrapped TeX pass cleanly.
        let clean = json!({
            "model": "K/1|a",
            "level": "formal",
            "title": r"当 $\pi\in(0,1)$ 时的均衡",
            "card": r"问题：求解 $\lambda > 0$ 的最优解。",
            "symbols": [[r"$\nu$", "稳态份额", "S0"]],
            "parts": [
                {"id": "D1", "facet": "推导：求解", "title": "推导：求解", "derive": true, "to": "P ≤ L"},
                {"id": "D2", "facet": "推导：再求", "title": "推导：再求", "derive": true, "to": r"$$P \le L \tag {10}$$"}
            ]
        });
        assert_eq!(super::plan_math_faults(&clean), Vec::<String>::new());
    }

    #[test]
    fn close_queued_rereview_marks_changed_review_jobs_as_post_close() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "line": "main", "facet": "设定", "title": "设定：市场"}),
            json!({"id": "B", "line": "main", "facet": "结果：均衡", "title": "均衡存在", "rests": [["A", "来自设定"]]}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.state["models"][BUILD_HEAD]["status"] = json!("reviewed");
        let st = json!({
            "level": "formal",
            "head": {"address": BUILD_HEAD, "title": "模型", "body": "**问题**\n均衡。"},
            "parts": [
                {"address": "K/1|a|a", "title": "设定：市场", "facet": "设定", "body": "**起点**\n原始设定。"},
                {"address": "K/1|a|b", "title": "均衡存在", "facet": "结果：均衡", "body": "**结论**\n均衡存在。"},
            ],
            "relations": [{"from": "K/1|a|b", "to": "K/1|a|a", "kind": "rests-on"}],
            "build": {
                "level": "formal",
                "order": [
                    {"address": "K/1|a|a", "facet": "设定"},
                    {"address": "K/1|a|b", "facet": "结果：均衡"}
                ]
            },
        });
        live_packet_archive(&mut compiler, st.clone());
        let faults = vec![super::CloseFault {
            address: "K/1|a|b".into(),
            kinds: vec!["conditions"],
            text: "补齐条件。".into(),
        }];
        compiler.queue_close_reviews(BUILD_HEAD, &st, &parts, &faults);
        assert_eq!(compiler.state["close_rereview"], json!(["K/1|a#B"]));

        compiler.p.step = "review".into();
        compiler.p.changed = true;
        compiler.p.independent_review = true;
        compiler.step_review(super::Compiler::model_of).unwrap();
        let out = compiler.last_out.as_ref().unwrap();
        let jobs = out["jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 1, "{out}");
        assert_eq!(jobs[0]["source_stage"], json!("close"));
        assert_eq!(jobs[0]["post_close"], json!(true));
        let pending = compiler.state["pending_reviews"].as_array().unwrap();
        assert_eq!(pending[0]["source_stage"], json!("close"));
        assert_eq!(pending[0]["post_close"], json!(true));
        assert_eq!(compiler.state["close_rereview"], json!([]));
    }

    #[test]
    fn review_dependencies_skips_inline_and_omitted_local_justifications() {
        let work = tempfile::tempdir().unwrap();
        let parts = [
            json!({"id": "A", "line": "main", "facet": "设定", "title": "设定：市场"}),
            json!({"id": "B", "line": "side", "of": "A", "facet": "结果：命题 1", "title": "结果：命题 1",
                "justifications": [
                    {"force": "omitted", "location": "local", "ref": "inline:sections/s06.md:3"},
                    {"force": "constructive", "location": "local", "ref": "§3.2 构造"},
                    {"force": "omitted", "location": "local", "ref": "原文未给出证明"},
                    {"force": "proof", "location": "local", "ref": "D1"},
                ]}),
            json!({"id": "D1", "line": "side", "of": "B", "derive": true, "facet": "推导：证明", "title": "推导：证明"}),
        ];
        let mut compiler = packet_fixture(work.path(), "formal", &parts);
        compiler.state["models"][BUILD_HEAD]["ids"]["D1"] = json!("K/1|a|b|a");
        let mut part_map = crate::ps::CiMap::new();
        part_map.insert("K/1|a|a", parts[0].clone());
        part_map.insert("K/1|a|b", parts[1].clone());
        part_map.insert("K/1|a|b|a", parts[2].clone());

        let links = compiler.review_dependencies(BUILD_HEAD, &serde_json::Value::Null, &part_map);
        let targets: Vec<&str> = links.iter().map(|(_, to)| to.as_str()).collect();
        assert!(targets.contains(&"K/1|a|b|a"), "local proof root D1 must stay in review_dependencies: {links:?}");
        assert!(
            !targets.iter().any(|t| t.starts_with("inline:") || t.starts_with('§') || *t == "原文未给出证明"),
            "inline/section/omitted justification locators must not be treated as Card addresses: {links:?}"
        );
    }
}
