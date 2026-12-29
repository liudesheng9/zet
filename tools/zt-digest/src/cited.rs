//! `zt-digest cited`: the Cited list of a digest (#219, docs/cited-literature-cards-proposal.md).
//! DeepSeek reads the book's reference material and writes one entry per work; the tool checks each
//! entry against the source lines it names, removes repeated works, indexes the lines that cite each
//! work, and writes the Cited list Card (type `cited`).
//!
//! Why reading jobs and no parser (2026-11-07, docs/cited-list-reading-proposal.md): a reference list
//! that came through OCR and the bilingual pipeline has no fixed shape. A rule-based parser merged
//! entries that do not start with `Surname, ` (`al-Azdī: …`, `‘Arīb: …`), took a humanities title for
//! the authors (`Author, Title (Place, Year)`), carried that error down every `——` entry, kept the
//! passages the OCR repeated (Atkinson 729 repeated rows, Morony 517), and kept preface prose as entries.
//!
//!   zt-digest cited -Step plan|precheck|apply -Staging <folder> [-Heading <h1,h2>] [-Source <file>]
//!                   [-Draft <file>] [-Token <n>] [-Apply]
//!
//! -Heading adds headings (comma-separated) that open reference material besides References,
//! Bibliography and 参考文献 (morony2005iraq: `AUTHOR INDEX`, whose works point to the full citations).
//! -Source names the whole bilingual source when manifest.json's `source` is not it: an adopted staging
//! names the staged Chinese-only `book.zh.md`, which holds no English reference list (pilot 2026-10-31).
//! The plan freezes the file it read as `source` and the headings as `heading`; `cited-cards` reads both.
//!
//!   plan      marks the reference material (the sections under the reference headings, without their
//!             translation), cuts it into parts of about [`PART_LINES`] lines, and writes one reading job
//!             per [`PARTS_PER_JOB`] parts (one conversation, one message per part) to cited\read\jobs.json.
//!             A job whose parts all hold a passing answer is not listed again. Writes no Card. Prints
//!             {"ok","rows" (material lines),"parts","jobs","file"}.
//!   precheck  checks one part's answer (-Draft): every entry is copied from the lines it names, its
//!             surname, year and title stand in it, and every line of the part is an entry's or skipped.
//!             One fault per line, then `faults: N`.
//!   apply     refuses while any part lacks a passing answer; otherwise orders the entries by their
//!             lines, removes a work listed twice, indexes the citing lines, writes cited\merged.json (the
//!             rows the Cited Cards read) and, with -Apply, creates or updates the Cited list Card,
//!             keeping the `引用处`/`关系` cells of an unchanged row, and writes cited\apply.json (the
//!             ledger's evidence). Prints {"ok","rows","card","repeated"}.


use crate::args::Args;
use crate::organize::common::{self, pstr};
use crate::ps;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

/// A year in any form, for telling a reference section from an index: `(Princeton, 1980)`, `A.H. 1352`.
static ANY_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\d])(1[0-9]\d\d|20\d\d)(?:[^\d]|$)").unwrap());
/// A four-digit year an entry may hold (`1866`, `(1920–1)`, `A.H. 1352` holds none in range).
static YEAR4: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\d])(1[5-9]\d\d|20\d\d)(?:[^\d]|$)").unwrap());

/// The leading run of `——`, `____` or `---` that stands for the previous entry's authors.
static DASHES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:—{1,3}|_{2,}|-{3,})\s*)+").unwrap());
/// The page markers an Econometrica reference list ends with: `[1374, 1391]`.
static PAGE_MARKERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*\[[\d,\s\-–]+\]\s*$").unwrap());
static HAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{3400}-\x{9FFF}]").unwrap());

/// The headings that open a reference list.
const REFERENCE_HEADINGS: &[&str] = &[
    "references",
    "reference",
    "bibliography",
    "references and notes",
    "select bibliography",
    "selected bibliography",
    "works cited",
    "参考文献",
    "参考文献选目",
    "参考",
    "文献",
];

/// The most candidate lines one work keeps.
pub(crate) const MAX_CANDIDATES: usize = 60;
static BRACKET_ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^([0-9]{1,4})(?:\s*[-–]\s*([0-9]{1,4}))?(?:\s+(pp?\..*))?$").unwrap());
static NAME_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{Latin}0-9][\p{Latin}\p{M}0-9]*|[\p{L}--\p{Latin}]+").unwrap());

/// The most characters of one candidate line the plan keeps.
const CANDIDATE_CHARS: usize = 240;


struct Params {
    step: String,
    staging: String,
    heading: String,
    source: String,
    draft: String,
    token: String,
    apply: bool,
}

pub fn cli(argv: &[String]) -> Result<i32> {
    let names = ["Step", "Staging", "Heading", "Source", "Draft", "Token"];
    let a = Args::parse(&util::bind_positional(argv, &names)?, &names, &["Apply"])?;
    let p = Params {
        step: a.choice("Step", &["plan", "precheck", "apply"])?,
        staging: common::mandatory(&a, "Staging")?,
        heading: a.str("Heading"),
        source: a.str("Source"),
        draft: a.str("Draft"),
        token: a.str("Token"),
        apply: a.flag("Apply"),
    };
    let manifest = common::manifest(&p.staging)?;
    let key = pstr(&manifest, "citation_key");
    if key.is_empty() {
        bail!("the staging manifest names no citation_key");
    }
    let work = ps::join(&p.staging, "cited");
    std::fs::create_dir_all(&work)?;
    match p.step.as_str() {
        "precheck" => precheck_step(&p, &work),
        step => {
            let mut zt = crate::zt::start()?;
            if step == "plan" || p.apply {
                if let Some(refusal) = crate::lockcheck::preflight_strict(&mut zt, "cited", step, &key)? {
                    return crate::lockcheck::stop("cited", &refusal);
                }
            }
            if step == "plan" {
                plan_step(&p, &manifest, &key, &work, &mut zt)
            } else {
                apply_step(&p, &manifest, &key, &work, &mut zt)
            }
        }
    }
}

// --- parsing -------------------------------------------------------------------------------------

/// One entry of a reference list, as the plan freezes it.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub row: usize,
    pub raw: String,
    pub entry: String,
    pub authors: String,
    pub surname: String,
    pub year: String,
    pub title: String,
    pub venue: String,
    pub parsed: bool,
}

/// The text of a heading line, without its `#` marks.
pub(crate) fn heading_text(line: &str) -> Option<String> {
    let trimmed = line.trim();
    trimmed
        .starts_with('#')
        .then(|| trimmed.trim_start_matches('#').trim().to_string())
}

/// A section number before a heading's words: `IX`, `VII.`, `7`, `7.1` (autor2004will: "IX References").
static SECTION_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[IVXLC]+|[0-9]+(?:\.[0-9]+)*)\.?\s+").unwrap());

/// A note mark at the start of a line: `$^{10}$`, `$^10$`, `^10`, `¹⁰`, `10. `.
static NOTE_MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:\$\s*\^\s*\{?\s*[0-9]+\s*\}?\s*\$|\^[0-9]+|[¹²³⁴⁵⁶⁷⁸⁹⁰]+|[0-9]{1,3}\.\s)").unwrap());

/// A heading's words without the emphasis marks and escapes the OCR wrapped them in: `\* Select Bibliography \*`
/// (cribiore2001gymnastics, 2026-12-14: the list was missed and the book had no Cited list) and a closing colon.
fn bare_heading(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '\\' | ':' | '：'))
}

fn is_reference_heading(text: &str, custom: &str) -> bool {
    let lower = bare_heading(text);
    let lower = SECTION_NUMBER.replace(lower, "").trim().to_lowercase();
    REFERENCE_HEADINGS.contains(&lower.as_str())
        || custom.split(',').map(|h| bare_heading(h).to_lowercase()).any(|h| !h.is_empty() && h == lower)
}

/// Whether the section after a heading goes on with a reference list: at least half of its lines
/// carry a year. A section with no line of its own goes on too: the bilingual source writes each
/// heading twice, and the first has only the second under it. A book's index and its appendices
/// carry no years, so the list ends there. A line that opens with a note mark (`$^{10}$ Bryant (1980)`) is an
/// endnote of the book's text, not an entry of its list, so its year does not count: a chapter's text whose
/// short-cite notes all carry years is no reference list (ugolini2017evolution, kennedy2025land, 2026-11-19).
/// Nor is a section with more translated prose lines than dated entries, such as a chapter's opening with a
/// dated epigraph; a list keeps at most an introductory paragraph in Chinese (kennedy2001armies, hoyland2015path).
fn section_goes_on(lines: &[&str], from: usize) -> bool {
    let section: Vec<&str> = lines[from..]
        .iter()
        .take_while(|line| heading_text(line).is_none())
        .copied()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let prose = section.iter().filter(|line| translated(line)).count();
    let body: Vec<&str> = section.into_iter().filter(|line| !translated(line)).collect();
    let dated = body.iter().filter(|line| ANY_YEAR.is_match(line) && !NOTE_MARK.is_match(line)).count();
    dated * 2 >= body.len() && prose <= dated
}

/// The source's lines, each marked when it stands in a reference list. A list runs on through its
/// own subheadings (hoyland2015path, donner1981conquests: a bibliography split by kind or region).
/// An operator's heading that opens endnotes: the notes run on through one subheading per chapter, whatever
/// those chapters' notes quote, and end at the index (sylla2018hamilton, 2026-11-17).
fn is_notes_heading(text: &str) -> bool {
    let t = SECTION_NUMBER.replace(bare_heading(text), "").trim().to_lowercase();
    matches!(t.as_str(), "notes" | "endnotes" | "注释" | "尾注" | "注")
}

