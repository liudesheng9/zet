//! Model structure: one Model Card and the Model parts that belong to it.
//!
//! A whole model is presented by its Model Card (its entry point: the question
//! and what the model shows) and by Model parts: Model Cards that each carry a
//! Model facet, a short label the author chooses (`setting`, `动态`, `a worked
//! example`). A part may also carry an Emphasis: `core` for the parts a reader
//! must see, `aside` for detail a reader may skip.
//!
//! Following Luhmann, where a Card is filed says nothing about what it belongs
//! to: a part belongs to the Model Card it is filed under, if any, and to every
//! Model Card that links it, so a part may sit wherever it was first written
//! and serve several models. Inside a model the structure is a graph of Links,
//! not the tree its Cards are filed in, and each Link says what it is: the
//! words before it (`依赖`, `例示`, `对照`, `放宽`, `对应`, `反驳`, …) give it a
//! [`RelationKind`]. Links between the model and Cards outside it belong to the
//! structure too. Facets and emphasis are stored on the Card row like the Card
//! type; everything else is computed from Locations, facets, and Links, never
//! stored, so it follows the Cards when they move.

use anyhow::{Result, bail};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use zt_check::markdown_images::without_images_or_definitions;

use crate::link::{LinkBody, LinkForm, LinkOccurrence};
use crate::{Card, CardType};

pub(crate) mod empirical;
pub(crate) mod formal;

/// Which part of its model a Model part presents: a short, one-line label.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) struct Facet(String);

/// Facets many formal models use, with what a part of each holds. They are
/// stored in one spelling whatever their case, and are no list to fill: a
/// model has the parts its author names, in no fixed order.
pub(crate) const COMMON_FACETS: [(&str, &str); 8] = [
    ("setting", "agents, assets, actions, and payoffs"),
    (
        "assumptions",
        "what the model assumes, and what each assumption buys",
    ),
    ("timing", "the order of moves and who knows what when"),
    (
        "dynamics",
        "how the state evolves: laws of motion, best responses, feedback",
    ),
    (
        "solution",
        "the equilibrium or optimum and how it is derived",
    ),
    ("results", "propositions and comparative statics"),
    ("intuition", "why the results hold, in words"),
    ("limits", "where the model stops applying, and its critics"),
];

impl Facet {
    /// The longest facet, in characters.
    pub(crate) const MAX_CHARS: usize = 32;

    /// The stored and typed label.
    pub(crate) fn id(&self) -> &str {
        &self.0
    }

    /// A label: trimmed, its inner whitespace collapsed, one line of at most
    /// [`Facet::MAX_CHARS`] characters. A common facet in any case is stored in
    /// lower case.
    pub(crate) fn parse(value: &str) -> Result<Self> {
        let label = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if label.is_empty() {
            bail!("a Model facet cannot be empty");
        }
        if label.chars().count() > Self::MAX_CHARS {
            bail!(
                "Model facet `{label}` is too long; a facet is a short label of at most {} characters",
                Self::MAX_CHARS
            );
        }
        if label.chars().any(char::is_control) || label.contains("[[") || label.contains("]]") {
            bail!("Model facet `{label}` must be plain text on one line, without Links");
        }
        let common = COMMON_FACETS
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&label))
            .map(|(id, _)| (*id).to_string());
        Ok(Facet(common.unwrap_or(label)))
    }

    /// Read a stored value; an empty or unreadable one is no facet.
    pub(crate) fn from_stored(value: Option<&str>) -> Option<Self> {
        value.and_then(|value| Facet::parse(value).ok())
    }
}

impl std::fmt::Display for Facet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// How much of a reader's attention a Model part asks for. A part without an
/// Emphasis is a regular part.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) enum Emphasis {
    /// The heart of the model: what a reader must see first.
    Core,
    /// Detail a reader may skip.
    Aside,
}

impl Emphasis {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Emphasis::Core => "core",
            Emphasis::Aside => "aside",
        }
    }

    pub(crate) fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "core" => Ok(Emphasis::Core),
            "aside" => Ok(Emphasis::Aside),
            other => bail!("unknown emphasis `{other}`; expected core, aside, or empty for none"),
        }
    }

    pub(crate) fn from_stored(value: Option<&str>) -> Option<Self> {
        value.and_then(|value| Emphasis::parse(value).ok())
    }
}

impl std::fmt::Display for Emphasis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

/// How fully a model is elaborated. Only a Model Card (a model's entry point,
/// without a facet) has a level; a Model Card without one has not been
/// classified, and its build report applies the formal rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) enum Level {
    /// Level 1: a concept model. The Model Card and a few parts state the
    /// question, the mechanism, and the result in words; the model has no
    /// Derivation parts.
    Concept,
    /// Level 2: a formal model. A self-sufficient model built by the full
    /// model build: a derivation ledger, the main line in build order, and
    /// Derivation parts for every step the book skips.
    Formal,
    /// Level 3: an empirical model (docs/empirical-models-proposal.md §4). The
    /// source estimates or measures a relation from data; its parts follow the
    /// empirical roles read from their facet prefixes ([`EmpiricalRole`]), and
    /// its only Derivation part derives an estimating equation or an estimator.
    /// Level 3 is a sibling of level 2, not a more elaborate formal model.
    Empirical,
}

impl Level {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Level::Concept => "concept",
            Level::Formal => "formal",
            Level::Empirical => "empirical",
        }
    }

    /// The level's number: 1 for a concept model, 2 for a formal model, 3 for
    /// an empirical model.
    pub(crate) fn number(self) -> u8 {
        match self {
            Level::Concept => 1,
            Level::Formal => 2,
            Level::Empirical => 3,
        }
    }

    pub(crate) fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "concept" | "1" | "l1" | "概念" | "概念模型" => Ok(Level::Concept),
            "formal" | "2" | "l2" | "形式" | "形式模型" | "形式化" => Ok(Level::Formal),
            "empirical" | "3" | "l3" | "实证" | "实证模型" => Ok(Level::Empirical),
            other => bail!(
                "unknown elaboration level `{other}`; expected concept (1), formal (2), empirical (3), or empty for none"
            ),
        }
    }

    pub(crate) fn from_stored(value: Option<&str>) -> Option<Self> {
        value.and_then(|value| Level::parse(value).ok())
    }
}

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

/// Parse an optional level argument: empty or `none` clears it.
pub(crate) fn parse_optional_level(value: &str) -> Result<Option<Level>> {
    if clears(value) {
        Ok(None)
    } else {
        Level::parse(value).map(Some)
    }
}

pub(crate) const LEVEL_NEEDS_MODEL_CARD: &str =
    "only a Model Card (a whole model, without a facet) has an elaboration level";

/// Store a Model Card's elaboration level; `None` clears it.
pub(crate) fn set_level(conn: &Connection, card: &Card, level: Option<Level>) -> Result<()> {
    crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::Edit(card.row_id))?;
    if level.is_some() && (card.card_type != CardType::Model || card.facet.is_some()) {
        bail!(LEVEL_NEEDS_MODEL_CARD);
    }
    conn.execute(
        "UPDATE cards SET model_level = ?1 WHERE row_id = ?2",
        params![level.map(Level::id), card.row_id],
    )?;
    Ok(())
}

/// What makes a new Card a Model part: its facet and, if any, its emphasis.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Part {
    pub(crate) facet: Facet,
    pub(crate) emphasis: Option<Emphasis>,
}

impl Part {
    /// A part from optional arguments; an emphasis without a facet is refused.
    pub(crate) fn from_args(
        facet: Option<Facet>,
        emphasis: Option<Emphasis>,
    ) -> Result<Option<Self>> {
        match (facet, emphasis) {
            (Some(facet), emphasis) => Ok(Some(Part { facet, emphasis })),
            (None, Some(_)) => bail!(EMPHASIS_NEEDS_FACET),
            (None, None) => Ok(None),
        }
    }
}

const EMPHASIS_NEEDS_FACET: &str =
    "only Model parts can have an emphasis; give the Card a Model facet first";

fn clears(value: &str) -> bool {
    let value = value.trim();
    value.is_empty() || value.eq_ignore_ascii_case("none")
}

/// Parse an optional facet argument: an empty string or `none` clears the facet.
pub(crate) fn parse_optional(value: &str) -> Result<Option<Facet>> {
    if clears(value) {
        Ok(None)
    } else {
        Facet::parse(value).map(Some)
    }
}

/// Parse an optional emphasis argument: empty, `none`, or `regular` clears it.
pub(crate) fn parse_optional_emphasis(value: &str) -> Result<Option<Emphasis>> {
    if clears(value) || value.trim().eq_ignore_ascii_case("regular") {
        Ok(None)
    } else {
        Emphasis::parse(value).map(Some)
    }
}

pub(crate) struct FilingNode {
    pub(crate) address: String,
    pub(crate) card_type: CardType,
    pub(crate) has_facet: bool,
    pub(crate) parent: Option<String>,
}

impl FilingNode {
    pub(crate) fn at(address: &str, card_type: CardType, has_facet: bool) -> Self {
        Self {
            address: address.to_string(),
            card_type,
            has_facet,
            parent: crate::parent_location(address),
        }
    }
}

/// Walk the scholarly predecessors from `start` to the first Model head, including `start`
/// when it is itself a head. A gap, another Card type or a repeated node ends the walk.
pub(crate) fn filed_head<E>(
    start: Option<String>,
    mut lookup: impl FnMut(&str) -> std::result::Result<Option<FilingNode>, E>,
) -> std::result::Result<Option<String>, E> {
    let mut at = start;
    let mut seen = BTreeSet::new();
    while let Some(address) = at {
        if crate::coord::is_handle(&address) {
            break;
        }
        let Some(node) = lookup(&address)? else {
            break;
        };
        if node.card_type != CardType::Model || !seen.insert(node.address.clone()) {
            break;
        }
        if !node.has_facet {
            return Ok(Some(node.address));
        }
        at = node.parent;
    }
    Ok(None)
}

pub(crate) fn find_head(
    start: Option<String>,
    lookup: impl Fn(&str) -> Option<(CardType, bool)>,
) -> Option<String> {
    filed_head(start, |at| {
        Ok::<_, std::convert::Infallible>(
            lookup(at).map(|(kind, facet)| FilingNode::at(at, kind, facet)),
        )
    })
    .unwrap()
}

/// Check the type, facet, and emphasis a Card would have. Only Model Cards have
/// a facet and only parts have an emphasis. A part may be filed anywhere: it
/// belongs to the Model Card it is filed under, if any, and to every Model Card
/// that links it. A Model Card with parts cannot stop being their Model Card.
pub(crate) fn ensure_allowed(
    conn: &Connection,
    current: Option<&Card>,
    card_type: CardType,
    facet: Option<&Facet>,
    emphasis: Option<Emphasis>,
) -> Result<()> {
    if facet.is_some() {
        if card_type != CardType::Model {
            bail!("only Model Cards can have a Model facet");
        }
    } else if emphasis.is_some() {
        bail!(EMPHASIS_NEEDS_FACET);
    }
    if let Some(card) = current
        && card.card_type == CardType::Model
        && card.facet.is_none()
        && (card_type != CardType::Model || facet.is_some())
    {
        let parts = parts_in_db(conn, card)?;
        if !parts.is_empty() {
            bail!(
                "`{}` is the Model Card of {} Model part(s) ({}); change or move them first",
                card.address,
                parts.len(),
                parts.join(", ")
            );
        }
    }
    Ok(())
}

/// The parts of the Model Card `head`: those filed under it and those it links, apart from the
/// Cards its `**引入**` section imports (#205): an import never keeps a Model Card from changing type.
pub(crate) fn parts_in_db(conn: &Connection, head: &Card) -> Result<Vec<String>> {
    let mut linked = BTreeSet::new();
    if let Ok(parsed) = crate::parse_card_text(&head.text)
        && let Ok(body) = LinkBody::parse(&parsed.body)
    {
        let resolve = |at: &str| -> Result<String> {
            if crate::coord::is_handle(at)
                && let Some(address) = crate::coord::canonical(conn, at)?
            {
                return Ok(address);
            }
            Ok(at.to_string())
        };
        let imported = import_lines(&parsed.body)
            .iter()
            .filter_map(ImportLine::link_target)
            .map(&resolve)
            .collect::<Result<BTreeSet<_>>>()?;
        for occurrence in body.occurrences() {
            let target = resolve(occurrence.target)?;
            if !imported.contains(&target) {
                linked.insert(target);
            }
        }
    }
    let cards = crate::load_cards(conn)?;
    let lookup = cards
        .iter()
        .map(|card| (card.address.as_str(), card))
        .collect::<BTreeMap<_, _>>();
    Ok(cards
        .iter()
        .filter(|card| is_model_part(card))
        .filter(|card| {
            linked.contains(&card.address)
                || find_head(crate::parent_location(&card.address), |at| {
                    lookup.get(at).map(|card| (card.card_type, card.facet.is_some()))
                }).as_deref()
                    == Some(head.address.as_str())
        })
        .map(|card| card.address.clone())
        .collect())
}

/// Store a Card's type, facet, and emphasis. A Card that stops being a Model
/// Card (it changes type or becomes a part) loses its elaboration level, and a
/// Card that stops being a Term Card loses its term name in the same statement,
/// so the table's own check never sees a name on another type.
pub(crate) fn set(
    conn: &Connection,
    card: &Card,
    card_type: CardType,
    facet: Option<&Facet>,
    emphasis: Option<Emphasis>,
) -> Result<()> {
    crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::Edit(card.row_id))?;
    crate::card_type::ensure_allowed(card, card_type)?;
    ensure_allowed(conn, Some(card), card_type, facet, emphasis)?;
    conn.execute(
        "UPDATE cards SET card_type = ?1, model_facet = ?2, model_emphasis = ?3,
             model_level = CASE WHEN ?1 = 'model' AND ?2 IS NULL THEN model_level END,
             math_form = CASE WHEN ?1 = 'model' AND ?2 IS NULL THEN math_form END,
             hub_level = CASE WHEN ?1 = 'hub' THEN hub_level END,
             term_name = CASE WHEN ?1 = 'term' THEN term_name END
         WHERE row_id = ?4",
        params![
            card_type.id(),
            facet.map(Facet::id),
            emphasis.map(Emphasis::id),
            card.row_id
        ],
    )?;
    Ok(())
}

/// Folgezettel order: numbers by value, side letters by length then
/// alphabet, so `3/2|b` comes before `3/2|aa` and `3/10` after `3/9`.
pub(crate) fn address_order(a: &str, b: &str) -> Ordering {
    address_sort_key(a).cmp(&address_sort_key(b))
}

/// The segment order and raw-address tie-break used by both individual comparisons and bulk sorts.
pub(crate) fn address_sort_key(address: &str) -> (Vec<(u8, u64, &str)>, &str) {
    let segments = address
        .split(['/', '|'])
        .map(|segment| match segment.parse::<u64>() {
            Ok(number) => (0, number, ""),
            Err(_) => (1, segment.len() as u64, segment),
        })
        .collect();
    (segments, address)
}

/// What a Link says about the Card it names. ZT reads it from the words its
/// author wrote before the Link in the same sentence (`依赖设定 [[…]]`,
/// `relaxes [[…]]`), so the reason a Link gives is also its kind. A Link with
/// no such word is a plain reference; a Link that follows another in the same
/// sentence with no word of its own (`依赖 [[a]] 与 [[b]]`) shares its kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) enum RelationKind {
    /// The linking Card rests on the linked one: a premise or a derivation step.
    RestsOn,
    /// An example, case, or numerical illustration.
    Illustrates,
    /// A comparison or a difference.
    Contrasts,
    /// Relaxes, extends, or generalizes the linked Card.
    Relaxes,
    /// A correspondence, analogy, or equivalence.
    Corresponds,
    /// An objection, critique, or counterexample.
    Objects,
    /// A special case: every object of the linking Card is one of the linked Card.
    Specializes,
    /// A plain reference.
    Refers,
    /// A Term use `[[label@address]]` (S16, #158; design 10.2). It is assigned by syntax alone,
    /// never inferred from prose, so it is not in [`RELATION_KINDS`]; it takes part in no
    /// reasoning kind, and the reasoning consumers filter it out.
    Term,
}

/// Each announced kind with what it means and the words that announce it.
/// English words match at the start of a word, so `relax` covers `relaxes`.
/// The last row names words that announce a plain reference, so a Link after
/// them does not share the kind of a Link before them in the sentence.
pub(crate) const RELATION_KINDS: [(RelationKind, &str, &[&str]); 8] = [
    (
        RelationKind::RestsOn,
        "rests on the linked Card: a premise or a derivation step",
        &[
            "依赖",
            "依据",
            "基于",
            "建立在",
            "取自",
            "沿用",
            "承接",
            "用到",
            "借用",
            "代入",
            "推导自",
            "由此推出",
            "按定义",
            "substitut",
            "rests on",
            "builds on",
            "depends on",
            "relies on",
            "derived from",
            "follows from",
            "uses",
            "cites",
            "by definition",
            "by theorem",
            "by lemma",
            "by proposition",
            "by corollary",
            "by axiom",
        ],
    ),
    (
        RelationKind::Illustrates,
        "an example, case, or numerical illustration of it",
        &[
            "例示",
            "举例",
            "例子",
            "示例",
            "演示",
            "例证",
            "实例",
            "案例",
            "印证",
            "illustrat",
            "example of",
            "instance of",
            "for example",
            "e.g.",
        ],
    ),
    (
        RelationKind::Contrasts,
        "a comparison with it, or how it differs",
        &[
            "对照",
            "对比",
            "相比",
            "不同于",
            "区别",
            "相反",
            "逆命题",
            "contrast",
            "unlike",
            "compared with",
            "compare",
            "versus",
            "differs from",
        ],
    ),
    (
        RelationKind::Relaxes,
        "relaxes, extends, or generalizes it",
        &[
            "放宽",
            "放松",
            "推广",
            "扩展",
            "拓展",
            "一般化",
            "relax",
            "extend",
            "generaliz",
        ],
    ),
    (
        RelationKind::Corresponds,
        "a correspondence, analogy, or equivalence with it",
        &[
            "对应",
            "类比",
            "同构",
            "相当于",
            "等价",
            "参照",
            "correspond",
            "maps onto",
            "analog",
            "equivalent",
            "mirrors",
        ],
    ),
    (
        RelationKind::Objects,
        "an objection, critique, or counterexample to it",
        &[
            "反驳",
            "批评",
            "质疑",
            "反例",
            "否定",
            "挑战",
            "objection",
            "objects to",
            "critici",
            "refut",
            "counterexample",
            "challeng",
        ],
    ),
    (
        RelationKind::Specializes,
        "a special case of it: every object of this Card is an object of the linked one",
        &["特例", "特殊情形", "special case", "specializ"],
    ),
    (
        RelationKind::Refers,
        "a plain reference: 引出 points the other way (the linked Card builds on this one), and that Card's 承接 carries the relation",
        &["引出"],
    ),
];

