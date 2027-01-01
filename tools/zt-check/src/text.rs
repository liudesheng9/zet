//! Pure text operations for the Card check: the PowerShell text semantics
//! (UTF-16 lengths, culture comparisons, hashtable keys), the prose projection
//! the rules read, the term-table parse, the title comparison, and the lexical
//! Link and envelope operations.
//!
//! Nothing here reads a file, starts a process, or talks to an archive, so the
//! one implementation serves the `zt-check` CLI, zt-digest, and the zt service's
//! in-process check.

use crate::markdown_images::{without_images, without_images_or_definitions};
use regex::{Captures, Regex};
use serde_json::Value;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

pub const REVERSE_MARKER: &str = "<!-- zt:reverse-links -->";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TitleMode {
    RequireNonEmpty,
    Optional,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CardEnvelope {
    pub title: String,
    pub body: String,
    pub reverse: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnvelopeError {
    NonUniqueMarker,
    MissingHeading,
    EmptyTitle,
}

impl std::fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonUniqueMarker => write!(f, "card text must contain at most one {REVERSE_MARKER} line"),
            Self::MissingHeading => f.write_str("card text must start with a `# Title` heading"),
            Self::EmptyTitle => f.write_str("card title cannot be empty"),
        }
    }
}

impl std::error::Error for EnvelopeError {}

/// Split stored Card text into its heading, authored body, and generated Reverse links.
pub fn split_card_text(text: &str, mode: TitleMode) -> Result<CardEnvelope, EnvelopeError> {
    let lines: Vec<_> = text.lines().collect();
    let mut markers = lines.iter().enumerate().filter_map(|(index, line)| {
        (line.trim() == REVERSE_MARKER).then_some(index)
    });
    let marker = markers.next();
    if markers.next().is_some() {
        return Err(EnvelopeError::NonUniqueMarker);
    }
    let authored = &lines[..marker.unwrap_or(lines.len())];
    let first = authored.iter().position(|line| !line.trim().is_empty());
    let heading = first.and_then(|index| title_from_heading(authored[index]).map(|title| (index, title)));
    let (title, body) = match heading {
        Some((_, title)) if mode == TitleMode::RequireNonEmpty && title.is_empty() => {
            return Err(EnvelopeError::EmptyTitle);
        }
        Some((index, title)) => (title, &authored[index + 1..]),
        None if mode == TitleMode::RequireNonEmpty => return Err(EnvelopeError::MissingHeading),
        None => (String::new(), authored),
    };
    Ok(CardEnvelope {
        title,
        body: trim_blank_lines(body).join("\n"),
        reverse: marker
            .map(|index| trim_blank_lines(&lines[index + 1..]).join("\n"))
            .unwrap_or_default(),
    })
}

fn title_from_heading(line: &str) -> Option<String> {
    let rest = line.strip_prefix("# ").or_else(|| (line == "#").then_some(""))?;
    let rest = rest.trim();
    let closing = rest.trim_end_matches('#');
    Some(if closing.is_empty() || closing.ends_with(' ') {
        closing.trim().to_string()
    } else {
        rest.to_string()
    })
}

fn trim_blank_lines<'a>(lines: &'a [&'a str]) -> &'a [&'a str] {
    let start = lines.iter().position(|line| !line.trim().is_empty()).unwrap_or(lines.len());
    let end = lines.iter().rposition(|line| !line.trim().is_empty()).map_or(start, |index| index + 1);
    &lines[start..end]
}

/// One compiled pattern: a rule or a text shape, built once per process.
macro_rules! pattern {
    ($name:ident, $pattern:expr) => {
        pub(crate) static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pattern).expect("a valid check pattern"));
    };
}
pub(crate) use pattern;

// Prose: what the rules apply to.
pattern!(DISPLAY_MATH, r"\$\$[\s\S]*?\$\$");
// A line that ends a paragraph, so it ends a `$$` block that runs across lines. Only a list that
// starts at 1 can interrupt a paragraph.
pattern!(DISPLAY_CUT, r"^\s*(?:$|[-+*][ \t]|>|#{1,6}[ \t]|1[.)][ \t]|-+\s*$|=+\s*$)");
// A text-mode argument inside a formula: its own `$…$` pair is valid TeX (`\tag{$5-5^{\prime}$}`).
pattern!(DISPLAY_TEXT_ARG, r"\\(?:tag|text|mbox|hbox)\s*\{(?:[^{}]|\{[^{}]*\})*\}");
pattern!(DISPLAY_TAG, r"\\tag\*?\s*\{((?:[^{}]|\{[^{}]*\})*)\}");
pattern!(INLINE_MATH_PAIR, r"\$[^$]*\$");
pattern!(INLINE_MATH, r"\$[^$\n]+\$");
pattern!(LINK, r"\[\[[^\]]+\]\]");
pattern!(LINK_TARGET, r"\[\[([^\]]+)\]\]");
pattern!(CODE, r"`[^`\n]*`");
pattern!(FENCED, r"```[\s\S]*?```");
pattern!(BOLD, r"\*\*|__");
pattern!(HIDE, r"\$\$[\s\S]*?\$\$|\$[^$\n]+\$|\[\[[^\]]+\]\]");
pattern!(HIDDEN, r"§(\d+)§");
pattern!(MEASURE_STRIP, r#"[\s“”"「」（）()《》]"#);
pattern!(PLACEHOLDERS, r"(?i)F|C");
pattern!(SPACE, r"\s");
pattern!(SPACES, r"\s+");
pattern!(CJK, r"[㐀-鿿豈-﫿]");
// .NET's \w: letters, nonspacing marks, decimal digits, connector punctuation.
pattern!(WORD, r"[\p{L}\p{Mn}\p{Nd}\p{Pc}]");
pattern!(FENCE, r"^(```|~~~)");
pattern!(HEADING, r"^#{1,6}\s");
pattern!(DISPLAY_LINE, r"^\$\$.*\$\$$");
pattern!(STEP, r"^\d+[.、)]");
pattern!(MARKER, r"^([-*+]|\d+[.、)])\s*");

// The term table.
pattern!(TABLE_RULE, r"^-+$|^:?-+:?$");
pattern!(AVOID_NONE, r"^[-—无]+$");

// A book is a Citation key. Topic addresses start with a digit, and Connection addresses
// contain `~`, as in `~7#4` and `Hart1995~1/2`.
pattern!(BOOK_CARD, r"^[^\d/|~][^/|~]*$");
pattern!(BOOK_ANCHOR, r"^[^\d/|~][^/|~]*/\d+$");
pattern!(SOURCE_LINE, r"(?i)^\s*(来源|出处|Source)\s*[：:]");
// The Literature Card's document line (`原书文档：[原书 PDF](scholar:78) · …`): a row of document links, a
// locator like the source line, never a prose sentence.
pattern!(DOCUMENT_LINE, r"^\s*原书文档\s*[：:]");
// A book title in 《…》 is one name: a long title of an English book must not make a short sentence long.
pattern!(BOOK_TITLE, r"《[^》\n]{1,200}》");
pattern!(REASON_STRIP, r"[\s\p{P}\p{S}]");
pattern!(NOT_LETTER_OR_NUMBER, r"[^\p{L}\p{N}]");

// What ICU collation (and so a culture string comparison) skips: control and
// format characters, and variation selectors.
pattern!(
    IGNORABLE,
    r"[\x{0}-\x{8}\x{E}-\x{1F}\x{7F}-\x{84}\x{86}-\x{9F}\p{Cf}\x{FE00}-\x{FE0F}]"
);
pattern!(MARK, r"^\p{M}");

// --- UTF-16 form ------------------------------------------------------------------------------

const HIGH_STAND_IN: u32 = 0xE000;
const LOW_STAND_IN: u32 = 0xE400;

pub(crate) fn is_high_stand_in(ch: char) -> bool {
    (HIGH_STAND_IN..LOW_STAND_IN).contains(&(ch as u32))
}

pub(crate) fn is_low_stand_in(ch: char) -> bool {
    (LOW_STAND_IN..LOW_STAND_IN + 0x400).contains(&(ch as u32))
}

/// The text with each character outside the BMP as two stand-ins, so one
/// `char` is one UTF-16 code unit.
pub(crate) fn utf16_form(text: &str) -> String {
    if text.chars().all(|ch| (ch as u32) < 0x10000) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let mut buffer = [0u16; 2];
        let units = ch.encode_utf16(&mut buffer);
        if units.len() == 1 {
            out.push(ch);
        } else {
            for unit in units.iter() {
                let stand_in = HIGH_STAND_IN + (u32::from(*unit) - 0xD800);
                out.push(char::from_u32(stand_in).expect("a private-use character"));
            }
        }
    }
    out
}

/// The text with each pair of stand-ins back as its character.
pub(crate) fn from_utf16_form(text: &str) -> String {
    if !text.chars().any(is_high_stand_in) {
        return text.to_string();
    }
    let chars = text.chars().collect::<Vec<_>>();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if is_high_stand_in(ch)
            && chars
                .get(index + 1)
                .is_some_and(|next| is_low_stand_in(*next))
        {
            let high = 0xD800 + (ch as u32 - HIGH_STAND_IN);
            let low = 0xDC00 + (chars[index + 1] as u32 - LOW_STAND_IN);
            let code = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
            index += 2;
        } else {
            out.push(ch);
            index += 1;
        }
    }
    out
}

/// A length as .NET counts it (the text is in UTF-16 form).
pub(crate) fn length(text: &str) -> i64 {
    text.chars().count() as i64
}

// --- PowerShell comparisons -------------------------------------------------------------------

/// The text without the characters a culture comparison ignores.
pub(crate) fn culture(text: &str) -> Cow<'_, str> {
    IGNORABLE.replace_all(text, "")
}

/// `-eq` on strings: case and ignorable characters do not count.
pub(crate) fn ps_eq(a: &str, b: &str) -> bool {
    a == b || culture(a).to_lowercase() == culture(b).to_lowercase()
}

pub(crate) fn ps_in(value: &str, list: &[impl AsRef<str>]) -> bool {
    list.iter().any(|item| ps_eq(value, item.as_ref()))
}

/// `String.StartsWith(string)`: a culture comparison, so an ignorable
/// character before the prefix does not count, and a combining mark after it
/// breaks the match.
pub(crate) fn culture_starts_with(text: &str, prefix: &str) -> bool {
    let text = culture(text);
    text.starts_with(prefix) && !MARK.is_match(&text[prefix.len()..])
}

/// A hashtable key: hashtables ignore case.
pub(crate) fn key(text: &str) -> String {
    text.to_lowercase()
}

/// The primary collation weight of a character (ICU root order for ASCII).
pub(crate) fn weight(ch: char) -> u32 {
    const PUNCTUATION: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    if ch.is_whitespace() {
        1
    } else if let Some(at) = PUNCTUATION.find(ch) {
        10 + at as u32
    } else if ch.is_ascii_digit() {
        100 + (ch as u32 - '0' as u32)
    } else if ch.is_ascii_lowercase() {
        200 + (ch as u32 - 'a' as u32)
    } else {
        1000 + ch as u32
    }
}

/// `Sort-Object` order: the culture's collation, ignoring case.
pub(crate) fn culture_cmp(a: &str, b: &str) -> Ordering {
    let weights = |text: &str| {
        culture(text)
            .chars()
            .flat_map(char::to_lowercase)
            .map(weight)
            .collect::<Vec<_>>()
    };
    weights(a).cmp(&weights(b))
}

