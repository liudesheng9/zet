use anyhow::{Context, Result, bail};
use rusqlite::Connection;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::*;

mod command;
mod station;

use command::{CommandResult, Execution, Interaction, Pointer, SessionState};

pub(crate) fn run_session(
    root: PathBuf,
    verify_ready: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let _session = admit_registration(&root, verify_ready)?;
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        return cmd_tui_session(root);
    }
    cmd_line_session(root)
}

struct LineInteraction<'a, R> {
    input: &'a mut R,
}

impl<R: BufRead> Interaction for LineInteraction<'_, R> {
    fn edit(
        &mut self,
        initial_text: &str,
        header: &str,
        save: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<bool> {
        session_edit_until_saved_with_header(self.input, initial_text, header, save)
    }

    fn choose_literature_edit_part(&mut self) -> Result<EditPart> {
        line_select_literature_edit_part(self.input)
    }

    fn confirm(&mut self, expected: &str, lines: &[String]) -> Result<()> {
        for line in lines {
            println!("{line}");
        }
        read_confirmation(self.input, expected)
    }
}

struct TuiInteraction<'a> {
    clipboard: &'a mut dyn ClipboardAccess,
    /// Accepted-write warnings collected for the status row (S15-AC05): the TUI must not print
    /// them into the alternate screen, where the next frame would immediately erase them.
    warnings: Vec<String>,
}

impl Interaction for TuiInteraction<'_> {
    fn edit(
        &mut self,
        initial_text: &str,
        header: &str,
        save: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<bool> {
        tui_edit_until_saved_with_header(initial_text, header, self.clipboard, save)
    }

    fn choose_literature_edit_part(&mut self) -> Result<EditPart> {
        tui_select_literature_edit_part(self.clipboard)
    }

    fn confirm(&mut self, expected: &str, lines: &[String]) -> Result<()> {
        tui_read_confirmation(expected, lines, self.clipboard)
    }

    fn check(&mut self, accepted: &crate::gate::Accepted) {
        self.warnings.extend(
            accepted
                .lines()
                .into_iter()
                .map(|line| format!("check: {line}")),
        );
    }
}

fn run_session_editor_with_header<R: BufRead>(
    input: &mut R,
    initial_text: &str,
    header: &str,
) -> Result<EditOutcome> {
    println!("{header}");
    println!("{initial_text}");
    let mut bytes = Vec::new();
    loop {
        let mut byte = [0_u8; 1];
        let read = input.read(&mut byte)?;
        if read == 0 {
            return Ok(EditOutcome::Canceled);
        }
        match byte[0] {
            0x13 => {
                let text = String::from_utf8(bytes).context("edited text is not valid UTF-8")?;
                return Ok(EditOutcome::Saved(text));
            }
            0x1b => return Ok(EditOutcome::Canceled),
            value => bytes.push(value),
        }
    }
}

fn session_edit_until_saved_with_header<R, F>(
    input: &mut R,
    initial_text: &str,
    header: &str,
    mut save: F,
) -> Result<bool>
where
    R: BufRead,
    F: FnMut(&str) -> Result<()>,
{
    let mut current = initial_text.to_string();
    loop {
        match run_session_editor_with_header(input, &current, header)? {
            EditOutcome::Canceled => return Ok(false),
            EditOutcome::Saved(text) => match save(&text) {
                Ok(()) => return Ok(true),
                Err(err) => {
                    println!("{err:#}");
                    current = text;
                }
            },
        }
    }
}

fn cmd_line_session(root: PathBuf) -> Result<()> {
    let mut state = SessionState::root();
    print_view(&root, &state)?;
    let stdin = io::stdin();
    let mut input = stdin.lock();
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            break;
        }
        if !is_service_up(&root) {
            println!("service disconnected");
            break;
        }
        let line = line.trim_end_matches(['\r', '\n']).to_string();
        let mut recovery = None;
        let execution = {
            let mut interaction = LineInteraction { input: &mut input };
            command::dispatch(&root, &mut state, &line, &mut interaction, &mut recovery)
        };
        if let Some(notice) = &recovery {
            println!("{notice}");
        }
        match execution {
            Ok(Execution::Exit) => break,
            Ok(Execution::Continue(result)) => {
                present_line_result(result)?;
                if let Some(notice) = command::recover_missing_pointer(&root, &mut state)? {
                    println!("{notice}");
                }
                print_view(&root, &state)?;
            }
            Err(err) => {
                println!("{err:#}");
                if let Some(notice) = command::recover_missing_pointer(&root, &mut state)? {
                    println!("{notice}");
                    print_view(&root, &state)?;
                } else if recovery.is_some() {
                    print_view(&root, &state)?;
                }
            }
        }
    }
    Ok(())
}

fn present_line_result(result: CommandResult) -> Result<()> {
    for line in line_result_lines(result) {
        println!("{line}");
    }
    Ok(())
}

fn line_result_lines(result: CommandResult) -> Vec<String> {
    match result {
        CommandResult::Noop | CommandResult::Navigated | CommandResult::Changed => Vec::new(),
        CommandResult::NavigationNotice(notice) => vec![notice],
        CommandResult::Stats(stats) => vec![
            format!("total: {}", stats.total),
            format!("topics: {}", stats.topics),
            format!("regular: {}", stats.regular),
            format!("literature: {}", stats.literature),
        ],
        CommandResult::Status(status) => vec![
            "state: up".to_string(),
            format!("pid: {}", status.pid),
            format!("archive_root: {}", status.archive_root),
            format!("sqlite: {}", status.sqlite),
            format!("cards: {}", status.cards),
            status.locks,
            format!("sessions: {}", status.sessions),
        ],
        CommandResult::List(_)
        | CommandResult::BrokenLinks(_)
        | CommandResult::Help(_)
        | CommandResult::Workspaces(_) => result_panel(&result)
            .unwrap_or_default()
            .iter()
            .map(ViewLine::text)
            .collect(),
    }
}

/// One rendered line of a card view or result panel. The line Session prints
/// `text()`; the TUI styles each kind and makes addresses and Links clickable.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ViewLine {
    Plain(String),
    Heading(String),
    Hint(String),
    /// Text whose `[[target]]` macros render as valid or Broken links.
    Linked(String),
    /// A clickable address followed by plain text.
    Entry {
        address: String,
        rest: String,
        bookmark: Option<String>,
    },
}

impl ViewLine {
    fn text(&self) -> String {
        match self {
            Self::Plain(text) | Self::Heading(text) | Self::Hint(text) | Self::Linked(text) => {
                text.clone()
            }
            Self::Entry { address, rest, .. } => format!("{address}{rest}"),
        }
    }

    fn entry(address: &str, title: &str) -> Self {
        Self::Entry {
            address: address.to_string(),
            rest: format!(" {title}"),
            bookmark: None,
        }
    }
}

fn clip_to_cells(text: &str, max_cells: usize) -> String {
    let mut used = 0;
    let mut clipped = String::new();
    for ch in text.chars() {
        let width = char_display_width(ch);
        if used + width > max_cells {
            break;
        }
        used += width;
        clipped.push(ch);
    }
    clipped
}

/// Results that list several items open as a panel; other results are messages.
fn result_panel(result: &CommandResult) -> Option<Vec<ViewLine>> {
    match result {
        CommandResult::List(listing) => {
            let mut lines = vec![ViewLine::Heading(listing.heading.clone())];
            if listing.cards.is_empty() {
                lines.push(ViewLine::Hint("(no cards)".to_string()));
            }
            lines.extend(
                listing
                    .cards
                    .iter()
                    .map(|card| ViewLine::Entry {
                        address: card.address.clone(),
                        rest: format!(" {}", card.title),
                        bookmark: card.bookmark.clone(),
                    }),
            );
            Some(lines)
        }
        CommandResult::BrokenLinks(broken_links) if broken_links.is_empty() => {
            Some(vec![ViewLine::Plain("no broken links".to_string())])
        }
        CommandResult::BrokenLinks(broken_links) => {
            let mut lines = vec![ViewLine::Heading(format!(
                "broken links: {}",
                broken_links.len()
            ))];
            lines.extend(broken_links.iter().map(|broken| ViewLine::Entry {
                address: broken.source_address.clone(),
                bookmark: None,
                rest: format!(
                    " {} -> {}: {}",
                    broken.source_title,
                    broken.detail(),
                    broken.source_line
                ),
            }));
            Some(lines)
        }
        CommandResult::Workspaces(workspaces) => {
            let mut lines = vec![ViewLine::Heading("workspaces:".to_string())];
            lines.extend(workspaces.iter().map(|summary| {
                ViewLine::Plain(format!(
                    "{} {} ({}): {} topic trees, {} literature trees, {} cards",
                    if summary.current { "*" } else { " " },
                    summary.workspace.id(),
                    summary.workspace.label(),
                    summary.counts.topic_trees,
                    summary.counts.literature_trees,
                    summary.counts.cards,
                ))
            }));
            lines.push(ViewLine::Hint(
                "switch with ws human or ws agent".to_string(),
            ));
            Some(lines)
        }
        CommandResult::Help(help) => {
            let mut lines = help.lines().into_iter();
            let mut panel = Vec::new();
            if let Some(summary) = lines.next() {
                panel.push(ViewLine::Heading(summary));
            }
            panel.extend(lines.map(ViewLine::Plain));
            Some(panel)
        }
        _ => None,
    }
}

/// A Card's stored Markdown, shown verbatim rather than rendered. Links in
/// prose stay clickable; fenced code lines are plain text.
fn markdown_view_lines(text: &str) -> Vec<ViewLine> {
    let fenced = crate::link::fenced_code_ranges(text);
    let mut start = 0;
    text.split_inclusive('\n')
        .map(|raw| {
            let line_start = start;
            start += raw.len();
            let line = raw.trim_end_matches(['\n', '\r']).to_string();
            if fenced.iter().any(|range| range.contains(&line_start)) {
                ViewLine::Plain(line)
            } else {
                ViewLine::Linked(line)
            }
        })
        .collect()
}

/// The marks the Card view's title row appends (R231, S08-AC01): ` [locked]` for a Card of an active
/// Locked tree, ` [pinned]` for a Card one or more active Locked trees link from outside, and both
/// when both hold. Columns name the held Card, so ordinary navigation clears them; no terminal
/// command can take or release a Lock (R034, R044). An archive whose Lock record cannot be read
/// shows no mark rather than a made-up one.
fn card_marks(conn: &Connection, row_id: i64) -> Result<String> {
    let lock = crate::tree_lock::LockView::read(conn, Some(&[row_id]))?;
    let mut marks = String::new();
    if lock.is_locked(row_id) {
        marks.push_str(" [locked]");
    }
    if !lock.pinned_by(row_id).is_empty() {
        marks.push_str(" [pinned]");
    }
    Ok(marks)
}

/// The card view shared by the line Session and the TUI. ROOT shows the two
/// Zones of the current Workspace: its Topics and its Literature Cards.
fn view_lines(conn: &Connection, pointer: &Pointer, workspace: Workspace) -> Result<Vec<ViewLine>> {
    let mut lines = Vec::new();
    match pointer {
        Pointer::Station(id) => {
            let (mut header, home) = station::header_lines(conn, id)?;
            if let Some(home) = home {
                header.extend(card_view_lines(conn, &home, false)?);
            }
            return Ok(header);
        }
        Pointer::Root => {
            lines.push(ViewLine::Plain("ROOT".to_string()));
            let other = Workspace::ALL
                .into_iter()
                .find(|other| *other != workspace)
                .unwrap_or(workspace);
            lines.push(ViewLine::Hint(format!(
                "workspace: {} (switch with ws {})",
                workspace.id(),
                other.id()
            )));
            let cards = load_cards(conn)?;
            for (heading, is_literature, empty_hint) in [
                ("topics:", false, "  (none yet; create one with t <title>)"),
                ("literature:", true, "  (none yet; create one with l)"),
            ] {
                lines.push(ViewLine::Heading(heading.to_string()));
                let mut any = false;
                for card in cards.iter().filter(|card| {
                    card.workspace == workspace
                        && if is_literature {
                            card.is_lit
                        } else {
                            card.is_topic
                        }
                }) {
                    let parsed = parse_card_text(&card.text)?;
                    lines.push(ViewLine::entry(&card.address, &parsed.title));
                    any = true;
                }
                if !any {
                    lines.push(ViewLine::Hint(empty_hint.to_string()));
                }
            }
            // The Connection trees (`~n`) of this Workspace, once there is one.
            let connection_roots = cards
                .iter()
                .filter(|card| card.workspace == workspace && crate::coord::Handle::parse(&card.address).is_some_and(|h| h.local.is_none()))
                .collect::<Vec<_>>();
            if !connection_roots.is_empty() {
                lines.push(ViewLine::Heading("connection trees:".to_string()));
                for card in connection_roots {
                    let parsed = parse_card_text(&card.text)?;
                    lines.push(ViewLine::entry(&card.address, &parsed.title));
                }
            }
        }
        Pointer::Card(target) => return card_view_lines(conn, target, true),
    }
    Ok(lines)
}

fn card_view_lines(conn: &Connection, target: &str, show_neighbors: bool) -> Result<Vec<ViewLine>> {
    let mut lines = Vec::new();
    let card = load_card(conn, target)?;
    let marks = card_marks(conn, card.row_id)?;
    let style_names = crate::card_style::card_style_names(conn, card.row_id)?;
    let style = match style_names.as_slice() {
        [] => String::new(),
        [name] => format!(" [style: {name}]"),
        names => format!(" [styles: {}]", names.join(", ")),
    };
    if card.is_lit {
        let citation_key = card
            .citation_key
            .as_deref()
            .context("Literature Card is missing its Citation key")?;
        lines.push(ViewLine::Plain(format!(
            "citation key: {citation_key}{marks}{style}"
        )));
        lines.push(ViewLine::Plain("metadata:".to_string()));
        let bibtex = card
            .bibtex
            .as_deref()
            .context("Literature Card is missing its BibTeX metadata")?;
        lines.extend(bibtex.lines().map(|line| ViewLine::Plain(line.to_string())));
    } else {
        // A non-Idea Card names its type, and a Model part its facet
        // and emphasis, after its Location.
        let card_type = match (card.card_type, &card.facet) {
            (crate::CardType::Idea, _) => String::new(),
            (other, Some(facet)) => match card.emphasis {
                Some(emphasis) => format!(" [{other} · {facet} · {emphasis}]"),
                None => format!(" [{other} · {facet}]"),
            },
            (other, None) => match (card.form, card.level) {
                (Some(form), Some(level)) => format!(" [{other} · {form} · {level}]"),
                (Some(form), None) => format!(" [{other} · {form}]"),
                (None, Some(level)) => format!(" [{other} · {level}]"),
                (None, None) => format!(" [{other}]"),
            },
        };
        lines.push(ViewLine::Plain(format!(
            "location: {}{card_type}{marks}{style}",
            card.address
        )));
    }
    lines.extend(markdown_view_lines(&card.text));
    if show_neighbors {
        if let Some(parent) = parent_location(&card.address)
            && target_exists(conn, &parent)?
        {
            lines.push(ViewLine::Linked(format!("parent: [[{parent}]]")));
        }
        if let Ok(direct) = direct_successor(&card.address)
            && location_exists(conn, &direct)?
        {
            lines.push(ViewLine::Linked(format!("direct: [[{direct}]]")));
        }
        if !is_tree_root(&card) {
            for side in side_successors(conn, &card.address)? {
                lines.push(ViewLine::Linked(format!("side: [[{side}]]")));
            }
        }
    }
    lines.push(ViewLine::Hint(format!("workspace: {}", card.workspace.id())));
    Ok(lines)
}

struct SessionGuard {
    root: PathBuf,
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        unregister_session(&self.root).ok();
    }
}

pub(crate) fn session_count(root: &Path) -> i64 {
    // Status can fall back to the recorded count without pruning uncertain PIDs.
    hold_registration(root)
        .and_then(|registration| registration.prune())
        .or_else(|_| read_session_pids(root))
        .map_or(0, |active| active.len() as i64)
}

