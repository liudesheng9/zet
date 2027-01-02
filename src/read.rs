//! Per-request Card projections. Bodies and domain calculations remain authoritative.
use crate::{Access, Card, card_style::CardFiling, ops::Snapshot, scope::WriteScope};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

#[derive(Debug)]
pub(crate) struct Limit {
    pub(crate) kind: &'static str,
    pub(crate) limit: usize,
    pub(crate) actual: usize,
}
impl std::fmt::Display for Limit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "read limit exceeded for {}: {} > {}; reduce the requested chunk",
            self.kind, self.actual, self.limit
        )
    }
}
impl std::error::Error for Limit {}
impl Limit {
    pub(crate) fn value(&self) -> Value {
        json!({"error":self.to_string(),"code":"read_limit","limit_kind":self.kind,"limit":self.limit,"actual":self.actual,"complete":false})
    }
}

#[derive(Debug)]
pub(crate) struct RevisionDrift {
    expected: i64,
    observed: i64,
}

impl std::fmt::Display for RevisionDrift {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "changing view: expected revision {}, observed {}",
            self.expected, self.observed,
        )
    }
}

impl std::error::Error for RevisionDrift {}

impl RevisionDrift {
    pub(crate) fn value(&self) -> Value {
        json!({
            "error": self.to_string(), "code": "revision_drift",
            "expected_archive_revision": self.expected, "archive_revision": self.observed,
            "complete": false,
        })
    }
}

/// The optional label projection of a public read (R0273–R0275, S12 / #154; design 10.4). `Raw` is
/// the default and keeps the authored Term-link macros byte for byte; `Label` returns the visible
/// prose a reader sees through the one shared projection. Every projected reply carries the marker,
/// so a consumer can never mistake projected text for an edit base or a fingerprint input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TermLinks {
    Raw,
    Label,
}

impl TermLinks {
    /// The response marker a projected read carries; the only value the read mode accepts besides
    /// `raw`.
    pub(crate) const MARKER: &'static str = "label";

    fn project(self, text: &str) -> String {
        match self {
            Self::Raw => text.to_string(),
            Self::Label => zt_check::text::strip_term_links(text),
        }
    }

    fn mark(self, value: &mut Value) {
        if self == Self::Label {
            value["term_links"] = json!(Self::MARKER);
        }
    }
}

fn text_value(
    card: &Card,
    tree: &str,
    lock: &crate::tree_lock::LockView,
    term_links: TermLinks,
) -> Result<Value> {
    let parsed = crate::parse_card_text(&card.text)?;
    Ok(parsed_text_value(card, &parsed, tree, lock, term_links))
}

fn parsed_text_value(
    card: &Card,
    parsed: &crate::ParsedCard,
    tree: &str,
    lock: &crate::tree_lock::LockView,
    term_links: TermLinks,
) -> Value {
    let mut value = json!({
        "address":card.address,"tree":tree,
        "workspace":card.workspace.id(),
        "writable":lock.writable_for(card.row_id, Access::Agent, card.workspace),
        "kind":crate::ops::kind(card),"type":card.card_type.id(),
        // The exact Term name is an authored fact of a Term Card (S07, #149); later slices add the
        // computed role, list, and count facts beside it.
        "term":card.term_name,
        "facet":card.facet.as_ref().map(crate::model::Facet::id),
        "emphasis":card.emphasis.map(crate::model::Emphasis::id),
        "level":card.level_id(),"form":card.form.map(crate::math::MathForm::id),
        "title":parsed.title,"body":term_links.project(&parsed.body),"text":term_links.project(&card.text),
        "bibtex":card.bibtex,"citation_key":card.citation_key,
        // The derived navigation role of a restatement entry (D086) and the exact statement
        // fingerprint folding compares (§4.5, D087). Both are read from the raw authored text in
        // either mode, so a projected body never feeds a fingerprint (S12-AC04).
        "restatement":crate::entry::is_restatement_entry(&parsed.body),
        "statement_fingerprint":crate::card::statement_fingerprint(&parsed.body)
    });
    term_links.mark(&mut value);
    crate::tree_lock::decorate_card(&mut value, card.row_id, lock);
    value
}

fn card_value(snapshot: &Snapshot, at: &str, term_links: TermLinks) -> Result<Value> {
    let card = snapshot
        .by_address
        .get(at)
        .with_context(|| format!("card `{at}` does not exist"))?;
    let mut value = text_value(card, snapshot.filing_tree(card), snapshot.lock(), term_links)?;
    if let Some(literature_type) = snapshot.literature_type(card) {
        value["literature_type"] = json!(literature_type);
    }
    value["model"] = json!(snapshot.model(at));
    value["hubs"] = json!(crate::hub::hubs_of(snapshot, at));
    value["parent"] = json!(snapshot.nav(crate::parent_location(at)));
    value["direct"] = json!(snapshot.nav(crate::direct_successor(at).ok()));
    value["sides"] = json!(snapshot.sides(card));
    value["outbound"] = json!(snapshot.outbound(at));
    value["inbound"] = json!(snapshot.inbound_refs(at));
    Ok(value)
}

fn existing(conn: &Connection, at: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE location=?1 OR citation_key=?1)",
        [at],
        |r| r.get(0),
    )?)
}

/// A Connection handle keeps its original prefix when the Card files into a different tree.
pub(crate) fn filing_tree_key(conn: &Connection, row: i64) -> Result<Option<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT t.public_key FROM card_identity i
         JOIN coordinates f ON f.coord_id = i.filing_coord_id
         JOIN trees t ON t.tree_id = f.tree_id
         WHERE i.card_row = ?1 AND i.status = 'live'",
    )?;
    Ok(stmt.query_row([row], |r| r.get(0)).optional()?)
}

/// Cheap authored-body/index facts for scoped clients, without model or hub
/// projections and without fetching a whole tree to recover its summaries. The
/// caller passes the Lock view of the same read, so a lean read and a full read
/// answer the same Lock facts at one revision.
pub(crate) fn text_facts(
    conn: &Connection,
    card: &Card,
    lock: &crate::tree_lock::LockView,
    term_links: TermLinks,
) -> Result<Value> {
    text_facts_with_links(conn, card, lock, term_links, false)
}

fn text_facts_with_links(
    conn: &Connection,
    card: &Card,
    lock: &crate::tree_lock::LockView,
    term_links: TermLinks,
    canonical_links: bool,
) -> Result<Value> {
    let filed = if crate::coord::is_handle(&card.address) && crate::coord::installed(conn) {
        filing_tree_key(conn, card.row_id)?
    } else {
        None
    };
    let tree = filed.as_deref().unwrap_or_else(|| crate::tree_id(&card.address));
    let mut value = text_value(card, tree, lock, term_links)?;
    // The excerpt is derived from the body this read returns, so a projected read previews the same
    // visible prose it names (S12-AC03).
    value["excerpt"] = json!(crate::ops::excerpt(
        value["body"].as_str().unwrap_or_default()
    ));
    let sql = if canonical_links {
        let (joins, canonical) = canonical_link_joins(conn);
        format!("SELECT COALESCE({canonical}, l.target), l.kind, {canonical} IS NOT NULL
                 FROM links l {joins} WHERE l.source = ?1 ORDER BY l.ord")
    } else {
        format!("SELECT l.target, l.kind, COALESCE(t.workspace, i.owner_workspace) IS NOT NULL
                 FROM links l {LINK_TARGET_JOINS} WHERE l.source = ?1 ORDER BY l.ord")
    };
    let mut query = conn.prepare_cached(&sql)?;
    let rows = query.query_map([&card.address], link_fact_row)?;
    attach_link_facts(&mut value, rows)?;
    value["edge"] = json!(crate::ops::edge(card));
    let parent = match crate::parent_location(&card.address) {
        Some(at) if existing(conn, &at)? => Some(at),
        _ => None,
    };
    value["parent_address"] = json!(parent);
    Ok(value)
}

type LinkFact = (String, Option<String>, bool);

fn link_fact_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LinkFact> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

fn attach_link_facts(value: &mut Value, rows: impl IntoIterator<Item = rusqlite::Result<LinkFact>>) -> Result<()> {
    let mut links = Vec::new();
    let mut seen = BTreeSet::new();
    let mut kinds = serde_json::Map::new();
    // The Term uses of this Card, apart from its reasoning kinds (S16, #158; design 10.2): a Term
    // use is named here so a graph reader can hide it, and never satisfies a reasoning count.
    let mut term_use_targets = Vec::new();
    let mut seen_term = BTreeSet::new();
    for row in rows {
        let (target, kind, exists) = row?;
        let first = seen.insert(target.clone());
        if !exists {
            continue;
        }
        if first {
            links.push(target.clone());
        }
        if kind.as_deref() == Some("term") {
            if seen_term.insert(target.clone()) {
                term_use_targets.push(target);
            }
        } else if let Some(kind) = kind {
            kinds.entry(target).or_insert(json!(kind));
        }
    }
    value["links"] = json!(links);
    value["outbound_count"] = json!(seen.len());
    value["kinds"] = json!(kinds);
    value["term_use_targets"] = json!(term_use_targets);
    Ok(())
}

const LINK_TARGET_SPELLINGS: &str = "
    SELECT ?1
    UNION ALL
    SELECT h.handle FROM cards c
    JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
    JOIN card_handles h ON h.card_id = i.card_id
    WHERE c.location = ?1 OR c.citation_key = ?1
";

// Start with the parent's filing Coordinate. Secondary occurrences in either direction do not
// make a Card an address child, even when both occurrences are in the same tree.
const FILING_CHILDREN: &str = "
    SELECT parents.value, COALESCE(c.location, c.citation_key), ch.edge
    FROM json_each(?1) parents
    JOIN cards p ON p.location = parents.value OR p.citation_key = parents.value
    JOIN card_identity pi ON pi.card_row = p.row_id AND pi.status = 'live'
    JOIN coordinates f ON f.coord_id = pi.filing_coord_id
    CROSS JOIN coordinates ch INDEXED BY coordinates_by_parent
    JOIN card_identity ci ON ci.card_id = ch.card_id
         AND ci.filing_coord_id = ch.coord_id AND ci.status = 'live'
    JOIN cards c ON c.row_id = ci.card_row
    WHERE ch.tree_id = f.tree_id AND ch.parent_coord_id = f.coord_id
";

fn filing_child(
    cards: &BTreeMap<String, Card>,
    parent: &str,
    child: &str,
    edge: &str,
) -> bool {
    match edge {
        "direct" => crate::direct_successor(parent).is_ok_and(|at| at == child),
        "side" => cards.get(parent).is_some_and(|c| !crate::is_tree_root(c))
            && child.strip_prefix(parent).and_then(|tail| tail.strip_prefix('|'))
                .is_some_and(crate::valid_side_label),
        _ => false,
    }
}

fn filing_children_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, String, String)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

/// Request-local input collector. Only requested models/theory units expand
/// into parts. Boundary models supply ownership, citation and title context.
struct Scope<'a> {
    conn: &'a Connection,
    cards: BTreeMap<String, Card>,
    aliases: BTreeMap<String, String>,
    inbound: BTreeMap<String, BTreeSet<String>>,
    owners_done: BTreeSet<String>,
    parts: BTreeMap<String, BTreeSet<String>>,
}
impl<'a> Scope<'a> {
    fn new(conn: &'a Connection) -> Result<Self> {
        let mut scope = Self::empty(conn);
        scope.aliases = crate::coord::aliases(conn)?;
        Ok(scope)
    }

    fn empty(conn: &'a Connection) -> Self {
        Self {
            conn,
            cards: BTreeMap::new(),
            aliases: BTreeMap::new(),
            inbound: BTreeMap::new(),
            owners_done: BTreeSet::new(),
            parts: BTreeMap::new(),
        }
    }
    fn add(&mut self, at: &str) -> Result<bool> {
        if self.cards.contains_key(at) {
            return Ok(true);
        }
        if !existing(self.conn, at)? {
            return Ok(false);
        }
        self.cards
            .insert(at.to_string(), crate::load_card(self.conn, at)?);
        Ok(true)
    }
    fn outgoing(&mut self, at: &str) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT DISTINCT COALESCE(t.location, t.citation_key, a.location, a.citation_key)
             FROM links l {LINK_TARGET_JOINS}
             LEFT JOIN cards a ON a.row_id = i.card_row
             WHERE l.source = ?1 AND (t.row_id IS NOT NULL OR a.row_id IS NOT NULL)",
        ))?;
        let targets = statement
            .query_map([at], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for target in &targets {
            self.add(target)?;
        }
        Ok(targets)
    }
    fn incoming(&mut self, at: &str) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT DISTINCT l.source, l.kind FROM links l
             WHERE l.target IN ({LINK_TARGET_SPELLINGS})"
        ))?;
        let rows = statement
            .query_map([at], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let sources = rows.iter().map(|(source, _)| source.clone()).collect::<Vec<_>>();
        // Only an ordinary Link is a reasoning edge: a Term use never makes a Model Card take a
        // part in, so it is not recorded in the membership view (S16, #158; design 10.2).
        self.inbound.entry(at.to_string()).or_default().extend(
            rows.iter()
                .filter(|(_, kind)| kind.as_deref() != Some("term"))
                .map(|(source, _)| source.clone()),
        );
        for source in &sources {
            self.add(source)?;
        }
        Ok(sources)
    }
    fn boundary(&mut self, at: &str) -> Result<()> {
        self.outgoing(at)?;
        self.incoming(at)?;
        Ok(())
    }
    fn children(&mut self, at: &str) -> Result<Vec<String>> {
        let indexed = match self.cards.get(at) {
            Some(parent) if crate::coord::installed(self.conn) => self.conn.prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM card_identity WHERE card_row = ?1 AND status = 'live')",
            )?.query_row([parent.row_id], |r| r.get::<_, bool>(0))?,
            _ => false,
        };
        if indexed {
            let mut statement = self.conn.prepare_cached(FILING_CHILDREN)?;
            let mut children = Vec::new();
            for row in statement.query_map([json!([at]).to_string()], filing_children_row)? {
                let (parent, child, edge) = row?;
                if filing_child(&self.cards, &parent, &child, &edge) {
                    children.push(child);
                }
            }
            for child in &children {
                self.add(child)?;
            }
            return Ok(children);
        }
        let mut children = crate::direct_successor(at)
            .ok()
            .into_iter()
            .collect::<Vec<_>>();
        if self.cards.get(at).is_some_and(|c| !crate::is_tree_root(c)) {
            let lower = format!("{at}|");
            let upper = format!("{at}}}");
            let mut statement = self
                .conn
                .prepare_cached("SELECT location FROM cards WHERE location>=?1 AND location<?2")?;
            for side in statement.query_map([lower, upper], |r| r.get::<_, String>(0))? {
                let side = side?;
                if crate::immediate_side_label(&side, at)
                    .is_some_and(|label| side == format!("{at}|{label}"))
                {
                    children.push(side);
                }
            }
        }
        for child in &children {
            self.add(child)?;
        }
        Ok(children)
    }
    fn owners(&mut self, at: &str) -> Result<()> {
        if !self.add(at)? || !self.owners_done.insert(at.to_string()) {
            return Ok(());
        }
        if self.cards[at].card_type != crate::CardType::Model || self.cards[at].facet.is_none() {
            return Ok(());
        }
        let mut parent = crate::parent_location(at);
        let mut chain = Vec::new();
        while let Some(above) = parent {
            if !self.add(&above)? || self.cards[&above].card_type != crate::CardType::Model {
                break;
            }
            chain.push(above.clone());
            if self.cards[&above].facet.is_none() {
                break;
            }
            parent = crate::parent_location(&above);
        }
        // The Model Cards that link the Card, and those that link a block it lies in or the
        // Model Card it is filed under: a `整块` import of either takes the Card in too (#205).
        let roots = std::iter::once(at.to_string()).chain(chain).collect::<Vec<_>>();
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT DISTINCT l.source FROM links l
             JOIN cards c ON c.location = l.source OR c.citation_key = l.source
             WHERE l.target IN ({LINK_TARGET_SPELLINGS}) AND (l.kind IS NULL OR l.kind <> 'term')
               AND c.card_type = 'model' AND c.model_facet IS NULL"
        ))?;
        for root in roots {
            let heads = statement
                .query_map([&root], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            self.inbound
                .entry(root.clone())
                .or_default()
                .extend(heads.iter().cloned());
            for head in heads {
                self.add(&head)?;
            }
        }
        Ok(())
    }
    fn heads(&mut self, at: &str) -> Result<Vec<String>> {
        self.owners(at)?;
        Ok(crate::model::heads_with(at, &self.cards, &self.inbound, &|target| {
            self.canonical_link(target)
        }))
    }
    fn canonical_link(&self, at: &str) -> String {
        if self.cards.contains_key(at) {
            at.to_string()
        } else {
            self.aliases.get(at).cloned().unwrap_or_else(|| at.to_string())
        }
    }
    /// Follow indexed Direct addresses and Side ranges through this model's filed parts.
    fn filed_members(&mut self, head: &str) -> Result<BTreeSet<String>> {
        let mut members = BTreeSet::from([head.to_string()]);
        let mut pending = vec![head.to_string()];
        while let Some(at) = pending.pop() {
            for child in self.children(&at)? {
                if self
                    .cards
                    .get(&child)
                    .is_some_and(|c| c.card_type == crate::CardType::Model && c.facet.is_some())
                    && members.insert(child.clone())
                {
                    pending.push(child);
                }
            }
        }
        Ok(members)
    }
    fn members(&mut self, head: &str) -> Result<BTreeSet<String>> {
        if let Some(parts) = self.parts.get(head) {
            return Ok(parts.clone());
        }
        let mut members = self.filed_members(head)?;
        for target in self.outgoing(head)? {
            if self
                .cards
                .get(&target)
                .is_some_and(|c| c.card_type == crate::CardType::Model && c.facet.is_some())
            {
                members.insert(target);
            }
        }
        // The blocks and closures of the head's imports (#205): load each block's home model, so the
        // closure can follow its rests-on Links, and expand them as the model report does.
        let body = crate::parse_card_text(&self.cards[head].text)
            .map(|parsed| parsed.body)
            .unwrap_or_default();
        let lines = crate::model::import_lines(&body);
        for spelling in lines.iter().filter_map(crate::model::ImportLine::link_target) {
            let Some(target) = crate::coord::canonical(self.conn, spelling)? else {
                continue;
            };
            if !self.add(&target)? {
                continue;
            }
            self.owners(&target)?;
            let cards = &self.cards;
            // A whole model is its own home (#208).
            let home = if cards[&target].facet.is_none() {
                Some(target)
            } else {
                crate::model::find_head(crate::parent_location(&target), |at: &str| {
                    cards.get(at).map(|card| (card.card_type, card.facet.is_some()))
                })
            };
            if let Some(home) = home {
                self.filed_members(&home)?;
            }
        }
        let cards = &self.cards;
        let body_of = |at: &str| {
            cards
                .get(at)
                .and_then(|card| crate::parse_card_text(&card.text).ok())
                .map(|parsed| parsed.body)
                .unwrap_or_default()
        };
        let resolve_target = |at: &str| self.canonical_link(at);
        for import in crate::model::expand_imports_with(head, &lines, cards, &body_of, &resolve_target)
        {
            members.extend(import.block.into_iter().chain(import.closure));
        }
        self.parts.insert(head.to_string(), members.clone());
        Ok(members)
    }
    fn theories(&mut self, at: &str) -> Result<()> {
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT DISTINCT l.source FROM links l
             JOIN cards c ON c.location = l.source OR c.citation_key = l.source
             WHERE l.target IN ({LINK_TARGET_SPELLINGS}) AND (l.kind IS NULL OR l.kind <> 'term')
               AND c.math_form = 'theory'"
        ))?;
        let sources = statement
            .query_map([at], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        self.inbound
            .entry(at.to_string())
            .or_default()
            .extend(sources.iter().cloned());
        for source in sources {
            self.add(&source)?;
        }
        Ok(())
    }
}

fn context(conn: &Connection, addresses: &[String], models: bool) -> Result<Snapshot> {
    context_with_cards(conn, addresses, models, BTreeMap::new())
}

// Keep the column order of archive::card_from_row. JSON frontiers use one bind per set,
// including for trees larger than SQLite's variable limit.
const SCOPED_CARD_COLUMNS: &str = "c.row_id, COALESCE(c.location, c.citation_key),
    c.citation_key, c.is_topic, c.is_lit, c.bibtex, c.text, c.workspace, c.card_type,
    c.model_facet, c.model_emphasis, c.model_level, c.hub_level, c.math_form, c.term_name";

impl Scope<'_> {
    fn load_many(&mut self, addresses: &BTreeSet<String>) -> Result<()> {
        let pending = addresses.iter().filter(|at| !self.cards.contains_key(*at)).collect::<Vec<_>>();
        if pending.is_empty() {
            return Ok(());
        }
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT {SCOPED_CARD_COLUMNS} FROM json_each(?1) a
             CROSS JOIN cards c ON c.location = a.value OR c.citation_key = a.value"
        ))?;
        for card in stmt.query_map([json!(pending).to_string()], crate::card_from_row)? {
            let card = card?;
            self.cards.insert(card.address.clone(), card);
        }
        Ok(())
    }

    fn linked_many(&mut self, addresses: &BTreeSet<String>, sql: &str) -> Result<BTreeSet<String>> {
        if addresses.is_empty() {
            return Ok(BTreeSet::new());
        }
        let mut stmt = self.conn.prepare_cached(sql)?;
        let targets = stmt.query_map([json!(addresses).to_string()], |r| r.get(0))?
            .collect::<rusqlite::Result<BTreeSet<String>>>()?;
        drop(stmt);
        self.load_many(&targets)?;
        Ok(targets)
    }

    fn outgoing_many(&mut self, addresses: &BTreeSet<String>) -> Result<BTreeSet<String>> {
        let (joins, alias, present) = if crate::coord::installed(self.conn) {
            (LINK_TARGET_JOINS, "LEFT JOIN cards a ON a.row_id = i.card_row", ", a.location, a.citation_key")
        } else {
            ("LEFT JOIN cards t ON t.location = l.target OR t.citation_key = l.target", "", "")
        };
        self.linked_many(addresses, &format!(
            "SELECT DISTINCT COALESCE(t.location, t.citation_key{present}) AS address
             FROM json_each(?1) sources CROSS JOIN links l ON l.source = sources.value
             {joins} {alias} WHERE address IS NOT NULL"
        ))
    }

    fn incoming_many(
        &mut self,
        addresses: &BTreeSet<String>,
        card_filter: &str,
    ) -> Result<BTreeSet<String>> {
        let targets = if crate::coord::installed(self.conn) {
            format!("WITH {MATCHED_LINK_TARGETS}")
        } else {
            "WITH matched(target) AS (SELECT value FROM json_each(?1)),".to_string()
        };
        // Start at both spellings of each target and use the reverse Link index in every wave.
        self.linked_many(addresses, &format!("{targets} {INCOMING_LINK_SOURCES} {card_filter}"))
    }

    fn is_model_part(&self, at: &str) -> bool {
        self.cards.get(at).is_some_and(|c| c.card_type == crate::CardType::Model
            && c.facet.is_some() && !crate::coord::is_handle(at))
    }

    fn filed_head(&self, at: &str) -> Option<String> {
        crate::model::find_head(Some(at.to_string()), |at| {
            self.cards.get(at).map(|card| (card.card_type, card.facet.is_some()))
        })
    }

    fn model_ancestors(&mut self, addresses: &BTreeSet<String>) -> Result<BTreeSet<String>> {
        let mut frontier = addresses.iter().filter(|at| self.is_model_part(at)).cloned().collect::<BTreeSet<_>>();
        let mut roots = BTreeSet::new();
        while !frontier.is_empty() {
            roots.extend(frontier.iter().cloned());
            let parents = frontier.iter().filter_map(|at| crate::parent_location(at)).collect::<BTreeSet<_>>();
            self.load_many(&parents)?;
            roots.extend(parents.iter().filter(|at| self.cards.get(*at).is_some_and(|c|
                c.card_type == crate::CardType::Model && c.facet.is_none()
            )).cloned());
            frontier = parents.into_iter().filter(|at| self.is_model_part(at) && !roots.contains(at)).collect();
        }
        Ok(roots)
    }

    fn owners_many(
        &mut self,
        addresses: &BTreeSet<String>,
        block_borrowers: bool,
    ) -> Result<BTreeSet<String>> {
        let mut roots = self.model_ancestors(addresses)?;
        if block_borrowers {
            let homes = roots.iter().filter(|at| self.cards.get(*at).is_some_and(is_model_head))
                .cloned().collect();
            // A head can also own a part through an import rooted at a sibling whose block
            // rests on the part. The imported home's filing is all that expansion needs.
            roots.extend(self.filed_many(&homes)?.into_values().flatten());
        }
        self.incoming_many(&roots, "WHERE c.card_type = 'model' AND c.model_facet IS NULL")
    }

    fn filed_many(&mut self, heads: &BTreeSet<String>) -> Result<BTreeMap<String, BTreeSet<String>>> {
        let indexed = crate::coord::installed(self.conn);
        let mut filed = heads.iter().map(|at| (at.clone(), BTreeSet::from([at.clone()])))
            .collect::<BTreeMap<_, _>>();
        let mut frontier = heads.iter().map(|at| (at.clone(), at.clone())).collect::<BTreeMap<_, _>>();
        while !frontier.is_empty() {
            let mut rows = Vec::new();
            let legacy_parents = if indexed {
                let row_ids = frontier.keys().filter_map(|at| self.cards.get(at).map(|c| c.row_id))
                    .collect::<Vec<_>>();
                let mut stmt = self.conn.prepare_cached(
                    "SELECT i.card_row FROM json_each(?1) p
                     CROSS JOIN card_identity i ON i.card_row = p.value AND i.status = 'live'",
                )?;
                let indexed_rows = stmt.query_map([json!(row_ids).to_string()], |r| r.get::<_, i64>(0))?
                    .collect::<rusqlite::Result<BTreeSet<_>>>()?;
                // A parent with a live identity can have an empty indexed result. Only
                // parents that lack the identity use the address lookup.
                let (indexed_parents, legacy_parents): (Vec<_>, Vec<_>) = frontier.keys().partition(|at| {
                    self.cards.get(*at).is_some_and(|card| indexed_rows.contains(&card.row_id))
                });
                if !indexed_parents.is_empty() {
                    let mut stmt = self.conn.prepare_cached(FILING_CHILDREN)?;
                    rows = stmt.query_map([json!(indexed_parents).to_string()], filing_children_row)?
                        .collect::<rusqlite::Result<Vec<_>>>()?;
                }
                legacy_parents
            } else {
                frontier.keys().collect()
            };
            if !legacy_parents.is_empty() {
                let mut stmt = self.conn.prepare_cached(
                    "SELECT p.value, c.location, 'side' FROM json_each(?1) p
                     CROSS JOIN cards c ON c.location >= p.value || '|' AND c.location < p.value || '}'"
                )?;
                for row in stmt.query_map([json!(legacy_parents).to_string()], filing_children_row)? {
                    rows.push(row?);
                }
                rows.extend(legacy_parents.into_iter().filter_map(|at| {
                    crate::direct_successor(at).ok().map(|child| (at.clone(), child, "direct".to_string()))
                }));
            }
            let children = rows.into_iter().filter(|(parent, child, edge)| filing_child(&self.cards, parent, child, edge))
                .map(|(parent, child, _)| (child, frontier[&parent].clone())).collect::<BTreeMap<_, _>>();
            self.load_many(&children.keys().cloned().collect())?;
            frontier = children.into_iter().filter(|(child, head)| {
                self.is_model_part(child) && filed.get_mut(head).expect("known filing head").insert(child.clone())
            }).collect();
        }
        Ok(filed)
    }

    fn snapshot(self, revision: u64) -> Result<Snapshot> {
        let cards = self.cards.into_values().collect::<Vec<_>>();
        let rows = cards.iter().map(|card| card.row_id).collect::<Vec<_>>();
        let lock = crate::tree_lock::LockView::read(self.conn, Some(&rows))?;
        Snapshot::from_cards_aliased(cards, lock, revision, self.aliases)?
            .with_filings(self.conn, Some(&rows))
    }
}

