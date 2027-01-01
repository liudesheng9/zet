//! A small client of `zt mcp` (the server Claude Code, Codex, and the zt
//! helper script use). zt-check reads Cards through it, so it sees the same
//! `get_card`, `get_model`, `get_tree`, and `list_trees` answers as every
//! other zt client, and it needs none of zt's code.
//! It mirrors the protocol of `zt-mcp.ps1`: `initialize`, then one
//! `tools/call` per call, one JSON message per line.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Read, Write};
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

#[derive(Debug)]
pub(crate) struct ToolFault {
    pub(crate) rpc_code: Option<i64>,
    pub(crate) message: String,
}

impl std::fmt::Display for ToolFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "zt: {}", self.message)
    }
}

impl std::error::Error for ToolFault {}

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
    compact_results: bool,
    restricted_batch: bool,
    corpus_export: bool,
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
/// - 2026-12-12 (`stein2011functional`): whole-archive `export_titles` reached ~69 MiB (`69,019,310 > 67,108,864`)
///   and tripped 64 MiB; raised to match `src/mcp.rs`'s 256 MiB per-connection cap while keeping `MAX_REPLY_LINE` at 1 GiB.
const READ_LIMIT: usize = 256 * 1024 * 1024;

/// The longest reply line the client reads: kept well above the archive's `ZT_READ_LIMIT_BYTES` cap (256 MiB)
/// while still bounding a runaway line.
/// - atkinson2015lectures (2026-11-02): with 32,000 Term uses in one book the whole-archive `list_links` reply
///   (a tool the read limit does not bound) passed 32 MiB and needed 256 MiB.
/// - stein2005real (2026-12-07): at ~630k distinct links across the archive, `list_links` (`content[0].text` +
///   `structuredContent`) reached ~260 MiB on one line and tripped 256 MiB with `transport_closed`.
const MAX_REPLY_LINE: usize = 1024 * 1024 * 1024;

/// How long a command waits for the configured service restart path before it reports an
/// infrastructure fault (R320). Every stage's archive work begins with this resolution.
pub const SERVICE_WAIT: Duration = Duration::from_secs(120);

/// The interval of the bounded service checks: short enough to notice a restart promptly,
/// long enough not to spin.
const SERVICE_POLL: Duration = Duration::from_millis(500);

/// One observation may wait for `zt status --quick`'s own bounded restart attempt (at most 30 seconds)
/// before it counts as no observation at all.
const SERVICE_OBSERVATION: Duration = Duration::from_secs(45);

/// What one `zt status --quick` observation reported about the service and the archive it serves.
#[derive(Clone, Debug)]
pub struct ServiceFacts {
    pub up: bool,
    pub pid: Option<String>,
    pub archive_root: Option<std::path::PathBuf>,
    pub revision: Option<u64>,
    /// The version the running daemon reports, when `zt status --quick` names it (R332).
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

/// Clears any cached service observation so the next start re-observes `zt status --quick`.
pub fn invalidate_observed_service() {
    if let Ok(mut guard) = SERVICE.lock() {
        *guard = None;
    }
}

/// One observation of the service, from the same program this client starts. `None` when the
/// program did not answer like `zt status --quick` at all (an isolated seam standing in for the MCP
/// server, for example, or one that does not answer within the observation bound), so a
/// stand-in never turns into a false service state.
pub fn observe_service(program: &str) -> Result<Option<ServiceFacts>> {
    let Some(output) = run_bounded(program, &["status", "--quick"], SERVICE_OBSERVATION)
        .inspect_err(|_| invalidate_observed_service())?
    else {
        invalidate_observed_service();
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let Some(facts) = parse_service_status(&text) else {
        invalidate_observed_service();
        return Ok(None);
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

fn parse_service_status(text: &str) -> Option<ServiceFacts> {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty() && value != "<unset>")
    };
    let state = field("state: ")?;
    Some(ServiceFacts {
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
    })
}

/// One bounded run of `<program> <arguments>`: `None` when it did not finish in time, so a program
/// that is not `zt` can never stall the caller. The child is killed and reaped, never left behind.
fn run_bounded(
    program: &str,
    arguments: &[&str],
    timeout: Duration,
) -> Result<Option<std::process::Output>> {
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to query `{program} {}`", arguments.join(" ")))?;
    let until = Instant::now() + timeout;
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    std::thread::scope(|scope| {
        let stdout = scope.spawn(move || drain_observation_pipe(stdout, until, observation_pipe_bytes));
        let stderr = scope.spawn(move || drain_observation_pipe(stderr, until, observation_pipe_bytes));
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(Some(status)),
                Ok(None) if Instant::now() < until => {
                    std::thread::sleep(
                        until.saturating_duration_since(Instant::now()).min(Duration::from_millis(20)),
                    );
                }
                Ok(None) => break Ok(None),
                Err(error) => break Err(error),
            }
        };
        if !matches!(status, Ok(Some(_))) {
            let _ = child.kill();
            let _ = child.wait();
        }
        let stdout = stdout.join().map_err(|_| anyhow::anyhow!("stdout reader panicked"))?;
        let stderr = stderr.join().map_err(|_| anyhow::anyhow!("stderr reader panicked"))?;
        match (status?, stdout?, stderr?) {
            (Some(status), Some(stdout), Some(stderr)) => {
                Ok(Some(std::process::Output { status, stdout, stderr }))
            }
            _ => Ok(None),
        }
    })
}

