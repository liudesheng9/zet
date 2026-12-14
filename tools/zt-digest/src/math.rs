//! `zt-digest math`: the port of `scripts/book-digest/math-compiler.ps1`, the deterministic half of
//! the zt-math-digest workflow (docs/math-cards-design.md). DeepSeek writes every Card body and
//! every JSON answer; this tool finds the book's numbered statements, builds the skeleton of every
//! mathematical unit and Theory Card, writes the job files, applies the answers, and checks the
//! result. It never writes Card prose except skeletons, lists, and Links.
//!
//!   index            the statement finder's jobs: one DeepSeek job per -IndexChars of prepared sections,
//!                    each section with numbered lines (files only) -> math\index\jobs.json
//!   index-check      (-Job) the self-check of one finder answer: one fault per line, then `faults: N`
//!   index-apply      every checked answer -> math\index.json, math\index.md (files only)
//!   docs             the math prompt files (each shared instruction file with its math supplement)
//!   skeleton         (-Apply) one unit Model Card per indexed statement, one Theory Card per chapter,
//!                    the group files' unit lists (writes with -Log owned-gNN.txt, -SrcLog src-gNN.txt)
//!   notation         the notation job; notation-apply (-Apply) writes the Book notation table
//!   boundary         one job per -UnitsPerJob units; boundary-apply creates the parts and prints the
//!                    review jobs; boundary-settle deletes each supplied part a review judged wrong
//!   proof            one review job per -UnitsPerJob formal results; proof-apply writes the fixes
//!                    that keep every Link
//!   theory           one job per four Theory Cards; theory-apply rewrites each Theory Card
//!   check            the math rules M0–M21; math-audit.json and math-audit.md in -Out
//!
//! Every step prints compact JSON as its last line. One process holds one `zt mcp`; reads go as
//! `Invoke-Zt` sent them. Writes use the helper or identified archive batches. The instruction files `dsh-math-*.zh.md` are read from,
//! and named in job files as, ZT_DIGEST_SCRIPTS (the forwarder sets it) or the scripts\book-digest
//! folder of the repository this binary was built from.

mod index;
mod source;
mod text;

use crate::args::Args;
use crate::calls;
use crate::ledger::edit_manifests_locked;
use crate::model::read_one;
use crate::ps::{self, CiMap, NL, eq, field, is_in, join, pipe, s, truthy};
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;
use text::{RESULTS, dependency_map, form_zh, order_key, section_of, set_section};

const STEPS: &[&str] = &[
    "index",
    "index-check",
    "index-apply",
    "docs",
    "skeleton",
    "notation",
    "notation-apply",
    "boundary",
    "boundary-check",
    "boundary-apply",
    "boundary-settle",
    "boundary-review-check",
    "proof",
    "proof-apply",
    "proof-repair",
    "proof-check",
    "theory",
    "theory-apply",
    "check",
];
const PARAMS: &[&str] = &["Step", "Staging", "Out", "UnitsPerJob", "Supply", "MainResults", "CoreBudget", "MaxSymbols", "Job", "IndexChars"];

static OK_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+ ok ").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static NOTATION_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(记作|记为|记成|表示|令|设|定义为|denote)").unwrap());
static EXAMPLE_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(例子|example)").unwrap());
static NON_EXAMPLE_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(非例|non-example)").unwrap());
static ROLE_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^假设作用[：:]\s*(H\d+)").unwrap());
static H_LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(H\d+)").unwrap());
static STARTS_H: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^H").unwrap());
static STARTS_C: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^C").unwrap());
static PROOF_BODY_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(证明|推导|前提)").unwrap());
static SUPPLIED_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)补：书中未给").unwrap());
static COUNTER_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^反例").unwrap());
// The steps the proof review owns: the proof plan, each 证明 step and the conclusion. Premises are its context and
// derivations are the compiler's independent reviewer's (dsh-math-proof-review.zh.md; thompson pilot, 2026-11-22).
static PROOF_STEP_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(证明|结论|proof|conclusion)").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)\]\]").unwrap());
static TODO_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)（待写）$").unwrap());
static NOTATION_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^符号表").unwrap());
static M5_FACET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(证明|推导|结论|假设作用|proof|derivation|conclusion|hypothesis)").unwrap());
static PLAN_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(证明思路|proof plan)").unwrap());
static METHODS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)直接|反证|逆否|归纳|构造|分情形|对角线|direct|contradiction|contrapositive|induction|construction|cases|diagonal").unwrap()
});
static CONTRAST_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(反例|非例|例子)").unwrap());
static MARKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)（补：书中(未给|略去|未写)）").unwrap());
static EXERCISE_FACET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(习题|exercise)").unwrap());
static ANSWER_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?im)^##\s*答案").unwrap());
static IDEA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)\*\*思路\*\*[：:]?(.*?)(\n\s*\n|\*\*|$)").unwrap());
static INLINE_MATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$[^$]*\$").unwrap());
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[。！？]").unwrap());
static SEE_ALSO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[（(]\s*另见\s*(?:\[\[[^\]]+\]\](?:\s*[、,，和与]\s*\[\[[^\]]+\]\])*)\s*[）)]").unwrap());
static LOCATOR_SPAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:sections/)?([A-Za-z0-9_.-]+\.md):(\d+)(?:-(\d+))?").unwrap());

struct Params {
    step: String,
    staging: String,
    out: String,
    units_per_job: i64,
    supply: String,
    main_results: i64,
    max_symbols: i64,
    job: String,
    index_chars: i64,
    apply: bool,
}

struct Compiler {
    p: Params,
    zt: Option<Zt>,
    manifest: Value,
    key: String,
    title: String,
    work: String,
}

/// What the proof review owes one indexed unit.
#[derive(Debug)]
pub(crate) enum ProofDecision {
    /// Review these main-line premise, proof and conclusion steps.
    Review(Vec<Value>),
    /// The unit owes no proof review: not a result, a concept-level result, or a result the
    /// source states without proof.
    Skip,
    /// The source proves the result and the unit holds no proof step (or was never built): an
    /// obligation the run must meet, never an empty queue (docs/math-digest-redesign-proposal.md, Bug C).
    Unmet(String),
}

/// The proof obligation of one indexed unit (`units.json` entry) given its current model read.
pub(crate) fn proof_decision(unit: &Value, model: &Value) -> ProofDecision {
    if !is_in(&field(unit, "form"), RESULTS) {
        return ProofDecision::Skip;
    }
    // The source proves it: a proof inline or elsewhere in these chapters (the projection's status,
    // P1a), or, in an older record, a proof line in the statement's section.
    let proved_at = unit["proof"].as_i64().unwrap_or(0);
    let status = field(unit, "proof_status");
    let proved = matches!(status.as_str(), "inline" | "deferred_in_slice") || (status.is_empty() && proved_at > 0);
    if !truthy(model) || model["head"].is_null() {
        let at = if field(unit, "proof_at").is_empty() { format!("line {proved_at}") } else { field(unit, "proof_at") };
        return if proved {
            ProofDecision::Unmet(format!("the source proves it from {at}; the unit was never built"))
        } else {
            ProofDecision::Skip
        };
    }
    if !eq(&field(model, "level"), "formal") {
        return ProofDecision::Skip;
    }
    let main: Vec<Value> = pipe(&model["build"]["order"]).into_iter().filter(|o| eq(&field(o, "line"), "main")).cloned().collect();
    let steps: Vec<Value> = main.iter().filter(|o| PROOF_STEP_FACET.is_match(&field(o, "facet"))).cloned().collect();
    // Premises, a plan and a conclusion frame a proof; only a 证明 or 推导 step is one.
    let proves = main.iter().any(|st| {
        let facet = field(st, "facet");
        let lower = facet.to_lowercase();
        (facet.starts_with("证明") && !PLAN_FACET.is_match(&facet))
            || facet.starts_with("推导")
            || (lower.starts_with("proof") && !lower.starts_with("proof plan"))
            || lower.starts_with("derivation")
    });
    if proves && !steps.is_empty() {
        ProofDecision::Review(steps)
    } else if proves {
        // A bare derivation proves the result; the compiler's reviewer has checked it.
        ProofDecision::Skip
    } else if proved_at > 0 {
        ProofDecision::Unmet(format!("the source proves it from line {proved_at}; the unit has no proof step"))
    } else {
        ProofDecision::Skip
    }
}

/// Whether a unit may take boundary work: its model is built and its head is written. Examples and
/// contrasts never go onto a 待写 skeleton (docs/math-digest-redesign-proposal.md, Bug C).
pub(crate) fn boundary_ready(model: &Value) -> bool {
    truthy(model)
        && truthy(&model["math"])
        && !crate::report::is_placeholder(&field(&model["head"], "title"), &field(&model["head"], "body"))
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

/// One instruction file of the scripts folder.
fn script_path(name: &str) -> String {
    join(&scripts_dir(), name)
}

/// `Read-Json`: ConvertFrom-Json -AsHashtable (keys keep their case; an empty file is $null).
fn read_json(path: &str) -> Result<Value> {
    let raw = util::read_text(path)?;
    ps::parse_json(&raw).map_err(|e| anyhow::anyhow!("Conversion from JSON failed with error: {e}"))
}

fn save_json(path: &str, value: &Value) -> Result<()> {
    util::write_text(path, &ps::json_pretty(value))
}

fn out_last(value: &Value) -> Result<()> {
    util::print_line(&ps::json_compact(value))
}

/// `$a -eq [int]$n` with a value read from JSON on the left: a number as a number, text as text.
fn num_eq(v: &Value, n: i64) -> bool {
    match v {
        Value::Number(x) => x.as_i64().map_or_else(|| x.as_f64() == Some(n as f64), |i| i == n),
        Value::String(t) => eq(t, &n.to_string()),
        Value::Bool(b) => i64::from(*b) == n,
        _ => false,
    }
}

/// `"$(if ($u.name) { "（$($u.name)）" })"`.
fn name_part(u: &Value) -> String {
    if truthy(&u["name"]) { format!("（{}）", field(u, "name")) } else { String::new() }
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (k, v) in pairs {
        map.insert(k.to_string(), v);
    }
    Value::Object(map)
}

fn counts(map: &CiMap<i64>) -> Value {
    Value::Object(map.iter().map(|(k, v)| (k.clone(), json!(v))).collect())
}

fn bump(map: &mut CiMap<i64>, k: &str) {
    let n = map.get(k).copied().unwrap_or(0) + 1;
    map.insert(k, n);
}

/// The ownership of a group's passages, as runs of consecutive leaves with one owner (P1a M2.3):
/// `- s01.md 3-5：你写（读书笔记）`, `- s01.md 7-12：定理 1.19 [[k/1|a]]（单元流水线写，你只链接）`.
pub(crate) fn group_ownership(projection: &Value, files: &[String], units: &[Value]) -> String {
    let address_of = |object: &str| units.iter().find(|u| field(u, "object_id") == object).map(|u| (field(u, "id"), field(u, "address")));
    let mut out = String::new();
    for file in files {
        let mut runs: Vec<(String, usize, usize)> = Vec::new();
        for l in ps::list(&projection["leaves"]).into_iter().filter(|l| eq(&field(l, "section"), file) && field(l, "obligation") == "write") {
            let dest = field(l, "destination");
            let owner = if dest.starts_with("narrative:") || dest == "provenance" {
                "你写（读书笔记）".to_string()
            } else if dest.starts_with("exercise:") {
                "你写（习题卡）".to_string()
            } else if let Some(unit) = dest.strip_prefix("unit:") {
                match address_of(unit) {
                    Some((id, at)) if !at.is_empty() => format!("{id} [[{at}]]（单元流水线写，你只链接）"),
                    Some((id, _)) => format!("{id}（单元流水线写，你只链接）"),
                    None => format!("{unit}（单元流水线写，你只链接）"),
                }
            } else if dest == "boilerplate_skip" {
                "不写（版式杂项）".to_string()
            } else {
                format!("{dest}（其他阶段写）")
            };
            let (a, b) = (l["line"].as_u64().unwrap_or(0) as usize, l["end"].as_u64().unwrap_or(0) as usize);
            match runs.last_mut() {
                Some(last) if last.0 == owner => last.2 = last.2.max(b),
                _ => runs.push((owner, a, b)),
            }
        }
        for (owner, a, b) in runs {
            let lines = if a == b { a.to_string() } else { format!("{a}-{b}") };
            out.push_str(&format!("- {file} {lines}：{owner}{NL}"));
        }
    }
    out
}

/// M21 (P1a, docs/math-digest-p1a-design.md §3): every exercise of the settled projection has exactly
/// one endpoint Card in its own chapter's exercise group (the Card whose title opens with its printed
/// label, `1.19：…`), no Card of that group claims a label the chapter does not have, and the Card
/// renders the book faithfully: the question's opening, the printed hint under `**提示**`, the printed
/// answer under `**答案**`, and no answer the book does not print. `cards_of` gives a chapter's
/// exercise-group Cards with their bodies; `lines` reads a staged section's lines.
fn strip_exercise_notes(text: &str) -> String {
    text.lines()
        .filter(|line| {
            let t = line.trim_start();
            !(t.starts_with("（解释）")
                || t.starts_with("(解释)")
                || t.starts_with("（注：")
                || t.starts_with("(注：")
                || t.starts_with("（注:")
                || t.starts_with("(注:")
                || t.starts_with("（注）")
                || t.starts_with("(注)")
                || t.starts_with("来源：")
                || t.starts_with("来源:")
                || t.starts_with("另见 ")
                || t.starts_with("另见[[")
                || t.starts_with("## Reverse links")
                || t.starts_with("依赖 [[")
                || t.starts_with("对照 [[")
                || t.starts_with("对应 [[")
                || t.starts_with("推广 [[")
                || t.starts_with("例示 [[")
                || t.starts_with("反驳 [[")
                || t.starts_with("印证 [["))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether the rendered Card matches the book's printed wording across exercises in the archive.
pub(crate) fn exercise_faults(projection: &Value, cards_of: &dyn Fn(&str) -> Vec<Value>, lines: &dyn Fn(&str) -> Vec<String>) -> Vec<String> {
    // Whitespace, TeX delimiters and the OCR's Markdown line-break backslash never decide fidelity.
    let squeeze = |t: &str| t.trim_end().trim_end_matches('\\').chars().filter(|c| !c.is_whitespace() && *c != '$' && *c != '\\').collect::<String>();
    // The text of one span, its columns kept.
    let span_text = |sp: &Value| -> String {
        let text = lines(&field(sp, "section"));
        let (a, b) = (sp["line"].as_u64().unwrap_or(0) as usize, sp["end"].as_u64().unwrap_or(0) as usize);
        (a..=b)
            .filter(|n| *n >= 1 && *n <= text.len())
            .map(|n| {
                let chars: Vec<char> = text[n - 1].chars().collect();
                let from = if n == a { sp["col"].as_u64().map(|c| c as usize).unwrap_or(0).min(chars.len()) } else { 0 };
                let to = if n == b { sp["end_col"].as_u64().map(|c| c as usize).unwrap_or(chars.len()).min(chars.len()) } else { chars.len() };
                chars[from..to.max(from)].iter().collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // Twelve characters of a passage after its own lead-in (a label, `提示：`, `（解：`, or bracketed `\[提示：...]`).
    let opening_full = |text: &str| -> String {
        let t = squeeze(text);
        let t = t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '*');
        let after_punct = t.trim_start_matches(['。', '.', '；', ';', '，', ',', '[', '【', '（', '(']);
        let has_hint = after_punct.starts_with("提示") || after_punct.starts_with("Hint");
        let bracketed_hint = has_hint && (t.starts_with('[') || t.starts_with('【'));
        let t = if has_hint { after_punct } else { t };
        let res = t
            .trim_start_matches("提示")
            .trim_start_matches("Hint")
            .trim_start_matches(['：', ':', '（', '('])
            .trim_start_matches("解")
            .trim_start_matches(['：', ':']);
        let res = if bracketed_hint { res.trim_end_matches([']', '】']) } else { res };
        res.to_string()
    };
    let opening = |text: &str| -> String { opening_full(text).chars().take(12).collect() };
    let card_source_spans = |card: &Value| -> Vec<(String, usize, usize)> {
        let mut spans = Vec::new();
        let push_from = |text: &str, spans: &mut Vec<(String, usize, usize)>| {
            for cap in LOCATOR_SPAN.captures_iter(text) {
                if let Ok(a) = cap[2].parse::<usize>() {
                    let b = cap.get(3).and_then(|m| m.as_str().parse::<usize>().ok()).unwrap_or(a);
                    spans.push((cap[1].to_string(), a.min(b), a.max(b)));
                }
            }
        };
        let src = field(card, "src");
        if !src.is_empty() {
            push_from(&src, &mut spans);
        }
        for line in field(card, "body").lines() {
            if line.trim_start().starts_with("来源") {
                push_from(line, &mut spans);
            }
        }
        spans
    };
    let span_overlaps_card = |ex: &Value, card: &Value| -> bool {
        let c_spans = card_source_spans(card);
        if c_spans.is_empty() {
            return false;
        }
        ps::list(&ex["statement"]).iter().any(|sp| {
            let sec = field(sp, "section");
            let a = sp["line"].as_u64().unwrap_or(0) as usize;
            let b = sp["end"].as_u64().unwrap_or(a as u64) as usize;
            c_spans.iter().any(|(cs, ca, cb)| ps::eq(cs, &sec) && *ca <= b && a <= *cb)
        })
    };
    let is_unnumbered_exercise_card = |card: &Value| -> bool {
        field(card, "body").contains("**题目**") || field(card, "title").trim_start().starts_with("习题「")
    };
    let objects = ps::list(&projection["objects"]);
    let mut chapters = Vec::new();
    let mut seen_chapters = HashSet::new();
    let mut exercises_by_chapter: HashMap<String, Vec<&Value>> = HashMap::new();
    let mut printed_parts: HashMap<(String, String), Vec<&Value>> = HashMap::new();
    for object in objects {
        let kind = field(object, "kind");
        if kind == "exercise" {
            let chapter = field(&object["key"], "chapter");
            if seen_chapters.insert(chapter.clone()) {
                chapters.push(chapter.clone());
            }
            exercises_by_chapter.entry(chapter).or_default().push(object);
        } else if matches!(kind.as_str(), "hint" | "answer") {
            printed_parts.entry((field(object, "destination"), kind)).or_default().push(object);
        }
    }
    let mut out = Vec::new();
    for chapter in &chapters {
        let cards = cards_of(chapter);
        let ch_exercises = &exercises_by_chapter[chapter];
        let mut numbered = Vec::new();
        let mut labels: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_number: HashMap<String, Vec<usize>> = HashMap::new();
        let mut unnumbered_ex = Vec::new();
        for &exercise in ch_exercises {
            let label = field(&exercise["key"], "label");
            if label.starts_with("after-") || label.starts_with("start-") {
                unnumbered_ex.push(exercise);
                continue;
            }
            let label = source::canonical_exercise_label(chapter, &label).unwrap_or(label);
            let idx = numbered.len();
            let (_, number) = source::exercise_section_and_number(&label);
            by_number.entry(number.to_owned()).or_default().push(idx);
            labels.entry(label.clone()).or_default().push(idx);
            numbered.push((label, exercise));
        }

        let mut hits = vec![Vec::<&Value>::new(); numbered.len()];
        let mut unnumbered_cards = Vec::new();
        let mut unmatched = Vec::new();
        for card in &cards {
            let title = field(card, "title");
            let label = title.contains(['：', ':']).then(|| source::canonical_exercise_label(chapter, &title)).flatten();
            let Some(label) = label else {
                if is_unnumbered_exercise_card(card) {
                    unnumbered_cards.push(card);
                }
                continue;
            };
            let exact = labels.get(&label).map(Vec::as_slice).unwrap_or_default();
            let (section, number) = source::exercise_section_and_number(&label);
            let same_number = by_number.get(number).map(Vec::as_slice).unwrap_or_default();
            let is_bare_alternative = |printed: &str| {
                source::exercise_section_and_number(printed).0.is_some() != section.is_some()
            };
            let overlaps = same_number.iter().copied()
                .filter(|&idx| {
                    let (printed, exercise) = &numbered[idx];
                    (exact.is_empty() || printed == &label || is_bare_alternative(printed))
                        && span_overlaps_card(exercise, card)
                }).collect::<Vec<_>>();
            let aliases;
            let matches = if !overlaps.is_empty() {
                overlaps.as_slice()
            } else if !exact.is_empty() {
                exact
            } else {
                aliases = same_number.iter().copied()
                    .filter(|&idx| is_bare_alternative(&numbered[idx].0)).collect::<Vec<_>>();
                aliases.as_slice()
            };
            if let [idx] = matches {
                hits[*idx].push(card);
            } else {
                unmatched.push((card, Some(label), matches.len() > 1));
            }
        }
        // Give the source locator a chance across the whole chapter once label matches are known.
        // Freeze the available exercises so two Cards claiming the same span still report a conflict.
        unnumbered_cards.retain(|card| {
            if unnumbered_ex.iter().any(|ex| span_overlaps_card(ex, card)) {
                true
            } else {
                unmatched.push((*card, None, false));
                false
            }
        });
        let available_numbered = hits.iter().map(Vec::is_empty).collect::<Vec<_>>();
        let available_unnumbered = unnumbered_ex.iter().copied()
            .filter(|ex| !unnumbered_cards.iter().any(|card| span_overlaps_card(ex, card)))
            .collect::<Vec<_>>();
        for (card, label, ambiguous) in unmatched {
            let overlaps = numbered.iter().enumerate().filter(|(idx, (_, ex))| {
                available_numbered[*idx] && span_overlaps_card(ex, card)
            }).map(|(idx, _)| Some(idx)).chain(
                available_unnumbered.iter().filter(|ex| span_overlaps_card(ex, card)).map(|_| None),
            ).collect::<Vec<_>>();
            let at = field(card, "address");
            match (overlaps.as_slice(), label) {
                ([Some(idx)], _) => hits[*idx].push(card),
                ([None], _) => unnumbered_cards.push(card),
                ([], Some(label)) if !ambiguous => {
                    out.push(format!("[[{at}]] claims exercise {label}, which chapter {chapter} does not print"));
                }
                (_, Some(label)) => out.push(format!("[[{at}]] has an ambiguous exercise label {label} in chapter {chapter}")),
                ([], None) => out.push(format!("[[{at}]] is an unnumbered exercise Card with no matching exercise in chapter {chapter}")),
                (_, None) => out.push(format!("[[{at}]] has an ambiguous exercise source span in chapter {chapter}")),
            }
        }
        let mut matched: Vec<(&Value, &Value)> = Vec::new();
        for ((_, exercise), cards) in numbered.into_iter().zip(hits) {
            let id = field(exercise, "id");
            match cards.as_slice() {
                [one] => matched.push((exercise, *one)),
                [] => out.push(format!("exercise {id} has no Card")),
                many => out.push(format!("exercise {id} has {} Cards: {}", many.len(), many.iter().map(|c| field(c, "address")).collect::<Vec<_>>().join(", "))),
            }
        }
        // Strict 1:1 bijection between unnumbered `after-*` exercises and unclaimed exercise Cards via source locator.
        let mut card_claim_count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut ex_hits: Vec<(&Value, Vec<&Value>)> = Vec::new();
        for ex in &unnumbered_ex {
            let hits: Vec<&Value> = unnumbered_cards.iter().copied().filter(|c| span_overlaps_card(ex, c)).collect();
            for c in &hits {
                *card_claim_count.entry(field(c, "address")).or_insert(0) += 1;
            }
            ex_hits.push((*ex, hits));
        }
        let mut claimed_unnumbered: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (ex, hits) in ex_hits {
            let id = field(ex, "id");
            match hits.as_slice() {
                [one] => {
                    let at = field(one, "address");
                    if card_claim_count.get(&at).copied().unwrap_or(0) > 1 {
                        out.push(format!("exercise {id} [[{at}]] collides with another unnumbered exercise on its source span"));
                    } else {
                        claimed_unnumbered.insert(at);
                        matched.push((ex, *one));
                    }
                }
                [] => out.push(format!("exercise {id} has no Card")),
                many => out.push(format!("exercise {id} has {} Cards: {}", many.len(), many.iter().map(|c| field(c, "address")).collect::<Vec<_>>().join(", "))),
            }
        }
        for c in &unnumbered_cards {
            let at = field(c, "address");
            if !claimed_unnumbered.contains(&at) && card_claim_count.get(&at).copied().unwrap_or(0) == 0 {
                out.push(format!("[[{at}]] is an unnumbered exercise Card with no matching exercise in chapter {chapter}"));
            }
        }
        // Exercises sharing a 12-character prefix still need a distinguishing quote.
        let mut openings = HashMap::new();
        let mut by_opening: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for &exercise in ch_exercises {
            if let Some(statement) = ps::list(&exercise["statement"]).first() {
                let id = field(exercise, "id");
                let own = span_text(statement);
                let full = opening_full(own.split("提示").next().unwrap_or_default());
                let prefix = full.chars().take(12).collect::<String>();
                by_opening.entry(prefix.clone()).or_default().push((id.clone(), full.clone()));
                openings.insert(id, (prefix, full));
            }
        }
        for (ex, card) in matched {
            let id = field(ex, "id");
            let at = field(card, "address");
            // A Term link reads as its label, explicit `(另见 [[...]])` parentheticals stay transparent,
            // and trailing editorial/navigation paragraphs cannot mask an altered field quote.
            let body = SEE_ALSO.replace_all(&crate::term_link::unlinked(&field(card, "body")), "").into_owned();
            let quoted = strip_exercise_notes(&body);
            let q_slice = quoted.split("**提示**").next().unwrap_or(&quoted).split("**答案**").next().unwrap_or(&quoted);
            let h_slice = quoted
                .split_once("**提示**")
                .map(|(_, rest)| rest.split("**答案**").next().unwrap_or(rest))
                .unwrap_or("");
            let a_slice = quoted.split_once("**答案**").map(|(_, rest)| rest).unwrap_or("");
            let flat_q = squeeze(q_slice);
            let flat_h = squeeze(h_slice);
            let flat_a = squeeze(a_slice);
            if let Some((prefix, full)) = openings.get(&id) {
                let mut need_len = 12;
                if prefix.chars().count() == need_len {
                    for (other_id, other) in &by_opening[prefix] {
                        if other_id != &id && other != full {
                            let common = full.chars().zip(other.chars()).take_while(|(a, b)| a == b).count();
                            need_len = need_len.max((common + 1).min(full.chars().count()));
                        }
                    }
                }
                let open: String = full.chars().take(need_len).collect();
                if open.chars().count() >= 6 && !flat_q.contains(&open) {
                    out.push(format!("exercise {id} [[{at}]] does not render the question as the book writes it ({open}…)"));
                }
            }
            let destination = format!("exercise:{id}");
            for (role, heading, what, flat_field) in [
                ("hint", "**提示**", "hint", &flat_h),
                ("answer", "**答案**", "answer", &flat_a),
            ] {
                let printed = printed_parts.get(&(destination.clone(), role.to_string())).map(Vec::as_slice).unwrap_or_default();
                if printed.is_empty() {
                    if role == "answer" && body.contains(heading) {
                        out.push(format!("exercise {id} [[{at}]] writes an answer the book does not print"));
                    }
                    continue;
                }
                if !body.contains(heading) {
                    out.push(format!("exercise {id} [[{at}]] leaves out the book's {what}"));
                    continue;
                }
                for p in printed {
                    let text: String = ps::list(&p["statement"]).into_iter().map(span_text).collect::<Vec<_>>().join("\n");
                    let open = opening(&text);
                    if open.chars().count() >= 6 && !flat_field.contains(&open) {
                        out.push(format!("exercise {id} [[{at}]] does not render the book's {what} ({open}…)"));
                    }
                }
            }
        }
    }
    out
}

/// A bold section heading line of a unit head: `**陈述**`, `**陈述**：` or `**思路**：一句。`. Returns the
/// section name, the heading prefix (through its colon) and the text after it on the same line.
fn section_heading(line: &str) -> Option<(&str, &str, &str)> {
    let t = line.trim_end();
    let rest = t.strip_prefix("**")?;
    let close = rest.find("**")?;
    let name = &rest[..close];
    if name.is_empty() || name.contains('*') {
        return None;
    }
    let after = &rest[close + 2..];
    let inline = after.strip_prefix('：').or_else(|| after.strip_prefix(':'));
    match inline {
        Some(text) => Some((name, &t[..t.len() - text.len()], text.trim())),
        None if after.trim().is_empty() => Some((name, t, "")),
        None => None,
    }
}

/// The unit head with its 陈述 (or 定义) section replaced by `section`: the statement check answers the
/// corrected statement alone (Rudin pilot 2026-11-23). `None` when `section` is a whole head (it holds another
/// section heading) or the head has no statement section; the caller then takes `section` as the whole body.
pub(crate) fn splice_statement(head: &str, section: &str) -> Option<String> {
    const NAMES: [&str; 2] = ["陈述", "定义"];
    let mut given: Vec<String> = section.trim_matches('\n').lines().map(str::to_string).collect();
    // A reviewer that repeats the heading: its own line goes, and text after its colon opens the section.
    if let Some((name, _, inline)) = given.first().and_then(|l| section_heading(l)).map(|(n, p, i)| (n.to_string(), p.to_string(), i.to_string()))
        && NAMES.contains(&name.as_str())
    {
        given.remove(0);
        if !inline.is_empty() {
            given.insert(0, inline);
        }
    }
    if given.iter().any(|l| section_heading(l).is_some()) {
        return None;
    }
    let lines: Vec<&str> = head.lines().collect();
    let start = lines.iter().position(|l| section_heading(l).is_some_and(|(n, _, _)| NAMES.contains(&n)))?;
    let (_, prefix, _) = section_heading(lines[start])?;
    // The section runs to the next heading, the reverse-link block, or the end; blank lines before that stay.
    let mut end = lines[start + 1..]
        .iter()
        .position(|l| section_heading(l).is_some() || l.starts_with("<!-- zt:") || l.starts_with("## ") || l.starts_with("来源："))
        .map(|k| start + 1 + k)
        .unwrap_or(lines.len());
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let mut out: Vec<String> = lines[..start].iter().map(|l| l.to_string()).collect();
    out.push(prefix.to_string());
    out.push(given.join("\n").trim_matches('\n').to_string());
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    let mut text = out.join("\n");
    if head.ends_with('\n') {
        text.push('\n');
    }
    Some(text)
}

/// The SELF-CHECK section of a proof review job file: the job runs the final criteria before it answers.
fn proof_self_check(staging: &str, job: &str) -> String {
    format!(
        "## 自查（SELF-CHECK）{NL}{NL}写完 JSON 文件后运行下面的命令。它按程序写入时的同一套规则检查你的答案：缺判定的地址、不属于本任务的地址、不是 ok 或 fix 的判定，以及会被退回的改写（没有正文、删掉原正文里的链接）。改好后再运行，直到输出 `faults: 0`。{NL}{NL}```{NL}zt-digest math -Step proof-check -Staging \"{staging}\" -Job {job}{NL}```{NL}"
    )
}

/// What the apply does with one `fix` verdict, judged from the Card's current text.
#[derive(Debug, PartialEq)]
pub(crate) enum FixJudgement {
    /// The fix's text already stands in the Card (an earlier round, or the term-link pass since).
    InPlace,
    /// The whole body to write, and the Links it keeps.
    Write { body: String, kept: Vec<String> },
    /// Why the fix is refused, and the Links it drops.
    Refused { why: String, dropped: Vec<String> },
}

/// The one judgement of a proof fix (the owner, 2026-11-23: the criteria a DeepSeek job is given are the final
/// criteria). `proof-apply` acts on it and `proof-check`, the review job's self-check, prints it, so a review sees
/// every refusal before it answers. A head fix carries the corrected 陈述 (or 定义) section alone.
pub(crate) fn judge_fix(current: &str, body: &str, head: bool) -> FixJudgement {
    if body.trim().is_empty() {
        return FixJudgement::Refused { why: "no body".into(), dropped: Vec::new() };
    }
    let new = if head { splice_statement(current, body).unwrap_or_else(|| body.to_string()) } else { body.to_string() };
    if fix_in_place(current, &new) {
        return FixJudgement::InPlace;
    }
    let old = ps::select_unique(LINK.captures_iter(current).map(|m| m[1].to_string()));
    let kept: Vec<String> = LINK.captures_iter(&new).map(|m| m[1].to_string()).collect();
    let dropped: Vec<String> = old.into_iter().filter(|o| !is_in(o, &kept)).collect();
    if !dropped.is_empty() {
        return FixJudgement::Refused { why: format!("drops Links: {}", dropped.join(", ")), dropped };
    }
    FixJudgement::Write { body: new, kept }
}

/// The proof-review judgement with `zt-check` agent-workspace blocking `R`-rule parity (`F1`):
/// checks both Link/splice integrity (`judge_fix`) and the rendered Card (post-splice head or
/// fixed part) before `proof-check` passes or `proof-apply` edits the archive.
pub(crate) fn judge_proof_fix(card: &Value, body: &str, head: bool, form: &str, level: &str) -> Result<FixJudgement> {
    let judgement = judge_fix(&field(card, "body"), body, head);
    let (rendered, kept, in_place) = match judgement {
        FixJudgement::Write { body, kept } => (body, kept, false),
        FixJudgement::InPlace => (field(card, "body"), Vec::new(), true),
        other => return Ok(other),
    };
    let mut entry = json!({
        "address": field(card, "address"),
        "title": field(card, "title"),
        "body": rendered,
        "facet": field(card, "facet"),
        "type": "model",
        "category": if head { "model" } else { "part" },
    });
    if head {
        entry["has_parts"] = json!(true);
    }
    let f = if !form.is_empty() { form.to_string() } else { field(card, "form") };
    if !f.is_empty() {
        entry["form"] = json!(f);
    }
    let l = if !level.is_empty() { level.to_string() } else { field(card, "level") };
    if !l.is_empty() {
        entry["level"] = json!(l);
    }
    let faults = check_rendered_r_faults(&[entry])?;
    if !faults.is_empty() {
        return Ok(FixJudgement::Refused {
            why: format!("zt-check: {}", faults.join(" | ")),
            dropped: Vec::new(),
        });
    }
    if in_place {
        Ok(FixJudgement::InPlace)
    } else {
        Ok(FixJudgement::Write { body: rendered, kept })
    }
}

/// Whether a fix's text already stands in the Card: the same text, or the same once each Term link reads as
/// its label (the term-link pass may wrap words after the fix was written).
pub(crate) fn fix_in_place(current: &str, fix: &str) -> bool {
    !fix.trim().is_empty() && (current == fix || crate::term_link::unlinked(current) == crate::term_link::unlinked(fix))
}

/// The proof reviewers' answer files in apply order: every first answer, then the repair answers
/// (`p-NN.r1.json`), so the verdict a repair gave on an address is the one that stands.
pub(crate) fn proof_answer_order(mut names: Vec<String>) -> Vec<String> {
    names.sort_by_key(|n| (n.contains(".r"), n.to_uppercase()));
    names
}

/// Remove a file when it exists: a failed step must not leave an earlier step's artifact behind.
fn remove_if_present(path: &str) -> Result<()> {
    if ps::exists(path) {
        std::fs::remove_file(path).with_context(|| format!("cannot remove {path}"))?;
    }
    Ok(())
}

/// The prepared sections of a book in prepared group order, each with its group, chapter and lines.
pub(crate) fn prepared_sections(staging: &str, manifest: &Value) -> Result<Vec<index::Section>> {
    let mut out = Vec::new();
    for g in pipe(&manifest["groups"]) {
        for file in pipe(&g["sections"]) {
            let file = s(file);
            let path = join(staging, &format!("sections\\{file}"));
            if !ps::exists(&path) {
                bail!("a prepared section is missing: {path}");
            }
            out.push(index::Section { file, group: ps::int(&g["n"])?, chapter: field(g, "chapter"), lines: ps::read_lines(&path)? });
        }
    }
    Ok(out)
}

/// The finder's jobs: whole groups, in order, until a job holds -IndexChars characters.
fn index_jobs(sections: &[index::Section], max_chars: usize) -> Vec<Vec<index::Section>> {
    let mut jobs: Vec<Vec<index::Section>> = Vec::new();
    let mut cur: Vec<index::Section> = Vec::new();
    let mut chars = 0usize;
    let mut i = 0;
    while i < sections.len() {
        let group = sections[i].group;
        let mut j = i;
        let mut size = 0usize;
        while j < sections.len() && sections[j].group == group {
            size += sections[j].lines.iter().map(|l| l.chars().count() + 1).sum::<usize>();
            j += 1;
        }
        if !cur.is_empty() && chars + size > max_chars {
            jobs.push(std::mem::take(&mut cur));
            chars = 0;
        }
        cur.extend_from_slice(&sections[i..j]);
        chars += size;
        i = j;
    }
    if !cur.is_empty() {
        jobs.push(cur);
    }
    jobs
}

/// The ownership projection of a prepared book (docs/math-digest-p1a-design.md §2), built from
/// the finder's retained answers (`math\index\plan.json` and each job's `out\<id>.json`), each
/// read against its own packet's sections, with the frozen expected set `math\expected.json`
/// when the run has one. Each answer must pass its packet's check; a missing or failing answer is
/// an error, never an empty projection. The projection itself may still carry faults.
pub(crate) fn retained_projection(staging: &str, manifest: &Value) -> Result<Value> {
    let sections = prepared_sections(staging, manifest)?;
    let work = join(staging, "math\\index");
    let plan = read_json(&join(&work, "plan.json"))?;
    let mut packets = Vec::new();
    let mut faults = Vec::new();
    for job in pipe(&plan["jobs"]) {
        let id = field(job, "id");
        let files: Vec<String> = pipe(&job["sections"]).into_iter().map(s).collect();
        let file = join(&work, &format!("out\\{id}.json"));
        if !ps::exists(&file) {
            faults.push(format!("{id}: no answer"));
            continue;
        }
        let answer = match read_json(&file) {
            Ok(a) => a,
            Err(e) => {
                faults.push(format!("{id}: the answer is not JSON ({e})"));
                continue;
            }
        };
        let refs: Vec<&str> = files.iter().map(String::as_str).collect();
        let f = source::check_answer(&answer, &sections, &refs);
        if !f.is_empty() {
            faults.push(format!("{id}: {} faults ({})", f.len(), f[0]));
            continue;
        }
        packets.push(source::Packet { id: id.clone(), answer, sections: files });
    }
    if !faults.is_empty() {
        bail!("the statement finder's answers are not complete: {}", faults.join("; "));
    }
    let expected_file = join(staging, "math\\expected.json");
    let expected = if ps::exists(&expected_file) { Some(read_json(&expected_file)?) } else { None };
    Ok(source::join(&packets, &sections, expected.as_ref(), &field(manifest, "source_sha256")))
}

/// The statement index records the skeleton and the later steps read: the view of a settled
/// projection (`source::legacy_view`). A projection with faults is an error: the index stage has
/// not settled, so nothing may be allocated from it. `index-apply` writes this, and the ledger
/// re-derives it from the same files.
/// The hash of a retained projection, taken the way `index-apply` took it.
pub(crate) fn source_projection_hash(projection: &Value) -> String {
    source::projection_hash(projection)
}

pub(crate) fn retained_index(staging: &str, manifest: &Value) -> Result<(Vec<Value>, Vec<Value>)> {
    let projection = retained_projection(staging, manifest)?;
    let faults = ps::list(&projection["faults"]);
    if !faults.is_empty() {
        bail!("the statement projection has {} faults (first: {}: {})", faults.len(), field(faults[0], "code"), field(faults[0], "detail"));
    }
    Ok(source::legacy_view(&projection, &prepared_sections(staging, manifest)?))
}

/// The unit-list block the skeleton appends to a prepared group file: one entry per
/// addressed unit of that group, then its examples and exercises. The prepared group
/// file is frozen up to this block's marker, so the ledger verifies the block itself
/// against the same index and unit list the compiler worked from (R238).
pub(crate) fn group_extension_marker() -> &'static str {
    "## 本组的数学单元"
}

/// Whether a part's facet is one the proof review must cover: a premise, a proof step or
/// a conclusion. The ledger re-derives the selected steps with this predicate, so a
/// review cannot cover a proof the unit no longer has (R240).
pub(crate) fn is_proof_step(facet: &str) -> bool {
    PROOF_STEP_FACET.is_match(facet)
}

/// One labelled section of a Card body as it stands now (R241).
pub(crate) fn body_section(body: &str, name: &str) -> String {
    text::section_text(body, name)
}

/// The math prompt files: each shared instruction file followed by its math supplement,
/// with this prepared run's key, title, staging folder and index filled in. `step_docs`
/// writes them; the ledger's `math-docs` check re-derives the same bytes, so a retained
/// prompt file cannot drift from the instruction files it claims to be (R238).
pub(crate) fn docs_files(
    key: &str,
    title: &str,
    staging: &str,
    manifest: &Value,
) -> Result<Vec<(String, String)>> {
    let work = join(staging, "math");
    let fill = [
        ("KEY", key.to_string()),
        ("TITLE", title.to_string()),
        ("STAGING", staging.to_string()),
        ("INDEX", join(&work, "index.md")),
    ];
    let pairs = [
        (field(manifest, "shared_prefix"), "dsh-math-instructions.zh.md", join(staging, "math-prefix.md")),
        (field(manifest, "link_prefix"), "dsh-math-link.zh.md", join(staging, "math-link-prefix.md")),
        (script_path("dsh-brief-instructions.zh.md"), "dsh-math-brief.zh.md", join(&work, "brief.zh.md")),
        (script_path("dsh-fill-instructions.zh.md"), "dsh-math-fill.zh.md", join(&work, "fill.zh.md")),
        (script_path("dsh-review-instructions.zh.md"), "dsh-math-review.zh.md", join(&work, "review.zh.md")),
    ];
    let mut files = Vec::new();
    for (shared, supplement, target) in pairs {
        let shared = util::read_text(&shared)?;
        let mut text = util::read_text(&script_path(supplement))?;
        for (k, v) in &fill {
            text = text.replace(&format!("{{{{{k}}}}}"), v);
        }
        files.push((target, format!("{}\n\n{}\n", shared.trim_end(), text.trim_end())));
    }
    Ok(files)
}

/// The Book notation table one applied answer produces: its rows, its title and its body.
/// `notation-apply` writes it; the ledger's `notation` check re-derives it from the same
/// retained answer and unit list, so a completed notation layer is the applied table (R238).
pub(crate) fn notation_table(
    raw: &Value,
    units: &Value,
    key: &str,
    title: &str,
    max_symbols: i64,
) -> (usize, String, String) {
    let mut by_id: CiMap<Value> = CiMap::new();
    if truthy(units) {
        for u in pipe(&units["units"]) {
            if truthy(&u["address"]) {
                by_id.insert(&field(&u, "id"), u["address"].clone());
            }
        }
    }
    let mut rows: Vec<String> = Vec::new();
    // Bug G: a row is one (symbol, meaning) pair, compared case-sensitively ($C$ and $c$ differ), so a symbol
    // with two senses keeps both rows; a later resolved locator replaces an earlier unresolved one.
    let mut seen: std::collections::HashMap<String, (usize, bool)> = std::collections::HashMap::new();
    for item in pipe(&raw["symbols"]) {
        let symbol = field(&item, "symbol").trim().to_string();
        let meaning = field(&item, "meaning").trim().replace('|', "/");
        if symbol.is_empty() || symbol.contains(['|', '\n']) {
            continue;
        }
        let row_key = format!("{symbol}\u{1f}{}", SPACES.replace_all(&meaning, " "));
        let unit = field(&item, "unit").trim().to_string();
        // Only a locator the allocation resolves is written; free text (`第 24 章`) is no locator.
        let resolved = by_id.get(&unit).filter(|a| truthy(a));
        let place = match resolved {
            Some(a) => format!("{unit} [[{}]]", s(a)),
            None => "—".to_string(),
        };
        let row = format!("| {symbol} | {meaning} | {place} |");
        match seen.get(&row_key).copied() {
            Some((at, false)) if resolved.is_some() => {
                rows[at] = row;
                seen.insert(row_key, (at, true));
            }
            Some(_) => {}
            None => {
                if rows.len() as i64 >= max_symbols {
                    continue;
                }
                seen.insert(row_key, (rows.len(), resolved.is_some()));
                rows.push(row);
            }
        }
    }
    let body = format!(
        "本卡是《{}》的符号表。本书单元以左列符号表示中列对象。证明可以依赖本表。\n\n符号表\n\n| 符号 | 含义 | 定义于 |\n| --- | --- | --- |\n{}\n\n来源：[[{}]]",
        title,
        rows.join("\n"),
        key
    );
    let title = format!("符号表：《{}》的 {} 个符号", title, rows.len());
    (rows.len(), title, body)
}

fn check_rendered_r_faults(entries: &[Value]) -> Result<Vec<String>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let mut file = tempfile::NamedTempFile::new()?;
    serde_json::to_writer(&mut file, entries)?;
    std::io::Write::flush(&mut file)?;
    let check = crate::check::Check {
        json: file.path().to_string_lossy().into_owned(),
        ..Default::default()
    };
    let lines = crate::check::run_lines_offline(&check.args()).map_err(|e| anyhow::anyhow!("zt-check did not run: {e:#}"))?;
    if !lines.iter().any(|l| l.starts_with("faults: ") && l[8..].chars().all(|c| c.is_ascii_digit())) {
        bail!("zt-check did not run: {}", lines.join(" | "));
    }
    Ok(lines
        .into_iter()
        .filter(|line| {
            let Some((_, msg)) = line.trim().split_once(' ') else { return false };
            if msg.contains("(advisory)") {
                return false;
            }
            let rule = msg.split_whitespace().next().unwrap_or("");
            rule.len() >= 2 && rule[..1].eq_ignore_ascii_case("R") && rule[1..].bytes().all(|b| b.is_ascii_digit())
        })
        .collect())
}

struct BoundaryPiece {
    facet: String,
    title: String,
    body: String,
    supplied: bool,
    role: bool,
    hypothesis: String,
    emphasis: bool,
}

fn render_boundary_pieces(item: &Value, unit: &str, none: bool) -> (Vec<BoundaryPiece>, usize) {
    let mut pieces: Vec<BoundaryPiece> = Vec::new();
    let mut skipped = 0;
    if truthy(&item["hypothesis"]) {
        let hypothesis = field(item, "hypothesis");
        let ce = &item["counterexample"];
        if truthy(ce) && truthy(&ce["title"]) && !(truthy(&ce["supplied"]) && none) {
            let mark = if truthy(&ce["supplied"]) && !SUPPLIED_MARK.is_match(&field(ce, "body")) { "（补：书中未给）" } else { "" };
            pieces.push(BoundaryPiece {
                facet: format!("反例：去掉 {hypothesis}"),
                title: field(ce, "title"),
                body: format!("反例 [[{unit}]]：{}{mark}", field(ce, "body").trim()),
                supplied: truthy(&ce["supplied"]),
                role: false,
                hypothesis: String::new(),
                emphasis: false,
            });
        } else if truthy(ce) && truthy(&ce["supplied"]) {
            skipped += 1;
        }
        let used = if truthy(&item["used_in"]) { format!("使用 {hypothesis} 的步骤：[[{}]]。", field(item, "used_in")) } else { String::new() };
        let role = field(item, "role").trim().to_string();
        pieces.push(BoundaryPiece {
            facet: format!("假设作用：{hypothesis}"),
            title: field(item, "title"),
            body: if used.is_empty() { role } else { format!("{role}\n\n{used}") },
            supplied: false,
            role: true,
            hypothesis,
            emphasis: false,
        });
    }
    for kind in ["example", "non_example"] {
        let e = &item[kind];
        if !truthy(e) || !truthy(&e["title"]) {
            continue;
        }
        if truthy(&e["supplied"]) && none {
            skipped += 1;
            continue;
        }
        let mark = if truthy(&e["supplied"]) && !SUPPLIED_MARK.is_match(&field(e, "body")) { "（补：书中未给）" } else { "" };
        let (facet, word) = if kind == "example" { ("例子", "例示") } else { ("非例", "对照") };
        pieces.push(BoundaryPiece {
            facet: facet.into(),
            title: field(e, "title"),
            body: format!("{word} [[{unit}]]：{}{mark}", field(e, "body").trim()),
            supplied: truthy(&e["supplied"]),
            role: false,
            hypothesis: String::new(),
            emphasis: true,
        });
    }
    (pieces, skipped)
}

const MATH_BATCH_ITEMS: usize = 64;
const MATH_BATCH_BYTES: usize = 900 * 1024;

#[derive(PartialEq, Eq)]
struct MathArchiveView {
    identity: Value,
    revision: u64,
}

impl MathArchiveView {
    fn from_response(value: &Value) -> Result<Self> {
        let identity = value["archive_identity"].clone();
        identity["id"].as_str().filter(|id| !id.is_empty()).context("math read has no archive identity")?;
        let revision = value["archive_revision"].as_u64().context("math read has no archive revision")?;
        Ok(Self { identity, revision })
    }

    fn require_same(&self, other: &Self) -> Result<()> {
        if self != other {
            bail!("changing view: math read expected archive {} revision {}, observed archive {} revision {}",
                self.identity["id"], self.revision, other.identity["id"], other.revision);
        }
        Ok(())
    }
}

fn read_math_cards(zt: &mut Zt, addresses: &[String]) -> Result<(HashMap<String, Value>, MathArchiveView)> {
    let mut seen = HashSet::new();
    let addresses = addresses.iter().filter(|at| seen.insert(at.to_ascii_lowercase())).cloned().collect::<Vec<_>>();
    let (read, identity) = zt.cards_with_identity(&addresses, "text")?;
    let identity = identity.context("math Card read has no archive identity")?;
    let mut cards = HashMap::with_capacity(read.cards.len());
    for card in read.cards {
        let at = field(&card, "address").to_ascii_lowercase();
        if at.is_empty() || cards.insert(at.clone(), card).is_some() {
            bail!("math Card read returned an empty or duplicate address: {at:?}");
        }
    }
    Ok((cards, MathArchiveView { identity, revision: read.archive_revision }))
}

fn math_card<'a>(cards: &'a HashMap<String, Value>, at: &str) -> Result<&'a Value> {
    cards.get(&at.to_ascii_lowercase()).with_context(|| format!("math Card read is missing {at:?}"))
}

fn math_work_lock(work: &str, name: &str) -> Result<std::fs::File> {
    let path = join(work, name);
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).read(true).open(&path)?;
    file.try_lock().with_context(|| format!("math work is already running: {path}"))?;
    Ok(file)
}

fn math_run_key(staging: &str, citation_key: &str) -> Result<String> {
    let folder = std::fs::canonicalize(staging)?;
    Ok(crate::canon::sha256_hex(&serde_json::to_vec(&json!([folder.to_string_lossy(), citation_key]))?))
}

fn math_operation_key(run: &str, step: &str, item: &Value) -> Result<String> {
    let item = crate::canon::sha256_hex(&serde_json::to_vec(item)?);
    Ok(format!("math-{run}/book/1/{step}/{item}"))
}

fn save_math_checkpoint(path: &str, value: &Value) -> Result<()> {
    util::write_atomic(path, &ps::json_pretty(value))
}

/// Pack committed batches in order, treating each counterexample and its role as one group.
fn math_batch_ranges(ops: &[Value]) -> Result<Vec<std::ops::Range<usize>>> {
    let item_bytes = |op: &Value| ["title", "body"].iter()
        .filter_map(|field| op["arguments"][*field].as_str()).map(str::len).sum::<usize>();
    let mut chunks = Vec::new();
    let (mut start, mut end, mut bytes) = (0, 0, 0);
    while end < ops.len() {
        let next = end + 1 + usize::from(ops.get(end + 1).is_some_and(|op| op["partner_ref"].is_string()));
        let group_bytes = ops[end..next].iter().map(item_bytes).sum::<usize>();
        if group_bytes > MATH_BATCH_BYTES {
            bail!("math batch item or counterexample pair exceeds {MATH_BATCH_BYTES} authored bytes");
        }
        if next - start > MATH_BATCH_ITEMS || bytes + group_bytes > MATH_BATCH_BYTES {
            chunks.push(start..end);
            start = end;
            bytes = 0;
        }
        bytes += group_bytes;
        end = next;
    }
    if start < end {
        chunks.push(start..end);
    }
    Ok(chunks)
}

fn math_batch_items(ops: &[Value]) -> Vec<Value> {
    ops.iter().map(|op| json!({
        "op_key": op["op_key"], "client_ref": op["client_ref"], "tool": op["tool"], "arguments": op["arguments"],
    })).collect()
}

fn math_batch_call(zt: &mut Zt, request: Value) -> Result<Value> {
    calls::identified_batch_reply(zt.request("apply_batch", request)?, "math batch reply is not JSON")
}

fn math_batch_receipts<'a>(reply: &'a Value, ops: &[Value]) -> Result<&'a [Value]> {
    let rows = reply["results"].as_array().filter(|rows| rows.len() == ops.len())
        .context("math batch returned an incomplete receipt list")?;
    for (row, op) in rows.iter().zip(ops) {
        if row["op_key"] != op["op_key"] || row["client_ref"] != op["client_ref"] || !row["result"].is_object() {
            bail!("unexpected math batch receipt for {}", op["op_key"]);
        }
    }
    Ok(rows)
}

