use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Where the Pointer is decides which commands are available.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PointerContext {
    Root,
    /// A Topic Card or Literature Card.
    TreeRoot,
    Regular,
    /// One Coordinate of a Card in any tree.
    Station,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Availability {
    Always,
    OnCard,
    OnTreeRoot,
    OnRegular,
    OnStation,
    OnCardOrStation,
}

const COMMANDS: &[(&str, &str, Availability)] = &[
    (
        "go [<target>]",
        "open a Card by address or handle (~7#4), or a station by Coordinate (~7/2, ~7, a secondary path like 3/2|a, or place:<id>). Bare go returns to ROOT",
        Availability::Always,
    ),
    ("root", "return to ROOT", Availability::Always),
    (
        "ws [<workspace>]",
        "list workspaces, or switch to the human or agent workspace ROOT",
        Availability::Always,
    ),
    (
        "up",
        "go to the parent card; a tree root goes to ROOT",
        Availability::OnCard,
    ),
    (
        "back",
        "go back to the card you were at before",
        Availability::Always,
    ),
    (
        "fwd",
        "go forward again to the card you went back from",
        Availability::Always,
    ),
    (
        "ls",
        "list Topics and Literature at ROOT, or the current tree",
        Availability::Always,
    ),
    (
        "t <title>",
        "create a Topic in the current workspace",
        Availability::Always,
    ),
    (
        "l",
        "create a Literature Card in the current workspace from one BibTeX entry",
        Availability::Always,
    ),
    ("n", "create the direct successor", Availability::OnCard),
    (
        "b",
        "create the next side successor",
        Availability::OnRegular,
    ),
    ("e", "edit the current card", Availability::OnCard),
    (
        "del [keep-root]",
        "delete the current card and its successors; at a Topic or Literature Card, keep-root empties the tree and keeps its root",
        Availability::OnCard,
    ),
    (
        "ins",
        "insert a new card in the current card's place; it and its successors move down",
        Availability::OnRegular,
    ),
    (
        "mv [alone] <new-location>",
        "move the current card and its successors (alone: only the card; its chain closes up)",
        Availability::OnRegular,
    ),
    (
        "mv [alone] before <location>",
        "move the current card into another card's place; that card moves down",
        Availability::OnRegular,
    ),
    (
        "mv [<from>]..<through> after|side|before <location>",
        "move a span (from the current card when <from> is left out), each card with its side successors; the chain closes up",
        Availability::OnRegular,
    ),
    (
        "del [<from>]..<through> [into <location>]",
        "delete a span with its side successors; the rest of its chain moves up",
        Availability::OnRegular,
    ),
    (
        "in [..<through>]",
        "indent: the current card (or span) becomes the last side branch of the card before it",
        Availability::OnRegular,
    ),
    (
        "out [..<through>]",
        "outdent: the current side branch (or span) moves right after its parent",
        Availability::OnRegular,
    ),
    (
        "ord side <card> <card> ...",
        "reorder the current card's side successors, each with its branch",
        Availability::OnCard,
    ),
    (
        "ord direct <from>..<through> ...",
        "reorder the spans of the direct chain after the current card",
        Availability::OnCard,
    ),
    (
        "ty <idea|event|finding|model|hub|term|cited> [<facet>]",
        "make the current card an Idea, Event, Finding, Model, Hub, Term, or Cited Card; a facet (any short label) makes it a Model part",
        Availability::OnRegular,
    ),
    (
        "lv <level|none>",
        "set the level of the current Model Card (concept, formal or empirical) or Hub Card (line, topic, field, or register)",
        Availability::OnRegular,
    ),
    (
        "lt <history|economics|mathematics|others>",
        "set the Literature type of the current Literature Card",
        Availability::OnTreeRoot,
    ),
    (
        "mf <form|none>",
        "set the Math form of the current Model Card: theory, definition, axiom, theorem, proposition, lemma, or corollary",
        Availability::OnRegular,
    ),
    ("n", "go to the next station (the Direct successor) in this tree", Availability::OnStation),
    ("p", "go to the previous station (the structural predecessor)", Availability::OnStation),
    ("up", "go to the previous station (the structural predecessor)", Availability::OnStation),
    ("b [<k>]", "go to a Side branch of this station (the k-th when there are several)", Availability::OnStation),
    ("home", "open the Card at its home; back returns to this station", Availability::OnStation),
    ("e", "edit the Card at this station (its home Card)", Availability::OnStation),
    ("places", "list every Coordinate of this Card, including its Filing Coordinate", Availability::OnCardOrStation),
    ("conns", "list the tree connections of this station (incoming, outgoing, neutral)", Availability::OnStation),
    (
        "place <target> [side] [gloss...]",
        "mount a Card after this station (Direct, spliced in) or as a Side branch",
        Availability::OnStation,
    ),
    ("unplace [reattach|detach]", "detach this station; the Card stays at its home", Availability::OnStation),
    (
        "add-coord <target> [side] [gloss...]",
        "add a Secondary Coordinate after the current Coordinate or as a Side branch",
        Availability::OnCardOrStation,
    ),
    (
        "detach-coord [reattach|detach]",
        "detach the current Coordinate and choose how to handle its successors",
        Availability::OnCardOrStation,
    ),
    (
        "refile",
        "file this Card at the current Secondary Coordinate in its own Workspace",
        Availability::OnStation,
    ),
    (
        "connect <station> [directed] [<label>...]",
        "record a tree connection from this station to another station of the tree",
        Availability::OnStation,
    ),
    (
        "edit-conn <connection-id> <field>=<value>|<field>=none ...",
        "change a connection: direction, label, kind or note",
        Availability::OnStation,
    ),
    ("unconnect <connection-id>", "delete one tree connection", Availability::OnStation),
    ("edit-gloss <text>|none", "set or clear this station's positional gloss", Availability::OnStation),
    (
        "move-place <parent-station> [side]",
        "move this Coordinate under another Coordinate in the tree",
        Availability::OnStation,
    ),
    ("promote <location>", "move a native Connection-tree Card's home into a Topic tree", Availability::OnCardOrStation),
    ("stats", "count cards by kind", Availability::Always),
    ("status", "show service status", Availability::Always),
    ("lsbk", "list broken links", Availability::Always),
    (
        "artifact add <file> [--caption <text>]",
        "store a local image and show its Markdown for pasting into the editor",
        Availability::Always,
    ),
    (
        "help",
        "show the commands available here",
        Availability::Always,
    ),
    ("q", "quit the session", Availability::Always),
];

fn command_available(availability: Availability, context: PointerContext) -> bool {
    match availability {
        Availability::Always => true,
        Availability::OnCard => {
            context == PointerContext::TreeRoot || context == PointerContext::Regular
        }
        Availability::OnTreeRoot => context == PointerContext::TreeRoot,
        Availability::OnRegular => context == PointerContext::Regular,
        Availability::OnStation => context == PointerContext::Station,
        Availability::OnCardOrStation => context != PointerContext::Root,
    }
}

pub(super) fn help_for(context: PointerContext) -> Help {
    let commands = COMMANDS
        .iter()
        .filter(|(_, _, availability)| command_available(*availability, context))
        .map(|(syntax, description, _)| (*syntax, *description))
        .collect::<Vec<_>>();
    Help {
        summary: commands
            .iter()
            .map(|(syntax, _)| *syntax)
            .collect::<Vec<_>>()
            .join(" | "),
        commands,
    }
}

/// Print the warnings of an accepted write, compactly, above the refreshed view (R0176).
fn show_check(accepted: &crate::gate::Accepted) {
    for line in accepted.lines() {
        println!("check: {line}");
    }
}

pub(super) fn pointer_context(root: &Path, pointer: &Pointer) -> Result<PointerContext> {
    match pointer {
        Pointer::Root => Ok(PointerContext::Root),
        Pointer::Station(_) => Ok(PointerContext::Station),
        Pointer::Card(target) => {
            let conn = crate::open_existing_db(root)?;
            let card = crate::load_card(&conn, target)?;
            Ok(if crate::is_tree_root(&card) {
                PointerContext::TreeRoot
            } else {
                PointerContext::Regular
            })
        }
    }
}

pub(super) trait Interaction {
    fn edit(
        &mut self,
        initial_text: &str,
        header: &str,
        save: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<bool>;

    fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart>;

    fn confirm(&mut self, expected: &str, lines: &[String]) -> Result<()>;

    /// Present one accepted write's warnings in the front end's own convention (R0176,
    /// S15-AC05). The line Session prints them above its refreshed view; the TUI collects them
    /// for its status row, because printing into the alternate screen would erase them.
    fn check(&mut self, accepted: &crate::gate::Accepted) {
        show_check(accepted);
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Pointer {
    Root,
    Card(String),
    /// A Coordinate ID. The Card and current path are looked up from this occurrence.
    Station(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct SessionState {
    current: Visit,
    /// Where the Pointer was before each move, newest last, for `back`.
    back: Vec<Visit>,
    /// Where `back` came from, newest last, for `fwd`; a new move clears it.
    forward: Vec<Visit>,
}

/// A visit keeps the identity observed on arrival even after its address is reused.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Visit {
    pointer: Pointer,
    workspace: crate::Workspace,
    coord_id: Option<String>,
    card_id: Option<String>,
    home: Option<crate::CardHome>,
    station_path: Option<String>,
    station_tree_id: Option<String>,
}

impl Visit {
    fn new(pointer: Pointer, workspace: crate::Workspace) -> Self {
        let coord_id = match &pointer {
            Pointer::Station(id) => Some(id.clone()),
            _ => None,
        };
        Self {
            pointer,
            workspace,
            coord_id,
            card_id: None,
            home: None,
            station_path: None,
            station_tree_id: None,
        }
    }

    fn capture(&mut self, conn: &Connection) -> Result<()> {
        match &self.pointer {
            Pointer::Root => {}
            Pointer::Station(id) => {
                if let Some(row) = crate::coord::coordinate(conn, id)? {
                    self.workspace = row.host_workspace;
                    self.station_path = Some(crate::coord::coordinate_path(conn, &row)?);
                    self.station_tree_id = Some(row.tree_id);
                    self.home = crate::CardHome::resolve(conn, &row.card_id)?;
                    self.card_id = Some(row.card_id);
                }
            }
            Pointer::Card(address) => {
                let card = crate::load_card(conn, address)?;
                self.workspace = card.workspace;
                let card_id = conn.query_row(
                    "SELECT card_id FROM card_identity WHERE card_row = ?1 AND status = 'live'",
                    [card.row_id],
                    |row| row.get::<_, String>(0),
                ).optional()?;
                if let Some(card_id) = card_id {
                    self.home = crate::CardHome::resolve(conn, &card_id)?;
                    self.coord_id = self.home.as_ref().and_then(|home| home.filing_coord_id.clone());
                    self.card_id = Some(card_id);
                }
            }
        }
        Ok(())
    }

    fn restore(mut self, conn: &Connection) -> Result<(Option<Self>, Option<String>)> {
        let mut notice = None;
        let coordinate = if let Some(id) = &self.coord_id {
            let Some(row) = crate::coord::coordinate(conn, id)? else {
                let recovery = match self.card_id.as_deref() {
                    Some(card_id) => Some(recover_removed_coordinate(conn, card_id)?),
                    None => retired_station(conn, id)?,
                };
                let Some((pointer, notice)) = recovery else {
                    return Ok((None, None));
                };
                if pointer == Pointer::Root {
                    let notice = match &self.pointer {
                        Pointer::Card(address) => format!("card `{address}` no longer exists (deleted)"),
                        _ => notice,
                    };
                    return Ok((None, Some(notice)));
                }
                let mut visit = Self::new(pointer, self.workspace);
                visit.capture(conn)?;
                return Ok((Some(visit), Some(notice)));
            };
            if let Some(card_id) = &self.card_id
                && *card_id != row.card_id
            {
                if matches!(self.pointer, Pointer::Card(_)) {
                    let (pointer, _) = recover_removed_coordinate(conn, card_id)?;
                    let notice = format!("the visited Filing Coordinate `{id}` was rebound");
                    if pointer == Pointer::Root {
                        return Ok((None, Some(notice)));
                    }
                    let mut visit = Self::new(pointer, self.workspace);
                    visit.capture(conn)?;
                    return Ok((Some(visit), Some(notice)));
                }
                notice = Some(format!("station `{id}` was rebound to a different Card"));
            }
            self.workspace = row.host_workspace;
            self.card_id = Some(row.card_id.clone());
            Some(row)
        } else {
            None
        };
        let home = match &self.card_id {
            Some(card_id) => crate::CardHome::resolve(conn, card_id)?,
            None => None,
        };
        if let Pointer::Card(address) = &self.pointer {
            let Some(live_home) = &home else {
                if self.card_id.is_none() {
                    return Ok((None, None));
                }
                return Ok((
                    None,
                    Some(format!("card `{address}` no longer exists (deleted)")),
                ));
            };
            self.pointer = match &self.coord_id {
                Some(id) if live_home.filing_coord_id.as_deref() != Some(id.as_str()) => {
                    notice = Some(format!("`{address}` is now a station; use `home` to open its Card"));
                    Pointer::Station(id.clone())
                }
                _ => {
                    if address != &live_home.address {
                        notice = Some(format!("Card moved from `{address}` to `{}`", live_home.address));
                    }
                    Pointer::Card(live_home.address.clone())
                }
            };
        }
        if let (Pointer::Station(_), Some(row)) = (&self.pointer, coordinate) {
            let path = crate::coord::coordinate_path(conn, &row)?;
            if notice.is_none()
                && let Some(old_path) = &self.station_path
            {
                if home.is_none() && self.home.is_some() {
                    notice = Some(format!("the Card at station `{path}` was deleted"));
                } else if *old_path != path || self.station_tree_id.as_ref() != Some(&row.tree_id) {
                    notice = Some(format!("station moved from `{old_path}` to `{path}`"));
                }
            }
            self.station_path = Some(path);
            self.station_tree_id = Some(row.tree_id);
        }
        if notice.is_none() && self.home.is_some() && self.home != home {
            notice = Some("the visited Card's Home changed".to_string());
        }
        self.home = home;
        Ok((Some(self), notice))
    }
}

/// How many earlier places `back` remembers.
const HISTORY_LIMIT: usize = 100;

impl SessionState {
    pub(super) fn root() -> Self {
        Self {
            current: Visit::new(Pointer::Root, crate::Workspace::Human),
            back: Vec::new(),
            forward: Vec::new(),
        }
    }

    pub(super) fn pointer(&self) -> &Pointer {
        &self.current.pointer
    }

    pub(super) fn set_pointer(&mut self, pointer: Pointer) {
        self.current = Visit::new(pointer, self.workspace());
    }

    pub(super) fn workspace(&self) -> crate::Workspace {
        self.current.workspace
    }

    pub(super) fn follow_link(&mut self, root: &Path, target: &str) -> Result<CommandResult> {
        self.capture_current(root);
        let before = self.current.clone();
        let conn = crate::open_existing_db(root)?;
        let snapshot = conn.unchecked_transaction()?;
        let result = if let Some(address) = crate::coord::canonical(&snapshot, target)? {
            self.set_pointer(Pointer::Card(address));
            CommandResult::Navigated
        } else {
            self.open_target(&snapshot, target)?
        };
        self.current.capture(&snapshot)?;
        self.remember(before);
        Ok(result)
    }

    fn open_target(&mut self, conn: &Connection, target: &str) -> Result<CommandResult> {
        use crate::coord;

        if let Some(id) = coord::place_bookmark(target) {
            match coord::resolve_coord(conn, target) {
                Ok(row) => {
                    self.set_pointer(Pointer::Station(row.coord_id));
                    return Ok(CommandResult::Navigated);
                }
                Err(error) => {
                    let Some((pointer, notice)) = retired_station(conn, id)? else {
                        return Err(error);
                    };
                    self.set_pointer(pointer);
                    return Ok(CommandResult::NavigationNotice(notice));
                }
            }
        }
        let pointer = if coord::is_coordinate(target) {
            Pointer::Station(coord::resolve_coord(conn, target)?.coord_id)
        } else if coord::Handle::parse(target).is_some_and(|handle| handle.local.is_none()) {
            Pointer::Station(coord::resolve_coord(conn, &format!("{target}/0"))?.coord_id)
        } else {
            pointer_at_address(conn, target)?
                .with_context(|| format!("target `{target}` does not exist"))?
        };
        self.set_pointer(pointer);
        Ok(CommandResult::Navigated)
    }

    /// Record the place the Pointer just left, as a file browser does: a new
    /// move forgets the places `back` came from.
    fn remember(&mut self, before: Visit) {
        if before.pointer == self.current.pointer
            && before.workspace == self.current.workspace
            && before.card_id == self.current.card_id
            && before.coord_id == self.current.coord_id
        {
            return;
        }
        self.back.push(before);
        if self.back.len() > HISTORY_LIMIT {
            self.back.remove(0);
        }
        self.forward.clear();
    }

    /// Step through history. A detached Coordinate offers its Card's current filing address.
    fn step(&mut self, root: &Path, forward: bool) -> Result<CommandResult> {
        let conn = crate::open_existing_db(root)?;
        let snapshot = conn.unchecked_transaction()?;
        let mut notices = Vec::new();
        loop {
            let next = if forward {
                self.forward.pop()
            } else {
                self.back.pop()
            };
            let Some(next) = next else {
                if !notices.is_empty() {
                    return Ok(CommandResult::NavigationNotice(notices.join(" | ")));
                }
                bail!(
                    "{}",
                    if forward {
                        "nothing to go forward to; fwd follows back"
                    } else {
                        "no earlier card to go back to"
                    }
                );
            };
            let (next, notice) = next.restore(&snapshot)?;
            notices.extend(notice);
            let Some(next) = next else {
                continue;
            };
            let here = std::mem::replace(&mut self.current, next);
            if forward {
                self.back.push(here);
            } else {
                self.forward.push(here);
            }
            return Ok(if notices.is_empty() {
                CommandResult::Navigated
            } else {
                CommandResult::NavigationNotice(notices.join(" | "))
            });
        }
    }

    /// Bind a newly opened visit to its IDs and Workspace. Keep those IDs while it is open.
    fn capture_current(&mut self, root: &Path) {
        if self.current.card_id.is_none()
            && self.current.pointer != Pointer::Root
            && let Ok(conn) = crate::open_existing_db(root)
            && let Ok(snapshot) = conn.unchecked_transaction()
        {
            let _ = self.current.capture(&snapshot);
        }
    }

    fn current_card(&self, command: &str) -> Result<String> {
        match self.pointer() {
            Pointer::Root => bail!("{command} needs a Card; use go <target> first"),
            Pointer::Card(target) => Ok(target.clone()),
            Pointer::Station(_) => bail!(
                "{command} acts on a Card at its home; this is a station of a tree: use `home` first, or the station verbs (place, unplace, move-place, connect)"
            ),
        }
    }

    #[cfg(test)]
    fn at(target: &str) -> Self {
        Self {
            current: Visit::new(Pointer::Card(target.to_string()), crate::Workspace::Human),
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CardSummary {
    pub(super) address: String,
    pub(super) title: String,
    pub(super) bookmark: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Listing {
    pub(super) heading: String,
    pub(super) cards: Vec<CardSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Help {
    pub(super) summary: String,
    pub(super) commands: Vec<(&'static str, &'static str)>,
}

impl Help {
    pub(super) fn lines(&self) -> Vec<String> {
        let width = self
            .commands
            .iter()
            .map(|(syntax, _)| syntax.len())
            .max()
            .unwrap_or(0);
        std::iter::once(format!("commands: {}", self.summary))
            .chain(
                self.commands
                    .iter()
                    .map(|(syntax, description)| format!("  {syntax:<width$}  {description}")),
            )
            .collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Stats {
    pub(super) total: i64,
    pub(super) topics: i64,
    pub(super) regular: i64,
    pub(super) literature: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Status {
    pub(super) pid: String,
    pub(super) archive_root: String,
    pub(super) sqlite: String,
    pub(super) cards: i64,
    /// The `locks:` line: the active promise and its integrity, exactly as `zt status` reports it
    /// (R044, R234, S08-AC04).
    pub(super) locks: String,
    pub(super) sessions: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum CommandResult {
    Noop,
    Navigated,
    NavigationNotice(String),
    Changed,
    List(Listing),
    Stats(Stats),
    Status(Status),
    BrokenLinks(Vec<crate::link::BrokenLink>),
    Help(Help),
    Workspaces(Vec<WorkspaceSummary>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct WorkspaceSummary {
    pub(super) workspace: crate::Workspace,
    pub(super) counts: crate::workspace::WorkspaceCounts,
    pub(super) current: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Execution {
    Continue(CommandResult),
    Exit,
}

fn retired_station(conn: &Connection, id: &str) -> Result<Option<(Pointer, String)>> {
    let card_id: Option<String> = conn
        .query_row(
            "SELECT card_id FROM retired_coordinates WHERE coord_id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(card_id) = card_id else {
        return Ok(None);
    };
    Ok(Some(recover_removed_coordinate(conn, &card_id)?))
}

fn recover_removed_coordinate(conn: &Connection, card_id: &str) -> Result<(Pointer, String)> {
    Ok(match crate::coord::address_of_card_id(conn, card_id)? {
        Some(home) => {
            let notice = format!("placement removed: opened its Card at home `{home}` (Filing Coordinate)");
            (Pointer::Card(home), notice)
        }
        None => (Pointer::Root, "placement removed: its Card was deleted".to_string()),
    })
}

/// Recover a removed Coordinate at its Card's filing address. If a Card was deleted,
/// recover at the nearest existing ancestor or ROOT.
pub(super) fn recover_missing_pointer(
    root: &Path,
    state: &mut SessionState,
) -> Result<Option<String>> {
    if state.pointer() == &Pointer::Root {
        return Ok(None);
    }
    let conn = crate::open_existing_db(root)?;
    let snapshot = conn.unchecked_transaction()?;
    recover_visit(&snapshot, state)
}

fn pointer_at_address(conn: &Connection, address: &str) -> Result<Option<Pointer>> {
    if let Some(card) = crate::coord::canonical(conn, address)? {
        return Ok(Some(Pointer::Card(card)));
    }
    Ok(crate::coord::secondary_coordinate_at(conn, address)?
        .map(|(_, id)| Pointer::Station(id)))
}

fn surviving_parent(conn: &Connection, address: &str) -> Result<Pointer> {
    let mut parent = crate::parent_location(address);
    while let Some(address) = parent {
        if let Some(pointer) = pointer_at_address(conn, &address)? {
            return Ok(pointer);
        }
        parent = crate::parent_location(&address);
    }
    Ok(Pointer::Root)
}

fn recover_visit(conn: &Connection, state: &mut SessionState) -> Result<Option<String>> {
    if state.pointer() == &Pointer::Root {
        return Ok(None);
    }
    if state.current.card_id.is_none()
        && let Pointer::Card(target) = state.pointer()
        && crate::target_exists(conn, target)?
    {
        state.current.capture(conn)?;
        return Ok(None);
    }
    let (restored, notice) = state.current.clone().restore(conn)?;
    if let Some(restored) = restored {
        let workspace_changed = restored.workspace != state.workspace();
        state.current = restored;
        return Ok(notice.or_else(|| workspace_changed.then(|| {
            format!("the visited Card or station moved to workspace `{}`", state.workspace().id())
        })));
    }

    let (fallback, notice) = match state.pointer() {
        Pointer::Root => return Ok(None),
        Pointer::Station(id) => (
            Pointer::Root,
            notice.unwrap_or_else(|| format!("coordinate `{id}` no longer exists")),
        ),
        Pointer::Card(target) => (
            surviving_parent(conn, target)?,
            notice.unwrap_or_else(|| format!("card `{target}` no longer exists")),
        ),
    };
    state.set_pointer(fallback);
    state.current.capture(conn)?;
    Ok(Some(notice))
}

pub(super) fn cancel_if_visit_changed(
    conn: &Connection,
    state: &mut SessionState,
) -> Result<Option<Execution>> {
    if let Some(notice) = recover_visit(conn, state)? {
        return Ok(Some(Execution::Continue(CommandResult::NavigationNotice(
            format!("{notice}; command canceled"),
        ))));
    }
    if matches!(state.pointer(), Pointer::Card(_)) && state.current.home.is_none() {
        bail!("the visited Card has no live filing identity");
    }
    Ok(None)
}

/// The two ends of a span written `<from>..<through>`; a left-out `<from>` is the current Card, and a
/// left-out `<through>` makes the span of one Card (S8, #236).
fn span_bounds(state: &SessionState, command: &str, span: &str) -> Result<(String, String)> {
    let (from, through) = span.split_once("..").context("a span is written <from>..<through>")?;
    let from = if from.is_empty() {
        state.current_card(command)?
    } else {
        from.to_string()
    };
    let through = if through.is_empty() {
        from.clone()
    } else {
        through.to_string()
    };
    Ok((from, through))
}

/// `in` and `out` on the current Card, or on the span up to `..<through>`.
fn outline_command(
    root: &Path,
    state: &mut SessionState,
    interaction: &mut dyn Interaction,
    tool: &str,
    rest: &[&str],
) -> Result<Execution> {
    let command = if tool == "indent" { "in" } else { "out" };
    let (at, through) = match rest {
        [] => {
            let at = state.current_card(command)?;
            (at.clone(), at)
        }
        [span] if span.starts_with("..") => span_bounds(state, command, span)?,
        _ => bail!("usage: {command} [..<through>]"),
    };
    let args = serde_json::json!({"at": at, "through": through});
    tree_command(root, state, interaction, tool, args)
}

/// One tree operation from the Session (S8, #236): the plan is the operation run in a transaction
/// that rolls back; after the confirmation word it runs again and commits. The Pointer follows the
/// moved Card, or stays where a delete left the chain.
fn tree_command(
    root: &Path,
    state: &mut SessionState,
    interaction: &mut dyn Interaction,
    tool: &str,
    args: serde_json::Value,
) -> Result<Execution> {
    let _lock = crate::acquire_edit_lock(root, "session tree")?;
    let mut conn = crate::open_db(root)?;
    let plan = {
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
            return Ok(canceled);
        }
        let mut changes = crate::link_index::Changes::default();
        let applied =
            crate::tree_ops::apply_tx(root, &tx, crate::Access::Owner, tool, &args, &mut changes)?;
        crate::coord::verify_deferred_fks_in_preview(&tx)?;
        tx.rollback()?;
        applied
    };
    if let Some(word) = crate::tree_ops::confirmation(tool) {
        interaction.confirm(word, &plan.lines)?;
    }
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
        return Ok(canceled);
    }
    let mut changes = crate::link_index::Changes::default();
    let applied = crate::tree_ops::apply_tx(root, &tx, crate::Access::Owner, tool, &args, &mut changes)?;
    changes.finish(&tx)?;
    let pointer = if tool == "delete_span" {
        match pointer_at_address(&tx, &applied.address)? {
            Some(pointer) => pointer,
            None => surviving_parent(&tx, &applied.address)?,
        }
    } else {
        Pointer::Card(applied.address)
    };
    let mut visit = Visit::new(pointer, state.workspace());
    visit.capture(&tx)?;
    tx.commit()?;
    state.current = visit;
    Ok(Execution::Continue(CommandResult::Changed))
}

/// `e`: edit the Card under the Pointer, following a station to its home Card for the write.
pub(super) fn execute_edit(
    root: &Path,
    state: &mut SessionState,
    interaction: &mut dyn Interaction,
) -> Result<Execution> {
    let at = if matches!(state.pointer(), Pointer::Station(_)) {
        None
    } else {
        Some(state.current_card("e")?)
    };
    let (card, target) = {
        let _lock = crate::acquire_edit_lock(root, "session e")?;
        let conn = crate::open_existing_db(root)?;
        let snapshot = conn.unchecked_transaction()?;
        if let Some(canceled) = cancel_if_visit_changed(&snapshot, state)? {
            return Ok(canceled);
        }
        let at = match at {
            Some(at) => at,
            None => {
                let card_id = state.current.card_id.as_deref().context("station has no Card identity")?;
                crate::coord::address_of_card_id(&snapshot, card_id)?
                    .context("missing mount: the Card of this station was deleted at its home")?
            }
        };
        let card = crate::load_card(&snapshot, &at)?;
        let target = crate::EditorTarget::capture(&snapshot, &card)?;
        crate::card_type::ensure_allowed(&card, card.card_type)?;
        (card, target)
    };
    let visit = state.current.clone();
    let verify = |conn: &Connection| {
        if matches!(&visit.pointer, Pointer::Station(_)) {
            let (restored, notice) = visit.clone().restore(conn)?;
            if restored.as_ref() != Some(&visit) || notice.is_some() {
                bail!("the station changed while the editor was open; reopen it to edit");
            }
        }
        target.verify(conn, &card)
    };
    let changed = Execution::Continue(CommandResult::Changed);
    if card.is_lit && matches!(interaction.choose_literature_edit_part()?, crate::EditPart::Metadata) {
        let old_key = card.citation_key.as_deref().context("Literature Card is missing its Citation key")?;
        let initial = card.bibtex.as_deref().context("Literature Card is missing its BibTeX metadata")?;
        let mut edited = None;
        let mut validate = |text: &str| {
            let metadata = crate::literature::parse_metadata(text)?;
            crate::validate_metadata_artifacts(root, &card, &metadata.title)?;
            if metadata.citation_key != old_key {
                let conn = crate::open_existing_db(root)?;
                if metadata.citation_key.eq_ignore_ascii_case(old_key)
                    || crate::citation_key_conflicts(&conn, &metadata.citation_key, card.row_id)?
                {
                    bail!("Citation key `{}` conflicts with an existing Literature Card", metadata.citation_key);
                }
            }
            edited = Some((text.to_string(), metadata));
            Ok(())
        };
        if !interaction.edit(initial, "metadata edit", &mut validate)? {
            return Ok(changed);
        }
        let (bibtex, metadata) = edited.context("validated Literature metadata is missing")?;
        let rename_preview = if metadata.citation_key != old_key {
            let lines = {
                let conn = crate::open_existing_db(root)?;
                let snapshot = conn.unchecked_transaction()?;
                verify(&snapshot)?;
                crate::citation_rename_lines(&snapshot, old_key, &metadata.citation_key)?
            };
            interaction.confirm("move", &lines)?;
            Some(lines)
        } else {
            None
        };
        let _lock = crate::acquire_edit_lock(root, "session e")?;
        let mut conn = crate::open_existing_db(root)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current = verify(&tx)?;
        crate::validate_metadata_artifacts(root, &current, &metadata.title)?;
        crate::gate::validate_level_and_form(current.level, current.form)?;
        if let Some(preview) = rename_preview
            && crate::citation_rename_lines(&tx, old_key, &metadata.citation_key)? != preview
        {
            bail!("the Citation key rename changed during confirmation; reopen the Card to edit");
        }
        let accepted = crate::ops::edit_literature_metadata_tx(
            &tx, root, &current, &metadata.citation_key, &bibtex, &metadata.title, None,
        )?;
        let mut updated = state.current.clone();
        if matches!(updated.pointer, Pointer::Card(_)) {
            updated.pointer = Pointer::Card(metadata.citation_key);
        }
        updated.capture(&tx)?;
        tx.commit()?;
        state.current = updated;
        interaction.check(&accepted);
        return Ok(changed);
    }

    let mut accepted = None;
    let mut canceled = None;
    let mut save = |text: &str| {
        let _lock = crate::acquire_edit_lock(root, "session e")?;
        let mut conn = crate::open_existing_db(root)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current = match verify(&tx) {
            Ok(current) => current,
            Err(error) => {
                // Leave the editor on a stale target. Validation errors on the draft can retry.
                canceled = Some(error);
                return Ok(());
            }
        };
        let written = crate::save_editor_text_tx(&tx, root, &current, text, crate::ops::TypeChange::default())?;
        tx.commit()?;
        accepted = Some(written);
        Ok(())
    };
    interaction.edit(&card.text, "edit mode", &mut save)?;
    if let Some(error) = canceled {
        return Err(error);
    }
    if let Some(accepted) = accepted {
        interaction.check(&accepted);
    }
    Ok(changed)
}

/// Resolve what the user last visited before either adapter dispatches the command.
pub(super) fn dispatch(
    root: &Path,
    state: &mut SessionState,
    line: &str,
    interaction: &mut dyn Interaction,
    recovery: &mut Option<String>,
) -> Result<Execution> {
    if let Some(notice) = recover_missing_pointer(root, state)? {
        *recovery = Some(notice);
    }
    if !matches!(
        line.split_whitespace().next(),
        None | Some("q" | "go" | "root" | "ws" | "back" | "fwd" | "stats" | "status" | "lsbk" | "artifact")
    ) && let Some(notice) = recovery.take()
    {
        return Ok(Execution::Continue(CommandResult::NavigationNotice(format!(
            "{notice}; command canceled"
        ))));
    }
    execute(root, state, line, interaction)
}

fn execute(
    root: &Path,
    state: &mut SessionState,
    line: &str,
    interaction: &mut dyn Interaction,
) -> Result<Execution> {
    state.capture_current(root);
    let before = state.current.clone();
    let execution = execute_command(root, state, line, interaction);
    state.capture_current(root);
    // Every move of the Pointer is remembered, except the steps through that memory.
    if !matches!(line.split_whitespace().next(), Some("back" | "fwd")) {
        state.remember(before);
    }
    execution
}

enum NewCard {
    Topic,
    Successor { at: String, kind: crate::ops::Successor, location: String },
    Insert(crate::InsertDraft),
}

fn edit_new_card(
    root: &Path,
    state: &mut SessionState,
    interaction: &mut dyn Interaction,
    operation: &'static str,
    initial: &str,
    draft: NewCard,
) -> Result<Execution> {
    let mut outcome = Ok(Execution::Continue(CommandResult::Changed));
    let mut accepted = None;
    let mut save = |text: &str| {
        let _lock = crate::acquire_edit_lock(root, operation)?;
        let mut conn = crate::open_existing_db(root)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
            outcome = Ok(canceled);
            return Ok(());
        }
        let meta = crate::CreateMeta::default();
        let (location, shown) = match &draft {
            NewCard::Topic => crate::save_topic_tx(&tx, root, state.workspace(), text)?,
            NewCard::Successor { at, kind, location } => {
                let parent = crate::load_card(&tx, at)?;
                if let Err(error) = crate::verify_successor(&tx, &parent, *kind, location) {
                    outcome = Err(error);
                    return Ok(());
                }
                let shown = crate::save_successor_tx(&tx, root, &parent, location, &meta, text)?;
                (location.clone(), shown)
            }
            NewCard::Insert(draft) => {
                if let Err(error) = draft.verify(&tx) {
                    outcome = Err(error);
                    return Ok(());
                }
                crate::validate_card_artifacts(root, None, text)?;
                let shown = crate::place::apply_insert_plan_tx(&tx, &draft.plan, &meta, text)?;
                (draft.plan.location.clone(), shown)
            }
        };
        let mut visit = Visit::new(Pointer::Card(location), state.workspace());
        visit.capture(&tx)?;
        tx.commit()?;
        state.current = visit;
        accepted = Some(shown);
        Ok(())
    };
    interaction.edit(initial, "edit mode", &mut save)?;
    if let Some(accepted) = accepted {
        interaction.check(&accepted);
    }
    outcome
}

fn session_artifact_add(root: &Path, line: &str) -> Result<Execution> {
    const USAGE: &str = "usage: artifact add <file> [--caption <text>]";
    let args = line.trim_start().split_once(char::is_whitespace).context(USAGE)?.1.trim_start();
    let args = args.strip_prefix("add").filter(|tail| tail.starts_with(char::is_whitespace))
        .context(USAGE)?.trim_start();
    let (file, rest) = if let Some(quote) = args.chars().next().filter(|c| matches!(c, '\'' | '"')) {
        let (file, rest) = args[quote.len_utf8()..].split_once(quote).context(USAGE)?;
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            bail!("{USAGE}");
        }
        (file, rest.trim_start())
    } else {
        let end = args.find(char::is_whitespace).unwrap_or(args.len());
        (&args[..end], args[end..].trim_start())
    };
    if file.is_empty() {
        bail!("{USAGE}");
    }
    let caption = if rest.is_empty() {
        None
    } else {
        let caption = rest.strip_prefix("--caption").filter(|tail| tail.starts_with(char::is_whitespace))
            .context(USAGE)?.trim();
        if caption.is_empty() {
            bail!("{USAGE}");
        }
        let caption = caption.strip_prefix('"').and_then(|value| value.strip_suffix('"'))
            .or_else(|| caption.strip_prefix('\'').and_then(|value| value.strip_suffix('\'')))
            .unwrap_or(caption);
        Some(caption)
    };
    let added = crate::artifact_cli::add_file(root, Path::new(file), caption)?;
    Ok(Execution::Continue(CommandResult::NavigationNotice(added.markdown)))
}

fn execute_command(
    root: &Path,
    state: &mut SessionState,
    line: &str,
    interaction: &mut dyn Interaction,
) -> Result<Execution> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.first() == Some(&"artifact") {
        return session_artifact_add(root, line);
    }
    if let Some(execution) = super::station::execute(root, state, &parts, line, interaction)? {
        return Ok(execution);
    }
    match parts.as_slice() {
        [] => Ok(Execution::Continue(CommandResult::Noop)),
        ["q"] => Ok(Execution::Exit),
        ["go"] | ["root"] => {
            state.set_pointer(Pointer::Root);
            Ok(Execution::Continue(CommandResult::Navigated))
        }
        ["go", target] => {
            let conn = crate::open_existing_db(root)?;
            let snapshot = conn.unchecked_transaction()?;
            let target = target.trim_matches(|c| c == '\'' || c == '"');
            let result = state.open_target(&snapshot, target)?;
            state.current.capture(&snapshot)?;
            Ok(Execution::Continue(result))
        }
        ["go", _, _, ..] => bail!("usage: go [<target>]"),
        ["ws"] => {
            let conn = crate::open_existing_db(root)?;
            let cards = crate::load_cards(&conn)?;
            Ok(Execution::Continue(CommandResult::Workspaces(
                crate::Workspace::ALL
                    .into_iter()
                    .map(|workspace| WorkspaceSummary {
                        workspace,
                        counts: crate::workspace::counts(&cards, workspace),
                        current: workspace == state.workspace(),
                    })
                    .collect(),
            )))
        }
        ["ws", name] => {
            state.current = Visit::new(Pointer::Root, crate::Workspace::parse(name)?);
            Ok(Execution::Continue(CommandResult::Navigated))
        }
        ["ws", ..] => bail!("usage: ws [<workspace>]"),
        ["up"] => {
            if let Pointer::Card(target) = state.pointer() {
                let pointer = crate::parent_location(target)
                    .map(Pointer::Card)
                    .unwrap_or(Pointer::Root);
                state.set_pointer(pointer);
            }
            Ok(Execution::Continue(CommandResult::Navigated))
        }
        ["up", ..] => bail!("usage: up"),
        ["back"] => Ok(Execution::Continue(state.step(root, false)?)),
        ["back", ..] => bail!("usage: back"),
        ["fwd"] => Ok(Execution::Continue(state.step(root, true)?)),
        ["fwd", ..] => bail!("usage: fwd"),
        ["ls"] => {
            let conn = crate::open_existing_db(root)?;
            let (heading, cards) = super::cards_for_list(&conn, state.pointer(), state.workspace())?;
            let cards = cards
                .into_iter()
                .map(|card| {
                    let parsed = crate::parse_card_text(&card.text)?;
                    Ok(CardSummary {
                        address: card.address,
                        title: parsed.title,
                        bookmark: None,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Execution::Continue(CommandResult::List(Listing {
                heading,
                cards,
            })))
        }
        ["stats"] => {
            let counts = crate::card_counts(root)?;
            Ok(Execution::Continue(CommandResult::Stats(Stats {
                total: counts.total,
                topics: counts.topics,
                regular: counts.regular,
                literature: counts.literature,
            })))
        }
        ["status"] => {
            let counts = crate::card_counts(root)?;
            let pid = fs::read_to_string(crate::service_path(root))
                .unwrap_or_else(|_| "unknown".to_string());
            Ok(Execution::Continue(CommandResult::Status(Status {
                pid: pid.trim().to_string(),
                archive_root: root.display().to_string(),
                sqlite: crate::db_path(root).display().to_string(),
                cards: counts.total,
                locks: crate::lock_status_line(root),
                sessions: super::session_count(root),
            })))
        }
        ["lsbk"] => {
            let conn = crate::open_existing_db(root)?;
            Ok(Execution::Continue(CommandResult::BrokenLinks(
                crate::link_lifecycle(&conn)?.broken_links()?,
            )))
        }
        ["help"] => Ok(Execution::Continue(CommandResult::Help(help_for(
            pointer_context(root, state.pointer())?,
        )))),
        ["t", title @ ..] => {
            let title = title.join(" ");
            if title.trim().is_empty() || title.contains('\n') || title.contains('\r') {
                bail!("topic title must be non-empty single-line text");
            }
            edit_new_card(root, state, interaction, "session Topic", &crate::topic_template(&title), NewCard::Topic)
        }
        [command @ ("n" | "b")] => {
            let at = state.current_card(command)?;
            let (kind, operation) = if *command == "n" {
                (crate::ops::Successor::Direct, "session n")
            } else {
                (crate::ops::Successor::Side, "session b")
            };
            let location = {
                let _lock = crate::acquire_edit_lock(root, operation)?;
                let conn = crate::open_existing_db(root)?;
                let snapshot = conn.unchecked_transaction()?;
                if let Some(canceled) = cancel_if_visit_changed(&snapshot, state)? {
                    return Ok(canceled);
                }
                let parent = crate::load_card(&snapshot, &at)?;
                crate::available_successor(&snapshot, &parent, kind)?
            };
            edit_new_card(
                root, state, interaction, operation, &crate::regular_template(),
                NewCard::Successor { at, kind, location },
            )
        }
        ["l"] => {
            let mut accepted = None;
            let mut save_metadata = |text: &str| {
                let metadata = crate::literature::parse_metadata(text)?;
                let conn = crate::open_existing_db(root)?;
                if crate::citation_key_exists_case_insensitive(&conn, &metadata.citation_key)? {
                    bail!("Literature Card `{}` already exists", metadata.citation_key);
                }
                accepted = Some((text.to_string(), metadata));
                Ok(())
            };
            if !interaction.edit("", "metadata edit", &mut save_metadata)? {
                return Ok(Execution::Continue(CommandResult::Changed));
            }
            let (bibtex, metadata) =
                accepted.context("validated Literature metadata is missing")?;
            let initial_text = crate::card::card_template(&metadata.title);
            let citation_key = metadata.citation_key.clone();
            let workspace = state.workspace();
            let mut checked = None;
            let mut outcome = Ok(Execution::Continue(CommandResult::Changed));
            let mut save_text = |edited: &str| {
                let parsed = crate::parse_literature_edit_text(edited)?;
                let text = crate::compose_card_text(&metadata.title, &parsed.body, "");
                let _lock = crate::acquire_edit_lock(root, "session l")?;
                let mut conn = crate::open_existing_db(root)?;
                let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                    outcome = Ok(canceled);
                    return Ok(());
                }
                if crate::citation_key_exists_case_insensitive(&tx, &citation_key)? {
                    outcome = Err(anyhow::anyhow!("Literature Card `{citation_key}` already exists"));
                    return Ok(());
                }
                crate::validate_card_artifacts(root, None, &text)?;
                let shown = crate::insert_literature_card_tx(&tx, &citation_key, workspace, &bibtex, &text)?;
                crate::ops::finish_card_creation(&tx, &citation_key)?;
                let mut visit = Visit::new(Pointer::Card(citation_key.clone()), workspace);
                visit.capture(&tx)?;
                tx.commit()?;
                state.current = visit;
                checked = Some(shown);
                Ok(())
            };
            interaction.edit(&initial_text, "edit mode", &mut save_text)?;
            if let Some(checked) = checked {
                interaction.check(&checked);
            }
            outcome
        }
        ["e"] => execute_edit(root, state, interaction),
        // S8 (#236): span and outline commands run the shared tree-operation executor.
        ["mv", span, place, at] if span.contains("..") => {
            let (from, through) = span_bounds(state, "mv", span)?;
            let key = match *place {
                "after" => "after",
                "side" => "side_of",
                "before" => "before",
                _ => bail!("usage: mv [<from>]..<through> after|side|before <location>"),
            };
            let mut args = serde_json::json!({"from": from, "through": through});
            args[key] = serde_json::json!(at);
            tree_command(root, state, interaction, "move_span", args)
        }
        ["del", span, rest @ ..] if span.contains("..") => {
            let (from, through) = span_bounds(state, "del", span)?;
            let mut args = serde_json::json!({"from": from, "through": through});
            match rest {
                [] => {}
                ["into", into] => args["into"] = serde_json::json!(into),
                _ => bail!("usage: del [<from>]..<through> [into <location>]"),
            }
            tree_command(root, state, interaction, "delete_span", args)
        }
        ["in", rest @ ..] => outline_command(root, state, interaction, "indent", rest),
        ["out", rest @ ..] => outline_command(root, state, interaction, "outdent", rest),
        ["ord", "side", order @ ..] if !order.is_empty() => {
            let parent = state.current_card("ord")?;
            let args = serde_json::json!({"parent": parent, "side": order});
            tree_command(root, state, interaction, "reorder", args)
        }
        ["ord", "direct", spans @ ..] if !spans.is_empty() => {
            let parent = state.current_card("ord")?;
            let spans = spans
                .iter()
                .map(|span| match span.split_once("..") {
                    Some((from, through)) => serde_json::json!([from, through]),
                    None => serde_json::json!([span]),
                })
                .collect::<Vec<_>>();
            let args = serde_json::json!({"parent": parent, "direct": spans});
            tree_command(root, state, interaction, "reorder", args)
        }
        ["ord", ..] => bail!("usage: ord side <card> <card> ... | ord direct <from>..<through> ..."),
        ["del", rest @ ..] => {
            let keep_root = match rest {
                [] => false,
                ["keep-root"] => true,
                _ => bail!("usage: del [keep-root]"),
            };
            let at = state.current_card("del")?;
            let _lock = crate::acquire_edit_lock(root, "session del")?;
            let mut conn = crate::open_db(root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                return Ok(canceled);
            }
            let plan = if keep_root {
                crate::keep_root_delete_plan(&tx, &at)?
            } else {
                crate::delete_plan(&tx, &at)?
            };
            // R232 (S08-AC02): no confirmation is asked for a deletion the Lock forbids. R030: a
            // Locked tree is refused even when its delete set is empty.
            crate::tree_lock::ensure_unlocked(&tx, plan.gate())?;
            let mut lines = crate::delete_verification_lines(&plan);
            let kept_root = plan.kept_root().map(|(root, _)| root);
            lines.extend(crate::coord::delete_impact_lines(&tx, &plan.delete_set, kept_root)?);
            interaction.confirm(&plan.confirmation, &lines)?;
            let host_work = match kept_root {
                Some(root) => crate::coord::keep_root_has_host_work(&tx, root)?,
                None => matches!(plan.scope, crate::DeleteScope::Tree { .. }),
            };
            if !plan.delete_set.is_empty() || host_work {
                let mut changes = crate::link_index::Changes::default();
                crate::apply_delete_plan_into(&tx, &plan, &mut changes)?;
                changes.finish(&tx)?;
            }
            let pointer = match kept_root {
                Some(root_address) => Pointer::Card(root_address.to_string()),
                None => surviving_parent(&tx, &at)?,
            };
            let mut visit = Visit::new(pointer, state.workspace());
            visit.capture(&tx)?;
            tx.commit()?;
            state.current = visit;
            Ok(Execution::Continue(CommandResult::Changed))
        }
        ["mv", rest @ ..] if !rest.is_empty() => {
            let at = state.current_card("mv")?;
            let (alone, rest) = match rest {
                ["alone", rest @ ..] => (true, rest),
                rest => (false, rest),
            };
            let target = match rest {
                ["before", before] => crate::place::Target::Before((*before).to_string()),
                [to] if *to != "before" && *to != "alone" => {
                    crate::place::Target::To((*to).to_string())
                }
                _ => bail!("usage: mv [alone] <new-location> | mv [alone] before <location>"),
            };
            let _lock = crate::acquire_edit_lock(root, "session mv")?;
            let mut conn = crate::open_db(root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                return Ok(canceled);
            }
            let plan = crate::place::move_plan(&tx, &at, &target, alone)?;
            // R232 (S08-AC02): the complete mapping refuses before the confirmation prompt.
            crate::tree_lock::ensure_unlocked(&tx, crate::tree_lock::Change::Mapping(&plan.mapping))?;
            interaction.confirm("move", &crate::move_verification_lines(&plan))?;
            let mut changes = crate::link_index::Changes::default();
            crate::apply_location_mapping_tx(&tx, &plan.mapping, &mut changes)?;
            changes.finish(&tx)?;
            let moved_to = plan.mapping.get(&at).cloned().unwrap_or(at);
            let mut visit = Visit::new(Pointer::Card(moved_to), state.workspace());
            visit.capture(&tx)?;
            tx.commit()?;
            state.current = visit;
            Ok(Execution::Continue(CommandResult::Changed))
        }
        ["mv"] => bail!("usage: mv [alone] <new-location> | mv [alone] before <location>"),
        ["ins"] => {
            let at = state.current_card("ins")?;
            let draft = {
                let _lock = crate::acquire_edit_lock(root, "session ins")?;
                let conn = crate::open_existing_db(root)?;
                let snapshot = conn.unchecked_transaction()?;
                if let Some(canceled) = cancel_if_visit_changed(&snapshot, state)? {
                    return Ok(canceled);
                }
                crate::InsertDraft::prepare(&snapshot, &at)?
            };
            interaction.confirm("insert", &crate::place::insert_verification_lines(&draft.plan))?;
            edit_new_card(
                root, state, interaction, "session ins", &crate::regular_template(),
                NewCard::Insert(draft),
            )
        }
        ["ty", name, label @ ..] => {
            let at = state.current_card("ty")?;
            let card_type = crate::CardType::parse(name)?;
            // A facet is the rest of the line, so it may hold spaces.
            let facet = match label {
                [] => None,
                _ if card_type == crate::CardType::Model => {
                    Some(crate::model::Facet::parse(&label.join(" "))?)
                }
                _ => bail!("only Model Cards can have a Model facet"),
            };
            let _lock = crate::acquire_edit_lock(root, "session ty")?;
            let mut conn = crate::open_db(root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                return Ok(canceled);
            }
            let card = crate::load_card(&tx, &at)?;
            // A part keeps its emphasis while it stays a part. The type change is one combined
            // candidate through the same gate as every other authoring route (R0163).
            let emphasis = card.emphasis.filter(|_| facet.is_some());
            let change = crate::ops::TypeChange {
                card_type: Some(card_type),
                facet: Some(facet),
                emphasis: Some(emphasis),
                ..crate::ops::TypeChange::default()
            };
            let (_, accepted) = crate::ops::edit_and_finish_tx(
                &tx,
                crate::Access::Owner,
                &at,
                None,
                change,
                None,
            )?;
            tx.commit()?;
            interaction.check(&accepted);
            Ok(Execution::Continue(CommandResult::Changed))
        }
        ["ty", ..] => bail!("usage: ty <idea|event|finding|model|hub|term|cited> [<facet>]"),
        ["lv", value] => {
            let at = state.current_card("lv")?;
            let _lock = crate::acquire_edit_lock(root, "session lv")?;
            let mut conn = crate::open_db(root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                return Ok(canceled);
            }
            let card = crate::load_card(&tx, &at)?;
            let change = if card.card_type == crate::CardType::Hub {
                let level = if value.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(crate::hub::HubLevel::parse(value)?)
                };
                crate::ops::TypeChange {
                    hub_level: Some(level),
                    ..crate::ops::TypeChange::default()
                }
            } else {
                let level = crate::model::parse_optional_level(value)?;
                crate::ops::TypeChange {
                    level: Some(level),
                    ..crate::ops::TypeChange::default()
                }
            };
            let (_, accepted) =
                crate::ops::edit_and_finish_tx(&tx, crate::Access::Owner, &at, None, change, None)?;
            tx.commit()?;
            interaction.check(&accepted);
            Ok(Execution::Continue(CommandResult::Changed))
        }
        ["lv", ..] => bail!("usage: lv <level|none>"),
        ["lt", value] => {
            let at = state.current_card("lt")?;
            let literature_type = crate::literature::LiteratureType::parse(value)?;
            let _lock = crate::acquire_edit_lock(root, "session lt")?;
            let mut conn = crate::open_db(root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                return Ok(canceled);
            }
            let card = crate::load_card(&tx, &at)?;
            if !card.is_lit {
                bail!("`{at}` has no Literature type: only a Literature Card has one");
            }
            crate::ops::set_literature_type_tx(&tx, &card, literature_type)?;
            tx.commit()?;
            Ok(Execution::Continue(CommandResult::Changed))
        }
        ["lt", ..] => bail!("usage: lt <history|economics|mathematics|others>"),
        ["mf", value] => {
            let at = state.current_card("mf")?;
            let form = crate::math::parse_optional_form(value)?;
            let _lock = crate::acquire_edit_lock(root, "session mf")?;
            let mut conn = crate::open_db(root)?;
            let change = crate::ops::TypeChange {
                form: Some(form),
                ..crate::ops::TypeChange::default()
            };
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if let Some(canceled) = cancel_if_visit_changed(&tx, state)? {
                return Ok(canceled);
            }
            let (_, accepted) =
                crate::ops::edit_and_finish_tx(&tx, crate::Access::Owner, &at, None, change, None)?;
            tx.commit()?;
            interaction.check(&accepted);
            Ok(Execution::Continue(CommandResult::Changed))
        }
        ["mf", ..] => bail!("usage: mf <form|none>"),
        [name, ..] => bail!("unknown session command: {name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct NoopInteraction;

    impl Interaction for NoopInteraction {
        fn edit(
            &mut self,
            _initial_text: &str,
            _header: &str,
            _save: &mut dyn FnMut(&str) -> Result<()>,
        ) -> Result<bool> {
            panic!("read-only command unexpectedly requested editing")
        }

        fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart> {
            panic!("read-only command unexpectedly requested an edit choice")
        }

        fn confirm(&mut self, _expected: &str, _lines: &[String]) -> Result<()> {
            panic!("read-only command unexpectedly requested confirmation")
        }
    }

    fn execute_without_interaction(
        root: &Path,
        state: &mut SessionState,
        line: &str,
    ) -> Result<Execution> {
        execute(root, state, line, &mut NoopInteraction)
    }

    #[test]
    fn artifact_add_returns_canonical_markdown_without_moving_the_pointer() -> Result<()> {
        let temp = tempfile::tempdir()?;
        crate::initialize_database(temp.path())?;
        let file = temp.path().join("session image.png");
        let bytes = crate::artifact::tests::PNG;
        fs::write(&file, bytes)?;
        let mut state = SessionState::root();
        let result = execute_without_interaction(
            temp.path(), &mut state, &format!("artifact add \"{}\" --caption \"Figure [a]\"", file.display()),
        )?;
        let digest = crate::artifact::sha256_hex(bytes);
        assert!(matches!(result, Execution::Continue(CommandResult::NavigationNotice(markdown))
            if markdown == format!("![Figure &#91;a&#93;](artifact:{digest})")));
        assert!(matches!(state.pointer(), Pointer::Root));
        assert_eq!(crate::artifact::source(temp.path(), &digest), Some(crate::artifact::local_source()));
        Ok(())
    }

    #[test]
    fn root_visits_in_different_workspaces_have_distinct_history() {
        let mut state = SessionState::root();
        let human = state.current.clone();
        state.current.workspace = crate::Workspace::Agent;
        state.remember(human.clone());
        assert_eq!(state.back, [human]);
        state.remember(state.current.clone());
        assert_eq!(state.back.len(), 1);
    }

    struct ScriptedInteraction {
        edits: VecDeque<Option<String>>,
        choices: VecDeque<crate::EditPart>,
        confirmations: VecDeque<String>,
    }

    impl Interaction for ScriptedInteraction {
        fn edit(
            &mut self,
            _initial_text: &str,
            _header: &str,
            save: &mut dyn FnMut(&str) -> Result<()>,
        ) -> Result<bool> {
            let Some(text) = self.edits.pop_front().expect("scripted edit") else {
                return Ok(false);
            };
            save(&text)?;
            Ok(true)
        }

        fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart> {
            Ok(self.choices.pop_front().expect("scripted edit choice"))
        }

        fn confirm(&mut self, expected: &str, _lines: &[String]) -> Result<()> {
            let actual = self
                .confirmations
                .pop_front()
                .expect("scripted confirmation");
            if actual == expected {
                Ok(())
            } else {
                bail!("confirmation did not match")
            }
        }
    }

    #[test]
    fn bare_go_returns_to_root_and_extra_arguments_preserve_the_pointer() {
        let mut state = SessionState::at("0/1");

        let error = execute_without_interaction(Path::new("unused"), &mut state, "go 0/0 extra")
            .expect_err("extra go arguments must fail");
        assert_eq!(error.to_string(), "usage: go [<target>]");
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));

        assert_eq!(
            execute_without_interaction(Path::new("unused"), &mut state, "  go  ")
                .expect("bare go"),
            Execution::Continue(CommandResult::Navigated)
        );
        assert_eq!(state.pointer(), &Pointer::Root);
    }

    #[test]
    fn go_moves_only_to_an_existing_location_or_citation_key() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let conn = crate::open_db(temp.path()).expect("open database");
        conn.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text)\
             VALUES('0/0', NULL, 1, 0, NULL, '# Topic\n\n<!-- zt:reverse-links -->\n')",
            [],
        )
        .expect("insert target");
        drop(conn);
        let mut state = SessionState::root();

        assert_eq!(
            execute_without_interaction(temp.path(), &mut state, "go 0/0").expect("go to target"),
            Execution::Continue(CommandResult::Navigated)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/0".to_string()));

        let error = execute_without_interaction(temp.path(), &mut state, "go Missing")
            .expect_err("missing target must fail");
        assert_eq!(error.to_string(), "target `Missing` does not exist");
        assert_eq!(state.pointer(), &Pointer::Card("0/0".to_string()));
    }

    #[test]
    fn q_exits_without_changing_the_pointer() {
        let mut state = SessionState::at("0/1");

        assert_eq!(
            execute_without_interaction(Path::new("unused"), &mut state, "q").expect("quit"),
            Execution::Exit
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
    }

    #[test]
    fn unknown_commands_report_only_the_first_token() {
        let mut state = SessionState::root();

        for (line, expected) in [
            ("zt e", "unknown session command: zt"),
            ("mystery extra", "unknown session command: mystery"),
            ("root extra", "unknown session command: root"),
        ] {
            let error = execute_without_interaction(Path::new("unused"), &mut state, line)
                .expect_err("unknown command must fail");
            assert_eq!(error.to_string(), expected);
            assert_eq!(state.pointer(), &Pointer::Root);
        }
    }

    #[test]
    fn ls_returns_structured_cards_for_the_current_pointer() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let conn = crate::open_db(temp.path()).expect("open database");
        conn.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text) VALUES\
             ('0/0', NULL, 1, 0, NULL, '# Topic\n\n<!-- zt:reverse-links -->\n'),\
             (NULL, 'LitA', 0, 1, '@book{LitA, title={Work}}', '# Work\n\n<!-- zt:reverse-links -->\n')",
            [],
        )
        .expect("insert cards");
        drop(conn);
        let mut state = SessionState::root();

        assert_eq!(
            execute_without_interaction(temp.path(), &mut state, "ls").expect("list Cards"),
            Execution::Continue(CommandResult::List(Listing {
                heading: "human workspace topics and literature: 2".to_string(),
                cards: vec![
                    CardSummary {
                        address: "0/0".to_string(),
                        title: "Topic".to_string(),
                        bookmark: None,
                    },
                    CardSummary {
                        address: "LitA".to_string(),
                        title: "Work".to_string(),
                        bookmark: None,
                    },
                ],
            }))
        );
    }

    // Write fixtures through the Card operations so each seed has a v2 Filing Coordinate.
    fn seed_topic(root: &Path, workspace: crate::Workspace, text: &str) {
        crate::ops::create_topic(root, crate::Access::Owner, workspace, text).expect("seed Topic");
    }

    fn seed_successor(root: &Path, kind: crate::ops::Successor, at: &str, text: &str) {
        crate::ops::create_successor(
            root,
            crate::Access::Owner,
            kind,
            at,
            crate::CardType::Idea,
            None,
            text,
        )
        .expect("seed successor");
    }

    fn seed_literature(root: &Path, bibtex: &str, text: &str) {
        crate::ops::create_literature(root, crate::Access::Owner, crate::Workspace::Human, bibtex, text)
            .expect("seed Literature Card");
    }

    fn insert_literature_tree(root: &Path) {
        use crate::ops::Successor::{Direct, Side};
        seed_topic(root, crate::Workspace::Human, "# Topic\n");
        seed_successor(root, Direct, "0/0", "# Idea\n");
        seed_literature(root, "@book{LitA, title={Work}}", "");
        seed_successor(root, Direct, "LitA", "# Note\n");
        seed_successor(root, Side, "LitA/1", "# Aside\n");
        seed_literature(root, "@book{LitB, title={Other}}", "");
    }

    #[test]
    fn ls_on_a_literature_tree_lists_only_that_tree_root_first() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());

        for pointer in ["LitA", "LitA/1|a"] {
            let mut state = SessionState::at(pointer);
            let Execution::Continue(CommandResult::List(listing)) =
                execute_without_interaction(temp.path(), &mut state, "ls").expect("list tree")
            else {
                panic!("ls must return a Listing");
            };
            assert_eq!(listing.heading, "Literature tree LitA: 3 cards");
            assert_eq!(
                listing
                    .cards
                    .iter()
                    .map(|card| card.address.as_str())
                    .collect::<Vec<_>>(),
                ["LitA", "LitA/1", "LitA/1|a"]
            );
        }
    }

    #[test]
    fn up_walks_to_the_parent_then_the_tree_root_then_root() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA/1|a");

        for expected in [
            Pointer::Card("LitA/1".to_string()),
            Pointer::Card("LitA".to_string()),
            Pointer::Root,
            Pointer::Root,
        ] {
            assert_eq!(
                execute_without_interaction(temp.path(), &mut state, "up").expect("up"),
                Execution::Continue(CommandResult::Navigated)
            );
            assert_eq!(state.pointer(), &expected);
        }
        let error = execute_without_interaction(temp.path(), &mut state, "up 2")
            .expect_err("up takes no arguments");
        assert_eq!(error.to_string(), "usage: up");
    }

    #[test]
    fn back_and_fwd_retrace_the_pointer_like_a_file_browser() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA/1|a");
        let run = |state: &mut SessionState, line: &str| {
            execute_without_interaction(temp.path(), state, line).map(|_| state.pointer().clone())
        };
        let card = |address: &str| Pointer::Card(address.to_string());

        run(&mut state, "go LitA").expect("go");
        run(&mut state, "up").expect("up");
        assert_eq!(run(&mut state, "back").expect("back"), card("LitA"));
        assert_eq!(run(&mut state, "back").expect("back"), card("LitA/1|a"));
        let error = run(&mut state, "back").expect_err("nothing earlier");
        assert_eq!(error.to_string(), "no earlier card to go back to");
        assert_eq!(state.pointer(), &card("LitA/1|a"));
        assert_eq!(run(&mut state, "fwd").expect("fwd"), card("LitA"));
        assert_eq!(run(&mut state, "fwd").expect("fwd"), Pointer::Root);
        run(&mut state, "fwd").expect_err("nothing later");

        // A new move forgets the places back came from.
        run(&mut state, "back").expect("back");
        run(&mut state, "go LitA/1").expect("go");
        run(&mut state, "fwd").expect_err("a new move clears fwd");
        assert_eq!(run(&mut state, "back").expect("back"), card("LitA"));

        // A place whose Card is gone is skipped.
        run(&mut state, "go LitA/1|a").expect("go");
        run(&mut state, "go LitA/1").expect("go");
        let mut other_session = SessionState::at("LitA/1|a");
        execute(temp.path(), &mut other_session, "del", &mut recorder(&["delete"]))
            .expect("delete the Card in another Session");
        let restored = execute_without_interaction(temp.path(), &mut state, "back").expect("back");
        assert!(
            matches!(restored, Execution::Continue(CommandResult::NavigationNotice(notice)) if notice.contains("deleted"))
        );
        assert_eq!(state.pointer(), &card("LitA"));
        run(&mut state, "back 2").expect_err("back takes no arguments");
    }

    #[test]
    fn literature_card_direct_successor_starts_its_own_tree() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitB");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# First\n\nnote\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::new(),
            confirmations: VecDeque::new(),
        };

        execute(temp.path(), &mut state, "n", &mut interaction).expect("create LitB/1");
        assert_eq!(state.pointer(), &Pointer::Card("LitB/1".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        let card = crate::load_card(&conn, "LitB/1").expect("Literature tree Card");
        assert!(!card.is_lit && !card.is_topic);
        let root = crate::load_card(&conn, "LitB").expect("Literature Card");
        assert_eq!(root.bibtex.as_deref(), Some("@book{LitB, title={Other}}"));
    }

    #[test]
    fn tree_roots_refuse_side_successors_and_moves_with_consistent_wording() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());

        for (pointer, line, expected) in [
            ("0/0", "b", "side successors cannot start from a Topic Card"),
            (
                "LitA",
                "b",
                "side successors cannot start from a Literature Card",
            ),
            ("0/0", "mv 0/1|a", "Topic Cards cannot be moved"),
            (
                "LitA",
                "mv 0/1|a",
                "Literature Card cannot be moved; edit metadata to change its Citation key",
            ),
        ] {
            let mut state = SessionState::at(pointer);
            let error = execute_without_interaction(temp.path(), &mut state, line)
                .expect_err("tree roots refuse this command");
            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn literature_tree_cards_never_cross_the_tree_boundary() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());

        for (pointer, line, expected) in [
            (
                "LitA/1|a",
                "mv LitB/1",
                "Literature tree Cards cannot leave Literature tree `LitA`",
            ),
            (
                "LitA/1|a",
                "mv 0/2",
                "Literature tree Cards cannot leave Literature tree `LitA`",
            ),
            (
                "0/1",
                "mv LitA/2",
                "Topic tree Cards cannot move into Literature tree `LitA`",
            ),
        ] {
            let mut state = SessionState::at(pointer);
            let error = execute_without_interaction(temp.path(), &mut state, line)
                .expect_err("cross-tree move must fail before confirmation");
            assert_eq!(error.to_string(), expected);
            assert_eq!(state.pointer(), &Pointer::Card(pointer.to_string()));
        }
        let conn = crate::open_db(temp.path()).expect("open database");
        for location in ["LitA/1|a", "0/1"] {
            crate::load_card(&conn, location).expect("refused move leaves Card in place");
        }
    }

    #[test]
    fn literature_tree_cards_move_within_their_own_tree() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA/1|a");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::new(),
            choices: VecDeque::new(),
            confirmations: VecDeque::from(["move".to_string()]),
        };

        execute(temp.path(), &mut state, "mv LitA/2", &mut interaction).expect("move in tree");
        assert_eq!(state.pointer(), &Pointer::Card("LitA/2".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert!(crate::load_card(&conn, "LitA/1|a").is_err());
        crate::load_card(&conn, "LitA/2").expect("moved within LitA");
    }

    #[test]
    fn deleting_a_literature_card_deletes_its_tree_after_citation_key_confirmation() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::new(),
            choices: VecDeque::new(),
            confirmations: VecDeque::from(["delete".to_string(), "LitA".to_string()]),
        };

        let error = execute(temp.path(), &mut state, "del", &mut interaction)
            .expect_err("a tree root needs its own address as confirmation");
        assert_eq!(error.to_string(), "confirmation did not match");
        execute(temp.path(), &mut state, "del", &mut interaction).expect("delete tree");
        assert_eq!(state.pointer(), &Pointer::Root);
        let conn = crate::open_db(temp.path()).expect("open database");
        for address in ["LitA", "LitA/1", "LitA/1|a"] {
            assert!(
                crate::load_card(&conn, address).is_err(),
                "{address} remains"
            );
        }
        crate::load_card(&conn, "LitB").expect("other Literature tree survives");
        crate::load_card(&conn, "0/1").expect("Topic tree survives");
    }

    #[test]
    fn citation_key_rename_renames_the_whole_literature_tree_and_its_links() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let conn = crate::open_db(temp.path()).expect("open database");
        conn.execute(
            "UPDATE cards SET text = '# Idea\n\nsee [[LitA/1|a]] and [[LitA]]\n\n<!-- zt:reverse-links -->\n'\
             WHERE location = '0/1'",
            [],
        )
        .expect("link into the Literature tree");
        crate::link_index::rebuild(&conn).expect("index the seeded Cards");
        drop(conn);
        let mut state = SessionState::at("LitA");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some("@book{LitC, title={Work}}".to_string())]),
            choices: VecDeque::from([crate::EditPart::Metadata]),
            confirmations: VecDeque::from(["move".to_string()]),
        };

        execute(temp.path(), &mut state, "e", &mut interaction).expect("rename tree");
        assert_eq!(state.pointer(), &Pointer::Card("LitC".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        for (old, new) in [("LitA/1", "LitC/1"), ("LitA/1|a", "LitC/1|a")] {
            assert!(crate::load_card(&conn, old).is_err(), "{old} remains");
            crate::load_card(&conn, new).expect("renamed tree Card");
        }
        assert!(
            crate::load_card(&conn, "0/1")
                .expect("link source")
                .text
                .contains("see [[LitC/1|a]] and [[LitC]]")
        );
        assert_eq!(
            crate::citation_rename_lines(&conn, "LitC", "LitD").expect("rename preview"),
            [
                "citation key rename:",
                "LitC -> LitD",
                "LitC/1 -> LitD/1",
                "LitC/1|a -> LitD/1|a",
                "renamed cards: 3",
                "link macros rewritten: 2",
            ]
        );
    }

    #[test]
    fn pointer_commands_on_root_name_the_command_and_the_fix() {
        let mut state = SessionState::root();
        for command in ["n", "b", "e", "del"] {
            let error = execute_without_interaction(Path::new("unused"), &mut state, command)
                .expect_err("ROOT has no current Card");
            assert_eq!(
                error.to_string(),
                format!("{command} needs a Card; use go <target> first")
            );
        }
        let error = execute_without_interaction(Path::new("unused"), &mut state, "ty event")
            .expect_err("ROOT has no current Card");
        assert_eq!(error.to_string(), "ty needs a Card; use go <target> first");
    }

    #[test]
    fn ty_sets_the_type_of_the_current_regular_card_only() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n");
        seed_successor(temp.path(), crate::ops::Successor::Direct, "0/0", "# Base\n\nbody\n");
        let card_type = |at: &str| {
            let conn = crate::open_db(temp.path()).expect("open database");
            crate::load_card(&conn, at).expect("card").card_type
        };
        assert_eq!(card_type("0/1"), crate::CardType::Idea);

        let mut state = SessionState::at("0/1");
        for (line, expected) in [
            ("ty event", crate::CardType::Event),
            ("ty finding", crate::CardType::Finding),
            ("ty MODEL", crate::CardType::Model),
            ("ty TERM", crate::CardType::Term),
            ("ty idea", crate::CardType::Idea),
        ] {
            assert_eq!(
                execute_without_interaction(temp.path(), &mut state, line).expect("set type"),
                Execution::Continue(CommandResult::Changed)
            );
            assert_eq!(card_type("0/1"), expected);
            assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
        }
        for (line, expected) in [
            (
                "ty fact",
                "unknown card type `fact`; expected idea, event, finding, model, hub, term, or cited",
            ),
            ("ty", "usage: ty <idea|event|finding|model|hub|term|cited> [<facet>]"),
            (
                "ty event model x",
                "only Model Cards can have a Model facet",
            ),
            (
                "ty event setting",
                "only Model Cards can have a Model facet",
            ),
        ] {
            let error =
                execute_without_interaction(temp.path(), &mut state, line).expect_err("invalid ty");
            assert_eq!(error.to_string(), expected);
        }

        let mut state = SessionState::at("0/0");
        let error = execute_without_interaction(temp.path(), &mut state, "ty event")
            .expect_err("tree roots stay Idea Cards");
        assert_eq!(
            error.to_string(),
            "only Regular Cards can be Event, Finding, Model, Hub, Term, or Cited Cards"
        );
        assert_eq!(card_type("0/0"), crate::CardType::Idea);
    }

    /// S04-AC03/R0163: the Session's own type setter reaches the shared gate; an
    /// enforcing archive refuses the retype and leaves the stored type alone.
    #[test]
    fn the_session_retype_reaches_the_shared_gate() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_topic(temp.path(), crate::Workspace::Agent, "# Topic\n\n主题说明。\n");
        seed_successor(temp.path(), crate::ops::Successor::Direct, "0/0", "# Base\n\n这一段说明背景并给出充分理由。这一段说明结果如何出现。它让读者看到条件。\n");
        let mut conn = crate::open_db(temp.path()).expect("open database");
        crate::gate::change_stage(&mut conn, "enforce").expect("enforce");
        drop(conn);
        let card_type = |at: &str| {
            let conn = crate::open_db(temp.path()).expect("open database");
            crate::load_card(&conn, at).expect("card").card_type
        };
        let mut state = SessionState::at("0/1");
        let error = execute_without_interaction(temp.path(), &mut state, "ty event")
            .expect_err("an Event must meet the Event format");
        assert!(
            error.downcast_ref::<crate::gate::Refusal>().is_some(),
            "{error:#}"
        );
        assert_eq!(card_type("0/1"), crate::CardType::Idea);
    }

    /// S11 (#134) R263: `del keep-root` empties a Tree and keeps the Pointer on its retained root.
    #[test]
    fn keep_root_empties_a_tree_and_keeps_the_pointer_on_its_root() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::new(),
            choices: VecDeque::new(),
            confirmations: VecDeque::from(["LitA".to_string()]),
        };

        execute(temp.path(), &mut state, "del keep-root", &mut interaction).expect("empty the tree");
        assert_eq!(state.pointer(), &Pointer::Card("LitA".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        crate::load_card(&conn, "LitA").expect("the root stays");
        for address in ["LitA/1", "LitA/1|a"] {
            assert!(crate::load_card(&conn, address).is_err(), "{address} remains");
        }
        crate::load_card(&conn, "LitB").expect("another Literature tree survives");
        crate::load_card(&conn, "0/1").expect("a Topic tree survives");
    }

    /// S11 (#134) S11-AC01: only a Tree root may be emptied, and the word `keep-root` is fixed.
    #[test]
    fn keep_root_refuses_a_regular_card_and_any_other_argument() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA/1");

        let error = execute_without_interaction(temp.path(), &mut state, "del keep-root")
            .expect_err("a Regular Card cannot be emptied");
        assert_eq!(
            error.to_string(),
            "keep root takes a Tree root (a Topic like 3/0 or a Citation key); `LitA/1` is a Regular Card"
        );
        assert_eq!(state.pointer(), &Pointer::Card("LitA/1".to_string()));
        for line in ["del keep root", "del Keep-Root", "del --all"] {
            let error = execute_without_interaction(temp.path(), &mut state, line)
                .expect_err("another argument is not a delete scope");
            assert_eq!(error.to_string(), "usage: del [keep-root]", "{line}");
        }
        let conn = crate::open_db(temp.path()).expect("open database");
        for address in ["LitA", "LitA/1", "LitA/1|a"] {
            crate::load_card(&conn, address).expect("a refused command changes nothing");
        }
    }

    #[test]
    fn missing_pointer_recovers_to_the_nearest_existing_ancestor() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());
        let mut state = SessionState::at("LitA/1|a|3");

        assert_eq!(
            recover_missing_pointer(temp.path(), &mut state).expect("recover"),
            Some("card `LitA/1|a|3` no longer exists".to_string())
        );
        assert_eq!(state.pointer(), &Pointer::Card("LitA/1|a".to_string()));
        assert_eq!(
            recover_missing_pointer(temp.path(), &mut state).expect("existing Pointer"),
            None
        );
    }

    #[test]
    fn stats_returns_structured_card_kind_counts() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let conn = crate::open_db(temp.path()).expect("open database");
        conn.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text) VALUES\
             ('0/0', NULL, 1, 0, NULL, '# Topic\n\n<!-- zt:reverse-links -->\n'),\
             ('0/1', NULL, 0, 0, NULL, '# Card\n\n<!-- zt:reverse-links -->\n'),\
             (NULL, 'LitA', 0, 1, '@book{LitA, title={Work}}', '# Work\n\n<!-- zt:reverse-links -->\n')",
            [],
        )
        .expect("insert cards");
        drop(conn);
        let mut state = SessionState::root();

        assert_eq!(
            execute_without_interaction(temp.path(), &mut state, "stats").expect("Card stats"),
            Execution::Continue(CommandResult::Stats(Stats {
                total: 3,
                topics: 1,
                regular: 1,
                literature: 1,
            }))
        );
    }

    #[test]
    fn status_returns_session_service_data_without_formatting_it() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        fs::write(crate::service_path(temp.path()), "123\n").expect("service pid");
        let mut state = SessionState::root();

        assert_eq!(
            execute_without_interaction(temp.path(), &mut state, "status").expect("Session status"),
            Execution::Continue(CommandResult::Status(Status {
                pid: "123".to_string(),
                archive_root: temp.path().display().to_string(),
                sqlite: crate::db_path(temp.path()).display().to_string(),
                cards: 0,
                locks: "locks: 0 trees, 0 cards, 0 pinned targets; integrity ok".to_string(),
                sessions: 0,
            }))
        );
    }

    #[test]
    fn lsbk_returns_the_link_modules_structured_broken_links() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let conn = crate::open_db(temp.path()).expect("open database");
        conn.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text)\
             VALUES('0/0', NULL, 1, 0, NULL, '# Topic\n\nsee [[Missing]]\n\n<!-- zt:reverse-links -->\n')",
            [],
        )
        .expect("insert source");
        drop(conn);
        let mut state = SessionState::root();

        assert_eq!(
            execute_without_interaction(temp.path(), &mut state, "lsbk").expect("Broken links"),
            Execution::Continue(CommandResult::BrokenLinks(vec![crate::link::BrokenLink {
                source_address: "0/0".to_string(),
                source_title: "Topic".to_string(),
                target: "Missing".to_string(),
                label: None,
                reason: crate::link::BrokenReason::Missing,
                source_line: "see [[Missing]]".to_string(),
            }]))
        );
    }

    #[test]
    fn help_shows_only_the_commands_available_at_the_pointer() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        insert_literature_tree(temp.path());

        for (pointer, expected) in [
            (
                SessionState::root(),
                "go [<target>] | root | ws [<workspace>] | back | fwd | ls | t <title> | l | stats | status | lsbk | artifact add <file> [--caption <text>] | help | q",
            ),
            (
                SessionState::at("0/0"),
                "go [<target>] | root | ws [<workspace>] | up | back | fwd | ls | t <title> | l | n | e | del [keep-root] | ord side <card> <card> ... | ord direct <from>..<through> ... | lt <history|economics|mathematics|others> | places | add-coord <target> [side] [gloss...] | detach-coord [reattach|detach] | promote <location> | stats | status | lsbk | artifact add <file> [--caption <text>] | help | q",
            ),
            (
                SessionState::at("LitA"),
                "go [<target>] | root | ws [<workspace>] | up | back | fwd | ls | t <title> | l | n | e | del [keep-root] | ord side <card> <card> ... | ord direct <from>..<through> ... | lt <history|economics|mathematics|others> | places | add-coord <target> [side] [gloss...] | detach-coord [reattach|detach] | promote <location> | stats | status | lsbk | artifact add <file> [--caption <text>] | help | q",
            ),
            (
                SessionState::at("LitA/1"),
                "go [<target>] | root | ws [<workspace>] | up | back | fwd | ls | t <title> | l | n | b | e | del [keep-root] | ins | mv [alone] <new-location> | mv [alone] before <location> | mv [<from>]..<through> after|side|before <location> | del [<from>]..<through> [into <location>] | in [..<through>] | out [..<through>] | ord side <card> <card> ... | ord direct <from>..<through> ... | ty <idea|event|finding|model|hub|term|cited> [<facet>] | lv <level|none> | mf <form|none> | places | add-coord <target> [side] [gloss...] | detach-coord [reattach|detach] | promote <location> | stats | status | lsbk | artifact add <file> [--caption <text>] | help | q",
            ),
        ] {
            let mut state = pointer;
            let Execution::Continue(CommandResult::Help(help)) =
                execute_without_interaction(temp.path(), &mut state, "help").expect("help")
            else {
                panic!("help must return Help");
            };
            assert_eq!(help.summary, expected);
            let lines = help.lines();
            assert_eq!(lines[0], format!("commands: {expected}"));
            assert_eq!(lines.len(), help.commands.len() + 1);
        }
    }

    #[test]
    fn topic_creation_uses_the_editor_and_moves_pointer_only_after_save() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let mut state = SessionState::root();
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# My Topic\n\nbody\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::new(),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "t My Topic", &mut interaction).expect("create Topic"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/0".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert_eq!(
            crate::load_card(&conn, "0/0").expect("created Topic").text.as_ref(),
            "# My Topic\n\nbody\n\n<!-- zt:reverse-links -->\n"
        );
    }

    #[test]
    fn direct_successor_creation_uses_current_pointer_and_moves_after_save() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n");
        let mut state = SessionState::at("0/0");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# Direct\n\nbody\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::new(),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "n", &mut interaction)
                .expect("create Direct successor"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert_eq!(
            crate::load_card(&conn, "0/1")
                .expect("created Direct successor")
                .text.as_ref(),
            "# Direct\n\nbody\n\n<!-- zt:reverse-links -->\n"
        );
    }

    #[test]
    fn side_successor_creation_uses_current_pointer_and_moves_after_save() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n");
        seed_successor(temp.path(), crate::ops::Successor::Direct, "0/0", "# Base\n");
        let mut state = SessionState::at("0/1");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# Side\n\nbody\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::new(),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "b", &mut interaction).expect("create Side successor"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/1|a".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert_eq!(
            crate::load_card(&conn, "0/1|a")
                .expect("created Side successor")
                .text.as_ref(),
            "# Side\n\nbody\n\n<!-- zt:reverse-links -->\n"
        );
    }

    #[test]
    fn literature_creation_uses_metadata_and_card_edit_stages_atomically() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let mut state = SessionState::root();
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([
                Some("@book{LitA, title={Work}}".to_string()),
                Some("# Work\n\nbody\n\n<!-- zt:reverse-links -->\n".to_string()),
            ]),
            choices: VecDeque::new(),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "l", &mut interaction)
                .expect("create Literature Card"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("LitA".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        let card = crate::load_card(&conn, "LitA").expect("created Literature Card");
        assert_eq!(card.citation_key.as_deref(), Some("LitA"));
        assert_eq!(card.text.as_ref(), "# Work\n\nbody\n\n<!-- zt:reverse-links -->\n");
    }

    #[test]
    fn literature_editors_release_the_lock_and_cancel_if_the_key_is_taken() {
        const WINNER_BIBTEX: &str = "@book{CaseKey, title={Concurrent Work}}";

        struct ConcurrentWriter<'a>(&'a Path);

        impl Interaction for ConcurrentWriter<'_> {
            fn edit(
                &mut self,
                _: &str,
                header: &str,
                save: &mut dyn FnMut(&str) -> Result<()>,
            ) -> Result<bool> {
                let draft = {
                    let _lock = crate::acquire_edit_lock(self.0, "concurrent Literature test")?;
                    let mut conn = crate::open_db(self.0)?;
                    if header == "metadata edit" {
                        crate::create_topic(&mut conn, crate::Workspace::Human, "# Concurrent Topic\n")?;
                        "@book{casekey, title={Draft Work}}"
                    } else {
                        assert_eq!(header, "edit mode");
                        crate::insert_literature_card(
                            &mut conn,
                            "CaseKey",
                            crate::Workspace::Human,
                            WINNER_BIBTEX,
                            "# Concurrent Work\n\nSaved by the other writer.\n",
                        )?;
                        "# Draft Work\n\nUnsaved draft.\n"
                    }
                };
                save(draft)?;
                Ok(true)
            }

            fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart> {
                panic!("creation has no part choice")
            }

            fn confirm(&mut self, _: &str, _: &[String]) -> Result<()> {
                panic!("creation requires no confirmation")
            }
        }

        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        let mut state = SessionState::root();
        let error = execute(root, &mut state, "l", &mut ConcurrentWriter(root))
            .expect_err("the body save must reject the concurrent key collision");
        assert_eq!(error.to_string(), "Literature Card `casekey` already exists");
        assert_eq!(state.pointer(), &Pointer::Root);
        let conn = crate::open_db(root).expect("open database");
        assert!(crate::load_card(&conn, "0/0").is_ok());
        assert!(crate::load_card(&conn, "casekey").is_err());
        let winner = crate::load_card(&conn, "CaseKey").expect("concurrent Card survives");
        assert_eq!(winner.bibtex.as_deref(), Some(WINNER_BIBTEX));
        assert!(winner.text.contains("Saved by the other writer."));
    }

    #[test]
    fn regular_card_edit_uses_current_pointer_and_preserves_it_after_save() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n\nold\n");
        let mut state = SessionState::at("0/0");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# Topic\n\nnew body\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::new(),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "e", &mut interaction).expect("edit Card"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/0".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert_eq!(
            crate::load_card(&conn, "0/0").expect("edited Card").text.as_ref(),
            "# Topic\n\nnew body\n\n<!-- zt:reverse-links -->\n"
        );
    }

    #[test]
    fn literature_text_edit_uses_numbered_choice_and_preserves_citation_pointer() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_literature(temp.path(), "@book{LitA, title={Work}}", "old\n");
        let mut state = SessionState::at("LitA");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# Work\n\nnew body\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::from([crate::EditPart::Text]),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "e", &mut interaction)
                .expect("edit Literature Card text"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("LitA".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert_eq!(
            crate::load_card(&conn, "LitA")
                .expect("edited Literature Card")
                .text.as_ref(),
            "# Work\n\nnew body\n\n<!-- zt:reverse-links -->\n"
        );
    }

    #[test]
    fn literature_metadata_edit_updates_title_without_moving_the_pointer() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_literature(temp.path(), "@book{LitA, title={Old Work}}", "body\n");
        let mut state = SessionState::at("LitA");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some("@book{LitA, title={New Work}}".to_string())]),
            choices: VecDeque::from([crate::EditPart::Metadata]),
            confirmations: VecDeque::new(),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "e", &mut interaction)
                .expect("edit Literature metadata"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("LitA".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        let card = crate::load_card(&conn, "LitA").expect("edited Literature Card");
        assert_eq!(
            card.bibtex.as_deref(),
            Some("@book{LitA, title={New Work}}")
        );
        assert!(card.text.starts_with("# New Work\n\nbody\n"));
    }

    #[test]
    fn delete_requires_confirmation_then_moves_the_pointer_to_the_parent() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        use crate::ops::Successor::{Direct, Side};
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n");
        seed_successor(temp.path(), Direct, "0/0", "# Base\n");
        seed_successor(temp.path(), Side, "0/1", "# Side\n");
        let mut state = SessionState::at("0/1|a");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::new(),
            choices: VecDeque::new(),
            confirmations: VecDeque::from(["cancel".to_string(), "delete".to_string()]),
        };

        let error = execute(temp.path(), &mut state, "del", &mut interaction)
            .expect_err("wrong confirmation must cancel delete");
        assert_eq!(error.to_string(), "confirmation did not match");
        assert_eq!(state.pointer(), &Pointer::Card("0/1|a".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        crate::load_card(&conn, "0/1|a").expect("canceled delete preserves Card");
        drop(conn);

        assert_eq!(
            execute(temp.path(), &mut state, "del", &mut interaction).expect("delete Card"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert!(crate::load_card(&conn, "0/1|a").is_err());
    }

    #[test]
    fn deleting_a_filing_card_returns_to_its_secondary_parent() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        seed_topic(root, crate::Workspace::Human, "# Host\n");
        seed_topic(root, crate::Workspace::Human, "# Source\n");
        let mounted = crate::connection::run(
            root,
            crate::Access::Owner,
            "add_coordinate",
            &serde_json::json!({
                "tree": "0", "parent_coord_id": "0/0", "target_at": "1/0", "edge": "direct",
            }),
        )
        .expect("mount a Secondary Coordinate at 0/1");
        let parent_id = mounted["coord_id"].as_str().expect("Secondary Coordinate ID");
        let mut conn = crate::open_db(root).expect("open database");
        crate::insert_card(
            &mut conn,
            "0/1|a",
            false,
            crate::Workspace::Human,
            crate::CardType::Idea,
            None,
            "# Reply\n",
        )
        .expect("file a Reply under the Secondary Coordinate");

        let mut state = SessionState::at("0/1|a");
        assert_eq!(
            execute(root, &mut state, "del", &mut recorder(&["delete"])).expect("delete Reply"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Station(parent_id.to_string()));
        assert!(crate::load_card(&conn, "0/1|a").is_err());
        assert!(crate::load_card(&conn, "1/0").is_ok());
        let station = crate::coord::resolve_coord(&conn, parent_id).expect("parent survives");
        assert_eq!(crate::coord::coordinate_path(&conn, &station).unwrap(), "0/1");
    }

    #[test]
    fn move_requires_confirmation_then_moves_the_pointer_and_subtree() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        use crate::ops::Successor::{Direct, Side};
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n");
        seed_successor(temp.path(), Direct, "0/0", "# Base\n");
        seed_successor(temp.path(), Side, "0/1", "# Side\n");
        seed_successor(temp.path(), Direct, "0/1|a", "# Child\n");
        seed_successor(temp.path(), Direct, "0/1", "# Target\n\nsee [[0/1|a]]\n");
        let mut state = SessionState::at("0/1|a");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::new(),
            choices: VecDeque::new(),
            confirmations: VecDeque::from(["cancel".to_string(), "move".to_string()]),
        };

        let error = execute(temp.path(), &mut state, "mv 0/2|a", &mut interaction)
            .expect_err("wrong confirmation must cancel move");
        assert_eq!(error.to_string(), "confirmation did not match");
        assert_eq!(state.pointer(), &Pointer::Card("0/1|a".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        crate::load_card(&conn, "0/1|a").expect("canceled move preserves source");
        assert!(crate::load_card(&conn, "0/2|a").is_err());
        drop(conn);

        assert_eq!(
            execute(temp.path(), &mut state, "mv 0/2|a", &mut interaction).expect("move subtree"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/2|a".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert!(crate::load_card(&conn, "0/1|a").is_err());
        crate::load_card(&conn, "0/2|a").expect("moved root");
        crate::load_card(&conn, "0/2|a|1").expect("moved successor");
        assert!(
            crate::load_card(&conn, "0/2")
                .expect("link source")
                .text
                .contains("[[0/2|a]]")
        );
    }

    #[test]
    fn ins_and_mv_before_put_a_card_between_two_cards() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        use crate::ops::Successor::Direct;
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n");
        seed_successor(temp.path(), Direct, "0/0", "# One\n");
        seed_successor(temp.path(), Direct, "0/1", "# Two\n\nafter [[0/1]]\n");
        seed_successor(temp.path(), Direct, "0/2", "# Three\n");
        let title = |at: &str| {
            let conn = crate::open_db(temp.path()).expect("open database");
            crate::parse_card_text(&crate::load_card(&conn, at).expect("card").text)
                .expect("parse")
                .title
        };
        let mut state = SessionState::at("0/2");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some(
                "# Step\n\nfrom [[0/2]]\n\n<!-- zt:reverse-links -->\n".to_string(),
            )]),
            choices: VecDeque::new(),
            confirmations: VecDeque::from(["insert".to_string(), "move".to_string()]),
        };
        assert_eq!(
            execute(temp.path(), &mut state, "ins", &mut interaction).expect("insert"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/2".to_string()));
        assert_eq!(
            [title("0/1"), title("0/2"), title("0/3"), title("0/4")],
            ["One", "Step", "Two", "Three"]
        );
        let conn = crate::open_db(temp.path()).expect("open database");
        assert!(
            crate::load_card(&conn, "0/2")
                .unwrap()
                .text
                .contains("from [[0/3]]")
        );
        drop(conn);

        // Move the last Card alone before the first: the others move down.
        let mut state = SessionState::at("0/4");
        assert_eq!(
            execute(
                temp.path(),
                &mut state,
                "mv alone before 0/1",
                &mut interaction
            )
            .expect("move before"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
        assert_eq!(
            [title("0/1"), title("0/2"), title("0/3"), title("0/4")],
            ["Three", "One", "Step", "Two"]
        );
        assert_eq!(
            execute(temp.path(), &mut state, "mv before", &mut interaction)
                .expect_err("usage")
                .to_string(),
            "usage: mv [alone] <new-location> | mv [alone] before <location>"
        );
    }

    #[test]
    fn literature_citation_rename_uses_the_same_confirmation_boundary() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        seed_literature(temp.path(), "@book{LitA, title={Old Work}}", "body\n");
        seed_topic(temp.path(), crate::Workspace::Human, "# Topic\n\nsee [[LitA]]\n");
        let mut state = SessionState::at("LitA");
        let mut interaction = ScriptedInteraction {
            edits: VecDeque::from([Some("@book{LitB, title={New Work}}".to_string())]),
            choices: VecDeque::from([crate::EditPart::Metadata]),
            confirmations: VecDeque::from(["move".to_string()]),
        };

        assert_eq!(
            execute(temp.path(), &mut state, "e", &mut interaction).expect("rename Citation key"),
            Execution::Continue(CommandResult::Changed)
        );
        assert_eq!(state.pointer(), &Pointer::Card("LitB".to_string()));
        let conn = crate::open_db(temp.path()).expect("open database");
        assert!(crate::load_card(&conn, "LitA").is_err());
        crate::load_card(&conn, "LitB").expect("renamed Literature Card");
        assert!(
            crate::load_card(&conn, "0/0")
                .expect("link source")
                .text
                .contains("[[LitB]]")
        );
    }
    /// Answers each confirmation from a script and keeps the plan lines it was shown (S8, #236).
    struct Recorder {
        answers: VecDeque<String>,
        shown: Vec<Vec<String>>,
    }

    impl Interaction for Recorder {
        fn edit(&mut self, _: &str, _: &str, _: &mut dyn FnMut(&str) -> Result<()>) -> Result<bool> {
            panic!("a tree command opens no editor")
        }
        fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart> {
            panic!("a tree command chooses no part")
        }
        fn confirm(&mut self, expected: &str, lines: &[String]) -> Result<()> {
            self.shown.push(lines.to_vec());
            if self.answers.pop_front().as_deref() == Some(expected) {
                Ok(())
            } else {
                bail!("confirmation did not match")
            }
        }
    }

    fn recorder(answers: &[&str]) -> Recorder {
        Recorder {
            answers: answers.iter().map(|a| a.to_string()).collect(),
            shown: Vec::new(),
        }
    }

    #[test]
    fn coordinates_can_be_opened_in_all_tree_roles_and_listed_with_same_tree_repeats() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        insert_literature_tree(root);
        crate::connection::run(
            root,
            crate::Access::Owner,
            "create_connection_tree",
            &serde_json::json!({"title": "Map"}),
        )
        .expect("create Connection tree");

        let mut state = SessionState::root();
        for (parent, add, path) in [
            ("0/1", "add-coord LitA/1 side Topic gloss", "0/1|a"),
            ("LitA/1", "add-coord LitA/1 side Book gloss", "LitA/1|b"),
            ("~1", "add-coord LitA/1 Map gloss", "~1/1"),
        ] {
            execute_without_interaction(root, &mut state, &format!("go {parent}")).expect("go to parent");
            execute_without_interaction(root, &mut state, add).expect("add Coordinate");
            let added = state.pointer().clone();
            assert!(matches!(&added, Pointer::Station(_)));
            execute_without_interaction(root, &mut state, "root").expect("return to ROOT");
            execute_without_interaction(root, &mut state, &format!("go {path}")).expect("open by Coordinate path");
            assert_eq!(state.pointer(), &added);
        }
        let at_station = execute_without_interaction(root, &mut state, "places").expect("station places");
        execute_without_interaction(root, &mut state, "home").expect("open filing Card");
        assert_eq!(
            execute_without_interaction(root, &mut state, "places").expect("Card places"),
            at_station
        );
        let Execution::Continue(CommandResult::List(listing)) = at_station else {
            panic!("places must return a listing");
        };
        assert_eq!(
            listing.cards.iter().map(|row| row.address.as_str()).collect::<Vec<_>>(),
            ["0/1|a", "LitA/1", "LitA/1|b", "~1/1"]
        );
        assert!(listing.cards[1].title.ends_with("[filing]"));
        assert!(listing.cards[2].title.ends_with("[secondary]"));
    }

    #[test]
    fn detached_history_and_bookmarks_recover_at_the_new_filing_address() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        seed_topic(root, crate::Workspace::Human, "# Source\n");
        seed_successor(root, crate::ops::Successor::Direct, "0/0", "# Card\n");
        seed_topic(root, crate::Workspace::Human, "# Destination\n");

        let mut observer = SessionState::root();
        execute_without_interaction(root, &mut observer, "go 0/1").expect("visit original Filing Coordinate");
        execute_without_interaction(root, &mut observer, "root").expect("leave original Filing Coordinate");
        let mut detached_observer = observer.clone();

        let mut state = SessionState::at("1/0");
        execute_without_interaction(root, &mut state, "add-coord 0/1").expect("add destination Coordinate");
        execute(root, &mut state, "refile", &mut recorder(&["refile"])).expect("refile Card");
        execute_without_interaction(root, &mut state, "go 0/1").expect("open former Filing Coordinate");
        let Pointer::Station(detached) = state.pointer().clone() else {
            panic!("former Filing Coordinate must open as a station");
        };
        execute_without_interaction(root, &mut observer, "back").expect("restore original visit");
        assert_eq!(observer.pointer(), &Pointer::Station(detached.clone()));
        execute_without_interaction(root, &mut state, "home").expect("open new filing Card");

        let mut other_session = SessionState::root();
        let bookmark = format!("go place:{detached}");
        execute_without_interaction(root, &mut other_session, &bookmark).expect("open by bookmark");
        let mut still_at_station = other_session.clone();
        execute(root, &mut other_session, "detach-coord detach", &mut recorder(&["detach"]))
            .expect("detach old Coordinate");

        let recovered = dispatch(root, &mut still_at_station, "e", &mut NoopInteraction, &mut None)
            .expect("recover a retired station before dispatch");
        assert!(matches!(recovered, Execution::Continue(CommandResult::NavigationNotice(notice))
            if notice.contains("placement removed") && notice.contains("command canceled")));
        assert_eq!(still_at_station.pointer(), &Pointer::Card("1/1".to_string()));

        let restored = execute_without_interaction(root, &mut detached_observer, "back")
            .expect("restore a detached filing visit");
        assert!(
            matches!(restored, Execution::Continue(CommandResult::NavigationNotice(notice)) if notice.contains("placement removed"))
        );
        assert_eq!(detached_observer.pointer(), &Pointer::Card("1/1".to_string()));

        for command in ["back", bookmark.as_str()] {
            let result = execute_without_interaction(root, &mut state, command).expect("recover detached Coordinate");
            let Execution::Continue(CommandResult::NavigationNotice(notice)) = result else {
                panic!("expected a recovery notice");
            };
            assert!(notice.contains("placement removed") && notice.contains("`1/1`"), "{notice}");
            assert_eq!(state.pointer(), &Pointer::Card("1/1".to_string()));
        }
    }

    /// Topic `0/0` with 一 `0/1` .. 四 `0/4`; 一 has the Side successors 甲, 乙, 丙; 二 has 二甲.
    fn outline_archive() -> tempfile::TempDir {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let root = temp.path();
        let owner = crate::Access::Owner;
        crate::ops::create_topic(root, owner, crate::Workspace::Human, "# 书\n").unwrap();
        let make = |kind, at: &str, title: &str| {
            crate::ops::create_successor(root, owner, kind, at, crate::CardType::Idea, None, &format!("# {title}\n\n{title}。\n"))
                .unwrap();
        };
        use crate::ops::Successor::{Direct, Side};
        make(Direct, "0/0", "一");
        make(Direct, "0/1", "二");
        make(Direct, "0/2", "三");
        make(Direct, "0/3", "四");
        make(Side, "0/1", "甲");
        make(Side, "0/1", "乙");
        make(Side, "0/1", "丙");
        make(Side, "0/2", "二甲");
        temp
    }

    fn title_of(root: &Path, at: &str) -> String {
        let conn = crate::open_db(root).expect("open");
        crate::parse_card_text(&crate::load_card(&conn, at).expect("card").text).expect("parse").title
    }

    #[test]
    fn back_and_fwd_follow_cards_after_another_session_swaps_their_addresses() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::root();
        execute_without_interaction(root, &mut state, "go 0/1").expect("visit first Card");
        execute_without_interaction(root, &mut state, "go 0/2").expect("visit second Card");

        let mut other = SessionState::at("0/0");
        execute(
            root,
            &mut other,
            "ord direct 0/2..0/2 0/1..0/1 0/3..0/4",
            &mut recorder(&["move"]),
        )
        .expect("swap first and second Cards");
        assert_eq!(title_of(root, "0/1"), "二");
        assert_eq!(title_of(root, "0/2"), "一");

        execute_without_interaction(root, &mut state, "back").expect("restore first Card");
        assert_eq!(state.pointer(), &Pointer::Card("0/2".to_string()));
        execute_without_interaction(root, &mut state, "fwd").expect("restore second Card");
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
    }

    #[test]
    fn dispatch_cancels_edit_after_a_visit_moves_even_if_the_old_address_is_occupied() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::root();
        execute_without_interaction(root, &mut state, "go 0/1").expect("visit first Card");
        let mut other = SessionState::at("0/0");
        execute(
            root,
            &mut other,
            "ord direct 0/2..0/2 0/1..0/1 0/3..0/4",
            &mut recorder(&["move"]),
        )
        .expect("swap first and second Cards");

        // The TUI may already have recovered on a redraw while the command was being typed.
        for recover_during_redraw in [false, true] {
            let mut state = state.clone();
            let mut recovery = if recover_during_redraw {
                recover_missing_pointer(root, &mut state).expect("recover on redraw")
            } else {
                None
            };
            let result = dispatch(root, &mut state, "e", &mut NoopInteraction, &mut recovery)
                .expect("recover instead of opening the editor");
            assert!(matches!(result, Execution::Continue(CommandResult::NavigationNotice(notice))
                if notice.contains("moved from `0/1` to `0/2`") && notice.contains("command canceled")));
            assert_eq!(state.pointer(), &Pointer::Card("0/2".to_string()));
            assert_eq!(recovery, None);
        }
    }

    #[test]
    fn tree_and_level_writes_recheck_a_visit_after_the_dispatch_read() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::root();
        execute_without_interaction(root, &mut state, "go 0/1").expect("visit first Card");
        assert_eq!(recover_missing_pointer(root, &mut state).unwrap(), None);

        let mut mover = SessionState::at("0/0");
        execute(
            root,
            &mut mover,
            "ord direct 0/2..0/2 0/1..0/1 0/3..0/4",
            &mut recorder(&["move"]),
        )
        .expect("reuse the address before the pending write starts");
        let conn = crate::open_db(root).unwrap();
        let revision = crate::link_index::revision(&conn).unwrap();
        for command in ["out", "lv none"] {
            let mut pending = state.clone();
            let result = execute_without_interaction(root, &mut pending, command)
                .expect("transaction cancels stale command");
            assert!(matches!(result, Execution::Continue(CommandResult::NavigationNotice(notice))
                if notice.contains("moved from `0/1` to `0/2`") && notice.contains("command canceled")));
            assert_eq!(pending.pointer(), &Pointer::Card("0/2".to_string()));
        }
        assert_eq!(crate::link_index::revision(&conn).unwrap(), revision);
        assert_eq!(title_of(root, "0/1"), "二");
    }

    #[test]
    fn connection_card_edit_refuses_a_new_home_with_the_same_handle_and_filing_id() {
        use serde_json::json;

        struct MoveHome<'a> {
            root: &'a Path,
            coord_id: &'a str,
        }
        impl Interaction for MoveHome<'_> {
            fn edit(&mut self, _: &str, _: &str, save: &mut dyn FnMut(&str) -> Result<()>) -> Result<bool> {
                let mut args = json!({
                    "coord_id": self.coord_id,
                    "destination": {"tree": "~2", "parent_coord_id": "~2/0", "edge": "direct"},
                });
                let move_card = |args: &serde_json::Value| {
                    crate::connection::run(self.root, crate::Access::Owner, "move_coordinate", args)
                };
                let plan = move_card(&args)?;
                for field in ["confirm", "expected_revision", "plan_hash"] {
                    args[field] = plan[field].clone();
                }
                assert_eq!(move_card(&args)?["applied"], true);
                save("# Stale draft\n\nOld body.\n")?;
                Ok(true)
            }
            fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart> {
                panic!("a native Connection Card has no part choice")
            }
            fn confirm(&mut self, _: &str, _: &[String]) -> Result<()> {
                panic!("editing text requires no confirmation")
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        crate::initialize_database(root).unwrap();
        let run = |tool: &str, args: &serde_json::Value| {
            crate::connection::run(root, crate::Access::Owner, tool, args)
        };
        run("create_connection_tree", &json!({"title": "First map"})).unwrap();
        run("create_connection_tree", &json!({"title": "Second map"})).unwrap();
        let created = run("create_connection_card", &json!({
            "tree": "~1", "parent_coord_id": "~1/0", "edge": "direct", "title": "Original",
        })).unwrap();
        let at = created["address"].as_str().unwrap();
        let coord_id = created["coord_id"].as_str().unwrap();
        let conn = crate::open_db(root).unwrap();
        let before = crate::CardHome::capture(&conn, &crate::load_card(&conn, at).unwrap()).unwrap();
        let mut state = SessionState::root();
        execute_without_interaction(root, &mut state, &format!("go {at}")).unwrap();
        let error = execute(root, &mut state, "e", &mut MoveHome { root, coord_id })
            .expect_err("the Home move makes this edit stale");
        assert!(error.to_string().contains("changed while the editor was open"), "{error:#}");
        let after = crate::CardHome::capture(&conn, &crate::load_card(&conn, at).unwrap()).unwrap();
        assert_eq!(before.address, after.address);
        assert_eq!(before.card_id, after.card_id);
        assert_eq!(before.filing_coord_id, after.filing_coord_id);
        assert_ne!(before.home_tree_id, after.home_tree_id);
        assert_eq!(title_of(root, at), "Original");
    }

    #[test]
    fn edit_releases_the_lock_and_refuses_to_overwrite_a_concurrent_edit() {
        struct ConcurrentEdit<'a>(&'a Path);

        impl Interaction for ConcurrentEdit<'_> {
            fn edit(&mut self, _: &str, _: &str, save: &mut dyn FnMut(&str) -> Result<()>) -> Result<bool> {
                // A second writer must be able to acquire the lock before the editor returns.
                let lock = crate::acquire_edit_lock(self.0, "concurrent test write")?;
                let mut conn = crate::open_db(self.0)?;
                let tx = conn.transaction()?;
                let card = crate::load_card(&tx, "0/1")?;
                crate::save_editor_text_tx(&tx, self.0, &card, "# Concurrent\n\nNew text.\n", crate::ops::TypeChange::default())?;
                tx.commit()?;
                drop(lock);
                save("# Stale draft\n\nOld text.\n")?;
                Ok(true)
            }

            fn choose_literature_edit_part(&mut self) -> Result<crate::EditPart> {
                panic!("a Regular Card has no part choice")
            }

            fn confirm(&mut self, _: &str, _: &[String]) -> Result<()> {
                panic!("text editing requires no confirmation")
            }
        }

        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::at("0/1");
        let error = execute(root, &mut state, "e", &mut ConcurrentEdit(root))
            .expect_err("a stale draft must be refused");
        assert!(error.to_string().contains("changed while the editor was open"), "{error:#}");
        assert_eq!(title_of(root, "0/1"), "Concurrent");
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
    }

    /// S8 (#236): `mv ..<through> after <location>` moves a span from the current Card; the plan is
    /// shown first, a wrong word changes nothing, and the Pointer follows the moved Card.
    #[test]
    fn mv_moves_a_span_after_its_confirmation_and_the_pointer_follows() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::at("0/2");
        let mut interaction = recorder(&["nope", "move"]);
        execute(root, &mut state, "mv ..0/3 after 0/4", &mut interaction).expect_err("a wrong word cancels");
        assert_eq!(title_of(root, "0/2"), "二", "nothing moved");
        execute(root, &mut state, "mv ..0/3 after 0/4", &mut interaction).expect("span move");
        assert_eq!(interaction.shown[1][0], "move verification:");
        assert!(interaction.shown[1].contains(&"0/2 -> 0/3".to_string()), "{:?}", interaction.shown[1]);
        assert_eq!(title_of(root, "0/2"), "四");
        assert_eq!(title_of(root, "0/3"), "二");
        assert_eq!(title_of(root, "0/3|a"), "二甲");
        assert_eq!(title_of(root, "0/4"), "三");
        assert_eq!(state.pointer(), &Pointer::Card("0/3".to_string()));
    }

    /// S8 (#236): `del <from>..<through> into <location>` deletes a span and the chain moves up.
    #[test]
    fn del_deletes_a_span_and_the_chain_moves_up() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::at("0/1");
        let mut interaction = recorder(&["delete"]);
        execute(root, &mut state, "del 0/2..0/3 into 0/1", &mut interaction).expect("span delete");
        assert!(interaction.shown[0].contains(&"delete 0/2|a".to_string()), "{:?}", interaction.shown[0]);
        assert_eq!(title_of(root, "0/2"), "四");
        assert_eq!(state.pointer(), &Pointer::Card("0/2".to_string()));
    }

    /// S8 (#236): `in` then `out` on the same Card restores its place.
    #[test]
    fn in_then_out_restores_the_card() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::at("0/3");
        let mut interaction = recorder(&["move", "move"]);
        execute(root, &mut state, "in", &mut interaction).expect("indent");
        assert_eq!(state.pointer(), &Pointer::Card("0/2|b".to_string()));
        assert_eq!(title_of(root, "0/2|b"), "三");
        execute(root, &mut state, "out", &mut interaction).expect("outdent");
        assert_eq!(state.pointer(), &Pointer::Card("0/3".to_string()));
        assert_eq!(title_of(root, "0/3"), "三");
        assert_eq!(title_of(root, "0/4"), "四");
    }

    /// S8 (#236): `ord side` reorders the current Card's Side successors; `ord direct` its chain.
    #[test]
    fn ord_reorders_side_successors_and_chain_spans() {
        let temp = outline_archive();
        let root = temp.path();
        let mut state = SessionState::at("0/1");
        let mut interaction = recorder(&["move", "move"]);
        execute(root, &mut state, "ord side 0/1|c 0/1|a 0/1|b", &mut interaction).expect("reorder side");
        assert_eq!(["0/1|a", "0/1|b", "0/1|c"].map(|at| title_of(root, at)), ["丙", "甲", "乙"]);
        assert_eq!(state.pointer(), &Pointer::Card("0/1".to_string()));
        state = SessionState::at("0/0");
        execute(root, &mut state, "ord direct 0/3..0/4 0/1..0/2", &mut interaction).expect("reorder chain");
        assert_eq!(["0/1", "0/2", "0/3", "0/4"].map(|at| title_of(root, at)), ["三", "四", "一", "二"]);
        assert_eq!(title_of(root, "0/3|a"), "丙", "一 kept its Side successors");
    }
}
