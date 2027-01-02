//! `zt-digest card`: the port of `scripts/book-digest/card-compiler.ps1`, the deterministic half
//! of the card layer cycle. It checks the Idea Cards, Event Cards, and anchors of one book,
//! hands their faults to DeepSeek as jobs, checks what DeepSeek writes, applies it, checks again,
//! and reports. DeepSeek writes only JSON files; this tool makes every zt write. It never writes
//! a Model Card, a Model part, a Hub Card, or a Topic root.
//!
//!   plan      runs the audit on -Book (in-process, into <Work>\before) and writes the fix and
//!             orphan jobs
//!   apply     writes the rewrites, the splits, and the orphan Links of the jobs not applied yet
//!   check     runs the audit again (<Work>\after); one follow-up job per fix job with faults left
//!   report    compares the faults before and after; writes report.json and decisions.json
//!   precheck  checks one job's JSON file the way apply and the audit will, without a write
//!
//! The job files name their precheck command as `zt-digest card -Step precheck …` (this tool, no
//! pwsh). <scripts> is ZT_DIGEST_SCRIPTS (the forwarder sets it) or the scripts\book-digest folder
//! of the repository this binary was built from. The instruction
//! files dsh-card-instructions.zh.md and dsh-orphan-instructions.zh.md are read from there too.

pub(crate) mod relatedness;
pub(crate) mod text;

use crate::args::Args;
use crate::audit;
use crate::ps;
use crate::calls;
use crate::check::Check;
use crate::coverage;
use crate::ledger::{add_manifest_owned, set_manifest_source};
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use crate::ps::{NL, key as ci, culture_cmp, join_path, leaf, ps_array, eq, is_in, ps_items, ps_sort, field, s, truthy};
use regex::Regex;
use relatedness::Relatedness;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

/// A Finding Card is writable as before the audit gave it its own category.
/// The Cards the card cycle writes: the Literature notes and the group anchors. Event and
/// Finding Cards keep the labelled formats their own layers write and check (#189).
const WRITABLE: &[&str] = &["idea", "anchor"];
/// Rules that need the whole Workspace: only the audit checks them.
const WHOLE_WORKSPACE: &[&str] = &["I5", "E4", "I6", "E5", "L3"];
/// The Cards one review job holds at most: whole groups in book order fill a job up to this size
/// (#187's group job, tripled 2026-11-06). Real plans then hold 31 to 35 Cards a job against 10.8; a
/// group larger than this stays one whole job, because a group's fills and coverage are one check.
const CARDS_PER_JOB: usize = 40;
/// The Cards one message of a job holds. A DeepSeek turn writes 35K to 60K output tokens whatever it
/// holds, and it thinks only about what a user message gave it: 40 Cards in one message found 1 of 12
/// natural faults, the same Cards in messages of 12 found 9 (docs/digest-cost-experience.md).
const CARDS_PER_PART: usize = 12;
const FIX_PROMPT: &str = "按以上说明处理任务文件中的每张卡，写出 JSON 文件。最后只回复一行 JSON。";
/// The later messages of one review job: one conversation, one part at a time.
const PART_PROMPT: &str = "按说明审查这一部分的每张卡，写出这一部分的结果文件。只回复一行 JSON。";
const ORPHAN_PROMPT: &str = "按以上说明为每张孤立卡片选出链接，写出 JSON 文件。最后只回复一行 JSON。";
const FOLLOW_PROMPT: &str = "按以上问题修正这些卡片，写出 JSON 文件。最后只回复一行 JSON。";
/// The first message of a review job (#187, #191).
const BOTH_PROMPT: &str = "按以上说明审查这一部分的每张卡，写出这一部分的结果文件。只回复一行 JSON。";

static RULE_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[,\s]+").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^#\s").unwrap());
static SECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)§\s?([0-9A-Za-z.]+)").unwrap());
static SEMICOLON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[；;]").unwrap());
static RULE_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[RIEL]\d+$").unwrap());

/// A rule the card cycle checks and records; `book-cards-finish` re-derives the same set.
pub(crate) fn cycle_rule(rule: &str) -> bool {
    RULE_NAME.is_match(rule)
}
static R_RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^R\d+$").unwrap());
static TERMS_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^术语表").unwrap());
static OK_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+) ok (.+)$").unwrap());
static ERROR_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+) error (.*)$").unwrap());

/// One count of an apply run's outcome table.
fn bump(counts: &mut [(&str, i64)], k: &str) {
    if let Some(c) = counts.iter_mut().find(|(n, _)| *n == k) {
        c.1 += 1;
    }
}

#[cfg_attr(test, derive(Default))]
struct Params {
    step: String,
    work: String,
    book: String,
    staging: String,
    groups: String,
    per_job: i64,
    sample: f64,
    seed: i32,
    rules: String,
    max_cards: i64,
    no_orphans: bool,
    notes: String,
    compact: bool,
    max_jobs: i64,
    job: String,
    file: String,
    /// R247: this whole-book cycle also reviews the Model drafts no model chain owns.
    model_review: bool,
    /// R299: the finalization plan's exact Card scope, one address per line. The one
    /// correction cycle picks only these Cards instead of the whole book.
    cards: String,
}

/// The audit's view: faults per Card and the Cards the layer rules read (audit-cards.json).
/// The Idea Cards whose advisory I6 fault names a Model part (a Card of category `model` with a facet): each Idea
/// Card with the part it repeats.
fn model_part_duplicates(audit: &AuditView) -> Vec<(String, String)> {
    let target = regex::Regex::new(r"\[\[([^\]]+)\]\]").expect("a valid link pattern");
    let mut out = Vec::new();
    for card in &audit.cards {
        let at = field(card, "address");
        if field(card, "category") != "idea" {
            continue;
        }
        for (rule, text) in audit.all_faults(&at) {
            if rule != "I6" {
                continue;
            }
            for caps in target.captures_iter(&text) {
                let part = caps[1].trim().to_string();
                if audit.card(&part).is_some_and(|p| field(p, "category") == "model" && !field(p, "facet").is_empty()) {
                    out.push((at.clone(), part));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

struct AuditView {
    faults: HashMap<String, Vec<(String, String)>>,
    cards: Vec<Value>,
    by: HashMap<String, usize>,
    orphan_check: Value,
    /// The archive revision every Card of the view was read at.
    archive_revision: Value,
}

struct CardAuditInputs {
    revision: u64,
    identity: Value,
    addresses: Vec<String>,
    rows: BTreeMap<String, Value>,
    term: Option<String>,
    sources: Vec<Value>,
    aliases: HashMap<String, String>,
    literature: HashSet<String>,
    anchors: HashMap<String, usize>,
    legacy_known: Option<Vec<String>>,
}

impl AuditView {
    fn card(&self, address: &str) -> Option<&Value> {
        self.by.get(&ci(address)).map(|&i| &self.cards[i])
    }
    fn all_faults(&self, address: &str) -> &[(String, String)] {
        self.faults.get(&ci(address)).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// The result of one write: the address, or the error.
type Written = std::result::Result<String, String>;

const MAX_BATCH_ITEMS: usize = 64;
const MAX_BATCH_BYTES: usize = 1024 * 1024;

fn planned_card(card: &Value) -> Value {
    json!({
        "title": field(card, "title"), "body": field(card, "body"),
        "category": field(card, "category"), "card_id": card["card_id"],
    })
}

fn edit_already_applied(now: &Value, old: &Value, entry: &Value) -> std::result::Result<bool, &'static str> {
    const CHANGED: &str = "the Card changed since the plan";
    if !old["card_id"].is_null() && now["card_id"] != old["card_id"] {
        return Err(CHANGED);
    }
    let same = |key: &str, other: &Value| {
        let a = field(now, key);
        let b = field(other, key);
        a.trim_end().replace("\r\n", "\n") == b.trim_end().replace("\r\n", "\n")
    };
    if same("title", entry) && same("body", entry) {
        Ok(true)
    } else if same("title", old) && same("body", old) {
        Ok(false)
    } else {
        Err(CHANGED)
    }
}

fn guarded_card_edit(run: &str, job: &str, position: usize, at: &str, now: &Value, entry: &Value) -> Value {
    // get_cards(text) supplies the raw authored fields needed by the service's fingerprint.
    let mut arguments = json!({
        "at": at,
        "title": field(entry, "title").trim(),
        "body": trim_end(&field(entry, "body")),
        "base_fingerprint": calls::authored_fingerprint(now),
    });
    if let Some(card_id) = now["card_id"].as_str() {
        arguments["card_id"] = json!(card_id);
    }
    let item = crate::canon::hash_value(&json!([position, arguments]));
    json!({
        "op_key": format!("card-{run}/{job}/1/apply/{item}"),
        "client_ref": item,
        "tool": "edit_card",
        "arguments": arguments,
    })
}

/// Produce a contiguous partition, with oversized edits isolated for guarded single-Card writes.
fn card_edit_chunks(edits: &[Value]) -> Vec<std::result::Result<std::ops::Range<usize>, usize>> {
    let mut chunks = Vec::new();
    let (mut start, mut bytes) = (0, 0);
    for (index, edit) in edits.iter().enumerate() {
        let size: usize = ["title", "body"].iter()
            .filter_map(|field| edit["arguments"][*field].as_str()).map(str::len).sum();
        if index - start == MAX_BATCH_ITEMS || bytes + size > MAX_BATCH_BYTES {
            if start != index {
                chunks.push(Ok(start..index));
            }
            start = index;
            bytes = 0;
        }
        if size > MAX_BATCH_BYTES {
            chunks.push(Err(index));
            start = index + 1;
        } else {
            bytes += size;
        }
    }
    if start < edits.len() {
        chunks.push(Ok(start..edits.len()));
    }
    chunks
}

#[derive(Debug)]
struct CardEditReceipt {
    address: String,
    replayed_fingerprint: Option<String>,
}

type CardEditResult = std::result::Result<CardEditReceipt, String>;

fn send_card_edit_chunk(
    items: &[Value],
    send: &mut impl FnMut(&[Value]) -> Result<Value>,
) -> Result<Option<Vec<CardEditResult>>> {
    let raw = send(items)?;
    if let Some(refused) = card_edit_refusal(&raw)? {
        return Ok((items.len() == 1).then(|| vec![Err(refused)]));
    }

    let reply = calls::identified_batch_reply(raw, "card edit batch reply is not JSON")?;
    let receipts = reply["results"].as_array().filter(|rows| rows.len() == items.len())
        .context("incomplete Card edit batch receipt list")?;
    let mut done = Vec::with_capacity(items.len());
    for (item, receipt) in items.iter().zip(receipts) {
        let result = &receipt["result"];
        let after = result["after_fingerprint"].as_str().filter(|fingerprint| fingerprint.len() == 64)
            .context("Card edit batch receipt has no authored fingerprint")?;
        if receipt["op_key"] != item["op_key"]
            || receipt["client_ref"] != item["client_ref"]
            || !receipt["replayed"].is_boolean()
            || result["before_fingerprint"] != item["arguments"]["base_fingerprint"]
            || item["arguments"]["card_id"].as_str().is_some_and(|id| result["card_id"].as_str() != Some(id))
        {
            bail!("incomplete Card edit batch: mismatched receipt for {}", item["op_key"]);
        }
        let address = result["address"].as_str().filter(|at| !at.is_empty())
            .context("Card edit batch receipt has no address")?;
        done.push(Ok(CardEditReceipt {
            address: address.to_owned(),
            replayed_fingerprint: (receipt["replayed"] == true).then(|| after.to_owned()),
        }));
    }
    Ok(Some(done))
}

fn card_edit_refusal(raw: &Value) -> Result<Option<String>> {
    if let Some(message) = zt_check::mcp::reply_error(raw) {
        let refusal = calls::refusal_of(raw).or_else(|| {
            serde_json::from_str::<Value>(&zt_check::mcp::reply_text(raw)).ok()
                .filter(|value| value["error"].is_string())
        });
        if let Some(refusal) = refusal.as_ref().filter(|value| crate::lockcheck::is_planning_stop(value)) {
            return Err(crate::lockcheck::Stopped(refusal.clone()).into());
        }
        let message = refusal.as_ref().and_then(|value| {
            let error = value["error"].as_str()?;
            let detail = value["message"].as_str().filter(|text| !text.trim().is_empty());
            Some(match detail {
                Some(detail) => format!("{error}: {detail}"),
                None => error.to_owned(),
            })
        }).unwrap_or(message);
        let failure = calls::Failure { index: 0, message, resolved: Vec::new(), refusal };
        let faults = failure.refusal_fault_lines();
        let reason = if faults.is_empty() {
            failure.lines()[0].trim_start_matches("0 error ").to_owned()
        } else {
            format!("card_check:\n{}", faults.join("\n"))
        };
        return Ok(Some(reason));
    }
    Ok(None)
}

fn apply_card_edit_chunk(
    items: &[Value],
    mut send: impl FnMut(&[Value]) -> Result<Value>,
) -> Result<Vec<CardEditResult>> {
    if let Some(done) = send_card_edit_chunk(items, &mut send)? {
        return Ok(done);
    }
    // A tool refusal rolls back the whole chunk. Keep the same operation keys and base guards
    // when isolating the refusal so each successful sibling still gets its own receipt.
    let mut done = Vec::with_capacity(items.len());
    for item in items {
        let result = send_card_edit_chunk(std::slice::from_ref(item), &mut send)?
            .context("single Card edit did not return a result")?;
        done.extend(result);
    }
    Ok(done)
}

struct Compiler {
    p: Params,
    zt: Option<Zt>,
    state: Value,
    state_file: String,
    out_dir: String,
    scripts: String,
    known: Option<HashSet<String>>,
    live_known: HashSet<String>,
}

/// The restatement resolution of this run, when the same Card cycle also reviewed restatements
/// (#107, design §5.4 D115). Its counts come from `<Staging>\restate-resolution.json`, which
/// `zt-digest restate -Step apply` publishes; a run that reviewed none reports `null` rather than a
/// clean measurement it never made. A recorded `merge` verdict is not an applied merge: it is
/// counted among `pending_existing_card_change` until a rewrite covers it.
fn restate_summary(state: &Value) -> Value {
    let staging = field(state, "staging");
    if staging.is_empty() {
        return Value::Null;
    }
    let path = join_path(&staging, "restate-resolution.json");
    if !Path::new(&path).is_file() {
        return Value::Null;
    }
    let Ok(resolution) = read_json_file(&path) else {
        return json!({"path": path, "read": false});
    };
    json!({
        "path": path,
        "counts": resolution["counts"],
        "complete": resolution["complete"],
        "evidence_id": resolution["evidence_id"],
        "judged_id": resolution["judged_id"],
    })
}

fn read_json_file(path: &str) -> Result<Value> {
    let raw = util::read_text(path)?;
    ps::parse_json(&raw).with_context(|| format!("{path} is not JSON"))
}

fn trim_end(text: &str) -> String {
    text.trim_end().to_string()
}

/// `Format-Card`: a Card of a fix job, with its faults (or the review instruction), its recorded
/// span and the text of those source lines (#187).
fn format_card(card: &Value, faults: &[(String, String)], parent_title: &str, source: &str, span: &str, text: &str) -> String {
    let mut sb = String::new();
    let mut line = |t: &str| {
        sb.push_str(t);
        sb.push_str(NL);
    };
    line(&format!("## 卡片 `{}`（{}）", field(card, "address"), field(card, "category")));
    line("");
    if truthy(&card["parent"]) {
        line(&format!("- 父卡：`{}` {parent_title}", field(card, "parent")));
    }
    if !source.is_empty() {
        line(&format!("- 原文：{source}"));
    }
    if !span.is_empty() {
        line(&format!("- 记录来源行：`{span}`"));
    }
    if !faults.is_empty() {
        line("- 问题：");
        for (rule, text) in faults {
            line(&format!("  - {rule} {text}"));
        }
    } else {
        line("- 问题：检查脚本没有找到问题。对照原文核实这张卡（ok、fix 或 unfaithful；同一段落写了两遍判 merge）。");
    }
    line("");
    line("### 标题");
    line("");
    line(&field(card, "title"));
    line("");
    line("### 正文");
    line("");
    line("````markdown");
    // The Bridge's `跨书关联：` paragraphs are not the writer's: the apply puts them back (keep_bridge_lines).
    line(&trim_end(&crate::bridge::without_bridge_lines(&field(card, "body"))));
    line("````");
    line("");
    if !text.is_empty() {
        line("### 原文行");
        line("");
        line("````markdown");
        line(text);
        line("````");
        line("");
    }
    sb
}

/// One group's share of a review job.
struct GroupPart<'a> {
    group: &'a coverage::Group,
    cards: Vec<Value>,
    fills: Vec<Fill>,
    c3: Vec<(String, Vec<String>)>,
    orphans: Vec<Value>,
}

/// Consecutive whole groups, by their Card counts, each run filling one job up to `cap` Cards. A
/// group over the cap is a job of its own.
fn job_ranges(sizes: &[usize], cap: usize) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let (mut start, mut held) = (0, 0);
    for (i, size) in sizes.iter().enumerate() {
        if i > start && held + size > cap {
            out.push(start..i);
            (start, held) = (i, 0);
        }
        held += size;
    }
    if start < sizes.len() {
        out.push(start..sizes.len());
    }
    out
}

/// The file one part of a job answers in.
fn part_file(out: &str, part: usize) -> String {
    match out.strip_suffix(".json") {
        Some(stem) => format!("{stem}.p{part}.json"),
        None => format!("{out}.p{part}.json"),
    }
}

fn part_count(job: &Value) -> usize {
    job["parts"].as_u64().unwrap_or(0) as usize
}

#[derive(Debug)]
struct JoinedParts {
    draft: Value,
    hashes: Value,
}

#[derive(Debug)]
enum PartError {
    Missing(String),
    Invalid(String),
}

impl PartError {
    fn message(self) -> String {
        match self {
            Self::Missing(why) | Self::Invalid(why) => why,
        }
    }
}

const PART_LISTS: [&str; 5] = ["cards", "adds", "skips", "links", "none"];

fn parse_part(path: &str, bytes: &[u8]) -> std::result::Result<Map<String, Value>, PartError> {
    let part: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
        .map_err(|error| PartError::Invalid(format!("unreadable JSON in {path}: {error}")))?;
    let Value::Object(part) = part else {
        return Err(PartError::Invalid(format!("the file {path} holds no JSON object")));
    };
    for key in PART_LISTS {
        if part.get(key).is_some_and(|value| !value.is_null() && !value.is_array()) {
            return Err(PartError::Invalid(format!("{path}: `{key}` must be an array")));
        }
    }
    Ok(part)
}

/// Hash and parse the same bytes, in part-number order. Apply uses this draft directly, even
/// when a previously joined output exists.
fn join_parts(job: &Value) -> std::result::Result<Option<JoinedParts>, PartError> {
    let count = part_count(job);
    if count < 2 {
        return Ok(None);
    }
    let out = field(job, "out");
    let mut joined = Map::new();
    let mut hashes = Vec::with_capacity(count);
    for key in PART_LISTS {
        joined.insert(key.to_string(), json!([]));
    }
    let mut invalid = None;
    for k in 1..=count {
        let path = part_file(&out, k);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(PartError::Missing(format!("no JSON file for part {k} at {path}")));
            }
            Err(error) => {
                invalid.get_or_insert_with(|| PartError::Invalid(format!("cannot read part {k} at {path}: {error}")));
                continue;
            }
        };
        hashes.push(crate::canon::sha256_hex(&bytes));
        let part = match parse_part(&path, &bytes) {
            Ok(part) => part,
            Err(error) => {
                invalid.get_or_insert(error);
                continue;
            }
        };
        for (key, list) in joined.iter_mut() {
            if let Some(items) = part.get(key).and_then(Value::as_array) {
                list.as_array_mut().expect("joined list").extend(items.iter().cloned());
            }
        }
    }
    if let Some(error) = invalid {
        return Err(error);
    }
    Ok(Some(JoinedParts { draft: Value::Object(joined), hashes: json!(hashes) }))
}

fn bound_parts(job: &Value, retry: bool) -> std::result::Result<Option<JoinedParts>, PartError> {
    let joined = join_parts(job)?;
    if let Some(parts) = &joined {
        match job.get("part_hashes") {
            Some(hashes) if *hashes != parts.hashes => {
                return Err(PartError::Invalid("multipart draft differs from persisted part_hashes".into()));
            }
            None if retry => {
                return Err(PartError::Invalid("multipart retry has no persisted part_hashes".into()));
            }
            _ => {}
        }
    }
    Ok(joined)
}

fn retry_allows(only: Option<&HashSet<String>>, key: &str) -> bool {
    only.is_none_or(|keys| keys.contains(key))
}

fn retain_refused_siblings(draft: &mut Value, only: &HashSet<String>) {
    for list in ["adds", "skips", "links", "none"] {
        let retained = ps_items(&draft[list]).into_iter().filter(|entry| {
            let key = match list {
                "adds" => format!("add:{}", field(entry, "span").trim()),
                "skips" => format!("skip:{}", field(entry, "unit").trim()),
                "links" => format!("{}<-{}", field(entry, "to"), field(entry, "from")),
                _ => format!("none:{}", field(entry, "orphan")),
            };
            only.contains(&key)
        }).collect();
        draft[list] = Value::Array(retained);
    }
}

/// The groups a review job holds: none for a job that is not a group job.
fn job_groups(job: &Value) -> Vec<i64> {
    ps_items(&job["groups"]).iter().filter_map(Value::as_i64).collect()
}

/// A logged span as a job reads it: the line ranges alone, when the log also names the bare file;
/// a bare file by its name in the staging folder, never the path it was logged with.
fn ranged_only(span: &str) -> String {
    let ranged: Vec<&str> = span.split(';').map(str::trim).filter(|token| coverage::parse_spans(token).iter().any(|s| s.start.is_some())).collect();
    if !ranged.is_empty() {
        return ranged.join("; ");
    }
    coverage::parse_spans(span).iter().map(|s| format!("sections/{}", s.section)).collect::<Vec<_>>().join("; ")
}

/// The group a Card of the book belongs to: the number of its address' first path component
/// (`Key/5|a|b` is group 5; a group's anchor is `Key/5`).
fn group_of(book: &str, address: &str) -> Option<i64> {
    let rest = if book.is_empty() { address } else { address.strip_prefix(book)?.strip_prefix('/')? };
    let component = rest.split('/').next().unwrap_or(rest);
    let digits: String = component.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// One uncovered unit of a group and the Card its fill note is filed under (#187): the note
/// covering the unit before the gap, else the group's anchor.
#[derive(Clone, Debug, PartialEq)]
struct Fill {
    section: String,
    start: usize,
    end: usize,
    text: String,
    parent: String,
}

impl Fill {
    /// The unit as the coverage command names it: `s05.md:120-128`.
    fn unit(&self) -> String {
        if self.end > self.start {
            format!("{}:{}-{}", self.section, self.start, self.end)
        } else {
            format!("{}:{}", self.section, self.start)
        }
    }
}

/// The fill target of every uncovered unit of one section. `covers` says whether an address is a
/// note of the group this cycle may file a new Card under.
fn fills_of(section: &str, units: &[coverage::UnitReport], anchor: &str, covers: &dyn Fn(&str) -> bool) -> Vec<Fill> {
    let mut out = Vec::new();
    let mut last: Option<String> = None;
    for unit in units {
        if !unit.covered_by.is_empty() {
            if let Some(at) = unit.covered_by.iter().find(|at| covers(at)) {
                last = Some(at.clone());
            }
            continue;
        }
        if unit.skip.is_some() {
            continue;
        }
        out.push(Fill {
            section: section.to_string(),
            start: unit.start,
            end: unit.end,
            text: unit.text.clone(),
            parent: last.clone().unwrap_or_else(|| anchor.to_string()),
        });
    }
    out
}

/// The text of a span's lines from the staged sections; empty when the span names only a file or
/// the section is not staged.
fn span_text(staging: &str, span: &str) -> String {
    if staging.is_empty() || span.trim().is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for s in coverage::parse_spans(span) {
        let (Some(start), Some(end)) = (s.start, s.end) else {
            continue;
        };
        let path = join_path(staging, &format!("sections\\{}", s.section));
        let Ok(lines) = file_lines(&path) else {
            continue;
        };
        if !out.is_empty() {
            out.push_str(&format!("…{NL}"));
        }
        for line in lines.iter().take(end).skip(start.saturating_sub(1)) {
            out.push_str(line.trim_end());
            out.push_str(NL);
        }
    }
    out.trim_end().to_string()
}


/// Lines of a text file as Get-Content gives them.
fn file_lines(path: &str) -> Result<Vec<String>> {
    Ok(util::read_text(path)?.lines().map(str::to_string).collect())
}

/// The addresses of an `owned-gNN.txt` manifest that belong to the book's own Literature tree.
/// A digest builds Literature trees only; a pre-5.0 manifest also names the Topic Cards that
/// digest wrote, which zt-idea-grow now owns or removed (#190). An empty `book` keeps every line.
/// The groups a settled adoption closed (`ledger adopt -Settled`), from the staging's manifest: their owned
/// logs name Cards the reorganized Literature tree moved, and no check reads them.
fn closed_groups(staging: &str) -> HashSet<i64> {
    util::read_json(join_path(staging, "manifest.json"))
        .ok()
        .and_then(|m| m["groups"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter(|g| g["closed"] == json!(true))
        .filter_map(|g| g["n"].as_i64())
        .collect()
}

/// The group anchors of an extension (`prepare -Extend`), or None for an ordinary run. An extension's book
/// cycle reviews only the Cards filed under its own anchors: brandimarti2026reorganizing-appendix (2026-11-10)
/// picked the earlier digest's Model Card `1|d`, and its finish refused the draft (no model unit in this ledger).
fn extension_anchors(staging: &str, book: &str) -> Option<Vec<String>> {
    let manifest = util::read_json(join_path(staging, "manifest.json")).ok()?;
    manifest.get("extends").filter(|e| !e.is_null())?;
    Some(manifest["groups"].as_array()?.iter().filter_map(|g| g["n"].as_i64()).map(|n| format!("{book}/{n}")).collect())
}

/// True when `address` is an anchor or lies in the subtree under it (`key/11`, `key/11|a|2`).
fn under_anchor(address: &str, anchors: &[String]) -> bool {
    anchors.iter().any(|a| eq(address, a) || address.to_lowercase().starts_with(&format!("{}|", a.to_lowercase())))
}

fn owned_lines(path: &str, book: &str) -> Result<Vec<String>> {
    Ok(crate::ledger::read_manifest_text(path)?
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|at| {
            !at.is_empty()
                && (book.is_empty() || at == book || at.strip_prefix(book).is_some_and(|rest| rest.starts_with('/')))
        })
        .collect())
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
    repo.join("scripts").join("book-digest").to_string_lossy().into_owned()
}

/// zt-check on a --json file, without a `zt mcp` (a JSON check reads no Card).
fn check_offline(check: &Check) -> Result<Vec<String>> {
    let lines = match crate::check::run_lines_offline(&check.args()) {
        Ok(lines) => lines,
        Err(error) => bail!("zt-check did not run: {error:#}"),
    };
    if !lines.iter().any(|l| l.starts_with("faults: ") && l[8..].chars().all(|c| c.is_ascii_digit())) {
        bail!("zt-check did not run: {}", lines.join(" | "));
    }
    Ok(lines)
}

fn unique_temp(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = format!("{prefix}-{}-{:032x}.json", std::process::id(), nanos ^ ((N.fetch_add(1, Ordering::Relaxed) as u128) << 100));
    std::env::temp_dir().join(name).to_string_lossy().into_owned()
}

fn read_known_addresses(evidence: &Value) -> Result<HashSet<String>> {
    anyhow::ensure!(evidence["format"] == 1 && evidence["scope"] == "agent_literature"
        && evidence["observed_revision"].is_u64()
        && evidence["archive_id"].as_str().is_some_and(|id| !id.is_empty()),
        "invalid known_addresses evidence");
    let path = evidence["path"].as_str().context("missing known_addresses path")?;
    let digest = evidence["sha256"].as_str().context("missing known_addresses SHA-256")?;
    let bytes = std::fs::read(path).with_context(|| format!("read known_addresses evidence `{path}`"))?;
    anyhow::ensure!(crate::canon::sha256_hex(&bytes) == digest,
        "known_addresses SHA-256 mismatch for `{path}`");
    let addresses: HashSet<_> = std::str::from_utf8(&bytes)?.lines().map(str::to_owned).collect();
    anyhow::ensure!(evidence["count"].as_u64() == Some(addresses.len() as u64),
        "known_addresses count mismatch for `{path}`");
    Ok(addresses)
}

fn freeze_known_addresses(
    shared: &Path,
    archive_id: &str,
    revision: u64,
    addresses: impl IntoIterator<Item = String>,
) -> Result<Value> {
    use std::io::Write as _;
    let pointer = known_addresses_revision_path(shared, archive_id, revision)?;
    let addresses: BTreeSet<_> = addresses.into_iter().collect();
    let mut bytes = String::new();
    for at in &addresses {
        bytes.push_str(at);
        bytes.push('\n');
    }
    let sha256 = crate::canon::sha256_hex(bytes.as_bytes());
    std::fs::create_dir_all(shared)?;
    let path = shared.canonicalize()?.join(format!("known-addresses-{sha256}.txt"));
    if !path.try_exists()? {
        let mut temporary = tempfile::NamedTempFile::new_in(shared)?;
        temporary.write_all(bytes.as_bytes())?;
        temporary.as_file().sync_all()?;
        if let Err(error) = temporary.persist_noclobber(&path)
            && error.error.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(error.error).with_context(|| format!("publish known_addresses evidence `{}`", path.display()));
        }
    }
    let evidence = json!({"format":1,"scope":"agent_literature","archive_id":archive_id,
        "observed_revision":revision,"count":addresses.len(),"sha256":sha256,"path":path});
    read_known_addresses(&evidence)?;
    util::write_atomic(pointer, &ps::json_pretty(&json!({"evidence":evidence})))?;
    Ok(evidence)
}

fn known_addresses_revision_path(shared: &Path, archive_id: &str, revision: u64) -> Result<std::path::PathBuf> {
    anyhow::ensure!(!archive_id.is_empty() && archive_id.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
    }), "invalid archive id for known_addresses revision pointer");
    Ok(shared.join(format!("known-addresses-rev-{archive_id}-{revision}.json")))
}

fn known_addresses_for_revision(
    shared: &Path,
    archive_id: &str,
    revision: u64,
    load: impl FnOnce() -> Result<Vec<String>>,
) -> Result<Value> {
    let pointer = known_addresses_revision_path(shared, archive_id, revision)?;
    if pointer.try_exists()? {
        let mut cached = util::read_json(&pointer).context("invalid known_addresses revision pointer")?;
        let evidence = cached.get_mut("evidence").map(Value::take)
            .context("missing known_addresses revision evidence")?;
        let in_shared = evidence["sha256"].as_str().zip(evidence["path"].as_str()).is_some_and(|(sha, path)| {
            sha.len() == 64 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
                && shared.canonicalize().is_ok_and(|shared| {
                    shared.join(format!("known-addresses-{sha}.txt")).as_path() == Path::new(path)
                })
        });
        anyhow::ensure!(in_shared && evidence["archive_id"] == archive_id
            && evidence["observed_revision"].as_u64() == Some(revision),
            "invalid known_addresses binding at {}", pointer.display());
        read_known_addresses(&evidence)?;
        return Ok(evidence);
    }
    freeze_known_addresses(shared, archive_id, revision, load()?)
}

/// The audit RPC returns the archive location. Pin the address-only read to that same view.
fn audit_address_catalogue(identity: &Value, revision: u64) -> Result<Vec<String>> {
    let path = identity["path"].as_str().context("missing Card audit archive path")?;
    let mut conn = rusqlite::Connection::open_with_flags(Path::new(path).join("zt.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let tx = conn.transaction()?;
    let meta = |key: &str| tx.query_row("SELECT value FROM metadata WHERE key = ?1", [key],
        |row| row.get::<_, String>(0));
    let archive_id = meta("archive_id")?;
    anyhow::ensure!(identity["id"].as_str() == Some(archive_id.as_str())
        && meta("archive_revision")?.parse::<u64>()? == revision,
        "incomplete Card address catalogue: changing read view");
    let mut query = tx.prepare(
        "SELECT COALESCE(c.location, c.citation_key)
         FROM trees home CROSS JOIN coordinates f ON f.tree_id = home.tree_id
         CROSS JOIN card_identity i ON i.filing_coord_id = f.coord_id AND i.status = 'live'
         CROSS JOIN cards c ON c.row_id = i.card_row
         WHERE home.role = 'literature' AND c.workspace = 'agent'",
    )?;
    let addresses = query.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(addresses)
}

/// Attach each catalogue Card's outgoing Links (and their kinds) from the scoped Link list. The
/// catalogue holds the Literature trees only (docs/literature-only-digest-design.md). Skip Topic
/// Cards and Connection Cards outside the catalogue. A missing Literature endpoint is incomplete.
fn attach_book_links(
    metadata: &mut [Value],
    positions: &BTreeMap<String, usize>,
    graph: &Value,
) -> Result<HashMap<String, String>> {
    for card in metadata.iter_mut() {
        card["links"] = json!([]);
        card["kinds"] = json!({});
    }
    let mut aliases = HashMap::new();
    let outside_catalogue = |address: &str| {
        zt_check::mcp::scope::is_topic_address(address)
            || (address.contains('~') && !positions.contains_key(address))
    };
    for link in graph["links"].as_array().context("incomplete book relationship list")? {
        let source = link["source_address"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| link["source"].as_str())
            .context("incomplete book Link source")?;
        let target = link["target_address"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| link["target"].as_str())
            .context("incomplete book Link target")?;
        if outside_catalogue(source) || outside_catalogue(target) {
            continue;
        }
        let source_index = *positions.get(source).context("incomplete book relationship source catalogue")?;
        let broken = link["broken"].as_bool().context("incomplete book Link existence")?;
        if !broken {
            if !positions.contains_key(target) {
                bail!("incomplete book relationship target catalogue `{target}`");
            }
            if let Some(authored) = link["target"].as_str().filter(|authored| *authored != target) {
                aliases.insert(authored.to_owned(), target.to_owned());
            }
            metadata[source_index]["links"].as_array_mut().unwrap().push(json!(target));
            if let Some(kind) = link["kind"].as_str() {
                metadata[source_index]["kinds"][target] = json!(kind);
            }
        }
    }
    Ok(aliases)
}

fn unknown_card_audit_tool(error: &anyhow::Error) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    let message = message.strip_prefix("zt: ").unwrap_or(&message);
    message.strip_prefix("unknown tool").is_some_and(|tool| {
        matches!(tool.trim_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '`' | '\'' | '"')),
            "" | "book_card_audit_inputs")
    })
}