fn read_session_pids(root: &Path) -> Result<Vec<u32>> {
    let path = sessions_path(root);
    let value = match fs::read_to_string(&path) {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("failed to read {}", path.display()));
        }
    };
    Ok(value
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .collect())
}

fn active_session_pids(root: &Path, alive: impl Fn(u32) -> io::Result<bool>) -> Result<Vec<u32>> {
    let mut active = Vec::new();
    for pid in read_session_pids(root)? {
        let running = alive(pid)
            .with_context(|| format!("could not determine whether Session PID {pid} is running"))?;
        if running {
            active.push(pid);
        }
    }
    Ok(active)
}

/// The Session-registration lock, held from the active-Session check through the commit that
/// depends on it (S12, #135 R270–R271). Session registration takes the same lock, so a Session that
/// starts while this guard is held waits before it records its pid. When a caller also needs
/// the lifecycle or edit lock, it takes that lock before the registration lock.
pub(crate) struct RegistrationGuard {
    root: PathBuf,
    _file: fs::File,
}

/// Take the Session-registration lock. Dropping the guard releases it.
pub(crate) fn hold_registration(root: &Path) -> Result<RegistrationGuard> {
    let path = sessions_lock_path(root);
    let file = open_service_lock(&path)?;
    file.lock()
        .with_context(|| format!("failed to lock {}", path.display()))?;
    Ok(RegistrationGuard {
        root: root.to_path_buf(),
        _file: file,
    })
}

/// Take the registration lock if it is immediately available.
pub(crate) fn try_hold_registration(root: &Path) -> Result<Option<RegistrationGuard>> {
    let path = sessions_lock_path(root);
    let file = open_service_lock(&path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(RegistrationGuard {
            root: root.to_path_buf(),
            _file: file,
        })),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(error)) => {
            Err(error).with_context(|| format!("failed to lock {}", path.display()))
        }
    }
}

impl RegistrationGuard {
    /// The pids of the Sessions still open, pruning dead pids from `zt.sessions` while the guard is
    /// held, so the check and the change it protects cannot interleave with a registration (R270).
    pub(crate) fn prune(&self) -> Result<Vec<u32>> {
        self.prune_with(probe_process)
    }

    fn prune_with(&self, alive: impl Fn(u32) -> io::Result<bool>) -> Result<Vec<u32>> {
        self.update(alive, |_| {})
    }

    fn update(
        &self,
        alive: impl Fn(u32) -> io::Result<bool>,
        change: impl FnOnce(&mut Vec<u32>),
    ) -> Result<Vec<u32>> {
        let mut active = active_session_pids(&self.root, alive)?;
        change(&mut active);
        write_session_pids(&self.root, &active)?;
        Ok(active)
    }
}

/// Reads `zt.sessions`, keeps the pids that are `alive`, applies `change`, and writes it back,
/// all under the `zt.sessions.lock` OS lock, so Sessions that start or end at the same moment
/// never drop each other's pid.
fn update_session_pids(
    root: &Path,
    alive: impl Fn(u32) -> io::Result<bool>,
    change: impl FnOnce(&mut Vec<u32>),
) -> Result<Vec<u32>> {
    hold_registration(root)?.update(alive, change)
}

fn admit_registration(
    root: &Path,
    verify_ready: impl FnOnce(&Path) -> Result<()>,
) -> Result<SessionGuard> {
    loop {
        let lifecycle = lock_lifecycle(root)?;
        if let Some(registration) = try_hold_registration(root)? {
            verify_ready(root)?;
            let pid = std::process::id();
            registration.update(probe_process, |active| {
                if !active.contains(&pid) {
                    active.push(pid);
                }
            })?;
            return Ok(SessionGuard {
                root: root.to_path_buf(),
            });
        }
        // Wait for the current holder without blocking service transitions. Retry in lock order.
        drop(lifecycle);
        drop(hold_registration(root)?);
    }
}

fn unregister_session(root: &Path) -> Result<()> {
    let pid = std::process::id();
    update_session_pids(root, probe_process, |active| {
        active.retain(|active_pid| *active_pid != pid);
    })
    .map(drop)
}

fn write_session_pids(root: &Path, pids: &[u32]) -> Result<()> {
    let body = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(sessions_path(root), body)?;
    Ok(())
}

/// A legacy daemon without a lifetime lock may still be live if probing fails.
pub(crate) fn process_exists(pid: u32) -> bool {
    probe_process(pid).unwrap_or(true)
}

#[cfg(windows)]
fn probe_process(pid: u32) -> io::Result<bool> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{
        ERROR_INVALID_PARAMETER, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            Ok(false)
        } else {
            Err(error)
        };
    }
    // OpenProcess returned a new handle. Keep it open until the zero-time wait finishes.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    match unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) } {
        WAIT_OBJECT_0 => Ok(false),
        WAIT_TIMEOUT => Ok(true),
        WAIT_FAILED => Err(io::Error::last_os_error()),
        result => Err(io::Error::other(format!(
            "unexpected process wait result {result}"
        ))),
    }
}

