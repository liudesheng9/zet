//! `tables.json` of an empirical model (docs/empirical-models-proposal.md §8.2 step 1): the
//! source's tables, read by script from the section files of the model's group, so every number
//! of an estimate comes from its cell and never from a writer's copy.
//!
//! Tables come from HTML or Markdown pipe tables. The rectangular grid retains the origin of
//! spanned cells and the surrounding prose supplies the conventions used to interpret values.
//!
//! `cell` resolves an estimate's `{table, row, col}`: the value, its stars, its standard error
//! or other uncertainty (in the same cell or in the row below), the significance
//! level the notes give the stars, and the sample size of the same column. `numbers` reads the
//! numbers of a text the way the evidence check compares them.

use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub(super) const PARSER_VERSION: u64 = 2;

// A caption: 表 2, Table 3.1, A1, or a Roman numeral (表 VI, autor2004will).
static CAPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:\*\*)?(表|Table)\s*([A-Za-z]?\d+(?:[.\-]\d+)*[A-Za-z]?|[A-Z]?[IVXLCDM]+)(?:\b|[：:])").unwrap()
});
static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:表注|注|附注|说明|资料来源|数据来源|来源|Notes?|Source)\s*[：:.]|[（(]?括号(?:内|中)|被解释变量|因变量|标准误|稳健标准误|置信区间|(?:robust\s+|clustered\s+)?standard\s+errors?\b|[tz][ -]stat(?:istic)?s?\b|[tz]\s*(?:统计量|值)|confidence intervals?\b|(?:the\s+)?dependent variable\b|p\s*[<＜≤])").unwrap()
});
static ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<tr\b[^>]*>(.*?)</tr\s*>").unwrap());
static CELL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<t([dh])([^>]*)>(.*?)</t[dh]>"#).unwrap());
static SPAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)(?:^|\s)(rowspan|colspan)\s*=\s*["']?(\d+)"#).unwrap());
static SUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<sup\b[^>]*>\s*([a-z*†‡])\s*</sup\s*>").unwrap());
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
        r"^\s*({})\s*(%?)\s*(?P<before>(?:\\?[*†‡])+|[A-Za-z])?\s*(?P<uncertainty>\[\s*{uncertainty}\s*\]|\(\s*{uncertainty}\s*\))?\s*(?P<after>(?:\\?[*†‡])+|[A-Za-z])?\s*$",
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
static LETTER_LEGEND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[\s,，;；(（])([a-z])(?:[)）])?\s*(?:表示|代表|denotes\b|indicates\b|[:：=]|significan\w*\b)\s*(?:significan\w*\s*|at\s+|在\s*)*(?:the\s+)?(?:p\s*([<＜≤])\s*(\d*\.?\d+)|(\d*\.?\d+)\s*%)").unwrap()
});
static LETTER_LIST_LEGEND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[\s:：])([a-z](?:\s*(?:[,，、]\s*(?:and\s+)?|and\s+|和\s*)[a-z])+?)\s*(?:indicate\b|denote\b|分别(?:表示|代表))\s*(?:significance\s*|at\s+|在\s*)*(?:the\s+)?((?:\d*\.?\d+\s*%\s*(?:[,，、]\s*(?:and\s+)?|and\s+|和\s*)?){2,})\s*(?:(?:significance\s+)?levels?|水平)?(?:[\s,，]*respectively\b|上显著)").unwrap()
});
static LEVEL_PERCENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d*\.?\d+)\s*%").unwrap());
static LETTER_SEPARATOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(?:[,，、]\s*(?:and\s+)?|and\s+|和\s*)\s*").unwrap()
});
static T_STAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"t\s*(统计量|值|比率)|\bt[- ]?(?:stats?|statistics?|ratio|values?)\b").unwrap());
static Z_STAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"z\s*(统计量|值)|\bz[- ]?(?:stats?|statistics?|values?)\b").unwrap());
static CONFIDENCE_INTERVAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"置信区间|\bconfidence intervals?\b").unwrap());
static STANDARD_ERROR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"标准误|\bstandard errors?\b|\bstd\.?\s*err\b|\bs\.?e\.?\b").unwrap());
static P_STAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bp[- ]?values?\b|p\s*值").unwrap());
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
static STAT_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:bootstrap(?:ped)?|robust|clustered|asymptotic)\s+)?(?:standard\s+errors?|std\.?\s*err\.?s?|s\.?e\.?s?|标准误|自助法标准误|稳健标准误|t|z|[tz][- ]?(?:stat(?:istic)?s?|values?)|[tz]\s*(?:统计量|值)|p[- ]?values?|p\s*值|(?:\d+%\s*)?confidence intervals?|(?:\d+%\s*)?置信区间)(?:\s*[\(（][^\)）]*[\)）])?\s*$").unwrap()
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
// MinerU OCR sometimes inserts ASCII spaces inside multi-digit integers in LaTeX math (e.g. `N = 7 2`, `[ 1 8 ]`).
static MATH_SPACED_INT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([-−–][ ]*)?(\d(?:[ ]+\d)+)").unwrap()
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

#[derive(Clone)]
struct GridCell {
    text: String,
    row: usize,
    col: usize,
    heading: bool,
}

type Grid = Vec<Vec<Option<GridCell>>>;

