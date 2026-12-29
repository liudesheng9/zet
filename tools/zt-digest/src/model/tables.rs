//! `tables.json` of an empirical model (docs/empirical-models-proposal.md §8.2 step 1): the
//! source's tables, read by script from the section files of the model's group, so every number
//! of an estimate comes from its cell and never from a writer's copy.
//!
//! A table is an HTML `<table>` (MinerU writes one line per table) or a Markdown pipe table.
//! Its caption is the nearest `表 n` / `Table n` line above it. Its notes are a bounded region
//! below the table, including paragraphs between recognized notes. Each row keeps its label and cells.
//!
//! `cell` resolves an estimate's `{table, row, col}`: the value, its stars, its standard error
//! or other uncertainty (in the same cell or in the row below), the significance
//! level the notes give the stars, and the sample size of the same column. `numbers` reads the
//! numbers of a text the way the evidence check compares them.

use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

// A caption: 表 2, Table 3.1, A1, or a Roman numeral (表 VI, autor2004will).
static CAPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:\*\*)?(表|Table|TABLE)\s*([A-Za-z]?\d+(?:[.\-]\d+)*[A-Za-z]?|[IVXLC]+\b)").unwrap()
});
static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:表注|注|附注|说明|资料来源|数据来源|来源|Notes?|Source)\s*[：:.]|[（(]?括号(?:内|中)|被解释变量|因变量|标准误|稳健标准误|置信区间|(?:robust\s+|clustered\s+)?standard\s+errors?\b|[tz][ -]stat(?:istic)?s?\b|[tz]\s*(?:统计量|值)|confidence intervals?\b|(?:the\s+)?dependent variable\b|p\s*[<＜≤])").unwrap()
});
static ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<tr[^>]*>(.*?)</tr>").unwrap());
static CELL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<t([dh])([^>]*)>(.*?)</t[dh]>"#).unwrap());
static COLSPAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)colspan\s*=\s*"?(\d+)"#).unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
const NUMBER_MAGNITUDE: &str =
    r"(?:(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?|\.\d+)(?:[eE][+\-−–]?\d+)?";
static PAREN_NUMBER: LazyLock<String> = LazyLock::new(|| format!(r"[-−–]?\s*{NUMBER_MAGNITUDE}"));
static INTERVAL_PAIR: LazyLock<String> = LazyLock::new(|| {
    format!(r"{}\s*(?:[,，;；–]|(?i:\bto\b))\s*{}", *PAREN_NUMBER, *PAREN_NUMBER)
});
static INTERVAL_BOUNDS: LazyLock<Regex> = LazyLock::new(|| {
    let number = &*PAREN_NUMBER;
    Regex::new(&format!(r"^\s*({number})\s*(?:[,，;；–]|(?i:\bto\b))\s*({number})\s*$")).unwrap()
});
static VALUE: LazyLock<Regex> = LazyLock::new(|| {
    let uncertainty = format!(r"(?:{}|{})", *INTERVAL_PAIR, *PAREN_NUMBER);
    Regex::new(&format!(
        r"^\s*({})\s*(%?)\s*(?:\\?[*†‡](?:\\?[*†‡])*)?\s*(\[\s*{uncertainty}\s*\]|\(\s*{uncertainty}\s*\))?\s*(?:\\?[*†‡](?:\\?[*†‡])*)?\s*$",
        *PAREN_NUMBER,
    )).unwrap()
});
static PAREN_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    let number = &*PAREN_NUMBER;
    Regex::new(&format!(r"^(?:\[\s*({number})\s*\]|\(\s*({number})\s*\))$")).unwrap()
});
static LEGEND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\*+|[†‡])\s*(?:表示|代表|denotes|:|：)?\s*(?:在)?\s*(?:p\s*([<＜≤])\s*(\d*\.?\d+)|(\d*\.?\d+)\s*(%?))").unwrap()
});
static T_STAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"t\s*(统计量|值|比率)|\bt[- ]?(?:stat|ratio)\b|\bt[- ]statistics?\b|\bt[- ]stats\b").unwrap());
static Z_STAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"z\s*(统计量|值)|\bz[- ]?(?:stat|stats|statistic|statistics)\b").unwrap());
static CONFIDENCE_INTERVAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"置信区间|\bconfidence intervals?\b").unwrap());
static STANDARD_ERROR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"标准误|\bstandard errors?\b|\bstd\.?\s*err\b|\bs\.?e\.?\b").unwrap());
static UNCERTAINTY_CLAUSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[。，；;\r\n]|\.\s+|(?:,\s*|\s+)(?:and|while|whereas)\s+").unwrap()
});
static PARENTHESES_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:parenthes(?:is|es)|round brackets)\b|(?:^|[^方中大花])括号").unwrap()
});
static BRACKETS_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bbrackets?\b|[方中]括号").unwrap()
});
static BARE_SE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^\s*[\(\[]?\s*([-−–]?\s*{NUMBER_MAGNITUDE})\s*[\)\]]?\s*$")).unwrap()
});
static SE_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:bootstrap(?:ped)?|robust|clustered|asymptotic)\s+)?(?:standard\s+errors?|std\.?\s*err\.?s?|s\.?e\.?s?|标准误|自助法标准误|稳健标准误|t[- ]?stat(?:istic)?s?|t\s*统计量|z[- ]?stat(?:istic)?s?|z\s*统计量)(?:\s*[\(（][^\)）]*[\)）])?\s*$").unwrap()
});
// Scan the entire digit run before deciding whether its commas group thousands.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[-−–]?(?:\d+(?:,\d+)*(?:\.\d+)?|\.\d+)(?:[eE][+\-−–]?\d+)?").unwrap()
});
static GROUPED_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^[-−–]?{NUMBER_MAGNITUDE}$")).unwrap()
});
// MinerU OCR sometimes inserts ASCII spaces inside decimal literals in LaTeX math (e.g. `- 0. 5 6`, `0. 0 2 5`).
static MATH_SPACED_DECIMAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([-−–][ ]*)?(\d+(?:[ ]+\d+)*)?[ ]*\.[ ]*(\d(?:[ ]+\d)*)(?:[eE][+\-−–]?\d+)?").unwrap()
});
static OBSERVATIONS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(observations|obs\.?|n|no\. of obs|number of observations|样本量|观测值|观测数|观测值数|样本数)\s*$").unwrap()
});