// --- JSON values as PowerShell reads them -----------------------------------------------------

/// A property of an entry; PowerShell property names ignore case.
pub(crate) fn prop<'a>(card: &'a Value, name: &str) -> Option<&'a Value> {
    let object = card.as_object()?;
    object.get(name).or_else(|| {
        object
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    })
}

/// `[string]$value`.
pub(crate) fn ps_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(true)) => "True".to_string(),
        Some(Value::Bool(false)) => "False".to_string(),
        Some(Value::Number(number)) => {
            if let Some(int) = number.as_i64() {
                int.to_string()
            } else if let Some(int) = number.as_u64() {
                int.to_string()
            } else {
                let float = number.as_f64().unwrap_or_default();
                if float.fract() == 0.0 && float.abs() < 1e15 {
                    format!("{}", float as i64)
                } else {
                    format!("{float}")
                }
            }
        }
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| ps_string(Some(item)))
            .collect::<Vec<_>>()
            .join(" "),
        Some(Value::Object(_)) => String::new(),
    }
}

/// `[string]$value`, in UTF-16 form.
pub(crate) fn text(value: Option<&Value>) -> String {
    utf16_form(&ps_string(value))
}

/// Whether PowerShell reads a value as true.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|float| float != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => match items.as_slice() {
            [] => false,
            [one] => truthy(one),
            _ => true,
        },
        Value::Object(_) => true,
    }
}

/// `@($value | Where-Object { $_ } | ForEach-Object { [string]$_ })`.
pub(crate) fn strings(value: Option<&Value>) -> Vec<String> {
    let items = match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().collect(),
        Some(other) => vec![other],
    };
    items
        .into_iter()
        .filter(|item| truthy(item))
        .map(|item| text(Some(item)))
        .collect()
}

/// `[int]$value` (null is 0; a fraction rounds half to even).
pub(crate) fn ps_int(value: Option<&Value>) -> i64 {
    match value {
        None | Some(Value::Null) => 0,
        Some(Value::Bool(flag)) => i64::from(*flag),
        Some(Value::Number(number)) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().unwrap_or_default().round_ties_even() as i64),
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        Some(other) => i64::from(truthy(other)),
    }
}

// --- prose ------------------------------------------------------------------------------------

/// The text without what the rules do not cover; a formula keeps a placeholder
/// so it still splits nothing.
pub(crate) fn plain(text: &str) -> String {
    // R0270 (S12, #154): the visible word of a Term link is prose, so it is projected before the
    // ordinary Link markup is removed exactly as it already was. A rule then measures the sentence
    // a reader sees, not a macro whose address would add digits or whose label would vanish.
    let text = without_images(text);
    let text = strip_term_links(&text);
    let text = DISPLAY_MATH.replace_all(&text, "F");
    let text = INLINE_MATH.replace_all(&text, "F");
    let text = LINK.replace_all(&text, "");
    let text = CODE.replace_all(&text, "C");
    BOLD.replace_all(&text, "").into_owned()
}

pub(crate) struct Measure {
    pub(crate) size: i64,
    pub(crate) words: bool,
}

impl Measure {
    pub(crate) fn unit(&self) -> &'static str {
        if self.words { "words" } else { "characters" }
    }
}

/// A sentence's size: characters when it holds Chinese, else words.
pub(crate) fn measure(sentence: &str) -> Measure {
    let sentence = without_images(sentence);
    let plain = plain(&sentence);
    let plain = BOOK_TITLE.replace_all(&plain, "书").into_owned();
    if CJK.is_match(&sentence) {
        let stripped = MEASURE_STRIP.replace_all(&plain, "");
        let stripped = PLACEHOLDERS.replace_all(&stripped, "");
        return Measure {
            size: length(&stripped),
            words: false,
        };
    }
    Measure {
        size: SPACES
            .split(&plain)
            .filter(|word| WORD.is_match(word))
            .count() as i64,
        words: true,
    }
}

/// Whether a title keeps R12's length limit (40 characters, or 25 words).
pub fn title_fits(title: &str) -> bool {
    let m = measure(title);
    m.size <= if m.words { 25 } else { 40 }
}

/// Whether one prose sentence that is not a step keeps R2's length limit (40 characters, or 25 words).
pub fn sentence_fits(sentence: &str) -> bool {
    let m = measure(sentence);
    m.size <= if m.words { 25 } else { 40 }
}

pub(crate) struct ProseLine {
    pub(crate) text: String,
    pub(crate) step: bool,
    pub(crate) index: usize,
}

/// The lines of prose in a body, each with whether it is a numbered step.
/// The list lines of a body's `**结构**` section (each with a Link), as `prose_lines` gives their text.
pub(crate) fn structure_lines(body: &str) -> HashSet<String> {
    let body = without_images(body);
    let mut lines = HashSet::new();
    let mut inside = false;
    for raw in body.split('\n') {
        let trim = raw.trim();
        if trim.starts_with("**结构**") {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if trim.starts_with("**") || HEADING.is_match(trim) {
            inside = false;
            continue;
        }
        if trim.contains("[[") {
            lines.insert(MARKER.replace(trim, "").trim().to_string());
        }
    }
    lines
}

pub(crate) fn prose_lines(body: &str) -> Vec<ProseLine> {
    let body = without_images_or_definitions(body);
    let mut out = Vec::new();
    let mut fence = false;
    let mut display = false;
    for (index, raw) in body.split('\n').enumerate() {
        let trim = raw.trim_end().trim();
        if FENCE.is_match(trim) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if ps_eq(trim, "$$") {
            display = !display;
            continue;
        }
        if display {
            continue;
        }
        if trim.is_empty()
            || culture_starts_with(trim, "|")
            || culture_starts_with(trim, ">")
            || culture_starts_with(trim, "<")
            || HEADING.is_match(trim)
            || DISPLAY_LINE.is_match(trim)
        {
            continue;
        }
        out.push(ProseLine {
            text: MARKER.replace(trim, "").into_owned(),
            step: STEP.is_match(trim),
            index,
        });
    }
    out
}

/// Exact structural checks retain authored text and original body line numbers.
/// They do not rewrite Chinese characters or compare paraphrases.
/// R22: whether a text leaves an inline formula open, a line with an odd number of unescaped `$`
/// once its `$$` display blocks and its code are set aside. A writer that builds a Card in a
/// PowerShell double-quoted string loses `$A_I` (an unset variable) and leaves `当且仅当 <A_O$`: on
/// grossman2002integration trial 8 two titles of group 4 reached the archive that way. The count
/// is per line because two open table rows add up to an even body.
pub fn open_math(text: &str) -> bool {
    let text = without_images(text);
    let probe = FENCED.replace_all(&text, "");
    let probe = DISPLAY_MATH.replace_all(&probe, "");
    let probe = CODE.replace_all(&probe, "");
    probe.lines().any(|line| {
        let mut count = 0usize;
        let mut escaped = false;
        for c in line.chars() {
            if c == '$' && !escaped {
                count += 1;
            }
            escaped = c == '\\' && !escaped;
        }
        count % 2 == 1
    })
}

/// R22: whether a text breaks a `$$` display block, so the GUI shows its TeX raw or KaTeX refuses
/// it: a line inside the block that Markdown reads as a list item, a quote, a heading, a heading
/// underline or a blank line ends the block; a block is never closed; or a block holds a single
/// `$`. A formula that starts with a minus sign reached the archive this way on five Cards. It
/// also reads two faults that make KaTeX refuse a formula: a `\tag` argument, which is text mode,
/// that is not plain text outside its own `$…$` pair; and a backspace or form feed, which a JSON
/// escape leaves when it eats the backslash of `\bar` or `\frac`.
pub fn broken_display(text: &str) -> bool {
    let text = without_images(text);
    let probe = FENCED.replace_all(&text, "");
    let probe = CODE.replace_all(&probe, "");
    if probe.contains(['\u{8}', '\u{c}']) {
        return true;
    }
    let tag_text = |caps: &Captures| INLINE_MATH_PAIR.replace_all(&caps[1], "").into_owned();
    if DISPLAY_TAG.captures_iter(&probe).any(|caps| tag_text(&caps).contains(['^', '_', '$', '{', '}'])) {
        return true;
    }
    // A placeholder, not nothing: a tag on its own line must not leave a blank line.
    let probe = DISPLAY_TEXT_ARG.replace_all(&probe, "F");
    let mut open = false;
    for line in probe.lines() {
        if open && DISPLAY_CUT.is_match(line) {
            return true;
        }
        let mut chars = line.chars().peekable();
        let mut escaped = false;
        while let Some(c) = chars.next() {
            if c == '$' && !escaped {
                if chars.peek() == Some(&'$') {
                    chars.next();
                    open = !open;
                } else if open {
                    return true;
                }
            }
            escaped = c == '\\' && !escaped;
        }
    }
    open
}

/// The sentences of a line; formulas and Links split nothing.
pub(crate) fn split_sentences(line: &str) -> Vec<String> {
    let mut hidden = Vec::new();
    let masked = HIDE.replace_all(line, |caps: &Captures| {
        hidden.push(caps[0].to_string());
        format!("§{}§", hidden.len() - 1)
    });
    // Split after 。！？!? and at the spaces after a period.
    let chars = masked.chars().collect::<Vec<_>>();
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut index = 0;
    // A book title in 《…》 is one name: its own ? or ! ends no sentence.
    let mut in_title = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        current.push(ch);
        index += 1;
        if ch == '《' {
            in_title += 1;
        } else if ch == '》' {
            in_title = in_title.saturating_sub(1);
        } else if in_title > 0 {
        } else if matches!(ch, '。' | '！' | '？' | '!' | '?') {
            parts.push(std::mem::take(&mut current));
        } else if ch == '.' && chars.get(index).is_some_and(|next| next.is_whitespace()) {
            parts.push(std::mem::take(&mut current));
            while chars.get(index).is_some_and(|next| next.is_whitespace()) {
                index += 1;
            }
        }
    }
    parts.push(current);
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(|part| {
            HIDDEN
                .replace_all(part, |caps: &Captures| {
                    caps[1]
                        .parse::<usize>()
                        .ok()
                        .and_then(|at| hidden.get(at))
                        .cloned()
                        .unwrap_or_default()
                })
                .into_owned()
        })
        .collect()
}

/// A `被` that names no actor: not 被告, 被保险, 被动, 被子, fixed mathematical/econometric nouns
/// (被估计量, 被解释变量, 被排除工具变量, 被积函数, 被乘数, 被除数, 被减数, 被开方数),
/// or a party (被收购方).
pub(crate) fn passive(plain: &str) -> bool {
    let is_cjk = |ch: char| {
        ('\u{3400}'..='\u{9FFF}').contains(&ch) || ('\u{F900}'..='\u{FAFF}').contains(&ch)
    };
    plain.match_indices('被').any(|(at, _)| {
        let rest = &plain[at + '被'.len_utf8()..];
        if [
            "告",
            "保险",
            "动",
            "子",
            "估计量",
            "解释变量",
            "排除工具变量",
            "积函数",
            "乘数",
            "除数",
            "减数",
            "开方数",
        ]
        .iter()
        .any(|word| rest.starts_with(word))
        {
            return false;
        }
        let next = rest.chars().take(3).collect::<Vec<_>>();
        let party =
            |n: usize| next.len() > n && next[..n].iter().all(|ch| is_cjk(*ch)) && next[n] == '方';
        !(party(1) || party(2))
    })
}

