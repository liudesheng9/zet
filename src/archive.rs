use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{
    CardType, ParsedCard, Workspace, card, compose_card_text, coord, coord_lock, entry, gate, hub,
    link, link_index, literature, math, model, parse_card_text, place, scope, spread, tree_lock,
    workspace,
};

#[derive(Clone, Default, Debug)]
pub(crate) struct DirtyTrees {
    pub(crate) ids: BTreeSet<String>,
    pub(crate) all: bool,
    pub(crate) connection_list: bool,
}

impl DirtyTrees {
    pub(crate) fn mark_tree(&mut self, tree_id: impl Into<String>) {
        self.ids.insert(tree_id.into());
    }

    pub(crate) fn mark_all(&mut self) {
        self.all = true;
    }

    pub(crate) fn mark_connection_list(&mut self) {
        self.connection_list = true;
    }

    pub(crate) fn collect_filing_count_change(
        &mut self,
        conn: &Connection,
        home: &coord::TreeRecord,
    ) -> Result<()> {
        self.mark_tree(&home.tree_id);
        if home.role == coord::TreeRole::Connection {
            self.mark_connection_list();
        }
        coord::collect_portal_hosts(conn, &home.tree_id, self)
    }

    pub(crate) fn is_empty(&self) -> bool {
        !self.all && self.ids.is_empty() && !self.connection_list
    }

    pub(crate) fn collect_card(&mut self, conn: &Connection, at: &str) -> Result<()> {
        if self.all || !coord::installed(conn) {
            return Ok(());
        }
        let mut lookup = conn.prepare_cached(
            "SELECT i.card_id FROM card_identity i JOIN cards c ON c.row_id = i.card_row
             WHERE (c.location = ?1 OR c.citation_key = ?1) AND i.status = 'live'",
        )?;
        let mut card_id: Option<String> = lookup.query_row([at], |row| row.get(0)).optional()?;
        if card_id.is_none()
            && coord::is_handle(at)
            && let Some(address) = coord::handle_target(conn, at)?
        {
            card_id = lookup.query_row([address], |row| row.get(0)).optional()?;
        }
        if let Some(card_id) = card_id {
            coord::collect_card_trees(conn, &card_id, self)?;
        }
        Ok(())
    }

    pub(crate) fn flush(self, conn: &Connection) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        if (self.all || !self.ids.is_empty())
            && conn
                .prepare_cached(
                    "SELECT EXISTS(SELECT 1 FROM pragma_table_info('trees') WHERE name = 'tree_rev')",
                )?
                .query_row([], |row| row.get::<_, bool>(0))?
        {
            if self.all {
                conn.execute("UPDATE trees SET tree_rev = tree_rev + 1", [])?;
            } else {
                let json_ids = serde_json::to_string(&self.ids)?;
                conn.execute(
                    "UPDATE trees SET tree_rev = tree_rev + 1
                     WHERE tree_id IN (SELECT value FROM json_each(?1))",
                    [json_ids],
                )?;
            }
        }
        if self.connection_list {
            link_index::bump_connection_list_writes(conn)?;
        }
        Ok(())
    }
}

pub(crate) fn db_path(root: &Path) -> PathBuf {
    root.join("zt.sqlite3")
}

/// A transaction's artifact store is beside its database. Use the caller's connection so
/// transaction helpers also work for shell, Session, and batch callers without a separate root.
pub(crate) fn require_artifacts_tx(
    conn: &Connection,
    before: Option<&str>,
    text: &str,
    cache: Option<&mut BTreeMap<String, crate::artifact::ArtifactStatus>>,
) -> Result<()> {
    if !text.contains('!') {
        return Ok(());
    }
    let root = conn
        .path()
        .and_then(|path| Path::new(path).parent())
        .context("Card artifact verification needs the archive directory")?;
    crate::artifact::require_present_with_ratchet(root, before, text, cache)
}

/// Also check the heading in its full Markdown context, where references can resolve through
/// definitions in the Card body.
pub(crate) fn refuse_new_card_title_artifacts(
    before: Option<(&str, &str)>,
    title: &str,
    text: &str,
) -> Result<()> {
    crate::artifact::refuse_new_title_artifact_images(before.map(|(title, _)| title), title)?;
    if !title.contains('!') {
        return Ok(());
    }
    let destinations = |text: &str| {
        let heading = text.trim_start();
        let heading_end = text.len() - heading.len() + heading.lines().next().map_or(0, str::len);
        zt_check::markdown_images::occurrences(text)
            .into_iter()
            .take_while(|image| image.span.start < heading_end)
            .filter_map(|image| {
                image.destination.starts_with(crate::artifact::SCHEME).then_some(image.destination)
            })
            .collect::<Vec<_>>()
    };
    let mut old = before.filter(|(old, _)| *old == title)
        .map(|(_, text)| destinations(text))
        .unwrap_or_default()
        .into_iter();
    if destinations(text).iter().any(|dest| !old.any(|previous| &previous == dest)) {
        bail!("a Card title cannot contain an Artifact image; put the image in the Card body");
    }
    Ok(())
}

pub(crate) fn log_path(root: &Path) -> PathBuf {
    root.join("zt.log")
}

pub(crate) fn edit_lock_path(root: &Path) -> PathBuf {
    root.join("zt.edit.lock")
}

pub(crate) fn edit_guard_path(root: &Path) -> PathBuf {
    root.join("zt.edit.guard")
}

pub(crate) fn log_event(root: &Path, event: &str) -> Result<()> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let line = format!("{seconds} {event}\n");
    let lock_path = root.join("zt.log.lock");
    let guard = open_guard_file(&lock_path)
        .with_context(|| format!("failed to open {}", lock_path.display()))?;
    guard.lock()
        .with_context(|| format!("failed to lock {}", lock_path.display()))?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path(root))
        .with_context(|| format!("failed to open {}", log_path(root).display()))?;
    file.write_all(line.as_bytes())?;
    Ok(())
}

pub(crate) fn initialize_database(root: &Path) -> Result<()> {
    let _lock = acquire_edit_lock(root, "startup")?;
    // R302: an archive that already existed is backed up before this binary first installs the
    // Tree Lock schema, and a fresh one has nothing to preserve.
    let archive_existed = db_path(root).exists();
    let mut conn = Connection::open(db_path(root))
        .with_context(|| format!("failed to open {}", db_path(root).display()))?;
    tree_lock::register_sql_functions(&conn)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    coord::check_generation(&conn)?;
    // Startup migrations before coordinate installation still write under the existing fence.
    match coord::schema_version(&conn)?.as_deref() {
        Some("2") => coord::register_writer_epoch(&conn, 2)?,
        Some("3") => coord::register_writer_epoch(&conn, 3)?,
        Some("4") => coord::register_writer_epoch(&conn, 4)?,
        Some("5") => coord::register_writer_epoch(&conn, 5)?,
        _ => {}
    }
    let integrity: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .context("failed to run SQLite integrity check")?;
    if integrity != "ok" {
        bail!("SQLite database is corrupted: {integrity}");
    }
    let cards_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'cards')",
        [],
        |row| row.get(0),
    )?;
    if cards_exists {
        let mut stmt = conn.prepare("PRAGMA table_info(cards)")?;
        let columns = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if columns == ["location", "is_topic", "text"] {
            bail!(
                "legacy cards schema detected; back up and manually migrate the database before starting this ZT version"
            );
        }
        let before_workspaces = [
            "row_id",
            "location",
            "citation_key",
            "is_topic",
            "is_lit",
            "bibtex",
            "text",
        ];
        let before_card_types = [&before_workspaces[..], &["workspace"]].concat();
        let before_facets = [&before_card_types[..], &["card_type"]].concat();
        let before_emphasis = [&before_facets[..], &["model_facet"]].concat();
        let before_level = [&before_emphasis[..], &["model_emphasis"]].concat();
        let before_hubs = [&before_level[..], &["model_level"]].concat();
        let before_math = [&before_hubs[..], &["hub_level"]].concat();
        let before_terms = [&before_math[..], &["math_form"]].concat();
        let before_title_meta = [&before_terms[..], &["term_name"]].concat();
        let mid_title_meta = [&before_title_meta[..], &["card_title"]].concat();
        let before_verified_quotes = [&before_title_meta[..], &["card_title", "is_restatement"]].concat();
        let current = [&before_verified_quotes[..], &["verified_quotes"]].concat();
        if columns != before_workspaces
            && columns != before_card_types
            && columns != before_facets
            && columns != before_emphasis
            && columns != before_level
            && columns != before_hubs
            && columns != before_math
            && columns != before_terms
            && columns != before_title_meta
            && columns != mid_title_meta
            && columns != before_verified_quotes
            && columns != current
        {
            bail!("unsupported cards schema; database was not modified");
        }
    }
    // Check declared generations before changing the schema or journal mode. A fresh archive
    // has no metadata table for the Tree Lock generation query yet.
    let metadata_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'metadata')",
        [],
        |r| r.get(0),
    )?;
    if metadata_exists {
        tree_lock::check_generation(&conn)?;
    }
    conn.execute_batch(&format!(
        "
        {}
        CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
            ON cards(citation_key COLLATE NOCASE)
            WHERE citation_key IS NOT NULL;
        CREATE TABLE IF NOT EXISTS metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
        cards_table("IF NOT EXISTS cards")
    ))?;
    if !archive_existed {
        conn.execute(
            "INSERT OR IGNORE INTO metadata(key, value) VALUES('next_topic_id', '0')",
            [],
        )?;
    }
    conn.pragma_update(None, "journal_mode", "WAL")?;
    // R051/R304 (S07-AC05): remember which canonical protection exists now, so the triggers a Card
    // rebuild below drops with the table are re-created instead of being reported as tampering.
    let protection = tree_lock::canonical_protection(&conn)?;
    // R293: a migration here can rebuild `cards`, change row identity or drop the protection
    // triggers, so an existing promise is compared and its evidence recorded before it runs.
    tree_lock::check_before_migration(&conn)?;
    ensure_workspace_column(&conn, root)?;
    ensure_card_type_column(&conn, root)?;
    ensure_model_facet_column(&conn, root)?;
    ensure_open_model_parts(&conn, root)?;
    ensure_model_level_column(&conn, root)?;
    ensure_hub_cards(&conn, root)?;
    ensure_math_form_column(&conn, root)?;
    ensure_finding_cards(&conn, root)?;
    ensure_term_cards(&conn, root)?;
    ensure_cited_cards(&conn, root)?;
    ensure_empirical_level(&conn, root)?;
    ensure_markdown_cards_on(&mut conn, root)?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS cards_hub_register
         ON cards(workspace, hub_level) WHERE card_type = 'hub'",
    )?;
    link_index::ensure_on_conn(root, &mut conn)?;
    // The Tree Lock tables and triggers are installed after every Card-table rebuild, so a
    // migration never drops the SQL backstop it just installed. The guarded startup comparison
    // inspects the protection catalog BEFORE repairing it, so an accidentally missing or altered
    // trigger is recorded and latched rather than silently restored (R290, R296–R298).
    ensure_title_metadata_columns(&conn, root)?;
    let has_verified_quotes: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'verified_quotes')",
        [],
        |row| row.get(0),
    )?;
    if !has_verified_quotes {
        conn.execute("ALTER TABLE cards ADD COLUMN verified_quotes TEXT", [])?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS cards_restatement_entries
         ON cards(row_id)
         WHERE is_restatement = 1;",
    )?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS cards_term_metadata
         ON cards(card_type, location, citation_key, term_name) WHERE card_type = 'term';
         CREATE INDEX IF NOT EXISTS cards_cited_location
         ON cards(card_type, location, citation_key) WHERE card_type = 'cited';",
    )?;
    // Startup has already ensured the Link table on this connection.
    if conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'links')",
        [], |row| row.get::<_, bool>(0),
    )? {
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS links_term_target_source
             ON links(target, source) WHERE kind = 'term';",
        )?;
    }
    literature::ensure_type_table(&conn)?;
    {
        // R051/R304 (S07-AC05): the rebuilds above dropped the triggers that belong to `cards`.
        // They are re-created here, after the final rename and before the guarded comparison, so an
        // authorized rebuild is not recorded as tampering. A trigger already missing before the
        // rebuild keeps its recorded evidence and is left to the guarded comparison.
        let restored = tree_lock::restore_rebuilt_protection(&conn, &protection)?;
        if !restored.is_empty() {
            log_event(
                root,
                &format!(
                    "tree lock rebuild: protection reinstalled after the Card rebuild: {}",
                    restored.join(", ")
                ),
            )
            .ok();
        }
        // R302 (S07-AC01): one consistent SQLite backup before the first installation. It is taken
        // before the guarded transaction, so a failed installation still leaves it for rollback.
        if let Some(backup) = tree_lock::backup_before_install(&conn, root, archive_existed)? {
            log_event(
                root,
                &format!("installing tree lock protection; backup {}", backup.display()),
            )
            .ok();
        }
        let guard = tree_lock::startup_guard(&conn)?;
        let integrity = &guard.integrity;
        if guard.recorded > 0 || !guard.repaired.is_empty() {
            log_event(
                root,
                &format!(
                    "tree lock startup: {} new fault event(s) recorded; protection reinstalled: {}",
                    guard.recorded,
                    if guard.repaired.is_empty() {
                        "none".to_string()
                    } else {
                        guard.repaired.join(", ")
                    }
                ),
            )
            .ok();
        }
        if !integrity.ok() {
            log_event(root, &format!("tree lock {}", integrity.summary())).ok();
        }
    }
    // Install or upgrade coordinate storage after the Lock tables, then fence all writer tables.
    coord::ensure_schema(&conn, root)?;
    Ok(())
}

/// `CREATE TABLE <name> (…)` for the current cards schema. A Model facet is a
/// short label of the model's author; only a Model part has an emphasis, only
/// a Model Card (no facet) has an elaboration level or a Math form, and only a
/// Hub Card has a hub level.
fn cards_table(name: &str) -> String {
    format!(
        "CREATE TABLE {name} (
            row_id INTEGER PRIMARY KEY,
            location TEXT UNIQUE,
            citation_key TEXT UNIQUE,
            is_topic INTEGER NOT NULL CHECK(is_topic IN (0, 1)),
            is_lit INTEGER NOT NULL CHECK(is_lit IN (0, 1)),
            bibtex TEXT,
            text TEXT NOT NULL,
            workspace TEXT NOT NULL DEFAULT 'human' CHECK(workspace IN ('human', 'agent')),
            card_type TEXT NOT NULL DEFAULT 'idea' CHECK(card_type IN ('idea', 'event', 'finding', 'model', 'hub', 'term', 'cited')),
            model_facet TEXT CHECK(model_facet IS NULL OR length(model_facet) BETWEEN 1 AND {}),
            model_emphasis TEXT CHECK(model_emphasis IS NULL OR model_emphasis IN ('core', 'aside')),
            model_level TEXT CHECK(model_level IS NULL OR model_level IN ('concept', 'formal', 'empirical')),
            hub_level TEXT CHECK(hub_level IS NULL OR hub_level IN ('line', 'topic', 'field', 'register')),
            math_form TEXT CHECK(math_form IS NULL OR math_form IN ({})),
            term_name TEXT CHECK(term_name IS NULL OR length(term_name) BETWEEN 1 AND {}),
            card_title TEXT,
            is_restatement INTEGER CHECK(is_restatement IS NULL OR is_restatement IN (0, 1)),
            verified_quotes TEXT,
            CHECK(
                (is_lit = 0 AND location IS NOT NULL AND citation_key IS NULL AND bibtex IS NULL)
                OR
                (is_lit = 1 AND is_topic = 0 AND location IS NULL AND citation_key IS NOT NULL AND bibtex IS NOT NULL)
            ),
            CHECK(model_emphasis IS NULL OR model_facet IS NOT NULL),
            CHECK(model_level IS NULL OR (card_type = 'model' AND model_facet IS NULL)),
            CHECK(hub_level IS NULL OR card_type = 'hub'),
            CHECK(math_form IS NULL OR (card_type = 'model' AND model_facet IS NULL)),
            CHECK(term_name IS NULL OR card_type = 'term')
        );",
        model::Facet::MAX_CHARS,
        math_form_values(),
        crate::term::MAX_NAME_CHARS
    )
}

/// The Math forms as an SQL list: `'theory', 'definition', …`.
pub(crate) fn math_form_values() -> String {
    math::MathForm::ALL
        .iter()
        .map(|form| format!("'{}'", form.id()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Archives written before Model Cards could state a mathematical unit: add the
/// `math_form` column with no form on any Model Card. A column added by ALTER
/// TABLE takes only column constraints, so the rule that only a Model Card has
/// a form is kept by `math::set_form` and `model::set`.
fn ensure_math_form_column(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'math_form')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    conn.execute_batch(&format!(
        "ALTER TABLE cards ADD COLUMN math_form TEXT
             CHECK(math_form IS NULL OR math_form IN ({}));",
        math_form_values()
    ))
    .context("failed to add Math forms to the archive")?;
    log_event(root, "added math forms; no model card states a unit yet").ok();
    Ok(())
}

/// Archives created before Workspaces existed hold only the human's Cards:
/// add the `workspace` column with every existing Card in the human workspace.
fn ensure_workspace_column(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'workspace')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    conn.execute_batch(
        "ALTER TABLE cards ADD COLUMN workspace TEXT NOT NULL DEFAULT 'human'
             CHECK(workspace IN ('human', 'agent'));",
    )
    .context("failed to add Workspaces to the archive")?;
    log_event(
        root,
        "added workspaces; existing cards are in the human workspace",
    )
    .ok();
    Ok(())
}

/// Archives created before Card types existed hold only Idea Cards: add the
/// `card_type` column with every existing Card an Idea Card.
fn ensure_card_type_column(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'card_type')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    conn.execute_batch(
        "ALTER TABLE cards ADD COLUMN card_type TEXT NOT NULL DEFAULT 'idea'
             CHECK(card_type IN ('idea', 'event', 'finding', 'model', 'hub'));",
    )
    .context("failed to add Card types to the archive")?;
    log_event(root, "added card types; existing cards are idea cards").ok();
    Ok(())
}