fn decode(text: &str) -> String {
    let plain = TAG.replace_all(text, " ");
    plain
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One table's rows from its HTML: each `<td>`/`<th>` text, a `colspan` cell followed by empty
/// cells so the columns stay aligned.
fn html_rows(html: &str) -> Vec<Vec<String>> {
    ROW.captures_iter(html)
        .map(|row| {
            let mut cells = Vec::new();
            for cell in CELL.captures_iter(&row[1]) {
                cells.push(decode(&cell[3]));
                let span = COLSPAN.captures(&cell[2]).and_then(|c| c[1].parse::<usize>().ok()).unwrap_or(1);
                for _ in 1..span.min(64) {
                    cells.push(String::new());
                }
            }
            cells
        })
        .collect()
}

fn pipe_rows(lines: &[&str]) -> Vec<Vec<String>> {
    lines
        .iter()
        .map(|line| line.trim().trim_start_matches('|').trim_end_matches('|'))
        .filter(|line| !line.chars().all(|c| matches!(c, '-' | ':' | '|' | ' ')))
        .map(|line| line.split('|').map(|cell| decode(cell.trim())).collect())
        .collect()
}

/// A short form of a label or a column head for matching: no spaces, no brackets, lower case.
fn norm(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && !"()（）[]【】".contains(*c))
        .collect::<String>()
        .to_lowercase()
}

/// Expands scientific notation (`-3.4e-3`, `0.19e-3`) to exact plain decimal strings without
/// floating-point drift for moderate exponents (`|exp| <= 9`), and leaves ordinary numbers intact.
pub(crate) fn expand_sci(raw: &str) -> String {
    let cleaned = raw.replace(' ', "").replace(['−', '–'], "-");
    let Some((mantissa, exp_raw)) = cleaned.split_once(['e', 'E']) else {
        return cleaned;
    };
    let Ok(exp) = exp_raw.parse::<i32>() else {
        return cleaned;
    };
    if exp.abs() > 9 {
        return format!("{mantissa}e{exp}");
    }
    let mut m = mantissa.replace(',', "");
    let negative = m.starts_with('-');
    if negative {
        m.remove(0);
    } else if m.starts_with('+') {
        m.remove(0);
    }
    let (int_part, frac_part) = match m.split_once('.') {
        Some((i, f)) => (i, f),
        None => (m.as_str(), ""),
    };
    let digits = format!("{int_part}{frac_part}");
    if digits.is_empty() || digits.chars().all(|c| c == '0') {
        return "0".to_string();
    }
    let new_pos = int_part.len() as i32 + exp;
    let body = if new_pos <= 0 {
        let zeros = "0".repeat((-new_pos) as usize);
        let frac = format!("{zeros}{digits}");
        let frac = frac.trim_end_matches('0');
        if frac.is_empty() { "0".to_string() } else { format!("0.{frac}") }
    } else if (new_pos as usize) >= digits.len() {
        let trailing = "0".repeat(new_pos as usize - digits.len());
        let whole = format!("{digits}{trailing}");
        let whole = whole.trim_start_matches('0');
        if whole.is_empty() { "0".to_string() } else { whole.to_string() }
    } else {
        let split = new_pos as usize;
        let whole = digits[..split].trim_start_matches('0');
        let whole = if whole.is_empty() { "0" } else { whole };
        let frac = digits[split..].trim_end_matches('0');
        if frac.is_empty() { whole.to_string() } else { format!("{whole}.{frac}") }
    };
    if negative && body != "0" { format!("-{body}") } else { body }
}

/// The canonical form of one number: no thousands separators, an ASCII minus, scientific notation
/// expanded, no leading zero before the decimal point (`0.014` and `.014`, `-3.4e-3` and `-.0034` match).
pub(crate) fn canonical(number: &str) -> String {
    let mut text = expand_sci(number).replace(',', "");
    let negative = text.starts_with('-');
    if negative {
        text.remove(0);
    }
    let trimmed = text.trim_start_matches('0');
    let body = if trimmed.is_empty() || trimmed.starts_with('.') {
        if trimmed.is_empty() { "0".to_string() } else { trimmed.to_string() }
    } else {
        trimmed.to_string()
    };
    let body = if body.contains('.') { body.trim_end_matches('0').trim_end_matches('.').to_string() } else { body };
    let body = if body.is_empty() { "0".to_string() } else { body };
    if negative && body != "0" { format!("-{body}") } else { body }
}

/// The numbers of a text, in canonical form.
pub(crate) fn numbers(text: &str) -> Vec<String> {
    let is_year = |number: &str| number.len() == 4 && number.bytes().all(|byte| byte.is_ascii_digit());
    let math_spans = zt_check::text::math_ranges(text);
    let mut math = math_spans.iter().peekable();
    let mut previous_year_end = None;
    let mut numbers = Vec::new();
    for number in NUMBER.find_iter(text) {
        while math.peek().is_some_and(|range| range.end <= number.start()) {
            math.next();
        }
        let in_math = math.peek().is_some_and(|range| range.contains(&number.start()));
        let raw = number.as_str();
        let mut push_token = |tok: &str, tok_start: usize, tok_end: usize| {
            // Only adjacent four-digit prose years turn a sign into a range separator.
            let value = if !in_math
                && previous_year_end == Some(tok_start)
                && let Some(year) = tok.strip_prefix(['-', '–']).filter(|year| is_year(year))
            {
                year
            } else {
                tok
            };
            previous_year_end = (!in_math && is_year(tok)).then_some(tok_end);
            numbers.push(canonical(value));
        };

        if raw.contains(',') && !GROUPED_NUMBER.is_match(raw) {
            let mut tok_start = number.start();
            for tok in raw.split(',') {
                let tok_end = tok_start + tok.len();
                push_token(tok, tok_start, tok_end);
                tok_start = tok_end + 1;
            }
        } else {
            push_token(raw, number.start(), number.end());
        }
    }
    for range in &math_spans {
        let slice = &text[range.clone()];
        for cap in MATH_SPACED_DECIMAL.captures_iter(slice) {
            let m = cap.get(0).unwrap();
            let raw = m.as_str();
            if !raw.contains(' ') {
                continue;
            }
            if cap.get(1).is_none()
                && cap.get(2).is_none()
                && slice.as_bytes().get(m.start().wrapping_sub(1)).is_some_and(u8::is_ascii_alphabetic)
            {
                continue;
            }
            let compact: String = raw.chars().filter(|c| *c != ' ').collect();
            let value = canonical(&compact);
            if !numbers.contains(&value) {
                numbers.push(value);
            }
        }
    }
    numbers
}

