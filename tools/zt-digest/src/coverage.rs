//! `zt-digest coverage`: the Literature notes' paragraph coverage (L2, #185; design
//! `docs/literature-notes-proposal.md` §3.3).
//!
//! A staging folder is split into paragraph units (each `sections/sNN.md`), the run's own source
//! logs and the Model plans give every Card's line spans, and the skips of the card layer are read
//! from `coverage-skips-gNN.json`. A unit with no covering span and no skip is fault C1; a span
//! that names only a file covers nothing and is fault C2; a number on a Literature note, Finding
//! or Event that its spans' text does not carry is the advisory C3; a skip whose reason is not
//! one of the five, or a `重复` that names no other unit, is fault C4.
//!
//! ```text
//! zt-digest coverage -Out <staging> [-Group N] [-Draft <file>] [-Step]
//! ```
//!
//! The command reads files only: it writes nothing but `coverage.json` with `-Step`, changes no
//! Card and no ledger row, and the same staging folder gives the same lines.

use crate::args::Args;
use crate::ps;
use crate::util;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The five allowed skip reasons.
pub const REASONS: &[&str] = &["致谢", "参考文献", "目录", "版式", "重复"];

/// A paragraph unit of one staged section: a run of lines, 1-based and inclusive.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub section: String,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// One source span of a Card: a section and, when the span is usable, its line range.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub section: String,
    /// 1-based first line; `None` when the span names only a file.
    pub start: Option<usize>,
    pub end: Option<usize>,
    /// The span as the log wrote it, for the C2 line.
    pub raw: String,
}

/// The spans of one covering source: a Card, a Model part or a group anchor.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub address: String,
    pub spans: Vec<Span>,
}

/// A skip the card layer recorded, or one the draft proposes.
#[derive(Clone, Debug, PartialEq)]
pub struct Skip {
    pub span: Span,
    pub reason: String,
    /// The other unit a `重复` names.
    pub names: String,
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}(\s|$)").unwrap());
static FIGURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^!\[[^\]]*\]\(artifact:[^)]*\)\s*$").unwrap());
static RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*):(\d+)(?:-(\d+))?$").unwrap());
static BARE_RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)(?:-(\d+))?$").unwrap());

/// The paragraph units of one section file: non-blank blocks of at least 20 non-whitespace
/// characters.
///
/// A heading line or a figure line (`![…](artifact:…)`) is not a unit. A display formula
/// (`$$…$$`) belongs to the paragraph before it and extends that paragraph's line range; with no
/// paragraph before it, it is no unit of its own. A table (consecutive `|` lines) is one unit.
pub fn units(section: &str, text: &str) -> Vec<Unit> {
    let lines: Vec<&str> = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect();
    let mut out: Vec<Unit> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line.is_empty() || HEADING.is_match(line) || FIGURE.is_match(line) {
            i += 1;
            continue;
        }
        if line.starts_with("$$") {
            let from = i;
            i += 1;
            // A one-line `$$…$$` is complete; a lone `$$` opens a block that its closing `$$` ends.
            if line == "$$" {
                while i < lines.len() {
                    let done = lines[i].trim().ends_with("$$");
                    i += 1;
                    if done {
                        break;
                    }
                }
            }
            if let Some(last) = out.last_mut()
                && lines[last.end..from].iter().all(|l| l.trim().is_empty())
            {
                last.end = i;
            }
            continue;
        }
        let start = i;
        if line.starts_with('|') {
            while i < lines.len() && lines[i].trim().starts_with('|') {
                i += 1;
            }
        } else {
            while i < lines.len() {
                let next = lines[i].trim();
                if next.is_empty()
                    || HEADING.is_match(next)
                    || FIGURE.is_match(next)
                    || next.starts_with("$$")
                    || next.starts_with('|')
                {
                    break;
                }
                i += 1;
            }
        }
        let joined = lines[start..i].join("\n");
        if joined.chars().filter(|c| !c.is_whitespace()).count() >= 20 {
            out.push(Unit { section: section.to_string(), start: start + 1, end: i, text: joined });
        }
    }
    out
}

/// The spans a source log or a Model plan writes: `sections/s05.md:120-160,171-175`, an absolute
/// path to a staged section, or a comma- or semicolon-separated list of them.
///
/// A span's section is its path's file name (`s05.md`), so a staged section is named by a relative
/// path, an absolute path or a `\\?\` path alike. A token with no line range is a file-only span.
pub fn parse_spans(raw: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut path: Option<String> = None;
    for piece in raw.split(';') {
        for token in piece.split(',') {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            if let Some(c) = RANGE.captures(token) {
                let named = c[1].trim().to_string();
                let start: usize = c[2].parse().unwrap_or(0);
                let end: usize = c.get(3).map_or(start, |m| m.as_str().parse().unwrap_or(start));
                path = Some(named.clone());
                out.push(Span { section: file_name(&named), start: Some(start), end: Some(end), raw: token.to_string() });
            } else if BARE_RANGE.is_match(token) {
                let c = BARE_RANGE.captures(token).unwrap();
                let start: usize = c[1].parse().unwrap_or(0);
                let end: usize = c.get(2).map_or(start, |m| m.as_str().parse().unwrap_or(start));
                if let Some(named) = &path {
                    out.push(Span { section: file_name(named), start: Some(start), end: Some(end), raw: token.to_string() });
                }
            } else {
                path = Some(token.to_string());
                out.push(Span { section: file_name(token), start: None, end: None, raw: token.to_string() });
            }
        }
    }
    out
}

/// A path's last component, whichever separator the log used.
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

/// One group of the prepared run: its number, id (`g01`) and section files.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub n: i64,
    pub id: String,
    pub sections: Vec<String>,
    pub anchor: String,
}

/// One written Card, Finding or Event as a snapshot holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct CardRecord {
    pub address: String,
    pub category: String,
    pub body: String,
}

/// Everything the report reads: the staged sections, the run's sources, the recorded skips and
/// the Cards whose numbers are checked.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub groups: Vec<Group>,
    /// Section file name (`s01.md`) and its text, in manifest order.
    pub sections: Vec<(String, String)>,
    pub sources: Vec<Source>,
    pub skips: Vec<Skip>,
    pub cards: Vec<CardRecord>,
    /// The scope: `Some(n)` limits the report to group `n`'s sections and Cards.
    pub group: Option<i64>,
    /// A history run: a drafted Model, Event or Finding Card is fault C5.
    pub notes_only: bool,
    /// A mathematics run's source ownership (`math/index.json`, P1a): each leaf with its primary
    /// destination. Empty for every other run, which keeps the old rule.
    pub owners: Vec<Owned>,
}

/// One owned leaf of a mathematics run: its lines and the destination that writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Owned {
    pub section: String,
    pub start: usize,
    pub end: usize,
    pub destination: String,
    pub leaf: String,
    /// A piece of a line another destination shares (the leaf has columns).
    pub split: bool,
}

/// A destination a chapter writer writes: its reading notes, its exercise set, editorial notes.
fn writer_owns(destination: &str) -> bool {
    destination.starts_with("narrative:") || destination.starts_with("exercise:") || destination == "provenance"
}

/// One fault line: a location, a code and a message.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub section: String,
    pub start: usize,
    pub end: usize,
    pub code: &'static str,
    pub message: String,
    pub advisory: bool,
}

impl Fault {
    /// The line the command prints, e.g. `s01.md:120-128 C1 uncovered "…"`.
    pub fn line(&self) -> String {
        format!("{} {} {}{}", self.location(), self.code, self.message, if self.advisory { " (advisory)" } else { "" })
    }

    fn location(&self) -> String {
        if self.start == 0 {
            self.section.clone()
        } else if self.end > self.start {
            format!("{}:{}-{}", self.section, self.start, self.end)
        } else {
            format!("{}:{}", self.section, self.start)
        }
    }
}

/// One unit's outcome: who covers it, or what skip it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitReport {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub covered_by: Vec<String>,
    pub skip: Option<(String, String)>,
}

/// One section's outcome.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionReport {
    pub file: String,
    pub group: Option<i64>,
    pub units: usize,
    pub covered: usize,
    pub skipped: usize,
    pub uncovered: usize,
    pub detail: Vec<UnitReport>,
}

/// One Card's spans and its numbers that no span carries.
#[derive(Clone, Debug, PartialEq)]
pub struct CardReport {
    pub address: String,
    pub category: String,
    pub spans: Vec<String>,
    pub numbers: Vec<String>,
    pub missing: Vec<String>,
}

/// The whole coverage answer.
#[derive(Clone, Debug, Default)]
pub struct Coverage {
    pub sections: Vec<SectionReport>,
    pub cards: Vec<CardReport>,
    pub faults: Vec<Fault>,
    pub units: usize,
    pub covered: usize,
    pub skipped: usize,
    pub uncovered: usize,
    pub faults_c1: usize,
    pub faults_c2: usize,
    pub faults_c3: usize,
    pub faults_c4: usize,
}

impl Coverage {
    /// The counted faults: C1, C2, C4 and C5. C3 is advisory.
    pub fn counted(&self) -> usize {
        self.faults.iter().filter(|f| !f.advisory).count()
    }

    /// The covered share of the units, in whole percent, counting a skip as resolved: 372 covered
    /// and 6 skipped of 381 units is 99.
    pub fn pct(&self) -> u64 {
        if self.units == 0 {
            return 100;
        }
        (((self.covered + self.skipped) as f64 / self.units as f64) * 100.0).round() as u64
    }
}

