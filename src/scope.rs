//! The Write scope (CONTEXT.md, docs/agent-write-scope-proposal.md): the limit on which agent
//! Cards one `zt mcp` connection may change, on top of Access and Locks. It is declared once, when
//! the connection starts (`zt mcp --scope literature|open [--allow f] [--beneath f]`), and the
//! server checks it for every writer and every `apply_batch` item. A write outside it is refused
//! with the typed `scope_refused` and stores nothing. A connection that declares nothing is open,
//! with no allow list: exactly the behaviour before the Write scope existed.
//!
//! The same module holds the Topic title rule: an agent `create_topic` whose title equals an agent
//! Topic's title (or nearly equals it, when the owner lowers the threshold) is refused with the typed
//! `topic_exists`, in every scope.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use zt_check::scope::{literature_violation, similarity, title_key};

use crate::{Access, CardType, Workspace};
use crate::coord::{self, TreeRole};

pub(crate) type CardId = String;

thread_local! {
    /// The tool a Literature-scoped connection is running on this thread, while it runs.
    static LITERATURE_TOOL: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// While alive, the Link rewrites of the running tool are checked against the Literature scope.
#[must_use = "hold the guard while the writer checks and applies its rewrites"]
pub(crate) struct RewriteGuard(Option<String>);

impl Drop for RewriteGuard {
    fn drop(&mut self) {
        let previous = self.0.take();
        LITERATURE_TOOL.with(|tool| *tool.borrow_mut() = previous);
    }
}

/// Check a rename mapping against the active Literature scope. A source that itself moves still
/// survives and can have its body rewritten.
pub(crate) fn ensure_no_connection_rewrite(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
) -> Result<()> {
    ensure_rewrites_allowed(conn, mapping, &BTreeSet::new())
}

/// Check surviving rewrite sources against the active Literature scope inside the writer.
pub(crate) fn ensure_rewrites_allowed(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
    deleted: &BTreeSet<String>,
) -> Result<()> {
    let Some(tool) = LITERATURE_TOOL.with(|tool| tool.borrow().clone()) else {
        return Ok(());
    };
    let sources = rewrite_sources(conn, mapping)?;
    for source in sources.difference(deleted) {
        ensure_literature_rewrite_source(conn, &tool, source)?;
    }
    Ok(())
}

/// Ordinary Links, Term uses and chart targets that a mapping changes, across all trees.
pub(crate) fn rewrite_sources(
    conn: &Connection,
    mapping: &BTreeMap<String, String>,
) -> Result<BTreeSet<String>> {
    let changed = |target: &str| mapping.get(target).is_some_and(|new| new.as_str() != target);
    let targets: Vec<_> = mapping.keys().filter(|target| changed(target.as_str())).collect();
    if targets.is_empty() {
        return Ok(BTreeSet::new());
    }
    if crate::link_index::ready(conn) {
        return crate::link_index::rewrite_sources(conn, targets);
    }
    let mut sources = BTreeSet::new();
    let mut stmt = conn.prepare(
        "SELECT coalesce(location, citation_key), text FROM cards
         WHERE instr(text, '[[') > 0 OR instr(text, 'data-zt') > 0",
    )?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (address, text) = row?;
        let parsed = crate::parse_card_text(&text)?;
        if crate::link::LinkBody::parse(&parsed.body)?
            .occurrences()
            .iter()
            .any(|occurrence| changed(occurrence.target))
            || crate::link::chart_targets(&parsed.body).iter().any(|target| changed(target))
        {
            sources.insert(address);
        }
    }
    Ok(sources)
}

fn ensure_literature_rewrite_source(conn: &Connection, tool: &str, source: &str) -> Result<()> {
    let role = coord::home_tree_of_address(conn, source)?
        .map(|tree| tree.role)
        .unwrap_or_else(|| TreeRole::of_address(source));
    let (reason, description) = match role {
        TreeRole::Topic => ("topic_tree", "Topic-tree Card"),
        TreeRole::Connection => ("connection_tree", "Connection-tree Card"),
        TreeRole::Literature if stored_hub(conn, source)? => ("hub", "Hub Card"),
        TreeRole::Literature => return Ok(()),
    };
    Err(anyhow::Error::new(Refusal {
        tool: tool.to_string(),
        at: source.to_string(),
        scope: Kind::Literature.id(),
        reason,
        message: format!("this connection writes only Literature trees: the change would rewrite Links in the {description} `{source}`"),
        item: None,
    }))
}