/// A scoped reader must be able to stop even if another process still owns the write end.
/// Read only after the platform reports available bytes or EOF, and share the child's deadline.
fn drain_observation_pipe<P: Read>(
    mut pipe: P,
    until: Instant,
    available: impl Fn(&P, Instant) -> io::Result<Option<usize>>,
) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    while let Some(count) = available(&pipe, until)? {
        if count == 0 {
            return Ok(Some(bytes));
        }
        let limit = count.min(buffer.len());
        match pipe.read(&mut buffer[..limit]) {
            Ok(0) => return Ok(Some(bytes)),
            Ok(read) => bytes.extend_from_slice(&buffer[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}

#[cfg(unix)]
fn observation_pipe_bytes(
    pipe: &impl std::os::fd::AsRawFd,
    until: Instant,
) -> io::Result<Option<usize>> {
    let mut fd = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    while let Some(remaining) = until.checked_duration_since(Instant::now()) {
        let millis = remaining.as_millis().max(1).min(i32::MAX as u128) as i32;
        // This thread is the only reader. POLLIN and POLLHUP let its next read make progress.
        match unsafe { libc::poll(&mut fd, 1, millis) } {
            0 => continue,
            -1 => {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
            _ => return Ok(Some(usize::MAX)),
        }
    }
    Ok(None)
}

#[cfg(windows)]
fn observation_pipe_bytes(
    pipe: &impl std::os::windows::io::AsRawHandle,
    until: Instant,
) -> io::Result<Option<usize>> {
    use windows_sys::Win32::Foundation::{ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, HANDLE};
    // PeekNamedPipe works on the anonymous pipes created by Command. Its windows-sys module
    // requires an additional feature, so bind just this function.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(
            pipe: HANDLE,
            buffer: *mut std::ffi::c_void,
            size: u32,
            read: *mut u32,
            available: *mut u32,
            left: *mut u32,
        ) -> i32;
    }
    while let Some(remaining) = until.checked_duration_since(Instant::now()) {
        let mut available = 0;
        let ok = unsafe {
            PeekNamedPipe(
                pipe.as_raw_handle(), std::ptr::null_mut(), 0,
                std::ptr::null_mut(), &mut available, std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let error = io::Error::last_os_error();
            return match error.raw_os_error().map(|code| code as u32) {
                Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED) => Ok(Some(0)),
                _ => Err(error),
            };
        }
        if available > 0 {
            return Ok(Some(available as usize));
        }
        std::thread::sleep(remaining.min(Duration::from_millis(10)));
    }
    Ok(None)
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
            compact_results: false,
            restricted_batch: false,
            corpus_export: false,
            declared,
            poisoned: false,
        };
        zt.initialize(&program)?;
        Ok(zt)
    }

    fn initialize(&mut self, program: &str) -> Result<()> {
        let mut hello = self.exchange(
            json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": { "experimental": {
                        "ztCompactResults": { "version": 1 },
                        "ztRestrictedBatch": { "version": 1 },
                        "ztCorpusExport": { "version": 1 }
                    } }
                }
            }),
            Some(json!(0)),
            "initialize",
        )
        .with_context(|| {
            format!(
                "`{program} mcp {}` did not answer initialize (a zt before 0.50.0 has no Write scope)",
                self.declared.join(" ")
            )
        })?;
        let result = hello
            .get_mut("result")
            .map(Value::take)
            .unwrap_or(Value::Null);
        let experimental = &result["capabilities"]["experimental"];
        let version_one = |name: &str| {
            let capability = &experimental[name];
            capability.is_object() && capability["version"].as_u64() == Some(1)
        };
        self.compact_results = version_one("ztCompactResults");
        self.restricted_batch = version_one("ztRestrictedBatch");
        self.corpus_export = version_one("ztCorpusExport");
        self.server_info = result["serverInfo"].clone();
        self.initialization = result;
        self.exchange(
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            None,
            "initialized notification",
        )?;
        Ok(())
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

    /// Whether the server echoed version 1 of `ztCompactResults` at initialize.
    pub fn supports_compact_results(&self) -> bool {
        self.compact_results
    }

    /// Whether the server echoed version 1 of `ztRestrictedBatch` at initialize.
    pub fn supports_restricted_batch(&self) -> bool {
        self.restricted_batch
    }

    /// Whether the server echoed version 1 of `ztCorpusExport` at initialize.
    pub fn supports_corpus_export(&self) -> bool {
        self.corpus_export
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

    /// One tool call, decoding structured content or the legacy JSON text.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let reply = self.request(tool, arguments)?;
        if let Some(message) = reply_error(&reply) {
            return Err(ToolFault {
                rpc_code: reply["error"]["code"].as_i64(),
                message,
            }
            .into());
        }
        reply_value(reply).with_context(|| format!("{tool}: the answer is not JSON"))
    }

    /// Read the Links to these targets in one archive and revision across all chunks and pages.
    pub fn list_links_for(
        &mut self,
        targets: &[String],
        expected_revision: Option<u64>,
    ) -> Result<Value> {
        let mut seen_targets = HashSet::new();
        let targets: Vec<&str> = targets
            .iter()
            .map(String::as_str)
            .filter(|target| seen_targets.insert(*target))
            .collect();
        let mut revision = expected_revision;
        let mut identity = None;
        let mut links = Vec::new();
        let mut seen_links = HashSet::new();
        for chunk in targets.chunks(500).chain(targets.is_empty().then_some(&[][..])) {
            let mut arguments = json!({ "targets": chunk, "limit": 2000 });
            let mut cursors = HashSet::new();
            loop {
                let mut page = self.call("list_links", arguments.clone()).map_err(|err| {
                    if err.to_string().contains("changing_view") {
                        err.context("incomplete link read: changing view")
                    } else {
                        err
                    }
                })?;
                let current = page["archive_revision"]
                    .as_u64()
                    .context("incomplete link read: changing view (missing archive_revision)")?;
                if *revision.get_or_insert(current) != current {
                    bail!("incomplete link read: changing view across archive revisions");
                }
                let current_identity = page.get("archive_identity")
                    .filter(|identity| !identity.is_null())
                    .context("incomplete link read: changing view (missing archive_identity)")?;
                if current_identity["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
                    bail!("incomplete link read: changing view (missing or empty archive_identity.id)");
                }
                if &*identity.get_or_insert_with(|| current_identity.clone()) != current_identity {
                    bail!("incomplete link read: changing view (archive identity changed across chunks or pages)");
                }

                let complete = page["complete"] == true;
                if !complete {
                    let next = page["next_cursor"]
                        .as_str()
                        .filter(|cursor| !cursor.is_empty())
                        .context("incomplete link read: changing view (missing next_cursor)")?;
                    if !cursors.insert(next.to_owned()) {
                        bail!("incomplete link read: changing view (repeated next_cursor)");
                    }
                    arguments["cursor"] = json!(next);
                }
                let rows = page["links"]
                    .as_array_mut()
                    .context("incomplete link read: missing links")?;
                for link in rows.drain(..) {
                    // A Handle and the filing address may appear in different chunks.
                    if let (Some(source), Some(target)) =
                        (link["source"].as_str(), link["target"].as_str())
                        && !seen_links.insert((source.to_owned(), target.to_owned()))
                    {
                        continue;
                    }
                    links.push(link);
                }
                if complete {
                    break;
                }
            }
        }
        Ok(json!({ "archive_revision": revision, "archive_identity": identity, "links": links }))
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

    /// Bounded Card read that verifies archive and Card identities across chunks.
    pub fn cards_with_identity(
        &mut self,
        addresses: &[String],
        view: &str,
    ) -> Result<(CardRead, Option<Value>)> {
        let decoded = read_card_chunks(addresses, 200, true, |chunk| {
            self.request("get_cards", json!({"addresses": chunk, "view": view}))
        })?;
        Ok((
            CardRead {
                cards: decoded.resolved.into_iter().map(|(_, card)| card).collect(),
                archive_revision: decoded.revision,
            },
            Some(decoded.identity),
        ))
    }

    /// Reads optional addresses in bounded chunks without failing on missing targets.
    /// Splits chunks on `read_limit`, validates each chunk against the core `get_cards` contract
    /// (`cards.len() + missing.len() == chunk.len()`, `complete == missing.is_empty()`),
    /// verifies archive and Card identities, and preserves ordered `(requested, card)` pairs (H9).
    pub fn cards_optional(&mut self, addresses: &[String], view: &str) -> Result<OptionalCardRead> {
        let decoded = self.read_optional_cards(addresses, view)?;
        Ok(OptionalCardRead {
            // Existing callers consume both public projections as owned Values.
            cards: decoded.resolved.iter().map(|(_, card)| card.clone()).collect(),
            resolved: decoded.resolved,
            missing: decoded.missing,
            archive_revision: decoded.revision,
        })
    }

    /// Read one optional Card without materializing both of the bulk API's projections.
    pub(crate) fn optional_card(&mut self, address: &str, view: &str) -> Result<Option<Value>> {
        let decoded = self.read_optional_cards(&[address.to_owned()], view)?;
        Ok(decoded.resolved.into_iter().next().map(|(_, card)| card))
    }

    fn read_optional_cards(&mut self, addresses: &[String], view: &str) -> Result<DecodedCards> {
        read_card_chunks(addresses, 64, false, |chunk| {
            self.request("get_cards", json!({"addresses": chunk, "view": view}))
        })
    }
}

