//! Mathematical units: a Model Card may state one mathematical unit, named by
//! its Math form. A Theory Card (`theory`) is the way into one theory and takes
//! in whole units by Link. A unit (`definition`, `axiom`, `theorem`,
//! `proposition`, `lemma`, `corollary`) is a model whose Model Card states one
//! definition, axiom, or result, and whose parts carry its intuition, examples,
//! proof, and boundaries under a fixed facet set.
//!
//! Units chunk: a proof rests on the statement of an earlier unit (a cited
//! premise), never on a step inside its proof (a reach-in). Attention follows
//! the parts' Emphasis: `core` is the focus tier, no emphasis the support tier,
//! `aside` the detail tier. A unit asks for at most [`CORE_BUDGET`] core parts.
//! Everything here is computed from the Math form, facets, emphasis, and Links;
//! only the form is stored.

use anyhow::{Result, bail};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use zt_check::markdown_images::without_images_or_definitions;

use crate::link::{LinkBody, LinkForm};
use crate::model::{self, Emphasis, Facet, Level, ModelIndex, RelationKind};
use crate::{Card, CardType};

/// What mathematical unit a Model Card states.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) enum MathForm {
    Theory,
    Definition,
    Axiom,
    Theorem,
    Proposition,
    Lemma,
    Corollary,
}

/// The most `core` parts a unit asks for; its Model Card is the fourth chunk.
pub(crate) const CORE_BUDGET: usize = 3;
/// The most main results a Theory Card lists.
pub(crate) const MAIN_RESULTS: usize = 7;
/// A unit cited by this many units or models takes one tier more attention.
pub(crate) const HIGH_LOAD: usize = 3;
/// The most companions a study station shows beside its focus.
const COMPANIONS: usize = 3;

pub(crate) const FORM_NEEDS_MODEL_CARD: &str =
    "only a Model Card (a whole model, without a facet) has a Math form";

impl MathForm {
    pub(crate) const ALL: [MathForm; 7] = [
        MathForm::Theory,
        MathForm::Definition,
        MathForm::Axiom,
        MathForm::Theorem,
        MathForm::Proposition,
        MathForm::Lemma,
        MathForm::Corollary,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            MathForm::Theory => "theory",
            MathForm::Definition => "definition",
            MathForm::Axiom => "axiom",
            MathForm::Theorem => "theorem",
            MathForm::Proposition => "proposition",
            MathForm::Lemma => "lemma",
            MathForm::Corollary => "corollary",
        }
    }

    /// The Chinese name a Card uses for the form.
    pub(crate) fn name_zh(self) -> &'static str {
        match self {
            MathForm::Theory => "理论",
            MathForm::Definition => "定义",
            MathForm::Axiom => "公理",
            MathForm::Theorem => "定理",
            MathForm::Proposition => "命题",
            MathForm::Lemma => "引理",
            MathForm::Corollary => "推论",
        }
    }

    pub(crate) fn parse(value: &str) -> Result<Self> {
        let value = value.trim().to_lowercase();
        MathForm::ALL
            .into_iter()
            .find(|form| value == form.id() || value == form.name_zh())
            .or(match value.as_str() {
                "def" => Some(MathForm::Definition),
                "thm" => Some(MathForm::Theorem),
                "prop" => Some(MathForm::Proposition),
                "lem" => Some(MathForm::Lemma),
                "cor" => Some(MathForm::Corollary),
                _ => None,
            })
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "unknown Math form `{value}`; expected theory, definition, axiom, theorem, proposition, lemma, corollary, or empty for none"
                )
            })
    }

    pub(crate) fn from_stored(value: Option<&str>) -> Option<Self> {
        value.and_then(|value| MathForm::parse(value).ok())
    }

    /// A unit states one definition, axiom, or result.
    pub(crate) fn is_unit(self) -> bool {
        self != MathForm::Theory
    }

    /// A result has a statement with hypotheses and, normally, a proof.
    pub(crate) fn is_result(self) -> bool {
        matches!(
            self,
            MathForm::Theorem | MathForm::Proposition | MathForm::Lemma | MathForm::Corollary
        )
    }
}

impl std::fmt::Display for MathForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

/// Parse an optional form argument: empty or `none` clears it.
pub(crate) fn parse_optional_form(value: &str) -> Result<Option<MathForm>> {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("none") {
        Ok(None)
    } else {
        MathForm::parse(value).map(Some)
    }
}

/// Store a Model Card's Math form; `None` clears it.
pub(crate) fn set_form(conn: &Connection, card: &Card, form: Option<MathForm>) -> Result<()> {
    crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::Edit(card.row_id))?;
    if form.is_some() && (card.card_type != CardType::Model || card.facet.is_some()) {
        bail!(FORM_NEEDS_MODEL_CARD);
    }
    conn.execute(
        "UPDATE cards SET math_form = ?1 WHERE row_id = ?2",
        params![form.map(MathForm::id), card.row_id],
    )?;
    Ok(())
}

/// The Model Card of a unit (not a Theory Card).
pub(crate) fn is_unit_head(card: &Card) -> bool {
    card.card_type == CardType::Model
        && card.facet.is_none()
        && card.form.is_some_and(MathForm::is_unit)
}

/// The Book notation table: an Idea Card whose title names it. A proof may rest on it.
pub(crate) fn is_notation_table(title: &str) -> bool {
    let title = title.trim();
    title.starts_with("符号表") || title.to_lowercase().starts_with("notation")
}

/// What a part presents in a unit, read from its facet (the text before a colon).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    Premises,
    Notation,
    Plan,
    Step,
    Derivation,
    Conclusion,
    Intuition,
    Picture,
    Example,
    NonExample,
    Counterexample,
    HypothesisRole,
    Equivalent,
    AltProof,
    Exercise,
    History,
}

/// The fixed facet set of units: each facet in Chinese and English, and its role.
pub(crate) const FACETS: [(&str, &str, Role); 16] = [
    ("前提", "premises", Role::Premises),
    ("记号", "notation", Role::Notation),
    ("证明思路", "proof plan", Role::Plan),
    ("证明", "proof step", Role::Step),
    ("推导", "derivation", Role::Derivation),
    ("结论", "conclusion", Role::Conclusion),
    ("直觉", "intuition", Role::Intuition),
    ("图示", "picture", Role::Picture),
    ("例子", "example", Role::Example),
    ("非例", "non-example", Role::NonExample),
    ("反例", "counterexample", Role::Counterexample),
    ("假设作用", "hypothesis role", Role::HypothesisRole),
    ("等价刻画", "equivalent form", Role::Equivalent),
    ("另证", "alternative proof", Role::AltProof),
    ("习题", "exercise", Role::Exercise),
    ("历史", "history", Role::History),
];

