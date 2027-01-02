//! `zt-digest prepare` (the port of `scripts/book-digest/prepare-book-digest.ps1`) and
//! `zt-digest prepare-link` (the port of `prepare-link-pass.ps1`).
//!
//! With `-Book <Work id|title>` the book is resolved through the read-only Scholar Archive
//! bridge first (`resolve`): the Work, its Chinese/bilingual Markdown, its BibTeX and the
//! heading range become the run's frozen choices, and the caller's explicit `-Source`,
//! `-FileId`, `-BibTeX`, `-BookTitle` and range arguments must agree with them.
//!
//! prepare: reads a Chinese bilingual Markdown book and keeps the Chinese, keeps its figures in
//! ZET's artifact store (`figures::book_figures`), splits it at `#` and `##` headings from
//! -StartHeading to -EndHeading into units and groups, and writes to -Out: book.zh.md,
//! sections/sNN.md with sections/index.md, groups/gNN.md, figures.json, events.json,
//! shared-prefix.md and link-prefix.md (built from the instruction files of the scripts folder),
//! and manifest.json. -Apply creates the agent Literature tree with one anchor Card per group
//! (refused when the tree exists). Prints the manifest as compact JSON.
//!
//! -Extend <earlier staging> prepares only the part an earlier digest of the book left out (its appendices),
//! into the same tree, with groups numbered after the tree's last top-line Card (`extend`).
//!
//! The book's collected notes (注释 / 尾注 / notes) stand outside that range: `notes::extract`
//! maps them to the digest's chapters and writes one read-only file per chapter under
//! `notes\<chapter-id>.md` (design 11.6, R310/R311). The manifest records each chapter's chapter
//! id, original source line spans, note ids and hashes; every group file and model context pack
//! carries its chapter's notes, inline or, when they exceed -NoteMaxChars, as the labelled part
//! files with their note ids. Notes never create a group or a Card, an ambiguous mapping is a
//! preparation fault, and the notes a chapter cites but the book never defines stay visible.
//! Those faults go into the run's retained `source-faults.json` and its `source-faults.md`.
//!
//! prepare-link reads one manifest with -Staging, or several with -Stagings or -StagingsFile.
//! Each staging gets cards-all.md and its own gap files, link-gNN.md and allow-gNN.txt.
//! Batch mode shares the Literature catalogue and prints per-book summaries in `books`.
//!
//! A group owns exactly the Cards its own receipts name: the helper's `owned-gNN.txt` log (which
//! `group-finish` republishes from the checked results), the group's anchor, and Cards of the
//! digested book's own Literature tree under that anchor. No other Card is assigned by body text,
//! so a `§1.2`-style reference in another book's Card never hands that Card to a link job (#92).
//! A group whose `digest/gNNN@R` unit is not `done` in the staging ledger gets no link job at all:
//! its allow-list is empty, it is reported in `blocked`, and the link stage names it. A folder
//! without a ledger (a preparation with no declared variant) falls back to its write receipts.
//!
//! The instruction files come from ZT_DIGEST_SCRIPTS (the forwarder sets it to its own folder) or
//! the scripts\book-digest folder of the repository this binary was built from.

use crate::args::Args;
use crate::calls;
use crate::card::relatedness::{CompactRelatedness, CompactRelatednessBuilder, CompactScratch, Relatedness};
use crate::figures::{self, Figure};
use crate::link_gap;
use crate::ps::{self, CiMap, NL, culture_cmp, eq, is_in, join_path, key as ci, len16, s};
use crate::snapshot;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub(crate) mod extend;
pub(crate) mod long_lines;
pub(crate) mod notes;
pub(crate) mod resolve;

/// The staged text the digest leaves out but an empirical brief reads its tables from.
pub(crate) const BACK_MATTER: &str = "back-matter.zh.md";
static BLOCKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n").unwrap());
static CJK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{3400}-\x{9FFF}\x{F900}-\x{FAFF}]").unwrap());
static HAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{3400}-\x{9FFF}]").unwrap());
static KEEP_BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\$\$|\||<|```)").unwrap());
/// A heading that opens a numbered chapter, a part or an appendix. `1.1` is a section, so a number
/// that a dot and a digit follow does not match.
static CHAPTER_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(第\s*[0-9一二三四五六七八九十百]+\s*[章卷编部篇]|第[一二三四五六七八九十]+部分|chapter\s+\d|part\s+[ivx\d]+|附录|appendix|\d{1,2}(?:[.．、]\s*|\s+)[^\d.\s])").unwrap()
});
pub(crate) static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(#{1,2})\s+(.+)$").unwrap());
static NOT_EVENT_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(!\[|\||#|\d+\))").unwrap());
static CITATION_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\?\[[^\]]*\d{4}[^\]]*\\?\]|[（(]\s*\d{4}[a-z]?\s*[)）]").unwrap());
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(1[5-9]\d\d|20[0-2]\d)\s*年").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// The text of a UTF-8 file as `Get-Content -Raw -Encoding utf8` reads it (a BOM dropped).
fn read_raw(path: &str) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("Cannot find path '{path}' because it does not exist."))?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(text.strip_prefix('\u{FEFF}').map(str::to_string).unwrap_or(text))
}

fn write(path: &str, text: &str) -> Result<()> {
    util::write_atomic(path,text)
}
/// Where the instruction files live.
pub(crate) fn scripts_dir() -> String {
    if let Ok(dir) = std::env::var("ZT_DIGEST_SCRIPTS")
        && !dir.is_empty()
    {
        return dir.trim_end_matches(['\\', '/']).to_string();
    }
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = crate_dir.parent().and_then(Path::parent).unwrap_or(crate_dir);
    repo.join("scripts").join("book-digest").to_string_lossy().into_owned()
}

/// A mandatory string parameter: given and not empty, as PowerShell's binding required.
fn mandatory(a: &Args, name: &str) -> Result<String> {
    let value = a.required(name)?;
    if value.is_empty() {
        bail!("Cannot bind argument to parameter '{name}' because it is an empty string.");
    }
    Ok(value)
}

/// The compact-read server keeps the full Lock projection in structuredContent.
/// Use the same strict destination check for either reply format.
pub(crate) fn preflight_book_lock(
    zt: &mut crate::zt::Zt, mode: &str, step: &str, key: &str, allow_absent: bool,
) -> Result<Option<Value>> {
    use crate::lockcheck;
    if !zt.supports_compact_results() {
        return if allow_absent {
            lockcheck::preflight_strict_allow_absent(zt, mode, step, key)
        } else {
            lockcheck::preflight_strict(zt, mode, step, key)
        };
    }
    anyhow::ensure!(!key.trim().is_empty(), "cannot verify Lock state: empty book key");
    let view = zt.call("get_cards", json!({"addresses":[key],"view":"text"}))
        .with_context(|| format!("cannot verify Lock state of `{key}`"))?;
    match (view["cards"].as_array(), view["missing"].as_array()) {
        (Some(cards), Some(missing)) => match (cards.as_slice(), missing.as_slice()) {
            ([card], []) if view["complete"] == true && card["address"] == key => {
                Ok(lockcheck::strict_lock_fact(card, key)?.map(|lock| lockcheck::refusal(mode, step, key, &lock)))
            }
            ([], [absent]) if allow_absent && view["complete"] == false && absent.as_str() == Some(key) => Ok(None),
            _ => bail!("cannot verify Lock state of `{key}`: incomplete or missing tree root projection"),
        },
        _ => bail!("cannot verify Lock state of `{key}`: missing cards or missing array"),
    }
}

fn validate_bibtex_citation_key(mut bibtex: &str, key: &str) -> Result<()> {
    static ENTRY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)@\s*([a-z][a-z0-9_-]*)\s*\{\s*(?:([^\s{},]+)\s*,)?").unwrap()
    });

    while let Some(entry) = ENTRY.captures(bibtex) {
        let entry_type = &entry[1];
        if !["comment", "preamble", "string"]
            .iter()
            .any(|kind| entry_type.eq_ignore_ascii_case(kind))
            && let Some(bib_key) = entry.get(2).map(|m| m.as_str())
            && bib_key != key
        {
            bail!("BibTeX Citation key `{bib_key}` does not match -CitationKey `{key}`");
        }

        // Skip the body so an entry written inside a comment or field is not read as a key.
        let body = &bibtex[entry.get(0).unwrap().end()..];
        let mut depth = 1;
        let end = body.match_indices(['{', '}']).find(|&(_, brace)| {
            depth += if brace == "{" { 1 } else { -1 };
            depth == 0
        });
        let Some((end, _)) = end else { break };
        bibtex = &body[end + 1..];
    }
    Ok(())
}

/// Whether the text holds a Chinese character: a resolved heading with one survives the
/// digest's Chinese-only filter, an English-only heading may not.
pub(crate) fn has_cjk(text: &str) -> bool {
    CJK.is_match(text)
}

/// `$text -match '(1[5-9]\d\d|20[0-2]\d)\s*年(?!代)'`.
fn names_a_year(text: &str) -> bool {
    let mut from = 0;
    while let Some(m) = YEAR.find_at(text, from) {
        if !text[m.end()..].starts_with('代') {
            return true;
        }
        from = m.start() + 1;
    }
    false
}

// --- the Chinese text and its units --------------------------------------------------------------------

/// The Chinese-only blocks: a block without CJK characters is dropped when the next block is its
/// translation; formulas, tables, and unpaired blocks stay. A kept figure's image line becomes its
/// `artifact:` line, once (its bilingual copy in the next blocks is dropped), followed by its
/// explanation from the Scholar Archive; other images go.
pub(crate) fn chinese_blocks(raw: &str, figures: &CiMap<Figure>) -> Vec<String> {
    let blocks: Vec<&str> = BLOCKS.split(raw).map(str::trim).filter(|b| !b.is_empty()).collect();
    let mut kept: Vec<String> = Vec::new();
    // Where each figure was last written: the bilingual copy right after it is not written again.
    let mut figure_at: HashMap<String, usize> = HashMap::new();
    for i in 0..blocks.len() {
        let mut lines: Vec<String> = Vec::new();
        let mut shown = false;
        let mut explained: Vec<String> = Vec::new();
        for line in blocks[i].split('\n') {
            let Some(name) = figures::image_name(line).filter(|n| !n.is_empty()) else {
                lines.push(line.to_string());
                continue;
            };
            let Some(figure) = figures.get(&name) else { continue };
            if let Some(&at) = figure_at.get(&ci(&name))
                && kept.len() - at <= 3
            {
                continue;
            }
            figure_at.insert(ci(&name), kept.len());
            lines.push(figure.line.clone());
            shown = true;
            if let Some(held) = figures::current_explanation(figure) {
                explained.push(format!("图表说明（据图像）：{}", s(&held["explanation"]).trim().replace('\n', " ")));
            }
        }
        let block = lines.join("\n").trim().to_string();
        if block.is_empty() {
            continue;
        }
        if shown || CJK.is_match(&block) || KEEP_BLOCK.is_match(&block) {
            kept.push(block);
            kept.append(&mut explained);
            continue;
        }
        let next = blocks.get(i + 1).copied().unwrap_or_default();
        if CJK.is_match(next) {
            continue;
        }
        kept.push(block);
    }
    kept
}

#[derive(Clone, Debug)]
pub(crate) struct Unit {
    pub(crate) chapter: String,
    pub(crate) heading: String,
    pub(crate) headings: Vec<String>,
    pub(crate) text: String,
}

/// Units at `#` and `##` headings from -StartHeading up to -EndHeading; a unit under a heading of
/// `skip` is left out up to the next other heading.
/// The kept blocks with every ATX heading as a block of its own.
fn blocks_of(kept: &[String]) -> Vec<String> {
    // ATX headings do not require a blank line before/after them. Separate
    // them before selecting the range, while leaving fenced examples intact.
    let mut blocks = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    for block in kept {
        let mut prose = Vec::new();
        for line in block.split('\n') {
            let trim = line.trim_start_matches(' ');
            let indentation = line.len() - trim.len();
            let marker = trim
                .as_bytes()
                .first()
                .copied()
                .filter(|b| matches!(b, b'`' | b'~'));
            let run = marker
                .map(|m| trim.bytes().take_while(|b| *b == m).count())
                .unwrap_or(0);
            let was_fenced = fence.is_some();
            if indentation <= 3 && run >= 3 {
                if let Some((kind, size)) = fence {
                    if marker == Some(kind) && run >= size && trim[run..].trim().is_empty() {
                        fence = None;
                    }
                } else {
                    fence = Some((marker.unwrap(), run));
                }
            }
            if !was_fenced && fence.is_none() && HEADING.is_match(line) {
                if !prose.is_empty() {
                    blocks.push(prose.join("\n"));
                    prose.clear();
                }
                blocks.push(line.to_string());
            } else {
                prose.push(line);
            }
        }
        if !prose.is_empty() {
            blocks.push(prose.join("\n"));
        }
    }
    blocks
}

/// The text the digest does not stage: everything from the end heading on, and the sections it
/// skips. A working paper sets its tables there (autor2004will: 22 tables after the reference
/// list), so the empirical brief reads its tables from this text too. Empty without an end
/// heading and without a skipped section.
/// The groups the Link pass prepares: every group but the ones a settled adoption closed (`ledger adopt
/// -Settled`), whose receipts name Cards the reorganized tree moved and which never run again.
fn link_groups<V: std::borrow::Borrow<Value>>(groups: Vec<V>) -> Vec<V> {
    groups.into_iter().filter(|g| g.borrow()["closed"] != json!(true)).collect()
}

pub(crate) fn back_matter(kept: &[String], start: &str, end: &str, skip: &[String]) -> String {
    let mut out = String::new();
    let (mut inside, mut after, mut skipped) = (false, false, false);
    for block in blocks_of(kept) {
        if !block.contains('\n')
            && let Some(caps) = HEADING.captures(&block)
        {
            let heading = caps[2].trim().to_string();
            if !inside && eq(&heading, start) {
                inside = true;
            }
            if inside && !end.is_empty() && eq(&heading, end) {
                after = true;
            }
            skipped = inside && !after && is_in(&heading, skip);
        }
        if after || skipped {
            out.push_str(&format!("{block}{NL}{NL}"));
        }
    }
    out
}

