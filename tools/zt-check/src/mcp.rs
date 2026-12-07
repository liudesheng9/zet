//! A small client of `zt mcp` (the server Claude Code, Codex, and the zt
//! helper script use). zt-check reads Cards through it, so it sees the same
//! `get_card`, `get_model`, `get_tree`, and `list_trees` answers as every
//! other zt client, and it needs none of zt's code.
//! It mirrors the protocol of `zt-mcp.ps1`: `initialize`, then one
//! `tools/call` per call, one JSON message per line.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub mod boxpin;
mod owned;
pub mod scope;

/// Stable transport classification; a timed-out write may already have committed.
#[derive(Debug)]
pub struct TransportFault {
    pub code: &'static str,
    pub operation: String,
    pub child_pid: u32,
    pub cleanup_confirmed: bool,
    pub cause: String,
}
impl std::fmt::Display for TransportFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}: {}; owned_child={}; cleanup_confirmed={}",
            self.code, self.operation, self.cause, self.child_pid, self.cleanup_confirmed
        )
    }
}
impl std::error::Error for TransportFault {}

struct Exchange {
    message: Value,
    id: Option<Value>,
}

pub struct Zt {
    process: owned::Owned,
    commands: Option<Sender<Exchange>>,
    replies: Receiver<std::result::Result<Value, String>>,
    worker: Option<JoinHandle<()>>,
    deadline: Duration,
    shutdown: Duration,
    next: u64,
    /// The server's own `initialize` answer, so a report can name the binary it read through.
    server_info: Value,
    /// The whole `initialize` result, including the checker contract this stdio proxy
    /// carries (design 8.3, R0198).
    initialization: Value,
    /// The Write scope declarations this connection started with (`--scope`, `--allow`, `--beneath`).
    declared: Vec<String>,
    /// Set on any transport/timeout/framing failure in `exchange`; never set on application refusals (`isError: true`).
    poisoned: bool,
}

fn limits() -> (Duration, Duration) {
    // Production defaults are versioned tool policy, not workflow knobs.
    // Shorter deadlines exist only in isolated lifecycle fixtures.
    let isolated = std::env::var_os("ZT_CONFIG_DIR")
        .and_then(|p| std::fs::canonicalize(p).ok())
        .is_some_and(|p| {
            std::fs::canonicalize(std::env::temp_dir())
                .ok()
                .is_some_and(|t| p.starts_with(t))
                && p.parent()
                    .and_then(std::path::Path::file_name)
                    .is_some_and(|n| n.to_string_lossy().starts_with("mcp-lifecycle-test-"))
        });
    let test = |name, default| {
        if isolated {
            std::env::var(name)
                .ok()
                .and_then(|n| n.parse::<u64>().ok())
                .filter(|n| (100..=10000).contains(n))
                .unwrap_or(default)
        } else {
            default
        }
    };
    (
        Duration::from_millis(test("ZT_MCP_TEST_TIMEOUT_MS", 240000)),
        Duration::from_millis(test("ZT_MCP_TEST_SHUTDOWN_MS", 2000)),
    )
}

/// The edit patience the child `zt mcp` gets (R269). Long batch writes need more than the
/// ordinary short bound; ordinary reads and prechecks keep the default. The value is
/// process policy (a versioned tool default), never a workflow knob, so a caller sets it
/// once before it starts the client instead of passing it through every command.
static CHILD_EDIT_PATIENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn child_edit_patience(seconds: u64) {
    CHILD_EDIT_PATIENCE.store(seconds, std::sync::atomic::Ordering::Relaxed);
}