/// Archives created before Model parts existed have no facets: add the
/// `model_facet` column with every existing Model Card a head.
fn ensure_model_facet_column(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'model_facet')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    conn.execute_batch("ALTER TABLE cards ADD COLUMN model_facet TEXT;")
        .context("failed to add Model facets to the archive")?;
    log_event(
        root,
        "added model facets; existing model cards are model heads",
    )
    .ok();
    Ok(())
}

fn rebuild_cards(conn: &Connection, rebuild: impl FnOnce(&Connection) -> Result<()>) -> Result<()> {
    let foreign_keys: bool = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
    let suspend_foreign_keys = foreign_keys || coord::installed(conn);
    if suspend_foreign_keys {
        // SQLite applies this setting only outside a transaction. The rebuild preserves row IDs,
        // so references must survive the DROP until the replacement table is in place.
        conn.pragma_update(None, "foreign_keys", "OFF")?;
    }
    let result = (|| {
        let tx =
            rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
        rebuild(&tx)?;
        let violation = tx
            .query_row("PRAGMA foreign_key_check", [], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(2)?))
            })
            .optional()?;
        if let Some((table, parent)) = violation {
            bail!("Card rebuild left a foreign-key violation in {table} referencing {parent}");
        }
        tx.commit()?;
        Ok(())
    })();
    let restore = if suspend_foreign_keys {
        let setting = if foreign_keys { "ON" } else { "OFF" };
        conn.pragma_update(None, "foreign_keys", setting)
            .with_context(|| format!("failed to restore foreign_keys to {setting}"))
    } else {
        Ok(())
    };
    result.and(restore)
}

/// Archives written before a model's author chose its facets allow only the
/// eight common facets and have no emphasis. SQLite cannot drop a CHECK, so
/// the cards table is rebuilt in one transaction after a backup copy; every
/// Card keeps its row id, facet, and text, and no part has an emphasis.
fn ensure_open_model_parts(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'model_emphasis')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))?;
    if cards > 0 {
        let backup = root.join(format!(
            "zt.sqlite3.pre-open-models-{}.bak",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
    }
    let columns = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet";
    rebuild_cards(conn, |conn| {
        conn.execute_batch(&format!(
            "{}
             INSERT INTO cards_open_models ({columns}) SELECT {columns} FROM cards;
             DROP TABLE cards;
             ALTER TABLE cards_open_models RENAME TO cards;
             CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
                 ON cards(citation_key COLLATE NOCASE)
                 WHERE citation_key IS NOT NULL;",
            cards_table("cards_open_models")
        ))?;
        Ok(())
    })
    .context("failed to let Model parts take any facet")?;
    log_event(
        root,
        "model facets are free labels and model parts may carry an emphasis",
    )
    .ok();
    Ok(())
}

/// Archives written before models had elaboration levels: add the
/// `model_level` column with no level on any Model Card. A column added by
/// ALTER TABLE takes only column constraints, so the rule that only a Model
/// Card has a level is kept by `model::set_level` and `model::set`.
fn ensure_model_level_column(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'model_level')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    conn.execute_batch(
        "ALTER TABLE cards ADD COLUMN model_level TEXT
             CHECK(model_level IS NULL OR model_level IN ('concept', 'formal', 'empirical'));",
    )
    .context("failed to add elaboration levels to the archive")?;
    log_event(
        root,
        "added model elaboration levels; no model has a level yet",
    )
    .ok();
    Ok(())
}

/// Archives written before Hub Cards existed allow only the Idea, Event, and
/// Model types and have no hub level. SQLite cannot change a CHECK, so the
/// cards table is rebuilt in one transaction after a backup copy; every Card
/// keeps its row id, type, facet, emphasis, level, and text, and no Card is a
/// Hub Card.
fn ensure_hub_cards(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'hub_level')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        return Ok(());
    }
    ensure_model_level_column(conn, root)?;
    let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))?;
    if cards > 0 {
        let backup = root.join(format!(
            "zt.sqlite3.pre-hub-cards-{}.bak",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
    }
    let columns = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level";
    rebuild_cards(conn, |conn| {
        conn.execute_batch(&format!(
            "{}
             INSERT INTO cards_hubs ({columns}) SELECT {columns} FROM cards;
             DROP TABLE cards;
             ALTER TABLE cards_hubs RENAME TO cards;
             CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
                 ON cards(citation_key COLLATE NOCASE)
                 WHERE citation_key IS NOT NULL;",
            cards_table("cards_hubs")
        ))?;
        Ok(())
    })
    .context("failed to add Hub Cards to the archive")?;
    log_event(root, "added hub cards; no card is a hub card yet").ok();
    Ok(())
}

/// Archives written before Finding Cards existed allow only the Idea, Event,
/// Model, and Hub types. No column is added, so the stored table definition
/// tells whether `finding` is allowed. SQLite cannot change a CHECK, so the
/// cards table is rebuilt in one transaction after a backup copy; every Card
/// keeps its row id, type, facet, emphasis, levels, form, and text, and no
/// Card is a Finding Card.
fn ensure_finding_cards(conn: &Connection, root: &Path) -> Result<()> {
    let definition: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'cards'",
        [],
        |row| row.get(0),
    )?;
    if definition.contains("'finding'") {
        return Ok(());
    }
    ensure_math_form_column(conn, root)?;
    let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))?;
    if cards > 0 {
        let backup = root.join(format!(
            "zt.sqlite3.pre-finding-cards-{}.bak",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
    }
    let columns = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form";
    rebuild_cards(conn, |conn| {
        conn.execute_batch(&format!(
            "{}
             INSERT INTO cards_findings ({columns}) SELECT {columns} FROM cards;
             DROP TABLE cards;
             ALTER TABLE cards_findings RENAME TO cards;
             CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
                 ON cards(citation_key COLLATE NOCASE)
                 WHERE citation_key IS NOT NULL;",
            cards_table("cards_findings")
        ))?;
        Ok(())
    })
    .context("failed to add Finding Cards to the archive")?;
    log_event(root, "added finding cards; no card is a finding card yet").ok();
    Ok(())
}

/// Allow the Card type `cited` (#217). Only the type CHECK changes, so the cards table is rebuilt
/// with every column kept, as the Finding Card upgrade did; a non-empty archive is backed up first.
fn ensure_cited_cards(conn: &Connection, root: &Path) -> Result<()> {
    let definition: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'cards'",
        [],
        |row| row.get(0),
    )?;
    if definition.contains("'cited'") {
        return Ok(());
    }
    let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))?;
    if cards > 0 {
        let backup = root.join(format!(
            "zt.sqlite3.pre-cited-cards-{}.bak",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
    }
    let columns = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form, term_name";
    rebuild_cards(conn, |conn| {
        conn.execute_batch(&format!(
            "{}
             INSERT INTO cards_cited ({columns}) SELECT {columns} FROM cards;
             DROP TABLE cards;
             ALTER TABLE cards_cited RENAME TO cards;
             CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
                 ON cards(citation_key COLLATE NOCASE)
                 WHERE citation_key IS NOT NULL;",
            cards_table("cards_cited")
        ))?;
        Ok(())
    })
    .context("failed to add Cited Cards to the archive")?;
    log_event(root, "added cited cards; no card is a cited card yet").ok();
    Ok(())
}

/// Archives written before empirical models allow only the levels `concept` and `formal`.
/// SQLite cannot change a CHECK, so the cards table is rebuilt in one transaction after a
/// backup copy, as for Cited Cards: every Card keeps its row id, its fields and its text, and no
/// model is empirical yet (docs/empirical-models-proposal.md §4.1).
fn ensure_empirical_level(conn: &Connection, root: &Path) -> Result<()> {
    let definition: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'cards'",
        [],
        |row| row.get(0),
    )?;
    if definition.contains("'empirical'") {
        return Ok(());
    }
    let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))?;
    if cards > 0 {
        let backup = root.join(format!(
            "zt.sqlite3.pre-empirical-models-{}.bak",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
    }
    let columns = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form, term_name";
    rebuild_cards(conn, |conn| {
        conn.execute_batch(&format!(
            "{}
             INSERT INTO cards_empirical ({columns}) SELECT {columns} FROM cards;
             DROP TABLE cards;
             ALTER TABLE cards_empirical RENAME TO cards;
             CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
                 ON cards(citation_key COLLATE NOCASE)
                 WHERE citation_key IS NOT NULL;",
            cards_table("cards_empirical")
        ))?;
        Ok(())
    })
    .context("failed to add empirical models to the archive")?;
    log_event(root, "added empirical models (level 3); no model is empirical yet").ok();
    Ok(())
}

/// One Card row's identity as a migration must preserve it: every stored column except the new
/// Term name. Comparing these rows before and after a rebuild proves the row ids, addresses, text,
/// Workspace, type fields and BibTeX stayed exactly as they were (S07-AC04, R0240).
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct CardIdentityRow {
    row_id: i64,
    location: Option<String>,
    citation_key: Option<String>,
    is_topic: i64,
    is_lit: i64,
    bibtex: Option<String>,
    text: String,
    workspace: String,
    card_type: String,
    model_facet: Option<String>,
    model_emphasis: Option<String>,
    model_level: Option<String>,
    hub_level: Option<String>,
    math_form: Option<String>,
}

pub(crate) fn card_identity_rows(conn: &Connection) -> Result<Vec<CardIdentityRow>> {
    let annotate = |error| annotate_sqlite_read(conn, "card_identity_rows", error);
    let mut stmt = conn.prepare(
        "SELECT row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace,
                card_type, model_facet, model_emphasis, model_level, hub_level, math_form
           FROM cards ORDER BY row_id",
    ).map_err(&annotate)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(CardIdentityRow {
                row_id: row.get(0)?,
                location: row.get(1)?,
                citation_key: row.get(2)?,
                is_topic: row.get(3)?,
                is_lit: row.get(4)?,
                bibtex: row.get(5)?,
                text: row.get(6)?,
                workspace: row.get(7)?,
                card_type: row.get(8)?,
                model_facet: row.get(9)?,
                model_emphasis: row.get(10)?,
                model_level: row.get(11)?,
                hub_level: row.get(12)?,
                math_form: row.get(13)?,
            })
        }).map_err(&annotate)?
        .collect::<rusqlite::Result<Vec<_>>>().map_err(annotate)?;
    Ok(rows)
}

/// Archives written before Term Cards existed allow only the first five types and have no
/// `term_name`. SQLite cannot change a CHECK, so the cards table is rebuilt in one transaction
/// after a consistent backup: every Card keeps its row id, identity, Legacy text, Workspace, type
/// fields and Lock evidence, the new field starts null, and the current indexes are re-created.
/// When the archive still declares Tree Lock generation 1, the same transaction installs the
/// term-aware generation-2 protection, so the widened schema and the contract that protects it
/// change together (S07-AC04/AC07, R0234-R0248).
fn ensure_term_cards(conn: &Connection, root: &Path) -> Result<()> {
    let has_column: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'term_name')",
        [],
        |row| row.get(0),
    )?;
    if has_column {
        // The previous release always lacks the column, so this arm only handles a state a partial
        // manual change left behind. The protection still moves as one validated transaction.
        if tree_lock::upgrade_generation(conn)? {
            log_event(root, "installed term-aware tree lock generation 2").ok();
        }
        return Ok(());
    }
    // Every earlier column list already exists: `initialize_database` runs `ensure_finding_cards`
    // (and the steps before it) first, and the column generations above accept only those shapes.
    // Keeping this rebuild the only transaction from the previous release lets the widened table
    // and the generation-2 protection commit together.
    let generation = tree_lock::stored_generation(conn)?;
    let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))?;
    if cards > 0 {
        let backup = root.join(format!(
            "zt.sqlite3.pre-term-cards-{}.bak",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
    }
    let before_rows = card_identity_rows(conn)?;
    let before_locks = tree_lock::check(conn)?;
    let columns = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form";
    rebuild_cards(conn, |conn| {
        conn.execute_batch(&format!(
            "{}
             INSERT INTO cards_terms ({columns}) SELECT {columns} FROM cards;
             DROP TABLE cards;
             ALTER TABLE cards_terms RENAME TO cards;
             CREATE UNIQUE INDEX IF NOT EXISTS cards_citation_key_nocase
                 ON cards(citation_key COLLATE NOCASE)
                 WHERE citation_key IS NOT NULL;",
            cards_table("cards_terms")
        ))
        .context("failed to rebuild the cards table for Term Cards")?;
        if generation == Some(tree_lock::Generation::One) {
            tree_lock::upgrade_generation_tx(conn)?;
        }
        // R0240: prove the result before the new writes are enabled. The checks run inside the
        // transaction, so a failure leaves the archive exactly as it was.
        if card_identity_rows(conn)? != before_rows {
            bail!("the Term Card migration changed a stored Card; archive was not modified");
        }
        let after_locks = tree_lock::check(conn)?;
        let faults = |set: &tree_lock::Integrity| {
            set.faults.iter().map(tree_lock::Fault::value).collect::<Vec<_>>()
        };
        if faults(&after_locks) != faults(&before_locks) {
            bail!("the Term Card migration changed Lock integrity; archive was not modified");
        }
        let loaded = load_cards(conn)?;
        if loaded.len() != before_rows.len() || loaded.iter().any(|card| card.term_name.is_some()) {
            bail!("the Term Card migration did not read back; archive was not modified");
        }
        if generation == Some(tree_lock::Generation::One)
            && tree_lock::stored_generation(conn)? != Some(tree_lock::Generation::Two)
        {
            bail!("the Term Card migration did not install generation 2; archive was not modified");
        }
        Ok(())
    })
    .context("failed to migrate the archive to Term Cards")?;
    log_event(
        root,
        "added Term Cards; no card is a term card yet, and Lock generation 2 protects the new name",
    )
    .ok();
    Ok(())
}

/// Pre-parsed `(title, is_restatement)` metadata stored beside each Card for fast `export_titles`.
pub(crate) fn card_title_meta(text: &str) -> Result<(String, i64)> {
    let parsed = parse_card_text(text)?;
    let restatement = i64::from(entry::is_restatement_entry(&parsed.body));
    Ok((parsed.title, restatement))
}

/// Add missing title metadata and backfill it in one transaction under the startup edit lock.
fn ensure_title_metadata_columns(conn: &Connection, root: &Path) -> Result<()> {
    let (has_title, has_restatement): (bool, bool) = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'card_title'),
                EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'is_restatement')",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if has_title && has_restatement {
        let any_null: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM cards WHERE card_title IS NULL OR is_restatement IS NULL)",
            [],
            |row| row.get(0),
        )?;
        if !any_null {
            return Ok(());
        }
    }
    conn.execute_batch("BEGIN IMMEDIATE;")?;
    let res = (|| -> Result<usize> {
        if !has_title {
            conn.execute_batch("ALTER TABLE cards ADD COLUMN card_title TEXT;")
                .context("failed to add card_title column to the archive")?;
        }
        if !has_restatement {
            conn.execute_batch(
                "ALTER TABLE cards ADD COLUMN is_restatement INTEGER
                     CHECK(is_restatement IS NULL OR is_restatement IN (0, 1));",
            )
            .context("failed to add is_restatement column to the archive")?;
        }
        let mut updated = 0usize;
        let mut cursor: i64 = 0;
        let mut sel = conn.prepare(
            "SELECT row_id, text FROM cards
             WHERE row_id > ?1 AND (card_title IS NULL OR is_restatement IS NULL)
             ORDER BY row_id LIMIT 1024",
        )?;
        let mut upd = conn.prepare(
            "UPDATE cards SET card_title = ?1, is_restatement = ?2 WHERE row_id = ?3",
        )?;
        loop {
            let chunk: Vec<(i64, String)> = sel
                .query_map([cursor], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if chunk.is_empty() {
                break;
            }
            for (row_id, text) in chunk {
                cursor = row_id;
                if let Ok((title, restatement)) = card_title_meta(&text) {
                    upd.execute(params![title, restatement, row_id])?;
                    updated += 1;
                }
            }
        }
        Ok(updated)
    })();
    match res {
        Ok(updated) => {
            conn.execute_batch("COMMIT;")?;
            if updated > 0 {
                log_event(root, &format!("backfilled title metadata for {updated} card(s)")).ok();
            }
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(err)
        }
    }
}

const CARD_FORMAT: &str = "markdown";

/// Let readers use an initialized archive without contending with a writer. Route any required
/// Markdown or Link index migration through the startup owner.
#[cfg(test)]
pub(crate) fn ensure_markdown_cards(root: &Path) -> Result<()> {
    if db_path(root).exists() {
        let conn = open_existing_db(root)?;
        if link_index::charts_ready(&conn) && markdown_cards_ready(&conn)? {
            return Ok(());
        }
    }
    initialize_database(root)
}

fn markdown_cards_ready(conn: &Connection) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT value FROM metadata WHERE key = 'card_format'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .as_deref()
        == Some(CARD_FORMAT))
}

