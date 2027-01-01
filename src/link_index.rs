//! Transactional, derived index of authored Link occurrences.
//!
//! Bodies are authoritative. The full parser remains the migration/reindex
//! oracle; normal writes replace only one source and refresh affected targets.
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use crate::archive::DirtyTrees;
use crate::link::{LinkBody, LinkForm};
use crate::model::RelationKind;

type Row = (String, i64, String, Option<String>);
const INDEX_VERSION: &str = "1";
// The derived chart index must drop targets in comments and literal code on upgrade.
const CHART_INDEX_VERSION: &str = "2";

pub(crate) fn ready(conn: &Connection) -> bool {
    matches!(conn.query_row("SELECT value FROM metadata WHERE key='links_index_version'", [], |r| r.get::<_, String>(0)), Ok(v) if v == INDEX_VERSION)
}

/// The chart index (`chart_links`) sits beside the Link index: one row per (source, Card address a
/// chart in the source names). A chart's click target is no Link (no Reverse link, no relation, no
/// broken-Link count), so it keeps its own table. A rename rewrites chart targets and rebuilds
/// the affected chart rows from Card bodies.
pub(crate) fn charts_ready(conn: &Connection) -> bool {
    ready(conn)
        && matches!(conn.query_row("SELECT value FROM metadata WHERE key='chart_index_version'", [], |r| r.get::<_, String>(0)), Ok(v) if v == CHART_INDEX_VERSION)
}

fn chart_rows(card: &crate::Card) -> Result<BTreeSet<String>> {
    let parsed =
        crate::parse_card_text(&card.text).with_context(|| format!("Card `{}`", card.address))?;
    Ok(crate::link::chart_targets(&parsed.body))
}

