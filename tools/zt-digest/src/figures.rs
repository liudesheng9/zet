//! `zt-digest figures`: the port of `scripts/book-digest/attach-figures.ps1`, with the functions it
//! dot-sourced from `figures.ps1` (the figures of a Scholar Archive book). `prepare` uses the same
//! functions.
//!
//! For a digested book (Literature tree -CitationKey; its Scholar Archive Markdown -FileId, or the
//! digest's -Staging folder, whose manifest names both):
//!   1. keeps every figure of the Markdown in ZET's artifact store and reads its labels
//!      (`2.C.1`, `IV`/`四`) from the caption next to the image;
//!   2. finds the agent Cards of this book's Literature tree that name a figure (`图 2.C.1`, `图2.C.1`,
//!      `Figure 2.C.1`; never `图 2.C.10`);
//!   3. puts each figure's `![图 2.C.1](artifact:<sha256>)` line into the Card, as its own
//!      paragraph after the paragraph that first names it;
//!   4. adds `原书文档：[原书 PDF](scholar:…) · …` to the Literature Card when it has no Document link.
//!
//! The Scholar Archive: `zt scholar keep-figures`, `zt scholar sql`, and `zt scholar file` run
//! once per call, as the script ran them (`zt` on PATH). No MCP tool keeps all of a document's
//! figures in one call, and each runs once per tool run, so the process costs little; the Card
//! reads and writes go through the tool's one `zt mcp`.

use crate::args::Args;
use crate::calls;
use crate::ps::{self, CiMap, eq, len16, s};
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::{Regex, RegexSet};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;


const CHINESE: [&str; 21] = [
    "", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
];
const ROMAN: [&str; 21] = [
    "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII", "XVIII", "XIX", "XX",
];

static FIGURE_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:FIGURE|Figure|Fig\.?|FIG\.?)\s+([0-9]+(?:[.\-–—][0-9A-Za-z]+)*|[IVXLC]+(?:[.\-–—][0-9]+)*)\b|^\s*图\s*([0-9]+(?:[.\-–—][0-9A-Za-z]+)*|[一二三四五六七八九十]+|[IVXLC]+(?:[.\-–—][0-9]+)*)").unwrap()
});
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*!\[[^\]]*\]\(([^)\s]+)").unwrap());
static QUERY_PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?#]").unwrap());
static BLOCKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n").unwrap());
static DETAILS_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</details>").unwrap());
static DETAILS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^<details").unwrap());
static SUMMARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*<summary>.*</summary>\s*$").unwrap());
static CHINESE_ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[一二三四五六七八九十]+$").unwrap());
static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(```|~~~)").unwrap());
static ALT_OR_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)!\[[^\]]*\]\([^)]*\)").unwrap());
static WIKI_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\[\[[^\]]*\]\]").unwrap());
static SCHOLAR_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\]\(scholar:\d+").unwrap());
static ARCHIVE_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[\\/]scholar-archive[\\/]files[\\/](\d+)[\\/]").unwrap());
static MENTION_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[图f]").unwrap());

/// One figure of a book, as `Get-BookFigures` (or a figures.json) gives it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Figure {
    pub sha256: Value,
    pub path: Value,
    /// The image's copy in ZET's store, which the explanation pass shows to DeepSeek.
    pub stored: String,
    /// The explanation file beside the image in the Scholar Archive (docs/figure-explanation-design.md).
    pub explanation: Value,
    /// The figure's own id in the reader's list (`F12`): a reader never copies a printed number. Empty for a mark.
    pub cite: String,
    pub labels: Vec<String>,
    pub alt: String,
    pub line: String,
    /// Where the image first appears in the book's text (0, 1, …); an image the text never holds sorts last.
    pub position: usize,
    // Only needed while attaching images that have multiple source references.
    pub(crate) shared_bytes: bool,
}

/// `Get-FigureImageName`: the file name an image line refers to, or None for a line that is not
/// an image.
pub(crate) fn image_name(line: &str) -> Option<String> {
    let caps = IMAGE.captures(line)?;
    let target = QUERY_PART.split(&caps[1]).next().unwrap_or_default();
    let target = unescape_data_string(target);
    Some(target.rsplit(['\\', '/']).next().unwrap_or_default().to_string())
}

/// The explanation the Scholar Archive holds for these exact bytes.
pub(crate) fn current_explanation(figure: &Figure) -> Option<&Value> {
    explanation_for(&figure.sha256, &figure.explanation)
}

fn explanation_for<'a>(sha256: &Value, explanation: &'a Value) -> Option<&'a Value> {
    (sha256.as_str().is_some_and(|sha| !sha.trim().is_empty())
        && explanation.is_object()
        && &explanation["image_sha256"] == sha256
        && !s(&explanation["explanation"]).trim().is_empty())
        .then_some(explanation)
}

fn decorative_logo(sha256: &Value, explanation: &Value, has_printed_label: bool) -> bool {
    !has_printed_label
        && explanation_for(sha256, explanation).is_some_and(|held| held["kind"].as_str() == Some("logo"))
}

/// A prepared figure is decorative only when its current explanation calls it an unlabelled logo.
pub(crate) fn is_decorative_logo_value(figure: &Value) -> bool {
    let has_printed_label = ps::ps_items(&figure["labels"]).iter().any(|label| !s(label).trim().is_empty());
    decorative_logo(&figure["sha256"], &figure["explanation"], has_printed_label)
}

fn is_decorative_logo(figure: &Figure) -> bool {
    decorative_logo(&figure.sha256, &figure.explanation, figure.labels.iter().any(|label| !label.trim().is_empty()))
}

/// Each `<details>` block that follows an image: (the image's file name, the block's text). MinerU writes its OCR
/// of the image there. Any other `<details>` belongs to the book.
pub(crate) fn converter_blocks(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    walk_converter_blocks(text, |name, block| found.push((name.to_string(), block.join("\n"))), |_| {});
    found
}

/// The text without the converter's blocks. The Scholar Archive keeps them; no reader of this tool does.
pub(crate) fn strip_converter_blocks(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    walk_converter_blocks(text, |_, _| {}, |line| out.push(line));
    out.join("\n")
}

/// Calls `block` per block after an image and `keep` per line outside the blocks.
fn walk_converter_blocks<'a>(text: &'a str, mut block: impl FnMut(&str, Vec<&'a str>), mut keep: impl FnMut(&'a str)) {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut last_image: Option<String> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(name) = last_image.as_ref().filter(|_| DETAILS.is_match(line.trim_start()))
            && let Some(end) = (i..lines.len()).find(|k| DETAILS_END.is_match(lines[*k]))
        {
            let inside: Vec<&str> = lines[i..=end].iter().copied().filter(|l| !DETAILS.is_match(l.trim_start()) && !DETAILS_END.is_match(l) && !SUMMARY.is_match(l) && !l.trim().is_empty()).collect();
            block(name, inside);
            last_image = None;
            i = end + 1;
            continue;
        }
        if let Some(name) = image_name(line).filter(|n| !n.is_empty()) {
            last_image = Some(name);
        } else if !line.trim().is_empty() {
            last_image = None;
        }
        keep(line);
        i += 1;
    }
}

/// `[uri]::UnescapeDataString`: %XX runs decode as UTF-8; a run that is not UTF-8 stays as written.
fn unescape_data_string(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            let ch = text[i..].chars().next().unwrap_or_default();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        // A run of %XX escapes.
        let start = i;
        let mut run = Vec::new();
        while i + 2 < bytes.len() && bytes[i] == b'%' {
            match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(a), Some(b)) => {
                    run.push(a * 16 + b);
                    i += 3;
                }
                _ => break,
            }
        }
        if run.is_empty() {
            out.push('%');
            i = start + 1;
            continue;
        }
        match String::from_utf8(run) {
            Ok(decoded) => out.push_str(&decoded),
            Err(_) => out.push_str(&text[start..i]),
        }
    }
    out
}

/// `Get-FigureLabels`: the labels a caption line gives, with the other numeral spelling of a
/// Roman or Chinese number.
pub(crate) fn labels(line: &str) -> Vec<String> {
    let Some(caps) = FIGURE_LABEL.captures(line) else { return Vec::new() };
    // A book prints 10–4 and a Card may write 10-4: a label holds the plain hyphen, and Mention takes every dash.
    let label = caps.get(1).or_else(|| caps.get(2)).map(|m| m.as_str().replace(['\u{2013}', '\u{2014}'], "-")).unwrap_or_default();
    let mut out = vec![label.clone()];
    let roman = ROMAN.iter().position(|r| *r == label).unwrap_or(0);
    let chinese = CHINESE.iter().position(|c| *c == label).unwrap_or(0);
    if roman > 0 {
        out.push(CHINESE[roman].to_string());
    }
    if chinese > 0 {
        out.push(ROMAN[chinese].to_string());
    }
    out
}

/// `Get-FigureMentionPattern`: finds a mention of one label in Card text (`图 2.C.1`, `图2.C.1`,
/// `Figure 2.C.1`), never a longer number (`图 2.C.10`). The script's pattern ended in a negative
/// lookahead `(?!\.?[0-9A-Za-z一二三四五六七八九十])`, which this checks by hand; `-match`
/// ignored case.
#[derive(Clone)]
pub(crate) struct Mention(Regex);

impl Mention {
    pub fn new(label: &str) -> Self {
        Self(Regex::new(&format!(r"(?i)(?:图|Figure|Fig\.)\s*{}", regex::escape(label).replace(r"\-", "[-\u{2013}\u{2014}]"))).unwrap())
    }

    pub fn is_in(&self, text: &str) -> bool {
        let longer = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || "一二三四五六七八九十".contains(c));
        let mut from = 0;
        while from <= text.len() {
            let Some(m) = self.0.find_at(text, from) else { return false };
            let mut rest = text[m.end()..].chars();
            let first = rest.next();
            let blocked = longer(first) || (first == Some('.') && longer(rest.next()));
            if !blocked {
                return true;
            }
            from = m.start() + text[m.start()..].chars().next().map_or(1, char::len_utf8);
        }
        false
    }
}

/// `zt scholar keep-figures <file id> --min-bytes N --out <temp file>`: the figures kept, as JSON.
fn keep_figures(file_id: i64, min_bytes: i64) -> Result<Value> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let out = std::env::temp_dir().join(format!("zt-digest-figures-{}-{nanos}.tmp", std::process::id()));
    let out_text = out.display().to_string();
    let result = (|| -> Result<Value> {
        let (ok, said) = zt_scholar(&["keep-figures", &file_id.to_string(), "--min-bytes", &min_bytes.to_string(), "--out", &out_text])?;
        if !ok {
            bail!("zt scholar keep-figures {file_id} failed: {}", said.join(" "));
        }
        let raw = util::read_text(&out)?;
        ps::parse_json(&raw).with_context(|| format!("{out_text} is not JSON"))
    })();
    let _ = std::fs::remove_file(&out);
    result
}

/// `Get-BookFigures`: keeps every figure the book's Markdown shows (`zt scholar keep-figures`)
/// and reads each figure's labels from the text next to the image. Keyed by the image's file name
/// (case ignored, as the script's `@{}`).
pub(crate) fn book_figures(text: &str, file_id: i64, min_bytes: i64) -> Result<CiMap<Figure>> {
    let kept = keep_figures(file_id, min_bytes)?;
    figures_from_text(text, &kept)
}

/// The labels part of `Get-BookFigures`, on the answer of `zt scholar keep-figures`.
pub(crate) fn figures_from_text(text: &str, kept: &Value) -> Result<CiMap<Figure>> {
    let mut figures: CiMap<Figure> = CiMap::new();
    for figure in ps::each(&kept["figures"]) {
        figures.insert(
            &s(&figure["name"]),
            Figure {
                sha256: figure["sha256"].clone(),
                path: figure["path"].clone(),
                stored: s(&figure["stored"]),
                explanation: figure["explanation"].clone(),
                position: usize::MAX,
                ..Figure::default()
            },
        );
    }
    let text = text.replace("\r\n", "\n");
    let blocks: Vec<&str> = BLOCKS.split(&text).collect();
    let mut images_seen = 0usize;
    for i in 0..blocks.len() {
        let lines: Vec<&str> = blocks[i].split('\n').collect();
        for k in 0..lines.len() {
            let Some(name) = image_name(lines[k]) else { continue };
            if name.is_empty() || !figures.contains(&name) {
                continue;
            }
            // The caption: the rest of the image's own block, then the next short blocks.
            let mut nearby: Vec<String> = Vec::new();
            for line in &lines[k + 1..] {
                if !line.is_empty() && image_name(line).is_none() {
                    nearby.push(line.to_string());
                }
            }
            let mut in_details = false;
            for block in blocks.iter().take((i + 8).min(blocks.len())).skip(i + 1) {
                let block = block.trim();
                if in_details {
                    if DETAILS_END.is_match(block) {
                        in_details = false;
                    }
                    continue;
                }
                if DETAILS.is_match(block) {
                    if !DETAILS_END.is_match(block) {
                        in_details = true;
                    }
                    continue;
                }
                if block.starts_with('#') || image_name(block).is_some() || len16(block) > 400 {
                    break;
                }
                nearby.extend(block.split('\n').map(str::to_string));
            }
            let mut found: Vec<String> = Vec::new();
            for line in &nearby {
                for label in labels(line) {
                    found.push(label);
                }
            }
            // No caption below: a figure whose title is the heading above it (`# 图 1.1. …`, then its
            // text and panels) takes that heading's label. The nearest heading decides, however far up:
            // the image belongs to that section, and one that names no figure gives none
            // (ebrill2001modern: the second map of 图 1.1 sat more than eight blocks below its heading).
            if found.is_empty() {
                let above = lines[..k].iter().rev().copied().chain(blocks[..i].iter().rev().flat_map(|block| block.trim().split('\n').rev()));
                if let Some(heading) = above.map(str::trim).find(|line| line.starts_with('#')) {
                    found = labels(heading.trim_start_matches('#'));
                }
            }
            let mut figure = figures.get(&name).cloned().unwrap_or_default();
            figure.position = figure.position.min(images_seen);
            images_seen += 1;
            for label in found {
                if !figure.labels.contains(&label) {
                    figure.labels.push(label);
                }
            }
            figures.insert(&name, figure);
        }
    }
    let names = figures.keys();
    for name in names {
        let mut figure = figures.get(&name).cloned().unwrap_or_default();
        set_alt(&mut figure);
        figures.insert(&name, figure);
    }
    Ok(figures)
}