fn is_index_heading(text: &str) -> bool {
    let t = bare_heading(text).to_lowercase();
    t == "index" || t.ends_with(" index") || t == "索引" || t.ends_with("索引")
}

pub fn reference_lines(source: &str, custom: &str) -> Vec<(usize, String, bool)> {
    let all: Vec<&str> = source.lines().collect();
    let mut inside = false;
    let mut notes = false;
    all.iter()
        .enumerate()
        .map(|(index, line)| {
            if let Some(text) = heading_text(line) {
                let opens = is_reference_heading(&text, custom);
                if opens {
                    notes = is_notes_heading(&text);
                } else if !inside || is_index_heading(&text) || is_reference_heading(&text, "") {
                    notes = false;
                }
                inside = opens || (inside && (notes || section_goes_on(&all, index + 1)));
                return (index + 1, line.to_string(), false);
            }
            (index + 1, line.to_string(), inside)
        })
        .collect()
}

/// A raw reference line as text: the Markdown escapes and the line-break backslash undone, the
/// page markers cut.
fn clean(line: &str) -> String {
    let mut text = line.trim().trim_end_matches('\\').trim().to_string();
    for (from, to) in [("\\_", "_"), ("\\[", "["), ("\\]", "]"), ("\\*", "*"), ("\\&", "&")] {
        text = text.replace(from, to);
    }
    let text = text.trim_end_matches('\\').trim().to_string();
    PAGE_MARKERS.replace(&text, "").trim().to_string()
}

/// Whether a reference line is a translation of the list: more Han characters than Latin letters
/// (Hart 1995 repeats its whole list in Chinese under the same heading).
fn translated(line: &str) -> bool {
    let han = line.chars().filter(|c| HAN.is_match(&c.to_string())).count();
    let latin = line.chars().filter(char::is_ascii_alphabetic).count();
    han > latin
}

/// The first author's surname, in the case a text cites it (`ACEMOGLU` → `Acemoglu`).
fn surname_of(authors: &str) -> String {
    let first = authors
        .split(',')
        .next()
        .unwrap_or_default()
        .split(" and ")
        .next()
        .unwrap_or_default()
        .split(" AND ")
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    let letters: Vec<char> = first.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        first
            .split(' ')
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(head) => head.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        first
    }
}

/// ASCII folding for a reference id: `Custódio` → `custodio`.
pub(crate) fn fold(text: &str) -> String {
    text.chars()
        .filter_map(|c| {
            let base = match c {
                'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' | 'ā' | 'ă' | 'ą' | 'Ā' | 'Ă' | 'Ą' => 'a',
                'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' | 'ē' | 'ĕ' | 'ę' | 'ė' | 'ě' | 'Ē' | 'Ě' => 'e',
                'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' | 'ī' | 'ĭ' | 'į' | 'ı' | 'Ī' | 'İ' => 'i',
                'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ø' | 'ō' | 'ŏ' | 'ő' | 'Ō' => 'o',
                'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'Ū' => 'u',
                'ç' | 'Ç' | 'ć' | 'č' | 'Ć' | 'Č' => 'c',
                'ñ' | 'Ñ' | 'ń' | 'ň' | 'ṇ' | 'Ṇ' => 'n',
                'ß' | 'ś' | 'š' | 'ş' | 'ṣ' | 'Ś' | 'Š' | 'Ş' | 'Ṣ' => 's',
                // The letters of Arabic and Persian transliteration (scheiner2022baghdad): `Ṭāhir` folded to `hir`.
                'ḍ' | 'ď' | 'đ' | 'Ḍ' | 'Ď' | 'Đ' => 'd',
                'ġ' | 'ğ' | 'ǧ' | 'Ġ' | 'Ğ' => 'g',
                'ḥ' | 'ḫ' | 'ħ' | 'Ḥ' | 'Ḫ' => 'h',
                'ḳ' | 'ķ' | 'Ḳ' => 'k',
                'ḷ' | 'ł' | 'Ḷ' | 'Ł' => 'l',
                'ṛ' | 'ř' | 'Ṛ' => 'r',
                'ṭ' | 'ť' | 'ţ' | 'Ṭ' | 'Ť' => 't',
                'ẓ' | 'ž' | 'ż' | 'ź' | 'Ẓ' | 'Ž' => 'z',
                'ý' | 'ÿ' | 'Ý' => 'y',
                other => other,
            };
            base.is_ascii_alphanumeric().then(|| base.to_ascii_lowercase())
        })
        .collect()
}

/// A folded name with its doubled letters squeezed: transliteration writes a doubled consonant in different places
/// (`Ibn Batūṭṭa` in the list, `Ibn Baṭṭūṭa` in the text).
pub(crate) fn squeeze(folded: &str) -> String {
    let mut letters: Vec<char> = folded.chars().collect();
    letters.dedup();
    letters.into_iter().collect()
}

/// Whether a Term hit (`uses `X` for `Y`: <sentence>`) stands in a sentence the reference itself holds: the `文献：` line
/// quotes the reference verbatim, and a title with a full stop in it splits into sentences that lose the line's prefix.
pub(crate) fn quotes_the_reference(message: &str, entry: &str) -> bool {
    message.split_once(": ").is_some_and(|(_, sentence)| entry.contains(sentence.trim()))
}

/// The reference id of each entry: the folded surname and the year; entries that share it get
/// `a`, `b`, … in order (an entry that names its own suffix keeps it). An unsplit entry is `refNNN`.
pub fn ids(entries: &[Entry]) -> Vec<String> {
    let base: Vec<String> = entries
        .iter()
        .map(|e| {
            if e.parsed {
                format!("{}{}", fold(&e.surname), e.year.chars().take(4).collect::<String>())
            } else {
                format!("ref{:03}", e.row)
            }
        })
        .collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for id in &base {
        *counts.entry(id.as_str()).or_default() += 1;
    }
    // The ids the list's own year letters take (`Bowman and Woolf 1994a`): an unlettered work of the same base
    // skips them (cribiore2001gymnastics: `Bowman and Thomas 1994` was given `bowman1994a` beside it).
    let taken: std::collections::HashSet<String> = entries
        .iter()
        .zip(&base)
        .filter_map(|(e, id)| {
            let suffix: String = e.year.chars().skip(4).collect();
            (!suffix.is_empty()).then(|| format!("{id}{suffix}"))
        })
        .collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    entries
        .iter()
        .zip(&base)
        .map(|(e, id)| {
            let suffix: String = e.year.chars().skip(4).collect();
            if !suffix.is_empty() {
                return format!("{id}{suffix}");
            }
            if counts[id.as_str()] > 1 && e.parsed {
                loop {
                    let n = seen.entry(id.as_str()).or_default();
                    let letter = (b'a' + (*n as u8)) as char;
                    *n += 1;
                    let candidate = format!("{id}{letter}");
                    if !taken.contains(&candidate) {
                        return candidate;
                    }
                }
            }
            id.clone()
        })
        .collect()
}

/// Leading reference number on a numbered bibliography entry (`[1] ...` or `1. ...`).
pub(crate) fn leading_bracket_ref(entry: &str) -> Option<String> {
    let entry = entry.trim_start();
    let stripped = entry.strip_prefix('\\').unwrap_or(entry);
    if let Some(after_open) = stripped.strip_prefix('[')
        && let Some((digits, _)) = after_open.split_once(']')
    {
        let digits = digits.trim_end_matches('\\');
        return ((1..=4).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| digits.to_string());
    }
    if let Some((digits, rest)) = stripped.split_once('.')
        && (1..=3).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && rest.starts_with(char::is_whitespace)
    {
        return Some(digits.to_string());
    }
    None
}

fn page_label(word: &str) -> bool {
    word.get(..2).is_some_and(|start| start.eq_ignore_ascii_case("p."))
        || word.get(..3).is_some_and(|start| start.eq_ignore_ascii_case("pp."))
}

/// Numbered citations can list references or inclusive ranges. A page label starts a page list
/// within its semicolon-delimited clause. A ZET Link is skipped as one unit.
pub(crate) fn names_bracket_ref(text: &str, num: &str) -> bool {
    bracket_reference_span(text, num).is_some()
}

pub(crate) fn bracket_reference_span(line: &str, num: &str) -> Option<Range<usize>> {
    let number = num.parse::<u16>().ok()?;
    let mut text = line;
    while let Some(open) = text.find('[') {
        let start = line.len() - text.len() + open;
        let (before, rest) = text.split_at(open);
        let rest = &rest[1..];
        if let Some(link) = rest.strip_prefix('[') {
            let (_, after) = link.split_once("]]")?;
            text = after;
            continue;
        }
        let (inner, after) = rest.split_once(']')?;
        if inner.contains('[') {
            text = rest;
            continue;
        }
        text = after;
        if before.trim_end_matches('\\').split_whitespace().next_back().is_some_and(page_label) {
            continue;
        }
        let inner = inner.trim_end_matches('\\');
        for clause in inner.split(';') {
            for part in clause.split(',').flat_map(|item| item.split(" and ")) {
                let part = part.trim();
                if part.split_whitespace().next().is_some_and(page_label) {
                    break;
                }
                let Some(captures) = BRACKET_ITEM.captures(part) else { continue };
                let Ok(first) = captures[1].parse::<u16>() else { continue };
                let last = captures.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(first);
                if (first..=last).contains(&number) {
                    return Some(start..line.len() - after.len());
                }
                if captures.get(3).is_some() {
                    break;
                }
            }
        }
    }
    None
}

fn fold_name_token(token: &str) -> String {
    let folded = fold(token);
    if folded.is_empty() { token.to_lowercase() } else { folded }
}

fn name_tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    NAME_TOKEN.find_iter(text).map(|token| fold_name_token(token.as_str()))
}