/// The role of a facet: its text before the first colon names one of [`FACETS`].
/// `证明思路` is the proof plan, any other `证明…` a proof step.
pub(crate) fn role(facet: &Facet) -> Option<Role> {
    let id = facet.id();
    let name = id
        .split(['：', ':'])
        .next()
        .unwrap_or(id)
        .trim()
        .to_lowercase();
    FACETS
        .iter()
        .find(|(zh, en, _)| name == *zh || name == *en)
        .or_else(|| {
            // A facet such as `证明x0存在` without a colon: the longest prefix wins.
            FACETS
                .iter()
                .filter(|(zh, en, _)| name.starts_with(zh) || name.starts_with(en))
                .max_by_key(|(zh, _, _)| zh.chars().count())
        })
        .map(|(_, _, role)| *role)
}

/// The labels a statement gives its hypotheses (H1, H2, …) or clauses (C1, C2, …).
pub(crate) fn labels(body: &str) -> Vec<String> {
    named_labels(body, true)
}

fn named_labels(text: &str, parenthesized: bool) -> Vec<String> {
    let text = without_images_or_definitions(text);
    let mut found = Vec::<String>::new();
    let bytes = text.as_bytes();
    for (start, &byte) in bytes.iter().enumerate() {
        if !matches!(byte, b'H' | b'C') {
            continue;
        }
        let digits = bytes[start + 1..].iter().take_while(|ch| ch.is_ascii_digit());
        let end = start + 1 + digits.count();
        let valid = if parenthesized {
            text[..start].ends_with(['(', '（']) && text[end..].starts_with([')', '）'])
        } else {
            !bytes[..start].last().is_some_and(u8::is_ascii_alphanumeric)
        };
        if end > start + 1 && valid {
            let label = &text[start..end];
            if !found.iter().any(|old| old.as_str() == label) {
                found.push(label.to_string());
            }
        }
    }
    found
}

/// The members a Theory Card lists: the Link targets of its `**结构**` (structure) section, in
/// order, or `None` when the card has no such section. Links elsewhere in the body (a problem's
/// prerequisite, a motivating example) cite a unit and never enrol it. Both directions of
/// membership read this (docs/math-digest-redesign-proposal.md §3.6).
fn theory_members(body: &str) -> Option<Vec<String>> {
    let body = without_images_or_definitions(body);
    let mut lines = model::named_section_lines(&body, &["结构", "structure"])?;
    // The card's `来源：` line names the book, not a member.
    lines.retain(|line| !line.trim_start().starts_with("来源"));
    Some(model::line_targets(&lines))
}

/// Ordinary Links in a named section, in the order they appear outside fenced code.
fn section_links(body: &str, names: &[&str]) -> Vec<String> {
    let body = without_images_or_definitions(body);
    model::line_targets(&model::named_section_lines(&body, names).unwrap_or_default())
}

struct TheoryEntry {
    has_structure: bool,
    members: Vec<String>,
    main_results: Vec<String>,
    objects: Vec<String>,
}

#[derive(Clone)]
struct IndexedLink {
    target: String,
    kind: RelationKind,
    form: LinkForm,
}

type Premises = (BTreeSet<String>, BTreeSet<String>);
type Memo<T> = RwLock<BTreeMap<String, Arc<OnceLock<T>>>>;

/// Take a slot under the map lock, then initialize it after releasing that lock.
fn memo_entry<T>(memo: &Memo<T>, at: &str) -> Arc<OnceLock<T>> {
    if let Some(entry) = memo.read().unwrap().get(at) {
        return Arc::clone(entry);
    }
    Arc::clone(memo.write().unwrap().entry(at.to_string()).or_default())
}

#[derive(Default)]
pub(crate) struct MathIndex {
    members_by_theory: BTreeMap<String, TheoryEntry>,
    theories_by_unit: BTreeMap<String, Vec<String>>,
    links_by_source: Memo<Vec<IndexedLink>>,
    citers_by_target: Memo<Vec<String>>,
    premises_by_unit: Memo<Premises>,
}

impl MathIndex {
    pub(crate) fn new(
        by_address: &BTreeMap<String, Card>,
        parsed: &BTreeMap<String, crate::ParsedCard>,
        resolve: &impl Fn(&str) -> String,
    ) -> Self {
        let mut index = Self::default();
        for (at, card) in by_address {
            if card.form != Some(MathForm::Theory) || crate::coord::is_handle(at) {
                continue;
            }
            let body = parsed.get(at).map_or("", |card| card.body.as_ref());
            let listed = theory_members(body);
            let has_structure = listed.is_some();
            let canonical_targets = |targets: Vec<String>| {
                let mut seen = BTreeSet::new();
                targets
                    .iter()
                    .map(|target| resolve(target))
                    .filter(|target| seen.insert(target.clone()))
                    .collect::<Vec<_>>()
            };
            let mut members = canonical_targets(listed.unwrap_or_default());
            // Citer groups also honor authored membership of models without a Math form.
            for target in members.iter().filter(|target| by_address.contains_key(*target)) {
                index.theories_by_unit.entry(target.clone()).or_default().push(at.clone());
            }
            members.retain(|unit| by_address.get(unit).is_some_and(is_unit_head));
            let member_set = members.iter().map(String::as_str).collect::<BTreeSet<_>>();
            let section = |names: &[&str]| {
                canonical_targets(section_links(body, names))
                    .into_iter()
                    .filter(|unit| member_set.contains(unit.as_str()))
                    .collect()
            };
            let main_results = section(&["主要结果", "main results"]);
            let objects = section(&["对象", "objects"]);
            index.members_by_theory.insert(
                at.clone(),
                TheoryEntry { has_structure, members, main_results, objects },
            );
        }
        for theories in index.theories_by_unit.values_mut() {
            theories.sort_by(|a, b| model::address_order(a, b));
        }
        index
    }
}