/// The alt text names each figure once: an Arabic or Roman label, else the Chinese one. A figure the book gives
/// no label goes by its place in the book, and its alt text is the title of its explanation; a mark or ornament
/// is no figure for a reader.
fn set_alt(figure: &mut Figure) {
    let has_printed_label = figure.labels.iter().any(|label| !label.trim().is_empty());
    if has_printed_label && figure.position != usize::MAX {
        figure.cite = format!("F{}", figure.position + 1);
    }
    if !has_printed_label
        && figure.position != usize::MAX
        && !is_decorative_logo(figure)
        && let Some(held) = current_explanation(figure).cloned()
    {
        figure.cite = format!("F{}", figure.position + 1);
        figure.alt = s(&held["title"]).replace(['[', ']'], "");
        figure.line = format!("![{}](artifact:{})", figure.alt, s(&figure.sha256));
        return;
    }
    let mut shown: Vec<&String> = figure.labels.iter().filter(|l| !CHINESE_ONLY.is_match(l)).collect();
    if shown.is_empty() {
        shown = figure.labels.iter().collect();
    }
    figure.alt = if shown.is_empty() { String::new() } else { format!("图 {}", shown.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("、")) };
    figure.line = format!("![{}](artifact:{})", figure.alt, s(&figure.sha256));
}

/// `zt scholar <args>`: whether it succeeded, and its output lines (stdout, then stderr), as
/// `$said = & zt scholar … 2>&1` saw them.
fn zt_scholar(args: &[&str]) -> Result<(bool, Vec<String>)> {
    let said = std::process::Command::new("zt").arg("scholar").args(args).output().context("zt did not start")?;
    let mut lines: Vec<String> = String::from_utf8_lossy(&said.stdout).lines().map(str::to_string).collect();
    if !said.status.success() {
        lines.extend(String::from_utf8_lossy(&said.stderr).lines().map(str::to_string));
    }
    Ok((said.status.success(), lines))
}

/// `Get-BookDocumentLine`: the Work's own documents as Document links, for a Literature Card:
/// `原书文档：[原书 PDF](scholar:85) · [中英对照 Markdown](scholar:83) · …`; '' when it has none.
/// Runs `zt scholar sql` once, as the script did.
pub(crate) fn document_line(file_id: i64) -> Result<String> {
    let sql = format!(
        "SELECT id, kind, chinese_bilingual FROM work_files WHERE work_id = (SELECT work_id FROM work_files WHERE id = {file_id}) \
         AND availability = 'present' AND kind IN ('pdf', 'markdown') AND shown = 1 ORDER BY kind DESC, chinese_bilingual DESC, id"
    );
    let (ok, said) = zt_scholar(&["sql", &sql])?;
    if !ok {
        bail!("zt scholar sql failed: {}", said.join(" "));
    }
    let answer = ps::parse_json(&said.join("\n")).context("zt scholar sql printed no JSON")?;
    let mut links = Vec::new();
    for row in ps::each(&answer["rows"]) {
        let label = if eq(&s(&row[1]), "pdf") {
            "原书 PDF"
        } else if row[2].as_f64() == Some(1.0) || (row[2].is_string() && eq(&s(&row[2]), "1")) {
            "中英对照 Markdown"
        } else {
            "原文 Markdown"
        };
        links.push(format!("[{label}](scholar:{})", s(&row[0])));
    }
    if links.is_empty() {
        return Ok(String::new());
    }
    Ok(format!("原书文档：{}", links.join(" · ")))
}

/// The cached copy of a Scholar Archive document (`zt scholar file <id>`): its path.
pub(crate) fn document_path(file_id: i64) -> Result<String> {
    let (ok, said) = zt_scholar(&["file", &file_id.to_string()])?;
    if !ok {
        bail!("zt scholar file {file_id} failed");
    }
    let copy = ps::parse_json(&said.join("\n")).with_context(|| format!("zt scholar file {file_id} failed"))?;
    Ok(s(&copy["path"]))
}

/// The Scholar Archive file id in a ZET cache path such as `...\scholar-archive\files\83\...`.
pub(crate) fn file_id_in_path(source: &str) -> Option<i64> {
    ARCHIVE_PATH.captures(source).and_then(|c| c[1].parse().ok())
}

// --- attach-figures ---------------------------------------------------------------------------------

struct Card {
    address: String,
    title: String,
    body: String,
    text: String,
}

struct BookCard {
    card: Card,
    card_id: String,
    base_fingerprint: String,
    editable: bool,
}

impl BookCard {
    fn from_read(value: &Value, editable: bool) -> Self {
        Self {
            card: Card {
                address: s(&value["address"]),
                title: s(&value["title"]),
                body: s(&value["body"]),
                text: s(&value["text"]),
            },
            card_id: s(&value["card_id"]),
            base_fingerprint: calls::authored_fingerprint(value),
            editable,
        }
    }
}

fn read_book(zt: &mut Zt, key: &str) -> Result<Vec<BookCard>> {
    let export = zt.call("export_titles", json!({"tree": key, "workspace": "agent"}))?;
    let titles = export["titles"].as_array().context("figure title export has no titles")?;
    let revision = export["archive_revision"].as_u64()
        .context("figure title export has no archive revision")?;
    if export["complete"] != true || export["count"].as_u64() != Some(titles.len() as u64) {
        bail!("incomplete figure title export for `{key}`");
    }
    let titles: Vec<&Value> = titles.iter()
        .filter(|title| eq(title["workspace"].as_str().unwrap_or_default(), "agent"))
        .collect();
    let addresses = titles.iter()
        .map(|title| {
            title["address"].as_str().filter(|at| !at.is_empty()).map(str::to_owned)
                .context("figure title export has a Card without an address")
        })
        .collect::<Result<Vec<_>>>()?;
    if !addresses.iter().any(|at| eq(at, key)) {
        bail!("figure title export has no agent Literature Card for `{key}`");
    }
    let (read, _) = match zt.cards_with_identity(&addresses, "text") {
        Err(error) if error.to_string().contains("archive identity changed") => {
            bail!("archive identity changed during figure Card reads");
        }
        Err(error) if error.to_string().contains("required addresses; missing") => {
            bail!("changing view between figure title export and Card reads: {error}");
        }
        result => result?,
    };
    if read.archive_revision != revision {
        bail!("changing view between figure title export and Card reads");
    }
    let in_tree = Regex::new(&format!("(?i)^{}/", regex::escape(key)))?;
    let anchor = Regex::new(&format!("(?i)^{}/\\d+$", regex::escape(key)))?;
    titles.into_iter().zip(read.cards)
        .map(|(title, value)| {
            let at = value["address"].as_str().context("figure Card read has no address")?;
            // Bind each body to the same titled Card. The bulk read also verifies the
            // archive identity across its chunks.
            if ["address", "card_id", "workspace", "type"].iter().any(|&field| title[field] != value[field]) {
                bail!("figure title export and Card read disagree for `{at}`");
            }
            let editable = in_tree.is_match(at) && !anchor.is_match(at)
                && !eq(value["type"].as_str().unwrap_or_default(), "hub");
            Ok(BookCard::from_read(&value, editable))
        })
        .collect()
}

