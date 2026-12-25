use anyhow::{Context, Result, bail};
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(not(windows))]
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod archive;
mod artifact;
mod artifact_cli;
mod autostart;
mod batch;
mod card;
mod card_style;
mod card_type;
mod cited;
mod connection;
mod coord;
mod coord_lock;
mod dependencies;
mod dump;
mod entry;
mod export;
mod features;
mod gate;
mod gui;
mod hub;
mod link;
mod link_index;
mod literature;
mod math;
mod mcp;
mod model;
mod ops;
mod place;
mod read;
mod reply;
mod scholar;
mod scope;
mod session;
mod shutdown;
mod spread;
mod term;
mod tree_lock;
mod tree_ops;
mod workspace;

pub(crate) use archive::*;
pub(crate) use card::{
    ParsedCard, compose_card_text, parse_card_text, parse_literature_edit_text, regular_template,
    topic_template,
};
pub(crate) use card_type::CardType;
pub(crate) use workspace::{Access, Workspace};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    quit_quietly_when_stdout_has_no_reader();
    if let Err(err) = run() {
        eprintln!("{err:#}");
        std::process::exit(1);
    }
}

/// A consumer that closes the pipe early (`head`, `Select-Object -Last 1`) is not a command
/// failure: the work is done and only the last write had no reader. Rust's `println!` panics
/// on that write, so the default hook is kept for every other panic and this one case exits 0.
fn quit_quietly_when_stdout_has_no_reader() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info
            .payload()
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| info.payload().downcast_ref::<&str>().copied())
            .unwrap_or_default();
        // "failed printing to stdout: <io error>", whose OS codes are 32 (EPIPE) and 232 (Windows).
        let closed = text.contains("failed printing to stdout")
            && (text.contains("os error 32)") || text.contains("os error 232)"));
        if closed {
            std::process::exit(0);
        }
        default(info);
    }));
}

fn run() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            let root = require_service_up()?;
            session::run_session(root, require_ready_service)
        }
        [cmd] if cmd == "version" => {
            println!("zt {VERSION}");
            Ok(())
        }
        [cmd, flag] if cmd == "version" && flag == "--json" => cmd_version_json(),
        [cmd] if cmd == "help" => cmd_help(),
        [cmd] if cmd == "up" => cmd_up(),
        [cmd] if cmd == "down" => cmd_down(),
        [cmd] if cmd == "status" => cmd_status(false),
        [cmd, flag] if cmd == "status" && flag == "--quick" => cmd_status(true),
        [cmd, flag] if cmd == "status" && flag == "--check-coords" => cmd_status_check_coords(),
        [cmd, flag] if cmd == "status" && flag == "--check-links" => link_index::command(false),
        [cmd, flag] if cmd == "status" && flag == "--check-locks" => cmd_status_check_locks(),
        [cmd] if cmd == "reindex" => link_index::command(true),
        [cmd] if cmd == "stats" => cmd_stats(),
        [cmd] if cmd == "lsbk" => cmd_lsbk(),
        [cmd, path] if cmd == "apply" => shell_apply(path, false),
        [cmd, path, flag] | [cmd, flag, path] if cmd == "apply" && flag == "--preview" => {
            shell_apply(path, true)
        }
        [cmd] if cmd == "dp" => cmd_dump(),
        [cmd, rest @ ..] if cmd == "export" => export::run(rest),
        [cmd] if cmd == "clear" => cmd_clear(),
        [cmd] if cmd == "ws" => cmd_workspaces(),
        [cmd, rest @ ..] if cmd == "mcp" => mcp::run(rest),
        [cmd, rest @ ..] if cmd == "scholar" => scholar::run_cli(rest),
        [cmd, rest @ ..] if cmd == "artifact" => artifact_cli::run_cli(rest),
        [cmd, rest @ ..] if cmd == "gui" => gui::run(rest),
        [cmd, rest @ ..] if cmd == "autostart" => autostart::run(rest),
        [cmd] if cmd == "__boot" => cmd_boot(),
        [cmd, root, run_id, parent_pid] if cmd == "__daemon" => {
            cmd_daemon(PathBuf::from(root), run_id, parent_pid.parse()?)
        }
        [cmd, sub] if cmd == "config" && sub == "show" => cmd_config_show(),
        [cmd, sub] if cmd == "config" && sub == "policy" => cmd_config_policy(),
        [cmd, sub, key, value] if cmd == "config" && sub == "set" && key == "archive_root" => {
            cmd_config_set_archive_root(value)
        }
        [cmd, sub, key, value] if cmd == "config" && sub == "set" && key == "mcp_artifact_roots" => {
            cmd_config_set_mcp_artifact_roots(value)
        }
        [cmd, sub, key, value] if cmd == "config" && sub == "set" && key.starts_with(gate::PREFIX) => {
            cmd_config_set_gate(key, value)
        }
        [cmd, sub, key, value] if cmd == "config" && sub == "set" && key == scope::SIMILARITY_KEY => {
            cmd_config_set_topic_similarity(value)
        }
        [cmd, sub, key, value] if cmd == "config" && sub == "set" && features::is_key(key) => {
            cmd_config_set_feature(key, value)
        }
        [cmd, rest @ ..] if cmd == "t" => {
            let (workspace, title) = parse_workspace_option(rest)?;
            let title = title.join(" ");
            shell_create_topic(workspace, &title)
        }
        [cmd, rest @ ..] if cmd == "l" => {
            let (workspace, rest) = parse_workspace_option(rest)?;
            if !rest.is_empty() {
                bail!("unknown command");
            }
            shell_create_literature(workspace)
        }
        [cmd, rest @ ..] if cmd == "n" => {
            let (rest, typed) = parse_type_and_term(rest)?;
            let at = parse_target_at(&rest)?;
            shell_create_direct(&at, typed)
        }
        [cmd, rest @ ..] if cmd == "b" => {
            let (rest, typed) = parse_type_and_term(rest)?;
            let at = parse_at(&rest)?;
            shell_create_side(&at, typed)
        }
        [cmd, rest @ ..] if cmd == "e" => {
            let (rest, typed) = parse_type_and_term(rest)?;
            let (at, part) = parse_edit_args(&rest)?;
            shell_edit(&at, part, typed)
        }
        [cmd, rest @ ..] if cmd == "del" => {
            let command = parse_delete_args(rest)?;
            shell_delete(command)
        }
        [cmd, rest @ ..] if cmd == "mv" => {
            let (at, target, alone) = parse_mv_args(rest)?;
            shell_move(&at, &target, alone)
        }
        [cmd, rest @ ..] if cmd == "ins" => {
            let (rest, typed) = parse_type_and_term(rest)?;
            let at = parse_at(&rest)?;
            shell_insert(&at, typed)
        }
        _ => bail!("unknown command"),
    }
}

/// An optional leading `--ws <workspace>`; new trees go to the human
/// workspace unless another is named.
fn parse_workspace_option(args: &[String]) -> Result<(Workspace, &[String])> {
    match args {
        [flag, value, rest @ ..] if flag == "--ws" => Ok((Workspace::parse(value)?, rest)),
        [flag] if flag == "--ws" => bail!("expected --ws <workspace>"),
        rest => Ok((Workspace::Human, rest)),
    }
}

fn parse_at(args: &[String]) -> Result<String> {
    match args {
        [flag, value] if flag == "--at" => Ok(value.clone()),
        _ => bail!("expected --at <location>"),
    }
}

fn parse_target_at(args: &[String]) -> Result<String> {
    match args {
        [flag, value] if flag == "--at" => Ok(value.clone()),
        _ => bail!("expected --at <target>"),
    }
}

/// The one delete command's selection (S12, #135 R237–R243): one Card or tree, one tree with its
/// root kept, or the whole archive.
#[derive(Clone, Debug, Eq, PartialEq)]
enum DeleteCommand {
    At { address: String, keep_root: bool },
    All,
}

const DELETE_USAGE: &str = "usage: zt del --at <target> [--keep-root] | zt del --all";

/// Parse `--at <target> [--keep-root]` or `--all` into the one delete selection. Exactly one
/// selector is required; a repeated selector or flag, an unknown argument, both selectors, and
/// `--keep-root` beside `--all` are all refused by the one usage line (R238).
fn parse_delete_args(args: &[String]) -> Result<DeleteCommand> {
    let mut address: Option<String> = None;
    let mut keep_root = false;
    let mut all = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--at"
                if address.is_none()
                    && !all
                    && args
                        .get(index + 1)
                        .is_some_and(|value| !value.starts_with("--")) =>
            {
                address = Some(args[index + 1].clone());
                index += 2;
                continue;
            }
            "--keep-root" if !keep_root => keep_root = true,
            "--all" if !all => all = true,
            _ => bail!(DELETE_USAGE),
        }
        index += 1;
    }
    match (address, all) {
        (Some(address), false) => Ok(DeleteCommand::At { address, keep_root }),
        (None, true) if !keep_root => Ok(DeleteCommand::All),
        _ => bail!(DELETE_USAGE),
    }
}

/// `--at <location>`, an optional `--alone`, then `<new-location>` or
/// `--before <location>`.
fn parse_mv_args(args: &[String]) -> Result<(String, place::Target, bool)> {
    let usage = "expected --at <location> [--alone] <new-location> or --at <location> [--alone] --before <location>";
    let [flag, at, rest @ ..] = args else {
        bail!(usage);
    };
    if flag != "--at" {
        bail!(usage);
    }
    let (alone, rest) = match rest {
        [flag, rest @ ..] if flag == "--alone" => (true, rest),
        rest => (false, rest),
    };
    let target = match rest {
        [flag, before] if flag == "--before" => place::Target::Before(before.clone()),
        [new_location] if !new_location.starts_with("--") => {
            place::Target::To(new_location.clone())
        }
        _ => bail!(usage),
    };
    Ok((at.clone(), target, alone))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EditPart {
    Metadata,
    Text,
}

fn parse_edit_args(args: &[String]) -> Result<(String, Option<EditPart>)> {
    let mut target = None;
    let mut part = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--at" if target.is_none() && index + 1 < args.len() => {
                target = Some(args[index + 1].clone());
                index += 2;
            }
            "--part" if part.is_none() && index + 1 < args.len() => {
                part = Some(match args[index + 1].as_str() {
                    "metadata" => EditPart::Metadata,
                    "text" => EditPart::Text,
                    value => bail!("invalid --part `{value}`; expected metadata or text"),
                });
                index += 2;
            }
            "--at" => bail!("duplicate or incomplete --at option"),
            "--part" => bail!("duplicate or incomplete --part option"),
            value => bail!("unexpected edit argument `{value}`"),
        }
    }
    Ok((target.context("expected --at <target>")?, part))
}

/// The optional `--type` and `--term` flags of a create, insert, or edit command (S14, #161):
/// `--type` names the sixth Card type like any other, and `--term` sets or clears the exact Term
/// name a Term Card stores. A command without them keeps its existing behavior.
#[derive(Clone, Debug, Default)]
struct TypeArgs {
    card_type: Option<CardType>,
    /// `None` when the flag is absent; `Some(None)` clears the name; `Some(Some(name))` sets it.
    term: Option<Option<String>>,
}

impl TypeArgs {
    /// The type and name a new Card takes, checked before the editor opens so an inconsistent
    /// request is refused without asking for text.
    fn create(&self) -> Result<(CardType, Option<String>)> {
        let card_type = self.card_type.unwrap_or_default();
        let term = self.term.clone().flatten();
        term::ensure_on_type(term.as_deref(), card_type)?;
        Ok((card_type, term))
    }
}

/// Pull `--type <type>` and `--term <name>` out of one command's arguments, leaving its existing
/// `--at`/`--part` options in place. A repeated or value-less flag is refused by name.
fn parse_type_and_term(args: &[String]) -> Result<(Vec<String>, TypeArgs)> {
    let mut rest = Vec::new();
    let mut typed = TypeArgs::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--type" if typed.card_type.is_none() => {
                let value = args
                    .get(index + 1)
                    .context("expected --type <type>")?;
                typed.card_type = Some(CardType::parse(value)?);
                index += 2;
            }
            "--type" => bail!("duplicate or incomplete --type option"),
            "--term" if typed.term.is_none() => {
                let value = args.get(index + 1).context("expected --term <name>")?;
                typed.term = Some(term::normalize_name(value)?);
                index += 2;
            }
            "--term" => bail!("duplicate or incomplete --term option"),
            other => {
                rest.push(other.to_string());
                index += 1;
            }
        }
    }
    Ok((rest, typed))
}

#[derive(Debug, Default)]
struct Config {
    archive_root: Option<PathBuf>,
    mcp_artifact_roots: Option<String>,
    /// The declared GUI switches, in `features::KEYS` order: `Some(true)` on, `Some(false)` off,
    /// `None` when no line is written (on).
    gui_search: Option<bool>,
    gui_ask: Option<bool>,
    gui_reply: Option<bool>,
}

impl Config {
    fn load() -> Result<Self> {
        let path = config_file()?;
        let raw = Self::read_text(&path)?;
        let mut config = Config::default();
        for line in raw.lines() {
            if let Some(value) = line.strip_prefix("archive_root=") {
                config.archive_root = Some(PathBuf::from(value));
            } else if let Some(value) = line.strip_prefix("mcp_artifact_roots=") {
                config.mcp_artifact_roots = Some(value.to_owned());
            }
        }
        config.gui_search = features::declared(&raw, features::KEYS[0]);
        config.gui_ask = features::declared(&raw, features::KEYS[1]);
        config.gui_reply = features::declared(&raw, features::KEYS[2]);
        Ok(config)
    }

    fn read_text(path: &Path) -> Result<String> {
        match fs::read_to_string(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            result => result.with_context(|| format!("failed to read config {}", path.display())),
        }
    }

    /// One declared switch, by its config key.
    fn switch(&self, key: &str) -> Option<bool> {
        match key {
            "gui_search" => self.gui_search,
            "gui_ask" => self.gui_ask,
            "gui_reply" => self.gui_reply,
            _ => None,
        }
    }

    fn set_switch(&mut self, key: &str, on: bool) {
        match key {
            "gui_search" => self.gui_search = Some(on),
            "gui_ask" => self.gui_ask = Some(on),
            "gui_reply" => self.gui_reply = Some(on),
            _ => {}
        }
    }