/// Normalize the whole surname before looking for exact tokens. A missing or malformed name is
/// never a match, even if the source gives the year.
pub(crate) fn surname_tokens(name: &str) -> Vec<String> {
    if !name.chars().any(char::is_alphabetic) || name.chars().any(char::is_numeric) {
        return Vec::new();
    }
    name_tokens(name).collect()
}

/// Find an exact surname mention, favoring the one nearest a known citation year.
pub(crate) fn surname_span(line: &str, surname: &[String], year_start: Option<usize>) -> Option<Range<usize>> {
    if surname.is_empty() {
        return None;
    }
    let tokens: Vec<_> = NAME_TOKEN.find_iter(line).collect();
    tokens.windows(surname.len())
        .filter(|words| words.iter().zip(surname).all(|(word, name)| fold_name_token(word.as_str()) == name.as_str()))
        .map(|words| words[0].start()..words[words.len() - 1].end())
        .min_by_key(|name| year_start.map_or(0, |year| name.start.abs_diff(year)))
}

/// Returns whether an exact surname mention gives the expected year. A different year or suffix
/// is not a year-free mention.
pub(crate) fn surname_citation(line: &str, surname: &[String], year: &str) -> Option<bool> {
    let names = match surname {
        [] => false,
        [one] => name_tokens(line).any(|word| word == *one),
        _ => name_tokens(line).collect::<Vec<_>>().windows(surname.len()).any(|words| words == surname),
    };
    if !names {
        return None;
    }
    if !year.is_empty() && cites_year(line, year) {
        return Some(true);
    }
    (year.is_empty() || !ANY_YEAR.is_match(line)).then_some(false)
}

/// A dated mention close enough to match the bibliography year provisionally.
pub(crate) fn near_citation_year<'a>(line: &'a str, surname: &[String], year: &str) -> Option<&'a str> {
    fn year_parts(year: &str) -> Option<(u16, &str)> {
        let digits = year.get(..4)?;
        let suffix = year.get(4..)?;
        if !digits.bytes().all(|byte| byte.is_ascii_digit())
            || suffix.len() > 1 || !suffix.bytes().all(|byte| byte.is_ascii_lowercase()) {
            return None;
        }
        Some((digits.parse().ok()?, suffix))
    }

    let (expected, suffix) = year_parts(year)?;
    if surname.is_empty() || cites_year(line, year) {
        return None;
    }
    static DATED_MENTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[12][0-9]{3}[a-z]?").unwrap());
    static COAUTHOR_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
        let name = r"(?:\p{Han}{1,8}|[\p{Lu}\p{Lt}][\p{Latin}\p{M}]*(?:[-'’][\p{Latin}\p{M}]+)*)";
        let conjunction = r"(?:(?:\s+|[,，]\s*)(?i:and)\s+|[,，]?\s*[&与和]\s*)";
        Regex::new(&format!(r"(?:(?:[,，、]\s*|{conjunction}){name})?{conjunction}{name}$")).unwrap()
    });
    DATED_MENTION.find_iter(line).find_map(|date| {
        let (observed, observed_suffix) = year_parts(date.as_str())?;
        let sibling = expected == observed && !suffix.is_empty()
            && !observed_suffix.is_empty() && suffix != observed_suffix;
        if (expected.abs_diff(observed) != 1 && !sibling)
            || line[..date.start()].ends_with(|ch: char| ch.is_ascii_alphanumeric())
            || line[date.end()..].starts_with(|ch: char| ch.is_ascii_alphanumeric()) {
            return None;
        }
        let separator = |ch: char| ch.is_whitespace() || ",，(（".contains(ch);
        let prefix = line[..date.start()].trim_end_matches(separator);
        if surname_span(prefix, surname, Some(prefix.len())).is_some_and(|name| {
            matches!(prefix[name.end..].trim_matches(separator), "" | "et al." | "et al" | "'s" | "’s")
        }) {
            return Some(date.as_str());
        }
        // Strip a bounded author list before checking the lead surname. This also gives a
        // token boundary to names joined by an unspaced Chinese conjunction.
        let coauthors = COAUTHOR_SUFFIX.find(prefix)?;
        let lead = prefix[..coauthors.start()].trim_end();
        surname_span(lead, surname, Some(lead.len()))
            .is_some_and(|name| name.end == lead.len())
            .then_some(date.as_str())
    })
}

/// Count bibliography collisions using the same surname and suffixed year as discovery.
fn ambiguous_entries(entries: &[Entry]) -> Vec<bool> {
    let mut by_surname = HashMap::<_, Vec<_>>::new();
    for (index, entry) in entries.iter().enumerate() {
        let surname = surname_tokens(&entry.surname);
        if entry.parsed && !surname.is_empty() {
            by_surname.entry(surname).or_default().push((index, entry.year.as_str()));
        }
    }
    let mut ambiguous = vec![false; entries.len()];
    for group in by_surname.values().filter(|group| group.len() > 1) {
        let mut by_year = HashMap::new();
        for &(_, year) in group {
            *by_year.entry(year).or_insert(0) += 1;
        }
        for &(index, year) in group {
            ambiguous[index] = year.is_empty() || by_year[year] > 1;
        }
    }
    ambiguous
}

/// Strong matches come first, with source order preserved within each tier.
fn candidates(
    lines: &[(usize, String, bool)],
    headings: &[(Option<String>, Option<String>)],
    folded_lines: &[(String, String)],
    entry: &Entry,
    ambiguous: bool,
) -> Vec<Value> {
    let reference = leading_bracket_ref(&entry.entry).or_else(|| leading_bracket_ref(&entry.raw));
    if !entry.parsed && reference.is_none() {
        return Vec::new();
    }
    let surname = surname_tokens(&entry.surname);
    let title_word = entry.title.split(|c: char| !c.is_alphanumeric()).map(fold).find(|w| w.len() >= 5);
    let mut strong = Vec::new();
    let mut near = Vec::new();
    let mut weak = Vec::new();
    for (index, (number, line, inside)) in lines.iter().enumerate() {
        if *inside || line.trim_start().starts_with('#') {
            continue;
        }
        let (_, flat) = &folded_lines[index];
        let numbered = reference.as_deref().is_some_and(|num| names_bracket_ref(line, num));
        let names_possible = surname.first().is_some_and(|token| !token.is_ascii() || flat.contains(token.as_str()));
        let author = names_possible.then(|| surname_citation(line, &surname, &entry.year)).flatten();
        let title = entry.year.is_empty() && title_word.as_ref().is_some_and(|word| flat.contains(word.as_str()));
        let strong_hit = numbered || author == Some(true) || (author.is_some() && title);
        let other_year = (names_possible && !strong_hit && strong.is_empty()
            && author.is_none() && near.len() < MAX_CANDIDATES)
            .then(|| near_citation_year(line, &surname, &entry.year)).flatten();
        if !strong_hit && other_year.is_none()
            && (author.is_none() || weak.len() == MAX_CANDIDATES || (!ambiguous && !strong.is_empty())) {
            continue;
        }
        let (heading, anchor) = &headings[index];
        let text: String = line.trim().chars().take(CANDIDATE_CHARS).collect();
        let mut hit = json!({ "line": number, "heading": heading, "anchor": anchor, "text": text });
        if strong_hit {
            strong.push(hit);
            if strong.len() == MAX_CANDIDATES {
                break;
            }
        } else if let Some(other_year) = other_year {
            hit["match"] = json!("year_mismatch");
            hit["observed_year"] = json!(other_year);
            near.push(hit);
        } else {
            hit["match"] = json!("surname");
            weak.push(hit);
        }
    }
    let keep_weak = strong.is_empty() || ambiguous;
    // A disputed date is useful when discovery has no exact hit.
    if strong.is_empty() {
        strong = near;
    }
    if keep_weak {
        let remaining = MAX_CANDIDATES - strong.len();
        strong.extend(weak.into_iter().take(remaining));
    }
    strong
}

/// Whether a line cites `year`: the four digits, followed by the year's own letter when it has
/// one, and not by another letter when it has none.
pub(crate) fn cites_year(line: &str, year: &str) -> bool {
    cited_year_span(line, year).is_some()
}

pub(crate) fn cited_year_span(line: &str, year: &str) -> Option<Range<usize>> {
    let digits: String = year.chars().take(4).collect();
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let letter = year.chars().nth(4);
    let mut start = 0;
    while let Some(at) = line[start..].find(&digits) {
        let at = start + at;
        let before = line[..at].chars().next_back();
        let digits_end = at + digits.len();
        let after = line[digits_end..].chars().next();
        let bounded = !before.is_some_and(|c| c.is_ascii_digit());
        if bounded {
            match letter {
                Some(target) => {
                    // Match `1999b` as well as compact multi-letter lists like `1999a, b`, `1999a,b`, `1999a/b`, `1999a and b`.
                    let mut pos = digits_end;
                    loop {
                        let Some(ch) = line[pos..].chars().next().filter(|c| c.is_ascii_lowercase()) else {
                            break;
                        };
                        let next_pos = pos + ch.len_utf8();
                        if line[next_pos..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) {
                            break;
                        }
                        if ch == target {
                            return Some(at..next_pos);
                        }
                        let tail = &line[next_pos..];
                        let sep_len = if let Some(rest) = tail.trim_start_matches(' ').strip_prefix(',')
                            .or_else(|| tail.trim_start_matches(' ').strip_prefix('、'))
                            .or_else(|| tail.trim_start_matches(' ').strip_prefix('/'))
                            .or_else(|| tail.trim_start_matches(' ').strip_prefix('&'))
                        {
                            let after_sep = rest.trim_start_matches(' ');
                            tail.len() - after_sep.len()
                        } else if let Some(rest) = tail.strip_prefix(" and ") {
                            let after_sep = rest.trim_start_matches(' ');
                            tail.len() - after_sep.len()
                        } else {
                            break;
                        };
                        pos = next_pos + sep_len;
                    }
                }
                None => {
                    if !after.is_some_and(|c| c.is_ascii_alphanumeric()) {
                        return Some(at..digits_end);
                    }
                }
            }
        }
        start = digits_end;
    }
    None
}