fn decode_scoped_card_inputs(
    book: &str,
    group_only: bool,
    declared: &BTreeSet<String>,
    mut view: Value,
) -> Result<CardAuditInputs> {
    anyhow::ensure!(view["complete"] == true && view["tree"] == book, "incomplete book Card audit inputs for `{book}`");
    let revision = view["archive_revision"].as_u64().context("missing book Card audit revision")?;
    let identity = view["archive_identity"].take();
    anyhow::ensure!(identity["id"].as_str().is_some_and(|id| !id.is_empty())
        && identity["path"].as_str().is_some_and(|path| !path.is_empty()),
        "missing book Card audit archive identity");
    let declared_rows = view["declared_members"].as_array().context("missing book Card audit declarations")?;
    anyhow::ensure!(declared_rows.len() == declared.len(), "incomplete Card ownership declarations");
    let mut declared_live = BTreeSet::new();
    for (at, row) in declared.iter().zip(declared_rows) {
        anyhow::ensure!(row["address"] == *at && row["exists"] == true,
            "missing declared Card `{at}` in book Card audit");
        anyhow::ensure!(row["workspace"] == "agent", "Card ownership includes a read-only human Card");
        let tree = row["tree"].as_str().context("missing declared Card tree")?;
        anyhow::ensure!(tree == book, "owned Card `{at}` belongs to another Literature tree `{tree}`");
        declared_live.insert(row["canonical"].as_str().context("missing canonical declared Card address")?.to_owned());
    }
    let facts = &view["classification_facts"];
    let mut literature: HashSet<String> = serde_json::from_value(facts["literature_trees"].clone())
        .context("missing book Card audit Literature trees")?;
    let anchors = serde_json::from_value(facts["anchors"].clone()).context("missing book Card audit anchor counts")?;
    anyhow::ensure!(literature.contains(book), "no agent Literature tree `{book}`");
    if group_only {
        literature.retain(|tree| tree == book);
    }
    let mut rows = BTreeMap::new();
    let members = view["members"].as_array_mut().map(std::mem::take).context("missing book Card audit members")?;
    for mut card in members {
        let at = card["address"].as_str().context("missing audit member address")?.to_owned();
        anyhow::ensure!(card["workspace"] == "agent", "Card ownership includes a read-only human Card");
        anyhow::ensure!(card["tree"] == book, "owned Card `{at}` belongs to another Literature tree `{}`", field(&card, "tree"));
        card["parent"] = card["parent_address"].clone();
        anyhow::ensure!(rows.insert(at, card).is_none(), "duplicate book Card audit member");
    }
    anyhow::ensure!(declared_live.iter().all(|at| rows.contains_key(at))
        && (!group_only || declared_live.len() == rows.len()), "incomplete declared Card membership");
    let addresses = rows.keys().cloned().collect();
    let supplied_term = view["term_table"].take();
    // Book members permit the legacy binary title ordering even if the RPC's selected table
    // was picked in natural address order. A group can use its supplied out-of-scope table.
    let term = if group_only {
        supplied_term["address"].as_str().map(str::to_owned)
    } else {
        rows.iter().find(|(_, card)| TERMS_TITLE.is_match(&field(card, "title")))
            .map(|(at, _)| at.clone())
            .or_else(|| supplied_term["address"].as_str().map(str::to_owned))
    };
    if !supplied_term.is_null() {
        let at = supplied_term["address"].as_str().context("missing Term table address")?;
        if term.as_deref() == Some(at) {
            rows.entry(at.to_owned()).or_insert(supplied_term);
        }
    }
    for card in view["parent_context"].as_array_mut().map(std::mem::take).context("missing Card parent context")? {
        let at = card["address"].as_str().context("missing parent context address")?;
        rows.entry(at.to_owned()).or_insert(card);
    }
    let aliases = serde_json::from_value(view["link_aliases"].take()).context("missing book Card audit link aliases")?;
    let mut sources = view["incoming_sources"].as_array_mut().map(std::mem::take)
        .context("missing incoming Card audit sources")?;
    sources.retain(|card| {
        let at = field(card, "address");
        literature.contains(&field(card, "tree"))
            && !zt_check::mcp::scope::is_topic_address(&at)
            && !at.contains('~')
    });
    sources.sort_by(|left, right| left["tree"].as_str().cmp(&right["tree"].as_str())
        .then_with(|| left["address"].as_str().cmp(&right["address"].as_str())));
    Ok(CardAuditInputs {revision, identity, addresses, rows, term, sources, aliases, literature, anchors, legacy_known: None})
}

fn card_audit_inbound(
    inputs: &CardAuditInputs,
    selected: &BTreeSet<String>,
) -> (HashMap<String, Vec<String>>, HashMap<String, i64>) {
    let mut inbound: HashMap<String, Vec<String>> = HashMap::new();
    let mut kinded: HashMap<String, i64> = HashMap::new();
    let mut seen = HashSet::new();
    for card in &inputs.sources {
        let targets = card.get("targets").unwrap_or(&card["links"]);
        let Some(targets) = targets.as_array().filter(|links| !links.is_empty()) else {
            continue;
        };
        let source = field(card, "address");
        let source_card = inputs.rows.get(&source).unwrap_or(card);
        let category = zt_check::graph::category(source_card, &inputs.literature, &inputs.anchors);
        let carrier = if inputs.legacy_known.is_some() { source_card } else { card };
        let kinds: Vec<_> = ps::keys(&carrier["kinds"])
            .into_iter().map(|target| inputs.aliases.get(&target).cloned().unwrap_or(target)).collect();
        for target in ps::select_unique(targets.iter().map(s)) {
            if !selected.contains(&target) || !seen.insert((source.clone(), target.clone())) {
                continue;
            }
            inbound.entry(target.clone()).or_default().push(source.clone());
            if target != source && is_in(&target, &kinds) && category == "idea" {
                *kinded.entry(target).or_default() += 1;
            }
        }
    }
    (inbound, kinded)
}

fn is_live_agent_literature_target(card: &Value) -> bool {
    card["workspace"] == "agent"
        && match card.get("home_role").filter(|role| !role.is_null()) {
            Some(role) => role == "literature",
            None => card["tree"].as_str().is_some_and(|tree| {
                !tree.is_empty() && !tree.contains('~') && !zt_check::mcp::scope::is_topic_address(tree)
            }),
        }
}

fn authored_link_targets(body: &str) -> impl Iterator<Item = &str> {
    zt_check::text::link_occurrences(body).into_iter().map(|link| link.target)
}

fn introduced_link_targets(old: &str, new: &str) -> Vec<String> {
    let existing: HashSet<_> = authored_link_targets(old).collect();
    authored_link_targets(new).filter(|target| !existing.contains(target)).map(str::to_owned).collect()
}

fn draft_link_targets(draft: &Value) -> Vec<String> {
    authored_link_targets(&field(draft, "body")).map(str::to_owned).collect()
}

fn link_target_fault(missing: &[String]) -> Option<String> {
    (!missing.is_empty()).then(|| format!(
        "Links to Cards that do not exist: {}",
        missing.iter().map(|target| format!("[[{target}]]")).collect::<Vec<_>>().join(" ")
    ))
}

impl Compiler {
    fn zt(&mut self) -> Result<&mut Zt> {
        if self.zt.is_none() {
            self.zt = Some(crate::zt::start()?);
        }
        Ok(self.zt.as_mut().unwrap())
    }

    fn fix_doc(&self) -> String {
        join_path(&self.scripts, "dsh-card-instructions.zh.md")
    }

    fn orphan_doc(&self) -> String {
        join_path(&self.scripts, "dsh-orphan-instructions.zh.md")
    }

    fn save_state(&self) -> Result<()> {
        util::write_atomic(&self.state_file, &ps::json_pretty(&self.state))
    }

    fn print_last(value: &Value) -> Result<()> {
        util::print_line(&ps::json_compact(value))
    }

    fn rule_list(&self) -> Vec<String> {
        RULE_SPLIT.split(&field(&self.state, "rules")).filter(|r| !r.is_empty()).map(str::to_string).collect()
    }

    fn hard_faults(&self, audit: &AuditView, address: &str) -> Vec<(String, String)> {
        let rules = self.rule_list();
        // A line the checker published as `(advisory)` is not a hard fault (S06,
        // R0187): the severity rides on the line, not on a private rule list.
        audit
            .all_faults(address)
            .iter()
            .filter(|(rule, message)| is_in(rule, &rules) && !message.contains("(advisory)"))
            .cloned()
            .collect()
    }

    fn next_seq(&mut self) -> i64 {
        let seq = self.state["seq"].as_i64().unwrap_or(0) + 1;
        self.state["seq"] = json!(seq);
        seq
    }

    /// New plans pin an immutable catalogue. Older plans carry their own before copy.
    fn known(&mut self) -> Result<&HashSet<String>> {
        if self.known.is_none() {
            let set = if let Some(evidence) = self.state.get("known_addresses") {
                read_known_addresses(evidence)?
            } else {
                let path = join_path(&self.p.work, "before\\audit-addresses.txt");
                file_lines(&path)?.into_iter().filter(|a| !a.is_empty()).map(|a| a.trim().to_string()).collect()
            };
            self.known = Some(set);
        }
        Ok(self.known.as_ref().unwrap())
    }

    fn read_live_link_targets(&mut self, missing: &[String]) -> Result<Vec<(String, Value)>> {
        Ok(self.zt()?.cards_optional(missing, "text")?.resolved)
    }

    fn unknown_link_targets(&mut self, targets: Vec<String>, live: bool) -> Result<Vec<String>> {
        self.unknown_link_targets_with(targets, live, Self::read_live_link_targets)
    }

    fn check_link_targets(
        &mut self,
        targets: Vec<String>,
        live: bool,
        fetch: impl FnOnce(&mut Self, &[String]) -> Result<Vec<(String, Value)>>,
    ) -> Result<Option<String>> {
        if targets.is_empty() {
            return Ok(None);
        }
        Ok(link_target_fault(&self.unknown_link_targets_with(targets, live, fetch)?))
    }

    fn unknown_link_targets_with(
        &mut self,
        mut targets: Vec<String>,
        live: bool,
        fetch: impl FnOnce(&mut Self, &[String]) -> Result<Vec<(String, Value)>>,
    ) -> Result<Vec<String>> {
        let scoped_live = live && self.state.get("known_addresses").is_some();
        let frozen = self.known()?;
        if !scoped_live {
            targets.retain(|target| !frozen.contains(target));
            return Ok(targets);
        }
        // Frozen membership proves what precheck saw. Apply must revalidate every
        // new target against the current archive, including frozen positives.
        targets.retain(|target| !self.live_known.contains(target));
        if !targets.is_empty() {
            let mut seen = HashSet::new();
            let missing: Vec<_> = targets.iter().filter(|target| seen.insert((*target).clone())).cloned().collect();
            for (requested, card) in fetch(self, &missing)? {
                if is_live_agent_literature_target(&card) {
                    self.live_known.insert(requested);
                }
            }
            targets.retain(|target| !self.live_known.contains(target));
        }
        Ok(targets)
    }

    /// The precheck line of a job file, with absolute paths.
    fn self_check(&self, id: &str) -> Result<String> {
        let dir = std::path::absolute(&self.p.work)?.to_string_lossy().into_owned();
        Ok(format!("SELF-CHECK: zt-digest card -Step precheck -Work \"{dir}\" -Job {id}"))
    }

    fn add_self_check(&self, sb: &mut String, id: &str) -> Result<()> {
        sb.push_str(&format!("写完 JSON 文件后，按说明的“自查”一节运行这条自查命令：{NL}{NL}{}{NL}{NL}", self.self_check(id)?));
        Ok(())
    }

    /// The group's uncovered units with the Card each fill note is filed under (#187).
    fn fills_of_group(&self, audit: &AuditView, coverage: &coverage::Coverage, group: &coverage::Group) -> Vec<Fill> {
        let book = self.book_key();
        let covers = |at: &str| {
            group_of(&book, at) == Some(group.n) && audit.card(at).is_some_and(|c| is_in(&field(c, "category"), &["idea", "anchor"]))
        };
        let mut out = Vec::new();
        for section in &coverage.sections {
            if section.group != Some(group.n) {
                continue;
            }
            out.extend(fills_of(&section.file, &section.detail, &group.anchor, &covers));
        }
        out
    }

    /// The C3 numbers of a group's Cards: a number the Card states that its source lines do not.
    fn c3_of_group(coverage: &coverage::Coverage, book: &str, group: i64) -> Vec<(String, Vec<String>)> {
        coverage
            .cards
            .iter()
            .filter(|card| group_of(book, &card.address) == Some(group) && !card.missing.is_empty())
            .map(|card| (card.address.clone(), card.missing.clone()))
            .collect()
    }

    /// The task file's C3 block (#187): a number a Card states that its source lines do not carry.
    fn c3_block(coverage: &coverage::Coverage, book: &str, group: i64) -> String {
        Self::c3_block_of(&Self::c3_of_group(coverage, book, group))
    }

    /// The C3 block of the numbers already collected.
    fn c3_block_of(c3: &[(String, Vec<String>)]) -> String {
        if c3.is_empty() {
            return String::new();
        }
        let mut sb = format!("## C3：卡片里的数字不在它的原文行里（{}）{NL}{NL}核对原文：数字错了就改正；原文没有这个数字时，在正文里说明它是推算，并把说明句写成 `（解释）……`。{NL}{NL}", c3.len());
        for (at, numbers) in c3 {
            sb.push_str(&format!("- `{at}`：{}{NL}", numbers.join("、")));
        }
        sb.push_str(NL);
        sb
    }

    /// One review-and-fill job (#187): whole groups, each with every writable Card and the text of
    /// its source lines, its uncovered units and C3 numbers, then the job's orphan-link candidates
    /// (#191), under one prompt and one self-check.
    fn group_job(&mut self, audit: &AuditView, model: Option<&Relatedness>, parts: &[GroupPart]) -> Result<Value> {
        let seq = self.next_seq();
        let id = format!("fix-{seq:02}");
        let out = join_path(&self.out_dir, &format!("{id}.json"));
        let numbers: Vec<String> = parts.iter().map(|p| p.group.n.to_string()).collect();
        let numbers = numbers.join("、");
        let total: usize = parts.iter().map(|p| p.cards.len()).sum();
        let mut sb = format!(
            "# 任务 {id}（第 {numbers} 组，共 {total} 张卡）{NL}{NL}本任务审查这些组的文献笔记：逐张对照原文，按说明改写有问题的卡片；并为下面“未覆盖的段落”补写卡片或写明跳过。只把结果写入 `{out}`。{NL}{NL}"
        );
        let orphan_part = parts.iter().any(|p| !p.orphans.is_empty());
        let count = total.div_ceil(CARDS_PER_PART).max(1) + usize::from(orphan_part);
        sb.push_str(&format!("本任务分 {count} 部分，这条消息是第 1 部分。{NL}{NL}"));
        let mut messages: Vec<String> = Vec::new();
        let parent_title = |a: &str| -> String {
            if a.is_empty() {
                return String::new();
            }
            audit.card(a).map(|c| field(c, "title")).unwrap_or_default()
        };
        let mut placed = 0usize;
        let mut part_no = 0usize;
        // A job of one message writes its draft itself.
        let heading = |k: usize| format!("# 第 {k} 部分（共 {count} 部分）：结果写入 `{}`{NL}{NL}", if count == 1 { out.clone() } else { part_file(&out, k) });
        let mut addresses: Vec<String> = Vec::new();
        let mut fill_json: Vec<Value> = Vec::new();
        let mut orphans: Vec<Value> = Vec::new();
        for part in parts {
            let n = part.group.n;
            if part_no == 0 || placed == CARDS_PER_PART {
                if part_no > 0 {
                    messages.push(std::mem::take(&mut sb));
                }
                part_no += 1;
                placed = 0;
                sb.push_str(&heading(part_no));
            }
            sb.push_str(&format!("## 第 {n} 组{NL}{NL}"));
            if !part.fills.is_empty() {
                let anchor = &part.group.anchor;
                sb.push_str(&format!("## 未覆盖的段落（{}）{NL}{NL}每段写一条 `adds`（标题、正文和一个有行号的 span），或一条 `skips`（理由只取 致谢、参考文献、目录、版式、重复）。{NL}{NL}", part.fills.len()));
                for fill in &part.fills {
                    let parent = if fill.parent == *anchor {
                        format!("作为本组锚点 `{anchor}` 的侧后继")
                    } else {
                        format!("作为 `{}` 的侧后继", fill.parent)
                    };
                    sb.push_str(&format!("### `{}` {parent}{NL}{NL}````markdown{NL}{}{NL}````{NL}{NL}", fill.unit(), fill.text.trim_end()));
                    fill_json.push(json!({"unit": fill.unit(), "section": fill.section, "start": fill.start, "end": fill.end, "text": fill.text, "parent": fill.parent}));
                }
            }
            if !part.c3.is_empty() {
                sb.push_str(&Self::c3_block_of(&part.c3));
            }
            sb.push_str(&format!("## 本组卡片（{}）{NL}{NL}", part.cards.len()));
            for card in &part.cards {
                if placed == CARDS_PER_PART {
                    messages.push(std::mem::take(&mut sb));
                    part_no += 1;
                    placed = 0;
                    sb.push_str(&heading(part_no));
                }
                placed += 1;
                let a = field(card, "address");
                let faults = self.hard_faults(audit, &a);
                let span = field(&self.state["src"], &a);
                let text = span_text(&self.p.staging, &span);
                sb.push_str(&format_card(card, &faults, &parent_title(&field(card, "parent")), "", &ranged_only(&span), &text));
                addresses.push(a);
            }
            orphans.extend(part.orphans.iter().cloned());
        }
        // #191: the orphan Links of these groups, in the same task and the same draft.
        let (block, candidates) = match model {
            Some(model) => self.orphan_block(audit, model, &orphans, "本任务的孤立卡片"),
            None => (String::new(), Map::new()),
        };
        if !block.is_empty() {
            messages.push(std::mem::take(&mut sb));
            sb.push_str(&heading(count));
        }
        sb.push_str(&block);
        self.add_self_check(&mut sb, &id)?;
        messages.push(sb);
        let file = join_path(&self.p.work, &format!("{id}.md"));
        let mut then: Vec<Value> = Vec::new();
        for (k, message) in messages.iter().enumerate() {
            if k == 0 {
                util::write_text(&file, message)?;
            } else {
                let path = join_path(&self.p.work, &format!("{id}.p{}.md", k + 1));
                util::write_text(&path, message)?;
                then.push(json!({ "files": [path], "prompt": PART_PROMPT }));
            }
        }
        let mut job = json!({
            "kind": "fix", "file": file, "out": out, "cards": addresses, "applied": false,
            "groups": parts.iter().map(|p| p.group.n).collect::<Vec<_>>(), "fills": fill_json, "parts": count,
        });
        if !orphans.is_empty() {
            job["orphans"] = json!(orphans.iter().map(|o| field(o, "address")).collect::<Vec<_>>());
            job["candidates"] = Value::Object(candidates);
        }
        self.state["jobs"][&id] = job;
        // Both instruction files, the shared ones first: DeepSeek caches that prefix (#191).
        if orphans.is_empty() {
            Ok(json!({ "id": id, "files": [self.fix_doc(), file], "prompt": BOTH_PROMPT, "then": then }))
        } else {
            Ok(json!({
                "id": id, "files": [self.fix_doc(), self.orphan_doc(), file], "prompt": BOTH_PROMPT, "then": then,
                // The compact list reads the job's orphan half from this field (#191).
                "orphans": orphans.iter().map(|o| field(o, "address")).collect::<Vec<_>>()
            }))
        }
    }

    // --- the audit -------------------------------------------------------------------------------

    fn group_addresses(&self) -> Result<Vec<String>> {
        let staging = field(&self.state, "staging");
        if staging.is_empty() {
            bail!("-Groups needs -Staging (owned-gNN.txt)");
        }
        let book = field(&self.state, "book");
        let groups = field(&self.state, "groups");
        let mut addresses = BTreeSet::new();
        let closed = closed_groups(&staging);
        for group in RULE_SPLIT.split(&groups).filter(|g| !g.is_empty()) {
            let n = match group.parse::<i64>() {
                Ok(n) => n,
                Err(_) => group.parse::<f64>().map(ps::ps_int)?,
            };
            if closed.contains(&n) {
                continue;
            }
            addresses.insert(format!("{book}/{n}"));
            let path = join_path(&staging, &format!("owned-g{n:02}.txt"));
            addresses.extend(owned_lines(&path, &book)
                .with_context(|| format!("incomplete group input: owned manifest `{path}`"))?);
        }
        Ok(addresses.into_iter().collect())
    }

    /// Local groups need owned inputs; book cycles also need inferred book
    /// members and incoming agent carriers. Neither needs unrelated bodies.
    /// The scoped audit is a pure read: a changing view reads it again (util::CHANGING_VIEW_WAITS), so
    /// a Card step that holds a claim is not lost to another run's writes (liu2026managing, 2026-11-11).
    fn invoke_scoped_audit(&mut self, dir: &str, group_only: bool) -> Result<AuditView> {
        util::retry_changing_view(
            true,
            &util::CHANGING_VIEW_WAITS,
            |seconds| std::thread::sleep(std::time::Duration::from_secs(seconds)),
            || self.invoke_scoped_audit_once(dir, group_only),
        )
    }

    fn declared_card_addresses(&self, group_only: bool) -> Result<BTreeSet<String>> {
        if group_only {
            return Ok(self.group_addresses()?.into_iter().collect());
        }
        let mut declared = BTreeSet::new();
        let staging = field(&self.state, "staging");
        if !staging.is_empty() {
            let files = crate::ledger::list_manifest_files(Path::new(&staging), "owned-g")
                .with_context(|| format!("incomplete ownership staging `{staging}`"))?;
            // A group a settled adoption closed names Cards the reorganized tree moved.
            let closed = closed_groups(&staging);
            for path in files {
                let name = path.file_name().unwrap().to_string_lossy().to_ascii_lowercase();
                if name.trim_start_matches("owned-g").trim_end_matches(".txt").parse::<i64>().is_ok_and(|n| closed.contains(&n)) {
                    continue;
                }
                declared.extend(owned_lines(&path.to_string_lossy(), &self.book_key())?);
            }
        }
        Ok(declared)
    }