// --- the term table ---------------------------------------------------------------------------

pub(crate) type Terms = Vec<(String, Vec<String>)>;

/// The cells of one term-table row: `(术语, 不用, 意思, 首次定义)`. `None` for the header, the
/// rule, or a line that is not a row. `不用` keeps R6's split (`、,，/`), its trim of the marks
/// the table allows, and its drop of the words that mean "none" (`—`, `无`).
/// Split a rejected-term cell on `、`, `,`, `，`, and `/`. Keep an unspaced slash
/// between ASCII alphanumeric characters, as in `1/n` or `GDP/GNP`.
fn split_avoid_cell(cell: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = cell.char_indices().collect();
    let mut parts = Vec::new();
    let mut start = 0usize;
    for (idx, &(byte_pos, ch)) in chars.iter().enumerate() {
        let is_sep = match ch {
            '、' | ',' | '，' => true,
            '/' => {
                let prev_alnum = idx > 0 && chars[idx - 1].1.is_ascii_alphanumeric();
                let next_alnum = idx + 1 < chars.len() && chars[idx + 1].1.is_ascii_alphanumeric();
                !(prev_alnum && next_alnum)
            }
            _ => false,
        };
        if is_sep {
            parts.push(&cell[start..byte_pos]);
            start = byte_pos + ch.len_utf8();
        }
    }
    parts.push(&cell[start..]);
    parts
        .into_iter()
        .map(|word| word.trim_matches(&[' ', '`', '“', '”'][..]))
        .filter(|word| !word.is_empty() && !AVOID_NONE.is_match(word))
        .map(str::to_string)
        .collect()
}

pub(crate) fn term_cells(t: &str) -> Option<(String, Vec<String>, String, String)> {
    let cells = t
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect::<Vec<_>>();
    if cells.len() < 2 || TABLE_RULE.is_match(cells[0]) || ps_eq(cells[0], "术语") {
        return None;
    }
    let avoid = split_avoid_cell(cells[1]);
    Some((
        cells[0].to_string(),
        avoid,
        cells.get(2).map(|cell| cell.to_string()).unwrap_or_default(),
        cells.get(3).map(|cell| cell.to_string()).unwrap_or_default(),
    ))
}

/// One row of a book's term table: the four columns `术语 | 不用 | 意思 | 首次定义`
/// (docs/luhmann-comparison-implementation-design.md D063). The digest reads the meanings
/// and definition locations beside the term and its rejected words; R6 still reads only the
/// first two columns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TermRow {
    /// `术语`: the preferred word of the book.
    pub term: String,
    /// `不用`: the words the book rejects for this term (its own naming evidence).
    pub avoid: Vec<String>,
    /// `意思`: the meaning the book gives the term.
    pub meaning: String,
    /// `首次定义`: where the book first defines it (`§2.1`).
    pub defined: String,
}

/// The term table of one book Card, with all four columns (D063). The digest uses this to
/// read a book's naming evidence; it applies the same row parse R6 applies, so the two never
/// disagree about what a row says. The table ends at the first line that is not a row once a
/// row has been read; a later row that names the same term (case ignored) replaces the earlier
/// one, as R6's ordered hashtable does.
pub fn term_table(body: &str) -> Vec<TermRow> {
    term_rows(body, true)
}

/// Every parsed row of one book Card's term table in source order, before the compatibility
/// reader's case-insensitive replacement (S08, #150; design 9.3). A publisher that allocates one
/// head per row reads this, so the reader that folds a row away for R6 never hides a row that
/// needs its own Card. The name kept for a row is exactly its table cell: no normalization,
/// case folding, or qualifier removal happens here.
pub fn term_rows_raw(body: &str) -> Vec<TermRow> {
    term_rows(body, false)
}

/// One ambiguous group of raw term-table rows: rows whose names are the same exactly or after
/// case folding (the compatibility reader's [`key`]), so it would fold them into one row while
/// they need one decision before publication (S08, #150; design 9.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TermRowDuplicate {
    /// The first spelling seen for the group.
    pub term: String,
    /// Every row's exact spelling, in source order.
    pub spellings: Vec<String>,
    /// The 1-based row numbers of the raw table.
    pub rows: Vec<usize>,
}

/// The raw rows the compatibility reader cannot keep apart: an exact or case-equivalent name in
/// more than one row. Empty when every row names its own term.
pub fn term_row_duplicates(body: &str) -> Vec<TermRowDuplicate> {
    let mut groups: Vec<TermRowDuplicate> = Vec::new();
    for (index, row) in term_rows_raw(body).into_iter().enumerate() {
        match groups
            .iter_mut()
            .find(|group| key(&group.term) == key(&row.term))
        {
            Some(group) => {
                group.spellings.push(row.term);
                group.rows.push(index + 1);
            }
            None => groups.push(TermRowDuplicate {
                term: row.term.clone(),
                spellings: vec![row.term],
                rows: vec![index + 1],
            }),
        }
    }
    groups.retain(|group| group.spellings.len() > 1);
    groups
}

fn term_rows(body: &str, compatibility: bool) -> Vec<TermRow> {
    let projected = without_images(body);
    let mut rows: Vec<TermRow> = Vec::new();
    // Each kept row's folded name, so a repeat finds the row it replaces in one step (#249).
    let mut kept: HashMap<String, usize> = HashMap::new();
    let mut in_table = false;
    for (raw, line) in body.lines().zip(projected.lines()) {
        if line.trim().is_empty() && !raw.trim().is_empty() {
            continue;
        }
        if line.contains("术语表") || line.contains("统一用语") {
            in_table = true;
            continue;
        }
        if !in_table {
            continue;
        }
        let t = line.trim();
        if t.is_empty() || !culture_starts_with(t, "|") {
            if rows.is_empty() {
                continue;
            }
            break;
        }
        let Some((term, avoid, meaning, defined)) = term_cells(t) else { continue };
        let row = TermRow { term, avoid, meaning, defined };
        if compatibility {
            match kept.entry(key(&row.term)) {
                Entry::Occupied(at) => rows[*at.get()] = row,
                Entry::Vacant(slot) => {
                    slot.insert(rows.len());
                    rows.push(row);
                }
            }
        } else {
            rows.push(row);
        }
    }
    rows
}

/// The term table under a line that holds `术语表`: the term, and the words not to use.
pub(crate) fn read_terms(body: &str) -> Terms {
    let projected = without_images(body);
    let mut terms: Terms = Vec::new();
    let mut kept: HashMap<String, usize> = HashMap::new();
    let mut in_table = false;
    for (raw, line) in body.lines().zip(projected.lines()) {
        if line.trim().is_empty() && !raw.trim().is_empty() {
            continue;
        }
        if line.contains("术语表") || line.contains("统一用语") {
            in_table = true;
            continue;
        }
        if !in_table {
            continue;
        }
        let t = line.trim();
        if t.is_empty() || !culture_starts_with(t, "|") {
            if terms.is_empty() {
                continue;
            }
            break;
        }
        let Some((term, avoid, _, _)) = term_cells(t) else { continue };
        if avoid.is_empty() {
            continue;
        }
        // An ordered hashtable: a term that differs only in case replaces the earlier one.
        match kept.entry(key(&term)) {
            Entry::Occupied(at) => terms[*at.get()] = (term, avoid),
            Entry::Vacant(slot) => {
                slot.insert(terms.len());
                terms.push((term, avoid));
            }
        }
    }
    terms
}

// --- Link macros (design 10.1, S10 / #151) ----------------------------------------------------

/// The lexical form of one Link macro: an ordinary Link, or a Term link whose `label@` prefix is
/// the word in the sentence that a Term Card defines.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum LinkForm {
    Ordinary,
    Term,
}

/// The longest Term name, and the same limit a Term-link label gets: Unicode scalar values, one
/// line (design 9.1; used by the root's name parser and by [`parse_links`]).
pub const MAX_TERM_NAME: usize = 40;

/// One Link macro outside literal code (and, for a Term link, outside math), with its UTF-8 byte
/// ranges into the scanned text: the whole macro, the address alone, and the label a Term link
/// adds. The label is the only optional part.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkOccurrence<'a> {
    pub target: &'a str,
    pub label: Option<&'a str>,
    pub form: LinkForm,
    pub macro_range: Range<usize>,
    pub target_range: Range<usize>,
    pub label_range: Option<Range<usize>>,
}

/// Why the strict lexical Link scan refused a body. The first two keep the root Link parser's
/// long-standing message; the last two are the Term grammar's own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkFault {
    /// A `[[` outside code with no closing `]]`.
    UnclosedMacro,
    /// A `]]` outside code with no opening `[[`.
    StrayMacroEnd,
    /// A Term label that is empty, longer than [`MAX_TERM_NAME`], or spans lines.
    LabelLength,
    /// More than one `@`: exactly one separates the label and the address.
    SecondSeparator,
}

impl LinkFault {
    pub fn message(self) -> &'static str {
        match self {
            LinkFault::UnclosedMacro | LinkFault::StrayMacroEnd => "invalid link macro",
            LinkFault::LabelLength => {
                "invalid Term link label: 1-40 characters on one line"
            }
            LinkFault::SecondSeparator => {
                "invalid Term link macro: one `@` separates the label and the address"
            }
        }
    }
}

impl std::fmt::Display for LinkFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for LinkFault {}

/// A refused Link macro with the UTF-8 byte offset of the macro that stopped the strict scan
/// (design 13.3, R0369): a deterministic prose editor names the exact span a Card must repair
/// instead of guessing its intent. [`parse_links`] keeps the byte-free error old callers read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LinkFaultAt {
    pub fault: LinkFault,
    /// The byte offset of the refused macro: its opening `[[` (or the stray `]]`).
    pub at: usize,
}

impl std::fmt::Display for LinkFaultAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.fault.message(), self.at)
    }
}

impl std::error::Error for LinkFaultAt {}

/// Every Link macro outside Markdown code, valid or not; it never fails. A Term-like macro inside
/// inline or display math is literal, so it is no occurrence; an ordinary macro there is still an
/// ordinary Link, as it always was (R0254).
pub fn link_occurrences(text: &str) -> Vec<LinkOccurrence<'_>> {
    scan_links(text, false).unwrap_or_default()
}

/// The strict lexical scan of one body: the macro shape, the Term label grammar, and the code and
/// math exclusion of [`link_occurrences`], refusing a macro without its closing delimiter, a
/// stray `]]`, and a malformed Term label. The address grammar and the target lifecycle stay in
/// the root's Link wrapper, which owns them.
pub fn parse_links(text: &str) -> Result<Vec<LinkOccurrence<'_>>, LinkFault> {
    scan_links(text, true).map_err(|refused| refused.fault)
}

/// [`parse_links`] with the refused macro's byte offset, so a deterministic editor can name the
/// line a Card must repair (S22, #160).
pub fn parse_links_at(text: &str) -> Result<Vec<LinkOccurrence<'_>>, LinkFaultAt> {
    scan_links(text, true)
}

