//! Workspace style libraries and bindings to stable Card and Tree identities.

use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Write as _};

use crate::Workspace;
use crate::coord::{EdgeKind, TreeRole};

pub(crate) const TABLES: [&str; 3] = ["card_styles", "card_style_assignments", "tree_style_assignments"];

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS card_styles (
    style_id TEXT NOT NULL PRIMARY KEY,
    workspace TEXT NOT NULL CHECK (workspace IN ('human', 'agent')),
    name TEXT NOT NULL COLLATE NOCASE CHECK (length(name) BETWEEN 1 AND 64),
    fill TEXT CHECK (fill IS NULL OR (
        length(fill) = 7 AND substr(fill, 1, 1) = '#'
        AND substr(fill, 2) NOT GLOB '*[^0-9a-f]*')),
    edge TEXT CHECK (edge IS NULL OR (
        length(edge) = 7 AND substr(edge, 1, 1) = '#'
        AND substr(edge, 2) NOT GLOB '*[^0-9a-f]*')),
    svg TEXT CHECK (svg IS NULL OR length(CAST(svg AS BLOB)) BETWEEN 1 AND 4096),
    CHECK (fill IS NOT NULL OR edge IS NOT NULL OR svg IS NOT NULL),
    UNIQUE (workspace, name),
    UNIQUE (style_id, workspace)
);
CREATE UNIQUE INDEX IF NOT EXISTS card_identity_style_owner
    ON card_identity(card_id, owner_workspace);

CREATE TABLE IF NOT EXISTS card_style_assignments (
    card_id TEXT NOT NULL,
    workspace TEXT NOT NULL,
    style_id TEXT NOT NULL,
    PRIMARY KEY (card_id, style_id),
    FOREIGN KEY (card_id, workspace)
        REFERENCES card_identity(card_id, owner_workspace) ON DELETE CASCADE,
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS tree_style_assignments (
    tree_id TEXT NOT NULL PRIMARY KEY,
    workspace TEXT NOT NULL,
    style_id TEXT NOT NULL,
    FOREIGN KEY (tree_id, workspace)
        REFERENCES trees(tree_id, workspace) ON DELETE CASCADE,
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS card_style_users ON card_style_assignments(style_id, workspace);
CREATE INDEX IF NOT EXISTS tree_style_users ON tree_style_assignments(style_id, workspace);

CREATE TRIGGER IF NOT EXISTS card_style_assignments_live_insert
BEFORE INSERT ON card_style_assignments
BEGIN
    SELECT RAISE(ABORT, 'zt: cannot style a retired Card') WHERE NOT EXISTS (
        SELECT 1 FROM card_identity
        WHERE card_id = NEW.card_id AND owner_workspace = NEW.workspace AND status = 'live'
    );
END;
CREATE TRIGGER IF NOT EXISTS card_style_assignments_live_update
BEFORE UPDATE ON card_style_assignments
BEGIN
    SELECT RAISE(ABORT, 'zt: cannot style a retired Card') WHERE NOT EXISTS (
        SELECT 1 FROM card_identity
        WHERE card_id = NEW.card_id AND owner_workspace = NEW.workspace AND status = 'live'
    );
END;
CREATE TRIGGER IF NOT EXISTS card_style_assignments_surface_insert
BEFORE INSERT ON card_style_assignments
WHEN (SELECT svg FROM card_styles WHERE style_id = NEW.style_id AND workspace = NEW.workspace) IS NULL
BEGIN
    SELECT RAISE(ABORT, 'zt: a Card can have at most one surface style') WHERE EXISTS (
        SELECT 1 FROM card_style_assignments a
        JOIN card_styles s ON s.style_id = a.style_id AND s.workspace = a.workspace
        WHERE a.card_id = NEW.card_id AND a.workspace = NEW.workspace
          AND a.style_id <> NEW.style_id AND s.svg IS NULL
    );
END;
CREATE TRIGGER IF NOT EXISTS card_style_assignments_surface_update
BEFORE UPDATE ON card_style_assignments
WHEN (SELECT svg FROM card_styles WHERE style_id = NEW.style_id AND workspace = NEW.workspace) IS NULL
BEGIN
    SELECT RAISE(ABORT, 'zt: a Card can have at most one surface style') WHERE EXISTS (
        SELECT 1 FROM card_style_assignments a
        JOIN card_styles s ON s.style_id = a.style_id AND s.workspace = a.workspace
        WHERE a.card_id = NEW.card_id AND a.workspace = NEW.workspace AND s.svg IS NULL
          AND NOT (a.card_id = OLD.card_id AND a.style_id = OLD.style_id)
          AND NOT (a.card_id = NEW.card_id AND a.style_id = NEW.style_id)
    );
END;
CREATE TRIGGER IF NOT EXISTS card_styles_surface_update_conflict
BEFORE UPDATE OF svg ON card_styles WHEN OLD.svg IS NOT NULL AND NEW.svg IS NULL
BEGIN
    SELECT RAISE(ABORT, 'zt: removing SVG would give a Card two surface styles') WHERE EXISTS (
        SELECT 1 FROM card_style_assignments a
        JOIN card_style_assignments b ON b.card_id = a.card_id AND b.workspace = a.workspace
                                      AND b.style_id <> a.style_id
        JOIN card_styles sb ON sb.style_id = b.style_id AND sb.workspace = b.workspace
        WHERE a.style_id = OLD.style_id AND a.workspace = OLD.workspace AND sb.svg IS NULL
    );
END;
CREATE TRIGGER IF NOT EXISTS card_style_retire_cleanup
AFTER UPDATE OF status ON card_identity WHEN OLD.status = 'live' AND NEW.status = 'retired'
BEGIN
    DELETE FROM card_style_assignments WHERE card_id = NEW.card_id;
    -- Advance appearance_writes without double-bumping archive_revision (so retired_at_rev stays exact).
    INSERT INTO metadata(key, value)
    SELECT 'appearance_writes', '1'
    WHERE changes() > 0
    ON CONFLICT(key) DO UPDATE SET value = CAST(CAST(value AS INTEGER) + 1 AS TEXT);
END;
";

pub(crate) fn ensure_schema(conn: &Connection) -> Result<()> {
    let old_cleanup: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'trigger'
         AND name = 'card_style_retire_cleanup'
         AND (instr(sql, 'appearance_writes') = 0 OR instr(sql, 'archive_revision') > 0))",
        [],
        |row| row.get(0),
    )?;
    if old_cleanup {
        conn.execute_batch("DROP TRIGGER card_style_retire_cleanup;")?;
    }
    Ok(conn.execute_batch(SCHEMA)?)
}