/// Each line's section heading (the last heading in the book's language, or the last heading)
/// and the anchor of the group whose headings name it.
pub(crate) fn line_headings(lines: &[(usize, String, bool)], groups: &Value) -> Vec<(Option<String>, Option<String>)> {
    let mut anchors: HashMap<String, String> = HashMap::new();
    for group in groups.as_array().into_iter().flatten() {
        let anchor = pstr(group, "anchor");
        for heading in group["headings"].as_array().into_iter().flatten() {
            if let Some(text) = heading.as_str() {
                anchors.entry(bare_heading(text).to_string()).or_insert_with(|| anchor.clone());
            }
        }
    }
    let mut current: Option<String> = None;
    let mut any: Option<String> = None;
    lines
        .iter()
        .map(|(_, line, _)| {
            // A location names its heading without the OCR's emphasis marks (`\* 导论 \*` is 导论).
            if let Some(text) = heading_text(line).map(|t| bare_heading(&t).to_string()) {
                if HAN.is_match(&text) {
                    current = Some(text.clone());
                }
                any = Some(text);
            }
            let heading = current.clone().or_else(|| any.clone());
            let anchor = heading.as_ref().and_then(|h| anchors.get(h)).cloned();
            (heading, anchor)
        })
        .collect()
}

/// A title as the box match compares it: lower-case letters and digits only.
pub(crate) fn title_key(title: &str) -> String {
    fold(title)
}

/// About this many material lines make one part (one message of a reading job).
const PART_LINES: usize = 60;
/// A part closes early when its text passes this many characters.
const PART_CHARS: usize = 12_000;
/// The parts one reading job (one conversation) holds.
const PARTS_PER_JOB: usize = 4;

pub const MODEL: &str = "deepseek-official/deepseek-flash";
const READ_INSTRUCTION: &str = "dsh-cited-read-instructions.zh.md";
const READ_PROMPT: &str = "按以上说明读本段的参考文献，写出 JSON 文件并运行自查。最后只回复一行 JSON。";
const NEXT_PROMPT: &str = "继续：按同一份说明读下一段，写出 JSON 文件并运行自查。最后只回复一行 JSON。";

/// One line of the reference material: its source line number and its cleaned text.
#[derive(Clone, Debug)]
pub struct Material {
    pub line: usize,
    pub text: String,
}

/// The reference material of a source: every non-empty line of its reference sections, cleaned, without
/// the lines in translation. A list that holds both Latin entries and entries with Chinese in them is the
/// original followed by its translation (Grossman 2002, Hart 1995): its Chinese lines are left out. A list
/// that is all Chinese is the book's own.
pub fn material(source: &str, custom: &str) -> Vec<Material> {
    let lines = reference_lines(source, custom);
    let han = |line: &str| HAN.find_iter(line).count() >= 2;
    let listed: Vec<&String> = lines.iter().filter(|(_, l, inside)| *inside && !l.trim().is_empty()).map(|(_, l, _)| l).collect();
    let mixed = listed.iter().any(|l| han(l)) && listed.iter().any(|l| !han(l));
    // hickey2012wine (2026-11-11): a heading inside a running list, with list lines of its own under it, is
    // part of the list: an author-date list whose author lines the OCR made headings ("# Mazza, Roberta").
    // It reaches the reader as its text, without its `#` marks; the list's own heading and a heading with no
    // line of its own under it (the bilingual source's first copy, an index) do not.
    let mut kept: Vec<(usize, String, bool)> = Vec::with_capacity(lines.len());
    for index in 0..lines.len() {
        let (n, line, inside) = &lines[index];
        if let Some(text) = heading_text(line) {
            let before = lines[..index].iter().rev().find(|(_, l, _)| !l.trim().is_empty() && heading_text(l).is_none());
            let running = before.is_some_and(|(_, _, inside)| *inside);
            let own = lines[index + 1..]
                .iter()
                .take_while(|(_, l, _)| heading_text(l).is_none())
                .any(|(_, l, inside)| *inside && !l.trim().is_empty());
            if running && own && !is_reference_heading(&text, custom) {
                kept.push((*n, text, true));
                continue;
            }
        }
        kept.push((*n, line.clone(), *inside));
    }
    kept.into_iter()
        .filter(|(_, line, inside)| *inside && !line.trim().is_empty() && !translated(line) && !(mixed && han(line)))
        .map(|(n, line, _)| Material { line: n, text: clean(&line) })
        .filter(|m| !m.text.is_empty())
        .collect()
}

/// Cut the material into parts of about [`PART_LINES`] lines or [`PART_CHARS`] characters. A part ends,
/// where it can, after a line that closes an entry (`.`, `)` or a line-break `\`), so an entry is not cut.
fn parts(material: &[Material], raw: &[&str]) -> Vec<Vec<Material>> {
    let closes = |m: &Material| {
        let line = raw.get(m.line - 1).map(|l| l.trim_end()).unwrap_or_default();
        line.ends_with('\\') || line.ends_with('.') || line.ends_with(')') || line.ends_with('。')
    };
    let mut out: Vec<Vec<Material>> = Vec::new();
    let mut current: Vec<Material> = Vec::new();
    let mut chars = 0usize;
    for m in material {
        chars += m.text.chars().count();
        current.push(m.clone());
        let full = current.len() >= PART_LINES || chars >= PART_CHARS;
        let hard = current.len() >= PART_LINES + 15 || chars >= PART_CHARS + 3_000;
        if (full && closes(m)) || hard {
            out.push(std::mem::take(&mut current));
            chars = 0;
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Text as the entry check compares it: one space for any run of spaces, one kind of quote mark, lower case.
fn norm(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| match c {
            '‘' | '’' | 'ʼ' | '`' | '′' => '\'',
            '“' | '”' | '″' => '"',
            '\u{a0}' => ' ',
            other => other,
        })
        .collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn part_id(job: usize, part: usize) -> String {
    format!("r{job:02}-{part}")
}

fn read_dir(work: &str) -> String {
    ps::join(work, "read")
}

fn answer_path(work: &str, id: &str) -> String {
    ps::join(&ps::join(&read_dir(work), "out"), &format!("{id}.json"))
}

// --- plan ----------------------------------------------------------------------------------------

fn plan_step(p: &Params, manifest: &Value, key: &str, work: &str, zt: &mut Zt) -> Result<i32> {
    let source_path = if p.source.is_empty() { pstr(manifest, "source") } else { p.source.clone() };
    if source_path.is_empty() {
        bail!("the staging manifest names no source; pass -Source");
    }
    let bytes = std::fs::read(&source_path).with_context(|| format!("failed to read {source_path}"))?;
    let source = String::from_utf8_lossy(&bytes).trim_start_matches('\u{FEFF}').to_string();
    let raw: Vec<&str> = source.lines().collect();
    let found = material(&source, &p.heading);
    let cut = parts(&found, &raw);

    // One job per PARTS_PER_JOB parts; part (job, k) is `rJJ-K`.
    let mut plan_parts = Vec::new();
    for (index, part) in cut.iter().enumerate() {
        let (job, k) = (index / PARTS_PER_JOB + 1, index % PARTS_PER_JOB + 1);
        plan_parts.push(json!({
            "id": part_id(job, k),
            "job": job,
            "lines": part.iter().map(|m| m.line).collect::<Vec<_>>(),
        }));
    }
    let plan_hash = crate::canon::hash_value(&json!({ "source": crate::canon::sha256_hex(&bytes), "heading": p.heading, "parts": plan_parts }));
    let plan = json!({
        "schema_version": 2,
        "kind": "cited_plan",
        "book": key,
        "title": pstr(manifest, "book_title"),
        "source": source_path,
        "heading": p.heading,
        "source_sha256": crate::canon::sha256_hex(&bytes),
        "plan_hash": plan_hash,
        "parts": plan_parts,
        "rows": [],
    });
    let plan_path = ps::join(work, "plan.json");
    // A new plan of other parts makes every old answer stale.
    let old = util::read_json(&plan_path).ok();
    let read = read_dir(work);
    if old.as_ref().is_some_and(|old| old["plan_hash"] != json!(plan_hash)) && std::path::Path::new(&read).is_dir() {
        std::fs::remove_dir_all(&read)?;
    }
    util::write_atomic(&plan_path, &ps::json_pretty(&plan))?;

    std::fs::create_dir_all(ps::join(&read, "out"))?;
    let doc = util::read_text(ps::join(&common::scripts_dir(), READ_INSTRUCTION))?.replace("{{KEY}}", key);
    let doc_path = ps::join(&read, READ_INSTRUCTION);
    util::write_atomic(&doc_path, &doc)?;
    let text_of: HashMap<usize, &str> = found.iter().map(|m| (m.line, m.text.as_str())).collect();
    let mut jobs = Vec::new();
    let mut settled = 0usize;
    let jobs_total = cut.len().div_ceil(PARTS_PER_JOB);
    for job in 1..=jobs_total {
        let own: Vec<&Value> = plan["parts"].as_array().into_iter().flatten().filter(|x| x["job"].as_u64() == Some(job as u64)).collect();
        let mut files = Vec::new();
        for (k, part) in own.iter().enumerate() {
            let id = pstr(part, "id");
            let answer = answer_path(work, &id);
            let mut text = format!("# 参考文献读取任务 {id}（第 {} 段，共 {} 段）\n\n输出文件：{answer}\n\n## 本段的原文行\n\n", k + 1, own.len());
            for n in part["lines"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                text.push_str(&format!("L{n}: {}\n", text_of.get(&(n as usize)).copied().unwrap_or_default()));
            }
            text.push_str(&format!("\nSELF-CHECK: zt-digest cited -Step precheck -Staging \"{}\" -Draft \"{answer}\"\n", p.staging));
            let path = ps::join(&read, &format!("part-{id}.md"));
            util::write_atomic(&path, &text)?;
            files.push((id, path, answer));
        }
        let passed = files.iter().all(|(_, _, answer)| answer_faults_for(&plan, &found, answer).is_empty());
        if passed {
            settled += 1;
            continue;
        }
        let (first, rest) = files.split_first().context("a job without parts")?;
        jobs.push(json!({
            "id": format!("r{job:02}"),
            "files": [doc_path, first.1],
            "prompt": READ_PROMPT,
            "then": rest.iter().map(|(_, path, _)| json!({ "files": [path], "prompt": NEXT_PROMPT })).collect::<Vec<_>>(),
            "skills": ["asd-ste100-zh"],
            "model": MODEL,
            "effort": "high",
            "answer": files.last().map(|f| f.2.clone()),
        }));
    }
    let jobs_path = ps::join(&read, "jobs.json");
    util::write_atomic(&jobs_path, &ps::json_pretty(&json!(jobs)))?;

    if std::path::Path::new(&ps::join(&p.staging, "ledger.sqlite3")).is_file() {
        let prepared = crate::ledger::Prepared::read(&p.staging, zt)?;
        crate::ledger::cited_register(&prepared, key)?;
    }
    let mut line = json!({ "ok": true, "rows": found.len(), "parts": cut.len(), "jobs": jobs.len(), "plan": plan_path });
    if settled > 0 {
        line["settled"] = json!(settled);
    }
    if !jobs.is_empty() {
        line["file"] = json!(jobs_path);
    }
    util::print_line(&util::compact(&line))?;
    Ok(0)
}

// --- precheck ------------------------------------------------------------------------------------

fn read_plan(work: &str) -> Result<Value> {
    let plan = util::read_json(ps::join(work, "plan.json")).context("no cited plan; run -Step plan first")?;
    if plan["kind"] != "cited_plan" || plan["schema_version"] != 2 {
        bail!("cited\\plan.json is not a reading plan; run -Step plan");
    }
    Ok(plan)
}

/// The plan's material, read again from its frozen source.
fn plan_material(plan: &Value) -> Result<Vec<Material>> {
    let path = pstr(plan, "source");
    let bytes = std::fs::read(&path).with_context(|| format!("failed to read {path}"))?;
    let source = String::from_utf8_lossy(&bytes).trim_start_matches('\u{FEFF}').to_string();
    Ok(material(&source, &pstr(plan, "heading")))
}

/// The part an answer file belongs to: the one whose answer path it is.
fn part_of<'a>(plan: &'a Value, answer: &str) -> Option<&'a Value> {
    let stem = std::path::Path::new(answer).file_stem()?.to_str()?.to_string();
    plan["parts"].as_array()?.iter().find(|part| pstr(part, "id") == stem)
}

fn answer_faults_for(plan: &Value, material: &[Material], answer: &str) -> Vec<String> {
    match util::read_json(answer) {
        Ok(value) => part_faults(plan, material, &value, answer),
        Err(_) => vec![format!("answer R0 no readable JSON answer at {answer}")],
    }
}

/// The lines of a part's job (an entry may name a line of an earlier part of its job, when it starts there).
fn job_lines(plan: &Value, job: u64) -> std::collections::HashSet<usize> {
    plan["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["job"].as_u64() == Some(job))
        .flat_map(|part| part["lines"].as_array().cloned().unwrap_or_default())
        .filter_map(|n| n.as_u64().map(|n| n as usize))
        .collect()
}

fn line_numbers(value: &Value) -> Vec<usize> {
    value.as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as usize)).collect()
}