/// Everything a unit or theory report reads: the Cards, their texts, and who links whom.
pub(crate) struct View<'a> {
    pub(crate) by_address: &'a BTreeMap<String, Card>,
    pub(crate) parsed: &'a BTreeMap<String, crate::ParsedCard>,
    pub(crate) inbound: &'a BTreeMap<String, BTreeSet<String>>,
    pub(crate) membership: &'a ModelIndex,
    pub(crate) index: &'a MathIndex,
    pub(crate) resolve: &'a dyn Fn(&str) -> String,
    #[cfg(test)]
    pub(crate) citers_builds: &'a AtomicUsize,
}

impl View<'_> {
    fn title(&self, at: &str) -> &str {
        self.parsed
            .get(at)
            .map_or("", |parsed| parsed.title.as_str())
    }

    fn body(&self, at: &str) -> &str {
        self.parsed
            .get(at)
            .map_or("", |parsed| parsed.body.as_ref())
    }

    fn reads(&self, at: &str) -> Vec<IndexedLink> {
        memo_entry(&self.index.links_by_source, at)
            .get_or_init(|| {
                // These Links define the unit's premises and study order.
                let body = without_images_or_definitions(self.body(at));
                let Ok(links) = LinkBody::parse(&body) else {
                    return Vec::new();
                };
                model::read_link_kinds_from_parsed(&body, &links)
                    .map(|(target, kind, form)| IndexedLink {
                        target: (self.resolve)(target),
                        kind,
                        form,
                    })
                    .collect()
            })
            .clone()
    }

    fn form(&self, at: &str) -> Option<MathForm> {
        self.by_address.get(at).and_then(|card| card.form)
    }

    fn reference(&self, at: &str) -> Value {
        json!({ "address": at, "title": self.title(at), "form": self.form(at).map(MathForm::id) })
    }

    /// The Theory Cards that take a unit in.
    fn theories_of(&self, head: &str) -> &[String] {
        self.index.theories_by_unit.get(head).map_or(&[], Vec::as_slice)
    }

    /// The units and models that cite the unit `head` as a premise (rests-on to
    /// its Model Card), each once, outside the unit itself.
    fn citers(&self, head: &str) -> Vec<String> {
        memo_entry(&self.index.citers_by_target, head)
            .get_or_init(|| {
                #[cfg(test)]
                self.citers_builds.fetch_add(1, Ordering::Relaxed);
                self.build_citers(head)
            })
            .clone()
    }

    fn build_citers(&self, head: &str) -> Vec<String> {
        let mut citers = BTreeSet::new();
        for source in self.inbound.get(head).into_iter().flatten() {
            let cites = self
                .reads(source)
                .iter()
                .any(|read| read.target == head && read.kind == RelationKind::RestsOn);
            if !cites {
                continue;
            }
            let citer = self.membership.heads(source).first().unwrap_or(source);
            if citer.as_str() != head {
                citers.insert(citer);
            }
        }
        let mut citers = citers.into_iter().cloned().collect::<Vec<_>>();
        citers.sort_by(|a, b| model::address_order(a, b));
        citers
    }

    /// The full and statement-only premises of a unit. A reach-in counts the
    /// unit of the part it names.
    fn unit_premises(&self, own: &str) -> Premises {
        memo_entry(&self.index.premises_by_unit, own)
            .get_or_init(|| self.build_premises(own))
            .clone()
    }

    fn build_premises(&self, own: &str) -> Premises {
        let parts = self.membership.parts(own).iter().map(|at| {
            let part = &self.by_address[at];
            (at.as_str(), part.facet.as_ref().and_then(role) == Some(Role::Premises))
        });
        let cards = std::iter::once((own, true)).chain(parts);
        let mut premises = BTreeSet::new();
        let mut statement_premises = BTreeSet::new();
        for (at, in_statement) in cards {
            for read in self.reads(at) {
                if read.kind != RelationKind::RestsOn {
                    continue;
                }
                let unit = self.membership
                    .heads(&read.target)
                    .iter()
                    .find(|head| self.by_address.get(*head).is_some_and(is_unit_head));
                if let Some(unit) = unit
                    && unit.as_str() != own
                {
                    if in_statement {
                        statement_premises.insert(unit.clone());
                    }
                    premises.insert(unit.clone());
                }
            }
        }
        (premises, statement_premises)
    }
}

/// The tier of a part: its emphasis as attention.
fn tier(emphasis: Option<Emphasis>) -> &'static str {
    match emphasis {
        Some(Emphasis::Core) => "focus",
        None => "support",
        Some(Emphasis::Aside) => "detail",
    }
}

/// One stop of the study order: one focus, at most three companions.
fn station(pass: &str, focus: Vec<String>, companions: Vec<String>) -> Value {
    let mut companions = companions;
    companions.retain(|at| !focus.contains(at));
    let mut seen = BTreeSet::new();
    companions.retain(|at| seen.insert(at.clone()));
    companions.truncate(COMPANIONS);
    json!({ "pass": pass, "focus": focus, "companions": companions, "tools": [], "details": [] })
}

fn part_labels(view: &View<'_>, head: &str) -> BTreeMap<String, Vec<String>> {
    let parts = view.membership.parts(head);
    let own_labels = std::iter::once(head)
        .chain(parts.iter().map(String::as_str))
        .map(|at| {
            let facet = view.by_address[at].facet.as_ref().map_or("", Facet::id);
            let text = format!("{facet} {}\n\n{}", view.title(at), view.body(at));
            (at.to_string(), named_labels(&text, false))
        })
        .collect::<BTreeMap<_, _>>();
    let mut by_member = own_labels.clone();
    for at in parts {
        if view.by_address[at].facet.as_ref().and_then(role) != Some(Role::HypothesisRole) {
            continue;
        }
        for link in view.reads(at).into_iter().filter(|link| link.form == LinkForm::Ordinary) {
            if let Some(target_labels) = by_member.get_mut(&link.target) {
                for label in &own_labels[at] {
                    if !target_labels.contains(label) {
                        target_labels.push(label.clone());
                    }
                }
            }
        }
    }
    by_member.retain(|_, labels| !labels.is_empty());
    by_member
}

