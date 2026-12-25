//! `zt-digest audit`: the port of `scripts/book-digest/digest-audit.ps1`.
//!
//! Audit the Cards of a digested book (-CitationKey), or of every book in the agent Workspace.
//! Read-only: only zt read calls. It writes audit.json, audit.md, audit-faults.txt,
//! audit-addresses.txt, and audit-cards.json in -Out, prints three progress lines, and prints
//! one compact JSON summary line last. `card` runs it in-process (`run`).

pub mod book_of;
mod markdown;
mod measures;
mod terms;


use crate::args::Args;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use crate::ps::{self, key as ci, culture_cmp, group_by, ps_array, ps_count, eq, is_in, ps_int, ps_items, ps_sort, ps_sort_unique, field, s, truthy};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::Instant;
use zt_check::mcp::{reply_error, reply_text};
use zt_check::{core::Limits, text::TitleContext};

#[derive(Clone, Debug, Eq, PartialEq)]
struct GlobalAuditKey {
    archive_identity: Value,
    archive_revision: u64,
    check_contract: Value,
    scope_mode: String,
}

#[derive(Default)]
struct GlobalAuditSnapshot {
    all_trees: Vec<Value>,
    base_rows: Vec<Value>,
    positions: HashMap<String, usize>,
    workspace: WorkspaceProjection,
    register: Value,
    hubs: Value,
    hub_reports: Vec<Value>,
    broken: Vec<Value>,
}

thread_local! {
    static GLOBAL_AUDIT_SNAPSHOT: RefCell<Option<(GlobalAuditKey, Arc<GlobalAuditSnapshot>)>> = const { RefCell::new(None) };
}

fn global_snapshot(key: &GlobalAuditKey) -> Option<Arc<GlobalAuditSnapshot>> {
    GLOBAL_AUDIT_SNAPSHOT.with(|slot| {
        slot.borrow().as_ref().filter(|(cached, _)| cached == key)
            .map(|(_, snapshot)| Arc::clone(snapshot))
    })
}

pub(crate) fn clear_global_snapshot() {
    GLOBAL_AUDIT_SNAPSHOT.with(|slot| drop(slot.borrow_mut().take()));
}

pub struct Params {
    pub citation_key: String,
    pub orphan_targets: String,
    pub out: String,
    pub max_sentences: i64,
    pub max_chars: i64,
    pub max_steps: i64,
    pub sample: i64,
    pub skip_models: bool,
    /// #94 S01: the seed of the reproducible annotation sample.
    pub sample_seed: i64,
    /// #94 S01: an earlier report folder or `audit.json`, the new-Card interval.
    pub baseline: String,
    /// #94 S01: a reviewed concept report's folder or `concept-review.json` (P2).
    pub concept_report: String,
    /// #94 S01: the accepted decision file beside a concept report.
    pub decisions: String,
    /// #94 S01: a run report's folder or `run-report.json` (Link jobs and exact usage, P4).
    pub run_report: String,
    /// #94 S01: the fixed manual task sheet (P9, P12/P13, P15).
    pub task_sheet: String,
}

/// One fault line of zt-check: `<address> <rule> <text>`.
#[derive(Clone)]
pub struct Fault {
    pub address: String,
    pub rule: String,
    pub line: String,
}

static FAULT_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\S+ [RIEL]\d+ ").unwrap());
/// The figure labels an image alt shows: `![图 2.C.1、2.C.2](artifact:…)` (the attach format) and a writer's
/// captioned alt `![图 1.1：增值税的传播](artifact:…)`. ebrill2001modern's 2|b showed 图 1.1 with a caption, and the
/// audit read the label as `1.1：增值税…` and reported 图 1.1 named but not shown.
fn alt_labels(body: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for m in SHOWN.captures_iter(body) {
        let alt = m[1].trim();
        let mut found = figure_labels(&format!("图{alt}"));
        if found.is_empty() {
            found.push(alt.to_string());
        }
        // The attach format writes 图 once and joins the later labels with 、.
        found.extend(alt.split('、').skip(1).map(|part| part.trim().to_string()).filter(|part| !part.is_empty()));
        for label in found {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    labels
}

static SHOWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[图\s?([^\]]+)\]\(artifact:").unwrap());
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[[^\]]*\]\([^)]*\)").unwrap());
static TERMS_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^术语表").unwrap());
static NOTATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(符号表|notation)").unwrap());
static THINKING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mi)^\s*\*\*思路\*\*\s*$").unwrap());
static READING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mi)^\s*\*\*解读\*\*\s*$").unwrap());
static ALT1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(?:[.\-–—][0-9A-Za-z]+)*").unwrap());
static ALT2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[IVXL]+(?:[.\-–—][0-9]+)*").unwrap());
static ALT3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[一二三四五六七八九十]+").unwrap());

/// The figure labels a text names: the .NET pattern
/// `图\s?((?:\d+(?:\.[0-9A-Za-z]+)*)|[IVXL]+|[一二三四五六七八九十]+(?![㐀-鿿]))(?![0-9A-Za-z.])`.
/// Each alternative can only succeed at its longest run (a shorter one leaves a character the
/// look-ahead refuses), so the look-aheads are tested on the next character.
pub(crate) fn figure_labels(text: &str) -> Vec<String> {
    let after_ok = |rest: &str| !rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '.');
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = text[at..].find('图') {
        let start = at + found + '图'.len_utf8();
        let mut body = start;
        if let Some(c) = text[start..].chars().next().filter(|c| c.is_whitespace()) {
            body += c.len_utf8();
        }
        let rest = &text[body..];
        let mut label = None;
        if let Some(m) = ALT1.find(rest).filter(|m| after_ok(&rest[m.end()..])) {
            label = Some(m.as_str());
        } else if let Some(m) = ALT2.find(rest).filter(|m| after_ok(&rest[m.end()..])) {
            label = Some(m.as_str());
        } else if let Some(m) = ALT3.find(rest).filter(|m| {
            let next = rest[m.end()..].chars().next();
            after_ok(&rest[m.end()..]) && !next.is_some_and(|c| ('\u{3400}'..='\u{9FFF}').contains(&c))
        }) {
            label = Some(m.as_str());
        }
        match label {
            Some(l) => {
                out.push(l.replace(['\u{2013}', '\u{2014}'], "-"));
                at = body + l.len();
            }
            None => at = start,
        }
    }
    out
}

/// `Get-Quantiles`.
fn quantiles(values: &[i64]) -> Value {
    let mut v = values.to_vec();
    v.sort();
    if v.is_empty() {
        return json!({ "n": 0 });
    }
    let at = |q: f64| v[((q * (v.len() - 1) as f64).floor() as usize).min(v.len() - 1)];
    json!({ "n": v.len(), "min": v[0], "p25": at(0.25), "median": at(0.5), "p75": at(0.75), "max": v[v.len() - 1] })
}

/// `Get-Tally`: the count per value, most first (Group-Object, then Sort-Object Count -Descending).
fn tally(items: &[String]) -> Value {
    let mut groups: Vec<(String, usize)> = group_by(items, |x| x.clone()).into_iter().map(|(k, g)| (k, g.len())).collect();
    ps_sort(&mut groups, |a, b| b.1.cmp(&a.1));
    let mut map = Map::new();
    for (k, n) in groups {
        map.insert(k, json!(n));
    }
    Value::Object(map)
}

/// `Bridge-Counts`: the semantic Bridges of book `key`, an actual distinct directed pair of
/// substantive Cards (idea, finding, event, model, part; not a notation table) in different
/// buckets (a book, `human`, `unattributed`), joined by a kinded Link that is not "refers".
/// `island` is true when there are none, null when a tree could not be read (`complete` false)
/// or no substantive Card outside the book exists (`peers` 0).
fn bridge_counts(graph_cards: &[&Value], edges: Option<&[Value]>, promoted: &HashMap<String, String>, index: &book_of::BookIndex, graph_complete: bool, key: &str) -> Value {
    let category = |c: &Value| index.category.get(&field(c, "address")).cloned().unwrap_or_default();
    let graph_by_address: HashMap<String, &Value> = graph_cards.iter().copied().map(|c| (field(c, "address"), c)).collect();
    let endpoint = |c: &Value| {
        field(c, "kind") == "regular" && ["idea", "finding", "event", "model", "part"].contains(&category(c).as_str()) && !NOTATION.is_match(&field(c, "title"))
    };
    let bucket = |c: &Value| -> String {
        if field(c, "workspace") == "human" {
            return "human".into();
        }
        index.book_of.get(&field(c, "address")).cloned().unwrap_or_else(|| "unattributed".into())
    };
    let mut books_n: [BTreeMap<String, i64>; 2] = [BTreeMap::new(), BTreeMap::new()];
    let mut human = [0i64; 2];
    let mut unattributed = [0i64; 2];
    let mut seen = HashSet::new();
    let mut count = |source: &str, target: &str, kind: &str| {
        if matches!(kind, "" | "refers" | "term") {
            return;
        }
        let Some(carrier) = graph_by_address.get(source).filter(|card| endpoint(card)) else { return };
        let Some(target_card) = graph_by_address.get(target).filter(|card| endpoint(card)) else { return };
        if !seen.insert((source.to_owned(), target.to_owned())) {
            return;
        }
        let (from, to) = (bucket(carrier), bucket(target_card));
        if from == to {
            return;
        }
        for (d, (ours, other)) in [(&from, &to), (&to, &from)].into_iter().enumerate() {
            if ours != key {
                continue;
            }
            match other.as_str() {
                "human" => human[d] += 1,
                "unattributed" => unattributed[d] += 1,
                _ => *books_n[d].entry(other.clone()).or_default() += 1,
            }
        }
    };
    if let Some(edges) = edges {
        for edge in edges {
            count(&field(edge, "source"), &field(edge, "target"), &field(edge, "kind"));
        }
    } else {
        for carrier in graph_cards.iter().filter(|card| endpoint(card)) {
            let Some(kinds) = carrier["kinds"].as_object() else { continue };
            let source = field(carrier, "address");
            let mut targets = HashSet::new();
            for spelling in str_list(&carrier["links"]) {
                let Some(kind) = kinds.get(&spelling) else { continue };
                let target = canonical_target(&spelling, promoted);
                if targets.insert(target.to_owned()) {
                    count(&source, target, &s(kind));
                }
            }
        }
    }
    let peers = graph_cards.iter().filter(|c| endpoint(c) && bucket(c) != key).count();
    // (PowerShell wrote `out` and `in` from an unordered @{}: their keys came in a random order.)
    let side = |d: usize| json!({ "books": books_n[d], "human": human[d], "unattributed": unattributed[d] });
    let mut island = Value::Null;
    if graph_complete && peers > 0 {
        let total: i64 = (0..2).map(|d| human[d] + unattributed[d] + books_n[d].values().sum::<i64>()).sum();
        island = json!(total == 0);
    }
    json!({ "out": side(0), "in": side(1), "island": island, "complete": graph_complete, "peers": peers })
}

fn canonical_target<'a>(spelling: &'a str, promoted: &'a HashMap<String, String>) -> &'a str {
    promoted.get(spelling).map_or(spelling, String::as_str)
}

// The text projection keeps authored spellings and omits alias lists. Resolve old handles
// through the same Link index used by book_audit_edges, without rereading any Card bodies.
fn promoted_targets(zt: &mut Zt, full: &[Value], graph: &[&Value], revision: u64, identity: &Value) -> Result<HashMap<String, String>> {
    let addresses: HashSet<_> = graph.iter().filter_map(|card| card["address"].as_str()).collect();
    let mut handles = std::collections::BTreeSet::new();
    for card in full {
        for target in card["links"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if target.starts_with('~') && !addresses.contains(target) {
                handles.insert(target.to_owned());
            }
        }
    }
    if handles.is_empty() {
        return Ok(HashMap::new());
    }
    let view = zt.list_links_for(&handles.iter().cloned().collect::<Vec<_>>(), Some(revision))?;
    if &view["archive_identity"] != identity {
        bail!("incomplete audit inputs: changing view across Link archive identities");
    }
    let mut promoted = HashMap::new();
    for link in view["links"].as_array().context("incomplete audit handle resolution")? {
        let (Some(spelling), Some(address)) = (link["target"].as_str(), link["target_address"].as_str()) else { continue };
        if handles.contains(spelling) && addresses.contains(address) {
            promoted.insert(spelling.to_owned(), address.to_owned());
        }
    }
    Ok(promoted)
}

fn str_list(value: &Value) -> Vec<String> {
    ps_items(value).iter().map(s).collect()
}

/// The authored Link targets of one Card that a reasoning count reads: every target except a
/// source place and a Term use (S16, #158; design 10.2). A Term use is named apart in
/// `term_use_targets`, so a vocabulary reference never counts as a plain reference or a reasoning edge.
fn reasoning_links(card: &Value, books: &HashSet<String>) -> Vec<String> {
    let terms = str_list(&card["term_use_targets"]);
    str_list(&card["links"])
        .into_iter()
        .filter(|target| !book_of::source_target(target, books))
        .filter(|target| !is_in(target, &terms))
        .collect()
}