fn context_with_cards(
    conn: &Connection,
    addresses: &[String],
    models: bool,
    cards: BTreeMap<String, Card>,
) -> Result<Snapshot> {
    let mut scope = Scope::new(conn)?;
    scope.cards = cards;
    let mut report_heads = BTreeSet::new();
    let mut report_members = BTreeSet::new();
    for at in addresses {
        if !scope.add(at)? {
            continue;
        }
        scope.boundary(at)?;
        scope.children(at)?;
        if let Some(parent) = crate::parent_location(at) {
            scope.add(&parent)?;
        }
        // A register part holds a term row for this Card, and the register that declares the part
        // is the hub the Card is a member of (D187, §8.4): load it so `hubs_of` can report it.
        for source in scope.inbound.get(at).cloned().unwrap_or_default() {
            if let Some(parent) = crate::parent_location(&source) {
                scope.add(&parent)?;
            }
        }
        if models && let Some(head) = scope.heads(at)?.first().cloned() {
            scope.load_model_report(&head, &mut report_heads, &mut report_members)?;
        }
    }
    scope.finish_model_reports(&report_heads, &report_members)?;
    // BTreeMap order preserves the existing navigation/Reverse presentation;
    // the tree endpoint sorts its selected output in ZET address order itself.
    // The selected rows' Lock facts and the archive revision come from the same read, so a scoped
    // view answers the full view's annotations at one revision (R207, S03-AC07).
    let revision = crate::link_index::revision(conn)?;
    Ok(scope.snapshot(revision)?.with_literature_types(crate::literature::stored_types(conn)?))
}

impl Scope<'_> {
    fn load_model_report(
        &mut self,
        head: &str,
        heads: &mut BTreeSet<String>,
        members: &mut BTreeSet<String>,
    ) -> Result<()> {
        heads.insert(head.to_string());
        members.extend(self.members(head)?);
        // A Theory report also needs its units' parts.
        if self.cards[head].form == Some(crate::math::MathForm::Theory) {
            for unit in self.outgoing(head)? {
                if self.cards.get(&unit).is_some_and(crate::math::is_unit_head) {
                    heads.insert(unit.clone());
                    members.extend(self.members(&unit)?);
                }
            }
        }
        Ok(())
    }

    fn finish_model_reports(
        &mut self,
        report_heads: &BTreeSet<String>,
        report_members: &BTreeSet<String>,
    ) -> Result<()> {
        for member in report_members {
            self.boundary(member)?;
            self.owners(member)?;
        }
        let known = self.cards.keys().cloned().collect::<Vec<_>>();
        for at in known {
            self.owners(&at)?;
        }
        // Unit load, used_by and study need incoming users and the incoming users
        // of each citer, including plain Cards. They do not need those users' parts.
        for head in report_heads {
            if !crate::math::is_unit_head(&self.cards[head]) {
                continue;
            }
            let mut citers = BTreeSet::new();
            for source in self.incoming(head)? {
                if !self.cards.contains_key(&source) {
                    continue;
                }
                let owners = self.heads(&source)?;
                citers.insert(owners.first().cloned().unwrap_or(source));
            }
            for citer in citers {
                for source in self.incoming(&citer)? {
                    self.owners(&source)?;
                }
            }
        }
        let units = self
            .cards
            .values()
            .filter(|c| crate::math::is_unit_head(c))
            .map(|c| c.address.clone())
            .collect::<Vec<_>>();
        for unit in units {
            self.theories(&unit)?;
        }
        Ok(())
    }
}

fn log_large_context(
    root: &Path,
    name: &str,
    snapshot: &Snapshot,
    started: std::time::Instant,
    revision: u64,
) {
    if snapshot.cards.len() >= 200 {
        let _ = crate::log_event(
            root,
            &format!(
                "read {name}: context_cards={} revision={revision} elapsed_ms={}",
                snapshot.cards.len(),
                started.elapsed().as_millis()
            ),
        );
    }
}

fn model_read_value(snapshot: &Snapshot, at: &str, identity: &Value) -> Option<Value> {
    let mut model = snapshot.model(at)?;
    model["archive_revision"] = json!(snapshot.revision());
    model["archive_identity"] = identity.clone();
    let body = |address: &str| snapshot.parsed.get(address).map_or("", |p| p.body.as_ref());
    if let Some(head) = model["head"]["address"].as_str() {
        let card_id = snapshot
            .by_address
            .get(head)
            .and_then(|card| snapshot.filing(card.row_id))
            .map(|filing| filing.card_id.as_str());
        let head_body = body(head);
        model["head"]["body"] = json!(head_body);
        model["head"]["card_id"] = json!(card_id);
    }
    if let Some(parts) = model["parts"].as_array_mut() {
        for part in parts {
            if let Some(at) = part["address"].as_str() {
                part["body"] = json!(body(at));
            }
        }
    }
    Some(model)
}

pub(crate) fn model(root: &Path, at: &str) -> Result<Value> {
    let started = std::time::Instant::now();
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let target = crate::coord::canonical(&tx, at)?
        .with_context(|| format!("card `{at}` does not exist"))?;
    let revision = crate::link_index::revision(&tx)?;
    let card = crate::load_card(&tx, &target)?;
    let snapshot = if is_model_head(&card) {
        let mut scope = Scope::new(&tx)?;
        scope.cards.insert(target.clone(), card);
        model_context_many(&mut scope, &BTreeSet::from([target.clone()]))?;
        scope.snapshot(revision)?
    } else {
        context_with_cards(
            &tx,
            std::slice::from_ref(&target),
            true,
            BTreeMap::from([(target.clone(), card)]),
        )?
    };
    let identity = archive_identity(&tx, root)?;
    let model = model_read_value(&snapshot, &target, &identity).with_context(|| {
        format!("`{at}` is not a Model Card or Model part; set type `model` first")
    })?;
    log_large_context(root, "get_model", &snapshot, started, revision);
    tx.commit()?;
    Ok(model)
}

fn is_model_head(card: &Card) -> bool {
    card.card_type == crate::CardType::Model && card.facet.is_none()
        && !crate::coord::is_handle(&card.address)
}

// Read every head's authored imports once for boundary discovery. The final Snapshot builds
// and retains the report indexes on demand for the entire request.
fn model_members_many(scope: &mut Scope<'_>, heads: &BTreeSet<String>) -> Result<BTreeSet<String>> {
    let mut imports = BTreeMap::new();
    let mut import_targets = BTreeSet::new();
    let mut members = heads.clone();
    for at in heads {
        let body = crate::parse_card_text(&scope.cards[at].text)?.body;
        let lines = crate::model::import_lines(&body);
        let declared = lines.iter().filter_map(crate::model::ImportLine::link_target)
            .map(|at| scope.canonical_link(at)).collect::<BTreeSet<_>>();
        for link in crate::link::LinkBody::parse(&body)?.occurrences() {
            if link.form == crate::link::LinkForm::Ordinary {
                let target = scope.canonical_link(link.target);
                if scope.is_model_part(&target) && !declared.contains(&target) {
                    members.insert(target);
                }
            }
        }
        import_targets.extend(declared);
        if !lines.is_empty() {
            imports.insert(at, lines);
        }
    }
    scope.load_many(&import_targets)?;
    scope.model_ancestors(&import_targets)?;
    let mut filing_heads = heads.clone();
    filing_heads.extend(import_targets.iter().filter_map(|at| scope.filed_head(at)));
    let filed = scope.filed_many(&filing_heads)?;
    for head in heads {
        members.extend(filed[head].iter().cloned());
    }
    for (head, lines) in imports {
        // Block expansion needs only the home of each declared root. Reuse the model's
        // authored import rules without rebuilding a filing index across all loaded Cards.
        let homes = lines.iter().filter_map(crate::model::ImportLine::link_target)
            .filter_map(|at| scope.filed_head(&scope.canonical_link(at)))
            .collect::<BTreeSet<_>>();
        let cards = homes.iter().flat_map(|home| &filed[home]).map(|at| (at.clone(), scope.cards[at].clone()))
            .collect::<BTreeMap<_, _>>();
        let bodies = cards.iter().map(|(at, card)| Ok((at.as_str(), crate::parse_card_text(&card.text)?.body)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        let resolve = |at: &str| scope.canonical_link(at);
        for import in crate::model::expand_imports_with(
            head, &lines, &cards, &|at| bodies.get(at).map_or("", |body| body.as_ref()), &resolve,
        ) {
            members.extend(import.block.into_iter().chain(import.closure));
        }
    }
    Ok(members)
}

fn first_linking_models(scope: &mut Scope<'_>, unfiled: &BTreeSet<String>) -> Result<BTreeMap<String, String>> {
    // An unfiled part has no home from which it can be imported. Its first owner is the
    // earliest head that takes it by an ordinary Link outside an import declaration.
    let mut candidates = scope.owners_many(unfiled, false)?.into_iter().collect::<Vec<_>>();
    candidates.sort_by(|a, b| crate::model::address_order(a, b));
    let mut first = BTreeMap::new();
    for head in candidates.into_iter().filter(|at| scope.cards.get(at).is_some_and(is_model_head)) {
        let body = crate::parse_card_text(&scope.cards[&head].text)?.body;
        let declared = crate::model::import_lines(&body);
        let declared = declared.iter().filter_map(crate::model::ImportLine::link_target)
            .map(|at| scope.canonical_link(at)).collect::<BTreeSet<_>>();
        for link in crate::link::LinkBody::parse(&body)?.occurrences() {
            let target = scope.canonical_link(link.target);
            if link.form == crate::link::LinkForm::Ordinary && unfiled.contains(&target) && !declared.contains(&target) {
                first.entry(target).or_insert_with(|| head.clone());
            }
        }
    }
    Ok(first)
}

fn model_context_many(scope: &mut Scope<'_>, requested: &BTreeSet<String>) -> Result<()> {
    let mut heads = requested.clone();
    let theories = requested.iter().filter(|at| scope.cards[*at].form == Some(crate::math::MathForm::Theory))
        .cloned().collect();
    let theory_targets = scope.outgoing_many(&theories)?;
    heads.extend(theory_targets.into_iter().filter(|at| scope.cards.get(at).is_some_and(crate::math::is_unit_head)));

    let mut outgoing = scope.outgoing_many(&heads)?;
    let members = model_members_many(scope, &heads)?;
    outgoing.extend(scope.outgoing_many(&members.difference(&heads).cloned().collect())?);
    let sources = scope.incoming_many(&members, "")?;
    // Navigation context for requested heads and the parents of incoming sources.
    let parents = requested.iter().chain(&sources).filter_map(|at| crate::parent_location(at)).collect();
    scope.load_many(&parents)?;
    let known = members.into_iter().chain(outgoing).chain(sources).chain(parents).collect();
    scope.owners_many(&known, true)?;

    let units = heads.into_iter().filter(|at| crate::math::is_unit_head(&scope.cards[at])).collect();
    let sources = scope.incoming_many(&units, "")?;
    let mut citers = BTreeSet::new();
    let mut unfiled = BTreeSet::new();
    for at in sources {
        if let Some(home) = scope.filed_head(&at) {
            citers.insert(home);
        } else if scope.is_model_part(&at) {
            unfiled.insert(at);
        } else {
            citers.insert(at);
        }
    }
    let mut linking_models = first_linking_models(scope, &unfiled)?;
    citers.extend(unfiled.into_iter().map(|at| linking_models.remove(&at).unwrap_or(at)));
    let users = scope.incoming_many(&citers, "")?;
    scope.owners_many(&users, false)?;
    let units_and_citers = scope.cards.values().filter(|card| crate::math::is_unit_head(card))
        .map(|card| card.address.clone()).chain(citers).collect();
    scope.incoming_many(&units_and_citers, "WHERE c.math_form = 'theory'")?;
    Ok(())
}

fn head_cards(conn: &Connection, snapshot: &Snapshot, heads: &BTreeSet<String>) -> Result<Value> {
    let (joins, exists) = if crate::coord::installed(conn) {
        (LINK_TARGET_JOINS, "COALESCE(t.workspace, i.owner_workspace) IS NOT NULL")
    } else {
        ("LEFT JOIN cards t ON t.location = l.target OR t.citation_key = l.target", "t.row_id IS NOT NULL")
    };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT l.target, l.kind, {exists}, l.source FROM json_each(?1) h
         CROSS JOIN links l ON l.source = h.value {joins} ORDER BY l.source, l.ord"
    ))?;
    let mut facts = BTreeMap::<String, Vec<LinkFact>>::new();
    for row in stmt.query_map([json!(heads).to_string()], |r| Ok((r.get::<_, String>(3)?, link_fact_row(r)?)))? {
        let (at, fact) = row?;
        facts.entry(at).or_default().push(fact);
    }
    let mut result = serde_json::Map::new();
    for at in heads {
        let card = &snapshot.by_address[at];
        let mut value = parsed_text_value(
            card, &snapshot.parsed[at], snapshot.filing_tree(card), snapshot.lock(), TermLinks::Raw,
        );
        attach_link_facts(&mut value, facts.remove(at).unwrap_or_default().into_iter().map(Ok))?;
        value["edge"] = json!(crate::ops::edge(card));
        value["parent_address"] = json!(crate::parent_location(at).filter(|parent| snapshot.by_address.contains_key(parent)));
        result.insert(at.clone(), value);
    }
    Ok(Value::Object(result))
}

pub(crate) fn tree_models(
    root: &Path,
    tree: &str,
    heads: &[String],
    include_bodies: bool,
    expected_archive_revision: Option<i64>,
) -> Result<Value> {
    let started = std::time::Instant::now();
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let identity = archive_identity(&tx, root)?;
    let revision = crate::link_index::revision(&tx)?;
    let observed = i64::try_from(revision).context("archive revision exceeds SQLite integer range")?;
    if let Some(expected) = expected_archive_revision && expected != observed {
        return Err(RevisionDrift { expected, observed }.into());
    }
    let mut scope = Scope::new(&tx)?;
    let (from, predicate, params) = tree_card_selection(&tx, tree)?;
    {
        let mut stmt = tx.prepare(&format!("SELECT {SCOPED_CARD_COLUMNS} {from} WHERE {predicate}"))?;
        for card in stmt.query_map(rusqlite::params_from_iter(&params), crate::card_from_row)? {
            let card = card?;
            scope.cards.insert(card.address.clone(), card);
        }
    }
    let mut missing = Vec::new();
    let ordered = if heads.is_empty() {
        let mut ordered = scope.cards.values().filter(|c| is_model_head(c)).map(|c| c.address.clone()).collect::<Vec<_>>();
        ordered.sort_by(|a, b| crate::model::address_order(a, b));
        ordered
    } else {
        let canonical = heads.iter().map(|at| scope.canonical_link(at)).collect::<Vec<_>>();
        scope.load_many(&canonical.iter().cloned().collect())?;
        let mut ordered = Vec::new();
        for (spelling, at) in heads.iter().zip(canonical) {
            if scope.cards.get(&at).is_some_and(is_model_head) {
                ordered.push(at);
            } else {
                missing.push(spelling);
            }
        }
        ordered
    };
    let requested = ordered.iter().cloned().collect();
    model_context_many(&mut scope, &requested)?;
    let snapshot = scope.snapshot(revision)?;
    let models = ordered.iter()
        .map(|at| model_read_value(&snapshot, at, &identity)
            .with_context(|| format!("missing Model Card `{at}` from tree read")))
        .collect::<Result<Vec<_>>>()?;
    let mut value = json!({
        "tree": tree, "archive_identity": identity, "archive_revision": revision,
        "complete": true, "missing": missing, "count": models.len(), "models": models,
    });
    if include_bodies {
        value["head_cards"] = head_cards(&tx, &snapshot, &requested)?;
    }
    log_large_context(root, "get_tree_models", &snapshot, started, revision);
    tx.commit()?;
    Ok(value)
}

/// The identity and Home Tree needed to select a live Card without fetching its authored text.
#[derive(Clone, Debug)]
pub(crate) struct LiveCard {
    pub(crate) row_id: i64,
    pub(crate) address: String,
    pub(crate) card_id: Option<String>,
    pub(crate) tree: String,
}

#[derive(Debug)]
pub(crate) enum ReadTarget {
    LiveCard {
        card: LiveCard,
        coord_id: Option<String>,
    },
    SecondaryCoord {
        card: LiveCard,
        coord_id: String,
    },
    MissingCoord {
        coord_id: String,
        card_id: String,
        host_tree: String,
        last_address: String,
        last_title: String,
    },
    Missing {
        removed_coord_id: Option<String>,
    },
}

// Every lookup uses the Filing Coordinate for the Home Tree. An exact stored address can also
// be a permanent Handle whose origin Tree is elsewhere.
const LIVE_CARD_SELECTION: &str = "SELECT c.row_id, COALESCE(c.location, c.citation_key),
    i.card_id, home.public_key, i.filing_coord_id
    FROM cards c
    LEFT JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
    LEFT JOIN coordinates f ON f.coord_id = i.filing_coord_id
    LEFT JOIN trees home ON home.tree_id = f.tree_id";

fn live_card_selection(row: &rusqlite::Row<'_>) -> rusqlite::Result<(LiveCard, Option<String>)> {
    let address: String = row.get(1)?;
    let card_id: Option<String> = row.get(2)?;
    let tree = if card_id.is_some() || crate::coord::is_handle(&address) {
        row.get(3)?
    } else {
        crate::tree_id(&address).to_string()
    };
    let card = LiveCard {
        row_id: row.get(0)?,
        address,
        card_id,
        tree,
    };
    Ok((card, row.get(4)?))
}

pub(crate) fn resolve(conn: &Connection, spelling: &str) -> Result<ReadTarget> {
    use crate::coord;
    if let Some(id) = coord::place_bookmark(spelling) {
        return resolve_bookmark(conn, id);
    }
    if let Some((card, _)) = conn.prepare_cached(&format!(
        "{LIVE_CARD_SELECTION} WHERE c.location = ?1 OR c.citation_key = ?1",
    ))?.query_row([spelling], live_card_selection).optional()? {
        return Ok(ReadTarget::LiveCard { card, coord_id: None });
    }
    if let Some((card, _)) = conn.prepare_cached(&format!(
        "{LIVE_CARD_SELECTION} JOIN card_handles h ON h.card_id = i.card_id WHERE h.handle = ?1",
    ))?.query_row([spelling], live_card_selection).optional()? {
        return Ok(ReadTarget::LiveCard { card, coord_id: None });
    }
    if coord::is_uuid(spelling) {
        return resolve_bookmark(conn, spelling);
    }
    if spelling.contains('/') && !spelling.contains('+') {
        // The topology resolver exposes absence as Option-context messages. SQL errors and
        // corrupt paths arrive as different errors and propagate to the caller.
        let absent_coordinate = format!("Coordinate {spelling} does not exist");
        let absent_tree = format!("Tree {spelling} does not exist");
        match coord::resolve_coordinate_path(conn, spelling) {
            Ok(row) => return resolve_placement(conn, row),
            Err(err) if err.downcast_ref::<String>()
                .is_some_and(|message| message == &absent_coordinate || message == &absent_tree) => {}
            Err(err) => return Err(err),
        }
    }
    Ok(ReadTarget::Missing { removed_coord_id: None })
}

/// The GUI Card reader treats a Card UUID as identity before interpreting its spelling.
pub(crate) fn resolve_card_identity_first(conn: &Connection, spelling: &str) -> Result<ReadTarget> {
    if crate::coord::is_uuid(spelling)
        && let Some(identity) = crate::coord::identity(conn, spelling)?
    {
        return match identity.card_row.filter(|_| identity.live) {
            Some(row) => {
                let (card, _) = conn.prepare_cached(&format!(
                    "{LIVE_CARD_SELECTION} WHERE c.row_id = ?1",
                ))?.query_row([row], live_card_selection)?;
                Ok(ReadTarget::LiveCard { card, coord_id: None })
            }
            None => Ok(ReadTarget::Missing { removed_coord_id: None }),
        };
    }
    resolve(conn, spelling)
}

fn resolve_bookmark(conn: &Connection, id: &str) -> Result<ReadTarget> {
    if let Some(row) = crate::coord::coordinate(conn, id)? {
        return resolve_placement(conn, row);
    }
    let removed_coord_id = conn.query_row(
        "SELECT coord_id FROM retired_coordinates WHERE coord_id = ?1",
        [id], |row| row.get(0),
    ).optional()?;
    Ok(ReadTarget::Missing { removed_coord_id })
}

fn resolve_placement(conn: &Connection, row: crate::coord::Placement) -> Result<ReadTarget> {
    let identity = crate::coord::identity(conn, &row.card_id)?.context("unknown Card")?;
    if !identity.live {
        let host = crate::coord::tree_by_id(conn, &row.tree_id)?
            .context("Missing Coordinate's Tree is missing")?;
        return Ok(ReadTarget::MissingCoord {
            coord_id: row.coord_id, card_id: row.card_id, host_tree: host.public_key,
            last_address: identity.last_address, last_title: identity.last_title,
        });
    }
    let row_id = identity.card_row.context("live Card has no row")?;
    let (card, filing_coord_id) = conn.prepare_cached(&format!(
        "{LIVE_CARD_SELECTION} WHERE c.row_id = ?1",
    ))?.query_row([row_id], live_card_selection)?;
    if filing_coord_id.as_deref() == Some(row.coord_id.as_str()) {
        Ok(ReadTarget::LiveCard { card, coord_id: Some(row.coord_id) })
    } else {
        Ok(ReadTarget::SecondaryCoord { card, coord_id: row.coord_id })
    }
}

impl ReadTarget {
    pub(crate) fn live(&self) -> Option<(&LiveCard, Option<&str>)> {
        match self {
            Self::LiveCard { card, coord_id } => Some((card, coord_id.as_deref())),
            Self::SecondaryCoord { card, coord_id } => Some((card, Some(coord_id))),
            _ => None,
        }
    }