/// The figures in the book's order (their first appearance in the text, then their path), and one entry per
/// label and image: a figure of several panels (图 1.1 as two maps) names every panel under its label, in order.
/// The attach step had kept one image per label, the first by file path (a hash), so later panels were lost.
fn attach_order(figures: &CiMap<Figure>) -> (Vec<(Figure, Vec<Mention>)>, Vec<(String, usize)>) {
    let counts = reference_counts(figures);
    let mut ordered: Vec<(Figure, Vec<Mention>)> = figures
        .iter()
        .map(|(_, f)| {
            let patterns = f.labels.iter().map(|l| Mention::new(l)).collect();
            let mut figure = f.clone();
            figure.shared_bytes = counts[&s(&f.sha256)] > 1;
            (figure, patterns)
        })
        .collect();
    ps::ps_sort(&mut ordered, |a, b| a.0.position.cmp(&b.0.position).then_with(|| ps::culture_cmp(&s(&a.0.path), &s(&b.0.path))));
    let mut by_label: Vec<(String, usize)> = Vec::new();
    for (i, (figure, _)) in ordered.iter().enumerate() {
        for label in figure.labels.iter().chain((figure.labels.is_empty() && !figure.cite.is_empty()).then_some(&figure.cite)) {
            by_label.push((label.clone(), i));
        }
    }
    (ordered, by_label)
}

/// `Get-MentionText`: image alt text and Link targets are not mentions.
fn mention_text(block: &str) -> String {
    let t = ALT_OR_LINK.replace_all(block, "");
    WIKI_LINK.replace_all(&t, "").into_owned()
}

/// A broad filter for add_figures. It shares Mention's patterns and also admits Cards that
/// already show a panel, so another panel can be attached without a printed mention.
fn figure_matcher(figures: &[(Figure, Vec<Mention>)]) -> Result<RegexSet> {
    let mut patterns = HashSet::new();
    let mut later_labels: HashSet<&str> = HashSet::new();
    for (figure, mentions) in figures.iter().rev() {
        patterns.extend(mentions.iter().map(|mention| mention.0.as_str().to_owned()));
        if figure.labels.iter().any(|label| later_labels.contains(label.as_str())) {
            patterns.insert(regex::escape(&format!("artifact:{}", s(&figure.sha256))));
        }
        later_labels.extend(figure.labels.iter().map(String::as_str));
    }
    Ok(RegexSet::new(patterns)?)
}

fn has_markup_after_mention_start(text: &str) -> bool {
    text.rfind("[[").max(text.rfind("!["))
        .is_some_and(|at| MENTION_START.is_match(&text[..at]))
}

fn matches_figure(card: &Card, matcher: &RegexSet) -> bool {
    if matcher.is_empty() {
        return false;
    }
    matcher.is_match(&card.title) || matcher.is_match(&card.body)
        // Stripped links or images can leave a joined mention. Use the same paragraph
        // boundaries and markup removal as add_figures for that case.
        || (has_markup_after_mention_start(&card.body) && BLOCKS.split(card.body.trim()).any(|block| {
            has_markup_after_mention_start(block) && matcher.is_match(&mention_text(block))
        }))
}

fn plan_figures(
    cards: &[BookCard],
    by_label: &[(String, usize)],
    figures: &[(Figure, Vec<Mention>)],
    related: &HashMap<String, HashSet<String>>,
) -> Result<(Vec<Value>, usize)> {
    let matcher = figure_matcher(figures)?;
    let none = HashSet::new();
    let mut candidates = 0;
    let mut plan = Vec::new();
    for entry in cards.iter().filter(|entry| entry.editable) {
        let card = &entry.card;
        let associations = related.get(&card.address);
        if associations.is_none() && !matches_figure(card, &matcher) {
            continue;
        }
        candidates += 1;
        if let Some((body, added)) = add_figures(card, by_label, figures, associations.unwrap_or(&none)) {
            plan.push(json!({"address": card.address, "title": card.title, "figures": added, "body": body, "base": card.text}));
        }
    }
    Ok((plan, candidates))
}

/// `Add-FiguresToBody`: the Card's new body and the alt texts of the figures it gains, or None.
/// `related`: the sha256 of the figures a DeepSeek reader found related to this Card, named in it or not.
fn add_figures(card: &Card, by_label: &[(String, usize)], figures: &[(Figure, Vec<Mention>)], related: &HashSet<String>) -> Option<(String, Vec<String>)> {
    let body = card.body.trim();
    let blocks: Vec<&str> = BLOCKS.split(body).filter(|b| !b.trim().is_empty()).collect();
    // Whether a chart or code fence is still open after each block.
    let mut open = vec![false; blocks.len()];
    let mut inside = false;
    for (b, block) in blocks.iter().enumerate() {
        for line in block.split('\n') {
            if FENCE.is_match(line) {
                inside = !inside;
            }
        }
        open[b] = inside;
    }
    let mut after: HashMap<i64, Vec<String>> = HashMap::new();
    let mut added: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for (_, at_figure) in by_label {
        let (figure, patterns) = &figures[*at_figure];
        let sha = s(&figure.sha256);
        if !seen.insert((sha.clone(), &figure.alt)) {
            continue;
        }
        if shows_reference(body, figure, &format!("artifact:{sha}"), figure.shared_bytes) {
            continue;
        }
        let named = |t: &str| patterns.iter().any(|p| p.is_in(t));
        // A later panel of a figure the Card already shows goes right after the last earlier panel there.
        let earlier: Vec<String> = figures[..*at_figure]
            .iter()
            .filter(|(other, _)| other.labels.iter().any(|label| figure.labels.contains(label)))
            .map(|(other, _)| format!("artifact:{}", s(&other.sha256)))
            .collect();
        let mut at: Option<i64> = (0..blocks.len()).rev().find(|b| earlier.iter().any(|artifact| blocks[*b].contains(artifact.as_str()))).map(|b| b as i64);
        for b in 0..blocks.len() {
            if at.is_some() {
                break;
            }
            let open_before = b > 0 && open[b - 1];
            if !open_before && named(&mention_text(blocks[b])) {
                at = Some(b as i64);
                break;
            }
        }
        let mut at = match at {
            Some(at) => at,
            None if named(&card.title) => -1,
            None if related.contains(&sha) => {
                // A related figure the Card never names goes after its last paragraph, before the source line.
                (0..blocks.len() as i64).rev().find(|b| !blocks[*b as usize].trim_start().starts_with("来源"))
                    .unwrap_or(if blocks.is_empty() { -1 } else { 0 })
            }
            None => continue,
        };
        // A mention in a block that opens a fence goes after the fence closes.
        while at >= 0 && open[at as usize] && ((at + 1) as usize) < blocks.len() {
            at += 1;
        }
        after.entry(at).or_default().push(figure.line.clone());
        added.push(figure.alt.clone());
    }
    if added.is_empty() {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    if let Some(lines) = after.get(&-1) {
        out.extend(lines.iter().cloned());
    }
    for (b, block) in blocks.iter().enumerate() {
        out.push(block.to_string());
        if let Some(lines) = after.get(&(b as i64)) {
            out.extend(lines.iter().cloned());
        }
    }
    Some((out.join("\n\n"), added))
}

/// A figure's caption: the first lines of text after its image, in English and Chinese, cut to 300 characters.
/// The converter's OCR of the image is no caption.
pub(crate) fn caption_of(text: &str, name: &str) -> String {
    let text = strip_converter_blocks(text);
    let lines: Vec<&str> = text.lines().collect();
    let Some(at) = lines.iter().position(|line| image_name(line).as_deref() == Some(name)) else {
        return String::new();
    };
    let taken: Vec<&str> = lines[at + 1..].iter().map(|l| l.trim()).filter(|l| !l.is_empty() && image_name(l).is_none()).take(2).collect();
    ps::cut16(&taken.join(" "), 300)
}

/// The faults of one reader's answer: a Card that is not the job's, a label that is not the book's.
fn answer_faults(answer: &Value, cards: &HashSet<String>, labels: &HashSet<String>) -> Vec<String> {
    let Some(links) = answer["links"].as_array() else {
        return vec!["the answer has no `links` list".to_string()];
    };
    let mut faults = Vec::new();
    for link in links {
        let card = s(&link["card"]);
        if !cards.contains(&card) {
            faults.push(format!("`{card}` is not a Card of this job"));
        }
        for figure in ps::ps_items(&link["figures"]).iter().map(s) {
            if !labels.contains(&figure) {
                faults.push(format!("`{figure}` is not a label of the figure list"));
            }
        }
    }
    faults
}

/// `figures -Step precheck`: the reader's SELF-CHECK.
fn precheck(staging: &str, job: &str) -> Result<i32> {
    let work = ps::join_path(staging, "figures");
    let scope = util::read_json(ps::join_path(&work, &format!("scope/{job}.json")))?;
    let list = util::read_json(ps::join_path(&work, "list.json"))?;
    let cards: HashSet<String> = ps::ps_items(&scope["cards"]).iter().map(s).collect();
    let labels: HashSet<String> = ps::ps_items(&list["figures"]).iter().flat_map(|f| ps::ps_items(&f["labels"])).map(|l| s(&l)).collect();
    let faults = match util::read_json(ps::join_path(&work, &format!("out/{job}.json"))) {
        Ok(answer) => answer_faults(&answer, &cards, &labels),
        Err(error) => vec![format!("the answer cannot be read: {error}")],
    };
    let mut lines = faults.clone();
    lines.push(format!("faults: {}", faults.len()));
    util::print_lines(&lines)?;
    Ok(if faults.is_empty() { 0 } else { 1 })
}

fn kind_name(kind: &str) -> &'static str {
    match kind {
        "chart" => "统计图",
        "map" => "地图",
        "photo" => "照片或绘画",
        "diagram" => "示意图",
        "table" => "表格",
        "text" => "文字图像",
        "logo" => "标志",
        _ => "图像",
    }
}