/// A Literature-scoped delete cannot remove owned occurrences inside a Topic or Connection tree.
pub(crate) fn ensure_literature_host_allowed(
    role: TreeRole,
    public_key: &str,
) -> Result<()> {
    let Some(tool) = LITERATURE_TOOL.with(|tool| tool.borrow().clone()) else {
        return Ok(());
    };
    let reason = match role {
        TreeRole::Literature => return Ok(()),
        TreeRole::Connection => "connection_tree",
        TreeRole::Topic => "topic_tree",
    };
    Err(anyhow::Error::new(Refusal {
        tool,
        at: public_key.to_string(),
        scope: Kind::Literature.id(),
        reason,
        message: format!(
            "this connection writes only Literature trees: deleting this Card would also modify {} tree `{public_key}`",
            role.id()
        ),
        item: None,
    }))
}

/// The metadata row that holds the Topic title rule's similarity threshold.
pub(crate) const SIMILARITY_KEY: &str = "scope.topic_similarity";
/// The threshold when the archive declares none: 1.0, the same title key only. A lower threshold also
/// refuses near titles by bigram similarity, which the owner opts into: at 0.8 it already refuses
/// sequences (Topic 0, Topic 1) and contained titles (Related, Unrelated 0).
pub(crate) const DEFAULT_SIMILARITY: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Open,
    Literature,
}

impl Kind {
    fn id(self) -> &'static str {
        match self {
            Kind::Open => "open",
            Kind::Literature => "literature",
        }
    }
}

/// One connection's Write scope and the Cards this connection has made.
#[derive(Clone, Debug)]
pub(crate) struct WriteScope {
    kind: Kind,
    /// `None`: no allow list. `Some`: only these Cards, and the Cards this connection made.
    allow: Option<BTreeSet<CardId>>,
    /// Earlier Cards that may take one new Side successor, never an edit (S06, #103).
    beneath: Option<BTreeSet<CardId>>,
    made: BTreeSet<CardId>,
    archive_id: Option<String>,
    declared_allow: Option<BTreeSet<String>>,
    declared_beneath: Option<BTreeSet<String>>,
}

/// The per-batch edit restriction adds a live identity check to the connection's Write scope.
pub(crate) struct RestrictedEdit {
    allowed_ids: BTreeSet<String>,
}

impl RestrictedEdit {
    pub(crate) fn empty() -> Self {
        Self { allowed_ids: BTreeSet::new() }
    }

    pub(crate) fn insert(&mut self, card_id: String) -> bool {
        self.allowed_ids.insert(card_id)
    }

    pub(crate) fn check(
        &self,
        conn: &Connection,
        scope: &WriteScope,
        tool: &str,
        args: &Value,
    ) -> Result<()> {
        if tool != "edit_card" {
            let target = ["at", "before", "from", "tree", "card_id"]
                .iter()
                .find_map(|field| args.get(*field).and_then(Value::as_str))
                .unwrap_or_default();
            return Err(scope.refuse(
                tool,
                target,
                "restricted_tool",
                "restrict_allow permits only new edit_card items".to_string(),
            ));
        }
        let at = args["at"].as_str().context("missing edit at")?;
        if !self.allowed_ids.is_empty()
            && let Some(address) = coord::canonical(conn, at)?
            && self.allowed_ids.contains(&coord::card_id_of(conn, &address)?)
        {
            return Ok(());
        }
        Err(scope.refuse(
            tool,
            at,
            "restricted_card",
            format!("restrict_allow does not include the live Card ID at `{at}`"),
        ))
    }
}

impl Default for WriteScope {
    fn default() -> Self {
        Self {
            kind: Kind::Open,
            allow: None,
            beneath: None,
            made: BTreeSet::new(),
            archive_id: None,
            declared_allow: None,
            declared_beneath: None,
        }
    }
}