    fn require_live(&self, at: &str) -> Result<(&LiveCard, Option<&str>)> {
        if let Some(live) = self.live() {
            return Ok(live);
        }
        match self {
            Self::MissingCoord { last_address, last_title, .. } => bail!(
                "missing mount (Missing Coordinate): the Card at `{at}` was deleted (last `{last_address}`: {last_title})",
            ),
            Self::Missing { removed_coord_id: Some(id) } => {
                let name = if at.starts_with("place:") { "placement" } else { "coordinate" };
                bail!("{name} removed: {id}");
            }
            _ if at.contains('+') && crate::coord::is_coordinate(at) => {
                bail!("{}", crate::coord::coordinate_link_hint(at));
            }
            _ if crate::coord::is_uuid(at) || crate::coord::is_coordinate(at) => {
                bail!("Coordinate {at} does not exist");
            }
            _ => {
                if let Some(id) = crate::coord::place_bookmark(at) {
                    bail!("placement does not exist: {id}");
                }
                bail!("card `{at}` does not exist");
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct GuiInbound {
    pub(crate) all: Vec<String>,
    pub(crate) ordinary: Vec<String>,
    pub(crate) terms: Vec<String>,
    pub(crate) all_count: usize,
    pub(crate) ordinary_count: usize,
    pub(crate) term_count: usize,
    pub(crate) near: Option<Vec<String>>,
}

/// Select the navigation heads through the target index. Counts don't require loading source text.
fn gui_inbound(
    conn: &Connection,
    card: &LiveCard,
    limit: usize,
) -> Result<(GuiInbound, BTreeSet<String>)> {
    let mut statement = conn.prepare_cached(&format!(
        "WITH sources AS (
            SELECT l.source, MAX(l.kind IS NULL OR l.kind <> 'term') AS ordinary,
                   MAX(l.kind IS 'term') AS term
            FROM links l INDEXED BY links_by_target
            WHERE l.target IN ({LINK_TARGET_SPELLINGS}) GROUP BY l.source
         )
         SELECT s.source, s.ordinary, s.term, COALESCE(t.public_key, '') = ?2,
                c.card_type = 'hub' OR EXISTS (
                    SELECT 1 FROM coordinates p
                    JOIN card_identity pi ON pi.filing_coord_id = p.coord_id AND pi.status = 'live'
                    JOIN cards pc ON pc.row_id = pi.card_row
                    WHERE p.coord_id = f.parent_coord_id AND pc.hub_level = 'register'
                )
         FROM sources s
         JOIN cards c ON c.location = s.source OR c.citation_key = s.source
         LEFT JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
         LEFT JOIN coordinates f ON f.coord_id = i.filing_coord_id
         LEFT JOIN trees t ON t.tree_id = f.tree_id
         ORDER BY s.source"
    ))?;
    let mut rows = statement.query(rusqlite::params![card.address, card.tree])?;
    let mut inbound = GuiInbound::default();
    let mut near = Vec::new();
    let mut hubs = BTreeSet::new();
    while let Some(row) = rows.next()? {
        let source: String = row.get(0)?;
        inbound.all_count += 1;
        if inbound.all.len() < limit {
            inbound.all.push(source.clone());
        }
        if row.get::<_, bool>(1)? {
            inbound.ordinary_count += 1;
            if inbound.ordinary.len() < limit {
                inbound.ordinary.push(source.clone());
            }
        }
        if row.get::<_, bool>(2)? {
            inbound.term_count += 1;
            if inbound.terms.len() < limit {
                inbound.terms.push(source.clone());
            }
        }
        if near.len() <= 16 && row.get::<_, bool>(3)? {
            near.push(source.clone());
        }
        if row.get::<_, bool>(4)? {
            hubs.insert(source);
        }
    }
    inbound.near = (near.len() <= 16).then_some(near);
    Ok((inbound, hubs))
}

impl Scope<'_> {
    fn add_authored_targets(&mut self, address: &str) -> Result<()> {
        let parsed = crate::parse_card_text(&self.cards[address].text)?;
        let links = crate::link::LinkBody::parse(&parsed.body)?;
        for target in links.occurrences().iter().map(|link| link.target).collect::<BTreeSet<_>>() {
            self.add_spelling(target)?;
        }
        Ok(())
    }

    fn add_spelling(&mut self, spelling: &str) -> Result<()> {
        if let Some(address) = crate::coord::canonical(self.conn, spelling)? {
            self.add(&address)?;
            if address != spelling {
                self.aliases.insert(spelling.to_string(), address);
            }
        }
        Ok(())
    }

    fn add_term_ancestors(&mut self) -> Result<()> {
        let terms = self.cards.values()
            .filter(|card| card.card_type == crate::CardType::Term && card.term_name.is_some())
            .map(|card| card.address.clone()).collect::<Vec<_>>();
        for term in terms {
            let mut current = crate::parent_location(&term);
            while let Some(at) = current {
                if !self.add(&at)? {
                    break;
                }
                let parent = &self.cards[&at];
                if parent.card_type != crate::CardType::Term || parent.term_name.is_none() {
                    break;
                }
                current = crate::parent_location(&at);
            }
        }
        Ok(())
    }

    fn gui_projection(mut self, revision: u64) -> Result<Snapshot> {
        self.add_term_ancestors()?;
        let rows = self.cards.values().map(|card| card.row_id).collect::<Vec<_>>();
        let mut query = self.conn.prepare_cached(
            "SELECT h.handle, COALESCE(c.location, c.citation_key) FROM json_each(?1) r
             CROSS JOIN cards c ON c.row_id = r.value
             JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
             JOIN card_handles h ON h.card_id = i.card_id",
        )?;
        for alias in query.query_map([json!(rows).to_string()], |row| Ok((row.get(0)?, row.get(1)?)))? {
            let (handle, address) = alias?;
            self.aliases.insert(handle, address);
        }
        drop(query);
        let mut types = BTreeMap::new();
        for book in self.cards.values().filter(|card| card.is_lit) {
            types.insert(book.row_id, crate::literature::stored_type(self.conn, book.row_id)?);
        }
        Ok(self.snapshot(revision)?.with_literature_types(types))
    }
}

/// A local projection for the Card renderer. The shared formatting code only sees rows
/// selected in this request's transaction.
pub(crate) fn gui_card_context(
    conn: &Connection,
    live: &LiveCard,
    card: Card,
    extra_targets: &BTreeSet<String>,
    inbound_limit: usize,
    all_sides: bool,
    via: Option<&str>,
    revision: u64,
) -> Result<(Snapshot, GuiInbound, usize)> {
    let mut scope = Scope::empty(conn);
    let at = live.address.as_str();
    let mut sides_count = 0;
    if !crate::is_tree_root(&card) {
        let prefix = format!("{at}|");
        let mut sides = conn.prepare_cached(
            "SELECT location FROM cards WHERE location >= ?1 AND location < ?2 ORDER BY location",
        )?;
        for side in sides.query_map(rusqlite::params![prefix, format!("{at}}}")], |row| row.get::<_, String>(0))? {
            let side = side?;
            if side.strip_prefix(&prefix).is_some_and(crate::valid_side_label) {
                if all_sides || sides_count == 0 {
                    scope.add(&side)?;
                }
                sides_count += 1;
            }
        }
    }
    let model = card.card_type == crate::CardType::Model && !crate::coord::is_handle(at);
    scope.cards.insert(at.to_string(), card);
    for address in crate::parent_location(at).into_iter().chain(crate::direct_successor(at).ok()) {
        scope.add(&address)?;
    }
    scope.add_authored_targets(at)?;
    for target in extra_targets {
        scope.add_spelling(target)?;
    }
    let (inbound, hubs) = gui_inbound(conn, live, inbound_limit)?;
    for source in inbound.all.iter().chain(&inbound.ordinary).chain(&inbound.terms) {
        scope.add(source)?;
    }
    for source in hubs {
        scope.add(&source)?;
        scope.add_authored_targets(&source)?;
        if let Some(parent) = crate::parent_location(&source)
            && scope.add(&parent)?
            && scope.cards[&parent].card_type == crate::CardType::Hub
        {
            scope.add_authored_targets(&parent)?;
        }
    }
    if model {
        if let Some(via) = via {
            scope.add_spelling(via)?;
        }
        let mut report_heads = BTreeSet::new();
        let mut report_members = BTreeSet::new();
        for head in scope.heads(at)? {
            scope.load_model_report(&head, &mut report_heads, &mut report_members)?;
        }
        scope.finish_model_reports(&report_heads, &report_members)?;
    }
    Ok((scope.gui_projection(revision)?, inbound, sides_count))
}

/// Keep the GUI's summary shape for a batch of SQL-resolved identities.
pub(crate) fn gui_resolved_summaries(
    conn: &Connection,
    addresses: &BTreeMap<String, LiveCard>,
    stamp: crate::link_index::ArchiveStamp,
    styles: crate::card_style::ArchiveStyles,
) -> Result<(BTreeMap<String, Value>, serde_json::Map<String, Value>)> {
    if addresses.is_empty() {
        return Ok((BTreeMap::new(), serde_json::Map::new()));
    }
    let mut scope = Scope::empty(conn);
    let mut inbound = BTreeMap::new();
    let mut count = conn.prepare_cached(&format!(
        "SELECT COUNT(DISTINCT source) FROM links INDEXED BY links_by_target
         WHERE target IN ({LINK_TARGET_SPELLINGS})"
    ))?;
    for live in addresses.values() {
        let at = &live.address;
        if inbound.contains_key(at) {
            continue;
        }
        scope.add(at)?;
        scope.add_authored_targets(at)?;
        scope.owners(at)?;
        inbound.insert(at.clone(), count.query_row([at], |row| row.get::<_, usize>(0))?);
    }
    let projection = scope.gui_projection(stamp.revision)?.with_reloaded_styles(stamp, styles);
    let mut dictionary = serde_json::Map::new();
    let summaries = addresses.iter().map(|(requested, live)| {
        let mut summary = projection.summary(&projection.by_address[&live.address]);
        summary["inbound"] = json!(inbound[&live.address]);
        projection.collect_styles(&mut dictionary, &summary);
        (requested.clone(), summary)
    }).collect();
    Ok((summaries, dictionary))
}

fn add_read_identity(value: &mut Value, requested: &str, card: &LiveCard, coord_id: Option<&str>) {
    value["requested"] = json!(requested);
    value["card_id"] = json!(card.card_id);
    value["tree"] = json!(card.tree);
    if let Some(id) = coord_id {
        value["coord_id"] = json!(id);
    }
}

/// Preserve the address lookup used by planning callers, including ordinary absent addresses.
pub(crate) fn read_address(
    conn: &Connection,
    at: &str,
) -> Result<(String, Option<crate::coord::Placement>)> {
    let target = resolve(conn, at)?;
    if matches!(target, ReadTarget::Missing { removed_coord_id: None })
        && !crate::coord::is_uuid(at) && !crate::coord::is_coordinate(at)
        && crate::coord::place_bookmark(at).is_none()
    {
        return Ok((at.to_string(), None));
    }
    let (card, id) = target.require_live(at)?;
    let coordinate = id.map(|id| crate::coord::coordinate(conn, id)).transpose()?.flatten();
    Ok((card.address.clone(), coordinate))
}

fn decorate_style_permissions(
    value: &mut Value,
    scope: Option<&WriteScope>,
    card: &Card,
    filing: Option<&CardFiling>,
) {
    let style_card = scope.zip(filing).is_some_and(|(scope, home)| {
        scope.can_style_card(
            Access::Agent,
            &home.card_id,
            home.workspace,
            card.card_type,
            home.role,
        )
    });
    let style_tree = scope.zip(filing).is_some_and(|(scope, home)| {
        scope.can_style_tree(Access::Agent, home.workspace)
    });
    value["can_style_card"] = json!(style_card);
    value["can_style_tree"] = json!(style_tree);
}

pub(crate) fn card(root: &Path, at: &str, term_links: TermLinks, scope: &WriteScope) -> Result<Value> {
    let started = std::time::Instant::now();
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let scope = scope.style_scope(&tx)?;
    let target = resolve(&tx, at)?;
    let (live, coord_id) = target.require_live(at)?;
    let snapshot = context(&tx, std::slice::from_ref(&live.address), true)?
        .with_card_styles(&tx)?;
    let mut result = card_value(&snapshot, &live.address, term_links)?;
    snapshot.decorate_appearance(&mut result, live.row_id);
    let mut styles = serde_json::Map::new();
    snapshot.collect_styles(&mut styles, &result);
    add_read_identity(&mut result, at, live, coord_id);
    if let Some(card) = snapshot.by_address.get(&live.address) {
        decorate_style_permissions(&mut result, scope, card, snapshot.filing(card.row_id));
        attach_term_facts(&tx, &mut result, card)?;
    }
    if let Some(id) = coord_id {
        let station = crate::coord::coordinate(&tx, id)?.context("Coordinate is missing")?;
        let coordinate = crate::connection::station_context(&tx, Access::Agent, &station, scope)?;
        snapshot.collect_styles(&mut styles, &coordinate);
        result["station"] = coordinate.clone();
        result["coordinate"] = coordinate;
    }
    result["styles"] = Value::Object(styles);
    let revision = crate::link_index::revision(&tx)?;
    result["archive_revision"] = json!(revision);
    result["archive_identity"] = archive_identity(&tx, root)?;
    log_large_context(root, "get_card", &snapshot, started, revision);
    tx.commit()?;
    Ok(result)
}

/// The computed Term facts of one Card (S08, #150): its `term_role`, the `term_list` it belongs
/// to and how many stored Term uses name it. A Card of another type carries none, so every Card
/// read keeps its existing shape.
fn attach_term_facts(conn: &Connection, value: &mut Value, card: &Card) -> Result<()> {
    if let Some(facts) = crate::term::facts(conn, card)?
        && let Some(fields) = facts.as_object()
    {
        for (key, field) in fields {
            value[key] = field.clone();
        }
    }
    Ok(())
}

/// The computed structure of one Term list (S08, #150): its table rows, heads, parts, unfiled
/// Cards, Term uses, coverage and faults, read in one transaction together with the revision and
/// archive identity they describe.
pub(crate) fn terms(root: &Path, at: &str) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let mut value = crate::term::structure(&tx, at)?;
    let identity = archive_identity(&tx, root)?;
    value["archive_revision"] = json!(crate::link_index::revision(&tx)?);
    value["archive_identity"] = identity;
    tx.commit()?;
    Ok(value)
}

/// The computed structure of one Cited list (#217): its rows, Cited Cards, unfiled Cards, faults
/// and coverage, read in one transaction with the revision and archive identity they describe.
pub(crate) fn cited(root: &Path, at: &str) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let mut value = crate::cited::structure(&tx, at)?;
    let identity = archive_identity(&tx, root)?;
    value["archive_revision"] = json!(crate::link_index::revision(&tx)?);
    value["archive_identity"] = identity;
    tx.commit()?;
    Ok(value)
}

pub(crate) fn cards(
    root: &Path,
    addresses: &[String],
    text: bool,
    term_links: TermLinks,
    canonical_links: bool,
    scope: &WriteScope,
) -> Result<Value> {
    let started = std::time::Instant::now();
    if addresses.len() > 200 {
        return Err(Limit {
            kind: "addresses",
            limit: 200,
            actual: addresses.len(),
        }
        .into());
    }
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let (mut result, snapshot) = cards_at(&tx, addresses, text, term_links, canonical_links, scope)?;
    let identity = archive_identity(&tx, root)?;
    result["check_contract"] = contract_value(&tx, &identity)?;
    result["archive_identity"] = identity;
    let revision = crate::link_index::revision(&tx)?;
    result["archive_revision"] = json!(revision);
    if let Some(snapshot) = &snapshot {
        log_large_context(root, "get_cards", snapshot, started, revision);
    }
    tx.commit()?;
    Ok(result)
}

fn cards_at(
    conn: &Connection,
    addresses: &[String],
    text: bool,
    term_links: TermLinks,
    canonical_links: bool,
    scope: &WriteScope,
) -> Result<(Value, Option<Snapshot>)> {
    let scope = scope.style_scope(conn)?;
    let mut targets = BTreeMap::new();
    let mut cards = BTreeMap::new();
    let mut loaded_rows = BTreeSet::new();
    for at in addresses.iter().map(String::as_str).collect::<BTreeSet<_>>() {
        let target = resolve(conn, at)?;
        if let Some((live, _)) = target.live()
            && loaded_rows.insert(live.row_id)
        {
            cards.insert(live.address.clone(), crate::load_card(conn, &live.address)?);
        }
        targets.insert(at, target);
    }
    let mut projections = BTreeMap::new();
    let mut dictionary = serde_json::Map::new();
    let snapshot = if text {
        let rows = cards.values().map(|card| card.row_id).collect::<Vec<_>>();
        let lock = crate::tree_lock::LockView::read(conn, Some(&rows))?;
        let filings = crate::card_style::read_filings(conn, Some(&rows))?;
        let styles = crate::card_style::read_archive_styles(conn)?;
        for (address, card) in &cards {
            let mut value = text_facts_with_links(conn, card, &lock, term_links, canonical_links)?;
            let filing = filings.get(&card.row_id);
            styles.decorate_station(&mut value, filing);
            decorate_style_permissions(&mut value, scope, card, filing);
            attach_term_facts(conn, &mut value, card)?;
            styles.collect_styles(&mut dictionary, &value);
            projections.insert(address.clone(), value);
        }
        None
    } else {
        let resolved = cards.keys().cloned().collect::<Vec<_>>();
        let snapshot = context_with_cards(conn, &resolved, true, cards)?
            .with_card_styles(conn)?;
        for address in resolved {
            let mut value = card_value(&snapshot, &address, term_links)?;
            let card = &snapshot.by_address[&address];
            snapshot.decorate_station(&mut value, card.row_id);
            decorate_style_permissions(&mut value, scope, card, snapshot.filing(card.row_id));
            attach_term_facts(conn, &mut value, card)?;
            snapshot.collect_styles(&mut dictionary, &value);
            projections.insert(address, value);
        }
        Some(snapshot)
    };
    let mut values = Vec::new();
    let mut missing = Vec::new();
    let mut missing_coordinates = Vec::new();
    let mut removed_coordinates = Vec::new();
    for at in addresses {
        let target = &targets[at.as_str()];
        if let Some((live, coord_id)) = target.live() {
            let mut value = projections[&live.address].clone();
            add_read_identity(&mut value, at, live, coord_id);
            values.push(value);
            continue;
        }
        missing.push(at);
        match target {
            ReadTarget::MissingCoord { coord_id, card_id, host_tree, last_address, last_title } => {
                missing_coordinates.push(json!({
                    "requested": at, "coord_id": coord_id, "card_id": card_id,
                    "host_tree": host_tree, "last_address": last_address, "last_title": last_title,
                    "style_ids": [], "tree_style_id": null,
                }));
            }
            ReadTarget::Missing { removed_coord_id: Some(id) } => {
                removed_coordinates.push(json!({"requested": at, "coord_id": id}));
            }
            _ => {}
        }
    }
    let mut result = json!({
        "cards": values, "complete": missing.is_empty(), "missing": missing,
        "missing_coordinates": missing_coordinates, "styles": dictionary,
    });
    if !removed_coordinates.is_empty() {
        result["removed_coordinates"] = json!(removed_coordinates);
    }
    term_links.mark(&mut result);
    Ok((result, snapshot))
}

fn tree_addresses(conn: &Connection, tree: &str) -> Result<Vec<String>> {
    let (from, predicate, params) = tree_card_selection(conn, tree)?;
    let mut statement = conn.prepare_cached(&format!(
        "SELECT COALESCE(c.location, c.citation_key) {from} WHERE {predicate}"
    ))?;
    let mut addresses = statement
        .query_map(rusqlite::params_from_iter(&params), |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    addresses.sort_by(|a, b| crate::model::address_order(a, b));
    Ok(addresses)
}

pub(crate) fn tree(root: &Path, tree: &str, bodies: bool, term_links: TermLinks) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let value = tree_in_tx(&tx, root, tree, bodies, term_links)?;
    tx.commit()?;
    Ok(value)
}

fn tree_in_tx(tx: &Connection, root: &Path, tree: &str, bodies: bool, term_links: TermLinks) -> Result<Value> {
    let named_tree = if crate::coord::is_uuid(tree) {
        crate::coord::resolve_any_tree(tx, tree)?.handle()
    } else {
        crate::tree_id(tree).to_string()
    };
    let tree = named_tree.as_str();
    let mut scope = Scope::new(tx)?;
    scope.load_tree_members(tree_card_selection(tx, tree)?)?;
    let selected = scope.cards.keys().cloned().collect::<BTreeSet<_>>();
    let mut addresses = selected.iter().cloned().collect::<Vec<_>>();
    addresses.sort_by(|a, b| crate::model::address_order(a, b));
    let term_facts = tree_term_facts(tx, scope.cards.values())?;
    let row_ids = scope.cards.values().map(|card| card.row_id).collect::<Vec<_>>();
    let quotes = verified_quotes_many(tx, &row_ids)?;
    scope.outgoing_many(&selected)?;
    let incident = incoming_links(tx, &selected)?;
    let mut side_context = incident.keys().cloned().collect::<BTreeSet<_>>();
    let ordinary_sources = incident.iter().filter(|(_, targets)| targets.values().any(|ordinary| *ordinary))
        .map(|(source, _)| source);
    side_context.extend(ordinary_sources.chain(selected.iter()).filter_map(|at| crate::parent_location(at)));
    scope.tree_children(&selected, &mut side_context)?;
    scope.load_many(&side_context)?;
    let revision = crate::link_index::revision(tx)?;
    let context_rows = scope.cards.values().map(|card| card.row_id).collect::<Vec<_>>();
    // The unfiltered active Lock view uses a fixed pair of queries even for very large trees.
    let lock = crate::tree_lock::LockView::read(tx, None)?;
    let snapshot = Snapshot::from_cards_aliased(scope.cards.into_values().collect(), lock, revision, scope.aliases)?
        .with_filings(tx, Some(&context_rows))?
        .with_literature_types(crate::literature::stored_types(tx)?)
        .with_card_styles(tx)?;
    let root_address = crate::tree_root_address(tree);
    let root_card = snapshot.by_address.get(&root_address).context("tree root Card is missing")?;
    let mut cards = Vec::new();
    let mut styles = serde_json::Map::new();
    for at in &addresses {
        let card = &snapshot.by_address[at];
        let mut value = snapshot.summary(card);
        snapshot.decorate_station(&mut value, card.row_id);
        snapshot.collect_styles(&mut styles, &value);
        value["tree"] = json!(tree);
        value["excerpt"] = json!(term_links.project(value["excerpt"].as_str().unwrap_or_default()));
        if bodies {
            value["body"] = json!(term_links.project(&snapshot.parsed[at].body));
            value["text"] = json!(term_links.project(&card.text));
            value["bibtex"] = json!(card.bibtex);
        }
        term_links.mark(&mut value);
        if let Some(facts) = term_facts.get(at) {
            value.as_object_mut().expect("Card summary is an object").extend(facts.clone());
        }
        if let Some(quotes) = quotes.get(&card.row_id) {
            value["verified_quotes"] = quotes.clone();
        }
        cards.push(value);
    }
    let mut value = json!({"tree":tree,"root":root_address,"workspace":root_card.workspace.id(),"zone":crate::ops::zone(root_card),"title":snapshot.title(&root_address),"cards":cards,"complete":true,"archive_revision":revision});
    value["archive_identity"] = archive_identity(tx, root)?;
    // The root supplies the Card bindings and the Home Tree binding in separate fields.
    snapshot.decorate_station(&mut value, root_card.row_id);
    snapshot.collect_styles(&mut styles, &value);
    value["styles"] = json!(styles);
    term_links.mark(&mut value);
    Ok(value)
}

fn verified_quotes_many(conn: &Connection, rows: &[i64]) -> Result<BTreeMap<i64, Value>> {
    let has_column = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'verified_quotes')",
        [], |row| row.get::<_, bool>(0),
    )?;
    if !has_column {
        return Ok(BTreeMap::new());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT c.row_id, c.verified_quotes FROM json_each(?1) r
         CROSS JOIN cards c ON c.row_id = r.value WHERE c.verified_quotes IS NOT NULL",
    )?;
    let mut quotes = BTreeMap::new();
    for row in stmt.query_map([serde_json::to_string(rows)?], |row| {
        Ok((row.get(0)?, row.get::<_, String>(1)?))
    })? {
        let (id, raw) = row?;
        quotes.insert(id, serde_json::from_str(&raw).context("invalid stored verified_quotes")?);
    }
    Ok(quotes)
}

fn tree_term_facts<'a>(
    conn: &Connection, cards: impl Iterator<Item = &'a Card>,
) -> Result<BTreeMap<String, serde_json::Map<String, Value>>> {
    let cards = cards.filter(|c| c.card_type == crate::CardType::Term).collect::<Vec<_>>();
    if cards.is_empty() {
        return Ok(BTreeMap::new());
    }
    let ancestors = cards.iter().filter(|card| card.term_name.is_some()).flat_map(|card| {
        std::iter::successors(crate::parent_location(&card.address), |at| crate::parent_location(at))
            .take(crate::term::MAX_CHAIN)
    }).collect::<BTreeSet<_>>();
    let terms = term_metadata_at(conn, &ancestors)?;
    let mut stmt = conn.prepare_cached(
        "SELECT a.value, COUNT(l.target) FROM json_each(?1) a
         LEFT JOIN links l ON l.target = a.value AND l.kind = 'term' GROUP BY a.value",
    )?;
    let addresses = cards.iter().map(|card| &card.address).collect::<Vec<_>>();
    let uses = stmt.query_map([serde_json::to_string(&addresses)?], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
    })?.collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    let mut facts = BTreeMap::new();
    for card in cards {
        let at = &card.address;
        let (role, list) = match card.term_name.as_deref() {
            None => (crate::term::Role::List, Some(at.clone())),
            Some(name) => match crate::term::place(at, name, &|at| {
                Ok(terms.get(at).map(|name| (crate::CardType::Term, name.clone())))
            })? {
                Some(placed) => (placed.role, Some(placed.list)),
                None => (crate::term::Role::Unfiled, None),
            },
        };
        facts.insert(at.clone(), serde_json::Map::from_iter([
            ("term_role".into(), json!(role.id())), ("term_list".into(), json!(list)),
            ("term_uses".into(), json!(uses[at])),
        ]));
    }
    Ok(facts)
}