/// The coverage of the input's sections.
pub fn report(input: &Input) -> Coverage {
    let mut out = Coverage::default();
    let groups: BTreeMap<String, i64> = input
        .groups
        .iter()
        .flat_map(|g| g.sections.iter().map(move |s| (s.clone(), g.n)))
        .collect();
    let text_of: BTreeMap<&str, &str> = input.sections.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let in_scope = |file: &str| input.group.is_none_or(|wanted| groups.get(file) == Some(&wanted));
    let all_units: Vec<(String, Vec<Unit>)> = input
        .sections
        .iter()
        .filter(|(file, _)| in_scope(file))
        .map(|(file, text)| (file.clone(), units(file, text)))
        .collect();
    let mut faults = Vec::new();
    // C4: a skip reason must be one of the five, and `重复` must name another unit.
    for skip in &input.skips {
        let (Some(_), Some(_)) = (skip.span.start, skip.span.end) else {
            continue;
        };
        if !in_scope(&skip.span.section) || !text_of.contains_key(skip.span.section.as_str()) {
            continue;
        }
        if !REASONS.contains(&skip.reason.as_str()) {
            faults.push(Fault {
                section: skip.span.section.clone(),
                start: skip.span.start.unwrap_or(0),
                end: skip.span.end.unwrap_or(0),
                code: "C4",
                message: format!("skip reason {:?} is not allowed", skip.reason),
                advisory: false,
            });
            continue;
        }
        if skip.reason == "重复" {
            let own = skipped_unit(&all_units, skip);
            let names_another = parse_spans(&skip.names).iter().any(|named| {
                named.start.is_some()
                    && text_of.contains_key(named.section.as_str())
                    && all_units
                        .iter()
                        .find(|(file, _)| *file == named.section)
                        .is_some_and(|(_, units)| units.iter().any(|unit| overlaps(named, unit) && own != Some(unit_id(unit))))
            });
            if !names_another {
                faults.push(Fault {
                    section: skip.span.section.clone(),
                    start: skip.span.start.unwrap_or(0),
                    end: skip.span.end.unwrap_or(0),
                    code: "C4",
                    message: "重复 names no other unit".to_string(),
                    advisory: false,
                });
            }
        }
    }
    for (file, units) in &all_units {
        let group = groups.get(file).copied();
        let mut detail = Vec::new();
        for unit in units {
            let mut covering = BTreeSet::new();
            for source in &input.sources {
                if source.spans.iter().any(|span| overlaps(span, unit)) {
                    covering.insert(source.address.clone());
                }
            }
            let skip = input
                .skips
                .iter()
                .find(|skip| skip.span.section == *file && overlaps(&skip.span, unit))
                .map(|skip| (skip.reason.clone(), skip.names.clone()));
            // P1a: a paragraph every leaf of which another destination owns (a unit, a figure, skipped
            // boilerplate) is that owner's to write; the chapter writer only links it, so it needs no note.
            let owners: Vec<&Owned> = input.owners.iter().filter(|o| o.section == *file && o.start <= unit.end && unit.start <= o.end).collect();
            if covering.is_empty() && !owners.is_empty() && owners.iter().all(|o| !writer_owns(&o.destination)) {
                covering.insert(format!("owner:{}", owners[0].destination));
            }
            let covered_by: Vec<String> = covering.into_iter().collect();
            let unit_report = UnitReport { start: unit.start, end: unit.end, text: unit.text.clone(), covered_by, skip: skip.clone() };
            if unit_report.covered_by.is_empty() && skip.is_none() {
                faults.push(Fault {
                    section: file.clone(),
                    start: unit.start,
                    end: unit.end,
                    code: "C1",
                    message: format!("uncovered {:?}", clip(&unit.text, 30)),
                    advisory: false,
                });
            }
            detail.push(unit_report);
        }
        let covered = detail.iter().filter(|u| !u.covered_by.is_empty()).count();
        let skipped = detail.iter().filter(|u| u.covered_by.is_empty() && u.skip.is_some()).count();
        let uncovered = detail.iter().filter(|u| u.covered_by.is_empty() && u.skip.is_none()).count();
        out.units += detail.len();
        out.covered += covered;
        out.skipped += skipped;
        out.uncovered += uncovered;
        out.sections.push(SectionReport { file: file.clone(), group, units: detail.len(), covered, skipped, uncovered, detail });
    }
    // C6 (P1a): a note may not claim a leaf another destination owns. It links the unit instead of
    // restating it. Only notes are judged: a unit's own Cards claim its lines by design.
    if !input.owners.is_empty() {
        let notes: BTreeSet<&str> = input.cards.iter().filter(|c| c.category == "idea").map(|c| c.address.as_str()).collect();
        for source in input.sources.iter().filter(|s| notes.contains(s.address.as_str())) {
            for span in &source.spans {
                let (Some(a), Some(b)) = (span.start, span.end) else { continue };
                if !in_scope(&span.section) {
                    continue;
                }
                for o in input.owners.iter().filter(|o| o.section == span.section && o.start <= b && a <= o.end && !writer_owns(&o.destination) && o.destination != "boilerplate_skip") {
                    // A line split between the writer and a unit is the writer's to cite: `src` names lines.
                    let shared = o.split && input.owners.iter().any(|w| w.split && w.section == o.section && w.start <= o.end && o.start <= w.end && writer_owns(&w.destination));
                    if shared {
                        continue;
                    }
                    faults.push(Fault {
                        section: span.section.clone(),
                        start: o.start,
                        end: o.end,
                        code: "C6",
                        message: format!("{} claims leaf {} that belongs to {}: link it, do not restate it", source.address, o.leaf, o.destination),
                        advisory: false,
                    });
                }
            }
        }
    }
    // C2: a span that names only a file covers nothing. Every such span is one fault, so the count
    // is the run's file-only span count, as the PRD measures it.
    let anchors: BTreeSet<&str> = input.cards.iter().filter(|c| c.category == "anchor").map(|c| c.address.as_str()).collect();
    for source in &input.sources {
        // An anchor heads its group: a line range on it would cover units no note covers.
        if anchors.contains(source.address.as_str()) {
            continue;
        }
        for span in &source.spans {
            if span.start.is_some() || !text_of.contains_key(span.section.as_str()) {
                continue;
            }
            // A file token beside a line range of the same section adds nothing to fix.
            if source.spans.iter().any(|other| other.section == span.section && other.start.is_some()) {
                continue;
            }
            faults.push(Fault {
                section: span.section.clone(),
                start: 0,
                end: 0,
                code: "C2",
                message: format!("file-only {}", source.address),
                advisory: false,
            });
        }
    }
    let order: BTreeMap<&str, usize> = input.sections.iter().enumerate().map(|(i, (name, _))| (name.as_str(), i)).collect();
    let (cards, mut advisories) = card_reports(input, &text_of);
    faults.append(&mut advisories);
    faults.sort_by(|a, b| {
        let section = |f: &Fault| order.get(f.section.as_str()).copied().unwrap_or(usize::MAX);
        section(a)
            .cmp(&section(b))
            .then(a.start.cmp(&b.start))
            .then(a.code.cmp(b.code))
            .then(a.section.cmp(&b.section))
            .then(a.message.cmp(&b.message))
    });
    // C5: a history run writes reading notes only, so a drafted Card of another kind goes back to
    // its writer here, before the group finish refuses it.
    if input.notes_only {
        for card in input.cards.iter().filter(|c| c.address.starts_with("draft#") && ["model", "event", "finding"].contains(&c.category.as_str())) {
            faults.push(Fault {
                section: card.address.clone(),
                start: 0,
                end: 0,
                code: "C5",
                message: format!("本书只写文献笔记：去掉 type 字段，把这张 {} 卡写成普通笔记", card.category),
                advisory: false,
            });
        }
    }
    out.faults_c1 = faults.iter().filter(|f| f.code == "C1").count();
    out.faults_c2 = faults.iter().filter(|f| f.code == "C2").count();
    out.faults_c3 = faults.iter().filter(|f| f.code == "C3").count();
    out.faults_c4 = faults.iter().filter(|f| f.code == "C4").count();
    out.faults = faults;
    out.cards = cards;
    out
}

/// The audit's coverage finding (#188): one prepared run's counts, its uncovered units and its C3
/// numbers, ready to be listed in `audit.json` and `audit.md`. `null` when the folder is no
/// prepared staging folder; `{status:"unavailable", reason}` when it is one but cannot be read.
///
/// The audit writes its own `audit-cards.json` first, so the numbers are checked against the
/// Cards this audit just read. An uncovered unit and a number that no source line states are
/// findings, not faults: no count here fails the audit or the run.
pub fn audit_findings(staging: &Path) -> Value {
    if !staging.join("manifest.json").is_file() {
        return Value::Null;
    }
    let run = match read_run(staging, None) {
        Ok(run) => run,
        Err(error) => {
            let reason: String = format!("{error:#}").chars().take(400).collect();
            return json!({"status": "unavailable", "reason": reason});
        }
    };
    let coverage = report(&run.input);
    let line = |start: usize, end: usize| if end > start { format!("{start}-{end}") } else { start.to_string() };
    let mut uncovered = Vec::new();
    for section in &coverage.sections {
        for unit in &section.detail {
            if unit.covered_by.is_empty() && unit.skip.is_none() {
                uncovered.push(json!({
                    "section": section.file,
                    "line": line(unit.start, unit.end),
                    "text": clip(&unit.text, 60),
                }));
            }
        }
    }
    let c3: Vec<Value> = coverage
        .cards
        .iter()
        .flat_map(|card| {
            card.missing
                .iter()
                .map(move |number| json!({"address": card.address, "number": number}))
        })
        .collect();
    json!({
        "status": "complete",
        "book": run.book,
        "units": coverage.units,
        "covered": coverage.covered,
        "skipped": coverage.skipped,
        "uncovered": coverage.uncovered,
        "pct": coverage.pct(),
        "faults": {
            "c1": coverage.faults_c1, "c2": coverage.faults_c2,
            "c3": coverage.faults_c3, "c4": coverage.faults_c4,
            "counted": coverage.counted(),
        },
        "uncovered_units": uncovered,
        "c3": c3,
        "card_source": {"path": run.snapshot_path, "cards": run.snapshot_cards},
    })
}

