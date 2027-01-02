//! `zt-check`: the command-line input adapter of the Card quality check. It reads
//! the drafts (`--json`), or the live Cards through one `zt mcp` (`--model`,
//! `--addresses`, `--cards`/`--log`), materializes the term table, level, and
//! Workspace title context, hands them to the process-free core, and prints the
//! familiar fault lines.
//!
//! The rules themselves live in `core`, the text semantics in `text`, and the
//! report policy in `policy`; this module owns only the inputs, the output, and
//! the archive client. It is compiled only with the `cli` feature.

use crate::core::{Check, Diagnostic, Limits, Scope, Severity, rendered_sentences};
use crate::mcp::Zt;
use crate::policy::{Applicability, CheckReport, DEFAULT_RULES, LIST_SPLIT, ratchet, select_rules};
use crate::text::{
    TitleContext, BOOK_ANCHOR, BOOK_CARD, culture, from_utf16_form, key, passive, plain, prop, ps_eq,
    ps_in, ps_string, text, utf16_form,
};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

// The public library surface the digest and reports already call. The items now
// live in `core` and `text`; these re-exports keep every existing caller working.
pub use crate::core::{line_r2_faults, line_r5_faults, source_evidence};
pub use crate::text::{
    TITLE_SIMILARITY, TermRow, sentence_fits, term_table, title_bigrams, title_fits, title_key,
    title_similarity,
};

/// Returns the rendered sentences that would trigger the Card checker's R4 passive rule.
pub fn line_r4_faults(line: &str) -> Vec<String> {
    rendered_sentences(line)
        .filter(|sentence| passive(&plain(sentence)))
        .map(|sentence| from_utf16_form(&sentence))
        .collect()
}

const USAGE: &str = "usage:
  zt-check --version
  zt-check --version-json
  zt-check --json <file> [--setting <address>] [--level concept|formal|empirical] [--require-explain] [limits]
  zt-check --draft <file> [--report <file>] [--workspace human|agent] [--setting <address>] [limits]
  zt-check --model <address> [--skip-shared] [--setting <address>] [--level concept|formal|empirical] [--require-explain] [limits]
  zt-check --model <address> --stage fold|settings|restructure|final [--format text|json]
  zt-check --model <address> --premises|--settings [--symbols]|--network|--charts [--format text|json]
  zt-check --post-triage-all --tree <key> [--skip-concept] [--heads <h1,h2,...>] [--format json]
  zt-check --post-triage-all --model <head> [--format json]
  zt-check --draft-diff <orig.json> <draft.json> [--chapters a,b,...] [--format text|json]
  zt-check --tree <key> [--snapshot <file>] [--format text|json]
  zt-check --charts-json <file> [--format text|json]
  zt-check --addresses <a,b,...> [--setting <address>] [--level concept|formal|empirical] [--require-explain] [limits]
  zt-check --cards <a,b,...> [--log <file>] [--book <key>] [--rules R2,R3,...] [limits]
every mode: [--workspace human|agent] [--report <file>]
limits: --max-sentences 12 --max-chars 400 --max-steps 6 --max-explain-sentences 16
        --max-explain-chars 600 --min-idea-chars 40 --max-idea-chars 300 --min-reason 8
exit: 0 complete and no blocking fault, 1 complete with a blocking fault,
      2 invalid, incomplete, stale contract, or infrastructure failure
      --post-triage-all exits 0 for a complete report with any per-head verdict";

// --- inputs -----------------------------------------------------------------------------------

/// `--json`: the established entry format (a JSON array of entries, one entry, or a
/// bundle whose `context` gives I6 its read-only Workspace titles).
///
/// The returned count is the number of blocking diagnostics, the count every mode
/// publishes as `faults: N` (design 8.1, R0187).
#[cfg(test)]
fn check_json(
    raw: &str,
    setting: &str,
    limits: Limits,
    require_explain: bool,
    level: &str,
) -> Result<(Vec<String>, usize)> {
    let options = Options {
        setting: (!setting.is_empty()).then(|| setting.to_string()),
        level: level.to_string(),
        require_explain,
        limits,
        ..Options::default()
    };
    let outcome = check_draft(raw, InputKind::Json, &options)?;
    let lines = outcome.report.lines();
    Ok((lines, outcome.report.blockers))
}

/// Which draft format a file holds: the established entry array (`--json`) or the
/// exact proposed-write bundle whose Cards carry their own full text (`--draft`,
/// design 8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputKind {
    Json,
    Draft,
}

/// One draft as the bundle declares it: the candidate Cards, the context they were
/// checked against, the Workspace they belong to, the check families the bundle
/// declares complete, and the rule/policy binding it pins (design 8.2).
pub(crate) struct Bundle {
    pub(crate) cards: Vec<Value>,
    pub(crate) context: Arc<TitleContext>,
    pub(crate) supplied_context: bool,
    pub(crate) context_complete: bool,
    pub(crate) workspace: Option<String>,
    pub(crate) declared: Option<Vec<String>>,
    pub(crate) rule_version: Option<String>,
    pub(crate) policy_hash: Option<String>,
}

/// Read a draft file. `--json` keeps its established entry format; `--draft` reads
/// the exact proposed-write bundle of design 8.2.
pub(crate) fn read_bundle(raw: &str, kind: InputKind) -> Result<Bundle> {
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let value: Value = serde_json::from_str(raw).context("the file is not JSON")?;
    let (cards, bundle) = match value {
        Value::Object(map) if map.contains_key("cards") => {
            let cards = match map.get("cards") {
                Some(Value::Array(items)) => items.clone(),
                Some(other) => vec![other.clone()],
                None => Vec::new(),
            };
            (cards, map)
        }
        Value::Array(items) => (items, Map::new()),
        other => (vec![other], Map::new()),
    };
    let cards = match kind {
        InputKind::Json => cards,
        InputKind::Draft => cards
            .iter()
            .enumerate()
            .map(|(index, card)| draft_entry(card, index))
            .collect::<Result<Vec<_>>>()?,
    };
    let (context, supplied_context, context_complete) = draft_context(&bundle, kind)?;
    let declared = bundle
        .get("context")
        .and_then(|context| context.get("complete_for"))
        .map(|names| {
            names
                .as_array()
                .map(|names| {
                    names
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
    let text = |name: &str| {
        bundle
            .get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    Ok(Bundle {
        cards,
        context: Arc::new(context),
        supplied_context,
        context_complete,
        workspace: text("workspace").map(|workspace| workspace.to_lowercase()),
        declared,
        rule_version: text("rule_version"),
        policy_hash: text("policy_hash"),
    })
}

/// The Workspace title context a bundle supplies, and what it declares about it.
fn draft_context(bundle: &Map<String, Value>, kind: InputKind) -> Result<(TitleContext, bool, bool)> {
    let Some(context) = bundle.get("context").filter(|context| context.is_object()) else {
        return Ok((TitleContext::default(), false, false));
    };
    if kind == InputKind::Json && context.get("cards").is_none() {
        // The established `--json` envelope: `{complete, titles}`.
        return Ok((TitleContext::from_json(context), true, context["complete"] == true));
    }
    let cards = context
        .get("cards")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if cards.is_empty() && context.get("titles").is_none() {
        return Ok((TitleContext::default(), false, false));
    }
    let titles = cards
        .iter()
        .map(|card| {
            json!({
                "address": card.get("address").cloned().unwrap_or(Value::Null),
                "title": card.get("title").cloned().unwrap_or(Value::Null),
                "workspace": card.get("workspace").cloned().unwrap_or(Value::Null),
                "type": card.get("type").cloned().unwrap_or(Value::Null),
                "facet": card.get("facet").cloned().unwrap_or(Value::Null),
                "restatement": card.get("restatement").cloned().unwrap_or(Value::Null),
            })
        })
        .collect::<Vec<_>>();
    let complete = declared(context, "graph");
    Ok((
        TitleContext::from_json(&json!({ "complete": complete, "titles": titles })),
        true,
        complete,
    ))
}

/// Whether a bundle declares one check family complete.
fn declared(context: &Value, family: &str) -> bool {
    context
        .get("complete_for")
        .and_then(Value::as_array)
        .is_some_and(|names| names.iter().any(|name| name.as_str() == Some(family)))
}

/// One `--draft` Card: the exact Card text with its type fields (design 8.2). An
/// address the caller cannot know yet stays provisional, so a fault line can name
/// the draft without inventing an allocation (R0195).
fn draft_entry(card: &Value, index: usize) -> Result<Value> {
    let address = ps_string(prop(card, "address"));
    let address = if address.trim().is_empty() {
        format!("draft:{}", index + 1)
    } else {
        address
    };
    let text_value = text_of(card, "text");
    if text_value.trim().is_empty() {
        bail!("draft Card `{address}` has no `text`: a draft carries the exact Card text");
    }
    let (title, body) =
        split_card_text(&text_value).with_context(|| format!("draft Card `{address}`"))?;
    let mut entry = Map::new();
    entry.insert("address".into(), json!(address));
    entry.insert("title".into(), json!(title));
    entry.insert("body".into(), json!(body));
    let declared_type = text_of(card, "type");
    let declared_category = text_of(card, "category");
    let (kind, other) = if declared_type.is_empty() {
        (declared_category.clone(), String::new())
    } else {
        (declared_type.clone(), declared_category.clone())
    };
    if !other.is_empty() && !ps_eq(&other, &kind) {
        bail!(
            "draft Card `{address}` names both a type `{declared_type}` and a category `{declared_category}`; name its type once"
        );
    }
    if !kind.trim().is_empty() {
        entry.insert(
            "type".into(),
            json!(kind.trim().to_ascii_lowercase()),
        );
        entry.insert(
            "category".into(),
            json!(draft_category(&kind).with_context(|| format!("draft Card `{address}`"))?),
        );
    }
    // Every other entry fact the rules read travels unchanged; the draft names the
    // exact proposed write, not a second input language.
    for name in [
        "facet",
        "level",
        "form",
        "has_parts",
        "line",
        "book",
        "parent",
        "links",
        "kinds",
        "relations",
        "sources",
        "workspace",
        "inbound",
        "inbound_kinded",
        "term",
        "term_role",
        "term_list",
        "term_rows",
        "term_head",
        "term_head_category",
        "term_targets",
        "term_invalid_targets",
        "before",
    ] {
        if let Some(value) = prop(card, name) {
            entry.insert(name.to_string(), value.clone());
        }
    }
    Ok(Value::Object(entry))
}

/// A draft must open on its first line with `# <title>`.
fn split_card_text(text: &str) -> Result<(String, String)> {
    use crate::text::{EnvelopeError, TitleMode};

    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if !text.starts_with("# ") {
        bail!("the text must open with `# <title>`");
    }
    match crate::text::split_card_text(&text, TitleMode::RequireNonEmpty) {
        Ok(card) => Ok((card.title, card.body)),
        Err(EnvelopeError::MissingHeading | EnvelopeError::EmptyTitle) => {
            bail!("the text must open with `# <title>`")
        }
        Err(error) => Err(error.into()),
    }
}

/// The layer role a draft's type names. A Term Card takes no Idea layer rule; its T rules run
/// from its `type` and its exact name (S09, #152).
fn draft_category(kind: &str) -> Result<&'static str> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "idea" => Ok("idea"),
        "event" => Ok("event"),
        "finding" => Ok("finding"),
        "model" => Ok("model"),
        "hub" => Ok("hub"),
        "term" => Ok("term"),
        other => bail!("unknown draft type `{other}`; expected idea, event, finding, model, hub, or term"),
    }
}

/// What one draft run decided, and the facts its status document publishes.
#[derive(Debug)]
pub(crate) struct DraftOutcome {
    pub(crate) report: CheckReport,
    pub(crate) missing: Vec<String>,
    pub(crate) reasons: Vec<String>,
    pub(crate) workspace: String,
    pub(crate) contract: crate::contract::Contract,
}

/// Check one draft under the checker's built-in policy and report exactly which
/// families the answer covers (design 8.2, US021). An unknown family, a stale rule
/// binding, or two different Workspaces is an invalid invocation, never a pass.
fn check_draft(raw: &str, kind: InputKind, options: &Options) -> Result<DraftOutcome> {
    check_bundle(read_bundle(raw, kind)?, kind, options)
}

fn check_bundle(mut bundle: Bundle, kind: InputKind, options: &Options) -> Result<DraftOutcome> {
    let workspace = match (bundle.workspace.clone(), options.workspace.clone()) {
        (Some(bundle), Some(flag)) if !ps_eq(&bundle, &flag) => bail!(
            "the draft names workspace {bundle} and --workspace names {flag}; name one Workspace"
        ),
        (Some(bundle), _) => bundle,
        (None, flag) => flag.unwrap_or_else(|| "agent".to_string()),
    };
    if let Some(rule_version) = &bundle.rule_version
        && !ps_eq(rule_version, crate::contract::RULE_VERSION)
    {
        bail!(
            "stale check contract: the draft binds rule version {rule_version}, this zt-check uses {}",
            crate::contract::RULE_VERSION
        );
    }
    let contract = crate::contract::Contract::built_in(&options.limits);
    let policy_bound = bundle
        .policy_hash
        .as_deref()
        .map(|hash| ps_eq(hash, &contract.policy_hash));
    let declared = bundle.declared.clone().unwrap_or_else(|| match kind {
        InputKind::Json => vec!["local".to_string()],
        InputKind::Draft => vec!["envelope".to_string(), "local".to_string()],
    });
    for family in &declared {
        if !crate::contract::FAMILIES.contains(&family.as_str()) {
            bail!(
                "unknown check family `{family}`; a draft declares {}",
                crate::contract::FAMILIES.join(", ")
            );
        }
    }
    let mut missing = Vec::new();
    let mut reasons = Vec::new();
    for family in crate::contract::FAMILIES {
        let is_declared = declared.iter().any(|name| name == family);
        let backed = match family {
            "envelope" => kind == InputKind::Draft,
            "graph" => bundle.supplied_context && bundle.context_complete,
            "policy" => policy_bound == Some(true),
            _ => true,
        };
        if is_declared && backed {
            continue;
        }
        missing.push(family.to_string());
        reasons.push(if is_declared {
            match family {
                "envelope" => "the entry format carries no exact Card text, so its envelope is unchecked".to_string(),
                "graph" => "the graph checks need a complete Workspace context (`context.cards` with `complete_for` graph)".to_string(),
                "policy" => "the draft binds no policy hash, or one other than this checker's built-in policy; a live check or a bound archive policy hash decides it".to_string(),
                _ => String::new(),
            }
        } else {
            match family {
                "placement" => "placement (the allocated address, Link targets, Access and Locks) needs a service preview; a self-check reserves no future write".to_string(),
                "policy" => "the draft carries no archive policy; the answer uses the checker's built-in defaults".to_string(),
                "graph" => "the bundle declares no complete Workspace context".to_string(),
                "envelope" => "the bundle does not carry the exact Card text".to_string(),
                _ => format!("the bundle does not declare `{family}` complete"),
            }
        });
    }
    for card in &mut bundle.cards {
        if ps_string(prop(card, "workspace")).is_empty() {
            card["workspace"] = json!(workspace);
        }
    }
    let setting_body = options
        .setting
        .as_deref()
        .filter(|at| !at.is_empty())
        .and_then(|at| card_at(&bundle.cards, at))
        .map(|card| ps_string(prop(card, "body")));
    let card_is_formal_econ = |card: &Value| -> bool {
        let lvl = {
            let c = text(prop(card, "level"));
            if c.is_empty() { options.level.clone() } else { c }
        };
        ps_eq(&lvl, "formal") && text(prop(card, "form")).is_empty()
    };
    let all_formal = !bundle.cards.is_empty() && bundle.cards.iter().all(card_is_formal_econ);
    let any_formal = bundle.cards.iter().any(card_is_formal_econ);
    let shared: Vec<String> = bundle
        .cards
        .iter()
        .filter(|card| ps_eq(&text_of(card, "line"), "shared"))
        .map(|card| ps_string(prop(card, "address")))
        .collect();
    let check = Check::new(
        options.limits.clone(),
        options.require_explain,
        &options.level,
    )
    .with_terms(setting_body.as_deref())
    .with_shared(shared)
    .with_shared_context(bundle.context)
    .with_policies(contract.policy.clone());
    let report = if any_formal && !all_formal {
        let (formal_cards, other_cards): (Vec<Value>, Vec<Value>) = bundle
            .cards
            .iter()
            .cloned()
            .partition(|c| card_is_formal_econ(c));
        let mut combined = check_report(&check, &formal_cards)?;
        let other_rep = check_report(&check, &other_cards)?;
        combined.diagnostics.extend(other_rep.diagnostics);
        combined.blockers += other_rep.blockers;
        combined
    } else {
        check_report(&check, &bundle.cards)?
    };
    Ok(DraftOutcome {
        report,
        missing,
        reasons,
        workspace,
        contract,
    })
}

/// Check the proposed Cards, applying the legacy ratchet when the bundle pairs any of
/// them with its old authored version (design 6.3).
fn check_report(check: &Check, cards: &[Value]) -> Result<CheckReport> {
    let before = before_entries(cards)?;
    if before.is_empty() {
        return Ok(CheckReport::of(check.report(cards)));
    }
    let old_cards = before
        .iter()
        .map(|(_, entry)| entry.clone())
        .collect::<Vec<_>>();
    let paired = before
        .iter()
        .map(|(proposed, entry)| (ps_string(prop(entry, "address")), proposed.clone()))
        .collect::<Vec<_>>();
    let mut old_report = check.report(&old_cards);
    // A `before` entry is this Card's own old version even when the proposed Card
    // moves to another address: pair the old diagnostics by the bundle's pairing,
    // so a pure move does not make unchanged faults new (design 6.3, R0149).
    for diagnostic in &mut old_report {
        if let Some((_, proposed)) = paired
            .iter()
            .find(|(old, _)| ps_eq(old, &diagnostic.address))
            && !ps_eq(&diagnostic.address, proposed)
        {
            diagnostic.address = proposed.clone();
        }
    }
    let proposed_report = check.report(cards);
    let applicability = before
        .iter()
        .filter_map(|(address, entry)| {
            let proposed = cards
                .iter()
                .find(|card| ps_eq(&ps_string(prop(card, "address")), address))?;
            Some((
                address.clone(),
                (Applicability::of(entry), Applicability::of(proposed)),
            ))
        })
        .collect::<HashMap<_, _>>();
    Ok(ratchet(&old_report, proposed_report, |diagnostic| {
        applicability
            .get(&diagnostic.address)
            .is_some_and(|(before, proposed)| before.comparable(proposed, &diagnostic.rule))
    }))
}

/// The old authored version each entry declares under `before`, paired with the
/// address of the Card it edits. A `before` that is absent or null means a new
/// Card, which has no legacy allowance.
fn before_entries(cards: &[Value]) -> Result<Vec<(String, Value)>> {
    let mut entries = Vec::new();
    for card in cards {
        let Some(before) = card.get("before") else {
            continue;
        };
        if before.is_null() {
            continue;
        }
        let mut entry = before
            .as_object()
            .cloned()
            .with_context(|| "the bundle's `before` must be an entry object")?;
        let address = ps_string(prop(card, "address"));
        entry
            .entry("address".to_string())
            .or_insert_with(|| json!(address.clone()));
        entries.push((address, Value::Object(entry)));
    }
    Ok(entries)
}

fn text_of(card: &Value, name: &str) -> String {
    text(prop(card, name))
}

/// A Card as card-style-check.ps1 reads it from get_card: address, title, body, facet.
/// The stored Workspace travels with it: a live check decides each Card under its own
/// Workspace's policy, and no flag may reclassify it (design 8.1, R0186). A Term Card's type,
/// name, computed role and list travel too, so the T rules read the same facts as the gate
/// (S09, #152).
fn card_entry(card: &Value) -> Value {
    let mut entry = json!({
        "address": card.get("address").cloned().unwrap_or(Value::Null),
        "title": card.get("title").cloned().unwrap_or(Value::Null),
        "body": card.get("body").cloned().unwrap_or(Value::Null),
        "facet": card.get("facet").cloned().unwrap_or(Value::Null),
    });
    if let Some(workspace) = card.get("workspace").and_then(Value::as_str)
        && !workspace.is_empty()
    {
        entry["workspace"] = json!(workspace);
    }
    for name in ["type", "term", "term_role", "term_list", "verified_quotes"] {
        if card.get(name).is_some_and(|value| !value.is_null()) {
            entry[name] = card[name].clone();
        }
    }
    entry
}

fn card_at<'a>(cards: &'a [Value], address: &str) -> Option<&'a Value> {
    let wanted = utf16_form(address);
    cards
        .iter()
        .find(|card| ps_eq(&text(prop(card, "address")), &wanted))
}

/// Read a formal model's terminology from its notation Card, its one-hop lenders, then the
/// notation Cards directly named in the head's 引入 section. Each list follows authored order.
fn select_formal_notation(
    head: &str,
    mut lookup: impl FnMut(&str) -> Result<Option<Value>>,
) -> Result<Option<String>> {
    use crate::formal::{borrowed_notation_targets, direct_notation_import_targets};

    let body = |card: &Value| ps_string(prop(card, "body"));
    let is_notation = |card: &Value, body: &str| {
        ps_string(prop(card, "facet")).starts_with("符号")
            || ps_string(prop(card, "title")).trim_start().starts_with("符号")
            || body.contains("统一用语")
            || body.contains("术语表")
    };
    let has_terms = |body: &str| !crate::text::term_table(body).is_empty();

    if let Some(card) = lookup(&format!("{head}|a|a"))? {
        let local = body(&card);
        if is_notation(&card, &local) {
            if has_terms(&local) {
                return Ok(Some(local));
            }
            for address in borrowed_notation_targets(&local) {
                if let Some(card) = lookup(&address)? {
                    let borrowed = body(&card);
                    if has_terms(&borrowed) {
                        return Ok(Some(borrowed));
                    }
                }
            }
        }
    }
    if let Some(card) = lookup(head)? {
        for address in direct_notation_import_targets(&body(&card)) {
            if let Some(card) = lookup(address)? {
                let imported = body(&card);
                if is_notation(&card, &imported) && has_terms(&imported) {
                    return Ok(Some(imported));
                }
            }
        }
    }
    Ok(None)
}

/// The applicable term-table body. An explicit setting takes precedence over model defaults.
fn setting_body(
    zt: &mut Zt,
    cards: &[Value],
    default_setting: &str,
    formal_head: Option<&str>,
    explicit_setting: Option<&str>,
) -> Result<Option<String>> {
    setting_body_with_lookup(zt, |at| card_at(cards, at), default_setting, formal_head, explicit_setting)
}

fn setting_body_with_lookup<'a>(
    zt: &mut Zt,
    card_at: impl Fn(&str) -> Option<&'a Value>,
    default_setting: &str,
    formal_head: Option<&str>,
    explicit_setting: Option<&str>,
) -> Result<Option<String>> {
    setting_body_with_reader(card_at, default_setting, formal_head, explicit_setting, |address, required| {
        read_setting_card(zt, address, required)
    })
}