/// Convert legacy Card text on the startup connection after backing up the archive.
fn ensure_markdown_cards_on(conn: &mut Connection, root: &Path) -> Result<()> {
    if markdown_cards_ready(conn)? {
        return Ok(());
    }
    let cards = load_cards(conn)?;
    let converted = cards
        .iter()
        .filter_map(|card| Some((card.row_id, card::from_legacy_text(&card.text)?)))
        .collect::<Vec<_>>();
    if !converted.is_empty() {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let backup = root.join(format!("zt.sqlite3.pre-markdown-{seconds}.bak"));
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy().to_string()])
            .with_context(|| format!("failed to back up the archive to {}", backup.display()))?;
        log_event(
            root,
            &format!(
                "converting {} cards to Markdown; backup {}",
                converted.len(),
                backup.display()
            ),
        )
        .ok();
    }
    let tx = conn.transaction()?;
    for (row_id, text) in &converted {
        tx.execute(
            "UPDATE cards SET text = ?1 WHERE row_id = ?2",
            params![text, row_id],
        )?;
    }
    regenerate_reverse_links_tx(&tx).context("failed to convert Cards to Markdown")?;
    tx.execute(
        "INSERT INTO metadata(key, value) VALUES('card_format', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [CARD_FORMAT],
    )?;
    tx.commit()?;
    Ok(())
}

#[derive(Default)]
pub(crate) struct Counts {
    pub(crate) total: i64,
    pub(crate) topics: i64,
    pub(crate) regular: i64,
    pub(crate) literature: i64,
}

pub(crate) fn card_counts(root: &Path) -> Result<Counts> {
    if !db_path(root).exists() {
        return Ok(Counts::default());
    }
    let conn = open_db(root)?;
    let total = conn
        .query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))
        .context("count all Cards")?;
    let topics = conn
        .query_row("SELECT COUNT(*) FROM cards WHERE is_topic = 1", [], |row| {
            row.get(0)
        })
        .context("count Topic Cards")?;
    let literature = conn
        .query_row("SELECT COUNT(*) FROM cards WHERE is_lit = 1", [], |row| {
            row.get(0)
        })
        .context("count Literature Cards")?;
    Ok(Counts {
        total,
        topics,
        regular: total - topics - literature,
        literature,
    })
}

pub(crate) fn open_db(root: &Path) -> Result<Connection> {
    let conn = Connection::open(db_path(root))
        .with_context(|| format!("failed to open {}", db_path(root).display()))?;
    tree_lock::register_sql_functions(&conn)?;
    // The coordinate tables rely on deferred composite foreign keys; enforce them explicitly.
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

/// Open an initialized archive for writing. A missing database is an error.
pub(crate) fn open_existing_db(root: &Path) -> Result<Connection> {
    let path = db_path(root);
    let conn = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("failed to open {}", path.display()))?;
    tree_lock::register_sql_functions(&conn)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

#[derive(Clone, Debug)]
pub(crate) struct Card {
    pub(crate) row_id: i64,
    pub(crate) address: String,
    pub(crate) citation_key: Option<String>,
    pub(crate) is_topic: bool,
    pub(crate) is_lit: bool,
    pub(crate) bibtex: Option<String>,
    pub(crate) text: Arc<str>,
    pub(crate) workspace: Workspace,
    pub(crate) card_type: CardType,
    /// Set only on a Model part: which facet of its model it presents.
    pub(crate) facet: Option<model::Facet>,
    /// Set only on a Model part: how much of a reader's attention it asks for.
    pub(crate) emphasis: Option<model::Emphasis>,
    /// Set only on a Model Card: how fully its model is elaborated.
    pub(crate) level: Option<model::Level>,
    /// Set only on a Hub Card: how wide its subject is.
    pub(crate) hub_level: Option<hub::HubLevel>,
    /// Set only on a Model Card: the mathematical unit it states, if any.
    pub(crate) form: Option<math::MathForm>,
    /// Set only on a Term Card: the exact term it defines, or `None` for a candidate Term list.
    pub(crate) term_name: Option<String>,
}

impl Card {
    /// The Card's level as clients see it: a Model Card's elaboration level
    /// or a Hub Card's hub level.
    pub(crate) fn level_id(&self) -> Option<&'static str> {
        self.level
            .map(model::Level::id)
            .or(self.hub_level.map(hub::HubLevel::id))
    }
}

pub(crate) fn link_lifecycle(conn: &Connection) -> Result<link::LinkLifecycle> {
    Ok(link_lifecycle_from_cards(&load_cards(conn)?)?.with_aliases(coord::aliases(conn)?))
}

pub(crate) fn link_lifecycle_from_cards(cards: &[Card]) -> Result<link::LinkLifecycle> {
    link_lifecycle_with(cards, |card| {
        let parsed = parse_card_text(&card.text)?;
        Ok((parsed.title, parsed.body))
    })
}

pub(crate) fn link_lifecycle_from_parsed(
    cards: &[Card],
    parsed: &BTreeMap<String, ParsedCard>,
) -> Result<link::LinkLifecycle> {
    link_lifecycle_with(cards, |card| {
        let parsed = &parsed[&card.address];
        Ok((parsed.title.clone(), Arc::clone(&parsed.body)))
    })
}

fn link_lifecycle_with(
    cards: &[Card],
    card_text: impl Fn(&Card) -> Result<(String, Arc<str>)>,
) -> Result<link::LinkLifecycle> {
    // A Term use to an existing row that is no valid head is a semantic fault, so the lifecycle
    // carries the same computed head set `term::is_head` answers (S11, #153).
    let heads = crate::term::head_addresses(
        cards
            .iter()
            .map(|card| (card.address.as_str(), card.card_type, card.term_name.as_deref())),
    )?;
    let snapshots = cards
        .iter()
        .map(|card| {
            let (title, body) = card_text(card)?;
            Ok(link::CardSnapshot {
                address: card.address.clone(),
                title,
                body,
                term_head: heads.contains(&card.address),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(link::LinkLifecycle::from_cards(snapshots))
}

pub(crate) fn validate_card_text(
    conn: &Connection,
    _location: &str,
    text: &str,
    old_text: Option<&str>,
) -> Result<ParsedCard> {
    let parsed = parse_card_text(text)?;
    let old = old_text.map(parse_card_text).transpose()?;
    let authored_changed = old
        .as_ref()
        .is_none_or(|before| before.title != parsed.title || before.body != parsed.body);
    if authored_changed && card::body_starts_with_title(&parsed.title, &parsed.body) {
        bail!("duplicate leading title in Card body; keep the title only in its Card heading");
    }
    gate::validate_authored_links(
        conn,
        &parsed.body,
        old.as_ref().map(|card| card.body.as_ref()),
    )?;
    Ok(parsed)
}
pub(crate) fn is_valid_location(location: &str) -> bool {
    is_valid_topic_location(location) || is_valid_regular_location(location)
}

fn is_valid_topic_location(location: &str) -> bool {
    let Some((topic, rest)) = location.split_once('/') else {
        return false;
    };
    rest == "0" && valid_topic_id(topic)
}

pub(crate) fn is_valid_regular_location(location: &str) -> bool {
    let Some((tree, rest)) = location.split_once('/') else {
        return false;
    };
    if !valid_tree_id(tree) {
        return false;
    }
    is_valid_regular_path(rest)
}

pub(crate) fn is_valid_regular_path(path: &str) -> bool {
    let mut segments = path.split('|');
    let Some(first) = segments.next() else {
        return false;
    };
    if !valid_positive_number(first) {
        return false;
    }
    segments.all(|segment| valid_positive_number(segment) || valid_side_label(segment))
}

pub(crate) fn valid_topic_id(value: &str) -> bool {
    value == "0" || valid_positive_number(value)
}

/// A tree id is the Location text before `/`: a Topic number or a Citation key.
fn valid_tree_id(value: &str) -> bool {
    valid_topic_id(value) || is_literature_tree_id(value)
}

pub(crate) fn is_literature_tree_id(value: &str) -> bool {
    literature::validate_citation_key(value).is_ok()
}

/// The tree an address belongs to. A Citation key is its own Literature tree id.
pub(crate) fn tree_id(address: &str) -> &str {
    if let Some(handle) = coord::Handle::parse(address) {
        return handle.tree_key();
    }
    if let Some(coordinate) = coord::Coordinate::parse(address) {
        return coordinate.tree_key;
    }
    address
        .split_once('/')
        .filter(|(tree, rest)| {
            !tree.contains('~')
                || (coord::Handle::parse(tree).is_some_and(|handle| handle.local.is_none())
                    && (*rest == "0"
                        || rest.strip_prefix("0|").is_some_and(|sides| {
                            !sides.is_empty() && sides.split('|').all(crate::valid_side_label)
                        })))
        })
        .map(|(tree, _)| tree)
        .unwrap_or(address)
}

pub(crate) fn tree_root_address(tree: &str) -> String {
    if valid_topic_id(tree) {
        format!("{tree}/0")
    } else {
        tree.to_string()
    }
}

pub(crate) fn is_tree_member(address: &str, tree: &str) -> bool {
    if coord::Handle::parse(tree).is_some_and(|h| h.local.is_none()) {
        return coord::Handle::parse(address).is_some_and(|h| h.tree_key() == tree)
            || coord::Coordinate::parse(address).is_some_and(|c| c.tree_key == tree);
    }
    address == tree_root_address(tree) || address.starts_with(&format!("{tree}/"))
}

pub(crate) fn is_tree_root(card: &Card) -> bool {
    card.is_topic
        || card.is_lit
        // The root Card has a handle. Its /0 spelling addresses the root Coordinate.
        || coord::Handle::parse(&card.address).is_some_and(|h| h.local.is_none())
}

pub(crate) fn ensure_side_parent(card: &Card) -> Result<()> {
    if card.is_topic {
        bail!("side successors cannot start from a Topic Card");
    }
    if card.is_lit {
        bail!("side successors cannot start from a Literature Card");
    }
    Ok(())
}

pub(crate) fn valid_positive_number(value: &str) -> bool {
    if value.is_empty() || !value.chars().all(|ch| ch.is_ascii_digit()) {
        return false;
    }
    if value.len() > 1 && value.starts_with('0') {
        return false;
    }
    value != "0"
}

pub(crate) fn valid_side_label(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|ch| ch.is_ascii_lowercase())
}

fn topic_id(location: &str) -> Result<&str> {
    location
        .split_once('/')
        .map(|(topic, _)| topic)
        .context("invalid location")
}

pub(crate) fn location_exists(conn: &Connection, location: &str) -> Result<bool> {
    Ok(stored_location_exists(conn, location)? || coord::secondary_coordinate_at(conn, location)?.is_some())
}

fn stored_location_exists(conn: &Connection, location: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE location = ?1)",
        [location],
        |row| row.get::<_, i64>(0),
    )? == 1)
}

pub(crate) fn citation_key_exists(conn: &Connection, citation_key: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE citation_key = ?1)",
        [citation_key],
        |row| row.get::<_, i64>(0),
    )? == 1)
}

pub(crate) fn target_exists(conn: &Connection, target: &str) -> Result<bool> {
    if coord::is_handle(target) {
        return Ok(coord::canonical(conn, target)?.is_some());
    }
    if is_valid_location(target) {
        stored_location_exists(conn, target)
    } else if literature::validate_citation_key(target).is_ok() {
        citation_key_exists(conn, target)
    } else {
        Ok(false)
    }
}

pub(crate) fn card_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Card> {
    Ok(Card {
        row_id: row.get(0)?,
        address: row.get(1)?,
        citation_key: row.get(2)?,
        is_topic: row.get::<_, i64>(3)? == 1,
        is_lit: row.get::<_, i64>(4)? == 1,
        bibtex: row.get(5)?,
        text: row.get::<_, String>(6)?.into(),
        workspace: Workspace::from_stored(&row.get::<_, String>(7)?),
        card_type: CardType::from_stored(&row.get::<_, String>(8)?),
        facet: model::Facet::from_stored(row.get::<_, Option<String>>(9)?.as_deref()),
        emphasis: model::Emphasis::from_stored(row.get::<_, Option<String>>(10)?.as_deref()),
        level: model::Level::from_stored(row.get::<_, Option<String>>(11)?.as_deref()),
        hub_level: hub::HubLevel::from_stored(row.get::<_, Option<String>>(12)?.as_deref()),
        form: math::MathForm::from_stored(row.get::<_, Option<String>>(13)?.as_deref()),
        term_name: row.get::<_, Option<String>>(14)?,
    })
}

pub(crate) fn load_card(conn: &Connection, target: &str) -> Result<Card> {
    let found = conn
        .query_row(
            "SELECT row_id, COALESCE(location, citation_key), citation_key,
                    is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form, term_name
             FROM cards WHERE location = ?1 OR citation_key = ?1",
            [target],
            card_from_row,
        )
        .optional()?;
    if let Some(card) = found {
        return Ok(card);
    }
    // A permanent handle whose Card was promoted out of its Connection tree (`~7#4` → `3/6`)
    // still names that Card; a coordinate never does (it is navigation, not identity).
    if coord::is_handle(target)
        && let Some(address) = coord::handle_target(conn, target)?
        && address != target
    {
        return load_card(conn, &address);
    }
    if coord::is_coordinate(target) {
        bail!(
            "`{target}` is a coordinate (a station of a tree), not a Card address; read it with get_card, or act on the Card at its home address"
        );
    }
    if let Some((canonical, coord_id)) = coord::secondary_coordinate_at(conn, target)? {
        bail!("{}", coord::secondary_coordinate_link_hint(target, &canonical, &coord_id));
    }
    bail!("card `{target}` does not exist")
}

#[cfg(test)]
thread_local! {
    /// How many whole-archive Card reads this test thread made, so a test can prove a plan or a
    /// gate reads none (S2, #230).
    pub(crate) static CARD_TEXT_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn annotate_sqlite_read(conn: &Connection, operation: &str, error: rusqlite::Error) -> anyhow::Error {
    let rusqlite::Error::SqliteFailure(code, _) = &error else { return error.into() };
    if code.code != rusqlite::ErrorCode::DiskFull {
        return error.into();
    }

    let database = conn.path().filter(|path| !path.is_empty());
    let temp = conn.pragma_query_value(None, "temp_store_directory", |row| row.get::<_, String>(0))
        .ok().filter(|path| !path.is_empty()).map(PathBuf::from);
    #[cfg(unix)]
    let temp = temp.or_else(|| std::env::var_os("SQLITE_TMPDIR").filter(|path| !path.is_empty()).map(PathBuf::from));
    let temp = temp.unwrap_or_else(std::env::temp_dir);
    let free_space = |path: Option<&Path>| {
        path.and_then(available_disk_bytes).map_or_else(|| "unavailable".into(), |bytes| format!("{bytes} bytes"))
    };
    let diagnostics = format!(
        "{operation}: SQLite extended error code {} (SQLITE_FULL), database path {}, \
         database volume available space {}, temp directory {}, temp volume available space {}",
        code.extended_code,
        database.unwrap_or("(no database file)"),
        free_space(database.and_then(|path| Path::new(path).parent())),
        temp.display(),
        free_space(Some(&temp)),
    );
    anyhow::Error::new(error).context(diagnostics)
}

#[cfg(windows)]
fn available_disk_bytes(directory: &Path) -> Option<u64> {
    use std::{os::windows::ffi::OsStrExt, ptr};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        #[link_name = "GetDiskFreeSpaceExW"]
        fn get_disk_free_space(directory: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }

    let directory = std::path::absolute(directory).ok()?;
    let mut wide: Vec<u16> = directory.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return None;
    }
    if !wide.ends_with(&[u16::from(b'\\')]) {
        wide.push(u16::from(b'\\'));
    }
    wide.push(0);
    let mut available = 0;
    // The directory is NUL-terminated, and Windows permits null pointers for the unused outputs.
    let ok = unsafe { get_disk_free_space(wide.as_ptr(), &mut available, ptr::null_mut(), ptr::null_mut()) };
    (ok != 0).then_some(available)
}

#[cfg(unix)]
fn available_disk_bytes(directory: &Path) -> Option<u64> {
    let directory = std::path::absolute(directory).ok()?;
    let output = std::process::Command::new("df").arg("-Pk").arg(directory).env("LC_ALL", "C").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let table = String::from_utf8_lossy(&output.stdout);
    let row: Vec<_> = table.lines().nth(1)?.split_whitespace().collect();
    // In POSIX format the three numeric columns before capacity are total, used, and available.
    let columns = row.windows(4).find(|columns| columns[3].ends_with('%')
        && columns[..3].iter().all(|value| value.parse::<i64>().is_ok()))?;
    (columns[2].parse::<i64>().ok()?.max(0) as u64).checked_mul(1024)
}

#[cfg(not(any(windows, unix)))]
fn available_disk_bytes(_directory: &Path) -> Option<u64> {
    None
}

pub(crate) fn load_cards(conn: &Connection) -> Result<Vec<Card>> {
    #[cfg(test)]
    CARD_TEXT_READS.with(|count| count.set(count.get() + 1));
    let annotate = |error| annotate_sqlite_read(conn, "load_cards", error);
    let mut stmt = conn.prepare(
        "SELECT row_id, COALESCE(location, citation_key), citation_key,
                is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form, term_name
         FROM cards ORDER BY COALESCE(location, citation_key)",
    ).map_err(&annotate)?;
    let rows = stmt.query_map([], card_from_row).map_err(&annotate)?;
    rows.collect::<rusqlite::Result<_>>().map_err(annotate)
}

/// Every Card's address (a Location, or a Citation key for a Literature Card), without reading any
/// text: what the Location planners need (S2, #230).
pub(crate) fn addresses(conn: &Connection) -> Result<BTreeSet<String>> {
    // Both columns are UNIQUE, so each half reads its own index and no Card text is touched.
    let annotate = |error| annotate_sqlite_read(conn, "addresses", error);
    let mut stmt = conn.prepare_cached(
        "SELECT location FROM cards WHERE location IS NOT NULL
         UNION ALL SELECT citation_key FROM cards WHERE citation_key IS NOT NULL",
    ).map_err(&annotate)?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0)).map_err(&annotate)?;
    rows.collect::<rusqlite::Result<_>>().map_err(annotate)
}