impl RelationKind {
    pub(crate) fn id(self) -> &'static str {
        match self {
            RelationKind::RestsOn => "rests-on",
            RelationKind::Illustrates => "illustrates",
            RelationKind::Contrasts => "contrasts",
            RelationKind::Relaxes => "relaxes",
            RelationKind::Corresponds => "corresponds",
            RelationKind::Objects => "objects",
            RelationKind::Specializes => "specializes",
            RelationKind::Refers => "refers",
            RelationKind::Term => "term",
        }
    }

    /// Whether a relation word announced this kind. `refers` is the plain default and `term` is
    /// assigned by syntax, so neither is a relation a projection or a checker reports (S16, #158).
    pub(crate) fn names_a_relation(self) -> bool {
        !matches!(self, RelationKind::Refers | RelationKind::Term)
    }

    /// Whether this kind is a Term use: a word reference that takes part in no reasoning kind
    /// (S16, #158; design 10.2).
    pub(crate) fn is_term(self) -> bool {
        self == RelationKind::Term
    }

    /// The kind announced last in `words`, the text just before a Link.
    fn announced_in(words: &str) -> Option<Self> {
        let lower = words.to_lowercase();
        let mut best: Option<(usize, usize, RelationKind)> = None;
        for (kind, _, cues) in RELATION_KINDS {
            for cue in cues {
                let word = cue.starts_with(|ch: char| ch.is_ascii_alphabetic());
                for (at, _) in lower.match_indices(cue) {
                    let inside_word = lower[..at]
                        .chars()
                        .next_back()
                        .is_some_and(|ch| ch.is_ascii_alphanumeric());
                    if word && inside_word {
                        continue;
                    }
                    let found = (at + cue.len(), cue.len(), kind);
                    if best.is_none_or(|(end, len, _)| (found.0, found.1) > (end, len)) {
                        best = Some(found);
                    }
                }
            }
        }
        best.map(|(_, _, kind)| kind)
    }
}

impl std::fmt::Display for RelationKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

/// A sentence ends at punctuation or a newline. A bare Reply cue can wrap onto its Link.
pub(crate) fn ends_sentence(body: &str, index: usize, ch: char) -> bool {
    if ch != '\n' {
        return ['。', '！', '？', '!', '?', '；', ';'].contains(&ch)
            || (ch == '.' && body[index + 1..].starts_with(char::is_whitespace));
    }
    let before = body[..index].rsplit('\n').next().unwrap_or_default();
    let before = before.strip_suffix('\r').unwrap_or(before);
    let after = body[index + 1..].split('\n').next().unwrap_or_default();
    before.ends_with("  ")
        || before.ends_with('\\')
        || !matches!(before.trim(), "印证" | "反驳" | "放宽" | "对应")
        || !after.trim_start().starts_with("[[")
}

/// Where the sentence holding byte `at` of `body` starts.
fn sentence_start(body: &str, at: usize) -> usize {
    body[..at]
        .char_indices()
        .rev()
        .find(|&(index, ch)| ends_sentence(body, index, ch))
        .map_or(0, |(index, ch)| index + ch.len_utf8())
}

/// The sentence of `body` around the byte range `at`, with every Link in it
/// replaced by `name(target)`, clipped for a tooltip.
fn sentence_around(
    body: &str,
    at: std::ops::Range<usize>,
    name: impl Fn(&str) -> String,
) -> String {
    let start = sentence_start(body, at.start);
    let end = body[at.end..]
        .char_indices()
        .find(|&(index, ch)| ends_sentence(body, at.end + index, ch))
        .map_or(body.len(), |(index, ch)| {
            at.end + index + if ch == '\n' { 0 } else { ch.len_utf8() }
        });
    let sentence = &body[start..end];
    // The shared lexical scan names each macro's target, so a Term use shows its head's address
    // rather than its authored `label@address`, and a name in a code span is no Link.
    let mut text = String::new();
    let mut offset = 0;
    for occurrence in crate::link::LinkBody::for_rendering(sentence).occurrences() {
        text.push_str(&sentence[offset..occurrence.macro_range.start]);
        text.push('「');
        text.push_str(&name(occurrence.target));
        text.push('」');
        offset = occurrence.macro_range.end;
    }
    text.push_str(&sentence[offset..]);
    let text = text
        .trim()
        .trim_start_matches(['-', '*', '>', '#', ' '])
        .replace("**", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = text.chars();
    let clipped: String = chars.by_ref().take(140).collect();
    if chars.next().is_some() {
        format!("{clipped}…")
    } else {
        clipped
    }
}

/// One Link of a body, read: its target, its kind, the sentence that holds
/// it, and whether it is an ordinary Link or a Term use. A Term use names its
/// Term head directly and takes part in no reasoning kind (design 10.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LinkRead {
    pub(crate) target: String,
    pub(crate) kind: RelationKind,
    pub(crate) note: String,
    pub(crate) form: LinkForm,
}

/// Every Link of `body`, in order, read with its kind and sentence.
pub(crate) fn read_links(body: &str, name: impl Fn(&str) -> String) -> Vec<LinkRead> {
    read_links_with(body, name, &str::to_string)
}

fn read_links_with(
    body: &str,
    name: impl Fn(&str) -> String,
    resolve: &impl Fn(&str) -> String,
) -> Vec<LinkRead> {
    let Ok(parsed) = LinkBody::parse(body) else {
        return Vec::new();
    };
    let mut previous: Option<(usize, RelationKind)> = None;
    parsed
        .occurrences()
        .iter()
        .map(|occurrence| {
            let note = sentence_around(body, occurrence.macro_range.clone(), &name);
            let kind = link_kind(body, occurrence, &mut previous);
            LinkRead {
                target: match occurrence.form {
                    LinkForm::Ordinary => resolve(occurrence.target),
                    LinkForm::Term => occurrence.target.to_string(),
                },
                kind,
                note,
                form: occurrence.form,
            }
        })
        .collect()
}

/// Each authored Link target, kind, and form in order, without constructing tooltip sentences.
pub(crate) fn read_link_kinds_from_parsed<'a>(
    body: &'a str,
    links: &'a LinkBody<'a>,
) -> impl Iterator<Item = (&'a str, RelationKind, LinkForm)> {
    let mut previous = None;
    links.occurrences().iter().map(move |occurrence| {
        let kind = link_kind(body, occurrence, &mut previous);
        (occurrence.target, kind, occurrence.form)
    })
}

fn link_kind(
    body: &str,
    occurrence: &LinkOccurrence<'_>,
    previous: &mut Option<(usize, RelationKind)>,
) -> RelationKind {
    // A Term use has its own kind and leaves the preceding ordinary Link available to share.
    if occurrence.form == LinkForm::Term {
        return RelationKind::Term;
    }
    ordinary_link_kind(body, occurrence.macro_range.start, occurrence.macro_range.end, previous)
}

pub(crate) fn ordinary_link_kind(
    body: &str,
    range_start: usize,
    range_end: usize,
    previous: &mut Option<(usize, RelationKind)>,
) -> RelationKind {
    let start = sentence_start(body, range_start);
    // After a Link earlier in the same sentence, only the words since it count.
    let shared = previous.filter(|&(end, _)| end > start);
    let from = shared.map_or(start, |(end, _)| end);
    let kind = RelationKind::announced_in(&body[from..range_start])
        .or(shared.map(|(_, kind)| kind))
        .unwrap_or(RelationKind::Refers);
    *previous = Some((range_end, kind));
    kind
}

pub(crate) fn announced_kinds_from_spans(
    body: &str,
    spans: &[(u32, u32, Option<u32>)],
    targets: &[String],
) -> Vec<(String, &'static str)> {
    let mut previous = None;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &(start, end, target_idx) in spans {
        let kind = ordinary_link_kind(body, start as usize, end as usize, &mut previous);
        if let Some(idx) = target_idx
            && kind.names_a_relation()
            && seen.insert(idx)
        {
            out.push((targets[idx as usize].clone(), kind.id()));
        }
    }
    out
}

/// Every model a Card belongs to, by Model Card address. A Model Card is its
/// own model. A Model part belongs to the Model Card it is filed under, if
/// any, then to every other Model Card that links it, in Folgezettel order.
/// Any other Card belongs to no model.
#[cfg(test)]
fn heads(
    address: &str,
    by_address: &BTreeMap<String, Card>,
    inbound: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    heads_with(address, by_address, inbound, &str::to_string)
}

pub(crate) fn heads_with(
    address: &str,
    by_address: &BTreeMap<String, Card>,
    _inbound: &BTreeMap<String, BTreeSet<String>>,
    resolve: &impl Fn(&str) -> String,
) -> Vec<String> {
    let Some(card) = by_address.get(address) else {
        return Vec::new();
    };
    if card.card_type != CardType::Model || crate::coord::is_handle(address) {
        return Vec::new();
    }
    if card.facet.is_none() {
        return vec![address.to_string()];
    }
    let parsed = by_address
        .values()
        .filter(|card| card.card_type == CardType::Model)
        .filter_map(|card| {
            crate::parse_card_text(&card.text)
                .ok()
                .map(|parsed| (card.address.clone(), parsed))
        })
        .collect::<BTreeMap<_, _>>();
    ModelIndex::new(by_address, &parsed, resolve).heads(address).to_vec()
}

/// How an `**引入**` line takes a building block in (#205, docs/model-shared-blocks-proposal.md D1):
/// `单卡` the named Card alone, `整块` (or no word) the Card and its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportMode {
    Card,
    Block,
}

/// One line of a Model Card's `**引入**` section: the Card it names and how it takes it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImportLine {
    pub(crate) target: String,
    pub(crate) mode: ImportMode,
    malformed: bool,
}

impl ImportLine {
    pub(crate) fn link_target(&self) -> Option<&str> {
        (!self.malformed).then_some(self.target.as_str())
    }
}

/// The lines inside the sections called `names`: from a bold label (`**引入**`) or a heading
/// (`## 引入`) up to the next one. A bold label may carry its list on the same line.
/// Fenced code cannot open or close a section or contribute items to it.
fn section_lines<'a>(body: &'a str, names: &[&str]) -> Vec<&'a str> {
    named_section_lines(body, names).unwrap_or_default()
}

/// An empty section still has a heading. Skip every line in a fenced example.
/// Content readers project images before calling this; authored Link readers pass the original body.
pub(crate) fn named_section_lines<'a>(body: &'a str, names: &[&str]) -> Option<Vec<&'a str>> {
    let mut fences = zt_check::text::fenced_code_ranges(body).into_iter().peekable();
    let mut inside = false;
    let mut lines = Vec::new();
    let mut found = false;
    let mut offset = 0;
    for raw_line in body.split_inclusive('\n') {
        let start = offset;
        offset += raw_line.len();
        while fences.peek().is_some_and(|fence| fence.end <= start) {
            fences.next();
        }
        if fences.peek().is_some_and(|fence| fence.contains(&start)) {
            continue;
        }
        let line = raw_line.lines().next().unwrap_or_default();
        let trimmed = line.trim_start();
        let section = trimmed
            .strip_prefix("**")
            .and_then(|rest| rest.split_once("**"))
            .or_else(|| {
                trimmed.starts_with('#').then(|| (trimmed.trim_start_matches('#').trim(), ""))
            });
        if let Some((label, rest)) = section {
            let label = label.trim().trim_end_matches(['：', ':']).trim();
            inside = names.iter().any(|name| label.eq_ignore_ascii_case(name));
            if inside {
                found = true;
                lines.push(rest.trim_start_matches(|c: char| {
                    c.is_whitespace() || matches!(c, '：' | ':')
                }));
            }
        } else if inside {
            lines.push(line);
        }
    }
    found.then_some(lines)
}

/// The ordinary Link targets of some lines (a Term use names a word, never a part), in order.
pub(crate) fn line_targets(lines: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for line in lines {
        for occurrence in LinkBody::for_rendering(line).occurrences() {
            if occurrence.form == LinkForm::Ordinary && !found.iter().any(|t| t == occurrence.target) {
                found.push(occurrence.target.to_string());
            }
        }
    }
    found
}

/// The authored import items in order. Keep malformed items so the build can report their text.
pub(crate) fn import_lines(body: &str) -> Vec<ImportLine> {
    let body = without_images_or_definitions(body);
    let mut lines = Vec::new();
    let mut seen = BTreeSet::new();
    for line in section_lines(&body, &["引入"]) {
        let text = line.trim();
        let text = text
            .strip_prefix(['-', '*', '+'])
            .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
            .map_or(text, str::trim_start);
        if text.is_empty() {
            continue;
        }
        let mode = if text.starts_with("单卡") {
            ImportMode::Card
        } else {
            ImportMode::Block
        };
        let target = LinkBody::parse(text).ok().and_then(|links| {
            links.occurrences().iter()
                .find(|link| link.form == LinkForm::Ordinary)
                .map(|link| link.target.to_string())
        });
        match target {
            Some(target) if seen.insert(target.clone()) => {
                lines.push(ImportLine { target, mode, malformed: false });
            }
            Some(_) => {}
            None => lines.push(ImportLine {
                target: text.to_string(),
                mode,
                malformed: true,
            }),
        }
    }
    lines
}

/// The Cards a Model Card names in its structure: the Links of its `结构` section and of any line
/// that opens with `结构：`. A part of another model named here is a legacy share (`（共用）`).
fn structure_targets(body: &str, resolve: &impl Fn(&str) -> String) -> BTreeSet<String> {
    let body = without_images_or_definitions(body);
    let mut lines = section_lines(&body, &["结构"]);
    lines.extend(body.lines().filter(|line| {
        let t = line.trim_start();
        t.starts_with("结构：") || t.starts_with("结构:")
    }));
    line_targets(&lines).into_iter().map(|at| resolve(&at)).collect()
}

/// Whether `address` lies in the block of `root` (#205, D2a): the root itself, or a Card under one of
/// its Side successors. A Direct successor (`root|1` under a root that ends in a letter, `root+1`
/// under a numbered one) is the next step of a line, so a block stops at a chapter boundary.
pub(crate) fn in_block(address: &str, root: &str) -> bool {
    address == root
        || address
            .strip_prefix(root)
            .and_then(|rest| rest.strip_prefix('|'))
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_lowercase())
}

/// One import of a model, expanded (#205): the root its line names, how it takes it in, the home
/// model, the block's parts in Folgezettel order, and the closure, the parts of the home model the
/// block rests on, in the order they were reached.
#[derive(Clone, Debug)]
pub(crate) struct Expanded {
    pub(crate) root: String,
    pub(crate) mode: &'static str,
    pub(crate) home: Option<String>,
    pub(crate) block: Vec<String>,
    pub(crate) closure: Vec<String>,
}

struct ImportRecord {
    line: ImportLine,
    expanded: Option<Expanded>,
}

fn expanded_imports(imports: &[ImportRecord]) -> impl Iterator<Item = &Expanded> {
    imports.iter().filter_map(|import| import.expanded.as_ref())
}

fn is_model_part(card: &Card) -> bool {
    card.card_type == CardType::Model && card.facet.is_some() && !crate::coord::is_handle(&card.address)
}

#[derive(Default)]
struct Filing<'a> {
    home: BTreeMap<&'a str, String>,
    parts: BTreeMap<String, Vec<&'a Card>>,
}

impl<'a> Filing<'a> {
    fn of(by_address: &'a BTreeMap<String, Card>) -> Self {
        let mut filing = Self::default();
        for card in by_address.values().filter(|card| is_model_part(card)) {
            if let Some(head) = find_head(crate::parent_location(&card.address), |at| {
                by_address.get(at).map(|card| (card.card_type, card.facet.is_some()))
            }) {
                filing.home.insert(&card.address, head.clone());
                filing.parts.entry(head).or_default().push(card);
            }
        }
        for parts in filing.parts.values_mut() {
            parts.sort_by(|a, b| address_order(&a.address, &b.address));
        }
        filing
    }

    fn home(&self, at: &str) -> Option<&str> {
        self.home.get(at).map(String::as_str)
    }

    fn parts(&self, head: &str) -> &[&'a Card] {
        self.parts.get(head).map_or(&[], Vec::as_slice)
    }
}

/// The rests-on targets of a Card's body, in order.
fn rests_on_targets(at: &str, body: &str, resolve: &impl Fn(&str) -> String) -> Vec<String> {
    read_links_with(body, str::to_string, resolve)
        .into_iter()
        .filter(|read| read.kind == RelationKind::RestsOn && read.target != at)
        .map(|read| read.target)
        .collect()
}