    fn invoke_scoped_audit_once(&mut self, dir: &str, group_only: bool) -> Result<AuditView> {
        let book = field(&self.state, "book");
        let declared = self.declared_card_addresses(group_only)?;
        let reply = self.zt()?.call("book_card_audit_inputs", json!({
            "tree": book, "scope": if group_only { "group" } else { "book" },
            "declared_addresses": declared, "include_orphan_context": !group_only,
        }));
        let inputs = match reply {
            Ok(view) => self.scoped_card_inputs(&book, group_only, &declared, view)?,
            Err(error) if unknown_card_audit_tool(&error) => self.legacy_card_inputs(&book, group_only, declared)?,
            Err(error) => return Err(error),
        };
        self.write_card_audit(dir, &book, group_only, inputs)
    }

    fn scoped_card_inputs(
        &mut self, book: &str, group_only: bool, declared: &BTreeSet<String>, view: Value,
    ) -> Result<CardAuditInputs> {
        let mut inputs = decode_scoped_card_inputs(book, group_only, declared, view)?;
        if group_only && inputs.addresses.is_empty() {
            // All requested groups may have been closed by adoption. There is no member
            // left in the reply that can confirm the Workspace of the root.
            let (read, identity) = self.zt()?.cards_with_identity(&[book.to_owned()], "text")?;
            anyhow::ensure!(read.archive_revision == inputs.revision && identity.as_ref() == Some(&inputs.identity),
                "incomplete Card root input: changing read view");
            anyhow::ensure!(read.cards.first().is_some_and(|card| card["workspace"] == "agent"),
                "no agent Literature tree `{book}`");
        }
        let carriers: Vec<_> = inputs.sources.iter().filter_map(|card| {
            let at = field(card, "address");
            // The server supplies authored kinds. Only possible Idea carriers need the text
            // facts that distinguish substantive Ideas from prose structure and restatements.
            let category = zt_check::graph::category(card, &inputs.literature, &inputs.anchors);
            (matches!(category.as_str(), "idea" | "structure")
                && inputs.rows.get(&at).is_none_or(|row| row["body"].is_null())).then_some(at)
        }).collect();
        if !group_only && !carriers.is_empty() {
            let (read, identity) = self.zt()?.cards_with_identity(&carriers, "text")?;
            anyhow::ensure!(read.archive_revision == inputs.revision && identity.as_ref() == Some(&inputs.identity),
                "incomplete Card carrier inputs: changing read view");
            for mut card in read.cards {
                card["parent"] = card["parent_address"].clone();
                let at = field(&card, "address");
                if card["restatement"] != true || inputs.rows.contains_key(&at) {
                    inputs.rows.insert(at, card);
                } else if let Some(source) = inputs.sources.iter_mut().find(|source| source["address"] == at) {
                    source["restatement"] = json!(true);
                }
            }
        }
        Ok(inputs)
    }

    fn legacy_card_inputs(&mut self, book: &str, group_only: bool, declared: BTreeSet<String>) -> Result<CardAuditInputs> {
        let (probe, identity) = self.zt()?.cards_with_identity(&[], "text")?;
        let revision = probe.archive_revision;
        let mut details = crate::snapshot::read_literature_trees(self.zt()?)?;
        if details
            .iter()
            .any(|tree| tree["archive_revision"].as_u64() != Some(revision))
        {
            bail!("incomplete Card catalogue: changing read view");
        }
        if !details.iter().any(|tree| {
            field(tree, "tree") == book
                && field(tree, "workspace") == "agent"
                && field(tree, "zone") == "literature"
        }) {
            bail!("no agent Literature tree `{book}`");
        }
        let mut metadata: Vec<Value> = details
            .iter_mut()
            .filter_map(|tree| tree["cards"].as_array_mut())
            .flat_map(std::mem::take)
            .collect();
        let positions: BTreeMap<String, usize> = metadata
            .iter()
            .enumerate()
            .map(|(i, card)| (field(card, "address"), i))
            .collect();
        let catalogue_index = (!group_only).then(|| audit::book_of::book_index(&details, &metadata));
        let addresses: Vec<String> = if group_only {
            declared.into_iter().collect()
        } else {
            let catalogue_index = catalogue_index.as_ref().unwrap();
            let mut selected = declared;
            selected.extend(
                metadata
                    .iter()
                    .filter(|card| {
                        field(card, "workspace") == "agent"
                            && catalogue_index.book_of.get(&field(card, "address")).map(String::as_str) == Some(book)
                    })
                    .map(|card| field(card, "address")),
            );
            selected.into_iter().collect()
        };
        let aliases = if !group_only {
            let graph = self
                .zt()?
                .list_links_for(&addresses, Some(revision))
                .context("incomplete book relationship read")?;
            if graph["archive_revision"].as_u64().is_some_and(|found| found != revision) {
                bail!("incomplete book relationship read: changing read view");
            }
            attach_book_links(&mut metadata, &positions, &graph)?
        } else {
            HashMap::new()
        };
        let selected: BTreeSet<String> = addresses.iter().cloned().collect();
        let owned = self.zt()?.cards(&addresses, "text")?;
        if owned.archive_revision != revision {
            bail!("incomplete Card inputs: changing read view");
        }
        if owned
            .cards
            .iter()
            .any(|card| field(card, "workspace") != "agent")
        {
            bail!("Card ownership includes a read-only human Card");
        }
        // Topic ids are numeric; a letter-led tree is a Literature key.
        if let Some(card) = owned.cards.iter().find(|card| {
            let tree = card["tree"].as_str().unwrap_or_default();
            tree != book && tree.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        }) {
            bail!(
                "owned Card `{}` belongs to another Literature tree `{}`",
                field(card, "address"),
                field(card, "tree")
            );
        }
        let mut rows: BTreeMap<String, Value> = owned
            .cards
            .into_iter()
            .map(|card| (field(&card, "address"), card))
            .collect();
        let term = metadata
            .iter()
            .find(|card| field(card, "tree") == book && TERMS_TITLE.is_match(&field(card, "title")))
            .map(|card| field(card, "address"));
        let parents: BTreeSet<String> = rows
            .values()
            .map(|card| field(card, "parent_address"))
            .filter(|at| !at.is_empty() && !rows.contains_key(at))
            .collect();
        let mut required = BTreeSet::new();
        if let Some(at) = &term {
            if !rows.contains_key(at) {
                required.insert(at.clone());
            }
        }
        if let Some(catalogue_index) = &catalogue_index {
            for card in &metadata {
                if catalogue_index
                    .category
                    .get(&field(card, "address"))
                    .is_some_and(|category| category == "idea")
                    && ps_items(&card["links"])
                        .iter()
                        .any(|target| selected.contains(&s(target)))
                    && !rows.contains_key(&field(card, "address"))
                {
                    required.insert(field(card, "address"));
                }
            }
        }
        if !required.is_empty() {
            let extra = self
                .zt()?
                .cards(&required.into_iter().collect::<Vec<_>>(), "text")?;
            if extra.archive_revision != revision {
                bail!("incomplete Card inputs: changing read view");
            }
            for card in extra.cards {
                rows.insert(field(&card, "address"), card);
            }
        }
        // Parent context needs its fresh title, not its authored body.
        for at in parents {
            if !rows.contains_key(&at) {
                let position = *positions
                    .get(&at)
                    .context("incomplete parent title catalogue")?;
                rows.insert(at, metadata[position].clone());
            }
        }
        let literature: HashSet<_> = details.iter()
            .filter(|tree| field(tree, "kind") == "literature")
            .map(|tree| field(tree, "tree"))
            .filter(|tree| !group_only || tree == book)
            .collect();
        let mut anchors = HashMap::new();
        for card in &metadata {
            let tree = field(card, "tree");
            if literature.contains(&tree)
                && field(card, "address").split_once('/').is_some_and(|(_, slot)| {
                    !slot.is_empty() && slot.bytes().all(|byte| byte.is_ascii_digit())
                })
            {
                *anchors.entry(tree).or_default() += 1;
            }
        }
        for card in rows.values_mut() {
            card["parent"] = card["parent_address"].clone();
        }
        anyhow::ensure!(rows.keys().all(|at| positions.contains_key(at)), "incomplete group category metadata");
        if self.zt()?.cards(&[], "text")?.archive_revision != revision {
            bail!("incomplete Card inputs: changing read view");
        }
        let known = metadata.iter().filter(|card| card["workspace"] == "agent")
            .map(|card| field(card, "address")).collect();
        Ok(CardAuditInputs {revision, identity: identity.unwrap_or_default(), addresses, rows, term,
            sources: metadata, aliases, literature, anchors, legacy_known: Some(known)})
    }

    fn write_card_audit(&mut self, dir: &str, book: &str, group_only: bool, inputs: CardAuditInputs) -> Result<AuditView> {
        let selected: BTreeSet<_> = inputs.addresses.iter().cloned().collect();
        let (inbound, kinded) = if group_only { Default::default() } else { card_audit_inbound(&inputs, &selected) };
        let CardAuditInputs { revision, identity, addresses, rows, term, literature, anchors, legacy_known, .. } = inputs;
        let mut cards = Vec::new();
        let mut entries = Vec::new();
        let mut by = HashMap::new();
        for (at, mut card) in rows {
            let category = zt_check::graph::category(&card, &literature, &anchors);
            let primary = selected.contains(&at);
            card["category"] = json!(if primary {
                category.as_str()
            } else {
                "context"
            });
            card["book"] = if primary {
                json!(book)
            } else {
                let tree = field(&card, "tree");
                json!((card["workspace"] == "agent" && literature.contains(&tree)).then_some(tree))
            };
            card["kinds"] = json!(ps::keys(&card["kinds"]));
            if !group_only {
                card["inbound"] = json!(inbound.get(&at).cloned().unwrap_or_default());
                card["inbound_kinded"] = json!(kinded.get(&at).copied().unwrap_or(0));
            }
            if primary
                && (is_in(&category, WRITABLE)
                    || (!group_only && is_in(&category, &["event", "finding"]))
                    || (self.p.model_review && category == "model"))
            {
                entries.push(card.clone());
            }
            by.insert(ci(&at), cards.len());
            cards.push(card);
        }
        let orphan_check = if group_only {
            json!({"complete":false,"status":"not_run","archive_revision":revision})
        } else {
            let primary: Vec<_> = cards
                .iter()
                .filter(|card| selected.contains(&field(card, "address")))
                .cloned()
                .collect();
            let baseline = join_path(&self.p.work, "before/audit-cards.json");
            let mut changed = BTreeSet::new();
            let mut since = "command_start";
            if dir != join_path(&self.p.work, "before") && Path::new(&baseline).is_file() {
                let old = util::read_json(&baseline)?;
                let old: BTreeMap<_, _> = ps_items(&old)
                    .into_iter()
                    .filter(|card| field(card, "category") != "context")
                    .map(|card| {
                        (
                            field(&card, "address"),
                            crate::calls::authored_fingerprint(&card),
                        )
                    })
                    .collect();
                let current: BTreeMap<_, _> = primary
                    .iter()
                    .map(|card| {
                        (
                            field(card, "address"),
                            crate::calls::authored_fingerprint(card),
                        )
                    })
                    .collect();
                for at in old.keys().chain(current.keys()) {
                    if old.get(at) != current.get(at) {
                        changed.insert(at.clone());
                    }
                }
                since = "before";
            }
            let mut report = zt_check::graph::orphan_report(
                &primary,
                revision,
                &changed.into_iter().collect::<Vec<_>>(),
            )?;
            report["changes_since"] = json!(since);
            report
        };
        let term_card = term
            .as_ref()
            .and_then(|at| by.get(&ci(at)).map(|&i| &cards[i]));
        let checked = Self::style_check(&entries, term_card)?;
        let mut faults: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let mut lines = Vec::new();
        for (at, rule, text) in checked {
            lines.push(format!("{at} {rule} {text}"));
            faults.entry(ci(&at)).or_default().push((rule, text));
        }
        if dir == join_path(&self.p.work, "before") {
            let staging = field(&self.state, "staging");
            let base = if staging.is_empty() { &self.p.work } else { &staging };
            let shared = Path::new(base).parent().unwrap_or(Path::new(".")).join("_shared");
            let archive_id = identity["id"].as_str().context("missing Card audit archive id")?;
            self.state["known_addresses"] = known_addresses_for_revision(&shared, archive_id, revision, || {
                match legacy_known {
                    Some(known) => Ok(known),
                    None => audit_address_catalogue(&identity, revision),
                }
            })?;
            self.known = None;
        }
        std::fs::create_dir_all(dir)?;
        util::write_text(
            join_path(dir, "audit-cards.json"),
            &ps::json_pretty(&json!(cards)),
        )?;
        util::write_text(join_path(dir, "audit-faults.txt"), &lines.join(NL))?;
        let scope = if group_only { "groups" } else { "book" };
        let coverage = json!({"complete":true,"scope":{"kind":scope,"groups":self.state["groups"],"addresses":addresses,"checked_addresses":entries.iter().map(|card|field(card,"address")).collect::<Vec<_>>()},"archive_revision":revision,"global_checks":"not_run","relationship_checks":if group_only{"not_run"}else{"book"},"faults":lines.len()});
        let mut coverage = coverage;
        coverage["orphan_check"] = orphan_check.clone();
        util::write_text(join_path(dir, "audit.json"), &ps::json_pretty(&coverage))?;
        util::write_text(
            join_path(dir, "audit.md"),
            &format!(
                "# {scope} Card quality{NL}{NL}Required reads complete at archive revision {revision}. Global archive checks were not run.{NL}"
            ),
        )?;
        Ok(AuditView {
            cards,
            by,
            faults,
            orphan_check,
            archive_revision: json!(revision),
        })
    }

    fn invoke_audit(&mut self, dir: &str) -> Result<AuditView> {
        let needs_global = self
            .rule_list()
            .iter()
            .any(|rule| is_in(rule, WHOLE_WORKSPACE) || rule == "F4");
        let group_only = !field(&self.state, "groups").is_empty()
            && truthy(&self.state["no_orphans"])
            && !needs_global;
        self.invoke_scoped_audit(dir, group_only)
    }

    // --- writes ----------------------------------------------------------------------------------

    fn apply_guarded_edits(&mut self, edits: &[Value], current: &HashMap<String, Value>) -> Result<Vec<Written>> {
        let mut done = Vec::with_capacity(edits.len());
        for chunk in card_edit_chunks(edits) {
            match chunk {
                Ok(range) => {
                    let items = &edits[range];
                    let results = apply_card_edit_chunk(items, |items| {
                        self.zt()?.request("apply_batch", json!({"items": items}))
                    })?;
                    let addresses: Vec<_> = results.iter().filter_map(|result| {
                        let receipt = result.as_ref().ok()?;
                        receipt.replayed_fingerprint.as_ref()?;
                        Some(receipt.address.clone())
                    }).collect();
                    let replayed: HashMap<_, _> = if addresses.is_empty() {
                        HashMap::new()
                    } else {
                        self.zt()?.cards_optional(&addresses, "text")?.resolved.into_iter().collect()
                    };
                    done.extend(items.iter().zip(results).map(|(item, result)| {
                        result.and_then(|receipt| {
                            // A retained receipt predates this read. Recheck its Card before
                            // treating the parent as written and creating any splits.
                            if let Some(expected) = &receipt.replayed_fingerprint
                                && !replayed.get(&receipt.address).is_some_and(|card| {
                                    card["card_id"] == item["arguments"]["card_id"]
                                        && calls::authored_fingerprint(card).as_str() == expected.as_str()
                                })
                            {
                                return Err("the replayed Card no longer matches its edit receipt".to_owned());
                            }
                            Ok(receipt.address)
                        })
                    }));
                }
                Err(index) => {
                    // The batch has a stricter size limit than the single-Card API.
                    let args = &edits[index]["arguments"];
                    let base = &current[&ci(&field(args, "at"))]["text"];
                    let raw = self.zt()?.request("edit_card", json!({
                        "at": args["at"], "title": args["title"], "body": args["body"], "base": base,
                    }))?;
                    if let Some(refused) = card_edit_refusal(&raw)? {
                        done.push(Err(refused));
                    } else {
                        let reply = calls::identified_batch_reply(raw, "Card edit reply is not JSON")?;
                        done.push(Ok(reply["address"].as_str().context("Card edit reply has no address")?.to_owned()));
                    }
                }
            }
        }
        Ok(done)
    }

    /// `Invoke-Writes`: the calls through the helper; after a failed call, the rest again from
    /// the call after it. One entry per call: the address, or the error.
    fn invoke_writes(&mut self, calls: &[Value]) -> Result<Vec<Written>> {
        let mut results: Vec<Option<Written>> = vec![None; calls.len()];
        let mut start = 0;
        while start < calls.len() {
            let batch = &calls[start..];
            let run = calls::run(self.zt()?, batch, &mut calls::Options::new());
            let mut refusal: Option<calls::Failure> = None;
            let lines: Vec<String> = match run {
                Ok((done, failure)) => {
                    let mut lines: Vec<String> = done.into_iter().map(|d| d.line).collect();
                    if let Some(f) = &failure {
                        lines.extend(f.lines());
                    }
                    refusal = failure;
                    lines
                }
                Err(error) => {
                    // The helper died: a new zt mcp for what comes next.
                    self.zt = None;
                    vec![format!("{error:#}")]
                }
            };
            let mut failed_at: Option<usize> = None;
            for line in &lines {
                if let Some(m) = OK_LINE.captures(line) {
                    let k: usize = m[1].parse().unwrap_or(usize::MAX);
                    if let Some(slot) = results.get_mut(start + k) {
                        *slot = Some(Ok(m[2].trim().to_string()));
                    }
                } else if let Some(m) = ERROR_LINE.captures(line) {
                    let k: usize = m[1].parse().unwrap_or(usize::MAX);
                    failed_at = Some(k);
                    if let Some(slot) = results.get_mut(start + k) {
                        *slot = Some(Err(m[2].to_string()));
                    }
                }
            }
            // S27 (#166, R0447): a `card_check` refusal is content, so its blocking fault lines are
            // recorded with the refused write. The one follow-up fix job then lists them as faults
            // instead of one sentence that hides what the archive asked for. The reason is persisted
            // in the compiler's state, so it must carry the lines and not be read from a reply.
            if let (Some(k), Some(failure)) = (failed_at, refusal.as_ref()) {
                let faults = failure.refusal_fault_lines();
                if !faults.is_empty()
                    && let Some(slot) = results.get_mut(start + k)
                {
                    *slot = Some(Err(format!("card_check:\n{}", faults.join("\n"))));
                }
            }
            match failed_at {
                Some(k) => start += k + 1,
                None => {
                    for slot in results.iter_mut().skip(start) {
                        if slot.is_none() {
                            *slot = Some(Err(format!("no result: {}", lines.join(" | "))));
                        }
                    }
                    break;
                }
            }
        }
        Ok(results.into_iter().map(|r| r.unwrap_or_else(|| Err("no result".into()))).collect())
    }

    /// `Add-Owned`: a Card a split made joins the group that owns the Card it came from.
    fn add_owned(&self, from: &str, new: &str) -> Result<()> {
        let staging = field(&self.state, "staging");
        if staging.is_empty() {
            return Ok(());
        }
        add_manifest_owned(Path::new(&staging), from, new)
    }

    /// The book's Citation key: the plan's option, else the retained state's. A step run alone
    /// (`apply`, `check`, `report`) names only its work folder, so it reads the key from the state.
    fn book_key(&self) -> String {
        if self.p.book.is_empty() { field(&self.state, "book") } else { self.p.book.clone() }
    }

    /// A group's run-id, as its logs name it (`g01`).
    fn group_id(&self, n: i64) -> String {
        for g in ps_items(&self.state["staging_groups"]) {
            if g["n"].as_i64() == Some(n) {
                return field(&g, "id");
            }
        }
        format!("g{n:02}")
    }

    /// The group's source log `src-gNN.txt`, or none when the plan has no staging folder.
    fn src_log(&self, n: i64) -> Option<String> {
        let staging = field(&self.state, "staging");
        if staging.is_empty() {
            return None;
        }
        Some(join_path(&staging, &format!("src-{}.txt", self.group_id(n))))
    }

    /// Append one new Card's span to its group's source log (#187), so the coverage command counts
    /// the Card it covers.
    fn append_src(&self, address: &str, span: &str) -> Result<()> {
        let Some(n) = group_of(&self.book_key(), address) else {
            return Ok(());
        };
        let Some(path) = self.src_log(n) else {
            return Ok(());
        };
        set_manifest_source(&path, address, span)
    }

    /// Replace a Card's record in its group's source log with a usable line range (#187).
    fn set_src(&mut self, address: &str, span: &str) -> Result<()> {
        let Some(n) = group_of(&self.book_key(), address) else {
            return Ok(());
        };
        let Some(path) = self.src_log(n) else {
            return Ok(());
        };
        set_manifest_source(&path, address, span)?;
        self.state["src"][address] = json!(span);
        Ok(())
    }

    /// Record a group's skips in `coverage-skips-gNN.json`, keeping the ones already there (#187).
    /// Returns the entries it added.
    fn record_skips(&self, n: i64, skips: &[Value]) -> Result<Vec<Value>> {
        let staging = field(&self.state, "staging");
        if staging.is_empty() || skips.is_empty() {
            return Ok(Vec::new());
        }
        let path = join_path(&staging, &format!("coverage-skips-{}.json", self.group_id(n)));
        let mut kept: Vec<Value> = Vec::new();
        if Path::new(&path).is_file() {
            let old = read_json_file(&path)?;
            kept = ps_array(&old["skips"]);
            if kept.is_empty() && old.is_array() {
                kept = ps_array(&old);
            }
        }
        let mut added: Vec<Value> = Vec::new();
        for skip in skips {
            let unit = field(skip, "unit");
            if kept.iter().any(|k| eq(&field(k, "unit"), &unit) && eq(&field(k, "reason"), &field(skip, "reason"))) {
                continue;
            }
            let entry = json!({"unit": unit, "reason": field(skip, "reason"), "names": field(skip, "names")});
            kept.push(entry.clone());
            added.push(entry);
        }
        if !added.is_empty() {
            util::write_text(&path, &ps::json_pretty(&json!({"schema_version": 1, "skips": kept})))?;
        }
        Ok(added)
    }

    /// The Card a fill note is filed under: the note the plan recorded for the unit its span
    /// covers, else the group's anchor (#187).
    fn fill_parent(&self, job: &Value, span: &str) -> String {
        let spans = coverage::parse_spans(span);
        for fill in ps_items(&job["fills"]) {
            let overlaps = spans.iter().any(|s| {
                s.section == field(&fill, "section")
                    && s.start.is_some_and(|start| start <= fill["end"].as_u64().unwrap_or(0) as usize)
                    && s.end.is_some_and(|end| end >= fill["start"].as_u64().unwrap_or(0) as usize)
            });
            if overlaps {
                return field(&fill, "parent");
            }
        }
        let n = spans.first().and_then(|s| self.group_of_section(job, &s.section));
        ps_items(&self.state["staging_groups"])
            .iter()
            .find(|g| g["n"].as_i64() == n)
            .map(|g| field(g, "anchor"))
            .unwrap_or_default()
    }

    fn prepare_fill_call(
        &mut self,
        job: &Value,
        add: &Value,
        span: &str,
        fetch: impl FnOnce(&mut Self, &[String]) -> Result<Vec<(String, Value)>>,
    ) -> Result<std::result::Result<Value, String>> {
        let title = field(add, "title").trim().to_string();
        let body = trim_end(&field(add, "body"));
        if title.is_empty() || body.trim().is_empty() || span.is_empty() {
            return Ok(Err("an add needs a title, a body and a span".into()));
        }
        let targets: Vec<_> = authored_link_targets(&body).map(str::to_owned).collect();
        if let Some(reason) = self.check_link_targets(targets, true, fetch)? {
            return Ok(Err(reason));
        }
        let parent = self.fill_parent(job, span);
        Ok(Ok(json!({"tool":"create_successor","arguments":{"at":parent,"kind":"side","title":title,"body":body}})))
    }

    /// The group of a job that a section belongs to.
    fn group_of_section(&self, job: &Value, section: &str) -> Option<i64> {
        let groups = job_groups(job);
        ps_items(&self.state["staging_groups"])
            .iter()
            .find(|g| g["n"].as_i64().is_some_and(|n| groups.contains(&n)) && ps_array(&g["sections"]).iter().any(|name| s(name) == section))
            .and_then(|g| g["n"].as_i64())
    }

    /// The staged sections of a job's groups.
    fn sections_of(&self, job: &Value) -> Vec<String> {
        let groups = job_groups(job);
        ps_items(&self.state["staging_groups"])
            .iter()
            .filter(|g| g["n"].as_i64().is_some_and(|n| groups.contains(&n)))
            .flat_map(|g| ps_array(&g["sections"]).iter().map(s).collect::<Vec<_>>())
            .collect()
    }

    // --- what a rewrite must keep ----------------------------------------------------------------

    /// `Test-Rewrite`: None, or why apply refuses the rewrite.
    fn test_rewrite(
        &mut self,
        old: &Value,
        entry: &Value,
        live: bool,
        fetch: impl FnOnce(&mut Self, &[String]) -> Result<Vec<(String, Value)>>,
    ) -> Result<Option<String>> {
        let title = field(entry, "title");
        let body = field(entry, "body");
        if title.trim().is_empty() || body.trim().is_empty() {
            return Ok(Some("the title or the body is empty".into()));
        }
        if HEADING.is_match(body.trim_start()) {
            return Ok(Some("the body starts with a # heading".into()));
        }
        // R298: an independently supplied step is labelled with one of the two established
        // markers; any other `（补…` form is refused, so a supplied claim cannot pass unmarked.
        if !crate::model::source_review::markers_ok(&body) {
            return Ok(Some(format!(
                "a supplied-step marker must be exactly {} or {}",
                crate::model::source_review::MARKERS[0],
                crate::model::source_review::MARKERS[1]
            )));
        }
        let mut new = format!("{title}\n{body}");
        let parts = if eq(&field(entry, "verdict"), "split") {
            let parts = ps_array(&entry["split"]);
            if parts.is_empty() {
                return Ok(Some("split names no new Card".into()));
            }
            for p in &parts {
                if field(p, "title").trim().is_empty() || field(p, "body").trim().is_empty() {
                    return Ok(Some("a split Card has no title or body".into()));
                }
                new.push_str(&format!("\n{}\n{}", field(p, "title"), field(p, "body")));
            }
            parts
        } else {
            Vec::new()
        };
        let old_text = format!("{}\n{}", field(old, "title"), field(old, "body"));
        let keep = text::keep(&old_text);
        let now = text::keep(&new);
        let mut lost = lost_links(&old_text, &new);
        // An Organize note that names other Links may replace a wrongly cited Card: the rewrite may
        // drop as many Links as it adds of those the note names, and no more.
        let note_text = if truthy(&self.state["notes"]) { field(&self.state["notes"], &field(entry, "address")) } else { String::new() };
        let named = text::link_targets(&note_text);
        let added = ps::select_unique(named.into_iter().filter(|n| is_in(n, &now.links) && !is_in(n, &keep.links)));
        if !lost.is_empty() && lost.len() <= added.len() {
            lost.clear();
        }
        if !lost.is_empty() {
            return Ok(Some(format!("lost Links: {}", lost.iter().map(|l| format!("[[{l}]]")).collect::<Vec<_>>().join(" "))));
        }
        let new_links = if self.state.get("known_addresses").is_some() {
            let mut targets = introduced_link_targets(&field(old, "body"), &body);
            targets.extend(parts.iter().flat_map(draft_link_targets));
            targets
        } else {
            now.links.iter().filter(|l| !is_in(l, &keep.links)).cloned().collect()
        };
        if let Some(reason) = self.check_link_targets(new_links, live, fetch)? {
            return Ok(Some(reason));
        }
        if keep.figures.iter().any(|f| !is_in(f, &now.figures)) {
            return Ok(Some("lost a figure line".into()));
        }
        if let Some(first) = keep.formulas.iter().find(|f| !is_in(f, &now.formulas)) {
            return Ok(Some(format!("changed formulas: {first}")));
        }
        Ok(None)
    }