pub(crate) fn verify_tables_exist(conn: &Connection) -> Result<()> {
    for table in TABLES {
        ensure!(
            crate::coord::table_exists(conn, table)?,
            "coordinate storage integrity error: missing the {table} table"
        );
    }
    Ok(())
}

pub(crate) fn verify_tables_and_keys(conn: &Connection) -> Result<()> {
    verify_tables_exist(conn)?;
    let mut stmt = conn.prepare(
        "SELECT name FROM pragma_table_info('card_style_assignments') WHERE pk > 0 ORDER BY pk",
    )?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ensure!(
        columns == ["card_id", "style_id"],
        "coordinate storage integrity error: generations 4 and 5 require a (card_id, style_id) primary key on card_style_assignments"
    );
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct SurfaceStyleConflict {
    pub(crate) message: String,
    pub(crate) count: usize,
    pub(crate) examples: Vec<Value>,
}

impl fmt::Display for SurfaceStyleConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SurfaceStyleConflict {}

impl SurfaceStyleConflict {
    pub(crate) fn value(&self) -> Value {
        json!({
            "error": "surface_style_conflict",
            "code": "surface_style_conflict",
            "message": self.message,
            "count": self.count,
            "examples": self.examples,
        })
    }
}

#[derive(Debug)]
pub(crate) struct CardStyle {
    pub(crate) style_id: String,
    pub(crate) workspace: String,
    pub(crate) name: String,
    pub(crate) fill: Option<String>,
    pub(crate) edge: Option<String>,
    pub(crate) svg: Option<String>,
}

impl CardStyle {
    pub(crate) fn value(&self) -> Value {
        json!({
            "style_id": self.style_id,
            "workspace": self.workspace,
            "name": self.name,
            "fill": self.fill,
            "edge": self.edge,
            "svg": self.svg,
        })
    }
}

#[derive(Debug)]
pub(crate) struct StyleSummary {
    style: CardStyle,
    pub(crate) card_count: u64,
    pub(crate) tree_count: u64,
}

impl StyleSummary {
    pub(crate) fn value(&self) -> Value {
        let mut value = self.style.value();
        value["card_count"] = json!(self.card_count);
        value["tree_count"] = json!(self.tree_count);
        value
    }
}

pub(crate) struct StyleFields {
    pub(crate) name: String,
    pub(crate) fill: Option<String>,
    pub(crate) edge: Option<String>,
    pub(crate) svg: Option<String>,
}

impl StyleFields {
    pub(crate) fn from_args(args: &Value) -> Result<Self> {
        Ok(Self {
            name: crate::ops::string_arg(args, "name")?,
            fill: optional_arg(args, "fill")?.map(str::to_owned),
            edge: optional_arg(args, "edge")?.map(str::to_owned),
            svg: optional_arg(args, "svg")?.map(str::to_owned),
        })
    }

    fn normalized(self, style_id: String, workspace: Workspace) -> Result<CardStyle> {
        ensure!(
            self.fill.is_some() || self.edge.is_some() || self.svg.is_some(),
            "a style needs a fill, edge, or SVG"
        );
        Ok(CardStyle {
            style_id,
            workspace: workspace.id().to_string(),
            name: normalize_name(&self.name)?,
            fill: self.fill.as_deref().map(normalize_hex_color).transpose()?,
            edge: self.edge.as_deref().map(normalize_hex_color).transpose()?,
            svg: self.svg.as_deref().map(sanitize_svg).transpose()?,
        })
    }
}

pub(crate) fn optional_arg<'a>(args: &'a Value, name: &str) -> Result<Option<&'a str>> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value)),
        Some(_) => bail!("argument `{name}` must be a string or null"),
    }
}

const STYLE_COLUMNS: &str = "style_id, workspace, name, fill, edge, svg";
const STYLE_COUNTS: &str = "
    (SELECT COUNT(*) FROM card_style_assignments c
      WHERE c.style_id = s.style_id AND c.workspace = s.workspace),
    (SELECT COUNT(*) FROM tree_style_assignments t
      WHERE t.style_id = s.style_id AND t.workspace = s.workspace)";

fn style_from_row(row: &Row<'_>) -> rusqlite::Result<CardStyle> {
    Ok(CardStyle {
        style_id: row.get(0)?,
        workspace: row.get(1)?,
        name: row.get(2)?,
        fill: row.get(3)?,
        edge: row.get(4)?,
        svg: row.get(5)?,
    })
}