fn plan_boundary_ops(run: &str, name: &str, batch: &[Value], answer: &Value, none: bool) -> Result<(Vec<Value>, usize)> {
    let mut ops = Vec::new();
    let mut skipped = 0;
    for (item_idx, item) in pipe(&answer["items"]).into_iter().enumerate() {
        let unit = field(item, "unit");
        if !batch.iter().any(|at| eq(&s(at), &unit)) {
            bail!("boundary answer {name} includes an unplanned unit {unit:?}");
        }
        let (pieces, item_skipped) = render_boundary_pieces(item, &unit, none);
        skipped += item_skipped;
        let mut counter: Option<(String, String)> = None;
        for (piece_idx, piece) in pieces.into_iter().enumerate() {
            let partner = counter.take().filter(|_| piece.role);
            let partner_ref = partner.as_ref().map(|(reference, _)| reference);
            let partner_key = partner.as_ref().map(|(_, key)| key);
            let client_ref = format!("b{}", ops.len());
            let mut body = piece.body;
            if let Some(partner) = partner_ref {
                body = format!("{body}\n\n去掉 {} 的反例：[[@@{partner}]]。", piece.hypothesis);
            }
            let mut arguments = json!({ "at": unit, "kind": "side", "facet": piece.facet, "title": piece.title, "body": body });
            if piece.emphasis {
                arguments["emphasis"] = json!("core");
            }
            let op_key = math_operation_key(run, "boundary-apply", &json!([name, unit, item_idx, piece_idx, arguments, partner_key]))?;
            ops.push(json!({
                "op_key": op_key, "client_ref": client_ref, "tool": "create_successor", "arguments": arguments,
                "unit": unit, "facet": piece.facet, "supplied": piece.supplied, "role": piece.role, "partner_ref": partner_ref,
            }));
            counter = COUNTER_FACET.is_match(&piece.facet).then_some((client_ref, op_key));
        }
    }
    Ok((ops, skipped))
}

fn read_settle_journal(path: &str) -> Result<Vec<Value>> {
    if !ps::exists(path) {
        return Ok(Vec::new());
    }
    ps::read_lines(path)?.into_iter().filter(|line| !line.trim().is_empty())
        .map(|line| ps::parse_json(&line).with_context(|| format!("invalid boundary journal {path}")))
        .collect()
}

/// Install a whole append atomically so interruption cannot leave a torn JSONL record.
fn append_settle_journal(path: &str, rows: &[Value]) -> Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut text = if ps::exists(path) { std::fs::read_to_string(path)? } else { String::new() };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for row in rows {
        text.push_str(&serde_json::to_string(row)?);
        text.push('\n');
    }
    util::write_atomic(path, &text)
}

fn resolve_settle_address(original: &str, moves: &[Value]) -> String {
    let mut current = original;
    for entry in moves {
        if let Some(next) = entry["moved"].get(current).and_then(Value::as_str) {
            current = next;
        }
    }
    current.to_string()
}

fn settle_rename_back(moves: &[Value], deleted_keys: &HashSet<String>) -> BTreeMap<String, String> {
    let mut resolved: HashMap<String, String> = HashMap::new();
    // Moves within one deletion are simultaneous. Resolve destinations through later deletions.
    for entry in moves.iter().rev() {
        let step = entry["moved"].as_object().into_iter().flatten().filter_map(|(from, to)| {
            let to = to.as_str()?;
            Some((from.clone(), resolved.get(to).cloned().unwrap_or_else(|| to.to_string())))
        }).collect::<Vec<_>>();
        resolved.extend(step);
    }
    let mut produced = HashSet::new();
    let mut originals = BTreeSet::new();
    for entry in moves {
        if let Some(moved) = entry["moved"].as_object() {
            for from in moved.keys() {
                if !produced.contains(from.as_str()) {
                    originals.insert(from.as_str());
                }
            }
            for to in moved.values().filter_map(Value::as_str) {
                produced.insert(to);
            }
        }
    }
    originals.into_iter().filter(|from| !deleted_keys.contains(&from.to_ascii_lowercase()))
        .filter_map(|from| {
            let to = resolved.get(from)?;
            (to.as_str() != from).then(|| (to.clone(), from.to_string()))
        }).collect()
}

fn sync_settle_moves(path: &str, moves: &mut Vec<Value>, deletions: &[Value]) -> Result<()> {
    let seen = moves.iter().filter_map(|row| row["op_key"].as_str()).collect::<HashSet<_>>();
    let missing = deletions.iter().enumerate().filter_map(|(i, row)| {
        let key = row["op_key"].as_str()?;
        (!seen.contains(key)).then(|| json!({"i": i, "op_key": key, "moved": row["moved"]}))
    }).collect::<Vec<_>>();
    append_settle_journal(path, &missing)?;
    moves.extend(missing);
    Ok(())
}

fn preview_boundary_deletes(zt: &mut Zt, ops: &[Value]) -> Result<Value> {
    let preview = math_batch_call(zt, json!({"preview": true, "lean": true, "items": math_batch_items(ops)}))?;
    math_batch_receipts(&preview, ops)?;
    let expected = ops.iter().map(|op| field(&op["arguments"], "at").to_ascii_lowercase()).collect::<BTreeSet<_>>();
    let deleted = preview["plan"]["deleted"].as_array().context("boundary deletion preview has no delete list")?;
    let actual = deleted.iter().map(|at| s(at).to_ascii_lowercase()).collect::<BTreeSet<_>>();
    if preview["complete"] != true || actual != expected || expected.len() != deleted.len() || expected.len() != ops.len() {
        bail!("boundary deletion preview would delete a different set of Cards: {}", preview["plan"]["deleted"]);
    }
    Ok(preview)
}

fn verify_boundary_candidate_fingerprint(
    candidate: &Value,
    original: Option<&Value>,
    card: &Value,
    back: &BTreeMap<String, String>,
    at: &str,
    target: &str,
) -> Result<String> {
    let restored_fp = crate::ledger::fingerprint_before_renames(card, back);
    if let Some(reviewed) = candidate["reviewed_fingerprint"].as_str().filter(|s| !s.is_empty())
        && restored_fp != reviewed
    {
        bail!("boundary candidate {at:?} at {target:?} changed since boundary review");
    }
    if let Some(prior) = original.and_then(|card| card["fingerprint"].as_str())
        && restored_fp != prior
    {
        bail!("boundary candidate {at:?} at {target:?} changed since settlement began");
    }
    Ok(restored_fp)
}

fn verify_boundary_delete_target(
    record: &Value,
    address: &str,
    card: &Value,
    back: &BTreeMap<String, String>,
) -> Result<()> {
    if !record["card_id"].is_null() && record["card_id"] != card["card_id"] {
        bail!("boundary deletion target {address:?} changed Card identity");
    }
    let expected = if record["reviewed_fingerprint"].is_null() {
        &record["removed"]
    } else {
        &record["reviewed_fingerprint"]
    };
    if expected.as_str() != Some(crate::ledger::fingerprint_before_renames(card, back).as_str()) {
        bail!("boundary candidate {address} changed after review; re-review before deleting");
    }
    Ok(())
}

fn verify_boundary_delete_targets(
    pending: &Value,
    preview: &Value,
    back: &BTreeMap<String, String>,
    read_cards: impl FnOnce(&[String]) -> Result<(HashMap<String, Value>, MathArchiveView)>,
) -> Result<()> {
    let records = pending["records"].as_array().context("invalid pending boundary deletions")?;
    let addresses = records.iter().map(|record| field(record, "target")).collect::<Vec<_>>();
    let (cards, view) = read_cards(&addresses)?;
    if pending["archive_id"] != view.identity["id"] {
        bail!("boundary delete target read belongs to a different archive");
    }
    if preview["archive_revision"].as_u64() != Some(view.revision) {
        bail!("changing view: boundary delete targets changed after preview");
    }
    for (record, address) in records.iter().zip(&addresses) {
        verify_boundary_delete_target(record, address, math_card(&cards, address)?, back)?;
    }
    Ok(())
}

/// Replay the exact confirmed chunk if a previous process lost the response or died before
/// journaling it. If confirmation expired before any commit, preview the original targets again.
fn commit_boundary_deletes(
    zt: &mut Zt,
    pending_path: &str,
    deletion_log: &str,
    pending: &mut Value,
    deletions: &mut Vec<Value>,
    back: &BTreeMap<String, String>,
) -> Result<Option<u64>> {
    let ops = pending["operations"].as_array().context("invalid pending boundary operations")?.clone();
    let items = math_batch_items(&ops);
    let reply = match math_batch_call(zt, json!({"items": items, "confirm": pending["confirm"]})) {
        Err(error) if format!("{error:#}").contains("plan_changed:") => {
            let preview = preview_boundary_deletes(zt, &ops)?;
            verify_boundary_delete_targets(pending, &preview, back, |addresses| read_math_cards(zt, addresses))?;
            pending["confirm"] = preview["plan_hash"].clone();
            save_math_checkpoint(pending_path, pending)?;
            math_batch_call(zt, json!({"items": items, "confirm": pending["confirm"]}))?
        }
        other => other?,
    };
    if reply["applied"] != true {
        bail!("boundary deletion batch did not commit");
    }
    let rows = math_batch_receipts(&reply, &ops)?;
    let records = pending["records"].as_array().filter(|records| records.len() == rows.len())
        .context("pending boundary deletion record count disagrees with receipts")?;
    let mut published = Vec::new();
    for (row, record) in rows.iter().zip(records) {
        let result = &row["result"];
        if !result["moved"].is_object() || !result["deleted"].as_array().is_some_and(|items| items.len() == 1) {
            bail!("boundary deletion receipt is incomplete for {}", record["address"]);
        }
        published.push(json!({
            "address": record["address"], "unit": record["unit"], "reason": record["reason"],
            "confirm": pending["confirm"], "removed": record["removed"], "facet": record["facet"],
            "moved": result["moved"], "op_key": row["op_key"],
        }));
    }
    append_settle_journal(deletion_log, &published)?;
    deletions.extend(published);
    save_math_checkpoint(pending_path, &Value::Null)?;
    Ok(rows.last().and_then(|row| row["result"]["archive_revision"].as_u64()))
}

fn read_proof_verdicts(out: &str) -> Result<(Vec<Value>, Map<String, Value>)> {
    let mut hashes = Map::new();
    let mut last = HashMap::new();
    let mut position = 0;
    for name in proof_answer_order(ps::child_files(out, "p-", ".json")) {
        let bytes = std::fs::read(join(out, &name))?;
        let answer = ps::parse_json(std::str::from_utf8(&bytes)?.trim_start_matches('\u{FEFF}'))?;
        hashes.insert(name, json!(crate::canon::sha256_hex(&bytes)));
        for verdict in pipe(&answer["verdicts"]) {
            last.insert(field(verdict, "address").to_ascii_lowercase(), (position, verdict.clone()));
            position += 1;
        }
    }
    let mut verdicts = last.into_values().collect::<Vec<_>>();
    verdicts.sort_unstable_by_key(|(i, _)| *i);
    Ok((verdicts.into_iter().map(|(_, verdict)| verdict).collect(), hashes))
}

fn proof_repair_addresses(applied: &Value) -> Vec<String> {
    pipe(&applied["reviewed"]).into_iter().filter(|row| {
        row["verdict"] == "refused" && !ps::list(&row["dropped_links"]).is_empty()
    }).map(|row| field(row, "address")).collect()
}

fn write_failure_error(prefix: &str, done: Vec<calls::Done>, failure: calls::Failure) -> anyhow::Error {
    if let Some(refusal) = failure.refusal.as_ref().filter(|r| crate::lockcheck::is_planning_stop(r)) {
        return crate::lockcheck::Stopped(refusal.clone()).into();
    }
    let mut lines: Vec<String> = done.into_iter().map(|d| d.line).collect();
    lines.extend(failure.lines());
    anyhow::anyhow!("{prefix}: {}", lines.join(" | "))
}

impl Compiler {
    fn zt(&mut self) -> Result<&mut Zt> {
        if self.zt.is_none() {
            self.zt = Some(crate::zt::start()?);
        }
        Ok(self.zt.as_mut().unwrap())
    }

    fn path(&self, rel: &str) -> String {
        join(&self.p.staging, rel)
    }

    fn script_file(&self, name: &str) -> String {
        script_path(name)
    }

    /// `Invoke-Write`: the calls through the helper; the addresses of the writes, in order. A
    /// failed call is an error `zt: <the helper's lines>`.
    fn write(&mut self, calls: &[Value], log: &str, src_log: &str) -> Result<Vec<String>> {
        if calls.is_empty() {
            return Ok(Vec::new());
        }
        let mut options = calls::Options::new();
        options.log = log.to_string();
        options.src_log = src_log.to_string();
        let (done, failure) = calls::run(self.zt()?, calls, &mut options)?;
        if let Some(failure) = failure {
            return Err(write_failure_error("zt", done, failure));
        }
        let lines: Vec<String> = done.into_iter().map(|d| d.line).collect();
        Ok(lines.iter().filter(|l| OK_LINE.is_match(l)).map(|l| l.split_once(" ok ").map(|x| x.1.trim().to_string()).unwrap_or_default()).collect())
    }

    fn write_one(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let written = self.write(&[json!({ "tool": tool, "arguments": arguments })], "", "")?;
        Ok(written.into_iter().next().map(Value::String).unwrap_or(Value::Null))
    }

    /// `Get-Zt $address [$tool]`.
    fn get(&mut self, at: &Value, tool: &str) -> Result<Value> {
        read_one(self.zt()?, tool, json!({ "at": at }))
    }

    /// `Get-Section`: lines `from` to `to` of a section file, at most `max`; '' when the file is missing.
    fn section(&self, file: &str, from: i64, to: i64, max: i64) -> Result<String> {
        let path = self.path(&format!("sections\\{file}"));
        if !ps::exists(&path) {
            return Ok(String::new());
        }
        Ok(section_of(&ps::read_lines(&path)?, from, to, max))
    }

    fn units_file(&self) -> String {
        join(&self.work, "units.json")
    }

    /// `Get-Units`: units.json, or null.
    fn units(&self) -> Result<Value> {
        let file = self.units_file();
        if ps::exists(&file) { read_json(&file) } else { Ok(Value::Null) }
    }

    /// `Get-UnitAddresses`: the units that have an address.
    fn unit_addresses(&self) -> Result<Vec<Value>> {
        let data = self.units()?;
        if !truthy(&data) {
            return Ok(Vec::new());
        }
        Ok(pipe(&data["units"]).into_iter().filter(|u| truthy(&u["address"])).cloned().collect())
    }

    /// `Get-Theories`: the Theory Cards that have an address.
    fn theories(&self) -> Result<Vec<Value>> {
        let data = self.units()?;
        if !truthy(&data) {
            return Ok(Vec::new());
        }
        Ok(pipe(&data["theories"]).into_iter().filter(|t| truthy(&t["address"])).cloned().collect())
    }

    fn per_job(&self) -> Result<usize> {
        // The script's loop never ends with a step of 0 or less.
        if self.p.units_per_job <= 0 {
            bail!("-UnitsPerJob must be 1 or more, not {}", self.p.units_per_job);
        }
        Ok(self.p.units_per_job as usize)
    }

    // --- index -----------------------------------------------------------------------------------

    fn index_work(&self) -> String {
        join(&self.work, "index")
    }