#[cfg(test)]
mod reasoning_tests {
    use super::*;
    use serde_json::json;

    /// S16-AC03 (#158): the audit's reasoning count leaves out a Term use and a source place, and
    /// still reads an ordinary Link to another Card.
    #[test]
    fn a_reasoning_count_reads_no_term_use_and_no_source_place() {
        let books: HashSet<String> = ["Hart1995".to_string()].into_iter().collect();
        let card = json!({
            "address": "6/1", "links": ["2/1|a", "Hart1995/2", "6/9", "6/9"],
            "kinds": {"6/9": "rests-on"}, "term_use_targets": ["2/1|a"]
        });
        assert_eq!(reasoning_links(&card, &books), ["6/9", "6/9"]);
        let term_only = json!({
            "address": "6/2", "links": ["2/1|a", "Hart1995"], "kinds": {}, "term_use_targets": ["2/1|a"]
        });
        assert_eq!(
            reasoning_links(&term_only, &books),
            Vec::<String>::new(),
            "a Term use is no plain reference"
        );
    }
}

/// The entries one model is checked as: its head, then each part with its facet and its line in the build
/// order. Every entry is a Model Card (`type: model`), so zt-check holds it to the Model Card limits (twice the
/// base, rule version 6). atkinson2015lectures (2026-11-02): the head entry carried no type and a null facet, so
/// zt-check measured 188 Model Card heads against the base R2 limit of 40 characters and the audit reported 259
/// sentence-length faults that the archive's own write gate passes.
fn model_check_entries(m: &Value) -> Vec<Value> {
    let mut line: HashMap<String, Value> = HashMap::new();
    for o in ps_items(&m["build"]["order"]) {
        line.insert(ci(&field(&o, "address")), json!(field(&o, "line")));
    }
    let head = &m["head"];
    let mut entries = vec![json!({ "address": field(head, "address"), "type": "model", "title": field(head, "title"), "body": field(head, "body"), "facet": null, "line": "head" })];
    for part in ps_items(&m["parts"]) {
        let a = field(&part, "address");
        entries.push(json!({
            "address": a, "type": "model", "title": field(&part, "title"), "body": field(&part, "body"), "facet": field(&part, "facet"),
            "line": line.get(&ci(&a)).cloned().unwrap_or(Value::Null)
        }));
    }
    entries
}

#[cfg(test)]
mod model_entry_tests {
    use super::*;

    #[test]
    fn every_model_entry_is_checked_as_a_model_card() {
        let m = json!({
            "head": {"address": "K/9|a", "title": "模型", "body": "问题：一句话。"},
            "parts": [{"address": "K/9|a|a", "title": "设定", "body": "设定。", "facet": "设定"}],
            "build": {"order": [{"address": "K/9|a|a", "line": 3}]},
        });
        let entries = model_check_entries(&m);
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e["type"] == "model"), "{entries:?}");
        assert_eq!(entries[0]["line"], "head");
        assert_eq!(entries[1]["facet"], "设定");
        assert_eq!(entries[1]["line"], "3");
    }
}

/// What `run` returns: the progress lines and the summary.
pub struct Outcome {
    pub summary: Value,
}

/// The audit run inside another step (the skeleton apply, the finalization's final audit), reading
/// again while the archive revision changes under it, as the `audit` tool itself does
/// (util::CHANGING_VIEW_WAITS). hickey2012wine (2026-11-11): a second digest ran beside it, its writes
/// changed the revision during the read, and the skeleton apply failed with nothing written.
pub fn run_rereading(zt: &mut Zt, p: &Params, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    run_rereading_in_staging(zt, p, Path::new(&p.out), host)
}

pub(crate) fn run_rereading_in_staging(zt: &mut Zt, p: &Params, staging: &Path, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    run_rereading_with(&util::CHANGING_VIEW_WAITS, |s| std::thread::sleep(std::time::Duration::from_secs(s)), || run_in_staging(zt, p, staging, host))
}

fn run_rereading_with<T>(waits: &[u64], sleep: impl FnMut(u64), step: impl FnMut() -> Result<T>) -> Result<T> {
    util::retry_changing_view(true, waits, sleep, step)
}

pub(crate) fn unknown_tool(message: &str, tool: &str) -> bool {
    let message = message.trim();
    let message = message.strip_prefix("zt: ").unwrap_or(message).to_ascii_lowercase();
    let Some(name) = message.strip_prefix("unknown tool") else { return false };
    let name = name.trim_start_matches(':').trim().trim_matches(['`', '\'', '"']);
    name.is_empty() || name == tool
}

fn model_reply_value(mut reply: Value) -> Result<Value> {
    if let Some(value) = reply.pointer_mut("/result/structuredContent").filter(|v| !v.is_null()) {
        return Ok(value.take());
    }
    serde_json::from_str(&reply_text(&reply)).context("model reply is not JSON")
}

fn validate_model(at: &str, model: &Value) -> Result<()> {
    if model["head"]["address"].as_str() != Some(at) || !model["parts"].is_array() || !model["build"].is_object() {
        bail!("incomplete model `{at}`: missing head, parts or build");
    }
    Ok(())
}