    // --- plan ------------------------------------------------------------------------------------

    fn source_hint(&self, card: &Value) -> String {
        let staging = field(&self.state, "staging");
        if staging.is_empty() {
            return String::new();
        }
        let src = field(&self.state["src"], &field(card, "address"));
        if !src.is_empty() {
            // `src-gNN.txt` carries one `file:from-to` span, or the group's section files.
            let files: Vec<&str> = src.split(';').map(str::trim).filter(|f| !f.is_empty()).collect();
            if files.len() == 1 && files[0].contains(':') {
                return format!("`{}`（只读这几行）", join_path(&staging, files[0]));
            }
            if !files.is_empty() {
                return format!(
                    "对照原文：在 `{}` 中读 {} 的相关段落",
                    join_path(&staging, "sections"),
                    files.iter().map(|f| leaf(f)).collect::<Vec<_>>().join("、")
                );
            }
        }
        if let Some(m) = SECTION.captures(&field(card, "body")) {
            return format!("小节 §{}：在 `{}` 中用 Select-String 找到它，只读相关段落", &m[1], join_path(&staging, "sections"));
        }
        format!("在 `{}` 中用 Select-String 找到这张卡的出处，只读相关段落", join_path(&staging, "sections"))
    }

    /// `src-gNN.txt`: the source span each created Card reports, by address.
    fn spans_of(&self, address: &str) -> Vec<String> {
        let span = field(&self.state["src"], address);
        if span.trim().is_empty() {
            Vec::new()
        } else {
            vec![span]
        }
    }

    /// A Card this cycle may write: the Idea and anchor layers, and, when this cycle
    /// owns the review of a Model draft no model chain elaborates, that Model Card itself (R247).
    fn writable(&self, address: &str, category: &str) -> bool {
        is_in(category, WRITABLE)
            || (self.p.model_review && eq(category, "model") && truthy(&self.state["models"][address]))
    }

    /// The reviewed Cards with what was reviewed, what was decided, and the fingerprint of the
    /// Card the report describes, so the completion can prove the review is not stale.
    fn review_records(&self, audit: &AuditView) -> Vec<Value> {
        let mut out = Vec::new();
        for at in ps::keys(&self.state["reviews"]) {
            let entry = &self.state["reviews"][&at];
            let applied = &self.state["applied"][&at];
            let card = audit.card(&at);
            out.push(json!({
                "address": at,
                "kind": field(entry, "kind"),
                "spans": entry["spans"].clone(),
                "category": card.map(|c| field(c, "category")).unwrap_or_default(),
                "verdict": if applied.is_null() { json!("unreviewed") } else { applied["verdict"].clone() },
                "fingerprint": card.map(crate::calls::authored_fingerprint).unwrap_or_default(),
            }));
        }
        out
    }

    /// R297: the deterministic Idea-Card sample the cycle reviews against the source.
    ///
    /// The order is fixed by the seed, the group and the address, so the same archive and the
    /// same seed give the same sample. Every group with at least one eligible Card is covered
    /// when the budget allows it (the groups' own hash order decides which groups give way when
    /// it does not), and a Card the retained source-fault record names for this book is always
    /// reviewed. The record states the population, the eligible set, the exact addresses, their
    /// source spans and the per-group coverage; the sample is never reported as proof for every
    /// Idea Card of the book.
    fn sample_cards(&mut self, audit: &AuditView, picked: &[Value]) -> Result<(Vec<Value>, Value)> {
        let staging = field(&self.state, "staging");
        let idea: Vec<Value> = picked.iter().filter(|c| eq(&field(c, "category"), "idea")).cloned().collect();
        let eligible: Vec<Value> = idea
            .iter()
            .filter(|c| self.hard_faults(audit, &field(c, "address")).is_empty())
            .cloned()
            .collect();
        let mut record = json!({
            "fraction": self.p.sample, "seed": self.p.seed, "sampled": true,
            "population": idea.len(), "eligible": eligible.len(), "target": 0, "size": 0,
            "groups": 0, "covered": 0, "feasible": true, "source_flagged": [],
            "addresses": [], "spans": {}, "proves": "sample"
        });
        if eligible.is_empty() {
            record["sampled"] = json!(false);
            return Ok((Vec::new(), record));
        }
        let group_of: HashMap<String, i64> = self.group_manifests(&staging)?;
        let flagged: BTreeSet<String> = self.source_flagged(&staging);
        let key = |at: &str, group: i64| {
            crate::canon::sha256_hex(format!("{}:{}:{}", self.p.seed, group, at).as_bytes())
        };
        let mut groups: BTreeMap<i64, Vec<(String, String)>> = BTreeMap::new();
        for card in &eligible {
            let at = field(card, "address");
            let group = group_of.get(&ci(&at)).copied().unwrap_or(0);
            groups.entry(group).or_default().push((key(&at, group), at));
        }
        for list in groups.values_mut() {
            ps_sort(list, |a, b| a.0.cmp(&b.0));
        }
        let target = ((self.p.sample * eligible.len() as f64).ceil() as usize).max(1);
        let mut chosen: BTreeSet<String> = BTreeSet::new();
        // One Card of every group first, in the groups' own deterministic order.
        let mut order: Vec<(String, i64)> =
            groups.iter().map(|(group, list)| (list[0].0.clone(), *group)).collect();
        ps_sort(&mut order, |a, b| a.0.cmp(&b.0));
        let mut covered = 0usize;
        for (_, group) in &order {
            if chosen.len() >= target {
                break;
            }
            if let Some((_, at)) = groups[group].first().cloned() {
                chosen.insert(ci(&at));
                covered += 1;
            }
        }
        // Then the lowest hashes of what is left.
        let mut rest: Vec<(String, String)> = groups
            .values()
            .flat_map(|list| list.iter().skip(1).cloned().collect::<Vec<_>>())
            .collect();
        ps_sort(&mut rest, |a, b| a.0.cmp(&b.0));
        for (_, at) in rest {
            if chosen.len() >= target {
                break;
            }
            chosen.insert(ci(&at));
        }
        // A Card the source-fault record already names for this book is always reviewed.
        let mut flagged_kept: Vec<String> = Vec::new();
        for card in &eligible {
            let at = field(card, "address");
            if flagged.contains(&ci(&at)) {
                flagged_kept.push(at.clone());
                chosen.insert(ci(&at));
            }
        }
        let chosen_cards: Vec<Value> = eligible
            .iter()
            .filter(|c| chosen.contains(&ci(&field(c, "address"))))
            .cloned()
            .collect();
        let addresses: Vec<String> = chosen_cards.iter().map(|c| field(c, "address")).collect();
        let spans: Map<String, Value> = addresses
            .iter()
            .map(|at| (at.clone(), json!(self.spans_of(at))))
            .collect();
        let per_group: Vec<Value> = groups
            .iter()
            .map(|(group, list)| {
                let picked: Vec<String> = list
                    .iter()
                    .map(|(_, at)| at.clone())
                    .filter(|at| chosen.contains(&ci(at)))
                    .collect();
                json!({"group":group,"eligible":list.len(),"picked":picked})
            })
            .collect();
        record["target"] = json!(target);
        record["size"] = json!(addresses.len());
        record["groups"] = json!(groups.len());
        record["covered"] = json!(covered);
        record["feasible"] = json!(covered == groups.len());
        record["source_flagged"] = json!(flagged_kept);
        record["addresses"] = json!(addresses);
        record["spans"] = json!(spans);
        record["by_group"] = json!(per_group);
        Ok((chosen_cards, record))
    }

    /// The group each owned Card belongs to, from the staged `owned-gNN.txt` manifests.
    fn group_manifests(&self, staging: &str) -> Result<HashMap<String, i64>> {
        let mut groups = HashMap::new();
        if staging.is_empty() {
            return Ok(groups);
        }
        for path in crate::ledger::list_manifest_files(Path::new(staging), "owned-g")? {
            let name = path.file_name().unwrap().to_string_lossy().to_ascii_lowercase();
            let number: i64 = name
                .trim_start_matches("owned-g")
                .trim_end_matches(".txt")
                .parse()
                .unwrap_or(0);
            for at in owned_lines(&path.to_string_lossy(), &self.book_key())? {
                groups.insert(ci(&at), number);
            }
        }
        Ok(groups)
    }

    /// The Cards the retained source-fault record names for this book (R297).
    fn source_flagged(&self, staging: &str) -> BTreeSet<String> {
        let mut flagged = BTreeSet::new();
        if staging.is_empty() {
            return flagged;
        }
        let store = join_path(staging, "source-faults.json");
        if !Path::new(&store).is_file() {
            return flagged;
        }
        let Ok(store) = util::read_json(&store) else { return flagged };
        for fault in ps_array(&store["faults"]) {
            if !eq(&field(&fault, "kind"), "source") {
                continue;
            }
            for at in ps_array(&fault["affected"]) {
                let at = s(&at);
                if !at.trim().is_empty() {
                    flagged.insert(ci(at.trim()));
                }
            }
        }
        flagged
    }

    /// The Cards of an orphan job, or of the orphan half of a group job (#191).
    fn orphan_cards(job: &Value) -> Vec<String> {
        let listed: Vec<String> = ps_items(&job["orphans"]).iter().map(s).collect();
        if listed.is_empty() { ps_items(&job["cards"]).iter().map(s).collect() } else { listed }
    }

    /// The orphan-link section of a job file, with each orphan's best candidates among the Idea
    /// Cards, Event Cards, and anchors. A group job and an orphan job both use it (#191).
    fn orphan_block(&self, audit: &AuditView, model: &Relatedness, orphans: &[Value], heading: &str) -> (String, Map<String, Value>) {
        let mut sb = String::new();
        let mut candidates = Map::new();
        if orphans.is_empty() {
            return (sb, candidates);
        }
        sb.push_str(&format!("## {heading}（{}）{NL}{NL}为每张卡片各写一条 `links`（选出候选卡片的一句话：句子里用 `[[地址|按规则写的链接文字]]` 链上它），或一条 `none`（写出没有合适候选的理由）。{NL}{NL}", orphans.len()));
        for o in orphans {
            let a = field(o, "address");
            // An Event or Finding Card is linked from Idea Cards only (E4, F4).
            let is_event = is_in(&field(o, "category"), &["event", "finding"]);
            let linking: Vec<String> = audit
                .cards
                .iter()
                .filter(|c| ps_items(&c["links"]).iter().any(|l| eq(&s(l), &a)))
                .map(|c| field(c, "address"))
                .collect();
            let parent = field(o, "parent");
            let cands = model.find(&a, 5, |id| {
                let Some(card) = audit.card(id) else { return true };
                let category = field(card, "category");
                eq(id, &parent) || is_in(id, &linking) || !is_in(&category, WRITABLE) || (is_event && !eq(&category, "idea"))
            });
            candidates.insert(a.clone(), json!(cands));
            sb.push_str(&format!("### `{a}`（{}）{NL}{NL}", field(o, "category")));
            sb.push_str(&format!("#### {}{NL}{NL}````markdown{NL}{}{NL}````{NL}{NL}", field(o, "title"), trim_end(&field(o, "body"))));
            sb.push_str(&format!("候选卡片：{NL}{NL}"));
            for cand in &cands {
                let card = audit.card(cand).cloned().unwrap_or(Value::Null);
                let mut cb = SPACES.replace_all(&field(&card, "body"), " ").trim().to_string();
                if cb.encode_utf16().count() > 160 {
                    let mut cut = String::new();
                    let mut units = 0;
                    for ch in cb.chars() {
                        units += ch.len_utf16();
                        if units > 160 {
                            break;
                        }
                        cut.push(ch);
                    }
                    cb = format!("{cut}…");
                }
                sb.push_str(&format!("- `{cand}` {}：{cb}{NL}", field(&card, "title")));
            }
            sb.push_str(NL);
        }
        (sb, candidates)
    }

    /// `New-OrphanJobs`: one orphan job per 2 x -PerJob orphans, each orphan with its best
    /// candidates among the Idea Cards, Event Cards, and anchors.
    fn orphan_jobs(&mut self, audit: &AuditView, model: &Relatedness, orphans: &[Value]) -> Result<Vec<Value>> {
        let mut made = Vec::new();
        if orphans.is_empty() {
            return Ok(made);
        }
        let size = (2 * self.p.per_job).max(1) as usize;
        for chunk in orphans.chunks(size) {
            let seq = self.next_seq();
            let id = format!("orphans-{seq:02}");
            let out = join_path(&self.out_dir, &format!("{id}.json"));
            let mut sb = format!("# 任务 {id}{NL}{NL}把结果写入 `{out}`。本任务共 {} 张孤立卡片。{NL}{NL}", chunk.len());
            self.add_self_check(&mut sb, &id)?;
            let (block, candidates) = self.orphan_block(audit, model, chunk, "孤立卡片");
            sb.push_str(&block);
            let file = join_path(&self.p.work, &format!("{id}.md"));
            util::write_text(&file, &sb)?;
            let cards: Vec<String> = chunk.iter().map(|c| field(c, "address")).collect();
            self.state["jobs"][&id] =
                json!({ "kind": "orphans", "file": file, "out": out, "cards": cards, "candidates": candidates, "applied": false });
            made.push(json!({ "id": id, "files": [join_path(&self.p.work, &leaf(&self.orphan_doc())), file], "prompt": ORPHAN_PROMPT }));
        }
        Ok(made)
    }

    /// `Get-CompactJobs`: each job as {id, kind, file}; the folder, instruction files, and prompts once.
    fn compact_jobs(&self, jobs: &[Value]) -> Value {
        let mut prompts = Map::new();
        let mut list = Vec::new();
        for j in jobs {
            let kind = if truthy(&j["continue"]) {
                "follow"
            } else if !ps_items(&j["orphans"]).is_empty() {
                // #191: one group job reviews, fixes, fills and links the group's orphans.
                "both"
            } else if ps::starts_ci(&field(j, "id"), "orphans-") {
                "orphans"
            } else {
                "fix"
            };
            if !prompts.contains_key(kind) {
                prompts.insert(kind.to_string(), j["prompt"].clone());
            }
            let files = ps_array(&j["files"]);
            let mut c = json!({ "id": j["id"], "kind": kind, "file": leaf(&s(files.last().unwrap_or(&Value::Null))) });
            if truthy(&j["continue"]) {
                c["continue"] = j["continue"].clone();
            }
            let then = ps_items(&j["then"]);
            if !then.is_empty() {
                prompts.insert("part".to_string(), json!(PART_PROMPT));
                c["then"] = json!(then.iter().map(|m| leaf(&s(ps_array(&m["files"]).last().unwrap_or(&Value::Null)))).collect::<Vec<_>>());
            }
            list.push(c);
        }
        json!({
            "dir": self.p.work,
            "lead": { "fix": join_path(&self.p.work, &leaf(&self.fix_doc())), "orphans": join_path(&self.p.work, &leaf(&self.orphan_doc())) },
            "prompts": prompts,
            "jobs": list
        })
    }

    fn add_compact(&self, out: &mut Value, jobs: &[Value]) {
        if self.p.compact {
            let c = self.compact_jobs(jobs);
            for k in ["dir", "lead", "prompts", "jobs"] {
                out[k] = c[k].clone();
            }
        }
    }

    fn has_orphan_fault(audit: &AuditView, address: &str, rules: &[&str]) -> bool {
        audit.all_faults(address).iter().any(|(rule, _)| is_in(rule, rules))
    }

    fn step_plan(&mut self) -> Result<()> {
        let p = &self.p;
        if p.book.is_empty() {
            bail!("plan needs -Book");
        }
        self.state = json!({
            "book": p.book, "staging": p.staging, "groups": p.groups, "rules": p.rules, "sample": p.sample, "seed": p.seed,
            "work": p.work, "model_review": p.model_review,
            "jobs": {}, "seq": 0, "picked": [], "before": {}, "plan": {}, "no_orphans": p.no_orphans,
            "applied": {}, "refused": {}, "merges": [], "splits": [], "orphan_links": [], "orphan_none": [],
            "adds": [], "skips": [], "staging_groups": [],
            "src": {}, "notes": {}, "reviews": {}, "models": {}, "sampled": {}
        });
        // R299: the finalization plan's exact Card scope. One line per address; a Card outside
        // the plan is never picked, so the one correction cycle cannot widen into the book.
        let mut scope: Option<HashSet<String>> = None;
        if !p.cards.is_empty() {
            let addresses: Vec<String> = file_lines(&p.cards)?
                .into_iter()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .collect();
            if addresses.is_empty() {
                bail!("-Cards names no Card");
            }
            let set: HashSet<String> = addresses.iter().map(|address| ci(address)).collect();
            self.state["cards_scope"] = json!(addresses);
            self.state["cards_scope_file"] = json!(p.cards);
            scope = Some(set);
        }
        let mut audit = self.invoke_audit(&join_path(&self.p.work, "before"))?;
        let p = &self.p;
        if !p.notes.is_empty() && Path::new(&p.notes).exists() {
            // A list of notes, or Organize's decisions.json with its "notes" field.
            let raw = read_json_file(&p.notes)?;
            let list = match &raw {
                Value::Object(m) => match m.get("notes") {
                    Some(notes) => ps_array(notes),
                    None => vec![raw.clone()],
                },
                other => ps_array(other),
            };
            for n in list {
                let a = field(&n, "address");
                let note = field(&n, "note").trim().to_string();
                if a.is_empty() || note.is_empty() {
                    continue;
                }
                audit.faults.entry(ci(&a)).or_default().push(("N1".into(), note.clone()));
                let joined = format!("{} {note}", field(&self.state["notes"], &a)).trim().to_string();
                self.state["notes"][&a] = json!(joined);
            }
            let rules = field(&self.state, "rules");
            if !is_in("N1", &RULE_SPLIT.split(&rules).collect::<Vec<_>>()) {
                self.state["rules"] = json!(format!("{rules},N1"));
            }
        }
        // D1: an Idea Card whose title the advisory I6 finds very similar to a Model part's states that part's claim a
        // second time (slip-box practice: one idea, one Card). The fix job gives the Idea Card the angle the part does not
        // have and links the part, or proposes the merge. On grossman2002integration trial 11 `6|f` and the part
        // `6|a|a|13` had the same title, and the restatement review never paired an Idea Card with a Model part.
        let duplicates = model_part_duplicates(&audit);
        if !duplicates.is_empty() {
            for (at, part) in &duplicates {
                audit.faults.entry(ci(at)).or_default().push(("D1".into(), format!(
                    "本卡与模型分卡 [[{part}]] 陈述同一论断。改写本卡：写出模型分卡没有的内容（直觉、含义、适用条件或例子），并用一句「对应 [[{part}]]：……」链接它；本卡没有新内容时判 merge，并在 note 里写明并入 [[{part}]]。"
                )));
            }
            let rules = field(&self.state, "rules");
            if !is_in("D1", &RULE_SPLIT.split(&rules).collect::<Vec<_>>()) {
                self.state["rules"] = json!(format!("{rules},D1"));
            }
        }
        let p = &self.p;
        let mut owned: Option<HashSet<String>> = None;
        if !p.groups.is_empty() {
            if p.staging.is_empty() {
                bail!("-Groups needs -Staging (owned-gNN.txt)");
            }
            let mut set = HashSet::new();
            let closed = closed_groups(&p.staging);
            for g in RULE_SPLIT.split(&p.groups).filter(|g| !g.is_empty()) {
                let n: i64 = match g.trim().parse::<i64>() {
                    Ok(n) => n,
                    Err(_) => g.trim().parse::<f64>().map(ps::ps_int).with_context(|| format!("Cannot convert value \"{g}\" to type \"System.Int32\""))?,
                };
                if closed.contains(&n) {
                    continue;
                }
                set.insert(format!("{}/{n}", p.book));
                let file = join_path(&p.staging, &format!("owned-g{n:02}.txt"));
                if Path::new(&file).exists() {
                    set.extend(owned_lines(&file, &p.book)?);
                }
            }
            owned = Some(set);
        }
        if !p.staging.is_empty() {
            for file in crate::ledger::list_manifest_files(Path::new(&p.staging), "src-g")? {
                for line in crate::ledger::read_manifest_text(&file.to_string_lossy())?.lines() {
                    if let Some((at, src)) = line.split_once('\t')
                        && !src.trim().is_empty()
                    {
                        self.state["src"][at.trim()] = json!(src.trim());
                    }
                }
            }
        }
        let anchors = if p.staging.is_empty() { None } else { extension_anchors(&p.staging, &p.book) };
        let mut picked: Vec<Value> = audit
            .cards
            .iter()
            .filter(|c| {
                eq(&field(c, "book"), &self.p.book)
                    && !c["book"].is_null()
                    && is_in(&field(c, "category"), WRITABLE)
                    && anchors.as_ref().is_none_or(|a| under_anchor(&field(c, "address"), a))
                    && owned.as_ref().is_none_or(|o| o.contains(&field(c, "address")))
                    && scope.as_ref().is_none_or(|o| o.contains(&ci(&field(c, "address"))))
            })
            .cloned()
            .collect();
        ps_sort(&mut picked, |a, b| culture_cmp(&field(a, "address"), &field(b, "address")));
        // #187: a plan on a prepared staging folder is the review-and-fill cycle: one job per group,
        // holding every writable Card of the group and the units the run's coverage does not cover.
        // A targeted plan (-Cards, the finite finalization) or an Organize-note plan never widens
        // into the book, so those keep the fault chunks.
        let group_plan = !self.p.staging.is_empty() && self.p.cards.is_empty() && self.p.notes.is_empty()
            && Path::new(&join_path(&self.p.staging, "manifest.json")).is_file();
        let staging_groups = if group_plan {
            let groups = coverage::staging_groups(Path::new(&self.p.staging))?;
            self.state["staging_groups"] = json!(groups
                .iter()
                .map(|g| json!({"n": g.n, "id": g.id, "anchor": g.anchor, "sections": g.sections}))
                .collect::<Vec<_>>());
            Some(groups)
        } else {
            None
        };
        let group_coverage = if staging_groups.is_some() {
            let run = coverage::read_run(Path::new(&self.p.staging), None)?;
            Some(coverage::report(&run.input))
        } else {
            None
        };
        let mut with_faults: Vec<Value> = picked.iter().filter(|c| !self.hard_faults(&audit, &field(c, "address")).is_empty()).cloned().collect();
        if self.p.max_cards > 0 {
            with_faults.truncate(self.p.max_cards as usize);
        }
        let mut review: Vec<Value> = Vec::new();
        if self.p.sample > 0.0 && !self.p.staging.is_empty() {
            let (sampled, record) = self.sample_cards(&audit, &picked)?;
            review = sampled;
            self.state["sampled"] = record;
        } else {
            self.state["sampled"] = not_sampled(&picked, self.p.seed);
        }
        // R247: a Model draft no model chain owns is reviewed and corrected by this cycle;
        // a draft an active chain owns reuses that chain's checked review instead.
        let mut models: Vec<Value> = Vec::new();
        if self.p.model_review {
            let book = self.p.book.clone();
            models = audit
                .cards
                .iter()
                .filter(|card| {
                    eq(&field(card, "category"), "model") && eq(&field(card, "book"), &book)
                })
                .cloned()
                .collect();
            ps_sort(&mut models, |a, b| culture_cmp(&field(a, "address"), &field(b, "address")));
        }
        for card in &models {
            let at = field(card, "address");
            self.state["models"][&at] = json!({
                "title": field(card, "title"),
                "body": field(card, "body"),
                "category": field(card, "category"),
                "spans": self.spans_of(&at),
            });
            self.state["reviews"][&at] = json!({"kind":"model","spans":self.spans_of(&at)});
        }
        for card in &review {
            let at = field(card, "address");
            self.state["reviews"][&at] = json!({"kind":"sample","spans":self.spans_of(&at)});
        }
        let mut orphans: Vec<Value> = Vec::new();
        if !self.p.no_orphans {
            orphans = picked
                .iter()
                .filter(|c| {
                    is_in(&field(c, "category"), &["idea", "event", "finding"]) && Self::has_orphan_fault(&audit, &field(c, "address"), &["I5", "E4", "F4"])
                })
                .cloned()
                .collect();
            if self.p.max_cards > 0 {
                orphans.truncate(self.p.max_cards as usize);
            }
        }
        // The review targets of the group cycle: every writable Card of the plan, the cards with
        // faults first so a pilot cap keeps the repairs.
        let mut targets: Vec<Value> = picked.clone();
        if staging_groups.is_some() {
            targets.sort_by_key(|c| usize::from(self.hard_faults(&audit, &field(c, "address")).is_empty()));
            if self.p.max_cards > 0 {
                targets.truncate(self.p.max_cards as usize);
            }
            for card in &targets {
                let at = field(card, "address");
                self.state["reviews"][&at] = json!({"kind":"review","spans":self.spans_of(&at)});
            }
        }
        let mut planned: Vec<Value> = if staging_groups.is_some() {
            targets.clone()
        } else {
            with_faults.iter().chain(review.iter()).cloned().collect()
        };
        planned.extend(models.iter().cloned());
        planned.extend(orphans.iter().cloned());
        for c in &planned {
            let a = field(c, "address");
            self.state["plan"][&a] = planned_card(c);
            let rules: Vec<String> = self.hard_faults(&audit, &a).into_iter().map(|(r, _)| r).collect();
            self.state["before"][&a] = json!(rules);
        }
        self.state["picked"] = json!(picked.iter().map(|c| field(c, "address")).collect::<Vec<_>>());
        let parent_title = |a: &str| -> String {
            if a.is_empty() {
                return String::new();
            }
            audit.card(a).map(|c| field(c, "title")).unwrap_or_default()
        };
        let mut jobs: Vec<Value> = Vec::new();
        // #191: the candidates of every orphan this plan links are measured once, against the Cards the
        // audit read, and used by the group jobs and the orphan-only jobs alike.
        let orphan_model = (!orphans.is_empty()).then(|| {
            let docs: Vec<(String, String)> = audit
                .cards
                .iter()
                .filter(|c| is_in(&field(c, "category"), &["idea", "event", "finding", "anchor"]))
                .map(|c| (field(c, "address"), format!("{} {} {}", field(c, "title"), field(c, "title"), field(c, "body"))))
                .collect();
            Relatedness::new(&docs, 80)
        });
        // The orphans a group job took: an orphan job is written only for an orphan no group job holds.
        let mut absorbed: HashSet<String> = HashSet::new();
        if let (Some(groups), Some(cov)) = (&staging_groups, &group_coverage) {
            // Whole groups fill a job up to CARDS_PER_JOB: every Card of each group, its source lines,
            // its uncovered units and C3 numbers, its orphan-link candidates and one SELF-CHECK (#187, #191).
            let only: Option<HashSet<i64>> = if self.p.groups.is_empty() {
                None
            } else {
                Some(RULE_SPLIT.split(&self.p.groups).filter(|g| !g.is_empty()).filter_map(|g| g.trim().parse::<i64>().ok()).collect())
            };
            let mut parts: Vec<GroupPart> = Vec::new();
            for group in groups {
                if only.as_ref().is_some_and(|set| !set.contains(&group.n)) {
                    continue;
                }
                let cards: Vec<Value> = targets.iter().filter(|c| group_of(&self.p.book, &field(c, "address")) == Some(group.n)).cloned().collect();
                let fills = self.fills_of_group(&audit, cov, group);
                let c3 = Self::c3_of_group(cov, &self.book_key(), group.n);
                let group_orphans: Vec<Value> = orphans
                    .iter()
                    .filter(|c| group_of(&self.p.book, &field(c, "address")) == Some(group.n))
                    .cloned()
                    .collect();
                if cards.is_empty() && fills.is_empty() && c3.is_empty() && group_orphans.is_empty() {
                    continue;
                }
                for o in &group_orphans {
                    absorbed.insert(ci(&field(o, "address")));
                }
                parts.push(GroupPart { group, cards, fills, c3, orphans: group_orphans });
            }
            let sizes: Vec<usize> = parts.iter().map(|p| p.cards.len()).collect();
            for range in job_ranges(&sizes, CARDS_PER_JOB) {
                let job = self.group_job(&audit, orphan_model.as_ref(), &parts[range])?;
                jobs.push(job);
            }
        } else {
            let fix_cards: Vec<(Value, bool)> = with_faults
                .iter()
                .map(|c| (c.clone(), false))
                .chain(review.iter().map(|c| (c.clone(), true)))
                .chain(models.iter().map(|c| (c.clone(), true)))
                .collect();
            let size = self.p.per_job.max(1) as usize;
            for chunk in fix_cards.chunks(size) {
                let seq = self.next_seq();
                let id = format!("fix-{seq:02}");
                let out = join_path(&self.out_dir, &format!("{id}.json"));
                let mut sb = format!("# 任务 {id}{NL}{NL}把结果写入 `{out}`。本任务共 {} 张卡。{NL}{NL}", chunk.len());
                self.add_self_check(&mut sb, &id)?;
                for (card, is_review) in chunk {
                    let a = field(card, "address");
                    let faults = self.hard_faults(&audit, &a);
                    let source = if *is_review || faults.iter().any(|(r, _)| is_in(r, &["I3", "E1", "E2"])) { self.source_hint(card) } else { String::new() };
                    let span = field(&self.state["src"], &a);
                    let text = span_text(&self.p.staging, &span);
                    sb.push_str(&format_card(card, &faults, &parent_title(&field(card, "parent")), &source, &span, &text));
                }
                let file = join_path(&self.p.work, &format!("{id}.md"));
                util::write_text(&file, &sb)?;
                let cards: Vec<String> = chunk.iter().map(|(c, _)| field(c, "address")).collect();
                self.state["jobs"][&id] = json!({ "kind": "fix", "file": file, "out": out, "cards": cards, "applied": false });
                jobs.push(json!({ "id": id, "files": [self.fix_doc(), file], "prompt": FIX_PROMPT }));
            }
        }
        // A Model draft keeps its own review job: it is not a writable Literature note, and the
        // Model review is its own declared task (#187).
        if group_plan && !models.is_empty() {
            let size = self.p.per_job.max(1) as usize;
            for chunk in models.chunks(size) {
                let seq = self.next_seq();
                let id = format!("fix-{seq:02}");
                let out = join_path(&self.out_dir, &format!("{id}.json"));
                let mut sb = format!("# 任务 {id}{NL}{NL}把结果写入 `{out}`。本任务共 {} 张模型草稿。{NL}{NL}", chunk.len());
                self.add_self_check(&mut sb, &id)?;
                for card in chunk {
                    let a = field(card, "address");
                    let faults = self.hard_faults(&audit, &a);
                    let span = field(&self.state["src"], &a);
                    let text = span_text(&self.p.staging, &span);
                    sb.push_str(&format_card(card, &faults, &parent_title(&field(card, "parent")), &self.source_hint(card), &span, &text));
                }
                let file = join_path(&self.p.work, &format!("{id}.md"));
                util::write_text(&file, &sb)?;
                let cards: Vec<String> = chunk.iter().map(|c| field(c, "address")).collect();
                self.state["jobs"][&id] = json!({ "kind": "fix", "file": file, "out": out, "cards": cards, "applied": false });
                jobs.push(json!({ "id": id, "files": [self.fix_doc(), file], "prompt": FIX_PROMPT }));
            }
        }
        // An orphan no group job holds (a group outside -Groups, a Card a split made in a later round)
        // still gets its own job.
        let rest: Vec<Value> = orphans.iter().filter(|o| !absorbed.contains(&ci(&field(o, "address")))).cloned().collect();
        if let Some(model) = &orphan_model {
            jobs.extend(self.orphan_jobs(&audit, model, &rest)?);
        }
        // The instruction files name the book.
        for doc in [self.fix_doc(), self.orphan_doc()] {
            let text = util::read_text(&doc)?.replace("{{KEY}}", &self.p.book);
            util::write_text(join_path(&self.p.work, &leaf(&doc)), &text)?;
        }
        for j in jobs.iter_mut() {
            let first = s(&j["files"][0]);
            j["files"][0] = json!(join_path(&self.p.work, &leaf(&first)));
        }
        self.save_state()?;
        let faults: usize = with_faults.iter().map(|c| self.hard_faults(&audit, &field(c, "address")).len()).sum();
        let mut out = json!({
            "book": self.p.book, "picked": picked.len(), "with_faults": with_faults.len(), "review": review.len(),
            "models": models.len(), "sample": self.state["sampled"],
            "orphans": audit.orphan_check["count"], "inbound_repair_cards": orphans.len(), "faults": faults, "jobs": jobs,
            // R299: the exact Card scope a finalization plan declared, or null for the whole book.
            "cards_scope": if self.p.cards.is_empty() { Value::Null } else { self.state["cards_scope"].clone() }
        });
        self.add_compact(&mut out, &jobs);
        Self::print_last(&out)
    }