fn stored_terms(conn: &Connection) -> Result<BTreeMap<String, Option<String>>> {
    let mut stmt = conn.prepare_cached(
        "SELECT COALESCE(location, citation_key), term_name FROM cards WHERE card_type = 'term'",
    )?;
    Ok(stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn term_metadata_at(conn: &Connection, addresses: &BTreeSet<String>) -> Result<BTreeMap<String, Option<String>>> {
    let mut stmt = conn.prepare_cached(
        "SELECT a.value, c.term_name FROM json_each(?1) a
         CROSS JOIN cards c ON c.location = a.value OR c.citation_key = a.value
         WHERE c.card_type = 'term'",
    )?;
    Ok(stmt.query_map([serde_json::to_string(addresses)?], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

// Both tree reads select the root and its filed Cards before projecting any Card data. The
// legacy range uses '/' and its next ASCII character, so a Citation key's '_' is literal.
fn tree_card_selection(conn: &Connection, tree: &str) -> Result<(&'static str, &'static str, Vec<String>)> {
    if crate::coord::installed(conn) {
        let tree = crate::coord::resolve_any_tree(conn, tree)?;
        return Ok(filing_tree_selection(tree.tree_id));
    }
    let tree = crate::tree_id(tree);
    let root = crate::tree_root_address(tree);
    if !existing(conn, &root)? {
        bail!("tree `{tree}` does not exist");
    }
    Ok(address_tree_selection(tree, root))
}

fn address_tree_selection(tree: &str, root: String) -> (&'static str, &'static str, Vec<String>) {
    (
        "FROM cards c",
        "(c.citation_key = ?1 OR c.location = ?1 OR (c.location >= ?2 AND c.location < ?3))",
        vec![root, format!("{tree}/"), format!("{tree}0")],
    )
}

fn filing_tree_selection(id: String) -> (&'static str, &'static str, Vec<String>) {
    (
        "FROM coordinates f
         CROSS JOIN card_identity filing ON filing.filing_coord_id = f.coord_id AND filing.status = 'live'
         CROSS JOIN cards c ON c.row_id = filing.card_row",
        "f.tree_id = ?1",
        vec![id],
    )
}

fn gui_tree_card_selection(tree: &crate::coord::TreeRecord) -> (&'static str, &'static str, Vec<String>) {
    if tree.role == crate::coord::TreeRole::Connection {
        filing_tree_selection(tree.tree_id.clone())
    } else {
        address_tree_selection(&tree.public_key, tree.root_address())
    }
}

impl Scope<'_> {
    fn tree_children(&self, selected: &BTreeSet<String>, context: &mut BTreeSet<String>) -> Result<()> {
        let rows = selected.iter().map(|at| self.cards[at].row_id).collect::<Vec<_>>();
        let filings = crate::card_style::read_filings(self.conn, Some(&rows))?;
        let (filed, legacy): (Vec<_>, Vec<_>) = selected.iter()
            .partition(|at| filings.contains_key(&self.cards[*at].row_id));
        if !filed.is_empty() {
            let mut stmt = self.conn.prepare_cached(FILING_CHILDREN)?;
            for row in stmt.query_map([serde_json::to_string(&filed)?], filing_children_row)? {
                let (parent, child, edge) = row?;
                if filing_child(&self.cards, &parent, &child, &edge) {
                    context.insert(child);
                }
            }
        }
        if !legacy.is_empty() {
            context.extend(legacy.iter().filter_map(|at| crate::direct_successor(at).ok()));
            let mut stmt = self.conn.prepare_cached(
                "SELECT p.value, c.location, 'side' FROM json_each(?1) p
                 CROSS JOIN cards c ON c.location >= p.value || '|' AND c.location < p.value || '}'",
            )?;
            for row in stmt.query_map([serde_json::to_string(&legacy)?], filing_children_row)? {
                let (parent, child, edge) = row?;
                if filing_child(&self.cards, &parent, &child, &edge) {
                    context.insert(child);
                }
            }
        }
        Ok(())
    }

    fn load_tree_members(
        &mut self,
        (from, predicate, params): (&str, &str, Vec<String>),
    ) -> Result<()> {
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT {SCOPED_CARD_COLUMNS} {from} WHERE {predicate}"
        ))?;
        for card in stmt.query_map(rusqlite::params_from_iter(&params), crate::card_from_row)? {
            let card = card?;
            self.cards.insert(card.address.clone(), card);
        }
        Ok(())
    }
}

pub(crate) fn gui_tree_count(conn: &Connection, tree: &crate::coord::TreeRecord) -> Result<usize> {
    let (from, predicate, params) = gui_tree_card_selection(tree);
    Ok(conn.query_row(
        &format!("SELECT COUNT(*) {from} WHERE {predicate}"),
        rusqlite::params_from_iter(&params),
        |row| row.get(0),
    )?)
}

pub(crate) fn gui_tree_summary(conn: &Connection, tree: &crate::coord::TreeRecord) -> Result<Value> {
    let (from, predicate, params) = gui_tree_card_selection(tree);
    let (count, events, findings, models, terms): (usize, usize, usize, usize, usize) = conn.query_row(
        &format!(
            "SELECT COUNT(*),
                    COUNT(CASE WHEN c.card_type = 'event' AND c.model_facet IS NULL THEN 1 END),
                    COUNT(CASE WHEN c.card_type = 'finding' AND c.model_facet IS NULL THEN 1 END),
                    COUNT(CASE WHEN c.card_type = 'model' AND c.model_facet IS NULL THEN 1 END),
                    COUNT(CASE WHEN c.card_type = 'term' AND c.model_facet IS NULL THEN 1 END)
             {from} WHERE {predicate}"
        ),
        rusqlite::params_from_iter(&params),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )?;
    let root_addr = tree.root_address();
    let root_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE location = ?1 OR citation_key = ?1)",
        [&root_addr],
        |row| row.get(0),
    )?;
    if !root_exists && count == 0 {
        return Ok(Value::Null);
    }
    let (root_out, literature_type, title, excerpt) = if root_exists {
        let root = crate::load_card(conn, &root_addr)?;
        let parsed = crate::parse_card_text(&root.text)?;
        let literature_type = root.is_lit.then(|| crate::literature::stored_type(conn, root.row_id))
            .transpose()?.map(crate::literature::LiteratureType::id);
        (root.address, literature_type, parsed.title, crate::ops::excerpt(&parsed.body))
    } else {
        (root_addr, None, tree.public_key.clone(), String::new())
    };
    Ok(json!({
        "tree": tree.public_key, "tree_id": tree.tree_id, "root": root_out,
        "workspace": tree.workspace.id(), "kind": tree.role.id(), "role": tree.role.id(),
        "attached_tree_id": tree.attached_tree_id, "subtree_num": tree.subtree_num,
        "literature_type": literature_type, "title": title,
        "excerpt": excerpt,
        "count": count, "events": events, "findings": findings, "models": models, "terms": terms,
        "locked": crate::coord_lock::host_locked(conn, &tree.tree_id)?,
        "hue": crate::card_style::tree_hue(&tree.tree_id, tree.role),
        "can_style_tree": crate::Access::Owner.can_write(tree.workspace),
    }))
}

pub(crate) fn gui_catalog_styles(conn: &Connection) -> Result<(Value, BTreeMap<String, String>)> {
    let mut styles = serde_json::Map::new();
    for summary in crate::card_style::list_styles(conn, None)? {
        let mut value = summary.value();
        let id = value["style_id"].as_str().context("style has no ID")?.to_owned();
        let fields = value.as_object_mut().expect("style summary is an object");
        fields.remove("card_count");
        fields.remove("tree_count");
        styles.insert(id, value);
    }
    let mut trees = BTreeMap::new();
    if !styles.is_empty() {
        let mut stmt = conn.prepare_cached("SELECT tree_id, style_id FROM tree_style_assignments")?;
        trees = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok((Value::Object(styles), trees))
}

/// Select just the Cards displayed by this host and the context their Map summaries need.
/// Station summaries only need the host's own placements, including its mounted Cards.
pub(crate) fn gui_tree_context(
    conn: &Connection,
    tree: &crate::coord::TreeRecord,
    stations: bool,
    revision: u64,
) -> Result<(Snapshot, BTreeMap<String, usize>)> {
    let mut scope = Scope::empty(conn);
    if !stations {
        scope.load_tree_members(gui_tree_card_selection(tree))?;
    }
    let mounts = {
        let mut stmt = conn.prepare_cached(
            "SELECT DISTINCT p.card_id FROM coordinates p WHERE p.tree_id = ?1",
        )?;
        stmt.query_map([&tree.tree_id], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {SCOPED_CARD_COLUMNS} FROM json_each(?1) p
         CROSS JOIN card_identity i ON i.card_id = p.value AND i.status = 'live'
         CROSS JOIN cards c ON c.row_id = i.card_row"
    ))?;
    for card in stmt.query_map([serde_json::to_string(&mounts)?], crate::card_from_row)? {
        let card = card?;
        scope.cards.entry(card.address.clone()).or_insert(card);
    }
    if stations {
        return Ok((scope.snapshot(revision)?, BTreeMap::new()));
    }
    let visible = scope.cards.keys().cloned().collect::<BTreeSet<_>>();
    let parts = scope.cards.values().filter(|c| c.card_type == crate::CardType::Model && c.facet.is_some())
        .map(|c| c.address.clone()).collect::<BTreeSet<_>>();
    scope.outgoing_many(&visible)?;
    scope.incoming_many(&parts, "WHERE c.card_type = 'model' AND c.model_facet IS NULL")?;
    // A mounted part may need its filing ancestors to identify the owning Model.
    scope.model_ancestors(&parts)?;
    let mut stmt = conn.prepare_cached(
        "WITH spellings(address, target) AS (
             SELECT value, value FROM json_each(?1)
             UNION
             SELECT r.value, h.handle FROM json_each(?1) r
             CROSS JOIN cards c ON c.location = r.value OR c.citation_key = r.value
             JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
             JOIN card_handles h ON h.card_id = i.card_id
         )
         SELECT s.address, COUNT(DISTINCT l.source) FROM spellings s
         CROSS JOIN links l INDEXED BY links_by_target ON l.target = s.target
         GROUP BY s.address",
    )?;
    let inbound = stmt.query_map([serde_json::to_string(&visible)?], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok((scope.gui_projection(revision)?, inbound))
}

/// Supply the integrity checker with the locked Trees, retained member addresses and their
/// Link targets, so a Catalog refresh does not load all authored bodies when a Lock is active.
pub(crate) fn gui_lock_summary(conn: &Connection, revision: u64) -> Result<crate::tree_lock::ActiveLockSummary> {
    fn context(conn: &Connection, revision: u64) -> Result<Option<Snapshot>> {
        let mut stmt = conn.prepare_cached("SELECT tree, root_address FROM locks WHERE unlocked_at IS NULL")?;
        let roots = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if roots.is_empty() {
            return Ok(None);
        }
        let mut scope = Scope::empty(conn);
        for (key, root) in roots {
            let selection = match crate::coord::tree_by_public_key(conn, &key)? {
                Some(tree) => gui_tree_card_selection(&tree),
                None => address_tree_selection(&key, root),
            };
            scope.load_tree_members(selection)?;
        }
        let mut stmt = conn.prepare_cached(
            "SELECT m.address FROM locks l JOIN lock_members m ON m.lock_id = l.lock_id
             WHERE l.unlocked_at IS NULL",
        )?;
        let members = stmt.query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<BTreeSet<_>>>()?;
        scope.load_many(&members)?;
        scope.outgoing_many(&members)?;
        Ok(Some(scope.gui_projection(revision)?))
    }

    match context(conn, revision) {
        Ok(Some(snapshot)) => crate::tree_lock::active_summary_with_snapshot(conn, &snapshot),
        // The checker itself diagnoses missing schema or undecodable Lock members.
        Ok(None) | Err(_) => crate::tree_lock::active_summary(conn),
    }
}

pub(crate) fn titles(
    root: &Path,
    workspace: Option<crate::Workspace>,
    zone: Option<&str>,
    tree: Option<&str>,
) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let coordinates_installed = crate::coord::installed(&tx);
    let (from, predicate, params) = match tree {
        Some(tree) => tree_card_selection(&tx, tree)?,
        None => ("FROM cards c", "1", Vec::new()),
    };
    let (identity, joins) = match (coordinates_installed, tree) {
        (true, Some(_)) => ("filing.card_id, home.public_key", "JOIN trees home ON home.tree_id = f.tree_id"),
        (true, None) => ("i.card_id, home.public_key", "LEFT JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
             LEFT JOIN coordinates f ON f.coord_id = i.filing_coord_id
             LEFT JOIN trees home ON home.tree_id = f.tree_id"),
        (false, _) => ("NULL, NULL", ""),
    };
    let workspace_param = params.len() + 1;
    let zone_param = workspace_param + 1;
    let mut statement = tx.prepare(&format!(
        "SELECT COALESCE(c.location,c.citation_key), c.card_title, c.is_restatement,
                CASE WHEN c.card_title IS NULL OR c.is_restatement IS NULL THEN c.text ELSE '' END,
                c.workspace, c.card_type, c.model_facet, c.row_id, {identity}, c.model_level
         {from} {joins}
         WHERE {predicate} AND (?{workspace_param} IS NULL OR c.workspace = ?{workspace_param})
           AND (?{zone_param} IS NULL OR ?{zone_param} = 'all' OR CASE
                WHEN c.location GLOB '*~*' THEN 'connection'
                WHEN c.is_lit = 1 OR c.citation_key IS NOT NULL OR c.location GLOB '[A-Za-z]*' THEN 'literature'
                ELSE 'topic' END = ?{zone_param})"
    ))?;
    let rows = statement.query_map(
        rusqlite::params_from_iter(params.iter().map(|param| Some(param.as_str()))
            .chain([workspace.map(crate::Workspace::id), zone])),
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<String>>(10)?,
            ))
        },
    )?;
    let mut titles = Vec::new();
    let mut title_rows = Vec::new();
    for row in rows {
        let (at, cached_title, cached_restatement, text, workspace, card_type, facet, row_id, card_id, filed, model_level) = row?;
        let (title, restatement) = match (cached_title, cached_restatement) {
            (Some(title), Some(restatement)) => (title, restatement != 0),
            _ => {
                let parsed = crate::parse_card_text(&text).with_context(|| format!("Card `{at}`"))?;
                (parsed.title, crate::entry::is_restatement_entry(&parsed.body))
            }
        };
        let tree = filed.as_deref().unwrap_or_else(|| crate::tree_id(&at));
        let mut value = json!({"address":at,"tree":tree,"workspace":workspace,"type":card_type,"facet":facet,"title":title,"restatement":restatement,"card_id":card_id});
        if card_type == "model" {
            value["level"] = json!(model_level);
        }
        titles.push(value);
        title_rows.push(row_id);
    }
    drop(statement);
    // A destination plan reads these titles, so it learns there which destinations a Lock freezes
    // (R208). The facts come from the same read as the rows.
    let lock = crate::tree_lock::LockView::read(&tx, tree.map(|_| title_rows.as_slice()))?;
    for (value, row_id) in titles.iter_mut().zip(&title_rows) {
        crate::tree_lock::decorate_card(value, *row_id, &lock);
    }
    // Cache borrowed address keys while sorting positions, then move each row into order.
    let mut order: Vec<_> = (0..titles.len()).collect();
    order.sort_by_cached_key(|&index| {
        crate::model::address_sort_key(titles[index]["address"].as_str().unwrap())
    });
    let titles: Vec<_> = order.into_iter().map(|index| std::mem::take(&mut titles[index])).collect();
    let value = json!({"count":titles.len(),"titles":titles,"complete":true,
        "archive_revision":crate::link_index::revision(&tx)?,"archive_identity":archive_identity(&tx, root)?});
    tx.commit()?;
    Ok(value)
}

pub(crate) fn workspaces(root: &Path) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let mut rows = Vec::new();
    let mut total = 0u64;
    for ws in crate::Workspace::ALL {
        let (cards,topics,literature):(u64,u64,u64)=tx.query_row("SELECT COUNT(*),COALESCE(SUM(is_topic),0),COALESCE(SUM(is_lit),0) FROM cards WHERE workspace=?1",[ws.id()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        total += cards;
        rows.push(json!({"id":ws.id(),"label":ws.label(),"access":if Access::Agent.can_write(ws){"read-write"}else{"read-only"},"zones":{"topic":{"trees":topics},"literature":{"trees":literature}},"cards":cards}));
    }
    // A promoted Card cited by its permanent handle is no Broken link.
    let alias_clause = if crate::coord::installed(&tx) {
        " AND NOT EXISTS (SELECT 1 FROM card_handles h JOIN card_identity i ON i.card_id=h.card_id AND i.status='live' WHERE h.handle=l.target)"
    } else {
        ""
    };
    let broken:u64=tx.query_row(&format!("SELECT COUNT(*) FROM links l LEFT JOIN cards c ON c.location=l.target OR c.citation_key=l.target WHERE c.row_id IS NULL{alias_clause}"),[],|r|r.get(0))?;
    tx.commit()?;
    Ok(json!({"workspaces":rows,"cards":total,"broken_links":broken}))
}

pub(crate) fn trees(
    root: &Path,
    workspace: Option<crate::Workspace>,
    zone: Option<&str>,
) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let value = trees_in_tx(&tx, root, workspace, zone)?;
    tx.commit()?;
    Ok(value)
}

fn trees_in_tx(
    tx: &Connection, root: &Path, workspace: Option<crate::Workspace>, zone: Option<&str>,
) -> Result<Value> {
    // List Topic and Literature trees by default. Include standalone and attached Connection
    // trees when the zone is `connection` or `all`.
    let mut query = tx.prepare(&format!(
        "SELECT {SCOPED_CARD_COLUMNS} FROM cards c
         WHERE (is_topic=1 OR is_lit=1 OR (?2 IN ('connection','all') AND location GLOB '*~[0-9]*' AND instr(location,'#')=0))
           AND (?1 IS NULL OR workspace=?1)
           AND (?2 IS NULL OR ?2='all' OR CASE WHEN location GLOB '*~*' THEN 'connection' WHEN is_lit=1 THEN 'literature' ELSE 'topic' END=?2)"
    ))?;
    let mut roots = query
        .query_map(
            rusqlite::params![workspace.map(crate::Workspace::id), zone],
            crate::card_from_row,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(query);
    roots.sort_by(|a, b| crate::model::address_order(&a.address, &b.address));
    // The rows' Lock facts, from the same read as the tree rows they annotate (R204, S03-AC01).
    let lock = crate::tree_lock::LockView::read(tx, None)?;
    let literature = crate::literature::stored_types(tx)?;
    let tallies = tree_tallies(tx, &roots)?;
    let mut trees = Vec::new();
    for card in roots {
        let at = &card.address;
        let parsed = crate::parse_card_text(&card.text)?;
        let tree = crate::tree_id(&at);
        let [count, events, findings, models, terms, anchors] = tallies.get(tree).copied().unwrap_or_default();
        let literature_type = card.is_lit.then(|| literature.get(&card.row_id).copied()
            .unwrap_or(crate::literature::LiteratureType::Others).id());
        trees.push(json!({"tree":tree,"root":at,"workspace":card.workspace.id(),"kind":crate::ops::zone(&card),"literature_type":literature_type,"title":parsed.title,"excerpt":crate::ops::excerpt(&parsed.body),"count":count,"events":events,"findings":findings,"models":models,"terms":terms,"anchors":anchors,"locked":lock.is_locked(card.row_id)}));
    }
    let value = json!({
        "trees": trees,
        "archive_revision": crate::link_index::revision(tx)?,
        "archive_identity": archive_identity(tx, root)?,
    });
    Ok(value)
}

fn tree_tallies(conn: &Connection, roots: &[Card]) -> Result<BTreeMap<String, [u64; 6]>> {
    let indexed = crate::coord::installed(conn);
    let ranges = roots.iter().map(|card| crate::tree_id(&card.address)).collect::<BTreeSet<_>>()
        .into_iter().map(|tree| {
            let handle = crate::coord::is_handle(tree);
            let (low, high) = if handle { ('#', '$') } else { ('/', '0') };
            json!([tree, format!("{tree}{low}"), format!("{tree}{high}"), handle && indexed])
        }).collect::<Vec<_>>();
    let filings = if indexed {
        "UNION ALL
         SELECT r.tree, c.card_type, c.model_facet, 1, c.location FROM roots r
         CROSS JOIN trees t ON t.public_key = r.tree
         CROSS JOIN coordinates p ON p.tree_id = t.tree_id
         CROSS JOIN card_identity i ON i.filing_coord_id = p.coord_id AND i.status = 'live'
         CROSS JOIN cards c ON c.row_id = i.card_row WHERE r.filed"
    } else { "" };
    let mut stmt = conn.prepare_cached(&format!(
        "WITH roots(tree, lower, upper, filed) AS MATERIALIZED (
             SELECT value ->> 0, value ->> 1, value ->> 2, value ->> 3 FROM json_each(?1)
         ), members(tree, kind, facet, filed, location) AS (
             SELECT r.tree, c.card_type, c.model_facet, 0, c.location FROM roots r
             CROSS JOIN cards c ON (c.location >= r.lower AND c.location < r.upper)
                 OR c.citation_key = r.tree OR c.location = r.tree WHERE NOT r.filed
             {filings}
         ), tally_rows AS (
             SELECT *, CASE WHEN instr(location, '/') > 0
                 THEN substr(location, instr(location, '/') + 1) END AS tail FROM members
         )
         SELECT tree, COUNT(*), COUNT(CASE WHEN kind = 'event' AND (filed OR facet IS NULL) THEN 1 END),
             COUNT(CASE WHEN kind = 'finding' AND (filed OR facet IS NULL) THEN 1 END),
             COUNT(CASE WHEN kind = 'model' AND facet IS NULL THEN 1 END),
             COUNT(CASE WHEN kind = 'term' THEN 1 END),
             COUNT(CASE WHEN tail <> '' AND tail NOT GLOB '*[^0-9]*' THEN 1 END)
         FROM tally_rows GROUP BY tree",
    ))?;
    Ok(stmt.query_map([serde_json::to_string(&ranges)?], |row| {
        Ok((row.get(0)?, [row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?]))
    })?.collect::<rusqlite::Result<_>>()?)
}

pub(crate) const LINK_TARGET_JOINS: &str = "
    LEFT JOIN cards t ON t.location = l.target OR t.citation_key = l.target
    LEFT JOIN card_handles h ON h.handle = l.target
    LEFT JOIN card_identity i ON i.card_id = h.card_id AND i.status = 'live'";

fn canonical_link_joins(conn: &Connection) -> (&'static str, &'static str) {
    if crate::coord::installed(conn) {
        ("LEFT JOIN cards t ON t.location = l.target OR t.citation_key = l.target
          LEFT JOIN card_handles h ON h.handle = l.target
          LEFT JOIN card_identity i ON i.card_id = h.card_id AND i.status = 'live'
          LEFT JOIN cards a ON a.row_id = i.card_row",
         "COALESCE(t.location, t.citation_key, a.location, a.citation_key)")
    } else {
        ("LEFT JOIN cards t ON t.location = l.target OR t.citation_key = l.target",
         "COALESCE(t.location, t.citation_key)")
    }
}

fn incoming_spellings(conn: &Connection) -> String {
    let aliases = if crate::coord::installed(conn) {
        "UNION
         SELECT a.value, h.handle FROM json_each(?1) a
         CROSS JOIN cards c ON c.location = a.value OR c.citation_key = a.value
         JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
         JOIN card_handles h ON h.card_id = i.card_id"
    } else { "" };
    format!("WITH spellings(address, target) AS (SELECT value, value FROM json_each(?1) {aliases})")
}

const INCOMING_FROM_SPELLINGS: &str = "FROM spellings s
    CROSS JOIN links l INDEXED BY links_by_target ON l.target = s.target
    CROSS JOIN cards c ON c.location = l.source OR c.citation_key = l.source";

/// Each source and canonical target, with a flag for at least one ordinary occurrence.
fn incoming_links(
    conn: &Connection, targets: &BTreeSet<String>,
) -> Result<BTreeMap<String, BTreeMap<String, bool>>> {
    let mut incoming = BTreeMap::<String, BTreeMap<String, bool>>::new();
    if targets.is_empty() {
        return Ok(incoming);
    }
    let keys = incoming_spellings(conn);
    let mut stmt = conn.prepare_cached(&format!(
        "{keys}
         SELECT l.source, s.address, MAX(l.kind IS NULL OR l.kind <> 'term')
         {INCOMING_FROM_SPELLINGS} GROUP BY l.source, s.address",
    ))?;
    for row in stmt.query_map([serde_json::to_string(targets)?], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })? {
        let (source, target, ordinary) = row?;
        incoming.entry(source).or_default().insert(target, ordinary);
    }
    Ok(incoming)
}

const FILED_CARDS: &str = "FROM cards c
    CROSS JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
    CROSS JOIN coordinates f ON f.coord_id = i.filing_coord_id
    CROSS JOIN trees home ON home.tree_id = f.tree_id";

struct FiledCard {
    card: Card,
    card_id: String,
    tree: String,
}

impl FiledCard {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self { card: crate::card_from_row(row)?, card_id: row.get(15)?, tree: row.get(16)? })
    }

    fn metadata(&self, title: &str) -> Value {
        let card = &self.card;
        json!({"card_id":self.card_id,"address":card.address,"workspace":card.workspace.id(),
            "tree":self.tree,"kind":crate::ops::kind(card),"title":title,"type":card.card_type.id(),
            "facet":card.facet.as_ref().map(crate::model::Facet::id)})
    }

    fn graph_metadata(&self, parsed: &crate::ParsedCard) -> Value {
        let card = &self.card;
        let mut value = self.metadata(&parsed.title);
        value["term"] = json!(card.term_name);
        value["parent"] = json!(crate::parent_location(&card.address));
        value["edge"] = json!(crate::ops::edge(card));
        value
    }
}