impl WriteScope {
    /// The scope the `zt mcp` arguments declare. An unknown argument or value is an error, so a
    /// client never runs in a wider scope than it asked for.
    pub(crate) fn from_args(args: &[String]) -> Result<Self> {
        let mut scope = Self::default();
        let mut rest = args.iter();
        while let Some(flag) = rest.next() {
            let mut value = || {
                rest.next()
                    .map(String::as_str)
                    .with_context(|| format!("`zt mcp {flag}` needs a value"))
            };
            match flag.as_str() {
                "--scope" => {
                    scope.kind = match value()? {
                        "open" => Kind::Open,
                        "literature" => Kind::Literature,
                        other => bail!("unknown Write scope `{other}`; expected literature or open"),
                    }
                }
                "--allow" => {
                    scope.declared_allow = Some(read_list(value()?)?);
                    scope.allow = Some(BTreeSet::new());
                }
                "--beneath" => scope.declared_beneath = Some(read_list(value()?)?),
                other => bail!(
                    "unknown `zt mcp` argument `{other}`; expected --scope literature|open, --allow <file>, --beneath <file>"
                ),
            }
        }
        Ok(scope)
    }

    pub(crate) fn has_declarations(&self) -> bool {
        self.declared_allow.is_some() || self.declared_beneath.is_some()
    }

    pub(crate) fn is_literature_only(&self) -> bool {
        self.kind == Kind::Literature
    }

    /// Resolve scope binding once for a read that may advertise several styling permissions.
    pub(crate) fn style_scope(&self, conn: &Connection) -> Result<Option<&Self>> {
        if let Some(bound) = &self.archive_id
            && bound != &crate::tree_lock::archive_identity(conn)?
        {
            return Ok(None);
        }
        Ok((!self.has_declarations()).then_some(self))
    }

    pub(crate) fn can_style_card(
        &self,
        access: Access,
        card_id: &str,
        owner_workspace: Workspace,
        card_type: CardType,
        home_role: TreeRole,
    ) -> bool {
        access.can_write(owner_workspace)
            && !self.has_declarations()
            && (self.kind == Kind::Open
                || (home_role == TreeRole::Literature && card_type != CardType::Hub))
            && ((self.allow.is_none() && self.beneath.is_none()) || self.style_card_listed(card_id))
    }

    pub(crate) fn can_style_tree(&self, access: Access, workspace: Workspace) -> bool {
        self.kind == Kind::Open
            && self.allow.is_none()
            && self.beneath.is_none()
            && !self.has_declarations()
            && access.can_write(workspace)
    }

    fn style_card_listed(&self, card_id: &str) -> bool {
        self.allow.as_ref().is_some_and(|allowed| allowed.contains(card_id))
            || self.made.contains(card_id)
    }

    /// Bind the declared names once, using one archive read view at connection startup.
    pub(crate) fn bind(&mut self, conn: &Connection) -> Result<()> {
        let archive_id = crate::tree_lock::archive_identity(conn)?;
        if let Some(bound) = &self.archive_id {
            if bound != &archive_id {
                bail!("the Write scope is bound to a different archive");
            }
            return Ok(());
        }
        if archive_id == "unidentified" {
            bail!("cannot bind the Write scope without an archive identity");
        }
        let allow = self.declared_allow.as_ref()
            .map(|names| resolve_list(conn, names))
            .transpose()?;
        let beneath = self.declared_beneath.as_ref()
            .map(|names| resolve_list(conn, names))
            .transpose()?;
        self.allow = allow;
        self.beneath = beneath;
        self.archive_id = Some(archive_id);
        self.declared_allow = None;
        self.declared_beneath = None;
        Ok(())
    }