fn html_rows(html: &str) -> Grid {
    let rows: Vec<_> = ROW.captures_iter(html).collect();
    let mut grid = vec![Vec::new(); rows.len()];
    for (row, cells) in rows.iter().enumerate() {
        let mut col = 0usize;
        for cell in CELL.captures_iter(&cells[1]) {
            let (mut height, mut width) = (1, 1);
            for span in SPAN.captures_iter(&cell[2]) {
                let count = span[2].parse::<usize>().unwrap_or(1);
                if span[1].eq_ignore_ascii_case("rowspan") {
                    height = if count == 0 { grid.len() - row } else { count.clamp(1, grid.len() - row) };
                } else {
                    width = count.clamp(1, 1000);
                }
            }
            while grid[row].get(col..col.saturating_add(width).min(grid[row].len()))
                .is_some_and(|cells| cells.iter().any(Option::is_some))
            {
                col += 1;
            }
            let origin = GridCell {
                text: decode(&SUP.replace_all(&cell[3], "$1")),
                row, col, heading: cell[1].eq_ignore_ascii_case("h"),
            };
            for target in &mut grid[row..row + height] {
                if target.len() < col + width {
                    target.resize(col + width, None);
                }
                for slot in &mut target[col..col + width] {
                    *slot = Some(origin.clone());
                }
            }
            col += width;
        }
    }
    grid
}

fn pipe_rows(lines: &[&str]) -> Grid {
    let declared_headers = lines.iter().position(|line| pipe_separator(line)).unwrap_or_default();
    lines
        .iter()
        .filter(|line| !pipe_separator(line))
        .enumerate()
        .map(|(row, line)| zt_check::formal::split_table_cells(line).into_iter().enumerate().map(|(col, cell)| {
            Some(GridCell { text: decode(cell.trim()), row, col, heading: row < declared_headers })
        }).collect())
        .collect()
}

fn pipe_separator(line: &str) -> bool {
    line.trim().chars().all(|c| matches!(c, '-' | ':' | '|' | ' '))
}