    fn save(&self) -> Result<()> {
        let path = config_file()?;
        let parent = path.parent().context("config path has no parent directory")?;
        fs::create_dir_all(parent).with_context(|| {
            format!("failed to create config directory {}", parent.display())
        })?;
        // The lines this struct owns are rewritten from its fields; every other line stays as it
        // was. An unset key is dropped.
        let switch_line = |key: &str, value: Option<bool>| {
            value.map(|on| format!("{key}={}\n", if on { "on" } else { "off" }))
        };
        let owned = [
            (
                "archive_root",
                self.archive_root
                    .as_ref()
                    .map(|root| format!("archive_root={}\n", root.to_string_lossy())),
            ),
            (
                "mcp_artifact_roots",
                self.mcp_artifact_roots
                    .as_ref()
                    .map(|value| format!("mcp_artifact_roots={value}\n")),
            ),
            (features::KEYS[0], switch_line(features::KEYS[0], self.gui_search)),
            (features::KEYS[1], switch_line(features::KEYS[1], self.gui_ask)),
            (features::KEYS[2], switch_line(features::KEYS[2], self.gui_reply)),
        ];
        let mut body = String::new();
        let mut placed = [false; 5];
        for line in Self::read_text(&path)?.lines() {
            let name = line
                .split_once('=')
                .map(|(name, _)| name.trim())
                .unwrap_or("");
            match owned.iter().position(|(key, _)| *key == name) {
                Some(index) => {
                    if !placed[index] {
                        placed[index] = true;
                        if let Some(value) = &owned[index].1 {
                            body.push_str(value);
                        }
                    }
                }
                None => {
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
        for (index, (_, value)) in owned.iter().enumerate() {
            if !placed[index]
                && let Some(value) = value
            {
                body.push_str(value);
            }
        }
        // Replace the file at once so a concurrent MCP read cannot see an empty path policy.
        let mut staged = tempfile::NamedTempFile::new_in(parent)
            .with_context(|| format!("failed to stage config {}", path.display()))?;
        staged.write_all(body.as_bytes())
            .with_context(|| format!("failed to write config {}", path.display()))?;
        staged.persist(&path)
            .with_context(|| format!("failed to publish config {}", path.display()))?;
        Ok(())
    }
}

pub(crate) enum McpArtifactPathPolicy {
    AnyRegularFile,
    Disabled,
    AllowedRoots(Vec<PathBuf>),
}

impl McpArtifactPathPolicy {
    fn parse(value: &str) -> Result<Self> {
        if value.contains(['\0', '\r', '\n']) {
            bail!("mcp_artifact_roots must be a single line without NUL bytes");
        }
        match value {
            "" | "default" => Ok(Self::AnyRegularFile),
            "off" | "none" => Ok(Self::Disabled),
            roots => {
                let separator = if cfg!(windows) { ';' } else { ':' };
                let paths = roots
                    .split(separator)
                    .map(|path| {
                        let path = path.trim();
                        if path.is_empty() {
                            bail!("mcp_artifact_roots contains an empty directory");
                        }
                        let path = PathBuf::from(path);
                        if !path.is_absolute() {
                            bail!("mcp_artifact_roots requires absolute directories: {}", path.display());
                        }
                        Ok(path)
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(Self::AllowedRoots(paths))
            }
        }
    }
}

pub(crate) fn mcp_artifact_path_policy() -> Result<McpArtifactPathPolicy> {
    let config = Config::load()?;
    McpArtifactPathPolicy::parse(config.mcp_artifact_roots.as_deref().unwrap_or(""))
}

pub(crate) fn config_file() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("ZT_CONFIG_DIR") {
        return Ok(PathBuf::from(dir).join("config.toml"));
    }
    #[cfg(windows)]
    {
        let appdata = env::var_os("APPDATA").context("APPDATA is not set")?;
        Ok(PathBuf::from(appdata).join("zt").join("config.toml"))
    }
    #[cfg(not(windows))]
    {
        let home = env::var_os("HOME").context("HOME is not set")?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join("zt")
            .join("config.toml"))
    }
}

pub(crate) fn require_archive_root() -> Result<PathBuf> {
    Config::load()?
        .archive_root
        .context("archive_root is not configured; run `zt config set archive_root <path>`")
}

fn require_service_up() -> Result<PathBuf> {
    let root = require_archive_root()?;
    if !is_service_up(&root) {
        bail!("service is not up");
    }
    Ok(root)
}

/// Recheck service readiness during Session admission with lifecycle and registration held.
fn require_ready_service(root: &Path) -> Result<()> {
    let state = DaemonState::read(root)?;
    if !matches!(
        service_view(root, state, lifetime_held(root)?),
        ServiceView::Ready(_)
    ) {
        bail!("service is not up");
    }
    Ok(())
}

fn service_path(root: &Path) -> PathBuf {
    root.join("zt.pid")
}

fn sessions_path(root: &Path) -> PathBuf {
    root.join("zt.sessions")
}

fn sessions_lock_path(root: &Path) -> PathBuf {
    root.join("zt.sessions.lock")
}

fn daemon_lock_path(root: &Path) -> PathBuf {
    root.join("zt.daemon.lock")
}

const START_TIMEOUT: Duration = Duration::from_secs(15);
const SERVICE_POLL: Duration = Duration::from_millis(20);
const STOP_SESSION_RETRY: Duration = Duration::from_millis(25);
const STOP_SESSION_TIMEOUT: Duration = Duration::from_secs(15);

fn service_state_path(root: &Path) -> PathBuf {
    root.join("zt.service")
}

#[derive(Debug, PartialEq, Eq)]
enum DaemonGui {
    Url(String),
    Error(String),
}

impl DaemonGui {
    fn line(&self) -> String {
        match self {
            Self::Url(url) => format!("gui: {url}"),
            Self::Error(error) => format!("gui: degraded ({})", error.replace(['\r', '\n'], " ")),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum DaemonState {
    Starting {
        run_id: String,
        pid: u32,
        requested: u64,
    },
    Ready {
        run_id: String,
        pid: u32,
        gui: DaemonGui,
    },
    Stopping {
        run_id: String,
    },
    Failed {
        run_id: String,
        error: String,
    },
}

impl DaemonState {
    fn run_id(&self) -> &str {
        match self {
            Self::Starting { run_id, .. }
            | Self::Ready { run_id, .. }
            | Self::Stopping { run_id }
            | Self::Failed { run_id, .. } => run_id,
        }
    }

    fn read(root: &Path) -> Result<Option<Self>> {
        let path = service_state_path(root);
        let body = match fs::read_to_string(&path) {
            Ok(body) => body,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
        };
        let record: serde_json::Value = serde_json::from_str(&body)
            .with_context(|| format!("parse {}", path.display()))?;
        Self::decode(&record)
            .map(Some)
            .with_context(|| format!("invalid service state in {}", path.display()))
    }

    fn decode(record: &serde_json::Value) -> Option<Self> {
        let run_id = record["run_id"].as_str()?.to_owned();
        let pid = || u32::try_from(record["pid"].as_u64()?).ok();
        Some(match record["state"].as_str()? {
            "starting" => Self::Starting {
                run_id,
                pid: pid()?,
                requested: record["requested"].as_u64()?,
            },
            "ready" => Self::Ready {
                run_id,
                pid: pid()?,
                gui: if let Some(url) = record["gui"]["url"].as_str() {
                    DaemonGui::Url(url.to_owned())
                } else {
                    DaemonGui::Error(record["gui"]["error"].as_str()?.to_owned())
                },
            },
            "stopping" => Self::Stopping { run_id },
            "failed" => Self::Failed {
                run_id,
                error: record["error"].as_str()?.to_owned(),
            },
            _ => return None,
        })
    }

    fn write(&self, root: &Path) -> Result<()> {
        use serde_json::json;
        let run_id = self.run_id();
        let record = match self {
            Self::Starting { pid, requested, .. } => {
                json!({"state": "starting", "run_id": run_id, "pid": pid, "requested": requested})
            }
            Self::Ready { pid, gui, .. } => {
                let gui = match gui {
                    DaemonGui::Url(url) => json!({"url": url}),
                    DaemonGui::Error(error) => json!({"error": error}),
                };
                json!({"state": "ready", "run_id": run_id, "pid": pid, "gui": gui})
            }
            Self::Stopping { .. } => json!({"state": "stopping", "run_id": run_id}),
            Self::Failed { error, .. } => json!({"state": "failed", "run_id": run_id, "error": error}),
        };
        let path = service_state_path(root);
        let temporary = root.join("zt.service.tmp");
        fs::write(&temporary, record.to_string())
            .and_then(|()| fs::rename(&temporary, &path))
            .with_context(|| format!("publish {}", path.display()))
    }
}

fn open_service_lock(path: &Path) -> Result<fs::File> {
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .with_context(|| format!("open {}", path.display()))
}

/// Serialize state transitions and lifetime-lock probes. When both guards are needed,
/// take lifecycle before Session registration.
fn lock_lifecycle(root: &Path) -> Result<fs::File> {
    let path = root.join("zt.daemon.lifecycle.lock");
    let file = open_service_lock(&path)?;
    file.lock()
        .with_context(|| format!("lock {}", path.display()))?;
    Ok(file)
}

/// Called with lifecycle held so a probe cannot look like an elected daemon to another caller.
fn lifetime_held(root: &Path) -> Result<Option<bool>> {
    let path = daemon_lock_path(root);
    let file = match fs::OpenOptions::new().read(true).write(true).open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("open {}", path.display())),
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(false)),
        Err(fs::TryLockError::WouldBlock) => Ok(Some(true)),
        Err(fs::TryLockError::Error(error)) => {
            Err(error).with_context(|| format!("lock {}", path.display()))
        }
    }
}

fn recorded_pid(root: &Path) -> Option<u32> {
    fs::read_to_string(service_path(root)).ok()?.trim().parse().ok()
}

struct ReadyService {
    pid: u32,
    gui: Option<DaemonGui>,
}

impl ReadyService {
    fn start_line(&self, started: bool) -> String {
        let action = if started {
            "started"
        } else {
            "already running"
        };
        format!("service {action} pid: {}", self.pid)
    }
}

enum ServiceView {
    Down,
    Starting(String),
    Ready(ReadyService),
    Stale(u32),
}

fn service_view(root: &Path, state: Option<DaemonState>, held: Option<bool>) -> ServiceView {
    match state {
        Some(DaemonState::Starting { run_id, requested, .. })
            if held == Some(true)
                || unix_seconds().saturating_sub(requested) < START_TIMEOUT.as_secs() =>
        {
            ServiceView::Starting(run_id)
        }
        Some(DaemonState::Ready { pid, gui, .. }) if recorded_pid(root) == Some(pid) => {
            if held == Some(true) {
                ServiceView::Ready(ReadyService {
                    pid,
                    gui: Some(gui),
                })
            } else {
                ServiceView::Stale(pid)
            }
        }
        // Older daemons wrote only zt.pid and zt.gui. Versions before 0.8 had no lifetime lock.
        None => match recorded_pid(root) {
            Some(pid) if held.unwrap_or_else(|| session::process_exists(pid)) => {
                let gui = gui::recorded_url(root).map(DaemonGui::Url);
                ServiceView::Ready(ReadyService { pid, gui })
            }
            Some(pid) => ServiceView::Stale(pid),
            None => ServiceView::Down,
        },
        _ => ServiceView::Down,
    }
}

fn is_service_up(root: &Path) -> bool {
    running_service(root).is_some()
}

fn running_service(root: &Path) -> Option<ReadyService> {
    match start_service_at(root, false) {
        Ok(service) => service.map(|(ready, _)| ready),
        Err(error) => {
            log_event(root, &format!("service did not restart: {error:#}")).ok();
            None
        }
    }
}

fn is_service_recorded_up(root: &Path) -> Result<bool> {
    if !root.is_dir() {
        return Ok(false);
    }
    let _lifecycle = lock_lifecycle(root)?;
    let held = lifetime_held(root)?;
    Ok(held == Some(true)
        || matches!(
            service_view(root, DaemonState::read(root)?, held),
            ServiceView::Starting(_) | ServiceView::Ready(_)
        ))
}

fn remove_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("remove {}", path.display())),
    }
}

fn clear_stale_service(root: &Path, pid: u32) -> Result<()> {
    remove_if_present(&service_path(root))?;
    gui::clear_record(root);
    log_event(
        root,
        &format!("service record of daemon {pid} cleared: the daemon ended without `zt down`"),
    )
    .ok();
    Ok(())
}

fn cmd_config_show() -> Result<()> {
    let config = Config::load()?;
    match &config.archive_root {
        Some(root) => println!("archive_root={}", root.display()),
        None => println!("archive_root=<unset>"),
    }
    if let Some(roots) = &config.mcp_artifact_roots {
        println!("mcp_artifact_roots={roots}");
    }
    for key in features::KEYS {
        let value = match config.switch(key) {
            Some(true) => "on",
            Some(false) => "off",
            None => "on",
        };
        println!("{key}={value}");
    }
    match &config.archive_root {
        Some(root) => print_policy_summary(root),
        None => println!("policy: unavailable (archive_root is unset)"),
    }
    Ok(())
}

/// The selected archive's effective policy: its identity, hash, revision, and
/// every stored override (design 6.1, R0118). A missing archive or an
/// unreadable one leaves the other `zt config` lines intact.
fn print_policy_summary(root: &Path) {
    if !db_path(root).exists() {
        println!(
            "policy: unavailable (no archive at {}; run `zt up`)",
            root.display()
        );
        return;
    }
    let shown = open_db(root).and_then(|conn| {
        let policies = gate::load(&conn)?;
        let revision = gate::revision(&conn)?;
        let stage = gate::current_stage(&conn)?;
        Ok(gate::summary_lines(root, &policies, revision, stage))
    });
    match shown {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(error) => println!("policy: unavailable ({error:#})"),
    }
}

/// `zt config policy`: every catalogued rule and its effective setting in both
/// Workspaces, so a default is as visible as an override (R0118, US009).
fn cmd_config_policy() -> Result<()> {
    let root = require_archive_root()?;
    if !db_path(&root).exists() {
        bail!(
            "the archive at {} is not initialized; run `zt up`",
            root.display()
        );
    }
    let conn = open_db(&root)?;
    let policies = gate::load(&conn)?;
    let stage = gate::current_stage(&conn)?;
    println!("policy_archive={}", root.display());
    println!("policy_hash={}", policies.hash());
    println!("policy_revision={}", gate::revision(&conn)?);
    // The stable check contract a client compares with its own (S06, R0197).
    println!("rule_version={}", gate::RULE_VERSION);
    println!(
        "diagnostic_schema={}",
        zt_check::contract::DIAGNOSTIC_SCHEMA
    );
    for line in gate::table_lines(&policies, stage) {
        println!("{line}");
    }
    Ok(())
}

/// One declared `gate.<workspace>.<rule>` override in the selected archive. The
/// write takes the archive's edit lock and advances the revision; a refused
/// value writes nothing.
fn cmd_config_set_gate(key: &str, value: &str) -> Result<()> {
    let root = require_archive_root()?;
    if !db_path(&root).exists() {
        bail!(
            "the archive at {} is not initialized; run `zt up`",
            root.display()
        );
    }
    let _lock = acquire_edit_lock(&root, "gate policy")?;
    let mut conn = open_db(&root)?;
    if key == gate::STAGE_KEY {
        let (stage, _) = gate::change_stage(&mut conn, value)?;
        if value.trim().eq_ignore_ascii_case("default") {
            println!("gate.stage=default");
        } else {
            println!("gate.stage={}", stage.id());
        }
        return Ok(());
    }
    let outcome = gate::change(&mut conn, key, value)?;
    println!("{}", outcome.line());
    Ok(())
}

/// The Topic title rule's similarity threshold in the selected archive (D7). The write takes the
/// archive's edit lock; a refused value writes nothing.
fn cmd_config_set_topic_similarity(value: &str) -> Result<()> {
    let root = require_archive_root()?;
    if !db_path(&root).exists() {
        bail!(
            "the archive at {} is not initialized; run `zt up`",
            root.display()
        );
    }
    let _lock = acquire_edit_lock(&root, "topic similarity")?;
    let conn = open_db(&root)?;
    println!("{}", scope::set_topic_similarity(&conn, value)?);
    Ok(())
}

fn cmd_config_set_archive_root(value: &str) -> Result<()> {
    let new_root = autostart::absolute_path(Path::new(value))?;
    if let Ok(current_root) = require_archive_root()
        && is_service_recorded_up(&current_root)?
    {
        bail!("cannot change archive_root while service is up");
    }
    let mut config = Config::load()?;
    config.archive_root = Some(new_root.clone());
    config.save()?;
    println!("archive_root={}", new_root.display());
    Ok(())
}