    // --- apply -----------------------------------------------------------------------------------

    fn step_apply(&mut self) -> Result<()> {
        if self.state.is_null() {
            bail!("run plan first");
        }
        let job_ids: Vec<String> = ps::keys(&self.state["jobs"]);
        let mut retry: HashMap<String, HashSet<String>> = HashMap::new();
        for a in ps::keys(&self.state["refused"]) {
            let r = &self.state["refused"][&a];
            let job = field(r, "job");
            if ps::starts_ci(&field(r, "reason"), "zt:")
                && !a.starts_with("split:")
                && truthy(&self.state["jobs"][&job]["applied"])
            {
                retry.entry(job).or_default().insert(a);
            }
        }
        let mut counts: Vec<(&str, i64)> = ["fix", "split", "unfaithful", "ok", "merge", "add", "skip", "refused", "retried", "orphan_links", "orphan_none", "unread"]
            .iter()
            .map(|k| (*k, 0))
            .collect();
        let mut drafts = HashMap::new();
        let mut pending = Vec::new();
        let mut ready_retries = Vec::new();
        let mut missing = Vec::new();
        for id in &job_ids {
            let job = &self.state["jobs"][id.as_str()];
            let retrying = retry.contains_key(id);
            if truthy(&job["applied"]) && !retrying {
                continue;
            }
            let out = field(job, "out");
            let draft = bound_parts(job, retrying).and_then(|parts| match parts {
                Some(parts) => Ok((parts.draft, Some(parts.hashes))),
                None if out.is_empty() || !Path::new(&out).exists() => Err(PartError::Missing(format!("no draft at {out}"))),
                None => read_json_file(&out).map(|draft| (draft, None))
                    .map_err(|e| PartError::Invalid(format!("unreadable JSON: {e:#}"))),
            });
            let refusal = format!("job:{id}");
            match draft {
                Ok(draft) => {
                    if !draft.0.is_object() {
                        self.state["refused"][&refusal] = json!({"job":id, "reason":format!("{out} holds no JSON object")});
                        bump(&mut counts, "unread");
                        continue;
                    }
                    drafts.insert(id.clone(), draft);
                    if retrying {
                        ready_retries.push(id.clone());
                    } else {
                        pending.push(id.clone());
                    }
                }
                Err(PartError::Missing(_)) if !retrying && job.get("part_hashes").is_none() => {
                    missing.push(id.clone());
                    if let Some(refused) = self.state["refused"].as_object_mut() {
                        refused.shift_remove(&refusal);
                    }
                }
                Err(error) => {
                    self.state["refused"][&refusal] = json!({"job":id, "reason":error.message()});
                    bump(&mut counts, "unread");
                }
            }
        }
        self.save_state()?;
        let retried_jobs = ready_retries.len();
        let mut to_apply = pending;
        to_apply.extend(ready_retries);
        // -MaxJobs: a share of the jobs per call; the caller repeats apply until pending_jobs is 0.
        let mut later: Vec<String> = Vec::new();
        if self.p.max_jobs > 0 && to_apply.len() > self.p.max_jobs as usize {
            later = to_apply.split_off(self.p.max_jobs as usize);
        }
        let mut addresses: Vec<String> = Vec::new();
        for id in &to_apply {
            let job = &self.state["jobs"][id.as_str()];
            addresses.extend(ps_items(&job["cards"]).iter().map(s));
            if truthy(&job["candidates"])
                && let Some(m) = job["candidates"].as_object()
            {
                for v in m.values() {
                    addresses.extend(ps_items(v).iter().map(s));
                }
            }
        }
        let addresses = ps::select_unique(addresses);
        let mut current: HashMap<String, Value> = HashMap::new();
        if !addresses.is_empty() {
            let (read, _) = self.zt()?.cards_with_identity(&addresses, "text")?;
            for (at, card) in addresses.iter().zip(read.cards) {
                current.insert(ci(at), card);
            }
        }
        // Persist the operation namespace before the first write, including on legacy plans.
        if self.state["edit_operation_run"].as_str().is_none()
            && to_apply.iter().any(|id| eq(&field(&self.state["jobs"][id.as_str()], "kind"), "fix"))
        {
            let mut nonce = [0; 16];
            getrandom::fill(&mut nonce).map_err(|error| anyhow::anyhow!("create Card edit run identity: {error}"))?;
            self.state["edit_operation_run"] = json!(crate::canon::sha256_hex(&nonce));
            util::write_atomic(&self.state_file, &ps::json_pretty(&self.state))?;
        }
        let edit_run = field(&self.state, "edit_operation_run");
        for id in &to_apply {
            let job = self.state["jobs"][id.as_str()].clone();
            let only = retry.get(id);
            let (mut result, hashes) = drafts.remove(id).expect("every ready job has a validated draft");
            if let Some(hashes) = hashes {
                self.bind_part_draft(id, &job, &result, hashes)?;
            }
            if let Some(refused) = self.state["refused"].as_object_mut() {
                refused.shift_remove(&format!("job:{id}"));
            }
            if let Some(keys) = only {
                retain_refused_siblings(&mut result, keys);
            }
            let job_cards: Vec<String> = ps_items(&job["cards"]).iter().map(s).collect();
            let answer = |name: &str| if result.is_object() { result[name].clone() } else { Value::Null };
            if eq(&field(&job, "kind"), "fix") {
                let mut edits: Vec<Value> = Vec::new();
                let mut entries: HashMap<String, Value> = HashMap::new();
                let mut late_splits: Vec<(String, Value)> = Vec::new();
                for (position, mut entry) in ps_array(&answer("cards")).into_iter().enumerate() {
                    let a = field(&entry, "address");
                    if !is_in(&a, &job_cards) {
                        continue;
                    }
                    if !retry_allows(only, &a) {
                        continue;
                    }
                    if only.is_some() {
                        if let Some(m) = self.state["refused"].as_object_mut() {
                            m.shift_remove(&a);
                        }
                        bump(&mut counts, "retried");
                    }
                    let verdict = field(&entry, "verdict");
                    let old = self.state["plan"][&a].clone();
                    // The writer saw the body without the Bridge's paragraphs; the Card keeps its own.
                    if entry.get("body").is_some() {
                        entry["body"] = json!(crate::bridge::keep_bridge_lines(&field(&old, "body"), &field(&entry, "body")));
                    }
                    let refuse = |state: &mut Value, counts: &mut Vec<(&str, i64)>, reason: String| {
                        state["refused"][&a] = json!({ "job": id, "reason": reason });
                        bump(counts, "refused");
                    };
                    if eq(&verdict, "ok") {
                        bump(&mut counts, "ok");
                        self.state["applied"][&a] = json!({ "job": id, "verdict": "ok", "note": field(&entry, "note") });
                        continue;
                    }
                    if eq(&verdict, "merge") {
                        bump(&mut counts, "merge");
                        push(&mut self.state["merges"], json!({ "address": a, "merge_with": field(&entry, "merge_with"), "note": field(&entry, "note") }));
                        self.state["applied"][&a] = json!({ "job": id, "verdict": "merge" });
                        continue;
                    }
                    if !is_in(&verdict, &["fix", "split", "unfaithful"]) {
                        refuse(&mut self.state, &mut counts, format!("unknown verdict `{verdict}`"));
                        continue;
                    }
                    if !self.writable(&a, &field(&old, "category")) {
                        refuse(&mut self.state, &mut counts, format!("category {} is not writable", field(&old, "category")));
                        continue;
                    }
                    // The title and the body decide a change; the stored text also holds the Reverse links.
                    let Some(now) = current.get(&ci(&a)) else {
                        refuse(&mut self.state, &mut counts, "the Card changed since the plan".into());
                        continue;
                    };
                    let already_applied = match edit_already_applied(now, &old, &entry) {
                        Ok(applied) => applied,
                        Err(reason) => {
                            refuse(&mut self.state, &mut counts, reason.into());
                            continue;
                        }
                    };
                    // Already written (a run stopped part way): record it, and make a split Card that run did not make.
                    if already_applied {
                        if eq(&verdict, "split") && !self.split_recorded(&a, id) {
                            // Recovery also needs side Cards, which the lean before-state read omits.
                            let full = self.zt()?.call("get_card", json!({ "at": a }))?;
                            if field(&full, "title") != field(now, "title") || field(&full, "body") != field(now, "body") {
                                bail!("incomplete Card apply: changing read view for split parent `{a}`");
                            }
                            let side_titles: Vec<String> = ps_items(&full["sides"]).iter().map(|x| field(x, "title").trim().to_string()).collect();
                            let pending_parts: Vec<_> = ps_array(&entry["split"]).into_iter()
                                .filter(|part| !is_in(field(part, "title").trim(), &side_titles)).collect();
                            if self.state.get("known_addresses").is_some()
                                && let Some(why) = self.check_link_targets(
                                    pending_parts.iter().flat_map(draft_link_targets).collect(),
                                    true,
                                    Self::read_live_link_targets,
                                )?
                            {
                                refuse(&mut self.state, &mut counts, why);
                                continue;
                            }
                            late_splits.extend(pending_parts.into_iter().map(|part| (a.clone(), part)));
                        }
                        self.state["applied"][&a] = json!({ "job": id, "verdict": verdict, "note": field(&entry, "note") });
                        continue;
                    }
                    if !now["text"].is_string() {
                        refuse(&mut self.state, &mut counts, "the Card read has no stored text for a guarded edit".into());
                        continue;
                    }
                    if let Some(why) = self.test_rewrite(&old, &entry, true, Self::read_live_link_targets)? {
                        refuse(&mut self.state, &mut counts, why);
                        continue;
                    }
                    edits.push(guarded_card_edit(&edit_run, id, position, &a, now, &entry));
                    entries.insert(ci(&a), entry);
                }
                // The edits first; a split Card only for an edit that is written, and only once.
                let done = self.apply_guarded_edits(&edits, &current)?;
                let mut creates: Vec<Value> = Vec::new();
                let mut from: Vec<String> = Vec::new();
                for (edit, r) in edits.iter().zip(&done) {
                    let a = field(&edit["arguments"], "at");
                    let entry = entries.get(&ci(&a)).cloned().unwrap_or(Value::Null);
                    if let Err(error) = r {
                        self.state["refused"][&a] = json!({ "job": id, "reason": format!("zt: {error}") });
                        bump(&mut counts, "refused");
                        continue;
                    }
                    self.state["applied"][&a] = json!({ "job": id, "verdict": field(&entry, "verdict"), "note": field(&entry, "note") });
                    if eq(&field(&entry, "verdict"), "unfaithful") {
                        bump(&mut counts, "unfaithful");
                    } else {
                        bump(&mut counts, "fix");
                    }
                    if eq(&field(&entry, "verdict"), "split") && !self.split_recorded(&a, id) {
                        for part in ps_array(&entry["split"]) {
                            creates.push(json!({ "tool": "create_successor", "arguments": { "at": a, "kind": "side", "title": field(&part, "title").trim(), "body": trim_end(&field(&part, "body")) } }));
                            from.push(a.clone());
                        }
                    }
                }
                for (at, part) in late_splits {
                    creates.push(json!({ "tool": "create_successor", "arguments": { "at": at, "kind": "side", "title": field(&part, "title").trim(), "body": trim_end(&field(&part, "body")) } }));
                    from.push(at);
                }
                let made = self.invoke_writes(&creates)?;
                for (k, r) in made.iter().enumerate() {
                    match r {
                        Ok(address) => {
                            push(&mut self.state["splits"], json!({ "from": from[k], "address": address, "job": id }));
                            bump(&mut counts, "split");
                            self.add_owned(&from[k], address)?;
                        }
                        Err(error) => {
                            self.state["refused"][&format!("split:{}:{k}", from[k])] = json!({ "job": id, "reason": format!("zt: {error}") });
                            bump(&mut counts, "refused");
                        }
                    }
                }
                // #187: the fill half of a review-and-fill job. A Card's corrected source span
                // replaces its log entry, an `add` becomes a Side successor of the note covering
                // the unit before the gap (else of the group's anchor), and a `skip` is recorded
                // where the coverage command reads it.
                if !job_groups(&job).is_empty() {
                    for entry in ps_array(&answer("cards")) {
                        let a = field(&entry, "address");
                        let span = field(&entry, "span").trim().to_string();
                        if !span.is_empty() && is_in(&a, &job_cards) && retry_allows(only, &a) {
                            self.set_src(&a, &span)?;
                        }
                    }
                    let mut fills = Vec::new();
                    let mut calls: Vec<Value> = Vec::new();
                    for add in ps_array(&answer("adds")) {
                        let span = field(&add, "span").trim().to_string();
                        let key = format!("add:{span}");
                        if let Some(refused) = self.state["refused"].as_object_mut() {
                            refused.shift_remove(&key);
                        }
                        match self.prepare_fill_call(&job, &add, &span, Self::read_live_link_targets)? {
                            Ok(call) => {
                                fills.push((field(&call["arguments"], "at"), span, field(&call["arguments"], "title")));
                                calls.push(call);
                            }
                            Err(reason) => {
                                self.state["refused"][&key] = json!({ "job": id, "reason": reason });
                                bump(&mut counts, "refused");
                            }
                        }
                    }
                    let made = self.invoke_writes(&calls)?;
                    for (k, r) in made.iter().enumerate() {
                        let (parent, span, title) = &fills[k];
                        match r {
                            Ok(address) => {
                                push(&mut self.state["adds"], json!({ "job": id, "address": address, "span": span, "parent": parent, "title": title }));
                                self.append_src(address, span)?;
                                self.add_owned(parent, address)?;
                                bump(&mut counts, "add");
                            }
                            Err(error) => {
                                self.state["refused"][&format!("add:{span}")] = json!({ "job": id, "reason": format!("zt: {error}") });
                                bump(&mut counts, "refused");
                            }
                        }
                    }
                    let mut added: Vec<Value> = Vec::new();
                    for n in job_groups(&job) {
                        let skips: Vec<Value> = ps_array(&answer("skips"))
                            .into_iter()
                            .filter(|skip| {
                                let unit = field(skip, "unit");
                                let spans = coverage::parse_spans(&unit);
                                spans.first().and_then(|span| self.group_of_section(&job, &span.section)) == Some(n)
                            })
                            .collect();
                        added.extend(self.record_skips(n, &skips)?);
                        if let Some(refused) = self.state["refused"].as_object_mut() {
                            for skip in skips {
                                refused.shift_remove(&format!("skip:{}", field(&skip, "unit").trim()));
                            }
                        }
                    }
                    for skip in &added {
                        push(&mut self.state["skips"], json!({ "job": id, "unit": field(skip, "unit"), "reason": field(skip, "reason"), "names": field(skip, "names") }));
                        bump(&mut counts, "skip");
                    }
                }
                // #191: a group job's second half: its orphan Links, in the same draft.
                if !Self::orphan_cards(&job).is_empty() && job["candidates"].is_object() {
                    self.apply_orphan_links(id, &job, &result, &current, &mut counts)?;
                }
            } else {
                self.apply_orphan_links(id, &job, &result, &current, &mut counts)?;
            }
            self.state["jobs"][id.as_str()]["applied"] = json!(true);
            // After every job: a run stopped part way loses at most the job it was writing.
            self.save_state()?;
        }
        self.save_state()?;
        let counts: Map<String, Value> = counts.into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
        Self::print_last(&json!({
            "applied_jobs": to_apply.len(), "pending_jobs": later.len(), "retried_jobs": retried_jobs,
            "waiting_jobs": missing, "counts": counts
        }))
    }

    fn bind_part_draft(&mut self, id: &str, job: &Value, draft: &Value, hashes: Value) -> Result<()> {
        if job.get("part_hashes").is_none() {
            self.state["jobs"][id]["part_hashes"] = hashes;
            util::write_atomic(&self.state_file, &ps::json_pretty(&self.state))?;
        }
        util::write_atomic(field(job, "out"), &ps::json_pretty(draft))
    }

    /// The orphan-link half of a job's draft (#191): a `links` entry appends one sentence to a
    /// candidate Card, a `none` entry records why no candidate fits. A group job and an orphan job
    /// both use it; the Cards it answers for are the job's `orphans`, else its `cards`.
    fn apply_orphan_links(
        &mut self,
        id: &str,
        job: &Value,
        result: &Value,
        current: &HashMap<String, Value>,
        counts: &mut Vec<(&str, i64)>,
    ) -> Result<()> {
        let answer = |name: &str| if result.is_object() { result[name].clone() } else { Value::Null };
        let job_cards = Self::orphan_cards(job);
        let mut calls: Vec<Value> = Vec::new();
        let mut what: Vec<(String, String)> = Vec::new();
        for l in ps_array(&answer("links")) {
            let to = field(&l, "to");
            let from = field(&l, "from");
            let key = format!("{to}<-{from}");
            let text = field(&l, "text").trim().to_string();
            if !is_in(&to, &job_cards) {
                continue;
            }
            if let Some(refused) = self.state["refused"].as_object_mut() {
                refused.shift_remove(&key);
            }
            let cands: Vec<String> = ps_array(&job["candidates"][&to]).iter().map(s).collect();
            let mut reason = None;
            if !is_in(&from, &cands) {
                reason = Some(format!("`{from}` is not a candidate"));
            } else if !text.contains(&format!("[[{to}]]")) {
                reason = Some("the text does not link the orphan".into());
            } else if !text::kinded(&text, &to) {
                reason = Some("no kind word before the Link".into());
            } else if SEMICOLON.is_match(&text) {
                reason = Some("a semicolon".into());
            } else {
                let scoped_live = self.state.get("known_addresses").is_some();
                let targets = if scoped_live {
                    let old_body = current.get(&ci(&from)).map(|card| field(card, "body")).unwrap_or_default();
                    introduced_link_targets(&old_body, &text)
                } else {
                    text::LINK.captures_iter(&text).map(|c| c[1].to_string())
                        .filter(|target| !eq(target, &to)).collect()
                };
                if (!scoped_live || !targets.is_empty()) && !self.unknown_link_targets(targets, true)?.is_empty() {
                    reason = Some("a Link to a Card that does not exist".into());
                }
            }
            if let Some(reason) = reason {
                self.state["refused"][&format!("{to}<-{from}")] = json!({ "job": id, "reason": reason });
                bump(counts, "refused");
                continue;
            }
            // Already appended by a run that stopped part way: record it, do not append it twice.
            if let Some(card) = current.get(&ci(&from))
                && field(card, "body").contains(&text)
            {
                push(&mut self.state["orphan_links"], json!({ "to": to, "from": from }));
                bump(counts, "orphan_links");
                continue;
            }
            calls.push(json!({ "tool": "append_card", "arguments": { "at": from, "text": text } }));
            what.push((to, from));
        }
        for n in ps_array(&answer("none")) {
            let orphan = field(&n, "orphan");
            if let Some(refused) = self.state["refused"].as_object_mut() {
                refused.shift_remove(&format!("none:{orphan}"));
            }
            push(&mut self.state["orphan_none"], json!({ "orphan": orphan, "note": field(&n, "note") }));
            bump(counts, "orphan_none");
        }
        let done = self.invoke_writes(&calls)?;
        for (k, (to, from)) in what.iter().enumerate() {
            match done.get(k).cloned().unwrap_or_else(|| Err("no result".into())) {
                Ok(_) => {
                    push(&mut self.state["orphan_links"], json!({ "to": to, "from": from }));
                    bump(counts, "orphan_links");
                }
                Err(error) => {
                    self.state["refused"][&format!("{to}<-{from}")] = json!({ "job": id, "reason": format!("zt: {error}") });
                    bump(counts, "refused");
                }
            }
        }
        Ok(())
    }

    fn split_recorded(&self, from: &str, job: &str) -> bool {
        ps_items(&self.state["splits"]).iter().any(|x| eq(&field(x, "from"), from) && eq(&field(x, "job"), job))
    }

    /// Whether one Card of an applied job belongs in its follow-up job: it still has a blocking fault,
    /// or its rewrite was refused. #191: a Card this cycle cannot write stays refused and reported —
    /// a follow-up job would only repeat the same `not writable` refusal, so it is never sent again.
    /// A Card its job already wrote as `ok` or `merge` stays out too.
    fn follows_up(left: &[(String, String)], refused: &Value, applied: &Value) -> bool {
        if truthy(refused) && field(refused, "reason").ends_with("is not writable") {
            return false;
        }
        if left.is_empty() && !truthy(refused) {
            return false;
        }
        !(truthy(applied) && is_in(&field(applied, "verdict"), &["ok", "merge"]) && !truthy(refused))
    }

    // --- check -----------------------------------------------------------------------------------