    /// The finder's jobs: one DeepSeek job per -IndexChars characters of whole groups. Each job
    /// file holds its sections with numbered lines and the job's self-check command.
    fn step_index(&mut self) -> Result<()> {
        let iw = self.index_work();
        std::fs::create_dir_all(join(&iw, "out"))?;
        if self.p.index_chars < 2000 {
            bail!("-IndexChars must be 2000 or more, not {}", self.p.index_chars);
        }
        let sections = prepared_sections(&self.p.staging, &self.manifest)?;
        let doc = join(&iw, "dsh-math-index-instructions.zh.md");
        let instructions = util::read_text(self.script_file("dsh-math-index-instructions.zh.md"))?;
        util::write_text(&doc, &instructions.replace("{{KEY}}", &self.key).replace("{{TITLE}}", &self.title))?;
        let mut jobs = Vec::new();
        let mut planned = Vec::new();
        let mut chars = 0usize;
        let mut reused = 0usize;
        for (k, share) in index_jobs(&sections, self.p.index_chars as usize).iter().enumerate() {
            let id = format!("ix-{}", ps::d2(k as i64 + 1));
            let out = join(&iw, &format!("out\\{id}.json"));
            let files: Vec<String> = share.iter().map(|x| x.file.clone()).collect();
            planned.push(obj(vec![("id", json!(id)), ("sections", json!(files)), ("groups", json!(ps::select_unique(share.iter().map(|x| x.group.to_string()))))]));
            // A resume reruns no finished work: an answer that passes its check against the same
            // sections stays, so the index (and every unit id the skeleton built from it) stays.
            let refs: Vec<&str> = files.iter().map(String::as_str).collect();
            if ps::exists(&out) && read_json(&out).map(|a| source::check_answer(&a, &sections, &refs).is_empty()).unwrap_or(false) {
                reused += 1;
                continue;
            }
            let check = format!("zt-digest math -Step index-check -Staging \"{}\" -Job {id}", self.p.staging);
            let text = index::job_text(&self.title, &id, &out, &check, share);
            chars += text.chars().count();
            let job = join(&iw, &format!("{id}.md"));
            util::write_text(&job, &text)?;
            jobs.push(obj(vec![
                ("id", json!(id)),
                ("files", json!([doc, job])),
                ("prompt", json!(format!("按以上说明找出 {id} 各文件里的数学对象，认领每一段原文，写出 JSON 文件，运行 SELF-CHECK。最后只回复一行 JSON。"))),
            ]));
        }
        save_json(&join(&iw, "plan.json"), &obj(vec![("schema_version", json!(2)), ("index_chars", json!(self.p.index_chars)), ("jobs", json!(planned))]))?;
        // The repair round: when every answer passes its packet's check, the book-level join may still
        // fault (a key printed in two packets, a proof whose theorem another packet names). Each fault
        // names its jobs; a job gets its findings once, appended to its job file, and corrects its own
        // answer in place. The same findings are never sent twice (`repair.json`), so a fault the job
        // cannot fix stays in the projection and stops `index-apply`.
        let mut repaired = 0usize;
        if jobs.is_empty() {
            let projection = retained_projection(&self.p.staging, &self.manifest)?;
            let mut by_job: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
            for f in ps::list(&projection["faults"]) {
                for j in ps::list(&f["jobs"]) {
                    by_job.entry(s(j)).or_default().push(format!("- `{}`：{}", field(f, "code"), field(f, "detail")));
                }
            }
            let repair_file = join(&iw, "repair.json");
            let mut sent = if ps::exists(&repair_file) { read_json(&repair_file)? } else { json!({}) };
            for (k, share) in index_jobs(&sections, self.p.index_chars as usize).iter().enumerate() {
                let id = format!("ix-{}", ps::d2(k as i64 + 1));
                let Some(findings) = by_job.get(&id) else { continue };
                let digest = crate::canon::sha256_hex(findings.join("\n").as_bytes());
                let out = join(&iw, &format!("out\\{id}.json"));
                // A repair is consumed when its job changed the answer: the same findings on a changed
                // answer mean the job could not fix them, so they stop here. On an unchanged answer the
                // job never ran (an interrupted run), so it is planned once more.
                let answer_sha = crate::canon::sha256_hex(&std::fs::read(&out).unwrap_or_default());
                let prior = sent[id.as_str()].clone();
                let attempts = if field(&prior, "digest") == digest {
                    if field(&prior, "answer_sha") != answer_sha || prior["attempts"].as_u64().unwrap_or(0) >= 2 {
                        continue;
                    }
                    prior["attempts"].as_u64().unwrap_or(0) + 1
                } else {
                    1
                };
                let check = format!("zt-digest math -Step index-check -Staging \"{}\" -Job {id}", self.p.staging);
                let mut text = index::job_text(&self.title, &id, &out, &check, share);
                text.push_str(&format!(
                    "## 合并全书时发现的问题{NL}{NL}全书各任务的答案合在一起检查时，下面的问题涉及本任务的文件。你上次的答案已在 `{out}`：在这个文件上改正这些问题，不要从头重写；改完运行 SELF-CHECK。{NL}{NL}{}{NL}",
                    findings.join(NL)
                ));
                chars += text.chars().count();
                let job = join(&iw, &format!("{id}.md"));
                util::write_text(&job, &text)?;
                jobs.push(obj(vec![
                    ("id", json!(id)),
                    ("files", json!([doc, job])),
                    ("prompt", json!(format!("按以上说明改正 {id} 的答案文件里“合并全书时发现的问题”列出的问题，运行 SELF-CHECK。最后只回复一行 JSON。"))),
                ]));
                sent[id.as_str()] = json!({"digest": digest, "answer_sha": answer_sha, "attempts": attempts});
                repaired += 1;
            }
            save_json(&repair_file, &sent)?;
        }
        out_last(&obj(vec![("ok", json!(true)), ("sections", json!(sections.len())), ("chars", json!(chars)), ("reused", json!(reused)), ("repair", json!(repaired)), ("jobs", json!(jobs))]))
    }

    /// The self-check of one finder answer: one fault per line, then `faults: N`.
    fn step_index_check(&mut self) -> Result<()> {
        let id = self.p.job.trim().to_string();
        if id.is_empty() {
            bail!("-Job is required");
        }
        let iw = self.index_work();
        let plan = read_json(&join(&iw, "plan.json"))?;
        let Some(job) = pipe(&plan["jobs"]).into_iter().find(|j| eq(&field(j, "id"), &id)).cloned() else {
            bail!("no finder job {id} in {}", join(&iw, "plan.json"));
        };
        let files: Vec<String> = pipe(&job["sections"]).into_iter().map(s).collect();
        let refs: Vec<&str> = files.iter().map(String::as_str).collect();
        let sections = prepared_sections(&self.p.staging, &self.manifest)?;
        let file = join(&iw, &format!("out\\{id}.json"));
        let faults = if !ps::exists(&file) {
            vec![format!("no answer file {file}")]
        } else {
            match read_json(&file) {
                Ok(a) => source::check_answer(&a, &sections, &refs),
                Err(e) => vec![format!("the answer is not valid JSON: {e}")],
            }
        };
        for f in &faults {
            util::print_line(f)?;
        }
        util::print_line(&format!("faults: {}", faults.len()))?;
        Ok(())
    }

    /// The ownership projection from every checked answer (`math\index-projection.json`, kept
    /// whether or not it settles, so its faults can be read), and, once it settles, the index in the
    /// record shape the skeleton reads, bound to the projection's hash.
    fn step_index_apply(&mut self) -> Result<()> {
        // The settled index is one artifact: `mathindex.json` holds the projection and its record view, bound
        // by the projection's hash. Any failure removes an earlier `index.json`, so no later step reads a stale one;
        // a projection with faults is kept beside it for reading (`mathindex-projection.json`).
        let index_file = join(&self.work, "index.json");
        let projection_file = join(&self.work, "index-projection.json");
        let projection = match retained_projection(&self.p.staging, &self.manifest) {
            Ok(x) => x,
            Err(e) => {
                remove_if_present(&index_file)?;
                return out_last(&obj(vec![("ok", json!(false)), ("error", json!(e.to_string()))]));
            }
        };
        let faults = ps::list(&projection["faults"]);
        if !faults.is_empty() {
            remove_if_present(&index_file)?;
            save_json(&projection_file, &projection)?;
            let mut codes: CiMap<i64> = CiMap::new();
            for f in &faults {
                bump(&mut codes, &field(f, "code"));
            }
            let first: Vec<Value> = faults.iter().take(20).map(|f| (*f).clone()).collect();
            return out_last(&obj(vec![
                ("ok", json!(false)),
                ("error", json!(format!("the statement projection has {} faults; read {projection_file}", faults.len()))),
                ("codes", counts(&codes)),
                ("faults", json!(first)),
                ("file", json!(projection_file)),
            ]));
        }
        remove_if_present(&projection_file)?;
        let (units, others) = source::legacy_view(&projection, &prepared_sections(&self.p.staging, &self.manifest)?);
        save_json(
            &index_file,
            &obj(vec![
                ("schema_version", json!(2)),
                ("projection_hash", projection["hash"].clone()),
                ("projection", projection.clone()),
                ("units", json!(units)),
                ("others", json!(others)),
            ]),
        )?;
        let mut md = format!("# 数学单元索引：《{}》{NL}{NL}", self.title);
        md.push_str(&format!("| 编号 | 形式 | 层级 | 名称 | 原文 | 证明 | 引用 |{NL}| --- | --- | --- | --- | --- | --- | --- |{NL}"));
        for u in &units {
            let proof = if ps::int(&u["proof"]).unwrap_or(0) > 0 { format!(":{}", field(u, "proof")) } else { "—".to_string() };
            let cites: Vec<String> = pipe(&u["cites"]).into_iter().map(s).collect();
            md.push_str(&format!(
                "| {} | {} | {} | {} | `sections/{}:{}-{}` | {proof} | {} |{NL}",
                field(u, "id"),
                field(u, "form"),
                field(u, "level"),
                field(u, "name"),
                field(u, "section"),
                field(u, "line"),
                field(u, "end"),
                cites.join("、")
            ));
        }
        if !others.is_empty() {
            md.push_str(&format!("{NL}## 例与习题{NL}{NL}| 编号 | 种类 | 名称 | 原文 | 属于 |{NL}| --- | --- | --- | --- | --- |{NL}"));
            for o in &others {
                md.push_str(&format!(
                    "| {} | {} | {} | `sections/{}:{}-{}` | {} |{NL}",
                    field(o, "id"),
                    field(o, "kind"),
                    field(o, "name"),
                    field(o, "section"),
                    field(o, "line"),
                    field(o, "end"),
                    field(o, "after")
                ));
            }
        }
        util::write_text(join(&self.work, "index.md"), &md)?;
        let mut forms: CiMap<i64> = CiMap::new();
        for u in &units {
            bump(&mut forms, &field(u, "form"));
        }
        let cites: f64 = units.iter().map(|u| ps::ps_count(&u["cites"]) as f64).sum();
        out_last(&obj(vec![
            ("ok", json!(true)),
            ("units", json!(units.len())),
            ("forms", counts(&forms)),
            ("examples", json!(others.iter().filter(|o| eq(&field(o, "kind"), "example")).count())),
            ("exercises", json!(others.iter().filter(|o| eq(&field(o, "kind"), "exercise")).count())),
            ("proofs", json!(units.iter().filter(|u| ps::int(&u["proof"]).unwrap_or(0) > 0).count())),
            ("cites", json!(cites)),
            ("objects", json!(ps::list(&projection["objects"]).len())),
            ("leaves", json!(ps::list(&projection["leaves"]).len())),
            ("hash", projection["hash"].clone()),
            ("file", json!(index_file)),
        ]))
    }

    // --- docs ------------------------------------------------------------------------------------

    fn step_docs(&mut self) -> Result<()> {
        let mut written = Vec::new();
        for (target, text) in docs_files(
            &self.key,
            &self.title,
            &self.p.staging,
            &self.manifest,
        )? {
            util::write_text(&target, &text)?;
            written.push(target);
        }
        let report = obj(vec![("ok", json!(true)), ("files", json!(written))]);
        save_json(&join(&self.work, "docs.json"), &report)?;
        out_last(&report)
    }

    // --- skeleton --------------------------------------------------------------------------------

    fn step_skeleton(&mut self) -> Result<()> {
        let index_file = join(&self.work, "index.json");
        if !ps::exists(&index_file) {
            bail!("run -Step index first");
        }
        let index = read_json(&index_file)?;
        let mut units: Vec<Value> = ps::ps_array(&index["units"]);
        let done = self.units()?;
        // A rerun reuses an earlier allocation only when it was made from this same settled index
        // (P1a M2.2): an address of another projection is never carried under the new hash.
        if truthy(&done) && done["index_hash"] != index["projection_hash"] {
            bail!(
                "the allocation in math\\units.json was made from another statement index ({}); the index is now {}: allocate on a fresh box",
                done["index_hash"],
                index["projection_hash"]
            );
        }
        let mut made: CiMap<Value> = CiMap::new();
        if truthy(&done) {
            for u in pipe(&done["units"]) {
                if truthy(&u["address"]) {
                    made.insert(&field(u, "id"), u["address"].clone());
                }
            }
        }
        // A crash between the writes below and the saved list left heads no record names: adopt them, and
        // the Theory Cards below likewise (recoverable allocation).
        let heads: Vec<Value> = if self.p.apply {
            let key = self.key.clone();
            let tree = read_one(self.zt()?, "get_tree", json!({ "tree": key, "bodies": true }))?;
            pipe(&tree["cards"]).into_iter().cloned().collect()
        } else {
            Vec::new()
        };
        let unrecorded: Vec<Value> = units.iter().filter(|u| !made.contains(&field(u, "id"))).cloned().collect();
        for (id, address) in recover_allocation(&self.key, &unrecorded, &heads)? {
            made.insert(&id, json!(address));
        }
        let proj_hash = field(&index, "projection_hash");
        let has_hash = !proj_hash.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().is_empty();
        if !has_hash && (!units.is_empty() || self.p.apply) {
            anyhow::bail!("math skeleton requires a non-empty alphanumeric projection_hash");
        }
        let mut created = 0;
        let groups: Vec<Value> = pipe(&self.manifest["groups"]).into_iter().cloned().collect();
        // P1a M2.2 (docs/math-digest-p1a-design.md §3): each printed chapter has one entry anchor, the
        // anchor of the group that holds the chapter's start, and its units are filed there in reading
        // order. The owned-Card logs stay per group, the group that holds the statement.
        let chapter_rows: Vec<Value> = ps::list(&index["projection"]["chapters"]).into_iter().cloned().collect();
        let group_of = |file: &str| groups.iter().find(|g| pipe(&g["sections"]).into_iter().any(|x| eq(&s(x), file))).cloned();
        let mut entry: CiMap<String> = CiMap::new();
        let mut assignments: Vec<Value> = Vec::new();
        for c in &chapter_rows {
            if let Some(first) = ps::list(&c["ranges"]).first()
                && let Some(g) = group_of(&field(first, "section"))
            {
                let anchor = field(&g, "anchor");
                // Two printed chapters that start in one prepared group would share one entry anchor:
                // the reader's route would be ambiguous, so the allocation stops before any write.
                if let Some(other) = assignments.iter().find(|a| field(a, "entry_anchor") == anchor) {
                    bail!(
                        "chapters {} and {} both start in group {} (anchor {anchor}): prepare the book so each printed chapter opens its own group",
                        field(other, "chapter_id"),
                        field(c, "id"),
                        field(&g, "n")
                    );
                }
                entry.insert(&field(c, "id"), anchor.clone());
                // The chapter's exercise set has one writer: the group of its first exercise.
                let exercise_group = pipe(&index["others"]).into_iter().find(|o| field(o, "kind") == "exercise" && field(o, "chapter_id") == field(c, "id")).map(|o| o["group"].clone()).unwrap_or(Value::Null);
                assignments.push(obj(vec![
                    ("chapter_id", json!(field(c, "id"))),
                    ("name", json!(field(c, "name"))),
                    ("entry_anchor", json!(anchor)),
                    ("entry_group", g["n"].clone()),
                    ("exercise_group", exercise_group),
                ]));
            }
        }
        // Reconcile any recovered cards into group logs only after anchor validation passes.
        if self.p.apply {
            reconcile_skeleton_group_logs(&self.p.staging, &groups, &units, &made)?;
        }
        let mut pending_units: Vec<(String, String, Value)> = Vec::new();
        for g in &groups {
            let n = ps::int(&g["n"])?;
            for (unit_idx, u) in units.iter().enumerate() {
                if !num_eq(&u["group"], n) {
                    continue;
                }
                let uid = field(u, "id");
                if made.contains(&uid) {
                    continue;
                }
                let src = format!("sections/{}:{}-{}", field(u, "section"), field(u, "line"), field(u, "end"));
                let title = format!("{uid}{}：待写", name_part(u));
                let at = entry.get(&field(u, "chapter_id")).cloned().unwrap_or_else(|| field(g, "anchor"));
                let call = json!({ "tool": "create_successor", "arguments": {
                    "at": at, "kind": "side", "type": "model", "form": u["form"], "level": u["level"],
                    "title": title, "body": format!("**陈述**：待写。\n\n来源：[[{}]] {uid}（`{src}`）", self.key)
                } });
                pending_units.push((uid, skeleton_op_key(&self.key, &proj_hash, "units", unit_idx)?, call));
            }
        }
        if self.p.apply && !pending_units.is_empty() {
            let pending_uids: Vec<String> = pending_units.iter().map(|(uid, _, _)| uid.clone()).collect();
            let keyed: Vec<(String, Value)> = pending_units.into_iter().map(|(_, k, c)| (k, c)).collect();
            let staging = self.p.staging.clone();
            calls::invoke_identified_keys_with_chunk_cb(self.zt()?, &keyed, |chunk_start, receipts| {
                for (offset, receipt) in receipts.iter().enumerate() {
                    let uid = &pending_uids[chunk_start + offset];
                    let address = field(&receipt["result"], "address");
                    made.insert(uid, json!(address));
                    created += 1;
                }
                reconcile_skeleton_group_logs(&staging, &groups, &units, &made)
            })?;
        }
        for u in units.iter_mut() {
            let address = made.get(&field(u, "id")).cloned().unwrap_or(Value::Null);
            match u.as_object_mut() {
                Some(map) => {
                    map.insert("address".into(), address);
                }
                None => bail!("The property 'address' cannot be found on this object. Verify that the property exists and can be set."),
            }
        }
        // One Theory Card per printed chapter that holds units, under the chapter's entry anchor.
        let mut theories: Vec<Value> = if truthy(&done) { ps::ps_array(&done["theories"]) } else { Vec::new() };
        let mut pending_theories: Vec<(usize, String, Value)> = Vec::new();
        for (chap_idx, c) in chapter_rows.iter().enumerate() {
            let chapter_id = field(c, "id");
            let members: Vec<&Value> = units.iter().filter(|u| eq(&field(u, "chapter_id"), &chapter_id) && truthy(&u["address"])).collect();
            let Some(first) = members.first() else { continue };
            let chapter = field(first, "chapter");
            let chapter = chapter.as_str();
            if theories.iter().any(|t| eq(&field(t, "chapter"), chapter)) {
                continue;
            }
            let anchor = entry.get(&chapter_id).cloned().unwrap_or_default();
            let list = members.iter().map(|u| format!("- [[{}]] {}{}", field(u, "address"), field(u, "id"), name_part(u))).collect::<Vec<_>>().join("\n");
            let body = format!("**问题**：待写。\n\n**主要结果**：待写。\n\n**对象**：待写。\n\n**结构**：\n{list}\n\n来源：[[{}]] {chapter}", self.key);
            let addresses: Vec<Value> = members.iter().map(|u| u["address"].clone()).collect();
            let address = recover_theory(&self.key, chapter, &heads)?.map_or(Value::Null, |a| json!(a));
            let pos = theories.len();
            if self.p.apply && address.is_null() {
                let call = json!({
                    "tool": "create_successor",
                    "arguments": { "at": anchor, "kind": "side", "type": "model", "form": "theory", "title": format!("理论：{chapter}（待写）"), "body": body }
                });
                pending_theories.push((pos, skeleton_op_key(&self.key, &proj_hash, "theory", chap_idx)?, call));
            }
            theories.push(obj(vec![("chapter", json!(chapter)), ("chapter_id", json!(chapter_id)), ("anchor", json!(anchor)), ("address", address), ("units", json!(addresses))]));
        }
        if self.p.apply && !pending_theories.is_empty() {
            let keyed: Vec<(String, Value)> = pending_theories.iter().map(|(_, k, c)| (k.clone(), c.clone())).collect();
            // Theory allocation uses the receipt's address directly and requires strict readback.
            let receipts = calls::invoke_identified_keys_with_chunk_cb(self.zt()?, &keyed, |_, _| Ok(()))?;
            for ((pos, _, _), receipt) in pending_theories.into_iter().zip(receipts.into_iter()) {
                let address = field(&receipt["result"], "address");
                if let Some(map) = theories[pos].as_object_mut() {
                    map.insert("address".into(), json!(address));
                }
            }
        }
        // Each group file names its units, examples, and exercises, so its digest run writes them.
        if self.p.apply {
            for g in &groups {
                let n = ps::int(&g["n"])?;
                let mine: Vec<&Value> = units.iter().filter(|u| num_eq(&u["group"], n) && truthy(&u["address"])).collect();
                let extra: Vec<&Value> = pipe(&index["others"]).into_iter().filter(|e| num_eq(&e["group"], n)).collect();
                if mine.is_empty() && extra.is_empty() {
                    continue;
                }
                let file = field(g, "file");
                let text = util::read_text(&file)?;
                if text.is_empty() {
                    bail!("You cannot call a method on a null-valued expression.");
                }
                let marker = group_extension_marker();
                if text.contains(marker) {
                    continue;
                }
                let mut sb = format!("{NL}{NL}{marker}（单元流水线写它们，你只链接）{NL}{NL}");
                for u in &mine {
                    let cites: Vec<String> = pipe(&u["cites"])
                        .into_iter()
                        .map(|c| {
                            let c = s(c);
                            match made.get(&c).filter(|a| truthy(a)) {
                                Some(a) => format!("{c} [[{}]]", s(a)),
                                None => c,
                            }
                        })
                        .collect();
                    let proof = if truthy(&u["proof"]) { format!("，证明从第 {} 行起", field(u, "proof")) } else { String::new() };
                    let cited = if cites.is_empty() { String::new() } else { format!("；引用 {}", cites.join("、")) };
                    sb.push_str(&format!(
                        "- [[{}]] {}{}：{}，{}；原文 `sections/{}:{}-{}`{proof}{cited}{NL}",
                        field(u, "address"),
                        field(u, "id"),
                        name_part(u),
                        field(u, "form"),
                        field(u, "level"),
                        field(u, "section"),
                        field(u, "line"),
                        field(u, "end")
                    ));
                }
                // The group's printed chapter: that of its units, else the one its first section opens in.
                let first_file = pipe(&g["sections"]).first().map(|x| s(x)).unwrap_or_default();
                let group_chapter = mine.first().map(|u| field(u, "chapter_id")).or_else(|| {
                    chapter_rows.iter().find(|c| ps::list(&c["ranges"]).into_iter().any(|r| eq(&field(r, "section"), &first_file))).map(|c| field(c, "id"))
                });
                let theory = theories.iter().find(|t| group_chapter.as_deref().is_some_and(|c| eq(&field(t, "chapter_id"), c)));
                if let Some(theory) = theory
                    && truthy(&theory["address"])
                {
                    sb.push_str(&format!("{NL}本章的理论卡：[[{}]]（理论阶段写它，你不改它）。{NL}", field(theory, "address")));
                }
                // P1a M2.2: an example the projection gives to a unit is written into that unit; every
                // other example, and every exercise of the chapter's exercise set, is this group's to write.
                let to_unit: Vec<&&Value> = extra.iter().filter(|e| field(e, "writer") == "unit").collect();
                let mine_ex: Vec<&&Value> = extra.iter().filter(|e| field(e, "kind") == "example" && field(e, "writer") != "unit").collect();
                let exercises: Vec<&&Value> = extra.iter().filter(|e| field(e, "kind") == "exercise").collect();
                let at_of = |id: &str| made.get(id).filter(|a| truthy(a)).map(|a| format!(" [[{}]]", s(a))).unwrap_or_default();
                let src_of = |e: &Value| format!("`sections/{}:{}-{}`", field(e, "section"), field(e, "line"), field(e, "end"));
                if !to_unit.is_empty() {
                    sb.push_str(&format!("{NL}## 本组属于单元的例（单元流水线把它们写进所属单元，你只链接）{NL}{NL}"));
                    for e in &to_unit {
                        sb.push_str(&format!("- {}：{}，属于 {}{}{NL}", field(e, "id"), src_of(e), field(e, "after"), at_of(&field(e, "after"))));
                    }
                }
                if !mine_ex.is_empty() {
                    sb.push_str(&format!("{NL}## 本组由你写的例（写进你的读书笔记）{NL}{NL}"));
                    for e in &mine_ex {
                        sb.push_str(&format!("- {}：{}{NL}", field(e, "id"), src_of(e)));
                    }
                }
                if !exercises.is_empty() {
                    sb.push_str(&format!(
                        "{NL}## 本组的习题（你写它们：每道习题一张卡片）{NL}{NL}每道习题写一张卡片，标题写“{{习题编号}}：{{这道题要做什么}}”（无编号习题写“习题「…」：{{这道题要做什么}}”并在来源行保留 `sections/...` 行号）。**题目**：照原文写全，不删不改。书中有提示时写 **提示**：照原文。书中印有答案或解时才写 **答案**：照原文；书中没有答案时不写答案，也不自己解题。题目用到的单元 `[[地址]]` 与相关链接统一写在引文之后的独立 `另见` 或关系句里，不要插在 **题目**、**提示**、**答案** 的原文句子里面。原书局部印错时，引文内保留当前版本原句，并在其后附 `（注：原书印作 ……，依题意应为 ……）`。{NL}{NL}"
                    ));
                    for e in &exercises {
                        let hints: Vec<String> = ps::list(&e["hints"]).into_iter().map(|h| format!("`{}`", s(h))).collect();
                        let answers: Vec<String> = ps::list(&e["answers"]).into_iter().map(|h| format!("`{}`", s(h))).collect();
                        let hint = if hints.is_empty() { String::new() } else { format!("；提示 {}", hints.join("、")) };
                        let answer = if answers.is_empty() { "；书中没有答案".to_string() } else { format!("；答案 {}", answers.join("、")) };
                        sb.push_str(&format!("- {}：原文 {}{hint}{answer}{NL}", field(e, "id"), src_of(e)));
                    }
                }
                // P1a M2.3: who writes each passage of this group. The writer claims (src) only its own
                // lines; a unit's lines it links (coverage C6 refuses a note that restates them).
                let ownership = group_ownership(&index["projection"], &pipe(&g["sections"]).into_iter().map(s).collect::<Vec<_>>(), &units);
                if !ownership.is_empty() {
                    sb.push_str(&format!("{NL}## 本组原文的归属（你的卡片只认领写明“你写”的行；单元的行只链接，不复述）{NL}{NL}{ownership}"));
                    // A group whose every passage a unit owns writes nothing (rudin1976principles groups
                    // 16, 17, 25 restated three proofs; Astra round 19).
                    if !ownership.contains("你写") {
                        sb.push_str(&format!("{NL}本组没有归你写的原文：不写任何卡片，草稿的 `disposition` 写 `no_cards`。{NL}"));
                    }
                }
                util::write_text(&file, &format!("{}{sb}", text.trim_end()))?;
            }
        }
        let units_file = self.units_file();
        let with_address = units.iter().filter(|u| truthy(&u["address"])).count();
        let theories_made = theories.iter().filter(|t| truthy(&t["address"])).count();
        save_json(
            &units_file,
            // The allocation record binds the settled index it allocated from (P1a M2.2).
            &obj(vec![("key", json!(self.key)), ("index_hash", index["projection_hash"].clone()), ("chapters", json!(assignments)), ("units", json!(units)), ("others", json!(ps::ps_array(&index["others"]))), ("theories", json!(theories))]),
        )?;
        out_last(&obj(vec![
            ("ok", json!(true)),
            ("units", json!(with_address)),
            ("created", json!(created)),
            ("theories", json!(theories_made)),
            ("applied", json!(self.p.apply)),
            ("file", json!(units_file)),
        ]))
    }

    // --- notation --------------------------------------------------------------------------------

    fn notation_work(&self) -> String {
        join(&self.work, "notation")
    }

    fn step_notation(&mut self) -> Result<()> {
        let nw = self.notation_work();
        std::fs::create_dir_all(join(&nw, "out"))?;
        let data = self.units()?;
        let mut sb = format!("# 符号任务：《{}》{NL}{NL}", self.title);
        sb.push_str(&format!("把结果写入 `{}`。{NL}{NL}", join(&nw, "out\\notation.json")));
        sb.push_str(&format!("## 定义与公理的原文开头（符号多在这里引入）{NL}{NL}"));
        for u in pipe(&data["units"]) {
            if !is_in(&field(u, "form"), &["definition", "axiom"]) {
                continue;
            }
            let line = ps::int(&u["line"])?;
            let end = ps::int(&u["end"])?;
            let first = self.section(&field(u, "section"), line, end.min(line + 5), 6)?;
            let mut first = SPACES.replace_all(&first, " ").into_owned();
            if ps::len16(&first) > 220 {
                first = format!("{}…", ps::cut16(&first, 220));
            }
            let at = if truthy(&u["address"]) { format!(" [[{}]]", field(u, "address")) } else { String::new() };
            sb.push_str(&format!("- {}{at}：{first}{NL}", field(u, "id")));
        }
        sb.push_str(&format!("{NL}## 引入记号的句子（记作、记为、表示、令）{NL}{NL}"));
        let dir = self.path("sections");
        if !Path::new(&dir).is_dir() {
            bail!("Cannot find path '{dir}' because it does not exist.");
        }
        let mut names = ps::child_files(&dir, "s", ".md");
        ps::ps_sort(&mut names, |a, b| ps::culture_cmp(a, b));
        let mut count = 0;
        for name in &names {
            let mut n = 0;
            for line in ps::read_lines(&join(&dir, name))? {
                n += 1;
                if count >= 200 {
                    break;
                }
                if line.contains('$') && NOTATION_WORD.is_match(&line) {
                    let mut clip = SPACES.replace_all(&line, " ").trim().to_string();
                    if ps::len16(&clip) > 160 {
                        clip = format!("{}…", ps::cut16(&clip, 160));
                    }
                    sb.push_str(&format!("- `sections/{name}:{n}` {clip}{NL}"));
                    count += 1;
                }
            }
        }
        let job = join(&nw, "job.md");
        util::write_text(&job, &sb)?;
        let doc = join(&nw, "dsh-math-notation-instructions.zh.md");
        let instructions = util::read_text(self.script_file("dsh-math-notation-instructions.zh.md"))?;
        util::write_text(&doc, &instructions.replace("{{KEY}}", &self.key).replace("{{STAGING}}", &self.p.staging))?;
        out_last(&obj(vec![
            ("candidates", json!(count)),
            (
                "jobs",
                json!([obj(vec![
                    ("id", json!("notation")),
                    ("files", json!([doc, job])),
                    ("prompt", json!("按以上说明选出本书的符号，写出 JSON 文件。最后只回复一行 JSON。")),
                ])]),
            ),
        ]))
    }

    fn step_notation_apply(&mut self) -> Result<()> {
        let file = join(&self.notation_work(), "out\\notation.json");
        if !ps::exists(&file) {
            return out_last(&obj(vec![("ok", json!(false)), ("error", json!("no notation.json"))]));
        }
        let raw = read_json(&file)?;
        let data = self.units()?;
        let (symbols, title, body) = notation_table(&raw, &data, &self.key, &self.title, self.p.max_symbols);
        if symbols == 0 && !pipe(&raw["symbols"]).is_empty() {
            return out_last(&obj(vec![
                ("ok", json!(false)),
                ("symbols", json!(0)),
                ("card", Value::Null),
                ("disposition", json!("malformed")),
                ("error", json!("notation.json contains non-empty symbols list with 0 valid rows")),
            ]));
        }
        let style_faults = check_rendered_r_faults(&[json!({
            "address": format!("{}/1|notation", self.key),
            "title": title,
            "body": body,
            "type": "idea",
            "category": "notation",
            "book": self.key,
        })])?;
        if !style_faults.is_empty() {
            return out_last(&obj(vec![
                ("ok", json!(false)),
                ("symbols", json!(symbols)),
                ("card", Value::Null),
                ("disposition", json!("style_faults")),
                ("error", json!(style_faults.join(" | "))),
            ]));
        }
        let disposition = if symbols == 0 { "no_symbols" } else { "applied" };
        let mut address = Value::Null;
        if self.p.apply && symbols > 0 {
            let key = self.key.clone();
            let tree = read_one(self.zt()?, "get_tree", json!({ "tree": key }))?;
            let existing = pipe(&tree["cards"]).into_iter().find(|c| NOTATION_TITLE.is_match(&field(c, "title"))).cloned();
            address = match existing {
                Some(card) => self.write_one("edit_card", json!({ "at": field(&card, "address"), "title": title, "body": body }))?,
                None => self.write_one("create_successor", json!({ "at": format!("{key}/1"), "kind": "side", "title": title, "body": body }))?,
            };
        }
        util::write_text(self.path("notation.md"), &body)?;
        // The ledger's `notation` check reads this: which answer was applied, with which
        // symbol bound, and the exact Card it wrote. Availability is what dependent work needs.
        save_json(
            &join(&self.notation_work(), "applied.json"),
            &obj(vec![
                ("schema_version", json!(1)),
                ("kind", json!("notation_apply")),
                ("applied", json!(self.p.apply)),
                ("symbols", json!(symbols)),
                ("max_symbols", json!(self.p.max_symbols)),
                ("card", address.clone()),
                ("title", json!(title)),
                ("body_sha256", json!(crate::canon::sha256_hex(body.as_bytes()))),
                ("disposition", json!(disposition)),
            ]),
        )?;
        out_last(&obj(vec![
            ("ok", json!(true)),
            ("symbols", json!(symbols)),
            ("card", address),
            ("disposition", json!(disposition)),
        ]))
    }

    // --- boundary --------------------------------------------------------------------------------

    fn boundary_work(&self) -> String {
        join(&self.work, "boundary")
    }