fn canonical_authored_links<'a>(
    conn: &Connection, bodies: impl Iterator<Item = &'a crate::link::LinkBody<'a>>,
) -> Result<BTreeMap<String, String>> {
    let targets = bodies.flat_map(|body| body.occurrences().iter().map(|link| link.target))
        .collect::<BTreeSet<_>>();
    if targets.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (joins, canonical) = canonical_link_joins(conn);
    let mut stmt = conn.prepare_cached(&format!(
        "WITH authored(target) AS (SELECT value FROM json_each(?1))
         SELECT l.target, {canonical} FROM authored l {joins} WHERE {canonical} IS NOT NULL",
    ))?;
    Ok(stmt.query_map([serde_json::to_string(&targets)?], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn project_authored_links(
    value: &mut Value, body: &str, links: &crate::link::LinkBody<'_>, aliases: &BTreeMap<String, String>,
) {
    let mut targets = Vec::new();
    let mut seen = BTreeSet::new();
    let mut kinds = serde_json::Map::new();
    for (spelling, kind, form) in crate::model::read_link_kinds_from_parsed(body, links) {
        if let Some(target) = aliases.get(spelling) {
            if seen.insert(target) {
                targets.push(target);
            }
            if form == crate::link::LinkForm::Ordinary && kind.names_a_relation() {
                kinds.entry(target.clone()).or_insert_with(|| json!(kind.id()));
            }
        }
    }
    value["links"] = json!(targets);
    value["kinds"] = Value::Object(kinds);
}

fn positive_read_limit(args: &Value, field: &str, default: usize) -> Result<usize> {
    match args.get(field) {
        None => Ok(default),
        Some(value) => value.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0)
            .with_context(|| format!("argument `{field}` must be a positive integer")),
    }
}

// Opaque continuation, scoped to one immutable export. The checksum detects
// corruption and cross-profile reuse. It is not an authentication credential.
fn corpus_cursor(archive: &str, profile: &str, revision: u64, id: i64, total: u64) -> String {
    use sha2::{Digest, Sha256};
    let payload = format!("v2:{archive}:{profile}:{revision}:{id}:{total}");
    format!("{payload}:{:x}", Sha256::digest(payload.as_bytes()))
}

fn parse_corpus_cursor(value: &str, archive: &str, profile: &str, revision: u64) -> Option<(i64, u64)> {
    let mut fields = value.split(':').skip(4);
    let id = fields.next()?.parse().ok()?;
    let total = fields.next()?.parse().ok()?;
    (value == corpus_cursor(archive, profile, revision, id, total)).then_some((id, total))
}

pub(crate) fn export_corpus(root: &Path, args: &Value) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let page = export_corpus_in_tx(&tx, root, args)?;
    tx.commit()?;
    Ok(page)
}

fn export_corpus_in_tx(tx: &Connection, root: &Path, args: &Value) -> Result<Value> {
    let profile = args["profile"].as_str().context("argument `profile` must be a string")?;
    let predicate = match profile {
        "link_corpus" => "home.role = 'literature'",
        "bridge_corpus" => "home.role IN ('topic', 'literature')",
        _ => bail!("unknown corpus profile `{profile}`"),
    };
    let identity = archive_identity(tx, root)?;
    let archive = identity["id"].as_str().context("missing archive id")?;
    let revision = crate::link_index::revision(tx)?;
    let cursor = match args.get("cursor") {
        None | Some(Value::Null) => None,
        Some(cursor) => Some(cursor.as_str().and_then(|value| parse_corpus_cursor(value, archive, profile, revision))
            .context("invalid corpus cursor or changed archive, profile or revision; restart export")?),
    };
    let (after, bound) = cursor.map_or((i64::MIN, ">="), |(id, _)| (id, ">"));
    let max_rows = positive_read_limit(args, "max_rows", 4096)?.min(16_384);
    let max_bytes = positive_read_limit(args, "max_bytes", 8_388_608)?;
    let total: u64 = match cursor {
        Some((_, total)) => total,
        None => tx.query_row(&format!("SELECT COUNT(*) {FILED_CARDS} WHERE {predicate}"), [], |row| row.get(0))?,
    };
    let ids = {
        let mut stmt = tx.prepare_cached(&format!(
            "SELECT c.row_id {FILED_CARDS} WHERE c.row_id {bound} ?1 AND {predicate}
             ORDER BY c.row_id LIMIT ?2",
        ))?;
        stmt.query_map(rusqlite::params![after, max_rows + 1], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut page = json!({"schema":1,"profile":profile,"archive_identity":identity,"archive_revision":revision,
        "rows":[],"next_cursor":null,"complete":true,"returned":0,"total":total});
    let mut rows = Vec::new();
    let mut row_bytes = 0;
    let mut next_cursor = None;
    let empty_bytes = serde_json::to_vec(&page)?.len();
    if ids.is_empty() && empty_bytes > max_bytes {
        return Err(Limit { kind: "max_bytes", limit: max_bytes, actual: empty_bytes }.into());
    }
    // Fetch only a small wave of bodies at a time. The keyset query above reads at most one
    // extra ID to establish whether the last emitted row finishes the profile.
    'page: for chunk in ids[..ids.len().min(max_rows)].chunks(32) {
        let mut stmt = tx.prepare_cached(&format!(
            "SELECT {SCOPED_CARD_COLUMNS}, i.card_id, home.public_key {FILED_CARDS}
             WHERE c.row_id IN (SELECT value FROM json_each(?1)) ORDER BY c.row_id",
        ))?;
        let cards = stmt.query_map([serde_json::to_string(chunk)?], FiledCard::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let projection = corpus_rows(tx, &cards, profile == "bridge_corpus")?;
        for (id, row) in chunk.iter().zip(projection) {
            let count = rows.len() + 1;
            let cursor = (count < ids.len()).then(|| corpus_cursor(archive, profile, revision, *id, total));
            page["next_cursor"] = json!(cursor);
            page["complete"] = json!(cursor.is_none());
            page["returned"] = json!(count);
            let addition = serde_json::to_vec(&row)?.len() + usize::from(count > 1);
            let needed = serde_json::to_vec(&page)?.len() + row_bytes + addition;
            if needed > max_bytes {
                if rows.is_empty() {
                    return Err(Limit { kind: "max_bytes", limit: max_bytes, actual: needed }.into());
                }
                break 'page;
            }
            rows.push(row);
            row_bytes += addition;
            next_cursor = cursor;
        }
    }
    page["next_cursor"] = json!(next_cursor);
    page["complete"] = json!(next_cursor.is_none());
    page["returned"] = json!(rows.len());
    page["rows"] = Value::Array(rows);
    Ok(page)
}

fn corpus_rows(conn: &Connection, cards: &[FiledCard], bridge: bool) -> Result<Vec<Value>> {
    let parsed = cards.iter().map(|row| crate::parse_card_text(&row.card.text))
        .collect::<Result<Vec<_>>>()?;
    if !bridge {
        return Ok(cards.iter().zip(parsed).map(|(row, parsed)| {
            let mut value = row.metadata(&parsed.title);
            value["content"] = if row.card.workspace == crate::Workspace::Agent && !row.card.is_topic {
                json!(parsed.body.as_ref())
            } else {
                json!(crate::ops::excerpt(&parsed.body))
            };
            value
        }).collect());
    }
    let links = parsed.iter().map(|row| crate::link::LinkBody::parse(&row.body))
        .collect::<Result<Vec<_>>>()?;
    let aliases = canonical_authored_links(conn, links.iter())?;
    let addresses = cards.iter().map(|row| &row.card.address).collect::<Vec<_>>();
    let keys = incoming_spellings(conn);
    let mut stmt = conn.prepare_cached(&format!(
        "{keys} SELECT s.address, COUNT(DISTINCT l.source) {INCOMING_FROM_SPELLINGS} GROUP BY s.address",
    ))?;
    let inbound = stmt.query_map([serde_json::to_string(&addresses)?], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?))
    })?.collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok(cards.iter().zip(parsed.iter().zip(&links)).map(|(row, (parsed, links))| {
        let mut value = row.graph_metadata(parsed);
        let card = &row.card;
        value["excerpt"] = json!(crate::ops::excerpt(&parsed.body));
        value["emphasis"] = json!(card.emphasis.map(crate::model::Emphasis::id));
        value["level"] = json!(card.level_id());
        value["form"] = json!(card.form.map(crate::math::MathForm::id));
        value["restatement"] = json!(crate::entry::is_restatement_entry(&parsed.body));
        value["inbound"] = json!(inbound.get(&card.address).copied().unwrap_or(0));
        project_authored_links(&mut value, &parsed.body, links, &aliases);
        value
    }).collect())
}

pub(crate) fn book_card_audit_inputs(root: &Path, args: &Value) -> Result<Value> {
    let tree = args["tree"].as_str().context("argument `tree` must be a string")?;
    let group = match args.get("scope").map(Value::as_str) {
        None | Some(Some("book")) => false,
        Some(Some("group")) => true,
        _ => bail!("argument `scope` must be `book` or `group`"),
    };
    let declared = args.get("declared_addresses").map(|value| {
        value.as_array().context("argument `declared_addresses` must be an array")?.iter()
            .map(|value| value.as_str().context("argument `declared_addresses` must contain strings"))
            .collect::<Result<Vec<_>>>()
    }).transpose()?.unwrap_or_default();
    let orphan_context = args.get("include_orphan_context").map(|value| {
        value.as_bool().context("argument `include_orphan_context` must be a boolean")
    }).transpose()?.unwrap_or(true);

    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let book = crate::coord::resolve_any_tree(&tx, tree)?;
    if book.role != crate::coord::TreeRole::Literature {
        bail!("tree `{tree}` is not a Literature tree");
    }
    let ordered_book = tree_addresses(&tx, &book.public_key)?;
    let book_addresses = ordered_book.iter().cloned().collect::<BTreeSet<_>>();
    let resolutions = declared.iter().map(|address| resolve(&tx, address))
        .collect::<Result<Vec<_>>>()?;
    let declared_live = resolutions.iter().filter_map(|target| target.live().map(|(card, _)| card.address.clone()))
        .collect::<BTreeSet<_>>();
    let members = ordered_book.into_iter().filter(|address| !group || declared_live.contains(address))
        .collect::<Vec<_>>();
    let selected = members.iter().collect::<BTreeSet<_>>();
    let parents = members.iter().filter_map(|address| crate::parent_location(address))
        .filter(|parent| !selected.contains(parent)).collect::<BTreeSet<_>>();
    let incoming = if orphan_context { incoming_links(&tx, &book_addresses)? } else { BTreeMap::new() };
    let term_table = audit_term_table(&tx, &book.tree_id)?;
    let requested = members.iter().chain(incoming.keys()).chain(parents.iter())
        .chain(term_table.iter()).chain(declared_live.iter()).cloned().collect::<BTreeSet<_>>();
    let cards = audit_filed_cards(&tx, &requested)?;
    let declared_members = declared.iter().zip(&resolutions).map(|(address, target)| {
        let card = target.live().and_then(|(live, _)| cards.get(&live.address));
        json!({"address":address,"canonical":card.map(|row| &row.card.address),
            "card_id":card.map(|row| &row.card_id),"workspace":card.map(|row| row.card.workspace.id()),
            "tree":card.map(|row| &row.tree),"exists":card.is_some()})
    }).collect::<Vec<_>>();

    let full_rows = selected.iter().copied().chain(term_table.iter()).collect::<BTreeSet<_>>();
    let row_ids = full_rows.iter().map(|address| {
        cards.get(*address).map(|row| row.card.row_id)
            .with_context(|| format!("audit Card `{address}` has no live Filing"))
    }).collect::<Result<Vec<_>>>()?;
    let lock = crate::tree_lock::LockView::read(&tx, None)?;
    let quotes = verified_quotes_many(&tx, &row_ids)?;
    let graph_rows = full_rows.into_iter().chain(incoming.keys()).collect::<BTreeSet<_>>();
    let parsed = graph_rows.into_iter().map(|address| {
        let row = cards.get(address).with_context(|| format!("audit Card `{address}` has no live Filing"))?;
        Ok((address, crate::parse_card_text(&row.card.text)?))
    }).collect::<Result<BTreeMap<_, _>>>()?;
    let authored = parsed.iter().map(|(&address, parsed)| {
        Ok((address, crate::link::LinkBody::parse(&parsed.body)?))
    }).collect::<Result<BTreeMap<_, _>>>()?;
    let aliases = canonical_authored_links(&tx, authored.values())?;
    let full = |address: &String| {
        let row = &cards[address];
        let card = &row.card;
        let parsed = &parsed[address];
        let mut value = parsed_text_value(card, parsed, &row.tree, &lock, TermLinks::Raw);
        value["card_id"] = json!(row.card_id);
        value["parent"] = json!(crate::parent_location(address));
        value["parent_address"] = json!(crate::parent_location(address).filter(|at| cards.contains_key(at)));
        value["edge"] = json!(crate::ops::edge(card));
        value["excerpt"] = json!(crate::ops::excerpt(&parsed.body));
        project_authored_links(&mut value, &parsed.body, &authored[address], &aliases);
        if let Some(quotes) = quotes.get(&card.row_id) {
            value["verified_quotes"] = quotes.clone();
        }
        value
    };
    let parent_context = parents.iter().filter_map(|address| cards.get(address)).map(|row| {
        let parsed = crate::parse_card_text(&row.card.text)?;
        Ok(row.graph_metadata(&parsed))
    }).collect::<Result<Vec<_>>>()?;
    let incoming_sources = incoming.iter().map(|(address, targets)| {
        let parsed = &parsed[address];
        let mut value = cards[address].graph_metadata(parsed);
        project_authored_links(&mut value, &parsed.body, &authored[address], &aliases);
        value["targets"] = json!(targets.keys().collect::<Vec<_>>());
        value
    }).collect::<Vec<_>>();
    let link_aliases = members.iter().chain(incoming.keys())
        .flat_map(|address| authored[address].occurrences().iter().map(|link| link.target))
        .filter_map(|spelling| aliases.get(spelling).map(|target| (spelling, target)))
        .collect::<BTreeMap<_, _>>();
    let value = json!({"archive_identity":archive_identity(&tx, root)?,
        "archive_revision":crate::link_index::revision(&tx)?,"complete":true,"tree":book.public_key,
        "members":members.iter().map(&full).collect::<Vec<_>>(),"declared_members":declared_members,
        "incoming_sources":incoming_sources,"parent_context":parent_context,
        "term_table":term_table.as_ref().map(&full),"classification_facts":audit_classification_facts(&tx, &book.public_key, &cards)?,
        "link_aliases":link_aliases});
    tx.commit()?;
    Ok(value)
}

fn audit_filed_cards(conn: &Connection, addresses: &BTreeSet<String>) -> Result<BTreeMap<String, FiledCard>> {
    let mut stmt = conn.prepare_cached(&format!(
        "WITH requested(address) AS (SELECT value FROM json_each(?1))
         SELECT {SCOPED_CARD_COLUMNS}, i.card_id, home.public_key {FILED_CARDS}
         WHERE c.location IN (SELECT address FROM requested) OR c.citation_key IN (SELECT address FROM requested)",
    ))?;
    let mut cards = BTreeMap::new();
    for row in stmt.query_map([serde_json::to_string(addresses)?], FiledCard::from_row)? {
        let row = row?;
        cards.insert(row.card.address.clone(), row);
    }
    Ok(cards)
}

fn audit_term_table(conn: &Connection, tree_id: &str) -> Result<Option<String>> {
    let (from, predicate, _) = filing_tree_selection(tree_id.to_owned());
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT COALESCE(c.location, c.citation_key), c.card_title,
                CASE WHEN c.card_title IS NULL THEN c.text END
         {from} WHERE {predicate} AND (c.card_title IS NULL OR c.card_title GLOB '*术语表*')",
    ))?;
    let mut rows = stmt.query([tree_id])?;
    let mut addresses = Vec::new();
    while let Some(row) = rows.next()? {
        let title = match row.get::<_, Option<String>>(1)? {
            Some(title) => title,
            None => crate::parse_card_text(&row.get::<_, String>(2)?)?.title,
        };
        if title.trim_start().starts_with("术语表") {
            addresses.push(row.get::<_, String>(0)?);
        }
    }
    Ok(addresses.into_iter().min())
}

fn audit_classification_facts(conn: &Connection, book: &str, cards: &BTreeMap<String, FiledCard>) -> Result<Value> {
    let trees: BTreeSet<_> = cards.values().map(|c| c.tree.as_str()).chain([book]).collect();
    let mut stmt = conn.prepare_cached(
        "WITH relevant AS MATERIALIZED (
             SELECT home.public_key, home.tree_id FROM json_each(?1) requested
             CROSS JOIN trees home ON home.public_key = requested.value WHERE home.role = 'literature'
         ), anchors AS (
             SELECT home.tree_id, substr(c.location, instr(c.location, '/') + 1) AS tail
             FROM relevant home CROSS JOIN coordinates f ON f.tree_id = home.tree_id
             CROSS JOIN card_identity i ON i.filing_coord_id = f.coord_id AND i.status = 'live'
             CROSS JOIN cards c ON c.row_id = i.card_row WHERE instr(c.location, '/') > 0
         ), counts AS (
             SELECT tree_id, COUNT(*) AS n FROM anchors
             WHERE tail <> '' AND tail NOT GLOB '*[^0-9]*' GROUP BY tree_id
         )
         SELECT home.public_key, COALESCE(counts.n, 0) FROM relevant home
         LEFT JOIN counts ON counts.tree_id = home.tree_id ORDER BY home.public_key",
    )?;
    let anchors = stmt.query_map([serde_json::to_string(&trees)?], |row| Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?)))?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok(json!({"literature_trees":anchors.keys().collect::<Vec<_>>(),"anchors":anchors}))
}

// Keep requested spellings too, so the scope can include a Broken Link to an exact target.
const MATCHED_LINK_TARGETS: &str = "
    requested(spelling) AS (SELECT value FROM json_each(?1)),
    target_rows(card_row) AS (
        SELECT c.row_id FROM requested r
        JOIN cards c ON c.location = r.spelling OR c.citation_key = r.spelling
        UNION
        SELECT i.card_row FROM requested r
        JOIN card_handles h ON h.handle = r.spelling
        JOIN card_identity i ON i.card_id = h.card_id AND i.status = 'live'
    ),
    matched(target) AS (
        SELECT spelling FROM requested
        UNION
        SELECT c.location FROM target_rows r JOIN cards c ON c.row_id = r.card_row
        WHERE c.location IS NOT NULL
        UNION
        SELECT c.citation_key FROM target_rows r JOIN cards c ON c.row_id = r.card_row
        WHERE c.citation_key IS NOT NULL
        UNION
        SELECT h.handle FROM target_rows r
        CROSS JOIN card_identity i ON i.card_row = r.card_row AND i.status = 'live'
        JOIN card_handles h ON h.card_id = i.card_id
    ),";

const INCOMING_LINK_SOURCES: &str = "
    sources(address) AS (
        SELECT DISTINCT l.source FROM matched m CROSS JOIN links l ON l.target = m.target
        WHERE l.kind IS NULL OR l.kind <> 'term'
    ) SELECT s.address FROM sources s
    JOIN cards c ON c.location = s.address OR c.citation_key = s.address";

/// Read the indexed audit inputs in the caller's Deferred transaction.
pub(crate) fn book_audit_edges(
    conn: &Connection,
    tree: &str,
    extra_addresses: &[String],
    include_workspace_facts: bool,
) -> Result<Value> {
    let root = conn.path().and_then(|path| Path::new(path).parent())
        .context("missing archive database path")?;
    let identity = archive_identity(conn, root)?;
    let revision = crate::link_index::revision(conn)?;
    let start = format!("{tree}/");
    let end = format!("{tree}0");
    let mut members = conn.prepare_cached("SELECT location FROM cards WHERE location >= ?1 AND location < ?2")?;
    let mut targets = members.query_map([&start, &end], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    targets.push(tree.to_owned());
    targets.extend_from_slice(extra_addresses);

    let mut query = conn.prepare_cached(&format!(
        "WITH {MATCHED_LINK_TARGETS}
         incident AS (
             SELECT * FROM links WHERE source = ?4
             UNION SELECT * FROM links WHERE source >= ?2 AND source < ?3
             UNION SELECT l.* FROM json_each(?5) e CROSS JOIN links l ON l.source = e.value
             UNION SELECT l.* FROM matched m CROSS JOIN links l INDEXED BY links_by_target ON l.target = m.target
         )
         SELECT l.source, COALESCE(t.location, t.citation_key, i.last_address), l.kind
         FROM incident l {LINK_TARGET_JOINS}
         WHERE COALESCE(t.workspace, i.owner_workspace) IS NOT NULL
         ORDER BY l.source, l.ord"
    ))?;
    let mut rows = query.query(rusqlite::params![
        serde_json::to_string(&targets)?, start, end, tree, serde_json::to_string(extra_addresses)?,
    ])?;
    let mut pairs = BTreeMap::<(String, String), Option<String>>::new();
    while let Some(row) = rows.next()? {
        // Like text_facts, keep a live Term use in links and take the first non-Term kind.
        // Merge spellings of the same live target at its canonical address.
        let kind = pairs.entry((row.get(0)?, row.get(1)?)).or_default();
        if kind.is_none() {
            *kind = row.get::<_, Option<String>>(2)?.filter(|kind| kind != "term");
        }
    }

    let mut external = BTreeSet::new();
    let mut edges = Vec::new();
    for ((source, target), kind) in pairs {
        external.extend([&source, &target].into_iter()
            .filter(|at| !crate::is_tree_member(at, tree)).map(|at| (*at).clone()));
        edges.push(json!({"source":source,"target":target,"kind":kind}));
    }
    let external_endpoints = external.iter()
        .map(|at| book_audit_endpoint(conn, at)).collect::<Result<Vec<_>>>()?;
    if !include_workspace_facts {
        return Ok(json!({
            "archive_revision": revision, "archive_identity": identity, "tree": tree,
            "edges": edges, "external_endpoints": external_endpoints,
            "workspace_facts_omitted": true,
        }));
    }
    let (named_term_addresses, cited_list_addresses) = book_audit_term_and_cited_addresses(conn)?;

    Ok(json!({
        "archive_revision": revision, "archive_identity": identity, "tree": tree,
        "edges": edges, "external_endpoints": external_endpoints,
        "structure_candidates": book_structure_candidates(conn)?,
        "prose_structure_addresses": prose_structure_addresses(conn)?,
        "named_term_addresses": named_term_addresses,
        "cited_list_addresses": cited_list_addresses,
        "unattributed_inbound": unattributed_inbound(conn)?,
    }))
}

fn book_audit_endpoint(conn: &Connection, at: &str) -> Result<Value> {
    let mut stmt = conn.prepare_cached(
        "SELECT home.public_key, c.workspace, c.is_lit, c.is_topic, c.card_type, c.model_facet, c.card_title
         FROM cards c
         LEFT JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
         LEFT JOIN coordinates f ON f.coord_id = i.filing_coord_id
         LEFT JOIN trees home ON home.tree_id = f.tree_id
         WHERE c.location = ?1 OR c.citation_key = ?1",
    )?;
    let (filed, workspace, is_lit, is_topic, card_type, facet, title) = stmt.query_row([at], |row| {
        Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?, row.get::<_, bool>(2)?,
            row.get::<_, bool>(3)?, row.get::<_, String>(4)?, row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<String>>(6)?))
    })?;
    let title = title.with_context(|| format!("missing cached title for Card `{at}`"))?;
    let facet = crate::model::Facet::from_stored(facet.as_deref());
    let handle = crate::coord::Handle::parse(at);
    let tree = filed.as_deref().unwrap_or_else(|| crate::tree_id(at));
    let kind = if is_lit { "literature" } else if is_topic { "topic" }
        else if handle.is_some_and(|handle| handle.local.is_none()) { "connection" }
        else { "regular" };
    let edge = if kind != "regular" { "root" }
        else if crate::valid_side_label(crate::last_segment(at)) { "side" }
        else { "direct" };
    let parent = match crate::parent_location(at) {
        Some(parent) if existing(conn, &parent)? => Some(parent),
        _ => None,
    };
    Ok(json!({
        "address":at,"tree":tree,"workspace":workspace,"kind":kind,"type":card_type,
        "facet":facet.as_ref().map(crate::model::Facet::id),"title":title,
        "parent_address":parent,"edge":edge,
    }))
}

// Only direct side branches of each Literature tree's first anchor can qualify.
// Unary + on all three Card predicates prevents SQLite from building a transient
// AUTOMATIC PARTIAL COVERING INDEX on any of those columns, so it uses the location range.
const BOOK_STRUCTURE_CANDIDATES: &str =
    "SELECT c.location, book.public_key, anchor.location FROM trees book
     CROSS JOIN cards anchor ON anchor.location = book.public_key || '/1'
     CROSS JOIN cards c ON c.location >= anchor.location || '|'
                       AND c.location < anchor.location || '}'
     WHERE book.role = 'literature' AND +c.card_type = 'idea' AND +c.is_lit = 0 AND +c.is_topic = 0
       AND length(c.location) > length(anchor.location) + 1
       AND substr(c.location, length(anchor.location) + 2) NOT GLOB '*[^a-z]*'
     ORDER BY c.location";