/// Cards of one reader job. Nobel lecture cost test, 2026-11-05: jobs of 41 and 76 Cards cost 83% less than five
/// one-group jobs and kept their coverage. A job counts Cards, not groups: a top-level section of a reorganized tree
/// holds up to 150 Cards, and three of them made jobs of 410 Cards that found half the pairs (atkinson2015lectures).
const CARDS_PER_JOB: usize = 80;

/// The reader jobs: the book's Cards in reading order, `CARDS_PER_JOB` to a job.
fn reader_jobs(by_group: BTreeMap<u64, Vec<String>>) -> Vec<Vec<String>> {
    let cards: Vec<String> = by_group.into_values().flatten().collect();
    cards.chunks(CARDS_PER_JOB).map(<[String]>::to_vec).collect()
}

/// `figures -Step plan`: the book's figure list, and one reader job per `CARDS_PER_JOB` Cards of notes.
fn plan_jobs(zt: &mut Zt, key: &str, staging: &str, source: &str, ordered: &[(Figure, Vec<Mention>)]) -> Result<i32> {
    let work = ps::join_path(staging, "figures");
    // Every figure is read through its explanation; one without it waits for the explanation pass.
    let open = ordered.iter().filter(|(f, _)| current_explanation(f).is_none()).count();
    if open > 0 {
        util::print_line(&util::compact(&json!({ "ok": false, "code": "explanations_open", "open": open, "error": format!("{open} figures have no explanation: run zt-figure-explain first") })))?;
        return Ok(1);
    }
    // A start writes the whole pass: the finish reads every answer in out/, so an earlier pass's answers go first.
    for folder in ["jobs", "scope", "out"] {
        let path = ps::join_path(&work, folder);
        if ps::exists(&path) {
            std::fs::remove_dir_all(&path)?;
        }
        std::fs::create_dir_all(&path)?;
    }
    let text = if source.is_empty() { String::new() } else { util::read_text(source)? };
    let mut rows = Vec::new();
    let mut lines = vec!["# 全书图表表".to_string(), String::new()];
    for (figure, _) in ordered.iter().filter(|(f, _)| !f.cite.is_empty()) {
        let name = s(&figure.path).rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        let caption = caption_of(&text, &name);
        let printed = if figure.labels.is_empty() { String::new() } else { format!("，书中编号 {}", figure.labels.join("、")) };
        let held = current_explanation(figure).cloned().unwrap_or_default();
        lines.push(format!("- {}（{}{printed}）：{} ｜ 图像说明：{}", figure.cite, kind_name(&s(&held["kind"])), caption, s(&held["explanation"]).replace('\n', " ")));
        rows.push(json!({ "labels": [figure.cite], "caption": caption, "sha256": figure.sha256 }));
    }
    let count = rows.len();
    util::write_atomic(&ps::join_path(&work, "list.json"), &serde_json::to_string_pretty(&json!({ "figures": rows }))?)?;
    util::write_atomic(&ps::join_path(&work, "list.md"), &format!("{}\n", lines.join("\n")))?;
    util::write_atomic(&ps::join_path(&work, "instructions.md"), include_str!("../../../scripts/book-digest/dsh-figure-instructions.zh.md"))?;
    let mut jobs = Vec::new();
    if count > 0 {
        let tree = zt.call("get_tree", json!({ "tree": key }))?;
        let summaries = ps::ps_items(&tree["cards"]);
        let group = Regex::new(&format!("(?i)^{}/(\\d+)\\|", regex::escape(key)))?;
        let literature = HashSet::from([key.to_string()]);
        let anchors = HashMap::from([(key.to_string(), util::read_json(ps::join_path(staging, "manifest.json"))?["groups"].as_array().map_or(0, Vec::len))]);
        let mut by_group: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for card in &summaries {
            let address = s(&card["address"]);
            if !["idea", "event", "finding"].contains(&zt_check::graph::category(card, &literature, &anchors).as_str()) {
                continue;
            }
            if let Some(caps) = group.captures(&address) {
                by_group.entry(caps[1].parse()?).or_default().push(address);
            }
        }
        for (k, addresses) in reader_jobs(by_group).into_iter().enumerate() {
            let id = format!("j{:03}", k + 1);
            let mut body = format!("# 第 {} 批\n\n答案路径：`{}`\nSELF-CHECK: zt-digest figures -Step precheck -CitationKey {key} -Staging \"{staging}\" -Job {id}\n", k + 1, ps::join_path(&work, &format!("out/{id}.json")));
            for chunk in addresses.chunks(200) {
                for card in zt.cards(chunk, "text")?.cards {
                    body.push_str(&format!("\n## `{}` {}\n\n{}\n", s(&card["address"]), s(&card["title"]), s(&card["body"])));
                }
            }
            let job_file = ps::join_path(&work, &format!("jobs/{id}.md"));
            util::write_atomic(&job_file, &body)?;
            util::write_atomic(&ps::join_path(&work, &format!("scope/{id}.json")), &serde_json::to_string(&json!({ "cards": addresses }))?)?;
            jobs.push(json!({
                "id": format!("figures-{id}"), "unit": "run", "token": 1,
                "files": [ps::join_path(&work, "instructions.md"), ps::join_path(&work, "list.md"), job_file],
                "prompt": "按图表核对任务生成 JSON 答案并运行 SELF-CHECK。",
                "output": ps::join_path(&work, &format!("out/{id}.json")),
            }));
        }
    }
    let chunks = jobs.len().div_ceil(8);
    for (k, chunk) in jobs.chunks(8).enumerate() {
        util::write_atomic(&ps::join_path(&work, &format!("jobs-{:03}.json", k + 1)), &serde_json::to_string_pretty(chunk)?)?;
    }
    let file = ps::join_path(&work, "jobs.json");
    util::write_atomic(&file, &serde_json::to_string_pretty(&jobs)?)?;
    util::print_line(&util::compact(&json!({ "ok": true, "figures": count, "jobs": jobs.len(), "chunks": chunks, "file": file })))?;
    Ok(0)
}

/// The readers' answers: each Card and the sha256 of the figures related to it.
fn read_answers(staging: &str, ordered: &[(Figure, Vec<Mention>)]) -> Result<HashMap<String, HashSet<String>>> {
    let mut related: HashMap<String, HashSet<String>> = HashMap::new();
    let folder = ps::join_path(staging, "figures/out");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Ok(related);
    };
    let by_id: HashMap<&str, &Figure> = ordered.iter().filter(|(f, _)| !f.cite.is_empty()).map(|(f, _)| (f.cite.as_str(), f)).collect();
    for entry in entries {
        let answer = util::read_json(entry?.path().to_string_lossy().as_ref())?;
        for link in ps::ps_items(&answer["links"]) {
            let shown = related.entry(s(&link["card"])).or_default();
            for label in ps::ps_items(&link["figures"]).iter().map(s) {
                if let Some(figure) = by_id.get(label.as_str()) {
                    shown.insert(s(&figure.sha256));
                }
            }
        }
    }
    Ok(related)
}

const FIGURE_BATCH_ITEMS: usize = 64;
const FIGURE_BATCH_BYTES: usize = 900 * 1024;

fn document_change(root: &Card, documents: &str) -> Option<Value> {
    (!documents.is_empty() && !SCHOLAR_LINK.is_match(&root.body)).then(|| json!({
        "address": root.address,
        "body": format!("{}\n\n{documents}", root.body.trim_end()),
        "base": root.text,
    }))
}

fn edit_batches<'a>(
    cards: &[BookCard],
    changes: impl IntoIterator<Item = &'a Value>,
    max_items: usize,
) -> Result<Vec<Vec<Value>>> {
    let max_items = max_items.clamp(1, FIGURE_BATCH_ITEMS);
    let by_address: HashMap<&str, &BookCard> = cards.iter().map(|card| (card.card.address.as_str(), card)).collect();
    let mut batches = Vec::new();
    let mut items = Vec::new();
    let mut bytes = 0;
    for change in changes {
        let at = change["address"].as_str().context("figure edit has no address")?;
        let card = by_address.get(at).with_context(|| format!("figure edit has no Card read for `{at}`"))?;
        let body = change["body"].as_str().with_context(|| format!("figure edit for `{at}` has no body"))?;
        if body.len() > FIGURE_BATCH_BYTES {
            bail!("figure edit for `{at}` exceeds {FIGURE_BATCH_BYTES} authored bytes");
        }
        if items.len() == max_items || bytes + body.len() > FIGURE_BATCH_BYTES {
            batches.push(std::mem::take(&mut items));
            bytes = 0;
        }
        bytes += body.len();
        let arguments = json!({"at": at, "card_id": card.card_id, "body": body, "base_fingerprint": card.base_fingerprint});
        // The same guarded edit retains its identity even when a rerun plans fewer edits
        // or uses different chunk boundaries.
        let id = crate::canon::hash_value(&arguments);
        items.push(json!({
            "tool": "edit_card", "arguments": arguments,
            "op_key": format!("figures/attach/1/edit/{id}"), "client_ref": id,
        }));
    }
    if !items.is_empty() {
        batches.push(items);
    }
    Ok(batches)
}

fn apply_edits(zt: &mut Zt, batches: Vec<Vec<Value>>) -> Result<Option<Value>> {
    let mut replayed = Vec::new();
    for items in batches {
        let raw = zt.request("apply_batch", json!({"items": items}))?;
        if zt_check::mcp::reply_error(&raw).is_some()
            && let Some(refusal) = calls::refusal_of(&raw).or_else(|| {
                serde_json::from_str::<Value>(&zt_check::mcp::reply_text(&raw)).ok()
            })
            && (refusal["code"] == "write_conflict"
                || matches!(refusal["error"].as_str(), Some("card_check" | "check_incomplete")))
        {
            return Ok(Some(refusal));
        }
        let reply = calls::identified_batch_reply(raw, "figure apply_batch reply is not JSON")?;
        let receipts = reply["results"].as_array().context("figure apply_batch reply has no receipts")?;
        if receipts.len() != items.len() || receipts.iter().zip(&items).any(|(receipt, item)| {
            receipt["op_key"] != item["op_key"] || receipt["client_ref"] != item["client_ref"]
                || !receipt["replayed"].is_boolean() || receipt["result"]["address"] != item["arguments"]["at"]
                || receipt["result"]["card_id"] != item["arguments"]["card_id"]
        }) {
            bail!("figure apply_batch reply does not match the requested edits");
        }
        replayed.extend(receipts.iter().filter(|row| row["replayed"] == true)
            .map(|row| row["result"].clone()));
    }
    if !replayed.is_empty() {
        let addresses = replayed.iter().map(|result| &result["address"]).collect::<Vec<_>>();
        let live = zt.call("get_cards", json!({"addresses": addresses, "view": "text"}))
            .context("cannot verify live Cards for replayed figure edits")?;
        verify_replayed_edits(&replayed, &live)?;
    }
    Ok(None)
}