#[cfg(not(windows))]
fn probe_process(pid: u32) -> io::Result<bool> {
    if pid == 0 {
        return Ok(false);
    }
    let output = std::process::Command::new("sh")
        .args(["-c", &format!("kill -0 {pid}")])
        .env("LC_ALL", "C")
        .output()?;
    if output.status.success() {
        return Ok(true);
    }
    let stderr = std::str::from_utf8(&output.stderr)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if output.status.code() == Some(1) && stderr.trim_end().ends_with("No such process") {
        return Ok(false);
    }
    Err(io::Error::other(format!(
        "kill -0 exited with {}: {}",
        output.status,
        stderr.trim()
    )))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LinkSpan {
    row: u16,
    start: u16,
    end: u16,
    target: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ScreenPosition {
    row: u16,
    column: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScreenSelection {
    anchor: ScreenPosition,
    active: ScreenPosition,
}

impl ScreenSelection {
    fn ordered(self) -> (ScreenPosition, ScreenPosition) {
        if self.anchor <= self.active {
            (self.anchor, self.active)
        } else {
            (self.active, self.anchor)
        }
    }
}

struct MouseGesture {
    anchor: ScreenPosition,
    dragged: bool,
}

struct TuiFrame {
    links: Vec<LinkSpan>,
    screen: RenderedScreen,
    scroll: usize,
    visible_lines: usize,
    total_lines: usize,
    content_rows: usize,
}

impl TuiFrame {
    fn can_scroll_down(&self) -> bool {
        self.scroll + self.visible_lines < self.total_lines
    }

    /// One screen of content, keeping one line of overlap for context.
    fn page(&self) -> usize {
        self.content_rows.saturating_sub(1).max(1)
    }

    fn scrolled_down(&self) -> usize {
        self.scrolled_by(self.page() as isize)
    }

    fn scrolled_up(&self) -> usize {
        self.scrolled_by(-(self.page() as isize))
    }

    fn scrolled_by(&self, delta: isize) -> usize {
        if delta < 0 {
            self.scroll.saturating_sub(delta.unsigned_abs())
        } else if self.can_scroll_down() {
            // Stop once the last line reaches the bottom, so the final page is
            // full; wrapped lines may still need a further step to show it.
            let last_full_page = self.total_lines.saturating_sub(self.content_rows);
            (self.scroll + delta as usize)
                .min(last_full_page.max(self.scroll + 1))
                .min(self.total_lines.saturating_sub(1))
        } else {
            self.scroll
        }
    }
}

/// The restrained ink of one rendered run (S15, #157). It keeps the Session's conventions: a Link
/// is blue and underlined, a Broken one dark red, a heading bold and a hint dark grey. A Term use
/// is its authored word in dark cyan with the same one underline (`TERM_INK`), quiet enough not to
/// compete with the prose or with a reasoned Link.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Ink {
    Plain,
    Heading,
    Hint,
    Link,
    BrokenLink,
    Term,
    BrokenTerm,
    StatusError,
}

/// The restrained colour of a Term use in the terminal (S15, #157; design 15.3).
const TERM_INK: crossterm::style::Color = crossterm::style::Color::DarkCyan;

impl Ink {
    /// Whether this run carries the one underline every Link shows.
    fn is_underlined(self) -> bool {
        matches!(
            self,
            Ink::Link | Ink::BrokenLink | Ink::Term | Ink::BrokenTerm
        )
    }
}

/// One styled run of a rendered line: the text exactly as it reaches the screen plus, for a
/// followable Link, the address recorded in that run's `LinkSpan`.
#[derive(Clone, Debug, Eq, PartialEq)]
struct LineSegment {
    ink: Ink,
    text: String,
    target: Option<String>,
}

impl LineSegment {
    fn plain(text: &str) -> Self {
        Self::styled(Ink::Plain, text)
    }

    fn styled(ink: Ink, text: &str) -> Self {
        Self {
            ink,
            text: expand_display_tabs(text),
            target: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ScreenGlyph {
    ch: char,
    width: u16,
    ink: Ink,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RenderedRow {
    glyphs: Vec<ScreenGlyph>,
    hard_break_after: bool,
}

impl RenderedRow {
    #[cfg(test)]
    fn text(&self) -> String {
        self.glyphs.iter().map(|glyph| glyph.ch).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RenderedScreen {
    rows: Vec<RenderedRow>,
    /// Followable Link spans by absolute screen row, in reading order.
    links: Vec<LinkSpan>,
}

/// Lays out rendered lines at one terminal width (S15, #157). Drawing, display columns,
/// `LinkSpan`s and the copied text all come from this one wrap rule, so a hidden address can never
/// move them apart.
struct ScreenBuilder {
    width: u16,
    rows: Vec<RenderedRow>,
    links: Vec<LinkSpan>,
    used: u16,
}

impl ScreenBuilder {
    fn new(width: u16) -> Self {
        Self {
            width: width.max(1),
            rows: Vec::new(),
            links: Vec::new(),
            used: 0,
        }
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    /// Add one logical line, clipped to `max_rows` when it is taller than the room that is left.
    /// Returns false when no row is left at all.
    fn try_push_line(&mut self, segments: &[LineSegment], max_rows: usize) -> bool {
        if max_rows == 0 {
            return false;
        }
        let mut line = ScreenBuilder::new(self.width);
        line.push_line(segments);
        let mut rows = line.rows;
        let mut links = line.links;
        if rows.len() > max_rows {
            rows.truncate(max_rows);
            links.retain(|link| (link.row as usize) < rows.len());
        }
        rows.last_mut()
            .expect("a line occupies at least one row")
            .hard_break_after = true;
        let offset = self.rows.len() as u16;
        for link in links {
            self.links.push(LinkSpan {
                row: link.row.saturating_add(offset),
                ..link
            });
        }
        self.rows.extend(rows);
        true
    }

    /// Add one logical line of segments; it occupies at least one row.
    fn push_line(&mut self, segments: &[LineSegment]) {
        self.rows.push(RenderedRow::default());
        self.used = 0;
        for segment in segments {
            self.push_segment(segment);
        }
        self.rows
            .last_mut()
            .expect("a line occupies at least one row")
            .hard_break_after = true;
    }

    fn push_segment(&mut self, segment: &LineSegment) {
        let target = segment.target.as_deref();
        let mut span_start = None;
        for ch in segment.text.chars() {
            let width = char_display_width(ch) as u16;
            if self.used > 0 && self.used.saturating_add(width) > self.width {
                self.close_span(&mut span_start, target);
                self.rows.push(RenderedRow::default());
                self.used = 0;
            }
            if span_start.is_none() {
                span_start = target.map(|_| (self.rows.len() - 1, self.used));
            }
            self.rows
                .last_mut()
                .expect("a line starts with one row")
                .glyphs
                .push(ScreenGlyph {
                    ch,
                    width,
                    ink: segment.ink,
                });
            self.used = self.used.saturating_add(width);
        }
        self.close_span(&mut span_start, target);
    }

    fn close_span(&mut self, span_start: &mut Option<(usize, u16)>, target: Option<&str>) {
        let Some((row, start)) = span_start.take() else {
            return;
        };
        let Some(target) = target else {
            return;
        };
        if self.used > start {
            self.links.push(LinkSpan {
                row: row as u16,
                start,
                end: self.used,
                target: target.to_string(),
            });
        }
    }
}

impl RenderedScreen {
    fn from_segments(lines: &[Vec<LineSegment>], width: u16) -> Self {
        let mut builder = ScreenBuilder::new(width);
        for line in lines {
            builder.push_line(line);
        }
        Self {
            rows: builder.rows,
            links: builder.links,
        }
    }

    fn from_logical_lines(lines: &[String], width: u16) -> Self {
        let lines = lines
            .iter()
            .map(|line| vec![LineSegment::plain(line)])
            .collect::<Vec<_>>();
        Self::from_segments(&lines, width)
    }

    #[cfg(test)]
    fn row_texts(&self) -> Vec<String> {
        self.rows.iter().map(RenderedRow::text).collect()
    }

    fn selected_text(&self, selection: ScreenSelection) -> String {
        let (start, end) = selection.ordered();
        let mut selected = String::new();
        for row_index in start.row..=end.row {
            let Some(row) = self.rows.get(row_index as usize) else {
                continue;
            };
            let first = if row_index == start.row {
                start.column
            } else {
                0
            };
            let last = if row_index == end.row {
                end.column
            } else {
                u16::MAX
            };
            let mut column = 0_u16;
            for glyph in &row.glyphs {
                let (glyph_start, glyph_end) = glyph_columns(column, glyph.width);
                if glyph_end >= first && glyph_start <= last {
                    selected.push(glyph.ch);
                }
                column = column.saturating_add(glyph.width);
            }
            if row.hard_break_after && row_index < end.row {
                selected.push('\n');
            }
        }
        selected
    }
}

/// The screen columns one glyph covers: an ordinary glyph owns `width` cells, while a combining
/// mark (width 0) belongs to the cell before it, so a selection or a copy keeps it with its base.
fn glyph_columns(column: u16, width: u16) -> (u16, u16) {
    if width == 0 {
        let cell = column.saturating_sub(1);
        (cell, cell)
    } else {
        (column, column.saturating_add(width).saturating_sub(1))
    }
}

trait ClipboardAccess {
    fn get_text(&mut self) -> Result<String>;
    fn set_text(&mut self, text: &str) -> Result<()>;
}

enum OsClipboardState {
    Ready(arboard::Clipboard),
    Unavailable(String),
}

struct OsClipboard {
    state: OsClipboardState,
}

impl OsClipboard {
    fn new() -> Self {
        let state = match arboard::Clipboard::new() {
            Ok(clipboard) => OsClipboardState::Ready(clipboard),
            Err(error) => OsClipboardState::Unavailable(error.to_string()),
        };
        Self { state }
    }

    fn unavailable<T>(error: &str) -> Result<T> {
        bail!("operating-system clipboard is unavailable: {error}")
    }
}

impl ClipboardAccess for OsClipboard {
    fn get_text(&mut self) -> Result<String> {
        match &mut self.state {
            OsClipboardState::Ready(clipboard) => clipboard
                .get_text()
                .context("failed to read the operating-system clipboard"),
            OsClipboardState::Unavailable(error) => Self::unavailable(error),
        }
    }

    fn set_text(&mut self, text: &str) -> Result<()> {
        match &mut self.state {
            OsClipboardState::Ready(clipboard) => clipboard
                .set_text(text)
                .context("failed to write the operating-system clipboard"),
            OsClipboardState::Unavailable(error) => Self::unavailable(error),
        }
    }
}

#[cfg(debug_assertions)]
struct TestClipboard {
    text: String,
    output: Option<PathBuf>,
}

#[cfg(debug_assertions)]
impl ClipboardAccess for TestClipboard {
    fn get_text(&mut self) -> Result<String> {
        Ok(self.text.clone())
    }

    fn set_text(&mut self, text: &str) -> Result<()> {
        self.text = text.to_string();
        if let Some(path) = &self.output {
            fs::write(path, text).context("failed to write test clipboard output")?;
        }
        Ok(())
    }
}

enum SessionClipboard {
    Os(OsClipboard),
    #[cfg(debug_assertions)]
    Test(TestClipboard),
}

impl SessionClipboard {
    fn new() -> Self {
        #[cfg(debug_assertions)]
        if let Some(text) = std::env::var_os("ZT_TEST_CLIPBOARD_TEXT") {
            return Self::Test(TestClipboard {
                text: text.to_string_lossy().into_owned(),
                output: std::env::var_os("ZT_TEST_CLIPBOARD_OUTPUT").map(PathBuf::from),
            });
        }
        Self::Os(OsClipboard::new())
    }
}

impl ClipboardAccess for SessionClipboard {
    fn get_text(&mut self) -> Result<String> {
        match self {
            Self::Os(clipboard) => clipboard.get_text(),
            #[cfg(debug_assertions)]
            Self::Test(clipboard) => clipboard.get_text(),
        }
    }

    fn set_text(&mut self, text: &str) -> Result<()> {
        match self {
            Self::Os(clipboard) => clipboard.set_text(text),
            #[cfg(debug_assertions)]
            Self::Test(clipboard) => clipboard.set_text(text),
        }
    }
}

fn copy_screen_selection(
    screen: &RenderedScreen,
    selection: Option<ScreenSelection>,
    clipboard: &mut dyn ClipboardAccess,
) -> Result<()> {
    if let Some(selection) = selection {
        clipboard.set_text(&screen.selected_text(selection))?;
    }
    Ok(())
}

fn normalize_command_bar_clipboard(text: &str) -> Result<String> {
    let normalized_newlines = text.replace("\r\n", "\n");
    let mut normalized = String::with_capacity(normalized_newlines.len());
    for ch in normalized_newlines.chars() {
        match ch {
            '\r' | '\n' | '\t' => normalized.push(' '),
            ch if ch.is_control() => {
                bail!("clipboard text contains an unsupported control character")
            }
            ch => normalized.push(ch),
        }
    }
    Ok(normalized)
}

fn normalize_editor_clipboard(text: &str) -> Result<String> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    if normalized
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
    {
        bail!("clipboard text contains an unsupported control character");
    }
    Ok(normalized)
}

fn paste_command_bar(command: &mut String, clipboard: &mut dyn ClipboardAccess) -> Result<()> {
    let clipboard_text = clipboard.get_text()?;
    let normalized = normalize_command_bar_clipboard(&clipboard_text)?;
    command.push_str(&normalized);
    Ok(())
}

struct TuiGuard;

impl Drop for TuiGuard {
    fn drop(&mut self) {
        crossterm::execute!(
            io::stdout(),
            crossterm::event::DisableMouseCapture,
            crossterm::terminal::LeaveAlternateScreen
        )
        .ok();
        // ConPTY needs cooked input restored after the terminal UI has been left.
        crossterm::terminal::disable_raw_mode().ok();
    }
}

fn cmd_tui_session(root: PathBuf) -> Result<()> {
    crossterm::terminal::enable_raw_mode()?;
    let _guard = TuiGuard;
    crossterm::execute!(
        io::stdout(),
        crossterm::terminal::EnterAlternateScreen,
        crossterm::event::EnableMouseCapture
    )?;
    let mut state = SessionState::root();
    let mut command = String::new();
    let mut pending_recovery = None;
    let mut view = TuiView::default();
    let mut clipboard = SessionClipboard::new();
    let mut selection = None;
    let mut mouse_gesture: Option<MouseGesture> = None;
    let mut frame = draw_tui(&root, &state, &view, &command, selection.as_ref())?;
    loop {
        if !is_service_up(&root) {
            view.message = StatusMessage::Error("service disconnected".to_string());
            draw_tui(&root, &state, &view, &command, None)?;
            break;
        }
        match read_tui_event()? {
            crossterm::event::Event::Key(key) if is_tui_input_key(&key) => {
                if is_copy_shortcut(&key) {
                    if let Err(error) =
                        copy_screen_selection(&frame.screen, selection, &mut clipboard)
                    {
                        view.message =
                            StatusMessage::Error(format!("clipboard copy failed: {error:#}"));
                    }
                } else if is_paste_shortcut(&key) {
                    match paste_command_bar(&mut command, &mut clipboard) {
                        Ok(()) => selection = None,
                        Err(error) => {
                            view.message =
                                StatusMessage::Error(format!("clipboard paste failed: {error:#}"));
                        }
                    }
                } else {
                    selection = None;
                    match key.code {
                        _ if is_plain_ctrl_c(&key) => break,
                        crossterm::event::KeyCode::Char(ch) => command.push(ch),
                        crossterm::event::KeyCode::Backspace => {
                            command.pop();
                        }
                        crossterm::event::KeyCode::Enter => {
                            let line = command.trim().to_string();
                            command.clear();
                            let mut interaction = TuiInteraction {
                                clipboard: &mut clipboard,
                                warnings: Vec::new(),
                            };
                            let execution = command::dispatch(
                                &root,
                                &mut state,
                                &line,
                                &mut interaction,
                                &mut pending_recovery,
                            );
                            let mut warnings = std::mem::take(&mut interaction.warnings);
                            match execution {
                                Ok(Execution::Exit) => break,
                                Ok(Execution::Continue(result)) => {
                                    present_tui_result(result, &mut view);
                                    if let Some(notice) = pending_recovery.take() {
                                        if let StatusMessage::Info(text) = &view.message {
                                            warnings.insert(0, text.clone());
                                        }
                                        warnings.insert(0, notice);
                                    }
                                    if !warnings.is_empty() {
                                        view.message = StatusMessage::Info(warnings.join(" | "));
                                    }
                                }
                                Err(err) => {
                                    let error = match pending_recovery.take() {
                                        Some(notice) => format!("{notice} | {err:#}"),
                                        None => format!("{err:#}"),
                                    };
                                    view.message = StatusMessage::Error(error);
                                }
                            }
                        }
                        crossterm::event::KeyCode::Esc if command.is_empty() => {
                            view.panel = None;
                            view.scroll = 0;
                        }
                        crossterm::event::KeyCode::Esc => command.clear(),
                        crossterm::event::KeyCode::PageDown => view.scroll = frame.scrolled_down(),
                        crossterm::event::KeyCode::PageUp => view.scroll = frame.scrolled_up(),
                        _ => {}
                    }
                }
            }
            crossterm::event::Event::Mouse(mouse) => {
                let position = ScreenPosition {
                    row: mouse.row,
                    column: mouse.column,
                };
                match mouse.kind {
                    crossterm::event::MouseEventKind::ScrollDown => {
                        view.scroll = frame.scrolled_by(TUI_WHEEL_LINES as isize);
                    }
                    crossterm::event::MouseEventKind::ScrollUp => {
                        view.scroll = frame.scrolled_by(-(TUI_WHEEL_LINES as isize));
                    }
                    crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                        selection = None;
                        mouse_gesture = Some(MouseGesture {
                            anchor: position,
                            dragged: false,
                        });
                    }
                    crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left) => {
                        if let Some(gesture) = mouse_gesture.as_mut() {
                            gesture.dragged = true;
                            selection = Some(ScreenSelection {
                                anchor: gesture.anchor,
                                active: position,
                            });
                        } else {
                            continue;
                        }
                    }
                    crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left) => {
                        let Some(gesture) = mouse_gesture.take() else {
                            continue;
                        };
                        if gesture.dragged {
                            selection = Some(ScreenSelection {
                                anchor: gesture.anchor,
                                active: position,
                            });
                        } else if let Some(target) =
                            link_target_at(&frame.links, mouse.row, mouse.column)
                        {
                            match state.follow_link(&root, target) {
                                Ok(result) => present_tui_result(result, &mut view),
                                Err(error) => view.message = StatusMessage::Error(format!("{error:#}")),
                            }
                        }
                    }
                    _ => continue,
                }
            }
            crossterm::event::Event::Resize(_, _) => {
                selection = None;
                mouse_gesture = None;
            }
            _ => continue,
        }
        if command.trim().is_empty() {
            pending_recovery = None;
        }
        if let Some(notice) = command::recover_missing_pointer(&root, &mut state)? {
            if !command.trim().is_empty() {
                pending_recovery = Some(notice.clone());
            }
            let previous = std::mem::take(&mut view.message);
            present_tui_result(CommandResult::Navigated, &mut view);
            view.message = match previous {
                StatusMessage::Error(error) => StatusMessage::Error(format!("{error} | {notice}")),
                _ => StatusMessage::Info(notice),
            };
        }
        frame = draw_tui(&root, &state, &view, &command, selection.as_ref())?;
    }
    Ok(())
}

const TUI_WHEEL_LINES: usize = 3;

/// What the TUI shows besides the Pointer's card: an optional result panel,
/// the content scroll offset, and the one-line status message.
#[derive(Debug, Default)]
struct TuiView {
    panel: Option<Vec<ViewLine>>,
    scroll: usize,
    message: StatusMessage,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum StatusMessage {
    #[default]
    None,
    Info(String),
    Error(String),
}

fn present_tui_result(result: CommandResult, view: &mut TuiView) {
    match result {
        CommandResult::Noop => {}
        CommandResult::Navigated | CommandResult::Changed => {
            view.panel = None;
            view.scroll = 0;
            view.message = StatusMessage::None;
        }
        CommandResult::NavigationNotice(notice) => {
            view.panel = None;
            view.scroll = 0;
            view.message = StatusMessage::Info(notice);
        }
        CommandResult::Stats(stats) => {
            view.message = StatusMessage::Info(format!(
                "total: {} | topics: {} | regular: {} | literature: {}",
                stats.total, stats.topics, stats.regular, stats.literature
            ));
        }
        CommandResult::Status(status) => {
            view.message = StatusMessage::Info(format!(
                "state: up | sessions: {} | cards: {}",
                status.sessions, status.cards
            ));
        }
        CommandResult::BrokenLinks(broken_links) if broken_links.is_empty() => {
            view.message = StatusMessage::Info("no broken links".to_string());
        }
        result => {
            view.panel = result_panel(&result);
            view.scroll = 0;
            view.message = StatusMessage::None;
        }
    }
}

fn is_tui_input_key(key: &crossterm::event::KeyEvent) -> bool {
    matches!(
        key.kind,
        crossterm::event::KeyEventKind::Press | crossterm::event::KeyEventKind::Repeat
    )
}

fn read_tui_event() -> Result<crossterm::event::Event> {
    let event = crossterm::event::read()?;
    #[cfg(debug_assertions)]
    if std::env::var_os("ZT_TEST_CLIPBOARD_TEXT").is_some()
        || std::env::var_os("ZT_TEST_SHORTCUTS").is_some()
    {
        let shortcut = match event {
            crossterm::event::Event::Key(crossterm::event::KeyEvent {
                code: crossterm::event::KeyCode::Char('\\'),
                kind: crossterm::event::KeyEventKind::Press | crossterm::event::KeyEventKind::Repeat,
                ..
            }) => Some('c'),
            crossterm::event::Event::Key(crossterm::event::KeyEvent {
                code: crossterm::event::KeyCode::Char(']'),
                kind: crossterm::event::KeyEventKind::Press | crossterm::event::KeyEventKind::Repeat,
                ..
            }) => Some('v'),
            _ => None,
        };
        if let Some(ch) = shortcut {
            return Ok(crossterm::event::Event::Key(
                crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(ch),
                    crossterm::event::KeyModifiers::CONTROL | crossterm::event::KeyModifiers::SHIFT,
                ),
            ));
        }
    }
    Ok(event)
}

fn is_copy_shortcut(key: &crossterm::event::KeyEvent) -> bool {
    matches!(key.code, crossterm::event::KeyCode::Char('c' | 'C'))
        && key.modifiers
            == (crossterm::event::KeyModifiers::CONTROL | crossterm::event::KeyModifiers::SHIFT)
}

fn is_paste_shortcut(key: &crossterm::event::KeyEvent) -> bool {
    matches!(key.code, crossterm::event::KeyCode::Char('v' | 'V'))
        && key.modifiers
            == (crossterm::event::KeyModifiers::CONTROL | crossterm::event::KeyModifiers::SHIFT)
}

fn is_plain_ctrl_c(key: &crossterm::event::KeyEvent) -> bool {
    matches!(key.code, crossterm::event::KeyCode::Char('c' | 'C'))
        && key.modifiers == crossterm::event::KeyModifiers::CONTROL
}

fn link_target_at(links: &[LinkSpan], row: u16, column: u16) -> Option<&str> {
    links
        .iter()
        .find(|span| span.row == row && column >= span.start && column < span.end)
        .map(|span| span.target.as_str())
}

/// Draws the Session screen: scrollable content (the card view or a result
/// panel) at the top, one status row, and the command bar on the last row.
fn draw_tui(
    root: &Path,
    state: &SessionState,
    view: &TuiView,
    command: &str,
    selection: Option<&ScreenSelection>,
) -> Result<TuiFrame> {
    let conn = open_existing_db(root)?;
    let link_lifecycle = link_lifecycle(&conn)?;
    let content = match &view.panel {
        Some(panel) => panel.clone(),
        None => view_lines(&conn, state.pointer(), state.workspace())?,
    };
    let size = crossterm::terminal::size().unwrap_or((80, 24));
    let (frame, cursor) = layout_tui(&content, &link_lifecycle, view, command, size);
    let mut stdout = io::stdout();
    crossterm::queue!(
        stdout,
        crossterm::terminal::Clear(crossterm::terminal::ClearType::All),
        crossterm::cursor::MoveTo(0, 0)
    )?;
    for (row_index, row) in frame.screen.rows.iter().enumerate() {
        queue_screen_row(&mut stdout, row_index as u16, row)?;
    }
    if let Some(selection) = selection {
        queue_screen_selection(&mut stdout, &frame.screen, *selection)?;
    }
    crossterm::queue!(stdout, crossterm::cursor::MoveTo(cursor.column, cursor.row))?;
    stdout.flush()?;
    Ok(frame)
}

fn layout_tui(
    content: &[ViewLine],
    link_lifecycle: &crate::link::LinkLifecycle,
    view: &TuiView,
    command: &str,
    (width, height): (u16, u16),
) -> (TuiFrame, ScreenPosition) {
    let width = width.max(1);
    let height = usize::from(height.max(1));
    let (message_segments, message_rows) = match &view.message {
        StatusMessage::None => (Vec::new(), 1),
        StatusMessage::Info(text) => status_line(text, Ink::Plain, width),
        StatusMessage::Error(text) => status_line(text, Ink::StatusError, width),
    };
    let command_row = height.saturating_sub(1);
    let message_row = command_row.saturating_sub(message_rows);
    let total_lines = content.len();
    let scroll = view.scroll.min(total_lines.saturating_sub(1));

    let mut builder = ScreenBuilder::new(width);
    let mut visible_lines = 0;
    for line in content.iter().skip(scroll) {
        let remaining = message_row.saturating_sub(builder.len());
        if remaining == 0 {
            break;
        }
        let segments = segments_of(line, link_lifecycle);
        if !builder.try_push_line(&segments, remaining) {
            break;
        }
        visible_lines += 1;
        if builder.len() >= message_row {
            break;
        }
    }
    while builder.len() < message_row {
        builder.push_line(&[]);
    }

    let message_segments = if matches!(view.message, StatusMessage::None) {
        vec![LineSegment::styled(
            Ink::Hint,
            &clip_to_cells(
                &tui_hint(view.panel.is_some(), scroll, visible_lines, total_lines),
                width as usize,
            ),
        )]
    } else {
        message_segments
    };
    builder.try_push_line(&message_segments, command_row.saturating_sub(message_row));
    while builder.len() < command_row {
        builder.push_line(&[]);
    }

    let command_text = command_bar_text(command, width);
    builder.try_push_line(&[LineSegment::plain(&command_text)], 1);
    let screen = RenderedScreen {
        rows: builder.rows,
        links: builder.links,
    };

    let cursor = ScreenPosition {
        column: (tui_text_width(&command_text) as u16).min(width.saturating_sub(1)),
        row: command_row as u16,
    };
    let frame = TuiFrame {
        links: screen.links.clone(),
        screen,
        scroll,
        visible_lines,
        total_lines,
        content_rows: message_row,
    };
    (frame, cursor)
}

/// One status message as rendered runs and the rows it takes (S15, #157): a long warning or error
/// keeps as many rows as it needs, up to the three this Session gives it.
fn status_line(text: &str, ink: Ink, width: u16) -> (Vec<LineSegment>, usize) {
    let segments = vec![LineSegment::styled(
        ink,
        &clip_to_cells(&expand_display_tabs(text), 3 * width as usize),
    )];
    let rows = RenderedScreen::from_segments(std::slice::from_ref(&segments), width)
        .rows
        .len()
        .clamp(1, 3);
    (segments, rows)
}

fn tui_hint(panel_open: bool, scroll: usize, visible_lines: usize, total_lines: usize) -> String {
    let mut hint = String::new();
    if scroll > 0 || scroll + visible_lines < total_lines {
        hint.push_str(&format!(
            "lines {}-{} of {total_lines} | ",
            scroll + 1,
            scroll + visible_lines
        ));
    }
    hint.push_str(if panel_open {
        "Esc: close panel | PgUp/PgDn: scroll | help: commands | q: quit"
    } else {
        "help: commands | PgUp/PgDn: scroll | q: quit"
    });
    hint
}

/// Keeps the command bar on one row by showing the tail of long input.
fn command_bar_text(command: &str, width: u16) -> String {
    let full = format!("> {command}");
    let max_cells = (width as usize).saturating_sub(1).max(8);
    if tui_text_width(&full) <= max_cells {
        return full;
    }
    let budget = max_cells - "> ...".len();
    let mut tail = Vec::new();
    let mut used = 0;
    for ch in command.chars().rev() {
        let width = char_display_width(ch);
        if used + width > budget {
            break;
        }
        used += width;
        tail.push(ch);
    }
    format!("> ...{}", tail.into_iter().rev().collect::<String>())
}

/// The rendered runs of one view line (S15, #157): a Term use becomes its authored label with its
/// target recorded, an ordinary Link keeps the macro it always showed, and a Broken use keeps its
/// word with the broken ink and no target.
fn segments_of(line: &ViewLine, lifecycle: &link::LinkLifecycle) -> Vec<LineSegment> {
    match line {
        ViewLine::Plain(text) => vec![LineSegment::plain(text)],
        ViewLine::Heading(text) => vec![LineSegment::styled(Ink::Heading, text)],
        ViewLine::Hint(text) => vec![LineSegment::styled(Ink::Hint, text)],
        ViewLine::Entry { address, rest, bookmark } => vec![
            LineSegment {
                ink: Ink::Link,
                text: expand_display_tabs(address),
                target: Some(bookmark.as_ref().unwrap_or(address).clone()),
            },
            LineSegment::plain(rest),
        ],
        ViewLine::Linked(text) => linked_segments(text, lifecycle),
    }
}

fn linked_segments(text: &str, lifecycle: &link::LinkLifecycle) -> Vec<LineSegment> {
    let mut segments = Vec::new();
    let mut offset = 0;
    for classified in lifecycle.classify_for_rendering(text) {
        let plain = &text[offset..classified.macro_range.start];
        if !plain.is_empty() {
            segments.push(LineSegment::plain(plain));
        }
        let macro_text = &text[classified.macro_range.clone()];
        let valid = classified.status == link::LinkStatus::Valid;
        let target = valid.then(|| classified.target.to_string());
        match classified.form {
            link::LinkForm::Ordinary => segments.push(LineSegment {
                ink: if valid { Ink::Link } else { Ink::BrokenLink },
                text: expand_display_tabs(macro_text),
                target,
            }),
            link::LinkForm::Term => {
                // A reader sees the authored word. A stored macro with no label (an old, refused
                // write) still shows its address, so the reader always gets a usable word.
                let word = classified
                    .label
                    .filter(|label| !label.trim().is_empty())
                    .unwrap_or(classified.target);
                segments.push(LineSegment {
                    ink: if valid { Ink::Term } else { Ink::BrokenTerm },
                    text: expand_display_tabs(word),
                    target,
                });
            }
        }
        offset = classified.macro_range.end;
    }
    let rest = &text[offset..];
    if !rest.is_empty() {
        segments.push(LineSegment::plain(rest));
    }
    segments
}

/// The text one view line shows in a terminal without styles, used by the line Session.
fn rendered_view_text(line: &ViewLine, lifecycle: &link::LinkLifecycle) -> String {
    segments_of(line, lifecycle)
        .iter()
        .map(|segment| segment.text.as_str())
        .collect()
}

fn queue_screen_row<W: Write>(stdout: &mut W, row: u16, rendered: &RenderedRow) -> Result<()> {
    if rendered.glyphs.is_empty() {
        return Ok(());
    }
    crossterm::queue!(stdout, crossterm::cursor::MoveTo(0, row))?;
    let mut run = String::new();
    let mut ink = rendered.glyphs[0].ink;
    for glyph in &rendered.glyphs {
        if glyph.ink != ink {
            queue_ink_run(stdout, ink, &run)?;
            run.clear();
            ink = glyph.ink;
        }
        run.push(glyph.ch);
    }
    queue_ink_run(stdout, ink, &run)?;
    Ok(())
}

fn queue_ink_run<W: Write>(stdout: &mut W, ink: Ink, text: &str) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    match ink {
        Ink::Plain => crossterm::queue!(stdout, crossterm::style::Print(text))?,
        Ink::Heading => {
            crossterm::queue!(
                stdout,
                crossterm::style::SetAttribute(crossterm::style::Attribute::Bold),
                crossterm::style::Print(text),
                crossterm::style::SetAttribute(crossterm::style::Attribute::NormalIntensity)
            )?;
        }
        _ => {
            let color = ink_color(ink).expect("a coloured ink has a colour");
            crossterm::queue!(stdout, crossterm::style::SetForegroundColor(color))?;
            if ink.is_underlined() {
                crossterm::queue!(
                    stdout,
                    crossterm::style::SetAttribute(crossterm::style::Attribute::Underlined)
                )?;
            }
            crossterm::queue!(stdout, crossterm::style::Print(text))?;
            if ink.is_underlined() {
                crossterm::queue!(
                    stdout,
                    crossterm::style::SetAttribute(crossterm::style::Attribute::NoUnderline)
                )?;
            }
            crossterm::queue!(stdout, crossterm::style::ResetColor)?;
        }
    }
    Ok(())
}

/// The foreground colour of one ink, or `None` when it keeps the terminal's own ink.
fn ink_color(ink: Ink) -> Option<crossterm::style::Color> {
    match ink {
        Ink::Plain | Ink::Heading => None,
        Ink::Hint => Some(crossterm::style::Color::DarkGrey),
        Ink::Link => Some(crossterm::style::Color::Blue),
        Ink::BrokenLink | Ink::BrokenTerm | Ink::StatusError => {
            Some(crossterm::style::Color::DarkRed)
        }
        Ink::Term => Some(TERM_INK),
    }
}

fn queue_screen_selection<W: Write>(
    stdout: &mut W,
    screen: &RenderedScreen,
    selection: ScreenSelection,
) -> Result<()> {
    let (start, end) = selection.ordered();
    for row in start.row..=end.row {
        let Some(rendered_row) = screen.rows.get(row as usize) else {
            continue;
        };
        let first = if row == start.row { start.column } else { 0 };
        let last = if row == end.row { end.column } else { u16::MAX };
        let mut column = 0_u16;
        let mut selected_column = None;
        let mut selected = String::new();
        for glyph in &rendered_row.glyphs {
            let (glyph_start, glyph_end) = glyph_columns(column, glyph.width);
            if glyph_end >= first && glyph_start <= last {
                selected_column.get_or_insert(glyph_start);
                selected.push(glyph.ch);
            }
            column = column.saturating_add(glyph.width);
        }
        let Some(selected_column) = selected_column else {
            continue;
        };
        crossterm::queue!(
            stdout,
            crossterm::cursor::MoveTo(selected_column, row),
            crossterm::style::SetAttribute(crossterm::style::Attribute::Reverse),
            crossterm::style::Print(selected),
            crossterm::style::SetAttribute(crossterm::style::Attribute::NoReverse)
        )?;
    }
    Ok(())
}

fn write_tui_plain_line<W: Write>(stdout: &mut W, row: &mut u16, text: &str) -> Result<()> {
    let rendered = expand_display_tabs(text);
    crossterm::queue!(
        stdout,
        crossterm::cursor::MoveTo(0, *row),
        crossterm::style::Print(rendered)
    )?;
    *row = row.saturating_add(tui_line_height(text));
    Ok(())
}

fn expand_display_tabs(text: &str) -> String {
    text.chars()
        .flat_map(|ch| {
            if ch == '\t' {
                vec![' '; char_display_width('\t')]
            } else {
                vec![ch]
            }
        })
        .collect()
}

fn tui_text_width(text: &str) -> usize {
    text.chars().map(char_display_width).sum()
}

fn tui_line_height(text: &str) -> u16 {
    let width = crossterm::terminal::size()
        .map(|(width, _)| width.max(1) as usize)
        .unwrap_or(80);
    let display_width = tui_text_width(text).max(1);
    display_width.div_ceil(width) as u16
}

fn tui_select_literature_edit_part(clipboard: &mut dyn ClipboardAccess) -> Result<EditPart> {
    let mut input = String::new();
    let mut error = String::new();
    let mut selection = None;
    let mut mouse_gesture: Option<MouseGesture> = None;
    loop {
        let screen = draw_tui_literature_edit_selection(&input, &error, selection.as_ref())?;
        match read_tui_event()? {
            crossterm::event::Event::Key(key) if is_tui_input_key(&key) => {
                if is_copy_shortcut(&key) {
                    if let Err(copy_error) = copy_screen_selection(&screen, selection, clipboard) {
                        error = format!("clipboard copy failed: {copy_error:#}");
                    }
                    continue;
                }
                if is_paste_shortcut(&key) {
                    continue;
                }
                selection = None;
                match key.code {
                    crossterm::event::KeyCode::Char(ch) => input.push(ch),
                    crossterm::event::KeyCode::Backspace => {
                        input.pop();
                    }
                    crossterm::event::KeyCode::Enter => match input.as_str() {
                        "1" => return Ok(EditPart::Metadata),
                        "2" => return Ok(EditPart::Text),
                        _ => {
                            error = "invalid edit option".to_string();
                            input.clear();
                        }
                    },
                    _ => {}
                }
            }
            crossterm::event::Event::Mouse(mouse) => {
                update_modal_screen_selection(mouse, &mut selection, &mut mouse_gesture);
            }
            crossterm::event::Event::Resize(_, _) => {
                selection = None;
                mouse_gesture = None;
            }
            _ => {}
        }
    }
}

fn update_modal_screen_selection(
    mouse: crossterm::event::MouseEvent,
    selection: &mut Option<ScreenSelection>,
    mouse_gesture: &mut Option<MouseGesture>,
) {
    let position = ScreenPosition {
        row: mouse.row,
        column: mouse.column,
    };
    match mouse.kind {
        crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
            *selection = None;
            *mouse_gesture = Some(MouseGesture {
                anchor: position,
                dragged: false,
            });
        }
        crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left) => {
            if let Some(gesture) = mouse_gesture.as_mut() {
                gesture.dragged = true;
                *selection = Some(ScreenSelection {
                    anchor: gesture.anchor,
                    active: position,
                });
            }
        }
        crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left) => {
            if let Some(gesture) = mouse_gesture.take()
                && gesture.dragged
            {
                *selection = Some(ScreenSelection {
                    anchor: gesture.anchor,
                    active: position,
                });
            }
        }
        _ => {}
    }
}

fn draw_tui_literature_edit_selection(
    input: &str,
    error: &str,
    selection: Option<&ScreenSelection>,
) -> Result<RenderedScreen> {
    let mut stdout = io::stdout();
    let mut row = 0_u16;
    let lines = vec![
        "edit literature card:".to_string(),
        "  1. metadata".to_string(),
        "  2. main text".to_string(),
        error.to_string(),
        format!("select edit: {input}"),
    ];
    crossterm::queue!(
        stdout,
        crossterm::terminal::Clear(crossterm::terminal::ClearType::All),
        crossterm::cursor::MoveTo(0, 0)
    )?;
    for (index, line) in lines.iter().enumerate() {
        if index == 3 && !line.is_empty() {
            crossterm::queue!(
                stdout,
                crossterm::cursor::MoveTo(0, row),
                crossterm::style::SetForegroundColor(crossterm::style::Color::DarkRed),
                crossterm::style::Print(line),
                crossterm::style::ResetColor
            )?;
            row = row.saturating_add(1);
        } else {
            write_tui_plain_line(&mut stdout, &mut row, line)?;
        }
    }
    let width = crossterm::terminal::size()?.0;
    let screen = RenderedScreen::from_logical_lines(&lines, width);
    if let Some(selection) = selection {
        queue_screen_selection(&mut stdout, &screen, *selection)?;
    }
    stdout.flush()?;
    Ok(screen)
}

fn tui_edit_until_saved_with_header<F>(
    initial_text: &str,
    header: &str,
    clipboard: &mut dyn ClipboardAccess,
    mut save: F,
) -> Result<bool>
where
    F: FnMut(&str) -> Result<()>,
{
    let mut editor = EditorModel::new(initial_text);
    let mut error = String::new();
    loop {
        match run_tui_editor(&mut editor, &error, header, clipboard)? {
            EditOutcome::Canceled => return Ok(false),
            EditOutcome::Saved(text) => match save(&text) {
                Ok(()) => return Ok(true),
                Err(err) => {
                    error = format!("{err:#}");
                }
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorAction {
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    Home,
    End,
    Insert(char),
    Enter,
    Backspace,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorIntent {
    Edit(EditorAction),
    Save,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EditorPoint {
    line: usize,
    column: usize,
}

impl EditorPoint {
    fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EditorSelection {
    anchor: EditorPoint,
    active: EditorPoint,
}

struct EditorMouseGesture {
    anchor: EditorPoint,
    dragged: bool,
}

impl EditorSelection {
    fn ordered(self) -> (EditorPoint, EditorPoint) {
        if self.anchor <= self.active {
            (self.anchor, self.active)
        } else {
            (self.active, self.anchor)
        }
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EditorPosition {
    line: usize,
    column: usize,
}

#[cfg(test)]
impl EditorPosition {
    #[cfg(test)]
    fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

#[derive(Debug, Clone, Copy)]
struct ViewportSize {
    rows: usize,
    cols: usize,
}

impl ViewportSize {
    fn new(rows: usize, cols: usize) -> Self {
        Self { rows, cols }
    }
}

struct EditorModel {
    lines: Vec<String>,
    caret_line: usize,
    caret_col: usize,
    selection: Option<EditorSelection>,
    desired_col: Option<usize>,
    row_offset: usize,
    col_offset: usize,
}

impl EditorModel {
    fn new(text: &str) -> Self {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines = normalized
            .split('\n')
            .map(str::to_string)
            .collect::<Vec<_>>();
        if lines.is_empty() {
            lines.push(String::new());
        }
        // A new Card opens with an empty `# ` heading; start typing its title.
        let caret_col = if lines[0] == "# " { 2 } else { 0 };
        Self {
            lines,
            caret_line: 0,
            caret_col,
            selection: None,
            desired_col: None,
            row_offset: 0,
            col_offset: 0,
        }
    }

    fn apply(&mut self, action: EditorAction, viewport: ViewportSize) {
        if matches!(
            action,
            EditorAction::MoveLeft
                | EditorAction::MoveRight
                | EditorAction::MoveUp
                | EditorAction::MoveDown
                | EditorAction::Home
                | EditorAction::End
        ) {
            self.selection = None;
        }
        if self.selection.is_some()
            && matches!(action, EditorAction::Backspace | EditorAction::Delete)
        {
            self.delete_selection();
            self.ensure_visible(viewport);
            return;
        }
        let replacement_start = if self.selection.is_some()
            && matches!(action, EditorAction::Insert(_) | EditorAction::Enter)
        {
            self.delete_selection()
        } else {
            None
        };
        match action {
            EditorAction::MoveLeft => {
                if self.caret_col > 0 {
                    self.caret_col -= 1;
                } else if self.caret_line > 0 {
                    self.caret_line -= 1;
                    self.caret_col = self.current_line_len();
                }
                self.desired_col = None;
            }
            EditorAction::MoveRight => {
                if self.caret_col < self.current_line_len() {
                    self.caret_col += 1;
                } else if self.caret_line + 1 < self.lines.len() {
                    self.caret_line += 1;
                    self.caret_col = 0;
                }
                self.desired_col = None;
            }
            EditorAction::MoveUp => {
                if self.caret_line > 0 {
                    let desired = self.desired_col.unwrap_or(self.caret_col);
                    self.caret_line -= 1;
                    self.caret_col = desired.min(self.current_line_len());
                    self.desired_col = Some(desired);
                }
            }
            EditorAction::End => {
                self.caret_col = self.current_line_len();
                self.desired_col = None;
            }
            EditorAction::Home => {
                self.caret_col = 0;
                self.desired_col = None;
            }
            EditorAction::MoveDown => {
                if self.caret_line + 1 < self.lines.len() {
                    let desired = self.desired_col.unwrap_or(self.caret_col);
                    self.caret_line += 1;
                    self.caret_col = desired.min(self.current_line_len());
                    self.desired_col = Some(desired);
                }
            }
            EditorAction::Insert(ch) => {
                let col = self.caret_col;
                let line = &mut self.lines[self.caret_line];
                let byte = byte_index_for_char_col(line, col);
                line.insert(byte, ch);
                self.caret_col += 1;
                self.desired_col = None;
            }
            EditorAction::Enter => {
                let col = self.caret_col;
                let line = &mut self.lines[self.caret_line];
                let byte = byte_index_for_char_col(line, col);
                let right = line.split_off(byte);
                self.caret_line += 1;
                self.caret_col = 0;
                self.lines.insert(self.caret_line, right);
                self.desired_col = None;
            }
            EditorAction::Backspace => {
                if self.caret_col > 0 {
                    let col = self.caret_col;
                    let line = &mut self.lines[self.caret_line];
                    let start = byte_index_for_char_col(line, col - 1);
                    let end = byte_index_for_char_col(line, col);
                    line.replace_range(start..end, "");
                    self.caret_col -= 1;
                } else if self.caret_line > 0 {
                    let current = self.lines.remove(self.caret_line);
                    self.caret_line -= 1;
                    self.caret_col = self.current_line_len();
                    self.lines[self.caret_line].push_str(&current);
                }
                self.desired_col = None;
            }
            EditorAction::Delete => {
                if self.caret_col < self.current_line_len() {
                    let col = self.caret_col;
                    let line = &mut self.lines[self.caret_line];
                    let start = byte_index_for_char_col(line, col);
                    let end = byte_index_for_char_col(line, col + 1);
                    line.replace_range(start..end, "");
                } else if self.caret_line + 1 < self.lines.len() {
                    let next = self.lines.remove(self.caret_line + 1);
                    self.lines[self.caret_line].push_str(&next);
                }
                self.desired_col = None;
            }
        }
        if let Some(start) = replacement_start {
            self.caret_line = start.line;
            self.caret_col = start.column;
        }
        self.ensure_visible(viewport);
    }

    #[cfg(test)]
    fn position(&self) -> EditorPosition {
        EditorPosition {
            line: self.caret_line + 1,
            column: self.caret_col + 1,
        }
    }

    #[cfg(test)]
    fn viewport_offsets(&self) -> (usize, usize) {
        (self.row_offset, self.col_offset)
    }

    fn current_line_len(&self) -> usize {
        self.lines[self.caret_line].chars().count()
    }

    fn clamped_point(&self, point: EditorPoint) -> EditorPoint {
        let line = point.line.min(self.lines.len().saturating_sub(1));
        let column = point.column.min(self.lines[line].chars().count());
        EditorPoint::new(line, column)
    }

    fn point_for_viewport_cell(&self, row: usize, column: usize) -> EditorPoint {
        let line_index = self
            .row_offset
            .saturating_add(row)
            .min(self.lines.len().saturating_sub(1));
        let target_cell = self.col_offset.saturating_add(column);
        let mut cell = 0_usize;
        for (char_column, ch) in self.lines[line_index].chars().enumerate() {
            let next = cell.saturating_add(char_display_width(ch));
            if target_cell < next {
                return EditorPoint::new(line_index, char_column);
            }
            cell = next;
        }
        EditorPoint::new(line_index, self.lines[line_index].chars().count())
    }

    fn point_after(&self, point: EditorPoint) -> EditorPoint {
        let point = self.clamped_point(point);
        if point.column < self.lines[point.line].chars().count() {
            EditorPoint::new(point.line, point.column + 1)
        } else {
            point
        }
    }

    fn scroll_for_drag(&mut self, screen_row: u16, screen_column: u16, viewport: ViewportSize) {
        let last_screen_row = viewport.rows.saturating_add(1) as u16;
        if screen_row <= 2 {
            self.row_offset = self.row_offset.saturating_sub(1);
        } else if screen_row >= last_screen_row
            && self.row_offset.saturating_add(viewport.rows) < self.lines.len()
        {
            self.row_offset += 1;
        }

        let last_screen_column = viewport.cols.saturating_sub(1) as u16;
        if screen_column == 0 {
            self.col_offset = self.col_offset.saturating_sub(1);
        } else if screen_column >= last_screen_column {
            let max_width = self
                .lines
                .iter()
                .map(|line| display_width_to_char_col(line, line.chars().count()))
                .max()
                .unwrap_or(0);
            if self.col_offset < max_width {
                self.col_offset += 1;
            }
        }
    }

    fn select(&mut self, anchor: EditorPoint, active: EditorPoint, viewport: ViewportSize) {
        let anchor = self.clamped_point(anchor);
        let active = self.clamped_point(active);
        self.caret_line = active.line;
        self.caret_col = active.column;
        self.selection = (anchor != active).then_some(EditorSelection { anchor, active });
        self.desired_col = None;
        self.ensure_visible(viewport);
    }

    fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection?.ordered();
        if start.line == end.line {
            return Some(
                self.lines[start.line]
                    .chars()
                    .skip(start.column)
                    .take(end.column.saturating_sub(start.column))
                    .collect(),
            );
        }

        let mut selected = self.lines[start.line]
            .chars()
            .skip(start.column)
            .collect::<String>();
        selected.push('\n');
        for line in (start.line + 1)..end.line {
            selected.push_str(&self.lines[line]);
            selected.push('\n');
        }
        selected.extend(self.lines[end.line].chars().take(end.column));
        Some(selected)
    }

    fn delete_selection(&mut self) -> Option<EditorPoint> {
        let (start, end) = self.selection.take()?.ordered();
        if start.line == end.line {
            let line = &mut self.lines[start.line];
            let start_byte = byte_index_for_char_col(line, start.column);
            let end_byte = byte_index_for_char_col(line, end.column);
            line.replace_range(start_byte..end_byte, "");
        } else {
            let left = self.lines[start.line]
                .chars()
                .take(start.column)
                .collect::<String>();
            let right = self.lines[end.line]
                .chars()
                .skip(end.column)
                .collect::<String>();
            self.lines.splice(
                start.line..=end.line,
                std::iter::once(format!("{left}{right}")),
            );
        }
        self.caret_line = start.line;
        self.caret_col = start.column;
        self.desired_col = None;
        Some(start)
    }

    fn insert_text(&mut self, text: &str, viewport: ViewportSize) {
        let replacement_start = self.delete_selection();
        let line_index = self.caret_line;
        let column = self.caret_col;
        let byte = byte_index_for_char_col(&self.lines[line_index], column);
        let right = self.lines[line_index].split_off(byte);
        let mut inserted_lines = text.split('\n');
        let first = inserted_lines.next().unwrap_or_default();
        self.lines[line_index].push_str(first);
        let mut final_line = line_index;
        let mut final_column = column + first.chars().count();
        for part in inserted_lines {
            final_line += 1;
            final_column = part.chars().count();
            self.lines.insert(final_line, part.to_string());
        }
        self.lines[final_line].push_str(&right);
        self.caret_line = final_line;
        self.caret_col = final_column;
        if let Some(start) = replacement_start {
            self.caret_line = start.line;
            self.caret_col = start.column;
        }
        self.desired_col = None;
        self.ensure_visible(viewport);
    }

    fn text(&self) -> String {
        self.lines.join("\n")
    }

    fn ensure_visible(&mut self, viewport: ViewportSize) {
        if self.caret_line < self.row_offset {
            self.row_offset = self.caret_line;
        } else if self.caret_line >= self.row_offset.saturating_add(viewport.rows) {
            self.row_offset = self.caret_line + 1 - viewport.rows;
        }

        let caret_display_col =
            display_width_to_char_col(&self.lines[self.caret_line], self.caret_col);
        if caret_display_col < self.col_offset {
            self.col_offset = caret_display_col;
        } else if caret_display_col >= self.col_offset.saturating_add(viewport.cols) {
            self.col_offset = caret_display_col + 1 - viewport.cols;
        }
    }

    fn line_column_label(&self) -> String {
        format!("Ln {}, Col {}", self.caret_line + 1, self.caret_col + 1)
    }
}

fn copy_editor_selection(editor: &EditorModel, clipboard: &mut dyn ClipboardAccess) -> Result<()> {
    if let Some(text) = editor.selected_text() {
        clipboard.set_text(&text)?;
    }
    Ok(())
}

fn paste_editor(
    editor: &mut EditorModel,
    viewport: ViewportSize,
    clipboard: &mut dyn ClipboardAccess,
) -> Result<()> {
    let clipboard_text = clipboard.get_text()?;
    let normalized = normalize_editor_clipboard(&clipboard_text)?;
    editor.insert_text(&normalized, viewport);
    Ok(())
}

fn byte_index_for_char_col(text: &str, col: usize) -> usize {
    text.char_indices()
        .nth(col)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn display_width_to_char_col(text: &str, col: usize) -> usize {
    text.chars().take(col).map(char_display_width).sum()
}

fn char_display_width(ch: char) -> usize {
    match ch {
        '\t' => 4,
        ch if ch.is_control() => 0,
        ch if is_zero_width(ch) => 0,
        ch if ch.is_ascii() => 1,
        _ => 2,
    }
}

/// Whether a character takes no cell of its own: the combining marks, variation selectors and
/// zero-width joiners that attach to the character before them (S15, #157; design 15.3).
fn is_zero_width(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0300..=0x036F   // combining diacritical marks
            | 0x0483..=0x0489 // Cyrillic combining marks
            | 0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2 | 0x05C4..=0x05C5 | 0x05C7
            | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC
            | 0x06DF..=0x06E4 | 0x06E7..=0x06E8 | 0x06EA..=0x06ED
            | 0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957
            | 0x1AB0..=0x1AFF // combining diacritical marks extended
            | 0x1DC0..=0x1DFF // combining diacritical marks supplement
            | 0x200B..=0x200F // zero-width space, joiners and directional marks
            | 0x2060..=0x2064 | 0x20D0..=0x20F0 // invisible operators, combining marks for symbols
            | 0xFE00..=0xFE0F // variation selectors
            | 0xFE20..=0xFE2F // combining half marks
            | 0xE0100..=0xE01EF // variation selectors supplement
    )
}

fn run_tui_editor(
    editor: &mut EditorModel,
    error: &str,
    header: &str,
    clipboard: &mut dyn ClipboardAccess,
) -> Result<EditOutcome> {
    let mut status = error.to_string();
    let mut mouse_gesture: Option<EditorMouseGesture> = None;
    loop {
        let viewport = draw_tui_editor(editor, &status, header)?;
        match read_tui_event()? {
            crossterm::event::Event::Key(key) if is_tui_input_key(&key) => {
                if is_copy_shortcut(&key) {
                    if let Err(copy_error) = copy_editor_selection(editor, clipboard) {
                        status = format!("clipboard copy failed: {copy_error:#}");
                    }
                    continue;
                }
                if is_paste_shortcut(&key) {
                    if let Err(paste_error) = paste_editor(editor, viewport, clipboard) {
                        status = format!("clipboard paste failed: {paste_error:#}");
                    }
                    continue;
                }
                match editor_intent_from_key(key) {
                    Some(EditorIntent::Save) => return Ok(EditOutcome::Saved(editor.text())),
                    Some(EditorIntent::Cancel) => return Ok(EditOutcome::Canceled),
                    Some(EditorIntent::Edit(action)) => editor.apply(action, viewport),
                    None => {}
                }
            }
            crossterm::event::Event::Mouse(mouse) => match mouse.kind {
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                    if let Some(point) = editor_point_from_mouse(editor, mouse, viewport) {
                        editor.select(point, point, viewport);
                        mouse_gesture = Some(EditorMouseGesture {
                            anchor: point,
                            dragged: false,
                        });
                    }
                }
                crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left) => {
                    let Some(gesture) = mouse_gesture.as_mut() else {
                        continue;
                    };
                    gesture.dragged = true;
                    editor.scroll_for_drag(mouse.row, mouse.column, viewport);
                    if let Some(point) = editor_point_from_mouse(editor, mouse, viewport) {
                        let (anchor, active) =
                            editor_drag_selection_points(editor, gesture.anchor, point);
                        editor.select(anchor, active, viewport);
                    }
                }
                crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left) => {
                    let Some(gesture) = mouse_gesture.take() else {
                        continue;
                    };
                    if gesture.dragged
                        && let Some(point) = editor_point_from_mouse(editor, mouse, viewport)
                    {
                        let (anchor, active) =
                            editor_drag_selection_points(editor, gesture.anchor, point);
                        editor.select(anchor, active, viewport);
                    }
                }
                _ => {}
            },
            crossterm::event::Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn editor_drag_selection_points(
    editor: &EditorModel,
    anchor: EditorPoint,
    active: EditorPoint,
) -> (EditorPoint, EditorPoint) {
    if active >= anchor {
        (anchor, editor.point_after(active))
    } else {
        (editor.point_after(anchor), active)
    }
}

fn editor_point_from_mouse(
    editor: &EditorModel,
    mouse: crossterm::event::MouseEvent,
    viewport: ViewportSize,
) -> Option<EditorPoint> {
    let last_row = viewport.rows.saturating_add(1) as u16;
    if mouse.row < 2 || mouse.row > last_row {
        return None;
    }
    let row = mouse.row.saturating_sub(2) as usize;
    let column = (mouse.column as usize).min(viewport.cols.saturating_sub(1));
    Some(editor.point_for_viewport_cell(row, column))
}

fn editor_intent_from_key(key: crossterm::event::KeyEvent) -> Option<EditorIntent> {
    if key
        .modifiers
        .contains(crossterm::event::KeyModifiers::CONTROL)
    {
        return match key.code {
            crossterm::event::KeyCode::Char('s') => Some(EditorIntent::Save),
            crossterm::event::KeyCode::Char('c') => Some(EditorIntent::Cancel),
            _ => None,
        };
    }
    if key.code == crossterm::event::KeyCode::Esc {
        return Some(EditorIntent::Cancel);
    }
    editor_action_from_key_code(key.code).map(EditorIntent::Edit)
}

fn editor_action_from_key_code(code: crossterm::event::KeyCode) -> Option<EditorAction> {
    match code {
        crossterm::event::KeyCode::Left => Some(EditorAction::MoveLeft),
        crossterm::event::KeyCode::Right => Some(EditorAction::MoveRight),
        crossterm::event::KeyCode::Up => Some(EditorAction::MoveUp),
        crossterm::event::KeyCode::Down => Some(EditorAction::MoveDown),
        crossterm::event::KeyCode::Home => Some(EditorAction::Home),
        crossterm::event::KeyCode::End => Some(EditorAction::End),
        crossterm::event::KeyCode::Enter => Some(EditorAction::Enter),
        crossterm::event::KeyCode::Backspace => Some(EditorAction::Backspace),
        crossterm::event::KeyCode::Delete => Some(EditorAction::Delete),
        crossterm::event::KeyCode::Tab => Some(EditorAction::Insert('\t')),
        crossterm::event::KeyCode::Char(ch) => Some(EditorAction::Insert(ch)),
        crossterm::event::KeyCode::Esc => None,
        _ => None,
    }
}

fn draw_tui_editor(editor: &mut EditorModel, error: &str, header: &str) -> Result<ViewportSize> {
    let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
    let viewport = ViewportSize::new((rows as usize).saturating_sub(3).max(1), cols as usize);
    editor.ensure_visible(viewport);

    let mut stdout = io::stdout();
    crossterm::queue!(
        stdout,
        crossterm::terminal::Clear(crossterm::terminal::ClearType::All),
        crossterm::cursor::MoveTo(0, 0),
        crossterm::style::Print(format!("{header}: Ctrl+S save, Esc cancel"))
    )?;
    crossterm::queue!(stdout, crossterm::cursor::MoveTo(0, 1))?;
    if !error.is_empty() {
        crossterm::queue!(
            stdout,
            crossterm::style::SetForegroundColor(crossterm::style::Color::DarkRed),
            crossterm::style::Print(error),
            crossterm::style::ResetColor
        )?;
    }

    for row in 0..viewport.rows {
        let line_index = editor.row_offset + row;
        crossterm::queue!(stdout, crossterm::cursor::MoveTo(0, (row + 2) as u16))?;
        if editor.lines.get(line_index).is_some() {
            queue_editor_line(&mut stdout, editor, line_index, (row + 2) as u16, viewport)?;
        }
    }

    let footer_row = rows.saturating_sub(1);
    crossterm::queue!(
        stdout,
        crossterm::cursor::MoveTo(0, footer_row),
        crossterm::style::Print(format!(
            "Ctrl+S Save | Esc Cancel | {}",
            editor.line_column_label()
        ))
    )?;

    let caret_display_col =
        display_width_to_char_col(&editor.lines[editor.caret_line], editor.caret_col);
    let cursor_col = caret_display_col.saturating_sub(editor.col_offset) as u16;
    let cursor_row = (editor.caret_line.saturating_sub(editor.row_offset) + 2) as u16;
    crossterm::queue!(stdout, crossterm::cursor::MoveTo(cursor_col, cursor_row))?;
    stdout.flush()?;
    Ok(viewport)
}

fn queue_editor_line<W: Write>(
    stdout: &mut W,
    editor: &EditorModel,
    line_index: usize,
    screen_row: u16,
    viewport: ViewportSize,
) -> Result<()> {
    let line = &editor.lines[line_index];
    let visible_end = editor.col_offset.saturating_add(viewport.cols);
    let selection = editor.selection.map(EditorSelection::ordered);
    let mut cell = 0;
    for (column, ch) in line.chars().enumerate() {
        let ch_width = char_display_width(ch);
        let next = cell + ch_width;
        if next <= editor.col_offset {
            cell = next;
            continue;
        }
        if cell >= visible_end {
            break;
        }
        let selected = selection.is_some_and(|(start, end)| {
            let point = EditorPoint::new(line_index, column);
            point >= start && point < end
        });
        let rendered = if ch == '\t' {
            let visible_start = cell.max(editor.col_offset);
            let visible_stop = next.min(visible_end);
            " ".repeat(visible_stop.saturating_sub(visible_start))
        } else {
            ch.to_string()
        };
        if selected {
            crossterm::queue!(
                stdout,
                crossterm::style::SetAttribute(crossterm::style::Attribute::Reverse),
                crossterm::style::Print(rendered),
                crossterm::style::SetAttribute(crossterm::style::Attribute::NoReverse)
            )?;
        } else {
            crossterm::queue!(stdout, crossterm::style::Print(rendered))?;
        }
        cell = next;
    }

    let line_end = EditorPoint::new(line_index, line.chars().count());
    let newline_selected = line_index + 1 < editor.lines.len()
        && selection.is_some_and(|(start, end)| line_end >= start && line_end < end);
    let newline_cell = cell.saturating_sub(editor.col_offset);
    if newline_selected && newline_cell < viewport.cols {
        crossterm::queue!(
            stdout,
            crossterm::cursor::MoveTo(newline_cell as u16, screen_row),
            crossterm::style::SetAttribute(crossterm::style::Attribute::Reverse),
            crossterm::style::Print(' '),
            crossterm::style::SetAttribute(crossterm::style::Attribute::NoReverse)
        )?;
    }
    Ok(())
}

fn tui_read_confirmation(
    expected: &str,
    lines: &[String],
    clipboard: &mut dyn ClipboardAccess,
) -> Result<()> {
    let mut input = String::new();
    let mut message = String::new();
    let mut selection = None;
    let mut mouse_gesture: Option<MouseGesture> = None;
    let mut screen = draw_tui_confirmation(lines, expected, &input, &message, None)?;
    loop {
        let redraw = match read_tui_event()? {
            crossterm::event::Event::Key(key) if is_tui_input_key(&key) => {
                if is_copy_shortcut(&key) {
                    if let Err(copy_error) = copy_screen_selection(&screen, selection, clipboard) {
                        message = format!("clipboard copy failed: {copy_error:#}");
                        true
                    } else {
                        false
                    }
                } else if is_paste_shortcut(&key) {
                    false
                } else {
                    selection = None;
                    match key.code {
                        crossterm::event::KeyCode::Enter => {
                            if input.trim() == expected {
                                return Ok(());
                            }
                            bail!("confirmation did not match");
                        }
                        crossterm::event::KeyCode::Esc => {
                            bail!("confirmation did not match")
                        }
                        crossterm::event::KeyCode::Backspace => {
                            input.pop();
                            true
                        }
                        crossterm::event::KeyCode::Char(ch) => {
                            input.push(ch);
                            true
                        }
                        _ => false,
                    }
                }
            }
            crossterm::event::Event::Mouse(mouse) => {
                let is_left_gesture = matches!(
                    mouse.kind,
                    crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
                        | crossterm::event::MouseEventKind::Drag(
                            crossterm::event::MouseButton::Left
                        )
                        | crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left)
                );
                update_modal_screen_selection(mouse, &mut selection, &mut mouse_gesture);
                is_left_gesture
            }
            crossterm::event::Event::Resize(_, _) => {
                selection = None;
                mouse_gesture = None;
                true
            }
            _ => false,
        };
        if redraw {
            screen = draw_tui_confirmation(lines, expected, &input, &message, selection.as_ref())?;
        }
    }
}

fn draw_tui_confirmation(
    lines: &[String],
    expected: &str,
    input: &str,
    message: &str,
    selection: Option<&ScreenSelection>,
) -> Result<RenderedScreen> {
    let mut stdout = io::stdout();
    let mut row = 0_u16;
    let mut rendered_lines = lines.to_vec();
    rendered_lines.push(String::new());
    rendered_lines.push(message.to_string());
    rendered_lines.push(format!("type `{expected}` to confirm: {input}"));
    crossterm::queue!(
        stdout,
        crossterm::terminal::Clear(crossterm::terminal::ClearType::All),
        crossterm::cursor::MoveTo(0, 0)
    )?;
    for (index, line) in rendered_lines.iter().enumerate() {
        if index == lines.len() + 1 && !line.is_empty() {
            crossterm::queue!(
                stdout,
                crossterm::cursor::MoveTo(0, row),
                crossterm::style::SetForegroundColor(crossterm::style::Color::DarkRed),
                crossterm::style::Print(line),
                crossterm::style::ResetColor
            )?;
            row = row.saturating_add(1);
        } else {
            write_tui_plain_line(&mut stdout, &mut row, line)?;
        }
    }
    let width = crossterm::terminal::size()?.0;
    let screen = RenderedScreen::from_logical_lines(&rendered_lines, width);
    if let Some(selection) = selection {
        queue_screen_selection(&mut stdout, &screen, *selection)?;
    }
    stdout.flush()?;
    Ok(screen)
}

/// `ls` lists Topics and Literature Cards at ROOT, and otherwise the whole
/// tree that holds the Pointer, root first.
fn cards_for_list(
    conn: &Connection,
    pointer: &Pointer,
    workspace: Workspace,
) -> Result<(String, Vec<Card>)> {
    let cards = load_cards(conn)?;
    match pointer {
        Pointer::Root => {
            let listed = cards
                .into_iter()
                .filter(|card| card.workspace == workspace && (card.is_topic || card.is_lit))
                .collect::<Vec<_>>();
            Ok((
                format!(
                    "{} workspace topics and literature: {}",
                    workspace.id(),
                    listed.len()
                ),
                listed,
            ))
        }
        Pointer::Station(id) => {
            let (heading, addresses) = station::listing(conn, id)?;
            let listed = addresses
                .iter()
                .filter_map(|address| load_card(conn, address).ok())
                .collect::<Vec<_>>();
            Ok((heading, listed))
        }
        Pointer::Card(target) => {
            let current = load_card(conn, target)?;
            if coord::is_handle(&current.address)
                && let Some(home) = coord::home_tree_of_address(conn, &current.address)?
                && home.role == coord::TreeRole::Connection
            {
                let mut stmt = conn.prepare_cached(
                    "SELECT i.card_row FROM card_identity AS i
                     JOIN coordinates AS c ON c.coord_id = i.filing_coord_id
                     WHERE c.tree_id = ?1 AND i.status = 'live'",
                )?;
                let rows = stmt.query_map([&home.tree_id], |row| row.get::<_, i64>(0))?;
                let members = rows.collect::<rusqlite::Result<std::collections::BTreeSet<_>>>()?;
                let mut listed = cards
                    .into_iter()
                    .filter(|card| members.contains(&card.row_id))
                    .collect::<Vec<_>>();
                let tree = home.handle();
                listed.sort_by_key(|card| card.address != tree);
                return Ok((
                    format!("Connection tree {tree}/0: {} cards", listed.len()),
                    listed,
                ));
            }
            let tree = tree_id(&current.address);
            let kind = match crate::coord::TreeRole::of_address(tree) {
                crate::coord::TreeRole::Connection => "Connection tree",
                crate::coord::TreeRole::Literature => "Literature tree",
                crate::coord::TreeRole::Topic => "Topic tree",
            };
            let listed = cards
                .into_iter()
                .filter(|card| is_tree_member(&card.address, tree))
                .collect::<Vec<_>>();
            Ok((
                format!("{kind} {}: {} cards", tree_root_address(tree), listed.len()),
                listed,
            ))
        }
    }
}

fn line_select_literature_edit_part<R: BufRead>(input: &mut R) -> Result<EditPart> {
    loop {
        println!("edit literature card:");
        println!("  1. metadata");
        println!("  2. main text");
        println!("select edit:");
        let mut choice = String::new();
        if input.read_line(&mut choice)? == 0 {
            bail!("edit selection canceled");
        }
        match choice.trim_end_matches(['\r', '\n']) {
            "1" => return Ok(EditPart::Metadata),
            "2" => return Ok(EditPart::Text),
            _ => println!("invalid edit option"),
        }
    }
}

fn print_view(root: &Path, state: &SessionState) -> Result<()> {
    let conn = open_existing_db(root)?;
    let lifecycle = link_lifecycle(&conn)?;
    for line in view_lines(&conn, state.pointer(), state.workspace())? {
        println!("{}", rendered_view_text(&line, &lifecycle));
    }
    Ok(())
}

fn side_successors(conn: &Connection, parent: &str) -> Result<Vec<String>> {
    let mut by_label = BTreeMap::new();
    for card in load_cards(conn)? {
        if let Some(label) = immediate_side_label(&card.address, parent) {
            by_label
                .entry(side_label_to_number(&label))
                .or_insert(card.address);
        }
    }
    Ok(by_label.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_require_an_existing_archive() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        let state = SessionState::root();

        assert!(print_view(root, &state).is_err());
        assert!(!db_path(root).exists());
        assert!(draw_tui(root, &state, &TuiView::default(), "", None).is_err());
        assert!(!db_path(root).exists());
    }

    #[test]
    fn short_tui_keeps_the_command_row_when_a_status_wraps() {
        let lifecycle = rendering_lifecycle();
        let view = TuiView {
            message: StatusMessage::Error("an error long enough to fill three rows".to_string()),
            ..TuiView::default()
        };
        let content = [ViewLine::Plain("Card text".to_string())];
        for reported_height in 0..=5 {
            let height = usize::from(reported_height.max(1));
            let (frame, cursor) = layout_tui(&content, &lifecycle, &view, "long input", (4, reported_height));
            assert_eq!(frame.screen.rows.len(), height);
            assert_eq!(usize::from(cursor.row), height - 1);
            assert_eq!(frame.content_rows, height.saturating_sub(4));
            assert_eq!(frame.screen.rows[height - 1].glyphs[0].ch, '>');
        }
    }

    #[test]
    fn session_admission_rechecks_readiness_before_recording_the_pid() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let refused = admit_registration(root, |root| {
            assert!(try_hold_registration(root)?.is_none());
            require_ready_service(root)
        });
        let error = refused.err().expect("the service is down");
        assert_eq!(error.to_string(), "service is not up");
        assert!(!sessions_path(root).exists());
    }

    #[test]
    fn sessions_that_register_at_the_same_moment_all_stay_registered() {
        let root = tempfile::tempdir().unwrap();
        // A slow liveness check widens the window between read and write.
        let alive = |_pid: u32| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            Ok(true)
        };
        let threads = (1..=12u32)
            .map(|pid| {
                let root = root.path().to_path_buf();
                std::thread::spawn(move || {
                    update_session_pids(&root, alive, |active| active.push(pid)).unwrap();
                })
            })
            .collect::<Vec<_>>();
        for thread in threads {
            thread.join().unwrap();
        }
        let mut registered = read_session_pids(root.path()).unwrap();
        registered.sort_unstable();
        assert_eq!(registered, (1..=12).collect::<Vec<_>>());
    }

    #[test]
    fn prune_preserves_the_session_file_when_a_pid_probe_fails() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let path = sessions_path(root);
        let original = b"41\n42\n";
        fs::write(&path, original).unwrap();
        let registration = hold_registration(root).unwrap();

        let error = registration
            .prune_with(|pid| match pid {
                41 => Ok(false),
                42 => Err(io::Error::new(io::ErrorKind::PermissionDenied, "probe failed")),
                _ => panic!("unexpected PID {pid}"),
            })
            .unwrap_err();
        assert!(error.to_string().contains("Session PID 42"));
        assert_eq!(fs::read(&path).unwrap().as_slice(), original);

        assert_eq!(registration.prune_with(|pid| Ok(pid == 42)).unwrap(), vec![42]);
        assert_eq!(fs::read_to_string(&path).unwrap(), "42");
    }

    #[test]
    fn prune_distinguishes_a_missing_session_file_from_an_unreadable_one() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let path = sessions_path(root);
        let registration = hold_registration(root).unwrap();
        assert!(registration.prune().unwrap().is_empty());

        let unreadable = [0xff];
        fs::write(&path, unreadable).unwrap();
        assert!(registration.prune().is_err());
        assert_eq!(fs::read(&path).unwrap().as_slice(), &unreadable);
    }

    /// R231/S08-AC01: a Card can carry both marks at once, and each mark is read from that Card's own
    /// row: a member of one Locked tree that another Locked tree links from outside is both.
    #[test]
    fn the_title_row_marks_a_card_that_is_both_locked_and_pinned() {
        let temp = tempfile::tempdir().expect("temp dir");
        crate::initialize_database(temp.path()).expect("initialize database");
        let mut conn = crate::open_db(temp.path()).expect("open database");
        let text = |title: &str, body: &str| crate::compose_card_text(title, body, "");
        let frozen = crate::create_topic(&mut conn, crate::Workspace::Human, &text("Frozen", "frozen"))
            .expect("frozen topic")
            .0;
        let inner = format!("{}/1", crate::tree_id(&frozen));
        crate::insert_card(
            &mut conn,
            &inner,
            false,
            crate::Workspace::Human,
            crate::CardType::Idea,
            None,
            &text("Inner", "inner body"),
        )
        .expect("inner card");
        let linker_root =
            crate::create_topic(&mut conn, crate::Workspace::Human, &text("Linker", "linker"))
                .expect("linker topic")
                .0;
        let linker = format!("{}/1", crate::tree_id(&linker_root));
        crate::insert_card(
            &mut conn,
            &linker,
            false,
            crate::Workspace::Human,
            crate::CardType::Idea,
            None,
            &text("Linker card", &format!("links [[{inner}]]")),
        )
        .expect("linker card");
        for root in [&frozen, &linker_root] {
            let plan = crate::tree_lock::plan(&conn, root, None).expect("plan");
            let tx = conn.transaction().expect("transaction");
            crate::tree_lock::lock_tx(&tx, &plan).expect("lock");
            tx.commit().expect("commit");
        }
        let card = crate::load_card(&conn, &inner).expect("inner card");
        assert_eq!(card_marks(&conn, card.row_id).expect("marks"), " [locked] [pinned]");
        let member_only = crate::load_card(&conn, &frozen).expect("frozen root");
        assert_eq!(card_marks(&conn, member_only.row_id).expect("marks"), " [locked]");
        // A Card in no promise carries no mark at all, so navigation clears both.
        let loose_root = crate::create_topic(
            &mut conn,
            crate::Workspace::Human,
            &text("Loose", "loose"),
        )
        .expect("loose topic")
        .0;
        let loose = crate::load_card(&conn, &loose_root).expect("loose root");
        assert_eq!(card_marks(&conn, loose.row_id).expect("marks"), "");
    }

    #[test]
    fn scripted_tui_and_line_adapters_present_shared_results_differently() {
        let result = CommandResult::Stats(command::Stats {
            total: 4,
            topics: 1,
            regular: 2,
            literature: 1,
        });

        assert_eq!(
            line_result_lines(result.clone()),
            ["total: 4", "topics: 1", "regular: 2", "literature: 1",]
        );
        let mut view = TuiView {
            message: StatusMessage::Info("old status".to_string()),
            ..TuiView::default()
        };
        present_tui_result(result, &mut view);
        assert_eq!(
            view.message,
            StatusMessage::Info("total: 4 | topics: 1 | regular: 2 | literature: 1".to_string())
        );

        present_tui_result(CommandResult::Navigated, &mut view);
        assert_eq!(view.message, StatusMessage::None);
        view.message = StatusMessage::Info("kept".to_string());
        present_tui_result(CommandResult::Noop, &mut view);
        assert_eq!(view.message, StatusMessage::Info("kept".to_string()));
    }

    #[test]
    fn list_results_open_a_clickable_panel_that_navigation_closes() {
        let listing = CommandResult::List(command::Listing {
            heading: "Literature tree Smith2024: 2 cards".to_string(),
            cards: vec![
                command::CardSummary {
                    address: "Smith2024".to_string(),
                    bookmark: None,
                    title: "Work".to_string(),
                },
                command::CardSummary {
                    address: "Smith2024/1".to_string(),
                    bookmark: None,
                    title: "Note".to_string(),
                },
            ],
        });

        assert_eq!(
            line_result_lines(listing.clone()),
            [
                "Literature tree Smith2024: 2 cards",
                "Smith2024 Work",
                "Smith2024/1 Note",
            ]
        );
        let mut view = TuiView {
            scroll: 4,
            ..TuiView::default()
        };
        present_tui_result(listing, &mut view);
        assert_eq!(view.scroll, 0);
        assert_eq!(
            view.panel.as_deref().map(|panel| panel[2].clone()),
            Some(ViewLine::Entry {
                address: "Smith2024/1".to_string(),
                rest: " Note".to_string(),
                bookmark: None,
            })
        );

        present_tui_result(CommandResult::Navigated, &mut view);
        assert!(view.panel.is_none());
    }

    #[test]
    fn empty_broken_link_results_are_a_message_not_a_panel() {
        let mut view = TuiView::default();
        present_tui_result(CommandResult::BrokenLinks(Vec::new()), &mut view);
        assert!(view.panel.is_none());
        assert_eq!(
            view.message,
            StatusMessage::Info("no broken links".to_string())
        );
        assert_eq!(
            line_result_lines(CommandResult::BrokenLinks(Vec::new())),
            ["no broken links"]
        );
    }

    #[test]
    fn frame_scrolling_pages_within_content_bounds() {
        let frame = TuiFrame {
            links: Vec::new(),
            screen: RenderedScreen::default(),
            scroll: 0,
            visible_lines: 10,
            total_lines: 25,
            content_rows: 10,
        };
        assert_eq!(frame.scrolled_down(), 9);
        assert_eq!(frame.scrolled_up(), 0);
        assert_eq!(frame.scrolled_by(3), 3);

        let near_end = TuiFrame { scroll: 9, ..frame };
        assert_eq!(near_end.scrolled_down(), 15, "the final page stays full");

        let at_end = TuiFrame {
            scroll: 15,
            visible_lines: 10,
            ..near_end
        };
        assert_eq!(
            at_end.scrolled_down(),
            15,
            "no scrolling past the last line"
        );
        assert_eq!(at_end.scrolled_up(), 6, "PageUp moves a full screen back");

        let wrapped = TuiFrame {
            scroll: 15,
            visible_lines: 4,
            ..at_end
        };
        assert_eq!(wrapped.scrolled_down(), 16, "wrapped tails stay reachable");
    }

    #[test]
    fn long_command_bar_input_keeps_its_tail_on_one_row() {
        assert_eq!(command_bar_text("go 0/1", 80), "> go 0/1");
        let long = format!("go {}", "x".repeat(100));
        let rendered = command_bar_text(&long, 20);
        assert_eq!(rendered, format!("> ...{}", "x".repeat(14)));
        assert!(tui_text_width(&rendered) < 20);
    }

    #[test]
    fn panel_entries_keep_their_address_spans_in_display_cells() {
        let screen = screen_of(&ViewLine::entry("0/1", "Long title"), 80);

        assert_eq!(screen.row_texts(), ["0/1 Long title"]);
        assert_eq!(
            screen.links,
            [LinkSpan {
                row: 0,
                start: 0,
                end: 3,
                target: "0/1".to_string(),
            }]
        );
    }

    #[test]
    fn tui_key_filter_ignores_release_events() {
        use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};

        let mut key = KeyEvent {
            code: KeyCode::Char('z'),
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        };
        assert!(is_tui_input_key(&key));

        key.kind = KeyEventKind::Repeat;
        assert!(is_tui_input_key(&key));

        key.kind = KeyEventKind::Release;
        assert!(!is_tui_input_key(&key));
    }

    #[test]
    fn ctrl_shift_c_is_copy_but_not_plain_ctrl_c() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let copy = KeyEvent::new(
            KeyCode::Char('C'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        );
        let cancel = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);

        assert!(is_copy_shortcut(&copy));
        assert!(!is_plain_ctrl_c(&copy));
        assert!(!is_copy_shortcut(&cancel));
        assert!(is_plain_ctrl_c(&cancel));
    }

    #[test]
    fn only_ctrl_shift_v_is_the_session_paste_shortcut() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        assert!(is_paste_shortcut(&KeyEvent::new(
            KeyCode::Char('V'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        )));
        assert!(!is_paste_shortcut(&KeyEvent::new(
            KeyCode::Char('v'),
            KeyModifiers::CONTROL,
        )));
    }

    #[test]
    fn link_target_hit_testing_uses_half_open_spans() {
        let links = vec![LinkSpan {
            row: 2,
            start: 5,
            end: 12,
            target: "0/1|a".to_string(),
        }];

        assert_eq!(link_target_at(&links, 2, 4), None);
        assert_eq!(link_target_at(&links, 2, 5), Some("0/1|a"));
        assert_eq!(link_target_at(&links, 2, 11), Some("0/1|a"));
        assert_eq!(link_target_at(&links, 2, 12), None);
        assert_eq!(link_target_at(&links, 3, 6), None);
    }

    #[test]
    fn rendered_screen_selection_preserves_hard_lines_and_joins_soft_wraps() {
        let screen =
            RenderedScreen::from_logical_lines(&["ab中c".to_string(), "d\t".to_string()], 4);
        let selection = ScreenSelection {
            anchor: ScreenPosition { row: 0, column: 0 },
            active: ScreenPosition {
                row: 3,
                column: u16::MAX,
            },
        };

        assert_eq!(screen.selected_text(selection), "ab中c\nd    ");
        assert_eq!(
            screen.selected_text(ScreenSelection {
                anchor: selection.active,
                active: selection.anchor,
            }),
            "ab中c\nd    "
        );
    }

    #[test]
    fn copying_a_rendered_selection_writes_exact_text_to_the_clipboard() {
        #[derive(Default)]
        struct RecordingClipboard {
            text: Option<String>,
        }

        impl ClipboardAccess for RecordingClipboard {
            fn get_text(&mut self) -> Result<String> {
                unreachable!("copy must not read the clipboard")
            }

            fn set_text(&mut self, text: &str) -> Result<()> {
                self.text = Some(text.to_string());
                Ok(())
            }
        }

        let screen = RenderedScreen::from_logical_lines(&["ab中c".to_string()], 80);
        let selection = ScreenSelection {
            anchor: ScreenPosition { row: 0, column: 1 },
            active: ScreenPosition { row: 0, column: 3 },
        };
        let mut clipboard = RecordingClipboard::default();

        copy_screen_selection(&screen, Some(selection), &mut clipboard).unwrap();

        assert_eq!(clipboard.text.as_deref(), Some("b中"));
    }

    #[test]
    fn screen_copy_failure_preserves_the_selection() {
        struct FailingClipboard;

        impl ClipboardAccess for FailingClipboard {
            fn get_text(&mut self) -> Result<String> {
                unreachable!("copy must not read the clipboard")
            }

            fn set_text(&mut self, _text: &str) -> Result<()> {
                Err(anyhow::anyhow!("clipboard unavailable"))
            }
        }

        let screen = RenderedScreen::from_logical_lines(&["ROOT".to_string()], 80);
        let selection = ScreenSelection {
            anchor: ScreenPosition { row: 0, column: 0 },
            active: ScreenPosition { row: 0, column: 3 },
        };

        assert!(copy_screen_selection(&screen, Some(selection), &mut FailingClipboard).is_err());
        assert_eq!(screen.selected_text(selection), "ROOT");
    }

    #[test]
    fn command_bar_clipboard_text_flattens_line_breaks_and_tabs() {
        assert_eq!(
            normalize_command_bar_clipboard("one\r\ntwo\rthree\nfour\tfive").unwrap(),
            "one two three four five"
        );
    }

    #[test]
    fn invalid_command_bar_clipboard_text_is_rejected_atomically() {
        struct StaticClipboard;

        impl ClipboardAccess for StaticClipboard {
            fn get_text(&mut self) -> Result<String> {
                Ok("safe\u{1b}unsafe".to_string())
            }

            fn set_text(&mut self, _text: &str) -> Result<()> {
                unreachable!("paste must not write the clipboard")
            }
        }

        let mut command = "existing".to_string();
        let error = paste_command_bar(&mut command, &mut StaticClipboard).unwrap_err();

        assert_eq!(command, "existing");
        assert!(error.to_string().contains("unsupported control character"));
    }

    #[test]
    fn clipboard_read_failure_preserves_command_and_editor_state() {
        struct FailingClipboard;

        impl ClipboardAccess for FailingClipboard {
            fn get_text(&mut self) -> Result<String> {
                Err(anyhow::anyhow!("clipboard unavailable"))
            }

            fn set_text(&mut self, _text: &str) -> Result<()> {
                unreachable!("paste must not write the clipboard")
            }
        }

        let mut command = "existing".to_string();
        assert!(paste_command_bar(&mut command, &mut FailingClipboard).is_err());
        assert_eq!(command, "existing");

        let viewport = ViewportSize::new(1, 3);
        let mut editor = EditorModel::new("abcdef\nsecond");
        editor.select(EditorPoint::new(0, 2), EditorPoint::new(1, 3), viewport);
        let before = (
            editor.text(),
            editor.selected_text(),
            editor.position(),
            editor.viewport_offsets(),
        );

        assert!(paste_editor(&mut editor, viewport, &mut FailingClipboard).is_err());
        assert_eq!(
            (
                editor.text(),
                editor.selected_text(),
                editor.position(),
                editor.viewport_offsets(),
            ),
            before
        );
    }

    #[test]
    fn editor_clipboard_normalizes_newlines_and_preserves_tabs_and_spaces() {
        assert_eq!(
            normalize_editor_clipboard("中  \r\n\rnext\t \n").unwrap(),
            "中  \n\nnext\t \n"
        );
    }

    #[test]
    fn tui_keys_translate_to_editor_intents() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        assert_eq!(
            editor_intent_from_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)),
            Some(EditorIntent::Save)
        );
        assert_eq!(
            editor_intent_from_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Some(EditorIntent::Cancel)
        );
        assert_eq!(
            editor_intent_from_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            Some(EditorIntent::Cancel)
        );
        assert_eq!(
            editor_intent_from_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)),
            Some(EditorIntent::Edit(EditorAction::MoveLeft))
        );
    }

    #[test]
    fn editor_model_counts_chinese_characters_and_preserves_vertical_column() {
        let mut editor = EditorModel::new("你好abc\n短\nabcdef");

        editor.apply(EditorAction::End, ViewportSize::new(10, 20));
        assert_eq!(editor.position(), EditorPosition::new(1, 6));

        editor.apply(EditorAction::MoveDown, ViewportSize::new(10, 20));
        assert_eq!(editor.position(), EditorPosition::new(2, 2));

        editor.apply(EditorAction::MoveDown, ViewportSize::new(10, 20));
        assert_eq!(editor.position(), EditorPosition::new(3, 6));
    }

    #[test]
    fn editor_model_edits_text_at_caret_and_preserves_blank_lines() {
        let mut editor = EditorModel::new("abc\r\ndef\n");
        let viewport = ViewportSize::new(10, 20);

        editor.apply(EditorAction::MoveRight, viewport);
        editor.apply(EditorAction::Insert('中'), viewport);
        editor.apply(EditorAction::Enter, viewport);
        editor.apply(EditorAction::Insert('\t'), viewport);
        editor.apply(EditorAction::End, viewport);
        editor.apply(EditorAction::Delete, viewport);
        editor.apply(EditorAction::Backspace, viewport);

        assert_eq!(editor.text(), "a中\n\tbdef\n");
        assert_eq!(editor.position(), EditorPosition::new(2, 3));
    }

    #[test]
    fn editor_model_preserves_trailing_spaces_tabs_and_normalized_newlines() {
        let mut editor = EditorModel::new("one  \r\ntwo\t\r\n");
        let viewport = ViewportSize::new(10, 20);

        assert_eq!(editor.text(), "one  \ntwo\t\n");

        editor.apply(EditorAction::End, viewport);
        editor.apply(EditorAction::MoveDown, viewport);
        editor.apply(EditorAction::End, viewport);
        editor.apply(EditorAction::Delete, viewport);
        assert_eq!(editor.text(), "one  \ntwo\t");
    }

    #[test]
    fn editor_logical_selection_extracts_exact_multiline_unicode_and_tabs() {
        let mut editor = EditorModel::new("a中b\nc\td\n终");
        let viewport = ViewportSize::new(10, 20);

        editor.select(EditorPoint::new(0, 1), EditorPoint::new(2, 1), viewport);
        assert_eq!(editor.selected_text().as_deref(), Some("中b\nc\td\n终"));

        editor.select(EditorPoint::new(2, 1), EditorPoint::new(0, 1), viewport);
        assert_eq!(editor.selected_text().as_deref(), Some("中b\nc\td\n终"));
    }

    #[test]
    fn editor_movement_clears_selection_and_moves_from_drag_endpoint() {
        let mut editor = EditorModel::new("abcdef");
        let viewport = ViewportSize::new(10, 20);
        editor.select(EditorPoint::new(0, 1), EditorPoint::new(0, 4), viewport);

        editor.apply(EditorAction::MoveLeft, viewport);

        assert_eq!(editor.position(), EditorPosition::new(1, 4));
        assert_eq!(editor.selected_text(), None);
    }

    #[test]
    fn editor_mouse_cell_maps_wide_characters_tabs_and_line_end() {
        let editor = EditorModel::new("a中\tb");

        assert_eq!(editor.point_for_viewport_cell(0, 0), EditorPoint::new(0, 0));
        assert_eq!(editor.point_for_viewport_cell(0, 1), EditorPoint::new(0, 1));
        assert_eq!(editor.point_for_viewport_cell(0, 2), EditorPoint::new(0, 1));
        assert_eq!(editor.point_for_viewport_cell(0, 4), EditorPoint::new(0, 2));
        assert_eq!(
            editor.point_for_viewport_cell(0, 99),
            EditorPoint::new(0, 4)
        );
    }

    #[test]
    fn editor_mouse_drag_is_direction_independent() {
        let viewport = ViewportSize::new(10, 20);
        let low = EditorPoint::new(0, 1);
        let high = EditorPoint::new(0, 4);

        let mut forward = EditorModel::new("abcdef");
        let (anchor, active) = editor_drag_selection_points(&forward, low, high);
        forward.select(anchor, active, viewport);

        let mut backward = EditorModel::new("abcdef");
        let (anchor, active) = editor_drag_selection_points(&backward, high, low);
        backward.select(anchor, active, viewport);

        assert_eq!(forward.selected_text().as_deref(), Some("bcde"));
        assert_eq!(backward.selected_text(), forward.selected_text());
    }

    #[test]
    fn copying_editor_selection_writes_exact_logical_text() {
        #[derive(Default)]
        struct RecordingClipboard(Option<String>);

        impl ClipboardAccess for RecordingClipboard {
            fn get_text(&mut self) -> Result<String> {
                unreachable!("copy must not read the clipboard")
            }

            fn set_text(&mut self, text: &str) -> Result<()> {
                self.0 = Some(text.to_string());
                Ok(())
            }
        }

        let viewport = ViewportSize::new(10, 20);
        let mut editor = EditorModel::new("a中\tb\nnext");
        editor.select(EditorPoint::new(0, 1), EditorPoint::new(1, 2), viewport);
        let mut clipboard = RecordingClipboard::default();

        copy_editor_selection(&editor, &mut clipboard).unwrap();

        assert_eq!(clipboard.0.as_deref(), Some("中\tb\nne"));
        assert_eq!(editor.selected_text().as_deref(), Some("中\tb\nne"));
    }

    #[test]
    fn typing_replaces_selection_and_leaves_caret_at_former_start() {
        let viewport = ViewportSize::new(10, 20);
        let mut editor = EditorModel::new("abc\ndef");
        editor.select(EditorPoint::new(0, 1), EditorPoint::new(1, 2), viewport);

        editor.apply(EditorAction::Insert('X'), viewport);

        assert_eq!(editor.text(), "aXf");
        assert_eq!(editor.position(), EditorPosition::new(1, 2));
        assert_eq!(editor.selected_text(), None);
    }

    #[test]
    fn editor_paste_replaces_selection_with_normalized_multiline_text() {
        struct StaticClipboard;

        impl ClipboardAccess for StaticClipboard {
            fn get_text(&mut self) -> Result<String> {
                Ok("中\r\n\t ".to_string())
            }

            fn set_text(&mut self, _text: &str) -> Result<()> {
                unreachable!("paste must not write the clipboard")
            }
        }

        let viewport = ViewportSize::new(10, 20);
        let mut editor = EditorModel::new("abc\ndef");
        editor.select(EditorPoint::new(0, 1), EditorPoint::new(1, 2), viewport);

        paste_editor(&mut editor, viewport, &mut StaticClipboard).unwrap();

        assert_eq!(editor.text(), "a中\n\t f");
        assert_eq!(editor.position(), EditorPosition::new(1, 2));
        assert_eq!(editor.selected_text(), None);
    }

    #[test]
    fn editor_selection_handles_tab_enter_backspace_and_delete() {
        let viewport = ViewportSize::new(10, 20);
        for (action, expected) in [
            (EditorAction::Insert('\t'), "a\tf"),
            (EditorAction::Enter, "a\nf"),
            (EditorAction::Backspace, "af"),
            (EditorAction::Delete, "af"),
        ] {
            let mut editor = EditorModel::new("abc\ndef");
            editor.select(EditorPoint::new(0, 1), EditorPoint::new(1, 2), viewport);

            editor.apply(action, viewport);

            assert_eq!(editor.text(), expected);
            assert_eq!(editor.position(), EditorPosition::new(1, 2));
            assert_eq!(editor.selected_text(), None);
        }
    }

    #[test]
    fn invalid_editor_paste_preserves_buffer_selection_caret_and_viewport() {
        struct InvalidClipboard;

        impl ClipboardAccess for InvalidClipboard {
            fn get_text(&mut self) -> Result<String> {
                Ok("unsafe\u{7}".to_string())
            }

            fn set_text(&mut self, _text: &str) -> Result<()> {
                unreachable!("paste must not write the clipboard")
            }
        }

        let viewport = ViewportSize::new(1, 3);
        let mut editor = EditorModel::new("abcdef\nsecond");
        editor.select(EditorPoint::new(0, 2), EditorPoint::new(1, 3), viewport);
        let before = (
            editor.text(),
            editor.selected_text(),
            editor.position(),
            editor.viewport_offsets(),
        );

        assert!(paste_editor(&mut editor, viewport, &mut InvalidClipboard).is_err());

        assert_eq!(
            (
                editor.text(),
                editor.selected_text(),
                editor.position(),
                editor.viewport_offsets(),
            ),
            before
        );
    }

    #[test]
    fn editor_paste_without_selection_inserts_at_caret() {
        struct StaticClipboard;

        impl ClipboardAccess for StaticClipboard {
            fn get_text(&mut self) -> Result<String> {
                Ok("中\nX".to_string())
            }

            fn set_text(&mut self, _text: &str) -> Result<()> {
                unreachable!("paste must not write the clipboard")
            }
        }

        let viewport = ViewportSize::new(10, 20);
        let mut editor = EditorModel::new("ab");
        editor.apply(EditorAction::MoveRight, viewport);

        paste_editor(&mut editor, viewport, &mut StaticClipboard).unwrap();

        assert_eq!(editor.text(), "a中\nXb");
        assert_eq!(editor.position(), EditorPosition::new(2, 2));
    }

    #[test]
    fn editor_model_tracks_display_cell_viewport_separately_from_character_columns() {
        let viewport = ViewportSize::new(2, 4);
        let mut editor = EditorModel::new("你好abc\n短\nlast");

        editor.apply(EditorAction::End, viewport);
        assert_eq!(editor.position(), EditorPosition::new(1, 6));
        assert_eq!(editor.viewport_offsets(), (0, 4));

        editor.apply(EditorAction::MoveDown, viewport);
        editor.apply(EditorAction::MoveDown, viewport);
        assert_eq!(editor.position(), EditorPosition::new(3, 5));
        assert_eq!(editor.viewport_offsets(), (1, 2));
    }

    #[test]
    fn editor_model_moves_home_left_and_up_across_lines() {
        let viewport = ViewportSize::new(10, 20);
        let mut editor = EditorModel::new("alpha\nbeta");

        editor.apply(EditorAction::MoveDown, viewport);
        editor.apply(EditorAction::End, viewport);
        assert_eq!(editor.position(), EditorPosition::new(2, 5));

        editor.apply(EditorAction::MoveLeft, viewport);
        assert_eq!(editor.position(), EditorPosition::new(2, 4));

        editor.apply(EditorAction::Home, viewport);
        assert_eq!(editor.position(), EditorPosition::new(2, 1));

        editor.apply(EditorAction::MoveUp, viewport);
        assert_eq!(editor.position(), EditorPosition::new(1, 1));
    }

    /// The Link lifecycle the rendering tests share: one valid Term head `0/1|a|a` and one
    /// ordinary Card `0/1` that is no Term head.
    fn rendering_lifecycle() -> link::LinkLifecycle {
        link::LinkLifecycle::from_cards(vec![
            link::CardSnapshot::term_head("0/1|a|a", "均衡", "## 释义\n\n双方都不改变策略。\n"),
            link::CardSnapshot::card("0/1", "Other", "body"),
        ])
    }

    fn screen_of(line: &ViewLine, width: u16) -> RenderedScreen {
        RenderedScreen::from_segments(&[segments_of(line, &rendering_lifecycle())], width)
    }

    fn screen_selection(anchor: (u16, u16), active: (u16, u16)) -> ScreenSelection {
        ScreenSelection {
            anchor: ScreenPosition {
                row: anchor.0,
                column: anchor.1,
            },
            active: ScreenPosition {
                row: active.0,
                column: active.1,
            },
        }
    }

    /// S15-AC01/R0474: a Term use reads as its authored label with its target recorded in the
    /// LinkSpan, while an ordinary Link keeps the macro it always showed.
    #[test]
    fn a_term_use_reads_as_its_label_and_records_its_target() {
        let screen = screen_of(
            &ViewLine::Linked("see [[均衡@0/1|a|a]] and [[0/1]]".to_string()),
            80,
        );

        assert_eq!(screen.row_texts(), ["see 均衡 and [[0/1]]"]);
        assert_eq!(
            screen.links,
            [
                LinkSpan {
                    row: 0,
                    start: 4,
                    end: 8,
                    target: "0/1|a|a".to_string(),
                },
                LinkSpan {
                    row: 0,
                    start: 13,
                    end: 20,
                    target: "0/1".to_string(),
                },
            ]
        );
        assert_eq!(screen.rows[0].glyphs[4].ink, Ink::Term);
        assert_eq!(screen.rows[0].glyphs[0].ink, Ink::Plain);
    }

    /// S15-AC01/R0475: a broken Term use keeps its word with the broken style and records no
    /// target, so a reader sees the term but cannot follow it.
    #[test]
    fn a_broken_term_use_keeps_its_label_but_no_target() {
        for line in ["see [[需求@0/9]]", "see [[需求@0/1]]"] {
            let screen = screen_of(&ViewLine::Linked(line.to_string()), 80);

            assert_eq!(screen.row_texts(), ["see 需求"]);
            assert!(screen.links.is_empty(), "{line}");
            assert_eq!(screen.rows[0].glyphs[4].ink, Ink::BrokenTerm, "{line}");
        }
    }

    /// S15-AC02/R0474: column advance and wrapping use the rendered label's display width, never
    /// the hidden macro bytes.
    #[test]
    fn a_term_labels_display_width_decides_the_wrap() {
        let line = ViewLine::Linked("一[[均衡@0/1|a|a]]二".to_string());
        let screen = screen_of(&line, 12);

        assert_eq!(screen.row_texts(), ["一均衡二"]);
        assert_eq!(
            screen.links,
            [LinkSpan {
                row: 0,
                start: 2,
                end: 6,
                target: "0/1|a|a".to_string(),
            }]
        );
        assert!(
            RenderedScreen::from_logical_lines(&[line.text()], 12)
                .rows
                .len()
                > 1,
            "the hidden address bytes alone would wrap this line"
        );
    }

    /// S15-AC02: a Term label wider than the screen keeps a followable LinkSpan on every row it
    /// covers, and mouse hit testing works on the later rows.
    #[test]
    fn a_wrapped_term_label_stays_followable_on_every_row() {
        let screen = screen_of(&ViewLine::Linked("[[均衡弹性@0/1|a|a]]".to_string()), 4);

        assert_eq!(screen.row_texts(), ["均衡", "弹性"]);
        assert_eq!(
            screen.links,
            [
                LinkSpan {
                    row: 0,
                    start: 0,
                    end: 4,
                    target: "0/1|a|a".to_string(),
                },
                LinkSpan {
                    row: 1,
                    start: 0,
                    end: 4,
                    target: "0/1|a|a".to_string(),
                },
            ]
        );
        assert_eq!(link_target_at(&screen.links, 1, 1), Some("0/1|a|a"));
    }

    /// S15-AC04: an ordinary Link keeps its macro and its half-open display spans, including one
    /// span split across a soft wrap.
    #[test]
    fn an_ordinary_link_keeps_its_macro_and_splits_its_span_across_rows() {
        let screen = screen_of(&ViewLine::Linked("一二三四[[0/1]]".to_string()), 10);

        assert_eq!(screen.row_texts(), ["一二三四[[", "0/1]]"]);
        assert_eq!(
            screen.links,
            [
                LinkSpan {
                    row: 0,
                    start: 8,
                    end: 10,
                    target: "0/1".to_string(),
                },
                LinkSpan {
                    row: 1,
                    start: 0,
                    end: 5,
                    target: "0/1".to_string(),
                },
            ]
        );
    }

    /// S15-AC03: a combining mark takes no column and copies with its base, so hidden address
    /// bytes can never shift a selection or a copied range.
    #[test]
    fn combining_marks_take_no_column_and_copy_with_their_base() {
        let screen = screen_of(
            &ViewLine::Linked("e\u{301} [[均衡@0/1|a|a]]".to_string()),
            6,
        );

        assert_eq!(screen.row_texts(), ["e\u{301} 均衡"]);
        assert_eq!(
            screen.links,
            [LinkSpan {
                row: 0,
                start: 2,
                end: 6,
                target: "0/1|a|a".to_string(),
            }]
        );
        assert_eq!(
            screen.selected_text(screen_selection((0, 0), (0, 5))),
            "e\u{301} 均衡"
        );
        assert_eq!(
            screen.selected_text(screen_selection((0, 2), (0, 5))),
            "均衡"
        );
    }

    /// S15-AC01: the drawn label uses the restrained term ink, dark cyan with the one underline
    /// every Link uses, and the hidden address never reaches the screen.
    #[test]
    fn the_drawn_term_label_uses_the_restrained_term_ink() {
        let screen = screen_of(&ViewLine::Linked("see [[均衡@0/1|a|a]]".to_string()), 80);
        let mut drawn = Vec::new();
        queue_screen_row(&mut drawn, 0, &screen.rows[0]).expect("draw the row");
        let drawn = String::from_utf8(drawn).expect("terminal bytes are UTF-8");

        assert!(drawn.contains("均衡"), "{drawn:?}");
        assert!(
            !drawn.contains("0/1|a|a"),
            "the target stays hidden: {drawn:?}"
        );
        assert!(
            drawn.contains("\u{1b}[4m"),
            "the term label keeps one underline: {drawn:?}"
        );
        // The colour mapping is asserted directly: a test terminal has no colour support, so
        // crossterm rightly writes no colour sequence here.
        assert_eq!(ink_color(Ink::Term), Some(TERM_INK));
        assert_eq!(
            ink_color(Ink::Term),
            Some(crossterm::style::Color::DarkCyan)
        );
        assert_eq!(ink_color(Ink::Link), Some(crossterm::style::Color::Blue));
        assert_eq!(
            ink_color(Ink::BrokenTerm),
            Some(crossterm::style::Color::DarkRed)
        );
        assert_eq!(ink_color(Ink::Plain), None);
        assert!(Ink::Term.is_underlined());
        assert!(Ink::Link.is_underlined());
        assert!(!Ink::Hint.is_underlined());
    }

    /// S15-AC02: only a first line taller than the whole content area is clipped, and it is
    /// clipped to the rows that fit, so it can never overlap the status and command rows.
    #[test]
    fn a_first_line_too_tall_for_the_screen_is_clipped_to_the_rows_that_fit() {
        let segments = segments_of(
            &ViewLine::Linked("[[均衡弹性@0/1|a|a]]".to_string()),
            &rendering_lifecycle(),
        );
        let mut builder = ScreenBuilder::new(4);

        assert!(builder.try_push_line(&segments, 1));
        assert_eq!(builder.rows.len(), 1);
        assert_eq!(
            builder.rows[0]
                .glyphs
                .iter()
                .map(|glyph| glyph.ch)
                .collect::<String>(),
            "均衡"
        );
        assert!(!builder.try_push_line(&[LineSegment::plain("next")], 0));
    }

    /// S15-AC01: the line Session reads the same label-only projection the TUI draws.
    #[test]
    fn the_line_session_reads_a_term_use_as_its_label() {
        let lifecycle = rendering_lifecycle();

        assert_eq!(
            rendered_view_text(
                &ViewLine::Linked("see [[均衡@0/1|a|a]] and [[0/1]]".to_string()),
                &lifecycle,
            ),
            "see 均衡 and [[0/1]]"
        );
        assert_eq!(
            rendered_view_text(
                &ViewLine::Linked("see [[需求@0/9]]".to_string()),
                &lifecycle
            ),
            "see 需求"
        );
    }
}