fn chart_source_rows(conn: &Connection, at: &str) -> Result<BTreeSet<String>> {
    let mut query = conn.prepare_cached("SELECT target FROM chart_links WHERE source=?1")?;
    let rows = query
        .query_map([at], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    Ok(rows)
}

fn write_chart_rows(conn: &Connection, at: &str, targets: &BTreeSet<String>) -> Result<()> {
    conn.execute("DELETE FROM chart_links WHERE source=?1", [at])?;
    let mut insert = conn.prepare_cached("INSERT INTO chart_links(source,target) VALUES(?1,?2)")?;
    for target in targets {
        insert.execute(params![at, target])?;
    }
    Ok(())
}

fn sync_chart_source(conn: &Connection, card: &crate::Card) -> Result<()> {
    let targets = chart_rows(card)?;
    if chart_source_rows(conn, &card.address)? != targets {
        write_chart_rows(conn, &card.address, &targets)?;
    }
    Ok(())
}

fn rebuild_charts(conn: &Connection, cards: &[crate::Card]) -> Result<()> {
    conn.execute("DELETE FROM chart_links", [])?;
    for card in cards {
        let targets = chart_rows(card)?;
        if !targets.is_empty() {
            write_chart_rows(conn, &card.address, &targets)?;
        }
    }
    Ok(())
}

/// Build the chart index on an archive whose Link index is ready. It is derived from the bodies and
/// changes no Card, so it needs no backup.
fn ensure_charts(conn: &mut Connection) -> Result<()> {
    if !ready(conn) || charts_ready(conn) {
        return Ok(());
    }
    let tx = conn.transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS chart_links(source TEXT NOT NULL, target TEXT NOT NULL, PRIMARY KEY(source,target)); CREATE INDEX IF NOT EXISTS chart_links_by_target ON chart_links(target,source);")?;
    rebuild_charts(&tx, &crate::load_cards(&tx)?)?;
    tx.execute(
        "INSERT INTO metadata(key,value) VALUES('chart_index_version',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [CHART_INDEX_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn revision(conn: &Connection) -> Result<u64> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM metadata WHERE key='archive_revision'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    value
        .unwrap_or_else(|| "0".into())
        .parse()
        .context("invalid archive revision")
}

pub(crate) fn bump_revision(conn: &Connection) -> Result<()> {
    conn.execute("INSERT INTO metadata(key,value) VALUES('archive_revision','1') ON CONFLICT(key) DO UPDATE SET value=CAST(CAST(value AS INTEGER)+1 AS TEXT)", [])?;
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ArchiveStamp {
    pub(crate) archive_id: String,
    pub(crate) revision: u64,
    pub(crate) appearance_writes: u64,
    pub(crate) spread_writes: u64,
    pub(crate) tree_revision_writes: u64,
    pub(crate) connection_list_writes: u64,
}

impl ArchiveStamp {
    pub(crate) fn content_revision(&self) -> Option<u64> {
        self.revision.checked_sub(self.appearance_writes)
    }

    pub(crate) fn content_revision_saturating(&self) -> u64 {
        self.revision.saturating_sub(self.appearance_writes)
    }
}

pub(crate) fn read_stamp(conn: &Connection) -> Result<ArchiveStamp> {
    let mut stmt = conn.prepare_cached(
        "SELECT key, value FROM metadata WHERE key IN ('archive_id', 'archive_revision', 'appearance_writes', 'spread_writes', 'tree_revision_writes', 'connection_list_writes')",
    )?;
    let mut rows = stmt.query([])?;
    let mut stamp = ArchiveStamp::default();
    while let Some(row) = rows.next()? {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        match key.as_str() {
            "archive_id" => stamp.archive_id = value,
            "archive_revision" => {
                stamp.revision = value.parse().context("invalid archive revision")?;
            }
            "appearance_writes" => {
                stamp.appearance_writes = value.parse().context("invalid appearance_writes")?;
            }
            "spread_writes" => {
                stamp.spread_writes = value.parse().context("invalid spread_writes")?;
            }
            "tree_revision_writes" => {
                stamp.tree_revision_writes = value.parse().context("invalid tree_revision_writes")?;
            }
            "connection_list_writes" => {
                stamp.connection_list_writes =
                    value.parse().context("invalid connection_list_writes")?;
            }
            _ => {}
        }
    }
    Ok(stamp)
}

pub(crate) fn bump_appearance_writes(conn: &Connection) -> Result<()> {
    conn.execute("INSERT INTO metadata(key,value) VALUES('appearance_writes','1') ON CONFLICT(key) DO UPDATE SET value=CAST(CAST(value AS INTEGER)+1 AS TEXT)", [])?;
    Ok(())
}

pub(crate) fn bump_spread_writes(conn: &Connection) -> Result<()> {
    conn.execute("INSERT INTO metadata(key,value) VALUES('spread_writes','1') ON CONFLICT(key) DO UPDATE SET value=CAST(CAST(value AS INTEGER)+1 AS TEXT)", [])?;
    Ok(())
}

pub(crate) fn bump_tree_revision_writes(conn: &Connection) -> Result<()> {
    conn.execute("INSERT INTO metadata(key,value) VALUES('tree_revision_writes','1') ON CONFLICT(key) DO UPDATE SET value=CAST(CAST(value AS INTEGER)+1 AS TEXT)", [])?;
    Ok(())
}

pub(crate) fn bump_connection_list_writes(conn: &Connection) -> Result<()> {
    conn.execute("INSERT INTO metadata(key,value) VALUES('connection_list_writes','1') ON CONFLICT(key) DO UPDATE SET value=CAST(CAST(value AS INTEGER)+1 AS TEXT)", [])?;
    Ok(())
}

fn finish_content_write(conn: &Connection, dirty_trees: DirtyTrees) -> Result<()> {
    dirty_trees.flush(conn)?;
    bump_tree_revision_writes(conn)?;
    bump_revision(conn)
}

pub(crate) fn finish_full_rebuild(conn: &Connection) -> Result<()> {
    let mut dirty_trees = DirtyTrees::default();
    dirty_trees.mark_all();
    dirty_trees.mark_connection_list();
    finish_content_write(conn, dirty_trees)
}

fn indexed_kind(kind: RelationKind, form: LinkForm) -> Option<&'static str> {
    // A Term use is its own kind, so readers can build the Term-uses section from these rows.
    match form {
        LinkForm::Term => Some("term"),
        LinkForm::Ordinary => kind.names_a_relation().then(|| kind.id()),
    }
}

fn rows(card: &crate::Card) -> Result<Vec<Row>> {
    let parsed =
        crate::parse_card_text(&card.text).with_context(|| format!("Card `{}`", card.address))?;
    if !parsed.body.contains("[[") && !parsed.body.contains("]]") {
        return Ok(Vec::new());
    }
    let links = LinkBody::parse(&parsed.body).with_context(|| format!("Card `{}`", card.address))?;
    Ok(crate::model::read_link_kinds_from_parsed(&parsed.body, &links)
        .enumerate()
        .map(|(ord, (target, kind, form))| {
            (
                card.address.clone(),
                ord as i64,
                target.to_string(),
                indexed_kind(kind, form).map(str::to_string),
            )
        })
        .collect())
}

/// Install the indexes on the connection owned by archive startup, under its edit lock.
pub(crate) fn ensure_on_conn(root: &Path, conn: &mut Connection) -> Result<()> {
    if charts_ready(conn) {
        return Ok(());
    }
    if ready(conn) {
        return ensure_charts(conn);
    }
    let version: Option<String> = conn
        .query_row(
            "SELECT value FROM metadata WHERE key='links_index_version'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if version.is_some() {
        bail!("unsupported Link index version; archive was not modified");
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let backup = root.join(format!("zt.sqlite3.pre-link-index-{stamp}.bak"));
    conn.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
        .context("back up archive before Link index migration")?;
    let saved = Connection::open_with_flags(&backup, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = saved.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        bail!("Link index backup integrity check failed: {integrity}");
    }
    drop(saved);
    let tx = conn.transaction()?;
    tx.execute_batch("CREATE TABLE links(source TEXT NOT NULL, ord INTEGER NOT NULL CHECK(ord>=0), target TEXT NOT NULL, kind TEXT, PRIMARY KEY(source,ord)); CREATE INDEX links_by_target ON links(target,source);")?;
    let repaired = rebuild(&tx)?;
    let mut identity = [0u8; 16];
    getrandom::fill(&mut identity).map_err(|e| anyhow::anyhow!("archive identity: {e}"))?;
    let identity: String = identity.iter().map(|b| format!("{b:02x}")).collect();
    tx.execute(
        "INSERT OR IGNORE INTO metadata(key,value) VALUES('archive_id',?1)",
        [&identity],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO metadata(key,value) VALUES('archive_revision','0')",
        [],
    )?;
    // A migration that repairs a stored generated section changes Cards, so the
    // read view a reader already holds must change with it.
    if repaired > 0 {
        finish_full_rebuild(&tx)?;
    }
    tx.execute(
        "INSERT INTO metadata(key,value) VALUES('links_index_version',?1)",
        [INDEX_VERSION],
    )?;
    tx.commit()?;
    crate::log_event(
        root,
        &format!("Link index migration complete; backup {}", backup.display()),
    )?;
    ensure_charts(conn)
}

/// Full rebuild. A caller with an open transaction owns its revision boundary.
pub(crate) fn rebuild(conn: &Connection) -> Result<usize> {
    if conn.is_autocommit() {
        return rebuild_and_finish(conn);
    }
    rebuild_rows(conn)
}

pub(crate) fn rebuild_and_finish(conn: &Connection) -> Result<usize> {
    if conn.is_autocommit() {
        let tx = conn.unchecked_transaction()?;
        let changed = rebuild_rows(&tx)?;
        finish_full_rebuild(&tx)?;
        tx.commit()?;
        return Ok(changed);
    }
    let changed = rebuild_rows(conn)?;
    finish_full_rebuild(conn)?;
    Ok(changed)
}

/// Only changed stored sections are written. Never parse generated sections.
fn rebuild_rows(conn: &Connection) -> Result<usize> {
    let cards = crate::load_cards(conn)?;
    let expected = cards
        .iter()
        .map(rows)
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    conn.execute("DELETE FROM links", [])?;
    let mut insert =
        conn.prepare_cached("INSERT INTO links(source,ord,target,kind) VALUES(?1,?2,?3,?4)")?;
    for (source, ord, target, kind) in expected {
        insert.execute(params![source, ord, target, kind])?;
    }
    drop(insert);
    if charts_ready(conn) {
        rebuild_charts(conn, &cards)?;
    }
    let affected = cards.iter().map(|c| c.address.clone()).collect();
    let changed = refresh_reverse(conn, &affected)?;
    write_stats(conn, cards.len(), affected.len(), changed)?;
    Ok(changed)
}

fn write_stats(conn: &Connection, indexed: usize, refreshed: usize, changed: usize) -> Result<()> {
    let value = json!({"indexed_cards":indexed,"refreshed_cards":refreshed,"changed_reverse_sections":changed});
    conn.execute("INSERT INTO metadata(key,value) VALUES('link_write_stats',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [value.to_string()])?;
    Ok(())
}

/// Finalize a single authored source inside its caller's transaction.
pub(crate) fn source_changed(conn: &Connection, at: &str) -> Result<()> {
    let dirty_trees = sync_source(conn, at)?;
    if ready(conn) {
        finish_content_write(conn, dirty_trees)?;
    }
    Ok(())
}

/// Sync a source and return its invalidations to the owner of the revision boundary.
pub(crate) fn sync_source(conn: &Connection, at: &str) -> Result<DirtyTrees> {
    sync_sources(conn, &BTreeSet::from([at.to_string()]))
}

/// Re-key Link rows through `mapping`, as sources and as targets. Two steps through a
/// marked value, so a chain (`3/2 -> 3/3`, `3/3 -> 3/4`) never maps a row twice and never meets the
/// key of a row still waiting to move.
fn rekey(conn: &Connection, mapping: &BTreeMap<String, String>) -> Result<()> {
    for (old, new) in mapping {
        conn.execute(
            "UPDATE links SET source=char(1)||?2 WHERE source=?1",
            params![old, new],
        )?;
        conn.execute(
            "UPDATE links SET target=char(1)||?2 WHERE target=?1",
            params![old, new],
        )?;
    }
    // Clear the marks row by row through the indexes; a scan of the whole table would cost the
    // archive's size on every rename.
    for new in mapping.values() {
        conn.execute(
            "UPDATE links SET source=?1 WHERE source=char(1)||?1",
            params![new],
        )?;
        conn.execute(
            "UPDATE links SET target=?1 WHERE target=char(1)||?1",
            params![new],
        )?;
    }
    Ok(())
}

/// Refresh the union of old/new targets once for one transaction's sources.
pub(crate) fn sync_sources(conn: &Connection, sources: &BTreeSet<String>) -> Result<DirtyTrees> {
    if !ready(conn) {
        crate::regenerate_reverse_links_tx(conn)?;
        let mut dirty_trees = DirtyTrees::default();
        dirty_trees.mark_all();
        dirty_trees.mark_connection_list();
        return Ok(dirty_trees);
    }
    let mut changes = Changes::default();
    for at in sources {
        changes.resync(conn, at)?;
    }
    let changed = refresh_reverse(conn, &changes.affected)?;
    write_stats(conn, sources.len(), changes.affected.len(), changed)?;
    Ok(changes.dirty_trees)
}

/// The Cards one structural write (move, insert, Side placement, delete, Citation key rename) changes,
/// gathered while it runs and refreshed once before its commit, so the write costs the Cards it
/// touches and their Link neighbours, not the archive (S1, #229). Addresses are current: each
/// rename maps the ones gathered before it. On an archive without the index, `finish` falls back to
/// the full regeneration.
#[derive(Clone, Default)]
pub(crate) struct Changes {
    pub(crate) dirty_trees: DirtyTrees,
    /// Cards whose generated Reverse link or Term use sections may change.
    affected: BTreeSet<String>,
    /// Sources whose index rows were re-read, re-keyed or dropped.
    sources: BTreeSet<String>,
    /// Sources whose chart rows still need to be checked against their stored bodies.
    rewritten_chart_sources: BTreeSet<String>,
    /// Preview items defer effects on earlier items until their savepoint commits.
    prior_effects: Option<Vec<PriorEffect>>,
}

#[derive(Clone)]
enum PriorEffect {
    Rename(BTreeMap<String, String>),
    ChartSynced(String),
}

impl Changes {
    pub(crate) fn preview_item() -> Self {
        Self { prior_effects: Some(Vec::new()), ..Self::default() }
    }

    pub(crate) fn merge(&mut self, item: Self) {
        for effect in item.prior_effects.into_iter().flatten() {
            match effect {
                PriorEffect::Rename(mapping) => self.remap_pending(&mapping),
                PriorEffect::ChartSynced(address) => {
                    self.rewritten_chart_sources.remove(&address);
                }
            }
        }
        self.affected.extend(item.affected);
        self.sources.extend(item.sources);
        self.rewritten_chart_sources.extend(item.rewritten_chart_sources);
        self.dirty_trees.ids.extend(item.dirty_trees.ids);
        self.dirty_trees.all |= item.dirty_trees.all;
        self.dirty_trees.connection_list |= item.dirty_trees.connection_list;
    }

    fn remap_pending(&mut self, mapping: &BTreeMap<String, String>) {
        for addresses in [&mut self.affected, &mut self.sources, &mut self.rewritten_chart_sources] {
            // Remove all old addresses before inserting any destinations (including swaps).
            let moved: Vec<_> = mapping.iter()
                .filter_map(|(old, new)| addresses.remove(old).then(|| new.clone()))
                .collect();
            addresses.extend(moved);
        }
    }

    fn chart_synced(&mut self, address: &str) {
        self.rewritten_chart_sources.remove(address);
        if let Some(effects) = &mut self.prior_effects {
            effects.push(PriorEffect::ChartSynced(address.to_string()));
        }
    }

    pub(crate) fn dirty_trees_mut(&mut self) -> &mut DirtyTrees {
        &mut self.dirty_trees
    }

    /// Re-read the index rows of the Card at `at` from its stored body; the Cards it linked before
    /// and links now need a refresh.
    pub(crate) fn resync(&mut self, conn: &Connection, at: &str) -> Result<()> {
        if !ready(conn) {
            return Ok(());
        }
        let card = crate::load_card(conn, at)?;
        let at = card.address.as_str();
        let old = source_rows(conn, at)?;
        let new = rows(&card)?;
        let targets: BTreeSet<_> = old.iter().chain(&new).map(|r| r.2.as_str()).collect();
        self.dirty_trees.collect_card(conn, at)?;
        for target in targets {
            self.dirty_trees.collect_card(conn, target)?;
            self.affected.insert(target.to_string());
        }
        self.affected.insert(at.to_string());
        self.sources.insert(at.to_string());
        if old != new {
            conn.execute("DELETE FROM links WHERE source=?1", [at])?;
            let mut insert = conn
                .prepare_cached("INSERT INTO links(source,ord,target,kind) VALUES(?1,?2,?3,?4)")?;
            for (source, ord, target, kind) in &new {
                insert.execute(params![source, ord, target, kind])?;
            }
        }
        if charts_ready(conn) {
            sync_chart_source(conn, &card)?;
            self.chart_synced(at);
        }
        Ok(())
    }

    /// Refresh a rewritten Card and verify its chart rows against its stored body.
    pub(crate) fn rewrote(&mut self, at: &str) {
        self.affected.insert(at.to_string());
        self.sources.insert(at.to_string());
        self.rewritten_chart_sources.insert(at.to_string());
    }

    /// The Cards that cite a retiring Card may display a Broken Link after the delete.
    pub(crate) fn collect_inbound_trees(
        &mut self,
        conn: &Connection,
        deleted: &BTreeSet<String>,
    ) -> Result<()> {
        if !ready(conn) {
            return Ok(());
        }
        let mut spellings = BTreeSet::new();
        for at in deleted {
            spellings.extend(crate::coord::spellings(conn, at)?);
        }
        if !spellings.is_empty() {
            let sources = rewrite_sources(conn, &spellings)?;
            for source in sources.difference(deleted) {
                self.dirty_trees.collect_card(conn, source)?;
            }
        }
        Ok(())
    }

    /// Drop the rows of the Cards about to be deleted; the Cards they linked need a refresh.
    pub(crate) fn drop_sources(&mut self, conn: &Connection, deleted: &BTreeSet<String>) -> Result<()> {
        if !ready(conn) {
            return Ok(());
        }
        for at in deleted {
            self.dirty_trees.collect_card(conn, at)?;
            for (_, _, target, _) in source_rows(conn, at)? {
                self.dirty_trees.collect_card(conn, &target)?;
                self.affected.insert(target);
            }
            conn.execute("DELETE FROM links WHERE source=?1", [at])?;
            if charts_ready(conn) {
                conn.execute("DELETE FROM chart_links WHERE source=?1", [at])?;
            }
            self.sources.insert(at.clone());
            self.chart_synced(at);
        }
        Ok(())
    }

    /// After the Cards at the mapping's keys took their new addresses: re-key their rows as sources
    /// and as targets. A Card that a renamed Card links lists that source's address in its Reverse
    /// links, so it needs a refresh.
    pub(crate) fn renamed(&mut self, conn: &Connection, mapping: &BTreeMap<String, String>) -> Result<()> {
        if !ready(conn) || mapping.is_empty() {
            return Ok(());
        }
        let through = |at: &String| mapping.get(at).cloned().unwrap_or_else(|| at.clone());
        self.remap_pending(mapping);
        if let Some(effects) = &mut self.prior_effects {
            effects.push(PriorEffect::Rename(mapping.clone()));
        }
        for old in mapping.keys() {
            for row in source_rows(conn, old)? {
                self.affected.insert(through(&row.2));
            }
        }
        self.affected.extend(mapping.values().cloned());
        self.sources.extend(mapping.values().cloned());
        if charts_ready(conn) {
            let rewritten: BTreeSet<_> = rewrite_sources(conn, mapping.keys())?
                .iter()
                .map(through)
                .collect();
            // Clear every old source first so swaps and chains cannot erase rebuilt rows.
            for old in mapping.keys() {
                conn.execute("DELETE FROM chart_links WHERE source=?1", [old])?;
            }
            let moved: BTreeSet<_> = mapping.values().cloned().collect();
            for at in moved.union(&rewritten) {
                let mut card = crate::load_card(conn, at)?;
                // The caller stores this rewrite next. Index it here so subsequent operations
                // in the same transaction can already find the chart's new targets.
                if rewritten.contains(at) {
                    card.text = crate::replace_link_locations(&card.text, mapping)?.into();
                }
                sync_chart_source(conn, &card)?;
            }
        }
        rekey(conn, mapping)
    }

    /// Refresh the gathered Cards once and advance the archive revision.
    pub(crate) fn finish(mut self, conn: &Connection) -> Result<()> {
        if !ready(conn) {
            crate::regenerate_reverse_links_tx(conn)?;
            self.dirty_trees.mark_all();
            self.dirty_trees.mark_connection_list();
            return finish_content_write(conn, self.dirty_trees);
        }
        for at in &self.affected {
            self.dirty_trees.collect_card(conn, at)?;
        }
        if charts_ready(conn) {
            for at in &self.rewritten_chart_sources {
                sync_chart_source(conn, &crate::load_card(conn, at)?)?;
            }
        }
        let changed = refresh_reverse(conn, &self.affected)?;
        write_stats(conn, self.sources.len(), self.affected.len(), changed)?;
        // Every unit test that makes a structural write also proves it against a fresh parse.
        #[cfg(test)]
        {
            // The oracle read does not count against the write it checks.
            let reads = crate::CARD_TEXT_READS.with(|count| count.get());
            let report = check(conn)?;
            crate::CARD_TEXT_READS.with(|count| count.set(reads));
            assert_eq!(report["ok"], true, "Link index after a structural write: {report}");
        }
        finish_content_write(conn, self.dirty_trees)
    }
}

/// The sources whose bodies link one of `targets`, read from the index (Term uses included).
pub(crate) fn sources_linking<'a>(
    conn: &Connection,
    targets: impl IntoIterator<Item = &'a String>,
) -> Result<BTreeSet<String>> {
    let mut query = conn.prepare_cached("SELECT DISTINCT source FROM links WHERE target=?1")?;
    let mut sources = BTreeSet::new();
    for target in targets {
        for source in query.query_map([target], |r| r.get::<_, String>(0))? {
            sources.insert(source?);
        }
    }
    Ok(sources)
}

/// The Cards a rename of `targets` rewrites: the sources that link one of them (the Link index) and
/// the Cards whose charts name one (the chart index). Without the chart index the charts are found
/// by a scan of the bodies that can hold a chart target at all.
pub(crate) fn rewrite_sources<'a>(
    conn: &Connection,
    targets: impl IntoIterator<Item = &'a String>,
) -> Result<BTreeSet<String>> {
    let targets: Vec<&String> = targets.into_iter().collect();
    let mut sources = sources_linking(conn, targets.iter().copied())?;
    if charts_ready(conn) {
        let mut query = conn.prepare_cached("SELECT source FROM chart_links WHERE target=?1")?;
        for target in &targets {
            for source in query.query_map([target], |r| r.get::<_, String>(0))? {
                sources.insert(source?);
            }
        }
        return Ok(sources);
    }
    let wanted: BTreeSet<&str> = targets.iter().map(|t| t.as_str()).collect();
    let mut query = conn.prepare_cached(
        "SELECT COALESCE(location, citation_key), text FROM cards WHERE instr(text,'data-zt')>0 OR instr(text,'[[')>0",
    )?;
    let rows = query
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (address, text) in rows {
        let body = crate::parse_card_text(&text)?.body;
        if crate::link::chart_targets(&body).iter().any(|t| wanted.contains(t.as_str())) {
            sources.insert(address);
        }
    }
    Ok(sources)
}

/// How many authored Link macros (Term uses included) name one of `targets`.
pub(crate) fn occurrences_of<'a>(
    conn: &Connection,
    targets: impl IntoIterator<Item = &'a String>,
) -> Result<usize> {
    let mut query = conn.prepare_cached("SELECT COUNT(*) FROM links WHERE target=?1")?;
    let mut count = 0;
    for target in targets {
        count += query.query_row([target], |r| r.get::<_, i64>(0))? as usize;
    }
    Ok(count)
}

fn source_rows(conn: &Connection, at: &str) -> Result<Vec<Row>> {
    let mut query =
        conn.prepare_cached("SELECT source,ord,target,kind FROM links WHERE source=?1 ORDER BY ord")?;
    let rows = query
        .query_map([at], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Validate only the referenced targets; generated text is never authoritative. The rules are the
/// root Link wrapper's: an ordinary Link needs an existing target, and a new Term use needs a Term
/// head with the legacy multiplicity exception (S10, #151).
pub(crate) fn validate(conn: &Connection, body: &str, old_body: Option<&str>) -> Result<()> {
    let exists = |at: &str| -> Result<bool> { Ok(crate::coord::canonical(conn, at)?.is_some()) };
    let is_head = |at: &str| crate::term::is_head(conn, at);
    crate::link::validate(body, old_body, exists, is_head)
}

fn refresh_reverse(conn: &Connection, affected: &BTreeSet<String>) -> Result<usize> {
    if affected.is_empty() {
        return Ok(0);
    }
    // The Link index migration can rebuild before archive startup adds title metadata.
    let mut sources = match conn.prepare_cached(
        "SELECT DISTINCT l.source, CASE WHEN l.kind = 'term' THEN 1 ELSE 0 END AS term, c.card_title
         FROM links l
         JOIN cards c ON (c.location=l.source OR c.citation_key=l.source)
         WHERE l.target=?1 ORDER BY l.source, term",
    ) {
        Ok(sources) => sources,
        Err(error) => {
            let has_title_column: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'card_title')",
                [],
                |r| r.get(0),
            )?;
            if has_title_column {
                return Err(error.into());
            }
            conn.prepare_cached(
                "SELECT DISTINCT l.source, CASE WHEN l.kind = 'term' THEN 1 ELSE 0 END AS term, NULL AS card_title
                 FROM links l
                 JOIN cards c ON (c.location=l.source OR c.citation_key=l.source)
                 WHERE l.target=?1 ORDER BY l.source, term",
            )?
        }
    };
    let mut changed = 0;
    let mut titles = HashMap::<String, String>::new();
    let mut done = BTreeSet::new();
    for target in affected {
        // A target spelled with a promoted Card's handle refreshes the Card at its current address.
        let Some(address) = crate::coord::canonical(conn, target)? else {
            continue;
        };
        if !done.insert(address.clone()) {
            continue;
        }
        let Some(card) = optional_card(conn, &address)? else {
            continue;
        };
        // One row per (source, form): ordinary Reverse links and Term uses are separate sections,
        // and a source that writes both forms to one target appears once in each (S11, #153).
        let mut rows = BTreeMap::new();
        for spelling in crate::coord::spellings(conn, &address)? {
            for row in sources.query_map([&spelling], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)? != 0,
                    r.get::<_, Option<String>>(2)?,
                ))
            })? {
                let (source, is_term, card_title) = row?;
                rows.entry((source, is_term)).or_insert(card_title);
            }
        }
        let mut ordinary = Vec::new();
        let mut term_uses = Vec::new();
        for ((address, is_term), card_title) in rows {
            // A refresh rewrites only generated sections, so a source's title stays put for the
            // whole call. Parse the source text only when its cached title is missing.
            let title = match titles.get(&address) {
                Some(title) => title.clone(),
                None => {
                    let title = match card_title {
                        Some(title) => title,
                        None => crate::parse_card_text(&crate::load_card(conn, &address)?.text)?.title,
                    };
                    titles.insert(address.clone(), title.clone());
                    title
                }
            };
            if is_term {
                term_uses.push((address, title));
            } else {
                ordinary.push((address, title));
            }
        }
        let reverse = crate::card::reverse_section(
            ordinary.iter().map(|(a, t)| (a.as_str(), t.as_str())),
            term_uses.iter().map(|(a, t)| (a.as_str(), t.as_str())),
        );
        let text = crate::card::with_reverse_section(&card.text, &reverse)?;
        if text.as_str() != card.text.as_ref() {
            changed += conn.execute(
                "UPDATE cards SET text=?1 WHERE row_id=?2",
                params![text, card.row_id],
            )?;
        }
    }
    Ok(changed)
}