pub fn current_child_edit_patience() -> u64 {
    CHILD_EDIT_PATIENCE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The read limit a program client asks its own `zt mcp` for (`ZT_READ_LIMIT_BYTES`, zt 0.53.1).
const READ_LIMIT: usize = 64 * 1024 * 1024;

/// The longest reply line the client reads: the archive's own maximum read limit (256 MiB), so it is always above
/// the read limit the client asks for, and still a bound on a runaway line. atkinson2015lectures (2026-11-02): with
/// 32,000 Term uses in one book the whole-archive `list_links` reply (a tool the read limit does not bound) passed the
/// former 32 MiB cap, below the 64 MiB the client asks for, and Link preparation stopped with `transport_closed`.
const MAX_REPLY_LINE: usize = 256 * 1024 * 1024;

/// How long a command waits for the configured service restart path before it reports an
/// infrastructure fault (R320). Every stage's archive work begins with this resolution.
pub const SERVICE_WAIT: Duration = Duration::from_secs(120);

/// The interval of the bounded service checks: short enough to notice a restart promptly,
/// long enough not to spin.
const SERVICE_POLL: Duration = Duration::from_millis(500);

/// One observation may wait for `zt status`'s own bounded restart attempt (at most 30 seconds)
/// before it counts as no observation at all.
const SERVICE_OBSERVATION: Duration = Duration::from_secs(45);

/// What one `zt status` observation reported about the service and the archive it serves.
#[derive(Clone, Debug)]
pub struct ServiceFacts {
    pub up: bool,
    pub pid: Option<String>,
    pub archive_root: Option<std::path::PathBuf>,
    pub revision: Option<u64>,
    /// The version the running daemon reports, when `zt status` names it (R332).
    pub version: Option<String>,
    /// R319: the previous daemon ended without a normal exit record.
    pub last_exit_abnormal: bool,
}

/// The service this process last resolved, for a caller that needs the archive it serves.
static SERVICE: std::sync::Mutex<Option<ServiceFacts>> = std::sync::Mutex::new(None);

/// The service observation this process last made, if it made one.
pub fn observed_service() -> Option<ServiceFacts> {
    SERVICE.lock().ok().and_then(|facts| facts.clone())
}

/// Clears any cached service observation so the next start re-observes `zt status`.
pub fn invalidate_observed_service() {
    if let Ok(mut guard) = SERVICE.lock() {
        *guard = None;
    }
}

/// One observation of the service, from the same program this client starts. `None` when the
/// program did not answer like `zt status` at all (an isolated seam standing in for the MCP
/// server, for example, or one that does not answer within the observation bound), so a
/// stand-in never turns into a false service state.
pub fn observe_service(program: &str) -> Result<Option<ServiceFacts>> {
    let Some(output) = run_bounded(program, "status", SERVICE_OBSERVATION)
        .inspect_err(|_| invalidate_observed_service())? else {
        invalidate_observed_service();
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty() && value != "<unset>")
    };
    let Some(state) = field("state: ") else {
        invalidate_observed_service();
        return Ok(None);
    };
    let facts = ServiceFacts {
        up: state == "up",
        pid: field("pid: "),
        archive_root: field("archive_root: ").map(std::path::PathBuf::from),
        revision: field("revision: ").and_then(|value| value.parse().ok()),
        // The daemon line carries the version the running service reports (`daemon: version=0.20.0 ...`).
        version: text
            .lines()
            .find_map(|line| line.trim().strip_prefix("daemon: "))
            .and_then(|rest| rest.split_whitespace().find_map(|part| part.strip_prefix("version=")))
            .map(str::to_string)
            .filter(|value| !value.is_empty()),
        last_exit_abnormal: text
            .lines()
            .any(|line| line.trim_start().starts_with("last_exit: abnormal")),
    };
    if facts.up {
        if let Ok(mut current) = SERVICE.lock() {
            *current = Some(facts.clone());
        }
    } else {
        invalidate_observed_service();
    }
    Ok(Some(facts))
}