fn split_units(kept: &[String], start: &str, end: &str, skip: &[String]) -> Vec<Unit> {
    let blocks = blocks_of(kept);
    let mut units: Vec<Unit> = Vec::new();
    let mut chapter = String::new();
    let mut current: Option<usize> = None;
    let mut inside = false;
    for block in &blocks {
        if !block.contains('\n')
            && let Some(caps) = HEADING.captures(block)
        {
            let level = caps[1].len();
            let heading = caps[2].trim().to_string();
            if !inside && eq(&heading, start) {
                inside = true;
            }
            if inside && eq(&heading, end) {
                break;
            }
            if !inside {
                continue;
            }
            if is_in(&heading, skip) {
                current = None;
                continue;
            }
            if level == 1 {
                chapter = heading.clone();
            }
            units.push(Unit {
                chapter: chapter.clone(),
                heading,
                headings: Vec::new(),
                text: format!("{block}{NL}{NL}"),
            });
            current = Some(units.len() - 1);
            continue;
        }
        if inside && let Some(c) = current {
            units[c].text.push_str(&format!("{block}{NL}{NL}"));
        }
    }
    units
}

/// Units shorter than `min` characters (part titles, chapter lead-ins) go into the next unit.
fn merge_units(units: Vec<Unit>, min: i64) -> Result<Vec<Unit>> {
    let mut merged: Vec<Unit> = Vec::new();
    let mut carry: Option<Unit> = None;
    for mut unit in units {
        match carry.take() {
            Some(c) => {
                unit.text = format!("{}{}", c.text, unit.text);
                let mut headings = c.headings;
                headings.push(unit.heading.clone());
                unit.headings = headings;
            }
            None => unit.headings = vec![unit.heading.clone()],
        }
        if (len16(&unit.text) as i64) < min {
            carry = Some(unit);
            continue;
        }
        merged.push(unit);
    }
    if let Some(c) = carry {
        match merged.last_mut() {
            Some(last) => last.text.push_str(&c.text),
            None => bail!("Index was out of range. Must be non-negative and less than the size of the collection. (Parameter 'index')"),
        }
    }
    Ok(merged)
}

/// The Chinese text's source slices, computed without writing: the units after merging, the section
/// files `s01.md…` and the whole-book text. `prepare` writes them; the sections-only backfill branch
/// (S25, #168) recomputes them to reuse or reconstruct a prepared run's staged source.
pub(crate) struct Staged {
    pub(crate) merged: Vec<Unit>,
    pub(crate) files: Vec<(String, String)>,
    pub(crate) book: String,
}

/// Split the Chinese blocks into the selected units, merge tiny ones, and render the section files
/// and the whole-book text. `empty` is the caller's own sentence for a document whose start heading
/// selects no text (a resolved book and an explicit source word that fault differently).
pub(crate) fn staged_sections(
    kept: &[String],
    start: &str,
    end: &str,
    skip: &[String],
    min_unit_chars: i64,
    empty: &str,
) -> Result<Staged> {
    stage_units(split_units(kept, start, end, skip), start, end, min_unit_chars, empty)
}

/// Merge the selected units and render the section files and the whole-book text (`staged_sections`).
/// An extension (`extend`) stages only the units the earlier digest left out.
pub(crate) fn stage_units(units: Vec<Unit>, start: &str, end: &str, min_unit_chars: i64, empty: &str) -> Result<Staged> {
    if units.is_empty() {
        bail!("{empty}");
    }
    let merged = merge_units(units, min_unit_chars)?;
    let mut book = if end.is_empty() {
        format!("# 全书正文（中文译本，{start} 起）{NL}{NL}")
    } else {
        format!("# 全书正文（中文译本，{start} 至 {end} 之前）{NL}{NL}")
    };
    let mut files = Vec::new();
    for (index, unit) in merged.iter().enumerate() {
        files.push((format!("s{:02}.md", index + 1), unit.text.clone()));
        book.push_str(&unit.text);
    }
    Ok(Staged {
        merged,
        files,
        book,
    })
}

/// Whether a unit opens a numbered chapter, a part or an appendix.
fn opens_chapter(unit: &Unit) -> bool {
    unit.headings.iter().any(|heading| CHAPTER_START.is_match(heading.trim()))
}

/// Consecutive units as groups, at most `max_chars` characters unless one unit is larger: indexes
/// into `merged`. By heading, a group holds at most `max_units` units of one level-1 heading. By
/// chapter, it runs across headings and stops at a numbered chapter
/// (docs/digest-group-boundary-proposal.md), because the translated books set every section heading
/// at level 1.
fn group_units(merged: &[Unit], max_units: i64, max_chars: i64, by_chapter: bool) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();
    let mut i = 0;
    while i < merged.len() {
        let mut members = vec![i];
        let mut size = len16(&merged[i].text) as i64;
        while i + 1 < merged.len()
            && size + len16(&merged[i + 1].text) as i64 <= max_chars
            && if by_chapter {
                !opens_chapter(&merged[i + 1])
            } else {
                (members.len() as i64) < max_units && eq(&merged[i + 1].chapter, &merged[i].chapter)
            }
        {
            i += 1;
            members.push(i);
            size += len16(&merged[i].text) as i64;
        }
        groups.push(members);
        i += 1;
    }
    groups
}

/// The event candidates of one unit: its lines that name a year, not a citation's year.
fn event_candidates(unit: &Unit, file: &str, n: usize, max: i64, into: &mut Vec<Value>) {
    let mut line_no = 0;
    for line in unit.text.split('\n') {
        line_no += 1;
        if into.len() as i64 >= max {
            break;
        }
        if !HAN.is_match(line) || NOT_EVENT_LINE.is_match(line) {
            continue;
        }
        // A citation's year (`Helper [1991]`, `Holmstrom (1979)`) names a paper, not an event.
        let plain = CITATION_YEAR.replace_all(line, "");
        if names_a_year(&plain) {
            let mut clip = SPACES.replace_all(line, " ").trim().to_string();
            if len16(&clip) > 120 {
                clip = format!("{}…", ps::cut16(&clip, 120));
            }
            into.push(json!({ "group": n, "src": format!("sections/{file}:{line_no}"), "text": clip }));
        }
    }
}

/// The shared prefix: the first instruction file, each further file inserted before its
/// `## 回复` section, the placeholders filled.
pub(crate) fn build_prefix(dir: &str, files: &str, fill: &[(&str, &str)]) -> Result<String> {
    let names: Vec<&str> = files.split(',').map(str::trim).filter(|f| !f.is_empty()).collect();
    let first = names.first().context("no instruction file")?;
    let mut template = read_raw(&join_path(dir, first))?;
    for extra in names.iter().skip(1) {
        let part = format!("{}\n\n", read_raw(&join_path(dir, extra))?.trim_end());
        template = match template.find("\n## 回复") {
            Some(at) => format!("{}{}{}", &template[..at + 1], part, &template[at + 1..]),
            None => format!("{}\n\n{}", template.trim_end(), part),
        };
    }
    for (from, to) in fill {
        template = template.replace(from, to);
    }
    Ok(template)
}

/// The setup calls of a preparation: the Literature root (`root`, its `create_literature` arguments) and one
/// Direct anchor per group, each after the top-line Card before it, so group n sits at `key/n`. An extension
/// (`-Extend`) has no root: its first anchor follows the tree's last top-line Card `key/(F-1)`.
pub(crate) fn setup_calls(key: &str, root: Option<Value>, groups: &[&Value]) -> Vec<Value> {
    let mut setup: Vec<Value> = root.into_iter().map(|root| json!({ "tool": "create_literature", "arguments": root })).collect();
    for group in groups {
        let n = group["n"].as_u64().unwrap_or(0);
        let at = if n == 1 { key.to_string() } else { format!("{key}/{}", n - 1) };
        let headings: Vec<String> = ps::each(&group["headings"]).iter().map(|h| s(h)).collect();
        setup.push(json!({ "tool": "create_successor", "arguments": {
            "at": at, "kind": "direct",
            "title": format!("第 {n} 组：{}", headings.join("；")),
            "body": format!("本卡对应原书 {} 中的：{}。负责该组的代理将把它改写为这一部分的核心论点与小节索引。", s(&group["chapter"]), headings.join("；")),
        } }));
    }
    setup
}