/// Whether a span covers a unit: a line range covers each unit it overlaps.
fn overlaps(span: &Span, unit: &Unit) -> bool {
    match (span.start, span.end) {
        (Some(start), Some(end)) => span.section == unit.section && start <= unit.end && end >= unit.start,
        _ => false,
    }
}

/// A unit's identity, for comparing a `重复` skip with the unit it names.
fn unit_id(unit: &Unit) -> (String, usize, usize) {
    (unit.section.clone(), unit.start, unit.end)
}

/// The unit one skip names, when it overlaps one.
fn skipped_unit(all: &[(String, Vec<Unit>)], skip: &Skip) -> Option<(String, usize, usize)> {
    let (_, units) = all.iter().find(|(file, _)| *file == skip.span.section)?;
    units.iter().find(|unit| overlaps(&skip.span, unit)).map(unit_id)
}

/// The first `max` characters of a text, white space folded, with `…` when it is longer.
pub fn clip(text: &str, max: usize) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if folded.chars().count() > max {
        format!("{}…", folded.chars().take(max).collect::<String>())
    } else {
        folded
    }
}

/// The C3 and span facts of every Literature note, Finding and Event.
fn card_reports(input: &Input, text_of: &BTreeMap<&str, &str>) -> (Vec<CardReport>, Vec<Fault>) {
    let groups: BTreeMap<String, i64> = input.groups.iter().flat_map(|g| g.sections.iter().map(move |s| (s.clone(), g.n))).collect();
    let in_scope = |file: &str| input.group.is_none_or(|wanted| groups.get(file) == Some(&wanted));
    let sections: BTreeMap<&str, Vec<&str>> = text_of
        .iter()
        .map(|(name, text)| (*name, text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect()))
        .collect();
    let mut out = Vec::new();
    for card in &input.cards {
        let category = card.category.as_str();
        if !matches!(category, "idea" | "anchor" | "event" | "finding") {
            continue;
        }
        let spans: Vec<Span> = input.sources.iter().filter(|s| s.address == card.address).flat_map(|s| s.spans.clone()).collect();
        if spans.is_empty() {
            continue;
        }
        if !spans.iter().any(|span| in_scope(&span.section)) {
            continue;
        }
        let ranged: Vec<&Span> = spans.iter().filter(|span| span.start.is_some() && in_scope(&span.section)).collect();
        let mut text = String::new();
        for span in &ranged {
            let Some(lines) = sections.get(span.section.as_str()) else {
                continue;
            };
            let start = span.start.unwrap_or(1).max(1);
            let end = span.end.unwrap_or(start).min(lines.len());
            for line in lines.iter().take(end).skip(start - 1) {
                text.push_str(line);
                text.push('\n');
            }
        }
        let numbers = numbers_in(&card.body);
        let missing: Vec<String> = if ranged.is_empty() {
            Vec::new()
        } else {
            numbers.iter().filter(|n| !contains_number(&text, n)).cloned().collect()
        };
        out.push(CardReport {
            address: card.address.clone(),
            category: category.to_string(),
            spans: spans.iter().map(|span| match (span.start, span.end) {
                (Some(start), Some(end)) if end > start => format!("{}:{start}-{end}", span.section),
                (Some(start), _) => format!("{}:{start}", span.section),
                _ => span.section.clone(),
            }).collect(),
            numbers,
            missing,
        });
    }
    let faults: Vec<Fault> = out
        .iter()
        .flat_map(|card| {
            card.missing.iter().map(move |number| Fault {
                section: card.address.clone(),
                start: 0,
                end: 0,
                code: "C3",
                message: format!("number {:?}", number),
                advisory: true,
            })
        })
        .collect();
    out.sort_by(|a, b| a.address.cmp(&b.address));
    (out, faults)
}