fn has_style_schema(conn: &Connection) -> Result<bool> {
    Ok(matches!(
        crate::coord::schema_version(conn)?.as_deref(),
        Some("3" | "4" | "5" | crate::coord::SCHEMA_VERSION)
    ))
}

pub(crate) fn list_styles(
    conn: &Connection,
    workspace: Option<Workspace>,
) -> Result<Vec<StyleSummary>> {
    if !has_style_schema(conn)? {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {STYLE_COLUMNS}, {STYLE_COUNTS} FROM card_styles s
         WHERE ?1 IS NULL OR s.workspace = ?1 ORDER BY s.workspace, s.name, s.style_id"
    ))?;
    let rows = stmt.query_map([workspace.map(Workspace::id)], |row| {
        Ok(StyleSummary {
            style: style_from_row(row)?,
            card_count: row.get(6)?,
            tree_count: row.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn style_workspace(conn: &Connection, style_id: &str) -> Result<Option<Workspace>> {
    Ok(conn
        .query_row("SELECT workspace FROM card_styles WHERE style_id = ?1", [style_id], |row| {
            Ok(Workspace::from_stored(&row.get::<_, String>(0)?))
        })
        .optional()?)
}

pub(crate) fn create_style(
    conn: &Connection,
    workspace: Workspace,
    fields: StyleFields,
) -> Result<CardStyle> {
    let style = fields.normalized(crate::coord::new_uuid()?, workspace)?;
    conn.execute(
        &format!("INSERT INTO card_styles ({STYLE_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"),
        params![style.style_id, style.workspace, style.name, style.fill, style.edge, style.svg],
    )?;
    Ok(style)
}

pub(crate) fn update_style(
    conn: &Connection,
    style_id: &str,
    workspace: Workspace,
    fields: StyleFields,
) -> Result<(CardStyle, bool)> {
    ensure!(
        style_workspace(conn, style_id)? == Some(workspace),
        "style `{style_id}` does not exist in the {workspace} Workspace"
    );
    let style = fields.normalized(style_id.to_string(), workspace)?;
    if style.svg.is_none() {
        let conflicts = "FROM card_style_assignments a
             JOIN card_identity i ON i.card_id = a.card_id AND i.status = 'live'
             JOIN card_style_assignments b ON b.card_id = a.card_id AND b.workspace = a.workspace
                                           AND b.style_id <> a.style_id
             JOIN card_styles sb ON sb.style_id = b.style_id AND sb.workspace = b.workspace
             WHERE a.style_id = ?1 AND a.workspace = ?2 AND sb.svg IS NULL";
        let count: usize = conn.query_row(
            &format!("SELECT COUNT(DISTINCT a.card_id) {conflicts}"),
            params![style_id, workspace.id()],
            |row| row.get(0),
        )?;
        if count > 0 {
            let mut stmt = conn.prepare(&format!(
                "SELECT i.last_address, sb.name {conflicts} ORDER BY i.last_address, sb.style_id LIMIT 5"
            ))?;
            let examples = stmt
                .query_map(params![style_id, workspace.id()], surface_conflict_example)?
                .collect::<rusqlite::Result<_>>()?;
            return Err(SurfaceStyleConflict {
                message: format!(
                    "Removing SVG from style `{}` would give Cards two surface styles ({count} affected)",
                    style.name
                ),
                count,
                examples,
            }
            .into());
        }
    }
    let changed = conn.execute(
        "UPDATE card_styles SET name = ?2, fill = ?3, edge = ?4, svg = ?5
         WHERE style_id = ?1 AND (name COLLATE BINARY IS NOT ?2 OR fill IS NOT ?3
                                  OR edge IS NOT ?4 OR svg IS NOT ?5)",
        params![style.style_id, style.name, style.fill, style.edge, style.svg],
    )? != 0;
    Ok((style, changed))
}

pub(crate) fn delete_style(conn: &Connection, style_id: &str) -> Result<(u64, u64)> {
    let counts = conn.query_row(
        &format!("SELECT {STYLE_COUNTS} FROM card_styles s WHERE s.style_id = ?1"),
        [style_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?.unwrap_or_default();
    conn.execute("DELETE FROM card_styles WHERE style_id = ?1", [style_id])?;
    Ok(counts)
}

fn surface_conflict_example(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "address": row.get::<_, String>(0)?,
        "conflicting_style": row.get::<_, String>(1)?,
    }))
}

fn assignment_style_has_svg(conn: &Connection, workspace: Workspace, style_id: &str) -> Result<bool> {
    let (owner, has_svg) = conn
        .query_row(
            "SELECT workspace, svg IS NOT NULL FROM card_styles WHERE style_id = ?1",
            [style_id],
            |row| Ok((Workspace::from_stored(&row.get::<_, String>(0)?), row.get(1)?)),
        )
        .optional()?
        .with_context(|| format!("style `{style_id}` does not exist"))?;
    ensure!(
        owner == workspace,
        "style `{style_id}` belongs to the {owner} workspace, expected {workspace}"
    );
    Ok(has_svg)
}

pub(crate) fn card_style_ids_for_card(conn: &Connection, card_id: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT style_id FROM card_style_assignments WHERE card_id = ?1 ORDER BY style_id",
    )?;
    let ids = stmt.query_map([card_id], |row| row.get(0))?;
    Ok(ids.collect::<rusqlite::Result<_>>()?)
}

fn insert_card_style(
    conn: &Connection,
    card_id: &str,
    workspace: Workspace,
    style_id: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO card_style_assignments (card_id, workspace, style_id) VALUES (?1, ?2, ?3)",
        params![card_id, workspace.id(), style_id],
    )?;
    Ok(())
}

pub(crate) fn add_card_style(
    conn: &Connection,
    card_id: &str,
    workspace: Workspace,
    style_id: &str,
) -> Result<(Vec<String>, bool)> {
    let has_svg = assignment_style_has_svg(conn, workspace, style_id)?;
    let ids = card_style_ids_for_card(conn, card_id)?;
    if ids.iter().any(|id| id == style_id) {
        return Ok((ids, false));
    }
    if !has_svg && let Some(example) = conn
        .query_row(
            "SELECT i.last_address, s.name FROM card_style_assignments a
             JOIN card_styles s ON s.style_id = a.style_id AND s.workspace = a.workspace
             JOIN card_identity i ON i.card_id = a.card_id
             WHERE a.card_id = ?1 AND a.workspace = ?2 AND a.style_id <> ?3 AND s.svg IS NULL
             ORDER BY a.style_id LIMIT 1",
            params![card_id, workspace.id(), style_id],
            surface_conflict_example,
        )
        .optional()?
    {
        return Err(SurfaceStyleConflict {
            message: "A Card can have at most one surface style".to_string(),
            count: 1,
            examples: vec![example],
        }
        .into());
    }
    insert_card_style(conn, card_id, workspace, style_id)?;
    Ok((card_style_ids_for_card(conn, card_id)?, true))
}

pub(crate) fn remove_card_style(
    conn: &Connection,
    card_id: &str,
    style_id: &str,
) -> Result<(Vec<String>, bool)> {
    let rows = conn.execute(
        "DELETE FROM card_style_assignments WHERE card_id = ?1 AND style_id = ?2",
        params![card_id, style_id],
    )?;
    Ok((card_style_ids_for_card(conn, card_id)?, rows != 0))
}

pub(crate) fn set_card_surface(
    conn: &Connection,
    card_id: &str,
    workspace: Workspace,
    style_id: Option<&str>,
) -> Result<(Vec<String>, bool)> {
    if let Some(id) = style_id && assignment_style_has_svg(conn, workspace, id)? {
        bail!("not_a_surface_style: style `{id}` has an SVG icon and cannot be used as a Card surface");
    }
    let mut stmt = conn.prepare_cached(
        "SELECT a.style_id FROM card_style_assignments a
         JOIN card_styles s ON s.style_id = a.style_id AND s.workspace = a.workspace
         WHERE a.card_id = ?1 AND s.svg IS NULL",
    )?;
    let current = stmt
        .query_map([card_id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if current.iter().map(String::as_str).eq(style_id) {
        return Ok((card_style_ids_for_card(conn, card_id)?, false));
    }
    conn.execute(
        "DELETE FROM card_style_assignments WHERE card_id = ?1 AND style_id IN (
             SELECT style_id FROM card_styles WHERE workspace = ?2 AND svg IS NULL
         )",
        params![card_id, workspace.id()],
    )?;
    if let Some(id) = style_id {
        insert_card_style(conn, card_id, workspace, id)?;
    }
    Ok((card_style_ids_for_card(conn, card_id)?, true))
}

pub(crate) fn set_tree_style(
    conn: &Connection,
    tree_id: &str,
    workspace: Workspace,
    style_id: Option<&str>,
) -> Result<bool> {
    let rows = if let Some(style_id) = style_id {
        assignment_style_has_svg(conn, workspace, style_id)?;
        conn.execute(
            "INSERT INTO tree_style_assignments (tree_id, workspace, style_id) VALUES (?1, ?2, ?3)
             ON CONFLICT(tree_id) DO UPDATE SET style_id = excluded.style_id
             WHERE tree_style_assignments.style_id <> excluded.style_id",
            params![tree_id, workspace.id(), style_id],
        )?
    } else {
        conn.execute("DELETE FROM tree_style_assignments WHERE tree_id = ?1", [tree_id])?
    };
    Ok(rows != 0)
}

#[derive(Default)]
pub(crate) struct ArchiveStyles {
    pub(crate) styles: BTreeMap<String, CardStyle>,
    pub(crate) card_styles: BTreeMap<String, Vec<String>>,
    pub(crate) tree_styles: BTreeMap<String, String>,
}

impl ArchiveStyles {
    pub(crate) fn card_styles_value(&self) -> Value {
        Value::Object(
            self.card_styles
                .iter()
                .filter(|(_, style_ids)| !style_ids.is_empty())
                .map(|(card_id, style_ids)| (card_id.clone(), json!(style_ids)))
                .collect(),
        )
    }

    pub(crate) fn tree_styles_value(&self) -> Value {
        json!(self.tree_styles)
    }

    pub(crate) fn card_style_ids(&self, card_id: &str) -> &[String] {
        self.card_styles.get(card_id).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn card_styles(&self, card_id: &str) -> Vec<&CardStyle> {
        self.card_style_ids(card_id)
            .iter()
            .filter_map(|id| self.styles.get(id))
            .collect()
    }

    pub(crate) fn tree_style(&self, tree_id: &str) -> Option<&CardStyle> {
        self.styles.get(self.tree_styles.get(tree_id)?)
    }

    pub(crate) fn decorate_card(&self, value: &mut Value, filing: Option<&CardFiling>) {
        value["style_ids"] = json!(filing
            .map(|home| self.card_style_ids(&home.card_id))
            .unwrap_or(&[]));
        value["tree_style_id"] = json!(filing
            .and_then(|home| self.tree_style(&home.tree_id))
            .map(|style| &style.style_id));
        Self::decorate_filing(value, filing);
    }

    pub(crate) fn decorate_station(&self, value: &mut Value, filing: Option<&CardFiling>) {
        self.decorate_card(value, filing);
    }

    fn decorate_filing(value: &mut Value, filing: Option<&CardFiling>) {
        value["home_tree_id"] = json!(filing.map(|home| &home.tree_id));
        value["home_tree_key"] = json!(filing.map(|home| &home.tree_key));
        value["home_role"] = json!(filing.map(|home| home.role.id()));
        value["home_hue"] = json!(filing.map(|home| tree_hue(&home.tree_id, home.role)));
    }

    pub(crate) fn collect_styles(
        &self,
        dictionary: &mut serde_json::Map<String, Value>,
        value: &Value,
    ) {
        include_styles(dictionary, value);
        for id in value["style_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .chain(value["tree_style_id"].as_str())
        {
            if let Some(style) = self.styles.get(id) {
                dictionary.entry(id).or_insert_with(|| style.value());
            }
        }
    }
}

/// Collect the full definitions already projected in a response, once per style ID.
pub(crate) fn include_styles(dictionary: &mut serde_json::Map<String, Value>, value: &Value) {
    for field in ["style", "tree_style"] {
        let style = &value[field];
        if let Some(id) = style["style_id"].as_str() {
            dictionary.entry(id).or_insert_with(|| style.clone());
        }
    }
}

/// A live Card's stable identity and the tree of its Filing Coordinate.
pub(crate) struct CardFiling {
    pub(crate) card_id: String,
    pub(crate) tree_id: String,
    pub(crate) tree_key: String,
    pub(crate) role: TreeRole,
    pub(crate) workspace: Workspace,
    pub(crate) filing_coord_id: String,
    pub(crate) parent_coord_id: Option<String>,
    pub(crate) filing_edge: EdgeKind,
}

pub(crate) fn read_filings(
    conn: &Connection,
    rows: Option<&[i64]>,
) -> Result<BTreeMap<i64, CardFiling>> {
    if !crate::coord::installed(conn) || rows.is_some_and(|rows| rows.is_empty()) {
        return Ok(BTreeMap::new());
    }
    let sql = "SELECT i.card_row, i.card_id, t.tree_id, t.public_key, t.role, t.workspace,
                      f.coord_id, f.parent_coord_id, f.edge
               FROM card_identity i JOIN coordinates f ON f.coord_id = i.filing_coord_id
               JOIN trees t ON t.tree_id = f.tree_id WHERE i.status = 'live'";
    let project = |row: &Row<'_>| -> rusqlite::Result<(i64, CardFiling)> {
        Ok((
            row.get(0)?,
            CardFiling {
                card_id: row.get(1)?,
                tree_id: row.get(2)?,
                tree_key: row.get(3)?,
                role: TreeRole::from_stored(&row.get::<_, String>(4)?),
                workspace: Workspace::from_stored(&row.get::<_, String>(5)?),
                filing_coord_id: row.get(6)?,
                parent_coord_id: row.get(7)?,
                filing_edge: EdgeKind::from_stored(&row.get::<_, String>(8)?),
            },
        ))
    };
    let filings = if let Some(rows) = rows {
        conn.prepare_cached(&format!("{sql} AND i.card_row IN (SELECT value FROM json_each(?1))"))?
            .query_map([serde_json::to_string(rows)?], project)?
            .collect::<rusqlite::Result<_>>()?
    } else {
        conn.prepare_cached(sql)?
            .query_map([], project)?
            .collect::<rusqlite::Result<_>>()?
    };
    Ok(filings)
}

/// For Connection trees, maps `coord_id -> (parent_coord_id, tree_id, filing_card_row)`.
pub(crate) fn read_connection_coord_parents(
    conn: &Connection,
) -> Result<HashMap<String, (Option<String>, String, Option<i64>)>> {
    if !crate::coord::installed(conn) {
        return Ok(HashMap::new());
    }
    let mut query = conn.prepare_cached(
        "SELECT c.coord_id, c.parent_coord_id, c.tree_id,
                CASE WHEN i.status = 'live' AND i.filing_coord_id = c.coord_id THEN i.card_row ELSE NULL END
         FROM coordinates AS c
         JOIN trees AS t ON t.tree_id = c.tree_id
         LEFT JOIN card_identity AS i ON i.card_id = c.card_id
         WHERE t.role = 'connection'",
    )?;
    let parents = query
        .query_map([], |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?, row.get(3)?)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(parents)
}

/// Resolve a style target to its live identity, including a station bookmark or Card UUID.
pub(crate) fn resolve_card(conn: &Connection, target: &str) -> Result<Option<crate::coord::Identity>> {
    use crate::coord;
    if coord::is_uuid(target) && let Some(identity) = coord::identity(conn, target)? {
        return Ok(identity.live.then_some(identity));
    }
    let id = if let Some(id) = coord::place_bookmark(target) {
        coord::coordinate(conn, id)?.map(|row| row.card_id)
    } else if let Some(address) = coord::canonical(conn, target)? {
        Some(coord::card_id_of(conn, &address)?)
    } else {
        None
    };
    let identity = id.as_deref()
        .map(|id| coord::identity(conn, id))
        .transpose()?
        .flatten();
    Ok(identity.filter(|identity| identity.live))
}

/// Dump rows preserve the side-table values, including unused definitions and binding owners.
pub(crate) fn dump_export(conn: &Connection) -> Result<Value> {
    let styles = read_archive_styles(conn)?;
    let binding = |key: &str, id: &str, style_id: &str| -> Result<Value> {
        let style = styles.styles.get(style_id).context("binding names an unknown style")?;
        let mut row = json!({"style_id": style_id, "workspace": style.workspace});
        row[key] = json!(id);
        Ok(row)
    };
    let card_styles = styles
        .card_styles
        .iter()
        .flat_map(|(card_id, ids)| ids.iter().map(move |id| (card_id, id)))
        .map(|(card_id, id)| binding("card_id", card_id, id))
        .collect::<Result<Vec<_>>>()?;
    let tree_styles = styles
        .tree_styles
        .iter()
        .map(|(tree_id, id)| binding("tree_id", tree_id, id))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({
        "styles": styles.styles.values().map(CardStyle::value).collect::<Vec<_>>(),
        "card_styles": card_styles,
        "tree_styles": tree_styles,
    }))
}

/// Read the palette and bindings in three bulk queries in the caller's read transaction.
pub(crate) fn read_archive_styles(conn: &Connection) -> Result<ArchiveStyles> {
    if !has_style_schema(conn)? {
        return Ok(ArchiveStyles::default());
    }
    let mut stmt = conn.prepare_cached(&format!("SELECT {STYLE_COLUMNS} FROM card_styles"))?;
    let styles = stmt
        .query_map([], |row| {
            let style = style_from_row(row)?;
            Ok((style.style_id.clone(), style))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare_cached(
        "SELECT card_id, style_id FROM card_style_assignments ORDER BY card_id, style_id",
    )?;
    let mut card_styles = BTreeMap::<String, Vec<String>>::new();
    for assignment in stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))? {
        let (card_id, style_id) = assignment?;
        card_styles.entry(card_id).or_default().push(style_id);
    }
    let mut stmt = conn.prepare_cached("SELECT tree_id, style_id FROM tree_style_assignments")?;
    let tree_styles = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ArchiveStyles {
        styles,
        card_styles,
        tree_styles,
    })
}

pub(crate) fn card_style_names(conn: &Connection, row_id: i64) -> Result<Vec<String>> {
    if !has_style_schema(conn)? {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT s.name FROM card_identity i
         JOIN card_style_assignments a ON a.card_id = i.card_id
         JOIN card_styles s ON s.style_id = a.style_id AND s.workspace = a.workspace
         WHERE i.card_row = ?1 AND i.status = 'live'
         ORDER BY s.name COLLATE NOCASE, s.style_id",
    )?;
    let names = stmt.query_map([row_id], |row| row.get(0))?;
    Ok(names.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn tree_hue(tree_id: &str, role: TreeRole) -> u16 {
    const OWN_HUE: u16 = 36;
    const PALETTE: [u16; 9] = [112, 140, 164, 190, 214, 280, 300, 328, 354];
    if role == TreeRole::Connection {
        return OWN_HUE;
    }
    let hash = tree_id.bytes().fold(0x811c9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte.to_ascii_lowercase())).wrapping_mul(0x01000193)
    });
    PALETTE[(hash % PALETTE.len() as u32) as usize]
}