    fn step_boundary(&mut self) -> Result<()> {
        let index = read_math_artifact(&join(&self.work, "index.json"))?;
        let allocation = read_math_artifact(&self.units_file())?;
        let faults = math_denominator_faults(index.as_ref(), allocation.as_ref(), true);
        if let Some((rule, fault)) = faults.first() {
            anyhow::bail!("{rule}: {fault}");
        }
        let index = index.as_ref().context("the boundary statement index is missing")?;
        let sections = prepared_sections(&self.p.staging, &self.manifest)?;
        if let Some(fault) = math_source_fault(&index["projection"], &sections) {
            anyhow::bail!("M19: {fault}");
        }
        let allocation = allocation.as_ref().context("the boundary allocation is missing")?;
        let units = pipe(&allocation["units"]);
        let mut addresses = std::collections::HashSet::new();
        if units.iter().any(|unit| {
            let address = field(unit, "address");
            address.is_empty() || !addresses.insert(ps::key(&address))
        }) {
            anyhow::bail!("M0: the boundary denominator has missing or duplicate unit addresses");
        }
        let bw = self.boundary_work();
        std::fs::create_dir_all(join(&bw, "out"))?;
        let mut todo: Vec<(Value, Value, Vec<String>)> = Vec::new();
        let mut unbuilt = 0usize;
        let forms: Vec<&str> = std::iter::once("definition").chain(RESULTS.iter().copied()).collect();
        for u in units.into_iter().cloned() {
            if !is_in(&field(&u, "form"), &forms) {
                continue;
            }
            let model = self.get(&u["address"], "get_model")?;
            if model["head"]["address"] != u["address"]
                || !model["parts"].is_array() || !model["math"].is_object()
            {
                anyhow::bail!("M0: an incomplete Model read for boundary unit {}", field(&u, "address"));
            }
            if !boundary_ready(&model) {
                unbuilt += 1;
                continue;
            }
            let facets: Vec<String> = pipe(&model["parts"]).into_iter().map(|p| field(p, "facet")).collect();
            let mut need: Vec<String> = Vec::new();
            if eq(&field(&u, "form"), "definition") {
                if !facets.iter().any(|f| EXAMPLE_FACET.is_match(f)) {
                    need.push("example".into());
                }
                if !facets.iter().any(|f| NON_EXAMPLE_FACET.is_match(f)) {
                    need.push("non_example".into());
                }
            } else {
                let roles: Vec<String> = facets
                    .iter()
                    .filter(|f| ROLE_FACET.is_match(f))
                    .filter_map(|f| H_LABEL.captures(f).map(|m| m[1].to_string()))
                    .collect();
                let missing: Vec<String> =
                    pipe(&model["math"]["labels"]).into_iter().map(s).filter(|l| STARTS_H.is_match(l) && !is_in(l, &roles)).collect();
                if !missing.is_empty() {
                    need.push(format!("hypotheses:{}", missing.join(",")));
                }
            }
            if !need.is_empty() {
                todo.push((u, model, need));
            }
        }
        let mut jobs: Vec<Value> = Vec::new();
        let mut batches = Map::new();
        let per_job = if todo.is_empty() { 1 } else { self.per_job()? };
        for (k, share) in todo.chunks(per_job).enumerate() {
            let name = format!("b-{}", ps::d2(k as i64 + 1));
            let mut sb = format!("# 边界任务 {name}：《{}》{NL}{NL}", self.title);
            sb.push_str(&format!(
                "把结果写入 `{}`。只读本文件，不读其他文件。补写许可：`{}`。{NL}{NL}",
                join(&bw, &format!("out\\{name}.json")),
                self.p.supply
            ));
            for (u, model, need) in share {
                sb.push_str(&format!("## [[{}]] {}（{}）{NL}{NL}", field(u, "address"), field(u, "id"), field(u, "form")));
                sb.push_str(&format!("要写：{}{NL}{NL}", need.join("；")));
                sb.push_str(&format!("### 模型卡正文{NL}{NL}{}{NL}{NL}", field(&model["head"], "body")));
                let steps: Vec<String> = pipe(&model["build"]["order"])
                    .into_iter()
                    .filter(|o| eq(&field(o, "line"), "main"))
                    .map(|o| format!("- [[{}]] {}：{}", field(o, "address"), field(o, "facet"), field(o, "title")))
                    .collect();
                if !steps.is_empty() {
                    sb.push_str(&format!("### 主线（证明的各步）{NL}{NL}{}{NL}{NL}", steps.join("\n")));
                }
                let bodies: Vec<String> = pipe(&model["parts"])
                    .into_iter()
                    .filter(|p| PROOF_BODY_FACET.is_match(&field(p, "facet")))
                    .map(|p| format!("#### [[{}]] {}\n{}", field(p, "address"), field(p, "facet"), field(p, "body")))
                    .collect();
                if !bodies.is_empty() {
                    sb.push_str(&format!("### 证明分卡正文{NL}{NL}{}{NL}{NL}", bodies.join("\n\n")));
                }
                let source = self.section(&field(u, "section"), ps::int(&u["line"])?, ps::int(&u["end"])?, 60)?;
                sb.push_str(&format!("### 原文{NL}{NL}{source}{NL}{NL}"));
            }
            let supply_flag = if eq(&self.p.supply, "none") { " -Supply none" } else { "" };
            sb.push_str(&format!(
                "## 自查（SELF-CHECK）{NL}{NL}写完 JSON 文件后运行下面的命令。它按程序写入时的同一套规则检查你写的分卡标题与正文；改好后再运行，直到输出 `faults: 0`。{NL}{NL}```{NL}zt-digest math -Step boundary-check -Staging \"{}\" -Job {name}{supply_flag}{NL}```{NL}",
                self.p.staging
            ));
            let job = join(&bw, &format!("{name}.md"));
            util::write_text(&job, &sb)?;
            batches.insert(name.clone(), Value::Array(share.iter().map(|(u, _, _)| u["address"].clone()).collect()));
            jobs.push(obj(vec![
                ("id", json!(name)),
                ("files", json!([self.script_file("dsh-math-boundary-instructions.zh.md"), job])),
                ("prompt", json!(format!("按以上说明写出 {name} 的 JSON 文件。最后只回复一行 JSON。"))),
            ]));
        }
        save_json(&join(&bw, "state.json"), &obj(vec![("batches", Value::Object(batches.clone())), ("created", json!({}))]))?;
        // The ledger adapter reads this plan: one boundary obligation per planned unit (R239).
        let mut planned: Vec<Value> = Vec::new();
        for (u, _, need) in &todo {
            planned.push(obj(vec![
                ("unit", u["address"].clone()),
                ("id", u["id"].clone()),
                ("form", u["form"].clone()),
                ("group", u["group"].clone()),
                ("need", json!(need)),
            ]));
        }
        save_json(&join(&bw, "plan.json"), &obj(vec![("schema_version", json!(1)), ("units", json!(planned)), ("batches", Value::Object(batches))]))?;
        out_last(&obj(vec![("units", json!(todo.len())), ("unbuilt", json!(unbuilt)), ("jobs", json!(jobs))]))
    }

    fn unit_meta_map(&self) -> CiMap<(String, String)> {
        let mut map = CiMap::new();
        if let Ok(data) = self.units() {
            for u in pipe(&data["units"]) {
                let addr = field(u, "address");
                if !addr.is_empty() {
                    map.insert(&addr, (field(u, "form"), field(u, "level")));
                }
            }
        }
        map
    }

    fn boundary_draft_faults(&self, name: &str) -> Result<Vec<String>> {
        let bw = self.boundary_work();
        let state = read_json(&join(&bw, "state.json"))?;
        if !state["batches"][name].is_array() {
            bail!("no boundary job {name} in {}", join(&bw, "state.json"));
        }
        let batch: Vec<String> = pipe(&state["batches"][name]).into_iter().map(s).collect();
        let file = join(&bw, &format!("out\\{name}.json"));
        if !ps::exists(&file) {
            return Ok(vec![format!("没有答案文件 {file}")]);
        }
        let answer = match read_json(&file) {
            Ok(a) => a,
            Err(e) => return Ok(vec![format!("答案不是合法的 JSON：{e}")]),
        };
        self.boundary_answer_faults(name, &batch, &answer)
    }

    fn boundary_answer_faults(&self, name: &str, batch: &[String], answer: &Value) -> Result<Vec<String>> {
        let none = eq(&self.p.supply, "none");
        let meta = self.unit_meta_map();
        let mut entries: Vec<Value> = Vec::new();
        for (idx, item) in pipe(&answer["items"]).into_iter().enumerate() {
            let unit = field(item, "unit");
            if !is_in(&unit, batch) {
                return Ok(vec![format!("`{name}` 答案包含不属于本作业的单元 `{unit}`")]);
            }
            let (form, level) = meta.get(&unit).cloned().unwrap_or_default();
            let (pieces, _) = render_boundary_pieces(item, &unit, none);
            let mut has_counter = false;
            for (pidx, p) in pieces.into_iter().enumerate() {
                let mut body = p.body.clone();
                if p.role && has_counter {
                    body = format!("{body}\n\n去掉 {} 的反例：[[{unit}]]。", p.hypothesis);
                }
                let mut entry = json!({
                    "address": format!("{unit}|boundary:{idx}:{pidx}"),
                    "title": p.title,
                    "body": body,
                    "facet": p.facet,
                    "type": "model",
                    "category": "part",
                });
                if !form.is_empty() {
                    entry["form"] = json!(form);
                }
                if !level.is_empty() {
                    entry["level"] = json!(level);
                }
                entries.push(entry);
                has_counter = COUNTER_FACET.is_match(&p.facet);
            }
        }
        check_rendered_r_faults(&entries)
    }

    fn step_boundary_check(&mut self) -> Result<()> {
        let id = self.p.job.trim().to_string();
        if id.is_empty() {
            bail!("-Job is required");
        }
        let faults = self.boundary_draft_faults(&id)?;
        for f in &faults {
            util::print_line(f)?;
        }
        util::print_line(&format!("faults: {}", faults.len()))?;
        Ok(())
    }

    fn step_boundary_apply(&mut self) -> Result<()> {
        let bw = self.boundary_work();
        let _lock = math_work_lock(&bw, "boundary-write.lock")?;
        let state_file = join(&bw, "state.json");
        let mut state = read_json(&state_file)?;
        if !state["batches"].is_object() || !state["created"].is_object() {
            bail!("boundary state has no batches or created list");
        }
        if state["apply_ops"].is_null() {
            state["apply_ops"] = json!({});
        } else if !state["apply_ops"].is_object() {
            bail!("invalid boundary operation checkpoint");
        }
        let batch_names = ps::keys(&state["batches"]);
        let run = math_run_key(&self.p.staging, &self.key)?;
        let none = eq(&self.p.supply, "none");
        let mut pre_faults = Vec::new();
        for name in &batch_names {
            let file = join(&bw, &format!("out\\{name}.json"));
            if !ps::exists(&file) {
                continue;
            }
            let answer_bytes = std::fs::read(&file)?;
            let hash = crate::canon::sha256_hex(&answer_bytes);
            let frozen = &state["apply_ops"][name];
            if frozen.is_object() {
                if frozen["answer_hash"] != hash {
                    bail!("boundary answer {name} changed after its operations were frozen");
                }
                continue;
            }
            if state["created"][name].is_array() {
                // A completed batch from before identified boundary writes.
                continue;
            }
            let batch = state["batches"][name].as_array().context("invalid boundary batch")?;
            let answer = ps::parse_json(std::str::from_utf8(&answer_bytes)?.trim_start_matches('\u{FEFF}'))?;
            let units = batch.iter().map(s).collect::<Vec<_>>();
            pre_faults.extend(self.boundary_answer_faults(name, &units, &answer)?);
            let (ops, skipped) = plan_boundary_ops(&run, name, batch, &answer, none)?;
            math_batch_ranges(&ops)?;
            state["apply_ops"][name] = json!({"answer_hash": hash, "operations": ops, "skipped_supplied": skipped, "receipts": []});
        }
        if !pre_faults.is_empty() {
            bail!("boundary drafts failed zt-check: {}", pre_faults.join(" | "));
        }
        if state["apply_ops"].as_object().is_some_and(|batches| !batches.is_empty()) {
            let view = self.zt()?.archive_view()?;
            let id = &view["archive_identity"]["id"];
            if state["apply_archive_id"].is_null() {
                state["apply_archive_id"] = id.clone();
            } else if &state["apply_archive_id"] != id {
                bail!("boundary operations were frozen for a different archive");
            }
            save_math_checkpoint(&state_file, &state)?;
        }

        let mut made = 0;
        let mut skipped = 0;
        for name in &batch_names {
            let Some(ops) = state["apply_ops"][name]["operations"].as_array().cloned() else {
                made += ps::list(&state["created"][name]).len();
                continue;
            };
            skipped += state["apply_ops"][name]["skipped_supplied"].as_u64().unwrap_or(0) as usize;
            let mut receipts = state["apply_ops"][name]["receipts"].as_array().context("invalid boundary receipts")?.clone();
            let mut created = state["created"][name].as_array().cloned().unwrap_or_default();
            if receipts.len() != created.len() || receipts.len() > ops.len() {
                bail!("boundary checkpoint for {name} has inconsistent receipts");
            }
            for chunk in math_batch_ranges(&ops)? {
                if chunk.end <= receipts.len() {
                    continue;
                }
                if chunk.start != receipts.len() {
                    bail!("boundary checkpoint for {name} ends inside a batch");
                }
                let chunk = &ops[chunk];
                let reply = math_batch_call(self.zt()?, json!({"items": math_batch_items(chunk)}))?;
                let rows = math_batch_receipts(&reply, chunk)?;
                let mut addresses = HashMap::new();
                for (op, row) in chunk.iter().zip(rows) {
                    let receipt = &row["result"];
                    let address = receipt["address"].as_str().filter(|at| !at.is_empty()).context("boundary create receipt has no address")?;
                    let reviewed = receipt["after_fingerprint"].as_str().filter(|fp| !fp.is_empty())
                        .context("boundary create receipt has no after_fingerprint")?;
                    let partner = op["partner_ref"].as_str().map(|reference| {
                        addresses.get(reference).copied().context("boundary role receipt has no counterexample in its batch")
                    }).transpose()?;
                    addresses.insert(op["client_ref"].as_str().context("boundary operation has no reference")?, address);
                    created.push(json!({
                        "address": address, "unit": op["unit"], "facet": op["facet"], "supplied": op["supplied"],
                        "partner": partner, "card_id": receipt["card_id"], "reviewed_fingerprint": reviewed,
                    }));
                }
                receipts.extend_from_slice(rows);
                state["created"][name] = json!(created);
                state["apply_ops"][name]["receipts"] = json!(receipts);
                save_math_checkpoint(&state_file, &state)?;
            }
            if ops.is_empty() && state["created"][name].is_null() {
                state["created"][name] = json!([]);
                save_math_checkpoint(&state_file, &state)?;
            }
            made += created.len();
        }

        let mut addresses = Vec::new();
        for name in &batch_names {
            for candidate in pipe(&state["created"][name]).into_iter().filter(|c| truthy(&c["supplied"])) {
                addresses.extend([field(candidate, "unit"), field(candidate, "address")]);
            }
        }
        let cards = if addresses.is_empty() { HashMap::new() } else { read_math_cards(self.zt()?, &addresses)?.0 };
        let mut reviews = Vec::new();
        for name in batch_names {
            let supplied: Vec<&Value> = pipe(&state["created"][&name]).into_iter().filter(|c| truthy(&c["supplied"])).collect();
            if !supplied.is_empty() {
                let mut sb = format!("# 复核任务 {name}{NL}{NL}");
                sb.push_str(&format!("把结论写入 `{}`。只读本文件。{NL}{NL}", join(&bw, &format!("out\\v-{name}.json"))));
                for c in supplied {
                    let unit_card = math_card(&cards, &field(c, "unit"))?;
                    let card = math_card(&cards, &field(c, "address"))?;
                    if c["card_id"].is_string() && c["card_id"] != card["card_id"] {
                        bail!("boundary candidate {} moved before its review was written", c["address"]);
                    }
                    if let Some(reviewed) = c["reviewed_fingerprint"].as_str()
                        && reviewed != calls::authored_fingerprint(card)
                    {
                        bail!("boundary candidate {} changed before its review was written", c["address"]);
                    }
                    sb.push_str(&format!("## [[{}]] {}：{}{NL}{NL}{}{NL}{NL}", field(c, "address"), field(c, "facet"), field(&card, "title"), field(&card, "body")));
                    sb.push_str(&format!(
                        "### 所属单元 [[{}]] {}{NL}{NL}{}{NL}{NL}",
                        field(c, "unit"),
                        field(&unit_card, "title"),
                        field(&unit_card, "body")
                    ));
                }
                // The self-check (Rudin pilot 2026-11-23: two review jobs left their last candidate without a verdict).
                sb.push_str(&format!(
                    "## 自查（SELF-CHECK）{NL}{NL}写完 JSON 文件后运行下面的命令。它列出缺判定、判定不合格或不属于本任务的地址；改好后再运行，直到输出 `faults: 0`。{NL}{NL}```{NL}zt-digest math -Step boundary-review-check -Staging \"{}\" -Job v-{name}{NL}```{NL}",
                    self.p.staging
                ));
                let job = join(&bw, &format!("v-{name}.md"));
                util::write_text(&job, &sb)?;
                reviews.push(obj(vec![
                    ("id", json!(format!("v-{name}"))),
                    ("files", json!([self.script_file("dsh-math-boundary-review.zh.md"), job])),
                    ("prompt", json!(format!("按以上说明复核这些补写的分卡，写出 v-{name} 的 JSON 文件，运行任务文件末尾的自查直到 `faults: 0`。最后只回复一行 JSON。"))),
                ]));
            }
        }
        out_last(&obj(vec![("created", json!(made)), ("skipped_supplied", json!(skipped)), ("jobs", json!(reviews))]))
    }

    /// The self-check of one boundary review answer: one fault per line, then `faults: N`. Every supplied
    /// candidate of the batch needs `ok` or `wrong`, a `wrong` needs its reason, and no verdict names an
    /// address the job did not list.
    fn step_boundary_review_check(&mut self) -> Result<()> {
        let id = self.p.job.trim().to_string();
        if id.is_empty() {
            bail!("-Job is required");
        }
        let name = id.strip_prefix("v-").unwrap_or(&id).to_string();
        let bw = self.boundary_work();
        let state = read_json(&join(&bw, "state.json"))?;
        if !state["created"][name.as_str()].is_array() {
            bail!("no boundary review job {id} in {}", join(&bw, "state.json"));
        }
        let asked: Vec<String> = pipe(&state["created"][name.as_str()]).into_iter().filter(|c| truthy(&c["supplied"])).map(|c| field(c, "address")).collect();
        let file = join(&bw, &format!("out\\v-{name}.json"));
        let mut faults = Vec::new();
        if !ps::exists(&file) {
            faults.push(format!("没有答案文件 {file}"));
        } else {
            match read_json(&file) {
                Err(e) => faults.push(format!("答案不是合法的 JSON：{e}")),
                Ok(answer) => {
                    let verdicts = pipe(&answer["verdicts"]);
                    for v in &verdicts {
                        let at = field(v, "address");
                        if !asked.iter().any(|a| eq(a, &at)) {
                            faults.push(format!("[[{at}]] 不是本任务列出的地址"));
                        }
                    }
                    for at in &asked {
                        match verdicts.iter().find(|v| eq(&field(v, "address"), at)) {
                            None => faults.push(format!("[[{at}]] 没有判定")),
                            Some(v) => match field(v, "verdict").as_str() {
                                "ok" => {}
                                "wrong" if !field(v, "reason").trim().is_empty() => {}
                                "wrong" => faults.push(format!("[[{at}]] 判为 wrong，但没有写理由")),
                                other => faults.push(format!("[[{at}]] 的判定是 {other:?}，只能是 ok 或 wrong")),
                            },
                        }
                    }
                }
            }
        }
        for f in &faults {
            util::print_line(f)?;
        }
        util::print_line(&format!("faults: {}", faults.len()))?;
        Ok(())
    }

    fn step_boundary_settle(&mut self) -> Result<()> {
        let bw = self.boundary_work();
        let _lock = math_work_lock(&bw, "boundary-write.lock")?;
        let state_file = join(&bw, "state.json");
        let mut state = read_json(&state_file)?;
        for (name, batch) in state["apply_ops"].as_object().into_iter().flatten() {
            let planned = batch["operations"].as_array().context("invalid frozen boundary operations")?;
            let receipts = batch["receipts"].as_array().context("invalid boundary create receipts")?;
            if planned.len() != receipts.len() {
                bail!("boundary batch {name} is still being applied");
            }
        }
        let mut wrong: CiMap<String> = CiMap::new();
        let mut kept = 0;
        // Every candidate keeps its own disposition: what it is, whether the book gave it,
        // the independent review of a supplied one, and what the settle did with it. A
        // batch count is never the record (R239).
        let mut reviews: Vec<Value> = Vec::new();
        let mut candidates: Vec<Value> = Vec::new();
        let mut unreviewed = 0;
        for name in ps::keys(&state["created"]) {
            let file = join(&bw, &format!("out\\v-{name}.json"));
            let answer = if ps::exists(&file) { read_json(&file)? } else { Value::Null };
            let verdicts = pipe(&answer["verdicts"]);
            let created = pipe(&state["created"][&name]);
            for c in created.iter() {
                let mut candidate = (*c).clone();
                if let Some(map) = candidate.as_object_mut() {
                    map.insert("batch".into(), json!(name));
                }
                candidates.push(candidate);
            }
            for c in created.iter().filter(|c| truthy(&c["supplied"])) {
                let address = field(c, "address");
                let v = verdicts.iter().find(|v| eq(&field(v, "address"), &address));
                let (verdict, reason) = match v.filter(|v| truthy(v)) {
                    Some(v) if eq(&field(v, "verdict"), "wrong") => ("wrong", field(v, "reason")),
                    Some(v) if eq(&field(v, "verdict"), "ok") => ("ok", String::new()),
                    _ => {
                        unreviewed += 1;
                        ("unreviewed", String::new())
                    }
                };
                reviews.push(obj(vec![
                    ("batch", json!(name)),
                    ("unit", c["unit"].clone()),
                    ("address", json!(address)),
                    ("verdict", json!(verdict)),
                    ("reason", json!(reason)),
                ]));
                if verdict == "unreviewed" {
                    continue;
                }
                if verdict == "ok" {
                    kept += 1;
                    continue;
                }
                // The part that names a wrong counterexample goes with it.
                wrong.insert(&address, reason.clone());
                for p in created.iter().filter(|p| !p["partner"].is_null() && eq(&field(p, "partner"), &address)) {
                    wrong.insert(&field(p, "address"), reason.clone());
                }
            }
        }
        let moves_log = join(&bw, "settle-moves.jsonl");
        let deletion_log = join(&bw, "settle-deletions.jsonl");
        let pending_path = join(&bw, "settle-pending.json");
        let settled_file = join(&bw, "settled.json");
        let mut renames = read_settle_journal(&moves_log)?;
        let mut deleted = read_settle_journal(&deletion_log)?;
        let previous = read_math_artifact(&settled_file)?.unwrap_or(Value::Null);
        if renames.is_empty() && let Some(prior_moves) = previous["renames"].as_array() {
            append_settle_journal(&moves_log, prior_moves)?;
            renames.extend_from_slice(prior_moves);
        }
        // Completed settlements from the old implementation predate the deletion journal.
        if deleted.is_empty() && previous["deleted"].is_array() {
            deleted = previous["deleted"].as_array().cloned().unwrap_or_default();
            append_settle_journal(&deletion_log, &deleted)?;
        }

        let mut pending = read_math_artifact(&pending_path)?.unwrap_or(Value::Null);
        if pending.is_object() {
            let recorded = deleted.iter().filter_map(|row| row["op_key"].as_str()).collect::<HashSet<_>>();
            let ops = pending["operations"].as_array().context("invalid pending boundary operations")?;
            let already = ops.iter().filter(|op| op["op_key"].as_str().is_some_and(|key| recorded.contains(key))).count();
            if already == 0 {
                let records = pending["records"].as_array().context("invalid pending boundary deletions")?;
                if records.iter().any(|record| {
                    wrong.get(&field(record, "address")).map(String::as_str) != record["reason"].as_str()
                }) {
                    bail!("boundary review changed while a confirmed deletion batch is pending");
                }
                let view = self.zt()?.archive_view()?;
                if view["archive_identity"]["id"] != pending["archive_id"] {
                    bail!("boundary deletion batch belongs to a different archive");
                }
                sync_settle_moves(&moves_log, &mut renames, &deleted)?;
                let deleted_keys = deleted.iter().map(|row| field(row, "address").to_ascii_lowercase()).collect::<HashSet<_>>();
                let back = settle_rename_back(&renames, &deleted_keys);
                commit_boundary_deletes(self.zt()?, &pending_path, &deletion_log, &mut pending, &mut deleted, &back)?;
            } else if already == ops.len() {
                save_math_checkpoint(&pending_path, &Value::Null)?;
            } else {
                bail!("boundary deletion journal ends inside a committed batch");
            }
        }
        sync_settle_moves(&moves_log, &mut renames, &deleted)?;

        let deleted_by_address = deleted.iter().map(|row| (field(row, "address").to_ascii_lowercase(), row)).collect::<HashMap<_, _>>();
        let mut deleted_keys = deleted_by_address.keys().cloned().collect::<HashSet<_>>();
        let mut back = settle_rename_back(&renames, &deleted_keys);
        let mut live = HashMap::new();
        let mut seen = HashSet::new();
        let mut addresses = Vec::new();
        for candidate in &candidates {
            let original = field(candidate, "address");
            let key = original.to_ascii_lowercase();
            if original.is_empty() || !seen.insert(key.clone()) {
                bail!("empty or duplicate boundary candidate address {original:?}");
            }
            if deleted_by_address.contains_key(&key) {
                if wrong.get(&original).is_none() {
                    bail!("boundary candidate {original:?} was deleted by an earlier review");
                }
                continue;
            }
            let target = resolve_settle_address(&original, &renames);
            addresses.push(target.clone());
            live.insert(key, target);
        }
        let (cards, view) = read_math_cards(self.zt()?, &addresses)
            .context("cannot settle boundary: a surviving candidate Card is missing or the Card read failed")?;
        for field in ["apply_archive_id", "settle_archive_id"] {
            if state[field].is_string() && state[field] != view.identity["id"] {
                bail!("boundary candidates belong to a different archive");
            }
        }
        state["settle_archive_id"] = view.identity["id"].clone();
        let mut current_revision = Some(view.revision);
        let mut original_cards = state["settle_cards"].as_object().cloned().unwrap_or_default();
        for candidate in pipe(&previous["candidates"]) {
            let original = field(candidate, "address").to_ascii_lowercase();
            if candidate["fingerprint"].is_string() && !original_cards.contains_key(&original) {
                original_cards.insert(original, json!({"fingerprint": candidate["fingerprint"], "card_id": candidate["card_id"]}));
            }
        }
        for candidate in &mut candidates {
            let at = field(candidate, "address");
            let key = at.to_ascii_lowercase();
            if let Some(target) = live.get(&key) {
                let card = math_card(&cards, target)?;
                let restored_fp = verify_boundary_candidate_fingerprint(
                    candidate, original_cards.get(&key), card, &back, &at, target,
                )?;
                let original = original_cards.entry(key.clone()).or_insert_with(|| json!({
                    "fingerprint": restored_fp, "card_id": card["card_id"],
                }));
                let expected_id = candidate["card_id"].as_str().or_else(|| original["card_id"].as_str());
                if expected_id.is_some() && expected_id != card["card_id"].as_str() {
                    bail!("boundary candidate {at:?} resolves to a different Card at {target:?}");
                }
            }
            candidate["fingerprint"] = original_cards.get(&key).map(|c| c["fingerprint"].clone())
                .or_else(|| deleted_by_address.get(&key).map(|row| row["removed"].clone()))
                .filter(Value::is_string).with_context(|| format!("missing fingerprint for boundary candidate {at:?}"))?;
        }
        state["settle_cards"] = Value::Object(original_cards);
        save_math_checkpoint(&state_file, &state)?;

        // Delete the last Card first. Each preview translates start-of-batch addresses through
        // its own moves. The journal performs the same translation between committed batches.
        let mut order = wrong.keys().into_iter().filter(|at| live.contains_key(&at.to_ascii_lowercase())).collect::<Vec<_>>();
        ps::ps_sort(&mut order, |a, b| ps::culture_cmp(&order_key(&live[&b.to_ascii_lowercase()]), &order_key(&live[&a.to_ascii_lowercase()])));
        let by_address = candidates.iter().map(|c| (field(c, "address").to_ascii_lowercase(), c)).collect::<HashMap<_, _>>();
        let run = math_run_key(&self.p.staging, &self.key)?;
        let mut start = 0;
        while start < order.len() {
            let mut size = MATH_BATCH_ITEMS.min(order.len() - start);
            let (ops, records, preview) = loop {
                let mut ops = Vec::new();
                let mut records = Vec::new();
                for at in &order[start..start + size] {
                    let key = at.to_ascii_lowercase();
                    let candidate = by_address[&key];
                    let target = resolve_settle_address(&field(candidate, "address"), &renames);
                    let card = math_card(&cards, &live[&key])?;
                    let op_key = math_operation_key(&run, "boundary-settle", &json!([candidate["address"], target, card["card_id"]]))?;
                    ops.push(json!({
                        "op_key": op_key, "client_ref": format!("d{}", start + ops.len()), "tool": "delete_card",
                        "arguments": {"at": target},
                    }));
                    let record = json!({
                        "address": candidate["address"], "unit": candidate["unit"], "facet": card["facet"],
                        "target": target, "card_id": card["card_id"], "removed": candidate["fingerprint"],
                        "reviewed_fingerprint": candidate["reviewed_fingerprint"],
                        "reason": wrong.get(at),
                    });
                    // Later batches verify fresh Cards at the preview revision.
                    if start == 0 {
                        verify_boundary_delete_target(&record, &target, card, &back)?;
                    }
                    records.push(record);
                }
                match preview_boundary_deletes(self.zt()?, &ops) {
                    Ok(preview) => break (ops, records, preview),
                    Err(error) if size > 1 && format!("{error:#}").contains("a batch may rename or delete at most") => size /= 2,
                    Err(error) => return Err(error),
                }
            };
            let mut pending = json!({
                "archive_id": view.identity["id"], "operations": ops, "records": records,
                "confirm": preview["plan_hash"].as_str().context("boundary deletion preview has no plan hash")?,
            });
            if preview["archive_revision"].as_u64() != current_revision || start > 0 {
                verify_boundary_delete_targets(&pending, &preview, &back, |addresses| read_math_cards(self.zt()?, addresses))?;
            }
            save_math_checkpoint(&pending_path, &pending)?;
            let first_new_deletion = deleted.len();
            current_revision = commit_boundary_deletes(self.zt()?, &pending_path, &deletion_log, &mut pending, &mut deleted, &back)?;
            sync_settle_moves(&moves_log, &mut renames, &deleted)?;
            deleted_keys.extend(deleted[first_new_deletion..].iter().map(|row| field(row, "address").to_ascii_lowercase()));
            back = settle_rename_back(&renames, &deleted_keys);
            start += size;
        }
        renames.retain(|entry| truthy(&entry["moved"]) && (entry["op_key"].is_null()
            || entry["moved"].as_object().is_some_and(|moved| !moved.is_empty())));
        for row in renames.iter_mut().chain(&mut deleted) {
            if let Some(row) = row.as_object_mut() {
                row.remove("op_key");
            }
        }
        for candidate in &mut candidates {
            if let Some(candidate) = candidate.as_object_mut() {
                candidate.remove("card_id");
            }
        }
        let settled = obj(vec![
            ("schema_version", json!(1)),
            ("kind", json!("boundary_settle")),
            ("candidates", json!(candidates)),
            ("reviews", json!(reviews)),
            ("deleted", json!(deleted)),
            ("renames", json!(renames)),
            ("kept", json!(kept)),
            ("unreviewed", json!(unreviewed)),
        ]);
        save_math_checkpoint(&settled_file, &settled)?;
        out_last(&obj(vec![("kept", json!(kept)), ("deleted", json!(deleted.len())), ("unreviewed", json!(unreviewed)), ("parts", json!(deleted))]))
    }

    // --- proof -----------------------------------------------------------------------------------

    fn proof_work(&self) -> String {
        join(&self.work, "proof")
    }

    fn step_proof(&mut self) -> Result<()> {
        let pw = self.proof_work();
        std::fs::create_dir_all(join(&pw, "out"))?;
        let mut todo: Vec<(Value, Value, Vec<Value>)> = Vec::new();
        let mut planned: Vec<Value> = Vec::new();
        let mut unmet = 0usize;
        for u in self.unit_addresses()? {
            if !is_in(&field(&u, "form"), RESULTS) {
                continue;
            }
            let model = self.get(&u["address"], "get_model")?;
            match proof_decision(&u, &model) {
                ProofDecision::Review(steps) => todo.push((u, model, steps)),
                ProofDecision::Skip => {}
                ProofDecision::Unmet(reason) => {
                    unmet += 1;
                    planned.push(obj(vec![
                        ("unit", u["address"].clone()),
                        ("id", u["id"].clone()),
                        ("form", u["form"].clone()),
                        ("group", u["group"].clone()),
                        ("model", model["head"]["address"].clone()),
                        ("steps", json!([])),
                        ("unmet", json!(reason)),
                    ]));
                }
            }
        }
        let mut jobs: Vec<Value> = Vec::new();
        let mut batches = Map::new();
        let per_job = if todo.is_empty() { 1 } else { self.per_job()? };
        for (k, share) in todo.chunks(per_job).enumerate() {
            let name = format!("p-{}", ps::d2(k as i64 + 1));
            let mut sb = format!("# 证明复核任务 {name}{NL}{NL}");
            sb.push_str(&format!("把结果写入 `{}`。只读本文件。{NL}{NL}", join(&pw, &format!("out\\{name}.json"))));
            for (u, model, steps) in share {
                sb.push_str(&format!(
                    "## 单元 [[{}]] {}{NL}{NL}{}{NL}{NL}",
                    field(u, "address"),
                    field(&model["head"], "title"),
                    field(&model["head"], "body")
                ));
                // P1a M2.5: the book's own statement and proof, for the clause-level statement check and
                // the step-by-step fidelity check.
                let source = crate::model::context::owned_passages(&self.p.staging, &field(u, "address"))?;
                if source.len() > 2 {
                    sb.push_str(&format!("### 原书原文（对照用：单元的陈述要与原书陈述逐条一致，证明不漏步、不改顺序）{NL}{NL}"));
                    for text in source.iter().skip(2) {
                        sb.push_str(&format!("{}{NL}", text.replacen("### ", "#### ", 1)));
                    }
                }
                for st in steps {
                    let part = pipe(&model["parts"]).into_iter().find(|p| eq(&field(p, "address"), &field(st, "address"))).cloned().unwrap_or(Value::Null);
                    let crux = if eq(&field(st, "emphasis"), "core") { "（关键步）" } else { "" };
                    sb.push_str(&format!(
                        "### [[{}]] {}：{}{crux}{NL}{NL}{}{NL}{NL}",
                        field(st, "address"),
                        field(st, "facet"),
                        field(st, "title"),
                        field(&part, "body")
                    ));
                }
                // The text the reviewer reads, frozen (Astra round 19): a verdict on text that changed
                // since is no verdict on it.
                let mut frozen = Map::new();
                for at in std::iter::once(model["head"]["address"].clone()).chain(steps.iter().map(|st| st["address"].clone())) {
                    let card = self.get(&at, "get_card")?;
                    frozen.insert(s(&at), json!(crate::calls::authored_fingerprint(&card)));
                }
                planned.push(obj(vec![
                    ("unit", u["address"].clone()),
                    ("id", u["id"].clone()),
                    ("form", u["form"].clone()),
                    ("group", u["group"].clone()),
                    ("model", model["head"]["address"].clone()),
                    ("steps", json!(steps.iter().map(|st| obj(vec![("address", st["address"].clone()), ("facet", st["facet"].clone())])).collect::<Vec<_>>())),
                    ("fingerprints", Value::Object(frozen)),
                ]));
            }
            batches.insert(name.clone(), Value::Array(share.iter().map(|(u, _, _)| u["address"].clone()).collect()));
            sb.push_str(&proof_self_check(&self.p.staging, &name));
            let job = join(&pw, &format!("{name}.md"));
            util::write_text(&job, &sb)?;
            jobs.push(obj(vec![
                ("id", json!(name)),
                ("files", json!([self.script_file("dsh-math-proof-review.zh.md"), job])),
                ("prompt", json!(format!("按以上说明复核这些证明，写出 {name} 的 JSON 文件，运行任务文件末尾的自查直到 `faults: 0`。最后只回复一行 JSON。"))),
            ]));
        }
        // The ledger adapter reads this plan: one proof obligation per selected formal result (R240), and
        // one unmet obligation per result the source proves and the unit does not (Bug C).
        save_json(&join(&pw, "plan.json"), &obj(vec![("schema_version", json!(1)), ("units", json!(planned)), ("batches", Value::Object(batches))]))?;
        out_last(&obj(vec![("units", json!(todo.len())), ("unmet", json!(unmet)), ("jobs", json!(jobs))]))
    }