/// The math report of a unit: its form, labels, tiers, faults, citations, and
/// study order. `parts` are its members in build order (from the build report).
pub(crate) fn unit_report(
    view: &View<'_>,
    head: &str,
    form: MathForm,
    level: Option<Level>,
    order: &[Value],
) -> Value {
    let members = order
        .iter()
        .filter_map(|value| {
            let address = value["address"].as_str()?.to_string();
            let line = value["line"].as_str().unwrap_or("off").to_string();
            let part = view.by_address.get(&address)?;
            Some((address, line, part))
        })
        .collect::<Vec<_>>();
    let role_of = |part: &Card| part.facet.as_ref().and_then(role);
    let of_role = |wanted: Role| {
        members
            .iter()
            .filter(|(_, _, part)| role_of(part) == Some(wanted))
            .map(|(address, _, _)| address.clone())
            .collect::<Vec<_>>()
    };
    let examples = of_role(Role::Example);
    let non_examples = of_role(Role::NonExample);
    let intuition = of_role(Role::Intuition)
        .into_iter()
        .chain(of_role(Role::Picture))
        .collect::<Vec<_>>();
    let plans = of_role(Role::Plan);
    let steps = members
        .iter()
        .filter(|(_, line, part)| line == "main" && role_of(part) == Some(Role::Step))
        .map(|(address, _, part)| (address.clone(), part.emphasis))
        .collect::<Vec<_>>();

    // Attention: the Model Card is always the focus; parts take their emphasis.
    let mut tiers = serde_json::Map::new();
    tiers.insert(head.to_string(), json!("focus"));
    for (address, _, part) in &members {
        tiers.insert(address.clone(), json!(tier(part.emphasis)));
    }
    let core = members
        .iter()
        .filter(|(_, line, part)| line != "shared" && part.emphasis == Some(Emphasis::Core))
        .map(|(address, _, _)| address.clone())
        .collect::<Vec<_>>();
    // The first example and the first non-example form one contrast pair: one chunk.
    let pair = matches!((examples.first(), non_examples.first()), (Some(e), Some(n)) if core.contains(e) && core.contains(n));
    let chunks = core.len() - usize::from(pair);

    let mut faults = Vec::new();
    let mut fault = |name: &str, fix: String| faults.push(json!({ "fault": name, "fix": fix }));
    if matches!(form, MathForm::Definition) && examples.is_empty() {
        fault(
            "no_example",
            format!(
                "`{head}` is a definition with no `例子` part: add one object that meets it, with the computation that shows it"
            ),
        );
    }
    if matches!(form, MathForm::Definition) && non_examples.is_empty() {
        fault(
            "no_nonexample",
            format!(
                "`{head}` is a definition with no `非例` part: add one object that fails exactly one clause, and name the clause"
            ),
        );
    }
    if matches!(form, MathForm::Theorem | MathForm::Definition) && intuition.is_empty() {
        fault(
            "no_intuition",
            format!(
                "`{head}` has no `直觉` or `图示` part: say why it should be true, in words or a chart"
            ),
        );
    }
    let formal = level != Some(Level::Concept);
    if matches!(form, MathForm::Theorem | MathForm::Proposition) && formal && plans.is_empty() {
        fault(
            "no_plan",
            format!(
                "`{head}` is a formal result with no `证明思路` part: state the method, the key idea, the crux step, and the top-level steps"
            ),
        );
    }
    let crux = steps
        .iter()
        .filter(|(_, emphasis)| *emphasis == Some(Emphasis::Core))
        .map(|(address, _)| address.clone())
        .collect::<Vec<_>>();
    if form.is_result() && formal && steps.len() >= 3 && crux.is_empty() {
        fault(
            "no_crux",
            format!(
                "`{head}` has {} proof steps and none is `core`: mark the crux step, the one that carries the idea",
                steps.len()
            ),
        );
    }
    let crux_limit = if steps.len() >= 8 { 2 } else { 1 };
    if crux.len() > crux_limit {
        fault(
            "too_many_crux",
            format!(
                "`{head}` marks {} proof steps `core`; a proof of {} steps has at most {crux_limit} crux step(s): make the others regular",
                crux.len(),
                steps.len()
            ),
        );
    }
    if chunks > CORE_BUDGET {
        fault(
            "over_budget",
            format!(
                "`{head}` has {chunks} `core` chunks ({}); a unit asks for at most {CORE_BUDGET}: make the rest regular or aside",
                core.join(", ")
            ),
        );
    }

    let labels = labels(view.body(head));
    let citers = view.citers(head);
    let used_by = group_by_theory(view, &citers);
    let theories = view.theories_of(head);
    let study = unit_study(
        view,
        head,
        form,
        &members,
        &examples,
        &non_examples,
        &intuition,
        &plans,
        &crux,
        &citers,
    );
    let mut report = json!({
        "form": form.id(),
        "labels": labels,
        "tiers": tiers,
        "core": core,
        "crux": crux,
        "budget": { "chunks": chunks, "limit": CORE_BUDGET, "pair": pair },
        "faults": faults,
        "theories": theories.iter().map(|at| view.reference(at)).collect::<Vec<_>>(),
        "load": citers.len(),
        "building_block": building_block(view, head, &citers),
        "used_by": used_by,
        "study": study,
    });
    let part_labels = part_labels(view, head);
    if !part_labels.is_empty() {
        report["part_labels"] = json!(part_labels);
    }
    report
}

/// A unit that units of two or more theories cite, beside its own.
fn building_block(view: &View<'_>, head: &str, citers: &[String]) -> bool {
    let own = view.theories_of(head);
    let mut others = BTreeSet::new();
    for citer in citers {
        for theory in view.theories_of(citer) {
            if !own.contains(theory) {
                others.insert(theory);
            }
        }
    }
    others.len() + usize::from(!own.is_empty()) >= 2
}