/// The imports of the Model Card `head`, expanded: a `单卡` line takes its part alone; a `整块` line
/// takes the block of its part (`in_block`) and the closure: every part filed in the same home model
/// that a Card of the block rests on, recursively. A line that names no part of another model
/// expands to nothing (the build report names it as an `import_target` fault).
#[cfg(test)]
fn expand_imports(
    head: &str,
    lines: &[ImportLine],
    by_address: &BTreeMap<String, Card>,
    body_of: &dyn Fn(&str) -> String,
) -> Vec<Expanded> {
    expand_imports_with(head, lines, by_address, &body_of, &str::to_string)
}

/// Expand authored imports using the caller's current addresses for permanent Handles.
pub(crate) fn expand_imports_with<B: AsRef<str>>(
    head: &str,
    lines: &[ImportLine],
    by_address: &BTreeMap<String, Card>,
    body_of: &impl Fn(&str) -> B,
    resolve: &impl Fn(&str) -> String,
) -> Vec<Expanded> {
    let filing = Filing::of(by_address);
    lines.iter()
        .filter_map(|line| expand_import(head, line, by_address, &filing, body_of, resolve))
        .collect()
}

fn expand_import<B: AsRef<str>>(
    head: &str,
    line: &ImportLine,
    by_address: &BTreeMap<String, Card>,
    filing: &Filing<'_>,
    body_of: &impl Fn(&str) -> B,
    resolve: &impl Fn(&str) -> String,
) -> Option<Expanded> {
    let root = resolve(line.link_target()?);
    let card = by_address.get(&root)?;
    if card.card_type != CardType::Model || root == head || crate::coord::is_handle(&root) {
        return None;
    }
    // A whole model (#208): every part filed under its Model Card.
    if card.facet.is_none() {
        if line.mode == ImportMode::Card {
            return None;
        }
        let block = filing.parts(&root).iter().map(|card| card.address.clone()).collect();
        return Some(Expanded {
            home: Some(root.clone()),
            root,
            mode: "model",
            block,
            closure: Vec::new(),
        });
    }
    let home = filing.home(&root)?;
    if home == head {
        return None;
    }
    let (mode, block) = match line.mode {
        ImportMode::Card => ("card", vec![root.clone()]),
        ImportMode::Block => {
            let block = filing.parts(home).iter()
                .filter(|card| in_block(&card.address, &root))
                .map(|card| card.address.clone())
                .collect::<Vec<_>>();
            ("block", block)
        }
    };
    let mut closure = Vec::new();
    if line.mode == ImportMode::Block {
        let mut seen = block.iter().cloned().collect::<BTreeSet<_>>();
        let mut queue = block.clone();
        let mut next = 0;
        while next < queue.len() {
            let at = queue[next].clone();
            next += 1;
            for target in rests_on_targets(&at, body_of(&at).as_ref(), resolve) {
                if filing.home(&target) == Some(home) && seen.insert(target.clone()) {
                    closure.push(target.clone());
                    queue.push(target);
                }
            }
        }
    }
    Some(Expanded { root, mode, home: Some(home.to_string()), block, closure })
}

/// Authored ordinary links first, then filed parts, then each accepted block and its closure.
fn parts_with_filing<'a>(
    head: &str,
    by_address: &'a BTreeMap<String, Card>,
    body: &str,
    filing: &Filing<'a>,
    imports: &[ImportRecord],
    resolve: &impl Fn(&str) -> String,
) -> Vec<&'a Card> {
    let mut parts = Vec::new();
    let mut named = BTreeSet::new();
    let declared = imports
        .iter()
        .filter_map(|import| import.line.link_target())
        .map(resolve)
        .collect::<BTreeSet<_>>();
    let imported = expanded_imports(imports).map(|import| import.root.as_str()).collect::<BTreeSet<_>>();
    if let Ok(links) = LinkBody::parse(body) {
        for occurrence in links.occurrences() {
            // A Term use names a word, never a part (S16, #158; design 10.2).
            if occurrence.form == LinkForm::Term {
                continue;
            }
            let target = resolve(occurrence.target);
            if let Some(card) = by_address.get(&target)
                && is_model_part(card)
                && (!declared.contains(&target) || imported.contains(target.as_str()))
                && named.insert(card.address.as_str())
            {
                parts.push(card);
            }
        }
    }
    parts.extend(filing.parts(head).iter().copied().filter(|card| named.insert(&card.address)));
    // The blocks and closures the `**引入**` section takes in (#205).
    for import in expanded_imports(imports) {
        for at in import.block.iter().chain(&import.closure) {
            if let Some(card) = by_address.get(at)
                && named.insert(&card.address)
            {
                parts.push(card);
            }
        }
    }
    parts
}

pub(crate) struct ModelIndex {
    filed_head_by_part: BTreeMap<String, String>,
    parts_by_head: BTreeMap<String, Vec<String>>,
    heads_by_part: BTreeMap<String, Vec<String>>,
    imports_by_head: BTreeMap<String, Vec<ImportRecord>>,
}

impl ModelIndex {
    pub(crate) fn new(
        by_address: &BTreeMap<String, Card>,
        parsed: &BTreeMap<String, crate::ParsedCard>,
        resolve: &impl Fn(&str) -> String,
    ) -> Self {
        let filing = Filing::of(by_address);
        let body_of = |at: &str| parsed.get(at).map_or("", |parsed| parsed.body.as_ref());
        let mut parts_by_head = BTreeMap::new();
        let mut heads_by_part: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut imports_by_head = BTreeMap::new();
        for head in by_address.values().filter(|card| {
            card.card_type == CardType::Model
                && card.facet.is_none()
                && !crate::coord::is_handle(&card.address)
        }) {
            let body = body_of(&head.address);
            let imports = import_lines(body)
                .into_iter()
                .map(|line| {
                    let expanded = expand_import(&head.address, &line, by_address, &filing, &body_of, resolve);
                    ImportRecord { line, expanded }
                })
                .collect::<Vec<_>>();
            let parts = parts_with_filing(&head.address, by_address, body, &filing, &imports, resolve);
            for part in &parts {
                heads_by_part.entry(part.address.clone()).or_default().push(head.address.clone());
            }
            parts_by_head.insert(head.address.clone(), parts.into_iter().map(|part| part.address.clone()).collect());
            if !imports.is_empty() {
                imports_by_head.insert(head.address.clone(), imports);
            }
        }
        for (part, heads) in &mut heads_by_part {
            let home = filing.home(part);
            heads.sort_by(|a, b| {
                (home != Some(a.as_str())).cmp(&(home != Some(b.as_str())))
                    .then_with(|| address_order(a, b))
            });
        }
        let filed_head_by_part = filing.home.into_iter().map(|(part, head)| (part.to_string(), head)).collect();
        Self { filed_head_by_part, parts_by_head, heads_by_part, imports_by_head }
    }

    pub(crate) fn heads(&self, address: &str) -> &[String] {
        if let Some((head, _)) = self.parts_by_head.get_key_value(address) {
            std::slice::from_ref(head)
        } else {
            self.heads_by_part.get(address).map_or(&[], Vec::as_slice)
        }
    }

    pub(crate) fn parts(&self, head: &str) -> &[String] {
        self.parts_by_head.get(head).map_or(&[], Vec::as_slice)
    }

    fn home(&self, part: &str) -> Option<&str> {
        self.filed_head_by_part.get(part).map(String::as_str)
    }

    fn imports(&self, head: &str) -> &[ImportRecord] {
        self.imports_by_head.get(head).map_or(&[], Vec::as_slice)
    }
}

/// The structure of the model a Card belongs to, computed over a set of
/// Cards. `None` when the Card is neither a Model Card nor a Model part. A
/// part in several models is shown in the first of them; `models` lists all.
///
/// `relations` lists every Link from one part to another, once per pair, with
/// its kind and the sentence that makes it; `loose` lists the parts in no
/// relation. `neighbours` lists the Links between the model's Cards and Cards
/// outside it (tree roots aside), either way, with their kind and sentence:
/// the model's place in the rest of the slip-box.
#[cfg(test)]
fn structure(
    address: &str,
    by_address: &BTreeMap<String, Card>,
    parsed: &BTreeMap<String, crate::ParsedCard>,
    inbound: &BTreeMap<String, BTreeSet<String>>,
) -> Option<Value> {
    structure_in_with(address, None, by_address, parsed, inbound, &str::to_string)
}

#[cfg(test)]
fn structure_in_with(
    address: &str,
    prefer: Option<&str>,
    by_address: &BTreeMap<String, Card>,
    parsed: &BTreeMap<String, crate::ParsedCard>,
    inbound: &BTreeMap<String, BTreeSet<String>>,
    resolve: &impl Fn(&str) -> String,
) -> Option<Value> {
    let membership = ModelIndex::new(by_address, parsed, resolve);
    let math_index = std::sync::OnceLock::new();
    let citers_builds = std::sync::atomic::AtomicUsize::new(0);
    structure_in_indexed(address, prefer, by_address, parsed, inbound, resolve, &membership, || {
        crate::math::View {
            by_address,
            parsed,
            inbound,
            membership: &membership,
            index: math_index.get_or_init(|| crate::math::MathIndex::new(by_address, parsed, resolve)),
            resolve,
            citers_builds: &citers_builds,
        }
    })
}