/// `zt-digest prepare` (prepare-book-digest.ps1).
pub(crate) fn run_contract(
    manifest: &Map<String, Value>,
    variant: &str,
    source_hash: &str,
    options: Value,
    archive: Value,
) -> Result<Value> {
    let base: Value = serde_json::from_str(include_str!(
        "../../../scripts/book-digest/workflow/zt-digest-base.blueprint.json"
    ))?;
    let profile: Value = serde_json::from_str(match variant {
        "econ" => {
            include_str!("../../../scripts/book-digest/workflow/zt-econ-digest.blueprint.json")
        }
        "math" => {
            include_str!("../../../scripts/book-digest/workflow/zt-math-digest.blueprint.json")
        }
        "history" => {
            include_str!("../../../scripts/book-digest/workflow/zt-history-digest.blueprint.json")
        }
        _ => bail!("unsupported prepared-run variant `{variant}`"),
    })?;
    let file = |path: &str| -> Result<Value> {
        let bytes = std::fs::read(path)
            .with_context(|| format!("incomplete preparation artifact `{path}`"))?;
        Ok(
            json!({"path":std::fs::canonicalize(path)?.to_string_lossy(),"sha256":crate::canon::sha256_hex(&bytes)}),
        )
    };
    let source = file(&s(&manifest["source"]))?;
    if source["sha256"] != source_hash {
        bail!("source changed during preparation; use a new output directory");
    }
    let mut source = source;
    source["file_id"] = manifest["file_id"].clone();
    let mut groups = Vec::new();
    for group in manifest["groups"]
        .as_array()
        .context("incomplete prepared groups")?
    {
        let mut record = file(&s(&group["file"]))?;
        // The mathematics skeleton appends its own unit list to a group file at the
        // frozen boundary. The length lets the ledger verify that frozen prefix exactly
        // while the declared extension marker names where the compiler's own text starts.
        record["bytes"] = json!(std::fs::metadata(s(&group["file"]))?.len());
        for key in ["n", "id", "anchor", "chapter", "headings", "chars"] {
            record[key] = group[key].clone();
        }
        // A group a settled adoption closed (`ledger adopt -Settled`): its anchor is not checked again.
        if group["closed"] == json!(true) {
            record["closed"] = json!(true);
        }
        let mut sections = Vec::new();
        for section in group["sections"]
            .as_array()
            .context("incomplete prepared sections")?
        {
            sections.push(file(&join_path(
                &s(&manifest["staging"]),
                &format!("sections/{}", s(section)),
            ))?);
        }
        record["sections"] = json!(sections);
        groups.push(record);
    }
    let group_manifest_hash =
        crate::canon::sha256_hex(crate::canon::canonical_json(&json!(groups)).as_bytes());
    let mut artifacts = Map::new();
    for key in [
        "book",
        "index",
        "shared_prefix",
        "link_prefix",
        "figures_file",
    ] {
        artifacts.insert(key.to_string(), file(&s(&manifest[key]))?);
    }
    artifacts.insert(
        "events".into(),
        file(&join_path(&s(&manifest["staging"]), "events.json"))?,
    );
    artifacts.insert(
        "setup_calls".into(),
        file(&join_path(&s(&manifest["staging"]), "setup-calls.json"))?,
    );
    let mut contract = json!({"schema_version":1,"variant":variant,"citation_key":manifest["citation_key"],"archive_identity":archive,"source":source,"options":options,"contracts":{"base_version":base["version"],"variant_version":profile["version"],"artifact_schema":1},"groups":groups,"group_manifest_hash":group_manifest_hash,"artifacts":artifacts,"group_extension":if variant == "math" {json!({"marker":crate::math::group_extension_marker(),"by":"math-skeleton"})} else {Value::Null}});
    // An extension (`-Extend`) binds its first group number: group n is still anchored at `key/n`.
    if let Some(extends) = manifest.get("extends") {
        contract["extends"] = extends.clone();
    }
    Ok(contract)
}
pub fn cli(argv: &[String]) -> Result<i32> {
    let params = [
        "Source",
        "Out",
        "CitationKey",
        "BibTeX",
        "BookTitle",
        "StartHeading",
        "EndHeading",
        "SkipHeadings",
        "MaxChars",
        "MaxUnits",
        "GroupBy",
        "MinUnitChars",
        "FileId",
        "MinFigureBytes",
        "MaxEventCandidates",
        "NoteMaxChars",
        "Instructions",
        "Variant",
        "RunOptions",
        "Book",
        "MaxAttempts",
        "DshRunCap",
        "Extend",
    ];
    let a = Args::parse(&util::bind_positional(argv, &params)?, &params, &["NoEventCandidates", "NoFigures", "Apply", "Brief", "Validate", "Sections", "NewList", "ModelMap"])?;
    // S1 (docs/workflow-simplicity-proposal.md): -Brief ends with one short line a relay carries whole (the group
    // count and the key) instead of the whole manifest, which a Haiku agent had to count.
    let brief = a.flag("Brief");
    let emit = |manifest: &Value| -> Result<()> {
        if brief {
            util::print_line(&ps::json_compact(&json!({"ok": true, "groups": ps::ps_count(&manifest["groups"]), "citation_key": manifest["citation_key"], "out": manifest["out"]})))
        } else {
            util::print_line(&ps::json_compact(manifest))
        }
    };
    let out = mandatory(&a, "Out")?;
    // S25 (#168): the sections-only branch for one already digested book. It validates the book
    // and rebuilds or reuses the staged source slices; it allocates no group, creates no root,
    // anchor, group, model or narrative Card and never runs the preparation's Card setup.
    if a.flag("Validate") || a.flag("Sections") {
        if a.flag("Apply") {
            bail!("-Validate and -Sections prepare a backfill and write no Card; remove -Apply");
        }
        return crate::backfill::run(&a);
    }
    if Path::new(&out).join("ledger.sqlite3").exists() {
        bail!("output directory is already initialized; use ledger resume operations or a new output directory");
    }
    let book = a.str("Book");
    let mut held: Option<Zt> = None;
    let resolved = if book.trim().is_empty() {
        None
    } else {
        let mut zt = crate::zt::start()?;
        let explicit = resolve::Explicit {
            source: a.str("Source"),
            source_given: a.has("Source"),
            file_id: a.int_or("FileId", 0)?,
            citation_key: a.str("CitationKey"),
            citation_key_given: a.has("CitationKey"),
            bibtex: a.str("BibTeX"),
            bibtex_given: a.has("BibTeX"),
            book_title: a.str("BookTitle"),
            book_title_given: a.has("BookTitle"),
            start: a.has("StartHeading").then(|| a.str("StartHeading")),
            end: a.has("EndHeading").then(|| a.str("EndHeading")),
            skip: a.has("SkipHeadings").then(|| a.str("SkipHeadings")),
            continues: a.has("Extend"),
            keep_exercises: a.str("Variant").eq_ignore_ascii_case("math"),
        };
        match resolve::run(&mut zt, &out, book.trim(), &explicit)? {
            resolve::Outcome::NeedsSelection(result) => {
                util::print_last(&result)?;
                return Ok(resolve::NEEDS_SELECTION);
            }
            resolve::Outcome::Ready(resolved) => {
                held = Some(zt);
                Some(resolved)
            }
        }
    };
    let (source, key, bibtex, title, mut start, mut end, mut skip_headings) = match &resolved {
        Some(resolved) => (
            resolved.source.clone(),
            resolved.citation_key.clone(),
            resolved.bibtex.clone(),
            resolved.book_title.clone(),
            resolved.start.clone(),
            resolved.end.clone(),
            resolved.skip.clone(),
        ),
        None => (
            mandatory(&a, "Source")?,
            mandatory(&a, "CitationKey")?,
            mandatory(&a, "BibTeX")?,
            a.str("BookTitle"),
            a.str_or("StartHeading", "导论"),
            a.str_or("EndHeading", "参考"),
            a.str("SkipHeadings"),
        ),
    };
    if resolved.is_none() {
        validate_bibtex_citation_key(&bibtex, &key)?;
    }
    let max_chars = a.int_or("MaxChars", 25000)?;
    let max_units = a.int_or("MaxUnits", 3)?;
    let by_chapter = a.has("GroupBy") && a.choice("GroupBy", &["heading", "chapter"])? == "chapter";
    let min_unit_chars = a.int_or("MinUnitChars", 1000)?;
    let mut file_id = match &resolved {
        Some(resolved) => resolved.file_id,
        None => a.int_or("FileId", 0)?,
    };
    let min_figure_bytes = a.int_or("MinFigureBytes", 3000)?;
    let max_event_candidates = a.int_or("MaxEventCandidates", 12)?;
    let note_max_chars = a.int_or("NoteMaxChars", 6000)?;
    let instructions = a.str_or("Instructions", "dsh-digest-base.zh.md,dsh-model-cards.zh.md");
    let no_event_candidates = a.flag("NoEventCandidates");
    let no_figures = a.flag("NoFigures");
    let apply = a.flag("Apply");
    let variant=if a.has("Variant") {a.choice("Variant",&["econ","math","history"])?} else {String::new()};
    // A variant without -Apply is the source check's dry run (docs/agents/workflow-principles.md): it reads the
    // range the variant reads (a mathematics run keeps its exercises) and binds no archive, ledger or Card; the
    // binding below runs under -Apply only.
    if a.has("RunOptions") && variant.is_empty() {bail!("RunOptions requires Variant and Apply");}
    if (a.has("MaxAttempts") || a.has("DshRunCap")) && variant.is_empty() {bail!("MaxAttempts and DshRunCap require Variant and Apply");}
    // R329 (§15.2): a full digest that would write this Literature tree reads the tree normally and
    // stops before the first skeleton or metadata write, and before it writes a group, a section or
    // a ledger. The tree's Citation key is known here, so this is the first write-side step.
    if apply {
        if held.is_none() {
            held = Some(crate::zt::start()?);
        }
        let z = held.as_mut().context("no zt mcp process for the Literature tree")?;
        if let Some(refusal) = preflight_book_lock(z, "prepare", "apply", &key, true)? {
            return crate::lockcheck::stop("prepare", &refusal);
        }
    }
    // R273: the managed run's bounded settings are validated here, at preparation,
    // and persisted in the immutable run contract. A resume reuses them.
    let settings = match crate::ledger::run_settings(
        a.has("MaxAttempts").then(|| a.int_or("MaxAttempts", 0)).transpose()?,
        a.has("DshRunCap").then(|| a.int_or("DshRunCap", 0)).transpose()?,
    ) {
        Ok(settings) => settings,
        Err(error) => {
            crate::util::emit_err(&format!("zt-digest prepare: {error}"));
            return Ok(2);
        }
    };
    // The workflow modules pass the switches as JSON text; a hand-run prepare may name a file.
    let declared=if a.has("RunOptions") {Some(crate::canon::read_json_arg(&a.str("RunOptions"))?)}else{None};
    // -Extend (the owner, 2026-11-10): digest only what an earlier digest of this book left out, into its tree.
    let extension = if a.has("Extend") { Some(extend::Earlier::read(&a.str("Extend"), &key)?) } else { None };
    let declared = match &extension { Some(_) => Some(extend::run_options(declared.as_ref())?), None => declared };
    let run_options=if variant.is_empty(){Value::Null}else{crate::ledger::run_options(&variant,no_figures,declared.as_ref())?};
    let scripts = scripts_dir();

    // --- Chinese-only blocks ---
    let source_bytes=std::fs::read(&source).with_context(||format!("Cannot find path '{source}' because it does not exist."))?;
    let source_file_hash=crate::canon::sha256_hex(&source_bytes);
    let source_hash=if variant.is_empty() {String::new()} else {source_file_hash.clone()};
    if !variant.is_empty() {std::str::from_utf8(&source_bytes).context("prepared-run source must be valid UTF-8")?;}
    let raw=String::from_utf8_lossy(&source_bytes);
    let raw=raw.strip_prefix('\u{FEFF}').unwrap_or(&raw).replace("\r\n","\n");
    drop(source_bytes);
    // A source given as a file takes the same range rule as a resolved Work (the owner, 2026-11-10): the digest runs
    // through every appendix, and an end heading or a skip that would leave one out is refused.
    if resolved.is_none() {
        let given = |name: &str| a.has(name).then(|| a.str(name));
        (start, end, skip_headings) = resolve::source_range(&raw, &source, given("StartHeading"), given("EndHeading"), given("SkipHeadings"), a.str("Variant").eq_ignore_ascii_case("math"))?;
    }
    if file_id == 0
        && let Some(id) = figures::file_id_in_path(&source)
    {
        file_id = id;
    }
    let mut figure_map: CiMap<Figure> = CiMap::new();
    if file_id != 0 && !no_figures {
        figure_map = figures::book_figures(&raw, file_id, min_figure_bytes)?;
    }
    // A Chinese block that does not cover its English (a note mark or a late number lost, far too few Han characters,
    // an ellipsis of its own) is a cut translation: the digest reads the Chinese alone and would never see the rest.
    // An operator who read a flagged pair against its English and found it whole (the original text, not a cut)
    // records it in the judgement file of this exact source; only those flags are dismissed.
    let judged = long_lines::judged_dir();
    let (uncovered, dismissed) = long_lines::dismiss_judged(long_lines::uncovered_pairs(&raw), &judged, &source_file_hash)?;
    if !dismissed.is_empty() {
        crate::util::emit_err(&format!("zt-digest prepare: {} coverage flags judged original by hand ({}): lines {:?}", dismissed.len(), judged.join(format!("{source_file_hash}.json")).display(), dismissed));
    }
    if !uncovered.is_empty() {
        let shown: Vec<String> = uncovered.iter().take(20).map(|(line, faults)| format!("line {line} ({})", faults.join("; "))).collect();
        bail!(
            "{} Chinese blocks of {source} do not cover their English: {}{}; read each against its English: retranslate a cut with a pdf-ocr-bilingual fill round (fillOnly), and record a pair that renders the original text as {{\"line\",\"verdict\":\"original\",\"reason\"}} in {}",
            uncovered.len(),
            shown.join(", "),
            if uncovered.len() > 20 { ", ..." } else { "" },
            judged.join(format!("{source_file_hash}.json")).display()
        );
    }
    // The converter's OCR of each image reaches no writer: the explanation stands in its place.
    let kept = chinese_blocks(&figures::strip_converter_blocks(&raw), &figure_map);

    // --- units and groups ---
    let skip: Vec<String> = skip_headings.split(',').map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect();
    let empty = if resolved.is_some() {
        format!(
            "the start heading \"{start}\" is not in the Chinese text of {source} (the bilingual filter drops an English-only heading whose next block is its translation); pass -StartHeading with a heading of the Chinese text"
        )
    } else {
        format!("no heading \"{start}\" found in {source}")
    };
    let staged = match &extension {
        None => staged_sections(&kept, &start, &end, &skip, min_unit_chars, &empty)?,
        Some(earlier) => {
            let rest = extend::units(&kept, earlier, &start, &end, &skip)?;
            let from = rest[0].heading.clone();
            stage_units(rest, &from, &end, min_unit_chars, &empty)?
        }
    };
    // A group n is anchored at the top-line Card `key/n`: an extension numbers its groups after the live tree's
    // last top-line Card (brandimarti2026reorganizing 11, becker2025division 10, hansen2021demand 9).
    let first_group = match &extension {
        None => 1,
        Some(_) => {
            if held.is_none() {
                held = Some(crate::zt::start()?);
            }
            let z = held.as_mut().context("no zt mcp process for the Literature tree")?;
            let tree = z.call("get_tree", json!({ "tree": key })).with_context(|| format!("-Extend: the Literature tree {key} cannot be read"))?;
            extend::first_group(&tree, &key)?
        }
    };
    let merged = staged.merged;
    let groups = group_units(&merged, max_units, max_chars, by_chapter);

    for dir in ["groups", "sections", "notes"] {
        let path = join_path(&out, dir);
        std::fs::create_dir_all(&path).with_context(|| format!("failed to make {path}"))?;
        for entry in std::fs::read_dir(&path)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if entry.file_type().is_ok_and(|t| t.is_file()) && name.ends_with(".md") {
                std::fs::remove_file(entry.path())?;
            }
        }
    }
    let staging = ps::full_name(&out);

    // The chapter endnotes stand outside the digest range: read-only reference text for the
    // groups and model context packs, never a group or a Card (design 11.6, R310/R311).
    let chapter_titles: Vec<String> = merged.iter().map(|unit| unit.chapter.clone()).collect::<Vec<_>>().into_iter().fold(Vec::new(), |mut list, chapter| {
        if list.last() != Some(&chapter) {
            list.push(chapter);
        }
        list
    });
    let chapter_titles = chapter_titles.into_iter().filter(|chapter| !chapter.is_empty()).collect::<Vec<_>>();
    let notes = notes::extract(
        &raw,
        &source,
        &staging,
        &chapter_titles,
        &start,
        &end,
        &notes::Options { title: title.clone(), max_chars: note_max_chars, skip: skip_headings.split(',').map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect() },
    )?;
    // The preparation's own notes faults go into the same retained source-fault record the
    // architects add to, so the person who keeps the Scholar Archive reads one report.
    let identity = crate::faults::Identity {
        path: source.clone(),
        file_id,
        sha256: source_file_hash.clone(),
        lines: raw.split('\n').map(str::to_string).collect(),
    };
    let source_report = crate::faults::record_preparation(&staging, &identity, &notes.faults)?;

    // The book stays on disk: one file per unit plus an index. A resolved run that found no
    // back matter has no end heading, so its header names only the start.
    for (name, text) in &staged.files {
        write(&join_path(&staging, &format!("sections\\{name}")), text)?;
    }
    write(&join_path(&staging, "book.zh.md"), &staged.book)?;
    // An extension reuses the book's Term list: its writers read the earlier run's table, which the group file
    // names as this staging's `terms.md`.
    if let Some(earlier) = &extension {
        let table = join_path(&earlier.staging, "terms.md");
        let text = read_raw(&table).with_context(|| format!("-Extend: the earlier staging holds no term table {table}"))?;
        write(&join_path(&staging, "terms.md"), &text)?;
    }
    // The tables the digest does not stage (after the end heading, in a skipped section) stay
    // readable for an empirical model's brief, never as a section of their own.
    let back = back_matter(&kept, &start, &end, &skip);
    if !crate::model::tables::extract(&back, BACK_MATTER).is_empty() {
        write(&join_path(&staging, BACK_MATTER), &back)?;
    }
    let unit_file: Vec<String> = (0..merged.len()).map(|u| format!("s{:02}.md", u + 1)).collect();

    // Which other units each group should look at first, so its run needs fewer searches.
    let mut unit_group: HashMap<String, usize> = HashMap::new();
    for (g, members) in groups.iter().enumerate() {
        for &u in members {
            unit_group.insert(ci(&unit_file[u]), first_group + g);
        }
    }
    let documents: Vec<(String, String)> = merged.iter().enumerate().map(|(u, unit)| (unit_file[u].clone(), unit.text.clone())).collect();
    let section_model = Relatedness::new(&documents, 150);

    let documents_line = match &resolved {
        Some(resolved) => resolved.documents.clone(),
        None => if file_id != 0 { figures::document_line(file_id)? } else { String::new() },
    };
    let index_path = join_path(&staging, "sections\\index.md");
    let mut manifest = Map::new();
    manifest.insert("citation_key".into(), json!(key));
    manifest.insert("book_title".into(), json!(title));
    manifest.insert("staging".into(), json!(staging));
    manifest.insert("shared_prefix".into(), json!(join_path(&staging, "shared-prefix.md")));
    manifest.insert("link_prefix".into(), json!(join_path(&staging, "link-prefix.md")));
    manifest.insert("book".into(), json!(join_path(&staging, "book.zh.md")));
    manifest.insert("index".into(), json!(index_path));
    manifest.insert("source".into(), json!(source));
    manifest.insert("source_sha256".into(), json!(source_file_hash));
    manifest.insert("groups".into(), json!([]));
    manifest.insert("file_id".into(), json!(file_id));
    manifest.insert("figures".into(), json!(figure_map.len()));
    manifest.insert("figures_file".into(), json!(join_path(&staging, "figures.json")));
    manifest.insert("documents".into(), json!(documents_line));
    manifest.insert("notes".into(), notes.summary.clone());
    if let Some(earlier) = &extension {
        manifest.insert("extends".into(), earlier.record(first_group));
    }
    // The resolution was frozen (and persisted with every excluded section) before this
    // staging folder held any group work.
    if let Some(resolved) = &resolved {
        manifest.insert("preparation".into(), json!(resolved.preparation));
        manifest.insert("book_resolution".into(), resolved.summary.clone());
    }
    manifest.insert("source_faults".into(), json!({
        "store": source_report["store"].clone(),
        "report": source_report["report"].clone(),
    }));

    // Every kept figure with its labels: the model compiler hands a part the figure its plan names.
    let mut listed: Vec<(String, Figure)> = figure_map.iter().map(|(k, f)| (k.clone(), f.clone())).collect();
    ps::ps_sort(&mut listed, |a, b| culture_cmp(&s(&a.1.path), &s(&b.1.path)));
    let figure_list: Vec<Value> = listed
        .iter()
        .map(|(name, f)| json!({ "name": name, "labels": f.labels, "alt": f.alt, "line": f.line, "sha256": f.sha256, "path": f.path, "explanation": f.explanation, "cite": f.cite }))
        .collect();
    // `explained`: this preparation left the converter's blocks out, so a reconstruction does too.
    write(&join_path(&staging, "figures.json"), &ps::json_pretty(&json!({ "file_id": file_id, "explained": true, "figures": figure_list })))?;

    let mut outline = String::new();
    let mut all_candidates: Vec<Value> = Vec::new();
    let mut index = String::new();
    index.push_str(&format!("# 全书索引：《{title}》{NL}{NL}"));
    index.push_str(&format!("每个小节文件位于 `{staging}\\sections\\`；全书合并文本为 `{staging}\\book.zh.md`；双语原文（只读）为 `{source}`。{NL}{NL}"));
    index.push_str(&format!("| 文件 | 字数 | 组 | 锚点卡片 | 章 | 小节 |{NL}|---|---|---|---|---|---|{NL}"));
    let mut group_entries: Vec<Value> = Vec::new();
    for (g, members) in groups.iter().enumerate() {
        let n = first_group + g;
        let id = format!("g{n:02}");
        let headings: Vec<String> = members.iter().flat_map(|&u| merged[u].headings.clone()).collect();
        let text: String = members.iter().map(|&u| merged[u].text.as_str()).collect();
        let file = join_path(&staging, &format!("groups\\{id}.md"));
        let anchor = format!("{key}/{n}");
        let owned = join_path(&staging, &format!("owned-{id}.txt"));
        let sections: Vec<String> = members.iter().map(|&u| unit_file[u].clone()).collect();
        let chapter = merged[members[0]].chapter.clone();
        for &u in members {
            index.push_str(&format!(
                "| `{}` | {} | {n} | `{anchor}` | {} | {} |{NL}",
                unit_file[u],
                len16(&merged[u].text),
                merged[u].chapter,
                merged[u].headings.join("；")
            ));
        }
        let mut found: Vec<String> = Vec::new();
        for section in &sections {
            found.extend(section_model.find(section, 3, |other| unit_group.get(&ci(other)) == Some(&n)));
        }
        let related: Vec<String> = ps::select_unique(found)
            .into_iter()
            .take(4)
            .map(|f| {
                let u = unit_file.iter().position(|x| eq(x, &f)).unwrap_or(0);
                let in_group = unit_group.get(&ci(&f)).copied().unwrap_or(0);
                format!("`{f}`（第 {in_group} 组，锚点 `{key}/{in_group}`）{}", merged[u].headings.join("；"))
            })
            .collect();
        // Event candidates: the lines of this group's sections that name a year. The run decides
        // which are real events; a hypothetical example in a model is none.
        let mut candidates: Vec<Value> = Vec::new();
        for &u in members {
            event_candidates(&merged[u], &unit_file[u], n, max_event_candidates, &mut candidates);
        }
        let event_lines = if candidates.is_empty() {
            "  - （没有）".to_string()
        } else {
            candidates.iter().map(|c| format!("  - `{}` {}", s(&c["src"]), s(&c["text"]))).collect::<Vec<_>>().join("\n")
        };
        all_candidates.extend(candidates);
        let src_log = join_path(&staging, &format!("src-{id}.txt"));
        let events = if no_event_candidates { String::new() } else { format!("- 事件候选（本组小节中写出年份的句子；由你判断哪些是真实事件）：\n{event_lines}\n") };
        // The script's here-string: its lines end as the script file's did (CRLF).
        let head = [
            format!("# 你的组：第 {n} 组"),
            String::new(),
            format!("- 锚点卡片：`{anchor}`"),
            format!("- 章节：{chapter}；小节：{}（文件 {}，原文附在下面）", headings.join("；"), sections.join("、")),
            format!("- 用词最接近的其他小节（先看这些）：{}", related.join("；")),
            format!("- 写入命令：`... | zt-digest call - -Log \"{owned}\" -SrcLog \"{src_log}\"`（只写本书的文献树）"),
            format!("- SELF-CHECK: `zt-check --cards \"{anchor}\" --log \"{owned}\" --book {key}`"),
            format!("- 现有文献卡片快照：`{staging}\\snapshot-{id}.md`（本组启动时生成）"),
            format!("- 全书索引：`{index_path}`"),
            format!("- 本书术语表：`{staging}\\terms.md`（存在时先读它，按它用词）"),
            events,
            "## 你的小节原文".to_string(),
            String::new(),
        ]
        .join(NL);
        // The chapter's own endnotes: read-only reference text, and the chapter's missing notes
        // stay visible. A group of a chapter without notes carries no block.
        let notes_block = notes
            .record(&chapter)
            .and_then(|record| notes::reference_block(&record, &source))
            .unwrap_or_default();
        // A DeepSeek read shows 2,000 characters of a line: long lists and tables are broken, and a line that still
        // reaches REFUSE_AT is refused (proposal P1, R5).
        let group_text = long_lines::wrap_long(&format!("{head}{text}{notes_block}"));
        let longest = long_lines::longest_line(&group_text);
        if longest >= long_lines::REFUSE_AT {
            bail!(
                "groups\\{id}.md would hold a line of {longest} characters with no safe break; a DeepSeek read stops at {} (nothing staged for it)",
                long_lines::READ_LIMIT
            );
        }
        write(&file, &group_text)?;
        outline.push_str(&format!("- 第 {n} 组 `{anchor}`：{chapter} | {}{NL}", headings.join("；")));
        group_entries.push(json!({
            "n": n, "id": id, "anchor": anchor, "chapter": chapter, "headings": headings,
            "sections": sections, "chars": len16(&text), "file": file,
            "notes": notes.record(&chapter).map(|record| json!({
                "chapter_id":record["chapter_id"].clone(),
                "files":record["files"].as_array().map(|files| files.iter().map(|f| f["path"].clone()).collect::<Vec<_>>()).unwrap_or_default(),
                "note_ids":record["note_ids"].clone(),
                "missing":record["missing"].clone(),
            })).unwrap_or(Value::Null),
        }));
    }
    manifest.insert("groups".into(), Value::Array(group_entries));
    write(&index_path, &index)?;
    write(&join_path(&staging, "events.json"), &ps::json_pretty(&Value::Array(all_candidates.clone())))?;
    manifest.insert("event_candidates".into(), json!(all_candidates.len()));

    let outline = outline.trim_end().to_string();
    for (files, target) in [(instructions.as_str(), "shared_prefix"), ("dsh-link-instructions.zh.md", "link_prefix")] {
        let prefix = build_prefix(
            &scripts,
            files,
            &[
                ("{{KEY}}", &key),
                ("{{TITLE}}", &title),
                ("{{HELPER}}", "zt-digest call"),
                ("{{STAGING}}", &staging),
                ("{{INDEX}}", &index_path),
                ("{{SOURCE}}", &source),
                ("{{OUTLINE}}", &outline),
            ],
        )?;
        write(&s(&manifest[target]), &prefix)?;
    }

    // --- agent Literature tree ---
    if apply {
        if held.is_none() {
            held = Some(crate::zt::start()?);
        }
        let z = held.as_mut().context("no zt mcp process for the Literature tree")?;
        let archive=if !variant.is_empty() {
            z.archive_view()?["archive_identity"].clone()
        } else {Value::Null};
        let probe = calls::run(z,&[json!({ "tool": "get_card", "arguments": { "at": key } })], &mut calls::Options::new())?;
        let exists = probe.1.is_none();
        if exists && extension.is_none() {
            bail!("Literature tree {key} already exists; delete it or choose another key.");
        }
        if !exists && extension.is_some() {
            bail!("-Extend: the Literature tree {key} does not exist; an extension continues an existing tree");
        }
        // An extension continues the existing tree: it creates no root, only its own group anchors.
        let root = extension.is_none().then(|| {
            let body = if documents_line.is_empty() { "（全书索引待整理。）".to_string() } else { format!("（全书索引待整理。）\n\n{documents_line}") };
            let mut root = json!({ "workspace": "agent", "bibtex": bibtex, "body": body });
            if let Some(literature_type) = literature_type_of(&variant) {
                root["literature_type"] = json!(literature_type);
            }
            root
        });
        let setup = setup_calls(&key, root, &ps::each(&manifest["groups"]));
        write(&join_path(&staging, "setup-calls.json"), &ps::json_pretty(&Value::Array(setup.clone())))?;
        if !variant.is_empty() {
            let options=json!({"book_title":title,"bibtex_sha256":crate::canon::sha256_hex(bibtex.as_bytes()),"start_heading":start,"end_heading":end,"skip_headings":skip_headings,"max_chars":max_chars,"max_units":max_units,"min_unit_chars":min_unit_chars,"min_figure_bytes":min_figure_bytes,"max_event_candidates":max_event_candidates,"instructions":instructions,"no_event_candidates":no_event_candidates,"no_figures":no_figures,"run_options":run_options});
            let mut options = options;
            if by_chapter {
                options["group_by"] = json!("chapter");
            }
            if a.flag("ModelMap") {
                options["model_map"] = json!(true);
            }
            let mut contract = run_contract(&manifest, &variant, &source_hash, options, archive)?;
            contract["settings"] = settings.clone();
            manifest.insert("run_contract".into(), contract);
            write(
                &join_path(&staging, "manifest.json"),
                &ps::json_pretty(&Value::Object(manifest)),
            )?;
            // The report was rendered before the manifest existed; render it once more so the
            // file the person reads names the book.
            crate::faults::render(&staging, &identity)?;
            crate::ledger::prepare_setup(&staging, z)?;
            let complete = crate::util::read_json(join_path(&staging, "manifest.json"))?;
            emit(&complete)?;
            return Ok(0);
        }
        let (done, failure) = calls::run(z, &setup, &mut calls::Options::new())?;
        let mut lines: Vec<String> = done.into_iter().map(|d| d.line).collect();
        if let Some(failure) = failure {
            lines.extend(failure.lines());
            bail!("zt setup failed: {}", lines.join(" | "));
        }
        manifest.insert("created".into(), json!(lines));
    }

    let manifest = Value::Object(manifest);
    write(&join_path(&staging, "manifest.json"), &ps::json_pretty(&manifest))?;
    // The report was rendered before the manifest existed; render it once more so the file the
    // person reads names the book.
    crate::faults::render(&staging, &identity)?;
    emit(&manifest)?;
    Ok(0)
}