/// The faults of one part's answer. `answer_file` names the part; an empty name takes the part from the
/// answer's own `part` field (plan time). Each fault is one line: `<where> <rule> <what>`.
fn part_faults(plan: &Value, material: &[Material], answer: &Value, answer_file: &str) -> Vec<String> {
    let part = if answer_file.is_empty() { None } else { part_of(plan, answer_file) };
    let Some(part) = part else {
        return vec![format!("answer R0 `{answer_file}` is no part's answer file")];
    };
    let text_of: HashMap<usize, &str> = material.iter().map(|m| (m.line, m.text.as_str())).collect();
    let allowed = job_lines(plan, part["job"].as_u64().unwrap_or(0));
    let own: Vec<usize> = line_numbers(&part["lines"]);
    let Some(entries) = answer["entries"].as_array() else {
        return vec!["answer R0 the answer has no `entries` array".to_string()];
    };
    let mut faults = Vec::new();
    let mut covered: std::collections::HashSet<usize> = line_numbers(&answer["skip"]).into_iter().collect();
    for (index, item) in entries.iter().enumerate() {
        let at = format!("entry{}", index + 1);
        let lines = line_numbers(&item["lines"]);
        if lines.is_empty() {
            faults.push(format!("{at} R1 `lines` is empty"));
            continue;
        }
        if let Some(bad) = lines.iter().find(|n| !allowed.contains(n)) {
            faults.push(format!("{at} R1 L{bad} is not a line of this job"));
            continue;
        }
        covered.extend(lines.iter().copied());
        let mut sorted = lines.clone();
        sorted.sort_unstable();
        let joined = norm(&sorted.iter().map(|n| text_of.get(n).copied().unwrap_or_default()).collect::<Vec<_>>().join(" "));
        let entry = pstr(item, "entry");
        let entry_n = norm(&entry);
        if entry_n.is_empty() || !joined.contains(&entry_n) {
            faults.push(format!("{at} R2 `entry` is not copied from its lines: copy it letter by letter from L{}", sorted[0]));
            continue;
        }
        let dashed = DASHES.is_match(entry.trim());
        let authors = pstr(item, "authors");
        let surname = surname_of(&authors);
        if !authors.trim().is_empty() && !dashed && !entry_n.contains(&norm(&surname)) {
            faults.push(format!("{at} R3 the first author's surname `{surname}` is not in `entry`"));
        }
        if dashed && authors.trim().is_empty() {
            faults.push(format!("{at} R3 `entry` starts with a dash run: write the authors it repeats in `authors`"));
        }
        let year = pstr(item, "year");
        if year.is_empty() {
            if let Some(caps) = YEAR4.captures(&entry) {
                faults.push(format!("{at} R4 `entry` holds the year {}; write it in `year`", &caps[1]));
            }
        } else if !entry.contains(&year) {
            faults.push(format!("{at} R4 the year `{year}` is not in `entry`"));
        }
        let title = pstr(item, "title");
        if title.trim().is_empty() {
            faults.push(format!("{at} R5 `title` is empty"));
        } else if !entry_n.contains(&norm(&title)) {
            faults.push(format!("{at} R5 `title` is not copied from `entry`"));
        }
    }
    for n in own.iter().filter(|n| !covered.contains(n)) {
        let text: String = text_of.get(n).copied().unwrap_or_default().chars().take(120).collect();
        faults.push(format!("L{n} R6 this line is in no entry and not in `skip`: {text}"));
    }
    faults
}

fn precheck_step(p: &Params, work: &str) -> Result<i32> {
    if p.draft.is_empty() {
        bail!("-Draft is required for -Step precheck");
    }
    let plan = read_plan(work)?;
    let found = plan_material(&plan)?;
    let faults = answer_faults_for(&plan, &found, &p.draft);
    let mut lines = faults.clone();
    lines.push(format!("faults: {}", faults.len()));
    util::print_lines(&lines)?;
    Ok(0)
}

// --- apply ---------------------------------------------------------------------------------------

/// A table cell: one line, no `|`.
pub(crate) fn cell(text: &str) -> String {
    text.replace('|', "／").replace(['\n', '\r'], " ").trim().to_string()
}

/// The entry as the list shows it: a leading dash run is replaced by the authors it repeats.
fn display(entry: &str, authors: &str) -> String {
    let entry = entry.trim();
    match DASHES.find(entry) {
        Some(found) if !authors.trim().is_empty() => {
            let rest = entry[found.end()..].trim_start();
            // `——Futūḥ: al-Balādhurī, …` names its author after the short title: the dash run only goes.
            if norm(rest).contains(&norm(&surname_of(authors))) {
                return rest.to_string();
            }
            let gap = if rest.starts_with([',', '.', ':', ';']) { "" } else if rest.starts_with('(') { " " } else { ", " };
            format!("{}{gap}{rest}", authors.trim().trim_end_matches(','))
        }
        _ => entry.to_string(),
    }
}