struct DecodedCards {
    resolved: Vec<(String, Value)>,
    missing: Vec<String>,
    revision: u64,
    identity: Value,
}

fn read_card_chunks(
    addresses: &[String],
    mut width: usize,
    required: bool,
    mut request: impl FnMut(&[String]) -> Result<Value>,
) -> Result<DecodedCards> {
    let mut resolved = Vec::new();
    let mut missing = Vec::new();
    let mut archive = None;
    let mut ids_by_address = HashMap::new();
    let mut addresses_by_id = HashMap::new();
    let mut found_by_request = HashMap::new();
    let mut offset = 0;
    loop {
        let chunk = &addresses[offset..(offset + width).min(addresses.len())];
        let reply = request(chunk)?;
        if let Some(message) = reply_error(&reply) {
            let fault = reply_value(reply).unwrap_or(Value::Null);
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
        let mut value = reply_value(reply)
            .context("incomplete Card read: answer is not JSON")?;
        let (chunk_resolved, chunk_missing, revision) = decode_card_chunk(chunk, &mut value)?;
        let identity = value
            .get("archive_identity")
            .filter(|id| !id.is_null())
            .context("incomplete Card read: missing archive_identity")?;
        if identity["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
            bail!("incomplete Card read: missing or empty archive_identity.id");
        }
        let (first_revision, first_identity) =
            archive.get_or_insert_with(|| (revision, identity.clone()));
        if *first_revision != revision {
            bail!("incomplete Card read: changing view across archive revisions");
        }
        if &*first_identity != identity {
            bail!("incomplete Card read: changing read view (archive identity changed across chunks)");
        }
        if required && !chunk_missing.is_empty() {
            bail!(
                "incomplete Card read: {} of {} required addresses; missing {}",
                chunk_resolved.len(),
                chunk.len(),
                value["missing"]
            );
        }
        for (requested, card) in &chunk_resolved {
            let address = card["address"]
                .as_str()
                .context("incomplete Card read: missing address")?;
            let id = card["card_id"]
                .as_str()
                .filter(|id| !id.trim().is_empty())
                .with_context(|| {
                    format!("incomplete Card read: returned Card for `{requested}` lacks `card_id`")
                })?;
            // Canonical addresses and Card IDs are one-to-one within this view. A repeated alias
            // must also keep resolving to the same canonical Card.
            let old_id = ids_by_address
                .entry(address.to_owned())
                .or_insert_with(|| id.to_owned());
            let old_address = addresses_by_id
                .entry(id.to_owned())
                .or_insert_with(|| address.to_owned());
            let old_target = found_by_request
                .entry(requested.clone())
                .or_insert_with(|| Some(address.to_owned()));
            if old_id.as_str() != id || old_address.as_str() != address
                || old_target.as_deref() != Some(address) {
                bail!("incomplete Card read: changing read view (card_id or address changed for `{requested}`)");
            }
        }
        for requested in &chunk_missing {
            if found_by_request.entry(requested.clone()).or_insert(None).is_some() {
                bail!("incomplete Card read: changing read view (Card `{requested}` became missing)");
            }
        }
        resolved.extend(chunk_resolved);
        missing.extend(chunk_missing);
        offset += chunk.len();
        if offset == addresses.len() {
            return Ok(DecodedCards {
                resolved,
                missing,
                revision,
                identity: identity.clone(),
            });
        }
    }
}

/// Validates one `get_cards` chunk reply against the core contract in `src/read.rs`:
/// every requested address is accounted for in order as either a returned card or a `missing` entry,
/// and `complete == missing.is_empty()`. A result matches its request by the canonical `address`
/// or an echoed `requested` alias.
fn decode_card_chunk(
    chunk: &[String],
    value: &mut Value,
) -> Result<(Vec<(String, Value)>, Vec<String>, u64)> {
    let Some(Value::Array(rows)) = value.get_mut("cards").map(Value::take) else {
        bail!("incomplete Card read: missing cards array");
    };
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
    for (req, row) in found_reqs.into_iter().zip(rows) {
        let Some(row_addr) = row["address"].as_str().filter(|s| !s.is_empty()) else {
            bail!("incomplete Card read: returned card for `{req}` lacks `address`");
        };
        if row_addr != req.as_str() && row["requested"].as_str() != Some(req.as_str()) {
            bail!("incomplete Card read: requested `{req}` but received `{row_addr}`");
        }
        resolved.push((req, row));
    }
    Ok((resolved, chunk_missing, current))
}

#[derive(Clone, Debug)]
pub struct OptionalCardRead {
    pub cards: Vec<Value>,
    /// Ordered `(requested_address_or_alias, returned_card)` pairs.
    pub resolved: Vec<(String, Value)>,
    pub missing: Vec<String>,
    pub archive_revision: u64,
}

fn reply_value(mut reply: Value) -> serde_json::Result<Value> {
    if let Some(structured) = reply.pointer_mut("/result/structuredContent").filter(|v| !v.is_null()) {
        return Ok(structured.take());
    }
    serde_json::from_str(&reply_text(&reply))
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

/// The structured JSON payload of an MCP tool reply: prefers `result.structuredContent`
/// when it is a JSON object (including negotiated compact replies), falling back to
/// parsing `reply_text(reply)` for legacy servers.
pub fn reply_json(reply: &Value) -> std::result::Result<Value, serde_json::Error> {
    if let Some(structured) = reply.pointer("/result/structuredContent").filter(|v| v.is_object()) {
        return Ok(structured.clone());
    }
    serde_json::from_str(&reply_text(reply))
}

/// The message of an error reply, from the RPC error, structured content, or legacy text.
/// Returns None for a successful reply.
pub fn reply_error(reply: &Value) -> Option<String> {
    if !(reply.get("error").is_some_and(|e| !e.is_null())
        || reply["result"]["isError"].as_bool() == Some(true))
    {
        return None;
    }
    let message = reply["error"]["message"]
        .as_str()
        .or_else(|| reply["result"]["structuredContent"]["error"].as_str())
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
pub(crate) use reply_line_tests::{stub_tool, stub_tool_exchange};

#[cfg(test)]
mod reply_line_tests {
    use super::*;

    #[test]
    fn reply_json_prefers_compact_payload_and_falls_back_to_legacy_text() {
        let compact = json!({"result": {
            "content": [{"type": "text", "text": "Structured result."}],
            "structuredContent": {"cards": []}
        }});
        assert_eq!(reply_json(&compact).unwrap(), json!({"cards": []}));

        let mut legacy = json!({"result": {
            "content": [{"type": "text", "text": "{\"cards\":[1]}"}]
        }});
        assert_eq!(reply_json(&legacy).unwrap(), json!({"cards": [1]}));

        legacy["result"]["structuredContent"] = json!([2]);
        assert_eq!(reply_json(&legacy).unwrap(), json!({"cards": [1]}));
    }

    #[test]
    fn quick_status_output_supplies_service_facts() {
        let facts = parse_service_status(concat!(
            "state: up\r\n",
            "pid: 42\r\n",
            "gui: http://127.0.0.1:9000\r\n",
            "archive_root: archive with spaces\r\n",
            "sqlite: archive with spaces/zt.sqlite3\r\n",
            "revision: 123\r\n",
            "daemon: version=0.64.0 started=111 last_heartbeat=222\r\n",
            "last_exit: abnormal pid 41 version 0.64.0\r\n",
        ))
        .expect("quick status");
        assert!(facts.up);
        assert_eq!(facts.pid.as_deref(), Some("42"));
        assert_eq!(
            facts.archive_root.as_deref(),
            Some(std::path::Path::new("archive with spaces"))
        );
        assert_eq!(facts.revision, Some(123));
        assert_eq!(facts.version.as_deref(), Some("0.64.0"));
        assert!(facts.last_exit_abnormal);

        let down = parse_service_status("state: down\narchive_root: <unset>\n")
            .expect("unconfigured quick status");
        assert!(!down.up);
        assert!(down.archive_root.is_none());
        assert!(down.pid.is_none());
        assert!(down.revision.is_none());
        assert!(!down.last_exit_abnormal);
    }

    fn stub_client(
        respond: impl FnOnce(Receiver<Exchange>, Sender<std::result::Result<Value, String>>)
            + Send
            + 'static,
    ) -> Zt {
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
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (rep_tx, rep_rx) = mpsc::channel();
        let worker = std::thread::spawn(move || respond(cmd_rx, rep_tx));
        Zt {
            process: owned,
            commands: Some(cmd_tx),
            replies: rep_rx,
            worker: Some(worker),
            deadline: Duration::from_secs(5),
            shutdown: Duration::from_secs(2),
            next: 1,
            server_info: Value::Null,
            initialization: Value::Null,
            compact_results: false,
            restricted_batch: false,
            corpus_export: false,
            declared: Vec::new(),
            poisoned: false,
        }
    }

    pub(crate) fn stub_tool(mut response: impl FnMut(&Value) -> Value + Send + 'static) -> Zt {
        stub_tool_exchange(move |request| {
            let value = response(&request["params"]);
            json!({"result": {"content": [{"type": "text", "text": value.to_string()}]}})
        })
    }

    pub(crate) fn stub_tool_exchange(
        mut response: impl FnMut(&Value) -> Value + Send + 'static,
    ) -> Zt {
        stub_client(move |requests, replies| {
            for request in requests {
                let mut reply = response(&request.message);
                if let Some(id) = request.id {
                    reply["id"] = id;
                }
                if replies.send(Ok(reply)).is_err() {
                    break;
                }
            }
        })
    }

    #[test]
    fn negotiates_experimental_capabilities_and_prefers_structured_content() {
        let experimental = json!({
            "ztCompactResults": {"version": 1},
            "ztRestrictedBatch": {"version": 1},
            "ztCorpusExport": {"version": 1},
        });
        let mut zt = stub_tool_exchange(move |request| match request["method"].as_str() {
            Some("initialize") => {
                assert_eq!(request["params"]["capabilities"]["experimental"], experimental);
                json!({"result": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {"experimental": experimental},
                    "serverInfo": {"version": "1.0"}
                }})
            }
            Some("notifications/initialized") => Value::Null,
            Some("tools/call") => json!({"result": {
                "content": [{"type": "text", "text": "Structured result."}],
                "structuredContent": {"cards": []}
            }}),
            method => panic!("unexpected MCP method {method:?}"),
        });
        zt.initialize("stub").unwrap();
        assert!(zt.supports_compact_results());
        assert!(zt.supports_restricted_batch());
        assert!(zt.supports_corpus_export());
        assert_eq!(zt.call("get_cards", json!({})).unwrap(), json!({"cards": []}));
    }

    #[test]
    fn legacy_server_omits_experimental_capabilities_and_returns_json_text() {
        let mut zt = stub_tool_exchange(|request| match request["method"].as_str() {
            Some("initialize") => json!({"result": {
                "protocolVersion": "2025-06-18",
                "capabilities": {"tools": {}},
                "serverInfo": {"version": "0.64"}
            }}),
            Some("notifications/initialized") => Value::Null,
            Some("tools/call") => json!({"result": {
                "content": [{"type": "text", "text": "{\"cards\":[]}"}]
            }}),
            method => panic!("unexpected MCP method {method:?}"),
        });
        zt.initialize("stub").unwrap();
        assert!(!zt.supports_compact_results());
        assert!(!zt.supports_restricted_batch());
        assert!(!zt.supports_corpus_export());
        assert_eq!(zt.call("get_cards", json!({})).unwrap(), json!({"cards": []}));
    }

    #[test]
    fn negotiates_only_exact_version_one_capability_objects() {
        let mut zt = stub_tool_exchange(|request| match request["method"].as_str() {
            Some("initialize") => json!({"result": {"capabilities": {"experimental": {
                "ztCompactResults": true,
                "ztRestrictedBatch": {"version": 2},
                "ztCorpusExport": {"version": 1}
            }}}}),
            Some("notifications/initialized") => Value::Null,
            method => panic!("unexpected MCP method {method:?}"),
        });
        zt.initialize("stub").unwrap();
        assert!(!zt.supports_compact_results());
        assert!(!zt.supports_restricted_batch());
        assert!(zt.supports_corpus_export());
    }

    /// The client reads every reply the read limit it asks for allows, and a whole-archive `list_links`, which that
    /// limit does not bound (atkinson2015lectures: over 32 MiB).
    #[test]
    fn the_reply_line_cap_stays_above_the_read_limit_the_client_asks_for() {
        assert_eq!(super::READ_LIMIT, 256 * 1024 * 1024, "matches zt mcp's 256 MiB ZT_READ_LIMIT_BYTES cap");
        assert!(super::MAX_REPLY_LINE > super::READ_LIMIT);
        assert!(super::MAX_REPLY_LINE >= 256 * 1024 * 1024 * 2, "room for a whole-archive Link list");
    }

    #[test]
    fn exchange_poisons_client_only_on_transport_errors() {
        let mut zt = stub_client(|cmd_rx, rep_tx| {
            let _ = cmd_rx.recv();
            let _ = rep_tx.send(Ok(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": {"isError": true, "content": [{"type": "text", "text": r#"{"error":"locked"}"#}]}
            })));
            let _ = cmd_rx.recv();
            let _ = rep_tx.send(Err("zt mcp closed".to_string()));
        });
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
    fn link_reads_reject_missing_or_changed_archive_identity_at_the_same_revision() {
        for (target_count, second_identity) in [(1, json!({"id": "B"})), (501, Value::Null)] {
            let mut page = 0;
            let mut zt = stub_tool(move |params| {
                assert_eq!(params["name"], "list_links");
                page += 1;
                let more = target_count == 1 && page == 1;
                let mut reply = json!({
                    "archive_revision": 7, "links": [], "complete": !more,
                    "next_cursor": more.then_some("page-two"),
                });
                if page == 1 {
                    reply["archive_identity"] = json!({"id": "A"});
                } else if !second_identity.is_null() {
                    reply["archive_identity"] = second_identity.clone();
                }
                reply
            });
            let targets: Vec<_> = (0..target_count).map(|i| format!("K/{i}")).collect();
            let error = zt.list_links_for(&targets, Some(7)).unwrap_err();
            let expected = if target_count == 1 { "archive identity changed" } else { "missing archive_identity" };
            assert!(error.to_string().contains(expected), "{error}");
        }
    }

    #[test]
    fn required_and_optional_reads_reject_chunk_identity_changes() {
        let cases = [
            (Some("A"), "Card A", None),
            (Some("B"), "Card A", Some("archive identity changed")),
            (Some("A"), "Card B", Some("card_id or address changed")),
            (None, "Card A", Some("missing archive_identity")),
            (Some(""), "Card A", Some("missing or empty archive_identity.id")),
            (Some("A"), "", Some("lacks `card_id`")),
        ];
        let mut zt = stub_client(move |requests, replies| {
            for _ in 0..2 {
                for (archive, card, _) in cases {
                    let request = requests.recv().unwrap();
                    assert_eq!(request.message["params"]["arguments"]["addresses"], json!(["K/1", "K/1"]));
                    replies.send(Ok(json!({
                        "id": request.id,
                        "result": {"isError": true, "structuredContent": {"code": "read_limit", "limit_kind": "addresses"}}
                    }))).unwrap();
                    for (archive, card) in [(Some("A"), "Card A"), (archive, card)] {
                        let request = requests.recv().unwrap();
                        assert_eq!(request.message["params"]["arguments"]["addresses"], json!(["K/1"]));
                        let mut value = json!({
                            "cards": [{"requested": "K/1", "address": "K/1", "card_id": card}],
                            "missing": [], "complete": true, "archive_revision": 7
                        });
                        if let Some(archive) = archive {
                            value["archive_identity"] = if archive.is_empty() {
                                json!({})
                            } else {
                                json!({"id": archive, "path": "archive"})
                            };
                        }
                        if card.is_empty() {
                            value["cards"][0].as_object_mut().unwrap().remove("card_id");
                        }
                        replies.send(Ok(json!({
                            "id": request.id,
                            "result": {
                                "structuredContent": value,
                                "content": [{"type": "text", "text": "legacy text is not JSON"}]
                            }
                        }))).unwrap();
                    }
                }
            }
        });
        let addresses = ["K/1".to_string(), "K/1".to_string()];
        for required in [true, false] {
            for (_, _, expected) in cases {
                let result = if required {
                    zt.cards_with_identity(&addresses, "text").map(|(read, identity)| {
                        assert_eq!(identity, Some(json!({"id": "A", "path": "archive"})));
                        assert_eq!(read.archive_revision, 7);
                        read.cards.len()
                    })
                } else {
                    zt.cards_optional(&addresses, "text").map(|read| {
                        assert_eq!(read.archive_revision, 7);
                        assert_eq!(read.resolved.len(), 2);
                        read.cards.len()
                    })
                };
                if let Some(expected) = expected {
                    let error = result.unwrap_err().to_string();
                    assert!(error.contains(expected), "{error}");
                } else {
                    assert_eq!(result.unwrap(), 2);
                }
            }
        }
    }

    #[test]
    fn required_and_optional_reads_resolve_aliases_to_filing_addresses() {
        let aliases = ["place:79294029-e61d-4a64-8c1d-c5435a58ee2a", "~7/2|a", "~7#4"];
        let addresses = aliases.map(str::to_owned);
        let mut zt = stub_tool(move |params| {
            assert_eq!(params["name"], "get_cards");
            assert_eq!(params["arguments"]["addresses"], json!(aliases));
            let cards: Vec<_> = aliases
                .iter()
                .map(|at| json!({"requested": at, "address": "1/2", "card_id": "Card A"}))
                .collect();
            json!({
                "cards": cards, "missing": [], "complete": true,
                "archive_revision": 7, "archive_identity": {"id": "A"}
            })
        });
        let (required, _) = zt.cards_with_identity(&addresses, "text").unwrap();
        let optional = zt.cards_optional(&addresses, "text").unwrap();
        assert_eq!(required.cards, optional.cards);
        assert_eq!(optional.resolved.len(), addresses.len());
        assert!(optional.missing.is_empty());
        for ((requested, row), alias) in optional.resolved.iter().zip(&addresses) {
            assert_eq!(requested, alias);
            assert_eq!(row["address"], "1/2");
            assert_eq!(row["card_id"], "Card A");
        }
    }

    #[test]
    fn card_chunk_decoder_rejects_short_replies_and_preserves_handle_order() {
        let chunk = vec!["~7#4".to_string(), "K/missing".to_string(), "K/2".to_string()];
        // H9: short reply (`cards: [], missing: [], complete: false`) must be rejected.
        let mut short = json!({ "cards": [], "missing": [], "complete": false, "archive_revision": 5 });
        assert!(decode_card_chunk(&chunk, &mut short).is_err());

        // Valid chunk with handle resolution (`~7#4` -> canonical `1/2`) preserves ordered mapping.
        let mut valid = json!({
            "cards": [
                { "requested": "~7#4", "address": "1/2", "title": "Promoted" },
                { "requested": "Other/2", "address": "K/2", "title": "Second" }
            ],
            "missing": ["K/missing"],
            "complete": false,
            "archive_revision": 5
        });
        let (resolved, missing, rev) = decode_card_chunk(&chunk, &mut valid).unwrap();
        assert_eq!(rev, 5);
        assert_eq!(missing, vec!["K/missing"]);
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].0, "~7#4");
        assert_eq!(resolved[0].1["address"], "1/2");
        assert_eq!(resolved[1].0, "K/2");

        // A row with neither identifier matching the request must fail closed.
        let wrong_card = json!({
            "cards": [{ "address": "Different/9", "title": "Wrong" }],
            "missing": [],
            "complete": true,
            "archive_revision": 5
        });
        assert!(decode_card_chunk(&["Other/4".to_string()], &mut wrong_card.clone()).is_err());
        assert!(decode_card_chunk(&["~7#4".to_string()], &mut wrong_card.clone()).is_err());
    }
}