fn read_setting_card(zt: &mut Zt, address: &str, required: bool) -> Result<Option<Value>> {
    if required {
        Ok(zt.cards(&[address.to_owned()], "text")?.cards.into_iter().next())
    } else {
        zt.optional_card(address, "text")
    }
}

fn setting_body_with_reader<'a>(
    card_at: impl Fn(&str) -> Option<&'a Value>,
    default_setting: &str,
    formal_head: Option<&str>,
    explicit_setting: Option<&str>,
    mut read_card: impl FnMut(&str, bool) -> Result<Option<Value>>,
) -> Result<Option<String>> {
    let explicit_setting = explicit_setting.filter(|at| !at.is_empty());
    if explicit_setting.is_none()
        && let Some(head) = formal_head
        && let Some(notation) = select_formal_notation(head, |address| {
            if let Some(card) = card_at(address) {
                return Ok(Some(card.clone()));
            }
            read_card(address, false)
        })?
    {
        return Ok(Some(notation));
    }
    let setting = explicit_setting.unwrap_or(default_setting);
    if setting.is_empty() {
        return Ok(None);
    }
    if let Some(card) = card_at(setting) {
        return Ok(Some(ps_string(prop(card, "body"))));
    }
    let card = read_card(setting, true)?
        .with_context(|| format!("missing setting `{setting}`"))?;
    Ok(Some(ps_string(card.get("body"))))
}

/// What one live run checked under the archive contract, and what it knows it did
/// not cover. `missing` is empty only when the answer is the gate's own.
#[derive(Default)]
pub(crate) struct Checked {
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) missing: Vec<String>,
    pub(crate) reasons: Vec<String>,
}

/// The served check contract: the running service's published facts and the archive
/// revision they were read at (design 8.3). A client that cannot read them does not
/// guess.
pub(crate) struct Served {
    pub(crate) contract: crate::contract::Contract,
    pub(crate) revision: u64,
    pub(crate) identity: Value,
}

/// Command-lifetime cache of read-only facts keyed on `(archive_identity, archive_revision)`.
/// Scoped classification, register parts, and Term lists can be reused before any global title read.
#[derive(Default)]
pub struct ArchiveCheckCache {
    identity: Value,
    revision: u64,
    valid: bool,
    has_full_titles: bool,
    title_context: TitleContext,
    literature: HashSet<String>,
    anchors: HashMap<String, usize>,
    scoped_trees: HashMap<String, (bool, usize)>,
    register_parts: Option<HashSet<String>>,
    terms_by_list: HashMap<String, (Vec<String>, Vec<(String, String)>)>,
}

impl ArchiveCheckCache {
    pub fn invalidate(&mut self) {
        *self = Self::default();
    }

    fn matches(&mut self, identity: &Value, revision: u64) -> bool {
        if self.valid && !identity.is_null() && self.identity == *identity && self.revision == revision {
            return true;
        }
        self.invalidate();
        false
    }
}

/// Read the running service's contract from the one verified empty `get_cards` view,
/// and refuse an answer whose rules or limits this binary does not share (R0206).
pub(crate) fn served(zt: &mut Zt) -> Result<Served> {
    let view = zt.call("get_cards", json!({ "addresses": [], "view": "text" }))?;
    if view["complete"] != true {
        bail!("incomplete check contract: the empty archive view was not complete");
    }
    if view["cards"].as_array().is_none_or(|cards| !cards.is_empty()) {
        bail!("incomplete check contract: the empty archive view returned Cards");
    }
    let Some(published) = view.get("check_contract").filter(|value| value.is_object()) else {
        bail!(
            "incomplete check contract: the running service publishes none; deploy the zt build that matches zt-check"
        );
    };
    let contract = crate::contract::Contract::read(published)
        .map_err(|error| anyhow::anyhow!("incomplete check contract: {error}"))?;
    let gaps = contract.version_gaps();
    if !gaps.is_empty() {
        bail!("stale check contract: {}", gaps.join("; "));
    }
    // A stdio proxy and the daemon it serves can be different builds. The proxy's
    // own declaration is compared with the served contract, so neither stands in
    // for the other (R0198).
    let initialized = zt.initialization();
    for (name, served) in [
        ("rule_version", &contract.rule_version),
        ("diagnostic_schema", &contract.diagnostic_schema),
        ("applicability_version", &contract.applicability_version),
    ] {
        match initialized["check_contract"].get(name).and_then(Value::as_str) {
            Some(declared) if ps_eq(declared, served) => {}
            Some(declared) => bail!(
                "stale check contract: the zt mcp proxy declares {name} {declared}, the running service's read reply says {served}"
            ),
            None => bail!(
                "incomplete check contract: the zt mcp proxy declares no {name}; update the zt on PATH"
            ),
        }
    }
    let revision = view["archive_revision"]
        .as_u64()
        .context("incomplete check contract: the archive view names no revision")?;
    let identity = view.get("archive_identity").cloned().unwrap_or(Value::Null);
    Ok(Served {
        contract,
        revision,
        identity,
    })
}

/// A live check may not reclassify a stored Card: the flag must agree with every
/// Card's own Workspace, or the answer would claim a permission the owner never gave
/// (design 8.1, R0186).
fn workspace_gaps(cards: &[Value], flag: &str) -> Vec<String> {
    if flag.is_empty() {
        return Vec::new();
    }
    cards
        .iter()
        .filter_map(|card| {
            let address = ps_string(prop(card, "address"));
            let workspace = ps_string(prop(card, "workspace"));
            (!workspace.is_empty() && !ps_eq(&workspace, flag)).then(|| {
                format!("`{address}` is a {workspace} Card; --workspace {flag} cannot reclassify a stored Card")
            })
        })
        .collect()
}

/// The limits a run uses must be the limits the contract publishes, or its answer is
/// not the gate's (design 8.1 and 8.3).
fn limit_gaps(contract: &crate::contract::Contract, options: &Options) -> Vec<String> {
    contract.limit_gaps(&options.limits)
}

/// `--model`: every Card of the complete model context, with its setting's
/// term table and level. An external setting uses a required lean read.
fn check_model(
    zt: &mut Zt,
    at: &str,
    options: &Options,
    served: &Served,
) -> Result<Checked> {
    let structure = zt.call("get_model", json!({ "at": at }))?;
    let checked = check_model_snapshot(&structure, at, options, served, |address, required| {
        read_setting_card(zt, address, required)
    })?;
    if zt.cards(&[], "text")?.archive_revision != served.revision {
        bail!("incomplete checker inputs: changing read view");
    }
    Ok(checked)
}

fn check_model_snapshot(
    structure: &Value,
    at: &str,
    options: &Options,
    served: &Served,
    read_card: impl FnMut(&str, bool) -> Result<Option<Value>>,
) -> Result<Checked> {
    let head = structure["head"]["address"]
        .as_str()
        .with_context(|| format!("`{at}` belongs to no model"))?;
    let mut head_entry = card_entry(&structure["head"]);
    head_entry["type"] = json!("model");
    head_entry["category"] = json!("model");
    let has_owned_parts = structure["build"]["order"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| !ps_eq(&ps_string(item.get("line")), "shared")));
    if has_owned_parts {
        head_entry["has_parts"] = json!(true);
    }
    let mut cards = vec![head_entry];
    for part in structure["parts"].as_array().into_iter().flatten() {
        cards.push(card_entry(part));
    }
    let math_form = structure.get("form").filter(|v| !v.is_null()).cloned();
    let setting = ps_string(structure["build"].get("setting"));
    let level = if options.level.is_empty() {
        ps_string(structure.get("level"))
    } else {
        options.level.clone()
    };
    // A shared part follows the term table of its home model, not this one.
    let shared = structure["build"]["order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| ps_eq(&ps_string(item.get("line")), "shared"))
        .map(|item| ps_string(item.get("address")))
        .collect::<Vec<_>>();
    // Propagate the owning model's math_form onto its own parts so FM1–FM6 never fire on math units.
    if let Some(form) = &math_form {
        for card in &mut cards {
            let addr = ps_string(prop(card, "address"));
            if !ps_in(&addr, &shared) && card.get("form").is_none_or(Value::is_null) {
                card["form"] = form.clone();
            }
        }
    }
    let is_formal_model = ps_eq(&level, "formal") && math_form.is_none();
    // Resolve R6 terms BEFORE `--skip-shared` drops borrowed notation cards from `cards`.
    let body = setting_body_with_reader(
        |at| card_at(&cards, at),
        &setting,
        is_formal_model.then_some(head),
        options.setting.as_deref(),
        read_card,
    )?;
    if options.skip_shared {
        cards.retain(|card| !ps_in(&ps_string(prop(card, "address")), &shared));
    }
    let check = Check::new(options.limits.clone(), options.require_explain, &level)
        .with_terms(body.as_deref())
        .with_shared(shared)
        .with_policies(served.contract.policy.clone());
    let mut checked = Checked {
        diagnostics: check.report(&cards),
        ..Checked::default()
    };
    checked.reasons = workspace_gaps(&cards, options.workspace.as_deref().unwrap_or_default());
    if !checked.reasons.is_empty() {
        checked.missing.push("workspace".to_string());
    }
    Ok(checked)
}

pub(crate) fn skip_shared_snapshot(
    model: &Value,
    head: &str,
    served: &Served,
    read_card: impl FnMut(&str, bool) -> Result<Option<Value>>,
) -> Result<Value> {
    let options = Options { skip_shared: true, ..Options::default() };
    let report = CheckReport::of(check_model_snapshot(model, head, &options, served, read_card)?.diagnostics);
    // Match the Step 7a adapter's existing projection of the standalone fault lines.
    let mut faults = Vec::new();
    if report.blockers > 0 {
        for diagnostic in &report.diagnostics {
            let rule = diagnostic.rule.as_str();
            let line = diagnostic.line();
            if !line.contains("(advisory)") && ["R", "FM", "EM"].iter().any(|prefix| {
                rule.strip_prefix(*prefix)
                    .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            }) {
                faults.push(json!({"rule": rule, "card": diagnostic.address, "line": line}));
            }
        }
        if faults.is_empty() {
            faults.push(json!({"rule": "unknown", "line": report_lines(&report)[0]}));
        }
    }
    Ok(json!({"ok": report.blockers == 0, "faults": faults, "blockers": report.blockers}))
}

fn verify_fact_view(reply: &Value, revision: u64, identity: &Value, source: &str) -> Result<()> {
    if reply["archive_revision"].as_u64() != Some(revision) {
        bail!("incomplete checker inputs: missing or changing archive revision ({source})");
    }
    if &reply["archive_identity"] != identity {
        bail!("incomplete checker inputs: missing or changing archive identity ({source})");
    }
    Ok(())
}

/// The Idea Cards each Workspace's Register declares under `词条分册` and files as immediate
/// Side successors (§8.5, D188). The server validates both facts before setting `place: "ok"`.
fn declared_register_parts_checked(
    zt: &mut Zt,
    revision: u64,
    identity: &Value,
) -> Result<HashSet<String>> {
    let mut parts = HashSet::new();
    for workspace in ["agent", "human"] {
        let view = zt.call(
            "get_register",
            json!({ "workspace": workspace, "entry_offset": 0, "entry_limit": 1 }),
        )?;
        verify_fact_view(&view, revision, identity, "register")?;
        let present = match (view.get("register_missing"), view.get("present")) {
            (Some(missing), None) => missing.as_bool().map(|missing| !missing),
            (None, Some(present)) => present.as_bool(),
            _ => None,
        }
        .context("incomplete checker inputs: get_register lacks a valid presence flag")?;
        if !present {
            continue;
        }
        let declared = view["parts"]
            .as_array()
            .context("incomplete checker inputs: get_register lacks a parts array")?;
        parts.extend(
            declared.iter()
                .filter(|part| part["place"] == "ok")
                .filter_map(|part| part["address"].as_str().filter(|at| !at.is_empty()))
                .map(str::to_owned),
        );
    }
    Ok(parts)
}

/// The Term context one `--cards` run materializes (S09, #152): the exact rows of each checked
/// list, the head of each checked part, the head's category, and the name or wrong role of each
/// Term-link target. The gate gathers the same facts inside its write transaction.
#[derive(Default)]
struct TermContext {
    rows: HashMap<String, Vec<String>>,
    head: HashMap<String, String>,
    head_category: HashMap<String, String>,
    targets: HashMap<String, String>,
    invalid_targets: BTreeSet<String>,
}

/// One list read through `get_terms` (complete: rows, heads, parts and faults in one answer),
/// plus one batch read for a part's head and for the Term-link targets outside the checked set.
fn term_context_with_cache(
    zt: &mut Zt,
    cards: &[Value],
    revision: u64,
    identity: &Value,
    cached_terms: Option<&HashMap<String, (Vec<String>, Vec<(String, String)>)>>,
    fetched_terms: &mut HashMap<String, (Vec<String>, Vec<(String, String)>)>,
) -> Result<TermContext> {
    let mut context = TermContext::default();
    let mut by_address: HashMap<String, Value> = cards
        .iter()
        .filter_map(|card| {
            card["address"]
                .as_str()
                .map(|address| (address.to_string(), card.clone()))
        })
        .collect();
    let mut lists = BTreeSet::new();
    for card in cards {
        if ps_eq(&ps_string(card.get("type")), "term")
            && !ps_string(card.get("term")).is_empty()
            && let Some(list) = card["term_list"].as_str()
        {
            lists.insert(list.to_string());
        }
    }
    for list in &lists {
        let (rows, part_heads) = if let Some(entry) = cached_terms.as_ref().and_then(|m| m.get(list)) {
            entry.clone()
        } else if let Some(entry) = fetched_terms.get(list) {
            entry.clone()
        } else {
            let terms = zt.call("get_terms", json!({ "at": list }))?;
            verify_fact_view(&terms, revision, identity, "terms")?;
            let rows = terms["rows"]
                .as_array()
                .context("incomplete checker inputs: get_terms lacks a rows array")?
                .iter()
                .filter_map(|row| row["term"].as_str().map(str::to_string))
                .collect::<Vec<_>>();
            let part_heads = terms["parts"]
                .as_array()
                .context("incomplete checker inputs: get_terms lacks a parts array")?
                .iter()
                .filter_map(|part| Some((part["address"].as_str()?.to_string(), part["head"].as_str()?.to_string())))
                .collect::<Vec<_>>();
            fetched_terms.insert(list.clone(), (rows.clone(), part_heads.clone()));
            (rows, part_heads)
        };
        context.rows.insert(list.clone(), rows);
        for (address, head) in part_heads {
            context.head.insert(address, head);
        }
    }
    // A part's head category is the head Card's authored `类别：` line. Read the heads that this
    // run did not select in one batch.
    let heads = context
        .head
        .values()
        .cloned()
        .collect::<BTreeSet<String>>();
    let missing_heads = heads
        .iter()
        .filter(|head| !by_address.contains_key(*head))
        .cloned()
        .collect::<Vec<_>>();
    if !missing_heads.is_empty() {
        let read = zt.cards(&missing_heads, "text")?;
        if read.archive_revision != revision {
            bail!("incomplete Term context: changing read view");
        }
        for card in &read.cards {
            if let Some(address) = card["address"].as_str() {
                by_address.insert(address.to_string(), card.clone());
            }
        }
    }
    for head in &heads {
        if let Some(card) = by_address.get(head) {
            let body = ps_string(card.get("body"));
            if let Some(line) = crate::term::parse_template(&body).line("类别") {
                context.head_category.insert(head.clone(), line.value.clone());
            }
        }
    }
    // A Term use's target: its exact name when it is a head, its address when it is not. A
    // missing legacy target is no head either; it is reported, never silently read as one. The
    // target facts belong to a Term use on any Card, not only a Term Card (T7).
    let mut missing_targets = BTreeSet::new();
    for card in cards {
        for occurrence in crate::text::link_occurrences(&ps_string(card.get("body"))) {
            if occurrence.form != crate::text::LinkForm::Term {
                continue;
            }
            let target = occurrence.target.to_string();
            if context.targets.contains_key(&target) || context.invalid_targets.contains(&target) {
                continue;
            }
            match by_address.get(&target) {
                Some(known) => {
                    if ps_eq(&ps_string(known.get("term_role")), "card") {
                        if let Some(name) = known["term"].as_str() {
                            context.targets.insert(target, name.to_string());
                        }
                    } else {
                        context.invalid_targets.insert(target);
                    }
                }
                None => {
                    missing_targets.insert(target);
                    context.invalid_targets.insert(occurrence.target.to_string());
                }
            }
        }
    }
    if !missing_targets.is_empty() {
        let view = zt.call(
            "get_cards",
            json!({ "addresses": missing_targets.iter().cloned().collect::<Vec<_>>(), "view": "text" }),
        )?;
        if view["archive_revision"].as_u64() != Some(revision) {
            bail!("incomplete Term context: changing read view");
        }
        for card in view["cards"].as_array().into_iter().flatten() {
            let Some(address) = card["address"].as_str() else {
                continue;
            };
            if ps_eq(&ps_string(card.get("term_role")), "card")
                && let Some(name) = card["term"].as_str()
            {
                context.targets.insert(address.to_string(), name.to_string());
                context.invalid_targets.remove(address);
            }
        }
    }
    Ok(context)
}

/// Put the Term facts one checked Card carries onto its entry: its exact type and name, the
/// computed role and list, the list's rows, a part's head and head category, and the Term-link
/// targets T7 reads. The target facts are attached for a Term use on any Card; the identity facts
/// only for a Term Card (S09, #152).
fn term_entry_fields(
    item: &mut Map<String, Value>,
    card: &Value,
    address: &str,
    body: &str,
    context: &TermContext,
) {
    if ps_eq(&ps_string(card.get("type")), "term") {
        for name in ["type", "term", "term_role", "verified_quotes"] {
            if card.get(name).is_some_and(|value| !value.is_null()) {
                item.insert(name.to_string(), card[name].clone());
            }
        }
        if let Some(list) = card["term_list"].as_str() {
            item.insert("term_list".into(), json!(list));
            if let Some(rows) = context.rows.get(list) {
                item.insert("term_rows".into(), json!(rows));
            }
        }
        if let Some(head) = context.head.get(address) {
            item.insert("term_head".into(), json!(head));
            if let Some(category) = context.head_category.get(head) {
                item.insert("term_head_category".into(), json!(category));
            }
        }
    }
    let mut targets = Map::new();
    let mut invalid = BTreeSet::new();
    for occurrence in crate::text::link_occurrences(body) {
        if occurrence.form != crate::text::LinkForm::Term {
            continue;
        }
        if let Some(name) = context.targets.get(occurrence.target) {
            targets.insert(occurrence.target.to_string(), json!(name));
        } else if context.invalid_targets.contains(occurrence.target) {
            invalid.insert(occurrence.target.to_string());
        }
    }
    if !targets.is_empty() {
        item.insert("term_targets".into(), Value::Object(targets));
    }
    if !invalid.is_empty() {
        item.insert(
            "term_invalid_targets".into(),
            json!(invalid.into_iter().collect::<Vec<_>>()),
        );
    }
}

/// Only Book-shaped tree keys affect classification. Use the same filed membership and
/// address predicate as the global title projection, without building a title context.
fn scoped_classification(
    zt: &mut Zt,
    cards: &[Value],
    served: &Served,
    cached_trees: Option<&HashMap<String, (bool, usize)>>,
    fetched_trees: &mut HashMap<String, (bool, usize)>,
) -> Result<Option<(HashSet<String>, HashMap<String, usize>)>> {
    let trees = cards.iter().filter_map(|card| card["tree"].as_str())
        .collect::<BTreeSet<_>>();
    let mut literature = HashSet::new();
    let mut anchors = HashMap::new();
    for tree in trees {
        let (is_literature, count) = if let Some(&facts) = cached_trees.and_then(|trees| trees.get(tree)) {
            facts
        } else {
            let Some(facts) = scoped_tree_facts(zt, cards, served, tree)? else {
                return Ok(None);
            };
            fetched_trees.insert(tree.to_owned(), facts);
            facts
        };
        if is_literature {
            literature.insert(tree.to_owned());
            anchors.insert(tree.to_owned(), count);
        }
    }
    Ok(Some((literature, anchors)))
}