impl LinkOccurrence<'_> {
    /// Whether this occurrence is a syntactically valid Term-link macro (R0269, S12 / #154): a
    /// `label@address` shape the strict lexical scan accepts — one nonempty label of at most
    /// [`MAX_TERM_NAME`] scalar values on one line, and one nonempty address without a second `@`.
    /// Target resolution is not part of this decision, so projection never consults the archive.
    pub fn is_valid_term_macro(&self) -> bool {
        self.form == LinkForm::Term
            && self.label.is_some_and(|label| {
                !label.is_empty()
                    && label.chars().count() <= MAX_TERM_NAME
                    && !label.contains(['\n', '\r'])
            })
            && !self.target.is_empty()
            && !self.target.contains('@')
    }
}

/// R0269 (design 10.4, 13.3): replace every syntactically valid Term-link macro outside literal
/// syntax by its label, and keep every other byte as authored. This is the one visible-text
/// projection the language and size checks, the Literature scope, the statement comparison and the
/// optional label-only reads share. It is lexical: it strips a Term use even when its target is
/// missing or retyped, strips no ordinary Link, and leaves a malformed Term-like macro untouched
/// for the strict Link scan to refuse.
pub fn strip_term_links(text: &str) -> String {
    let occurrences = link_occurrences(text);
    if !occurrences
        .iter()
        .any(LinkOccurrence::is_valid_term_macro)
    {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut offset = 0;
    for occurrence in occurrences {
        if !occurrence.is_valid_term_macro() {
            continue;
        }
        out.push_str(&text[offset..occurrence.macro_range.start]);
        out.push_str(occurrence.label.unwrap_or_default());
        offset = occurrence.macro_range.end;
    }
    out.push_str(&text[offset..]);
    out
}

fn scan_links(text: &str, strict: bool) -> Result<Vec<LinkOccurrence<'_>>, LinkFaultAt> {
    let code = code_ranges(text);
    let math = math_ranges_in(text, &code);
    let in_code = |index| range_at(&code, index);
    let in_math = |index| range_at(&math, index).is_some();
    let mut occurrences = Vec::new();
    let mut offset = 0;
    while let Some(start_relative) = text[offset..].find("[[") {
        let start = offset + start_relative;
        if let Some(range) = in_code(start) {
            offset = range.end;
            continue;
        }
        let content_start = start + 2;
        let Some(end_relative) = text[content_start..].find("]]") else {
            if strict {
                return Err(LinkFaultAt {
                    fault: LinkFault::UnclosedMacro,
                    at: start,
                });
            }
            break;
        };
        let content_end = content_start + end_relative;
        let content = &text[content_start..content_end];
        let macro_end = content_end + 2;
        // A `label@address` shape inside a formula is a literal example, not a Term use.
        if content.contains('@') && in_math(start) {
            offset = macro_end;
            continue;
        }
        // `@@name` is the identified-batch reference: publication's placeholder for a Card that
        // has no address yet (design 12.5). Its macro is an ordinary Link whose target is the
        // reference, never a Term link with an empty label, so a draft's continuation part can
        // name the head it will be created under and still pass the check that reads it.
        if content.starts_with("@@") {
            occurrences.push(LinkOccurrence {
                target: content,
                label: None,
                form: LinkForm::Ordinary,
                macro_range: start..macro_end,
                target_range: content_start..content_end,
                label_range: None,
            });
            offset = macro_end;
            continue;
        }
        let occurrence = match content.find('@') {
            Some(at) => {
                let label = &content[..at];
                let target = &content[at + 1..];
                if strict {
                    if target.contains('@') {
                        return Err(LinkFaultAt {
                            fault: LinkFault::SecondSeparator,
                            at: start,
                        });
                    }
                    if label.is_empty()
                        || label.chars().count() > MAX_TERM_NAME
                        || label.contains(['\n', '\r'])
                    {
                        return Err(LinkFaultAt {
                            fault: LinkFault::LabelLength,
                            at: start,
                        });
                    }
                }
                LinkOccurrence {
                    target,
                    label: Some(label),
                    form: LinkForm::Term,
                    macro_range: start..macro_end,
                    target_range: content_start + at + 1..content_end,
                    label_range: Some(content_start..content_start + at),
                }
            }
            None => LinkOccurrence {
                target: content,
                label: None,
                form: LinkForm::Ordinary,
                macro_range: start..macro_end,
                target_range: content_start..content_end,
                label_range: None,
            },
        };
        occurrences.push(occurrence);
        offset = macro_end;
    }
    if strict {
        let mut tail = offset;
        while let Some(relative) = text[tail..].find("]]") {
            let index = tail + relative;
            match in_code(index) {
                Some(range) => tail = range.end.max(index + 1),
                None => {
                    return Err(LinkFaultAt {
                        fault: LinkFault::StrayMacroEnd,
                        at: index,
                    });
                }
            }
        }
    }
    Ok(occurrences)
}

/// These scanners produce sorted, disjoint ranges, so their ends are sorted as well.
fn range_at(ranges: &[Range<usize>], index: usize) -> Option<&Range<usize>> {
    ranges
        .get(ranges.partition_point(|range| range.end <= index))
        .filter(|range| range.contains(&index))
}

/// Byte ranges of fenced code blocks and inline code spans in Markdown text. Analysis of either
/// needs them: they are literal, so no Link macro or term match lives there.
pub fn code_ranges(text: &str) -> Vec<Range<usize>> {
    let (mut fenced, inline) = scan_code(text);
    fenced.extend(inline);
    fenced.sort_by_key(|range| range.start);
    fenced
}

/// Byte ranges of fenced code blocks, each from its opening fence line through its closing fence
/// line.
pub fn fenced_code_ranges(text: &str) -> Vec<Range<usize>> {
    scan_code(text).0
}

/// Byte ranges of inline (`$...$`) and display (`$$...$$`) math. A Term-like macro inside one is
/// literal (R0254); the span syntax is the one the prose projection above reads. A dollar sign
/// inside Markdown code opens no math: code is literal too. A deterministic prose editor that must
/// protect formulas reads the same spans (S22, #160; design 13.4).
pub fn math_ranges(text: &str) -> Vec<Range<usize>> {
    math_ranges_in(text, &code_ranges(text))
}

fn is_escaped(bytes: &[u8], index: usize) -> bool {
    let mut backslashes = 0usize;
    let mut i = index;
    while i > 0 && bytes[i - 1] == b'\\' {
        backslashes += 1;
        i -= 1;
    }
    backslashes % 2 == 1
}

/// [`math_ranges`] over an already-computed code set, so one scan can share its code ranges.
fn math_ranges_in(text: &str, code: &[Range<usize>]) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let in_code = |index| range_at(code, index).is_some();
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'$' || in_code(index) || is_escaped(bytes, index) {
            index += 1;
            continue;
        }
        if bytes.get(index + 1) == Some(&b'$') {
            let mut search = index + 2;
            let mut close = None;
            while search + 1 < bytes.len() {
                if bytes[search] == b'$'
                    && bytes[search + 1] == b'$'
                    && !in_code(search)
                    && !is_escaped(bytes, search)
                {
                    close = Some(search);
                    break;
                }
                search += 1;
            }
            match close {
                Some(close) => {
                    ranges.push(index..close + 2);
                    index = close + 2;
                }
                None => index += 2,
            }
            continue;
        }
        let mut search = index + 1;
        let mut close = None;
        while search < bytes.len() && bytes[search] != b'\n' {
            if in_code(search) {
                break;
            }
            if bytes[search] == b'$' && !is_escaped(bytes, search) {
                if bytes.get(search + 1) == Some(&b'$') {
                    break;
                }
                if search > index + 1 {
                    close = Some(search);
                }
                break;
            }
            search += 1;
        }
        match close {
            Some(close) => {
                ranges.push(index..close + 1);
                index = close + 1;
            }
            None => index += 1,
        }
    }
    ranges
}

