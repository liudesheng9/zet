//! Tree operations inside the caller's transaction: the one executor behind the structural items of
//! `apply_batch` (S3, #231) and the span, outline, reorder and relink tools (S4 #232, S5 #233). Each operation plans one Location mapping (and, for a delete, one delete
//! set) under the same `Access`, Link-rewrite and Lock rules as the single tools, applies it, and
//! gathers what it touched into a shared `link_index::Changes`, which the caller refreshes once.

use anyhow::{Context, Result, bail};
use rusqlite::Connection;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::link::{LinkBody, LinkForm};
use crate::link_index::Changes;
use crate::place::Target;
use crate::tree_lock::Change;
use crate::{Access, Card, DeletePlan, DeleteScope, MovePlan};

/// The tools a batch treats as tree operations: they rename, delete or re-point Cards.
pub(crate) const TOOLS: [&str; 9] = [
    "move_card",
    "insert_card",
    "delete_card",
    "move_span",
    "delete_span",
    "indent",
    "outdent",
    "reorder",
    "relink",
];

/// The confirmation word a single tree tool's plan names; `relink` deletes and renames nothing, so
/// it applies at once.
pub(crate) fn confirmation(tool: &str) -> Option<&'static str> {
    match tool {
        "delete_card" | "delete_span" => Some("delete"),
        "insert_card" => Some("insert"),
        "relink" => None,
        _ => Some("move"),
    }
}

pub(crate) fn is_structural(tool: &str) -> bool {
    TOOLS.contains(&tool)
}

/// What one tree operation did, in the addresses current when it ran.
pub(crate) struct Applied {
    /// The Card the operation names afterwards: the moved Card, the new Card, or the deleted Card's
    /// old address.
    pub(crate) address: String,
    /// Every renamed filing address, old to new.
    pub(crate) mapping: BTreeMap<String, String>,
    pub(crate) deleted: BTreeSet<String>,
    /// The Card an insert made.
    pub(crate) created: Option<String>,
    pub(crate) rewritten: usize,
    /// Links from a staying Card to a deleted one that no `into` re-points: `(source, target)`.
    pub(crate) breaks: Vec<(String, String)>,
    pub(crate) lines: Vec<String>,
    pub(crate) accepted: crate::gate::Accepted,
    pub(crate) confirmation: Option<String>,
    pub(crate) surviving_parent: Option<String>,
    pub(crate) delete_state_hash: Option<String>,
    pub(crate) changed: bool,
    /// Surviving Cards that were created, moved, or rewritten, by identity and live address.
    pub(crate) changed_live_sources: Vec<(String, String)>,
    /// Identities recorded before deletion, retained for the shared `Applied` contract.
    #[allow(dead_code)]
    pub(crate) retired_ids: Vec<String>,
}

fn string(args: &Value, name: &str) -> Result<String> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .with_context(|| format!("missing string argument `{name}`"))
}