// --- prepare-link ---------------------------------------------------------------------------------

/// A hashtable keyed by address (`@{}`: case ignored).
struct ByAddress<V>(HashMap<String, V>);

impl<V> ByAddress<V> {
    fn new() -> Self {
        Self(HashMap::new())
    }
    fn get(&self, k: &str) -> Option<&V> {
        self.0.get(&ci(k))
    }
    fn set(&mut self, k: &str, v: V) {
        self.0.insert(ci(k), v);
    }
}

/// The digest state of every prepared group, read from the staging folder's own ledger (#92).
/// The Literature type a digest variant declares for the tree it creates.
fn literature_type_of(variant: &str) -> Option<&'static str> {
    match variant {
        "econ" => Some("economics"),
        "history" => Some("history"),
        "math" => Some("mathematics"),
        _ => None,
    }
}

/// `None` when the folder holds no ledger (a preparation with no declared variant): such a folder
/// can only offer its write receipts. A folder with a ledger names the exact state of each group's
/// `digest/gNNN@R` unit, so a group that never completed is refused instead of guessed.
fn digest_states(staging: &str) -> Result<Option<std::collections::BTreeMap<i64, String>>> {
    let path = join_path(staging, "ledger.sqlite3");
    if !Path::new(&path).exists() {
        return Ok(None);
    }
    let conn = rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("open the prepared ledger {path}"))?;
    let mut statement = conn.prepare("SELECT id,state FROM units WHERE layer='digest'")?;
    let rows = statement.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut revisions: std::collections::BTreeMap<i64, (i64, String)> = std::collections::BTreeMap::new();
    for row in rows {
        let (id, state) = row?;
        let Some(rest) = id.strip_prefix("digest/g") else { continue };
        let Some((number, revision)) = rest.split_once('@') else { continue };
        let (Ok(number), Ok(revision)) = (number.parse::<i64>(), revision.parse::<i64>()) else { continue };
        let entry = revisions.entry(number).or_insert((revision, state.clone()));
        if revision > entry.0 {
            *entry = (revision, state);
        }
    }
    Ok(Some(revisions.into_iter().map(|(number, (_, state))| (number, state)).collect()))
}