fn scoped_tree_facts(
    zt: &mut Zt,
    cards: &[Value],
    served: &Served,
    tree: &str,
) -> Result<Option<(bool, usize)>> {
    if !BOOK_CARD.is_match(tree) {
        return Ok(Some((false, 0)));
    }
    let (reply, rows_key) = match crate::post_digest::bounded_read(zt, "get_tree", json!({"tree": tree}))? {
        Some(reply) => (reply, "cards"),
        // A large tree's summaries can hit the wire cap. Its title projection is leaner
        // and selects from the same filing coordinates.
        None => {
            let reply = zt.call("export_titles", json!({"tree": tree}))?;
            (reply, "titles")
        }
    };
    // get_tree and export_titles may omit identity. The identified Card read and the
    // closing identified fence bind these scoped reads to the command's archive.
    if reply["archive_revision"].as_u64() != Some(served.revision)
        || (!served.identity.is_null()
            && reply.get("archive_identity").is_some_and(|id| id != &served.identity))
    {
        bail!("incomplete checker classification: changing read view ({tree})");
    }
    let rows = reply[rows_key].as_array().context("incomplete scoped classification")?;
    if reply["complete"] != true
        || (rows_key == "cards" && reply["tree"] != tree)
        || (rows_key == "titles" && reply["count"].as_u64() != Some(rows.len() as u64))
    {
        return Ok(None);
    }
    let mut addresses = HashSet::new();
    for row in rows {
        if row["tree"] != tree {
            return Ok(None);
        }
        addresses.insert(row["address"].as_str().context("incomplete classification address")?);
    }
    if addresses.len() != rows.len()
        || cards.iter().filter(|card| card["tree"] == tree)
            .any(|card| !card["address"].as_str().is_some_and(|at| addresses.contains(at)))
    {
        return Ok(None);
    }
    let count = addresses.iter().filter(|at| BOOK_ANCHOR.is_match(at)).count();
    Ok(Some((true, count)))
}

fn can_skip_global_titles(
    cards: &[Value],
    literature: &HashSet<String>,
    anchors: &HashMap<String, usize>,
    register_parts: &HashSet<String>,
    book: &str,
    policies: &crate::policy::PolicySet,
) -> bool {
    use crate::policy::{Setting, Workspace};

    cards.iter().all(|card| {
        let category = crate::graph::category_with_parts(card, literature, anchors, register_parts);
        if category != "idea" {
            return true;
        }
        let tree = ps_string(card.get("tree"));
        if crate::core::is_literature_note(&json!({"category": category, "tree": tree, "book": book})) {
            return true;
        }
        let workspace = Workspace::parse(&ps_string(card.get("workspace"))).unwrap_or(Workspace::Agent);
        policies.policy(workspace).effective("I6") == Some(Setting::Off)
    })
}

/// `--cards`: self-check.ps1. Each Card as digest-audit.ps1 sees it: a Model
/// part or Model Card with its model (setting, level, and every Derivation
/// part with an explanation); an Idea Card, an anchor, an Event Card, or a
/// Finding Card with its layer rules; any other Card with the R rules only.
/// Returns every diagnostic, before the rule filter, under the archive policy.
fn check_cards(
    zt: &mut Zt,
    addresses: &[String],
    options: &Options,
    served: &Served,
    mut cache: Option<&mut ArchiveCheckCache>,
) -> Result<Checked> {
    let revision = served.revision;
    let identity = &served.identity;
    let book = options.book.as_deref().unwrap_or_default();
    let limits = &options.limits;
    let (batch, batch_identity) = zt.cards_with_identity(addresses, "text")?;
    if batch.archive_revision != revision
        || (!identity.is_null() && batch_identity.as_ref() != Some(identity))
    {
        if let Some(c) = cache.as_deref_mut() {
            c.invalidate();
        }
        bail!("incomplete checker inputs: changing read view");
    }
    let cache_hit = cache
        .as_deref_mut()
        .is_some_and(|c| c.matches(identity, revision));
    let has_full_titles = cache_hit && cache.as_deref().is_some_and(|c| c.has_full_titles);
    // Classify register parts before deciding whether any Card can reach I6.
    let register_parts = if cache_hit
        && let Some(parts) = cache.as_deref().and_then(|c| c.register_parts.as_ref())
    {
        parts.clone()
    } else {
        declared_register_parts_checked(zt, revision, identity)?
    };
    let mut fetched_trees = HashMap::new();
    let scoped = if has_full_titles {
        None
    } else {
        scoped_classification(
            zt,
            &batch.cards,
            served,
            cache.as_deref().map(|c| &c.scoped_trees),
            &mut fetched_trees,
        )?
    };
    let mut loaded_global_titles = false;
    let (context, literature, anchors) = if has_full_titles {
        let c = cache.as_deref().expect("full-title cache hit");
        (c.title_context.clone(), c.literature.clone(), c.anchors.clone())
    } else if let Some((literature, anchors)) = scoped
        && can_skip_global_titles(
            &batch.cards, &literature, &anchors, &register_parts, book, &served.contract.policy,
        )
    {
        (TitleContext::default(), literature, anchors)
    } else {
        let catalogue = zt.call("export_titles", json!({}))?;
        let titles = catalogue["titles"]
            .as_array()
            .context("incomplete checker classification catalogue")?;
        if catalogue["complete"] != true
            || catalogue["count"].as_u64() != Some(titles.len() as u64)
            || catalogue["archive_revision"].as_u64() != Some(batch.archive_revision)
            || (!identity.is_null()
                && catalogue
                    .get("archive_identity")
                    .filter(|v| !v.is_null())
                    .is_some_and(|id| id != identity))
        {
            bail!("incomplete checker classification: changing or partial title view");
        }
        // The same complete title projection is I6's Workspace context: one bulk read.
        let context = TitleContext::from_titles(titles);
        let literature: HashSet<String> = titles
            .iter()
            .filter_map(|card| card["tree"].as_str())
            .filter(|tree| BOOK_CARD.is_match(tree))
            .map(str::to_string)
            .collect();
        let mut anchors: HashMap<String, usize> = HashMap::new();
        for title in titles {
            let address = title["address"]
                .as_str()
                .context("incomplete checker classification address")?;
            if BOOK_ANCHOR.is_match(address) {
                *anchors
                    .entry(
                        title["tree"]
                            .as_str()
                            .context("incomplete checker classification tree")?
                            .to_string(),
                    )
                    .or_default() += 1;
            }
        }
        loaded_global_titles = true;
        (context, literature, anchors)
    };
    let mut cards = batch.cards;
    // The Term context (S09, #152): each distinct list's rows, the head of every checked part,
    // the head's category, and the exact name or wrong role of every Term-link target.
    let mut fetched_terms = HashMap::new();
    let term = {
        let cached_terms = if cache_hit {
            cache.as_deref().map(|c| &c.terms_by_list)
        } else {
            None
        };
        term_context_with_cache(zt, &cards, revision, identity, cached_terms, &mut fetched_terms)?
    };
    let mut owners: HashMap<String, Option<String>> = HashMap::new();
    let mut models: HashMap<String, Value> = HashMap::new();
    for card in &mut cards {
        if card["type"] == "model" {
            let at = ps_string(card.get("address"));
            if !owners.contains_key(&at) {
                let model = zt.call("get_model", json!({"at":at}))?;
                let head = model["head"]["address"].as_str().map(str::to_string);
                owners.insert(at.clone(), head.clone());
                if let Some(head) = head {
                    owners.insert(head.clone(), Some(head.clone()));
                    // A shared part may have a different primary owner. Only
                    // filed parts are known to have this model as their home.
                    for part in model["parts"].as_array().into_iter().flatten() {
                        if part["filed"] == true {
                            owners.insert(ps_string(part.get("address")), Some(head.clone()));
                        }
                    }
                    models.insert(head, model);
                }
            }
            if let Some(Some(head)) = owners.get(&at) {
                let model = &models[head];
                let has_owned_parts = model["build"]["order"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| !ps_eq(&ps_string(item.get("line")), "shared")));
                card["model"] = json!({
                    "head": {"address": head},
                    "level": model["level"],
                    "form": model["form"],
                    "has_owned_parts": has_owned_parts,
                    "build": {"setting": model["build"]["setting"]}
                });
            }
        }
    }
    let mut by_model: Vec<(String, Vec<Value>)> = Vec::new();
    let mut plain = Vec::new();
    for card in &cards {
        let address = ps_string(card.get("address"));
        let tree = ps_string(card.get("tree"));
        let title = ps_string(card.get("title"));
        let body = ps_string(card.get("body"));
        // Valid Topic tree ids are numeric; Literature Citation keys start with a letter.
        let in_book = card["workspace"] == "agent" && BOOK_CARD.is_match(&tree);
        let category = crate::graph::category_with_parts(card, &literature, &anchors, &register_parts);
        let category = category.as_str();
        let head = card["model"]["head"]["address"]
            .as_str()
            .map(str::to_string);
        if matches!(category, "part" | "model")
            && let Some(head) = head
        {
            match by_model
                .iter_mut()
                .find(|(known, _)| key(known) == key(&head))
            {
                Some((_, members)) => members.push(card.clone()),
                None => by_model.push((head, vec![card.clone()])),
            }
            continue;
        }
        let mut item = Map::new();
        item.insert("address".into(), json!(address));
        item.insert("title".into(), json!(title));
        item.insert("body".into(), json!(body));
        item.insert("facet".into(), Value::Null);
        if matches!(category, "idea" | "anchor" | "event" | "finding" | "restatement-entry") {
            let parent = ps_string(card.get("parent_address"));
            let links = card["links"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|link| !link.is_empty())
                .collect::<Vec<_>>();
            let kinds = card["kinds"]
                .as_object()
                .map(|kinds| kinds.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            item.insert("category".into(), json!(category));
            item.insert("tree".into(), json!(tree));
            // I6 compares only inside one Workspace, so the entry says which one it is.
            item.insert("workspace".into(), card["workspace"].clone());
            item.insert("parent".into(), json!(parent));
            item.insert("links".into(), json!(links));
            item.insert("kinds".into(), json!(kinds));
            // The relationship evidence of I7: the kind word of every kinded Link.
            item.insert("relations".into(), card["kinds"].clone());
            let key = if !book.is_empty() {
                book.to_string()
            } else if in_book {
                tree.clone()
            } else {
                String::new()
            };
            if !key.is_empty() {
                item.insert("book".into(), json!(key));
            }
        }
        // A Term use on any Card brings its target facts (T7); a Term Card also brings its
        // identity, list rows and head.
        term_entry_fields(&mut item, card, &address, &body, &term);
        plain.push(Value::Object(item));
    }
    let mut diagnostics = Vec::new();
    // Model parts and Model Cards: per model, with its setting (term table) and
    // level, as card-style-check.ps1 -Addresses reads them from the first Card.
    for (head, members) in &by_model {
        let model = &members[0]["model"];
        let setting = ps_string(model["build"].get("setting"));
        let level = ps_string(model.get("level"));
        let math_form = model.get("form").filter(|v| !v.is_null()).cloned();
        let model_has_parts = model["has_owned_parts"].as_bool().unwrap_or(false);
        let mut checked = members.iter().map(card_entry).collect::<Vec<_>>();
        for entry in &mut checked {
            if let Some(form) = &math_form
                && entry.get("form").is_none_or(Value::is_null)
            {
                entry["form"] = form.clone();
            }
            if model_has_parts && ps_string(prop(entry, "facet")).is_empty() {
                entry["has_parts"] = json!(true);
            }
        }
        let is_formal_model = ps_eq(&level, "formal") && math_form.is_none();
        let body = setting_body(
            zt,
            &checked,
            &setting,
            is_formal_model.then_some(head.as_str()),
            None,
        )?;
        let check = Check::new(limits.clone(), true, &level)
            .with_terms(body.as_deref())
            .with_policies(served.contract.policy.clone());
        diagnostics.extend(check.report(&checked));
    }
    if !plain.is_empty() {
        diagnostics.extend(
            Check::new(limits.clone(), false, "")
                .with_context(context.clone())
                .with_policies(served.contract.policy.clone())
                .report(&plain),
        );
    }
    let (end, end_identity) = zt.cards_with_identity(&[], "text")?;
    if end.archive_revision != revision
        || (!identity.is_null() && end_identity.as_ref() != Some(identity))
    {
        if let Some(c) = cache.as_deref_mut() {
            c.invalidate();
        }
        bail!("incomplete checker inputs: changing read view");
    }
    if let Some(c) = cache.as_deref_mut()
        && !identity.is_null()
    {
        if !cache_hit {
            c.identity = identity.clone();
            c.revision = revision;
            c.valid = true;
        }
        if loaded_global_titles {
            c.has_full_titles = true;
            c.title_context = context;
            c.literature = literature;
            c.anchors = anchors;
        }
        c.register_parts = Some(register_parts);
        c.scoped_trees.extend(fetched_trees);
        c.terms_by_list.extend(fetched_terms);
    }
    let mut checked = Checked {
        diagnostics,
        ..Checked::default()
    };
    checked.reasons = workspace_gaps(&cards, options.workspace.as_deref().unwrap_or_default());
    if !checked.reasons.is_empty() {
        checked.missing.push("workspace".to_string());
    }
    Ok(checked)
}

// --- the command ------------------------------------------------------------------------------

#[derive(Debug, Default)]
struct Options {
    json: Option<String>,
    draft: Option<String>,
    model: Option<String>,
    addresses: Option<String>,
    cards: Option<String>,
    log: Option<String>,
    book: Option<String>,
    rules: Option<String>,
    setting: Option<String>,
    level: String,
    /// The Workspace a draft belongs to, or the live override a stored Card must
    /// already agree with (design 8.1, R0183 and R0186).
    workspace: Option<String>,
    /// Where to write the structured check status (design 8.1, R0185).
    report: Option<String>,
    require_explain: bool,
    skip_shared: bool,
    limits: Limits,
    /// Post-digest audit modes (Waves 1–2):
    stage: Option<crate::post_digest::stage::Stage>,
    premises: bool,
    settings: bool,
    symbols: bool,
    network: bool,
    charts: bool,
    charts_json: Option<String>,
    draft_diff: Option<(String, String)>,
    chapters: Option<String>,
    tree: Option<String>,
    snapshot: Option<String>,
    post_triage_all: bool,
    skip_concept: bool,
    heads: Option<Vec<String>>,
    format_json: bool,
}

impl Options {
    fn parse_level(level: &str) -> Result<String> {
        if !ps_in(level, &["", "concept", "formal", "empirical"]) {
            bail!("--level is concept, formal or empirical, not `{level}`");
        }
        Ok(level.to_lowercase())
    }

    fn parse(args: &[String]) -> Result<Self> {
        let mut options = Options::default();
        let mut limit_flag_set = false;
        let mut format_json = None;
        let mut index = 0;
        while index < args.len() {
            let flag = args[index].as_str();
            let mut value = || -> Result<String> {
                index += 1;
                args.get(index)
                    .cloned()
                    .with_context(|| format!("{flag} needs a value\n{USAGE}"))
            };
            let number = |text: String| -> Result<i64> {
                text.trim()
                    .parse::<i64>()
                    .with_context(|| format!("{flag} needs a whole number, not `{text}`"))
            };
            match flag {
                "--json" => options.json = Some(value()?),
                "--draft" => options.draft = Some(value()?),
                "--model" => options.model = Some(value()?),
                "--addresses" => options.addresses = Some(value()?),
                "--cards" => options.cards = Some(value()?),
                "--log" => options.log = Some(value()?),
                "--book" => options.book = Some(value()?),
                "--rules" => options.rules = Some(value()?),
                "--setting" => options.setting = Some(value()?),
                "--report" => options.report = Some(value()?),
                "--stage" => {
                    let s = value()?;
                    options.stage = Some(crate::post_digest::stage::Stage::parse(&s)?);
                }
                "--premises" => options.premises = true,
                "--settings" => options.settings = true,
                "--symbols" => options.symbols = true,
                "--network" => options.network = true,
                "--charts" => options.charts = true,
                "--charts-json" => options.charts_json = Some(value()?),
                "--draft-diff" => {
                    let orig = value()?;
                    let draft = value()?;
                    options.draft_diff = Some((orig, draft));
                }
                "--chapters" => options.chapters = Some(value()?),
                "--tree" => options.tree = Some(value()?),
                "--snapshot" => options.snapshot = Some(value()?),
                "--post-triage-all" => options.post_triage_all = true,
                "--skip-concept" => options.skip_concept = true,
                "--heads" => {
                    let list = value()?;
                    let heads = list.split(',').map(str::trim).map(str::to_owned).collect::<Vec<_>>();
                    if heads.iter().any(String::is_empty) {
                        bail!("--heads needs comma-separated non-empty Model Card addresses");
                    }
                    options.heads = Some(heads);
                }
                "--format" => {
                    let fmt = value()?.to_lowercase();
                    format_json = Some(match fmt.as_str() {
                        "text" => false,
                        "json" => true,
                        other => bail!("--format is text or json, not `{other}`"),
                    });
                }
                "--workspace" => {
                    let workspace = value()?.to_lowercase();
                    if !ps_in(&workspace, &["human", "agent"]) {
                        bail!("--workspace is human or agent, not `{workspace}`");
                    }
                    options.workspace = Some(workspace);
                }
                "--level" => options.level = Self::parse_level(&value()?)?,
                "--require-explain" => options.require_explain = true,
                "--skip-shared" => options.skip_shared = true,
                "--max-sentences" => {
                    limit_flag_set = true;
                    options.limits.max_sentences = number(value()?)?;
                }
                "--max-chars" => {
                    limit_flag_set = true;
                    options.limits.max_chars = number(value()?)?;
                }
                "--max-steps" => {
                    limit_flag_set = true;
                    options.limits.max_steps = number(value()?)?;
                }
                "--max-explain-sentences" => {
                    limit_flag_set = true;
                    options.limits.max_explain_sentences = number(value()?)?;
                }
                "--max-explain-chars" => {
                    limit_flag_set = true;
                    options.limits.max_explain_chars = number(value()?)?;
                }
                "--min-idea-chars" => {
                    limit_flag_set = true;
                    options.limits.min_idea_chars = number(value()?)?;
                }
                "--max-idea-chars" => {
                    limit_flag_set = true;
                    options.limits.max_idea_chars = number(value()?)?;
                }
                "--min-reason" => {
                    limit_flag_set = true;
                    options.limits.min_reason = number(value()?)?;
                }
                "-h" | "--help" => bail!("{USAGE}"),
                other => bail!("unknown option `{other}`\n{USAGE}"),
            }
            index += 1;
        }
        let modes = [
            options.json.is_some(),
            options.draft.is_some(),
            options.model.is_some(),
            options.addresses.is_some(),
            options.cards.is_some() || options.log.is_some(),
            options.draft_diff.is_some(),
            options.tree.is_some(),
            options.charts_json.is_some(),
        ]
        .into_iter()
        .filter(|on| *on)
        .count();
        if modes != 1 {
            bail!("name one input: --json, --draft, --model, --addresses, --cards/--log, --draft-diff, --tree, or --charts-json\n{USAGE}");
        }
        let model_audits = [
            options.stage.is_some(),
            options.premises,
            options.settings,
            options.network,
            options.charts,
        ]
        .into_iter()
        .filter(|on| *on)
        .count();
        if model_audits > 1 {
            bail!("pick at most one model audit: --stage, --premises, --settings, --network, or --charts");
        }
        if model_audits == 1 && options.model.is_none() {
            bail!("--stage, --premises, --settings, --network, and --charts apply to --model only");
        }
        if options.post_triage_all {
            if options.tree.as_deref().or(options.model.as_deref()).is_none_or(|at| at.trim().is_empty()) {
                bail!("--post-triage-all requires --tree <key> or --model <head>");
            }
            if model_audits > 0 || options.skip_shared || options.snapshot.is_some() {
                bail!("--post-triage-all cannot be combined with a separate audit, --skip-shared, or --snapshot");
            }
            if format_json == Some(false) {
                bail!("--post-triage-all uses --format json");
            }
        }
        if (options.skip_concept || options.heads.is_some()) && !(options.post_triage_all && options.tree.is_some()) {
            bail!("--skip-concept and --heads apply to --post-triage-all --tree only");
        }
        options.format_json = format_json.unwrap_or(options.post_triage_all);
        if options.symbols && !options.settings {
            bail!("--symbols applies to --model <head> --settings only");
        }
        if options.chapters.is_some() && options.draft_diff.is_none() {
            bail!("--chapters applies to --draft-diff only");
        }
        if options.snapshot.is_some() && options.tree.is_none() {
            bail!("--snapshot applies to --tree only");
        }
        let cards_mode = options.cards.is_some() || options.log.is_some();
        if cards_mode
            && (options.setting.is_some()
                || !options.level.is_empty()
                || options.require_explain
                || options.skip_shared)
        {
            bail!(
                "--cards takes each model's own setting and level; --setting, --level, --require-explain, and --skip-shared do not apply"
            );
        }
        if !cards_mode && (options.book.is_some() || options.rules.is_some()) {
            bail!("--book and --rules apply to --cards only");
        }
        if options.skip_shared && options.model.is_none() {
            bail!("--skip-shared applies to --model only");
        }
        if options.skip_shared && model_audits > 0 {
            bail!("--skip-shared applies to plain --model Card checks only, not post-digest audits");
        }
        if options.format_json && !options.has_post_digest_mode() {
            bail!("--format json applies to post-digest audit modes only (--stage, --premises, --settings, --network, --charts, --charts-json, --draft-diff, --tree, --post-triage-all)");
        }
        if options.workspace.is_some() && options.has_post_digest_mode() {
            bail!("--workspace does not apply to post-digest audit modes");
        }
        if options.has_post_digest_mode()
            && (options.setting.is_some()
                || !options.level.is_empty()
                || options.require_explain
                || limit_flag_set)
        {
            bail!(
                "--setting, --level, --require-explain, and size-limit flags do not apply to post-digest audit modes"
            );
        }
        if let Some(report) = options.report.as_deref() {
            for input in options.input_file_paths() {
                if same_path_identity(Path::new(report), Path::new(input)) {
                    bail!("--report `{report}` cannot overwrite input file `{input}`");
                }
            }
        }
        Ok(options)
    }