pub(crate) fn normalize_name(raw: &str) -> Result<String> {
    ensure!(
        !raw.chars().any(char::is_control),
        "a style name cannot contain control characters"
    );
    let name = raw.trim();
    ensure!((1..=64).contains(&name.chars().count()), "a style name needs 1–64 characters");
    Ok(name.to_string())
}

pub(crate) fn normalize_hex_color(raw: &str) -> Result<String> {
    ensure!(
        raw.strip_prefix('#')
            .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())),
        "a style color must be #RRGGBB"
    );
    Ok(raw.to_ascii_lowercase())
}

fn svg_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n')
}

struct Cursor<'a>(&'a str);

impl<'a> Cursor<'a> {
    fn eat(&mut self, prefix: &str) -> bool {
        if let Some(rest) = self.0.strip_prefix(prefix) {
            self.0 = rest;
            return true;
        }
        false
    }

    fn space(&mut self) -> bool {
        let len = self.0.len();
        self.0 = self.0.trim_start_matches(svg_space);
        self.0.len() != len
    }

    fn take_while(&mut self, predicate: impl Fn(char) -> bool) -> &'a str {
        let end = self.0.find(|ch| !predicate(ch)).unwrap_or(self.0.len());
        let (taken, rest) = self.0.split_at(end);
        self.0 = rest;
        taken
    }

    fn name(&mut self) -> &'a str {
        self.take_while(|ch| ch.is_ascii_alphanumeric() || ch == '-')
    }

    fn peek(&self) -> Option<u8> {
        self.0.as_bytes().first().copied()
    }

    fn separator(&mut self) {
        self.space();
        if self.eat(",") {
            self.space();
        }
    }

    fn number(&mut self) -> Result<f64> {
        let start = self.0;
        if !self.eat("+") {
            self.eat("-");
        }
        let whole = self.take_while(|ch| ch.is_ascii_digit());
        let fraction = if self.eat(".") {
            self.take_while(|ch| ch.is_ascii_digit())
        } else {
            ""
        };
        ensure!(!whole.is_empty() || !fraction.is_empty(), "expected an SVG number");
        if self.eat("e") || self.eat("E") {
            if !self.eat("+") {
                self.eat("-");
            }
            ensure!(!self.take_while(|ch| ch.is_ascii_digit()).is_empty(), "invalid SVG number exponent");
        }
        let value: f64 = start[..start.len() - self.0.len()].parse()?;
        ensure!(value.is_finite(), "SVG numbers must be finite");
        Ok(value)
    }

    fn open_tag(&mut self) -> Result<(&'a str, BTreeMap<&'a str, &'a str>, bool)> {
        ensure!(self.eat("<"), "expected an SVG element");
        let tag = self.name();
        ensure!(!tag.is_empty(), "expected an SVG element name");
        let mut attrs = BTreeMap::new();
        loop {
            let separated = self.space();
            if self.eat("/>") {
                return Ok((tag, attrs, true));
            }
            if self.eat(">") {
                return Ok((tag, attrs, false));
            }
            ensure!(separated, "SVG attributes must be separated by whitespace");
            let name = self.name();
            ensure!(!name.is_empty(), "expected an SVG attribute name");
            self.space();
            ensure!(self.eat("="), "expected `=` after SVG attribute `{name}`");
            self.space();
            let quote = if self.eat("\"") {
                '"'
            } else if self.eat("'") {
                '\''
            } else {
                bail!("SVG attribute `{name}` must be quoted");
            };
            let end = self.0.find(quote).context("unclosed SVG attribute")?;
            let value = &self.0[..end];
            ensure!(!value.contains(['<', '&']), "invalid character in SVG attribute `{name}`");
            self.0 = &self.0[end + 1..];
            ensure!(attrs.insert(name, value).is_none(), "duplicate SVG attribute `{name}`");
        }
    }

    fn close_tag(&mut self, tag: &str) -> Result<()> {
        ensure!(self.eat("</") && self.name() == tag, "expected closing </{tag}>");
        self.space();
        ensure!(self.eat(">"), "invalid closing </{tag}>");
        Ok(())
    }
}