/// Every passing entry of the plan, in source order, with the repeated works removed, as list rows; or the
/// parts whose answer is missing or faulty.
fn read_rows(plan: &Value, work: &str) -> Result<(Vec<Entry>, usize, Vec<String>)> {
    let found = plan_material(plan)?;
    let text_of: HashMap<usize, &str> = found.iter().map(|m| (m.line, m.text.as_str())).collect();
    let mut open = Vec::new();
    let mut gathered: Vec<(usize, usize, Value)> = Vec::new();
    for part in plan["parts"].as_array().into_iter().flatten() {
        let id = pstr(part, "id");
        let answer = answer_path(work, &id);
        let faults = answer_faults_for(plan, &found, &answer);
        if !faults.is_empty() {
            open.push(format!("{id} ({})", faults.len()));
            continue;
        }
        let value = util::read_json(&answer)?;
        for (index, item) in value["entries"].as_array().into_iter().flatten().enumerate() {
            let first = line_numbers(&item["lines"]).into_iter().min().unwrap_or(0);
            gathered.push((first, index, item.clone()));
        }
    }
    gathered.sort_by_key(|(line, index, _)| (*line, *index));
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut rows = Vec::new();
    let mut repeated = 0usize;
    // An author index names the author once and lists the works after it on the same line (`Abbott, N., Arabic
    // Literary Papyri, 437; “Arabic Paleography,” 560`): an entry without authors takes the authors of the entry
    // before it on the same line. morony2005iraq: 1,164 of 2,819 entries had none, so 642 of its works had no
    // surname, no citing line, no id of their own, and a one-word title no Card check could pass.
    let mut previous: Option<(usize, String)> = None;
    for (first, _, item) in gathered {
        let mut authors = pstr(&item, "authors").trim().to_string();
        match &previous {
            Some((line, before)) if authors.is_empty() && *line == first && !before.is_empty() => authors = before.clone(),
            _ => {}
        }
        previous = Some((first, authors.clone()));
        let title = pstr(&item, "title").trim().to_string();
        let year = pstr(&item, "year").trim().to_string();
        let surname = surname_of(&authors);
        let entry = display(&pstr(&item, "entry"), &authors);
        let identity = format!("{}|{}|{}", fold(&surname), year, title_key(if title.is_empty() { &entry } else { &title }).chars().take(60).collect::<String>());
        // The same entry text is the same work too: a repeated passage read twice can give it two titles
        // (`*The Public Finances*` and `The Public Finances (3rd edn)`, atkinson2015lectures, 2026-11-07).
        let text = format!("entry|{}", fold(&entry));
        if seen.contains(&identity) || seen.contains(&text) {
            repeated += 1;
            continue;
        }
        seen.insert(identity);
        seen.insert(text);
        let mut lines = line_numbers(&item["lines"]);
        lines.sort_unstable();
        rows.push(Entry {
            row: rows.len() + 1,
            raw: lines.iter().map(|n| text_of.get(n).copied().unwrap_or_default()).collect::<Vec<_>>().join(" "),
            entry,
            parsed: !surname.is_empty(),
            surname,
            authors,
            year,
            title,
            venue: pstr(&item, "venue").trim().to_string(),
        });
    }
    Ok((rows, repeated, open))
}

/// The Cited list Card's title and body.
pub fn list_card(book_title: &str, key: &str, rows: &[(String, String, String, String)]) -> (String, String) {
    let title = format!("参考文献：《{book_title}》引用的 {} 篇文献", rows.len());
    let mut body = format!(
        "本卡是《{book_title}》的参考文献表。表中按原书顺序列出它的 {} 篇参考文献；每篇文献有一张文献引用卡，排在本卡之后。\n\n| 编号 | 文献 | 年份 | 引用处 | 关系 |\n| --- | --- | --- | --- | --- |\n",
        rows.len()
    );
    for (index, (entry, year, cited_at, relation)) in rows.iter().enumerate() {
        body.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            index + 1,
            cell(entry),
            cell(year),
            cell(cited_at),
            cell(relation)
        ));
    }
    body.push_str(&format!("\n来源：[[{key}]] 参考文献"));
    (title, body)
}

/// The existing Cited list of the book, if any: its address and its rows.
pub fn existing_list(zt: &mut Zt, key: &str) -> Result<Option<Value>> {
    let reply = zt.request("get_cited", json!({ "at": key }))?;
    if reply["result"]["isError"] == true {
        let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
        if text.contains("has no Cited list") {
            return Ok(None);
        }
        bail!("get_cited {key}: {text}");
    }
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or("{}");
    Ok(Some(serde_json::from_str(text).context("get_cited: the answer is not JSON")?))
}