    /// Check a write against this scope inside its transaction. `made_here` contains the Card IDs
    /// created by earlier items in this batch.
    pub(crate) fn check(
        &self,
        conn: &Connection,
        tool: &str,
        args: &Value,
        made_here: &BTreeSet<CardId>,
    ) -> Result<()> {
        if let Some(bound) = &self.archive_id {
            if bound != &crate::tree_lock::archive_identity(conn)? {
                bail!("the Write scope is bound to a different archive");
            }
        } else if self.has_declarations() {
            bail!("bind the Write scope to the archive before checking a write");
        }
        if crate::connection::is_write_tool(tool) {
            let at = ["at", "coord_id", "placement_id", "card_id", "host", "tree", "connection_id", "source_tree", "anchor_at"]
                .iter()
                .find_map(|field| args.get(*field).and_then(Value::as_str))
                .unwrap_or_default();
            if self.kind == Kind::Literature {
                return Err(self.refuse(
                    tool,
                    at,
                    "connection_tree",
                    "this connection writes only through Literature Card tools; free-coordinate writes require an open connection".to_string(),
                ));
            }
            if self.allow.is_some() {
                return Err(self.refuse(
                    tool,
                    at,
                    "structural",
                    format!("{tool} is not allowed under this connection's allow list"),
                ));
            }
        }
        if self.kind == Kind::Literature && is_card_style_tool(tool) {
            // A mount or permanent Handle may have a prefix different from the live Home.
            self.check_literature(conn, tool, args)?;
        } else if self.kind == Kind::Literature {
            let mut targets = args.clone();
            for field in ["at", "before", "into", "from", "through", "after", "side_of", "parent",
                "to", "coord_id", "placement_id", "target_coord_id", "to_coord_id"] {
                let Some(named) = args.get(field).and_then(Value::as_str).filter(|s| !s.is_empty()) else { continue };
                targets[field] = json!(self.literature_target(conn, tool, named)?);
            }
            if let Some(id) = args.get("card_id").and_then(Value::as_str) {
                let address = coord::address_of_card_id(conn, id)?
                    .with_context(|| format!("Card identity `{id}` is retired or does not exist"))?;
                let address = self.literature_target(conn, tool, &address)?;
                if tool == "delete_card" || targets["at"].as_str().is_none_or(str::is_empty) {
                    targets["at"] = json!(address);
                }
            }
            for field in ["side", "sources", "direct"] {
                let Some(items) = targets.get_mut(field).and_then(Value::as_array_mut) else { continue };
                for item in items {
                    match item {
                        Value::String(at) => *at = self.literature_target(conn, tool, at)?,
                        Value::Array(pair) => {
                            for at in pair.iter_mut().filter_map(|value| match value {
                                Value::String(at) => Some(at),
                                _ => None,
                            }) {
                                *at = self.literature_target(conn, tool, at)?;
                            }
                        }
                        _ => {}
                    }
                }
            }
            self.check_literature(conn, tool, &targets)?;
        }
        if let Some(allowed) = &self.allow {
            self.check_allowed(conn, tool, args, allowed, made_here)?;
        } else if self.beneath.is_some()
            && (is_card_style_tool(tool)
                || matches!(
                    tool,
                    "create_card_style" | "update_card_style" | "delete_card_style" | "set_tree_style"
                ))
        {
            self.check_allowed(conn, tool, args, &BTreeSet::new(), made_here)?;
        }
        Ok(())
    }

    fn literature_target(&self, conn: &Connection, tool: &str, named: &str) -> Result<String> {
        if let Some(coord_id) = coord::place_bookmark(named)
            .or_else(|| coord::is_uuid(named).then_some(named))
        {
            let row = coord::resolve_coord(conn, coord_id)?;
            self.check_literature_host(conn, tool, named, &row.tree_id)?;
        }
        let (address, _) = crate::read::read_address(conn, named)?;
        if coord::is_handle(named)
            || TreeRole::of_address(named) == TreeRole::Connection
            || TreeRole::of_address(&address) == TreeRole::Connection
            || coord::home_tree_of_address(conn, &address)?
                .is_some_and(|home| home.role == TreeRole::Connection)
        {
            return Err(self.refuse(tool, named, "connection_tree",
                format!("this connection writes only Literature trees: `{named}` is a Connection-tree Card")));
        }
        if address != named && TreeRole::of_address(&address) == TreeRole::Topic {
            return Err(self.refuse(tool, named, "topic_tree", format!(
                "this connection writes only Literature trees: `{named}` is the Topic-tree Card `{address}`",
            )));
        }
        Ok(address)
    }

    fn check_literature_host(
        &self,
        conn: &Connection,
        tool: &str,
        at: &str,
        tree_id: &str,
    ) -> Result<()> {
        let host = coord::tree_by_id(conn, tree_id)?.context("Coordinate's host Tree is missing")?;
        let reason = match host.role {
            TreeRole::Connection => "connection_tree",
            TreeRole::Topic => "topic_tree",
            TreeRole::Literature => return Ok(()),
        };
        Err(self.refuse(tool, at, reason, format!(
            "this connection writes only Literature trees: `{at}` is in {} tree `{}`",
            host.role.id(), host.public_key
        )))
    }

    /// Check `tool`'s rewrites and identity-delete hosts until the guard drops. Create it inside
    /// the writer's transaction and keep it alive through the operation, or through one batch item.
    pub(crate) fn rewrite_guard(&self, tool: &str) -> RewriteGuard {
        let now = (self.kind == Kind::Literature).then(|| tool.to_string());
        RewriteGuard(LITERATURE_TOOL.with(|current| current.replace(now)))
    }