fn grid_text(cell: &Option<GridCell>) -> &str {
    cell.as_ref().map_or("", |cell| cell.text.as_str())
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
        for cap in MATH_SPACED_INT.captures_iter(slice) {
            let m = cap.get(0).unwrap();
            let prev = m.start().checked_sub(1).and_then(|i| slice.as_bytes().get(i)).copied();
            let next = slice.as_bytes().get(m.end()).copied();
            if prev.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
                || next.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'.')
            {
                continue;
            }
            let compact: String = m.as_str().chars().filter(|c| *c != ' ').collect();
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
        if is_table_note(line) {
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
    let mut previous_end = 0;
    while i < lines.len() {
        let line = lines[i];
        let (mut rows, end, pipe) = if line.contains("<table") {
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
            (html_rows(&html), end, false)
        } else if line.trim_start().starts_with('|') {
            let mut end = i;
            while end + 1 < lines.len() && lines[end + 1].trim_start().starts_with('|') {
                end += 1;
            }
            if end == i {
                i += 1;
                continue;
            }
            (pipe_rows(&lines[i..=end]), end, true)
        } else {
            i += 1;
            continue;
        };
        let above = (i.saturating_sub(12).max(previous_end)..i)
            .rev()
            .take_while(|&k| !lines[k].trim_start().starts_with(['#', '|']))
            .collect::<Vec<_>>();
        let caption_at = above.iter().copied().find(|&k| CAPTION.is_match(lines[k]));
        let caption = caption_at.map_or("", |k| lines[k]);
        let label = match CAPTION.captures(caption) {
            Some(c) => format!("表 {}", &c[2]),
            None => {
                untitled += 1;
                let stem = file.rsplit(['/', '\\']).next().unwrap_or(file).trim_end_matches(".md");
                format!("未命名表 {stem}-{untitled}")
            }
        };
        let (notes, notes_line, notes_end_line) = note_region(&lines, end + 1);
        let paragraph_start = |at| above.iter().copied().filter(|&k| k < at)
            .skip_while(|&k| lines[k].trim().is_empty())
            .take_while(|&k| !lines[k].trim().is_empty() && !CAPTION.is_match(lines[k]))
            .last().unwrap_or(at);
        let mut prose_start = paragraph_start(i);
        if prose_start == i && let Some(caption_at) = caption_at {
            prose_start = paragraph_start(caption_at);
        }
        let pre_lines: Vec<_> = above.iter().copied().rev()
            .filter(|&k| {
                let line = lines[k].trim();
                caption_at != Some(k) && !line.is_empty() && !line.starts_with("<!--")
            })
            .filter(|&k| match CAPTION.captures(lines[k]) {
                // Explanatory prose can begin with the same table number as the caption.
                Some(reference) => table_label(&reference[2]) == table_label(&label) && is_table_note(lines[k]),
                None => k >= prose_start || is_table_note(lines[k]),
            })
            .collect();
        let pre_notes = pre_lines.iter().map(|&k| lines[k].trim()).collect::<Vec<_>>().join("\n");
        previous_end = notes_end_line.unwrap_or(end + 1).max(end + 1);
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        for row in &mut rows {
            row.resize(width, None);
        }
        let title_count = if pipe { 0 } else { rows.iter().take_while(|row| {
            row.len() > 1 && row[0].as_ref().is_some_and(|first| {
                row.iter().all(|slot| slot.as_ref().is_some_and(|c| c.col == first.col && c.row == first.row))
            })
        }).count() };
        let remaining = &rows[title_count..];
        let year_heading = |label: &str| matches!(norm(label).as_str(), "year" | "years" | "年" | "年份" | "年度");
        let mut year_row = None;
        let first_data = remaining.iter().enumerate().position(|(r, row)| {
            let has_year_heading = year_heading(row.first().map_or("", grid_text))
                || r.checked_sub(1).is_some_and(|prior| {
                    remaining[prior].iter().skip(1).any(|cell| year_heading(grid_text(cell)))
                });
            if !has_year_heading {
                return is_data_row(row);
            }
            let fields = row.iter().skip(1).map(grid_text).filter(|text| !text.is_empty()).collect::<Vec<_>>();
            // A lower group header can follow the actual year labels.
            if fields.len() > 1 && fields.iter().all(|text| {
                text.len() == 4 && text.parse::<u16>().is_ok_and(|year| (1000..=2999).contains(&year))
            }) {
                year_row = Some(r);
                false
            } else {
                is_data_row(row)
            }
        });
        let head_count = title_count + first_data.unwrap_or_else(|| {
            remaining.iter().take_while(|row| row.iter().flatten().any(|cell| cell.heading)).count()
                .max(usize::from(!remaining.is_empty()))
                .max(year_row.map_or(0, |r| r + 1))
        });
        let titles = rows[..title_count].iter().map(|row| grid_text(&row[0])).collect::<Vec<_>>();
        let paths: Vec<Vec<&str>> = (0..width).map(|col| {
            let mut path = Vec::new();
            for row in &rows[title_count..head_count] {
                let value = grid_text(&row[col]);
                if !value.is_empty() && path.last() != Some(&value) {
                    path.push(value);
                }
            }
            path
        }).collect();
        let source = |row, col| json!({
            "file": file, "table_line": i + 1, "row_index": row,
            "col_index": col, "header_path": paths.get(col).map(Vec::as_slice).unwrap_or_default(),
        });
        let grid: Vec<Vec<Value>> = rows.iter().enumerate().map(|(r, row)| {
            row.iter().enumerate().map(|(c, cell)| {
                let (origin_row, origin_col) = cell.as_ref().map_or((r, c), |cell| (cell.row, cell.col));
                let mut origin = source(origin_row, origin_col);
                origin["header_path"] = json!(paths[c]);
                json!({ "text": grid_text(cell), "source": origin, "present": cell.is_some() })
            }).collect()
        }).collect();
        let body = rows.iter().enumerate().skip(head_count).map(|(r, row)| json!({
            "label": row.first().map_or("", grid_text),
            "cells": row.iter().skip(1).map(grid_text).collect::<Vec<_>>(),
            "source": source(r, 0),
        })).collect::<Vec<_>>();
        let mut table = json!({
            "label": label,
            "caption": caption.trim(),
            "file": file,
            "line": i + 1,
            "pre_notes": pre_notes,
            "pre_notes_line": pre_lines.first().map(|k| k + 1),
            "pre_notes_end_line": pre_lines.last().map(|k| k + 1),
            "notes": notes,
            "notes_line": notes_line,
            "notes_end_line": notes_end_line,
            "titles": titles,
            "header": paths.iter().enumerate().skip(1).map(|(col, path)| {
                year_row.map(|r| grid_text(&remaining[r][col])).filter(|year| !year.is_empty())
                    .or_else(|| path.last().copied()).unwrap_or("")
            }).collect::<Vec<_>>(),
            "header_paths": paths.iter().skip(1).collect::<Vec<_>>(),
            "grid": grid,
            "rows": body,
        });
        for r in head_count..rows.len() {
            for c in 1..width {
                let evidence = read_cell(&table, r - head_count, c - 1);
                table["grid"][r][c]["uncertainty_kind"] = evidence["uncertainty_kind"].clone();
                table["grid"][r][c]["unresolved"] = evidence["unresolved"].clone();
            }
        }
        tables.push(table);
        i = end + 1;
    }
    tables
}

fn is_table_note(line: &str) -> bool {
    let plain = plain_note(line);
    let lower = plain.to_lowercase();
    NOTE.is_match(&plain) || legend_levels(&plain).next().is_some()
        || PARENTHESES_NOTE.is_match(&lower) || BRACKETS_NOTE.is_match(&lower)
        || STANDARD_ERROR.is_match(&lower) || T_STAT.is_match(&lower) || Z_STAT.is_match(&lower)
        || CONFIDENCE_INTERVAL.is_match(&lower) || P_STAT.is_match(&lower)
}

fn is_data_row(row: &[Option<GridCell>]) -> bool {
    let values: Vec<_> = row.iter().skip(1).map(grid_text).filter(|text| !text.is_empty()).collect();
    if values.is_empty() {
        return false;
    }
    let label = row.first().map_or("", grid_text);
    let explicit_header = row.iter().skip(1).flatten().all(|cell| cell.heading || cell.text.is_empty());
    let numbered_header = label.is_empty() && values.iter().enumerate().all(|(i, text)| {
        text.strip_prefix('(').and_then(|text| text.strip_suffix(')'))
            .and_then(|text| text.parse::<usize>().ok()) == Some(i + 1)
    });
    !explicit_header && !numbered_header && values.iter().any(|text| {
        !STAT_HEADER.is_match(text)
            && (VALUE.is_match(text) || parenthetical(text).is_some() || NUMBER.find(text).is_some_and(|m| m.start() == 0))
    })
}

pub(super) fn table_label(label: &str) -> String {
    let label = norm(label);
    label.strip_prefix("表").or_else(|| label.strip_prefix("table")).unwrap_or(&label).to_string()
}

/// Resolve an exact label at the first available priority. An explicit file or file:line
/// selects across priorities. The same tier may contain several chapters with the same label.
pub(crate) fn locate<'a>(tables: &'a Value, locator: &str) -> Result<&'a Value, String> {
    let (scope, label) = locator.rsplit_once('#').map_or((None, locator), |(scope, label)| (Some(scope), label));
    let wanted = table_label(label);
    let explicit = scope.map(|scope| {
        let (file, line) = scope.rsplit_once(':').and_then(|(file, line)| {
            line.parse::<u64>().ok().map(|line| (file, Some(line)))
        }).unwrap_or((scope, None));
        (file.replace('\\', "/"), line)
    });
    let mut matches: Vec<_> = tables["tables"].as_array().into_iter().flatten().filter(|table| {
        !wanted.is_empty() && table_label(table["label"].as_str().unwrap_or_default()) == wanted
            && explicit.as_ref().is_none_or(|(file, line)| {
                table["file"].as_str().is_some_and(|actual| actual.replace('\\', "/") == *file)
                    && line.is_none_or(|line| table["line"].as_u64() == Some(line))
            })
    }).collect();
    if explicit.is_none() && let Some(tier) = matches.iter().map(|table| table["priority"].as_u64().unwrap_or(0)).min() {
        matches.retain(|table| table["priority"].as_u64().unwrap_or(0) == tier);
    }
    match matches.as_slice() {
        [table] => Ok(*table),
        [] => Err(format!("table '{locator}' is not in tables.json")),
        competing => Err(format!(
            "ambiguous table '{locator}'; use file:line#label ({})",
            competing.iter().map(|table| format!("{}:{}#{}", table["file"].as_str().unwrap_or_default(),
                table["line"], table["label"].as_str().unwrap_or_default())).collect::<Vec<_>>().join(", "),
        )),
    }
}

