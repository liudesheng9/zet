//! Card operations shared by the GUI and the MCP server.
//!
//! Each change takes an [`Access`] and refuses to touch a Workspace that the
//! client may not write. Destructive changes are two-step: called without the
//! expected confirmation they only describe what would happen.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, OnceLock};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use zt_check::markdown_images::{self, ImageSyntax};

use crate::artifact::ArtifactStatus;
use crate::card_style::{self, ArchiveStyles, CardFiling, CardStyle, StyleFields};
use crate::link::{LinkBody, LinkForm, LinkLifecycle};
use crate::literature::LiteratureType;
use crate::model::{Emphasis, Facet, Level, Part};
pub(crate) use crate::place::Target;

/// How long a change waits for another client's short write to finish.
pub(crate) const EDIT_PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);
pub(crate) use crate::Access;
pub(crate) use crate::scope::CardId;
use crate::link_index::Changes;
use crate::scope::WriteScope;
use crate::{Card, CardType, CreateMeta, Workspace};

pub(crate) struct Write<'a> {
    pub(crate) root: &'a Path,
    pub(crate) access: Access,
    pub(crate) tool: &'static str,
    pub(crate) scope: &'a mut WriteScope,
    pub(crate) made_here: &'a BTreeSet<CardId>,
}

/// The result of a change that may need a typed confirmation first.
pub(crate) enum Outcome {
    /// Nothing changed; repeat the call with `confirm` set to this text. A plan that binds its
    /// confirmation to what it showed also carries `plan_hash`: passed back, it must still match.
    Confirm {
        confirm: String,
        lines: Vec<String>,
        plan_hash: Option<String>,
    },
    Done(Value),
}

impl Outcome {
    pub(crate) fn into_value(self) -> Value {
        match self {
            Outcome::Confirm { confirm, lines, plan_hash: None } => json!({ "confirm": confirm, "lines": lines }),
            Outcome::Confirm { confirm, lines, plan_hash: Some(hash) } => json!({ "confirm": confirm, "lines": lines, "plan_hash": hash }),
            Outcome::Done(value) => value,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Successor {
    Direct,
    Side,
}

pub(crate) fn create_topic(
    root: &Path,
    access: Access,
    workspace: Workspace,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    access.ensure_writable(workspace)?;
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "create_topic")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (address, accepted) = create_topic_tx(&tx, access, workspace, text)?;
    finish_card_creation(&tx, &address)?;
    tx.commit()?;
    Ok((address, accepted))
}

/// A create with no Term name, for tests.
#[cfg(test)]
pub(crate) fn create_successor(
    root: &Path,
    access: Access,
    kind: Successor,
    at: &str,
    card_type: CardType,
    part: Option<Part>,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    create_successor_with_term(root, access, kind, at, card_type, part, None, text)
}

/// The Side placement with a Term Card's exact name, for tests.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_side_before(
    root: &Path,
    access: Access,
    at: &str,
    before: &str,
    card_type: CardType,
    part: Option<&Part>,
    term_name: Option<&str>,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "create_side_before")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (plan, accepted) = create_side_before_tx_with_term(
        &tx,
        access,
        at,
        before,
        card_type,
        part,
        term_name,
        text,
    )?;
    tx.commit()?;
    Ok((plan.location, accepted))
}

/// The same create with a Term Card's exact name (S07, #149).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_successor_with_term(
    root: &Path,
    access: Access,
    kind: Successor,
    at: &str,
    card_type: CardType,
    part: Option<Part>,
    term_name: Option<&str>,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    let meta = CreateMeta {
        card_type,
        part,
        term: term_name.map(str::to_owned),
        ..CreateMeta::default()
    };
    create_successor_with_meta(root, access, kind, at, &meta, text)
}

pub(crate) fn create_successor_with_meta(
    root: &Path,
    access: Access,
    kind: Successor,
    at: &str,
    meta: &CreateMeta,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "create_successor")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (address, accepted) = create_successor_tx_with_meta(&tx, access, kind, at, meta, text)?;
    finish_card_creation(&tx, &address)?;
    tx.commit()?;
    Ok((address, accepted))
}

pub(crate) fn create_topic_tx(
    conn: &Connection,
    access: Access,
    workspace: Workspace,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    create_topic_tx_cached(conn, access, workspace, text, None)
}

fn create_topic_tx_cached(
    conn: &Connection,
    access: Access,
    workspace: Workspace,
    text: &str,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(String, crate::gate::Accepted)> {
    access.ensure_writable(workspace)?;
    let address = crate::next_topic_location(conn)?;
    let accepted = crate::archive::insert_card_tx_with_meta_cached(
        conn,
        &address,
        true,
        workspace,
        &CreateMeta::default(),
        text,
        cache,
    )?;
    Ok((address, accepted))
}

pub(crate) fn create_successor_tx(
    conn: &Connection,
    access: Access,
    kind: Successor,
    at: &str,
    card_type: CardType,
    part: Option<&Part>,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    create_successor_tx_with_term(conn, access, kind, at, card_type, part, None, text)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn create_successor_tx_with_term(
    conn: &Connection,
    access: Access,
    kind: Successor,
    at: &str,
    card_type: CardType,
    part: Option<&Part>,
    term_name: Option<&str>,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    let meta = CreateMeta {
        card_type,
        part: part.cloned(),
        term: term_name.map(str::to_owned),
        ..CreateMeta::default()
    };
    create_successor_tx_with_meta(conn, access, kind, at, &meta, text)
}

pub(crate) fn create_successor_tx_with_meta(
    conn: &Connection,
    access: Access,
    kind: Successor,
    at: &str,
    meta: &CreateMeta,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    create_successor_tx_cached(conn, access, kind, at, meta, text, None, None)
}

#[allow(clippy::too_many_arguments)]
fn create_successor_tx_cached(
    conn: &Connection,
    access: Access,
    kind: Successor,
    at: &str,
    meta: &CreateMeta,
    text: &str,
    verified_quotes: Option<&Value>,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(String, crate::gate::Accepted)> {
    let parent = crate::load_card(conn, at)?;
    access.ensure_writable(parent.workspace)?;
    let location = match kind {
        Successor::Direct => {
            let location = crate::direct_successor(&parent.address)?;
            if crate::location_exists(conn, &location)? {
                bail!("direct successor already exists: {location}");
            }
            location
        }
        Successor::Side => {
            crate::ensure_side_parent(&parent)?;
            crate::next_side_successor(conn, &parent.address, &BTreeSet::new())?
        }
    };
    let accepted = crate::archive::insert_card_tx_with_quotes_cached(
        conn, &location, false, parent.workspace, meta, text, verified_quotes, cache,
    )?;
    Ok((location, accepted))
}

/// Side placement with a Term name and otherwise default creation metadata.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_side_before_tx_with_term(
    conn: &Connection,
    access: Access,
    at: &str,
    before: &str,
    card_type: CardType,
    part: Option<&Part>,
    term_name: Option<&str>,
    text: &str,
) -> Result<(crate::place::InsertPlan, crate::gate::Accepted)> {
    let meta = CreateMeta {
        card_type,
        part: part.cloned(),
        term: term_name.map(str::to_owned),
        ..CreateMeta::default()
    };
    create_side_before_tx_with_meta(conn, access, at, before, &meta, text, None, None, None)
}

#[allow(clippy::too_many_arguments)]
fn create_side_before_tx_with_meta(
    conn: &Connection,
    access: Access,
    at: &str,
    before: &str,
    meta: &CreateMeta,
    text: &str,
    verified_quotes: Option<&Value>,
    changes: Option<&mut Changes>,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(crate::place::InsertPlan, crate::gate::Accepted)> {
    if let Some(changes) = changes {
        return create_side_before_into_with_meta(
            conn, access, at, before, meta, text, verified_quotes, changes, cache,
        );
    }
    let mut changes = Changes::default();
    let result = create_side_before_into_with_meta(
        conn, access, at, before, meta, text, verified_quotes, &mut changes, cache,
    )?;
    changes.finish(conn)?;
    Ok(result)
}

/// Place a Card in its Side sibling's slot and collect the shift in the caller's index changes.
#[allow(clippy::too_many_arguments)]
fn create_side_before_into_with_meta(
    conn: &Connection,
    access: Access,
    at: &str,
    before: &str,
    meta: &CreateMeta,
    text: &str,
    verified_quotes: Option<&Value>,
    changes: &mut Changes,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(crate::place::InsertPlan, crate::gate::Accepted)> {
    let parent = crate::load_card(conn, at)?;
    access.ensure_writable(parent.workspace)?;
    let sibling = crate::load_card(conn, before)?;
    if crate::parent_location(&sibling.address).as_deref() != Some(parent.address.as_str()) {
        bail!(
            "`before` must be an immediate Side successor of `{}`, not `{before}`",
            parent.address
        );
    }
    let plan = crate::place::insert_side_plan(conn, &sibling.address)?;
    // The shifted siblings rewrite the Links that cite them, as every other re-keying write does.
    access.ensure_link_rewrites_allowed(conn, &plan.mapping)?;
    let accepted = if let Some(quotes) = verified_quotes {
        // A Side insertion shifts siblings, so check the same rewritten text that is stored.
        let original = crate::parse_card_text(text)?;
        LinkBody::for_rendering(&original.body).reject_secondary_coordinates(conn)?;
        let authored = crate::filing_link_mapping(conn, &plan.mapping)?;
        let text = crate::replace_link_locations(text, &authored)?;
        crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::CreateAt(&plan.location))?;
        crate::apply_location_mapping_tx(conn, &plan.mapping, changes)?;
        let accepted = crate::archive::insert_card_tx_with_quotes_cached(
            conn, &plan.location, false, parent.workspace, meta, &text, Some(quotes), cache,
        )?;
        collect_card_creation(conn, &plan.location, changes)?;
        changes.resync(conn, &plan.location)?;
        accepted
    } else {
        let accepted = crate::place::apply_insert_plan_into(conn, &plan, meta, text, changes)?;
        verify_inserted_card_artifacts(conn, &plan.location, cache)?;
        accepted
    };
    Ok((plan, accepted))
}

/// `text` is the Card text after the generated title: only its body is kept,
/// and the title always comes from the BibTeX `title` field.
pub(crate) fn create_literature(
    root: &Path,
    access: Access,
    workspace: Workspace,
    bibtex: &str,
    text: &str,
) -> Result<(String, crate::gate::Accepted)> {
    access.ensure_writable(workspace)?;
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "create_literature")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (address, accepted) = create_literature_tx(&tx, access, workspace, bibtex, text, None)?;
    finish_card_creation(&tx, &address)?;
    tx.commit()?;
    Ok((address, accepted))
}

pub(crate) fn create_literature_tx(
    conn: &Connection,
    access: Access,
    workspace: Workspace,
    bibtex: &str,
    text: &str,
    literature_type: Option<LiteratureType>,
) -> Result<(String, crate::gate::Accepted)> {
    create_literature_tx_cached(conn, access, workspace, bibtex, text, literature_type, None)
}

fn create_literature_tx_cached(
    conn: &Connection,
    access: Access,
    workspace: Workspace,
    bibtex: &str,
    text: &str,
    literature_type: Option<LiteratureType>,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(String, crate::gate::Accepted)> {
    access.ensure_writable(workspace)?;
    let metadata = crate::literature::parse_metadata(bibtex)?;
    let parsed = crate::parse_literature_edit_text(text)?;
    let text = crate::compose_card_text(&metadata.title, &parsed.body, "");
    let accepted = crate::archive::insert_literature_card_tx_cached(
        conn, &metadata.citation_key, workspace, bibtex, &text, cache,
    )?;
    if let Some(literature_type) = literature_type {
        let row_id = crate::load_card(conn, &metadata.citation_key)?.row_id;
        crate::literature::store_type(conn, row_id, literature_type)?;
    }
    Ok((metadata.citation_key, accepted))
}

/// Set a Literature Card's type. It is a shelf label, not Card content: no Card text changes, a
/// Lock does not hold it, and setting the same type again writes nothing.
pub(crate) fn set_literature_type(
    root: &Path,
    access: Access,
    at: &str,
    literature_type: LiteratureType,
) -> Result<Value> {
    set_literature_type_scoped(root, access, at, literature_type, None)
}

pub(crate) fn set_literature_type_scoped(
    root: &Path,
    access: Access,
    at: &str,
    literature_type: LiteratureType,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    let tool = "set_literature_type";
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, tool)?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(scope) = scope {
        scope.bind(&tx)?;
        scope.check(&tx, tool, &json!({ "at": at }), &BTreeSet::new())?;
    }
    let card = crate::load_card(&tx, at)?;
    access.ensure_writable(card.workspace)?;
    if !card.is_lit {
        bail!("`{at}` has no Literature type: only a Literature Card has one");
    }
    let changed = set_literature_type_tx(&tx, &card, literature_type)?;
    tx.commit()?;
    Ok(json!({
        "address": card.address,
        "literature_type": literature_type.id(),
        "changed": changed,
    }))
}

pub(crate) fn set_literature_type_tx(
    conn: &Connection,
    card: &Card,
    literature_type: LiteratureType,
) -> Result<bool> {
    if crate::literature::stored_type(conn, card.row_id)? == literature_type {
        return Ok(false);
    }
    let mut dirty = crate::archive::DirtyTrees::default();
    let card_id = crate::coord::card_id_of_row(conn, card.row_id)?;
    crate::coord::collect_card_trees(conn, &card_id, &mut dirty)?;
    crate::literature::store_type(conn, card.row_id, literature_type)?;
    dirty.flush(conn)?;
    crate::link_index::bump_tree_revision_writes(conn)?;
    crate::link_index::bump_revision(conn)?;
    Ok(true)
}

pub(crate) fn collect_card_creation(
    conn: &Connection,
    address: &str,
    changes: &mut Changes,
) -> Result<()> {
    let dirty = changes.dirty_trees_mut();
    if let Some(tree) = crate::coord::home_tree_of_address(conn, address)? {
        dirty.mark_tree(&tree.tree_id);
    }
    dirty.mark_connection_list();
    Ok(())
}

pub(crate) fn finish_card_creation(conn: &Connection, address: &str) -> Result<()> {
    let mut changes = Changes::default();
    collect_card_creation(conn, address, &mut changes)?;
    changes.resync(conn, address)?;
    changes.finish(conn)
}

fn style_transaction(
    root: &Path,
    tool: &'static str,
    scope: Option<&mut WriteScope>,
    args: Value,
    apply: impl FnOnce(&Connection) -> Result<(Value, bool)>,
) -> Result<Value> {
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, tool)?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(scope) = scope {
        scope.bind(&tx)?;
        scope.check(&tx, tool, &args, &BTreeSet::new())?;
    }
    let (mut result, changed) = apply(&tx)?;
    if changed {
        crate::link_index::bump_revision(&tx)?;
        crate::link_index::bump_appearance_writes(&tx)?;
    }
    let stamp = crate::link_index::read_stamp(&tx)?;
    result["archive_revision"] = json!(stamp.revision);
    result["content_revision"] = json!(stamp.content_revision_saturating());
    result["appearance_writes"] = json!(stamp.appearance_writes);
    tx.commit()?;
    Ok(result)
}

pub(crate) fn list_card_styles(root: &Path, workspace: Option<Workspace>) -> Result<Value> {
    let conn = crate::open_existing_db(root)?;
    let tx = conn.unchecked_transaction()?;
    let styles: Vec<Value> = card_style::list_styles(&tx, workspace)?
        .iter()
        .map(card_style::StyleSummary::value)
        .collect();
    let stamp = crate::link_index::read_stamp(&tx)?;
    tx.commit()?;
    Ok(json!({
        "styles": styles,
        "archive_revision": stamp.revision,
        "content_revision": stamp.content_revision_saturating(),
        "appearance_writes": stamp.appearance_writes,
    }))
}

pub(crate) fn create_card_style(
    root: &Path,
    access: Access,
    workspace: Workspace,
    fields: StyleFields,
) -> Result<Value> {
    create_card_style_scoped(root, access, workspace, fields, None)
}

pub(crate) fn create_card_style_scoped(
    root: &Path,
    access: Access,
    workspace: Workspace,
    fields: StyleFields,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    style_transaction(root, "create_card_style", scope, json!({}), |conn| {
        access.ensure_writable(workspace)?;
        let style = card_style::create_style(conn, workspace, fields)?;
        Ok((json!({ "style": style.value() }), true))
    })
}

pub(crate) fn update_card_style(
    root: &Path,
    access: Access,
    style_id: &str,
    fields: StyleFields,
) -> Result<Value> {
    update_card_style_scoped(root, access, style_id, fields, None)
}

pub(crate) fn update_card_style_scoped(
    root: &Path,
    access: Access,
    style_id: &str,
    fields: StyleFields,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    style_transaction(root, "update_card_style", scope, json!({ "style_id": style_id }), |conn| {
        let workspace = card_style::style_workspace(conn, style_id)?
            .with_context(|| format!("style `{style_id}` does not exist"))?;
        access.ensure_writable(workspace)?;
        let (style, changed) = card_style::update_style(conn, style_id, workspace, fields)?;
        Ok((json!({ "style": style.value(), "changed": changed }), changed))
    })
}

pub(crate) fn delete_card_style(root: &Path, access: Access, style_id: &str) -> Result<Value> {
    delete_card_style_scoped(root, access, style_id, None)
}

pub(crate) fn delete_card_style_scoped(
    root: &Path,
    access: Access,
    style_id: &str,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    style_transaction(root, "delete_card_style", scope, json!({ "style_id": style_id }), |conn| {
        let workspace = card_style::style_workspace(conn, style_id)?;
        let (affected_cards, affected_trees) = if let Some(workspace) = workspace {
            access.ensure_writable(workspace)?;
            card_style::delete_style(conn, style_id)?
        } else {
            (0, 0)
        };
        let changed = workspace.is_some();
        Ok((json!({ "style_id": style_id, "changed": changed,
                    "affected_cards": affected_cards, "affected_trees": affected_trees }), changed))
    })
}

pub(crate) fn add_card_style(
    root: &Path,
    access: Access,
    target: &str,
    style_id: &str,
) -> Result<Value> {
    add_card_style_scoped(root, access, target, style_id, None)
}

pub(crate) fn add_card_style_scoped(
    root: &Path,
    access: Access,
    target: &str,
    style_id: &str,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    card_style_transaction(
        root, access, target, "add_card_style", scope,
        |conn, card_id, workspace| card_style::add_card_style(conn, card_id, workspace, style_id),
    )
}

pub(crate) fn remove_card_style(
    root: &Path,
    access: Access,
    target: &str,
    style_id: &str,
) -> Result<Value> {
    remove_card_style_scoped(root, access, target, style_id, None)
}

pub(crate) fn remove_card_style_scoped(
    root: &Path,
    access: Access,
    target: &str,
    style_id: &str,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    card_style_transaction(
        root, access, target, "remove_card_style", scope,
        |conn, card_id, _| card_style::remove_card_style(conn, card_id, style_id),
    )
}

pub(crate) fn set_card_surface(
    root: &Path,
    access: Access,
    target: &str,
    style_id: Option<&str>,
) -> Result<Value> {
    set_card_surface_scoped(root, access, target, style_id, None)
}

pub(crate) fn set_card_surface_scoped(
    root: &Path,
    access: Access,
    target: &str,
    style_id: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    card_style_transaction(
        root, access, target, "set_card_surface", scope,
        |conn, card_id, workspace| card_style::set_card_surface(conn, card_id, workspace, style_id),
    )
}

fn card_style_transaction(
    root: &Path,
    access: Access,
    target: &str,
    tool: &'static str,
    scope: Option<&mut WriteScope>,
    apply: impl FnOnce(&Connection, &str, Workspace) -> Result<(Vec<String>, bool)>,
) -> Result<Value> {
    style_transaction(root, tool, scope, json!({ "at": target }), |conn| {
        let identity = card_style::resolve_card(conn, target)?
            .with_context(|| format!("`{target}` does not name a live Card"))?;
        let workspace = identity.live_owner_workspace()?;
        access.ensure_writable(workspace)?;
        let (style_ids, changed) = apply(conn, &identity.card_id, workspace)?;
        Ok((json!({ "card_id": identity.card_id, "address": identity.last_address,
                    "style_ids": style_ids, "changed": changed }), changed))
    })
}

pub(crate) fn set_tree_style(
    root: &Path,
    access: Access,
    tree: &str,
    style_id: Option<&str>,
) -> Result<Value> {
    set_tree_style_scoped(root, access, tree, style_id, None)
}

pub(crate) fn set_tree_style_scoped(
    root: &Path,
    access: Access,
    tree: &str,
    style_id: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    style_transaction(root, "set_tree_style", scope, json!({ "tree": tree }), |conn| {
        let tree = crate::coord::resolve_any_tree(conn, tree)?;
        access.ensure_writable(tree.workspace)?;
        let changed = card_style::set_tree_style(conn, &tree.tree_id, tree.workspace, style_id)?;
        Ok((json!({ "tree_id": tree.tree_id, "public_key": tree.public_key,
                    "style_id": style_id, "changed": changed }), changed))
    })
}

/// A change to a Card's type, Model facet, emphasis, elaboration level, hub
/// level, Math form, and Term name. `facet`, `emphasis`, `level`, `hub_level`,
/// `form`, and `term` are `None` to leave them alone and `Some(None)` to clear
/// them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TypeChange {
    pub(crate) card_type: Option<CardType>,
    pub(crate) facet: Option<Option<Facet>>,
    pub(crate) emphasis: Option<Option<Emphasis>>,
    pub(crate) level: Option<Option<Level>>,
    pub(crate) hub_level: Option<Option<crate::hub::HubLevel>>,
    pub(crate) form: Option<Option<crate::math::MathForm>>,
    /// The Term name field: omitted preserves, null clears, a string sets (S07, #149).
    pub(crate) term: Option<Option<String>>,
}

impl TypeChange {
    pub(crate) fn is_empty(&self) -> bool {
        self.card_type.is_none()
            && self.facet.is_none()
            && self.emphasis.is_none()
            && self.level.is_none()
            && self.hub_level.is_none()
            && self.form.is_none()
            && self.term.is_none()
    }

    /// The term name the Card has after the change. Only a Term Card has one, so a type change
    /// away clears it; an explicit name on another type is an invalid-field error, never a silent
    /// typo. Outer whitespace is trimmed and a trimmed-empty string clears, as every route does.
    pub(crate) fn resolve_term(&self, card: &Card) -> Result<Option<String>> {
        let (card_type, _, _) = self.resolve(card);
        match &self.term {
            None => Ok(card.term_name.clone().filter(|_| card_type == CardType::Term)),
            Some(None) => Ok(None),
            Some(Some(raw)) => {
                let name = crate::term::normalize_name(raw)?;
                crate::term::ensure_on_type(name.as_deref(), card_type)?;
                Ok(name)
            }
        }
    }

    /// The Math form the Card has after the change: only a Model Card (no
    /// facet) has one, and it keeps its form unless the change names one.
    pub(crate) fn resolve_form(&self, card: &Card) -> Result<Option<crate::math::MathForm>> {
        let (card_type, facet, _) = self.resolve(card);
        let head = card_type == CardType::Model && facet.is_none();
        match self.form {
            Some(Some(_)) if !head => bail!(crate::math::FORM_NEEDS_MODEL_CARD),
            Some(form) => Ok(form),
            None => Ok(card.form.filter(|_| head)),
        }
    }

    /// The hub level the Card has after the change: only a Hub Card has one,
    /// and it keeps its level unless the change names one.
    pub(crate) fn resolve_hub_level(&self, card: &Card) -> Result<Option<crate::hub::HubLevel>> {
        let (card_type, _, _) = self.resolve(card);
        let hub = card_type == CardType::Hub;
        match self.hub_level {
            Some(Some(_)) if !hub => bail!(crate::hub::LEVEL_NEEDS_HUB_CARD),
            Some(level) => Ok(level),
            None => Ok(card.hub_level.filter(|_| hub)),
        }
    }

    /// The elaboration level the Card has after the change: only a Model Card
    /// (no facet) has one, and it keeps its level unless the change names one.
    pub(crate) fn resolve_level(&self, card: &Card) -> Result<Option<Level>> {
        let (card_type, facet, _) = self.resolve(card);
        let head = card_type == CardType::Model && facet.is_none();
        match self.level {
            Some(Some(_)) if !head => bail!(crate::model::LEVEL_NEEDS_MODEL_CARD),
            Some(level) => Ok(level),
            None => Ok(card.level.filter(|_| head)),
        }
    }

    /// The type, facet, and emphasis the Card has after the change. A facet
    /// makes the Card a Model Card; any other type clears the facet; naming
    /// the Model type alone keeps a part's facet. A Card that is no longer a
    /// part loses its emphasis; a part keeps it unless the change names one.
    pub(crate) fn resolve(&self, card: &Card) -> (CardType, Option<Facet>, Option<Emphasis>) {
        let (card_type, facet) = match (self.card_type, &self.facet) {
            (Some(card_type), _) if card_type != CardType::Model => (card_type, None),
            (_, Some(Some(facet))) => (CardType::Model, Some(facet.clone())),
            (Some(card_type), Some(None)) => (card_type, None),
            (None, Some(None)) => (card.card_type, None),
            (Some(card_type), None) if card.card_type == card_type => {
                (card_type, card.facet.clone())
            }
            (Some(card_type), None) => (card_type, None),
            (None, None) => (card.card_type, card.facet.clone()),
        };
        let emphasis = match self.emphasis {
            Some(emphasis) => emphasis,
            None => card.emphasis.filter(|_| facet.is_some()),
        };
        (card_type, facet, emphasis)
    }
}

/// A `level` argument: a hub level (line, topic, field, register) for a Hub
/// Card, or an elaboration level (concept, formal) for a Model Card. Absent
/// leaves both alone; null, an empty string, or `none` clears both.
#[allow(clippy::type_complexity)]
pub(crate) fn parse_level_arg(
    value: Option<&Value>,
) -> Result<(Option<Option<Level>>, Option<Option<crate::hub::HubLevel>>)> {
    let text = match value {
        None => return Ok((None, None)),
        Some(Value::Null) => return Ok((Some(None), Some(None))),
        Some(Value::String(value)) => value.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(_) => bail!(
            "argument `level` must be concept, formal, empirical, line, topic, field, register, or empty"
        ),
    };
    if crate::hub::names_hub_level(&text) {
        return Ok((None, Some(Some(crate::hub::HubLevel::parse(&text)?))));
    }
    match crate::model::parse_optional_level(&text)? {
        Some(level) => Ok((Some(Some(level)), None)),
        None => Ok((Some(None), Some(None))),
    }
}

/// Replace a Card's text, change its Card type, Model facet, emphasis, or
/// elaboration level, or both. With
/// `base`, refuse if the stored text changed since the caller read it.
pub(crate) fn edit(
    root: &Path,
    access: Access,
    at: &str,
    text: Option<&str>,
    change: TypeChange,
    base: Option<&str>,
) -> Result<(String, crate::gate::Accepted)> {
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "edit")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (address, accepted) = edit_and_finish_tx(&tx, access, at, text, change, base)?;
    tx.commit()?;
    Ok((address, accepted))
}

pub(crate) fn edit_and_finish_tx(
    conn: &Connection,
    access: Access,
    at: &str,
    text: Option<&str>,
    change: TypeChange,
    base: Option<&str>,
) -> Result<(String, crate::gate::Accepted)> {
    let (address, _, accepted) =
        edit_and_finish_tx_with_change(conn, access, at, text, change, base, None)?;
    Ok((address, accepted))
}