fn cmd_config_set_mcp_artifact_roots(value: &str) -> Result<()> {
    let policy = McpArtifactPathPolicy::parse(value)?;
    let mut config = Config::load()?;
    config.mcp_artifact_roots = match policy {
        McpArtifactPathPolicy::AnyRegularFile => None,
        McpArtifactPathPolicy::Disabled | McpArtifactPathPolicy::AllowedRoots(_) => {
            Some(value.to_owned())
        }
    };
    config.save()?;
    println!(
        "mcp_artifact_roots={}",
        config.mcp_artifact_roots.as_deref().unwrap_or("default")
    );
    Ok(())
}

/// Turn one GUI reader feature on or off. The switch takes effect on the running service's next
/// request, so it never needs a restart; `archive_root` alone is refused while the service is up.
fn cmd_config_set_feature(key: &str, value: &str) -> Result<()> {
    let on = features::parse_switch(value)?;
    let mut config = Config::load()?;
    config.set_switch(key, on);
    config.save()?;
    println!("{key}={}", if on { "on" } else { "off" });
    Ok(())
}

fn cmd_up() -> Result<()> {
    let (ready, started) = start_service()?;
    println!("{}", ready.start_line(started));
    match ready.gui {
        Some(gui) => println!("{}", gui.line()),
        None => {
            let root = require_archive_root()?;
            println!("gui: not running (see {})", log_path(&root).display());
        }
    }
    Ok(())
}

/// What `zt-boot` runs at sign-in: bring the service up and record how it went, since there
/// is no console to tell.
fn cmd_boot() -> Result<()> {
    let outcome = start_service().map(|(ready, started)| ready.start_line(started));
    let line = match &outcome {
        Ok(message) => message.clone(),
        Err(error) => format!("error: {error:#}"),
    };
    if outcome.is_ok()
        && let Ok(root) = require_archive_root()
    {
        log_event(&root, &format!("login start: {line}")).ok();
    }
    autostart::record_boot(&line)?;
    outcome.map(|_| ())
}

fn start_service() -> Result<(ReadyService, bool)> {
    let root = require_archive_root()?;
    start_service_at(&root, true)?.context("daemon did not start")
}

/// Admit one run before handing off to its child. A waiting caller follows that exact run,
/// so a stop can cancel it even if the process has yet to acquire the lifetime lock.
fn start_service_at(root: &Path, explicit: bool) -> Result<Option<(ReadyService, bool)>> {
    if explicit {
        fs::create_dir_all(root).with_context(|| format!("failed to create {}", root.display()))?;
    } else if !root.is_dir() {
        return Ok(None);
    }
    let deadline = Instant::now() + START_TIMEOUT;
    let (run_id, mut child, stale) = loop {
        let lifecycle = lock_lifecycle(root)?;
        let held = lifetime_held(root)?;
        let stale = match service_view(root, DaemonState::read(root)?, held) {
            ServiceView::Ready(ready) => return Ok(Some((ready, false))),
            ServiceView::Starting(run_id) => break (run_id, None, None),
            ServiceView::Stale(pid) => Some(pid),
            ServiceView::Down if !explicit => return Ok(None),
            ServiceView::Down => None,
        };
        if held == Some(true) {
            drop(lifecycle);
            if Instant::now() >= deadline {
                bail!("previous daemon is still stopping");
            }
            thread::sleep(SERVICE_POLL);
            continue;
        }
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).context("generate daemon run ID")?;
        let run_id: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let root = autostart::absolute_path(root)?;
        if let Some(pid) = stale {
            clear_stale_service(&root, pid)?;
        }
        let child = spawn_daemon(&root, &run_id)?;
        DaemonState::Starting {
            run_id: run_id.clone(),
            pid: child.pid,
            requested: unix_seconds(),
        }
        .write(&root)?;
        break (run_id, Some(child), stale);
    };
    let ready = wait_for_start(root, &run_id);
    if ready.is_err()
        && let Some(child) = &mut child
        && let Some(code) = child.exit_code()
    {
        record_daemon_exit_code(root, &run_id, code);
    }
    let ready = ready?;
    if let Some(pid) = stale {
        log_event(root, &format!("service restarted: daemon {pid} ended without `zt down`")).ok();
    }
    Ok(Some((ready, child.is_some())))
}

fn wait_for_start(root: &Path, expected: &str) -> Result<ReadyService> {
    let deadline = Instant::now() + START_TIMEOUT;
    let mut elected = false;
    loop {
        {
            let _lifecycle = lock_lifecycle(root)?;
            match DaemonState::read(root)? {
                Some(DaemonState::Ready { run_id, pid, gui })
                    if run_id == expected && recorded_pid(root) == Some(pid) =>
                {
                    if lifetime_held(root)? != Some(true) {
                        bail!("daemon exited during startup; see {}", log_path(root).display());
                    }
                    if panic_probe_enabled() {
                        fs::write(panic_probe_ack_path(root), run_id.as_bytes())
                            .context("acknowledge the panic probe's daemon startup")?;
                    }
                    return Ok(ReadyService {
                        pid,
                        gui: Some(gui),
                    });
                }
                Some(DaemonState::Failed { run_id, error }) if run_id == expected => {
                    bail!("{error}");
                }
                Some(DaemonState::Starting { run_id, .. }) if run_id == expected => {
                    // The launch deadline covers reaching the election. The elected
                    // daemon may spend longer migrating a large archive.
                    if lifetime_held(root)? == Some(true) {
                        elected = true;
                    } else if elected || Instant::now() >= deadline {
                        bail!("daemon did not start; see {}", log_path(root).display());
                    }
                }
                _ => bail!("daemon startup was cancelled"),
            }
        }
        thread::sleep(SERVICE_POLL);
    }
}

#[cfg(windows)]
fn independent_service_flags() -> u32 {
    use windows_sys::Win32::System::Threading::{CREATE_BREAKAWAY_FROM_JOB, CREATE_NO_WINDOW};
    CREATE_NO_WINDOW
        | if env::var_os("ZT_MCP_OWNED_JOB").as_deref() == Some(std::ffi::OsStr::new("1")) {
            CREATE_BREAKAWAY_FROM_JOB
        } else {
            0
        }
}

#[cfg(windows)]
fn start_independent_service_command(program: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::Threading::{
            CreateProcessW, GetExitCodeProcess, PROCESS_INFORMATION, STARTUPINFOW,
            TerminateProcess, WaitForSingleObject,
        },
    };
    let script = program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    let executable = if script {
        PathBuf::from(
            env::var_os("COMSPEC").unwrap_or_else(|| "C:\\Windows\\System32\\cmd.exe".into()),
        )
    } else {
        program.to_path_buf()
    };
    // The only argument is the established service verb. Windows paths cannot
    // contain a quote; cmd needs one extra outer pair around a quoted script.
    let line = if script {
        format!("cmd /d /s /c \"\"{}\" start\"", program.display())
    } else {
        format!("\"{}\" start", program.display())
    };
    let exe: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut line: Vec<u16> = line.encode_utf16().chain(Some(0)).collect();
    let startup = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // A shared service must inherit neither a client's job nor capture pipes.
    if unsafe {
        CreateProcessW(
            exe.as_ptr(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            independent_service_flags(),
            std::ptr::null(),
            std::ptr::null(),
            &startup,
            &mut process,
        )
    } == 0
    {
        return Err(io::Error::last_os_error())
            .context("failed to launch independent service command");
    }
    unsafe {
        CloseHandle(process.hThread);
    }
    let waited = unsafe { WaitForSingleObject(process.hProcess, 20000) };
    let result = if waited == WAIT_OBJECT_0 {
        let mut code = 1;
        if unsafe { GetExitCodeProcess(process.hProcess, &mut code) } == 0 {
            Err(io::Error::last_os_error()).context("read service-start exit status")
        } else if code != 0 {
            Err(anyhow::anyhow!(
                "independent service start exited with status {code}"
            ))
        } else {
            Ok(())
        }
    } else {
        unsafe {
            TerminateProcess(process.hProcess, 1);
            WaitForSingleObject(process.hProcess, 2000);
        }
        Err(anyhow::anyhow!(
            "independent service start exceeded its 20-second deadline"
        ))
    };
    unsafe {
        CloseHandle(process.hProcess);
    }
    result
}

// Keep the child handle through startup, while an exit code can still be observed directly.
struct SpawnedDaemon {
    pid: u32,
    #[cfg(windows)]
    process: std::os::windows::io::OwnedHandle,
    #[cfg(not(windows))]
    process: std::process::Child,
}

impl SpawnedDaemon {
    #[cfg(windows)]
    fn exit_code(&mut self) -> Option<i64> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            Foundation::WAIT_OBJECT_0,
            System::Threading::{GetExitCodeProcess, WaitForSingleObject},
        };
        let handle = self.process.as_raw_handle();
        let mut code = 0;
        if unsafe { WaitForSingleObject(handle, 0) } == WAIT_OBJECT_0
            && unsafe { GetExitCodeProcess(handle, &mut code) } != 0
        {
            Some(i64::from(code))
        } else {
            None
        }
    }

    #[cfg(not(windows))]
    fn exit_code(&mut self) -> Option<i64> {
        self.process.try_wait().ok().flatten()?.code().map(i64::from)
    }
}

#[cfg(windows)]
fn spawn_daemon(root: &Path, run_id: &str) -> Result<SpawnedDaemon> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
    };

    let exe: Vec<u16> = env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // Windows argv parsing doubles a run of backslashes before a closing quote.
    // Quotes themselves cannot occur in a Windows directory name.
    let path: Vec<u16> = root.as_os_str().encode_wide().collect();
    let trailing = path
        .iter()
        .rev()
        .take_while(|&&unit| unit == b'\\' as u16)
        .count();
    let mut args: Vec<u16> = "zt __daemon \"".encode_utf16().collect();
    args.extend(path);
    args.extend(std::iter::repeat_n(b'\\' as u16, trailing));
    args.extend([b'"' as u16, b' ' as u16]);
    args.extend(
        format!("{run_id} {}", std::process::id()).encode_utf16().chain(Some(0)),
    );
    let startup = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // A short-lived owned MCP may restart a disappeared service. The daemon
    // has an independent lifetime; it must not join that client's kill-on-close
    // job. Ordinary starts retain their existing flags.
    let flags = independent_service_flags();
    // No inherited handles: a long-lived daemon must not keep its caller's
    // capture pipes or file locks alive. All buffers live through this call.
    let started = unsafe {
        CreateProcessW(
            exe.as_ptr(),
            args.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            flags,
            std::ptr::null(),
            std::ptr::null(),
            &startup,
            &mut process,
        )
    };
    if started == 0 {
        return Err(io::Error::last_os_error()).context("failed to start daemon");
    }
    unsafe { CloseHandle(process.hThread) };
    Ok(SpawnedDaemon {
        pid: process.dwProcessId,
        process: unsafe { OwnedHandle::from_raw_handle(process.hProcess) },
    })
}

#[cfg(unix)]
fn start_independent_service_command(program: &Path) -> Result<()> {
    use std::os::unix::process::CommandExt;
    let mut child = Command::new(program)
        .arg("start")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("failed to launch independent service command")?;
    let until = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            bail!("independent service start exited with status {status}");
        }
        if std::time::Instant::now() >= until {
            let _ = child.kill();
            let reap = std::time::Instant::now() + Duration::from_secs(2);
            while child.try_wait()?.is_none() && std::time::Instant::now() < reap {
                thread::sleep(Duration::from_millis(10));
            }
            bail!("independent service start exceeded its 20-second deadline");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(not(windows))]