    /// Record the Card IDs a committed request made, so later requests may grow them.
    pub(crate) fn record(&mut self, card_ids: impl IntoIterator<Item = CardId>) {
        self.made.extend(card_ids);
    }

    fn refuse(&self, tool: &str, at: &str, reason: &'static str, message: String) -> anyhow::Error {
        anyhow::Error::new(Refusal {
            tool: tool.to_string(),
            at: at.to_string(),
            scope: self.kind.id(),
            reason,
            message,
            item: None,
        })
    }

    fn check_literature(&self, conn: &Connection, tool: &str, args: &Value) -> Result<()> {
        match tool {
            "list_card_styles" => return Ok(()),
            "create_card_style" | "update_card_style" | "delete_card_style" => {
                let id = args["style_id"].as_str().unwrap_or_default();
                return Err(self.refuse(tool, id, "library",
                    "this connection cannot change the Workspace style library".to_string()));
            }
            "set_tree_style" => {
                let tree = args["tree"].as_str().unwrap_or_default();
                return Err(self.refuse(tool, tree, "tree_style",
                    "this connection cannot change a Tree style".to_string()));
            }
            tool if is_card_style_tool(tool) => {
                let at = card_style_target(args).context("missing string argument `at`")?;
                if let Some(coord_id) = coord::place_bookmark(at) {
                    let row = coord::coordinate(conn, coord_id)?
                        .with_context(|| format!("`{at}` does not name a live Card"))?;
                    self.check_literature_host(conn, tool, at, &row.tree_id)?;
                }
                let card = crate::card_style::resolve_card(conn, at)?
                    .with_context(|| format!("`{at}` does not name a live Card"))?;
                let address = coord::address_of_card_id(conn, &card.card_id)?
                    .context("live Card has no filing address")?;
                let home = coord::home_tree_of_address(conn, &address)?
                    .context("live Card has no Home tree")?;
                let reason = match home.role {
                    TreeRole::Topic => Some("topic_tree"),
                    TreeRole::Connection => Some("connection_tree"),
                    TreeRole::Literature => None,
                };
                if let Some(reason) = reason {
                    return Err(self.refuse(tool, at, reason, format!(
                        "this connection writes only Literature trees: `{at}` is filed in {} tree `{}`",
                        home.role.id(), home.public_key
                    )));
                }
                if stored_hub(conn, &address)? {
                    return Err(self.refuse(tool, at, "hub",
                        "this connection cannot style a Hub Card".to_string()));
                }
                return Ok(());
            }
            _ => {}
        }
        if let Some(violation) = literature_violation(tool, args) {
            return Err(self.refuse(tool, &violation.at, violation.reason, violation.message));
        }
        // The span, outline, reorder and relink tools have address fields beyond the shared rule.
        if matches!(tool, "move_span" | "delete_span" | "indent" | "outdent" | "reorder" | "relink") {
            let mut named = Vec::new();
            for field in ["from", "through", "after", "side_of", "before", "into", "parent", "to", "at"] {
                if let Some(at) = args.get(field).and_then(Value::as_str).filter(|at| !at.is_empty()) {
                    named.push(at.to_string());
                }
            }
            for field in ["side", "sources", "direct"] {
                if let Some(items) = args.get(field).and_then(Value::as_array) {
                    for item in items {
                        match item {
                            Value::String(at) => named.push(at.clone()),
                            Value::Array(pair) => named.extend(pair.iter().filter_map(Value::as_str).map(str::to_string)),
                            _ => {}
                        }
                    }
                }
            }
            if let Some(topic) = named
                .iter()
                .find(|at| !crate::is_literature_tree_id(crate::tree_id(at)))
            {
                return Err(self.refuse(
                    tool,
                    topic,
                    "topic_tree",
                    format!("this connection writes only Literature trees: `{topic}` is in a Topic tree"),
                ));
            }
        }
        if tool == "relink" {
            if let Some(sources) = args.get("sources").and_then(Value::as_array) {
                for source in sources.iter().filter_map(Value::as_str) {
                    ensure_literature_rewrite_source(conn, tool, source)?;
                }
            } else if args.get("sources").is_none_or(Value::is_null)
                && let Some(from) = args.get("from").and_then(Value::as_str)
                && let Some(to) = args.get("to").and_then(Value::as_str)
            {
                let mapping = BTreeMap::from([(from.to_string(), to.to_string())]);
                for source in rewrite_sources(conn, &mapping)? {
                    ensure_literature_rewrite_source(conn, tool, &source)?;
                }
            }
        }
        let at = args.get("at").and_then(Value::as_str).unwrap_or_default();
        if matches!(tool, "edit_card" | "move_card" | "delete_card") && !at.is_empty() && stored_hub(conn, at)? {
            return Err(self.refuse(
                tool,
                at,
                "hub",
                "this connection writes only Literature trees: it makes or changes no Hub Card; hubs belong to zt-idea-grow"
                    .to_string(),
            ));
        }
        Ok(())
    }