pub(crate) fn read_models_individually(
    heads: &[&str],
    request: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Vec<Value>> {
    heads.iter().map(|&at| {
        let reply = request("get_model", json!({"at": at}))
            .with_context(|| format!("incomplete model `{at}`"))?;
        if let Some(message) = reply_error(&reply) {
            bail!("incomplete model `{at}`: {message}");
        }
        let model = model_reply_value(reply).with_context(|| format!("incomplete model `{at}`"))?;
        validate_model(at, &model)?;
        Ok(model)
    }).collect()
}

/// One tree's ordered model contexts, with smaller requests if the reply hits the read limit.
/// `None` means a stand-in explicitly reported that it lacks the bulk tool.
pub(crate) fn read_tree_models(
    tree: &str,
    heads: &[&str],
    max_heads: usize,
    revision: Option<u64>,
    allow_legacy: bool,
    request: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Option<Vec<Value>>> {
    read_tree_models_at(tree, heads, max_heads, revision, None, allow_legacy, request)
}

fn read_tree_models_at(
    tree: &str,
    heads: &[&str],
    max_heads: usize,
    mut revision: Option<u64>,
    identity: Option<&Value>,
    allow_legacy: bool,
    request: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Option<Vec<Value>>> {
    let mut models = Vec::with_capacity(heads.len());
    let mut width = max_heads.max(1);
    while models.len() < heads.len() {
        let start = models.len();
        let chunk = &heads[start..(start + width).min(heads.len())];
        let reply = request("get_tree_models", json!({"tree": tree, "heads": chunk}))
            .with_context(|| format!("get_tree_models for `{tree}`"))?;
        if let Some(message) = reply_error(&reply) {
            let fault = model_reply_value(reply).unwrap_or(Value::Null);
            let message = fault["error"].as_str().unwrap_or(&message);
            if allow_legacy && start == 0 && unknown_tool(message, "get_tree_models") {
                return Ok(None);
            }
            if fault["code"] == "read_limit" && chunk.len() > 1 {
                width = chunk.len() / 2;
                continue;
            }
            bail!("get_tree_models for `{tree}`: {message}");
        }

        let mut view = model_reply_value(reply)?;
        let observed = view["archive_revision"].as_u64()
            .with_context(|| format!("get_tree_models for `{tree}` omitted archive_revision"))?;
        if *revision.get_or_insert(observed) != observed {
            bail!("get_tree_models for `{tree}`: changing view across archive revisions");
        }
        if let Some(expected) = identity
            && !expected.is_null() && &view["archive_identity"] != expected
        {
            bail!("get_tree_models for `{tree}`: changing view across archive identities");
        }
        if let Some(at) = view["missing"].as_array().and_then(|missing| missing.first()) {
            bail!("incomplete model {at}: get_tree_models did not find the requested head");
        }
        if view["complete"] == false {
            bail!("get_tree_models for `{tree}` returned an incomplete view");
        }
        let rows = view.get_mut("models").and_then(Value::as_array_mut)
            .with_context(|| format!("get_tree_models for `{tree}` omitted models"))?;
        if rows.len() != chunk.len() {
            bail!("get_tree_models for `{tree}` returned {} models for {} heads", rows.len(), chunk.len());
        }
        for (&at, model) in chunk.iter().zip(rows.drain(..)) {
            validate_model(at, &model)?;
            models.push(model);
        }
    }
    Ok(Some(models))
}

fn read_audit_models(
    heads: &[&str],
    revision: u64,
    identity: &Value,
    allow_legacy: bool,
    mut request: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Vec<Value>> {
    const MAX_HEADS: usize = 256;
    let mut groups: Vec<(&str, Vec<(usize, &str)>)> = Vec::new();
    let mut tree_indices = HashMap::new();
    for (index, &at) in heads.iter().enumerate() {
        let tree = at.split('/').next().unwrap_or(at);
        let group = *tree_indices.entry(tree).or_insert_with(|| {
            groups.push((tree, Vec::new()));
            groups.len() - 1
        });
        groups[group].1.push((index, at));
    }

    let mut models = vec![Value::Null; heads.len()];
    for (tree, group) in groups {
        let tree_heads: Vec<&str> = group.iter().map(|&(_, at)| at).collect();
        let label = if tree_heads.len() == 1 {
            format!("incomplete audit model `{}`", tree_heads[0])
        } else {
            format!("incomplete audit model read for `{tree}`")
        };
        let Some(reports) = read_tree_models_at(tree, &tree_heads, MAX_HEADS, Some(revision), Some(identity), allow_legacy, &mut request)
            .with_context(|| label.clone())?
        else {
            return read_models_individually(heads, &mut |tool, args| {
                let reply = request(tool, args)?;
                if reply_error(&reply).is_none() {
                    let model = model_reply_value(reply.clone())?;
                    if (!identity.is_null() && &model["archive_identity"] != identity)
                        || (!model["archive_revision"].is_null() && model["archive_revision"].as_u64() != Some(revision))
                    {
                        bail!("get_model: changing view across archive revisions or identities");
                    }
                }
                Ok(reply)
            })
                .with_context(|| if heads.len() == 1 {
                    format!("incomplete audit model `{}`", heads[0])
                } else {
                    "incomplete audit model read".to_string()
                });
        };
        for ((index, _), report) in group.into_iter().zip(reports) {
            models[index] = report;
        }
    }
    Ok(models)
}

/// The audit; `host` prints a progress line (Write-Host).
fn declared_orphan_targets(p: &Params) -> Result<Vec<String>> {
    if p.orphan_targets.is_empty() {
        return Ok(Vec::new());
    }
    if p.citation_key.is_empty() {
        bail!("OrphanTargets requires one CitationKey");
    }
    let text = util::read_text(&p.orphan_targets)
        .context("incomplete declared orphan target scope")?;
    Ok(text.lines().map(str::trim).filter(|at| !at.is_empty()).map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>().into_iter().collect())
}

fn flatten_title_rows(trees: &mut [Value]) -> (Vec<Value>, HashMap<String, usize>) {
    let rows: Vec<Value> = trees.iter_mut().flat_map(|tree| {
        tree["cards"].take().as_array_mut().map(std::mem::take).into_iter().flatten()
    }).collect();
    let positions = rows.iter().enumerate()
        .map(|(i, row)| (field(row, "address"), i)).collect();
    (rows, positions)
}

#[derive(Default)]
struct WorkspaceFacts {
    structure_candidates: Vec<Value>,
    prose_structure_addresses: Vec<String>,
    named_term_addresses: Vec<String>,
    cited_list_addresses: Vec<String>,
    unattributed_inbound: Map<String, Value>,
}

const CLASSIFICATION_MARKERS: [(&str, &str); 3] = [
    ("excerpt", "本卡是《》的结构卡"),
    ("term", "x"),
    ("body", "| 编号 | 文献 |"),
];

#[derive(Default)]
struct WorkspaceProjection {
    // Keep raw titles in the catalogue and bake only the rows with workspace facts.
    global_rows: HashMap<usize, Value>,
    structure_by_index: HashMap<usize, Map<String, Value>>,
    markers_by_index: HashMap<usize, [bool; 3]>,
    unattributed_inbound: Map<String, Value>,
}

impl WorkspaceFacts {
    fn take_from(view: &mut Value) -> Result<Self> {
        fn addresses(view: &mut Value, name: &str) -> Result<Vec<String>> {
            serde_json::from_value(view[name].take())
                .with_context(|| format!("incomplete audit edge view: {name}"))
        }
        Ok(Self {
            structure_candidates: std::mem::take(view["structure_candidates"].as_array_mut()
                .context("incomplete audit edge view: structure_candidates")?),
            prose_structure_addresses: addresses(view, "prose_structure_addresses")?,
            named_term_addresses: addresses(view, "named_term_addresses")?,
            cited_list_addresses: addresses(view, "cited_list_addresses")?,
            unattributed_inbound: std::mem::take(view["unattributed_inbound"].as_object_mut()
                .context("incomplete audit edge view: unattributed_inbound")?),
        })
    }

    fn bake(self, base_rows: &[Value], positions: &HashMap<String, usize>) -> Result<WorkspaceProjection> {
        let mut projection = WorkspaceProjection {
            unattributed_inbound: self.unattributed_inbound,
            ..WorkspaceProjection::default()
        };
        for candidate in self.structure_candidates {
            let at = field(&candidate, "address");
            let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
            let Value::Object(fields) = candidate else { bail!("incomplete audit endpoint metadata") };
            projection.structure_by_index.entry(i).or_default().extend(fields);
        }
        for (marker, addresses) in [self.prose_structure_addresses, self.named_term_addresses, self.cited_list_addresses]
            .into_iter().enumerate()
        {
            for at in addresses {
                let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
                projection.markers_by_index.entry(i).or_default()[marker] = true;
            }
        }
        for &i in projection.structure_by_index.keys().chain(projection.markers_by_index.keys()) {
            if !projection.global_rows.contains_key(&i) {
                let mut row = base_rows[i].clone();
                projection.apply_layers(i, &mut row, true);
                projection.global_rows.insert(i, row);
            }
        }
        Ok(projection)
    }
}

impl WorkspaceProjection {
    fn apply_layers(&self, i: usize, row: &mut Value, include_markers: bool) {
        if let Some(fields) = self.structure_by_index.get(&i) {
            for (key, value) in fields {
                row[key] = value.clone();
            }
        }
        if include_markers && let Some(markers) = self.markers_by_index.get(&i) {
            for ((key, marker), present) in CLASSIFICATION_MARKERS.into_iter().zip(markers) {
                if *present {
                    row[key] = json!(marker);
                }
            }
        }
    }

    fn graph_rows<'a>(&'a self, base_rows: &'a [Value], overrides: &'a HashMap<usize, Value>) -> Vec<&'a Value> {
        let mut rows: Vec<&Value> = base_rows.iter().collect();
        for (&i, row) in self.global_rows.iter().chain(overrides) {
            rows[i] = row;
        }
        rows
    }
}

/// Rebuild just the incident endpoints and full Cards from raw titles. This keeps
/// endpoint fields before the workspace layers and excludes markers on full Cards.
fn scoped_graph(base_rows: &[Value], positions: &HashMap<String, usize>, full: &[Value],
    external_endpoints: &[Value], workspace: &WorkspaceProjection) -> Result<HashMap<usize, Value>> {
    let mut overrides = HashMap::new();
    for endpoint in external_endpoints {
        let at = field(endpoint, "address");
        let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
        let row = overrides.entry(i).or_insert_with(|| base_rows[i].clone());
        for (key, value) in endpoint.as_object().context("incomplete audit endpoint metadata")? {
            row[key] = value.clone();
        }
    }
    let full_addresses: HashSet<&str> = full.iter().filter_map(|card| card["address"].as_str()).collect();
    for (&i, row) in &mut overrides {
        let in_full_read = base_rows[i]["address"].as_str().is_some_and(|at| full_addresses.contains(at));
        workspace.apply_layers(i, row, !in_full_read);
    }
    // The index needs classification inputs only. The body projections stay in
    // their ordered read for language checks, source evidence and sidecars.
    for card in full {
        let at = field(card, "address");
        let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
        let row = overrides.entry(i).or_insert_with(|| {
            let mut row = base_rows[i].clone();
            workspace.apply_layers(i, &mut row, false);
            row
        });
        for key in ["kind", "type", "term", "facet", "title", "edge", "parent", "tree", "workspace",
            "excerpt", "restatement", "links", "kinds"] {
            if let Some(value) = card.get(key) {
                row[key] = value.clone();
            }
        }
        // The shared classifier also reads these two roles from prose.
        if card["type"] == "cited" || row["restatement"].is_null() {
            row["body"] = card["body"].clone();
        }
    }
    Ok(overrides)
}

pub fn run(zt: &mut Zt, p: &Params, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    run_in_staging(zt, p, Path::new(&p.out), host)
}

fn run_in_staging(zt: &mut Zt, p: &Params, staging: &Path, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    let out_dir = p.out.clone();
    std::fs::create_dir_all(&out_dir)?;
    let sw = Instant::now();
    let secs = |sw: &Instant| ps_int(sw.elapsed().as_secs_f64());

    // The empty read also publishes the running service's check contract: the rules, policy,
    // limits, stage and capabilities that would decide a write (S26, #169, R0441).
    let contract_view = zt.archive_view().context("incomplete audit archive identity")?;
    let revision = contract_view["archive_revision"]
        .as_u64()
        .context("incomplete audit archive revision")?;
    let gate = contract_view["check_contract"].clone();
    if !gate.is_object() {
        bail!("incomplete audit check contract");
    }
    // #94 S01: the archive's own identity, so a report names the archive it measured and a
    // later comparison can refuse a baseline from another one.
    let identity = contract_view["archive_identity"].clone();
    let scoped = !p.citation_key.is_empty();
    let scope_mode = if zt_check::mcp::scope::literature_only() { "literature" } else { "open" };
    let cache_key = GlobalAuditKey {
        archive_identity: identity.clone(),
        archive_revision: revision,
        check_contract: gate.clone(),
        scope_mode: scope_mode.into(),
    };
    let cached = scoped.then(|| global_snapshot(&cache_key)).flatten();
    let _t_global = cached.is_none().then(|| crate::zt::timing("audit.global"));
    let mut cold = GlobalAuditSnapshot::default();
    let (all_trees, base_rows, positions) = if let Some(snapshot) = &cached {
        (&snapshot.all_trees, &snapshot.base_rows, &snapshot.positions)
    } else {
        cold.all_trees = crate::snapshot::read_title_trees(zt)?;
        for tree in &mut cold.all_trees {
            if tree["archive_revision"].as_u64() != Some(revision) {
                bail!("incomplete audit inputs: changing title view");
            }
            let rows = ps::list(&tree["cards"]);
            let count = rows.len();
            let title = rows.iter().find(|card| field(card,"edge")=="root")
                .context("incomplete audit catalogue: missing tree root")?["title"].clone();
            tree["count"] = json!(count);
            tree["title"] = title;
        }
        if scoped {
            (cold.base_rows, cold.positions) = flatten_title_rows(&mut cold.all_trees);
        }
        (&cold.all_trees, &cold.base_rows, &cold.positions)
    };
    let trees: Vec<Value> = all_trees.iter().filter(|t| t["workspace"] == "agent")
        .map(|t| json!({"tree": t["tree"], "kind": t["kind"], "title": t["title"], "count": t["count"]}))
        .collect();
    let all_books: Vec<String> = trees.iter().filter(|t| eq(&field(t, "kind"), "literature")).map(|t| field(t, "tree")).collect();
    let mut books = all_books.clone();
    if scoped {
        if !books.contains(&p.citation_key) {
            bail!("no agent Literature tree `{}`", p.citation_key);
        }
        books = vec![p.citation_key.clone()];
    }
    let tree_info: HashMap<String, &Value> = trees.iter().map(|t| (ci(&field(t, "tree")), t)).collect();
    let topic_trees: Vec<String> = trees.iter().filter(|t| eq(&field(t, "kind"), "topic")).map(|t| field(t, "tree")).collect();
    let (register, hubs, hub_reports, broken) = if let Some(snapshot) = &cached {
        (&snapshot.register, &snapshot.hubs, &snapshot.hub_reports, &snapshot.broken)
    } else {
        // The register's `词条分册` declaration identifies navigation Cards (§8.5, D188).
        cold.register = read_register(zt)?;
        (cold.hubs, cold.hub_reports, cold.broken) = read_hubs_and_broken(zt)?;
        (&cold.register, &cold.hubs, &cold.hub_reports, &cold.broken)
    };
    drop(_t_global);

    let _t_book = scoped.then(|| crate::zt::timing("audit.book"));
    let extra_addresses = declared_orphan_targets(p)?;
    let mut addresses: Vec<String> = if scoped {
        base_rows.iter().filter(|card| card["tree"] == p.citation_key)
            .map(|card| field(card, "address")).collect()
    } else {
        all_trees.iter().flat_map(|tree| ps::list(&tree["cards"]))
            .map(|card| field(card, "address")).collect()
    };
    if !extra_addresses.is_empty() {
        for at in &extra_addresses {
            let i = *positions.get(at).with_context(|| format!("incomplete orphan target `{at}`"))?;
            let card = &base_rows[i];
            if card["workspace"] != "agent" {
                bail!("orphan target `{at}` must be an agent Card");
            }
            let tree = field(card, "tree");
            if tree != p.citation_key {
                if all_books.contains(&tree) {
                    bail!("orphan target `{at}` belongs to another Literature tree");
                }
                addresses.push(at.clone());
            }
        }
    }
    let (read, graph_identity) = zt.cards_with_identity(&addresses, "text")?;
    if read.archive_revision != revision || graph_identity.as_ref() != Some(&identity) {
        bail!("incomplete audit inputs: changing graph view");
    }
    let mut returned_workspace = None;
    let edge_view = if scoped {
        let mut args = json!({"tree": p.citation_key, "extra_addresses": extra_addresses});
        if cached.is_some() {
            args["include_workspace_facts"] = json!(false);
        }
        let mut view = zt.call("book_audit_edges", args)?;
        if view["archive_revision"].as_u64() != Some(revision) || view["archive_identity"] != identity {
            return Err(anyhow::anyhow!("changing view across archive revisions or identities")
                .context("incomplete audit inputs: changing edge view"));
        }
        if view["tree"] != p.citation_key || !view["edges"].is_array() || !view["external_endpoints"].is_array() {
            bail!("incomplete audit edge view");
        }
        if view["workspace_facts_omitted"] == true {
            if cached.is_none() {
                bail!("incomplete audit edge view: workspace facts omitted without a snapshot");
            }
        } else {
            let workspace = WorkspaceFacts::take_from(&mut view)?.bake(base_rows, positions)?;
            if cached.is_some() {
                // Older servers and stand-ins can answer with a complete workspace projection.
                returned_workspace = Some(workspace);
            } else {
                cold.workspace = workspace;
            }
        }
        Some(view)
    } else {
        None
    };
    let graph_complete = true;
    let mut full_cards = read.cards;
    for card in &mut full_cards {
        card["parent"] = card["parent_address"].clone();
    }
    let read_trees = if scoped {
        full_cards.iter().filter_map(|card| card["tree"].as_str()).collect::<HashSet<_>>().len()
    } else {
        trees.len()
    };
    let read_cards = full_cards.iter().filter(|c| c["workspace"] == "agent").count();
    host(&format!("read {read_cards} Cards in {read_trees} trees ({} s)", secs(&sw)));

    let workspace_projection = returned_workspace.as_ref().unwrap_or_else(|| {
        cached.as_deref().map_or(&cold.workspace, |snapshot| &snapshot.workspace)
    });
    let register_parts: HashSet<String> = ps_items(&register["parts"])
        .iter()
        .filter(|part| field(part, "place") == "ok")
        .map(|part| field(part, "address"))
        .filter(|address| !address.is_empty())
        .collect();
    let overrides;
    let graph_cards: Vec<&Value> = if let Some(view) = &edge_view {
        let external_endpoints = view["external_endpoints"].as_array().context("incomplete audit external endpoints")?;
        overrides = scoped_graph(base_rows, positions, &full_cards, external_endpoints, workspace_projection)?;
        workspace_projection.graph_rows(base_rows, &overrides)
    } else {
        full_cards.iter().collect()
    };
    let graph_cards = graph_cards.as_slice();
    let promoted = promoted_targets(zt, &full_cards, graph_cards, revision, &identity)?;
    let cards: Vec<&Value> = graph_cards.iter().copied().filter(|c| c["workspace"] == "agent").collect();
    let index = book_of::book_index_with_parts(all_trees, graph_cards, &register_parts);
    let category_of = |at: &str| index.category.get(at).cloned().unwrap_or_default();
    let category = |c: &Value| category_of(&field(c, "address"));
    let book_of = |c: &Value| index.book_of.get(&field(c, "address")).cloned();
    let edges = edge_view.as_ref().and_then(|view| view["edges"].as_array()).map(Vec::as_slice);
    let bridge_counts = |key: &str| bridge_counts(graph_cards, edges, &promoted, &index, graph_complete, key);

    let mut scope: Vec<&Value> = full_cards.iter().filter(|c| book_of(c).is_some_and(|b| is_in(&b, &books))).collect();
    let unattributed: Vec<&Value> = cards.iter().copied().filter(|c| book_of(c).is_none()).collect();
    if !scoped {
        scope.extend(unattributed.iter().copied());
    }
    // I6 compares non-Literature Idea titles throughout the Workspace.
    let title_context = Arc::new(if scope.iter().any(|card| {
        category(card) == "idea" && zt_check::text::literature_tree(&field(card, "tree")).is_none()
    }) {
        let title_row = |card: &Value| json!({
            "address": card["address"], "title": card["title"], "workspace": card["workspace"],
            "restatement": card["restatement"] == true,
        });
        let title_rows: Vec<_> = if scoped {
            graph_cards.iter().copied().map(title_row).collect()
        } else {
            all_trees.iter().flat_map(|tree| ps::list(&tree["cards"])).map(title_row).collect()
        };
        TitleContext::from_titles(&title_rows)
    } else {
        TitleContext::default()
    });

    // Complete model contexts are required only for the requested report scope.
    let heads: Vec<&Value> = if p.skip_models { Vec::new() } else { scope.iter().copied().filter(|c| eq(&category(c), "model")).collect() };
    let head_addresses = heads.iter()
        .map(|head| head["address"].as_str().context("incomplete audit model: missing address"))
        .collect::<Result<Vec<_>>>()?;
    let structures = read_audit_models(&head_addresses, revision, &identity, crate::zt::service_program().is_none(), |tool, args| {
        zt.request(tool, args)
    }).context("incomplete audit model read")?;
    drop(_t_book);
    // address (case ignored) -> (title, body)
    let mut bodies: HashMap<String, (String, String)> = HashMap::new();
    let mut facets: HashMap<String, String> = HashMap::new();
    for m in &structures {
        if truthy(&m["head"]) {
            bodies.insert(ci(&field(&m["head"], "address")), (field(&m["head"], "title"), field(&m["head"], "body")));
        }
        for part in ps_items(&m["parts"]) {
            bodies.insert(ci(&field(&part, "address")), (field(&part, "title"), field(&part, "body")));
            facets.insert(ci(&field(&part, "address")), field(&part, "facet"));
        }
    }
    let missing: Vec<&Value> = scope
        .iter()
        .copied()
        .filter(|c| !bodies.contains_key(&ci(&field(c, "address"))) && !(p.skip_models && is_in(&category(c), &["model", "part"])))
        .collect();
    let unread: Vec<String> = Vec::new();
    for card in missing {
        bodies.insert(ci(&field(card,"address")),(field(card,"title"),field(card,"body")));
    }
    host(&format!("read {} bodies, {} models ({} s)", bodies.len(), structures.len(), secs(&sw)));

    // --- Card language: the in-process zt-check JSON evaluator ---
    let limits = Limits {
        max_sentences: p.max_sentences,
        max_chars: p.max_chars,
        max_steps: p.max_steps,
        ..Limits::default()
    };
    let mut fault_lines: Vec<String> = Vec::new();
    let mut fault_seen: HashSet<String> = HashSet::new();
    let mut invoke_check = |entries: Vec<Value>, setting: &str, level: &str| -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let lines = zt_check::check::run_json_entries(entries, Arc::clone(&title_context), setting, level, limits.clone())
            .map_err(|error| anyhow::anyhow!("zt-check did not run: {error:#}"))?;
        for line in lines {
            if FAULT_LINE.is_match(&line) && fault_seen.insert(line.clone()) {
                fault_lines.push(line);
            }
        }
        Ok(())
    };
    let mut in_model: HashSet<String> = HashSet::new();
    let mut model_entries = Vec::new();
    for m in &structures {
        if !truthy(&m["head"]) {
            continue;
        }
        let entries = model_check_entries(m);
        for entry in &entries {
            in_model.insert(ci(&field(entry, "address")));
        }
        model_entries.push((entries, field(&m["build"], "setting"), field(m, "level")));
    }
    // The link graph of the Workspace: who links each Card, and how many Idea Cards link it with a kind word.
    let mut inbound_from: HashMap<String, Vec<String>> = HashMap::new();
    let mut kinded_from: HashMap<String, i64> = HashMap::new();
    for c in &full_cards {
        let source = field(c, "address");
        let kinded = ps::keys(&c["kinds"]);
        let cat = category(c);
        let mut targets = HashSet::new();
        let mut kinded_targets = HashSet::new();
        for spelling in str_list(&c["links"]) {
            let target = canonical_target(&spelling, &promoted);
            let folded = ci(target);
            if targets.insert(folded.clone()) {
                inbound_from.entry(folded.clone()).or_default().push(source.clone());
            }
            if target != source && is_in(&spelling, &kinded) && eq(&cat, "idea") && kinded_targets.insert(folded.clone()) {
                *kinded_from.entry(folded).or_default() += 1;
            }
        }
    }
    if let Some(edges) = edges {
        let order: HashMap<&str, usize> = graph_cards.iter().enumerate()
            .filter_map(|(i, card)| Some((card["address"].as_str()?, i))).collect();
        let full: HashSet<&str> = full_cards.iter().filter_map(|card| card["address"].as_str()).collect();
        let mut seen: HashSet<(String, &str)> = HashSet::new();
        for edge in edges {
            let source = edge["source"].as_str().context("incomplete audit edge source")?;
            let target = edge["target"].as_str().context("incomplete audit edge target")?;
            let folded = ci(target);
            if !full.contains(source) && seen.insert((folded.clone(), source)) {
                inbound_from.entry(folded.clone()).or_default().push(source.to_owned());
                if target != source && edge["kind"].as_str().is_some_and(|kind| kind != "term")
                    && category_of(source) == "idea"
                {
                    *kinded_from.entry(folded).or_default() += 1;
                }
            }
        }
        // For other agent trees only orphan status is reported. Include every
        // authored source (even when neither end is in the selected book).
        for (target, sources) in &workspace_projection.unattributed_inbound {
            let target = ci(target);
            for source in sources.as_array().context("incomplete unattributed inbound list")? {
                let source = source.as_str().context("incomplete unattributed inbound source")?;
                if !full.contains(source) && seen.insert((target.clone(), source)) {
                    inbound_from.entry(target.clone()).or_default().push(source.to_owned());
                }
            }
        }
        for sources in inbound_from.values_mut() {
            sources.sort_by_key(|source| order.get(source.as_str()).copied().unwrap_or(usize::MAX));
        }
    }
    let orphaned = |c: &Value| {
        zt_check::graph::is_orphan(
            &field(c, "address"),
            &category(c),
            inbound_from
                .get(&ci(&field(c, "address")))
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        )
    };
    let orphan_targets = if p.orphan_targets.is_empty() {
        scope.clone()
    } else {
        let by_address: HashMap<String, &Value> = full_cards.iter().map(|card| (field(card, "address"), card)).collect();
        extra_addresses.iter().map(|at| by_address.get(at).copied()
            .with_context(|| format!("incomplete orphan target `{at}`")))
            .collect::<Result<Vec<_>>>()?
    };
    let orphan_entries: Vec<_> = orphan_targets
        .iter()
        .map(|c| {
            let at = ci(&field(c, "address"));
            json!({
                "address": c["address"], "workspace": c["workspace"], "category": category(c),
                "inbound": inbound_from.get(&at).map(Vec::as_slice).unwrap_or_default(),
                "inbound_kinded": kinded_from.get(&at).copied().unwrap_or(0)
            })
        })
        .collect();
    let mut orphan_check = zt_check::graph::orphan_report(&orphan_entries, revision, &[])?;
    orphan_check["changes_since"] = json!("command_start");
    // A book's term table: a Card of its Literature tree whose title starts with 术语表.
    let mut term_card: HashMap<String, String> = HashMap::new();
    for c in &cards {
        let tree = field(c, "tree");
        if is_in(&tree, &all_books) && TERMS_TITLE.is_match(&field(c, "title")) && !term_card.contains_key(&ci(&tree)) {
            term_card.insert(ci(&tree), field(c, "address"));
        }
    }
    let rest: Vec<Value> = scope
        .iter()
        .filter(|c| !in_model.contains(&ci(&field(c, "address"))) && bodies.contains_key(&ci(&field(c, "address"))))
        .map(|c| {
            let a = field(c, "address");
            let (title, body) = bodies[&ci(&a)].clone();
            json!({
                "address": a, "title": title, "body": body, "card_id": c["card_id"],
                "facet": facets.get(&ci(&a)).cloned().map(Value::String).unwrap_or(Value::Null), "line": null,
                "category": category(c), "tree": field(c, "tree"), "workspace": field(c, "workspace"), "book": book_of(c).map(Value::String).unwrap_or(Value::Null),
                "parent": field(c, "parent"), "links": str_list(&c["links"]), "kinds": ps::keys(&c["kinds"]),
                // The computed Term facts a finalization round reads back (S26, #169): a changed
                // Card that is a Term list or a named Term Card is a mapping change, and the audit's
                // snapshot is the before-state the scope step compares with.
                "type": field(c, "type"), "term": c["term"].clone(),
                "term_role": c["term_role"].clone(), "term_list": c["term_list"].clone(),
                "auto_link": if eq(&category(c), "term") { json!(!crate::term_link::auto_link_off(&body)) } else { Value::Null },
                // The kinded relation of each Link, which I7 reads; the array above keeps its order.
                "relations": c["kinds"].clone(),
                "inbound": inbound_from.get(&ci(&a)).cloned().unwrap_or_default(),
                "inbound_kinded": kinded_from.get(&ci(&a)).copied().unwrap_or(0)
            })
        })
        .collect();
    // The Cards the layer rules read, with their bodies: card builds its jobs from them.
    let addresses: String = cards.iter().map(|c| format!("{}{}", field(c, "address"), ps::NL)).collect();
    let cards_text = ps::json_pretty(&Value::Array(rest.clone()));
    let addresses_sha256 = crate::canon::sha256_hex(addresses.as_bytes());
    let cards_sha256 = crate::canon::sha256_hex(cards_text.as_bytes());
    // C3 reads the freshly audited Cards even while the evidence files are still private.
    let (coverage, coverage_inputs) = audit_coverage(staging, Path::new(&out_dir), &rest);
    {
        let _t_check = crate::zt::timing("audit.check");
        for (entries, setting, level) in model_entries {
            invoke_check(entries, &setting, &level)?;
        }
        // One call per book, with the book's term table (R6) when it has one.
        for (name, group) in group_by(&rest, |e| field(e, "book")) {
            let setting = if !name.is_empty() { term_card.get(&ci(&name)).cloned().unwrap_or_default() } else { String::new() };
            invoke_check(group, &setting, "")?;
        }
    }
    let faults: Vec<Fault> = fault_lines
        .iter()
        .map(|line| {
            let mut parts = line.splitn(3, ' ');
            Fault {
                address: parts.next().unwrap_or_default().to_string(),
                rule: parts.next().unwrap_or_default().to_string(),
                line: line.clone(),
            }
        })
        .collect();
    host(&format!("Card language: {} faults ({} s)", faults.len(), secs(&sw)));

    // --- the Workspace ---
    let broken_from: Vec<String> = broken
        .iter()
        .map(|b| {
            for k in ["from", "source", "address"] {
                if truthy(&b[k]) {
                    return field(b, k);
                }
            }
            String::new()
        })
        .collect();

    // --- per book ---
    let limits = json!({ "MaxSentences": p.max_sentences, "MaxChars": p.max_chars, "MaxSteps": p.max_steps });
    let unattributed_style = if !p.citation_key.is_empty() {
        Value::Null
    } else {
        let set: HashMap<String, String> = unattributed.iter().map(|c| (ci(&field(c, "address")), category(c))).collect();
        let uf: Vec<&Fault> = faults.iter().filter(|f| set.contains_key(&ci(&f.address))).collect();
        let mut by_cat = Map::new();
        for (name, group) in group_by(&uf, |f| set[&ci(&f.address)].clone()) {
            by_cat.insert(name, tally(&group.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()));
        }
        json!({
            "faults": uf.len(),
            "cards_with_faults": ps_sort_unique(&uf.iter().map(|f| f.address.clone()).collect::<Vec<_>>()).len(),
            "by_rule": tally(&uf.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
            "by_category": by_cat
        })
    };
    let hub_entries = ps_items(&hubs["hubs"]);
    let mut workspace = json!({
        "trees": trees.len(),
        "topic_trees": topic_trees.len(),
        "books": all_books.len(),
        "cards": cards.len(),
        "cards_by_category": tally(&cards.iter().map(|c| category(c)).collect::<Vec<_>>()),
        "topic_tree_sizes": quantiles(&trees.iter().filter(|t| eq(&field(t, "kind"), "topic")).map(|t| t["count"].as_i64().unwrap_or(0)).collect::<Vec<_>>()),
        "hubs": {
            "counts": hubs["counts"].clone(),
            "missing": ps_count(&hubs["missing"]),
            "with_faults": hub_entries.iter().filter(|h| ps_count(&h["faults"]) > 0).count(),
            "missing_list": ps_array(&hubs["missing"])
        },
        "broken_links": broken.len(),
        "unattributed": {
            "count": unattributed.len(),
            "by_category": tally(&unattributed.iter().map(|c| category(c)).collect::<Vec<_>>()),
            "orphans": unattributed.iter().filter(|c| orphaned(c)).map(|c| field(c, "address")).collect::<Vec<_>>(),
            "style": unattributed_style,
            "list": unattributed.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
        }
    });
    // S26 (#169): the run's Term generation from its ledger, read once, read-only. A folder that
    // is no prepared run states that fact instead of pretending the generation is complete.
    let term_generation = term_generation(staging);
    let mut book_reports: Vec<Value> = Vec::new();
    for key in &books {
        let mine: Vec<&Value> = scope.iter().copied().filter(|c| book_of(c).is_some_and(|b| eq(&b, key))).collect();
        let mine_set: HashMap<String, &Value> = mine.iter().map(|c| (ci(&field(c, "address")), *c)).collect();
        let regular: Vec<&Value> = mine.iter().copied().filter(|c| !eq(&category(c), "root")).collect();
        let writing: Vec<&Value> = mine.iter().copied().filter(|c| is_in(&category(c), &["idea", "event", "finding"])).collect();

        // Topic trees with Cards of the book.
        let in_topics: Vec<&Value> = mine.iter().copied().filter(|c| is_in(&field(c, "tree"), &topic_trees)).collect();
        let tree_rows: Vec<Value> = group_by(&in_topics, |c| field(c, "tree"))
            .into_iter()
            .map(|(name, group)| {
                let t = tree_info.get(&ci(&name)).copied().unwrap_or(&Value::Null);
                json!({ "tree": name, "title": field(t, "title"), "cards": group.len(), "size": t["count"].as_i64().unwrap_or(0) })
            })
            .collect();
        let majority = tree_rows.iter().filter(|r| r["cards"].as_i64().unwrap_or(0) * 2 > r["size"].as_i64().unwrap_or(0)).count();

        // Card language and Card layer. The standalone heuristics (R20, R21) are advice in
        // the pilot, so they are reported apart from the blocking style faults (D138).
        let my_style: Vec<&Fault> = faults.iter().filter(|f| mine_set.contains_key(&ci(&f.address)) && ps::starts_ci(&f.rule, "R")).collect();
        let my_faults: Vec<&Fault> = my_style.iter().copied().filter(|f| !f.line.contains("(advisory)")).collect();
        let my_advice: Vec<&Fault> = my_style.iter().copied().filter(|f| f.line.contains("(advisory)")).collect();
        let my_layer: Vec<&Fault> = faults.iter().filter(|f| mine_set.contains_key(&ci(&f.address)) && !ps::starts_ci(&f.rule, "R")).collect();
        let mut rule_by_category = Map::new();
        for (name, group) in group_by(&my_faults, |f| category(mine_set[&ci(&f.address)])) {
            rule_by_category.insert(name, tally(&group.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()));
        }

        // Orphans, source lines, kinded Links.
        let orphan_scope=if p.orphan_targets.is_empty() {regular.clone()} else {orphan_targets.clone()};
        let orphans: Vec<&Value> = orphan_scope.iter().copied().filter(|c| orphaned(c)).collect();
        let no_source: Vec<&Value> = writing
            .iter()
            .copied()
            .filter(|c| {
                !str_list(&c["links"]).iter().any(|t| {
                    book_of::source_target(t, &index.book_set) && book_of::link_book(t, &index.book_set).is_some_and(|b| eq(b, key))
                })
            })
            .collect();
        let mut refers = 0usize;
        let mut unkinded: Vec<&Value> = Vec::new();
        for c in &writing {
            let kinded = ps::keys(&c["kinds"]);
            let others = reasoning_links(c, &index.book_set);
            refers += others.iter().filter(|t| !is_in(t, &kinded)).count();
            let parent = field(c, "parent");
            if !kinded.iter().any(|k| !eq(k, &parent)) {
                unkinded.push(c);
            }
        }

        // Models.
        let mut model_rows: Vec<Value> = Vec::new();
        for (head, m) in heads.iter().zip(&structures) {
            if !book_of(head).is_some_and(|b| eq(&b, key)) {
                continue;
            }
            let b = &m["build"];
            let n = json!({
                "closure": ps_count(&b["closure"]), "forward": ps_count(&b["forward"]),
                "unanchored": ps_count(&b["unanchored"]), "beyond_level": ps_count(&b["beyond_level"])
            });
            let derived: Vec<Value> = ps_items(&m["parts"]).into_iter().filter(|part| ps::starts_with(&field(part, "facet"), "推导")).collect();
            let explained = derived.iter().filter(|part| THINKING.is_match(&field(part, "body")) && READING.is_match(&field(part, "body"))).count();
            model_rows.push(json!({
                "address": field(head, "address"), "title": field(head, "title"), "level": m["level"].clone(),
                "parts": ps_count(&m["parts"]), "issues": ps_count(&m["issues"]), "faults": n,
                "self_sufficient": model_self_sufficient(m), "derivations": derived.len(), "explained": explained
            }));
        }

        // Figures: named but not shown.
        let mut shown_labels: Vec<String> = Vec::new();
        let mut shown_set: HashSet<String> = HashSet::new();
        for c in &regular {
            if is_in(&category(c), &["hub", "anchor"]) {
                continue;
            }
            let Some((_, body)) = bodies.get(&ci(&field(c, "address"))) else { continue };
            for label in alt_labels(body) {
                if shown_set.insert(ci(&label)) {
                    shown_labels.push(label);
                }
            }
        }
        let mut named: Vec<Value> = Vec::new();
        for c in &regular {
            if is_in(&category(c), &["hub", "anchor"]) {
                continue;
            }
            let Some((title, body)) = bodies.get(&ci(&field(c, "address"))) else { continue };
            let plain = IMAGE.replace_all(&format!("{title}\n{body}"), "").into_owned();
            let shown_here: HashSet<String> = alt_labels(body).iter().map(|label| ci(label)).collect();
            for label in ps_sort_unique(&figure_labels(&plain)) {
                if shown_here.contains(&ci(&label)) {
                    continue;
                }
                named.push(json!({ "address": field(c, "address"), "figure": label, "known": shown_set.contains(&ci(&label)) }));
            }
        }

        let mut topics_list = tree_rows.clone();
        ps_sort(&mut topics_list, |a, b| (-a["cards"].as_i64().unwrap_or(0)).cmp(&-b["cards"].as_i64().unwrap_or(0)));
        let level_names: Vec<String> = model_rows.iter().map(|r| if truthy(&r["level"]) { s(&r["level"]) } else { "none".into() }).collect();
        let sum = |k: &str| model_rows.iter().map(|r| r[k].as_i64().unwrap_or(0)).sum::<i64>();
        let known = named.iter().filter(|n| n["known"] == true).count();
        // A published "(advisory)" line is advice in every rule, whatever its
        // layer (S06, R0187): the severity rides on the line, so no caller keeps a
        // private advisory list.
        let layer_hard: Vec<&&Fault> = my_layer
            .iter()
            .filter(|f| !f.line.contains("(advisory)"))
            .collect();
        // S26 (#169, R0441): the book's Term coverage, uses, faults and quality, built from the
        // archive's computed Term structure and the bodies this audit already read.
        let term_list = mine
            .iter()
            .find(|card| eq(&category(card), "terms"))
            .map(|card| field(card, "address"));
        let book_terms = match &term_list {
            Some(_) => {
                let read = zt
                    .call("get_terms", json!({"at": key}))
                    .map_err(|error| error.to_string());
                terms::build(&terms::Facts {
                    list: term_list.clone(),
                    terms: read,
                    book: &mine,
                    bodies: &bodies,
                    category: &category_of,
                    faults: &faults,
                    generation: term_generation.clone(),
                })
            }
            None => terms::skipped(),
        };
        book_reports.push(json!({
            "key": key,
            "title": field(tree_info.get(&ci(key)).copied().unwrap_or(&Value::Null), "title"),
            "bridges": bridge_counts(key),
            "cards": mine.len(),
            "cards_by_category": tally(&mine.iter().map(|c| category(c)).collect::<Vec<_>>()),
            "cards_in_topic_trees": in_topics.len(),
            "unread": unread.iter().filter(|a| mine_set.contains_key(&ci(a))).cloned().collect::<Vec<_>>(),
            "topics": {
                "trees": tree_rows.len(), "majority": majority,
                "sizes": quantiles(&tree_rows.iter().map(|r| r["size"].as_i64().unwrap_or(0)).collect::<Vec<_>>()),
                "list": topics_list
            },
            "style": {
                "cards_checked": mine.iter().filter(|c| bodies.contains_key(&ci(&field(c, "address")))).count(),
                "faults": my_faults.len(),
                "advisory": my_advice.len(),
                "cards_with_faults": ps_sort_unique(&my_faults.iter().map(|f| f.address.clone()).collect::<Vec<_>>()).len(),
                "by_rule": tally(&my_faults.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
                "advice_by_rule": tally(&my_advice.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
                "by_category": rule_by_category
            },
            "layer": {
                "faults": layer_hard.len(),
                "advisory": my_layer.len() - layer_hard.len(),
                "cards_with_faults": ps_sort_unique(&layer_hard.iter().map(|f| f.address.clone()).collect::<Vec<_>>()).len(),
                "by_rule": tally(&my_layer.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
                "term_table": term_card.get(&ci(key)).cloned().map(Value::String).unwrap_or(Value::Null)
            },
            "orphans": {
                "count": orphans.len(),
                "by_category": tally(&orphans.iter().map(|c| category(c)).collect::<Vec<_>>()),
                "list": orphans.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
            },
            "no_source": {
                "count": no_source.len(), "of": writing.len(),
                "by_category": tally(&no_source.iter().map(|c| category(c)).collect::<Vec<_>>()),
                "list": no_source.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
            },
            "unkinded": {
                "count": unkinded.len(), "of": writing.len(), "refers_links": refers,
                "list": unkinded.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
            },
            "models": {
                "count": model_rows.len(),
                "levels": tally(&level_names),
                "not_self_sufficient": model_rows.iter().filter(|r| !truthy(&r["self_sufficient"])).count(),
                "with_issues": model_rows.iter().filter(|r| truthy(&r["issues"])).count(),
                "derivations": sum("derivations"),
                "explained": sum("explained"),
                "list": model_rows
            },
            "figures": {
                "shown_labels": shown_labels.len(),
                "missing_known": known, "missing_unknown": named.len() - known,
                "list": named
            },
            "terms": book_terms,
            // #188: the run's Literature-note coverage belongs to the book its staging folder names.
            "coverage": if coverage["status"] == json!("complete") && eq(&ps::s(&coverage["book"]), key) { coverage.clone() } else { Value::Null },
            "broken_links": broken_from.iter().filter(|a| mine_set.contains_key(&ci(a))).count()
        }));
    }
    // The Workspace's Term coverage is the books' own sections, never a second derivation.
    workspace["terms"] = terms::aggregate(&book_reports);
    let scope_name = if p.citation_key.is_empty() { "agent".to_string() } else { p.citation_key.clone() };
    // --- #94 S01: the reproducible baseline ---
    let inputs = read_inputs(p, graph_cards, &identity, revision)?;
    let (baseline, sources) = measures::build(&measures::Facts {
        p,
        scope: &scope_name,
        books: &books,
        cards: &scope,
        graph: graph_cards,
        full_cards: &full_cards,
        trees: &trees,
        index: &index,
        models: &structures,
        hubs: hub_reports,
        register: Some(register),
        book_rows: &book_reports,
        workspace_row: &workspace,
        revision,
        identity: &identity,
        faults: &faults,
        baseline: inputs.baseline.as_ref(),
        concept: inputs.concept.as_ref(),
        run_report: inputs.run.as_ref(),
        sheet: &inputs.sheet,
        zt_version: &zt.server_version(),
    })?;
    let mut sorted = faults.clone();
    ps_sort(&mut sorted, |a, b| culture_cmp(&a.address, &b.address));
    let fault_text: String = sorted.iter().map(|f| format!("{}{}", f.line, ps::NL)).collect();
    let seconds = secs(&sw);
    let report = json!({
        "generated": ps::local_minute(),
        "complete": true,
        "skip_models": p.skip_models,
        "archive_revision": revision,
        "archive_identity": identity,
        "orphan_targets": p.orphan_targets,
        "sidecars": {
            "addresses_sha256": addresses_sha256,
            "cards_sha256": cards_sha256,
            "faults_sha256": crate::canon::sha256_hex(fault_text.as_bytes()),
        },
        "scope": scope_name,
        "orphan_check": orphan_check,
        "limits": limits,
        "seconds": seconds,
        "workspace": workspace,
        "coverage": coverage,
        "coverage_inputs": coverage_inputs,
        "books": book_reports,
        // The running service's own check contract (R0441): rule version, effective policy,
        // limits, stage and syntax capabilities. An audit answers under these facts, so a reader
        // can compare it with the gate that would decide a write.
        "gate": gate,
        "baseline": baseline
    });

    let card_count = cards.len();
    // --- files ---
    publish_sidecars(Path::new(&out_dir), &[
        ("audit-addresses.txt", &addresses),
        ("audit-cards.json", &cards_text),
        ("audit-sources.json", &ps::json_pretty(&sources)),
        ("audit-faults.txt", &fault_text),
        ("audit.md", &markdown::render(&report, p)),
        ("audit.json", &ps::json_pretty(&report)),
    ], || {
        let view = zt.archive_view()?;
        if view["archive_revision"].as_u64() != Some(revision) || view["archive_identity"] != identity
            || view["check_contract"] != gate
        {
            bail!("incomplete audit inputs: changing read view");
        }
        Ok(())
    })?;
    if scoped && cached.is_none() {
        GLOBAL_AUDIT_SNAPSHOT.with(|slot| *slot.borrow_mut() = Some((cache_key, Arc::new(cold))));
    }

    // --- summary line ---
    let w = &report["workspace"];
    let summary = json!({
        "scope": report["scope"], "out": p.out, "seconds": seconds, "cards": card_count,
        "hubs_missing": w["hubs"]["missing"], "broken_links": w["broken_links"], "unattributed": w["unattributed"]["count"],
        "baseline": {
            "complete": report["baseline"]["complete"],
            "measures_known": report["baseline"]["measures"].as_object()
                .map(|measures| measures.values().filter(|measure| measure["known"] == json!(true)).count())
                .unwrap_or(0),
            "measures": report["baseline"]["measures"].as_object().map(serde_json::Map::len).unwrap_or(0),
            "missing": ps::ps_count(&report["baseline"]["evidence"]["missing"])
        },
        // S26 (#169): the Term quality of the whole scope and of each book, beside the audit's own
        // completion. `terms.status` is the quality; `complete` above only says the read finished.
        "terms": w["terms"],
        // #188: the prepared run's Literature-note coverage, as findings that never fail the audit.
        "coverage": {
            "status": report["coverage"]["status"],
            "book": report["coverage"]["book"],
            "units": report["coverage"]["units"],
            "covered": report["coverage"]["covered"],
            "skipped": report["coverage"]["skipped"],
            "uncovered": report["coverage"]["uncovered"],
            "pct": report["coverage"]["pct"],
            "c3": ps_count(&report["coverage"]["c3"]),
            "uncovered_units": ps_count(&report["coverage"]["uncovered_units"]),
        },
        "gate": {
            "stage": report["gate"]["stage"], "rule_version": report["gate"]["rule_version"],
            "policy_hash": report["gate"]["policy_hash"],
        },
        "books": ps_items(&report["books"]).iter().map(|b| json!({
            "key": b["key"], "cards": b["cards"], "topic_trees": b["topics"]["trees"], "style_faults": b["style"]["faults"],
            "style_advisory": b["style"]["advisory"],
            "bridges": b["bridges"],
            "layer_faults": b["layer"]["faults"], "layer_advisory": b["layer"]["advisory"],
            "orphans": b["orphans"]["count"], "no_source": b["no_source"]["count"], "unkinded": b["unkinded"]["count"],
            "models": b["models"]["count"], "not_self_sufficient": b["models"]["not_self_sufficient"],
            "derivations": b["models"]["derivations"], "explained": b["models"]["explained"],
            "terms": b["terms"]["status"], "term_rows": b["terms"]["rows"], "term_published": b["terms"]["published"],
            "term_heads": b["terms"]["heads"], "term_parts": b["terms"]["parts"],
            "term_uses": b["terms"]["uses"]["total"], "term_faults": b["terms"]["faults"]["total"],
            "term_no_use": b["terms"]["no_use"]["heads"].as_array().map(Vec::len).unwrap_or(0),
            "figures_missing": b["figures"]["missing_known"].as_i64().unwrap_or(0) + b["figures"]["missing_unknown"].as_i64().unwrap_or(0)
        })).collect::<Vec<_>>()
    });
    Ok(Outcome { summary })
}

/// Prepare the entire set privately before checking the archive one last time.
/// Each persist replaces the destination atomically. The report is published last.
pub(crate) fn publish_sidecars(out: &Path, files: &[(&str, &str)], fence: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut staged = Vec::with_capacity(files.len());
    for (name, text) in files {
        let path = out.join(name);
        if path.is_dir() {
            bail!("audit output is a directory: {}", path.display());
        }
        let mut pending = tempfile::NamedTempFile::new_in(out)
            .with_context(|| format!("create temporary audit artifact for {}", path.display()))?;
        pending.write_all(text.as_bytes())?;
        pending.as_file().sync_all()?;
        staged.push((pending, path));
    }
    fence()?;
    for (pending, path) in staged {
        pending.persist(&path).map_err(|error| error.error)
            .with_context(|| format!("atomically publish audit artifact {}", path.display()))?;
    }
    Ok(())
}

// The coverage reader supplies staging inputs and may see an older Card snapshot on disk.
// Overlay the exact audit snapshot in memory before measuring or identifying those inputs.
fn coverage_run(staging: &Path, cards: &[Value]) -> Result<Option<(crate::coverage::Run, Value)>> {
    let manifest = staging.join("manifest.json");
    if !manifest.try_exists()? {
        return Ok(None);
    }
    let manifest_hash = crate::canon::sha256_hex(&std::fs::read(manifest)?);
    let mut run = crate::coverage::read_run(staging, None)?;
    if !cards.is_empty() {
        run.input.cards = cards.iter().map(|card| crate::coverage::CardRecord {
            address: field(card, "address"),
            category: field(card, "category"),
            body: field(card, "body"),
        }).collect();
        run.snapshot_cards = run.input.cards.len();
    }
    // Input consists of ordered collections and scalar fields. Include the texts,
    // spans and ownership themselves so equal coverage counts cannot mask a change.
    let hash = crate::canon::sha256_hex(format!("{:?}", run.input).as_bytes());
    Ok(Some((run, json!({"manifest_sha256": manifest_hash, "input_sha256": hash}))))
}

fn absent_coverage() -> Value {
    json!({"status": "absent"})
}

pub(crate) fn coverage_inputs(staging: &Path, cards: &[Value]) -> Result<Value> {
    Ok(coverage_run(staging, cards)?.map_or_else(absent_coverage, |(_, inputs)| inputs))
}

pub(crate) fn term_generation(staging: &Path) -> Value {
    terms::generation(staging)
}

fn audit_coverage(staging: &Path, out: &Path, cards: &[Value]) -> (Value, Value) {
    let (run, inputs) = match coverage_run(staging, cards) {
        Ok(Some(run)) => run,
        Ok(None) => return (Value::Null, absent_coverage()),
        Err(error) => {
            let reason: String = format!("{error:#}").chars().take(400).collect();
            return (json!({"status": "unavailable", "reason": reason}), Value::Null);
        }
    };
    let coverage = crate::coverage::report(&run.input);
    let uncovered: Vec<_> = coverage.sections.iter().flat_map(|section| {
        section.detail.iter().filter(|unit| unit.covered_by.is_empty() && unit.skip.is_none()).map(|unit| {
            let line = if unit.end > unit.start { format!("{}-{}", unit.start, unit.end) } else { unit.start.to_string() };
            json!({"section": section.file, "line": line, "text": crate::coverage::clip(&unit.text, 60)})
        })
    }).collect();
    let c3: Vec<_> = coverage.cards.iter().flat_map(|card| card.missing.iter()
        .map(|number| json!({"address": card.address, "number": number}))).collect();
    let path = if cards.is_empty() { run.snapshot_path } else { out.join("audit-cards.json").display().to_string() };
    (json!({
        "status": "complete", "book": run.book,
        "units": coverage.units, "covered": coverage.covered, "skipped": coverage.skipped,
        "uncovered": coverage.uncovered, "pct": coverage.pct(),
        "faults": {
            "c1": coverage.faults_c1, "c2": coverage.faults_c2, "c3": coverage.faults_c3,
            "c4": coverage.faults_c4, "counted": coverage.counted(),
        },
        "uncovered_units": uncovered, "c3": c3,
        "card_source": {"path": path, "cards": run.snapshot_cards},
    }), inputs)
}

/// #94 S01's named inputs: every one is optional, and an input that was named but cannot be read
/// is an error rather than a silent absence.
struct Inputs {
    baseline: Option<measures::Baseline>,
    concept: Option<measures::Concept>,
    run: Option<measures::Input>,
    sheet: Value,
}

fn read_inputs(p: &Params, graph_cards: &[&Value], identity: &Value, revision: u64) -> Result<Inputs> {
    let baseline = if p.baseline.trim().is_empty() {
        None
    } else {
        let dir = std::path::Path::new(&p.baseline);
        let report_path = if dir.is_dir() { dir.join("audit.json") } else { dir.to_path_buf() };
        if !report_path.is_file() {
            bail!("the baseline report `{}` does not exist", report_path.display());
        }
        let report = util::read_json(&report_path)?;
        if report["scope"].as_str().is_none() || report["workspace"].is_null() {
            bail!("`{}` is not an audit report: it names no scope or Workspace", report_path.display());
        }
        // A baseline from another archive, or from a later revision, cannot define what is new.
        if let Some(id) = report["baseline"]["evidence"]["archive"]["id"].as_str()
            && !id.is_empty()
            && id != field(identity, "id")
        {
            bail!("the baseline report `{}` measures another archive", report_path.display());
        }
        if let Some(before) = report["archive_revision"].as_u64()
            && before > revision
        {
            bail!("the baseline report `{}` is at revision {before}, later than this read's {revision}", report_path.display());
        }
        let beside = report_path.parent().unwrap_or(std::path::Path::new(".")).join("audit-addresses.txt");
        let (addresses, addresses_sha256) = if beside.is_file() {
            let bytes = std::fs::read(&beside).with_context(|| format!("failed to read {}", beside.display()))?;
            let hash = crate::canon::sha256_hex(&bytes);
            let text = std::str::from_utf8(&bytes).with_context(|| format!("invalid UTF-8 in {}", beside.display()))?;
            let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
            let known = text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned).collect();
            (Some(known), Some(hash))
        } else {
            (None, None)
        };
        let sources = report["baseline"]["sources"].as_object().map(|_| report["baseline"]["sources"].clone());
        Some(measures::Baseline { path: report_path.display().to_string(), report, addresses, addresses_sha256, sources })
    };
    let concept = if p.concept_report.trim().is_empty() {
        None
    } else {
        let dir = std::path::Path::new(&p.concept_report);
        let review_path = if dir.is_dir() { dir.join("concept-review.json") } else { dir.to_path_buf() };
        if !review_path.is_file() {
            bail!("the concept report `{}` does not exist", review_path.display());
        }
        let review = util::read_json(&review_path)?;
        if review["report_id"].as_str().is_none_or(str::is_empty) {
            bail!("`{}` is not a concept review: it names no report id", review_path.display());
        }
        let decisions_path = if !p.decisions.trim().is_empty() {
            std::path::PathBuf::from(&p.decisions)
        } else if dir.is_dir() {
            dir.join("decision.json")
        } else {
            std::path::PathBuf::new()
        };
        let decisions = if !decisions_path.as_os_str().is_empty() && decisions_path.is_file() {
            let json = util::read_json(&decisions_path)?;
            Some(measures::Input { path: decisions_path.display().to_string(), json })
        } else {
            None
        };
        Some(measures::Concept { review: measures::Input { path: review_path.display().to_string(), json: review }, decisions })
    };
    let run = if p.run_report.trim().is_empty() {
        None
    } else {
        let dir = std::path::Path::new(&p.run_report);
        let path = if dir.is_dir() { dir.join("run-report.json") } else { dir.to_path_buf() };
        if !path.is_file() {
            bail!("the run report `{}` does not exist", path.display());
        }
        let json = util::read_json(&path)?;
        if !json["usage"].is_object() {
            bail!("`{}` is not a run report: it records no usage", path.display());
        }
        Some(measures::Input { path: path.display().to_string(), json })
    };
    let addresses = if p.task_sheet.trim().is_empty() { HashSet::new() } else {
        graph_cards.iter().map(|card| field(card, "address")).collect()
    };
    let sheet = measures::task_sheet(&p.task_sheet, &addresses)?;
    Ok(Inputs { baseline, concept, run, sheet })
}

/// The agent Workspace's accepted register entries, every page of them (#94 S01, P8).
fn read_register(zt: &mut Zt) -> Result<Value> {
    const PAGE: i64 = 1000;
    let mut page = zt.call("get_register", json!({ "workspace": "agent", "entry_offset": 0, "entry_limit": PAGE }))?;
    let mut last = 0i64;
    while let Some(next) = page["entry_next_offset"].as_i64() {
        if next <= last {
            bail!("incomplete audit register: the page cursor did not advance from {last}");
        }
        last = next;
        let more = zt.call("get_register", json!({ "workspace": "agent", "entry_offset": next, "entry_limit": PAGE }))?;
        let rows = more["entries"].as_array().cloned().unwrap_or_default();
        page["entries"].as_array_mut().context("incomplete audit register: entries")?.extend(rows);
        page["entry_next_offset"] = more["entry_next_offset"].clone();
    }
    Ok(page)
}

fn read_hubs_and_broken(zt: &mut Zt) -> Result<(Value, Vec<Value>, Vec<Value>)> {
    let hubs = zt.call("list_hubs", json!({"workspace": "agent"}))
        .context("incomplete audit hub read")?;
    let mut broken_read = zt.call("list_broken_links", json!({"workspace": "agent"}))
        .context("incomplete audit Broken link read")?;
    let broken = std::mem::take(broken_read["broken"].as_array_mut()
        .context("incomplete audit Broken link list")?);
    let hub_entries = hubs["hubs"].as_array().context("incomplete audit hub data")?;
    if !hubs["missing"].is_array() || !hubs["counts"].is_object() {
        bail!("incomplete audit hub data");
    }
    // #94 S01: each hub's parsed report supplies its lines and unreached count.
    let hub_reports = hub_entries.iter()
        .map(|hub| {
            let at = field(hub, "address");
            let report = zt.call("get_hub", json!({ "at": at })).with_context(|| format!("incomplete audit hub `{at}`"))?;
            if report["lines"].is_array() && report["unreached_count"].is_number() {
                Ok(report)
            } else {
                bail!("incomplete audit hub `{at}`: missing lines or unreached count")
            }
        })
        .collect::<Result<_>>()?;
    Ok((hubs, hub_reports, broken))
}

/// `zt-digest audit`.
pub fn cli(argv: &[String]) -> Result<i32> {
    let params = [
        "CitationKey", "Out", "MaxSentences", "MaxChars", "MaxSteps", "Throttle", "Chunk", "Sample", "OrphanTargets", "SampleSeed", "Baseline",
        "ConceptReport", "Decisions", "RunReport", "TaskSheet",
    ];
    let a = Args::parse(&util::bind_positional(argv, &params)?, &params, &["SkipModels"])?;
    // Accept existing wrappers' integer options. The bulk path owns its
    // server-limited chunk size and always uses this command's one client.
    let _legacy_read_options = (a.int_or("Throttle",1)?,a.int_or("Chunk",200)?);
    let p = Params {
        citation_key: a.str("CitationKey"),
        orphan_targets: a.str("OrphanTargets"),
        out: a.required("Out")?,
        max_sentences: a.int_or("MaxSentences", 12)?,
        max_chars: a.int_or("MaxChars", 400)?,
        max_steps: a.int_or("MaxSteps", 6)?,
        sample: a.int_or("Sample", 15)?,
        skip_models: a.flag("SkipModels"),
        sample_seed: a.int_or("SampleSeed", 1)?,
        baseline: a.str("Baseline"),
        concept_report: a.str("ConceptReport"),
        decisions: a.str("Decisions"),
        run_report: a.str("RunReport"),
        task_sheet: a.str("TaskSheet"),
    };
    let mut zt = crate::zt::start()?;
    let outcome = run(&mut zt, &p, &mut |line| {
        let _ = util::print_line(line);
    })?;
    util::print_line(&ps::json_compact(&outcome.summary))?;
    Ok(0)
}


/// Whether a model reads on its own: no open closure, forward or unanchored fault (and, at concept
/// level, nothing beyond its level), and no placeholder left in its head or any part. An unwritten
/// skeleton is never self-sufficient (docs/math-digest-redesign-proposal.md, Bug C).
pub(crate) fn model_self_sufficient(m: &Value) -> bool {
    let b = &m["build"];
    let n = |k: &str| ps_count(&b[k]) as i64;
    let open = n("closure") + n("forward") + n("unanchored") + if eq(&field(m, "level"), "concept") { n("beyond_level") } else { 0 };
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let unwritten = crate::report::is_placeholder(&text(&m["head"], "title"), &text(&m["head"], "body"))
        || ps_items(&m["parts"]).iter().any(|p| crate::report::is_placeholder(&text(p, "title"), &text(p, "body")));
    open == 0 && !unwritten
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_snapshot_requires_the_entire_key_and_clears_with_the_pool() {
        let key = GlobalAuditKey {
            archive_identity: json!({"id": "original", "path": "archive"}),
            archive_revision: 7,
            check_contract: json!({"policy_hash": "original"}),
            scope_mode: "literature".into(),
        };
        let snapshot = Arc::new(GlobalAuditSnapshot::default());
        let seed = || GLOBAL_AUDIT_SNAPSHOT.with(|slot| {
            *slot.borrow_mut() = Some((key.clone(), Arc::clone(&snapshot)));
        });
        seed();
        assert!(Arc::ptr_eq(&snapshot, &global_snapshot(&key).unwrap()));
        for different in [
            GlobalAuditKey { archive_identity: json!({"id": "replacement", "path": "archive"}), ..key.clone() },
            GlobalAuditKey { archive_revision: 8, ..key.clone() },
            GlobalAuditKey { check_contract: json!({"policy_hash": "updated"}), ..key.clone() },
            GlobalAuditKey { scope_mode: "open".into(), ..key.clone() },
        ] {
            assert!(global_snapshot(&different).is_none(), "{different:?}");
        }
        for clear in [clear_global_snapshot, crate::zt::evict_pooled, crate::zt::drain_batch_pool] {
            seed();
            clear();
            assert!(global_snapshot(&key).is_none());
        }
    }

    #[test]
    fn scoped_graph_overlays_in_order_without_mutating_base_rows() {
        let base = [
            json!({"address": "Book/1", "title": "original", "excerpt": "original", "body": "original"}),
            json!({"address": "Other/1", "title": "original", "excerpt": "original", "term": "original", "body": "original"}),
            json!({"address": "Book/2", "type": "cited", "restatement": false, "body": "original"}),
            json!({"address": "~1", "kind": "connection"}),
            json!({"address": "Other/2", "title": "untouched Term"}),
            json!({"address": "Book/3", "title": "raw title", "restatement": false}),
        ];
        let original = base.clone();
        let positions = base.iter().enumerate().map(|(i, row)| (field(row, "address"), i)).collect();
        let endpoints = [
            json!({"address": "Book/1", "title": "endpoint", "excerpt": "endpoint"}),
            json!({"address": "Other/1", "title": "endpoint", "excerpt": "endpoint", "edge": "side"}),
        ];
        let facts = WorkspaceFacts {
            structure_candidates: vec![
                json!({"address": "Book/1", "title": "candidate", "excerpt": "candidate", "term": "candidate"}),
                json!({"address": "Other/1", "title": "candidate", "excerpt": "candidate", "term": "candidate", "body": "candidate", "links": ["Book/1"]}),
                json!({"address": "Book/3", "links": ["Book/2"]}),
            ],
            prose_structure_addresses: vec!["Book/1".into(), "Other/1".into()],
            named_term_addresses: vec!["Book/1".into(), "Other/1".into(), "Other/2".into()],
            cited_list_addresses: vec!["Book/1".into(), "Other/1".into(), "Book/2".into(), "Book/3".into()],
            ..WorkspaceFacts::default()
        };
        let full = [
            json!({"address": "Book/1", "title": "full", "body": "full"}),
            json!({"address": "Book/2", "type": "cited", "restatement": false, "body": "cited body"}),
            json!({"address": "Book/3", "title": "full without a body overlay", "body": "full prose"}),
        ];
        let workspace = facts.bake(&base, &positions).unwrap();
        let overrides = scoped_graph(&base, &positions, &full, &endpoints, &workspace).unwrap();
        assert_eq!(overrides.len(), 4);
        let graph = workspace.graph_rows(&base, &overrides);
        let expected = json!([
            {"address": "Book/1", "title": "full", "excerpt": "candidate", "body": "full", "term": "candidate"},
            {"address": "Other/1", "title": "candidate", "excerpt": "本卡是《》的结构卡", "term": "x", "body": "| 编号 | 文献 |", "edge": "side", "links": ["Book/1"]},
            {"address": "Book/2", "type": "cited", "restatement": false, "body": "cited body"},
            {"address": "~1", "kind": "connection"},
            {"address": "Other/2", "title": "untouched Term", "term": "x"},
            {"address": "Book/3", "title": "full without a body overlay", "restatement": false, "links": ["Book/2"]},
        ]);
        assert_eq!(serde_json::to_string(&graph).unwrap(), expected.to_string());
        assert!(std::ptr::eq(graph[3], &base[3]));
        assert!(std::ptr::eq(graph[4], &workspace.global_rows[&4]));
        assert_eq!(base, original);
    }

    #[test]
    fn audit_batches_by_tree_and_preserves_head_order_with_or_without_bulk_support() {
        let heads = ["Beta/2", "Alpha/1", "Beta/1"];
        let identity = json!({"id": "archive"});
        let model = |at: &str| json!({"head": {"address": at}, "parts": [], "build": {}});
        for bulk_supported in [true, false] {
            let mut calls = Vec::new();
            let models = read_audit_models(&heads, 7, &identity, true, |tool, args| {
                calls.push((tool.to_owned(), args.clone()));
                if tool == "get_model" {
                    let mut report = model(args["at"].as_str().unwrap());
                    report["archive_revision"] = json!(7);
                    report["archive_identity"] = identity.clone();
                    return Ok(model_reply(report));
                }
                if !bulk_supported {
                    return Ok(json!({"error": {"code": -32602, "message": "unknown tool `get_tree_models`"}}));
                }
                let models: Vec<_> = args["heads"].as_array().unwrap().iter()
                    .map(|at| model(at.as_str().unwrap())).collect();
                Ok(model_reply(json!({"archive_revision": 7, "archive_identity": identity,
                    "models": models, "missing": [], "complete": true})))
            }).unwrap();
            let expected = heads.map(|at| {
                let mut report = model(at);
                if !bulk_supported {
                    report["archive_revision"] = json!(7);
                    report["archive_identity"] = identity.clone();
                }
                report
            });
            assert_eq!(models.as_slice(), expected.as_slice());
            let beta = ("get_tree_models".to_owned(), json!({"tree": "Beta", "heads": ["Beta/2", "Beta/1"]}));
            if bulk_supported {
                assert_eq!(calls, [beta, ("get_tree_models".to_owned(), json!({"tree": "Alpha", "heads": ["Alpha/1"]}))]);
            } else {
                let expected = std::iter::once(beta)
                    .chain(heads.map(|at| ("get_model".to_owned(), json!({"at": at}))))
                    .collect::<Vec<_>>();
                assert_eq!(calls, expected);
            }
        }
    }

    fn model_reply(value: Value) -> Value {
        json!({"result": {"structuredContent": value}})
    }

    #[test]
    fn audit_refuses_model_views_without_the_expected_identity() {
        let expected = json!({"id": "archive"});
        let model = json!({"head": {"address": "Book/1"}, "parts": [], "build": {}});
        for bulk_supported in [true, false] {
            for identity in [None, Some(json!({"id": "other"}))] {
                let result = read_audit_models(&["Book/1"], 7, &expected, true, |tool, _| {
                    let mut view = match tool {
                        "get_tree_models" if bulk_supported => json!({"archive_revision": 7,
                            "models": [model], "missing": [], "complete": true}),
                        "get_tree_models" => return Ok(json!({"error": {"code": -32602,
                            "message": "unknown tool `get_tree_models`"}})),
                        "get_model" => model.clone(),
                        _ => panic!("unexpected tool {tool}"),
                    };
                    if let Some(identity) = &identity {
                        view["archive_identity"] = identity.clone();
                    }
                    Ok(model_reply(view))
                });
                assert!(util::is_changing_view(&result.unwrap_err()));
            }
        }
    }

    #[test]
    fn audit_shrinks_model_reads_on_limits_and_refuses_a_changed_revision() {
        let addresses: Vec<String> = (1..=257).map(|index| format!("Book/{index}")).collect();
        let heads: Vec<&str> = addresses.iter().map(String::as_str).collect();
        for (last_revision, last_identity) in [(7, "archive"), (8, "archive"), (7, "other")] {
            let mut widths = Vec::new();
            let result = read_audit_models(&heads, 7, &json!({"id": "archive"}), true, |tool, args| {
                assert_eq!(tool, "get_tree_models");
                let chunk = args["heads"].as_array().unwrap();
                widths.push(chunk.len());
                if chunk.len() > 128 {
                    return Ok(json!({"result": {"isError": true, "structuredContent": {
                        "error": "reply limit", "code": "read_limit", "limit_kind": "reply_bytes",
                    }}}));
                }
                let (revision, identity) = if chunk[0] == "Book/257" { (last_revision, last_identity) } else { (7, "archive") };
                let models: Vec<_> = chunk.iter().map(|at| json!({
                    "head": {"address": at}, "parts": [], "build": {},
                })).collect();
                Ok(model_reply(json!({"archive_revision": revision, "archive_identity": {"id": identity}, "models": models, "missing": [], "complete": true})))
            });
            assert_eq!(widths, [256, 128, 128, 1]);
            if last_revision == 7 && last_identity == "archive" {
                let models = result.unwrap();
                let observed: Vec<&str> = models.iter().map(|m| m["head"]["address"].as_str().unwrap()).collect();
                assert_eq!(observed, heads);
            } else {
                assert!(util::is_changing_view(&result.unwrap_err()));
            }
        }
    }

    #[test]
    fn an_unwritten_model_is_never_self_sufficient() {
        // thompson1914calculus: the audit printed `Not self-sufficient: 0 of 225` over 158 skeletons.
        let clean = json!({"closure":[],"forward":[],"unanchored":[],"beyond_level":[]});
        let skeleton = json!({"level":"formal","build":clean,"head":{"title":"4.1 幂法则：待写","body":"**陈述**：待写。"},"parts":[]});
        assert!(!model_self_sufficient(&skeleton));
        let part_left = json!({"level":"formal","build":clean,"head":{"title":"幂法则","body":"**陈述**：……"},"parts":[{"title":"证明","body":"待写"}]});
        assert!(!model_self_sufficient(&part_left));
        let written = json!({"level":"formal","build":clean,"head":{"title":"幂法则","body":"**陈述**：若 $y=x^n$……"},"parts":[{"title":"证明","body":"展开 $(x+dx)^n$……"}]});
        assert!(model_self_sufficient(&written));
        let open = json!({"level":"formal","build":{"closure":[{"fix":"x"}],"forward":[],"unanchored":[],"beyond_level":[]},"head":{"title":"幂法则","body":"写好了"},"parts":[]});
        assert!(!model_self_sufficient(&open));
    }

    #[test]
    fn an_audit_inside_a_step_reads_again_while_another_run_writes() {
        // hickey2012wine (2026-11-11): the skeleton apply's audit saw the revision change once and failed.
        let mut calls = 0;
        let got: Result<u32> = run_rereading_with(&[0, 0], |_| {}, || {
            calls += 1;
            if calls < 3 { anyhow::bail!("incomplete audit inputs: changing read view") } else { Ok(7) }
        });
        assert_eq!(got.unwrap(), 7);
        assert_eq!(calls, 3);
    }

    #[test]
    fn a_captioned_alt_shows_its_figure_label() {
        assert_eq!(alt_labels("![图 1.1：增值税的传播](artifact:aa)\n![图 1.1（续）：图例](artifact:bb)"), vec!["1.1"]);
        assert_eq!(alt_labels("![图 2.C.1、2.C.2](artifact:cc)"), vec!["2.C.1", "2.C.2"]);
        assert_eq!(alt_labels("![图 IV](artifact:dd) ![](artifact:ee)"), vec!["IV"]);
    }

    #[test]
    fn figure_names_follow_the_dotnet_pattern() {
        assert_eq!(figure_labels("见图 2–3 与图 I.1。"), vec!["2-3", "I.1"]);
        assert_eq!(figure_labels("见图 2.C.1 与图3，图 IV 和图十二。"), vec!["2.C.1", "3", "IV", "十二"]);
        // A label followed by a dot, a Latin letter, or a Han character after a Chinese numeral is no name.
        // (Checked against [regex]::Matches in pwsh: only `X`, a Roman numeral, is a name here.)
        assert_eq!(figure_labels("图 2.1. 图 3a 图三角 图X"), vec!["X"]);
        assert_eq!(figure_labels("图2.1：说明"), vec!["2.1"]);
    }

    fn bridge_fixture() -> (Vec<Value>, Vec<Value>) {
        let trees = vec![
            json!({ "tree": "New2026", "kind": "literature", "workspace": "agent" }),
            json!({ "tree": "Old2020", "kind": "literature", "workspace": "agent" }),
            json!({ "tree": "Lone2030", "kind": "literature", "workspace": "agent" }),
        ];
        let card = |address: &str, tree: &str, links: Value, kinds: Value| {
            json!({ "address": address, "tree": tree, "kind": "regular", "type": "idea", "workspace": "agent", "title": "观点", "links": links, "kinds": kinds })
        };
        let cards = vec![
            json!({ "address": "New2026", "tree": "New2026", "kind": "literature", "type": "idea", "workspace": "agent", "links": [], "kinds": {} }),
            card("New2026/1", "New2026", json!([]), json!({})),
            card("New2026/1|a", "New2026", json!(["Old2020/1|a", "New2026"]), json!({ "Old2020/1|a": "corresponds" })),
            card("Old2020/1", "Old2020", json!([]), json!({})),
            card("Old2020/1|a", "Old2020", json!(["Old2020"]), json!({})),
            card("Lone2030/1", "Lone2030", json!([]), json!({})),
            card("Lone2030/1|a", "Lone2030", json!(["Lone2030"]), json!({})),
        ];
        (trees, cards)
    }

    // The assertion of bridge-planning.tests.ps1 that made a get_tree read fail through a fake
    // helper ("incomplete external reads leave semantic isolation unknown rather than true"):
    // the Rust audit reads through its own `zt mcp`, so the seam is gone and the rule is tested here.
    #[test]
    fn an_incomplete_read_leaves_the_island_unknown() {
        let (trees, cards) = bridge_fixture();
        let index = book_of::book_index(&trees, &cards);
        let read = [Some(json!({ "cards": [] })), None, Some(json!({ "cards": [] }))];
        let complete = read.iter().all(Option::is_some) && read.len() == trees.len();
        assert!(!complete);
        let graph: Vec<&Value> = cards.iter().collect();
        let promoted = HashMap::new();
        let b = bridge_counts(&graph, None, &promoted, &index, complete, "New2026");
        assert_eq!(b["complete"], json!(false));
        assert!(b["island"].is_null());
        // The same graph read in full: one Bridge out of New2026, one into Old2020, and Lone2030 is an island.
        let b = bridge_counts(&graph, None, &promoted, &index, true, "New2026");
        assert_eq!(b["out"]["books"]["Old2020"], json!(1));
        assert_eq!(b["island"], json!(false));
        assert_eq!(bridge_counts(&graph, None, &promoted, &index, true, "Old2020")["in"]["books"]["New2026"], json!(1));
        let lone = bridge_counts(&graph, None, &promoted, &index, true, "Lone2030");
        assert_eq!(lone["island"], json!(true));
        assert!(lone["peers"].as_i64().unwrap() > 0);
        // A book alone: no peers, so not an island.
        let alone: Vec<Value> = cards.iter().filter(|c| field(c, "tree") == "Lone2030").cloned().collect();
        let index = book_of::book_index(&trees, &alone);
        let graph: Vec<&Value> = alone.iter().collect();
        let b = bridge_counts(&graph, None, &promoted, &index, true, "Lone2030");
        assert!(b["island"].is_null());
        assert_eq!(b["peers"], json!(0));
    }

    #[test]
    fn scoped_bridges_equal_global_bridges() {
        let (mut trees, mut cards) = bridge_fixture();
        let source = "New2026/1|a";
        let mut add = |at: &str, tree: &str, workspace: &str, title: &str, links: Value, kinds: Value| {
            cards.push(json!({"address": at, "tree": tree, "workspace": workspace,
                "kind": "regular", "type": "idea", "title": title, "links": links, "kinds": kinds}));
        };
        add("Old2020/2", "Old2020", "agent", "Second anchor", json!([]), json!({}));
        add("Old2020/3", "Old2020", "agent", "Third anchor", json!([]), json!({}));
        add("Old2020/1|b", "Old2020", "agent", "Contents",
            json!([source, "Old2020/1", "Old2020/2", "Old2020/3"]), json!({source: "corresponds"}));
        add("Old2020/2|a", "Old2020", "agent", "Notation", json!([source]), json!({source: "corresponds"}));
        add("Old2020/3|a", "Old2020", "agent", "Reference", json!([source]), json!({source: "refers"}));
        add("Human1999/1|a", "Human1999", "human", "Human peer", json!([source]), json!({source: "corresponds"}));
        add("0/1", "0", "agent", "Topic peer", json!([source]), json!({source: "contrasts"}));
        add("0/2", "0", "agent", "Register part", json!([source]), json!({source: "corresponds"}));
        add("0/3", "0", "agent", "Unkinded peer", json!([source]), json!({}));
        let structure = cards.iter_mut().find(|c| c["address"] == "Old2020/1|b").unwrap();
        structure["parent"] = json!("Old2020/1");
        structure["edge"] = json!("side");
        trees.push(json!({"tree":"Human1999", "kind":"literature", "workspace":"human"}));
        trees.push(json!({"tree":"0", "kind":"topic", "workspace":"agent"}));
        for tree in &mut trees {
            tree["cards"] = json!(cards.iter().filter(|card| card["tree"] == tree["tree"]).map(|card| {
                let mut title = card.clone();
                for field in ["links", "kinds", "parent", "edge"] {
                    title.as_object_mut().unwrap().remove(field);
                }
                title
            }).collect::<Vec<_>>());
        }
        let mut edges = Vec::new();
        for card in &cards {
            let from = field(card, "address");
            for to in str_list(&card["links"]) {
                if from == source || to == source {
                    edges.push(json!({"source": from, "target": to, "kind": card["kinds"][&to]}));
                }
            }
        }
        edges.push(edges[0].clone());
        let full = cards.iter().filter(|c| c["tree"] == "New2026").cloned().collect::<Vec<_>>();
        let facts = WorkspaceFacts {
            structure_candidates: vec![json!({
                "address": "Old2020/1|b", "tree": "Old2020", "parent_address": "Old2020/1", "edge": "side",
                "links": [source, "Old2020/1", "Old2020/2", "Old2020/3"],
            })],
            ..WorkspaceFacts::default()
        };
        let parts = HashSet::from(["0/2".to_owned()]);
        let global = book_of::book_index_with_parts(&trees, &cards, &parts);
        let (base_rows, positions) = flatten_title_rows(&mut trees);
        let workspace = facts.bake(&base_rows, &positions).unwrap();
        let overrides = scoped_graph(&base_rows, &positions, &full, &[], &workspace).unwrap();
        let metadata = workspace.graph_rows(&base_rows, &overrides);
        let scoped = book_of::book_index_with_parts(&trees, &metadata, &parts);
        assert_eq!(global.category, scoped.category);
        assert_eq!(global.book_of, scoped.book_of);
        let promoted = HashMap::new();
        let actual = bridge_counts(&metadata, Some(&edges), &promoted, &scoped, true, "New2026");
        let graph: Vec<&Value> = cards.iter().collect();
        let expected = bridge_counts(&graph, None, &promoted, &global, true, "New2026");
        assert_eq!(ps::json_compact(&actual), ps::json_compact(&expected));
        assert_eq!(actual["out"], json!({"books":{"Old2020":1}, "human":0, "unattributed":0}));
        assert_eq!(actual["in"], json!({"books":{}, "human":1, "unattributed":1}));
        assert_eq!(actual["peers"], 6);
        assert_eq!(actual["island"], false);
    }

    #[test]
    fn failed_sidecar_fence_leaves_old_evidence_and_no_partial_output() {
        let out = tempfile::tempdir().unwrap();
        let old = out.path().join("audit.json");
        std::fs::write(&old, "old").unwrap();
        let files = [("audit-cards.json", "cards"), ("audit.json", "new")];
        let refused = publish_sidecars(out.path(), &files, || bail!("changing read view"));
        assert!(refused.is_err());
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 1);
        assert!(publish_sidecars(out.path(), &files, || Ok(())).is_ok());
        assert_eq!(std::fs::read_to_string(old).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(out.path().join("audit-cards.json")).unwrap(), "cards");
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 2);
    }

    #[test]
    fn quantiles_and_tallies() {
        assert_eq!(quantiles(&[5, 1, 3, 2]), json!({ "n": 4, "min": 1, "p25": 1, "median": 2, "p75": 3, "max": 5 }));
        assert_eq!(quantiles(&[]), json!({ "n": 0 }));
        let t = tally(&["idea", "anchor", "idea", "event", "anchor", "idea"].map(String::from));
        assert_eq!(ps::json_compact(&t), r#"{"idea":3,"anchor":2,"event":1}"#);
    }
}