    fn input_file_paths(&self) -> Vec<&str> {
        let mut paths = Vec::new();
        for p in [
            self.json.as_deref(),
            self.draft.as_deref(),
            self.log.as_deref(),
            self.charts_json.as_deref(),
            self.snapshot.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            paths.push(p);
        }
        if let Some((orig, draft)) = &self.draft_diff {
            paths.push(orig.as_str());
            paths.push(draft.as_str());
        }
        paths
    }

    fn has_post_digest_mode(&self) -> bool {
        self.post_triage_all
            || self.stage.is_some()
            || self.premises
            || self.settings
            || self.network
            || self.charts
            || self.charts_json.is_some()
            || self.draft_diff.is_some()
            || self.tree.is_some()
    }
}

/// `--addresses`: lean Card batches grouped by model, with the terminology and level of each group.
fn check_addresses(
    zt: &mut Zt,
    addresses: &[String],
    options: &Options,
    served: &Served,
) -> Result<Checked> {
    let revision = served.revision;
    let batch = zt.cards(addresses, "text")?;
    if batch.archive_revision != revision {
        bail!("incomplete checker inputs: changing read view");
    }
    let read = batch.cards;
    // Group Cards by owning model so a mixed batch uses each model's own terminology and math form.
    let explicit_setting = options.setting.as_deref();
    let explicit_level = options.level.as_str();
    let mut cards = read.iter().map(card_entry).collect::<Vec<_>>();
    let mut group_order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, (String, String, Option<String>, Vec<Value>)> = HashMap::new();
    let mut models_by_address: HashMap<String, Rc<Value>> = HashMap::new();
    for (raw, card) in read.iter().zip(cards.iter_mut()) {
        let addr = ps_string(raw.get("address"));
        let (group_key, setting, level, formal_head) = if raw["type"] == "model" {
            let address_key = key(&addr);
            let st = if let Some(model) = models_by_address.get(&address_key) {
                Rc::clone(model)
            } else {
                let model = Rc::new(zt.call("get_model", json!({"at": addr}))?);
                models_by_address.insert(address_key, Rc::clone(&model));
                if let Some(head) = model["head"]["address"].as_str().filter(|at| !at.is_empty()) {
                    models_by_address.entry(key(head)).or_insert_with(|| Rc::clone(&model));
                    for part in model["build"]["order"].as_array().into_iter().flatten() {
                        // A shared part can have a different primary model when queried directly.
                        if part["line"] != "shared"
                            && let Some(at) = part["address"].as_str().filter(|at| !at.is_empty())
                        {
                            models_by_address.entry(key(at)).or_insert_with(|| Rc::clone(&model));
                        }
                    }
                }
                model
            };
            let head_addr = ps_string(st["head"].get("address"));
            let cache_key = if head_addr.is_empty() { addr.clone() } else { head_addr.clone() };
            let setting = ps_string(st["build"].get("setting"));
            let level = if explicit_level.is_empty() {
                ps_string(st.get("level"))
            } else {
                explicit_level.to_string()
            };
            let math_form = st.get("form").filter(|v| !v.is_null()).cloned();
            if let Some(form) = &math_form
                && card.get("form").is_none_or(Value::is_null)
            {
                card["form"] = form.clone();
            }
            if ps_string(prop(card, "facet")).is_empty()
                && st["build"]["order"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| !ps_eq(&ps_string(item.get("line")), "shared")))
            {
                card["has_parts"] = json!(true);
            }
            let is_formal_model = ps_eq(&level, "formal") && math_form.is_none();
            (
                format!("model:{cache_key}"),
                setting,
                level,
                is_formal_model.then_some(cache_key),
            )
        } else {
            (
                "non-model".to_string(),
                String::new(),
                explicit_level.to_string(),
                None,
            )
        };
        if !groups.contains_key(&group_key) {
            group_order.push(group_key.clone());
            groups.insert(group_key.clone(), (setting, level, formal_head, Vec::new()));
        }
        groups.get_mut(&group_key).unwrap().3.push(card.clone());
    }
    // Match card_at's case-insensitive culture comparison and first-match behavior.
    let address_key = |at: &str| key(&culture(at));
    let mut card_index = HashMap::with_capacity(cards.len());
    for (index, card) in cards.iter().enumerate() {
        card_index.entry(address_key(&text(prop(card, "address")))).or_insert(index);
    }
    let lookup = |at: &str| card_index.get(&address_key(&utf16_form(at))).map(|&index| &cards[index]);
    let explicit_body = if !group_order.is_empty() && explicit_setting.is_some_and(|at| !at.is_empty()) {
        setting_body_with_lookup(zt, lookup, "", None, explicit_setting)?
    } else {
        None
    };
    let mut diagnostics = Vec::new();
    for group_key in group_order {
        let (setting, level, formal_head, group_cards) = groups.remove(&group_key).unwrap();
        let default_body = if explicit_body.is_none() {
            setting_body_with_lookup(zt, lookup, &setting, formal_head.as_deref(), None)?
        } else {
            None
        };
        let diags = Check::new(options.limits.clone(), options.require_explain, &level)
            .with_terms(explicit_body.as_deref().or(default_body.as_deref()))
            .with_policies(served.contract.policy.clone())
            .report(&group_cards);
        diagnostics.extend(diags);
    }
    if zt.cards(&[], "text")?.archive_revision != revision {
        bail!("incomplete checker inputs: changing read view");
    }
    let mut checked = Checked {
        diagnostics,
        ..Checked::default()
    };
    checked.reasons = workspace_gaps(&cards, options.workspace.as_deref().unwrap_or_default());
    if !checked.reasons.is_empty() {
        checked.missing.push("workspace".to_string());
    }
    Ok(checked)
}

/// The checker's own identity: a report that records the software version of a run
/// reads it here instead of guessing it from a path or a file date.
fn version() -> String {
    format!("zt-check {}", crate::VERSION)
}

/// The structured check status of one run (design 8.1, R0185): the verdict, the
/// check families the answer covers, the counts, and the contract it was computed
/// under. `--report <file>` writes it beside the ordinary fault lines, so a caller
/// reads what the lines cannot say.
#[derive(Clone, Debug)]
pub struct Status {
    /// `live`, `draft` (the entry format), or `draft_bundle` (the exact-write bundle).
    pub mode: &'static str,
    /// `pass`, `block`, or `incomplete`.
    pub verdict: &'static str,
    /// The check families or facts this answer did not cover.
    pub missing: Vec<String>,
    /// Why each missing family is missing.
    pub reasons: Vec<String>,
    /// The blocking diagnostics after the policy, which `faults: N` publishes.
    pub blocking: usize,
    /// The advisory diagnostics, printed with `(advisory)` and not counted.
    pub advisory: usize,
    /// The Workspace a draft belongs to, or the flag a live check had to agree with.
    pub workspace: String,
    /// `archive` (the running service's policy), `built_in` (the checker's defaults),
    /// or `unverified` when no contract could be read.
    pub policy_source: &'static str,
    /// The published check contract (design 8.3).
    pub contract: Value,
    /// The gate stage's own decision, when an archive answered.
    pub gate: Value,
    /// Every diagnostic under the structured contract.
    pub diagnostics: Vec<Value>,
}

impl Status {
    /// Whether the evaluation covered everything its mode promises.
    pub fn complete(&self) -> bool {
        self.missing.is_empty()
    }

    /// The process exit contract (design 8.1, R0188–R0191): 0 for a complete
    /// evaluation with no blocking fault, 1 for a complete evaluation with one, and
    /// 2 for an invalid, incomplete, stale, or infrastructure outcome.
    pub fn exit_code(&self) -> u8 {
        match self.verdict {
            "pass" => 0,
            "block" => 1,
            _ => 2,
        }
    }

    /// The `--report` document.
    pub fn to_json(&self) -> Value {
        json!({
            "mode": self.mode,
            "verdict": self.verdict,
            "complete": self.complete(),
            "missing": self.missing,
            "reasons": self.reasons,
            "blocking": self.blocking,
            "advisory": self.advisory,
            "workspace": self.workspace,
            "policy_source": self.policy_source,
            "contract": self.contract,
            "gate": self.gate,
            "diagnostics": self.diagnostics,
        })
    }
}

/// One run's display lines, typed diagnostics, and evaluation status.
pub struct Run {
    pub lines: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub status: Status,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RequiredEvaluation {
    Complete { blocking: usize, advisory: usize },
    Incomplete { missing: Vec<String>, reasons: Vec<String> },
    LocalDraft { blocking: usize, advisory: usize },
}

impl Run {
    /// Whether the requested checks were evaluated, with draft-local results identified separately.
    pub fn evaluate_required(&self) -> RequiredEvaluation {
        let status = &self.status;
        let complete = status.complete();
        let (blocking, advisory) = (status.blocking, status.advisory);
        if matches!(status.mode, "draft" | "draft_bundle")
            && (!complete || status.policy_source == crate::contract::POLICY_SOURCE_BUILT_IN)
        {
            RequiredEvaluation::LocalDraft { blocking, advisory }
        } else if complete {
            RequiredEvaluation::Complete { blocking, advisory }
        } else {
            RequiredEvaluation::Incomplete {
                missing: status.missing.clone(),
                reasons: status.reasons.clone(),
            }
        }
    }

    /// The process exit code this run answers (design 8.1, R0188–R0191).
    pub fn exit_code(&self) -> u8 {
        self.status.exit_code()
    }
}

fn verdict(missing: &[String], blocking: usize) -> &'static str {
    if !missing.is_empty() {
        "incomplete"
    } else if blocking > 0 {
        "block"
    } else {
        "pass"
    }
}

/// The fault lines, then the one count every mode publishes: the blocking
/// diagnostics after policy and ratchet (design 8.1, R0187).
fn report_lines(report: &CheckReport) -> Vec<String> {
    let mut lines = report.lines();
    lines.push(format!("faults: {}", report.blockers));
    lines
}

/// The gate's own decision for the archive's stage: under `advisory` a blocking
/// policy setting reports the line and refuses nothing.
fn gate_json(contract: &crate::contract::Contract) -> Value {
    let enforcing = contract.stage == "enforce";
    json!({
        "stage": contract.stage,
        "would_refuse": enforcing,
        "note": if enforcing {
            "the archive's gate stage is enforce: a blocking diagnostic refuses the write"
        } else {
            "the archive's gate stage is advisory: it reports these lines and refuses no write"
        },
    })
}

fn diagnostics_json(report: &CheckReport) -> Vec<Value> {
    report
        .diagnostics
        .iter()
        .map(Diagnostic::to_json)
        .collect()
}

const SETTINGS_FAULTS: &[&str] = &[
    "missing", "place", "outside", "inside", "stated", "notation", "uncovered", "unused",
    "first", "start", "misfiled", "order", "format", "repeat", "cite", "variant_change",
    "spec_in_chapter", "equation", "assumption", "roles",
];
const NETWORK_FAULTS: &[&str] = &["forward", "unanchored", "parts", "leads", "formal"];

/// Project the existing post-digest reports into the common diagnostic contract while keeping
/// their CLI output intact. Network text groups forward edges by the Cards that need to move.
fn post_digest_diagnostics(
    mode: &str,
    at: &str,
    lines: &[String],
    json_output: bool,
    blocking: usize,
) -> Result<Vec<Diagnostic>> {
    let diagnostic = |address: &str, fault: &str, key: String, message: String| Diagnostic {
        address: address.to_owned(),
        rule: mode.to_owned(),
        fault: fault.to_owned(),
        key,
        message,
        severity: Severity::Block,
        legacy: false,
        subcase: false,
        scope: Scope::Graph,
    };
    if blocking == 0 {
        return Ok(Vec::new());
    }
    if json_output {
        let report: Value = serde_json::from_str(&lines.join("\n"))
            .with_context(|| format!("invalid {mode} report"))?;
        let fields: &[&str] = match mode {
            "stage" => &["blocking"],
            "premises" => &["hits"],
            "settings" => SETTINGS_FAULTS,
            "network" => NETWORK_FAULTS,
            "charts" | "charts_json" => &["faults", "missing", "no_intuition"],
            "draft_diff" => &["count_mismatch", "findings"],
            "tree" => &["faults"],
            _ => &[],
        };
        let mut diagnostics = Vec::new();
        for &field in fields {
            let rows = match &report[field] {
                Value::Array(rows) => rows.as_slice(),
                value @ Value::String(_) => std::slice::from_ref(value),
                _ => continue,
            };
            for row in rows {
                let address = ["card", "address", "from"]
                    .iter()
                    .find_map(|&key| row[key].as_str())
                    .or(report["head"].as_str())
                    .or(report["key"].as_str())
                    .unwrap_or(at);
                let fault = row["rule"].as_str().or(row["kind"].as_str()).unwrap_or(field);
                let key = row["key"].as_str().map_or_else(|| row.to_string(), str::to_owned);
                let message = row.as_str().or(row["fix"].as_str()).or(row["text"].as_str())
                    .map_or_else(|| row.to_string(), str::to_owned);
                diagnostics.push(diagnostic(address, fault, key, message));
            }
        }
        return Ok(diagnostics);
    }

    let mut diagnostics: Vec<_> = lines.iter().enumerate().filter_map(|(i, line)| {
        let (prefix, detail) = line.split_once(": ").unwrap_or(("", line));
        let (address, fault, message) = match mode {
            "stage" if line.starts_with("[blocking] ") => (at, "blocking", line.as_str()),
            "premises" | "draft_diff" if i < blocking => (at, "finding", line.as_str()),
            "tree" if i >= lines.len().saturating_sub(blocking) => (at, "fault", line.as_str()),
            "settings" if SETTINGS_FAULTS.contains(&prefix) => (at, prefix, detail),
            "network" if prefix == "lead" || NETWORK_FAULTS.contains(&prefix) => (at, prefix, detail),
            "charts" | "charts_json" if prefix.starts_with("lint ") => {
                let (card, message) = detail.split_once(": ").unwrap_or((at, detail));
                (card, &prefix["lint ".len()..], message)
            }
            "charts" if matches!(prefix, "missing" | "intuition") => (at, prefix, detail),
            _ => return None,
        };
        Some(diagnostic(address, fault, message.to_owned(), message.to_owned()))
    }).collect();
    if diagnostics.is_empty() {
        diagnostics.push(diagnostic(at, "audit", mode.to_owned(), lines.join("\n")));
    }
    Ok(diagnostics)
}

/// A live run's answer under the running service's contract.
fn live_run(served: &Served, checked: Checked, options: &Options) -> Run {
    let report = CheckReport::of(checked.diagnostics);
    let blocking = report.blockers;
    let status = Status {
        mode: "live",
        verdict: verdict(&checked.missing, blocking),
        missing: checked.missing,
        reasons: checked.reasons,
        blocking,
        advisory: report.diagnostics.len() - blocking,
        workspace: options
            .workspace
            .clone()
            .unwrap_or_else(|| "each stored Card's own".to_string()),
        policy_source: crate::contract::POLICY_SOURCE_ARCHIVE,
        contract: served.contract.publish(),
        gate: gate_json(&served.contract),
        diagnostics: diagnostics_json(&report),
    };
    Run {
        lines: report_lines(&report),
        diagnostics: report.diagnostics,
        status,
    }
}

/// A draft's answer: the checker's built-in policy, and exactly the families the
/// bundle declared complete.
fn draft_run(mode: &'static str, outcome: DraftOutcome) -> Run {
    let report = outcome.report;
    let blocking = report.blockers;
    let status = Status {
        mode,
        verdict: verdict(&outcome.missing, blocking),
        missing: outcome.missing,
        reasons: outcome.reasons,
        blocking,
        advisory: report.diagnostics.len() - blocking,
        workspace: outcome.workspace,
        policy_source: crate::contract::POLICY_SOURCE_BUILT_IN,
        contract: outcome.contract.publish(),
        gate: Value::Null,
        diagnostics: diagnostics_json(&report),
    };
    Run {
        lines: report_lines(&report),
        diagnostics: report.diagnostics,
        status,
    }
}

/// A live run whose contract could not be read or does not match this binary: it
/// prints the mismatch and refuses to predict acceptance (R0206). No rule is
/// reported, because the rules that would decide are not known to be the same.
fn unverified(options: &Options, reason: &str) -> Run {
    let contract = crate::contract::Contract::built_in(&options.limits).publish();
    let status = Status {
        mode: "live",
        verdict: "incomplete",
        missing: vec!["contract".to_string()],
        reasons: vec![reason.to_string()],
        blocking: 0,
        advisory: 0,
        workspace: options
            .workspace
            .clone()
            .unwrap_or_else(|| "each stored Card's own".to_string()),
        policy_source: "unverified",
        contract,
        gate: Value::Null,
        diagnostics: Vec::new(),
    };
    Run {
        lines: vec![
            format!("check: incomplete: {reason}"),
            "faults: 0".to_string(),
        ],
        diagnostics: Vec::new(),
        status,
    }
}

/// `zt-check …`: the lines, the optional `--report` document, and the exit code.
pub fn run_cli(args: &[String]) -> Result<u8> {
    // Version probes report the checker build's own facts before reading any archive.
    if let [arg] = args {
        match arg.to_ascii_lowercase().as_str() {
            "--version" | "-v" => {
                println!("{}", version());
                return Ok(0);
            }
            "--version-json" => {
                println!(
                    "{}",
                    serde_json::to_string(&crate::contract::version_json())?
                );
                return Ok(0);
            }
            _ => {}
        }
    }
    let options = Options::parse(args)?;
    let run = run(args, None)?;
    write_lines(&run.lines)?;
    if let Some(path) = &options.report {
        write_status(path, &run.status)?;
    }
    Ok(run.exit_code())
}

fn normalize_path_for_compare(path: &Path) -> std::path::PathBuf {
    if let Ok(c) = std::fs::canonicalize(path) {
        return c;
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if let Ok(cp) = std::fs::canonicalize(dir) {
            return cp.join(name);
        }
    }
    path.to_path_buf()
}

fn same_path_identity(a: &Path, b: &Path) -> bool {
    let na = normalize_path_for_compare(a);
    let nb = normalize_path_for_compare(b);
    if na == nb {
        return true;
    }
    crate::mcp::boxpin::same(&na.to_string_lossy(), &nb.to_string_lossy())
}