/// A shared part is read as a member of `prefer` when it belongs to that model.
pub(crate) fn structure_in_indexed<'a>(
    address: &str,
    prefer: Option<&str>,
    by_address: &BTreeMap<String, Card>,
    parsed: &BTreeMap<String, crate::ParsedCard>,
    inbound: &BTreeMap<String, BTreeSet<String>>,
    resolve: &impl Fn(&str) -> String,
    membership: &ModelIndex,
    math_view: impl FnOnce() -> crate::math::View<'a>,
) -> Option<Value> {
    let card = by_address.get(address)?;
    if card.card_type != CardType::Model || crate::coord::is_handle(address) {
        return None;
    }
    let title = |at: &str| {
        parsed
            .get(at)
            .map(|parsed| parsed.title.clone())
            .unwrap_or_default()
    };
    let body_of = |at: &str| {
        parsed
            .get(at)
            .map(|parsed| parsed.body.as_ref())
            .unwrap_or_default()
    };
    let reference = |at: &str| json!({ "address": at, "title": title(at) });
    let mut models = membership.heads(address).to_vec();
    if let Some(at) = prefer.and_then(|p| models.iter().position(|m| m == p)) {
        let chosen = models.remove(at);
        models.insert(0, chosen);
    }
    let Some(head) = models.first().cloned() else {
        return Some(json!({
            "head": null,
            "level": null,
            "form": null,
            "math": null,
            "models": [],
            "facet": card.facet.as_ref().map(Facet::id),
            "emphasis": card.emphasis.map(Emphasis::id),
            "parts": [],
            "relations": [],
            "loose": [],
            "neighbours": [],
            "discussion": 0,
            "issues": [format!(
                "`{}` is a Model part ({}) but belongs to no model: file it under a Model Card, or link it from one",
                card.address,
                card.facet.as_ref().map(Facet::id).unwrap_or_default()
            )],
        }));
    };
    let parts = membership.parts(&head).iter().map(|at| &by_address[at]).collect::<Vec<_>>();
    let parts = parts.as_slice();
    let facet_of = parts
        .iter()
        .map(|part| {
            (
                part.address.as_str(),
                part.facet.as_ref().map(Facet::id).unwrap_or_default(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let members = std::iter::once(head.clone())
        .chain(parts.iter().map(|part| part.address.clone()))
        .collect::<BTreeSet<_>>();
    let name = |at: &str| {
        let target = resolve(at);
        facet_of.get(target.as_str()).map_or_else(
            || {
                if target == head {
                    "模型".to_string()
                } else {
                    at.to_string()
                }
            },
            |facet| (*facet).to_string(),
        )
    };
    // Outside Cards worth showing beside the model: not its own, not a tree root.
    let outside = |at: &str| {
        !members.contains(at)
            && by_address
                .get(at)
                .is_some_and(|card| !crate::is_tree_root(card))
    };
    let neighbour = |way: &str, from: &str, to: &str, read: &LinkRead| {
        let other = if way == "in" { from } else { to };
        let card = &by_address[other];
        json!({
            "way": way,
            "from": from,
            "to": to,
            "kind": read.kind.id(),
            "note": read.note,
            "card": {
                "address": other,
                "title": title(other),
                "type": card.card_type.id(),
                "facet": card.facet.as_ref().map(Facet::id),
            },
        })
    };
    let mut relations = Vec::new();
    let mut related = BTreeSet::new();
    let mut neighbours = Vec::new();
    let mut met = BTreeSet::new();
    // A Term use is no reasoning Link (S16, #158; design 10.2): the model's relations and its
    // neighbours are built from ordinary Links only, so a word reference never becomes an
    // argument or a way out of the model.
    let reasoning = |at: &str| {
        read_links_with(body_of(at), name, resolve)
            .into_iter()
            .filter(|read| !read.kind.is_term())
            .collect::<Vec<_>>()
    };
    let head_reads = reasoning(&head);
    for read in &head_reads {
        if outside(&read.target) && met.insert((head.clone(), read.target.clone())) {
            neighbours.push(neighbour("out", &head, &read.target, read));
        }
    }
    let mut part_values = Vec::new();
    for part in parts {
        let reads = reasoning(&part.address);
        let mut seen = BTreeSet::new();
        for read in &reads {
            if read.target == part.address {
                continue;
            }
            if facet_of.contains_key(read.target.as_str()) {
                if seen.insert(read.target.as_str()) {
                    related.insert(part.address.clone());
                    related.insert(read.target.clone());
                    relations.push(json!({
                        "from": part.address,
                        "to": read.target,
                        "kind": read.kind.id(),
                        "note": read.note,
                    }));
                }
            } else if outside(&read.target)
                && met.insert((part.address.clone(), read.target.clone()))
            {
                neighbours.push(neighbour("out", &part.address, &read.target, read));
            }
        }
        part_values.push(json!({
            "address": part.address,
            "title": title(&part.address),
            "facet": part.facet.as_ref().map(Facet::id),
            "emphasis": part.emphasis.map(Emphasis::id),
            "filed": membership.home(&part.address) == Some(head.as_str()),
            "also": membership.heads(&part.address)
                .iter()
                .filter(|other| **other != head)
                .map(|other| reference(other))
                .collect::<Vec<_>>(),
            "links": reads
                .iter()
                .map(|read| read.target.as_str())
                .filter(|target| members.contains(*target) && *target != part.address)
                .collect::<BTreeSet<_>>(),
        }));
    }
    // Links into the model, in the words of the Cards that write them.
    for member in std::iter::once(&head).chain(parts.iter().map(|part| &part.address)) {
        for source in inbound.get(member).into_iter().flatten() {
            if !outside(source) {
                continue;
            }
            let reads = reasoning(source);
            if let Some(read) = reads.iter().find(|read| read.target == *member)
                && met.insert((source.clone(), member.clone()))
            {
                neighbours.push(neighbour("in", source, member, read));
            }
        }
    }
    let loose = parts
        .iter()
        .filter(|part| !related.contains(&part.address))
        .map(|part| part.address.clone())
        .collect::<Vec<_>>();
    // Cards outside the model that link any of its Cards: its discussion.
    let discussion = members
        .iter()
        .flat_map(|member| inbound.get(member).into_iter().flatten())
        .filter(|source| !members.contains(*source))
        .collect::<BTreeSet<_>>();
    let level = by_address[&head].level;
    let form = by_address[&head].form;
    let authored_imports = membership.imports(&head);
    let named_shares = structure_targets(body_of(&head), resolve);
    let build = build_report(
        &head, level, parts, by_address, parsed, &name, authored_imports, membership, resolve,
        &named_shares,
    );
    let math = match form {
        Some(crate::math::MathForm::Theory) => crate::math::theory_report(&math_view(), &head),
        Some(form) => crate::math::unit_report(
            &math_view(),
            &head,
            form,
            level,
            build["order"].as_array().map_or(&[][..], Vec::as_slice),
        ),
        None => Value::Null,
    };
    let mut build = build;
    let divisions = parse_divisions(body_of(&head), resolve);
    let order = build["order"].as_array().map_or(&[][..], Vec::as_slice);
    let faults = part_faults(order, &divisions);
    build["parts"] = json!(faults);
    let imports = imports_report(
        &head, authored_imports, &build, by_address, membership, &title, &named_shares,
    );
    let badge_mode = |model_addr: &str| -> BadgeMode {
        let Some(card) = by_address.get(model_addr) else {
            return BadgeMode::None;
        };
        if card.level == Some(Level::Empirical) {
            BadgeMode::Empirical
        } else if card.form.is_none() && card.level == Some(Level::Formal) {
            BadgeMode::Formal
        } else {
            BadgeMode::None
        }
    };
    let (blocks, block_edges) = blocks_report_with(
        &head,
        build["order"].as_array().map_or(&[][..], Vec::as_slice),
        &relations,
        &body_of,
        imports.as_array().map_or(&[][..], Vec::as_slice),
        &badge_mode,
        &divisions,
    );
    let lent = lent_report(&head, &members, inbound, membership, &title);
    Some(json!({
        "head": reference(&head),
        "level": level.map(Level::id),
        "form": form.map(crate::math::MathForm::id),
        "math": math,
        "models": models.iter().map(|at| reference(at)).collect::<Vec<_>>(),
        "facet": card.facet.as_ref().map(Facet::id),
        "emphasis": card.emphasis.map(Emphasis::id),
        "head_links": head_reads
            .iter()
            .map(|read| read.target.as_str())
            .filter(|target| members.contains(*target) && *target != head)
            .collect::<BTreeSet<_>>(),
        "parts": part_values,
        "relations": relations,
        "loose": loose,
        "neighbours": neighbours,
        "discussion": discussion.len(),
        "issues": [],
        "imports": imports,
        "lent": lent,
        "build": build,
        "blocks": blocks,
        "block_edges": block_edges,
    }))
}

/// The imports of a model (#205): one entry per valid `**引入**` line, then one per legacy share
/// (a shared part its `结构` names; a `false_share` is no import), each with its root, mode, home
/// model and members.
fn imports_report(
    head: &str,
    imports: &[ImportRecord],
    build: &Value,
    by_address: &BTreeMap<String, Card>,
    membership: &ModelIndex,
    title: &dyn Fn(&str) -> String,
    named_shares: &BTreeSet<String>,
) -> Value {
    let order = build["order"].as_array().map_or(&[][..], Vec::as_slice);
    let shared = order.iter().filter(|e| e["line"] == "shared").collect::<Vec<_>>();
    // What a block gives its borrowers (D4): its result Cards and its notation Cards.
    let facet_starts = |at: &str, prefixes: &[&str]| {
        by_address
            .get(at)
            .and_then(|card| card.facet.as_ref())
            .is_some_and(|facet| prefixes.iter().any(|p| facet.id().starts_with(p)))
    };
    let home = |at: &str| membership.heads(at).iter().find(|model| model.as_str() != head);
    let taken = |list: &[String]| {
        list.iter()
            .filter(|at| shared.iter().any(|e| e["address"] == json!(at)))
            .cloned()
            .collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for import in expanded_imports(imports) {
        let members = taken(&import.block);
        if members.is_empty() {
            continue;
        }
        let results = members.iter().filter(|at| facet_starts(at, &["结果", "命题", "定理", "引理", "推论"])).collect::<Vec<_>>();
        let notation = members.iter().filter(|at| facet_starts(at, &["符号"])).collect::<Vec<_>>();
        out.push(json!({
            "root": import.root, "title": title(&import.root), "mode": import.mode, "home": import.home,
            "members": members, "closure": taken(&import.closure),
            "interface": { "results": results, "notation": notation },
        }));
    }
    for e in shared.iter().filter(|e| e["legacy"] == json!(true)) {
        let Some(at) = e["address"].as_str().filter(|at| named_shares.contains(*at)) else {
            continue;
        };
        out.push(json!({ "root": at, "title": title(at), "mode": "legacy", "home": home(at), "members": [at], "closure": [] }));
    }
    json!(out)
}

/// The models that import a building block of the model `head` (#209): each Model Card whose
/// `**引入**` section names this Model Card or one of its members filed here, with those roots in
/// the order of its lines.
fn lent_report(
    head: &str,
    members: &BTreeSet<String>,
    inbound: &BTreeMap<String, BTreeSet<String>>,
    membership: &ModelIndex,
    title: &dyn Fn(&str) -> String,
) -> Value {
    let own = |at: &str| at == head || membership.home(at) == Some(head);
    let mut borrowers = BTreeSet::new();
    for member in members.iter().filter(|at| own(at)) {
        for source in inbound.get(member).into_iter().flatten() {
            if source != head && !membership.imports(source).is_empty() {
                borrowers.insert(source.clone());
            }
        }
    }
    let mut out = Vec::new();
    let mut borrowers = borrowers.into_iter().collect::<Vec<_>>();
    borrowers.sort_by(|a, b| address_order(a, b));
    for model in borrowers {
        let roots = expanded_imports(membership.imports(&model))
            .map(|import| import.root.as_str())
            .filter(|at| own(at))
            .collect::<Vec<_>>();
        if !roots.is_empty() {
            out.push(json!({ "model": model, "title": title(&model), "roots": roots }));
        }
    }
    json!(out)
}

/// #199 (B1, docs/model-board-blocks-proposal.md P1/P7): the model as blocks for the GUI. A block is
/// one main-line part with every part filed under it; its direct Side parts are its children, each
/// with the chain filed under it as its proof. A model whose main-line parts hold no Side parts (a
/// flat model) starts a block at each main-line part that is not a Derivation part instead. The parts
/// shared from other models make one `shared` block before the setting: the build places each before
/// the step that needs it, so a Link that rests on one is never forward. Parts filed under the Model
/// Card itself make one last `aside` block.
/// The parts (range blocks) come from the head's `**分部**` section: `- <name>：[[<main part>]] 起`.
/// Each block's `lead` is the first sentence of its card's `**直觉**`, the line its tray opens with.
/// `block_edges` aggregates the relations between Cards of different blocks by block pair and kind.
/// Which board badge renderer governs a block, dispatched by the owning model's level and form
/// (proposal §10) rather than calling `empirical::badge` unconditionally.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BadgeMode {
    Empirical,
    Formal,
    None,
}

#[cfg(test)]
#[cfg(test)]
fn blocks_report<'b>(head: &str, order: &[Value], relations: &[Value], body_of: &dyn Fn(&str) -> &'b str) -> (Vec<Value>, Vec<Value>) {
    let divisions = parse_divisions(body_of(head), &str::to_string);
    blocks_report_with(head, order, relations, body_of, &[], &|_| BadgeMode::None, &divisions)
}

/// `blocks_report` with the model's `imports` (#209): each import's shared Cards make their own
/// `shared` block (`引入：<root title>`, with its `import`, `home` and `mode`), before the setting
/// in build order (premises first, so no import rests on a later one); the legacy shares make one `共用前提` block after them. An
/// import block's children are its top Cards (a Card under another's Side successors folds into
/// that Card's proof), then its closure Cards, each marked `premise`.
fn blocks_report_with<'b>(
    head: &str,
    order: &[Value],
    relations: &[Value],
    body_of: &dyn Fn(&str) -> &'b str,
    imports: &[Value],
    badge_mode: &dyn Fn(&str) -> BadgeMode,
    divisions: &[(String, String)],
) -> (Vec<Value>, Vec<Value>) {
    let own_mode = badge_mode(head);
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let mains: Vec<&Value> = order.iter().filter(|e| e["line"] == "main").collect();
    let under = |a: &str, b: &str| a.len() > b.len() && a.starts_with(b) && a.as_bytes()[b.len()] == b'|';
    let chaptered = order
        .iter()
        .any(|e| e["line"] != "main" && mains.iter().any(|m| under(&s(e, "address"), &s(m, "address"))));
    // The block of each main-line part.
    let mut block_of_main: BTreeMap<String, usize> = BTreeMap::new();
    let mut heads: Vec<&Value> = Vec::new();
    for m in &mains {
        let derivation = m["derivation"] == json!(true);
        if chaptered || !derivation || heads.is_empty() {
            heads.push(m);
        }
        block_of_main.insert(s(m, "address"), heads.len() - 1);
    }
    let aside = heads.len();
    let shared = aside + 1;
    // One more block per import that owns a shared Card; the legacy shares stay in `shared`.
    // In build order (each import where its first Card stands), so an import never rests on a later one.
    let first = |i: &Value| order.iter().position(|e| e["line"] == "shared" && e["import"] == i["root"]);
    let mut groups = imports
        .iter()
        .filter(|i| i["mode"] != "legacy" && first(i).is_some())
        .collect::<Vec<_>>();
    groups.sort_by_key(|i| first(i));
    let group_of = |e: &Value| groups.iter().position(|i| e["import"] == i["root"]).map(|k| shared + 1 + k);
    let block_of = |address: &str| -> Option<usize> {
        if let Some(&b) = block_of_main.get(address) {
            return Some(b);
        }
        block_of_main
            .iter()
            .filter(|(m, _)| under(address, m))
            .max_by_key(|(m, _)| m.len())
            .map(|(_, &b)| b)
    };
    let mut members: Vec<Vec<&Value>> = vec![Vec::new(); heads.len() + 2 + groups.len()];
    let mut card_block: BTreeMap<String, usize> = BTreeMap::new();
    for e in order {
        let at = s(e, "address");
        let b = if e["line"] == "shared" { group_of(e).unwrap_or(shared) } else { block_of(&at).unwrap_or(aside) };
        members[b].push(e);
        card_block.insert(at, b);
    }
    // Parts from the head's `**分部**` section.
    let starts: BTreeMap<&str, &str> = divisions.iter().map(|(name, at)| (at.as_str(), name.as_str())).collect();
    let mut part: Option<String> = None;
    let mut blocks = Vec::new();
    for (i, h) in heads.iter().enumerate() {
        let at = s(h, "address");
        if let Some(name) = starts.get(at.as_str()) {
            part = Some((*name).to_string());
        }
        let children: Vec<Value> = members[i]
            .iter()
            .filter(|e| s(e, "address") != at && (if chaptered { e["line"] != "main" && is_child(&s(e, "address"), &at) } else { true }))
            .map(|e| child_value(e, &members[i], body_of, own_mode))
            .collect();
        let kind = if i == 0 && s(h, "facet").starts_with("设定") { "setting" } else { "chapter" };
        blocks.push(json!({
            "id": format!("b{i}"), "head": at, "title": s(h, "title"), "facet": h["facet"], "emphasis": h["emphasis"],
            "kind": kind, "part": part, "members": members[i].len(), "chaptered": chaptered, "children": children,
            "lead": lead(body_of(&at)),
        }));
    }
    if !members[aside].is_empty() {
        let children: Vec<Value> = members[aside]
            .iter()
            .filter(|e| is_child(&s(e, "address"), head))
            .map(|e| child_value(e, &members[aside], body_of, own_mode))
            .collect();
        blocks.push(json!({
            "id": format!("b{aside}"), "head": head, "title": "旁注", "facet": null, "emphasis": null,
            "kind": "aside", "part": null, "members": members[aside].len(), "chaptered": chaptered, "children": children,
        }));
    }
    if !members[shared].is_empty() {
        let tops = |e: &&&Value| !members[shared].iter().any(|m| under(&s(e, "address"), &s(m, "address")));
        let children: Vec<Value> = members[shared]
            .iter()
            .filter(tops)
            .map(|e| {
                let home_mode = e["home"].as_str().map(badge_mode).unwrap_or(BadgeMode::None);
                child_value(e, &members[shared], body_of, home_mode)
            })
            .collect();
        blocks.insert(0, json!({
            "id": format!("b{shared}"), "head": head, "title": "共用前提", "facet": null, "emphasis": null,
            "kind": "shared", "part": null, "members": members[shared].len(), "chaptered": chaptered, "children": children,
        }));
    }
    for (k, import) in groups.iter().enumerate().rev() {
        let b = shared + 1 + k;
        let cards = &members[b];
        let import_mode = import["home"].as_str().map(badge_mode).unwrap_or(BadgeMode::None);
        let own = cards.iter().filter(|e| e["premise"] != json!(true)).copied().collect::<Vec<_>>();
        let tops = own
            .iter()
            .filter(|e| !own.iter().any(|o| o["address"] != e["address"] && in_block(&s(e, "address"), &s(o, "address"))))
            .collect::<Vec<_>>();
        let mut children = tops
            .iter()
            .map(|e| {
                let at = s(e, "address");
                let facet = e["facet"].as_str().unwrap_or_default();
                let proof: Vec<String> = if import_mode == BadgeMode::Formal
                    && matches!(formal::role_of(facet), Some(formal::FormalRole::Result | formal::FormalRole::Benchmark))
                {
                    formal::proof_route_addresses(&at, body_of(&at), &own).into_iter().map(str::to_string).collect()
                } else {
                    own.iter().map(|o| s(o, "address")).filter(|o| *o != at && in_block(o, &at)).collect()
                };
                let badge = match import_mode {
                    BadgeMode::Empirical => empirical::badge(facet, &without_images_or_definitions(body_of(&at))),
                    BadgeMode::Formal => formal::badge(facet, body_of(&at), proof.len()),
                    BadgeMode::None => None,
                };
                json!({
                    "address": at, "title": e["title"], "facet": e["facet"], "emphasis": e["emphasis"],
                    "derivation": e["derivation"] == json!(true),
                    "proof": if proof.is_empty() { Value::Null } else { json!({"first": proof[0], "steps": proof.len(), "addresses": proof}) },
                    "badge": badge,
                })
            })
            .collect::<Vec<_>>();
        for e in cards.iter().filter(|e| e["premise"] == json!(true)) {
            children.push(json!({
                "address": e["address"], "title": e["title"], "facet": e["facet"], "emphasis": e["emphasis"],
                "derivation": e["derivation"] == json!(true), "proof": null, "premise": true,
            }));
        }
        blocks.insert(0, json!({
            "id": format!("b{b}"), "head": head, "title": format!("引入：{}", s(import, "title")), "facet": null, "emphasis": null,
            "kind": "shared", "import": import["root"], "home": import["home"], "mode": import["mode"],
            "part": null, "members": cards.len(), "chaptered": chaptered, "children": children,
        }));
    }
    let mut edges: Vec<Value> = Vec::new();
    for r in relations {
        let (from, to) = (s(r, "from"), s(r, "to"));
        let (Some(&bf), Some(&bt)) = (card_block.get(&from), card_block.get(&to)) else {
            continue;
        };
        if bf == bt {
            continue;
        }
        let (from_block, to_block, kind) = (format!("b{bf}"), format!("b{bt}"), s(r, "kind"));
        match edges.iter_mut().find(|e| e["from_block"] == from_block && e["to_block"] == to_block && e["kind"] == kind) {
            Some(e) => {
                e["count"] = json!(e["count"].as_u64().unwrap_or(0) + 1);
                e["pairs"].as_array_mut().unwrap().push(json!({"from": from, "to": to}));
            }
            None => edges.push(json!({"from_block": from_block, "to_block": to_block, "kind": kind, "count": 1, "pairs": [{"from": from, "to": to}]})),
        }
    }
    (blocks, edges)
}

/// The opening of a card's `**直觉**` section (the marker on its own line or before the text):
/// its first sentence, and the second too when the first is shorter than 20 characters; or None.
fn lead(body: &str) -> Option<String> {
    let projected = without_images_or_definitions(body);
    let mut lines = body.lines().zip(projected.lines()).filter_map(|(raw, line)| {
        let line = line.trim();
        (!line.is_empty() || raw.trim().is_empty()).then_some(line)
    });
    let mut text = String::new();
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("**直觉**") {
            text.push_str(rest.trim_start_matches(['：', ':', ' ']).trim());
            for next in lines.by_ref() {
                if next.is_empty() {
                    if text.is_empty() {
                        continue;
                    }
                    break;
                }
                if next.starts_with("**") {
                    break;
                }
                text.push_str(next);
            }
            break;
        }
    }
    // The board shows the lead as prose: a Term link reads as its label (zt-term-sync and
    // term-relink write them into 直觉 too).
    let text = zt_check::text::strip_term_links(&text);
    let ends: Vec<usize> = text.char_indices().filter(|(_, c)| matches!(c, '。' | '！' | '？')).map(|(i, c)| i + c.len_utf8()).collect();
    let end = match ends.as_slice() {
        [first, second, ..] if text[..*first].chars().count() < 20 => Some(*second),
        [first, ..] => Some(*first),
        [] => None,
    };
    let sentence = end.map_or(text.as_str(), |end| &text[..end]).trim();
    (!sentence.is_empty()).then(|| sentence.to_string())
}

/// The `**分部**` section of a Model Card body: each line `- <name>：[[<main part>]] 起` as
/// (name, address), in order.
fn parse_divisions(body: &str, resolve: &impl Fn(&str) -> String) -> Vec<(String, String)> {
    let body = without_images_or_definitions(body);
    section_lines(&body, &["分部"])
        .into_iter()
        .filter_map(|line| {
            let item = line.trim().strip_prefix("- ")?;
            let links = LinkBody::for_rendering(item);
            let link = links.occurrences().iter().find(|link| link.form == LinkForm::Ordinary)?;
            let name = item.split(['：', ':']).next().unwrap_or_default().trim();
            Some((name.to_string(), resolve(link.target)))
        })
        .collect()
}

/// #204 (B6): the `**分部**` lines that name a Card off the main line, each with its fix.
fn part_faults(order: &[Value], divisions: &[(String, String)]) -> Vec<Value> {
    let main: BTreeSet<&str> = order.iter().filter(|e| e["line"] == "main").filter_map(|e| e["address"].as_str()).collect();
    divisions
        .iter()
        .filter(|(_, at)| !main.contains(at.as_str()))
        .map(|(name, at)| json!({
            "name": name,
            "at": at,
            "fix": format!("the part `{name}` starts at `{at}`, which is not on the main line: name the main-line part (a chapter card) it starts at"),
        }))
        .collect()
}

/// Whether `address` is a direct Side successor of `parent` (`<parent>|<letters>`).
fn is_child(address: &str, parent: &str) -> bool {
    address
        .strip_prefix(parent)
        .and_then(|rest| rest.strip_prefix('|'))
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_lowercase()))
}

/// A block's child: the part, and the chain filed under it as its proof.
/// Dispatches board badges by owning model level/form (`BadgeMode`) and, for Level 2 formal
/// results/benchmarks, counts ONLY `Derivation` and `Argument` Cards on the proof route.
fn child_value<'b>(e: &Value, block: &[&Value], body_of: &dyn Fn(&str) -> &'b str, mode: BadgeMode) -> Value {
    let at = e["address"].as_str().unwrap_or_default();
    let facet = e["facet"].as_str().unwrap_or_default();
    let all_descendants: Vec<&str> = block
        .iter()
        .filter_map(|m| m["address"].as_str())
        .filter(|a| a.len() > at.len() && a.starts_with(at) && a.as_bytes()[at.len()] == b'|')
        .collect();
    let proof: Vec<&str> = if mode == BadgeMode::Formal
        && matches!(formal::role_of(facet), Some(formal::FormalRole::Result | formal::FormalRole::Benchmark))
    {
        formal::proof_route_addresses(at, body_of(at), block)
    } else {
        all_descendants.clone()
    };
    let badge = match mode {
        BadgeMode::Empirical => empirical::badge(facet, &without_images_or_definitions(body_of(at))),
        BadgeMode::Formal => formal::badge(facet, body_of(at), proof.len()),
        BadgeMode::None => None,
    };
    json!({
        "address": at, "title": e["title"], "facet": e["facet"], "emphasis": e["emphasis"],
        "derivation": e["derivation"] == json!(true),
        "proof": if proof.is_empty() { Value::Null } else { json!({"first": proof[0], "steps": proof.len(), "addresses": proof}) },
        "descendants": all_descendants,
        "badge": badge,
        // A variant's own variants, filed under it, are rungs of the ladder too (empirical).
        "chain_badges": if mode == BadgeMode::Empirical { chain_badges(e, block, &proof, body_of) } else { Value::Null },
    })
}