/// One bounded run of `<program> <argument>`: `None` when it did not finish in time, so a program
/// that is not `zt` can never stall the caller. The child is killed and reaped, never left behind.
fn run_bounded(
    program: &str,
    argument: &str,
    timeout: Duration,
) -> Result<Option<std::process::Output>> {
    let mut child = Command::new(program)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to query `{program} {argument}`"))?;
    let until = Instant::now() + timeout;
    loop {
        if child.try_wait()?.is_some() {
            return Ok(Some(child.wait_with_output()?));
        }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// R320: resolves the service before archive work and waits at most `wait` for the configured
/// restart/autostart path, checking at bounded intervals. It never launches a daemon itself:
/// `zt status` is the one path that clears a stale record and starts one service, so concurrent
/// clients share a single restart. A service that stays down is one infrastructure fault whose
/// units and files are left exactly as they are.
pub fn ensure_service(program: &str, wait: Duration) -> Result<Option<ServiceFacts>> {
    let started = Instant::now();
    loop {
        let Some(facts) = observe_service(program)? else {
            return Ok(None);
        };
        if facts.up {
            return Ok(Some(facts));
        }
        if facts.archive_root.is_none() {
            bail!(
                "infrastructure_fault: the archive root is not configured, so the service cannot be started; run `zt config set archive_root <path>`"
            );
        }
        if started.elapsed() >= wait {
            bail!(
                "infrastructure_fault: the service is still down after {} seconds; the configured restart/autostart path did not bring it up, so the run's units and files are left as they are (see `zt status` and the archive's zt.log)",
                wait.as_secs()
            );
        }
        std::thread::sleep(SERVICE_POLL);
    }
}

/// A complete required-address read from one archive revision.
pub struct CardRead {
    pub cards: Vec<Value>,
    pub archive_revision: u64,
}

impl Zt {
    /// Starts `zt mcp`: the `zt` on PATH, or the program in ZT_CHECK_ZT, declaring this process's
    /// Write scope (`--scope literature` in the Literature scope; open otherwise).
    pub fn start() -> Result<Self> {
        Self::start_with(&[])
    }

    /// Starts `zt mcp` with this process's Write scope and these further declarations
    /// (`--allow <file>`, `--beneath <file>`). The server enforces them for every write of this
    /// connection; the client checks nothing of its own (docs/agent-write-scope-proposal.md, D4).
    pub fn start_with(declarations: &[String]) -> Result<Self> {
        let program = std::env::var("ZT_CHECK_ZT").unwrap_or_else(|_| "zt".to_string());
        let mut declared = Vec::new();
        if scope::literature_only() {
            declared.extend(["--scope".to_string(), "literature".to_string()]);
        }
        declared.extend(declarations.iter().cloned());
        let mut command = Command::new(&program);
        command
            .arg("mcp")
            .args(&declared)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let patience = CHILD_EDIT_PATIENCE.load(std::sync::atomic::Ordering::Relaxed);
        if patience > 0 && patience <= 300 {
            command.env("ZT_EDIT_PATIENCE", patience.to_string());
        }
        // A program client reads whole books (a 4,400-Card tree is an 8.8 MB `get_tree` reply); it raises the read
        // limit of its own connection, while LLM clients keep the archive's 8 MiB default (zt 0.53.1).
        if std::env::var_os("ZT_READ_LIMIT_BYTES").is_none() {
            command.env("ZT_READ_LIMIT_BYTES", READ_LIMIT.to_string());
        }
        let mut process = owned::Owned::spawn(&mut command)
            .with_context(|| format!("failed to start `{program} mcp`"))?;
        let mut stdin = process.child.stdin.take().context("zt mcp has no stdin")?;
        let mut stdout = BufReader::new(
            process
                .child
                .stdout
                .take()
                .context("zt mcp has no stdout")?,
        );
        let (send, commands) = mpsc::channel::<Exchange>();
        let (reply, replies) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            while let Ok(work) = commands.recv() {
                let result = (|| -> Result<Value> {
                    writeln!(stdin, "{}", work.message)?;
                    stdin.flush()?;
                    let Some(id) = work.id else {
                        return Ok(Value::Null);
                    };
                    loop {
                        let mut bytes = Vec::new();
                        // Root MCP bounds encoded replies; this larger transport
                        // ceiling also prevents an endless line from growing RAM.
                        std::io::Read::take(&mut stdout, MAX_REPLY_LINE as u64 + 1)
                            .read_until(b'\n', &mut bytes)?;
                        if bytes.is_empty() {
                            bail!("zt mcp closed");
                        }
                        if bytes.len() > MAX_REPLY_LINE {
                            bail!("MCP reply line exceeds {} MiB", MAX_REPLY_LINE / (1024 * 1024));
                        }
                        let text =
                            std::str::from_utf8(&bytes).context("MCP reply is not strict UTF-8")?;
                        let Ok(value) = serde_json::from_str::<Value>(text.trim()) else {
                            continue;
                        };
                        if value.get("id") == Some(&id) {
                            return Ok(value);
                        }
                    }
                })();
                let failed = result.is_err();
                if reply.send(result.map_err(|e| format!("{e:#}"))).is_err() || failed {
                    break;
                }
            }
        });
        let (deadline, shutdown) = limits();
        let mut zt = Self {
            process,
            commands: Some(send),
            replies,
            worker: Some(worker),
            deadline,
            shutdown,
            next: 1,
            server_info: Value::Null,
            initialization: Value::Null,
            declared: declared.clone(),
            poisoned: false,
        };
        let hello = zt.exchange(json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),Some(json!(0)),"initialize").with_context(|| format!("`{program} mcp {}` did not answer initialize (a zt before 0.50.0 has no Write scope)", declared.join(" ")))?;
        zt.server_info = hello["result"]["serverInfo"].clone();
        zt.initialization = hello["result"].clone();
        zt.exchange(
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            None,
            "initialized notification",
        )?;
        Ok(zt)
    }

    /// The `zt` build this client reads through: the version in the server's `initialize`
    /// answer, or an empty string when the server named none. A report names it so a reader can
    /// tell which binary measured the archive.
    pub fn server_version(&self) -> String {
        self.server_info
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    /// The whole `initialize` result: the proxy's own checker declaration (R0198). The
    /// authoritative contract for a check comes from the service's read replies; these facts
    /// only reveal that the proxy and the served answer are different builds.
    pub fn initialization(&self) -> &Value {
        &self.initialization
    }

    /// Whether this MCP connection has not suffered a transport failure and its worker + child process are live.
    pub fn is_alive(&mut self) -> bool {
        !self.poisoned
            && self.commands.is_some()
            && self.worker.as_ref().is_some_and(|w| !w.is_finished())
            && self.process.try_exited().map(|exited| !exited).unwrap_or(false)
    }

    fn exchange(&mut self, message: Value, id: Option<Value>, operation: &str) -> Result<Value> {
        let res = self.exchange_inner(message, id, operation);
        if res.is_err() {
            self.poisoned = true;
        }
        res
    }

    fn exchange_inner(&mut self, message: Value, id: Option<Value>, operation: &str) -> Result<Value> {
        let send_err = match self.commands.as_ref() {
            None => Some("zt mcp is closed".to_string()),
            Some(ch) => ch
                .send(Exchange { message, id })
                .err()
                .map(|_| "zt mcp I/O worker closed".to_string()),
        };
        if let Some(cause) = send_err {
            self.commands.take();
            let cleanup = self.process.terminate(self.shutdown).and_then(|_| self.join_worker());
            return Err(TransportFault {
                code: "transport_closed",
                operation: operation.to_string(),
                child_pid: self.process.child.id(),
                cleanup_confirmed: cleanup.is_ok(),
                cause: match cleanup {
                    Ok(()) => cause,
                    Err(e) => format!("{cause}; {e:#}"),
                },
            }
            .into());
        }
        let (code, cause) = match self.replies.recv_timeout(self.deadline) {
            Ok(Ok(reply)) => return Ok(reply),
            Ok(Err(cause)) => ("transport_closed", cause),
            Err(mpsc::RecvTimeoutError::Timeout) => (
                "command_timeout",
                format!("MCP exchange exceeded {} ms", self.deadline.as_millis()),
            ),
            Err(mpsc::RecvTimeoutError::Disconnected) => (
                "transport_closed",
                "MCP I/O worker disconnected".to_string(),
            ),
        };
        self.commands.take();
        let cleanup = self
            .process
            .terminate(self.shutdown)
            .and_then(|_| self.join_worker());
        Err(TransportFault {
            code,
            operation: operation.to_string(),
            child_pid: self.process.child.id(),
            cleanup_confirmed: cleanup.is_ok(),
            cause: match cleanup {
                Ok(()) => cause,
                Err(e) => format!("{cause}; {e:#}"),
            },
        }
        .into())
    }

    fn join_worker(&mut self) -> Result<()> {
        let until = Instant::now() + self.shutdown;
        while self.worker.as_ref().is_some_and(|w| !w.is_finished()) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.worker.as_ref().is_some_and(|w| !w.is_finished()) {
            bail!("owned_cleanup_unconfirmed: MCP I/O worker did not stop");
        }
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| anyhow::anyhow!("MCP I/O worker panicked"))?;
        }
        Ok(())
    }

    pub fn shutdown(&mut self) -> Result<()> {
        self.commands.take(); // The idle worker drops stdin; give the child EOF first.
        if !self.process.wait(self.shutdown)? {
            self.process.terminate(self.shutdown)?;
        }
        self.join_worker()
    }

    /// Whether this connection declared a Write scope flag (`--allow`, `--beneath`, `--scope`).
    pub fn declares(&self, flag: &str) -> bool {
        self.declared.iter().any(|declared| declared == flag)
    }

    /// One tool call; the whole JSON-RPC reply, an error reply included.
    pub fn request(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let id = json!(self.next);
        self.next += 1;
        self.exchange(json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": arguments } }),Some(id),tool)
    }

    /// One tool call; its result is the JSON text of the reply's content.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let reply = self.request(tool, arguments)?;
        let text = reply_text(&reply);
        if let Some(message) = reply_error(&reply) {
            bail!("zt: {message}");
        }
        serde_json::from_str(&text).with_context(|| format!("{tool}: the answer is not JSON"))
    }

    /// A body-free identity/revision probe for immutable preparation binding.
    /// Refuse a partial or malformed view before any caller can begin writing.
    pub fn archive_view(&mut self) -> Result<Value> {
        let view = self.call("get_cards", json!({"addresses":[],"view":"text"}))?;
        let identity = &view["archive_identity"];
        if view["complete"] != true
            || view["archive_revision"].as_u64().is_none()
            || view["cards"]
                .as_array()
                .is_none_or(|cards| !cards.is_empty())
            || view["missing"]
                .as_array()
                .is_none_or(|missing| !missing.is_empty())
            || identity["id"]
                .as_str()
                .is_none_or(|id| id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()))
            || identity["path"].as_str().is_none_or(str::is_empty)
        {
            bail!("incomplete archive identity view; preparation cannot bind this archive");
        }
        Ok(view)
    }

    /// Bounded reads through this command's existing MCP process. A missing
    /// required Card is incomplete input, never an empty successful dataset.
    pub fn cards(&mut self, addresses: &[String], view: &str) -> Result<CardRead> {
        let (read, _) = self.cards_with_identity(addresses, view)?;
        Ok(read)
    }

    /// Bounded Card read that also verifies and returns coherent `archive_identity` across every chunk.
    pub fn cards_with_identity(
        &mut self,
        addresses: &[String],
        view: &str,
    ) -> Result<(CardRead, Option<Value>)> {
        let mut cards = Vec::new();
        let mut revision: Option<u64> = None;
        let mut identity: Option<Value> = None;
        let mut offset = 0;
        let mut width = 200;
        let mut first = true;
        while first || offset < addresses.len() {
            first = false;
            let chunk = &addresses[offset..(offset + width).min(addresses.len())];
            let reply = self.request("get_cards", json!({"addresses":chunk,"view":view}))?;
            if let Some(message) = reply_error(&reply) {
                let fault = reply["result"]
                    .get("structuredContent")
                    .cloned()
                    .unwrap_or_else(|| {
                        serde_json::from_str(&reply_text(&reply)).unwrap_or(Value::Null)
                    });
                if fault["code"] == "read_limit"
                    && matches!(
                        fault["limit_kind"].as_str(),
                        Some("reply_bytes" | "addresses")
                    )
                    && chunk.len() > 1
                {
                    width = chunk.len() / 2;
                    first = true;
                    continue;
                }
                bail!("zt: {message}");
            }
            let value: Value = serde_json::from_str(&reply_text(&reply))
                .context("incomplete Card read: answer is not JSON")?;
            let rows = value["cards"]
                .as_array()
                .context("incomplete Card read: missing cards array")?;
            let missing = value["missing"]
                .as_array()
                .context("incomplete Card read: missing missing-address list")?;
            if value["complete"] != true || !missing.is_empty() || rows.len() != chunk.len() {
                bail!(
                    "incomplete Card read: {} of {} required addresses; missing {}",
                    rows.len(),
                    chunk.len(),
                    value["missing"]
                );
            }
            for (at, row) in chunk.iter().zip(rows) {
                if row["address"].as_str() != Some(at) {
                    bail!("incomplete Card read: result order/address mismatch at `{at}`");
                }
            }
            let current = value["archive_revision"]
                .as_u64()
                .context("incomplete Card read: missing archive revision")?;
            if revision.is_some_and(|old| old != current) {
                bail!("incomplete Card read: changing view across archive revisions");
            }
            if let Some(chunk_id) = value.get("archive_identity").filter(|v| !v.is_null()) {
                if identity.as_ref().is_some_and(|old| old != chunk_id) {
                    bail!("incomplete Card read: changing read view (archive identity changed across chunks)");
                }
                identity = Some(chunk_id.clone());
            }
            revision = Some(current);
            cards.extend(rows.iter().cloned());
            offset += chunk.len();
        }
        Ok((
            CardRead {
                cards,
                archive_revision: revision.context("incomplete Card read: no revision")?,
            },
            identity,
        ))
    }

    /// Reads optional addresses in bounded chunks without failing on missing targets.
    /// Splits chunks on `read_limit`, validates each chunk against the core `get_cards` contract
    /// (`cards.len() + missing.len() == chunk.len()`, `complete == missing.is_empty()`),
    /// enforces one coherent `archive_revision`, and preserves ordered `(requested, card)` pairs (H9).
    pub fn cards_optional(&mut self, addresses: &[String], view: &str) -> Result<OptionalCardRead> {
        if addresses.is_empty() {
            let reply = self.call("get_cards", json!({"addresses": [], "view": view}))?;
            let rev = reply["archive_revision"]
                .as_u64()
                .context("incomplete Card read: missing archive revision")?;
            return Ok(OptionalCardRead {
                cards: Vec::new(),
                resolved: Vec::new(),
                missing: Vec::new(),
                archive_revision: rev,
            });
        }
        let mut cards = Vec::new();
        let mut resolved = Vec::new();
        let mut missing = Vec::new();
        let mut revision: Option<u64> = None;
        let mut offset = 0usize;
        let mut width = 64usize;
        while offset < addresses.len() {
            let end = (offset + width).min(addresses.len());
            let chunk = &addresses[offset..end];
            let reply = self.request("get_cards", json!({"addresses": chunk, "view": view}))?;
            if let Some(message) = reply_error(&reply) {
                let fault = reply["result"]
                    .get("structuredContent")
                    .cloned()
                    .unwrap_or_else(|| {
                        serde_json::from_str(&reply_text(&reply)).unwrap_or(Value::Null)
                    });
                if fault["code"] == "read_limit"
                    && matches!(
                        fault["limit_kind"].as_str(),
                        Some("reply_bytes" | "addresses")
                    )
                    && chunk.len() > 1
                {
                    width = chunk.len() / 2;
                    continue;
                }
                bail!("zt: {message}");
            }
            let value: Value = serde_json::from_str(&reply_text(&reply))
                .context("incomplete Card read: answer is not JSON")?;
            let (chunk_resolved, chunk_missing, current) = parse_optional_chunk(chunk, &value)?;
            if revision.is_some_and(|old| old != current) {
                bail!("incomplete Card read: changing view across archive revisions");
            }
            revision = Some(current);
            for (req, card) in chunk_resolved {
                cards.push(card.clone());
                resolved.push((req, card));
            }
            missing.extend(chunk_missing);
            offset += chunk.len();
        }
        Ok(OptionalCardRead {
            cards,
            resolved,
            missing,
            archive_revision: revision.context("incomplete Card read: no revision")?,
        })
    }
}