fn number_text(value: f64) -> String {
    if value == 0.0 {
        "0".to_string()
    } else if (1e-6..1e9).contains(&value.abs()) {
        value.to_string()
    } else {
        format!("{value:e}")
    }
}

fn number_list(raw: &str) -> Result<Vec<f64>> {
    let mut cursor = Cursor(raw);
    cursor.space();
    let mut values = vec![cursor.number()?];
    loop {
        let spaced = cursor.space();
        if cursor.0.is_empty() {
            break;
        }
        // SVG number lists, unlike path operands, require comma or whitespace separators.
        let comma = cursor.eat(",");
        ensure!(spaced || comma,
            "SVG list numbers must be separated by whitespace or a comma");
        cursor.space();
        values.push(cursor.number()?);
    }
    Ok(values)
}

fn number_list_text(values: &[f64]) -> String {
    values.iter().copied().map(number_text).collect::<Vec<_>>().join(" ")
}

/// Tokenize each segment, including implicit repeats and compact arc flags.
fn path_data(raw: &str) -> Result<String> {
    let mut cursor = Cursor(raw);
    cursor.space();
    ensure!(matches!(cursor.peek(), Some(b'M' | b'm')), "SVG path must begin with M or m");
    let mut output = String::new();
    let mut repeat = None;
    let mut count = 0;
    while let Some(next) = cursor.peek() {
        let explicit = next.is_ascii_alphabetic();
        let command = if explicit {
            cursor.0 = &cursor.0[1..];
            cursor.space();
            next
        } else {
            repeat.context("SVG path needs a command after closepath")?
        };
        let kind = command.to_ascii_uppercase();
        let arity = match kind {
            b'M' | b'L' | b'T' => 2,
            b'H' | b'V' => 1,
            b'C' => 6,
            b'S' | b'Q' => 4,
            b'A' => 7,
            b'Z' => 0,
            _ => bail!("unknown SVG path command `{}`", char::from(command)),
        };
        count += 1;
        ensure!(count <= 256, "SVG path exceeds 256 commands");
        if count > 1 {
            output.push(' ');
        }
        output.push(char::from(command));
        for index in 0..arity {
            if index != 0 || !explicit {
                cursor.separator();
            }
            let value = if kind == b'A' && matches!(index, 3 | 4) {
                if cursor.eat("0") {
                    0.0
                } else if cursor.eat("1") {
                    1.0
                } else {
                    bail!("SVG arc flags must be 0 or 1");
                }
            } else {
                cursor.number()?
            };
            ensure!(kind != b'A' || index >= 2 || value >= 0.0, "SVG arc radii must be nonnegative");
            output.push(' ');
            output.push_str(&number_text(value));
        }
        repeat = match command {
            b'M' => Some(b'L'),
            b'm' => Some(b'l'),
            b'Z' | b'z' => None,
            _ => Some(command),
        };
        cursor.space();
    }
    Ok(output)
}