    fn check_allowed(
        &self,
        conn: &Connection,
        tool: &str,
        args: &Value,
        allowed: &BTreeSet<CardId>,
        made_here: &BTreeSet<CardId>,
    ) -> Result<()> {
        if tool == "list_card_styles" {
            return Ok(());
        }
        let target = args.get("at").and_then(Value::as_str);
        let at = target
            .or_else(|| args.get("card_id").and_then(Value::as_str))
            .or_else(|| args.get("tree").and_then(Value::as_str))
            .or_else(|| args.get("style_id").and_then(Value::as_str))
            .unwrap_or_default();
        if tool == "create_successor" && args.get("before").is_some_and(|b| !b.is_null()) {
            return Err(self.refuse(
                tool,
                at,
                "renumbers",
                "create_successor with `before` renumbers Side successors the allow list does not name"
                    .to_string(),
            ));
        }
        if is_card_style_tool(tool) {
            let at = card_style_target(args).unwrap_or_default();
            if let Some(card) = crate::card_style::resolve_card(conn, at)?
                && (self.style_card_listed(&card.card_id) || made_here.contains(&card.card_id))
            {
                return Ok(());
            }
            return Err(self.refuse(tool, at, "not_listed",
                format!("`{at}` is not one of this connection's listed or newly made Cards")));
        }
        if !matches!(tool, "create_successor" | "edit_card") {
            return Err(self.refuse(
                tool,
                at,
                "structural",
                format!("{tool} is not allowed under this connection's Write scope"),
            ));
        }
        // These two writers consume `at`. Other destination fields belong to structural tools.
        if let Some(target) = target && let Some(id) = resolve_card_id(conn, target)? {
            if allowed.contains(&id) || self.made.contains(&id) || made_here.contains(&id) {
                return Ok(());
            }
            if self.beneath.as_ref().is_some_and(|anchors| anchors.contains(&id)) {
                if tool == "create_successor" && args["kind"].as_str() == Some("side") {
                    return Ok(());
                }
                return Err(self.refuse(
                    tool,
                    at,
                    "beside_only",
                    format!(
                        "file a new Card beside `{at}` only as a Side successor; the earlier Card and its Direct chain are not this connection's"
                    ),
                ));
            }
        }
        Err(self.refuse(
            tool,
            at,
            "not_listed",
            format!("`{at}` is not one of this connection's Cards; it may change only its listed Cards and the Cards it made"),
        ))
    }
}

fn is_card_style_tool(tool: &str) -> bool {
    matches!(tool, "add_card_style" | "remove_card_style" | "set_card_surface")
}

pub(crate) fn card_style_target(args: &Value) -> Option<&str> {
    args.get("at").or_else(|| args.get("target")).and_then(Value::as_str)
}

fn stored_hub(conn: &Connection, address: &str) -> Result<bool> {
    let card_type: Option<String> = conn
        .prepare_cached("SELECT card_type FROM cards WHERE location = ?1 OR citation_key = ?1")?
        .query_row([address], |row| row.get(0))
        .optional()?;
    Ok(card_type.as_deref().and_then(|value| CardType::parse(value).ok()) == Some(CardType::Hub))
}

/// Resolve a filing address, Citation key, permanent handle, or live Card ID.
fn resolve_card_id(conn: &Connection, name: &str) -> Result<Option<CardId>> {
    if let Some(address) = coord::canonical(conn, name)? {
        let id = conn.prepare_cached(
            "SELECT i.card_id FROM cards c JOIN card_identity i ON i.card_row = c.row_id
             WHERE (c.location = ?1 OR c.citation_key = ?1) AND i.status = 'live'",
        )?.query_row([address], |row| row.get(0)).optional()?;
        return Ok(id);
    }
    Ok(coord::address_of_card_id(conn, name)?.map(|_| name.to_string()))
}