fn note_region(lines: &[&str], start: usize) -> (String, Option<usize>, Option<usize>) {
    let mut first = None;
    let mut last = None;
    let candidates = lines.iter().copied().enumerate().skip(start)
        .map(|(i, line)| (i, line.trim()))
        .take_while(|(_, line)| {
            !line.starts_with(['#', '|']) && !line.contains("<table") && !CAPTION.is_match(line)
        })
        .filter(|(_, line)| !line.is_empty())
        .take(12);
    for (i, line) in candidates {
        let plain = plain_note(line);
        if NOTE.is_match(&plain) || legend_levels(&plain).next().is_some() {
            first.get_or_insert(i);
            last = Some(i);
        } else if i.checked_sub(1).is_some_and(|previous| last == Some(previous)) {
            // Keep wrapped lines in the same note paragraph. Blank lines alone do not
            // make the following prose a note unless a later note bounds the region.
            last = Some(i);
        }
    }
    match (first, last) {
        (Some(first), Some(last)) => (
            lines[first..=last].iter().map(|line| line.trim()).collect::<Vec<_>>().join("\n"),
            Some(first + 1), Some(last + 1),
        ),
        _ => (String::new(), None, None),
    }
}

/// Every table in one section file. `file` is how a source reference names it (`sections/s12.md`).
pub(crate) fn extract(text: &str, file: &str) -> Vec<Value> {
    let lines = text.lines().collect::<Vec<_>>();
    let mut tables = Vec::new();
    let mut i = 0;
    let mut untitled = 0;
    while i < lines.len() {
        let line = lines[i];
        let (rows, end) = if line.contains("<table") {
            // A table may span lines; it ends on the line that closes it.
            let mut end = i;
            let mut html = String::new();
            while end < lines.len() {
                html.push_str(lines[end]);
                html.push('\n');
                if lines[end].contains("</table>") {
                    break;
                }
                end += 1;
            }
            (html_rows(&html), end)
        } else if line.trim_start().starts_with('|') {
            let mut end = i;
            while end + 1 < lines.len() && lines[end + 1].trim_start().starts_with('|') {
                end += 1;
            }
            if end == i {
                i += 1;
                continue;
            }
            (pipe_rows(&lines[i..=end]), end)
        } else {
            i += 1;
            continue;
        };
        // The caption: the nearest 表 n line within four lines above.
        let caption = (i.saturating_sub(4)..i)
            .rev()
            .map(|k| lines[k])
            .find(|text| CAPTION.is_match(text))
            .unwrap_or("");
        let label = match CAPTION.captures(caption) {
            Some(c) => format!("表 {}", &c[2]),
            None => {
                untitled += 1;
                let stem = file.rsplit(['/', '\\']).next().unwrap_or(file).trim_end_matches(".md");
                format!("未命名表 {stem}-{untitled}")
            }
        };
        let (notes, notes_line, notes_end_line) = note_region(&lines, end + 1);
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        // The head row: the first row that fills the width and holds no estimate.
        let head = rows.iter().position(|row| {
            row.len() == width && row.iter().skip(1).filter(|c| !c.is_empty()).count() >= 1 && !row.iter().skip(1).any(|c| VALUE.is_match(c) && c.contains('*'))
        });
        let header = head.map(|k| rows[k].clone()).unwrap_or_default();
        // Rows above the head are the table's titles (the dependent variable, a panel name).
        let titles = head
            .map(|h| rows[..h].iter().map(|row| row.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).collect::<Vec<_>>())
            .unwrap_or_default();
        let body = rows
            .iter()
            .enumerate()
            .filter(|(k, _)| Some(*k) != head && head.is_none_or(|h| *k > h))
            .map(|(_, row)| json!({ "label": row.first().cloned().unwrap_or_default(), "cells": row.iter().skip(1).cloned().collect::<Vec<_>>() }))
            .collect::<Vec<_>>();
        tables.push(json!({
            "label": label,
            "caption": caption.trim(),
            "file": file,
            "line": i + 1,
            "notes": notes,
            "notes_line": notes_line,
            "notes_end_line": notes_end_line,
            "titles": titles,
            "header": header.iter().skip(1).cloned().collect::<Vec<_>>(),
            "rows": body,
        }));
        i = end + 1;
    }
    tables
}

/// The table a plan names (`表 2`, `Table 2`, `2`).
pub(crate) fn find<'a>(tables: &'a Value, label: &str) -> Option<&'a Value> {
    let wanted = norm(label).trim_start_matches("表").trim_start_matches("table").to_string();
    tables["tables"].as_array()?.iter().find(|table| {
        let have = norm(table["label"].as_str().unwrap_or_default());
        have.trim_start_matches("表") == wanted || have == norm(label)
    })
}

/// The index of a column in a table's data cells: a head that matches (`1` matches `(1)`), or a
/// 1-based position.
fn column(table: &Value, col: &str) -> Option<usize> {
    let wanted = norm(col);
    let header = table["header"].as_array()?;
    if let Some(k) = header.iter().position(|h| norm(h.as_str().unwrap_or_default()) == wanted) {
        return Some(k);
    }
    let n = wanted.trim_start_matches("第").trim_end_matches("列").parse::<usize>().ok()?;
    let width = table["rows"].as_array()?.iter().map(|r| r["cells"].as_array().map_or(0, Vec::len)).max().unwrap_or(0);
    (n >= 1 && n <= width.max(header.len())).then(|| n - 1)
}