fn spawn_daemon(root: &Path, run_id: &str) -> Result<SpawnedDaemon> {
    let mut command = Command::new(env::current_exe()?);
    command
        .arg("__daemon")
        .arg(root)
        .arg(run_id)
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    if env::var_os("ZT_MCP_OWNED_JOB").as_deref() == Some(std::ffi::OsStr::new("1")) {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let process = command.spawn().context("failed to start daemon")?;
    Ok(SpawnedDaemon {
        pid: process.id(),
        process,
    })
}

fn is_starting(root: &Path, run_id: &str, pid: u32) -> Result<bool> {
    Ok(matches!(
        DaemonState::read(root)?,
        Some(DaemonState::Starting { run_id: current, pid: owner, .. })
            if current == run_id && owner == pid
    ))
}

fn elect_daemon(root: &Path, run_id: &str, pid: u32) -> Result<Option<fs::File>> {
    let _lifecycle = lock_lifecycle(root)?;
    if !is_starting(root, run_id, pid)? {
        return Ok(None);
    }
    let path = daemon_lock_path(root);
    let lifetime = open_service_lock(&path)?;
    match lifetime.try_lock() {
        Ok(()) => Ok(Some(lifetime)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(error)) => {
            Err(error).with_context(|| format!("lock {}", path.display()))
        }
    }
}

fn publish_ready(root: &Path, run_id: &str, pid: u32, gui: DaemonGui) -> Result<bool> {
    let _lifecycle = lock_lifecycle(root)?;
    if !is_starting(root, run_id, pid)? {
        return Ok(false);
    }
    // Opening in append mode preserves the Session list without taking the registration lock.
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(sessions_path(root))?;
    fs::write(service_path(root), pid.to_string())
        .with_context(|| format!("write {}", service_path(root).display()))?;
    DaemonState::Ready {
        run_id: run_id.to_owned(),
        pid,
        gui,
    }
    .write(root)?;
    Ok(true)
}

fn record_start_failure(root: &Path, run_id: &str, pid: u32, error: &anyhow::Error) -> Result<()> {
    let error = format!("{error:#}");
    {
        let _lifecycle = lock_lifecycle(root)?;
        if is_starting(root, run_id, pid)? {
            remove_if_present(&service_path(root))?;
            DaemonState::Failed {
                run_id: run_id.to_owned(),
                error: error.clone(),
            }
            .write(root)?;
        }
    }
    Ok(())
}

fn daemon_gui_status(
    root: &Path,
    started: Result<gui::Running>,
) -> (Option<gui::Running>, DaemonGui) {
    match started {
        Ok(gui) => {
            let status = gui::recorded_url(root)
                .map(DaemonGui::Url)
                .unwrap_or_else(|| DaemonGui::Error("GUI URL could not be read".to_owned()));
            (Some(gui), status)
        }
        Err(error) => {
            gui::clear_record(root);
            log_event(root, &format!("gui did not start: {error:#}")).ok();
            (None, DaemonGui::Error(format!("{error:#}")))
        }
    }
}

fn cmd_daemon(root: PathBuf, run_id: &str, parent_pid: u32) -> Result<()> {
    let pid = std::process::id();
    let Some(_lifetime) = elect_daemon(&root, run_id, pid)? else {
        return Ok(());
    };
    if let Err(error) = initialize_database(&root) {
        record_start_failure(&root, run_id, pid, &error)?;
        return Err(error);
    }
    if !is_starting(&root, run_id, pid)? {
        return Ok(());
    }
    // R318/R319: this run's record, and what the previous run left. A previous record without
    // a normal exit record is the abnormal disappearance, reported here with every preserved fact.
    let run = begin_daemon_run(&root, run_id, parent_pid);
    log_event(&root, &daemon_start_line(&run)).ok();
    install_daemon_panic_hook(&root, &run);
    STARTED_AT.store(unix_seconds(), std::sync::atomic::Ordering::Relaxed);
    let (gui, gui_status) = daemon_gui_status(&root, gui::start(&root));
    let publication = publish_ready(&root, run_id, pid, gui_status);
    if !matches!(&publication, Ok(true)) {
        if let Some(gui) = gui {
            gui.stop();
        }
        end_daemon_run(&root, &run, None);
        if let Err(error) = publication {
            record_start_failure(&root, run_id, pid, &error)?;
            return Err(error);
        }
        return finish_daemon(&root, run_id);
    }
    panic_probe(&root, run_id, pid);
    // R318: one heartbeat a minute while a ledger-aware digest command keeps a fresh
    // active-run marker, so a disappearance during a run leaves a trace in the log.
    let heartbeat = start_daemon_heartbeat(root.clone(), run.clone());
    let ended = shutdown::watch(
        {
            let (root, run_id) = (root.clone(), run_id.to_owned());
            move || owns_service(&root, &run_id, pid)
        },
        {
            let (root, run_id) = (root.clone(), run_id.to_owned());
            move |end| stop_for_system(&root, &run_id, pid, end)
        },
    );
    if let Some(gui) = gui {
        gui.stop();
    }
    stop_daemon_heartbeat(heartbeat);
    let finished = finish_daemon(&root, run_id);
    end_daemon_run(&root, &run, ended);
    finished
}

/// The daemon's record of its own run: written at start, refreshed by each heartbeat, removed by
/// a normal exit. What is left behind is the evidence of an abnormal end (R318/R319).
fn daemon_run_path(root: &Path) -> PathBuf {
    root.join("zt.daemon.run")
}

/// The retained abnormal exit of the latest run, cleared by the next normal exit.
fn daemon_last_exit_path(root: &Path) -> PathBuf {
    root.join("zt.daemon.last")
}

/// The active-run marker that ledger-aware digest commands refresh while a digest invocation is
/// active; it expires after the renewals stop (R318).
fn active_run_path(root: &Path) -> PathBuf {
    root.join("zt.digest.run")
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// A field of a parsed record for a log line, or `unknown` when the record lacks it.
fn record_field(record: &serde_json::Value, name: &str) -> String {
    match record.get(name) {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Null) | None => "unknown".to_string(),
        Some(value) => value.to_string(),
    }
}

fn read_record(path: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Publishes a small record atomically, so a reader never sees half of it.
fn write_record(path: &Path, record: &serde_json::Value) {
    let temporary = path.with_extension("tmp");
    if fs::write(&temporary, record.to_string()).is_ok() {
        let _ = fs::rename(&temporary, path);
    }
}

/// The archive's persisted identity and current revision for a diagnostic record. Diagnostics
/// never fail because the archive is unavailable: they report what they could observe.
fn archive_facts(root: &Path) -> (String, String) {
    let opened = Connection::open_with_flags(
        db_path(root),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    );
    match opened {
        Ok(conn) => {
            let id: Option<String> = conn
                .query_row(
                    "SELECT value FROM metadata WHERE key='archive_id'",
                    [],
                    |row| row.get(0),
                )
                .ok();
            let revision = link_index::revision(&conn)
                .map(|revision| revision.to_string())
                .unwrap_or_else(|_| "unknown".to_string());
            (id.unwrap_or_else(|| "unknown".to_string()), revision)
        }
        Err(_) => ("unavailable".to_string(), "unknown".to_string()),
    }
}

/// Writes this run's record and reports a previous record that has no normal exit record. The
/// report keeps every fact the previous run left. The startup launcher can record an observed
/// code while it still owns the child handle (R319).
fn begin_daemon_run(root: &Path, run_id: &str, parent_pid: u32) -> serde_json::Value {
    if let Some(previous) = read_record(&daemon_run_path(root)) {
        let exit_info = if previous["exit_code"].is_i64() { "observed" } else { "none" };
        let line = format!(
            "daemon abnormal exit: pid={} version={} archive={} revision={} started={} last_heartbeat={} panicked={} exit_info={exit_info} cause=unknown {}",
            record_field(&previous, "pid"),
            record_field(&previous, "version"),
            record_field(&previous, "archive_id"),
            record_field(&previous, "revision"),
            record_field(&previous, "started"),
            record_field(&previous, "last_heartbeat"),
            record_field(&previous, "panicked"),
            daemon_exit_fields(&previous),
        );
        let _ = log_event(root, &line);
        write_record(&daemon_last_exit_path(root), &previous);
    }
    let (archive_id, revision) = archive_facts(root);
    let record = serde_json::json!({
        "schema_version": 1,
        "run_id": run_id,
        "pid": std::process::id(),
        "parent_pid": parent_pid,
        "zt_mcp_owned_job": env::var_os("ZT_MCP_OWNED_JOB")
            .map_or_else(|| "unset".to_owned(), |value| value.to_string_lossy().into_owned()),
        "exit_code": serde_json::Value::Null,
        "version": VERSION,
        "archive_id": archive_id,
        "revision": revision,
        "started": unix_seconds(),
        "last_heartbeat": serde_json::Value::Null,
        "panicked": serde_json::Value::Null,
    });
    write_record(&daemon_run_path(root), &record);
    record
}

fn daemon_exit_fields(run: &serde_json::Value) -> String {
    let owned_job = run["zt_mcp_owned_job"].as_str().unwrap_or("unset");
    let exit_code = run["exit_code"].as_i64()
        .map_or_else(|| "none".to_owned(), |code| code.to_string());
    format!(
        "parent_pid={} zt_mcp_owned_job={} exit_code={exit_code}",
        record_field(run, "parent_pid"), owned_job.replace(['\r', '\n'], " "),
    )
}

fn record_daemon_exit_code(root: &Path, run_id: &str, code: i64) {
    // A new startup takes this lock before reserving its run. Only update the dead child's record.
    let Ok(_lifecycle) = lock_lifecycle(root) else {
        return;
    };
    if !DaemonState::read(root).is_ok_and(|state| state.is_some_and(|state| state.run_id() == run_id)) {
        return;
    }
    let path = daemon_run_path(root);
    if let Some(mut run) = read_record(&path)
        && run["run_id"].as_str() == Some(run_id)
    {
        run["exit_code"] = serde_json::json!(code);
        write_record(&path, &run);
    }
}

fn daemon_start_line(run: &serde_json::Value) -> String {
    format!(
        "daemon started pid={} version={} archive={} revision={}",
        record_field(run, "pid"),
        record_field(run, "version"),
        record_field(run, "archive_id"),
        record_field(run, "revision"),
    )
}

/// The daemon's normal exit paths, all of them: `zt down`, the machine ending the session, and
/// the daemon finding another service record. Each removes this run's record so the next start
/// does not mistake it for a disappearance (R318/R319).
fn end_daemon_run(root: &Path, run: &serde_json::Value, ended: Option<shutdown::SystemEnd>) {
    let reason = match ended {
        None => "requested",
        Some(shutdown::SystemEnd::LogOff) => "system-logoff",
        Some(shutdown::SystemEnd::Shutdown) => "system-shutdown",
    };
    let (_, revision) = archive_facts(root);
    let started = STARTED_AT.load(std::sync::atomic::Ordering::Relaxed);
    let uptime = unix_seconds().saturating_sub(started);
    let _ = log_event(
        root,
        &format!(
            "daemon stopped pid={} version={} archive={} revision={} exit=normal reason={reason} uptime_s={uptime}",
            record_field(run, "pid"),
            record_field(run, "version"),
            record_field(run, "archive_id"),
            revision,
        ),
    );
    let _ = fs::remove_file(daemon_run_path(root));
    let _ = fs::remove_file(daemon_last_exit_path(root));
}

/// The daemon's start time, shared with the exit line for its uptime.
static STARTED_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Set when the daemon is stopping, so the heartbeat thread ends before the exit record.
static DAEMON_STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One heartbeat a minute while a digest run is active (R318). An isolated test shortens it.
fn daemon_heartbeat_interval() -> Duration {
    let declared = isolated_test_switch("ZT_DAEMON_TEST_HEARTBEAT_MS")
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|millis| (50..=60_000).contains(millis));
    match declared {
        Some(millis) => Duration::from_millis(millis),
        None => Duration::from_secs(60),
    }
}

/// A switch that only an isolated test host may set: a temporary configuration directory and one
/// explicit test switch. An ordinary installation can never make the daemon panic or beat faster.
fn isolated_test_switch(name: &str) -> Option<String> {
    let config_dir = env::var_os("ZT_CONFIG_DIR")?;
    let config_dir = fs::canonicalize(&config_dir).ok()?;
    let temporary = fs::canonicalize(env::temp_dir()).ok()?;
    config_dir.starts_with(&temporary)
        .then(|| env::var(name).ok())
        .flatten()
}

/// The active-run marker a ledger-aware digest command refreshed, while its renewals are fresh.
fn fresh_active_run(root: &Path) -> Option<serde_json::Value> {
    let marker = read_record(&active_run_path(root))?;
    let renewed = marker
        .get("renewed")
        .or_else(|| marker.get("renewed_unix"))
        .and_then(serde_json::Value::as_u64)?;
    let ttl = marker
        .get("ttl_s")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(300)
        .clamp(30, 3600);
    (unix_seconds() <= renewed.saturating_add(ttl)).then_some(marker)
}

fn start_daemon_heartbeat(root: PathBuf, run: serde_json::Value) -> thread::JoinHandle<()> {
    DAEMON_STOP.store(false, std::sync::atomic::Ordering::Relaxed);
    let interval = daemon_heartbeat_interval();
    thread::spawn(move || {
        while !DAEMON_STOP.load(std::sync::atomic::Ordering::Relaxed) {
            // Sleep in slices, so a stopping daemon waits at most one slice for its exit record.
            let mut slept = Duration::ZERO;
            while slept < interval && !DAEMON_STOP.load(std::sync::atomic::Ordering::Relaxed) {
                let slice = Duration::from_millis(100).min(interval - slept);
                thread::sleep(slice);
                slept += slice;
            }
            if DAEMON_STOP.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let Some(marker) = fresh_active_run(&root) else {
                continue;
            };
            let now = unix_seconds();
            let renewed = marker
                .get("renewed")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(now);
            let (archive_id, revision) = archive_facts(&root);
            let mut current = run.clone();
            current["last_heartbeat"] = serde_json::json!(now);
            write_record(&daemon_run_path(&root), &current);
            let _ = log_event(
                &root,
                &format!(
                    "daemon heartbeat pid={} version={} archive={archive_id} revision={revision} run={} unit={} marker_age_s={}",
                    record_field(&run, "pid"),
                    record_field(&run, "version"),
                    record_field(&marker, "run_id"),
                    record_field(&marker, "unit"),
                    now.saturating_sub(renewed),
                ),
            );
        }
    })
}

fn stop_daemon_heartbeat(handle: thread::JoinHandle<()>) {
    DAEMON_STOP.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = handle.join();
}

/// R318: a panic is logged with the daemon's identity and where it happened, the run record is
/// marked as panicked, and the default hook still runs so the message is not lost.
fn install_daemon_panic_hook(root: &Path, run: &serde_json::Value) {
    let previous = std::panic::take_hook();
    let root = root.to_path_buf();
    let exit_fields = daemon_exit_fields(run);
    std::panic::set_hook(Box::new(move |info| {
        let (archive_id, revision) = archive_facts(&root);
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_string());
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_else(|| "unknown".to_string());
        let _ = log_event(
            &root,
            &format!(
                "daemon panic: pid={} version={} archive={archive_id} revision={revision} message={} location={location} {exit_fields}",
                std::process::id(),
                VERSION,
                message.replace(['\n', '\r'], " "),
            ),
        );
        if let Some(mut run) = read_record(&daemon_run_path(&root)) {
            run["panicked"] = serde_json::json!(unix_seconds());
            write_record(&daemon_run_path(&root), &run);
        }
        previous(info);
    }));
}

fn panic_probe_enabled() -> bool {
    env::var_os("ZT_DAEMON_TEST_FAULT").is_some()
        && isolated_test_switch("ZT_DAEMON_TEST_FAULT").as_deref() == Some("panic")
}

fn panic_probe_ack_path(root: &Path) -> PathBuf {
    root.join("zt.daemon.test.ready")
}

/// The isolated panic fixture models a daemon dying after its caller observed it live.
fn panic_probe(root: &Path, run_id: &str, pid: u32) {
    if !panic_probe_enabled() {
        return;
    }
    let ack = panic_probe_ack_path(root);
    let deadline = Instant::now() + START_TIMEOUT;
    while owns_service(root, run_id, pid) && Instant::now() < deadline {
        if fs::read_to_string(&ack).is_ok_and(|observed| observed == run_id) {
            let _ = fs::remove_file(&ack);
            panic!("daemon fault probe");
        }
        thread::sleep(SERVICE_POLL);
    }
}

fn owns_service(root: &Path, run_id: &str, pid: u32) -> bool {
    recorded_pid(root) == Some(pid)
        && matches!(
            DaemonState::read(root),
            Ok(Some(DaemonState::Ready { run_id: current, pid: owner, .. }))
                if current == run_id && owner == pid
        )
}

fn mark_stopping(root: &Path, run_id: String) -> Result<()> {
    DaemonState::Stopping { run_id }.write(root)?;
    gui::clear_record(root);
    remove_if_present(&service_path(root))
}

fn finish_daemon(root: &Path, run_id: &str) -> Result<()> {
    let _lifecycle = lock_lifecycle(root)?;
    if let Some(state @ (DaemonState::Ready { .. } | DaemonState::Stopping { .. })) =
        DaemonState::read(root)?
        && state.run_id() == run_id
    {
        remove_if_present(&service_state_path(root))?;
    }
    Ok(())
}

/// The system also ends the user's Sessions, so this transition skips the open-Session check.
fn stop_for_system(root: &Path, run_id: &str, pid: u32, end: shutdown::SystemEnd) {
    let stopped = (|| -> Result<()> {
        let _lifecycle = lock_lifecycle(root)?;
        if owns_service(root, run_id, pid) {
            mark_stopping(root, run_id.to_owned())?;
        }
        Ok(())
    })();
    match stopped {
        Ok(()) => log_event(root, &format!("service stopped: {}", end.describe())).ok(),
        Err(error) => log_event(root, &format!("system stop failed: {error:#}")).ok(),
    };
}

fn stop_service(root: &Path) -> Result<bool> {
    if !root.is_dir() {
        return Ok(false);
    }
    let deadline = Instant::now() + STOP_SESSION_TIMEOUT;
    loop {
        let lifecycle = lock_lifecycle(root)?;
        let state = DaemonState::read(root)?;
        let starting = matches!(state.as_ref(), Some(DaemonState::Starting { .. }));
        let run_id = state.as_ref().map(|state| state.run_id().to_owned());
        let run_id = match service_view(root, state, lifetime_held(root)?) {
            ServiceView::Starting(run_id) => run_id,
            ServiceView::Ready(ready) => run_id.unwrap_or_else(|| format!("legacy-{}", ready.pid)),
            ServiceView::Stale(pid) => {
                clear_stale_service(root, pid)?;
                return Ok(false);
            }
            // Even a launch that timed out can still have a child waiting to be elected.
            ServiceView::Down => match run_id.filter(|_| starting) {
                Some(run_id) => run_id,
                None => return Ok(false),
            },
        };
        if let Some(sessions) = session::try_hold_registration(root)? {
            let count = sessions.prune()?.len();
            if count > 0 {
                bail!("cannot stop service while {count} session(s) are open");
            }
            mark_stopping(root, run_id)?;
            drop(sessions);
            drop(lifecycle);
            return Ok(true);
        }
        // A whole-archive delete may hold registration while waiting for confirmation.
        drop(lifecycle);
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("cannot stop service: timed out waiting for the Session-registration lock");
        }
        thread::sleep(STOP_SESSION_RETRY.min(remaining));
    }
}