fn resolve_list(conn: &Connection, names: &BTreeSet<String>) -> Result<BTreeSet<CardId>> {
    let mut resolved = BTreeSet::new();
    for name in names {
        resolved.extend(resolve_card_id(conn, name)?);
    }
    Ok(resolved)
}

/// One declared Card name per line. Ignore blank lines.
fn read_list(path: &str) -> Result<BTreeSet<String>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read the Write scope list `{path}`"))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

/// The typed refusal of a write outside the connection's Write scope. Like `card_locked`, it is a
/// planning stop: the caller chooses another destination, it never retries the same write.
#[derive(Clone, Debug)]
pub(crate) struct Refusal {
    tool: String,
    at: String,
    scope: &'static str,
    reason: &'static str,
    message: String,
    item: Option<Value>,
}

impl Refusal {
    pub(crate) fn value(&self) -> Value {
        let mut value = json!({
            "error": "scope_refused",
            "message": self.message,
            "tool": self.tool,
            "at": self.at,
            "scope": self.scope,
            "reason": self.reason,
        });
        if let Some(item) = &self.item {
            value["item"] = item.clone();
        }
        value
    }

    /// The same refusal, naming the batch item that a real `apply_batch` stopped on.
    pub(crate) fn in_batch(mut self, index: usize, tool: &str, op_key: &str) -> Self {
        self.message = format!("batch item {index} ({tool}): {}", self.message);
        self.item = Some(json!({"index": index, "tool": tool, "op_key": op_key}));
        self
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "scope_refused: {}", self.message)
    }
}

impl std::error::Error for Refusal {}

/// The typed refusal of an agent Topic whose title another agent Topic already has or nearly has.
#[derive(Clone, Debug)]
pub(crate) struct TopicExists {
    title: String,
    root: String,
    existing: String,
    similarity: f64,
}

impl TopicExists {
    pub(crate) fn value(&self) -> Value {
        json!({
            "error": "topic_exists",
            "message": self.to_string(),
            "title": self.title,
            "root": self.root,
            "existing_title": self.existing,
            "similarity": self.similarity,
        })
    }
}

impl std::fmt::Display for TopicExists {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "topic exists: `{}` {}. File the Card under that Topic instead of creating one.",
            self.root, self.existing
        )
    }
}

impl std::error::Error for TopicExists {}

/// The Topic title rule: refuse a new agent Topic whose title key equals an agent Topic's, or whose
/// bigram similarity with one reaches the archive's threshold. It runs inside the write
/// transaction under the edit lock, so two writers cannot both pass it.
pub(crate) fn check_topic_title(conn: &Connection, title: &str) -> Result<()> {
    let threshold = topic_similarity(conn)?;
    let key = title_key(title);
    let mut query = conn.prepare(
        "SELECT location, text FROM cards WHERE workspace = 'agent' AND is_topic = 1 ORDER BY location",
    )?;
    let topics = query
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for (root, text) in topics {
        let existing = crate::parse_card_text(&text)?.title;
        let other = title_key(&existing);
        // At the default threshold only an equal key counts, never two keys with equal bigram sets.
        let score = if other == key {
            1.0
        } else if threshold >= 1.0 {
            0.0
        } else {
            similarity(&other, &key)
        };
        if score >= threshold {
            return Err(anyhow::Error::new(TopicExists {
                title: title.to_string(),
                root,
                existing,
                similarity: (score * 1000.0).round() / 1000.0,
            }));
        }
    }
    Ok(())
}

/// The archive's similarity threshold for the Topic title rule.
pub(crate) fn topic_similarity(conn: &Connection) -> Result<f64> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM metadata WHERE key = ?1", [SIMILARITY_KEY], |row| row.get(0))
        .optional()?;
    match value {
        None => Ok(DEFAULT_SIMILARITY),
        Some(value) => parse_similarity(&value),
    }
}

fn parse_similarity(value: &str) -> Result<f64> {
    match value.trim().parse::<f64>() {
        Ok(number) if number > 0.0 && number <= 1.0 => Ok(number),
        _ => bail!("`{SIMILARITY_KEY}` must be a number above 0 and at most 1, or `default`; found `{value}`"),
    }
}