/// The index of a column in a table's data cells: a head that matches (`1` matches `(1)`), or a
/// 1-based position.
fn column(table: &Value, col: &str) -> Result<usize, String> {
    let wanted = norm(col);
    let header = table["header"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !wanted.is_empty() {
        let matching = header.iter().enumerate().filter(|(i, h)| {
            norm(h.as_str().unwrap_or_default()) == wanted
                || table["header_paths"].get(*i).and_then(Value::as_array).is_some_and(|path| {
                    norm(&path.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" / ")) == wanted
                })
        }).map(|(i, _)| i);
        if let Some(index) = unique(matching, "column", col)? {
            return Ok(index);
        }
    }
    let width = table["rows"].as_array().into_iter().flatten()
        .map(|r| r["cells"].as_array().map_or(0, Vec::len)).max().unwrap_or(0);
    wanted.trim_start_matches("第").trim_end_matches("列").parse::<usize>().ok()
        .filter(|&n| n >= 1 && n <= width.max(header.len())).map(|n| n - 1)
        .ok_or_else(|| format!("column '{col}' was not found"))
}

fn unique(mut matches: impl Iterator<Item = usize>, kind: &str, label: &str) -> Result<Option<usize>, String> {
    let first = matches.next();
    if matches.next().is_some() {
        return Err(format!("ambiguous {kind} '{label}'"));
    }
    Ok(first)
}

fn row_label_origin(table: &Value, row: &Value) -> Option<u64> {
    let index = row["source"]["row_index"].as_u64()? as usize;
    table["grid"].get(index)?.get(0)?["source"]["row_index"].as_u64()
}

fn row_index(table: &Value, row: &str, col: usize) -> Result<usize, String> {
    let wanted = norm(row);
    let labels = table["rows"].as_array().into_iter().flatten().enumerate()
        .filter_map(|(index, r)| {
            let carried_label = row_label_origin(table, r).is_some_and(|origin| r["source"]["row_index"] != origin);
            let statistic = r["cells"].get(col).and_then(Value::as_str).and_then(parenthetical).is_some();
            (!(carried_label && statistic)).then_some((index, r["label"].as_str().unwrap_or_default()))
        });
    let exact = labels.clone().filter_map(|(index, label)| (norm(label) == wanted).then_some(index));
    if let Some(index) = unique(exact, "row", row)? {
        return Ok(index);
    }
    // A plan may abbreviate a long row label with its leading words.
    let requested = row.to_lowercase();
    let words: Vec<_> = requested.split_whitespace().collect();
    let prefixes = labels.filter_map(|(index, label)| {
        let label = label.to_lowercase();
        (!words.is_empty() && label.split_whitespace().take(words.len()).eq(words.iter().copied())).then_some(index)
    });
    unique(prefixes, "row", row)?.ok_or_else(|| format!("row '{row}' was not found"))
}

fn stars_in(text: &str) -> usize {
    text.matches('*').count()
}

fn plain_note(notes: &str) -> String {
    notes.replace(r"\ddagger", "‡").replace(r"\dagger", "†")
        .replace("^{", "").replace(['$', '}', '\\'], "")
}

fn legend_levels(notes: &str) -> impl Iterator<Item = (&str, String)> {
    let stars = LEGEND.captures_iter(notes).filter_map(|c| {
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
    });
    let letters = LETTER_LEGEND.captures_iter(notes).filter_map(|c| {
        let mark = c.get(1)?.as_str();
        let level = if let Some(op) = c.get(2) {
            format!("p {} {}", if op.as_str() == "＜" { "<" } else { op.as_str() }, &c[3])
        } else {
            format!("{}% 水平", &c[4])
        };
        Some((mark, level))
    });
    let grouped = LETTER_LIST_LEGEND.captures_iter(notes).flat_map(|c| {
        let symbols = LETTER_SEPARATOR.split(c.get(1).expect("legend symbols").as_str()).collect::<Vec<_>>();
        let levels: Vec<_> = LEVEL_PERCENT.captures_iter(c.get(2).expect("legend levels").as_str())
            .map(|percent| format!("{}% 水平", &percent[1])).collect();
        if symbols.len() == levels.len() { symbols.into_iter().zip(levels).collect() } else { Vec::new() }
    });
    stars.chain(letters).chain(grouped)
}

/// Use the table's stated mapping, including conventions where more stars mean a lower level.
fn significance(notes: &str, stars: usize, mark: &str) -> Option<String> {
    let plain = plain_note(notes);
    let mut levels = legend_levels(&plain).filter_map(|(symbol, level)| {
        let applies = if stars == 0 { symbol.eq_ignore_ascii_case(mark) } else { symbol.starts_with('*') && symbol.len() == stars };
        applies.then_some(level)
    });
    let first = levels.next()?;
    levels.all(|level| level == first).then_some(first)
}

/// Resolve the convention for a scalar using its delimiter. A confidence interval described
/// for a different delimiter does not change the meaning of the scalar.
fn paren_kind(notes: &str, delimiter: char) -> &'static str {
    uncertainty_convention(notes, delimiter).0
}