fn edit_and_finish_tx_with_change(
    conn: &Connection,
    access: Access,
    at: &str,
    text: Option<&str>,
    change: TypeChange,
    base: Option<&str>,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(String, bool, crate::gate::Accepted)> {
    let mut changes = Changes::default();
    let (address, changed, accepted) =
        edit_tx_into(conn, access, at, text, change, base, None, Some(&mut changes), cache)?;
    if changed {
        changes.resync(conn, &address)?;
        changes.finish(conn)?;
    }
    Ok((address, changed, accepted))
}

#[cfg(test)]
fn edit_tx(
    conn: &Connection,
    access: Access,
    at: &str,
    text: Option<&str>,
    change: TypeChange,
    base: Option<&str>,
) -> Result<(String, bool, crate::gate::Accepted)> {
    edit_tx_into(conn, access, at, text, change, base, None, None, None)
}

/// One combined candidate: the final text and the final metadata are checked together, then
/// written (R0160). A refusal leaves the stored Card and the transaction untouched.
#[allow(clippy::too_many_arguments)]
fn edit_tx_into(
    conn: &Connection,
    access: Access,
    at: &str,
    text: Option<&str>,
    change: TypeChange,
    base: Option<&str>,
    verified_quotes: Option<&Value>,
    changes: Option<&mut Changes>,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(String, bool, crate::gate::Accepted)> {
    let card = unchanged_card(conn, at, base)?;
    access.ensure_writable(card.workspace)?;
    crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::Edit(card.row_id))?;
    let (card_type, facet, emphasis) = change.resolve(&card);
    let level = change.resolve_level(&card)?;
    let form = change.resolve_form(&card)?;
    crate::gate::validate_level_and_form(level, form)?;
    let hub_level = change.resolve_hub_level(&card)?;
    let term_name = change.resolve_term(&card)?;
    crate::term::ensure_on_type(term_name.as_deref(), card_type)?;
    crate::card_type::ensure_allowed(&card, card_type)?;
    crate::model::ensure_allowed(conn, Some(&card), card_type, facet.as_ref(), emphasis)?;
    let retyped = (card_type, &facet, emphasis) != (card.card_type, &card.facet, card.emphasis);
    let mut changed = retyped
        || level != card.level
        || hub_level != card.hub_level
        || form != card.form
        || term_name != card.term_name;
    let old = crate::parse_card_text(&card.text)?;
    let mut final_text = card.text.clone();
    let mut title_changed = false;
    if let Some(text) = text {
        let mut parsed = if card.is_lit {
            crate::parse_literature_edit_text(text)?
        } else {
            crate::parse_card_text(text)?
        };
        if card.is_lit {
            parsed.title = old.title.clone();
        }
        title_changed = parsed.title != old.title;
        if title_changed || parsed.body != old.body {
            final_text = crate::compose_card_text(&parsed.title, &parsed.body, &old.reverse).into();
            crate::archive::refuse_new_card_title_artifacts(
                Some((&old.title, &card.text)), &parsed.title, &final_text,
            )?;
            crate::archive::require_artifacts_tx(conn, Some(&card.text), &final_text, cache)?;
            changed = true;
        }
    }
    if !changed && verified_quotes.is_none() {
        return Ok((card.address.clone(), false, crate::gate::Accepted::none()));
    }
    let accepted = crate::gate::check_proposed(
        conn,
        &crate::gate::Candidate::edit(
            &card,
            &final_text,
            card_type,
            facet.clone(),
            emphasis,
            level,
            hub_level,
            form,
        )
        .with_term(term_name.as_deref())
        .with_verified_quotes(verified_quotes),
    )?;
    let quotes_json = accepted.verified_quotes_json();
    if !changed {
        changed = crate::archive::read_verified_quotes(conn, card.row_id)?
            .map(|value| value.to_string()) != quotes_json;
        if !changed {
            return Ok((card.address, false, accepted));
        }
    }
    let (card_title, is_restatement) = if final_text != card.text {
        let (card_title, is_restatement) = crate::card_title_meta(&final_text)?;
        (Some(card_title), Some(is_restatement))
    } else {
        conn.query_row(
            "SELECT card_title, is_restatement FROM cards WHERE row_id=?1",
            [card.row_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?
    };
    if let Some(changes) = changes {
        let dirty = changes.dirty_trees_mut();
        let card_id = crate::coord::card_id_of_row(conn, card.row_id)?;
        // An authored edit keeps the Filing and all mounts in the same Trees.
        crate::coord::collect_card_trees(conn, &card_id, dirty)?;
        if title_changed && crate::is_tree_root(&card) {
            dirty.mark_connection_list();
            if let Some(tree) = crate::coord::home_tree_of_address(conn, &card.address)?
                && tree.role == crate::coord::TreeRole::Connection
            {
                // Crossing projections in the mounted Cards' Homes display this host title.
                crate::coord::collect_foreign_mounted_home_trees(conn, &tree.tree_id, dirty)?;
            }
        }
    }
    conn.execute(
        "UPDATE cards SET text=?1, card_title=?2, is_restatement=?3, card_type=?4,
            model_facet=?5, model_emphasis=?6, model_level=?7, hub_level=?8,
            math_form=?9, term_name=?10, verified_quotes=?11 WHERE row_id=?12",
        rusqlite::params![
            final_text.as_ref(),
            card_title,
            is_restatement,
            card_type.id(),
            facet.as_ref().map(Facet::id),
            emphasis.map(Emphasis::id),
            level.map(Level::id),
            hub_level.map(crate::hub::HubLevel::id),
            form.map(crate::math::MathForm::id),
            term_name,
            quotes_json,
            card.row_id,
        ],
    )?;
    Ok((card.address, changed, accepted))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CardImageAction {
    Caption(String),
    Replace(String),
    Remove,
}

#[derive(Clone, Debug)]
pub(crate) struct CardImageRequest {
    pub(crate) card_id: String,
    pub(crate) coord_id: Option<String>,
    pub(crate) base_fingerprint: String,
    pub(crate) image_index: u32,
    pub(crate) image_sha256: String,
    pub(crate) action: CardImageAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CardImageError {
    InvalidRequest(String),
    InvalidDigest(String),
    CardMissing(String),
    ArtifactMissing(String),
    ArtifactCorrupt(String),
    CardChanged {
        message: String,
        current_fingerprint: String,
    },
    ImageChanged(String),
    LegacyLinksInImage {
        message: String,
        image_index: u32,
    },
}

impl std::fmt::Display for CardImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequest(message)
            | Self::InvalidDigest(message)
            | Self::CardMissing(message)
            | Self::ArtifactMissing(message)
            | Self::ArtifactCorrupt(message)
            | Self::CardChanged { message, .. }
            | Self::ImageChanged(message)
            | Self::LegacyLinksInImage { message, .. } => f.write_str(message),
        }
    }
}

impl std::error::Error for CardImageError {}

/// Edit one occurrence in the Card's authored body. A Coordinate identifies the view the request
/// came from, while the Card's Home determines which Lock governs the edit.
pub(crate) fn edit_card_image(root: &Path, access: Access, req: CardImageRequest) -> Result<Value> {
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "edit_card_image")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let replacement = match &req.action {
        CardImageAction::Replace(digest) => Some(digest.as_str()),
        _ => None,
    };
    for digest in std::iter::once(req.image_sha256.as_str()).chain(replacement) {
        if !crate::artifact::is_digest(digest) {
            return Err(CardImageError::InvalidDigest(
                "an artifact digest must contain 64 lowercase hexadecimal digits".into(),
            )
            .into());
        }
    }
    let address = crate::coord::address_of_card_id(&tx, &req.card_id)?.ok_or_else(|| {
        CardImageError::CardMissing(format!("Card `{}` is no longer live", req.card_id))
    })?;
    if let Some(coord_id) = &req.coord_id {
        let coord = crate::coord::coordinate(&tx, coord_id)?.ok_or_else(|| {
            CardImageError::CardMissing(format!("Coordinate `{coord_id}` no longer exists"))
        })?;
        if coord.card_id != req.card_id {
            return Err(CardImageError::InvalidRequest(
                "the Coordinate does not name the requested Card".into(),
            )
            .into());
        }
    }
    let card = crate::load_card(&tx, &address)?;
    access.ensure_writable(card.workspace)?;
    crate::tree_lock::ensure_unlocked(&tx, crate::tree_lock::Change::Edit(card.row_id))?;
    let fingerprint = crate::card::authored_fingerprint(&card)?;
    if fingerprint != req.base_fingerprint {
        return Err(CardImageError::CardChanged {
            message: "the Card changed since you opened the figure; reload it and try again".into(),
            current_fingerprint: fingerprint,
        }
        .into());
    }

    let parsed = crate::parse_card_text(&card.text)?;
    let mut cache = BTreeMap::new();
    let body = edit_image_body(root, &req, &parsed.body, &mut cache)?;
    let text = crate::compose_card_text(&parsed.title, &body, "");
    let (address, changed, accepted) = edit_and_finish_tx_with_change(
        &tx, access, &card.address, Some(&text), TypeChange::default(), None, Some(&mut cache),
    )?;
    let saved = crate::load_card(&tx, &address)?;
    let authored_fingerprint = crate::card::authored_fingerprint(&saved)?;
    let archive_revision = crate::link_index::revision(&tx)?;
    tx.commit()?;
    let warnings = accepted.value(&address)["warnings"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(json!({
        "card_id": req.card_id,
        "address": address,
        "changed": changed,
        "authored_fingerprint": authored_fingerprint,
        "archive_revision": archive_revision,
        "warnings": warnings,
    }))
}

fn edit_image_body(
    root: &Path,
    req: &CardImageRequest,
    body: &str,
    cache: &mut BTreeMap<String, ArtifactStatus>,
) -> Result<String> {
    use zt_check::text::link_occurrences;

    let images = markdown_images::occurrences(body);
    let index = req.image_index as usize;
    let image_changed = || {
        CardImageError::ImageChanged("the selected image can no longer be edited here".into())
    };
    let image = images
        .get(index)
        .filter(|image| image.editable && image.digest.as_deref() == Some(req.image_sha256.as_str()))
        .ok_or_else(image_changed)?;
    let links = link_occurrences(body);
    let overlaps_link = |span: &Range<usize>| {
        links.iter().any(|link| {
            link.macro_range.start < span.end && span.start < link.macro_range.end
        })
    };
    let legacy_links = || CardImageError::LegacyLinksInImage {
        message: "this figure caption contains ZT Links; open the writing desk to edit or remove it".into(),
        image_index: req.image_index,
    };
    let inline = image.syntax == ImageSyntax::Inline;
    let preserves_links = matches!(&req.action, CardImageAction::Replace(_))
        && inline
        && image.dest_span.as_ref().is_some_and(|span| !overlaps_link(span));
    if overlaps_link(&image.span) && !preserves_links {
        return Err(legacy_links().into());
    }

    let encode = |caption: &str| {
        crate::artifact::encode_caption(caption)
            .map_err(|error| CardImageError::InvalidRequest(error.to_string()))
    };
    let scheme = crate::artifact::SCHEME;
    let mut expected_alt = None;
    let (span, replacement, expected_digest) = match &req.action {
        CardImageAction::Caption(caption) => {
            let encoded = encode(caption)?;
            let (span, replacement) = if inline {
                (image.alt_span.clone().ok_or_else(image_changed)?, encoded.clone())
            } else {
                (image.span.clone(), format!("![{encoded}]({scheme}{})", req.image_sha256))
            };
            expected_alt = Some(encoded);
            (span, replacement, Some(req.image_sha256.as_str()))
        }
        CardImageAction::Replace(digest) => {
            match crate::artifact::verify(root, digest) {
                ArtifactStatus::Present => {
                    cache.insert(digest.clone(), ArtifactStatus::Present);
                }
                ArtifactStatus::Missing => {
                    return Err(CardImageError::ArtifactMissing(
                        format!("the archive does not hold replacement artifact:{digest}"),
                    ).into());
                }
                ArtifactStatus::Corrupt => {
                    return Err(CardImageError::ArtifactCorrupt(
                        format!("replacement artifact:{digest} is corrupt on disk"),
                    ).into());
                }
            }
            let (span, replacement) = if inline {
                (image.dest_span.clone().ok_or_else(image_changed)?, format!("{scheme}{digest}"))
            } else {
                let encoded = encode(&image.caption)?;
                let replacement = format!("![{encoded}]({scheme}{digest})");
                expected_alt = Some(encoded);
                (image.span.clone(), replacement)
            };
            (span, replacement, Some(digest.as_str()))
        }
        CardImageAction::Remove => (image_removal_span(body, &image.span), String::new(), None),
    };
    let mut candidate = body.to_owned();
    candidate.replace_range(span, &replacement);
    if candidate.lines().any(|line| line.trim() == crate::card::REVERSE_MARKER) {
        return Err(CardImageError::InvalidRequest(
            "the image edit would introduce the generated Reverse links marker".into(),
        )
        .into());
    }

    let resulting_links = link_occurrences(&candidate);
    if !links.iter().map(|l| (l.form, l.target, l.label))
        .eq(resulting_links.iter().map(|l| (l.form, l.target, l.label)))
    {
        return Err(CardImageError::InvalidRequest(
            "this image edit would change the Card's ZT Links; open the writing desk to edit it".into(),
        )
        .into());
    }
    let after = markdown_images::occurrences(&candidate);
    if let Some(digest) = expected_digest {
        if after.len() != images.len()
            || after[index].span.start != image.span.start
            || after[index].digest.as_deref() != Some(digest)
            || match expected_alt {
                Some(encoded) => {
                    after[index].alt_span.as_ref().and_then(|span| candidate.get(span.clone()))
                        != Some(encoded.as_str())
                }
                None => after[index].caption != image.caption,
            }
        {
            return Err(image_changed().into());
        }
    } else if after.len() + 1 != images.len() {
        return Err(image_changed().into());
    }
    // Equal counts alone can hide an edit that consumes a neighbor and exposes a different image.
    let before_others = images.iter().enumerate().filter(|(i, _)| *i != index);
    let after_others = after
        .iter()
        .enumerate()
        .filter(|(i, _)| expected_digest.is_none() || *i != index);
    if !before_others
        .map(|(_, img)| (&body[img.span.clone()], &img.destination, &img.caption))
        .eq(after_others.map(|(_, img)| (&candidate[img.span.clone()], &img.destination, &img.caption)))
    {
        return Err(image_changed().into());
    }
    Ok(candidate)
}

fn image_removal_span(body: &str, span: &Range<usize>) -> Range<usize> {
    let line_start = body[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = body[span.end..].find('\n').map_or(body.len(), |i| span.end + i);
    let horizontal = |text: &str| text.bytes().all(|byte| matches!(byte, b' ' | b'\t' | b'\r'));
    if !horizontal(&body[line_start..span.start]) || !horizontal(&body[span.end..line_end]) {
        return span.clone();
    }
    if line_end < body.len() {
        return line_start..line_end + 1;
    }
    let preceding_newline = line_start.saturating_sub(1);
    let start = preceding_newline - usize::from(body[..preceding_newline].ends_with('\r'));
    start..line_end
}

/// Replace a Literature Card's BibTeX. A new Citation key renames the whole
/// tree and rewrites every Link to it, so it must be confirmed with `move`.
pub(crate) fn edit_metadata(
    root: &Path,
    access: Access,
    at: &str,
    bibtex: &str,
    base: Option<&str>,
    confirm: Option<&str>,
) -> Result<Outcome> {
    edit_metadata_scoped(root, access, at, bibtex, base, confirm, None)
}

pub(crate) fn edit_metadata_scoped(
    root: &Path,
    access: Access,
    at: &str,
    bibtex: &str,
    base: Option<&str>,
    confirm: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    let _lock = crate::acquire_edit_lock_within(root, EDIT_PATIENCE, "edit_metadata")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let _rewrites = if let Some(scope) = scope {
        let tool = "edit_literature_metadata";
        scope.bind(&tx)?;
        let guard = scope.rewrite_guard(tool);
        scope.check(&tx, tool, &json!({ "at": at }), &BTreeSet::new())?;
        Some(guard)
    } else {
        None
    };
    let card = unchanged_card(&tx, at, base)?;
    access.ensure_writable(card.workspace)?;
    if !card.is_lit {
        bail!("only Literature Cards have BibTeX metadata");
    }
    let old_key = card
        .citation_key
        .clone()
        .context("Literature Card is missing its Citation key")?;
    let metadata = crate::literature::parse_metadata(bibtex)?;
    let mapping = if metadata.citation_key != old_key {
        if metadata.citation_key.eq_ignore_ascii_case(&old_key)
            || crate::citation_key_conflicts(&tx, &metadata.citation_key, card.row_id)?
        {
            bail!(
                "Citation key `{}` conflicts with an existing Literature Card",
                metadata.citation_key
            );
        }
        let mapping = crate::citation_rename_mapping(&tx, &old_key, &metadata.citation_key)?;
        access.ensure_link_rewrites_allowed(&tx, &mapping)?;
        crate::tree_lock::ensure_unlocked(&tx, crate::tree_lock::Change::Mapping(&mapping))?;
        if confirm != Some("move") {
            let lines = crate::citation_rename_lines_mapped(&tx, &mapping)?;
            tx.rollback()?;
            return Ok(Outcome::Confirm {
                plan_hash: None,
                confirm: "move".to_string(),
                lines,
            });
        }
        Some(mapping)
    } else {
        None
    };
    let accepted = edit_literature_metadata_tx(
        &tx,
        root,
        &card,
        &metadata.citation_key,
        bibtex,
        &metadata.title,
        mapping.as_ref(),
    )?;
    tx.commit()?;
    let mut value = json!({ "address": metadata.citation_key });
    accepted.attach(&mut value);
    Ok(Outcome::Done(value))
}

pub(crate) fn edit_literature_metadata_tx(
    conn: &Connection,
    root: &Path,
    card: &Card,
    citation_key: &str,
    bibtex: &str,
    title: &str,
    mapping: Option<&BTreeMap<String, String>>,
) -> Result<crate::gate::Accepted> {
    let changed_title =
        citation_key == card.address && title != crate::parse_card_text(&card.text)?.title;
    let accepted = crate::update_literature_metadata_tx_mapped(
        conn, root, card, citation_key, bibtex, title, mapping,
    )?;
    if changed_title {
        // The rename path marks the listing through its structural mapping.
        crate::link_index::bump_connection_list_writes(conn)?;
    }
    Ok(accepted)
}

/// Delete a Card and its successors (a Tree root deletes its whole tree).
#[cfg(test)]
pub(crate) fn delete(
    root: &Path,
    access: Access,
    at: &str,
    into: Option<&str>,
    confirm: Option<&str>,
) -> Result<Outcome> {
    delete_reviewed(root, access, at, into, confirm, None)
}

/// Delete a Card subtree or a whole tree, with an optional hash from the reviewed plan.
pub(crate) fn delete_reviewed(
    root: &Path,
    access: Access,
    at: &str,
    into: Option<&str>,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
) -> Result<Outcome> {
    delete_reviewed_scoped(root, access, at, into, confirm, plan_hash, None)
}

pub(crate) fn delete_reviewed_scoped(
    root: &Path,
    access: Access,
    at: &str,
    into: Option<&str>,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    run_tree_write(
        root,
        access,
        TreeWrite::Delete,
        &json!({ "at": at, "into": into }),
        confirm,
        plan_hash,
        scope,
    )
}

/// Delete a single Card inside the Coordinate writer's transaction. Tree deletion uses
/// the explicit address-based operation.
pub(crate) fn delete_identity_tx(
    conn: &Connection,
    access: Access,
    args: &Value,
    confirm: &mut dyn FnMut(&str, &[String], &Value) -> Result<Option<Value>>,
) -> Result<Value> {
    delete_identity_tx_scoped(conn, access, args, confirm, None)
}

pub(crate) fn delete_identity_tx_scoped(
    conn: &Connection,
    access: Access,
    args: &Value,
    confirm: &mut dyn FnMut(&str, &[String], &Value) -> Result<Option<Value>>,
    scope: Option<&mut WriteScope>,
) -> Result<Value> {
    let mut changes = Changes::default();
    let (value, _deleted, _mapping, _changed_live_sources) =
        delete_identity_tx_into(conn, access, args, &mut changes, confirm, scope)?;
    if value["applied"] == true {
        changes.finish(conn)?;
    }
    Ok(value)
}

pub(crate) fn delete_identity_tx_into(
    conn: &Connection,
    access: Access,
    args: &Value,
    changes: &mut Changes,
    confirm: &mut dyn FnMut(&str, &[String], &Value) -> Result<Option<Value>>,
    scope: Option<&mut WriteScope>,
) -> Result<(
    Value,
    BTreeSet<String>,
    BTreeMap<String, String>,
    Vec<(String, String)>,
)> {
    let _rewrites = if let Some(scope) = scope {
        let tool = "delete_card";
        scope.bind(conn)?;
        let guard = scope.rewrite_guard(tool);
        scope.check(conn, tool, args, &BTreeSet::new())?;
        Some(guard)
    } else {
        None
    };
    let card_id = args["card_id"].as_str().context("delete_card requires a card_id")?;
    let (card, identity) = crate::connection::live_card(conn, card_id)?;
    let owner = identity.live_owner_workspace()?;
    access.ensure_writable(owner)?;
    let filing = crate::connection::filing_row(conn, &identity)?;
    if filing.edge == crate::coord::EdgeKind::Root {
        bail!("`{}` defines a tree; pass its address as `at` to delete the tree explicitly, or empty the tree to keep its root", card.address);
    }
    let delete_set = BTreeSet::from([card.address.clone()]);
    let mut plan = crate::DeletePlan {
        scope: crate::DeleteScope::Subtree,
        inbound: crate::delete_inbound(conn, &delete_set)?,
        delete_set,
        confirmation: "delete".to_string(),
        into: None,
        side_compaction: BTreeMap::new(),
    };
    match args.get("into") {
        None | Some(Value::Null) => {}
        Some(Value::String(target)) if target.is_empty() => {}
        Some(value) => {
            let target = value.as_str().context("into must name a Card")?;
            let (address, _) = crate::read::read_address(conn, target)?;
            plan = plan.into(conn, &address)?;
        }
    }
    let repoint = plan.repoint_mapping();
    crate::scope::ensure_rewrites_allowed(conn, &repoint, &plan.delete_set)?;
    access.ensure_link_rewrites_allowed(conn, &repoint)?;
    crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::Delete(&plan))?;
    crate::coord_lock::ensure_delete_allowed(conn, &plan.delete_set)?;
    let retired_ids = [identity.card_id.as_str()];
    let mut lines = crate::delete_verification_lines(&plan);
    let state = crate::coord::delete_state_for(conn, &plan.delete_set, None, None)?;
    let dirty = changes.dirty_trees_mut();
    dirty.mark_connection_list();
    crate::coord::collect_card_trees(conn, card_id, dirty)?;
    // Reattaching or detaching descendants can change projections of the edited outlines.
    let mut projection_hosts = conn.prepare_cached(
        "WITH edited_hosts AS (
             SELECT DISTINCT tree_id FROM coordinates WHERE card_id = ?1 AND host_workspace = ?2
         )
         SELECT DISTINCT occurrence.tree_id
         FROM edited_hosts AS host
         JOIN coordinates AS station ON station.tree_id = host.tree_id
         JOIN coordinates AS occurrence ON occurrence.card_id = station.card_id",
    )?;
    let trees = projection_hosts.query_map(rusqlite::params![card_id, owner.id()], |row| {
        row.get::<_, String>(0)
    })?;
    for tree in trees {
        dirty.mark_tree(tree?);
    }
    changes.collect_inbound_trees(conn, &plan.delete_set)?;
    let crate::connection::IdentityDeleteCoordinates {
        filing_moves: mapping,
        removed,
        missing,
        gloss_review: review,
        missing_gloss,
    } = crate::connection::remove_coordinates_for_identity_delete(conn, access, &identity, args)?;
    crate::scope::ensure_rewrites_allowed(conn, &mapping, &plan.delete_set)?;
    lines.push(format!("remove {} Coordinate(s) from the owner Workspace", removed.len()));
    let mut missing_coordinates = Vec::new();
    for row in missing {
        lines.push(format!("{} (place:{}) will become a Missing Coordinate", crate::coord::coordinate_path(conn, &row)?, row.coord_id));
        missing_coordinates.push(row.coord_id);
    }
    let would_capture_link = plan.into.is_none()
        && plan.inbound.iter().any(|(_, target)| mapping.values().any(|new| new == target));
    if would_capture_link {
        lines.push("a surviving Card takes a deleted address; pass `into` to repoint its existing Links before confirming".to_string());
    }
    crate::connection::append_filing_changes(&mut lines, &mapping);
    crate::connection::append_gloss_review(&mut lines, &review);
    let effects = json!({"card_ids": retired_ids, "removed_coordinates": removed, "coordinates_removed": removed, "filing_moves": mapping,
        "missing_coordinates": missing_coordinates,
        "gloss_review": review, "delete_state": delete_identity_state_hash(&plan.delete_set, &state)});
    if would_capture_link {
        if let Some(preview) = confirm(&plan.confirmation, &lines, &effects)? {
            return Ok((
                preview,
                BTreeSet::new(),
                BTreeMap::new(),
                Vec::new(),
            ));
        }
        bail!("a surviving Card would take over a Link to the deleted Card; pass `into` and review the new plan");
    }
    let mut rewrites: BTreeMap<_, _> = mapping
        .iter()
        .filter(|(old, _)| !crate::coord::is_handle(old))
        .map(|(old, new)| (old.clone(), new.clone()))
        .collect();
    let mut rewrite_sources = BTreeSet::new();
    if plan.into.is_some() {
        rewrite_sources = crate::scope::rewrite_sources(conn, &rewrites)?;
        rewrite_sources.extend(plan.inbound.iter().map(|(source, _)| source.clone()));
        rewrite_sources.retain(|at| !plan.delete_set.contains(at));
    }
    let captured = rewrite_sources
        .iter()
        .map(|at| {
            let source = crate::load_card(conn, at)?;
            if !access.can_write(source.workspace) {
                bail!(
                    "this change would rewrite Links in {} workspace Card `{}`, which is read-only for AI agents",
                    source.workspace.id(),
                    source.address,
                );
            }
            let id = crate::coord::card_id_of_row(conn, source.row_id)?;
            let parsed = crate::parse_card_text(&source.text)?;
            Ok((id, source, parsed))
        })
        .collect::<Result<Vec<_>>>()?;
    // Filing validates the remaining index rows. Check Locks against the full index first and
    // rebuild the captured rows from their original bodies after both kinds of rewrite.
    if !captured.is_empty() {
        crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::LinkRewrites(&rewrites))?;
    }
    changes.drop_sources(conn, &plan.delete_set)?;
    conn.execute("DELETE FROM cards WHERE row_id = ?1", [card.row_id])?;
    if !captured.is_empty() {
        // Keep the filing check's Broken-link protection for other links in a captured source.
        if crate::link_index::ready(conn) {
            for new in mapping.values() {
                if !mapping.contains_key(new)
                    && !repoint.contains_key(new)
                    && crate::coord::canonical(conn, new)?.is_none()
                    && !crate::link_index::rewrite_sources(conn, [new])?.is_disjoint(&rewrite_sources)
                {
                    bail!("the new filing address `{new}` would capture an existing Broken link");
                }
            }
        }
        changes.drop_sources(conn, &rewrite_sources)?;
    }
    crate::connection::check_filing_mapping(conn, access, &mapping)?;
    crate::spread::follow(conn, &BTreeMap::new(), &plan.delete_set)?;
    crate::connection::write_filing_mapping(conn, &mapping, changes)?;

    let mut changed_live_sources = Vec::new();
    if let Some(into) = &plan.into {
        let target = mapping.get(into).unwrap_or(into);
        let redirects_term = captured.iter().any(|(_, _, parsed)| {
            LinkBody::for_rendering(&parsed.body)
                .occurrences()
                .iter()
                .any(|link| link.form == LinkForm::Term && repoint.contains_key(link.target))
        });
        if redirects_term && !crate::term::is_head(conn, target)? {
            bail!("Term link target `{target}` is not a Term head");
        }
        rewrites.extend(repoint.keys().map(|old| (old.clone(), target.clone())));
        for (id, source, parsed) in captured {
            let address = crate::coord::address_of_card_id(conn, &id)?
                .with_context(|| format!("rewrite source `{}` lost its filing address", source.address))?;
            let body = crate::link::rewrite_body(&parsed.body, &rewrites)?;
            crate::link_index::validate(conn, &body, Some(&parsed.body))?;
            let text = crate::compose_card_text(&parsed.title, &body, &parsed.reverse);
            let (title, restatement) = crate::card_title_meta(&text)?;
            conn.execute(
                "UPDATE cards SET text=?1, card_title=?2, is_restatement=?3 WHERE row_id=?4",
                rusqlite::params![text, title, restatement, source.row_id],
            )?;
            changes.resync(conn, &address)?;
            changed_live_sources.push((id, address));
        }
    }
    if let Some(preview) = confirm(&plan.confirmation, &lines, &effects)? {
        return Ok((
            preview,
            BTreeSet::new(),
            BTreeMap::new(),
            Vec::new(),
        ));
    }
    crate::connection::require_gloss_decisions(&missing_gloss)?;
    crate::coord::collect_card_trees(conn, card_id, changes.dirty_trees_mut())?;
    let deleted = plan.delete_set;
    Ok((
        json!({"applied": true, "changed": true, "address": card.address, "card_id": card_id,
            "deleted": 1, "removed": removed, "removed_coordinates": removed,
            "missing_coordinates": missing_coordinates, "moved": mapping}),
        deleted,
        mapping,
        changed_live_sources,
    ))
}

/// Move a Regular Card inside its Workspace: with its successors, or alone.
#[cfg(test)]
pub(crate) fn move_card(
    root: &Path,
    access: Access,
    at: &str,
    target: &Target,
    alone: bool,
    confirm: Option<&str>,
) -> Result<Outcome> {
    move_card_reviewed(root, access, at, target, alone, confirm, None)
}