fn is_positive_decimal(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('0')
        && s.bytes().all(|b| b.is_ascii_digit())
        && s.parse::<u64>().is_ok()
}

/// Matches the core permanent Connection-handle grammar (`src/coord.rs::Handle::parse`):
/// `~<n>` or `~<n>#<k>`. Only permanent handles may resolve to a different canonical address.
fn is_permanent_handle(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('~') else {
        return false;
    };
    match rest.split_once('#') {
        Some((tree, local)) => is_positive_decimal(tree) && is_positive_decimal(local),
        None => is_positive_decimal(rest),
    }
}

/// Validates one `get_cards` chunk reply against the core contract (`src/read.rs:658-701`):
/// every requested address is accounted for in order as either a returned card or a `missing` entry,
/// and `complete == missing.is_empty()`. Ordinary addresses must match the returned card `address`
/// exactly; only permanent handles (`~n` / `~n#k`) may resolve to a canonical address (H9).
pub(crate) fn parse_optional_chunk(
    chunk: &[String],
    value: &Value,
) -> Result<(Vec<(String, Value)>, Vec<String>, u64)> {
    let rows = value["cards"]
        .as_array()
        .context("incomplete Card read: missing cards array")?;
    let miss_arr = value["missing"]
        .as_array()
        .context("incomplete Card read: missing missing-address list")?;
    let mut chunk_missing = Vec::with_capacity(miss_arr.len());
    for m in miss_arr {
        let s = m
            .as_str()
            .context("incomplete Card read: non-string entry in `missing`")?;
        chunk_missing.push(s.to_string());
    }
    let complete = value["complete"]
        .as_bool()
        .context("incomplete Card read: missing boolean `complete`")?;
    if complete != chunk_missing.is_empty() {
        bail!(
            "incomplete Card read: `complete` ({complete}) disagrees with missing count ({})",
            chunk_missing.len()
        );
    }
    if rows.len() + chunk_missing.len() != chunk.len() {
        bail!(
            "incomplete Card read: {} cards + {} missing != {} requested",
            rows.len(),
            chunk_missing.len(),
            chunk.len()
        );
    }
    // Verify missing entries are a subsequence of chunk (matching src/read.rs order) and pair
    // every remaining requested address in order with its returned card row.
    let mut miss_idx = 0usize;
    let mut found_reqs = Vec::with_capacity(rows.len());
    for req in chunk {
        if miss_idx < chunk_missing.len() && chunk_missing[miss_idx] == *req {
            miss_idx += 1;
        } else {
            found_reqs.push(req.clone());
        }
    }
    if miss_idx != chunk_missing.len() || found_reqs.len() != rows.len() {
        bail!("incomplete Card read: `missing` entries do not match requested chunk addresses");
    }
    let current = value["archive_revision"]
        .as_u64()
        .context("incomplete Card read: missing archive revision")?;
    let mut resolved = Vec::with_capacity(rows.len());
    for (req, row) in found_reqs.into_iter().zip(rows.iter().cloned()) {
        let Some(row_addr) = row["address"].as_str().filter(|s| !s.is_empty()) else {
            bail!("incomplete Card read: returned card for `{req}` lacks `address`");
        };
        if !is_permanent_handle(&req) && row_addr != req {
            bail!("incomplete Card read: requested `{req}` but received `{row_addr}`");
        }
        resolved.push((req, row));
    }
    Ok((resolved, chunk_missing, current))
}