    fn step_check(&mut self) -> Result<()> {
        if self.state.is_null() {
            bail!("run plan first");
        }
        let audit = self.invoke_audit(&join_path(&self.p.work, "after"))?;
        // #187: a review-and-fill job's follow-up carries the group's remaining uncovered units, so
        // the second round can still add or skip. The measurement reads the staging folder again.
        let group_plan = !self.p.staging.is_empty() && !ps_items(&self.state["staging_groups"]).is_empty();
        let (group_coverage, groups) = if group_plan {
            let run = coverage::read_run(Path::new(&self.p.staging), None)?;
            (Some(coverage::report(&run.input)), coverage::staging_groups(Path::new(&self.p.staging))?)
        } else {
            (None, Vec::new())
        };
        let mut jobs: Vec<Value> = Vec::new();
        let mut total: usize = 0;
        for id in ps::keys(&self.state["jobs"]) {
            let job = self.state["jobs"][&id].clone();
            if !eq(&field(&job, "kind"), "fix") || !truthy(&job["applied"]) || truthy(&job["followed"]) {
                continue;
            }
            // The job's Cards and the Cards its splits made: a new Card is checked like the others.
            let mut addresses: Vec<String> = ps_items(&job["cards"]).iter().map(s).collect();
            addresses.extend(ps_items(&self.state["splits"]).iter().filter(|x| eq(&field(x, "job"), &id)).map(|x| field(x, "address")));
            let mut open: Vec<(String, Vec<(String, String)>, Value)> = Vec::new();
            for a in addresses {
                let left = self.hard_faults(&audit, &a);
                let refused = self.state["refused"].get(&a).cloned().unwrap_or(Value::Null);
                if !Self::follows_up(&left, &refused, &self.state["applied"][&a]) {
                    continue;
                }
                open.push((a, left, refused));
            }
            if open.is_empty() {
                continue;
            }
            total += open.iter().map(|o| o.1.len()).sum::<usize>();
            let fid = format!("{id}-r2");
            let out = join_path(&self.out_dir, &format!("{fid}.json"));
            let mut sb = format!(
                "# 任务 {fid}（第二轮）{NL}{NL}检查脚本核对了你写入的卡片。下面的卡片仍有问题，或你的改写被拒绝。只修正这些卡片，把结果写入 `{out}`（格式同前）。{NL}{NL}"
            );
            // The follow-up has its own id and file: its own self-check line, not the first job's.
            // A group job's follow-up also carries the group's remaining fill targets (#187) and the
            // orphan Links still open in it (#191).
            let mut fills_line: Vec<Value> = Vec::new();
            let mut fill_block = String::new();
            let mut follow_orphans: Vec<String> = Vec::new();
            let mut follow_candidates = Map::new();
            let mut orphan_block = String::new();
            let follow_groups = job_groups(&job);
            self.add_self_check(&mut sb, &fid)?;
            if let Some(cov) = &group_coverage {
                for g in groups.iter().filter(|g| follow_groups.contains(&g.n)) {
                    let fills = self.fills_of_group(&audit, cov, g);
                    if !fills.is_empty() {
                        fill_block.push_str(&format!("## 第 {} 组仍未覆盖的段落（{}）{NL}{NL}每段写一条 `adds` 或一条 `skips`。{NL}{NL}", g.n, fills.len()));
                        for fill in &fills {
                            let parent = if fill.parent == g.anchor {
                                format!("作为本组锚点 `{}` 的侧后继", g.anchor)
                            } else {
                                format!("作为 `{}` 的侧后继", fill.parent)
                            };
                            fill_block.push_str(&format!("### `{}` {parent}{NL}{NL}````markdown{NL}{}{NL}````{NL}{NL}", fill.unit(), fill.text.trim_end()));
                        }
                    }
                    fill_block.push_str(&Self::c3_block(cov, &self.book_key(), g.n));
                    fills_line.extend(fills.iter().map(|f| json!({"unit": f.unit(), "section": f.section, "start": f.start, "end": f.end, "text": f.text, "parent": f.parent})));
                }
            }
            sb.push_str(&fill_block);
            // #191: a group job's orphan Links that are still open, and whose writer has not answered
            // `none` already, go back in the same conversation's follow-up.
            if !ps_items(&job["orphans"]).is_empty() {
                let answered: HashSet<String> = ps_items(&self.state["orphan_none"]).iter().map(|x| ci(&field(x, "orphan"))).collect();
                let listed: HashSet<String> = ps_items(&job["orphans"]).iter().map(s).collect();
                let still: Vec<Value> = open
                    .iter()
                    .filter(|(a, _, _)| listed.contains(a) && !answered.contains(&ci(a)) && Self::has_orphan_fault(&audit, a, &["I5", "E4", "F4"]))
                    .filter_map(|(a, _, _)| audit.card(a).cloned())
                    .collect();
                if !still.is_empty() {
                    let docs: Vec<(String, String)> = audit
                        .cards
                        .iter()
                        .filter(|c| is_in(&field(c, "category"), &["idea", "event", "finding", "anchor"]))
                        .map(|c| (field(c, "address"), format!("{} {} {}", field(c, "title"), field(c, "title"), field(c, "body"))))
                        .collect();
                    let model = Relatedness::new(&docs, 80);
                    let (block, candidates) = self.orphan_block(&audit, &model, &still, "仍未链接的孤立卡片");
                    orphan_block = block;
                    follow_orphans = still.iter().map(|c| field(c, "address")).collect();
                    follow_candidates = candidates;
                }
            }
            sb.push_str(&orphan_block);
            for (a, left, refused) in &open {
                let Some(card) = audit.card(a) else { continue };
                self.state["plan"][a.as_str()] = planned_card(card);
                let mut faults = left.clone();
                if truthy(refused) {
                    let reason = field(refused, "reason");
                    // S27 (#166, R0447): a refused `card_check` carries the archive's own blocking
                    // fault lines; each becomes one fault of this bounded follow-up job.
                    let refused_lines = refused_faults(&reason);
                    if refused_lines.is_empty() {
                        faults.push(("拒绝".into(), format!("脚本拒绝了上一轮的改写：{reason}")));
                    } else {
                        faults.push(("拒绝".into(), "脚本拒绝了上一轮的改写；按下面的每一行改正：".into()));
                        for line in refused_lines {
                            faults.push(("拒绝".into(), line));
                        }
                    }
                }
                let span = field(&self.state["src"], a);
                let text = span_text(&self.p.staging, &span);
                sb.push_str(&format_card(card, &faults, "", "", &span, &text));
            }
            let file = join_path(&self.p.work, &format!("{fid}.md"));
            util::write_text(&file, &sb)?;
            self.state["jobs"][&id]["followed"] = json!(true);
            let cards: Vec<String> = open.iter().map(|o| o.0.clone()).collect();
            let mut follow = json!({ "kind": "fix", "file": file, "out": out, "cards": cards, "applied": false, "followed": true });
            if !follow_groups.is_empty() {
                follow["groups"] = json!(follow_groups);
                follow["fills"] = json!(fills_line);
            }
            if !follow_orphans.is_empty() {
                follow["orphans"] = json!(follow_orphans);
                follow["candidates"] = Value::Object(follow_candidates);
            }
            self.state["jobs"][&fid] = follow;
            for (a, _, _) in &open {
                if let Some(m) = self.state["refused"].as_object_mut() {
                    m.shift_remove(a);
                }
            }
            let mut fallback = vec![join_path(&self.p.work, &leaf(&self.fix_doc()))];
            if !follow_orphans.is_empty() {
                fallback.push(join_path(&self.p.work, &leaf(&self.orphan_doc())));
            }
            fallback.push(file.clone());
            jobs.push(json!({
                "id": fid, "continue": id, "files": [file],
                "fallback": fallback, "prompt": FOLLOW_PROMPT
            }));
        }
        self.save_state()?;
        // A Card that took an orphan Link got new text: check it too, in a fresh fix job.
        let linked = ps::select_unique(ps_items(&self.state["orphan_links"]).iter().filter(|l| !truthy(&l["checked"])).map(|l| field(l, "from")));
        if let Some(list) = self.state["orphan_links"].as_array_mut() {
            for l in list.iter_mut() {
                l["checked"] = json!(true);
            }
        }
        let open: Vec<String> = linked.into_iter().filter(|a| audit.card(a).is_some() && !self.hard_faults(&audit, a).is_empty()).collect();
        if !open.is_empty() {
            let seq = self.next_seq();
            let fid = format!("fix-{seq:02}");
            let out = join_path(&self.out_dir, &format!("{fid}.json"));
            let mut sb = format!(
                "# 任务 {fid}{NL}{NL}把结果写入 `{out}`。本任务共 {} 张卡：它们刚追加了一句链接，检查脚本在其中找到问题。{NL}{NL}",
                open.len()
            );
            self.add_self_check(&mut sb, &fid)?;
            for a in &open {
                let card = audit.card(a).cloned().unwrap_or(Value::Null);
                self.state["plan"][a.as_str()] = planned_card(&card);
                let faults = self.hard_faults(&audit, a);
                if self.state["before"].get(a).is_none() {
                    self.state["before"][a.as_str()] = json!(faults.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
                }
                let span = field(&self.state["src"], a);
                let text = span_text(&self.p.staging, &span);
                sb.push_str(&format_card(&card, &faults, "", "", &span, &text));
                total += faults.len();
            }
            let file = join_path(&self.p.work, &format!("{fid}.md"));
            util::write_text(&file, &sb)?;
            self.state["jobs"][&fid] = json!({ "kind": "fix", "file": file, "out": out, "cards": open, "applied": false, "followed": true });
            jobs.push(json!({ "id": fid, "files": [join_path(&self.p.work, &leaf(&self.fix_doc())), file], "prompt": FIX_PROMPT }));
        }
        // Orphans the plan did not see: mostly Cards a split made. They get an orphan job of their own.
        let mut orphans: Vec<Value> = Vec::new();
        if !truthy(&self.state["no_orphans"]) {
            let mut handled: HashSet<String> = HashSet::new();
            if let Some(m) = self.state["jobs"].as_object() {
                for j in m.values().filter(|j| eq(&field(j, "kind"), "orphans")) {
                    handled.extend(ps_items(&j["cards"]).iter().map(s));
                }
            }
            let mut scope: HashSet<String> = ps_items(&self.state["picked"]).iter().map(s).collect();
            scope.extend(ps_items(&self.state["splits"]).iter().map(|x| field(x, "address")));
            orphans = audit
                .cards
                .iter()
                .filter(|c| {
                    let a = field(c, "address");
                    scope.contains(&a)
                        && !handled.contains(&a)
                        && is_in(&field(c, "category"), &["idea", "event", "finding"])
                        && Self::has_orphan_fault(&audit, &a, &["I5", "E4", "F4"])
                })
                .cloned()
                .collect();
            ps_sort(&mut orphans, |a, b| culture_cmp(&field(a, "address"), &field(b, "address")));
            for o in &orphans {
                let a = field(o, "address");
                if self.state["before"].get(&a).is_none() {
                    self.state["before"][a.as_str()] = json!([]);
                }
            }
            let docs: Vec<(String, String)> = audit
                .cards
                .iter()
                .filter(|c| is_in(&field(c, "category"), &["idea", "event", "finding", "anchor"]))
                .map(|c| (field(c, "address"), format!("{} {} {}", field(c, "title"), field(c, "title"), field(c, "body"))))
                .collect();
            let model = Relatedness::new(&docs, 80);
            jobs.extend(self.orphan_jobs(&audit, &model, &orphans)?);
        }
        self.save_state()?;
        let mut out = json!({ "jobs": jobs, "faults": total, "orphans": audit.orphan_check["count"], "inbound_repair_cards": orphans.len() });
        self.add_compact(&mut out, &jobs);
        Self::print_last(&out)
    }

    // --- report ----------------------------------------------------------------------------------

    fn step_report(&mut self) -> Result<()> {
        if self.state.is_null() {
            bail!("run plan first");
        }
        let audit = self.invoke_audit(&join_path(&self.p.work, "after"))?;
        let rules = self.rule_list();
        let mut before: Vec<(String, i64)> = Vec::new();
        let mut after: Vec<(String, i64)> = Vec::new();
        let add = |list: &mut Vec<(String, i64)>, k: &str| match list.iter_mut().find(|(n, _)| eq(n, k)) {
            Some(e) => e.1 += 1,
            None => list.push((k.to_string(), 1)),
        };
        let before_keys = ps::keys(&self.state["before"]);
        for a in &before_keys {
            for r in ps_items(&self.state["before"][a.as_str()]) {
                add(&mut before, &s(&r));
            }
            for (rule, _) in self.hard_faults(&audit, a) {
                add(&mut after, &rule);
            }
        }
        let orphans_after = audit.orphan_check["count"].clone();
        let mut verdicts: Vec<(String, i64)> = Vec::new();
        if let Some(m) = self.state["applied"].as_object() {
            for v in m.values() {
                add(&mut verdicts, &field(v, "verdict"));
            }
        }
        let as_map = |list: &[(String, i64)]| -> Value { Value::Object(list.iter().map(|(k, v)| (k.clone(), json!(v))).collect()) };
        let refused: Vec<Value> = ps::keys(&self.state["refused"])
            .into_iter()
            .map(|a| {
                let r = &self.state["refused"][&a];
                json!({ "address": a, "job": r["job"], "reason": r["reason"] })
            })
            .collect();
        let faults_after: i64 = after.iter().map(|x| x.1).sum();
        let review_records = self.review_records(&audit);
        let restate = restate_summary(&self.state);
        let report = json!({
            "book": self.state["book"], "groups": self.state["groups"], "rules": rules,
            "cards": before_keys.len(), "picked": ps_items(&self.state["picked"]).len(),
            "faults_before": before.iter().map(|x| x.1).sum::<i64>(), "faults_after": faults_after,
            "by_rule_before": as_map(&before), "by_rule_after": as_map(&after),
            "verdicts": as_map(&verdicts), "splits": ps_items(&self.state["splits"]).len(), "merges": ps_items(&self.state["merges"]).len(),
            "refused": refused,
            "orphan_links": ps_items(&self.state["orphan_links"]).len(), "orphan_none": ps_items(&self.state["orphan_none"]).len(),
            "adds": ps_items(&self.state["adds"]).len(), "skips": ps_items(&self.state["skips"]).len(),
            "orphans_after": orphans_after,
            "orphan_check": audit.orphan_check,
            "job_count": ps::keys(&self.state["jobs"]).len(),
            "kind": "cards_cycle", "unit_kind": if self.p.groups.is_empty() { "book" } else { "groups" },
            "work": self.state["work"], "staging": self.state["staging"], "seed": self.state["seed"],
            "model_review": self.state["model_review"],
            "audit": {"before": join_path(&self.p.work, "before"), "after": join_path(&self.p.work, "after"), "revision": audit.archive_revision, "rules": rules},
            "sample": self.state["sampled"],
            "reviews": review_records,
            "restate": restate,
            "quality_complete": faults_after == 0,
        });
        util::write_text(join_path(&self.p.work, "report.json"), &ps::json_pretty(&report))?;
        let decisions = json!({
            "merges": ps_array(&self.state["merges"]), "orphan_none": ps_array(&self.state["orphan_none"]), "splits": ps_array(&self.state["splits"]),
            "adds": ps_array(&self.state["adds"]), "skips": ps_array(&self.state["skips"])
        });
        util::write_text(join_path(&self.p.work, "decisions.json"), &ps::json_pretty(&decisions))?;
        let mut short = Map::new();
        for (k, v) in report.as_object().unwrap() {
            if k != "refused" {
                short.insert(k.clone(), v.clone());
            }
        }
        short.insert("refused".into(), json!(ps_items(&report["refused"]).len()));
        Self::print_last(&Value::Object(short))
    }

    // --- precheck --------------------------------------------------------------------------------

    /// `Get-AuditCards`: the audit's view of each Card; the later run wins.
    fn audit_cards(&self) -> Result<Vec<Value>> {
        let mut cards: Vec<Value> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for dir in ["before", "after"] {
            let f = join_path(&self.p.work, &format!("{dir}\\audit-cards.json"));
            if Path::new(&f).exists() {
                for c in ps_array(&read_json_file(&f)?) {
                    let key = ci(&field(&c, "address"));
                    match at.get(&key) {
                        Some(&i) => cards[i] = c,
                        None => {
                            at.insert(key, cards.len());
                            cards.push(c);
                        }
                    }
                }
            }
        }
        Ok(cards)
    }

    /// `New-CheckEntry`: a --json entry of zt-check, with the Links and kinded Links as zt reads them.
    fn check_entry(address: &str, title: &str, body: &str, category: &str, book: &str, parent: &str) -> Value {
        json!({
            "address": address, "title": title, "body": body, "category": category, "book": book, "parent": parent,
            "links": ps::select_unique(text::link_targets(body)), "kinds": text::link_kinds(body)
        })
    }

    /// `Invoke-StyleCheck`: zt-check on the entries (and the term table entry for R6).
    fn style_check(entries: &[Value], term: Option<&Value>) -> Result<Vec<(String, String, String)>> {
        let want: Vec<String> = entries.iter().map(|e| field(e, "address")).collect();
        let mut all = entries.to_vec();
        if let Some(t) = term {
            all.push(t.clone());
        }
        let tmp = unique_temp("card-precheck");
        let result = (|| {
            util::write_text(&tmp, &ps::json_pretty(&Value::Array(all)))?;
            let check = Check { json: tmp.clone(), setting: term.map(|t| field(t, "address")).unwrap_or_default(), ..Check::default() };
            check_offline(&check)
        })();
        let _ = std::fs::remove_file(&tmp);
        let mut out = Vec::new();
        for line in result? {
            let p: Vec<&str> = line.splitn(3, ' ').collect();
            if p.len() == 3 && is_in(p[0], &want) && RULE_NAME.is_match(p[1]) {
                out.push((p[0].to_string(), p[1].to_string(), p[2].to_string()));
            }
        }
        Ok(out)
    }

    fn fix_draft(&mut self, the_job: &Value, result: &Value, complete: bool, add: &mut dyn FnMut(&str, &str, &str)) -> Result<()> {
        let job = self.p.job.clone();
        if complete && result.get("cards").is_none() {
            add(&job, "json", "the file holds no \"cards\" list");
            return Ok(());
        }
        let rules: Vec<String> = self.rule_list().into_iter().filter(|r| !is_in(r, WHOLE_WORKSPACE)).collect();
        let info = self.audit_cards()?;
        let info_of = |a: &str| info.iter().rev().find(|c| eq(&field(c, "address"), a)).cloned();
        let job_cards: Vec<String> = ps_items(&the_job["cards"]).iter().map(s).collect();
        let mut entries: Vec<Value> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for mut entry in ps_items(&result["cards"]).into_iter().filter(truthy) {
            let a = field(&entry, "address");
            if !is_in(&a, &job_cards) {
                add(if a.is_empty() { "-" } else { &a }, "refuse", &format!("`{a}` is not a Card of job {job}"));
                continue;
            }
            if !seen.insert(ci(&a)) {
                add(&a, "entry", "a second entry for this Card: write one entry per Card");
                continue;
            }
            let verdict = field(&entry, "verdict");
            if eq(&verdict, "ok") {
                continue;
            }
            if eq(&verdict, "merge") {
                if field(&entry, "merge_with").trim().is_empty() {
                    add(&a, "entry", "merge names no merge_with");
                }
                continue;
            }
            if !is_in(&verdict, &["fix", "split", "unfaithful"]) {
                add(&a, "refuse", &format!("unknown verdict `{verdict}`"));
                continue;
            }
            let old = self.state["plan"][&a].clone();
            // The writer saw the body without the Bridge's paragraphs; check the draft as it will be written.
            if entry.get("body").is_some() {
                entry["body"] = json!(crate::bridge::keep_bridge_lines(&field(&old, "body"), &field(&entry, "body")));
            }
            if !self.writable(&a, &field(&old, "category")) {
                add(&a, "refuse", &format!("category {} is not writable", field(&old, "category")));
                continue;
            }
            if let Some(why) = self.test_rewrite(&old, &entry, false, Self::read_live_link_targets)? {
                add(&a, "refuse", &why);
            }
            let card = info_of(&a);
            let book = match &card {
                Some(c) if truthy(&c["book"]) => field(c, "book"),
                _ => field(&self.state, "book"),
            };
            let parent = card.as_ref().map(|c| field(c, "parent")).unwrap_or_default();
            let title = field(&entry, "title").trim().to_string();
            let body = trim_end(&field(&entry, "body"));
            if !title.is_empty() && !body.trim().is_empty() {
                entries.push(Self::check_entry(&a, &title, &body, &field(&old, "category"), &book, &parent));
            }
            if eq(&verdict, "split") {
                // A split Card is an Idea Card filed as a Side successor of this Card: its parent.
                for (n, part) in ps_items(&entry["split"]).into_iter().filter(truthy).enumerate() {
                    let pt = field(&part, "title").trim().to_string();
                    let pb = trim_end(&field(&part, "body"));
                    if !pt.is_empty() && !pb.trim().is_empty() {
                        entries.push(Self::check_entry(&format!("{a}+split{}", n + 1), &pt, &pb, "idea", &book, &a));
                    }
                }
            }
        }
        for a in &job_cards {
            if complete && !seen.contains(&ci(a)) {
                add(a, "entry", "no entry for this Card: write one entry per Card");
            }
        }
        // #187: the fill half. A Card's corrected span must name its lines inside this group's
        // sections, an `add` needs a title, a body and such a span, and a `skip` must name a unit
        // and one of the listed reasons (the coverage check then resolves the unit).
        let grouped = !job_groups(the_job).is_empty();
        let sections: Vec<String> = self.sections_of(the_job);
        for entry in ps_items(&result["cards"]).into_iter().filter(truthy) {
            let a = field(&entry, "address");
            let span = field(&entry, "span").trim().to_string();
            if span.is_empty() || !is_in(&a, &job_cards) {
                continue;
            }
            if !grouped {
                add(&a, "refuse", "this job has no group: a span is not written here");
            } else if let Some(why) = span_fault(&span, &sections) {
                add(&a, "refuse", &why);
            }
        }
        let book = field(&self.state, "book");
        let mut adds: Vec<Value> = Vec::new();
        for entry in ps_items(&result["adds"]).into_iter().filter(truthy) {
            let span = field(&entry, "span").trim().to_string();
            let title = field(&entry, "title").trim().to_string();
            let body = trim_end(&field(&entry, "body"));
            let at = if span.is_empty() { "add".to_string() } else { span.clone() };
            if !grouped {
                add(&at, "refuse", "this job has no group: a fill Card is not written here");
                continue;
            }
            if title.is_empty() || body.trim().is_empty() || span.is_empty() {
                add(&at, "entry", "an add needs a title, a body and a span");
                continue;
            }
            if let Some(why) = span_fault(&span, &sections) {
                add(&at, "refuse", &why);
                continue;
            }
            if let Some(why) = self.check_link_targets(
                authored_link_targets(&body).map(str::to_owned).collect(),
                false,
                Self::read_live_link_targets,
            )? {
                add(&at, "refuse", &why);
                continue;
            }
            adds.push(Self::check_entry(&format!("add#{}", adds.len() + 1), &title, &body, "idea", &book, ""));
        }
        for entry in ps_items(&result["skips"]).into_iter().filter(truthy) {
            let span = field(&entry, "unit").trim().to_string();
            let reason = field(&entry, "reason").trim().to_string();
            let at = if span.is_empty() { "skip".to_string() } else { span.clone() };
            if !grouped {
                add(&at, "refuse", "this job has no group: a skip is not written here");
                continue;
            }
            if span.is_empty() {
                add(&at, "entry", "a skip names no unit");
                continue;
            }
            if let Some(why) = span_fault(&span, &sections) {
                add(&at, "refuse", &why);
            } else if !coverage::REASONS.contains(&reason.as_str()) {
                add(&at, "refuse", &format!("`{reason}` is not one of {}", coverage::REASONS.join("、")));
            }
        }
        entries.extend(adds);
        if entries.is_empty() {
            return Ok(());
        }
        let mut term = None;
        if is_in("R6", &rules) {
            let book = field(&self.state, "book");
            if let Some(t) = info.iter().find(|c| eq(&field(c, "tree"), &book) && TERMS_TITLE.is_match(&field(c, "title"))) {
                term = Some(json!({ "address": field(t, "address"), "title": field(t, "title"), "body": field(t, "body") }));
            }
        }
        for (address, rule, text) in Self::style_check(&entries, term.as_ref())? {
            if is_in(&rule, &rules) {
                add(&address, &rule, &text);
            }
        }
        Ok(())
    }

    fn orphan_draft(&mut self, the_job: &Value, result: &Value, complete: bool, add: &mut dyn FnMut(&str, &str, &str)) -> Result<()> {
        let job = self.p.job.clone();
        let mut rules: Vec<String> = self.rule_list().into_iter().filter(|r| (R_RULE.is_match(r) && !eq(r, "R3")) || eq(r, "L1")).collect();
        rules.push("L2".into());
        let job_cards: Vec<String> = Self::orphan_cards(the_job);
        let book = field(&self.state, "book");
        let mut entries: Vec<Value> = Vec::new();
        let mut done: HashSet<String> = HashSet::new();
        for l in ps_items(&result["links"]).into_iter().filter(truthy) {
            let to = field(&l, "to");
            let from = field(&l, "from");
            let text = field(&l, "text").trim().to_string();
            let at = format!("{to}<-{from}");
            if !is_in(&to, &job_cards) {
                add(&at, "refuse", &format!("`{to}` is not an orphan of job {job}"));
                continue;
            }
            done.insert(ci(&to));
            let cands: Vec<String> = ps_array(&the_job["candidates"][&to]).iter().map(s).collect();
            if !is_in(&from, &cands) {
                add(&at, "refuse", &format!("`{from}` is not a candidate: choose one of {}", cands.join(", ")));
            }
            if !text.contains(&format!("[[{to}]]")) {
                add(&at, "refuse", "the text does not link the orphan");
            } else if !text::kinded(&text, &to) {
                add(&at, "refuse", "no kind word before the Link");
            }
            if SEMICOLON.is_match(&text) {
                add(&at, "refuse", "a semicolon");
            }
            let raw: Vec<String> = text::LINK.captures_iter(&text).map(|c| c[1].to_string()).collect();
            let known = self.known()?;
            let unknown: Vec<String> = raw.into_iter().filter(|t| !known.contains(t) && !eq(t, &to)).collect();
            if !unknown.is_empty() {
                add(
                    &at,
                    "refuse",
                    &format!("a Link to a Card that does not exist: {}", unknown.iter().map(|u| format!("[[{u}]]")).collect::<Vec<_>>().join(" ")),
                );
            }
            // The sentence alone, as an anchor: no I2 on one sentence; I1 on the empty title is dropped.
            if !text.is_empty() {
                entries.push(Self::check_entry(&at, "", &text, "anchor", &book, ""));
            }
        }
        for n in ps_items(&result["none"]).into_iter().filter(truthy) {
            let o = field(&n, "orphan");
            if !is_in(&o, &job_cards) {
                add(if o.is_empty() { "-" } else { &o }, "entry", &format!("`{o}` is not an orphan of job {job}"));
            } else {
                done.insert(ci(&o));
            }
        }
        for a in &job_cards {
            if complete && !done.contains(&ci(a)) {
                add(a, "entry", "no entry for this orphan: put it in \"links\" or in \"none\"");
            }
        }
        if entries.is_empty() {
            return Ok(());
        }
        for (address, rule, text) in Self::style_check(&entries, None)? {
            if is_in(&rule, &rules) {
                add(&address, &rule, &text);
            }
        }
        Ok(())
    }

    fn step_precheck(&mut self) -> Result<()> {
        util::print_lines(&self.precheck_lines()?)
    }

    fn precheck_lines(&mut self) -> Result<Vec<String>> {
        if self.state.get("known_addresses").is_some() {
            self.known()?;
        }
        let mut faults: Vec<String> = Vec::new();
        // An advisory line is printed but is not a fault: it is the checker's advice, never a
        // reason a draft stays open (#187). A review-and-fill job reaches `faults: 0` when every
        // blocking fault is gone, as zt-check's own count does.
        let mut blocking = 0usize;
        let mut add = |address: &str, rule: &str, text: &str| {
            if !text.contains("(advisory)") {
                blocking += 1;
            }
            faults.push(format!("{address} {rule} {}", SPACES.replace_all(text, " ").trim()));
        };
        let job = self.p.job.clone();
        let the_job = if !self.state.is_null() && !job.is_empty() { self.state["jobs"].get(&job).cloned() } else { None };
        let mut part_only = false;
        match the_job {
            None => add(if job.is_empty() { "-" } else { &job }, "job", &format!("no job `{job}` in {}", self.state_file)),
            Some(the_job) => {
                let out = field(&the_job, "out");
                let path = if self.p.file.is_empty() { out.clone() } else { self.p.file.clone() };
                part_only = !self.p.file.is_empty() && part_count(&the_job) >= 2;
                let parsed = if part_only {
                    let resolved = std::fs::canonicalize(&path).ok();
                    let declared = (1..=part_count(&the_job)).map(|i| part_file(&out, i)).any(|part| {
                        part == path || resolved.as_ref().is_some_and(|path| std::fs::canonicalize(&part).as_ref().is_ok_and(|p| p == path))
                    });
                    if declared {
                        let bytes = std::fs::read(&path).with_context(|| format!("cannot read part {path}"));
                        bytes.and_then(|bytes| parse_part(&path, &bytes).map(Value::Object)
                            .map_err(|error| anyhow::anyhow!("{}", error.message())))
                    } else {
                        Err(anyhow::anyhow!("`{path}` is not a declared part of {job}"))
                    }
                } else {
                    match bound_parts(&the_job, false) {
                        Ok(Some(parts)) => {
                            util::write_atomic(&out, &ps::json_pretty(&parts.draft))?;
                            Ok(parts.draft)
                        }
                        Ok(None) => read_json_file(&path),
                        Err(error) => Err(anyhow::anyhow!("{}", error.message())),
                    }
                };
                let result = match parsed {
                    Ok(Value::Null) => { add(&job, "json", &format!("the file {path} is empty")); None }
                    Ok(Value::Object(m)) => Some(Value::Object(m)),
                    Ok(_) => { add(&job, "json", &format!("the file {path} holds no JSON object")); None }
                    Err(error) => { add(&job, "json", &format!("{error:#}")); None }
                };
                if let Some(result) = result {
                    if eq(&field(&the_job, "kind"), "fix") {
                        self.fix_draft(&the_job, &result, !part_only, &mut add)?;
                        // #191: a group job answers for its orphan Links in the same draft.
                        if the_job["candidates"].is_object() && !Self::orphan_cards(&the_job).is_empty() {
                            self.orphan_draft(&the_job, &result, !part_only, &mut add)?;
                        }
                        // The job's one check also measures its groups' coverage over this draft.
                        let groups = job_groups(&the_job);
                        if !part_only && !groups.is_empty() {
                            let staging = field(&self.state, "staging");
                            for line in coverage::draft_faults(Path::new(&staging), &groups, &path, &result)? {
                                let (at, rest) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                                let (rule, text) = rest.split_once(' ').unwrap_or((rest, ""));
                                add(at, rule, text);
                            }
                        }
                    } else {
                        self.orphan_draft(&the_job, &result, !part_only, &mut add)?;
                    }
                }
            }
        }
        if part_only {
            faults.insert(0, format!("{job} part-only check. Run -Job {job} without -File to certify the full job."));
            faults.push(format!("part_faults: {blocking}"));
        } else {
            faults.push(format!("faults: {blocking}"));
        }
        Ok(faults)
    }
}

fn push(list: &mut Value, item: Value) {
    if !list.is_array() {
        *list = Value::Array(ps_items(list));
    }
    if let Some(items) = list.as_array_mut() {
        items.push(item);
    }
}

/// None, or why a Card span cannot be written (#187): a span must name its lines, and a named
/// section must be one of the group's staged sections.
fn span_fault(span: &str, sections: &[String]) -> Option<String> {
    let spans = coverage::parse_spans(span);
    if spans.is_empty() {
        return Some(format!("`{span}` names no section"));
    }
    for s in &spans {
        if s.start.is_none() {
            return Some(format!("`{}` names only a file: write a line range", s.raw));
        }
        if !sections.is_empty() && !is_in(&s.section, sections) {
            return Some(format!("`{}` names a section outside this group", s.raw));
        }
    }
    None
}

/// The Links a rewrite would lose: every kept Link the new text does not carry, except a Term macro
/// whose visible label still stands in the new text (S26, #169; design 14.5, US087). A writer may
/// write the visible term plainly, and the finalization's Term-link round restores the macro; a
/// relabelled or truly dropped Term use still loses its label and is refused.
fn lost_links(old_text: &str, new_text: &str) -> Vec<String> {
    let keep = text::keep(old_text);
    let now = text::keep(new_text);
    keep.links
        .iter()
        .filter(|link| !is_in(link, &now.links))
        .filter(|link| match link.split_once('@') {
            Some((label, _)) => {
                let label = label.trim();
                label.is_empty() || !new_text.contains(label)
            }
            None => true,
        })
        .cloned()
        .collect()
}

/// The blocking fault lines of a persisted `card_check` refusal (S27, #166, R0447). The reason
/// `invoke_writes` records is `card_check:` followed by one line per blocking fault; any other
/// refusal has none and stays the one sentence it was.
fn refused_faults(reason: &str) -> Vec<String> {
    let mut lines = reason.lines();
    let head = lines.next().unwrap_or_default();
    if !head.contains("card_check") {
        return Vec::new();
    }
    lines
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// The rules the whole-book Card cycle checks an owned scope with. The Cards/group
/// completion runs the same set, so the work it hands to the book cycle is exactly
/// the work that cycle will see (R216).
pub const DEFAULT_CARD_RULES: &str = "R2,R3,R4,R5,R7,R9,R12,R18,R19,R20,R21,R22,I1,I2,I3,I4,I7,L1,L2,E1,E2";

/// `zt-digest card`.
pub fn cli(argv: &[String]) -> Result<i32> {
    let params = ["Step", "Work", "Book", "Staging", "Groups", "PerJob", "Sample", "Seed", "Rules", "MaxCards", "Notes", "MaxJobs", "Job", "File", "Cards"];
    let a = Args::parse(&util::bind_positional(argv, &params)?, &params, &["NoOrphans", "Compact", "ModelReview"])?;
    let seed = a.int_or("Seed", 1)?;
    let p = Params {
        step: a.choice("Step", &["plan", "apply", "check", "report", "precheck"])?,
        work: a.required("Work")?,
        book: a.str("Book"),
        staging: a.str("Staging"),
        groups: a.str("Groups"),
        per_job: a.int_or("PerJob", 8)?,
        sample: a.float_or("Sample", 0.0)?,
        seed: i32::try_from(seed).with_context(|| format!("-Seed: `{seed}` is not an Int32"))?,
        rules: a.str_or("Rules", DEFAULT_CARD_RULES),
        max_cards: a.int_or("MaxCards", 0)?,
        no_orphans: a.flag("NoOrphans"),
        notes: a.str("Notes"),
        compact: a.flag("Compact"),
        max_jobs: a.int_or("MaxJobs", 0)?,
        job: a.str("Job"),
        file: a.str("File"),
        model_review: a.flag("ModelReview"),
        cards: a.str("Cards"),
    };
    let out_dir = join_path(&p.work, "out");
    // Precheck opens existing work; a complete multipart check also publishes its joined draft.
    let mut zt = None;
    if p.step != "precheck" {
        // R328 (§15.2): `plan` allocates the cycle's jobs and `apply` writes their Cards. Both stop
        // before their first file or Card when the book's Literature tree is locked by the owner;
        // `check`, `report` and `precheck` are read-only (R327) and read a locked tree normally.
        if p.step == "plan" || p.step == "apply" {
            let key = if a.has("Staging") {
                let staged_key = crate::lockcheck::key_from_staging(&p.staging);
                if staged_key.trim().is_empty() {
                    bail!("cannot verify Lock state: -Staging requires a manifest.json with a non-empty citation_key");
                }
                if p.book.is_empty() { staged_key } else { p.book.clone() }
            } else {
                p.book.clone()
            };
            let mut client = crate::zt::start()?;
            if !key.trim().is_empty()
                && let Some(refusal) = crate::prepare::preflight_book_lock(&mut client, "card", &p.step, &key, false)?
            {
                return crate::lockcheck::stop("card", &refusal);
            }
            zt = Some(client);
        }
        std::fs::create_dir_all(&p.work)?;
        std::fs::create_dir_all(&out_dir)?;
    }
    let state_file = join_path(&p.work, "state.json");
    let state = if Path::new(&state_file).exists() { read_json_file(&state_file)? } else { Value::Null };
    let mut compiler = Compiler { p, zt, state, state_file, out_dir, scripts: scripts_dir(), known: None, live_known: HashSet::new() };
    match compiler.p.step.as_str() {
        "plan" => compiler.step_plan()?,
        "apply" => compiler.step_apply()?,
        "check" => compiler.step_check()?,
        "report" => compiler.step_report()?,
        _ => compiler.step_precheck()?,
    }
    Ok(0)
}

/// R297: the record of a cycle run with no Idea sample (`-Sample 0`): it states the population
/// and that nothing was sampled, so `book-cards-finish` reads a sample record, never an empty
/// one (hart1995firms gaps, 2026-10-29: mode cards with `ideaSample: 0` was refused).
fn not_sampled(picked: &[Value], seed: i32) -> Value {
    let population = picked.iter().filter(|c| eq(&field(c, "category"), "idea")).count();
    json!({
        "fraction": 0.0, "seed": seed, "sampled": false,
        "population": population, "eligible": 0, "target": 0, "size": 0,
        "groups": 0, "covered": 0, "feasible": true, "source_flagged": [],
        "addresses": [], "spans": {}, "proves": "sample"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervening_case_only_edit_is_neither_applied_nor_safe_to_overwrite() {
        let old = planned_card(&json!({"title": "Estimate", "body": "$x$\r\nFirst line.\r\n", "card_id": "original"}));
        let draft = json!({"title": "Estimate", "body": "$x$\nFirst line."});
        let rewrite = json!({"title": "Estimate", "body": "$x$\nRevised line."});
        let mut now = json!({"title": "Estimate ", "body": "$x$\nFirst line.", "card_id": "original"});
        assert_eq!(edit_already_applied(&now, &old, &draft), Ok(true));
        assert_eq!(edit_already_applied(&now, &old, &rewrite), Ok(false));
        now["body"] = json!("$X$\nFirst line.");
        assert_eq!(edit_already_applied(&now, &old, &draft), Err("the Card changed since the plan"));
        assert_eq!(edit_already_applied(&now, &old, &rewrite), Err("the Card changed since the plan"));
        now["body"] = draft["body"].clone();
        now["title"] = json!("estimate");
        assert_eq!(edit_already_applied(&now, &old, &draft), Err("the Card changed since the plan"));
        now["title"] = draft["title"].clone();
        now["card_id"] = json!("replacement");
        assert_eq!(edit_already_applied(&now, &old, &draft), Err("the Card changed since the plan"));
    }

    fn edit_fixture(position: usize, body: &str) -> Value {
        let at = format!("K/{position}");
        guarded_card_edit("run", "fix-01", position, &at,
            &json!({"title":"Old","body":"Before.","type":"idea","card_id": at}),
            &json!({"title":"Edited title","body":body}),
        )
    }

    #[test]
    fn card_edit_chunks_respect_item_and_authored_byte_limits() {
        let mut edits: Vec<_> = (0..65).map(|i| edit_fixture(i, "Rewritten.")).collect();
        let title_bytes = "Edited title".len();
        edits.push(edit_fixture(65, &"a".repeat(MAX_BATCH_BYTES - title_bytes)));
        edits.push(edit_fixture(66, &"a".repeat(MAX_BATCH_BYTES)));
        edits.push(edit_fixture(67, "Another rewrite."));
        let chunks = card_edit_chunks(&edits);
        assert_eq!(chunks, vec![Ok(0..64), Ok(64..65), Ok(65..66), Err(66), Ok(67..68)]);
        for range in chunks.into_iter().flatten() {
            let bytes = edits[range.clone()].iter().map(|item| {
                item["arguments"]["title"].as_str().unwrap().len()
                    + item["arguments"]["body"].as_str().unwrap().len()
            }).sum::<usize>();
            assert!(range.len() <= MAX_BATCH_ITEMS && bytes <= MAX_BATCH_BYTES);
        }
    }

    #[test]
    fn card_edit_identity_is_stable_and_guarded_by_authored_facts() {
        let now = json!({"title":"Old","body":"Before.","text":"generated text","type":"idea","card_id":"card-1"});
        let entry = json!({"title":"New","body":"After."});
        let make = |card: &Value| guarded_card_edit("run", "fix-01", 0, "K/1", card, &entry);
        let first = make(&now);
        assert_eq!(first, make(&now));
        assert_eq!(first["arguments"]["base_fingerprint"], calls::authored_fingerprint(&now));
        assert!(first["arguments"].get("base").is_none());
        let mut changed = now;
        changed["text"] = json!("other generated text");
        assert_eq!(first, make(&changed));
        changed["body"] = json!("Concurrent authored change.");
        let second = make(&changed);
        assert_ne!(first["op_key"], second["op_key"]);
        assert_ne!(first["arguments"]["base_fingerprint"], second["arguments"]["base_fingerprint"]);
    }

    fn card_edit_success(item: &Value) -> Value {
        json!({"result":{"structuredContent":{"results":[{
            "op_key": item["op_key"], "client_ref": item["client_ref"], "replayed": false,
            "result": {
                "address": item["arguments"]["at"], "card_id": item["arguments"]["card_id"],
                "before_fingerprint": item["arguments"]["base_fingerprint"], "after_fingerprint": "a".repeat(64),
            },
        }]}}})
    }

    #[test]
    fn rejected_card_edit_is_isolated_and_siblings_keep_their_receipts() {
        let edits: Vec<_> = (1..=3).map(|i| edit_fixture(i, "Rewritten.")).collect();
        let mut sent = Vec::new();
        let result = apply_card_edit_chunk(&edits, |items| {
            sent.push(items.to_vec());
            if items.iter().any(|item| item["arguments"]["at"] == "K/2") {
                Ok(json!({"result":{"isError":true,"structuredContent":{
                    "error":"card_check", "message":"blocking fault",
                    "faults":["I3 missing source", "I2 (advisory)"],
                }}}))
            } else {
                Ok(card_edit_success(&items[0]))
            }
        }).unwrap();
        assert_eq!(sent, vec![edits.clone(), vec![edits[0].clone()], vec![edits[1].clone()], vec![edits[2].clone()]]);
        let addresses: Vec<_> = result.into_iter().map(|r| r.map(|receipt| receipt.address)).collect();
        assert_eq!(addresses, vec![Ok("K/1".into()), Err("card_check:\nI3 missing source".into()), Ok("K/3".into())]);
    }

    #[test]
    fn card_edit_conflict_without_an_item_index_keeps_other_cards() {
        let edits = vec![edit_fixture(1, "Rewritten."), edit_fixture(2, "Rewritten.")];
        let results = apply_card_edit_chunk(&edits, |items| {
            if items.iter().any(|item| item["arguments"]["at"] == "K/1") {
                Ok(json!({"result":{"isError":true,"structuredContent":{
                    "error":"stale authored base", "code":"write_conflict", "address":"K/1",
                }}}))
            } else {
                Ok(card_edit_success(&items[0]))
            }
        }).unwrap();
        assert_eq!(results[0].as_ref().unwrap_err(), "stale authored base");
        assert_eq!(results[1].as_ref().unwrap().address, "K/2");
    }

    #[test]
    fn card_edit_lock_or_lost_reply_stops_without_individual_resubmission() {
        let edits = vec![edit_fixture(1, "Rewritten."), edit_fixture(2, "Rewritten.")];
        let mut calls = 0;
        let locked = apply_card_edit_chunk(&edits, |_| {
            calls += 1;
            Ok(json!({"result":{"isError":true,"structuredContent":{"error":"card_locked","tree":"K"}}}))
        }).unwrap_err();
        assert_eq!(calls, 1);
        assert!(crate::lockcheck::stopped_refusal(&locked).is_some());
        let lost = apply_card_edit_chunk(&edits, |_| {
            calls += 1;
            bail!("transport closed")
        });
        assert!(lost.is_err());
        assert_eq!(calls, 2);
    }

    // ebrill2001modern-empirical (2026-11-09): the link check read the owned Cards of every group, and the 71
    // groups a settled adoption closed name Cards the reorganized tree moved; the check halted.
    #[test]
    fn the_closed_groups_of_a_settled_book_are_read_from_its_manifest() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("manifest.json"), r#"{"groups":[{"n":1},{"n":2,"closed":true},{"n":3,"closed":true}]}"#).unwrap();
        let closed = closed_groups(dir.path().to_str().unwrap());
        assert!(closed.contains(&2) && closed.contains(&3) && !closed.contains(&1), "{closed:?}");
        assert!(closed_groups(dir.path().join("none").to_str().unwrap()).is_empty());
    }

    #[test]
    fn an_extension_reviews_only_the_cards_under_its_own_anchors() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("manifest.json"), r#"{"extends":{"first_group":11},"groups":[{"n":11},{"n":12}]}"#).unwrap();
        let anchors = extension_anchors(dir.path().to_str().unwrap(), "K").unwrap();
        assert!(under_anchor("K/11", &anchors) && under_anchor("K/12|a|3", &anchors));
        assert!(!under_anchor("K/1|d", &anchors) && !under_anchor("K/110|a", &anchors) && !under_anchor("K/1", &anchors));
        std::fs::write(dir.path().join("manifest.json"), r#"{"groups":[{"n":1}]}"#).unwrap();
        assert!(extension_anchors(dir.path().to_str().unwrap(), "K").is_none(), "an ordinary run reviews the whole book");
    }

    #[test]
    fn a_cycle_without_a_sample_records_that_it_took_none() {
        let picked = vec![json!({"category":"idea"}), json!({"category":"model"}), json!({"category":"idea"})];
        let record = not_sampled(&picked, 7);
        assert_eq!(record["proves"], json!("sample"));
        assert_eq!(record["sampled"], json!(false));
        assert_eq!(record["fraction"], json!(0.0));
        assert_eq!(record["population"], json!(2));
        assert_eq!(record["size"], json!(0));
        assert_eq!(record["seed"], json!(7));
    }

    #[test]
    fn an_owned_manifest_names_only_the_books_own_cards() {
        // #190 backfill: grossman2002integration's pre-5.0 owned-g01.txt names the Topic Cards that
        // digest wrote (408/0); the card plan read them as required and refused an incomplete read.
        let path = unique_temp("owned-g01");
        util::write_text(&path, "Book2002/1\n408/0\n Book2002/1|a \n\nOther2001/2\nBook20021/1\n").unwrap();
        assert_eq!(owned_lines(&path, "Book2002").unwrap(), vec!["Book2002/1", "Book2002/1|a"]);
        assert_eq!(owned_lines(&path, "").unwrap().len(), 5, "no book named: every line stays");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_card_cycle_writes_only_literature_notes_and_anchors() {
        // #189 pilot: the cycle rewrote Event and Finding Cards as prose notes and dropped a
        // Finding's labelled fields (F1). Those Cards belong to their own layers.
        assert!(is_in("idea", WRITABLE) && is_in("anchor", WRITABLE));
        for category in ["event", "finding", "model", "term", "context"] {
            assert!(!is_in(category, WRITABLE), "{category} must not be writable by the card cycle");
        }
    }

    #[test]
    fn a_rewrite_may_write_a_terms_visible_word_plainly_but_never_lose_it() {
        // S26 (#169, design 14.5, US087): the finalization's Term-link round restores a dropped
        // macro, so a correction that writes the visible term plainly is no lost Link.
        let old = "均衡 [[均衡@K/3|a]] 决定价格。依赖 [[K/1]]，后者给出前提。";
        assert!(lost_links(old, "均衡决定价格。依赖 [[K/1]]，后者给出前提。").is_empty());
        // A relabelled use and a rewrite that drops the visible word still lose their Link.
        assert_eq!(
            lost_links("生产由 [[均衡@K/3|a]] 决定。", "生产由 [[生产函数@K/3|a]] 决定。"),
            vec!["均衡@K/3|a"]
        );
        assert_eq!(
            lost_links(old, "价格由供需决定。依赖 [[K/1]]，后者给出前提。"),
            vec!["均衡@K/3|a"]
        );
        // An ordinary Link is never excused by its address appearing in prose.
        assert_eq!(lost_links(old, "均衡决定价格。K/1 是一个地址。"), vec!["K/1"]);
    }

    #[test]
    fn a_refused_card_check_hands_its_fault_lines_to_the_next_fix_job() {
        // S27 (#166, R0447): the archive's `card_check` refusal is content for the cycle's one
        // follow-up round. Each blocking line its refusal carried becomes one fault of that job,
        // not one opaque sentence a writer cannot act on.
        let reason = "zt: card_check:\nK/1 R3 分号把两句连在一起。\nK/1 R2 这一句太长。";
        assert_eq!(
            refused_faults(reason),
            vec!["K/1 R3 分号把两句连在一起。".to_string(), "K/1 R2 这一句太长。".to_string()]
        );
        // A refusal with no line, and every other refusal, stay the one sentence they always were.
        assert!(refused_faults("zt: card_check:").is_empty());
        assert!(refused_faults("zt: a conflict on `K/1`").is_empty());
        assert!(refused_faults("category model is not writable").is_empty());
    }

    #[test]
    fn book_links_skip_topic_and_connection_trees_outside_the_literature_catalogue() {
        let mut metadata = vec![json!({"address": "Book2020/1"}), json!({"address": "Book2020/1|a"})];
        let positions: BTreeMap<String, usize> =
            [("Book2020/1".to_string(), 0), ("Book2020/1|a".to_string(), 1)].into_iter().collect();
        let graph = json!({"links": [
            {"source": "3/1", "target": "Book2020/1", "broken": false},
            {"source": "Book2020/1|a", "target": "3/1", "broken": false, "kind": "rests-on"},
            {"source": "Book2020/1", "target": "~1", "broken": false},
            {"source": "Book2020/1", "target": "~1#4", "broken": false},
            {"source": "Book2020/1", "target": "Hart1995~1", "broken": false},
            {"source": "Book2020/1", "target": "Hart1995~1#4", "broken": false},
            {"source": "Hart1995~1#4", "target": "Book2020/1", "broken": false},
            {"source": "source-handle", "source_address": "Book2020/1|a",
             "target": "target-handle", "target_address": "Book2020/1", "broken": false, "kind": "rests-on"}
        ]});
        let aliases = attach_book_links(&mut metadata, &positions, &graph).unwrap();
        assert_eq!(aliases["target-handle"], "Book2020/1");
        assert_eq!(metadata[1]["links"], json!(["Book2020/1"]));
        assert_eq!(metadata[1]["kinds"], json!({"Book2020/1": "rests-on"}));
        assert_eq!(metadata[0]["links"], json!([]));
        // A Literature-tree source missing from the catalogue is still an incomplete read.
        let missing = json!({"links": [{"source": "Other2021/1", "target": "Book2020/1", "broken": false}]});
        let error = attach_book_links(&mut metadata, &positions, &missing).unwrap_err().to_string();
        assert_eq!(error, "incomplete book relationship source catalogue");
        let missing = json!({"links": [{"source": "Book2020/1", "target": "Other2021/1", "broken": false}]});
        let error = attach_book_links(&mut metadata, &positions, &missing).unwrap_err().to_string();
        assert_eq!(error, "incomplete book relationship target catalogue `Other2021/1`");
    }

    #[test]
    fn the_card_cycle_report_names_the_restatement_resolution_it_has() {
        let dir = std::env::temp_dir().join(format!("zt-restate-summary-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let staging = dir.to_string_lossy().into_owned();
        // No restatement review: null, never a clean measurement the cycle did not make.
        assert_eq!(restate_summary(&json!({"staging": staging})), Value::Null);
        assert_eq!(restate_summary(&json!({"staging": ""})), Value::Null);
        // A published resolution: its counts and completeness are reported.
        let resolution = json!({
            "evidence_id": "e-x", "judged_id": "j-x", "complete": true,
            "counts": {"recommended": 0, "resolved_by_rewrite": 2, "pending_existing_card_change": 1, "unverified": 0, "different": 3, "unresolved": 0},
        });
        std::fs::write(
            dir.join("restate-resolution.json"),
            serde_json::to_string(&resolution).unwrap(),
        )
        .unwrap();
        let summary = restate_summary(&json!({"staging": staging}));
        assert_eq!(summary["counts"]["resolved_by_rewrite"], json!(2));
        assert_eq!(summary["counts"]["pending_existing_card_change"], json!(1));
        assert_eq!(summary["complete"], json!(true));
        assert_eq!(summary["evidence_id"], json!("e-x"));
        // A resolution that cannot be read is reported as unread, not as zero.
        std::fs::write(dir.join("restate-resolution.json"), "{not json").unwrap();
        assert_eq!(restate_summary(&json!({"staging": staging}))["read"], json!(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // D1: an Idea Card that I6 finds near a Model part repeats it; one near another Idea Card does not count.
    #[test]
    fn an_idea_card_near_a_model_part_is_a_duplicate() {
        let cards = vec![
            json!({"address":"K/6|f","category":"idea"}),
            json!({"address":"K/6|a|a|13","category":"model","facet":"ω：三条渠道"}),
            json!({"address":"K/6|g","category":"idea"}),
            json!({"address":"K/6|h","category":"idea"}),
        ];
        let by: HashMap<String, usize> = cards.iter().enumerate().map(|(i, c)| (ci(&field(c, "address")), i)).collect();
        let mut faults: HashMap<String, Vec<(String, String)>> = HashMap::new();
        faults.insert(ci("K/6|f"), vec![("I6".into(), "(advisory) a title very similar to [[K/6|a|a|13]]".into())]);
        faults.insert(ci("K/6|g"), vec![("I6".into(), "(advisory) a title very similar to [[K/6|h]]".into())]);
        let audit = AuditView { faults, cards, by, orphan_check: json!({}), archive_revision: json!(1) };
        assert_eq!(super::model_part_duplicates(&audit), vec![("K/6|f".to_string(), "K/6|a|a|13".to_string())]);
    }

    #[test]
    fn a_card_the_cycle_cannot_write_is_not_resent() {
        // #191: the #189 pilot sent a Model-review job's Model Cards back in the fix round, and the
        // round only repeated `category model is not writable`. Such a Card stays refused and is
        // reported; a follow-up job is never written for it.
        let model_refusal = json!({"job": "fix-03", "reason": "category model is not writable"});
        let fault = vec![("R4".to_string(), "被动语态".to_string())];
        assert!(!Compiler::follows_up(&fault, &model_refusal, &Value::Null));
        // A refused rewrite the cycle can write is sent back with that refusal; a Card whose rewrite
        // the checker still faults is sent back; a clean `ok` Card is not.
        let zt_refusal = json!({"job": "fix-03", "reason": "zt: the Card changed since the plan"});
        assert!(Compiler::follows_up(&fault, &zt_refusal, &Value::Null));
        assert!(Compiler::follows_up(&fault, &Value::Null, &json!({"verdict": "fix"})));
        assert!(!Compiler::follows_up(&[], &Value::Null, &json!({"verdict": "ok"})));
        // A Card an `ok` or `merge` verdict recorded, but whose rewrite was refused, is still sent back.
        assert!(Compiler::follows_up(&[], &zt_refusal, &json!({"verdict": "ok"})));
    }

    #[test]
    fn whole_groups_fill_a_job_up_to_its_size() {
        assert_eq!(job_ranges(&[10, 12, 18, 1, 39, 2], 40), vec![0..3, 3..5, 5..6]);
        assert_eq!(job_ranges(&[], 40), Vec::<std::ops::Range<usize>>::new());
        // A group with no Card to review still has its fills: it joins the job it follows.
        assert_eq!(job_ranges(&[40, 0, 1], 40), vec![0..2, 2..3]);
    }

    #[test]
    fn a_job_answers_in_one_file_per_part_and_they_join_into_its_draft() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("fix-07.json").to_string_lossy().into_owned();
        assert!(part_file(&out, 2).ends_with("fix-07.p2.json"));
        let job = json!({"out": out, "parts": 2});
        std::fs::write(part_file(&out, 1), r#"{"cards":[{"address":"K/1|a","verdict":"ok"}],"skips":[{"unit":"sections/s01.md:3","reason":"版式"}]}"#).unwrap();
        let missing = join_parts(&job).unwrap_err().message();
        assert!(missing.contains("part 2"), "{missing}");
        assert!(!Path::new(&out).exists());
        std::fs::write(part_file(&out, 2), r#"{"cards":[{"address":"K/1|b","verdict":"ok"}],"links":[{"to":"K/1|b"}]}"#).unwrap();
        let joined = join_parts(&job).unwrap().unwrap();
        let draft = joined.draft;
        assert_eq!(draft["cards"].as_array().unwrap().len(), 2);
        assert_eq!(draft["skips"].as_array().unwrap().len(), 1);
        assert_eq!(draft["links"].as_array().unwrap().len(), 1);
        // A job that has no parts writes its draft itself.
        assert!(join_parts(&json!({"out": "x.json", "parts": 1})).unwrap().is_none());
    }

    fn multipart_fixture(work: &Path) -> (Compiler, String) {
        let out = work.join("fix-01.json").display().to_string();
        let work = work.display().to_string();
        let compiler = Compiler {
            p: Params { job: "fix-01".into(), work: work.clone(), ..Params::default() },
            state: json!({"jobs":{"fix-01":{"out":out,"kind":"fix","parts":2,"applied":false}},
                "refused":{}, "adds":[], "skips":[], "orphan_links":[]}),
            state_file: join_path(&work, "state.json"),
            out_dir: work,
            zt: None,
            scripts: String::new(),
            known: None,
            live_known: HashSet::new(),
        };
        (compiler, out)
    }

    #[test]
    fn missing_or_corrupt_parts_cannot_apply_a_stale_joined_output() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, out) = multipart_fixture(dir.path());
        let stale = r#"{"cards":[]}"#;
        std::fs::write(&out, stale).unwrap();
        std::fs::write(part_file(&out, 1), b"{}").unwrap();
        compiler.step_apply().unwrap();
        assert_eq!(compiler.state["jobs"]["fix-01"]["applied"], false);
        assert!(compiler.state["refused"]["job:fix-01"].is_null());
        assert_eq!(std::fs::read_to_string(&out).unwrap(), stale);
        for corrupt in ["{", "[]", r#"{"cards":42}"#] {
            std::fs::write(part_file(&out, 2), corrupt).unwrap();
            compiler.step_apply().unwrap();
            assert_eq!(compiler.state["jobs"]["fix-01"]["applied"], false);
            assert!(compiler.state["refused"]["job:fix-01"]["reason"].as_str().unwrap().contains("fix-01.p2.json"));
            assert_eq!(std::fs::read_to_string(&out).unwrap(), stale);
        }
        assert!(compiler.zt.is_none());
    }

    #[test]
    fn part_hashes_are_persisted_before_publication_and_pin_refused_retries() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, out) = multipart_fixture(dir.path());
        let part_one = b"\xef\xbb\xbf{\"cards\":[]}";
        let part_two = b"{}\n";
        std::fs::write(part_file(&out, 1), part_one).unwrap();
        std::fs::write(part_file(&out, 2), part_two).unwrap();
        std::fs::create_dir(&out).unwrap();
        assert!(compiler.step_apply().is_err(), "a directory cannot receive the joined draft");
        let saved = read_json_file(&compiler.state_file).unwrap();
        assert_eq!(saved["jobs"]["fix-01"]["part_hashes"], json!([
            crate::canon::sha256_hex(part_one), crate::canon::sha256_hex(part_two),
        ]));
        assert_eq!(saved["jobs"]["fix-01"]["applied"], false);
        std::fs::remove_dir(&out).unwrap();
        compiler.step_apply().unwrap();
        assert_eq!(compiler.state["jobs"]["fix-01"]["applied"], true);
        compiler.state["refused"]["K/1|a"] = json!({"job":"fix-01", "reason":"zt: refused"});
        let bound = compiler.state["jobs"]["fix-01"]["part_hashes"].clone();
        let joined = std::fs::read(&out).unwrap();
        for contents in [Some("{} "), None, Some("{")] {
            let path = part_file(&out, 2);
            match contents {
                Some(text) => std::fs::write(&path, text).unwrap(),
                None => std::fs::remove_file(&path).unwrap(),
            }
            compiler.step_apply().unwrap();
            assert_eq!(compiler.state["jobs"]["fix-01"]["part_hashes"], bound);
            assert!(compiler.state["refused"]["job:fix-01"]["reason"].is_string());
            assert_eq!(compiler.state["refused"]["K/1|a"]["reason"], "zt: refused");
            assert_eq!(std::fs::read(&out).unwrap(), joined);
        }
        assert!(compiler.zt.is_none());
    }

    #[test]
    fn refused_retry_selects_only_the_refused_card_or_sibling_operation() {
        let draft = json!({
            "cards":[{"address":"K/1|a"},{"address":"K/1|b"}],
            "adds":[{"span":"sections/s01.md:1"},{"span":"sections/s01.md:2"}],
            "skips":[{"unit":"sections/s01.md:3"},{"unit":"sections/s01.md:4"}],
            "links":[{"to":"K/1|a","from":"K/1|b"},{"to":"K/1|b","from":"K/1|a"}],
            "none":[{"orphan":"K/1|c"}]
        });
        let refused = HashSet::from(["K/1|a".into()]);
        let mut retry = draft.clone();
        retain_refused_siblings(&mut retry, &refused);
        let edits: Vec<_> = ps_array(&retry["cards"]).iter().map(|card| field(card, "address"))
            .filter(|at| retry_allows(Some(&refused), at)).collect();
        assert_eq!(edits, ["K/1|a"]);
        for list in ["adds", "skips", "links", "none"] {
            assert_eq!(retry[list], json!([]), "{list}");
        }
        let refused = HashSet::from(["add:sections/s01.md:2".into(), "skip:sections/s01.md:4".into(), "K/1|a<-K/1|b".into()]);
        let mut retry = draft.clone();
        retain_refused_siblings(&mut retry, &refused);
        assert_eq!(retry["adds"], json!([draft["adds"][1]]));
        assert_eq!(retry["skips"], json!([draft["skips"][1]]));
        assert_eq!(retry["links"], json!([draft["links"][0]]));
        assert_eq!(retry["none"], json!([]));
        assert_eq!(retry["cards"], draft["cards"], "original positions supply guarded edit keys");
    }

    #[test]
    fn multipart_file_precheck_is_part_only_with_missing_siblings() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, out) = multipart_fixture(dir.path());
        compiler.state["jobs"]["fix-01"]["cards"] = json!(["K/1|a", "K/1|b"]);
        compiler.p.file = part_file(&out, 1);
        std::fs::write(&compiler.p.file, r#"{"cards":[{"address":"K/1|a","verdict":"ok"}]}"#).unwrap();
        let part = compiler.precheck_lines().unwrap();
        assert!(part[0].contains("part-only"));
        assert_eq!(part.last().unwrap(), "part_faults: 0");
        assert!(!Path::new(&out).exists());
        compiler.p.file.clear();
        let full = compiler.precheck_lines().unwrap();
        assert!(full[0].contains("part 2"));
        assert_eq!(full.last().unwrap(), "faults: 1");
        compiler.state["jobs"]["fix-01"]["cards"] = json!(["K/1|a"]);
        compiler.state["jobs"]["fix-01"]["parts"] = json!(1);
        compiler.p.file = part_file(&out, 1);
        let single = compiler.precheck_lines().unwrap();
        assert_eq!(single, ["faults: 0"]);
    }

    #[test]
    fn a_group_over_the_job_size_stays_whole_and_alone() {
        assert_eq!(job_ranges(&[42, 3, 41], 40), vec![0..1, 1..2, 2..3]);
    }

    #[test]
    fn a_job_reads_the_line_ranges_of_a_logged_span() {
        assert_eq!(ranged_only(r"\\?\D:\z\sections\s52.md; sections/s52.md:3-3"), "sections/s52.md:3-3");
        assert_eq!(ranged_only(r"\\?\D:\z\sections\s52.md"), "sections/s52.md");
        assert_eq!(ranged_only("sections/s05.md:3,7-11"), "sections/s05.md:3,7-11");
    }

    #[test]
    fn a_group_job_answers_for_its_own_orphans() {
        // #191: one group job carries the group's Cards and its orphan Links; the orphan half answers
        // only for the listed orphans, never for every Card of the draft.
        let both = json!({"kind": "fix", "cards": ["K/1|a", "K/1|b"], "orphans": ["K/1|b"], "candidates": {"K/1|b": ["K/1|a"]}});
        assert_eq!(Compiler::orphan_cards(&both), vec!["K/1|b".to_string()]);
        // An orphan-only job names its Cards as the orphans.
        let orphans = json!({"kind": "orphans", "cards": ["K/1|c"]});
        assert_eq!(Compiler::orphan_cards(&orphans), vec!["K/1|c".to_string()]);
        // A plain fix job has no orphan half.
        let fix = json!({"kind": "fix", "cards": ["K/1|a"]});
        assert!(fix["candidates"].is_null());
    }

    #[test]
    fn a_card_in_a_job_file() {
        let card = json!({ "address": "0/2", "category": "idea", "parent": "0/1", "title": "标题", "body": "正文。\n\n来源 " });
        let text = format_card(&card, &[("R4".into(), "passive".into())], "父卡标题", "", "", "");
        let expected = [
            "## 卡片 `0/2`（idea）", "", "- 父卡：`0/1` 父卡标题", "- 问题：", "  - R4 passive", "", "### 标题", "", "标题", "", "### 正文", "",
            "````markdown", "正文。\n\n来源", "````", "", "",
        ]
        .join(NL);
        assert_eq!(text, expected);
        assert!(format_card(&card, &[], "", "", "", "").contains("对照原文核实"));
        // #187: the task file gives the Card's recorded span and the text of those lines.
        let with_source = format_card(&card, &[], "", "", "sections/s05.md:3-4", "第一行。\n第二行。");
        assert!(with_source.contains("- 记录来源行：`sections/s05.md:3-4`"));
        assert!(with_source.contains("### 原文行"));
        assert!(with_source.contains("第一行。\n第二行。"));
        // goldsmithpinkham2020bartik (2026-11-12): the writer never sees the Bridge's paragraphs.
        let bridged = json!({ "address": "0/3", "category": "idea", "parent": "", "title": "T", "body": "正文。\n\n跨书关联：对应 [[o/1]]：一句。" });
        let shown = format_card(&bridged, &[], "", "", "", "");
        assert!(shown.contains("正文。") && !shown.contains("跨书关联") && !shown.contains("o/1"), "{shown}");
    }

    #[test]
    fn a_fill_is_filed_under_the_note_covering_the_unit_before_the_gap() {
        let unit = |start: usize, end: usize, covering: Option<&str>| coverage::UnitReport {
            start,
            end,
            text: format!("第 {start} 段的正文内容，长度超过二十个字，是一个段落单元。"),
            covered_by: covering.map(|a| vec![a.to_string()]).unwrap_or_default(),
            skip: None,
        };
        let units = vec![
            unit(1, 2, Some("K/1|a")),
            unit(3, 4, None),
            unit(5, 6, None),
            unit(7, 8, Some("K/1|b")),
            unit(9, 10, None),
        ];
        let fills = fills_of("s01.md", &units, "K/1", &|a| a.starts_with("K/1|"));
        let got: Vec<(String, String)> = fills.iter().map(|f| (f.unit(), f.parent.clone())).collect();
        assert_eq!(
            got,
            vec![
                ("s01.md:3-4".to_string(), "K/1|a".to_string()),
                ("s01.md:5-6".to_string(), "K/1|a".to_string()),
                ("s01.md:9-10".to_string(), "K/1|b".to_string()),
            ]
        );
    }

    #[test]
    fn a_fill_with_no_note_before_it_is_filed_under_the_anchor() {
        let unit = |start: usize, end: usize, covering: Option<&str>| coverage::UnitReport {
            start,
            end,
            text: format!("第 {start} 段的正文内容，长度超过二十个字，是一个段落单元。"),
            covered_by: covering.map(|a| vec![a.to_string()]).unwrap_or_default(),
            skip: None,
        };
        // The first unit is already uncovered, and the only covering Card is another book's.
        let units = vec![unit(1, 2, None), unit(3, 4, Some("Other/3|a"))];
        let fills = fills_of("s01.md", &units, "K/1", &|a| a == "Other/3|a");
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].parent, "K/1");
        // A skip resolves its unit: it is no fill target.
        let mut skipped = unit(1, 2, None);
        skipped.skip = Some(("致谢".to_string(), String::new()));
        assert!(fills_of("s01.md", &[skipped], "K/1", &|_| false).is_empty());
    }

    #[test]
    fn a_card_belongs_to_the_group_of_its_address() {
        assert_eq!(group_of("K", "K/5|a|b"), Some(5));
        assert_eq!(group_of("K", "K/12"), Some(12));
        assert_eq!(group_of("K", "K"), None);
        assert_eq!(group_of("K", "Other/5|a"), None);
    }

    #[test]
    fn a_fill_span_must_name_its_lines_and_a_section_of_the_group() {
        let sections = vec!["s05.md".to_string(), "s06.md".to_string()];
        assert_eq!(span_fault("sections/s05.md:120-128", &sections), None);
        // A span that names only a file covers nothing: the coverage check would report C2.
        assert_eq!(
            span_fault("sections/s05.md", &sections),
            Some("`sections/s05.md` names only a file: write a line range".to_string())
        );
        assert_eq!(
            span_fault("sections/s09.md:1-2", &sections),
            Some("`sections/s09.md:1-2` names a section outside this group".to_string())
        );
        // One unusable span in a list is enough to refuse the entry.
        assert!(span_fault("sections/s05.md:1-2, sections/s07.md:3-4", &sections).is_some());
    }
    #[test]
    fn frozen_known_addresses_reuses_membership_and_refuses_tampered_precheck() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, _) = multipart_fixture(dir.path());
        let shared = dir.path().join("_shared");
        let addresses = || ["Book/1".to_owned(), "Other/2".to_owned()];
        let first = freeze_known_addresses(&shared, "box", 42, addresses()).unwrap();
        let second = freeze_known_addresses(&shared, "box", 43, addresses().into_iter().rev()).unwrap();
        assert_eq!(first["path"], second["path"]);
        assert_eq!(first["sha256"], second["sha256"]);
        assert_eq!(second["observed_revision"], 43);
        assert_eq!(second["count"], 2);
        assert_eq!(std::fs::read_dir(&shared).unwrap()
            .filter(|entry| entry.as_ref().unwrap().path().extension().is_some_and(|ext| ext == "txt")).count(), 1);
        compiler.state["known_addresses"] = first.clone();
        assert_eq!(compiler.known().unwrap(), &HashSet::from(addresses()));
        compiler.known = None;
        let before = dir.path().join("before");
        std::fs::create_dir(&before).unwrap();
        std::fs::write(before.join("audit-addresses.txt"), "Book/1\nOther/2").unwrap();
        let path = first["path"].as_str().unwrap();
        for bytes in ["Book/1\n", "Book/1\nOther/3\n"] {
            std::fs::write(path, bytes).unwrap();
            let error = compiler.precheck_lines().unwrap_err();
            assert!(error.to_string().contains("SHA-256 mismatch"), "{error}");
        }
        assert!(freeze_known_addresses(&shared, "box", 44, addresses()).is_err());
        compiler.state.as_object_mut().unwrap().remove("known_addresses");
        assert_eq!(compiler.known().unwrap(), &HashSet::from(addresses()));
    }

    #[test]
    fn known_addresses_revision_pointer_reuses_only_verified_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("_shared");
        let load = || Ok(vec!["Book/1".to_owned()]);
        let first = known_addresses_for_revision(&shared, "box", 42, load).unwrap();
        let reused = known_addresses_for_revision(&shared, "box", 42, || panic!("same revision must not rescan")).unwrap();
        assert_eq!(reused, first);
        let next = known_addresses_for_revision(&shared, "box", 43, load).unwrap();
        assert_eq!(next["path"], first["path"]);
        assert_eq!(next["observed_revision"], 43);

        let pointer = known_addresses_revision_path(&shared, "box", 42).unwrap();
        util::write_atomic(&pointer, &json!({"evidence":next}).to_string()).unwrap();
        let refuse = || assert!(known_addresses_for_revision(&shared, "box", 42,
            || panic!("corrupt evidence must not be regenerated")).is_err());
        refuse();
        for bad in ["not JSON", "{}"] {
            std::fs::write(&pointer, bad).unwrap();
            refuse();
        }
        util::write_atomic(&pointer, &json!({"evidence":first}).to_string()).unwrap();
        let path = first["path"].as_str().unwrap();
        std::fs::write(path, "truncated").unwrap();
        refuse();
        std::fs::remove_file(path).unwrap();
        refuse();
    }