fn apply_step(p: &Params, manifest: &Value, key: &str, work: &str, zt: &mut Zt) -> Result<i32> {
    let plan = read_plan(work)?;
    let (parsed, repeated, open) = read_rows(&plan, work)?;
    if !open.is_empty() {
        bail!("{} part(s) have no passing answer: {}", open.len(), open.join(", "));
    }
    let ids = ids(&parsed);
    let bytes = std::fs::read(pstr(&plan, "source"))?;
    let source = String::from_utf8_lossy(&bytes).trim_start_matches('\u{FEFF}').to_string();
    let lines = reference_lines(&source, &pstr(&plan, "heading"));
    let headings = line_headings(&lines, &manifest["groups"]);
    let folded_lines: Vec<(String, String)> = lines.iter().map(|(_, l, _)| { let lower = l.to_lowercase(); let flat = fold(&lower); (lower, flat) }).collect();

    // The Literature trees of the box, for the works the box already holds.
    let listed = zt.call("list_trees", json!({ "zone": "literature" }))?;
    let mut box_titles: HashMap<String, String> = HashMap::new();
    for tree in listed["trees"].as_array().into_iter().flatten() {
        let root = pstr(tree, "root");
        let title = title_key(&pstr(tree, "title"));
        if root != key && title.len() >= 12 {
            box_titles.entry(title).or_insert(root);
        }
    }
    let rows: Vec<Value> = parsed
        .iter()
        .zip(&ids)
        .zip(ambiguous_entries(&parsed))
        .map(|((e, id), ambiguous)| {
            let in_box = (title_key(&e.title).len() >= 12).then(|| box_titles.get(&title_key(&e.title)).cloned()).flatten();
            json!({
                "row": e.row,
                "id": id,
                "raw": e.raw,
                "entry": e.entry,
                "authors": e.authors,
                "surname": e.surname,
                "year": e.year,
                "title": e.title,
                "venue": e.venue,
                "parsed": e.parsed,
                "box": in_box,
                "ambiguous": ambiguous,
                "candidates": candidates(&lines, &headings, &folded_lines, e, ambiguous),
            })
        })
        .collect();

    let existing = existing_list(zt, key)?;
    let kept = |entry: &str, field: &str| -> Option<String> {
        existing.as_ref().and_then(|list| {
            list["rows"].as_array().into_iter().flatten().find(|row| pstr(row, "entry") == cell(entry)).map(|row| pstr(row, field))
        })
    };
    let table: Vec<(String, String, String, String)> = rows
        .iter()
        .map(|row| {
            let entry = pstr(row, "entry");
            let year = pstr(row, "year");
            let cited_at = kept(&entry, "cited_at").filter(|v| !v.is_empty()).unwrap_or_else(|| "—".into());
            let relation = kept(&entry, "relation").filter(|v| !v.is_empty()).unwrap_or_else(|| "—".into());
            (entry, if year.is_empty() { "—".into() } else { year }, cited_at, relation)
        })
        .collect();
    let mut card = existing.as_ref().map(|list| pstr(list, "list"));
    let mut changed = false;
    if !table.is_empty() && p.apply {
        let (title, body) = list_card(&pstr(manifest, "book_title"), key, &table);
        match &card {
            Some(address) => {
                let current = zt.call("get_card", json!({ "at": address }))?;
                if pstr(&current, "title") != title || pstr(&current, "body").trim_end() != body.trim_end() {
                    zt.call("edit_card", json!({ "at": address, "title": title, "body": body }))?;
                    changed = true;
                }
            }
            None => {
                let created = zt.call(
                    "create_successor",
                    json!({ "at": format!("{key}/1"), "kind": "side", "type": "cited", "title": title, "body": body }),
                )?;
                card = Some(pstr(&created, "address"));
                changed = true;
            }
        }
    }
    let report = json!({
        "schema_version": 1,
        "kind": "cited_apply",
        "ok": true,
        "unit": "cited/book@1",
        "token": p.token,
        "book": key,
        "plan_hash": plan["plan_hash"],
        "applied": p.apply,
        "list": card,
        "rows": table.len(),
        "repeated": repeated,
        "refused": [],
        "changed": changed,
    });
    util::write_atomic(ps::join(work, "apply.json"), &ps::json_pretty(&report))?;
    // The rows the Cited Cards read (cited-cards reads them when their plan_hash is the plan's).
    util::write_atomic(ps::join(work, "merged.json"), &ps::json_pretty(&json!({ "plan_hash": plan["plan_hash"], "rows": rows })))?;
    util::print_line(&util::compact(&json!({ "ok": true, "rows": table.len(), "card": card, "repeated": repeated })))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // autor2004will (2026-11-09): the paper numbers its sections, "# IX References" and "# IX 参考文献", and
    // the Cited layer found no reference list.
    #[test]
    fn a_numbered_reference_heading_opens_the_list() {
        for heading in ["IX References", "IX 参考文献", "7 参考文献", "VII. Bibliography", "References"] {
            assert!(is_reference_heading(heading, ""), "{heading}");
        }
        for heading in ["IX Conclusion", "IV 文献综述的方法", "Ixion references"] {
            assert!(!is_reference_heading(heading, ""), "{heading}");
        }
    }

    #[test]
    fn an_unlettered_work_skips_the_letters_the_list_already_uses() {
        let entry = |row: usize, year: &str| Entry {
            row,
            raw: String::new(),
            entry: String::new(),
            authors: "Bowman, Alan K.".into(),
            surname: "Bowman".into(),
            year: year.into(),
            title: format!("t{row}"),
            venue: String::new(),
            parsed: true,
        };
        let got = ids(&[entry(1, "1994"), entry(2, "1994a"), entry(3, "1994b")]);
        assert_eq!(got, vec!["bowman1994c", "bowman1994a", "bowman1994b"]);
    }

    #[test]
    fn a_heading_wrapped_in_escaped_stars_still_opens_the_list() {
        // cribiore2001gymnastics: `# \* Select Bibliography \*` ... `# \* Index \*`.
        assert!(is_reference_heading("\\* Select Bibliography \\*", ""));
        assert!(is_reference_heading("*References*", ""));
        assert!(is_index_heading("\\* Index \\*"));
        assert!(is_notes_heading("\\* Notes \\*"));
        let source = "# \\* Conclusion \\*\n\nText.\n\n# \\* Select Bibliography \\*\n\n# 精选参考文献\n\nBeck, Frederick A. 1975. Album of Greek Education. Sydney.\\\nBonner, Stanley F. 1949. Roman Declamation. Liverpool.\n\n# \\* Index \\*\n\nAchilles, 34\n";
        let inside: Vec<usize> = reference_lines(source, "").into_iter().filter(|(_, _, i)| *i).map(|(n, _, _)| n).collect();
        assert_eq!(inside, vec![6, 8, 9, 10, 11]);
        let lines = reference_lines("# \\* 导论 \\*\n\nSee Beck 1975.\n", "");
        let groups = json!([{ "anchor": "k/1", "headings": ["\\* 导论 \\*"] }]);
        assert_eq!(line_headings(&lines, &groups)[2], (Some("导论".to_string()), Some("k/1".to_string())));
    }

    #[test]
    fn a_transliterated_name_folds_to_its_plain_letters() {
        assert_eq!(fold("Ṭāhir"), "tahir");
        assert_eq!(fold("Tāhir"), "tahir");
        assert_eq!(fold("al-Aṣīl"), fold("Al-Asil"));
        assert_eq!(fold("Mīrkhwānd"), fold("Mirkhwānd"));
        assert_eq!(fold("Ḥasan ibn Ẓāhir ʿAlī"), "hasanibnzahiràli".replace('à', "a").as_str());
        assert_eq!(fold("Ab Iorwerth"), "abiorwerth");
    }

    #[test]
    fn a_doubled_consonant_may_stand_anywhere_in_a_name() {
        assert_eq!(squeeze(&fold("Ibn Batūṭṭa")), squeeze(&fold("Ibn Baṭṭūṭa")));
        assert_ne!(squeeze(&fold("Ibn Baṭṭūṭa")), squeeze(&fold("Ibn Jubayr")));
    }

    #[test]
    fn a_term_hit_inside_the_quoted_reference_is_no_fault() {
        let entry = "Messina, V., L'area di al-Madā'in. Dal declino di Seleucia alla Fondazione di Veh Ardashir, in: Genito, B. and Caterina, L. (eds.), Naples 2015.";
        assert!(quotes_the_reference("uses `Veh Ardashir` for `韦赫·阿尔达希尔`: Dal declino di Seleucia alla Fondazione di Veh Ardashir, in: Genito, B.", entry));
        assert!(!quotes_the_reference("uses `Veh Ardashir` for `韦赫·阿尔达希尔`: 本书在这里写 Veh Ardashir。", entry));
    }

    fn discovered_citations(source: &str, entries: &[Entry]) -> Vec<Value> {
        let lines = reference_lines(source, "");
        let headings = line_headings(&lines, &json!([]));
        let folded: Vec<(String, String)> = lines.iter().map(|(_, line, _)| (line.to_lowercase(), fold(line))).collect();
        candidates(&lines, &headings, &folded, &entries[0], ambiguous_entries(entries)[0])
    }

    fn discovered_citation_lines(source: &str, entries: &[Entry]) -> Vec<u64> {
        discovered_citations(source, entries)
            .iter()
            .map(|candidate| candidate["line"].as_u64().expect("source line number"))
            .collect()
    }

    #[test]
    fn discovery_indexes_numbered_citations_but_ignores_pages_and_zet_links() {
        let source = r"# Opening [3]
See [3].
See [1, 3].
See [1; 3].
See [1-3].
See [1–3].
See \[3\].
See [9, pp. 3–4].
See pp. 3–4.
See [[3]] and [[3|a]].
See [13].
# References
[3] Smith, J. (1999). Bargaining.
";
        for (number, expected) in [(3, vec![2_u64, 3, 4, 5, 6, 7]), (2, vec![5_u64, 6])] {
            let entry = Entry {
                entry: format!("[{number}] Smith, J. (1999). Bargaining."),
                surname: "Smith".into(),
                year: "1999".into(),
                title: "Bargaining".into(),
                parsed: true,
                ..Entry::default()
            };
            assert_eq!(discovered_citation_lines(source, &[entry]), expected, "reference [{number}]");
        }
    }

    #[test]
    fn discovery_orders_strong_matches_before_exact_year_free_surname_tokens() {
        let source = "# Evidence\nSmith objects to that account.\nSmithsonian records differ.\nSmith's (1999a) explanation is the starting point.\nSmith (1999b) makes another argument.\nSmith (1999) is a different entry.\nGoldsmith supplies another account.\nThe review follows SMITH closely.\n# References\nSmith (1999a). Bargaining.\n";
        let entry = Entry {
            entry: "Smith (1999a). Bargaining.".into(),
            surname: "Smith".into(),
            year: "1999a".into(),
            title: "Bargaining".into(),
            parsed: true,
            ..Entry::default()
        };
        assert_eq!(discovered_citation_lines(source, std::slice::from_ref(&entry)), vec![4]);
        let same_year = Entry {
            entry: "Smith (1999a). Prices.".into(),
            title: "Prices".into(),
            ..entry.clone()
        };
        let ambiguous_source = format!("{source}{}\n", same_year.entry);
        assert_eq!(discovered_citation_lines(&ambiguous_source, &[entry, same_year]), vec![4, 2, 8]);
    }

    #[test]
    fn discovery_suppresses_surname_only_hits_only_when_strong_matches_are_unambiguous() {
        let entry = Entry {
            authors: "Smith, J.".into(),
            surname: "Smith".into(),
            year: "1999".into(),
            title: "Bargaining over Contracts".into(),
            entry: "Smith, J. (1999). Bargaining over Contracts.".into(),
            parsed: true,
            ..Entry::default()
        };
        let source = |evidence: &str, entries: &[Entry]| {
            let references = entries.iter().map(|entry| entry.entry.as_str()).collect::<Vec<_>>().join("\n");
            format!("# Evidence\n{evidence}\n# References\n{references}\n")
        };
        let unique = std::slice::from_ref(&entry);
        let weak = "The author follows Smith's argument.\nThe next paragraph also discusses Smith.";
        assert_eq!(discovered_citation_lines(&source(weak, unique), unique), vec![2, 3]);

        let mixed = format!("Smith's argument is discussed.\nSmith (1999) explains bargaining.\n{weak}");
        let other = Entry {
            authors: "Smith, A.".into(),
            title: "Wages and Prices".into(),
            entry: "Smith, A. (1999). Wages and Prices.".into(),
            ..entry.clone()
        };
        let ambiguous = [entry.clone(), other.clone()];
        assert_eq!(discovered_citation_lines(&source(&mixed, &ambiguous), &ambiguous), vec![3, 2, 4, 5]);

        let many_weak = "The author compares another argument by Smith.\n".repeat(MAX_CANDIDATES);
        let unambiguous = source(
            &format!("Smith's argument is discussed.\nSmith (1999) explains bargaining.\nSmith (1999) is cited again.\n{many_weak}"),
            unique,
        );
        assert_eq!(discovered_citation_lines(&unambiguous, unique), vec![3, 4]);

        let yearless = Entry { entry: "Smith, J. Bargaining over Contracts.".into(), year: String::new(), ..entry };
        let unique = std::slice::from_ref(&yearless);
        let mixed = "Smith's argument is discussed.\nSmith's book on bargaining explains why.";
        assert_eq!(discovered_citation_lines(&source(mixed, unique), unique), vec![3]);
        let ambiguous = [yearless, other];
        assert_eq!(discovered_citation_lines(&source(mixed, &ambiguous), &ambiguous), vec![3, 2]);
    }

    #[test]
    fn discovery_rejects_false_positives_from_empty_and_malformed_surnames() {
        let source = "# Evidence\nA survey in 1999 notes ... several limitations.\nA second survey in 1999 has another result.\n";
        for surname in ["", "..."] {
            let entry = Entry {
                entry: "An unattributed paper (1999). Bargaining.".into(),
                surname: surname.into(),
                year: "1999".into(),
                title: "Bargaining".into(),
                parsed: true,
                ..Entry::default()
            };
            assert!(discovered_citation_lines(source, &[entry]).is_empty(), "surname {surname:?}");
        }
    }

    #[test]
    fn discovery_keeps_near_year_and_sibling_suffix_mentions_as_weak_evidence() {
        for (expected, observed) in [("1991", "1992"), ("2014a", "2014b")] {
            let entry = Entry {
                entry: format!("Smith ({expected}). Bargaining."),
                surname: "Smith".into(),
                year: expected.into(),
                title: "Bargaining".into(),
                parsed: true,
                ..Entry::default()
            };
            let mention = format!("Smith ({observed}) reports different estimates.");
            let source = format!(
                "# Results\n{mention}\nGoldsmith ({observed}) uses different data.\n# References\n{}\n",
                entry.entry,
            );
            assert!(!cites_year(&mention, expected), "a year disagreement is not exact");
            let hits = discovered_citations(&source, std::slice::from_ref(&entry));
            assert_eq!(hits.len(), 1, "expected a diagnostic for {expected} vs {observed}: {hits:?}");
            assert_eq!(hits[0]["line"], 2);
            assert_eq!(hits[0]["text"].as_str(), Some(mention.as_str()));
            assert!(matches!(hits[0]["match"].as_str(), Some("surname" | "weak" | "year_mismatch")),
                "the near match must carry an explicit weak tier: {hits:?}");
        }
    }

    #[test]
    fn discovery_keeps_multi_author_sibling_year_citations_as_weak_evidence() {
        let entry = Entry {
            entry: "Broda & Parker (2014a). The first study.".into(),
            authors: "Broda & Parker".into(),
            surname: "Broda".into(),
            year: "2014a".into(),
            title: "The first study".into(),
            parsed: true,
            ..Entry::default()
        };
        let mentions = [
            "Broda and Parker (2014b) report a separate result.",
            "Broda & Parker (2014b) compare estimates.",
            "参见 Broda与帕克（2014b）。",
            "参见 Broda和帕克（2014b）。",
            "Broda, Lewis, and Parker (2014b) use different data.",
        ];
        let source = format!(
            "# Results\n{}\nBroda and Parker discussed other data in (2014b).\n# References\n{}\n",
            mentions.join("\n"), entry.entry,
        );
        let hits = discovered_citations(&source, std::slice::from_ref(&entry));
        assert_eq!(hits.len(), mentions.len(), "{hits:?}");
        for (index, (hit, mention)) in hits.iter().zip(mentions).enumerate() {
            assert_eq!(hit["line"].as_u64(), Some(index as u64 + 2));
            assert_eq!(hit["text"].as_str(), Some(mention));
            assert_eq!(hit["match"], "year_mismatch");
            assert_eq!(hit["observed_year"], "2014b");
        }
    }

    #[test]
    fn a_year_is_cited_only_with_its_own_letter() {
        assert!(cites_year("Acemoglu (2003a) shows", "2003a"));
        assert!(!cites_year("Acemoglu (2003b) shows", "2003a"));
        assert!(cites_year("Deming（2017）", "2017"));
        assert!(!cites_year("in 2017a", "2017"));
        assert!(!cites_year("page 12017", "2017"));
    }

    #[test]
    fn the_first_author_and_the_surname_come_from_the_author_string() {
        assert_eq!(surname_of("ACEMOGLU, D., AND F. ZILIBOTTI"), "Acemoglu");
        assert_eq!(surname_of("Benmelech, E. and Frydman, C."), "Benmelech");
        assert_eq!(surname_of("Economist"), "Economist");
        assert_eq!(fold("Ab Iorwerth"), "abiorwerth");
    }

    #[test]
    fn a_reference_list_runs_on_through_its_own_subheadings_and_stops_at_the_index() {
        // hoyland2015path and donner1981conquests: a book's bibliography is split by subheadings at the
        // list's own level, and the bilingual source writes each heading twice. The plan stopped at the
        // first subheading, so Hoyland's list had no row and Donner's lost most of its rows.
        let text = "# 正文\n\n正文。\n\n# SELECT BIBLIOGRAPHY\n\n# 参考文献选目\n\n# General Studies\n\n# 一般研究\n\nDonner, F. The Early Islamic Conquests (Princeton, 1980).\\\nKaegi, W. Byzantium and the Early Islamic Conquests (Cambridge, 1992).\\\n\n# Regional Studies\n\n# 区域研究\n\n## Egypt\n\n## 埃及\n\nBell, H. Egypt from Alexander the Great (Oxford, 1948).\n\n# INDEX\n\n# 索引\n\nAbbasids, 12, 45\n\nYarmuk, 45, 66, 95\n\nZiyad, 112\n";
        let marked: Vec<String> = reference_lines(text, "")
            .into_iter()
            .filter(|(_, line, inside)| *inside && !line.trim().is_empty())
            .map(|(_, line, _)| line)
            .collect();
        assert_eq!(marked.len(), 3, "{marked:?}");
        assert!(marked.iter().all(|line| line.contains('(') && !line.contains("Yarmuk")), "{marked:?}");
    }

    /// The reference lines of every source named in `ZT_CITED_SOURCES` (one `key<TAB>path<TAB>heading` a line),
    /// written to `ZT_CITED_OUT`, so two builds can be compared:
    /// `cargo test -- --ignored reference_lines_of_the_live_books`.
    #[test]
    #[ignore]
    fn reference_lines_of_the_live_books() {
        let list = std::fs::read_to_string(std::env::var("ZT_CITED_SOURCES").expect("ZT_CITED_SOURCES")).unwrap();
        let mut out = Vec::new();
        for row in list.lines().filter(|l| !l.trim().is_empty()) {
            let cols: Vec<&str> = row.split('\t').collect();
            let raw = std::fs::read_to_string(cols[1]).unwrap();
            let marked: Vec<String> = reference_lines(&raw, cols.get(2).copied().unwrap_or(""))
                .into_iter()
                .filter(|(_, line, inside)| *inside && !line.trim().is_empty())
                .map(|(n, _, _)| n.to_string())
                .collect();
            out.push(format!("{}\t{}\t{}", cols[0], marked.len(), marked.join(",")));
        }
        std::fs::write(std::env::var("ZT_CITED_OUT").expect("ZT_CITED_OUT"), out.join("\n")).unwrap();
    }

    #[test]
    fn a_chapter_bibliography_ends_where_the_next_chapter_opens_with_translated_notes() {
        // ugolini2017evolution and kennedy2025land (2026-11-19): each chapter ends on its own bibliography, and
        // the next chapter opens with a bare number heading and sections whose short-cite endnotes all carry
        // years. The empty number section and the year-dense notes kept the list open, so the plan read the
        // chapter's prose and notes; three parts of Ugolini had no passing answer and the list was refused.
        let text = "# 正文\n\n正文。\n\n# Bibliography\n\n# 参考文献\n\nBryant, J. (1980). A Model of Reserves, Bank Runs, and Deposit Insurance. Journal of Banking and Finance 4, 335–344.\n\nDiamond, D. W., and P. H. Dybvig (1983). Bank Runs, Deposit Insurance, and Liquidity. Journal of Political Economy 91, 401–419.\n\n# 3\n\n# Lending of Last Resort and Supervision\n\n# 最后贷款与监管\n\nBanks are special because their liabilities are used as means of payment.\n\n银行之所以特殊，是因为其负债被用作支付手段。\n\n$^{10}$ Bryant (1980); Diamond and Dybvig (1983).\n$^{11}$ Goodfriend (1991, pp. 11–12).\n$^{12}$ Kahn and Roberds (2002).\n\n$^{10}$ Bryant (1980)；Diamond and Dybvig (1983)。\n$^{11}$ Goodfriend (1991, pp. 11–12)。\n$^{12}$ Kahn and Roberds (2002)。\n\n# 3.1.1 The Problem\n\n# 3.1.1 问题\n\n$^{13}$ De Young and Rice (2004).\n\n$^{13}$ De Young and Rice (2004)。\n";
        let marked: Vec<String> = reference_lines(text, "")
            .into_iter()
            .filter(|(_, line, inside)| *inside && !line.trim().is_empty())
            .map(|(_, line, _)| line)
            .collect();
        assert_eq!(marked.len(), 2, "{marked:?}");
        assert!(marked.iter().all(|line| line.contains("Journal")), "{marked:?}");
    }

    #[test]
    fn an_endnotes_heading_runs_on_through_every_chapter_of_the_notes_to_the_index() {
        // sylla2018hamilton (2026-11-17): the book has no bibliography; its works are cited in endnotes
        // grouped under one subheading per chapter at the level of "Notes". A chapter whose notes quote a
        // document ("Section 8": the Constitution) carries few years, and the plan stopped there (7 rows).
        let text = "# Conclusion\n\nText.\n\n# Notes\n\n# 注释\n\n# Introduction: Hamilton and the Revolution\n\n# 导论\n\n1. See Peter Lindert, Unequal Gains (Princeton, 2016).\n\n1. 参见 Lindert。\n\n# Section 8\n\n# 第八款\n\n1: The Congress shall have Power To lay and collect Taxes.\n\n2: To borrow Money on the credit of the United States.\n\n3: To regulate Commerce with foreign Nations.\n\n# 15. To William Seton (February 10 and March 22, 1792)\n\n# 15. 致 William Seton\n\n1. Richard Sylla, Alexander Hamilton (New York, 2016).\n\n# Index\n\n# 索引\n\nAbbasids, 12, 45\n";
        let marked: Vec<String> = reference_lines(text, "Notes")
            .into_iter()
            .filter(|(_, line, inside)| *inside && !line.trim().is_empty())
            .map(|(_, line, _)| line)
            .collect();
        assert!(marked.iter().any(|l| l.contains("Sylla")), "{marked:?}");
        assert!(!marked.iter().any(|l| l.contains("Abbasids") || l.contains("Text.")), "{marked:?}");
        // without the operator's heading a book's notes are no reference list
        assert!(reference_lines(text, "").iter().all(|(_, _, inside)| !inside));
    }

    #[test]
    fn an_author_heading_inside_the_list_reaches_the_reader() {
        // hickey2012wine (2026-11-11): an author-date list writes each author on a line of its own and the
        // works under it by year. The OCR made some author lines headings ("# Mazza, Roberta"), the material
        // left every heading out, and the reader gave 125 of 281 works no author.
        let text = "# Literature Cited\n\n# 引用文献\n\nMayerson, Philip\n\n2006 Mega kankellon and metron. BASP 43:107–11.\n\n# Mazza, Roberta\n\n1995 Ricerche sul pagarca nell'Egitto tardoantico e bizantino. Aegyptus 75:169–242.\n\n2001 L'archivio degli Apioni. Bari: Edipuglia.\n\n# McCabe, Anne E.\n\n2007 A Byzantine encyclopaedia of horse medicine. Oxford: Oxford University Press.\n\n# Index Locorum\n\n# 引文索引\n\nP.Oxy. 1.133, 45\n";
        let texts: Vec<String> = material(text, "Literature Cited").into_iter().map(|m| m.text).collect();
        assert!(texts.contains(&"Mazza, Roberta".to_string()), "{texts:?}");
        assert!(texts.contains(&"McCabe, Anne E.".to_string()), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("Literature Cited") || t.contains("Index") || t.contains("P.Oxy")), "{texts:?}");
        assert_eq!(texts.len(), 7, "{texts:?}");
    }
}