fn link_stagings(argv: &[String]) -> Result<(Args, Vec<String>, bool)> {
    let params = ["Staging", "TitleChars", "Stagings", "StagingsFile", "SharedDir"];
    let args = Args::parse(&util::bind_positional(argv, &params)?, &params, &["Brief"])?;
    let batch = args.has("Stagings") || args.has("StagingsFile");
    if !batch {
        let staging = mandatory(&args, "Staging")?;
        return Ok((args, vec![staging], false));
    }
    if args.has("Staging") || (args.has("Stagings") && args.has("StagingsFile")) {
        bail!("choose one of -Staging, -Stagings, or -StagingsFile");
    }
    let stagings: Vec<String> = if args.has("StagingsFile") {
        let raw = read_raw(&mandatory(&args, "StagingsFile")?)?;
        let raw = raw.trim_start_matches('\u{feff}').trim();
        if raw.starts_with('[') {
            serde_json::from_str(raw).context("-StagingsFile must contain an array of paths")?
        } else {
            raw.lines().map(str::trim).filter(|path| !path.is_empty()).map(str::to_owned).collect()
        }
    } else {
        args.str("Stagings").split(',').map(str::trim).map(str::to_owned).collect()
    };
    if stagings.is_empty() || stagings.iter().any(|path| path.trim().is_empty()) {
        bail!("prepare-link requires at least one nonempty staging path");
    }
    Ok((args, stagings, true))
}

fn render_link_catalogue(details: &[Value], title_chars: usize) -> String {
    let mut text = String::new();
    text.push_str("# 全部卡片快照（地址与标题；[模型] 为模型卡，[模型·假设] 等为模型分卡，[事件] 为事件卡）");
    text.push_str(NL);
    text.push_str(NL);
    for workspace in ["agent", "human"] {
        text.push_str(if workspace == "agent" { "## 代理工作区" } else { "## 人类工作区（只读，可链接）" });
        text.push_str(NL);
        let mut trees: Vec<&Value> = details.iter().filter(|t| eq(&s(&t["workspace"]), workspace)).collect();
        ps::ps_sort(&mut trees, |a, b| culture_cmp(&s(&a["zone"]), &s(&b["zone"])).then_with(|| culture_cmp(&s(&a["tree"]), &s(&b["tree"]))));
        for tree in trees {
            for card in snapshot::sorted_cards(tree) {
                text.push_str(&snapshot::card_line(&card, title_chars));
                text.push_str(NL);
            }
        }
        text.push_str(NL);
    }
    text
}

struct SharedLinkCatalogue {
    path: PathBuf,
    sha256: String,
}

impl SharedLinkCatalogue {
    fn publish(shared: &Path, text: &str) -> Result<Self> {
        let sha256 = crate::canon::sha256_hex(text.as_bytes());
        std::fs::create_dir_all(shared)?;
        let path = shared.canonicalize()?.join(format!("cards-all-{sha256}.md"));
        if !path.try_exists()? {
            let mut file = tempfile::NamedTempFile::new_in(shared)?;
            std::io::Write::write_all(&mut file, text.as_bytes())?;
            if let Err(error) = file.persist_noclobber(&path)
                && error.error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(error.error.into());
            }
        }
        if crate::canon::sha256_hex(&std::fs::read(&path)?) != sha256 {
            bail!("shared catalogue SHA-256 mismatch for {}", path.display());
        }
        Ok(Self { path, sha256 })
    }

    fn stage(&self, destination: &Path, text: &str) -> Result<()> {
        let parent = destination.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
        match tempfile::Builder::new().make_in(parent, |temporary| std::fs::hard_link(&self.path, temporary)) {
            Ok(link) => util::replace_file_retry(link.path(), destination),
            // A staging directory on another volume needs its own atomic copy.
            Err(_) => util::write_atomic(destination, text),
        }
    }

    fn evidence(&self) -> Value {
        json!({"path":self.path,"sha256":self.sha256})
    }
}

struct LinkBook {
    staging: String,
    key: String,
    manifest: Value,
    groups: Vec<Value>,
    states: Option<BTreeMap<i64, String>>,
    owners: Vec<link_gap::Group>,
    all_owned_and_anchors: Vec<String>,
    owned_keys: HashSet<String>,
}

fn link_book(staging: String, manifest: Value, candidate_labels: &ByAddress<String>) -> Result<LinkBook> {
    let key = s(&manifest["citation_key"]);
    let groups = link_groups(ps::each(&manifest["groups"]).into_iter().cloned().collect());
    let states = digest_states(&staging)?;
    // --- ownership: the group's own receipts, and its anchor. Nothing is inferred ---
    let mut owners: Vec<link_gap::Group> = Vec::new();
    for group in &groups {
        let n = ps::int(&group["n"])?;
        let id = s(&group["id"]);
        let log = join_path(&staging, &format!("owned-{id}.txt"));
        let mut owned = vec![s(&group["anchor"])];
        if Path::new(&log).exists() {
            for line in crate::ledger::read_manifest_text(&log)?.lines() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if candidate_labels.get(line).is_none() {
                    bail!("incomplete prepare-link input: the receipt of group {n} names the missing Card `{line}`");
                }
                if !owned.iter().any(|at| eq(at, line)) {
                    owned.push(line.to_string());
                }
            }
        }
        owners.push(link_gap::Group { n, id, anchor: s(&group["anchor"]), owned });
    }
    let all_owned_and_anchors: Vec<String> = owners.iter()
        .flat_map(|group| group.owned.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let owned_keys: HashSet<String> = all_owned_and_anchors.iter().map(|at| ps::key(at)).collect();
    Ok(LinkBook { staging, key, manifest, groups, states, owners, all_owned_and_anchors, owned_keys })
}

struct LinkRankInput {
    address: String,
    title: String,
    use_body: bool,
}

struct LinkCorpus {
    identity: Value,
    revision: u64,
    rows: Vec<Value>,
}

fn read_link_corpus(mut fetch: impl FnMut(Value) -> Result<Value>) -> Result<LinkCorpus> {
    let mut view = None;
    let mut cursor: Option<String> = None;
    let mut seen_cursors = HashSet::new();
    let mut card_ids = HashSet::new();
    let mut addresses = HashSet::new();
    let mut rows = Vec::new();
    loop {
        let mut page = fetch(json!({"profile":"link_corpus","cursor":cursor,
            "max_rows":4096,"max_bytes":8388608}))?;
        anyhow::ensure!(page["schema"] == 1 && page["profile"] == "link_corpus",
            "invalid link_corpus schema or profile");
        let identity = &page["archive_identity"];
        anyhow::ensure!(identity["id"].as_str().is_some_and(|id| !id.is_empty())
            && identity["path"].as_str().is_some_and(|path| !path.is_empty()),
            "missing link_corpus archive identity");
        let revision = page["archive_revision"].as_u64().context("missing link_corpus revision")?;
        let total = page["total"].as_u64().context("missing link_corpus total")?;
        let (expected_identity, expected_revision, expected_total) =
            view.get_or_insert_with(|| (identity.clone(), revision, total));
        anyhow::ensure!(identity == &*expected_identity && revision == *expected_revision,
            "incomplete link_corpus: changing read view between pages");
        anyhow::ensure!(total == *expected_total, "link_corpus total changed between pages");
        let batch = page.get_mut("rows").and_then(Value::as_array_mut)
            .map(std::mem::take).context("missing link_corpus rows")?;
        anyhow::ensure!(page["returned"].as_u64() == Some(batch.len() as u64),
            "link_corpus returned count differs from rows");
        for row in &batch {
            let id = row["card_id"].as_str().filter(|id| !id.is_empty()).context("missing link_corpus card_id")?;
            let address = row["address"].as_str().filter(|at| !at.is_empty()).context("missing link_corpus address")?;
            anyhow::ensure!(card_ids.insert(id.to_owned()), "duplicate card_id in link_corpus: {id}");
            anyhow::ensure!(addresses.insert(ps::key(address)), "duplicate live address in link_corpus: {address}");
            for field in ["tree", "workspace", "kind", "title", "type", "content"] {
                anyhow::ensure!(row[field].is_string(), "missing link_corpus {field} for {address}");
            }
        }
        let empty_page = batch.is_empty();
        rows.extend(batch);
        match page.get("next_cursor") {
            Some(Value::Null) => {
                anyhow::ensure!(page["complete"] == true, "incomplete final page of link_corpus");
                anyhow::ensure!(rows.len() as u64 == total, "link_corpus final total differs from rows");
                break;
            }
            Some(Value::String(next)) if !next.is_empty() => {
                anyhow::ensure!(seen_cursors.insert(next.clone()), "link_corpus cursor loop: {next}");
                anyhow::ensure!(page["complete"] == false && !empty_page && (rows.len() as u64) < total,
                    "inconsistent continuation page of link_corpus");
                cursor = Some(next.clone());
            }
            _ => bail!("missing or invalid link_corpus next_cursor"),
        }
    }
    let (identity, revision, _) = view.unwrap();
    rows.sort_by(|a, b| {
        a["tree"].as_str().cmp(&b["tree"].as_str())
            .then_with(|| a["address"].as_str().cmp(&b["address"].as_str()))
    });
    Ok(LinkCorpus { identity, revision, rows })
}

fn index_corpus_row(builder: &mut CompactRelatednessBuilder, row: Value) {
    let (address, document) = corpus_rank_document(&row);
    builder.push_doc(address, &document);
}

fn corpus_rank_document(row: &Value) -> (String, String) {
    let title = row["title"].as_str().unwrap();
    let content = row["content"].as_str().unwrap();
    (s(&row["address"]), format!("{title} {title} {content}"))
}

fn index_link_card(
    builder: &mut CompactRelatednessBuilder,
    bodies: &mut BTreeMap<String, Value>,
    owned_keys: &HashSet<String>,
    input: LinkRankInput,
    card: Value,
) {
    let LinkRankInput { address, title, use_body } = input;
    let content = &card[if use_body { "body" } else { "excerpt" }];
    let content = content.as_str().map(std::borrow::Cow::Borrowed)
        .unwrap_or_else(|| std::borrow::Cow::Owned(s(content)));
    let address_key = ps::key(&address);
    builder.push_doc(address, &format!("{title} {title} {content}"));
    if owned_keys.contains(&address_key) {
        retain_link_body(bodies, address_key, card);
    }
}

fn retain_link_body(bodies: &mut BTreeMap<String, Value>, address_key: String, card: Value) {
    if let Value::Object(mut fields) = card {
        fields.retain(|field, _| matches!(field.as_str(),
            "address" | "kind" | "type" | "term" | "facet" | "tree" | "title" | "excerpt"
            | "body" | "restatement" | "parent" | "parent_address" | "edge" | "links" | "kinds"
        ));
        bodies.insert(address_key, Value::Object(fields));
    }
}