static FENCED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```").unwrap());
static DISPLAY_MATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\$\$.*?\$\$").unwrap());
static INLINE_MATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$[^$\n]+\$").unwrap());
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:<|\(|href="|src=")https?://[^\s)>"\]]+"#).unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9０-９]+(?:\.[0-9０-９]+)?").unwrap());
/// A section mark (§52, the source line of a note) points at a section; it states no quantity.
static SECTION_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"§\s?[0-9A-Za-z.]+").unwrap());
/// An artifact reference (`artifact:<sha256>`) is an address, not a statement.
static ARTIFACT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"artifact:[0-9a-fA-F]+").unwrap());
/// A scholar locator (`scholar:<file id>`), likewise.
static SCHOLAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"scholar:[0-9]+").unwrap());
/// A Markdown link target keeps its visible text only.
static LINK_TARGET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\([^)]*\)").unwrap());
/// A Link keeps its label only (`[[address|label]]` is `label`, `[[address]]` is empty).
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]]*\]\]").unwrap());

/// The numbers a text states outside formulas: integers, decimals, percentages and years.
///
/// Formula spans (`$…$`, `$$…$$`), code fences and URLs are not statements of the prose, so a
/// number inside one is not collected. Full-width digits are read as digits, and a thousands
/// separator between digits is dropped.
pub fn numbers_in(text: &str) -> Vec<String> {
    let mut body = text.to_string();
    for pattern in [&*FENCED, &*DISPLAY_MATH, &*INLINE_MATH, &*URL, &*ARTIFACT, &*SCHOLAR, &*LINK_TARGET, &*LINK, &*SECTION_MARK] {
        body = pattern.replace_all(&body, " ").to_string();
    }
    let body = fold_digits(&body);
    let mut out: Vec<String> = Vec::new();
    for found in NUMBER.find_iter(&body) {
        let token = found.as_str();
        // A leading list ordinal (`1.`, `2、`, `3）`) numbers a list; it states no quantity.
        if is_list_ordinal(&body, found.start(), found.end()) {
            continue;
        }
        if !out.iter().any(|seen| seen == token) {
            out.push(token.to_string());
        }
    }
    out
}

/// Whether a number is a list ordinal: nothing but white space before it on its line, and a list
/// mark right after it.
fn is_list_ordinal(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].rsplit('\n').next().unwrap_or_default();
    let after = text[end..].chars().next();
    before.trim().is_empty() && matches!(after, Some('.' | '．' | '、' | ')' | '）'))
}

/// Full-width digits to ASCII digits.
fn fold_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            other => other,
        })
        .collect()
}

/// One number's normalized form: digits, one decimal point, and no thousands separator.
fn normalized(number: &str) -> String {
    number.replace([',', '，'], "")
}

/// Whether a text states a number: the token as a whole number, never a stretch of a longer one.
pub fn contains_number(text: &str, number: &str) -> bool {
    let number = normalized(&fold_digits(number));
    let haystack = comma_folded(&fold_digits(text));
    let needle: Vec<char> = number.chars().collect();
    if needle.is_empty() {
        return false;
    }
    let hay: Vec<char> = haystack.chars().collect();
    let mut at = 0;
    while at + needle.len() <= hay.len() {
        let window = &hay[at..at + needle.len()];
        let before_ok = at == 0 || !hay[at - 1].is_ascii_digit() && hay[at - 1] != '.';
        let end = at + needle.len();
        let after_ok = end == hay.len() || !hay[end].is_ascii_digit() && hay[end] != '.';
        if window == needle.as_slice() && before_ok && after_ok {
            return true;
        }
        at += 1;
    }
    false
}

/// A thousands separator between two digits is dropped, so `1,200` states `1200`. A comma is a
/// separator only before exactly three digits (`1,200`), so `2，3` stays two numbers.
fn comma_folded(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if matches!(c, ',' | '，') && i > 0 && chars[i - 1].is_ascii_digit() {
            let count = chars[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if count == 3 {
                continue;
            }
        }
        out.push(*c);
    }
    out
}

/// One prepared run as the coverage command reads it: the manifest's groups and the files the
/// report is built from. The card cycle (#187) reads the same way, so a plan can tell a job what
/// the run's own coverage measurement says.
pub struct Run {
    pub book: String,
    pub input: Input,
    /// The Card snapshot the numbers are read from, and how many Cards it holds.
    pub snapshot_path: String,
    pub snapshot_cards: usize,
}

/// The manifest's groups of a staging folder.
pub fn staging_groups(staging: &Path) -> Result<Vec<Group>> {
    let manifest_path = staging.join("manifest.json");
    if !manifest_path.is_file() {
        bail!("{} holds no manifest.json: coverage reads a prepared staging folder", staging.display());
    }
    let manifest = util::read_json(&manifest_path)?;
    let groups = read_groups(&manifest)?;
    if groups.is_empty() {
        bail!("manifest.json names no group");
    }
    Ok(groups)
}

/// Batch cache shared across `group_finish` units for immutable run artifacts (`manifest.json`,
/// `math/index.json` ownership, `audit-cards.json`, and staged `sections/*.md` texts). Per-group
/// sources, skips, and drafts remain freshly read and overlaid per group.
#[derive(Default)]
pub struct GroupFinishCache {
    base: Option<CachedBase>,
    sections: std::collections::HashMap<String, String>,
}

struct CachedBase {
    book: String,
    groups: Vec<Group>,
    notes_only: bool,
    owners: Vec<Owned>,
}

impl GroupFinishCache {
    fn base(&mut self, staging: &Path) -> Result<&CachedBase> {
        if self.base.is_none() {
            let manifest_path = staging.join("manifest.json");
            if !manifest_path.is_file() {
                bail!("{} holds no manifest.json: coverage reads a prepared staging folder", staging.display());
            }
            let manifest = util::read_json(&manifest_path)?;
            let book = ps::s(manifest.get("citation_key").unwrap_or(&Value::Null));
            let groups = read_groups(&manifest)?;
            if groups.is_empty() {
                bail!("manifest.json names no group");
            }
            let notes_only = manifest["run_contract"]["variant"] == "history";
            let owners = read_owners(staging)?;
            self.base = Some(CachedBase { book, groups, notes_only, owners });
        }
        Ok(self.base.as_ref().expect("cached base initialized"))
    }

    fn sections_for(&mut self, staging: &Path, groups: &[Group], group: Option<i64>) -> Result<Vec<(String, String)>> {
        let mut out = Vec::new();
        for g in groups.iter().filter(|g| group.is_none_or(|wanted| g.n == wanted)) {
            for name in &g.sections {
                if out.iter().any(|(seen, _): &(String, String)| seen == name) {
                    continue;
                }
                if !self.sections.contains_key(name) {
                    let path = staging.join("sections").join(name);
                    let text = util::read_text(&path).with_context(|| format!("missing staged section {}", path.display()))?;
                    self.sections.insert(name.clone(), text);
                }
                out.push((name.clone(), self.sections[name].clone()));
            }
        }
        Ok(out)
    }

    fn read_run(&mut self, staging: &Path, group: Option<i64>) -> Result<Run> {
        let (book, groups, notes_only, owners) = {
            let base = self.base(staging)?;
            (
                base.book.clone(),
                base.groups.clone(),
                base.notes_only,
                base.owners.clone(),
            )
        };
        let sections = self.sections_for(staging, &groups, group)?;
        let sources = read_sources(staging, &groups, group, &book)?;
        let skips = read_skips(staging, &groups, group)?;
        let snapshot = read_snapshot(staging)?;
        let snapshot_path = snapshot.path;
        let snapshot_cards = snapshot.cards.len();
        Ok(Run {
            book,
            input: Input { groups, sections, sources, skips, cards: snapshot.cards, group, notes_only, owners },
            snapshot_path,
            snapshot_cards,
        })
    }
}

/// The staged sections, source logs, recorded skips and Cards of one prepared run.
pub fn read_run(staging: &Path, group: Option<i64>) -> Result<Run> {
    GroupFinishCache::default().read_run(staging, group)
}

/// The source ownership a mathematics run's settled index records (P1a): every leaf that owes a
/// claim, with its primary destination. No index, no ownership: the old rule.
fn read_owners(staging: &Path) -> Result<Vec<Owned>> {
    let file = staging.join("math").join("index.json");
    if !file.is_file() {
        return Ok(Vec::new());
    }
    let index = util::read_json(&file)?;
    Ok(ps::ps_items(&index["projection"]["leaves"])
        .iter()
        .filter(|l| ps::field(l, "obligation") == "write" && l["destination"].is_string())
        .map(|l| Owned {
            section: ps::field(l, "section"),
            start: l["line"].as_u64().unwrap_or(0) as usize,
            end: l["end"].as_u64().unwrap_or(0) as usize,
            destination: ps::field(l, "destination"),
            leaf: ps::field(l, "id"),
            split: l["col"].is_number(),
        })
        .collect())
}

/// `zt-digest coverage`: the command line.
pub fn cli(argv: &[String]) -> Result<i32> {
    let params = ["Out", "Group", "Draft"];
    let a = Args::parse(&util::bind_positional(argv, &params)?, &params, &["Step"])?;
    let out = a.required("Out")?;
    let staging = PathBuf::from(&out);
    let group = if a.has("Group") { Some(a.int_or("Group", 0)?) } else { None };
    let mut run = read_run(&staging, group)?;
    if let Some(wanted) = group
        && !run.input.groups.iter().any(|g| g.n == wanted)
    {
        bail!("-Group {wanted} names no group of this run");
    }
    let mut draft_record = Value::Null;
    if a.has("Draft") {
        let path = a.required("Draft")?;
        let draft = util::read_json(&path)?;
        let part = read_draft(&path, &draft)?;
        draft_record = part.record.clone();
        take_draft(&mut run.input, part);
    }
    finish(&run, &staging, group, &draft_record, a.flag("Step"))
}

/// The blocking coverage lines of one card job's draft over the job's groups: the job's single
/// SELF-CHECK reads these beside its Card check. C3 is advice the job already has in its task file.
pub fn draft_faults(staging: &Path, groups: &[i64], path: &str, draft: &Value) -> Result<Vec<String>> {
    draft_faults_with_cache(staging, groups, path, draft, &mut GroupFinishCache::default())
}

/// Same as [`draft_faults`], reusing immutable staging artifacts cached across groups in one batch
/// while rebuilding fresh per-group sources, skips, `Input`, and draft overlays.
pub fn draft_faults_with_cache(
    staging: &Path,
    groups: &[i64],
    path: &str,
    draft: &Value,
    cache: &mut GroupFinishCache,
) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for &group in groups {
        let mut run = cache.read_run(staging, Some(group))?;
        take_draft(&mut run.input, read_draft(path, draft)?);
        lines.extend(report(&run.input).faults.iter().filter(|fault| !fault.advisory).map(Fault::line));
    }
    Ok(lines)
}

fn finish(run: &Run, staging: &Path, group: Option<i64>, draft: &Value, step: bool) -> Result<i32> {
    let input = &run.input;
    let book = run.book.as_str();
    let snapshot_path = run.snapshot_path.as_str();
    let snapshot_cards = run.snapshot_cards;
    let coverage = report(input);
    if step {
        let detail = staging.join("coverage.json");
        let record = coverage_json(&coverage, staging, group, book, snapshot_path, snapshot_cards, draft);
        util::write_atomic(&detail, &format!("{}\n", serde_json::to_string_pretty(&record)?))?;
        util::print_line(&util::compact(&step_line(&coverage, &detail)))?;
        return Ok(0);
    }
    let mut lines: Vec<String> = coverage.faults.iter().map(Fault::line).collect();
    lines.push(format!("faults: {}", coverage.counted()));
    util::print_lines(&lines)?;
    Ok(if coverage.counted() == 0 { 0 } else { 1 })
}

/// The `-Step` line: at most 400 characters, whatever the project path is.
fn step_line(coverage: &Coverage, detail: &Path) -> Value {
    json!({
        "ok": true,
        "units": coverage.units,
        "covered": coverage.covered,
        "skipped": coverage.skipped,
        "uncovered": coverage.uncovered,
        "pct": coverage.pct(),
        "detail": detail.display().to_string(),
    })
}

/// `coverage.json`: the per-section and per-Card facts of the run.
fn coverage_json(coverage: &Coverage, staging: &Path, group: Option<i64>, book: &str, snapshot_path: &str, snapshot_cards: usize, draft: &Value) -> Value {
    let sections: Vec<Value> = coverage
        .sections
        .iter()
        .map(|section| {
            json!({
                "file": section.file,
                "group": section.group,
                "units": section.units,
                "covered": section.covered,
                "skipped": section.skipped,
                "uncovered": section.uncovered,
                "spans": section.detail.iter().map(|unit| json!({
                    "line": if unit.end > unit.start { format!("{}-{}", unit.start, unit.end) } else { unit.start.to_string() },
                    "text": clip(&unit.text, 60),
                    "covered_by": unit.covered_by,
                    "skip": unit.skip.as_ref().map(|(reason, names)| json!({"reason": reason, "names": names})),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let cards: Vec<Value> = coverage
        .cards
        .iter()
        .map(|card| json!({"address": card.address, "category": card.category, "spans": card.spans, "numbers": card.numbers, "c3": card.missing}))
        .collect();
    json!({
        "schema_version": 1,
        "out": staging.display().to_string(),
        "book": book,
        "group": group,
        "units": coverage.units,
        "covered": coverage.covered,
        "skipped": coverage.skipped,
        "uncovered": coverage.uncovered,
        "pct": coverage.pct(),
        "faults": {"c1": coverage.faults_c1, "c2": coverage.faults_c2, "c3": coverage.faults_c3, "c4": coverage.faults_c4, "counted": coverage.counted()},
        "sections": sections,
        "cards": cards,
        "card_source": {"path": snapshot_path, "cards": snapshot_cards},
        "draft": draft,
    })
}

/// The manifest's groups.
fn read_groups(manifest: &Value) -> Result<Vec<Group>> {
    let mut out = Vec::new();
    for group in ps::ps_items(&manifest["groups"]) {
        let n = ps::int(&group["n"])?;
        let sections: Vec<String> = ps::list(&group["sections"]).into_iter().map(ps::s).collect();
        out.push(Group { n, id: ps::field(&group, "id"), sections, anchor: ps::field(&group, "anchor") });
    }
    Ok(out)
}

/// The run's source logs and Model plans, as one source per address.
fn read_sources(staging: &Path, groups: &[Group], group: Option<i64>, book: &str) -> Result<Vec<Source>> {
    let mut out: Vec<Source> = Vec::new();
    let mut add = |address: String, raw: &str| {
        let spans = parse_spans(raw);
        if spans.is_empty() {
            return;
        }
        match out.iter_mut().find(|source| source.address == address) {
            Some(source) => source.spans.extend(spans),
            None => out.push(Source { address, spans }),
        }
    };
    for g in groups.iter().filter(|g| group.is_none_or(|wanted| g.n == wanted)) {
        let log = staging.join(format!("src-{}.txt", g.id));
        if log.is_file() {
            for line in util::read_text(&log)?.lines() {
                if let Some((address, src)) = line.split_once('\t') {
                    add(address.trim().to_string(), src.trim());
                }
            }
        }
        for (prefix, plan_name) in [("events", "events"), ("findings", "findings")] {
            let log = staging.join(format!("{prefix}-src-{}.txt", g.id));
            if !log.is_file() {
                continue;
            }
            let plan = read_layer_plan(staging, plan_name, &g.id)?;
            for line in util::read_text(&log)?.lines() {
                let Some((address, candidate)) = line.split_once('\t') else {
                    continue;
                };
                let Some(src) = plan.get(candidate.trim()) else {
                    continue;
                };
                add(address.trim().to_string(), src);
            }
        }
    }
    // Every Model plan of the run: each part names its own source lines.
    let models = staging.join("models");
    if models.is_dir() {
        for plan in model_plans(&models)? {
            let model = ps::field(&plan, "model");
            for part in ps::list(&plan["parts"]) {
                let id = ps::field(part, "id");
                let src: Vec<String> = ps::list(&part["src"]).into_iter().map(ps::s).collect();
                let address = format!("{model}#{id}");
                for raw in src {
                    add(address.clone(), &raw);
                }
            }
        }
    }
    let _ = book;
    Ok(out)
}

/// One layer's candidate id to source line map: `events/plan.json`'s `candidates` or the group's
/// `events-list-gNN.json`. A missing plan leaves the layer's spans unknown.
fn read_layer_plan(staging: &Path, layer: &str, id: &str) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let plan_path = staging.join(layer).join("plan.json");
    if plan_path.is_file() {
        let plan = util::read_json(&plan_path)?;
        if let Some(candidates) = plan["candidates"].as_object() {
            for list in candidates.values() {
                for candidate in ps::ps_items(list) {
                    let key = ps::field(&candidate, "id");
                    if key.is_empty() {
                        continue;
                    }
                    out.insert(key, ps::field(&candidate, "src"));
                }
            }
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }
    let list_path = staging.join(format!("{layer}-list-{id}.json"));
    if list_path.is_file() {
        let list = util::read_json(&list_path)?;
        for candidate in ps::ps_items(&list["candidates"]) {
            let key = ps::field(&candidate, "id");
            if key.is_empty() {
                continue;
            }
            out.insert(key, ps::field(&candidate, "src"));
        }
    }
    Ok(out)
}

/// Every `plan.json` below the Models folder that carries parts.
fn model_plans(dir: &Path) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|name| name == "plan.json") {
                let Ok(value) = util::read_json(&path) else {
                    continue;
                };
                if value["parts"].is_array() && !ps::field(&value, "model").is_empty() {
                    out.push(value);
                }
            }
        }
    }
    out.sort_by_key(|plan| ps::field(plan, "model"));
    Ok(out)
}

/// The skips the card layer recorded, one file per group.
fn read_skips(staging: &Path, groups: &[Group], group: Option<i64>) -> Result<Vec<Skip>> {
    let mut out = Vec::new();
    for g in groups.iter().filter(|g| group.is_none_or(|wanted| g.n == wanted)) {
        let path = staging.join(format!("coverage-skips-{}.json", g.id));
        if !path.is_file() {
            continue;
        }
        let value = util::read_json(&path)?;
        let list = if value.is_array() { ps::ps_items(&value) } else { ps::ps_items(&value["skips"]) };
        for entry in list {
            if let Some(skip) = parse_skip(&entry) {
                out.push(skip);
            }
        }
    }
    Ok(out)
}

fn parse_skip(entry: &Value) -> Option<Skip> {
    let raw = ["src", "span", "unit"]
        .iter()
        .map(|key| ps::field(entry, key))
        .find(|value| !value.is_empty())?;
    let span = parse_spans(&raw).into_iter().next()?;
    let names = ["names", "other", "duplicate_of"].iter().map(|key| ps::field(entry, key)).find(|value| !value.is_empty()).unwrap_or_default();
    Some(Skip { span, reason: ps::field(entry, "reason"), names })
}

/// The run's Card snapshot: the audit's whole-book dump when it exists, else the cards layer's.
#[derive(Clone, Debug, Default)]
struct Snapshot {
    path: String,
    cards: Vec<CardRecord>,
}

fn read_snapshot(staging: &Path) -> Result<Snapshot> {
    let candidates = [staging.join("audit-cards.json"), staging.join("cards/after/audit-cards.json"), staging.join("cards/before/audit-cards.json")];
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let value = util::read_json(&path)?;
        let mut cards = Vec::new();
        for card in ps::ps_items(&value) {
            let address = ps::field(&card, "address");
            if address.is_empty() {
                continue;
            }
            let mut category = ps::field(&card, "category");
            if category.is_empty() {
                category = ps::field(&card, "type");
            }
            cards.push(CardRecord { address, category, body: ps::field(&card, "body") });
        }
        if !cards.is_empty() {
            return Ok(Snapshot { path: path.display().to_string(), cards });
        }
    }
    Ok(Snapshot::default())
}

/// What a group or review draft says about coverage.
struct DraftPart {
    /// The Cards it adds, each named `draft#n`.
    cards: Vec<CardRecord>,
    /// The spans of those Cards.
    sources: Vec<Source>,
    /// The spans it corrects on Cards that exist: each replaces that Card's logged record.
    spans: Vec<Source>,
    skips: Vec<Skip>,
    record: Value,
}

/// Lays a draft over the run's input. A run read for one group takes only that group's part: a
/// job of several groups has one draft.
fn take_draft(input: &mut Input, part: DraftPart) {
    let own: Option<BTreeSet<String>> = input.group.map(|_| input.sections.iter().map(|(name, _)| name.clone()).collect());
    let keeps = |span: &Span| own.as_ref().is_none_or(|own| own.contains(&span.section));
    let foreign: BTreeSet<&str> = part.sources.iter().filter(|s| !s.spans.is_empty() && !s.spans.iter().any(keeps)).map(|s| s.address.as_str()).collect();
    let corrected: BTreeSet<&str> = part.spans.iter().map(|s| s.address.as_str()).collect();
    input.sources.retain(|s| !corrected.contains(s.address.as_str()));
    input.cards.extend(part.cards.iter().filter(|c| !foreign.contains(c.address.as_str())).cloned());
    input.sources.extend(part.sources.iter().filter(|s| !foreign.contains(s.address.as_str())).cloned());
    input.sources.extend(part.spans.iter().cloned());
    input.skips.extend(part.skips.into_iter().filter(|s| keeps(&s.span)));
}

/// A group or review draft: the Cards it adds, their spans, the spans it corrects and the skips it
/// proposes.
fn read_draft(path: &str, draft: &Value) -> Result<DraftPart> {
    let mut cards = Vec::new();
    let mut sources = Vec::new();
    let mut skips = Vec::new();
    let mut index = 0usize;
    let calls = ps::ps_items(&draft["calls"]);
    for call in &calls {
        let tool = ps::field(call, "tool");
        if !tool.starts_with("create_") {
            continue;
        }
        let arguments = &call["arguments"];
        let body = ps::field(arguments, "body");
        if body.trim().is_empty() {
            continue;
        }
        index += 1;
        let address = format!("draft#{index}");
        let category = match ps::field(arguments, "type").as_str() {
            "" => "idea".to_string(),
            other => other.to_string(),
        };
        cards.push(CardRecord { address: address.clone(), category, body });
        let src = ps::field(arguments, "src");
        if !src.is_empty() {
            sources.push(Source { address: address.clone(), spans: parse_spans(&src) });
        }
    }
    for add in ps::ps_items(&draft["adds"]) {
        let body = ps::field(&add, "body");
        if body.trim().is_empty() {
            continue;
        }
        index += 1;
        let address = format!("draft#{index}");
        let category = match ps::field(&add, "category").as_str() {
            "" => "idea".to_string(),
            other => other.to_string(),
        };
        cards.push(CardRecord { address: address.clone(), category, body });
        let raw = ["span", "src", "unit"].iter().map(|key| ps::field(&add, key)).find(|value| !value.is_empty()).unwrap_or_default();
        if !raw.is_empty() {
            sources.push(Source { address: address.clone(), spans: parse_spans(&raw) });
        }
    }
    for entry in ps::ps_items(&draft["skips"]) {
        if let Some(skip) = parse_skip(&entry) {
            skips.push(skip);
        }
    }
    let mut spans = Vec::new();
    for entry in ps::ps_items(&draft["cards"]) {
        let (address, raw) = (ps::field(&entry, "address"), ps::field(&entry, "span"));
        if !address.is_empty() && !raw.trim().is_empty() {
            spans.push(Source { address, spans: parse_spans(&raw) });
        }
    }
    let record = json!({"path": path, "cards": cards.len(), "skips": skips.len()});
    Ok(DraftPart { cards, sources, spans, skips, record })
}
#[cfg(test)]
mod tests {
    use super::*;

    fn lines(names: &[(&str, usize, usize)]) -> Vec<(String, usize, usize)> {
        names.iter().map(|(s, a, b)| (s.to_string(), *a, *b)).collect()
    }

    fn spans(units: &[Unit]) -> Vec<(String, usize, usize)> {
        lines(&units.iter().map(|u| (u.section.as_str(), u.start, u.end)).collect::<Vec<_>>())
    }

    fn parsed(raw: &str) -> Vec<(String, Option<usize>, Option<usize>)> {
        parse_spans(raw).into_iter().map(|s| (s.section, s.start, s.end)).collect()
    }

    #[test]
    fn a_heading_a_figure_and_a_short_block_are_not_units() {
        let text = [
            "# I. 一个标题行",                // 1 heading
            "",
            "这是第一段正文，足够二十个字以上，因此是一个段落单元。", // 3 unit
            "",
            "![图 1](artifact:abc)",
            "",
            "短块",                            // 7 too short
        ]
        .join("\n");
        let names = spans(&units("s01.md", &text));
        assert_eq!(names, lines(&[("s01.md", 3, 3)]));
        assert_eq!(units("s01.md", &text)[0].text, "这是第一段正文，足够二十个字以上，因此是一个段落单元。");
    }

    #[test]
    fn a_paragraph_of_several_lines_is_one_unit_and_keeps_its_lines() {
        let text = ["第一行开头，后面还有", "第二行的内容，合起来够二十个字。", "", "另一段也够二十个字以上的长度，单独算一个单元。"].join("\n");
        assert_eq!(spans(&units("s02.md", &text)), lines(&[("s02.md", 1, 2), ("s02.md", 4, 4)]));
    }

    #[test]
    fn a_display_formula_belongs_to_the_paragraph_before_it() {
        let text = ["这一段说明公式的含义，长度已经超过二十个字。", "", "$$", "a = b + c", "$$", "", "下一段也超过二十个字的长度，另算一个单元。"].join("\n");
        assert_eq!(spans(&units("s03.md", &text)), lines(&[("s03.md", 1, 5), ("s03.md", 7, 7)]));
    }

    #[test]
    fn a_table_is_one_unit() {
        let text = ["| 国家 | 数值 |", "| --- | --- |", "| 甲 | 12 |", "", "表后的说明文字也超过二十个字，单独算一个单元。"].join("\n");
        let units = units("s04.md", &text);
        assert_eq!(spans(&units), lines(&[("s04.md", 1, 3), ("s04.md", 5, 5)]));
        assert!(units[0].text.starts_with("| 国家 |"));
    }

    #[test]
    fn a_log_span_names_its_section_and_its_lines() {
        assert_eq!(
            parsed("sections/s05.md:120-160,171-175"),
            vec![("s05.md".into(), Some(120), Some(160)), ("s05.md".into(), Some(171), Some(175))]
        );
        // A single line, and a comma that starts the next path.
        assert_eq!(
            parsed("sections/s03.md:42, sections/s04.md:7"),
            vec![("s03.md".into(), Some(42), Some(42)), ("s04.md".into(), Some(7), Some(7))]
        );
    }

    #[test]
    fn an_absolute_or_prefixed_path_names_the_same_section() {
        assert_eq!(parsed(r"\\?\D:\zt-digest\b\sections\s01.md"), vec![("s01.md".into(), None, None)]);
        assert_eq!(parsed(r"C:\work\sections\s02.md:5-7"), vec![("s02.md".into(), Some(5), Some(7))]);
        // The run's own log shape: the sections, then the writer's note.
        assert_eq!(
            parsed(r"\\?\D:\b\sections\s03.md; \\?\D:\b\sections\s04.md; sections/s03.md:11-13,38-40"),
            vec![
                ("s03.md".into(), None, None),
                ("s04.md".into(), None, None),
                ("s03.md".into(), Some(11), Some(13)),
                ("s03.md".into(), Some(38), Some(40)),
            ]
        );
    }

    /// Ten short paragraphs, one per line, so a span's overlap is easy to read.
    fn section(name: &str, paragraphs: &[&str]) -> (String, String) {
        let mut text = String::new();
        for paragraph in paragraphs {
            text.push_str(paragraph);
            text.push_str("\n\n");
        }
        (name.to_string(), text)
    }

    fn group(n: i64, sections: &[&str]) -> Group {
        Group { n, id: format!("g{n:02}"), sections: sections.iter().map(|s| s.to_string()).collect(), anchor: format!("K/{n}") }
    }

    fn source(address: &str, raw: &str) -> Source {
        Source { address: address.to_string(), spans: parse_spans(raw) }
    }

    /// One section of ten two-line units: paragraph `i` is at line `2i+1`.
    fn ten_paragraphs() -> (String, String) {
        let paragraphs: Vec<String> = (1..=10).map(|i| format!("第 {i} 段的正文内容，长度超过二十个字，是一个段落单元。")).collect();
        let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
        section("s01.md", &refs)
    }

    fn setup() -> Input {
        let (name, text) = ten_paragraphs();
        Input { groups: vec![group(1, &["s01.md"])], sections: vec![(name, text)], ..Default::default() }
    }

    #[test]
    fn a_notes_only_run_counts_a_drafted_model_event_or_finding_as_c5() {
        let mut input = setup();
        input.cards = ["idea", "model", "event", "finding"]
            .iter()
            .enumerate()
            .map(|(i, kind)| CardRecord { address: format!("draft#{}", i + 1), category: kind.to_string(), body: "正文".into() })
            .collect();
        input.cards.push(CardRecord { address: "K/1|a".into(), category: "model".into(), body: "旧卡".into() });
        assert!(report(&input).faults.iter().all(|f| f.code != "C5"), "an ordinary run writes these kinds");
        input.notes_only = true;
        let coverage = report(&input);
        let c5: Vec<String> = coverage.faults.iter().filter(|f| f.code == "C5").map(Fault::line).collect();
        assert_eq!(c5.len(), 3, "{c5:?}");
        assert!(c5[0].starts_with("draft#2 C5 ") && c5[0].contains("model"), "{}", c5[0]);
        assert!(coverage.faults.iter().filter(|f| f.code == "C5").all(|f| !f.advisory));
    }

    #[test]
    fn a_unit_is_covered_by_each_span_it_overlaps_and_uncovered_ones_are_c1() {
        let mut input = setup();
        input.sources = vec![source("K/1|a", "sections/s01.md:1-4"), source("K/1|b", "sections/s01.md:3-5")];
        let coverage = report(&input);
        assert_eq!((coverage.units, coverage.covered, coverage.skipped, coverage.uncovered), (10, 3, 0, 7));
        assert_eq!(coverage.pct(), 30);
        let detail = &coverage.sections[0].detail;
        assert_eq!(detail[0].covered_by, ["K/1|a"]);
        assert_eq!(detail[1].covered_by, ["K/1|a", "K/1|b"]);
        assert_eq!(detail[2].covered_by, ["K/1|b"]);
        assert!(detail[3].covered_by.is_empty());
        let c1: Vec<String> = coverage.faults.iter().filter(|f| f.code == "C1").map(Fault::line).collect();
        assert_eq!(c1[0], "s01.md:7 C1 uncovered \"第 4 段的正文内容，长度超过二十个字，是一个段落单元。\"");
        assert_eq!(c1.len(), 7);
        assert_eq!(coverage.counted(), 7);
    }

    #[test]
    fn a_file_only_span_covers_nothing_and_is_c2() {
        let mut input = setup();
        input.sources = vec![
            source("K/1", r"\\?\D:\b\sections\s01.md"),
            source("K/1|a", r"\\?\D:\b\sections\s01.md; sections/s01.md:1-2"),
            source("K/1|b", "sections/other.md"),
        ];
        let coverage = report(&input);
        assert_eq!(coverage.covered, 1);
        let c2: Vec<String> = coverage.faults.iter().filter(|f| f.code == "C2").map(Fault::line).collect();
        assert_eq!(c2, ["s01.md C2 file-only K/1"]);
        assert_eq!(coverage.faults_c2, 1);
        // A span naming a file this run has no section for covers nothing and faults nothing.
        assert!(!coverage.faults.iter().any(|f| f.message.contains("K/1|b")));
    }

    #[test]
    fn a_file_token_beside_a_range_of_its_section_is_no_c2() {
        // morony2005iraq: every note's log line read <file>; sections/s52.md:3-3, so each job met
        // one C2 per Card, though the Card names its lines.
        let mut input = setup();
        input.sources = vec![source("K/1|a", r"\?\D:\b\sections\s01.md; sections/s01.md:1-2")];
        let coverage = report(&input);
        assert_eq!(coverage.covered, 1);
        assert_eq!(coverage.faults_c2, 0);
    }

    #[test]
    fn a_group_anchor_needs_no_lines() {
        // An anchor heads the group: a line range on it would cover units no note covers.
        let mut input = setup();
        input.sources = vec![source("K/1", r"\?\D:\b\sections\s01.md"), source("K/1|b", "sections/s01.md")];
        input.cards = vec![
            CardRecord { address: "K/1".into(), category: "anchor".into(), body: String::new() },
            CardRecord { address: "K/1|b".into(), category: "idea".into(), body: String::new() },
        ];
        let c2: Vec<String> = report(&input).faults.iter().filter(|f| f.code == "C2").map(Fault::line).collect();
        assert_eq!(c2, ["s01.md C2 file-only K/1|b"]);
    }

    #[test]
    fn a_section_mark_states_no_number() {
        // Every note ends on 来源：[[K]] §52: the C3 block listed the section of every Card as a number.
        assert_eq!(numbers_in("作者说 63 人。\n\n来源：[[K]] §52"), vec!["63".to_string()]);
        assert!(numbers_in("见 § 5.2 与 §A3。").is_empty());
    }

    #[test]
    fn a_drafts_card_span_replaces_the_logged_one() {
        // A job corrects a span in its draft; the check must read it, or the fault can never clear
        // (morony2005iraq: 6,160 C2 lines over 118 jobs, 5.4 coverage runs a job).
        let mut input = setup();
        input.sources = vec![source("K/1|a", "sections/s01.md")];
        let draft = json!({"cards": [{"address": "K/1|a", "verdict": "ok", "span": "sections/s01.md:1-2"}]});
        let part = read_draft("d.json", &draft).unwrap();
        take_draft(&mut input, part);
        let coverage = report(&input);
        assert_eq!(coverage.faults_c2, 0);
        assert_eq!(coverage.covered, 1);
    }

    #[test]
    fn a_group_of_a_job_reads_only_its_own_part_of_the_draft() {
        // One job holds several groups, so one draft holds adds and skips of each.
        let (b, bt) = section("s02.md", &["另一节的第一段正文，长度也超过二十个字。", "另一节的第二段正文，长度也超过二十个字。"]);
        let mut input = Input { groups: vec![group(1, &["s01.md"]), group(2, &["s02.md"])], sections: vec![(b, bt)], ..Default::default() };
        input.group = Some(2);
        let draft = json!({
            "adds": [{"title": "t", "body": "b", "span": "sections/s01.md:1-2"}, {"title": "t", "body": "b", "span": "sections/s02.md:1-2"}],
            "skips": [{"unit": "sections/s01.md:3-4", "reason": "版式"}, {"unit": "sections/s02.md:3-4", "reason": "版式"}]
        });
        let part = read_draft("d.json", &draft).unwrap();
        take_draft(&mut input, part);
        assert_eq!(input.cards.len(), 1);
        assert_eq!(input.sources.len(), 1);
        assert_eq!(input.skips.len(), 1);
        assert_eq!(report(&input).counted(), 0);
    }

    #[test]
    fn a_group_limits_the_sections_it_reports() {
        let (a, at) = ten_paragraphs();
        let (b, bt) = section("s02.md", &["另一节的第一段正文，长度也超过二十个字。", "另一节的第二段正文，长度也超过二十个字。"]);
        let mut input = Input { groups: vec![group(1, &["s01.md"]), group(2, &["s02.md"])], sections: vec![(a, at), (b, bt)], ..Default::default() };
        input.sources = vec![source("K/1|a", "sections/s01.md:1-20")];
        let all = report(&input);
        assert_eq!(all.units, 12);
        input.group = Some(1);
        let one = report(&input);
        assert_eq!(one.units, 10);
        assert_eq!(one.faults_c1, 0);
        input.group = Some(2);
        let two = report(&input);
        assert_eq!(two.units, 2);
        assert_eq!(two.faults_c1, 2);
        assert_eq!(two.sections[0].group, Some(2));
    }

    fn skip(section: &str, from: usize, to: usize, reason: &str, names: &str) -> Skip {
        Skip {
            span: Span { section: section.to_string(), start: Some(from), end: Some(to), raw: format!("{section}:{from}-{to}") },
            reason: reason.to_string(),
            names: names.to_string(),
        }
    }

    #[test]
    fn each_allowed_skip_reason_resolves_a_unit() {
        let mut input = setup();
        input.skips = vec![skip("s01.md", 1, 2, "致谢", ""), skip("s01.md", 3, 4, "参考文献", ""), skip("s01.md", 5, 6, "目录", ""), skip("s01.md", 7, 8, "版式", "")];
        let coverage = report(&input);
        assert_eq!((coverage.units, coverage.covered, coverage.skipped, coverage.uncovered), (10, 0, 4, 6));
        assert_eq!(coverage.faults_c4, 0);
        assert_eq!(coverage.sections[0].detail[0].skip, Some(("致谢".to_string(), String::new())));
        assert_eq!(coverage.pct(), 40);
    }

    #[test]
    fn a_repeated_unit_skip_must_name_another_unit() {
        let mut input = setup();
        input.skips = vec![skip("s01.md", 3, 4, "重复", "sections/s01.md:1-2")];
        assert_eq!(report(&input).faults_c4, 0);
        // The same unit, or a unit this run does not have, is no other unit.
        input.skips = vec![skip("s01.md", 3, 4, "重复", "sections/s01.md:3-4")];
        let same = report(&input);
        assert_eq!(same.faults_c4, 1);
        assert_eq!(
            same.faults.iter().find(|f| f.code == "C4").map(Fault::line).unwrap(),
            "s01.md:3-4 C4 重复 names no other unit"
        );
        input.skips = vec![skip("s01.md", 3, 4, "重复", "sections/s09.md:1-2")];
        assert_eq!(report(&input).faults_c4, 1);
        input.skips = vec![skip("s01.md", 3, 4, "重复", "")];
        assert_eq!(report(&input).faults_c4, 1);
    }

    #[test]
    fn a_number_the_spans_carry_is_checked_against_the_lines() {
        let (name, text) = section("s01.md", &["最富的 12 个国家人均 GDP 约为最穷的 11 个国家的 63 倍。"]);
        let mut input = Input {
            groups: vec![group(1, &["s01.md"])],
            sections: vec![(name, text)],
            sources: vec![source("K/1|b", "sections/s01.md:1")],
            ..Default::default()
        };
        input.cards = vec![CardRecord {
            address: "K/1|b".into(),
            category: "idea".into(),
            body: "最富的 12 个国家人均 GDP 约为最穷的 11 个国家的 63 倍。\n公式 $R^2 = 0.51$ 不算数字。\n来源：<https://doi.org/10.1257/aer.115.6.1709>".into(),
        }];
        let coverage = report(&input);
        assert_eq!(coverage.cards[0].numbers, ["12", "11", "63"]);
        assert!(coverage.cards[0].missing.is_empty());
        assert_eq!(coverage.faults_c3, 0);
        // A derived number that no line states is the advisory C3, and it counts nothing.
        input.cards[0].body = "前殖民地当前制度变异的 41% 可能源自殖民时期，第一阶段 R² 为 0.41。".into();
        let coverage = report(&input);
        assert_eq!(coverage.cards[0].missing, ["41", "0.41"]);
        assert_eq!(coverage.faults_c3, 2);
        assert_eq!(coverage.counted(), 0);
        let lines: Vec<String> = coverage.faults.iter().map(Fault::line).collect();
        assert_eq!(lines, ["K/1|b C3 number \"0.41\" (advisory)", "K/1|b C3 number \"41\" (advisory)"]);
    }

    #[test]
    fn a_draft_adds_its_cards_and_skips() {
        let mut input = setup();
        // The draft's first add covers the first two units; the skip carries the third.
        input.sources = vec![source("draft#1", "sections/s01.md:1-4")];
        input.skips = vec![skip("s01.md", 5, 6, "版式", "")];
        let coverage = report(&input);
        assert_eq!((coverage.covered, coverage.skipped, coverage.uncovered), (2, 1, 7));
    }

    #[test]
    fn the_audit_finding_lists_uncovered_units_and_c3_numbers() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sections")).unwrap();
        let manifest = json!({"citation_key": "K", "groups": [{"n": 1, "id": "g01", "anchor": "K/1", "sections": ["s01.md"]}]});
        std::fs::write(root.join("manifest.json"), manifest.to_string()).unwrap();
        let text = [
            "第一段的正文，长度超过二十个字，这里没有数字。",
            "",
            "第二段的正文，长度超过二十个字，也没有数字。",
            "",
            "第三段的正文，长度超过二十个字，是一个段落单元。",
            "",
        ]
        .join("\n");
        std::fs::write(root.join("sections/s01.md"), text).unwrap();
        std::fs::write(root.join("src-g01.txt"), "K/1|a\tsections/s01.md:1\n").unwrap();
        std::fs::write(
            root.join("audit-cards.json"),
            json!([{"address": "K/1|a", "category": "idea", "body": "作者给出 63 倍的结果。"}]).to_string(),
        )
        .unwrap();
        let findings = audit_findings(root);
        assert_eq!(findings["status"], json!("complete"));
        assert_eq!(findings["book"], json!("K"));
        assert_eq!(findings["units"], json!(3));
        assert_eq!((findings["covered"].as_u64(), findings["uncovered"].as_u64()), (Some(1), Some(2)));
        assert_eq!(findings["pct"], json!(33));
        let uncovered = findings["uncovered_units"].as_array().unwrap();
        assert_eq!(uncovered.len(), 2);
        assert_eq!(uncovered[0]["section"], json!("s01.md"));
        assert_eq!(uncovered[0]["line"], json!("3"));
        assert!(uncovered[0]["text"].as_str().unwrap().contains("第二段"));
        assert_eq!(findings["c3"], json!([{"address": "K/1|a", "number": "63"}]));
        assert_eq!(findings["card_source"]["cards"], json!(1));
        // Not a prepared run: no coverage finding at all, not a zero.
        let plain = tempfile::tempdir().unwrap();
        assert_eq!(audit_findings(plain.path()), Value::Null);
        // A prepared run whose section cannot be read names why, never a successful count.
        std::fs::remove_file(root.join("sections/s01.md")).unwrap();
        let unavailable = audit_findings(root);
        assert_eq!(unavailable["status"], json!("unavailable"));
        assert!(unavailable["reason"].as_str().unwrap().contains("s01.md"));
    }

    #[test]
    fn the_step_line_stays_inside_four_hundred_characters() {
        let coverage = Coverage { units: 381, covered: 372, skipped: 6, uncovered: 3, ..Default::default() };
        // A staging path of 240 characters is already the Windows path budget; a run names ~40.
        let long = std::path::Path::new("D:\\").join("x".repeat(240)).join("coverage.json");
        let line = util::compact(&step_line(&coverage, &long));
        assert!(line.len() <= 400, "{} characters", line.len());
        assert!(line.starts_with("{\"ok\":true,\"units\":381,\"covered\":372,\"skipped\":6,\"uncovered\":3,\"pct\":99,"));
    }
    #[test]
    fn a_reason_outside_the_list_is_c4() {
        let mut input = setup();
        input.skips = vec![skip("s01.md", 3, 4, "背景", "")];
        let coverage = report(&input);
        assert_eq!(coverage.faults_c4, 1);
        assert_eq!(
            coverage.faults.iter().find(|f| f.code == "C4").map(Fault::line).unwrap(),
            "s01.md:3-4 C4 skip reason \"背景\" is not allowed"
        );
        assert_eq!(coverage.uncovered, 9, "an invalid skip resolves nothing");
        assert_eq!(coverage.counted(), 10);
    }

    // --- P1a M2.3: ownership-aware coverage --------------------------------------------------------

    fn owned(section: &str, start: usize, end: usize, destination: &str) -> Owned {
        Owned { section: section.into(), start, end, destination: destination.into(), leaf: format!("{section}:{start}-{end}"), split: false }
    }

    #[test]
    fn a_paragraph_another_destination_owns_needs_no_note_and_a_note_may_not_claim_it() {
        let mut input = setup();
        input.owners = vec![owned("s01.md", 1, 1, "unit:ch1:theorem:1.19"), owned("s01.md", 3, 3, "narrative:ch1")];
        let c = report(&input);
        let f: Vec<String> = c.faults.iter().map(Fault::line).collect();
        assert!(!f.iter().any(|l| l.starts_with("s01.md:1 C1")), "a unit's paragraph is its owner's: {f:?}");
        assert!(f.iter().any(|l| l.starts_with("s01.md:3 C1")), "the writer's own paragraph still needs its note: {f:?}");
        assert_eq!(c.sections[0].detail[0].covered_by, ["owner:unit:ch1:theorem:1.19"]);
        // A note that restates the unit's paragraph is C6; the unit's own head claiming it is not.
        input.cards = vec![
            CardRecord { address: "draft#1".into(), category: "idea".into(), body: "复述定理。".into() },
            CardRecord { address: "K/1|a".into(), category: "model".into(), body: "定理 1.19".into() },
        ];
        input.sources = vec![source("draft#1", "sections/s01.md:1-3"), source("K/1|a", "sections/s01.md:1-1")];
        let c = report(&input);
        let c6: Vec<String> = c.faults.iter().filter(|f| f.code == "C6").map(Fault::line).collect();
        assert_eq!(c6.len(), 1, "{c6:?}");
        assert!(c6[0].contains("unit:ch1:theorem:1.19") && c6[0].contains("draft#1"), "{c6:?}");
        assert!(c.counted() >= 1, "C6 blocks");
        // Without a projection nothing changes: the old rule.
        let mut plain = setup();
        plain.sources = vec![source("draft#1", "sections/s01.md:1-3")];
        plain.cards = vec![CardRecord { address: "draft#1".into(), category: "idea".into(), body: "笔记".into() }];
        assert!(!report(&plain).faults.iter().any(|f| f.code == "C6"));
    }

    #[test]
    fn a_line_the_writer_shares_with_a_unit_is_no_restatement() {
        // rudin1976principles s21.md:3: columns 0-33 are prose, 33-135 open Theorem 3.20. A note's
        // `src` names whole lines, so citing that line is the writer's own passage, not a C6.
        let mut input = setup();
        let mut shared = owned("s01.md", 1, 1, "unit:ch3:theorem:3.20");
        shared.split = true;
        let mut prose = owned("s01.md", 1, 1, "narrative:ch3");
        prose.split = true;
        input.owners = vec![prose, shared, owned("s01.md", 3, 3, "unit:ch3:theorem:3.21")];
        input.cards = vec![CardRecord { address: "draft#1".into(), category: "idea".into(), body: "笔记".into() }];
        input.sources = vec![source("draft#1", "sections/s01.md:1-1")];
        assert!(!report(&input).faults.iter().any(|f| f.code == "C6"), "the shared line is the writer's to cite");
        input.sources = vec![source("draft#1", "sections/s01.md:1-3")];
        assert_eq!(report(&input).faults.iter().filter(|f| f.code == "C6").count(), 1, "a whole unit-owned line still is");
    }

    #[test]
    fn draft_faults_with_cache_matches_uncached_and_isolates_groups() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path();
        std::fs::create_dir_all(staging.join("sections")).unwrap();
        std::fs::create_dir_all(staging.join("math")).unwrap();
        std::fs::write(staging.join("sections/s01.md"), "定理 1.1\n证明如下。\n正文段落。\n").unwrap();
        std::fs::write(staging.join("sections/s02.md"), "第二章段落。\n另一段落。\n").unwrap();
        std::fs::write(staging.join("manifest.json"), serde_json::json!({
            "citation_key": "CacheBook",
            "run_contract": {"variant": "math"},
            "groups": [
                {"n": 1, "id": "g01", "sections": ["s01.md"], "anchor": "CacheBook/1"},
                {"n": 2, "id": "g02", "sections": ["s02.md"], "anchor": "CacheBook/2"}
            ]
        }).to_string()).unwrap();
        std::fs::write(staging.join("math/index.json"), serde_json::json!({
            "projection": {
                "leaves": [
                    {"id": "s01.md:1-2", "section": "s01.md", "line": 1, "end": 2, "obligation": "write", "destination": "unit:ch1:thm:1"}
                ]
            }
        }).to_string()).unwrap();
        // Per-group skip on g02 only: must not bleed into g01
        std::fs::write(staging.join("coverage-skips-g02.json"), serde_json::json!([
            {"section": "s02.md", "line": 1, "end": 2, "reason": "transition", "names": ["导言"]}
        ]).to_string()).unwrap();
        let draft1 = serde_json::json!({
            "calls": [{"tool": "create_successor", "arguments": {"type": "idea", "body": "复述证明。", "src": "sections/s01.md:1-3"}}]
        });
        let draft2 = serde_json::json!({
            "calls": [{"tool": "create_successor", "arguments": {"type": "idea", "body": "补充第二章。", "src": "sections/s02.md:1-1"}}]
        });
        let mut cache = GroupFinishCache::default();
        let cached1 = draft_faults_with_cache(staging, &[1], "draft1.json", &draft1, &mut cache).unwrap();
        let uncached1 = draft_faults(staging, &[1], "draft1.json", &draft1).unwrap();
        assert_eq!(cached1, uncached1);
        assert!(cached1.iter().any(|l| l.contains("C6")));

        let cached2 = draft_faults_with_cache(staging, &[2], "draft2.json", &draft2, &mut cache).unwrap();
        let uncached2 = draft_faults(staging, &[2], "draft2.json", &draft2).unwrap();
        assert_eq!(cached2, uncached2);

        // Removing sections/s01.md and math/index.json proves subsequent g01 read uses cached base+sections!
        std::fs::remove_file(staging.join("sections/s01.md")).unwrap();
        std::fs::remove_file(staging.join("math/index.json")).unwrap();
        let rechecked1 = draft_faults_with_cache(staging, &[1], "draft1.json", &draft1, &mut cache).unwrap();
        assert_eq!(rechecked1, uncached1);
    }

    #[test]
    fn group_finish_cache_rereads_audit_snapshot_on_every_run() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path();
        std::fs::create_dir_all(staging.join("sections")).unwrap();
        std::fs::write(
            staging.join("manifest.json"),
            serde_json::json!({
                "citation_key": "SnapBook",
                "groups": [{"n": 1, "id": "g01", "anchor": "SnapBook/1", "sections": ["s01.md"]}]
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(staging.join("sections/s01.md"), "第一段作者给出核心结论，长度足够。\n").unwrap();
        std::fs::write(staging.join("src-g01.txt"), "SnapBook/1|a\tsections/s01.md:1\n").unwrap();
        std::fs::write(
            staging.join("audit-cards.json"),
            serde_json::json!([{"address": "SnapBook/1|a", "category": "idea", "body": "初版无数字正文。"}]).to_string(),
        )
        .unwrap();
        let mut cache = GroupFinishCache::default();
        let run1 = cache.read_run(staging, Some(1)).unwrap();
        assert!(
            report(&run1.input).faults.iter().all(|f| f.code != "C3"),
            "initial snapshot has no C3 number: {:?}",
            report(&run1.input).faults
        );

        std::fs::write(
            staging.join("audit-cards.json"),
            serde_json::json!([{"address": "SnapBook/1|a", "category": "idea", "body": "外部更新给出 63 倍的结果。"}]).to_string(),
        )
        .unwrap();
        let run2 = cache.read_run(staging, Some(1)).unwrap();
        let f2: Vec<String> = report(&run2.input).faults.iter().map(Fault::line).collect();
        assert!(
            f2.iter().any(|l| l.contains("C3") && l.contains("63")),
            "GroupFinishCache must re-read updated audit-cards.json snapshot rather than serving stale C3 state: {f2:?}"
        );
    }
}