#[derive(Clone, Debug)]
pub struct OptionalCardRead {
    pub cards: Vec<Value>,
    /// Ordered `(requested_address_or_handle, returned_card)` pairs.
    pub resolved: Vec<(String, Value)>,
    pub missing: Vec<String>,
    pub archive_revision: u64,
}

/// The text parts of a reply's content, joined by newlines.
pub fn reply_text(reply: &Value) -> String {
    reply["result"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| part["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The message of an error reply (`error`, or `isError` with the text, whose
/// JSON `error` field wins), or None for a reply that succeeded.
pub fn reply_error(reply: &Value) -> Option<String> {
    if !(reply.get("error").is_some_and(|e| !e.is_null())
        || reply["result"]["isError"].as_bool() == Some(true))
    {
        return None;
    }
    let message = reply["error"]["message"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| reply_text(reply));
    Some(
        serde_json::from_str::<Value>(&message)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_string))
            .unwrap_or(message),
    )
}

impl Drop for Zt {
    fn drop(&mut self) {
        if self.commands.is_some() {
            if let Err(e) = self.shutdown() {
                eprintln!("MCP cleanup: {e:#}");
            }
        }
    }
}

#[cfg(test)]
mod reply_line_tests {
    /// The client reads every reply the read limit it asks for allows, and a whole-archive `list_links`, which that
    /// limit does not bound (atkinson2015lectures: over 32 MiB).
    #[test]
    fn the_reply_line_cap_stays_above_the_read_limit_the_client_asks_for() {
        assert!(super::MAX_REPLY_LINE > super::READ_LIMIT);
        assert!(super::MAX_REPLY_LINE >= 64 * 1024 * 1024 * 2, "room for a whole-archive Link list");
    }

    #[test]
    fn exchange_poisons_client_only_on_transport_errors() {
        use super::*;
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", "ping", "-n", "10", "127.0.0.1"]);
            c
        } else {
            let mut c = Command::new("sleep");
            c.arg("10");
            c
        };
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let owned = owned::Owned::spawn(&mut cmd).unwrap();
        let (cmd_tx, cmd_rx) = mpsc::channel::<Exchange>();
        let (rep_tx, rep_rx) = mpsc::channel::<std::result::Result<Value, String>>();
        let worker = std::thread::spawn(move || {
            let _ = cmd_rx.recv();
            let _ = rep_tx.send(Ok(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": {"isError": true, "content": [{"type": "text", "text": r#"{"error":"locked"}"#}]}
            })));
            let _ = cmd_rx.recv();
            let _ = rep_tx.send(Err("zt mcp closed".to_string()));
        });
        let mut zt = Zt {
            process: owned,
            commands: Some(cmd_tx),
            replies: rep_rx,
            worker: Some(worker),
            deadline: Duration::from_secs(5),
            shutdown: Duration::from_secs(2),
            next: 1,
            server_info: Value::Null,
            initialization: Value::Null,
            declared: Vec::new(),
            poisoned: false,
        };
        assert!(zt.is_alive());
        let app_err_reply = zt.request("edit_card", json!({})).unwrap();
        assert_eq!(reply_error(&app_err_reply).as_deref(), Some("locked"));
        assert!(!zt.poisoned, "application refusals must not poison Zt");
        assert!(zt.is_alive());

        let transport_err = zt.request("edit_card", json!({})).unwrap_err();
        assert!(transport_err.is::<TransportFault>());
        assert!(zt.poisoned, "transport failures must poison Zt");
        assert!(!zt.is_alive());
    }

    #[test]
    fn parse_optional_chunk_rejects_short_replies_and_preserves_handle_order() {
        use super::*;
        let chunk = vec!["~7#4".to_string(), "K/missing".to_string(), "K/2".to_string()];
        // H9: short reply (`cards: [], missing: [], complete: false`) must be rejected.
        let short = json!({ "cards": [], "missing": [], "complete": false, "archive_revision": 5 });
        assert!(parse_optional_chunk(&chunk, &short).is_err());

        // Valid chunk with handle resolution (`~7#4` -> canonical `1/2`) preserves ordered mapping.
        let valid = json!({
            "cards": [
                { "address": "1/2", "title": "Promoted" },
                { "address": "K/2", "title": "Second" }
            ],
            "missing": ["K/missing"],
            "complete": false,
            "archive_revision": 5
        });
        let (resolved, missing, rev) = parse_optional_chunk(&chunk, &valid).unwrap();
        assert_eq!(rev, 5);
        assert_eq!(missing, vec!["K/missing"]);
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].0, "~7#4");
        assert_eq!(resolved[0].1["address"], "1/2");
        assert_eq!(resolved[1].0, "K/2");

        // H9: an ordinary address must match the returned card address exactly; returning a
        // different card (`Different/9` for `Other/4`) must fail closed.
        let wrong_card = json!({
            "cards": [{ "address": "Different/9", "title": "Wrong" }],
            "missing": [],
            "complete": true,
            "archive_revision": 5
        });
        assert!(parse_optional_chunk(&["Other/4".to_string()], &wrong_card).is_err());
    }
}