    #[test]
    fn precheck_is_frozen_and_live_rewrites_resolve_new_agent_literature_targets() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, out) = multipart_fixture(dir.path());
        compiler.state["known_addresses"] = freeze_known_addresses(
            &dir.path().join("_shared"), "box", 42, ["Book/1|a".to_owned()],
        ).unwrap();
        let old = json!({"title":"Claim","body":"Original claim.","category":"idea"});
        let rewrite = json!({"address":"Book/1|a","verdict":"fix","title":"Claim","body":"See [[NewBook/1|a]]."});
        compiler.state["jobs"]["fix-01"]["cards"] = json!(["Book/1|a"]);
        compiler.state["plan"] = json!({"Book/1|a":old});
        compiler.p.file = part_file(&out, 1);
        util::write_text(&compiler.p.file, &json!({"cards":[rewrite]}).to_string()).unwrap();
        let frozen_fault = "Links to Cards that do not exist: [[NewBook/1|a]]";
        let offline = compiler.precheck_lines().unwrap();
        assert!(offline.iter().any(|line| line.contains(frozen_fault)));
        assert!(compiler.zt.is_none());

        let targets = ["NewBook/1|a", "NewBook/1|b", "Human/1", "7/1", "~3#1", "Gone/1"];
        let ineligible = compiler.unknown_link_targets_with(targets.map(str::to_owned).to_vec(), true, |_, missing| {
            assert_eq!(missing, targets.map(str::to_owned).as_slice());
            Ok([
                ("NewBook/1|a", json!({"workspace":"agent","home_role":"literature","tree":"NewBook"})),
                ("NewBook/1|b", json!({"workspace":"agent","tree":"NewBook"})),
                ("Human/1", json!({"workspace":"human","home_role":"literature","tree":"Human"})),
                ("7/1", json!({"workspace":"agent","tree":"7"})),
                ("~3#1", json!({"workspace":"agent","home_role":"connection","tree":"~3"})),
            ].into_iter().map(|(at, card)| (at.to_owned(), card)).collect())
        }).unwrap();
        assert_eq!(ineligible, ["Human/1", "7/1", "~3#1", "Gone/1"]);
        assert_eq!(compiler.test_rewrite(&old, &rewrite, true, Compiler::read_live_link_targets).unwrap(), None);
        assert!(compiler.zt.is_none(), "the second validation should reuse the resolved target");
        assert_eq!(compiler.test_rewrite(&old, &rewrite, false, Compiler::read_live_link_targets).unwrap().as_deref(), Some(frozen_fault));
        compiler.state.as_object_mut().unwrap().remove("known_addresses");
        assert_eq!(compiler.test_rewrite(&old, &rewrite, true, Compiler::read_live_link_targets).unwrap().as_deref(), Some(frozen_fault));
    }

    #[test]
    fn live_rewrite_rejects_a_frozen_target_recreated_as_human() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, _) = multipart_fixture(dir.path());
        let target = "Peer/2|a";
        compiler.state["known_addresses"] = freeze_known_addresses(
            &dir.path().join("_shared"), "box", 42, [target.to_owned()],
        ).unwrap();
        let old = json!({"title":"Claim","body":"See [[Existing/1|a]]."});
        let rewrite = json!({"title":"Revised claim","body":format!("See [[Existing/1|a]] and [[{target}]].")});
        assert!(compiler.test_rewrite(&old, &rewrite, false, |_, _| panic!("precheck must stay offline"))
            .unwrap().is_none());

        let fetch_human = |_: &mut Compiler, missing: &[String]| -> Result<Vec<(String, Value)>> {
            assert_eq!(missing, &[target.to_owned()]);
            Ok(vec![(target.to_owned(), json!({
                "card_id":"recreated","address":target,"workspace":"human","home_role":"literature","tree":"Peer"
            }))])
        };
        let reason = format!("Links to Cards that do not exist: [[{target}]]");
        assert_eq!(compiler.test_rewrite(&old, &rewrite, true, fetch_human).unwrap().as_deref(), Some(reason.as_str()));
        assert!(!compiler.live_known.contains(target));

        let old = json!({"title":"Claim","body":format!("See [[{target}]].")});
        let mut split = old.clone();
        split["verdict"] = json!("split");
        split["split"] = json!([{"title":"New split","body":old["body"]}]);
        assert_eq!(compiler.test_rewrite(&old, &split, true, fetch_human).unwrap().as_deref(), Some(reason.as_str()));
    }

    #[test]
    fn fill_add_precheck_uses_frozen_links_and_live_apply_checks_eligibility() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, out) = multipart_fixture(dir.path());
        compiler.state["known_addresses"] = freeze_known_addresses(
            &dir.path().join("_shared"), "box", 42, ["Book/1".to_owned()],
        ).unwrap();
        compiler.state["book"] = json!("Book");
        compiler.state["staging_groups"] = json!([{"n":1,"anchor":"Book/1","sections":["s01.md"]}]);
        compiler.state["jobs"]["fix-01"]["groups"] = json!([1]);
        let additions = [
            ("sections/s01.md:1-2", "NewBook/1|a"),
            ("sections/s01.md:3-4", "Human/1"),
            ("sections/s01.md:5-6", "Gone/1"),
        ].map(|(span, target)| json!({"title":"Fill claim","span":span,"body":format!("See [[{target}]].")}));
        compiler.p.file = part_file(&out, 1);
        util::write_text(&compiler.p.file, &json!({"cards":[],"adds":additions}).to_string()).unwrap();
        let faults = compiler.precheck_lines().unwrap();
        for (span, target) in [
            ("sections/s01.md:1-2", "NewBook/1|a"),
            ("sections/s01.md:3-4", "Human/1"),
            ("sections/s01.md:5-6", "Gone/1"),
        ] {
            assert!(faults.iter().any(|line| line == &format!("{span} refuse Links to Cards that do not exist: [[{target}]]")));
        }
        assert!(compiler.zt.is_none());

        let job = compiler.state["jobs"]["fix-01"].clone();
        let fetch = |_: &mut Compiler, missing: &[String]| -> Result<Vec<(String, Value)>> {
            assert_eq!(missing.len(), 1);
            let target = &missing[0];
            let card = match target.as_str() {
                "NewBook/1|a" => json!({"workspace":"agent","home_role":"literature","tree":"NewBook"}),
                "Human/1" => json!({"workspace":"human","home_role":"literature","tree":"Human"}),
                "Gone/1" => return Ok(Vec::new()),
                _ => panic!("unexpected lookup for {target}"),
            };
            Ok(vec![(target.clone(), card)])
        };
        let span = field(&additions[0], "span");
        let approved = compiler.prepare_fill_call(&job, &additions[0], &span, fetch)
            .unwrap().unwrap();
        assert_eq!(approved["tool"], "create_successor");
        assert_eq!(approved["arguments"]["at"], "Book/1");
        assert_eq!(approved["arguments"]["body"], additions[0]["body"]);
        for (addition, target) in additions[1..].iter().zip(["Human/1", "Gone/1"]) {
            let span = field(addition, "span");
            let reason = compiler.prepare_fill_call(&job, addition, &span, fetch).unwrap().unwrap_err();
            assert_eq!(reason, format!("Links to Cards that do not exist: [[{target}]]"));
        }
    }

    #[test]
    fn scoped_card_audit_matches_legacy_inbound_and_orphan_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, _) = multipart_fixture(dir.path());
        let mut view = json!({
            "complete":true,"tree":"Book","archive_identity":{"id":"box","path":"box"},"archive_revision":42,
            "members":[
                {"address":"Book/1|a","workspace":"agent","tree":"Book","kind":"regular","type":"idea","title":"Linked idea","body":"正文"},
                {"address":"Book/1|b","workspace":"agent","tree":"Book","kind":"regular","type":"idea","title":"Orphan idea","body":"正文"}
            ],
            "declared_members":[],
            "incoming_sources":[
                {"address":"Other/2|a","tree":"Other","kind":"regular","type":"idea","workspace":"human",
                    "targets":["Book/1|a"],"kinds":{}},
                {"address":"Other/1|a","tree":"Other","kind":"regular","type":"idea","workspace":"agent",
                    "targets":["Book/1|a","Book/1|a"],"kinds":{"~1#2":"rests-on"}},
                {"address":"1/1","tree":"1","kind":"regular","type":"idea","workspace":"agent",
                    "targets":["Book/1|b"],"kinds":{"Book/1|b":"rests-on"}},
                {"address":"Book~1#1","tree":"Book~1","kind":"regular","type":"idea","workspace":"agent",
                    "targets":["Book/1|b"],"kinds":{}}
            ],
            "parent_context":[{"address":"Book/1","tree":"Book","workspace":"agent","title":"Parent title"}],
            "term_table":null,
            "link_aliases":{"~1#2":"Book/1|a"},
            "classification_facts":{"literature_trees":["Book","Other","Unrelated"],"anchors":{"Book":1,"Other":2,"Unrelated":500}}
        });
        for card in view["members"].as_array_mut().unwrap() {
            card["parent_address"] = json!("Book/1");
        }
        let scoped = decode_scoped_card_inputs("Book", false, &BTreeSet::new(), view).unwrap();
        let mut legacy_sources = vec![
            json!({"address":"Other/1|a","tree":"Other","kind":"regular","type":"idea","workspace":"agent"}),
            json!({"address":"Other/2|a","tree":"Other","kind":"regular","type":"idea","workspace":"human"}),
            scoped.rows["Book/1|a"].clone(), scoped.rows["Book/1|b"].clone(),
        ];
        let positions = legacy_sources.iter().enumerate().map(|(i, card)| (field(card, "address"), i)).collect();
        let aliases = attach_book_links(&mut legacy_sources, &positions, &json!({"links":[
            {"source":"Other/1|a","target":"~1#2","target_address":"Book/1|a","kind":"rests-on","broken":false},
            {"source":"Other/1|a","target":"Book/1|a","kind":"rests-on","broken":false},
            {"source":"Other/2|a","target":"Book/1|a","broken":false},
            {"source":"1/1","target":"Book/1|b","broken":false},
            {"source":"Book~1#1","target":"Book/1|b","broken":false}
        ]})).unwrap();
        let legacy = CardAuditInputs {
            revision: scoped.revision, identity: scoped.identity.clone(), addresses: scoped.addresses.clone(),
            rows: scoped.rows.clone(), term: None, sources: legacy_sources, aliases,
            literature: scoped.literature.clone(), anchors: scoped.anchors.clone(), legacy_known: Some(vec![]),
        };
        let after = dir.path().join("after");
        let result = compiler.write_card_audit(after.to_str().unwrap(), "Book", false, scoped).unwrap();
        let baseline = compiler.write_card_audit(after.to_str().unwrap(), "Book", false, legacy).unwrap();
        assert_eq!(result.orphan_check, baseline.orphan_check);
        assert_eq!(result.orphan_check["list"], json!(["Book/1|b"]));
        assert_eq!(result.card("Book/1|a").unwrap()["category"], "idea");
        assert_eq!(result.card("Book/1|a").unwrap()["inbound"], json!(["Other/1|a","Other/2|a"]));
        assert_eq!(result.card("Book/1|a").unwrap()["inbound_kinded"], 1);
        assert_eq!(result.card("Book/1").unwrap()["category"], "context");
        assert_eq!(result.card("Book/1").unwrap()["title"], "Parent title");
        assert!(!after.join("audit-addresses.txt").exists());
    }

    #[test]
    fn scoped_group_audit_checks_declarations_and_suppresses_orphan_work() {
        let dir = tempfile::tempdir().unwrap();
        let (mut compiler, _) = multipart_fixture(dir.path());
        compiler.state["staging"] = json!(dir.path());
        compiler.state["book"] = json!("Book");
        compiler.state["groups"] = json!("1,2");
        util::write_text(dir.path().join("manifest.json"), r#"{"groups":[{"n":2,"closed":true}]}"#).unwrap();
        util::write_text(dir.path().join("owned-g01.txt"), "Book/1|a\n").unwrap();
        util::write_text(dir.path().join("owned-g02.txt"), "Book/2|formerly-owned\n").unwrap();
        let declared = compiler.declared_card_addresses(true).unwrap();
        assert_eq!(declared, BTreeSet::from(["Book/1".to_owned(), "Book/1|a".to_owned()]));
        assert_eq!(compiler.declared_card_addresses(false).unwrap(), BTreeSet::from(["Book/1|a".to_owned()]));
        let view = json!({
            "complete":true,"tree":"Book","archive_identity":{"id":"box","path":"box"},"archive_revision":42,
            "members":[
                {"address":"Book/1","workspace":"agent","tree":"Book","kind":"regular","type":"idea","title":"Anchor","parent_address":"Book"},
                {"address":"Book/1|a","workspace":"agent","tree":"Book","kind":"regular","type":"idea","title":"Claim","parent_address":"Book/1"}
            ],
            "declared_members":[
                {"address":"Book/1","canonical":"Book/1","workspace":"agent","tree":"Book","exists":true},
                {"address":"Book/1|a","canonical":"Book/1|a","workspace":"agent","tree":"Book","exists":true}
            ],
            "incoming_sources":[],
            "parent_context":[{"address":"Book","tree":"Book","workspace":"agent","title":"Book title"}],
            "term_table":{"address":"Book/2|a","tree":"Book","workspace":"agent","title":"术语表","type":"term","body":"术语表。"},
            "link_aliases":{},
            "classification_facts":{"literature_trees":["Book","Other"],"anchors":{"Book":2,"Other":1}}
        });
        let inputs = decode_scoped_card_inputs("Book", true, &declared, view.clone()).unwrap();
        assert_eq!(inputs.term.as_deref(), Some("Book/2|a"));
        let after = dir.path().join("after");
        let result = compiler.write_card_audit(after.to_str().unwrap(), "Book", true, inputs).unwrap();
        assert_eq!(result.orphan_check["status"], "not_run");
        assert_eq!(result.card("Book/1").unwrap()["category"], "anchor");
        assert!(result.card("Book/1").unwrap().get("inbound").is_none());
        assert_eq!(result.card("Book").unwrap()["title"], "Book title");
        assert_eq!(result.card("Book/2|a").unwrap()["category"], "context");
        for (field, value, expected) in [
            ("workspace", "human", "read-only human Card"),
            ("tree", "Other", "another Literature tree"),
        ] {
            let mut invalid = view.clone();
            invalid["declared_members"][1][field] = json!(value);
            let error = decode_scoped_card_inputs("Book", true, &declared, invalid).err().unwrap();
            assert!(error.to_string().contains(expected), "{error}");
        }
    }

    #[test]
    fn scoped_card_audit_falls_back_only_for_an_unknown_audit_tool() {
        assert!(unknown_card_audit_tool(&anyhow::anyhow!("zt: unknown tool `book_card_audit_inputs`")));
        assert!(unknown_card_audit_tool(&anyhow::anyhow!("zt: unknown tool")));
        assert!(!unknown_card_audit_tool(&anyhow::anyhow!("zt: unknown tool `get_cards`")));
        assert!(!unknown_card_audit_tool(&anyhow::anyhow!("zt: read_limit")));
        assert!(!unknown_card_audit_tool(&anyhow::anyhow!("zt: tree `Book` does not exist")));
    }
}