fn verify_replayed_edits(replayed: &[Value], live: &Value) -> Result<()> {
    let cards = live["cards"].as_array().context("replayed figure Card read has no cards")?;
    let by_address = cards.iter().filter_map(|card| Some((card["address"].as_str()?, card)))
        .collect::<HashMap<_, _>>();
    for result in replayed {
        let at = result["address"].as_str().context("replayed figure edit has no address")?;
        let matches = by_address.get(at).is_some_and(|card| {
            card["card_id"] == result["card_id"]
                && card["body"].is_string()
                && result["after_fingerprint"].as_str() == Some(calls::authored_fingerprint(card).as_str())
        });
        if !matches {
            bail!("replayed figure edit at {at} no longer matches live Card; retry with fresh state or check archive");
        }
    }
    Ok(())
}

fn updated_bodies<'a>(
    cards: &'a [BookCard], changes: impl IntoIterator<Item = &'a Value>,
) -> HashMap<&'a str, &'a str> {
    let mut bodies: HashMap<&str, &str> = cards.iter()
        .map(|entry| (entry.card.address.as_str(), entry.card.body.as_str())).collect();
    for change in changes {
        if let (Some(at), Some(body)) = (change["address"].as_str(), change["body"].as_str()) {
            bodies.insert(at, body);
        }
    }
    bodies
}

fn reference_counts(figures: &CiMap<Figure>) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for (_, figure) in figures.iter() {
        *counts.entry(s(&figure.sha256)).or_insert(0usize) += 1;
    }
    counts
}

fn shows_reference(body: &str, figure: &Figure, artifact: &str, shared: bool) -> bool {
    if !body.contains(artifact) { return false; }
    !shared || ((!figure.alt.is_empty() || figure.labels.is_empty())
        && body.contains(&format!("![{}]({artifact})", figure.alt)))
        || figure.labels.iter().any(|label| body.contains(&format!("![图 {label}]({artifact})")))
}

/// Legacy SHA lists and the authoritative disposition of each source reference.
fn figure_presence(
    figures: &CiMap<Figure>,
    bodies: &HashMap<&str, &str>,
    digested: Option<&str>,
) -> (Vec<String>, Vec<String>, Vec<Value>, Vec<Value>) {
    let mut shown = Vec::new();
    let mut outside = Vec::new();
    let mut logos = Vec::new();
    let mut references = Vec::new();
    let counts = reference_counts(figures);
    let mut classified = HashSet::new();
    for (name, figure) in figures.iter() {
        let sha = s(&figure.sha256);
        let artifact = format!("artifact:{sha}");
        // The bytes alone cannot tell a publisher mark from a labelled use of it.
        let visible = !sha.is_empty() && bodies.values().any(|body| {
            shows_reference(body, figure, &artifact, counts[&sha] > 1)
        });
        let (outcome, reason) = if visible {
            shown.push(sha.clone());
            ("shown", "card_image")
        } else if is_decorative_logo(figure) {
            if classified.insert(sha.clone()) {
                outside.push(sha.clone());
                logos.push(json!({"sha256":sha,"outcome":"outside","reason":"decorative_logo"}));
            }
            ("outside", "decorative_logo")
        } else if !sha.is_empty() && digested.is_some_and(|text| !text.contains(&artifact)) {
            outside.push(sha.clone());
            ("outside", "outside_digested_range")
        } else {
            ("unmatched", "no_matching_card")
        };
        references.push(json!({"ref":name,"sha256":figure.sha256,"outcome":outcome,"reason":reason}));
    }
    (shown, outside, logos, references)
}