fn optional_card(conn: &Connection, at: &str) -> Result<Option<crate::Card>> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE location=?1 OR citation_key=?1)",
        [at],
        |r| r.get(0),
    )?;
    if exists {
        Ok(Some(crate::load_card(conn, at)?))
    } else {
        Ok(None)
    }
}

fn row_fields(row: &Row) -> (&str, i64, &str, Option<&str>) {
    (row.0.as_str(), row.1, row.2.as_str(), row.3.as_deref())
}

/// The exact bytes `with_reverse_section` would replace, after the envelope was validated.
fn stored_reverse(text: &str) -> Option<&str> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        offset += line.len();
        if line.trim() == crate::card::REVERSE_MARKER {
            return line.ends_with('\n').then(|| &text[offset..]);
        }
    }
    None
}

/// Compare every indexed occurrence and stored generated section to a fresh parse.
pub(crate) fn check(conn: &Connection) -> Result<Value> {
    if !ready(conn) {
        bail!("Link index is not initialized; run a compatible `zt up` migration");
    }
    let cards = crate::load_cards(conn)?;
    let aliases = crate::coord::aliases(conn)?;
    let addresses: HashMap<&str, usize> = cards
        .iter()
        .enumerate()
        .map(|(index, card)| (card.address.as_str(), index))
        .collect();
    let mut titles = Vec::with_capacity(cards.len());
    let mut reverse = vec![(Vec::new(), Vec::new()); cards.len()];
    let check_charts = charts_ready(conn);
    let mut charts = BTreeSet::new();
    let mut stmt = conn.prepare("SELECT source,ord,target,kind FROM links ORDER BY source,ord")?;
    let mut actual = stmt.query_map([], |r| -> rusqlite::Result<Row> {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })?;
    let mut next_actual = actual.next().transpose()?;
    let (mut expected_count, mut actual_count) = (0_usize, 0_usize);
    let (mut first_missing, mut first_unexpected) = (None, None);
    // load_cards orders by stored address and the parser emits ascending ordinals. Merge this
    // stream with the index scan to retain the first difference on each side in tuple order.
    for (source, card) in cards.iter().enumerate() {
        let address = card.address.as_str();
        let parsed = crate::parse_card_text(&card.text).with_context(|| format!("Card `{address}`"))?;
        let links = LinkBody::parse(&parsed.body).with_context(|| format!("Card `{address}`"))?;
        for (ord, (target, kind, form)) in
            crate::model::read_link_kinds_from_parsed(&parsed.body, &links).enumerate()
        {
            let expected = (address, ord as i64, target, indexed_kind(kind, form));
            expected_count += 1;
            while next_actual.as_ref().is_some_and(|row| row_fields(row) < expected) {
                first_unexpected = first_unexpected.or(next_actual);
                actual_count += 1;
                next_actual = actual.next().transpose()?;
            }
            if next_actual.as_ref().is_some_and(|row| row_fields(row) == expected) {
                actual_count += 1;
                next_actual = actual.next().transpose()?;
            } else {
                first_missing.get_or_insert_with(|| json!(expected));
            }

            if let Some(&target) = addresses.get(target).or_else(|| {
                aliases.get(target).and_then(|address| addresses.get(address.as_str()))
            }) {
                let (ordinary, terms) = &mut reverse[target];
                let sources = if form == LinkForm::Term { terms } else { ordinary };
                // Each bucket is already in address order. Repeated macros and aliases from
                // this source collapse within their form, including uses of non-head targets.
                if sources.last() != Some(&source) {
                    sources.push(source);
                }
            }
        }
        if check_charts {
            for target in crate::link::chart_targets(&parsed.body) {
                charts.insert((card.address.clone(), target));
            }
        }
        titles.push(parsed.title);
    }
    while let Some(row) = next_actual {
        first_unexpected = first_unexpected.or(Some(row));
        actual_count += 1;
        next_actual = actual.next().transpose()?;
    }
    let mut faults = Vec::new();
    if check_charts {
        let mut stmt = conn.prepare("SELECT source,target FROM chart_links")?;
        let have = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<BTreeSet<_>>>()?;
        if charts != have {
            faults.push(json!({"kind":"charts","expected":charts.len(),"actual":have.len(),
                "first_missing":charts.difference(&have).next(),
                "first_unexpected":have.difference(&charts).next()}));
        }
    }
    if first_missing.is_some() || first_unexpected.is_some() {
        faults.push(
            json!({"kind":"occurrences","expected":expected_count,"actual":actual_count,
            "first_missing":first_missing,"first_unexpected":first_unexpected}),
        );
    }
    let source = |index: usize| (cards[index].address.as_str(), titles[index].as_str());
    for (card, (ordinary, terms)) in cards.iter().zip(reverse) {
        let section = crate::card::reverse_section(
            ordinary.into_iter().map(source),
            terms.into_iter().map(source),
        );
        if stored_reverse(&card.text) != Some(section.as_str()) {
            faults.push(json!({"kind":"reverse","address":card.address}));
        }
    }
    let stats: Option<String> = conn
        .query_row(
            "SELECT value FROM metadata WHERE key='link_write_stats'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let stats = stats
        .map(|s| serde_json::from_str::<Value>(&s))
        .transpose()?;
    Ok(
        json!({"ok":faults.is_empty(),"cards":cards.len(),"links":actual_count,"archive_revision":revision(conn)?,"faults":faults,"last_write":stats}),
    )
}

pub(crate) fn command(reindex: bool) -> Result<()> {
    let root = crate::require_archive_root()?;
    let mut conn = crate::open_existing_db(&root)?;
    if reindex {
        let _lock = crate::acquire_edit_lock_within(&root, std::time::Duration::from_secs(20), "migrate")?;
        if !ready(&conn) {
            bail!("Link index is not initialized; run `zt up` first");
        }
        let tx = conn.transaction()?;
        if check(&tx)?["ok"] != true {
            rebuild_and_finish(&tx)?;
        }
        tx.commit()?;
    }
    let read = conn.unchecked_transaction()?;
    let report = check(&read)?;
    read.commit()?;
    println!("{report}");
    if report["ok"] != true {
        bail!("Link index integrity check failed; run `zt reindex`");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{self, Outcome, Successor, Target, TypeChange};
    use crate::{Access, CardType, Workspace};

    const OWNER: Access = Access::Owner;

    /// A fresh archive: `indexed` runs the startup migration that builds the Link index, so the
    /// structural writers take the indexed path; without it they take the full-scan path the
    /// archive used before the index existed, which is the oracle the indexed path must match.
    fn archive(indexed: bool) -> tempfile::TempDir {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let conn = crate::open_db(temp.path()).unwrap();
        if indexed {
            assert!(ready(&conn));
        } else {
            conn.execute_batch("DROP TABLE links; DROP TABLE chart_links; DELETE FROM metadata WHERE key IN ('links_index_version','chart_index_version');")
                .unwrap();
            assert!(!ready(&conn));
        }
        temp
    }

    fn cards(root: &Path) -> Vec<(String, String, String)> {
        let conn = crate::open_db(root).unwrap();
        let mut cards = crate::load_cards(&conn)
            .unwrap()
            .into_iter()
            .map(|c| (c.address, c.text.to_string(), c.card_type.id().to_string()))
            .collect::<Vec<_>>();
        cards.sort();
        cards
    }

    fn regular(root: &Path) -> Vec<String> {
        let conn = crate::open_db(root).unwrap();
        let mut out = crate::load_cards(&conn)
            .unwrap()
            .into_iter()
            .filter(|c| !crate::is_tree_root(c))
            .map(|c| c.address)
            .collect::<Vec<_>>();
        out.sort();
        out
    }

    fn report(root: &Path) -> Value {
        let conn = crate::open_db(root).unwrap();
        check(&conn).unwrap()
    }

    /// Confirm a two-step change with the word its plan names.
    /// The reply carries the plan lines too, so two archives must agree on the plan as well (S2).
    fn confirmed(run: impl Fn(Option<&str>) -> Result<Outcome>) -> Result<Value> {
        match run(None)? {
            Outcome::Confirm { confirm, lines, .. } => match run(Some(&confirm))? {
                Outcome::Done(value) => Ok(serde_json::json!({"plan": lines, "done": value})),
                Outcome::Confirm { .. } => panic!("a confirmed change asked again"),
            },
            Outcome::Done(value) => Ok(value),
        }
    }

    fn card(title: &str, links: &[&str]) -> String {
        let body = links
            .iter()
            .map(|at| format!("见 [[{at}]]。"))
            .collect::<Vec<_>>()
            .join("\n\n");
        format!("# {title}\n\n{title}的正文。\n\n{body}\n")
    }

    #[test]
    fn refresh_reverse_preserves_sections_with_cached_and_legacy_titles() {
        thread_local! {
            static STATEMENTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
        }

        fn trace(sql: &str) {
            STATEMENTS.with_borrow_mut(|statements| statements.push(sql.to_owned()));
        }

        let temp = archive(true);
        let mut conn = crate::open_db(temp.path()).unwrap();
        conn.execute_batch(
            "INSERT INTO cards(location, is_topic, is_lit, text, card_title) VALUES
                ('9/0', 1, 0, '# Root', 'Root'),
                ('9/1', 0, 0, '# Target', 'Target'),
                ('9/3', 0, 0, '# Legacy source #', 'Legacy source'),
                ('9/2', 0, 0, '# Cached source', 'Cached source');
             UPDATE cards SET card_title = NULL WHERE location = '9/3';",
        )
        .unwrap();
        crate::coord::sync_raw_seeded_cards_for_test(&conn).unwrap();
        let target_id = crate::coord::card_id_of(&conn, "9/1").unwrap();
        conn.execute(
            "INSERT INTO card_handles(handle, card_id, origin_tree_id, local_seq)
             VALUES('~7#4', ?1, '~7', 4)",
            [&target_id],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO links(source, ord, target, kind) VALUES
                ('9/3', 0, '9/1', NULL), ('9/3', 1, '9/1', 'term'),
                ('9/2', 0, '9/1', NULL), ('9/2', 1, '~7#4', NULL),
                ('9/2', 2, '9/1', 'term'), ('9/2', 3, '~7#4', 'term'),
                ('9/2', 4, '9/1', NULL);",
        )
        .unwrap();

        let affected = BTreeSet::from(["9/1".to_owned(), "~7#4".to_owned()]);
        conn.trace(Some(trace));
        let changed = refresh_reverse(&conn, &affected);
        conn.trace(None);
        assert_eq!(changed.unwrap(), 1);
        let statements = STATEMENTS.with_borrow_mut(std::mem::take);
        let body_reads = statements
            .iter()
            .filter(|sql| sql.contains("bibtex, text, workspace, card_type"))
            .collect::<Vec<_>>();
        assert_eq!(body_reads.len(), 2, "{statements:?}");
        assert!(body_reads[0].contains("WHERE location = '9/1' OR citation_key = '9/1'"));
        assert!(body_reads[1].contains("WHERE location = '9/3' OR citation_key = '9/3'"));

        let target = crate::load_card(&conn, "9/1").unwrap();
        assert_eq!(
            stored_reverse(&target.text),
            Some(concat!(
                "## Reverse links\n\n- [[9/2]] Cached source\n- [[9/3]] Legacy source\n",
                "\n## Term uses\n\n- [[9/2]] Cached source\n- [[9/3]] Legacy source\n",
            )),
        );
    }

    #[test]
    fn link_index_migration_refreshes_reverse_before_title_column_exists() {
        let temp = archive(false);
        let root = temp.path();
        let (target, _) = ops::create_topic(root, OWNER, Workspace::Agent, "# Target\n").unwrap();
        ops::create_topic(
            root,
            OWNER,
            Workspace::Agent,
            &format!("# Legacy source\n\n[[{target}]]\n"),
        )
        .unwrap();
        let mut conn = crate::open_db(root).unwrap();
        let expected = crate::load_card(&conn, &target).unwrap().text;
        assert!(expected.contains("## Reverse links"));
        let cleared = crate::card::with_reverse_section(&expected, "").unwrap();
        conn.execute(
            "UPDATE cards SET text = ?1 WHERE location = ?2",
            params![cleared, target],
        )
        .unwrap();
        conn.execute_batch("ALTER TABLE cards DROP COLUMN card_title;")
            .unwrap();

        ensure_on_conn(root, &mut conn).unwrap();

        assert_eq!(crate::load_card(&conn, &target).unwrap().text, expected);
    }

    /// Two Topic trees and one Literature tree with Side branches, Direct chains, cross-tree Links,
    /// a Term Card and a Term use.
    fn seed(root: &Path) {
        ops::create_topic(root, OWNER, Workspace::Agent, "# 甲书\n").unwrap();
        ops::create_topic(root, OWNER, Workspace::Agent, "# 乙书\n").unwrap();
        ops::create_literature(
            root,
            OWNER,
            Workspace::Agent,
            "@book{Smith2024, title = {A Book}}",
            "# x\n\n文献。\n",
        )
        .unwrap();
        let direct = |at: &str, title: &str, links: &[&str]| {
            ops::create_successor(root, OWNER, Successor::Direct, at, CardType::Idea, None, &card(title, links))
                .unwrap()
                .0
        };
        let side = |at: &str, title: &str, links: &[&str]| {
            ops::create_successor(root, OWNER, Successor::Side, at, CardType::Idea, None, &card(title, links))
                .unwrap()
                .0
        };
        direct("0/0", "一", &[]);
        direct("0/1", "二", &["0/1"]);
        side("0/2", "二甲", &["0/2", "0/1"]);
        direct("0/2|a", "二甲续", &["0/2|a"]);
        side("0/2", "二乙", &["0/2|a|1"]);
        direct("0/2", "三", &["0/2|b", "0/0"]);
        direct("0/3", "四", &["0/2"]);
        side("0/4", "四甲", &["0/3"]);
        direct("1/0", "壹", &["0/4"]);
        direct("1/1", "贰", &["1/1", "0/2|a"]);
        direct("Smith2024", "第一节", &["0/3"]);
        direct("Smith2024/1", "第二节", &["Smith2024/1", "Smith2024"]);
        // A Term list (a Term Card without a name) and its Term head, a named Side successor.
        ops::create_successor_with_term(root, OWNER, Successor::Side, "1/1", CardType::Term, None, None, "# 术语表\n\n本书的术语。\n")
            .unwrap();
        ops::create_successor_with_term(
            root,
            OWNER,
            Successor::Side,
            "1/1|a",
            CardType::Term,
            None,
            Some("词"),
            "# 词\n\n术语：词\n",
        )
        .unwrap();
        let use_at = direct("1/2", "用词", &["1/1"]);
        let text = "# 用词\n\n这里用到[[词@1/1|a|a]]。\n\n见 [[1/1]]。\n";
        ops::edit(root, OWNER, &use_at, Some(text), TypeChange::default(), None).unwrap();
        side("Smith2024/1", "旁注", &["1/2", "0/4|a"]);
    }

    /// A small deterministic generator, so a failing sequence replays exactly.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn pick(&mut self, items: &[String]) -> String {
            items[(self.next() as usize) % items.len()].clone()
        }
    }

    /// One random structural (or plain) write, applied to `root`.
    fn step(root: &Path, rng: &mut Rng, op: u64, renames: &mut u32) -> std::result::Result<String, String> {
        let all = regular(root);
        let a = rng.pick(&all);
        let b = rng.pick(&all);
        let c = rng.pick(&all);
        let coin = rng.next() % 2 == 0;
        let letter = ["a", "b", "c"][(rng.next() % 3) as usize];
        let text = card(&format!("新{op}"), &[&c]);
        // A delete takes a whole Direct chain, so it waits until the archive has Cards to spare.
        let kind = if op % 9 == 5 && all.len() <= 12 { 7 } else { op % 9 };
        let outcome: Result<String> = match kind {
            0 => confirmed(|confirm| ops::move_card(root, OWNER, &a, &Target::Before(b.clone()), false, confirm))
                .map(|v| v.to_string()),
            1 => confirmed(|confirm| ops::move_card(root, OWNER, &a, &Target::Before(b.clone()), true, confirm))
                .map(|v| v.to_string()),
            2 => {
                let to = if coin {
                    crate::direct_successor(&b).unwrap()
                } else {
                    format!("{b}|{letter}")
                };
                confirmed(|confirm| ops::move_card(root, OWNER, &a, &Target::To(to.clone()), !coin, confirm))
                    .map(|v| v.to_string())
            }
            3 => confirmed(|confirm| {
                ops::insert_card_with_term(root, OWNER, &a, CardType::Idea, None, None, &text, confirm)
            })
            .map(|v| v.to_string()),
            4 => match crate::parent_location(&a) {
                Some(parent) => {
                    ops::create_side_before(root, OWNER, &parent, &a, CardType::Idea, None, None, &text).map(|v| v.0)
                }
                None => Ok(String::new()),
            },
            5 => {
                let into = coin.then_some(b.as_str());
                confirmed(|confirm| ops::delete(root, OWNER, &a, into, confirm)).map(|v| v.to_string())
            }
            6 => ops::edit(root, OWNER, &a, Some(&text), TypeChange::default(), None).map(|v| v.0),
            7 => {
                let kind = if coin { Successor::Direct } else { Successor::Side };
                ops::create_successor(root, OWNER, kind, &a, CardType::Idea, None, &text).map(|v| v.0)
            }
            _ => {
                *renames += 1;
                let key = format!("Smith2024r{}", *renames);
                let from = if *renames == 1 {
                    "Smith2024".to_string()
                } else {
                    format!("Smith2024r{}", *renames - 1)
                };
                let bibtex = format!("@book{{{key}, title = {{A Book}}}}");
                confirmed(|confirm| ops::edit_metadata(root, OWNER, &from, &bibtex, None, confirm))
                    .map(|v| v.to_string())
            }
        };
        outcome.map_err(|e| format!("{e:#}"))
    }

    /// S1 (#229): every structural writer on the indexed path leaves exactly the Cards the full-scan
    /// path leaves (authored bodies, Reverse links, Term uses), and the index matches a fresh parse.
    #[test]
    fn indexed_structural_writes_match_the_full_scan_path_step_by_step() {
        for seed_value in [1_u64, 7, 42] {
            let (indexed, scanned) = (archive(true), archive(false));
            seed(indexed.path());
            seed(scanned.path());
            assert_eq!(cards(indexed.path()), cards(scanned.path()), "seeded archives differ");
            let (mut left, mut right) = (Rng(seed_value), Rng(seed_value));
            let (mut renames_left, mut renames_right) = (0, 0);
            let mut applied = 0;
            for op in 0..60 {
                let kind = left.next();
                right.next();
                let got = step(indexed.path(), &mut left, kind, &mut renames_left);
                let want = step(scanned.path(), &mut right, kind, &mut renames_right);
                assert_eq!(got, want, "seed {seed_value} op {op}: the plan, the result or the refusal differs");
                applied += usize::from(got.is_ok());
                assert_eq!(
                    cards(indexed.path()),
                    cards(scanned.path()),
                    "seed {seed_value} op {op} (kind {}) {got:?}",
                    kind % 9
                );
                let report = report(indexed.path());
                assert_eq!(report["ok"], true, "seed {seed_value} op {op}: {report}");
            }
            assert!(applied >= 20, "seed {seed_value}: only {applied} writes applied");
        }
    }

    /// S1 (#229): a move re-indexes only the Cards it touches, not the whole archive.
    #[test]
    fn a_move_refreshes_only_the_cards_it_touches() {
        let temp = archive(true);
        let root = temp.path();
        seed(root);
        for n in 0..40 {
            ops::create_successor(root, OWNER, Successor::Side, "1/1", CardType::Idea, None, &card(&format!("填{n}"), &[]))
                .unwrap();
        }
        confirmed(|confirm| ops::move_card(root, OWNER, "0/4|a", &Target::Before("0/2|b".into()), false, confirm))
            .unwrap();
        let report = report(root);
        assert_eq!(report["ok"], true, "{report}");
        let last = &report["last_write"];
        assert!(last["indexed_cards"].as_u64().unwrap() <= 4, "{last}");
        assert!(last["refreshed_cards"].as_u64().unwrap() <= 12, "{last}");
    }
    /// S2 (#230): plans and gates read the Location set and the Link index, never every Card's
    /// text: a move (subtree, `alone`, to a free slot), an insert, a Side placement, a delete with
    /// `into`, a Citation key rename and the agent's Link-rewrite gate.
    #[test]
    fn planning_a_structural_write_reads_no_card_text() {
        let temp = archive(true);
        let root = temp.path();
        seed(root);
        let conn = crate::open_db(root).unwrap();
        let reads = || crate::CARD_TEXT_READS.with(|count| count.get());
        let before = reads();
        let subtree = crate::place::move_plan(&conn, "0/2|b", &Target::Before("0/2|a".into()), false).unwrap();
        assert_eq!(subtree.rewritten_links, 4, "0/2|a from 0/2|a|1 and 1/2, 0/2|a|1 from 0/2|b, 0/2|b from 0/3");
        crate::place::move_plan(&conn, "0/3", &Target::Before("0/2".into()), true).unwrap();
        crate::place::move_plan(&conn, "0/4", &Target::To("1/1|b".into()), false).unwrap();
        crate::place::insert_plan(&conn, "0/2|a").unwrap();
        crate::place::insert_side_plan(&conn, "0/2|a").unwrap();
        let delete = crate::delete_plan(&conn, "0/2|a").unwrap().into(&conn, "0/1").unwrap();
        assert_eq!(
            delete.inbound,
            vec![
                ("0/2|b".to_string(), "0/2|a|1".to_string()),
                ("1/2".to_string(), "0/2|a".to_string()),
            ]
        );
        crate::citation_rename_mapping(&conn, "Smith2024", "Smith2025").unwrap();
        Access::Agent
            .ensure_link_rewrites_allowed(&conn, &subtree.mapping)
            .unwrap();
        assert_eq!(reads(), before, "a plan read every Card");
    }

    /// A chart's click targets (`data-zt`, `[[…]]` in a chart fence) follow their Cards through a
    /// move and a delete with `into`, as Links do, on the indexed path and the full-scan path. A
    /// Card that names a moved Card only in a chart is still found (the chart index), and the
    /// index matches a fresh parse after each write (2026-11-13).
    #[test]
    fn chart_targets_follow_their_cards_through_moves_and_deletes() {
        for indexed in [true, false] {
            let temp = archive(indexed);
            let root = temp.path();
            seed(root);
            let (chart_target, _) = ops::create_successor(
                root, OWNER, Successor::Side, "1/1", CardType::Idea, None, &card("图的目标", &[]),
            )
            .unwrap();
            let text = format!(
                "# 图\n\n模型的图。\n\n```chart\n<div data-zt=\"0/4|a\">四甲</div><svg><g data-zt=\"{chart_target}\"><text>目标</text></g></svg><p>[[0/2|b]]</p>\n```\n"
            );
            let (figure, _) =
                ops::create_successor(root, OWNER, Successor::Side, "1/2", CardType::Idea, None, &text).unwrap();
            let body = || {
                let conn = crate::open_db(root).unwrap();
                crate::parse_card_text(&crate::load_card(&conn, &figure).unwrap().text).unwrap().body
            };
            confirmed(|confirm| ops::move_card(root, OWNER, "0/4|a", &Target::Before("0/2|b".into()), false, confirm))
                .unwrap();
            let moved = body();
            // Each chart target names the Card it named before the move, wherever it now stands.
            let at = |title: &str| {
                let conn = crate::open_db(root).unwrap();
                crate::load_cards(&conn)
                    .unwrap()
                    .into_iter()
                    .find(|c| c.text.starts_with(&format!("# {title}\n")))
                    .unwrap()
                    .address
            };
            let (four, two) = (at("四甲"), at("二乙"));
            assert_ne!(four, "0/4|a", "the Card moved");
            assert!(moved.contains(&format!("data-zt=\"{four}\">四甲")), "indexed {indexed}: {moved}");
            assert!(moved.contains(&format!("<p>[[{two}]]</p>")), "indexed {indexed}: {moved}");
            confirmed(|confirm| ops::delete(root, OWNER, &chart_target, Some("1/1"), confirm)).unwrap();
            let deleted = body();
            assert!(deleted.contains("<g data-zt=\"1/1\">"), "indexed {indexed}: {deleted}");
            if indexed {
                let report = report(root);
                assert_eq!(report["ok"], true, "{report}");
            }
        }
    }

    /// A Lock covers a chart's click targets too: a move that would rewrite a chart in a locked
    /// Card is refused, as a move that would rewrite its Link is.
    #[test]
    fn a_move_that_would_rewrite_a_chart_in_a_locked_card_is_refused() {
        for indexed in [true, false] {
            let temp = archive(indexed);
            let root = temp.path();
            seed(root);
            let (topic, _) = ops::create_topic(root, OWNER, Workspace::Agent, "# 锁\n").unwrap();
            let text = "# 图\n\n图。\n\n```chart\n<div data-zt=\"0/4|a\">四甲</div>\n```\n";
            ops::create_successor(root, OWNER, Successor::Direct, &topic, CardType::Idea, None, text).unwrap();
            let conn = crate::open_db(root).unwrap();
            let plan = crate::tree_lock::plan(&conn, &topic, Some("锁住")).unwrap();
            crate::tree_lock::lock_tx(&conn, &plan).unwrap();
            drop(conn);
            let error = confirmed(|confirm| {
                ops::move_card(root, OWNER, "0/4|a", &Target::Before("0/2|b".into()), false, confirm)
            })
            .unwrap_err();
            assert!(format!("{error:#}").contains("lock"), "indexed {indexed}: {error:#}");
        }
    }

    /// S2 (#230): an agent change that would rewrite a Link in a human Card is refused with the same
    /// words on the indexed path and on the full-scan path.
    #[test]
    fn an_agent_change_that_rewrites_a_human_link_is_refused_on_both_paths() {
        for indexed in [true, false] {
            let temp = archive(indexed);
            let root = temp.path();
            seed(root);
            let (topic, _) = ops::create_topic(root, OWNER, Workspace::Human, "# 人\n").unwrap();
            let (human, _) = ops::create_successor(
                root,
                OWNER,
                Successor::Direct,
                &topic,
                CardType::Idea,
                None,
                &card("人卡", &["0/2|b"]),
            )
            .unwrap();
            let error = confirmed(|confirm| {
                ops::move_card(root, Access::Agent, "0/2|b", &Target::Before("0/2|a".into()), false, confirm)
            })
            .unwrap_err();
            assert_eq!(
                format!("{error:#}"),
                format!(
                    "this change would rewrite Links in human workspace Card `{human}`, which is read-only for AI agents"
                ),
                "indexed: {indexed}"
            );
        }
    }
    /// S2 (#230): a whole structural write, plan and apply, reads no Card text beyond the Cards it
    /// touches: the Lock gate looks rows up by address and the Link index names the rewritten
    /// sources, so a large mapping no longer reads the archive once per moved Card.
    #[test]
    fn a_structural_write_reads_no_card_text_end_to_end() {
        let temp = archive(true);
        let root = temp.path();
        seed(root);
        let (delete_target, _) = ops::create_successor(
            root, OWNER, Successor::Side, "1/1", CardType::Idea, None, &card("待删除", &[]),
        )
        .unwrap();
        ops::create_successor(
            root, OWNER, Successor::Side, "1/2", CardType::Idea, None, &card("引用", &[&delete_target]),
        )
        .unwrap();
        let reads = || crate::CARD_TEXT_READS.with(|count| count.get());
        let before = reads();
        let conn = crate::open_db(root).unwrap();
        let mapping = BTreeMap::from([("0/2|a".to_string(), "0/2|c".to_string())]);
        crate::tree_lock::ensure_unlocked(&conn, crate::tree_lock::Change::Mapping(&mapping)).unwrap();
        drop(conn);
        assert_eq!(reads(), before, "the Lock gate read every Card");
        let mut counted = Vec::new();
        let mut count = |name: &str, write: &dyn Fn()| {
            let start = reads();
            write();
            counted.push((name.to_string(), reads() - start));
        };
        count("Side placement", &|| {
            ops::create_side_before(root, OWNER, "0/2", "0/2|a", CardType::Idea, None, None, &card("旁", &["0/1"]))
                .unwrap();
        });
        count("move", &|| {
            confirmed(|confirm| ops::move_card(root, OWNER, "0/2|c", &Target::Before("0/2|a".into()), false, confirm))
                .unwrap();
        });
        count("move alone", &|| {
            confirmed(|confirm| ops::move_card(root, OWNER, "0/3", &Target::Before("0/2".into()), true, confirm))
                .unwrap();
        });
        count("insert", &|| {
            confirmed(|confirm| {
                ops::insert_card_with_term(root, OWNER, "0/2", CardType::Idea, None, None, &card("插", &["0/1"]), confirm)
            })
            .unwrap();
        });
        count("delete into", &|| {
            confirmed(|confirm| ops::delete(root, OWNER, &delete_target, Some("1/1"), confirm)).unwrap();
        });
        count("Citation key rename", &|| {
            confirmed(|confirm| {
                ops::edit_metadata(root, OWNER, "Smith2024", "@book{Smith2025, title = {A Book}}", None, confirm)
            })
            .unwrap();
        });
        let read: Vec<_> = counted.iter().filter(|(_, n)| *n > 0).collect();
        assert!(read.is_empty(), "these writes read every Card: {read:?}");
    }
}