/// Byte ranges of `\(...\)` (inline) and `\[...\]` (display) TeX math spans outside code and
/// dollar math, matching `src/gui.rs`'s `normalize_math_delimiters`. Each tuple is `(range, is_display)`.
fn latex_delimiter_ranges_in(
    text: &str,
    code: &[Range<usize>],
    dollar_math: &[Range<usize>],
) -> Vec<(Range<usize>, bool)> {
    if !text.contains("\\(") && !text.contains("\\[") {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let excluded = |index: usize| {
        code.iter().any(|r| r.contains(&index)) || dollar_math.iter().any(|r| r.contains(&index))
    };
    let mut ranges = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if excluded(i) {
            i += 1;
            continue;
        }
        if bytes[i] == b'\\' && !is_escaped(bytes, i) {
            let (close_pat, is_display) = match bytes[i + 1] {
                b'(' => (b"\\)", false),
                b'[' => (b"\\]", true),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let inner_start = i + 2;
            let mut search = inner_start;
            let mut found = None;
            while search + 1 < bytes.len() {
                if !is_display && bytes[search] == b'\n' {
                    break;
                }
                if excluded(search) {
                    break;
                }
                if bytes[search] == close_pat[0]
                    && bytes[search + 1] == close_pat[1]
                    && !is_escaped(bytes, search)
                {
                    found = Some(search + 2);
                    break;
                }
                search += 1;
            }
            if let Some(end) = found {
                ranges.push((i..end, is_display));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    ranges
}

/// R22 / T10: return every `\tag{...}` / `\tag*{...}` occurrence found inside an inline math span
/// (`$...$` or `\(...\)`), outside display blocks (`$$...$$`, `\[...\]`) and Markdown code.
/// KaTeX allows `\tag` only in display mode.
pub fn inline_tag_in_math(text: &str) -> Vec<String> {
    if !text.contains("\\tag") {
        return Vec::new();
    }
    let projected = without_images(text);
    let text = projected.as_ref();
    let code = code_ranges(text);
    let dollar_math = math_ranges_in(text, &code);
    let latex_math = latex_delimiter_ranges_in(text, &code, &dollar_math);
    let mut inline_spans: Vec<Range<usize>> = dollar_math
        .into_iter()
        .filter(|r| !text[r.clone()].starts_with("$$"))
        .collect();
    for (range, is_display) in latex_math {
        if !is_display {
            inline_spans.push(range);
        }
    }
    inline_spans.sort_by_key(|r| r.start);
    let mut out = Vec::new();
    for span in inline_spans {
        let slice = &text[span];
        for m in DISPLAY_TAG.find_iter(slice) {
            out.push(m.as_str().to_string());
        }
    }
    out
}

/// Sorted list of unambiguous TeX math control words that should never appear bare in prose
/// outside `$...$` / `$$...$$` / `\(...\)` / `\[...\]` or Markdown code.
const TEX_MATH_COMMANDS: &[&str] = &[
    "Delta",
    "Gamma",
    "Lambda",
    "Leftarrow",
    "Leftrightarrow",
    "Omega",
    "Phi",
    "Pi",
    "Psi",
    "Rightarrow",
    "Sigma",
    "Theta",
    "Upsilon",
    "Xi",
    "alpha",
    "approx",
    "bar",
    "begin",
    "beta",
    "boldsymbol",
    "cap",
    "cdot",
    "cdots",
    "chi",
    "cup",
    "ddot",
    "delta",
    "dfrac",
    "dot",
    "dots",
    "ell",
    "emptyset",
    "end",
    "epsilon",
    "equiv",
    "eta",
    "exists",
    "forall",
    "frac",
    "gamma",
    "ge",
    "geq",
    "hat",
    "hbar",
    "iff",
    "in",
    "infty",
    "int",
    "iota",
    "kappa",
    "lambda",
    "ldots",
    "le",
    "left",
    "leftarrow",
    "leftrightarrow",
    "leq",
    "mapsto",
    "mathbb",
    "mathbf",
    "mathcal",
    "mathrm",
    "mp",
    "mu",
    "nabla",
    "neq",
    "notin",
    "nu",
    "omega",
    "operatorname",
    "overline",
    "partial",
    "phi",
    "pi",
    "pm",
    "prod",
    "propto",
    "psi",
    "rho",
    "right",
    "rightarrow",
    "setminus",
    "sigma",
    "sim",
    "simeq",
    "sqrt",
    "subset",
    "subseteq",
    "sum",
    "supset",
    "supseteq",
    "tag",
    "tau",
    "tfrac",
    "theta",
    "tilde",
    "times",
    "to",
    "underline",
    "upsilon",
    "varepsilon",
    "varnothing",
    "varphi",
    "varpi",
    "varrho",
    "varsigma",
    "vartheta",
    "vec",
    "widehat",
    "widetilde",
    "xi",
    "zeta",
];

pattern!(
    BRACED_SCRIPT,
    r"(?:[A-Za-z0-9]{1,12}|[\)\]\}])(?:_|\^)\{[A-Za-z0-9,+\-\s\\\.=\(\)'′*]+\}"
);
pattern!(HTML_COMMENT, r"<!--[\s\S]*?-->");

pattern!(CHART_TAG, r#"(?s)<!--.*?-->|<[a-zA-Z][\w:-]*(?:[^<>"']|"[^"]*"|'[^']*')*>"#);
pattern!(CHART_ATTR, r#"\s+([^\s=<>/'"]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|[^\s>]+))?"#);

/// Quoted `data-zt` values in HTML tags, excluding comments and text inside another attribute.
/// The caller decides where Markdown permits a chart target.
pub fn chart_attribute_target_ranges(body: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    CHART_TAG
        .find_iter(body)
        .filter(|tag| !tag.as_str().starts_with("<!--"))
        .flat_map(|tag| {
            CHART_ATTR.captures_iter(tag.as_str()).filter_map(move |attr| {
                if &attr[1] != "data-zt" {
                    return None;
                }
                let target = attr.get(2).or_else(|| attr.get(3))?;
                (!target.is_empty()).then(|| tag.start() + target.start()..tag.start() + target.end())
            })
        })
}

/// Strip Markdown link destinations `[label](dest)` while preserving visible `label` text.
fn strip_markdown_link_dests(text: &str) -> String {
    if !text.contains("](") {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b']' && bytes.get(i + 1) == Some(&b'(') {
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < bytes.len() && bytes[j] != b'\n' {
                match bytes[j] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if depth == 0 && j < bytes.len() {
                out.push(']');
                out.push(' ');
                i = j + 1;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Remove code blocks/spans, math spans (`$...$`, `$$...$$`, `\(...\)`, `\[...\]`), HTML comments,
/// ordinary `[[...]]` Links, and Markdown link destinations while preserving visible Term labels
/// and Markdown link labels.
pub fn strip_math_and_code(text: &str) -> String {
    let code = code_ranges(text);
    let dollar_math = math_ranges_in(text, &code);
    let latex_math = latex_delimiter_ranges_in(text, &code, &dollar_math);
    let mut masked: Vec<Range<usize>> = Vec::with_capacity(code.len() + dollar_math.len() + latex_math.len());
    masked.extend(code);
    masked.extend(dollar_math);
    masked.extend(latex_math.into_iter().map(|(r, _)| r));
    masked.sort_by_key(|r| (r.start, r.end));

    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for range in masked {
        if range.start > cursor {
            out.push_str(&text[cursor..range.start]);
        }
        if range.end > cursor {
            out.push(' ');
            cursor = range.end;
        }
    }
    if cursor < text.len() {
        out.push_str(&text[cursor..]);
    }
    let out = HTML_COMMENT.replace_all(&out, " ");
    let out = strip_term_links(&out);
    let out = LINK.replace_all(&out, " ");
    strip_markdown_link_dests(&out)
}

/// Whether byte offset `at` sits inside a Windows drive path token such as `C:\in\alpha`.
fn in_windows_drive_path(bytes: &[u8], at: usize) -> bool {
    let mut i = at;
    while i > 0 {
        let b = bytes[i - 1];
        if b == b':' && i >= 2 && bytes[i - 2].is_ascii_alphabetic() {
            let before_drive = i.checked_sub(3).map(|k| bytes[k]);
            return before_drive.is_none_or(|c| !c.is_ascii_alphanumeric());
        }
        if b.is_ascii_alphanumeric() || matches!(b, b'\\' | b'_' | b'-' | b'.') {
            i -= 1;
        } else {
            break;
        }
    }
    false
}

/// R22 / T10: return every bare LaTeX command or braced TeX sub/superscript found in prose
/// outside math delimiters and Markdown code.
pub fn bare_latex_in_prose(text: &str) -> Vec<String> {
    if !text.contains('\\') && !text.contains('{') {
        return Vec::new();
    }
    let text = without_images(text);
    let prose = strip_math_and_code(&text);
    let bytes = prose.as_bytes();
    let mut hits: Vec<(usize, usize, String)> = Vec::new();

    // 1. Braced TeX sub/superscripts: `q_{ijt}`, `Cluster_{i,c}`, `2^{17}`, `X_t^{4\setminus i}`.
    if prose.contains('{') && (prose.contains('_') || prose.contains('^')) {
        for m in BRACED_SCRIPT.find_iter(&prose) {
            let mut start = m.start();
            let end = m.end();
            let s = m.as_str();
            if in_windows_drive_path(bytes, start) {
                continue;
            }
            let first = s.as_bytes()[0];
            if first.is_ascii_alphanumeric() && start > 0 {
                let prev = bytes[start - 1];
                if prev.is_ascii_alphanumeric() {
                    continue;
                }
                let is_caret = s.contains("^{");
                let is_under = s.contains("_{");
                if (prev == b'_' && is_caret) || (prev == b'^' && is_under) {
                    let mut k = start - 1;
                    while k > 0 && bytes[k - 1].is_ascii_alphanumeric() {
                        k -= 1;
                    }
                    if k < start - 1 && (k == 0 || !bytes[k - 1].is_ascii_alphanumeric()) {
                        start = k;
                    }
                } else if prev == b'_' || prev == b'\\' {
                    continue;
                }
            }
            hits.push((start, end, prose[start..end].to_string()));
        }
    }

    // 2. Unambiguous TeX math commands: `\pi`, `\in`, `\frac`, `\bar`, `\mathcal`, ...
    if prose.contains('\\') {
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'\\' {
                if is_escaped(bytes, i) || in_windows_drive_path(bytes, i) {
                    i += 1;
                    continue;
                }
                let mut j = i + 1;
                while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                    j += 1;
                }
                if j > i + 1 {
                    let cmd = &prose[i + 1..j];
                    if TEX_MATH_COMMANDS.binary_search(&cmd).is_ok() {
                        let covered = hits.iter().any(|(hs, he, _)| *hs <= i && j <= *he);
                        if !covered {
                            hits.push((i, j, prose[i..j].to_string()));
                        }
                    }
                    i = j;
                    continue;
                }
            }
            i += 1;
        }
    }

    hits.sort_by_key(|(s, e, _)| (*s, *e));
    hits.into_iter().map(|(_, _, token)| token).collect()
}

fn scan_code(text: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let mut ranges = Vec::new();
    let mut inline = Vec::new();
    let mut fence: Option<(u8, usize, usize)> = None;
    let mut prose_start = 0;
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let line_end = line_start + line.len();
        let content = line.trim_end_matches(['\n', '\r']);
        let indent = content.len() - content.trim_start_matches(' ').len();
        let trimmed = &content[indent..];
        let run = |ch: u8| trimmed.bytes().take_while(|byte| *byte == ch).count();
        match fence {
            None if indent <= 3 && (run(b'`') >= 3 || run(b'~') >= 3) => {
                let ch = trimmed.as_bytes()[0];
                inline_code_ranges(text, prose_start..line_start, &mut inline);
                fence = Some((ch, run(ch), line_start));
            }
            Some((ch, count, start))
                if indent <= 3 && run(ch) >= count && trimmed[run(ch)..].trim().is_empty() =>
            {
                ranges.push(start..line_end);
                fence = None;
                prose_start = line_end;
            }
            _ => {}
        }
        line_start = line_end;
    }
    match fence {
        Some((_, _, start)) => ranges.push(start..text.len()),
        None => inline_code_ranges(text, prose_start..text.len(), &mut inline),
    }
    (ranges, inline)
}

fn inline_code_ranges(text: &str, within: Range<usize>, ranges: &mut Vec<Range<usize>>) {
    let bytes = text.as_bytes();
    let run_at = |index: usize| {
        bytes[index..within.end]
            .iter()
            .take_while(|byte| **byte == b'`')
            .count()
    };
    let mut index = within.start;
    while index < within.end {
        if bytes[index] != b'`' {
            index += 1;
            continue;
        }
        let open = run_at(index);
        let mut search = index + open;
        let mut close = None;
        while search < within.end {
            if bytes[search] == b'`' {
                let run = run_at(search);
                if run == open {
                    close = Some(search + run);
                    break;
                }
                search += run;
            } else {
                search += 1;
            }
        }
        match close {
            Some(end) => {
                ranges.push(index..end);
                index = end;
            }
            None => index += open,
        }
    }
}

// --- the checks -------------------------------------------------------------------------------

/// One title projection of the Workspace context: a read-only comparison row.
#[derive(Clone, Debug)]
pub(crate) struct TitleRow {
    pub(crate) address: String,
    pub(crate) title: String,
    pub(crate) workspace: String,
    /// A restatement entry is navigation: its title is not a substantive claim, so it is neither
    /// checked nor offered as a duplicate-title candidate (§4.5, D086).
    pub(crate) restatement: bool,
}

/// The Workspace title context I6 compares with (D135): rows of one bulk title
/// projection, never an edit target. `complete` is false when the reader could not
/// supply the whole Workspace, so no run claims a Workspace-wide check from one tree.
/// `supplied` is false only when no context was passed at all; that documented mode
/// compares the entries the run holds and makes no Workspace-wide claim.
#[derive(Clone, Debug, Default)]
pub struct TitleContext {
    pub(crate) titles: Vec<TitleRow>,
    pub(crate) complete: bool,
    pub(crate) supplied: bool,
}

impl TitleContext {
    /// The context of one `export_titles` answer (or its rows).
    pub fn from_titles(titles: &[Value]) -> Self {
        let mut rows = Vec::new();
        for row in titles {
            let address = text(prop(row, "address"));
            if address.is_empty() {
                continue;
            }
            rows.push(TitleRow {
                address,
                title: text(prop(row, "title")),
                workspace: text(prop(row, "workspace")),
                restatement: text(prop(row, "restatement")).eq_ignore_ascii_case("true"),
            });
        }
        Self { titles: rows, complete: true, supplied: true }
    }

    /// The context of a `--json` bundle's `context` object: the envelope the CLI
    /// adapter reads, so only the `cli` build needs it.
    #[cfg(feature = "cli")]
    pub(crate) fn from_json(context: &Value) -> Self {
        let rows = context["titles"].as_array().cloned().unwrap_or_default();
        let mut parsed = Self::from_titles(&rows);
        parsed.complete = context["complete"] == true;
        parsed
    }
}

/// The Links and the list lines of a Card's `## 同述入口` section (§4.5, D084): the navigation
/// references an accepted restatement entry writes. A heading inside a code fence opens nothing.
pub(crate) fn entry_section(body: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut inside = false;
    let mut fenced = false;
    let mut entry_links: Vec<String> = Vec::new();
    let mut outside_links: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for raw in body.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if let Some(heading) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("### "))
        {
            inside = heading.trim() == "同述入口";
            continue;
        }
        for caps in LINK_TARGET.captures_iter(trimmed) {
            let target = caps[1].trim().to_string();
            let known = if inside { &mut entry_links } else { &mut outside_links };
            if !target.is_empty() && !known.iter().any(|seen| ps_eq(seen, &target)) {
                known.push(target);
            }
        }
        if inside && LIST_LINE.is_match(trimmed) {
            lines.push(LIST_LINE.replace(trimmed, "").into_owned());
        }
    }
    (entry_links, lines, outside_links)
}

pub(crate) static LIST_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[-*+]|\d+[.)])\s+").unwrap());
/// A source line or a place in the book: a Literature Card (`hart1995firms`)
/// or an anchor (`hart1995firms/4`). Topic trees are numbered, so `12/3` is no anchor.
pub(crate) fn book_place(target: &str) -> bool {
    BOOK_CARD.is_match(target) || BOOK_ANCHOR.is_match(target)
}

/// The Literature tree a Link target names: the Citation key of a book Card or
/// of one of its anchors. A Topic address names no Literature tree. The write
/// gate uses the same definition to name the book a proposed Card belongs to.
pub fn literature_tree(target: &str) -> Option<String> {
    if BOOK_ANCHOR.is_match(target) {
        return target.split_once('/').map(|(key, _)| key.to_string());
    }
    BOOK_CARD.is_match(target).then(|| target.to_string())
}

/// A Link that 引出 announces in its sentence: it points the other way.
pub(crate) fn leads_to(body: &str, target: &str) -> bool {
    let link = format!("[[{target}]]");
    body.match_indices(&link).any(|(at, _)| {
        let start = body[..at]
            .char_indices()
            .rev()
            .find(|(_, ch)| matches!(ch, '。' | '！' | '？' | '!' | '?' | '；' | ';' | '\n'))
            .map_or(0, |(index, ch)| index + ch.len_utf8());
        body[start..at].contains("引出")
    })
}

/// Character bigrams of a title without formulas and Links.
pub(crate) fn bigrams(title: &str) -> HashSet<String> {
    let plain = PLACEHOLDERS.replace_all(&plain(title), "").into_owned();
    let chars = NOT_LETTER_OR_NUMBER
        .replace_all(&plain, "")
        .chars()
        .collect::<Vec<_>>();
    chars.windows(2).map(|pair| pair.iter().collect()).collect()
}

pub(crate) fn similarity(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a.iter().filter(|bigram| b.contains(*bigram)).count();
    2.0 * common as f64 / (a.len() + b.len()) as f64
}

/// I6's near-title threshold (D129): the Dice coefficient of the two bigram sets.
pub const TITLE_SIMILARITY: f64 = 0.8;

/// A title's identity for an exact or near pair report (D361): its letters and digits, lower
/// cased, so case, spacing and punctuation never split two spellings of one title. The audit
/// and the checker read one normalization, so a report never introduces a second title rule.
pub fn title_key(title: &str) -> String {
    let plain = PLACEHOLDERS.replace_all(&plain(title), "").into_owned();
    NOT_LETTER_OR_NUMBER.replace_all(&plain, "").to_lowercase()
}

/// The bigrams of a title, as the checker's I6 compares them: for a candidate index in a
/// report so that a near-title scan is not a pairwise scan of the whole archive.
pub fn title_bigrams(title: &str) -> HashSet<String> {
    bigrams(title)
}

/// I6's near-title measure between two titles: the Dice coefficient of their bigrams, 0.0
/// when either title has no bigram. `TITLE_SIMILARITY` is the threshold I6 reports at.
pub fn title_similarity(a: &str, b: &str) -> f64 {
    similarity(&bigrams(a), &bigrams(b))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoid_cell_keeps_unspaced_ascii_ratios_and_splits_other_slashes() {
        assert_eq!(
            split_avoid_cell("1/n 启发法、B/M 比率,GDP/GNP，10/20、市账比/账市比、A / B"),
            ["1/n 启发法", "B/M 比率", "GDP/GNP", "10/20", "市账比", "账市比", "A", "B"]
        );
    }

    #[test]
    fn image_projection_preserves_surrounding_prose_in_utf16_form() {
        let image = crate::markdown_images::figure_markdown("说明🖼", &"a".repeat(64)).unwrap();
        let prose = "实际陈述🖼。";
        let body = utf16_form(&format!("{image}{prose}\n{image}\n{prose}{image}"));
        let lines = prose_lines(&body);
        assert_eq!(lines.len(), 2);
        for line in lines {
            assert_eq!(from_utf16_form(line.text.trim()), prose);
            assert_eq!(measure(&line.text).size, measure(&utf16_form(prose)).size);
        }
        assert_eq!(from_utf16_form(plain(&body).lines().next().unwrap().trim()), prose);
        assert!(measure(&format!("word![一](img.png)")).words);
    }

    #[test]
    fn image_captions_are_not_formula_input() {
        let body = r"![未配对 $](image.png)

![公式 $x\tag{1}$](image.png)

![坏公式 $$x$y$$ 及 \frac{1}{2}](image.png)";
        assert!(!open_math(body));
        assert!(!broken_display(body));
        assert!(inline_tag_in_math(body).is_empty());
        assert!(bare_latex_in_prose(body).is_empty());
        assert!(open_math(&format!("{body}\n\n实际公式 $x")));
        assert!(broken_display(&format!("{body}\n\n$$x$y$$")));
        assert_eq!(inline_tag_in_math(&format!("{body}\n\n$x\\tag{{1}}$")), [r"\tag{1}"]);
        assert_eq!(bare_latex_in_prose(&format!("{body}\n\n\\frac{{1}}{{2}}")), [r"\frac"]);
    }

    #[test]
    fn raw_legacy_caption_links_keep_their_authoritative_ranges() {
        let body = format!("![see [[1/1]]](artifact:{})", "a".repeat(64));
        let links = link_occurrences(&body);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].target, "1/1");
        assert_eq!(&body[links[0].macro_range.clone()], "[[1/1]]");
        assert_eq!(parse_links_at(&body).unwrap().len(), 1);
        assert!(plain(&body).trim().is_empty());
    }

    #[test]
    fn term_table_images_leave_its_rows_and_column_boundaries_intact() {
        let body = "**术语表**\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | 平衡 | 意思 | §1 |\n![术语表 | 假行](image.png)\n| 弹性 | 挠性 | ![|](image.png)变化率 | §2 |";
        let rows = term_table(body);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].meaning, "变化率");
        assert_eq!(read_terms(body)[1], ("弹性".to_owned(), vec!["挠性".to_owned()]));
    }

    #[test]
    fn card_envelope_separates_authored_and_reverse_text() {
        let text = format!(
            "\r\n# A Title ###\r\n\r\n  Body mentions {REVERSE_MARKER} inline.  \r\n\t\r\n  {REVERSE_MARKER}\r\n\r\n  Reverse  \r\n\r\n"
        );
        let card = split_card_text(&text, TitleMode::RequireNonEmpty).unwrap();
        assert_eq!(card.title, "A Title");
        assert_eq!(card.body, format!("  Body mentions {REVERSE_MARKER} inline.  "));
        assert_eq!(card.reverse, "  Reverse  ");
        assert_eq!(split_card_text("# C#", TitleMode::Optional).unwrap().title, "C#");
    }

    #[test]
    fn card_envelope_applies_title_modes_and_marker_errors() {
        for (text, error, message) in [
            ("  # Indented\nBody", EnvelopeError::MissingHeading, "card text must start with a `# Title` heading"),
            ("# ###\nBody", EnvelopeError::EmptyTitle, "card title cannot be empty"),
        ] {
            assert_eq!(split_card_text(text, TitleMode::RequireNonEmpty), Err(error));
            assert_eq!(error.to_string(), message);
        }
        let headingless = "  # Indented\nBody";
        let card = split_card_text(headingless, TitleMode::Optional).unwrap();
        assert!(card.title.is_empty());
        assert_eq!(card.body, headingless);
        let card = split_card_text("#\n\nBody", TitleMode::Optional).unwrap();
        assert!(card.title.is_empty());
        assert_eq!(card.body, "Body");
        let repeated = format!("# Title\n{REVERSE_MARKER}\n  {REVERSE_MARKER}  \n");
        for mode in [TitleMode::RequireNonEmpty, TitleMode::Optional] {
            assert_eq!(split_card_text(&repeated, mode), Err(EnvelopeError::NonUniqueMarker));
        }
        assert_eq!(
            EnvelopeError::NonUniqueMarker.to_string(),
            "card text must contain at most one <!-- zt:reverse-links --> line"
        );
    }

    /// Multi-tree coordinates: a Connection handle or coordinate (`~7`, `~7#4`, `~7/2`) is no book.
    #[test]
    fn connection_handles_and_coordinates_are_no_books() {
        for address in ["~7", "~7#4", "~7/2", "~7/2|a", "Hart1995~1", "Hart1995~1#4", "Hart1995~1/2"] {
            assert!(!book_place(address), "{address}");
            assert_eq!(literature_tree(address), None, "{address}");
        }
        assert_eq!(literature_tree("Hart1995"), Some("Hart1995".to_string()));
        assert_eq!(literature_tree("Hart1995/4"), Some("Hart1995".to_string()));
        assert_eq!(literature_tree("3/0"), None);
    }

    /// R0250/R0251 (S10, #151): one shared Lexical scan reports the whole macro, the address, and
    /// the optional Term label as UTF-8 byte ranges into the original text.
    #[test]
    fn link_occurrences_report_utf8_macro_target_and_label_ranges_and_their_form() {
        let text = "见 [[0/1]] 与 [[均衡@2/1|a]]。";
        assert_eq!(
            link_occurrences(text),
            [
                LinkOccurrence {
                    target: "0/1",
                    label: None,
                    form: LinkForm::Ordinary,
                    macro_range: 4..11,
                    target_range: 6..9,
                    label_range: None,
                },
                LinkOccurrence {
                    target: "2/1|a",
                    label: Some("均衡"),
                    form: LinkForm::Term,
                    macro_range: 16..32,
                    target_range: 25..30,
                    label_range: Some(18..24),
                },
            ]
        );
        // Every range is a byte range into the original text, so a rewrite touches only bytes.
        let occurrence = &link_occurrences(text)[1];
        assert_eq!(&text[occurrence.macro_range.clone()], "[[均衡@2/1|a]]");
        assert_eq!(&text[occurrence.label_range.clone().unwrap()], "均衡");
        assert_eq!(&text[occurrence.target_range.clone()], "2/1|a");
    }

    /// R0252/R0253 (S10, #151): the strict scan refuses a missing delimiter, a stray `]]`, and a
    /// Term label outside the shared one-line 1–40-scalar grammar; the tolerant scan keeps what it
    /// can see and never fails.
    #[test]
    fn the_strict_link_scan_refuses_macro_shape_and_term_label_faults() {
        for (text, fault) in [
            ("before [[0/1", LinkFault::UnclosedMacro),
            ("before ]]", LinkFault::StrayMacroEnd),
            ("[[@2/1|a]]", LinkFault::LabelLength),
            ("[[均衡\n@2/1|a]]", LinkFault::LabelLength),
            ("[[均衡@2/1|a@b]]", LinkFault::SecondSeparator),
        ] {
            assert_eq!(parse_links(text), Err(fault), "{text:?}");
        }
        let forty = "概".repeat(MAX_TERM_NAME);
        assert_eq!(
            parse_links(&format!("[[{forty}@2/1|a]]")).unwrap()[0].label,
            Some(forty.as_str())
        );
        let forty_one = "概".repeat(MAX_TERM_NAME + 1);
        assert_eq!(
            parse_links(&format!("[[{forty_one}@2/1|a]]")),
            Err(LinkFault::LabelLength)
        );
        assert_eq!(
            LinkFault::UnclosedMacro.to_string(),
            "invalid link macro",
            "the root parser's long-standing message is kept"
        );
        assert_eq!(LinkFault::StrayMacroEnd.to_string(), "invalid link macro");

        // The tolerant scan never fails: an unclosed macro ends the scan, a stray `]]` is text,
        // and a malformed Term macro still reports the ranges at its first `@`.
        assert_eq!(link_occurrences("before [[0/1").len(), 0);
        assert_eq!(link_occurrences("before ]]").len(), 0);
        let broken = &link_occurrences("x [[a@b@2/1|a]] y")[0];
        assert_eq!(broken.form, LinkForm::Term);
        assert_eq!(broken.label, Some("a"));
        assert_eq!(broken.target, "b@2/1|a");
        assert_eq!(&"x [[a@b@2/1|a]] y"[broken.target_range.clone()], "b@2/1|a");
    }

    /// R0269 (S12, #154; design 10.4 and 13.3): one shared lexical projection replaces each
    /// syntactically valid Term link by its label and leaves every other byte alone. It resolves no
    /// target, strips no ordinary Link, and leaves a malformed Term-like macro as authored.
    #[test]
    fn a_valid_term_link_projects_its_label_and_leaves_every_other_byte_alone() {
        let text = "见 [[均衡@2/1|a]] 与 [[0/1]]，`[[均衡@2/1|a]]`，$[[均衡@2/1|a]]$，与 [[a@b@2/1|a]]、[[@2/1|a]]。\n```\n[[均衡@2/1|a]]\n```";
        assert_eq!(
            strip_term_links(text),
            "见 均衡 与 [[0/1]]，`[[均衡@2/1|a]]`，$[[均衡@2/1|a]]$，与 [[a@b@2/1|a]]、[[@2/1|a]]。\n```\n[[均衡@2/1|a]]\n```"
        );
        // A repeated use keeps each own label, and a text without Term markup is unchanged.
        assert_eq!(
            strip_term_links("[[边际替代率@2/1|a]][[均衡@2/1|a]]"),
            "边际替代率均衡"
        );
        assert_eq!(strip_term_links("没有链接。\n"), "没有链接。\n");
        // The label grammar is the shared one: forty scalar values project, forty-one stay authored.
        let forty = "概".repeat(MAX_TERM_NAME);
        assert_eq!(
            strip_term_links(&format!("[[{forty}@2/1|a]]")),
            forty,
            "the label limit is the shared Term-name limit"
        );
        let forty_one = "概".repeat(MAX_TERM_NAME + 1);
        assert_eq!(
            strip_term_links(&format!("[[{forty_one}@2/1|a]]")),
            format!("[[{forty_one}@2/1|a]]")
        );
    }

    /// R0254 (S10, #151): code and math are literal. A Term-like example inside a formula is no
    /// Term use, while an ordinary Link there keeps the interpretation it always had.
    #[test]
    fn term_macros_inside_math_and_code_are_literal_and_ordinary_links_are_unchanged() {
        for code in [
            "`[[0/1]] [[均衡@2/1|a]]`",
            "```text\n[[0/1]] [[均衡@2/1|a]]\n```",
            "~~~\n[[0/1]] [[均衡@2/1|a]]\n~~~",
        ] {
            assert!(link_occurrences(code).is_empty(), "{code:?}");
        }
        let display = link_occurrences("$$[[0/1]] [[均衡@2/1|a]]$$");
        assert_eq!(display.len(), 1);
        assert_eq!(display[0].target, "0/1");
        assert_eq!(display[0].form, LinkForm::Ordinary);
        for text in [
            "$[[均衡@2/1|a]]$",
            "$$[[均衡@2/1|a]]$$",
            "text $x [[均衡@2/1|a]] y$ more",
            "`[[均衡@2/1|a]]`",
            "```\n[[均衡@2/1|a]]\n```",
        ] {
            let term_forms = link_occurrences(text)
                .into_iter()
                .filter(|occurrence| occurrence.form == LinkForm::Term)
                .count();
            assert_eq!(term_forms, 0, "{text:?}");
        }
        // An ordinary Link inside math is still an ordinary Link, exactly as before this slice.
        let occurrences = link_occurrences("$[[0/1]]$");
        assert_eq!(occurrences.len(), 1);
        assert_eq!(occurrences[0].form, LinkForm::Ordinary);
        assert_eq!(occurrences[0].target, "0/1");
        assert_eq!(occurrences[0].macro_range, 1..8);
        // A Term-like macro in prose is a Term use, and the code exclusion is unchanged.
        assert_eq!(link_occurrences("a [[均衡@2/1|a]] b")[0].form, LinkForm::Term);
        // A dollar sign inside a code span opens no formula, so the prose Term use after it stays
        // a use.
        assert_eq!(
            link_occurrences("`$` [[均衡@2/1|a]]")[0].form,
            LinkForm::Term,
            "a code-span dollar is literal"
        );
        assert_eq!(
            link_occurrences("`[[0/1]]` and [[0/2]]")
                .iter()
                .map(|occurrence| occurrence.target)
                .collect::<Vec<_>>(),
            ["0/2"]
        );
    }

    /// S22 (#160; design 13.3-13.4): the deterministic relinker names the exact macro a Card must
    /// repair, and it reads the same dollar-math spans the shared Link scan treats as literal.
    #[test]
    fn a_refused_link_macro_names_its_fault_and_offset_and_math_spans_are_shared() {
        for (text, fault) in [
            ("前 [[0/1", LinkFault::UnclosedMacro),
            ("前 ]]", LinkFault::StrayMacroEnd),
            ("x [[@2/1|a]]", LinkFault::LabelLength),
            ("x [[均衡\n@2/1|a]]", LinkFault::LabelLength),
            ("x [[a@b@2/1|a]]", LinkFault::SecondSeparator),
        ] {
            let refused = parse_links_at(text).expect_err(text);
            assert_eq!(refused.fault, fault, "{text:?}");
            let expected = if fault == LinkFault::StrayMacroEnd {
                text.find("]]").unwrap()
            } else {
                text.find("[[").unwrap()
            };
            assert_eq!(refused.at, expected, "{text:?}");
            assert_eq!(
                parse_links(text),
                Err(fault),
                "the byte-free error stays what old callers read"
            );
        }
        assert_eq!(parse_links_at("[[均衡@2/1|a]]").unwrap().len(), 1);

        // `@@name` is the identified-batch reference a draft binds the Card it cannot address yet
        // (design 12.5): its macro is an ordinary Link whose target is the reference, never a Term
        // link with an empty label. Without this a draft's continuation part can never pass the
        // check that reads it (S21, #165).
        for text in [
            "续：[[@@term_head]] 本卡沿用该卡的符号表。",
            "续：[[@@r001]] 本卡承接该术语的说明。",
        ] {
            let parsed = parse_links_at(text).expect(text);
            assert_eq!(parsed.len(), 1, "{text:?}");
            assert_eq!(parsed[0].form, LinkForm::Ordinary, "{text:?}");
            assert_eq!(parsed[0].target, &text[text.find("[[").unwrap() + 2..text.find("]]").unwrap()]);
            assert_eq!(link_occurrences(text)[0].form, LinkForm::Ordinary, "{text:?}");
        }

        // The shared math spans are the ones the Link scan already treats as literal.
        let text = "比例 $x/y$ 与 $$z=1$$，代码 `$c$`，货币 \\$5。";
        let spans: Vec<&str> = math_ranges(text)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(spans, ["$x/y$", "$$z=1$$"]);
        assert!(math_ranges("没有公式").is_empty());
        assert!(math_ranges("`$c$`").is_empty(), "a code dollar opens no math");
    }

    #[test]
    fn math_ranges_respect_escaped_dollars_and_do_not_cross_code() {
        // ozhan2026monetary dominant-currency notation: `\$` inside math must not close `$...$`.
        let text = r"主导货币价格 $P^{\$d}_{o,i,t}$ 与货币 \$5 和 $x + y$。";
        let spans: Vec<&str> = math_ranges(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(spans, [r"$P^{\$d}_{o,i,t}$", "$x + y$"]);

        // An even number of backslashes before `$` does NOT escape the closing `$`.
        let text2 = r"末项 $a \\$ 后文。";
        let spans2: Vec<&str> = math_ranges(text2).into_iter().map(|r| &text2[r]).collect();
        assert_eq!(spans2, [r"$a \\$"]);

        // An unclosed `$` before a code span must not pair with a `$` after the code span.
        let text3 = "价格 $5 与 `code` 与 $x$ 结束";
        let spans3: Vec<&str> = math_ranges(text3).into_iter().map(|r| &text3[r]).collect();
        assert_eq!(spans3, ["$x$"]);
    }

    #[test]
    fn inline_tag_in_math_flags_inline_tags_and_allows_display_and_code() {
        assert_eq!(
            inline_tag_in_math(r"步骤：$r_t = g_t + \rho \tag{2}$。"),
            vec![r"\tag{2}"]
        );
        assert_eq!(
            inline_tag_in_math(r"全链推出 $\phi_1 = \frac{\lambda_H}{\lambda_H + 2\lambda_L} \tag {10}$。"),
            vec![r"\tag {10}"]
        );
        assert_eq!(
            inline_tag_in_math(r"带星号标签 $x = 1 \tag*{7}$ 和 \(y = 2 \tag {3}\)。"),
            vec![r"\tag*{7}", r"\tag {3}"]
        );
        // Dominant-currency `\$` inside inline math must not split the span before `\tag`.
        assert_eq!(
            inline_tag_in_math(r"价格 $P^{\$d}_{o,i,t} = 1 \tag {4}$。"),
            vec![r"\tag {4}"]
        );
        // Display blocks (`$$...$$` and `\[...\]`) and code spans/fences are allowed.
        assert!(inline_tag_in_math(r"$$r_t = g_t + \rho \tag {2}$$").is_empty());
        assert!(inline_tag_in_math(r"$$a = b \tag*{7}$$").is_empty());
        assert!(inline_tag_in_math(r"\[a = b \tag{3}\]").is_empty());
        assert!(inline_tag_in_math("代码 `$x \\tag{1}$` 与\n```\n$y \\tag{2}$\n```").is_empty());
    }

    #[test]
    fn bare_latex_in_prose_detects_unwrapped_commands_and_scripts_without_false_positives() {
        assert_eq!(
            bare_latex_in_prose(r"固定类型 \pi\in(0,1) 与条件 c'(0)<\bar\pi/r。"),
            vec![r"\pi", r"\in", r"\bar", r"\pi"]
        );
        assert_eq!(
            bare_latex_in_prose(r"当 x\in S 且 a\rightarrow b 时，\frac{1}{2} 成立。"),
            vec![r"\in", r"\rightarrow", r"\frac"]
        );
        let scripts = bare_latex_in_prose(r"产出 q_{ijt} 与 Cluster_{i,c} 及 2^{17} 和 X_t^{4\setminus i}。");
        assert!(scripts.iter().any(|s| s == "q_{ijt}"), "{scripts:?}");
        assert!(scripts.iter().any(|s| s == "Cluster_{i,c}"), "{scripts:?}");
        assert!(scripts.iter().any(|s| s == "2^{17}"), "{scripts:?}");
        assert!(scripts.iter().any(|s| s.contains("^{4\\setminus i}")), "{scripts:?}");

        // Valid math delimiters ($, $$, \(...\), \[...\]), escaped \$ inside math, code, links,
        // Windows paths, plain identifiers, and Unicode symbols produce zero hits.
        for clean in [
            r"公式 $\pi\in(0,1)$ 与 $$q_{ijt} = \frac{1}{2}$$。",
            r"主导货币 $P^{\$d}_{o,i,t}$ 后文没有裸公式。",
            r"LaTeX 定界符 \(\lambda > 0\) 与 \[\sum_i c_i\]。",
            "代码 `\\lambda` 与 `q_{ijt}`。\n```\n\\alpha + x_{ij}\n```\n~~~\n\\beta\n~~~",
            r"路径 C:\in\alpha 与双反斜杠 \\alpha。",
            r"链接 [[key/1|a]]、[[均衡@key/1|a]] 与 [文档](https://example.com/q_{ijt}/\alpha)。",
            "标识符 file_name.rs、max_sentences 与可读式 P ≤ L。",
        ] {
            assert!(
                bare_latex_in_prose(clean).is_empty(),
                "expected no bare LaTeX in {clean:?}, got {:?}",
                bare_latex_in_prose(clean)
            );
        }
        // Bare LaTeX inside the visible label of a Markdown link is still caught.
        assert_eq!(
            bare_latex_in_prose(r"见 [\lambda 参数](https://example.com/doc)。"),
            vec![r"\lambda"]
        );
    }

    #[test]
    fn title_identity_folds_case_and_punctuation() {
        assert_eq!(title_key("Alpha  Beta!"), "alphabeta");
        assert!(title_similarity("剩余控制权决定契约空白处", "剩余控制权决定契约的空白处") >= TITLE_SIMILARITY);
        assert_eq!(title_similarity("", "空白"), 0.0);
        assert!(title_bigrams("ab").contains("ab"));
    }


    /// D063: the digest reads the whole term row through the checker's own parse, while R6
    /// keeps reading only `术语` and `不用`. Adding the two columns changes no R6 fault, and a
    /// row without a rejected word is still not part of R6's table.
    #[test]
    fn the_term_table_exposes_all_four_columns_without_changing_r6() {
        let body = "本卡是《书》的术语表。本书的卡片用左列的术语。\n\n术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡的多重性 | 多重均衡、多重均衡性 | 同一经济有多个均衡的可能性 | §2.1 |\n| 学习（个体行为） | 学习 | 个体重复练习带来的技能变化 | §3.1 |\n| 学习（产业生产率） | 学习 | 产业生产率随累计产量提高 | §4.2 |\n| 剩余控制权 | — | 契约没写明时决定资产用法的权利 | §1 |\n\n来源：[[书]]";
        let rows = term_table(body);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], TermRow {
            term: "均衡的多重性".into(),
            avoid: vec!["多重均衡".into(), "多重均衡性".into()],
            meaning: "同一经济有多个均衡的可能性".into(),
            defined: "§2.1".into(),
        });
        assert_eq!(rows[2].avoid, vec!["学习".to_string()]);
        assert_eq!(rows[2].meaning, "产业生产率随累计产量提高");
        assert_eq!(rows[3].defined, "§1");
        assert!(rows[3].avoid.is_empty());
        // R6 keeps only the rows with a rejected word, and the same two occurrences of 学习.
        assert_eq!(
            split_avoid_cell("1/n 启发法、均分启发法"),
            vec!["1/n 启发法".to_string(), "均分启发法".to_string()]
        );
        assert_eq!(
            split_avoid_cell("B/M 比率、市账比/账市比"),
            vec!["B/M 比率".to_string(), "市账比".to_string(), "账市比".to_string()]
        );
        assert_eq!(
            read_terms(body),
            vec![
                ("均衡的多重性".to_string(), vec!["多重均衡".to_string(), "多重均衡性".to_string()]),
                ("学习（个体行为）".to_string(), vec!["学习".to_string()]),
                ("学习（产业生产率）".to_string(), vec!["学习".to_string()]),
            ]
        );
        // A row that repeats a term (case ignored) replaces the earlier one in both readers.
        let repeated = "术语表\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| GDP | 国民生产总值 | 产出 | §1 |\n| gdp | 国内生产总值 | 产出 | §2 |\n";
        assert_eq!(term_table(repeated).len(), 1);
        assert_eq!(term_table(repeated)[0].meaning, "产出");
        assert_eq!(read_terms(repeated)[0].0, "gdp");
        // A table with no rejected words anywhere is empty for R6 and whole for the digest.
        let plain = "术语表\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 敲竹杠 | — | 机会主义 | §1 |\n";
        assert!(read_terms(plain).is_empty());
        assert_eq!(term_table(plain).len(), 1);
        assert!(term_table("没有术语表的卡").is_empty());
    }

    /// #249: a large table parses in time linear in its rows. A case-variant repeat near the end
    /// still replaces its earlier row in place, in both readers, and every other row keeps its
    /// place. Before #249 each row was compared with every earlier row through a fresh
    /// lower-casing, and the GUI parsed atkinson's 748-row table once per head (40 s).
    #[test]
    fn a_large_term_table_parses_quickly_and_keeps_the_replacement_rule() {
        let mut body = String::from("术语表\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n");
        for n in 0..2000 {
            body.push_str(&format!("| Term{n} | word{n} | meaning {n} | §{n} |\n"));
        }
        body.push_str("| term7 | late | late meaning | §9999 |\n| TERM1999 | last | last meaning | §1 |\n");
        let start = std::time::Instant::now();
        let rows = term_table(&body);
        let terms = read_terms(&body);
        let took = start.elapsed();
        assert_eq!(rows.len(), 2000);
        assert_eq!((rows[7].term.as_str(), rows[7].meaning.as_str()), ("term7", "late meaning"));
        assert_eq!((rows[1999].term.as_str(), rows[1999].meaning.as_str()), ("TERM1999", "last meaning"));
        assert_eq!((rows[8].term.as_str(), rows[8].meaning.as_str()), ("Term8", "meaning 8"));
        assert_eq!(terms.len(), 2000);
        assert_eq!(terms[7], ("term7".to_string(), vec!["late".to_string()]));
        assert_eq!(terms[1999].0, "TERM1999");
        assert_eq!(term_rows_raw(&body).len(), 2002, "the raw reader keeps every row");
        assert!(took < std::time::Duration::from_millis(250), "2,000 rows took {took:?}");
    }

    /// S08 (#150) AC05: the publication reader sees every raw row before the compatibility
    /// reader folds a case-equivalent repeat away, and reports the clash as ambiguous.
    #[test]
    fn raw_rows_keep_the_duplicates_the_compatibility_reader_folds_away() {
        let body = "术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| GDP | 国民生产总值 | 产出 | §1 |\n| GDP | 国内生产总值 | 产出 | §2 |\n| Gdp | 生产总值 | 产出 | §3 |\n| 均衡 | — | 不变 | §4 |";
        let raw = term_rows_raw(body);
        assert_eq!(
            raw.iter().map(|row| row.term.as_str()).collect::<Vec<_>>(),
            ["GDP", "GDP", "Gdp", "均衡"]
        );
        assert_eq!(raw[1].avoid, ["国内生产总值"], "raw order and content are kept");
        // The compatibility reader is unchanged: one row survives, the later spelling wins.
        let cooked = term_table(body);
        assert_eq!(cooked.len(), 2);
        assert_eq!(cooked[0].term, "Gdp");
        assert_eq!(cooked[0].avoid, ["生产总值"]);

        let duplicates = term_row_duplicates(body);
        assert_eq!(duplicates.len(), 1, "{duplicates:?}");
        assert_eq!(duplicates[0].term, "GDP");
        assert_eq!(duplicates[0].spellings, ["GDP", "GDP", "Gdp"]);
        assert_eq!(duplicates[0].rows, [1, 2, 3]);

        // Two rows that name different terms are no ambiguity, and one row is no clash.
        let distinct = "术语表\n| 术语 | 不用 |\n| --- | --- |\n| 均衡 | — |\n| 弹性 | — |\n";
        assert!(term_row_duplicates(distinct).is_empty());
        assert!(term_row_duplicates("术语表\n| 术语 | 不用 |\n| --- | --- |\n| 均衡 | — |\n").is_empty());
        assert!(term_row_duplicates("没有术语表的卡").is_empty());
        assert!(term_rows_raw("没有术语表的卡").is_empty());
    }

    #[test]
    fn a_book_title_keeps_its_end_marks_inside_one_sentence() {
        assert_eq!(
            split_sentences("本卡是《When does labor scarcity encourage innovation?》的术语表。下一句。"),
            ["本卡是《When does labor scarcity encourage innovation?》的术语表。", "下一句。"]
        );
    }

    #[test]
    fn sentences_split_after_end_marks_and_keep_formulas_whole() {
        assert_eq!(
            split_sentences("甲。乙！ 丙 $a. b$ 丁. Next one? [[x.y]] end"),
            ["甲。", "乙！", "丙 $a. b$ 丁.", "Next one?", "[[x.y]] end"]
        );
    }

    #[test]
    fn passive_exempts_fixed_nouns_and_parties_but_flags_passive_voice() {
        assert!(!passive("目标被估计量由研究者预先指定。"));
        assert!(!passive("该工具变量回归以指示变量作被排除工具变量。"));
        assert!(!passive("模型把产出增长率作为被解释变量。"));
        assert!(!passive("积分号内的被积函数在闭区间上连续。"));
        assert!(!passive("被收购方同意该报价。"));
        assert!(passive("样本被重新加权处理。"));
        assert!(passive("目标被估计量被直接代入公式。"));
    }

    #[test]
    fn culture_order_puts_punctuation_before_digits_and_ignores_case() {
        let mut keys = vec!["3/10", "3/1|a", "b", "A", "3/1"];
        keys.sort_by(|a, b| culture_cmp(a, b));
        assert_eq!(keys, ["3/1", "3/1|a", "3/10", "A", "b"]);
        assert!(culture_starts_with("\u{200B}| a |", "|"));
        assert!(!culture_starts_with("|\u{0301}", "|"));
    }
}