pub(crate) fn last_segment(location: &str) -> &str {
    location
        .rsplit_once('|')
        .map(|(_, segment)| segment)
        .or_else(|| location.rsplit_once('/').map(|(_, segment)| segment))
        .unwrap_or(location)
}

pub(crate) fn replace_last_segment(location: &str, replacement: &str) -> String {
    if let Some((prefix, _)) = location.rsplit_once('|') {
        format!("{prefix}|{replacement}")
    } else if let Some((topic, _)) = location.rsplit_once('/') {
        format!("{topic}/{replacement}")
    } else {
        replacement.to_string()
    }
}

pub(crate) fn direct_successor(location: &str) -> Result<String> {
    if is_valid_topic_location(location) {
        let topic = topic_id(location)?;
        return Ok(format!("{topic}/1"));
    }
    if is_literature_tree_id(location) {
        return Ok(format!("{location}/1"));
    }
    if !is_valid_regular_location(location) {
        bail!("invalid regular card location `{location}`");
    }
    let last = last_segment(location);
    if valid_positive_number(last) {
        let next = last.parse::<u64>()? + 1;
        Ok(replace_last_segment(location, &next.to_string()))
    } else {
        Ok(format!("{location}|1"))
    }
}

pub(crate) fn parent_location(location: &str) -> Option<String> {
    if is_valid_topic_location(location) {
        return None;
    }
    if !is_valid_regular_location(location) {
        return None;
    }
    let last = last_segment(location);
    if valid_side_label(last) {
        return location
            .rsplit_once('|')
            .map(|(prefix, _)| prefix.to_string());
    }
    let number = last.parse::<u64>().ok()?;
    if number > 1 {
        return Some(replace_last_segment(location, &(number - 1).to_string()));
    }
    if let Some((prefix, _)) = location.rsplit_once('|') {
        Some(prefix.to_string())
    } else {
        Some(tree_root_address(tree_id(location)))
    }
}

pub(crate) fn immediate_side_label(location: &str, parent: &str) -> Option<String> {
    let prefix = format!("{parent}|");
    let rest = location.strip_prefix(&prefix)?;
    let label = rest.split('|').next()?;
    valid_side_label(label).then_some(label.to_string())
}

pub(crate) fn side_label_to_number(label: &str) -> u64 {
    label
        .bytes()
        .fold(0_u64, |acc, byte| acc * 26 + (byte - b'a' + 1) as u64)
}

pub(crate) fn number_to_side_label(mut value: u64) -> String {
    let mut chars = Vec::new();
    while value > 0 {
        value -= 1;
        chars.push((b'a' + (value % 26) as u8) as char);
        value /= 26;
    }
    chars.iter().rev().collect()
}

pub(crate) fn next_side_successor(
    conn: &Connection,
    parent: &str,
    excluding: &BTreeSet<String>,
) -> Result<String> {
    let mut max_label = 0;
    let mut occupied = coord::occupied_paths_in_tree(conn, tree_id(parent))?;
    if occupied.is_empty() {
        occupied = addresses(conn)?;
    }
    for address in occupied {
        if excluding.contains(&address) {
            continue;
        }
        if let Some(label) = immediate_side_label(&address, parent) {
            max_label = max_label.max(side_label_to_number(&label));
        }
    }
    Ok(format!("{parent}|{}", number_to_side_label(max_label + 1)))
}

fn descendant_locations(conn: &Connection, root: &str) -> Result<BTreeSet<String>> {
    let locations = addresses(conn)?;
    if !coord::is_handle(root)
        && let Some(tree) = coord::tree_by_public_key(conn, tree_id(root))?
    {
        let shape = coord::load_tree_shape(conn, &tree)?;
        if let Some(id) = shape.by_coord.get(root) {
            return Ok(shape.subtree(id).into_iter().filter_map(|id| {
                let path = &shape.coord[&id];
                locations.contains(path).then(|| path.clone())
            }).collect());
        }
    }
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for location in &locations {
        if let Some(parent) = parent_location(location)
            && locations.contains(&parent)
        {
            children.entry(parent).or_default().push(location.clone());
        }
    }
    let mut result = BTreeSet::new();
    let mut queue = VecDeque::from([root.to_string()]);
    while let Some(location) = queue.pop_front() {
        if !result.insert(location.clone()) {
            continue;
        }
        if let Some(children) = children.get(&location) {
            for child in children {
                queue.push_back(child.clone());
            }
        }
    }
    Ok(result)
}

pub(crate) fn next_topic_location(conn: &Connection) -> Result<String> {
    Ok(format!("{}/0", next_topic_id(conn)?))
}

/// The Topic number the next new Topic will take. Deleted Topic numbers are
/// never reused, so this can exceed the largest existing Topic number.
pub(crate) fn next_topic_id(conn: &Connection) -> Result<u64> {
    let stored = conn
        .query_row(
            "SELECT value FROM metadata WHERE key = 'next_topic_id'",
            [],
            |row| {
                Ok(row
                    .get_ref(0)?
                    .as_str()
                    .ok()
                    .and_then(|text| text.parse::<u64>().ok()))
            },
        )
        .optional()?;
    match stored {
        Some(Some(next)) => return Ok(next),
        Some(None) => bail!("corrupt next_topic_id metadata: expected an unsigned integer"),
        None => {}
    }
    let topic_cards: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE is_topic = 1 AND is_lit = 0)",
        [],
        |row| row.get(0),
    )?;
    if topic_cards || coord::has_topic_allocation_evidence(conn)? {
        bail!("missing next_topic_id metadata in an archive with Topic allocation evidence");
    }
    Ok(0)
}

fn bump_next_topic_id(conn: &Connection, topic_location: &str) -> Result<()> {
    let next = topic_id(topic_location)?
        .parse::<u64>()?
        .checked_add(1)
        .context("next_topic_id exceeds the Topic allocation range")?;
    conn.execute(
        "INSERT INTO metadata(key, value) VALUES('next_topic_id', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [next.to_string()],
    )?;
    Ok(())
}

#[cfg(test)]
mod startup_and_topic_tests {
    use super::*;

    #[test]
    fn concurrent_log_writers_keep_every_record_whole() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let payload = "x".repeat(16 * 1024);
        let barrier = std::sync::Barrier::new(8);
        thread::scope(|scope| {
            for writer in 0..8 {
                let (barrier, payload) = (&barrier, &payload);
                scope.spawn(move || {
                    barrier.wait();
                    for record in 0..32 {
                        log_event(root, &format!("{writer}:{record} {payload}")).unwrap();
                    }
                });
            }
        });
        let log = fs::read_to_string(log_path(root)).unwrap();
        assert!(log.ends_with('\n'));
        let mut seen = BTreeSet::new();
        for line in log.lines() {
            let (timestamp, rest) = line.split_once(' ').unwrap();
            assert!(timestamp.parse::<u64>().is_ok());
            let (id, body) = rest.split_once(' ').unwrap();
            assert_eq!(body, payload);
            assert!(seen.insert(id), "duplicate log record {id}");
        }
        assert_eq!(seen.len(), 8 * 32);
        for writer in 0..8 {
            for record in 0..32 {
                assert!(seen.contains(format!("{writer}:{record}").as_str()));
            }
        }
    }

    #[test]
    fn cards_rebuild_preserves_references_and_restores_foreign_keys_after_rollback() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let conn = open_db(temp.path())?;
        conn.execute_batch(
            "CREATE TABLE cards (row_id INTEGER PRIMARY KEY);
             CREATE TABLE card_identity (card_row INTEGER REFERENCES cards(row_id) ON DELETE CASCADE);
             INSERT INTO cards VALUES (1);
             INSERT INTO card_identity VALUES (1);",
        )?;
        rebuild_cards(&conn, |conn| {
            conn.execute_batch(
                "CREATE TABLE cards_rebuilt (row_id INTEGER PRIMARY KEY);
                 INSERT INTO cards_rebuilt SELECT row_id FROM cards;
                 DROP TABLE cards;
                 ALTER TABLE cards_rebuilt RENAME TO cards;",
            )?;
            Ok(())
        })?;
        assert!(conn.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, bool>(0))?);
        let error = rebuild_cards(&conn, |conn| {
            conn.execute("DELETE FROM cards WHERE row_id = 1", [])?;
            Ok(())
        })
        .expect_err("a rebuild cannot leave a dangling reference");
        assert!(error.to_string().contains("foreign-key violation in card_identity"));
        assert!(conn.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, bool>(0))?);
        assert_eq!(conn.query_row(
            "SELECT COUNT(*) FROM cards JOIN card_identity ON card_row = row_id", [],
            |row| row.get::<_, i64>(0),
        )?, 1);
        Ok(())
    }

    #[test]
    fn startup_owns_the_edit_lock_before_opening_the_database() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let held = acquire_edit_lock(root, "another writer").unwrap();
        let error = initialize_database(root).expect_err("startup must refuse another writer");
        assert_eq!(error.downcast_ref::<EditBusy>().unwrap().operation, "startup");
        assert!(!db_path(root).exists());
        drop(held);

        initialize_database(root).unwrap();
        let held = acquire_edit_lock(root, "another writer").unwrap();
        ensure_markdown_cards(root).unwrap();
        drop(held);
        let mut conn = open_db(root).unwrap();
        assert!(markdown_cards_ready(&conn).unwrap());
        assert!(link_index::charts_ready(&conn));
        assert!(tree_lock::stored_generation(&conn).unwrap().is_some());
        assert!(coord::installed(&conn));
        assert_eq!(
            conn.query_row("SELECT value FROM metadata WHERE key = 'next_topic_id'", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap(),
            "0"
        );
        let text = compose_card_text("Topic", "Body.", "");
        create_topic(&mut conn, Workspace::Human, &text).unwrap();
        conn.execute("UPDATE cards SET card_title = NULL", []).unwrap();
        drop(conn);

        initialize_database(root).unwrap();
        let conn = open_db(root).unwrap();
        let title: String = conn
            .query_row("SELECT card_title FROM cards", [], |row| row.get(0))
            .unwrap();
        assert_eq!(title, "Topic");
        assert_eq!(next_topic_id(&conn).unwrap(), 1);
    }

    #[test]
    fn startup_adds_verified_quotes_to_an_existing_archive_once() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        initialize_database(root).unwrap();
        let mut conn = open_db(root).unwrap();
        create_topic(&mut conn, Workspace::Human, "# Topic\n\nBody.").unwrap();
        conn.execute("ALTER TABLE cards DROP COLUMN verified_quotes", []).unwrap();
        drop(conn);

        for _ in 0..2 {
            initialize_database(root).unwrap();
            let conn = open_db(root).unwrap();
            let card = load_card(&conn, "0/0").unwrap();
            assert!(card.text.contains("Body."));
            assert!(read_verified_quotes(&conn, card.row_id).unwrap().is_none());
        }
    }

    #[test]
    fn startup_installs_partial_read_indexes_without_advancing_revision() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let indexes = ["cards_term_metadata", "cards_cited_location", "links_term_target_source"];
        initialize_database(root).unwrap();
        crate::ops::create_topic(root, crate::Access::Owner, Workspace::Human, "# Legacy\n\nBody.").unwrap();
        let conn = open_db(root).unwrap();
        for name in indexes {
            let ddl: String = conn.query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = ?1",
                [name], |row| row.get(0),
            ).unwrap();
            assert!(ddl.contains("WHERE"), "{ddl}");
            conn.execute(&format!("DROP INDEX {name}"), []).unwrap();
        }
        let before = link_index::revision(&conn).unwrap();
        drop(conn);
        for _ in 0..2 {
            initialize_database(root).unwrap();
            let conn = open_db(root).unwrap();
            assert_eq!(link_index::revision(&conn).unwrap(), before);
            for name in indexes {
                assert!(conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                    [name], |row| row.get::<_, bool>(0),
                ).unwrap());
            }
        }
    }

    #[test]
    fn a_legacy_archive_without_topic_evidence_can_allocate_zero() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        initialize_database(root).unwrap();
        let conn = open_db(root).unwrap();
        conn.execute("DELETE FROM metadata WHERE key = 'next_topic_id'", []).unwrap();
        drop(conn);
        initialize_database(root).unwrap();
        let mut conn = open_db(root).unwrap();
        assert_eq!(next_topic_id(&conn).unwrap(), 0);
        assert!(!conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM metadata WHERE key = 'next_topic_id')",
                [],
                |row| row.get::<_, bool>(0),
            )
            .unwrap());
        let text = compose_card_text("First Topic", "Body.", "");
        let (location, _) = create_topic(&mut conn, Workspace::Human, &text).unwrap();
        assert_eq!(location, "0/0");
        assert_eq!(next_topic_id(&conn).unwrap(), 1);
    }

    #[test]
    fn missing_topic_allocator_refuses_card_or_tree_evidence() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE cards(is_topic INTEGER, is_lit INTEGER);
             INSERT INTO cards VALUES(1, 0);",
        )
        .unwrap();
        let error = next_topic_id(&conn).unwrap_err();
        assert!(error.to_string().contains("missing next_topic_id"), "{error:#}");

        conn.execute_batch(
            "DELETE FROM cards;
             CREATE TABLE trees(role TEXT);
             INSERT INTO trees VALUES('topic');",
        )
        .unwrap();
        let error = next_topic_id(&conn).unwrap_err();
        assert!(error.to_string().contains("missing next_topic_id"), "{error:#}");
    }

    #[test]
    fn missing_topic_allocator_refuses_retired_topic_evidence() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        initialize_database(root).unwrap();
        let mut conn = open_db(root).unwrap();
        let text = compose_card_text("Topic", "Body.", "");
        let (location, _) = create_topic(&mut conn, Workspace::Human, &text).unwrap();
        let plan = delete_plan(&conn, &location).unwrap();
        apply_delete_plan(&mut conn, plan).unwrap();
        conn.execute("DELETE FROM metadata WHERE key = 'next_topic_id'", []).unwrap();
        assert_eq!(card_counts(root).unwrap().total, 0);
        assert!(!conn
            .query_row("SELECT EXISTS(SELECT 1 FROM trees)", [], |row| row.get::<_, bool>(0))
            .unwrap());
        let error = next_topic_id(&conn).unwrap_err();
        assert!(error.to_string().contains("missing next_topic_id"), "{error:#}");
    }

    #[test]
    fn missing_topic_allocator_refuses_a_retired_root_without_a_coordinate_tombstone() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE cards(is_topic INTEGER, is_lit INTEGER);
             CREATE TABLE card_identity(card_id TEXT, status TEXT, last_address TEXT);
             CREATE TABLE retired_coordinates(card_id TEXT);
             INSERT INTO card_identity VALUES('connection', 'retired', '~3/0');",
        )
        .unwrap();
        assert_eq!(next_topic_id(&conn).unwrap(), 0);

        conn.execute("INSERT INTO card_identity VALUES('topic', 'retired', '4/0')", [])
            .unwrap();
        let error = next_topic_id(&conn).unwrap_err();
        assert!(error.to_string().contains("missing next_topic_id"), "{error:#}");
    }

    #[test]
    fn a_corrupt_topic_allocator_refuses_even_an_empty_archive() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL);")
            .unwrap();
        for value in ["abc", "-1", "18446744073709551616"] {
            conn.execute(
                "INSERT OR REPLACE INTO metadata VALUES('next_topic_id', ?1)",
                [value],
            )
            .unwrap();
            let error = next_topic_id(&conn).unwrap_err();
            assert!(error.to_string().contains("corrupt next_topic_id"), "{error:#}");
        }
        conn.execute(
            "UPDATE metadata SET value = CAST(X'FF' AS TEXT) WHERE key = 'next_topic_id'",
            [],
        )
        .unwrap();
        let error = next_topic_id(&conn).unwrap_err();
        assert!(error.to_string().contains("corrupt next_topic_id"), "{error:#}");
    }
}

pub(crate) fn citation_key_exists_case_insensitive(conn: &Connection, citation_key: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE citation_key = ?1 COLLATE NOCASE)",
        [citation_key],
        |row| row.get::<_, i64>(0),
    )? == 1)
}

pub(crate) fn citation_key_conflicts(
    conn: &Connection,
    citation_key: &str,
    excluding_row_id: i64,
) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM cards
            WHERE citation_key = ?1 COLLATE NOCASE AND row_id != ?2
        )",
        params![citation_key, excluding_row_id],
        |row| row.get::<_, i64>(0),
    )? == 1)
}

pub(crate) fn insert_literature_card(
    conn: &mut Connection,
    citation_key: &str,
    workspace: Workspace,
    bibtex: &str,
    text: &str,
) -> Result<gate::Accepted> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let accepted = insert_literature_card_tx(&tx, citation_key, workspace, bibtex, text)?;
    link_index::source_changed(&tx, citation_key)?;
    tx.commit()?;
    Ok(accepted)
}

pub(crate) fn insert_literature_card_tx(
    conn: &Connection,
    citation_key: &str,
    workspace: Workspace,
    bibtex: &str,
    text: &str,
) -> Result<gate::Accepted> {
    insert_literature_card_tx_cached(conn, citation_key, workspace, bibtex, text, None)
}