/// `zt config set scope.topic_similarity <0..1|default>`: one metadata row; `default` removes it.
pub(crate) fn set_topic_similarity(conn: &Connection, value: &str) -> Result<String> {
    if value.trim().eq_ignore_ascii_case("default") {
        conn.execute("DELETE FROM metadata WHERE key = ?1", [SIMILARITY_KEY])?;
        return Ok(format!("{SIMILARITY_KEY}=default"));
    }
    let number = parse_similarity(value)?;
    conn.execute(
        "INSERT INTO metadata(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [SIMILARITY_KEY, &number.to_string()],
    )?;
    Ok(format!("{SIMILARITY_KEY}={number}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_grants_follow_live_ids_and_missing_names_stay_unlisted() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO metadata VALUES ('archive_id', 'archive');
             CREATE TABLE cards(row_id INTEGER PRIMARY KEY, location TEXT, citation_key TEXT);
             CREATE TABLE card_identity(card_id TEXT PRIMARY KEY, card_row INTEGER, status TEXT);
             INSERT INTO cards VALUES (1, '0/1', NULL), (2, '0/2', NULL);
             INSERT INTO card_identity VALUES ('first', 1, 'live'), ('second', 2, 'live');",
        )?;
        let mut scope = WriteScope {
            allow: Some(BTreeSet::new()),
            declared_allow: Some(BTreeSet::from(["0/3".to_string()])),
            declared_beneath: Some(BTreeSet::from(["0/1".to_string()])),
            ..WriteScope::default()
        };
        scope.bind(&conn)?;
        assert_eq!(scope.allow, Some(BTreeSet::new()));
        conn.execute_batch(
            "UPDATE cards SET location = '0/3' WHERE row_id = 1;
             UPDATE cards SET location = '0/1' WHERE row_id = 2;",
        )?;
        scope.bind(&conn)?;
        let none = BTreeSet::new();
        let beside = json!({"at": "0/3", "kind": "side"});
        scope.check(&conn, "create_successor", &beside, &none)?;
        let refusal = scope.check(&conn, "edit_card", &beside, &none)
            .expect_err("an address missing at bind time grants nothing after a move");
        assert_eq!(refusal.downcast_ref::<Refusal>().unwrap().reason, "beside_only");
        let args = json!({"at": "0/1", "kind": "side"});
        let refusal = scope.check(&conn, "create_successor", &args, &none)
            .expect_err("a new occupant does not inherit the beneath grant");
        assert_eq!(refusal.downcast_ref::<Refusal>().unwrap().reason, "not_listed");
        scope.check(&conn, "edit_card", &args, &BTreeSet::from(["second".to_string()]))?;
        scope.record(["second".to_string()]);
        scope.check(&conn, "edit_card", &args, &none)?;
        Ok(())
    }

    #[test]
    fn rewrite_scope_checks_chart_sources_and_skips_deleted_sources() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("CREATE TABLE cards(location TEXT, citation_key TEXT, text TEXT)")?;
        conn.execute(
            "INSERT INTO cards VALUES (?1, NULL, ?2)",
            ["0/1", "# Chart\n\n```chart\n<div data-zt=\"Smith2024/1\">A</div>\n```\n"],
        )?;
        let scope = WriteScope { kind: Kind::Literature, ..WriteScope::default() };
        let _guard = scope.rewrite_guard("move_card");
        let mapping = BTreeMap::from([
            ("Smith2024/1".to_string(), "Smith2024/2".to_string()),
            ("0/1".to_string(), "0/2".to_string()),
        ]);
        let refusal = ensure_no_connection_rewrite(&conn, &mapping)
            .expect_err("a moving Topic source survives and rewrites its chart");
        assert_eq!(refusal.downcast_ref::<Refusal>().unwrap().reason, "topic_tree");
        ensure_rewrites_allowed(&conn, &mapping, &BTreeSet::from(["0/1".to_string()]))?;
        Ok(())
    }

    #[test]
    fn allow_scope_refuses_unknown_tools_instead_of_failing_open() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO metadata VALUES ('archive_id', 'arch-1');",
        )?;
        let scope = WriteScope {
            kind: Kind::Open,
            allow: Some(BTreeSet::from(["c1".to_string()])),
            archive_id: Some("arch-1".to_string()),
            ..WriteScope::default()
        };
        let refusal = scope
            .check(&conn, "hypothetical_new_write_tool", &json!({"at": "0/1"}), &BTreeSet::new())
            .expect_err("unknown tool under --allow must be refused");
        assert_eq!(refusal.downcast_ref::<Refusal>().unwrap().reason, "structural");
        Ok(())
    }
}