fn optional(args: &Value, name: &str) -> Option<String> {
    args.get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn filing_destination(conn: &Connection, field: &str, literal: &str) -> Result<String> {
    use crate::read::ReadTarget;

    match crate::read::resolve(conn, literal)? {
        ReadTarget::LiveCard { card, .. } => Ok(card.address),
        ReadTarget::SecondaryCoord { .. } => {
            bail!("`{field}` cannot name Secondary Coordinate `{literal}` in a move by Location")
        }
        ReadTarget::MissingCoord { .. } => {
            bail!("`{field}` cannot name Missing Coordinate `{literal}` in a move by Location")
        }
        ReadTarget::Missing { .. } => {
            bail!("`{field}` must name a live Filing Card: `{literal}` does not exist")
        }
    }
}

/// The place a moving Card goes, named by a Card: `before: X` takes X's place (X moves down);
/// `after: X` becomes X's Direct successor (X's old Direct successor and its chain move down);
/// `side_of: X` becomes X's next Side successor.
pub(crate) fn destination(conn: &Connection, args: &Value) -> Result<Target> {
    let mut named = ["before", "after", "side_of"]
        .into_iter()
        .filter_map(|field| optional(args, field).map(|literal| (field, literal)));
    let Some((field, literal)) = named.next() else {
        bail!("name the destination with `after`, `side_of` or `before`");
    };
    if named.next().is_some() {
        bail!("name exactly one destination with `after`, `side_of` or `before`");
    }
    let address = filing_destination(conn, field, &literal)?;
    if field == "before" {
        return Ok(Target::Before(address));
    }
    if crate::coord::is_handle(&address) {
        bail!("`{literal}` is filed in a Connection tree; use move_coordinate to move by Coordinate");
    }
    if field == "after" {
        let next = crate::direct_successor(&address)?;
        let locations = crate::place::tree_locations(conn, &[&address, &next])?;
        if locations.filing.contains(&next) {
            return Ok(Target::Before(next));
        }
        if locations.occupied.contains(&next) {
            bail!("`after` cannot place a Card at `{next}`: a Secondary or Missing Coordinate occupies it");
        }
        return Ok(Target::To(next));
    }

    let locations = crate::place::tree_locations(conn, &[&address])?;
    let next = crate::next_side_successor(conn, &address, &locations.occupied)?;
    // The helper takes exclusions. Append beyond the occupied Side slots as well.
    let last_occupied = locations
        .occupied
        .iter()
        .filter_map(|path| crate::immediate_side_label(path, &address))
        .map(|label| crate::side_label_to_number(&label))
        .max();
    Ok(Target::To(last_occupied.map_or(next, |slot| {
        format!("{address}|{}", crate::number_to_side_label(slot + 1))
    })))
}

/// Plan and apply one tree operation inside the caller's transaction.
pub(crate) fn apply_tx(
    root: &Path,
    conn: &Connection,
    access: Access,
    tool: &str,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    match tool {
        "move_card" => move_tx(conn, access, args, changes),
        "insert_card" => insert_tx(root, conn, access, args, changes),
        "delete_card" => delete_tx(conn, access, args, changes),
        "move_span" => {
            let from = string(args, "from")?;
            let through = optional(args, "through").unwrap_or_else(|| from.clone());
            let target = destination(conn, args)?;
            span_tx(conn, access, &from, &through, &target, changes)
        }
        "indent" | "outdent" => {
            let at = crate::load_card(conn, &string(args, "at")?)?.address;
            let through = optional(args, "through").unwrap_or_else(|| at.clone());
            let locations = crate::place::tree_locations(conn, &[&at])?;
            let target = if tool == "indent" {
                crate::place::indent_target(&locations.occupied, &at)?
            } else {
                crate::place::outdent_target(&locations.occupied, &at)?
            };
            span_tx(conn, access, &at, &through, &target, changes)
        }
        "delete_span" => delete_span_tx(conn, access, args, changes),
        "reorder" => reorder_tx(conn, access, args, changes),
        "relink" => relink_tx(conn, access, args, changes),
        other => bail!("`{other}` is not a tree operation"),
    }
}

/// Move the span `from` through `through` with its Side successors to `target` (S4, #232).
fn span_tx(
    conn: &Connection,
    access: Access,
    from: &str,
    through: &str,
    target: &Target,
    changes: &mut Changes,
) -> Result<Applied> {
    let card = crate::load_card(conn, from)?;
    access.ensure_writable(card.workspace)?;
    let plan = crate::place::span_plan(conn, &card.address, through, target)?;
    apply_move(conn, access, card.address, plan, changes)
}

/// Delete the span `from` through `through` with its Side successors; the rest of its chain moves
/// up into its place (S4, #232).
fn delete_span_tx(
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    let from = string(args, "from")?;
    let through = optional(args, "through").unwrap_or_else(|| from.clone());
    let card = crate::load_card(conn, &from)?;
    access.ensure_writable(card.workspace)?;
    let (plan, closes_chain) = crate::span_delete_plan(conn, &card.address, &through)?;
    let plan = match optional(args, "into") {
        Some(into) => plan.into(conn, &into)?,
        None => plan,
    };
    apply_delete(conn, access, card.address, plan, closes_chain, changes)
}

fn strings(value: &Value, name: &str) -> Result<Vec<String>> {
    value
        .as_array()
        .with_context(|| format!("`{name}` must be an array of addresses"))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .with_context(|| format!("every item of `{name}` must be an address"))
        })
        .collect()
}