pub(crate) fn insert_literature_card_tx_cached(
    conn: &Connection,
    citation_key: &str,
    workspace: Workspace,
    bibtex: &str,
    text: &str,
    cache: Option<&mut BTreeMap<String, crate::artifact::ArtifactStatus>>,
) -> Result<gate::Accepted> {
    literature::validate_citation_key(citation_key)?;
    if citation_key_exists_case_insensitive(conn, citation_key)? {
        bail!("Literature Card `{citation_key}` already exists");
    }
    tree_lock::ensure_unlocked(conn, tree_lock::Change::CreateAt(citation_key))?;
    let parsed = parse_card_text(text)?;
    let composed = compose_card_text(&parsed.title, &parsed.body, &parsed.reverse);
    refuse_new_card_title_artifacts(None, &parsed.title, &composed)?;
    if bibtex.contains('!') {
        let metadata = literature::parse_metadata(bibtex)?;
        crate::artifact::refuse_new_title_artifact_images(None, &metadata.title)?;
    }
    require_artifacts_tx(conn, None, &composed, cache)?;
    let accepted = gate::check_proposed(
        conn,
        &gate::Candidate::create(
            citation_key,
            gate::Kind::Literature,
            workspace,
            text,
            CardType::Idea,
            None,
        ),
    )?;
    let restatement = i64::from(entry::is_restatement_entry(&parsed.body));
    conn.execute(
        "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, card_title, is_restatement)
         VALUES(NULL, ?1, 0, 1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            citation_key,
            bibtex,
            composed,
            workspace.id(),
            CardType::Idea.id(),
            parsed.title,
            restatement
        ],
    )?;
    coord::register_root_card_tx(
        conn, conn.last_insert_rowid(), coord::TreeRole::Literature, citation_key,
        None, workspace, &parsed.title, None, None, None,
    )?;
    Ok(accepted)
}

/// The first line of an edit lock file whose holder also keeps the file's OS lock.
const EDIT_LOCK_MARKER: &str = "zt edit lock";

/// A wait longer than this is worth one diagnostic line; the poll loop itself stays silent.
const EDIT_WAIT_LOG_AFTER: Duration = Duration::from_secs(5);

/// A hold longer than this is worth one line that attributes the write to its queue wait and
/// its lock-held duration, so a slow apply can be told apart from a slow wait (R317).
const EDIT_HOLD_LOG_AFTER: Duration = Duration::from_secs(5);

/// What the diagnostic line can observe of the process that keeps the edit lock: the marker and
/// pid of a zt holder, the marker of an older zt that kept no OS lock, or only the marker line.
fn observed_holder(text: &str) -> String {
    if !text.starts_with(EDIT_LOCK_MARKER) {
        return "legacy-marker".to_string();
    }
    match text.lines().find_map(|line| line.trim().strip_prefix("pid ")) {
        Some(pid) if !pid.is_empty() => format!("pid:{pid}"),
        _ => "marker-only".to_string(),
    }
}

/// Why an edit-lock attempt found the lock held: contention that is worth waiting for, as
/// distinct from every other failure (R314).
#[derive(Debug)]
enum EditConflict {
    /// The lock file of another holder is there; `holder` is what could be observed of it.
    Held { holder: String },
    /// The operating system's contention error while opening, reading or removing the lock
    /// file: Windows `ERROR_SHARING_VIOLATION` (os error 32) or the byte-range
    /// `ERROR_LOCK_VIOLATION` (os error 33) that a live holder's `LockFileEx` produces. The
    /// holder that could still be observed is kept, so the line names both facts.
    Sharing {
        code: i32,
        step: &'static str,
        holder: String,
    },
}

impl EditConflict {
    fn holder(&self) -> String {
        match self {
            EditConflict::Held { holder } => holder.clone(),
            EditConflict::Sharing { code, step, holder } => {
                format!("{holder}({step} refused with os error {code})")
            }
        }
    }
}

/// The operating system's contention codes. Only Windows defines them as sharing/lock
/// violations; elsewhere the same numbers mean unrelated errors, so they are never contention.
fn contention_code(error: &io::Error) -> Option<i32> {
    if !cfg!(windows) {
        return None;
    }
    match error.raw_os_error() {
        Some(code @ (32 | 33)) => Some(code),
        _ => None,
    }
}

/// A refused or failed edit-lock attempt. Contention is retryable within the patience; every
/// other error is a fault that is reported instead of being mistaken for a busy lock (R314).
enum EditLockError {
    Busy(EditConflict, Duration),
    Fault(anyhow::Error),
}

#[derive(Debug)]
pub(crate) struct EditBusy {
    operation: &'static str,
    holder: String,
    waited: Duration,
    patience: Option<Duration>,
}

impl std::fmt::Display for EditBusy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "edit in progress: {} is held by {}",
            self.operation, self.holder
        )?;
        if !self.waited.is_zero() {
            write!(f, " after {} ms of waiting", self.waited.as_millis())?;
        }
        if let Some(patience) = self.patience {
            write!(f, " (patience {} s)", patience.as_secs())?;
        }
        Ok(())
    }
}
impl std::error::Error for EditBusy {}

/// The edit lock: `zt.edit.lock`, created new by its holder and removed when the holder is done.
/// The holder also keeps the file's OS lock, which the system releases however the holder ends,
/// so the file of a holder that was killed is found stale and taken over. A lock file without
/// the marker comes from an older zt, which keeps no OS lock; it counts as held. The short-lived
/// `zt.edit.guard` lock orders taking over and removing, so no two processes hold the edit lock.
pub(crate) struct EditLock {
    root: PathBuf,
    file: Option<fs::File>,
    /// The operation the lock was taken for, so a slow hold names what it slowed down.
    operation: &'static str,
    /// How long the acquisition waited for another holder before it got the lock.
    queue_wait: Duration,
    acquired: Instant,
}

impl Drop for EditLock {
    fn drop(&mut self) {
        // Remove the file before its OS lock is released, under the guard, so no process can
        // find it free and take it over in between.
        let guard = open_guard_file(&edit_guard_path(&self.root)).and_then(|guard| {
            guard.lock()?;
            Ok(guard)
        });
        if guard.is_ok() {
            fs::remove_file(edit_lock_path(&self.root)).ok();
        }
        drop(self.file.take());
        drop(guard);
        let held = self.acquired.elapsed();
        // One line per slow wait or slow hold (R316/R317): the fast path stays silent, and the
        // line records both durations so a slow apply is attributable to waiting or to writing.
        let line = if self.queue_wait > EDIT_WAIT_LOG_AFTER {
            Some(format!(
                "edit wait done: op={} waiter_pid={} outcome=acquired queue_wait_ms={} held_ms={}",
                self.operation,
                std::process::id(),
                self.queue_wait.as_millis(),
                held.as_millis()
            ))
        } else if held > EDIT_HOLD_LOG_AFTER {
            Some(format!(
                "edit lock held: op={} waiter_pid={} queue_wait_ms={} held_ms={}",
                self.operation,
                std::process::id(),
                self.queue_wait.as_millis(),
                held.as_millis()
            ))
        } else {
            None
        };
        if let Some(line) = line {
            let _ = log_event(&self.root, &line);
        }
    }
}

fn open_guard_file(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
}

/// Write the marker only on a newly created edit lock file, with the guard held.
fn mark_new_edit_lock(path: &Path, mut file: fs::File) -> Result<fs::File> {
    if let Err(error) = writeln!(file, "{EDIT_LOCK_MARKER}\npid {}", std::process::id()) {
        drop(file);
        let error = anyhow::Error::new(error)
            .context(format!("failed to write the edit lock marker to {}", path.display()));
        return match fs::remove_file(path) {
            Ok(()) => Err(error),
            Err(cleanup) if cleanup.kind() == io::ErrorKind::NotFound => Err(error),
            Err(cleanup) => Err(error.context(format!(
                "failed to remove the incomplete edit lock {}: {cleanup}",
                path.display()
            ))),
        };
    }
    Ok(file)
}

/// Takes the edit lock at once, or reports why it could not: contention, which another client
/// may wait out, or a fault, which waiting cannot fix. The guard covers stale-file takeover and
/// `EditLock` holds it across removal.
fn try_acquire_edit_lock(
    root: &Path,
    operation: &'static str,
) -> std::result::Result<EditLock, EditLockError> {
    let path = edit_lock_path(root);
    let guard_path = edit_guard_path(root);
    let guard_holder = "zt.edit.guard";
    let guard = open_guard_file(&guard_path)
        .map_err(|err| classify_lock_step(err, "open", &guard_path, guard_holder))?;
    match guard.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            return Err(EditLockError::Busy(
                EditConflict::Held {
                    holder: guard_holder.to_string(),
                },
                Duration::ZERO,
            ));
        }
        Err(fs::TryLockError::Error(err)) => {
            return Err(classify_lock_step(err, "lock", &guard_path, guard_holder));
        }
    }
    // A second try follows only after a stale lock file was removed.
    for attempt in 0..2 {
        let opened = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path);
        match opened {
            Ok(file) => {
                let file = mark_new_edit_lock(&path, file).map_err(EditLockError::Fault)?;
                file.lock()
                    .with_context(|| format!("failed to lock {}", path.display()))
                    .map_err(EditLockError::Fault)?;
                return Ok(EditLock {
                    root: root.to_path_buf(),
                    file: Some(file),
                    operation,
                    queue_wait: Duration::ZERO,
                    acquired: Instant::now(),
                });
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                match remove_stale_edit_lock(&path) {
                    Ok(StaleLock::Removed) if attempt == 0 => continue,
                    Ok(StaleLock::Removed) => {
                        return Err(EditLockError::Fault(anyhow::anyhow!(
                            "the edit lock file {} could not be taken over",
                            path.display()
                        )));
                    }
                    Ok(StaleLock::Held(conflict)) => return Err(EditLockError::Busy(conflict, Duration::ZERO)),
                    Err(EditLockError::Busy(conflict, waited)) => {
                        return Err(EditLockError::Busy(conflict, waited));
                    }
                    Err(EditLockError::Fault(error)) => return Err(EditLockError::Fault(error)),
                }
            }
            Err(err) => {
                return match contention_code(&err) {
                    Some(code) => Err(EditLockError::Busy(
                        EditConflict::Sharing {
                            code,
                            step: "create",
                            holder: "unobserved".to_string(),
                        },
                        Duration::ZERO,
                    )),
                    None => Err(EditLockError::Fault(
                        anyhow::Error::new(err).context(format!("failed to create {}", path.display())),
                    )),
                };
            }
        }
    }
    Err(EditLockError::Fault(anyhow::anyhow!(
        "the edit lock file {} could not be taken over",
        path.display()
    )))
}

/// Whether a held lock file was removed, or what keeps it: the caller holds the guard.
enum StaleLock {
    Removed,
    Held(EditConflict),
}

/// Removes the lock file of a holder that ended without removing it: the file has the marker
/// and nobody keeps its OS lock. A file that cannot be read, opened or removed for any reason
/// other than contention is a fault, not a busy lock (R314).
fn remove_stale_edit_lock(path: &Path) -> std::result::Result<StaleLock, EditLockError> {
    let mut file = match fs::OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(StaleLock::Removed),
        Err(err) => return Err(classify_lock_step(err, "open", path, "unobserved")),
    };
    // Read before taking the file's lock: a live holder's byte-range lock makes its own marker
    // unreadable, which is itself the observation that the holder is alive.
    let mut text = String::new();
    match io::Read::read_to_string(&mut file, &mut text) {
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::InvalidData => {
            return Err(EditLockError::Fault(anyhow::anyhow!(
                "malformed edit lock file {}: it is not UTF-8 text, so it cannot be classified as a live or a stale holder; remove it by hand if no edit is open",
                path.display()
            )));
        }
        Err(err) => return Err(classify_lock_step(err, "read", path, "unreadable")),
    }
    let holder = observed_holder(&text);
    match file.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            return Ok(StaleLock::Held(EditConflict::Held { holder }));
        }
        Err(fs::TryLockError::Error(err)) => {
            return Err(classify_lock_step(err, "lock", path, &holder));
        }
    }
    if !text.starts_with(EDIT_LOCK_MARKER) {
        return Ok(StaleLock::Held(EditConflict::Held { holder }));
    }
    // The guard serializes stale cleanup; release this handle before Windows deletion.
    drop(file);
    match fs::remove_file(path) {
        Ok(()) => Ok(StaleLock::Removed),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(StaleLock::Removed),
        Err(err) => Err(classify_lock_step(err, "remove", path, &holder)),
    }
}

/// Times out of a wait for another client's short write instead of refusing at once. A Session
/// holds the lock while its editor is open, so after `patience` the refusal stands. A fault is
/// reported at once: waiting cannot repair it.
pub(crate) fn acquire_edit_lock_within(
    root: &Path,
    patience: Duration,
    operation: &'static str,
) -> Result<EditLock> {
    let start = Instant::now();
    let deadline = start
        .checked_add(patience)
        .context("edit lock patience is too large")?;
    let mut pause = Duration::from_millis(20);
    let mut logged = false;
    let mut last_holder = String::new();
    let holder = loop {
        match try_acquire_edit_lock(root, operation) {
            Ok(mut lock) => {
                let waited = start.elapsed();
                lock.queue_wait = waited;
                lock.acquired = Instant::now();
                // The last poll of a wait can succeed more than five seconds after the previous
                // refusal, so the crossing is also reported when the lock arrives: one wait
                // event, never one per poll, and never a wait that waited silently.
                if !logged && waited > EDIT_WAIT_LOG_AFTER {
                    let held_by = if last_holder.is_empty() { "unknown" } else { last_holder.as_str() };
                    let _ = log_event(
                        root,
                        &format!(
                            "edit wait: op={operation} waiter_pid={} elapsed_ms={} patience_s={} holder={held_by}",
                            std::process::id(),
                            waited.as_millis(),
                            patience.as_secs()
                        ),
                    );
                }
                return Ok(lock);
            }
            Err(EditLockError::Fault(error)) => return Err(error),
            Err(EditLockError::Busy(conflict, _)) => {
                let waited = start.elapsed();
                let holder = conflict.holder();
                if Instant::now() >= deadline {
                    break holder;
                }
                if !logged && waited > EDIT_WAIT_LOG_AFTER {
                    // One wait event after five seconds, never one line per poll.
                    let _ = log_event(
                        root,
                        &format!(
                            "edit wait: op={operation} waiter_pid={} elapsed_ms={} patience_s={} holder={holder}",
                            std::process::id(),
                            waited.as_millis(),
                            patience.as_secs()
                        ),
                    );
                    logged = true;
                }
                let delay = pause;
                last_holder = holder;
                pause = (pause * 2).min(Duration::from_millis(400));
                if !wait_to_retry_edit_lock(deadline, delay) {
                    break last_holder;
                }
            }
        }
    };
    let waited = start.elapsed();
    let _ = log_event(
        root,
        &format!(
            "edit wait done: op={operation} waiter_pid={} outcome=timeout waited_ms={} patience_s={} holder={holder}",
            std::process::id(),
            waited.as_millis(),
            patience.as_secs()
        ),
    );
    Err(EditBusy {
        operation,
        holder,
        waited,
        patience: Some(patience),
    }
    .into())
}

fn wait_to_retry_edit_lock(deadline: Instant, pause: Duration) -> bool {
    // Logging and the scheduler can consume the remaining patience. Check both before sleeping
    // and after waking so neither can start a late retry.
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return false;
    }
    thread::sleep(pause.min(remaining));
    Instant::now() < deadline
}

/// Turns a lock-file IO error into contention or a fault that names the file and the step.
fn classify_lock_step(
    err: io::Error,
    step: &'static str,
    path: &Path,
    holder: &str,
) -> EditLockError {
    match contention_code(&err) {
        Some(code) => EditLockError::Busy(
            EditConflict::Sharing {
                code,
                step,
                holder: holder.to_string(),
            },
            Duration::ZERO,
        ),
        None => EditLockError::Fault(
            anyhow::Error::new(err).context(format!("failed to {step} {}", path.display())),
        ),
    }
}

/// Takes the edit lock for a shell command or a Session edit, refusing at once when it is held.
pub(crate) fn acquire_edit_lock(root: &Path, operation: &'static str) -> Result<EditLock> {
    match try_acquire_edit_lock(root, operation) {
        Ok(lock) => Ok(lock),
        Err(EditLockError::Fault(error)) => Err(error),
        Err(EditLockError::Busy(conflict, waited)) => Err(EditBusy {
            operation,
            holder: conflict.holder(),
            waited,
            patience: None,
        }
        .into()),
    }
}

#[cfg(test)]
mod edit_lock_tests {
    use super::*;

    #[test]
    fn a_failed_marker_write_removes_the_incomplete_lock() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let guard = open_guard_file(&edit_guard_path(root)).unwrap();
        guard.lock().unwrap();
        let path = edit_lock_path(root);
        fs::write(&path, b"zt edit").unwrap();
        let read_only = fs::File::open(&path).unwrap();
        let error = mark_new_edit_lock(&path, read_only).unwrap_err();
        assert!(error.to_string().contains("failed to write the edit lock marker"));
        assert!(!path.exists());
        drop(guard);
        drop(acquire_edit_lock(root, "next writer").unwrap());
    }

    #[test]
    fn guard_contention_ends_at_the_deadline_and_preserves_the_holder() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let held = acquire_edit_lock(root, "holder").unwrap();
        let guard = open_guard_file(&edit_guard_path(root)).unwrap();
        guard.lock().unwrap();
        let waiter_root = root.to_path_buf();
        let patience = Duration::from_millis(30);
        let (tx, rx) = std::sync::mpsc::channel();
        let waiter = thread::spawn(move || {
            tx.send(acquire_edit_lock_within(&waiter_root, patience, "waiter").map(drop))
                .unwrap();
        });
        let result = rx.recv_timeout(Duration::from_secs(2));
        drop(guard);
        waiter.join().unwrap();
        let error = result.expect("the waiter must finish with the guard still held").unwrap_err();
        let busy = error.downcast_ref::<EditBusy>().unwrap();
        assert_eq!(busy.holder, "zt.edit.guard");
        assert_eq!(busy.patience, Some(patience));
        assert!(busy.waited >= patience);

        assert!(edit_lock_path(root).exists());
        let error = acquire_edit_lock(root, "another waiter").err().unwrap();
        assert!(error.is::<EditBusy>());
        drop(held);
        assert!(acquire_edit_lock_within(root, Duration::ZERO, "next writer").is_ok());
    }

    #[test]
    fn expiry_during_backoff_prevents_a_retry() {
        let deadline = Instant::now() + Duration::from_millis(5);
        assert!(!wait_to_retry_edit_lock(deadline, Duration::from_millis(400)));
        assert!(!wait_to_retry_edit_lock(deadline, Duration::from_millis(400)));
    }

    #[test]
    fn drop_leaves_a_recoverable_marker_if_it_cannot_lock_the_guard() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let held = acquire_edit_lock(root, "holder").unwrap();
        let guard = edit_guard_path(root);
        fs::remove_file(&guard).unwrap();
        fs::create_dir(&guard).unwrap();
        drop(held);
        assert!(edit_lock_path(root).exists());
        fs::remove_dir(&guard).unwrap();
        drop(acquire_edit_lock(root, "recover stale marker").unwrap());
        assert!(!edit_lock_path(root).exists());
    }
}