/// Prepare receipt-owned semantic gaps (§5.5, #110) against one Literature catalogue.
pub fn link_cli(argv: &[String]) -> Result<i32> {
    let _timing = crate::zt::timing("prepare-link");
    let (args, stagings, batch) = link_stagings(argv)?;
    let title_chars = args.int_or("TitleChars", 40)?.max(0) as usize;
    let brief = args.flag("Brief");
    if batch {
        // A plain staging path is visible to the CLI's box-pin parser. Paths inside a list are not.
        let paths: Vec<_> = stagings.iter().flat_map(|path| ["-Staging".to_owned(), path.clone()]).collect();
        let cwd = std::env::current_dir()?;
        if let Some(pin) = zt_check::mcp::boxpin::find(&paths, Some(&cwd))?
            && !std::env::var("ZT_CONFIG_DIR").is_ok_and(|active| zt_check::mcp::boxpin::same(&active, &pin.config))
        {
            bail!("boxpin mismatch: batch staging {} requires ZT_CONFIG_DIR {}", pin.file.display(), pin.config);
        }
    }
    let mut manifests = Vec::new();
    for staging in stagings {
        let manifest = ps::parse_json(&read_raw(&join_path(&staging, "manifest.json"))?)?;
        manifests.push((staging, manifest));
    }

    // Apply the destination Lock preflight before publishing any book's Link scope.
    let mut zt = crate::zt::start()?;
    for (staging, manifest) in &manifests {
        let key = s(&manifest["citation_key"]);
        if let Some(refusal) = preflight_book_lock(&mut zt, "prepare-link", "plan", &key, false)? {
            return crate::lockcheck::stop("prepare-link", &refusal);
        }
        crate::ledger::drain_pending_if_any(Path::new(staging))?;
    }

    let opening_view = batch.then(|| zt.archive_view()).transpose()?;
    let corpus = if zt.supports_corpus_export() {
        Some(read_link_corpus(|args| zt.call("export_corpus", args))?)
    } else {
        None
    };
    let (details, revision) = if let Some(corpus) = &corpus {
        (link_gap::corpus_catalogue(&corpus.rows), corpus.revision)
    } else {
        let details = snapshot::read_literature_trees(&mut zt)?;
        let revision = details.first().and_then(|tree| tree["archive_revision"].as_u64())
            .context("incomplete prepare-link input: changing view between titles and Card bodies")?;
        (details, revision)
    };
    let text = render_link_catalogue(&details, title_chars);
    let mut ranking_inputs = Vec::new();
    let mut candidate_labels = ByAddress::new();
    let mut agent_cards = HashSet::new();
    for tree in &details {
        for card in tree["cards"].as_array().into_iter().flatten() {
            let address = s(&card["address"]);
            let title = s(&card["title"]);
            let non_topic = !eq(&s(&card["kind"]), "topic");
            let use_body = eq(&s(&card["workspace"]), "agent") && non_topic;
            if eq(&s(&tree["workspace"]), "agent") && non_topic {
                agent_cards.insert(ps::key(&address));
            }
            candidate_labels.set(&address, format!("{} {}", snapshot::mark(card), snapshot::cut(&title, title_chars)));
            if corpus.is_none() {
                ranking_inputs.push(LinkRankInput { address, title, use_body });
            }
        }
    }
    let corpus_count = corpus.as_ref().map_or(ranking_inputs.len(), |corpus| corpus.rows.len());
    if candidate_labels.0.len() != corpus_count {
        bail!("read {} of {corpus_count} required Cards", candidate_labels.0.len());
    }
    let books = manifests.into_iter().map(|(staging, manifest)| {
        link_book(staging, manifest, &candidate_labels)
    }).collect::<Result<Vec<_>>>()?;
    let targets: Vec<_> = books.iter().flat_map(|book| book.all_owned_and_anchors.iter().cloned())
        .collect::<BTreeSet<_>>().into_iter().collect();
    let owned_keys: HashSet<_> = books.iter().flat_map(|book| book.owned_keys.iter().cloned()).collect();
    let links_view = zt.list_links_for(&targets, Some(revision))?;
    let archive_identity = links_view["archive_identity"].clone();
    if corpus.as_ref().is_some_and(|corpus| corpus.identity != archive_identity) {
        bail!("incomplete prepare-link input: changing read view between corpus and relationships");
    }
    if opening_view.is_some_and(|view| {
        view["archive_revision"].as_u64() != Some(revision) || view["archive_identity"] != archive_identity
    }) {
        bail!("incomplete prepare-link input: changing read view before the gap scope is read");
    }
    let mut register_views = Vec::new();
    for workspace in ["agent", "human"] {
        let view = zt.call("get_register", json!({"workspace": workspace, "entry_offset": 0, "entry_limit": 1}))?;
        if (batch || corpus.is_some())
            && (view["archive_revision"].as_u64() != Some(revision) || view["archive_identity"] != archive_identity) {
            bail!("incomplete prepare-link input: changing view while the register is read");
        }
        register_views.push(view);
    }
    let archive = link_gap::Archive::from_views(&details, &links_view, &register_views)?;
    drop(details);
    drop(links_view);
    drop(register_views);

    let mut bodies = BTreeMap::new();
    let mut builder = CompactRelatednessBuilder::default();
    if let Some(corpus) = corpus {
        if !targets.is_empty() {
            let (owned, identity) = zt.cards_with_identity(&targets, "text")?;
            if owned.archive_revision != revision || identity.as_ref() != Some(&archive_identity) {
                bail!("incomplete prepare-link input: changing read view while reading owned Cards");
            }
            for card in owned.cards {
                retain_link_body(&mut bodies, ps::key(&s(&card["address"])), card);
            }
        }
        for row in corpus.rows {
            index_corpus_row(&mut builder, row);
        }
    } else {
        let mut card_ids = HashSet::new();
        let mut inputs = ranking_inputs.into_iter();
        loop {
            let chunk: Vec<_> = inputs.by_ref().take(200).collect();
            if chunk.is_empty() {
                break;
            }
            let addresses: Vec<_> = chunk.iter().map(|input| input.address.clone()).collect();
            let (read, identity) = zt.cards_with_identity(&addresses, "text")?;
            if read.archive_revision != revision {
                bail!("incomplete prepare-link input: changing view between titles and Card bodies");
            }
            if identity.as_ref() != Some(&archive_identity) {
                bail!("incomplete prepare-link input: changing read view (archive identity changed across chunks)");
            }
            for (input, card) in chunk.into_iter().zip(read.cards) {
                if ps::key(&s(&card["address"])) != ps::key(&input.address)
                    || !card_ids.insert(s(&card["card_id"]))
                {
                    bail!("incomplete prepare-link input: changing read view (card_id or address changed for `{}`)", input.address);
                }
                index_link_card(&mut builder, &mut bodies, &owned_keys, input, card);
            }
        }
    }
    let (probe, identity) = zt.cards_with_identity(&[], "text")?;
    if probe.archive_revision != revision || identity.as_ref() != Some(&archive_identity) {
        bail!("incomplete prepare-link input: changing view while the gap scope is read");
    }
    let scopes = books.iter().map(|book| {
        let facts = link_book_facts(book, &bodies, &archive, revision);
        link_gap::classify(&facts, &book.owners)
    }).collect::<Result<Vec<_>>>()?;
    let has_gaps = scopes.iter().flatten().any(|scope| !scope.gaps.is_empty());
    let card_model = has_gaps.then(|| builder.finish(80));
    let shared_dir = args.str("SharedDir");
    let shared = (!shared_dir.trim().is_empty())
        .then(|| SharedLinkCatalogue::publish(Path::new(&shared_dir), &text))
        .transpose()?;
    let mut scratch = CompactScratch::default();
    let mut summaries = Vec::new();
    for (book, scopes) in books.into_iter().zip(scopes) {
        let unowned = agent_cards.len() - agent_cards.intersection(&book.owned_keys).count();
        let cards_all = join_path(&book.staging, "cards-all.md");
        if let Some(shared) = &shared {
            shared.stage(Path::new(&cards_all), &text)?;
        } else {
            write(&cards_all, &text)?;
        }
        let mut summary = write_link_book(
            &book, &bodies, revision, &scopes, card_model.as_ref(), &mut scratch, &candidate_labels, &cards_all, unowned, brief,
        )?;
        if let Some(shared) = &shared {
            summary["cards_all"] = shared.evidence();
        }
        if !batch {
            util::print_line(&ps::json_compact(&summary))?;
            return Ok(0);
        }
        summary["staging"] = json!(book.staging);
        summary["key"] = json!(book.key);
        summary["ok"] = json!(true);
        summaries.push(summary);
    }
    util::print_line(&ps::json_compact(&json!({"ok": true, "batch": true, "books": summaries})))?;
    Ok(0)
}

fn link_book_facts(
    book: &LinkBook,
    bodies: &BTreeMap<String, Value>,
    archive: &link_gap::Archive,
    revision: u64,
) -> link_gap::Facts {
    let cards = book.owned_keys.iter().filter_map(|at| Some((at.clone(), bodies.get(at)?.clone()))).collect();
    let links = archive.links.iter().filter(|(_, target)| book.owned_keys.contains(&ps::key(target.trim())))
        .cloned().collect();
    let archive = link_gap::Archive::new(
        links, archive.register.clone(), archive.registers.clone(), archive.literature.clone(), archive.anchors.clone(),
    );
    link_gap::Facts::new(&book.key, cards, archive, revision)
}

/// Replace the Link start's read-only candidate appendix while preserving the prepared gap text.
pub(crate) fn write_link_candidate_appendix(path: &Path, cards: &[Value]) -> Result<()> {
    let original = std::fs::read_to_string(path)
        .with_context(|| format!("read prepared Link document {}", path.display()))?;
    let marker = format!("{NL}{NL}<!-- zt-digest: link candidate appendix -->{NL}");
    let base = original.rsplit_once(marker.as_str()).map_or(original.as_str(), |(base, _)| base);
    let mut text = format!("{base}{marker}## 候选目标正文{NL}");
    // Share the excerpt budget across the group while keeping short sets compact too.
    let excerpt_chars = (24_000 / cards.len().max(1)).clamp(1, 600);
    let mut truncated = false;
    for card in cards {
        let address = card["address"].as_str().context("Link candidate lacks an address")?;
        let title = card["title"].as_str().unwrap_or_default();
        let kind = card["type"].as_str().unwrap_or_default();
        let facet = card["facet"].as_str().unwrap_or_default();
        let label = if facet.is_empty() { kind.to_owned() } else { format!("{kind} · {facet}") };
        text.push_str(&format!("{NL}### `{address}` {title} [{label}]{NL}"));
        let body = card["body"].as_str().unwrap_or_default().trim();
        let cutoff = body.char_indices().nth(excerpt_chars).map(|(offset, _)| offset);
        for line in body[..cutoff.unwrap_or(body.len())].lines() {
            text.push_str(&format!("> {line}{NL}"));
        }
        if cutoff.is_some() {
            text.push_str(&format!("> …{NL}"));
            truncated = true;
        }
    }
    if truncated {
        let args = json!({"addresses":["<候选地址>"],"view":"text"});
        text.push_str(&format!(
            "{NL}带省略号的正文为节选。要读全文，用只读 `get_cards`，参数为 `{args}`。把占位符替换成所需卡片在本节列出的准确地址，每批最多 200 个，并检查 `complete` 和 `missing`。{NL}"
        ));
    }
    if text != original {
        util::write_atomic(path, &text)?;
    }
    Ok(())
}