/// The badges of the specification variants filed under a 规格 card (its chain), by address; null
/// for any other card or a chain without a variant.
fn chain_badges<'b>(e: &Value, block: &[&Value], chain: &[&str], body_of: &dyn Fn(&str) -> &'b str) -> Value {
    if !e["facet"].as_str().unwrap_or_default().starts_with("规格") {
        return Value::Null;
    }
    let mut out = serde_json::Map::new();
    for at in chain {
        let facet = block.iter().find(|m| m["address"].as_str() == Some(at)).and_then(|m| m["facet"].as_str()).unwrap_or_default();
        if let Some(badge) = empirical::badge(facet, &without_images_or_definitions(body_of(at))) {
            out.insert((*at).to_string(), badge);
        }
    }
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}

/// Whether a facet names a Derivation part: one step of a derivation.
pub(crate) fn is_derivation(facet: &Facet) -> bool {
    let id = facet.id();
    id.starts_with("推导") || id.to_lowercase().starts_with("derivation")
}

#[derive(Default)]
struct Runs {
    cards: Vec<Vec<String>>,
    positions: BTreeMap<String, (usize, usize)>,
}

impl Runs {
    fn add(&mut self, cards: Vec<String>) {
        if cards.is_empty() {
            return;
        }
        let run = self.cards.len();
        for (position, card) in cards.iter().enumerate() {
            self.positions.insert(card.clone(), (run, position));
        }
        self.cards.push(cards);
    }
}

/// Select the requested run and the runs it needs, then schedule their Cards by actual premise
/// edges. Prefer a run's ready Cards until another run has to supply a premise.
fn take_run(
    part: &str,
    shared_premises: &BTreeMap<String, BTreeSet<String>>,
    runs: &Runs,
    cycle_of: &BTreeMap<String, usize>,
    placed: &mut BTreeSet<String>,
    out: &mut Vec<String>,
) {
    let Some(&(initial, _)) = runs.positions.get(part) else {
        return;
    };
    if placed.contains(part) {
        return;
    }

    // Visit runs in dependency postorder for the ready-set preference. A cycle among runs
    // can be harmless if the Cards themselves form a DAG, so this order is only a tie-break.
    let mut wanted = BTreeSet::new();
    let mut ordered_runs = Vec::new();
    let mut pending = vec![(initial, false)];
    while let Some((run, finishing)) = pending.pop() {
        if finishing {
            ordered_runs.push(run);
        } else if wanted.insert(run) {
            pending.push((run, true));
            for at in runs.cards[run].iter().rev() {
                for premise in shared_premises[at].iter().rev() {
                    if !placed.contains(premise) {
                        pending.push((runs.positions[premise].0, false));
                    }
                }
            }
        }
    }

    let mut rank = BTreeMap::new();
    let mut remaining = BTreeMap::new();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut ready: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (priority, &run) in ordered_runs.iter().enumerate() {
        rank.insert(run, priority);
        for (position, at) in runs.cards[run].iter().enumerate() {
            let mut count = 0;
            for premise in &shared_premises[at] {
                // Cycles are reported by the shared graph analysis. Ignore their internal edges
                // while laying out the report so all other premise edges still determine order.
                if !placed.contains(premise)
                    && !cycle_of.get(at).is_some_and(|cycle| cycle_of.get(premise) == Some(cycle))
                {
                    dependents.entry(premise).or_default().push(at);
                    count += 1;
                }
            }
            remaining.insert(at.as_str(), count);
            if count == 0 {
                ready.entry(priority).or_default().insert(position);
            }
        }
    }
    while let Some(mut first) = ready.first_entry() {
        let run = ordered_runs[*first.key()];
        let position = first.get_mut().pop_first().expect("a ready run has a ready Card");
        if first.get().is_empty() {
            first.remove_entry();
        }
        let at = &runs.cards[run][position];
        placed.insert(at.clone());
        out.push(at.clone());
        for dependent in dependents.get(at.as_str()).into_iter().flatten() {
            let count = remaining.get_mut(dependent).expect("a dependent is in a wanted run");
            *count -= 1;
            if *count == 0 {
                let (run, position) = runs.positions[*dependent];
                ready.entry(rank[&run]).or_default().insert(position);
            }
        }
    }
}

/// How a Card outside a model that the model rests on can come in (rule 5 of
/// the self-sufficient model): the fix a closure fault names.
fn closure_fix(target: &Card, head: &str, target_models: &[String], imported_whole: bool) -> String {
    let at = &target.address;
    if target.card_type == CardType::Model && target.facet.is_none() && imported_whole {
        format!(
            "rests on the Model Card `{at}`, which this model imports whole (#208): its parts are members, so rest on the part the step uses"
        )
    } else if target.card_type == CardType::Model && target.facet.is_none() {
        format!(
            "rests on the Model Card `{at}`, which is not in this model: a model rests on parts, not on a whole model; name the parts the step uses, import them (**引入**: `整块 [[{at}]]` takes the whole model), and rest on them"
        )
    } else if let Some(home) = target_models.first() {
        format!(
            "rests on `{at}`, which is not in this model: it is a part of `{home}`; import it in this Model Card's **引入** section (`单卡 [[{at}]]`, or `整块` for it with its block)"
        )
    } else if target.workspace == crate::Workspace::Agent
        && crate::tree_id(at) == crate::tree_id(head)
    {
        format!(
            "rests on `{at}`, which is not in this model: move it into the range at its build position (move_card with `before`) and give it a facet"
        )
    } else {
        format!(
            "rests on `{at}`, which is not in this model: restate it in a part of this model, and keep `{at}` as a neighbour"
        )
    }
}