    fn step_proof_apply(&mut self) -> Result<()> {
        let pw = self.proof_work();
        let _lock = math_work_lock(&pw, "proof-write.lock")?;
        let out = join(&pw, "out");
        let plan = read_json(&join(&pw, "plan.json"))?;
        let plan_hash = crate::canon::sha256_hex(&serde_json::to_vec(&plan)?);
        let (verdicts, verdict_hashes) = read_proof_verdicts(&out)?;
        let pending_file = join(&pw, "apply-pending.json");
        let mut recovered = Value::Null;
        if let Some(mut checkpoint) = read_math_artifact(&pending_file)?.filter(Value::is_object) {
            let recheck = checkpoint["recheck"] == true;
            if checkpoint["plan_hash"] != plan_hash
                || (!recheck && checkpoint["applied"]["verdict_hashes"].as_object() != Some(&verdict_hashes))
            {
                bail!("proof answers or plan changed while a write checkpoint is pending");
            }
            let view = self.zt()?.archive_view()?;
            if view["archive_identity"]["id"] != checkpoint["applied"]["archive_id"] {
                bail!("proof edits were frozen for a different archive");
            }
            if !recheck {
                return self.finish_proof_apply(&pw, &plan, &verdicts, &mut checkpoint);
            }
            recovered = checkpoint["applied"].take();
        }
        // Which unit each reviewed step belongs to: the ledger completes one unit at a time
        // and reads the reviewed steps and the applied fixes back from this record (R240).
        let mut owner: CiMap<String> = CiMap::new();
        let mut frozen: CiMap<String> = CiMap::new();
        let mut heads: CiMap<bool> = CiMap::new();
        let mut forms: CiMap<String> = CiMap::new();
        for entry in pipe(&plan["units"]) {
            if let Some(map) = entry["fingerprints"].as_object() {
                for (at, fp) in map {
                    frozen.insert(at, s(fp));
                }
            }
            let uform = field(entry, "form");
            // A verdict on the unit's head is the clause-level statement check (P1a M2.5).
            if truthy(&entry["model"]) {
                owner.insert(&field(&entry, "model"), field(&entry, "unit"));
                heads.insert(&field(&entry, "model"), true);
                if !uform.is_empty() {
                    forms.insert(&field(&entry, "model"), uform.clone());
                }
            }
            for step in pipe(&entry["steps"]) {
                owner.insert(&field(&step, "address"), field(&entry, "unit"));
                if !uform.is_empty() {
                    forms.insert(&field(&step, "address"), uform.clone());
                }
            }
        }
        let (mut ok, mut fixed) = (0, 0);
        let mut refused: Vec<Value> = Vec::new();
        let mut reviewed: Vec<Value> = Vec::new();
        // The results of fixes this plan already accepted, in earlier apply rounds or before a crash:
        // that text is current too, beside the text the plan froze.
        let applied_file = join(&pw, "applied.json");
        let prior = if recovered.is_object() { recovered } else { read_math_artifact(&applied_file)?.unwrap_or(Value::Null) };
        let mut accepted = prior["accepted"].as_object().cloned().unwrap_or_default();
        let mut written_before: CiMap<String> = CiMap::new();
        for r in pipe(&prior["reviewed"]) {
            if r["verdict"] == "fix" && r["after"].is_string() && r["before"] != r["after"] && !field(r, "before").is_empty() {
                written_before.insert(&field(r, "address"), field(r, "before"));
            }
        }
        let addresses = verdicts.iter().filter_map(|v| {
            let address = field(v, "address");
            owner.get(&address).is_some().then_some(address)
        }).collect::<Vec<_>>();
        let (cards, view) = read_math_cards(self.zt()?, &addresses)?;
        if prior["archive_id"].is_string() && prior["archive_id"] != view.identity["id"] {
            bail!("applied proof belongs to a different archive");
        }
        accepted.retain(|address, expected| {
            cards.get(&address.to_ascii_lowercase()).is_some_and(|card| {
                expected.as_str() == Some(calls::authored_fingerprint(card).as_str())
            })
        });
        let run = math_run_key(&self.p.staging, &self.key)?;
        let mut edits = Vec::new();
        {
            for v in &verdicts {
                let address = field(v, "address");
                let reason = field(v, "reason");
                // A verdict on an address the plan never named, or a verdict that is neither ok nor fix,
                // decides nothing (Astra round 19).
                let Some(unit) = owner.get(&address).cloned() else {
                    refused.push(obj(vec![("address", json!(address)), ("reason", json!("not an address this review planned"))]));
                    continue;
                };
                let verdict = field(v, "verdict");
                let card = math_card(&cards, &address)?;
                let before = crate::calls::authored_fingerprint(card);
                // The term-link pass after the review wraps words in Term links: the text the reviewer read is
                // the same text, read with each Term link as its label.
                let read_as = {
                    let mut plain = (*card).clone();
                    plain["body"] = json!(crate::term_link::unlinked(&field(&card, "body")));
                    crate::calls::authored_fingerprint(&plain)
                };
                let stale = frozen.get(&address).is_some_and(|fp| *fp != before && *fp != read_as) && accepted.get(&address).and_then(Value::as_str) != Some(before.as_str());
                if stale || !matches!(verdict.as_str(), "ok" | "fix") {
                    let why = if stale { "the text changed after the review was planned".to_string() } else { format!("unknown verdict {verdict:?}") };
                    refused.push(obj(vec![("address", json!(address)), ("reason", json!(why))]));
                    reviewed.push(obj(vec![
                        ("unit", json!(unit)),
                        ("address", json!(address)),
                        ("verdict", json!("refused")),
                        ("reason", json!(why)),
                        ("before", json!(before)),
                    ]));
                    continue;
                }
                if verdict == "ok" {
                    ok += 1;
                    reviewed.push(obj(vec![
                        ("unit", json!(unit)),
                        ("address", json!(address)),
                        ("verdict", json!("ok")),
                        ("reason", json!(reason)),
                        ("before", json!(before)),
                    ]));
                    continue;
                }
                let refuse = |why: String, dropped: Vec<String>, refused: &mut Vec<Value>, reviewed: &mut Vec<Value>| {
                    refused.push(obj(vec![("address", json!(address)), ("reason", json!(why))]));
                    let mut entry = vec![
                        ("unit", json!(unit)),
                        ("address", json!(address)),
                        ("verdict", json!("refused")),
                        ("reason", json!(why)),
                        ("before", json!(before)),
                    ];
                    if !dropped.is_empty() {
                        entry.push(("dropped_links", json!(dropped)));
                    }
                    reviewed.push(obj(entry));
                };
                let uform = forms.get(&address).map(String::as_str).unwrap_or("");
                let (new, kept) = match judge_proof_fix(card, &field(v, "body"), heads.get(&address).is_some(), uform, "formal")? {
                    FixJudgement::Refused { why, dropped } => {
                        let why = if why == "no body" { format!("no body: {reason}") } else { why };
                        refuse(why, dropped, &mut refused, &mut reviewed);
                        continue;
                    }
                    // A fix already in place (an earlier round, or a run that stopped after writing it) is
                    // accepted as it stands.
                    FixJudgement::InPlace => {
                        fixed += 1;
                        accepted.insert(address.clone(), json!(before));
                        // Its before is the text the review read (the plan froze it), not the fixed text now in place:
                        // the ledger checks that an accepted fix changed the step (Rudin pilot 2026-11-23, 1|u).
                        let reviewed_text = frozen.get(&address).or_else(|| written_before.get(&address)).cloned().unwrap_or_else(|| before.clone());
                        reviewed.push(obj(vec![
                            ("unit", json!(unit)),
                            ("address", json!(address)),
                            ("verdict", json!("fix")),
                            ("reason", json!(reason)),
                            ("before", json!(reviewed_text)),
                            ("after", json!(before)),
                            // The same record a written fix leaves: the ledger checks each kept Link in the Card.
                            ("kept_links", json!(LINK.captures_iter(&field(&card, "body")).map(|m| m[1].to_string()).collect::<Vec<_>>())),
                        ]));
                        continue;
                    }
                    FixJudgement::Write { body, kept } => (body, kept),
                };
                let mut arguments = json!({"at": card["address"], "body": new, "base_fingerprint": before});
                if card["card_id"].is_string() {
                    arguments["card_id"] = card["card_id"].clone();
                }
                let op_key = math_operation_key(&run, "proof-apply", &json!([plan_hash, view.revision, arguments]))?;
                edits.push(json!({
                    "op_key": op_key, "client_ref": format!("p{}", edits.len()), "tool": "edit_card",
                    "arguments": arguments, "review_index": reviewed.len(),
                }));
                fixed += 1;
                reviewed.push(obj(vec![
                    ("unit", json!(unit)),
                    ("address", json!(address)),
                    ("verdict", json!("fix")),
                    ("reason", json!(reason)),
                    ("before", json!(before)),
                    ("kept_links", json!(kept)),
                ]));
            }
        }
        let applied = json!({
            "schema_version": 1, "kind": "proof_apply", "reviewed": reviewed, "ok": ok, "fixed": fixed,
            "refused": refused.len(), "accepted": accepted, "archive_id": view.identity["id"],
            "archive_revision": view.revision, "verdict_hashes": verdict_hashes,
        });
        let repair_cards = proof_repair_addresses(&applied).into_iter().map(|at| {
            Ok((at.to_ascii_lowercase(), math_card(&cards, &at)?.clone()))
        }).collect::<Result<HashMap<_, _>>>()?;
        math_batch_ranges(&edits)?;
        let mut checkpoint = json!({
            "plan_hash": plan_hash, "applied": applied, "refused_parts": refused, "edits": edits,
            "completed": 0, "repair_cards": repair_cards,
        });
        if !edits.is_empty() {
            save_math_checkpoint(&pending_file, &checkpoint)?;
        }
        self.finish_proof_apply(&pw, &plan, &verdicts, &mut checkpoint)
    }

    fn finish_proof_apply(&mut self, pw: &str, plan: &Value, verdicts: &[Value], checkpoint: &mut Value) -> Result<()> {
        let pending_file = join(pw, "apply-pending.json");
        let edits = checkpoint["edits"].as_array().context("proof checkpoint has no edits")?.clone();
        let mut completed = checkpoint["completed"].as_u64().context("proof checkpoint has no receipt count")? as usize;
        for range in math_batch_ranges(&edits)? {
            if range.end <= completed {
                continue;
            }
            if range.start != completed {
                bail!("proof checkpoint ends inside a batch");
            }
            completed = range.end;
            let chunk = &edits[range];
            let raw = self.zt()?.request("apply_batch", json!({"items": math_batch_items(chunk)}))?;
            if calls::refusal_of(&raw).is_some_and(|refusal| refusal["code"] == "write_conflict") {
                // This batch rolled back. Retain earlier receipts and let the next apply judge
                // the remaining verdicts against fresh text rather than retry the stale guard.
                checkpoint["recheck"] = json!(true);
                save_math_checkpoint(&pending_file, checkpoint)?;
            }
            let reply = calls::identified_batch_reply(raw, "proof edit batch reply is not JSON")?;
            for (op, row) in chunk.iter().zip(math_batch_receipts(&reply, chunk)?) {
                let after = row["result"]["after_fingerprint"].as_str().filter(|after| !after.is_empty())
                    .context("proof edit receipt has no after_fingerprint")?;
                let index = op["review_index"].as_u64().context("proof edit has no review index")? as usize;
                let reviewed = checkpoint["applied"]["reviewed"].get_mut(index).context("proof edit has no reviewed row")?;
                let address = field(reviewed, "address");
                reviewed["after"] = json!(after);
                checkpoint["applied"]["accepted"][address] = json!(after);
            }
            checkpoint["completed"] = json!(completed);
            save_math_checkpoint(&pending_file, checkpoint)?;
        }
        if completed != edits.len() {
            bail!("proof checkpoint receipt count exceeds its edits");
        }
        if !edits.is_empty() {
            let accepted = checkpoint["applied"]["accepted"].as_object().context("proof checkpoint has no accepted fingerprints")?;
            let addresses = accepted.keys().cloned().collect::<Vec<_>>();
            let (live, view) = read_math_cards(self.zt()?, &addresses)?;
            if view.identity["id"] != checkpoint["applied"]["archive_id"] {
                bail!("proof edit readback belongs to a different archive");
            }
            let changed = accepted.iter().find_map(|(address, expected)| {
                live.get(&address.to_ascii_lowercase()).is_none_or(|card| {
                    expected.as_str() != Some(calls::authored_fingerprint(card).as_str())
                }).then(|| address.clone())
            });
            if let Some(address) = changed {
                checkpoint["recheck"] = json!(true);
                save_math_checkpoint(&pending_file, checkpoint)?;
                bail!("proof edit at {address} no longer matches live Card; re-review before publishing");
            }
            checkpoint["applied"]["archive_revision"] = json!(view.revision);
        }
        let cards = serde_json::from_value(checkpoint["repair_cards"].clone())?;
        let applied = &mut checkpoint["applied"];
        let jobs = self.compute_proof_repair_from_applied(pw, plan, applied, verdicts, &cards)?;
        applied["repair"] = json!(jobs.len());
        applied["repair_jobs"] = json!(jobs);
        save_math_checkpoint(&join(pw, "applied.json"), applied)?;
        if ps::exists(&pending_file) {
            save_math_checkpoint(&pending_file, &Value::Null)?;
        }
        let applied = &checkpoint["applied"];
        out_last(&json!({
            "ok": applied["ok"], "fixed": applied["fixed"], "refused": applied["refused"],
            "parts": checkpoint["refused_parts"], "repair": applied["repair"],
        }))
    }

    /// The proof repair round (Rudin pilot 2026-11-23): a fix the apply refused because it drops Links goes
    /// back to its reviewer once, in a job file of its own beside the batch (`p-NN.r1.md`), with the current
    /// text, the refused text and the Links it dropped. The answer (`out\p-NN.r1.json`) comes after the batch's
    /// first answer, so the next apply reads its verdict in place of the refused one. A batch is sent once: a
    /// repair answer that drops Links again stays refused, and the unit keeps its named obligation.
    fn step_proof_repair(&mut self) -> Result<()> {
        let pw = self.proof_work();
        let applied_file = join(&pw, "applied.json");
        let plan_file = join(&pw, "plan.json");
        if !ps::exists(&applied_file) || !ps::exists(&plan_file) {
            return out_last(&json!({"ok": true, "repair": 0, "jobs": []}));
        }
        let _lock = math_work_lock(&pw, "proof-write.lock")?;
        let applied = read_json(&applied_file)?;
        if read_math_artifact(&join(&pw, "apply-pending.json"))?.is_some_and(|pending| pending.is_object()) {
            bail!("proof apply still has pending edits");
        }
        if applied["repair"] == 0 {
            return out_last(&json!({"ok": true, "repair": 0, "jobs": []}));
        }
        let (verdicts, hashes) = read_proof_verdicts(&join(&pw, "out"))?;
        if let Some(jobs) = applied["repair_jobs"].as_array() {
            if applied["verdict_hashes"].as_object() != Some(&hashes) {
                bail!("proof answers changed since proof-apply recorded its repair jobs");
            }
            return out_last(&json!({"ok": true, "repair": jobs.len(), "jobs": jobs}));
        }
        // Legacy applied records only need a read of the refused Cards that can be repaired.
        let addresses = proof_repair_addresses(&applied);
        if addresses.is_empty() {
            return out_last(&json!({"ok": true, "repair": 0, "jobs": []}));
        }
        let plan = read_json(&plan_file)?;
        let (cards, _) = read_math_cards(self.zt()?, &addresses)?;
        let jobs = self.compute_proof_repair_from_applied(&pw, &plan, &applied, &verdicts, &cards)?;
        out_last(&json!({"ok": true, "repair": jobs.len(), "jobs": jobs}))
    }

    fn compute_proof_repair_from_applied(
        &self,
        pw: &str,
        plan: &Value,
        applied: &Value,
        verdicts: &[Value],
        cards: &HashMap<String, Value>,
    ) -> Result<Vec<Value>> {
        if proof_repair_addresses(applied).is_empty() {
            return Ok(Vec::new());
        }
        let out = join(pw, "out");
        let mut heads: CiMap<bool> = CiMap::new();
        for entry in pipe(&plan["units"]) {
            if truthy(&entry["model"]) {
                heads.insert(&field(entry, "model"), true);
            }
        }
        // Each address's last verdict: the refused text and the reviewer's reason.
        let mut last = CiMap::new();
        for verdict in verdicts {
            last.insert(&field(verdict, "address"), verdict);
        }
        // The batch that reviewed each unit.
        let mut batch_of: CiMap<String> = CiMap::new();
        if let Some(map) = plan["batches"].as_object() {
            for (name, units) in map {
                for u in pipe(units) {
                    batch_of.insert(&s(u), name.clone());
                }
            }
        }
        let mut by_batch: std::collections::BTreeMap<String, Vec<Value>> = std::collections::BTreeMap::new();
        for r in pipe(&applied["reviewed"]) {
            if field(r, "verdict") != "refused" || ps::list(&r["dropped_links"]).is_empty() {
                continue;
            }
            if let Some(name) = batch_of.get(&field(r, "unit")) {
                by_batch.entry(name.clone()).or_default().push(r.clone());
            }
        }
        let repair_file = join(&pw, "repair.json");
        let mut sent = if ps::exists(&repair_file) { read_json(&repair_file)? } else { json!({}) };
        let mut jobs: Vec<Value> = Vec::new();
        for (name, items) in &by_batch {
            let answer = join(&out, &format!("{name}.r1.json"));
            // Once per batch: a batch whose repair answered is never sent again; one planned and never
            // answered (an interrupted run) is planned once more.
            if sent[name.as_str()].is_object() && ps::exists(&answer) {
                continue;
            }
            let mut sb = format!("# 证明复核：重做被退回的改写 {name}{NL}{NL}");
            sb.push_str(&format!(
                "你上次复核时给出的下列改写被退回了：改写删掉了原正文里的链接。链接是这张卡在盒子里的连接，改写删掉它，连接就断了。{NL}{NL}对下面每个地址重新判定，把结果写入 `{answer}`，格式与上次相同（`verdicts` 列表），只写下面列出的地址。只读本文件。{NL}{NL}- 仍需要改：在“现在的正文”上只改需要改的句子，保留原正文中的每一个 `[[链接]]`，包括开头的“依赖 [[…]]”行、**起点** 里的依赖行和术语链接 `[[词@地址]]`。{NL}- 你认为某个链接指错了卡：不要删它，也不要换成别的地址；保留它，在 `reason` 里写明。{NL}- 复查后认为原文没有错：写 `ok`。{NL}{NL}"
            ));
            for r in items {
                let address = field(r, "address");
                let card = math_card(cards, &address)?;
                let before = last.get(&address).copied().unwrap_or(&Value::Null);
                let dropped: Vec<String> = ps::list(&r["dropped_links"]).iter().map(|l| format!("[[{}]]", s(l))).collect();
                sb.push_str(&format!("## [[{address}]]{NL}{NL}被删掉的链接：{}{NL}{NL}", dropped.join("、")));
                if heads.get(&address).is_some() {
                    sb.push_str(&format!("这是单元模型卡：`body` 只写改好的 **陈述**（或 **定义**）一节的内容，不写节标题，不写别的节。{NL}{NL}"));
                }
                sb.push_str(&format!("你上次的理由：{}{NL}{NL}### 现在的正文{NL}{NL}{}{NL}{NL}### 你上次给的改写（被退回）{NL}{NL}{}{NL}{NL}", field(&before, "reason"), field(&card, "body"), field(&before, "body")));
            }
            sb.push_str(&proof_self_check(&self.p.staging, &format!("{name}.r1")));
            let job = join(&pw, &format!("{name}.r1.md"));
            util::write_text(&job, &sb)?;
            jobs.push(obj(vec![
                ("id", json!(format!("{name}.r1"))),
                ("files", json!([self.script_file("dsh-math-proof-review.zh.md"), job])),
                ("prompt", json!(format!("按以上说明重做 {name} 里被退回的改写，写出 {name}.r1 的 JSON 文件，运行任务文件末尾的自查直到 `faults: 0`。最后只回复一行 JSON。"))),
            ]));
            sent[name.as_str()] = json!({ "addresses": items.iter().map(|r| r["address"].clone()).collect::<Vec<_>>() });
        }
        save_math_checkpoint(&repair_file, &sent)?;
        Ok(jobs)
    }

    /// The self-check of one proof review answer (`p-NN`, or a repair answer `p-NN.r1`): one fault per line, then
    /// `faults: N`. The criteria are the final ones (the owner, 2026-11-23): the apply's own judgement of each fix
    /// (`judge_fix`), and the ledger finish's completeness, a verdict, `ok` or `fix`, on every planned head and step.
    fn step_proof_check(&mut self) -> Result<()> {
        let id = self.p.job.trim().to_string();
        if id.is_empty() {
            bail!("-Job is required");
        }
        let pw = self.proof_work();
        let plan = read_json(&join(&pw, "plan.json"))?;
        let (base, repair) = match id.strip_suffix(".r1") {
            Some(b) => (b.to_string(), true),
            None => (id.clone(), false),
        };
        let mut heads: CiMap<bool> = CiMap::new();
        let mut forms: CiMap<String> = CiMap::new();
        let mut required: Vec<String> = Vec::new();
        if repair {
            let sent = read_json(&join(&pw, "repair.json"))?;
            required = ps::list(&sent[base.as_str()]["addresses"]).iter().map(|a| s(a)).collect();
            for entry in pipe(&plan["units"]) {
                let uform = field(entry, "form");
                if truthy(&entry["model"]) {
                    heads.insert(&field(entry, "model"), true);
                    if !uform.is_empty() {
                        forms.insert(&field(entry, "model"), uform.clone());
                    }
                }
                for step in pipe(&entry["steps"]) {
                    if !uform.is_empty() {
                        forms.insert(&field(step, "address"), uform.clone());
                    }
                }
            }
        } else {
            let units: Vec<String> = ps::list(&plan["batches"][base.as_str()]).iter().map(|u| s(u)).collect();
            if units.is_empty() {
                bail!("no proof review job {id} in {}", join(&pw, "plan.json"));
            }
            for entry in pipe(&plan["units"]).into_iter().filter(|e| units.iter().any(|u| eq(u, &field(e, "unit")))) {
                let uform = field(entry, "form");
                if truthy(&entry["model"]) {
                    heads.insert(&field(entry, "model"), true);
                    required.push(field(entry, "model"));
                    if !uform.is_empty() {
                        forms.insert(&field(entry, "model"), uform.clone());
                    }
                }
                for st in pipe(&entry["steps"]) {
                    let addr = field(st, "address");
                    if !uform.is_empty() {
                        forms.insert(&addr, uform.clone());
                    }
                    required.push(addr);
                }
            }
        }
        let file = join(&pw, &format!("out\\{id}.json"));
        let mut faults = Vec::new();
        let answer = if ps::exists(&file) {
            match read_json(&file) {
                Ok(a) => Some(a),
                Err(e) => {
                    faults.push(format!("答案不是合法的 JSON：{e}"));
                    None
                }
            }
        } else {
            faults.push(format!("没有答案文件 {file}"));
            None
        };
        if let Some(answer) = answer {
            let verdicts = pipe(&answer["verdicts"]);
            for v in &verdicts {
                let at = field(v, "address");
                if !required.iter().any(|r| eq(r, &at)) {
                    faults.push(format!("[[{at}]] 不是本任务列出的地址"));
                    continue;
                }
                match field(v, "verdict").as_str() {
                    "ok" => {}
                    "fix" => {
                        let card = self.get(&json!(at), "get_card")?;
                        let uform = forms.get(&at).map(String::as_str).unwrap_or("");
                        if let FixJudgement::Refused { why, .. } = judge_proof_fix(&card, &field(v, "body"), heads.get(&at).is_some(), uform, "formal")? {
                            faults.push(format!("[[{at}]] 的改写被退回：{why}"));
                        }
                    }
                    other => faults.push(format!("[[{at}]] 的判定是 {other:?}，只能是 ok 或 fix")),
                }
            }
            for at in &required {
                match verdicts.iter().filter(|v| eq(&field(v, "address"), at)).count() {
                    0 => faults.push(format!("[[{at}]] 没有判定")),
                    1 => {}
                    n => faults.push(format!("[[{at}]] 有 {n} 条判定，只能有一条")),
                }
            }
        }
        for f in &faults {
            util::print_line(f)?;
        }
        util::print_line(&format!("faults: {}", faults.len()))?;
        Ok(())
    }

    // --- theory ----------------------------------------------------------------------------------

    fn theory_work(&self) -> String {
        join(&self.work, "theory")
    }

    fn step_theory(&mut self) -> Result<()> {
        let tw = self.theory_work();
        std::fs::create_dir_all(join(&tw, "out"))?;
        let theories = self.theories()?;
        let mut jobs: Vec<Value> = Vec::new();
        for (k, share) in theories.chunks(4).enumerate() {
            let name = format!("t-{}", ps::d2(k as i64 + 1));
            let mut sb = format!("# 理论任务 {name}：《{}》{NL}{NL}", self.title);
            sb.push_str(&format!(
                "把结果写入 `{}`。只读本文件。主要结果至多 {} 个。{NL}{NL}",
                join(&tw, &format!("out\\{name}.json")),
                self.p.main_results
            ));
            for t in share {
                let model = self.get(&t["address"], "get_model")?;
                sb.push_str(&format!("## 理论卡 [[{}]]：{}{NL}{NL}", field(t, "address"), field(t, "chapter")));
                sb.push_str(&format!("| 单元 | 形式 | 标题 | 被引次数 | 引用本章单元 |{NL}| --- | --- | --- | --- | --- |{NL}"));
                let order = pipe(&model["math"]["order"]);
                for u in &order {
                    let cites: Vec<String> = pipe(&u["cites"]).into_iter().map(s).collect();
                    sb.push_str(&format!(
                        "| [[{}]] | {} | {} | {} | {} |{NL}",
                        field(u, "address"),
                        field(u, "form"),
                        field(u, "title"),
                        field(u, "load"),
                        cites.join(" ")
                    ));
                }
                sb.push_str(NL);
                for u in order.iter().filter(|u| is_in(&field(u, "form"), &["theorem", "definition"])) {
                    let card = self.get(&u["address"], "get_card")?;
                    let statement = field(&card, "body").split('\n').take(8).collect::<Vec<_>>().join("\n");
                    sb.push_str(&format!("### [[{}]] {}{NL}{NL}{statement}{NL}{NL}", field(u, "address"), field(u, "title")));
                }
            }
            let job = join(&tw, &format!("{name}.md"));
            util::write_text(&job, &sb)?;
            jobs.push(obj(vec![
                ("id", json!(name)),
                ("files", json!([self.script_file("dsh-math-theory-instructions.zh.md"), job])),
                ("prompt", json!(format!("按以上说明写出 {name} 的 JSON 文件。最后只回复一行 JSON。"))),
            ]));
        }
        out_last(&obj(vec![("theories", json!(theories.len())), ("jobs", json!(jobs))]))
    }

    fn step_theory_apply(&mut self) -> Result<()> {
        let theories = self.theories()?;
        let expected: Vec<String> = theories.iter().map(|t| field(t, "address")).collect();
        let out = join(&self.theory_work(), "out");
        let mut answers: CiMap<Value> = CiMap::new();
        for name in ps::child_files(&out, "t-", ".json") {
            let answer = read_json(&join(&out, &name))?;
            for t in pipe(&answer["theories"]) {
                let at = field(t, "address");
                if !is_in(&at, &expected) {
                    bail!("theory answer {name} names unexpected Theory Card [[{at}]]");
                }
                if answers.contains(&at) {
                    bail!("duplicate theory answer for [[{at}]] in {name}");
                }
                answers.insert(&at, t.clone());
            }
        }
        if self.p.main_results < 0 {
            bail!(
                "Cannot validate argument on parameter 'First'. The {} argument is less than the minimum allowed range of 0. Supply an argument that is greater than or equal to 0 and then try the command again.",
                self.p.main_results
            );
        }
        let mut written = 0;
        // The checked membership/dependency summary of every Theory Card, so the ledger's
        // `theory` publication can rebuild and verify it after its units or cited-premise
        // Links change (R241).
        let mut applied: Vec<Value> = Vec::new();
        for t in &theories {
            let model = self.get(&t["address"], "get_model")?;
            let card = self.get(&t["address"], "get_card")?;
            let mut body = field(&card, "body");
            let members: Vec<String> = pipe(&model["math"]["order"]).into_iter().map(|u| field(u, "address")).collect();
            let a = answers.get(&field(t, "address")).cloned().unwrap_or(Value::Null);
            let lines = |list: &Value, take: usize| -> Vec<String> {
                pipe(list)
                    .into_iter()
                    .filter(|x| is_in(&field(x, "address"), &members))
                    .take(take)
                    .map(|x| format!("- [[{}]]：{}", field(x, "address"), field(x, "line").trim()))
                    .collect()
            };
            if truthy(&a) {
                if truthy(&a["question"]) {
                    body = set_section(&body, "问题", &format!("**问题**：{}", field(&a, "question").trim()));
                }
                let mains = lines(&a["main_results"], self.p.main_results as usize);
                if !mains.is_empty() {
                    body = set_section(&body, "主要结果", &format!("**主要结果**：\n{}", mains.join("\n")));
                }
                // An answered theory always replaces the skeleton's 对象 line: a theory whose units are all main
                // results has none, which is an answer, not a placeholder (thompson pilot, 5|b).
                let objects = lines(&a["objects"], usize::MAX);
                body = set_section(&body, "对象", &objects_section(&objects));
            }
            // Recompute after the main results changed: the weights depend on them.
            let title = if truthy(&a) && truthy(&a["title"]) {
                field(&a, "title").trim().to_string()
            } else {
                TODO_TITLE.replace(&field(&card, "title"), "").into_owned()
            };
            self.write(&[json!({ "tool": "edit_card", "arguments": { "at": t["address"], "title": title, "body": body } })], "", "")?;
            let model = self.get(&t["address"], "get_model")?;
            let order = pipe(&model["math"]["order"]);
            let structure = format!(
                "**结构**（依赖顺序）：\n{}",
                order.iter().map(|u| format!("- [[{}]] {}：{}", field(u, "address"), form_zh(&field(u, "form")), field(u, "title"))).collect::<Vec<_>>().join("\n")
            );
            body = set_section(&body, "结构", &structure);
            let tools: Vec<String> =
                pipe(&model["math"]["tools"]).into_iter().map(|x| format!("- 依赖 [[{}]]：{}", field(x, "address"), field(x, "title"))).collect();
            body = set_section(&body, "所用工具", &if tools.is_empty() { String::new() } else { format!("**所用工具**：\n{}", tools.join("\n")) });
            let users: Vec<String> = pipe(&model["math"]["users"])
                .into_iter()
                .filter(|x| truthy(&x["theory"]))
                .map(|x| format!("- 引出 [[{}]]：{}", field(&x["theory"], "address"), field(&x["theory"], "title")))
                .collect();
            body = set_section(&body, "后续", &if users.is_empty() { String::new() } else { format!("**后续**：\n{}", users.join("\n")) });
            body = set_section(&body, "图", &format!("**图**：\n\n{}", dependency_map(&order)?));
            self.write(&[json!({ "tool": "edit_card", "arguments": { "at": t["address"], "body": body } })], "", "")?;
            let written_card = self.get(&t["address"], "get_card")?;
            applied.push(obj(vec![
                ("address", t["address"].clone()),
                ("chapter", t["chapter"].clone()),
                ("title", json!(field(&written_card, "title"))),
                ("members", json!(members)),
                ("tools", json!(pipe(&model["math"]["tools"]).into_iter().map(|x| field(&x, "address")).collect::<Vec<_>>())),
                ("body_sha256", json!(crate::canon::sha256_hex(field(&written_card, "body").as_bytes()))),
            ]));
            written += 1;
        }
        save_json(
            &join(&self.theory_work(), "applied.json"),
            &obj(vec![
                ("schema_version", json!(1)),
                ("kind", json!("theory_apply")),
                ("theories", json!(applied)),
                ("applied", json!(self.p.apply)),
            ]),
        )?;
        out_last(&obj(vec![("ok", json!(true)), ("theories", json!(written)), ("answered", json!(answers.len()))]))
    }

    // --- check -----------------------------------------------------------------------------------

    fn step_check(&mut self) -> Result<()> {
        let out = if self.p.out.is_empty() { self.p.staging.clone() } else { self.p.out.clone() };
        let key = self.key.clone();
        let staging = self.p.staging.clone();
        let report = check_report(self.zt()?, &key, &out, &staging)?;
        out_last(&report)
    }
}