fn paint(raw: &str) -> Result<&'static str> {
    // CSS named colors are simple literals. No functions, references or context paint.
    const COLORS: &str = "aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond
        blue blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk
        crimson cyan darkblue darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta
        darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray
        darkslategrey darkturquoise darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue firebrick
        floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray green greenyellow grey
        honeydew hotpink indianred indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon
        lightblue lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink
        lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow
        lime limegreen linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple
        mediumseagreen mediumslateblue mediumspringgreen mediumturquoise mediumvioletred midnightblue
        mintcream mistyrose moccasin navajowhite navy oldlace olive olivedrab orange orangered orchid
        palegoldenrod palegreen paleturquoise palevioletred papayawhip peachpuff peru pink plum
        powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen
        seashell sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal
        thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen";
    let value = raw.trim_matches(svg_space);
    if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("transparent") {
        return Ok("none");
    }
    if value.eq_ignore_ascii_case("currentColor")
        || value.strip_prefix('#').is_some_and(|hex| {
            matches!(hex.len(), 3 | 6) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        || COLORS.split_ascii_whitespace().any(|color| color.eq_ignore_ascii_case(value))
    {
        return Ok("currentColor");
    }
    bail!("SVG paint must be none, currentColor, or a simple color")
}

fn numeric_attr(name: &str, value: &str) -> Result<String> {
    let mut cursor = Cursor(value.trim_matches(svg_space));
    let number = cursor.number()?;
    ensure!(cursor.0.is_empty(), "SVG attribute `{name}` needs one number");
    match name {
        "opacity" => ensure!((0.0..=1.0).contains(&number), "SVG opacity must be between 0 and 1"),
        "r" | "rx" | "ry" | "width" | "height" | "stroke-width" => {
            ensure!(number >= 0.0, "SVG attribute `{name}` must be nonnegative");
        }
        _ => {}
    }
    Ok(number_text(number))
}

fn primitive_attr(name: &str, raw: &str, geometry: &[&str]) -> Result<String> {
    let value = raw.trim_matches(svg_space);
    match name {
        "fill" | "stroke" => Ok(paint(value)?.to_string()),
        "fill-rule" if matches!(value, "nonzero" | "evenodd") => Ok(value.to_string()),
        "stroke-linecap" if matches!(value, "butt" | "round" | "square") => Ok(value.to_string()),
        "stroke-linejoin" if matches!(value, "miter" | "round" | "bevel") => Ok(value.to_string()),
        "opacity" | "stroke-width" => numeric_attr(name, value),
        "d" if geometry.contains(&name) => path_data(value),
        "points" if geometry.contains(&name) => {
            let values = number_list(value)?;
            ensure!(
                values.len() >= 4 && values.len() % 2 == 0,
                "SVG points need at least two coordinate pairs"
            );
            Ok(number_list_text(&values))
        }
        _ if geometry.contains(&name) => numeric_attr(name, value),
        _ => bail!("invalid or unsupported SVG attribute `{name}`"),
    }
}

/// Parse an allowlisted SVG icon and emit only canonical geometric markup.
pub(crate) fn sanitize_svg(raw: &str) -> Result<String> {
    const SVG_NS: &str = "http://www.w3.org/2000/svg";
    const OUTPUT_MAX: usize = 4096;
    ensure!(raw.len() <= 16 * 1024, "SVG input exceeds 16 KiB");
    let mut cursor = Cursor(raw);
    cursor.space();
    let (root, mut attrs, empty) = cursor.open_tag()?;
    ensure!(root == "svg", "SVG icon needs an <svg> root");
    let view_box = attrs.remove("viewBox").context("provide a viewBox on the <svg> root")?;
    let view_box = number_list(view_box).context("invalid SVG viewBox")?;
    ensure!(view_box.len() == 4 && view_box[2] > 0.0 && view_box[3] > 0.0,
        "SVG viewBox needs four finite numbers and positive width and height");
    let root_paint = attrs.contains_key("fill") || attrs.contains_key("stroke");
    let mut output = format!("<svg viewBox=\"{}\"", number_list_text(&view_box));
    for (name, value) in attrs {
        match name {
            "xmlns" if value == SVG_NS => {}
            "width" | "height" => {
                let value = value.trim_matches(svg_space);
                numeric_attr(name, value.strip_suffix("px").unwrap_or(value))?;
            }
            _ => {
                let value = primitive_attr(name, value, &[])?;
                let _ = write!(output, " {name}=\"{value}\"");
            }
        }
    }
    ensure!(!empty, "SVG icon needs at least one primitive");
    output.push('>');
    let mut count = 0;
    cursor.space();
    while !cursor.0.starts_with("</") {
        count += 1;
        ensure!(count <= 16, "SVG icon exceeds 16 primitives");
        let (tag, mut attrs, empty) = cursor.open_tag()?;
        let geometry: &[&str] = match tag {
            "path" => &["d"],
            "circle" => &["cx", "cy", "r"],
            "rect" => &["x", "y", "width", "height", "rx", "ry"],
            "line" => &["x1", "y1", "x2", "y2"],
            "polyline" | "polygon" => &["points"],
            _ => bail!("unsupported SVG element <{tag}>"),
        };
        for required in ["d", "points"] {
            ensure!(!geometry.contains(&required) || attrs.contains_key(required),
                "SVG element <{tag}> needs `{required}`");
        }
        if !empty {
            cursor.space();
            cursor.close_tag(tag)?;
        }
        if !root_paint && !attrs.contains_key("stroke") {
            attrs.entry("fill").or_insert("currentColor");
        }
        let _ = write!(output, "<{tag}");
        for (name, raw) in attrs {
            let value = primitive_attr(name, raw, geometry)?;
            let _ = write!(output, " {name}=\"{value}\"");
        }
        output.push_str("/>");
        ensure!(output.len() + "</svg>".len() <= OUTPUT_MAX, "sanitized SVG exceeds 4 KiB");
        cursor.space();
    }
    ensure!(count > 0, "SVG icon needs at least one primitive");
    cursor.close_tag("svg")?;
    cursor.space();
    ensure!(cursor.0.is_empty(), "unexpected content after </svg>");
    output.push_str("</svg>");
    Ok(output)
}