/// Wait until no daemon holds the archive's lifetime lock. Returns `true` if a stopping daemon
/// was still holding the lock (or lifecycle guard) when the wait began.
fn wait_for_service_stop(root: &Path) -> Result<bool> {
    let path = root.join("zt.daemon.lifecycle.lock");
    if !path.exists() && !daemon_lock_path(root).exists() {
        return Ok(false);
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut waited = false;
    loop {
        let lifecycle = open_service_lock(&path)?;
        match lifecycle.try_lock() {
            Ok(()) if lifetime_held(root)? != Some(true) => return Ok(waited),
            Ok(()) | Err(fs::TryLockError::WouldBlock) => {
                waited = true;
            }
            Err(fs::TryLockError::Error(error)) => {
                return Err(error).with_context(|| format!("lock {}", path.display()));
            }
        }
        drop(lifecycle);
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("timed out waiting for the service to stop and release its archive handles");
        }
        thread::sleep(Duration::from_millis(25).min(remaining));
    }
}

fn cmd_down() -> Result<()> {
    let root = match Config::load()?.archive_root {
        Some(root) => root,
        None => {
            println!("service already stopped");
            return Ok(());
        }
    };
    if stop_service(&root)? {
        wait_for_service_stop(&root)?;
        log_event(&root, "service stop requested").ok();
        println!("service stopped");
    } else if root.is_dir() && wait_for_service_stop(&root)? {
        println!("service stopped");
    } else {
        println!("service already stopped");
    }
    Ok(())
}

fn cmd_status(quick: bool) -> Result<()> {
    let config = Config::load()?;
    let Some(root) = config.archive_root else {
        println!("state: down");
        println!("archive_root: <unset>");
        if !quick && let Some(line) = autostart::status_line() {
            println!("{line}");
        }
        return Ok(());
    };
    let ready = running_service(&root);
    println!("state: {}", if ready.is_some() { "up" } else { "down" });
    if let Some(ready) = ready {
        println!("pid: {}", ready.pid);
        if let Some(gui) = ready.gui {
            println!("{}", gui.line());
        }
    }
    println!("archive_root: {}", root.display());
    println!("sqlite: {}", db_path(&root).display());
    println!("revision: {}", archive_facts(&root).1);
    if let Some(run) = read_record(&daemon_run_path(&root)) {
        println!(
            "daemon: version={} started={} last_heartbeat={}",
            record_field(&run, "version"),
            record_field(&run, "started"),
            record_field(&run, "last_heartbeat"),
        );
    }
    // R319: the last run that ended without a normal exit record, with its preserved facts. A
    // normal exit clears this, so an operator sees the abnormal end until it is explained.
    if let Some(previous) = read_record(&daemon_last_exit_path(&root)) {
        println!(
            "last_exit: abnormal pid {} version {} revision {} started {} panicked {} (no normal exit record; see zt.log)",
            record_field(&previous, "pid"),
            record_field(&previous, "version"),
            record_field(&previous, "revision"),
            record_field(&previous, "started"),
            record_field(&previous, "panicked"),
        );
    }
    if quick {
        return Ok(());
    }
    match card_counts(&root) {
        Ok(counts) => println!("cards: {}", counts.total),
        Err(error) => println!("cards: unavailable ({error:#})"),
    }
    println!("{}", lock_status_line(&root));
    println!("sessions: {}", session::session_count(&root));
    if let Some(line) = autostart::status_line() {
        println!("{line}");
    }
    Ok(())
}

/// The `locks:` line of ordinary status (R233–R235, S08-AC04): the active Locked trees, their member
/// snapshot rows and the distinct pinned target rows, with the full comparison that alone licenses
/// the words `integrity ok`. A database or read error is reported as unavailable, never converted
/// into a healthy zero-Lock result (R235).
fn lock_status_line(root: &Path) -> String {
    if !db_path(root).exists() {
        return "locks: unavailable (no archive database yet)".to_string();
    }
    read_lock_status(root).unwrap_or_else(|error| format!("locks: unavailable ({error:#})"))
}