/// Derive a deterministic 5-segment `op_key` (`run/unit/rev/step/item`) from the book key, full
/// projection hash, skeleton phase (`units` | `theory`), and item's immutable index in `index.json`,
/// preventing collisions across books or retries after shrinking `pending` (`A18`).
pub(crate) fn skeleton_op_key(
    book_key: &str,
    projection_hash: &str,
    phase: &str,
    stable_index: usize,
) -> Result<String> {
    let hash_tag: String = projection_hash
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if hash_tag.is_empty() {
        anyhow::bail!("math skeleton requires a non-empty alphanumeric projection_hash");
    }
    let key_tag: String = book_key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect();
    let key_tag = if key_tag.is_empty() { "book" } else { key_tag.as_str() };
    Ok(format!(
        "math-skel-{key_tag}-{hash_tag}/{phase}/1/skeleton/item-{stable_index:06}"
    ))
}

/// Deterministically rebuilds `owned-gNN.txt` and `src-gNN.txt` from settled `made` addresses and
/// `units` metadata, deduplicating entries while keeping existing non-unit records (`A17`).
pub(crate) fn reconcile_skeleton_group_logs(
    staging: &str,
    groups: &[Value],
    units: &[Value],
    made: &CiMap<Value>,
) -> Result<()> {
    let all_unit_addrs: std::collections::HashSet<String> = units
        .iter()
        .filter_map(|u| made.get(&field(u, "id")).and_then(Value::as_str).map(str::to_string))
        .collect();
    let mut group_logs = Vec::new();
    for g in groups {
        let n = ps::int(&g["n"])?;
        let gid = format!("g{}", ps::d2(n));
        let unit_rows: Vec<(String, String)> = units
            .iter()
            .filter(|u| num_eq(&u["group"], n))
            .filter_map(|u| {
                let addr = made.get(&field(u, "id")).and_then(Value::as_str)?.trim().to_string();
                if addr.is_empty() {
                    return None;
                }
                let src = format!("sections/{}:{}-{}", field(u, "section"), field(u, "line"), field(u, "end"));
                Some((addr, src))
            })
            .collect();
        let owned_path = join(staging, &format!("owned-{gid}.txt"));
        let src_path = join(staging, &format!("src-{gid}.txt"));
        group_logs.push((owned_path, src_path, unit_rows));
    }

    type Update<'a> = (&'a str, Box<dyn FnOnce(&str) -> Result<Option<String>> + 'a>);
    let mut updates: Vec<Update<'_>> = Vec::new();
    for (owned_path, src_path, unit_rows) in &group_logs {
        let all_unit_addrs = &all_unit_addrs;
        updates.push((owned_path, Box::new(move |text| {
            if text.is_empty() && unit_rows.is_empty() {
                return Ok(None);
            }
            let mut out_lines: Vec<String> = Vec::new();
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for line in text.strip_prefix('\u{FEFF}').unwrap_or(text).lines() {
                let addr = line.trim();
                if !addr.is_empty() && !all_unit_addrs.contains(addr) && seen.insert(addr.to_string()) {
                    out_lines.push(addr.to_string());
                }
            }
            for (addr, _) in unit_rows {
                if seen.insert(addr.clone()) {
                    out_lines.push(addr.clone());
                }
            }
            let body = if out_lines.is_empty() {
                String::new()
            } else {
                format!("{}\n", out_lines.join("\n"))
            };
            Ok(Some(body))
        })));
        updates.push((src_path, Box::new(move |text| {
            if text.is_empty() && unit_rows.is_empty() {
                return Ok(None);
            }
            let mut src_lines: Vec<String> = Vec::new();
            let mut seen_src: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
            let mut seen_raw: std::collections::HashSet<String> = std::collections::HashSet::new();
            for line in text.strip_prefix('\u{FEFF}').unwrap_or(text).lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Some((addr, src)) = trimmed.split_once('\t') {
                    let addr = addr.trim();
                    if !all_unit_addrs.contains(addr)
                        && seen_src.insert((addr.to_string(), src.trim().to_string()))
                    {
                        src_lines.push(format!("{addr}\t{}", src.trim()));
                    }
                } else if !all_unit_addrs.contains(trimmed) && seen_raw.insert(line.to_string()) {
                    src_lines.push(line.to_string());
                }
            }
            for (addr, src) in unit_rows {
                if seen_src.insert((addr.clone(), src.clone())) {
                    src_lines.push(format!("{addr}\t{src}"));
                }
            }
            let body = if src_lines.is_empty() {
                String::new()
            } else {
                format!("{}\n", src_lines.join("\n"))
            };
            Ok(Some(body))
        })));
    }
    edit_manifests_locked(updates)
}

/// The skeleton heads a crashed allocation wrote but never recorded: a typed Model Card whose body
/// still carries the skeleton's own source line `来源：[[key]] <id>（` for an indexed unit. A replay
/// adopts them instead of writing the units again (recoverable allocation, proposal §5.1 stage 4).
pub(crate) fn recover_allocation(key: &str, units: &[Value], heads: &[Value]) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for u in units {
        let id = field(u, "id");
        let form = field(u, "form");
        let mark = format!("来源：[[{key}]] {id}（");
        // A head of the unit's own form (never a Theory Card) that carries the unit's own source line.
        let found: Vec<&Value> = heads
            .iter()
            .filter(|h| {
                let f = field(h, "form");
                eq(&field(h, "type"), "model")
                    && !f.is_empty()
                    && !eq(&f, "theory")
                    && (form.is_empty() || eq(&f, &form))
                    && field(h, "body").contains(&mark)
            })
            .collect();
        match found.as_slice() {
            [] => {}
            [head] => out.push((id, field(head, "address"))),
            many => bail!(
                "the unit {id} has {} skeleton heads ({}); remove the duplicates before the skeleton runs again",
                many.len(),
                many.iter().map(|h| field(h, "address")).collect::<Vec<_>>().join(", ")
            ),
        }
    }
    Ok(out)
}

/// A Theory Card's `**对象**` section from its answered object lines: the list, or `无。` when the theory
/// has no object beside its main results.
pub(crate) fn objects_section(objects: &[String]) -> String {
    if objects.is_empty() { "**对象**：无。".to_string() } else { format!("**对象**：\n{}", objects.join("\n")) }
}

/// The Theory Card a crashed allocation wrote for `chapter` but never recorded: a `theory` head whose
/// body ends on the skeleton's source line `来源：[[key]] <chapter>`. Two candidates are a fault.
pub(crate) fn recover_theory(key: &str, chapter: &str, heads: &[Value]) -> Result<Option<String>> {
    let mark = format!("来源：[[{key}]] {chapter}");
    let found: Vec<String> = heads
        .iter()
        .filter(|h| eq(&field(h, "form"), "theory") && field(h, "body").trim_end().ends_with(&mark))
        .map(|h| field(h, "address"))
        .collect();
    match found.len() {
        0 => Ok(None),
        1 => Ok(found.into_iter().next()),
        _ => bail!("the chapter {chapter} has {} Theory skeletons ({}); remove the duplicates", found.len(), found.join(", ")),
    }
}

/// The indexed units the tree does not hold as unit heads: an allocation without an address, or an
/// address that is no typed head now. The release gate's denominator is the frozen allocation, not
/// the heads that happen to exist (M0, docs/math-digest-redesign-proposal.md §6.1).
pub(crate) fn missing_units(allocation: &Value, heads: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    let mut taken = HashSet::new();
    let by_address = heads.iter().map(|head| (field(head, "address").to_ascii_lowercase(), head)).collect::<HashMap<_, _>>();
    for u in pipe(&allocation["units"]) {
        let id = field(u, "id");
        let address = field(u, "address");
        let form = field(u, "form");
        // The head must be a unit head (never a Theory Card) of the unit's own form, used by one unit only.
        let canonical = address.to_ascii_lowercase();
        let head = by_address.get(&canonical);
        let fits = head.is_some_and(|h| {
            let f = field(h, "form");
            !eq(&f, "theory") && !form.is_empty() && eq(&f, &form)
        });
        if address.is_empty() {
            out.push(format!("{id} (no address)"));
        } else if !fits {
            out.push(format!("{id} [[{address}]]"));
        } else if !taken.insert(canonical) {
            out.push(format!("{id} [[{address}]] (shares its head)"));
        }
    }
    out
}

fn read_math_artifact(path: &str) -> Result<Option<Value>> {
    Path::new(path).is_file().then(|| read_json(path)).transpose()
}

/// Bind the unit denominator to the settled source projection before inspecting present heads.
fn math_denominator_faults(
    index: Option<&Value>,
    allocation: Option<&Value>,
    math_required: bool,
) -> Vec<(&'static str, String)> {
    let mut faults = Vec::new();
    if !math_required && index.is_none() && allocation.is_none() {
        return faults;
    }
    if index.is_none() {
        faults.push(("M0", "the settled statement projection math/index.json is missing".into()));
    }
    if allocation.is_none() {
        faults.push(("M0", "the frozen allocation math/units.json is missing".into()));
    }
    let Some(index) = index else { return faults };
    let projection = &index["projection"];
    if projection["complete"] == false || index["complete"] == false {
        faults.push(("M19", "the statement index marks its source projection incomplete".into()));
    }
    let (Some(objects), Some(leaves), Some(projection_faults)) = (
        projection["objects"].as_array(),
        projection["leaves"].as_array(),
        projection["faults"].as_array(),
    ) else {
        faults.push(("M19", "the statement index has an incomplete source projection".into()));
        return faults;
    };
    let hash = source_projection_hash(projection);
    if index["projection_hash"].as_str() != Some(hash.as_str())
        || projection["hash"].as_str() != Some(hash.as_str())
    {
        faults.push(("M19", "the statement index does not match its source projection hash".into()));
    }
    for fault in projection_faults {
        faults.push(("M19", format!("{}: {}", field(fault, "code"), field(fault, "detail"))));
    }
    let mut object_ids = std::collections::HashSet::new();
    let mut expected = std::collections::BTreeMap::new();
    for object in objects {
        let id = field(object, "id");
        if id.is_empty() || !object_ids.insert(id.clone()) {
            faults.push(("M19", format!("invalid or duplicate projected object id: {id}")));
        }
        if field(object, "destination") == format!("unit:{id}") {
            expected.insert(id, field(object, "kind"));
        }
    }
    let mut leaf_ids = std::collections::HashSet::new();
    for leaf in leaves {
        let id = field(leaf, "id");
        if id.is_empty() || !leaf_ids.insert(id.clone()) {
            faults.push(("M19", format!("invalid or duplicate projected leaf id: {id}")));
        }
        if field(leaf, "obligation") == "write"
            && (!object_ids.contains(&field(leaf, "object_id")) || field(leaf, "destination").is_empty())
        {
            faults.push(("M19", format!("leaf {id} has no primary owner")));
        }
    }
    if let Some(allocation) = allocation
        && allocation["index_hash"].as_str() != Some(hash.as_str())
    {
        faults.push(("M0", "the allocation math/units.json was made from another statement index".into()));
    }
    for (name, artifact) in [("math/index.json", index)].into_iter()
        .chain(allocation.map(|allocation| ("math/units.json", allocation)))
    {
        if artifact["complete"] == false {
            faults.push(("M0", format!("{name} marks its unit denominator incomplete")));
        }
        let Some(units) = artifact["units"].as_array() else {
            faults.push(("M0", format!("{name} has no unit denominator")));
            continue;
        };
        let mut seen = std::collections::HashSet::new();
        for unit in units {
            let id = field(unit, "object_id");
            let form = field(unit, "form");
            if form.is_empty() || expected.get(&id) != Some(&form) || !seen.insert(id.clone()) {
                faults.push(("M0", format!("{name} has an unexpected, duplicate, or mismatched unit {id}")));
            }
        }
        for id in expected.keys().filter(|id| !seen.contains(*id)) {
            faults.push(("M0", format!("the projection's unit {id} is missing from {name}")));
        }
    }
    faults
}

/// Join the projection's source denominator to the actual staged sections, including leaves
/// whose text has no Model Card to count.
fn math_source_fault(projection: &Value, sections: &[index::Section]) -> Option<String> {
    let hashes: Map<String, Value> = sections.iter().map(|section| {
        (section.file.clone(), json!(crate::canon::sha256_hex(section.lines.join("\n").as_bytes())))
    }).collect();
    if projection["source"]["sections"].as_object() != Some(&hashes) {
        return Some("the source projection does not cover the prepared section texts".into());
    }
    let projected: std::collections::HashSet<&str> = pipe(&projection["leaves"])
        .into_iter()
        .filter_map(|leaf| leaf["leaf"].as_str())
        .collect();
    sections.iter()
        .flat_map(|section| source::leaves(&section.file, &section.lines))
        .find(|leaf| !projected.contains(leaf.id.as_str()))
        .map(|leaf| format!("the source projection has no coverage for leaf {}", leaf.id))
}

struct MathSnapshot {
    archive: MathArchiveView,
    tree: Value,
    tree_models: Value,
    cards: HashMap<String, Value>,
    manifest: Option<Value>,
    allocation: Option<Value>,
    index: Option<Value>,
    sections: Result<Vec<index::Section>, String>,
    cards_book_src: Map<String, Value>,
}

/// A bounded model read, with a distinct outcome when the reply cap requires a smaller request.
fn read_math_models(zt: &mut Zt, args: Value) -> Result<Option<Value>> {
    use zt_check::mcp::{reply_error, reply_text};

    let mut raw = zt.request("get_tree_models", args)?;
    if let Some(message) = reply_error(&raw) {
        let fault = calls::refusal_of(&raw).or_else(|| serde_json::from_str::<Value>(&reply_text(&raw)).ok());
        match fault.as_ref().and_then(|fault| fault["code"].as_str()) {
            Some("read_limit") => return Ok(None),
            Some("revision_drift") => bail!("changing view: math model snapshot: {message}"),
            _ => bail!("get_tree_models: {message}"),
        }
    }
    let value = match raw.get_mut("result").and_then(|result| result.get_mut("structuredContent"))
        .map(Value::take).unwrap_or(Value::Null)
    {
        Value::Null => serde_json::from_str(&reply_text(&raw)).context("get_tree_models reply is not JSON")?,
        value => value,
    };
    Ok(Some(value))
}

fn read_math_models_in_chunks(zt: &mut Zt, key: &str, tree: &Value, revision: u64) -> Result<Value> {
    let cards = tree["cards"].as_array().context("math tree read has no Cards")?;
    if tree["complete"] != true {
        bail!("cannot enumerate Model heads from an incomplete math tree read");
    }
    let heads = cards.iter().filter(|card| card["type"] == "model" && card["facet"].is_null())
        .map(|card| card["address"].as_str().filter(|at| !at.is_empty())
            .context("math tree Model head has no address"))
        .collect::<Result<Vec<_>>>()?;
    let mut width = heads.len().div_ceil(2).max(1);
    let mut archive: Option<MathArchiveView> = None;
    let mut models = Vec::with_capacity(heads.len());
    let mut head_cards = Map::new();
    while models.len() < heads.len() {
        let start = models.len();
        let chunk = &heads[start..(start + width).min(heads.len())];
        let Some(mut reply) = read_math_models(zt, json!({
            "tree": key, "heads": chunk, "include_bodies": true, "expected_archive_revision": revision,
        }))? else {
            if chunk.len() == 1 {
                bail!("get_tree_models read_limit for Model head {}", chunk[0]);
            }
            width = chunk.len() / 2;
            continue;
        };
        let observed = MathArchiveView::from_response(&reply)?;
        if observed.revision != revision {
            bail!("changing view: math tree revision {revision}, model chunk revision {}", observed.revision);
        }
        if let Some(expected) = &archive {
            expected.require_same(&observed)?;
        } else {
            archive = Some(observed);
        }
        if reply["complete"] != true || !reply["missing"].as_array().is_some_and(Vec::is_empty)
            || reply["count"].as_u64() != Some(chunk.len() as u64)
        {
            bail!("incomplete math Model chunk for {key:?}");
        }
        let rows = reply["models"].take();
        let mut bodies = reply["head_cards"].take();
        let Value::Array(rows) = rows else { bail!("math Model chunk has no models") };
        let bodies = bodies.as_object_mut().context("math Model chunk has no head_cards")?;
        if rows.len() != chunk.len() || bodies.len() != chunk.len() {
            bail!("math Model chunk count does not match the requested heads");
        }
        for (&at, model) in chunk.iter().zip(rows) {
            let body = bodies.remove(at).with_context(|| format!("math Model chunk has no Card for {at}"))?;
            if model["head"]["address"] != at || head_cards.insert(at.to_owned(), body).is_some() {
                bail!("unexpected or duplicate math Model chunk head {at}");
            }
            models.push(model);
        }
    }
    let archive = match archive {
        Some(archive) => archive,
        None => MathArchiveView::from_response(&zt.archive_view()?)?,
    };
    if archive.revision != revision {
        bail!("changing view: math tree revision {revision}, archive revision {}", archive.revision);
    }
    Ok(json!({
        "tree": key, "archive_identity": archive.identity, "archive_revision": revision,
        "complete": true, "missing": [], "count": models.len(), "models": models, "head_cards": head_cards,
    }))
}

fn load_math_snapshot(zt: &mut Zt, key: &str, staging: &str) -> Result<MathSnapshot> {
    let mut read_view = || {
        let tree_models = read_math_models(zt, json!({"tree": key, "include_bodies": true}))?;
        // The tree also supplies model forms and the root's literature type for M0.
        let tree = zt.call("get_tree", json!({"tree": key}))?;
        let revision = tree["archive_revision"].as_u64().context("math tree read has no archive revision")?;
        let tree_models = match tree_models {
            Some(models) => models,
            None => read_math_models_in_chunks(zt, key, &tree, revision)?,
        };
        let archive = MathArchiveView::from_response(&tree_models)?;
        if revision != archive.revision {
            bail!("changing view: model snapshot revision {}, tree revision {revision}", archive.revision);
        }
        let addresses = pipe(&tree["cards"]).into_iter().filter(|card| card["type"] != "model")
            .map(|card| field(card, "address")).collect::<Vec<_>>();
        let (cards, card_view) = match read_math_cards(zt, &addresses) {
            Ok(read) => read,
            Err(error) if util::is_changing_view(&error) => return Err(error),
            Err(error) => {
                // A rename can surface as a missing address in the first Card chunk.
                // Check the fence before treating it as an incomplete stable snapshot.
                let current = MathArchiveView::from_response(&zt.archive_view()?)?;
                archive.require_same(&current)?;
                return Err(error);
            }
        };
        archive.require_same(&card_view)?;
        Ok((archive, tree_models, tree, cards))
    };
    let mut waits = [1, 2].into_iter();
    let (archive, tree_models, tree, cards) = loop {
        match read_view() {
            Ok(view) => break view,
            Err(error) if util::is_changing_view(&error) => {
                let Some(seconds) = waits.next() else {
                    util::emit_err(&format!("{error:#}"));
                    bail!("math snapshot for {key:?} could not stay on one archive revision across three reads");
                };
                util::emit_err(&format!("changing view; reading again in {seconds} s: {error:#}"));
                std::thread::sleep(std::time::Duration::from_secs(seconds));
            }
            Err(error) => return Err(error),
        }
    };
    let manifest = read_math_artifact(&join(staging, "manifest.json"))?;
    let work = join(staging, "math");
    let allocation = read_math_artifact(&join(&work, "units.json"))?;
    let index = read_math_artifact(&join(&work, "index.json"))?;
    let sections = match (&index, &manifest) {
        (Some(_), Some(manifest)) if manifest["groups"].is_array() => {
            prepared_sections(staging, manifest).map_err(|error| format!("incomplete prepared source: {error}"))
        }
        _ => Ok(Vec::new()),
    };
    let cards_book_src = read_json(&join(&join(staging, "cards-book"), "state.json"))
        .ok().and_then(|state| state["src"].as_object().cloned()).unwrap_or_default();
    Ok(MathSnapshot { archive, tree, tree_models, cards, manifest, allocation, index, sections, cards_book_src })
}

fn snapshot_exercise_faults(snapshot: &MathSnapshot, key: &str, allocation: &Value, projection: &Value) -> Vec<String> {
    let mut groups_by_section: HashMap<String, Vec<i64>> = HashMap::new();
    if let Some(manifest) = &snapshot.manifest {
        for group in pipe(&manifest["groups"]) {
            if let Some(n) = group["n"].as_i64() {
                for section in pipe(&group["sections"]) {
                    groups_by_section.entry(s(section).to_lowercase()).or_default().push(n);
                }
            }
        }
    }
    let mut chapter_groups: HashMap<String, BTreeSet<i64>> = HashMap::new();
    for chapter in ps::list(&allocation["chapters"]) {
        let groups = chapter_groups.entry(field(chapter, "chapter_id")).or_default();
        groups.extend(chapter["exercise_group"].as_i64());
        groups.extend(ps::list(&chapter["exercise_groups"]).into_iter().filter_map(Value::as_i64));
    }
    for exercise in ps::list(&projection["objects"]).into_iter().filter(|object| object["kind"] == "exercise") {
        if let Some(groups) = chapter_groups.get_mut(&field(&exercise["key"], "chapter")) {
            for span in ps::list(&exercise["statement"]) {
                if let Some(numbers) = groups_by_section.get(&field(span, "section").to_lowercase()) {
                    groups.extend(numbers.iter().copied());
                }
            }
        }
    }

    let mut cards_by_group: HashMap<i64, Vec<&Value>> = HashMap::new();
    let prefix = format!("{}/", key.to_ascii_lowercase());
    for entry in pipe(&snapshot.tree["cards"]) {
        let addr = field(entry, "address").to_ascii_lowercase();
        if let Some(group) = addr.strip_prefix(&prefix).and_then(|rest| rest.split('|').next())
            .and_then(|group| group.parse::<i64>().ok())
            && let Some(card) = snapshot.cards.get(&addr)
        {
            cards_by_group.entry(group).or_default().push(card);
        }
    }
    let sections = snapshot.sections.as_deref().unwrap_or_default().iter()
        .map(|section| (section.file.as_str(), &section.lines)).collect::<HashMap<_, _>>();
    let lines = |file: &str| sections.get(file).map(|lines| (**lines).clone()).unwrap_or_default();
    let cards_of = |chapter: &str| chapter_groups.get(chapter).into_iter().flatten()
        .flat_map(|n| cards_by_group.get(n).into_iter().flatten()).map(|&card| {
            let mut card = card.clone();
            if !truthy(&card["src"]) && let Some(src) = snapshot.cards_book_src.get(&field(&card, "address")) {
                card["src"] = src.clone();
            }
            card
        }).collect();
    exercise_faults(projection, &cards_of, &lines)
}

/// The M0–M21 report of one book, evaluated from one archive revision.
pub(crate) fn check_value(zt: &mut Zt, key: &str, staging: &str) -> Result<Value> {
    evaluate_math(&load_math_snapshot(zt, key, staging)?, key)
}

fn evaluate_math(snapshot: &MathSnapshot, key: &str) -> Result<Value> {
    let tree = &snapshot.tree;
    let heads = pipe(&tree["cards"]).into_iter()
        .filter(|card| eq(&field(card, "type"), "model") && !truthy(&card["facet"]) && truthy(&card["form"]))
        .cloned().collect::<Vec<_>>();
    let models = pipe(&snapshot.tree_models["models"]).into_iter()
        .filter_map(|model| Some((model["head"]["address"].as_str()?, model)))
        .collect::<HashMap<_, _>>();
    let head_cards = &snapshot.tree_models["head_cards"];
    let mut faults = Vec::new();
    let mut add = |rule: &str, address: Value, text: Value| {
        faults.push(obj(vec![("rule", json!(rule)), ("address", address), ("text", text)]));
    };
    if !tree["cards"].is_array() || tree["complete"] != true
        || snapshot.tree_models["complete"] != true
        || !snapshot.tree_models["missing"].as_array().is_some_and(Vec::is_empty)
        || snapshot.tree_models["count"].as_u64() != Some(models.len() as u64)
        || !head_cards.is_object()
    {
        add("M0", json!(key), json!("the tree read has an incomplete Card denominator"));
    }
    let type_is_math = pipe(&tree["cards"]).iter().any(|card| card["literature_type"] == "mathematics");
    let math_required = type_is_math || !heads.is_empty()
        || snapshot.manifest.as_ref().is_some_and(|manifest| manifest["run_contract"]["variant"] == "math");
    for (rule, fault) in math_denominator_faults(snapshot.index.as_ref(), snapshot.allocation.as_ref(), math_required) {
        add(rule, json!(key), json!(fault));
    }
    if let Some(index) = &snapshot.index {
        match &snapshot.sections {
            Ok(sections) if snapshot.manifest.as_ref().is_some_and(|manifest| manifest["groups"].is_array()) => {
                if let Some(fault) = math_source_fault(&index["projection"], sections) {
                    add("M19", json!(key), json!(fault));
                }
            }
            Err(fault) => add("M19", json!(key), json!(fault)),
            _ if math_required => add("M19", json!(key), json!("the prepared section denominator is missing from manifest.json")),
            _ => {}
        }
    }
    // M0: every indexed unit of the frozen allocation is a unit head of the tree now.
    if let Some(allocation) = &snapshot.allocation {
        for gap in missing_units(allocation, &heads) {
            add("M0", json!(key), json!(format!("the indexed unit {gap} is not a unit of the tree")));
        }
        if let Some(index) = &snapshot.index {
            for fault in snapshot_exercise_faults(snapshot, key, allocation, &index["projection"]) {
                add("M21", json!(key), json!(fault));
            }
        }
    }
    for head in &heads {
        let form = field(head, "form");
        let address = field(head, "address");
        let model = models.get(address.as_str()).copied().unwrap_or(&Value::Null);
        let card = &head_cards[&address];
        let body = field(card, "body");
        let at = || json!(address);
        if model["head"]["address"].as_str() != Some(address.as_str())
            || !model["parts"].is_array() || !model["math"].is_object()
            || !card["body"].is_string()
        {
            add("M0", at(), json!("the math Model or Card read is incomplete"));
            continue;
        }
        if eq(&form, "theory") {
            for f in pipe(&model["math"]["faults"]) {
                add("M17", at(), f["fix"].clone());
            }
            for c in pipe(&model["math"]["cycle"]) {
                add("M4", at(), c["fix"].clone());
            }
            if crate::report::is_placeholder(&field(card, "title"), &body) {
                add("M1", at(), json!("Theory Card still holds 待写"));
            }
            continue;
        }
        let result = is_in(&form, RESULTS);
        let formal = eq(&field(head, "level"), "formal");
        // M1: one claim in the title, no skeleton left.
        let title = field(card, "title");
        if crate::report::is_placeholder(&title, &body) {
            add("M1", at(), json!("the unit still holds 待写"));
        }
        if ps::len16(&title) > 40 {
            add("M1", at(), json!(format!("title over 40 characters: {title}")));
        }
        // M2: labels.
        let labels: Vec<String> = pipe(&model["math"]["labels"]).into_iter().map(s).collect();
        if result && !labels.iter().any(|l| STARTS_H.is_match(l)) {
            add("M2", at(), json!("a result labels its hypotheses (H1), (H2), …"));
        }
        if eq(&form, "definition") && !labels.iter().any(|l| STARTS_C.is_match(l)) {
            add("M2", at(), json!("a definition labels its clauses (C1), (C2), …"));
        }
        // M3: reach-in.
        for r in pipe(&model["build"]["reach_in"]) {
            add("M3", at(), r["fix"].clone());
        }
        for c in pipe(&model["build"]["closure"]) {
            add("M3", at(), c["fix"].clone());
        }
        // M5: each hypothesis used in a proof part, or explained by its role part.
        let parts = pipe(&model["parts"]);
        let proof: Vec<&&Value> = parts.iter().filter(|p| M5_FACET.is_match(&field(p, "facet"))).collect();
        if result && formal && !proof.is_empty() {
            let text = proof.iter().map(|p| format!("{}\n{}", field(p, "title"), field(p, "body"))).collect::<Vec<_>>().join("\n");
            for h in labels.iter().filter(|l| STARTS_H.is_match(l)) {
                let used = Regex::new(&format!(r"(?i)\b{h}\b"))?;
                if !used.is_match(&text) {
                    add("M5", at(), json!(format!("hypothesis {h} appears in no proof step and no 假设作用 part")));
                }
            }
        }
        // M6, M7, M13, M14: the unit report.
        for f in pipe(&model["math"]["faults"]) {
            let kind = field(f, "fault");
            let rule = if eq(&kind, "no_example") || eq(&kind, "no_nonexample") {
                "M6"
            } else if eq(&kind, "no_intuition") || eq(&kind, "no_plan") {
                "M7"
            } else if eq(&kind, "over_budget") {
                "M13"
            } else {
                "M14"
            };
            add(rule, at(), f["fix"].clone());
        }
        // M8: the proof plan names its method.
        for p in parts.iter().filter(|p| PLAN_FACET.is_match(&field(p, "facet"))) {
            if !METHODS.is_match(&format!("{}\n{}", field(p, "title"), field(p, "body"))) {
                add("M8", p["address"].clone(), json!("the proof plan names no method (直接, 反证, 逆否, 归纳, 构造, 分情形, 对角线)"));
            }
        }
        // M9: a formal result states its symbols (the setting's 符号表) or cites the notation table.
        if result && formal {
            let all = parts.iter().map(|p| field(p, "body")).collect::<Vec<_>>().join("\n");
            if !all.contains("符号表") && !pipe(&model["build"]["cited"]).into_iter().any(|c| NOTATION_TITLE.is_match(&field(c, "title"))) {
                add("M9", at(), json!("no symbol table in the premises and no Link to the notation table"));
            }
        }
        // M10: a supplied part is marked.
        for p in parts.iter().filter(|p| CONTRAST_FACET.is_match(&field(p, "facet"))) {
            let b = field(p, "body");
            if b.contains('补') && !MARKED.is_match(&b) {
                add("M10", p["address"].clone(), json!("a supplied item carries the mark （补：书中未给）"));
            }
        }
        // M12: an exercise answer stands under ## 答案.
        for p in parts.iter().filter(|p| EXERCISE_FACET.is_match(&field(p, "facet"))) {
            let b = field(p, "body");
            if b.contains("答案") && !ANSWER_HEADING.is_match(&b) {
                add("M12", p["address"].clone(), json!("an exercise answer stands under ## 答案"));
            }
        }
        // M16: the Model Card states the proof idea in one sentence.
        if let Some(m) = IDEA.captures(&body) {
            let idea = INLINE_MATH.replace_all(&m[1], "x");
            if SENTENCE_END.find_iter(&idea).count() > 1 {
                add("M16", at(), json!("the Model Card states the proof idea in more than one sentence"));
            }
        }
    }
    let mut by_rule: CiMap<i64> = CiMap::new();
    for f in &faults {
        bump(&mut by_rule, &field(f, "rule"));
    }
    let mut forms: CiMap<i64> = CiMap::new();
    for h in &heads {
        bump(&mut forms, &field(h, "form"));
    }
    // Blocking: M0, M19 and M21 (P1a), and an M1 placeholder (a long title is advice).
    let blocking = faults.iter().filter(|f| is_in(&field(f, "rule"), &["M0", "M19", "M21"]) || (eq(&field(f, "rule"), "M1") && field(f, "text").contains("待写"))).count();
    let units = heads.iter().filter(|h| !eq(&field(h, "form"), "theory")).count();
    let theories = heads.iter().filter(|h| eq(&field(h, "form"), "theory")).count();
    let report = obj(vec![
        ("key", json!(key)),
        ("archive_id", snapshot.archive.identity["id"].clone()),
        ("archive_revision", json!(snapshot.archive.revision)),
        ("units", json!(units)),
        ("theories", json!(theories)),
        ("forms", counts(&forms)),
        ("faults", json!(faults.len())),
        ("blocking", json!(blocking)),
        ("by_rule", counts(&by_rule)),
        ("list", json!(faults)),
    ]);
    Ok(report)
}

/// Write the M0–M21 report and its Markdown view, and answer with the step's last line.
pub(crate) fn check_report(zt: &mut Zt, key: &str, out: &str, staging: &str) -> Result<Value> {
    let report = check_value(zt, key, staging)?;
    write_check_report(&report, key, out)
}

pub(crate) fn write_check_report(report: &Value, key: &str, out: &str) -> Result<Value> {
    let units = report["units"].clone();
    let theories = report["theories"].clone();
    let faults = report["faults"].as_u64().unwrap_or_default();
    save_json(&join(out, "math-audit.json"), report)?;
    let mut md = format!("# 数学规则审计：{key}{NL}{NL}");
    md.push_str(&format!("单元 {units} 个，理论卡 {theories} 张，问题 {faults} 处。{NL}{NL}"));
    md.push_str(&format!("| 规则 | 数量 |{NL}| --- | --- |{NL}"));
    for (k, n) in report["by_rule"].as_object().into_iter().flatten() {
        md.push_str(&format!("| {k} | {n} |{NL}"));
    }
    md.push_str(&format!("{NL}## 问题{NL}{NL}"));
    for f in report["list"].as_array().into_iter().flatten() {
        md.push_str(&format!("- {} [[{}]]：{}{NL}", field(f, "rule"), field(f, "address"), field(f, "text")));
    }
    let report_md = join(out, "math-audit.md");
    util::write_text(&report_md, &md)?;
    Ok(obj(vec![
        ("ok", json!(true)),
        ("units", units),
        ("theories", theories),
        ("forms", report["forms"].clone()),
        ("faults", json!(faults)),
        ("blocking", report["blocking"].clone()),
        ("by_rule", report["by_rule"].clone()),
        ("report", json!(report_md)),
    ]))
}