pub(crate) fn move_card_reviewed(
    root: &Path,
    access: Access,
    at: &str,
    target: &Target,
    alone: bool,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
) -> Result<Outcome> {
    move_card_scoped(root, access, at, target, alone, confirm, plan_hash, None)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn move_card_scoped(
    root: &Path,
    access: Access,
    at: &str,
    target: &Target,
    alone: bool,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    let mut args = json!({ "at": at, "alone": alone });
    match target {
        Target::To(to) => args["to"] = json!(to),
        Target::Before(before) => args["before"] = json!(before),
    }
    run_tree_write(
        root, access, TreeWrite::Move, &args, confirm, plan_hash, scope,
    )
}

/// Run one structural tool with the legacy word-only confirmation interface.
#[cfg(test)]
pub(crate) fn tree_tool(
    root: &Path,
    access: Access,
    tool: &str,
    args: &Value,
    confirm: Option<&str>,
) -> Result<Outcome> {
    tree_tool_scoped(root, access, tool, args, confirm, None, None)
}

pub(crate) fn tree_tool_scoped(
    root: &Path,
    access: Access,
    tool: &str,
    args: &Value,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    run_tree_write(
        root, access, TreeWrite::Tool(tool), args, confirm, plan_hash, scope,
    )
}

enum TreeWrite<'a> {
    Delete,
    Move,
    Insert,
    Tool(&'a str),
}

/// The preview stages the same write as confirmation, then rolls back before publishing the plan.
fn run_tree_write(
    root: &Path,
    access: Access,
    operation: TreeWrite<'_>,
    args: &Value,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    let tool = match operation {
        TreeWrite::Delete => "delete_card",
        TreeWrite::Move => "move_card",
        TreeWrite::Insert => "insert_card",
        TreeWrite::Tool(tool) => crate::tree_ops::TOOLS
            .into_iter()
            .find(|name| *name == tool)
            .with_context(|| format!("`{tool}` is not a tree operation"))?,
    };
    let scoped = scope.is_some();
    let mut open = WriteScope::default();
    let write = Write {
        root,
        access,
        tool,
        scope: match scope {
            Some(scope) => scope,
            None => &mut open,
        },
        made_here: &BTreeSet::new(),
    };
    let _lock = crate::acquire_edit_lock_within(write.root, EDIT_PATIENCE, write.tool)?;
    let mut conn = crate::open_db(write.root)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let _rewrites = if scoped {
        write.scope.bind(&tx)?;
        let guard = write.scope.rewrite_guard(write.tool);
        write.scope.check(&tx, write.tool, args, write.made_here)?;
        Some(guard)
    } else {
        None
    };
    let archive = crate::tree_lock::archive_identity(&tx)?;
    let revision = crate::link_index::revision(&tx)?;
    let mut changes = Changes::default();
    let applied = crate::tree_ops::apply_tx(
        write.root,
        &tx,
        write.access,
        write.tool,
        args,
        &mut changes,
    )?;
    if let Some(address) = &applied.created {
        verify_inserted_card_artifacts(&tx, address, None)?;
    }
    let hash = tree_plan_hash(&archive, revision, write.tool, args, &applied)?;
    if plan_hash.is_some_and(|given| given != hash) {
        bail!("stale plan: the archive or request changed since the plan was shown; ask for the plan again");
    }
    if applied.changed {
        changes.finish(&tx)?;
    }
    if let Some(word) = applied.confirmation.as_deref()
        && confirm != Some(word)
    {
        crate::coord::verify_deferred_fks_in_preview(&tx)?;
        tx.rollback()?;
        return Ok(Outcome::Confirm {
            plan_hash: Some(hash),
            confirm: word.to_owned(),
            lines: applied.lines,
        });
    }
    let created = if scoped && applied.created.is_some() {
        Some(crate::coord::card_id_of(&tx, &applied.address)?)
    } else {
        None
    };
    tx.commit()?;
    write.scope.record(created);

    let mut value = match operation {
        TreeWrite::Delete => json!({
            "deleted": applied.deleted.len(),
            "moved": applied.mapping,
            "address": applied.surviving_parent,
        }),
        TreeWrite::Move | TreeWrite::Insert => json!({
            "address": applied.address,
            "moved": applied.mapping,
        }),
        TreeWrite::Tool(_) => json!({
            "address": applied.address,
            "moved": applied.mapping,
            "deleted": applied.deleted,
            "link_macros_rewritten": applied.rewritten,
        }),
    };
    if matches!(operation, TreeWrite::Tool(_)) && applied.confirmation.is_none() {
        value["plan"] = json!(applied.lines);
    }
    if matches!(operation, TreeWrite::Tool(_) | TreeWrite::Insert) {
        applied.accepted.attach(&mut value);
    }
    Ok(Outcome::Done(value))
}

fn tree_plan_hash(
    archive: &str,
    revision: u64,
    tool: &str,
    args: &Value,
    applied: &crate::tree_ops::Applied,
) -> Result<String> {
    let mut request = args.clone();
    let fields = request
        .as_object_mut()
        .context("tool arguments must be an object")?;
    for field in ["confirm", "plan_hash", "op_key", "expected_revision", "preview"] {
        fields.remove(field);
    }
    let mut breaks = applied.breaks.clone();
    breaks.sort();
    // Only stable effects bind the plan. Display lines and preview allocations are transient.
    let mut plan = json!({
        "v": 1,
        "archive": archive,
        "revision": revision,
        "tool": tool,
        "request": normalize_line_endings(request),
        "word": applied.confirmation,
        "address": applied.address,
        "parent": applied.surviving_parent,
        "moved": applied.mapping,
        "deleted": applied.deleted,
        "created_at": applied.created.as_ref().map(|_| &applied.address),
        "rewritten": applied.rewritten,
        "breaks": breaks,
        "delete_state": applied.delete_state_hash,
    });
    plan.sort_all_objects();
    Ok(format!("{:x}", Sha256::digest(plan.to_string().as_bytes())))
}

fn normalize_line_endings(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace("\r\n", "\n")),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize_line_endings).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, normalize_line_endings(value)))
                .collect(),
        ),
        other => other,
    }
}

/// Insert a new Card at the place of the Regular Card `before`, which moves
/// down with its subtree and becomes the new Card's Direct successor. Links in
/// `text` name today's addresses.
///
/// The insert with a Term Card's exact name (S07, #149).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_card_with_term(
    root: &Path,
    access: Access,
    before: &str,
    card_type: CardType,
    part: Option<Part>,
    term_name: Option<&str>,
    text: &str,
    confirm: Option<&str>,
) -> Result<Outcome> {
    let meta = CreateMeta {
        card_type,
        part,
        term: term_name.map(str::to_owned),
        ..CreateMeta::default()
    };
    insert_card_with_meta(root, access, before, &meta, text, confirm)
}

#[cfg(test)]
pub(crate) fn insert_card_with_meta(
    root: &Path,
    access: Access,
    before: &str,
    meta: &CreateMeta,
    text: &str,
    confirm: Option<&str>,
) -> Result<Outcome> {
    insert_card_reviewed(root, access, before, meta, text, confirm, None)
}

#[cfg(test)]
pub(crate) fn insert_card_reviewed(
    root: &Path,
    access: Access,
    before: &str,
    meta: &CreateMeta,
    text: &str,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
) -> Result<Outcome> {
    insert_card_reviewed_with_meta(root, access, before, meta, text, confirm, plan_hash, None)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_card_scoped(
    root: &Path,
    access: Access,
    before: &str,
    meta: &CreateMeta,
    text: &str,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    insert_card_reviewed_with_meta(root, access, before, meta, text, confirm, plan_hash, scope)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_card_reviewed_with_meta(
    root: &Path,
    access: Access,
    before: &str,
    meta: &CreateMeta,
    text: &str,
    confirm: Option<&str>,
    plan_hash: Option<&str>,
    scope: Option<&mut WriteScope>,
) -> Result<Outcome> {
    let args = json!({
        "before": before,
        "type": meta.card_type.id(),
        "facet": meta.part.as_ref().map(|part| part.facet.id()),
        "emphasis": meta.part.as_ref().and_then(|part| part.emphasis).map(Emphasis::id),
        "level": meta.level.map(Level::id),
        "hub_level": meta.hub_level.map(crate::hub::HubLevel::id),
        "form": meta.form.map(crate::math::MathForm::id),
        "term": meta.term,
        "text": text,
    });
    run_tree_write(
        root, access, TreeWrite::Insert, &args, confirm, plan_hash, scope,
    )
}

/// Collect write dependencies in the caller's Link-index accumulator.
pub(crate) fn write_card_as_into(
    _root: &Path,
    conn: &Connection,
    access: Access,
    name: &str,
    args: &Value,
    changes: Option<&mut Changes>,
) -> Result<(Value, bool)> {
    write_card_as_into_cached(conn, access, name, args, changes, None)
}

pub(crate) fn write_card_as_into_cached(
    conn: &Connection,
    access: Access,
    name: &str,
    args: &Value,
    changes: Option<&mut Changes>,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<(Value, bool)> {
    if name == "edit_card" {
        if args.get("base_fingerprint").is_some()
            || args.get("base_receipt").is_some()
            || args.get("owned_paragraph").is_some()
        {
            bail!(
                "base_fingerprint, base_receipt and owned_paragraph are only available within apply_batch; single edit_card keeps its raw base guard"
            );
        }
        let at = string_arg(args, "at")?;
        let card = crate::load_card(conn, &at)?;
        access.ensure_writable(card.workspace)?;
        let (level, hub_level) = parse_level_arg(args.get("level"))?;
        let change = TypeChange {
            card_type: optional_card_type(args)?,
            facet: optional_facet(args)?,
            emphasis: optional_emphasis(args)?,
            level,
            hub_level,
            form: optional_form(args)?,
            term: optional_term(args)?,
        };
        let parsed = crate::parse_card_text(&card.text)?;
        let text_given = ["text", "title", "body"]
            .iter()
            .any(|name| args.get(name).is_some());
        let text = match args.get("text").and_then(Value::as_str) {
            _ if (!change.is_empty() || args.get("verified_quotes").is_some()) && !text_given => None,
            Some(text) => Some(text.to_string()),
            None => {
                if card.is_lit && args.get("title").is_some() {
                    bail!(
                        "a Literature Card takes its title from BibTeX; change it with edit_literature_metadata"
                    );
                }
                let title = if args.get("title").is_some() {
                    title_arg(args)?
                } else {
                    parsed.title
                };
                let body = if args.get("body").is_some() {
                    optional_string(args, "body")?.into()
                } else {
                    parsed.body
                };
                Some(crate::compose_card_text(&title, &body, ""))
            }
        };
        let (address, changed, accepted) = edit_tx_into(
            conn,
            access,
            &at,
            text.as_deref(),
            change,
            args.get("base").and_then(Value::as_str),
            args.get("verified_quotes"),
            changes,
            cache,
        )?;
        return Ok((accepted.value(&address), changed));
    }
    if name == "create_literature" {
        if optional_term(args)?.flatten().is_some() {
            bail!(crate::term::NAME_NEEDS_TERM_CARD);
        }
        let body = optional_string(args, "body")?;
        let bibtex = string_arg(args, "bibtex")?;
        let workspace = requested_workspace(args)?;
        let (address, accepted) = create_literature_tx_cached(
            conn,
            access,
            workspace,
            &bibtex,
            &body,
            literature_type_arg(args)?,
            cache,
        )?;
        if let Some(changes) = changes {
            collect_card_creation(conn, &address, changes)?;
        }
        let mut value = json!({"address":address,"workspace":workspace.id()});
        accepted.attach(&mut value);
        return Ok((value, true));
    }
    let text = crate::compose_card_text(&title_arg(args)?, &optional_string(args, "body")?, "");
    let accepted;
    let mut result = match name {
        "create_topic" => {
            if optional_term(args)?.flatten().is_some() {
                bail!(crate::term::NAME_NEEDS_TERM_CARD);
            }
            let workspace = requested_workspace(args)?;
            // D7: an agent Topic never repeats another agent Topic's title, in any scope.
            if access == crate::Access::Agent {
                crate::scope::check_topic_title(conn, &title_arg(args)?)?;
            }
            let (address, checked) = create_topic_tx_cached(conn, access, workspace, &text, cache)?;
            if let Some(changes) = changes {
                collect_card_creation(conn, &address, changes)?;
            }
            accepted = checked;
            json!({"address":address,"workspace":workspace.id()})
        }
        "create_successor" => {
            let kind = successor_kind(args)?;
            let before = optional_string(args, "before")?;
            if !before.is_empty() && kind != Successor::Side {
                bail!(
                    "`before` files a Side successor in the place of that sibling; pass kind `side`"
                );
            }
            let meta = create_meta_arg(args)?;
            let at = string_arg(args, "at")?;
            let verified_quotes = args.get("verified_quotes");
            let (address, checked, moved) = if before.is_empty() {
                let (address, checked) = create_successor_tx_cached(
                    conn, access, kind, &at, &meta, &text, verified_quotes, cache,
                )?;
                if let Some(changes) = changes {
                    collect_card_creation(conn, &address, changes)?;
                }
                (address, checked, None)
            } else {
                let (plan, checked) = create_side_before_tx_with_meta(
                    conn, access, &at, &before, &meta, &text, verified_quotes, changes, cache,
                )?;
                (plan.location.clone(), checked, Some(plan))
            };
            accepted = checked;
            let mut result = json!({
                "address": address,
                "type": meta.card_type.id(),
                "facet": meta.part.as_ref().map(|part| part.facet.id()),
                "emphasis": meta.part.as_ref().and_then(|part| part.emphasis).map(Emphasis::id),
                "level": meta.level.map(Level::id).or(meta.hub_level.map(crate::hub::HubLevel::id)),
                "form": meta.form.map(crate::math::MathForm::id),
            });
            if let Some(plan) = moved {
                // After the shift, the destinations identify which moved Coordinates are Filings.
                let inverse = plan.mapping.into_iter().map(|(old, new)| (new, old)).collect();
                let filing: BTreeMap<_, _> = crate::filing_link_mapping(conn, &inverse)?
                    .into_iter()
                    .map(|(new, old)| (old, new))
                    .collect();
                result["moved"] = json!(filing);
                result["rewritten_links"] = json!(plan.rewritten_links);
            }
            result
        }
        other => bail!("unsupported batch tool `{other}`"),
    };
    accepted.attach(&mut result);
    Ok((result, true))
}

/// Read the final metadata and authored text of an `insert_card` request.
pub(crate) fn insert_request(_root: &Path, args: &Value) -> Result<(CreateMeta, String)> {
    let meta = create_meta_arg(args)?;
    let text = if args.get("title").is_none() && args.get("text").is_some() {
        string_arg(args, "text")?
    } else {
        crate::compose_card_text(&title_arg(args)?, &optional_string(args, "body")?, "")
    };
    Ok((meta, text))
}

/// Placement can rewrite authored Links before inserting. Check the actual staged Card.
pub(crate) fn verify_inserted_card_artifacts(
    conn: &Connection,
    address: &str,
    cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<()> {
    let card = crate::load_card(conn, address)?;
    let parsed = crate::parse_card_text(&card.text)?;
    crate::archive::refuse_new_card_title_artifacts(None, &parsed.title, &card.text)?;
    crate::archive::require_artifacts_tx(conn, None, &card.text, cache)
}

fn create_meta_arg(args: &Value) -> Result<CreateMeta> {
    let (part, card_type) = successor_part_type(args)?;
    let (level, hub_level) = parse_level_arg(args.get("level"))?;
    Ok(CreateMeta {
        card_type,
        part,
        level: level.flatten(),
        hub_level: optional_hub_level(args)?.or(hub_level.flatten()),
        form: optional_form(args)?.flatten(),
        term: term_for_type(args, card_type)?,
    })
}

fn optional_hub_level(args: &Value) -> Result<Option<crate::hub::HubLevel>> {
    let value = optional_string(args, "hub_level")?;
    if value.is_empty() {
        return Ok(None);
    }
    crate::hub::HubLevel::parse(&value).map(Some)
}

pub(crate) fn successor_kind(args: &Value) -> Result<Successor> {
    match optional_string(args, "kind")?.as_str() {
        "" | "direct" => Ok(Successor::Direct),
        "side" => Ok(Successor::Side),
        other => bail!("unknown successor kind `{other}`; expected direct or side"),
    }
}

pub(crate) fn successor_part_type(args: &Value) -> Result<(Option<crate::model::Part>, CardType)> {
    let part = crate::model::Part::from_args(
        optional_facet(args)?.flatten(),
        optional_emphasis(args)?.flatten(),
    )?;
    let card_type = match (optional_card_type(args)?, &part) {
        (Some(t), Some(_)) if t != CardType::Model => {
            bail!("only Model Cards can have a Model facet")
        }
        (_, Some(_)) => CardType::Model,
        (t, None) => t.unwrap_or_default(),
    };
    Ok((part, card_type))
}

/// Canonical explicit creation defaults use the ordinary MCP argument parsers.
/// Edit omissions remain omissions: an omitted field leaves stored content alone.
pub(crate) fn canonical_write_args(name: &str, args: &Value) -> Result<Value> {
    let mut canonical = args.clone();
    canonical
        .as_object()
        .context("item arguments must be an object")?;
    match name {
        "create_topic" | "create_literature" => {
            if optional_term(args)?.flatten().is_some() {
                bail!(crate::term::NAME_NEEDS_TERM_CARD);
            }
            literature_type_arg(args)?;
            canonical["workspace"] = json!(requested_workspace(args)?.id());
            canonical["body"] = json!(optional_string(args, "body")?);
            if name == "create_topic" {
                canonical["title"] = json!(title_arg(args)?);
            }
        }
        "create_successor" => {
            let (part, card_type) = successor_part_type(args)?;
            canonical["kind"] = json!(if successor_kind(args)? == Successor::Side {
                "side"
            } else {
                "direct"
            });
            canonical["type"] = json!(card_type.id());
            canonical["facet"] = json!(part.as_ref().map(|p| p.facet.id()));
            canonical["emphasis"] = json!(part.and_then(|p| p.emphasis).map(Emphasis::id));
            // The exact Term name is part of the request identity: two creates that differ only in
            // the name are different requests, never a replay of one another (S07, #149).
            canonical["term"] = json!(term_for_type(args, card_type)?);
            canonical_create_levels(args, &mut canonical, true)?;
            canonical["title"] = json!(title_arg(args)?);
            canonical["body"] = json!(optional_string(args, "body")?);
            // A named Side sibling is part of the request identity; an omitted one stays absent, so
            // a receipt written before `before` existed keeps its exact hash (S33, #182).
            if canonical.get("before").is_some() {
                canonical["before"] = json!(optional_string(args, "before")?);
            }
        }
        "edit_card" => {
            if let Some(value) = args.get("base_fingerprint").and_then(Value::as_str) {
                canonical["base_fingerprint"] = json!(value.to_ascii_lowercase());
            }
            // A present term field is canonicalized; an absent one stays absent, because omission on
            // an edit preserves the stored name.
            if canonical.get("term").is_some() {
                canonical["term"] = json!(optional_term(args)?.flatten());
            }
            if let Some(spec) = canonical
                .get_mut("owned_paragraph")
                .and_then(Value::as_object_mut)
            {
                spec.entry("replaces_receipt").or_insert(Value::Null);
                if spec.get("adopt_legacy").is_none_or(Value::is_null) {
                    spec.insert("adopt_legacy".into(), json!(false));
                }
            }
        }
        // Tree operations (S3, #231): the request identity names every field the operation reads.
        "move_card" => {
            canonical["at"] = json!(string_arg(args, "at")?);
            if args.get("to").is_some_and(|to| !to.is_null()) {
                bail!(
                    "a batch names a destination by a Card: pass `after`, `side_of` or `before` instead of `to`"
                );
            }
            let named: Vec<_> = ["after", "side_of", "before"]
                .into_iter()
                .filter(|name| args.get(*name).is_some_and(|v| !v.is_null()))
                .collect();
            if named.len() != 1 {
                bail!("move_card in a batch takes exactly one of `after`, `side_of` or `before`");
            }
            canonical[named[0]] = json!(string_arg(args, named[0])?);
            canonical["alone"] = json!(optional_bool(args, "alone")?);
        }
        "insert_card" => {
            canonical["before"] = json!(string_arg(args, "before")?);
            let (part, card_type) = successor_part_type(args)?;
            canonical["type"] = json!(card_type.id());
            canonical["facet"] = json!(part.as_ref().map(|p| p.facet.id()));
            canonical["emphasis"] = json!(part.and_then(|p| p.emphasis).map(Emphasis::id));
            canonical["term"] = json!(term_for_type(args, card_type)?);
            canonical_create_levels(args, &mut canonical, false)?;
            canonical["title"] = json!(title_arg(args)?);
            canonical["body"] = json!(optional_string(args, "body")?);
        }
        "delete_card" => {
            if args.get("at").is_none_or(Value::is_null)
                && args.get("card_id").is_some_and(Value::is_string)
            {
                let map = canonical.as_object_mut().expect("an object");
                for key in ["confirm", "plan_hash", "expected_revision", "preview", "op_key"] {
                    map.remove(key);
                }
                canonical["card_id"] = json!(string_arg(args, "card_id")?);
                let children = optional_string(args, "children")?;
                canonical["children"] = json!(if children.is_empty() {
                    "reattach".to_string()
                } else {
                    children
                });
                let into = optional_string(args, "into")?;
                canonical["into"] = json!((!into.is_empty()).then_some(into));
            } else {
                canonical["at"] = json!(string_arg(args, "at")?);
                let into = optional_string(args, "into")?;
                canonical["into"] = json!((!into.is_empty()).then_some(into));
            }
        }
        "create_connection_card" => {
            canonical["tree"] = json!(string_arg(args, "tree")?);
            let edge = optional_string(args, "edge")?;
            canonical["edge"] = json!(if edge.is_empty() {
                "direct".to_string()
            } else {
                edge
            });
            let card_type = optional_string(args, "type")?;
            canonical["type"] = json!(if card_type.is_empty() {
                "idea".to_string()
            } else {
                card_type
            });
            canonical["title"] = json!(optional_string(args, "title")?);
            canonical["body"] = json!(optional_string(args, "body")?);
        }
        "move_placement" | "move_coordinate" | "reorder_coordinates" | "detach_coordinate" => {
            let map = canonical.as_object_mut().expect("an object");
            for key in ["confirm", "plan_hash", "expected_revision", "preview", "op_key"] {
                map.remove(key);
            }
        }
        // Span, outline, reorder and relink items (S4 #232, S5 #233): an omitted `through` is the
        // span of one Card, so it is written out; lists keep their order.
        "move_span" | "delete_span" => {
            let from = string_arg(args, "from")?;
            let through = optional_string(args, "through")?;
            canonical["through"] = json!(if through.is_empty() { from.clone() } else { through });
            canonical["from"] = json!(from);
            if name == "move_span" {
                let named: Vec<_> = ["after", "side_of", "before"]
                    .into_iter()
                    .filter(|key| args.get(*key).is_some_and(|v| !v.is_null()))
                    .collect();
                if named.len() != 1 {
                    bail!("move_span takes exactly one of `after`, `side_of` or `before`");
                }
                canonical[named[0]] = json!(string_arg(args, named[0])?);
            } else {
                let into = optional_string(args, "into")?;
                canonical["into"] = json!((!into.is_empty()).then_some(into));
            }
        }
        "indent" | "outdent" => {
            let at = string_arg(args, "at")?;
            let through = optional_string(args, "through")?;
            canonical["through"] = json!(if through.is_empty() { at.clone() } else { through });
            canonical["at"] = json!(at);
        }
        "reorder" => {
            canonical["parent"] = json!(string_arg(args, "parent")?);
            if args.get("side").is_some() == args.get("direct").is_some() {
                bail!("reorder takes exactly one of `side` or `direct`");
            }
        }
        "relink" => {
            canonical["from"] = json!(string_arg(args, "from")?);
            canonical["to"] = json!(string_arg(args, "to")?);
            if args.get("sources").is_none() {
                canonical["sources"] = Value::Null;
            }
        }
        other => bail!("unsupported batch tool `{other}`"),
    }
    if crate::tree_ops::is_structural(name) {
        canonical.as_object_mut().expect("an object").remove("confirm");
    }
    Ok(canonical)
}

fn canonical_create_levels(args: &Value, canonical: &mut Value, defaults: bool) -> Result<()> {
    // Preserve the hashes of older inserts that omitted these fields.
    if defaults || args.get("level").is_some() {
        let (level, hub_level) = parse_level_arg(args.get("level"))?;
        canonical["level"] = json!(level.flatten().map(Level::id)
            .or(hub_level.flatten().map(crate::hub::HubLevel::id)));
    }
    if args.get("hub_level").is_some() {
        canonical["hub_level"] = json!(optional_hub_level(args)?.map(crate::hub::HubLevel::id));
    }
    if defaults || args.get("form").is_some() {
        canonical["form"] = json!(optional_form(args)?.flatten().map(crate::math::MathForm::id));
    }
    Ok(())
}

pub(crate) fn optional_bool(args: &Value, name: &str) -> Result<bool> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => bail!("argument `{name}` must be a boolean"),
    }
}

pub(crate) fn string_arg(args: &Value, name: &str) -> Result<String> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .with_context(|| format!("missing string argument `{name}`"))
}

pub(crate) fn literature_type_arg(args: &Value) -> Result<Option<LiteratureType>> {
    match args.get("literature_type") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => LiteratureType::parse(value).map(Some),
        Some(_) => bail!("argument `literature_type` must be a string"),
    }
}

pub(crate) fn optional_string(args: &Value, name: &str) -> Result<String> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => bail!("argument `{name}` must be a string"),
    }
}

pub(crate) fn title_arg(args: &Value) -> Result<String> {
    let title = string_arg(args, "title")?;
    let title = title.trim();
    if title.is_empty() || title.contains(['\n', '\r']) {
        bail!("title must be non-empty single-line text");
    }
    Ok(title.to_string())
}

pub(crate) fn optional_workspace(args: &Value) -> Result<Option<Workspace>> {
    match args.get("workspace") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if value == "all" => Ok(None),
        Some(Value::String(value)) => Workspace::parse(value).map(Some),
        Some(_) => bail!("argument `workspace` must be a string"),
    }
}

/// New trees go to the agent Workspace; naming another one is refused.
/// The Workspace a create names, without deciding Access: the batch path serves the owner too, and
/// its writers check Access themselves (S6 #234).
pub(crate) fn requested_workspace(args: &Value) -> Result<Workspace> {
    Ok(optional_workspace(args)?.unwrap_or(Workspace::Agent))
}

pub(crate) fn optional_card_type(args: &Value) -> Result<Option<CardType>> {
    match args.get("type") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => CardType::parse(value).map(Some),
        Some(_) => bail!("argument `type` must be a string"),
    }
}

/// The Term name field: absent preserves, null or a trimmed-empty string clears, a string sets.
pub(crate) fn optional_term(args: &Value) -> Result<Option<Option<String>>> {
    crate::term::parse_field(args.get("term"))
}

/// A Term name is only valid on a Term Card; a create request that names one on another type is an
/// invalid field, not a silent typo (S07, #149).
pub(crate) fn term_for_type(args: &Value, card_type: CardType) -> Result<Option<String>> {
    let term = optional_term(args)?.flatten();
    crate::term::ensure_on_type(term.as_deref(), card_type)?;
    Ok(term)
}

/// `None` when absent; `Some(None)` for null, an empty string, or `none`,
/// which clears a Math form.
pub(crate) fn optional_form(args: &Value) -> Result<Option<Option<crate::math::MathForm>>> {
    match args.get("form") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => crate::math::parse_optional_form(value).map(Some),
        Some(_) => bail!("argument `form` must be a string"),
    }
}

/// `None` when absent; `Some(None)` for an empty string or `none`, which
/// clears a facet.
pub(crate) fn optional_facet(args: &Value) -> Result<Option<Option<Facet>>> {
    match args.get("facet") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => crate::model::parse_optional(value).map(Some),
        Some(_) => bail!("argument `facet` must be a string"),
    }
}

/// `None` when absent; `Some(None)` for an empty string, `none`, or
/// `regular`, which clears an emphasis.
pub(crate) fn optional_emphasis(args: &Value) -> Result<Option<Option<Emphasis>>> {
    match args.get("emphasis") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => crate::model::parse_optional_emphasis(value).map(Some),
        Some(_) => bail!("argument `emphasis` must be a string"),
    }
}