fn row_index(table: &Value, row: &str) -> Option<usize> {
    let rows = table["rows"].as_array()?;
    let wanted = norm(row);
    rows.iter()
        .position(|r| norm(r["label"].as_str().unwrap_or_default()) == wanted)
        .or_else(|| {
            rows.iter().position(|r| {
                let have = norm(r["label"].as_str().unwrap_or_default());
                !have.is_empty() && (have.contains(&wanted) || wanted.contains(&have))
            })
        })
}

fn stars_in(text: &str) -> usize {
    text.matches('*').count()
}

fn plain_note(notes: &str) -> String {
    notes.replace(r"\ddagger", "‡").replace(r"\dagger", "†")
        .replace("^{", "").replace(['$', '}', '\\'], "")
}

fn legend_levels(notes: &str) -> impl Iterator<Item = (&str, String)> {
    LEGEND.captures_iter(notes).filter_map(|c| {
        let mark = c.get(1)?.as_str();
        let level = if let Some(op) = c.get(2) {
            format!("p {} {}", if op.as_str() == "＜" { "<" } else { op.as_str() }, &c[3])
        } else if &c[5] == "%" {
            format!("{}% 水平", &c[4])
        } else if matches!(mark, "†" | "‡") {
            format!("p < {}", &c[4])
        } else {
            return None;
        };
        Some((mark, level))
    })
}

/// Use the table's stated mapping, including conventions where more stars mean a lower level.
fn significance(notes: &str, stars: usize, mark: &str) -> Option<String> {
    let plain = plain_note(notes);
    legend_levels(&plain).find_map(|(symbol, level)| {
        let applies = if stars == 0 { symbol == mark } else { symbol.starts_with('*') && symbol.len() == stars };
        applies.then_some(level)
    })
}

/// Resolve the convention for a scalar using its delimiter. A confidence interval described
/// for a different delimiter does not change the meaning of the scalar.
fn paren_kind(notes: &str, delimiter: char) -> &'static str {
    let lower = plain_note(notes).to_lowercase();
    let mut fallback = "unknown";
    let mut has_convention = false;
    for clause in UNCERTAINTY_CLAUSE.split(&lower) {
        let kind = if T_STAT.is_match(clause) {
            "t"
        } else if Z_STAT.is_match(clause) {
            "z"
        } else if STANDARD_ERROR.is_match(clause) {
            "se"
        } else if CONFIDENCE_INTERVAL.is_match(clause) {
            "ci"
        } else {
            continue;
        };
        has_convention = true;
        let scope = if PARENTHESES_NOTE.is_match(clause) {
            Some('(')
        } else if BRACKETS_NOTE.is_match(clause) {
            Some('[')
        } else {
            None
        };
        if scope == Some(delimiter) {
            return kind;
        }
        if scope.is_none() && kind != "ci" && fallback == "unknown" {
            fallback = kind;
        }
    }
    if !has_convention && legend_levels(&lower).next().is_some() {
        // Preserve the established convention for tables whose only note is a significance legend.
        "se"
    } else {
        fallback
    }
}

enum UncertaintyShape {
    Scalar(char),
    Interval,
}

fn parenthetical(text: &str) -> Option<(String, UncertaintyShape)> {
    let text = text.trim();
    let (open, close) = if text.starts_with('[') { ('[', ']') } else { ('(', ')') };
    let inner = text.strip_prefix(open)?.strip_suffix(close)?;
    if let Some(c) = PAREN_ONLY.captures(text) {
        return Some((expand_sci(c.get(1).or_else(|| c.get(2))?.as_str()), UncertaintyShape::Scalar(open)));
    }
    let c = INTERVAL_BOUNDS.captures(inner)?;
    Some((format!("{open}{}, {}{close}", expand_sci(&c[1]), expand_sci(&c[2])), UncertaintyShape::Interval))
}

/// One cell of an estimate: `{text, value, stars, se, significance, n, table, row, col, file, line}`,
/// or none when the table, the row or the column is not there.
pub(crate) fn cell(tables: &Value, table: &str, row: &str, col: &str) -> Option<Value> {
    let found = find(tables, table)?;
    let r = row_index(found, row)?;
    let c = column(found, col)?;
    let rows = found["rows"].as_array()?;
    let text = rows[r]["cells"].get(c).and_then(Value::as_str).unwrap_or_default().to_string();
    let parsed = VALUE.captures(&text);
    let value = parsed.as_ref().map(|p| format!("{}{}", expand_sci(&p[1]), &p[2]));
    let stars = stars_in(&text);
    let mark: String = text.chars().filter(|ch| matches!(ch, '†' | '‡')).collect();
    let notes = found["notes"].as_str().unwrap_or_default();
    let mut uncertainty = parsed.as_ref().and_then(|p| p.get(3)).and_then(|m| parenthetical(m.as_str()));
    // An unlabeled row below the coefficient can hold either a statistic or an interval.
    if uncertainty.is_none()
        && let Some(next) = rows.get(r + 1)
        && next["label"].as_str().unwrap_or_default().trim().is_empty()
        && let Some(below) = next["cells"].get(c).and_then(Value::as_str)
    {
        uncertainty = parenthetical(below);
    }
    // Prefer the attached uncertainty, then look for a labeled SE/t/z column to the right.
    let (se, paren) = if let Some((value, shape)) = uncertainty {
        let kind = match shape {
            UncertaintyShape::Interval => "ci",
            UncertaintyShape::Scalar(delimiter) => paren_kind(notes, delimiter),
        };
        (Some(value), kind)
    } else if let Some(next_head) = found["header"].get(c + 1).and_then(Value::as_str)
        && SE_HEADER.is_match(next_head)
        && let Some(adj) = rows[r]["cells"].get(c + 1).and_then(Value::as_str)
        && let Some(p) = BARE_SE.captures(adj)
    {
        let kind = paren_kind(next_head, '(');
        (Some(expand_sci(&p[1])), if kind == "unknown" { "se" } else { kind })
    } else {
        (None, paren_kind(notes, '('))
    };
    let paren = if paren == "se" && se.as_deref().is_some_and(|value| canonical(value).starts_with('-')) {
        "unknown"
    } else {
        paren
    };
    // Never silently truncate an unparsed nonempty cell with a substring regex (jones2009burden Table 4:
    // `-3.4e-3(0.19e-3)` fell back to `-3.4` and dropped the standard error).
    let unresolved = parsed.is_none() && !text.trim().is_empty();
    let n = rows
        .iter()
        .find(|row| OBSERVATIONS.is_match(row["label"].as_str().unwrap_or_default()))
        .and_then(|row| row["cells"].get(c).and_then(Value::as_str))
        .filter(|n| !n.trim().is_empty())
        .map(str::to_string);
    let head = found["header"].get(c).and_then(Value::as_str).unwrap_or_default().to_string();
    Some(json!({
        "text": text,
        "value": value,
        "unresolved": unresolved,
        "stars": stars,
        "se": se,
        "paren": paren,
        "mark": mark,
        "significance": significance(notes, stars, &mark),
        "n": n,
        "table": found["label"],
        "row": rows[r]["label"],
        "col": if head.is_empty() { format!("第 {} 列", c + 1) } else { head },
        "file": found["file"],
        "line": found["line"],
    }))
}