/// `zt-digest math`.
pub fn cli(argv: &[String]) -> Result<i32> {
    let a = Args::parse(&util::bind_positional(argv, PARAMS)?, PARAMS, &["Apply"])?;
    let step = a.choice("Step", STEPS)?;
    let staging = a.required("Staging")?;
    let supply = a.str_or("Supply", "examples");
    if !is_in(&supply, &["none", "examples", "examples+answers"]) {
        bail!("Cannot validate argument on parameter 'Supply'. The argument \"{supply}\" does not belong to the set \"none,examples,examples+answers\" specified by the ValidateSet attribute. Supply an argument that is in the set and then try the command again.");
    }
    let p = Params {
        step,
        staging,
        out: a.str("Out"),
        units_per_job: a.int_or("UnitsPerJob", 4)?,
        supply,
        main_results: a.int_or("MainResults", 7)?,
        max_symbols: a.int_or("MaxSymbols", 80)?,
        job: a.str("Job"),
        index_chars: a.int_or("IndexChars", 30000)?,
        apply: a.flag("Apply"),
    };
    // -CoreBudget is a parameter of the script that no step uses.
    a.int_or("CoreBudget", 3)?;
    let manifest_path = join(&p.staging, "manifest.json");
    let manifest = read_json(&manifest_path)?;
    let key = manifest["citation_key"].as_str().filter(|key| !key.trim().is_empty())
        .with_context(|| format!("{manifest_path} requires a non-empty citation_key"))?.to_owned();
    let title = field(&manifest, "book_title");
    // R328 (§15.2): a math step that allocates a job or writes Cards in the book's Literature tree
    // stops before its first file or Card when that tree is locked by the owner. `index` and `docs`
    // read only the staging book and write prompt or job files (no Card and no archive read), as
    // do `index-check` and `index-apply`, and `check`
    // is the read-only checker (R327): none of them asks.
    let zt = if matches!(p.step.as_str(), "check" | "index" | "index-check" | "index-apply" | "docs" | "boundary-check") {
        None
    } else {
        let mut client = crate::zt::start()?;
        if let Some(refusal) = crate::lockcheck::preflight_strict(&mut client, "math", &p.step, &key)? {
            return crate::lockcheck::stop("math", &refusal);
        }
        Some(client)
    };
    let work = join(&p.staging, "math");
    std::fs::create_dir_all(&work)?;
    let mut compiler = Compiler { p, zt, manifest, key, title, work };
    match compiler.p.step.as_str() {
        "index" => compiler.step_index()?,
        "index-check" => compiler.step_index_check()?,
        "index-apply" => compiler.step_index_apply()?,
        "docs" => compiler.step_docs()?,
        "skeleton" => compiler.step_skeleton()?,
        "notation" => compiler.step_notation()?,
        "notation-apply" => compiler.step_notation_apply()?,
        "boundary" => compiler.step_boundary()?,
        "boundary-check" => compiler.step_boundary_check()?,
        "boundary-apply" => compiler.step_boundary_apply()?,
        "boundary-settle" => compiler.step_boundary_settle()?,
        "proof" => compiler.step_proof()?,
        "proof-apply" => compiler.step_proof_apply()?,
        "proof-repair" => compiler.step_proof_repair()?,
        "proof-check" => compiler.step_proof_check()?,
        "boundary-review-check" => compiler.step_boundary_review_check()?,
        "theory" => compiler.step_theory()?,
        "theory-apply" => compiler.step_theory_apply()?,
        _ => compiler.step_check()?,
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_fix_replaces_only_its_statement() {
        // Rudin pilot 2026-11-23: the statement check answered the corrected 陈述 alone, and the apply took it for
        // the whole head, so every 结构 Link read as dropped.
        let head = "**动机**\n为什么。\n\n**陈述**\n(H1) $z$ 为[[复数@K/1|ai|u]]。\n结论：仅 $z=0$ 时为零。\n\n**结构**\n\n- 前提 [[K/1|aa|a]]：前提\n\n**来源**\n[[K]] 定理。";
        let fixed = splice_statement(head, "(H1) $z$ 为[[复数@K/1|ai|u]]。\n结论：$z\\neq0$ 时为正。").unwrap();
        assert_eq!(fixed, "**动机**\n为什么。\n\n**陈述**\n(H1) $z$ 为[[复数@K/1|ai|u]]。\n结论：$z\\neq0$ 时为正。\n\n**结构**\n\n- 前提 [[K/1|aa|a]]：前提\n\n**来源**\n[[K]] 定理。");
        // A reviewer that repeats the heading writes the same Card.
        assert_eq!(splice_statement(head, "**陈述**\n(H1) $z$ 为[[复数@K/1|ai|u]]。\n结论：$z\\neq0$ 时为正。\n").unwrap(), fixed);
        // A definition's head names its statement 定义; the last section runs to the end.
        assert_eq!(splice_statement("**定义**\n旧。", "新。").unwrap(), "**定义**\n新。");
        assert_eq!(splice_statement("**动机**\n甲。\n\n**定义**\n旧。\n\n<!-- zt:reverse-links -->\n## Reverse links\n\n- [[K/2]] 乙", "新。").unwrap(), "**动机**\n甲。\n\n**定义**\n新。\n\n<!-- zt:reverse-links -->\n## Reverse links\n\n- [[K/2]] 乙");
        // A whole head given back stays the whole head; a head without a statement section takes no splice.
        assert_eq!(splice_statement(head, "**动机**\n新。\n\n**陈述**\n新。\n\n**结构**\n\n- 前提 [[K/1|aa|a]]"), None);
        assert_eq!(splice_statement("**动机**\n无陈述节。", "新。"), None);
        // A heading written with a colon, and a section that opens on the heading's own line.
        assert_eq!(
            splice_statement("**陈述**：\n- (H1) 旧。\n\n**思路**：取上确界。\n\n来源：[[K]]", "- (H1) 新。").unwrap(),
            "**陈述**：\n- (H1) 新。\n\n**思路**：取上确界。\n\n来源：[[K]]"
        );
        assert_eq!(splice_statement("**定义**：旧的一句。\n\n**说明**：甲。", "**定义**：新的一句。").unwrap(), "**定义**：\n新的一句。\n\n**说明**：甲。");
        // Bold words inside a sentence are no heading.
        assert_eq!(splice_statement("**陈述**\n旧。", "设 **f** 连续。").unwrap(), "**陈述**\n设 **f** 连续。");
    }

    #[test]
    fn one_judgement_of_a_proof_fix() {
        let step = "依赖 [[K/1|u|a]]：用到 (H1)。\n\n**论证**\n1. 由[[上界@K/1|ai|h]]得结论。";
        assert_eq!(judge_fix(step, "", false), FixJudgement::Refused { why: "no body".into(), dropped: Vec::new() });
        match judge_fix(step, "**论证**\n1. 由上界得结论。", false) {
            // A Term link is a Link to keep too: the reviewer prompt says so, and the apply refuses its loss.
            FixJudgement::Refused { dropped, .. } => assert_eq!(dropped, vec!["K/1|u|a".to_string(), "上界@K/1|ai|h".to_string()]),
            other => panic!("{other:?}"),
        }
        assert_eq!(judge_fix(step, "依赖 [[K/1|u|a]]：用到 (H1)。\n\n**论证**\n1. 由上界得结论。", false), FixJudgement::InPlace);
        let kept = "依赖 [[K/1|u|a]]：用到 (H1)。\n\n**论证**\n1. 由[[上界@K/1|ai|h]]与 (H1) 得结论。";
        assert!(matches!(judge_fix(step, kept, false), FixJudgement::Write { .. }));
        // A head fix is the 陈述 section alone, spliced in; the 结构 Links stay.
        let head = "**陈述**\n(H1) 旧。\n\n**结构**\n\n- 前提 [[K/1|u|a]]";
        match judge_fix(head, "(H1) 新。", true) {
            FixJudgement::Write { body, .. } => assert_eq!(body, "**陈述**\n(H1) 新。\n\n**结构**\n\n- 前提 [[K/1|u|a]]"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_fix_in_place_survives_the_term_link_pass() {
        // Rudin pilot 2026-11-23 (1|u|a|1): the fix was written, then the term-link pass wrapped two words, and the
        // re-apply read the fix as one that drops those Term links.
        let fix = "**关键想法**\n前十条由实数域继承，乘法逆元要另行构造坐标。";
        let now = "**关键想法**\n前十条由实数域继承，乘法逆元要另行构造[[坐标@K/1|ai|aj]]。";
        assert!(fix_in_place(now, fix));
        assert!(fix_in_place(fix, fix));
        assert!(!fix_in_place(now, "**关键想法**\n别的句子。"));
        assert!(!fix_in_place(now, ""), "an empty fix is never in place");
    }

    #[test]
    fn repair_answers_come_after_the_answers_they_correct() {
        let names = vec!["p-16.r1.json".to_string(), "p-16.json".to_string(), "p-02.json".to_string(), "p-02.r1.json".to_string()];
        assert_eq!(proof_answer_order(names), vec!["p-02.json", "p-16.json", "p-02.r1.json", "p-16.r1.json"]);
    }

    #[test]
    fn every_exercise_has_one_faithful_card() {
        let projection = json!({"objects": [
            {"id": "ch1:exercise:1.19", "kind": "exercise", "key": {"chapter": "ch1", "label": "1.19"}, "statement": [{"section": "s08.md", "line": 2, "end": 2}]},
            {"id": "ch1:exercise:1.19:answer", "kind": "answer", "destination": "exercise:ch1:exercise:1.19", "statement": [{"section": "s08.md", "line": 4, "end": 4}]},
            {"id": "ch1:exercise:1.2", "kind": "exercise", "key": {"chapter": "ch1", "label": "1.2"}, "statement": [{"section": "s08.md", "line": 1, "end": 1}]},
            {"id": "ch1:exercise:1.3", "kind": "exercise", "key": {"chapter": "ch1", "label": "1.3"}, "statement": [{"section": "s08.md", "line": 3, "end": 3, "end_col": 14}]},
            {"id": "ch1:exercise:1.3:hint", "kind": "hint", "destination": "exercise:ch1:exercise:1.3", "statement": [{"section": "s08.md", "line": 3, "end": 3, "col": 14}]}
        ]});
        let lines = |_: &str| {
            vec![
                "1.2. 证明不存在平方等于十二的有理数。\\".to_string(),
                "1.19. 设 a 与 b 属于 k 维空间，求球心。".to_string(),
                "1.3. 证明乘法的消去律。提示：用乘法公理。".to_string(),
                "（解：3c = 4b - a，3r = 2 |b - a|。）".to_string(),
            ]
        };
        let good = vec![
            json!({"address": "K/8|a|1", "title": "1.19：两定点距离之比", "body": "**题目**：1.19. 设 a 与 b 属于 k 维空间，求球心。\n\n**答案**：（解：3c = 4b - a，3r = 2 |b - a|。）"}),
            // The term-link pass wraps a word of the question: the reader still sees the book's words.
            json!({"address": "K/8|a|2", "title": "1.2：12 不是平方", "body": "**题目**：证明不存在平方等于十二的[[有理数@K/1|ai|a]]。"}),
            json!({"address": "K/8|a|3", "title": "习题 1.3：消去律", "body": "**题目**：证明[[乘法@K/1|ai|b]]的消去律。\n\n**提示**：用乘法公理。"}),
            json!({"address": "K/8", "title": "第 1 章习题", "body": "本章 3 道习题。"}),
        ];
        let of = |cards: Vec<Value>| move |chapter: &str| if chapter == "ch1" { cards.clone() } else { Vec::new() };
        let f = exercise_faults(&projection, &of(good.clone()), &lines);
        assert!(f.is_empty(), "{f:?}");

        // Bracketed hints (long & <12-char short), 问题 headings, and starred problems (* 6.) pass M21.
        let p_proj = json!({"objects": [
            {"id": "ch1:exercise:7.1", "kind": "exercise", "key": {"chapter": "ch1", "label": "7.1"}, "statement": [{"section": "s18.md", "line": 1, "end": 1}]},
            {"id": "ch1:exercise:7.1:hint", "kind": "hint", "destination": "exercise:ch1:exercise:7.1", "statement": [{"section": "s18.md", "line": 2, "end": 2}]},
            {"id": "ch1:exercise:7.6", "kind": "exercise", "key": {"chapter": "ch1", "label": "7.6"}, "statement": [{"section": "s18.md", "line": 3, "end": 3}]},
            {"id": "ch1:exercise:7.6:hint", "kind": "hint", "destination": "exercise:ch1:exercise:7.6", "statement": [{"section": "s18.md", "line": 4, "end": 4}]}
        ]});
        let p_lines = |_: &str| {
            vec![
                "1. 给定无理数 x，证明存在无穷多组互素整数 p, q。".to_string(),
                r"\[提示：利用引理 1.1。]".to_string(),
                "* 6. 选择公理与良序原理等价，这一事实可由下面推出。".to_string(),
                r"\[提示：考虑集合 E 的所有子集上的一切良序所构成的集族。]".to_string(),
            ]
        };
        let p_good = vec![
            json!({"address": "K/18|a", "title": "问题 7.1：有理逼近", "body": "**题目**：给定无理数 x，证明存在无穷多组互素整数 p, q。\n\n**提示**：利用引理 1.1。"}),
            json!({"address": "K/18|a|5", "title": "问题 7.6*：选择公理", "body": "**题目**：选择公理与良序原理等价，这一事实可由下面推出。\n\n**提示**：考虑集合 E 的所有子集上的一切良序所构成的集族。"}),
        ];
        let pf = exercise_faults(&p_proj, &|ch| if ch == "ch1" { p_good.clone() } else { Vec::new() }, &p_lines);
        assert!(pf.is_empty(), "{pf:?}");
        let bad = vec![
            json!({"address": "K/8|a|1", "title": "1.19：两定点距离之比", "body": "**题目**：设 a 与 b 属于 k 维空间，求球心。\n\n**答案**：c 是某个点。"}),
            json!({"address": "K/8|a|2", "title": "1.2：12 不是平方", "body": "**题目**：证明不存在平方等于十二的有理数。\n\n**答案**：自己解出的答案。"}),
            json!({"address": "K/8|a|3", "title": "1.3：消去律", "body": "**题目**：证明乘法的消去律。\n\n**提示**：随便试试。"}),
            json!({"address": "K/8|a|4", "title": "2.6：放错章的题", "body": "**题目**：别的。"}),
        ];
        let f = exercise_faults(&projection, &of(bad.clone()), &lines).join("\n");
        assert!(f.contains("1.19 [[K/8|a|1]] does not render the book's answer"), "{f}");
        assert!(f.contains("1.2 [[K/8|a|2]] writes an answer the book does not print"), "{f}");
        assert!(f.contains("1.3 [[K/8|a|3]] does not render the book's hint"), "{f}");
        assert!(f.contains("[[K/8|a|4]] claims exercise 2.6, which chapter ch1 does not print"), "{f}");
        let only_two = exercise_faults(&projection, &of(bad[..2].to_vec()), &lines);
        assert_eq!(only_two.iter().filter(|l| l.contains("has no Card")).count(), 1, "1.3 has no Card at all");
        let none = exercise_faults(&projection, &|_: &str| Vec::new(), &lines);
        assert_eq!(none.iter().filter(|l| l.contains("has no Card")).count(), 3, "another chapter's Cards never count");
    }


    #[test]
    fn a_group_lists_who_writes_each_run_of_its_passages() {
        let projection = json!({"leaves": [
            {"section": "s01.md", "line": 1, "end": 1, "obligation": "none", "destination": null},
            {"section": "s01.md", "line": 3, "end": 3, "obligation": "write", "destination": "narrative:ch1"},
            {"section": "s01.md", "line": 5, "end": 5, "obligation": "write", "destination": "narrative:ch1"},
            {"section": "s01.md", "line": 7, "end": 9, "obligation": "write", "destination": "unit:ch1:theorem:1.19"},
            {"section": "s01.md", "line": 11, "end": 11, "obligation": "write", "destination": "unit:ch1:theorem:1.19"},
            {"section": "s01.md", "line": 13, "end": 13, "obligation": "write", "destination": "exercise:ch1:exercise:1"}
        ]});
        let units = vec![json!({"object_id": "ch1:theorem:1.19", "id": "定理 1.19", "address": "k/1|a"})];
        let text = group_ownership(&projection, &["s01.md".to_string()], &units);
        let want: String = ["- s01.md 3-5：你写（读书笔记）", "- s01.md 7-11：定理 1.19 [[k/1|a]]（单元流水线写，你只链接）", "- s01.md 13：你写（习题卡）"].iter().map(|l| format!("{l}{NL}")).collect();
        assert_eq!(text, want);
    }


    fn model(level: &str, order: Value) -> Value {
        json!({"head":{"address":"k/5|a","title":"幂法则","body":"…"},"level":level,"build":{"order":order},"parts":[]})
    }

    #[test]
    fn a_formal_result_the_source_proves_is_reviewed_through_its_main_line_steps() {
        let unit = json!({"form":"theorem","proof":123,"address":"k/5|a"});
        let order = json!([
            {"address":"k/5|a|1","facet":"前提","line":"main"},
            {"address":"k/5|a|2","facet":"证明：二项展开","line":"main"},
            {"address":"k/5|a|3","facet":"例子","line":"main"},
            {"address":"k/5|a|4","facet":"证明：另一法","line":"side"}
        ]);
        match proof_decision(&unit, &model("formal", order)) {
            ProofDecision::Review(steps) => {
                let at: Vec<String> = steps.iter().map(|s| field(s, "address")).collect();
                // The proof review reads the premises as context and owns the plan, the 证明 steps and the
                // conclusion; the compiler's independent reviewer owns the derivations (thompson pilot).
                assert_eq!(at, vec!["k/5|a|2"]);
            }
            other => panic!("expected a review, got {other:?}"),
        }
    }

    #[test]
    fn a_proof_the_source_gives_and_the_unit_lacks_is_an_unmet_obligation() {
        // thompson1914calculus: 96 results had 0 parts, the proof queue was empty, and the
        // stage reported done.
        let unit = json!({"form":"theorem","proof":123,"address":"k/5|a"});
        assert!(matches!(proof_decision(&unit, &model("formal", json!([]))), ProofDecision::Unmet(_)));
        // A unit the model layer never built is unmet too, never skipped.
        assert!(matches!(proof_decision(&unit, &Value::Null), ProofDecision::Unmet(_)));
        // Premises and a conclusion without a single proof step are no proof (Astra round 5).
        let framed = json!([{"address":"k/5|a|1","facet":"前提","line":"main"},{"address":"k/5|a|2","facet":"结论","line":"main"}]);
        assert!(matches!(proof_decision(&unit, &model("formal", framed)), ProofDecision::Unmet(_)));
        // A derivation proves the result (Astra round 6), so the unit is not unmet; the proof review owns its plan
        // and conclusion, and the compiler's reviewer the derivation itself (thompson pilot, 2026-11-22).
        let derived = json!([{"address":"k/5|a|1","facet":"证明思路","line":"main"},{"address":"k/5|a|2","facet":"推导：二项展开","line":"main"},{"address":"k/5|a|3","facet":"结论","line":"main"}]);
        match proof_decision(&unit, &model("formal", derived)) {
            ProofDecision::Review(steps) => assert_eq!(steps.iter().map(|s| field(s, "address")).collect::<Vec<_>>(), vec!["k/5|a|1", "k/5|a|3"]),
            other => panic!("a derivation proof is reviewed through its plan and conclusion, got {other:?}"),
        }
        assert!(!is_proof_step("推导：二项展开") && !is_proof_step("前提"), "derivations and premises are not the proof review's");
        assert!(is_proof_step("证明思路") && is_proof_step("证明：n 为正整数") && is_proof_step("结论"));
        let english = json!([{"address":"k/5|a|1","facet":"Derivation: expand","line":"main"}]);
        assert!(matches!(proof_decision(&unit, &model("formal", english)), ProofDecision::Skip), "a bare derivation proves the result and leaves the proof review nothing");
        let planned = json!([{"address":"k/5|a|1","facet":"证明思路","line":"main"},{"address":"k/5|a|2","facet":"结论","line":"main"}]);
        assert!(matches!(proof_decision(&unit, &model("formal", planned)), ProofDecision::Unmet(_)), "a proof plan is no proof step");
    }

    #[test]
    fn a_proof_in_another_section_is_still_the_sources_and_an_unbuilt_unit_owes_it() {
        // P1a: Rudin 1.19's proof is the Appendix, so the statement's own section gives no proof line.
        let unit = json!({"form":"theorem","proof":0,"proof_status":"deferred_in_slice","proof_at":"s07.md:5","address":"k/1|a"});
        match proof_decision(&unit, &Value::Null) {
            ProofDecision::Unmet(why) => assert!(why.contains("s07.md:5"), "{why}"),
            other => panic!("a deferred proof of an unbuilt unit is unmet, got {other:?}"),
        }
        let external = json!({"form":"theorem","proof":0,"proof_status":"external","address":"k/3|b"});
        assert!(matches!(proof_decision(&external, &Value::Null), ProofDecision::Skip), "a proof outside the book is no obligation here");
    }

    #[test]
    fn the_notation_table_keeps_each_sense_of_a_symbol_and_only_checked_locators() {
        // Bug G: one row per symbol string, and `第 24 章` written in a 21-chapter book.
        let units = json!({"units":[{"id":"定义「微分 dx」","address":"k/2|a"}]});
        let raw = json!({"symbols":[
            {"symbol":"$dx$","meaning":"x 的一小部分","unit":"定义「微分 dx」"},
            {"symbol":"$dx$","meaning":"x 的一小部分","unit":"定义「微分 dx」"},
            {"symbol":"$C$","meaning":"积分常数","unit":"第 24 章"},
            {"symbol":"$C$","meaning":"圆周长","unit":""}
        ]});
        let (n, _, body) = notation_table(&raw, &units, "k", "微积分", 80);
        assert_eq!(n, 3, "the same symbol with two meanings keeps two rows; an exact repeat is one");
        assert!(body.contains("| $dx$ | x 的一小部分 | 定义「微分 dx」 [[k/2|a]] |"));
        assert!(body.contains("| $C$ | 积分常数 | — |"), "an unchecked locator is not written");
        assert!(body.contains("| $C$ | 圆周长 | — |"));
        assert!(!body.contains("第 24 章"));
        // Astra round 5: a case-insensitive key merged $C$ and $c$; an unresolved first row hid a later locator.
        let raw = json!({"symbols":[
            {"symbol":"$C$","meaning":"常数","unit":"第 3 章"},
            {"symbol":"$c$","meaning":"常数","unit":""},
            {"symbol":"$C$","meaning":"常数","unit":"定义「微分 dx」"}
        ]});
        let (n, _, body) = notation_table(&raw, &units, "k", "微积分", 80);
        assert_eq!(n, 2);
        assert!(body.contains("| $C$ | 常数 | 定义「微分 dx」 [[k/2|a]] |") && body.contains("| $c$ | 常数 | — |"));
    }

    #[test]
    fn a_replay_adopts_the_skeleton_heads_a_crash_left_unrecorded() {
        // Astra round 5: the skeleton writes heads, then saves units.json; a crash between them made a
        // replay allocate the same units twice.
        let units = vec![json!({"id":"定理「幂法则」"}), json!({"id":"定义「微分 dx」"})];
        let heads = vec![
            json!({"address":"k/5|a","type":"model","form":"theorem","body":"**陈述**：待写。\n\n来源：[[k]] 定理「幂法则」（`sections/s05.md:107-123`）"}),
            json!({"address":"k/5|z","type":"model","form":"theorem","body":"**陈述**：待写。\n\n来源：[[other]] 定义「微分 dx」（`x`）"}),
            json!({"address":"k/5|y","type":"idea","body":"来源：[[k]] 定义「微分 dx」（`x`）"}),
        ];
        let adopted = recover_allocation("k", &units, &heads).unwrap();
        assert_eq!(adopted, vec![("定理「幂法则」".to_string(), "k/5|a".to_string())], "only a typed head of this book with the unit's own source line");
        // Astra round 6: the head must have the unit's form, and two candidates are a fault, not a guess.
        let typed = vec![json!({"id":"定理「幂法则」","form":"theorem"})];
        let wrong_form = vec![json!({"address":"k/5|a","type":"model","form":"definition","body":"来源：[[k]] 定理「幂法则」（`x`）"})];
        assert!(recover_allocation("k", &typed, &wrong_form).unwrap().is_empty());
        let twice = vec![
            json!({"address":"k/5|a","type":"model","form":"theorem","body":"来源：[[k]] 定理「幂法则」（`x`）"}),
            json!({"address":"k/5|b","type":"model","form":"theorem","body":"来源：[[k]] 定理「幂法则」（`x`）"}),
        ];
        assert!(recover_allocation("k", &typed, &twice).is_err());
        // The chapter's Theory Card is adopted the same way, by its own source line.
        let theories = vec![
            json!({"address":"k/5|b","type":"model","form":"theory","body":"**结构**：\n- [[k/5|a]]\n\n来源：[[k]] 第四章"}),
            json!({"address":"k/6|b","type":"model","form":"theory","body":"来源：[[k]] 第四章之二"}),
        ];
        assert_eq!(recover_theory("k", "第四章", &theories).unwrap().as_deref(), Some("k/5|b"));
        assert_eq!(recover_theory("k", "第五章", &theories).unwrap(), None);
    }

    #[test]
    fn an_answered_theory_without_objects_says_so_instead_of_keeping_the_placeholder() {
        // thompson pilot, 2026-11-22: the one-member theory 5|b had no object, and the skeleton's
        // `**对象**：待写。` stayed, so the release gate (rightly) found a placeholder.
        assert_eq!(objects_section(&[]), "**对象**：无。");
        assert_eq!(objects_section(&["- [[k/4|b]]：撇号记号".to_string()]), "**对象**：\n- [[k/4|b]]：撇号记号");
        assert!(!crate::report::is_placeholder("理论", &objects_section(&[])));
    }

    #[test]
    fn an_indexed_unit_the_tree_lacks_is_missing() {
        // Astra round 5: a unit with no allocated head contributed 0 placeholders and 0 obligations.
        let head = |a: &str, form: &str| json!({"address":a,"form":form});
        let allocation = json!({"units":[
            {"id":"定理「幂法则」","address":"k/5|a","form":"theorem"},
            {"id":"定理「链式法则」","address":"","form":"theorem"},
            {"id":"定义「微分 dx」","address":"k/2|a","form":"definition"}
        ]});
        let heads = vec![head("k/5|a", "theorem")];
        assert_eq!(missing_units(&allocation, &heads), vec!["定理「链式法则」 (no address)".to_string(), "定义「微分 dx」 [[k/2|a]]".to_string()]);
        assert!(missing_units(&allocation, &[head("k/5|a", "theorem"), head("k/2|a", "definition")]).len() == 1);
        // Astra round 6: an allocation pointing at a Theory Card, or two units on one head, is no unit.
        let theory = json!({"units":[{"id":"定理「幂法则」","address":"k/5|b","form":"theorem"}]});
        assert_eq!(missing_units(&theory, &[head("k/5|b", "theory")]).len(), 1);
        let shared = json!({"units":[{"id":"定理「a」","address":"k/5|a","form":"theorem"},{"id":"定理「b」","address":"k/5|a","form":"theorem"}]});
        assert_eq!(missing_units(&shared, &[head("k/5|a", "theorem")]), vec!["定理「b」 [[k/5|a]] (shares its head)".to_string()]);
        let formless = json!({"units":[{"id":"定理「a」","address":"k/5|a","form":""}]});
        assert_eq!(missing_units(&formless, &[head("k/5|a", "theorem")]).len(), 1, "an allocation without a form names no unit (Astra round 7)");
    }

    #[test]
    fn math_denominator_requires_a_bound_projection_and_every_allocated_unit() {
        let projection = |objects: Value| {
            let mut value = json!({"objects": objects, "leaves": [], "faults": []});
            value["hash"] = json!(source_projection_hash(&value));
            value
        };
        let mut index = json!({"projection": projection(json!([])), "units": []});
        index["projection_hash"] = index["projection"]["hash"].clone();
        let mut allocation = json!({"index_hash": index["projection_hash"], "units": []});
        assert!(math_denominator_faults(None, None, false).is_empty());
        assert_eq!(math_denominator_faults(None, None, true).len(), 2);
        assert_eq!(math_denominator_faults(None, Some(&allocation), false)[0].0, "M0");
        assert_eq!(math_denominator_faults(Some(&index), None, true)[0].0, "M0");
        assert!(math_denominator_faults(Some(&index), Some(&allocation), true).is_empty());

        allocation["index_hash"] = json!("another-index");
        assert_eq!(math_denominator_faults(Some(&index), Some(&allocation), true)[0].0, "M0");
        index["projection"]["leaves"] = Value::Null;
        assert_eq!(math_denominator_faults(Some(&index), Some(&allocation), true)[0].0, "M19");

        index["projection"] = projection(json!([{"id":"ch1:theorem:1","destination":"unit:ch1:theorem:1","kind":"theorem"}]));
        index["projection_hash"] = index["projection"]["hash"].clone();
        index["units"] = json!([{"object_id":"ch1:theorem:1","form":"theorem"}]);
        allocation["index_hash"] = index["projection_hash"].clone();
        let faults = math_denominator_faults(Some(&index), Some(&allocation), true);
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].0, "M0");
        assert!(faults[0].1.contains("missing from math/units.json"));
        allocation["units"] = index["units"].clone();
        assert!(math_denominator_faults(Some(&index), Some(&allocation), true).is_empty());
        allocation["units"].as_array_mut().unwrap().push(index["units"][0].clone());
        assert_eq!(math_denominator_faults(Some(&index), Some(&allocation), true)[0].0, "M0");
    }

    #[test]
    fn math_coverage_requires_the_prepared_sections_and_their_leaves() {
        let sections = vec![index::Section {
            file: "s01.md".into(), group: 1, chapter: "chapter".into(), lines: vec!["A result.".into()],
        }];
        let hash = crate::canon::sha256_hex(b"A result.");
        let mut projection = json!({"source": {"sections": {"s01.md": hash}}, "leaves": []});
        assert!(math_source_fault(&projection, &sections).unwrap().contains("no coverage"));
        let leaf = &source::leaves(&sections[0].file, &sections[0].lines)[0];
        projection["leaves"] = json!([{"leaf": leaf.id}]);
        assert!(math_source_fault(&projection, &sections).is_none());
        projection["source"]["sections"]["s01.md"] = json!("different text");
        assert!(math_source_fault(&projection, &sections).unwrap().contains("section texts"));
    }

    #[test]
    fn boundary_work_waits_for_a_written_unit_head() {
        // thompson1914calculus: 123 例子/非例 parts were bolted onto 待写 definitions.
        let head = |title: &str, body: &str| json!({"head":{"title":title,"body":body},"math":{"labels":[]},"parts":[]});
        assert!(!boundary_ready(&head("微分 dx：待写", "**陈述**：待写。")));
        assert!(!boundary_ready(&Value::Null));
        assert!(boundary_ready(&head("微分 dx", "**定义**：(C1) $dx$ 是 $x$ 的一小部分。")));
    }

    #[test]
    fn definitions_concept_results_and_unproved_results_owe_no_proof_review() {
        let def = json!({"form":"definition","proof":0,"address":"k/2|a"});
        assert!(matches!(proof_decision(&def, &model("concept", json!([]))), ProofDecision::Skip));
        let concept = json!({"form":"theorem","proof":40,"address":"k/5|a"});
        assert!(matches!(proof_decision(&concept, &model("concept", json!([]))), ProofDecision::Skip));
        let asserted = json!({"form":"theorem","proof":0,"address":"k/5|a"});
        assert!(matches!(proof_decision(&asserted, &model("formal", json!([]))), ProofDecision::Skip));
    }

    fn test_compiler(staging: &Path, step: &str, apply: bool) -> Compiler {
        let work = staging.join("math");
        std::fs::create_dir_all(&work).unwrap();
        Compiler {
            p: Params {
                step: step.to_string(),
                staging: staging.to_string_lossy().into_owned(),
                out: String::new(),
                units_per_job: 4,
                supply: "examples".to_string(),
                main_results: 7,
                max_symbols: 80,
                job: String::new(),
                index_chars: 30000,
                apply,
            },
            zt: None,
            manifest: json!({"citation_key": "k", "book_title": "数学"}),
            key: "k".to_string(),
            title: "数学".to_string(),
            work: work.to_string_lossy().into_owned(),
        }
    }

    #[test]
    fn malformed_notation_rows_with_zero_valid_symbols_is_refused() {
        let td = tempfile::tempdir().unwrap();
        let staging = td.path();
        save_json(&staging.join("math/units.json").to_string_lossy(), &json!({"units": [], "theories": []})).unwrap();
        save_json(
            &staging.join("math/notation/out/notation.json").to_string_lossy(),
            &json!({"symbols": [{"symbol": "", "meaning": "bad"}]}),
        )
        .unwrap();
        let mut compiler = test_compiler(staging, "notation-apply", true);
        compiler.step_notation_apply().unwrap();
        assert!(!staging.join("math/notation/applied.json").exists(), "malformed non-empty symbols list must not write applied.json");
    }

    #[test]
    fn mid_apply_lock_refusal_propagates_stopped_on_write_failure() {
        let failure = calls::Failure {
            index: 0,
            message: "locked".to_string(),
            resolved: vec![],
            refusal: Some(json!({
                "error": "card_locked",
                "code": "card_locked",
                "message": "locked by owner",
                "tree": "K"
            })),
        };
        let err = write_failure_error("zt", vec![], failure);
        let stopped = crate::lockcheck::stopped_refusal(&err).expect("expected Stopped lock refusal");
        assert_eq!(stopped["code"], json!("card_locked"));
        assert_eq!(stopped["tree"], json!("K"));
    }

    #[test]
    fn zero_symbol_notation_apply_writes_no_card_and_records_no_symbols() {
        let td = tempfile::tempdir().unwrap();
        let staging = td.path();
        save_json(&staging.join("math/units.json").to_string_lossy(), &json!({"units": [], "theories": []})).unwrap();
        save_json(&staging.join("math/notation/out/notation.json").to_string_lossy(), &json!({"symbols": []})).unwrap();
        let mut compiler = test_compiler(staging, "notation-apply", true);
        compiler.step_notation_apply().unwrap();
        let applied = read_json(&staging.join("math/notation/applied.json").to_string_lossy()).unwrap();
        assert_eq!(applied["symbols"], json!(0));
        assert!(applied["card"].is_null(), "0-symbol notation must record card: null");
        assert_eq!(applied["disposition"], json!("no_symbols"));
    }

    #[test]
    fn notation_table_rendered_card_passes_zt_check_without_r7() {
        let units = json!({"units":[{"id":"定义「微分 dx」","address":"k/2|a"}]});
        let raw = json!({"symbols":[
            {"symbol":"$dx$","meaning":"x 的一小部分","unit":"定义「微分 dx」"}
        ]});
        for (raw_in, expected_n) in [(&raw, 1usize), (&json!({"symbols": []}), 0usize)] {
            let (n, title, body) = notation_table(raw_in, &units, "k", "微积分", 80);
            assert_eq!(n, expected_n);
            let tf = tempfile::NamedTempFile::new().unwrap();
            serde_json::to_writer(&tf, &json!([{"address": "k/1|a", "title": title, "body": body, "type": "idea", "category": "notation", "book": "k"}])).unwrap();
            let args = crate::check::Check { json: tf.path().to_string_lossy().into_owned(), ..Default::default() }.args();
            let lines = crate::check::run_lines_offline(&args).unwrap();
            let r_faults: Vec<&String> = lines.iter().filter(|l| !l.contains("(advisory)") && l.split_whitespace().nth(1).is_some_and(|r| r.starts_with('R') && r[1..].bytes().all(|b| b.is_ascii_digit()))).collect();
            assert!(r_faults.is_empty(), "expected 0 blocking R faults for symbols={n}, got: {r_faults:?}");
        }
    }

    #[test]
    fn boundary_check_and_apply_reject_r4_and_r22_before_publication() {
        let td = tempfile::tempdir().unwrap();
        let staging = td.path();
        save_json(
            &staging.join("math/units.json").to_string_lossy(),
            &json!({"units": [
                {"address": "k/1|a", "form": "definition", "level": "concept"},
                {"address": "k/2|a", "form": "theorem", "level": "formal"}
            ], "theories": []}),
        )
        .unwrap();
        save_json(
            &staging.join("math/boundary/state.json").to_string_lossy(),
            &json!({"batches": {"b-01": ["k/1|a", "k/2|a"]}, "created": {}}),
        )
        .unwrap();
        save_json(
            &staging.join("math/boundary/out/b-01.json").to_string_lossy(),
            &json!({"items": [
                {
                    "unit": "k/1|a",
                    "example": {"title": "例子：闭集满足条件", "body": "这个集合被定义为闭集。", "supplied": false},
                    "non_example": null
                },
                {
                    "unit": "k/2|a",
                    "hypothesis": "H1",
                    "title": "假设作用：需要有界条件",
                    "role": "第一步用到有界性。",
                    "used_in": "",
                    "counterexample": {"title": "反例：A \\subset B 不成立", "body": "取闭区间证明反例成立。", "supplied": true}
                }
            ]}),
        )
        .unwrap();

        let mut check_c = test_compiler(staging, "boundary-check", false);
        check_c.p.job = "b-01".to_string();
        let faults = check_c.boundary_draft_faults("b-01").unwrap();
        assert!(faults.iter().any(|l| l.contains("R4")), "expected R4 fault, got: {faults:?}");
        assert!(faults.iter().any(|l| l.contains("R22")), "expected R22 fault, got: {faults:?}");

        let mut apply_c = test_compiler(staging, "boundary-apply", true);
        let err = apply_c.step_boundary_apply().unwrap_err().to_string();
        assert!(err.contains("R4") && err.contains("R22"), "expected apply refusal naming R4 & R22 before publication, got: {err}");
    }

    #[test]
    fn proof_fix_rejects_r3_on_spliced_head_and_r13_r4_r22_on_parts() {
        let head = json!({
            "address": "k/82|n",
            "title": "定理 9.10：单调函数几乎处处可微",
            "body": "**动机**\n说明。\n\n**陈述**\n(H1) $f$ 单调。\n结论：$f$ 几乎处处可微。\n\n**结构**\n\n- 前提 [[k/82|n|1]]：前提",
            "facet": "",
            "type": "model"
        });
        // Semicolon (R3) in spliced 陈述 must be refused.
        match judge_proof_fix(&head, "(H1) $f$ 单调；且有界。\n结论：$f$ 几乎处处可微。", true, "theorem", "formal").unwrap() {
            FixJudgement::Refused { why, dropped } => {
                assert!(why.contains("R3"), "expected R3 refusal on head, got: {why}");
                assert!(dropped.is_empty());
            }
            other => panic!("expected Refused on R3 head fix, got: {other:?}"),
        }
        // Clean head fix passes.
        assert!(matches!(
            judge_proof_fix(&head, "(H1) $f$ 单调。\n结论：$f$ 在区间上几乎处处可微。", true, "theorem", "formal").unwrap(),
            FixJudgement::Write { .. }
        ));

        let part = json!({
            "address": "k/53|ab|a|2",
            "title": "证明：构造覆盖",
            "body": "依赖 [[k/53|ab|a|1]]：用到前提。",
            "facet": "证明：构造覆盖",
            "type": "model"
        });
        // >24 sentences triggers R13 on part.
        let long_body = std::iter::once("依赖 [[k/53|ab|a|1]]：用到前提。".to_string())
            .chain((1..=25).map(|i| format!("第 {i} 句写出一步。")))
            .collect::<Vec<_>>()
            .join("");
        match judge_proof_fix(&part, &long_body, false, "theorem", "formal").unwrap() {
            FixJudgement::Refused { why, .. } => assert!(why.contains("R13"), "expected R13 refusal on part, got: {why}"),
            other => panic!("expected Refused on R13 part fix, got: {other:?}"),
        }
        // Passive voice (R4) and bare latex (R22) on part are refused too.
        match judge_proof_fix(&part, "依赖 [[k/53|ab|a|1]]：集合被取作覆盖。", false, "theorem", "formal").unwrap() {
            FixJudgement::Refused { why, .. } => assert!(why.contains("R4"), "expected R4 refusal on part, got: {why}"),
            other => panic!("expected Refused on R4 part fix, got: {other:?}"),
        }
        match judge_proof_fix(&part, "依赖 [[k/53|ab|a|1]]：取 A \\subset B。", false, "theorem", "formal").unwrap() {
            FixJudgement::Refused { why, .. } => assert!(why.contains("R22"), "expected R22 refusal on part, got: {why}"),
            other => panic!("expected Refused on R22 part fix, got: {other:?}"),
        }
        // In-place text with a retained R3 fault must also be refused instead of accepted untouched.
        let broken_part = json!({
            "address": "k/53|ab|a|3",
            "title": "证明：保留分号",
            "body": "依赖 [[k/53|ab|a|1]]：第一步；第二步。",
            "facet": "证明：保留分号",
            "type": "model"
        });
        match judge_proof_fix(&broken_part, "依赖 [[k/53|ab|a|1]]：第一步；第二步。", false, "theorem", "formal").unwrap() {
            FixJudgement::Refused { why, .. } => assert!(why.contains("R3"), "expected R3 refusal on in-place broken text, got: {why}"),
            other => panic!("expected Refused on broken in-place fix, got: {other:?}"),
        }
    }

    #[test]
    fn canonical_exercise_titles_accept_chapter_and_section_qualifiers() {
        for (title, label) in [
            ("习题 1（2）：题目", "1"),
            ("习题 1 ( 2 )：题目", "1"),
            ("习题 1（Ch. 2）：题目", "1"),
            ("习题 1 (Ch. 2): 题目", "1"),
            ("习题 1（第 2 章）：题目", "1"),
            ("第 10 节问题 1*：题目", "10.1"),
            ("第 A 节问题 2. *：题目", "A.2"),
        ] {
            assert_eq!(source::canonical_exercise_label("ch2", title).as_deref(), Some(label), "{title}");
        }
        assert_eq!(source::canonical_exercise_label("ch2", "习题 1 文献附注：题目"), None);
        assert_eq!(source::canonical_exercise_label("ch2", "习题 ..：题目"), None);
    }

    #[test]
    fn exercise_labels_use_source_spans_and_visit_chapters_once() {
        let projection = json!({"objects": [
            {"id": "ch2:exercise:9.1", "kind": "exercise", "key": {"chapter": "ch2", "label": "9.1"}, "statement": [{"section": "s02.md", "line": 1, "end": 1}]},
            {"id": "ch3:exercise:1", "kind": "exercise", "key": {"chapter": "ch3", "label": "1"}, "statement": [{"section": "s03.md", "line": 1, "end": 1}]},
            {"id": "ch2:exercise:10.2", "kind": "exercise", "key": {"chapter": "ch2", "label": "10.2"}, "statement": [{"section": "s02.md", "line": 2, "end": 2}]}
        ]});
        let lines = |file: &str| match file {
            "s02.md" => vec!["9.1. 证明每个有限集合都是紧的。".to_string(), "10.2. 证明每个开集都是其内部。".to_string()],
            "s03.md" => vec!["1. 证明有限集的任意子集也是有限集。".to_string()],
            _ => Vec::new(),
        };
        for title in ["问题 1：有限集合", "习题 1（2）：有限集合", "第 10 节问题 1*：有限集合"] {
            let visits = std::cell::RefCell::new(Vec::new());
            let cards_of = |chapter: &str| {
                visits.borrow_mut().push(chapter.to_string());
                match chapter {
                    "ch2" => vec![
                        json!({"address": "k/2|a", "title": title, "body": "**题目**：证明每个有限集合都是紧的。\n\n来源：[[k]] s02.md:1"}),
                        json!({"address": "k/2|b", "title": "第 10 节问题 2*：开集", "body": "**题目**：证明每个开集都是其内部。"}),
                    ],
                    "ch3" => vec![
                        json!({"address": "k/3|a", "title": "习题 1（Ch. 3）：有限集", "body": "**题目**：证明有限集的任意子集也是有限集。"}),
                    ],
                    _ => Vec::new(),
                }
            };
            let faults = exercise_faults(&projection, &cards_of, &lines);
            assert!(faults.is_empty(), "{title}: {faults:?}");
            assert_eq!(visits.into_inner(), ["ch2", "ch3"]);
        }
    }

    #[test]
    fn section_prefixed_exercise_titles_match_bare_labels_and_chapter_spans() {
        for (title, printed, locator) in [
            ("第 10 节问题 1*：题目", "1", None),
            ("问题 1：题目", "10.1", None),
            ("第 10 节问题 1*：题目", "9.2", Some("s02.md:1")),
        ] {
            let projection = json!({"objects": [{
                "id": format!("ch2:exercise:{printed}"), "kind": "exercise",
                "key": {"chapter": "ch2", "label": printed},
                "statement": [{"section": "s02.md", "line": 1, "end": 1}],
            }]});
            let cards = |_: &str| vec![json!({"address": "k/2|a", "title": title,
                "body": "**题目**：证明每个有限集合都是紧的。", "src": locator})];
            let lines = |_: &str| vec![format!("{printed}. 证明每个有限集合都是紧的。")];
            let faults = exercise_faults(&projection, &cards, &lines);
            assert!(faults.is_empty(), "{title} / {printed}: {faults:?}");
        }
    }

    #[test]
    fn exercise_labels_still_block_missing_duplicates_and_ambiguous_locators() {
        let mut projection = json!({"objects": [
            {"id": "ch2:exercise:9.1", "kind": "exercise", "key": {"chapter": "ch2", "label": "9.1"}, "statement": [{"section": "s02.md", "line": 1, "end": 1}]}
        ]});
        let lines = |_: &str| vec!["9.1. 证明每个有限集合都是紧的。".to_string()];
        let exact = json!({"address": "k/2|a", "title": "习题 9.1：有限集合", "body": "**题目**：证明每个有限集合都是紧的。"});
        let bare = json!({"address": "k/2|b", "title": "问题 1：有限集合", "body": "**题目**：证明每个有限集合都是紧的。", "src": "s02.md:1"});
        let missing = exercise_faults(&projection, &|_| Vec::new(), &lines);
        assert_eq!(missing, ["exercise ch2:exercise:9.1 has no Card"]);
        let duplicate = exercise_faults(&projection, &|_| vec![exact.clone(), bare.clone()], &lines);
        assert_eq!(duplicate, ["exercise ch2:exercise:9.1 has 2 Cards: k/2|a, k/2|b"]);

        projection["objects"].as_array_mut().unwrap().push(json!({
            "id": "ch2:exercise:10.1", "kind": "exercise", "key": {"chapter": "ch2", "label": "10.1"},
            "statement": [{"section": "s02.md", "line": 1, "end": 1}],
        }));
        let ambiguous = exercise_faults(&projection, &|_| vec![bare.clone()], &lines);
        assert!(ambiguous.iter().any(|fault| fault.contains("ambiguous exercise label 1")), "{ambiguous:?}");
        assert_eq!(ambiguous.iter().filter(|fault| fault.ends_with("has no Card")).count(), 2);

        let mut no_source = bare;
        no_source["src"] = Value::Null;
        let unsupported = exercise_faults(&projection, &|_| vec![no_source.clone()], &lines);
        assert_eq!(unsupported.iter().filter(|fault| fault.ends_with("has no Card")).count(), 2);
    }

    #[test]
    fn boundary_settlement_checks_kept_candidates_against_review_and_checkpoint() {
        let at = "k/1|a";
        let target = "k/1|b";
        let mut card = json!({"address": target, "card_id": "card-a", "title": "Example", "body": "See [[K/2|e|d]]."});
        let reviewed = calls::authored_fingerprint(&card);
        let kept = json!({"address": at, "card_id": "card-a", "reviewed_fingerprint": reviewed});
        let original = json!({"fingerprint": reviewed, "card_id": "card-a"});
        assert_eq!(
            verify_boundary_candidate_fingerprint(&kept, None, &card, &BTreeMap::new(), at, target).unwrap(),
            reviewed,
        );

        let moves = [json!({"moved": {"K/2|e|d": "K/2|e|c"}}), json!({"moved": {"K/2|e|c": "K/2|e|b"}})];
        let back = settle_rename_back(&moves, &HashSet::new());
        card["body"] = json!("See [[K/2|e|b]].");
        assert_eq!(
            verify_boundary_candidate_fingerprint(&kept, Some(&original), &card, &back, at, target).unwrap(),
            reviewed,
        );

        card["body"] = json!("Changed after review. See [[K/2|e|b]].");
        let error = verify_boundary_candidate_fingerprint(&kept, None, &card, &back, at, target).unwrap_err();
        assert_eq!(error.to_string(), "boundary candidate \"k/1|a\" at \"k/1|b\" changed since boundary review");

        let mut legacy = kept;
        legacy["reviewed_fingerprint"] = json!("");
        let error = verify_boundary_candidate_fingerprint(&legacy, Some(&original), &card, &back, at, target).unwrap_err();
        assert_eq!(error.to_string(), "boundary candidate \"k/1|a\" at \"k/1|b\" changed since settlement began");

        // Deleting |y produces simultaneous moves |aa -> |z and |z -> |y (|aa sorts before |z).
        let moves = vec![json!({"moved": {"K/2|aa": "K/2|z", "K/2|z": "K/2|y"}})];
        let back_z = settle_rename_back(&moves, &HashSet::new());
        assert_eq!(back_z.get("K/2|y").map(String::as_str), Some("K/2|z"));
        assert_eq!(back_z.get("K/2|z").map(String::as_str), Some("K/2|aa"));
    }

    #[test]
    fn boundary_delete_verification_rejects_changed_text_with_the_same_card_id() {
        let address = "k/1|a";
        let mut card = json!({"address": address, "card_id": "card-a", "title": "Example", "body": "See [[K/2|e|d]]."});
        let reviewed = calls::authored_fingerprint(&card);
        let preview = json!({"archive_revision": 42});
        let back = BTreeMap::from([("K/2|e|b".into(), "K/2|e|d".into())]);
        card["body"] = json!("See [[K/2|e|b]].");
        let verify = |record: Value, card: Value| {
            verify_boundary_delete_targets(
                &json!({"archive_id": "archive-a", "records": [record]}),
                &preview,
                &back,
                |addresses| {
                    assert_eq!(addresses, &[address.to_owned()]);
                    Ok((HashMap::from([(address.to_owned(), card)]),
                        MathArchiveView { identity: json!({"id": "archive-a"}), revision: 42 }))
                },
            )
        };
        let mut record = json!({"target": address, "card_id": "card-a", "reviewed_fingerprint": reviewed, "removed": reviewed});
        verify(record.clone(), card.clone()).unwrap();
        card["body"] = json!("Changed after review. See [[K/2|e|b]].");
        let error = verify(record.clone(), card.clone()).unwrap_err();
        assert_eq!(error.to_string(), "boundary candidate k/1|a changed after review; re-review before deleting");

        let mut legacy = record.clone();
        legacy["reviewed_fingerprint"] = Value::Null;
        assert!(verify(legacy, card.clone()).unwrap_err().to_string().contains("changed after review"));

        record["removed"] = json!(calls::authored_fingerprint(&card));
        assert!(verify(record, card).unwrap_err().to_string().contains("changed after review"));
    }

    #[test]
    fn settle_rename_journal_keeps_prior_attempts_and_composes_moves_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settle-moves.jsonl");
        let path = path.to_str().unwrap();
        let legacy = json!({"i": 0, "attempt": "first", "moved": {"k/1|d": "k/1|c", "k/1|c": "k/1|b"}});
        append_settle_journal(path, std::slice::from_ref(&legacy)).unwrap();
        let first_bytes = std::fs::read(path).unwrap();
        let deletions = [
            json!({"op_key": "second", "address": "k/1|a", "moved": {"k/1|c": "k/1|b", "k/1|b": "k/1|a"}}),
            json!({"op_key": "third", "address": "k/1|z", "moved": {}}),
        ];
        let mut moves = read_settle_journal(path).unwrap();
        assert_eq!(resolve_settle_address("k/1|d", &moves), "k/1|c");
        sync_settle_moves(path, &mut moves, &deletions).unwrap();
        let full_bytes = std::fs::read(path).unwrap();
        assert!(full_bytes.starts_with(&first_bytes));
        let mut recovered = read_settle_journal(path).unwrap();
        sync_settle_moves(path, &mut recovered, &deletions).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), full_bytes);
        assert_eq!(recovered[0], legacy);
        assert_eq!(recovered.len(), 3);
        assert_eq!(resolve_settle_address("k/1|d", &recovered), "k/1|b");
        assert_eq!(resolve_settle_address("k/1|c", &recovered), "k/1|a");
    }

    #[test]
    fn boundary_operations_freeze_stable_keys_and_keep_linked_pairs_in_one_chunk() {
        let unit = "k/1|a";
        let batch = [json!(unit)];
        let example = json!({"unit": unit, "example": {"title": "例子", "body": "例子的正文。"}});
        let mut items = vec![example; 63];
        items.push(json!({
            "unit": unit, "hypothesis": "H1", "title": "假设的作用", "role": "假设用于第一步。",
            "counterexample": {"title": "反例", "body": "去掉假设后的反例。", "supplied": true},
        }));
        let answer = json!({"items": items});
        let (ops, skipped) = plan_boundary_ops("run", "b-01", &batch, &answer, false).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(ops, plan_boundary_ops("run", "b-01", &batch, &answer, false).unwrap().0);
        let dir = tempfile::tempdir().unwrap();
        let state_file = dir.path().join("state.json");
        let state_file = state_file.to_str().unwrap();
        save_math_checkpoint(state_file, &json!({"apply_ops": {"b-01": {"operations": ops}}})).unwrap();
        assert_eq!(read_json(state_file).unwrap()["apply_ops"]["b-01"]["operations"], json!(ops));
        assert_eq!(ops.iter().map(|op| field(op, "op_key")).collect::<HashSet<_>>().len(), 65);
        assert_eq!(math_batch_ranges(&ops).unwrap(), [0..63, 63..65]);
        let pair = math_batch_items(&ops[63..65]);
        assert_eq!(ops[64]["partner_ref"], pair[0]["client_ref"]);
        let link = format!("[[@@{}]]", field(&pair[0], "client_ref"));
        assert!(field(&pair[1]["arguments"], "body").contains(&link));

        let mut changed = answer.clone();
        changed["items"][63]["counterexample"]["body"] = json!("另一段反例正文。");
        let (changed_ops, _) = plan_boundary_ops("run", "b-01", &batch, &changed, false).unwrap();
        assert_eq!(ops[62]["op_key"], changed_ops[62]["op_key"]);
        assert_ne!(ops[63]["op_key"], changed_ops[63]["op_key"]);
        assert_ne!(ops[64]["op_key"], changed_ops[64]["op_key"]);
        let (without_supplied, skipped) = plan_boundary_ops("run", "b-01", &batch, &answer, true).unwrap();
        assert_eq!(skipped, 1);
        assert!(without_supplied[63]["partner_ref"].is_null());

        let mut bytes_bound = vec![ops[0].clone(), ops[63].clone(), ops[64].clone()];
        bytes_bound[0]["arguments"]["body"] = json!("a".repeat(MATH_BATCH_BYTES - 40));
        assert_eq!(math_batch_ranges(&bytes_bound).unwrap(), [0..1, 1..3]);

        let mut oversized = ops[63..65].to_vec();
        oversized[0]["arguments"]["body"] = json!("a".repeat(MATH_BATCH_BYTES));
        assert!(math_batch_ranges(&oversized).unwrap_err().to_string().contains("authored bytes"));
    }

    #[test]
    fn exercise_faults_ignores_grandchild_note_with_space_title() {
        let projection = json!({"objects": [
            {"id": "ch8:exercise:8.10", "kind": "exercise", "key": {"chapter": "ch8", "label": "8.10"}, "statement": [{"section": "s69.md", "line": 1, "end": 1}]}
        ]});
        let lines = |_: &str| vec!["8.10. 证明所有素数倒数之和发散。".to_string()];
        let cards = vec![
            json!({"address": "K/69|a|9", "title": "8.10：证明素数倒数之和发散", "body": "**题目**：证明所有素数倒数之和发散。"}),
            json!({"address": "K/69|a|9|a", "title": "习题 8.10 文献附注：素数倒数和发散的其他证明出处", "body": "对应 [[K/69|a|9]]：本附注列出两篇参考文献。\n\n来源：[[K]] 习题 8.10 附注"}),
        ];
        let f = exercise_faults(&projection, &|ch| if ch == "ch8" { cards.clone() } else { Vec::new() }, &lines);
        assert!(f.is_empty(), "grandchild literature note with space separator must not collide with 8.10: {f:?}");
    }

    #[test]
    fn exercise_faults_trims_leading_delimiter_only_before_hint_header() {
        let line = "3.22. 设 $X$ 是非空完备度量空间。证明贝尔定理。提示：找一列收缩的邻域 $E_n$。";
        let col = line.find("。提示").map(|b| line[..b].chars().count()).unwrap();
        let projection = json!({"objects": [
            {"id": "ch3:exercise:3.22", "kind": "exercise", "key": {"chapter": "ch3", "label": "3.22"}, "statement": [{"section": "s33.md", "line": 1, "end": 1, "end_col": col}]},
            {"id": "ch3:exercise:3.22:hint", "kind": "hint", "destination": "exercise:ch3:exercise:3.22", "statement": [{"section": "s33.md", "line": 1, "end": 1, "col": col}]},
            {"id": "ch3:exercise:3.23", "kind": "exercise", "key": {"chapter": "ch3", "label": "3.23"}, "statement": [{"section": "s33.md", "line": 2, "end": 2}]}
        ]});
        let lines = |_: &str| vec![
            line.to_string(),
            "。3.23. 证明两个柯西序列间距离收敛。".to_string(),
        ];
        let cards = vec![
            json!({"address": "K/33|a|21", "title": "3.22：证明贝尔定理", "body": "**题目**：3.22. 设 $X$ 是非空完备度量空间。证明贝尔定理。\n\n**提示**：找一列收缩的邻域 $E_n$。"}),
            json!({"address": "K/33|a|22", "title": "3.23：柯西序列间距离收敛", "body": "**题目**：证明两个柯西序列间距离收敛。"}),
        ];
        let f = exercise_faults(&projection, &|ch| if ch == "ch3" { cards.clone() } else { Vec::new() }, &lines);
        // 3.22 hint passes with trimmed `。` before 提示; 3.23 non-hint leading `。` is NOT blindly stripped.
        assert!(!f.iter().any(|l| l.contains("3.22")), "3.22 hint should pass after delimiter trim before 提示: {f:?}");
        assert!(f.iter().any(|l| l.contains("3.23")), "non-hint leading delimiter must not be blindly stripped: {f:?}");
    }

    #[test]
    fn exercise_faults_strips_see_also_annotations_without_particle_guessing() {
        let projection = json!({"objects": [
            {"id": "ch4:exercise:4.9", "kind": "exercise", "key": {"chapter": "ch4", "label": "4.9"}, "statement": [{"section": "s40.md", "line": 1, "end": 1}]},
            {"id": "ch5:exercise:5.15", "kind": "exercise", "key": {"chapter": "ch5", "label": "5.15"}, "statement": [{"section": "s47.md", "line": 1, "end": 1}]}
        ]});
        let lines = |file: &str| match file {
            "s40.md" => vec!["4.9. 证明一致连续性定义中的要求可用直径改写。".to_string()],
            _ => vec!["5.15. 设二次可微实函数满足导数界条件，证明不等式。".to_string()],
        };
        let cards_ch4 = vec![
            json!({"address": "K/40|a|10", "title": "4.9：直径表述一致连续性", "body": "**题目**：4.9. 证明[[一致连续@K/1|aj|gd]]性定义（另见 [[K/34|t]]）中的要求可用直径改写。\n\n来源：[[K]] 4.9"}),
        ];
        let cards_ch5 = vec![
            json!({"address": "K/47|a|14", "title": "5.15：导数界", "body": "**题目**：5.15. 设 [[K/45]] 的二次可微实函数满足导数界条件，证明不等式。"}),
        ];
        let f4 = exercise_faults(&projection, &|ch| if ch == "ch4" { cards_ch4.clone() } else if ch == "ch5" { vec![json!({"address": "K/47|a|14", "title": "5.15：导数界", "body": "**题目**：5.15. 设二次可微实函数满足导数界条件，证明不等式。"})] } else { Vec::new() }, &lines);
        assert!(f4.is_empty(), "(另见 [[...]]) annotation should be stripped cleanly: {f4:?}");
        let f5 = exercise_faults(&projection, &|ch| if ch == "ch5" { cards_ch5.clone() } else if ch == "ch4" { cards_ch4.clone() } else { Vec::new() }, &lines);
        assert!(f5.iter().any(|l| l.contains("5.15")), "inline bare [[addr]] without 另见 must still fail M21: {f5:?}");
    }

    #[test]
    fn exercise_faults_bijects_unnumbered_after_exercises_by_source_locator() {
        let projection = json!({"objects": [
            {"id": "ch2:exercise:2.19", "kind": "exercise", "key": {"chapter": "ch2", "label": "2.19"}, "statement": [{"section": "s14.md", "line": 67, "end": 74}]},
            {"id": "ch2:exercise:after-2.19-5", "kind": "exercise", "key": {"chapter": "ch2", "label": "after-2.19-5"}, "statement": [{"section": "s14.md", "line": 96, "end": 96}]},
            {"id": "ch2:exercise:after-2.19-7", "kind": "exercise", "key": {"chapter": "ch2", "label": "after-2.19-7"}, "statement": [{"section": "s14.md", "line": 100, "end": 100}]}
        ]});
        let lines = |_: &str| {
            let mut v = vec![String::new(); 105];
            v[66] = "2.19. 若 A 和 B 是不相交闭集，证明它们分离。".to_string();
            v[95] = "设 X 是每个无限子集都有极限点的度量空间。证明 X 是可分的。".to_string();
            v[99] = "设 X 是每个无限子集都有极限点的度量空间。证明 X 是紧的。".to_string();
            v
        };
        let anchor = json!({"address": "K/14", "title": "第 2 章习题", "body": "本章习题。"});
        let note = json!({"address": "K/14|n", "title": "拓扑注记：分离集补充", "body": "补充说明分离集的性质。\n\n来源：[[K]] 第 2 章"});
        let ex19 = json!({"address": "K/14|a|18", "title": "习题 2.19：分离集", "body": "**题目**：2.19. 若 A 和 B 是不相交闭集，证明它们分离。\n\n来源：[[K]] 2.19"});
        let ex5 = json!({"address": "K/14|a|23", "title": "习题「无限集均有极限点的空间可分」：可分性", "body": "**题目**：设 X 是每个无限[[子集@K/1|aj|e]]都有极限点的度量空间。证明 X 是可分的。\n\n来源：[[K]] 第 2 章习题（`sections/s14.md:96-96`）"});
        let ex7 = json!({"address": "K/14|a|25", "title": "习题「无限集均有极限点的空间紧」：紧性", "body": "**题目**：设 X 是每个无限[[子集@K/1|aj|e]]都有极限点的度量空间。证明 X 是紧的。\n\n来源：[[K]] 第 2 章习题（`sections/s14.md:100-100`）"});

        let good = vec![anchor.clone(), note.clone(), ex19.clone(), ex5.clone(), ex7.clone()];
        let f_good = exercise_faults(&projection, &|ch| if ch == "ch2" { good.clone() } else { Vec::new() }, &lines);
        assert!(f_good.is_empty(), "unique source-locator bijection should pass cleanly: {f_good:?}");

        // Swapping bodies under fixed locators must fail M21 even though the first 12 chars match!
        let mut swapped_5 = ex5.clone();
        swapped_5["body"] = json!("**题目**：设 X 是每个无限子集都有极限点的度量空间。证明 X 是紧的。\n\n来源：[[K]] 第 2 章习题（`sections/s14.md:96-96`）");
        let mut swapped_7 = ex7.clone();
        swapped_7["body"] = json!("**题目**：设 X 是每个无限子集都有极限点的度量空间。证明 X 是可分的。\n\n来源：[[K]] 第 2 章习题（`sections/s14.md:100-100`）");
        let f_swap = exercise_faults(&projection, &|ch| if ch == "ch2" { vec![ex19.clone(), swapped_5.clone(), swapped_7.clone()] } else { Vec::new() }, &lines);
        assert!(f_swap.iter().any(|l| l.contains("after-2.19-5")) && f_swap.iter().any(|l| l.contains("after-2.19-7")), "swapped bodies must fail M21: {f_swap:?}");

        // Missing locator fails 1:1 bijection and reports unclaimed exercise card.
        let mut no_loc = ex5.clone();
        no_loc["body"] = json!("**题目**：设 X 是每个无限子集都有极限点的度量空间。证明 X 是可分的。\n\n来源：[[K]] 第 2 章习题");
        let f_missing = exercise_faults(&projection, &|ch| if ch == "ch2" { vec![ex19.clone(), no_loc.clone(), ex7.clone()] } else { Vec::new() }, &lines);
        assert!(f_missing.iter().any(|l| l.contains("after-2.19-5")), "missing locator must fail M21: {f_missing:?}");

        // Editorial note quoting original opening cannot mask a rewritten **题目** field.
        let mut cheated = ex5.clone();
        cheated["body"] = json!("**题目**：设 X 是某个完备空间。\n\n（注：原书印作设 X 是每个无限子集都有极限点的度量空间。证明 X 是可分的。）\n\n来源：[[K]] 第 2 章习题（`sections/s14.md:96-96`）");
        let f_cheat = exercise_faults(&projection, &|ch| if ch == "ch2" { vec![ex19.clone(), cheated.clone(), ex7.clone()] } else { Vec::new() }, &lines);
        assert!(f_cheat.iter().any(|l| l.contains("after-2.19-5") && l.contains("question")), "trailing note must not mask altered question: {f_cheat:?}");
    }

    #[test]
    fn theory_apply_rejects_duplicate_or_foreign_answers_before_writing() {
        let td = tempfile::tempdir().unwrap();
        let staging = td.path();
        save_json(
            &staging.join("math/units.json").to_string_lossy(),
            &json!({"units": [], "theories": [
                {"address": "k/1|b", "chapter": "第 1 章"},
                {"address": "k/2|b", "chapter": "第 2 章"}
            ]}),
        ).unwrap();

        save_json(
            &staging.join("math/theory/out/t-01.json").to_string_lossy(),
            &json!({"theories": [{"address": "k/1|b", "title": "理论1"}]}),
        ).unwrap();
        let mut c1 = test_compiler(staging, "theory-apply", true);

        // Foreign k/9|b
        save_json(
            &staging.join("math/theory/out/t-02.json").to_string_lossy(),
            &json!({"theories": [
                {"address": "k/2|b", "title": "理论2"},
                {"address": "k/9|b", "title": "外来"}
            ]}),
        ).unwrap();
        let err2 = c1.step_theory_apply().unwrap_err().to_string();
        assert!(err2.contains("k/9|b"), "expected foreign theory error, got: {err2}");

        // Duplicate k/1|b
        save_json(
            &staging.join("math/theory/out/t-02.json").to_string_lossy(),
            &json!({"theories": [
                {"address": "k/1|b", "title": "重复"},
                {"address": "k/2|b", "title": "理论2"}
            ]}),
        ).unwrap();
        let err3 = c1.step_theory_apply().unwrap_err().to_string();
        assert!(err3.contains("k/1|b"), "expected duplicate theory error, got: {err3}");
    }

    #[test]
    fn skeleton_op_key_stays_invariant_and_reconcile_deduplicates_group_logs() {
        let k0 = skeleton_op_key("BookA", "abcdef0123456789", "units", 0).unwrap();
        let k64 = skeleton_op_key("BookA", "abcdef0123456789", "units", 64).unwrap();
        let kb = skeleton_op_key("BookB", "abcdef0123456789", "units", 0).unwrap();
        assert_ne!(k0, k64);
        assert_ne!(k0, kb, "op_key must be disjoint across distinct book keys with matching projection_hash");
        assert_eq!(k64, "math-skel-BookA-abcdef0123456789/units/1/skeleton/item-000064");
        assert_eq!(skeleton_op_key("BookA", "abcdef0123456789", "theory", 2).unwrap(), "math-skel-BookA-abcdef0123456789/theory/1/skeleton/item-000002");
        assert!(skeleton_op_key("BookA", "", "units", 0).is_err(), "empty projection_hash must fail closed");

        let td = tempfile::tempdir().unwrap();
        let st = td.path().to_string_lossy().into_owned();
        let groups = vec![json!({"n": 1})];
        let units = vec![
            json!({"id": "1.1", "group": 1, "section": "s01.md", "line": 3, "end": 3}),
            json!({"id": "1.2", "group": 1, "section": "s01.md", "line": 5, "end": 5}),
        ];
        let mut made = CiMap::new();
        made.insert("1.1", json!("K/1|a"));
        made.insert("1.2", json!("K/1|b"));
        std::fs::write(td.path().join("owned-g01.txt"), "K/1|z\nK/1|a\nK/1|a\nK/1|z\n").unwrap();
        std::fs::write(
            td.path().join("src-g01.txt"),
            "  # non-tab header note\nK/1|z\tsections/s01.md:1-1\nK/1|a\tsections/s01.md:3-3\nK/1|a\tsections/s01.md:3-3\n",
        ).unwrap();
        reconcile_skeleton_group_logs(&st, &groups, &units, &made).unwrap();
        assert_eq!(
            std::fs::read_to_string(td.path().join("owned-g01.txt")).unwrap(),
            "K/1|z\nK/1|a\nK/1|b\n"
        );
        assert_eq!(
            std::fs::read_to_string(td.path().join("src-g01.txt")).unwrap(),
            "  # non-tab header note\nK/1|z\tsections/s01.md:1-1\nK/1|a\tsections/s01.md:3-3\nK/1|b\tsections/s01.md:5-5\n"
        );
    }
}