/// Audit the coordinate storage in one snapshot, even when the service is down.
fn cmd_status_check_coords() -> Result<()> {
    let config = Config::load()?;
    let Some(root) = config.archive_root else {
        println!("state: down");
        println!("archive_root: <unset>");
        println!("coordinates: unavailable (archive_root is unset)");
        bail!("archive_root is unset");
    };
    println!("archive_root: {}", root.display());

    // One read transaction: a tree deleted between two of the check's queries is no fault.
    let report = open_existing_db(&root).and_then(|conn| {
        let read = conn.unchecked_transaction()?;
        // Detect schema read errors before coord::check probes whether coordinates are installed.
        coord::table_exists(&read, "card_identity").context("read coordinate schema")?;
        let report = coord::check(&read)?;
        read.commit()?;
        Ok(report)
    });
    let report = match report {
        Ok(report) => report,
        Err(error) => {
            println!("coordinates: unavailable ({error:#})");
            return Err(error);
        }
    };
    if report["installed"] == false {
        println!("coordinates: not installed");
    } else if report["ok"] == true {
        println!("coordinates: ok");
    } else {
        let faults = report["faults"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        println!("coordinates: {} fault(s)", faults.len());
        for fault in faults {
            println!("coordinate fault: {fault}");
        }
        bail!("coordinate integrity check failed");
    }
    Ok(())
}

fn read_lock_status(root: &Path) -> Result<String> {
    let conn = open_db(root)?;
    let scope = tree_lock::scope(&conn)?;
    let integrity = tree_lock::check(&conn)?;
    Ok(scope.line(&integrity))
}

/// `zt status --check-locks` (R291, S06-AC06): the full integrity comparison, with any newly
/// observed fault recorded once under the edit lock, then exit 1 on a current or latched fault of an
/// active Lock. A healthy archive is only read. A run that finds a fault but cannot hold the edit
/// lock says so and also exits 1: it may not report a health it did not record (R295). The status
/// check never queues behind a writer; rerun it when the writer is done. It first prints the active
/// Lock scope as its own `locks:` line (R236, S08-AC05).
fn cmd_status_check_locks() -> Result<()> {
    let config = Config::load()?;
    let Some(root) = config.archive_root else {
        println!("state: down");
        println!("archive_root: <unset>");
        println!("integrity: unavailable (archive_root is unset)");
        std::process::exit(1);
    };
    println!("archive_root: {}", root.display());
    let checked = (|| -> Result<(tree_lock::Scope, tree_lock::Integrity, usize, tree_lock::Integrity)> {
        let conn = crate::open_existing_db(&root)?;
        let scope = tree_lock::scope(&conn)?;
        let integrity = tree_lock::check(&conn)?;
        if !integrity.needs_recording() {
            // Nothing new to store: a latch is already stored evidence, so one comparison answers
            // both what was found and what the panel will show.
            let after = integrity.clone();
            return Ok((scope, integrity, 0, after));
        }
        let _lock = acquire_edit_lock(&root, "status --check-locks")?;
        let tx = conn.unchecked_transaction()?;
        let fresh = tree_lock::check(&tx)?;
        let recorded = tree_lock::record_faults_tx(&tx, &fresh)?;
        tx.commit()?;
        // The latches the service will show include the events this run just wrote.
        let after = tree_lock::check(&conn)?;
        Ok((scope, fresh, recorded, after))
    })();
    let (scope, integrity, recorded, after) = match checked {
        Ok(checked) => checked,
        Err(error) => {
            println!("integrity: unavailable ({error:#})");
            println!("recording: failed; no fault evidence was stored");
            std::process::exit(1);
        }
    };
    println!("{}", scope.counts());
    println!("integrity: {}", if after.ok() { "ok" } else { "faulted" });
    println!("recorded: {recorded} new fault event(s)");
    for fault in &integrity.faults {
        println!("fault: {}", fault_line(fault));
    }
    for latched in &after.latched {
        println!(
            "latched: lock {} {} {} recorded {}",
            latched.lock_id,
            latched.kind,
            latched.card.as_deref().unwrap_or("-"),
            latched.at
        );
    }
    // A latched fault stays unhealthy until the owner unlocks or relocks, so the exit code follows
    // the same rule the panel does (R289, S06-AC05).
    if !after.ok() {
        std::process::exit(1);
    }
    Ok(())
}

/// One current fault as a single line, with the expected and observed fact that explains it.
fn fault_line(fault: &tree_lock::Fault) -> String {
    let scope = match fault.lock_id {
        Some(lock_id) => format!("lock {lock_id}"),
        None => "schema".to_string(),
    };
    let mut line = format!("{scope} {} {}: {}", fault.kind, fault.subject, fault.detail);
    if let Some(expected) = &fault.expected {
        line.push_str(&format!("; expected {expected}"));
    }
    if let Some(actual) = &fault.actual {
        line.push_str(&format!("; found {actual}"));
    }
    line
}

fn cmd_stats() -> Result<()> {
    let root = require_service_up()?;
    let counts = card_counts(&root)?;
    println!("total: {}", counts.total);
    println!("topics: {}", counts.topics);
    println!("regular: {}", counts.regular);
    println!("literature: {}", counts.literature);
    Ok(())
}

fn cmd_workspaces() -> Result<()> {
    let root = require_service_up()?;
    let conn = open_db(&root)?;
    let cards = load_cards(&conn)?;
    for workspace in Workspace::ALL {
        let counts = workspace::counts(&cards, workspace);
        println!(
            "{} ({}): {} topic trees, {} literature trees, {} cards; MCP access: {}",
            workspace.id(),
            workspace.label(),
            counts.topic_trees,
            counts.literature_trees,
            counts.cards,
            if Access::Agent.can_write(workspace) {
                "read-write"
            } else {
                "read-only"
            }
        );
    }
    Ok(())
}

fn cmd_dump() -> Result<()> {
    let root = require_service_up()?;
    dump::run(&root, || dump_view(&root))
}

/// What a dump holds, read in one read transaction: the Cards, the next Topic id, the archive
/// identity and revision, and the Lock history with its integrity evidence all describe the same
/// archive state (R314, S13-AC01). In WAL mode a read transaction sees one committed state while
/// other clients write, so a dump takes no edit lock and never refuses because a write is under
/// way (#253). The dump module only serializes what this view read.
fn dump_view(root: &Path) -> Result<dump::View> {
    let conn = open_db(root)?;
    let view = conn.unchecked_transaction()?;
    let cards = load_cards(&view)?
        .into_iter()
        .map(|card| {
            if card.is_lit {
                Ok(dump::DumpCard::literature(
                    card.address,
                    card.workspace,
                    card.bibtex
                        .context("Literature Card is missing its BibTeX metadata")?,
                    card.text.to_string(),
                )
                .with_literature_type(literature::stored_type(&view, card.row_id)?))
            } else {
                Ok(
                    dump::DumpCard::new(card.address, card.workspace, card.card_type, card.text.to_string())
                        .with_term_name(card.term_name)
                        .with_part(card.facet, card.emphasis)
                        .with_level(card.level)
                        .with_form(card.form)
                        .with_hub_level(card.hub_level),
                )
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let next_topic_id = next_topic_id(&view)?;
    let locks = tree_lock::dump_export(&view)?;
    // The coordinate storage of the same read: identities, handles, trees, stations, connections.
    let coordinates = coord::dump_export(&view)?;
    let _ = view.rollback();
    Ok((cards, next_topic_id, locks, coordinates))
}

/// `zt clear` is now `zt del --all` (R245). The notice needs no service, asks nothing and deletes
/// nothing; the next release removes the handler and leaves an unknown command.
fn cmd_clear() -> Result<()> {
    bail!("zt clear is now `zt del --all`")
}

/// `zt version --json` (S28, #170, US093): this build's own version and capability contract. The
/// executable, checker, rule, diagnostic and archive-schema versions are separate contracts, so a
/// release check reads each one from the build that carries it instead of inferring one from
/// another. The workflow build version is not a property of this binary: the installed frozen
/// registry holds it.
fn cmd_version_json() -> Result<()> {
    let capabilities = zt_check::contract::Capabilities::current();
    let value = serde_json::json!({
        "zt": VERSION,
        "checker": zt_check::VERSION,
        "rule_version": zt_check::contract::RULE_VERSION,
        "diagnostic_schema": zt_check::contract::DIAGNOSTIC_SCHEMA,
        "applicability_version": zt_check::contract::APPLICABILITY_VERSION,
        "schema": tree_lock::SCHEMA_VERSION,
        "capabilities": {
            "term_links": capabilities.term_links,
            "term_cards": capabilities.term_cards,
        },
    });
    println!("{}", serde_json::to_string(&value)?);
    Ok(())
}

fn cmd_help() -> Result<()> {
    let up = Config::load()?
        .archive_root
        .as_ref()
        .map(|root| is_service_up(root))
        .unwrap_or(false);
    println!("zt commands:");
    println!("  zt status --quick");
    println!("  zt status --check-coords");
    println!("  zt status --check-links");
    println!("  zt status --check-locks");
    println!("  zt reindex");
    println!("  zt up");
    println!("  zt down");
    println!("  zt status");
    println!("  zt autostart [on|off]");
    println!("  zt version");
    println!("  zt version --json");
    println!("  zt help");
    println!("  zt config show");
    println!("  zt config policy");
    println!("  zt config set archive_root <path>");
    println!("  zt config set mcp_artifact_roots <roots|off|default>");
    println!("  zt config set gate.<workspace>.<rule> block|advise|off|default");
    println!("  zt config set gui_search|gui_ask|gui_reply on|off");
    println!("  zt scholar [status|pair [--rotate]|unpair|tools]");
    println!("  zt scholar call <tool> [<json-arguments>]");
    println!("  zt scholar sql [--db archive|vectors] [--limit <n>] <sql>");
    println!("  zt scholar file <file-id> [--out <path>]");
    println!("  zt scholar figures <work-id>");
    println!("  zt scholar figure <file-id> <path> [--caption <text>]");
    println!(
        "  zt scholar export [--scholar <id>] [--format json|csv|bibtex] [--view profile|combined] [--out <path>]"
    );
    println!("  zt artifact add|info|prune");
    if up {
        println!("  zt");
        println!("  zt gui [--open]");
        println!("  zt t [--ws <workspace>] <title>");
        println!("  zt l [--ws <workspace>]");
        println!("  zt n --at <target> [--type <type>] [--term <name>]");
        println!("  zt b --at <location> [--type <type>] [--term <name>]");
        println!("  zt e --at <location> [--type <type>] [--term <name>]");
        println!("  zt e --at <citation-key> --part metadata");
        println!("  zt e --at <citation-key> --part text");
        println!("  zt del --at <target>");
        println!("  zt del --at <tree-root> --keep-root");
        println!("  zt del --all");
        println!("  zt mv --at <location> [--alone] <new-location>");
        println!("  zt mv --at <location> [--alone] --before <location>");
        println!("  zt ins --at <location> [--type <type>] [--term <name>]");
        println!("  zt apply <plan.json> [--preview]");
        println!("  zt stats");
        println!("  zt ws");
        println!("  zt mcp");
        println!("  zt lsbk");
        println!("  zt dp");
        println!("  zt export <tree> [--out <folder>]");
    }
    Ok(())
}

enum EditOutcome {
    Saved(String),
    Canceled,
}

fn run_editor(initial_text: &str) -> Result<EditOutcome> {
    run_editor_with_suffix(initial_text, ".zt.md")
}

fn run_editor_with_suffix(initial_text: &str, suffix: &str) -> Result<EditOutcome> {
    let editor = env::var("EDITOR").context("EDITOR is not set")?;
    let mut temp = tempfile::Builder::new().suffix(suffix).tempfile()?;
    temp.write_all(initial_text.as_bytes())?;
    temp.flush()?;
    let temp_path = temp.into_temp_path();
    let path = temp_path.to_path_buf();
    let mut parts = editor.split_whitespace();
    let command = parts.next().context("EDITOR is empty")?;
    let args: Vec<&str> = parts.collect();
    let status = Command::new(command)
        .args(args)
        .arg(&path)
        .status()
        .with_context(|| format!("failed to run editor `{editor}`"))?;
    if !status.success() {
        return Ok(EditOutcome::Canceled);
    }
    let edited = fs::read_to_string(&path)?;
    drop(temp_path);
    Ok(EditOutcome::Saved(edited))
}

fn shell_create_literature(workspace: Workspace) -> Result<()> {
    let root = require_service_up()?;
    let mut metadata_buffer = String::new();
    let (bibtex, metadata) = loop {
        let EditOutcome::Saved(edited) = run_editor_with_suffix(&metadata_buffer, ".bib")? else {
            return Ok(());
        };
        match literature::parse_metadata(&edited) {
            Ok(metadata) => {
                let conn = open_existing_db(&root)?;
                if !citation_key_exists_case_insensitive(&conn, &metadata.citation_key)? {
                    break (edited, metadata);
                }
                eprintln!("Literature Card `{}` already exists", metadata.citation_key);
            }
            Err(error) => eprintln!("{error:#}"),
        }
        metadata_buffer = edited;
    };
    let initial_text = card::card_template(&metadata.title);
    let EditOutcome::Saved(edited_text) = run_editor(&initial_text)? else {
        return Ok(());
    };
    let parsed = parse_literature_edit_text(&edited_text)?;
    let text = compose_card_text(&metadata.title, &parsed.body, "");
    validate_card_artifacts(&root, None, &text)?;
    let _lock = acquire_edit_lock(&root, "create_literature")?;
    let mut conn = open_existing_db(&root)?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    validate_card_artifacts(&root, None, &text)?;
    let accepted = insert_literature_card_tx(&tx, &metadata.citation_key, workspace, &bibtex, &text)?;
    ops::finish_card_creation(&tx, &metadata.citation_key)?;
    tx.commit()?;
    print_warnings(&accepted);
    println!("{}", metadata.citation_key);
    Ok(())
}

/// Print the warnings of an accepted write to the diagnostic stream, keeping stdout the
/// machine-readable result (R0176).
fn print_warnings(accepted: &gate::Accepted) {
    for line in accepted.lines() {
        eprintln!("check: {line}");
    }
}

fn shell_create_topic(workspace: Workspace, title: &str) -> Result<()> {
    let root = require_service_up()?;
    if title.trim().is_empty() || title.contains('\n') || title.contains('\r') {
        bail!("topic title must be non-empty single-line text");
    }
    match run_editor(&topic_template(title))? {
        EditOutcome::Canceled => Ok(()),
        EditOutcome::Saved(text) => {
            validate_card_artifacts(&root, None, &text)?;
            let _lock = acquire_edit_lock(&root, "create_topic")?;
            let mut conn = open_existing_db(&root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let (location, accepted) = save_topic_tx(&tx, &root, workspace, &text)?;
            tx.commit()?;
            print_warnings(&accepted);
            println!("{location}");
            Ok(())
        }
    }
}

fn save_topic_tx(conn: &Connection, root: &Path, workspace: Workspace, text: &str) -> Result<(String, gate::Accepted)> {
    validate_card_artifacts(root, None, text)?;
    let (location, accepted) = ops::create_topic_tx(conn, Access::Owner, workspace, text)?;
    ops::finish_card_creation(conn, &location)?;
    Ok((location, accepted))
}

fn shell_create_direct(at: &str, typed: TypeArgs) -> Result<()> {
    shell_create_successor(at, typed, ops::Successor::Direct, "create_direct")
}

fn shell_create_side(at: &str, typed: TypeArgs) -> Result<()> {
    shell_create_successor(at, typed, ops::Successor::Side, "create_side")
}

fn available_successor(
    conn: &Connection,
    parent: &Card,
    kind: ops::Successor,
) -> Result<String> {
    let location = match kind {
        ops::Successor::Direct => {
            let location = direct_successor(&parent.address)?;
            if location_exists(conn, &location)? {
                bail!("direct successor already exists: {location}");
            }
            location
        }
        ops::Successor::Side => {
            ensure_side_parent(parent)?;
            next_side_successor(conn, &parent.address, &BTreeSet::new())?
        }
    };
    tree_lock::ensure_unlocked(conn, tree_lock::Change::CreateAt(&location))?;
    Ok(location)
}

fn verify_successor(
    conn: &Connection,
    parent: &Card,
    kind: ops::Successor,
    location: &str,
) -> Result<()> {
    if available_successor(conn, parent, kind)? != location {
        bail!("the successor slot changed while the editor was open; run the command again");
    }
    Ok(())
}

fn save_successor_tx(
    conn: &Connection,
    root: &Path,
    parent: &Card,
    location: &str,
    meta: &CreateMeta,
    text: &str,
) -> Result<gate::Accepted> {
    validate_card_artifacts(root, None, text)?;
    let accepted = insert_card_tx_with_meta(conn, location, false, parent.workspace, meta, text)?;
    ops::finish_card_creation(conn, location)?;
    Ok(accepted)
}

fn shell_create_successor(
    at: &str,
    typed: TypeArgs,
    kind: ops::Successor,
    operation: &'static str,
) -> Result<()> {
    let (card_type, term) = typed.create()?;
    let root = require_service_up()?;
    let (home, location) = {
        let _lock = acquire_edit_lock(&root, operation)?;
        let conn = open_db(&root)?;
        let snapshot = conn.unchecked_transaction()?;
        let parent = load_card(&snapshot, at)?;
        let location = available_successor(&snapshot, &parent, kind)?;
        (CardHome::capture(&snapshot, &parent)?, location)
    };
    match run_editor(&regular_template())? {
        EditOutcome::Canceled => Ok(()),
        EditOutcome::Saved(text) => {
            validate_card_artifacts(&root, None, &text)?;
            let _lock = acquire_edit_lock(&root, operation)?;
            let mut conn = open_existing_db(&root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let parent = home.verify(&tx)?;
            verify_successor(&tx, &parent, kind, &location)?;
            let meta = CreateMeta { card_type, term, ..CreateMeta::default() };
            let accepted = save_successor_tx(&tx, &root, &parent, &location, &meta, &text)?;
            tx.commit()?;
            print_warnings(&accepted);
            println!("{location}");
            Ok(())
        }
    }
}

/// The live Card row and its Home at the time a command was prepared.
#[derive(Clone, Debug, Eq, PartialEq)]
struct CardHome {
    card_id: String,
    row_id: i64,
    filing_coord_id: Option<String>,
    home_tree_id: Option<String>,
    address: String,
}

impl CardHome {
    fn capture(conn: &Connection, card: &Card) -> Result<Self> {
        let card_id = coord::card_id_of_row(conn, card.row_id)?;
        Self::resolve(conn, &card_id)?.context("Card has no live Home")
    }

    fn resolve(conn: &Connection, card_id: &str) -> Result<Option<Self>> {
        let Some(identity) = coord::identity(conn, card_id)? else {
            return Ok(None);
        };
        let Some(row_id) = identity.card_row.filter(|_| identity.live) else {
            return Ok(None);
        };
        let filing = connection::filing_row(conn, &identity)?;
        let address = coord::address_of_card_id(conn, card_id)?.context("live Card has no address")?;
        Ok(Some(Self {
            card_id: identity.card_id,
            row_id,
            filing_coord_id: identity.filing_coord_id,
            home_tree_id: Some(filing.tree_id),
            address,
        }))
    }

    fn verify(&self, conn: &Connection) -> Result<Card> {
        if Self::resolve(conn, &self.card_id)?.as_ref() != Some(self) {
            bail!("Card `{}` changed while the editor was open; reopen it to edit", self.address);
        }
        connection::card_by_row(conn, self.row_id)
    }
}

struct EditorTarget {
    home: CardHome,
    fingerprint: String,
}

impl EditorTarget {
    fn capture(conn: &Connection, card: &Card) -> Result<Self> {
        tree_lock::ensure_unlocked(conn, tree_lock::Change::Edit(card.row_id))?;
        Ok(Self {
            home: CardHome::capture(conn, card)?,
            fingerprint: card::authored_fingerprint(card)?,
        })
    }

    fn verify(&self, tx: &Connection, before: &Card) -> Result<Card> {
        let card = self.home.verify(tx)?;
        if card.workspace != before.workspace
            || card.bibtex != before.bibtex
            || card::authored_fingerprint(&card)? != self.fingerprint
        {
            bail!("Card `{}` changed while the editor was open; reopen it to edit", before.address);
        }
        tree_lock::ensure_unlocked(tx, tree_lock::Change::Edit(card.row_id))?;
        Ok(card)
    }
}

/// Repeat the file check under the edit lock against the live Card at commit time.
fn validate_card_artifacts(root: &Path, before: Option<&str>, proposed: &str) -> Result<()> {
    if !proposed.contains("![") {
        return Ok(());
    }
    let before_card = before.map(parse_card_text).transpose()?;
    let proposed_card = parse_card_text(proposed)?;
    archive::refuse_new_card_title_artifacts(
        before_card.as_ref().zip(before).map(|(card, text)| (card.title.as_str(), text)),
        &proposed_card.title,
        proposed,
    )?;
    artifact::require_present_with_ratchet(root, before, proposed, None)
}

fn validate_metadata_artifacts(root: &Path, before: &Card, proposed_title: &str) -> Result<()> {
    let stored = parse_card_text(&before.text)?;
    if stored.title == proposed_title {
        return Ok(());
    }
    let proposed = compose_card_text(proposed_title, &stored.body, "");
    validate_card_artifacts(root, Some(&before.text), &proposed)
}

fn save_editor_text_tx(
    tx: &Connection,
    root: &Path,
    card: &Card,
    edited: &str,
    change: ops::TypeChange,
) -> Result<gate::Accepted> {
    if card.is_lit {
        gate::validate_level_and_form(card.level, card.form)?;
        let metadata = literature::parse_metadata(
            card.bibtex.as_deref().context("Literature Card is missing its BibTeX metadata")?,
        )?;
        let parsed = parse_literature_edit_text(edited)?;
        let stored = parse_card_text(&card.text)?;
        if parsed.body == stored.body && metadata.title == stored.title {
            return Ok(gate::Accepted::none());
        }
        let text = compose_card_text(&metadata.title, &parsed.body, "");
        validate_card_artifacts(root, Some(&card.text), &text)?;
        let accepted = gate::check_proposed(
            tx,
            &gate::Candidate::edit(card, &text, CardType::Idea, None, None, None, None, None),
        )?;
        let (title, is_restatement) = card_title_meta(&text)?;
        let mut changes = link_index::Changes::default();
        let card_id = coord::card_id_of_row(tx, card.row_id)?;
        coord::collect_card_trees(tx, &card_id, changes.dirty_trees_mut())?;
        if title != stored.title {
            changes.dirty_trees_mut().mark_connection_list();
        }
        tx.execute(
            "UPDATE cards SET text = ?1, card_title = ?2, is_restatement = ?3 WHERE row_id = ?4",
            rusqlite::params![text, title, is_restatement, card.row_id],
        )?;
        changes.resync(tx, &card.address)?;
        changes.finish(tx)?;
        return Ok(accepted);
    }
    validate_card_artifacts(root, Some(&card.text), edited)?;
    let (_, accepted) =
        ops::edit_and_finish_tx(tx, Access::Owner, &card.address, Some(edited), change, None)?;
    Ok(accepted)
}

fn shell_edit(at: &str, part: Option<EditPart>, typed: TypeArgs) -> Result<()> {
    let root = require_service_up()?;
    let (card, target) = {
        let _lock = acquire_edit_lock(&root, "edit")?;
        let conn = open_db(&root)?;
        let card = load_card(&conn, at)?;
        let target = EditorTarget::capture(&conn, &card)?;
        (card, target)
    };
    if card.is_lit {
        if typed.card_type.is_some() || typed.term.is_some() {
            bail!("a Literature Card is always an Idea Card; --type and --term apply to Regular Cards");
        }
        return match part {
            Some(EditPart::Metadata) => shell_edit_literature_metadata(&root, &target, &card),
            Some(EditPart::Text) => shell_edit_literature_text(&root, &target, &card),
            None => bail!("Literature Card editing requires --part metadata or --part text"),
        };
    }
    if part.is_some() {
        bail!("--part is valid only when editing a Literature Card");
    }
    // An explicit type must be legal for this Card before the editor opens.
    if let Some(card_type) = typed.card_type {
        crate::card_type::ensure_allowed(&card, card_type)?;
        term::ensure_on_type(typed.term.clone().flatten().as_deref(), card_type)?;
    }
    let change = crate::ops::TypeChange {
        card_type: typed.card_type,
        term: typed.term,
        ..crate::ops::TypeChange::default()
    };
    match run_editor(&card.text)? {
        EditOutcome::Canceled => Ok(()),
        EditOutcome::Saved(text) => {
            validate_card_artifacts(&root, Some(&card.text), &text)?;
            let _lock = acquire_edit_lock(&root, "edit")?;
            let mut conn = open_existing_db(&root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let current = target.verify(&tx, &card)?;
            let accepted = save_editor_text_tx(&tx, &root, &current, &text, change)?;
            tx.commit()?;
            print_warnings(&accepted);
            Ok(())
        }
    }
}

fn shell_edit_literature_text(root: &Path, target: &EditorTarget, card: &Card) -> Result<()> {
    match run_editor(&card.text)? {
        EditOutcome::Canceled => Ok(()),
        EditOutcome::Saved(edited) => {
            let draft = parse_literature_edit_text(&edited)?;
            artifact::require_present_with_ratchet(root, Some(&card.text), &draft.body, None)?;
            let _lock = acquire_edit_lock(root, "edit")?;
            let mut conn = open_existing_db(root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let current = target.verify(&tx, card)?;
            let accepted = save_editor_text_tx(&tx, root, &current, &edited, ops::TypeChange::default())?;
            tx.commit()?;
            print_warnings(&accepted);
            Ok(())
        }
    }
}

fn shell_edit_literature_metadata(root: &Path, target: &EditorTarget, card: &Card) -> Result<()> {
    let citation_key = card
        .citation_key
        .as_deref()
        .context("Literature Card is missing its Citation key")?;
    let mut buffer = card
        .bibtex
        .clone()
        .context("Literature Card is missing its BibTeX metadata")?;
    loop {
        let EditOutcome::Saved(edited) = run_editor_with_suffix(&buffer, ".bib")? else {
            return Ok(());
        };
        let metadata = match literature::parse_metadata(&edited) {
            Ok(metadata) => metadata,
            Err(error) => {
                eprintln!("{error:#}");
                buffer = edited;
                continue;
            }
        };
        let renaming = metadata.citation_key != citation_key;
        validate_metadata_artifacts(root, card, &metadata.title)?;
        let rename_preview = if renaming {
            let lines = {
                let conn = open_existing_db(root)?;
                let snapshot = conn.unchecked_transaction()?;
                let current = target.verify(&snapshot, card)?;
                if metadata.citation_key.eq_ignore_ascii_case(citation_key)
                    || citation_key_conflicts(&snapshot, &metadata.citation_key, current.row_id)?
                {
                    eprintln!(
                        "Citation key `{}` conflicts with an existing Literature Card",
                        metadata.citation_key
                    );
                    buffer = edited;
                    continue;
                }
                citation_rename_lines(&snapshot, citation_key, &metadata.citation_key)?
            };
            for line in &lines {
                println!("{line}");
            }
            let stdin = io::stdin();
            let mut input = stdin.lock();
            read_confirmation(&mut input, "move")?;
            Some(lines)
        } else {
            None
        };
        let _lock = acquire_edit_lock(root, "edit")?;
        let mut conn = open_existing_db(root)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current = target.verify(&tx, card)?;
        validate_metadata_artifacts(root, &current, &metadata.title)?;
        gate::validate_level_and_form(current.level, current.form)?;
        let mapping = if let Some(preview) = rename_preview {
            let mapping = citation_rename_mapping(&tx, citation_key, &metadata.citation_key)?;
            if citation_rename_lines_mapped(&tx, &mapping)? != preview {
                bail!("the Citation key rename changed during confirmation; reopen the Card to edit");
            }
            Some(mapping)
        } else {
            None
        };
        let accepted = ops::edit_literature_metadata_tx(
            &tx,
            root,
            &current,
            &metadata.citation_key,
            &edited,
            &metadata.title,
            mapping.as_ref(),
        )?;
        tx.commit()?;
        print_warnings(&accepted);
        return Ok(());
    }
}

fn shell_delete(command: DeleteCommand) -> Result<()> {
    let root = require_service_up()?;
    let _lock = acquire_edit_lock(&root, "delete")?;
    // R270–R271: the whole-archive delete holds the Session-registration lock from the active-Session
    // check through its commit, so a Session that starts meanwhile waits to register. The edit lock
    // is always taken first, and Session registration never waits for the edit lock.
    let sessions = match command {
        DeleteCommand::All => Some(session::hold_registration(&root)?),
        DeleteCommand::At { .. } => None,
    };
    if let Some(guard) = &sessions {
        let open = guard.prune()?;
        if !open.is_empty() {
            bail!("cannot delete all while {} session(s) are open", open.len());
        }
    }
    let mut conn = open_db(&root)?;
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let plan = match &command {
        DeleteCommand::At { address, keep_root } => plan_delete(&conn, address, *keep_root)?,
        DeleteCommand::All => plan_delete_all(&conn)?,
    };
    // R244: the Lock check happens before the prompt, so no confirmation word is typed for a
    // deletion the archive already forbids.
    tree_lock::ensure_unlocked(&conn, plan.gate())?;
    coord_lock::ensure_delete_allowed(&conn, &plan.delete_set)?;
    print_delete_verification(&plan);
    if plan.surviving_root_impact().is_empty() {
        for line in coord::delete_impact_lines(&conn, &plan.delete_set, plan.kept_root().map(|(root, _)| root))? {
            println!("{line}");
        }
    }
    read_confirmation(&mut input, &plan.confirmation)?;
    let result = apply_delete_plan(&mut conn, plan)?;
    println!("{}", delete_success_line(&result));
    if !result.moved.is_empty() {
        println!("compacted:");
        for (old, new) in result.moved {
            println!("{old} -> {new}");
        }
    }
    // `sessions` stays held through the commit above and releases when this function returns.
    Ok(())
}

/// The exact success line of a delete: `deleted: N`, for an emptied tree
/// `deleted: N; root kept: <root>` (R261), and for the whole archive
/// `deleted: N cards; next topic id reset to 0` (R274).
fn delete_success_line(result: &DeleteResult) -> String {
    match (&result.root_kept, result.next_topic_reset) {
        (Some(root), _) => format!("deleted: {}; root kept: {root}", result.deleted_count),
        (None, true) => format!(
            "deleted: {} cards; next topic id reset to 0",
            result.deleted_count
        ),
        (None, false) => format!("deleted: {}", result.deleted_count),
    }
}

fn print_delete_verification(plan: &DeletePlan) {
    for line in delete_verification_lines(plan) {
        println!("{line}");
    }
}

/// Read exactly one confirmation line and remove only its line terminator, so a pipe, a wrong word
/// and EOF all cancel without a change (R244).
fn read_confirmation<R: BufRead>(input: &mut R, expected: &str) -> Result<()> {
    println!("type `{expected}` to confirm:");
    let mut line = String::new();
    input.read_line(&mut line)?;
    if line.trim_end_matches(['\r', '\n']) != expected {
        bail!("confirmation did not match");
    }
    Ok(())
}

fn shell_move(at: &str, target: &place::Target, alone: bool) -> Result<()> {
    let root = require_service_up()?;
    let _lock = acquire_edit_lock(&root, "move")?;
    let mut conn = open_db(&root)?;
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let plan = place::move_plan(&conn, at, target, alone)?;
    tree_lock::ensure_unlocked(&conn, tree_lock::Change::Mapping(&plan.mapping))?;
    print_move_verification(&plan);
    read_confirmation(&mut input, "move")?;
    apply_move_plan(&mut conn, &plan)?;
    println!("moved: {}", plan.mapping.len());
    for (old, new) in &plan.mapping {
        println!("{old} -> {new}");
    }
    Ok(())
}

struct InsertDraft {
    plan: place::InsertPlan,
    moved_coordinates: Vec<(String, String)>,
}

impl InsertDraft {
    fn prepare(conn: &Connection, at: &str) -> Result<Self> {
        let plan = place::insert_plan(conn, at)?;
        tree_lock::ensure_unlocked(conn, tree_lock::Change::Mapping(&plan.mapping))?;
        tree_lock::ensure_unlocked(conn, tree_lock::Change::CreateAt(&plan.location))?;
        let tree = coord::resolve_any_tree(conn, &plan.location)?;
        let shape = coord::load_tree_shape(conn, &tree)?;
        let moved_coordinates = plan.mapping.keys().map(|path| {
            let id = shape.by_coord.get(path)
                .with_context(|| format!("Coordinate `{path}` is missing from the insertion plan's tree"))?;
            let row = &shape.by_id[id];
            Ok((row.coord_id.clone(), row.card_id.clone()))
        }).collect::<Result<_>>()?;
        Ok(Self { plan, moved_coordinates })
    }

    fn verify(&self, conn: &Connection) -> Result<()> {
        let current = Self::prepare(conn, &self.plan.location)?;
        if current.plan.mapping != self.plan.mapping
            || current.plan.rewritten_links != self.plan.rewritten_links
            || current.moved_coordinates != self.moved_coordinates
        {
            bail!("the insertion plan changed while the editor was open; run the command again");
        }
        Ok(())
    }
}

/// Insert a new Card at `at`: confirm the renumbering, then write the Card.
fn shell_insert(at: &str, typed: TypeArgs) -> Result<()> {
    let (card_type, term) = typed.create()?;
    let root = require_service_up()?;
    let (home, draft) = {
        let _lock = acquire_edit_lock(&root, "insert")?;
        let conn = open_db(&root)?;
        let snapshot = conn.unchecked_transaction()?;
        let card = load_card(&snapshot, at)?;
        (CardHome::capture(&snapshot, &card)?, InsertDraft::prepare(&snapshot, &card.address)?)
    };
    for line in place::insert_verification_lines(&draft.plan) {
        println!("{line}");
    }
    let stdin = io::stdin();
    read_confirmation(&mut stdin.lock(), "insert")?;
    match run_editor(&regular_template())? {
        EditOutcome::Canceled => Ok(()),
        EditOutcome::Saved(text) => {
            validate_card_artifacts(&root, None, &text)?;
            let meta = CreateMeta {
                card_type,
                term,
                ..CreateMeta::default()
            };
            let _lock = acquire_edit_lock(&root, "insert")?;
            let mut conn = open_existing_db(&root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            home.verify(&tx)?;
            draft.verify(&tx)?;
            validate_card_artifacts(&root, None, &text)?;
            let accepted = place::apply_insert_plan_tx(&tx, &draft.plan, &meta, &text)?;
            tx.commit()?;
            print_warnings(&accepted);
            println!("{}", draft.plan.location);
            Ok(())
        }
    }
}

fn print_move_verification(plan: &MovePlan) {
    for line in move_verification_lines(plan) {
        println!("{line}");
    }
}

/// `zt apply <plan.json> [--preview]` (S6, #234): the owner applies one batch plan, the same `items`
/// that `apply_batch` takes, with Owner Access. An item may leave out `op_key` and `client_ref`; the
/// command names them. The plan is previewed first; a plan with a tree operation then asks for
/// `apply` and commits with its plan hash, and a plan of only creates and edits applies at once.
fn shell_apply(path: &str, preview: bool) -> Result<()> {
    let root = require_service_up()?;
    let text = fs::read_to_string(path).with_context(|| format!("cannot read plan file `{path}`"))?;
    let mut plan: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| anyhow::anyhow!("plan file `{path}` is not JSON: {error}"))?;
    // Named operation keys come from the plan and the archive revision it starts on: the preview and
    // the commit share them, and another plan or a later archive state never collides with them.
    let revision = link_index::revision(&open_db(&root)?)?;
    let digest = {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(format!("{revision}\n{text}").as_bytes());
        digest.iter().take(8).map(|b| format!("{b:02x}")).collect::<String>()
    };
    let items = plan
        .get_mut("items")
        .and_then(serde_json::Value::as_array_mut)
        .context("a plan file holds an object with an `items` array")?;
    for (index, item) in items.iter_mut().enumerate() {
        let fields = item
            .as_object_mut()
            .with_context(|| format!("item {index} is not an object"))?;
        if !fields.get("tool").is_some_and(serde_json::Value::is_string) {
            bail!("item {index} has no `tool`");
        }
        if !fields.get("arguments").is_some_and(serde_json::Value::is_object) {
            bail!("item {index} has no `arguments` object");
        }
        fields
            .entry("op_key")
            .or_insert(serde_json::json!(format!("shell/{digest}/1/item/i{index}")));
        fields
            .entry("client_ref")
            .or_insert(serde_json::json!(format!("i{index}")));
    }
    let mut scope = scope::WriteScope::default();
    let mut request = plan.clone();
    request["preview"] = serde_json::json!(true);
    let previewed = batch::apply_as(&root, workspace::Access::Owner, &request, &mut scope)?;
    for line in apply_lines(&previewed) {
        println!("{line}");
    }
    if previewed["complete"] != true {
        bail!("the plan has refused or blocked items; nothing was applied");
    }
    if preview {
        return Ok(());
    }
    if let Some(hash) = previewed.get("plan_hash") {
        let stdin = io::stdin();
        read_confirmation(&mut stdin.lock(), "apply")?;
        plan["confirm"] = hash.clone();
    }
    let done = batch::apply_as(&root, workspace::Access::Owner, &plan, &mut scope)?;
    println!(
        "applied: {} item(s)",
        done["results"].as_array().map_or(0, Vec::len)
    );
    Ok(())
}

/// The lines `zt apply` prints for a previewed plan: the composed renames and deletes in the
/// addresses of the plan's start, the Links that break, and every refused or blocked item.
fn apply_lines(previewed: &serde_json::Value) -> Vec<String> {
    let mut lines = vec!["apply verification:".to_string()];
    let plan = &previewed["plan"];
    for (old, new) in plan["moved"].as_object().into_iter().flatten() {
        lines.push(format!("{old} -> {}", new.as_str().unwrap_or_default()));
    }
    for deleted in plan["deleted"].as_array().into_iter().flatten() {
        lines.push(format!("delete {}", deleted.as_str().unwrap_or_default()));
    }
    for link in plan["links_that_will_break"].as_array().into_iter().flatten() {
        lines.push(format!(
            "link that will break: {} -> {}",
            link["source"].as_str().unwrap_or_default(),
            link["target"].as_str().unwrap_or_default()
        ));
    }
    if let Some(count) = plan["link_macros_rewritten"].as_u64() {
        lines.push(format!("link macros rewritten: {count}"));
    }
    for refusal in previewed["refusals"].as_array().into_iter().flatten() {
        lines.push(format!(
            "refused item {}: {}",
            refusal["index"],
            refusal["refusal"]["message"].as_str().unwrap_or("refused")
        ));
    }
    for blocked in previewed["blocked"].as_array().into_iter().flatten() {
        lines.push(format!("blocked item {}: it depends on a refused item", blocked["index"]));
    }
    lines.push(format!(
        "items: {}",
        previewed["scan"]["items"].as_u64().unwrap_or_default()
    ));
    lines
}

fn cmd_lsbk() -> Result<()> {
    let root = require_service_up()?;
    let conn = open_db(&root)?;
    for broken in link_lifecycle(&conn)?.broken_links()? {
        println!(
            "{} {} -> {}: {}",
            broken.source_address,
            broken.source_title,
            broken.detail(),
            broken.source_line
        );
    }
    // Missing mounts are their own category: a station whose Card was deleted at its home.
    for missing in coord::missing_mounts(&conn, None)? {
        println!(
            "missing mount {} in {}: {} ({})",
            missing["coord"].as_str().unwrap_or("-"),
            missing["host"].as_str().unwrap_or("-"),
            missing["last_address"].as_str().unwrap_or("-"),
            missing["last_title"].as_str().unwrap_or("-")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_artifact_roots_parse_owner_modes_and_directory_lists() -> Result<()> {
        for value in ["", "default"] {
            assert!(matches!(
                McpArtifactPathPolicy::parse(value)?,
                McpArtifactPathPolicy::AnyRegularFile
            ));
        }
        for value in ["off", "none"] {
            assert!(matches!(
                McpArtifactPathPolicy::parse(value)?,
                McpArtifactPathPolicy::Disabled
            ));
        }
        let (first, second, separator) = if cfg!(windows) {
            (r"C:\local images", r"D:\plots", ';')
        } else {
            ("/local images", "/plots", ':')
        };
        let roots = format!("{first}{separator}{second}");
        assert!(matches!(
            McpArtifactPathPolicy::parse(&roots)?,
            McpArtifactPathPolicy::AllowedRoots(paths)
                if paths == [PathBuf::from(first), PathBuf::from(second)]
        ));
        assert!(McpArtifactPathPolicy::parse(&format!("{roots}{separator}")).is_err());
        assert!(McpArtifactPathPolicy::parse("relative/plots").is_err());
        assert!(McpArtifactPathPolicy::parse(&format!("{first}{separator}relative/plots")).is_err());
        assert!(McpArtifactPathPolicy::parse(" ").is_err());
        assert!(McpArtifactPathPolicy::parse("folder\narchive_root=other").is_err());
        Ok(())
    }

    #[test]
    fn editor_artifact_checks_keep_legacy_references_and_reject_new_heading_images() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let missing = "0".repeat(64);
        let before = format!("# Original\n\n![old](artifact:{missing})");
        let after = format!("# Renamed\n\nText with ![old](artifact:{missing}).");
        validate_card_artifacts(root, Some(&before), &after)?;
        assert!(validate_card_artifacts(root, None, &after).is_err());
        let digest = artifact::store(root, artifact::tests::PNG, &artifact::local_source())?;
        let heading = format!("# ![title][figure]\n\n[figure]: artifact:{digest}");
        let error = validate_card_artifacts(root, Some(&before), &heading).unwrap_err();
        assert!(error.to_string().contains("Card title"));
        Ok(())
    }

    fn reserve_daemon(root: &Path, run_id: &str, pid: u32) {
        let _lifecycle = lock_lifecycle(root).expect("lock lifecycle");
        DaemonState::Starting {
            run_id: run_id.to_owned(),
            pid,
            requested: unix_seconds(),
        }
        .write(root)
        .expect("reserve a run");
    }

    #[test]
    fn daemon_abnormal_exit_reports_an_observed_status_for_the_matching_run() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let run_id = "startup";
        reserve_daemon(root, run_id, std::process::id());
        let record = begin_daemon_run(root, run_id, 1234);
        assert_eq!(record["parent_pid"], 1234);
        assert!(record["zt_mcp_owned_job"].is_string());
        record_daemon_exit_code(root, "other", 99);
        assert!(read_record(&daemon_run_path(root)).unwrap()["exit_code"].is_null());
        record_daemon_exit_code(root, run_id, 42);

        begin_daemon_run(root, "restart", 5678);
        let log = fs::read_to_string(log_path(root)).unwrap();
        let abnormal = log.lines().find(|line| line.contains("daemon abnormal exit:")).unwrap();
        assert!(abnormal.contains("parent_pid=1234"), "{abnormal}");
        assert!(abnormal.contains("zt_mcp_owned_job="), "{abnormal}");
        assert!(abnormal.contains("exit_info=observed") && abnormal.contains("exit_code=42"), "{abnormal}");
    }

    #[test]
    fn daemon_election_rejects_duplicates_while_the_winner_holds_lifetime() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let pid = std::process::id();
        reserve_daemon(root, "winner", pid);
        assert!(elect_daemon(root, "other", pid).unwrap().is_none());
        assert!(elect_daemon(root, "winner", pid + 1).unwrap().is_none());
        let lifetime = elect_daemon(root, "winner", pid).unwrap().expect("winner");
        assert!(elect_daemon(root, "winner", pid).unwrap().is_none());
        assert!(elect_daemon(root, "other", pid).unwrap().is_none());
        let _lifecycle = lock_lifecycle(root).unwrap();
        assert_eq!(lifetime_held(root).unwrap(), Some(true));
        drop(lifetime);
    }

    #[test]
    fn stop_revokes_a_starting_run_before_or_after_lifetime_election() {
        for elected in [false, true] {
            let temp = tempfile::tempdir().expect("archive");
            let root = temp.path();
            let pid = std::process::id();
            reserve_daemon(root, "cancelled", pid);
            let lifetime = elected.then(|| elect_daemon(root, "cancelled", pid).unwrap().unwrap());
            assert!(stop_service(root).unwrap());
            assert_eq!(
                DaemonState::read(root).unwrap(),
                Some(DaemonState::Stopping {
                    run_id: "cancelled".to_owned(),
                })
            );
            assert!(wait_for_start(root, "cancelled").is_err());
            assert!(
                !publish_ready(root, "cancelled", pid, DaemonGui::Url("url".to_owned())).unwrap()
            );
            assert!(elect_daemon(root, "cancelled", pid).unwrap().is_none());
            assert!(!service_path(root).exists());
            assert!(!is_service_up(root));
            drop(lifetime);
            reserve_daemon(root, "replacement", pid);
            assert!(elect_daemon(root, "cancelled", pid).unwrap().is_none());
            assert!(elect_daemon(root, "replacement", pid).unwrap().is_some());
        }
    }

    #[test]
    fn repeated_down_waits_for_already_stopping_daemon_to_release_lifetime() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let pid = std::process::id();
        reserve_daemon(root, "stopping-run", pid);
        let lifetime = elect_daemon(root, "stopping-run", pid).unwrap().unwrap();
        assert!(stop_service(root).unwrap());
        // A second `stop_service` sees `DaemonState::Stopping` and returns `false`,
        // but `wait_for_service_stop` still blocks until the daemon releases `lifetime`.
        assert!(!stop_service(root).unwrap());
        let releaser = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            drop(lifetime);
        });
        assert!(wait_for_service_stop(root).unwrap());
        releaser.join().unwrap();
        assert!(!wait_for_service_stop(root).unwrap());
    }

    #[test]
    fn stop_revokes_an_expired_starting_run() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let pid = std::process::id();
        let run_id = "expired";
        DaemonState::Starting {
            run_id: run_id.to_owned(),
            pid,
            requested: unix_seconds().saturating_sub(START_TIMEOUT.as_secs() + 1),
        }
        .write(root)
        .unwrap();
        assert!(matches!(
            service_view(root, DaemonState::read(root).unwrap(), None),
            ServiceView::Down
        ));

        assert!(stop_service(root).unwrap());
        assert_eq!(
            DaemonState::read(root).unwrap(),
            Some(DaemonState::Stopping {
                run_id: run_id.to_owned(),
            })
        );
        assert!(elect_daemon(root, run_id, pid).unwrap().is_none());
        assert!(!publish_ready(root, run_id, pid, DaemonGui::Url("url".to_owned())).unwrap());
        assert!(!service_path(root).exists());
    }

    #[test]
    fn startup_waiter_rejects_ready_after_lifetime_ends() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let pid = std::process::id();
        let run_id = "exited";
        reserve_daemon(root, run_id, pid);
        let lifetime = elect_daemon(root, run_id, pid).unwrap().expect("winner");
        assert!(publish_ready(root, run_id, pid, DaemonGui::Url("url".to_owned())).unwrap());
        assert_eq!(wait_for_start(root, run_id).unwrap().pid, pid);
        drop(lifetime);

        match wait_for_start(root, run_id) {
            Err(error) => assert!(error.to_string().contains("daemon exited during startup")),
            Ok(_) => panic!("startup succeeded despite the released lifetime lock"),
        }
    }

    #[test]
    fn gui_bind_error_is_reported_for_a_ready_service() {
        let temp = tempfile::tempdir().expect("archive");
        let root = temp.path();
        let pid = std::process::id();
        reserve_daemon(root, "degraded", pid);
        let _lifetime = elect_daemon(root, "degraded", pid).unwrap().expect("winner");
        let error = "address already in use";
        let (gui, status) = daemon_gui_status(root, Err(anyhow::anyhow!("{error}")));
        assert!(gui.is_none());
        assert!(publish_ready(root, "degraded", pid, status).unwrap());
        let record = read_record(&service_state_path(root)).expect("service record");
        assert_eq!(record["state"], "ready");
        assert_eq!(record["gui"], serde_json::json!({"error": error}));
        let ready = running_service(root).expect("service remains up");
        assert_eq!(ready.pid, pid);
        assert_eq!(
            ready.gui.unwrap().line(),
            "gui: degraded (address already in use)"
        );
        assert!(gui::recorded_url(root).is_none());
    }

    /// #253: a dump only reads, so it does not take the edit lock: it is taken while another
    /// client writes, and its one read transaction still describes one archive state (WAL).
    #[test]
    fn a_dump_reads_while_another_client_holds_the_edit_lock() {
        let temp = tempfile::tempdir().expect("temp dir");
        initialize_database(temp.path()).expect("initialize database");
        ops::create_topic(temp.path(), Access::Owner, Workspace::Human, "# 主题\n").expect("topic");
        let held = acquire_edit_lock(temp.path(), "another client").expect("edit lock");
        let (cards, next_topic_id, locks, _coordinates) = dump_view(temp.path()).expect("a dump while another client writes");
        drop(held);
        assert_eq!(cards.len(), 1);
        assert_eq!(next_topic_id, 1);
        assert!(locks.is_object(), "{locks}");
    }

    /// S02-AC08 / R0148: the repeated-leading-title allowance stays tied to
    /// `authored_changed`, so an unchanged old body does not become newly illegal
    /// merely because a metadata edit reaches the validator, while a real authored
    /// change must remove the duplicate title. A malformed envelope with multiple
    /// Reverse markers keeps its existing refusal in both cases.
    #[test]
    fn the_leading_title_allowance_follows_the_authored_change() {
        let temp = tempfile::tempdir().expect("temp dir");
        initialize_database(temp.path()).expect("initialize database");
        let conn = open_db(temp.path()).expect("open database");
        let old = card::compose_card_text("标题", "标题\n\n正文。", "");
        let changed = card::compose_card_text("标题", "标题\n\n改过的正文。", "");
        validate_card_text(&conn, "0/1", &old, Some(&old))
            .expect("a metadata-only edit keeps the unchanged body legal");
        let error = validate_card_text(&conn, "0/1", &changed, Some(&old)).unwrap_err();
        assert!(
            error.to_string().contains("duplicate leading title"),
            "a real authored change must remove the repeated title: {error}"
        );
        let error = validate_card_text(&conn, "0/1", &old, None).unwrap_err();
        assert!(
            error.to_string().contains("duplicate leading title"),
            "a new Card has no allowance: {error}"
        );
        let malformed = "# 标题\n\n正文。\n\n<!-- zt:reverse-links -->\n<!-- zt:reverse-links -->\n";
        for old_text in [None, Some(malformed)] {
            let error = validate_card_text(&conn, "0/1", malformed, old_text).unwrap_err();
            assert!(
                error.to_string().contains("at most one"),
                "multiple Reverse markers keep refusing: {error}"
            );
        }
    }

    #[test]
    fn literature_tree_locations_use_the_citation_key_as_tree_id() {
        for valid in [
            "Smith2024/1",
            "Smith2024/2|a",
            "Smith2024/1|a|3|bb",
            "0/1|c",
        ] {
            assert!(is_valid_regular_location(valid), "{valid} should be valid");
            assert!(is_valid_location(valid));
        }
        for invalid in [
            "Smith2024/0",
            "Smith2024",
            "1Smith/1",
            "Smith 2024/1",
            "Smith2024/01",
            "CON/1",
        ] {
            assert!(!is_valid_location(invalid), "{invalid} should be invalid");
        }
    }

    #[test]
    fn tree_ids_roots_and_membership_cover_both_tree_kinds() {
        assert_eq!(tree_id("3/1|a"), "3");
        assert_eq!(tree_id("Smith2024/1|a"), "Smith2024");
        assert_eq!(tree_id("Smith2024"), "Smith2024");
        assert_eq!(tree_root_address("3"), "3/0");
        assert_eq!(tree_root_address("Smith2024"), "Smith2024");
        assert!(is_tree_member("3/0", "3"));
        assert!(is_tree_member("Smith2024", "Smith2024"));
        assert!(is_tree_member("Smith2024/1", "Smith2024"));
        assert!(!is_tree_member("Smith2024x/1", "Smith2024"));
        assert!(!is_tree_member("30/1", "3"));
    }

    /// S11 (#134) S11-AC05: emptying a tree keeps the root's row identity, address, kind,
    /// Workspace, BibTeX and authored fingerprint; only its generated Reverse section changes.
    #[test]
    fn keep_root_keeps_the_root_authored_fingerprint_and_bibtex() {
        let temp = tempfile::tempdir().expect("temp dir");
        initialize_database(temp.path()).expect("initialize database");
        let mut conn = open_db(temp.path()).expect("open database");
        let tx = conn.transaction().expect("seed Literature fixtures");
        tx.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text) VALUES\
             (NULL, 'KeepMe', 0, 1, '@book{KeepMe, title={Keep Me}}',\
              '# Keep Me\n\nbody\n\n<!-- zt:reverse-links -->\n'),\
             ('KeepMe/1', NULL, 0, 0, NULL, '# Child\n\nback [[KeepMe]]\n\n<!-- zt:reverse-links -->\n')",
            [],
        )
        .expect("insert the Literature tree");
        coord::sync_raw_seeded_cards_for_test(&tx).expect("register the seeded filings");
        tx.commit().expect("commit Literature fixtures");
        let before = load_card(&conn, "KeepMe").expect("root");
        let fingerprint = card::authored_fingerprint(&before).expect("fingerprint");

        let plan = keep_root_delete_plan(&conn, "KeepMe").expect("keep-root plan");
        let result = apply_delete_plan(&mut conn, plan).expect("empty the tree");

        assert_eq!(result.deleted_count, 1);
        assert_eq!(result.root_kept.as_deref(), Some("KeepMe"));
        let after = load_card(&conn, "KeepMe").expect("the root stays");
        assert_eq!(after.row_id, before.row_id);
        assert_eq!(after.address, before.address);
        assert_eq!(after.citation_key, before.citation_key);
        assert_eq!(after.is_lit, before.is_lit);
        assert_eq!(after.workspace, before.workspace);
        assert_eq!(after.card_type, before.card_type);
        assert_eq!(after.bibtex, before.bibtex);
        assert_eq!(
            card::authored_fingerprint(&after).expect("fingerprint"),
            fingerprint,
            "the root keeps its authored identity"
        );
        assert!(load_card(&conn, "KeepMe/1").is_err(), "the Regular Card goes");
        assert!(
            !after.text.contains("- [[KeepMe/1]] Child"),
            "the generated Reverse section forgets the deleted child: {}",
            after.text
        );
    }

    #[test]
    fn literature_roots_have_direct_successors_and_parent_their_first_card() {
        assert_eq!(direct_successor("Smith2024").unwrap(), "Smith2024/1");
        assert_eq!(direct_successor("Smith2024/1").unwrap(), "Smith2024/2");
        assert_eq!(
            direct_successor("Smith2024/1|a").unwrap(),
            "Smith2024/1|a|1"
        );
        assert_eq!(parent_location("Smith2024/1").as_deref(), Some("Smith2024"));
        assert_eq!(
            parent_location("Smith2024/2").as_deref(),
            Some("Smith2024/1")
        );
        assert_eq!(
            parent_location("Smith2024/1|b").as_deref(),
            Some("Smith2024/1")
        );
        assert_eq!(parent_location("Smith2024"), None);
        assert_eq!(parent_location("0/1").as_deref(), Some("0/0"));
        assert_eq!(parent_location("0/0"), None);
    }

    #[test]
    fn move_boundary_keeps_literature_trees_closed() {
        use crate::coord::{TreeRecord, TreeRole, ensure_same_tree_kind_boundary};

        let tree = |key: &str, role| TreeRecord {
            tree_id: key.to_string(),
            role,
            workspace: Workspace::Agent,
            public_key: key.to_string(),
            display_num: None,
            root_card_id: String::new(),
            purpose: None,
            next_local_seq: 1,
            created_at: String::new(),
            attached_tree_id: None,
            subtree_num: None,
            next_subtree_seq: 1,
        };
        let smith = tree("Smith2024", TreeRole::Literature);
        let jones = tree("Jones2025", TreeRole::Literature);
        let first = tree("0", TreeRole::Topic);
        let second = tree("1", TreeRole::Topic);
        ensure_same_tree_kind_boundary(&smith, &smith).unwrap();
        ensure_same_tree_kind_boundary(&first, &second).unwrap();
        assert_eq!(
            ensure_same_tree_kind_boundary(&smith, &jones)
                .unwrap_err()
                .to_string(),
            "Literature tree Cards cannot leave `Smith2024`"
        );
        assert_eq!(
            ensure_same_tree_kind_boundary(&smith, &first)
                .unwrap_err()
                .to_string(),
            "Literature tree Cards cannot leave `Smith2024`"
        );
        assert_eq!(
            ensure_same_tree_kind_boundary(&first, &smith)
                .unwrap_err()
                .to_string(),
            "Cards filed elsewhere cannot enter Literature tree `Smith2024`"
        );
    }
}