fn statistic_kind(label: &str) -> &'static str {
    let label = label.to_lowercase();
    let heading = label.split(['(', '（']).next().unwrap_or_default().trim();
    match heading {
        _ if heading == "t" || T_STAT.is_match(heading) => "t",
        _ if heading == "z" || Z_STAT.is_match(heading) => "z",
        _ if STANDARD_ERROR.is_match(heading) => "se",
        _ if CONFIDENCE_INTERVAL.is_match(heading) => "ci",
        _ if P_STAT.is_match(heading) => "p",
        _ => "unknown",
    }
}

fn uncertainty_convention(notes: &str, delimiter: char) -> (&'static str, bool) {
    let lower = plain_note(notes).to_lowercase();
    let mut scoped = Vec::new();
    let mut fallback = Vec::new();
    for clause in UNCERTAINTY_CLAUSE.split(&lower) {
        let kind = if T_STAT.is_match(clause) {
            "t"
        } else if Z_STAT.is_match(clause) {
            "z"
        } else if STANDARD_ERROR.is_match(clause) {
            "se"
        } else if CONFIDENCE_INTERVAL.is_match(clause) {
            "ci"
        } else if P_STAT.is_match(clause) {
            "p"
        } else {
            continue;
        };
        let scope = if PARENTHESES_NOTE.is_match(clause) {
            Some('(')
        } else if BRACKETS_NOTE.is_match(clause) {
            Some('[')
        } else {
            None
        };
        if scope == Some(delimiter) {
            scoped.push(kind);
        }
        if scope.is_none() && kind != "ci" {
            fallback.push(kind);
        }
    }
    let kinds = if scoped.is_empty() { fallback } else { scoped };
    match kinds.first().copied() {
        Some(kind) if kinds.iter().all(|&other| other == kind) => (kind, false),
        Some(_) => ("unknown", true),
        None => ("unknown", false),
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
#[cfg(test)]
pub(crate) fn cell(tables: &Value, table: &str, row: &str, col: &str) -> Option<Value> {
    resolve_cell(tables, table, row, col).ok()
}

pub(crate) fn resolve_cell(tables: &Value, table: &str, row: &str, col: &str) -> Result<Value, String> {
    let found = locate(tables, table)?;
    let c = column(found, col)?;
    let r = row_index(found, row, c)?;
    let mut evidence = read_cell(found, r, c);
    let mut sample_sizes = found["rows"].as_array().into_iter().flatten()
        .filter(|row| OBSERVATIONS.is_match(row["label"].as_str().unwrap_or_default()))
        .filter_map(|row| row["cells"].get(c).and_then(Value::as_str))
        .filter(|n| !n.trim().is_empty());
    evidence["n"] = json!(sample_sizes.next().filter(|n| sample_sizes.all(|other| other == *n)));
    Ok(evidence)
}

fn read_cell(found: &Value, r: usize, c: usize) -> Value {
    let rows = found["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
    let text = rows[r]["cells"].get(c).and_then(Value::as_str).unwrap_or_default().to_string();
    let parsed = VALUE.captures(&text);
    let value = parsed.as_ref().map(|p| format!("{}{}", expand_sci(&p[1]), &p[2]));
    let stars = stars_in(&text);
    let mark: String = parsed.as_ref().into_iter().flat_map(|p| [p.name("before"), p.name("after")])
        .flatten().flat_map(|m| m.as_str().chars()).filter(|&ch| ch != '*' && ch != '\\').collect();
    let notes = format!("{}\n{}\n{}", found["caption"].as_str().unwrap_or_default(),
        found["pre_notes"].as_str().unwrap_or_default(), found["notes"].as_str().unwrap_or_default());
    let source_at = |r: usize, c: usize| {
        rows[r]["source"]["row_index"].as_u64().and_then(|row| {
            found["grid"].get(row as usize)?.get(c + 1).map(|cell| cell["source"].clone())
        }).unwrap_or(Value::Null)
    };
    let mut uncertainty_source = (r, c);
    let mut unparsed_uncertainty = false;
    let mut uncertainty = parsed.as_ref().and_then(|p| p.name("uncertainty")).and_then(|m| parenthetical(m.as_str()));
    // An explicit statistic label takes precedence over the table's general note.
    let mut row_kind = None;
    if parsed.is_some() && uncertainty.is_none()
        && let Some(next) = rows.get(r + 1)
        && let label = next["label"].as_str().unwrap_or_default().trim()
        && (STAT_HEADER.is_match(label) || label.is_empty()
            || row_label_origin(found, next).is_some_and(|origin| rows[r]["source"]["row_index"] == origin))
        && let Some(below) = next["cells"].get(c).and_then(Value::as_str)
    {
        uncertainty = parenthetical(below);
        if uncertainty.is_some() || below.trim_start().starts_with(['(', '[']) {
            uncertainty_source = (r + 1, c);
            unparsed_uncertainty = uncertainty.is_none();
            if STAT_HEADER.is_match(label) {
                row_kind = Some(statistic_kind(label));
            }
        }
    }
    // An adjacent statistic column belongs to the estimate only within its header group.
    let parent_header = |index: usize| found["header_paths"].get(index).and_then(Value::as_array)
        .and_then(|path| path.split_last().map(|(_, parents)| parents));
    let (se, mut kind, ambiguous) = if let Some((value, shape)) = uncertainty {
        let (kind, ambiguous) = match shape {
            UncertaintyShape::Interval => ("ci", false),
            UncertaintyShape::Scalar(delimiter) => row_kind.map_or_else(
                || uncertainty_convention(&notes, delimiter), |kind| (kind, false)),
        };
        (Some(value), kind, ambiguous)
    } else if let Some(next_head) = found["header"].get(c + 1).and_then(Value::as_str)
        && !unparsed_uncertainty
        && parent_header(c) == parent_header(c + 1)
        && STAT_HEADER.is_match(next_head)
        && let Some(adj) = rows[r]["cells"].get(c + 1).and_then(Value::as_str)
        && !adj.trim().is_empty()
    {
        uncertainty_source = (r, c + 1);
        let kind = statistic_kind(next_head);
        let value = if kind == "ci" {
            parenthetical(adj).and_then(|(value, shape)| matches!(shape, UncertaintyShape::Interval).then_some(value))
        } else {
            BARE_SE.captures(adj).map(|p| expand_sci(&p[1]))
        };
        unparsed_uncertainty = value.is_none();
        (value, kind, false)
    } else {
        (None, "absent", false)
    };
    if unparsed_uncertainty || (kind == "se" && se.as_deref().is_some_and(|value| canonical(value).starts_with('-'))) {
        kind = "unknown";
    }
    // Never silently truncate an unparsed nonempty cell with a substring regex (jones2009burden Table 4:
    // `-3.4e-3(0.19e-3)` fell back to `-3.4` and dropped the standard error).
    let level = significance(&notes, stars, &mark);
    let unparsed_suffix = level.is_none() && mark.chars().any(|c| c.is_ascii_alphabetic());
    let unresolved = parsed.is_none() || unparsed_uncertainty || ambiguous || unparsed_suffix;
    if (parsed.is_none() || unparsed_suffix) && !text.trim().is_empty() {
        kind = "unknown";
    }
    let head = found["header"].get(c).and_then(Value::as_str).unwrap_or_default().to_string();
    json!({
        "text": text,
        "value": value,
        "unresolved": unresolved,
        "stars": stars,
        "se": se,
        "paren": if kind == "absent" { paren_kind(&notes, '(') } else { kind },
        "uncertainty_kind": kind,
        "mark": mark,
        "significance": level,
        "table": found["label"],
        "row": rows[r]["label"],
        "col": if head.is_empty() { format!("第 {} 列", c + 1) } else { head },
        "file": found["file"],
        "line": found["line"],
        "source": source_at(r, c),
        "uncertainty_source": if se.is_some() || unparsed_uncertainty {
            source_at(uncertainty_source.0, uncertainty_source.1)
        } else {
            Value::Null
        },
    })
}

/// Every number the model's tables hold, canonical: cells, heads, row labels and notes.
pub(crate) fn table_numbers(tables: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for table in tables["tables"].as_array().into_iter().flatten() {
        let mut text = String::new();
        for field in ["caption", "pre_notes", "notes"] {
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
                let interval = VALUE.captures(cell).and_then(|c| c.name("uncertainty")).map_or(cell, |matched| matched.as_str());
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
    fn html_spans_keep_two_level_headers_and_source_cells_aligned() {
        let raw = r#"表 AI
<table><tr><th rowspan='2'>Variable</th><th rowspan="2">N</th><th colspan=2>Model A</th></tr>
<tr><th>b</th><th>t(b)</th></tr><tr><td>Employment</td><td>1,234</td><td>0.42</td><td>2.41</td></tr></table>"#;
        let tables = json!({"tables": extract(raw, "sections/s14.md")});
        let table = &tables["tables"][0];
        assert_eq!(table["header"], json!(["N", "b", "t(b)"]));
        assert_eq!(table["grid"][1][1]["text"], "N");
        assert_eq!(table["grid"][1][1]["source"]["row_index"], 0);
        assert_eq!(table["grid"][0][3]["text"], "Model A");
        let estimate = cell(&tables, "AI", "Employment", "Model A / b").unwrap();
        assert_eq!(estimate["value"], "0.42");
        assert_eq!(estimate["source"], json!({
            "file": "sections/s14.md", "table_line": 2, "row_index": 2,
            "col_index": 2, "header_path": ["Model A", "b"],
        }));
        assert_eq!(estimate["uncertainty_kind"], "t");
        assert_eq!(estimate["uncertainty_source"]["col_index"], 3);

        let raw = "表 2\n<table><tr><th>Variable</th><th>A</th></tr><tr><td rowspan='2'>X</td><td>0.42</td></tr><tr><td>(0.11)</td></tr></table>\n注：括号内是标准误。";
        let data_span = json!({"tables": extract(raw, "sections/s14.md")});
        let estimate = cell(&data_span, "2", "X", "A").unwrap();
        assert_eq!(estimate["source"]["row_index"], 1);
        assert_eq!(estimate["uncertainty_source"]["row_index"], 2);
        assert_eq!(estimate["uncertainty_kind"], "se");
    }

    #[test]
    fn kahneman_table_2_uses_labeled_t_values_even_when_the_note_mentions_standard_errors() {
        let raw = r#"表 2. 生活评价与情绪福祉收入饱和的检验

<table><tr><td></td><td>Positive affect</td><td>Blue affect</td><td>Stress</td><td>Ladder</td></tr><tr><td>Top vs. second</td><td>0.0035</td><td>0.0013</td><td>0.0055</td><td>0.2264</td></tr><tr><td>t value</td><td>(1.9)</td><td>(0.6)</td><td>(1.5)</td><td>(19.4)</td></tr><tr><td>Second vs. third</td><td>0.0082</td><td>-0.0131</td><td>0.0016</td><td>0.2268</td></tr><tr><td>t value</td><td>(4.4)</td><td>(5.7)</td><td>(0.4)</td><td>(19.7)</td></tr><tr><td colspan="5">Observations</td></tr><tr><td>Top group</td><td>72,744</td><td>73,104</td><td>73,109</td><td>73,068</td></tr><tr><td>Second group</td><td>40,136</td><td>40,291</td><td>40,301</td><td>40,283</td></tr><tr><td>Third group</td><td>88,887</td><td>89,278</td><td>89,290</td><td>89,245</td></tr></table>

所报告的系数为两个指定收入类别之间平均结果变量的差异。最高类别为 >\$10,000/月，第二类别为 \$7,500–\$9,999/月，第三类别为 \$5,000–\$7,499/月。标准误经邮政编码内的空间聚类修正。"#;
        let tables = json!({"tables": extract(raw, "sections/s02.md")});
        let estimate = cell(&tables, "2", "Top vs. second", "Positive affect").unwrap();
        assert_eq!(estimate["value"], "0.0035");
        assert_eq!(estimate["se"], "1.9");
        assert_eq!(estimate["uncertainty_kind"], "t");
        assert_eq!(estimate["uncertainty_source"]["row_index"], 2);
        assert_eq!(tables["tables"][0]["grid"][2][1]["text"], "(1.9)");
    }

    #[test]
    fn labeled_uncertainty_rows_name_their_printed_statistic() {
        for (label, kind) in [
            ("t-stat", "t"), ("t-statistic", "t"), ("SE", "se"), ("Std. Err.", "se"),
            ("z value", "z"), ("p value", "p"), ("t 值", "t"), ("标准误", "se"),
        ] {
            let raw = format!("表 2\n| Variable | A |\n| --- | --- |\n| X | 0.42 |\n| {label} | (0.19) |");
            let tables = json!({"tables": extract(&raw, "sections/s02.md")});
            let estimate = cell(&tables, "2", "X", "A").unwrap();
            assert_eq!(estimate["se"], "0.19", "{label}");
            assert_eq!(estimate["uncertainty_kind"], kind, "{label}");
        }
    }

    #[test]
    fn rajan_table_9_keeps_year_headers_and_the_pre_table_scale_and_error_note() {
        let raw = r#"<!-- PDF page 30 -->

表 9

金融发展与开放度的时间演变

每次回归的被解释变量为金融发展衡量指标（股票市场总市值占 GDP 比率和每百万居民公司数量）。解释变量为常数项（系数未报告）、工业化指标（系数未报告）以及该工业化指标与开放度的交互项（唯一报告的系数）。1913—1980 年期间的工业化指标为 Bairoch（1982）工业化指数，1981—1997 年期间为《世界发展指标》报告的按购买力平价（PPP）美元计的人均 GDP 对数。人均工业化指数与开放度交互项的系数估计值及相应标准误均乘以 1,000。括号内为标准误。加粗系数表示在 10% 水平上统计显著异于零。

<table><tr><td rowspan="2">Dependent variable</td><td colspan="9">Year</td></tr><tr><td>1913</td><td>1929</td><td>1938</td><td>1950</td><td>1960</td><td>1970</td><td>1980</td><td>1981</td><td>1997</td></tr><tr><td></td><td colspan="7">Coefficient of Interaction Term(Demand = Index of Industrialization)</td><td colspan="2">Coefficient of Interaction Term(Demand = Log Per Capita GDP)</td></tr><tr><td>Equity market capitalization to GDP</td><td>4.76(2.03)</td><td>7.02(4.94)</td><td>5.53(14.25)</td><td>1.76(3.19)</td><td>-1.90(2.85)</td><td>-1.39(2.28)</td><td>-0.65(0.89)</td><td>0.036(0.05)</td><td>0.046(0.01)</td></tr><tr><td>Adjusted \( R^2 \)</td><td>0.45</td><td>0.13</td><td>-0.14</td><td>-0.07</td><td>-0.14</td><td>-0.13</td><td>-0.09</td><td>0.56</td><td>0.46</td></tr><tr><td>N</td><td>18</td><td>10</td><td>12</td><td>13</td><td>13</td><td>16</td><td>18</td><td>45</td><td>45</td></tr><tr><td>Number of Companies per Million</td><td>924.1(138.1)</td><td>1741.7(531.6)</td><td>1627.5(675.8)</td><td>552.3(388.5)</td><td>190.6(181.9)</td><td>128.5(63.8)</td><td>35.7(68.3)</td><td>1.78(0.72)</td><td>2.71(0.53)</td></tr><tr><td>Adjusted \( R^2 \)</td><td>0.74</td><td>0.45</td><td>0.26</td><td>0.00</td><td>-0.07</td><td>0.17</td><td>-0.06</td><td>0.21</td><td>0.53</td></tr><tr><td>N</td><td>18</td><td>12</td><td>12</td><td>15</td><td>14</td><td>15</td><td>18</td><td>49</td><td>49</td></tr></table>"#;
        let tables = json!({"tables": extract(raw, "sections/s14.md")});
        let table = &tables["tables"][0];
        assert_eq!(table["header"], json!(["1913", "1929", "1938", "1950", "1960", "1970", "1980", "1981", "1997"]));
        assert_eq!(table["rows"][0]["label"], "Equity market capitalization to GDP");
        let note = raw.lines().nth(6).unwrap();
        assert_eq!(table["pre_notes"], note);
        assert!(note.contains("均乘以 1,000。括号内为标准误。"));
        assert_eq!(table["pre_notes_line"], 7);
        let estimate = cell(&tables, "9", "Equity market capitalization to GDP", "1913").unwrap();
        assert_eq!(estimate["text"], "4.76(2.03)");
        assert_eq!(estimate["value"], "4.76");
        assert_eq!(estimate["se"], "2.03");
        assert_eq!(estimate["uncertainty_kind"], "se");
        assert_eq!(estimate["unresolved"], false);
    }

    #[test]
    fn first_starless_numeric_row_is_data_even_without_a_header() {
        let raw = "表 1\n<table><tr><td>Baseline</td><td>0.42</td><td>(0.11)</td><td>1,234</td></tr></table>";
        let tables = json!({"tables": extract(raw, "sections/s05.md")});
        assert_eq!(tables["tables"][0]["rows"][0]["cells"], json!(["0.42", "(0.11)", "1,234"]));
        assert_eq!(cell(&tables, "1", "Baseline", "1").unwrap()["value"], "0.42");
    }

    #[test]
    fn before_table_prose_and_after_table_letter_legend_supply_cell_evidence() {
        for legend in [
            "a denotes significance at the 5% level.",
            "a, b, and c denote significance at the 5%, 1%, and 10% levels, respectively.",
        ] {
            let raw = format!("表 VIII：所有权\n\nThe estimates use percentage points. Parentheses contain t statistics.\n\n<table><tr><td>Variable</td><td>Effect</td></tr><tr><td>Ownership</td><td>0.42<sup>a</sup>(2.11)</td></tr></table>\n\n{legend}");
            let tables = json!({"tables": extract(&raw, "sections/s11.md")});
            let table = &tables["tables"][0];
            assert_eq!(table["caption"], "表 VIII：所有权");
            assert_eq!(table["pre_notes_line"], 3);
            assert_eq!(table["notes_line"], 7);
            assert_eq!(table["grid"][1][1]["uncertainty_kind"], "t");
            let estimate = cell(&tables, "VIII", "Ownership", "Effect").unwrap();
            assert_eq!(estimate["value"], "0.42");
            assert_eq!(estimate["uncertainty_kind"], "t");
            assert_eq!(estimate["significance"], "5% 水平", "{legend}");
            assert_eq!(estimate["mark"], "a");
        }
    }

    #[test]
    fn uncertainty_kind_distinguishes_absence_unknown_and_unparsed_text() {
        for (raw, note, kind, unresolved) in [
            ("0.42", "", "absent", false),
            ("0.42 (0.11)", "", "unknown", false),
            ("0.42 (0.11)", "注：括号内为标准误。", "se", false),
            ("0.42 (2.5)", "注：括号内为 t 统计量。", "t", false),
            ("0.42 [0.1, 0.7]", "", "ci", false),
            ("0.42 (0.03)", "注：括号内为 p 值。", "p", false),
            ("0.42 (0.11)", "注：括号内为标准误；括号内为 t 值。", "unknown", true),
            ("0.42 (OCR)", "", "unknown", true),
            ("0.42e", "", "unknown", true),
        ] {
            let source = format!("表 1\n| Variable | A |\n| --- | --- |\n| X | {raw} |\n\n{note}");
            let tables = json!({"tables": extract(&source, "sections/s01.md")});
            let estimate = cell(&tables, "1", "X", "A").unwrap();
            assert_eq!(estimate["uncertainty_kind"], kind, "{raw}: {estimate}");
            assert_eq!(estimate["unresolved"], unresolved, "{raw}: {estimate}");
        }
    }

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

    #[test]
    fn stacked_pipe_headers_resolve_repeated_model_subcolumns() {
        let model = "| Variable | (1) | (1) | (2) | (2) |";
        let columns = "| | Coef | SE | Coef | SE |";
        let divider = "| --- | --- | --- | --- | --- |";
        for headers in [[model, divider, columns], [model, columns, divider]] {
            let raw = format!("表 1\n{}\n| Exposure | 0.42 | 0.03 | 0.84 | 0.07 |", headers.join("\n"));
            let tables = json!({"tables": extract(&raw, "sections/s01.md")});
            assert_eq!(tables["tables"][0]["header_paths"], json!([
                ["(1)", "Coef"], ["(1)", "SE"], ["(2)", "Coef"], ["(2)", "SE"]
            ]));
            assert_eq!(tables["tables"][0]["rows"].as_array().unwrap().len(), 1);
            assert!(resolve_cell(&tables, "表 1", "Exposure", "Coef").unwrap_err().contains("ambiguous column"));
            let estimate = resolve_cell(&tables, "表 1", "Exposure", "(2) / Coef").unwrap();
            assert_eq!(estimate["value"], "0.84");
            assert_eq!(estimate["uncertainty_kind"], "se");
            assert_eq!(estimate["se"], "0.07");
            assert_eq!(estimate["source"]["row_index"], 2);
            assert_eq!(estimate["source"]["col_index"], 3);
            assert_eq!(estimate["uncertainty_source"]["col_index"], 4);
        }
    }

    #[test]
    fn significance_only_legends_leave_parenthesized_uncertainty_unknown() {
        let raw = "表 1：基准估计\n\n| Variable | A |\n| --- | --- |\n| X | 0.42*(0.03) |\n| Y | 0.19**(0.03) |\n\n* p < 0.10, ** p < 0.05";
        let tables = json!({"tables": extract(raw, "sections/s01.md")});
        for (row, significance) in [("X", "p < 0.10"), ("Y", "p < 0.05")] {
            let estimate = resolve_cell(&tables, "表 1", row, "A").unwrap();
            assert_eq!(estimate["uncertainty_kind"], "unknown");
            assert_eq!(estimate["se"], "0.03");
            assert_eq!(estimate["significance"], significance);
        }

        let with_convention = format!("表 1 报告各项估计。所有回归的标准误均按企业聚类。\n\n{raw}");
        let tables = json!({"tables": extract(&with_convention, "sections/s01.md")});
        assert_eq!(resolve_cell(&tables, "表 1", "X", "A").unwrap()["uncertainty_kind"], "se");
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
        assert_eq!(cell(&plain, "表 2", "MNE", "2").unwrap()["paren"], "unknown");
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

        let competing = text.replace("New varieties by entrants", "Creative destruction by entrants");
        let tables = json!({ "tables": extract(&competing, "sections/s14.md") });
        assert!(resolve_cell(&tables, "表 XVII", "Creative destruction", "Coefficient").unwrap_err().contains("ambiguous row"));
        assert!(resolve_cell(&tables, "表 XVII", "destruction", "Coefficient").is_err());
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
        // MinerU OCR can also emit spaces inside integer literals in display math (e.g. kahneman2013prospect).
        let spaced_int = "$$N = 7 2 \\quad [ 1 8 ] \\quad [ 8 3 ] ^ {*} \\tag {17}$$";
        let got_int = numbers(spaced_int);
        for expected in ["72", "18", "83", "17"] {
            assert!(got_int.contains(&expected.to_string()), "missing {expected} in {got_int:?}");
        }
    }
}