/// The structured status document, published atomically via sibling temp file + rename
/// so a reader never sees a truncated file and an existing directory/symlink is never clobbered.
fn write_status(path: &str, status: &Status) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);

    let dst = Path::new(path);
    match std::fs::symlink_metadata(dst) {
        Ok(meta) => {
            let ft = meta.file_type();
            if ft.is_dir() || ft.is_symlink() || !ft.is_file() {
                bail!("--report target `{path}` must be a regular file, not a directory or symlink");
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err).with_context(|| format!("failed to inspect {path}")),
    }

    let mut document =
        serde_json::to_string_pretty(&status.to_json()).context("the check status is not JSON")?;
    document.push('\n');

    let parent = dst
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = dst
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "report.json".to_string());
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{stem}.{}.{n}.tmp", std::process::id()));

    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .with_context(|| format!("failed to create temporary report file {}", tmp.display()))?;
    // Arm cleanup ONLY after exclusive creation succeeded so a collision can never delete
    // a pre-existing file (H10).
    struct RemoveOnDrop(Option<std::path::PathBuf>);
    impl Drop for RemoveOnDrop {
        fn drop(&mut self) {
            if let Some(p) = &self.0 {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    let mut guard = RemoveOnDrop(Some(tmp.clone()));
    file.write_all(document.as_bytes())
        .with_context(|| format!("failed to write temporary report file {}", tmp.display()))?;
    file.sync_all()
        .with_context(|| format!("failed to sync temporary report file {}", tmp.display()))?;
    drop(file);
    std::fs::rename(&tmp, dst).with_context(|| format!("failed to publish report to {path}"))?;
    guard.0 = None;
    Ok(())
}

/// One run of `zt-check …`: its lines (the ordinary fault lines and `faults: N`)
/// and the status that explains them. With `zt`, the reads go to that `zt mcp`;
/// without it, a new one starts when the mode reads the archive.
pub fn run(args: &[String], zt: Option<&mut Zt>) -> Result<Run> {
    run_with_cache(args, zt, None)
}

fn dedup_card_addresses(addresses: &mut Vec<String>) {
    // Select-Object -Unique: case counts, ignorable characters do not.
    let mut seen: HashSet<String> = HashSet::with_capacity(addresses.len());
    addresses.retain(|at| seen.insert(culture(at).into_owned()));
}

pub fn run_with_cache(
    args: &[String],
    zt: Option<&mut Zt>,
    cache: Option<&mut ArchiveCheckCache>,
) -> Result<Run> {
    fn server<'a>(shared: Option<&'a mut Zt>, own: &'a mut Option<Zt>) -> Result<&'a mut Zt> {
        match shared {
            Some(zt) => Ok(zt),
            None => Ok(own.insert(Zt::start()?)),
        }
    }
    let mut own: Option<Zt> = None;
    let options = Options::parse(args)?;
    if let Some(path) = &options.json {
        let raw =
            std::fs::read_to_string(path).with_context(|| format!("failed to read {path}"))?;
        let outcome = check_draft(&raw, InputKind::Json, &options)?;
        return Ok(draft_run("draft", outcome));
    }
    if let Some(path) = &options.draft {
        let raw =
            std::fs::read_to_string(path).with_context(|| format!("failed to read {path}"))?;
        let outcome = check_draft(&raw, InputKind::Draft, &options)?;
        return Ok(draft_run("draft_bundle", outcome));
    }
    if options.post_triage_all {
        let zt = server(zt, &mut own)?;
        let served = served(zt)?;
        let gaps = limit_gaps(&served.contract, &options);
        if !gaps.is_empty() {
            bail!("incomplete checker inputs: {}", gaps.join(", "));
        }
        let report = crate::post_digest::triage::run_live(
            zt,
            &served,
            options.tree.as_deref(),
            options.model.as_deref(),
            options.heads.as_deref(),
            options.skip_concept,
        )?;
        let mut run = live_run(&served, Checked::default(), &options);
        run.status.mode = "post_triage_all";
        run.lines = vec![serde_json::to_string_pretty(&report)?];
        return Ok(run);
    }
    if options.has_post_digest_mode() {
        let (mode_name, (lines, exit, fault_count)) = if let Some(path) = &options.charts_json {
            (
                "charts_json",
                crate::post_digest::charts::run_json_file(path, options.format_json)?,
            )
        } else {
            let zt = server(zt, &mut own)?;
            if let Some(stage) = options.stage {
                let head = options.model.as_deref().unwrap_or_default();
                (
                    "stage",
                    crate::post_digest::stage::run_live(zt, head, stage, options.format_json)?,
                )
            } else if options.premises {
                let head = options.model.as_deref().unwrap_or_default();
                (
                    "premises",
                    crate::post_digest::premises::run_live(zt, head, options.format_json)?,
                )
            } else if options.settings {
                let head = options.model.as_deref().unwrap_or_default();
                (
                    "settings",
                    crate::post_digest::settings::run_live(
                        zt,
                        head,
                        options.symbols,
                        options.format_json,
                    )?,
                )
            } else if options.network {
                let head = options.model.as_deref().unwrap_or_default();
                (
                    "network",
                    crate::post_digest::network::run_live(zt, head, options.format_json)?,
                )
            } else if options.charts {
                let head = options.model.as_deref().unwrap_or_default();
                (
                    "charts",
                    crate::post_digest::charts::run_live(zt, head, options.format_json)?,
                )
            } else if let Some((orig, draft)) = &options.draft_diff {
                let chapters: Vec<String> = options
                    .chapters
                    .as_deref()
                    .unwrap_or_default()
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                (
                    "draft_diff",
                    crate::post_digest::draft_diff::run_live(
                        zt,
                        orig,
                        draft,
                        &chapters,
                        options.format_json,
                    )?,
                )
            } else {
                let key = options.tree.as_deref().unwrap_or_default();
                (
                    "tree",
                    crate::post_digest::tree::run_live(
                        zt,
                        key,
                        options.snapshot.as_deref(),
                        options.format_json,
                    )?,
                )
            }
        };
        let verdict = match exit {
            0 => "pass",
            1 => "block",
            _ => "incomplete",
        };
        let (missing, reasons) = if verdict == "incomplete" {
            (vec![mode_name.to_string()], vec![format!("the {mode_name} check did not complete")])
        } else {
            (Vec::new(), Vec::new())
        };
        let at = options.model.as_deref().or(options.tree.as_deref()).unwrap_or_default();
        let diagnostics = post_digest_diagnostics(mode_name, at, &lines, options.format_json, fault_count)?;
        return Ok(Run {
            lines,
            status: Status {
                mode: mode_name,
                verdict,
                missing,
                reasons,
                blocking: fault_count,
                advisory: 0,
                workspace: "each stored Card's own".to_string(),
                policy_source: crate::contract::POLICY_SOURCE_BUILT_IN,
                contract: crate::contract::Contract::built_in(&options.limits).publish(),
                gate: Value::Null,
                diagnostics: diagnostics.iter().map(Diagnostic::to_json).collect(),
            },
            diagnostics,
        });
    }
    // The `--cards` list is read before any archive call, so an empty list still
    // answers without a service, as it always has.
    let cards_mode = options.addresses.is_none() && options.model.is_none();
    let cards_list = if cards_mode {
        let mut list = LIST_SPLIT
            .split(options.cards.as_deref().unwrap_or_default())
            .filter(|at| !at.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        if let Some(log) = options.log.as_deref().filter(|log| Path::new(log).exists()) {
            let raw =
                std::fs::read_to_string(log).with_context(|| format!("failed to read {log}"))?;
            let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
            list.extend(
                raw.split(['\r', '\n'])
                    .map(str::trim)
                    .filter(|at| !at.is_empty())
                    .map(str::to_string),
            );
        }
        dedup_card_addresses(&mut list);
        list
    } else {
        Vec::new()
    };
    if cards_mode && cards_list.is_empty() {
        return Ok(Run {
            lines: vec!["no Cards to check".to_string(), "faults: 0".to_string()],
            diagnostics: Vec::new(),
            status: Status {
                mode: "live",
                verdict: "pass",
                missing: Vec::new(),
                reasons: vec!["no Cards to check".to_string()],
                blocking: 0,
                advisory: 0,
                workspace: options
                    .workspace
                    .clone()
                    .unwrap_or_else(|| "each stored Card's own".to_string()),
                policy_source: "unverified",
                contract: crate::contract::Contract::built_in(&options.limits).publish(),
                gate: Value::Null,
                diagnostics: Vec::new(),
            },
        });
    }
    let zt = server(zt, &mut own)?;
    let served = match served(zt) {
        Ok(served) => served,
        Err(error) => return Ok(unverified(&options, &format!("{error:#}"))),
    };
    let mut missing = Vec::new();
    let mut reasons = Vec::new();
    let gaps = limit_gaps(&served.contract, &options);
    if !gaps.is_empty() {
        missing.push("limits".to_string());
        reasons.extend(gaps);
    }
    let mut checked = if let Some(list) = &options.addresses {
        let list = LIST_SPLIT
            .split(list)
            .filter(|at| !at.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        check_addresses(zt, &list, &options, &served)?
    } else if let Some(at) = &options.model {
        check_model(zt, at, &options, &served)?
    } else {
        let checked = check_cards(zt, &cards_list, &options, &served, cache)?;
        let rules = options.rules.as_deref().unwrap_or(DEFAULT_RULES);
        Checked {
            diagnostics: select_rules(checked.diagnostics, rules),
            ..checked
        }
    };
    checked.missing.splice(0..0, missing);
    checked.reasons.splice(0..0, reasons);
    Ok(live_run(&served, checked, &options))
}

/// The lines `zt-check …` prints: one per fault, then `faults: N`. With `zt`,
/// the reads go to that `zt mcp`; without it, a new one starts when needed.
pub fn run_lines(args: &[String], zt: Option<&mut Zt>) -> Result<Vec<String>> {
    Ok(run(args, zt)?.lines)
}

/// Check in-memory `--json` entries with a title context shared across batches.
pub fn run_json_entries(
    cards: Vec<Value>,
    context: Arc<TitleContext>,
    setting: &str,
    level: &str,
    limits: Limits,
) -> Result<Vec<String>> {
    let options = Options {
        setting: (!setting.is_empty()).then(|| setting.to_string()),
        level: Options::parse_level(level)?,
        limits,
        ..Options::default()
    };
    let bundle = Bundle {
        cards,
        supplied_context: context.supplied,
        context_complete: context.complete,
        context,
        workspace: None,
        declared: None,
        rule_version: None,
        policy_hash: None,
    };
    let outcome = check_bundle(bundle, InputKind::Json, &options)?;
    Ok(report_lines(&outcome.report))
}

pub fn run_lines_with_cache(
    args: &[String],
    zt: Option<&mut Zt>,
    cache: Option<&mut ArchiveCheckCache>,
) -> Result<Vec<String>> {
    Ok(run_with_cache(args, zt, cache)?.lines)
}

/// One line each, UTF-8 whatever the console code page, with the line ends
/// PowerShell writes (CRLF on Windows).
fn write_lines(lines: &[String]) -> Result<()> {
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    let mut text = String::new();
    for line in lines {
        text.push_str(line);
        text.push_str(newline);
    }
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}


#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stored_verified_quotes_reach_both_live_checker_modes() {
        let options = Options::default();
        let served = Served {
            contract: crate::contract::Contract::built_in(&options.limits),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        let quote = format!("{}被作者列为均衡条件。", "甲".repeat(41));
        let body = format!("## 释义\n\n价格保持稳定。\n\n## 书中的说法\n\n「{quote}」");
        let mut zt = crate::mcp::stub_tool(move |params| {
            let args = &params["arguments"];
            match params["name"].as_str().unwrap() {
                "get_cards" => {
                    let cards = args["addresses"].as_array().unwrap().iter().map(|at| {
                        let mut card = json!({
                            "address": at, "card_id": at, "tree": "5", "workspace": "agent",
                            "type": "term", "title": "均衡", "term": "均衡", "term_role": "card",
                            "body": body,
                        });
                        if at == "5/2" {
                            card["verified_quotes"] = json!([{
                                "quote": quote, "section": "s01.md", "source_sha256": "a".repeat(64),
                            }]);
                        }
                        card
                    }).collect::<Vec<_>>();
                    json!({"cards": cards, "missing": [], "complete": true,
                        "archive_revision": 7, "archive_identity": {"id": "archive"}})
                }
                "get_register" => json!({"register_missing": true, "archive_revision": 7,
                    "archive_identity": {"id": "archive"}}),
                other => panic!("unexpected tool {other}"),
            }
        });
        let addresses = ["5/2".to_string(), "5/3".to_string()];
        for checked in [
            check_cards(&mut zt, &addresses, &options, &served, None).unwrap(),
            check_addresses(&mut zt, &addresses, &options, &served).unwrap(),
        ] {
            for rule in ["R2", "R4"] {
                let reported = checked.diagnostics.iter()
                    .filter(|item| item.rule == rule)
                    .map(|item| item.address.as_str())
                    .collect::<Vec<_>>();
                assert_eq!(reported, ["5/3"]);
            }
        }
    }

    #[test]
    fn global_titles_are_needed_only_for_i6_eligible_ideas() {
        use crate::policy::{Change, PolicySet, Setting, Workspace};

        let literature = HashSet::from(["K".into()]);
        let anchors = HashMap::from([("K".into(), 7)]);
        let register_parts = HashSet::from(["5/3".into()]);
        let allowed = [
            json!({"address": "K/1|a", "type": "idea", "tree": "K", "workspace": "agent"}),
            json!({"address": "K/1", "type": "idea", "tree": "K"}),
            json!({"address": "K/1|b", "type": "idea", "tree": "K", "body": "本卡是《一书》的结构卡"}),
            json!({"address": "K", "kind": "literature", "type": "idea", "tree": "K"}),
            json!({"address": "5/3", "type": "idea", "tree": "5"}),
            json!({"address": "5/4", "type": "finding", "tree": "5"}),
            json!({"address": "5/5", "type": "event", "tree": "5"}),
            json!({"address": "5/6", "type": "model", "tree": "5"}),
            json!({"address": "5/6|a", "type": "model", "facet": "设定", "tree": "5"}),
            json!({"address": "5/7", "type": "term", "term": "定理", "tree": "5"}),
            json!({"address": "5/8", "type": "hub", "tree": "5"}),
        ];
        let mut policies = PolicySet::new();
        let eligible = |cards: &[Value], policies: &PolicySet| {
            can_skip_global_titles(cards, &literature, &anchors, &register_parts, "", policies)
        };
        for card in &allowed {
            assert!(eligible(std::slice::from_ref(card), &policies), "{card}");
        }
        assert!(eligible(&[], &policies));
        let agent = json!({"address": "5/1", "type": "idea", "tree": "5", "workspace": "agent"});
        let human = json!({"address": "6/1", "type": "idea", "tree": "6", "workspace": "human"});
        assert!(!eligible(std::slice::from_ref(&agent), &policies));
        assert!(!eligible(std::slice::from_ref(&human), &policies));
        policies.change(Workspace::Agent, "I6", Change::Set(Setting::Off)).unwrap();
        assert!(eligible(std::slice::from_ref(&agent), &policies));
        assert!(!eligible(&[agent, human], &policies));
    }

    #[test]
    fn scoped_literature_check_matches_global_and_does_not_fill_global_cache() {
        use std::sync::Mutex;

        let options = Options::default();
        let served = Served {
            contract: crate::contract::Contract::built_in(&options.limits),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        let calls = Arc::new(Mutex::new(Vec::new()));
        let trace = Arc::clone(&calls);
        let selected = ["K/1|a".to_owned(), "K/1|b".to_owned()];
        let mut zt = crate::mcp::stub_tool(move |params| {
            let tool = params["name"].as_str().unwrap();
            let args = &params["arguments"];
            trace.lock().unwrap().push((tool.to_owned(), args.clone()));
            let row = |at: &str, tree: &str, kind: &str| json!({
                "address": at, "card_id": at, "tree": tree, "type": kind,
                "title": "制度选择改变资源分配", "body": "一条有待补出处的短句。",
                "workspace": "agent", "links": [], "kinds": {},
            });
            let mut note = row("K/1|a", "K", "idea");
            // Three anchor links are below the structure threshold when seven anchors exist.
            note["parent_address"] = json!("K/1");
            note["edge"] = json!("side");
            note["links"] = json!(["K/1", "K/2", "K/3"]);
            let finding = row("K/1|b", "K", "finding");
            let book_rows = || {
                let mut cards = vec![row("K", "K", "idea"), note.clone(), finding.clone()];
                cards.extend((1..=7).map(|chapter| row(&format!("K/{chapter}"), "K", "idea")));
                cards
            };
            match tool {
                "get_cards" => {
                    let cards: Vec<_> = args["addresses"].as_array().unwrap().iter()
                        .map(|at| match at.as_str().unwrap() {
                            "K/1|a" => note.clone(),
                            "K/1|b" => finding.clone(),
                            "5/1" => row("5/1", "5", "idea"),
                            other => panic!("unexpected Card {other}"),
                        })
                        .collect();
                    json!({"cards": cards, "missing": [], "complete": true,
                           "archive_revision": 7, "archive_identity": {"id": "archive"}})
                }
                "get_tree" => json!({"tree": "K", "zone": "literature", "root": "K",
                    "complete": true, "archive_revision": 7,
                    "cards": book_rows()}),
                "get_register" => json!({"register_missing": true, "archive_revision": 7,
                    "archive_identity": {"id": "archive"}}),
                "export_titles" => {
                    let mut rows = book_rows();
                    rows.extend([row("5/1", "5", "idea"), row("6/1", "6", "idea")]);
                    json!({"complete": true, "archive_revision": 7, "count": rows.len(), "titles": rows})
                }
                other => panic!("unexpected tool {other}"),
            }
        });
        let mut cache = ArchiveCheckCache::default();
        let scoped = check_cards(&mut zt, &selected, &options, &served, Some(&mut cache)).unwrap();
        assert!(cache.valid);
        assert!(!cache.has_full_titles);
        assert_eq!(cache.scoped_trees.get("K"), Some(&(true, 7)));
        assert!(cache.register_parts.is_some());
        let before_repeat = {
            let trace = calls.lock().unwrap();
            assert!(trace.iter().all(|(tool, _)| tool != "export_titles"));
            assert_eq!(trace.iter().filter(|(tool, _)| tool == "get_tree").count(), 1);
            trace.len()
        };
        let repeated = check_cards(&mut zt, &selected, &options, &served, Some(&mut cache)).unwrap();
        assert_eq!(scoped.diagnostics, repeated.diagnostics);
        assert!(!cache.has_full_titles);
        assert!(calls.lock().unwrap()[before_repeat..].iter().all(|(tool, _)| tool == "get_cards"));
        let topic = check_cards(&mut zt, &["5/1".into()], &options, &served, Some(&mut cache)).unwrap();
        assert!(topic.diagnostics.iter().any(|d| d.rule == "I6" && d.message.contains("[[6/1]]")));
        assert!(cache.has_full_titles);
        let before = calls.lock().unwrap().len();
        let global = check_cards(&mut zt, &selected, &options, &served, Some(&mut cache)).unwrap();
        assert_eq!(scoped.diagnostics, global.diagnostics);
        assert_eq!(report_lines(&CheckReport::of(scoped.diagnostics)), report_lines(&CheckReport::of(global.diagnostics)));
        let trace = calls.lock().unwrap();
        assert_eq!(trace.iter().filter(|(tool, args)| tool == "export_titles" && *args == json!({})).count(), 1);
        assert!(trace[before..].iter().all(|(tool, _)| tool == "get_cards"));
    }

    #[test]
    fn register_and_term_facts_require_valid_replies_before_caching() {
        let options = Options::default();
        let served = Served {
            contract: crate::contract::Contract::built_in(&options.limits),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        let addresses = ["5/2".to_owned()];
        for invalid in [
            Some(("get_register", "archive_revision", None, "archive revision")),
            Some(("get_register", "archive_identity", None, "archive identity")),
            Some(("get_register", "archive_identity", Some(Value::Null), "archive identity")),
            Some(("get_register", "archive_identity", Some(json!({"id": "other"})), "archive identity")),
            Some(("get_register", "register_missing", None, "presence flag")),
            Some(("get_register", "parts", None, "parts array")),
            Some(("get_terms", "archive_revision", None, "archive revision")),
            Some(("get_terms", "archive_revision", Some(json!("7")), "archive revision")),
            Some(("get_terms", "archive_revision", Some(json!(8)), "archive revision")),
            Some(("get_terms", "archive_identity", None, "archive identity")),
            Some(("get_terms", "archive_identity", Some(Value::Null), "archive identity")),
            Some(("get_terms", "archive_identity", Some(json!({"id": "other"})), "archive identity")),
            Some(("get_terms", "rows", None, "rows array")),
            Some(("get_terms", "rows", Some(json!({})), "rows array")),
            Some(("get_terms", "parts", None, "parts array")),
            None,
        ] {
            let fault = invalid.clone();
            let mut zt = crate::mcp::stub_tool(move |params| {
                let tool = params["name"].as_str().unwrap();
                let args = &params["arguments"];
                let mut view = match tool {
                    "get_cards" => {
                        let cards = if args["addresses"] == json!([]) {
                            json!([])
                        } else {
                            json!([{
                                "address": "5/2", "card_id": "term-card", "tree": "5",
                                "workspace": "agent", "type": "term", "term": "均衡",
                                "term_role": "card", "term_list": "5/1", "title": "均衡", "body": "",
                            }])
                        };
                        return json!({"cards": cards, "missing": [], "complete": true,
                                      "archive_revision": 7, "archive_identity": {"id": "archive"}});
                    }
                    "get_register" if args["workspace"] == "agent" => {
                        return json!({"register_missing": true, "register": null, "parts": [],
                                      "archive_revision": 7, "archive_identity": {"id": "archive"}});
                    }
                    "get_register" => json!({"register_missing": false, "register": "6/1",
                                             "parts": [], "archive_revision": 7,
                                             "archive_identity": {"id": "archive"}}),
                    "get_terms" => json!({"rows": [], "parts": [], "archive_revision": 7,
                                          "archive_identity": {"id": "archive"}}),
                    other => panic!("unexpected tool {other}"),
                };
                if let Some((target, field, value, _)) = &fault
                    && *target == tool
                {
                    let fields = view.as_object_mut().unwrap();
                    if let Some(value) = value {
                        fields.insert((*field).to_owned(), value.clone());
                    } else {
                        fields.remove(*field);
                    }
                }
                view
            });
            let mut cache = ArchiveCheckCache::default();
            let result = check_cards(&mut zt, &addresses, &options, &served, Some(&mut cache));
            if let Some((tool, field, _, expected)) = invalid {
                let error = result.err().expect("malformed reply must be refused");
                assert!(error.to_string().contains(expected), "{tool}.{field}: {error:#}");
                assert!(!cache.valid);
                assert!(cache.register_parts.is_none() && cache.terms_by_list.is_empty());
            } else {
                result.unwrap();
                assert!(cache.valid);
                assert_eq!(cache.register_parts, Some(HashSet::new()));
                let (rows, parts) = &cache.terms_by_list["5/1"];
                assert!(rows.is_empty() && parts.is_empty());
            }
        }
    }

    #[test]
    fn post_triage_cli_selects_tree_or_single_model_with_json_by_default() {
        let parse = |args: &[&str]| Options::parse(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>());
        let book = parse(&["--post-triage-all", "--tree", "K", "--skip-concept", "--heads", "K/1, K/2", "--format", "json"]).unwrap();
        assert!(book.post_triage_all && book.skip_concept && book.format_json);
        assert_eq!(book.tree.as_deref(), Some("K"));
        assert_eq!(book.heads.unwrap(), ["K/1", "K/2"]);
        let model = parse(&["--post-triage-all", "--model", "K/1"]).unwrap();
        assert!(model.post_triage_all && model.format_json);
        assert_eq!(model.model.as_deref(), Some("K/1"));
    }

    fn triage_fixture_model(head: &str, level: &str) -> Value {
        let setting = format!("{head}|a");
        let notation = format!("{setting}|a");
        let main = format!("{head}|b");
        json!({
            "head": {"address": head, "title": "判据和模型", "body": "简述。"},
            "level": level,
            "parts": [
                {"address": setting, "title": "模型设定", "facet": "设定", "body": "设定。"},
                {"address": notation, "title": "符号表与读法", "facet": "符号表与读法",
                 "body": "沿用 [[L/1|a|a]] 的符号。"},
                {"address": main, "title": "主要结果", "facet": "结果",
                 "body": format!("{}。", "这是一个没有断句的句子".repeat(30))},
            ],
            "relations": [],
            "blocks": [
                {"id": "b0", "kind": "setting", "head": setting, "children": []},
                {"id": "b1", "kind": "chapter", "head": main, "children": []}
            ],
            "block_edges": [],
            "build": {
                "setting": setting, "self_sufficient": true, "formal_structured": true,
                "order": [
                    {"address": setting, "line": "main"},
                    {"address": notation, "line": "side"},
                    {"address": main, "line": "main"}
                ],
                "closure": [], "reach_in": [], "forward": [], "unanchored": [], "parts": [],
                "beyond_level": [], "import_target": [], "import_cycle": [], "formal_shape": [],
                "setting_dependency": [], "criterion_unbound": [], "result_unbound": [],
                "proof_unbound": [], "experiment_unbound": [], "symbol_uncovered": []
            },
        })
    }

    pub(crate) fn triage_fixture(
        bulk_limit: bool,
        drift: bool,
        record: impl Fn(&str, &Value) + Send + 'static,
    ) -> Zt {
        let mut models = [
            triage_fixture_model("K/2", "formal"),
            triage_fixture_model("K/3", "formal"),
            triage_fixture_model("K/4", "concept"),
        ];
        models[2]["blocks"] = json!([]);
        crate::mcp::stub_tool(move |params| {
            let tool = params["name"].as_str().unwrap();
            let args = &params["arguments"];
            record(tool, args);
            match tool {
                "get_tree_models" => {
                    let heads = args["heads"].as_array();
                    if bulk_limit && heads.is_none_or(|heads| heads.len() > 1) {
                        return json!({"code": "read_limit", "complete": false});
                    }
                    let chosen: Vec<_> = models.iter()
                        .filter(|model| heads.is_none_or(|heads| heads.contains(&model["head"]["address"])))
                        .collect();
                    let revision = if drift && heads.is_some_and(|heads| heads[0] == "K/3") { 8 } else { 7 };
                    json!({"tree": "K", "complete": true, "missing": [], "count": chosen.len(),
                           "archive_revision": revision, "archive_identity": {"id": "archive"}, "models": chosen})
                }
                "export_titles" => {
                    let titles: Vec<_> = models.iter().map(|model| json!({
                        "address": model["head"]["address"], "tree": "K", "type": "model", "facet": null,
                    })).collect();
                    json!({"titles": titles, "complete": true, "count": titles.len(), "archive_revision": 7})
                }
                "get_model" => models.iter().find(|model| model["head"]["address"] == args["at"]).unwrap().clone(),
                "get_tree" => {
                    let cards: Vec<_> = models.iter().flat_map(|model| model["parts"].as_array().unwrap())
                        .map(|part| {
                            let at = part["address"].as_str().unwrap();
                            json!({"address": at, "parent": at.rsplit_once('|').unwrap().0})
                        })
                        .collect();
                    json!({"tree": "K", "complete": true, "archive_revision": 7, "cards": cards})
                }
                "get_cards" => {
                    let cards: Vec<_> = args["addresses"].as_array().unwrap().iter().map(|at| {
                        let mut card = if at == "L/1|a|a" {
                            json!({"address": at, "facet": "符号表与读法", "title": "符号表与读法",
                                   "body": "术语表\n| 术语 | 不用 |\n| 清算 | 卖资产 |"})
                        } else {
                            models.iter().flat_map(|model| model["parts"].as_array().unwrap())
                                .find(|part| part["address"] == *at).unwrap().clone()
                        };
                        card["card_id"] = at.clone();
                        card
                    }).collect();
                    json!({"cards": cards, "missing": [], "complete": true, "archive_revision": 7,
                           "archive_identity": {"id": "archive"}})
                }
                other => panic!("unexpected tool {other}"),
            }
        })
    }

    #[test]
    fn post_triage_matches_standalone_gates_and_reuses_model_tree_and_notation_reads() {
        use crate::post_digest::{network, premises, settings, stage, triage};
        use std::sync::Mutex;

        let options = Options { skip_shared: true, ..Options::default() };
        let served = Served {
            contract: crate::contract::Contract::built_in(&options.limits),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        let calls = Arc::new(Mutex::new(Vec::new()));
        let trace = Arc::clone(&calls);
        let mut batch = triage_fixture(false, false, move |tool, args| {
            trace.lock().unwrap().push((tool.to_owned(), args.clone()));
        });
        let report = triage::run_live(&mut batch, &served, Some("K"), None, None, true).unwrap();
        assert_eq!(report["ok"], true);
        assert_eq!(report["archive_revision"], 7);
        assert_eq!(report["skipped_concept_heads"], json!(["K/4"]));
        assert_eq!(*calls.lock().unwrap(), [
            ("get_tree_models".to_owned(), json!({"tree": "K", "expected_archive_revision": 7})),
            ("get_cards".to_owned(), json!({"addresses": ["L/1|a|a"], "view": "text"})),
            ("get_tree".to_owned(), json!({"tree": "K"})),
            ("get_cards".to_owned(), json!({"addresses": [], "view": "text"})),
        ]);

        let mut individual = triage_fixture(false, false, |_, _| {});
        let json_report = |(lines, _, _): (Vec<String>, u8, usize)| {
            serde_json::from_str::<Value>(&lines.join("\n")).unwrap()
        };
        for head in ["K/2", "K/3"] {
            let combined = &report["heads"][head];
            assert_eq!(combined["settings"], json_report(settings::run_live(&mut individual, head, false, true).unwrap()));
            assert_eq!(combined["network"], json_report(network::run_live(&mut individual, head, true).unwrap()));
            assert_eq!(combined["premises"], json_report(premises::run_live(&mut individual, head, true).unwrap()));
            assert_eq!(combined["restructure"], json_report(stage::run_live(&mut individual, head, stage::Stage::Restructure, true).unwrap()));
            let checked = check_model(&mut individual, head, &options, &served).unwrap();
            let standalone = live_run(&served, checked, &options);
            let blockers = standalone.status.blocking;
            assert!(blockers > 0);
            let faults: Vec<_> = standalone.diagnostics.iter().filter(|d| d.blocking()).map(|d| {
                json!({"rule": d.rule, "card": d.address, "line": d.line()})
            }).collect();
            assert_eq!(combined["skip_shared"], json!({"ok": false, "faults": faults, "blockers": blockers}));
        }
        let single = triage::run_live(&mut individual, &served, None, Some("K/2"), None, false).unwrap();
        assert_eq!(single["heads"]["K/2"], report["heads"]["K/2"]);
        assert_eq!(single["heads"].as_object().unwrap().len(), 1);
        let all = triage::run_live(&mut individual, &served, Some("K"), None, None, false).unwrap();
        assert_eq!(all["heads"].as_object().unwrap().len(), 3);
        assert_eq!(all["heads"]["K/4"]["network"]["ok"], false);
        assert_eq!(all["ok"], true);
    }

    #[test]
    fn post_triage_splits_limited_model_reads_and_refuses_revision_drift() {
        use crate::post_digest::triage;

        let served = Served {
            contract: crate::contract::Contract::built_in(&Limits::default()),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        let heads = ["K/3".to_owned()];
        let mut limited = triage_fixture(true, false, |_, _| {});
        let report = triage::run_live(&mut limited, &served, Some("K"), None, Some(&heads), false).unwrap();
        assert_eq!(report["heads"].as_object().unwrap().len(), 1);
        assert_eq!(report["heads"]["K/3"]["level"], "formal");
        let mut drifting = triage_fixture(true, true, |_, _| {});
        let error = triage::run_live(&mut drifting, &served, Some("K"), None, None, true).unwrap_err();
        assert!(error.to_string().contains("changing read view"));
    }

    #[test]
    fn draft_envelope_keeps_its_first_line_requirement_and_error() {
        for text in ["\n# Title\nBody", "## Title\nBody", "# \nBody"] {
            assert_eq!(
                split_card_text(text).unwrap_err().to_string(),
                "the text must open with `# <title>`"
            );
        }
        let text = "# Title\r\n\r\nBody\r\n\r\n<!-- zt:reverse-links -->\r\nGenerated";
        assert_eq!(split_card_text(text).unwrap(), ("Title".into(), "Body".into()));
    }

    #[test]
    fn addresses_reads_one_model_and_one_setting_for_three_filed_parts() {
        use std::sync::{Arc, Mutex};

        let addresses = ["K/2|b", "K/2|c", "K/2|d"];
        let args = ["--addresses".to_owned(), addresses.join(",")];
        let options = Options::parse(&args).unwrap();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let trace = Arc::clone(&calls);
        let mut zt = crate::mcp::stub_tool(move |params| {
            let tool = params["name"].as_str().unwrap();
            let args = &params["arguments"];
            match tool {
                "get_model" => {
                    trace.lock().unwrap().push((tool.to_owned(), args["at"].clone()));
                    let order: Vec<_> = ["K/2|a", "k/2|b", "k/2|c", "k/2|d"]
                        .into_iter()
                        .map(|at| json!({"address": at, "line": "main"}))
                        .collect();
                    json!({"head": {"address": "K/2"}, "level": "concept",
                           "build": {"setting": "K/2|a", "order": order}})
                }
                "get_cards" => {
                    let requested = args["addresses"].as_array().unwrap();
                    if args["addresses"] == json!(["K/2|a"]) {
                        trace.lock().unwrap().push((tool.to_owned(), args["addresses"].clone()));
                    }
                    let cards: Vec<_> = requested.iter().map(|at| {
                        let body = if at == "K/2|a" {
                            "术语表\n\n| 术语 | 不用 |\n| --- | --- |\n| 清算 | 卖资产 |"
                        } else {
                            "双方卖资产。"
                        };
                        json!({"address": at, "card_id": at, "title": "双方清算", "body": body,
                               "type": "model", "facet": "结果", "workspace": "agent"})
                    }).collect();
                    json!({"cards": cards, "missing": [], "complete": true, "archive_revision": 7,
                           "archive_identity": {"id": "archive"}})
                }
                _ => panic!("unexpected tool {tool}"),
            }
        });
        let served = Served {
            contract: crate::contract::Contract::built_in(&options.limits),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        let input = addresses.map(str::to_owned);
        let checked = check_addresses(&mut zt, &input, &options, &served).unwrap();

        assert_eq!(*calls.lock().unwrap(), [
            ("get_model".to_owned(), json!("K/2|b")),
            ("get_cards".to_owned(), json!(["K/2|a"])),
        ]);
        assert!(checked.missing.is_empty());
        let term_faults: Vec<_> = checked.diagnostics.iter()
            .filter(|fault| fault.rule == "R6")
            .map(|fault| fault.address.as_str())
            .collect();
        assert_eq!(term_faults, addresses);
    }

    #[test]
    fn explicit_setting_overrides_the_formal_model_notation() {
        let override_body = "术语表\n| 外部用语 | 旧称 |";
        let formal_body = "统一用语\n| 模型用语 | 旧称 |";
        let cards = [json!({"address": "K/2|a|a", "facet": "符号表与读法", "body": formal_body})];
        let mut zt = crate::mcp::stub_tool(move |params| {
            assert_eq!(params["name"], "get_cards");
            assert_eq!(params["arguments"]["addresses"], json!(["External/1"]));
            json!({
                "cards": [{"address": "External/1", "card_id": "external", "body": override_body}],
                "missing": [], "complete": true, "archive_revision": 7,
                "archive_identity": {"id": "archive"}
            })
        });
        for mode in ["--model", "--addresses"] {
            let args = [mode, "K/2", "--setting", "External/1"].map(str::to_owned);
            let options = Options::parse(&args).unwrap();
            let body = setting_body(
                &mut zt,
                &cards,
                "K/2|a",
                Some("K/2"),
                options.setting.as_deref(),
            );
            assert_eq!(body.unwrap().as_deref(), Some(override_body));
        }
        let default = setting_body(&mut zt, &cards, "K/2|a", Some("K/2"), None).unwrap();
        assert_eq!(default.as_deref(), Some(formal_body));
    }

    #[test]
    fn formal_notation_takes_precedence_over_the_default_setting_when_present() {
        let setting_body_text = "术语表\n| 术语 | 不用 |\n| --- | --- |\n| 设定用语 | 旧称 |";
        let notation_body = "**统一用语**\n| 术语 | 不用 |\n| --- | --- |\n| 模型用语 | 旧称 |";
        let mut cards = vec![
            json!({"address": "K/2", "body": "模型。"}),
            json!({"address": "K/2|a", "body": setting_body_text}),
        ];
        let mut zt = crate::mcp::stub_tool(|params| {
            assert_eq!(params["name"], "get_cards");
            assert_eq!(params["arguments"]["addresses"], json!(["K/2|a|a"]));
            json!({
                "cards": [], "missing": ["K/2|a|a"], "complete": false,
                "archive_revision": 7, "archive_identity": {"id": "archive"},
            })
        });

        let body = setting_body(&mut zt, &cards, "K/2|a", Some("K/2"), None).unwrap();
        assert_eq!(body.as_deref(), Some(setting_body_text));

        cards.push(json!({"address": "K/2|a|a", "facet": "符号表与读法", "body": notation_body}));
        let body = setting_body(&mut zt, &cards, "K/2|a", Some("K/2"), None).unwrap();
        assert_eq!(body.as_deref(), Some(notation_body));
    }

    #[test]
    fn formal_notation_follows_local_then_one_hop_then_authored_import_order() {
        let head = "K/2";
        let local = "K/2|a|a";
        let lender = "K/3|a|a";
        let second_hop = "K/4|a|a";
        let first_import = "K/8|a|a";
        let later_import = "K/5|a|a";
        let unrelated = "K/1|a|a";
        let card = |body: &str| json!({"facet": "符号表与读法", "body": body});
        let table = |term| format!("**统一用语**\n| 术语 | 不用 |\n| --- | --- |\n| {term} | 旧称 |");
        let local_terms = table("本地");
        let lender_terms = table("沿用");
        let import_terms = table("先引入");
        let mut cards = HashMap::from([
            (head, json!({"body": format!(
                "## 引入\n```\n- 单卡 [[{unrelated}]]\n```\n- 单卡 [[{first_import}]]，对照 [[{unrelated}]]\n- 单卡 [[{later_import}]]\n## 问题\n[[{unrelated}]]"
            )})),
            (unrelated, card(&table("未引入"))),
            (later_import, card(&table("后引入"))),
            (first_import, card(&import_terms)),
            (second_hop, card(&table("两跳"))),
            (lender, card(&lender_terms)),
            (local, card(&local_terms)),
        ]);
        let select = |cards: &HashMap<&str, Value>| {
            select_formal_notation(head, |at| Ok(cards.get(at).cloned())).unwrap()
        };
        assert_eq!(select(&cards).as_deref(), Some(local_terms.as_str()));

        cards.insert(
            local,
            card(&format!(
                "```\n沿用 [[{unrelated}]] 的全部符号。\n```\n沿用 [[{lender}]] 的全部符号。"
            )),
        );
        assert_eq!(select(&cards).as_deref(), Some(lender_terms.as_str()));

        cards.insert(lender, card(&format!("沿用 [[{second_hop}]] 的全部符号。")));
        assert_eq!(select(&cards).as_deref(), Some(import_terms.as_str()));

        cards.remove(first_import);
        assert_eq!(select(&cards), Some(table("后引入")));
        cards.remove(later_import);
        assert_eq!(select(&cards), None);
    }

    const CARD_STYLE_EXPECTED: &str = include_str!("../tests/fixtures/card-style-expected.txt");
    const CARD_LAYER_FIXTURE: &str =
        include_str!("../../../scripts/book-digest/tests/card-layer-fixture.json");
    const CARD_LAYER_EXPECTED: &str = include_str!("../tests/fixtures/card-layer-expected.txt");
    const ENVELOPE_SINGLE: &str = include_str!("../tests/fixtures/envelope/single-object.json");
    const ENVELOPE_BOM: &str = include_str!("../tests/fixtures/envelope/bom-array.json");
    const ENVELOPE_BUNDLE: &str = include_str!("../tests/fixtures/envelope/bundle-context.json");
    const ENVELOPE_CASE: &str = include_str!("../tests/fixtures/envelope/case-folded.json");
    const ENVELOPE_SHARED: &str = include_str!("../tests/fixtures/envelope/shared-part.json");
    const ENVELOPE_NOT_JSON: &str = include_str!("../tests/fixtures/envelope/not-json.json");
    const CARD_STYLE_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/book-digest/tests/card-style-fixture.json"
    );

    /// The CLI adapter adds the `faults:` count to the core's lines; the helper
    /// does the same so one recorded list compares against the adapter directly.
    fn printed(mut lines: Vec<String>, faults: usize) -> Vec<String> {
        lines.push(format!("faults: {faults}"));
        lines
    }

    fn json_lines(raw: &str, setting: &str, limits: Limits, require_explain: bool, level: &str) -> Vec<String> {
        let (lines, faults) = check_json(raw, setting, limits, require_explain, level).unwrap();
        printed(lines, faults)
    }

    fn run_json(cards: &Value, setting: &str, limits: Limits, require_explain: bool, level: &str) -> Vec<String> {
        json_lines(&cards.to_string(), setting, limits, require_explain, level)
    }

    fn of_rule<'a>(lines: &'a [String], rule: &str) -> Vec<&'a str> {
        lines
            .iter()
            .map(String::as_str)
            .filter(|line| line.split(' ').nth(1) == Some(rule))
            .collect()
    }

    #[test]
    fn the_cli_reads_the_fixture_into_the_recorded_ordered_lines() {
        let args = [
            "--json".to_string(),
            CARD_STYLE_PATH.to_string(),
            "--setting".to_string(),
            "K/1|a|a".to_string(),
        ];
        let lines = run_lines(&args, None).unwrap();
        assert_eq!(lines, CARD_STYLE_EXPECTED.lines().collect::<Vec<_>>());
    }

    /// The Card layer fixture run through the CLI adapter: the same 16 ordered
    /// lines the standalone tool printed before the extraction.
    #[test]
    fn the_layer_fixture_lines_are_the_recorded_golden_lines() {
        let limits = Limits { max_idea_chars: 250, ..Limits::default() };
        let lines = json_lines(CARD_LAYER_FIXTURE, "", limits, false, "");
        assert_eq!(lines, CARD_LAYER_EXPECTED.lines().collect::<Vec<_>>());
    }

    /// The `--json` envelope keeps its old parsing: one object or a BOM'd array is
    /// the same entries, and property names ignore case.
    #[test]
    fn the_json_envelope_keeps_its_parsing() {
        let single = json_lines(ENVELOPE_SINGLE, "", Limits::default(), false, "");
        assert_eq!(single, ["E/1 R3 甲；乙。", "faults: 1"]);
        assert_eq!(json_lines(&format!("[{ENVELOPE_SINGLE}]"), "", Limits::default(), false, ""), single);
        assert_eq!(json_lines(ENVELOPE_BOM, "", Limits::default(), false, ""), ["E/2 R3 甲；乙。", "faults: 1"]);
        assert_eq!(json_lines(ENVELOPE_CASE, "", Limits::default(), false, ""), ["E/5 R3 甲；乙。", "faults: 1"]);
    }

    /// The bundle envelope still supplies the read-only Workspace title context.
    #[test]
    fn the_bundle_envelope_supplies_the_title_context() {
        assert_eq!(
            json_lines(ENVELOPE_BUNDLE, "", Limits::default(), false, ""),
            [
                "E/3 I2 (2 characters < 40) merge candidate",
                "E/3 I6 (advisory) a title very similar to [[E/4]]",
                "faults: 1",
            ]
        );
    }

    /// A setting names the term table, a shared part follows its home model's table,
    /// and a setting that is not in the file leaves no table.
    #[test]
    fn the_setting_and_the_shared_line_keep_their_meaning() {
        let limits = Limits::default();
        assert_eq!(
            json_lines(ENVELOPE_SHARED, "S/1", limits.clone(), false, ""),
            ["S/3 R6 (advisory) uses `卖资产` for `清算`: 双方卖资产。", "faults: 0"]
        );
        assert_eq!(json_lines(ENVELOPE_SHARED, "S/9", limits, false, ""), ["faults: 0"]);
    }

    #[test]
    fn explicit_offline_setting_gives_the_same_r6_at_concept_and_formal_levels() {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/envelope/shared-part.json");
        let check = |level| {
            let args = ["--json", fixture, "--setting", "S/1", "--level", level].map(str::to_owned);
            run_lines(&args, None).unwrap()
        };
        let concept = check("concept");
        let formal = check("formal");
        let concept_r6 = of_rule(&concept, "R6");
        assert_eq!(
            concept_r6,
            ["S/3 R6 (advisory) uses `卖资产` for `清算`: 双方卖资产。"]
        );
        assert_eq!(of_rule(&formal, "R6"), concept_r6);
    }

    /// A file that is not JSON and a file that cannot be read keep their messages.
    #[test]
    fn the_json_errors_keep_their_messages() {
        let error = check_json(ENVELOPE_NOT_JSON, "", Limits::default(), false, "").unwrap_err();
        assert!(format!("{error:#}").contains("the file is not JSON"), "{error:#}");
        let error = run_lines(&["--json".to_string(), "Z:/no/such/draft.json".to_string()], None).unwrap_err();
        assert!(format!("{error:#}").contains("failed to read"), "{error:#}");
    }

    #[test]
    fn two_inputs_are_refused_before_any_read() {
        let error = run_lines(
            &["--json".to_string(), "x".to_string(), "--cards".to_string(), "y".to_string()],
            None,
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("name one input"), "{error:#}");
    }

    #[test]
    fn an_empty_card_list_prints_no_faults_line() {
        assert_eq!(
            run_lines(&["--cards".to_string(), String::new()], None).unwrap(),
            ["no Cards to check", "faults: 0"]
        );
    }


    /// A restatement entry is navigation with its own checks (§4.5, D086): it takes no claim-title
    /// (I1) or Idea-size (I2) rule, and its title is no duplicate-title candidate (I6), while the
    /// source line (I3) and the Link reason (L2) are checked as for any other Card.
    #[test]
    fn a_restatement_entry_is_navigation_with_its_own_source_and_link_checks() {
        let entry = json!({
            "address": "12/1|a", "category": "restatement-entry", "workspace": "agent", "tree": "12",
            "parent": "12/0", "book": "book",
            "title": "斯卢茨基分解的入口",
            "body": "## 同述入口\n\n- [[12/2]] 定义。\n\n来源：[[book]] §2.1",
            "links": ["12/2", "book"],
        });
        let idea = json!({
            "address": "12/3", "category": "idea", "workspace": "agent", "tree": "12",
            "parent": "12/0", "book": "book",
            "title": "斯卢茨基分解把两种效应分开", "body": "斯卢茨基分解把替代效应与收入效应分开，二者相加等于总效应。\n\n来源：[[book]] §2.1",
            "links": ["book"],
        });
        let bundle = json!({
            "cards": [entry, idea],
            "context": { "complete": true, "titles": [
                // An entry title is no duplicate-title candidate for a substantive Idea.
                { "address": "13/1|a", "title": "斯卢茨基分解把两种效应分开", "workspace": "agent", "restatement": true },
                { "address": "13/1|b", "title": "斯卢茨基分解把两种效应分开", "workspace": "agent" }
            ] }
        });
        let lines = run_json(&bundle, "", Limits::default(), false, "");
        for rule in ["I1", "I2", "I4"] {
            assert!(
                !of_rule(&lines, rule)
                    .iter()
                    .any(|line| line.starts_with("12/1|a ")),
                "an entry takes no {rule}: {lines:#?}"
            );
        }
        // The navigation Link of the entry section is no semantic Link: no L1 and no L2 for it,
        // while I3 and L3 still apply to the entry.
        assert!(
            !of_rule(&lines, "L1")
                .iter()
                .any(|line| line.starts_with("12/1|a "))
                && !of_rule(&lines, "L2")
                    .iter()
                    .any(|line| line.starts_with("12/1|a ")),
            "the entry section's Link takes no L1/L2: {lines:#?}"
        );
        assert!(
            !of_rule(&lines, "I3")
                .iter()
                .any(|line| line.starts_with("12/1|a ")),
            "the entry's source line names its book: {lines:#?}"
        );
        // I6 names the substantive title row, never the entry's title row.
        let i6 = of_rule(&lines, "I6");
        assert!(
            i6.iter().any(|line| line.contains("[[13/1|b]]")),
            "the substantive title is still a candidate: {lines:#?}"
        );
        assert!(
            !i6.iter().any(|line| line.contains("[[13/1|a]]")),
            "an entry title is no duplicate-title candidate: {lines:#?}"
        );
        // A source line that names no Link of the book is still I3, and a Link with no reason is L2.
        let missing = json!({
            "address": "12/1|b", "category": "restatement-entry", "workspace": "agent", "tree": "12",
            "parent": "12/0", "book": "book", "title": "另一个入口",
            "body": "## 同述入口\n\n- [[12/2]] 见上。\n", "links": ["12/2"],
        });
        let lines = run_json(&json!([missing]), "", Limits::default(), false, "");
        assert_eq!(
            of_rule(&lines, "I3"),
            ["12/1|b I3 no source line: no Link to [[book]] or one of its anchors"],
            "{lines:#?}"
        );
        assert!(
            of_rule(&lines, "L2").is_empty(),
            "the section's own Link takes no L2: {lines:#?}"
        );
        // The entry section's own Link is navigation: it needs no Relation kind, while a Link
        // outside the section is still checked (L1 and L2).
        let navigation = json!({
            "address": "12/1|d", "category": "restatement-entry", "workspace": "agent", "tree": "12",
            "parent": "12/0", "book": "book", "title": "入口卡",
            "body": "本卡给出 [[12/2]] 的一个推论：价格不变时两项效应都为零。\n\n## 同述入口\n\n- [[12/2]] 见上。\n\n来源：[[book]] §2.1",
            "links": ["12/2", "book"], "kinds": {},
        });
        let lines = run_json(&json!([navigation]), "", Limits::default(), false, "");
        assert!(
            of_rule(&lines, "L1").iter().any(|line| line.starts_with("12/1|d L1 ")),
            "a Link outside the entry section keeps L1: {lines:#?}"
        );
        assert!(
            !of_rule(&lines, "L2")
                .iter()
                .any(|line| line.contains("见上")),
            "the entry section's own Link takes no L2: {lines:#?}"
        );        // The role is derived, never stored: the same body under an `idea` category is a claim.
        let claim = json!({
            "address": "12/1|c", "category": "idea", "workspace": "agent", "tree": "12",
            "parent": "12/0", "book": "book", "title": "入口",
            "body": "## 同述入口\n\n- [[12/2]] 定义。\n", "links": ["12/2", "book"],
        });
        let lines = run_json(&json!([claim]), "", Limits::default(), false, "");
        assert!(
            of_rule(&lines, "I1").iter().any(|line| line.starts_with("12/1|c I1 ")),
            "a claim with a short title keeps I1: {lines:#?}"
        );
    }

    /// The calibration review records the checker that produced its lines, so the
    /// binary states its own version rather than being identified by a path.
    #[test]
    fn the_checker_states_its_version() {
        assert_eq!(version(), format!("zt-check {}", env!("CARGO_PKG_VERSION")));
        // Any other argument set is still a check, never a version answer.
        assert!(run_lines(&["--version".to_string(), "--json".to_string()], None).is_err());
    }

    /// S02-AC02/US005: the bundle carries the old authored version, so a fault
    /// both versions carry is reported as legacy advice and does not count.
    #[test]
    fn the_before_bundle_keeps_a_retained_fault_as_advisory() {
        let bundle = json!({
            "cards": [{
                "address": "K/1", "title": "均衡稳定", "body": "甲；乙。",
                "before": { "title": "均衡稳定", "body": "甲；乙。" }
            }]
        });
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            ["K/1 R3 (advisory) 甲；乙。", "faults: 0"]
        );
    }

    /// S02-AC03: one retained occurrence does not excuse a second copy of the
    /// same faulty sentence; the duplicate keeps its blocking severity.
    #[test]
    fn a_second_copy_of_a_faulty_sentence_blocks_in_the_before_bundle() {
        let bundle = json!({
            "cards": [{
                "address": "K/1", "title": "均衡稳定", "body": "甲；乙。\n\n丙；丁。",
                "before": { "title": "均衡稳定", "body": "甲；乙。" }
            }]
        });
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            [
                "K/1 R3 (advisory) 甲；乙。",
                "K/1 R3 丙；丁。",
                "faults: 1",
            ]
        );
    }

    /// S02-AC05/US007: a Card retyped from Idea to Event must satisfy the Event
    /// format, even though the authored body did not change.
    #[test]
    fn a_retyped_card_must_satisfy_the_newly_applicable_event_rules() {
        let bundle = json!({
            "cards": [{
                "address": "K/3|a", "category": "event",
                "title": "通用汽车收购费雪车身公司", "body": "通用汽车收购了费雪车身公司。",
                "before": {
                    "category": "idea",
                    "title": "通用汽车收购费雪车身公司", "body": "通用汽车收购了费雪车身公司。"
                }
            }]
        });
        let lines = run_json(&bundle, "", Limits::default(), false, "");
        assert_eq!(
            of_rule(&lines, "E1"),
            ["K/3|a E1 no date in the title: 通用汽车收购费雪车身公司"]
        );
        assert_eq!(of_rule(&lines, "E2").len(), 1, "{lines:#?}");
        assert_eq!(lines.last().map(String::as_str), Some("faults: 2"));
    }

    /// S02-AC05: promoting a concept model to a formal one makes the formal
    /// Derivation rules newly applicable; old membership in a concept model does
    /// not grandfather the sections the formal part must now carry.
    #[test]
    fn a_concept_to_formal_change_blocks_the_newly_relevant_model_rules() {
        let bundle = json!({
            "cards": [{
                "address": "K/9/1|a", "category": "part", "facet": "推导", "level": "formal",
                "title": "推导", "body": "**思路**\n\n一个想法。",
                "before": {
                    "category": "part", "facet": "推导", "level": "concept",
                    "title": "推导", "body": "**思路**\n\n一个想法。"
                }
            }]
        });
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            [
                "K/9/1|a R15 sections 思路; want 思路, 起点, 步骤, 结果, 解读",
                "faults: 1",
            ]
        );
        // The same Card and body already formal on both sides keeps the fault as advice.
        let retained = json!({
            "cards": [{
                "address": "K/9/1|a", "category": "part", "facet": "推导", "level": "formal",
                "title": "推导", "body": "**思路**\n\n一个想法。",
                "before": {
                    "category": "part", "facet": "推导", "level": "formal",
                    "title": "推导", "body": "**思路**\n\n一个想法。"
                }
            }]
        });
        assert_eq!(
            run_json(&retained, "", Limits::default(), false, ""),
            [
                "K/9/1|a R15 (advisory) sections 思路; want 思路, 起点, 步骤, 结果, 解读",
                "faults: 0",
            ]
        );
    }

    /// S02-AC05/R0146: a role change compares only rules that still apply. A
    /// regular Card promoted to a Model part must meet the part size rule even
    /// though its body did not change; the reverse change drops the rule instead
    /// of inheriting it, and a facet change between two part roles keeps the size
    /// fault that still means the same thing as advice.
    #[test]
    fn a_role_change_grandfathers_only_the_rules_that_still_apply() {
        let long = |sentences: usize| {
            (1..=sentences)
                .map(|n| format!("第 {n} 句说明推理。"))
                .collect::<String>()
        };
        let promoted = json!({ "cards": [{
            "address": "K/17|a", "category": "part", "facet": "设定", "title": "设定", "body": long(25),
            "before": { "address": "K/17|a", "category": "idea", "title": "设定", "body": long(25) }
        }]});
        assert_eq!(
            run_json(&promoted, "", Limits::default(), false, ""),
            [
                "K/17|a R13 (25 sentences > 24) split the part into two or more parts",
                "faults: 1",
            ]
        );
        let demoted = json!({ "cards": [{
            "address": "K/17|b", "category": "idea", "title": "均衡稳定提高社会福利", "body": long(25),
            "before": { "address": "K/17|b", "category": "part", "facet": "设定", "title": "设定", "body": long(25) }
        }]});
        assert_eq!(
            run_json(&demoted, "", Limits::default(), false, ""),
            ["faults: 0"]
        );
        let refaceted = json!({ "cards": [{
            "address": "K/17|c", "category": "part", "facet": "设定", "title": "设定", "body": long(25),
            "before": {
                "address": "K/17|c", "category": "part", "facet": "推导：参与约束",
                "title": "推导：参与约束", "body": long(25)
            }
        }]});
        assert_eq!(
            run_json(&refaceted, "", Limits::default(), false, "formal"),
            [
                "K/17|c R13 (advisory) (25 sentences > 24) split the part into two or more parts",
                "faults: 0",
            ]
        );
    }

    /// S02-AC03: moving an unchanged faulty sentence or paragraph within the body
    /// keeps its semantic identity, so the retained fault stays advice.
    #[test]
    fn moving_a_faulty_paragraph_keeps_its_legacy_advice() {
        let bundle = json!({ "cards": [{
            "address": "K/18|a", "title": "均衡稳定提高社会福利",
            "body": "新的一段说明背景。\n\n甲；乙。",
            "before": {
                "address": "K/18|a", "title": "均衡稳定提高社会福利",
                "body": "甲；乙。\n\n新的一段说明背景。"
            }
        }]});
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            ["K/18|a R3 (advisory) 甲；乙。", "faults: 0"]
        );
    }

    /// S02-AC03/AC04: two long sentences that clip to the same prefix stay
    /// distinct occurrences, so a changed fragment that still faults blocks and
    /// never hides behind the old clipped line.
    #[test]
    fn a_changed_long_fragment_sharing_the_clipped_prefix_is_a_new_fault() {
        let head = "甲".repeat(80);
        let bundle = json!({ "cards": [{
            "address": "K/18|b", "title": "均衡稳定提高社会福利",
            "body": format!("{head}丙。"),
            "before": {
                "address": "K/18|b", "title": "均衡稳定提高社会福利",
                "body": format!("{head}乙。")
            }
        }]});
        let lines = run_json(&bundle, "", Limits::default(), false, "");
        assert_eq!(lines.len(), 2, "{lines:#?}");
        assert!(lines[0].starts_with("K/18|b R2 ("), "{}", lines[0]);
        assert!(lines[0].ends_with('…'), "the familiar line is clipped: {}", lines[0]);
        assert_eq!(lines[1], "faults: 1");
    }

    /// S02-AC02: the multiset is per Card. One Card's old occurrence never
    /// excuses a duplicate on another Card that carries the same sentence.
    #[test]
    fn the_ratchet_never_consumes_another_cards_old_occurrence() {
        let bundle = json!({ "cards": [
            { "address": "K/19|a", "title": "均衡稳定提高社会福利", "body": "甲；乙。",
              "before": { "address": "K/19|a", "title": "均衡稳定提高社会福利", "body": "甲；乙。" } },
            { "address": "K/19|b", "title": "均衡稳定提高收入", "body": "甲；乙。\n\n起头说明。甲；乙。",
              "before": { "address": "K/19|b", "title": "均衡稳定提高收入", "body": "甲；乙。" } }
        ]});
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            [
                "K/19|a R3 (advisory) 甲；乙。",
                "K/19|b R3 (advisory) 甲；乙。",
                "K/19|b R3 甲；乙。",
                "faults: 1",
            ]
        );
    }

    /// S02-AC06: a new Card in a bundle has no legacy allowance; it blocks beside
    /// a retained fault from an edited Card. An explicit `before: null` is a new
    /// Card too.
    #[test]
    fn a_new_card_in_the_bundle_has_no_legacy_allowance() {
        let bundle = json!({
            "cards": [
                { "address": "K/1", "title": "均衡稳定", "body": "甲；乙。",
                  "before": { "title": "均衡稳定", "body": "甲；乙。" } },
                { "address": "K/2", "title": "均衡唯一", "body": "丙；丁。" },
                { "address": "K/3", "title": "均衡稳定提高收入", "body": "戊；己。", "before": null }
            ]
        });
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            [
                "K/1 R3 (advisory) 甲；乙。",
                "K/2 R3 丙；丁。",
                "K/3 R3 戊；己。",
                "faults: 2",
            ]
        );
    }

    /// S02-AC03: an unchanged fault survives the Card's own address change, so a
    /// move does not make prose rules newly blocking (design 6.3, R0149).
    #[test]
    fn a_moved_card_keeps_its_unchanged_fault_as_advice() {
        let bundle = json!({
            "cards": [{
                "address": "K/8|b", "title": "均衡稳定", "body": "甲；乙。",
                "before": { "address": "K/8|a", "title": "均衡稳定", "body": "甲；乙。" }
            }]
        });
        assert_eq!(
            run_json(&bundle, "", Limits::default(), false, ""),
            ["K/8|b R3 (advisory) 甲；乙。", "faults: 0"]
        );
    }

    /// S02-AC07: the ratchet saves no baseline. Both versions are checked by the
    /// current core on every run, so repeated runs agree and a rule-version
    /// change needs no migration of stored fault records.
    #[test]
    fn the_ratchet_keeps_no_saved_baseline() {
        let bundle = json!({
            "cards": [{
                "address": "K/1", "title": "均衡稳定", "body": "甲；乙。",
                "before": { "title": "均衡稳定", "body": "甲；乙。" }
            }]
        });
        let first = check_json(&bundle.to_string(), "", Limits::default(), false, "").unwrap();
        let again = check_json(&bundle.to_string(), "", Limits::default(), false, "").unwrap();
        assert_eq!(first, again);
        // A bundle with no `before` keeps the existing count of every printed line.
        let plain = json!({ "cards": [{ "address": "K/1", "title": "均衡稳定", "body": "甲；乙。" }] });
        assert_eq!(
            check_json(&plain.to_string(), "", Limits::default(), false, "").unwrap(),
            (vec!["K/1 R3 甲；乙。".to_string()], 1)
        );
        let advisory = json!({ "cards": [{ "address": "K/1", "title": "税", "category": "anchor" }] });
        assert_eq!(
            check_json(&advisory.to_string(), "", Limits::default(), false, "")
                .unwrap()
                .1,
            0,
            "the coordinated switch counts blocking diagnostics only (S06, R0187)"
        );
    }

    /// A `before` that is not an entry cannot stand for an authored version.
    #[test]
    fn a_before_that_is_not_an_entry_is_refused() {
        let bundle = json!({ "cards": [{ "address": "K/1", "title": "均衡稳定", "body": "甲；乙。", "before": "old" }] });
        let error = check_json(&bundle.to_string(), "", Limits::default(), false, "").unwrap_err();
        assert!(format!("{error:#}").contains("before"), "{error:#}");
    }

    /// S02-AC04: a size fault's identity is the measured value and the limit. An
    /// unchanged measurement is inherited; making an oversized part larger is a
    /// new fault and blocks.
    #[test]
    fn a_larger_size_fault_is_new_while_the_same_measurement_is_inherited() {
        let part = |sentences: usize| {
            (1..=sentences)
                .map(|n| format!("第 {n} 句说明这一步。"))
                .collect::<String>()
        };
        let bundle = |before: usize, proposed: usize| {
            json!({ "cards": [{
                "address": "K/6|a", "facet": "设定", "title": "设定", "body": part(proposed),
                "before": { "address": "K/6|a", "facet": "设定", "title": "设定", "body": part(before) }
            }]})
        };
        assert_eq!(
            run_json(&bundle(25, 26), "", Limits::default(), false, ""),
            [
                "K/6|a R13 (26 sentences > 24) split the part into two or more parts",
                "faults: 1",
            ]
        );
        assert_eq!(
            run_json(&bundle(25, 25), "", Limits::default(), false, ""),
            [
                "K/6|a R13 (advisory) (25 sentences > 24) split the part into two or more parts",
                "faults: 0",
            ]
        );
    }

    /// S02-AC04: a missing-label fault's identity is the missing-label set, so a
    /// wider set is another requirement even when the old fault is still present.
    #[test]
    fn a_wider_missing_label_set_is_a_new_event_fault() {
        let body = |labels: &str| format!("时间：1999 年。\n地点：上海。\n{labels}");
        let bundle = |before: &str, proposed: &str| {
            json!({ "cards": [{
                "address": "K/7|a", "category": "event", "title": "1999 年的一笔交易",
                "body": body(proposed),
                "before": {
                    "category": "event", "title": "1999 年的一笔交易", "body": body(before)
                }
            }]})
        };
        assert_eq!(
            run_json(
                &bundle("参与者：甲。\n经过：双方签约。", "经过：双方签约。"),
                "",
                Limits::default(),
                false,
                ""
            ),
            ["K/7|a E2 missing labels: 参与者、来源", "faults: 1"]
        );
        // The same missing set, after an edit elsewhere in the body, stays advice.
        assert_eq!(
            run_json(
                &bundle("参与者：甲。\n经过：双方签约。", "参与者：甲。\n经过：双方签约并交割。"),
                "",
                Limits::default(),
                false,
                ""
            ),
            ["K/7|a E2 (advisory) missing labels: 来源", "faults: 0"]
        );
    }

    // --- S06 (#148): the exact draft, the Workspace, and the published status -------------------

    fn draft(raw: &Value, options: &Options) -> DraftOutcome {
        check_draft(&raw.to_string(), InputKind::Draft, options).expect("a valid draft")
    }

    fn all_families() -> Vec<String> {
        crate::contract::FAMILIES
            .iter()
            .map(|family| family.to_string())
            .collect()
    }

    /// S06-AC01/AC02: a draft names the exact Card text and its type, and an
    /// address the caller cannot know yet stays provisional (R0195).
    #[test]
    fn a_draft_checks_the_exact_text_and_type_of_each_candidate() {
        let raw = json!({
            "workspace": "agent",
            "cards": [
                { "address": "K/14", "type": "idea", "text": "# 税负落在买方\n\n甲；乙。" },
                { "type": "event", "text": "# 通用汽车收购费雪车身公司\n\n时间：1999 年。\n地点：上海。\n参与者：甲。\n经过：双方签约。\n来源：[[K]]" }
            ]
        });
        let outcome = draft(&raw, &Options::default());
        assert_eq!(
            outcome.report.lines(),
            [
                "K/14 R3 甲；乙。",
                "K/14 I1 (advisory) the title states no claim: 税负落在买方",
                "K/14 I2 (4 characters < 40) merge candidate",
                "draft:2 E1 no date in the title: 通用汽车收购费雪车身公司",
            ]
        );
        // The default bundle declares the envelope and the local checks; the rest
        // stay explicitly missing rather than passing by omission (US021).
        assert_eq!(outcome.missing, ["graph", "placement", "policy"]);
        assert!(
            outcome
                .reasons
                .iter()
                .any(|reason| reason.contains("service preview")),
            "the missing placement names the one way to resolve it: {:?}",
            outcome.reasons
        );
        assert!(outcome.contract.archive.is_none(), "a draft has no archive");
        assert_eq!(outcome.workspace, "agent", "a draft defaults to the agent Workspace");
        assert_eq!(outcome.report.blockers, 3, "R3, I2 and E1 block; I1 is advice");
    }

    /// S09-AC08: a rendered Term draft goes through the same T rules in the exact-draft bundle,
    /// and an absent basis is the T5 fault the live gate also refuses.
    #[test]
    fn a_term_draft_checks_its_rendered_text_with_the_t_rules() {
        let rows = vec!["均衡".to_string(), "弹性".to_string()];
        let draft_json = json!({
            "term": "均衡", "category": "math", "first_defined": "§1.1",
            "explanation": ["均衡是双方都不改变选择的状态。", "本书用它说明市场的稳定点。", "均衡不等于最优。"],
            "book_definition": { "text": ["§1.1 把均衡定义为一个不动点。"], "section": "§1.1", "quote": "" },
            "hypotheses": [{ "id": "H1", "text": "策略集是紧凸集。" }],
            "definition": { "formula": "x^* \\in \\arg\\max_{x} u(x) \\tag{T1}", "reading": ["$x^*$ 是没有人愿意偏离的策略。"] },
            "symbols": [{ "symbol": "$x^*$", "meaning": "均衡策略", "type": "紧凸集", "auxiliary": false }],
            "equivalent_forms": [{ "formula": "u(x^*)\\ge u(x)", "reason": "由 (T1) 直接得到。" }],
            "derivations": [{
                "claim": "均衡是纳什均衡",
                "steps": [{ "text": "起点是定义 (T1)。", "basis": "定义 (T1)", "formula": "x^*=x" }],
                "result": "均衡是纳什均衡。"
            }],
            "limits": [{ "case": "无", "text": "本定义没有需要说明的极限情形。", "formula": "" }],
            "example": ["取 $u(x)=-x^2$。"],
            "intuition": ["没有人愿意单方面偏离。", "均衡是相互一致的选择。"],
            "distinctions": [{ "term": "弹性", "text": "弹性度量反应程度。" }],
            "misreadings": ["均衡不是最优。"],
            "role_in_book": ["本书第一章用均衡定义市场结果。"]
        });
        let parsed = crate::term::parse_draft(&draft_json, &rows).expect("a valid draft");
        let rendered = crate::term::render(
            &parsed,
            &crate::text::TermRow {
                term: "均衡".to_string(),
                avoid: vec!["平衡".to_string()],
                meaning: "双方都不改变策略".to_string(),
                defined: "§1.1".to_string(),
            },
            "K",
            "K/1|a|a",
            &Limits::default(),
        )
        .expect("renders");
        let faulty = rendered.head.body.replace("依据：定义 (T1)", "依据：");
        let raw = json!({
            "workspace": "agent",
            "rule_version": crate::contract::RULE_VERSION,
            "cards": [{
                "address": "K/1|a|a",
                "type": "term",
                "term": "均衡",
                "term_role": "card",
                "term_rows": rows,
                "text": format!("# {}\n\n{}", rendered.head.title, faulty),
            }]
        });
        let outcome = draft(&raw, &Options::default());
        let t5 = outcome
            .report
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.rule == "T5")
            .collect::<Vec<_>>();
        assert_eq!(t5.len(), 1, "{:#?}", outcome.report.diagnostics);
        assert_eq!(t5[0].fault, "missing_basis");
    }

    /// S06-AC02/AC07: a bundle that declares every family and binds the built-in
    /// policy is a complete evaluation; its verdict follows its blockers.
    #[test]
    fn a_draft_that_declares_every_family_and_binds_the_policy_is_complete() {
        let policy_hash = crate::contract::Contract::built_in(&Limits::default()).policy_hash;
        let raw = json!({
            "rule_version": crate::contract::RULE_VERSION,
            "policy_hash": policy_hash,
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n甲；乙。" }],
            "context": {
                "cards": [{ "address": "K/2", "title": "另一张卡", "workspace": "agent" }],
                "complete_for": all_families(),
            }
        });
        let outcome = draft(&raw, &Options::default());
        assert!(outcome.missing.is_empty(), "{:?}", outcome.missing);
        assert!(outcome.reasons.is_empty(), "{:?}", outcome.reasons);
        assert_eq!(outcome.report.blockers, 1);
    }

    /// S06-AC05: a declared family the bundle's own facts do not back is not
    /// complete: a graph declaration without a context, and a policy declaration
    /// without the matching policy hash, stay missing.
    #[test]
    fn a_declared_family_without_its_facts_stays_incomplete() {
        let raw = json!({
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n只此一句。" }],
            "context": { "complete_for": all_families() }
        });
        let outcome = draft(&raw, &Options::default());
        assert_eq!(outcome.missing, ["graph", "policy"]);
        assert!(
            outcome.reasons.iter().any(|reason| reason.contains("complete Workspace context")),
            "{:?}",
            outcome.reasons
        );
        assert!(
            outcome.reasons.iter().any(|reason| reason.contains("policy hash")),
            "{:?}",
            outcome.reasons
        );

        // A policy hash other than the built-in one is a different policy, not a pass.
        let raw = json!({
            "policy_hash": "0".repeat(64),
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n只此一句。" }],
            "context": { "complete_for": ["envelope", "local", "policy"] }
        });
        let outcome = draft(&raw, &Options::default());
        assert_eq!(outcome.missing, ["graph", "placement", "policy"]);
    }

    /// S06-AC05: a stale rule binding is refused, never reported as a pass (R0206).
    #[test]
    fn a_stale_rule_version_in_the_bundle_is_refused() {
        let raw = json!({
            "rule_version": "0",
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n只此一句。" }]
        });
        let error = check_draft(&raw.to_string(), InputKind::Draft, &Options::default())
            .expect_err("a stale rule version is refused");
        assert!(
            format!("{error:#}").contains("stale check contract"),
            "{error:#}"
        );
    }

    /// S06-AC01: an unknown check family and an unknown draft type are invalid
    /// invocations, never a silently narrower or broader check.
    #[test]
    fn an_unknown_family_or_type_is_refused() {
        let raw = json!({
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n只此一句。" }],
            "context": { "complete_for": ["everything"] }
        });
        let error = check_draft(&raw.to_string(), InputKind::Draft, &Options::default())
            .expect_err("an unknown family is refused");
        assert!(format!("{error:#}").contains("unknown check family"), "{error:#}");

        let raw = json!({ "cards": [{ "address": "K/1", "type": "chapter", "text": "# 标题\n\n正文。" }] });
        let error = check_draft(&raw.to_string(), InputKind::Draft, &Options::default())
            .expect_err("an unknown type is refused");
        assert!(format!("{error:#}").contains("unknown draft type"), "{error:#}");
    }

    /// S06-AC01/AC02: a draft's text must carry the envelope title, and its type
    /// is named once.
    #[test]
    fn a_draft_without_a_title_or_with_two_types_is_refused() {
        let raw = json!({ "cards": [{ "address": "K/1", "text": "没有标题的正文。" }] });
        let error = check_draft(&raw.to_string(), InputKind::Draft, &Options::default())
            .expect_err("a text without a title is refused");
        assert!(format!("{error:#}").contains("open with `# <title>`"), "{error:#}");

        let raw = json!({
            "cards": [{ "address": "K/1", "type": "event", "category": "idea", "text": "# 标题\n\n正文。" }]
        });
        let error = check_draft(&raw.to_string(), InputKind::Draft, &Options::default())
            .expect_err("two types are refused");
        assert!(format!("{error:#}").contains("name its type once"), "{error:#}");
    }

    /// S06-AC03: a draft belongs to the agent Workspace by default, and the
    /// Workspace policy decides its severities. `--workspace human` cannot
    /// reclassify a draft that names its own Workspace.
    #[test]
    fn the_workspace_flag_decides_a_draft_under_that_workspaces_policy() {
        let long = (1..=25)
            .map(|n| format!("第 {n} 句说明这一步的推理。"))
            .collect::<String>();
        let raw = json!({ "cards": [{ "address": "K/1", "facet": "设定", "text": format!("# 设定\n\n{long}") }] });
        let agent = draft(&raw, &Options::default());
        assert_eq!(agent.workspace, "agent");
        assert_eq!(agent.report.blockers, 1, "R13 blocks in the agent Workspace");
        let human = draft(
            &raw,
            &Options {
                workspace: Some("human".to_string()),
                ..Options::default()
            },
        );
        assert_eq!(human.workspace, "human");
        assert_eq!(human.report.blockers, 0, "R13 advises in the human Workspace");
        assert!(
            human.report.lines()[0].contains("R13 (advisory)"),
            "{:?}",
            human.report.lines()
        );

        // The bundle's own Workspace wins, and a different flag is a refusal.
        let named = json!({ "workspace": "human", "cards": [] });
        let error = check_draft(
            &named.to_string(),
            InputKind::Draft,
            &Options {
                workspace: Some("agent".to_string()),
                ..Options::default()
            },
        )
        .expect_err("two Workspaces are refused");
        assert!(format!("{error:#}").contains("name one Workspace"), "{error:#}");
    }

    /// S06-AC01/AC07: the status document carries the verdict, the missing
    /// families, the counts, the contract, and the gate's own stage decision.
    #[test]
    fn the_status_document_names_the_verdict_and_the_contract() {
        let raw = json!({
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n甲；乙。" }]
        });
        let status = draft_run("draft_bundle", draft(&raw, &Options::default()));
        let document = status.status.to_json();
        assert_eq!(document["mode"], json!("draft_bundle"));
        assert_eq!(document["verdict"], json!("incomplete"));
        assert_eq!(document["complete"], json!(false));
        assert_eq!(document["missing"], json!(["graph", "placement", "policy"]));
        assert_eq!(document["blocking"], json!(1));
        assert_eq!(document["advisory"], json!(0));
        assert_eq!(document["policy_source"], json!("built_in"));
        assert_eq!(
            document["contract"]["rule_version"],
            json!(crate::contract::RULE_VERSION)
        );
        assert_eq!(document["contract"]["archive"], Value::Null);
        assert_eq!(document["gate"], Value::Null);
        assert_eq!(document["diagnostics"][0]["rule"], json!("R3"));
        assert_eq!(status.status.exit_code(), 2);
        assert_eq!(status.lines.last().map(String::as_str), Some("faults: 1"));
        assert_eq!(status.diagnostics.len(), 1);
        assert_eq!(status.diagnostics[0].to_json(), document["diagnostics"][0]);
        assert_eq!(
            status.evaluate_required(),
            RequiredEvaluation::LocalDraft { blocking: 1, advisory: 0 },
        );
    }

    #[test]
    fn required_evaluation_distinguishes_coverage_from_blocking_faults() {
        let options = Options::default();
        let raw = json!({
            "cards": [{ "address": "K/1", "text": "# 税负落在买方\n\n甲；乙。" }]
        });
        let mut local = draft_run("draft", draft(&raw, &options));
        local.status.missing.clear();
        assert!(local.status.complete());
        assert_eq!(
            local.evaluate_required(),
            RequiredEvaluation::LocalDraft { blocking: 1, advisory: 0 },
        );

        let served = Served {
            contract: crate::contract::Contract::built_in(&options.limits),
            revision: 0,
            identity: Value::Null,
        };
        let live = live_run(&served, Checked { diagnostics: local.diagnostics, ..Checked::default() }, &options);
        assert_eq!(live.diagnostics[0].rule, "R3");
        assert_eq!(
            live.evaluate_required(),
            RequiredEvaluation::Complete { blocking: 1, advisory: 0 },
        );

        let incomplete = unverified(&options, "archive policy unavailable");
        assert!(incomplete.diagnostics.is_empty());
        assert_eq!(
            incomplete.evaluate_required(),
            RequiredEvaluation::Incomplete {
                missing: vec!["contract".to_string()],
                reasons: vec!["archive policy unavailable".to_string()],
            },
        );
    }

    /// S06-AC07: the exit contract is the verdict's: 0 pass, 1 block, 2 incomplete.
    #[test]
    fn the_exit_contract_follows_the_verdict() {
        let status = |verdict, missing: Vec<String>| Status {
            mode: "live",
            verdict,
            missing,
            reasons: Vec::new(),
            blocking: 0,
            advisory: 0,
            workspace: String::new(),
            policy_source: "archive",
            contract: Value::Null,
            gate: Value::Null,
            diagnostics: Vec::new(),
        };
        assert_eq!(status("pass", Vec::new()).exit_code(), 0);
        assert_eq!(status("block", Vec::new()).exit_code(), 1);
        assert_eq!(status("incomplete", vec!["placement".to_string()]).exit_code(), 2);
    }

    /// S06-AC03: a live check refuses a Workspace flag that would reclassify a
    /// stored Card (R0186).
    #[test]
    fn a_live_workspace_flag_must_agree_with_every_stored_card() {
        let cards = vec![
            json!({ "address": "1/1", "workspace": "agent" }),
            json!({ "address": "0/1", "workspace": "human" }),
        ];
        assert!(workspace_gaps(&cards, "").is_empty());
        assert!(workspace_gaps(&cards, "agent").len() == 1);
        assert_eq!(
            workspace_gaps(&cards, "agent")[0],
            "`0/1` is a human Card; --workspace agent cannot reclassify a stored Card"
        );
        let agent_only = vec![json!({ "address": "1/1", "workspace": "agent" })];
        assert!(workspace_gaps(&agent_only, "agent").is_empty());
    }

    #[test]
    fn cards_dedup_keeps_first_spelling_case_and_input_order() {
        let first = ["K/20", "K/1\u{00ad}|a", "k/1|a", "K/3"];
        let mut addresses = [first.as_slice(), &["K/1|a", "K/20", "K/3", "K/4"]]
            .concat()
            .into_iter()
            .map(str::to_owned)
            .collect();
        dedup_card_addresses(&mut addresses);
        assert_eq!(addresses, [first.as_slice(), &["K/4"]].concat());
    }

    #[test]
    fn post_digest_cli_options_and_offline_charts_json_seam() {
        let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(Options::parse(&s(&["--model", "K/1|a", "--stage", "fold", "--premises"])).is_err());
        assert!(Options::parse(&s(&["--stage", "fold"])).is_err());
        assert!(Options::parse(&s(&["--model", "K/1|a", "--symbols"])).is_err());
        assert!(Options::parse(&s(&["--model", "K/1|a", "--stage", "fold", "--skip-shared"])).is_err());
        assert!(Options::parse(&s(&["--tree", "K", "--chapters", "K/1"])).is_err());
        assert!(Options::parse(&s(&["--model", "K/1|a", "--settings", "--format", "yaml"])).is_err());
        assert!(Options::parse(&s(&["--json", "a.json", "--format", "json"])).is_err());
        assert!(Options::parse(&s(&["--model", "K/1|a", "--format", "json"])).is_err());
        assert!(Options::parse(&s(&["--model", "K/1|a", "--stage", "fold", "--workspace", "agent"])).is_err());

        let ok1 = Options::parse(&s(&["--model", "K/1|a", "--stage", "final", "--format", "json"])).unwrap();
        assert!(ok1.format_json && ok1.stage == Some(crate::post_digest::stage::Stage::Final));
        let ok2 = Options::parse(&s(&["--model", "K/1|a", "--settings", "--symbols"])).unwrap();
        assert!(ok2.settings && ok2.symbols);
        let ok3 = Options::parse(&s(&["--draft-diff", "a.json", "b.json", "--chapters", "K/1,K/2"])).unwrap();
        assert_eq!(ok3.draft_diff, Some(("a.json".into(), "b.json".into())));
        let ok4 = Options::parse(&s(&["--tree", "K", "--snapshot", "s.json"])).unwrap();
        assert_eq!(ok4.tree.as_deref(), Some("K"));

        let tmp = std::env::temp_dir().join(format!("zt-check-charts-test-{}.json", std::process::id()));
        std::fs::write(
            &tmp,
            serde_json::json!({
                "head": "K/2|a",
                "figures": { "K/2|a|a": "<svg viewBox=\"0 0 800 100\"><text>e_R</text></svg>" },
                "intuitions": { "K/2|a|a": { "what": "说明；分号。", "why": "理由。", "how": "进入第 1 章。" } }
            })
            .to_string(),
        )
        .unwrap();
        let res = run(
            &s(&["--charts-json", tmp.to_str().unwrap(), "--format", "json"]),
            None,
        )
        .unwrap();
        let text_res = run(&s(&["--charts-json", tmp.to_str().unwrap()]), None).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(res.exit_code(), 1);
        let payload: Value = serde_json::from_str(&res.lines.join("\n")).unwrap();
        assert_eq!(payload["ok"], false);
        let fault_count = payload["faults"].as_array().unwrap().len();
        assert!(fault_count >= 3);
        for result in [&res, &text_res] {
            assert_eq!(result.status.blocking, fault_count);
            assert_eq!(result.diagnostics.len(), fault_count);
            assert_eq!(result.status.diagnostics.len(), fault_count);
            for (diagnostic, row) in result.diagnostics.iter().zip(payload["faults"].as_array().unwrap()) {
                assert_eq!(diagnostic.severity, Severity::Block);
                assert_eq!(diagnostic.address, row["card"].as_str().unwrap());
                assert_eq!(diagnostic.fault, row["rule"].as_str().unwrap());
            }
        }

        // P0-6: unused legacy flags rejected on post-digest modes.
        assert!(Options::parse(&s(&["--model", "K/1|a", "--stage", "fold", "--require-explain"])).is_err());
        assert!(Options::parse(&s(&["--model", "K/1|a", "--settings", "--max-sentences", "20"])).is_err());
        assert!(Options::parse(&s(&["--tree", "K", "--level", "formal"])).is_err());

        // P0-6: --report aliasing any input file must be rejected before writing.
        let inp = std::env::temp_dir().join(format!("zt-check-alias-{}.json", std::process::id()));
        std::fs::write(&inp, r#"{"figures": {}}"#).unwrap();
        let inp_s = inp.to_str().unwrap();
        let err = Options::parse(&s(&["--charts-json", inp_s, "--report", inp_s])).unwrap_err();
        assert!(format!("{err:#}").contains("cannot overwrite input"), "{err:#}");
        let err_dd = Options::parse(&s(&["--draft-diff", inp_s, "other.json", "--report", inp_s])).unwrap_err();
        assert!(format!("{err_dd:#}").contains("cannot overwrite input"), "{err_dd:#}");
        // Atomic write_status publishes cleanly and refuses a directory target.
        let report_out = std::env::temp_dir().join(format!("zt-check-report-{}.json", std::process::id()));
        write_status(report_out.to_str().unwrap(), &res.status).unwrap();
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&report_out).unwrap()).unwrap();
        assert_eq!(written["blocking"], fault_count);
        assert!(write_status(std::env::temp_dir().to_str().unwrap(), &res.status).is_err());
        let _ = std::fs::remove_file(&inp);
        let _ = std::fs::remove_file(&report_out);
    }

    #[test]
    fn archive_check_cache_keys_on_identity_and_revision() {
        let mut cache = ArchiveCheckCache::default();
        let id_a = json!({"id": "aaa", "path": "D:/a"});
        let id_b = json!({"id": "bbb", "path": "D:/a"});
        assert!(!cache.matches(&id_a, 42));

        cache.identity = id_a.clone();
        cache.revision = 42;
        cache.valid = true;
        assert!(cache.matches(&id_a, 42));
        // Null identity never hits
        assert!(!cache.matches(&Value::Null, 42));
        // Re-seed and verify different identity at same revision misses and invalidates
        cache.identity = id_a.clone();
        cache.revision = 42;
        cache.valid = true;
        cache.has_full_titles = true;
        cache.scoped_trees.insert("K".to_string(), (true, 7));
        cache.register_parts = Some(HashSet::new());
        assert!(!cache.matches(&id_b, 42));
        assert!(!cache.valid, "identity mismatch must invalidate cache");
        assert!(!cache.has_full_titles && cache.scoped_trees.is_empty() && cache.register_parts.is_none());
        // Different revision at same identity misses and invalidates
        cache.identity = id_a.clone();
        cache.revision = 42;
        cache.valid = true;
        cache.scoped_trees.insert("K".to_string(), (true, 7));
        cache.register_parts = Some(HashSet::new());
        assert!(!cache.matches(&id_a, 43));
        assert!(!cache.valid, "revision mismatch must invalidate cache");
        assert!(cache.scoped_trees.is_empty() && cache.register_parts.is_none());
    }
}