fn book_structure_candidates(conn: &Connection) -> Result<Vec<Value>> {
    let mut candidates = conn.prepare_cached(BOOK_STRUCTURE_CANDIDATES)?;
    let mut links = conn.prepare_cached(&format!(
        "SELECT l.target FROM links l {LINK_TARGET_JOINS}
         WHERE l.source = ?1 AND (l.kind IS NULL OR l.kind <> 'term')
           AND COALESCE(t.workspace, i.owner_workspace) IS NOT NULL
         ORDER BY l.ord"
    ))?;
    let mut rows = candidates.query([])?;
    let mut values = Vec::new();
    while let Some(row) = rows.next()? {
        let at: String = row.get(0)?;
        let tree: String = row.get(1)?;
        let parent: String = row.get(2)?;
        let mut seen = BTreeSet::new();
        let mut targets = Vec::new();
        for target in links.query_map([&at], |row| row.get::<_, String>(0))? {
            let target = target?;
            if seen.insert(target.clone()) {
                targets.push(target);
            }
        }
        values.push(json!({"address":at,"tree":tree,"parent_address":parent,"edge":"side","links":targets}));
    }
    Ok(values)
}

fn prose_structure_addresses(conn: &Connection) -> Result<Vec<String>> {
    let mut query = conn.prepare_cached(
        "SELECT c.location, book.public_key, c.text FROM trees book
         CROSS JOIN cards c ON c.location >= book.public_key || '/'
                           AND c.location < book.public_key || '0'
         WHERE book.role = 'literature' AND c.card_type = 'idea' AND c.is_lit = 0 AND c.is_topic = 0
           AND instr(c.text, '本卡是《') > 0",
    )?;
    let mut rows = query.query([])?;
    let mut addresses = Vec::new();
    let no_anchors = HashMap::new();
    while let Some(row) = rows.next()? {
        let at: String = row.get(0)?;
        let tree: String = row.get(1)?;
        let text: String = row.get(2)?;
        let parsed = crate::parse_card_text(&text).with_context(|| format!("Card `{at}`"))?;
        // Use the text view's excerpt and omit Links so only the prose rule can
        // classify this Card as structure. Anchor and title precedence still apply.
        let card = json!({
            "address": at, "tree": tree, "kind": "regular", "type": "idea",
            "title": parsed.title, "excerpt": crate::ops::excerpt(&parsed.body),
        });
        if zt_check::core::category(&card, &HashSet::from([tree]), &no_anchors) == "structure" {
            addresses.push(at);
        }
    }
    addresses.sort_unstable();
    Ok(addresses)
}

fn book_audit_term_and_cited_addresses(conn: &Connection) -> Result<(Vec<String>, Vec<String>)> {
    let mut query = conn.prepare_cached(
        "SELECT COALESCE(location, citation_key), CASE WHEN card_type = 'cited' THEN text END
         FROM cards
         WHERE (card_type = 'cited' AND instr(text, '编号') > 0 AND instr(text, '文献') > 0)
            OR (card_type = 'term' AND term_name IS NOT NULL AND term_name <> '')",
    )?;
    let mut rows = query.query([])?;
    let mut named_terms = Vec::new();
    let mut cited_lists = Vec::new();
    while let Some(row) = rows.next()? {
        let at: String = row.get(0)?;
        if let Some(text) = row.get::<_, Option<String>>(1)? {
            let parsed = crate::parse_card_text(&text).with_context(|| format!("Card `{at}`"))?;
            if zt_check::cited::is_list_body(&parsed.body) {
                cited_lists.push(at);
            }
        } else {
            named_terms.push(at);
        }
    }
    named_terms.sort_unstable();
    cited_lists.sort_unstable();
    Ok((named_terms, cited_lists))
}

fn unattributed_inbound(conn: &Connection) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let mut query = conn.prepare_cached(
        "WITH unattributed AS MATERIALIZED (
             SELECT i.last_address AS address, i.card_id FROM trees t
             CROSS JOIN coordinates f ON f.tree_id = t.tree_id
             CROSS JOIN card_identity i ON i.filing_coord_id = f.coord_id AND i.status = 'live'
             WHERE t.workspace = 'agent' AND t.role <> 'literature'
         ), spellings AS (
             SELECT address, address AS target FROM unattributed
             UNION ALL
             SELECT a.address, h.handle FROM unattributed a
             CROSS JOIN card_handles h ON h.card_id = a.card_id AND h.handle <> a.address
         )
         SELECT s.address, l.source FROM spellings s
         LEFT JOIN links l INDEXED BY links_by_target
             ON l.target = s.target AND (l.kind IS NULL OR l.kind <> 'term')",
    )?;
    let mut rows = query.query([])?;
    let mut inbound = BTreeMap::<String, BTreeSet<String>>::new();
    while let Some(row) = rows.next()? {
        let sources = inbound.entry(row.get(0)?).or_default();
        if let Some(source) = row.get::<_, Option<String>>(1)? {
            sources.insert(source);
        }
    }
    Ok(inbound)
}

struct LinkRow {
    source: String,
    source_workspace: String,
    source_id: Option<String>,
    source_address: String,
    target: String,
    target_workspace: Option<String>,
    target_id: Option<String>,
    target_address: Option<String>,
    kind: Option<String>,
    ord: usize,
}

fn parse_link_cursor(cursor: &str) -> Option<(u64, &str, i64)> {
    let (revision, position) = cursor.strip_prefix("v1:")?.split_once(':')?;
    let (source, ord) = position.rsplit_once(':')?;
    if source.is_empty()
        || !revision.bytes().all(|b| b.is_ascii_digit())
        || !ord.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((revision.parse().ok()?, source, ord.parse().ok()?))
}

pub(crate) fn links(
    root: &Path,
    workspace: Option<crate::Workspace>,
    cross_only: bool,
    targets: Option<&[String]>,
    cursor: Option<&str>,
    limit: Option<u64>,
) -> Result<Value> {
    if limit == Some(0) {
        bail!("argument `limit` must be a positive integer");
    }
    let include_card_identity = targets.is_some() || cursor.is_some() || limit.is_some();
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let revision = crate::link_index::revision(&tx)?;
    let (last_source, last_ord) = if let Some(cursor) = cursor {
        let (cursor_revision, source, ord) =
            parse_link_cursor(cursor).context("invalid list_links cursor")?;
        if cursor_revision != revision {
            bail!(
                "changing_view: list_links cursor revision {cursor_revision}, archive revision {revision}"
            );
        }
        (Some(source), Some(ord))
    } else {
        (None, None)
    };
    let identity = (include_card_identity || workspace.is_some() || cross_only)
        .then(|| archive_identity(&tx, root))
        .transpose()?;
    if targets.is_some_and(|targets| targets.is_empty()) {
        tx.commit()?;
        return Ok(json!({
            "links": [], "archive_revision": revision, "next_cursor": null, "complete": true,
            "archive_identity": identity,
        }));
    }

    let target_json = targets.map(serde_json::to_string).transpose()?;
    let (target_ctes, target_index, target_scope) = if targets.is_some() {
        (
            MATCHED_LINK_TARGETS,
            "INDEXED BY links_by_target",
            "AND l.target IN (SELECT target FROM matched)",
        )
    } else {
        ("", "", "")
    };
    let fetch_limit = limit.map_or(-1, |n| {
        i64::try_from(n.saturating_add(1)).unwrap_or(i64::MAX)
    });
    // Apply the ordinal cursor after grouping so a later occurrence cannot reappear on a new page.
    let mut rows = {
        let mut query = tx.prepare(&format!(
            "WITH {target_ctes} firsts AS (
                 SELECT l.source, l.target, MIN(l.ord) AS ord
                 FROM links l {target_index}
                 WHERE l.source >= COALESCE(?4, '') {target_scope}
                 GROUP BY l.source, l.target
             ), resolved AS (
                 SELECT l.source, s.workspace AS sw, si.card_id AS source_id,
                        COALESCE(s.location, s.citation_key) AS source_address,
                        l.target, COALESCE(t.workspace, i.owner_workspace) AS tw,
                        COALESCE(ti.card_id, i.card_id) AS target_id,
                        COALESCE(t.location, t.citation_key, i.last_address) AS target_address,
                        l.kind, l.ord
                 FROM firsts f JOIN links l ON l.source = f.source AND l.ord = f.ord
                 JOIN cards s ON s.location = l.source OR s.citation_key = l.source
                 LEFT JOIN card_identity si ON si.card_row = s.row_id AND si.status = 'live'
                 {LINK_TARGET_JOINS}
                 LEFT JOIN card_identity ti ON ti.card_row = t.row_id AND ti.status = 'live'
             )
             SELECT source, sw, source_id, source_address, target, tw, target_id, target_address, kind, ord
             FROM resolved
             WHERE (?2 IS NULL OR sw = ?2 OR tw = ?2) AND (?3 = 0 OR sw <> tw)
               AND (?4 IS NULL OR source > ?4 OR (source = ?4 AND ord > ?5))
             ORDER BY source, ord LIMIT ?6",
        ))?;
        query
            .query_map(
                rusqlite::params![
                    target_json,
                    workspace.map(crate::Workspace::id),
                    cross_only,
                    last_source,
                    last_ord,
                    fetch_limit,
                ],
                |row| {
                    Ok(LinkRow {
                        source: row.get(0)?,
                        source_workspace: row.get(1)?,
                        source_id: row.get(2)?,
                        source_address: row.get(3)?,
                        target: row.get(4)?,
                        target_workspace: row.get(5)?,
                        target_id: row.get(6)?,
                        target_address: row.get(7)?,
                        kind: row.get(8)?,
                        ord: row.get(9)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let next_cursor = if limit.is_some_and(|n| rows.len() as u64 > n) {
        rows.pop();
        rows.last()
            .map(|last| format!("v1:{revision}:{}:{}", last.source, last.ord))
    } else {
        None
    };

    let mut values = Vec::new();
    for group in rows.chunk_by(|a, b| a.source == b.source) {
        let parsed = if group.iter().any(|row| row.kind.as_deref() == Some("term")) {
            Some(crate::parse_card_text(&crate::load_card(&tx, &group[0].source_address)?.text)?)
        } else {
            None
        };
        let body = parsed
            .as_ref()
            .map(|card| crate::link::LinkBody::parse(&card.body))
            .transpose()?;
        for row in group {
            let mut value = json!({
                "source": row.source,
                "source_workspace": row.source_workspace,
                "target": row.target,
                "target_workspace": row.target_workspace,
                "broken": row.target_workspace.is_none(),
            });
            if include_card_identity {
                value["source_id"] = json!(row.source_id);
                value["source_address"] = json!(row.source_address);
                value["target_id"] = json!(row.target_id);
                value["target_address"] = json!(row.target_address);
            }
            if row.kind.as_deref() == Some("term") {
                let label = body
                    .as_ref()
                    .and_then(|body| body.occurrences().get(row.ord))
                    .filter(|occurrence| {
                        occurrence.target == row.target
                            && occurrence.form == crate::link::LinkForm::Term
                    })
                    .and_then(|occurrence| occurrence.label);
                value["kind"] = json!("term");
                value["label"] = json!(label);
            }
            values.push(value);
        }
    }
    tx.commit()?;
    let mut result = json!({
        "links": values, "archive_revision": revision,
        "next_cursor": next_cursor, "complete": next_cursor.is_none(),
    });
    if let Some(identity) = identity {
        result["archive_identity"] = identity;
    }
    Ok(result)
}

pub(crate) fn broken(root: &Path, workspace: Option<crate::Workspace>) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let mut value = broken_in_tx(&tx, workspace)?;
    value["archive_revision"] = json!(crate::link_index::revision(&tx)?);
    value["archive_identity"] = archive_identity(&tx, root)?;
    tx.commit()?;
    Ok(value)
}

pub(crate) fn broken_scoped(
    root: &Path,
    workspace: Option<crate::Workspace>,
    tree: Option<&str>,
    sources: Option<&[String]>,
) -> Result<Value> {
    if tree.is_none() && sources.is_none() {
        return broken(root, workspace);
    }
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let installed = crate::coord::installed(&tx);
    let host = if installed {
        tree.map(|name| {
            let name = if crate::coord::is_uuid(name) { name } else { crate::tree_id(name) };
            crate::coord::resolve_any_tree(&tx, name)
        }).transpose()?
    } else { None };
    let mut selected = tree.map(|name| {
        let key = host.as_ref().map_or_else(|| crate::tree_id(name).to_owned(), |host| host.handle());
        tree_addresses(&tx, &key).map(|rows| rows.into_iter().collect::<BTreeSet<_>>())
    }).transpose()?.unwrap_or_default();
    let mut mount_ids = BTreeSet::new();
    if let Some(sources) = sources {
        let mut explicit = BTreeSet::new();
        for spelling in sources {
            if !installed {
                if existing(&tx, spelling)? {
                    explicit.insert(spelling.clone());
                }
                continue;
            }
            let target = resolve(&tx, spelling)?;
            if let Some((card, _)) = target.live() {
                explicit.insert(card.address.clone());
            } else if let ReadTarget::MissingCoord { coord_id, .. } = target {
                mount_ids.insert(coord_id);
            }
        }
        if tree.is_some() {
            selected.retain(|address| explicit.contains(address));
        } else {
            selected = explicit;
        }
    }
    let broken = broken_occurrences(&tx, &scoped_broken_rows(&tx, workspace, &selected)?)?;
    let mut value = json!({"broken":broken, "archive_revision":crate::link_index::revision(&tx)?,
        "archive_identity":archive_identity(&tx, root)?});
    let mounts = scoped_missing_mounts(&tx, workspace, host.as_ref(), sources.map(|_| &mount_ids))?;
    if !mounts.is_empty() {
        value["missing_mounts"] = json!(mounts);
    }
    tx.commit()?;
    Ok(value)
}

type BrokenOccurrence = (String, usize, String, crate::link::BrokenReason);

fn scoped_broken_rows(
    conn: &Connection, workspace: Option<crate::Workspace>, sources: &BTreeSet<String>,
) -> Result<Vec<BrokenOccurrence>> {
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let (joins, canonical) = canonical_link_joins(conn);
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT l.source, l.ord, l.target, {canonical}
         FROM json_each(?1) a CROSS JOIN cards s ON s.location = a.value OR s.citation_key = a.value
         CROSS JOIN links l ON l.source = a.value {joins}
         WHERE (?2 IS NULL OR s.workspace = ?2) AND ({canonical} IS NULL OR l.kind = 'term')
         ORDER BY l.source, l.ord",
    ))?;
    let rows = stmt.query_map(rusqlite::params![serde_json::to_string(sources)?, workspace.map(crate::Workspace::id)], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, Option<String>>(3)?))
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    let term_targets = rows.iter().filter_map(|(_, _, _, canonical)| canonical.as_ref())
        .flat_map(|at| std::iter::once(at.clone()).chain(crate::parent_location(at)))
        .collect::<BTreeSet<_>>();
    let valid_heads = if term_targets.is_empty() {
        BTreeSet::new()
    } else {
        valid_term_heads(&term_metadata_at(conn, &term_targets)?)?
    };
    Ok(rows.into_iter().filter_map(|(source, ord, target, canonical)| {
        let reason = match canonical {
            None => crate::link::BrokenReason::Missing,
            Some(at) if !valid_heads.contains(&at) => crate::link::BrokenReason::NotHead,
            Some(_) => return None,
        };
        Some((source, ord, target, reason))
    }).collect())
}

fn valid_term_heads(terms: &BTreeMap<String, Option<String>>) -> Result<BTreeSet<String>> {
    crate::term::head_addresses(terms.iter().map(|(at, name)| {
        (at.as_str(), crate::CardType::Term, name.as_deref())
    }))
}

fn scoped_missing_mounts(
    conn: &Connection, workspace: Option<crate::Workspace>, host: Option<&crate::coord::TreeRecord>,
    placements: Option<&BTreeSet<String>>,
) -> Result<Vec<Value>> {
    if placements.is_some_and(BTreeSet::is_empty) || (host.is_none() && placements.is_none()) {
        return Ok(Vec::new());
    }
    let (from, filter) = if placements.is_some() {
        ("FROM json_each(?3) p CROSS JOIN coordinates c ON c.coord_id = p.value",
         "AND (?1 IS NULL OR c.tree_id = ?1)")
    } else {
        ("FROM coordinates c", "AND c.tree_id = ?1")
    };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT c.coord_id, i.last_address, i.last_title {from}
         JOIN card_identity i ON i.card_id = c.card_id AND i.status = 'retired'
         WHERE (?2 IS NULL OR c.host_workspace = ?2) {filter}
         ORDER BY c.tree_id, c.coord_id",
    ))?;
    let params = [host.map(|host| host.tree_id.clone()), workspace.map(|w| w.id().to_owned()),
        placements.map(serde_json::to_string).transpose()?];
    let mut mounts = Vec::new();
    let param_count = stmt.parameter_count();
    for row in stmt.query_map(rusqlite::params_from_iter(&params[..param_count]), |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
    })? {
        let (coord_id, last_address, last_title) = row?;
        let row = crate::coord::coordinate(conn, &coord_id)?.context("Missing Coordinate is absent")?;
        let tree = crate::coord::tree_by_id(conn, &row.tree_id)?.context("Missing Coordinate's Tree is missing")?;
        mounts.push(json!({"coord_id":coord_id,"placement_id":coord_id,"host":tree.root_address(),
            "host_workspace":row.host_workspace.id(),"coord":crate::coord::coordinate_path(conn, &row)?,
            "card_id":row.card_id,"last_address":last_address,"last_title":last_title,"gloss":row.gloss}));
    }
    Ok(mounts)
}

pub(crate) fn broken_in_tx(tx: &Connection, workspace: Option<crate::Workspace>) -> Result<Value> {
    // Resolve each spelling once. The distinct-target scan reads only the target index.
    let (joins, canonical, target_workspace) = if crate::coord::installed(tx) {
        (LINK_TARGET_JOINS, "COALESCE(t.location, t.citation_key, i.last_address)",
            "COALESCE(t.workspace, i.owner_workspace)")
    } else {
        ("LEFT JOIN cards t ON t.location = l.target OR t.citation_key = l.target",
            "COALESCE(t.location, t.citation_key)", "t.workspace")
    };
    let mut query = tx.prepare(&format!(
        "WITH targets AS MATERIALIZED (SELECT DISTINCT target FROM links INDEXED BY links_by_target)
         SELECT l.target, {canonical}, {target_workspace}
         FROM targets l {joins}",
    ))?;
    let mut missing_targets = Vec::<String>::new();
    let mut resolved_canonical = HashMap::<String, String>::new();
    {
        let mut targets = query.query([])?;
        while let Some(row) = targets.next()? {
            let target = row.get(0)?;
            if row.get::<_, Option<String>>(2)?.is_none() {
                missing_targets.push(target);
            } else {
                resolved_canonical.insert(target, row.get(1)?);
            }
        }
    }
    drop(query);

    let term_targets = {
        let mut query = tx.prepare(distinct_term_targets_sql(tx)?)?;
        query.query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut not_head_targets = Vec::new();
    if !term_targets.is_empty() {
        let valid_heads = valid_term_heads(&stored_terms(tx)?)?;
        not_head_targets.extend(term_targets.into_iter().filter(|target| {
            resolved_canonical.get(target).is_some_and(|at| !valid_heads.contains(at))
        }));
    }
    drop(resolved_canonical);

    let rows = if missing_targets.is_empty() && not_head_targets.is_empty() {
        Vec::new()
    } else {
        let mut query = tx.prepare(
            "WITH bad AS (
                 SELECT value AS target, 'missing' AS reason FROM json_each(?1)
                 UNION ALL
                 SELECT value AS target, 'not_head' AS reason FROM json_each(?2)
             )
             SELECT l.source, l.ord, l.target, bad.reason
             FROM bad
             CROSS JOIN links l INDEXED BY links_by_target ON l.target = bad.target
             JOIN cards s ON s.location = l.source OR s.citation_key = l.source
             WHERE (?3 IS NULL OR s.workspace = ?3)
               AND (bad.reason = 'missing' OR l.kind = 'term')
             ORDER BY l.source, l.ord",
        )?;
        query.query_map(rusqlite::params![
            serde_json::to_string(&missing_targets)?,
            serde_json::to_string(&not_head_targets)?,
            workspace.map(crate::Workspace::id),
        ], |row| {
            let reason = if row.get::<_, String>(3)? == "missing" {
                crate::link::BrokenReason::Missing
            } else {
                crate::link::BrokenReason::NotHead
            };
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, reason))
        })?.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let broken = broken_occurrences(tx, &rows)?;
    // Missing mounts are their own typed category: a station whose Card was deleted at its home,
    // never a Broken textual Link.
    let missing_mounts = crate::coord::missing_mounts(tx, workspace)?;
    let mut value = json!({"broken":broken});
    if !missing_mounts.is_empty() {
        value["missing_mounts"] = json!(missing_mounts);
    }
    Ok(value)
}

fn broken_occurrences(tx: &Connection, rows: &[BrokenOccurrence]) -> Result<Vec<Value>> {
    let mut broken = Vec::new();
    let mut scope = Scope::empty(tx);
    scope.load_many(&rows.iter().map(|(source, _, _, _)| source.clone()).collect())?;
    // Broken Links keep every occurrence, even when a source names the same target twice.
    for group in rows.chunk_by(|a, b| a.0 == b.0) {
        let card = scope.cards.get(&group[0].0).context("Broken Link source Card is missing")?;
        let parsed = crate::parse_card_text(&card.text)?;
        let body = crate::link::LinkBody::parse(&parsed.body)?;
        for (source, ord, target, reason) in group {
            let occurrence = body.occurrences().get(*ord).filter(|o| o.target == target)
                .context("Link index drift in broken-link source; run `zt status --check-links`")?;
            broken.push(json!({"source":source,"title":parsed.title,"workspace":card.workspace.id(),"target":target,"label":occurrence.label,"reason":reason.id(),"line":crate::link::line_around(&parsed.body,occurrence.macro_range.start)}));
        }
    }
    Ok(broken)
}

fn distinct_term_targets_sql(conn: &Connection) -> Result<&'static str> {
    let indexed = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'links_term_target_source')",
        [], |row| row.get::<_, bool>(0),
    )?;
    Ok(if indexed {
        "SELECT DISTINCT target FROM links WHERE kind = 'term'"
    } else {
        "SELECT DISTINCT target FROM links NOT INDEXED WHERE kind = 'term'"
    })
}

/// The persisted random archive identity and its resolved path: the evidence every bulk read and
/// every entry view names, so a client can bind to one archive rather than a path alone.
fn archive_identity(conn: &Connection, root: &Path) -> Result<Value> {
    let archive_id: String = conn
        .query_row(
            "SELECT value FROM metadata WHERE key='archive_id'",
            [],
            |row| row.get(0),
        )
        .context("missing archive identity; archive migration must complete before ledger binding")?;
    if archive_id.len() != 32 || !archive_id.bytes().all(|c| c.is_ascii_hexdigit()) {
        bail!("invalid archive identity; refusing an unbound read");
    }
    let archive_path = std::fs::canonicalize(root).context("resolve archive identity path")?;
    Ok(json!({"id":archive_id,"path":archive_path.to_string_lossy()}))
}

/// The check contract this service publishes beside an archive read (design
/// 8.3, S06 / #148): the rule and diagnostic versions, the effective policy and
/// its hash, the limits, the archive identity and revision, the write-gate
/// stage, and the syntax capabilities. A read that cannot name them refuses to
/// answer, never silently defaulting a fact that decides a check.
fn contract_value(conn: &Connection, identity: &Value) -> Result<Value> {
    let policy = crate::gate::load(conn)?;
    let stage = crate::gate::current_stage(conn)?;
    let archive = zt_check::contract::ArchiveFacts {
        id: identity["id"].as_str().unwrap_or_default().to_string(),
        path: identity["path"].as_str().unwrap_or_default().to_string(),
        revision: crate::link_index::revision(conn)?,
        stage: stage.id().to_string(),
    };
    Ok(zt_check::contract::Contract::served(
        &policy,
        &zt_check::core::Limits::default(),
        archive,
    )
    .publish())
}

/// One coherent hub read: every Card's metadata and heading line, the complete body of every Hub
/// Card, and the source→target index, inside one transaction.
struct HubRead {
    snapshot: Snapshot,
    links: BTreeMap<String, Vec<String>>,
    revision: u64,
}