/// Citers grouped by the theory that takes them in (`null` for a model in no theory).
fn group_by_theory(view: &View<'_>, citers: &[String]) -> Vec<Value> {
    let mut groups: BTreeMap<Option<String>, Vec<String>> = BTreeMap::new();
    for citer in citers {
        let theories = view.theories_of(citer);
        if theories.is_empty() {
            groups.entry(None).or_default().push(citer.clone());
        }
        for theory in theories {
            groups.entry(Some(theory.clone())).or_default().push(citer.clone());
        }
    }
    groups
        .into_iter()
        .map(|(theory, units)| {
            json!({
                "theory": theory.as_ref().map(|at| view.reference(at)),
                "units": units.iter().map(|at| view.reference(at)).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// The units a Card cites, as tool tabs: a lemma comes just in time.
fn tools(view: &View<'_>, at: &str, own: &str) -> Vec<Value> {
    let mut seen = BTreeSet::new();
    view.reads(at)
        .into_iter()
        .filter(|read| read.kind == RelationKind::RestsOn && read.target != own)
        .filter(|read| view.by_address.get(&read.target).is_some_and(is_unit_head))
        .filter(|read| seen.insert(read.target.clone()))
        .map(|read| {
            let form = view.form(&read.target);
            json!({
                "address": read.target,
                "title": view.title(&read.target),
                "form": form.map(MathForm::id),
                "just_in_time": form == Some(MathForm::Lemma),
            })
        })
        .collect()
}

/// The study order of a unit in Learn mode: passes of stations, each with one
/// focus and at most three companions.
#[allow(clippy::too_many_arguments)]
fn unit_study(
    view: &View<'_>,
    head: &str,
    form: MathForm,
    members: &[(String, String, &Card)],
    examples: &[String],
    non_examples: &[String],
    intuition: &[String],
    plans: &[String],
    crux: &[String],
    citers: &[String],
) -> Vec<Value> {
    let role_of = |part: &Card| part.facet.as_ref().and_then(role);
    let of_role = |wanted: Role| {
        members
            .iter()
            .filter(|(_, _, part)| role_of(part) == Some(wanted))
            .map(|(address, _, _)| address.clone())
            .collect::<Vec<_>>()
    };
    let h = head.to_string();
    let mut stations = Vec::new();
    // The unit with the most citers, with the last citer in Folgezettel order winning ties.
    let top_user = citers
        .iter()
        .max_by_key(|citer| view.citers(citer).len())
        .cloned();
    // Narrower and broader concepts, generalizations and special cases.
    let hierarchy = view
        .reads(head)
        .into_iter()
        .filter(|read| matches!(read.kind, RelationKind::Specializes | RelationKind::Relaxes))
        .map(|read| read.target)
        .collect::<Vec<_>>();
    if form == MathForm::Definition || form == MathForm::Axiom {
        let first_pair = examples
            .first()
            .into_iter()
            .chain(non_examples.first())
            .cloned()
            .collect::<Vec<_>>();
        if !first_pair.is_empty() {
            stations.push(station("meet", first_pair.clone(), vec![h.clone()]));
        }
        stations.push(station("meet", vec![h.clone()], first_pair.clone()));
        if let Some(first) = intuition.first() {
            stations.push(station("meet", vec![first.clone()], vec![h.clone()]));
        }
        for at in non_examples.iter().skip(1).chain(examples.iter().skip(1)) {
            stations.push(station("boundary", vec![at.clone()], vec![h.clone()]));
        }
        let mut connect = hierarchy.clone();
        connect.extend(of_role(Role::Equivalent));
        connect.extend(top_user.clone());
        stations.push(station("connect", vec![h.clone()], connect));
    } else {
        if let Some(first) = examples.first() {
            stations.push(station("meet", vec![first.clone()], vec![h.clone()]));
        }
        let mut beside = intuition.to_vec();
        beside.extend(examples.first().cloned());
        stations.push(station("meet", vec![h.clone()], beside));
        // Why: the premises, the plan, then each proof step in build order, face down.
        let mut previous: Option<String> = None;
        let mut why = Vec::new();
        for (index, (address, line, part)) in members.iter().enumerate() {
            if line != "main" {
                continue;
            }
            let role = role_of(part);
            if role == Some(Role::Derivation) {
                continue;
            }
            let mut companions = vec![h.clone()];
            let is_crux = crux.contains(address);
            if role == Some(Role::Plan) {
                companions = vec![h.clone()];
            } else if is_crux {
                companions = intuition
                    .iter()
                    .take(1)
                    .cloned()
                    .chain(plans.iter().take(1).cloned())
                    .collect();
                companions.extend(previous.clone());
            } else if let Some(previous) = &previous {
                companions = vec![previous.clone()];
                companions.extend(plans.iter().take(1).cloned());
            }
            let mut value = station("why", vec![address.clone()], companions);
            value["tools"] = json!(tools(view, address, head));
            // The Derivation parts after a step, and the parts beside it, wait as slips.
            let details = members[index + 1..]
                .iter()
                .take_while(|(_, line, part)| {
                    line == "side" || (line == "main" && role_of(part) == Some(Role::Derivation))
                })
                .map(|(address, _, _)| address.clone())
                .collect::<Vec<_>>();
            value["details"] = json!(details);
            if matches!(role, Some(Role::Step) | Some(Role::Conclusion) | None) {
                value["face_down"] = json!(true);
            }
            if is_crux {
                value["crux"] = json!(true);
            }
            why.push(value);
            previous = Some(address.clone());
        }
        stations.extend(why);
        // Boundary: each hypothesis role with the counterexamples it names.
        let counterexamples = of_role(Role::Counterexample);
        let mut met = BTreeSet::new();
        for at in of_role(Role::HypothesisRole) {
            let linked = view
                .reads(&at)
                .into_iter()
                .filter(|read| read.form == LinkForm::Ordinary)
                .map(|read| read.target)
                .filter(|target| members.iter().any(|(address, _, _)| address == target))
                .collect::<Vec<_>>();
            let mut companions = counterexamples
                .iter()
                .filter(|ce| {
                    linked.contains(ce) || view.reads(ce).iter()
                        .any(|read| read.form == LinkForm::Ordinary && read.target == at)
                })
                .cloned()
                .collect::<Vec<_>>();
            met.extend(companions.iter().cloned());
            companions.extend(
                linked
                    .into_iter()
                    .filter(|target| !counterexamples.contains(target)),
            );
            stations.push(station("boundary", vec![at.clone()], companions));
        }
        for at in counterexamples.iter().filter(|ce| !met.contains(*ce)) {
            stations.push(station("boundary", vec![at.clone()], vec![h.clone()]));
        }
        let mut connect = citers
            .iter()
            .filter(|citer| view.form(citer) == Some(MathForm::Corollary))
            .cloned()
            .collect::<Vec<_>>();
        connect.extend(hierarchy.clone());
        connect.extend(top_user.clone());
        let mut value = station("connect", vec![h.clone()], connect);
        value["details"] = json!(
            members
                .iter()
                .filter(|(_, _, part)| matches!(
                    role_of(part),
                    Some(Role::AltProof | Role::History | Role::Notation)
                ))
                .map(|(address, _, _)| address.clone())
                .collect::<Vec<_>>()
        );
        stations.push(value);
    }
    // Recall (Review mode): the statement face down, then the exercises.
    let mut recall = station("recall", vec![h.clone()], Vec::new());
    recall["face_down"] = json!(true);
    stations.push(recall);
    for at in of_role(Role::Exercise) {
        let mut value = station("recall", vec![at], vec![h.clone()]);
        value["face_down"] = json!(true);
        stations.push(value);
    }
    stations
}

/// Prerequisites come first, with book order breaking ties. When a cycle
/// stalls the sort, append all remaining units in book order and identify
/// the units in cycles among them.
fn theory_order(
    book_order: &[String],
    premises: &BTreeMap<String, BTreeSet<String>>,
) -> (Vec<String>, Vec<String>) {
    let ranks = book_order
        .iter()
        .enumerate()
        .map(|(rank, at)| (at.as_str(), rank))
        .collect::<BTreeMap<_, _>>();
    let mut indegrees = vec![0; book_order.len()];
    let mut dependents = vec![Vec::new(); book_order.len()];
    for (rank, unit) in book_order.iter().enumerate() {
        for premise in &premises[unit] {
            if let Some(&premise_rank) = ranks.get(premise.as_str()) {
                indegrees[rank] += 1;
                dependents[premise_rank].push(rank);
            }
        }
    }
    let mut ready = indegrees
        .iter()
        .enumerate()
        .filter_map(|(rank, &count)| (count == 0).then_some(rank))
        .collect::<BTreeSet<_>>();
    let mut placed = Vec::with_capacity(book_order.len());
    while let Some(rank) = ready.pop_first() {
        placed.push(book_order[rank].clone());
        for &dependent in &dependents[rank] {
            indegrees[dependent] -= 1;
            if indegrees[dependent] == 0 {
                ready.insert(dependent);
            }
        }
    }
    if placed.len() == book_order.len() {
        return (placed, Vec::new());
    }

    let remaining = book_order
        .iter()
        .zip(indegrees)
        .filter(|(_, count)| *count > 0)
        .map(|(unit, _)| unit.clone())
        .collect::<Vec<_>>();
    let nodes = remaining.iter().cloned().collect::<BTreeSet<_>>();
    let edges = nodes
        .iter()
        .map(|unit| (unit.clone(), premises[unit].intersection(&nodes).cloned().collect()))
        .collect::<BTreeMap<String, BTreeSet<String>>>();
    let cyclic = crate::dependencies::components(&nodes, &edges)
        .into_iter()
        .filter(|component| component.len() > 1 || edges[&component[0]].contains(&component[0]))
        .flatten()
        .collect::<BTreeSet<_>>();
    let cycles = remaining
        .iter()
        .filter(|unit| cyclic.contains(*unit))
        .cloned()
        .collect();
    placed.extend(remaining);
    (placed, cycles)
}

/// The theory report of a Theory Card: its units in dependency order with
/// their weights, the cycles and forward citations among them, the tools it
/// takes from other theories, the theories that use it, and its study passes.
pub(crate) fn theory_report(view: &View<'_>, head: &str) -> Value {
    let theory = &view.index.members_by_theory[head];
    let units = &theory.members;
    let main_results = &theory.main_results;
    let objects = &theory.objects;
    let member_set = units.iter().cloned().collect::<BTreeSet<_>>();
    // All premises (statement and proof) decide the order; the statement
    // premises alone are what a reader needs to read a unit at a step.
    let mut premises = BTreeMap::new();
    let mut statement_premises = BTreeMap::new();
    let mut citers = BTreeMap::new();
    for unit in units {
        let (all, statement) = view.unit_premises(unit);
        premises.insert(unit.clone(), all);
        statement_premises.insert(unit.clone(), statement);
        citers.insert(unit.as_str(), view.citers(unit));
    }
    let mut book_order = units.to_vec();
    book_order.sort_by(|a, b| model::address_order(a, b));
    let (placed, cycles) = theory_order(&book_order, &premises);
    let cycle = cycles
        .iter()
        .map(|unit| {
            json!({
                "unit": view.reference(unit),
                "fix": format!("`{unit}` rests, through other units, on itself: one proof must cite an earlier statement instead"),
            })
        })
        .collect::<Vec<_>>();
    let mut forward = Vec::new();
    for unit in units {
        for premise in &premises[unit] {
            if member_set.contains(premise)
                && model::address_order(premise, unit) == std::cmp::Ordering::Greater
            {
                forward.push(json!({
                    "from": unit,
                    "to": premise,
                    "note": format!("`{unit}` cites `{premise}`, which the book states later"),
                }));
            }
        }
    }
    // Tools: units of other theories that this theory's units cite.
    let mut tools = BTreeSet::new();
    for unit in units {
        for premise in &premises[unit] {
            if !member_set.contains(premise) {
                tools.insert(premise.clone());
            }
        }
    }
    let tools = tools
        .into_iter()
        .map(|tool| {
            let mut value = view.reference(&tool);
            value["theories"] = json!(view.theories_of(&tool));
            value
        })
        .collect::<Vec<_>>();
    // Users: theories (or models in none) whose units cite this theory's units.
    let mut users: BTreeMap<Option<String>, BTreeSet<String>> = BTreeMap::new();
    for unit in units {
        for citer in &citers[unit.as_str()] {
            if member_set.contains(citer) {
                continue;
            }
            let theories = view.theories_of(citer);
            if theories.is_empty() {
                users.entry(None).or_default().insert(citer.clone());
            }
            for theory in theories.iter().filter(|theory| theory.as_str() != head) {
                users.entry(Some(theory.clone())).or_default().insert(citer.clone());
            }
        }
    }
    let users = users
        .into_iter()
        .map(|(theory, citers)| {
            json!({
                "theory": theory.as_ref().map(|at| view.reference(at)),
                "units": citers.iter().map(|at| view.reference(at)).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();
    // Weights on the theory board: form, place in the Theory Card, and load.
    let weight = |unit: &str| {
        let form = view.form(unit);
        let base =
            if main_results.iter().any(|at| at == unit) || objects.iter().any(|at| at == unit) {
                2
            } else {
                match form {
                    Some(MathForm::Lemma) => 0,
                    _ => 1,
                }
            };
        let load = citers[unit].len();
        let raised = (base + usize::from(load >= HIGH_LOAD)).min(2);
        (["detail", "support", "focus"][raised], load)
    };
    let order = placed
        .iter()
        .map(|unit| {
            let (weight, load) = weight(unit);
            let mut value = view.reference(unit);
            value["weight"] = json!(weight);
            value["load"] = json!(load);
            value["level"] = json!(view.by_address[unit].level.map(Level::id));
            value["cites"] = json!(
                premises[unit]
                    .iter()
                    .filter(|premise| member_set.contains(*premise))
                    .collect::<Vec<_>>()
            );
            value["statement_cites"] = json!(
                statement_premises[unit]
                    .iter()
                    .filter(|premise| member_set.contains(*premise))
                    .collect::<Vec<_>>()
            );
            if main_results.contains(unit) {
                value["main"] = json!(true);
            }
            if objects.contains(unit) {
                value["object"] = json!(true);
            }
            value
        })
        .collect::<Vec<_>>();
    let mut faults = Vec::new();
    if main_results.len() > MAIN_RESULTS {
        faults.push(json!({
            "fault": "over_budget",
            "fix": format!("`{head}` lists {} main results; a theory lists at most {MAIN_RESULTS}: split the chapter into two or more theories", main_results.len()),
        }));
    }
    if !theory.has_structure {
        faults.push(json!({
            "fault": "no_structure",
            "fix": format!("`{head}` has no 结构 section: list the theory's units there, one Link each"),
        }));
    } else if units.is_empty() {
        faults.push(json!({
            "fault": "empty",
            "fix": format!("`{head}` takes in no unit: list its units in its 结构 section"),
        }));
    }
    // Study passes: orient, then each main result's prerequisite path. A lemma
    // comes just in time, at its step, by its statement only, so the path
    // follows a lemma's statement premises and leaves its proof premises.
    let position = placed
        .iter()
        .enumerate()
        .map(|(index, unit)| (unit.clone(), index))
        .collect::<BTreeMap<_, _>>();
    let mut met = BTreeSet::new();
    let mut path = Vec::new();
    let mut mains = main_results.to_vec();
    mains.sort_by(|a, b| model::address_order(a, b));
    for main in &mains {
        let mut needed = BTreeSet::new();
        let mut visited = BTreeSet::new();
        visited.insert(main.clone());
        let mut stack = vec![main.clone()];
        while let Some(at) = stack.pop() {
            let followed = if at != *main && view.form(&at) == Some(MathForm::Lemma) {
                &statement_premises
            } else {
                &premises
            };
            for premise in followed.get(&at).into_iter().flatten() {
                if member_set.contains(premise) && visited.insert(premise.clone()) {
                    needed.insert(premise.clone());
                    stack.push(premise.clone());
                }
            }
        }
        let mut steps = needed
            .into_iter()
            .filter(|unit| view.form(unit) != Some(MathForm::Lemma))
            .filter(|unit| !met.contains(unit))
            .collect::<Vec<_>>();
        steps.sort_by_key(|unit| position.get(unit).copied().unwrap_or(usize::MAX));
        met.extend(steps.iter().cloned());
        met.insert(main.clone());
        path.push(json!({ "result": main, "path": steps }));
    }
    let study = json!([
        { "pass": "orient", "focus": [head], "companions": main_results.iter().take(COMPANIONS).collect::<Vec<_>>() },
        { "pass": "path", "results": path },
        { "pass": "connect", "focus": [head], "tools": tools.iter().map(|tool| tool["address"].clone()).collect::<Vec<_>>(), "users": users.iter().map(|user| user["theory"]["address"].clone()).collect::<Vec<_>>() },
        { "pass": "recall", "focus": main_results, "face_down": true },
    ]);
    json!({
        "form": MathForm::Theory.id(),
        "units": units.len(),
        "order": order,
        "main_results": main_results,
        "objects": objects,
        "cycle": cycle,
        "forward": forward,
        "tools": tools,
        "users": users,
        "faults": faults,
        "study": study,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model_snapshot<'a>(
        rows: impl IntoIterator<Item = (&'a str, Option<MathForm>, Option<&'a str>, &'a str)>,
    ) -> crate::ops::Snapshot {
        let cards = rows.into_iter().enumerate()
            .map(|(row, (address, form, facet, body))| Card {
                row_id: row as i64 + 1,
                address: address.to_string(),
                citation_key: None,
                is_topic: false,
                is_lit: false,
                bibtex: None,
                text: format!("# {address}\n\n{body}").into(),
                workspace: crate::Workspace::Agent,
                card_type: CardType::Model,
                facet: facet.map(|facet| Facet::parse(facet).unwrap()),
                emphasis: None,
                level: Some(Level::Formal),
                hub_level: None,
                form,
                term_name: None,
            })
            .collect();
        crate::ops::Snapshot::from_cards_aliased(
            cards, crate::tree_lock::LockView::empty(), 0, BTreeMap::new(),
        ).unwrap()
    }

    fn theory_with_units(body: &str, units: &[(&str, &str)]) -> Value {
        let head = "book/20";
        let cards = std::iter::once((head, Some(MathForm::Theory), None, body)).chain(
            units.iter().map(|&(address, body)| (address, Some(MathForm::Theorem), None, body)),
        );
        model_snapshot(cards).model(head).unwrap()["math"].clone()
    }

    #[test]
    fn hypothesis_role_labels_propagate_only_to_direct_targets() {
        let snapshot = model_snapshot([
            ("bk/1", Some(MathForm::Theorem), None, "(H1) 与 (H2)。"),
            ("bk/1|a", None, Some("假设作用：H1"), "见 [[bk/1|b]]。"),
            ("bk/1|b", None, Some("假设作用：H2"), "见 [[bk/1|c]]。"),
            ("bk/1|c", None, Some("反例"), "去掉第二条假设时结论不成立。"),
        ]);
        let report = snapshot.model("bk/1").unwrap();
        let labels = &report["math"]["part_labels"];
        assert_eq!(labels["bk/1|b"], json!(["H2", "H1"]));
        assert_eq!(labels["bk/1|c"], json!(["H2"]));
    }

    #[test]
    fn theory_order_prioritizes_book_rank_and_reports_only_cycle_members() {
        let report = theory_with_units(
            "**结构**\n- [[book/12]]\n- [[book/8]]\n- [[book/3]]\n- [[book/7]]\n- [[book/2]]\n- [[book/6]]\n- [[book/10]]\n- [[book/9]]\n- [[book/5]]",
            &[
                ("book/2", "依赖 [[book/3]]。"),
                ("book/3", "陈述。"),
                ("book/5", "依赖 [[book/6]]、[[book/3]]。"),
                ("book/6", "依赖 [[book/7]]。"),
                ("book/7", "依赖 [[book/6]]。"),
                ("book/8", "依赖 [[book/9]]。"),
                ("book/9", "依赖 [[book/8]]、[[book/7]]。"),
                ("book/10", "陈述。"),
                ("book/12", "陈述。"),
            ],
        );
        let order = report["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|unit| unit["address"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            order,
            ["book/3", "book/2", "book/10", "book/12", "book/5", "book/6", "book/7", "book/8", "book/9"],
        );
        let cycle = report["cycle"]
            .as_array()
            .unwrap()
            .iter()
            .map(|fault| fault["unit"]["address"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(cycle, ["book/6", "book/7", "book/8", "book/9"]);
    }

    #[test]
    fn a_back_edge_to_the_main_result_keeps_it_out_of_its_own_study_path() {
        let report = theory_with_units(
            "**主要结果**：[[book/2]]\n\n**结构**\n- [[book/2]]\n- [[book/3]]\n- [[book/4]]",
            &[
                ("book/2", "依赖 [[book/3]]。"),
                ("book/3", "依赖 [[book/2]]、[[book/4]]。"),
                ("book/4", "陈述。"),
            ],
        );
        assert_eq!(report["study"][1]["results"], json!([
            { "result": "book/2", "path": ["book/4", "book/3"] },
        ]));
    }

    #[test]
    fn forms_parse_in_both_languages_and_only_theories_are_not_units() {
        assert_eq!(MathForm::parse("定理").unwrap(), MathForm::Theorem);
        assert_eq!(MathForm::parse(" Lemma ").unwrap(), MathForm::Lemma);
        assert_eq!(MathForm::parse("prop").unwrap(), MathForm::Proposition);
        assert!(MathForm::parse("formal").is_err());
        assert_eq!(parse_optional_form("none").unwrap(), None);
        assert!(!MathForm::Theory.is_unit());
        assert!(MathForm::Corollary.is_result());
        assert!(!MathForm::Definition.is_result());
    }

    #[test]
    fn facets_name_their_role_by_the_text_before_the_colon() {
        let role_of = |facet: &str| role(&Facet::parse(facet).unwrap());
        assert_eq!(role_of("证明思路"), Some(Role::Plan));
        assert_eq!(role_of("证明：x0 存在"), Some(Role::Step));
        assert_eq!(role_of("证明x0存在"), Some(Role::Step));
        assert_eq!(role_of("推导：右侧点"), Some(Role::Derivation));
        assert_eq!(role_of("假设作用：H1"), Some(Role::HypothesisRole));
        assert_eq!(role_of("反例：有理数域"), Some(Role::Counterexample));
        assert_eq!(role_of("non-example"), Some(Role::NonExample));
        assert_eq!(role_of("Proof plan"), Some(Role::Plan));
        assert_eq!(role_of("设定"), None);
    }

    #[test]
    fn labels_and_sections_are_read_from_the_body() {
        let body = "**陈述**：\n- (H1) $f$ 连续。\n- （H2） $f(a)<c$。\n- (C1) 定义。见 (H1)。";
        assert_eq!(labels(body), ["H1", "H2", "C1"]);
        let theory = "**问题**：为什么？[[b/1]]\n\n**主要结果**：\n- [[b/4|d]]：介值定理。\n- [[b/4|e]]\n\n**对象**：[[b/4|b]]\n\n## 结构\n- [[b/4|c]]";
        assert_eq!(section_links(theory, &["主要结果"]), ["b/4|d", "b/4|e"]);
        assert_eq!(section_links(theory, &["对象"]), ["b/4|b"]);
        assert_eq!(section_links(theory, &["结构"]), ["b/4|c"]);
    }

    #[test]
    fn image_captions_do_not_supply_math_labels_or_theory_members() {
        let figure = format!("![(H1) (C1) $f$ 依赖 [[b/5|b]]](artifact:{})", "a".repeat(64));
        assert!(labels(&figure).is_empty());
        assert!(named_labels(&figure, false).is_empty());
        let statement = format!("{figure} (H1) $f$ 连续。");
        assert_eq!(labels(&statement), ["H1"]);
        assert_eq!(named_labels(&statement, false), ["H1"]);

        let theory = format!("## 结构\n- {figure}\n- [[b/5|a]]");
        assert_eq!(theory_members(&theory).unwrap(), ["b/5|a"]);
        assert_eq!(section_links(&theory, &["结构"]), ["b/5|a"]);
    }

    #[test]
    fn a_theory_takes_in_only_the_units_its_structure_lists() {
        // docs/math-digest-redesign-proposal.md §3.6: a prerequisite or motivating example linked in
        // the problem or the main results is cited, not enrolled.
        let theory = "**问题**：为什么能略去高阶小量？见 [[b/2|d]]。\n\n**主要结果**：\n- [[b/5|a]]\n\n**结构**：\n- [[b/5|a]] 幂法则\n- [[b/5|c]] 负幂\n\n来源：[[b]] 第 4 章";
        assert_eq!(theory_members(theory), Some(vec!["b/5|a".to_string(), "b/5|c".to_string()]));
        assert_eq!(theory_members("**结构**：[[b/7|a]]"), Some(vec!["b/7|a".to_string()]));
        // No structure section is a fault the report names, never an empty or guessed membership.
        assert_eq!(theory_members("**主要结果**：[[b/5|a]]"), None);
    }

    #[test]
    fn notation_tables_are_named_by_their_title() {
        assert!(is_notation_table("符号表：《分析》"));
        assert!(is_notation_table("Notation of the book"));
        assert!(!is_notation_table("连续"));
    }
}