fn unchanged_card(conn: &Connection, at: &str, base: Option<&str>) -> Result<Card> {
    let card = crate::load_card(conn, at)?;
    if let Some(base) = base
        && base != card.text.as_ref()
    {
        bail!("card `{at}` changed since it was opened; reload it and try again");
    }
    Ok(card)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CardLinks {
    /// Live canonical target addresses in first-authored order (ordinary + Term), deduplicated.
    pub(crate) links: Vec<String>,
    /// Live canonical targets cited by a Term use in first-authored order, deduplicated.
    pub(crate) term_use_targets: Vec<String>,
    /// Live canonical targets cited by both forms, in `links` order.
    pub(crate) ordinary_and_term: Vec<String>,
    /// Target byte ranges of all Link occurrences in authored order.
    pub(crate) authored_target_spans: Vec<(u32, u32)>,
    /// Byte ranges of ordinary Links in authored order plus optional index into `links`, so
    /// announced RelationKind cue scanning runs lazily only for cards whose summary is serialized.
    ordinary_spans: Vec<(u32, u32, Option<u32>)>,
}

#[derive(Default)]
struct GuiModelLinks {
    imports: Vec<(String, crate::model::ImportMode)>,
    rests_on: Vec<String>,
}

fn gui_model_imports(
    body: &str,
    links: &[crate::link::LinkOccurrence<'_>],
) -> Vec<(String, crate::model::ImportMode)> {
    use crate::model::{ImportMode, named_section_lines};

    let mut seen = BTreeSet::new();
    let mut imports = Vec::new();
    for line in named_section_lines(body, &["引入"]).into_iter().flatten() {
        let text = line.trim();
        let text = text.strip_prefix(['-', '*', '+'])
            .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
            .map_or(text, str::trim_start);
        if text.is_empty() {
            continue;
        }
        let start = text.as_ptr() as usize - body.as_ptr() as usize;
        let end = start + text.len();
        let first = links.partition_point(|link| link.macro_range.start < start);
        let target = links[first..].iter()
            .take_while(|link| link.macro_range.end <= end)
            .find(|link| link.form == LinkForm::Ordinary)
            .map(|link| link.target);
        if let Some(target) = target
            && seen.insert(target)
        {
            let mode = if text.starts_with("单卡") { ImportMode::Card } else { ImportMode::Block };
            imports.push((target.to_string(), mode));
        }
    }
    imports
}

/// The Card content, structure and indexes shared across appearance revisions.
pub(crate) struct SnapshotCore {
    /// Permanent handles of promoted native Cards: `{handle → current address}`.
    pub(crate) aliases: BTreeMap<String, String>,
    pub(crate) cards: Vec<Card>,
    address_index: HashMap<String, usize>,
    card_links: Vec<CardLinks>,
    gui_model_links: HashMap<usize, GuiModelLinks>,
    gui_excerpts: OnceLock<Vec<OnceLock<String>>>,
    gui_model_heads: OnceLock<BTreeMap<String, String>>,
    broken_link_count: usize,
    card_digests: OnceLock<Vec<[u8; 32]>>,
    hub_index: OnceLock<crate::hub::HubIndex>,
    pub(crate) by_address: BTreeMap<String, Card>,
    /// Stable Card and Home tree identities, by the Card row of this read.
    filings: BTreeMap<i64, CardFiling>,
    connection_coord_parents: HashMap<String, (Option<String>, String, Option<i64>)>,
    tree_keys_by_id: OnceLock<BTreeMap<String, String>>,
    /// Positions in `cards`, indexed on first use by filing tree or live Card UUID.
    cards_by_tree: OnceLock<BTreeMap<String, Vec<usize>>>,
    card_by_id: OnceLock<HashMap<String, usize>>,
    pub(crate) parsed: BTreeMap<String, crate::ParsedCard>,
    pub(crate) lifecycle: LinkLifecycle,
    pub(crate) inbound: BTreeMap<String, BTreeSet<String>>,
    /// The inbound sources of each target that write at least one ordinary Link to it, so the GUI
    /// can present Reverse links apart from Term uses (S11, #153; design 10.3).
    reverse_inbound: BTreeMap<String, BTreeSet<String>>,
    /// The inbound sources of each target that write a Term use to it, with the authored label of
    /// the first such use. Kept apart from ordinary Reverse links, like the generated sections.
    term_inbound: BTreeMap<String, BTreeMap<String, String>>,
    /// The active Lock facts of the same read: which Cards an active Lock promises and which it
    /// pins. It arrives with the Cards and the revision, so a projection never mixes revisions.
    lock: crate::tree_lock::LockView,
    /// Each Card's address, title, and body in lower case, in `cards` order, made on the
    /// first search; a Snapshot kept across requests then folds case only once.
    folded: OnceLock<Vec<Folded>>,
    /// The short meaning each current Term head publishes in its list's table, keyed by the head's
    /// address, made on the first ask (S13, #156; design 15.2). A quiet Term link in the reader
    /// offers this row's meaning, so the answer comes from the same read as the Cards.
    term_meanings: OnceLock<BTreeMap<String, String>>,
    /// Model membership and imports, indexed on the first Model lookup.
    model_index: OnceLock<crate::model::ModelIndex>,
    /// Theory membership and Math dependencies, indexed on the first Math report.
    math_index: OnceLock<crate::math::MathIndex>,
    #[cfg(test)]
    model_index_builds: AtomicUsize,
    #[cfg(test)]
    math_index_builds: AtomicUsize,
    #[cfg(test)]
    citers_builds: AtomicUsize,
    /// The declared Literature types of the same read, by Card row.
    literature_types: BTreeMap<i64, LiteratureType>,
}

/// Every Card with its parsed text, Link graph and appearance at a given archive stamp.
pub(crate) struct Snapshot {
    core: Arc<SnapshotCore>,
    styles: Arc<ArchiveStyles>,
    stamp: crate::link_index::ArchiveStamp,
    /// The fingerprint, made on the first ask and kept for the GUI heartbeat and entry search.
    fingerprint: OnceLock<String>,
    /// Every Card's serialized summary, built lazily for the graph (#243). Tree answers reuse it
    /// when available.
    summaries: OnceLock<Summaries>,
}

impl std::ops::Deref for Snapshot {
    type Target = SnapshotCore;

    fn deref(&self) -> &SnapshotCore {
        &self.core
    }
}

// Existing fixtures edit fields directly on freshly built Snapshots.
#[cfg(test)]
impl std::ops::DerefMut for Snapshot {
    fn deref_mut(&mut self) -> &mut SnapshotCore {
        Arc::get_mut(&mut self.core).expect("test fixture has a unique Snapshot core")
    }
}

/// The serialized Card summaries of one Snapshot (#243).
pub(crate) struct Summaries {
    /// One serialized [`Snapshot::summary`] per Card, in `cards` order.
    json: Vec<String>,
    /// Each tree's members (positions in `cards`).
    trees: BTreeMap<String, Vec<usize>>,
    /// The whole graph answer, made on the first ask.
    graph: OnceLock<String>,
}

impl Summaries {
    /// The `/api/graph` answer: `{"nodes": [every summary]}`.
    pub(crate) fn graph(&self) -> &str {
        self.graph.get_or_init(|| format!("{{\"nodes\":[{}]}}", self.json.join(",")))
    }

    /// The summaries of one tree as a JSON array, or `None` for a tree with no Cards.
    pub(crate) fn tree_cards(&self, tree: &str) -> Option<String> {
        let members = self.trees.get(tree)?;
        let parts: Vec<&str> = members.iter().map(|&at| self.json[at].as_str()).collect();
        Some(format!("[{}]", parts.join(",")))
    }
}

struct Folded {
    address: String,
    title: String,
    body: String,
    title_chars: u32,
    root_or_hub: bool,
}

pub(crate) fn search_doc_title_chars(title: &str) -> u32 {
    // SQLite's maximum text size is below u32::MAX bytes.
    title.chars().count() as u32
}

struct LexicalQuery<'a> {
    needle: &'a str,
    terms: Vec<&'a str>,
    compact: String,
}

struct LexicalMatch<'a> {
    score: i64,
    field: &'static str,
    body_term: Option<&'a str>,
}

impl<'a> LexicalQuery<'a> {
    fn new(needle: &'a str) -> Self {
        let terms = needle.split_whitespace().collect::<Vec<_>>();
        let compact = terms.concat();
        Self {
            needle,
            terms,
            compact,
        }
    }

    fn score(
        &self,
        address: &str,
        title: &str,
        body: &str,
        title_chars: u32,
        root_or_hub: bool,
    ) -> Option<LexicalMatch<'a>> {
        let mut score = 0_i64;
        let mut field = "body";
        let mut body_term = None;
        for &term in &self.terms {
            let in_title = title.contains(term);
            let in_address = address.contains(term);
            let in_body = body.matches(term).take(5).count() as i64;
            if !in_title && !in_address && in_body == 0 {
                return None;
            }
            if in_title {
                score += if title.starts_with(term) { 300 } else { 200 };
                field = "title";
            }
            if in_address {
                score += if address == term {
                    800
                } else if address.starts_with(term) {
                    120
                } else {
                    40
                };
                if field == "body" {
                    field = "address";
                }
            }
            if in_body > 0 {
                score += 20 + 2 * in_body;
                body_term.get_or_insert(term);
            }
        }
        // The whole title, written with or without the spaces between the words.
        if title == self.needle
            || title
                .split_whitespace()
                .flat_map(str::bytes)
                .eq(self.compact.bytes())
        {
            score += 1000;
        }
        if root_or_hub {
            score += 40;
        }
        score -= i64::from(title_chars) / 8;
        Some(LexicalMatch {
            score,
            field,
            body_term,
        })
    }
}

struct SearchDoc {
    address_bytes: std::ops::Range<usize>,
    title_bytes: std::ops::Range<usize>,
    body_bytes: std::ops::Range<usize>,
    title_chars: u32,
    row_id: i64,
    digest: [u8; 32],
    address: String,
    title: String,
    workspace: Workspace,
    card_type: CardType,
    model_facet: Option<Facet>,
    emphasis: Option<Emphasis>,
    level: Option<&'static str>,
    form: Option<crate::math::MathForm>,
    kind: &'static str,
    root_or_hub: bool,
}

struct SearchShard {
    tree_id: String,
    tree_rev: u64,
    tree_key: String,
    tree_title: String,
    docs: Vec<SearchDoc>,
    bytes: Box<[u8]>,
    // Reserved for the optional filter after benchmarking the byte scan.
    #[allow(dead_code)]
    signatures: Option<Box<[[u64; 64]]>>,
}

fn append_search_field(bytes: &mut Vec<u8>, text: &str) -> std::ops::Range<usize> {
    let start = bytes.len();
    bytes.extend_from_slice(text.to_lowercase().as_bytes());
    let end = bytes.len();
    bytes.push(0);
    start..end
}

impl SearchShard {
    fn load(conn: &Connection, tree_id: String, tree_rev: u64) -> Result<Self> {
        let tree_key: String = conn
            .prepare_cached("SELECT public_key FROM trees WHERE tree_id = ?1")?
            .query_row([&tree_id], |row| row.get(0))?;
        let root_address = crate::tree_root_address(&tree_key);
        let mut tree_title = String::new();
        let mut docs = Vec::new();
        let mut bytes = Vec::new();
        // Drive the read by the tree's coordinates. A mounted Card is read only at its Filing.
        let mut stmt = conn.prepare_cached(
            "SELECT c.row_id, COALESCE(c.location, c.citation_key), c.citation_key,
                    c.is_topic, c.is_lit, c.bibtex, c.text, c.workspace, c.card_type,
                    c.model_facet, c.model_emphasis, c.model_level, c.hub_level,
                    c.math_form, c.term_name, lt.literature_type
             FROM coordinates f
             CROSS JOIN card_identity i ON i.card_id = f.card_id
                 AND i.filing_coord_id = f.coord_id AND i.status = 'live'
             CROSS JOIN cards c ON c.row_id = i.card_row
             LEFT JOIN literature_types lt ON lt.row_id = c.row_id
             WHERE f.tree_id = ?1",
        )?;
        let mut rows = stmt.query([&tree_id])?;
        while let Some(row) = rows.next()? {
            let card = crate::card_from_row(row)?;
            let parsed = crate::parse_card_text(&card.text)?;
            if card.address == root_address {
                tree_title.clone_from(&parsed.title);
            }
            let literature_type = if card.is_lit {
                let stored: Option<String> = row.get(15)?;
                Some(stored.as_deref().map(LiteratureType::parse).transpose()?.unwrap_or_default().id())
            } else {
                None
            };
            docs.push(SearchDoc {
                address_bytes: append_search_field(&mut bytes, &card.address),
                title_bytes: append_search_field(&mut bytes, &parsed.title),
                body_bytes: append_search_field(&mut bytes, &parsed.body),
                title_chars: search_doc_title_chars(&parsed.title),
                row_id: card.row_id,
                digest: card_digest(&card, literature_type),
                title: parsed.title,
                workspace: card.workspace,
                card_type: card.card_type,
                emphasis: card.emphasis,
                level: card.level_id(),
                form: card.form,
                kind: kind(&card),
                root_or_hub: crate::is_tree_root(&card) || card.card_type == CardType::Hub,
                model_facet: card.facet,
                address: card.address,
            });
        }
        Ok(Self {
            tree_id,
            tree_rev,
            tree_key,
            tree_title,
            docs,
            bytes: bytes.into_boxed_slice(),
            signatures: None,
        })
    }

    fn folded_text(&self) -> &str {
        // SAFETY: The buffer is built exclusively by append_search_field, which appends UTF-8
        // from str::to_lowercase and a NUL byte. The buffer is never mutated after construction.
        unsafe { std::str::from_utf8_unchecked(&self.bytes) }
    }

    fn matches<'a>(
        &'a self,
        query: &'a LexicalQuery<'a>,
    ) -> impl Iterator<Item = (&'a SearchDoc, LexicalMatch<'a>)> + 'a {
        let text = self.folded_text();
        self.docs.iter().filter_map(move |doc| {
            // Only authored bytes within a field can match, even when the query contains NUL.
            let found = query.score(
                &text[doc.address_bytes.clone()],
                &text[doc.title_bytes.clone()],
                &text[doc.body_bytes.clone()],
                doc.title_chars,
                doc.root_or_hub,
            )?;
            Some((doc, found))
        })
    }
}

/// The retained plain matches and the counts computed before the page limit.
pub(crate) struct SearchCandidates {
    rows: Vec<(i64, Value, Option<String>)>,
    workspaces: BTreeMap<&'static str, usize>,
    types: BTreeMap<&'static str, usize>,
    total: usize,
    legacy: Option<(String, Option<Workspace>, Option<CardType>, usize)>,
}

pub(crate) struct SearchLexicalHit {
    pub(crate) address: String,
    pub(crate) score: i64,
    pub(crate) field: &'static str,
    pub(crate) body_term: Option<String>,
}

pub(crate) struct EntryLexicalMatches {
    pub(crate) hits: Vec<SearchLexicalHit>,
    pub(crate) model_heads: Vec<i64>,
    pub(crate) tree_titles: BTreeMap<String, String>,
    pub(crate) digests: Arc<[[u8; 32]]>,
}

/// Folded lexical text keyed by the stable UUID of each Card's Filing tree.
#[derive(Clone, Default)]
pub(crate) struct SearchCache {
    archive_id: String,
    reset_gen: u64,
    shards: HashMap<String, Arc<SearchShard>>,
    ordered_digests: Option<Arc<[[u8; 32]]>>,
    #[cfg(test)]
    last_rebuilt: usize,
}