fn hub_read(conn: &Connection) -> Result<HubRead> {
    // Hub bodies are parsed for the hub policy and a Topic's body carries its `## 入口` section;
    // every other Card contributes its heading line only (the indexed read's economy).
    let mut query=conn.prepare("SELECT row_id,COALESCE(location,citation_key),citation_key,is_topic,is_lit,bibtex,CASE WHEN card_type='hub' OR is_topic = 1 THEN text ELSE substr(ltrim(text,char(9)||char(10)||char(13)||' '),1,instr(ltrim(text,char(9)||char(10)||char(13)||' ')||char(10),char(10))-1) END,workspace,card_type,model_facet,model_emphasis,model_level,hub_level,math_form,term_name FROM cards ORDER BY COALESCE(location,citation_key)")?;
    let cards = query
        .query_map([], crate::card_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(query);
    let revision = crate::link_index::revision(conn)?;
    let lock = crate::tree_lock::LockView::read(conn, None)?;
    let snapshot = Snapshot::from_cards_aliased(cards, lock, revision, crate::coord::aliases(conn)?)?
        .with_filings(conn, None)?;
    let mut query = conn.prepare(
        "SELECT source,target FROM links GROUP BY source,target ORDER BY source,MIN(ord)",
    )?;
    let rows = query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut links: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in rows {
        let (source, target) = row?;
        links.entry(source).or_default().push(target);
    }
    drop(query);
    Ok(HubRead {
        snapshot,
        links,
        revision,
    })
}

/// The authored bodies `one-book` advice needs from an indexed read (§8.2, D166): the members of
/// the hub the request reports, and the accepted register's term targets. Nothing else is fetched,
/// so an ordinary body never enters the hub read; a Card beyond the bound stays unknown evidence.
fn hub_evidence(
    conn: &Connection,
    read: &HubRead,
    at: &str,
) -> Result<std::collections::BTreeMap<String, String>> {
    const EVIDENCE_MAX: usize = 800;
    let mut wanted: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    if let Some(parsed) = read.snapshot.parsed.get(at) {
        for line in crate::hub::parse_body(&parsed.body).lines {
            wanted.insert(line.target);
        }
    }
    if let Some(hub) = read.snapshot.by_address.get(at) {
        for card in read.snapshot.cards.iter().filter(|card| {
            card.card_type == crate::card_type::CardType::Hub
                && card.hub_level == Some(crate::hub::HubLevel::Register)
                && card.workspace == hub.workspace
        }) {
            let body = read
                .snapshot
                .parsed
                .get(&card.address)
                .map(|parsed| parsed.body.clone())
                .unwrap_or_default();
            for row in crate::hub::register_rows(&body) {
                wanted.extend(row.targets);
            }
            wanted.extend(crate::hub::register_part_targets(&body));
        }
    }
    wanted.remove(at);
    crate::hub::load_bodies_batch(conn, wanted.into_iter().take(EVIDENCE_MAX))
}

/// Hub policy is global: stream metadata/title lines and the index once, and
/// parse full authored bodies only for Hub Cards. Domain policy stays in Graph.
///
/// `entries` pages the flattened entry projection of a register (§8.5, D276); it applies only to
/// `get_hub` on a register, and the existing hub report is not truncated by it. The report's own
/// `faults` (H5's register rows and H8's line reasons) stay in the list beside the entry view's
/// row, part, restatement and ambiguous-label faults; a row fault both check is one item.
pub(crate) fn hubs(
    root: &Path,
    at: Option<&str>,
    workspace: Option<crate::Workspace>,
    limits: &crate::hub::Limits,
    entries: &crate::entry::EntryArgs,
) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    if let Some(at) = at {
        // Graph::report looks up the stored address directly, without resolving aliases.
        let card_type = tx.query_row(
            "SELECT card_type FROM cards WHERE location=?1 OR citation_key=?1",
            [at],
            |row| row.get::<_, String>(0),
        ).optional()?;
        match card_type.as_deref() {
            None => bail!("card `{at}` does not exist"),
            Some("hub") => {}
            Some(_) => bail!("`{at}` is not a Hub Card; set type `hub` and a level first"),
        }
    } else {
        let scope = [workspace.map(crate::Workspace::id)];
        // Keep the Hub probe separate so SQLite can use the partial Hub index.
        let has_hubs: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM cards WHERE card_type = 'hub' AND (?1 IS NULL OR workspace = ?1))",
            scope, |row| row.get(0),
        )?;
        let topic_probe = if crate::coord::installed(&tx) {
            "SELECT EXISTS(SELECT 1 FROM trees WHERE role = 'topic' AND (?1 IS NULL OR workspace = ?1))"
        } else {
            "SELECT EXISTS(SELECT 1 FROM cards WHERE is_topic = 1 AND (?1 IS NULL OR workspace = ?1))"
        };
        let has_topics: bool = tx.query_row(topic_probe, scope, |row| row.get(0))?;
        if !has_hubs && !has_topics {
            tx.commit()?;
            let snapshot = Snapshot::from_cards_aliased(
                Vec::new(), crate::tree_lock::LockView::empty(), 0, BTreeMap::new(),
            )?;
            return Ok(crate::hub::Graph::with_links(&snapshot, &BTreeMap::new()).list(workspace, limits));
        }
    }
    let read = hub_read(&tx)?;
    let graph = match at {
        Some(at) => {
            let bodies = hub_evidence(&tx, &read, at)?;
            crate::hub::Graph::with_links(&read.snapshot, &read.links).with_bodies(bodies)
        }
        None => crate::hub::Graph::with_links(&read.snapshot, &read.links),
    };
    let value = if let Some(at) = at {
        let mut value = graph.report(at, limits)?;
        if value["level"] == json!("register") {
            let identity = archive_identity(&tx, root)?;
            let hub_faults = value["faults"].as_array().cloned().unwrap_or_default();
            let projection = register_view(&tx, &read, at, entries, identity, None)?;
            if let Some(fields) = projection.as_object() {
                for (key, field) in fields {
                    value[key] = field.clone();
                }
            }
            let mut faults = value["faults"].as_array().cloned().unwrap_or_default();
            for fault in hub_faults {
                let reported = faults.iter().any(|known| {
                    known["fault"] == fault["fault"] && known["detail"] == fault["detail"]
                });
                if !reported {
                    faults.push(fault);
                }
            }
            value["faults"] = json!(faults);
        }
        value
    } else {
        graph.list(workspace, limits)
    };
    tx.commit()?;
    Ok(value)
}

fn register_addresses(conn: &Connection, workspace: crate::Workspace) -> Result<Vec<String>> {
    let mut query = conn.prepare_cached(
        "SELECT COALESCE(location,citation_key) FROM cards
         WHERE workspace=?1 AND card_type='hub' AND hub_level='register'
         ORDER BY COALESCE(location,citation_key)",
    )?;
    let rows = query.query_map([workspace.id()], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The Cards needed by the shared Distant selection before it looks for matching Model heads.
pub(crate) fn distant_context(
    conn: &Connection,
    at: &str,
    reports: &[crate::entry::ReportTarget],
    revision: u64,
) -> Result<(Snapshot, Vec<String>)> {
    let mut scope = Scope::empty(conn);
    let focus = crate::load_card(conn, at)?;
    let mut registers = register_addresses(conn, focus.workspace)?;
    registers.sort_by(|left, right| crate::model::address_order(left, right));
    if !crate::is_tree_root(&focus) {
        scope.load_distant_sides(at)?;
    }
    scope.cards.insert(at.to_string(), focus);
    if let Ok(direct) = crate::direct_successor(at) {
        scope.add(&direct)?;
    }
    scope.add_authored_targets(at)?;
    scope.incoming(at)?;

    let mut evidence = BTreeSet::from([at.to_string()]);
    if let [register] = registers.as_slice() {
        evidence.extend(scope.load_distant_register(register)?);
    }
    for report in reports.iter().take(crate::entry::DISTANT_REPORT_MAX) {
        let target = report.target.trim();
        if scope.add(target)? {
            evidence.insert(target.to_string());
        }
    }
    for address in evidence {
        scope.load_distant_evidence(&address)?;
    }
    Ok((scope.gui_projection(revision)?, registers))
}

/// Read the bounded Model head candidates only after the selection has accepted search terms.
pub(crate) fn distant_models(conn: &Connection, revision: u64) -> Result<Snapshot> {
    let mut query = conn.prepare_cached(
        "SELECT COALESCE(location, citation_key) FROM cards
         WHERE card_type = 'model' AND model_facet IS NULL",
    )?;
    let mut heads = query.query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(query);
    heads.sort_by(|left, right| crate::model::address_order(left, right));
    heads.truncate(crate::entry::DISTANT_MODEL_MAX);
    let mut scope = Scope::empty(conn);
    scope.load_many(&heads.iter().cloned().collect())?;
    for head in &heads {
        scope.load_distant_evidence(head)?;
    }
    scope.snapshot(revision)
}

impl Scope<'_> {
    fn load_distant_sides(&mut self, at: &str) -> Result<()> {
        let prefix = format!("{at}|");
        let mut query = self.conn.prepare_cached(
            "SELECT location FROM cards WHERE location >= ?1 AND location < ?2",
        )?;
        let sides = query.query_map(rusqlite::params![prefix, format!("{at}}}")], |row| {
            row.get::<_, String>(0)
        })?;
        for side in sides {
            let side = side?;
            if side.strip_prefix(&prefix).is_some_and(crate::valid_side_label) {
                self.add(&side)?;
            }
        }
        Ok(())
    }

    fn load_distant_register(&mut self, at: &str) -> Result<BTreeSet<String>> {
        self.add(at)?;
        self.load_distant_sides(at)?;
        let register = &self.cards[at];
        let workspace = register.workspace;
        let body = crate::parse_card_text(&register.text)?.body;
        let mut targets = crate::hub::register_rows(&body).into_iter()
            .flat_map(|row| row.targets).collect::<BTreeSet<_>>();
        for part in crate::hub::register_part_rows(&body).into_iter().filter_map(|row| row.address) {
            self.add_spelling(&part)?;
            let Some(card) = self.cards.get(&self.canonical_link(&part)) else {
                continue;
            };
            if card.card_type == crate::CardType::Idea && card.workspace == workspace
                && card.address.strip_prefix(at).and_then(|suffix| suffix.strip_prefix('|'))
                    .is_some_and(crate::valid_side_label)
            {
                let body = crate::parse_card_text(&card.text)?.body;
                targets.extend(crate::hub::register_rows(&body).into_iter().flat_map(|row| row.targets));
            }
        }
        let mut evidence = BTreeSet::new();
        for target in targets {
            self.add_spelling(&target)?;
            let target = self.canonical_link(&target);
            if self.cards.contains_key(&target) {
                evidence.insert(target);
            }
        }
        Ok(evidence)
    }

    fn load_distant_evidence(&mut self, at: &str) -> Result<()> {
        let card = &self.cards[at];
        let body = crate::parse_card_text(&card.text)?.body;
        let tree = filing_tree_key(self.conn, card.row_id)?;
        if let Some(tree) = tree {
            self.add(&crate::tree_root_address(&tree))?;
        }
        if let [target] = crate::entry::restatement_links(&body).as_slice() {
            self.add(target)?;
        }
        self.load_source_roots(at, &body)?;
        if self.is_model_part(at) {
            for head in self.heads(at)? {
                let body = crate::parse_card_text(&self.cards[&head].text)?.body;
                self.load_source_roots(&head, &body)?;
            }
        }
        Ok(())
    }

    fn load_source_roots(&mut self, at: &str, body: &str) -> Result<()> {
        let mut roots = BTreeSet::from([crate::tree_root_address(crate::tree_id(at))]);
        for line in body.lines().filter(|line| crate::hub::is_source_line(line.trim())) {
            let links = crate::link::LinkBody::for_rendering(line.trim());
            roots.extend(links.occurrences().iter().map(|link| {
                crate::tree_root_address(crate::tree_id(link.target))
            }));
        }
        self.load_many(&roots)
    }
}

/// The register of one Workspace as a flattened entry view (§4.1, §8.5, D276, D296). An absent
/// register is an honest empty answer with `register_missing`; two registers are reported, never
/// chosen between. `terms_for` names one Card whose accepted terms the answer carries (`terms_at`
/// and `terms`): the register rows that name it and the accepted terms its own title and prose
/// state (§9.1, D196).
pub(crate) fn register(
    root: &Path,
    workspace: crate::Workspace,
    entries: &crate::entry::EntryArgs,
    terms_for: Option<&str>,
) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let registers = register_addresses(&tx, workspace)?;
    let revision = crate::link_index::revision(&tx)?;
    let identity = archive_identity(&tx, root)?;
    let mut value = json!({
        "workspace": workspace.id(),
        "register": Value::Null,
        "title": Value::Null,
        "register_missing": false,
        "duplicate_registers": [],
        "entries": [],
        "entry_offset": entries.offset,
        "entry_limit": entries.limit,
        "entry_total": 0,
        "entry_next_offset": Value::Null,
        "parts": [],
        "faults": [],
        "complete": false,
        "terms_by_card": {},
        "terms_at": Value::Null,
        "terms": [],
        "restatements": [],
        "bounds": crate::entry::bounds(),
        "archive_revision": revision,
        "archive_identity": identity,
    });
    match registers.as_slice() {
        [] => {
            value["register_missing"] = json!(true);
            value["faults"] = json!([{
                "fault": "register_missing",
                "detail": format!(
                    "the {} Workspace has no Hub Card of level register; there are no accepted entries to read",
                    workspace.id()
                ),
            }]);
        }
        [at] => {
            let read = hub_read(&tx)?;
            value["register"] = json!(at);
            value["title"] = json!(read.snapshot.title(at));
            let projection = register_view(
                &tx,
                &read,
                at,
                entries,
                value["archive_identity"].clone(),
                terms_for,
            )?;
            if let Some(fields) = projection.as_object() {
                for (key, field) in fields {
                    value[key] = field.clone();
                }
            }
            value["workspace"] = json!(workspace.id());
        }
        many => {
            value["duplicate_registers"] = json!(many);
            value["faults"] = json!([{
                "fault": "duplicate",
                "detail": format!(
                    "the {} Workspace has {} registers ({}); a Workspace has one",
                    workspace.id(),
                    many.len(),
                    many.join(", ")
                ),
            }]);
        }
    }
    tx.commit()?;
    Ok(value)
}

/// The flattened projection of one register: its rows and its declared parts with the bounded
/// authored bodies of their targets. Read in the same transaction as the hub graph (§8.5, D049).
/// `terms_for` names one Card whose accepted terms the projection carries (§9.1, D196); its own
/// authored body is loaded alongside the entry bodies and indexed restatement sections.
fn register_view(
    conn: &Connection,
    read: &HubRead,
    at: &str,
    entries: &crate::entry::EntryArgs,
    identity: Value,
    terms_for: Option<&str>,
) -> Result<Value> {
    let inputs = crate::hub::RegisterInputs::new(&read.snapshot, at);
    let workspace = read.snapshot.by_address[at].workspace;
    let restatement_sections = crate::entry::restatement_sections_in_tx(conn, Some(workspace))?;
    let terms_address = terms_for
        .map(|at| crate::coord::canonical(conn, at))
        .transpose()?
        .flatten();
    // Read the root rows' targets and eligible Side children first. The declared parts then
    // supply the additional targets whose bodies the view projects.
    let mut bodies = crate::hub::load_bodies_batch(
        conn,
        inputs.body_addresses().into_iter()
            .chain(terms_address.iter().cloned()),
    )?;
    let part_targets = inputs.part_target_addresses(&bodies);
    bodies.extend(crate::hub::load_bodies_batch(conn, part_targets)?);
    let view = crate::entry::View::read(&read.snapshot, at, &bodies, &restatement_sections);
    let mut value = view.json(*entries, read.revision, &identity);
    if let Some(address) = terms_for {
        // One Card's own authored body, read here and nowhere else: its accepted terms are the
        // register rows that name it plus the terms its substantive title and prose state (D196).
        let body = terms_address.as_ref()
            .and_then(|at| bodies.get(at))
            .map(String::as_str)
            .unwrap_or_default();
        value["terms_at"] = json!(address);
        value["terms"] = json!(view.terms_at(&read.snapshot, address, body));
    }
    Ok(value)
}