/// The build report of the model whose Model Card is `head`: its members in
/// build order, and the faults that keep a reader from building it from
/// nothing. ZT computes it from Locations, facets, and Links; it stores
/// nothing and enforces nothing.
///
/// - **Range**: the Model Card and the parts filed under it.
/// - **Main line**: the first Side successor of the Model Card (the setting)
///   and its Direct successors in the range. A part below a main-line part
///   through a Side successor hangs from it (`side`); any other part in the
///   range stands outside the build (`off`). A shared part (a member filed
///   outside the range) stands just before the first main-line step that
///   rests on it, directly or through another shared part, and after the
///   shared parts it rests on itself.
/// - **Chains**: runs of Derivation parts next to each other in the build
///   order, with the members just before and after each run. One step that is
///   too long for one Card takes a chain of Derivation parts.
/// - **Faults**: `closure` (a rests-on Link from the range to a Card that is
///   not a member), `forward` (a main-line part rests on a later member), and
///   `unanchored` (a main-line part with no rests-on path back to the
///   setting). `tolerated` lists the premises of shared parts that stay in
///   their home model; they are not faults.
/// - **Level**: a concept model (level 1) needs no Derivation parts; each one
///   in its range is listed in `beyond_level`. A formal model (level 2) and a
///   model with no level take the rules above and nothing more.
fn build_report(
    head: &str,
    level: Option<Level>,
    parts: &[&Card],
    by_address: &BTreeMap<String, Card>,
    parsed: &BTreeMap<String, crate::ParsedCard>,
    name: &impl Fn(&str) -> String,
    imports: &[ImportRecord],
    membership: &ModelIndex,
    resolve: &impl Fn(&str) -> String,
    named_shares: &BTreeSet<String>,
) -> Value {
    let title = |at: &str| {
        parsed
            .get(at)
            .map(|parsed| parsed.title.clone())
            .unwrap_or_default()
    };
    let in_range = parts
        .iter()
        .filter(|part| membership.home(&part.address) == Some(head))
        .map(|part| part.address.clone())
        .collect::<BTreeSet<_>>();
    let members = std::iter::once(head.to_string())
        .chain(parts.iter().map(|part| part.address.clone()))
        .collect::<BTreeSet<_>>();
    let rests_on = |at: &str| -> Vec<LinkRead> {
        let body = parsed.get(at).map_or("", |parsed| parsed.body.as_ref());
        read_links_with(body, name, resolve)
            .into_iter()
            .filter(|read| read.kind == RelationKind::RestsOn)
            .collect()
    };

    // The main line: the first Side successor of the Model Card, then its Direct successors.
    let setting = in_range
        .iter()
        .filter_map(|at| {
            crate::immediate_side_label(at, head)
                .filter(|label| *at == format!("{head}|{label}"))
                .map(|label| (crate::side_label_to_number(&label), at.clone()))
        })
        .min()
        .map(|(_, at)| at);
    let mut main = Vec::new();
    let mut next = setting.clone();
    while let Some(at) = next.filter(|at| in_range.contains(at)) {
        next = crate::direct_successor(&at).ok();
        main.push(at);
    }
    let main_set = main.iter().cloned().collect::<BTreeSet<_>>();
    // Every other part of the range hangs from the main-line part above it, or stands off.
    let mut sides: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut off = Vec::new();
    for at in &in_range {
        if main_set.contains(at) {
            continue;
        }
        let mut up = crate::parent_location(at);
        let mut hangs = None;
        while let Some(above) = up {
            if main_set.contains(&above) {
                hangs = Some(above);
                break;
            }
            if above == head {
                break;
            }
            up = crate::parent_location(&above);
        }
        match hangs {
            Some(from) => sides.entry(from).or_default().push(at.clone()),
            None => off.push(at.clone()),
        }
    }
    for list in sides.values_mut() {
        list.sort_by(|a, b| address_order(a, b));
    }
    off.sort_by(|a, b| address_order(a, b));

    // Each shared part stands before the first main-line step that needs it, directly or
    // through another shared part, and after every shared part it rests on: a shared chain
    // (a building block taken in from its home model, such as a derivation) keeps its order.
    let shared = parts
        .iter()
        .filter(|part| !in_range.contains(&part.address))
        .map(|part| part.address.clone())
        .collect::<Vec<_>>();
    let shared_set = shared.iter().cloned().collect::<BTreeSet<_>>();
    let premises = members
        .iter()
        .map(|at| {
            (
                at.clone(),
                rests_on(at)
                    .into_iter()
                    .map(|read| read.target)
                    .collect::<BTreeSet<_>>(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    // Each import's Cards come in as one run, premises first (#205); the first import that takes a
    // Card in owns it.
    let shared_premises = shared_set
        .iter()
        .map(|at| {
            let targets = premises[at]
                .iter()
                .filter(|target| shared_set.contains(*target))
                .cloned()
                .collect::<BTreeSet<_>>();
            (at.clone(), targets)
        })
        .collect::<BTreeMap<_, _>>();
    let shared_cycles = crate::dependencies::components(&shared_set, &shared_premises)
        .into_iter()
        .filter(|members| members.len() > 1 || shared_premises[&members[0]].contains(&members[0]))
        .collect::<Vec<_>>();
    let cycle_of = shared_cycles.iter().enumerate().flat_map(|(cycle, members)| {
        members.iter().map(move |at| (at.clone(), cycle))
    }).collect::<BTreeMap<_, _>>();
    let mut runs = Runs::default();
    let mut import_of: BTreeMap<String, String> = BTreeMap::new();
    for import in expanded_imports(imports) {
        let cards = import
            .closure
            .iter()
            .chain(&import.block)
            .filter(|at| shared_set.contains(*at) && !import_of.contains_key(*at))
            .cloned()
            .collect::<Vec<_>>();
        for at in &cards {
            import_of.insert(at.clone(), import.root.clone());
        }
        runs.add(cards);
    }
    for part in &shared {
        if !import_of.contains_key(part) {
            runs.add(vec![part.clone()]);
        }
    }
    let mut placed = BTreeSet::new();
    let mut before: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for step in &main {
        let mut list = Vec::new();
        for at in std::iter::once(step).chain(sides.get(step).into_iter().flatten()) {
            for premise in &premises[at] {
                take_run(premise, &shared_premises, &runs, &cycle_of, &mut placed, &mut list);
            }
        }
        if !list.is_empty() {
            before.insert(step.clone(), list);
        }
    }
    // Shared parts that no step needs come after the main line, premises first.
    let mut unplaced = Vec::new();
    for part in &shared {
        take_run(part, &shared_premises, &runs, &cycle_of, &mut placed, &mut unplaced);
    }

    let mut order: Vec<(String, &'static str, Option<String>)> = Vec::new();
    for step in &main {
        for part in before.get(step).into_iter().flatten() {
            order.push((part.clone(), "shared", None));
        }
        order.push((step.clone(), "main", None));
        for part in sides.get(step).into_iter().flatten() {
            order.push((part.clone(), "side", Some(step.clone())));
        }
    }
    for part in unplaced {
        order.push((part, "shared", None));
    }
    for part in off {
        order.push((part, "off", None));
    }
    let position = order
        .iter()
        .enumerate()
        .map(|(at, (address, _, _))| (address.clone(), at))
        .collect::<BTreeMap<_, _>>();

    let homes = |at: &str| membership.heads(at);
    let home_meta = |at: &str, card: &Card| -> (Option<&'static str>, Option<&'static str>) {
        let home = homes(at).iter().find(|model| model.as_str() != head);
        let Some(home_addr) = home else {
            return (None, None);
        };
        let Some(home_card) = by_address.get(home_addr) else {
            return (None, None);
        };
        let Some(hlevel) = home_card.level else {
            return (None, None);
        };
        let hrole = if hlevel == Level::Empirical {
            card.facet.as_ref().and_then(|facet| empirical::role_of(facet.id())).map(|r| r.id())
        } else if hlevel == Level::Formal && home_card.form.is_none() {
            card.facet.as_ref().and_then(|facet| formal::role_of(facet.id())).map(|r| r.id())
        } else {
            None
        };
        (Some(hlevel.id()), hrole)
    };
    let card_ref = |at: &str| {
        let card = &by_address[at];
        let (home_level, home_role) = home_meta(at, card);
        let mut obj = json!({
            "address": at,
            "title": title(at),
            "type": card.card_type.id(),
            "facet": card.facet.as_ref().map(Facet::id),
            "models": homes(at),
        });
        if let Some(hl) = home_level {
            obj["home_level"] = json!(hl);
        }
        if let Some(hr) = home_role {
            obj["home_role"] = json!(hr);
        }
        obj
    };
    let order_values = order
        .iter()
        .map(|(at, line, from)| {
            let card = &by_address[at];
            let mut value = json!({
                "address": at,
                "title": title(at),
                "facet": card.facet.as_ref().map(Facet::id),
                "emphasis": card.emphasis.map(Emphasis::id),
                "line": line,
            });
            if let Some(from) = from {
                value["from"] = json!(from);
            }
            if *line == "shared" {
                let home = homes(at).iter().find(|model| model.as_str() != head);
                if let Some(home_addr) = home
                    && let Some(home_card) = by_address.get(home_addr)
                {
                    if let Some(hlevel) = home_card.level {
                        value["home_level"] = json!(hlevel.id());
                        if hlevel == Level::Empirical {
                            if let Some(hrole) =
                                card.facet.as_ref().and_then(|facet| empirical::role_of(facet.id()))
                            {
                                value["home_role"] = json!(hrole.id());
                            }
                        } else if hlevel == Level::Formal && home_card.form.is_none() {
                            if let Some(hrole) =
                                card.facet.as_ref().and_then(|facet| formal::role_of(facet.id()))
                            {
                                value["home_role"] = json!(hrole.id());
                            }
                        }
                    }
                }
                value["home"] = json!(home);
                match import_of.get(at.as_str()) {
                    Some(root) => {
                        value["import"] = json!(root);
                        if expanded_imports(imports).any(|import| import.root == *root && import.closure.contains(at)) {
                            value["premise"] = json!(true);
                        }
                    }
                    None => value["legacy"] = json!(true),
                }
            }
            if card.facet.as_ref().is_some_and(is_derivation) {
                value["derivation"] = json!(true);
            }
            // An empirical or Level 2 formal model names each part's role, read from its facet.
            if level == Some(Level::Empirical) {
                if let Some(role) = card.facet.as_ref().and_then(|facet| empirical::role_of(facet.id())) {
                    value["role"] = json!(role.id());
                }
            } else if level == Some(Level::Formal)
                && by_address.get(head).and_then(|c| c.form).is_none()
            {
                if let Some(role) = card.facet.as_ref().and_then(|facet| formal::role_of(facet.id())) {
                    value["role"] = json!(role.id());
                }
            }
            value
        })
        .collect::<Vec<_>>();

    // Faults: what keeps a reader from building the model from its own Cards.
    let outside = |at: &str| {
        !members.contains(at)
            && by_address
                .get(at)
                .is_some_and(|card| !crate::is_tree_root(card))
    };
    let mut closure = Vec::new();
    let mut cited = Vec::new();
    let mut reach_in = Vec::new();
    let mut range = std::iter::once(head.to_string())
        .chain(in_range.iter().cloned())
        .collect::<Vec<_>>();
    range.sort_by(|a, b| address_order(a, b));
    for from in &range {
        let mut seen = BTreeSet::new();
        for read in rests_on(from) {
            if outside(&read.target) && seen.insert(read.target.clone()) {
                let target = &by_address[&read.target];
                let models = homes(&read.target);
                // A proof rests on the statement of an earlier unit, or on the book's notation table.
                if crate::math::is_unit_head(target)
                    || crate::math::is_notation_table(&title(&read.target))
                {
                    cited.push(json!({
                        "from": from,
                        "to": read.target,
                        "note": read.note,
                        "form": target.form.map(crate::math::MathForm::id),
                        "title": title(&read.target),
                    }));
                    continue;
                }
                // A step inside another unit: cite its statement, or make the step a lemma.
                if let Some(unit) = models.iter().find(|at| by_address.get(*at).is_some_and(crate::math::is_unit_head)) {
                    reach_in.push(json!({
                        "from": from,
                        "to": read.target,
                        "unit": unit,
                        "note": read.note,
                        "fix": format!(
                            "`{from}` rests on `{}`, a part inside the unit `{unit}`: rest on the statement `{unit}` instead, or make the step a lemma that both proofs cite",
                            read.target
                        ),
                    }));
                    continue;
                }
                closure.push(json!({
                    "from": from,
                    "to": read.target,
                    "note": read.note,
                    "card": card_ref(&read.target),
                    "fix": closure_fix(
                        target,
                        head,
                        models,
                        expanded_imports(imports).any(|import| import.mode == "model" && import.root == read.target),
                    ),
                }));
            }
        }
    }
    let mut forward = Vec::new();
    for step in &main {
        let here = position[step];
        let mut seen = BTreeSet::new();
        for read in rests_on(step) {
            if let Some(&there) = position.get(&read.target)
                && there > here
                && seen.insert(read.target.clone())
            {
                forward.push(json!({
                    "from": step,
                    "to": read.target,
                    "note": read.note,
                    "fix": format!(
                        "`{step}` rests on `{}`, which comes later in the build: move one of them so that every premise comes first",
                        read.target
                    ),
                }));
            }
        }
    }
    let is_math_unit_early = by_address.get(head).and_then(|c| c.form).is_some();
    let is_formal_model_early = !is_math_unit_early && level == Some(Level::Formal);
    // For Level 2 formal economic models, detect forward rests-on Links within Side proof routes
    // (e.g. D1 resting on later D2 in the same Direct continuation chain D1 -> D2; M1 isolation).
    fn side_chain_root(addr: &str) -> &str {
        if let Some((prefix, last)) = addr.rsplit_once('|')
            && !last.is_empty()
            && last.chars().all(|c| c.is_ascii_digit())
        {
            prefix
        } else {
            addr
        }
    }
    if is_formal_model_early {
        for step in &in_range {
            if main.contains(step) {
                continue;
            }
            let Some(&here) = position.get(step) else {
                continue;
            };
            let my_root = side_chain_root(step);
            let mut seen = BTreeSet::new();
            for read in rests_on(step) {
                if let Some(&there) = position.get(&read.target)
                    && there > here
                    && side_chain_root(&read.target) == my_root
                    && seen.insert(read.target.clone())
                {
                    forward.push(json!({
                        "from": step,
                        "to": read.target,
                        "note": read.note,
                        "fix": format!(
                            "`{step}` rests on `{}`, which comes later in the same Side branch: reorder or remove the circular dependency",
                            read.target
                        ),
                    }));
                }
            }
        }
    }
    let mut tolerated = Vec::new();
    for part in &shared {
        let mut seen = BTreeSet::new();
        let home = membership.home(part);
        for read in rests_on(part) {
            if outside(&read.target) && seen.insert(read.target.clone()) {
                if !home.is_some_and(|home| read.target == home || membership.home(&read.target) == Some(home)) {
                    closure.push(json!({
                        "from": part,
                        "to": read.target,
                        "note": read.note,
                        "card": card_ref(&read.target),
                        "fix": closure_fix(&by_address[&read.target], head, homes(&read.target), false),
                    }));
                    continue;
                }
                let mut value = json!({
                    "part": part,
                    "home": home,
                    "premise": card_ref(&read.target),
                    "note": read.note,
                });
                // Not a fault, but a reader who follows a shared derivation would leave the model.
                if by_address[&read.target]
                    .facet
                    .as_ref()
                    .is_some_and(is_derivation)
                {
                    value["fix"] = json!(format!(
                        "`{}` is a step of the derivation that `{part}` continues: take it in too, so the whole derivation reads in this model",
                        read.target
                    ));
                }
                tolerated.push(value);
            }
        }
    }
    // A main-line part is anchored when a chain of rests-on Links among members leads to the setting.
    // A shared part is anchored in its home model.
    let mut anchored = setting
        .iter()
        .chain(&shared)
        .cloned()
        .collect::<BTreeSet<_>>();
    loop {
        let grown = premises
            .iter()
            .filter(|(at, targets)| {
                !anchored.contains(*at) && targets.iter().any(|target| anchored.contains(target))
            })
            .map(|(at, _)| at.clone())
            .collect::<Vec<_>>();
        if grown.is_empty() {
            break;
        }
        anchored.extend(grown);
    }
    let unanchored = main
        .iter()
        .filter(|step| !anchored.contains(*step))
        .map(|step| {
            json!({
                "address": step,
                "title": title(step),
                "fix": format!(
                    "`{step}` has no rests-on path back to the setting: say which earlier part it rests on (`依赖 [[…]]`)"
                ),
            })
        })
        .collect::<Vec<_>>();
    // The transition (#205, owner decision 2): content that links to another model's part
    // outside `结构` and `**引入**` shares it by accident. The Link-based membership is separate.
    let head_body = parsed.get(head).map_or("", |parsed| parsed.body.as_ref());
    let projected_head = without_images_or_definitions(head_body);
    let declared = imports
        .iter()
        .filter_map(|import| import.line.link_target())
        .map(resolve)
        .collect::<BTreeSet<_>>();
    let mut false_share = Vec::new();
    let mut flagged = BTreeSet::new();
    for read in read_links_with(&projected_head, name, resolve) {
        if shared_set.contains(&read.target)
            && !named_shares.contains(&read.target)
            && !declared.contains(&read.target)
            && flagged.insert(read.target.clone())
        {
            false_share.push(json!({
                "target": read.target,
                "note": read.note,
                "fix": format!(
                    "`{}` is a part of another model that this Model Card only mentions, yet the Link makes it a member: to share it, name it in the **引入** section; to compare, link it from a part, not from the Model Card",
                    read.target
                ),
            }));
        }
    }
    let mut import_target = Vec::new();
    for import in imports {
        let line = &import.line;
        let Some(spelling) = line.link_target() else {
            import_target.push(json!({
                "target": line.target,
                "fix": "name a Model part with an ordinary Link in this import item, or drop the item",
            }));
            continue;
        };
        let canonical = resolve(spelling);
        let at = canonical.as_str();
        let problem = match by_address.get(at) {
            None => Some(format!("`{at}` names no Card: fix the Link or drop the line")),
            Some(card) if card.card_type != CardType::Model || crate::coord::is_handle(at) => Some(format!(
                "`{at}` is not a Model Card or a Model part: a model imports parts of models (link other Cards as neighbours)"
            )),
            Some(_) if at == head || in_range.contains(at) => Some(format!(
                "`{at}` is filed in this model: name it in 结构, not in **引入**"
            )),
            Some(card) if card.facet.is_none() && line.mode == ImportMode::Card => Some(format!(
                "`{at}` is a Model Card: a whole model comes in with `整块 [[{at}]]`; `单卡` takes one part"
            )),
            Some(card) if card.facet.is_some() && membership.home(at).is_none() => Some(format!(
                "`{at}` has no filed Model head: file it under its home Model Card before importing it"
            )),
            Some(_) => None,
        };
        if let Some(fix) = problem {
            import_target.push(json!({ "target": at, "fix": fix }));
        }
    }
    // A building block that rests on the model that imports it: the two models lean on each other.
    let mut import_cycle = shared_cycles.iter().map(|members| {
        let from = &members[0];
        let to = shared_premises[from].iter()
            .find(|to| cycle_of.get(*to) == cycle_of.get(from))
            .expect("each Card in a shared cycle has a premise in that cycle");
        json!({
            "import": import_of.get(from),
            "home": membership.home(from),
            "from": from,
            "to": to,
            "parts": members,
            "fix": "the shared Cards have circular premises; remove a circular rests-on Link",
        })
    }).collect::<Vec<_>>();
    for import in expanded_imports(imports) {
        for from in import.block.iter().chain(&import.closure) {
            let body = parsed.get(from.as_str()).map_or("", |parsed| parsed.body.as_ref());
            for to in rests_on_targets(from, body, resolve) {
                if to == head || in_range.contains(&to) {
                    import_cycle.push(json!({
                        "import": import.root,
                        "home": import.home,
                        "from": from,
                        "to": to,
                        "fix": format!(
                            "`{from}`, which `{}` brings in from `{}`, rests on `{to}` of this model: the models lean on each other; move the shared premise into one home and import it from there",
                            import.root,
                            import.home.as_deref().unwrap_or("another model")
                        ),
                    }));
                }
            }
        }
    }
    let beyond_level = if level == Some(Level::Concept) {
        in_range
            .iter()
            .filter(|at| by_address[*at].facet.as_ref().is_some_and(is_derivation))
            .map(|at| {
                json!({
                    "address": at,
                    "title": title(at),
                    "fix": format!(
                        "`{at}` is a Derivation part, but `{head}` is a concept model (level 1): fold the step into the part that uses it, or raise the model to formal (level 2)"
                    ),
                })
            })
            .collect::<Vec<_>>()
    } else if level == Some(Level::Empirical) {
        // Level 3 (proposal §5.5): the only Derivation part derives an estimating equation or an
        // estimator; the arithmetic of a magnitude is a 换算 part.
        in_range
            .iter()
            .filter(|at| {
                by_address[*at]
                    .facet
                    .as_ref()
                    .is_some_and(|facet| is_derivation(facet) && !empirical::allowed_derivation(facet.id()))
            })
            .map(|at| {
                json!({
                    "address": at,
                    "title": title(at),
                    "fix": format!(
                        "`{at}` is a Derivation part, but `{head}` is an empirical model (level 3): only `推导：估计式` or `推导：估计量` derives; the arithmetic of a magnitude is a `换算：` part, and a number the source reports is an `估计：` part"
                    ),
                })
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    // The empirical role rules (proposal §5.5), read from the facet prefixes.
    let roles = (level == Some(Level::Empirical)).then(|| {
        let facet = |at: &str| by_address.get(at).and_then(|card| card.facet.as_ref().map(|f| f.id().to_string()));
        let body = |at: &str| parsed.get(at).map(|parsed| parsed.body.to_string()).unwrap_or_default();
        let rests = |at: &str, body: &str| rests_on_targets(at, body, resolve);
        let titled = |at: &str| title(at);
        empirical::faults(
            head,
            &main,
            &in_range,
            &members,
            &empirical::PartView { facet: &facet, title: &titled, body: &body, rests_on: &rests },
        )
    });
    // The Level 2 formal role rules (docs/formal-models-proposal.md §5.5): applied to every
    // Level 2 formal economic model (excluding mathematical units which carry `form`).
    let is_math_unit = by_address.get(head).and_then(|c| c.form).is_some();
    let is_formal_model = !is_math_unit && level == Some(Level::Formal);
    let formal_roles = is_formal_model.then(|| {
        let facet = |at: &str| by_address.get(at).and_then(|card| card.facet.as_ref().map(|f| f.id().to_string()));
        let body = |at: &str| parsed.get(at)
            .map(|parsed| without_images_or_definitions(&parsed.body).into_owned())
            .unwrap_or_default();
        let rests = |at: &str| rests_on(at).into_iter().map(|read| read.target).collect::<Vec<_>>();
        let titled = |at: &str| title(at);
        formal::faults(
            head,
            head_body,
            &main,
            &in_range,
            &members,
            &formal::PartView {
                facet: &facet,
                title: &titled,
                body: &body,
                rests_on: &rests,
            },
        )
    });
    // Derivation chains (proposal §5.2 & §12 F4): one authoritative enumerator covering both
    // main/shared runs (legacy) and maximal contiguous `推导` runs along Side proof branches
    // (breaking at any non-Derivation card such as `论证`).
    let derivation_at = |at: &str| by_address[at].facet.as_ref().is_some_and(is_derivation);
    let mut chains = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut after: Option<String> = None;
    let mut last: Option<String> = None;
    let chain = |run: &[String], after: Option<String>, before: Option<String>| json!({ "parts": run, "length": run.len(), "after": after, "before": before });
    for (at, line, _) in &order {
        match *line {
            "side" => continue,
            "main" | "shared" if derivation_at(at) => {
                if run.is_empty() {
                    after = last.clone();
                }
                run.push(at.clone());
            }
            _ => {
                if !run.is_empty() {
                    let before = (*line != "off").then(|| at.clone());
                    chains.push(chain(&run, after.take(), before));
                    run.clear();
                }
            }
        }
        last = Some(at.clone());
    }
    if !run.is_empty() {
        chains.push(chain(&run, after.take(), None));
    }
    // Side-branch maximal contiguous Derivation runs (`X → X|1 → X|2`, breaking at `论证` etc.),
    // scoped to Level 2 formal economic models (M1 isolation).
    let side_derivations: Vec<String> = if is_formal_model {
        order
            .iter()
            .filter(|(at, line, _)| *line == "side" && derivation_at(at))
            .map(|(at, _, _)| at.clone())
            .collect()
    } else {
        Vec::new()
    };
    if !side_derivations.is_empty() {
        let side_set: BTreeSet<&str> = side_derivations.iter().map(String::as_str).collect();
        let known_order: BTreeSet<&str> = order.iter().map(|(at, _, _)| at.as_str()).collect();
        let split_num = |a: &str| -> Option<(String, u64)> {
            let (prefix, last_seg) = a.rsplit_once('|')?;
            last_seg.parse::<u64>().ok().map(|n| (prefix.to_string(), n))
        };
        let prev_direct = |a: &str| -> Option<String> {
            split_num(a).map(|(p, n)| if n > 1 { format!("{p}|{}", n - 1) } else { p })
        };
        let next_direct = |a: &str| -> String {
            match split_num(a) {
                Some((p, n)) => format!("{p}|{}", n + 1),
                None => format!("{a}|1"),
            }
        };
        for start in &side_derivations {
            if prev_direct(start).is_some_and(|p| side_set.contains(p.as_str())) {
                continue;
            }
            let mut branch_run = vec![start.clone()];
            let mut at = next_direct(start);
            while side_set.contains(at.as_str()) && !branch_run.contains(&at) {
                branch_run.push(at.clone());
                at = next_direct(&at);
            }
            let branch_after = prev_direct(start)
                .or_else(|| start.rsplit_once('|').map(|(p, _)| p.to_string()));
            let branch_before = known_order.contains(at.as_str()).then_some(at);
            chains.push(json!({
                "parts": branch_run,
                "length": branch_run.len(),
                "after": branch_after,
                "before": branch_before,
                "line": "side",
            }));
        }
    }
    json!({
        "level": level.map(Level::id),
        "level_number": level.map(Level::number),
        "claim_objects": if is_formal_model { formal::claim_objects_of(head_body) } else { Vec::new() },
        "family_tags": if is_formal_model { formal::family_tags_of(head_body) } else { Vec::new() },
        "setting": setting,
        "order": order_values,
        "chains": chains,
        "closure": closure,
        "cited": cited,
        "reach_in": reach_in,
        "forward": forward,
        "tolerated": tolerated,
        "unanchored": unanchored,
        "false_share": false_share,
        "import_target": import_target,
        "import_cycle": import_cycle,
        "self_sufficient": closure.is_empty()
            && reach_in.is_empty()
            && forward.is_empty()
            && unanchored.is_empty()
            && import_target.is_empty()
            && import_cycle.is_empty(),
        "evidence_bound": roles.as_ref().map(|roles| roles.is_empty() && beyond_level.is_empty()),
        "formal_structured": formal_roles.as_ref().map(|roles| roles.is_empty()),
        "beyond_level": beyond_level,
        "empirical_shape": roles.as_ref().map_or_else(Vec::new, |roles| roles.shape.clone()),
        "estimate_unbound": roles.as_ref().map_or_else(Vec::new, |roles| roles.estimate_unbound.clone()),
        "spec_unbound": roles.as_ref().map_or_else(Vec::new, |roles| roles.spec_unbound.clone()),
        "test_unbound": roles.as_ref().map_or_else(Vec::new, |roles| roles.test_unbound.clone()),
        "variable_uncovered": roles.as_ref().map_or_else(Vec::new, |roles| roles.variable_uncovered.clone()),
        "formal_shape": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.formal_shape.clone()),
        "setting_dependency": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.setting_dependency.clone()),
        "criterion_unbound": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.criterion_unbound.clone()),
        "result_unbound": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.result_unbound.clone()),
        "proof_unbound": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.proof_unbound.clone()),
        "experiment_unbound": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.experiment_unbound.clone()),
        "symbol_uncovered": formal_roles.as_ref().map_or_else(Vec::new, |roles| roles.symbol_uncovered.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_address_keys_preserve_folgezettel_and_raw_tie_break_order() {
        let natural = [
            "3/02", "3/2", "3/2|a|1", "3/2|b", "3/2|aa", "3/9", "3/10",
            "A", "A/9", "A/10", "AA", "~1#4", "~1#10", "LongBook",
        ];
        let edge_cases = [
            "3/+2", "3/02", "3/2", "3|2", "3/2|", "3/18446744073709551615",
            "3/abc", "3/字", "3/18446744073709551616", "",
        ];
        for expected in [natural.as_slice(), edge_cases.as_slice()] {
            let mut addresses: Vec<_> = expected.iter().rev().copied().collect();
            let mut compared = addresses.clone();
            compared.sort_by(|a, b| address_order(a, b));
            addresses.sort_by_cached_key(|&address| address_sort_key(address));
            assert_eq!(addresses.as_slice(), expected);
            assert_eq!(addresses, compared);
        }
    }

    // hansen2021demand/5|c|e|a|4 on the box after term-relink: the board showed the macro.
    #[test]
    fn a_chapter_lead_reads_a_term_link_as_its_label() {
        let body = "本章确立结论。\n\n**直觉** 企业面临的问题越多、[[纵向沟通@K/7|am]]越重要，社交技能越有价值。\n";
        assert_eq!(lead(body).as_deref(), Some("企业面临的问题越多、纵向沟通越重要，社交技能越有价值。"));
    }

    fn entry(address: &str, facet: &str, line: &str) -> Value {
        let mut value = json!({"address": address, "title": format!("{facet} title"), "facet": facet, "emphasis": "core", "line": line});
        if facet.starts_with("推导") {
            value["derivation"] = json!(true);
        }
        value
    }

    /// #199 (B1): a model built as a spine reads as blocks: each main-line part with everything
    /// filed under it, its direct Side parts as results (with their proof chains), the parts of a
    /// `**分部**` section, and the Links between blocks aggregated by kind.
    #[test]
    fn a_spine_model_reads_as_blocks_with_parts_results_proofs_and_edges() {
        let h = "K/4|a";
        let order = vec![
            entry("K/4|a|a", "设定", "main"),
            entry("K/4|a|a|a", "符号表", "side"),
            entry("K/4|a|a|1", "第 1 章：生产", "main"),
            entry("K/4|a|a|1|a", "结果：效率", "side"),
            entry("K/4|a|a|1|a|a", "推导：错配", "side"),
            entry("K/4|a|a|1|a|a|1", "推导：效率", "side"),
            entry("K/4|a|a|2", "第 2 章：工资", "main"),
            entry("K/4|a|a|2|a", "结果：离散度", "side"),
            entry("K/4|a|a|2|a|a", "推导：方差", "side"),
            entry("K/4|a|a|2|b", "局限", "side"),
            entry("K/4|a|b", "概述", "off"),
        ];
        let relations = vec![
            json!({"from": "K/4|a|a|2|a|a", "to": "K/4|a|a|1|a", "kind": "rests-on", "note": ""}),
            json!({"from": "K/4|a|a|2", "to": "K/4|a|a|1", "kind": "rests-on", "note": ""}),
            json!({"from": "K/4|a|a|2|a", "to": "K/4|a|a|1|a|a|1", "kind": "refers", "note": ""}),
            json!({"from": "K/4|a|a|1|a|a|1", "to": "K/4|a|a|1|a|a", "kind": "rests-on", "note": ""}),
        ];
        let body = "问题：…\n\n**分部**\n\n- 第一部分 构件：[[K/4|a|a]] 起\n- 第二部分 工资：[[K/4|a|a|2]] 起\n\n来源：…\n";
        let bodies = |at: &str| match at {
            "K/4|a" => body,
            "K/4|a|a|1" => "**直觉**\n错配越少，效率越高。代价是管理跨度。\n\n**本章结果**\n- 结果：[[K/4|a|a|1|a]]\n",
            "K/4|a|a|2" => "**直觉** 工资随效率走，离散度取决于绩效敏感度和监督的强弱。第二句。\n",
            _ => "设定：x\n",
        };
        let (blocks, edges) = blocks_report(h, &order, &relations, &bodies);
        let ids: Vec<&str> = blocks.iter().map(|b| b["head"].as_str().unwrap()).collect();
        assert_eq!(ids, ["K/4|a|a", "K/4|a|a|1", "K/4|a|a|2", "K/4|a"], "one block per main-line part, then the asides: {blocks:?}");
        assert_eq!(blocks[0]["part"], "第一部分 构件");
        assert_eq!(blocks[1]["part"], "第一部分 构件");
        assert_eq!(blocks[2]["part"], "第二部分 工资");
        assert_eq!(blocks[1]["members"], 4, "the chapter, its result and two proof steps");
        assert_eq!(blocks[1]["lead"], "错配越少，效率越高。代价是管理跨度。", "a short first sentence of 直觉 takes the second along");
        assert_eq!(blocks[2]["lead"], "工资随效率走，离散度取决于绩效敏感度和监督的强弱。", "one sentence when it is long enough; the marker may stand on its line");
        assert!(blocks[0]["lead"].is_null(), "a card without 直觉 has no lead");
        let result = &blocks[1]["children"][0];
        assert_eq!(result["address"], "K/4|a|a|1|a");
        assert_eq!(result["proof"]["steps"], 2);
        assert_eq!(result["proof"]["first"], "K/4|a|a|1|a|a");
        assert_eq!(result["proof"]["addresses"], json!(["K/4|a|a|1|a|a", "K/4|a|a|1|a|a|1"]));
        assert!(blocks[2]["children"][1]["proof"].is_null(), "an aside has no proof");
        assert_eq!(blocks[3]["kind"], "aside", "parts filed under the head itself make the aside block");
        assert_eq!(blocks[0]["chaptered"], true);
        // Links inside a block are no edge; across blocks they aggregate by block pair and kind.
        assert_eq!(edges.len(), 2, "{edges:?}");
        let rests = edges.iter().find(|e| e["kind"] == "rests-on").unwrap();
        assert_eq!((rests["from_block"].as_str(), rests["to_block"].as_str()), (Some("b2"), Some("b1")));
        assert_eq!(rests["count"], 2);
        assert_eq!(rests["pairs"].as_array().unwrap().len(), 2);
        assert_eq!(edges.iter().find(|e| e["kind"] == "refers").unwrap()["count"], 1);
    }

    /// A part shared from another model is a premise from outside: the build places it before the
    /// step that needs it, so its block stands before the setting, and a chapter that rests on it
    /// rests on an earlier block (no forward edge). Parts filed under the head stay the last aside.
    #[test]
    fn a_shared_part_is_a_premise_block_before_the_setting() {
        let order = vec![
            entry("K/4|a|a", "设定", "main"),
            entry("J/6|b|a|1", "结果：最优税", "shared"),
            entry("K/4|a|a|1", "第 1 章：税制", "main"),
            entry("K/4|a|a|1|a", "结果：效率", "side"),
            entry("K/4|a|b", "概述", "off"),
        ];
        let relations = vec![
            json!({"from": "K/4|a|a|1|a", "to": "J/6|b|a|1", "kind": "rests-on", "note": ""}),
            json!({"from": "K/4|a|a|1", "to": "K/4|a|a", "kind": "rests-on", "note": ""}),
        ];
        let (blocks, edges) = blocks_report("K/4|a", &order, &relations, &|_| "");
        let kinds: Vec<&str> = blocks.iter().map(|b| b["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["shared", "setting", "chapter", "aside"], "{blocks:?}");
        assert_eq!(blocks[0]["children"][0]["address"], "J/6|b|a|1");
        assert_eq!(blocks[3]["members"], 1, "the aside keeps only the parts filed under the head");
        let at = |id: &str| blocks.iter().position(|b| b["id"] == id).unwrap();
        let shared = edges.iter().find(|e| e["pairs"][0]["to"] == "J/6|b|a|1").expect("an edge into the shared part");
        assert!(at(shared["to_block"].as_str().unwrap()) < at(shared["from_block"].as_str().unwrap()), "a premise from another model is earlier, never forward: {edges:?}");
    }

    /// #204 (B6): a `**分部**` line that names a Card off the main line is a build issue with its fix.
    #[test]
    fn a_part_that_starts_off_the_main_line_is_a_build_issue() {
        let order = vec![entry("K/4|a|a", "设定", "main"), entry("K/4|a|a|1", "第 1 章", "main"), entry("K/4|a|a|1|a", "结果：x", "side")];
        let body = "**分部**\n\n- 第一部分：[[K/4|a|a]] 起\n- 第二部分：[[K/4|a|a|1|a]] 起\n";
        let faults = part_faults(&order, &parse_divisions(body, &str::to_string));
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert_eq!(faults[0]["name"], "第二部分");
        assert_eq!(faults[0]["at"], "K/4|a|a|1|a");
        assert!(faults[0]["fix"].as_str().unwrap().contains("main line"));
        assert!(part_faults(&order, &parse_divisions("问题：x", &str::to_string)).is_empty());
    }

    #[test]
    fn divisions_skip_fenced_examples_and_malformed_items() {
        let body = concat!(
            "```markdown\n**分部**\n- 示例：[[K/4|a]] 起\n```\n\n",
            "**分部**\n- 无效：]] 文本 [[K/4|b\n",
            "- 正式：[[术语@K/4|b]] 与 [[K/4|a|1]] 起\n",
        );
        assert_eq!(
            parse_divisions(body, &str::to_string),
            [("正式".to_string(), "K/4|a|1".to_string())]
        );
    }

    /// A flat model (no main-line part has Side parts) still reads as blocks: each main-line part
    /// that is not a Derivation part starts one, and the Derivation parts after it join it.
    #[test]
    fn a_flat_model_groups_each_result_with_the_derivation_steps_after_it() {
        let order = vec![
            entry("K/1|a|a", "设定", "main"),
            entry("K/1|a|a|1", "推导：一阶条件", "main"),
            entry("K/1|a|a|2", "结论", "main"),
            entry("K/1|a|a|3", "推导：比较静态", "main"),
            entry("K/1|a|a|4", "推导：符号", "main"),
        ];
        let (blocks, _) = blocks_report("K/1|a", &order, &[], &|_| "");
        let sizes: Vec<u64> = blocks.iter().map(|b| b["members"].as_u64().unwrap()).collect();
        assert_eq!(sizes, [2, 3], "{blocks:?}");
        assert_eq!(blocks[0]["chaptered"], false);
    }

    #[test]
    fn facets_are_short_free_labels_and_common_facets_are_normalized() {
        assert_eq!(Facet::parse(" Dynamics ").unwrap().id(), "dynamics");
        assert_eq!(Facet::parse("动态").unwrap().id(), "动态");
        assert_eq!(
            Facet::parse("  a   worked\texample ").unwrap().id(),
            "a worked example"
        );
        assert_eq!(
            Facet::parse("  ").unwrap_err().to_string(),
            "a Model facet cannot be empty"
        );
        assert!(
            Facet::parse(&"长".repeat(33))
                .unwrap_err()
                .to_string()
                .contains("at most 32 characters")
        );
        assert!(Facet::parse(&"长".repeat(32)).is_ok());
        assert!(
            Facet::parse("see [[3/1]]")
                .unwrap_err()
                .to_string()
                .contains("without Links")
        );
        assert_eq!(Facet::from_stored(Some("")), None);
        assert_eq!(Facet::from_stored(None), None);
        assert_eq!(parse_optional("").unwrap(), None);
        assert_eq!(parse_optional("none").unwrap(), None);
        assert_eq!(parse_optional("均衡").unwrap(), Some(Facet("均衡".into())));
    }

    #[test]
    fn emphasis_is_core_aside_or_none() {
        assert_eq!(Emphasis::parse(" Core").unwrap(), Emphasis::Core);
        assert_eq!(
            parse_optional_emphasis("aside").unwrap(),
            Some(Emphasis::Aside)
        );
        assert_eq!(parse_optional_emphasis("").unwrap(), None);
        assert_eq!(parse_optional_emphasis("regular").unwrap(), None);
        assert_eq!(
            Emphasis::parse("loud").unwrap_err().to_string(),
            "unknown emphasis `loud`; expected core, aside, or empty for none"
        );
    }

    #[test]
    fn the_head_is_the_nearest_model_card_above_a_chain_of_parts() {
        let cards: BTreeMap<&str, (CardType, bool)> = [
            ("3/1", (CardType::Idea, false)),
            ("3/2", (CardType::Model, false)),
            ("3/2|a", (CardType::Model, true)),
            ("3/2|a|1", (CardType::Model, true)),
            ("3/3", (CardType::Model, true)),
            ("3/1|a", (CardType::Model, true)),
        ]
        .into_iter()
        .collect();
        let lookup = |at: &str| cards.get(at).copied();
        let head = |at: &str| find_head(crate::parent_location(at), lookup);
        assert_eq!(head("3/2|a").as_deref(), Some("3/2"));
        assert_eq!(head("3/2|a|1").as_deref(), Some("3/2"));
        assert_eq!(head("3/3").as_deref(), Some("3/2"));
        assert_eq!(head("3/1|a"), None);
        assert_eq!(head("3/2"), None);
    }

    #[test]
    fn filed_head_stops_at_barriers_nested_heads_and_cycles() {
        let nodes = BTreeMap::from([
            ("head", (CardType::Model, false, None)),
            ("barrier", (CardType::Idea, false, Some("head"))),
            ("blocked", (CardType::Model, true, Some("barrier"))),
            ("nested", (CardType::Model, false, Some("head"))),
            ("part", (CardType::Model, true, Some("nested"))),
            ("loop-a", (CardType::Model, true, Some("loop-b"))),
            ("loop-b", (CardType::Model, true, Some("loop-a"))),
            ("~2#1", (CardType::Model, true, Some("head"))),
        ]);
        let head = |start: &str| filed_head(Some(start.to_string()), |at| {
            Ok::<_, std::convert::Infallible>(nodes.get(at).map(|&(card_type, has_facet, parent)| {
                FilingNode {
                    address: at.to_string(),
                    card_type,
                    has_facet,
                    parent: parent.map(str::to_string),
                }
            }))
        }).unwrap();
        assert_eq!(head("blocked"), None);
        assert_eq!(head("part").as_deref(), Some("nested"));
        assert_eq!(head("loop-a"), None);
        assert_eq!(head("~2#1"), None);
    }

    fn model_fixture(rows: &[(&str, Option<&str>, &str)]) -> (
        BTreeMap<String, Card>,
        BTreeMap<String, crate::ParsedCard>,
    ) {
        let cards = rows.iter().map(|&(at, facet, body)| {
            let card = Card {
                row_id: 0,
                address: at.to_string(),
                citation_key: None,
                is_topic: false,
                is_lit: false,
                bibtex: None,
                text: crate::card::compose_card_text("模型测试", body, "").into(),
                workspace: crate::Workspace::Agent,
                card_type: CardType::Model,
                facet: facet.map(|facet| Facet::parse(facet).unwrap()),
                emphasis: None,
                level: None,
                hub_level: None,
                form: None,
                term_name: None,
            };
            (at.to_string(), card)
        }).collect::<BTreeMap<_, _>>();
        let parsed = cards.iter().map(|(at, card)| {
            (at.clone(), crate::parse_card_text(&card.text).unwrap())
        }).collect();
        (cards, parsed)
    }

    #[test]
    fn an_inline_import_marker_precedes_the_bullet_and_malformed_items_are_reported() {
        let body = "**引入**：- 单卡 [[0/1|a|a]]\n- 无链接\n- [[0/1|a\n\n**结构** [[0/2]]";
        let lines = import_lines(body);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].mode, ImportMode::Card);
        assert_eq!(lines[0].link_target(), Some("0/1|a|a"));
        assert_eq!(lines[1].target, "无链接");
        assert_eq!(lines[2].target, "[[0/1|a");
        assert!(lines[1..].iter().all(|line| line.link_target().is_none()));

        let (cards, parsed) = model_fixture(&[
            ("0/1|a", None, ""),
            ("0/1|a|a", Some("设定"), ""),
            ("0/1|b", None, body),
        ]);
        let report = structure("0/1|b", &cards, &parsed, &BTreeMap::new()).unwrap();
        let faults = report["build"]["import_target"].as_array().unwrap();
        assert_eq!(faults.len(), 2, "{report}");
        assert_eq!(faults[0]["target"], "无链接");
        assert_eq!(faults[1]["target"], "[[0/1|a");
        assert_eq!(report["imports"][0]["mode"], "card");
    }

    #[test]
    fn fenced_examples_in_an_import_section_create_no_imports_or_faults() {
        for (heading, fence) in [("**引入**", "```"), ("## 引入", "~~~")] {
            let body = format!("{heading}\n\n{fence}markdown\n- 单卡 [[K/3]]\n## 示例\n{fence}");
            assert!(import_lines(&body).is_empty());

            let (cards, parsed) = model_fixture(&[
                ("K/1", None, &body),
                ("K/2", None, ""),
                ("K/3", Some("设定"), ""),
            ]);
            let report = structure("K/1", &cards, &parsed, &BTreeMap::new()).unwrap();
            assert_eq!(report["imports"], json!([]));
            assert_eq!(report["build"]["import_target"], json!([]));
            assert_eq!(report["build"]["self_sufficient"], true);

            let following = import_lines(&format!("{body}\n\n- 单卡 [[K/3]]"));
            assert_eq!(following.len(), 1);
            assert_eq!(following[0].link_target(), Some("K/3"));
        }
    }

    #[test]
    fn figures_in_an_import_section_create_no_import_target_faults() {
        let figure = format!("![diagram [[K/3]]](artifact:{})", "a".repeat(64));
        let body = format!("**引入**\n\n{figure}\n\n- {figure}");
        assert!(import_lines(&body).is_empty());
        let report = |body: &str| {
            let (cards, parsed) = model_fixture(&[("K/1", None, body)]);
            structure("K/1", &cards, &parsed, &BTreeMap::new()).unwrap()
        };
        let clean = report(&body);
        assert_eq!(clean["imports"], json!([]));
        assert_eq!(clean["build"]["import_target"], json!([]));

        let malformed = format!("{body}\n- 缺少链接");
        let imports = import_lines(&malformed);
        assert_eq!(imports.len(), 1);
        assert!(imports[0].malformed);
        let with_fault = report(&malformed);
        let faults = with_fault["build"]["import_target"].as_array().unwrap();
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0]["target"], "缺少链接");
    }

    #[test]
    fn reference_figures_and_orphaned_definitions_create_no_import_faults() {
        let definition = format!("[fig]: artifact:{}", "a".repeat(64));
        for image in ["![Diagram][fig]\n\n", ""] {
            let body = format!("**引入**\n\n{image}{definition}");
            assert!(import_lines(&body).is_empty());
            let (cards, parsed) = model_fixture(&[("K/1", None, &body)]);
            let report = structure("K/1", &cards, &parsed, &BTreeMap::new()).unwrap();
            assert_eq!(report["build"]["import_target"], json!([]));
        }
    }

    #[test]
    fn legacy_image_links_do_not_declare_or_flag_model_shares() {
        let target = "K/2|a";
        let figure = format!("![说明\n结构：[[{target}]]](artifact:{})", "a".repeat(64));
        let stray = format!("{figure}\n\n正文对照 [[{target}]]。");
        let declared = format!("{figure}\n\n结构：[[{target}]]");
        for (body, expected_faults, has_import) in [
            (figure.as_str(), 0, false),
            (stray.as_str(), 1, false),
            (declared.as_str(), 0, true),
        ] {
            let (cards, parsed) = model_fixture(&[
                ("K/1", None, body),
                ("K/2", None, ""),
                (target, Some("设定"), ""),
            ]);
            let report = structure("K/1", &cards, &parsed, &BTreeMap::new()).unwrap();
            assert_eq!(report["parts"][0]["address"], target);
            let imports = report["imports"].as_array().unwrap();
            if has_import {
                assert_eq!(imports.len(), 1);
                assert_eq!(imports[0]["root"], target);
                assert_eq!(imports[0]["mode"], "legacy");
            } else {
                assert!(imports.is_empty());
            }
            assert_eq!(report["build"]["false_share"].as_array().unwrap().len(), expected_faults);
        }
    }

    #[test]
    fn a_promoted_handle_import_expands_and_passes_the_build_target_check() {
        let body = "**引入**\n- 单卡 [[~7#4]]";
        let (cards, parsed) = model_fixture(&[
            ("3/1", None, body),
            ("3/2", None, ""),
            ("3/2|a", Some("设定"), ""),
        ]);
        let body_of = |at: &str| parsed.get(at).map_or("", |card| card.body.as_ref());
        let resolve = |at: &str| (if at == "~7#4" { "3/2|a" } else { at }).to_string();
        let lines = import_lines(body);
        let expanded = expand_imports_with("3/1", &lines, &cards, &body_of, &resolve);
        assert_eq!(expanded.len(), 1);
        assert_eq!(expanded[0].root, "3/2|a");
        assert_eq!(expanded[0].mode, "card");
        assert_eq!(expanded[0].home.as_deref(), Some("3/2"));
        assert_eq!(expanded[0].block, ["3/2|a"]);
        assert!(expand_imports("3/1", &lines, &cards, &|at| body_of(at).to_string()).is_empty());

        let inbound = BTreeMap::from([("3/2|a".to_string(), BTreeSet::from(["3/1".to_string()]))]);
        let report = structure_in_with("3/1", None, &cards, &parsed, &inbound, &resolve).unwrap();
        assert_eq!(report["parts"][0]["address"], "3/2|a");
        assert_eq!(report["imports"][0]["root"], "3/2|a");
        assert_eq!(report["build"]["import_target"], json!([]));
        assert_eq!(report["build"]["false_share"], json!([]));
        assert_eq!(report["build"]["self_sufficient"], true);
        let lender = structure_in_with("3/2", None, &cards, &parsed, &inbound, &resolve).unwrap();
        assert_eq!(lender["lent"][0]["roots"], json!(["3/2|a"]));
        assert_eq!(heads_with("3/2|a", &cards, &inbound, &resolve), ["3/2", "3/1"]);
    }

    #[test]
    fn block_imports_stop_at_nested_heads_and_invert_membership_for_closure_parts() {
        let (cards, parsed) = model_fixture(&[
            ("0/1|a", None, ""),
            ("0/1|a|a", Some("结果"), "依赖 [[0/1|a|b]]。\n依赖 [[0/1|a|a|b|a]]。"),
            ("0/1|a|a|a", Some("推导"), "依赖 [[0/1|a|c]]。"),
            ("0/1|a|a|b", None, ""),
            ("0/1|a|a|b|a", Some("设定"), ""),
            ("0/1|a|b", Some("设定"), "依赖 [[0/1|a|d]]。"),
            ("0/1|a|c", Some("定义"), ""),
            ("0/1|a|d", Some("定义"), ""),
            ("0/1|b", None, "**引入**\n- 整块 [[0/1|a|a]]"),
        ]);
        let inbound = BTreeMap::new();
        let report = structure("0/1|b", &cards, &parsed, &inbound).unwrap();
        let import = &report["imports"][0];
        assert_eq!(import["members"], json!(["0/1|a|a", "0/1|a|a|a"]));
        assert_eq!(import["closure"], json!(["0/1|a|b", "0/1|a|c", "0/1|a|d"]));
        assert_eq!(heads("0/1|a|d", &cards, &inbound), ["0/1|a", "0/1|b"]);
        assert_eq!(heads("0/1|a|a|b|a", &cards, &inbound), ["0/1|a|a|b"]);
    }

    #[test]
    fn a_shared_parts_home_cannot_tolerate_a_third_model_part_it_imports() {
        let (cards, parsed) = model_fixture(&[
            ("0/1|a", None, "**引入**\n- 单卡 [[0/1|b|a]]"),
            ("0/1|a|a", Some("结果"), "依赖 [[0/1|a]]。\n依赖 [[0/1|a|b]]。\n依赖 [[0/1|b|a]]。"),
            ("0/1|a|b", Some("设定"), ""),
            ("0/1|b", None, ""),
            ("0/1|b|a", Some("设定"), ""),
            ("0/1|c", None, "**引入**\n- 单卡 [[0/1|a|a]]"),
        ]);
        let inbound = BTreeMap::new();
        assert_eq!(heads("0/1|b|a", &cards, &inbound), ["0/1|b", "0/1|a"]);
        let report = structure("0/1|c", &cards, &parsed, &inbound).unwrap();
        let build = &report["build"];
        let tolerated = build["tolerated"].as_array().unwrap().iter()
            .map(|item| item["premise"]["address"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(tolerated, ["0/1|a", "0/1|a|b"]);
        let closure = build["closure"].as_array().unwrap();
        assert_eq!(closure.len(), 1, "{build}");
        assert_eq!(closure[0]["from"], "0/1|a|a");
        assert_eq!(closure[0]["to"], "0/1|b|a");
        assert_eq!(build["self_sufficient"], false);
    }

    #[test]
    fn shared_cycles_within_and_across_imports_fail_self_sufficiency() {
        let (cards, parsed) = model_fixture(&[
            ("0/1|a", None, ""),
            ("0/1|a|a", Some("结果"), "依赖 [[0/1|b|a]]。"),
            ("0/1|a|b", Some("结果"), "依赖 [[0/1|a|b]]。"),
            ("0/1|b", None, ""),
            ("0/1|b|a", Some("结果"), "依赖 [[0/1|a|a]]。"),
            ("0/1|c", None, "**引入**\n- 整块 [[0/1|a]]\n- 单卡 [[0/1|b|a]]"),
        ]);
        let report = structure("0/1|c", &cards, &parsed, &BTreeMap::new()).unwrap();
        let build = &report["build"];
        assert_eq!(build["self_sufficient"], false);
        assert_eq!(build["order"].as_array().unwrap().len(), 3);
        let cycles = build["import_cycle"].as_array().unwrap();
        assert_eq!(cycles.len(), 2, "{build}");
        assert!(cycles.iter().any(|cycle| cycle["parts"] == json!(["0/1|a|a", "0/1|b|a"])));
        assert!(cycles.iter().any(|cycle| cycle["parts"] == json!(["0/1|a|b"])));
    }

    #[test]
    fn interdependent_import_runs_follow_card_edges_without_a_false_cycle() {
        let (cards, parsed) = model_fixture(&[
            ("0/1|a", None, ""),
            ("0/1|a|a", Some("结果"), "依赖 [[0/1|b|b]]。"),
            ("0/1|a|b", Some("设定"), ""),
            ("0/1|b", None, ""),
            ("0/1|b|a", Some("结果"), "依赖 [[0/1|a|b]]。"),
            ("0/1|b|b", Some("设定"), ""),
            ("0/1|c", None, "**引入**\n- 整块 [[0/1|a]]\n- 整块 [[0/1|b]]"),
        ]);
        let report = structure("0/1|c", &cards, &parsed, &BTreeMap::new()).unwrap();
        let build = &report["build"];
        let order = build["order"].as_array().unwrap().iter()
            .map(|part| part["address"].as_str().unwrap())
            .collect::<Vec<_>>();
        let position = |at: &str| order.iter().position(|part| *part == at).unwrap();
        assert!(position("0/1|a|b") < position("0/1|b|a"));
        assert!(position("0/1|b|b") < position("0/1|a|a"));
        assert_eq!(build["self_sufficient"], true, "{build}");
    }

    #[test]
    fn addresses_sort_in_folgezettel_order() {
        let mut addresses = vec!["3/10", "3/2|aa", "3/2|b", "3/9", "3/2|a|1", "3/2"];
        addresses.sort_by(|a, b| address_order(a, b));
        assert_eq!(
            addresses,
            ["3/2", "3/2|a|1", "3/2|b", "3/2|aa", "3/9", "3/10"]
        );
    }

    #[test]
    fn a_relation_note_is_the_sentence_that_makes_the_link() {
        let body = "本卡是模型 [[3/2]] 的动态。依赖时序 [[3/2|a|1]]：投资发生在**议价**之前，所以投资不足。另一句。";
        let at = body.find("[[3/2|a|1]]").unwrap();
        let note = sentence_around(body, at..at + "[[3/2|a|1]]".len(), |target| {
            if target == "3/2|a|1" {
                "时序".into()
            } else {
                target.into()
            }
        });
        assert_eq!(
            note,
            "依赖时序 「时序」：投资发生在议价之前，所以投资不足。"
        );
        let body = "- uses [[3/2|a]] for the payoffs\n- other";
        let at = body.find("[[").unwrap();
        assert_eq!(
            sentence_around(body, at..at + 11, |_| "setting".into()),
            "uses 「setting」 for the payoffs"
        );
    }

    #[test]
    fn only_a_bare_reply_cue_keeps_its_link_across_a_newline() {
        for trailing in ["", " ", "\t"] {
            let body = format!("印证{trailing}\n  [[x]]：说明\n继续。");
            let reads = read_links(&body, str::to_string);
            assert_eq!(reads[0].target, "x");
            assert_eq!(reads[0].kind, RelationKind::Illustrates, "{trailing:?}");
            assert_eq!(reads[0].note, "印证 「x」：说明");
        }

        let reads = read_links("**依据**\n见 [[x]]。", str::to_string);
        assert_eq!(reads[0].target, "x");
        assert_eq!(reads[0].kind, RelationKind::Refers);
        assert_eq!(reads[0].note, "见 「x」。");

        for separator in ["  \n", "\\\n", "\n　\n", "\n见 "] {
            let body = format!("印证{separator}[[x]]：说明。");
            assert_eq!(
                read_links(&body, str::to_string)[0].kind,
                RelationKind::Refers,
                "{separator:?}"
            );
        }
        for block in [
            "## 标题", "> 引文", "- 条目", "* 条目", "+ 条目", "1. 条目", "```", "~~~", "---", "***", "| 表格 |",
        ] {
            for body in [format!("印证\n{block}"), format!("{block}\n印证")] {
                assert!(ends_sentence(&body, body.find('\n').unwrap(), '\n'), "{body}");
            }
        }
    }

    /// S10 (#151): a Term use's note names the head it reaches, not the authored macro; an
    /// ordinary Link keeps its target.
    #[test]
    fn a_term_use_note_names_its_head_and_never_the_authored_macro() {
        let reads = read_links("均衡 [[均衡@2/1|a]] 决定价格。", |at| at.to_string());
        assert_eq!(reads.len(), 1);
        assert_eq!(reads[0].target, "2/1|a");
        assert_eq!(reads[0].form, LinkForm::Term);
        assert_eq!(reads[0].note, "均衡 「2/1|a」 决定价格。");
        let ordinary = read_links("见 [[2/1|a]] 的正文。", |at| at.to_string());
        assert_eq!(ordinary[0].note, "见 「2/1|a」 的正文。");
    }

    /// S16-AC01/S16-AC02 (#158, design 10.2): a Term use is the `term` kind because of its
    /// syntax. No relation word announces it, it neither takes nor lends an ordinary inherited
    /// kind, and a later ordinary Link never reads `term` as its own.
    #[test]
    fn a_term_use_is_the_term_kind_by_syntax_and_never_inherits_an_ordinary_kind() {
        let kinds = |body: &str| {
            read_links(body, |at| at.to_string())
                .into_iter()
                .map(|read| (read.target, read.kind.id()))
                .collect::<Vec<_>>()
        };
        let pair = |target: &str, kind: &'static str| (target.to_string(), kind);
        // The words before a Term use announce no kind for it: it is `term`.
        assert_eq!(
            kinds("依赖设定 [[均衡@2/1|a]] 的结论。"),
            [pair("2/1|a", "term")]
        );
        assert_eq!(kinds("反驳 [[均衡@2/1|a]] 的解释。"), [pair("2/1|a", "term")]);
        // A Term use between two ordinary Links leaves the first one's kind in place for the
        // second, and the second never inherits `term` itself.
        assert_eq!(
            kinds("依赖 [[0/1]] 与 [[均衡@2/1|a]] 与 [[0/2]]。"),
            [
                pair("0/1", "rests-on"),
                pair("2/1|a", "term"),
                pair("0/2", "rests-on")
            ]
        );
        // A Term use is no ordinary state at all: the next ordinary Link after it, with no
        // relation word of its own, is a plain reference.
        assert_eq!(
            kinds("[[均衡@2/1|a]] 与 [[0/2]]。"),
            [pair("2/1|a", "term"), pair("0/2", "refers")]
        );
        // `term` is not prose vocabulary: the English word announces nothing.
        assert_eq!(
            kinds("The term [[0/2]] is defined above."),
            [pair("0/2", "refers")]
        );
        assert!(
            !RELATION_KINDS
                .iter()
                .any(|(kind, _, _)| *kind == RelationKind::Term),
            "a Term use is assigned by syntax, never inferred from prose"
        );
    }

    /// S16-AC01 (#158): every emitted kind of a Link reads `term` for a Term use, so a general
    /// projection and a reasoning consumer share one vocabulary.
    #[test]
    fn the_kind_ids_name_every_link_kind_including_term() {
        assert_eq!(RelationKind::Term.id(), "term");
        assert_eq!(RelationKind::Term.to_string(), "term");
    }

    #[test]
    fn a_link_takes_its_kind_from_the_words_before_it_in_its_sentence() {
        let kinds = |body: &str| {
            read_links(body, |at| at.to_string())
                .into_iter()
                .map(|read| (read.target, read.kind.id()))
                .collect::<Vec<_>>()
        };
        let pair = |target: &str, kind: &'static str| (target.to_string(), kind);
        // The last announcing word before a Link names its kind; a Link right
        // after another in the same sentence shares it; a new sentence starts over.
        assert_eq!(
            kinds("依赖可承诺的还款 [[a]] 与清算比例 [[b]]。本卡是模型 [[m]] 的设定。"),
            [
                pair("a", "rests-on"),
                pair("b", "rests-on"),
                pair("m", "refers")
            ]
        );
        assert_eq!(
            kinds("依赖设定 [[s]]：区别在触发条件——[[x]] 里由状态触发，回应了 [[y]] 的不足。"),
            [
                pair("s", "rests-on"),
                pair("x", "contrasts"),
                pair("y", "contrasts")
            ]
        );
        assert_eq!(
            kinds("放宽“两期”：多期推广见 [[p]]；例 1 例示 [[q]]；反驳 [[r]]；类比 [[t]]。"),
            [
                pair("p", "relaxes"),
                pair("q", "illustrates"),
                pair("r", "objects"),
                pair("t", "corresponds")
            ]
        );
        // English words match at the start of a word only.
        assert_eq!(
            kinds("It relaxes [[a]]. This causes [[b]]. It uses [[c]]. A counterexample to [[d]]."),
            [
                pair("a", "relaxes"),
                pair("b", "refers"),
                pair("c", "rests-on"),
                pair("d", "objects")
            ]
        );
        // 比较静态 is no contrast.
        assert_eq!(kinds("均衡与比较静态见 [[e]]。"), [pair("e", "refers")]);
    }

    #[test]
    fn digest_words_for_corroboration_and_reference_have_kinds() {
        let kinds = |body: &str| {
            read_links(body, |at| at.to_string())
                .into_iter()
                .map(|read| (read.target, read.kind.id()))
                .collect::<Vec<_>>()
        };
        let pair = |target: &str, kind: &'static str| (target.to_string(), kind);
        // 印证 states a case that bears a claim out and 参照 a parallel point. 来自 is
        // an ordinary verb inside a clause (`只来自观察`), so it announces nothing.
        assert_eq!(
            kinds("结论直接来自 [[a]] 的导数公式。这印证 [[b]] 的判断。参照 [[c]]：均衡路径可能不唯一。"),
            [
                pair("a", "refers"),
                pair("b", "illustrates"),
                pair("c", "corresponds")
            ]
        );
        // 引出 points the other way (the linked Card builds on this one), so it
        // stays a plain reference; the later Card's 承接 carries the relation.
        assert_eq!(
            kinds("本部分承接 [[p]]，引出 [[n]] 的融资问题。"),
            [pair("p", "rests-on"), pair("n", "refers")]
        );
    }
}