fn write_link_book(
    book: &LinkBook,
    gap_cards: &BTreeMap<String, Value>,
    revision: u64,
    scopes: &[link_gap::GroupGaps],
    card_model: Option<&CompactRelatedness>,
    scratch: &mut CompactScratch,
    candidate_labels: &ByAddress<String>,
    cards_all: &str,
    unowned: usize,
    brief: bool,
) -> Result<Value> {
    let LinkBook { staging, key, manifest, groups, states, owners, .. } = book;
    let digest_state = if states.is_some() { "ledger" } else { "receipts" };
    let ownership_key = |at: &str| ps::key(&ps::culture(at));
    let mut group_owned: HashMap<i64, HashSet<String>> = HashMap::new();
    for owner in owners {
        group_owned.entry(owner.n).or_default().extend(owner.owned.iter().map(|at| ownership_key(at)));
    }
    let mut linked = HashSet::new();
    let mut candidates_of = |address: &str, n: i64| -> Vec<String> {
        let Some(card_model) = card_model else { return Vec::new() };
        let owned = group_owned.get(&n);
        linked.clear();
        if let Some(full) = gap_cards.get(&ps::key(address)) {
            for target in ps::each(&full["links"]) {
                linked.insert(ps::key(&s(&target)));
            }
        }
        card_model.find_with_scratch(address, 5, |id| {
            owned.is_some_and(|owned| owned.contains(&ownership_key(id)))
                || linked.contains(&ps::key(id))
                || id.ends_with("/0")
                || link_gap::is_book_place(id)
        }, scratch)
    };

    // --- per-group files, and the public scope evidence ---
    let mut summary: Vec<Value> = Vec::new();
    let mut blocked: Vec<Value> = Vec::new();
    let mut pending: Vec<i64> = Vec::new();
    let mut no_gap: Vec<i64> = Vec::new();
    let (mut owned_total, mut gap_total, mut skipped_total) = (0usize, 0usize, 0usize);
    for group in groups {
        let n = ps::int(&group["n"])?;
        let id = s(&group["id"]);
        let scope = scopes.iter().find(|scope| scope.n == n)
            .with_context(|| format!("the gap scope of group {n} is missing"))?;
        let done = Path::new(&join_path(&staging, &format!("linked-{id}.txt"))).exists();
        // #92: a group whose digest did not complete gets no link job. Its write fence is an empty
        // allow-list, so a job started by mistake could change no Card at all.
        let (completed, state) = match &states {
            Some(states) => {
                let state = states.get(&n).cloned().unwrap_or_else(|| "unregistered".to_string());
                (state == "done", state)
            }
            None => {
                let receipt = Path::new(&join_path(&staging, &format!("owned-{id}.txt"))).exists();
                (receipt, if receipt { "receipt".to_string() } else { "unverified".to_string() })
            }
        };
        owned_total += scope.owned.len();
        skipped_total += scope.skipped.len();
        let allow = join_path(&staging, &format!("allow-{id}.txt"));
        let headings = ps::each(&group["headings"]).iter().map(|h| s(h)).collect::<Vec<_>>().join("；");
        if !completed {
            write(&allow, "")?;
            blocked.push(json!({
                "n":n, "unit":format!("digest/{id}@1"), "state":state,
                "reason":format!("the digest unit digest/{id}@1 is {state}, not done; this group gets no link job"),
            }));
            let mut text = String::new();
            let mut line = |t: &str| {
                text.push_str(t);
                text.push_str(NL);
            };
            line(&format!("# 你的组：第 {n} 组（digest 未完成，本次不做连接）"));
            line("");
            line(&format!("- 状态：本组的 digest 单元 `digest/{id}@1` 是 `{state}`，不是 `done`。"));
            line("- 本次没有可连接的卡片：允许清单为空，写入命令不能改动任何卡片。等该组 digest 完成后重新准备连接。");
            write(&join_path(&staging, &format!("link-{id}.md")), &text)?;
            summary.push(json!({"n":n,"id":id,"owned":scope.owned.len(),"done":done,"digest":state,"blocked":true,"gaps":scope.gaps.len(),"skipped":scope.skipped.len(),"position":scope.position}));
            continue;
        }
        let gap_addresses: Vec<String> = scope.gaps.iter().map(|gap| gap.at.clone()).collect();
        gap_total += gap_addresses.len();
        // The write fence is the gap set: only these Cards receive a Link job.
        write(&allow, &format!("{}\n", gap_addresses.join("\n")))?;
        let mut candidates: Map<String, Value> = Map::new();
        for at in &gap_addresses {
            candidates.insert(at.clone(), json!(candidates_of(at, n)));
        }
        write(
            &join_path(&staging, &format!("link-gap-{id}.json")),
            &serde_json::to_string_pretty(&json!({
                "schema_version": 1,
                "book": key,
                "archive_revision": revision,
                "group": scope.json(),
                "candidates": candidates,
            }))?,
        )?;
        let mut text = String::new();
        let mut line = |t: &str| {
            text.push_str(t);
            text.push_str(NL);
        };
        line(&format!("# 第 {n} 组的连接缺口（digest 已完成）"));
        line("");
        line(&format!("- 锚点卡片：`{}`；小节：{headings}", scope.anchor));
        line(&format!("- 本组拥有的卡片 {} 张，其中语义缺口 {} 张；已有跨部分关系的卡片 {} 张（不要动）。", scope.owned.len(), scope.gaps.len(), scope.skipped.len()));
        line(&format!("- 锚点的“在全书中的位置”段：{}。", match scope.position.as_str() {
            "missing" => "缺失，本组要写这一段",
            "duplicate" => "有不止一段，本次只记录原因，不追加第二段",
            "unlinked" => "只有一段但没有链接到其他部分，本次记录原因，不追加第二段",
            _ => "已有一段并链接到其他部分，不要追加",
        }));
        line(&format!("- 原文：{}；全书索引：`{}`；全部卡片索引：`{cards_all}`", ps::each(&group["sections"]).iter().map(|x| format!("`{}`", join_path(&staging, &format!("sections\\{}", s(x))))).collect::<Vec<_>>().join("、"), s(&manifest["index"])));
        line("");
        if gap_addresses.is_empty() {
            line("本组没有语义缺口：所有卡片都已有有效的跨部分关系。写入命令的允许清单为空，不需要模型任务。");
        } else {
            for gap in &scope.gaps {
                let card = gap_cards.get(&ps::key(&gap.at)).unwrap_or(&Value::Null);
                line(&format!("### `{}` {}", gap.at, s(&card["title"])));
                line("");
                line(&format!("缺口：{}", gap.reasons.join("、")));
                line("");
                line(s(&card["body"]).trim());
                line("");
                let list: Vec<String> = ps::ps_items(&candidates.get(&gap.at).cloned().unwrap_or_else(|| json!([])))
                    .iter()
                    .map(|c| {
                        let address = s(c);
                        let label = candidate_labels.get(&address).map(String::as_str).unwrap_or(" ");
                        format!("`{address}`{label}")
                    })
                    .collect();
                if !list.is_empty() {
                    line(&format!("> 候选目标（用词最接近、尚未链接、属于其他部分）：{}", list.join("；")));
                    line("");
                }
            }
        }
        write(&join_path(&staging, &format!("link-{id}.md")), &text)?;
        if !done {
            if gap_addresses.is_empty() {
                no_gap.push(n);
            } else {
                pending.push(n);
            }
        }
        summary.push(json!({"n":n,"id":id,"owned":scope.owned.len(),"done":done,"digest":state,"blocked":false,"gaps":gap_addresses.len(),"skipped":scope.skipped.len(),"position":scope.position}));
    }
    // S1: -Brief keeps the line short enough for a relay: the per-group summary becomes a map of gap counts.
    if brief {
        let gaps: Map<String, Value> = summary.iter().map(|g| (s(&g["n"]), g["gaps"].clone())).collect();
        let blocked_brief: Vec<Value> = ps::ps_items(&json!(blocked)).iter().map(|b| json!({"n": b["n"], "unit": b["unit"], "state": b["state"]})).collect();
        return Ok(json!({
            "pending": pending, "no_gap": no_gap, "blocked": blocked_brief, "gaps": gaps,
            "owned_total": owned_total, "gap_total": gap_total, "skipped_total": skipped_total, "unowned": unowned, "digest_state": digest_state,
        }));
    }
    Ok(json!({
        "pending": pending,
        "no_gap": no_gap,
        "blocked": blocked,
        "groups": summary,
        "owned_total": owned_total,
        "gap_total": gap_total,
        "skipped_total": skipped_total,
        "pending_count": pending.len(),
        "no_gap_count": no_gap.len(),
        "scheduled": pending.len(),
        "unowned": unowned,
        "digest_state": digest_state,
        "cards_all": cards_all,
        "archive_revision": revision,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus_page(rows: Vec<Value>, revision: u64, next: Option<&str>, total: usize) -> Value {
        json!({"schema":1,"profile":"link_corpus","archive_identity":{"id":"fixture","path":"box"},
            "archive_revision":revision,"returned":rows.len(),"total":total,"rows":rows,
            "next_cursor":next,"complete":next.is_none()})
    }

    #[test]
    fn paged_link_corpus_preserves_binary_ties_and_score_bits() {
        let rare: String = (0..100).map(|i| char::from_u32(0x4e00 + i).unwrap()).collect();
        let rows = [
            ("A", "A/10", "agent", "Market", format!("ownership incentives [[~1#2]] {rare}")),
            ("A", "A/2", "agent", "Market", format!("ownership incentives [[~1#2]] {rare}")),
            ("B", "B/1", "human", "Market", "ownership incentives".into()),
        ];
        let projection = |i: usize| {
            let (tree, address, workspace, title, content) = &rows[i];
            json!({"card_id":format!("id-{i}"),"address":address,"tree":tree,"workspace":workspace,
                "title":title,"kind":"regular","type":"idea","facet":null,"content":content})
        };
        let mut pages = [
            corpus_page(vec![projection(2), projection(1)], 42, Some("next"), 3),
            corpus_page(vec![projection(0)], 42, None, 3),
        ].into_iter();
        let mut cursors = Vec::new();
        let corpus = read_link_corpus(|args| {
            assert_eq!(args["profile"], "link_corpus");
            assert_eq!(args["max_rows"], 4096);
            assert_eq!(args["max_bytes"], 8388608);
            cursors.push(args["cursor"].clone());
            Ok(pages.next().unwrap())
        }).unwrap();
        assert_eq!(cursors, [Value::Null, json!("next")]);
        let mut exported = CompactRelatednessBuilder::default();
        let export_docs: Vec<_> = corpus.rows.iter().map(corpus_rank_document).collect();
        for row in corpus.rows {
            index_corpus_row(&mut exported, row);
        }
        let mut chunked = CompactRelatednessBuilder::default();
        let mut legacy_docs = Vec::new();
        for (_, address, workspace, title, content) in &rows {
            legacy_docs.push(((*address).to_owned(), format!("{title} {title} {content}")));
            index_link_card(&mut chunked, &mut BTreeMap::new(), &HashSet::new(), LinkRankInput {
                address: (*address).into(), title: (*title).into(), use_body: *workspace == "agent",
            }, if *workspace == "agent" { json!({"body":content}) }
                else { json!({"body":"unused human text","excerpt":content}) });
        }
        let score = |docs: &[(String, String)]| {
            let tokenized = crate::card::relatedness::pretokenize(docs);
            let (model, _) = CompactRelatedness::from_pretokenized(&tokenized, 80, |_| true);
            model.rank_text_scored(&format!("Market ownership incentives [[~1#2]] {rare}"),
                3, &mut CompactScratch::default())
                .into_iter().map(|(address, score)| (address, score.to_bits())).collect::<Vec<_>>()
        };
        assert_eq!(export_docs, legacy_docs);
        assert_eq!(exported.finish(80).find("A/10", 3, |_| false), chunked.finish(80).find("A/10", 3, |_| false));
        let actual = score(&export_docs);
        assert_eq!(actual, score(&legacy_docs));
        assert_eq!(&actual.iter().map(|row| row.0.as_str()).collect::<Vec<_>>()[..2], ["A/10", "A/2"]);
    }

    #[test]
    fn paged_link_corpus_refuses_inconsistent_pages() {
        let row = |id: &str, address: &str| json!({"card_id":id,"address":address,"tree":"A",
            "workspace":"agent","title":"","type":"idea","kind":"regular","facet":null,"content":""});
        let first = corpus_page(vec![row("id-1", "A/1")], 42, Some("next"), 2);
        let second = corpus_page(vec![row("id-2", "A/2")], 42, None, 2);
        for (field, value, expected) in [
            ("archive_revision", json!(43), "changing read view"),
            ("archive_identity", json!({"id":"other","path":"box"}), "changing read view"),
            ("rows", json!([row("id-1", "A/2")]), "duplicate card_id"),
            ("rows", json!([row("id-2", "A/1")]), "duplicate live address"),
            ("returned", json!(0), "returned"),
            ("complete", json!(false), "incomplete final page"),
            ("total", json!(3), "total changed"),
        ] {
            let mut last = second.clone();
            last[field] = value;
            let mut pages = [first.clone(), last].into_iter();
            let error = read_link_corpus(|_| Ok(pages.next().unwrap())).err().unwrap();
            assert!(error.to_string().contains(expected), "{error}");
        }
        let mut looped = second;
        looped["next_cursor"] = json!("next");
        looped["complete"] = json!(false);
        let mut pages = [first, looped].into_iter();
        let error = read_link_corpus(|_| Ok(pages.next().unwrap())).err().unwrap();
        assert!(error.to_string().contains("cursor loop"), "{error}");
        let mut bad_total = Some(corpus_page(vec![row("id-1", "A/1")], 42, None, 2));
        let error = read_link_corpus(|_| Ok(bad_total.take().unwrap())).err().unwrap();
        assert!(error.to_string().contains("final total"), "{error}");
    }

    #[test]
    fn prepare_link_parses_single_and_batch_stagings() {
        let parse = |args: &[&str]| link_stagings(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let (opts, paths, batch) = parse(&["-Staging", "book one", "-Brief"]).unwrap();
        assert_eq!(paths, ["book one"]);
        assert!(opts.flag("Brief"));
        assert!(!batch);
        assert_eq!(parse(&["book one", "53"]).unwrap().0.int_or("TitleChars", 40).unwrap(), 53);

        let (_, paths, batch) = parse(&["-Stagings", "book one,book two"]).unwrap();
        assert_eq!(paths, ["book one", "book two"]);
        assert!(batch);
        assert!(parse(&["-Staging", "book one", "-Stagings", "book two"]).is_err());
        assert!(parse(&["-Stagings", "book one,"]).is_err());
        let (opts, _, _) = parse(&["-Stagings", "book one,book two", "-SharedDir", "shared cache"]).unwrap();
        assert_eq!(opts.str("SharedDir"), "shared cache");

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paths.txt");
        for text in ["book one\r\n\r\nbook two\n", r#"["book one", "book two"]"#] {
            std::fs::write(&file, text).unwrap();
            let (_, paths, batch) = parse(&["-StagingsFile", file.to_str().unwrap()]).unwrap();
            assert_eq!(paths, ["book one", "book two"]);
            assert!(batch);
        }
    }

    #[test]
    fn prepare_link_materializes_one_verified_catalogue_for_two_books() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let text = "# 全部卡片快照\n\n- `Book` Book title\n";
        let first = SharedLinkCatalogue::publish(&shared, text).unwrap();
        let original = root.path().join("original-link.md");
        let can_hard_link = std::fs::hard_link(&first.path, &original).is_ok();
        let second = SharedLinkCatalogue::publish(&shared, text).unwrap();
        assert_eq!(second.evidence(), first.evidence());
        assert_eq!(second.evidence()["sha256"], crate::canon::sha256_hex(text.as_bytes()));
        assert_eq!(std::fs::read_dir(&shared).unwrap().count(), 1);
        let books = ["book-a", "book-b"].map(|book| {
            let stage = root.path().join(book);
            std::fs::create_dir(&stage).unwrap();
            let path = stage.join("cards-all.md");
            std::fs::write(&path, "superseded").unwrap();
            second.stage(&path, text).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            assert_eq!(std::fs::read_dir(&stage).unwrap().count(), 1);
            path
        });
        if can_hard_link {
            // A write through the first name proves the second publish reused the inode and both
            // staging files were hard-linked. Deliberately damage only this temporary fixture.
            std::fs::write(original, "tampered").unwrap();
            assert_eq!(std::fs::read_to_string(&second.path).unwrap(), "tampered");
            assert!(books.iter().all(|path| std::fs::read_to_string(path).unwrap() == "tampered"));
            assert!(SharedLinkCatalogue::publish(&shared, text).is_err());
            assert_eq!(std::fs::read_to_string(second.path).unwrap(), "tampered");
        }
    }

    #[test]
    fn corrupt_shared_catalogue_is_never_an_ordinary_miss() {
        let dir = tempfile::tempdir().unwrap();
        let original = SharedLinkCatalogue::publish(dir.path(), "first").unwrap();
        std::fs::write(&original.path, "other").unwrap();
        assert!(SharedLinkCatalogue::publish(dir.path(), "first").is_err());
        assert_eq!(std::fs::read_to_string(&original.path).unwrap(), "other");
    }

    #[test]
    fn shared_link_corpus_preserves_each_books_outputs() {
        let rows = [
            ("A/1", "First anchor", "", "", true),
            ("A/1|a", "Ownership", "ownership incentives", "", true),
            ("B/1", "Second anchor", "", "", true),
            ("B/1|a", "Incentives", "ownership incentives", "", true),
            ("C/1|a", "Weather", "unrelated text", "weather snowfall", false),
        ];
        let mut labels = ByAddress::new();
        for (address, title, ..) in rows {
            labels.set(address, format!(" {title}"));
        }
        let dir = tempfile::tempdir().unwrap();
        let books: Vec<_> = ["A", "B"].into_iter().map(|key| {
            let staging = dir.path().join(key);
            std::fs::create_dir(&staging).unwrap();
            std::fs::write(staging.join("owned-g01.txt"), format!("{key}/1|a\n")).unwrap();
            let manifest = json!({"citation_key":key,"groups":[{
                "n":1,"id":"g01","anchor":format!("{key}/1"),"headings":[],"sections":[],
            }]});
            link_book(staging.to_string_lossy().into_owned(), manifest, &labels).unwrap()
        }).collect();
        let build = |owned: &HashSet<String>| {
            let mut builder = CompactRelatednessBuilder::default();
            let mut bodies = BTreeMap::new();
            for (address, title, body, excerpt, use_body) in rows {
                let tree = address.split('/').next().unwrap();
                index_link_card(&mut builder, &mut bodies, owned, LinkRankInput {
                    address: address.into(), title: title.into(), use_body,
                }, json!({
                    "address":address,"title":title,"body":body,"excerpt":excerpt,"type":"idea",
                    "kind":"regular","tree":tree,"text":"large unused card text"
                }));
            }
            (builder.finish(80), bodies)
        };
        let union = books.iter().flat_map(|book| book.owned_keys.iter().cloned()).collect();
        let (shared_model, shared_bodies) = build(&union);
        let mut paged_builder = CompactRelatednessBuilder::default();
        let exported_row = |(i, (address, title, body, excerpt, use_body)): (usize, (&str, &str, &str, &str, bool))| json!({
            "tree":address.split('/').next().unwrap(),"card_id":format!("id-{i}"),"address":address,
            "workspace":if use_body {"agent"} else {"human"},"kind":"regular","title":title,
            "type":"idea","facet":null,"content":if use_body {body} else {excerpt}
        });
        let mut pages = [
            corpus_page(rows.into_iter().enumerate().rev().take(2).map(exported_row).collect(), 42, Some("next"), 5),
            corpus_page(rows.into_iter().enumerate().take(3).map(exported_row).collect(), 42, None, 5),
        ].into_iter();
        for row in read_link_corpus(|_| Ok(pages.next().unwrap())).unwrap().rows {
            index_corpus_row(&mut paged_builder, row);
        }
        let paged_model = paged_builder.finish(80);
        assert_eq!(shared_bodies.len(), 4);
        assert!(shared_bodies.values().all(|body| body.get("text").is_none()));
        let archive = link_gap::Archive::new(
            vec![("C/1|a".into(), "B/1|a".into())], HashSet::new(), HashSet::new(),
            ["A".to_owned(), "B".to_owned()].into_iter().collect(),
            [("A".to_owned(), 1), ("B".to_owned(), 1)].into_iter().collect(),
        );
        let mut shared_scratch = CompactScratch::default();
        for book in &books {
            let (single_model, single_bodies) = build(&book.owned_keys);
            let render = |bodies: &BTreeMap<String, Value>, model: &CompactRelatedness, scratch: &mut CompactScratch| {
                let facts = link_book_facts(book, bodies, &archive, 42);
                let scopes = link_gap::classify(&facts, &book.owners).unwrap();
                let snapshot = join_path(&book.staging, "cards-all.md");
                let summary = write_link_book(
                    book, bodies, 42, &scopes, Some(model), scratch, &labels, &snapshot, 2, true,
                ).unwrap();
                let files = ["allow-g01.txt", "link-gap-g01.json", "link-g01.md"].map(|file| {
                    std::fs::read(join_path(&book.staging, file)).unwrap()
                });
                (summary, files)
            };
            let single = render(&single_bodies, &single_model, &mut CompactScratch::default());
            let shared = render(&shared_bodies, &shared_model, &mut shared_scratch);
            let paged = render(&shared_bodies, &paged_model, &mut CompactScratch::default());
            assert_eq!(shared, single);
            assert_eq!(shared, paged);
            let gap: Value = serde_json::from_slice(&shared.1[1]).unwrap();
            let (own, other) = if book.key == "A" { ("A/1|a", "B/1|a") } else { ("B/1|a", "A/1|a") };
            assert_eq!(gap["candidates"][own], json!([other]));
        }
    }

    #[test]
    fn prepare_link_keeps_shared_candidates_outside_the_write_fence() {
        let dir = tempfile::tempdir().unwrap();
        let mut labels = ByAddress::new();
        let owned = ["K/1", "K/1|a", "K/1|b"];
        let gaps = ["K/1|a", "K/1|b"];
        let candidate = "T/2|a";
        for address in owned.into_iter().chain([candidate]) {
            labels.set(address, " Financing incentives".to_string());
        }
        std::fs::write(dir.path().join("owned-g01.txt"), format!("{}\n", owned.join("\n"))).unwrap();
        let manifest = json!({"citation_key":"K","groups":[{
            "n":1,"id":"g01","anchor":"K/1","headings":[],"sections":[],
        }]});
        let book = link_book(dir.path().to_string_lossy().into_owned(), manifest, &labels).unwrap();
        let mut builder = CompactRelatednessBuilder::default();
        let mut bodies = BTreeMap::new();
        for address in gaps.into_iter().chain([candidate]) {
            let tree = address.split('/').next().unwrap();
            index_link_card(&mut builder, &mut bodies, &book.owned_keys, LinkRankInput {
                address: address.into(), title: "Financing incentives".into(), use_body: true,
            }, json!({
                "address": address, "title": "Financing incentives", "body": "financing incentives",
                "type": "idea", "kind": "regular", "tree": tree,
            }));
        }
        index_link_card(&mut builder, &mut bodies, &book.owned_keys, LinkRankInput {
            address: "Z/1|a".into(), title: "Weather".into(), use_body: true,
        }, json!({
            "address": "Z/1|a", "title": "Weather", "body": "weather snowfall",
            "type": "idea", "kind": "regular", "tree": "Z",
        }));
        let card_model = builder.finish(80);
        let scope = link_gap::GroupGaps {
            n: 1, id: "g01".into(), anchor: "K/1".into(),
            owned: owned.into_iter().map(str::to_owned).collect(),
            gaps: gaps.into_iter().map(|at| link_gap::Gap {
                at: at.into(), reasons: vec![link_gap::NO_SEMANTIC_LINK.into()],
            }).collect(),
            skipped: vec!["K/1".into()], position: "linked".into(),
        };
        write_link_book(
            &book, &bodies, 42, &[scope], Some(&card_model), &mut CompactScratch::default(),
            &labels, "cards-all.md", 1, true,
        ).unwrap();

        let gap = util::read_json(dir.path().join("link-gap-g01.json")).unwrap();
        assert_eq!(gap["archive_revision"], 42);
        assert_eq!(gap["candidates"], json!({"K/1|a":[candidate],"K/1|b":[candidate]}));
        assert_eq!(gap["group"]["owned"], json!(owned));
        let allow = std::fs::read_to_string(dir.path().join("allow-g01.txt")).unwrap();
        assert_eq!(allow.lines().collect::<Vec<_>>(), gaps);
    }

    #[test]
    fn explicit_bibtex_citation_key_must_match() {
        let directives = r#"@Comment{ignored, @book{also_ignored, title={Example}}}
@preamble{"Example, preamble"}
@string{publisher = "Example, publisher"}"#;
        let bibtex = format!("{directives}\n@ Book {{\n  Book2026 , title={{Example}}}}");

        assert!(validate_bibtex_citation_key(&bibtex, "Book2026").is_ok());
        assert_eq!(
            validate_bibtex_citation_key(&bibtex, "Other2026").unwrap_err().to_string(),
            "BibTeX Citation key `Book2026` does not match -CitationKey `Other2026`"
        );
        assert!(validate_bibtex_citation_key(directives, "Book2026").is_ok());
        assert!(validate_bibtex_citation_key("@book{ , title={Example}}", "Book2026").is_ok());
    }

    fn units_of(text: &str) -> Vec<Unit> {
        let kept = chinese_blocks(text, &CiMap::new());
        split_units(&kept, "导论", "参考", &["习题".to_string()])
    }

    // ebrill2001modern-empirical (2026-11-09): a settled adoption closed the groups whose Cards the reorganized
    // tree moved; prepare-link read their receipts and halted on a moved Card.
    #[test]
    fn link_preparation_leaves_the_closed_groups_out() {
        let groups = vec![json!({"n": 1, "id": "g01"}), json!({"n": 2, "id": "g02", "closed": true}), json!({"n": 3, "id": "g03"})];
        let open: Vec<i64> = super::link_groups(groups).iter().map(|g| g["n"].as_i64().unwrap()).collect();
        assert_eq!(open, vec![1, 3]);
    }

    #[test]
    fn the_back_matter_holds_the_text_after_the_end_and_of_the_skipped_sections() {
        // autor2004will: a working paper sets its 22 tables after the reference list, and the
        // empirical brief must still read them (docs/empirical-models-proposal.md §8.2 step 1).
        let text = "# 导论\n\n正文。\n\n# 习题\n\n<table><tr><td>a</td></tr></table>\n\n# 结论\n\n结语。\n\n# 参考\n\n文献。\n\n表 I. 雇用率\n\n<table><tr><td>b</td></tr></table>";
        let kept = chinese_blocks(text, &CiMap::new());
        let back = back_matter(&kept, "导论", "参考", &["习题".to_string()]);
        assert!(back.contains("<td>a</td>") && back.contains("表 I. 雇用率") && back.contains("<td>b</td>"), "{back}");
        assert!(!back.contains("正文。") && !back.contains("结语。"), "{back}");
        assert_eq!(back_matter(&kept, "导论", "", &[]), "");
    }

    #[test]
    fn keeps_the_chinese_of_each_pair() {
        let kept = chinese_blocks("# Intro\n\n# 导论\n\nEnglish text.\n\n中文译文。\n\n$$x$$\n\nLone English.\n\n# End", &CiMap::new());
        assert_eq!(kept, vec!["# 导论", "中文译文。", "$$x$$", "Lone English.", "# End"]);
    }

    #[test]
    fn a_figure_is_written_once_and_other_images_go() {
        let mut figures: CiMap<Figure> = CiMap::new();
        figures.insert("a.jpg", Figure { line: "![图 1](artifact:aa)".into(), ..Figure::default() });
        let explained = json!({ "image_sha256": "cc", "explanation": "一幅折线图，显示税率逐年上升。" });
        figures.insert("c.jpg", Figure { sha256: json!("cc"), line: "![图 2](artifact:cc)".into(), explanation: explained, ..Figure::default() });
        let shown = chinese_blocks("![](x/c.jpg)\n\n图 2 税率", &figures);
        assert_eq!(shown, vec!["![图 2](artifact:cc)", "图表说明（据图像）：一幅折线图，显示税率逐年上升。", "图 2 税率"]);
        let kept = chinese_blocks("![](x/A.jpg)\nFigure 1\n\n![](x/a.jpg)\n图 1\n\n![](x/b.jpg)\n\n正文。", &figures);
        assert_eq!(kept, vec!["![图 1](artifact:aa)\nFigure 1", "图 1", "正文。"]);
    }

    #[test]
    fn a_chapter_group_crosses_headings_and_stops_at_a_numbered_chapter() {
        let unit = |heading: &str, chars: usize| Unit {
            chapter: heading.to_string(),
            heading: heading.to_string(),
            headings: vec![heading.to_string()],
            text: "字".repeat(chars),
        };
        let merged = vec![
            unit("第三章", 4000),
            unit("军事移民", 5000),
            unit("城市聚落形态", 5000),
            unit("结论", 2000),
            unit("1.1 一片土地", 3000),
            unit("第四章", 4000),
            unit("5 第一阶段", 3000),
            unit("长节", 24000),
            unit("短节", 2000),
        ];
        assert_eq!(group_units(&merged, 3, 25000, true), vec![vec![0, 1, 2, 3, 4], vec![5], vec![6], vec![7], vec![8]]);
        assert_eq!(group_units(&merged, 3, 25000, false).len(), 9, "by heading each level-1 unit stands alone");
    }

    #[test]
    fn headings_without_blank_lines_still_bound_the_selected_range() {
        let units = units_of("# 导论\n正文。\n## 小节\n第二段。\n# 参考\n未选择。");
        assert_eq!(
            units.iter().map(|u| u.heading.as_str()).collect::<Vec<_>>(),
            vec!["导论", "小节"]
        );
        assert!(units[0].text.contains("正文。"));
        assert!(units[1].text.contains("第二段。"));
        assert!(units.iter().all(|u| !u.text.contains("未选择")));
        let code = units_of(
            "# 导论\n\n```markdown\n# 参考\n代码示例。\n```\n\n仍是正文。\n\n# 参考\n未选择。",
        );
        assert_eq!(code.len(), 1);
        assert!(code[0].text.contains("# 参考\n代码示例。"));
        assert!(code[0].text.contains("仍是正文。"));
        assert!(!code[0].text.contains("未选择"));
    }

    #[test]
    fn units_merge_and_group() {
        let units = units_of("# 前言\n\n不算。\n\n# 导论\n\n导论正文。\n\n## 习题\n\n跳过。\n\n# 第一章\n\n## 1.1 甲\n\n甲文。\n\n## 1.2 乙\n\n乙文。\n\n# 参考\n\n不算。");
        let headings: Vec<&str> = units.iter().map(|u| u.heading.as_str()).collect();
        assert_eq!(headings, vec!["导论", "第一章", "1.1 甲", "1.2 乙"]);
        assert_eq!(units[0].text, format!("# 导论{NL}{NL}导论正文。{NL}{NL}"));
        assert_eq!(units[2].chapter, "第一章");
        let merged = merge_units(units, 12).unwrap();
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[1].headings, vec!["第一章", "1.1 甲"]);
        assert_eq!(group_units(&merged, 3, 20000, false), vec![vec![0], vec![1, 2]]);
        assert_eq!(group_units(&merged, 1, 20000, false), vec![vec![0], vec![1], vec![2]]);
        assert!(merge_units(units_of("# 导论\n\n短。"), 1000).is_err());
    }

    #[test]
    fn event_candidates_skip_citations_and_decades() {
        let unit = Unit {
            chapter: String::new(),
            heading: String::new(),
            headings: Vec::new(),
            text: format!("# 标题{NL}{NL}1990 年代的变化。{NL}Holmstrom (1979) 证明了。{NL}通用汽车在 1926 年收购了费雪。{NL}| 1950 年 |"),
        };
        let mut found = Vec::new();
        event_candidates(&unit, "s01.md", 2, 12, &mut found);
        assert_eq!(found, vec![json!({ "group": 2, "src": "sections/s01.md:5", "text": "通用汽车在 1926 年收购了费雪。" })]);
        assert!(names_a_year("1990年代与1991年") && !names_a_year("1990年代"));
    }

    #[test]
    fn prefixes_insert_files_before_the_reply_section() {
        let dir = std::env::temp_dir().join(format!("zt-digest-prefix-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.md"), "\u{FEFF}头 {{KEY}}\r\n\r\n## 回复\r\n回复。\r\n").unwrap();
        std::fs::write(dir.join("b.md"), "插入。\r\n\r\n").unwrap();
        let d = dir.to_string_lossy().into_owned();
        let text = build_prefix(&d, "a.md, b.md", &[("{{KEY}}", "K")]).unwrap();
        assert_eq!(text, "头 K\r\n\r\n插入。\n\n## 回复\r\n回复。\r\n");
        std::fs::write(dir.join("c.md"), "无回复\r\n").unwrap();
        assert_eq!(build_prefix(&d, "c.md,b.md", &[]).unwrap(), "无回复\n\n插入。\n\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}