/// The unsaved Spread proposal of one question (§9.3-§9.5, D211-D231): one coherent read, the same
/// retrieval function the GUI and the MCP server share, and no write. Unlike the hub read, the walk
/// may need any authored body it reaches, so the whole Card set is read once inside the
/// transaction (as the entry search does); the bounds in `entry::gather` keep the work finite. The
/// archive identity and revision are read in the same transaction, so a caller can bind the
/// proposal to the exact archive state it describes.
pub(crate) fn ask(root: &Path, args: &crate::entry::AskArgs) -> Result<Value> {
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let snapshot = Snapshot::load(&tx)?;
    let identity = archive_identity(&tx, root)?;
    let value = crate::entry::gather(&snapshot, args, crate::link_index::revision(&tx)?, &identity);
    tx.commit()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_corpus_counts_once_per_cursor_revision() {
        thread_local! {
            static COUNTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        fn trace(sql: &str) {
            if sql.starts_with("SELECT COUNT(*) FROM cards c") {
                COUNTS.with(|count| count.set(count.get() + 1));
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        for title in ["Alpha", "Bravo", "Charlie"] {
            crate::ops::create_literature(root, Access::Agent, crate::Workspace::Agent,
                &format!("@book{{{title},title={{{title}}}}}"), "").unwrap();
        }
        let mut conn = crate::open_existing_db(root).unwrap();
        conn.trace(Some(trace));
        let tx = conn.transaction().unwrap();
        let page = |cursor: Value| export_corpus_in_tx(&tx, root, &json!({
            "profile":"link_corpus", "max_rows":1, "cursor":cursor,
        })).unwrap();
        let first = page(Value::Null);
        let second = page(first["next_cursor"].clone());
        let last = page(second["next_cursor"].clone());
        assert_eq!(first["total"], 3);
        assert_eq!(second["total"], first["total"]);
        assert_eq!(last["total"], first["total"]);
        assert_eq!(last["complete"], true);
        assert_eq!(COUNTS.with(std::cell::Cell::get), 1);

        let token = first["next_cursor"].as_str().unwrap();
        let archive = first["archive_identity"]["id"].as_str().unwrap();
        let revision = first["archive_revision"].as_u64().unwrap();
        for bad in ["r:1", "v1:1:1:3", &token.replace(":3:", ":4:")] {
            assert!(parse_corpus_cursor(bad, archive, "link_corpus", revision).is_none());
        }
        assert!(parse_corpus_cursor(token, "different", "link_corpus", revision).is_none());
        assert!(parse_corpus_cursor(token, archive, "bridge_corpus", revision).is_none());
        drop(tx);
        crate::ops::create_literature(root, Access::Agent, crate::Workspace::Agent,
            "@book{Delta,title={Delta}}", "").unwrap();
        let tx = conn.transaction().unwrap();
        assert!(export_corpus_in_tx(&tx, root, &json!({"profile":"link_corpus", "cursor":token})).is_err());
        assert_eq!(COUNTS.with(std::cell::Cell::get), 1);
    }

    #[test]
    fn term_targets_use_the_partial_index_with_an_old_database_fallback() {
        let dir = tempfile::tempdir().unwrap();
        crate::initialize_database(dir.path()).unwrap();
        let conn = crate::open_db(dir.path()).unwrap();
        conn.execute("INSERT INTO links VALUES ('source', 0, 'target', 'term')", []).unwrap();
        for indexed in [true, false] {
            let sql = distinct_term_targets_sql(&conn).unwrap();
            let plan: String = conn.query_row(&format!("EXPLAIN QUERY PLAN {sql}"), [], |r| r.get(3)).unwrap();
            assert_eq!(
                plan.contains("COVERING INDEX links_term_target_source"),
                indexed,
                "{plan}"
            );
            assert_eq!(sql.contains("NOT INDEXED"), !indexed);
            assert_eq!(conn.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap(), "target");
            if indexed {
                conn.execute("DROP INDEX links_term_target_source", []).unwrap();
            }
        }
    }

    #[test]
    fn tree_and_catalog_statement_counts_are_bounded_as_cards_and_trees_grow() {
        thread_local! {
            static STATEMENTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        fn trace(_: &str) {
            STATEMENTS.with(|count| count.set(count.get() + 1));
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let mut baseline = None;
        for (tree_count, member_count) in [(2, 2), (25, 430)] {
            for i in baseline.map_or(0, |_| 2)..tree_count {
                let key = format!("Book{i}");
                crate::ops::create_literature(root, Access::Agent, crate::Workspace::Agent,
                    &format!("@book{{{key},title={{{key}}}}}"), "").unwrap();
            }
            let mut conn = crate::open_db(root).unwrap();
            let tx = conn.transaction().unwrap();
            let text = crate::card::compose_card_text("Member", "", "");
            for i in baseline.map_or(1, |_| 2)..member_count {
                tx.execute(
                    "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type)
                     VALUES (?1, 0, 0, ?2, 'agent', 'idea')",
                    rusqlite::params![format!("Book0/{i}"), text],
                ).unwrap();
            }
            crate::coord::sync_raw_seeded_cards_for_test(&tx).unwrap();
            tx.commit().unwrap();
            conn.trace(Some(trace));
            let tx = conn.transaction().unwrap();
            STATEMENTS.with(|n| n.set(0));
            let tree = tree_in_tx(&tx, root, "Book0", true, TermLinks::Raw).unwrap();
            let tree_statements = STATEMENTS.with(|n| n.replace(0));
            let catalog = trees_in_tx(&tx, root, None, None).unwrap();
            let catalog_statements = STATEMENTS.with(std::cell::Cell::get);
            assert_eq!(tree["cards"].as_array().unwrap().len(), member_count);
            assert_eq!(catalog["trees"].as_array().unwrap().len(), tree_count);
            assert_eq!(catalog["trees"][0]["count"], member_count);
            let statements = (tree_statements, catalog_statements);
            assert!(tree_statements < 50 && catalog_statements < 20, "{statements:?}");
            assert_eq!(*baseline.get_or_insert(statements), statements);
        }
    }

    #[test]
    fn book_structure_candidates_use_the_location_range_and_preserve_order() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        for key in ["Zulu", "Alpha"] {
            crate::ops::create_literature(
                root, Access::Agent, crate::Workspace::Agent,
                &format!("@book{{{key}, title={{{key}}}}}"), "",
            ).unwrap();
        }
        let conn = crate::open_existing_db(root).unwrap();
        conn.execute_batch(
            "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type) VALUES
                 ('Zulu/1', 0, 0, '# Anchor', 'agent', 'idea'),
                 ('Zulu/1|a', 0, 0, '# Branch', 'agent', 'idea'),
                 ('Alpha/1', 0, 0, '# Anchor', 'agent', 'idea'),
                 ('Alpha/1|b', 0, 0, '# Branch B', 'agent', 'idea'),
                 ('Alpha/1|a|1', 0, 0, '# Nested', 'agent', 'idea'),
                 ('Alpha/1|a', 0, 0, '# Branch A', 'agent', 'idea'),
                 ('Alpha/1|c', 0, 0, '# Term', 'agent', 'term'),
                 ('Alpha/2|a', 0, 0, '# Later branch', 'agent', 'idea');",
        ).unwrap();

        let mut plan = conn.prepare(&format!("EXPLAIN QUERY PLAN {BOOK_STRUCTURE_CANDIDATES}")).unwrap();
        let details = plan.query_map([], |row| row.get::<_, String>(3)).unwrap()
            .collect::<rusqlite::Result<Vec<_>>>().unwrap();
        assert!(!details.iter().any(|step| step.contains("AUTOMATIC")), "{details:?}");
        assert!(details.iter().any(|step| {
            step.starts_with("SEARCH c USING") && step.contains("(location>? AND location<?)")
        }), "{details:?}");
        assert_eq!(book_structure_candidates(&conn).unwrap(), vec![
            json!({"address": "Alpha/1|a", "tree": "Alpha", "parent_address": "Alpha/1", "edge": "side", "links": []}),
            json!({"address": "Alpha/1|b", "tree": "Alpha", "parent_address": "Alpha/1", "edge": "side", "links": []}),
            json!({"address": "Zulu/1|a", "tree": "Zulu", "parent_address": "Zulu/1", "edge": "side", "links": []}),
        ]);
    }

    #[test]
    fn incoming_many_starts_at_target_rows_and_preserves_alias_matches() {
        let dir = tempfile::tempdir().unwrap();
        crate::initialize_database(dir.path()).unwrap();
        let mut conn = crate::open_db(dir.path()).unwrap();
        let sql = format!("WITH {MATCHED_LINK_TARGETS} {INCOMING_LINK_SOURCES}");
        let mut plan = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let details = plan.query_map([r#"["0/1"]"#], |r| r.get::<_, String>(3)).unwrap()
            .collect::<rusqlite::Result<Vec<_>>>().unwrap();
        let lookup = details.iter().position(|step| step.contains("SEARCH i") && step.contains("(card_row=?)"));
        assert!(lookup.is_some_and(|i| i > 0 && details[i - 1].contains("SCAN r")), "{details:?}");
        assert!(!details.iter().any(|step| step.contains("SCAN i USING INDEX card_identity_live_address")), "{details:?}");
        drop(plan);

        conn.execute_batch(
            "INSERT INTO cards(location, is_topic, is_lit, text) VALUES
                  ('0/0', 1, 0, '# Root'), ('0/1', 0, 0, '# Target'), ('0/2', 0, 0, '# Citer');
             INSERT INTO links(source, ord, target, kind) VALUES('0/2', 0, '~7#4', NULL);",
        ).unwrap();
        crate::coord::sync_raw_seeded_cards_for_test(&conn).unwrap();
        let id = crate::coord::card_id_of(&conn, "0/1").unwrap();
        conn.execute("UPDATE cards SET location = '~7#4' WHERE location = '0/1'", []).unwrap();
        add_handle(&conn, "~7#4", &id);

        let old_sql = sql.replace("CROSS JOIN card_identity i", "JOIN card_identity i");
        let check = |db: &Connection, at: &str, has_citer: bool| {
            let requested = BTreeSet::from([at.to_string()]);
            let mut statement = db.prepare(&old_sql).unwrap();
            let expected = statement.query_map([json!(requested).to_string()], |r| r.get(0)).unwrap()
                .collect::<rusqlite::Result<BTreeSet<String>>>().unwrap();
            let actual = Scope::new(db).unwrap().incoming_many(&requested, "").unwrap();
            assert_eq!(actual, expected);
            assert_eq!(actual.contains("0/2"), has_citer);
        };
        check(&conn, "~7#4", true);
        let tx = conn.transaction().unwrap();
        tx.execute("UPDATE cards SET location = '0/1' WHERE location = '~7#4'", []).unwrap();
        check(&tx, "0/1", true);
        tx.rollback().unwrap();
        check(&conn, "0/1", false);
        conn.execute("UPDATE cards SET location = '0/1' WHERE location = '~7#4'", []).unwrap();
        check(&conn, "0/1", true);
        conn.execute("UPDATE cards SET location = '0/1|a' WHERE location = '0/1'", []).unwrap();
        check(&conn, "0/1|a", true);
        conn.execute("DELETE FROM cards WHERE location = '0/1|a'", []).unwrap();
        check(&conn, "0/1|a", false);
    }

    #[test]
    fn a_whole_model_import_loads_numbered_direct_parts_and_their_sides() {
        let dir = tempfile::tempdir().unwrap();
        crate::initialize_database(dir.path()).unwrap();
        let conn = crate::open_existing_db(dir.path()).unwrap();
        for (address, text, facet) in [
            ("0/1|a", "# Borrower\n\n**引入**\n\n- 整块 [[0/9]]：原模型。\n", None),
            ("0/9", "# Lender\n\n问题。\n", None),
            ("0/10", "# First Direct part\n\n设定。\n", Some("设定")),
            ("0/10|a", "# Side part\n\n符号。\n", Some("符号表")),
            ("0/11", "# Second Direct part\n\n结果。\n", Some("结果")),
            ("0/12", "# Another model\n\n问题。\n", None),
            ("0/13", "# Another model's part\n\n设定。\n", Some("设定")),
        ] {
            conn.execute(
                "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type, model_facet)
                 VALUES(?1, 0, 0, ?2, 'agent', 'model', ?3)",
                rusqlite::params![address, text, facet],
            ).unwrap();
        }
        let mut scope = Scope::new(&conn).unwrap();
        assert!(scope.add("0/1|a").unwrap());
        assert_eq!(
            scope.members("0/1|a").unwrap(),
            BTreeSet::from(["0/1|a", "0/10", "0/10|a", "0/11"].map(str::to_string)),
        );
        assert!(!scope.cards.contains_key("0/13"));

        let mut bulk = Scope::new(&conn).unwrap();
        assert!(bulk.add("0/9").unwrap());
        let filed = bulk.filed_many(&BTreeSet::from(["0/9".to_string()])).unwrap();
        assert_eq!(filed["0/9"], BTreeSet::from(["0/9", "0/10", "0/10|a", "0/11"].map(str::to_string)));
    }

    fn add_handle(conn: &Connection, spelling: &str, card_id: &str) {
        conn.execute(
            "INSERT INTO card_handles(handle, card_id, origin_tree_id, local_seq)
             VALUES(?1, ?2, ?1, 1)",
            [spelling, card_id],
        ).unwrap();
    }

    #[test]
    fn a_single_card_import_accepts_a_promoted_handle() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let conn = crate::open_existing_db(root).unwrap();
        let import = "- 单卡 [[~7#4]]";
        let borrower = format!("# Borrower\n\n**引入**\n\n{import}\n");
        for (address, kind, facet, text) in [
            ("3/0", "idea", None, "# Lender Tree\n\nBody.\n"),
            ("3/1", "idea", None, "# Preceding Card\n\nBody.\n"),
            ("3/2", "model", None, "# Lender\n\nBody.\n"),
            ("3/2|a", "model", Some("设定"), "# Imported Part\n\nBody.\n"),
            ("4/0", "idea", None, "# Borrower Tree\n\nBody.\n"),
            ("4/1", "model", None, borrower.as_str()),
        ] {
            conn.execute(
                "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type, model_facet)
                 VALUES(?1, ?2, 0, ?3, 'agent', ?4, ?5)",
                rusqlite::params![address, address.ends_with("/0"), text, kind, facet],
            ).unwrap();
        }
        crate::coord::sync_raw_seeded_cards_for_test(&conn).unwrap();
        let card_id = crate::coord::card_id_of(&conn, "3/2|a").unwrap();
        add_handle(&conn, "~7#4", &card_id);
        crate::link_index::sync_source(&conn, "4/1").unwrap();

        let report = model(root, "4/1").unwrap();
        assert_eq!(report["build"]["import_target"], json!([]));
        assert_eq!(report["imports"][0]["mode"], "card");
        assert_eq!(report["imports"][0]["members"], json!(["3/2|a"]));
        assert!(report["head"]["body"].as_str().unwrap().contains(import));
    }

    #[test]
    fn scoped_reads_follow_an_old_handle_in_both_link_directions() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let mut conn = crate::open_existing_db(root).unwrap();
        let edit = |tool, args: Value| crate::connection::run(root, Access::Agent, tool, &args).unwrap();
        conn.execute("UPDATE metadata SET value = '7' WHERE key = 'next_connection_id'", []).unwrap();
        edit("create_connection_tree", json!({"title": "Origin Tree"}));
        conn.execute("UPDATE trees SET next_local_seq = 4 WHERE public_key = '~7'", []).unwrap();
        let native = edit("create_connection_card", json!({
            "tree": "~7", "parent_coord": "~7/0", "title": "Linked Card", "body": "Body.",
        }));
        assert_eq!(native["address"], "~7#4");
        conn.execute("UPDATE metadata SET value = '9' WHERE key = 'next_connection_id'", []).unwrap();
        let home = edit("create_connection_tree", json!({"title": "Home Tree"}));
        let destination = edit("add_coordinate", json!({
            "tree": "~9", "parent_coord_id": home["root_coord_id"], "edge": "direct", "target_at": "~7#4",
        }));

        // Seed the distinct stored address while keeping the Handle issued by the origin Tree.
        let tx = conn.transaction().unwrap();
        tx.execute(
            "UPDATE card_identity SET filing_coord_id = ?1 WHERE card_id = ?2",
            [destination["coord_id"].as_str().unwrap(), native["card_id"].as_str().unwrap()],
        ).unwrap();
        tx.execute("UPDATE cards SET location = '~9#4' WHERE location = '~7#4'", []).unwrap();
        tx.commit().unwrap();
        let (source, _) = crate::ops::create_topic(
            root, Access::Agent, crate::Workspace::Agent, "# Citing Card\n\nSee [[~7#4]].\n",
        ).unwrap();

        let scope = WriteScope::default();
        let citing = card(root, &source, TermLinks::Raw, &scope).unwrap();
        assert_eq!(citing["outbound"][0]["address"], "~9#4");
        assert_eq!(citing["outbound"][0]["broken"], false);
        let target = card(root, "~9#4", TermLinks::Raw, &scope).unwrap();
        assert_eq!(target["tree"], "~9");
        assert_eq!(target["inbound"][0]["address"], source);
        let bulk = cards(root, &["~9#4".to_string()], false, TermLinks::Raw, false, &scope).unwrap();
        assert_eq!(bulk["cards"][0]["inbound"], target["inbound"]);
    }

    #[test]
    fn resolves_live_secondary_missing_and_removed_coordinates() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (address, _) = crate::ops::create_topic(
            root, Access::Agent, crate::Workspace::Agent, "# Filing Tree\n\nBody.\n",
        ).unwrap();
        let host = crate::connection::run(root, Access::Agent, "create_connection_tree", &json!({
            "title": "Host Tree",
        })).unwrap();
        let conn = crate::open_existing_db(root).unwrap();
        let live_id = crate::coord::card_id_of(&conn, &address).unwrap();
        let filing_id = crate::coord::identity(&conn, &live_id).unwrap().unwrap().filing_coord_id.unwrap();
        let host_key = host["tree"].as_str().unwrap();
        let host_id = crate::coord::resolve_tree(&conn, host_key).unwrap().tree_id;
        let parent = host["root_placement_id"].as_str().unwrap();
        let secondary = crate::coord::new_uuid().unwrap();
        let missing = crate::coord::new_uuid().unwrap();
        let removed = crate::coord::new_uuid().unwrap();
        let retired_card = crate::coord::new_uuid().unwrap();
        conn.execute(
            "INSERT INTO card_identity(card_id, owner_workspace, status, last_address, last_title, retired_at_rev)
             VALUES(?1, 'human', 'retired', 'former/1', 'Former Card', 1)",
            [&retired_card],
        ).unwrap();
        conn.execute(
            "INSERT INTO coordinates(coord_id, tree_id, host_workspace, card_id, parent_coord_id, edge, slot)
             VALUES(?1, ?3, 'agent', ?4, ?5, 'direct', NULL),
                   (?2, ?3, 'agent', ?6, ?5, 'side', 1)",
            rusqlite::params![secondary, missing, host_id, live_id, parent, retired_card],
        ).unwrap();
        conn.execute(
            "INSERT INTO retired_coordinates(coord_id, tree_id, card_id, retired_at_rev) VALUES(?1, ?2, ?3, 1)",
            [&removed, &host_id, &live_id],
        ).unwrap();
        add_handle(&conn, "~99#1", &live_id);

        assert!(matches!(resolve(&conn, &address).unwrap(), ReadTarget::LiveCard { coord_id: None, .. }));
        assert!(matches!(resolve(&conn, "~99#1").unwrap(), ReadTarget::LiveCard { card, coord_id: None }
            if card.address == address && card.tree == crate::tree_id(&address)));
        assert!(matches!(resolve(&conn, &format!("place:{filing_id}")).unwrap(),
            ReadTarget::LiveCard { coord_id: Some(id), .. } if id == filing_id));
        assert!(matches!(resolve(&conn, &format!("{host_key}/1")).unwrap(),
            ReadTarget::SecondaryCoord { card, coord_id } if coord_id == secondary && card.address == address));
        assert!(matches!(resolve(&conn, &format!("place:{missing}")).unwrap(),
            ReadTarget::MissingCoord { coord_id, card_id, host_tree, last_address, last_title }
            if coord_id == missing && card_id == retired_card && host_tree == host_key
                && last_address == "former/1" && last_title == "Former Card"));
        assert!(matches!(resolve(&conn, &format!("{host_key}/0|a")).unwrap(),
            ReadTarget::MissingCoord { coord_id, .. } if coord_id == missing));
        assert!(matches!(resolve(&conn, &format!("place:{removed}")).unwrap(),
            ReadTarget::Missing { removed_coord_id: Some(id) } if id == removed));
        assert!(matches!(resolve(&conn, &format!("{host_key}/999")).unwrap(),
            ReadTarget::Missing { removed_coord_id: None }));

        let result = cards(root, &[format!("place:{missing}"), format!("place:{removed}")], true, TermLinks::Raw, false, &WriteScope::default()).unwrap();
        assert_eq!(result["complete"], false);
        assert_eq!(result["missing_coordinates"][0]["coord_id"], missing);
        assert_eq!(result["missing_coordinates"][0]["style_ids"], json!([]));
        assert_eq!(result["missing_coordinates"][0].get("tree_style_id"), Some(&Value::Null));
        assert_eq!(result["removed_coordinates"][0]["coord_id"], removed);

        conn.execute("ALTER TABLE coordinates RENAME COLUMN gloss TO renamed_gloss", []).unwrap();
        let err = resolve(&conn, &format!("{host_key}/999")).unwrap_err();
        assert!(err.downcast_ref::<rusqlite::Error>().is_some(), "{err:#}");
    }

    #[test]
    fn bulk_card_views_load_the_live_row_once_across_aliases() {
        thread_local! {
            static QUERIES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        fn trace(sql: &str) {
            QUERIES.with_borrow_mut(|queries| queries.push(sql.to_string()));
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (address, _) = crate::ops::create_topic(
            root, Access::Agent, crate::Workspace::Agent, "# Card\n\nBody.\n",
        ).unwrap();
        let mut conn = crate::open_existing_db(root).unwrap();
        let card_id = crate::coord::card_id_of(&conn, &address).unwrap();
        let filing = crate::coord::identity(&conn, &card_id).unwrap().unwrap().filing_coord_id.unwrap();
        let handle = "~99#1";
        add_handle(&conn, handle, &card_id);
        let requested = [handle.to_string(), address.clone(), format!("place:{filing}"), handle.to_string()];
        conn.trace(Some(trace));
        for text in [true, false] {
            QUERIES.with_borrow_mut(Vec::clear);
            let (result, _) = cards_at(&conn, &requested, text, TermLinks::Raw, false, &WriteScope::default()).unwrap();
            let queries = QUERIES.with_borrow(std::clone::Clone::clone);
            assert_eq!(queries.iter().filter(|sql| sql.contains("bibtex, text, workspace, card_type")).count(), 1, "{queries:?}");
            assert_eq!(queries.iter().filter(|sql| sql.contains(&format!("WHERE h.handle = '{handle}'"))).count(), 1);
            for (row, spelling) in result["cards"].as_array().unwrap().iter().zip(&requested) {
                assert_eq!(row["requested"], *spelling);
                assert_eq!(row["address"], address);
                assert_eq!(row["card_id"], card_id);
            }
            assert_eq!(result["cards"].as_array().unwrap().len(), requested.len());
            assert_eq!(result["cards"][2]["coord_id"], filing);
        }
    }

    #[test]
    fn scoped_link_reads_carry_the_archive_identity_even_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let conn = crate::open_existing_db(root).unwrap();
        let identity = archive_identity(&conn, root).unwrap();
        let missing = ["missing/1".to_string()];
        for (targets, limit) in [
            (Some(&[][..]), None),
            (Some(missing.as_slice()), None),
            (None, Some(1)),
        ] {
            let result = links(root, None, false, targets, None, limit).unwrap();
            assert_eq!(result["archive_identity"], identity);
            assert_eq!(result["complete"], true);
            assert!(result["next_cursor"].is_null());
        }
        let legacy = links(root, None, false, None, None, None).unwrap();
        assert!(legacy.get("archive_identity").is_none());
    }

    #[test]
    fn link_workspace_filters_resolve_handles_before_selecting_the_first_rows() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (agent, _) = crate::ops::create_topic(
            root, Access::Agent, crate::Workspace::Agent, "# Agent\n\nBody.\n",
        ).unwrap();
        let (human, _) = crate::ops::create_topic(
            root, Access::Owner, crate::Workspace::Human, "# Human\n\nBody.\n",
        ).unwrap();
        let conn = crate::open_existing_db(root).unwrap();
        let agent_id = crate::coord::card_id_of(&conn, &agent).unwrap();
        let human_id = crate::coord::card_id_of(&conn, &human).unwrap();
        add_handle(&conn, "~98#1", &agent_id);
        add_handle(&conn, "~99#1", &human_id);
        conn.execute(
            "UPDATE cards SET text = ?1 WHERE location = ?2",
            rusqlite::params![crate::compose_card_text(
                "Agent",
                &format!("[[~98#1]] [[~99#1]] [[~99#1]] [[~100#1]] [[{human}]] [[~100#1]]"),
                "",
            ), agent],
        ).unwrap();
        conn.execute(
            "INSERT INTO links(source, ord, target, kind) VALUES
                (?1, 0, '~98#1', NULL), (?1, 1, '~99#1', NULL), (?1, 2, '~99#1', NULL),
                (?1, 3, '~100#1', NULL), (?1, 4, ?2, NULL), (?1, 5, '~100#1', NULL)",
            [&agent, &human],
        ).unwrap();

        for cross_only in [true, false] {
            let result = links(root, Some(crate::Workspace::Human), cross_only, None, None, None).unwrap();
            let rows = result["links"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0], json!({
                "source": agent, "source_workspace": "agent", "target": "~99#1",
                "target_workspace": "human", "broken": false,
            }));
            assert_eq!(rows[1]["target"], human);
        }
        let result = links(root, Some(crate::Workspace::Agent), true, None, None, None).unwrap();
        assert_eq!(result["links"][0]["target"], "~99#1");
        assert_eq!(result["links"].as_array().unwrap().len(), 2);
        for targets in [
            vec![human.clone()],
            vec!["~99#1".to_string()],
            vec![human.clone(), "~99#1".to_string(), human.clone()],
        ] {
            let scoped = links(root, None, false, Some(&targets), None, None).unwrap();
            assert_eq!(scoped["links"], json!([
                {
                    "source": agent, "source_workspace": "agent",
                    "source_id": agent_id, "source_address": agent,
                    "target": "~99#1", "target_workspace": "human",
                    "target_id": human_id, "target_address": human, "broken": false,
                },
                {
                    "source": agent, "source_workspace": "agent",
                    "source_id": agent_id, "source_address": agent,
                    "target": human, "target_workspace": "human",
                    "target_id": human_id, "target_address": human, "broken": false,
                },
            ]));
            assert_eq!(scoped["complete"], true);
            assert!(scoped["next_cursor"].is_null());
        }
        let scoped = links(root, None, false, Some(&["~100#1".to_string()]), None, None).unwrap();
        assert_eq!(scoped["links"].as_array().unwrap().len(), 1);
        assert_eq!(scoped["links"][0]["broken"], true);
        assert!(scoped["links"][0]["target_id"].is_null());
        assert!(scoped["links"][0]["target_address"].is_null());
        let empty = links(root, None, false, Some(&[]), None, Some(1)).unwrap();
        assert_eq!(empty, json!({
            "links": [], "archive_revision": result["archive_revision"],
            "archive_identity": archive_identity(&conn, root).unwrap(),
            "complete": true, "next_cursor": null,
        }));
        let broken = broken(root, Some(crate::Workspace::Agent)).unwrap();
        let broken = broken["broken"].as_array().unwrap();
        assert_eq!(broken.len(), 2);
        assert!(broken.iter().all(|row| row["target"] == "~100#1" && row["reason"] == "missing"));
    }

    #[test]
    fn link_pages_keep_first_occurrences_and_reject_an_old_revision() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let source = |text| {
            crate::ops::create_topic(root, Access::Agent, crate::Workspace::Agent, text).unwrap().0
        };
        let first = source("# First\n\nBody.\n");
        let second = source("# Second\n\nBody.\n");
        let conn = crate::open_existing_db(root).unwrap();
        conn.execute(
            "INSERT INTO links(source, ord, target, kind) VALUES
                (?1, 0, 'missing/2', NULL), (?1, 1, 'missing/1', NULL),
                (?1, 2, 'missing/2', NULL), (?2, 0, 'missing/2', NULL)",
            [&first, &second],
        ).unwrap();

        let complete = links(root, None, false, None, None, Some(3)).unwrap();
        assert_eq!(complete["complete"], true);
        assert!(complete["next_cursor"].is_null());
        let all = complete["links"].as_array().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0]["source"], first);
        assert_eq!(all[0]["target"], "missing/2");
        assert_eq!(all[1]["target"], "missing/1");
        assert_eq!(all[2]["source"], second);
        assert_eq!(all[0]["source_address"], first);
        assert!(all[0]["source_id"].is_string());
        let page = |cursor| links(root, None, false, None, cursor, Some(1));
        let first_page = page(None).unwrap();
        assert_eq!(first_page["links"], json!([all[0]]));
        assert_eq!(first_page["complete"], false);
        let first_cursor = first_page["next_cursor"].as_str().unwrap();
        let remainder = links(root, None, false, None, Some(first_cursor), None).unwrap();
        assert_eq!(remainder["links"], json!(all[1..]));
        assert_eq!(remainder["complete"], true);
        let second_page = page(Some(first_cursor)).unwrap();
        assert_eq!(second_page["links"], json!([all[1]]));
        assert_eq!(second_page["complete"], false);
        let third_page = page(second_page["next_cursor"].as_str()).unwrap();
        assert_eq!(third_page["links"], json!([all[2]]));
        assert_eq!(third_page["complete"], true);
        assert!(third_page["next_cursor"].is_null());
        assert_eq!(third_page["archive_revision"], complete["archive_revision"]);
        for page in [&first_page, &second_page, &third_page, &remainder] {
            assert_eq!(page["archive_identity"], complete["archive_identity"]);
        }

        let malformed = page(Some("v1:bad:0/0:0")).unwrap_err();
        assert!(malformed.to_string().contains("invalid list_links cursor"));
        crate::link_index::bump_revision(&conn).unwrap();
        let stale = page(Some(first_cursor)).unwrap_err();
        assert!(stale.to_string().contains("changing_view"));
    }

    #[test]
    fn export_titles_populates_and_migrates_pre_parsed_title_and_restatement_columns() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();

        let conn = crate::open_db(root).unwrap();
        let has_title: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'card_title')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let has_restate: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('cards') WHERE name = 'is_restatement')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(has_title && has_restate, "cards table must have card_title and is_restatement");

        // Create cards through ops and check stored metadata + export_titles parity.
        let (root_addr, _) = crate::ops::create_topic(
            root,
            crate::Access::Agent,
            crate::Workspace::Agent,
            "# 主题卡\n\n内容。\n",
        )
        .unwrap();
        let restatement_body = format!(
            "# 同述卡\n\n## 同述入口\n- [[{root_addr}]]\n"
        );
        let (child_addr, _) = crate::ops::create_successor(
            root,
            crate::Access::Agent,
            crate::ops::Successor::Direct,
            &root_addr,
            crate::CardType::Idea,
            None,
            &restatement_body,
        )
        .unwrap();

        let (stored_title, stored_restate): (Option<String>, Option<i64>) = conn
            .query_row(
                "SELECT card_title, is_restatement FROM cards WHERE location = ?1",
                [&child_addr],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(stored_title.as_deref(), Some("同述卡"));
        assert_eq!(stored_restate, Some(1));

        // Edit the card and verify card_title / is_restatement update too.
        crate::ops::edit(
            root,
            crate::Access::Agent,
            &child_addr,
            Some("# 更新标题\n\n不再同述。\n"),
            crate::ops::TypeChange::default(),
            None,
        )
        .unwrap();
        let (edited_title, edited_restate): (Option<String>, Option<i64>) = conn
            .query_row(
                "SELECT card_title, is_restatement FROM cards WHERE location = ?1",
                [&child_addr],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(edited_title.as_deref(), Some("更新标题"));
        assert_eq!(edited_restate, Some(0));

        // Fallback check: nulling the cached columns still yields exact export_titles output.
        conn.execute(
            "UPDATE cards SET card_title = NULL, is_restatement = NULL WHERE location = ?1",
            [&child_addr],
        )
        .unwrap();
        drop(conn);

        let view = titles(root, None, None, None).unwrap();
        let list = view["titles"].as_array().unwrap();
        let row = list.iter().find(|r| r["address"] == child_addr).unwrap();
        assert_eq!(row["title"], "更新标题");
        assert_eq!(row["restatement"], false);
    }

    #[test]
    fn legacy_archive_with_locked_tree_migrates_title_metadata_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (lit_addr, _) = crate::ops::create_literature(
            root,
            crate::Access::Agent,
            crate::Workspace::Agent,
            "@book{legacy2020, title={Legacy}, author={A}, year={2020}}",
            "# 文献树\n\n导言。\n",
        )
        .unwrap();
        let (restate_addr, _) = crate::ops::create_successor(
            root,
            crate::Access::Agent,
            crate::ops::Successor::Direct,
            &lit_addr,
            crate::CardType::Idea,
            None,
            &format!("# 同述入口卡\n\n## 同述入口\n- [[{lit_addr}]]\n"),
        )
        .unwrap();

        let conn = crate::open_db(root).unwrap();
        let lock_plan = crate::tree_lock::plan(&conn, &lit_addr, Some("test lock")).unwrap();
        crate::tree_lock::lock_tx(&conn, &lock_plan).unwrap();
        // Drop the new index and columns while the tree lock is active to simulate a pre-migration DB.
        conn.execute_batch(
            "DROP INDEX IF EXISTS cards_restatement_entries;
             ALTER TABLE cards DROP COLUMN verified_quotes;
             ALTER TABLE cards DROP COLUMN card_title;
             ALTER TABLE cards DROP COLUMN is_restatement;",
        )
        .unwrap();
        drop(conn);

        crate::initialize_database(root).unwrap();

        let conn = crate::open_db(root).unwrap();
        let integrity = crate::tree_lock::check(&conn).unwrap();
        assert!(integrity.ok(), "lock integrity must remain clean: {:?}", integrity.faults);
        let (title, restate): (Option<String>, Option<i64>) = conn
            .query_row(
                "SELECT card_title, is_restatement FROM cards WHERE location = ?1",
                [&restate_addr],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(title.as_deref(), Some("同述入口卡"));
        assert_eq!(restate, Some(1));
        drop(conn);

        let view = titles(root, None, None, None).unwrap();
        let row = view["titles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["address"] == restate_addr)
            .unwrap();
        assert_eq!(row["title"], "同述入口卡");
        assert_eq!(row["restatement"], true);

        // Simulate an interrupted 1-column migration (`card_title` present, `is_restatement` absent,
        // and stale/NULL values) and ensure `initialize_database` resumes and completes cleanly.
        let conn = crate::open_db(root).unwrap();
        conn.execute_batch(
            "DROP INDEX IF EXISTS cards_restatement_entries;
             ALTER TABLE cards DROP COLUMN verified_quotes;
             ALTER TABLE cards DROP COLUMN is_restatement;",
        )
        .unwrap();
        conn.execute("UPDATE cards SET card_title = NULL WHERE location = ?1", [&restate_addr])
            .unwrap();
        drop(conn);
        crate::initialize_database(root).unwrap();
        let reopened = titles(root, None, None, None).unwrap();
        let row2 = reopened["titles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["address"] == restate_addr)
            .unwrap();
        assert_eq!(row2["title"], "同述入口卡");
        assert_eq!(row2["restatement"], true);
    }

    #[test]
    fn edit_literature_metadata_updates_export_titles_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (lit_addr, _) = crate::ops::create_literature(
            root,
            crate::Access::Agent,
            crate::Workspace::Agent,
            "@book{meta2024, title={Old Book Title}, author={Smith}, year={2024}}",
            "# Old Book Title\n\nBody.\n",
        )
        .unwrap();
        crate::ops::edit_metadata(
            root,
            crate::Access::Agent,
            &lit_addr,
            "@book{meta2024, title={Updated Book Title}, author={Smith}, year={2024}}",
            None,
            None,
        )
        .unwrap();
        // Re-initialize / reopen DB and verify export_titles returns the updated BibTeX title
        crate::initialize_database(root).unwrap();
        let view = titles(root, None, None, None).unwrap();
        let row = view["titles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["address"] == lit_addr)
            .unwrap();
        assert_eq!(row["title"], "Updated Book Title");
    }
}