/// Every number the model's tables hold, canonical: cells, heads, row labels and notes.
pub(crate) fn table_numbers(tables: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for table in tables["tables"].as_array().into_iter().flatten() {
        let mut text = String::new();
        for field in ["caption", "notes"] {
            text.push_str(table[field].as_str().unwrap_or_default());
            text.push('\n');
        }
        for head in table["header"].as_array().into_iter().flatten() {
            text.push_str(head.as_str().unwrap_or_default());
            text.push('\n');
        }
        for row in table["rows"].as_array().into_iter().flatten() {
            text.push_str(row["label"].as_str().unwrap_or_default());
            text.push('\n');
            for cell in row["cells"].as_array().into_iter().flatten() {
                let cell = cell.as_str().unwrap_or_default();
                text.push_str(cell);
                text.push(' ');
                let interval = VALUE.captures(cell).and_then(|c| c.get(3)).map_or(cell, |matched| matched.as_str());
                if let Some((normalized, UncertaintyShape::Interval)) = parenthetical(interval) {
                    // An en dash between interval bounds is a separator, even though the
                    // general number reader also recognizes it as a unary minus sign.
                    text.push_str(&normalized);
                    text.push(' ');
                }
            }
        }
        out.extend(numbers(&text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_valid_thousands_groups_and_split_comma_lists() {
        assert_eq!(numbers("1,234.50"), ["1234.5"]);
        assert_eq!(numbers("12,345,678"), ["12345678"]);
        assert_eq!(numbers("1,2,3"), ["1", "2", "3"]);
        assert_eq!(numbers("12,34"), ["12", "34"]);
    }

    #[test]
    fn numbers_validate_the_entire_comma_run_before_grouping_thousands() {
        assert_eq!(numbers("1,2345"), ["1", "2345"]);
        assert_eq!(numbers("1,234,56"), ["1", "234", "56"]);
        assert_eq!(numbers("12,3456.5"), ["12", "3456.5"]);
        assert_eq!(numbers("1,234,567.50"), ["1234567.5"]);
        assert_eq!(numbers("1,234e-3"), ["1.234"]);
        assert_eq!(numbers("1,2345e-3"), ["1", "2.345"]);
    }

    #[test]
    fn numbers_read_four_digit_prose_year_ranges_as_two_positive_years() {
        assert_eq!(numbers("1975-1990"), ["1975", "1990"]);
        assert_eq!(numbers("1980–1988"), ["1980", "1988"]);
        assert_eq!(numbers("样本覆盖1975-1990年"), ["1975", "1990"]);
    }

    #[test]
    fn numbers_normalize_prose_year_ranges_on_both_sides_of_commas() {
        assert_eq!(numbers("1975-1990,2000"), ["1975", "1990", "2000"]);
        assert_eq!(numbers("1975,1980-1990"), ["1975", "1980", "1990"]);
        assert_eq!(numbers("1975–1990,1995–2005"), ["1975", "1990", "1995", "2005"]);
    }

    #[test]
    fn numbers_preserve_math_subtraction_signed_values_and_exponents() {
        assert_eq!(numbers("$x=1-0.34$"), ["1", "-.34"]);
        assert_eq!(numbers("0.3−0.6"), [".3", "-.6"]);
        assert_eq!(numbers("1.2e-3"), [".0012"]);
        assert_eq!(numbers("$-1990$"), ["-1990"]);
        assert_eq!(numbers("$-1990,2000$"), ["-1990", "2000"]);
        assert_eq!(numbers("1975-1990 $1975-1990$ $$1980–1988$$"), [
            "1975", "1990", "1975", "-1990", "1980", "-1988",
        ]);
    }

    const HANSEN: &str = "表 2 展示了社交技能与这些代理变量之间的横截面关系。\n\n表 2：社交集群与企业特征\n\n<table><tr><td colspan=\"6\">Dependent Variable: Social Skill Cluster</td></tr><tr><td></td><td>(1)</td><td>(2)</td><td>(3)</td><td>(4)</td><td>(5)</td></tr><tr><td>Log(Employment)</td><td>0.014***(0.003)</td><td>0.012***(0.003)</td><td>0.015***(0.003)</td><td>0.012***(0.003)</td><td>0.012***(0.003)</td></tr><tr><td>MNE</td><td></td><td>0.047***(0.017)</td><td></td><td></td><td></td></tr><tr><td>Diversified</td><td></td><td></td><td>-0.004(0.017)</td><td></td><td></td></tr><tr><td>M&amp;A activity</td><td></td><td></td><td></td><td>0.030*(0.016)</td><td></td></tr><tr><td>Observations</td><td>4,618</td><td>4,618</td><td>4,618</td><td>4,618</td><td>4,618</td></tr></table>\n\n注：\\* p<0.1，\\*\\* p<0.05，\\*\\*\\* p<0.01。所有列均以 OLS 估计。\n\n我们先看第 (1) 列。";

    const EBRILL: &str = "表 4.2 增值税收入的回归\n\n| 变量 | A | B |\n| --- | --- | --- |\n| ln(SR) | 0.70** | 0.62* |\n| | (0.21) | (0.30) |\n| N | 69 | 89 |\n\n注：括号内为 White 稳健标准误。";

    #[test]
    fn an_html_table_reads_its_caption_head_rows_and_notes() {
        let tables = extract(HANSEN, "sections/s12.md");
        assert_eq!(tables.len(), 1);
        let t = &tables[0];
        assert_eq!(t["label"], "表 2");
        assert_eq!(t["line"], 5);
        assert_eq!(t["header"], json!(["(1)", "(2)", "(3)", "(4)", "(5)"]));
        assert_eq!(t["titles"], json!(["Dependent Variable: Social Skill Cluster"]));
        assert_eq!(t["rows"][0]["label"], "Log(Employment)");
        assert!(t["notes"].as_str().unwrap().starts_with("注："));
        assert_eq!(t["rows"].as_array().unwrap().iter().find(|r| r["label"] == "M&A activity").unwrap()["cells"][3], "0.030*(0.016)");
    }

    #[test]
    fn a_cell_gives_its_value_stars_error_significance_and_n() {
        let tables = json!({ "tables": extract(HANSEN, "sections/s12.md") });
        let c = cell(&tables, "表 2", "Log(Employment)", "1").expect("a cell");
        assert_eq!(c["value"], "0.014");
        assert_eq!(c["stars"], 3);
        assert_eq!(c["se"], "0.003");
        assert_eq!(c["significance"], "p < 0.01");
        assert_eq!(c["n"], "4,618");
        assert_eq!(c["col"], "(1)");
        let d = cell(&tables, "Table 2", "diversified", "(3)").expect("a cell");
        assert_eq!(d["value"], "-0.004");
        assert_eq!(d["stars"], 0);
        assert_eq!(d["significance"], Value::Null);
        assert!(cell(&tables, "表 3", "MNE", "2").is_none());
        assert!(cell(&tables, "表 2", "Exports", "2").is_none());
    }

    #[test]
    fn a_pipe_table_takes_its_standard_error_from_the_row_below() {
        let tables = json!({ "tables": extract(EBRILL, "sections/s05.md") });
        assert_eq!(tables["tables"][0]["label"], "表 4.2");
        let c = cell(&tables, "表 4.2", "ln(SR)", "A").expect("a cell");
        assert_eq!(c["value"], "0.70");
        assert_eq!(c["se"], "0.21");
        assert_eq!(c["n"], "69");
        let b = cell(&tables, "4.2", "ln(SR)", "2").expect("column by position");
        assert_eq!(b["value"], "0.62");
    }

    /// ebrill2001modern Table 4.2 (pilot 2026-11-09): the parentheses hold t statistics, as the notes say,
    /// and the legend reads 「\* 表示在 5% 水平上显著」.
    #[test]
    fn the_notes_say_what_the_parentheses_hold_and_what_a_star_means() {
        let text = "表 4.2. 增值税收入的建模\n\n| 变量 | A |\n| --- | --- |\n| ln(SR) | 0.70* |\n| | (2.81) |\n| N | 69 |\n\n注：括号内为 t 统计量（由 White 标准误计算得出）；$*$ 表示在 5% 水平上显著，$\\dagger$ 表示在 10% 水平上显著。";
        let tables = json!({ "tables": extract(text, "sections/s18.md") });
        let c = cell(&tables, "表 4.2", "ln(SR)", "A").expect("a cell");
        assert_eq!(c["se"], "2.81");
        assert_eq!(c["paren"], "t");
        assert_eq!(c["significance"], "5% 水平");
        let plain = json!({ "tables": extract(HANSEN, "sections/s12.md") });
        assert_eq!(cell(&plain, "表 2", "MNE", "2").unwrap()["paren"], "se");
    }

    /// ebrill2001modern Table 16.2 (live backfill 2026-11-09): the notes write the t in TeX,
    /// 「括号内为$t$统计量（基于White标准误构造）」, and the cards called the t statistics 标准误.
    #[test]
    fn a_t_written_in_tex_still_names_t_statistics() {
        assert_eq!(paren_kind("注：括号内为$t$统计量（基于White标准误构造）；\\*表示在5%水平上显著。", '('), "t");
        assert_eq!(paren_kind("括号内为 $z$ 值。", '('), "z");
        assert_eq!(paren_kind("括号中的标准误在行业和通勤区层面聚类。", '('), "se");
    }

    /// ebrill2001modern Table 16.2 (live backfill 2026-11-09): a dagger marks 10 % significance,
    /// 「0.096†(1.81)」, and the card lost both the t statistic and the significance.
    #[test]
    fn a_dagger_is_a_significance_mark_like_a_star() {
        let text = "表16.2. 规模、贸易重要性与增值税绩效\n\n<table><tr><td></td><td>A</td><td>B</td></tr><tr><td>1POP</td><td></td><td>0.096†(1.81)</td></tr><tr><td>SI</td><td>0.34*(3.22)</td><td>0.20(1.35)</td></tr><tr><td>N</td><td>89</td><td>90</td></tr></table>\n\n注：括号内为$t$统计量（基于White标准误构造）；\\*表示在5%水平上显著，†表示在10%水平上显著。";
        let tables = json!({ "tables": extract(text, "sections/s66.md") });
        let c = cell(&tables, "表 16.2", "1POP", "B").expect("a cell");
        assert_eq!(c["value"], "0.096");
        assert_eq!(c["se"], "1.81");
        assert_eq!(c["paren"], "t");
        assert_eq!(c["stars"], 0);
        assert_eq!(c["mark"], "†");
        assert_eq!(c["significance"], "10% 水平");
        let star = cell(&tables, "表 16.2", "SI", "A").expect("a cell");
        assert_eq!(star["stars"], 1);
        assert_eq!(star["significance"], "5% 水平");
        let none = cell(&tables, "表 16.2", "SI", "B").expect("a cell");
        assert_eq!(none["se"], "1.35");
        assert!(none["significance"].is_null(), "{none}");
    }

    /// A table without a caption is named by its file, so two files' first untitled tables differ
    /// (hansen2021demand: s07.md and s08.md each began with 未命名表 1).
    #[test]
    fn an_untitled_table_is_named_by_its_file() {
        let text = "正文。\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n";
        assert_eq!(extract(text, "sections/s07.md")[0]["label"], "未命名表 s07-1");
        assert_eq!(extract(text, "sections/s08.md")[0]["label"], "未命名表 s08-1");
    }

    /// autor2004will numbers its tables in Roman numerals (表 I. … 表 VII.); a plan names them so.
    #[test]
    fn a_roman_numeral_caption_names_the_table() {
        let text = "表 VI. 测试对任职期的影响\n\n<table><tr><td></td><td>(1)</td></tr><tr><td>测试</td><td>0.10</td></tr></table>\n\nTable IV: Hiring\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n表注：以下为说明。\n";
        let found = extract(text, "back-matter.zh.md");
        assert_eq!(found[0]["label"], "表 VI");
        assert_eq!(found[1]["label"], "表 IV", "a label is written as 表 whatever the caption's language");
        let tables = json!({ "tables": found });
        assert_eq!(cell(&tables, "表 VI", "测试", "1").expect("a cell")["value"], "0.10");
    }

    /// hansen2021demand Table 5: the notes line is the star legend itself, with no 注 label.
    #[test]
    fn a_star_legend_line_is_the_tables_notes() {
        let text = "表 5：稳健性检验\n\n<table><tr><td>Dependent Variable: Social Cluster</td><td>(1) Baseline</td><td>(2) Probit</td></tr><tr><td>Log(Employment)</td><td>0.014***(0.003)</td><td>0.059***(0.013)</td></tr></table>\n\n\\* p<0.1，\\*\\* p<0.05，\\*\\*\\* p<0.01。除第 (2) 列外，所有列均以 OLS 估计。";
        let tables = json!({ "tables": extract(text, "sections/s15.md") });
        let c = cell(&tables, "表 5", "Log(Employment)", "2").expect("a cell by position");
        assert_eq!(c["value"], "0.059");
        assert_eq!(c["significance"], "p < 0.01");
    }

    #[test]
    fn hausmann_notes_span_the_unlabeled_statistic_iv_description_and_legend() {
        let statistic = "括号内为稳健 $t$ 统计量。";
        let iv = "第 (1) 列以初始产业结构作为出口复杂度的工具变量。";
        let legend = "* 在 5% 水平上显著，** 在 1% 水平上显著。";
        let text = format!(
            "表 8：出口复杂度与增长\n\n| 变量 | (1) |\n| --- | --- |\n| 出口复杂度 | 0.24* |\n| | (2.41) |\n\n{statistic}\n\n{iv}\n\n{legend}\n\n## 稳健性检验\n下一节检验其他规格。"
        );
        let tables = json!({"tables": extract(&text, "sections/s08.md")});
        let table = &tables["tables"][0];
        let c = cell(&tables, "表 8", "出口复杂度", "1").expect("export complexity cell");
        let expected_notes = format!("{statistic} {iv} {legend}");
        assert_eq!(
            (table["notes"].as_str().unwrap().split_whitespace().collect::<Vec<_>>(),
             table["notes_line"].as_u64(), table["notes_end_line"].as_u64(),
             c["paren"].as_str(), c["significance"].as_str()),
            (expected_notes.split_whitespace().collect::<Vec<_>>(),
             Some(8), Some(12), Some("t"), Some("5% 水平")),
        );
    }

    #[test]
    fn rodriguez_notes_preserve_negative_t_and_the_printed_star_mapping() {
        let note = "被解释变量为增长率。括号内为 t 统计量。* 表示在 99% 水平上显著，** 表示在 95% 水平上显著，*** 表示在 90% 水平上显著。";
        let text = format!(
            "表 3：增长回归\n\n| 变量 | (1) | (2) | (3) |\n| --- | --- | --- | --- |\n| 贸易壁垒 | -0.42* | -0.40** | -0.39*** |\n| | (-3.128) | (-2.20) | (-1.70) |\n\n{note}"
        );
        let tables = json!({"tables": extract(&text, "sections/s03.md")});
        let cells = ["1", "2", "3"].map(|col| cell(&tables, "表 3", "贸易壁垒", col).unwrap());
        assert_eq!(tables["tables"][0]["notes"], note);
        assert_eq!(cells[0]["paren"], "t");
        assert_eq!(cells[0]["se"], "-3.128");
        assert_eq!(cells.each_ref().map(|c| c["significance"].as_str()), [
            Some("99% 水平"), Some("95% 水平"), Some("90% 水平"),
        ]);
    }

    #[test]
    fn negative_or_unlabeled_parentheticals_do_not_become_standard_errors() {
        let mut mislabeled = Vec::new();
        for (note, number) in [("", "-3.128"), ("注：括号内为标准误。", "-3.128"), ("", "0.015")] {
            let text = format!(
                "表 2：增长回归\n\n| 变量 | (1) |\n| --- | --- |\n| 贸易壁垒 | -0.42 ({number}) |\n\n{note}"
            );
            let tables = json!({"tables": extract(&text, "sections/s03.md")});
            let c = cell(&tables, "表 2", "贸易壁垒", "1").unwrap();
            assert_eq!(c["unresolved"], false, "{note}: {c}");
            assert_eq!(c["value"], "-0.42", "{note}: {c}");
            if c["paren"] != "unknown" {
                mislabeled.push((note, number, c));
            }
        }
        assert!(mislabeled.is_empty(), "expected unknown uncertainty: {mislabeled:?}");
    }

    #[test]
    fn confidence_intervals_are_distinct_from_bracketed_scalars() {
        let mut mislabeled = Vec::new();
        for (note, bracketed, is_interval) in [
            ("", "[0.03]", false),
            ("", "[0.01, 0.05]", true),
            ("括号内为 95% 置信区间。", "[0.01, 0.05]", true),
        ] {
            let text = format!(
                "表 2：增长回归\n\n| 变量 | (1) |\n| --- | --- |\n| 贸易壁垒 | 0.03 |\n| | {bracketed} |\n\n{note}"
            );
            let tables = json!({"tables": extract(&text, "sections/s03.md")});
            let c = cell(&tables, "表 2", "贸易壁垒", "1").unwrap();
            assert_eq!(c["unresolved"], false, "{note}: {c}");
            if (c["paren"] == "ci") != is_interval {
                mislabeled.push((note, bracketed, c));
            }
        }
        assert!(mislabeled.is_empty(), "incorrect interval classification: {mislabeled:?}");
    }

    #[test]
    fn mixed_table_notes_keep_parenthesized_statistics_separate_from_intervals() {
        let table = "Table 2: Growth regressions\n\n| Variable | (1) | (2) | (3) |\n| --- | --- | --- | --- |\n| Growth | 0.5 (0.1) | 0.03 [0.01, 0.05] | -0.5 |\n| | | | (-0.1) |";
        for (note, statistic, negative) in [
            ("Standard errors in parentheses. Brackets show 95% confidence intervals.", "se", "unknown"),
            ("Brackets show 95% confidence intervals, and t statistics are in parentheses.", "t", "t"),
            ("z-statistics in parentheses; brackets show 95% confidence intervals.", "z", "z"),
            ("Brackets show 95% confidence intervals.", "unknown", "unknown"),
            ("Brackets show 95% confidence intervals. * p < 0.05.", "unknown", "unknown"),
            ("Parentheses show 95% confidence intervals.", "ci", "ci"),
        ] {
            let text = format!("{table}\n\nNotes: {note}");
            let tables = json!({"tables": extract(&text, "sections/s03.md")});
            for (col, kind, uncertainty) in [("1", statistic, "0.1"), ("2", "ci", "[0.01, 0.05]"), ("3", negative, "-0.1")] {
                let c = cell(&tables, "Table 2", "Growth", col).unwrap();
                assert_eq!(c["unresolved"], false, "{note}: {c}");
                assert_eq!(c["se"], uncertainty, "{note}: {c}");
                assert_eq!(c["paren"], kind, "{note}: {c}");
            }
        }
    }

    #[test]
    fn numbers_compare_in_canonical_form() {
        assert_eq!(numbers("值 0.014，N = 4,618，−0.004 与 .50"), [".014", "4618", "-.004", ".5"]);
        assert_eq!(canonical("0.70"), ".7");
        assert_eq!(canonical("-0"), "0");
        assert_eq!(canonical("-3.4e-3"), "-.0034");
        assert_eq!(canonical("0.19e-3"), ".00019");
        assert_eq!(expand_sci("-3.4e-3"), "-0.0034");
        assert_eq!(expand_sci("0.19e-3"), "0.00019");
        assert!(table_numbers(&json!({ "tables": extract(HANSEN, "s") })).contains(&".047".to_string()));
    }

    /// jones2009burden Table 4: `-3.4e-3(0.19e-3)` must parse both scientific-notation value and SE
    /// instead of falling back to `-3.4` with no standard error.
    #[test]
    fn scientific_notation_cells_parse_value_and_se() {
        let text = "表 4\n\n<table><tr><td></td><td>(1)</td><td>(2)</td></tr><tr><td>Application year</td><td>-3.4e-3(0.19e-3)</td><td>-3.2e-3(0.20e-3)</td></tr><tr><td>Observations</td><td>215,855</td><td>215,855</td></tr></table>\n\n注：括号内为标准误。";
        let tables = json!({ "tables": extract(text, "sections/s04.md") });
        let c = cell(&tables, "表 4", "Application year", "(1)").expect("a cell");
        assert_eq!(c["text"], "-3.4e-3(0.19e-3)");
        assert_eq!(c["value"], "-0.0034");
        assert_eq!(c["se"], "0.00019");
        assert_eq!(c["unresolved"], false);
        assert_eq!(c["n"], "215,855");
    }

    /// garciamacia2019destructive Table XVII: separate `Standard Error` column right next to `Coefficient`.
    #[test]
    fn a_separate_se_column_is_attached_to_its_coefficient() {
        let text = "表 XVII\n自助法参数估计结果，2003–2013 年\n\n<table><tr><td></td><td>Coefficient</td><td>Standard Error</td></tr><tr><td>Creative destruction by incumbents $\\delta_{i}$</td><td>0.283</td><td>0.0091</td></tr><tr><td>New varieties by entrants $\\kappa_{e}$</td><td>0.030</td><td>0.0026</td></tr></table>";
        let tables = json!({ "tables": extract(text, "sections/s14.md") });
        let c = cell(&tables, "表 XVII", "Creative destruction", "Coefficient").expect("a cell");
        assert_eq!(c["value"], "0.283");
        assert_eq!(c["se"], "0.0091");
        assert_eq!(c["paren"], "se");
        assert_eq!(c["unresolved"], false);
    }

    /// A nonempty cell that cannot be parsed cleanly must be flagged `unresolved: true` rather than
    /// silently truncated to its first numeric substring.
    #[test]
    fn an_unparsed_nonempty_cell_is_flagged_unresolved() {
        let text = "表 9\n\n<table><tr><td></td><td>(1)</td></tr><tr><td>Rate</td><td>0.12 to 0.34</td></tr></table>";
        let tables = json!({ "tables": extract(text, "sections/s09.md") });
        let c = cell(&tables, "表 9", "Rate", "(1)").expect("a cell");
        assert_eq!(c["text"], "0.12 to 0.34");
        assert_eq!(c["unresolved"], true);
        assert!(c["value"].is_null(), "{c}");
    }

    /// MinerU OCR can emit ASCII spaces inside decimal literals in display math (e.g. acemoglu2002technical).
    #[test]
    fn numbers_collapse_ocr_spaced_decimals_inside_math() {
        let text = "$$\\begin{array}{r l} \\ln \\omega = 0. 0 2 5 \\cdot t & - 0. 5 6 \\cdot \\ln \\left(\\frac {H}{L}\\right), \\\\ (0. 0 1) & (0. 2 0) \\end{array}$$\n$$\\ln \\omega = 0. 0 3 3 \\cdot t \\quad - 0. 7 1 \\cdot \\ln \\left(\\frac {H}{L}\\right) \\tag {0.15}$$";
        let got = numbers(text);
        for expected in [".025", "-.56", ".01", ".2", ".033", "-.71", ".15"] {
            assert!(got.contains(&expected.to_string()), "missing {expected} in {got:?}");
        }
        // `\left. 1` must not fabricate `.1` from a LaTeX delimiter period.
        assert!(!numbers("$\\left. 1 \\right|$").contains(&".1".to_string()));
    }
}