/// Put a Card's Side successors, or the spans of the Direct chain after it, in a new order (S5, #233).
fn reorder_tx(
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    let parent = string(args, "parent")?;
    let card = crate::load_card(conn, &parent)?;
    access.ensure_writable(card.workspace)?;
    let locations = crate::place::tree_locations(conn, &[&card.address])?;
    let mapping = match (args.get("side"), args.get("direct")) {
        (Some(side), None) => crate::place::reorder_side(
            &locations.filing,
            &locations.occupied,
            &card.address,
            &strings(side, "side")?,
        )?,
        (None, Some(direct)) => {
            let spans = direct
                .as_array()
                .context("`direct` must be an array of [from, through] pairs")?
                .iter()
                .map(|pair| {
                    let pair = strings(pair, "direct")?;
                    match pair.as_slice() {
                        [from, through] => Ok((from.clone(), through.clone())),
                        [one] => Ok((one.clone(), one.clone())),
                        _ => bail!("each item of `direct` is [from, through] or [card]"),
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            crate::place::reorder_direct(
                &locations.filing,
                &locations.occupied,
                &card.address,
                &spans,
            )?
        }
        _ => bail!(
            "reorder takes exactly one of `side` (Side successors) or `direct` (spans of the Direct chain)"
        ),
    };
    if mapping.is_empty() {
        bail!("the Cards are already in this order; nothing moves");
    }
    let plan = crate::MovePlan {
        rewritten_links: crate::count_rewritten_links(conn, &mapping)?,
        mapping,
    };
    apply_move(conn, access, card.address, plan, changes)
}

/// Re-point authored Links from `from` to `to` without deleting anything (S5, #233): every source
/// that links `from`, or only the listed `sources`. A Term use keeps its label.
fn relink_tx(
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    let from = crate::load_card(conn, &string(args, "from")?)?.address;
    let to = crate::load_card(conn, &string(args, "to")?)?.address;
    if from == to {
        bail!("relink needs two different Cards");
    }
    if !crate::link_index::ready(conn) {
        bail!("relink reads the Link index; restart the service (`zt up`) to build it");
    }
    let mapping: BTreeMap<_, _> = crate::coord::spellings(conn, &from)?
        .into_iter()
        .map(|spelling| (spelling, to.clone()))
        .collect();
    let linking = crate::link_index::rewrite_sources(conn, mapping.keys())?;
    let selected = match args.get("sources") {
        None | Some(Value::Null) => linking.clone(),
        Some(listed) => {
            let mut selected = BTreeSet::new();
            for source in strings(listed, "sources")? {
                let address = crate::load_card(conn, &source)?.address;
                if !linking.contains(&address) {
                    bail!("`{source}` has no Link to `{from}`");
                }
                selected.insert(address);
            }
            selected
        }
    };
    if selected.is_empty() {
        bail!("no Card links `{from}`; nothing to relink");
    }
    let excluded = linking.difference(&selected).cloned().collect();
    crate::scope::ensure_rewrites_allowed(conn, &mapping, &excluded)?;
    let sources = capture_sources(conn, &selected)?;
    for source in &sources {
        access.ensure_writable(source.card.workspace)?;
        crate::tree_lock::ensure_unlocked(conn, Change::Edit(source.card.row_id))?;
    }
    ensure_term_redirect(conn, &sources, &mapping, &to)?;
    let mut lines = vec!["relink verification:".to_string()];
    let mut rewritten = 0;
    let mut changed_live_sources = Vec::with_capacity(sources.len());
    for source in sources {
        let address = &source.card.address;
        let count = LinkBody::for_rendering(&source.old_body)
            .occurrences()
            .iter()
            .filter(|link| mapping.contains_key(link.target))
            .count()
            + crate::link::chart_target_ranges(&source.old_body)
                .into_iter()
                .filter(|range| mapping.contains_key(&source.old_body[range.clone()]))
                .count();
        source.rewrite(conn, address, &mapping, changes)?;
        rewritten += count;
        lines.push(format!(
            "{address}: [[{from}]] -> [[{to}]] ({count} target(s))"
        ));
        changed_live_sources.push((source.card_id, source.card.address));
    }
    lines.push(format!("link macros rewritten: {rewritten}"));
    Ok(Applied {
        address: to,
        mapping: BTreeMap::new(),
        deleted: BTreeSet::new(),
        created: None,
        rewritten,
        breaks: Vec::new(),
        lines,
        accepted: crate::gate::Accepted::none(),
        confirmation: None,
        surviving_parent: None,
        delete_state_hash: None,
        changed: !changed_live_sources.is_empty(),
        changed_live_sources,
        retired_ids: Vec::new(),
    })
}

pub(crate) fn move_tx(
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    let at = string(args, "at")?;
    let card = crate::load_card(conn, &at)?;
    access.ensure_writable(card.workspace)?;
    let target = if let Some(to) = optional(args, "to") {
        if ["before", "after", "side_of"]
            .iter()
            .any(|name| optional(args, name).is_some())
        {
            bail!("`to` cannot be combined with `before`, `after` or `side_of`");
        }
        Target::To(to)
    } else {
        destination(conn, args)?
    };
    let alone = args.get("alone").and_then(Value::as_bool).unwrap_or(false);
    let plan = crate::place::move_plan(conn, &card.address, &target, alone)?;
    apply_move(conn, access, card.address, plan, changes)
}

fn apply_move(
    conn: &Connection,
    access: Access,
    address: String,
    plan: MovePlan,
    changes: &mut Changes,
) -> Result<Applied> {
    let mapping = crate::filing_link_mapping(conn, &plan.mapping)?;
    let changed_live_sources = filing_effects(conn, access, &mapping, &BTreeSet::new())?;
    crate::apply_location_mapping_tx(conn, &plan.mapping, changes)?;
    Ok(Applied {
        address: mapping.get(&address).cloned().unwrap_or(address),
        lines: crate::move_verification_lines(&plan),
        rewritten: plan.rewritten_links,
        mapping,
        deleted: BTreeSet::new(),
        created: None,
        breaks: Vec::new(),
        accepted: crate::gate::Accepted::none(),
        confirmation: Some("move".to_string()),
        surviving_parent: None,
        delete_state_hash: None,
        changed: !plan.mapping.is_empty(),
        changed_live_sources,
        retired_ids: Vec::new(),
    })
}

pub(crate) fn insert_tx(
    root: &Path,
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    let before = filing_destination(conn, "before", &string(args, "before")?)?;
    let card = crate::load_card(conn, &before)?;
    access.ensure_writable(card.workspace)?;
    let (meta, text) = crate::ops::insert_request(root, args)?;
    let plan = crate::place::insert_plan(conn, &card.address)?;
    let mapping = crate::filing_link_mapping(conn, &plan.mapping)?;
    let mut changed_live_sources = filing_effects(conn, access, &mapping, &BTreeSet::new())?;
    let accepted = crate::place::apply_insert_plan_into(conn, &plan, &meta, &text, changes)?;
    changed_live_sources.push((
        crate::coord::card_id_of(conn, &plan.location)?,
        plan.location.clone(),
    ));
    Ok(Applied {
        address: plan.location.clone(),
        lines: crate::place::insert_verification_lines(&plan),
        rewritten: plan.rewritten_links,
        created: Some(plan.location),
        mapping,
        deleted: BTreeSet::new(),
        breaks: Vec::new(),
        accepted,
        confirmation: Some("insert".to_string()),
        surviving_parent: None,
        delete_state_hash: None,
        changed: true,
        changed_live_sources,
        retired_ids: Vec::new(),
    })
}

pub(crate) fn delete_tx(
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
) -> Result<Applied> {
    let at = string(args, "at")?;
    let card = crate::load_card(conn, &at)?;
    access.ensure_writable(card.workspace)?;
    let plan = crate::delete_plan(conn, &card.address)?;
    let plan = match optional(args, "into") {
        Some(into) => plan.into(conn, &into)?,
        None => plan,
    };
    apply_delete(conn, access, card.address, plan, false, changes)
}

fn apply_delete(
    conn: &Connection,
    access: Access,
    address: String,
    mut plan: DeletePlan,
    closes_chain: bool,
    changes: &mut Changes,
) -> Result<Applied> {
    let original_parent = crate::parent_location(&address);
    plan.inbound = crate::delete_inbound(conn, &plan.delete_set)?;
    if closes_chain && plan.compaction_kept_out() {
        bail!(
            "{} Link(s) reach the span, and the Cards after it would take its place; pass `into` to re-point them to a Card that stays",
            plan.inbound.len()
        );
    }
    let mapping = crate::filing_link_mapping(conn, &plan.compaction())?;
    let mut changed_live_sources: BTreeSet<_> =
        filing_effects(conn, access, &mapping, &plan.delete_set)?
            .into_iter()
            .collect();
    let repoint = plan.repoint_mapping();
    crate::scope::ensure_rewrites_allowed(conn, &repoint, &plan.delete_set)?;
    crate::tree_lock::ensure_unlocked(conn, plan.gate())?;

    let kept_root = plan.kept_root().map(|(root, _)| root);
    let mut lines = crate::delete_verification_lines(&plan);
    lines.extend(crate::coord::delete_impact_lines(
        conn,
        &plan.delete_set,
        kept_root,
    )?);
    let confirmation = Some(plan.confirmation.clone());
    let retired_ids = plan
        .delete_set
        .iter()
        .map(|at| crate::coord::card_id_of(conn, at))
        .collect::<Result<Vec<_>>>()?;
    let tree_host = matches!(plan.scope, crate::DeleteScope::Tree { .. })
        .then_some(plan.confirmation.as_str());
    let state = crate::coord::delete_state_for(conn, &plan.delete_set, kept_root, tree_host)?;
    let delete_state_hash = Some(format!("{:x}", Sha256::digest(serde_json::to_vec(&state)?)));

    let mut rewritten = 0;
    if let Some(into) = plan.into.as_ref() {
        let mut sources = crate::scope::rewrite_sources(conn, &mapping)?;
        sources.extend(plan.inbound.iter().map(|(source, _)| source.clone()));
        sources.retain(|source| !plan.delete_set.contains(source));
        let captured = capture_sources(conn, &sources)?;
        for source in &captured {
            ensure_rewrite_source_writable(access, &source.card)?;
        }
        let target = mapping.get(into).unwrap_or(into).clone();
        let mut final_targets = mapping.clone();
        final_targets.extend(repoint.keys().map(|old| (old.clone(), target.clone())));

        // Compaction still moves the filing rows. The captured bodies are rewritten afterwards
        // with both effects together, so an address reused by compaction is never redirected twice.
        changes.drop_sources(conn, &sources)?;
        rewritten = plan.inbound.len();
        plan.inbound.clear();
        crate::apply_delete_plan_into(conn, &plan, changes)?;
        ensure_term_redirect(conn, &captured, &repoint, &target)?;
        for source in captured {
            let live = mapping
                .get(&source.card.address)
                .unwrap_or(&source.card.address);
            source.rewrite(conn, live, &final_targets, changes)?;
            changed_live_sources.insert((source.card_id, live.clone()));
        }
    } else {
        crate::apply_delete_plan_into(conn, &plan, changes)?;
    }
    let surviving_parent =
        original_parent.filter(|p| crate::target_exists(conn, p).unwrap_or(false));
    let changed = !plan.delete_set.is_empty() || matches!(plan.scope, DeleteScope::Tree { .. });
    Ok(Applied {
        address,
        mapping,
        deleted: plan.delete_set,
        created: None,
        rewritten,
        breaks: plan.inbound,
        lines,
        accepted: crate::gate::Accepted::none(),
        confirmation,
        surviving_parent,
        delete_state_hash,
        changed,
        changed_live_sources: changed_live_sources.into_iter().collect(),
        retired_ids,
    })
}

/// Filing renames change both the moved Cards and the surviving sources that name them.
fn filing_effects(
    conn: &Connection,
    access: Access,
    mapping: &BTreeMap<String, String>,
    deleted: &BTreeSet<String>,
) -> Result<Vec<(String, String)>> {
    if deleted.is_empty() {
        access.ensure_link_rewrites_allowed(conn, mapping)?;
    } else {
        crate::scope::ensure_rewrites_allowed(conn, mapping, deleted)?;
    }
    let mut sources = crate::scope::rewrite_sources(conn, mapping)?;
    sources.extend(mapping.keys().cloned());
    sources
        .difference(deleted)
        .map(|at| {
            let card = crate::load_card(conn, at)?;
            if mapping.contains_key(at) {
                access.ensure_writable(card.workspace)?;
            } else if !deleted.is_empty() {
                ensure_rewrite_source_writable(access, &card)?;
            }
            let card_id = crate::coord::card_id_of_row(conn, card.row_id)?;
            Ok((card_id, mapping.get(at).unwrap_or(at).clone()))
        })
        .collect()
}

fn ensure_rewrite_source_writable(access: Access, card: &Card) -> Result<()> {
    if !access.can_write(card.workspace) {
        bail!(
            "this change would rewrite Links in {} workspace Card `{}`, which is read-only for AI agents",
            card.workspace.id(),
            card.address
        );
    }
    Ok(())
}

struct RewriteSource {
    card: Card,
    card_id: String,
    old_body: std::sync::Arc<str>,
}

impl RewriteSource {
    fn rewrite(
        &self,
        conn: &Connection,
        live: &str,
        mapping: &BTreeMap<String, String>,
        changes: &mut Changes,
    ) -> Result<()> {
        let text = crate::replace_link_locations(&self.card.text, mapping)?;
        let parsed = crate::parse_card_text(&text)?;
        crate::link_index::validate(conn, &parsed.body, Some(&self.old_body))?;
        let restatement = i64::from(crate::entry::is_restatement_entry(&parsed.body));
        conn.execute(
            "UPDATE cards SET text = ?1, card_title = ?2, is_restatement = ?3 WHERE row_id = ?4",
            rusqlite::params![text, parsed.title, restatement, self.card.row_id],
        )?;
        changes.resync(conn, live)
    }
}

fn capture_sources(conn: &Connection, sources: &BTreeSet<String>) -> Result<Vec<RewriteSource>> {
    sources
        .iter()
        .map(|at| {
            let card = crate::load_card(conn, at)?;
            let card_id = crate::coord::card_id_of_row(conn, card.row_id)?;
            let old_body = crate::parse_card_text(&card.text)?.body;
            Ok(RewriteSource {
                card,
                card_id,
                old_body,
            })
        })
        .collect()
}

/// A redirected Term use must reach a current head, even when compaction reuses its old spelling.
fn ensure_term_redirect(
    conn: &Connection,
    sources: &[RewriteSource],
    redirects: &BTreeMap<String, String>,
    target: &str,
) -> Result<()> {
    let redirects_term = sources.iter().any(|source| {
        LinkBody::for_rendering(&source.old_body)
            .occurrences()
            .iter()
            .any(|link| link.form == LinkForm::Term && redirects.contains_key(link.target))
    });
    if redirects_term && !crate::term::is_head(conn, target)? {
        bail!("Term link target `{target}` is not a Term head");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{self, Outcome, Successor};
    use crate::{CardType, Workspace};
    use serde_json::json;

    /// Agent Topic `0/0` with `0/1`..`0/3`, a locked agent Topic `1/0` with `1/1`, and a human Topic
    /// `2/0` whose Card `2/1` links `0/2`.
    fn archive() -> tempfile::TempDir {
        let temp = tempfile::tempdir().expect("tempdir");
        crate::initialize_database(temp.path()).expect("initialize");
        let root = temp.path();
        let owner = Access::Owner;
        ops::create_topic(root, owner, Workspace::Agent, "# 甲书\n").unwrap();
        ops::create_topic(root, owner, Workspace::Agent, "# 乙书\n").unwrap();
        ops::create_topic(root, owner, Workspace::Human, "# 人书\n").unwrap();
        for (at, text) in [("0/0", "# 一\n\n一。\n"), ("0/1", "# 二\n\n二。\n"), ("0/2", "# 三\n\n三。\n"), ("1/0", "# 壹\n\n壹。\n"), ("2/0", "# 人\n\n见 [[0/2]]。\n")] {
            ops::create_successor(root, owner, Successor::Direct, at, CardType::Idea, None, text).unwrap();
        }
        let mut conn = crate::open_db(root).unwrap();
        let plan = crate::tree_lock::plan(&conn, "1/0", None).unwrap();
        let tx = conn.transaction().unwrap();
        crate::tree_lock::lock_tx(&tx, &plan).unwrap();
        tx.commit().unwrap();
        temp
    }

    #[test]
    fn destination_requires_exactly_one_nonempty_field() {
        let temp = archive();
        let conn = crate::open_db(temp.path()).unwrap();
        for args in [
            json!({"before": "0/1", "after": "0/2"}),
            json!({"before": "0/1", "side_of": "0/2"}),
            json!({"after": "0/1", "side_of": "0/2"}),
            json!({"before": "0/1", "after": "0/2", "side_of": "0/3"}),
        ] {
            let error = destination(&conn, &args).unwrap_err();
            assert!(error.to_string().contains("exactly one"), "{error:#}");
        }
        let error = destination(&conn, &json!({"before": ""})).unwrap_err();
        assert!(error.to_string().starts_with("name the destination"), "{error:#}");

        let card_id = crate::coord::card_id_of(&conn, "0/2").unwrap();
        conn.execute(
            "INSERT INTO card_handles(handle, card_id, origin_tree_id, local_seq)
             VALUES('~7#4', ?1, '~7', 4)",
            [&card_id],
        ).unwrap();
        assert_eq!(
            destination(&conn, &json!({"before": "~7#4", "after": ""})).unwrap(),
            Target::Before("0/2".into()),
        );
        assert_eq!(
            destination(&conn, &json!({"after": "~7#4"})).unwrap(),
            Target::Before("0/3".into()),
        );
    }

    #[test]
    fn destinations_distinguish_filing_secondary_missing_and_vacant_slots() {
        let temp = archive();
        let conn = crate::open_db(temp.path()).unwrap();
        assert_eq!(
            destination(&conn, &json!({"after": "0/1"})).unwrap(),
            Target::Before("0/2".into()),
        );
        assert_eq!(
            destination(&conn, &json!({"after": "0/3"})).unwrap(),
            Target::To("0/4".into()),
        );
        assert_eq!(
            destination(&conn, &json!({"side_of": "0/3"})).unwrap(),
            Target::To("0/3|a".into()),
        );

        let parent_id = crate::coord::card_id_of(&conn, "0/3").unwrap();
        let parent = crate::coord::identity(&conn, &parent_id)
            .unwrap().unwrap().filing_coord_id.unwrap();
        let target = crate::coord::card_id_of(&conn, "1/1").unwrap();
        let tree = crate::coord::tree_by_public_key(&conn, "0").unwrap().unwrap();
        conn.execute(
            "INSERT INTO coordinates(coord_id, tree_id, host_workspace, card_id, parent_coord_id, edge, slot)
             VALUES(?1, ?3, 'agent', ?4, ?5, 'direct', NULL),
                   (?2, ?3, 'agent', ?4, ?5, 'side', 3)",
            rusqlite::params![
                crate::coord::new_uuid().unwrap(), crate::coord::new_uuid().unwrap(),
                tree.tree_id, target, parent,
            ],
        ).unwrap();
        assert_eq!(
            destination(&conn, &json!({"side_of": "0/3"})).unwrap(),
            Target::To("0/3|d".into()),
        );

        for kind in ["Secondary", "Missing"] {
            if kind == "Missing" {
                let retired = crate::coord::new_uuid().unwrap();
                conn.execute(
                    "INSERT INTO card_identity(card_id, owner_workspace, status, last_address, last_title, retired_at_rev)
                     VALUES(?1, 'agent', 'retired', 'former/1', 'Former Card', 1)",
                    [&retired],
                ).unwrap();
                conn.execute(
                    "UPDATE coordinates SET card_id = ?1 WHERE parent_coord_id = ?2 AND edge = 'direct'",
                    [&retired, &parent],
                ).unwrap();
            }
            let error = destination(&conn, &json!({"after": "0/3"})).unwrap_err();
            assert!(error.to_string().contains("Coordinate occupies it"), "{error:#}");
            for field in ["before", "after", "side_of"] {
                let mut args = json!({});
                args[field] = json!("0/4");
                let error = destination(&conn, &args).unwrap_err();
                assert!(error.to_string().contains(&format!("{kind} Coordinate")), "{error:#}");
            }
        }
        let error = destination(&conn, &json!({"after": "0/999"})).unwrap_err();
        assert!(error.to_string().contains("does not exist"), "{error:#}");
    }

    /// S4 (#232): a span move into a Locked tree answers the typed Lock refusal and moves nothing.
    #[test]
    fn a_span_move_into_a_locked_tree_is_refused() {
        let temp = archive();
        let root = temp.path();
        let error = ops::tree_tool(root, Access::Agent, "move_span", &json!({"from": "0/3", "side_of": "1/1"}), Some("move"))
            .err()
            .expect("refused");
        assert!(error.downcast_ref::<crate::tree_lock::Refusal>().is_some(), "{error:#}");
        let conn = crate::open_db(root).unwrap();
        assert!(crate::load_card(&conn, "0/3").unwrap().text.contains("# 三"));
    }

    /// S5 (#233): an agent relink never rewrites a human Card.
    #[test]
    fn an_agent_relink_refuses_a_human_source() {
        let temp = archive();
        let root = temp.path();
        let error = ops::tree_tool(root, Access::Agent, "relink", &json!({"from": "0/2", "to": "0/1"}), None)
            .err()
            .expect("refused");
        assert!(format!("{error:#}").contains("read-only"), "{error:#}");
        let owner = ops::tree_tool(root, Access::Owner, "relink", &json!({"from": "0/2", "to": "0/1"}), None).unwrap();
        let Outcome::Done(value) = owner else { panic!("relink applies at once") };
        assert_eq!(value["link_macros_rewritten"], 1, "{value}");
    }

    #[test]
    fn an_agent_delete_into_names_the_human_rewrite_source() {
        let temp = archive();
        let error = ops::delete(temp.path(), Access::Agent, "0/2", Some("0/1"), Some("delete"))
            .err()
            .expect("refused");
        assert_eq!(
            format!("{error:#}"),
            "this change would rewrite Links in human workspace Card `2/1`, which is read-only for AI agents"
        );
    }

    #[test]
    fn a_chart_only_reference_keeps_delete_from_compacting_side_siblings() {
        for indexed in [true, false] {
            let temp = archive();
            let root = temp.path();
            let owner = Access::Owner;
            let side_card = |text| {
                ops::create_successor(root, owner, Successor::Side, "0/3", CardType::Idea, None, text)
                    .unwrap()
                    .0
            };
            let deleted = side_card("# 目标\n\n图中的目标。\n");
            let sibling = side_card("# 后继\n\n旁支的后继。\n");
            let chart = ops::create_successor(
                root,
                owner,
                Successor::Direct,
                "0/3",
                CardType::Idea,
                None,
                &format!("# 图\n\n图。\n\n```chart\n<div data-zt=\"{deleted}\">目标</div>\n```\n"),
            )
            .unwrap()
            .0;
            {
                let conn = crate::open_db(root).unwrap();
                if !indexed {
                    conn.execute_batch(
                        "DROP TABLE links; DROP TABLE chart_links;
                         DELETE FROM metadata WHERE key IN ('links_index_version', 'chart_index_version');",
                    )
                    .unwrap();
                }
                assert_eq!(crate::link_index::charts_ready(&conn), indexed);
                let plan = crate::delete_plan(&conn, &deleted).unwrap();
                assert_eq!(plan.side_compaction.get(&sibling), Some(&deleted));
                assert_eq!(plan.inbound, vec![(chart.clone(), deleted.clone())]);
                assert!(plan.compaction_kept_out());
            }

            let outcome = ops::delete(root, owner, &deleted, None, Some("delete")).unwrap();
            let Outcome::Done(value) = outcome else { panic!("delete was confirmed") };
            assert_eq!(value["moved"], json!({}));
            let conn = crate::open_db(root).unwrap();
            assert!(!crate::target_exists(&conn, &deleted).unwrap());
            assert!(crate::load_card(&conn, &sibling).unwrap().text.starts_with("# 后继\n"));
            let body = crate::parse_card_text(&crate::load_card(&conn, &chart).unwrap().text)
                .unwrap()
                .body;
            assert_eq!(crate::link::chart_targets(&body), BTreeSet::from([deleted]));
        }
    }

    #[test]
    fn delete_into_refuses_to_redirect_a_term_use_to_a_non_head() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        let (list, _) = ops::create_successor(
            root,
            owner,
            Successor::Side,
            "0/3",
            CardType::Term,
            None,
            "# 术语表\n\n本书的术语。\n",
        )
        .unwrap();
        let (head, _) = ops::create_successor_with_term(
            root,
            owner,
            Successor::Side,
            &list,
            CardType::Term,
            None,
            Some("旧词"),
            "# 旧词\n\n术语：旧词\n",
        )
        .unwrap();
        let term_use = format!("[[词@{head}]]");
        let (source, _) = ops::create_successor(
            root,
            owner,
            Successor::Direct,
            "0/3",
            CardType::Idea,
            None,
            &format!("# 用词\n\n见{term_use}。\n"),
        )
        .unwrap();

        let error = ops::delete(root, owner, &head, Some("0/1"), Some("delete"))
            .err()
            .expect("refused");
        assert_eq!(format!("{error:#}"), "Term link target `0/1` is not a Term head");
        let conn = crate::open_db(root).unwrap();
        assert!(crate::term::is_head(&conn, &head).unwrap());
        assert!(crate::load_card(&conn, &source)
            .unwrap()
            .text
            .contains(&term_use));
    }

    #[test]
    fn relink_with_null_and_omitted_sources_rewrites_the_same_cards() {
        let run = |args: Value| {
            let temp = archive();
            let root = temp.path();
            let owner = Access::Owner;
            let (chart, _) = ops::create_successor(
                root,
                owner,
                Successor::Direct,
                "0/3",
                CardType::Idea,
                None,
                "# 图\n\n图。\n\n```chart\n<div data-zt=\"0/2\">二</div>\n```\n",
            )
            .unwrap();

            let outcome = ops::tree_tool(root, owner, "relink", &args, None).unwrap();
            let Outcome::Done(value) = outcome else { panic!("relink applies at once") };
            assert_eq!(value["link_macros_rewritten"], 2, "{value}");
            let conn = crate::open_db(root).unwrap();
            let ordinary = crate::load_card(&conn, "2/1").unwrap().text;
            let chart = crate::load_card(&conn, &chart).unwrap().text;
            assert!(ordinary.contains("[[0/1]]"));
            assert!(chart.contains("data-zt=\"0/1\""));
            (value, ordinary, chart)
        };

        assert_eq!(
            run(json!({"from": "0/2", "to": "0/1"})),
            run(json!({"from": "0/2", "to": "0/1", "sources": null})),
        );
    }
}