/// `zt-digest figures` (attach-figures.ps1).
pub fn cli(argv: &[String]) -> Result<i32> {
    if argv.iter().any(|arg| arg.starts_with("explain-") || arg.starts_with("-Step:explain-")) {
        return crate::figure_explain::cli(argv);
    }
    let params = ["CitationKey", "FileId", "Staging", "Source", "MinFigureBytes", "Report", "Batch", "FiguresFile", "Step", "Job"];
    let a = Args::parse(&util::bind_positional(argv, &params)?, &params, &["NoDocuments", "Apply"])?;
    let key = a.required("CitationKey")?;
    if key.is_empty() {
        bail!("-CitationKey is required");
    }
    if a.str("Step") == "precheck" {
        return precheck(&a.required("Staging")?, &a.required("Job")?);
    }
    let mut file_id = a.int_or("FileId", 0)?;
    let staging = a.str("Staging");
    let mut source = a.str("Source");
    let min_bytes = a.int_or("MinFigureBytes", 3000)?;
    let report = a.str("Report");
    let batch = a.int_or("Batch", FIGURE_BATCH_ITEMS as i64)?.clamp(1, FIGURE_BATCH_ITEMS as i64) as usize;
    let figures_file = a.str("FiguresFile");
    let no_documents = a.flag("NoDocuments");
    let apply = a.flag("Apply");

    if !staging.is_empty() {
        let manifest = ps::parse_json(&util::read_text(ps::join_path(&staging, "manifest.json"))?)?;
        if source.is_empty() {
            source = s(&manifest["source"]);
        }
        if file_id == 0 && ps::truthy(&manifest["file_id"]) {
            file_id = ps::int(&manifest["file_id"])?;
        }
    }
    if file_id == 0
        && let Some(id) = file_id_in_path(&source)
    {
        file_id = id;
    }
    let mut figures: CiMap<Figure> = CiMap::new();
    if !figures_file.is_empty() {
        let listed = ps::parse_json(&util::read_text(&figures_file)?)?;
        for (index, f) in ps::each(&listed["figures"]).into_iter().enumerate() {
            let name = s(&f["name"]);
            if name.trim().is_empty() || figures.contains(&name) {
                bail!("missing or duplicate prepared figure reference: {name}");
            }
            figures.insert(
                &name,
                Figure {
                    sha256: f["sha256"].clone(),
                    path: f["path"].clone(),
                    explanation: f["explanation"].clone(),
                    cite: if is_decorative_logo_value(f) { String::new() } else { s(&f["cite"]) },
                    stored: String::new(),
                    shared_bytes: false,
                    labels: ps::ps_items(&f["labels"]).iter().map(s).collect(),
                    alt: s(&f["alt"]),
                    line: s(&f["line"]),
                    // A figures file keeps its list order unless it names each figure's place in the text.
                    position: f["position"].as_u64().map(|n| n as usize).unwrap_or(index),
                },
            );
        }
    } else {
        if file_id == 0 {
            bail!("give -FileId (the book Markdown's Scholar Archive file id), or a -Staging or -Source that names it");
        }
        if source.is_empty() || !ps::exists(&source) {
            source = document_path(file_id)?;
        }
        let text = util::read_text(&source)?;
        figures = book_figures(&text, file_id, min_bytes)?;
    }

    let mut zt = crate::zt::start()?;
    // R328 (§15.2): attaching figures edits the book's Cards. The plan (no -Apply) writes only its
    // report file; `-Apply` stops before the first Card when the book's Literature tree is locked.
    if apply
        && let Some(refusal) = crate::lockcheck::preflight_strict(&mut zt, "figures", "apply", &key)?
    {
        return crate::lockcheck::stop("figures", &refusal);
    }
    let (ordered, by_label) = attach_order(&figures);
    if a.str("Step") == "plan" {
        return plan_jobs(&mut zt, &key, &staging, &source, &ordered);
    }
    // The DeepSeek readers' answers: Card address -> the figures related to it.
    let related = read_answers(&staging, &ordered)?;

    let cards = util::retry_changing_view(
        true, &util::CHANGING_VIEW_WAITS,
        |seconds| std::thread::sleep(std::time::Duration::from_secs(seconds)),
        || read_book(&mut zt, &key),
    )?;
    let (plan, candidates) = plan_figures(&cards, &by_label, &ordered, &related)?;

    // --- the Literature Card's documents ---
    let documents = if no_documents || file_id == 0 { String::new() } else { document_line(file_id)? };
    let root = cards.iter().find(|entry| eq(&entry.card.address, &key))
        .with_context(|| format!("figure Card read has no Literature Card for `{key}`"))?;
    let root_change = document_change(&root.card, &documents);
    if apply {
        let batches = edit_batches(&cards, plan.iter().chain(root_change.iter()), batch)?;
        if let Some(refusal) = apply_edits(&mut zt, batches)? {
            util::print_line(&util::compact(&refusal))?;
            let message = refusal["message"].as_str().or_else(|| refusal["error"].as_str())
                .unwrap_or("edit refused");
            util::emit_err(&format!("zt-digest figures: {message}"));
            return Ok(1);
        }
    }

    // Which figures a Card of the book already shows (a Card the writer gave the image, or an earlier
    // attach), and which lie outside the digested range: the stage publication counts neither as a gap.
    let bodies = updated_bodies(&cards, plan.iter().chain(root_change.iter()));
    let digested = if staging.is_empty() { None } else { util::read_text(ps::join_path(&staging, "book.zh.md")).ok() };
    let (already, outside, classifications, references) = figure_presence(&figures, &bodies, digested.as_deref());
    if !report.is_empty() {
        let value = json!({ "citation_key": key, "file_id": file_id, "cards": plan, "literature": root_change,
            "shown": already, "outside": outside, "classifications": classifications, "reference_classifications":references });
        std::fs::write(&report, ps::json_pretty(&value)).with_context(|| format!("failed to write {report}"))?;
    }
    let labelled = figures.iter().filter(|(_, f)| !f.labels.is_empty()).count();
    let shown: usize = plan.iter().map(|p| ps::ps_count(&p["figures"])).sum();
    let sample: Vec<String> = plan
        .iter()
        .take(8)
        .map(|p| format!("{} <- {}", s(&p["address"]), ps::ps_items(&p["figures"]).iter().map(s).collect::<Vec<_>>().join(", ")))
        .collect();
    util::print_line(&ps::json_compact(&json!({
        "citation_key": key,
        "file_id": file_id,
        "applied": apply,
        "figures": figures.len(),
        "labelled": labelled,
        "candidates": candidates,
        "book_cards": candidates,
        "cards": plan.len(),
        "shown": shown,
        "already_shown": already.len(),
        "outside": outside.len(),
        "documents": documents,
        "literature": root_change.is_some(),
        "sample": sample,
    })))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// atkinson2015lectures: `Figure 10–4` was cut to `10`, so a whole chapter's figures shared one label and a Card
    /// naming one of them showed them all. scheiner2022baghdad: `FIGURE I.1` was cut to `I`.
    #[test]
    fn a_printed_number_is_read_whole_with_any_dash_and_a_roman_chapter() {
        assert_eq!(labels("Figure 10–4 Non-single-peaked preferences."), vec!["10-4"]);
        assert_eq!(labels("FIGURE 12—2 Directions of improvement"), vec!["12-2"]);
        assert_eq!(labels("图 10–4 非单峰偏好"), vec!["10-4"]);
        assert_eq!(labels("FIGURE I.1 Al-Bīrūnī's horoscope"), vec!["I.1"]);
        assert_eq!(labels("FIGURE IV Something"), vec!["IV", "四"]);
    }

    #[test]
    fn a_card_naming_one_figure_of_a_chapter_does_not_name_its_siblings() {
        let figure = Mention::new("2-3");
        assert!(figure.is_in("见图 2–3。"), "the book's en dash");
        assert!(figure.is_in("见图 2-3。"));
        assert!(!figure.is_in("见图 2–1 与图 2–30。"));
        assert!(!Mention::new("2-1").is_in("见图 2–3。"));
    }

    #[test]
    fn every_figure_goes_by_its_own_id_in_the_readers_list() {
        let kept = json!({ "figures": [
            { "name": "a.jpg", "sha256": "aa", "path": "B/a.jpg" },
            { "name": "b.jpg", "sha256": "bb", "path": "B/b.jpg" },
        ]});
        let figures = figures_from_text("![](i/a.jpg)\n\nFigure 2–1 One.\n\n![](i/b.jpg)\n\nFigure 2–2 Two.", &kept).unwrap();
        assert_eq!(figures.get("a.jpg").unwrap().cite, "F1");
        assert_eq!(figures.get("b.jpg").unwrap().cite, "F2");
        assert_eq!(figures.get("b.jpg").unwrap().labels, vec!["2-2"]);
    }

    #[test]
    fn a_reader_takes_eighty_cards_in_reading_order_however_large_a_section_is() {
        let groups: BTreeMap<u64, Vec<String>> = [(1, 200), (2, 10), (3, 30)].into_iter().map(|(n, size)| (n, (0..size).map(|k| format!("k/{n}|{k}")).collect())).collect();
        let jobs = reader_jobs(groups);
        assert_eq!(jobs.iter().map(Vec::len).collect::<Vec<_>>(), vec![80, 80, 80]);
        assert_eq!(jobs[0][0], "k/1|0");
        assert_eq!(jobs[2][40], "k/2|0", "the groups keep their order across a job's edge");
    }

    #[test]
    fn the_reader_reads_nothing_else_and_goes_over_the_list_twice() {
        let text = include_str!("../../../scripts/book-digest/dsh-figure-instructions.zh.md");
        assert!(text.contains("不读取、不列出、不搜索任何文件"), "the reader needs no file: all of it is in the message");
        assert!(text.contains("第二遍反过来"), "the second pass goes figure by figure");
    }

    #[test]
    fn a_figure_is_shown_by_any_card_body_and_outside_when_the_digest_never_holds_it() {
        let mut figures: CiMap<Figure> = CiMap::new();
        for (name, sha) in [("map.jpg", "aa"), ("chart.jpg", "bb"), ("barcode.jpg", "cc"), ("new.jpg", "dd")] {
            figures.insert(name, Figure { sha256: json!(sha), ..Figure::default() });
        }
        let bodies = HashMap::from([("K/1", "图 1.1 ![图 1.1](artifact:aa)"), ("K/1|a", "planned ![图 2](artifact:bb)")]);
        let digested = "![](artifact:aa)\n![](artifact:bb)\n![](artifact:dd)";
        let (shown, outside, classifications, _) = figure_presence(&figures, &bodies, Some(digested));
        assert_eq!(shown, vec!["aa", "bb"]);
        assert_eq!(outside, vec!["cc"], "the barcode after the end heading is outside; the unshown in-range figure is not");
        assert!(classifications.is_empty());
        let (_, unknown, _, _) = figure_presence(&figures, &bodies, None);
        assert!(unknown.is_empty(), "with no digested text nothing is called outside");
    }

    #[test]
    fn shared_image_bytes_do_not_merge_a_logo_and_a_printed_figure() {
        let mut figures = CiMap::new();
        let mut mark = Figure {
            sha256: json!("aa"),
            explanation: json!({"image_sha256":"aa","kind":"logo","explanation":"Publisher mark."}),
            ..Figure::default()
        };
        figures.insert("logo.jpg", mark.clone());
        mark.labels.push("IV".into());
        mark.alt = "图 IV".into();
        mark.line = "![图 IV](artifact:aa)".into();
        figures.insert("chart.jpg", mark);
        let (ordered, by_label) = attach_order(&figures);
        let card = Card { address: "K/1".into(), title: "示例".into(),
            body: "图 IV 给出结果。\n\n![](artifact:aa)".into(), text: String::new() };
        let (body, added) = add_figures(&card, &by_label, &ordered, &HashSet::new()).unwrap();
        assert_eq!(added, ["图 IV"]);
        assert!(body.contains("![图 IV](artifact:aa)"));
        for (body, logo, chart) in [("", "outside", "unmatched"), ("![图 IV](artifact:aa)", "outside", "shown"),
            ("![](artifact:aa)", "shown", "unmatched")] {
            let (_, _, _, rows) = figure_presence(&figures, &HashMap::from([("B", body)]), None);
            assert_eq!(rows[0]["outcome"], logo);
            assert_eq!(rows[1]["outcome"], chart);
        }
    }

    #[test]
    fn unshown_decorative_logos_publish_an_outside_reason_and_shown_logos_win() {
        let mut figures: CiMap<Figure> = CiMap::new();
        for (file, sha) in [("first.jpg", "aa"), ("copy.jpg", "aa"), ("shown.jpg", "bb")] {
            figures.insert(file, Figure {
                sha256: json!(sha),
                explanation: json!({"image_sha256":sha,"kind":"logo","explanation":"Publisher mark."}),
                ..Figure::default()
            });
        }
        let bodies = HashMap::from([("K/1", "![](artifact:bb)")]);
        for digested in [None, Some("![](artifact:aa)\n![](artifact:bb)")] {
            let (shown, outside, classifications, _) = figure_presence(&figures, &bodies, digested);
            assert_eq!(shown, ["bb"]);
            assert_eq!(outside, ["aa"]);
            assert_eq!(classifications, [json!({"sha256":"aa","outcome":"outside","reason":"decorative_logo"})]);
        }
    }

    fn book_card(address: &str, title: &str, body: &str, editable: bool) -> BookCard {
        BookCard::from_read(&json!({
            "address": address, "title": title, "body": body, "text": format!("# {title}\n\n{body}"),
            "type": "idea", "card_id": format!("id-{address}"),
        }), editable)
    }

    #[test]
    fn local_scan_keeps_more_than_two_hundred_matches_and_reader_associations() {
        let mut figures = CiMap::new();
        for (name, label, sha, position) in [
            ("one", "1", "aa", 0), ("panel", "1", "bb", 1), ("two", "2.3", "cc", 2),
            ("dash", "2-4", "dd", 3), ("unnumbered", "", "ee", 4),
        ] {
            figures.insert(name, Figure {
                sha256: json!(sha), labels: if label.is_empty() { vec![] } else { vec![label.into()] },
                line: format!("![](artifact:{sha})"), alt: name.into(), position,
                cite: format!("F{}", position + 1), ..Figure::default()
            });
        }
        let (ordered, by_label) = attach_order(&figures);
        let mentions = ["图 1", "图1", "图 2.3", "图2.3"];
        let mut cards: Vec<BookCard> = (0..220).map(|i| {
            book_card(&format!("K/1|{i}"), "Notes", mentions[i % mentions.len()], true)
        }).collect();
        cards.extend([
            book_card("K/1|title", "FIG. 2.3", "正文。", true),
            book_card("K/1|dash", "Notes", "see figure\n2–4", true),
            book_card("K/1|joined", "Notes", "Fig[[K]]. 2.3", true),
            book_card("K/1|panel", "Notes", "![](artifact:aa)", true),
            book_card("K/1|related", "Notes", "正文。", true),
            book_card("K/1|empty", "Notes", "", true),
            book_card("K/1|longer", "Notes", "图 2.30", true),
            book_card("K/1|link", "Notes", "[[图 1]]", true),
            book_card("K/1", "图 1", "图 2.3", false),
            book_card("Other/1|a", "图 1", "图 2.3", false),
        ]);
        let related = ["K/1|related", "K/1|empty", "Other/1|a"].into_iter()
            .map(|at| (at.to_owned(), HashSet::from(["ee".to_owned()]))).collect();
        let (plan, _) = plan_figures(&cards, &by_label, &ordered, &related).unwrap();
        let bodies: HashMap<&str, &str> = plan.iter()
            .map(|edit| (edit["address"].as_str().unwrap(), edit["body"].as_str().unwrap())).collect();
        assert_eq!(bodies.len(), 226);
        for i in 0..220 {
            let at = format!("K/1|{i}");
            let artifact = if i % 4 < 2 { "artifact:aa" } else { "artifact:cc" };
            assert!(bodies[at.as_str()].contains(artifact), "{at}");
        }
        for (at, sha) in [("title", "cc"), ("dash", "dd"), ("joined", "cc"), ("panel", "bb"), ("related", "ee"), ("empty", "ee")] {
            let at = format!("K/1|{at}");
            assert!(bodies[at.as_str()].contains(&format!("artifact:{sha}")));
        }
        for at in ["K/1|longer", "K/1|link", "K/1", "Other/1|a"] {
            assert!(!bodies.contains_key(at));
        }
    }

    #[test]
    fn overlay_reports_the_same_presence_as_fresh_book_bodies() {
        let mut figures = CiMap::new();
        for sha in ["root", "anchor", "new", "in-range", "outside"] {
            figures.insert(sha, Figure { sha256: json!(sha), ..Figure::default() });
        }
        let cards = [
            book_card("K", "Book", "![](artifact:root)", false),
            book_card("K/1", "Anchor", "![](artifact:anchor)", false),
            book_card("K/1|a", "Notes", "图 1", true),
        ];
        let plan = [json!({"address": "K/1|a", "body": "图 1\n\n![](artifact:new)"})];
        let documents = "原书文档：[原书 PDF](scholar:1)";
        let root_change = document_change(&cards[0].card, documents);
        let updated = updated_bodies(&cards, plan.iter().chain(root_change.iter()));
        let fresh = HashMap::from([
            ("K", "![](artifact:root)\n\n原书文档：[原书 PDF](scholar:1)"),
            ("K/1", "![](artifact:anchor)"), ("K/1|a", "图 1\n\n![](artifact:new)"),
        ]);
        let digested = Some("![](artifact:in-range)");
        assert_eq!(updated, fresh);
        let presence = figure_presence(&figures, &updated, digested);
        assert_eq!(presence, figure_presence(&figures, &fresh, digested));
        assert_eq!((presence.0, presence.1, presence.2), (["root", "anchor", "new"].map(str::to_owned).to_vec(), vec!["outside".to_owned()], vec![]));
    }

    #[test]
    fn replayed_figure_edit_rejects_a_reverted_card() {
        let mut card = json!({"address": "k/1|a", "card_id": "card-a", "title": "Notes", "type": "idea",
            "body": "图 1\n\n![](artifact:aa)"});
        let replayed = [json!({
            "address": card["address"], "card_id": card["card_id"],
            "after_fingerprint": calls::authored_fingerprint(&card),
        })];
        verify_replayed_edits(&replayed, &json!({"cards": [card]})).unwrap();

        card["body"] = json!("图 1");
        let error = verify_replayed_edits(&replayed, &json!({"cards": [card]})).unwrap_err();
        assert_eq!(error.to_string(),
            "replayed figure edit at k/1|a no longer matches live Card; retry with fresh state or check archive");
    }

    #[test]
    fn batch_items_guard_the_card_and_keep_their_identity_across_chunk_boundaries() {
        let mut cards: Vec<_> = (0..64).map(|i| book_card(&format!("K/1|{i}"), "Notes", "图 1", true)).collect();
        cards.push(book_card("K", "Book", "Index", false));
        let plan: Vec<_> = cards[..64].iter().map(|card| {
            json!({"address": card.card.address, "body": "图 1\n\n![](artifact:aa)", "base": card.card.text})
        }).collect();
        let root_change = document_change(&cards[64].card, "原书文档：[原书 PDF](scholar:1)");
        let batches = edit_batches(&cards, plan.iter().chain(root_change.iter()), FIGURE_BATCH_ITEMS).unwrap();
        assert_eq!(batches.iter().map(Vec::len).collect::<Vec<_>>(), [64, 1]);
        let mut keys = HashSet::new();
        let mut refs = HashSet::new();
        for (item, card) in batches.iter().flatten().zip(&cards) {
            let op_key = item["op_key"].as_str().unwrap();
            let client_ref = item["client_ref"].as_str().unwrap();
            assert!(op_key.starts_with("figures/attach/1/edit/") && keys.insert(op_key));
            assert_eq!(client_ref.len(), 64);
            assert!(refs.insert(client_ref));
            assert_eq!(item["tool"], "edit_card");
            assert_eq!(item["arguments"]["at"], card.card.address.as_str());
            assert_eq!(item["arguments"]["card_id"], card.card_id.as_str());
            assert_eq!(item["arguments"]["base_fingerprint"], card.base_fingerprint.as_str());
            assert!(item["arguments"].get("base").is_none());
        }
        let retry = edit_batches(&cards, root_change.iter(), 1).unwrap();
        assert_eq!(retry[0], batches[1]);
    }

    #[test]
    fn batch_size_is_limited_by_utf8_authored_bytes() {
        let cards = [book_card("K/1|a", "A", "Old", true), book_card("K", "Book", "Index", false)];
        let body = "图".repeat(FIGURE_BATCH_BYTES / "图".len());
        let plan = [json!({"address": "K/1|a", "body": body}), json!({"address": "K", "body": "x"})];
        let batches = edit_batches(&cards, &plan, FIGURE_BATCH_ITEMS).unwrap();
        assert_eq!(batches.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);
        assert_eq!(batches[0][0]["arguments"]["body"].as_str().unwrap().len(), FIGURE_BATCH_BYTES);

        let too_large = [json!({"address": "K/1|a", "body": format!("{body}x")})];
        let error = edit_batches(&cards, &too_large, FIGURE_BATCH_ITEMS).unwrap_err();
        assert!(error.to_string().contains("exceeds 921600 authored bytes"));
    }

    #[test]
    fn caption_labels() {
        // The assertions of attach-figures.tests.ps1 on figures.ps1.
        assert_eq!(labels("Figure 2.C.1 (left)\\"), vec!["2.C.1"]);
        assert_eq!(labels("FIGURE IV"), vec!["IV", "四"]);
        assert_eq!(labels("图四\\"), vec!["四", "IV"]);
        assert!(labels("The figure shows a curve.").is_empty());
        assert_eq!(labels("  Fig. 3-2 the curve"), vec!["3-2"]);
        // -cnotmatch: case counts.
        assert!(labels("figure 2").is_empty());
    }

    #[test]
    fn image_names() {
        assert_eq!(image_name("![](../Assets/G%20H/images/abc.jpg)\\").as_deref(), Some("abc.jpg"));
        assert_eq!(image_name("  ![x](a/b/%E5%9B%BE.png?x=1)").as_deref(), Some("图.png"));
        assert_eq!(image_name("text ![](a.png)"), None);
        assert_eq!(unescape_data_string("a%2"), "a%2");
        assert_eq!(unescape_data_string("%FF%41"), "%FF%41");
    }

    #[test]
    fn mentions_never_match_a_longer_number() {
        let p = Mention::new("2.C.1");
        assert!(p.is_in("如图 2.C.1 所示") && p.is_in("图2.C.1。") && p.is_in("see figure 2.c.1"));
        assert!(!p.is_in("图 2.C.10") && !p.is_in("图 2.C.1.a"));
        // A rejected mention does not hide a later one.
        assert!(p.is_in("图 2.C.10 与图 2.C.1"));
        let i = Mention::new("I");
        assert!(i.is_in("见图 I 中") && !i.is_in("图 II"));
        assert!(!Mention::new("四").is_in("图四十"));
    }

    #[test]
    fn labels_come_from_the_caption_next_to_the_image() {
        let kept = json!({ "figures": [
            { "name": "a.jpg", "sha256": "aa", "path": "B/images/a.jpg" },
            { "name": "B.JPG", "sha256": "bb", "path": "B/images/b.jpg" },
        ]});
        let text = "![](images/a.jpg)\nFigure 2.C.1 (left)\r\n\r\n<details>\n\n描述 FIGURE 9\n\n</details>\n\n图 2.C.2\n\n![](images/b.jpg)\n\n# 标题\n\n图 3";
        let figures = figures_from_text(text, &kept).unwrap();
        let a = figures.get("A.jpg").unwrap();
        assert_eq!(a.labels, vec!["2.C.1", "2.C.2"]);
        assert_eq!(a.line, "![图 2.C.1、2.C.2](artifact:aa)");
        let b = figures.get("b.jpg").unwrap();
        assert!(b.labels.is_empty());
        assert_eq!(b.line, "![](artifact:bb)");
    }

    /// ebrill2001modern: 图 1.1 has its title as a heading above its two map panels and no caption below
    /// them, so neither map was labelled and no Card showed them.
    #[test]
    fn a_figure_without_a_caption_takes_the_figure_heading_above_it() {
        let kept = json!({ "figures": [
            { "name": "m1.jpg", "sha256": "11", "path": "B/images/m1.jpg" },
            { "name": "m2.jpg", "sha256": "22", "path": "B/images/m2.jpg" },
            { "name": "c.jpg", "sha256": "33", "path": "B/images/c.jpg" },
        ]});
        let text = "# 图 1.1. 增值税的传播\n\n增值税这一税种在不到 50 年前首次引入。\n\n![](images/m1.jpg)\n\n<details>\n<summary>natural_image</summary>\n\n世界地图\n\n</details>\n\n本图由地图设计部制作。\n\n![](images/m2.jpg)\n\n无增值税\n\n# 第二章 设计\n\n正文。\n\n![](images/c.jpg)\n\n正文继续。";
        let figures = figures_from_text(text, &kept).unwrap();
        assert_eq!(figures.get("m1.jpg").unwrap().labels, vec!["1.1"]);
        assert_eq!(figures.get("m2.jpg").unwrap().labels, vec!["1.1"], "a later panel under the same heading");
        assert!(figures.get("c.jpg").unwrap().labels.is_empty(), "a heading that names no figure gives no label");
        // In the bilingual source the second map sits more than eight blocks below its heading (English and
        // Chinese text, an image description); the nearest heading still decides.
        let filler = (0..12).map(|n| format!("Paragraph {n}.\n\n段落 {n}。")).collect::<Vec<_>>().join("\n\n");
        let far = format!("# Figure 1.1. The Spread of the VAT\n\n# 图 1.1. 增值税的传播\n\n![](images/m1.jpg)\n\n{filler}\n\n![](images/m2.jpg)\n\n# 第二章\n\n![](images/c.jpg)");
        let figures = figures_from_text(&far, &kept).unwrap();
        assert_eq!(figures.get("m2.jpg").unwrap().labels, vec!["1.1"], "a panel far below its figure heading");
        assert!(figures.get("c.jpg").unwrap().labels.is_empty());
    }

    /// ebrill2001modern: 图 1.1 is two map panels under one heading. The attach step kept one image per label
    /// (the first by file path, a hash), so the second map was never shown.
    #[test]
    fn every_panel_of_a_figure_is_attached_in_source_order() {
        // The panels' file names sort the other way round from the book's order.
        let kept = json!({ "figures": [
            { "name": "zz-first.jpg", "sha256": "11", "path": "B/images/zz-first.jpg" },
            { "name": "aa-second.jpg", "sha256": "22", "path": "B/images/aa-second.jpg" },
            { "name": "chart.jpg", "sha256": "33", "path": "B/images/chart.jpg" },
        ]});
        let text = "# 图 1.1. 增值税的传播\n\n正文。\n\n![](images/zz-first.jpg)\n\n说明。\n\n![](images/aa-second.jpg)\n\n# 第二章\n\n![](images/chart.jpg)\n图 2.1 税率";
        let figures = figures_from_text(text, &kept).unwrap();
        let (ordered, by_label) = attach_order(&figures);
        let names: Vec<String> = by_label.iter().map(|(label, i)| format!("{label}:{}", s(&ordered[*i].0.sha256))).collect();
        assert_eq!(names, vec!["1.1:11", "1.1:22", "2.1:33"], "every image of a label, in the book's order");
        let card = Card { address: "K/2|b".into(), title: "增值税的传播".into(), body: "图 1.1 标出各国引入增值税的年代。\n\n来源：[[K]]".into(), text: String::new() };
        let (body, added) = add_figures(&card, &by_label, &ordered, &HashSet::new()).unwrap();
        assert_eq!(added.len(), 2, "both panels are attached");
        let first = body.find("artifact:11").unwrap();
        let second = body.find("artifact:22").unwrap();
        assert!(body.find("图 1.1 标出").unwrap() < first && first < second && second < body.find("来源").unwrap(), "{body}");
        assert!(!body.contains("artifact:33"), "a figure the Card does not name is not attached");
        // A Card that already shows the first panel gains only the second.
        let shown = Card { body: "图 1.1 见下。\n\n![图 1.1](artifact:11)".into(), ..card };
        let (body, added) = add_figures(&shown, &by_label, &ordered, &HashSet::new()).unwrap();
        assert_eq!(added.len(), 1);
        assert!(body.find("artifact:11").unwrap() < body.find("artifact:22").unwrap());
    }

    #[test]
    fn a_related_figure_goes_into_a_card_that_never_names_it() {
        let figure = Figure { sha256: json!("aa"), path: json!("a.jpg"), labels: vec!["2.1".into()], alt: "图 2.1".into(), line: "![图 2.1](artifact:aa)".into(), position: 0, ..Figure::default() };
        let mut map: CiMap<Figure> = CiMap::new();
        map.insert("a.jpg", figure);
        let (ordered, by_label) = attach_order(&map);
        let card = Card { address: "K/1|a".into(), title: "圆城的城门".into(), body: "城门朝向四方。\n\n第二段。\n\n来源：[[K]] §1".into(), text: String::new() };
        assert!(add_figures(&card, &by_label, &ordered, &HashSet::new()).is_none(), "no mention and no relation adds nothing");
        let related: HashSet<String> = ["aa".to_string()].into_iter().collect();
        let (body, added) = add_figures(&card, &by_label, &ordered, &related).unwrap();
        assert_eq!(body, "城门朝向四方。\n\n第二段。\n\n![图 2.1](artifact:aa)\n\n来源：[[K]] §1", "before the source line");
        assert_eq!(added, ["图 2.1"]);
        let shown = Card { body, ..card };
        assert!(add_figures(&shown, &by_label, &ordered, &related).is_none(), "a second pass adds nothing");
    }

    #[test]
    fn a_caption_comes_from_the_lines_after_the_image() {
        let text = "前文。\n\n![](images/a.jpg)\n\nFigure 7.8 The round city\n\n图 7.8 圆城平面图\n\n后文很长。\n";
        assert_eq!(caption_of(text, "a.jpg"), "Figure 7.8 The round city 图 7.8 圆城平面图");
        assert_eq!(caption_of(text, "b.jpg"), "");
    }

    /// scheiner2022baghdad: the two lines after each image were `<details>` and `<summary>text_image</summary>`,
    /// so the reader's list said nothing about the figure.
    #[test]
    fn a_caption_never_comes_from_the_converters_details_block() {
        let text = "![](images/a.jpg)\n\n<details>\n<summary>text_image</summary>\n\nAL-RUSAFA\nTsuch of Taha\n\n</details>\n\nFigure 1.1 The city\n\n图 1.1 城市\n\n后文。\n";
        assert_eq!(caption_of(text, "a.jpg"), "Figure 1.1 The city 图 1.1 城市");
    }

    #[test]
    fn a_figure_answer_names_only_its_own_cards_and_known_labels() {
        let cards: HashSet<String> = ["K/1|a".to_string()].into_iter().collect();
        let labels: HashSet<String> = ["2.1".to_string()].into_iter().collect();
        assert!(answer_faults(&json!({"links":[{"card":"K/1|a","figures":["2.1"]}]}), &cards, &labels).is_empty());
        assert!(answer_faults(&json!({"links":[]}), &cards, &labels).is_empty());
        let faults = answer_faults(&json!({"links":[{"card":"K/9","figures":["2.1","7.7"]}]}), &cards, &labels);
        assert_eq!(faults.len(), 2, "{faults:?}");
        assert_eq!(answer_faults(&json!({}), &cards, &labels).len(), 1, "no links list");
    }

    #[test]
    fn the_converters_blocks_after_an_image_go_and_the_books_details_stay() {
        let text = "![](i/a.jpg)\n\n<details>\n<summary>text_image</summary>\n\nOCR 一\nOCR 二\n\n</details>\n\n图 1\n\n<details>\n正文的折叠块\n</details>\n\n![](i/b.jpg)\n<details><summary>seal</summary>印</details>\n结束";
        assert_eq!(strip_converter_blocks(text), "![](i/a.jpg)\n\n\n图 1\n\n<details>\n正文的折叠块\n</details>\n\n![](i/b.jpg)\n结束");
        assert_eq!(converter_blocks(text)[0], ("a.jpg".to_string(), "OCR 一\nOCR 二".to_string()));
        assert_eq!(converter_blocks(text).len(), 2);
    }

    #[test]
    fn decorative_logo_requires_current_explanation_and_no_printed_label() {
        let logo = json!({
            "labels": [], "sha256": "aa",
            "explanation": {"image_sha256": "aa", "kind": "logo", "explanation": "Publisher mark."},
        });
        for (field, value, decorative, cite) in [
            ("/labels", json!([]), true, ""),
            ("/labels", json!([" "]), true, ""),
            ("/labels", json!(["1"]), false, "F1"),
            ("/explanation/image_sha256", json!("old"), false, ""),
            ("/explanation/kind", json!("photo"), false, "F1"),
            ("/explanation/explanation", json!(" "), false, ""),
            ("/explanation", json!("logo"), false, ""),
        ] {
            let mut value_logo = logo.clone();
            *value_logo.pointer_mut(field).unwrap() = value;
            assert_eq!(is_decorative_logo_value(&value_logo), decorative, "{field}");
            let mut figure = Figure {
                sha256: value_logo["sha256"].clone(),
                explanation: value_logo["explanation"].clone(),
                labels: ps::ps_items(&value_logo["labels"]).iter().map(s).collect(),
                ..Figure::default()
            };
            assert_eq!(is_decorative_logo(&figure), decorative, "{field}");
            set_alt(&mut figure);
            assert_eq!(figure.cite, cite, "{field}");
        }

        let mut unhashed = logo;
        unhashed["sha256"] = json!("");
        unhashed["explanation"]["image_sha256"] = json!("");
        assert!(!is_decorative_logo_value(&unhashed));
    }

    #[test]
    fn a_figure_with_no_label_is_cited_through_its_explanation_and_a_mark_is_not() {
        let held = |sha: &str, kind: &str| json!({ "image_sha256": sha, "kind": kind, "title": "商队 [示意]", "explanation": "一支商队穿过沙漠。" });
        let kept = json!({ "figures": [
            { "name": "a.jpg", "sha256": "aa", "path": "B/a.jpg", "explanation": held("aa", "photo") },
            { "name": "b.jpg", "sha256": "bb", "path": "B/b.jpg", "explanation": held("bb", "logo") },
            { "name": "c.jpg", "sha256": "cc", "path": "B/c.jpg", "explanation": held("old", "photo") },
        ]});
        let figures = figures_from_text("![](i/a.jpg)\n\n正文。\n\n![](i/b.jpg)\n\n![](i/c.jpg)", &kept).unwrap();
        let a = figures.get("a.jpg").unwrap();
        assert_eq!((a.cite.as_str(), a.line.as_str()), ("F1", "![商队 示意](artifact:aa)"));
        assert_eq!(figures.get("b.jpg").unwrap().cite, "", "a mark is no figure for a reader");
        assert_eq!(figures.get("c.jpg").unwrap().cite, "", "an explanation of other bytes is no explanation");
        assert!(current_explanation(figures.get("c.jpg").unwrap()).is_none());
        let (ordered, by_label) = attach_order(&figures);
        assert_eq!(by_label.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(), vec!["F1"]);
        let card = Card { address: "K/1|a".into(), title: "商路".into(), body: "商队沿河而行。\n\n来源：[[K]]".into(), text: String::new() };
        let related: HashSet<String> = ["aa".to_string()].into_iter().collect();
        let (body, _) = add_figures(&card, &by_label, &ordered, &related).unwrap();
        assert!(body.contains("![商队 示意](artifact:aa)"), "{body}");
    }

    #[test]
    fn a_figure_follows_the_paragraph_or_fence_that_names_it() {
        let figure = Figure { sha256: json!("aa"), labels: vec!["2.C.1".into()], alt: "图 2.C.1".into(), line: "![图 2.C.1](artifact:aa)".into(), ..Figure::default() };
        let figures = vec![(figure.clone(), vec![Mention::new("2.C.1")])];
        let by_label = vec![("2.C.1".to_string(), 0)];
        let card = |title: &str, body: &str| Card { address: "x".into(), title: title.into(), body: body.into(), text: String::new() };
        let (body, added) = add_figures(&card("t", "图 2.C.1 画出。\n\n第二段。"), &by_label, &figures, &HashSet::new()).unwrap();
        assert_eq!(body, "图 2.C.1 画出。\n\n![图 2.C.1](artifact:aa)\n\n第二段。");
        assert_eq!(added, vec!["图 2.C.1"]);
        let (body, _) = add_figures(&card("t", "```chart\n图 2.C.1\n\n```\n\n后文。"), &by_label, &figures, &HashSet::new()).unwrap();
        assert_eq!(body, "```chart\n图 2.C.1\n\n```\n\n![图 2.C.1](artifact:aa)\n\n后文。");
        let (body, _) = add_figures(&card("图 2.C.1 的含义", "正文。"), &by_label, &figures, &HashSet::new()).unwrap();
        assert_eq!(body, "![图 2.C.1](artifact:aa)\n\n正文。");
        assert!(add_figures(&card("t", "图 2.C.1 ![图 2.C.1](artifact:aa)"), &by_label, &figures, &HashSet::new()).is_none());
        assert!(add_figures(&card("t", "见 [[图 2.C.1]]。"), &by_label, &figures, &HashSet::new()).is_none());
    }
}