/// Renaming a Citation key renames its whole Literature tree: `Old -> New`
/// and every `Old/<suffix> -> New/<suffix>`.
pub(crate) fn citation_rename_mapping(
    conn: &Connection,
    old_key: &str,
    new_key: &str,
) -> Result<BTreeMap<String, String>> {
    let old_prefix = format!("{old_key}/");
    let new_prefix = format!("{new_key}/");
    let mut mapping = BTreeMap::from([(old_key.to_string(), new_key.to_string())]);
    for address in addresses(conn)? {
        if address.starts_with(&new_prefix) {
            bail!("Location `{address}` already uses Citation key `{new_key}`");
        }
        if let Some(suffix) = address.strip_prefix(&old_prefix) {
            mapping.insert(address.clone(), format!("{new_prefix}{suffix}"));
        }
    }
    Ok(mapping)
}

pub(crate) fn citation_rename_lines(conn: &Connection, old_key: &str, new_key: &str) -> Result<Vec<String>> {
    let mapping = citation_rename_mapping(conn, old_key, new_key)?;
    citation_rename_lines_mapped(conn, &mapping)
}

pub(crate) fn citation_rename_lines_mapped(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
) -> Result<Vec<String>> {
    let rewritten_links = count_rewritten_links(conn, mapping)?;
    let mut lines = vec!["citation key rename:".to_string()];
    for (old, new) in mapping {
        lines.push(format!("{old} -> {new}"));
    }
    lines.push(format!("renamed cards: {}", mapping.len()));
    lines.push(format!("link macros rewritten: {rewritten_links}"));
    if let Some(old_key) = mapping.keys().find(|key| !key.contains('/'))
        && let Some(tree) = coord::tree_by_public_key(conn, old_key)?
    {
        let subtrees = coord::attached_subtrees(conn, &tree.tree_id)?;
        match subtrees.as_slice() {
            [] => {}
            [subtree] => lines.push(format!(
                "1 attached Connection tree keeps its issued Handle {}",
                subtree.public_key
            )),
            subtrees => {
                let n = subtrees.len();
                let handles: Vec<_> = subtrees.iter().map(|tree| tree.public_key.as_str()).collect();
                lines.push(format!(
                    "{n} attached Connection trees keep their issued Handles ({})",
                    handles.join(", ")
                ));
            }
        }
    }
    Ok(lines)
}

#[cfg(test)]
pub(crate) fn update_literature_metadata(
    conn: &mut Connection,
    card: &Card,
    citation_key: &str,
    bibtex: &str,
    title: &str,
) -> Result<gate::Accepted> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let old_card = load_card(&tx, &card.address)?;
    if old_card.row_id != card.row_id {
        bail!("Literature Card `{}` changed before the metadata edit", card.address);
    }
    let accepted = update_literature_metadata_tx(&tx, &old_card, citation_key, bibtex, title)?;
    tx.commit()?;
    Ok(accepted)
}

/// Edit metadata using the archive directory of the caller's database connection.
pub(crate) fn update_literature_metadata_tx(
    conn: &Connection,
    old_card: &Card,
    citation_key: &str,
    bibtex: &str,
    title: &str,
) -> Result<gate::Accepted> {
    let root = conn
        .path()
        .and_then(|path| Path::new(path).parent())
        .context("Literature metadata edit needs the archive directory")?;
    update_literature_metadata_tx_mapped(conn, root, old_card, citation_key, bibtex, title, None)
}

/// Edit a Literature Card loaded inside the caller's immediate transaction. Reuse a rename map
/// planned in that transaction when supplied. The caller rolls back if a check refuses the edit.
pub(crate) fn update_literature_metadata_tx_mapped(
    conn: &Connection,
    root: &Path,
    old_card: &Card,
    citation_key: &str,
    bibtex: &str,
    title: &str,
    mapping: Option<&BTreeMap<String, String>>,
) -> Result<gate::Accepted> {
    if !old_card.is_lit {
        bail!("only Literature Cards have BibTeX metadata");
    }
    tree_lock::ensure_unlocked(conn, tree_lock::Change::Edit(old_card.row_id))?;
    crate::gate::validate_level_and_form(old_card.level, old_card.form)?;
    let parsed = parse_card_text(&old_card.text)?;
    let renaming = citation_key != old_card.address;
    if !renaming
        && old_card.bibtex.as_deref() == Some(bibtex)
        && title == parsed.title
    {
        return Ok(gate::Accepted::none());
    }
    if renaming
        && (citation_key.eq_ignore_ascii_case(&old_card.address)
            || citation_key_conflicts(conn, citation_key, old_card.row_id)?)
    {
        bail!("Citation key `{citation_key}` conflicts with an existing Literature Card");
    }
    let computed;
    let mapping = match mapping {
        Some(mapping) => mapping,
        None => {
            computed = if renaming {
                citation_rename_mapping(conn, &old_card.address, citation_key)?
            } else {
                BTreeMap::new()
            };
            &computed
        }
    };
    tree_lock::ensure_unlocked(conn, tree_lock::Change::Mapping(mapping))?;
    let text = compose_card_text(title, &parsed.body, "");
    let text = if renaming {
        replace_link_locations(&text, mapping)?
    } else {
        text
    };
    // A Citation-key remap or another BibTeX field changes no authored prose, so it keeps the
    // existing structural path and runs no prose check (S04-AC08). A new title is authored text
    // and is checked like any other edit.
    refuse_new_card_title_artifacts(Some((&parsed.title, &old_card.text)), title, &text)?;
    crate::artifact::require_present_with_ratchet(root, Some(&old_card.text), &text, None)?;
    let mut before_snapshot = if title != parsed.title {
        Some(gate::capture_before(conn, old_card)?)
    } else {
        None
    };
    if renaming && let Some(before) = &mut before_snapshot {
        before.remap_links(old_card, mapping)?;
    }
    let (card_title, is_restatement) = card_title_meta(&text)?;
    let mut changes = link_index::Changes::default();
    if renaming {
        changes
            .dirty_trees_mut()
            .collect_card(conn, &old_card.address)?;
    }
    conn.execute(
        "UPDATE cards SET citation_key = ?1, bibtex = ?2, text = ?3, card_title = ?4, is_restatement = ?5 WHERE row_id = ?6",
        params![citation_key, bibtex, text, card_title, is_restatement, old_card.row_id],
    )?;
    if renaming {
        apply_location_mapping_tx(conn, mapping, &mut changes)?;
    }
    let accepted = if before_snapshot.is_some() {
        let mut candidate = gate::Candidate::edit(
            old_card,
            &text,
            CardType::Idea,
            None,
            None,
            None,
            None,
            None,
        );
        candidate.address = citation_key.to_string();
        gate::check_proposed_with_before(conn, &candidate, before_snapshot.as_ref())?
    } else {
        gate::Accepted::none()
    };
    if renaming {
        changes.resync(conn, citation_key)?;
        changes.finish(conn)?;
    } else {
        link_index::source_changed(conn, citation_key)?;
    }
    Ok(accepted)
}

/// Insert a Topic or Regular Card. A Regular Card must name the Workspace of
/// the tree it joins; only a Regular Card may be an Event, Finding, Model, Hub,
/// or Term Card.
pub(crate) fn insert_card(
    conn: &mut Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    card_type: CardType,
    part: Option<&model::Part>,
    text: &str,
) -> Result<gate::Accepted> {
    insert_card_with_term(
        conn, location, is_topic, workspace, card_type, part, None, text,
    )
}

/// The same insert with a Term Card's exact name, set in the one `INSERT` so the table's own
/// `term_name IS NULL OR card_type = 'term'` check never sees half of the pair.
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_card_with_term(
    conn: &mut Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    card_type: CardType,
    part: Option<&model::Part>,
    term_name: Option<&str>,
    text: &str,
) -> Result<gate::Accepted> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let accepted = insert_card_tx_with_term(
        &tx,
        location,
        is_topic,
        workspace,
        card_type,
        part,
        term_name,
        text,
    )?;
    link_index::source_changed(&tx, location)?;
    tx.commit()?;
    Ok(accepted)
}