impl SearchCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Refresh dirty Filing shards and return the unfiltered result rows of [`Snapshot::find`].
    /// Revisions, rebuilt text, snippets and Locks all come from the caller's read transaction.
    pub(crate) fn find_in_tx(
        &mut self,
        conn: &Connection,
        archive_id: &str,
        reset_gen: u64,
        query: &str,
        limit: usize,
    ) -> Result<Vec<Value>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut found = self.find_filtered_in_tx(conn, archive_id, reset_gen, query, None, None, limit)?;
        let rows = found["results"].as_array_mut().expect("search returns result rows");
        Ok(std::mem::take(rows))
    }

    pub(crate) fn find_filtered_in_tx(
        &mut self,
        conn: &Connection,
        archive_id: &str,
        reset_gen: u64,
        query: &str,
        workspace: Option<Workspace>,
        card_type: Option<CardType>,
        limit: usize,
    ) -> Result<Value> {
        if conn.is_autocommit() {
            let tx = conn.unchecked_transaction()?;
            let result = self.find_filtered_in_tx(&tx, archive_id, reset_gen, query, workspace, card_type, limit)?;
            tx.commit()?;
            return Ok(result);
        }
        let candidates = self.match_filtered_in_tx(conn, archive_id, reset_gen, query, workspace, card_type, limit)?;
        hydrate_search_results(conn, candidates)
    }

    fn refresh_in_tx(&mut self, conn: &Connection, archive_id: &str, reset_gen: u64) -> Result<bool> {
        if self.archive_id != archive_id || self.reset_gen != reset_gen {
            self.clear();
            self.archive_id = archive_id.to_string();
            self.reset_gen = reset_gen;
        }
        #[cfg(test)]
        {
            self.last_rebuilt = 0;
        }
        let revisions = crate::coord::tree_revs(conn)?;
        let old_len = self.shards.len();
        self.shards
            .retain(|_, shard| revisions.contains_key(&shard.tree_id));
        if self.shards.len() != old_len {
            self.ordered_digests = None;
        }
        if revisions.is_empty()
            && crate::coord::schema_version(conn)?.as_deref() != Some(crate::coord::SCHEMA_VERSION)
        {
            return Ok(false);
        }
        for (tree_id, tree_rev) in revisions {
            if self
                .shards
                .get(&tree_id)
                .is_some_and(|shard| shard.tree_rev == tree_rev)
            {
                continue;
            }
            let shard = Arc::new(SearchShard::load(conn, tree_id.clone(), tree_rev)?);
            self.shards.insert(tree_id, shard);
            self.ordered_digests = None;
            #[cfg(test)]
            {
                self.last_rebuilt += 1;
            }
        }
        Ok(true)
    }

    /// Count and select cached hits. The caller can release the cache lock before hydration
    /// while keeping the same read transaction open.
    pub(crate) fn match_filtered_in_tx(
        &mut self,
        conn: &Connection,
        archive_id: &str,
        reset_gen: u64,
        query: &str,
        workspace: Option<Workspace>,
        card_type: Option<CardType>,
        limit: usize,
    ) -> Result<SearchCandidates> {
        let mut candidates = SearchCandidates {
            rows: Vec::new(),
            workspaces: BTreeMap::new(),
            types: BTreeMap::new(),
            total: 0,
            legacy: None,
        };
        let needle = query.trim().to_lowercase();
        let lexical = LexicalQuery::new(&needle);
        if lexical.terms.is_empty() {
            #[cfg(test)]
            {
                self.last_rebuilt = 0;
            }
            return Ok(candidates);
        }
        if !self.refresh_in_tx(conn, archive_id, reset_gen)? {
            // Unmigrated archives have no per-tree revisions to cache against.
            candidates.legacy = Some((query.to_string(), workspace, card_type, limit));
            return Ok(candidates);
        }
        let mut matches = Vec::new();
        for shard in self.shards.values() {
            for (doc, found) in shard.matches(&lexical) {
                let workspace_matches = workspace.is_none_or(|workspace| workspace == doc.workspace);
                let type_matches = card_type.is_none_or(|card_type| card_type == doc.card_type);
                if type_matches {
                    *candidates.workspaces.entry(doc.workspace.id()).or_default() += 1;
                }
                if workspace_matches {
                    *candidates.types.entry(doc.card_type.id()).or_default() += 1;
                }
                if workspace_matches && type_matches {
                    matches.push((shard, doc, found));
                }
            }
        }
        candidates.total = matches.len();
        // Ties use the binary address order of Snapshot::find.
        matches.sort_unstable_by(|(_, a, left), (_, b, right)| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| a.address.cmp(&b.address))
        });
        matches.truncate(limit);
        candidates.rows = matches.into_iter()
            .map(|(shard, doc, found)| {
                let row = json!({
                    "address": doc.address,
                    "title": doc.title,
                    "kind": doc.kind,
                    "type": doc.card_type.id(),
                    "facet": doc.model_facet.as_ref().map(Facet::id),
                    "emphasis": doc.emphasis.map(Emphasis::id),
                    "level": doc.level,
                    "form": doc.form.map(crate::math::MathForm::id),
                    "workspace": doc.workspace.id(),
                    "tree": shard.tree_key,
                    "tree_title": shard.tree_title,
                    "field": found.field,
                    "score": found.score,
                });
                (doc.row_id, row, found.body_term.map(str::to_string))
            })
            .collect();
        Ok(candidates)
    }

    pub(crate) fn match_entry_in_tx(
        &mut self,
        conn: &Connection,
        archive_id: &str,
        reset_gen: u64,
        query: &str,
        model_title_matches: impl Fn(&str) -> bool,
    ) -> Result<Option<EntryLexicalMatches>> {
        if !self.refresh_in_tx(conn, archive_id, reset_gen)? {
            return Ok(None);
        }
        let needle = query.trim().to_lowercase();
        let lexical = LexicalQuery::new(&needle);
        let mut hits = Vec::new();
        let mut model_heads = Vec::new();
        if !lexical.terms.is_empty() {
            for shard in self.shards.values() {
                hits.extend(shard.matches(&lexical).map(|(doc, found)| SearchLexicalHit {
                    address: doc.address.clone(),
                    score: found.score,
                    field: found.field,
                    body_term: found.body_term.map(str::to_string),
                }));
                model_heads.extend(shard.docs.iter().filter(|doc| {
                    doc.card_type == CardType::Model && doc.model_facet.is_none()
                        && model_title_matches(&doc.title)
                }).map(|doc| doc.row_id));
            }
        }
        let shards = &self.shards;
        let digests = self.ordered_digests.get_or_insert_with(|| {
            let mut docs = shards.values().flat_map(|shard| &shard.docs).collect::<Vec<_>>();
            docs.sort_unstable_by(|a, b| a.address.cmp(&b.address));
            docs.into_iter().map(|doc| doc.digest).collect::<Vec<_>>().into()
        });
        let tree_titles = shards.values()
            .map(|shard| (shard.tree_key.clone(), shard.tree_title.clone()))
            .collect();
        Ok(Some(EntryLexicalMatches { hits, model_heads, tree_titles, digests: Arc::clone(digests) }))
    }

    #[cfg(test)]
    pub(crate) fn stats(&self) -> (usize, usize) {
        (self.shards.len(), self.last_rebuilt)
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Read original prose and active Locks for retained cached results, in the matching read view.
pub(crate) fn hydrate_search_results(conn: &Connection, candidates: SearchCandidates) -> Result<Value> {
    if let Some((query, workspace, card_type, limit)) = candidates.legacy {
        let mut found = Snapshot::load(conn)?.find(&query, workspace, card_type, limit);
        found["mode"] = json!(crate::entry::Mode::Plain.id());
        return Ok(found);
    }
    let mut results = Vec::with_capacity(candidates.rows.len());
    if !candidates.rows.is_empty() {
        let row_ids: Vec<_> = candidates.rows.iter().map(|(row_id, _, _)| *row_id).collect();
        let locks = crate::tree_lock::LockView::read(conn, Some(&row_ids))?;
        let mut stmt = conn.prepare_cached(
            "SELECT c.row_id, c.text FROM json_each(?1) hit
             CROSS JOIN cards c ON c.row_id = hit.value",
        )?;
        let mut texts = stmt.query_map([serde_json::to_string(&row_ids)?], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?.collect::<rusqlite::Result<HashMap<_, _>>>()?;
        for (row_id, mut row, body_term) in candidates.rows {
            let text = texts.remove(&row_id).context("search hit missing from read transaction")?;
            let parsed = crate::parse_card_text(&text)?;
            row["snippet"] = json!(search_snippet(&parsed.body, body_term.as_deref()));
            crate::tree_lock::decorate_card(&mut row, row_id, &locks);
            results.push(row);
        }
    }
    Ok(json!({
        "mode": crate::entry::Mode::Plain.id(), "results": results, "total": candidates.total,
        "workspaces": candidates.workspaces, "types": candidates.types,
    }))
}

fn card_digest(card: &Card, literature_type: Option<&str>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for field in [
        Some(card.address.as_str()),
        Some(card.text.as_ref()),
        card.bibtex.as_deref(),
        Some(card.workspace.id()),
        Some(card.card_type.id()),
        card.facet.as_ref().map(Facet::id),
        card.emphasis.map(Emphasis::id),
        card.level_id(),
        card.form.map(crate::math::MathForm::id),
        card.term_name.as_deref(),
        literature_type,
    ] {
        Snapshot::hash_field(&mut hasher, field);
    }
    hasher.finalize().into()
}

fn styles_dictionary(styles: &ArchiveStyles) -> Value {
    Value::Object(styles.styles.iter().map(|(id, style)| (id.clone(), style.value())).collect())
}

fn archive_fingerprint(revision: u64, styles: &ArchiveStyles, digests: &[[u8; 32]]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(revision.to_le_bytes());
    hasher.update([0]);
    let appearance = json!({
        "styles": styles_dictionary(styles),
        "card_styles": styles.card_styles,
        "tree_styles": styles.tree_styles,
    });
    hasher.update(appearance.to_string().as_bytes());
    hasher.update([0]);
    for digest in digests {
        hasher.update(digest);
    }
    hasher.finalize().iter().take(12).map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn search_archive_fingerprint(conn: &Connection, digests: &[[u8; 32]]) -> Result<String> {
    let revision = crate::link_index::revision(conn)?;
    let styles = card_style::read_archive_styles(conn)?;
    Ok(archive_fingerprint(revision, &styles, digests))
}

/// One Card the plain lexical search matches: its position in [`SnapshotCore::cards`], its score,
/// and where it matched. [`Snapshot::find`] renders these rows; the entry-first search in
/// `src/entry.rs` reuses the same match set and score, so one lexical computation feeds both
/// the GUI's plain presentation and the ranked entry results (D015, D048, D206).
#[derive(Clone, Debug)]
pub(crate) struct Lexical {
    pub(crate) order: usize,
    pub(crate) score: i64,
    pub(crate) field: &'static str,
    pub(crate) body_term: Option<String>,
}

#[derive(Debug)]
pub(crate) struct LoadCancelled;

impl std::fmt::Display for LoadCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("snapshot load cancelled")
    }
}

impl std::error::Error for LoadCancelled {}

impl Snapshot {
    pub(crate) fn read(root: &Path) -> Result<Self> {
        let conn = crate::open_existing_db(root)?;
        Self::load(&conn)
    }

    /// Read Cards, Locks, styles and the archive stamp in one SQLite read transaction.
    pub(crate) fn load(conn: &Connection) -> Result<Self> {
        Self::load_cancellable(conn, None)
    }

    pub(crate) fn load_cancellable(conn: &Connection, cancel: Option<&AtomicBool>) -> Result<Self> {
        if !conn.is_autocommit() {
            return Self::from_connection(conn, cancel);
        }
        let read = conn.unchecked_transaction()?;
        let snapshot = Self::from_connection(&read, cancel)?;
        read.commit()?;
        Ok(snapshot)
    }

    fn from_connection(conn: &Connection, cancel: Option<&AtomicBool>) -> Result<Self> {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(anyhow::Error::new(LoadCancelled));
        }
        let cards = crate::load_cards(conn)?;
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(anyhow::Error::new(LoadCancelled));
        }
        let lock = crate::tree_lock::LockView::read(conn, None)?;
        let stamp = crate::link_index::read_stamp(conn)?;
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(anyhow::Error::new(LoadCancelled));
        }
        let aliases = crate::coord::aliases(conn)?;
        let snapshot =
            Self::from_cards_aliased_cancellable(cards, lock, stamp.revision, aliases, cancel)?
                .with_literature_types(crate::literature::stored_types(conn)?);
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(anyhow::Error::new(LoadCancelled));
        }
        let snapshot = snapshot.with_filings(conn, None)?;
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(anyhow::Error::new(LoadCancelled));
        }
        let mut snapshot = snapshot.with_card_styles(conn)?;
        snapshot.stamp = stamp;
        Ok(snapshot)
    }

    pub(crate) fn with_filings(mut self, conn: &Connection, rows: Option<&[i64]>) -> Result<Self> {
        let filings = card_style::read_filings(conn, rows)?;
        self.set_filings(filings, HashMap::new());
        Ok(self)
    }

    fn set_filings(
        &mut self,
        filings: BTreeMap<i64, CardFiling>,
        connection_coord_parents: HashMap<String, (Option<String>, String, Option<i64>)>,
    ) {
        let core = Arc::get_mut(&mut self.core)
            .expect("filings are set before sharing the Snapshot core");
        core.filings = filings;
        core.connection_coord_parents = connection_coord_parents;
        core.tree_keys_by_id = OnceLock::new();
        core.cards_by_tree = OnceLock::new();
        core.card_by_id = OnceLock::new();
        self.summaries = OnceLock::new();
    }

    pub(crate) fn with_card_styles(mut self, conn: &Connection) -> Result<Self> {
        self.styles = Arc::new(card_style::read_archive_styles(conn)?);
        Ok(self)
    }

    pub(crate) fn with_reloaded_styles(&self, stamp: crate::link_index::ArchiveStamp, styles: ArchiveStyles) -> Self {
        Self {
            core: Arc::clone(&self.core),
            styles: Arc::new(styles),
            stamp,
            fingerprint: OnceLock::new(),
            summaries: OnceLock::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn same_core(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.core, &other.core)
    }

    #[cfg(test)]
    pub(crate) fn with_filing_trees(mut self, trees: BTreeMap<i64, String>) -> Self {
        self.set_filings(
            trees.into_iter()
                .map(|(row_id, tree_key)| {
                    let role = crate::coord::TreeRole::of_address(&tree_key);
                    (
                        row_id,
                        CardFiling {
                            card_id: String::new(),
                            tree_id: tree_key.clone(),
                            tree_key,
                            role,
                            workspace: Workspace::Human,
                            filing_coord_id: String::new(),
                            parent_coord_id: None,
                            filing_edge: crate::coord::EdgeKind::Direct,
                        },
                    )
                })
                .collect(),
            HashMap::new(),
        );
        self
    }

    pub(crate) fn filing(&self, row_id: i64) -> Option<&CardFiling> {
        self.filings.get(&row_id)
    }

    /// Find the nearest same-tree Filing ancestor through any intervening mounts.
    pub(crate) fn connection_filing_parent_row_with(
        &self,
        parents: &HashMap<String, (Option<String>, String, Option<i64>)>,
        card: &Card,
    ) -> Option<i64> {
        use crate::coord::{EdgeKind, TreeRole};

        let filing = self.filing(card.row_id)?;
        if filing.role != TreeRole::Connection || filing.filing_edge == EdgeKind::Root {
            return None;
        }
        let mut visited = HashSet::from([filing.filing_coord_id.as_str()]);
        let mut cur = filing.parent_coord_id.as_deref();
        while let Some(coord_id) = cur {
            if !visited.insert(coord_id) {
                break;
            }
            let (next_parent, coord_tree_id, filing_row) = parents.get(coord_id)?;
            if coord_tree_id != &filing.tree_id {
                break;
            }
            if let Some(row) = *filing_row {
                return Some(row);
            }
            cur = next_parent.as_deref();
        }
        None
    }

    pub(crate) fn card_id(&self, row_id: i64) -> Option<&str> {
        self.filing(row_id).map(|home| home.card_id.as_str())
    }

    pub(crate) fn filing_tree<'a>(&'a self, card: &'a Card) -> &'a str {
        self.filing(card.row_id)
            .map(|home| home.tree_key.as_str())
            .unwrap_or_else(|| crate::tree_id(&card.address))
    }

    pub(crate) fn tree_key_by_id(&self, id: &str) -> Option<&str> {
        self.tree_keys_by_id
            .get_or_init(|| {
                let mut keys = BTreeMap::new();
                for home in self.filings.values() {
                    if !keys.contains_key(&home.tree_id) {
                        keys.insert(home.tree_id.clone(), home.tree_key.clone());
                    }
                }
                keys
            })
            .get(id)
            .map(String::as_str)
    }

    fn index_cards_by_tree(&self) -> BTreeMap<String, Vec<usize>> {
        let mut trees = BTreeMap::<String, Vec<usize>>::new();
        for (index, card) in self.cards.iter().enumerate() {
            trees
                .entry(self.filing_tree(card).to_string())
                .or_default()
                .push(index);
        }
        trees
    }

    pub(crate) fn cards_by_tree(&self, tree: &str) -> &[usize] {
        self.cards_by_tree
            .get_or_init(|| self.index_cards_by_tree())
            .get(tree)
            .map_or(&[], Vec::as_slice)
    }

    pub(crate) fn card_by_id(&self, id: &str) -> Option<&Card> {
        self.card_by_id
            .get_or_init(|| {
                self.cards
                    .iter()
                    .enumerate()
                    .filter_map(|(index, card)| {
                        self.card_id(card.row_id)
                            .filter(|id| !id.is_empty())
                            .map(|id| (id.to_string(), index))
                    })
                    .collect()
            })
            .get(id)
            .map(|&index| &self.cards[index])
    }

    pub(crate) fn with_literature_types(mut self, types: BTreeMap<i64, LiteratureType>) -> Self {
        let core = Arc::get_mut(&mut self.core)
            .expect("Literature types are set before sharing the Snapshot core");
        core.literature_types = types;
        self
    }

    /// A Literature Card's type (`others` until one is declared); `None` for every other Card.
    pub(crate) fn literature_type(&self, card: &Card) -> Option<&'static str> {
        card.is_lit
            .then(|| self.literature_types.get(&card.row_id).copied().unwrap_or_default().id())
    }

    /// Shared domain calculations over a complete request context, with the archive's live handle
    /// aliases. The GUI keeps loading the full archive; indexed MCP readers supply only relevant Cards
    /// and the [`crate::tree_lock::LockView`] of those same rows, so neither can silently show a real
    /// archive's Lock state as empty (R207, S03-AC04).
    ///
    /// A promoted native Card cited as `[[~7#4]]` lives at `3/6`: a Link spelled with the handle
    /// reaches the Card.
    pub(crate) fn from_cards_aliased(
        cards: Vec<Card>,
        lock: crate::tree_lock::LockView,
        revision: u64,
        aliases: BTreeMap<String, String>,
    ) -> Result<Self> {
        Self::from_cards_aliased_cancellable(cards, lock, revision, aliases, None)
    }

    fn from_cards_aliased_cancellable(
        cards: Vec<Card>,
        lock: crate::tree_lock::LockView,
        revision: u64,
        aliases: BTreeMap<String, String>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Self> {
        let mut parsed = BTreeMap::new();
        let mut bodies: Vec<Arc<str>> = Vec::with_capacity(cards.len());
        let mut address_index = HashMap::with_capacity(cards.len());
        for (index, card) in cards.iter().enumerate() {
            if index & 255 == 0 && cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return Err(anyhow::Error::new(LoadCancelled));
            }
            let entry = crate::parse_card_text(&card.text)?;
            bodies.push(Arc::clone(&entry.body));
            parsed.insert(card.address.clone(), entry);
            address_index.insert(card.address.clone(), index);
        }
        let lifecycle =
            crate::link_lifecycle_from_parsed(&cards, &parsed)?.with_aliases(aliases.clone());
        let is_term_head: Vec<bool> = cards
            .iter()
            .map(|card| lifecycle.is_term_head(&card.address))
            .collect();
        let by_address: BTreeMap<String, Card> = cards
            .iter()
            .map(|card| (card.address.clone(), card.clone()))
            .collect();
        let mut all_in: Vec<Vec<u32>> = vec![Vec::new(); cards.len()];
        let mut rev_in: Vec<Vec<u32>> = vec![Vec::new(); cards.len()];
        let mut term_in: Vec<Vec<(u32, String)>> = vec![Vec::new(); cards.len()];
        let mut broken_link_count = 0;
        let mut card_links = vec![CardLinks::default(); cards.len()];
        let mut gui_model_links = HashMap::new();
        let mut forms = HashMap::<usize, (bool, bool, u32)>::new();
        let mut link_target_indices = Vec::<usize>::new();
        for (index, ((card, body), links)) in cards.iter().zip(&bodies).zip(&mut card_links).enumerate() {
            if index & 255 == 0 && cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return Err(anyhow::Error::new(LoadCancelled));
            }
            if !body.contains("[[") && !body.contains("]]") {
                continue;
            }
            let link_body = LinkBody::parse(body)?;
            let occurrences = link_body.occurrences();
            if occurrences.is_empty() {
                continue;
            }
            links.authored_target_spans.reserve(occurrences.len());
            forms.clear();
            link_target_indices.clear();
            let mut model_links = GuiModelLinks::default();
            if card.card_type == CardType::Model && card.facet.is_none() && body.contains("引入") {
                model_links.imports = gui_model_imports(body, occurrences);
            }
            let track_rests_on = card.card_type == CardType::Model && card.facet.is_some();
            let mut previous_kind = None;
            for occurrence in occurrences {
                links.authored_target_spans.push((
                    occurrence.target_range.start as u32,
                    occurrence.target_range.end as u32,
                ));
                let target_idx = address_index.get(occurrence.target).copied().or_else(|| {
                    aliases
                        .get(occurrence.target)
                        .and_then(|address| address_index.get(address).copied())
                });
                let broken = match target_idx {
                    None => true,
                    Some(idx) => occurrence.form == LinkForm::Term && !is_term_head[idx],
                };
                if broken {
                    broken_link_count += 1;
                }
                if occurrence.form == LinkForm::Ordinary {
                    let kind_for_model = if track_rests_on {
                        Some(crate::model::ordinary_link_kind(
                            body,
                            occurrence.macro_range.start,
                            occurrence.macro_range.end,
                            &mut previous_kind,
                        ))
                    } else {
                        None
                    };
                    let Some(target_idx) = target_idx else {
                        links.ordinary_spans.push((
                            occurrence.macro_range.start as u32,
                            occurrence.macro_range.end as u32,
                            None,
                        ));
                        continue;
                    };
                    let target = cards[target_idx].address.as_str();
                    let (ordinary, term, link_pos) = forms.entry(target_idx).or_insert_with(|| {
                        let idx = links.links.len() as u32;
                        links.links.push(target.to_string());
                        link_target_indices.push(target_idx);
                        (false, false, idx)
                    });
                    let link_pos = *link_pos;
                    if !*ordinary {
                        if !*term {
                            all_in[target_idx].push(index as u32);
                        }
                        rev_in[target_idx].push(index as u32);
                        *ordinary = true;
                    }
                    links.ordinary_spans.push((
                        occurrence.macro_range.start as u32,
                        occurrence.macro_range.end as u32,
                        Some(link_pos),
                    ));
                    if kind_for_model == Some(crate::model::RelationKind::RestsOn) {
                        model_links.rests_on.push(target.to_string());
                    }
                } else {
                    let Some(target_idx) = target_idx else {
                        continue;
                    };
                    let target = cards[target_idx].address.as_str();
                    let (ordinary, term, _) = forms.entry(target_idx).or_insert_with(|| {
                        let idx = links.links.len() as u32;
                        links.links.push(target.to_string());
                        link_target_indices.push(target_idx);
                        (false, false, idx)
                    });
                    if !*term {
                        if !*ordinary {
                            all_in[target_idx].push(index as u32);
                        }
                        term_in[target_idx].push((
                            index as u32,
                            occurrence.label.unwrap_or_default().to_string(),
                        ));
                        links.term_use_targets.push(target.to_string());
                        *term = true;
                    }
                }
            }
            links.ordinary_and_term.extend(
                links.links.iter().zip(&link_target_indices)
                    .filter(|(_, target_idx)| {
                        let (ordinary, term, _) = forms[target_idx];
                        ordinary && term
                    })
                    .map(|(target, _)| target.clone()),
            );
            if !model_links.imports.is_empty() || !model_links.rests_on.is_empty() {
                gui_model_links.insert(index, model_links);
            }
        }
        let mut inbound: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut reverse_inbound: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut term_inbound: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for (target_idx, target_card) in cards.iter().enumerate() {
            if !all_in[target_idx].is_empty() {
                inbound.insert(
                    target_card.address.clone(),
                    all_in[target_idx]
                        .iter()
                        .map(|&src| cards[src as usize].address.clone())
                        .collect(),
                );
            }
            if !rev_in[target_idx].is_empty() {
                reverse_inbound.insert(
                    target_card.address.clone(),
                    rev_in[target_idx]
                        .iter()
                        .map(|&src| cards[src as usize].address.clone())
                        .collect(),
                );
            }
            if !term_in[target_idx].is_empty() {
                term_inbound.insert(
                    target_card.address.clone(),
                    term_in[target_idx]
                        .drain(..)
                        .map(|(src, label)| (cards[src as usize].address.clone(), label))
                        .collect(),
                );
            }
        }
        Ok(Self {
            core: Arc::new(SnapshotCore {
                aliases,
                cards,
                address_index,
                card_links,
                gui_model_links,
                gui_excerpts: OnceLock::new(),
                gui_model_heads: OnceLock::new(),
                broken_link_count,
                card_digests: OnceLock::new(),
                hub_index: OnceLock::new(),
                by_address,
                filings: BTreeMap::new(),
                connection_coord_parents: HashMap::new(),
                tree_keys_by_id: OnceLock::new(),
                cards_by_tree: OnceLock::new(),
                card_by_id: OnceLock::new(),
                parsed,
                lifecycle,
                inbound,
                reverse_inbound,
                term_inbound,
                lock,
                folded: OnceLock::new(),
                term_meanings: OnceLock::new(),
                model_index: OnceLock::new(),
                math_index: OnceLock::new(),
                #[cfg(test)]
                model_index_builds: AtomicUsize::new(0),
                #[cfg(test)]
                math_index_builds: AtomicUsize::new(0),
                #[cfg(test)]
                citers_builds: AtomicUsize::new(0),
                literature_types: BTreeMap::new(),
            }),
            styles: Arc::new(ArchiveStyles::default()),
            stamp: crate::link_index::ArchiveStamp {
                revision,
                ..Default::default()
            },
            fingerprint: OnceLock::new(),
            summaries: OnceLock::new(),
        })
    }

    /// The stored address an authored target or a typed address names: itself, or the current
    /// address of a promoted Card named by its permanent handle.
    pub(crate) fn canonical<'a>(&'a self, at: &'a str) -> &'a str {
        if self.by_address.contains_key(at) {
            return at;
        }
        self.aliases.get(at).map(String::as_str).unwrap_or(at)
    }

    pub(crate) fn broken_link_count(&self) -> usize {
        self.broken_link_count
    }

    pub(crate) fn card_links(&self, address: &str) -> Option<&CardLinks> {
        self.address_index
            .get(self.canonical(address))
            .map(|&index| &self.card_links[index])
    }

    pub(crate) fn hubs_of(&self, address: &str) -> Vec<Value> {
        self.hub_index
            .get_or_init(|| crate::hub::hub_index(self))
            .get(self.canonical(address))
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn stamp(&self) -> &crate::link_index::ArchiveStamp {
        &self.stamp
    }

    /// The archive revision of the read that made this Snapshot.
    pub(crate) fn revision(&self) -> u64 {
        self.stamp.revision
    }

    pub(crate) fn content_revision(&self) -> u64 {
        self.stamp.content_revision_saturating()
    }

    pub(crate) fn appearance_writes(&self) -> u64 {
        self.stamp.appearance_writes
    }

    pub(crate) fn spread_writes(&self) -> u64 {
        self.stamp.spread_writes
    }

    pub(crate) fn archive_styles(&self) -> &ArchiveStyles {
        &self.styles
    }

    /// The active Lock facts of the read that made this Snapshot.
    pub(crate) fn lock(&self) -> &crate::tree_lock::LockView {
        &self.lock
    }

    /// Attach this read's active Lock facts to one Card projection (R205, R208).
    pub(crate) fn decorate(&self, value: &mut Value, row_id: i64) {
        crate::tree_lock::decorate_card(value, row_id, &self.lock);
    }

    /// Whether an active Lock promises this Card, so a client sees `writable` as false.
    pub(crate) fn locked(&self, row_id: i64) -> bool {
        self.lock.is_locked(row_id)
    }

    pub(crate) fn card_style_ids(&self, card_id: &str) -> &[String] {
        self.styles.card_style_ids(card_id)
    }

    pub(crate) fn card_styles(&self, card_id: &str) -> Vec<&CardStyle> {
        self.styles.card_styles(card_id)
    }

    pub(crate) fn tree_style(&self, tree_id: &str) -> Option<&CardStyle> {
        self.styles.tree_style(tree_id)
    }

    pub(crate) fn tree_hue(&self, tree_id: &str, role: crate::coord::TreeRole) -> u16 {
        card_style::tree_hue(tree_id, role)
    }

    pub(crate) fn decorate_appearance(&self, value: &mut Value, row_id: i64) {
        self.styles.decorate_card(value, self.filing(row_id));
    }

    pub(crate) fn decorate_station(&self, value: &mut Value, row_id: i64) {
        self.styles.decorate_station(value, self.filing(row_id));
    }

    pub(crate) fn collect_styles(
        &self,
        dictionary: &mut serde_json::Map<String, Value>,
        value: &Value,
    ) {
        self.styles.collect_styles(dictionary, value);
    }

    pub(crate) fn styles_dictionary(&self) -> Value {
        styles_dictionary(&self.styles)
    }

    fn hash_field(hasher: &mut Sha256, field: Option<&str>) {
        let len = field.map_or(u64::MAX, |text| text.len() as u64);
        hasher.update(len.to_le_bytes());
        if let Some(text) = field {
            hasher.update(text.as_bytes());
        }
    }

    fn card_digests(&self) -> &[[u8; 32]] {
        self.card_digests.get_or_init(|| {
            self.cards
                .iter()
                .map(|card| card_digest(card, self.literature_type(card)))
                .collect()
        })
    }

    /// Changes whenever a Card or style changes, or a Lock, note, reseal or recorded fault advances the
    /// archive revision, so open windows can follow edits and metadata-only changes made from the
    /// shell, a Session, the MCP server or another browser. Made once per Snapshot and kept.
    pub(crate) fn fingerprint(&self) -> String {
        self.fingerprint
            .get_or_init(|| archive_fingerprint(self.revision(), &self.styles, self.card_digests()))
            .clone()
    }

    pub(crate) fn title(&self, address: &str) -> String {
        self.parsed
            .get(address)
            .map(|parsed| parsed.title.clone())
            .unwrap_or_default()
    }

    pub(crate) fn workspace(&self, address: &str) -> Option<Workspace> {
        self.by_address.get(address).map(|card| card.workspace)
    }

    /// A short reference to another Card: its address, title, and Workspace, with the active Lock
    /// facts of this read (R208: the GUI's navigation rows).
    pub(crate) fn reference(&self, address: &str) -> Value {
        let mut value = json!({
            "address": address,
            "title": self.title(address),
            "workspace": self.workspace(address).map(Workspace::id),
        });
        if let Some(card) = self.by_address.get(address) {
            self.decorate(&mut value, card.row_id);
        }
        value
    }

    pub(crate) fn outbound(&self, address: &str) -> Vec<Value> {
        let Some(parsed) = self.parsed.get(address) else {
            return Vec::new();
        };
        let Ok(body) = LinkBody::parse(&parsed.body) else {
            return Vec::new();
        };
        self.outbound_from_parsed(&body)
    }

    fn outbound_from_parsed(&self, body: &LinkBody<'_>) -> Vec<Value> {
        let mut positions = BTreeMap::<&str, (usize, crate::link::LinkForm)>::new();
        let mut rows: Vec<Value> = Vec::new();
        for occurrence in body.occurrences() {
            let target = self.canonical(occurrence.target);
            let form = occurrence.form;
            if let Some(&(position, first_form)) = positions.get(target) {
                if form != first_form {
                    rows[position]["ordinary_and_term"] = json!(true);
                }
                continue;
            }
            positions.insert(target, (rows.len(), form));
            let term = form == crate::link::LinkForm::Term;
            let mut value = json!({
                "address": target,
                "title": self.title(target),
                "workspace": self.workspace(target).map(Workspace::id),
                "broken": !self.by_address.contains_key(target),
                "form": if term { "term" } else { "ordinary" },
            });
            if term {
                value["kind"] = json!("term");
                value["label"] = json!(occurrence.label);
            }
            rows.push(value);
        }
        rows
    }

    /// A fingerprint per filing tree, made directly from Card content and navigation facts.
    pub(crate) fn tree_prints(&self) -> BTreeMap<String, String> {
        let mut trees: BTreeMap<&str, Sha256> = BTreeMap::new();
        let digests = self.card_digests();
        for (index, card) in self.cards.iter().enumerate() {
            let hasher = trees.entry(self.filing_tree(card)).or_default();
            hasher.update(digests[index]);
            let inbound = self.inbound.get(&card.address).map_or(0, BTreeSet::len);
            hasher.update((inbound as u64).to_le_bytes());
            let lock = self.lock().lock_of(card.row_id);
            hasher.update([u8::from(lock.is_some())]);
            if let Some(lock) = lock {
                hasher.update(lock.lock_id.to_le_bytes());
                Self::hash_field(hasher, Some(&lock.tree));
                Self::hash_field(hasher, Some(&lock.since));
            }
            let pins = self.lock().pinned_by(card.row_id);
            hasher.update((pins.len() as u64).to_le_bytes());
            for tree in pins {
                Self::hash_field(hasher, Some(tree));
            }
        }
        trees
            .into_iter()
            .map(|(tree, hasher)| {
                let fingerprint = hasher
                    .finalize()
                    .iter()
                    .take(12)
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                (tree.to_string(), fingerprint)
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn summaries_initialized(&self) -> bool {
        self.summaries.get().is_some()
    }

    /// Every Card's serialized summary, built once (#243).
    pub(crate) fn summaries(&self) -> &Summaries {
        self.summaries.get_or_init(|| {
            let json: Vec<String> = self
                .cards
                .iter()
                .map(|card| self.summary(card).to_string())
                .collect();
            Summaries {
                json,
                trees: self.cards_by_tree.get().cloned()
                    .unwrap_or_else(|| self.index_cards_by_tree()),
                graph: OnceLock::new(),
            }
        })
    }

    /// The serialized summaries of one filing tree, in Snapshot order.
    pub(crate) fn tree_cards_raw(&self, tree: &str) -> Option<String> {
        if let Some(summaries) = self.summaries.get() {
            return summaries.tree_cards(tree);
        }
        let parts: Vec<String> = self
            .cards_by_tree(tree)
            .iter()
            .map(|&index| self.summary(&self.cards[index]).to_string())
            .collect();
        (!parts.is_empty()).then(|| format!("[{}]", parts.join(",")))
    }

    pub(crate) fn tree_cards_gui_raw(&self, tree: &str) -> Option<String> {
        let members = self.cards_by_tree(tree);
        if members.is_empty() {
            return None;
        }
        let mut raw = String::from("[");
        for (position, &index) in members.iter().enumerate() {
            if position != 0 {
                raw.push(',');
            }
            raw.push_str(&self.summary_for_gui_tree(&self.cards[index]).to_string());
        }
        raw.push(']');
        Some(raw)
    }

    pub(crate) fn gui_excerpt(&self, card: &Card) -> &str {
        let excerpts = self.gui_excerpts
            .get_or_init(|| (0..self.cards.len()).map(|_| OnceLock::new()).collect());
        excerpts[self.address_index[&card.address]]
            .get_or_init(|| excerpt(&self.parsed[&card.address].body))
    }

    pub(crate) fn summary_for_gui_tree(&self, card: &Card) -> Value {
        let body = &self.parsed[&card.address].body;
        let links = self.card_links(&card.address).expect("summary Card is in the Snapshot");
        let filing = self.filing(card.row_id);
        let mut value = json!({
            "address": card.address,
            "tree": self.filing_tree(card),
            "workspace": card.workspace.id(),
            "title": self.title(&card.address),
            "kind": kind(card),
            "type": card.card_type.id(),
            "edge": edge(card),
            "parent": crate::parent_location(&card.address),
            "excerpt": self.gui_excerpt(card),
            "inbound": self.inbound.get(&card.address).map_or(0, BTreeSet::len),
            "card_id": filing.map(|home| &home.card_id),
            "home_tree_id": filing.map(|home| &home.tree_id),
            "can_style_card": Access::Owner.can_write(card.workspace),
        });
        for (field, text) in [
            ("facet", card.facet.as_ref().map(Facet::id)),
            ("emphasis", card.emphasis.map(Emphasis::id)),
            ("level", card.level_id()),
            ("form", card.form.map(crate::math::MathForm::id)),
        ] {
            if let Some(text) = text {
                value[field] = json!(text);
            }
        }
        if card.facet.is_some()
            && let Some(head) = self.gui_model_heads.get_or_init(|| self.index_gui_model_heads()).get(&card.address)
        {
            value["head"] = json!(head);
        }
        if let Some(literature_type) = self.literature_type(card) {
            value["literature_type"] = json!(literature_type);
        }
        if crate::entry::is_restatement_entry(body) {
            value["restatement"] = json!(true);
        }
        for (field, targets) in [
            ("links", &links.links),
            ("term_use_targets", &links.term_use_targets),
            ("ordinary_and_term", &links.ordinary_and_term),
        ] {
            if !targets.is_empty() {
                value[field] = json!(targets);
            }
        }
        if !links.ordinary_spans.is_empty() {
            let kinds = crate::model::announced_kinds_from_spans(body, &links.ordinary_spans, &links.links);
            if !kinds.is_empty() {
                value["kinds"] = Value::Object(kinds.into_iter()
                    .map(|(target, kind)| (target, json!(kind)))
                    .collect());
            }
        }
        if card.card_type == CardType::Term {
            if let Some(name) = card.term_name.as_deref() {
                value["term"] = json!(name);
                match crate::term::place(&card.address, name, &|at| {
                    Ok(self.by_address.get(at).map(|card| (card.card_type, card.term_name.clone())))
                }) {
                    Ok(Some(placed)) => {
                        value["term_role"] = json!(placed.role.id());
                        value["term_list"] = json!(placed.list);
                    }
                    Ok(None) => value["term_role"] = json!(crate::term::Role::Unfiled.id()),
                    Err(_) => {}
                }
            } else {
                value["term_role"] = json!(crate::term::Role::List.id());
                value["term_list"] = json!(card.address);
            }
        }
        if let Some(lock) = self.lock.lock_of(card.row_id) {
            value["lock"] = json!({"lock_id": lock.lock_id, "tree": lock.tree, "since": lock.since});
        }
        let pins = self.lock.pinned_by(card.row_id);
        if !pins.is_empty() {
            value["pinned_by"] = json!(pins);
        }
        value
    }

    /// Select the same first head as ModelIndex: the filed head, then linked or importing
    /// heads in Folgezettel order. The GUI only needs this first head.
    fn index_gui_model_heads(&self) -> BTreeMap<String, String> {
        use crate::model::{ImportMode, address_order, find_head, in_block};

        let mut filed = BTreeMap::new();
        let mut parts = BTreeMap::<&str, Vec<&str>>::new();
        for card in self.cards.iter().filter(|card| card.card_type == CardType::Model
            && card.facet.is_some() && !crate::coord::is_handle(&card.address))
        {
            if let Some(head) = find_head(crate::parent_location(&card.address), |at| {
                self.by_address.get(at).map(|card| (card.card_type, card.facet.is_some()))
            }) {
                let head = self.by_address[&head].address.as_str();
                filed.insert(card.address.as_str(), head);
                parts.entry(head).or_default().push(&card.address);
            }
        }
        let mut first = filed.clone();
        let mut heads: Vec<_> = self.cards.iter().filter(|card| card.card_type == CardType::Model
            && card.facet.is_none() && !crate::coord::is_handle(&card.address)).collect();
        heads.sort_by(|a, b| address_order(&a.address, &b.address));
        for head in heads {
            let head = head.address.as_str();
            let index = self.address_index[head];
            let imports = self.gui_model_links.get(&index).map_or(&[][..], |links| links.imports.as_slice());
            let declared: BTreeSet<_> = imports.iter()
                .map(|(target, _)| self.canonical(target)).collect();
            for target in self.card_links[index].links.iter().map(String::as_str) {
                let card = &self.by_address[target];
                if card.card_type == CardType::Model && card.facet.is_some()
                    && !crate::coord::is_handle(target) && !declared.contains(target)
                    && self.reverse_inbound.get(target).is_some_and(|sources| sources.contains(head))
                {
                    first.entry(target).or_insert(head);
                }
            }
            for (target, mode) in imports {
                let target = self.canonical(target);
                let mut block: Vec<&str> = match filed.get(target).copied() {
                    Some(home) if home != head && *mode == ImportMode::Block => {
                        parts[home].iter().copied().filter(|part| in_block(part, target)).collect()
                    }
                    Some(home) if home != head => vec![target],
                    None if target != head && *mode == ImportMode::Block => {
                        parts.get(target).cloned().unwrap_or_default()
                    }
                    _ => continue,
                };
                if let Some(home) = filed.get(target).copied()
                    && *mode == ImportMode::Block
                {
                    let mut seen: BTreeSet<_> = block.iter().copied().collect();
                    let mut next = 0;
                    while let Some(&part) = block.get(next) {
                        next += 1;
                        let dependencies = self.gui_model_links.get(&self.address_index[part])
                            .map_or(&[][..], |links| links.rests_on.as_slice());
                        for dependency in dependencies {
                            let dependency = dependency.as_str();
                            if filed.get(dependency) == Some(&home) && seen.insert(dependency) {
                                block.push(dependency);
                            }
                        }
                    }
                }
                for part in block {
                    first.entry(part).or_insert(head);
                }
            }
        }
        first.into_iter().map(|(part, head)| (part.to_string(), head.to_string())).collect()
    }

    pub(crate) fn summary(&self, card: &Card) -> Value {
        let parent = crate::parent_location(&card.address);
        let body = &self.parsed[&card.address].body;
        let links = self.card_links(&card.address).expect("summary Card is in the Snapshot");
        let kinds = crate::model::announced_kinds_from_spans(body, &links.ordinary_spans, &links.links)
            .into_iter()
            .map(|(target, kind)| (target, Value::String(kind.to_string())))
            .collect::<serde_json::Map<_, _>>();
        let mut value = json!({
            "address": card.address,
            "tree": self.filing_tree(card),
            "workspace": card.workspace.id(),
            "title": self.title(&card.address),
            "kind": kind(card),
            "type": card.card_type.id(),
            "facet": card.facet.as_ref().map(Facet::id),
            "emphasis": card.emphasis.map(Emphasis::id),
            "level": card.level_id(),
            "form": card.form.map(crate::math::MathForm::id),
            "head": self.model_head(card),
            "edge": edge(card),
            "parent": parent,
            "excerpt": excerpt(body),
            "restatement": crate::entry::is_restatement_entry(body),
            "links": links.links,
            "kinds": kinds,
            "term_use_targets": links.term_use_targets,
            "inbound": self.inbound.get(&card.address).map_or(0, BTreeSet::len),
        });
        let filing = self.filing(card.row_id);
        value["card_id"] = json!(filing.map(|home| &home.card_id));
        value["home_tree_id"] = json!(filing.map(|home| &home.tree_id));
        value["home_tree_key"] = json!(filing.map(|home| &home.tree_key));
        value["home_role"] = json!(filing.map(|home| home.role.id()));
        value["style_ids"] = json!(filing
            .map(|home| self.card_style_ids(&home.card_id))
            .unwrap_or(&[]));
        value["tree_style_id"] = json!(filing
            .and_then(|home| self.tree_style(&home.tree_id))
            .map(|style| &style.style_id));
        if let Some(literature_type) = self.literature_type(card) {
            value["literature_type"] = json!(literature_type);
        }
        if !links.ordinary_and_term.is_empty() {
            value["ordinary_and_term"] = json!(links.ordinary_and_term);
        }
        // Only a Term Card carries its exact name and a computed Term role and list, so every
        // other Card keeps its existing summary shape (S14, #161; design 15.1).
        if card.card_type == CardType::Term {
            value["term"] = json!(card.term_name);
            if let Some(name) = card.term_name.as_deref() {
                match crate::term::place(&card.address, name, &|at| {
                    Ok(self
                        .by_address
                        .get(at)
                        .map(|card| (card.card_type, card.term_name.clone())))
                }) {
                    Ok(Some(placed)) => {
                        value["term_role"] = json!(placed.role.id());
                        value["term_list"] = json!(placed.list);
                    }
                    Ok(None) => {
                        value["term_role"] = json!(crate::term::Role::Unfiled.id());
                        value["term_list"] = json!(null);
                    }
                    // A defensive placement fault is reported by the whole-list read; a summary
                    // keeps no invented role.
                    Err(_) => {}
                }
            } else {
                value["term_role"] = json!(crate::term::Role::List.id());
                value["term_list"] = json!(card.address);
            }
        }
        self.decorate(&mut value, card.row_id);
        value
    }
    /// Every tree root, with its Workspace, Zone, size, how many Event
    /// Cards, Finding Cards, Term Cards, and models (Model Cards, not counting
    /// their parts) it holds, and whether an active Lock governs it (R204,
    /// S03-AC01; the sixth Card type in S14, #161).
    pub(crate) fn trees(&self) -> Vec<Value> {
        // Every Card's tree in one pass: with many Connection roots a scan of all Cards per root
        // would cost roots × Cards (docs/connection-trees-free-proposal.md D3).
        let mut by_tree: BTreeMap<&str, Vec<&Card>> = BTreeMap::new();
        for member in &self.cards {
            let tree = self.filing_tree(member);
            if crate::coord::is_handle(tree) || crate::is_tree_member(&member.address, tree) {
                by_tree.entry(tree).or_default().push(member);
            }
        }
        self.cards
            .iter()
            .filter(|card| crate::is_tree_root(card))
            .map(|card| {
                let tree = self.filing_tree(card);
                let members: &[&Card] = by_tree.get(tree).map(Vec::as_slice).unwrap_or(&[]);
                // A model counts once: its Model Card, not its parts.
                let typed = |card_type: CardType| {
                    members
                        .iter()
                        .filter(|member| member.card_type == card_type && member.facet.is_none())
                        .count()
                };
                json!({
                    "tree": tree,
                    "root": card.address,
                    "workspace": card.workspace.id(),
                    "kind": zone(card),
                    "literature_type": self.literature_type(card),
                    "title": self.title(&card.address),
                    "excerpt": excerpt(&self.parsed[&card.address].body),
                    "count": members.len(),
                    "events": typed(CardType::Event),
                    "findings": typed(CardType::Finding),
                    "models": typed(CardType::Model),
                    "terms": typed(CardType::Term),
                    "locked": self.locked(card.row_id),
                })
            })
            .collect()
    }

    /// The Model Card a Model part belongs to first (the one it is filed
    /// under, else the first that links it); `None` for any other Card. Only an ordinary Link
    /// makes a Model Card take a part in (S16, #158; design 10.2): a Term use names a word, not
    /// an argument.
    pub(crate) fn model_head(&self, card: &Card) -> Option<String> {
        card.facet.as_ref()?;
        self.model_heads_at(&card.address).first().cloned()
    }

    /// The structure of the model a Card belongs to: its Model Card, its
    /// parts, the kinded relations between them, its loose parts, and its
    /// Links with Cards outside it. Membership, relations, and neighbours read ordinary Links
    /// only, so a Term use never joins, relates, or reaches around a model (S16, #158).
    pub(crate) fn model(&self, address: &str) -> Option<Value> {
        self.model_in(address, None)
    }

    /// The model a Card belongs to, read as a member of `prefer` when it is one: the GUI keeps the
    /// model the reader came from when it opens a part that model shares with others.
    pub(crate) fn model_in(&self, address: &str, prefer: Option<&str>) -> Option<Value> {
        let at = self.canonical(address);
        let card = self.by_address.get(at)?;
        if card.card_type != CardType::Model || crate::coord::is_handle(at) {
            return None;
        }
        let membership = self.model_index();
        let resolve = |target: &str| self.canonical(target).to_string();
        crate::model::structure_in_indexed(
            at,
            prefer.map(|head| self.canonical(head)),
            &self.by_address,
            &self.parsed,
            &self.reverse_inbound,
            &resolve,
            membership,
            || crate::math::View {
                by_address: &self.by_address,
                parsed: &self.parsed,
                inbound: &self.reverse_inbound,
                membership,
                index: self.math_index.get_or_init(|| {
                    #[cfg(test)]
                    self.math_index_builds.fetch_add(1, Ordering::Relaxed);
                    crate::math::MathIndex::new(&self.by_address, &self.parsed, &resolve)
                }),
                resolve: &resolve,
                #[cfg(test)]
                citers_builds: &self.citers_builds,
            },
        )
    }

    /// The models a Card belongs to, its home model first.
    pub(crate) fn model_heads(&self, address: &str) -> Vec<String> {
        self.model_heads_at(address).to_vec()
    }

    fn model_heads_at(&self, address: &str) -> &[String] {
        let canon = self.canonical(address);
        let Some(card) = self.by_address.get(canon) else {
            return &[];
        };
        if card.card_type != CardType::Model || crate::coord::is_handle(canon) {
            return &[];
        }
        if card.facet.is_none() {
            return std::slice::from_ref(&card.address);
        }
        self.model_index().heads(canon)
    }

    fn model_index(&self) -> &crate::model::ModelIndex {
        self.model_index.get_or_init(|| {
            #[cfg(test)]
            self.model_index_builds.fetch_add(1, Ordering::Relaxed);
            crate::model::ModelIndex::new(&self.by_address, &self.parsed, &|target| {
                self.canonical(target).to_string()
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn model_index_builds(&self) -> usize {
        self.model_index_builds.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn math_index_builds(&self) -> usize {
        self.math_index_builds.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn citers_builds(&self) -> usize {
        self.citers_builds.load(Ordering::Relaxed)
    }

    /// The direct child Side successors of a Regular Card.
    pub(crate) fn sides(&self, card: &Card) -> Vec<Value> {
        self.sides_head_and_count(card, true).0
    }

    pub(crate) fn sides_head_and_count(&self, card: &Card, all: bool) -> (Vec<Value>, usize) {
        if crate::is_tree_root(card) {
            return (Vec::new(), 0);
        }
        let prefix = format!("{}|", card.address);
        let mut sides = self
            .by_address
            .range(prefix.clone()..)
            .map(|(address, _)| address.as_str())
            .take_while(|address| address.starts_with(&prefix))
            .filter(|address| {
                // A suffix with another `|` is a descendant of the immediate Side child.
                crate::valid_side_label(&address[prefix.len()..])
            });
        if all {
            let references = sides.map(|address| self.reference(address)).collect::<Vec<_>>();
            let count = references.len();
            return (references, count);
        }
        let Some(first) = sides.next() else {
            return (Vec::new(), 0);
        };
        let count = 1 + sides.count();
        (vec![self.reference(first)], count)
    }

    pub(crate) fn inbound_refs(&self, address: &str) -> Vec<Value> {
        self.inbound_head_and_count(address, 0, true).0
    }

    pub(crate) fn inbound_head_and_count(
        &self,
        address: &str,
        limit: usize,
        all: bool,
    ) -> (Vec<Value>, usize) {
        self.inbound_set_head_and_count(self.inbound.get(address), limit, all)
    }

    /// The Cards that write an ordinary Link to `address`, apart from Term uses (S11, #153). The
    /// generated `## Reverse links` section lists the same sources for the same reason.
    pub(crate) fn reverse_links(&self, address: &str) -> Vec<Value> {
        self.reverse_links_head_and_count(address, 0, true).0
    }

    pub(crate) fn reverse_links_head_and_count(
        &self,
        address: &str,
        limit: usize,
        all: bool,
    ) -> (Vec<Value>, usize) {
        self.inbound_set_head_and_count(self.reverse_inbound.get(address), limit, all)
    }

    fn inbound_set_head_and_count(
        &self,
        sources: Option<&BTreeSet<String>>,
        limit: usize,
        all: bool,
    ) -> (Vec<Value>, usize) {
        let Some(sources) = sources else {
            return (Vec::new(), 0);
        };
        let count = sources.len();
        let head = sources
            .iter()
            .take(if all { count } else { limit })
            .map(|source| self.reference(source))
            .collect();
        (head, count)
    }

    /// The Cards that write a Term use to `address`, in address order, each with the authored
    /// label its first use wrote (S11, #153). They are listed apart from ordinary Reverse links,
    /// as the generated `## Term uses` section is.
    #[cfg(test)]
    pub(crate) fn term_uses(&self, address: &str) -> Vec<Value> {
        self.term_uses_head_and_count(address, 0, true).0
    }

    pub(crate) fn term_uses_head_and_count(
        &self,
        address: &str,
        limit: usize,
        all: bool,
    ) -> (Vec<Value>, usize) {
        let Some(sources) = self.term_inbound.get(address) else {
            return (Vec::new(), 0);
        };
        let count = sources.len();
        let head = sources
            .iter()
            .take(if all { count } else { limit })
            .map(|(source, label)| {
                let mut value = self.reference(source);
                value["label"] = json!(label);
                value
            })
            .collect();
        (head, count)
    }

    pub(crate) fn inbound_near(&self, card: &Card) -> Option<Vec<String>> {
        let tree = self.filing_tree(card);
        let near: Vec<String> = self
            .inbound
            .get(&card.address)
            .into_iter()
            .flatten()
            .filter(|&address| {
                self.by_address
                    .get(address)
                    .is_some_and(|source| self.filing_tree(source) == tree)
            })
            .take(17)
            .cloned()
            .collect();
        (near.len() <= 16).then_some(near)
    }

    /// The short meaning a current Term head publishes in its list's table (S13, #156; design
    /// 15.2): the `意思` cell of the exact row the head's name matches. `None` for a Card that is
    /// no current Term head, or whose list holds no row for it.
    pub(crate) fn term_meaning(&self, address: &str) -> Option<&str> {
        self.term_meanings().get(address).map(String::as_str)
    }

    /// The computed Term facts of one Card for the reader (S13, #156): its role and the list it
    /// belongs to, titled for the quiet head metadata. A Card of another type carries none, so
    /// every ordinary Card read keeps its existing shape.
    pub(crate) fn term_facts(&self, address: &str) -> Result<Option<Value>> {
        let Some(card) = self.by_address.get(address) else {
            return Ok(None);
        };
        if card.card_type != CardType::Term {
            return Ok(None);
        }
        let Some(name) = card.term_name.as_deref() else {
            return Ok(Some(json!({
                "role": crate::term::Role::List.id(),
                "list": {
                    "address": card.address,
                    "title": self.title(&card.address),
                },
            })));
        };
        let lookup = |at: &str| -> Result<Option<(CardType, Option<String>)>> {
            Ok(self
                .by_address
                .get(at)
                .map(|card| (card.card_type, card.term_name.clone())))
        };
        Ok(Some(match crate::term::place(address, name, &lookup)? {
            Some(placed) => json!({
                "role": placed.role.id(),
                "list": {
                    "address": placed.list,
                    "title": self.title(&placed.list),
                },
            }),
            None => json!({ "role": crate::term::Role::Unfiled.id(), "list": null }),
        }))
    }

    fn term_meanings(&self) -> &BTreeMap<String, String> {
        self.term_meanings.get_or_init(|| {
            let heads = crate::term::head_addresses(
                self.cards
                    .iter()
                    .map(|card| (card.address.as_str(), card.card_type, card.term_name.as_deref())),
            )
            .unwrap_or_default();
            // Each list's table is parsed once, then every head of it looks its row up (#250):
            // a parse per head cost 40 s for a list of 748 heads.
            let mut tables: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
            let mut meanings = BTreeMap::new();
            for head in heads {
                let Some(name) = self
                    .by_address
                    .get(&head)
                    .and_then(|card| card.term_name.as_deref())
                else {
                    continue;
                };
                let Some(list) = crate::parent_location(&head) else {
                    continue;
                };
                let Some(parsed) = self.parsed.get(&list) else {
                    continue;
                };
                let table = tables.entry(list).or_insert_with(|| {
                    let mut rows = BTreeMap::new();
                    // The first row of a name answers, as the search over the rows did.
                    for row in zt_check::text::term_table(&parsed.body) {
                        rows.entry(row.term).or_insert(row.meaning);
                    }
                    rows
                });
                match table.get(name) {
                    Some(meaning) if !meaning.is_empty() => {
                        meanings.insert(head, meaning.clone());
                    }
                    _ => {}
                }
            }
            meanings
        })
    }

    /// Navigation to an address, if a Card is there.
    pub(crate) fn nav(&self, address: Option<String>) -> Option<Value> {
        address
            .filter(|address| self.by_address.contains_key(address))
            .map(|address| self.reference(&address))
    }

    fn folded(&self) -> &[Folded] {
        self.folded.get_or_init(|| {
            self.cards
                .iter()
                .map(|card| {
                    let parsed = &self.parsed[&card.address];
                    Folded {
                        address: card.address.to_lowercase(),
                        title: parsed.title.to_lowercase(),
                        body: parsed.body.to_lowercase(),
                        title_chars: search_doc_title_chars(&parsed.title),
                        root_or_hub: crate::is_tree_root(card) || card.card_type == CardType::Hub,
                    }
                })
                .collect()
        })
    }

    /// Every Card whose address, title, or body holds every word of the query, ranked by the
    /// current lexical score and then by Card order. [`Snapshot::find`] renders these rows, and
    /// the entry-first search reuses them, so the GUI's plain order and the entry-first ranking
    /// keep one lexical computation (D048, D206). An empty query matches nothing.
    pub(crate) fn lexical(&self, query: &str) -> Vec<Lexical> {
        let needle = query.trim().to_lowercase();
        let query = LexicalQuery::new(&needle);
        let mut matches = Vec::new();
        if query.terms.is_empty() {
            return matches;
        }
        for (order, folded) in self.folded().iter().enumerate() {
            if let Some(found) = query.score(
                &folded.address,
                &folded.title,
                &folded.body,
                folded.title_chars,
                folded.root_or_hub,
            ) {
                matches.push(Lexical {
                    order,
                    score: found.score,
                    field: found.field,
                    body_term: found.body_term.map(str::to_string),
                });
            }
        }
        matches.sort_by(|a, b| b.score.cmp(&a.score).then(a.order.cmp(&b.order)));
        matches
    }

    /// The search snippet of one Card: the body line around the term the body holds, else the
    /// Card's opening prose. Both are bounded (`context_snippet`, `excerpt`).
    pub(crate) fn snippet(&self, address: &str, body_term: Option<&str>) -> String {
        let body = self
            .parsed
            .get(address)
            .map_or("", |parsed| parsed.body.as_ref());
        search_snippet(body, body_term)
    }

    /// The GUI's plain search. Every word of the query must occur in the address, title, or
    /// body; a hit in the title or address outranks a hit in the body, and tree roots and Hub
    /// Cards (ways in) rank a little higher. Each hit names its tree and where it matched, and
    /// its snippet shows the body around the first word the body holds. Besides the hits, it
    /// counts the matches by Workspace (under the type filter) and by Card type (under the
    /// Workspace filter), so a filter shows what it would give before it is chosen.
    pub(crate) fn find(
        &self,
        query: &str,
        workspace: Option<Workspace>,
        card_type: Option<CardType>,
        limit: usize,
    ) -> Value {
        let matches = self.lexical(query);
        let mut workspaces = serde_json::Map::new();
        let mut types = serde_json::Map::new();
        for found in &matches {
            let card = &self.cards[found.order];
            if card_type.is_none_or(|card_type| card.card_type == card_type) {
                let count = workspaces.entry(card.workspace.id()).or_insert(json!(0));
                *count = json!(count.as_u64().unwrap_or(0) + 1);
            }
            if workspace.is_none_or(|workspace| card.workspace == workspace) {
                let count = types.entry(card.card_type.id()).or_insert(json!(0));
                *count = json!(count.as_u64().unwrap_or(0) + 1);
            }
        }
        let kept = matches
            .into_iter()
            .filter(|found| {
                let card = &self.cards[found.order];
                workspace.is_none_or(|workspace| card.workspace == workspace)
                    && card_type.is_none_or(|card_type| card.card_type == card_type)
            })
            .collect::<Vec<_>>();
        let total = kept.len();
        let results = kept
            .into_iter()
            .take(limit)
            .map(|found| {
                let card = &self.cards[found.order];
                let tree = self.filing_tree(card);
                let mut row = json!({
                    "address": card.address,
                    "title": self.title(&card.address),
                    "kind": kind(card),
                    "type": card.card_type.id(),
                    "facet": card.facet.as_ref().map(Facet::id),
                    "emphasis": card.emphasis.map(Emphasis::id),
                    "level": card.level_id(),
                    "form": card.form.map(crate::math::MathForm::id),
                    "workspace": card.workspace.id(),
                    "tree": tree,
                    "tree_title": self.title(&crate::tree_root_address(tree)),
                    "field": found.field,
                    "score": found.score,
                    "snippet": self.snippet(&card.address, found.body_term.as_deref()),
                });
                // A search row is a Card projection, so it names the same Lock facts the Card it
                // opens does; the ranking above is unchanged (R208).
                self.decorate(&mut row, card.row_id);
                row
            })
            .collect::<Vec<_>>();
        json!({ "results": results, "total": total, "workspaces": workspaces, "types": types })
    }

    /// Case-insensitive full-text search over address, title, and body. With
    /// a Card type, only Cards of that type match, and an empty query lists
    /// them all.
    #[cfg(test)]
    pub(crate) fn search(
        &self,
        query: &str,
        workspace: Option<Workspace>,
        card_type: Option<CardType>,
        limit: usize,
    ) -> Vec<Value> {
        self.search_in(query, workspace, card_type, None, limit)
    }

    /// [`Snapshot::search`] that may keep only the Model Cards of one Math form;
    /// with a form, an empty query lists them all.
    pub(crate) fn search_in(
        &self,
        query: &str,
        workspace: Option<Workspace>,
        card_type: Option<CardType>,
        form: Option<crate::math::MathForm>,
        limit: usize,
    ) -> Vec<Value> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() && card_type.is_none() && form.is_none() {
            return Vec::new();
        }
        self.cards
            .iter()
            .filter(|card| workspace.is_none_or(|workspace| card.workspace == workspace))
            .filter(|card| card_type.is_none_or(|card_type| card.card_type == card_type))
            .filter(|card| form.is_none_or(|form| card.form == Some(form)))
            .filter_map(|card| {
                let parsed = &self.parsed[&card.address];
                let snippet = if needle.is_empty() {
                    excerpt(&parsed.body)
                } else {
                    let haystack = format!("{}\n{}\n{}", card.address, parsed.title, parsed.body);
                    let lower = haystack.to_lowercase();
                    let at = lower.find(&needle)?;
                    let line = lower[..at].matches('\n').count();
                    clip(haystack.lines().nth(line).unwrap_or_default().trim(), 160)
                };
                Some({
                    let mut row = json!({
                        "address": card.address,
                        "title": parsed.title,
                        "kind": kind(card),
                        "type": card.card_type.id(),
                        "facet": card.facet.as_ref().map(Facet::id),
                        "emphasis": card.emphasis.map(Emphasis::id),
                        "level": card.level_id(),
                        "form": card.form.map(crate::math::MathForm::id),
                        "workspace": card.workspace.id(),
                        "snippet": snippet,
                    });
                    // A search row is a Card projection, so it names the same Lock facts the Card
                    // it opens does; the selection and the listing order are unchanged (R208).
                    self.decorate(&mut row, card.row_id);
                    row
                })
            })
            .take(limit)
            .collect()
    }

    pub(crate) fn broken(&self, workspace: Option<Workspace>) -> Result<Vec<Value>> {
        Ok(self
            .lifecycle
            .broken_links()?
            .into_iter()
            .filter(|broken| {
                workspace.is_none_or(|workspace| {
                    self.workspace(&broken.source_address) == Some(workspace)
                })
            })
            .map(|broken| {
                json!({
                    "source": broken.source_address,
                    "title": broken.source_title,
                    "workspace": self.workspace(&broken.source_address).map(Workspace::id),
                    "target": broken.target,
                    "label": broken.label,
                    "reason": broken.reason.id(),
                    "line": broken.source_line,
                })
            })
            .collect())
    }
}

pub(crate) fn edge(card: &Card) -> &'static str {
    if crate::is_tree_root(card) {
        "root"
    } else if crate::valid_side_label(crate::last_segment(&card.address)) {
        "side"
    } else {
        "direct"
    }
}

pub(crate) fn kind(card: &Card) -> &'static str {
    if card.is_lit {
        "literature"
    } else if card.is_topic {
        "topic"
    } else if crate::coord::Handle::parse(&card.address).is_some_and(|h| h.local.is_none()) {
        "connection"
    } else {
        "regular"
    }
}

/// The Zone a tree root opens: Topic trees or Literature trees.
pub(crate) fn zone(card: &Card) -> &'static str {
    if crate::coord::is_handle(&card.address) {
        "connection"
    } else if crate::is_literature_tree_id(crate::tree_id(&card.address)) {
        "literature"
    } else {
        "topic"
    }
}

pub(crate) fn excerpt(body: &str) -> String {
    let projected = image_preview_prose(body);
    let fenced = crate::link::fenced_code_ranges(&projected);
    let mut start = 0;
    for raw in projected.split_inclusive('\n') {
        let line_start = start;
        start += raw.len();
        // Code, charts, and raw HTML are not prose to preview.
        if fenced.iter().any(|range| range.contains(&line_start))
            || raw.trim_start().starts_with('<')
        {
            continue;
        }
        let line = raw
            .trim()
            .trim_start_matches(['#', '>', '-', '*', '+', ' '])
            .trim();
        if !line.is_empty() {
            // A Term use previews as its visible label (design 10.4, S29/#171): the macro's hidden
            // address must not leak into a map node's excerpt or tooltip. An ordinary Link keeps
            // its address, as the digest's excerpts always have.
            let projected = zt_check::text::strip_term_links(line);
            let plain = preview_plain(&projected);
            return clip(&plain, 140);
        }
    }
    let images = markdown_images::occurrences(body);
    images.iter()
        .map(|image| preview_plain(&image.caption))
        .find(|caption| !caption.is_empty())
        .map_or_else(
            || if images.is_empty() { String::new() } else { "Image".to_string() },
            |caption| clip(&caption, 140),
        )
}

fn preview_plain(text: &str) -> String {
    let plain = ["**", "__", "~~", "`", "[[", "]]"]
        .iter()
        .fold(text.to_string(), |text, mark| text.replace(mark, ""));
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn image_preview_prose(body: &str) -> std::borrow::Cow<'_, str> {
    let projected = markdown_images::without_images(body);
    if !body.contains("]:") {
        return projected;
    }
    // Reference definitions are hidden Markdown and can still name a digest after removing an image.
    let parser = pulldown_cmark::Parser::new(markdown_images::authored_slice(body));
    let mut definitions = parser.reference_definitions().iter().peekable();
    if definitions.peek().is_none() {
        return projected;
    }
    let mut bytes = projected.into_owned().into_bytes();
    for (_, definition) in definitions {
        for byte in &mut bytes[definition.span.clone()] {
            if !matches!(*byte, b'\r' | b'\n') {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).expect("reference definitions have UTF-8 boundaries").into()
}

fn search_snippet(body: &str, body_term: Option<&str>) -> String {
    body_term
        .and_then(|term| context_snippet(body, term))
        .unwrap_or_else(|| excerpt(body))
}

/// The body line that holds `term` (already lower case), cleaned of Markdown
/// marks and cut to a window of about 150 characters around the term.
fn context_snippet(body: &str, term: &str) -> Option<String> {
    let projected = image_preview_prose(body);
    let lower = projected.to_lowercase();
    let at = lower.find(term)?;
    let line = projected.lines().nth(lower[..at].matches('\n').count())?;
    let line = line
        .trim()
        .trim_start_matches(['#', '>', '-', '*', '+', '|', ' '])
        .trim();
    let plain = preview_plain(line);
    let chars = plain.chars().collect::<Vec<_>>();
    let found = plain
        .to_lowercase()
        .find(term)
        .map_or(0, |at| plain.to_lowercase()[..at].chars().count());
    let start = found.min(chars.len()).saturating_sub(40);
    let end = (start + 150).min(chars.len());
    let mut window = chars[start..end].iter().collect::<String>();
    if start > 0 {
        window.insert(0, '…');
    }
    if end < chars.len() {
        window.push('…');
    }
    Some(window)
}

pub(crate) fn clip(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut clipped = text.chars().take(max_chars - 1).collect::<String>();
        clipped.push('…');
        clipped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(card_type: CardType) -> TypeChange {
        TypeChange {
            card_type: Some(card_type),
            ..TypeChange::default()
        }
    }

    #[test]
    fn excerpts_skip_headings_markers_and_code() {
        assert_eq!(
            excerpt("```\ncode\n```\n\n> ## Quote line\nrest"),
            "Quote line"
        );
        assert_eq!(
            excerpt("A **bold** `code` see [[0/1]]"),
            "A bold code see 0/1"
        );
        assert_eq!(excerpt(""), "");
        assert_eq!(
            excerpt("![Figure 1](artifact:abc)\n\nThe figure shows"),
            "The figure shows"
        );
        assert_eq!(
            excerpt(
                "<div class=\"chart\">
<svg></svg>
</div>

The model"
            ),
            "The model"
        );
    }

    /// S29 (#171): a map node's excerpt shows a Term use as its visible label, never the hidden
    /// address, while an ordinary Link keeps the address the digest's excerpts always showed.
    #[test]
    fn an_excerpt_projects_a_term_use_to_its_label() {
        assert_eq!(
            excerpt("需求是 [[均衡@TermBook2026/1|a|a]] 的。"),
            "需求是 均衡 的。"
        );
        assert_eq!(
            excerpt("这一段说明背景。[[弹性@TermBook2026/1|a|d]] 决定税负。"),
            "这一段说明背景。弹性 决定税负。"
        );
        assert_eq!(
            excerpt("对应 [[0/1]]：这条理由说明选择。"),
            "对应 0/1：这条理由说明选择。"
        );
    }

    const ROOT_REFUSAL: &str = "only Regular Cards can be Event, Finding, Model, Hub, Term, or Cited Cards";

    fn archive() -> tempfile::TempDir {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        temp
    }

    fn image_md(caption: &str, digest: &str) -> String {
        format!("![{caption}](artifact:{digest})")
    }

    fn image_pair(root: &Path) -> Result<(String, String)> {
        let source = crate::artifact::local_source();
        Ok((
            crate::artifact::store(root, crate::artifact::tests::PNG, &source)?,
            crate::artifact::store(root, crate::artifact::tests::SECOND_PNG, &source)?,
        ))
    }

    fn image_topic(root: &Path, body: &str) -> Result<String> {
        let text = crate::compose_card_text("Image notes", body, "");
        Ok(create_topic(root, Access::Owner, Workspace::Human, &text)?.0)
    }

    fn image_request(
        root: &Path,
        address: &str,
        index: u32,
        digest: &str,
        action: CardImageAction,
    ) -> Result<CardImageRequest> {
        let conn = crate::open_db(root)?;
        let card = crate::load_card(&conn, address)?;
        Ok(CardImageRequest {
            card_id: crate::coord::card_id_of_row(&conn, card.row_id)?,
            coord_id: None,
            base_fingerprint: crate::card::authored_fingerprint(&card)?,
            image_index: index,
            image_sha256: digest.to_string(),
            action,
        })
    }

    fn create_image_host(root: &Path) -> Result<Value> {
        crate::connection::run(
            root,
            Access::Owner,
            "create_connection_tree",
            &json!({"title": "Figure connections"}),
        )
    }

    fn mount_image_card(root: &Path, tree: &Value, parent: &Value, address: &str) -> Result<Value> {
        crate::connection::run(
            root,
            Access::Owner,
            "add_coordinate",
            &json!({"tree": tree, "parent_coord_id": parent, "target_at": address}),
        )
    }

    fn lock_image_tree(root: &Path, address: &str) -> Result<()> {
        let mut conn = crate::open_db(root)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let plan = crate::tree_lock::plan(&tx, address, None)?;
        crate::tree_lock::lock_tx(&tx, &plan)?;
        tx.commit()?;
        Ok(())
    }

    #[test]
    fn excerpts_and_search_snippets_show_image_neighbors_without_artifact_destinations() {
        let digest = "a".repeat(64);
        let figure = image_md("Figure", &digest);
        assert_eq!(excerpt(&format!("{figure}实际陈述。")), "实际陈述。");
        assert_eq!(excerpt(&format!("实际陈述。{figure}")), "实际陈述。");
        assert_eq!(
            context_snippet(&format!("The {figure}result holds."), "result").as_deref(),
            Some("The result holds."),
        );
        assert_eq!(
            excerpt(&format!("{}\n\n{}", image_md("", &digest), image_md("**A caption**", &digest))),
            "A caption",
        );
        assert_eq!(excerpt(&image_md("", &digest)), "Image");
        let reference = format!("![Reference caption][fig]\n\n[fig]: artifact:{digest}");
        assert_eq!(excerpt(&reference), "Reference caption");
        assert_eq!(context_snippet(&reference, &digest), None);
    }

    #[test]
    fn replacing_the_second_occurrence_updates_both_mounts_and_the_home() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (first, second) = image_pair(root)?;
        let (book, _) = create_literature(
            root, Access::Owner, Workspace::Human,
            "@book{Smith2024, title={Estimates}}", "Results of the estimates.",
        )?;
        let original = image_md("Baseline estimates", &first);
        let robustness = image_md("Robustness comparison", &first);
        let text = format!(
            "# Estimates under alternative assumptions\n\nThe original estimates are below.\n\n{original}\n\nThe robustness exercise uses the same table.\n\n{robustness}",
        );
        let (address, _) = create_successor(
            root, Access::Owner, Successor::Direct, &book, CardType::Idea, None, &text,
        )?;
        let other = image_topic(root, &format!("A separate estimate uses the same figure.\n\n{original}"))?;
        let other_before = text_of(root, &other);
        let host = create_image_host(root)?;
        let mounted = mount_image_card(root, &host["tree"], &host["root_coord_id"], &address)?;
        let mounted_again = mount_image_card(root, &host["tree"], &mounted["coord_id"], &address)?;
        let conn = crate::open_db(root)?;
        let revisions = crate::coord::tree_revs(&conn)?;
        let revision = crate::link_index::revision(&conn)?;
        let home = crate::coord::home_tree_of_address(&conn, &address)?.expect("Home tree");
        let mut req = image_request(root, &address, 1, &first, CardImageAction::Replace(second.clone()))?;
        req.coord_id = mounted_again["coord_id"].as_str().map(str::to_owned);
        assert!(req.coord_id.is_some());

        let result = edit_card_image(root, Access::Owner, req.clone())?;
        assert_eq!(result["card_id"], req.card_id);
        assert_eq!(result["address"], address);
        assert_eq!(result["changed"], true);
        assert!(result["warnings"].is_array());
        assert_ne!(result["authored_fingerprint"], req.base_fingerprint);
        assert_eq!(result["archive_revision"], revision + 1);
        let saved = crate::load_card(&conn, &address)?;
        assert_eq!(result["authored_fingerprint"], crate::card::authored_fingerprint(&saved)?);
        let body = crate::parse_card_text(&saved.text)?.body;
        assert_eq!(body.as_ref(), format!(
            "The original estimates are below.\n\n{original}\n\nThe robustness exercise uses the same table.\n\n{}",
            image_md("Robustness comparison", &second),
        ));
        assert_eq!(text_of(root, &other), other_before);
        assert!(crate::artifact::path(root, &first).is_some());
        assert!(crate::artifact::path(root, &second).is_some());
        let after = crate::coord::tree_revs(&conn)?;
        for tree_id in [home.tree_id.as_str(), host["tree_id"].as_str().unwrap()] {
            assert_eq!(after[tree_id], revisions[tree_id] + 1);
        }
        for mount in [&mounted, &mounted_again] {
            let coord_id = mount["coord_id"].as_str().unwrap();
            assert_eq!(crate::coord::coordinate(&conn, coord_id)?.unwrap().card_id, req.card_id);
        }
        Ok(())
    }

    #[test]
    fn image_caption_encodes_plain_text_without_authoring_links() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (digest, _) = image_pair(root)?;
        let address = image_topic(root, &image_md("Before", &digest))?;
        let caption = "A & B [sample] [[1/1]]";
        let req = image_request(root, &address, 0, &digest, CardImageAction::Caption(caption.into()))?;
        let changed = edit_card_image(root, Access::Owner, req)?;
        let written = text_of(root, &address);
        let parsed = crate::parse_card_text(&written)?;
        assert_eq!(parsed.body.as_ref(), image_md("A &amp; B &#91;sample&#93; &#91;&#91;1/1&#93;&#93;", &digest));
        assert_eq!(markdown_images::occurrences(&parsed.body)[0].caption, caption);
        assert!(zt_check::text::link_occurrences(&parsed.body).is_empty());
        let req = image_request(root, &address, 0, &digest, CardImageAction::Caption(caption.into()))?;
        let unchanged = edit_card_image(root, Access::Owner, req)?;
        assert_eq!(unchanged["changed"], false);
        assert_eq!(unchanged["archive_revision"], changed["archive_revision"]);
        Ok(())
    }

    #[test]
    fn image_removal_preserves_paragraph_boundaries_and_inline_prose() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (digest, _) = image_pair(root)?;
        let image = image_md("Remove this", &digest);
        let address = image_topic(root, &format!(
            "The first paragraph stands alone.\n\n {image}\t\n\nThe next paragraph has an {image}attached illustration.",
        ))?;
        let req = image_request(root, &address, 0, &digest, CardImageAction::Remove)?;
        edit_card_image(root, Access::Owner, req)?;
        let written = crate::parse_card_text(&text_of(root, &address))?;
        assert_eq!(written.body.as_ref(), format!(
            "The first paragraph stands alone.\n\n\nThe next paragraph has an {image}attached illustration.",
        ));
        let req = image_request(root, &address, 0, &digest, CardImageAction::Remove)?;
        edit_card_image(root, Access::Owner, req)?;
        let written = crate::parse_card_text(&text_of(root, &address))?;
        assert_eq!(written.body.as_ref(),
            "The first paragraph stands alone.\n\n\nThe next paragraph has an attached illustration.");
        assert!(crate::artifact::path(root, &digest).is_some());
        Ok(())
    }

    #[test]
    fn reference_image_edits_keep_the_other_use_and_its_definition() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (first, second) = image_pair(root)?;
        let address = image_topic(root, &format!(
            "Two views share the figure.\n\n![A][fig]\n\n![B][fig]\n\n[fig]: artifact:{first}",
        ))?;
        let req = image_request(root, &address, 1, &first, CardImageAction::Replace(second.clone()))?;
        edit_card_image(root, Access::Owner, req)?;
        let parsed = crate::parse_card_text(&text_of(root, &address))?;
        assert_eq!(parsed.body.as_ref(), format!(
            "Two views share the figure.\n\n![A][fig]\n\n{}\n\n[fig]: artifact:{first}", image_md("B", &second),
        ));
        let images = markdown_images::occurrences(&parsed.body);
        assert_eq!(images[0].digest.as_deref(), Some(first.as_str()));
        assert_eq!(images[0].syntax, ImageSyntax::Reference);
        assert_eq!(images[1].syntax, ImageSyntax::Inline);
        let req = image_request(root, &address, 0, &first, CardImageAction::Caption("A & B".into()))?;
        edit_card_image(root, Access::Owner, req)?;
        let parsed = crate::parse_card_text(&text_of(root, &address))?;
        assert!(parsed.body.contains(&image_md("A &amp; B", &first)));
        assert!(parsed.body.ends_with(&format!("[fig]: artifact:{first}")));
        Ok(())
    }

    #[test]
    fn image_edits_refuse_a_stale_fingerprint_or_a_mismatched_occurrence() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (first, second) = image_pair(root)?;
        let address = image_topic(root, &image_md("Before", &first))?;
        let mut req = image_request(root, &address, 0, &first, CardImageAction::Remove)?;
        let fingerprint = req.base_fingerprint.clone();
        let before = text_of(root, &address);
        req.base_fingerprint = "stale".into();
        let err = edit_card_image(root, Access::Owner, req.clone()).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(),
            Some(CardImageError::CardChanged { current_fingerprint, .. }) if current_fingerprint == &fingerprint));
        req.base_fingerprint = fingerprint;
        req.image_sha256 = second;
        let err = edit_card_image(root, Access::Owner, req).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::ImageChanged(_))));
        assert_eq!(text_of(root, &address), before);
        Ok(())
    }

    #[test]
    fn image_edit_requires_a_live_card_and_a_coordinate_for_that_card() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (digest, _) = image_pair(root)?;
        let address = image_topic(root, &image_md("Before", &digest))?;
        let mut req = image_request(root, &address, 0, &digest, CardImageAction::Remove)?;
        let mut unknown_card = req.clone();
        unknown_card.card_id = crate::coord::new_uuid()?;
        let err = edit_card_image(root, Access::Owner, unknown_card).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::CardMissing(_))));

        req.coord_id = Some(crate::coord::new_uuid()?);
        let err = edit_card_image(root, Access::Owner, req.clone()).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::CardMissing(_))));
        let host = create_image_host(root)?;
        req.coord_id = host["root_coord_id"].as_str().map(str::to_owned);
        assert!(req.coord_id.is_some());
        let err = edit_card_image(root, Access::Owner, req).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::InvalidRequest(_))));
        assert!(text_of(root, &address).contains(&image_md("Before", &digest)));
        Ok(())
    }

    #[test]
    fn image_replacement_refuses_missing_corrupt_and_malformed_digests() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (first, second) = image_pair(root)?;
        let address = image_topic(root, &image_md("Before", &first))?;
        let before = text_of(root, &address);
        let conn = crate::open_db(root)?;
        let revision = crate::link_index::revision(&conn)?;
        let mut req = image_request(root, &address, 0, &first, CardImageAction::Replace("e".repeat(64)))?;
        let err = edit_card_image(root, Access::Owner, req.clone()).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::ArtifactMissing(_))));
        std::fs::write(crate::artifact::path(root, &second).expect("second artifact"), b"corrupt")?;
        req.action = CardImageAction::Replace(second);
        let err = edit_card_image(root, Access::Owner, req.clone()).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::ArtifactCorrupt(_))));
        req.action = CardImageAction::Replace("bad-digest".into());
        let err = edit_card_image(root, Access::Owner, req).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(), Some(CardImageError::InvalidDigest(_))));
        assert_eq!(text_of(root, &address), before);
        assert_eq!(crate::link_index::revision(&conn)?, revision);
        Ok(())
    }

    #[test]
    fn image_edits_follow_the_home_lock_even_when_opened_in_a_locked_mount() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (digest, _) = image_pair(root)?;
        let address = image_topic(root, &image_md("Before", &digest))?;
        let host = create_image_host(root)?;
        let mount = mount_image_card(root, &host["tree"], &host["root_coord_id"], &address)?;
        let coord_id = mount["coord_id"].as_str().unwrap().to_string();
        lock_image_tree(root, host["tree"].as_str().unwrap())?;

        let mut req = image_request(root, &address, 0, &digest, CardImageAction::Caption("After".into()))?;
        req.coord_id = Some(coord_id.clone());
        assert_eq!(edit_card_image(root, Access::Owner, req)?["changed"], true);

        lock_image_tree(root, &address)?;
        let mut req = image_request(root, &address, 0, &digest, CardImageAction::Remove)?;
        req.coord_id = Some(coord_id);
        let err = edit_card_image(root, Access::Owner, req).unwrap_err();
        let refusal = err.downcast_ref::<crate::tree_lock::Refusal>().expect("typed Lock refusal");
        assert_eq!(refusal.reason, crate::tree_lock::Reason::Edit);
        assert!(text_of(root, &address).contains(&image_md("After", &digest)));
        Ok(())
    }

    #[test]
    fn legacy_caption_links_allow_destination_only_replacement() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (first, second) = image_pair(root)?;
        let (target_topic, _) = create_topic(root, Access::Owner, Workspace::Human, "# Link home")?;
        let (target, _) = create_successor(
            root, Access::Owner, Successor::Direct, &target_topic, CardType::Idea, None,
            "# Linked Card\n\nA source for the figure.",
        )?;
        let caption = format!("Legacy [[{target}]]");
        let address = image_topic(root, &format!("The existing figure has a Link.\n\n{}", image_md(&caption, &first)))?;
        let reverse_before = crate::parse_card_text(&text_of(root, &target))?.reverse;
        for action in [CardImageAction::Caption("New caption".into()), CardImageAction::Remove] {
            let req = image_request(root, &address, 0, &first, action)?;
            let err = edit_card_image(root, Access::Owner, req).unwrap_err();
            assert!(matches!(err.downcast_ref::<CardImageError>(),
                Some(CardImageError::LegacyLinksInImage { image_index: 0, .. })));
        }
        let req = image_request(root, &address, 0, &first, CardImageAction::Replace(second.clone()))?;
        edit_card_image(root, Access::Owner, req)?;
        assert!(text_of(root, &address).contains(&image_md(&caption, &second)));
        let reverse_after = crate::parse_card_text(&text_of(root, &target))?.reverse;
        assert!(reverse_before.contains(&format!("[[{address}]]")));
        assert_eq!(reverse_before, reverse_after);
        Ok(())
    }

    #[test]
    fn image_removal_cannot_join_brackets_into_a_link() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (digest, _) = image_pair(root)?;
        let address = image_topic(root, &image_md("Before", &digest))?;
        let body = format!("[{}[1/1]]", image_md("Before", &digest));
        let before = crate::compose_card_text("Image notes", &body, "");
        // Simulate legacy text with an unmatched closing delimiter.
        let conn = crate::open_db(root)?;
        let card = crate::load_card(&conn, &address)?;
        conn.execute("UPDATE cards SET text = ?1 WHERE row_id = ?2", rusqlite::params![before, card.row_id])?;
        let req = image_request(root, &address, 0, &digest, CardImageAction::Remove)?;
        let err = edit_card_image(root, Access::Owner, req).unwrap_err();
        assert!(matches!(err.downcast_ref::<CardImageError>(),
            Some(CardImageError::InvalidRequest(message)) if message.contains("would change the Card's ZT Links")));
        assert_eq!(text_of(root, &address), before);
        Ok(())
    }

    #[test]
    fn card_edits_ratchet_legacy_bad_artifacts_and_refuse_new_bad_references() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (first, second) = image_pair(root)?;
        let body = format!("Earlier prose.\n\n{}\n\n{}", image_md("Missing", &first), image_md("Corrupt", &second));
        let address = image_topic(root, &body)?;
        std::fs::remove_file(crate::artifact::path(root, &first).expect("first artifact"))?;
        std::fs::write(crate::artifact::path(root, &second).expect("second artifact"), b"corrupt")?;
        let with_prose = crate::compose_card_text("Image notes", &body.replace("Earlier", "Revised"), "");
        edit(root, Access::Owner, &address, Some(&with_prose), TypeChange::default(), None)?;
        let absent = image_md("New missing", &"b".repeat(64));
        let refused = format!("# Image notes\n\n{body}\n\n{absent}");
        let error = edit(root, Access::Owner, &address, Some(&refused), TypeChange::default(), None)
            .unwrap_err().to_string();
        assert!(error.contains("which this archive does not hold"), "{error}");
        let replacement = crate::artifact::store(root, crate::artifact::tests::PNG, &crate::artifact::local_source())?;
        let req = image_request(root, &address, 1, &second, CardImageAction::Replace(replacement))?;
        edit_card_image(root, Access::Owner, req)?;
        edit(root, Access::Owner, &address, Some("# Image notes\n\nRevised prose."), TypeChange::default(), None)?;
        assert!(markdown_images::occurrences(&text_of(root, &address)).is_empty());
        Ok(())
    }

    #[test]
    fn topic_and_bibtex_title_writes_refuse_new_artifact_images() -> Result<()> {
        let temp = archive();
        let root = temp.path();
        let (held, _) = image_pair(root)?;
        let image = image_md("Title figure", &held);
        let expect_title_refusal = |error: anyhow::Error| {
            assert!(error.to_string().contains("a Card title cannot contain an Artifact image"), "{error:#}");
        };
        expect_title_refusal(
            create_topic(root, Access::Owner, Workspace::Human, &format!("# {image}")).unwrap_err(),
        );
        expect_title_refusal(
            create_topic(
                root, Access::Owner, Workspace::Human,
                &format!("# ![Title figure][fig]\n\n[fig]: artifact:{held}"),
            ).unwrap_err(),
        );
        let topic = image_topic(root, "The text stays.")?;
        expect_title_refusal(edit(
            root, Access::Owner, &topic, Some(&format!("# {image}\n\nThe text stays.")),
            TypeChange::default(), None,
        ).unwrap_err());
        let bad_bibtex = format!("@book{{Book2026, title={{{image}}}}}");
        expect_title_refusal(
            create_literature(root, Access::Owner, Workspace::Human, &bad_bibtex, "").unwrap_err(),
        );
        let body = image_md("Body figure", &held);
        let (book, _) = create_literature(
            root, Access::Owner, Workspace::Human, "@book{Book2026, title={A book}}", &body,
        )?;
        std::fs::remove_file(crate::artifact::path(root, &held).expect("body artifact"))?;
        edit_metadata(
            root, Access::Owner, &book, "@book{Book2026, title={Revised book title}}", None, None,
        )?;
        let result = edit_metadata(root, Access::Owner, &book, &bad_bibtex, None, None);
        expect_title_refusal(result.err().expect("BibTeX image title refusal"));
        let saved = crate::parse_card_text(&text_of(root, &book))?;
        assert_eq!(saved.title, "Revised book title");
        assert_eq!(saved.body.as_ref(), body);
        Ok(())
    }

    #[test]
    fn snapshot_read_leaves_a_missing_database_missing() {
        let temp = tempfile::tempdir().expect("temp dir");
        assert!(Snapshot::read(temp.path()).is_err());
        assert!(!crate::db_path(temp.path()).exists());
    }

    #[test]
    fn snapshot_read_does_not_initialize_a_bare_database() {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = crate::db_path(temp.path());
        let conn = Connection::open(&path).expect("create bare database");
        conn.execute_batch("CREATE TABLE fixture (id INTEGER)")
            .expect("write fixture");
        drop(conn);
        let original = std::fs::read(&path).expect("read fixture bytes");
        assert!(Snapshot::read(temp.path()).is_err());
        assert_eq!(std::fs::read(&path).expect("read database"), original);
    }

    #[test]
    fn tree_cards_raw_leaves_whole_archive_summaries_lazy() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Human, "# First tree\n").unwrap();
        create_topic(root, owner, Workspace::Human, "# Second tree\n").unwrap();
        create_successor(root, owner, Successor::Direct, "0/0", CardType::Idea, None, "# Child\n")
            .unwrap();

        let snapshot = Snapshot::read(root).unwrap();
        let cold = snapshot.tree_cards_raw("0").unwrap();
        assert!(snapshot.tree_cards_raw("9").is_none());
        assert!(snapshot.summaries.get().is_none());

        let cards: Vec<Value> = serde_json::from_str(&cold).unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0]["address"], "0/0");
        assert_eq!(cards[1]["address"], "0/1");

        assert_eq!(snapshot.summaries().tree_cards("0").as_deref(), Some(cold.as_str()));
        assert_eq!(snapshot.tree_cards_raw("0"), Some(cold));
    }

    #[test]
    fn insert_previews_hash_stable_effects_and_accept_word_only_confirmation() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Agent, "# 书\n").unwrap();
        let (before, _) = create_successor(
            root, owner, Successor::Direct, "0/0", CardType::Idea, None, "# 原卡\n",
        )
        .unwrap();
        let meta = CreateMeta {
            card_type: CardType::Model,
            level: Some(Level::Formal),
            form: Some(crate::math::MathForm::Definition),
            ..CreateMeta::default()
        };
        let insert = |text: &str, confirm: Option<&str>, plan_hash: Option<&str>| {
            insert_card_reviewed_with_meta(root, owner, &before, &meta, text, confirm, plan_hash, None)
        };
        let text = "# 新卡\n\n这里给出定义。\n";
        let preview = insert(text, None, None).unwrap().into_value();
        assert_eq!(preview["confirm"], "insert");
        let hash = preview["plan_hash"].as_str().expect("plan hash");
        assert_eq!(hash.len(), 64);
        for equivalent in [text.to_string(), text.replace('\n', "\r\n")] {
            let next = insert(&equivalent, None, None).unwrap().into_value();
            assert_eq!(next["plan_hash"], hash);
        }
        assert!(text_of(root, &before).starts_with("# 原卡\n"));

        let error = insert("# 改过的请求\n", Some("insert"), Some(hash))
            .err()
            .expect("the hash binds the request");
        assert!(error.to_string().contains("stale plan"), "{error:#}");
        edit(root, owner, &before, Some("# 改过的原卡\n"), TypeChange::default(), None).unwrap();
        let error = insert(text, Some("insert"), Some(hash))
            .err()
            .expect("the hash binds the archive revision");
        assert!(error.to_string().contains("stale plan"), "{error:#}");

        let Outcome::Done(result) = insert(text, Some("insert"), None).unwrap() else {
            panic!("word-only confirmation should apply the insert");
        };
        assert_eq!(result["address"], before);
        assert_eq!(result["moved"][before.as_str()], "0/2");
        let conn = crate::open_db(root).unwrap();
        let inserted = crate::load_card(&conn, &before).unwrap();
        assert_eq!(inserted.level, meta.level);
        assert_eq!(inserted.form, meta.form);
        assert!(crate::load_card(&conn, "0/2").unwrap().text.starts_with("# 改过的原卡\n"));
    }

    #[test]
    fn edit_tx_refuses_legacy_hybrids_until_one_field_is_repaired() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Agent, "# 书\n").unwrap();
        for at in ["0/0", "0/1"] {
            create_successor(root, owner, Successor::Direct, at, CardType::Model, None, "# 模型\n")
                .unwrap();
        }
        let mut conn = crate::open_db(root).unwrap();
        assert_eq!(crate::gate::current_stage(&conn).unwrap(), crate::gate::Stage::Advisory);
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
        tx.execute("UPDATE cards SET model_level='empirical', math_form='definition' WHERE card_type='model'", [])
            .unwrap();
        for text in [None, Some("# 新标题\n")] {
            let error = edit_tx(&tx, owner, "0/1", text, TypeChange::default(), None)
                .err()
                .expect("a hybrid must be refused even in Advisory");
            assert_eq!(error.to_string(), "an empirical Model Card cannot have a Math form");
        }
        let clear_form = TypeChange { form: Some(None), ..TypeChange::default() };
        let formal = TypeChange { level: Some(Some(Level::Formal)), ..TypeChange::default() };
        assert!(edit_tx(&tx, owner, "0/1", None, clear_form, None).unwrap().1);
        assert!(edit_tx(&tx, owner, "0/2", None, formal, None).unwrap().1);
        tx.commit().unwrap();

        let empirical = crate::load_card(&conn, "0/1").unwrap();
        assert_eq!((empirical.level, empirical.form), (Some(Level::Empirical), None));
        let form = crate::load_card(&conn, "0/2").unwrap();
        assert_eq!((form.level, form.form), (Some(Level::Formal), Some(crate::math::MathForm::Definition)));
    }

    #[test]
    fn identity_delete_refuses_term_redirects_to_non_heads_with_or_without_indexes() {
        for indexed in [true, false] {
            let temp = archive();
            let root = temp.path();
            let owner = Access::Owner;
            create_topic(root, owner, Workspace::Agent, "# 书\n").unwrap();
            let (target, _) = create_successor(
                root, owner, Successor::Direct, "0/0", CardType::Idea, None, "# 普通卡\n",
            )
            .unwrap();
            let (list, _) = create_successor(
                root, owner, Successor::Side, &target, CardType::Term, None, "# 术语表\n",
            )
            .unwrap();
            let (head, _) = create_successor_with_term(
                root, owner, Successor::Side, &list, CardType::Term, None, Some("词"), "# 词\n\n术语：词\n",
            )
            .unwrap();
            let term_use = format!("[[词@{head}]]");
            let (source, _) = create_successor(
                root, owner, Successor::Direct, &target, CardType::Idea, None,
                &format!("# 用词\n\n见{term_use}。\n"),
            )
            .unwrap();
            let mut conn = crate::open_db(root).unwrap();
            if !indexed {
                conn.execute_batch(
                    "DROP TABLE links; DROP TABLE chart_links;
                     DELETE FROM metadata WHERE key IN ('links_index_version','chart_index_version');",
                )
                .unwrap();
            }
            assert_eq!(crate::link_index::ready(&conn), indexed);
            let card_id = crate::coord::card_id_of(&conn, &head).unwrap();
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
            let error = delete_identity_tx(
                &tx, owner, &json!({ "card_id": card_id, "into": target }), &mut |_, _, _| Ok(None),
            )
            .expect_err("a Term use requires a Term head");
            assert_eq!(error.to_string(), format!("Term link target `{target}` is not a Term head"));
            tx.rollback().unwrap();
            assert!(crate::term::is_head(&conn, &head).unwrap());
            assert!(crate::load_card(&conn, &source).unwrap().text.contains(&term_use));
        }
    }

    #[test]
    fn identity_delete_redirects_chart_targets_through_filing_compaction() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Agent, "# 书\n").unwrap();
        for (parent, text) in [("0/0", "# 删除\n"), ("0/1", "# 保留\n")] {
            create_successor(root, owner, Successor::Direct, parent, CardType::Idea, None, text)
                .unwrap();
        }
        let (chart_root, _) = create_topic(root, owner, Workspace::Agent, "# 图表\n").unwrap();
        let chart = "# 图\n\n```chart\n<div data-zt=\"0/1\">甲</div>\n<div data-zt=\"0/2\">乙</div>\n```\n";
        let (source, _) = create_successor(
            root, owner, Successor::Direct, &chart_root, CardType::Idea, None, chart,
        )
        .unwrap();
        let mut conn = crate::open_db(root).unwrap();
        let removed = crate::coord::card_id_of(&conn, "0/1").unwrap();
        let survivor = crate::coord::card_id_of(&conn, "0/2").unwrap();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
        let value = delete_identity_tx(
            &tx, owner, &json!({ "card_id": removed, "into": "0/2" }), &mut |_, _, _| Ok(None),
        )
        .unwrap();
        assert_eq!(value["moved"]["0/2"], "0/1");
        tx.commit().unwrap();

        assert_eq!(crate::coord::card_id_of(&conn, "0/1").unwrap(), survivor);
        let text = crate::load_card(&conn, &source).unwrap().text;
        assert_eq!(text.matches("data-zt=\"0/1\"").count(), 2);
        assert!(!text.contains("data-zt=\"0/2\""));
        assert_eq!(crate::link_index::check(&conn).unwrap()["ok"], true);
    }

    fn type_of(root: &Path, at: &str) -> CardType {
        let conn = crate::open_db(root).expect("open database");
        crate::load_card(&conn, at).expect("card").card_type
    }

    fn text_of(root: &Path, at: &str) -> String {
        let conn = crate::open_db(root).expect("open database");
        crate::load_card(&conn, at).expect("card").text.to_string()
    }

    fn facet_of(root: &Path, at: &str) -> Option<String> {
        let conn = crate::open_db(root).expect("open database");
        crate::load_card(&conn, at)
            .expect("card")
            .facet
            .map(|facet| facet.id().to_string())
    }

    fn emphasis_of(root: &Path, at: &str) -> Option<Emphasis> {
        let conn = crate::open_db(root).expect("open database");
        crate::load_card(&conn, at).expect("card").emphasis
    }

    fn label(value: &str) -> Option<Facet> {
        Some(Facet::parse(value).unwrap())
    }

    fn part(facet: &str) -> TypeChange {
        TypeChange {
            facet: Some(label(facet)),
            ..TypeChange::default()
        }
    }

    fn stress(emphasis: Option<Emphasis>) -> TypeChange {
        TypeChange {
            emphasis: Some(emphasis),
            ..TypeChange::default()
        }
    }

    #[test]
    fn a_side_placement_takes_the_named_sibling_and_shifts_every_later_one_with_its_links() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Agent, "# 书\n").unwrap();
        create_successor(root, owner, Successor::Direct, "0/0", CardType::Idea, None, "# 列表\n\n第一行。\n").unwrap();
        for title in ["# 甲\n\n第一张。\n", "# 乙\n\n第二张。\n", "# 丙\n\n第三张。\n"] {
            create_successor(root, owner, Successor::Side, "0/1", CardType::Idea, None, title).unwrap();
        }
        // |b carries one Direct continuation part, so the whole chain must follow it.
        create_successor(root, owner, Successor::Direct, "0/1|b", CardType::Idea, None, "# 乙的续篇\n\n续：\n").unwrap();
        // A reader Card links both the Head and its part.
        create_successor(root, owner, Successor::Direct, "0/1|c", CardType::Idea, None, "# 引用\n\n见 [[0/1|b]] 与 [[0/1|b|1]]。\n").unwrap();

        let (address, _) = create_side_before(
            root,
            owner,
            "0/1",
            "0/1|b",
            CardType::Term,
            None,
            Some("新词"),
            "# 新词\n\n术语：新词\n",
        )
        .unwrap();
        assert_eq!(address, "0/1|b", "the new Card takes the named sibling's label");
        assert!(text_of(root, "0/1|b").contains("术语：新词"));
        assert!(text_of(root, "0/1|c").contains("# 乙\n"), "the old |b moved one label on");
        assert!(
            text_of(root, "0/1|c|1").contains("# 乙的续篇\n"),
            "its Direct part moved with it"
        );
        assert!(text_of(root, "0/1|d").contains("# 丙\n"), "the later sibling moved too");
        assert!(text_of(root, "0/1|a").contains("# 甲\n"), "the earlier sibling stayed");
        assert!(
            text_of(root, "0/1|d|1").contains("[[0/1|c]]") && text_of(root, "0/1|d|1").contains("[[0/1|c|1]]"),
            "the reader's Links follow the moved Cards: {}",
            text_of(root, "0/1|d|1")
        );
        // A second activation is a second, different Card: the archive never applies a placement
        // twice by itself; the identification is the caller's operation key.
        let (again, _) = create_side_before(
            root,
            owner,
            "0/1",
            "0/1|b",
            CardType::Term,
            None,
            Some("另一个词"),
            "# 另一个词\n\n术语：另一个词\n",
        )
        .unwrap();
        assert_eq!(again, "0/1|b");
        assert!(text_of(root, "0/1|c").contains("# 新词\n"), "the previous |b moved on");
    }

    #[test]
    fn a_side_placement_refuses_a_sibling_of_another_parent_and_a_locked_tree() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Agent, "# 书\n").unwrap();
        create_successor(root, owner, Successor::Direct, "0/0", CardType::Idea, None, "# 列表\n\n第一行。\n").unwrap();
        create_successor(root, owner, Successor::Side, "0/1", CardType::Idea, None, "# 甲\n\n第一张。\n").unwrap();
        create_successor(root, owner, Successor::Side, "0/1", CardType::Idea, None, "# 乙\n\n第二张。\n").unwrap();

        let error = create_side_before(root, owner, "0/1", "0/1", CardType::Idea, None, None, "# 新\n\n新。\n")
            .unwrap_err()
            .to_string();
        assert!(error.contains("immediate Side successor"), "{error}");

        // A Locked tree refuses the whole placement: nothing moves and no Card is written.
        let conn = crate::open_db(root).unwrap();
        let plan = crate::tree_lock::plan(&conn, "0/0", None).unwrap();
        crate::tree_lock::lock_tx(&conn, &plan).unwrap();
        let before = text_of(root, "0/1|a");
        let error = create_side_before(root, owner, "0/1", "0/1|a", CardType::Idea, None, None, "# 新\n\n新。\n")
            .unwrap_err();
        assert!(format!("{error:#}").contains("locked tree"), "{error:#}");
        assert_eq!(text_of(root, "0/1|a"), before, "the sibling stayed exactly where it was");
        assert!(text_of(root, "0/1|b").contains("# 乙\n"), "the later sibling stayed");
    }

    #[test]
    fn snapshot_models_resolve_promoted_handle_imports() {
        let temp = archive();
        let root = temp.path();
        let conn = crate::open_existing_db(root).unwrap();
        for (address, kind, facet, text) in [
            ("3/0", "idea", None, "# Lender Tree\n"),
            ("3/1", "model", None, "# Lender\n"),
            ("3/1|a", "model", Some("设定"), "# Imported Part\n\nBody.\n"),
            ("4/0", "idea", None, "# Borrower Tree\n"),
            ("4/1", "model", None, "# Borrower\n\n**引入**\n\n- 单卡 [[~7#4]]\n"),
        ] {
            conn.execute(
                "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type, model_facet)
                 VALUES(?1, ?2, 0, ?3, 'agent', ?4, ?5)",
                rusqlite::params![address, address.ends_with("/0"), text, kind, facet],
            ).unwrap();
        }
        crate::coord::sync_raw_seeded_cards_for_test(&conn).unwrap();
        for (handle, address, sequence) in [("~7#4", "3/1|a", 4), ("~7#5", "4/1", 5)] {
            let card_id = crate::coord::card_id_of(&conn, address).unwrap();
            conn.execute(
                "INSERT INTO card_handles(handle, card_id, origin_tree_id, local_seq)
                 VALUES(?1, ?2, '~7', ?3)",
                rusqlite::params![handle, card_id, sequence],
            ).unwrap();
        }
        crate::link_index::sync_source(&conn, "4/1").unwrap();

        let snapshot = Snapshot::read(root).unwrap();
        let borrowed = snapshot.model("~7#5").unwrap();
        let indexed = crate::read::model(root, "4/1").unwrap();
        assert_eq!(borrowed["imports"], indexed["imports"]);
        assert_eq!(borrowed["imports"][0]["members"], json!(["3/1|a"]));
        assert_eq!(borrowed["build"]["import_target"], json!([]));
        assert_eq!(snapshot.model_heads("~7#4"), ["3/1", "4/1"]);
        let preferred = snapshot.model_in("~7#4", Some("~7#5")).unwrap();
        assert_eq!(preferred["head"]["address"], "4/1");
        assert_eq!(preferred["imports"], borrowed["imports"]);
    }

    #[test]
    fn model_parts_are_filed_under_their_model_card_and_form_its_structure() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        let make = |kind, at: &str, card_type, facet: Option<Facet>, text: &str| {
            create_successor(
                root,
                owner,
                kind,
                at,
                card_type,
                facet.map(|facet| Part {
                    facet,
                    emphasis: None,
                }),
                text,
            )
            .map(|written| written.0)
        };
        create_topic(root, owner, Workspace::Agent, "# Firms\n").unwrap();
        make(
            Successor::Direct,
            "0/0",
            CardType::Model,
            None,
            "# GHM\n\nthe model\n",
        )
        .unwrap();
        assert_eq!(
            make(
                Successor::Side,
                "0/1",
                CardType::Model,
                label("Setting"),
                "# Setting\n\nof [[0/1]]\n"
            )
            .unwrap(),
            "0/1|a"
        );
        // The author names a part's facet; it need not be a common facet.
        assert_eq!(
            make(
                Successor::Direct,
                "0/1|a",
                CardType::Model,
                label("讨价还价"),
                "# Bargaining\n\nof [[0/1]]. 它依赖设定 [[0/1|a]]：双方各有一项资产。\n"
            )
            .unwrap(),
            "0/1|a|1"
        );
        assert_eq!(facet_of(root, "0/1|a").as_deref(), Some("setting"));
        assert_eq!(facet_of(root, "0/1|a|1").as_deref(), Some("讨价还价"));
        // A part may carry an emphasis from the start.
        assert_eq!(
            create_successor(
                root,
                owner,
                Successor::Side,
                "0/1",
                CardType::Model,
                Some(Part {
                    facet: Facet::parse("a worked example").unwrap(),
                    emphasis: Some(Emphasis::Aside),
                }),
                "# Example\n\nof [[0/1]]\n",
            )
            .unwrap()
            .0,
            "0/1|b"
        );
        assert_eq!(emphasis_of(root, "0/1|b"), Some(Emphasis::Aside));

        // A part may be filed anywhere; until it is filed under a Model Card or
        // linked from one, it belongs to no model. Only Model Cards have
        // facets, and only parts have an emphasis.
        make(
            Successor::Direct,
            "0/1",
            CardType::Idea,
            None,
            "# An idea\n",
        )
        .unwrap();
        assert_eq!(
            make(
                Successor::Direct,
                "0/2",
                CardType::Model,
                label("results"),
                "# Stray\n"
            )
            .unwrap(),
            "0/3"
        );
        let stray = Snapshot::read(root).unwrap().model("0/3").unwrap();
        assert_eq!(stray["head"], Value::Null);
        assert_eq!(
            stray["issues"],
            json!([
                "`0/3` is a Model part (results) but belongs to no model: file it under a Model Card, or link it from one"
            ])
        );
        assert_eq!(
            make(
                Successor::Side,
                "0/1",
                CardType::Event,
                label("results"),
                "# Event\n"
            )
            .unwrap_err()
            .to_string(),
            "only Model Cards can have a Model facet"
        );
        assert_eq!(
            edit(root, owner, "0/1", None, stress(Some(Emphasis::Core)), None)
                .unwrap_err()
                .to_string(),
            "only Model parts can have an emphasis; give the Card a Model facet first"
        );

        let snapshot = Snapshot::read(root).unwrap();
        let model = snapshot.model("0/1|a|1").expect("a Model part");
        assert_eq!(snapshot.model_index_builds(), 1);
        assert_eq!(snapshot.math_index_builds(), 0, "a model without a Math form");
        assert_eq!(model["head"]["address"], "0/1");
        assert_eq!(model["facet"], "讨价还价");
        let parts = model["parts"].as_array().unwrap();
        assert_eq!(
            parts
                .iter()
                .map(|part| (
                    part["address"].as_str().unwrap(),
                    part["facet"].as_str().unwrap(),
                    part["emphasis"].as_str()
                ))
                .collect::<Vec<_>>(),
            [
                ("0/1|a", "setting", None),
                ("0/1|a|1", "讨价还价", None),
                ("0/1|b", "a worked example", Some("aside"))
            ]
        );
        assert_eq!(parts[1]["links"], json!(["0/1", "0/1|a"]));
        // Parts relate by their Links, each with its kind and the sentence that
        // makes it; a part in no relation is loose. Neither the Model Card nor
        // its parts need to link each other.
        assert_eq!(
            model["relations"],
            json!([{ "from": "0/1|a|1", "to": "0/1|a", "kind": "rests-on", "note": "它依赖设定 「setting」：双方各有一项资产。" }])
        );
        assert_eq!(model["loose"], json!(["0/1|b"]));
        assert_eq!(model["issues"], json!([]));
        assert_eq!(
            model["models"],
            json!([{ "address": "0/1", "title": "GHM" }])
        );
        assert_eq!(
            snapshot.summary(snapshot.by_address.get("0/1|a").unwrap())["head"],
            "0/1"
        );
        assert!(snapshot.model("0/2").is_none());
        assert_eq!(snapshot.trees()[0]["models"], 1);

        // The Model Card names its parts in its own order, and a Link from it
        // takes in the stray part filed elsewhere.
        edit(
            root,
            owner,
            "0/1",
            Some("# GHM\n\nparts: [[0/1|b]] [[0/1|a]] [[0/3]]\n"),
            TypeChange::default(),
            None,
        )
        .unwrap();
        let snapshot = Snapshot::read(root).unwrap();
        let model = snapshot.model("0/1").unwrap();
        assert_eq!(
            model["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|part| (
                    part["address"].as_str().unwrap(),
                    part["filed"].as_bool().unwrap()
                ))
                .collect::<Vec<_>>(),
            [
                ("0/1|b", true),
                ("0/1|a", true),
                ("0/3", false),
                ("0/1|a|1", true)
            ]
        );
        assert_eq!(model["head_links"], json!(["0/1|a", "0/1|b", "0/3"]));
        assert_eq!(snapshot.model("0/3").unwrap()["head"]["address"], "0/1");
        edit(
            root,
            owner,
            "0/1",
            Some("# GHM\n\nparts: [[0/1|a]] [[0/1|a|1]] [[0/1|b]]\n"),
            TypeChange::default(),
            None,
        )
        .unwrap();
        edit(root, owner, "0/3", None, ty(CardType::Idea), None).unwrap();
        let snapshot = Snapshot::read(root).unwrap();

        // An emphasis changes alone and refreshes open windows; it survives a
        // new facet.
        let before = snapshot.fingerprint();
        edit(
            root,
            owner,
            "0/1|a|1",
            None,
            stress(Some(Emphasis::Core)),
            None,
        )
        .unwrap();
        assert_eq!(emphasis_of(root, "0/1|a|1"), Some(Emphasis::Core));
        assert_ne!(Snapshot::read(root).unwrap().fingerprint(), before);
        edit(root, owner, "0/1|a|1", None, part("dynamics"), None).unwrap();
        assert_eq!(
            (
                facet_of(root, "0/1|a|1").as_deref(),
                emphasis_of(root, "0/1|a|1")
            ),
            (Some("dynamics"), Some(Emphasis::Core))
        );

        // A Model Card with parts cannot stop heading them.
        assert_eq!(
            edit(root, owner, "0/1", None, ty(CardType::Idea), None)
                .unwrap_err()
                .to_string(),
            "`0/1` is the Model Card of 3 Model part(s) (0/1|a, 0/1|a|1, 0/1|b); change or move them first"
        );
        // A facet alone makes a Card a Model part; an empty facet makes it a
        // Model Card again and drops its emphasis.
        make(
            Successor::Side,
            "0/1",
            CardType::Idea,
            None,
            "# Results\n\nof [[0/1]]\n",
        )
        .unwrap();
        edit(root, owner, "0/1|c", None, part("results"), None).unwrap();
        assert_eq!(
            (type_of(root, "0/1|c"), facet_of(root, "0/1|c").as_deref()),
            (CardType::Model, Some("results"))
        );
        let cleared = TypeChange {
            facet: Some(None),
            ..TypeChange::default()
        };
        edit(root, owner, "0/1|b", None, cleared, None).unwrap();
        assert_eq!(
            (
                type_of(root, "0/1|b"),
                facet_of(root, "0/1|b"),
                emphasis_of(root, "0/1|b")
            ),
            (CardType::Model, None, None)
        );
        // Naming the Model type alone keeps a part's facet; another type clears it.
        edit(root, owner, "0/1|a|1", None, ty(CardType::Model), None).unwrap();
        assert_eq!(facet_of(root, "0/1|a|1").as_deref(), Some("dynamics"));
        edit(root, owner, "0/1|a|1", None, ty(CardType::Idea), None).unwrap();
        assert_eq!(
            (
                type_of(root, "0/1|a|1"),
                facet_of(root, "0/1|a|1"),
                emphasis_of(root, "0/1|a|1")
            ),
            (CardType::Idea, None, None)
        );
    }

    #[test]
    fn successors_take_a_card_type_and_edits_change_it_within_access() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        assert_eq!(
            create_topic(root, owner, Workspace::Human, "# Firms\n").unwrap().0,
            "0/0"
        );
        assert_eq!(
            create_topic(root, owner, Workspace::Agent, "# Agent\n").unwrap().0,
            "1/0"
        );
        let event = "# 1926 GM buys Fisher Body\n\nwhat happened\n";
        assert_eq!(
            create_successor(
                root,
                owner,
                Successor::Direct,
                "0/0",
                CardType::Event,
                None,
                event
            )
            .unwrap()
            .0,
            "0/1"
        );
        assert_eq!(type_of(root, "0/1"), CardType::Event);
        assert_eq!(type_of(root, "0/0"), CardType::Idea);

        // A type alone changes only the type.
        let before = text_of(root, "0/1");
        edit(root, owner, "0/1", None, ty(CardType::Model), None).unwrap();
        assert_eq!(type_of(root, "0/1"), CardType::Model);
        assert_eq!(text_of(root, "0/1"), before);
        edit(
            root,
            owner,
            "0/1",
            Some("# Renamed\n\nnew body\n"),
            ty(CardType::Idea),
            None,
        )
        .unwrap();
        assert_eq!(type_of(root, "0/1"), CardType::Idea);
        assert!(text_of(root, "0/1").starts_with("# Renamed\n\nnew body\n"));
        edit(
            root,
            owner,
            "0/1",
            Some("# Renamed\n\nagain\n"),
            TypeChange::default(),
            None,
        )
        .unwrap();
        assert_eq!(
            type_of(root, "0/1"),
            CardType::Idea,
            "text edits keep the type"
        );

        // Tree roots stay Idea Cards.
        assert_eq!(
            edit(root, owner, "0/0", None, ty(CardType::Event), None)
                .unwrap_err()
                .to_string(),
            ROOT_REFUSAL
        );
        let before = text_of(root, "0/0");
        assert_eq!(
            edit(
                root,
                owner,
                "0/0",
                Some("# Changed\n"),
                ty(CardType::Model),
                None
            )
            .unwrap_err()
            .to_string(),
            ROOT_REFUSAL,
            "a refused type leaves the text alone too"
        );
        assert_eq!(text_of(root, "0/0"), before);
        edit(root, owner, "0/0", None, ty(CardType::Idea), None).unwrap();
        let mut conn = crate::open_db(root).unwrap();
        assert_eq!(
            crate::insert_card(
                &mut conn,
                "9/0",
                true,
                Workspace::Human,
                CardType::Event,
                None,
                "# Topic\n"
            )
            .unwrap_err()
            .to_string(),
            ROOT_REFUSAL
        );
        drop(conn);
        create_literature(
            root,
            owner,
            Workspace::Human,
            "@book{Lit2020, title={Lit}}",
            "",
        )
        .unwrap();
        assert_eq!(
            edit(root, owner, "Lit2020", None, ty(CardType::Event), None)
                .unwrap_err()
                .to_string(),
            ROOT_REFUSAL
        );

        // Agent Access changes types only in the agent Workspace.
        let read_only = "the human workspace is read-only for AI agents";
        assert!(
            create_successor(
                root,
                Access::Agent,
                Successor::Side,
                "0/1",
                CardType::Event,
                None,
                event
            )
            .unwrap_err()
            .to_string()
            .contains(read_only)
        );
        assert!(
            edit(root, Access::Agent, "0/1", None, ty(CardType::Event), None)
                .unwrap_err()
                .to_string()
                .contains(read_only)
        );
        assert_eq!(type_of(root, "0/1"), CardType::Idea);
        assert_eq!(
            create_successor(
                root,
                Access::Agent,
                Successor::Direct,
                "1/0",
                CardType::Model,
                None,
                "# GHM property-rights model\n"
            )
            .unwrap()
            .0,
            "1/1"
        );
        edit(root, Access::Agent, "1/1", None, ty(CardType::Event), None).unwrap();
        assert_eq!(type_of(root, "1/1"), CardType::Event);
    }

    #[test]
    fn find_ranks_titles_first_needs_every_word_and_counts_by_filter() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Human, "# Market failure\n").unwrap();
        create_topic(root, owner, Workspace::Agent, "# Agent\n").unwrap();
        let filler = "words before the point ".repeat(4);
        for (at, card_type, text) in [
            (
                "0/0",
                CardType::Idea,
                format!("# Prices\n\n{filler}a market failure appears with an externality\n"),
            ),
            (
                "0/1",
                CardType::Model,
                "# A market failure model\n\nthe setting\n".to_string(),
            ),
            (
                "1/0",
                CardType::Event,
                "# Failure event\n\nthe market crashed\n".to_string(),
            ),
            (
                "1/1",
                CardType::Idea,
                "# Market only\n\nno other word\n".to_string(),
            ),
        ] {
            create_successor(root, owner, Successor::Direct, at, card_type, None, &text).unwrap();
        }
        let snapshot = Snapshot::read(root).unwrap();
        let addresses = |found: &Value| {
            found["results"]
                .as_array()
                .unwrap()
                .iter()
                .map(|hit| hit["address"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };

        // The exact title first, then a title holding both words, then body hits.
        let found = snapshot.find("Market   FAILURE", None, None, 10);
        assert_eq!(addresses(&found), ["0/0", "0/2", "1/1", "0/1"]);
        assert_eq!(found["total"], 4);
        assert_eq!(found["workspaces"], json!({ "human": 3, "agent": 1 }));
        assert_eq!(found["types"], json!({ "idea": 2, "model": 1, "event": 1 }));
        let body_hit = &found["results"][3];
        assert_eq!(body_hit["field"], "body");
        assert_eq!(body_hit["tree"], "0");
        assert_eq!(body_hit["tree_title"], "Market failure");
        let snippet = body_hit["snippet"].as_str().unwrap();
        assert!(snippet.starts_with('…') && snippet.contains("a market failure appears"));

        // A filter keeps the other filter's counts honest.
        let agent = snapshot.find("market failure", Some(Workspace::Agent), None, 10);
        assert_eq!(addresses(&agent), ["1/1"]);
        assert_eq!(agent["total"], 1);
        assert_eq!(agent["workspaces"], json!({ "human": 3, "agent": 1 }));
        assert_eq!(agent["types"], json!({ "event": 1 }));
        assert_eq!(
            addresses(&snapshot.find("market failure", None, Some(CardType::Model), 10)),
            ["0/2"]
        );
        assert_eq!(snapshot.find("  ", None, None, 10)["total"], 0);
        assert_eq!(snapshot.find("market failure", None, None, 2)["total"], 4);
    }

    #[test]
    fn snapshots_report_types_and_search_lists_a_type_without_a_query() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Human, "# Firms\n").unwrap();
        create_topic(root, owner, Workspace::Agent, "# Agent\n").unwrap();
        for (at, card_type, text) in [
            (
                "0/0",
                CardType::Idea,
                "# Integration idea\n\nsee the event\n",
            ),
            (
                "0/1",
                CardType::Event,
                "# Fisher Body event\n\nGM bought it\n",
            ),
            (
                "0/2",
                CardType::Model,
                "# GHM model\n\nownership and investment\n",
            ),
            ("1/0", CardType::Event, "# Agent event\n\nan agent event\n"),
        ] {
            create_successor(root, owner, Successor::Direct, at, card_type, None, text).unwrap();
        }
        let snapshot = Snapshot::read(root).unwrap();
        let types = |results: Vec<Value>| {
            results
                .iter()
                .map(|hit| {
                    (
                        hit["address"].as_str().unwrap().to_string(),
                        hit["type"].as_str().unwrap().to_string(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let pairs = |items: &[(&str, &str)]| {
            items
                .iter()
                .map(|(address, card_type)| (address.to_string(), card_type.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            types(snapshot.search("", None, Some(CardType::Event), 30)),
            pairs(&[("0/2", "event"), ("1/1", "event")])
        );
        assert_eq!(
            types(snapshot.search("  ", Some(Workspace::Agent), Some(CardType::Event), 30)),
            pairs(&[("1/1", "event")])
        );
        assert_eq!(
            types(snapshot.search("", None, Some(CardType::Event), 1)),
            pairs(&[("0/2", "event")])
        );
        assert_eq!(
            types(snapshot.search("event", None, Some(CardType::Idea), 30)),
            pairs(&[("0/1", "idea")])
        );
        assert_eq!(
            types(snapshot.search("model", None, None, 30)),
            pairs(&[("0/3", "model")])
        );
        assert!(snapshot.search("", None, None, 30).is_empty());
        assert_eq!(
            snapshot.search("", None, Some(CardType::Model), 30)[0]["snippet"],
            "ownership and investment"
        );

        let summary = snapshot.summary(&snapshot.by_address["0/3"]);
        assert_eq!(summary["type"], "model");
        assert_eq!(
            snapshot.summary(&snapshot.by_address["0/0"])["type"],
            "idea"
        );
        let trees = snapshot.trees();
        assert_eq!(
            (&trees[0]["root"], &trees[0]["events"], &trees[0]["models"]),
            (&json!("0/0"), &json!(1), &json!(1))
        );
        assert_eq!(
            (&trees[1]["root"], &trees[1]["events"], &trees[1]["models"]),
            (&json!("1/0"), &json!(1), &json!(0))
        );
        let before = snapshot.fingerprint();
        edit(root, owner, "0/1", None, ty(CardType::Event), None).unwrap();
        assert_ne!(
            Snapshot::read(root).unwrap().fingerprint(),
            before,
            "a type change alone refreshes open windows"
        );
    }

    #[test]
    fn types_stay_with_cards_through_moves_side_compaction_and_citation_renames() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Human, "# Firms\n").unwrap();
        create_successor(
            root,
            owner,
            Successor::Direct,
            "0/0",
            CardType::Idea,
            None,
            "# Base\n",
        )
        .unwrap();
        for (card_type, title) in [
            (CardType::Event, "# Side event\n"),
            (CardType::Model, "# Side model\n"),
            (CardType::Event, "# Third side\n"),
        ] {
            create_successor(root, owner, Successor::Side, "0/1", card_type, None, title).unwrap();
        }
        assert_eq!(
            [
                type_of(root, "0/1|a"),
                type_of(root, "0/1|b"),
                type_of(root, "0/1|c")
            ],
            [CardType::Event, CardType::Model, CardType::Event]
        );

        // Deleting 0/1|a compacts 0/1|b and 0/1|c one label down.
        delete(root, owner, "0/1|a", None, Some("delete")).unwrap();
        assert!(text_of(root, "0/1|a").starts_with("# Side model\n"));
        assert_eq!(type_of(root, "0/1|a"), CardType::Model);
        assert_eq!(type_of(root, "0/1|b"), CardType::Event);

        move_card(
            root,
            owner,
            "0/1|a",
            &Target::To("0/2".into()),
            false,
            Some("move"),
        )
        .unwrap();
        assert!(text_of(root, "0/2").starts_with("# Side model\n"));
        assert_eq!(type_of(root, "0/2"), CardType::Model);
        assert_eq!(type_of(root, "0/1|b"), CardType::Event);

        create_literature(
            root,
            owner,
            Workspace::Human,
            "@book{Lit2020, title={Lit}}",
            "",
        )
        .unwrap();
        create_successor(
            root,
            owner,
            Successor::Direct,
            "Lit2020",
            CardType::Event,
            None,
            "# Reported event\n",
        )
        .unwrap();
        edit_metadata(
            root,
            owner,
            "Lit2020",
            "@book{Lit2021, title={Lit}}",
            None,
            Some("move"),
        )
        .unwrap();
        assert_eq!(type_of(root, "Lit2021/1"), CardType::Event);
        assert_eq!(type_of(root, "Lit2021"), CardType::Idea);
    }

    #[test]
    fn a_change_waits_for_another_short_write_to_finish() {
        let temp = archive();
        let root = temp.path().to_path_buf();
        let lock = crate::acquire_edit_lock(&root, "test").unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(lock);
        });
        assert_eq!(
            create_topic(&root, Access::Owner, Workspace::Agent, "# Waits\n").unwrap().0,
            "0/0"
        );
        release.join().unwrap();
    }

    #[test]
    fn spreads_follow_their_cards_through_moves_deletes_and_citation_renames() {
        let temp = archive();
        let root = temp.path();
        let owner = Access::Owner;
        create_topic(root, owner, Workspace::Human, "# Firms\n").unwrap();
        for (at, title) in [("0/0", "# Base\n"), ("0/1", "# Next\n")] {
            create_successor(
                root,
                owner,
                Successor::Direct,
                at,
                CardType::Idea,
                None,
                title,
            )
            .unwrap();
        }
        for title in ["# Side a\n", "# Side b\n"] {
            create_successor(
                root,
                owner,
                Successor::Side,
                "0/1",
                CardType::Idea,
                None,
                title,
            )
            .unwrap();
        }
        create_literature(
            root,
            owner,
            Workspace::Human,
            "@book{Lit2020, title={Lit}}",
            "",
        )
        .unwrap();
        let spread = |cards: &[&str]| {
            json!({ "current": "s", "spreads": [{ "id": "s", "name": "Set", "cards": cards
                .iter()
                .map(|at| json!({ "at": at, "x": 0, "y": 0 }))
                .collect::<Vec<_>>() }] })
        };
        let lying = || -> Vec<String> {
            let conn = crate::open_db(root).unwrap();
            crate::spread::load(&conn).unwrap()["spreads"][0]["cards"]
                .as_array()
                .unwrap()
                .iter()
                .map(|card| card["at"].as_str().unwrap().to_string())
                .collect()
        };
        crate::spread::save(
            &crate::open_db(root).unwrap(),
            &spread(&["0/2", "0/1|a", "0/1|b", "Lit2020"]),
        )
        .unwrap();

        // Deleting 0/1|a takes it off the Table and compacts 0/1|b to 0/1|a.
        delete(root, owner, "0/1|a", None, Some("delete")).unwrap();
        assert_eq!(lying(), ["0/2", "0/1|a", "Lit2020"]);
        move_card(
            root,
            owner,
            "0/1|a",
            &Target::To("0/3".into()),
            false,
            Some("move"),
        )
        .unwrap();
        assert_eq!(lying(), ["0/2", "0/3", "Lit2020"]);
        edit_metadata(
            root,
            owner,
            "Lit2020",
            "@book{Lit2021, title={Lit}}",
            None,
            Some("move"),
        )
        .unwrap();
        assert_eq!(lying(), ["0/2", "0/3", "Lit2021"]);
    }

    #[test]
    fn read_projections_accept_unupgraded_generation_3_archive() {
        let temp = archive();
        let root = temp.path();
        let access = Access::Owner;
        create_topic(root, access, Workspace::Agent, "# Topic\n\nBody.\n").unwrap();
        create_successor(root, access, Successor::Direct, "0/0", CardType::Idea, None, "# First\n\nOne.\n")
            .unwrap();
        create_successor(root, access, Successor::Direct, "0/1", CardType::Idea, None, "# Second\n\nTwo.\n")
            .unwrap();

        let seal = create_card_style(
            root,
            access,
            Workspace::Agent,
            card_style::StyleFields {
                name: "Seal".to_string(),
                fill: Some("#fde68a".to_string()),
                edge: None,
                svg: Some(r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="6"/></svg>"#.to_string()),
            },
        ).unwrap();
        let surface = create_card_style(
            root,
            access,
            Workspace::Agent,
            card_style::StyleFields {
                name: "Surface".to_string(),
                fill: Some("#f7d6dc".to_string()),
                edge: Some("#8b1e2f".to_string()),
                svg: None,
            },
        ).unwrap();
        let tree_style = create_card_style(
            root,
            access,
            Workspace::Agent,
            card_style::StyleFields {
                name: "TreeEdge".to_string(),
                fill: None,
                edge: Some("#0f766e".to_string()),
                svg: None,
            },
        ).unwrap();
        let seal_id = seal["style"]["style_id"].as_str().unwrap().to_string();
        let surface_id = surface["style"]["style_id"].as_str().unwrap().to_string();
        let tree_style_id = tree_style["style"]["style_id"].as_str().unwrap().to_string();
        add_card_style(root, access, "0/1", &seal_id).unwrap();
        add_card_style(root, access, "0/2", &surface_id).unwrap();
        set_tree_style(root, access, "0", Some(&tree_style_id)).unwrap();

        // Downgrade card_style_assignments and generation to an un-upgraded generation-3 schema.
        let conn = crate::open_existing_db(root).unwrap();
        conn.execute_batch(
            "DROP TRIGGER IF EXISTS card_style_retire_cleanup;
             DROP TRIGGER IF EXISTS card_styles_surface_update_conflict;
             CREATE TEMP TABLE saved_card_styles AS SELECT card_id, workspace, style_id FROM card_style_assignments;
             DROP TABLE card_style_assignments;
             CREATE TABLE card_style_assignments (
                 card_id TEXT NOT NULL PRIMARY KEY,
                 workspace TEXT NOT NULL,
                 style_id TEXT NOT NULL,
                 FOREIGN KEY (card_id, workspace) REFERENCES card_identity(card_id, owner_workspace) ON DELETE CASCADE,
                 FOREIGN KEY (style_id, workspace) REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
             );
             INSERT INTO card_style_assignments SELECT card_id, workspace, style_id FROM saved_card_styles;
             DROP TABLE saved_card_styles;
             UPDATE metadata SET value = '3' WHERE key = 'coordinates_schema_version';",
        ).unwrap();
        drop(conn);

        let library = list_card_styles(root, Some(Workspace::Agent)).unwrap();
        let listed = library["styles"].as_array().unwrap();
        assert_eq!(listed.len(), 3);
        for (id, cards, trees) in [(&seal_id, 1_u64, 0_u64), (&surface_id, 1, 0), (&tree_style_id, 0, 1)] {
            let entry = listed.iter().find(|item| item["style_id"] == *id).unwrap();
            assert_eq!(entry["card_count"], cards, "{entry}");
            assert_eq!(entry["tree_count"], trees, "{entry}");
        }

        let scope = crate::scope::WriteScope::default();
        for (at, id) in [("0/1", &seal_id), ("0/2", &surface_id)] {
            let card = crate::read::card(root, at, crate::read::TermLinks::Label, &scope).unwrap();
            assert_eq!(card["style_ids"], json!([id]));
            assert_eq!(card["tree_style_id"], tree_style_id);
        }
        let tree = crate::read::tree(root, "0", false, crate::read::TermLinks::Label).unwrap();
        assert_eq!(tree["tree_style_id"], tree_style_id);
        assert_eq!(tree["styles"].as_object().unwrap().len(), 3);

        let snapshot = Snapshot::read(root).unwrap();
        let summary = snapshot.summary(&snapshot.by_address["0/1"]);
        assert_eq!(summary["style_ids"], json!([seal_id]));
        assert_eq!(summary["tree_style_id"], tree_style_id);

        let verify = crate::open_existing_db(root).unwrap();
        let generation: String = verify
            .query_row("SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(generation, "3", "read-only gen-3 reads must not mutate schema generation");
    }
}

/// Bind an identity delete to its Cards and the Coordinate state recorded before removal.
fn delete_identity_state_hash(delete_set: &BTreeSet<String>, state: &[String]) -> String {
    let mut hasher = Sha256::new();
    for address in delete_set {
        hasher.update(address.as_bytes());
        hasher.update([0]);
    }
    hasher.update([1]);
    for line in state {
        hasher.update(line.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())
}