/// Validate and insert within a caller-owned transaction. The caller finalizes
/// indexed sources, generated sections and the revision once before commit.
pub(crate) fn insert_card_tx(
    conn: &Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    card_type: CardType,
    part: Option<&model::Part>,
    text: &str,
) -> Result<gate::Accepted> {
    insert_card_tx_with_term(
        conn, location, is_topic, workspace, card_type, part, None, text,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_card_tx_with_term(
    conn: &Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    card_type: CardType,
    part: Option<&model::Part>,
    term_name: Option<&str>,
    text: &str,
) -> Result<gate::Accepted> {
    insert_card_tx_with_meta(
        conn,
        location,
        is_topic,
        workspace,
        &CreateMeta {
            card_type,
            part: part.cloned(),
            term: term_name.map(str::to_owned),
            ..CreateMeta::default()
        },
        text,
    )
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CreateMeta {
    pub(crate) card_type: CardType,
    pub(crate) part: Option<crate::model::Part>,
    pub(crate) level: Option<crate::model::Level>,
    pub(crate) hub_level: Option<crate::hub::HubLevel>,
    pub(crate) form: Option<crate::math::MathForm>,
    pub(crate) term: Option<String>,
}

pub(crate) fn insert_card_tx_with_meta(
    conn: &Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    meta: &CreateMeta,
    text: &str,
) -> Result<gate::Accepted> {
    insert_card_tx_with_meta_cached(conn, location, is_topic, workspace, meta, text, None)
}

pub(crate) fn insert_card_tx_with_meta_cached(
    conn: &Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    meta: &CreateMeta,
    text: &str,
    cache: Option<&mut BTreeMap<String, crate::artifact::ArtifactStatus>>,
) -> Result<gate::Accepted> {
    insert_card_tx_with_quotes_cached(conn, location, is_topic, workspace, meta, text, None, cache)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_card_tx_with_quotes_cached(
    conn: &Connection,
    location: &str,
    is_topic: bool,
    workspace: Workspace,
    meta: &CreateMeta,
    text: &str,
    verified_quotes: Option<&serde_json::Value>,
    cache: Option<&mut BTreeMap<String, crate::artifact::ArtifactStatus>>,
) -> Result<gate::Accepted> {
    if !is_valid_location(location) {
        bail!("invalid location `{location}`");
    }
    let card_type = meta.card_type;
    if is_topic && card_type != CardType::Idea {
        bail!("only Regular Cards can be Event, Finding, Model, Hub, Term, or Cited Cards");
    }
    let term_name = meta.term.as_deref();
    crate::term::ensure_on_type(term_name, card_type)?;
    crate::gate::validate_level_and_form(meta.level, meta.form)?;
    let model_head = card_type == CardType::Model && meta.part.is_none();
    if meta.level.is_some() && !model_head {
        bail!(model::LEVEL_NEEDS_MODEL_CARD);
    }
    if meta.form.is_some() && !model_head {
        bail!(math::FORM_NEEDS_MODEL_CARD);
    }
    if meta.hub_level.is_some() && card_type != CardType::Hub {
        bail!(hub::LEVEL_NEEDS_HUB_CARD);
    }
    if location_exists(conn, location)? {
        bail!("card `{location}` already exists");
    }
    if !is_topic {
        let tree_workspace = workspace::tree_workspace(conn, location)?;
        if tree_workspace != workspace {
            bail!(
                "card `{location}` belongs to the {tree_workspace} workspace, not the {workspace} workspace"
            );
        }
    }
    let facet = meta.part.as_ref().map(|part| &part.facet);
    let emphasis = meta.part.as_ref().and_then(|part| part.emphasis);
    model::ensure_allowed(conn, None, card_type, facet, emphasis)?;
    // Access and Locks precede the authored change; the gate then checks the final candidate
    // inside this same transaction (R0155).
    tree_lock::ensure_unlocked(conn, tree_lock::Change::CreateAt(location))?;
    let parsed = parse_card_text(text)?;
    let composed = compose_card_text(&parsed.title, &parsed.body, &parsed.reverse);
    refuse_new_card_title_artifacts(None, &parsed.title, &composed)?;
    require_artifacts_tx(conn, None, &composed, cache)?;
    let kind = if is_topic {
        gate::Kind::Topic
    } else {
        gate::Kind::Regular
    };
    let accepted = gate::check_proposed(
        conn,
        &gate::Candidate::create_with_meta(location, kind, workspace, text, meta)
            .with_verified_quotes(verified_quotes),
    )?;
    let restatement = i64::from(entry::is_restatement_entry(&parsed.body));
    conn.execute(
        "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace,
                           card_type, model_facet, model_emphasis, model_level, hub_level, math_form,
                           term_name, card_title, is_restatement, verified_quotes)
         VALUES(?1, NULL, ?2, 0, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            location,
            if is_topic { 1 } else { 0 },
            composed,
            workspace.id(),
            card_type.id(),
            facet.map(model::Facet::id),
            emphasis.map(model::Emphasis::id),
            meta.level.map(model::Level::id),
            meta.hub_level.map(hub::HubLevel::id),
            meta.form.map(math::MathForm::id),
            term_name,
            parsed.title,
            restatement,
            accepted.verified_quotes_json(),
        ],
    )?;
    if is_topic {
        let key = tree_id(location);
        coord::register_root_card_tx(
            conn, conn.last_insert_rowid(), coord::TreeRole::Topic, key,
            Some(key.parse()?), workspace, &parsed.title, None, None, None,
        )?;
        bump_next_topic_id(conn, location)?;
    } else {
        coord::register_regular_card_tx(conn, conn.last_insert_rowid(), location, workspace, &parsed.title)?;
    }
    Ok(accepted)
}

pub(crate) fn read_verified_quotes(conn: &Connection, row_id: i64) -> Result<Option<serde_json::Value>> {
    let raw: Option<String> = conn.query_row(
        "SELECT verified_quotes FROM cards WHERE row_id = ?1",
        [row_id],
        |row| row.get(0),
    )?;
    raw.map(|text| serde_json::from_str(&text).context("invalid stored verified_quotes"))
        .transpose()
}

/// Create a Topic in `workspace` at the next Topic number.
pub(crate) fn create_topic(
    conn: &mut Connection,
    workspace: Workspace,
    text: &str,
) -> Result<(String, gate::Accepted)> {
    let location = next_topic_location(conn)?;
    let accepted = insert_card(conn, &location, true, workspace, CardType::Idea, None, text)?;
    Ok((location, accepted))
}

#[cfg(test)]
pub(crate) fn update_card_text(
    conn: &mut Connection,
    card: &Card,
    text: &str,
) -> Result<gate::Accepted> {
    tree_lock::ensure_unlocked(conn, tree_lock::Change::Edit(card.row_id))?;
    crate::gate::validate_level_and_form(card.level, card.form)?;
    let before = parse_card_text(&card.text)?;
    let after = parse_card_text(text)?;
    if before.title == after.title && before.body == after.body {
        return Ok(gate::Accepted::none());
    }
    let accepted = gate::check_proposed(
        conn,
        &gate::Candidate::edit(
            card,
            text,
            card.card_type,
            card.facet.clone(),
            card.emphasis,
            card.level,
            card.hub_level,
            card.form,
        ),
    )?;
    let restatement = i64::from(entry::is_restatement_entry(&after.body));
    let text = compose_card_text(&after.title, &after.body, &after.reverse);
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    refuse_new_card_title_artifacts(Some((&before.title, &card.text)), &after.title, &text)?;
    require_artifacts_tx(&tx, Some(&card.text), &text, None)?;
    tx.execute(
        "UPDATE cards SET text = ?1, card_title = ?2, is_restatement = ?3 WHERE row_id = ?4",
        params![text, after.title, restatement, card.row_id],
    )?;
    link_index::source_changed(&tx, &card.address)?;
    tx.commit()?;
    Ok(accepted)
}

pub(crate) fn regenerate_reverse_links_tx(conn: &Connection) -> Result<()> {
    if link_index::ready(conn) {
        return link_index::rebuild_and_finish(conn).map(|_| ());
    }
    let cards = load_cards(conn)?;
    let reverse_sections = link_lifecycle_from_cards(&cards)?
        .with_aliases(coord::aliases(conn)?)
        .reverse_sections()?;
    for card in &cards {
        let parsed = parse_card_text(&card.text)?;
        let reverse = reverse_sections
            .get(&card.address)
            .context("Link lifecycle omitted a Card Reverse link section")?;
        let text = compose_card_text(&parsed.title, &parsed.body, reverse);
        conn.execute(
            "UPDATE cards SET text = ?1 WHERE row_id = ?2",
            params![text, card.row_id],
        )?;
    }
    Ok(())
}

pub(crate) fn replace_link_locations(text: &str, mapping: &BTreeMap<String, String>) -> Result<String> {
    let parsed = parse_card_text(text)?;
    // A chart's click targets (`data-zt`, `[[…]]` in a chart fence) follow their Cards as Links do.
    let body = link::rewrite_body(&parsed.body, mapping)?;
    Ok(compose_card_text(&parsed.title, &body, &parsed.reverse))
}

pub(crate) struct DeleteResult {
    pub(crate) deleted_count: usize,
    pub(crate) moved: BTreeMap<String, String>,
    /// The Tree root a keep-root delete retained.
    pub(crate) root_kept: Option<String>,
    /// Whether this delete reset the Topic allocation to zero (the whole-archive delete).
    pub(crate) next_topic_reset: bool,
}

/// What a delete selects: one Card's successors, a whole tree, one tree's Regular Cards with its
/// root kept (S11, #134), or every Card of the archive (S12, #135).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DeleteScope {
    /// The Card and its successors.
    Subtree,
    /// The whole Tree, including its root Coordinate.
    Tree { surviving_root_impact: Vec<String> },
    /// Every Card of the tree except its root, which keeps its address and authored identity.
    KeepRoot { root: String, workspace: Workspace },
    /// Every Card of the archive, with the Topic allocation the delete resets (R264–R275).
    All { next_topic_id: u64 },
}

pub(crate) struct DeletePlan {
    pub(crate) scope: DeleteScope,
    pub(crate) delete_set: BTreeSet<String>,
    pub(crate) confirmation: String,
    /// Links and chart targets from Cards that stay to Cards that go, as (source, target).
    pub(crate) inbound: Vec<(String, String)>,
    /// The Card that takes over those Links: a deleted part's content now lives there.
    pub(crate) into: Option<String>,
    /// The later Side successors of the same parent, each one letter down (`side_compaction_mapping`).
    pub(crate) side_compaction: BTreeMap<String, String>,
}

impl DeletePlan {
    /// The application gate this plan must pass before it prompts and again inside its
    /// transaction. The whole-archive delete refuses on any active Lock record, so an orphaned or
    /// damaged Locked tree still protects its promise (R272).
    pub(crate) fn gate(&self) -> tree_lock::Change<'_> {
        match self.scope {
            DeleteScope::All { .. } => tree_lock::Change::DeleteAll,
            DeleteScope::Subtree | DeleteScope::Tree { .. } | DeleteScope::KeepRoot { .. } => {
                tree_lock::Change::Delete(self)
            }
        }
    }

    /// The root a keep-root plan retains, with its Workspace.
    pub(crate) fn kept_root(&self) -> Option<(&str, Workspace)> {
        match &self.scope {
            DeleteScope::KeepRoot { root, workspace } => Some((root.as_str(), *workspace)),
            DeleteScope::Subtree | DeleteScope::Tree { .. } | DeleteScope::All { .. } => None,
        }
    }

    pub(crate) fn surviving_root_impact(&self) -> &[String] {
        match &self.scope {
            DeleteScope::Tree { surviving_root_impact } => surviving_root_impact,
            _ => &[],
        }
    }

    /// Re-point every Link into the deleted Cards to `into`, which must exist and stay.
    pub(crate) fn into(mut self, conn: &Connection, into: &str) -> Result<Self> {
        let target = load_card(conn, into)?;
        if self.delete_set.contains(&target.address) {
            bail!("`{into}` is deleted too; re-point the Links to a Card that stays");
        }
        self.into = Some(target.address);
        Ok(self)
    }

    /// Each deleted Card that a staying Card links, mapped to `into`.
    pub(crate) fn repoint_mapping(&self) -> BTreeMap<String, String> {
        self.into
            .as_ref()
            .map(|into| {
                self.inbound
                    .iter()
                    .map(|(_, target)| (target.clone(), into.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Skip side compaction when a surviving Link or chart would resolve to a different Card.
    /// New Side successors take the next label after the highest, so the gap stays.
    pub(crate) fn compaction(&self) -> BTreeMap<String, String> {
        if self.compaction_kept_out() {
            BTreeMap::new()
        } else {
            self.side_compaction.clone()
        }
    }

    pub(crate) fn compaction_kept_out(&self) -> bool {
        self.into.is_none()
            && self
                .inbound
                .iter()
                .any(|(_, target)| self.side_compaction.values().any(|new| new == target))
    }
}

/// The delete plan of a span (S4, #232): its Cards with their Side successors go, and the rest of
/// its chain moves up into the span's place. The second value says whether the plan closes a Direct
/// chain: such a gap must close, so a span whose broken Links would land on the Cards that move up is
/// refused unless `into` re-points them.
pub(crate) fn span_delete_plan(conn: &Connection, from: &str, through: &str) -> Result<(DeletePlan, bool)> {
    let card = load_card(conn, from)?;
    if is_tree_root(&card) {
        bail!("a span starts at a Regular Card, not the tree root `{from}`");
    }
    let (delete_set, close) = place::span_delete(&addresses(conn)?, &card.address, through)?;
    let closes_chain = !close.is_empty();
    let side_compaction = if closes_chain {
        close
    } else {
        side_compaction_mapping(conn, &card.address, &delete_set)?
    };
    let inbound = delete_inbound(conn, &delete_set)?;
    Ok((
        DeletePlan {
            scope: DeleteScope::Subtree,
            delete_set,
            confirmation: "delete".to_string(),
            inbound,
            into: None,
            side_compaction,
        },
        closes_chain,
    ))
}

/// Inbound Links and chart targets, including permanent handles, once per (source, spelling).
pub(crate) fn delete_inbound(
    conn: &Connection,
    deleted: &BTreeSet<String>,
) -> Result<Vec<(String, String)>> {
    let mut spellings = BTreeSet::new();
    for address in deleted {
        spellings.extend(coord::spellings(conn, address)?);
    }
    if spellings.is_empty() {
        return Ok(Vec::new());
    }
    let cards = if link_index::ready(conn) {
        link_index::rewrite_sources(conn, &spellings)?
            .difference(deleted)
            .map(|at| load_card(conn, at))
            .collect::<Result<Vec<_>>>()?
    } else {
        load_cards(conn)?
    };
    let mut inbound = BTreeSet::new();
    for card in cards
        .into_iter()
        .filter(|card| !deleted.contains(&card.address))
    {
        let body = parse_card_text(&card.text)?.body;
        let links = link::LinkBody::for_rendering(&body);
        let chart_targets = link::chart_targets(&body);
        let targets = links
            .occurrences()
            .iter()
            .map(|occurrence| occurrence.target)
            .chain(chart_targets.iter().map(String::as_str));
        inbound.extend(
            targets
                .filter(|target| spellings.contains(*target))
                .map(|target| (card.address.clone(), target.to_string())),
        );
    }
    Ok(inbound.into_iter().collect())
}

/// Deleting a Tree root removes its whole tree and must be confirmed by
/// typing the root's own address; any other Card is confirmed with `delete`.
pub(crate) fn delete_plan(conn: &Connection, at: &str) -> Result<DeletePlan> {
    plan_delete(conn, at, false)
}

/// Emptying a Tree keeps its root: every other member goes, and the root's own
/// address confirms the request (S11, #134).
pub(crate) fn keep_root_delete_plan(conn: &Connection, at: &str) -> Result<DeletePlan> {
    plan_delete(conn, at, true)
}

pub(crate) fn plan_delete(conn: &Connection, at: &str, keep_root: bool) -> Result<DeletePlan> {
    let card = load_card(conn, at)?;
    let is_tree_root = is_tree_root(&card);
    if keep_root && !is_tree_root {
        bail!("keep root takes a Tree root (a Topic like 3/0 or a Citation key); `{at}` is a Regular Card");
    }
    let tree = tree_id(&card.address);
    if is_tree_root && !keep_root {
        coord::ensure_no_attached_subtrees(conn, tree)?;
    }
    let delete_set = if is_tree_root {
        if coord::installed(conn) {
            coord::tree_delete_classification(conn, tree, keep_root)?.0
        } else {
            addresses(conn)?
                .into_iter()
                .filter(|member| is_tree_member(member, tree))
                .filter(|member| !keep_root || member != &card.address)
                .collect()
        }
    } else {
        descendant_locations(conn, &card.address)?
    };
    let scope = if keep_root {
        DeleteScope::KeepRoot {
            root: card.address.clone(),
            workspace: card.workspace,
        }
    } else if is_tree_root {
        let surviving_root_impact = if delete_set.contains(&card.address) {
            Vec::new()
        } else {
            // With the root Card surviving, the delete set alone cannot identify the Tree.
            coord::delete_tree_impact_lines(conn, &delete_set, &card.address)?
        };
        DeleteScope::Tree { surviving_root_impact }
    } else {
        DeleteScope::Subtree
    };
    let confirmation = if is_tree_root {
        card.address.clone()
    } else {
        "delete".to_string()
    };
    let inbound = delete_inbound(conn, &delete_set)?;
    let side_compaction = if is_tree_root {
        BTreeMap::new()
    } else {
        side_compaction_mapping(conn, &card.address, &delete_set)?
    };
    Ok(DeletePlan {
        scope,
        delete_set,
        confirmation,
        inbound,
        into: None,
        side_compaction,
    })
}

/// The whole-archive delete selects every Card and resets the Topic allocation to zero; its
/// confirmation is `delete all` (S12, #135 R237–R243, R264–R275).
pub(crate) fn plan_delete_all(conn: &Connection) -> Result<DeletePlan> {
    Ok(DeletePlan {
        scope: DeleteScope::All {
            next_topic_id: next_topic_id(conn)?,
        },
        delete_set: load_cards(conn)?
            .into_iter()
            .map(|card| card.address)
            .collect(),
        confirmation: "delete all".to_string(),
        inbound: Vec::new(),
        into: None,
        side_compaction: BTreeMap::new(),
    })
}

pub(crate) fn delete_verification_lines(plan: &DeletePlan) -> Vec<String> {
    if let Some((root, workspace)) = plan.kept_root() {
        return keep_root_verification_lines(plan, root, workspace);
    }
    if let DeleteScope::All { next_topic_id } = plan.scope {
        return vec![
            "delete verification:".to_string(),
            format!("cards: {}", plan.delete_set.len()),
            format!("next topic id: {next_topic_id} -> 0"),
        ];
    }
    let mut lines = vec!["delete verification:".to_string()];
    for location in &plan.delete_set {
        lines.push(format!("delete {location}"));
    }
    let successors = if plan.surviving_root_impact().is_empty() {
        plan.delete_set.len().saturating_sub(1)
    } else {
        plan.delete_set.len()
    };
    lines.push(format!("successors: {successors}"));
    lines.extend_from_slice(plan.surviving_root_impact());
    if !plan.inbound.is_empty() {
        match &plan.into {
            Some(into) => {
                lines.push(format!(
                    "links re-pointed to {into}: {}",
                    plan.inbound.len()
                ));
                for (source, target) in &plan.inbound {
                    lines.push(format!("{source}: [[{target}]] -> [[{into}]]"));
                }
            }
            None => {
                lines.push(format!("links that will break: {}", plan.inbound.len()));
                for (source, target) in &plan.inbound {
                    lines.push(format!("{source} -> {target}"));
                }
                if plan.compaction_kept_out() {
                    lines.push(
                        "later side successors keep their locations, so no card takes over a broken link"
                            .to_string(),
                    );
                }
            }
        }
    }
    lines
}

/// How many breaking-Link pairs the keep-root plan prints before it states the exact remainder.
const BREAKING_LINK_PREVIEW: usize = 20;

/// The keep-root plan identifies the retained root, its Workspace, how many Regular Cards go,
/// and every Link from a staying Card that will break (R251).
fn keep_root_verification_lines(
    plan: &DeletePlan,
    root: &str,
    workspace: Workspace,
) -> Vec<String> {
    let kind = if is_valid_topic_location(root) {
        "Topic"
    } else {
        "Literature"
    };
    let mut lines = vec![
        "delete verification:".to_string(),
        format!("root kept: {root} ({kind}, {workspace} workspace)"),
        format!("delete regular cards: {}", plan.delete_set.len()),
    ];
    if plan.inbound.is_empty() {
        return lines;
    }
    lines.push(format!("links that will break: {}", plan.inbound.len()));
    for (source, target) in plan.inbound.iter().take(BREAKING_LINK_PREVIEW) {
        lines.push(format!("{source} -> {target}"));
    }
    if plan.inbound.len() > BREAKING_LINK_PREVIEW {
        lines.push(format!(
            "... and {} more",
            plan.inbound.len() - BREAKING_LINK_PREVIEW
        ));
    }
    lines
}

pub(crate) fn apply_delete_plan(conn: &mut Connection, plan: DeletePlan) -> Result<DeleteResult> {
    if let DeleteScope::All { next_topic_id } = plan.scope {
        return apply_delete_all_plan(conn, plan, next_topic_id);
    }
    let root_kept = plan.kept_root().map(|(root, _)| root.to_string());
    let compaction = plan.compaction();
    let repoint = plan.repoint_mapping();
    let host_work = match plan.kept_root() {
        Some((root, _)) => coord::keep_root_has_host_work(conn, root)?,
        None => matches!(plan.scope, DeleteScope::Tree { .. }),
    };
    if plan.delete_set.is_empty() && repoint.is_empty() && compaction.is_empty() && !host_work {
        // An already empty unlocked Tree: the owner still confirmed the plan, and nothing is
        // written, so no revision moves and no derived data is rebuilt (R262).
        tree_lock::ensure_unlocked(&*conn, plan.gate())?;
        return Ok(DeleteResult {
            deleted_count: 0,
            moved: compaction,
            root_kept,
            next_topic_reset: false,
        });
    }
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tree_lock::ensure_unlocked(&tx, plan.gate())?;
    let mut changes = link_index::Changes::default();
    apply_delete_plan_into(&tx, &plan, &mut changes)?;
    changes.finish(&tx)?;
    tx.commit()?;
    Ok(DeleteResult {
        deleted_count: plan.delete_set.len(),
        moved: compaction,
        root_kept,
        next_topic_reset: false,
    })
}

/// The delete itself inside the caller's transaction, after its Lock gate: re-point, drop the index
/// rows, delete, compact Side labels. `changes` gathers what it touched; the caller refreshes once,
/// so a structural batch refreshes all its items together (S3, #231).
pub(crate) fn apply_delete_plan_into(
    tx: &Connection,
    plan: &DeletePlan,
    changes: &mut link_index::Changes,
) -> Result<()> {
    let delete_tree = matches!(plan.scope, DeleteScope::Tree { .. });
    if delete_tree {
        coord::ensure_no_attached_subtrees(tx, tree_id(&plan.confirmation))?;
    }
    // A Lock that pins a mounted target refuses its delete on every path (`pinned-delete`).
    coord_lock::ensure_delete_allowed(tx, &plan.delete_set)?;
    let compaction = plan.compaction();
    let repoint = plan.repoint_mapping();
    scope::ensure_rewrites_allowed(tx, &repoint, &plan.delete_set)?;
    let kept_root = plan.kept_root().map(|(root, _)| root);
    let host = if delete_tree {
        Some(plan.confirmation.as_str())
    } else {
        kept_root
    };
    let dirty = changes.dirty_trees_mut();
    if coord::installed(tx) && !plan.delete_set.is_empty() {
        let addresses = serde_json::to_string(&plan.delete_set)?;
        let mut filings = tx.prepare_cached(
            "SELECT f.tree_id, MAX(t.role = 'connection')
             FROM json_each(?1) d
             JOIN cards c ON c.location = d.value OR c.citation_key = d.value
             JOIN card_identity i ON i.card_row = c.row_id
             JOIN coordinates f ON f.coord_id = i.filing_coord_id
             JOIN coordinates o ON o.card_id = i.card_id
             JOIN trees t ON t.tree_id = o.tree_id
             GROUP BY f.tree_id",
        )?;
        for filing in filings.query_map([addresses], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        })? {
            let (home, in_connection) = filing?;
            dirty.mark_tree(&home);
            coord::collect_portal_hosts(tx, &home, dirty)?;
            if in_connection {
                dirty.mark_connection_list();
            }
        }
    }
    let mut host_cards = BTreeSet::new();
    if let Some(root) = host
        && let Some(tree) = coord::tree_by_public_key(tx, tree_id(root))?
    {
        if tree.role == coord::TreeRole::Connection {
            dirty.mark_connection_list();
        }
        dirty.mark_tree(tree.tree_id.clone());
        for row in coord::coordinates_of_tree(tx, &tree.tree_id)? {
            if kept_root.is_none() || row.edge != coord::EdgeKind::Root {
                host_cards.insert(row.card_id);
            }
        }
    } else if host.is_none() && coord::installed(tx) {
        // Secondary descendants go with a removed Filing Coordinate. A surviving Filing
        // Coordinate is a boundary because the compaction can relink it to a new parent.
        let filing_addresses: Vec<_> = plan
            .delete_set
            .iter()
            .filter(|at| !coord::is_handle(at))
            .collect();
        let mut query = tx.prepare_cached(
            "WITH RECURSIVE removed(coord_id, tree_id, card_id) AS (
                 SELECT f.coord_id, f.tree_id, f.card_id
                 FROM json_each(?1) d
                 JOIN cards c ON c.location = d.value OR c.citation_key = d.value
                 JOIN card_identity i ON i.card_row = c.row_id
                 JOIN coordinates f ON f.coord_id = i.filing_coord_id
                 UNION
                 SELECT c.coord_id, c.tree_id, c.card_id
                 FROM removed r
                 JOIN coordinates c ON c.tree_id = r.tree_id AND c.parent_coord_id = r.coord_id
                 JOIN card_identity i ON i.card_id = c.card_id
                 WHERE i.filing_coord_id IS NOT c.coord_id
             ) SELECT DISTINCT card_id FROM removed",
        )?;
        let json_addresses = serde_json::to_string(&filing_addresses)?;
        for card_id in query.query_map([json_addresses], |row| row.get::<_, String>(0))? {
            host_cards.insert(card_id?);
        }
    }
    for card_id in &host_cards {
        coord::collect_card_trees(tx, card_id, dirty)?;
    }
    changes.collect_inbound_trees(tx, &plan.delete_set)?;
    // Re-point first, so a side compaction that renames `into` carries the new Links along.
    if !repoint.is_empty() {
        let cards = if link_index::ready(tx) {
            link_index::rewrite_sources(tx, repoint.keys())?
                .iter()
                .map(|source| load_card(tx, source))
                .collect::<Result<Vec<_>>>()?
        } else {
            load_cards(tx)?
        };
        for card in cards {
            if plan.delete_set.contains(&card.address) {
                continue;
            }
            let text = replace_link_locations(&card.text, &repoint)?;
            if text.as_str() != card.text.as_ref() {
                require_artifacts_tx(tx, Some(&card.text), &text, None)?;
                tx.execute(
                    "UPDATE cards SET text = ?1 WHERE row_id = ?2",
                    params![text, card.row_id],
                )?;
                changes.resync(tx, &card.address)?;
            }
        }
    }
    changes.drop_sources(tx, &plan.delete_set)?;
    // Coordinate retirement and the Card trigger's filing-pointer clear share this transaction.
    let dirty = changes.dirty_trees_mut();
    if delete_tree {
        coord::delete_tree_hosts(tx, &plan.delete_set, &plan.confirmation, dirty)?;
    } else {
        coord::delete_hosts(tx, &plan.delete_set, kept_root, dirty)?;
    }
    for address in &plan.delete_set {
        tx.execute(
            "DELETE FROM cards WHERE location = ?1 OR citation_key = ?1",
            [address],
        )?;
    }
    spread::follow(tx, &BTreeMap::new(), &plan.delete_set)?;
    apply_location_mapping_tx(tx, &compaction, changes)?;
    let dirty = changes.dirty_trees_mut();
    for card_id in &host_cards {
        coord::collect_card_trees(tx, card_id, dirty)?;
    }
    Ok(())
}

/// The whole-archive delete keeps today's `clear` effects on Cards, derived Links and the Topic
/// allocation, and leaves config, dumps, artifacts, other metadata, receipts, Spread metadata and
/// the ended Locks' history alone (R264–R269, R275).
fn apply_delete_all_plan(
    conn: &mut Connection,
    plan: DeletePlan,
    next_topic_id_before: u64,
) -> Result<DeleteResult> {
    // Only an already empty archive whose allocation is already zero has nothing to change, so the
    // confirmed request writes nothing and advances no revision (R275).
    if plan.delete_set.is_empty() && next_topic_id_before == 0 {
        tree_lock::ensure_unlocked(&*conn, tree_lock::Change::DeleteAll)?;
        return Ok(DeleteResult {
            deleted_count: 0,
            moved: BTreeMap::new(),
            root_kept: None,
            next_topic_reset: true,
        });
    }
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tree_lock::ensure_unlocked(&tx, tree_lock::Change::DeleteAll)?;
    coord::delete_all_hosts(&tx)?;
    let deleted_count = tx.execute("DELETE FROM cards", [])?;
    if link_index::ready(&tx) {
        link_index::rebuild_and_finish(&tx)?;
    } else {
        link_index::finish_full_rebuild(&tx)?;
    }
    tx.execute(
        "INSERT INTO metadata(key, value) VALUES('next_topic_id', '0')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [],
    )?;
    tx.commit()?;
    Ok(DeleteResult {
        deleted_count,
        moved: BTreeMap::new(),
        root_kept: None,
        next_topic_reset: true,
    })
}

fn side_compaction_mapping(
    conn: &Connection,
    deleted_root: &str,
    delete_set: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>> {
    let last = last_segment(deleted_root);
    if !valid_side_label(last) {
        return Ok(BTreeMap::new());
    }
    let Some(parent) = parent_location(deleted_root) else {
        return Ok(BTreeMap::new());
    };
    let deleted_rank = side_label_to_number(last);
    let cards = addresses(conn)?;
    let mut occupied = coord::occupied_paths_in_tree(conn, tree_id(&parent))?;
    occupied.extend(cards.iter().filter(|address| tree_id(address) == tree_id(&parent)).cloned());
    let mut siblings = BTreeMap::new();
    for path in occupied {
        if parent_location(&path).as_deref() == Some(parent.as_str())
            && let Some(label) = immediate_side_label(&path, &parent)
        {
            siblings.insert(side_label_to_number(&label), path);
        }
    }
    // Keep an existing gap and leave Secondary siblings at their own slots.
    if siblings.keys().copied().ne(1..=siblings.len() as u64)
        || siblings.range((deleted_rank + 1)..).any(|(_, path)| !cards.contains(path))
    {
        return Ok(BTreeMap::new());
    }
    let mut prefix_map = BTreeMap::new();
    for (rank, path) in siblings.range((deleted_rank + 1)..) {
        prefix_map.insert(path.clone(), format!("{parent}|{}", number_to_side_label(rank - 1)));
    }
    let mut mapping = BTreeMap::new();
    for address in cards {
        if delete_set.contains(&address) {
            continue;
        }
        for (old_prefix, new_prefix) in &prefix_map {
            if address == *old_prefix || address.starts_with(&format!("{old_prefix}|")) {
                let suffix = &address[old_prefix.len()..];
                mapping.insert(address.clone(), format!("{new_prefix}{suffix}"));
                break;
            }
        }
    }
    Ok(mapping)
}

/// Rename Locations through `mapping` and rewrite the Links to them. With the Link index only the
/// sources that link a renamed Card are read and rewritten, and `changes` gathers what the caller
/// refreshes once before its commit (S1, #229).
pub(crate) fn apply_location_mapping_tx(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
    changes: &mut link_index::Changes,
) -> Result<()> {
    apply_location_mapping_with_insert_tx(conn, mapping, changes, None)
}

pub(crate) fn apply_location_mapping_with_insert_tx(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
    changes: &mut link_index::Changes,
    pending: Option<(&str, &str)>,
) -> Result<()> {
    if mapping.is_empty() {
        return Ok(());
    }
    // A Connection-homed Card (`~7`, `~7#4`) is never relocated by the legacy Location arithmetic:
    // its stations move with move_placement and its home with promote_card.
    if let Some(native) = mapping.keys().find(|address| coord::is_handle(address)) {
        bail!(
            "`{native}` lives in a Connection tree: move its station with move_placement, or move its home into a Topic with promote_card"
        );
    }
    // Legacy layout plans can include Secondary paths. Only canonical filing addresses
    // have Card rows, authored Links, or Spread metadata to rewrite.
    let authored = filing_link_mapping(conn, mapping)?;
    scope::ensure_no_connection_rewrite(conn, &authored)?;
    coord_lock::ensure_moves_allowed(conn, authored.keys().filter(|a| !a.starts_with("__")))?;
    tree_lock::ensure_unlocked(conn, tree_lock::Change::Mapping(mapping))?;
    let indexed = link_index::ready(conn);
    let sources = if indexed {
        link_index::rewrite_sources(conn, authored.keys())?
    } else {
        BTreeSet::new()
    };
    let tree_keys: BTreeSet<_> = mapping
        .iter()
        .flat_map(|(old, new)| [tree_id(old), tree_id(new)])
        .collect();
    let dirty = changes.dirty_trees_mut();
    for address in authored.keys().chain(&sources) {
        dirty.collect_card(conn, address)?;
    }
    for key in &tree_keys {
        if let Some(tree) = coord::tree_by_public_key(conn, key)? {
            if authored.contains_key(*key) && tree.role == coord::TreeRole::Literature {
                for child in coord::attached_subtrees(conn, &tree.tree_id)? {
                    dirty.mark_tree(child.tree_id);
                    dirty.mark_connection_list();
                }
            }
            dirty.mark_tree(tree.tree_id);
        }
    }
    if pending.is_some() {
        coord::sync_filing_moves_with_insert_tx(conn, mapping, pending, dirty)?;
    } else {
        coord::sync_filing_moves_tx(conn, mapping, dirty)?;
    }
    for old in authored.keys() {
        conn.execute(
            "UPDATE cards SET location = ?1 WHERE location = ?2",
            params![format!("__moving__{old}"), old],
        )?;
    }
    for (old, new) in &authored {
        conn.execute(
            "UPDATE cards SET location = ?1 WHERE location = ?2",
            params![new, format!("__moving__{old}")],
        )?;
    }
    for key in tree_keys {
        if let Some(tree) = coord::tree_by_public_key(conn, key)? {
            dirty.mark_tree(tree.tree_id);
        }
    }
    for address in authored.values() {
        dirty.collect_card(conn, address)?;
    }
    let cards = if indexed {
        sources
            .iter()
            .map(|source| load_card(conn, authored.get(source).unwrap_or(source)))
            .collect::<Result<Vec<_>>>()?
    } else {
        load_cards(conn)?
    };
    // The rewritten bodies name exactly the re-keyed targets, so their rows need no re-read.
    changes.renamed(conn, &authored)?;
    for card in cards {
        let text = replace_link_locations(&card.text, &authored)?;
        if text.as_str() != card.text.as_ref() {
            require_artifacts_tx(conn, Some(&card.text), &text, None)?;
            conn.execute(
                "UPDATE cards SET text = ?1 WHERE row_id = ?2",
                params![text, card.row_id],
            )?;
            // Recomposing a body re-emits the generated tail as parsed; the refresh writes it
            // back exactly, as the full regeneration did.
            changes.rewrote(&card.address);
        }
    }
    spread::follow(conn, &authored, &BTreeSet::new())
}

pub(crate) fn filing_link_mapping(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let mut authored = BTreeMap::new();
    for (old, new) in mapping {
        // The Literature metadata editor has already stored the root's new Citation key.
        if stored_location_exists(conn, old)?
            || (is_literature_tree_id(old)
                && (citation_key_exists(conn, old)? || citation_key_exists(conn, new)?))
        {
            authored.insert(old.clone(), new.clone());
        }
    }
    Ok(authored)
}

pub(crate) struct MovePlan {
    pub(crate) mapping: BTreeMap<String, String>,
    pub(crate) rewritten_links: usize,
}

pub(crate) fn move_verification_lines(plan: &MovePlan) -> Vec<String> {
    let mut lines = vec!["move verification:".to_string()];
    for (old, new) in &plan.mapping {
        lines.push(format!("{old} -> {new}"));
    }
    lines.push(format!("moved cards: {}", plan.mapping.len()));
    lines.push(format!("link macros rewritten: {}", plan.rewritten_links));
    lines
}

pub(crate) fn apply_move_plan(conn: &mut Connection, plan: &MovePlan) -> Result<()> {
    let tx = conn.transaction()?;
    let mut changes = link_index::Changes::default();
    apply_location_mapping_tx(&tx, &plan.mapping, &mut changes)?;
    changes.finish(&tx)?;
    tx.commit()?;
    Ok(())
}

pub(crate) enum Edge {
    Direct,
    Side(String),
}

pub(crate) fn path_edges(root: &str, location: &str, existing: &BTreeSet<String>) -> Result<Vec<Edge>> {
    if root == location {
        return Ok(Vec::new());
    }
    let mut current = location.to_string();
    let mut reversed = Vec::new();
    while current != root {
        let parent = parent_location(&current).context("location has no parent")?;
        if !existing.contains(&parent) && parent != root {
            bail!("missing parent `{parent}`");
        }
        let last = last_segment(&current);
        if valid_side_label(last) {
            reversed.push(Edge::Side(last.to_string()));
        } else {
            reversed.push(Edge::Direct);
        }
        current = parent;
    }
    reversed.reverse();
    Ok(reversed)
}

pub(crate) fn count_rewritten_links(conn: &Connection, mapping: &BTreeMap<String, String>) -> Result<usize> {
    let mapping = filing_link_mapping(conn, mapping)?;
    if link_index::ready(conn) {
        // One index row per authored macro, Term uses included (S2, #230).
        return link_index::occurrences_of(conn, mapping.keys());
    }
    let mut count = 0;
    for card in load_cards(conn)? {
        let parsed = parse_card_text(&card.text)?;
        count += link::LinkBody::parse(&parsed.body)?
            .rewrite_targets(&mapping)
            .count;
    }
    Ok(count)
}

#[cfg(test)]
mod sqlite_error_tests {
    use super::*;

    #[test]
    fn p4_12_load_cards_preserves_sqlite_full_with_diagnostics_and_no_stdout() -> Result<()> {
        const ROOT_ENV: &str = "ZT_P412_SQLITE_TEST_ROOT";
        const TEST: &str = "archive::sqlite_error_tests::p4_12_load_cards_preserves_sqlite_full_with_diagnostics_and_no_stdout";
        const BEGIN: &str = "BEGIN load_cards stdout";
        const END: &str = "END load_cards stdout";

        let Some(root) = std::env::var_os(ROOT_ENV).map(PathBuf::from) else {
            let root = tempfile::tempdir()?;
            let scratch = root.path().join("sqlite-scratch");
            fs::create_dir(&scratch)?;
            let output = std::process::Command::new(std::env::current_exe()?)
                .args(["--exact", TEST, "--nocapture"])
                .env(ROOT_ENV, root.path())
                .env("TMPDIR", &scratch).env("TMP", &scratch).env("TEMP", &scratch)
                .output()?;
            let stdout = String::from_utf8(output.stdout)?;
            let stdout = stdout.replace("\r\n", "\n");
            let during_read = stdout.split_once(&format!("{BEGIN}\n"))
                .and_then(|(_, rest)| rest.split_once(&format!("{END}\n")))
                .unwrap_or_else(|| panic!("child did not reach load_cards: {stdout}\n{}", String::from_utf8_lossy(&output.stderr)))
                .0;
            assert_eq!(during_read, "", "archive diagnostics wrote to stdout");
            assert!(output.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
            return Ok(());
        };

        let conn = open_db(&root)?;
        // Fail inside SQLite's row read without exhausting the filesystem or changing global limits.
        let full = rusqlite::ffi::SQLITE_FULL;
        conn.create_scalar_function("fixture_full", 0, rusqlite::functions::FunctionFlags::SQLITE_UTF8,
            move |_| -> rusqlite::Result<String> { Err(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(full), None)) })?;
        conn.execute_batch(
            "CREATE TEMP VIEW cards AS SELECT
                1 AS row_id, '1' AS location, NULL AS citation_key,
                1 AS is_topic, 0 AS is_lit, NULL AS bibtex, fixture_full() AS text,
                'agent' AS workspace, 'idea' AS card_type, NULL AS model_facet,
                NULL AS model_emphasis, NULL AS model_level, NULL AS hub_level,
                NULL AS math_form, NULL AS term_name;",
        )?;
        let original = conn.query_row("SELECT fixture_full()", [], |row| row.get::<_, String>(0))
            .expect_err("fixture must reach SQLite's error path");
        assert!(matches!(&original, rusqlite::Error::SqliteFailure(code, _) if code.extended_code == full));

        println!("{BEGIN}");
        io::stdout().flush()?;
        let result = load_cards(&conn);
        println!("{END}");
        io::stdout().flush()?;

        let error = result.expect_err("archive read must surface SQLITE_FULL");
        let source = error.chain().find_map(|cause| cause.downcast_ref::<rusqlite::Error>());
        assert!(matches!(source, Some(rusqlite::Error::SqliteFailure(code, _)) if code.extended_code == full),
            "lost the original SQLite error: {error:#}");
        let message = format!("{error:#}");
        assert!(message.contains(&original.to_string()), "lost the original SQLite message: {message}");
        let lower = message.to_ascii_lowercase();
        assert!(lower.contains("load_cards") || lower.contains("load cards"), "missing failing operation: {message}");
        assert!(lower.lines().any(|line| line.contains("extended") && line.split(|c: char| !c.is_ascii_digit()).any(|n| n == "13")),
            "missing SQLite extended error code 13: {message}");
        assert!(message.contains(db_path(&root).to_str().unwrap()), "missing database path: {message}");
        let temp = std::env::temp_dir();
        assert!(message.contains(temp.to_str().unwrap().trim_end_matches(['/', '\\'])), "missing temp directory: {message}");
        assert!(["available", "free", "space"].iter().any(|word| lower.contains(*word)), "missing space diagnostics: {message}");
        Ok(())
    }
}

#[cfg(test)]
mod delete_tests {
    use super::*;
    use crate::{Access, connection, ops};
    use serde_json::json;

    #[test]
    fn book_delete_apply_refuses_a_subtree_attached_after_preview() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        initialize_database(root)?;
        ops::create_literature(
            root,
            Access::Owner,
            Workspace::Human,
            "@book{Book, title={A book}, author={Author}, year={1999}}",
            "",
        )?;
        let mut conn = open_db(root)?;
        let book_row = load_card(&conn, "Book")?.row_id;
        let plan = delete_plan(&conn, "Book")?;

        let attached = connection::run(
            root,
            Access::Owner,
            "create_connection_tree",
            &json!({"attached_to": "Book", "workspace": "agent"}),
        )?;
        assert_eq!(attached["tree"], "Book~1");

        let Err(error) = apply_delete_plan(&mut conn, plan) else {
            panic!("book deletion must refuse a subtree attached after preview");
        };
        let message = error.to_string();
        assert!(message.contains("cannot delete Tree `Book` while attached subtrees exist"), "{message}");
        assert!(message.contains("`Book~1` (agent, unlocked)"), "{message}");
        assert_eq!(load_card(&conn, "Book")?.row_id, book_row);
        Ok(())
    }
}
