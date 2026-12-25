//! The GUI: a local, browser-based view of the card space.
//!
//! The service daemon runs the GUI server for its whole life, so the GUI is up exactly while
//! the service is; `zt gui` only tells where it listens. The server binds to the loopback
//! interface only, answers API calls that carry the per-service token embedded in its page,
//! and performs every change through the same Card operations as the shell commands and the
//! Session.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, ErrorCode, InterruptHandle};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::card_style::{self, StyleFields};
use crate::connection::optional_plan_hash;
use crate::link::{BrokenReason, ClassifiedLink, LinkBody, LinkForm, LinkStatus};
use crate::link_index::ArchiveStamp;
use crate::model::{Emphasis, Facet};
use crate::ops::{self, Snapshot, TypeChange};
use crate::{Access, CardType, Workspace};

mod document;
#[cfg(test)]
mod browse_lag_tests;
#[cfg(test)]
mod large_tree_tests;

/// The GUI is the human's own tool and may change both Workspaces.
const ACCESS: Access = Access::Owner;

/// How long a GUI request waits for the edit lock before it reports contention.
const EDIT_PATIENCE: Duration = crate::ops::EDIT_PATIENCE;

const INDEX_HTML: &str = include_str!("gui/index.html");
const APP_CSS: &str = include_str!("gui/app.css");
const APP_JS: &str = include_str!("gui/app.js");
const DRAFT_JS: &str = include_str!("gui/draft.js");
const ASK_JS: &str = include_str!("gui/ask.js");
const FEATURES_JS: &str = include_str!("gui/features.js");
const LOCK_JS: &str = include_str!("gui/lock.js");
const CONNECTIONS_JS: &str = include_str!("gui/connections.js");
const LAYOUT_JS: &str = include_str!("gui/layout.js");
const CHART_JS: &str = include_str!("gui/chart-frame.js");
const KATEX_JS: &str = include_str!("gui/vendor/katex/katex.min.js");
const KATEX_CSS: &str = include_str!("gui/vendor/katex/katex.min.css");
const PORTABLE_CSS: &str = include_str!("gui/portable.css");
const PORTABLE_RULES_JS: &str = include_str!("gui/portable-rules.js");
const PORTABLE_JS: &str = include_str!("gui/portable.js");

/// KaTeX's fonts, served next to its stylesheet so math renders offline.
macro_rules! katex_fonts {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("gui/vendor/katex/fonts/", $name)))),*]
    };
}
const KATEX_FONTS: &[(&str, &[u8])] = katex_fonts![
    "KaTeX_AMS-Regular.woff2",
    "KaTeX_Caligraphic-Bold.woff2",
    "KaTeX_Caligraphic-Regular.woff2",
    "KaTeX_Fraktur-Bold.woff2",
    "KaTeX_Fraktur-Regular.woff2",
    "KaTeX_Main-Bold.woff2",
    "KaTeX_Main-BoldItalic.woff2",
    "KaTeX_Main-Italic.woff2",
    "KaTeX_Main-Regular.woff2",
    "KaTeX_Math-BoldItalic.woff2",
    "KaTeX_Math-Italic.woff2",
    "KaTeX_SansSerif-Bold.woff2",
    "KaTeX_SansSerif-Italic.woff2",
    "KaTeX_SansSerif-Regular.woff2",
    "KaTeX_Script-Regular.woff2",
    "KaTeX_Size1-Regular.woff2",
    "KaTeX_Size2-Regular.woff2",
    "KaTeX_Size3-Regular.woff2",
    "KaTeX_Size4-Regular.woff2",
    "KaTeX_Typewriter-Regular.woff2",
];

/// How many rendered charts the server keeps for `/chart/<id>`.
const CHART_CAPACITY: usize = 512;
/// How many hits the search tray asks for, in either mode.
const SEARCH_LIMIT: usize = 80;
/// The most current candidates the optional Bridge report projection may return (§12.2, D293).
const BRIDGE_CANDIDATES_MAX: usize = 20;
/// How long the optional installed helper may run before it is cancelled (§12.2, D293).
const BRIDGE_HELPER_LIFETIME: Duration = Duration::from_secs(10);
/// The most report projections the server keeps: one per report content, archive revision, and
/// Card.
const BRIDGE_PROJECTION_CACHE: usize = 32;
/// The largest Bridge report the reader may select: a report reviews one frozen plan.
const BRIDGE_REPORT_MAX_BYTES: u64 = 16 * 1024 * 1024;
/// The longest report path the reader may select.
const BRIDGE_REPORT_MAX_PATH: usize = 4096;
/// Names the installed `zt-digest` helper when it is not on `PATH` (tests name one exactly).
const BRIDGE_HELPER_ENV: &str = "ZT_DIGEST_HELPER";
const DEFAULT_PORT: u16 = 4717;
/// Overrides the port the service's GUI listens on; `0` lets the system choose one.
const PORT_ENV: &str = "ZT_GUI_PORT";
const TOKEN_HEADER: &str = "X-ZT-Token";

/// `zt gui [--open]`: tell where the service's GUI listens. The GUI runs inside the service,
/// so it is up while the service is up; this command starts nothing but, with `--open`, a
/// window onto it.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let open = match args {
        [] => false,
        [flag] if flag == "--open" => true,
        _ => bail!(
            "usage: zt gui [--open]; the GUI runs with the service, so `--port` and `--no-open` are gone (set {PORT_ENV} before `zt up` to choose the port)"
        ),
    };
    let root = crate::require_service_up()?;
    let Some(url) = recorded_url(&root) else {
        bail!(
            "the service has no GUI; it may predate zt 0.14 (restart it with `zt down` and `zt up`) or its GUI could not start (see {})",
            crate::log_path(&root).display()
        );
    };
    println!("zt gui: {url}");
    if let Some(port) = url_port(&url) {
        println!("port: {port}");
    }
    if open {
        open_window(&url);
    }
    Ok(())
}

/// The URL of the running service's GUI, as its daemon recorded it.
pub(crate) fn recorded_url(root: &Path) -> Option<String> {
    let url = fs::read_to_string(record_path(root)).ok()?;
    let url = url.trim();
    (!url.is_empty()).then(|| url.to_string())
}

fn url_port(url: &str) -> Option<u16> {
    url.strip_prefix("http://127.0.0.1:")?
        .trim_end_matches('/')
        .parse()
        .ok()
}

fn record_path(root: &Path) -> PathBuf {
    root.join("zt.gui")
}

/// Forget the GUI's address; the daemon that recorded it is gone or going.
pub(crate) fn clear_record(root: &Path) {
    let _ = fs::remove_file(record_path(root));
}

/// What one `/api/card` answer carries beyond its default (#242, #255).
#[derive(Clone, Copy, Default)]
struct CardParts {
    /// Every Side successor, not only the first.
    all_sides: bool,
    /// Every inbound, Reverse-link and Term-use entry, not only the first [`INBOUND_HEAD`].
    all_inbound: bool,
    /// The stored text.
    text: bool,
    /// The Card's filing and secondary Coordinates.
    places: bool,
}

/// How many entries of each inbound list a Card answer carries by default (#255).
const INBOUND_HEAD: usize = 50;

/// The GUI server a service daemon runs for its whole life.
pub(crate) struct Running {
    pool: Pool,
    root: PathBuf,
    stopping: Arc<AtomicBool>,
    warmup_interrupt: Arc<Mutex<Option<InterruptHandle>>>,
    warmup: Option<JoinHandle<()>>,
}

/// How many requests the GUI reads at once (#244): a Card read never waits behind a large tree,
/// the graph, or a slow client. Writes go one at a time on their own lane ([`Writes`]).
const REQUEST_THREADS: usize = 4;
const HEAVY_THREADS: usize = 2;
const HEAVY_QUEUE: usize = 16;

struct PendingRead {
    request: Request,
    method: Method,
    path: String,
    query: BTreeMap<String, String>,
    body: Value,
    coalescing_key: Option<HeavyReadKey>,
}

enum HeavyJob {
    Request(PendingRead),
    RefreshBroken,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct HeavyReadKey {
    url: String,
    stamp: HeavyReadStamp,
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum HeavyReadStamp {
    // Keep the live envelope fresh even when an unrelated write leaves the projection reusable.
    Tree { key: TreeCacheKey, revision: u64 },
    Sky { key: ContentGeneration, revision: u64 },
}

type ReadFollowers = Mutex<HashMap<HeavyReadKey, Vec<Request>>>;

#[derive(Clone)]
struct HeavyReads {
    sender: SyncSender<HeavyJob>,
    followers: Arc<ReadFollowers>,
}

impl HeavyReads {
    fn dispatch(&self, read: PendingRead) {
        match self.send(read) {
            Ok(()) => {}
            Err(TrySendError::Full(read)) => {
                respond_json(read.request, 429, &json!({ "error": "GUI Heavy queue is full" }));
            }
            Err(TrySendError::Disconnected(read)) => {
                respond_result(read.request, Err(ApiError::unavailable("GUI Heavy lane is unavailable")));
            }
        }
    }

    fn send(&self, read: PendingRead) -> std::result::Result<(), TrySendError<PendingRead>> {
        let Some(key) = read.coalescing_key.as_ref() else {
            return self.send_request(read);
        };
        let mut followers = self.followers.lock().unwrap_or_else(|poison| poison.into_inner());
        if followers.contains_key(key) {
            if followers.values().map(Vec::len).sum::<usize>() >= HEAVY_QUEUE {
                return Err(TrySendError::Full(read));
            }
            followers.get_mut(key).expect("pending Heavy read").push(read.request);
            return Ok(());
        }
        let key = key.clone();
        followers.insert(key.clone(), Vec::new());
        if let Err(error) = self.send_request(read) {
            followers.remove(&key);
            return Err(error);
        }
        Ok(())
    }

    fn send_request(&self, read: PendingRead) -> std::result::Result<(), TrySendError<PendingRead>> {
        match self.sender.try_send(HeavyJob::Request(read)) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(HeavyJob::Request(read))) => Err(TrySendError::Full(read)),
            Err(TrySendError::Disconnected(HeavyJob::Request(read))) => Err(TrySendError::Disconnected(read)),
            Err(_) => unreachable!("only a request was sent"),
        }
    }
}

thread_local! {
    // Only HTTP request workers dispatch to this lane. Direct route callers run inline.
    static HEAVY_READS: RefCell<Option<HeavyReads>> = const { RefCell::new(None) };
}

fn open_gui_reader(root: &Path) -> Result<Connection> {
    let conn = crate::open_existing_db(root)?;
    conn.busy_timeout(Duration::from_secs(2))?;
    conn.pragma_update(None, "query_only", "ON")?;
    Ok(conn)
}

enum PendingWrite {
    /// One POST whose body has arrived, waiting for the writer lane.
    Post {
        request: Request,
        path: String,
        query: BTreeMap<String, String>,
        body: Value,
    },
    Upload {
        request: Request,
        bytes: Vec<u8>,
        reservation: UploadReservation,
    },
    RecordLockFaults,
}

const MAX_QUEUED_UPLOAD_BYTES: usize = 4 * crate::artifact::MAX_UPLOAD_BYTES;

/// Keep queued upload bytes reserved until the writer handles or drops the job.
struct UploadReservation {
    queued: Arc<AtomicUsize>,
    bytes: usize,
}

impl UploadReservation {
    fn reserve(queued: &Arc<AtomicUsize>, bytes: usize) -> Option<Self> {
        queued
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(bytes).filter(|&total| total <= MAX_QUEUED_UPLOAD_BYTES)
            })
            .ok()?;
        Some(Self { queued: Arc::clone(queued), bytes })
    }
}

impl Drop for UploadReservation {
    fn drop(&mut self) {
        self.queued.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

/// The writer lane (#252): GUI writes run one at a time and in arrival order. Request threads
/// read the bodies before handing them over, so a writer waiting for the archive's edit lock
/// does not occupy a request thread.
type Writes = std::sync::mpsc::Sender<PendingWrite>;

fn writes_on_post(path: &str, body: &Value) -> bool {
    match path {
        "/api/connection" => body["tool"].as_str().is_some_and(crate::connection::is_write_tool),
        // Batch and structural previews can acquire the edit lock or simulate writes.
        "/api/create" | "/api/literature" | "/api/literature/type" | "/api/edit"
        | "/api/metadata" | "/api/delete" | "/api/move" | "/api/batch"
        | "/api/insert" | "/api/reply" | "/api/lock" | "/api/unlock" | "/api/lock/note"
        | "/api/scholar/artifact" | "/api/spreads" | "/api/styles/create"
        | "/api/styles/update" | "/api/styles/delete" | "/api/card/styles/add" | "/api/card/image"
        | "/api/card/styles/remove" | "/api/card/surface" | "/api/tree/style" => true,
        _ => false,
    }
}

/// The request threads and the writer thread of one GUI server.
struct Pool {
    server: Arc<Server>,
    workers: Vec<JoinHandle<()>>,
    heavy: Vec<JoinHandle<()>>,
    writer: JoinHandle<()>,
    stopping: Arc<std::sync::atomic::AtomicBool>,
}

/// Run interactive requests, Heavy reads, and ordered writes on separate threads.
fn serve(server: &Arc<Server>, app: Arc<App>) -> Result<Pool> {
    let stopping = Arc::clone(&app.snapshots.stopping);
    let (writes, pending) = std::sync::mpsc::channel::<PendingWrite>();
    let writer = {
        let app = Arc::clone(&app);
        thread::Builder::new()
            .name("zt-gui-writes".to_string())
            .spawn(move || {
                // Ends when every request thread has ended and dropped its sender.
                for write in pending {
                    let _ = panic::catch_unwind(AssertUnwindSafe(|| app.answer_pending(write)));
                }
            })
            .context("failed to start the GUI writer thread")?
    };
    let mut pool = Pool {
        server: Arc::clone(server),
        workers: Vec::with_capacity(REQUEST_THREADS),
        heavy: Vec::with_capacity(HEAVY_THREADS),
        writer,
        stopping,
    };
    let (sender, reads) = mpsc::sync_channel(HEAVY_QUEUE);
    let heavy = HeavyReads { sender, followers: Arc::default() };
    let reads = Arc::new(Mutex::new(reads));
    for _ in 0..HEAVY_THREADS {
        let app = Arc::clone(&app);
        let stopping = Arc::clone(&pool.stopping);
        let reads = Arc::clone(&reads);
        let followers = Arc::clone(&heavy.followers);
        let worker = thread::Builder::new()
            .name("zt-gui-heavy".to_string())
            .spawn(move || {
                loop {
                    let read = reads.lock().unwrap_or_else(|poison| poison.into_inner()).recv();
                    let Ok(read) = read else { break };
                    let _ = panic::catch_unwind(AssertUnwindSafe(|| match read {
                        HeavyJob::Request(read) => app.answer_read(read, &followers, &stopping),
                        HeavyJob::RefreshBroken => {
                            let _pending = ClearPending(&app.snapshots.gui_reads.broken.pending);
                            if !stopping.load(Ordering::Relaxed) {
                                let _ = app.broken();
                            }
                        }
                    }));
                }
            })
            .context("failed to start a GUI Heavy thread");
        match worker {
            Ok(worker) => pool.heavy.push(worker),
            Err(error) => {
                drop(heavy);
                drop(writes);
                pool.stop();
                return Err(error);
            }
        }
    }
    drop(reads);
    for _ in 0..REQUEST_THREADS {
        let server = Arc::clone(&pool.server);
        let app = Arc::clone(&app);
        let stopping = Arc::clone(&pool.stopping);
        let worker_writes = writes.clone();
        let worker_heavy = heavy.clone();
        let worker = thread::Builder::new()
            .name("zt-gui".to_string())
            .spawn(move || {
                HEAVY_READS.with(|lane| {
                    lane.replace(Some(worker_heavy));
                });
                while !stopping.load(Ordering::Relaxed) {
                    match server.recv() {
                        // A fault in one request must not take the GUI down with it.
                        Ok(request) => {
                            let _ = panic::catch_unwind(AssertUnwindSafe(|| {
                                app.handle(request, &worker_writes)
                            }));
                        }
                        // An unblock ends the thread when the pool stops; a failed accept does not.
                        Err(_) if stopping.load(std::sync::atomic::Ordering::SeqCst) => break,
                        Err(_) => {}
                    }
                }
            })
            .context("failed to start a GUI thread");
        match worker {
            Ok(worker) => pool.workers.push(worker),
            Err(error) => {
                drop(heavy);
                drop(writes);
                pool.stop();
                return Err(error);
            }
        }
    }
    Ok(pool)
}

impl Pool {
    /// Stop taking requests, let the ones in hand finish, and join every thread.
    fn stop(self) {
        self.stopping
            .store(true, std::sync::atomic::Ordering::SeqCst);
        // Each unblock frees one waiting thread.
        for _ in &self.workers {
            self.server.unblock();
        }
        for worker in self.workers {
            let _ = worker.join();
        }
        // Last senders leave with the request threads. Heavy workers discard queued work.
        for worker in self.heavy {
            let _ = worker.join();
        }
        let _ = self.writer.join();
    }
}

/// Start the GUI server inside the service daemon and record its URL in the archive.
pub(crate) fn start(root: &Path) -> Result<Running> {
    let server = Arc::new(bind(configured_port()?)?);
    let port = server
        .server_addr()
        .to_ip()
        .context("GUI server is not bound to an IP address")?
        .port();
    let url = format!("http://127.0.0.1:{port}/");
    let app = App {
        root: root.to_path_buf(),
        token: random_token()?,
        port,
        charts: Charts::default(),
        snapshots: Snapshots::new(root),
        projections: Projections::installed(),
        conn_list_cache: Mutex::default(),
        tree_cache: TreeCache::default(),
        sky_cache: SkyCache::default(),
    };
    fs::write(record_path(root), format!("{url}\n"))
        .with_context(|| format!("failed to write {}", record_path(root).display()))?;
    let app = Arc::new(app);
    let pool = serve(&server, Arc::clone(&app))?;
    let stopping = Arc::new(AtomicBool::new(false));
    let warmup_interrupt = Arc::new(Mutex::new(None));
    let warmup = spawn_warmup(app, Arc::clone(&stopping), Arc::clone(&warmup_interrupt));
    crate::log_event(root, &format!("gui started on {url}")).ok();
    Ok(Running {
        pool,
        root: root.to_path_buf(),
        stopping,
        warmup_interrupt,
        warmup,
    })
}

fn spawn_warmup(
    app: Arc<App>,
    stopping: Arc<AtomicBool>,
    warmup_interrupt: Arc<Mutex<Option<InterruptHandle>>>,
) -> Option<JoinHandle<()>> {
    thread::Builder::new().name("zt-gui-warmup".into()).spawn(move || {
        let _ = panic::catch_unwind(AssertUnwindSafe(|| app.warm_catalog(&stopping, &warmup_interrupt)));
    }).ok()
}

impl Running {
    /// Stop taking requests, let the ones in hand finish, and forget the URL.
    pub(crate) fn stop(self) {
        self.stopping.store(true, Ordering::Relaxed);
        if let Some(handle) = self.warmup_interrupt.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            handle.interrupt();
        }
        clear_record(&self.root);
        self.pool.stop();
        if let Some(handle) = self.warmup {
            let _ = handle.join();
        }
        crate::log_event(&self.root, "gui stopped").ok();
    }
}

fn configured_port() -> Result<Option<u16>> {
    match std::env::var(PORT_ENV) {
        Ok(value) if !value.trim().is_empty() => value
            .trim()
            .parse()
            .map(Some)
            .with_context(|| format!("invalid {PORT_ENV} `{value}`")),
        _ => Ok(None),
    }
}

fn bind(port: Option<u16>) -> Result<Server> {
    let attempt = |port: u16| Server::http(("127.0.0.1", port));
    match port {
        Some(port) => attempt(port)
            .map_err(|error| anyhow::anyhow!("cannot listen on 127.0.0.1:{port}: {error}")),
        None => {
            // A service that just stopped may hold the default port a moment longer; wait for
            // it, so a restarted GUI keeps its address.
            for _ in 0..10 {
                if let Ok(server) = attempt(DEFAULT_PORT) {
                    return Ok(server);
                }
                thread::sleep(Duration::from_millis(100));
            }
            attempt(0).map_err(|error| anyhow::anyhow!("cannot start the GUI server: {error}"))
        }
    }
}

fn random_token() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).context("failed to read OS randomness")?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Prefer a chromeless app window; fall back to the default browser.
fn open_window(url: &str) {
    use std::process::{Command, Stdio};
    let quiet = |command: &mut Command| {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    };
    #[cfg(windows)]
    {
        let candidates = [
            (
                "ProgramFiles(x86)",
                r"Microsoft\Edge\Application\msedge.exe",
            ),
            ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
            ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            ("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
        ];
        for (base, relative) in candidates {
            if let Some(base) = std::env::var_os(base) {
                let exe = PathBuf::from(base).join(relative);
                if exe.exists() && quiet(Command::new(exe).arg(format!("--app={url}"))) {
                    return;
                }
            }
        }
        quiet(Command::new("cmd").args(["/C", "start", "", url]));
    }
    #[cfg(target_os = "macos")]
    {
        quiet(Command::new("open").arg(url));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        quiet(Command::new("xdg-open").arg(url));
    }
}

struct App {
    root: PathBuf,
    token: String,
    port: u16,
    charts: Charts,
    snapshots: Snapshots,
    /// The optional Bridge report projection behind `/api/distant` (§10.3, S20).
    projections: Projections,
    conn_list_cache: Mutex<ConnListCache>,
    tree_cache: TreeCache,
    sky_cache: SkyCache,
}

#[derive(Default)]
struct GuiReads {
    generation: Mutex<ReadGeneration>,
    catalog: Mutex<CatalogCache>,
    search: Mutex<ops::SearchCache>,
    broken: BrokenCache,
    lock_faults_pending: AtomicBool,
}

#[derive(Default)]
struct ReadGeneration {
    probe: Option<Connection>,
    last: Option<(ArchiveStamp, i64)>,
    reset_gen: u64,
}

struct ReadStamp {
    archive: ArchiveStamp,
    reset_gen: u64,
    cacheable: bool,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct ContentGeneration {
    archive_id: String,
    reset_gen: u64,
    content_revision: u64,
}

impl ReadStamp {
    fn content_generation(&self) -> ContentGeneration {
        ContentGeneration {
            archive_id: self.archive.archive_id.clone(),
            reset_gen: self.reset_gen,
            content_revision: self.archive.content_revision_saturating(),
        }
    }
}

impl GuiReads {
    fn generation(&self) -> std::sync::MutexGuard<'_, ReadGeneration> {
        self.generation.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    /// Serialize the short stamp observations, then let each pinned transaction proceed alone.
    fn observe(&self, root: &Path, tx: &Connection) -> Result<ReadStamp> {
        let mut state = self.generation();
        let before = state.version(root)?;
        let archive = crate::link_index::read_stamp(tx)?;
        let after = state.probe.as_ref().and_then(|probe| data_version(probe).ok());
        let mut cacheable = after == Some(before);
        if after.is_none() {
            state.invalidate_probe();
        }
        if let Some((old, version)) = &state.last {
            if old.archive_id != archive.archive_id {
                // The path can now name another file while the old probe still has it open.
                state.invalidate_probe();
                // This snapshot preceded the new probe's first observation.
                cacheable = false;
            } else if cacheable {
                let content_delta = archive.content_revision_saturating()
                    .checked_sub(old.content_revision_saturating());
                let tree_delta = archive.tree_revision_writes.checked_sub(old.tree_revision_writes);
                if content_delta.is_none() || content_delta != tree_delta
                    || archive.revision < old.revision
                    || archive.connection_list_writes < old.connection_list_writes
                    || (before != *version && archive == *old)
                {
                    state.reset_gen += 1;
                }
            }
        }
        if cacheable {
            state.last = Some((archive.clone(), before));
        }
        Ok(ReadStamp { archive, reset_gen: state.reset_gen, cacheable })
    }
}

impl ReadGeneration {
    fn version(&mut self, root: &Path) -> Result<i64> {
        if let Some(probe) = &self.probe {
            if let Ok(version) = data_version(probe) {
                return Ok(version);
            }
            self.invalidate_probe();
        }
        let probe = open_gui_reader(root)?;
        let version = data_version(&probe)?;
        self.probe = Some(probe);
        Ok(version)
    }

    fn invalidate_probe(&mut self) {
        self.probe = None;
        self.last = None;
        self.reset_gen += 1;
    }

    fn can_publish(&self, read: &ReadStamp) -> bool {
        read.cacheable && self.reset_gen == read.reset_gen
            && self.last.as_ref().is_some_and(|(latest, _)| latest.archive_id == read.archive.archive_id)
    }
}

#[derive(Default)]
struct CatalogCache {
    generation: Option<ContentGeneration>,
    trees: CatalogTrees,
    locks: Option<Arc<crate::tree_lock::ActiveLockSummary>>,
    styles: Option<Arc<CatalogStyles>>,
}

type CatalogTrees = BTreeMap<String, (u64, Arc<Value>)>;

struct CatalogStyles {
    revision: u64,
    dictionary: Value,
    bindings: BTreeMap<String, String>,
}

struct CatalogRead {
    stamp: ReadStamp,
    trees: CatalogTrees,
    locks: Arc<crate::tree_lock::ActiveLockSummary>,
    styles: Arc<CatalogStyles>,
}

#[derive(Default)]
struct BrokenCache {
    current: Mutex<Option<(ContentGeneration, Arc<Value>)>>,
    pending: AtomicBool,
}

struct ClearPending<'a>(&'a AtomicBool);

impl Drop for ClearPending<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn lock_has_unrecorded_faults(lock: &Value) -> bool {
    lock["unlocked_at"].is_null() && lock["faults"].as_array().is_some_and(|faults| {
        faults.iter().any(|fault| {
            !lock["latched_faults"].as_array().into_iter().flatten().any(|recorded| {
                recorded["id"] == fault["id"]
                    || (fault["lock_id"].is_null()
                        && recorded["kind"] == fault["kind"] && recorded["card"] == fault["card"])
            })
        })
    })
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct TreeCacheKey {
    archive_id: String,
    // The scoped tree revision. Retain the field names used by the TreeCache unit fixtures.
    content_revision: u64,
    reset_gen: u64,
    tree_key: String,
    stations: bool,
}

enum TreeQueryRead {
    Ready(String),
    Miss(Option<HeavyReadStamp>),
}

#[derive(Default)]
pub(crate) struct TreeCache {
    state: Mutex<TreeCacheState>,
    built: Condvar,
    #[cfg(test)]
    build_gate: Mutex<()>,
}

#[derive(Default)]
struct TreeCacheState {
    generation: Option<(u64, String)>,
    entries: VecDeque<(TreeCacheKey, Arc<String>)>,
    bytes: usize,
    in_flight: HashMap<TreeCacheKey, bool>,
    #[cfg(test)]
    hits: usize,
    #[cfg(test)]
    waiters: usize,
}

impl TreeCacheKey {
    fn same_tree(&self, other: &Self) -> bool {
        self.reset_gen == other.reset_gen && self.archive_id == other.archive_id
            && self.tree_key == other.tree_key
    }
}

impl TreeCache {
    fn lock(&self) -> std::sync::MutexGuard<'_, TreeCacheState> {
        self.state.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    fn get_or_build(&self, key: TreeCacheKey) -> std::result::Result<Arc<String>, TreeCacheBuild<'_>> {
        let mut state = self.lock();
        if state.generation.as_ref().is_none_or(|(reset, _)| {
            key.reset_gen > *reset
        }) {
            state.entries.clear();
            state.bytes = 0;
            state.generation = Some((key.reset_gen, key.archive_id.clone()));
        }
        loop {
            if let Some(tail) = state.hit(&key) {
                return Ok(tail);
            }
            if !state.in_flight.contains_key(&key) {
                let mut superseded = false;
                for (other, older) in &mut state.in_flight {
                    if key.same_tree(other) {
                        *older |= other.content_revision < key.content_revision;
                        superseded |= other.content_revision > key.content_revision;
                    }
                }
                state.in_flight.insert(key.clone(), superseded);
                return Err(TreeCacheBuild { cache: self, key });
            }
            #[cfg(test)]
            {
                state.waiters += 1;
            }
            state = self.built.wait(state).unwrap_or_else(|poison| poison.into_inner());
            #[cfg(test)]
            {
                state.waiters -= 1;
            }
        }
    }
}

impl TreeCacheState {
    fn hit(&mut self, key: &TreeCacheKey) -> Option<Arc<String>> {
        let index = self.entries.iter().position(|(entry, _)| entry == key)?;
        let entry = self.entries.remove(index).expect("cached tree index");
        let tail = Arc::clone(&entry.1);
        self.entries.push_back(entry);
        #[cfg(test)]
        { self.hits += 1; }
        Some(tail)
    }
}

struct TreeCacheBuild<'a> {
    cache: &'a TreeCache,
    key: TreeCacheKey,
}

impl TreeCacheBuild<'_> {
    #[cfg(test)]
    fn finish(self, tail: String) -> Arc<String> {
        self.publish(Arc::new(tail), true)
    }

    fn publish(self, tail: Arc<String>, current: bool) -> Arc<String> {
        const CAPACITY: usize = 6;
        const MAX_BYTES: usize = 64 * 1024 * 1024;
        if !current || tail.capacity() > MAX_BYTES {
            return tail;
        }
        let mut state = self.cache.lock();
        if state.generation.as_ref().is_some_and(|(reset, archive)| {
            self.key.reset_gen == *reset && self.key.archive_id == *archive
        }) && state.in_flight.get(&self.key) == Some(&false)
            && !state.entries.iter().map(|(key, _)| key)
            .any(|key| key.same_tree(&self.key) && key.content_revision > self.key.content_revision)
        {
            state.entries.retain(|(key, _)| {
                !(key.same_tree(&self.key) && key.content_revision < self.key.content_revision)
            });
            state.bytes = state.entries.iter().map(|(_, payload)| payload.capacity()).sum();
            while state.entries.len() == CAPACITY || state.bytes + tail.capacity() > MAX_BYTES {
                let (_, old) = state.entries.pop_front().expect("tree cache to evict");
                state.bytes -= old.capacity();
            }
            state.bytes += tail.capacity();
            state.entries.push_back((self.key.clone(), Arc::clone(&tail)));
        }
        tail
    }
}

impl Drop for TreeCacheBuild<'_> {
    fn drop(&mut self) {
        self.cache.lock().in_flight.remove(&self.key);
        self.cache.built.notify_all();
    }
}

#[derive(Default)]
pub(crate) struct SkyCache {
    state: Mutex<SkyCacheState>,
    built: Condvar,
}

#[derive(Default)]
struct SkyCacheState {
    entry: Option<(ContentGeneration, Arc<String>)>,
    building: bool,
    #[cfg(test)]
    hits: usize,
}

impl SkyCache {
    fn lock(&self) -> std::sync::MutexGuard<'_, SkyCacheState> {
        self.state.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    fn get_or_build(
        &self,
        reads: &GuiReads,
        read: &ReadStamp,
        build: impl FnOnce() -> Result<String>,
    ) -> Result<Arc<String>> {
        if !read.cacheable {
            return build().map(Arc::new);
        }
        let key = read.content_generation();
        let mut state = self.lock();
        loop {
            if let Some((cached_key, tail)) = &state.entry
                && *cached_key == key
            {
                let tail = Arc::clone(tail);
                #[cfg(test)]
                {
                    state.hits += 1;
                }
                return Ok(tail);
            }
            if !state.building {
                state.building = true;
                break;
            }
            state = self.built.wait(state).unwrap_or_else(|poison| poison.into_inner());
        }
        drop(state);
        let _building = SkyCacheBuild(self);
        let tail = Arc::new(build()?);
        let generation = reads.generation();
        if generation.can_publish(read)
            && generation.last.as_ref().is_some_and(|(latest, _)| {
                latest.content_revision_saturating() == key.content_revision
            })
        {
            self.lock().entry = Some((key, Arc::clone(&tail)));
        }
        Ok(tail)
    }
}

struct SkyCacheBuild<'a>(&'a SkyCache);

impl Drop for SkyCacheBuild<'_> {
    fn drop(&mut self) {
        self.0.lock().building = false;
        self.0.built.notify_all();
    }
}

struct SkyCard {
    row_id: i64,
    address: String,
    title: String,
    tree_id: String,
    card_id: String,
    parent_coord_id: Option<String>,
    edge: String,
}

#[derive(Default)]
struct SkyEdges {
    inbound: usize,
    /// First use of each target, with a flag for targets that also have an ordinary Link.
    targets: Vec<(u32, bool)>,
    terms: Vec<u32>,
}

#[derive(Default)]
struct ConnListCache {
    stamp: Option<(u64, u64)>,
    archive_id: String,
    entries: BTreeMap<ConnListKey, Value>,
    #[cfg(test)]
    hits: usize,
    #[cfg(test)]
    after_query: Option<Box<dyn FnOnce() + Send>>,
}

impl ConnListCache {
    fn matches(&self, read: &ReadStamp) -> bool {
        self.archive_id == read.archive.archive_id
            && self.stamp == Some((read.archive.connection_list_writes, read.reset_gen))
    }

    fn observe(&mut self, read: &ReadStamp) {
        let key = (read.archive.connection_list_writes, read.reset_gen);
        if !self.matches(read) && self.stamp.is_none_or(|(writes, reset)| {
            (read.reset_gen, read.archive.connection_list_writes) >= (reset, writes)
        }) {
            self.entries.clear();
            self.archive_id.clone_from(&read.archive.archive_id);
            self.stamp = Some(key);
        }
    }

    fn hit(&mut self, read: &ReadStamp, key: &ConnListKey) -> Option<Value> {
        if !read.cacheable || !self.matches(read) {
            return None;
        }
        let stamp = &read.archive;
        let mut hit = self.entries.get(key)?.clone();
        hit["archive_id"] = json!(stamp.archive_id);
        hit["reset_gen"] = json!(read.reset_gen);
        hit["archive_revision"] = json!(stamp.revision);
        hit["content_revision"] = json!(stamp.content_revision_saturating());
        hit["tree_revision_writes"] = json!(stamp.tree_revision_writes);
        hit["connection_list_writes"] = json!(stamp.connection_list_writes);
        #[cfg(test)]
        { self.hits += 1; }
        Some(hit)
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ConnListKey {
    workspace: String,
    purpose: String,
    query: String,
    attached_to: String,
    sort: String,
}

impl ConnListKey {
    fn from_args(args: &Value) -> Option<Self> {
        if args.as_object()?.keys().any(|key| !matches!(
            key.as_str(), "workspace" | "purpose" | "query" | "attached_to" | "sort"
        )) {
            return None;
        }
        let opt = |name| crate::connection::opt_str(args, name).ok();
        let workspace = match opt("workspace")? {
            None | Some("all") => "all",
            Some(workspace) => Workspace::parse(workspace).ok()?.id(),
        };
        let sort = match opt("sort")? {
            None | Some("number") => "number",
            Some("recent") => "recent",
            Some(_) => return None,
        };
        let attached_to = crate::connection::opt_str(args, "attached_to").ok()?.unwrap_or_default();
        Some(Self {
            workspace: workspace.to_owned(),
            purpose: opt("purpose")?.unwrap_or_default().to_owned(),
            query: opt("query")?.unwrap_or_default().to_lowercase(),
            attached_to: attached_to.to_owned(),
            sort: sort.to_owned(),
        })
    }
}

struct MapCoordinates {
    tree: Option<crate::coord::TreeRecord>,
    attached_to: Option<String>,
    homes: TreeHomes,
    can_edit_coordinate: bool,
    coordinates: Value,
    coordinate_cards: Value,
    connections: Value,
    elsewhere: Value,
    crossings: Value,
}

type TreeHomes = serde_json::Map<String, Value>;

struct GuiCoordinateRows {
    coordinates: Vec<Value>,
    coordinate_cards: serde_json::Map<String, Value>,
    homes: TreeHomes,
}

fn record_tree_home(
    homes: &mut TreeHomes,
    snapshot: &Snapshot,
    id: &str,
    key: &str,
    role: crate::coord::TreeRole,
    workspace: Workspace,
) {
    if homes.contains_key(id) {
        return;
    }
    homes.insert(id.to_string(), json!({
        "key": key, "role": role.id(), "hue": snapshot.tree_hue(id, role),
        "can_style_tree": ACCESS.can_write(workspace),
    }));
}

/// The optional Bridge-report projection behind `/api/distant` (§10.3, D257-D261; S20).
///
/// The reader selects one existing immutable report once; this keeps that choice's projection in
/// memory, keyed by the report file's content hash, the archive revision, and the Card, and reads
/// it through the installed `zt-digest` helper with a fixed argument vector. It never scans a
/// folder, never assembles a shell command from the path, and never starts a helper per repaint:
/// the first read of a key starts one run in the background, so a slow or stuck helper never
/// holds the reader, and the next read of that key uses the answer. A run past its lifetime is
/// cancelled. A missing helper, missing report, invalid report, stale endpoint, or timeout leaves
/// the reader with its ordinary term and model evidence and a small report status.
struct Projections {
    /// The installed helper, or the bare name to find on `PATH`.
    helper: PathBuf,
    /// How long one run may live before it is cancelled.
    lifetime: Duration,
    /// The run behind the seam; the unit tests answer without starting a process.
    run: Arc<dyn Fn(&Path, &[String], Duration) -> HelperRun + Send + Sync>,
    /// The answers and the runs in flight, oldest first; bounded.
    cache: Arc<Mutex<VecDeque<(String, CachedProjection)>>>,
}

/// One report projection, or the run still making it.
enum CachedProjection {
    Pending { started: Instant },
    Ready(Projection),
}

/// One answer of a selected report's projection: only current candidates for one Card.
#[derive(Clone, Debug, Default)]
struct Projection {
    status: String,
    hash: String,
    report_id: String,
    candidates: Vec<crate::entry::ReportTarget>,
    counts: Value,
    errors: Vec<String>,
    /// Whether this answer came from the in-memory cache rather than a helper run in flight.
    cached: bool,
}

impl Projection {
    fn pending(hash: &str) -> Self {
        Self {
            status: "pending".to_string(),
            hash: hash.to_string(),
            ..Self::default()
        }
    }

    fn failed(status: &str, hash: &str, error: impl Into<String>) -> Self {
        Self {
            status: status.to_string(),
            hash: hash.to_string(),
            errors: vec![error.into()],
            ..Self::default()
        }
    }

    /// What the reader's small status line shows and what a client may report: the selected path,
    /// the report's content hash, the status, the exact report id when the helper answered, the
    /// candidate count, and the helper's own errors.
    fn json(&self, selected: &str) -> Value {
        json!({
            "selected": selected,
            "hash": self.hash,
            "status": self.status,
            "report_id": self.report_id,
            "candidates": self.candidates.len(),
            "counts": self.counts,
            "errors": self.errors,
            "cached": self.cached,
        })
    }
}

/// One run of the installed helper, as the seam returns it.
enum HelperRun {
    Output(String),
    Missing,
    Failed(String),
    Timeout,
}

impl Projections {
    /// The installed helper: `ZT_DIGEST_HELPER` names one exactly, else `zt-digest` on `PATH`.
    fn installed() -> Self {
        let helper = std::env::var_os(BRIDGE_HELPER_ENV)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("zt-digest"));
        Self::new(helper, BRIDGE_HELPER_LIFETIME, Arc::new(run_helper))
    }

    fn new(helper: PathBuf, lifetime: Duration, run: Arc<dyn Fn(&Path, &[String], Duration) -> HelperRun + Send + Sync>) -> Self {
        Self {
            helper,
            lifetime,
            run,
            cache: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    /// The projection of one selected report for one Card. The report's content hash and the
    /// archive revision make the key, so a changed report or archive is read again; a key already
    /// answered is reused, and a key with a run in flight reports `pending` instead of starting a
    /// second run.
    fn read(&self, selected: &str, at: &str, revision: &str) -> Projection {
        let selected = selected.trim();
        let Some((path, hash)) = report_file(selected) else {
            return Projection::failed(
                "missing_report",
                "",
                "the selected Bridge report is not a readable file, so nothing was read",
            );
        };
        let key = format!("{hash}\u{0}{revision}\u{0}{at}");
        let cached = {
            let cache = self.cache.lock().unwrap_or_else(|poison| poison.into_inner());
            cache
                .iter()
                .rev()
                .find(|(seen, _)| seen == &key)
                .map(|(_, cached)| match cached {
                    CachedProjection::Ready(projection) => Ok(projection.clone()),
                    CachedProjection::Pending { started } => Err(started.elapsed()),
                })
        };
        match cached {
            Some(Ok(projection)) => return Projection { cached: true, ..projection },
            Some(Err(elapsed)) => {
                let mut pending = Projection::pending(&hash);
                pending.counts = json!({ "elapsed_ms": elapsed.as_millis() as u64 });
                return pending;
            }
            None => {}
        }
        let args = projection_args(&path, at);
        let helper = self.helper.clone();
        let lifetime = self.lifetime;
        let run = Arc::clone(&self.run);
        let cache = Arc::clone(&self.cache);
        let (worker_key, worker_hash) = (key.clone(), hash.clone());
        {
            let mut cache = self.cache.lock().unwrap_or_else(|poison| poison.into_inner());
            cache.push_back((key, CachedProjection::Pending { started: Instant::now() }));
            while cache.len() > BRIDGE_PROJECTION_CACHE {
                cache.pop_front();
            }
        }
        thread::spawn(move || {
            let outcome = panic::catch_unwind(AssertUnwindSafe(|| run(&helper, &args, lifetime)))
                .unwrap_or_else(|_| HelperRun::Failed("the Bridge report helper runner stopped unexpectedly".to_string()));
            let projection = projection_from_run(outcome, &worker_hash);
            let mut cache = cache.lock().unwrap_or_else(|poison| poison.into_inner());
            if let Some((_, slot)) = cache.iter_mut().find(|(seen, _)| seen == &worker_key) {
                *slot = CachedProjection::Ready(projection);
            }
        });
        let mut pending = Projection::pending(&hash);
        pending.counts = json!({ "elapsed_ms": 0 });
        pending
    }
}

/// The fixed argument vector of one projection: the `bridge` tool, its `project` step, and the
/// selected path as one argument. No shell sees the path, so a space, `&`, `;`, or quote in a
/// file name is never interpreted (§10.3, D258; S20-AC03).
fn projection_args(report: &Path, at: &str) -> Vec<String> {
    vec![
        "bridge".to_string(),
        "-Step".to_string(),
        "project".to_string(),
        "-Report".to_string(),
        report.display().to_string(),
        "-At".to_string(),
        at.to_string(),
    ]
}

/// The selected report's path and content hash, or `None` when the reader named no readable
/// file. The exact path is used; no folder is listed and no guessed latest report is chosen.
fn report_file(selected: &str) -> Option<(PathBuf, String)> {
    use sha2::{Digest, Sha256};
    if selected.is_empty() || selected.chars().count() > BRIDGE_REPORT_MAX_PATH {
        return None;
    }
    let path = PathBuf::from(selected);
    if !path.is_absolute() {
        return None;
    }
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > BRIDGE_REPORT_MAX_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    let digest = Sha256::digest(&bytes);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Some((path, format!("sha256:{hex}")))
}

/// One helper answer as a projection status (S20-AC06, D309): only the helper's own successful
/// projection is used; every other answer is a small status the reader can show while keeping the
/// ordinary term and model evidence.
fn projection_from_run(run: HelperRun, hash: &str) -> Projection {
    let text = match run {
        HelperRun::Missing => {
            return Projection::failed("missing_helper", hash, "the Bridge report helper (zt-digest) is not installed")
        }
        HelperRun::Timeout => {
            return Projection::failed("timeout", hash, "the Bridge report helper did not answer within ten seconds and was cancelled")
        }
        HelperRun::Failed(message) => return Projection::failed("failed", hash, message),
        HelperRun::Output(text) => text,
    };
    let Some(line) = text.lines().rev().map(str::trim).find(|line| line.starts_with('{')) else {
        return Projection::failed("invalid_report", hash, "the Bridge report helper printed no projection");
    };
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return Projection::failed("invalid_report", hash, format!("the Bridge report helper printed an unreadable projection: {error}"))
        }
    };
    if value["ok"] != json!(true) {
        let errors: Vec<String> = value["errors"]
            .as_array()
            .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_else(|| vec!["the Bridge report helper refused the selected report".to_string()]);
        let status = match value["status"].as_str() {
            Some("invalid_report") => "invalid_report",
            _ => "failed",
        };
        return Projection {
            status: status.to_string(),
            hash: hash.to_string(),
            errors,
            ..Projection::default()
        };
    }
    let status = match value["status"].as_str() {
        Some(status @ ("done" | "stale" | "not_in_report")) => status.to_string(),
        _ => return Projection::failed("invalid_report", hash, "the Bridge report helper returned an unknown projection status"),
    };
    let mut candidates = Vec::new();
    for item in value["candidates"].as_array().into_iter().flatten().take(BRIDGE_CANDIDATES_MAX) {
        let (Some(report), Some(proposal), Some(target)) = (item["report"].as_str(), item["proposal"].as_str(), item["target"].as_str()) else {
            return Projection::failed("invalid_report", hash, "the Bridge report helper returned a malformed candidate");
        };
        candidates.push(crate::entry::ReportTarget {
            report: report.to_string(),
            proposal: proposal.to_string(),
            target: target.to_string(),
            relation: item["relation"].as_str().filter(|relation| !relation.is_empty()).map(str::to_string),
        });
    }
    Projection {
        status,
        hash: hash.to_string(),
        report_id: value["report_id"].as_str().unwrap_or_default().to_string(),
        candidates,
        counts: value["counts"].clone(),
        errors: Vec::new(),
        cached: false,
    }
}

/// Run the installed helper with a fixed argument vector, bounded by `lifetime`. Its output goes
/// to temporary files, so a helper that writes too much cannot block on a full pipe; on the
/// deadline the child is killed and reaped.
fn run_helper(program: &Path, args: &[String], lifetime: Duration) -> HelperRun {
    let folder = match tempfile::Builder::new().prefix("zt-bridge-").tempdir() {
        Ok(folder) => folder,
        Err(error) => return HelperRun::Failed(format!("a temporary folder is unavailable: {error}")),
    };
    let out = folder.path().join("stdout");
    let err = folder.path().join("stderr");
    let (Ok(stdout), Ok(stderr)) = (fs::File::create(&out), fs::File::create(&err)) else {
        return HelperRun::Failed("a temporary file is unavailable".to_string());
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        // The GUI lives inside the daemon, which has no console to lend the helper.
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return HelperRun::Missing,
        Err(error) => return HelperRun::Failed(format!("the Bridge report helper did not start: {error}")),
    };
    let deadline = Instant::now() + lifetime;
    let mut pause = Duration::from_millis(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = fs::read_to_string(&out).unwrap_or_default();
                if text.lines().any(|line| line.trim_start().starts_with('{')) {
                    return HelperRun::Output(text);
                }
                let message = fs::read_to_string(&err).unwrap_or_default();
                let message: String = message.chars().take(500).collect();
                return HelperRun::Failed(format!("the Bridge report helper failed ({status}): {}", message.trim()));
            }
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                return HelperRun::Failed(format!("the Bridge report helper could not be observed: {error}"));
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return HelperRun::Timeout;
        }
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

/// The last Snapshot read, kept until the Cards change. Reading and parsing every Card takes
/// about a second on a large box, too slow to repeat for each Card the page shows. A connection
/// held open for the purpose asks SQLite's `data_version`, which moves whenever any other
/// connection commits, so writes from the CLI, a Session, or the MCP server show up on the
/// next request just as the GUI's own do.
///
/// The lock is a read lock (#251): it is held only to compare the version and to take or install
/// a Snapshot, never while one is read. The first reader that detects a commit classifies it and
/// updates the Snapshot outside the lock. Readers can use the previous Snapshot while the update
/// runs. A read with no Snapshot yet, or one that needs the change ([`Snapshots::fresh`]), waits.
struct Snapshots {
    root: PathBuf,
    state: Mutex<CacheState>,
    gui_reads: GuiReads,
    /// The App's upload budget, shared by request threads and writer jobs.
    upload_queued: Arc<AtomicUsize>,
    stopping: Arc<AtomicBool>,
    /// Advances whenever a warm Snapshot must be reset, even across probe replacements.
    reset_gen: AtomicU64,
    /// Signalled when a build ends, for the readers that wait for it.
    built: std::sync::Condvar,
    /// Taken by every build before it reads, so a test can hold a build open.
    #[cfg(test)]
    build_gate: Mutex<()>,
    #[cfg(test)]
    before_probe_recheck: Mutex<Option<Box<dyn FnMut() + Send>>>,
}

#[derive(Default)]
struct CacheState {
    /// The connection whose `data_version` tells whether another connection committed.
    probe: Option<rusqlite::Connection>,
    probe_gen: u64,
    current: Option<Cached>,
    /// A reader is building a new Snapshot outside the lock.
    building: bool,
    /// The probe's version after the GUI's last write: no read is answered from an older
    /// Snapshot, so the page always reads its own change (#251/#252).
    wanted: i64,
    reset_gen: u64,
    #[cfg(test)]
    core_rebuilds: usize,
    #[cfg(test)]
    style_reloads: usize,
}

struct Cached {
    version: i64,
    /// Spread commits advance this stamp while retaining the same Snapshot.
    stamp: ArchiveStamp,
    reset_gen: u64,
    snapshot: Arc<GuiSnapshot>,
}

struct GuiSnapshot {
    snapshot: Snapshot,
    lock_summary: Arc<crate::tree_lock::ActiveLockSummary>,
    /// Serializes overview builds for this Snapshot without blocking other Snapshot readers.
    overview: Mutex<Option<Value>>,
}

impl GuiSnapshot {
    fn card_id(&self, row: i64) -> Result<&str> {
        self.snapshot.card_id(row)
            .with_context(|| format!("Card row {row} has no live identity"))
    }
}

impl std::ops::Deref for GuiSnapshot {
    type Target = Snapshot;

    fn deref(&self) -> &Snapshot {
        &self.snapshot
    }
}

/// Ends a build however it ends, so a failed or panicking build never leaves the readers waiting.
struct Building<'a>(&'a Snapshots);

impl Drop for Building<'_> {
    fn drop(&mut self) {
        self.0.lock().building = false;
        self.0.built.notify_all();
    }
}

struct WarmupInterrupt<'a>(&'a Mutex<Option<InterruptHandle>>);

impl Drop for WarmupInterrupt<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

fn check_snapshot_cancel(cancel: Option<&AtomicBool>) -> Result<()> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(anyhow::Error::new(ops::LoadCancelled));
    }
    Ok(())
}

impl Snapshots {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            state: Mutex::new(CacheState::default()),
            gui_reads: GuiReads::default(),
            upload_queued: Arc::default(),
            stopping: Arc::default(),
            reset_gen: AtomicU64::new(0),
            built: std::sync::Condvar::new(),
            #[cfg(test)]
            build_gate: Mutex::new(()),
            #[cfg(test)]
            before_probe_recheck: Mutex::default(),
        }
    }

    /// The current Snapshot, or the previous one while another reader builds the current one.
    fn get(&self) -> Result<Arc<GuiSnapshot>> {
        Ok(self.read(false)?.0)
    }

    /// The Snapshot of the box as it is now, waiting for a build that is running.
    fn fresh(&self) -> Result<Arc<GuiSnapshot>> {
        Ok(self.read(true)?.0)
    }

    #[cfg(test)]
    fn building(&self) -> bool {
        self.lock().building
    }

    #[cfg(test)]
    fn core_rebuilds(&self) -> usize {
        self.lock().core_rebuilds
    }

    #[cfg(test)]
    fn style_reloads(&self) -> usize {
        self.lock().style_reloads
    }

    fn reset_gen(&self) -> u64 {
        self.reset_gen.load(Ordering::Acquire)
    }

    fn advance_reset_gen(&self, state: &mut CacheState, count: u64) -> u64 {
        let previous = state.reset_gen;
        state.reset_gen += count;
        self.reset_gen.store(state.reset_gen, Ordering::Release);
        previous
    }

    #[cfg(test)]
    fn has_cached_overview(&self) -> bool {
        let snapshot = self.lock().current.as_ref().map(|cached| Arc::clone(&cached.snapshot));
        snapshot.is_some_and(|snapshot| {
            snapshot.overview.try_lock().is_ok_and(|overview| overview.is_some())
        })
    }

    /// A Snapshot and whether it is the current one (`false`: the previous one, answered while
    /// another reader builds the current one).
    fn read(&self, fresh: bool) -> Result<(Arc<GuiSnapshot>, bool)> {
        self.read_cached(fresh, |cached, current| (Arc::clone(&cached.snapshot), current))
    }

    fn read_cached<T>(&self, fresh: bool, take: impl FnOnce(&Cached, bool) -> T) -> Result<T> {
        self.read_cached_cancellable(fresh, take, Some(&self.stopping), None)
    }

    fn read_cached_cancellable<T>(
        &self,
        fresh: bool,
        take: impl FnOnce(&Cached, bool) -> T,
        cancel: Option<&AtomicBool>,
        interrupt_slot: Option<&Mutex<Option<InterruptHandle>>>,
    ) -> Result<T> {
        enum Update<'a> {
            Rebuild { reset: bool },
            ReloadStyles(&'a GuiSnapshot),
            Reuse(&'a Arc<GuiSnapshot>),
        }

        let mut state = self.lock();
        'read: loop {
            check_snapshot_cancel(cancel)?;
            let mut version = self.version(&mut state)?;
            if let Some(cached) = &state.current
                && cached.version == version
            {
                return Ok(take(cached, true));
            }
            if state.building {
                if !fresh
                    && let Some(cached) = &state.current
                    && cached.version >= state.wanted
                {
                    return Ok(take(cached, false));
                }
                state = if cancel.is_some() {
                    self.built.wait_timeout(state, Duration::from_millis(25))
                        .unwrap_or_else(|p| p.into_inner()).0
                } else {
                    self.built.wait(state).unwrap_or_else(|p| p.into_inner())
                };
                continue;
            }
            let prev = state.current.as_ref().map(|cached| {
                (cached.stamp.clone(), Arc::clone(&cached.snapshot))
            });
            let build_probe_gen = state.probe_gen;
            state.building = true;
            drop(state);
            let building = Building(self);
            #[cfg(test)]
            drop(self.build_gate.lock().unwrap_or_else(|poison| poison.into_inner()));
            let conn = crate::open_existing_db(&self.root)?;
            let _interrupt = interrupt_slot.map(|slot| {
                *slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(conn.get_interrupt_handle());
                WarmupInterrupt(slot)
            });
            check_snapshot_cancel(cancel)?;
            let mut retries = 0;
            let (tx, stamp, coherent_version) = loop {
                let tx = conn.unchecked_transaction()?;
                let stamp = crate::link_index::read_stamp(&tx)?;
                #[cfg(test)]
                if let Some(hook) = self.before_probe_recheck.lock().unwrap().as_mut() {
                    hook();
                }
                // Reading the stamp pins the transaction's read view. If the probe moved,
                // reopen the view before assigning it a newer version.
                let observed = self.probe_version_if_same(build_probe_gen);
                if observed.is_none() {
                    drop(tx);
                    drop(building);
                    state = self.lock();
                    continue 'read;
                }
                if let Some(observed) = observed
                    && observed != version
                    && retries < 8
                {
                    drop(tx);
                    version = observed;
                    retries += 1;
                    check_snapshot_cancel(cancel)?;
                    continue;
                }
                let coherent_version = observed == Some(version);
                break (tx, stamp, coherent_version);
            };
            let update = match &prev {
                None => Update::Rebuild { reset: false },
                Some((old, _))
                    if stamp.archive_id != old.archive_id
                        || stamp.revision < old.revision
                        || stamp.appearance_writes < old.appearance_writes
                        || stamp.spread_writes < old.spread_writes
                        || stamp.content_revision().is_none()
                        || old.content_revision().is_none() =>
                {
                    Update::Rebuild { reset: true }
                }
                Some((old, _)) if stamp.content_revision() != old.content_revision() => {
                    Update::Rebuild { reset: false }
                }
                Some((old, snapshot)) if stamp.appearance_writes > old.appearance_writes => {
                    Update::ReloadStyles(snapshot)
                }
                Some((old, snapshot)) if stamp.spread_writes > old.spread_writes => {
                    Update::Reuse(snapshot)
                }
                Some(_) => Update::Rebuild { reset: true },
            };
            let snapshot = match &update {
                Update::Rebuild { .. } => {
                    let snapshot = Snapshot::load_cancellable(&tx, cancel)?;
                    check_snapshot_cancel(cancel)?;
                    let lock_summary = Arc::new(crate::tree_lock::active_summary_with_snapshot(&tx, &snapshot)?);
                    Arc::new(GuiSnapshot {
                        snapshot,
                        lock_summary,
                        overview: Mutex::default(),
                    })
                }
                Update::ReloadStyles(old) => {
                    let styles = card_style::read_archive_styles(&tx)?;
                    Arc::new(GuiSnapshot {
                        snapshot: old.snapshot.with_reloaded_styles(stamp.clone(), styles),
                        lock_summary: Arc::clone(&old.lock_summary),
                        overview: Mutex::default(),
                    })
                }
                Update::Reuse(old) => Arc::clone(old),
            };
            tx.finish()?;
            check_snapshot_cancel(cancel)?;
            let mut installed = self.lock();
            // Versions belong to one probe connection, including the version of a cold build.
            if installed.probe_gen != build_probe_gen {
                drop(installed);
                drop(building);
                state = self.lock();
                continue;
            }
            if !coherent_version {
                // An unversioned raw-SQL rebuild or cold build (`prev.is_none()`) cannot tell
                // whether another unversioned write already happened under the same content
                // revision, so give each ephemeral rebuild its own generation and advance past it.
                let ephemeral_gen = if matches!(update, Update::Rebuild { reset: true }) {
                    let reserved = self.advance_reset_gen(&mut installed, 2) + 1;
                    installed.current = None;
                    reserved
                } else if prev.is_none() {
                    self.advance_reset_gen(&mut installed, 1)
                } else {
                    installed.reset_gen
                };
                let ephemeral = Cached { version, stamp, reset_gen: ephemeral_gen, snapshot };
                return Ok(take(&ephemeral, true));
            }
            if matches!(update, Update::Rebuild { reset: true }) {
                self.advance_reset_gen(&mut installed, 1);
            }
            #[cfg(test)]
            match update {
                Update::Rebuild { .. } => installed.core_rebuilds += 1,
                Update::ReloadStyles(_) => installed.style_reloads += 1,
                Update::Reuse(..) => {}
            }
            if let Update::Reuse(_) = update
                && let Some(current) = &mut installed.current
            {
                current.version = version;
                current.stamp = stamp;
                return Ok(take(current, true));
            }
            let reset_gen = installed.reset_gen;
            let current = installed.current.insert(Cached {
                version,
                stamp,
                reset_gen,
                snapshot,
            });
            return Ok(take(current, true));
        }
    }

    /// The probe's `data_version`; a probe that cannot answer is replaced, not trusted. A new
    /// probe counts versions of its own, so what was kept under the old one is dropped.
    fn version(&self, state: &mut CacheState) -> Result<i64> {
        if let Some(probe) = &state.probe
            && let Ok(version) = data_version(probe)
        {
            return Ok(version);
        }
        let probe = crate::open_existing_db(&self.root)?;
        let version = data_version(&probe)?;
        state.probe = Some(probe);
        state.probe_gen += 1;
        if state.current.take().is_some() {
            self.advance_reset_gen(state, 1);
        }
        state.wanted = 0;
        Ok(version)
    }

    fn probe_version_if_same(&self, generation: u64) -> Option<i64> {
        let state = self.lock();
        if state.probe_gen != generation {
            return None;
        }
        state.probe.as_ref().and_then(|probe| data_version(probe).ok())
    }

    /// Mark a write the GUI made: every later read is answered from a Snapshot that holds it.
    fn wrote(&self) -> Result<()> {
        let mut state = self.lock();
        let version = self.version(&mut state)?;
        state.wanted = state.wanted.max(version);
        Ok(())
    }

    /// Build the overview once per Snapshot, using the Lock summary captured with it.
    fn overview(
        &self,
        build: impl FnOnce(&GuiSnapshot, &crate::tree_lock::ActiveLockSummary) -> Result<Value>,
    ) -> Result<Value> {
        self.overview_cancellable(None, None, build)
    }

    fn overview_cancellable(
        &self,
        cancel: Option<&AtomicBool>,
        interrupt_slot: Option<&Mutex<Option<InterruptHandle>>>,
        build: impl FnOnce(&GuiSnapshot, &crate::tree_lock::ActiveLockSummary) -> Result<Value>,
    ) -> Result<Value> {
        fn stamp_overview(overview: &mut Value, stamp: &ArchiveStamp, reset_gen: u64) {
            if let Some(map) = overview.as_object_mut() {
                map.insert("content_revision".into(), json!(stamp.content_revision_saturating()));
                map.insert("appearance_writes".into(), json!(stamp.appearance_writes));
                map.insert("spread_writes".into(), json!(stamp.spread_writes));
                map.insert("reset_gen".into(), json!(reset_gen));
            }
        }

        let (snapshot, stamp, reset_gen) = self.read_cached_cancellable(false, |cached, _| {
            (Arc::clone(&cached.snapshot), cached.stamp.clone(), cached.reset_gen)
        }, cancel, interrupt_slot)?;
        let mut overview = {
            let mut kept = snapshot.overview.lock().unwrap_or_else(|poison| poison.into_inner());
            if let Some(overview) = &*kept {
                overview.clone()
            } else {
                check_snapshot_cancel(cancel)?;
                let overview = build(&snapshot, snapshot.lock_summary.as_ref())?;
                *kept = Some(overview.clone());
                overview
            }
        };
        let state = self.lock();
        if let Some(current) = &state.current
            && Arc::ptr_eq(&current.snapshot, &snapshot)
            && current.stamp.revision >= stamp.revision
            && current.stamp.appearance_writes >= stamp.appearance_writes
            && current.stamp.spread_writes >= stamp.spread_writes
        {
            // A Spread can commit during the build and leave the Snapshot pointer unchanged.
            stamp_overview(&mut overview, &current.stamp, current.reset_gen);
        } else {
            stamp_overview(&mut overview, &stamp, reset_gen);
        }
        Ok(overview)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CacheState> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

fn data_version(conn: &rusqlite::Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA data_version", [], |row| row.get(0))
}

/// Chart pages this server rendered, by content id. A Card's HTML chart runs
/// in a sandboxed frame loaded from `/chart/<id>`: an opaque origin with its
/// own policy, so a chart's scripts never reach the GUI page or its token.
/// Only charts of Cards the page has read are kept, and an id is the hash of
/// the chart page, so it cannot be guessed.
#[derive(Default)]
struct Charts(Mutex<(BTreeMap<String, String>, VecDeque<String>)>);

impl Charts {
    fn add(&self, page: String) -> String {
        let id = chart_id(&page);
        let mut charts = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        let (pages, order) = &mut *charts;
        if pages.insert(id.clone(), page).is_none() {
            order.push_back(id.clone());
            while order.len() > CHART_CAPACITY {
                if let Some(old) = order.pop_front() {
                    pages.remove(&old);
                }
            }
        }
        id
    }

    fn get(&self, id: &str) -> Option<String> {
        let charts = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        charts.0.get(id).cloned()
    }
}

/// A chart page's content id.
fn chart_id(page: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(page.as_bytes())
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The live frame's `data-chart` value is also the path copied by the enlarged sheet. The
/// optional suffix lets either frame recover a stored chart with the same GET after eviction.
fn chart_path(id: &str, card_id: Option<&str>, ordinal: usize) -> String {
    match card_id.filter(|id| crate::coord::is_uuid(id)) {
        Some(card_id) => format!("{id}/{card_id}/{ordinal}"),
        None => id.to_string(),
    }
}

/// One failed GUI request. A Tree Lock refusal keeps its structured facts, so the page can name the
/// Locked tree, the Lock and the pinned sources instead of printing one opaque line; a Card-check
/// refusal keeps its typed contract the same way, so the desk can show the fault lines and keep
/// the draft (R0164, R0176).
#[derive(Clone)]
struct ApiError {
    message: String,
    status: u16,
    code: Option<&'static str>,
    detail: Option<(&'static str, Value)>,
    refusal: Option<Value>,
    check: Option<Value>,
    spread_current: Option<Value>,
    conflict: Option<Value>,
}

impl ApiError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: 400,
            code: None,
            detail: None,
            refusal: None,
            check: None,
            spread_current: None,
            conflict: None,
        }
    }

    fn unavailable(message: impl Into<String>) -> Self {
        Self { status: 503, ..Self::new(message) }
    }

    fn coded(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code: Some(code), ..Self::new(message) }
    }

    fn invalid_request(message: impl Into<String>) -> Self {
        Self::coded(400, "invalid_request", message)
    }

    fn upload_busy() -> Self {
        Self::coded(503, "writer_busy", "too many uploads in progress; try again shortly")
    }

    fn card_image(error: anyhow::Error) -> Self {
        use ops::CardImageError;

        if let Some(image_error) = error.downcast_ref::<CardImageError>() {
            let (status, code, detail) = match image_error {
                CardImageError::InvalidRequest(_) => (400, "invalid_request", None),
                CardImageError::InvalidDigest(_) => (400, "invalid_digest", None),
                CardImageError::CardMissing(_) => (404, "card_missing", None),
                CardImageError::ArtifactMissing(_) => (404, "artifact_missing", None),
                CardImageError::ArtifactCorrupt(_) => (409, "artifact_corrupt", None),
                CardImageError::CardChanged { current_fingerprint, .. } => (
                    409, "card_changed", Some(("current_fingerprint", json!(current_fingerprint))),
                ),
                CardImageError::ImageChanged(_) => (409, "image_changed", None),
                CardImageError::LegacyLinksInImage { image_index, .. } => (
                    409, "legacy_links_in_image", Some(("image_index", json!(image_index))),
                ),
            };
            return Self { detail, ..Self::coded(status, code, image_error.to_string()) };
        }
        if error.is::<crate::tree_lock::Refusal>() {
            return Self { code: Some("tree_locked"), ..Self::from(error) };
        }
        if error.is::<crate::gate::Refusal>() {
            return Self { status: 422, code: Some("card_check"), ..Self::from(error) };
        }
        if let Some(refusal) = error.downcast_ref::<crate::scope::Refusal>() {
            return Self::coded(403, "scope_refused", refusal.to_string());
        }
        if let Some(busy) = error.downcast_ref::<crate::archive::EditBusy>() {
            return Self::coded(503, "writer_busy", busy.to_string());
        }
        let cause = error.root_cause().to_string();
        // Access::ensure_writable reports its refusal as a plain anyhow error.
        if cause.contains("workspace is read-only for AI agents") {
            return Self::coded(403, "workspace_read_only", error.to_string());
        }
        Self::from(error)
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        if let Some(refusal) = error.downcast_ref::<crate::tree_lock::Refusal>() {
            return Self {
                status: 409,
                refusal: Some(refusal.value()),
                ..Self::new(refusal.to_string())
            };
        }
        if let Some(refusal) = error.downcast_ref::<crate::tree_lock::IndexRefusal>() {
            return Self {
                status: 409,
                refusal: Some(refusal.value()),
                ..Self::new(refusal.to_string())
            };
        }
        if let Some(refusal) = error.downcast_ref::<crate::gate::Refusal>() {
            return Self {
                check: Some(refusal.value()),
                ..Self::new(refusal.to_string())
            };
        }
        if let Some(incomplete) = error.downcast_ref::<crate::gate::Incomplete>() {
            return Self {
                check: Some(incomplete.value()),
                ..Self::new(incomplete.to_string())
            };
        }
        if let Some(conflict) = error.downcast_ref::<card_style::SurfaceStyleConflict>() {
            return Self {
                status: 409,
                conflict: Some(conflict.value()),
                ..Self::new(conflict.to_string())
            };
        }
        let message = format!("{error:#}");
        if error.is::<ops::LoadCancelled>() || error.chain().any(|cause| {
                cause.downcast_ref::<rusqlite::Error>().is_some_and(sqlite_unavailable)
            })
        {
            return Self::unavailable(message);
        }
        Self::new(message)
    }
}

fn sqlite_unavailable(error: &rusqlite::Error) -> bool {
    matches!(error.sqlite_error_code(), Some(
        ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::CannotOpen
        | ErrorCode::SystemIoFailure | ErrorCode::FileLockingProtocolFailed
        | ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase | ErrorCode::PermissionDenied
    ))
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::from(anyhow::Error::new(error))
    }
}

type ApiResult = std::result::Result<Value, ApiError>;

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header is valid")
}

impl App {
    fn handle(&self, mut request: Request, writes: &Writes) {
        let url = request.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let path = path.to_string();
        let query = parse_query(query);
        if !self.host_allowed(&request) {
            respond_text(
                request,
                421,
                "text/plain",
                "misdirected request".to_string(),
            );
            return;
        }
        let method = request.method().clone();
        match (&method, path.as_str()) {
            (Method::Get, "/") | (Method::Get, "/index.html") => {
                let page = INDEX_HTML.replace("__ZT_TOKEN__", &self.token);
                respond_text(request, 200, "text/html; charset=utf-8", page);
                return;
            }
            (Method::Get, "/app.css") => {
                respond_text(request, 200, "text/css; charset=utf-8", APP_CSS.to_string());
                return;
            }
            (Method::Get, "/app.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    APP_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/layout.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    LAYOUT_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/draft.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    DRAFT_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/ask.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    ASK_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/features.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    FEATURES_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/connections.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    CONNECTIONS_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/lock.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    LOCK_JS.to_string(),
                );
                return;
            }
            (Method::Get, "/vendor/katex/katex.min.js") => {
                respond_asset(
                    request,
                    "text/javascript; charset=utf-8",
                    KATEX_JS.as_bytes(),
                );
                return;
            }
            (Method::Get, "/vendor/katex/katex.min.css") => {
                respond_asset(request, "text/css; charset=utf-8", KATEX_CSS.as_bytes());
                return;
            }
            (Method::Get, path) if path.starts_with("/vendor/katex/fonts/") => {
                let name = &path["/vendor/katex/fonts/".len()..];
                match KATEX_FONTS.iter().find(|(font, _)| *font == name) {
                    Some((_, bytes)) => respond_asset(request, "font/woff2", bytes),
                    None => respond_text(request, 404, "text/plain", "not found".to_string()),
                }
                return;
            }
            (Method::Get, path) if path.starts_with("/artifact/") => {
                match crate::artifact::read(&self.root, &path["/artifact/".len()..]) {
                    Some((bytes, media_type)) => respond_artifact(request, media_type, bytes),
                    None => respond_text(
                        request,
                        404,
                        "text/plain",
                        "artifact not in this archive".to_string(),
                    ),
                }
                return;
            }
            (Method::Get, "/doc.js") => {
                respond_text(
                    request,
                    200,
                    "text/javascript; charset=utf-8",
                    document::DOC_JS.to_string(),
                );
                return;
            }
            (Method::Get, path)
                if path.starts_with("/scholar/file/")
                    || path.starts_with("/scholar/figure/")
                    || path.starts_with("/scholar/explanation/") =>
            {
                document::serve(request, path.to_string(), query);
                return;
            }
            (Method::Get, path) if path.starts_with("/chart/") => {
                let chart_path = &path["/chart/".len()..];
                let id = chart_path.split('/').next().unwrap_or_default();
                if let Some(page) = self.charts.get(id) {
                    self.answer_chart(request, &query, Some(page));
                } else if let Some(heavy) = HEAVY_READS.with(|lane| lane.borrow().clone()) {
                    heavy.dispatch(PendingRead {
                        request, method, path: path.to_owned(), query,
                        body: Value::Null, coalescing_key: None,
                    });
                } else {
                    self.answer_chart(request, &query, self.chart(chart_path, &query));
                }
                return;
            }
            _ => {}
        }
        if !path.starts_with("/api/") {
            respond_text(request, 404, "text/plain", "not found".to_string());
            return;
        }
        let authorized = request
            .headers()
            .iter()
            .any(|h| h.field.equiv(TOKEN_HEADER) && h.value.as_str() == self.token);
        if !authorized {
            let mut error = json!({ "error": "missing or invalid GUI token" });
            if method == Method::Post
                && matches!(path.as_str(), "/api/artifact/upload" | "/api/card/image")
            {
                error["code"] = json!("invalid_gui_token");
            }
            respond_json(request, 403, &error);
            return;
        }
        // A reader feature the release turned off answers one clear refusal; every other route
        // (Cards, trees, the map, the Table, saved Spreads) keeps working.
        if let Some(key) = crate::features::Features::load().gate(&path) {
            respond_json(
                request,
                409,
                &json!({
                    "error": format!(
                        "the {} feature is disabled in the GUI; run `zt config set {key} on`",
                        crate::features::label(key)
                    ),
                    "disabled": key,
                }),
            );
            return;
        }
        if method == Method::Post && path == "/api/artifact/upload" {
            self.enqueue_upload(request, writes);
            return;
        }
        let body = if method == Method::Post {
            let json_error = |message| {
                if path == "/api/card/image" {
                    ApiError::invalid_request(message)
                } else {
                    ApiError::new(message)
                }
            };
            let mut raw = String::new();
            if request.as_reader().read_to_string(&mut raw).is_err() {
                respond_result(request, Err(json_error("request body must be UTF-8".to_string())));
                return;
            }
            match serde_json::from_str::<Value>(if raw.is_empty() { "{}" } else { &raw }) {
                Ok(value) => value,
                Err(error) => {
                    respond_result(request, Err(json_error(format!("invalid JSON: {error}"))));
                    return;
                }
            }
        } else {
            Value::Null
        };
        if method == Method::Post && writes_on_post(&path, &body) {
            // The body has arrived: the write waits on the writer lane, not on this thread (#252).
            let write = PendingWrite::Post { request, path, query, body };
            if let Err(mpsc::SendError(PendingWrite::Post { request, .. })) = writes.send(write) {
                respond_result(request, Err(ApiError::unavailable("GUI writer lane is unavailable")));
            }
            return;
        }
        if let Some(heavy) = HEAVY_READS.with(|lane| lane.borrow().clone()) {
            let mut stamp = None;
            let on_heavy = match (&method, path.as_str()) {
                (Method::Get, "/api/tree") => {
                    match self.read_tree_query(&query, false) {
                        Ok(TreeQueryRead::Miss(observed)) => stamp = observed,
                        Ok(TreeQueryRead::Ready(hit)) => {
                            respond_raw(request, Ok(hit));
                            return;
                        }
                        Err(error) => {
                            respond_raw(request, Err(error));
                            return;
                        }
                    }
                    true
                }
                (Method::Get, "/api/sky") => {
                    match self.sky_dispatch_stamp() {
                        Ok(observed) => stamp = observed,
                        Err(error) => {
                            respond_raw(request, Err(error));
                            return;
                        }
                    }
                    true
                }
                (Method::Get, "/api/graph" | "/api/search"
                    | "/api/broken" | "/api/distant")
                | (Method::Post, "/api/ask" | "/api/export" | "/api/render"
                    | "/api/hub/draft" | "/api/hub/check") => true,
                (Method::Post, "/api/connection")
                    if body["tool"].as_str() == Some("list_connection_trees") =>
                {
                    let empty = json!({});
                    let args = body.get("args").unwrap_or(&empty);
                    if let Err(error) = crate::connection::opt_str(args, "attached_to") {
                        respond_result(request, Err(error.into()));
                        return;
                    }
                    if let Some(key) = ConnListKey::from_args(args) {
                        match self.cached_connection_list(&key) {
                            Ok(Some(hit)) => {
                                respond_result(request, Ok(hit));
                                return;
                            }
                            Err(error) => {
                                respond_result(request, Err(error.into()));
                                return;
                            }
                            Ok(None) => {}
                        }
                    }
                    true
                }
                _ => false,
            };
            if on_heavy {
                // Observe the SQLite view before joining in-flight work for this URL.
                let coalescing_key = stamp.map(|stamp| HeavyReadKey {
                    url: request.url().to_owned(),
                    stamp,
                });
                heavy.dispatch(PendingRead { request, method, path, query, body, coalescing_key });
                return;
            }
        }
        if method == Method::Get && let Some(raw) = self.raw_get(&path, &query) {
            respond_raw(request, raw);
            return;
        }
        if method == Method::Get && path == "/api/locks" {
            let result = self.locks(&query);
            if result.as_ref().is_ok_and(|value| {
                lock_has_unrecorded_faults(value)
                    || value["locks"].as_array().is_some_and(|locks| locks.iter().any(lock_has_unrecorded_faults))
            }) {
                let pending = &self.snapshots.gui_reads.lock_faults_pending;
                if !pending.swap(true, Ordering::AcqRel)
                    && writes.send(PendingWrite::RecordLockFaults).is_err()
                {
                    pending.store(false, Ordering::Release);
                }
            }
            respond_result(request, result);
            return;
        }
        let result = self.route(&method, &path, &query, &body);
        respond_result(request, result);
    }

    fn answer_read(&self, read: PendingRead, followers: &ReadFollowers, stopping: &AtomicBool) {
        if let Some(key) = read.coalescing_key.as_ref() {
            let raw = panic::catch_unwind(AssertUnwindSafe(|| {
                if stopping.load(Ordering::Relaxed) {
                    return Err(ApiError::unavailable("GUI is stopping"));
                }
                self.raw_get(&read.path, &read.query).expect("coalesced raw route")
            })).unwrap_or_else(|_| Err(ApiError {
                status: 500, ..ApiError::new("GUI read failed")
            }));
            let waiting = followers.lock().unwrap_or_else(|poison| poison.into_inner())
                .remove(key).unwrap_or_default();
            if waiting.is_empty() {
                respond_raw(read.request, raw);
                return;
            }
            respond_raw(read.request, raw.clone());
            for request in waiting {
                respond_raw(request, raw.clone());
            }
            return;
        }
        if stopping.load(Ordering::Relaxed) {
            respond_result(read.request, Err(ApiError::unavailable("GUI is stopping")));
            return;
        }
        let PendingRead { request, method, path, query, body, .. } = read;
        if method == Method::Get && let Some(chart_path) = path.strip_prefix("/chart/") {
            self.answer_chart(request, &query, self.chart(chart_path, &query));
        } else if method == Method::Get && let Some(raw) = self.raw_get(&path, &query) {
            respond_raw(request, raw);
        } else {
            respond_result(request, self.route(&method, &path, &query, &body));
        }
    }

    /// Read a bounded binary body before handing it to the writer lane.
    fn enqueue_upload(&self, mut request: Request, writes: &Writes) {
        use std::io::Read;

        let max = crate::artifact::MAX_UPLOAD_BYTES;
        let too_large = |bytes| {
            ApiError::coded(
                413,
                "image_too_large",
                crate::artifact::ValidationError::TooLarge { bytes, max }.to_string(),
            )
        };
        let declared = request.body_length();
        if let Some(len) = declared.filter(|&len| len > max) {
            respond_result(request, Err(too_large(len)));
            return;
        }
        let mut bytes = Vec::new();
        if request.as_reader().take(max as u64 + 1).read_to_end(&mut bytes).is_err() {
            respond_result(request, Err(ApiError::invalid_request("could not read image upload")));
            return;
        }
        if bytes.len() > max {
            respond_result(request, Err(too_large(bytes.len())));
            return;
        }
        if declared.is_some_and(|len| len != bytes.len()) {
            respond_result(request, Err(ApiError::invalid_request("image upload ended before its declared length")));
            return;
        }
        let Some(reservation) = UploadReservation::reserve(&self.snapshots.upload_queued, bytes.len()) else {
            respond_result(request, Err(ApiError::upload_busy()));
            return;
        };
        if let Err(mpsc::SendError(PendingWrite::Upload { request, bytes, reservation })) =
            writes.send(PendingWrite::Upload { request, bytes, reservation })
        {
            drop(bytes);
            drop(reservation);
            respond_result(request, Err(ApiError::upload_busy()));
        }
    }

    /// Answer a POST or persist an observed Lock fault on the writer lane.
    fn answer_pending(&self, write: PendingWrite) {
        match write {
            PendingWrite::Post { request, path, query, body } => {
                let result = self.answer_write(&Method::Post, &path, &query, &body);
                respond_result(request, result);
            }
            PendingWrite::Upload { request, bytes, reservation } => {
                let result = self.upload_artifact(&bytes);
                drop(bytes);
                drop(reservation);
                respond_result(request, result);
            }
            PendingWrite::RecordLockFaults => {
                let _pending = ClearPending(&self.snapshots.gui_reads.lock_faults_pending);
                let recorded = crate::tree_lock::check_and_record_faults(&self.root)
                    .and_then(|changed| if changed { self.snapshots.wrote() } else { Ok(()) });
                if let Err(error) = recorded {
                    crate::log_event(&self.root, &format!("gui record lock faults: {error:#}")).ok();
                }
            }
        }
    }

    /// Route one write and mark it, so no later read is answered from a Snapshot older than the
    /// write (#251): the page reads its own change next.
    fn answer_write(
        &self,
        method: &Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> ApiResult {
        let result = self.route(method, path, query, body);
        if let Err(error) = self.snapshots.wrote() {
            crate::log_event(&self.root, &format!("gui snapshot mark after {path}: {error:#}")).ok();
        }
        result
    }

    /// Reject DNS-rebinding requests whose Host is not this loopback server.
    fn host_allowed(&self, request: &Request) -> bool {
        let Some(host) = request
            .headers()
            .iter()
            .find(|h| h.field.equiv("Host"))
            .map(|h| h.value.as_str().to_ascii_lowercase())
        else {
            return false;
        };
        [
            format!("127.0.0.1:{}", self.port),
            format!("localhost:{}", self.port),
        ]
        .contains(&host)
    }

    fn route(
        &self,
        method: &Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> ApiResult {
        let param = |name: &str| -> std::result::Result<String, ApiError> {
            query
                .get(name)
                .cloned()
                .ok_or_else(|| ApiError::new(format!("missing `{name}` parameter")))
        };
        match (method, path) {
            // The page's heartbeat: this service is still up and its token still holds.
            (Method::Get, "/api/ping") => Ok(json!({ "ok": true })),
            (Method::Get, "/api/overview") => self.overview(),
            (Method::Get, "/api/tree") => serde_json::from_str(&self.tree_query_raw(query)?)
                .map_err(|error| ApiError::new(error.to_string())),
            (Method::Get, "/api/styles") => {
                if query.get("bindings").is_some_and(|value| value == "1") {
                    let mut conn = open_gui_reader(&self.root)?;
                    let tx = conn.transaction()?;
                    let read = self.snapshots.gui_reads.observe(&self.root, &tx)?;
                    let stamp = &read.archive;
                    let styles = card_style::read_archive_styles(&tx)?;
                    tx.commit()?;
                    return Ok(json!({
                        "styles": styles.styles.iter().map(|(id, style)| (id.clone(), style.value()))
                            .collect::<serde_json::Map<_, _>>(),
                        "card_styles": styles.card_styles_value(),
                        "tree_styles": styles.tree_styles_value(),
                        "archive_revision": stamp.revision,
                        "content_revision": stamp.content_revision_saturating(),
                        "appearance_writes": stamp.appearance_writes,
                        "reset_gen": read.reset_gen,
                    }));
                }
                let workspace = match query.get("workspace").map(String::as_str) {
                    None | Some("all") => None,
                    Some("human") => Some(Workspace::Human),
                    Some("agent") => Some(Workspace::Agent),
                    Some(_) => return Err(ApiError::new("workspace must be human, agent, or all")),
                };
                Ok(ops::list_card_styles(&self.root, workspace)?)
            }
            (Method::Get, "/api/card") => self.card(
                &param("at")?,
                query.get("via").map(String::as_str),
                CardParts {
                    all_sides: query.get("sides").is_some_and(|value| value == "all"),
                    all_inbound: query.get("inbound").is_some_and(|value| value == "all"),
                    text: query.get("text").is_some_and(|value| value == "1"),
                    places: query.get("places").is_some_and(|value| value == "1"),
                },
            ),
            (Method::Get, "/api/graph") => self.graph(),
            (Method::Get, "/api/resolve") => self.resolve(query),
            (Method::Get, "/api/places") => self.places(query),
            (Method::Get, "/api/sky") => self.sky(),
            (Method::Get, "/api/register") => self.register(query),
            (Method::Post, "/api/ask") => self.ask(body),
            (Method::Post, "/api/hub/draft") => self.hub_draft(body),
            (Method::Post, "/api/hub/check") => self.hub_check(body),
            (Method::Get, "/api/distant") => self.distant(
                &param("at")?,
                query.get("table").map(String::as_str),
                query.get("report").map(String::as_str),
            ),
            (Method::Get, "/api/search") => self.search(
                &param("q")?,
                query.get("ws").map(String::as_str),
                query.get("type").map(String::as_str),
                query.get("mode").map(String::as_str),
            ),
            (Method::Get, "/api/broken") => self.broken(),
            (Method::Post, "/api/render") => self.render(body),
            (Method::Post, "/api/create") => self.create(body),
            (Method::Post, "/api/literature/check") => self.literature_check(body),
            (Method::Post, "/api/literature") => self.create_literature(body),
            (Method::Post, "/api/literature/type") => self.set_literature_type(body),
            (Method::Post, "/api/styles/create") => Ok(ops::create_card_style(
                &self.root,
                ACCESS,
                Workspace::parse(&str_field(body, "workspace")?)?,
                StyleFields::from_args(body)?,
            )?),
            (Method::Post, "/api/styles/update") => Ok(ops::update_card_style(
                &self.root,
                ACCESS,
                &str_field(body, "style_id")?,
                StyleFields::from_args(body)?,
            )?),
            (Method::Post, "/api/styles/delete") => Ok(ops::delete_card_style(
                &self.root, ACCESS, &str_field(body, "style_id")?,
            )?),
            (Method::Post, "/api/card/styles/add") => {
                let target = str_field(body, if body.get("at").is_some() { "at" } else { "target" })?;
                Ok(ops::add_card_style(&self.root, ACCESS, &target, &str_field(body, "style_id")?)?)
            }
            (Method::Post, "/api/card/styles/remove") => {
                let target = str_field(body, if body.get("at").is_some() { "at" } else { "target" })?;
                Ok(ops::remove_card_style(&self.root, ACCESS, &target, &str_field(body, "style_id")?)?)
            }
            (Method::Post, "/api/card/surface") => {
                let target = str_field(body, if body.get("at").is_some() { "at" } else { "target" })?;
                body.get("style_id").ok_or_else(|| ApiError::new("missing `style_id` (pass null for Plain)"))?;
                Ok(ops::set_card_surface(
                    &self.root, ACCESS, &target, card_style::optional_arg(body, "style_id")?,
                )?)
            }
            (Method::Post, "/api/tree/style") => Ok(ops::set_tree_style(
                &self.root,
                ACCESS,
                &str_field(body, "tree")?,
                card_style::optional_arg(body, "style_id")?,
            )?),
            (Method::Post, "/api/edit") => self.edit(body),
            (Method::Post, "/api/card/image") => self.edit_card_image(body),
            (Method::Post, "/api/metadata") => self.edit_metadata(body),
            (Method::Post, "/api/delete") => self.delete(body),
            (Method::Post, "/api/move") => self.move_card(body),
            (Method::Post, "/api/batch") => self.batch(body),
            (Method::Post, "/api/connection") => self.connection(body),
            (Method::Post, "/api/export") => self.export(body),
            (Method::Post, "/api/insert") => self.insert_card(body),
            (Method::Post, "/api/reply") => self.reply(body),
            (Method::Get, "/api/locks") => self.locks(query),
            (Method::Post, "/api/lock") => self.lock(body),
            (Method::Post, "/api/unlock") => self.unlock(body),
            (Method::Post, "/api/lock/note") => self.lock_note(body),
            (Method::Get, "/api/artifact") => self.artifact(&param("sha")?),
            (Method::Get, "/api/scholar/works") => self.scholar_works(&param("q")?),
            (Method::Get, "/api/scholar/artifacts") => self.scholar_artifacts(&param("work_id")?),
            (Method::Get, "/api/scholar/files") => self.scholar_files(&param("work_id")?),
            (Method::Post, "/api/scholar/preview") => self.scholar_preview(body),
            (Method::Post, "/api/scholar/artifact") => self.scholar_keep(body),
            (Method::Get, "/api/spreads") => self.spreads(),
            (Method::Post, "/api/spreads") => self.save_spreads(body),
            _ => Err(ApiError::new(format!("unknown endpoint {path}"))),
        }
    }

    fn snapshot(&self) -> Result<Arc<GuiSnapshot>> {
        self.snapshots.get()
    }

    fn answer_chart(&self, request: Request, query: &BTreeMap<String, String>, page: Option<String>) {
        if let Some(page) = page {
            let theme = match query.get("theme").map(String::as_str) {
                Some("dark") => "dark",
                _ => "light",
            };
            respond_chart(request, self.port, serve_chart_page(&page, theme));
        } else {
            respond_text(request, 404, "text/plain", "chart not found".to_string());
        }
    }

    fn chart(&self, path: &str, query: &BTreeMap<String, String>) -> Option<String> {
        let (id, locator) = path
            .split_once('/')
            .map_or((path, None), |(id, locator)| (id, Some(locator)));
        if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        if let Some(page) = self.charts.get(id) {
            return Some(page);
        }
        let (card_id, ordinal) = match locator {
            Some(locator) => locator.split_once('/')?,
            None => (query.get("card_id")?.as_str(), query.get("ordinal")?.as_str()),
        };
        if !crate::coord::is_uuid(card_id) {
            return None;
        }
        let ordinal = ordinal.parse().ok()?;
        let snapshot = self.snapshots.fresh().ok()?;
        let card = snapshot.cards.iter().find(|card| {
            snapshot.snapshot.card_id(card.row_id) == Some(card_id)
        })?;
        let source = chart_source_at(&snapshot.parsed.get(&card.address)?.body, ordinal)?;
        let page = chart_page(&source, &snapshot, None);
        if chart_id(&page) != id {
            return None;
        }
        self.charts.add(page.clone());
        Some(page)
    }

    fn overview(&self) -> ApiResult {
        let CatalogRead { stamp: read, trees: summaries, locks, styles } = self.read_catalog(None, None)?;
        let reads = &self.snapshots.gui_reads;
        let key = read.content_generation();
        let stamp = &read.archive;
        let mut counts = [crate::workspace::WorkspaceCounts::default(); Workspace::ALL.len()];
        let mut trees = Vec::with_capacity(summaries.len());
        for (tree_id, (tree_rev, summary)) in summaries {
            let mut value = (*summary).clone();
            value["tree_rev"] = json!(tree_rev);
            value["fingerprint"] = json!(format!("{}:{}:{tree_id}:{tree_rev}", key.archive_id, key.reset_gen));
            value["tree_style_id"] = json!(styles.bindings.get(&tree_id));
            let index = Workspace::ALL.iter().position(|ws| value["workspace"] == ws.id())
                .expect("archive workspace");
            let count = &mut counts[index];
            count.cards += value["count"].as_u64().unwrap_or_default() as usize;
            count.topic_trees += (value["kind"] == "topic") as usize;
            count.literature_trees += (value["kind"] == "literature") as usize;
            trees.push(value);
        }
        trees.sort_by(|a, b| a["root"].as_str().cmp(&b["root"].as_str()));
        let (broken_count, broken_as_of) = {
            let broken = reads.broken.current.lock().unwrap_or_else(|poison| poison.into_inner());
            broken.as_ref().filter(|(cached, _)| {
                cached.archive_id == key.archive_id && cached.reset_gen == key.reset_gen
                    && cached.content_revision <= key.content_revision
            }).map_or((0, None), |(cached, value)| {
                (value["broken_count"].as_u64().unwrap_or_default(), Some(cached.content_revision))
            })
        };
        if broken_as_of != Some(key.content_revision) || !read.cacheable {
            self.refresh_broken();
        }
        let total: usize = counts.iter().map(|count| count.cards).sum();
        let topics: usize = counts.iter().map(|count| count.topic_trees).sum();
        let literature: usize = counts.iter().map(|count| count.literature_trees).sum();
        let workspaces: Vec<_> = Workspace::ALL.into_iter().zip(counts).map(|(workspace, count)| {
            json!({
                "id": workspace.id(), "label": workspace.label(), "cards": count.cards,
                "topic_trees": count.topic_trees, "literature_trees": count.literature_trees,
                "agent_writable": Access::Agent.can_write(workspace),
            })
        }).collect();
        Ok(json!({
            "fingerprint": format!("{}:{}:{}", key.archive_id, key.reset_gen, key.content_revision),
            "revision": stamp.revision, "archive_revision": stamp.revision, "archive_id": stamp.archive_id,
            "content_revision": key.content_revision, "reset_gen": key.reset_gen,
            "appearance_writes": stamp.appearance_writes, "spread_writes": stamp.spread_writes,
            "tree_revision_writes": stamp.tree_revision_writes,
            "connection_list_writes": stamp.connection_list_writes,
            "archive_root": self.root.display().to_string(),
            "stats": {"total": total, "topics": topics, "regular": total - topics - literature, "literature": literature},
            "broken": broken_count, "broken_count": broken_count, "broken_as_of": broken_as_of,
            "workspaces": workspaces, "trees": trees,
            "styles": styles.dictionary,
            "locks": locks.fingerprint, "active_locks": locks.active_locks, "lock_integrity": locks.integrity,
            "features": crate::features::Features::load().json(),
        }))
    }

    fn warm_catalog(&self, stopping: &AtomicBool, interrupt_slot: &Mutex<Option<InterruptHandle>>) -> Result<()> {
        self.read_catalog(Some(stopping), Some(interrupt_slot))?;
        Ok(())
    }

    fn read_catalog(
        &self,
        cancel: Option<&AtomicBool>,
        interrupt_slot: Option<&Mutex<Option<InterruptHandle>>>,
    ) -> Result<CatalogRead> {
        check_snapshot_cancel(cancel)?;
        let mut conn = open_gui_reader(&self.root)?;
        let _interrupt = interrupt_slot.map(|slot| {
            *slot.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(conn.get_interrupt_handle());
            WarmupInterrupt(slot)
        });
        check_snapshot_cancel(cancel)?;
        let tx = conn.transaction()?;
        let reads = &self.snapshots.gui_reads;
        let read = reads.observe(&self.root, &tx)?;
        let key = read.content_generation();
        let revision = read.archive.revision;
        let revisions = crate::coord::tree_revs(&tx)?;
        let (mut summaries, cached_locks, cached_styles) = {
            let cache = reads.catalog.lock().unwrap_or_else(|poison| poison.into_inner());
            if read.cacheable && cache.generation.as_ref().is_some_and(|cached| {
                cached.archive_id == key.archive_id && cached.reset_gen == key.reset_gen
            }) {
                let locks = cache.locks.as_ref().filter(|_| cache.generation.as_ref() == Some(&key)).cloned();
                let styles = cache.styles.as_ref().filter(|styles| styles.revision == revision).cloned();
                (cache.trees.clone(), locks, styles)
            } else {
                (BTreeMap::new(), None, None)
            }
        };
        let mut trees = BTreeMap::new();
        for tree in crate::coord::all_trees(&tx)? {
            check_snapshot_cancel(cancel)?;
            let tree_rev = revisions.get(&tree.tree_id).copied().unwrap_or(key.content_revision);
            let summary = match summaries.remove(&tree.tree_id) {
                Some((previous, summary)) if previous == tree_rev => summary,
                _ => Arc::new(crate::read::gui_tree_summary(&tx, &tree)?),
            };
            if !summary.is_null() {
                trees.insert(tree.tree_id, (tree_rev, summary));
            }
        }
        check_snapshot_cancel(cancel)?;
        let styles = match cached_styles {
            Some(styles) => styles,
            None => {
                let (dictionary, bindings) = crate::read::gui_catalog_styles(&tx)?;
                Arc::new(CatalogStyles { revision, dictionary, bindings })
            }
        };
        check_snapshot_cancel(cancel)?;
        let locks = match cached_locks {
            Some(locks) => locks,
            None => Arc::new(crate::read::gui_lock_summary(&tx, revision)?),
        };
        tx.commit()?;
        check_snapshot_cancel(cancel)?;
        let generation = reads.generation();
        if generation.can_publish(&read)
            && generation.last.as_ref().is_some_and(|(latest, _)| latest.revision == revision)
        {
            let mut cache = reads.catalog.lock().unwrap_or_else(|poison| poison.into_inner());
            cache.generation = Some(key);
            cache.trees = trees.clone();
            cache.locks = Some(Arc::clone(&locks));
            cache.styles = Some(Arc::clone(&styles));
        }
        Ok(CatalogRead { stamp: read, trees, locks, styles })
    }

    fn tree_query_raw(&self, query: &BTreeMap<String, String>) -> Result<String, ApiError> {
        match self.read_tree_query(query, true)? {
            TreeQueryRead::Ready(raw) => Ok(raw),
            TreeQueryRead::Miss(_) => unreachable!("Tree build requested"),
        }
    }

    fn read_tree_query(
        &self,
        query: &BTreeMap<String, String>,
        build: bool,
    ) -> Result<TreeQueryRead, ApiError> {
        let id = query.get("id").ok_or_else(|| ApiError::new("missing `id` parameter"))?;
        let stations = match query.get("view").map(String::as_str) {
            Some("stations") => true,
            Some(_) => return Err(ApiError::new("view must be stations or omitted")),
            None => false,
        };
        let reads = &self.snapshots.gui_reads;
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        // Capture the candidate before the stamp pins the SQLite read view.
        let snapshot = if build {
            self.snapshots.state.try_lock().ok().and_then(|state| {
                state.current.as_ref().map(|cached| Arc::clone(&cached.snapshot))
            })
        } else {
            None
        };
        let read = reads.observe(&self.root, &tx)?;
        let tree = crate::coord::resolve_any_tree(&tx, id)?;
        if stations && tree.role != crate::coord::TreeRole::Connection {
            return Err(ApiError::new(format!("tree `{id}` is not a Connection tree")));
        }
        let stamp = &read.archive;
        let tree_rev = if crate::coord::schema_version(&tx)?.as_deref() == Some(crate::coord::SCHEMA_VERSION) {
            tx.query_row("SELECT tree_rev FROM trees WHERE tree_id = ?1", [&tree.tree_id], |row| row.get(0))?
        } else {
            stamp.content_revision_saturating()
        };
        let key = TreeCacheKey {
            archive_id: stamp.archive_id.clone(),
            content_revision: tree_rev,
            reset_gen: read.reset_gen,
            tree_key: tree.tree_id.clone(),
            stations,
        };
        let mut publishing = None;
        let tail = match (read.cacheable, build) {
            (true, false) => match self.tree_cache.lock().hit(&key) {
                Some(tail) => tail,
                None => return Ok(TreeQueryRead::Miss(Some(HeavyReadStamp::Tree {
                    key,
                    revision: stamp.revision,
                }))),
            },
            (false, false) => return Ok(TreeQueryRead::Miss(None)),
            (false, true) => Arc::new(Self::tree_in_tx(&tx, &tree, stations, stamp.revision, None)?),
            (true, true) => match self.tree_cache.get_or_build(key) {
                Ok(tail) => tail,
                Err(build) => {
                    #[cfg(test)]
                    drop(self.tree_cache.build_gate.lock().unwrap_or_else(|poison| poison.into_inner()));
                    // The Snapshot probe also detects writes that left the archive stamp alone.
                    let snapshot = snapshot.filter(|snapshot| {
                        self.snapshots.state.try_lock().is_ok_and(|state| {
                            state.current.as_ref().is_some_and(|cached| {
                                Arc::ptr_eq(&cached.snapshot, snapshot)
                                    && cached.stamp == *stamp
                                    && state.probe.as_ref().and_then(|probe| data_version(probe).ok())
                                        == Some(cached.version)
                            })
                        })
                    });
                    let tail = Self::tree_in_tx(&tx, &tree, stations, stamp.revision, snapshot.as_ref().map(|s| &s.snapshot))?;
                    publishing = Some(build);
                    Arc::new(tail)
                }
            },
        };
        tx.commit()?;
        let tail = if let Some(build) = publishing {
            let generation = reads.generation();
            build.publish(tail, generation.can_publish(&read))
        } else {
            tail
        };
        Ok(TreeQueryRead::Ready(format!(
            "{{\"archive_id\":{},\"archive_revision\":{},\"content_revision\":{},\"appearance_writes\":{},\"tree_revision_writes\":{},\"connection_list_writes\":{},\"tree_rev\":{tree_rev},\"reset_gen\":{},{tail}",
            json!(stamp.archive_id), stamp.revision, stamp.content_revision_saturating(), stamp.appearance_writes,
            stamp.tree_revision_writes, stamp.connection_list_writes, read.reset_gen,
        )))
    }

    fn tree_in_tx(
        tx: &Connection,
        tree: &crate::coord::TreeRecord,
        stations: bool,
        revision: u64,
        current: Option<&Snapshot>,
    ) -> Result<String, ApiError> {
        if let Some(snapshot) = current {
            return if stations {
                Self::station_tree_raw(tx, snapshot, tree)
            } else {
                Self::tree_raw(tx, snapshot, &tree.public_key, None)
            };
        }
        let (snapshot, inbound) = crate::read::gui_tree_context(tx, tree, stations, revision)?;
        if stations {
            Self::station_tree_raw(tx, &snapshot, tree)
        } else {
            Self::tree_raw(tx, &snapshot, &tree.public_key, Some(&inbound))
        }
    }

    #[cfg(test)]
    pub(crate) fn tree_cache_hits(&self) -> usize {
        self.tree_cache.lock().hits
    }

    fn station_tree_raw(
        read: &rusqlite::Connection,
        snapshot: &Snapshot,
        tree: &crate::coord::TreeRecord,
    ) -> std::result::Result<String, ApiError> {
        use crate::coord;

        let shape = coord::load_tree_shape(read, tree)?;
        let attached_to = tree.attached_tree_id.as_deref()
            .map(|id| coord::tree_by_id(read, id))
            .transpose()?
            .flatten()
            .map(|parent| parent.public_key);
        let root_card = snapshot.card_by_id(&tree.root_card_id)
            .context("Connection tree's root Card is missing from the read")?;
        let root_title = snapshot.parsed[&root_card.address].title.as_str();
        let untitled = root_title == tree.public_key.as_str();
        let locked = crate::coord_lock::host_locked(read, &tree.tree_id)?;
        let can_write_host = ACCESS.can_write(tree.workspace);
        let can_edit_tree = can_write_host && !locked;
        let GuiCoordinateRows { coordinates, homes, .. } =
            Self::coordinate_rows_for_gui(read, snapshot, &shape, locked, true)?;
        let connections = Self::edges_for_gui(read, &tree.tree_id)?;
        let value = json!({
            "tree": tree.public_key, "tree_id": tree.tree_id, "role": tree.role.id(),
            "workspace": tree.workspace.id(), "title": if untitled { "" } else { root_title },
            "untitled": untitled, "purpose": tree.purpose, "attached_tree_id": tree.attached_tree_id,
            "attached_to": attached_to, "subtree_num": tree.subtree_num, "root_coord_id": shape.root,
            "total_coordinates": coordinates.len(), "locked": locked, "can_edit_tree": can_edit_tree,
            "can_edit_coordinate": can_edit_tree, "can_style_tree": can_write_host,
            "hue": snapshot.tree_hue(&tree.tree_id, tree.role), "homes": homes,
            "coordinates": coordinates, "connections": connections,
        });
        let mut tail = value.to_string();
        tail.remove(0);
        Ok(tail)
    }

    fn coordinate_rows_for_gui(
        read: &rusqlite::Connection,
        snapshot: &Snapshot,
        shape: &crate::coord::TreeShape,
        locked: bool,
        stations: bool,
    ) -> Result<GuiCoordinateRows> {
        use crate::coord::{EdgeKind, TreeRole};

        let tree = &shape.tree;
        let locked_roots = {
            let mut stmt = read.prepare_cached("SELECT root_address FROM locks WHERE unlocked_at IS NULL")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<BTreeSet<_>>>()?
        };

        struct StationIdentity {
            owner_workspace: Option<String>,
            filing_coord_id: Option<String>,
            last_address: String,
            last_title: String,
            live: bool,
            places: i64,
            handle: Option<String>,
            filing_is_root: bool,
        }
        // Live text and Home metadata are already in the scoped projection.
        let identities = {
            let mut stmt = read.prepare_cached(
                "SELECT i.card_id, i.owner_workspace, i.filing_coord_id, i.last_address, i.last_title,
                        i.status = 'live', (SELECT COUNT(*) FROM coordinates p WHERE p.card_id = i.card_id),
                        h.handle, coalesce(f.edge = 'root', 0)
                 FROM card_identity i
                 LEFT JOIN card_handles h ON h.card_id = i.card_id
                 LEFT JOIN coordinates f ON f.coord_id = i.filing_coord_id
                 WHERE i.card_id IN (SELECT c.card_id FROM coordinates c WHERE c.tree_id = ?1)",
            )?;
            let rows = stmt.query_map([&tree.tree_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    StationIdentity {
                        owner_workspace: row.get(1)?,
                        filing_coord_id: row.get(2)?,
                        last_address: row.get(3)?,
                        last_title: row.get(4)?,
                        live: row.get(5)?,
                        places: row.get(6)?,
                        handle: row.get(7)?,
                        filing_is_root: row.get(8)?,
                    },
                ))
            })?;
            rows.collect::<rusqlite::Result<BTreeMap<_, _>>>()?
        };

        let mut drift = BTreeMap::new();
        if locked && crate::coord_lock::installed(read) {
            let mut fingerprints = BTreeMap::new();
            let mut stmt = read.prepare_cached(
                "SELECT p.placement_id, p.lock_id, p.card_id, p.observed_authored_fp,
                        (SELECT r.reviewed_fp FROM lock_source_reviews r
                         WHERE r.lock_id = p.lock_id AND r.placement_id = p.placement_id
                         ORDER BY r.review_id DESC LIMIT 1)
                 FROM lock_placement_pins p
                 JOIN locks l ON l.lock_id = p.lock_id
                 JOIN coordinates c ON c.coord_id = p.placement_id
                 WHERE c.tree_id = ?1 AND l.root_address = ?2 AND l.unlocked_at IS NULL",
            )?;
            let pins = stmt.query_map(rusqlite::params![tree.tree_id, tree.root_address()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })?;
            for pin in pins {
                let (coord_id, lock_id, card_id, observed, reviewed) = pin?;
                let card = snapshot.card_by_id(&card_id).context("Pinned Card is missing from the Snapshot")?;
                let current = fingerprints.entry(card_id.clone()).or_insert_with(|| {
                    let parsed = &snapshot.parsed[&card.address];
                    crate::card::authored_fingerprint_framed_term(
                        &parsed.title, &parsed.body, card.bibtex.as_deref().unwrap_or_default(),
                        card.card_type.id(), card.facet.as_ref().map_or("", |facet| facet.id()),
                        card.emphasis.map_or("", Emphasis::id), card.level_id().unwrap_or_default(),
                        card.form.map_or("", crate::math::MathForm::id), card.term_name.as_deref(),
                    )
                });
                let differs = current.as_str() != observed.as_str();
                drift.insert(coord_id, json!({
                    "lock_id": lock_id, "card_id": card_id, "observed_fp": observed,
                    "current_fp": current.as_str(), "differs": differs,
                    "reviewed": differs && reviewed.as_deref() == Some(current.as_str()),
                    "label": if differs { "Source differs from lock-time version" } else { "Source as at lock time" },
                }));
            }
        }

        let mut homes = TreeHomes::new();
        let mut portal_counts = BTreeMap::new();
        record_tree_home(&mut homes, snapshot, &tree.tree_id, &tree.public_key, tree.role, tree.workspace);
        let mut coordinate_cards = serde_json::Map::new();
        let mut coordinates = Vec::with_capacity(shape.order.len());
        for id in &shape.order {
            let row = &shape.by_id[id];
            let identity = identities.get(&row.card_id).context("Coordinate names an unknown Card")?;
            let is_filing = identity.filing_coord_id.as_deref() == Some(id.as_str());
            let mut station = json!({
                "coord_id": id, "coord": shape.coord[id], "card_id": row.card_id,
                "edge": row.edge.id(), "parent_coord_id": row.parent_coord_id, "slot": row.slot,
                "is_filing": is_filing,
                "origin": if is_filing { "native" } else { "mount" },
                "places": identity.places, "home_address": identity.last_address,
                "home_workspace": identity.owner_workspace,
            });
            if let Some(gloss) = &row.gloss {
                station["gloss"] = json!(gloss);
            }
            if let Some(handle) = identity.handle.as_deref()
                && handle != identity.last_address.as_str()
            {
                station["handle"] = json!(handle);
            }
            if identity.live {
                let card = snapshot.card_by_id(&row.card_id).context("Live Card is missing from the Snapshot")?;
                let home = snapshot.filing(card.row_id).context("Live Card's filing is missing from the Snapshot")?;
                record_tree_home(&mut homes, snapshot, &home.tree_id, &home.tree_key, home.role, home.workspace);
                station["status"] = json!("live");
                station["home_tree_id"] = json!(home.tree_id);
                if stations {
                    station["title"] = json!(snapshot.parsed[&card.address].title);
                    station["excerpt"] = json!(snapshot.gui_excerpt(card));
                    station["type"] = json!(card.card_type.id());
                    for (field, text) in [
                        ("facet", card.facet.as_ref().map(Facet::id)),
                        ("emphasis", card.emphasis.map(Emphasis::id)),
                        ("level", card.level_id()),
                        ("form", card.form.map(crate::math::MathForm::id)),
                    ] {
                        if let Some(text) = text {
                            station[field] = json!(text);
                        }
                    }
                } else if home.tree_id != tree.tree_id && !coordinate_cards.contains_key(&card.address) {
                    coordinate_cards.insert(card.address.clone(), snapshot.summary_for_gui_tree(card));
                }
                station["can_style_card"] = json!(ACCESS.can_write(card.workspace));
                station["can_edit_card"] = json!(ACCESS.can_write(card.workspace)
                    && !snapshot.locked(card.row_id)
                    && !locked_roots.contains(&crate::tree_root_address(&home.tree_key)));
                if identity.filing_is_root && row.edge != EdgeKind::Root {
                    let cards = match portal_counts.entry(home.tree_id.as_str()) {
                        std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            let count = if stations {
                                read.prepare_cached(
                                    "SELECT COUNT(*) FROM coordinates f
                                     JOIN card_identity i ON i.filing_coord_id = f.coord_id AND i.status = 'live'
                                     WHERE f.tree_id = ?1",
                                )?.query_row([&home.tree_id], |row| row.get(0))?
                            } else {
                                let host = crate::coord::tree_by_id(read, &home.tree_id)?
                                    .context("Portal Home tree is missing")?;
                                crate::read::gui_tree_count(read, &host)?
                            };
                            *entry.insert(count)
                        }
                    };
                    station["portal"] = json!({
                        "tree": home.tree_key, "role": home.role.id(),
                        "cards": cards,
                    });
                }
            } else {
                station["status"] = json!("missing");
                station["title"] = json!(identity.last_title);
                if stations {
                    station["excerpt"] = json!("");
                    station["type"] = Value::Null;
                }
                station["home_tree_id"] = Value::Null;
                station["home_role"] = json!(TreeRole::of_address(&identity.last_address).id());
                station["can_edit_card"] = json!(false);
                station["can_style_card"] = json!(false);
            }
            if let Some(state) = drift.remove(id) {
                station["drift"] = state;
            }
            coordinates.push(station);
        }
        Ok(GuiCoordinateRows { coordinates, coordinate_cards, homes })
    }

    fn edges_for_gui(conn: &rusqlite::Connection, tree_id: &str) -> Result<Vec<Value>> {
        Ok(crate::connection::edges_of_tree(conn, tree_id)?
            .into_iter()
            .map(|edge| json!({
                "connection_id": edge.connection_id, "from_coord_id": edge.from, "to_coord_id": edge.to,
                "direction": if edge.directed { "directed" } else { "neutral" },
                "relation_label": edge.label, "relation_kind": edge.kind, "note": edge.note,
            }))
            .collect())
    }

    /// Serialize the Map payload from the scoped read transaction.
    fn tree_raw(
        read: &rusqlite::Connection,
        snapshot: &Snapshot,
        tree: &str,
        inbound: Option<&BTreeMap<String, usize>>,
    ) -> std::result::Result<String, ApiError> {
        let root = crate::tree_root_address(tree);
        let Some(root_card) = snapshot.by_address.get(&root) else {
            return Err(ApiError::new(format!("tree `{tree}` does not exist")));
        };
        let MapCoordinates {
            tree: record, attached_to, mut homes, can_edit_coordinate, coordinates,
            mut coordinate_cards, connections, elsewhere, crossings,
        } = Self::map_coordinates(read, snapshot, tree)?;
        let filing_tree = snapshot.filing_tree(root_card);
        let mut cards = String::from("[");
        for (position, &index) in snapshot.cards_by_tree(filing_tree).iter().enumerate() {
            if position > 0 {
                cards.push(',');
            }
            let card = &snapshot.cards[index];
            let mut value = snapshot.summary_for_gui_tree(card);
            if let Some(inbound) = inbound {
                value["inbound"] = json!(inbound.get(&card.address).copied().unwrap_or_default());
            }
            cards.push_str(&value.to_string());
        }
        cards.push(']');
        if let Some(inbound) = inbound
            && let Some(cards) = coordinate_cards.as_object_mut()
        {
            for (at, value) in cards {
                value["inbound"] = json!(inbound.get(at).copied().unwrap_or_default());
            }
        }
        let role = record.as_ref().map(|tree| tree.role.id())
            .unwrap_or(if root_card.is_lit { "literature" } else { "topic" });
        let home = snapshot.filing(root_card.row_id);
        for &index in snapshot.cards_by_tree(filing_tree) {
            if let Some(home) = snapshot.filing(snapshot.cards[index].row_id) {
                record_tree_home(&mut homes, snapshot, &home.tree_id, &home.tree_key, home.role, home.workspace);
            }
        }
        let mut head = json!({
            "tree": tree,
            "root": root,
            "workspace": root_card.workspace.id(),
            "kind": role,
            "role": role,
            "tree_id": home.map(|home| &home.tree_id),
            "hue": home.map(|home| snapshot.tree_hue(&home.tree_id, home.role)),
            "can_style_tree": home.is_some_and(|home| ACCESS.can_write(home.workspace)),
            "homes": homes,
            "can_edit_coordinate": can_edit_coordinate,
            "title": snapshot.title(&root),
        });
        if let Some(tree) = record.filter(|tree| tree.role == crate::coord::TreeRole::Connection) {
            head["attached_tree_id"] = json!(tree.attached_tree_id);
            head["attached_to"] = json!(attached_to);
            head["subtree_num"] = json!(tree.subtree_num);
        }
        let head = head.to_string();
        // Foreign placements and Crossings come from the same read view as the Map's Cards.
        // The cache adds the opening brace and revision envelope.
        Ok(format!(
            "{},\"elsewhere\":{elsewhere},\"crossings\":{crossings},\"cards\":{cards},\"coordinates\":{coordinates},\"coordinate_cards\":{coordinate_cards},\"connections\":{connections}}}",
            &head[1..head.len() - 1]
        ))
    }

    /// The Map needs the structure of every Coordinate and summaries for Cards filed outside it.
    /// Read the shape once and reuse the Snapshot's summaries for the Cards already in this tree.
    fn map_coordinates(
        conn: &rusqlite::Connection,
        snapshot: &Snapshot,
        tree: &str,
    ) -> Result<MapCoordinates> {
        if !crate::coord::installed(conn) {
            return Ok(MapCoordinates {
                tree: None,
                attached_to: None,
                homes: TreeHomes::new(),
                can_edit_coordinate: false,
                coordinates: json!([]),
                coordinate_cards: json!({}),
                connections: json!([]),
                elsewhere: json!({}),
                crossings: json!({}),
            });
        }
        let tree = crate::coord::resolve_any_tree(conn, tree)?;
        let attached_to = tree.attached_tree_id.as_deref()
            .map(|id| crate::coord::tree_by_id(conn, id))
            .transpose()?
            .flatten()
            .map(|parent| parent.public_key);
        let shape = crate::coord::load_tree_shape(conn, &tree)?;
        let locked = crate::coord_lock::host_locked(conn, &tree.tree_id)?;
        let can_edit_coordinate = ACCESS.can_write(tree.workspace) && !locked;
        let GuiCoordinateRows { coordinates, coordinate_cards, homes } =
            Self::coordinate_rows_for_gui(conn, snapshot, &shape, locked, false)?;
        let connections = Self::edges_for_gui(conn, &tree.tree_id)?;
        let (elsewhere, crossings) = crate::connection::tree_coordinates_for_gui(conn, &shape)?;
        Ok(MapCoordinates {
            tree: Some(tree),
            attached_to,
            homes,
            can_edit_coordinate,
            coordinates: json!(coordinates),
            coordinate_cards: Value::Object(coordinate_cards),
            connections: json!(connections),
            elsewhere,
            crossings,
        })
    }

    fn graph(&self) -> ApiResult {
        let snapshot = self.snapshot()?;
        serde_json::from_str(snapshot.summaries().graph())
            .map_err(|error| ApiError::new(error.to_string()))
    }

    /// Every coordinate of up to 200 Cards (`ats`, comma-separated addresses), for the card views
    /// that stamp a Card outside the open tree. A target without a live Card has no Places.
    fn places(&self, query: &BTreeMap<String, String>) -> ApiResult {
        const MAX_TARGETS: usize = 200;
        let targets: Vec<&str> = query
            .get("ats")
            .ok_or_else(|| ApiError::new("missing `ats` parameter"))?
            .split(',')
            .filter(|at| !at.is_empty())
            .take(MAX_TARGETS + 1)
            .collect();
        if targets.len() > MAX_TARGETS {
            return Err(ApiError::new(format!("`ats` accepts up to {MAX_TARGETS} targets")));
        }
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let stamp = crate::link_index::read_stamp(&tx)?;
        let styles = card_style::read_archive_styles(&tx)?;
        let mut places = serde_json::Map::new();
        let mut dictionary = serde_json::Map::new();
        for at in targets {
            let target = crate::read::resolve_card_identity_first(&tx, at)?;
            let rows = match target.live().and_then(|(card, _)| card.card_id.as_deref()) {
                Some(card_id) => crate::connection::card_places_lightweight_with_styles(
                    &tx, ACCESS, card_id, &styles,
                )?,
                None => Vec::new(),
            };
            for row in &rows {
                styles.collect_styles(&mut dictionary, row);
            }
            places.insert(at.to_string(), json!(rows));
        }
        tx.commit()?;
        Ok(json!({ "archive_revision": stamp.revision, "places": places, "styles": dictionary }))
    }

    fn resolve(&self, query: &BTreeMap<String, String>) -> ApiResult {
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let stamp = crate::link_index::read_stamp(&tx)?;
        let content_revision = stamp.content_revision_saturating();
        let result = if let Some(batch) = query.get("ats") {
            const MAX_TARGETS: usize = 400;
            let targets: Vec<_> = batch
                .split(',')
                .filter(|at| !at.is_empty())
                .take(MAX_TARGETS + 1)
                .collect();
            if targets.len() > MAX_TARGETS {
                return Err(ApiError::new(format!("`ats` accepts up to {MAX_TARGETS} targets")));
            }
            let mut live = BTreeMap::new();
            let mut resolved = serde_json::Map::new();
            for at in targets {
                let target = crate::read::resolve(&tx, at)?;
                if let Some((card, _)) = target.live() {
                    live.insert(at.to_string(), card.clone());
                } else {
                    resolved.insert(at.to_string(), Value::Null);
                }
            }
            let archive_revision = stamp.revision;
            let styles = card_style::read_archive_styles(&tx)?;
            let (summaries, styles) = crate::read::gui_resolved_summaries(&tx, &live, stamp, styles)?;
            resolved.extend(summaries);
            json!({ "resolved": resolved, "styles": styles,
                "archive_revision": archive_revision, "content_revision": content_revision })
        } else {
            let target = query.get("at").ok_or_else(|| ApiError::new("missing `at` parameter"))?;
            let with_summary = query.get("summary").is_some_and(|value| value == "1");
            Self::resolve_one(&tx, target, with_summary, stamp)?
        };
        tx.commit()?;
        Ok(result)
    }

    fn resolve_one(conn: &Connection, target: &str, with_summary: bool, stamp: ArchiveStamp) -> ApiResult {
        use crate::read::ReadTarget;
        let content_revision = stamp.content_revision_saturating();
        let resolved = crate::read::resolve(conn, target)?;
        if target.starts_with("place:") {
            let coord_id = match &resolved {
                ReadTarget::MissingCoord { coord_id, .. } => Some(coord_id.as_str()),
                other => other.live().and_then(|(_, coord_id)| coord_id),
            };
            if let Some(coord_id) = coord_id {
                let row = crate::coord::coordinate(conn, coord_id)?.context("Coordinate is missing")?;
                let host = crate::coord::tree_by_id(conn, &row.tree_id)?
                    .context("Coordinate's Tree is missing")?;
                let address = resolved.live().map(|(card, _)| card.address.as_str());
                return Ok(json!({
                    "exists": true, "coord_id": row.coord_id, "card_id": row.card_id,
                    "host_tree": host.handle(), "host_tree_id": host.tree_id, "host_role": host.role.id(),
                    "status": if address.is_some() { "live" } else { "missing" },
                    "address": address, "archive_revision": stamp.revision, "content_revision": content_revision,
                }));
            }
            return Ok(json!({
                "exists": false, "address": target, "ancestor": null,
                "archive_revision": stamp.revision, "content_revision": content_revision,
            }));
        }
        if let Some((live, coord_id)) = resolved.live() {
            let card = crate::load_card(conn, &live.address)?;
            let parsed = crate::parse_card_text(&card.text)?;
            let summary = if with_summary {
                let styles = card_style::read_archive_styles(conn)?;
                let addresses = BTreeMap::from([(target.to_string(), live.clone())]);
                let (mut summaries, _) = crate::read::gui_resolved_summaries(conn, &addresses, stamp, styles)?;
                summaries.remove(target)
            } else {
                None
            };
            let mut value = json!({
                "exists": true, "address": card.address, "workspace": card.workspace.id(),
                "title": parsed.title, "kind": ops::kind(&card), "tree": live.tree,
                "summary": summary, "content_revision": content_revision,
            });
            if let Some(coord_id) = coord_id {
                value["coord_id"] = json!(coord_id);
            }
            return Ok(value);
        }
        if let ReadTarget::MissingCoord { coord_id, .. } = &resolved {
            return Ok(json!({
                "exists": true, "address": target, "coord_id": coord_id,
                "content_revision": content_revision,
            }));
        }
        if crate::coord::is_coordinate(target)
            || (target.contains('/') && crate::coord::is_handle(crate::tree_id(target)))
        {
            return Err(ApiError::new(format!("Coordinate {target} does not exist")));
        }
        let mut ancestor = crate::parent_location(target);
        while let Some(at) = ancestor.as_deref() {
            if crate::coord::canonical(conn, at)?.is_some() {
                break;
            }
            ancestor = crate::parent_location(at);
        }
        Ok(json!({
            "exists": false, "address": target, "ancestor": ancestor,
            "content_revision": content_revision,
        }))
    }

    fn sky(&self) -> ApiResult {
        serde_json::from_str(&self.sky_raw()?).map_err(|error| ApiError::new(error.to_string()))
    }

    fn sky_dispatch_stamp(&self) -> Result<Option<HeavyReadStamp>, ApiError> {
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let read = self.snapshots.gui_reads.observe(&self.root, &tx)?;
        tx.commit()?;
        Ok(read.cacheable.then(|| HeavyReadStamp::Sky {
            key: read.content_generation(),
            revision: read.archive.revision,
        }))
    }

    fn sky_raw(&self) -> std::result::Result<String, ApiError> {
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let reads = &self.snapshots.gui_reads;
        let read = reads.observe(&self.root, &tx)?;
        let tail = self.sky_cache.get_or_build(reads, &read, || Self::sky_content_tail(&tx))?;
        tx.commit()?;
        let stamp = &read.archive;
        Ok(format!(
            "{{\"archive_revision\":{},\"content_revision\":{},\"appearance_writes\":{},{tail}",
            stamp.revision, stamp.content_revision_saturating(), stamp.appearance_writes,
        ))
    }

    #[cfg(test)]
    pub(crate) fn sky_cache_hits(&self) -> usize {
        self.sky_cache.lock().hits
    }

    fn sky_content_tail(conn: &Connection) -> Result<String> {
        use crate::coord::TreeRole;

        // Match Snapshot Card order (SQLite's binary address order). Titles and Link
        // occurrences are maintained by the writer, so this read never touches Card text.
        let mut stmt = conn.prepare_cached(
            "SELECT c.row_id, COALESCE(c.location, c.citation_key), c.card_title,
                    f.tree_id, i.card_id, f.parent_coord_id, f.edge
             FROM cards c
             JOIN card_identity i ON i.card_row = c.row_id AND i.status = 'live'
             JOIN coordinates f ON f.coord_id = i.filing_coord_id
             ORDER BY COALESCE(c.location, c.citation_key)",
        )?;
        let cards: Vec<_> = stmt.query_map([], |row| {
            let address: String = row.get(1)?;
            Ok(SkyCard {
                row_id: row.get(0)?,
                title: row.get::<_, Option<String>>(2)?.unwrap_or_else(|| address.clone()),
                address,
                tree_id: row.get(3)?,
                card_id: row.get(4)?,
                parent_coord_id: row.get(5)?,
                edge: row.get(6)?,
            })
        })?.collect::<rusqlite::Result<_>>()?;
        anyhow::ensure!(u32::try_from(cards.len()).is_ok(), "too many Cards for the Sky projection");
        let mut addresses = HashMap::with_capacity(cards.len());
        let mut rows = HashMap::with_capacity(cards.len());
        let mut counts = HashMap::new();
        for (index, card) in cards.iter().enumerate() {
            addresses.insert(card.address.as_str(), index as u32);
            rows.insert(card.row_id, index as u32);
            *counts.entry(card.tree_id.as_str()).or_insert(0usize) += 1;
        }
        let mut records: HashMap<_, _> = crate::coord::all_trees(conn)?.into_iter()
            .map(|tree| (tree.root_card_id.clone(), tree)).collect();
        let mut tree_indices = HashMap::with_capacity(records.len());
        let mut trees = Vec::with_capacity(records.len());
        for (index, root) in cards.iter().enumerate() {
            if let Some(tree) = records.remove(&root.card_id) {
                let count = counts.get(tree.tree_id.as_str())
                    .with_context(|| format!("filing tree `{}` has no Cards", tree.public_key))?;
                tree_indices.insert(tree.tree_id.clone(), (trees.len() as u32, index as u32, tree.role));
                trees.push(json!({
                    "tree": tree.public_key, "root": root.address,
                    "workspace": tree.workspace.id(), "kind": tree.role.id(),
                    "title": root.title, "count": count,
                }));
            }
        }

        let connection_parents = card_style::read_connection_coord_parents(conn)?;
        let edges = Self::sky_edges(conn, &addresses, cards.len())?;
        let mut tail = b"\"trees\":".to_vec();
        serde_json::to_writer(&mut tail, &trees)?;
        tail.extend_from_slice(b",\"nodes\":[");
        for (index, (card, edges)) in cards.iter().zip(edges).enumerate() {
            let &(tree, root, role) = tree_indices.get(&card.tree_id)
                .with_context(|| format!("filing tree of `{}` has no root", card.address))?;
            let (parent, edge) = if index as u32 == root {
                (None, "root")
            } else if role == TreeRole::Connection {
                // Walk through mounts until the nearest same-tree Filing ancestor.
                let mut parent = card.parent_coord_id.as_deref();
                let mut visited = HashSet::new();
                let mut filing = None;
                while let Some(coord_id) = parent {
                    if !visited.insert(coord_id) {
                        break;
                    }
                    let Some((next, tree_id, row)) = connection_parents.get(coord_id) else { break };
                    if *tree_id != card.tree_id {
                        break;
                    }
                    if let Some(row) = row {
                        filing = rows.get(row).copied();
                        break;
                    }
                    parent = next.as_deref();
                }
                (filing.or(Some(root)), card.edge.as_str())
            } else {
                let parent = crate::parent_location(&card.address)
                    .and_then(|parent| addresses.get(parent.as_str()).copied());
                let edge = if crate::valid_side_label(crate::last_segment(&card.address)) {
                    "side"
                } else {
                    "direct"
                };
                (parent, edge)
            };
            let ordinary: Vec<_> = edges.targets.into_iter()
                .filter_map(|(target, ordinary)| ordinary.then_some(target)).collect();
            if index > 0 {
                tail.push(b',');
            }
            serde_json::to_writer(&mut tail, &(
                tree, &card.address, parent.map_or(-1, i64::from), edge,
                edges.inbound, &card.title, ordinary, edges.terms,
            ))?;
        }
        tail.extend_from_slice(b"]}");
        Ok(String::from_utf8(tail)?)
    }

    fn sky_edges(conn: &Connection, addresses: &HashMap<&str, u32>, len: usize) -> Result<Vec<SkyEdges>> {
        let aliases = crate::coord::aliases(conn)?;
        let mut edges: Vec<_> = (0..len).map(|_| SkyEdges::default()).collect();
        let mut stmt = conn.prepare_cached("SELECT source, target, kind FROM links ORDER BY source, ord")?;
        let mut links = stmt.query([])?;
        let mut source = None;
        let mut seen = HashMap::<u32, (usize, bool)>::new();
        while let Some(row) = links.next()? {
            let Some(&from) = addresses.get(row.get_ref(0)?.as_str()?) else { continue };
            if source != Some(from) {
                seen.clear();
                source = Some(from);
            }
            let target = row.get_ref(1)?.as_str()?;
            let Some(&to) = addresses.get(target).or_else(|| {
                aliases.get(target).and_then(|address| addresses.get(address.as_str()))
            }) else { continue };
            let term = row.get_ref(2)? == rusqlite::types::ValueRef::Text(b"term");
            let from = from as usize;
            let (position, term_seen) = seen.entry(to).or_insert_with(|| {
                edges[to as usize].inbound += 1;
                let position = edges[from].targets.len();
                edges[from].targets.push((to, false));
                (position, false)
            });
            if term {
                if !*term_seen {
                    edges[from].terms.push(to);
                    *term_seen = true;
                }
            } else {
                edges[from].targets[*position].1 = true;
            }
        }
        Ok(edges)
    }

    /// The routes whose answers the server sends as cached JSON text, with `None` for other routes.
    fn raw_get(
        &self,
        path: &str,
        query: &BTreeMap<String, String>,
    ) -> Option<std::result::Result<String, ApiError>> {
        match path {
            "/api/graph" => Some(
                self.snapshot()
                    .map(|snapshot| snapshot.summaries().graph().to_string())
                    .map_err(ApiError::from),
            ),
            "/api/tree" => Some(self.tree_query_raw(query)),
            "/api/sky" => Some(self.sky_raw()),
            _ => None,
        }
    }

    /// The concept register's flattened entry view (`src/entry.rs`): the same reading the MCP
    /// `get_register` tool returns, from one coherent read, so both clients show one contract.
    /// `at` names one Card whose accepted terms the answer carries (`terms_at`, `terms`).
    fn register(&self, query: &BTreeMap<String, String>) -> ApiResult {
        let workspace = query
            .get("ws")
            .filter(|value| !value.is_empty() && *value != "all")
            .map(|value| crate::Workspace::parse(value))
            .transpose()?
            .ok_or_else(|| ApiError::new("missing `ws` parameter (human or agent)"))?;
        let number = |name: &str| -> Result<Option<u64>, ApiError> {
            match query.get(name) {
                None => Ok(None),
                Some(value) => value
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|_| ApiError::new(format!("`{name}` must be a whole number"))),
            }
        };
        let args = json!({
            "entry_offset": number("entry_offset")?,
            "entry_limit": number("entry_limit")?,
        });
        let entries = crate::entry::EntryArgs::from_args(&args).map_err(ApiError::from)?;
        let terms_for = query.get("at").filter(|value| !value.is_empty());
        Ok(crate::read::register(
            &self.root,
            workspace,
            &entries,
            terms_for.map(String::as_str),
        )?)
    }

    /// The unsaved Spread proposal of one question (§9.5, D226-D231; `/api/ask` in D279): the same
    /// retrieval function the MCP server's `ask_box` calls, from one coherent read, so both
    /// transports answer one question identically. Read-only: it writes no Card and no Spread.
    fn ask(&self, body: &Value) -> ApiResult {
        let args = crate::entry::AskArgs::from_args(body).map_err(ApiError::from)?;
        Ok(crate::read::ask(&self.root, &args)?)
    }

    /// The plan of the agent Hub Card that files a Spread (S17, #118; design §9.6, D235-D237):
    /// where the draft would be filed, at what level, the Markdown it opens with, every legal
    /// destination, and the precheck of that draft. Read-only: filing needs the separate Save.
    fn hub_draft(&self, body: &Value) -> ApiResult {
        let snapshot = self.snapshot()?;
        Ok(crate::hub::draft(&snapshot, body)?)
    }

    /// The draft precheck (§9.6, S17-AC04): the hub report's own rules run over a hub body that is
    /// not saved yet, so the desk can refuse a draft before it writes one. Read-only.
    fn hub_check(&self, body: &Value) -> ApiResult {
        let snapshot = self.snapshot()?;
        Ok(crate::hub::precheck(&snapshot, body)?)
    }

    /// The one distant Card of the Card the reader has open or holds (§10.2, D249-D256; `/api/distant`
    /// in D280): at most one candidate, the Cards already on the Table as exclusions, and one line of
    /// evidence. When the reader has selected a Bridge report, its validated current proposals are
    /// the first candidate source (§10.3, D257-D261; S20): the projection is read through the
    /// installed helper with a fixed argument vector, cached by report hash and archive revision,
    /// and reported as a small status even when it fails. Read-only: it writes no Card, Link, or
    /// viewing record, and it never applies a proposal.
    fn distant(&self, at: &str, table: Option<&str>, report: Option<&str>) -> ApiResult {
        let table = table
            .map(|list| {
                list.split(',')
                    .map(str::trim)
                    .filter(|at| !at.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let reads = &self.snapshots.gui_reads;
        let mut conn = open_gui_reader(&self.root)?;
        let mut report_answer = None;
        if let Some(selected) = report.map(str::trim).filter(|selected| !selected.is_empty()) {
            let tx = conn.transaction()?;
            let read = reads.observe(&self.root, &tx)?;
            tx.commit()?;
            let revision = format!("{}:{}:{}", read.archive.archive_id, read.reset_gen, read.archive.revision);
            // Report file I/O and helper dispatch happen between the two read transactions.
            let projection = self.projections.read(selected, at.trim(), &revision);
            report_answer = Some((selected, read, projection));
        }
        let tx = conn.transaction()?;
        if let Some((_, before, projection)) = &mut report_answer {
            let current = reads.observe(&self.root, &tx)?;
            if before.reset_gen != current.reset_gen || before.archive != current.archive {
                // The next report poll can request a projection of the new archive revision.
                *projection = Projection::pending(&projection.hash);
            }
        }
        let reports = report_answer.as_ref().map_or(&[][..], |(_, _, projection)| projection.candidates.as_slice());
        let mut value = crate::entry::distant_in_tx(&tx, at, &table, reports)?;
        tx.commit()?;
        if let Some((selected, _, projection)) = report_answer {
            value["report"] = projection.json(selected);
        }
        Ok(value)
    }

    /// One Card for the reader. `via` names the Model Card the reader came from: a part that model
    /// shares with others is shown as a member of it, not of its home model.
    /// `all_sides` asks for every Side successor (the reorder step); the reader gets the count and
    /// the first one only (#242), so a Cited list of 1,589 works does not travel with each read.
    fn card(&self, target: &str, via: Option<&str>, parts: CardParts) -> ApiResult {
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let result = self.card_in_tx(&tx, target, via, parts)?;
        tx.commit()?;
        Ok(result)
    }

    fn card_in_tx(&self, conn: &Connection, target: &str, via: Option<&str>, parts: CardParts) -> ApiResult {
        let read = self.snapshots.gui_reads.observe(&self.root, conn)?;
        let stamp = read.archive;
        let archive_id = stamp.archive_id.clone();
        let resolved = crate::read::resolve_card_identity_first(conn, target)?;
        let (live, _) = resolved.live()
            .ok_or_else(|| ApiError::new(format!("card `{target}` does not exist")))?;
        let card = crate::load_card(conn, &live.address)?;
        let card_id = live.card_id.as_deref().context("Card has no live identity")?;
        let parsed = crate::parse_card_text(&card.text)?;
        let styles = card_style::read_archive_styles(conn)?;
        let places = parts.places.then(|| {
            crate::connection::card_places_lightweight_with_styles(conn, ACCESS, card_id, &styles)
        }).transpose()?;
        let (place_hrefs, chart_targets) = markdown_destinations(conn, &parsed.body)?;
        let limit = if parts.all_inbound { usize::MAX } else { INBOUND_HEAD };
        let (snapshot, incoming, sides_count) = crate::read::gui_card_context(
            conn, live, card, &chart_targets, limit, parts.all_sides, via, stamp.revision,
        )?;
        let snapshot = snapshot.with_reloaded_styles(stamp, styles);
        let card = &snapshot.by_address[&live.address];
        let context = if crate::is_tree_root(card) { "tree-root" } else { "regular" };
        let (sides, _) = snapshot.sides_head_and_count(card, parts.all_sides);
        let inbound = incoming.all.iter().map(|at| snapshot.reference(at)).collect::<Vec<_>>();
        let reverse_links = incoming.ordinary.iter().map(|at| snapshot.reference(at)).collect::<Vec<_>>();
        let term_uses = incoming.terms.iter().map(|at| {
            let mut value = snapshot.reference(at);
            let links = LinkBody::for_rendering(&snapshot.parsed[at].body);
            let label = links.occurrences().iter().find(|link| {
                link.form == LinkForm::Term && snapshot.canonical(link.target) == live.address.as_str()
            }).and_then(|link| link.label).unwrap_or_default();
            value["label"] = json!(label);
            value
        }).collect::<Vec<_>>();
        let tree = snapshot.filing_tree(card);
        let mut value = json!({
            "address": card.address,
            "card_id": card_id,
            "archive_id": archive_id,
            "archive_revision": snapshot.revision(),
            "content_revision": snapshot.content_revision(),
            "reset_gen": read.reset_gen,
            "tree": tree,
            "workspace": card.workspace.id(),
            "can_style_card": ACCESS.can_write(card.workspace),
            "kind": ops::kind(card),
            "type": card.card_type.id(),
            "term": card.term_name,
            // The computed Term role and list, so the reader can name them quietly beside the
            // head and keep the generated use list a separate, countable list (S13, #156).
            "term_facts": snapshot.term_facts(&card.address)?,
            "facet": card.facet.as_ref().map(Facet::id),
            "emphasis": card.emphasis.map(Emphasis::id),
            "level": card.level_id(),
            "form": card.form.map(crate::math::MathForm::id),
            "model": snapshot.model_in(&card.address, via),
            "hubs": crate::hub::hubs_of(&snapshot, &card.address),
            "context": context,
            "title": parsed.title,
            "body": &*parsed.body,
            // The authored identity a Reply captures and re-checks before it saves (S18, #99).
            "authored_fingerprint": crate::card::authored_fingerprint(card)?,
            // The derived navigation role of an accepted restatement entry and the exact statement
            // fingerprint (§4.5, D086-D087): both computed from the authored text, stored nowhere.
            "restatement": crate::entry::is_restatement_entry(&parsed.body),
            "statement_fingerprint": crate::card::statement_fingerprint(&parsed.body),
            "html": render_card(&parsed.body, &snapshot, Target::Gui {
                charts: &self.charts, card_id: Some(card_id), place_hrefs: &place_hrefs,
            }),
            "bibtex": card.bibtex,
            "citation_key": card.citation_key,
            "parent": snapshot.nav(crate::parent_location(&card.address)),
            "direct": snapshot.nav(crate::direct_successor(&card.address).ok()),
            "sides": sides,
            "sides_count": sides_count,
            "inbound": inbound,
            "inbound_count": incoming.all_count,
            // The in-tree sources the Map draws arcs from, which it does for at most sixteen (#255).
            "inbound_near": incoming.near,
            // Ordinary Reverse links and Term uses are separate lists, as their generated sections
            // are (S11, #153; design 10.3). `inbound` keeps both for existing navigation.
            "reverse_links": reverse_links,
            "reverse_count": incoming.ordinary_count,
            "term_uses": term_uses,
            "term_use_count": incoming.term_count,
            "outbound": snapshot.outbound(&card.address),
        });
        snapshot.decorate_appearance(&mut value, card.row_id);
        let mut styles = serde_json::Map::new();
        snapshot.collect_styles(&mut styles, &value);
        value["can_style_tree"] = json!(snapshot.filing(card.row_id)
            .is_some_and(|home| ACCESS.can_write(home.workspace)));
        if let Some(literature_type) = snapshot.literature_type(card) {
            value["literature_type"] = json!(literature_type);
        }
        // The stored text is the writing desk's and the Stored Markdown fold's, asked for when
        // they open (#255): a root's generated Reverse links section alone can be 366 KB.
        if parts.text {
            value["text"] = json!(&*card.text);
        }
        if let Some(places) = places {
            for place in &places {
                snapshot.collect_styles(&mut styles, place);
            }
            value["places"] = json!(places);
        }
        value["styles"] = Value::Object(styles);
        // The Card's own Lock facts (R201-R204, S03-AC01): the reader learns here whether an active
        // Lock governs this Card and which Locked trees pin it. `writable` is the GUI's own Owner
        // access and no active Lock.
        snapshot.decorate(&mut value, card.row_id);
        value["writable"] = json!(snapshot.lock().writable_for(
            card.row_id,
            ACCESS,
            card.workspace,
        ));
        Ok(value)
    }

    /// Search hits for the tray: the existing plain lexical order (`All matches`), or the entry-first
    /// ranking shared with the MCP server's `search_cards mode: entry` (D198, D278). Either way the
    /// answer names the effective `mode`. An empty query stays the existing listing: it is plain,
    /// whatever mode was asked for.
    fn search(
        &self,
        query: &str,
        workspace: Option<&str>,
        card_type: Option<&str>,
        mode: Option<&str>,
    ) -> ApiResult {
        let workspace = workspace
            .filter(|value| !value.is_empty() && *value != "all")
            .map(crate::Workspace::parse)
            .transpose()?;
        let card_type = card_type
            .filter(|value| !value.is_empty() && *value != "all")
            .map(crate::CardType::parse)
            .transpose()?;
        let mode = match mode.filter(|value| !value.is_empty()) {
            None => crate::entry::Mode::Plain,
            Some(value) => crate::entry::Mode::parse(value)?,
        };
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let reads = &self.snapshots.gui_reads;
        let read = reads.observe(&self.root, &tx)?;
        let archive_id = &read.archive.archive_id;
        let current = |generation: &ReadGeneration| {
            generation.can_publish(&read) && generation.last.as_ref().is_some_and(|(latest, _)| {
                latest.content_revision_saturating() == read.archive.content_revision_saturating()
            })
        };
        // Clone the Arc-backed shard map so concurrent searches keep warm shards and errors never drop them.
        let mut cache = {
            let generation = reads.generation();
            if current(&generation) {
                reads.search.lock().unwrap_or_else(|poison| poison.into_inner()).clone()
            } else {
                ops::SearchCache::new()
            }
        };
        let value = if mode == crate::entry::Mode::Entry && !query.trim().is_empty() {
            crate::entry::search_cached_in_tx(
                &tx,
                &mut cache,
                archive_id,
                read.reset_gen,
                &crate::entry::SearchArgs {
                    query: query.to_string(),
                    workspace,
                    card_type,
                    form: None,
                    limit: SEARCH_LIMIT,
                },
            )?
        } else {
            cache.find_filtered_in_tx(
                &tx, archive_id, read.reset_gen, query, workspace, card_type, SEARCH_LIMIT,
            )?
        };
        tx.commit()?;
        let generation = reads.generation();
        if current(&generation) {
            let mut shared = reads.search.lock().unwrap_or_else(|poison| poison.into_inner());
            std::mem::swap(&mut *shared, &mut cache);
        }
        Ok(value)
    }

    /// An artifact's verified availability and provenance.
    fn artifact(&self, digest: &str) -> ApiResult {
        use crate::artifact::ArtifactStatus;

        let (status, info, bytes) = crate::artifact::inspect_stored(&self.root, digest);
        let status_str = match status {
            ArtifactStatus::Present => "present",
            ArtifactStatus::Missing => "missing",
            ArtifactStatus::Corrupt => "corrupt",
        };
        let source = crate::artifact::source(&self.root, digest);
        // Its place in the document it came from, which the reading page marks by file stem.
        let in_document = source.as_ref().and_then(|source| {
            let file_id = source["file_id"].as_u64()?;
            let path = source["path"].as_str()?;
            Some(format!(
                "/scholar/file/{file_id}#{}",
                document::figure_anchor(path)
            ))
        });
        Ok(json!({
            "sha256": digest,
            "held": status == ArtifactStatus::Present,
            "status": status_str,
            "media_type": info.map(|i| i.media_type),
            "bytes": bytes,
            "width": info.and_then(|i| i.width),
            "height": info.and_then(|i| i.height),
            "source": source,
            "in_document": in_document,
        }))
    }

    fn upload_artifact(&self, bytes: &[u8]) -> ApiResult {
        use crate::artifact::{self, ValidationError};

        let stored = artifact::store_validated(
            &self.root, bytes, &artifact::local_source(), artifact::MAX_UPLOAD_BYTES,
        ).map_err(|error| {
            let (status, code) = match error.downcast_ref::<ValidationError>() {
                Some(ValidationError::TooLarge { .. }) => (413, "image_too_large"),
                Some(ValidationError::Unsupported(_)) => (415, "unsupported_image"),
                Some(ValidationError::Invalid(_)) => (422, "invalid_image"),
                None => return ApiError { status: 500, ..ApiError::new(format!("{error:#}")) },
            };
            ApiError::coded(status, code, error.to_string())
        })?;
        let markdown = artifact::figure_markdown("", &stored.sha256)?;
        Ok(json!({
            "sha256": stored.sha256,
            "address": format!("artifact:{}", stored.sha256),
            "media_type": stored.media_type,
            "bytes": stored.bytes,
            "width": stored.width,
            "height": stored.height,
            "deduplicated": stored.deduplicated,
            "markdown": markdown,
        }))
    }

    /// Works in the Scholar Archive with Markdown documents, whose figures a Card can show.
    fn scholar_works(&self, query: &str) -> ApiResult {
        let mut bridge = crate::scholar::Bridge::connect()?;
        let rows = bridge.sql(
            "SELECT w.id, w.title, w.year, w.authors, w.doi FROM works w \
             WHERE w.id IN (SELECT work_id FROM work_files WHERE kind='markdown' AND work_id IS NOT NULL) \
             AND (?1 = '' OR instr(lower(w.title), lower(?1)) > 0 OR instr(lower(coalesce(w.authors,'')), lower(?1)) > 0) \
             ORDER BY w.year DESC, w.title LIMIT 40",
            &json!([query.trim()]),
            40,
            "archive",
        )?;
        let works = rows["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| json!({ "work_id": row[0], "title": row[1], "year": row[2], "authors": row[3], "doi": row[4] }))
            .collect::<Vec<_>>();
        Ok(json!({ "works": works }))
    }

    fn scholar_artifacts(&self, work_id: &str) -> ApiResult {
        let work_id = work_id
            .parse::<u64>()
            .map_err(|_| ApiError::new("work_id must be a number"))?;
        let mut bridge = crate::scholar::Bridge::connect()?;
        Ok(bridge.call("list_work_artifacts", &json!({ "work_id": work_id }))?)
    }

    /// A Work's PDF and Markdown documents, each with the Document link that opens it from a
    /// Card. Like its figures, only the documents the Work shows are listed when it shows any:
    /// raw OCR copies beside them would read as duplicates.
    fn scholar_files(&self, work_id: &str) -> ApiResult {
        let work_id = work_id
            .parse::<u64>()
            .map_err(|_| ApiError::new("work_id must be a number"))?;
        let mut bridge = crate::scholar::Bridge::connect()?;
        let rows = bridge.sql(
            "SELECT id, relative_path, kind, size_bytes, shown, chinese_bilingual FROM work_files \
             WHERE work_id = ?1 AND availability = 'present' AND kind IN ('pdf', 'markdown') \
             ORDER BY shown DESC, kind DESC, chinese_bilingual DESC, id",
            &json!([work_id]),
            50,
            "archive",
        )?;
        let files = rows["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                let path = row[1].as_str().unwrap_or_default();
                let name = path.rsplit('/').next().unwrap_or(path);
                let file_id = row[0].as_u64().unwrap_or(0);
                json!({
                    "file_id": file_id, "name": name, "path": path, "kind": row[2], "bytes": row[3],
                    "shown": row[4] == 1, "bilingual": row[5] == 1,
                    "markdown": crate::scholar::document_markdown(name, file_id),
                })
            })
            .collect::<Vec<_>>();
        let shows_any = files.iter().any(|file| file["shown"] == true);
        let files = files
            .into_iter()
            .filter(|file| !shows_any || file["shown"] == true)
            .collect::<Vec<_>>();
        Ok(json!({ "files": files }))
    }

    fn artifact_target(body: &Value) -> std::result::Result<(u64, String), ApiError> {
        let file_id = body
            .get("file_id")
            .and_then(Value::as_u64)
            .ok_or_else(|| ApiError::new("missing `file_id`"))?;
        Ok((file_id, str_field(body, "path")?))
    }

    /// A figure to look at before choosing it; nothing is kept.
    fn scholar_preview(&self, body: &Value) -> ApiResult {
        let (file_id, path) = Self::artifact_target(body)?;
        let mut bridge = crate::scholar::Bridge::connect()?;
        let (bytes, _) = bridge.artifact(file_id, &path)?;
        let media_type = crate::artifact::sniff(&bytes)
            .map(|(_, media_type)| media_type)
            .ok_or_else(|| ApiError::new("the artifact is not an image"))?;
        Ok(json!({ "data_url": format!("data:{media_type};base64,{}", base64(&bytes)) }))
    }

    /// Keep a figure in this archive and return the Markdown that shows it.
    fn scholar_keep(&self, body: &Value) -> ApiResult {
        let (file_id, path) = Self::artifact_target(body)?;
        let caption = body.get("caption").and_then(Value::as_str);
        let mut bridge = crate::scholar::Bridge::connect()?;
        Ok(crate::scholar::keep_artifact(
            &mut bridge,
            &self.root,
            file_id,
            &path,
            caption,
        )?)
    }

    fn refresh_broken(&self) {
        let Some(heavy) = HEAVY_READS.with(|lane| lane.borrow().clone()) else {
            return;
        };
        let pending = &self.snapshots.gui_reads.broken.pending;
        if !pending.swap(true, Ordering::AcqRel)
            && heavy.sender.try_send(HeavyJob::RefreshBroken).is_err()
        {
            pending.store(false, Ordering::Release);
        }
    }

    fn broken(&self) -> ApiResult {
        let reads = &self.snapshots.gui_reads;
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let read = reads.observe(&self.root, &tx)?;
        let key = read.content_generation();
        let hit = if read.cacheable {
            reads.broken.current.lock().unwrap_or_else(|poison| poison.into_inner()).as_ref()
                .filter(|(cached, _)| *cached == key)
                .map(|(_, value)| Arc::clone(value))
        } else {
            None
        };
        if let Some(value) = hit {
            tx.commit()?;
            return Ok((*value).clone());
        }
        let mut value = crate::read::broken_in_tx(&tx, None)?;
        tx.commit()?;
        value["broken_count"] = json!(value["broken"].as_array().map_or(0, Vec::len));
        value["broken_as_of"] = json!(key.content_revision);
        if read.cacheable {
            let payload = Arc::new(value.clone());
            let generation = reads.generation();
            if generation.can_publish(&read) {
                let mut cache = reads.broken.current.lock().unwrap_or_else(|poison| poison.into_inner());
                if cache.as_ref().is_none_or(|(previous, _)| {
                    previous.reset_gen < key.reset_gen || previous.content_revision <= key.content_revision
                }) {
                    *cache = Some((key, payload));
                }
            }
        }
        Ok(value)
    }

    fn render_preview(&self, body: &str, snapshot: &Snapshot, card_id: Option<&str>) -> Result<String> {
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let (place_hrefs, _) = markdown_destinations(&tx, body)?;
        tx.commit()?;
        Ok(render_card(body, snapshot, Target::Gui {
            charts: &self.charts,
            card_id,
            place_hrefs: &place_hrefs,
        }))
    }

    #[cfg(test)]
    fn render_body(&self, body: &str, snapshot: &Snapshot, card_id: Option<&str>) -> String {
        self.render_preview(body, snapshot, card_id).unwrap()
    }

    fn render(&self, body: &Value) -> ApiResult {
        let text = str_field(body, "text")?;
        let literature = body
            .get("literature")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let snapshot = self.snapshot()?;
        let parsed = if literature {
            crate::parse_literature_edit_text(&text)
        } else {
            crate::parse_card_text(&text)
        };
        Ok(match parsed {
            Ok(parsed) => {
                let issue = LinkBody::parse(&parsed.body)
                    .err()
                    .map(|error| error.to_string());
                json!({
                    "title": parsed.title,
                    "html": self.render_preview(&parsed.body, &snapshot, None)?,
                    "error": issue,
                })
            }
            Err(error) => json!({
                "title": "",
                "html": self.render_preview(&text, &snapshot, None)?,
                "error": error.to_string(),
            }),
        })
    }

    fn create(&self, body: &Value) -> ApiResult {
        let kind = str_field(body, "kind")?;
        let text = str_field(body, "text")?;
        crate::artifact::require_present(&self.root, &text)?;
        let parsed = crate::parse_card_text(&text)?;
        crate::artifact::refuse_new_title_artifact_images(None, &parsed.title)?;
        let part = crate::model::Part::from_args(
            facet_field(body)?.flatten(),
            emphasis_field(body)?.flatten(),
        )?;
        let card_type = match (type_field(body)?, &part) {
            (Some(card_type), Some(_)) if card_type != CardType::Model => {
                return Err(ApiError::new(
                    "only Model Cards can have a Model facet".to_string(),
                ));
            }
            (_, Some(_)) => CardType::Model,
            (card_type, None) => card_type.unwrap_or_default(),
        };
        let (level, hub_level) = ops::parse_level_arg(body.get("level"))?;
        let (level, hub_level) = (level.flatten(), hub_level.flatten());
        if level.is_some() && (card_type != CardType::Model || part.is_some()) {
            return Err(ApiError::new(crate::model::LEVEL_NEEDS_MODEL_CARD.to_string()));
        }
        if hub_level.is_some() && card_type != CardType::Hub {
            return Err(ApiError::new(crate::hub::LEVEL_NEEDS_HUB_CARD.to_string()));
        }
        let form = form_field(body)?.flatten();
        if form.is_some() && (card_type != CardType::Model || part.is_some()) {
            return Err(ApiError::new(crate::math::FORM_NEEDS_MODEL_CARD.to_string()));
        }
        crate::gate::validate_level_and_form(level, form)?;
        let term = term_for_type(body, card_type)?;
        let meta = crate::CreateMeta {
            card_type,
            part,
            level,
            hub_level,
            form,
            term,
        };
        let (location, accepted) = match kind.as_str() {
            "topic" if card_type != CardType::Idea => {
                return Err(ApiError::new(
                    "only Regular Cards can be Event, Finding, Model, Hub, Term, or Cited Cards".to_string(),
                ));
            }
            "topic" => ops::create_topic(&self.root, ACCESS, workspace_field(body)?, &text)?,
            "direct" | "side" => {
                let successor = if kind == "direct" {
                    ops::Successor::Direct
                } else {
                    ops::Successor::Side
                };
                let at = str_field(body, "at")?;
                ops::create_successor_with_meta(&self.root, ACCESS, successor, &at, &meta, &text)?
            }
            other => return Err(ApiError::new(format!("unknown card kind `{other}`"))),
        };
        Ok(accepted.value(&location))
    }

    fn literature_check(&self, body: &Value) -> ApiResult {
        let bibtex = str_field(body, "bibtex")?;
        let metadata = crate::literature::parse_metadata(&bibtex)?;
        let conn = crate::open_existing_db(&self.root)?;
        let exists = crate::citation_key_exists_case_insensitive(&conn, &metadata.citation_key)?;
        Ok(json!({
            "citation_key": metadata.citation_key,
            "title": metadata.title,
            "exists": exists,
        }))
    }

    fn create_literature(&self, body: &Value) -> ApiResult {
        let text = str_field(body, "text")?;
        let bibtex = str_field(body, "bibtex")?;
        let metadata = crate::literature::parse_metadata(&bibtex)?;
        let parsed = crate::parse_literature_edit_text(&text)?;
        let composed = crate::compose_card_text(&metadata.title, &parsed.body, "");
        crate::artifact::require_present(&self.root, &composed)?;
        crate::artifact::refuse_new_title_artifact_images(None, &metadata.title)?;
        let (address, accepted) = ops::create_literature(
            &self.root,
            ACCESS,
            workspace_field(body)?,
            &bibtex,
            &text,
        )?;
        Ok(accepted.value(&address))
    }

    fn set_literature_type(&self, body: &Value) -> ApiResult {
        let literature_type = str_field(body, "literature_type")?;
        Ok(ops::set_literature_type(
            &self.root,
            ACCESS,
            &str_field(body, "at")?,
            crate::literature::LiteratureType::parse(&literature_type)?,
        )?)
    }

    /// Save a Card's text, its type, facet, emphasis, and level, or both.
    fn edit(&self, body: &Value) -> ApiResult {
        let (level, hub_level) = ops::parse_level_arg(body.get("level"))?;
        let change = TypeChange {
            card_type: type_field(body)?,
            facet: facet_field(body)?,
            emphasis: emphasis_field(body)?,
            level,
            hub_level,
            form: form_field(body)?,
            term: term_field(body)?,
        };
        let text = if change.is_empty() {
            Some(str_field(body, "text")?)
        } else {
            body.get("text").and_then(Value::as_str).map(str::to_string)
        };
        let (address, accepted) = ops::edit(
            &self.root,
            ACCESS,
            &str_field(body, "at")?,
            text.as_deref(),
            change,
            base_field(body),
        )?;
        Ok(accepted.value(&address))
    }

    fn edit_card_image(&self, body: &Value) -> ApiResult {
        use ops::{CardImageAction, CardImageRequest};

        let string = |name: &str| {
            body[name].as_str()
                .ok_or_else(|| ApiError::invalid_request(format!("`{name}` must be a string")))
        };
        let nonempty = |name: &str| {
            let value = string(name)?;
            if value.trim().is_empty() {
                return Err(ApiError::invalid_request(format!("`{name}` must not be empty")));
            }
            Ok(value.to_string())
        };
        let coord_id = match body.get("coord_id") {
            None | Some(Value::Null) => None,
            Some(_) => Some(string("coord_id")?.to_string()),
        };
        let image = body["image"].as_object()
            .ok_or_else(|| ApiError::invalid_request("`image` must be an object"))?;
        let image_index = image.get("index").and_then(Value::as_u64)
            .and_then(|index| u32::try_from(index).ok())
            .ok_or_else(|| ApiError::invalid_request("`image.index` must be a u32"))?;
        let image_sha256 = image.get("sha256").and_then(Value::as_str)
            .ok_or_else(|| ApiError::invalid_request("`image.sha256` must be a string"))?;
        let action = match string("action")? {
            "caption" => CardImageAction::Caption(string("caption")?.to_string()),
            "replace" => CardImageAction::Replace(string("replacement_sha256")?.to_string()),
            "remove" => CardImageAction::Remove,
            _ => return Err(ApiError::invalid_request("`action` must be caption, replace, or remove")),
        };
        let req = CardImageRequest {
            card_id: nonempty("card_id")?,
            coord_id,
            base_fingerprint: nonempty("base_fingerprint")?,
            image_index,
            image_sha256: image_sha256.to_string(),
            action,
        };
        ops::edit_card_image(&self.root, ACCESS, req).map_err(ApiError::card_image)
    }

    fn edit_metadata(&self, body: &Value) -> ApiResult {
        Ok(ops::edit_metadata(
            &self.root,
            ACCESS,
            &str_field(body, "at")?,
            &str_field(body, "bibtex")?,
            base_field(body),
            confirm_field(body),
        )?
        .into_value())
    }

    fn delete(&self, body: &Value) -> ApiResult {
        // The plan answer carries `plan_hash`; the page passes it back with the confirmation, so a
        // tree that grew after the preview is never deleted on the old word.
        Ok(ops::delete_reviewed(
            &self.root,
            ACCESS,
            &str_field(body, "at")?,
            body.get("into").and_then(Value::as_str),
            confirm_field(body),
            optional_plan_hash(body)?,
        )?
        .into_value())
    }

    /// The Spreads kept for the Table.
    fn spreads(&self) -> ApiResult {
        let conn = crate::open_existing_db(&self.root)?;
        Ok(crate::spread::load(&conn)?)
    }

    /// Replace the Spreads kept for the Table; they change no Card.
    fn save_spreads(&self, body: &Value) -> ApiResult {
        use crate::spread::{SaveOutcome, SaveSpreads};
        let field = |key: &str| {
            body.get(key)
                .cloned()
                .ok_or_else(|| ApiError::new(format!("missing `{key}` field")))
        };
        let save = SaveSpreads { base: field("base")?, doc: field("doc")? };
        let mut conn = crate::open_db(&self.root)?;
        match crate::spread::compare_and_save(&mut conn, save)? {
            SaveOutcome::Saved(doc) => Ok(doc),
            SaveOutcome::Conflict(current) => Err(ApiError {
                spread_current: Some(current),
                ..ApiError::new("spreads changed concurrently; reload or merge against current")
            }),
        }
    }

    /// Reply to an agent Card with one human Card (S18, #99). Owner-only, like every GUI write, and
    /// there is no MCP route that writes a human Card. A refusal is a 200 answer that says why, so
    /// the reader keeps the draft and sees the fresh context.
    fn reply(&self, body: &Value) -> ApiResult {
        let outcome = crate::reply::write(
            &self.root,
            &crate::reply::Request {
                target: &str_field(body, "at")?,
                target_card_id: &str_field(body, "card_id")?,
                base: &str_field(body, "base")?,
                text: &str_field(body, "text")?,
                topic: body.get("topic").and_then(Value::as_str),
            },
        )?;
        Ok(outcome.into_value())
    }

    /// The panel reads the current Lock state or retained history in one transaction.
    fn locks(&self, query: &BTreeMap<String, String>) -> ApiResult {
        let positive = |name: &str| -> Result<Option<i64>, ApiError> {
            query.get(name).map(|value| {
                value.parse::<i64>().ok().filter(|id| *id > 0)
                    .ok_or_else(|| ApiError::new(format!("{name} must be a positive integer")))
            }).transpose()
        };
        let id = positive("id")?;
        let history = positive("history_next_id")?;
        let summary = match query.get("summary").map(String::as_str) {
            Some("1") => true,
            Some(_) => return Err(ApiError::new("summary must be 1 or omitted")),
            None => false,
        };
        if (id.is_some() as u8 + history.is_some() as u8 + summary as u8) > 1 {
            return Err(ApiError::new("choose one of summary, id, or history_next_id"));
        }

        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let value = if let Some(id) = id {
            crate::tree_lock::export_lock_detail(&tx, id)?
        } else if let Some(next_id) = history {
            crate::tree_lock::export_lock_history(&tx, next_id)?
        } else if summary {
            crate::tree_lock::export_summary(&tx)?
        } else {
            let integrity = crate::tree_lock::check(&tx)?;
            crate::tree_lock::export_with(&tx, &integrity)?
        };
        tx.commit()?;
        Ok(value)
    }

    /// Plan a Lock (`{root, note?}`) and commit it only with the matching `confirm: "lock"` word,
    /// its stateless `plan_hash` and a freshly recomputed plan.
    fn lock(&self, body: &Value) -> ApiResult {
        let root = str_field(body, "root")?;
        let note = body.get("note").and_then(Value::as_str);
        let _lock = crate::acquire_edit_lock_within(&self.root, EDIT_PATIENCE, "lock")?;
        let mut conn = crate::open_db(&self.root)?;
        let tx = conn.transaction()?;
        let plan = crate::tree_lock::plan(&tx, &root, note)?;
        let confirmed = body.get("confirm").and_then(Value::as_str);
        let Some(confirmed) = confirmed else {
            drop(tx);
            return Ok(json!({
                "applied": false,
                "confirm": "lock",
                "plan": plan.value(),
                "lines": plan.lines(),
            }));
        };
        if confirmed != "lock" {
            return Err(ApiError::new(format!(
                "the lock confirmation word is `lock`, not `{confirmed}`"
            )));
        }
        let Some(hash) = body.get("plan_hash").and_then(Value::as_str) else {
            return Err(ApiError::new("a confirmed lock needs its plan_hash"));
        };
        if hash != plan.plan_hash {
            drop(tx);
            let fresh = crate::tree_lock::plan(&conn, &root, note)?;
            return Ok(json!({
                "applied": false,
                "plan_changed": true,
                "confirm": "lock",
                "plan": fresh.value(),
                "lines": fresh.lines(),
            }));
        }
        let lock = crate::tree_lock::lock_tx(&tx, &plan)?;
        tx.commit()?;
        let mut answer = json!({ "applied": true, "lock": lock.value() });
        if let Err(error) = crate::log_event(
            &self.root,
            &format!(
                "tree locked: {} (lock {}, seal {})",
                lock.root,
                lock.lock_id,
                lock.seal_display()
            ),
        ) {
            answer["log_error"] = json!(format!("{error:#}"));
        }
        Ok(answer)
    }

    /// Plan the release of one active Lock and end exactly that Lock on confirmation.
    fn unlock(&self, body: &Value) -> ApiResult {
        let lock_id = lock_id_field(body)?;
        let _lock = crate::acquire_edit_lock_within(&self.root, EDIT_PATIENCE, "unlock")?;
        let mut conn = crate::open_db(&self.root)?;
        let tx = conn.transaction()?;
        let plan = crate::tree_lock::existing_plan(&tx, lock_id, "unlock", None)?;
        check_lock_tree(body, &plan)?;
        let Some(confirmed) = body.get("confirm").and_then(Value::as_str) else {
            drop(tx);
            return Ok(json!({
                "applied": false,
                "confirm": "unlock",
                "plan": plan,
                "lines": unlock_lines(&plan),
            }));
        };
        if confirmed != "unlock" {
            return Err(ApiError::new(format!(
                "the unlock confirmation word is `unlock`, not `{confirmed}`"
            )));
        }
        let Some(hash) = body.get("plan_hash").and_then(Value::as_str) else {
            return Err(ApiError::new("a confirmed unlock needs its plan_hash"));
        };
        if Some(hash) != plan["plan_hash"].as_str() {
            drop(tx);
            let fresh = crate::tree_lock::existing_plan(&conn, lock_id, "unlock", None)?;
            return Ok(json!({
                "applied": false,
                "plan_changed": true,
                "confirm": "unlock",
                "plan": fresh,
                "lines": unlock_lines(&fresh),
            }));
        }
        let lock = crate::tree_lock::unlock_tx(&tx, lock_id)?;
        tx.commit()?;
        let mut answer = json!({ "applied": true, "lock": lock.value() });
        if let Err(error) = crate::log_event(
            &self.root,
            &format!("tree unlocked: {} (lock {})", lock.root, lock.lock_id),
        ) {
            answer["log_error"] = json!(format!("{error:#}"));
        }
        Ok(answer)
    }

    /// Plan a note change for one active Lock and apply it on confirmation. A changed note never
    /// reseals the tree.
    fn lock_note(&self, body: &Value) -> ApiResult {
        let lock_id = lock_id_field(body)?;
        let note = body.get("note").and_then(Value::as_str);
        let _lock = crate::acquire_edit_lock_within(&self.root, EDIT_PATIENCE, "lock note")?;
        let mut conn = crate::open_db(&self.root)?;
        let tx = conn.transaction()?;
        let plan = crate::tree_lock::existing_plan(&tx, lock_id, "note", note)?;
        check_lock_tree(body, &plan)?;
        let Some(confirmed) = body.get("confirm").and_then(Value::as_str) else {
            drop(tx);
            return Ok(json!({
                "applied": false,
                "confirm": "note",
                "plan": plan,
                "lines": note_lines(&plan),
            }));
        };
        if confirmed != "note" {
            return Err(ApiError::new(format!(
                "the note confirmation word is `note`, not `{confirmed}`"
            )));
        }
        let Some(hash) = body.get("plan_hash").and_then(Value::as_str) else {
            return Err(ApiError::new("a confirmed note change needs its plan_hash"));
        };
        if Some(hash) != plan["plan_hash"].as_str() {
            drop(tx);
            let fresh = crate::tree_lock::existing_plan(&conn, lock_id, "note", note)?;
            return Ok(json!({
                "applied": false,
                "plan_changed": true,
                "confirm": "note",
                "plan": fresh,
                "lines": note_lines(&fresh),
            }));
        }
        let changed = plan["note"] != plan["previous_note"];
        let lock = crate::tree_lock::note_tx(&tx, lock_id, note)?;
        tx.commit()?;
        let mut answer = json!({ "applied": true, "lock": lock.value() });
        // R105: one concise line mirrors the committed event, after the commit. An identical note
        // wrote no event, so it mirrors nothing; a log that cannot be opened is only reported.
        if changed
            && let Err(error) = crate::log_event(
                &self.root,
                &format!(
                    "tree lock note changed: {} (lock {}), note {}",
                    lock.root,
                    lock.lock_id,
                    if lock.note.is_some() { "set" } else { "cleared" }
                ),
            )
        {
            answer["log_error"] = json!(format!("{error:#}"));
        }
        Ok(answer)
    }

    /// Move a Card to a free Location (`to`) or into another Card's place
    /// (`before`), with its successors or `alone`.
    fn move_card(&self, body: &Value) -> ApiResult {
        let target = match (
            body.get("to").and_then(Value::as_str),
            body.get("before").and_then(Value::as_str),
        ) {
            (Some(to), None) => ops::Target::To(to.to_string()),
            (None, Some(before)) => ops::Target::Before(before.to_string()),
            _ => return Err(ApiError::new("give either `to` or `before`".to_string())),
        };
        let alone = body.get("alone").and_then(Value::as_bool).unwrap_or(false);
        Ok(ops::move_card_reviewed(
            &self.root,
            ACCESS,
            &str_field(body, "at")?,
            &target,
            alone,
            confirm_field(body),
            optional_plan_hash(body)?,
        )?
        .into_value())
    }

    /// One Connection-tree, Topic-side mount or Dependency Lens tool as the owner
    /// (docs/multi-tree-coordinates-proposal.md §9): `{tool, args}`, the MCP tool names and arguments.
    fn connection(&self, body: &Value) -> ApiResult {
        let tool = str_field(body, "tool")?;
        if !crate::connection::is_tool(&tool) {
            return Err(ApiError::new(format!("unknown Connection tree tool `{tool}`")));
        }
        let args = body.get("args").cloned().unwrap_or_else(|| json!({}));
        if tool == "list_connection_trees" {
            return self.list_connection_trees(&args, ConnListKey::from_args(&args));
        }
        Ok(crate::connection::run(&self.root, ACCESS, &tool, &args)?)
    }

    fn cached_connection_list(&self, key: &ConnListKey) -> Result<Option<Value>> {
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let read = self.snapshots.gui_reads.observe(&self.root, &tx)?;
        let hit = self.conn_list_cache.lock().unwrap_or_else(|poison| poison.into_inner())
            .hit(&read, key);
        tx.commit()?;
        Ok(hit)
    }

    fn list_connection_trees(&self, args: &Value, key: Option<ConnListKey>) -> ApiResult {
        crate::connection::opt_str(args, "attached_to")?;
        let reads = &self.snapshots.gui_reads;
        let mut conn = open_gui_reader(&self.root)?;
        let tx = conn.transaction()?;
        let read = reads.observe(&self.root, &tx)?;
        if read.cacheable {
            let mut cache = self.conn_list_cache.lock().unwrap_or_else(|poison| poison.into_inner());
            cache.observe(&read);
            if let Some(hit) = key.as_ref().and_then(|key| cache.hit(&read, key)) {
                drop(cache);
                tx.commit()?;
                return Ok(hit);
            }
        }

        let mut value = crate::connection::read_in_tx(&tx, ACCESS, "list_connection_trees", args)?;
        value["archive_id"] = json!(read.archive.archive_id);
        value["reset_gen"] = json!(read.reset_gen);
        tx.commit()?;
        #[cfg(test)]
        {
            let after_query = self.conn_list_cache.lock().unwrap().after_query.take();
            if let Some(hook) = after_query {
                hook();
            }
        }
        if let Some(key) = key {
            let generation = reads.generation();
            if generation.can_publish(&read) {
                let mut cache = self.conn_list_cache.lock().unwrap_or_else(|poison| poison.into_inner());
                if cache.matches(&read) {
                    const MAX_VARIANTS: usize = 16;
                    if cache.entries.len() == MAX_VARIANTS && !cache.entries.contains_key(&key) {
                        cache.entries.pop_first();
                    }
                    cache.entries.insert(key, value.clone());
                }
            }
        }
        Ok(value)
    }

    #[cfg(test)]
    pub(crate) fn conn_list_cache_hits(&self) -> usize {
        self.conn_list_cache.lock().unwrap_or_else(|poison| poison.into_inner()).hits
    }

    /// One batch plan as the owner (S7, #235): the `apply_batch` arguments. A plan with a tree
    /// operation previews with `preview: true`, and commits only with `confirm` equal to the preview's
    /// `plan_hash`; the GUI's span drag, outline keys and reorder all send their items here.
    fn batch(&self, body: &Value) -> ApiResult {
        Ok(crate::batch::apply_as(
            &self.root,
            ACCESS,
            body,
            &mut crate::scope::WriteScope::default(),
        )?)
    }

    /// Write one tree as a portable export into the default folder (#263). It reads the Snapshot of
    /// the box as it is now (the export checks its coordinate reads against that revision) and
    /// changes no Card, so the archive revision stays where it is.
    fn export(&self, body: &Value) -> ApiResult {
        let tree = str_field(body, "tree")?;
        let snapshot = self.snapshots.fresh()?;
        let written = crate::export::write(&self.root, &snapshot, &tree, None)?;
        Ok(json!({
            "tree": written.tree,
            "folder": written.folder.display().to_string(),
            "cards": written.cards,
            "bytes": written.bytes,
            "outside": written.outside,
            "missing": written.missing,
        }))
    }

    /// Insert a new Card at the place of `before`, which moves down.
    fn insert_card(&self, body: &Value) -> ApiResult {
        let part = crate::model::Part::from_args(
            facet_field(body)?.flatten(),
            emphasis_field(body)?.flatten(),
        )?;
        let card_type = match (type_field(body)?, &part) {
            (Some(card_type), Some(_)) if card_type != CardType::Model => {
                return Err(ApiError::new(
                    "only Model Cards can have a Model facet".to_string(),
                ));
            }
            (_, Some(_)) => CardType::Model,
            (card_type, None) => card_type.unwrap_or_default(),
        };
        let (level, hub_level) = ops::parse_level_arg(body.get("level"))?;
        let level = level.flatten();
        let explicit_hub_level = ops::optional_string(body, "hub_level")?;
        let hub_level = if explicit_hub_level.is_empty() {
            hub_level.flatten()
        } else {
            Some(crate::hub::HubLevel::parse(&explicit_hub_level)?)
        };
        let form = form_field(body)?.flatten();
        crate::gate::validate_level_and_form(level, form)?;
        let term = term_for_type(body, card_type)?;
        let text = str_field(body, "text")?;
        crate::artifact::require_present(&self.root, &text)?;
        let meta = crate::CreateMeta {
            card_type,
            part,
            level,
            hub_level,
            form,
            term,
        };
        Ok(ops::insert_card_scoped(
            &self.root,
            ACCESS,
            &str_field(body, "before")?,
            &meta,
            &text,
            confirm_field(body),
            optional_plan_hash(body)?,
            None,
        )?
        .into_value())
    }
}

/// Render Card body Markdown to HTML.
///
/// - `[[target]]` Links become navigable chips classified like the Session does.
/// - TeX in `$...$`, `$$...$$`, `\(...\)`, and `\[...\]` becomes math spans that
///   the page typesets with KaTeX.
/// - A ```` ```chart ```` fence, or a raw HTML block that opens with a chart
///   element (`<figure>`, `<div>`, `<svg>`, `<table>`, …), becomes an HTML
///   chart: a sandboxed frame served from `/chart/<id>`.
/// - Other raw HTML is shown as text, except a few plain inline tags
///   (`<sub>`, `<sup>`, `<br>`, `<kbd>`, `<mark>`, …).
#[cfg(test)]
fn render_markdown(body: &str, snapshot: &Snapshot, charts: &Charts) -> String {
    render_card(body, snapshot, Target::Gui { charts, card_id: None, place_hrefs: &BTreeMap::new() })
}

/// Who reads a rendered Card. The GUI answers routes on the service; a portable export has no
/// server behind it, so the two readers differ in the Links, the Term links, the figures, the
/// Document links and the charts, and nowhere else.
#[derive(Clone, Copy)]
enum Target<'a> {
    Gui {
        charts: &'a Charts,
        card_id: Option<&'a str>,
        place_hrefs: &'a BTreeMap<String, String>,
    },
    Portable(&'a Portable),
}

impl<'a> Target<'a> {
    fn keep_chart(self, page: String, ordinal: usize) -> String {
        match self {
            Target::Gui { charts, card_id, .. } => chart_path(&charts.add(page), card_id, ordinal),
            Target::Portable(portable) => {
                let id = chart_id(&page);
                portable.charts.borrow_mut().insert(id.clone(), page);
                id
            }
        }
    }
}

/// The render of one tree for a portable export (#258). It gathers what the tree's Cards show, so
/// the export carries each chart page and each figure once, however many Cards show it.
pub(crate) struct Portable {
    tree: String,
    /// The Cards a Connection-tree export includes (its stations' live Cards, from any tree); a
    /// tree export holds the members of its one tree.
    members: Option<BTreeSet<String>>,
    charts: RefCell<BTreeMap<String, String>>,
    figures: RefCell<BTreeSet<String>>,
}

impl Portable {
    pub(crate) fn new(tree: &str) -> Self {
        Self {
            tree: tree.to_string(),
            members: None,
            charts: RefCell::default(),
            figures: RefCell::default(),
        }
    }

    /// A Connection-tree export: its included Cards decide what opens inside it.
    pub(crate) fn with_members(tree: &str, members: BTreeSet<String>) -> Self {
        Self {
            members: Some(members),
            ..Self::new(tree)
        }
    }

    /// Whether a Link target opens inside this export.
    fn inside(&self, target: &str, snapshot: &Snapshot) -> bool {
        let target = snapshot.canonical(target);
        match &self.members {
            Some(members) => members.contains(target),
            None => crate::tree_id(target) == self.tree,
        }
    }

    pub(crate) fn render(&self, body: &str, snapshot: &Snapshot) -> String {
        render_card(body, snapshot, Target::Portable(self))
    }

    /// The chart pages by id, and the digests of the figures the Cards show.
    pub(crate) fn gathered(self) -> (BTreeMap<String, String>, BTreeSet<String>) {
        (self.charts.into_inner(), self.figures.into_inner())
    }
}

/// The first thing a reader sees when the page cannot read `cards.json` by itself.
const PORTABLE_SLIP: &str = "<div id=\"zt-slip\" class=\"zt-slip\" hidden><div class=\"zt-slip-card\">\
<p class=\"zt-slip-title\">ZET portable export</p>\
<p id=\"zt-slip-note\" class=\"zt-slip-note\">Open the <code>cards.json</code> beside this page.</p>\
<label class=\"zt-slip-button\">Open cards.json<input id=\"zt-slip-file\" type=\"file\" accept=\".json,application/json\"></label>\
<p class=\"zt-slip-hint\">or drop it here</p></div></div>";

/// A portable export has no network: everything is inline, and images and fonts are `data:`.
/// Scripts stay `'unsafe-inline'` because a `srcdoc` chart inherits this policy, so a hash would
/// stop every chart; `portable.js` filters Card HTML instead.
const PORTABLE_POLICY: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'self'; frame-src 'self' about:; base-uri 'none'; form-action 'none'\">";

/// The page of every portable export: the GUI's own `index.html` with each asset it loads from the
/// service inlined, because an export has no other file to hold them, and with `portable.js`
/// before `app.js`, so the same views read `cards.json`. It holds no Card data, so it is the same
/// bytes for every tree. The chart frame's script and KaTeX stay readable from the page, which
/// fills them into a chart when it opens, as `/chart/<id>` does.
pub(crate) fn portable_viewer() -> String {
    let mut page = INDEX_HTML.replace("__ZT_TOKEN__", "portable");
    for tag in [
        "<link rel=\"stylesheet\" href=\"/vendor/katex/katex.min.css\">",
        "<link rel=\"stylesheet\" href=\"/app.css\">",
        "<script src=\"/vendor/katex/katex.min.js\" defer></script>",
        "<script src=\"/layout.js\" defer></script>",
        "<script src=\"/draft.js\" defer></script>",
        "<script src=\"/ask.js\" defer></script>",
        "<script src=\"/features.js\" defer></script>",
        "<script src=\"/lock.js\" defer></script>",
        "<script src=\"/connections.js\" defer></script>",
        "<script src=\"/app.js\" defer></script>",
    ] {
        assert!(page.contains(tag), "the GUI page no longer loads {tag}");
        page = page.replacen(tag, "", 1);
    }
    let head = format!(
        "{PORTABLE_POLICY}\n<style id=\"zt-katex-css\">{}</style>\n<style>{APP_CSS}</style>\n<style>{PORTABLE_CSS}</style>\n</head>",
        katex_inline_css()
    );
    let scripts = format!(
        "{PORTABLE_SLIP}\n<script type=\"text/plain\" id=\"zt-chart-frame\">{CHART_JS}</script>\n\
         <script id=\"zt-katex\">{KATEX_JS}</script>\n<script>{LAYOUT_JS}</script>\n<script>{DRAFT_JS}</script>\n\
         <script>{ASK_JS}</script>\n<script>{FEATURES_JS}</script>\n<script>{LOCK_JS}</script>\n\
         <script>{CONNECTIONS_JS}</script>\n<script>{PORTABLE_RULES_JS}</script>\n<script>{PORTABLE_JS}</script>\n<script>{APP_JS}</script>\n</body>"
    );
    page.replacen("</head>", &head, 1).replacen("</body>", &scripts, 1)
}

pub(crate) fn card_markdown_source(body: &str) -> String {
    fence_html_charts(&protect_table_pipes(&normalize_math_delimiters(body)))
}

pub(crate) fn card_markdown_options() -> pulldown_cmark::Options {
    use pulldown_cmark::Options;
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
}

fn card_markdown(source: &str) -> pulldown_cmark::OffsetIter<'_> {
    pulldown_cmark::Parser::new_ext(source, card_markdown_options()).into_offset_iter()
}

fn chart_text(events: &mut pulldown_cmark::OffsetIter<'_>) -> String {
    use pulldown_cmark::{Event, TagEnd};
    let mut source = String::new();
    for (event, _) in events {
        match event {
            Event::Text(text) => source.push_str(&text),
            Event::End(TagEnd::CodeBlock) => break,
            _ => {}
        }
    }
    source
}

fn chart_source_at(body: &str, ordinal: usize) -> Option<String> {
    use pulldown_cmark::{CodeBlockKind, Event, Tag};
    let source = card_markdown_source(body);
    let mut parser = card_markdown(&source);
    let mut index = 0;
    while let Some((event, _)) = parser.next() {
        if let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) = event
            && is_chart_info(&info)
        {
            let text = chart_text(&mut parser);
            if index == ordinal {
                return Some(text);
            }
            index += 1;
        }
    }
    None
}

/// Station bookmarks and navigation paths use the station route. Only parsed link
/// destinations reach this function, including those supplied by reference definitions.
fn bookmark_href(destination: &str) -> Option<String> {
    let id = destination.strip_prefix("place:")?;
    (!id.is_empty() && id.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
    })).then(|| format!("#/place/{}", percent_encode(id)))
}

fn place_href(conn: &Connection, destination: &str) -> Result<Option<String>> {
    let place = destination.strip_prefix("place:");
    let path = percent_decode(place.unwrap_or(destination));
    if !path.contains('/') || (place.is_none()
        && !crate::coord::is_coordinate(&path)
        && !crate::is_valid_location(&path))
    {
        return Ok(None);
    }
    match crate::coord::resolve_coordinate_path(conn, &path) {
        Ok(coord) => Ok(Some(format!("#/place/{}", percent_encode(&coord.coord_id)))),
        Err(error) if error.chain().any(|cause| {
            cause.downcast_ref::<rusqlite::Error>().is_some()
        }) => Err(error),
        Err(_) => Ok(None), // Retain the authored destination if the station cannot be resolved.
    }
}

fn markdown_destinations(
    conn: &Connection,
    body: &str,
) -> Result<(BTreeMap<String, String>, BTreeSet<String>)> {
    use pulldown_cmark::{CodeBlockKind, Event, Tag};
    let source = card_markdown_source(body);
    let mut parser = card_markdown(&source);
    let mut destinations = BTreeSet::new();
    let mut chart_targets = BTreeSet::new();
    while let Some((event, _)) = parser.next() {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                destinations.insert(dest_url.to_string());
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if is_chart_info(&info) => {
                let source = chart_text(&mut parser);
                let links = LinkBody::for_rendering(&source);
                chart_targets.extend(links.occurrences().iter().map(|link| link.target.to_string()));
                chart_targets.extend(zt_check::text::chart_attribute_target_ranges(&source)
                    .map(|range| source[range].to_string()));
            }
            _ => {}
        }
    }
    let mut hrefs = BTreeMap::new();
    for destination in destinations {
        if let Some(href) = place_href(conn, &destination)? {
            hrefs.insert(destination, href);
        }
    }
    Ok((hrefs, chart_targets))
}

fn render_card(body: &str, snapshot: &Snapshot, target: Target<'_>) -> String {
    use pulldown_cmark::{CodeBlockKind, Event, LinkType, Tag, TagEnd, html};
    let source = card_markdown_source(body);
    let raw_occurrences = zt_check::markdown_images::occurrences(body);
    let raw_images: HashMap<_, _> = raw_occurrences.iter().map(|occ| (occ.span.start, occ)).collect();
    let raw_bangs = bang_offsets(body);
    let rendered_bangs = bang_offsets(&source);
    let correlate_images = matches!(target, Target::Gui { .. })
        && raw_bangs.len() == rendered_bangs.len();
    let mut parser = card_markdown(&source);
    let mut events: Vec<Event> = Vec::new();
    let mut pending = String::new();
    let mut in_code_block = false;
    let mut chart_ordinal = 0;
    let mut figure = None::<(String, String, bool, Option<u32>)>;
    let mut figure_depth: usize = 0;
    let mut custom_link_close = None;
    let flush = |pending: &mut String, events: &mut Vec<Event>, in_code_block: bool| {
        if pending.is_empty() {
            return;
        }
        let text = std::mem::take(pending);
        if in_code_block {
            events.push(Event::Text(text.into()));
        } else {
            events.extend(link_events(&text, snapshot, target));
        }
    };
    while let Some((event, span)) = parser.next() {
        if let Some((_, caption, _, _)) = figure.as_mut() {
            match event {
                Event::Text(text)
                | Event::Code(text)
                | Event::InlineMath(text)
                | Event::InlineHtml(text) => caption.push_str(&text),
                Event::SoftBreak | Event::HardBreak => caption.push(' '),
                Event::Start(Tag::Image { .. }) => figure_depth += 1,
                Event::End(TagEnd::Image) => {
                    figure_depth -= 1;
                    if figure_depth == 0 {
                        let (digest, caption, is_block, index) = figure.take().unwrap_or_default();
                        events.push(Event::InlineHtml(
                            figure_html(&digest, &caption, is_block, index, target).into(),
                        ));
                    }
                }
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if is_chart_info(&info) => {
                flush(&mut pending, &mut events, in_code_block);
                let chart_source = chart_text(&mut parser);
                let portable = match target {
                    Target::Portable(portable) => Some(portable),
                    Target::Gui { .. } => None,
                };
                let page = chart_page(&chart_source, snapshot, portable);
                let path = target.keep_chart(page, chart_ordinal);
                chart_ordinal += 1;
                events.push(Event::Html(
                    format!(
                        "<figure class=\"zt-chart\"><iframe class=\"zt-chart-frame\" data-chart=\"{path}\" loading=\"lazy\" title=\"Chart\"></iframe></figure>\n"
                    )
                    .into(),
                ));
            }
            Event::Start(Tag::Image { dest_url, link_type, .. })
                if dest_url.starts_with(crate::artifact::SCHEME) =>
            {
                flush(&mut pending, &mut events, in_code_block);
                let digest = &dest_url[crate::artifact::SCHEME.len()..];
                // Preprocessing shifts offsets but preserves the ordinal of every literal bang.
                let matched_occ = if correlate_images {
                    rendered_bangs.binary_search(&span.start).ok()
                        .and_then(|ordinal| raw_images.get(&raw_bangs[ordinal]).copied())
                        .filter(|occ| occ.editable && occ.digest.as_deref() == Some(digest))
                } else {
                    None
                };
                let is_block = if let Some(occ) = matched_occ {
                    standalone_image(body, &occ.span)
                } else {
                    let mut span = span;
                    // pulldown-cmark 0.13 omits the consumed `[]` from collapsed image offsets.
                    if matches!(link_type, LinkType::Collapsed | LinkType::CollapsedUnknown)
                        && source[span.end..].starts_with("[]")
                    {
                        span.end += 2;
                    }
                    standalone_image(&source, &span)
                };
                figure = Some((
                    digest.to_string(),
                    String::new(),
                    is_block,
                    matched_occ.map(|occ| occ.index),
                ));
                figure_depth = 1;
            }
            Event::Start(Tag::Link { ref dest_url, ref title, .. }) => {
                flush(&mut pending, &mut events, in_code_block);
                if dest_url.starts_with(crate::scholar::DOCUMENT_SCHEME) {
                    custom_link_close = Some(document_close(target));
                    events.push(Event::InlineHtml(document_open(dest_url, target).into()));
                } else {
                    let href = bookmark_href(dest_url).or_else(|| match target {
                        Target::Gui { place_hrefs, .. } => place_hrefs.get(dest_url.as_ref()).cloned(),
                        Target::Portable(_) => None,
                    });
                    if let Some(href) = href {
                        let hint = if title.is_empty() {
                            String::new()
                        } else {
                            format!(" title=\"{}\"", escape_html(title))
                        };
                        let authored = escape_html(dest_url);
                        custom_link_close = Some("</a>");
                        events.push(Event::InlineHtml(
                            format!("<a href=\"{href}\" data-target=\"{authored}\"{hint}>").into(),
                        ));
                    } else {
                        events.push(event);
                    }
                }
            }
            Event::End(TagEnd::Link) => {
                flush(&mut pending, &mut events, in_code_block);
                if let Some(close) = custom_link_close.take() {
                    events.push(Event::InlineHtml(close.into()));
                } else {
                    events.push(event);
                }
            }
            Event::Text(text) => pending.push_str(&text),
            Event::InlineHtml(raw) if is_plain_inline_tag(&raw) => {
                flush(&mut pending, &mut events, in_code_block);
                events.push(Event::InlineHtml(raw.to_ascii_lowercase().into()));
            }
            // Block comments can arrive as several HTML events.
            Event::Start(Tag::HtmlBlock) if source[span].trim_start().starts_with("<!--") => {
                for (event, _) in parser.by_ref() {
                    if matches!(event, Event::End(TagEnd::HtmlBlock)) {
                        break;
                    }
                }
            }
            Event::Html(raw) | Event::InlineHtml(raw) if is_html_comment(&raw) => {}
            Event::Html(raw) | Event::InlineHtml(raw) => pending.push_str(&raw),
            other => {
                flush(&mut pending, &mut events, in_code_block);
                match &other {
                    Event::Start(Tag::CodeBlock(_)) => in_code_block = true,
                    Event::End(TagEnd::CodeBlock) => in_code_block = false,
                    _ => {}
                }
                events.push(other);
            }
        }
    }
    flush(&mut pending, &mut events, in_code_block);
    let mut output = String::new();
    html::push_html(&mut output, events.into_iter());
    output
}

fn bang_offsets(text: &str) -> Vec<usize> {
    text.bytes()
        .enumerate()
        .filter_map(|(offset, byte)| (byte == b'!').then_some(offset))
        .collect()
}

fn standalone_image(text: &str, span: &std::ops::Range<usize>) -> bool {
    let before = text[..span.start].rsplit('\n').next().unwrap_or_default();
    let after = text[span.end..].split('\n').next().unwrap_or_default();
    before.bytes().chain(after.bytes()).all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

/// An artifact shown in a Card: the image, framed like a print clipped to the
/// card, with its caption. Inline spans keep it valid inside a paragraph; the
/// page marks a figure whose image this archive does not hold. A portable figure names its digest
/// only: its reader fills the image from the export.
fn figure_html(
    digest: &str,
    caption: &str,
    is_block: bool,
    image_index: Option<u32>,
    target: Target<'_>,
) -> String {
    let caption = caption.trim();
    let digest = if crate::artifact::is_digest(digest) {
        digest
    } else {
        ""
    };
    let source = match target {
        Target::Gui { .. } => format!(" src=\"/artifact/{digest}\""),
        Target::Portable(portable) => {
            if !digest.is_empty() {
                portable.figures.borrow_mut().insert(digest.to_string());
            }
            String::new()
        }
    };
    let layout = if is_block { "block" } else { "inline" };
    let index = image_index.map_or_else(String::new, |index| format!(" data-image-index=\"{index}\""));
    format!(
        "<span class=\"zt-figure {layout}\" data-artifact=\"{digest}\"{index}><img{source} alt=\"{alt}\" loading=\"lazy\">{caption}</span>",
        alt = escape_html(caption),
        caption = if caption.is_empty() {
            String::new()
        } else {
            format!(
                "<span class=\"zt-figcaption\">{}</span>",
                escape_html(caption)
            )
        },
    )
}

/// The opening tag of a Document link: a source document of the Scholar Archive, opened beside
/// the GUI. An address that names no document stays visible but leads nowhere.
fn document_link_open(dest: &str) -> String {
    match crate::scholar::document_target(dest) {
        Some((file_id, fragment)) => format!(
            "<a class=\"zt-doc\" href=\"/scholar/file/{file_id}{}\" data-doc=\"{file_id}\" title=\"Open the Scholar Archive document {file_id}\">",
            fragment
                .map(|fragment| format!("#{fragment}"))
                .unwrap_or_default()
        ),
        None => "<a class=\"zt-doc broken\" title=\"Not a Scholar Archive document address\">"
            .to_string(),
    }
}

/// A Document link opens its document in the GUI; the document does not travel with a portable
/// export, so there it is its label alone.
fn document_open(dest: &str, target: Target<'_>) -> String {
    match target {
        Target::Gui { .. } => document_link_open(dest),
        Target::Portable(_) => "<span class=\"zt-doc-label\">".to_string(),
    }
}

fn document_close(target: Target<'_>) -> &'static str {
    match target {
        Target::Gui { .. } => "</a>",
        Target::Portable(_) => "</span>",
    }
}

/// A fence opens a chart when its info string is `chart` or `html chart`; a move reads the same rule.
fn is_chart_info(info: &str) -> bool {
    crate::link::is_chart_info(info)
}

fn is_html_comment(raw: &str) -> bool {
    let raw = raw.trim();
    raw.starts_with("<!--") && raw.ends_with("-->")
}

/// `<sub>`, `</sup>`, `<br/>`: an inline tag without attributes that only
/// styles text.
fn is_plain_inline_tag(raw: &str) -> bool {
    const TAGS: [&str; 14] = [
        "sub", "sup", "br", "kbd", "mark", "small", "u", "ins", "del", "s", "b", "i", "em",
        "strong",
    ];
    let Some(inner) = raw
        .trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
    else {
        return false;
    };
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    let inner = inner.strip_suffix('/').unwrap_or(inner).trim();
    TAGS.iter().any(|tag| inner.eq_ignore_ascii_case(tag))
}

/// Whether a trimmed Markdown line is a GFM table delimiter row (e.g. `| --- | :--- |` or
/// `--- | ---`).
fn is_table_delimiter_row(trimmed: &str) -> bool {
    if !trimmed.contains('|') || !trimmed.contains('-') {
        return false;
    }
    let core = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let core = core.strip_suffix('|').unwrap_or(core);
    let mut count = 0usize;
    for cell in core.split('|') {
        let c = cell.trim();
        let c = c.strip_prefix(':').unwrap_or(c);
        let c = c.strip_suffix(':').unwrap_or(c);
        if c.is_empty() || !c.bytes().all(|b| b == b'-') {
            return false;
        }
        count += 1;
    }
    count > 0
}

/// Protect pipes inside image alt text, closed `[[…]]` Links, inline code spans (`` `…` ``), and
/// inline/display math (`$…$`, `$$…$$`) on Markdown table rows so GFM does not split a cell at a
/// Side address (`[[b/19|a|3]]`), code literal (`` `$x|y$` ``), or math absolute value
/// (`$|\mathcal{N}|$`). GFM unescapes `\|` back to `|` inside table cells (code and math
/// included), so every protected cell reaches downstream rendering intact. Handles both
/// leading-`|` rows and outer-pipe-less GFM tables outside fenced code.
/// Every literal ASCII `!` byte is preserved in its original order for image occurrence matching.
fn protect_table_pipes(source: &str) -> String {
    // Parse the whole document without tables so reference definitions resolve before GFM
    // splits cells. The outermost image spans arrive in source order.
    let image_alts: Vec<_> = zt_check::markdown_images::occurrences(source)
        .into_iter()
        .filter_map(|image| image.alt_span)
        .collect();
    let mut remaining_alts = image_alts.as_slice();
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let mut out = String::with_capacity(source.len());
    let mut fence: Option<&str> = None;
    let mut in_pipeless_table = false;
    let mut line_end = 0;
    for (idx, &line) in lines.iter().enumerate() {
        let line_start = line_end;
        line_end += line.len();
        while remaining_alts.first().is_some_and(|alt| alt.end <= line_start) {
            remaining_alts = &remaining_alts[1..];
        }
        let trimmed = line.trim_start();
        let trimmed_all = trimmed.trim_end_matches(['\r', '\n']);
        if let Some(open) = fence {
            if trimmed.starts_with(open) {
                fence = None;
            }
            in_pipeless_table = false;
            out.push_str(line);
        } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(&trimmed[..3]);
            in_pipeless_table = false;
            out.push_str(line);
        } else if trimmed.starts_with('|') {
            in_pipeless_table = false;
            if is_table_delimiter_row(trimmed_all) {
                out.push_str(line);
            } else {
                out.push_str(&escape_table_pipes(line, line_start, remaining_alts));
            }
        } else if !in_pipeless_table
            && trimmed_all.contains('|')
            && lines
                .get(idx + 1)
                .is_some_and(|next| is_table_delimiter_row(next.trim()))
        {
            in_pipeless_table = true;
            out.push_str(&escape_table_pipes(line, line_start, remaining_alts));
        } else if in_pipeless_table {
            if trimmed_all.is_empty() || !trimmed_all.contains('|') {
                in_pipeless_table = false;
                out.push_str(line);
            } else if is_table_delimiter_row(trimmed_all) {
                out.push_str(line);
            } else {
                out.push_str(&escape_table_pipes(line, line_start, remaining_alts));
            }
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Whether byte `at` is preceded by an odd number of ASCII backslashes.
fn pipe_is_escaped(bytes: &[u8], at: usize) -> bool {
    let mut backslashes = 0usize;
    let mut i = at;
    while i > 0 && bytes[i - 1] == b'\\' {
        backslashes += 1;
        i -= 1;
    }
    backslashes % 2 == 1
}

/// Emit `slice` into `out`, rewriting every unescaped `|` to `\|`.
fn push_escaping_unescaped_pipes(out: &mut String, slice: &str) {
    let bytes = slice.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'|' && !pipe_is_escaped(bytes, i) {
            out.push_str("\\|");
            i += 1;
            continue;
        }
        let ch = slice[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
}

/// Escape cell separators inside image alt text, inline code, Link macros and inline math.
fn escape_table_pipes(line: &str, line_start: usize, image_alts: &[std::ops::Range<usize>]) -> String {
    let line_end = line_start + line.len();
    let mut escaped_images = String::new();
    let mut offset = 0;
    for alt in image_alts.iter().take_while(|alt| alt.start < line_end) {
        let start = alt.start.max(line_start) - line_start;
        let end = alt.end.min(line_end) - line_start;
        escaped_images.push_str(&line[offset..start]);
        push_escaping_unescaped_pipes(&mut escaped_images, &line[start..end]);
        offset = end;
    }
    let line = if offset == 0 {
        line
    } else {
        escaped_images.push_str(&line[offset..]);
        &escaped_images
    };
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len() + 8);
    let mut i = 0usize;
    while i < bytes.len() {
        // 1. Inline code span (`...`): `$` inside code stays literal, pipes inside code stay in cell.
        if bytes[i] == b'`' {
            let mut open = 0usize;
            while i + open < bytes.len() && bytes[i + open] == b'`' {
                open += 1;
            }
            let mut j = i + open;
            let mut close = None;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    let mut run = 0usize;
                    while j + run < bytes.len() && bytes[j + run] == b'`' {
                        run += 1;
                    }
                    if run == open {
                        close = Some(j + run);
                        break;
                    }
                    j += run;
                } else {
                    j += 1;
                }
            }
            if let Some(end) = close {
                push_escaping_unescaped_pipes(&mut out, &line[i..end]);
                i = end;
                continue;
            }
            out.push_str(&line[i..i + open]);
            i += open;
            continue;
        }
        // 2. Closed `[[...]]` Link macro.
        if bytes[i] == b'[' && bytes.get(i + 1) == Some(&b'[') {
            if let Some(rel) = line[i + 2..].find("]]") {
                let end = i + 2 + rel + 2;
                push_escaping_unescaped_pipes(&mut out, &line[i..end]);
                i = end;
                continue;
            }
        }
        // 3. Closed `$$...$$` or `$...$` math span (respecting backslash parity for `\$`).
        if bytes[i] == b'$' && !pipe_is_escaped(bytes, i) {
            if bytes.get(i + 1) == Some(&b'$') {
                let mut j = i + 2;
                let mut close = None;
                while j + 1 < bytes.len() {
                    if bytes[j] == b'$' && bytes[j + 1] == b'$' && !pipe_is_escaped(bytes, j) {
                        close = Some(j + 2);
                        break;
                    }
                    j += 1;
                }
                if let Some(end) = close {
                    push_escaping_unescaped_pipes(&mut out, &line[i..end]);
                    i = end;
                    continue;
                }
                out.push_str("$$");
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut close = None;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    break;
                }
                if bytes[j] == b'$' && !pipe_is_escaped(bytes, j) {
                    if bytes.get(j + 1) == Some(&b'$') {
                        break;
                    }
                    if j > i + 1 {
                        close = Some(j + 1);
                    }
                    break;
                }
                j += 1;
            }
            if let Some(end) = close {
                push_escaping_unescaped_pipes(&mut out, &line[i..end]);
                i = end;
                continue;
            }
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Rewrite `\(...\)` as `$...$` and `\[...\]` as `$$...$$` in Markdown prose,
/// so TeX written with LaTeX delimiters renders like TeX written with dollars.
/// Every literal ASCII `!` byte is preserved in its original order for image occurrence matching.
fn normalize_math_delimiters(body: &str) -> String {
    if !body.contains("\\(") && !body.contains("\\[") {
        return body.to_string();
    }
    let code = crate::link::code_ranges(body);
    let mut output = String::with_capacity(body.len());
    let mut offset = 0;
    for range in code
        .iter()
        .chain(std::iter::once(&(body.len()..body.len())))
    {
        if range.start > offset {
            output.push_str(&convert_tex_delimiters(&body[offset..range.start]));
        }
        output.push_str(&body[range.start.max(offset)..range.end]);
        offset = offset.max(range.end);
    }
    output
}

fn convert_tex_delimiters(prose: &str) -> String {
    let mut output = String::with_capacity(prose.len());
    let mut rest = prose;
    loop {
        let inline = rest.find("\\(");
        let display = rest.find("\\[");
        let (start, open, close, dollars) = match (inline, display) {
            (Some(i), Some(d)) if d < i => (d, "\\[", "\\]", "$$"),
            (Some(i), _) => (i, "\\(", "\\)", "$"),
            (None, Some(d)) => (d, "\\[", "\\]", "$$"),
            (None, None) => break,
        };
        // `\\(` is an escaped backslash followed by a parenthesis, not TeX.
        if start > 0 && rest[..start].ends_with('\\') {
            output.push_str(&rest[..start + open.len()]);
            rest = &rest[start + open.len()..];
            continue;
        }
        let inner_start = start + open.len();
        let Some(length) = rest[inner_start..].find(close) else {
            break;
        };
        let inner = rest[inner_start..inner_start + length].trim();
        output.push_str(&rest[..start]);
        if dollars == "$$" {
            output.push_str(&format!("$${inner}$$"));
        } else {
            output.push_str(&format!("${inner}$"));
        }
        rest = &rest[inner_start + length + close.len()..];
    }
    output.push_str(rest);
    output
}

/// Elements that open an HTML chart when a raw HTML block starts with them.
const CHART_TAGS: [&str; 9] = [
    "figure", "div", "svg", "table", "section", "canvas", "script", "style", "iframe",
];

/// Wrap raw HTML charts in ```` ```chart ```` fences. A chart runs from a line
/// that opens a chart element to the line that closes it, so blank lines
/// inside it do not cut it the way they cut a Markdown HTML block; charts
/// separated only by blank lines (a `<div>` and its `<script>`) are one chart.
/// Every literal ASCII `!` byte is preserved in its original order for image occurrence matching.
pub(crate) fn fence_html_charts(body: &str) -> String {
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let fenced = crate::link::fenced_code_ranges(body);
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for line in &lines {
        starts.push(at);
        at += line.len();
    }
    let in_fence = |index: usize| fenced.iter().any(|range| range.contains(&starts[index]));
    let mut output = String::with_capacity(body.len() + 32);
    let mut index = 0;
    while index < lines.len() {
        if in_fence(index) || chart_tag(lines[index]).is_none() {
            output.push_str(lines[index]);
            index += 1;
            continue;
        }
        let mut end = chart_end(&lines, index);
        // Join the next chart element when only blank lines come between.
        loop {
            let mut next = end;
            while next < lines.len() && lines[next].trim().is_empty() {
                next += 1;
            }
            if next < lines.len() && chart_tag(lines[next]).is_some() && !in_fence(next) {
                end = chart_end(&lines, next);
            } else {
                break;
            }
        }
        let chart = lines[index..end].concat();
        let ticks = longest_backtick_run(&chart).max(2) + 1;
        let fence = "`".repeat(ticks);
        output.push_str(&format!(
            "{fence}chart\n{}",
            chart.trim_end_matches(['\n', '\r'])
        ));
        output.push_str(&format!("\n{fence}\n"));
        index = end;
    }
    output
}

/// The chart element a line opens, if it starts (after at most three spaces
/// of indent) with `<tag` for a chart tag.
fn chart_tag(line: &str) -> Option<&'static str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line.trim_start().strip_prefix('<')?;
    CHART_TAGS.into_iter().find(|tag| {
        rest.split_at_checked(tag.len()).is_some_and(|(name, suffix)| {
            name.eq_ignore_ascii_case(tag)
                && suffix
                    .chars()
                    .next()
                    .is_none_or(|ch| ch.is_whitespace() || ch == '>' || ch == '/')
        })
    })
}

/// The index after the line that closes the chart element opened at `start`.
/// An element that never closes ends at the first blank line, as a Markdown
/// HTML block would.
fn chart_end(lines: &[&str], start: usize) -> usize {
    let tag = chart_tag(lines[start]).expect("a chart line");
    let open = format!("<{tag}");
    let close = format!("</{tag}");
    let mut depth: isize = 0;
    for (index, line) in lines.iter().enumerate().skip(start) {
        let lower = line.to_ascii_lowercase();
        depth += count_tags(&lower, &open) as isize;
        depth -= lower.matches(close.as_str()).count() as isize;
        // `<svg ... />` closes itself.
        if index == start && lower.trim_end().ends_with("/>") && depth == 1 {
            depth = 0;
        }
        if depth <= 0 {
            return index + 1;
        }
    }
    lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, line)| line.trim().is_empty())
        .map_or(lines.len(), |(index, _)| index)
}

/// Occurrences of `<tag` followed by a space, `>`, `/`, or the line end.
fn count_tags(lower: &str, open: &str) -> usize {
    lower
        .match_indices(open)
        .filter(|(at, _)| {
            lower[at + open.len()..]
                .chars()
                .next()
                .is_none_or(|ch| ch.is_whitespace() || ch == '>' || ch == '/')
        })
        .count()
}

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for ch in text.chars() {
        if ch == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

/// The page a chart frame loads: the chart's HTML in the card's typography
/// and colors, KaTeX when the chart holds TeX, and the titles of the Cards it
/// names with a Link or a quoted `data-zt` attribute. The store keeps this
/// small template; [`serve_chart_page`] fills in the theme and inlines the scripts. Given a `tree`,
/// a Card outside it does not count as existing: a portable chart has no way to open it.
fn chart_page(source: &str, snapshot: &Snapshot, portable: Option<&Portable>) -> String {
    let mut links = serde_json::Map::new();
    let macros = crate::link::LinkBody::for_rendering(source);
    let attributes = zt_check::text::chart_attribute_target_ranges(source)
        .map(|range| &source[range]);
    for target in macros.occurrences().iter().map(|link| link.target).chain(attributes) {
        if !target.is_empty() && target.len() < 200 && !target.contains(['\n', '[', ']'])
            && !links.contains_key(target)
        {
            let home = snapshot.canonical(target);
            let exists = snapshot.by_address.contains_key(home)
                && portable.is_none_or(|portable| portable.inside(target, snapshot));
            let mut info = json!({ "title": snapshot.title(home), "exists": exists });
            if home != target {
                info["home"] = json!(home);
            }
            links.insert(target.to_string(), info);
        }
    }
    // `</` would end the script element the data sits in.
    let links = Value::Object(links).to_string().replace("</", "<\\/");
    let katex = if ["$", "\\(", "\\["].iter().any(|mark| source.contains(mark)) {
        CHART_KATEX
    } else {
        ""
    };
    format!(
        "<!doctype html>\n<html lang=\"en\" data-theme=\"{CHART_THEME}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n{katex}\n<script>window.ZT_LINKS = {links};</script>\n{CHART_FRAME}\n</head>\n<body>\n<div id=\"zt-chart\">\n{source}\n</div>\n</body>\n</html>\n"
    )
}

const CHART_THEME: &str = "__ZT_THEME__";
const CHART_KATEX: &str = "<!--zt:katex-->";
const CHART_FRAME: &str = "<!--zt:frame-->";

/// A stored chart page as served: its theme, and its scripts inlined. Some
/// embedded browsers refuse every subresource of a sandboxed page, so the
/// page carries the frame script and KaTeX (fonts included) itself.
fn serve_chart_page(page: &str, theme: &str) -> String {
    let page = page.replacen(CHART_THEME, theme, 1);
    let page = page.replacen(CHART_FRAME, &format!("<script>{CHART_JS}</script>"), 1);
    if page.contains(CHART_KATEX) {
        page.replacen(
            CHART_KATEX,
            &format!(
                "<style>{}</style>\n<script>{KATEX_JS}</script>",
                katex_inline_css()
            ),
            1,
        )
    } else {
        page
    }
}

/// KaTeX's stylesheet with its WOFF2 fonts as data URIs.
fn katex_inline_css() -> &'static str {
    static CSS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CSS.get_or_init(|| {
        KATEX_FONTS
            .iter()
            .fold(KATEX_CSS.to_string(), |css, (name, bytes)| {
                let base = name.trim_end_matches(".woff2");
                css.replace(
                    &format!(
                        "url(fonts/{base}.woff2) format(\"woff2\"),url(fonts/{base}.woff) format(\"woff\"),url(fonts/{base}.ttf) format(\"truetype\")"
                    ),
                    &format!("url(data:font/woff2;base64,{}) format(\"woff2\")", base64(bytes)),
                )
            })
    })
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, byte)| n | (u32::from(*byte) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn link_events<'a>(
    text: &str,
    snapshot: &Snapshot,
    target: Target<'_>,
) -> Vec<pulldown_cmark::Event<'a>> {
    use pulldown_cmark::Event;
    let mut events = Vec::new();
    let mut offset = 0;
    for link in snapshot.lifecycle.classify_for_rendering(text) {
        if link.macro_range.start > offset {
            events.push(Event::Text(
                text[offset..link.macro_range.start].to_string().into(),
            ));
        }
        events.push(Event::InlineHtml(link_html(&link, snapshot, target).into()));
        offset = link.macro_range.end;
    }
    if offset < text.len() {
        events.push(Event::Text(text[offset..].to_string().into()));
    }
    events
}

/// One Link occurrence as HTML in the reader's prose (S13, #156; design 15.2). A Term use is the
/// authored word alone, in the prose font, carrying the list row's short meaning and the target
/// address for hover and focus, and the existing encoded Card route for click or keyboard. An
/// ordinary Link keeps its address/title chip. Every authored value is escaped here, while the
/// route is URL-encoded separately, so a label, meaning or target stays data and never becomes
/// markup or a second attribute.
fn link_html(link: &ClassifiedLink, snapshot: &Snapshot, reader: Target<'_>) -> String {
    let broken = if link.form == LinkForm::Term {
        link.reason.is_some()
    } else {
        link.status == LinkStatus::Broken
    };
    if let (Target::Portable(portable), false) = (reader, broken) {
        return portable_link_html(link, snapshot, portable);
    }
    let target = escape_html(link.target);
    let canonical = snapshot.canonical(link.target);
    let route = percent_encode(canonical);
    if link.form == LinkForm::Term {
        let label = escape_html(term_label(link));
        let Some(reason) = link.reason else {
            let meaning = snapshot.term_meaning(canonical).unwrap_or_default();
            let title = if meaning.is_empty() {
                link.target.to_string()
            } else {
                format!("{meaning} · {}", link.target)
            };
            return format!(
                "<a class=\"zt-link zt-term\" href=\"#/card/{route}\" data-target=\"{target}\" data-meaning=\"{}\" title=\"{}\">{label}</a>",
                escape_html(meaning),
                escape_html(&title),
            );
        };
        let note = term_broken_note(reason);
        return format!(
            "<span class=\"zt-link zt-term broken\" data-target=\"{target}\" data-reason=\"{}\" title=\"Broken Term link: {target} ({note})\">{label} <span class=\"zt-term-note\">{note}</span></span>",
            reason.id(),
        );
    }
    match link.status {
        // A Model part is named by its facet, the label a reader understands inside the model;
        // its address stays one hover away.
        // The Card is read at its address today: a promoted handle keeps its authored spelling and
        // shows the Card's live title (Astra round 1). An untitled Connection root (titled with its
        // own handle) shows its address alone, never "~7 ~7".
        LinkStatus::Valid => match snapshot.by_address.get(canonical).and_then(|card| card.facet.as_ref()) {
            Some(facet) => format!(
                "<a class=\"zt-link\" href=\"#/card/{route}\" data-target=\"{target}\" title=\"{target}\"><span class=\"zt-link-addr zt-link-facet\">{}</span><span class=\"zt-link-title\">{}</span></a>",
                escape_html(facet.id()),
                escape_html(&link_title(snapshot, link.target)),
            ),
            None => match link_title(snapshot, link.target) {
                title if title.is_empty() => format!(
                    "<a class=\"zt-link\" href=\"#/card/{route}\" data-target=\"{target}\"><span class=\"zt-link-addr\">{target}</span></a>"
                ),
                title => format!(
                    "<a class=\"zt-link\" href=\"#/card/{route}\" data-target=\"{target}\"><span class=\"zt-link-addr\">{target}</span><span class=\"zt-link-title\">{}</span></a>",
                    escape_html(&title),
                ),
            },
        },
        LinkStatus::Broken => format!(
            "<span class=\"zt-link broken\" title=\"Broken link\"><span class=\"zt-link-addr\">{target}</span><span class=\"zt-link-title\">missing</span></span>"
        ),
    }
}

/// The title a Link shows for its target: the live Card's title at its address today, and nothing
/// for an untitled Connection root, whose stored title is its own handle
/// (docs/connection-trees-free-proposal.md D2).
fn link_title(snapshot: &Snapshot, target: &str) -> String {
    let address = snapshot.canonical(target);
    let title = snapshot.title(address);
    let untitled_root = crate::coord::Handle::parse(address).is_some_and(|h| h.local.is_none()) && title == address;
    if untitled_root { String::new() } else { title }
}

/// A live Link in a portable export (#258). Links inside the export carry the authored target
/// and a route to the local Card. Outside Links retain their labels.
fn portable_link_html(link: &ClassifiedLink, snapshot: &Snapshot, portable: &Portable) -> String {
    const OUTSIDE: &str = "not in this portable export";
    // A handle Link routes to the Card's address today; the citation keeps the authored spelling.
    let target = snapshot.canonical(link.target);
    let inside = portable.inside(link.target, snapshot);
    let route = percent_encode(target);
    let address = escape_html(link.target);
    if link.form == LinkForm::Term {
        let label = escape_html(term_label(link));
        let meaning = snapshot.term_meaning(target).unwrap_or_default();
        let hint = if meaning.is_empty() {
            link.target.to_string()
        } else {
            format!("{meaning} · {}", link.target)
        };
        let hint = escape_html(&hint);
        return if inside {
            let meaning = escape_html(meaning);
            format!("<a class=\"zt-link zt-term\" href=\"#/card/{route}\" data-target=\"{address}\" data-meaning=\"{meaning}\" title=\"{hint}\">{label}</a>")
        } else {
            format!("<span class=\"zt-link zt-term outside\" title=\"{hint} · {OUTSIDE}\">{label}</span>")
        };
    }
    let title = escape_html(&link_title(snapshot, target));
    let facet = snapshot.by_address.get(target).and_then(|card| card.facet.as_ref());
    let head = match facet {
        Some(facet) => format!(
            "<span class=\"zt-link-addr zt-link-facet\">{}</span>",
            escape_html(facet.id())
        ),
        None => format!("<span class=\"zt-link-addr\">{address}</span>"),
    };
    // An untitled Connection root shows its address alone, as in the live page.
    let body = if title.is_empty() { head } else { format!("{head}<span class=\"zt-link-title\">{title}</span>") };
    match (inside, facet.is_some()) {
        (true, true) => {
            format!("<a class=\"zt-link\" href=\"#/card/{route}\" data-target=\"{address}\" title=\"{address}\">{body}</a>")
        }
        (true, false) => format!("<a class=\"zt-link\" href=\"#/card/{route}\" data-target=\"{address}\">{body}</a>"),
        (false, _) => format!(
            "<span class=\"zt-link outside\" title=\"{address} · {OUTSIDE}\">{body}</span>"
        ),
    }
}

/// The word a Term use shows: its authored label, or the target address when the stored macro has
/// no label, so the reader always has an accessible word rather than an invisible Link.
fn term_label<'a>(link: &ClassifiedLink<'a>) -> &'a str {
    link.label
        .filter(|label| !label.trim().is_empty())
        .unwrap_or(link.target)
}

/// Why a broken Term use is unusable, in the reader's words (S13, #156; design 15.2).
fn term_broken_note(reason: BrokenReason) -> &'static str {
    match reason {
        BrokenReason::Missing => "missing",
        BrokenReason::NotHead => "not a Term head",
    }
}

fn str_field(body: &Value, name: &str) -> Result<String> {
    body.get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .with_context(|| format!("missing `{name}` field"))
}

/// The exact Lock a Lock action names. A Lock id is required; a server-side Lock id is never guessed.
fn lock_id_field(body: &Value) -> Result<i64> {
    body.get("lock_id")
        .and_then(Value::as_i64)
        .with_context(|| "missing `lock_id` field".to_string())
}

/// A Lock action may name its tree; when it does, it must name the Lock's own tree.
fn check_lock_tree(body: &Value, plan: &Value) -> Result<()> {
    let Some(tree) = body.get("tree").and_then(Value::as_str) else {
        return Ok(());
    };
    if plan["root"].as_str() == Some(tree) {
        Ok(())
    } else {
        bail!(
            "lock {} belongs to tree `{}`, not `{tree}`",
            plan["lock_id"],
            plan["root"].as_str().unwrap_or_default()
        )
    }
}

fn unlock_lines(plan: &Value) -> Vec<String> {
    vec![
        format!(
            "unlock `{}` (lock {})",
            plan["root"].as_str().unwrap_or_default(),
            plan["lock_id"]
        ),
        format!("seal: {}", plan["seal_display"].as_str().unwrap_or_default()),
        format!(
            "releases {} cards and {} pinned targets",
            plan["member_count"], plan["pin_count"]
        ),
        "history stays in the archive; the tree takes new cards again".to_string(),
    ]
}

fn note_lines(plan: &Value) -> Vec<String> {
    vec![
        format!(
            "note on `{}` (lock {})",
            plan["root"].as_str().unwrap_or_default(),
            plan["lock_id"]
        ),
        format!(
            "previous note: {}",
            plan["previous_note"].as_str().unwrap_or("none")
        ),
        format!("new note: {}", plan["note"].as_str().unwrap_or("none")),
        "a note change never reseals the tree".to_string(),
    ]
}

fn base_field(body: &Value) -> Option<&str> {
    body.get("base").and_then(Value::as_str)
}

/// The Workspace for a new tree: the human's unless the request names one.
fn workspace_field(body: &Value) -> Result<Workspace> {
    body.get("workspace")
        .and_then(Value::as_str)
        .map_or(Ok(Workspace::Human), Workspace::parse)
}

/// An optional Card type: `idea`, `event`, `finding`, `model`, or `hub`.
fn type_field(body: &Value) -> Result<Option<CardType>> {
    body.get("type")
        .and_then(Value::as_str)
        .map(CardType::parse)
        .transpose()
}

/// An optional Model facet: absent leaves it alone, `""` or null clears it.
fn facet_field(body: &Value) -> Result<Option<Option<Facet>>> {
    match body.get("facet") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => crate::model::parse_optional(value).map(Some),
        Some(_) => bail!("`facet` must be a string"),
    }
}

/// An optional emphasis: absent leaves it alone, `""` or null clears it.
fn emphasis_field(body: &Value) -> Result<Option<Option<Emphasis>>> {
    match body.get("emphasis") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => crate::model::parse_optional_emphasis(value).map(Some),
        Some(_) => bail!("`emphasis` must be a string"),
    }
}

/// An optional Math form: absent leaves it alone, `""` or null clears it.
fn form_field(body: &Value) -> Result<Option<Option<crate::math::MathForm>>> {
    match body.get("form") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => crate::math::parse_optional_form(value).map(Some),
        Some(_) => bail!("`form` must be a string"),
    }
}

/// An optional Term name: absent preserves, null or a trimmed-empty string clears, a string sets.
fn term_field(body: &Value) -> Result<Option<Option<String>>> {
    crate::term::parse_field(body.get("term"))
}

/// A Term name belongs only to a Term Card; a supplied name on another type is an invalid field.
fn term_for_type(body: &Value, card_type: CardType) -> Result<Option<String>> {
    let term = term_field(body)?.flatten();
    crate::term::ensure_on_type(term.as_deref(), card_type)?;
    Ok(term)
}

fn confirm_field(body: &Value) -> Option<&str> {
    body.get("confirm").and_then(Value::as_str)
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn parse_query(query: &str) -> BTreeMap<String, String> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 3 <= bytes.len() => {
                match std::str::from_utf8(&bytes[index + 1..index + 3])
                    .ok()
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                {
                    Some(byte) => {
                        decoded.push(byte);
                        index += 2;
                    }
                    None => decoded.push(b'%'),
                }
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn respond_text(request: Request, status: u16, content_type: &str, body: String) {
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(header("Content-Type", content_type))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header(
            "Content-Security-Policy",
            "default-src 'self'; img-src 'self' https: data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'",
        ));
    request.respond(response).ok();
}

/// A static asset of the GUI page, such as KaTeX and its fonts.
fn respond_asset(request: Request, content_type: &str, body: &[u8]) {
    let response = Response::from_data(body.to_vec())
        .with_header(header("Content-Type", content_type))
        .with_header(header("Cache-Control", "max-age=86400"))
        .with_header(header("X-Content-Type-Options", "nosniff"));
    request.respond(response).ok();
}

/// An artifact's bytes. They never change (the address is their hash), and an
/// SVG opened on its own is sandboxed so it cannot script the GUI's origin.
fn respond_artifact(request: Request, media_type: &str, body: Vec<u8>) {
    let response = Response::from_data(body)
        .with_header(header("Content-Type", media_type))
        .with_header(header("Cache-Control", "max-age=31536000, immutable"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Cross-Origin-Resource-Policy", "same-origin"))
        .with_header(header(
            "Content-Security-Policy",
            "sandbox; default-src 'none'; style-src 'unsafe-inline'",
        ));
    request.respond(response).ok();
}

/// A chart page, framed only by the GUI page. It may run its own scripts and
/// load libraries over HTTPS, but its policy sandboxes it into an opaque
/// origin: it cannot reach the GUI page or its token, and the API answers no
/// preflights. The sandbox travels with the response rather than the frame's
/// `sandbox` attribute, which some embedded browsers refuse to load.
fn respond_chart(request: Request, port: u16, page: String) {
    let local = format!("http://127.0.0.1:{port} http://localhost:{port}");
    let response = Response::from_string(page)
        .with_header(header("Content-Type", "text/html; charset=utf-8"))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header(
            "Content-Security-Policy",
            &format!(
                "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' {local} https:; style-src 'unsafe-inline' {local} https:; font-src {local} https: data:; img-src {local} https: data: blob:; connect-src https:; frame-ancestors {local}; form-action 'none'; base-uri 'none'"
            ),
        ));
    request.respond(response).ok();
}

/// The overview's trees, with content fingerprints so the page can refetch changed trees (#243).
fn respond_result(request: Request, result: ApiResult) {
    let (status, value) = api_response(result);
    respond_json(request, status, &value);
}

fn respond_raw(request: Request, result: Result<String, ApiError>) {
    match result {
        Ok(text) => respond_text(request, 200, "application/json; charset=utf-8", text),
        Err(error) => respond_result(request, Err(error)),
    }
}

/// An API answer with its HTTP status, including structured conflict details.
fn api_response(result: ApiResult) -> (u16, Value) {
    match result {
        Ok(value) => (200, value),
        Err(error) => {
            if let Some(conflict) = error.conflict {
                return (409, conflict);
            }
            let mut value = json!({ "error": error.message });
            if let Some(code) = error.code {
                value["code"] = json!(code);
            }
            if let Some((key, detail)) = error.detail {
                value[key] = detail;
            }
            if let Some(current) = error.spread_current {
                value["code"] = json!("spread_conflict");
                value["current"] = current;
                return (409, value);
            }
            if let Some(refusal) = error.refusal {
                value["refusal"] = refusal;
                return (409, value);
            }
            if let Some(check) = error.check {
                value["check"] = check;
            }
            (error.status, value)
        }
    }
}

fn respond_json(request: Request, status: u16, value: &Value) {
    respond_text(
        request,
        status,
        "application/json; charset=utf-8",
        value.to_string(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This module's own source text, so a page test can pin the route table it mounts.
    const GUI_RS: &str = include_str!("gui.rs");

    #[test]
    fn query_strings_decode_percent_escapes_and_plus_signs() {
        let query = parse_query("at=0%2F1%7Ca&q=hello+world&bad=%zz");
        assert_eq!(query["at"], "0/1|a");
        assert_eq!(query["q"], "hello world");
        assert_eq!(query["bad"], "%zz");
    }

    #[test]
    fn the_recorded_url_names_its_port() {
        assert_eq!(url_port("http://127.0.0.1:4717/"), Some(4717));
        assert_eq!(url_port("http://example.com:4717/"), None);
        let temp = tempfile::tempdir().expect("temp dir");
        assert_eq!(recorded_url(temp.path()), None);
        fs::write(
            record_path(temp.path()),
            "http://127.0.0.1:5000/
",
        )
        .unwrap();
        assert_eq!(
            recorded_url(temp.path()).as_deref(),
            Some("http://127.0.0.1:5000/")
        );
        clear_record(temp.path());
        assert_eq!(recorded_url(temp.path()), None);
    }

    /// Run one of the page's DOM-free modules (`src/gui/draft.js`, `src/gui/ask.js`) under Node and
    /// answer the JSON its expression prints, the module bound to `bind`. The project already needs
    /// Node for its wiki check and its workflow tools; when Node is missing this answers `None` and
    /// the test says so, so `cargo test` itself needs no extra program.
    fn page_module_js(module: &str, source: &str, bind: &str, expression: &str) -> Option<Value> {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join(module);
        fs::write(&file, source).expect("page module");
        let driver = dir.path().join("driver.mjs");
        let script = format!(
            "import {{ createRequire }} from 'node:module';\n\
             const require = createRequire(import.meta.url);\n\
             const {bind} = require(process.argv[2]);\n\
             process.stdout.write(JSON.stringify(({expression})));\n"
        );
        fs::write(&driver, script).expect("driver");
        let output = match std::process::Command::new("node")
            .arg(&driver)
            .arg(&file)
            .output()
        {
            Ok(output) => output,
            Err(_) => return None,
        };
        assert!(
            output.status.success(),
            "node failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).expect("UTF-8 output");
        Some(
            serde_json::from_str(&text)
                .unwrap_or_else(|error| panic!("driver printed {text:?}: {error}")),
        )
    }

    /// The portable export's service (#257): the page's own DOM-free code, run here on a small
    /// export. `ask` answers one route as the page would ask it.
    fn portable_js(expression: &str) -> Option<Value> {
        let data = "{format:'zt-portable-export',version:2,\
            tree:{id:'K',root:'K',kind:'literature',workspace:'agent',title:'Book'},\
            exported:{archive_revision:7},\
            cards:[\
              {address:'K',edge:'root',kind:'literature',literature_type:'history',type:'idea',title:'Book',text:'',html:'',bibtex:'@book{K}',excerpt:'ex',links:[],term_use_targets:[]},\
              {address:'K/1',edge:'direct',parent:'K',kind:'regular',type:'idea',title:'One',text:'# One\\n\\n见 [[K/2]]',html:'<p>one</p>',links:['K/2'],term_use_targets:[],broken:['Gone']},\
              {address:'K/1|a',edge:'side',parent:'K/1',kind:'regular',type:'idea',title:'Aside',text:'# Aside\\n\\n均衡 [[均衡@K/2|a]] 决定 Price',html:'',links:['K/2|a','Far/1'],term_use_targets:['K/2|a']},\
              {address:'K/1|a|1',edge:'direct',parent:'K/1|a',kind:'regular',type:'idea',title:'Aside next',text:'',html:'',links:['K/1'],term_use_targets:[]},\
              {address:'K/1|b',edge:'side',parent:'K/1',kind:'regular',type:'idea',title:'Bside price',text:'',html:'',links:[],term_use_targets:[]},\
              {address:'K/2',edge:'direct',parent:'K/1',kind:'regular',type:'model',title:'Two',text:'',html:'',links:[],term_use_targets:[],models:['K/2','K/3'],facet:'设定'},\
              {address:'K/2|a',edge:'side',parent:'K/2',kind:'regular',type:'term',term:'均衡',term_role:'card',term_list:'K/2',title:'Term',text:'',html:'',links:[],term_use_targets:[]},\
              {address:'K/3',edge:'direct',parent:'K/2',kind:'regular',type:'model',title:'Three',text:'',html:'',links:[],term_use_targets:[],models:['K/3']}\
            ],\
            models:{'K/2':{head:{address:'K/2',title:'Two'},parts:[],blocks:[]},'K/3':{head:{address:'K/3',title:'Three'},parts:[],blocks:[]}},\
            broken:[{source:'K/1',target:'Gone'}],\
            artifacts:{},charts:{},\
            outside:[{address:'Far/1',title:'Far card',from:['K/1|a']}]}";
        page_module_js(
            "portable-rules.js",
            PORTABLE_RULES_JS,
            "rules",
            &format!(
                "(() => {{ const data = {data}; const ix = rules.open(data); const ask = (url, method = 'GET', body) => rules.respond(ix, method, '/api/' + url, body); return {expression}; }})()"
            ),
        )
    }

    fn draft_js(expression: &str) -> Option<Value> {
        page_module_js("draft.js", DRAFT_JS, "draft", expression)
    }

    /// S16 (#116): the Ask rules — question bounds, the temporary Table, Keep, and the endpoint
    /// recheck — are the page's own DOM-free code (`src/gui/ask.js`), run here rather than described.
    fn ask_js(expression: &str) -> Option<Value> {
        page_module_js("ask.js", ASK_JS, "ZtAsk", expression)
    }

    /// S28 (#121): the feature-switch rules — what the page takes from `/api/overview.features`,
    /// which command and key belong to which feature — are the page's own DOM-free code
    /// (`src/gui/features.js`), run here rather than described.
    fn features_js(expression: &str) -> Option<Value> {
        page_module_js("features.js", FEATURES_JS, "ZtFeatures", expression)
    }

    /// S01 (#124): the Tree Lock page rules — the seal's short form, the note bound, when a dialog's
    /// plan is still current, what a route's answer means, how a refusal reads, and the panel's
    /// grouping — are the page's own DOM-free code (`src/gui/lock.js`), run here rather than described.
    fn lock_js(expression: &str) -> Option<Value> {
        page_module_js("lock.js", LOCK_JS, "ZtLock", expression)
    }

    /// The Connection-tree page rules (`src/gui/connections.js`, proposal §9.1), run under Node.
    fn connections_js(expression: &str) -> Option<Value> {
        page_module_js("connections.js", CONNECTIONS_JS, "C", expression)
    }

    /// Review finding P1.8: the portable viewer answers the station view's reads from a version-3
    /// Connection-tree export (stations by local ID, connections, Missing mounts) and refuses writes.
    #[test]
    fn the_portable_viewer_reads_a_connection_tree_export_offline() {
        let Some(value) = page_module_js(
            "portable-rules.js",
            PORTABLE_RULES_JS,
            "R",
            "(() => {
               const data = { format: 'zt-portable-export', version: 3,
                 tree: { id: '~1', root: '~1', kind: 'connection', workspace: 'agent', title: 'Map' },
                 cards: [{ address: '~1', title: 'Map', text: '# Map\\n' }, { address: 'Hart1995', title: 'Firms', text: '# Firms\\n' }],
                 connection_tree: { handle: '~1', purpose: null,
                   stations: [
                     { station: 's1', coord: '~1/0', edge: 'root', parent: null, address: '~1', title: 'Map', state: 'in-package', origin: 'native' },
                     { station: 's2', coord: '~1/1', edge: 'direct', parent: 's1', address: 'Hart1995', title: 'Firms', state: 'in-package', origin: 'mount', gloss: 'Here.' },
                     { station: 's3', coord: '~1/1|a', edge: 'side', parent: 's2', address: 'Gone/1', title: 'Gone', state: 'missing', detail: 'Missing mount (deleted in archive)' } ],
                   connections: [{ from: 's3', to: 's2', direction: 'directed', relation_label: 'uses', state: 'in-package local assertion', provenance: 'In this tree · ~1' }] } };
               const ix = R.open(data);
               const post = (tool, args) => R.respond(ix, 'POST', '/api/connection', { tool, args });
               return {
                 refusal: R.refusal(data),
                 tree: post('get_connection_tree', { tree: '~1' }).body,
                 place: post('list_placements', { at: 'place:s2' }).body,
                 write: post('connect_placements', {}).status,
                 href: R.keepAttr('a', 'href', '#/place/s2'),
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(value["refusal"], Value::Null, "a version-3 Connection-tree export opens");
        assert_eq!(value["tree"]["placements"].as_array().unwrap().len(), 3);
        assert_eq!(value["tree"]["placements"][2]["status"], "missing");
        assert_eq!(value["tree"]["placements"][2]["ordinal"], 1);
        assert_eq!(value["tree"]["connections"][0]["sentence"], "Gone uses Firms");
        assert_eq!(value["place"]["placements"][0]["gloss"], "Here.");
        assert_eq!(value["place"]["home"], "Hart1995");
        assert_eq!(value["write"], 409, "writes are not offline");
        assert_eq!(value["href"], true, "a station bookmark stays a link offline");
    }

    #[test]
    fn slice6_connections_and_portable_rules_support_literature_subtrees() {
        let Some(conn_val) = connections_js(
            "(() => {
               const crossings = {
                 'Hart1995~1': {
                   stations: [
                     { placement_id: 'c1', coord: 'Hart1995~1/1', target_coord_ids: ['book-occ-1'] },
                     { placement_id: 'c2', coord: 'Hart1995~1/2', target_coord_ids: ['book-occ-1'] },
                   ],
                   exits_by_coord: { c1: 2, c2: 1 },
                 },
               };
               return {
                 trees: [
                   C.treeOf('Hart1995~1'),
                   C.treeOf('Hart1995~1/2'),
                   C.treeOf('Hart1995~1#4'),
                   C.treeOf('Hart1995/1'),
                   C.treeOf('~7#4'),
                   C.treeOf('Hart1995~1/2|a'),
                 ],
                 roles: [
                   C.roleOf('Hart1995~1'),
                   C.roleOf('Hart1995~1/2'),
                   C.roleOf('Hart1995~1#4'),
                   C.roleOf('Hart1995'),
                   C.roleOf('10/1'),
                   C.roleOf('~7/2|a'),
                   C.roleOf('Hart1995~01'),
                   C.roleOf('Hart1995~1#4/2'),
                 ],
                 exits: C.exitsAt(crossings, 'book-occ-1'),
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(
            conn_val["trees"],
            json!(["Hart1995~1", "Hart1995~1", "Hart1995~1", "Hart1995", "~7", "Hart1995~1"])
        );
        assert_eq!(
            conn_val["roles"],
            json!(["connection", "connection", "connection", "literature", "topic", "connection", "literature", "literature"])
        );
        let exits = conn_val["exits"].as_array().unwrap();
        assert_eq!(exits.len(), 1, "one crossing tree: {conn_val}");
        assert_eq!(exits[0]["tree"], "Hart1995~1");
        assert_eq!(exits[0]["n"], 3, "sum of exits across matching crossing stations");
        assert_eq!(exits[0]["stations"], json!(["c1", "c2"]));

        // #9/#10 JS parity checks: reserved cite keys, i64 overflow, invalid `|` on handles or `/0|a`,
        // and filtering out zero-exit stations from exitsAt choices.
        let Some(edge_js) = connections_js(
            "(() => {
               const crossings = {
                 'Hart1995~1': {
                   stations: [
                     { placement_id: 'live-exit', coord: 'Hart1995~1/1', target_coord_ids: ['book-occ-1'] },
                     { placement_id: 'zero-exit', coord: 'Hart1995~1/2', target_coord_ids: ['book-occ-1'] },
                   ],
                   exits_by_coord: { 'live-exit': 2, 'zero-exit': 0 },
                 },
               };
               return {
                 invalidRoles: ['CON~1', 'com1~2', 'Hart1995~9223372036854775808', 'Hart1995~1#4|a', 'Hart1995~1/0|a']
                   .map((s) => C.roleOf(s)),
                 validRole: C.roleOf('Hart1995~1/1|a'),
                 exits: C.exitsAt(crossings, 'book-occ-1'),
               };
             })()",
        ) else {
            return;
        };
        assert!(
            edge_js["invalidRoles"].as_array().unwrap().iter().all(|r| r != "connection"),
            "invalid handles/paths must not classify as connection: {edge_js}"
        );
        assert_eq!(edge_js["validRole"], "connection");
        assert_eq!(
            edge_js["exits"],
            json!([{"tree": "Hart1995~1", "n": 2, "stations": ["live-exit"]}]),
            "zero-exit station must not be offered in chooser: {edge_js}"
        );

        let Some(port_val) = page_module_js(
            "portable-rules.js",
            PORTABLE_RULES_JS,
            "R",
            "(() => {
               const data = {
                 format: 'zt-portable-export',
                 version: 4,
                 tree: { id: 'Hart1995~1', root: 'Hart1995~1', kind: 'connection', workspace: 'human', title: 'Reading line' },
                 cards: [
                   { address: 'Hart1995~1', title: 'Reading line', text: '# Reading line\\n', tree_id: 'tid-sub', card_id: 'cid-sub' },
                   { address: 'Hart1995~1#4', title: 'Sub Note', text: 'Refers [[Hart1995~1#4]].\\n', tree_id: 'tid-sub', card_id: 'cid-note' },
                   { address: 'Hart1995', title: 'Firms', text: '# Firms\\n', workspace: 'agent', tree_id: 'tid-book', card_id: 'cid-book' },
                 ],
                 connection_tree: {
                   handle: 'Hart1995~1',
                   purpose: 'Bridge',
                   stations: [
                     { station: 's1', coord: 'Hart1995~1/0', edge: 'root', parent: null, address: 'Hart1995~1', title: 'Reading line', state: 'in-package', origin: 'native' },
                     { station: 's2', coord: 'Hart1995~1/1', edge: 'direct', parent: 's1', address: 'Hart1995~1#4', title: 'Sub Note', state: 'in-package', origin: 'native' },
                     { station: 's3', coord: 'Hart1995~1/2', edge: 'direct', parent: 's2', address: 'Hart1995', title: 'Firms', state: 'in-package', origin: 'mount' },
                   ],
                   connections: [],
                 },
               };
               const ix = R.open(data);
               const post = (tool, args) => R.respond(ix, 'POST', '/api/connection', { tool, args });
               const get = (route, at) => R.respond(ix, 'GET', `/api/${route}?at=${encodeURIComponent(at)}`).body;
               return {
                 refusal: R.refusal(data),
                 own: post('get_connection_tree', { tree: 'Hart1995~1' }),
                 ownStation: post('get_connection_tree', { tree: 'Hart1995~1/2' }).status,
                 other: post('get_connection_tree', { tree: 'Absent~5' }),
                 stationOther: post('get_connection_tree', { tree: 'Absent~5/1' }),
                 parent: post('get_tree_coordinates', { tree: 'Hart1995' }).status,
                 native: get('card', 'Hart1995~1#4'),
                 station: get('resolve', 'Hart1995~1/2'),
                 ancestor: get('resolve', 'Hart1995~1#9').ancestor,
                 linkFacts: R.linkFacts('#/card/card-a', 'Hart1995~1#4'),
                 stationLink: R.linkFacts('#/card/card-a', 'Hart1995~1/2'),
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(port_val["refusal"], Value::Null, "version-4 literature subtree export opens");
        assert_eq!(port_val["own"]["status"], 200, "{port_val}");
        assert_eq!(port_val["ownStation"], 200);
        assert_eq!(port_val["other"]["status"], 404, "absent subtree must be refused offline: {port_val}");
        assert_eq!(port_val["stationOther"]["status"], 404, "absent subtree station must be refused offline: {port_val}");
        assert_eq!(port_val["parent"], 404, "only the requested subtree is packaged");
        assert_eq!(port_val["native"]["home_tree_key"], "Hart1995~1");
        assert_eq!(port_val["native"]["home_role"], "connection");
        assert_eq!(port_val["station"]["coord_id"], "s3");
        assert_eq!(port_val["station"]["address"], "Hart1995");
        assert_eq!(port_val["ancestor"], "Hart1995~1");
        assert_eq!(port_val["linkFacts"]["target"], "Hart1995~1#4");
        assert_eq!(port_val["stationLink"]["target"], "card-a", "a station path is not a Handle hint");

        // Portable v4 standalone `~7` still accepts `"7"` shorthand and rejects invalid/foreign targets.
        let Some(port_edge) = page_module_js(
            "portable-rules.js",
            PORTABLE_RULES_JS,
            "R",
            "(() => {
               const data = {
                 format: 'zt-portable-export',
                 version: 4,
                 tree: { id: '~7', root: '~7', kind: 'connection', workspace: 'agent', title: 'Map' },
                 cards: [{ address: '~7', title: 'Map', text: '# Map\\n' }],
                 connection_tree: {
                   handle: '~7',
                   purpose: null,
                   stations: [
                     { station: 's1', coord: '~7/0', edge: 'root', parent: null, address: '~7', title: 'Map', state: 'in-package', origin: 'native' },
                   ],
                   connections: [],
                 },
               };
               const ix = R.open(data);
               return {
                 shorthand: R.respond(ix, 'POST', '/api/connection', { tool: 'get_connection_tree', args: { tree: '7' } }).status,
                 badHandle: R.linkFacts('#/card/card-a', 'CON~1').target,
                 badSide: R.linkFacts('#/card/card-a', 'Hart1995~1#4|a').target,
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(port_edge["shorthand"], 200, "{port_edge}");
        assert_ne!(port_edge["badHandle"], "CON~1");
        assert_ne!(port_edge["badSide"], "Hart1995~1#4|a");
    }

    #[test]
    fn the_portable_export_indexes_occurrences_by_card_id_for_foreign_mounts() {
        let Some(value) = page_module_js(
            "portable-rules.js",
            PORTABLE_RULES_JS,
            "rules",
            r#"(() => {
                const mount = { address: 'B/2', card_id: 'c-foreign', title: 'Foreign',
                  edge: 'direct', origin: 'mount', is_filing: false };
                const data = {
                  format: 'zt-portable-export', version: 4,
                  tree: { id: 'B~1', root: 'B~1', kind: 'connection', workspace: 'human', title: 'Map' },
                  cards: [
                    { address: 'B~1', card_id: 'c-root', title: 'Map', text: '' },
                    { address: 'B/2', card_id: 'c-foreign', title: 'Foreign', text: '', workspace: 'agent' },
                  ],
                  coordinates: [
                    { coord_id: 'root', coord: 'B~1/0', address: 'B~1', edge: 'root', origin: 'native', title: 'Map' },
                    { ...mount, coord_id: 's1', coord: 'B~1/1', parent: 'root' },
                    { ...mount, coord_id: 's2', coord: 'B~1/2', parent: 's1' },
                    { coord_id: 's3', coord: 'B~1/3', parent: 's2', edge: 'direct', origin: 'mount',
                      address: 'B/3', card_id: 'c-gone', title: 'Gone', status: 'missing', is_filing: false },
                  ],
                };
                const ix = rules.open(data);
                const post = (tool, args) => rules.respond(ix, 'POST', '/api/connection', { tool, args });
                const tree = post('get_connection_tree', { tree: 'B~1' });
                const occurrences = ix.occurrencesByCardId;
                const foreign = occurrences?.get('c-foreign');
                const missing = occurrences?.get('c-gone');
                const card = rules.respond(ix, 'GET', '/api/card?at=B%2F2&places=1');
                const listLookups = [];
                if (occurrences instanceof Map) {
                  const get = occurrences.get.bind(occurrences);
                  occurrences.get = (cardId) => {
                    listLookups.push(cardId);
                    return get(cardId);
                  };
                }
                const listed = post('list_coordinates', { at: 'B/2' });
                return {
                  treeStatus: tree.status,
                  isMap: occurrences instanceof Map,
                  foreignIds: foreign?.map((p) => p.coord_id),
                  missingIds: missing?.map((p) => p.coord_id),
                  cardStatus: card.status,
                  places: card.body.places?.map((p) => [p.coord_id, p.status, p.is_filing]),
                  listStatus: listed.status,
                  listUsesCardId: listLookups.includes('c-foreign'),
                  listed: listed.body.coordinates,
                  foreign,
                };
              })()"#,
        ) else {
            return;
        };
        assert_eq!(value["treeStatus"], 200);
        assert_eq!(value["isMap"], true, "portable occurrences are indexed by Card ID");
        assert_eq!(value["foreignIds"], json!(["s1", "s2"]));
        assert_eq!(value["missingIds"], json!(["s3"]));
        assert_eq!(value["cardStatus"], 200);
        assert_eq!(
            value["places"],
            json!([["s1", "live", false], ["s2", "live", false]])
        );
        assert_eq!(value["listStatus"], 200);
        assert_eq!(value["listUsesCardId"], true);
        assert_eq!(value["listed"], value["foreign"]);
    }

    #[test]
    fn slice6_switcher_revision_crossings_and_portable_foreign_routing_behave_in_dom() {
        let Some(value) = connections_js(
            &format!(
                r##"(() => {{
                  const app = {app};
                  function slice(prefix, end) {{
                    const start = app.indexOf(prefix);
                    if (start < 0) throw new Error('missing: ' + prefix);
                    const stop = app.indexOf(end, start);
                    if (stop < 0) throw new Error('missing end: ' + end);
                    return app.slice(start, stop);
                  }}
                  const helpers = [
                    '  const CONN = C;',
                    '  let archiveReadGeneration = 0;',
                    '  const TREE_KIND_LABEL = {{ topic: "Topic", literature: "Literature", connection: "Connection" }};',
                    '  const untitledRoot = (card) => !!card && C.roleOf(card.address) === "connection" && C.treeOf(card.address) === card.address && (!card.title || card.title === card.address);',
                    '  const connMenuTree = (t) => t;',
                    // GUI-05: + opens a title dialog; this one submits it with no title or purpose.
                    '  const newTreeDialog = (book, workspace, create) => create({{ title: "", purpose: "" }});',
                    slice('  async function newConnectionTree(', '  /** Clear a Connection root'),
                    slice('  function parentTreeContext(', '  let subtreePicker;'),
                    slice('  const subtreeTabLabel =', '  async function mountInSubtree('),
                    slice('  let crossingSourceSignature;', '  function crossingExits('),
                  ].join('\n');
                  const calls = [];
                  const created = [];
                  const bar = {{
                    hidden: true, children: [],
                    replaceChildren(...kids) {{ this.children = kids.flat().filter(Boolean); }},
                    querySelectorAll() {{ return []; }},
                  }};
                  const select = {{
                    hidden: true, value: '', options: [],
                    replaceChildren(...opts) {{ this.options = opts.flat().filter(Boolean); }},
                  }};
                  const h = (tag, attrs = {{}}, ...kids) => ({{
                    tag, ...attrs, children: kids.flat().filter(Boolean),
                  }});
                  const parent = {{ kind: 'literature', tree_id: 'tid-b', tree: 'Smith2024', title: 'Firms' }};
                  const child = {{
                    tree_id: 'tid-s1', tree: 'Smtih2024~1', subtree_num: 1, attached_tree_id: 'tid-b',
                    attached_to: 'Smith2024', title: 'Arguments', workspace: 'human', purpose: 'Compare', counts: '0',
                  }};
                  const state = {{
                    mode: 'map', workspace: 'human', navigation: 1, conn: null,
                    tree: {{ ...parent, role: 'literature', archive_revision: 1, crossings: {{}} }},
                    connListing: {{ connectionListWrites: 1, trees: [child] }},
                    overview: {{ revision: 1, trees: [parent] }},
                    overviewTreesById: new Map([['tid-b', parent]]),
                    connectionTreesById: new Map([['tid-s1', child]]),
                    subtreesByParentId: new Map([['tid-b', [child]]]),
                    crossSourceTreeId: 'tid-s1', crossEdges: true,
                  }};
                  const fn = new Function('PORTABLE', 'C', 'state', 'h', '$', 'connApi', 'refresh', 'toast', 'openConnTree', 'treeMenu', 'go', 'onMap', 'actionSubject', 'notInPortable', 'openSubtreePicker', 'fail', 'connWrite', 'spreads', 'setMode', 'applyTreeInk', 'treeAppearanceSignature', `
                    ${{helpers}}
                    return {{ parentTreeContext, renderSubtreeSwitcher, renderCrossingSource }};
                  `);
                  const api = fn(
                    false, C, state, h,
                    (sel) => sel === '#subtree-switcher' ? bar : sel === '#cross-source' ? select : {{ scrollLeft: 0, clientWidth: 400 }},
                    async (tool, args) => {{ calls.push([tool, args]); return {{ tree: 'Smith2024~2' }}; }},
                    async () => {{}}, () => {{}}, (t) => created.push(t),
                    {{ wire: (el) => el }}, () => {{}}, () => true, () => ({{ kind: 'card' }}), () => false, () => {{}}, (e) => {{ throw e; }},
                    async () => ({{}}), {{ cards: () => [] }}, () => {{}}, (el) => el, () => null,
                  );
                  api.renderSubtreeSwitcher(api.parentTreeContext());
                  // An unrelated archive write leaves the existing listing and switcher usable.
                  state.overview = {{ ...state.overview, revision: 2 }};
                  api.renderSubtreeSwitcher(api.parentTreeContext());
                  const newBtn = bar.children[bar.children.length - 1];
                  newBtn.onclick();
                  const strip = bar.children[0];
                  const subTabTooltip = strip.children[1].title;
                  api.renderCrossingSource();
                  return {{
                    disabled: newBtn.disabled,
                    calls,
                    subTabTooltip,
                    sourceOptions: select.options.map((o) => [o.value, o.text]),
                    appPortableHomeTree: /PORTABLE\s*\?\s*\(overview\?\.trees\?\.\[0\]\?\.tree\s*\?\?\s*card\.tree\)/.test(app),
                  }};
                }})()"##,
                app = json!(APP_JS),
            ),
        ) else {
            return;
        };
        assert_eq!(value["disabled"], false, "{value}");
        assert_eq!(
            value["calls"],
            json!([["create_connection_tree", { "workspace": "human", "attached_to": "tid-b" }]]),
            "switcher creation must send the parent ID with a still-current listing: {value}"
        );
        let tip = value["subTabTooltip"].as_str().unwrap();
        assert!(tip.contains("Smtih2024~1") && tip.contains("Arguments"), "tooltip must retain issued Handle: {tip}");
        assert!(
            value["sourceOptions"].as_array().unwrap().iter().any(|o| o[0] == "tid-s1"),
            "zero-crossing attached child must stay selectable in #cross-source: {value}"
        );
        assert_eq!(value["appPortableHomeTree"], true);
    }

    #[test]
    fn the_connection_map_outlines_stations_and_shows_focused_connections_only() {
        let Some(value) = connections_js(
            "(() => {
               const st = [
                 { placement_id: 'r', edge: 'root', coord: '~7/0' },
                 { placement_id: 'b', edge: 'direct', parent_id: 'a', coord: '~7/2' },
                 { placement_id: 'a', edge: 'direct', parent_id: 'r', coord: '~7/1' },
                 { placement_id: 's2', edge: 'side', parent_id: 'a', ordinal: 2, coord: '~7/1|b' },
                 { placement_id: 's1', edge: 'side', parent_id: 'a', ordinal: 1, coord: '~7/1|a' },
               ];
               const edges = [
                 { connection_id: 'e1', direction: 'directed', from: { placement_id: 'b', title: 'Hart' }, to: { placement_id: 'a', title: 'Grossman' }, relation_label: 'relaxes', provenance: 'In this tree · ~7' },
                 { connection_id: 'e2', direction: 'neutral', from: { placement_id: 's1', title: 'X' }, to: { placement_id: 's2', title: 'Y' } },
               ];
               return {
                 order: C.outline(st).map((r) => [r.coord, r.depth]),
                 focus: C.focusEdges(edges, 'a', false).map((e) => [e.connection_id, e.role]),
                 overlay: C.focusEdges(edges, 'a', true).map((e) => e.connection_id),
                 sentence: C.sentence(edges[0]),
                 neutral: C.sentence(edges[1]),
                 prov: [C.provenance(edges[0]), C.provenance({ carrier: 'BookB/5|a|2' })],
                 counts: [...C.counts(edges).entries()].sort(),
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(
            value["order"],
            json!([["~7/0", 0], ["~7/1", 1], ["~7/1|a", 2], ["~7/1|b", 2], ["~7/2", 1]]),
            "the root's Direct chain stands as top-level peers; Side branches indent"
        );
        assert_eq!(value["focus"], json!([["e1", "incoming"]]), "only the focused station's connections by default");
        assert_eq!(value["overlay"], json!(["e1", "e2"]));
        assert_eq!(value["sentence"], "Hart relaxes Grossman");
        assert_eq!(value["neutral"], "X — Y", "a neutral pair makes no claim");
        assert_eq!(value["prov"], json!(["In this tree · ~7", "In the Card · BookB/5|a|2"]));
        assert_eq!(value["counts"], json!([["a", 1], ["b", 1], ["s1", 1], ["s2", 1]]));
    }

    /// One Map for every tree role: a Connection tree's stations become Map cards keyed by
    /// coordinate, each with its Home appearance. Automatic hues are stable across views and
    /// can collide. The tree's own Cards wear the Literature colour.
    #[test]
    fn a_connection_tree_maps_onto_the_card_map_coloured_by_home_tree() {
        let Some(value) = connections_js(
            "(() => {
               const hostId = '00000000-0000-4000-8000-000000000003';
               const homeId = '00000000-0000-4000-8000-0000000000ab';
               const otherId = '00000000-0000-4000-8000-00000000002b';
               const tree = { tree: '~3', tree_id: hostId, title: 'T', styles: {
                 revisit: { style_id: 'revisit', fill: '#f7d6dc' }, teal: { style_id: 'teal', edge: '#0f766e' },
               }, placements: [
                 { placement_id: 'r', edge: 'root', coord: '~3/0', home_address: '~3', title: 'T' },
                 { placement_id: 'a', edge: 'direct', parent_id: 'r', coord: '~3/1', home_address: '~2#1',
                   home_tree_key: 'Hart1995', home_tree_id: homeId, home_role: 'literature', home_hue: 190,
                   style_ids: ['revisit'], tree_style_id: 'teal',
                   type: 'model', facet: '结果', emphasis: 'core', level: 'E3', form: 'theory',
                   origin: 'mount', status: 'live', gloss: 'why' },
                 { placement_id: 'b', edge: 'direct', parent_id: 'a', coord: '~3/2', home_address: 'Will1985/1',
                   home_tree_key: 'Will1985', home_tree_id: otherId, home_role: 'literature', origin: 'mount', status: 'live' },
                 { placement_id: 's', edge: 'side', parent_id: 'b', ordinal: 1, coord: '~3/2|a', home_address: '~3#1',
                   home_tree_key: '~3', home_tree_id: hostId, home_role: 'connection', origin: 'mount', status: 'live' },
                 { placement_id: 'm', edge: 'direct', parent_id: 'b', coord: '~3/3', home_address: 'Gone/4', origin: 'mount', status: 'missing' },
               ], connections: [
                 { direction: 'directed', from: { placement_id: 'b' }, to: { placement_id: 'a' } },
                 { direction: 'neutral', from: { placement_id: 's' }, to: { placement_id: 'a' } },
               ] };
               const m = C.mapTree(tree);
               const by = Object.fromEntries(m.cards.map((c) => [c.address, c]));
               const f = C.focusCard(m, '~3/1');
               const {station, facet, emphasis, level, form} = by['~3/1'];
               const hue = C.treeHue(homeId, 'literature');
               return {
                 tree: m.tree, root: m.root,
                 outline: m.cards.map((c) => [c.address, c.parent, c.edge]),
                 links: [by['~3/2'].links, by['~3/1'].links, by['~3/1'].inbound],
                 roles: m.cards.map((c) => c.station.role),
                 own: [by['~3/0'].station.hue, by['~3/2|a'].station.hue, C.OWN_HUE],
                 appearance: { home: station.home, key: station.homeTreeKey, id: station.homeTreeId, hue: station.hue,
                   foreign: station.foreign, facet, emphasis, level, form },
                 repeatForeign: by['~3/2|a'].station.foreign,
                 hashed: [hue, by['~3/2'].station.hue, C.treeHue(homeId.toUpperCase(), 'literature'), C.treeHue(homeId, 'literature')],
                 gloss: by['~3/1'].station.gloss, missing: by['~3/3'].station.status,
                 focus: [f.address, f.outbound.map((l) => l.address), f.inbound_near],
                 trees: [C.treeOf('~3#1'), C.treeOf('Hart1995/2|a'), C.roleOf('12'), C.roleOf('~9')],
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(value["tree"], "conn:~3", "a mapped tree never shares an id with a real tree");
        assert_eq!(value["root"], "~3/0");
        assert_eq!(
            value["outline"],
            json!([["~3/0", null, "root"], ["~3/1", "~3/0", "direct"], ["~3/2", "~3/1", "direct"], ["~3/2|a", "~3/2", "side"], ["~3/3", "~3/2", "direct"]])
        );
        assert_eq!(value["links"], json!([["~3/1"], ["~3/2|a"], 2]), "a neutral connection runs both ways");
        assert_eq!(value["roles"], json!(["connection", "literature", "literature", "connection", "literature"]));
        assert_eq!(value["own"][0], value["own"][2]);
        assert_eq!(value["own"][1], value["own"][2], "same-tree repeats wear their tree's own hue");
        assert_eq!(value["repeatForeign"], false);
        let home = "00000000-0000-4000-8000-0000000000ab";
        let other = "00000000-0000-4000-8000-00000000002b";
        let hue = card_style::tree_hue(home, crate::coord::TreeRole::Literature);
        let other_hue = card_style::tree_hue(other, crate::coord::TreeRole::Literature);
        assert_eq!(value["hashed"], json!([hue, other_hue, hue, hue]));
        assert_eq!(value["appearance"], json!({
            "home": "~2#1", "key": "Hart1995", "id": home, "hue": 190, "foreign": true,
            "facet": "结果", "emphasis": "core", "level": "E3", "form": "theory",
        }));
        assert_eq!(value["gloss"], "why");
        assert_eq!(value["missing"], "missing");
        assert_eq!(value["focus"], json!(["~3/1", ["~3/2|a"], ["~3/2", "~3/2|a"]]));
        assert_eq!(value["trees"], json!(["~3", "Hart1995", "topic", "connection"]));
    }

    #[test]
    fn portable_styles_preserve_the_live_smith_mounts_and_ignore_invalid_decorations() {
        let body = r##"
            const diamond = '<svg viewBox="0 0 24 24"><path d="M12 2 L22 12 L12 22 L2 12 Z" fill="currentColor"/></svg>';
            const book = '<svg viewBox="0 0 24 24"><rect x="4" y="3" width="16" height="18" fill="currentColor"/></svg>';
            const icon = { name: 'Diamond', svg: diamond };
            const revisit = { name: 'Revisit', fill: '#f7d6dc', edge: '#8b1e2f', svg: diamond };
            const surface = { name: 'Focus', fill: '#fef3c7' };
            const teal = { name: 'Teal', fill: '#99f6e4', edge: '#0f766e', svg: book };
            const bindings = ['icon', 'revisit', 'surface'];
            const host = { id: '~7', tree_id: 'host', root: '~7', kind: 'connection', title: 'Example', workspace: 'agent' };
            const home = { home_tree_key: 'Smith2024', home_tree_id: 'smith', home_role: 'literature' };
            const model = { type: 'model', facet: '结果', emphasis: 'core', level: 'E3', form: 'theory' };
            const card = { address: 'Smith2024/3', title: 'Claim', text: '# Claim\n\nEvidence.', html: '<p>Evidence.</p>', ...model, ...home };
            const coords = [
              { coord_id: 'root', coord: '~7/0', edge: 'root', address: '~7', title: 'Example' },
              { coord_id: 'first', coord: '~7/1', edge: 'direct', parent: 'root', address: card.address, title: card.title, ...home },
              { coord_id: 'second', coord: '~7/1|a', edge: 'side', parent: 'first', address: card.address, title: card.title, gloss: 'Second mount', ...home },
            ];
            const data = {
              format: 'zt-portable-export', version: 4, tree: host,
              cards: [{ address: '~7', title: 'Example', text: '# Example\n' }, card], coordinates: coords,
              appearance: { version: 2, styles: { icon, revisit, surface, teal },
                card_styles: { [card.address]: bindings },
                tree_styles: { Smith2024: 'teal' }, tree_hues: { Smith2024: 164, '~7': 36 } },
            };
            const ask = (ix, path, method = 'GET', body) => R.respond(ix, method, '/api/' + path, body);
            const offline = (data) => ask(R.open(data), 'connection', 'POST', {
              tool: 'get_connection_tree', args: { tree: '~7' },
            }).body;
            const style = (styles, id) => {
              const s = styles[id];
              return s ? [id, s.name, s.fill ?? null, s.edge ?? null, s.svg ?? null] : null;
            };
            const cardStyles = (row, styles) => row.style_ids.map((id) => style(styles, id));
            const mounts = (tree) => {
              const rows = new Map(tree.coordinates.map((p) => [p.coord, p]));
              return C.mapTree(tree).cards.filter((c) => c.station.foreign).map((c) => {
                const row = rows.get(c.address);
                return {
                  coord: c.address, parent: c.parent, edge: c.edge, gloss: c.station.gloss, home: c.station.home,
                  key: c.station.homeTreeKey, role: c.station.role, hue: c.station.hue,
                  cardStyles: cardStyles(row, tree.styles), treeStyle: style(tree.styles, row.tree_style_id),
                  model: [c.type, c.facet, c.emphasis, c.level, c.form],
                };
              });
            };
            const definitions = Object.fromEntries(Object.entries({ icon, revisit, surface, teal })
              .map(([id, style]) => [id, { style_id: id, ...style }]));
            const live = { tree: '~7', tree_id: host.tree_id, styles: definitions, coordinates: coords.map((p) => ({
              ...p, parent_coord_id: p.parent, home_address: p.address, status: 'live',
              ...(p.edge !== 'root' ? { ...model, home_hue: 164,
                style_ids: bindings, tree_style_id: 'teal' } : { style_ids: [], tree_style_id: null }),
            })) };
            const ix = R.open(data);
            const read = (ix) => ask(ix, 'card?at=Smith2024%2F3');
            const before = read(ix);
            const v1Data = { ...data, appearance: {
              version: 1, styles: { surface, teal },
              card_styles: { 'Smith2024/3': 'surface' },
              tree_styles: { Smith2024: 'teal' },
            } };
            const rejected = [
              '<svg viewBox="0 0 24 24"><script>bad()</script></svg>',
              '<svg viewBox="0 0 0 24"><path d="M0 0"/></svg>',
              '<svg viewBox="0 0 24 24"><path d="M0 0" fill="url(#paint)"/></svg>',
            ].map((svg) => {
              const tampered = R.open({ ...data, appearance: {
                ...data.appearance, styles: {
                  icon, surface, teal, revisit: { ...revisit, svg },
                },
              } });
              const answer = read(tampered);
              return [answer.status, answer.body.html, cardStyles(answer.body, answer.body.styles).filter(Boolean),
                !Object.hasOwn(answer.body.styles || {}, 'revisit'), tampered.warnings.length > 0];
            });
            const resolvedBatch = ask(ix, 'resolve?ats=Smith2024%2F3');
            const emptyOverrideData = {
              ...data,
              cards: data.cards.map((c) => (c.address === 'Smith2024/3' ? { ...c, style_id: 'revisit' } : c)),
              coordinates: coords.map((p) => (p.address === 'Smith2024/3' ? { ...p, style_id: 'revisit' } : p)),
              appearance: { ...data.appearance, card_styles: { 'Smith2024/3': [] } },
            };
            const cleared = { ...data, appearance: { ...data.appearance, card_styles: {} } };
            return {
              projected: mounts(offline(data)), live: mounts(live), v1: mounts(offline(v1Data)), rejected,
              before: [before.status, before.body.html, cardStyles(before.body, before.body.styles)],
              cleared: mounts(offline(cleared)),
              batchStyleKeys: Object.keys(resolvedBatch.body.styles || {}).sort(),
              emptyOverride: mounts(offline(emptyOverrideData)),
              readonly: ['styles/create', 'styles/update', 'styles/delete', 'card/styles/add',
                'card/styles/remove', 'card/surface', 'tree/style']
                .map((route) => ask(ix, route, 'POST', {}).status),
              permission: [before.body.can_style_card, before.body.can_style_tree],
            };
        "##;
        let expression = format!(
            "(() => {{ const R = (() => {{ const module = {{ exports: {{}} }};\n{PORTABLE_RULES_JS}\nreturn module.exports; }})(); {body} }})()"
        );
        let Some(value) = connections_js(&expression) else {
            return;
        };
        let mounts = value["projected"].as_array().unwrap();
        assert_eq!(mounts.len(), 2);
        assert_eq!(value["projected"], value["live"]);
        for mount in mounts {
            assert_eq!(mount["key"], "Smith2024");
            assert_eq!(mount["hue"], 164);
            assert_eq!(mount["cardStyles"][0][0], "icon");
            assert_eq!(mount["cardStyles"][0][2], Value::Null);
            assert_eq!(mount["cardStyles"][1][2], "#f7d6dc");
            assert_eq!(mount["cardStyles"][1][3], "#8b1e2f");
            assert_eq!(mount["cardStyles"][2][2], "#fef3c7");
            assert_eq!(mount["cardStyles"][2][4], Value::Null);
            assert_eq!(mount["treeStyle"][2], "#99f6e4");
            assert_eq!(mount["treeStyle"][3], "#0f766e");
            assert_eq!(mount["model"], json!(["model", "结果", "core", "E3", "theory"]));
        }
        assert_eq!(mounts[0]["edge"], "direct");
        assert_eq!(mounts[1]["edge"], "side");
        assert_eq!(mounts[1]["gloss"], "Second mount");
        let legacy_mounts = value["v1"].as_array().unwrap();
        assert_eq!(legacy_mounts.len(), mounts.len());
        for (legacy, current) in legacy_mounts.iter().zip(mounts) {
            assert_eq!(legacy["coord"], current["coord"]);
            assert_eq!(legacy["cardStyles"], json!([current["cardStyles"][2]]));
            assert_eq!(legacy["treeStyle"], current["treeStyle"]);
        }
        assert_eq!(value["before"][0], 200);
        assert_eq!(value["before"][1], "<p>Evidence.</p>");
        assert_eq!(value["before"][2], mounts[0]["cardStyles"]);
        let surviving_styles = json!([mounts[0]["cardStyles"][0], mounts[0]["cardStyles"][2]]);
        for rejected in value["rejected"].as_array().unwrap() {
            assert_eq!(rejected, &json!([200, "<p>Evidence.</p>", surviving_styles, true, true]));
        }
        for mount in value["cleared"].as_array().unwrap() {
            assert_eq!(mount["cardStyles"], json!([]));
            assert_eq!(mount["treeStyle"], mounts[0]["treeStyle"]);
        }
        for mount in value["emptyOverride"].as_array().unwrap() {
            assert_eq!(mount["cardStyles"], json!([]));
        }
        assert_eq!(value["batchStyleKeys"], json!(["icon", "revisit", "surface", "teal"]));
        assert_eq!(value["readonly"], json!([409, 409, 409, 409, 409, 409, 409]));
        assert_eq!(value["permission"], json!([false, false]));
    }

    #[test]
    fn svg_sanitization_and_edge_fill_css_rules_match_across_rust_live_and_portable_js() {
        // Check edge-only tree styles never set --zt-fill, Topic Map handles missing mounts,
        // Model Board concrete chapter b.head shows styles, CSS preserves focus/model/hub borders,
        // and SVG rules reject unsafe opacity / tiny polygons / excessive path commands everywhere.
        let opacity_svg = r#"<svg viewBox="0 0 24 24"><path d="M2 2L22 22" opacity="0.5"/></svg>"#;
        let giant_coord_svg = r#"<svg viewBox="0 0 24 24"><circle cx="1000000001" cy="12" r="2"/></svg>"#;
        let single_point_poly = r#"<svg viewBox="0 0 24 24"><polygon points="12,12"/></svg>"#;
        let long_path = format!(
            r#"<svg viewBox="0 0 24 24"><path d="{}"/></svg>"#,
            std::iter::repeat_n("L 1 1", 260).collect::<Vec<_>>().join(" ")
        );
        let hex_stroke_svg = r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="none" stroke="#123456" stroke-width="2"/></svg>"##;
        let points = std::iter::repeat_n("2 2 8 2 8 8 2 8", 250).collect::<Vec<_>>().join(" ");
        let polygon_svg = format!(
            r#"<svg viewBox="0 0 24 24"><polygon fill="currentColor" points="{points}"/></svg>"#
        );
        assert_eq!(polygon_svg.len(), 4070);
        // The non-ASCII padding exceeds the byte limit while staying below the UTF-16 length limit.
        let oversized_svg = format!("{}{polygon_svg}", "\u{00a0}".repeat(8192));
        assert!(oversized_svg.len() > 16 * 1024);
        assert!(oversized_svg.encode_utf16().count() <= 16 * 1024);

        // Rust validator expectations:
        assert!(crate::card_style::sanitize_svg(opacity_svg).is_ok(), "Rust accepts valid opacity");
        assert!(crate::card_style::sanitize_svg(hex_stroke_svg).is_ok(), "Rust accepts hex stroke");
        assert!(crate::card_style::sanitize_svg(single_point_poly).is_err(), "Rust must reject < 2 point polygon");
        assert!(crate::card_style::sanitize_svg(&long_path).is_err(), "Rust must reject > 256 path commands");
        assert_eq!(crate::card_style::sanitize_svg(&polygon_svg).unwrap(), polygon_svg);
        let oversized_error = crate::card_style::sanitize_svg(&oversized_svg).unwrap_err();
        assert_eq!(oversized_error.to_string(), "SVG input exceeds 16 KiB");

        let rules_body = format!(
            r#"(() => {{
                const R = (() => {{ const module = {{ exports: {{}} }};
{PORTABLE_RULES_JS}
return module.exports; }})();"#,
        ) + &format!(
            r#"
                const data = (svg) => ({{
                  format: 'zt-portable-export', version: 4,
                  tree: {{ id: '~7', tree_id: 'h', root: '~7', kind: 'connection', title: 'X', workspace: 'agent' }},
                  cards: [{{ address: '~7', title: 'X', text: '# X' }}, {{ address: 'B/1', title: 'C', text: '# C', home_tree_key: 'B', home_role: 'literature' }}],
                  coordinates: [{{ coord_id: 'r', coord: '~7/0', edge: 'root', address: '~7' }}, {{ coord_id: 'm', coord: '~7/1', edge: 'direct', parent: 'r', address: 'B/1', home_tree_key: 'B', home_role: 'literature' }}],
                  appearance: {{ version: 2, styles: {{ s: {{ name: 'S', svg }} }}, card_styles: {{ 'B/1': ['s'] }} }}
                }});
                const check = (svg) => R.respond(R.open(data(svg)), 'GET', '/api/card?at=B%2F1').body.styles?.s?.svg ?? null;
                return {{
                  opacity: check({}),
                  giant: check({}),
                  singlePoly: check({}),
                  longPath: check({}),
                  hexStroke: check({}),
                  largePolygon: check({}),
                  oversizedUtf8: check({}),
                }};
            }})()"#,
            serde_json::to_string(opacity_svg).unwrap(),
            serde_json::to_string(giant_coord_svg).unwrap(),
            serde_json::to_string(single_point_poly).unwrap(),
            serde_json::to_string(&long_path).unwrap(),
            serde_json::to_string(hex_stroke_svg).unwrap(),
            serde_json::to_string(&polygon_svg).unwrap(),
            serde_json::to_string(&oversized_svg).unwrap(),
        );
        let Some(rules_out) = connections_js(&rules_body) else {
            return;
        };
        assert_eq!(rules_out["opacity"], Value::String(opacity_svg.to_string()), "portable-rules.js must accept opacity=0.5");
        assert_eq!(
            rules_out["hexStroke"],
            Value::String(hex_stroke_svg.replace("#123456", "currentColor")),
            "portable-rules.js must canonicalize the hex stroke to currentColor"
        );
        assert!(rules_out["singlePoly"].is_null(), "portable-rules.js must reject single-point polygon");
        assert!(rules_out["longPath"].is_null(), "portable-rules.js must reject >256 path commands");
        assert_eq!(rules_out["largePolygon"], polygon_svg);
        assert!(rules_out["oversizedUtf8"].is_null(), "portable-rules.js must apply the input limit in UTF-8 bytes");

        // Live app.js helper checks: edge-only tree style must NOT feed --zt-fill, chapter b.head allowed,
        // and SVG validator parity in app.js matches Rust/portable-rules.js.
        assert!(!APP_JS.contains("resolveTreeStyle(card)?.edge"), "edge-only tree style must never leak into face fill");
        assert!(!APP_JS.contains("!(b.chaptered && b.kind === 'chapter')"), "chaptered Model Board head must accept concrete Card style");
        assert!(APP_CSS.contains(".node.focus.station"), "CSS must keep focus highlight over .node.station");
        assert!(APP_CSS.contains(".node.station.model-part"), "CSS must keep model-part border over .node.station");
        assert!(APP_CSS.contains(".node.station.type-hub"), "CSS must keep type-hub border over .node.station");
    }

    /// D6 and D4 of docs/connection-trees-free-proposal.md: a Connection tree's own hue is the
    /// Literature hue (the OKLCH hue of `--lit`, about 36°), the palette for mounted home trees keeps
    /// away from it, and the projection rules choose the lines the Map draws: those of the focus and
    /// the hovered Card, or every line with the Crossings switch, each keyed once; the exits of an
    /// address by tree; a tooltip that names the tree and the hops; an untitled tree by its handle;
    /// several Cards typed into one Mount, each once.
    #[test]
    fn connection_trees_wear_the_literature_colour_and_project_onto_the_tree_read() {
        let Some(value) = connections_js(
            "(() => {
               const crossings = {
                 '~2': { tree: '~2', title: '', untitled: true, exits: { 'B/1': 2 }, lines: [
                   { kind: 'structure', from: 'B/1', to: 'B/3', from_coord: '~2/1', to_coord: '~2/3', edge: 'direct', hops: 1 },
                   { kind: 'connection', from: 'B/3', to: 'B/2', from_coord: '~2/3', to_coord: '~2/1|a', direction: 'directed', relation_label: '依赖', connection_id: 'c1' },
                 ] },
                 '~5': { tree: '~5', title: '路线', exits: { 'B/1': 1 }, lines: [
                   { kind: 'structure', from: 'B/2', to: 'B/4', from_coord: '~5/1', to_coord: '~5/1|a', edge: 'side', hops: 0 },
                 ] },
               };
               const keys = (lines) => lines.map((l) => l.key);
               return {
                 hue: C.OWN_HUE, palette: C.PALETTE, own: C.treeHue('~9'),
                 all: C.projectionLines(crossings).length,
                 unique: new Set(keys(C.projectionLines(crossings))).size,
                 focus: C.visibleCrossings(crossings, 'B/3', null, false).map((l) => l.tree + ' ' + l.kind),
                 hover: C.visibleCrossings(crossings, 'B/9', 'B/4', false).map((l) => l.tree),
                 whole: C.visibleCrossings(crossings, 'B/9', null, true).length,
                 exits: C.exitsAt(crossings, 'B/1'),
                 said: C.projectionLines(crossings).map(C.crossingText),
                 label: [C.treeLabel({ tree: '~2', title: '', untitled: true }), C.treeLabel({ tree: '~5', title: '路线' })],
                 lanes: C.crossingIndex({ '~7': { tree: '~7', lines: [{ kind: 'connection', from: 'X', to: 'Y', connection_id: 'a' }, { kind: 'connection', from: 'Y', to: 'X', connection_id: 'b' }, { kind: 'structure', from: 'X', to: 'Z', from_coord: '~7/1', to_coord: '~7/2' }] } }).all.map((l) => l.lane),
                 indexed: C.visibleCrossings(C.crossingIndex(crossings), 'B/3', null, false).length,
                 mount: C.mountTargets(' A/1, B/2;C/3  A/1\\n~3#2，D'),
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(value["hue"], 36, "the Literature hue");
        assert_eq!(value["own"], 36, "every Connection tree wears it");
        let palette: Vec<i64> = value["palette"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
        assert!(palette.iter().all(|hue| (hue - 36).abs() > 30 && (hue - 36 + 360) % 360 > 30), "no home hue beside the Literature hue: {palette:?}");
        assert_eq!(value["all"], 3);
        assert_eq!(value["unique"], 3, "each line keyed once");
        assert_eq!(value["focus"], json!(["~2 structure", "~2 connection"]));
        assert_eq!(value["hover"], json!(["~5"]), "the hovered Card's lines are drawn too");
        assert_eq!(value["whole"], 3, "the Crossings switch draws every line");
        assert_eq!(value["exits"], json!([{ "tree": "~2", "n": 2 }, { "tree": "~5", "n": 1 }]));
        assert_eq!(value["said"][0], "In ~2: ~2/3 stands after ~2/1 · through 1 station outside this tree");
        assert_eq!(value["said"][1], "In ~2: ~2/3 → ~2/1|a · 依赖");
        assert_eq!(value["said"][2], "In ~5 · 路线: ~5/1|a stands a Side branch of ~5/1");
        assert_eq!(value["label"], json!(["~2 (untitled)", "路线"]));
        assert_eq!(value["mount"], json!(["A/1", "B/2", "C/3", "~3#2", "D"]));
        assert_eq!(value["lanes"], json!([0, 1, 0]), "two assertions over one pair lie side by side");
        assert_eq!(value["indexed"], 2, "the index answers what the crossings answer");
    }

    #[test]
    fn the_connection_coordinate_map_keeps_sparse_slots_and_counts_repeated_cards() {
        let Some(value) = connections_js(
            "(() => {
               const coordinates = [
                 { coord_id: 'late', edge: 'side', parent_coord_id: 'main', slot: 40, ordinal: 1, coord: '~3/1|an', card_id: 'shared', places: 4 },
                 { coord_id: 'root', edge: 'root', coord: '~3/0', card_id: 'r', is_filing: true },
                 { placement_id: 'early', edge: 'side', parent_id: 'main', ordinal: 3, coord: '~3/1|c', card_id: 'shared', places: 4 },
                 { coord_id: 'main', edge: 'direct', parent_coord_id: 'root', coord: '~3/1', card_id: 'shared', is_filing: true, places: 4 },
               ];
               const outline = C.outline(coordinates);
               const map = C.mapTree({ tree: '~3', coordinates });
               return {
                 outline: outline.map((r) => [r.coord_id || r.placement_id, r.slot ?? r.ordinal ?? null, r.repeatCount, r.isFiling]),
                 mapped: map.cards.map((c) => [c.station.id, c.parent, c.slot, c.station.repeatCount, c.station.isFiling, c.station.places]),
                 ids: [map.byId.get('late').coord, map.byCoord.get('~3/1|c')],
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(value["outline"], json!([
            ["root", null, 1, true], ["main", null, 3, true],
            ["early", 3, 3, false], ["late", 40, 3, false],
        ]));
        assert_eq!(value["mapped"], json!([
            ["root", null, 0, 1, true, 1], ["main", "~3/0", 0, 3, true, 4],
            ["early", "~3/1", 3, 3, false, 4], ["late", "~3/1", 40, 3, false, 4],
        ]));
        assert_eq!(value["ids"], json!(["~3/1|an", "early"]));
    }

    #[test]
    fn the_connection_projection_keeps_distinct_occurrences_and_indexes_their_exits() {
        let Some(value) = connections_js(
            "(() => {
               const line = { kind: 'connection', from: 'B/1', to: 'B/1', from_coord_id: 'left', to_coord_id: 'right' };
               const crossings = {
                 '~2': {
                   tree_id: 'standalone',
                   stations: [
                     { coord_id: 'left', target_coord_ids: ['first', 'second'] },
                     { coord_id: 'right', target_coord_ids: ['first', 'second'] },
                   ],
                   lines: [
                     { ...line, connection_id: 'a' },
                     { ...line, connection_id: 'b', target_coord_ids: ['third'] },
                     { ...line, to_coord_id: 'left', connection_id: 'self' },
                     { kind: 'structure', from_coord_id: 'left' },
                   ],
                   exits_by_coord: { left: 2, right: 0 },
                   exits: { 'B/1': 2, right: 9 },
                 },
               };
               const index = C.crossingIndex(crossings);
               const allSources = C.crossingIndex({ ...crossings, 'B~1': {
                 tree_id: 'attached', lines: [{ ...line, connection_id: 'c' }],
               } });
               const filtered = C.visibleCrossings(allSources, 'B/1', null, false, 'attached');
               const at = (focus, hover) => C.visibleCrossings(index, focus, hover, false).map((l) => l.connection_id);
               const legacy = { '~2': { exits_by_coord: { left: 2, right: 0 }, exits: { 'B/1': 2, right: 9 } } };
               return {
                 ids: index.all.map((l) => [l.fromId, l.toId]),
                 unique: new Set(index.all.map((l) => l.key)).size,
                 focus: [at('left', 'second'), at('B/1'), at('third'), at('right')],
                 exits: ['first', 'second', 'left', 'right', 'B/1'].map((id) => C.exitsAt(crossings, id)),
                 legacy: ['left', 'right', 'B/1'].map((id) => C.exitsAt(legacy, id)),
                 filtered: filtered.map((l) => [l.tree, l.lane]),
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(value["ids"], json!([["left", "right"], ["left", "right"]]));
        assert_eq!(value["unique"], 2);
        assert_eq!(value["focus"], json!([["a", "b"], ["a", "b"], ["b"], ["a", "b"]]));
        let projected = json!([{ "tree": "~2", "n": 2, "stations": ["left"] }]);
        assert_eq!(value["exits"], json!([projected, projected, [], [], []]));
        assert_eq!(value["legacy"], json!([[{"tree": "~2", "n": 2}], [], [{"tree": "~2", "n": 2}]]));
        assert_eq!(value["filtered"], json!([["B~1", 2]]));
    }

    #[test]
    fn the_connection_crossing_index_builds_o1_tree_exit_and_station_lookups() {
        let Some(value) = connections_js(
            r#"(() => {
                const focus = 'plane-1';
                const hovered = 'plane-2';
                const line = { kind: 'connection', from: 'B/1', to: 'B/2' };
                const crossings = {
                  '~2': {
                    tree_id: 't2',
                    stations: [
                      { coord_id: 'a1', coord: '~2/1', target_coord_ids: [focus] },
                      { coord_id: 'a2', coord: '~2/2', target_coord_ids: [hovered] },
                    ],
                    lines: [
                      { ...line, from_coord_id: 'a1', to_coord_id: 'a2', connection_id: 'a' },
                      { ...line, from_coord_id: 'a1', to_coord_id: 'a2', connection_id: 'b' },
                    ],
                    exits_by_coord: { a1: 2, a2: 0 },
                  },
                  'B~1': {
                    tree_id: 'tb1',
                    stations: [
                      { coord_id: 'b1', coord: 'B~1/1', target_coord_ids: [focus] },
                      { coord_id: 'b2', coord: 'B~1/2', target_coord_ids: [focus, hovered] },
                      { coord_id: 'b3', coord: 'B~1/3', target_coord_ids: [focus] },
                    ],
                    lines: [
                      { ...line, from_coord_id: 'b1', to_coord_id: 'b2', connection_id: 'c' },
                      { ...line, from_coord_id: 'b3', to_coord_id: 'b2', connection_id: 'd' },
                    ],
                    exits_by_coord: { b1: 1, b2: 0, b3: 3 },
                  },
                };
                const ix = C.crossingIndex(crossings);
                const hasExitIndex = ix.exitsByTarget instanceof Map;
                const expectedExits = [
                  { tree: '~2', n: 2, stations: ['a1'] },
                  { tree: 'B~1', n: 4, stations: ['b1', 'b3'] },
                ].sort((a, b) => a.tree.localeCompare(b.tree, undefined, { numeric: true }));
                const lookup = new Proxy(ix, {
                  ownKeys() { throw new Error('An indexed exit miss must not enumerate crossings'); },
                });
                const station = (id) => {
                  const row = ix.stationsById?.get(id);
                  return row && { coord: row.coord, tree: row.tree, tree_id: row.tree_id };
                };
                return {
                  maps: [ix.byTreeId instanceof Map, ix.stationsById instanceof Map, hasExitIndex],
                  bucket: ix.byTreeId?.get('tb1')?.map((l) => [l.tree, l.connection_id, l.lane]),
                  stations: [station('a1'), station('b3')],
                  expectedExits,
                  indexedExits: C.exitsAt(ix, focus),
                  rawExits: C.exitsAt(crossings, focus),
                  missingExits: hasExitIndex ? C.exitsAt(lookup, 'missing-target') : null,
                  visible: C.visibleCrossings(ix, focus, hovered, false, 'tb1'),
                  rawVisible: C.visibleCrossings(crossings, focus, hovered, false, 'tb1'),
                };
              })()"#,
        ) else {
            return;
        };
        assert_eq!(value["maps"], json!([true, true, true]), "crossing lookup maps");
        assert_eq!(value["bucket"], json!([["B~1", "c", 2], ["B~1", "d", 3]]));
        assert_eq!(
            value["stations"],
            json!([
                { "coord": "~2/1", "tree": "~2", "tree_id": "t2" },
                { "coord": "B~1/3", "tree": "B~1", "tree_id": "tb1" }
            ])
        );
        assert_eq!(value["rawExits"], value["expectedExits"]);
        assert_eq!(value["indexedExits"], value["rawExits"]);
        assert_eq!(value["missingExits"], json!([]));
        assert_eq!(value["visible"], value["rawVisible"]);
    }

    #[test]
    fn the_connection_page_checks_like_the_server_and_routes_by_placement() {
        let Some(value) = connections_js(
            "({
               long: C.checkConnection({ relation_label: 'x'.repeat(33) }).ok,
               han: C.checkConnection({ relation_label: '共同假设'.repeat(8) }).ok,
               link: C.checkConnection({ note: 'see [[A]]' }).ok,
               kind: C.checkConnection({ relation_kind: 'rests-on', direction: 'neutral' }).error,
               ok: C.checkConnection({ relation_kind: 'contrasts', direction: 'neutral' }).ok,
               gloss: [C.checkGloss('  ').gloss, C.checkGloss('a\\nb').ok, C.checkGloss('Compare here.').gloss],
               hash: [C.stationHash('ab-1'), C.parseHash('#/place/ab-1'), C.parseHash('#/conn/~7%2F2%7Ca'), C.parseHash('#/')],
               copy: [C.citation({ citation: '[[~7#4]]', home_address: '3/6' }), C.bookmark({ title: 'Hart [1995]', placement_id: 'p1' })],
               portal: C.portalLabel({ portal: { role: 'literature', cards: 500 } }),
               mark: C.markByBytes('依据 [[D1]]：开覆盖', [7, 13]),
             })",
        ) else {
            return;
        };
        assert_eq!(value["long"], false);
        assert_eq!(value["han"], true, "32 Han characters are 32 scalar values");
        assert_eq!(value["link"], false);
        assert_eq!(value["kind"], "rests-on has a direction: choose directed");
        assert_eq!(value["ok"], true);
        assert_eq!(value["gloss"], json!([null, false, "Compare here."]));
        assert_eq!(value["hash"][0], "#/place/ab-1");
        assert_eq!(value["hash"][1], json!({"kind": "place", "value": "ab-1"}));
        assert_eq!(value["hash"][2], json!({"kind": "conn", "value": "~7/2|a"}));
        assert_eq!(value["hash"][3], json!({"kind": "root", "value": null}));
        assert_eq!(value["copy"], json!(["[[~7#4]]", "[Hart 1995](place:p1)"]));
        assert_eq!(value["portal"], "Book · 500 cards");
        assert_eq!(value["mark"], json!(["依据 ", "[[D1]]", "：开覆盖"]), "byte ranges mark the exact macro in Chinese text");
    }

    #[test]
    fn the_lock_page_shows_twelve_seal_characters_and_checks_the_note_like_the_server() {
        let Some(value) = lock_js(
            "(() => {
               const seal = 'abcdef0123456789'.repeat(4);
               return {
                 short: ZtLock.sealShort(seal),
                 none: ZtLock.sealShort(null),
                 blank: ZtLock.noteCheck('   '),
                 kept: ZtLock.noteCheck(' reviewed 2026-10-21 '),
                 limit: ZtLock.noteCheck('x'.repeat(500)),
                 over: ZtLock.noteCheck('x'.repeat(501)),
                 emoji: ZtLock.noteCheck('\\u{1F512}'.repeat(500)),
                 nul: ZtLock.noteCheck('a\\u0000b'),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["short"], "abcdef012345");
        assert_eq!(value["none"], "");
        assert_eq!(value["blank"]["ok"], true);
        assert_eq!(value["blank"]["note"], Value::Null, "a blank note is no note");
        assert_eq!(value["kept"]["note"], " reviewed 2026-10-21 ", "an accepted note is kept as typed");
        assert_eq!(value["limit"]["ok"], true);
        assert_eq!(value["over"]["ok"], false);
        assert_eq!(value["over"]["count"], 501);
        assert_eq!(value["emoji"]["ok"], true, "a note is counted in Unicode scalar values");
        assert_eq!(value["emoji"]["count"], 500);
        assert_eq!(value["nul"]["ok"], false);
    }

    #[test]
    fn a_lock_dialog_confirms_only_the_plan_for_the_note_in_its_field() {
        let Some(value) = lock_js(
            "(() => {
               const plan = { plan_hash: 'h', note: 'checked' };
               const bare = { plan_hash: 'h', note: null };
               return {
                 same: ZtLock.planCurrent(plan, 'lock', 'checked'),
                 edited: ZtLock.planCurrent(plan, 'lock', 'checked twice'),
                 cleared: ZtLock.planCurrent(plan, 'note', ''),
                 blank: ZtLock.planCurrent(bare, 'lock', '   '),
                 missing: ZtLock.planCurrent(null, 'lock', ''),
                 unhashed: ZtLock.planCurrent({ note: null }, 'unlock', null),
                 unlock: ZtLock.planCurrent({ plan_hash: 'u' }, 'unlock', null),
                 over: ZtLock.planCurrent({ plan_hash: 'h', note: null }, 'lock', 'x'.repeat(501)),
                 applied: ZtLock.answer({ applied: true, lock: {} }),
                 changed: ZtLock.answer({ applied: false, plan_changed: true, plan: {} }),
                 planned: ZtLock.answer({ applied: false, confirm: 'lock', plan: {} }),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["same"], true);
        assert_eq!(value["edited"], false, "a changed note needs a renewed plan");
        assert_eq!(value["cleared"], false);
        assert_eq!(value["blank"], true, "a blank field is the plan's null note");
        assert_eq!(value["missing"], false);
        assert_eq!(value["unhashed"], false, "a plan without its hash is never confirmable");
        assert_eq!(value["unlock"], true);
        assert_eq!(value["over"], false);
        assert_eq!(value["applied"], "applied");
        assert_eq!(value["changed"], "changed");
        assert_eq!(value["planned"], "plan");
    }

    #[test]
    fn a_lock_refusal_reads_with_its_code_and_names_its_tree() {
        let Some(value) = lock_js(
            "{
               locked: ZtLock.refusalText({ code: 'locked', error: 'card `3/1` is in locked tree `3/0` (lock 2); unlock the tree in the GUI first', locked_tree: '3/0', lock_id: 2, pinned_by: [] }),
               given: ZtLock.refusalText({ code: 'locked_tree', locked_tree: '3/0' }, 'outer message'),
               plain: ZtLock.refusalText(null, 'missing `text` field'),
               tree: ZtLock.refusalTree({ code: 'locked', locked_tree: '3/0' }),
               pinned: ZtLock.refusalTree({ code: 'pinned', locked_tree: null, pinned_by: [{ tree: 'Smith2024', lock_id: 4, sources: ['Smith2024/1'] }] }),
               none: ZtLock.refusalTree(null),
             }",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        let locked = value["locked"].as_str().expect("refusal text");
        assert!(locked.starts_with("locked (locked card): card `3/1`"), "{locked}");
        assert!(locked.contains("unlock the tree in the GUI first"), "{locked}");
        assert_eq!(value["given"], "locked_tree (locked tree): outer message");
        assert_eq!(value["plain"], Value::Null, "an ordinary error is not dressed as a refusal");
        assert_eq!(value["tree"], "3/0");
        assert_eq!(value["pinned"], "Smith2024");
        assert_eq!(value["none"], Value::Null);
    }

    #[test]
    fn the_lock_panel_shows_faults_beside_their_lock_without_hiding_any() {
        let Some(value) = lock_js(
            "(() => {
               const exported = {
                 version: 1, schema_version: '1',
                 locks: [
                   { lock_id: 3, root: '3/0', seal: 'c'.repeat(64), unlocked_at: null,
                     members: [{ address: '3/0', row_id: 30 }, { address: '3/1', row_id: 31 }],
                     pins: [{ target: '5/1', target_row: 51, source_row: 30 }, { target: '5/1', target_row: 51, source_row: 31 }, { target: 'Smith2024', target_row: 70, source_row: 31 }],
                     events: [] },
                   { lock_id: 1, root: '3/0', seal: 'a'.repeat(64), unlocked_at: '2026-10-21T10:00:00.000Z', members: [], pins: [], events: [] },
                   { lock_id: 2, root: 'Smith2024', seal: 'b'.repeat(64), unlocked_at: null, members: [], pins: [], events: [] },
                 ],
                 integrity: { ok: false, faults: [
                   { id: 'lock-3:changed:3/1', lock_id: 3, kind: 'changed', card: '3/1', detail: 'fingerprint differs' },
                   { id: 'lock-schema:x', lock_id: null, kind: 'schema', card: 'tree_lock', detail: '' },
                 ] },
               };
               const read = ZtLock.panel(exported);
               return {
                 active: read.active.map((lock) => lock.lock_id),
                 ended: read.ended.map((lock) => lock.lock_id),
                 faultsOf3: (read.faultsOf[3] || []).map((fault) => fault.card),
                 faultsOf2: read.faultsOf[2] || [],
                 loose: read.loose.map((fault) => fault.kind),
                 ok: read.ok,
                 line: ZtLock.faultLine(exported),
                 healthy: ZtLock.faultLine({ locks: [], integrity: { ok: true, faults: [] } }),
                 empty: ZtLock.panel(null),
                 active3: ZtLock.activeLock(exported, '3/0').lock_id,
                 noneActive: ZtLock.activeLock(exported, '9/0'),
                 pins: ZtLock.pinGroups(exported.locks[0]),
                 planPins: ZtLock.pinGroups({ pins: [{ target: '5/1', target_row: 51, sources: ['3/0', '3/1'] }] }),
                 lockEvent: ZtLock.eventLine({ action: 'lock', at: '2026-10-21T09:00:00.123Z', detail: { member_count: 2, seal: 'c'.repeat(64) } }),
                 noteEvent: ZtLock.eventLine({ action: 'note', at: '2026-10-21T09:05:00Z', detail: { previous_note: null, note: 'final' } }),
                 lockOne: ZtLock.eventLine({ action: 'lock', at: '2026-10-21T09:00:00Z', detail: { member_count: 1, seal: 'c'.repeat(64) } }),
                 unlockOne: ZtLock.eventLine({ action: 'unlock', at: '2026-10-21T10:00:00Z', detail: { member_count: 1, pin_count: 1 } }),
                 unlockMany: ZtLock.eventLine({ action: 'unlock', at: '2026-10-21T10:00:00Z', detail: { member_count: 2, pin_count: 3 } }),
                 unlockUnknown: ZtLock.eventLine({ action: 'unlock', at: '2026-10-21T10:00:00Z', detail: {} }),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["active"], json!([2, 3]), "active Locks in creation order");
        assert_eq!(value["ended"], json!([1]), "an ended Lock stays in the history");
        assert_eq!(value["faultsOf3"], json!(["3/1"]));
        assert_eq!(value["faultsOf2"], json!([]));
        assert_eq!(value["loose"], json!(["schema"]), "a fault of no listed Lock is still shown");
        assert_eq!(value["ok"], false);
        assert_eq!(value["line"], "2 lock faults");
        assert_eq!(value["healthy"], Value::Null);
        assert_eq!(value["empty"]["ok"], true);
        assert_eq!(value["active3"], 3, "the active Lock, not the ended one of the same root");
        assert_eq!(value["noneActive"], Value::Null);
        assert_eq!(
            value["pins"],
            json!([
                {"target": "5/1", "target_row": 51, "sources": ["3/0", "3/1"]},
                {"target": "Smith2024", "target_row": 70, "sources": ["3/1"]}
            ]),
            "pins are counted by distinct target, with every locked source"
        );
        assert_eq!(value["planPins"], json!([{"target": "5/1", "target_row": 51, "sources": ["3/0", "3/1"]}]));
        assert_eq!(value["lockEvent"], "2026-10-21 09:00:00Z · locked 2 cards · seal cccccccccccc");
        assert_eq!(value["noteEvent"], "2026-10-21 09:05:00Z · note: none → final");
        assert_eq!(value["lockOne"], "2026-10-21 09:00:00Z · locked 1 card · seal cccccccccccc", "a count of one is singular");
        assert_eq!(value["unlockOne"], "2026-10-21 10:00:00Z · unlocked · released 1 card and 1 pinned target");
        assert_eq!(value["unlockMany"], "2026-10-21 10:00:00Z · unlocked · released 2 cards and 3 pinned targets");
        assert_eq!(value["unlockUnknown"], "2026-10-21 10:00:00Z · unlocked · released ? cards and ? pinned targets");
    }

    /// S06 (#129, S06-AC08, AC05): a latched fault breaks its tree's seal exactly as a current one
    /// does and is labelled with when it was recorded; a current fault and its own record are one
    /// row, and a schema fault latched on every Lock counts once while it is current. The one
    /// page-level line counts current faults plus the latches no current fault repeats.
    #[test]
    fn a_latched_fault_breaks_the_seal_like_a_current_one_and_counts_once() {
        let Some(value) = lock_js(
            "(() => {
               const seal3 = 'c'.repeat(64);
               const exported = {
                 version: 1, schema_version: '1',
                 locks: [
                   { lock_id: 3, root: '3/0', seal: seal3, unlocked_at: null, seal_intact: false, members: [], pins: [], events: [] },
                   { lock_id: 2, root: 'Smith2024', seal: 'b'.repeat(64), unlocked_at: null, seal_intact: false, members: [], pins: [], events: [] },
                   { lock_id: 4, root: '4/0', seal: 'd'.repeat(64), unlocked_at: null, seal_intact: true, members: [], pins: [], events: [] },
                 ],
                 integrity: { ok: false, faulted: true, summary: 'integrity faulted: 2 current faults', faults: [
                   { id: 'lock-3:changed:3/1', lock_id: 3, kind: 'changed', card: '3/1', detail: 'fingerprint differs', expected: 'aa', actual: 'bb' },
                   { id: 'lock-schema:trigger-missing:zt_lock_guard', lock_id: null, kind: 'trigger-missing', card: 'zt_lock_guard', detail: 'the trigger is gone' },
                 ], latched: [
                   { lock_id: 3, id: 'lock-3:changed:3/1', kind: 'changed', card: '3/1', at: '2026-10-21T09:00:00.000Z', detail: 'fingerprint differs' },
                   { lock_id: 3, id: 'lock-3:trigger-missing:zt_lock_guard', kind: 'trigger-missing', card: 'zt_lock_guard', at: '2026-10-21T09:00:00.000Z', detail: 'the trigger is gone' },
                   { lock_id: 2, id: 'lock-2:trigger-missing:zt_lock_guard', kind: 'trigger-missing', card: 'zt_lock_guard', at: '2026-10-21T09:00:00.000Z', detail: 'the trigger is gone' },
                   { lock_id: 2, id: 'lock-2:missing:Smith2024/4', kind: 'missing', card: 'Smith2024/4', at: '2026-10-20T08:30:00.000Z', detail: 'member row is gone' },
                 ] },
               };
               const read = ZtLock.panel(exported);
               const rows = (id) => (read.faultsOf[id] || []).map((row) => ({ kind: row.kind, current: row.current, at: row.at, text: ZtLock.faultText(row) }));
               // The same Lock after a clean comparison: the current faults are gone, the latches stay.
               const clean = { locks: [{ lock_id: 2, root: 'Smith2024', seal: 'b'.repeat(64), unlocked_at: null, members: [], pins: [], events: [] }],
                 integrity: { ok: false, faulted: false, faults: [], latched: [exported.integrity.latched[3]] } };
               const after = ZtLock.panel(clean);
               return {
                 rows3: rows(3), rows2: rows(2), rows4: rows(4),
                 loose: read.loose.map((row) => [row.kind, row.current, row.at]),
                 broken: read.broken, count: read.faultCount, latched: read.latchedCount, ok: read.ok,
                 line: ZtLock.faultLine(exported),
                 seal3: read.active.find((lock) => lock.lock_id === 3).seal === seal3,
                 afterBroken: after.broken, afterLine: ZtLock.faultLine(clean), afterOk: after.ok,
                 afterRows: after.faultsOf[2].map((row) => ZtLock.faultText(row).when),
                 bare: ZtLock.faultText({ kind: 'extra', card: '3/9', current: false }).when,
                 recorded: ZtLock.eventLine({ action: 'integrity-fault', at: '2026-10-21T09:00:00Z', detail: { fault: 'lock-3:changed:3/1', evidence: { kind: 'changed', card: '3/1', detail: 'fingerprint differs' } } }),
                 recordedBare: ZtLock.eventLine({ action: 'integrity-fault', at: '2026-10-21T09:00:00Z', detail: { fault: 'lock-3:changed:3/1' } }),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(
            value["rows3"],
            json!([
                {"kind": "changed", "current": true, "at": "2026-10-21T09:00:00.000Z",
                 "text": {"kind": "changed", "where": "3/1 · fingerprint differs", "when": "now · recorded 2026-10-21 09:00 UTC"}},
                {"kind": "trigger-missing", "current": true, "at": "2026-10-21T09:00:00.000Z",
                 "text": {"kind": "trigger-missing", "where": "zt_lock_guard · the trigger is gone", "when": "now · recorded 2026-10-21 09:00 UTC"}}
            ]),
            "a current fault and its record are one row; the schema latch is the current schema fault"
        );
        assert_eq!(
            value["rows2"][1],
            json!({"kind": "missing", "current": false, "at": "2026-10-20T08:30:00.000Z",
                   "text": {"kind": "missing", "where": "Smith2024/4 · member row is gone", "when": "latched · recorded 2026-10-20 08:30 UTC"}}),
            "a latch alone is labelled with when it was recorded"
        );
        assert_eq!(value["rows4"], json!([]));
        assert_eq!(value["loose"], json!([["trigger-missing", true, "2026-10-21T09:00:00.000Z"]]), "the schema fault is listed once");
        assert_eq!(value["broken"], json!({"2": true, "3": true, "4": true}), "a current schema fault breaks every seal");
        assert_eq!(value["count"], 3, "two current faults and one latch no current fault repeats");
        assert_eq!(value["latched"], 1);
        assert_eq!(value["ok"], false);
        assert_eq!(value["line"], "3 lock faults (1 latched)");
        assert_eq!(value["seal3"], true, "the shown seal is the Lock's own");
        assert_eq!(value["afterBroken"], json!({"2": true}), "a latch alone breaks the seal like a current fault");
        assert_eq!(value["afterLine"], "1 lock fault (1 latched)");
        assert_eq!(value["afterOk"], false, "a later clean comparison never makes a latched Lock healthy");
        assert_eq!(value["afterRows"], json!(["latched · recorded 2026-10-20 08:30 UTC"]));
        assert_eq!(value["bare"], "latched · recorded earlier");
        assert_eq!(value["recorded"], "2026-10-21 09:00:00Z · integrity fault · changed · 3/1 · fingerprint differs");
        assert_eq!(value["recordedBare"], "2026-10-21 09:00:00Z · integrity fault · lock-3:changed:3/1");
    }

    /// S06 (#129, S06-AC09): the owner's recovery stays reachable. An active Lock whose root Card
    /// is gone, or which is faulted, still offers `Edit note…` and `Unlock tree…` in the panel
    /// list; only `Open tree` needs the root. A faulted entry keeps reading, its members, its pins
    /// and its whole history, shows the Lock's own seal, and an ended Lock keeps its recorded
    /// integrity faults in its history under its own Lock id.
    #[test]
    fn unlock_stays_reachable_from_the_panel_for_a_lock_whose_root_is_gone() {
        let Some(value) = lock_js(
            "(() => {
               const lock = { lock_id: 7, root: '3/0', seal: 'c'.repeat(64), unlocked_at: null, seal_intact: false };
               const ids = (items) => items.map((item) => item.id);
               return {
                 gone: ids(ZtLock.entryActions(lock, false)),
                 present: ids(ZtLock.entryActions(lock, true)),
                 danger: ZtLock.entryActions(lock, false).find((item) => item.id === 'unlock'),
                 ended: ZtLock.entryActions({ ...lock, unlocked_at: '2026-10-21T10:00:00Z' }, true),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["gone"], json!(["note", "unlock"]), "the root is gone: unlock stays");
        assert_eq!(value["present"], json!(["open", "note", "unlock"]));
        assert_eq!(value["danger"], json!({"id": "unlock", "label": "Unlock tree…", "danger": true}));
        assert_eq!(value["ended"], json!([]));
        // The panel draws exactly those actions, and the unlock dialog needs no root Card.
        let panel = app_function("lockPanel");
        assert!(panel.contains("ZtLock.entryActions(lock, Boolean(card)).map((item) =>"), "{panel}");
        assert!(panel.contains("unlock: act(() => unlockTree(lock)),"));
        assert!(!panel.contains("card ? h('button', { class: 'btn danger'"), "no unlock depends on the root Card");
        assert!(app_function("existingLockView").contains("card ? card.title : plan.root"), "the unlock plan reads without the root");
        // A faulted entry keeps everything and shows the reviewed seal.
        assert!(panel.contains("seal: lock.seal, broken, note: lock.note, since: lock.locked_at, lockId: lock.lock_id,"));
        assert!(panel.contains("lockFold('Members', view.members.map((member) =>"));
        assert!(panel.contains("lockFold('Pinned targets', pinRows(view.pins), 'lock-scroll'),"));
        assert!(panel.contains("digestFold(lock.seal),"));
        // S04 (#127): active and ended Locks are drawn by the one entry, so both keep their history,
        // and an ended Lock counts its recorded faults and names its own id on the card.
        assert_eq!(panel.matches("history(view)").count(), 1, "one entry draws every history");
        assert!(panel.contains("historySection(read.ended, locks.history_next_id)"));
        assert!(panel.contains("ended.map(historyRow)"));
        assert!(panel.contains("api('locks?id=' + enc(lock.lock_id))"));
        assert!(panel.contains("record.lock_id !== lock.lock_id"), "history verifies the Lock id");
        assert!(panel.contains("detail.replaceChildren(entry(record, [], false))"), "history uses the shared entry");
        assert!(panel.contains("view.ended && view.faultsRecorded"), "an ended Lock counts its recorded faults");
        assert!(LOCK_JS.contains("faultsRecorded: events.filter((event) => event && event.action === 'integrity-fault').length,"));
        assert!(panel.contains("lockId: lock.lock_id,"), "an ended Lock names its own id");
        assert!(app_function("lockCardView").contains("text: `lock ${lockId}`"), "a relock shows its new Lock id");
        // A latched fault breaks the seal wherever the seal is stamped.
        assert!(app_function("lockLine").contains("sealStamp(lock.seal, broken)"));
        assert!(app_function("existingLockView").contains("ZtLock.panel(effectiveLocks()).broken[plan.lock_id]"));
        assert_eq!(APP_JS.matches("faultsOf[").count(), 1, "only the panel list reads the rows; the seal reads `broken`");
    }

    /// S04 (#127, S04-AC06): an ended Lock reads like an active one in the panel. Its entry shows
    /// the note, the 12-character seal and the full digest, every member the retained `lock` event
    /// captured, the pins grouped by target with their source addresses, the Broken-link warnings
    /// and the whole history in event-id order, none of them cut; it offers no action. The panel
    /// draws both with one entry, names an ended root by its captured address only, and lets every
    /// list scroll in its fold instead of truncating it.
    #[test]
    fn an_ended_lock_shows_its_retained_snapshot_whole_and_offers_no_action() {
        let Some(value) = lock_js(
            "(() => {
               const members = Array.from({ length: 40 }, (_, i) => ({ address: i ? `3/${i}` : '3/0', row_id: 300 + i, fingerprint: String(i).padStart(2, '0').repeat(32) }));
               const ended = {
                 lock_id: 1, root: '3/0', workspace: 'human', note: 'reviewed 2026-10-20', seal: 'a'.repeat(64),
                 member_count: 40, locked_at: '2026-10-20T08:00:00Z', unlocked_at: '2026-10-21T10:00:00Z',
                 members,
                 pins: [{ target: '5/1', target_row: 51, source_row: 301, source: '3/1' }, { target: '5/1', target_row: 51, source_row: 302, source: '3/2' }, { target: 'Smith2024', target_row: 70, source_row: 302, source: '3/2' }],
                 warnings: [{ source: '3/3', target: '9/9' }],
                 events: [
                   { event_id: 12, action: 'unlock', at: '2026-10-21T10:00:00Z', detail: { lock_id: 1, member_count: 40, pin_count: 2 } },
                   { event_id: 10, action: 'lock', at: '2026-10-20T08:00:00Z', detail: { member_count: 40, seal: 'a'.repeat(64) } },
                   { event_id: 11, action: 'integrity-fault', at: '2026-10-20T09:00:00Z', detail: { fault: 'lock-1:changed:3/1' } },
                 ],
               };
               const view = ZtLock.entryView(ended, true);
               const active = ZtLock.entryView({ ...ended, lock_id: 2, unlocked_at: null, note: null, events: [] }, true);
               return {
                 ended: view.ended, note: view.note, short: view.sealShort, seal: view.seal,
                 members: view.members.length, last: view.members[39],
                 pins: view.pins, warnings: view.warnings,
                 history: view.history.map((row) => row.action), firstLine: view.history[0].text,
                 recorded: view.faultsRecorded, actions: view.actions,
                 activeEnded: active.ended, activeNote: active.note, activeActions: active.actions.map((item) => item.id),
                 activeWarnings: active.warnings && active.warnings.rows,
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["ended"], true);
        assert_eq!(value["note"], "reviewed 2026-10-20");
        assert_eq!(value["short"], "aaaaaaaaaaaa", "the seal's 12 characters");
        assert_eq!(value["seal"], "a".repeat(64), "and the full digest");
        assert_eq!(value["members"], 40, "every captured member, none cut");
        assert_eq!(value["last"], json!({"address": "3/39", "fingerprint": "39".repeat(32)}));
        assert_eq!(
            value["pins"],
            json!([
                {"target": "5/1", "target_row": 51, "sources": ["3/1", "3/2"]},
                {"target": "Smith2024", "target_row": 70, "sources": ["3/2"]}
            ])
        );
        assert_eq!(value["warnings"]["rows"], json!([{"source": "3/3", "target": "9/9"}]));
        assert_eq!(value["history"], json!(["lock", "integrity-fault", "unlock"]), "history in event-id order");
        assert_eq!(value["firstLine"], "2026-10-20 08:00:00Z · locked 40 cards · seal aaaaaaaaaaaa");
        assert_eq!(value["recorded"], 1);
        assert_eq!(value["actions"], json!([]), "an ended Lock exposes its facts without write actions");
        assert_eq!(value["activeEnded"], false);
        assert_eq!(value["activeNote"], Value::Null, "no note reads as none");
        assert_eq!(value["activeActions"], json!(["open", "note", "unlock"]));
        assert_eq!(value["activeWarnings"], json!([{"source": "3/3", "target": "9/9"}]), "an active entry gains its warnings");
        // The panel draws every Lock with that one entry: an ended root is its captured address,
        // never today's Card at it (R104), and it is dated at both ends.
        let panel = app_function("lockPanel");
        assert!(panel.contains("const view = ZtLock.entryView(lock, false);"), "{panel}");
        assert!(panel.contains("const card = view.ended ? null : state.byAddress.get(lock.root);"));
        assert!(panel.contains("until: lock.unlocked_at, noteless: true,"));
        assert!(panel.contains("warningFold(view.warnings),"), "active and ended entries show their warnings");
        assert!(panel.contains("actions.length ? h('div', { class: 'lock-entry-actions' }, actions) : null,"));
        let card = app_function("lockCardView");
        assert!(card.contains("until ? h('span', { class: 'lock-sub', text: `unlocked ${dateOf(until)}` }) : null,"));
        assert!(card.contains("noteless ? h('p', { class: 'lock-note-text lock-note-empty', text: 'no note' }) : null"));
        // Every list stays whole: it scrolls in its fold, and nothing slices a list.
        assert_eq!(panel.matches("'lock-scroll'").count(), 3, "members, pins and history scroll");
        assert!(APP_CSS.contains(".lock-fold.lock-scroll > .lock-list, .lock-fold.warn > .lock-list { max-height: 15em; overflow-y: auto;"));
        assert_eq!(panel.matches(".slice(0, ").count(), 1, "only a fingerprint is shortened, its whole value in its title");
        assert!(panel.contains("title: member.fingerprint, text: member.fingerprint.slice(0, 12)"));
        assert_eq!(LOCK_JS.matches(".slice(0, ").count(), 1, "only the seal's short form cuts, and the digest stays beside it");
        assert!(APP_CSS.contains(".lock-entry.lock-ended .lock-card {"), "an ended Lock recedes a step");
    }

    /// S04 (#127): a pin names its source by the most direct fact it carries: a plan's `sources`,
    /// then a stored row's `source` address (active or ended), and only then the Lock's own member
    /// rows. A source the members do not name stays visible as its row.
    #[test]
    fn lock_pins_prefer_plan_sources_then_the_stored_source_then_the_member_rows() {
        let Some(value) = lock_js(
            "(() => {
               const members = [{ address: '3/0', row_id: 30 }, { address: '3/1', row_id: 31 }];
               return {
                 plan: ZtLock.pinGroups({ members, pins: [{ target: '5/1', target_row: 51, sources: ['3/0'], source: '3/1', source_row: 31 }] }),
                 stored: ZtLock.pinGroups({ members, pins: [{ target: '5/1', target_row: 51, source: '3/7', source_row: 31 }] }),
                 rows: ZtLock.pinGroups({ members, pins: [{ target: '5/1', target_row: 51, source_row: 31 }, { target: '5/1', target_row: 51, source_row: 99 }] }),
                 mixed: ZtLock.pinGroups({ members, pins: [{ target: '5/1', target_row: 51, source: '3/0', source_row: 30 }, { target: '5/1', target_row: 51, source_row: 31 }] }),
                 none: ZtLock.pinGroups(null),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["plan"], json!([{"target": "5/1", "target_row": 51, "sources": ["3/0"]}]), "a plan's sources first");
        assert_eq!(
            value["stored"],
            json!([{"target": "5/1", "target_row": 51, "sources": ["3/7"]}]),
            "the stored source address, not today's member row"
        );
        assert_eq!(value["rows"], json!([{"target": "5/1", "target_row": 51, "sources": ["3/1", "row 99"]}]), "the member row map last");
        assert_eq!(value["mixed"], json!([{"target": "5/1", "target_row": 51, "sources": ["3/0", "3/1"]}]));
        assert_eq!(value["none"], json!([]));
    }

    /// S04 (#127): the Broken Links a Lock accepted fold the same way in the plan and in the
    /// panel, every row kept; no warnings is no fold.
    #[test]
    fn the_lock_warnings_fold_keeps_every_broken_link_in_the_plan_and_the_panel() {
        let Some(value) = lock_js(
            "(() => {
               const warnings = Array.from({ length: 25 }, (_, i) => ({ source: `3/${i + 1}`, target: `9/${i + 1}` }));
               return {
                 plan: ZtLock.warningsFold(warnings, 'plan'),
                 lock: ZtLock.warningsFold(warnings.slice(0, 1), 'lock'),
                 empty: ZtLock.warningsFold([], 'lock'),
                 missing: ZtLock.warningsFold(undefined, 'plan'),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["plan"]["rows"].as_array().map(Vec::len), Some(25), "every warning, none cut");
        assert_eq!(value["plan"]["rows"][24], json!({"source": "3/25", "target": "9/25"}));
        assert_eq!(
            value["plan"]["label"],
            "Already broken links · 25 — they create no pin; if one resolves later, unlock and lock again to include it"
        );
        assert_eq!(
            value["lock"]["label"],
            "Broken links when locked · 1 — they hold no pin; unlock and lock again to include one that resolves"
        );
        assert_eq!(value["empty"], Value::Null);
        assert_eq!(value["missing"], Value::Null);
        let fold = app_function("warningFold");
        assert!(fold.contains("h('details', { class: 'lock-fold warn' },"), "{fold}");
        assert!(fold.contains("fold.rows.map((warning) =>"));
        assert!(fold.contains("text: `${warning.target} (missing)`"));
        assert_eq!(APP_JS.matches("warningFold(").count(), 3, "the helper, the plan and the panel");
    }

    /// S04 (#127, R105): a committed Lock, unlock or note whose after-commit `zt.log` mirror failed
    /// shows the action's own line and then one separate warning line that never says the action
    /// was undone; an answer without `log_error` adds nothing.
    #[test]
    fn a_lock_log_error_shows_as_one_separate_warning_line() {
        let Some(value) = lock_js(
            "({
               failed: ZtLock.logWarning({ applied: true, lock: { lock_id: 4 }, log_error: 'open zt.log\\n\\nCaused by:\\n    Access is denied. (os error 5)' }),
               clean: ZtLock.logWarning({ applied: true, lock: { lock_id: 4 } }),
               blank: ZtLock.logWarning({ applied: true, lock: {}, log_error: '  ' }),
               none: ZtLock.logWarning(null),
             })",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        let failed = value["failed"].as_str().expect("a warning");
        assert_eq!(
            failed,
            "Saved in the archive, but its zt.log line was not written: open zt.log Caused by: Access is denied. (os error 5)"
        );
        assert!(!failed.contains('\n'), "one line");
        assert!(!failed.contains("rolled back") && !failed.contains("not saved"), "the committed action is never undone");
        assert_eq!(value["clean"], Value::Null);
        assert_eq!(value["blank"], Value::Null);
        assert_eq!(value["none"], Value::Null);
        // The dialog hands back the whole committed answer; each flow passes it on, and the
        // warning is its own toast after the action's line.
        let dialog = app_function("lockDialog");
        assert!(dialog.contains("if (ZtLock.answer(answer) === 'applied') { finish(answer); return; }"), "{dialog}");
        let after = app_function("afterLock");
        let said = after.find("toast(message);").expect("the action's line");
        let warned = after.find("if (warning) toast(warning, 'warn');").expect("the separate warning");
        assert!(said < warned && after.contains("const warning = ZtLock.logWarning(answer);"), "{after}");
        assert!(app_function("editLockNote").contains("await afterLock(`note changed on ${noted.root}`, done);"));
        assert!(app_function("lockTree").contains(", done);"));
        assert!(app_function("unlockTree").contains("await afterLock(`unlocked ${ended.root}`, done);"));
        assert!(app_function("toast").contains("kind === 'warn' ? ' warn' : ''"));
        assert!(APP_CSS.contains(".toast.warn { border-left: 4px solid var(--broken); }"));
    }

    /// S01 (#124): the page's Lock dialogs send nothing on Cancel, confirm only with the plan's own
    /// word and hash, keep the note through a renewed plan, and a refused Save keeps the draft.
    #[test]
    fn the_lock_dialogs_confirm_with_the_plan_hash_and_cancel_writes_nothing() {
        let lock_js = INDEX_HTML.find("<script src=\"/lock.js\" defer></script>").expect("lock.js");
        let app = INDEX_HTML.find("<script src=\"/app.js\" defer></script>").expect("app.js");
        assert!(lock_js < app, "the rules load before the page");
        assert!(GUI_RS.contains("(Method::Get, \"/lock.js\") => {"));
        let dialog = app_function("lockDialog");
        assert!(
            dialog.contains("api(path, { ...body(noteValue()), confirm: action, plan_hash: plan.plan_hash })"),
            "a confirmation carries the word and the reviewed plan's hash: {dialog}"
        );
        assert!(dialog.contains("cancel.addEventListener('click', () => finish(null));"), "Cancel only closes");
        assert!(dialog.contains("ok.disabled = busy || !fresh || input.value.trim() !== action;"));
        assert!(dialog.contains("const fresh = ZtLock.planCurrent(plan, action, noteValue());"));
        assert_eq!(dialog.matches("note.value =").count(), 1, "only the opening sets the note");
        assert_eq!(dialog.matches("api(").count(), 2, "one plan read and one confirmation");
        let changed = dialog.find("show(answer);").expect("a renewed plan replaces the old one");
        assert!(changed > dialog.find("ZtLock.answer(answer) === 'applied'").expect("applied check"));
        // Every Lock route is reached only through the dialog; nothing else confirms a Lock.
        // The Lock dialog and the two deletes (a Card, a whole tree) send a plan hash; no other place
        // confirms a Lock.
        assert_eq!(APP_JS.matches("plan_hash: ").count(), 3, "the Lock dialog and the two deletes send a plan hash");
        assert_eq!(APP_JS.matches("api('delete', { at: ").count(), 4, "each delete plans, then confirms with its plan hash");
        assert_eq!(APP_JS.matches("confirm: plan.confirm, plan_hash: plan.plan_hash })").count(), 2);
        assert!(APP_JS.contains("path: 'lock', verb: 'Lock tree'"));
        assert!(APP_JS.contains("path: 'unlock', verb: 'Unlock tree'"));
        assert!(APP_JS.contains("path: 'lock/note', verb: 'Change note'"));
        assert!(APP_JS.contains("body: () => ({ lock_id: lock.lock_id, tree: lock.root })"), "an unlock names its exact Lock");
        // A refusal keeps its facts on the error, and the writing desk keeps the draft.
        let api = app_function("api");
        assert!(api.contains("if (data.refusal) error.refusal = data.refusal;"), "{api}");
        assert!(api.contains("ZtLock.refusalText(data.refusal, data.error)"));
        let editor = app_function("openEditor");
        // A Card-check refusal (S04, #146) shows its own headline and offers no Lock panel.
        let refused = editor.find("if (error.refusal && !refused) {").expect("refusal branch");
        assert!(editor[refused..].contains("lockPanel(ZtLock.refusalTree(error.refusal))"), "the panel opens at the refused tree");
        let catch = &editor[..refused];
        assert!(catch.rfind("setMsg(refused ? refused.headline : error.message, 'err');").is_some());
        // The panel is an integrity check point: it reads the Locks every time it opens.
        assert!(app_function("lockPanel").contains("await loadLocks();"));
    }

    /// S02 (#125, S02-AC06): the lock plan dialog says, right under what the Lock freezes, what
    /// the seal promise does not cover, in the same words as the plan's own last line; the
    /// already-broken-links fold stays as it was.
    #[test]
    fn the_lock_plan_names_what_the_seal_promise_leaves_out() {
        let exclusion = "its meaning, and any external document, artifact or cache availability, stay outside the seal promise";
        assert!(
            include_str!("tree_lock.rs").contains(&format!("pins keep a target's address and existence only: {exclusion}")),
            "the API's plan lines carry the same exclusion"
        );
        let view = app_function("lockPlanView");
        let what = view.find("class: 'lock-what', text: `Freezes the root and").expect("the freeze line");
        let limit = view
            .find(&format!("class: 'lock-limit', text: 'Pins keep a target\\'s address and existence only: {exclusion}.'"))
            .expect("the exclusion sentence");
        let digest = view.find("digestFold(plan.seal)").expect("the digest fold");
        assert!(what < limit && limit < digest, "the exclusion sits right under the freeze line: {view}");
        // S04 (#127): the plan and the panel share one warnings fold; the plan's words are unchanged.
        assert!(view.contains("warningFold(ZtLock.warningsFold(plan.warnings, 'plan')),"), "{view}");
        assert!(
            LOCK_JS.contains("`Already broken links · ${rows.length} — they create no pin; if one resolves later, unlock and lock again to include it`"),
            "the broken-link fold is unchanged"
        );
        assert!(APP_CSS.contains(".lock-limit { margin: 0 0 4px; font-size: 12px;"), "the limit recedes below the freeze line");
        assert_eq!(APP_JS.matches("lock-limit").count(), 1);
    }

    /// The text of one top-level `function <name>` of `app.js`, up to its closing brace (the
    /// first line that starts with two spaces and `}`), so a page test can say where in that
    /// function a guard stands.
    fn app_function(name: &str) -> &'static str {
        let start = APP_JS
            .find(&format!("function {name}("))
            .unwrap_or_else(|| panic!("app.js has no function {name}"));
        let end = APP_JS[start..]
            .find("\n  }")
            .unwrap_or_else(|| panic!("function {name} does not close"));
        &APP_JS[start..start + end]
    }

    /// Owner, 2026-12-09: every coordinate of a Card stands on the Card head, at home as at a
    /// station, and nowhere else in the reader (no "Also at…" list below the Card).
    #[test]
    fn the_card_head_stamps_every_coordinate_and_nothing_else_lists_them() {
        let head = app_function("coordinateHead");
        assert!(head.contains("const list = cardCoordinates(card);"), "the head keeps every coordinate");
        assert!(!head.contains(".filter("), "no coordinate is filtered off the head");
        let inspector = app_function("coordinateInspector");
        assert!(!inspector.contains("Also at"), "the reader lists no coordinate below the Card");
        assert!(!inspector.contains("coordinate-list"), "the reader lists no coordinate below the Card");
        // Owner, 2026-12-09: the same on every card of every view and every kind of tree. A Map
        // card (lifted or small, Topic, Literature or Connection) draws every coordinate on its top
        // row through `placeTop`; nothing draws a coordinate inside the card's body any more.
        assert!(!APP_JS.contains("exitMarks") && !APP_JS.contains("class: 'exits'"), "no coordinate tab in a card's body");
        assert_eq!(APP_JS.matches("placeTop(places, n.lod)").count(), 4, "the Map's cards and stations, slip and full");
        assert!(!APP_JS.contains("? mapStamps(coords)") && !APP_JS.contains("mapStamps([{"), "the lifted card stamps every place");
        // The Table's cards and the previews stand outside the open tree: they ask `/api/places`.
        assert!(APP_JS.contains("placeRow(h('span', { class: 'addrs' }), address, {}, ({ list }) => placeLabels(list), ({ list }) =>"), "the Table's cards");
        assert!(APP_JS.contains("api('places?ats=' + part.map(enc).join(','))"), "one batched ask");
        assert!(PORTABLE_RULES_JS.contains("case 'places': return ok(placesAnswer(ix, query));"), "a portable export answers it offline");
    }

    /// S03 (#126): a Card's own `lock` and `pinned_by` read as one quiet line. A member names its
    /// Locked tree and since; a Pinned target names each pinning root once and keeps editing open;
    /// a Card can be both; an unlocked, unpinned Card has no line.
    #[test]
    fn a_cards_lock_facts_read_as_one_quiet_line_with_its_tree_and_pins() {
        let Some(value) = lock_js(
            "(() => {
               const since = '2026-10-21T09:00:00Z';
               return {
                 free: ZtLock.cardState({ address: '3/1', lock: null, pinned_by: [] }),
                 old: ZtLock.cardState({ address: '3/1' }),
                 member: ZtLock.cardState({ address: '3/1', lock: { lock_id: 2, tree: '3/0', since }, pinned_by: [] }),
                 root: ZtLock.cardState({ address: '3/0', lock: { lock_id: 2, tree: '3/0', since }, pinned_by: [] }),
                 pinned: ZtLock.cardState({ address: '5/1', lock: null, pinned_by: ['3/0', '3/0'] }),
                 both: ZtLock.cardState({ address: '7/1', lock: { lock_id: 4, tree: '7/0', since }, pinned_by: ['3/0', 'Smith2024'] }),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["free"], Value::Null, "an unlocked, unpinned Card has no lock line");
        assert_eq!(value["old"], Value::Null, "a Card read without the fields has no lock line");
        assert_eq!(value["member"]["locked"], true);
        assert_eq!(value["member"]["root"], false);
        assert_eq!(value["member"]["tree"], "3/0");
        assert_eq!(value["member"]["since"], "2026-10-21T09:00:00Z");
        assert!(value["member"]["lockedWhy"].as_str().unwrap().contains("until tree 3/0 is unlocked"));
        assert_eq!(value["member"]["pinnedBy"], json!([]));
        assert_eq!(value["root"]["root"], true, "the root's own lock line already says it");
        assert_eq!(value["pinned"]["locked"], false);
        assert_eq!(value["pinned"]["pinnedBy"], json!(["3/0"]), "one root once");
        assert_eq!(value["pinned"]["pinnedText"], "Pinned by locked tree 3/0");
        assert!(value["pinned"]["pinnedWhy"].as_str().unwrap().starts_with("Editing stays open."));
        assert_eq!(value["both"]["locked"], true);
        assert_eq!(value["both"]["pinnedBy"], json!(["3/0", "Smith2024"]));
        assert_eq!(value["both"]["pinnedText"], "Pinned by locked trees 3/0, Smith2024");
    }

    /// S03 (#126): a Lock-only change repaints through the existing refresh. The 4 s watch compares
    /// the overview's fingerprint (which now carries the archive revision) and calls `refresh`;
    /// `refresh` reads the Locks with the overview, so no second poll exists. The reader shows the
    /// Card's own lock facts, and the cabinet keeps a Locked tree's drawer and says `locked`.
    #[test]
    fn a_lock_only_change_repaints_through_the_existing_refresh() {
        let refresh = app_function("refresh");
        assert!(!refresh.contains("api('locks')"), "refresh does not eagerly read /api/locks");
        assert!(refresh.contains("updateFromOverview(overview, { followRemoved })"));
        let update = app_function("updateFromOverview");
        assert!(update.contains("overview.locks !== state.locksPrint"));
        assert!(update.contains("takeOverview(overview, prints);"));
        assert!(update.contains("if (locksMoved && state.card) paintReader();"));
        let take = app_function("takeOverview");
        assert!(take.contains("overview.locks !== state.locksPrint") && take.contains("state.locks = null;"));
        assert!(take.contains("state.activeLocks = overview.active_locks || [];"));
        assert!(take.contains("paintLocks();"));
        let watch = app_function("watchForChanges");
        assert!(watch.contains("await api('overview')") && watch.contains("await updateFromOverview(overview)"));
        assert!(!watch.contains("api('locks')"), "the 4 s poll itself reads only the overview");
        assert_eq!(APP_JS.matches("setInterval(").count(), 2, "no new polling loop");
        assert!(APP_JS.contains("setInterval(watchForChanges, 4000);"));
        assert!(APP_JS.contains("      cardLockLine(card),"), "the reader shows the Card's lock line");
        let rail = app_function("renderRail");
        assert!(rail.contains("(tree.locked ? ' locked' : '')"), "a Locked tree's drawer is marked");
        assert!(rail.contains("`${(tree.count ?? 0).toLocaleString()} · locked`"), "in words, not only by colour");
        assert!(!rail.contains("filter((tree) => !tree.locked"), "a Locked tree is never hidden");
    }

    /// S05 (#128, S05-AC04/AC05): a Card in a Locked tree (its root included) offers no write, and
    /// each explanation names the Locked tree and its unlock. A Pinned target keeps editing, type
    /// changes and new successors; only moving, inserting in its place and deleting are refused,
    /// naming the pinning tree and the source Cards that hold the Links.
    #[test]
    fn a_locked_card_offers_no_write_and_a_pin_refuses_only_movement() {
        let Some(value) = lock_js(
            "(() => {
               const exported = { locks: [{ lock_id: 2, root: '3/0', seal: 'ab'.repeat(32), unlocked_at: null,
                 members: [{ address: '3/0', row_id: 30 }, { address: '3/1', row_id: 31 }, { address: '3/2', row_id: 32 }],
                 pins: [{ target: '5/1', target_row: 51, source_row: 31 }, { target: '5/1', target_row: 51, source_row: 32 }] }] };
               const member = { address: '3/1', lock: { lock_id: 2, tree: '3/0', since: 'x' }, pinned_by: [] };
               const root = { address: '3/0', lock: { lock_id: 2, tree: '3/0', since: 'x' }, pinned_by: [] };
               const pinned = { address: '5/1', lock: null, pinned_by: ['3/0'] };
               const free = { address: '6/1', lock: null, pinned_by: [] };
               const all = Object.keys(ZtLock.WRITES);
               const each = (card) => Object.fromEntries(all.map((action) => [action, ZtLock.writeGate(card, action, exported)]));
               let unknown = null;
               try { ZtLock.writeGate(free, 'publish', exported); } catch (error) { unknown = error.message; }
               return {
                 all, member: each(member), root: each(root), pinned: each(pinned), free: each(free),
                 unread: ZtLock.writeGate(pinned, 'delete', null),
                 commands: ZtLock.COMMAND_WRITES, unknown,
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        let all: Vec<&str> = value["all"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(
            all,
            ["edit", "bibtex", "type", "level", "form", "direct", "side", "insert", "move", "delete"],
            "every write the reader, the keys and the command bar offer"
        );
        for action in &all {
            for card in ["member", "root"] {
                let gate = &value[card][action];
                assert_eq!(gate["allowed"], false, "{card} {action}");
                assert_eq!(gate["code"], "locked");
                assert_eq!(gate["tree"], "3/0");
                let why = gate["why"].as_str().unwrap();
                assert!(why.contains("locked with tree 3/0") && why.contains("Unlock it from the tree's lock panel"), "{why}");
            }
            assert_eq!(value["free"][action]["allowed"], true, "an unlocked, unpinned Card keeps {action}");
        }
        for open in ["edit", "bibtex", "type", "level", "form", "direct", "side"] {
            assert_eq!(value["pinned"][open]["allowed"], true, "a pin is not a whole-tree Lock: {open} stays open");
        }
        for refused in ["insert", "move", "delete"] {
            let gate = &value["pinned"][refused];
            assert_eq!(gate["allowed"], false, "{refused}");
            assert_eq!(gate["code"], "pinned");
            assert_eq!(gate["holders"], json!([{"tree": "3/0", "lockId": 2, "sources": ["3/1", "3/2"]}]));
            let why = gate["why"].as_str().unwrap();
            assert!(why.contains("pinned by locked tree 3/0 (Links from 3/1, 3/2)"), "{why}");
            assert!(why.contains("Editing it and adding successors stay open"), "{why}");
        }
        assert_eq!(value["unread"]["allowed"], false, "the Card's own pin facts decide, even before the Locks are read");
        assert_eq!(value["unread"]["holders"], json!([{"tree": "3/0", "lockId": null, "sources": []}]));
        assert_eq!(
            value["commands"],
            json!({"e": "edit", "ty": "type", "lv": "level", "mf": "form", "n": "direct", "b": "side", "ins": "insert", "mv": "move", "del": "delete"})
        );
        assert_eq!(value["unknown"], "unknown write `publish`");
    }

    /// S05 (#128, S05-AC04): every entry point to a write asks the same gate — the reader's buttons
    /// (visible but disabled, titled with the reason), the keys, the command bar (listed, marked and
    /// explained) and the functions they all reach — and a refused write offers the tree's lock
    /// panel. Reading, the Table and Reply are never gated (S05-AC06).
    #[test]
    fn every_write_entry_point_asks_the_same_lock_gate() {
        for (name, action) in [
            ("editCard", "gateWrite(card, 'edit');"),
            ("editMetadata", "gateWrite(card, 'bibtex');"),
            ("setCardType", "gateWrite(card, 'type');"),
            ("deleteCard", "gateWrite(card, 'delete');"),
            ("moveCard", "gateWrite(card, 'move');"),
            ("insertCard", "gateWrite(card, 'insert');"),
            ("newCard", "if (kind !== 'topic') gateWrite(parent, kind);"),
        ] {
            let body = app_function(name);
            let gate = body.find(action).unwrap_or_else(|| panic!("{name} asks the gate: {body}"));
            if let Some(write) = body.find("api(") {
                assert!(gate < write, "{name} asks before any request");
            }
            if let Some(desk) = body.find("openEditor(") {
                assert!(gate < desk, "{name} asks before the writing desk opens");
            }
        }
        let command = app_function("runCommand");
        let gate = command
            .find("if (state.card && ZtLock.COMMAND_WRITES[name]) gateWrite(state.card, ZtLock.COMMAND_WRITES[name]);")
            .expect("the command bar asks the gate for every write word");
        assert!(gate < command.find("switch (name) {").unwrap(), "before any usage check");
        assert!(command.contains("gateWrite(state.card, 'level');") && command.contains("gateWrite(state.card, 'form');"));
        let keys = app_function("installKeys");
        for key in [
            "case 'n': return run(() => runCommand('n'));",
            "case 'b': return run(() => runCommand('b'));",
            "case 'e': return run(() => runCommand('e'));",
            "case 'm': return card ? run(() => moveCard()) : undefined;",
            "case 'i': return card && card.context === 'regular' ? run(insertCard) : undefined;",
            "case 'Delete': return card ? run(deleteCard) : undefined;",
        ] {
            assert!(keys.contains(key), "each write key reaches a gated function: {key}");
        }
        let reader = app_function("renderReader");
        assert!(reader.contains("const gate = ZtLock.writeGate(card, action, effectiveLocks());"));
        assert!(reader.contains("{ ...base, disabled: true, title: gate.why, cls: [base.cls, 'gated'].filter(Boolean).join(' ') }"));
        for button in [
            "actionButton('Edit', 'e', editCard, writeOpts('edit', { primary: true })),",
            "actionButton('Direct', 'n', () => newCard('direct'), writeOpts('direct',",
            "actionButton('Side', 'b', () => newCard('side'), regular ? writeOpts('side',",
            "actionButton('Insert', 'i', insertCard, regular ? writeOpts('insert',",
            // Move and Delete sit in More (zt 0.69.0); a gated entry stays there, greyed, with the reason.
            "['Move this Card', () => moveCard(), false, regular ? (writeOpts('move').title || null) : 'Tree roots cannot move'],",
            "['Delete Card', deleteCard, true, writeOpts('delete').title || null],",
        ] {
            assert!(reader.contains(button), "the button stays visible and asks the gate: {button}");
        }
        assert!(reader.contains("actionButton('Reply', 'r', replyTo, {"), "Reply is never gated");
        assert!(reader.contains("actionButton(spreads.has(card.address) ? 'On the Table ✓' : 'To the Table', 'p'"), "the Table is never gated");
        assert_eq!(APP_JS.matches("writeOpts(").count(), 6, "the six write buttons, and no other");
        // The command bar lists a gated write, marks it and explains it at once.
        let bar = app_function("installCommandBar");
        assert!(bar.contains("desc: gated ? `unavailable — ${gated.short}` : desc"));
        assert!(bar.contains("fail(Object.assign(new Error(item.gate.why), { gate: item.gate }));"));
        // A refusal — the page's own gate or the server's — offers the tree's lock panel.
        let fail = &APP_JS[APP_JS.find("const fail = (error) => {").expect("fail")..];
        let fail = &fail[..fail.find("\n  };").expect("fail ends")];
        assert!(fail.contains("error.gate ? error.gate.tree : error.refusal ? ZtLock.refusalTree(error.refusal) : null"), "{fail}");
        assert!(fail.contains("{ label: 'Lock panel', run: () => lockPanel(tree).catch(fail) }"));
        assert!(APP_CSS.contains(".btn.gated:disabled { border-style: dashed; }"), "a held slot, not only a paler colour");
    }

    /// S05 (#128, S05-AC06/AC07): a human Topic inside a Locked tree is shown and explained but
    /// not choosable for a Reply; a remembered locked Topic stays chosen with the reason, never
    /// replaced. A Save refused because the destination was locked meanwhile keeps the draft, names
    /// the refusal, offers the lock panel and is never retried on its own.
    #[test]
    fn a_locked_reply_destination_is_explained_and_never_replaced() {
        let Some(value) = lock_js(
            "{
               locked: ZtLock.destinationLock({ address: '1/0', lock: { lock_id: 3, tree: '1/0', since: 'x' }, pinned_by: [] }),
               pinned: ZtLock.destinationLock({ address: '2/0', lock: null, pinned_by: ['3/0'] }),
               free: ZtLock.destinationLock({ address: '4/0', lock: null, pinned_by: [] }),
             }",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        assert_eq!(value["locked"]["tree"], "1/0");
        let why = value["locked"]["why"].as_str().unwrap();
        assert!(why.contains("Topic 1/0 is in locked tree 1/0") && why.contains("your draft stays"), "{why}");
        assert_eq!(value["pinned"], Value::Null, "a pin leaves a Topic open for a reply");
        assert_eq!(value["free"], Value::Null);
        let editor = app_function("openEditor");
        assert!(editor.contains("value: String(index), disabled: Boolean(locked), title: locked ? locked.why : null,"));
        assert!(editor.contains("text: `${topic.title || '(untitled)'} · ${topic.address}${locked ? ' · locked' : ''}`"));
        assert!(editor.contains("paintDestination();"), "a remembered locked Topic is explained as the desk opens");
        assert!(
            !app_function("replyDestinations").contains("lock"),
            "the destination list is not filtered, so the chosen Topic is never silently replaced"
        );
        let reply = app_function("replyTo");
        assert!(reply.contains("if (result.reason === 'locked_destination' && result.refusal) error.refusal = result.refusal;"));
        assert!(
            !reply.contains("unlockTree(") && !reply.contains("api('unlock'") && !reply.contains("api('lock"),
            "a refused destination never unlocks anything"
        );
        // The desk saves only on Save or Ctrl+S: no retry after a refusal or an unlock.
        assert_eq!(editor.matches("doSave").count(), 3, "defined once, wired to the button and to Ctrl+S");
        assert!(editor.contains("saveBtn.addEventListener('click', doSave);"));
        let refused = editor.find("if (error.refusal && !refused) {").expect("the refusal branch");
        assert!(editor[refused..].contains("text: 'Lock panel'"));
    }

    /// S05 (#128, S05-AC01/AC03): each tree's cabinet menu offers Lock tree, or the active Lock's
    /// panel, note and unlock; a Locked tree wears a paper band with its seal in words on the desk
    /// and a strap in the cabinet; a Lock action repaints through the normal refresh (R222).
    #[test]
    fn the_cabinet_menu_and_band_follow_each_trees_lock() {
        let Some(value) = lock_js(
            "(() => {
               const exported = { locks: [{ lock_id: 5, root: '3/0', seal: '0123456789abcdef'.repeat(4), unlocked_at: null, members: [], pins: [] },
                                           { lock_id: 1, root: '7/0', seal: 'f'.repeat(64), unlocked_at: '2026-10-21T10:00:00Z', members: [], pins: [] }] };
               const ids = (items) => items.map((item) => item.id);
               return {
                 locked: ZtLock.treeActions('3/0', true, exported),
                 ended: ids(ZtLock.treeActions('7/0', false, exported)),
                 unread: ids(ZtLock.treeActions('3/0', true, null)),
                 free: ids(ZtLock.treeActions('9/0', false, exported)),
                 band: ZtLock.bandText(exported.locks[0]),
                 bare: ZtLock.bandText(null),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the lock rules were not run");
            return;
        };
        let locked: Vec<&str> = value["locked"].as_array().unwrap().iter().map(|item| item["id"].as_str().unwrap()).collect();
        assert_eq!(locked, ["open", "panel", "note", "unlock"]);
        assert_eq!(value["locked"][1]["note"], "seal 0123456789ab");
        assert_eq!(value["locked"][3]["label"], "Unlock tree…");
        assert_eq!(value["ended"], json!(["open", "lock"]), "an ended Lock leaves the tree unlocked");
        assert_eq!(value["unread"], json!(["open", "panel"]), "unread Locks: the panel reads them");
        assert_eq!(value["free"], json!(["open", "lock"]));
        assert_eq!(value["band"], "locked · seal 0123456789ab", "the band says it in words");
        assert_eq!(value["bare"], "locked");
        // The menu opens the same dialogs as the lock line and the panel, on drawers and stacks.
        let menu = &APP_JS[APP_JS.find("const treeMenu = (() => {").expect("tree menu")..];
        let menu = &menu[..menu.find("\n  })();").expect("menu end")];
        for call in ["await lockTree(tree.root);", "await lockPanel(tree.root);", "await editLockNote(lock);", "await unlockTree(lock);"] {
            assert!(menu.contains(call), "{call}");
        }
        for entry in ["'contextmenu'", "event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')", "}, 500);"] {
            assert!(menu.contains(entry), "right-click, the menu key and a long press: {entry}");
        }
        let arrows = menu.find("if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {").expect("the menu's arrows");
        let walk = menu[arrows..].find("items[(at").expect("walk");
        assert!(
            menu[arrows..arrows + walk].contains("event.stopPropagation();"),
            "the menu's arrows never reach the page's keys, which would walk the Map"
        );
        let rail = app_function("renderRail");
        assert!(rail.contains("lockBand('drawer', tree, lock),") && rail.contains("treeMenu.wire(el, tree);"));
        let desk = app_function("renderDesk");
        assert!(desk.contains("const stack = (tree) => {") && desk.contains("treeMenu.wire(el, tree);"));
        assert!(desk.contains("lockBand('desk', tree, tree.locked ? ZtLock.activeLock(effectiveLocks(), tree.root) : null),"));
        let band = app_function("lockBand");
        assert!(band.contains("h('span', { class: 'lbl', text: 'locked' })"), "visible text, not colour alone");
        assert!(
            band.contains("class: `lock-band band-${where}` + (motion ? ` band-${motion}` : '')"),
            "the band's own class names: `.drawer`, `.desk`, `.on` and `.off` belong to the cabinet and desk"
        );
        assert!(!APP_CSS.contains(".lock-band.drawer") && !APP_CSS.contains(".lock-band.desk"));
        assert!(band.contains("text: `seal ${ZtLock.sealShort(lock.seal)}`"));
        assert!(app_function("paintLocks").contains("bands.take(locks);"), "motion only for a changed Lock");
        let bands = &APP_JS[APP_JS.find("const bands = {").expect("bands")..];
        let bands = &bands[..bands.find("\n  };").expect("bands end")];
        assert!(
            bands.contains("requestAnimationFrame(") && bands.contains("for (const done of this.painting) this.played.add(done);"),
            "a refresh paints the rail twice in one frame; the motion survives to the frame the eye sees"
        );
        let after = app_function("afterLock");
        assert!(after.contains("await refresh().catch(fail);"), "the normal refresh repaints every copy: {after}");
        assert!(!after.contains("renderReader"));
        for rule in [".lock-band.band-desk {", ".lock-band.band-drawer {", ".stack.locked:hover .face { transform: none;", "@keyframes band-wrap", "@keyframes band-off"] {
            assert!(APP_CSS.contains(rule), "{rule}");
        }
        assert_eq!(APP_CSS.matches("--band: ").count(), 3, "light and both dark blocks");
        assert_eq!(APP_CSS.matches("--wax: ").count(), 3);
    }

    #[test]
    fn the_page_reads_each_feature_switch_from_the_overview_and_keeps_it_on_by_default() {
        let Some(value) = features_js(
            "{
               on: ZtFeatures.read(null),
               older: ZtFeatures.read({ fingerprint: 'x' }),
               one: ZtFeatures.read({ features: { search: false, ask: true, reply: true } }),
               all: ZtFeatures.read({ features: { search: false, ask: false, reply: false } }),
               odd: ZtFeatures.read({ features: { search: 'off', ask: null } }),
               same: ZtFeatures.changed(ZtFeatures.read(null), ZtFeatures.read({ features: { search: true, ask: true, reply: true } })),
               moved: ZtFeatures.changed(ZtFeatures.read(null), ZtFeatures.read({ features: { reply: false } })),
             }",
        ) else {
            eprintln!("node is not installed; the feature rules were not run");
            return;
        };
        let all_on = serde_json::json!({"search": true, "ask": true, "reply": true});
        assert_eq!(value["on"], all_on, "before any answer every feature is on");
        assert_eq!(value["older"], all_on, "a service without `features` leaves them on");
        assert_eq!(value["one"], serde_json::json!({"search": false, "ask": true, "reply": true}));
        assert_eq!(value["all"], serde_json::json!({"search": false, "ask": false, "reply": false}));
        assert_eq!(value["odd"], all_on, "only an exact `false` turns a feature off");
        assert_eq!(value["same"], false);
        assert_eq!(value["moved"], true);
    }

    #[test]
    fn each_command_and_key_belongs_to_its_own_feature() {
        let Some(value) = features_js(
            "{
               slash: ZtFeatures.forKey('/', false),
               ctrlK: ZtFeatures.forKey('k', true),
               ctrlShiftK: ZtFeatures.forKey('K', true),
               r: ZtFeatures.forKey('r', false),
               ctrlR: ZtFeatures.forKey('r', true),
               n: ZtFeatures.forKey('n', false),
               k: ZtFeatures.forKey('k', false),
               ask: ZtFeatures.forCommand('ask'),
               reply: ZtFeatures.forCommand('reply'),
               go: ZtFeatures.forCommand('go'),
               offAsk: ZtFeatures.allows({ search: true, ask: false, reply: true }, 'ask'),
               offOther: ZtFeatures.allows({ search: true, ask: false, reply: true }, 'reply'),
               none: ZtFeatures.allows({ search: false, ask: false, reply: false }, null),
               note: ZtFeatures.offNote('ask'),
             }",
        ) else {
            eprintln!("node is not installed; the feature rules were not run");
            return;
        };
        assert_eq!(value["slash"], "search");
        assert_eq!(value["ctrlK"], "search");
        assert_eq!(value["ctrlShiftK"], "search");
        assert_eq!(value["r"], "reply");
        assert_eq!(value["ctrlR"], Value::Null, "Ctrl+R still reloads the page");
        assert_eq!(value["n"], Value::Null);
        assert_eq!(value["k"], Value::Null);
        assert_eq!(value["ask"], "ask");
        assert_eq!(value["reply"], "reply");
        assert_eq!(value["go"], Value::Null);
        assert_eq!(value["offAsk"], false);
        assert_eq!(value["offOther"], true, "one switch gates only its own feature");
        assert_eq!(value["none"], true, "a key of no feature is never gated");
        let note = value["note"].as_str().expect("note");
        assert!(note.contains("zt config set gui_ask on"), "{note}");
    }

    #[test]
    fn a_switch_turned_back_on_shows_on_the_next_overview_poll() {
        let Some(value) = features_js(
            "(() => {
               const off = ZtFeatures.read({ features: { search: false, ask: false, reply: false } });
               const back = ZtFeatures.read({ features: { search: true, ask: true, reply: true } });
               return { moved: ZtFeatures.changed(off, back), back,
                        search: ZtFeatures.allows(back, ZtFeatures.forKey('/', false)),
                        reply: ZtFeatures.allows(back, ZtFeatures.forCommand('reply')) };
             })()",
        ) else {
            eprintln!("node is not installed; the feature rules were not run");
            return;
        };
        assert_eq!(value["moved"], true);
        assert_eq!(value["search"], true);
        assert_eq!(value["reply"], true);
        // Every poll and refresh takes the Overview before branching on content changes.
        // A feature switch therefore reaches the page even when the fingerprint stays put.
        let watch = app_function("watchForChanges");
        assert!(watch.contains("await updateFromOverview(overview);"), "{watch}");
        let update = app_function("updateFromOverview");
        let taken = update.find("takeOverview(overview, prints);").expect("the update takes the Overview");
        let gated = update.find("(initial || locksMoved || (changed").expect("content-dependent rendering");
        assert!(taken < gated, "{update}");
        assert!(APP_JS.contains("setInterval(watchForChanges, 4000);"));
        assert!(app_function("refresh").contains("return updateFromOverview(overview, { followRemoved });"));
        assert!(app_function("takeOverview").contains("applyFeatures(overview);"));
        assert!(app_function("boot").contains("await refresh(await overviewRead);"));
        let apply = app_function("applyFeatures");
        assert!(apply.contains("if (!ZtFeatures.changed(state.features, next)) return;"), "{apply}");
        assert!(apply.contains("paintFeatures();"));
        // `paintReader` paints the Card reader (`renderReader`) and, at a station, its station block.
        assert!(apply.contains("paintReader(); paintDistant();"), "the Reply actions come and go with the switch");
    }

    #[test]
    fn the_front_end_removes_a_switched_off_feature_whole_and_asks_nothing() {
        // The module loads before the page and is served on its own route.
        let features = INDEX_HTML.find("<script src=\"/features.js\" defer></script>").expect("features.js");
        let app = INDEX_HTML.find("<script src=\"/app.js\" defer></script>").expect("app.js");
        assert!(features < app);
        assert!(GUI_RS.contains("(Method::Get, \"/features.js\") => {"));
        // Search: the rail's search field is removed with its row, and the tray (the only caller
        // of `/api/search`) opens nothing, whether `/`, Ctrl+K, the field or the command bar asked.
        let paint = app_function("paintFeatures");
        assert!(paint.contains("$('#search-open').closest('.rail-search').hidden = !on('search');"), "{paint}");
        assert!(paint.contains("$('#ask-open').hidden = !on('ask');"), "{paint}");
        assert_eq!(APP_JS.matches("api(`search?").count(), 1, "one search call, inside the tray");
        let open = &APP_JS[APP_JS.find("    function open(text) {").expect("finder.open")..];
        let guard = open.find("if (!ZtFeatures.allows(state.features, 'search')) return;").expect("search guard");
        assert!(guard < open.find("if (!built) build();").expect("build"), "the tray is not even built");
        assert!(APP_JS.contains("if (ZtFeatures.allows(state.features, 'search') && trimmed &&"), "no `search \"…\"` suggestion");
        assert!(app_function("applyFeatures").contains("if (!next.search && finder.isOpen) finder.close();"));
        // Keys: one gate before every key of the switch, Ctrl+K included.
        let keys = app_function("installKeys");
        let gate = keys
            .find("if (!ZtFeatures.allows(state.features, ZtFeatures.forKey(event.key, event.ctrlKey || event.metaKey))) return;")
            .expect("key gate");
        assert!(gate < keys.find("finder.open();").expect("Ctrl+K"), "{keys}");
        // Ask: the button is hidden, the command neither offered nor run, and no question is asked.
        let ask = app_function("askBox");
        let ask_guard = ask.find("if (!ZtFeatures.allows(state.features, 'ask')) throw new Error(ZtFeatures.offNote('ask'));").expect("ask guard");
        assert!(ask_guard < ask.find("api('ask'").expect("ask call"));
        let reasons = app_function("askReasons");
        assert!(
            reasons.find("if (!ZtFeatures.allows(state.features, 'ask')) return {};").expect("reasons guard")
                < reasons.find("api('ask'").expect("reasons call")
        );
        assert_eq!(APP_JS.matches("api('ask'").count(), 2, "no other question call");
        assert!(APP_JS.contains("const offered = (syntax, scope) => available(scope)"));
        assert!(APP_JS.contains("if (!offered(syntax, scope)) continue;"), "the menu offers only what is on");
        assert!(app_function("showHelp").contains("COMMANDS.filter(([syntax, , scope]) => offered(syntax, scope))"));
        let run = app_function("runCommand");
        assert!(
            run.find("if (!ZtFeatures.allows(state.features, feature)) throw new Error(ZtFeatures.offNote(feature));").expect("command gate")
                < run.find("case 'ask': return askBox(rest.join(' '));").expect("ask case")
        );
        // Reply: the reader's and the distant slot's Reply are not drawn, and no reply is saved.
        assert!(APP_JS.contains("card.workspace === 'agent' && ZtFeatures.allows(state.features, 'reply') ? actionButton('Reply', 'r', replyTo, {"));
        assert!(APP_JS.contains("agent && ZtFeatures.allows(state.features, 'reply') ? h('button', {\n          class: 'distant-reply'")
            || APP_JS.contains("agent && ZtFeatures.allows(state.features, 'reply') ? h('button', {\r\n          class: 'distant-reply'"));
        let reply = app_function("replyTo");
        let reply_guard = reply.find("if (!ZtFeatures.allows(state.features, 'reply')) throw new Error(ZtFeatures.offNote('reply'));").expect("reply guard");
        assert!(reply_guard < reply.find("api('reply'").expect("reply call"));
        assert_eq!(APP_JS.matches("api('reply'").count(), 1, "no other reply call");
    }

    #[test]
    fn the_portable_service_answers_the_overview_and_the_tree_as_the_gui_reads_them() {
        let Some(answers) = portable_js("({ overview: ask('overview').body, tree: ask('tree?id=K').body, graph: ask('graph').body, other: ask('tree?id=Far') })") else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        let overview = &answers["overview"];
        assert_eq!(overview["trees"][0]["root"], "K");
        assert_eq!(overview["trees"][0]["count"], 8);
        assert_eq!(overview["trees"][0]["models"], 1, "a Model part is not a model");
        assert_eq!(overview["trees"][0]["terms"], 1);
        assert_eq!(overview["trees"][0]["literature_type"], "history", "the export keeps the shelf");
        assert_eq!(overview["stats"]["total"], 8);
        assert_eq!(overview["broken"], 1);
        assert!(overview["archive_root"].as_str().unwrap().contains("portable export"));
        assert_eq!(overview["features"], json!({ "search": true, "ask": true, "reply": true }));
        assert_eq!(answers["tree"]["kind"], "literature");
        assert_eq!(answers["tree"]["cards"].as_array().map(Vec::len), Some(8));
        let row = &answers["graph"]["nodes"][1];
        assert_eq!(row["address"], "K/1");
        assert_eq!(row["tree"], "K");
        assert_eq!(row["workspace"], "agent");
        assert_eq!(row["lock"], Value::Null);
        assert_eq!(row["pinned_by"], json!([]));
        assert_eq!(row["inbound"], 1, "only K/1|a|1 points at it");
        assert!(row.get("text").is_none() && row.get("html").is_none(), "a summary is no Card");
        assert_eq!(answers["other"]["status"], 400);
    }

    #[test]
    fn the_portable_service_answers_a_card_with_its_neighbours_inside_the_tree() {
        let Some(answers) = portable_js("({ one: ask('card?at=' + encodeURIComponent('K/1')).body, all: ask('card?at=K/1&sides=all&text=1').body, side: ask('card?at=' + encodeURIComponent('K/1|a')).body, head: ask('card?at=' + encodeURIComponent('K/2|a')).body, root: ask('card?at=K').body, gone: ask('card?at=' + encodeURIComponent('Far/1')) })") else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        let one = &answers["one"];
        assert_eq!(one["parent"]["address"], "K");
        assert_eq!(one["direct"]["address"], "K/2");
        assert_eq!(one["sides"].as_array().map(Vec::len), Some(1), "lean, as the service is");
        assert_eq!(one["sides_count"], 2);
        assert_eq!(one["body"], "见 [[K/2]]");
        assert_eq!(one["writable"], true);
        assert_eq!(one["context"], "regular");
        assert!(one.get("text").is_none());
        assert_eq!(one["reverse_links"][0]["address"], "K/1|a|1");
        assert_eq!(one["outbound"], json!([
            { "address": "K/2", "title": "Two", "workspace": "agent", "broken": false },
            { "address": "Gone", "title": "", "workspace": null, "broken": true },
        ]));
        assert_eq!(answers["all"]["sides"].as_array().map(Vec::len), Some(2));
        assert_eq!(answers["all"]["text"], "# One\n\n见 [[K/2]]");
        // A Link out of the tree keeps its title; a Term use is told apart.
        let links = answers["side"]["outbound"].as_array().unwrap();
        assert_eq!(links[0]["kind"], "term");
        assert_eq!(links[0]["label"], "均衡");
        assert_eq!(links[1]["title"], "Far card");
        assert_eq!(links[1]["workspace"], Value::Null);
        assert_eq!(answers["head"]["term_uses"][0]["address"], "K/1|a");
        assert_eq!(answers["head"]["term_use_count"], 1);
        assert_eq!(answers["head"]["term_facts"], json!({ "role": "card", "list": { "address": "K/2", "title": "Two" } }));
        assert_eq!(answers["root"]["context"], "tree-root");
        assert_eq!(answers["root"]["citation_key"], "K");
        assert_eq!(answers["root"]["parent"], Value::Null);
        assert_eq!(answers["gone"]["status"], 400);
        assert_eq!(answers["gone"]["body"]["error"], "Card `Far/1` is not in this portable export.");
    }

    #[test]
    fn a_portable_model_is_stored_once_and_read_in_the_order_the_card_came_by() {
        let Some(answers) = portable_js("[ask('card?at=K/2').body.model, ask('card?at=K/2&via=' + encodeURIComponent('K/3')).body.model, ask('card?at=K/1').body.model]") else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(answers[0]["head"]["address"], "K/2");
        assert_eq!(answers[0]["facet"], "设定");
        assert_eq!(answers[0]["models"][1]["address"], "K/3");
        assert_eq!(answers[1]["head"]["address"], "K/3");
        assert_eq!(answers[1]["models"][0]["address"], "K/3");
        assert_eq!(answers[2], Value::Null);
    }

    #[test]
    fn literature_trees_stand_on_their_type_shelf_in_a_fixed_order() {
        let Some(out) = layout_js(
            "(() => {
              const t = (root, literature_type) => ({ root, kind: 'literature', literature_type });
              const trees = [t('a', 'others'), t('b', 'economics'), t('c', 'history'), t('d', 'economics'), t('e')];
              const ids = (shelves) => shelves.map((s) => [s.id, s.label, s.trees.map((tree) => tree.root)]);
              return {
                filled: ids(L.shelves(trees)),
                noOthers: ids(L.shelves([t('b', 'economics')])),
                keepOthers: ids(L.shelves([t('b', 'economics')], 'others')),
                empty: ids(L.shelves([])),
                names: L.SHELVES.map((s) => s.id),
              };
            })()",
        ) else {
            eprintln!("node is not installed; the shelves were not run");
            return;
        };
        assert_eq!(out["filled"], json!([
            ["history", "History", ["c"]],
            ["economics", "Economics", ["b", "d"]],
            ["others", "Others", ["a", "e"]],
        ]), "a tree with no type stands in Others, and a shelf with nothing on it is not drawn");
        assert_eq!(out["noOthers"], json!([["economics", "Economics", ["b"]]]));
        assert_eq!(out["keepOthers"], json!([["economics", "Economics", ["b"]], ["others", "Others", []]]));
        assert_eq!(out["empty"], json!([]));
        assert_eq!(out["names"], json!(["history", "economics", "mathematics", "others"]));
    }

    #[test]
    fn every_route_that_needs_the_service_says_it_is_not_available() {
        let writes = ["edit", "create", "delete", "move", "insert", "batch", "reply", "ask", "export", "metadata", "hub/draft", "hub/check", "literature", "literature/check", "literature/type", "render", "scholar/artifact", "scholar/preview", "lock/plan", "anything-new"];
        let list = serde_json::to_string(&writes).unwrap();
        let Some(answers) = portable_js(&format!("({list}).map((route) => ask(route, 'POST', {{}})).concat([ask('scholar/works?q=x'), ask('register?ws=agent')])")) else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        for answer in answers.as_array().unwrap() {
            assert_eq!(answer["status"], 409, "{answer}");
            assert_eq!(answer["body"]["portable"], true);
            assert!(
                answer["body"]["error"].as_str().unwrap().ends_with(" is not available in the portable version."),
                "{answer}"
            );
        }
        assert_eq!(answers[0]["body"]["error"], "Editing a Card is not available in the portable version.");
        assert_eq!(answers[7]["body"]["error"], "Ask the box is not available in the portable version.");
    }

    #[test]
    fn a_portable_table_is_kept_as_the_reader_lays_it() {
        let Some(answers) = portable_js("(() => {
          const base = ask('spreads').body;
          const doc = { current: 'a', spreads: [{ id: 'a', name: 'a', cards: [] }] };
          const saved = ask('spreads', 'POST', { base, doc });
          const stale = { current: 'b', spreads: [{ id: 'b', name: 'b', cards: [] }] };
          return [base, saved, ask('spreads', 'POST', { base, doc: stale }), ask('spreads').body];
        })()") else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(answers[0], json!({ "current": null, "spreads": [] }));
        assert_eq!(answers[1]["status"], 200);
        assert_eq!(answers[2]["status"], 409);
        assert_eq!(answers[2]["body"]["code"], "spread_conflict");
        assert_eq!(answers[2]["body"]["current"], answers[1]["body"]);
        assert_eq!(answers[3]["current"], "a");
    }

    #[test]
    fn the_portable_search_reads_what_a_reader_sees_titles_first() {
        let Some(found) = portable_js(
            "(() => { const big = rules.open({ ...data, cards: [...Array(90).keys()].map((n) => ({ address: 'K/' + n, title: 'same', text: '', type: 'idea' })) }); return { price: ask('search?q=PRICE&ws=all&type=all&mode=entry').body, macro: ask('search?q=' + encodeURIComponent('K/2|a')).body, both: ask('search?q=' + encodeURIComponent('均衡 price')).body, none: ask('search?q=%20').body, typed: ask('search?q=price&type=model').body, capped: rules.respond(big, 'GET', '/api/search?q=same').body }; })()",
        ) else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        let addresses = |value: &Value| {
            value["results"].as_array().unwrap().iter().map(|row| row["address"].clone()).collect::<Vec<_>>()
        };
        // The title hit comes before the body hit, though the body hit reads first in the tree.
        assert_eq!(addresses(&found["price"]), [json!("K/1|b"), json!("K/1|a")]);
        assert_eq!(found["price"]["results"][1]["field"], "body");
        assert!(found["price"]["results"][1]["snippet"].as_str().unwrap().contains("Price"));
        assert_eq!(found["price"]["workspaces"], json!({ "agent": 2 }));
        assert_eq!(found["price"]["types"], json!({ "idea": 2 }));
        // A Term link reads as its label: its address and its macro are not what a reader sees.
        assert_eq!(found["macro"]["total"], 0);
        assert_eq!(addresses(&found["both"]), [json!("K/1|a")]);
        assert_eq!(found["none"]["total"], 0);
        // A type filter narrows the rows and leaves the counts that show what it would find.
        assert_eq!(found["typed"]["total"], 0);
        assert_eq!(found["typed"]["types"], json!({ "idea": 2 }));
        assert_eq!(found["capped"]["total"], 90);
        assert_eq!(found["capped"]["results"].as_array().map(Vec::len), Some(80));
    }

    #[test]
    fn a_portable_link_gives_the_gui_its_target_and_its_meaning() {
        let Some(answers) = portable_js("[rules.linkFacts('#/card/K%2F1%7Ca', '双方都不改变 · K/1|a'), rules.linkFacts('#/card/K/1', null), rules.linkFacts('#x', 'y'), rules.linkFacts('#/card/%E0%A4%A', 'y')]") else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(answers, json!([
            { "target": "K/1|a", "meaning": "双方都不改变" },
            { "target": "K/1", "meaning": "" },
            null,
            null,
        ]));
    }

    #[test]
    fn the_portable_reader_opens_only_its_own_format() {
        let Some(answers) = portable_js(
            "[rules.refusal({format:'zt-portable-export',version:2,cards:[{}]}), rules.refusal({format:'x'}), rules.refusal(null), rules.refusal({format:'zt-portable-export',version:9,cards:[{}]}), rules.refusal({format:'zt-portable-export',version:2,cards:[]})]",
        ) else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(answers[0], Value::Null);
        assert_eq!(answers[1], "This file is not a ZET export.");
        assert_eq!(answers[2], "This file is not a ZET export.");
        assert_eq!(answers[3], "This export has version 9; this page reads versions 2, 3, and 4.");
        assert_eq!(answers[4], "This export holds no Cards.");
    }

    #[test]
    fn the_portable_html_filter_keeps_what_the_renderer_writes_and_nothing_else() {
        let Some(answers) = portable_js(
            "({ tags: ['p', 'SPAN', 'iframe', 'table', 'script', 'style', 'object', 'embed', 'svg', 'form', 'link', 'meta', 'base'].map((tag) => rules.keepTag(tag)), attributes: [['a', 'href', '#/card/K%2F1'], ['a', 'href', 'javascript:alert(1)'], ['a', 'href', 'https://example.com'], ['a', 'href', '#1'], ['img', 'src', 'x'], ['img', 'onerror', 'x'], ['span', 'class', 'zt-link'], ['span', 'title', 'x'], ['span', 'style', 'color:red'], ['td', 'style', 'text-align: center'], ['iframe', 'data-chart', 'ab'], ['iframe', 'srcdoc', 'x'], ['iframe', 'src', 'x'], ['span', 'data-artifact', 'ab'], ['input', 'type', 'checkbox'], ['input', 'type', 'text'], ['input', 'disabled', '']].map((row) => rules.keepAttr(...row)) })",
        ) else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(
            answers["tags"],
            json!([true, true, true, true, false, false, false, false, false, false, false, false, false])
        );
        assert_eq!(
            answers["attributes"],
            json!([true, false, false, false, false, false, true, true, false, true, true, false, false, true, true, false, true])
        );
    }

    #[test]
    fn the_portable_reader_shows_only_a_raster_or_svg_figure() {
        let Some(answers) = portable_js(
            "[rules.figureSource({ type: 'image/png', base64: 'aGk=' }), rules.figureSource({ type: 'text/html', base64: 'aGk=' }), rules.figureSource({ type: 'image/png', base64: 'not base64!' }), rules.figureSource(undefined)]",
        ) else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(answers, json!(["data:image/png;base64,aGk=", null, null, null]));
    }

    #[test]
    fn portable_bmp_base64_accepts_large_payloads_and_rejects_malformed_input() {
        let Some(result) = page_module_js(
            "portable-rules.js",
            PORTABLE_RULES_JS,
            "ZtPortableRules",
            r#"(() => {
                const source = base64 => ZtPortableRules.figureSource({ type: 'image/bmp', base64 });
                const base64 = 'A'.repeat(16_777_216);
                return [source(base64) === 'data:image/bmp;base64,' + base64,
                        ...['ABC', 'A===', 'A=AA', ''].map(source)];
            })()"#,
        ) else {
            eprintln!("node is not installed; the portable BMP regression was not run");
            return;
        };
        assert_eq!(result, json!([true, null, null, null, null]));
    }

    #[test]
    fn the_portable_chart_page_is_filled_as_the_chart_route_fills_it() {
        let Some(answers) = portable_js(
            "[rules.chartDocument('<html data-theme=\"__ZT_THEME__\"><!--zt:katex--><!--zt:frame-->', 'dark', { frame: 'F$&', katexCss: 'C', katexJs: 'J' }), rules.chartDocument('<!--zt:frame-->__ZT_THEME__', 'light', { frame: 'F', katexCss: 'C', katexJs: 'J' })]",
        ) else {
            eprintln!("node is not installed; the portable rules were not run");
            return;
        };
        assert_eq!(
            answers[0],
            "<html data-theme=\"dark\"><style>C</style>\n<script>J</script><script>F$&</script><style>html { background: var(--zt-paper) !important; }</style>"
        );
        assert_eq!(
            answers[1],
            "<script>F</script><style>html { background: var(--zt-paper) !important; }</style>light"
        );
    }

    /// The reader's scripts are inlined into `index.html`, where a closing script tag or a comment
    /// opener in their text ends or bends the script element, though the file parses as JavaScript.
    #[test]
    fn the_portable_scripts_read_safely_inside_a_script_element() {
        for (name, source) in [("portable-rules.js", PORTABLE_RULES_JS), ("portable.js", PORTABLE_JS)] {
            assert!(!source.contains("</script"), "{name} holds a closing script tag");
            assert!(!source.contains("<!--"), "{name} holds a comment opener");
        }
    }

    /// The shipped page scripts parse: a broken statement in `app.js` or `layout.js` ships as a
    /// page that never boots, and no other test reads the whole file as a program. Node is the
    /// project's own checker (the wiki and the draft tests use it); without Node the check says so.
    #[test]
    fn the_page_scripts_parse_as_javascript() {
        let dir = tempfile::tempdir().expect("temp dir");
        for (name, source) in [
            ("app.js", APP_JS),
            ("layout.js", LAYOUT_JS),
            ("draft.js", DRAFT_JS),
            ("ask.js", ASK_JS),
            ("features.js", FEATURES_JS),
            ("lock.js", LOCK_JS),
            ("connections.js", CONNECTIONS_JS),
            ("portable-rules.js", PORTABLE_RULES_JS),
            ("portable.js", PORTABLE_JS),
        ] {
            let file = dir.path().join(name);
            fs::write(&file, source).expect("write the script");
            let output = match std::process::Command::new("node")
                .arg("--check")
                .arg(&file)
                .output()
            {
                Ok(output) => output,
                Err(_) => {
                    eprintln!("node is not installed; the page scripts were not parsed");
                    return;
                }
            };
            assert!(
                output.status.success(),
                "{name} does not parse: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    /// S04 (#146, S04-AC06, US014): an accepted write's save note names the stage and the advice
    /// count, puts the advice this save added before the advice the Card already carried, shows
    /// three and folds the rest; an answer that ran no check has no note.
    #[test]
    fn the_save_note_shows_new_advice_first_and_folds_the_rest() {
        let Some(out) = draft_js(
            "(() => {
               const check = { complete: true, rule_version: '0.4.1', policy_hash: 'abcdef0123456789ff', stage: 'advisory' };
               const warn = (rule, legacy) => ({ rule, fault: 'f', message: `${rule}  message\\n${'字'.repeat(200)}`, legacy });
               return {
                 none: draft.checkNote({ address: '1/1' }),
                 clean: draft.checkNote({ address: '1/1', warnings: [], check }),
                 mixed: draft.checkNote({ address: '1/1', warnings: [warn('R2', true), warn('R3', false), warn('R4', false), warn('R5', true), warn('R6', false)], check }),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(out["none"], Value::Null);
        assert_eq!(out["clean"]["summary"], json!("check · advisory · no advice"));
        assert_eq!(out["clean"]["shown"], json!([]));
        let mixed = &out["mixed"];
        assert_eq!(mixed["summary"], json!("check · advisory · 5 advice · 3 new, 2 already there"));
        assert_eq!(mixed["versions"], json!("zt-check 0.4.1 · policy abcdef012345"));
        let rules = |key: &str| -> Vec<String> {
            mixed[key].as_array().expect(key).iter().map(|line| line["rule"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(rules("shown"), ["R3", "R4", "R6"], "new advice first, three shown");
        assert_eq!(rules("folded"), ["R2", "R5"], "the advice already there folds under +N");
        let text = mixed["shown"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("R3 message ") && text.ends_with('…'), "one clipped line: {text}");
        assert_eq!(text.chars().count(), 140);
    }

    /// S04 (#146, S04-AC06, US015): a refused write's slip lists the blocking lines first and folds
    /// the advice; each line finds its sentence in the draft (also after a measure prefix); a check
    /// that could not finish names its reason; any other error is not a Card check.
    #[test]
    fn a_card_check_refusal_lists_the_blocking_lines_and_finds_them_in_the_draft() {
        let Some(out) = draft_js(
            "(() => {
               const refused = draft.checkRefusal({
                 error: 'card_check', address: '1/1', blocking: 2,
                 faults: ['1/1 R3 丙；丁。'],
                 diagnostics: [
                   { rule: 'R9', fault: 'old', key: '旧的句子', message: '旧的句子', severity: 'advise', legacy: true },
                   { rule: 'R3', fault: 'semicolon', key: '丙；丁。', message: '丙；丁。', severity: 'block', legacy: false },
                   { rule: 'R2', fault: 'sentence_length', key: '(30 字 > 25) 这是一个很长的句子。', message: '30 字 > 25: 这是一个很长的句子。', severity: 'block', legacy: false },
                 ],
               });
               const text = '# 标题\\n\\n丙；丁。这是一个很长的句子。\\n';
               return {
                 refused,
                 found: refused.blocking.map((line) => draft.locateFault(text, line)),
                 missing: draft.locateFault('# 别的\\n', refused.blocking[0]),
                 lines: draft.checkRefusal({ error: 'card_check', blocking: 1, faults: ['1/1 R3 丙；丁。', '1/1 R4 (advisory) 被看见。'] }),
                 incomplete: draft.checkRefusal({ error: 'check_incomplete', reason: 'target_budget', message: 'check_incomplete: too many Link targets' }),
                 other: draft.checkRefusal({ error: 'card_locked' }),
                 absent: draft.checkRefusal(undefined),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        let refused = &out["refused"];
        assert_eq!(refused["incomplete"], json!(false));
        let rules = |value: &Value| -> Vec<String> {
            value.as_array().unwrap().iter().map(|line| line["rule"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(rules(&refused["blocking"]), ["R3", "R2"]);
        assert_eq!(rules(&refused["advice"]), ["R9"], "legacy advice is folded, never blocking");
        assert!(refused["headline"].as_str().unwrap().starts_with("2 blocking faults: nothing was saved and the draft is kept."));
        assert_eq!(out["found"], json!([{ "start": 6, "end": 10 }, { "start": 10, "end": 20 }]));
        assert_eq!(out["missing"], Value::Null);
        assert_eq!(rules(&out["lines"]["blocking"]), ["R3"], "the human lines stand in for missing diagnostics");
        assert_eq!(out["lines"]["advice"][0]["text"], json!("被看见。"));
        assert_eq!(out["incomplete"]["incomplete"], json!(true));
        assert_eq!(out["incomplete"]["detail"], json!("check_incomplete: too many Link targets"));
        assert_eq!(out["other"], Value::Null);
        assert_eq!(out["absent"], Value::Null);
    }

    /// S04 (#146, S04-AC06): every desk save hands its answer to the save note, and every refusal
    /// reaches the desk's correction slip: `api()` keeps the 400's `check`, a Reply's
    /// `saved:false, reason:card_check` raises it, the slip lies beside Save, and a check refusal
    /// offers no Lock panel and saves nothing again on its own.
    #[test]
    fn every_gui_write_shows_its_check_beside_the_save_result() {
        assert!(APP_JS.contains("if (data.check) error.check = data.check;"));
        assert!(APP_JS.contains("if (result.reason === 'card_check' && result.check) error.check = result.check;"));
        // create, Literature create, edit, insert: one `.then(keep)` each.
        assert_eq!(APP_JS.matches(".then(keep)").count(), 4);
        // the hub draft's edit and create, the metadata save, the Reply.
        assert_eq!(APP_JS.matches("return keep(saved);").count(), 2);
        assert_eq!(APP_JS.matches("return keep(result);").count(), 2);
        assert!(APP_JS.contains("const note = ZtDraft.checkNote(result || accepted);"));
        assert_eq!(APP_JS.matches("`, result);").count(), 3, "ty, lv and mf pass their answer");
        assert!(APP_JS.contains("const refused = ZtDraft.checkRefusal(error.check);"));
        assert!(APP_JS.contains("if (error.refusal && !refused) {"), "no Lock panel for a check refusal");
        assert!(APP_JS.contains("        deskCheck,\n        h('div', { class: 'dlg-foot' }, msg, cancelBtn, saveBtn),"));
        assert_eq!(APP_JS.matches("doSave()").count(), 1, "only Ctrl+S saves again; nothing retries");
        for class in [".desk-check {", ".desk-check-line.advice", ".toast-check-line.legacy"] {
            assert!(APP_CSS.contains(class), "{class}");
        }
    }

    /// S18 (#99, D241): the desk opens with an empty claim title, then the supplied relation prefix
    /// in the body, then the generated-section marker. The title is the first line, so the selector
    /// can find the prefix where the desk put it.
    #[test]
    fn the_reply_desk_starts_with_the_title_then_the_supplied_prefix() {
        let Some(out) = draft_js("{ fresh: draft.replyDraft('印证', '5/1|a') }") else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(
            out["fresh"],
            json!("# \n\n印证 [[5/1|a]]：\n\n<!-- zt:reverse-links -->\n")
        );
    }

    /// S18 (#99, AC02/D244): the relation selector replaces the supplied prefix where the desk put
    /// it and leaves every sentence the reader composed byte for byte.
    #[test]
    fn the_relation_selector_replaces_only_the_supplied_prefix() {
        let Some(out) = draft_js(
            "{\
               swapped: draft.replySwapPrefix(draft.replyDraft('印证', '5/1|a'), '印证 [[5/1|a]]：', '反驳 [[5/1|a]]：'),\
               composed: draft.replySwapPrefix('# 融资约束\\n\\n印证 [[5/1|a]]：外部融资越贵，剩余控制权越值钱。\\n', '印证 [[5/1|a]]：', '放宽 [[5/1|a]]：'),\
               twice: draft.replySwapPrefix(draft.replySwapPrefix(draft.replyDraft('印证', '5/1|a'), '印证 [[5/1|a]]：', '反驳 [[5/1|a]]：'), '反驳 [[5/1|a]]：', '对应 [[5/1|a]]：')\
             }",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(
            out["swapped"],
            json!("# \n\n反驳 [[5/1|a]]：\n\n<!-- zt:reverse-links -->\n"),
            "the supplied prefix is replaced, and the title stays first"
        );
        assert_eq!(
            out["composed"],
            json!("# 融资约束\n\n放宽 [[5/1|a]]：外部融资越贵，剩余控制权越值钱。\n"),
            "the reader's own sentence is untouched"
        );
        assert_eq!(
            out["twice"],
            json!("# \n\n对应 [[5/1|a]]：\n\n<!-- zt:reverse-links -->\n"),
            "a second change leaves one prefix, not two"
        );
    }

    /// S18 (#99, AC02): a prefix the reader removed comes back at the start of the body, after the
    /// title heading, never above it — the desk cannot put the title out of its first line.
    #[test]
    fn a_removed_prefix_comes_back_after_the_title() {
        let Some(out) = draft_js(
            "{\
               removed: draft.replySwapPrefix('# 融资约束\\n\\n外部融资越贵。\\n', '印证 [[5/1|a]]：', '对应 [[5/1|a]]：'),\
               tight: draft.replySwapPrefix('# 融资约束\\n外部融资越贵。', '印证 [[5/1|a]]：', '对应 [[5/1|a]]：'),\
               title_only: draft.replySwapPrefix('# 融资约束', '印证 [[5/1|a]]：', '对应 [[5/1|a]]：')\
             }",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(
            out["removed"],
            json!("# 融资约束\n\n对应 [[5/1|a]]：\n\n外部融资越贵。\n"),
            "the title stays first and the reader's sentence follows the prefix"
        );
        assert_eq!(
            out["tight"],
            json!("# 融资约束\n\n对应 [[5/1|a]]：\n\n外部融资越贵。"),
            "a body line without a blank line after the title still gets the prefix after it"
        );
        assert_eq!(
            out["title_only"],
            json!("# 融资约束\n\n对应 [[5/1|a]]：\n\n"),
            "a title-only draft gets the prefix in its empty body"
        );
    }

    /// S18 (#99, AC03/AC04/D243/D246): the desk starts on the human Topic the reader replied in
    /// last — even when a Topic titled `回应` exists — and offers the default `回应` only when there
    /// is no usable recent Topic. A preference whose Topic is gone is never followed by address.
    #[test]
    fn the_reply_destination_is_the_last_topic_then_the_default() {
        let Some(out) = draft_js(
            "{\
               recent: draft.replyDestination([{address:'3/0',title:'项目'},{address:'5/0',title:'回应'}], '3/0', '回应'),\
               fallback: draft.replyDestination([{address:'3/0',title:'项目'},{address:'5/0',title:'回应'}], null, '回应'),\
               none: draft.replyDestination([{address:'3/0',title:'项目'}], null, '回应'),\
               gone: draft.replyDestination([{address:'3/0',title:'项目'}], '9/0', '回应'),\
               empty: draft.replyDestination([], null, '回应'),\
               spaced: draft.replyDestination([{address:'5/0',title:' 回应 '}], null, '回应')\
             }",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        let address = |name: &str| out[name].get("address").cloned().unwrap_or(Value::Null);
        assert_eq!(address("recent"), json!("3/0"), "the Topic used last wins over 回应");
        assert_eq!(address("fallback"), json!("5/0"), "the default Topic when nothing was used");
        assert_eq!(address("none"), Value::Null, "no Topic yet: the desk offers to create 回应");
        assert_eq!(address("gone"), Value::Null, "a vanished preference is not followed");
        assert_eq!(address("empty"), Value::Null);
        assert_eq!(address("spaced"), json!("5/0"), "a padded 回应 title is the default Topic");
    }

    /// S18 (#99): the reader's Reply action, its `r` key, the four offered relation words, the
    /// destination selector, the browser-local preference and the refusal path all exist in the
    /// shipped page, and the page never posts a human write through any other route.
    #[test]
    fn the_front_end_replies_to_an_agent_card_from_the_human_workspace() {
        let reply = &APP_JS[APP_JS.find("const REPLY_KINDS = [").expect("REPLY_KINDS")..];
        let reply = &reply[..reply.find("];").expect("end of REPLY_KINDS")];
        for word in ["印证", "反驳", "放宽", "对应"] {
            assert!(reply.contains(word), "the reply selector offers {word}: {reply}");
        }
        assert!(
            APP_JS.contains("async function replyTo(card = state.card)"),
            "the page has one reply path, which names its Card: {APP_JS}"
        );
        assert!(
            APP_JS.contains("case 'r': return card && card.workspace === 'agent' ? run(replyTo) : undefined;"),
            "r opens Reply only for an agent Card, and only outside an input"
        );
        assert!(APP_JS.contains("actionButton('Reply', 'r', replyTo"), "the reader shows the Reply action");
        assert!(APP_JS.contains("api('reply'"), "Reply saves through the GUI-only route");
        assert!(APP_JS.contains("store.set('zt-reply-topic'"), "the destination is remembered after a save");
        assert!(APP_JS.contains("store.get('zt-reply-topic')"), "a stale destination is resolved, not followed");
        assert!(APP_JS.contains("new Topic ${reply.fallback}"), "an empty archive offers the default Topic");
        assert!(APP_JS.contains("target.fingerprint = result.target.authored_fingerprint;"), "a changed target refreshes the captured fingerprint");
        assert!(APP_JS.contains("target.card_id = result.target.card_id;"), "a changed target refreshes the captured Card ID");
        assert!(APP_JS.contains("'agent-card'"), "the command bar offers reply only for an agent Card");
        // The desk's draft rules live in the DOM-free module the page loads, so the title stays
        // first and the relation selector changes only the supplied prefix.
        assert!(INDEX_HTML.contains("<script src=\"/draft.js\" defer></script>"), "the page loads the draft module");
        for used in [
            "ZtDraft.replyDraft(",
            "ZtDraft.replySwapPrefix(",
            "ZtDraft.replyDestination(",
        ] {
            assert!(APP_JS.contains(used), "the reply desk uses {used}");
        }
        assert!(
            !APP_JS.contains("text.value.startsWith(before)"),
            "the supplied prefix is found inside the draft, not matched against the whole text"
        );
        // `r` acts only in reader navigation: the desk, the finder and an input keep their keys.
        let keys = &APP_JS[APP_JS.find("function installKeys()").expect("installKeys")..];
        let r = keys.find("case 'r':").expect("the r key");
        for guard in [
            "if (state.editing || finder.isOpen) return;",
            "if (study.isOpen()) { study.key(event); return; }",
            "if (isTyping(event.target) || event.ctrlKey || event.metaKey || event.altKey) return;",
        ] {
            let at = keys
                .find(guard)
                .unwrap_or_else(|| panic!("the key handler keeps its guard: {guard}"));
            assert!(at < r, "`{guard}` is checked before the r key");
        }
        // Cancelling the desk performs no write: the one reply POST is inside the desk's save, and
        // a desk that resolves without an address stores nothing and opens nothing.
        let reply_to = &APP_JS[APP_JS
            .find("async function replyTo(card = state.card)")
            .expect("replyTo")..];
        let save = reply_to.find("save: async (text) =>").expect("the reply save");
        assert!(reply_to[save..].contains("api('reply'"), "the save posts the reply");
        assert!(reply_to[save..].contains("card_id: target.card_id"), "the save binds the reply to the captured Card ID");
        assert!(!reply_to[..save].contains("api('reply'"), "opening or cancelling the desk posts nothing");
        assert!(reply_to.contains("if (!address) return;"), "a cancelled desk saves nothing");
        let saved = reply_to.find("if (result.saved)").expect("the saved branch");
        let remembered = reply_to.find("store.set('zt-reply-topic'").expect("the preference");
        assert!(saved < remembered, "the destination is remembered only after a successful save");
        // No MCP tool writes a human Card, and Reply adds no route of its own beyond /api/reply.
        assert_eq!(APP_JS.matches("api('reply'").count(), 1);
        assert!(!include_str!("mcp.rs").contains("\"reply\""), "Reply is not an MCP tool");
    }

    /// S11 (#153, US040): the reader shows ordinary Reverse links under `Referred by` and Term
    /// uses in a second row of their own, each from its own list, and hides the second row when
    /// there is none; the broken-links dialog names a broken Term use's word and its reason.
    #[test]
    fn the_front_end_shows_term_uses_apart_from_reverse_links_and_names_broken_term_facts() {
        let reader = &APP_JS[APP_JS.find("function renderReader()").expect("the reader")..];
        let reader = &reader[..reader.find("card.outbound.length ?").expect("the links-out row")];
        assert!(
            reader.contains("h('div', { class: 'section-label', text: `Referred by · ${referredCount(card)}` })")
                && reader.contains("chipRow(referredBy(card), (link) => chip(link), referredCount(card), async () => referredBy(await cardWith(card, 'inbound')))"),
            "Referred by is built from the ordinary Reverse links: {reader}"
        );
        // #242: the Term-use chips are laid out when the disclosure first opens.
        assert!(
            reader.contains("termUseCount(card) ? h('details', {\n        class: 'term-uses',")
                && reader.contains("h('summary', { class: 'section-label', text: `Term uses · ${termUseCount(card)}` })")
                && reader.contains("fold.append(chipRow(uses, (link) => termUseChip(link)));")
                && reader.contains("if (!fold.open || fold.dataset.laid) return;")
                && reader.contains(": null,"),
            "Term uses is its own folded row, absent when the list is empty: {reader}"
        );
        assert!(!reader.contains("card.inbound.map"), "the reader no longer lists the merged inbound set");
        assert!(APP_JS.contains(
            "function referredBy(card) { return Array.isArray(card.reverse_links) ? card.reverse_links : card.inbound; }"
        ));
        assert!(APP_JS.contains(
            "function termUses(card) { return Array.isArray(card.term_uses) ? card.term_uses : []; }"
        ));
        // A Term-use chip is the ordinary chip (it opens the source Card) with the authored word.
        let term_chip = &APP_JS[APP_JS.find("function termUseChip(link)").expect("the term chip")..];
        let term_chip = &term_chip[..term_chip.find("function actionButton").expect("end")];
        assert!(term_chip.contains("chip(link, 'term-use')"), "{term_chip}");
        assert!(term_chip.contains("class: 'term-word'") && term_chip.contains("text: link.label"), "{term_chip}");
        // The broken dialog keeps the ordinary text and adds the term fact only for a Term use.
        let broken = &APP_JS[APP_JS.find("async function showBroken()").expect("the dialog")..];
        let broken = &broken[..broken.find("// ------------------------------------------------------------ tree locks").expect("end")];
        assert!(broken.contains("h('span', { class: 't', text: `${item.title} → ${item.target}` })"));
        assert!(broken.contains("brokenTermFact(item) ? h('span', { class: 'term-fact', text: brokenTermFact(item) }) : null"));
        assert!(broken.contains("if (item.label == null) return '';"), "an ordinary Link has no term fact");
        assert!(
            broken.contains("item.reason === 'not_head' ? 'not a Term head' : 'missing'"),
            "both reasons are named: {broken}"
        );
        // Run the shipped fact rule itself under Node when it is installed.
        let start = broken.find("function brokenTermFact(item)").expect("the fact rule");
        let rule = &broken[start..];
        let rule = &rule[..rule.find("\n  }\n").expect("end of the rule") + 4];
        let script = format!(
            "{rule}\nconsole.log(JSON.stringify([\
             brokenTermFact({{label: null, reason: 'missing'}}),\
             brokenTermFact({{label: '需求', reason: 'missing'}}),\
             brokenTermFact({{label: '需求', reason: 'not_head'}})]));"
        );
        if let Ok(out) = std::process::Command::new("node").arg("-e").arg(&script).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout).trim(),
                r#"["","“需求” · missing","“需求” · not a Term head"]"#
            );
        }
        let css = &APP_CSS[APP_CSS.find(".chip .term-word {").expect("the term word style")..];
        let css = &css[..css.find('\n').unwrap()];
        assert!(css.contains("var(--ink-soft)") && !css.contains('#'), "theme ink only: {css}");
        assert!(APP_CSS.contains(".chip .term-fact { flex: none;"), "the fact is never cut off");
    }

    /// A Tree style with an icon is a seal: one box at the head of the card's top row, in the home
    /// tree's colours (edge draws the rim and icon, fill the box when both are set), never an icon
    /// inside a coordinate stamp. Stamp ink takes the better-reading of the two colours per paper.
    #[test]
    fn a_tree_style_icon_is_a_seal_in_its_own_box() {
        let seal = js_function("  function styleSeal(");
        assert!(seal.contains("role: 'img'"), "{seal}");
        assert!(seal.contains("edge ?? fill"), "{seal}");
        assert!(seal.contains("--seal-ink"), "{seal}");
        assert!(!seal.contains("?? 'currentColor'"), "pure icons inherit CSS ink: {seal}");
        assert!(seal.contains("--seal-body"), "{seal}");
        assert!(!APP_JS.contains("zt-tree-icon"), "no tree icon is drawn inside a stamp any more");
        // Card icons and tinted seals share a row. The separate surface supplies the face colours.
        let face = js_function("  function applyCardAppearance(");
        assert!(face.contains("cardSeals"), "{face}");
        assert!(face.contains("surfaceStyle"), "{face}");
        assert!(face.contains("zt-seals"), "{face}");
        let css = css_rule(".zt-seal");
        assert!(css.contains("border: 1.3px solid var(--seal-ink);"), "{css}");
        assert!(css.contains("background: var(--seal-body);"), "{css}");
        assert!(css.contains("color: var(--seal-ink);"), "{css}");
        let card_seal = css_rule(".zt-card-seal");
        assert!(card_seal.contains("--seal-ink: var(--ink)"), "{card_seal}");
        assert!(APP_CSS.contains(".zt-seals"), "Card seals have a shared layout");
        let start = APP_JS.find("  const luminance = (hex) => {").expect("the ink rule");
        let rule = &APP_JS[start..];
        let rule = &rule[..rule.find("  /**\n   * A Tree style's ink").expect("ink doc")];
        let ink = js_function("  function explicitTreeInk(style) {");
        let script = format!(
            "const hexColor = (v) => typeof v === 'string' && /^#[\\da-f]{{6}}$/i.test(v) ? v.toLowerCase() : null;\n\
             {rule}{ink}\nconsole.log(JSON.stringify([\
             explicitTreeInk({{fill: '#1f3f8a', edge: '#d4a72c'}}),\
             explicitTreeInk({{edge: '#1b7f74'}}),\
             explicitTreeInk({{fill: '#c9a15a'}}),\
             explicitTreeInk(null)]));"
        );
        if let Ok(out) = std::process::Command::new("node").arg("-e").arg(&script).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout).trim(),
                r##"["light-dark(#1f3f8a, #d4a72c)","#1b7f74","#c9a15a",null]"##
            );
        }
    }

    #[test]
    fn multi_style_seals_pure_icons_and_overflow_render_in_dom() {
        let mut script = String::new();
        script.push_str(
            "const state = { styles: new Map(), deletedStyles: new Set(), treeMeta: new Map(), stylesRevision: 0 };\n\
             const styleId = (s) => s?.style_id ?? s?.id ?? null;\n\
             const staleAppearance = () => false;\n\
             const hexColor = (v) => typeof v === 'string' && /^[#][\\da-f]{6}$/i.test(v) ? v.toLowerCase() : null;\n\
             const treeKey = (v) => typeof v === 'string' ? v : v?.tree ?? '';\n\
             const CONN = { treeOf: (a) => (a || '').split('/')[0], roleOf: () => 'literature' };\n\
             const treeHueOf = () => 164;\n\
             const automaticTreeInk = 'oklch(var(--tree-l) var(--tree-c) var(--tree-h))';\n\
             const styleTooltips = new WeakMap();\n\
             class NodeShim {\n\
               constructor(tag) { this.tag = tag; this.className = ''; this.attributes = {}; this.children = []; this.dataset = {}; this.title = ''; this.parentElement = null;\n\
                 this.style = { _p: {}, setProperty(k,v){this._p[k]=v;}, removeProperty(k){delete this._p[k];} }; }\n\
               get childNodes() { return this.children; }\n\
               get classList() { const self = this; return { add(c){ const parts = new Set(self.className.split(/\\s+/).filter(Boolean)); parts.add(c); self.className = [...parts].join(' '); }, contains(c){ return self.className.split(/\\s+/).includes(c); } }; }\n\
               setAttribute(k, v) { if (k === 'class') this.className = String(v); else this.attributes[k] = String(v); }\n\
               getAttribute(k) { return k === 'class' ? this.className : this.attributes[k] ?? null; }\n\
               removeAttribute(k) { delete this.attributes[k]; }\n\
               append(...xs) { for (const x of xs.flat()) if (x != null) { if (typeof x === 'string') this.children.push({ text: x }); else { x.parentElement = this; this.children.push(x); } } }\n\
               prepend(...xs) { const add = xs.flat().filter(Boolean).map((x) => typeof x === 'string' ? { text: x } : (x.parentElement = this, x)); this.children = [...add, ...this.children]; }\n\
               before(...xs) { if (!this.parentElement) return; const i = this.parentElement.children.indexOf(this); const add = xs.flat().filter(Boolean).map((x) => (x.parentElement = this.parentElement, x)); this.parentElement.children.splice(i, 0, ...add); }\n\
               remove() { if (!this.parentElement) return; const i = this.parentElement.children.indexOf(this); if (i >= 0) this.parentElement.children.splice(i, 1); this.parentElement = null; }\n\
               replaceWith(...xs) { if (!this.parentElement) return; const i = this.parentElement.children.indexOf(this); const add = xs.flat().filter(Boolean).map((x) => (x.parentElement = this.parentElement, x)); this.parentElement.children.splice(i, 1, ...add); this.parentElement = null; }\n\
               matches(sel) { return sel.split(',').some((p) => { const req = p.trim().split('.').filter(Boolean); return req.every((c) => this.classList.contains(c)); }); }\n\
               _match(sel, direct) {\n\
                 if (sel.includes(':scope > ')) {\n\
                   const parts = sel.split(':scope > ').pop().split(',').map((s) => s.trim());\n\
                   return this.children.filter((c) => c instanceof NodeShim && parts.some((p) => p.includes(':is(') ? true : c.matches(p)));\n\
                 }\n\
                 const out = []; const walk = (n) => { for (const c of n.children) if (c instanceof NodeShim) { if (c.matches(sel)) out.push(c); if (!direct) walk(c); } }; walk(this); return out;\n\
               }\n\
               querySelector(sel) {\n\
                 if (sel.startsWith(':scope > :is(')) {\n\
                   const top = this.children.find((c) => c instanceof NodeShim && ['top','card-meta','pullout-head','sd-head','addrs','stamps'].some((cls) => c.classList.contains(cls)));\n\
                   if (!top) return null;\n\
                   if (top.classList.contains('addrs') || top.classList.contains('stamps')) return top;\n\
                   return top.children.find((c) => c instanceof NodeShim && (c.classList.contains('addrs') || c.classList.contains('stamps'))) ?? null;\n\
                 }\n\
                 return this._match(sel, sel.startsWith(':scope >'))[0] ?? null;\n\
               }\n\
               querySelectorAll(sel) { return this._match(sel, false); }\n\
             }\n\
             const document = { createElement: (t) => new NodeShim(t), createElementNS: (_, t) => new NodeShim(t), createTextNode: (t) => ({ text: t }) };\n\
             const h = (tag, props = {}, ...kids) => { const el = new NodeShim(tag); for (const [k, v] of Object.entries(props || {})) { if (v == null) continue; if (k === 'class') el.className = v; else if (k === 'text') el.textContent = v; else if (k === 'style') el.setAttribute('style', v); else el.setAttribute(k, v); } el.append(...kids); return el; };\n\
             const buildSafeSvg = (svg) => svg ? new NodeShim('svg') : null;\n",
        );
        for head in [
            "  function resolveStyle(",
            "  function cardStyleIds(",
            "  function resolveCardStyles(",
            "  function resolveTreeStyle(",
            "  const luminance = (hex) => {",
            "  function explicitTreeInk(",
            "  function cardAppearance(",
            "  function appearanceSignature(",
            "  function styleSeal(",
            "  function sealGroup(",
            "  function applyCardAppearance(",
        ] {
            if head == "  const luminance = (hex) => {" {
                let start = APP_JS.find(head).expect(head);
                let end = APP_JS[start..].find("  /**\n   * A Tree style's ink").unwrap();
                script.push_str(&APP_JS[start..start + end]);
                script.push('\n');
            } else if head == "  function explicitTreeInk(" {
                script.push_str(js_function("  function explicitTreeInk("));
                script.push_str("\n  const styleSignature = (style) => style ? [styleId(style), style.name, style.fill, style.edge, style.svg] : null;\n");
            } else {
                script.push_str(js_function(head));
                script.push('\n');
            }
        }
        script.push_str(
            "const mkStyle = (id, name, extra = {}) => ({ style_id: id, name, ...extra });\n\
             const svg = '<svg viewBox=\"0 0 24 24\"><circle cx=\"12\" cy=\"12\" r=\"6\"/></svg>';\n\
             const homeTree = mkStyle('t_egypt', 'EgyptTree', { fill: '#1e3a8a', edge: '#d4af37', svg });\n\
             const bio = mkStyle('s_bio', 'Biography', { svg });\n\
             const egyptCard = mkStyle('t_egypt', 'EgyptTree', { fill: '#1e3a8a', edge: '#d4af37', svg });\n\
             const law = mkStyle('s_law', 'Law', { fill: '#e0f2fe', edge: '#0369a1', svg });\n\
             const econ = mkStyle('s_econ', 'Economy', { svg });\n\
             const meth = mkStyle('s_meth', 'Method', { svg });\n\
             const pri = mkStyle('s_pri', 'Primary', { svg });\n\
             const rel = mkStyle('s_rel', 'Religion', { svg });\n\
             const rev = mkStyle('s_rev', 'Revisit', { fill: '#f7d6dc', edge: '#8b1e2f' });\n\
             for (const s of [homeTree, bio, law, econ, meth, pri, rel, rev]) state.styles.set(s.style_id, s);\n\
             const card = { address: 'Book/1', home_tree_key: 'Book', home_tree_id: 'tree-1', tree_style_id: 't_egypt', style_ids: ['s_rev', 's_law', 's_econ', 's_bio', 't_egypt'] };\n\
             const app = cardAppearance(card);\n\
             const mkEl = (cls, innerCls, rowCls) => { const el = h('div', { class: cls }); el.append(h('div', { class: innerCls }, rowCls ? h('span', { class: rowCls }) : null)); return el; };\n\
             const slip = mkEl('node slip', 'top', 'addrs'); applyCardAppearance(slip, app);\n\
             const near = mkEl('node near', 'top', 'addrs'); applyCardAppearance(near, app);\n\
             const head = mkEl('card-head', 'card-meta', 'stamps'); applyCardAppearance(head, app);\n\
             const sixCard = { ...card, style_ids: ['s_rev', 's_law', 's_econ', 's_bio', 's_meth', 's_pri', 's_rel', 't_egypt'] };\n\
             const sixApp = cardAppearance(sixCard);\n\
             const slip6 = mkEl('node slip', 'top', 'addrs'); applyCardAppearance(slip6, sixApp);\n\
             const near6 = mkEl('node near', 'top', 'addrs'); applyCardAppearance(near6, sixApp);\n\
             const tcard = mkEl('tcard', 'top', 'addrs'); applyCardAppearance(tcard, sixApp);\n\
             const focus = mkEl('node focus', 'top', 'addrs'); applyCardAppearance(focus, sixApp);\n\
             const mbn = mkEl('mbn-node', 'mbn-head'); applyCardAppearance(mbn, sixApp);\n\
             const mbnShrunk = mkEl('mbn-node shrunk', 'mbn-head'); applyCardAppearance(mbnShrunk, sixApp);\n\
             const sixHead = mkEl('card-head', 'card-meta', 'stamps'); applyCardAppearance(sixHead, sixApp);\n\
             const labels = (el) => el.querySelector('.zt-seals').children.map((c) => [c.className, c.getAttribute('aria-label'), c.getAttribute('style')]);\n\
             const sigBefore = appearanceSignature(app);\n\
             state.styles.set('s_bio', { ...bio, name: 'Person Bio' });\n\
             const sigAfter = appearanceSignature(cardAppearance(card));\n\
             applyCardAppearance(head, cardAppearance(card));\n\
             console.log(JSON.stringify({\n\
               hasHomeSealProp: 'homeSeal' in app,\n\
               slip: labels(slip),\n\
               near: labels(near),\n\
               slip6: labels(slip6),\n\
               near6: labels(near6),\n\
               head: labels(head),\n\
               tcard: labels(tcard),\n\
               mbn: labels(mbn),\n\
               mbnShrunk: labels(mbnShrunk),\n\
               focusCount: labels(focus).length,\n\
               sixHeadCount: labels(sixHead).length,\n\
               slipMore: slip.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               nearMore: near.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               slip6More: slip6.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               near6More: near6.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               headMore: head.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               tcardMore: tcard.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               tcardTitle: tcard.querySelector('.zt-seal-more')?.getAttribute('title') ?? null,\n\
               mbnMore: mbn.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               mbnShrunkMore: mbnShrunk.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               focusMore: focus.querySelector('.zt-seal-more')?.textContent ?? null,\n\
               fill: head.style._p['--zt-fill'],\n\
               edge: head.style._p['--zt-edge'],\n\
               sigChanged: sigBefore !== sigAfter,\n\
             }));\n",
        );
        let Ok(out) = std::process::Command::new("node").arg("-e").arg(&script).output() else {
            return;
        };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let value: Value = serde_json::from_slice(&out.stdout).expect("DOM test JSON");
        assert_eq!(value["hasHomeSealProp"], false);
        // Home seal comes first; duplicate Home Card seal (t_egypt) is suppressed; Card seals follow sorted by style_id.
        // Pure-icon seals omit inline --seal-ink so .zt-card-seal CSS var(--ink) applies; tinted seals emit inline --seal-ink.
        assert_eq!(
            value["slip"],
            json!([
                ["zt-seal zt-home-seal", "EgyptTree", "--seal-ink:#d4af37;--seal-body:#1e3a8a"],
                ["zt-seal zt-card-seal", "Biography", null],
                ["zt-seal-more", "All seals: EgyptTree, Biography, Economy, Law", null],
            ])
        );
        assert_eq!(value["slipMore"], "+2");
        assert_eq!(value["nearMore"], "+1");
        let all_seals = "All seals: EgyptTree, Biography, Economy, Law, Method, Primary, Religion";
        assert_eq!(
            value["slip6"],
            json!([
                ["zt-seal zt-home-seal", "EgyptTree", "--seal-ink:#d4af37;--seal-body:#1e3a8a"],
                ["zt-seal zt-card-seal", "Biography", null],
                ["zt-seal-more", all_seals, null],
            ])
        );
        assert_eq!(
            value["near6"],
            json!([
                ["zt-seal zt-home-seal", "EgyptTree", "--seal-ink:#d4af37;--seal-body:#1e3a8a"],
                ["zt-seal zt-card-seal", "Biography", null],
                ["zt-seal zt-card-seal", "Economy", null],
                ["zt-seal-more", all_seals, null],
            ])
        );
        assert_eq!(value["slip6More"], "+5");
        assert_eq!(value["near6More"], "+4");
        assert_eq!(value["headMore"], Value::Null);
        assert_eq!(
            value["head"],
            json!([
                ["zt-seal zt-home-seal", "EgyptTree", "--seal-ink:#d4af37;--seal-body:#1e3a8a"],
                ["zt-seal zt-card-seal", "Person Bio", null],
                ["zt-seal zt-card-seal", "Economy", null],
                ["zt-seal zt-card-seal", "Law", "--seal-ink:#0369a1;--seal-body:#e0f2fe"],
            ])
        );
        assert_eq!(value["tcardMore"], "+4");
        assert_eq!(value["tcardTitle"], "EgyptTree, Biography, Economy, Law, Method, Primary, Religion");
        assert_eq!(
            value["tcard"],
            json!([
                ["zt-seal zt-home-seal", "EgyptTree", "--seal-ink:#d4af37;--seal-body:#1e3a8a"],
                ["zt-seal zt-card-seal", "Biography", null],
                ["zt-seal zt-card-seal", "Economy", null],
                ["zt-seal-more", all_seals, null],
            ])
        );
        assert_eq!(value["mbnMore"], "+4");
        assert_eq!(value["mbnShrunkMore"], "+5");
        assert_eq!(value["focusMore"], Value::Null);
        assert_eq!(value["focusCount"], 7);
        assert_eq!(value["sixHeadCount"], 7);
        assert!(APP_CSS.contains(":is(.card-head, .pullout-head, .sd-head) .zt-seals { flex-wrap: wrap;"));
        assert_eq!(value["fill"], "#f7d6dc");
        assert_eq!(value["edge"], "#8b1e2f");
        assert_eq!(value["sigChanged"], true);
    }

    #[test]
    fn live_refresh_pullout_identity_and_finder_preview_update_in_dom() {
        use std::io::Write;

        let mut script = String::from(
            r##"const PORTABLE = false;
             const state = {
               revision: 1, stylesRevision: 1, fingerprint: 'fp1', features: {}, overviewRoots: new Map(),
               styles: new Map(), deletedStyles: new Set(), treeMeta: new Map(), byAddress: new Map(),
             };
             const nodes = new Map();
             const lookupNode = (at) => nodes.get(at) ?? null;
             const staleAppearance = (rev) => rev != null && (rev < state.stylesRevision || rev < state.revision);
             const sameRevision = (row, rev) => row?.archive_revision == null || rev == null || row.archive_revision >= rev;
             const styleId = (s) => s?.style_id ?? s?.id ?? null;
             const hexColor = (v) => typeof v === 'string' && /^#[\da-f]{6}$/i.test(v) ? v.toLowerCase() : null;
             const treeKey = (v) => typeof v === 'string' ? v : v?.tree ?? '';
             const CONN = { treeOf: (a) => (a || '').split('/')[0] };
             const treeHueOf = () => 164;
             const automaticTreeInk = 'oklch(var(--tree-l) var(--tree-c) var(--tree-h))';
             const styleTooltips = new WeakMap();
             const styleSignature = (s) => s ? [styleId(s), s.name, s.fill, s.edge, s.svg] : null;
             const rememberCardAppearance = () => {};
             const missingCardRead = (e) => e.status === 404;
             const enc = encodeURIComponent;
             const fail = (e) => { throw e; };
             const ZtFeatures = { allows: () => true };
             const ZtStyles = { buildSafeSvg: (svg) => svg ? new NodeShim('svg') : null };
             const ZT = {};
             const CSS = { escape: (s) => s };
             const wsLabel = (w) => w;
             const bareTitle = (t) => t;
             const titleNodes = (t) => t;
             const typeStamp = () => h('span', { class: 'type' });
             const hubClass = () => '';
             const wireMarkdown = () => {};
             const wireLabels = () => {};
             const facetLabel = (facet) => facet;
             const study = { canEnter: () => false };
             const desk = { cards: new Map(), labels: new Map() };
             const labelsOf = () => [];
             const window = { innerWidth: 1024 };
             const requestAnimationFrame = (fn) => fn();
             const placeRepaints = new Map();
             const placeStamps = (address, repaint) => {
               placeRepaints.set(address, repaint);
               return h('span', { class: 'stamps' });
             };
             const openRail = () => {};
             const reduceMotion = () => true;
             const spreads = new Set();
             const nav = { recent: () => [{ address: 'Book/1', kind: 'regular', workspace: 'agent', title: 'One', snippet: 'hit' }], meta: () => null };
             const debounce = (fn) => (...args) => fn(...args);
             class NodeShim {
               constructor(tag) {
                 this.tag = tag; this.className = ''; this.attributes = {}; this.children = [];
                 this.dataset = {}; this.title = ''; this.parentElement = null; this.isConnected = true;
                 this.hidden = false; this.value = ''; this.innerHTML = ''; this.textContent = '';
                 this.style = { _p: {}, setProperty(k,v){this._p[k]=v;}, removeProperty(k){delete this._p[k];} };
               }
               get childNodes() { return this.children; }
               get firstChild() { return this.children[0] ?? null; }
               get classList() {
                 const self = this;
                 return {
                   add(...cs) { const parts = new Set(self.className.split(/\s+/).filter(Boolean)); for (const c of cs) parts.add(c); self.className = [...parts].join(' '); },
                   remove(...cs) { const rm = new Set(cs); self.className = self.className.split(/\s+/).filter((c) => c && !rm.has(c)).join(' '); },
                   toggle(c, force) { const has = this.contains(c); const on = force === undefined ? !has : Boolean(force); if (on) this.add(c); else this.remove(c); return on; },
                   contains(c) { return self.className.split(/\s+/).includes(c); },
                 };
               }
               setAttribute(k, v) { if (k === 'class') this.className = String(v); else this.attributes[k] = String(v); }
               getAttribute(k) { return k === 'class' ? this.className : this.attributes[k] ?? null; }
               removeAttribute(k) { delete this.attributes[k]; }
               addEventListener() {}
               focus() {}
               select() {}
               blur() {}
               scrollIntoView() {}
               append(...xs) { for (const x of xs.flat()) if (x != null) { if (typeof x === 'string') this.children.push({ text: x }); else { x.parentElement = this; this.children.push(x); } } }
               prepend(...xs) { const add = xs.flat().filter(Boolean).map((x) => typeof x === 'string' ? { text: x } : (x.parentElement = this, x)); this.children = [...add, ...this.children]; }
               replaceChildren(...xs) { this.children = []; this.append(...xs); }
               before(...xs) { if (!this.parentElement) return; const i = this.parentElement.children.indexOf(this); const add = xs.flat().filter(Boolean).map((x) => (x.parentElement = this.parentElement, x)); this.parentElement.children.splice(i, 0, ...add); }
               remove() { if (!this.parentElement) return; const i = this.parentElement.children.indexOf(this); if (i >= 0) this.parentElement.children.splice(i, 1); this.parentElement = null; }
               replaceWith(...xs) { if (!this.parentElement) return; const i = this.parentElement.children.indexOf(this); const add = xs.flat().filter(Boolean).map((x) => (x.parentElement = this.parentElement, x)); this.parentElement.children.splice(i, 1, ...add); this.parentElement = null; }
               matches(sel) {
                 return sel.split(',').some((p) => {
                   const selector = p.trim();
                   if (selector.startsWith('#')) return this.getAttribute('id') === selector.slice(1);
                   return selector.split('.').filter(Boolean).every((c) => this.classList.contains(c));
                 });
               }
               _match(sel, direct) {
                 if (sel.includes(':scope > ')) {
                   const parts = sel.split(':scope > ').pop().split(',').map((s) => s.trim());
                   return this.children.filter((c) => c instanceof NodeShim && parts.some((p) => p.includes(':is(') ? true : c.matches(p)));
                 }
                 const out = []; const walk = (n) => { for (const c of n.children) if (c instanceof NodeShim) { if (c.matches(sel)) out.push(c); if (!direct) walk(c); } }; walk(this); return out;
               }
               querySelector(sel) {
                 if (sel.startsWith(':scope > :is(')) {
                   const top = this.children.find((c) => c instanceof NodeShim && ['top','card-meta','pullout-head','sd-head','addrs','stamps'].some((cls) => c.classList.contains(cls)));
                   if (!top) return null;
                   if (top.classList.contains('addrs') || top.classList.contains('stamps')) return top;
                   return top.children.find((c) => c instanceof NodeShim && (c.classList.contains('addrs') || c.classList.contains('stamps'))) ?? null;
                 }
                 return this._match(sel, sel.startsWith(':scope >'))[0] ?? null;
               }
               querySelectorAll(sel) { return this._match(sel, false); }
             }
             const bodyEl = new NodeShim('body');
             const document = { body: bodyEl, activeElement: null, querySelectorAll: (sel) => bodyEl.querySelectorAll(sel), createElement: (t) => new NodeShim(t), createElementNS: (_, t) => new NodeShim(t), createTextNode: (t) => ({ text: t }) };
             const h = (tag, props = {}, ...kids) => {
               const el = new NodeShim(tag);
               for (const [k, v] of Object.entries(props || {})) {
                 if (v == null) continue;
                 if (k === 'class') el.className = v;
                 else if (k === 'text') el.textContent = v;
                 else if (k === 'dataset') Object.assign(el.dataset, v);
                 else if (k === 'style') el.setAttribute('style', v);
                 else el.setAttribute(k, v);
               }
               el.append(...kids); return el;
             };
             const buildSafeSvg = (svg) => svg ? new NodeShim('svg') : null;
             const $ = (sel, root = document.body) => root.querySelector(sel);
             const pullout = { node: null, address: null, card: null, homeStation: null };
             let nextCard = null;
             const api = () => nextCard();
             const cardAt = () => nextCard();
             const flush = () => new Promise((resolve) => setImmediate(resolve));
             const sealNames = (el) => (el.querySelector('.zt-seals')?.children ?? []).map((c) => c.getAttribute('aria-label'));
             const missingError = () => Object.assign(new Error('card does not exist'), { status: 404 });
             "##,
        );
        for head in [
            "  function resolveStyle(",
            "  function cardStyleIds(",
            "  function resolveCardStyles(",
            "  function resolveTreeStyle(",
            "  const luminance = (hex) => {",
            "  function explicitTreeInk(",
            "  function cardAppearance(",
            "  function appearanceSignature(",
            "  function styleSeal(",
            "  function sealGroup(",
            "  function applyCardAppearance(",
            "  function mergeCardSummary(",
            "  function refreshPullout(",
            "  async function pullOut(",
            "  function dropBack(",
        ] {
            if head == "  const luminance = (hex) => {" {
                let start = APP_JS.find(head).expect(head);
                let end = APP_JS[start..].find("  /**\n   * A Tree style's ink").unwrap();
                script.push_str(&APP_JS[start..start + end]);
                script.push('\n');
            } else {
                script.push_str(js_function(head));
                script.push('\n');
            }
        }
        let ro_start = APP_JS.find("  const readOnlyMarkdown =").unwrap();
        let ro_end = ro_start + APP_JS[ro_start..].find("  });\n").unwrap() + "  });\n".len();
        script.push_str(&APP_JS[ro_start..ro_end]);
        let same_id_start = APP_JS.find("  const sameCardIdentity =").unwrap();
        let same_id_end = same_id_start + APP_JS[same_id_start..].find('\n').unwrap() + 1;
        script.push_str(&APP_JS[same_id_start..same_id_end]);
        let desk_card = &APP_JS[APP_JS.find("    function deskCard(").expect("deskCard")..];
        let desk_card_end = desk_card.find("\n    }\n").expect("end of deskCard") + "\n    }\n".len();
        script.push_str(&desk_card[..desk_card_end]);
        let finder_start = APP_JS.find("  const finder = (() => {").unwrap();
        let finder_tail = "\n  })();\n";
        let finder_end = finder_start
            + APP_JS[finder_start..].find(finder_tail).expect("end of finder")
            + finder_tail.len();
        script.push_str(&APP_JS[finder_start..finder_end]);
        script.push_str(
            r##"(async () => {
              const svg = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="6"/></svg>';
              const bio = { style_id: 's_bio', name: 'Biography', svg };
              const law = { style_id: 's_law', name: 'Law', fill: '#e0f2fe', edge: '#0369a1', svg };
              const rev = { style_id: 's_rev', name: 'Revisit', fill: '#f7d6dc', edge: '#8b1e2f' };
              for (const s of [bio, law, rev]) state.styles.set(s.style_id, s);

              // Pull-out identity check: a replacement Card occupying Book/1 never paints Revisit onto cid-orig.
              const pullCardEl = h('div', { class: 'pullout-card' }, h('header', { class: 'pullout-head' }, h('span', { class: 'stamps' })));
              const pullNode = h('aside', { class: 'pullout' }, pullCardEl);
              const pullOrig = { address: 'Book/1', card_id: 'cid-orig', home_tree_key: 'Book', style_ids: ['s_bio'], archive_revision: 1 };
              applyCardAppearance(pullCardEl, cardAppearance(pullOrig));
              Object.assign(pullout, { node: pullNode, address: 'Book/1', card: pullOrig });
              state.revision = 2; state.stylesRevision = 2;
              nodes.set('Book/1', { address: 'Book/1', card_id: 'cid-other', style_ids: ['s_rev'], archive_revision: 2 });
              nextCard = async () => ({ address: 'Book/1', card_id: 'cid-other', style_ids: ['s_rev'], archive_revision: 2 });
              refreshPullout();
              await flush();
              const pullAfterMismatch = [pullCardEl.style._p['--zt-fill'] ?? null, sealNames(pullCardEl)];

              // Legitimate matching card_id updates Pull-out seals live when styles change.
              nodes.set('Book/1', { address: 'Book/1', card_id: 'cid-orig', style_ids: ['s_bio', 's_law'], archive_revision: 2 });
              nextCard = async () => ({ address: 'Book/1', card_id: 'cid-orig', style_ids: ['s_bio', 's_law'], archive_revision: 2 });
              refreshPullout();
              await flush();
              const pullAfterMatch = sealNames(pullCardEl);

              // Finder live repaint and missing-Card cleanup.
              const card = { address: 'Book/1', card_id: 'cid-orig', kind: 'regular', workspace: 'agent', tree: 'Book', title: 'One', body: 'B', html: '<p>B</p>' };
              bodyEl.append(h('div', { id: 'finder' }));
              nextCard = async () => ({ ...card, style_ids: ['s_bio'], archive_revision: 2 });
              finder.open();
              await flush();
              const previewEl = bodyEl.querySelector('.finder-preview');
              const previewAppearance = () => [previewEl.dataset.address, sealNames(previewEl)];
              const finderInitial = previewAppearance();

              state.revision = 3; state.stylesRevision = 3;
              const styledCard = { ...card, style_ids: ['s_bio', 's_law'], archive_revision: 3 };
              nextCard = async () => styledCard;
              nodes.set('Book/1', styledCard);
              finder.refreshPreview();
              await flush();
              const finderRefreshed = previewAppearance();

              state.styles.set('s_bio', { ...bio, name: 'Scholar Bio' });
              state.revision = 4; state.stylesRevision = 4;
              const renamedCard = { ...styledCard, archive_revision: 4 };
              nextCard = async () => renamedCard;
              nodes.set('Book/1', renamedCard);
              finder.refreshPreview();
              refreshPullout();
              await flush();
              const finderRenamed = previewAppearance();
              const pullRenamed = sealNames(pullCardEl);

              let rejectOldRead;
              nextCard = () => new Promise((_, reject) => { rejectOldRead = reject; });
              finder.refreshPreview();
              state.revision = 5; state.stylesRevision = 5;
              rejectOldRead(missingError());
              await flush();
              const finderAfterStaleMissing = previewAppearance();

              nextCard = () => Promise.reject(missingError());
              finder.refreshPreview();
              await flush();
              const finderAfterMissing = [previewEl.dataset.address ?? null, previewEl.children.length];

              // The delayed Places response can describe a replacement Card at the same address.
              const current = { ...renamedCard, archive_revision: 5 };
              const otherHome = { home: true, home_tree_key: 'Book', card_id: 'cid-other', style_ids: ['s_rev'], archive_revision: 5 };
              const matchingHome = { ...otherHome, card_id: current.card_id, style_ids: ['s_law'] };
              nextCard = async () => current;
              await pullOut('Book/1');
              const pullFace = $('.pullout-card', pullout.node);
              const repaintPull = placeRepaints.get('Book/1');
              repaintPull({ list: [otherHome] });
              const pullAfterWrongHome = [pullout.homeStation?.card_id ?? null, pullFace.style._p['--zt-fill'] ?? null, sealNames(pullFace)];
              repaintPull({ list: [matchingHome] });
              const pullAfterMatchingHome = [pullout.homeStation?.card_id ?? null, sealNames(pullFace)];

              desk.cards.set('Book/1', current);
              const deskFace = $('.sd-face.front', deskCard('Book/1', 'companion', {}));
              const repaintDesk = placeRepaints.get('Book/1');
              repaintDesk({ list: [otherHome] });
              const deskAfterWrongHome = [deskFace.style._p['--zt-fill'] ?? null, sealNames(deskFace)];
              repaintDesk({ list: [matchingHome] });
              const deskAfterMatchingHome = sealNames(deskFace);

              console.log(JSON.stringify({ pullAfterMismatch, pullAfterMatch, finderInitial, finderRefreshed,
                finderRenamed, pullRenamed, finderAfterStaleMissing, finderAfterMissing,
                pullAfterWrongHome, pullAfterMatchingHome, deskAfterWrongHome, deskAfterMatchingHome }));
            })();"##,
        );
        let Ok(mut node) = Command::new("node")
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        else {
            return;
        };
        node.stdin.take().expect("Node stdin").write_all(script.as_bytes()).expect("write DOM script");
        let out = node.wait_with_output().expect("read Node output");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let value: Value = serde_json::from_slice(&out.stdout).expect("DOM refresh JSON");
        assert_eq!(value["pullAfterMismatch"], json!([null, ["Biography"]]));
        assert_eq!(value["pullAfterMatch"], json!(["Biography", "Law"]));
        assert_eq!(value["finderInitial"], json!(["Book/1", ["Biography"]]));
        assert_eq!(value["finderRefreshed"], json!(["Book/1", ["Biography", "Law"]]));
        assert_eq!(value["finderRenamed"], json!(["Book/1", ["Scholar Bio", "Law"]]));
        assert_eq!(value["pullRenamed"], json!(["Scholar Bio", "Law"]));
        assert_eq!(value["finderAfterStaleMissing"], json!(["Book/1", ["Scholar Bio", "Law"]]));
        assert_eq!(value["finderAfterMissing"], json!([null, 0]));
        assert_eq!(value["pullAfterWrongHome"], json!([null, null, ["Scholar Bio", "Law"]]));
        assert_eq!(value["pullAfterMatchingHome"], json!(["cid-orig", ["Law"]]));
        assert_eq!(value["deskAfterWrongHome"], json!([null, ["Scholar Bio", "Law"]]));
        assert_eq!(value["deskAfterMatchingHome"], json!(["Law"]));
    }

    /// The CSS rule that starts with `selector`, up to its closing brace.
    fn css_rule<'a>(selector: &str) -> &'a str {
        let start = APP_CSS
            .find(&format!("\n{selector} {{"))
            .unwrap_or_else(|| panic!("no rule {selector}"));
        let rule = &APP_CSS[start + 1..];
        &rule[..=rule.find('}').expect("end of rule")]
    }

    /// A Connection tree's own Cards are drawn as the Cards of any tree: plain stock with no coloured
    /// edge, the root alone on the Literature root's stock; only a mounted Card wears its home tint.
    #[test]
    fn connection_tree_own_cards_are_plain_like_any_tree() {
        let native = css_rule(".node.station.native");
        assert!(native.contains("background-color: var(--stock);"), "{native}");
        assert!(native.contains("border-top: 1px solid var(--stock-edge);"), "{native}");
        let root = css_rule(".node.station.root");
        assert!(root.contains("var(--lit-soft) 80%, var(--stock)"), "{root}");
        assert!(root.contains("border-top: 1px solid var(--stock-edge);"), "no coloured edge on the root: {root}");
        assert!(APP_CSS.contains(".node.focus.station.native { border-color: var(--pointer); }"));
        // The mounted Cards keep the tint of their home tree.
        assert!(css_rule(".node.station").contains("border-top: 3px solid var(--tree-ink);"));
    }

    /// The `app.js` function that starts with `head`, up to the next function at the same depth.
    fn js_function<'a>(head: &str) -> &'a str {
        let start = APP_JS.find(head).unwrap_or_else(|| panic!("no function {head}"));
        let body = &APP_JS[start..];
        &body[..body.find("\n  }\n").expect("end of function") + 4]
    }

    #[test]
    fn the_writing_desk_refuses_image_upload_and_insertion_during_save() {
        let desk = js_function("function openEditor(");
        let section = |start: &str, end: &str| {
            let tail = &desk[desk.find(start).expect(start)..];
            &tail[..tail.find(end).expect(end)]
        };
        let sync = section("const syncSaveDisabled =", "const paintHubCheck =");
        let image_actions = section("const refuseImageDuringSave =", "const menu =");
        let save = section("const doSave =", "const doCancel =");
        let script = format!(
            r#"
            import assert from 'node:assert/strict';
            const text = {{ value: '# Draft', isConnected: true }};
            const saveBtn = {{}}, menuButton = {{}};
            const hub = null, bib = null, chosenType = 'idea', readonlyBody = false;
            const statuses = [];
            let saving = false, pendingUploads = 0, uploads = 0, resolveSave;
            const setFigureStatus = (message, error) => statuses.push([message, error]);
            const uploadLocalImage = async () => {{
                uploads += 1;
                return {{ markdown: 'late image' }};
            }};
            const paintDeskCheck = () => {{}};
            const save = draft => new Promise(resolve => {{
                assert.equal(draft, '# Draft');
                resolveSave = resolve;
            }});
            const finish = () => {{ text.isConnected = false; }};
            {sync}
            {image_actions}
            {save}
            const inFlight = doSave();
            assert.equal(saving, true);
            assert.equal(menuButton.disabled, true);
            await uploadImages([{{ name: 'late.bmp' }}], {{}});
            assert.deepEqual(statuses, [['Save is in progress; wait for it to finish before adding images', true]]);
            assert.equal(uploads, 0);
            assert.equal(pendingUploads, 0);
            assert.equal(insertMarkdownSafely('late image', {{}}), null);
            assert.equal(text.value, '# Draft');
            resolveSave('0/1');
            await inFlight;
            assert.equal(menuButton.disabled, false);
            "#,
        );
        let output = match std::process::Command::new("node")
            .args(["--input-type=module", "-e", script.as_str()])
            .output()
        {
            Ok(output) => output,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("node is not installed; the writing desk Save regression was not run");
                return;
            }
            Err(error) => panic!("could not start node: {error}"),
        };
        assert!(
            output.status.success(),
            "node failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// Every address stamp copies its Card's address through one component: the reader's whole
    /// stamp copies, a stamp that opens its Card copies from its stub; the copy has a fallback
    /// past a refused Clipboard API and never fails in silence; `c` and Ctrl+C with nothing
    /// selected copy the open Card's address from any view; and the stamp wraps inside the card
    /// instead of running past its edge.
    #[test]
    fn every_address_stamp_copies_the_address_and_shows_the_copy_on_the_stamp() {
        let stamp = js_function("function addressStamp(");
        assert_eq!(APP_JS.matches("class: 'stamp'").count(), 1, "no stamp is built outside addressStamp");
        assert!(stamp.contains("class: 'stamp'"), "{stamp}");
        // One stamp for every coordinate (zt 0.68.0): it copies what it prints and never navigates.
        // Owner, 2026-12-09: the search preview, the pull-out and the study desk stamp every
        // coordinate of the Card too (`placeStamps`), home first, as the reader's head does.
        assert_eq!(APP_JS.matches("placeStamps(card.address,").count(), 1, "the search preview");
        assert_eq!(APP_JS.matches("placeStamps(address,").count(), 3, "placeStamps definition, the pulled-out card and the study desk");
        assert_eq!(APP_JS.matches("addressStamp(c.coord)").count(), 1, "coordinateStamp wraps the single addressStamp call");
        assert_eq!(APP_JS.matches("coordinateStamp(c)").count(), 4, "coordinateStamp definition plus reader head and placeStamps");
        assert_eq!(APP_JS.matches("class: 'open-btn'").count(), 2, "opening is a button of its own beside those stamps");
        assert!(!stamp.contains("onclick: open"), "a stamp never navigates: {stamp}");

        assert!(stamp.contains("dataset: { address }") && stamp.contains("class: 'addr-stub'") && stamp.contains("class: 'addr-whole'"), "{stamp}");
        assert!(stamp.contains("role: 'status'"), "the copy is announced: {stamp}");

        let copy = js_function("async function copyText(");
        assert!(copy.contains("navigator.clipboard.writeText(text)") && copy.contains("document.execCommand('copy')"), "{copy}");
        let address = js_function("async function copyAddress(");
        assert!(address.contains("'warn'") && address.contains("addRange(range)"), "a refused copy leaves the address selected: {address}");
        let shown = js_function("function stampCopied(");
        assert!(shown.contains("classList.add('copied')") && shown.contains("addr-impression") && shown.contains("toast("), "{shown}");

        let keys = js_function("function installKeys()");
        assert!(keys.contains("case 'c': return subject.kind === 'coordinate' ? run(() => copyAddress(occurrence.coord)) : card ? run(() => copyAddress(card.address)) : undefined;"), "{keys}");
        assert!(keys.contains("event.key.toLowerCase() === 'c'") && keys.contains("selection.isCollapsed") && keys.contains("isTyping(event.target)"), "{keys}");
        assert!(keys.contains("copyAddress(reading)"), "Ctrl+C with nothing selected copies the coordinate being read: {keys}");

        assert!(css_rule(".card-meta").contains("flex-wrap: wrap"), "the stamp wraps inside the card");
        let rule = css_rule(".stamp");
        assert!(rule.contains("max-width: 100%") && rule.contains("var(--accent)") && rule.contains("rotate(-2deg)"), "{rule}");
        assert!(css_rule(".stamp .addr-text").contains("overflow-wrap: anywhere"));
        assert!(css_rule(".stamp .addr-stub").contains("dashed") && css_rule(".stamp .addr-stub").contains("cursor: copy"));
        let copied = css_rule(".stamp.copied");
        assert!(copied.contains("background: var(--accent)") && copied.contains("color: var(--paper)"), "{copied}");
        assert!(APP_CSS.contains("  .addr-impression { display: none; }"), "reduced motion keeps the ink and drops the lift");
    }

    /// S13 (#156, US047/US048, S13-AC01..AC03): a quiet Term link is the authored word in the
    /// prose's own font, size and ink with a restrained dotted line; its meaning and address show
    /// on a slip on hover and on keyboard focus by CSS alone; Enter and Space follow it through
    /// the ordinary Card route; a cross-Workspace Term link keeps its meaning and adds the
    /// Workspace instead of losing its title; and a broken one is pencilled in the broken ink with
    /// its reason as visible text.
    #[test]
    fn the_front_end_writes_term_links_quietly_with_a_slip_on_hover_and_focus() {
        let term = css_rule(".zt-link.zt-term");
        for part in [
            "font: inherit",
            "color: inherit",
            "background: none",
            "box-shadow: none",
            "padding: 0",
            "text-decoration-style: dotted",
        ] {
            assert!(term.contains(part), "a Term link is prose, not a chip ({part}): {term}");
        }
        assert!(!term.contains('#'), "theme ink only: {term}");
        let shown = css_rule(".zt-term:hover .zt-term-tip, .zt-term:focus-visible .zt-term-tip");
        assert!(shown.contains("opacity: 1") && shown.contains("visibility: visible"), "{shown}");
        let tip = css_rule(".zt-term-tip");
        assert!(
            tip.contains("position: absolute") && tip.contains("visibility: hidden") && tip.contains("pointer-events: none"),
            "the slip lies hidden under the word until it is asked for: {tip}"
        );
        assert!(tip.contains("ease-in-out") && !tip.contains('#'), "{tip}");
        for ws in ["agent", "human"] {
            let cross = css_rule(&format!(".zt-link.zt-term.cross.{ws}"));
            assert!(
                cross.contains("background: none") && cross.contains(&format!("var(--{ws})")),
                "a cross-Workspace Term link keeps the Workspace colour in its line: {cross}"
            );
        }
        let broken = css_rule(".zt-link.zt-term.broken");
        assert!(broken.contains("var(--broken)") && broken.contains("dashed"), "{broken}");
        let note = css_rule(".zt-term-note");
        assert!(note.contains("display: inline-block") && note.contains("var(--broken)"), "{note}");

        // The page wires Term links in wireMarkdown, and a cross-Workspace Term link no longer
        // loses its meaning to the Workspace title.
        let wire = js_function("function wireMarkdown(");
        assert!(
            wire.contains("if (anchor.classList.contains('zt-term')) wireTermLink(anchor, cross, target, meaning);")
                && wire.contains("else if (cross) anchor.title = anchor.title ? `${wsLabel(cross)} workspace · ${anchor.title}` : `${wsLabel(cross)} workspace`;"),
            "{wire}"
        );
        assert!(
            wire.contains("anchor.addEventListener('click', follow);")
                && wire.contains("else location.hash = href;"),
            "a click follows the anchor route: {wire}"
        );
        let link = js_function("function wireTermLink(anchor, cross, target, meaning)");
        assert!(link.contains("class: 'zt-term-tip', id, 'aria-hidden': 'true'"), "{link}");
        assert!(link.contains("anchor.setAttribute('aria-describedby', id);"), "{link}");
        assert!(link.contains("anchor.removeAttribute('title');"), "{link}");
        assert!(
            link.contains("anchor.style.setProperty('--tip-shift'")
                && link.contains("anchor.style.setProperty('--tip-max'")
                && tip.contains("var(--tip-shift, 0px)")
                && tip.contains("var(--tip-max, 24em)"),
            "the slip is narrowed to the card and slid back onto it near the right edge: {link}"
        );
        assert!(
            wire.contains("event.key !== ' '") && wire.contains("follow(event);"),
            "Space uses the same route as a click: {wire}"
        );
        assert!(
            !link.contains("innerHTML") && !link.contains("html:"),
            "the slip's words are text, never HTML: {link}"
        );
        // No new route, popover service or Term page.
        assert!(!APP_JS.contains("/api/term"), "the reader asks no new route");

        let rule = js_function("function termTipParts(meaning, target, workspaceLabel)");
        let script = format!(
            "{rule}\nconsole.log(JSON.stringify([\
             termTipParts('双方都不改变策略', '0/1|a', ''),\
             termTipParts(undefined, '0/1|a', 'Agent')]));"
        );
        if let Ok(out) = std::process::Command::new("node").arg("-e").arg(&script).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout).trim(),
                r#"[{"meaning":"双方都不改变策略","address":"0/1|a","workspace":""},{"meaning":"","address":"0/1|a","workspace":"Agent workspace"}]"#
            );
        }
    }

    /// S13 (#156, US049, S13-AC05/AC06): a Term Card is read in the ordinary reader: one quiet
    /// line under the title names its computed role and the list it is filed in (the list's name
    /// opens the list through the ordinary route), and its generated Term uses fold to their count
    /// under a normal `<details>` disclosure. No second page or board is added.
    #[test]
    fn the_front_end_names_term_facts_quietly_and_folds_term_uses_to_their_count() {
        let reader = js_function("function renderReader()");
        assert!(
            reader.contains("h('h1', { class: 'title' }, titleNodes(card.title || '(untitled)')),\n        state.conn ? stationNote() : null,\n        termFactsLine(card),"),
            "the Term facts line sits under the title in the card head: {reader}"
        );
        let line = js_function("function termFactsLine(card)");
        assert!(line.contains("h('p', { class: 'term-facts' },") && line.contains("onclick: () => go(facts.list.address)"), "{line}");
        assert!(!line.contains("innerHTML") && !line.contains("html:"), "{line}");
        let css = css_rule(".card .term-facts");
        assert!(css.contains("var(--ink-faint)") && css.contains("12px") && !css.contains('#'), "quiet: {css}");
        let marker = css_rule("details.term-uses > summary::before");
        assert!(marker.contains("transition: transform"), "{marker}");
        assert!(APP_CSS.contains("details.term-uses[open] > summary::before { transform: rotate(90deg); }"));

        let rule = js_function("function termFactsText(facts)");
        let script = format!(
            "{rule}\nconst list = {{address: '0/1', title: '术语表：测试'}};\
             console.log(JSON.stringify([\
             termFactsText(null),\
             termFactsText({{role: 'list', list}}),\
             termFactsText({{role: 'card', list}}),\
             termFactsText({{role: 'part', list}}),\
             termFactsText({{role: 'unfiled', list: null}})]));"
        );
        if let Ok(out) = std::process::Command::new("node").arg("-e").arg(&script).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout).trim(),
                concat!(
                    r#"[null,{"role":"Term list","list":null,"note":""},"#,
                    r#"{"role":"Term head","list":{"address":"0/1","title":"术语表：测试"},"note":"filed in"},"#,
                    r#"{"role":"Term part","list":{"address":"0/1","title":"术语表：测试"},"note":"filed in"},"#,
                    r#"{"role":"Unfiled Term","list":null,"note":"in no Term list"}]"#
                )
            );
        }
    }

    /// S14 (#161, US051/US052, S14-AC02/AC03): `[[` completion offers a Term use only for a Term
    /// head, found by its term name and told apart from a same-named head by its book and address;
    /// it inserts exactly `name@address` (or the reader's own word before `@`), never an address it
    /// made up. The ordinary reasoned Link to the same Term Card stays offered, first in its group.
    #[test]
    fn term_completion_offers_heads_by_name_with_their_book_and_keeps_the_ordinary_citation() {
        let Some(out) = draft_js(
            "(() => {
               const nodes = [
                 { address: 'Book1990', tree: 'Book1990', edge: 'root', title: 'A Book' },
                 { address: 'Other2000', tree: 'Other2000', edge: 'root', title: 'Another Book' },
                 { address: 'Book1990/1', tree: 'Book1990', type: 'term', term: null, term_role: 'list', title: '术语表' },
                 { address: 'Book1990/1|b', tree: 'Book1990', type: 'term', term: '一般均衡', term_role: 'card', title: '一般均衡' },
                 { address: 'Book1990/1|a', tree: 'Book1990', type: 'term', term: '均衡', term_role: 'card', title: '定义' },
                 { address: 'Book1990/1|a1', tree: 'Book1990', type: 'term', term: '均衡', term_role: 'part', title: '均衡（续）' },
                 { address: 'Other2000/3|a', tree: 'Other2000', type: 'term', term: '均衡', term_role: 'card', title: '均衡' },
                 { address: 'Other2000/4', tree: 'Other2000', type: 'term', term: '均衡', term_role: 'unfiled', title: '均衡？' },
                 { address: 'Book1990/2', tree: 'Book1990', type: 'idea', title: '均衡价格的形成' },
               ];
               const rows = (typed) => draft.linkCompletions(nodes, typed, 8).map((row) => [row.kind, row.insert, row.book.tree, row.book.title]);
               return {
                 name: rows('均衡'),
                 word: rows('均衡价格@Other'),
                 bare: rows('均衡@'),
                 address: rows('Book1990/2'),
                 none: rows(''),
                 typed: [draft.linkTyped('见 [[均衡'), draft.linkTyped('[[general eq'), draft.linkTyped('[[a]] b'), draft.linkTyped('no link')],
               };
             })()",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(
            out["name"],
            json!([
                ["term", "均衡@Book1990/1|a", "Book1990", "A Book"],
                ["term", "均衡@Other2000/3|a", "Other2000", "Another Book"],
                ["term", "一般均衡@Book1990/1|b", "Book1990", "A Book"],
                ["link", "Book1990/1|a", "Book1990", "A Book"],
                ["link", "Other2000/3|a", "Other2000", "Another Book"],
                ["link", "Book1990/1|b", "Book1990", "A Book"],
                ["link", "Book1990/1|a1", "Book1990", "A Book"],
                ["link", "Other2000/4", "Other2000", "Another Book"],
                ["link", "Book1990/2", "Book1990", "A Book"],
            ]),
            "heads only, exact name first, each with its book; every offered head is also citable, first"
        );
        assert_eq!(
            out["word"],
            json!([["term", "均衡价格@Other2000/3|a", "Other2000", "Another Book"]]),
            "the reader's own word stays the label; after `@` the book narrows; no citation rows"
        );
        assert_eq!(
            out["bare"],
            json!([
                ["term", "均衡@Book1990/1|a", "Book1990", "A Book"],
                ["term", "均衡@Other2000/3|a", "Other2000", "Another Book"],
                ["term", "均衡@Book1990/1|b", "Book1990", "A Book"],
            ])
        );
        assert_eq!(out["address"], json!([["link", "Book1990/2", "Book1990", "A Book"]]), "an address is an ordinary Link only");
        let none = out["none"].as_array().unwrap();
        assert!(!none.is_empty() && none.iter().all(|row| row[0] == "link"), "no Term use before a word: {none:?}");
        assert_eq!(out["typed"], json!(["均衡", "general eq", null, null]));
    }

    /// S29 (#171, the GUI check's defect B): `[[` completion ranks both groups on one scale, so the
    /// first row, the one Enter takes, is the closest match: an exact address or Citation key, an
    /// exact term name, an address prefix, a term-name prefix, then a title match. A human Card
    /// whose title only mentions `TermBook2026` no longer comes before the book's own Card, and the
    /// inserted forms stay `label@address` for a Term use and `address` for an ordinary Card.
    #[test]
    fn link_completion_ranks_an_exact_or_prefixed_address_before_a_title_match() {
        let Some(out) = draft_js(
            "(() => {
               const nodes = [
                 { address: '1', tree: '1', edge: 'root', title: '读记' },
                 { address: '1/1', tree: '1', type: 'idea', title: '读 TermBook2026 的第一章' },
                 { address: 'TermBook2026', tree: 'TermBook2026', edge: 'root', title: 'Term Book 2026' },
                 { address: 'TermBook2026/1', tree: 'TermBook2026', type: 'idea', title: '第一章：均衡' },
                 { address: 'TermBook2026/1|a', tree: 'TermBook2026', type: 'term', term: null, term_role: 'list', title: '术语表' },
                 { address: 'TermBook2026/1|a|a', tree: 'TermBook2026', type: 'term', term: '均衡', term_role: 'card', title: '均衡' },
                 { address: 'TermBook2026/1|a|b', tree: 'TermBook2026', type: 'term', term: '1/1', term_role: 'card', title: '一个怪名字' },
                 { address: '0/2', tree: '0', type: 'idea', title: '均衡是重复博弈的稳定结果' },
               ];
               const rows = (typed) => draft.linkCompletions(nodes, typed, 8).map((row) => [row.kind, row.insert]);
               return {
                 prefix: rows('TermB'),
                 key: rows('termbook2026').slice(0, 1),
                 address: rows('1/1'),
                 term: rows('均').slice(0, 3),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(
            out["prefix"],
            json!([
                ["link", "TermBook2026"],
                ["link", "TermBook2026/1"],
                ["link", "TermBook2026/1|a"],
                ["link", "TermBook2026/1|a|a"],
                ["link", "TermBook2026/1|a|b"],
                ["link", "1/1"],
            ]),
            "the Citation key prefix first, in address order; the title match last"
        );
        assert_eq!(out["key"], json!([["link", "TermBook2026"]]), "an exact Citation key, any case, comes first");
        assert_eq!(
            out["address"],
            json!([["link", "1/1"], ["link", "TermBook2026/1|a|b"], ["term", "1/1@TermBook2026/1|a|b"]]),
            "an exact address beats a Term head of the same name, and its group is listed first"
        );
        assert_eq!(
            out["term"],
            json!([["term", "均衡@TermBook2026/1|a|a"], ["link", "TermBook2026/1|a|a"], ["link", "TermBook2026/1"]]),
            "a term-name prefix keeps the Term use first, its head cited next"
        );
    }

    /// S29 (#171, the GUI check's defect C): the `[[` menu stands beside the caret's line and never
    /// over it: below when it fits, above when the room below is short, shrunk to the larger side
    /// otherwise, inside the window; and the chosen row is scrolled into view.
    #[test]
    fn the_completion_menu_never_covers_the_caret_line_and_keeps_its_row_in_view() {
        let Some(out) = draft_js(
            "(() => {
               const view = { viewWidth: 1000, viewHeight: 800, menuWidth: 380 };
               const place = (line, menuHeight, left = 100) => draft.menuPlace({ ...view, lineTop: line, lineBottom: line + 20, left, menuHeight });
               return {
                 below: place(100, 300),
                 above: place(700, 300),
                 squeezed: place(390, 600),
                 right: place(100, 100, 900),
                 scroll: [
                   draft.rowScroll({ rowTop: 400, rowHeight: 30, scrollTop: 0, viewHeight: 200 }),
                   draft.rowScroll({ rowTop: 20, rowHeight: 30, scrollTop: 100, viewHeight: 200 }),
                   draft.rowScroll({ rowTop: 120, rowHeight: 30, scrollTop: 100, viewHeight: 200 }),
                 ],
               };
             })()",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(out["below"]["above"], json!(false));
        assert_eq!(out["below"]["top"], json!(124), "4 px under the line that ends at 120");
        assert_eq!(out["above"]["above"], json!(true));
        assert_eq!(out["above"]["top"], json!(396), "300 tall, ending 4 px above the line at 700");
        assert_eq!(out["squeezed"]["above"], json!(false), "the larger side (below) when it fits neither");
        assert_eq!(out["squeezed"]["top"], json!(414));
        assert_eq!(out["squeezed"]["maxHeight"], json!(378), "it shrinks to the room below and scrolls");
        assert_eq!(out["right"]["left"], json!(612), "kept 8 px inside the window's right edge");
        assert_eq!(out["scroll"], json!([230, 20, 100]));

        let desk = js_function("function openEditor(");
        assert!(desk.contains("const line = caretLine(text, text.selectionStart);"), "{desk}");
        assert!(desk.contains("const place = ZtDraft.menuPlace({"), "{desk}");
        assert!(desk.contains("completion.scrollTop = ZtDraft.rowScroll({"), "{desk}");
        assert!(!desk.contains("scrollIntoView"), "no ancestor scroll: {desk}");
        assert!(desk.contains("if (layer && completion.parentElement !== layer) layer.append(completion);"), "off the desk's transform: {desk}");
        assert!(desk.contains("options[0].kind === 'link' ? [...linkGroup, ...termGroup] : [...termGroup, ...linkGroup]"), "the best row's group first");
        let caret = js_function("function caretLine(area, index)");
        assert!(caret.contains("whiteSpace: 'pre-wrap'") && caret.contains("mirror.remove();"), "{caret}");
    }

    /// S29 (#171, the GUI check's defect D): a list sheet (Broken links among them) is a named modal
    /// dialog: focus moves in and Tab stays inside, Escape and a route change close it, and focus
    /// returns to what opened it.
    #[test]
    fn a_list_dialog_is_a_named_modal_that_closes_on_escape_and_route_and_returns_focus() {
        let dialog = js_function("function listDialog(title, rows)");
        assert!(dialog.contains("role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': id"), "{dialog}");
        assert!(dialog.contains("h('h3', { id, text: title })"), "the heading names it: {dialog}");
        assert!(dialog.contains("if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); return; }"));
        assert!(dialog.contains("window.addEventListener('hashchange', close);") && dialog.contains("window.removeEventListener('hashchange', close);"));
        assert!(dialog.contains("const opener = document.activeElement;") && dialog.contains("opener.focus();"), "{dialog}");
        assert!(dialog.contains("last.focus();") && dialog.contains("first.focus();"), "Tab wraps inside: {dialog}");
        assert!(APP_JS.contains("    listDialog(`Broken links · ${broken.length}`, (close) =>"), "the broken list uses it");
    }

    /// S29 (#171, the GUI check's defect G): the folded `Term uses` summary is a control, so its
    /// quiet label keeps at least 4.5:1 against the desk in the light and both dark theme blocks.
    #[test]
    fn the_term_uses_summary_keeps_text_contrast_in_both_themes() {
        let rule = css_rule("details.term-uses > summary");
        assert!(rule.contains("color: color-mix(in srgb, var(--ink-soft) 75%, var(--ink-faint));"), "{rule}");
        assert!(css_rule("details.term-uses > summary:hover, details.term-uses > summary:focus-visible").contains("var(--ink)"));
        let token = |block: &str, name: &str| -> [f64; 3] {
            let start = APP_CSS.find(block).unwrap_or_else(|| panic!("no block {block}"));
            let body = &APP_CSS[start..];
            let body = &body[..body.find('}').unwrap()];
            let at = body.find(&format!("  --{name}: #")).unwrap_or_else(|| panic!("no --{name} in {block}"));
            let hex = &body[at + name.len() + 7..at + name.len() + 13];
            [0, 2, 4].map(|i| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()))
        };
        let luminance = |rgb: [f64; 3]| {
            let c = rgb.map(|v| {
                let v = v / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            });
            0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
        };
        for block in [":root {", ":root[data-theme=\"dark\"] {", ":root:not([data-theme=\"light\"]) {"] {
            let (soft, faint) = (token(block, "ink-soft"), token(block, "ink-faint"));
            let ink = [0, 1, 2].map(|i| soft[i] * 0.75 + faint[i] * 0.25);
            for ground in ["desk", "panel", "stock"] {
                let (a, b) = (luminance(ink), luminance(token(block, ground)));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{block} --{ground}: {ratio:.2}");
            }
        }
    }

    /// S14 (#161, US050, S14-AC01): the term-name field follows the server's own name rule, and a
    /// save sends a `term` only for a Term Card — a create none when the name is empty (a Term list),
    /// an edit always, so an emptied field clears the name; no other type ever sends one.
    #[test]
    fn the_desk_sends_a_term_name_only_for_a_term_card_and_checks_it_like_the_server() {
        let Some(out) = draft_js(
            "(() => ({
               ok: [draft.termNameIssue(''), draft.termNameIssue('  均衡  '), draft.termNameIssue('字'.repeat(40))],
               refused: [draft.termNameIssue('a\\nb'), draft.termNameIssue('字'.repeat(41)), draft.termNameIssue('a@b'), draft.termNameIssue('[x]'), draft.termNameIssue('a|b'), draft.termNameIssue('a`b')],
               create: [draft.termField('term', ' 均衡 ', 'create'), draft.termField('term', '  ', 'create') === undefined],
               edit: [draft.termField('term', ' 均衡 ', 'edit'), draft.termField('term', '', 'edit')],
               other: ['idea', 'event', 'finding', 'model', 'hub'].map((type) => draft.termField(type, '均衡', 'edit') === undefined),
               max: draft.TERM_NAME_MAX,
             }))()",
        ) else {
            eprintln!("node is not installed; the draft module was not run");
            return;
        };
        assert_eq!(out["ok"], json!([null, null, null]));
        let refused = out["refused"].as_array().unwrap();
        assert!(refused.iter().all(Value::is_string), "{refused:?}");
        assert_eq!(out["create"], json!(["均衡", true]));
        assert_eq!(out["edit"], json!(["均衡", ""]));
        assert_eq!(out["other"], json!([true, true, true, true, true]));
        assert_eq!(out["max"], json!(crate::term::MAX_NAME_CHARS));
    }

    /// S14 (#161, S14-AC01/AC02/AC04): the page knows the sixth Card type everywhere it lists types
    /// (the desk's type picker, the search chips, the stack tallies, `ty`), shows the term-name
    /// field only while Term is chosen, sends the name through every desk save, and completes `[[`
    /// from the shared rules; the Term ink is a theme variable in all three theme blocks.
    #[test]
    fn the_front_end_authors_term_cards_in_the_existing_desk() {
        assert!(APP_JS.contains("    term: { label: 'Term', note: "), "CARD_TYPES names the sixth type");
        let desk = js_function("function openEditor(");
        assert!(desk.contains("class: 'term-name', 'aria-label': 'Term name', maxlength: ZtDraft.TERM_NAME_MAX"), "{desk}");
        assert!(desk.contains("const termPick = cardType ? h('span', { class: 'term-pick', hidden: cardType !== 'term' },"));
        assert!(desk.contains("facetPick.hidden = id !== 'model';\n            termPick.hidden = id !== 'term';"), "one type's field at a time");
        assert!(desk.contains("chosenType === 'term' ? chosenTerm.trim() : ''"), "only a Term Card's save carries a name");
        assert!(desk.contains("ZtDraft.termNameIssue(chosenTerm)"), "the name is checked before Save");
        assert!(desk.contains("options = ZtDraft.linkCompletions([...candidates.values()], typed, 8);"));
        assert!(desk.contains("text: 'Use the term'") && desk.contains("'Cite the card (a reasoned Link)'"), "two groups");
        assert!(desk.contains("text.setRangeText(option.insert + closing, at - typed, at, 'end');"), "the row's exact insert");
        assert!(!desk.contains(r"/\[\[([^\]\s]*)$/"), "one `[[` rule, the shared one");
        // The desk's refusal surfaces are unchanged: the draft stays and the slip names the faults.
        assert!(desk.contains("paintDeskCheck(refused);") && desk.contains("const refused = ZtDraft.checkRefusal(error.check);"));

        let create = js_function("async function newCard(");
        assert!(create.contains("term: ZtDraft.termField(type, term, 'create')"), "{create}");
        let edit = js_function("async function editCardText(");
        assert!(edit.contains("term: card.term,") && edit.contains("term: ZtDraft.termField(type, term, 'edit'),") && edit.contains("base: card.text"), "{edit}");
        let insert = js_function("async function insertCard()");
        assert!(insert.contains("term: ZtDraft.termField(type, term, 'create'),"), "{insert}");
        let retype = js_function("async function setCardType(");
        assert!(retype.contains("term: ZtDraft.termField(type, name, 'edit')") && retype.contains("ZtDraft.termNameIssue(name)"), "{retype}");
        assert!(APP_JS.contains("'ty <idea|event|finding|model|hub|term|cited> [<facet|name>]'"));

        assert!(APP_JS.contains("tally('term', tree.terms),"), "the stack tallies its Term Cards");
        assert!(
            APP_JS.contains("...Object.keys(CARD_TYPES).map((type) => chip('type', type, CARD_TYPES[type].label, types[type] || 0))"),
            "the search chips list every type, Term included"
        );

        assert_eq!(APP_CSS.matches("  --term: #").count(), 3, "light, dark and system-dark Term ink");
        assert!(css_rule(".type-stamp.term").contains("var(--term)"));
        assert!(css_rule(".type-pick button.on.term").contains("var(--term)"));
        assert!(css_rule(".term-pick[hidden]").contains("display: none"));
        let field = css_rule(".term-pick .term-name");
        assert!(field.contains("var(--serif)") && field.contains("border-bottom: 1px solid var(--line)") && !field.contains('#'), "{field}");
        assert!(css_rule(".command-menu button.cmp-term .cmp-word").contains("var(--serif)"));
        assert!(css_rule(".command-menu button.cmp-term .cmp-tree").contains("var(--ink-faint)"));
    }

    /// S19 (#108, AC04, AC05, AC06): the reader and the Table carry one low-salience slot, it asks
    /// the one read-only route once per read, it never posts, and its actions are the ordinary
    /// open, lay, and Reply.
    #[test]
    fn the_front_end_offers_one_distant_card_beside_the_neighbours() {
        let section = &APP_JS[APP_JS
            .find("const distant = { key: null, value: null, pending: null, poll: null };")
            .expect("the distant cache")..];
        let section = &section[..section
            .find("// ----------------------------------------------------------------- reader")
            .expect("end of the distant section")];
        assert_eq!(
            section.matches("api('distant?").count(),
            1,
            "the slot has one read: {section}"
        );
        assert!(
            section.contains("if (distant.key === key || distant.pending === key) return;"),
            "a repaint or hover reuses the read instead of asking again"
        );
        assert!(
            !section.contains("Math.random") && !section.contains("'telemetry'"),
            "the slot never rotates or records a view: {section}"
        );
        assert!(
            section.contains("distantKey(at)"),
            "the answer is keyed by the Card, the read, and the Table"
        );
        for where_ in ["distantSlot('reader')", "distantSlot('table')"] {
            assert!(APP_JS.contains(where_), "the page has no slot: {where_}");
        }
        // The Table's box appears for a distant Card alone, and only a repaint of the slips comes
        // with a late answer, so the Card held keeps its place and motion.
        assert!(APP_JS.contains("const away = focus ? !!distantValue(focus) : false;"));
        assert!(APP_JS.contains("if (!list.length && !away)"));
        assert!(APP_JS.contains("refreshReach() { if (state.mode === 'table') renderReach(); }"));
        // Opening, laying, and replying are the ordinary actions; Reply only for an agent Card.
        assert!(section.contains("onclick: () => go(candidate.address)"));
        assert!(section.contains("toggleTable(candidate.address)"));
        assert!(section.contains("const agent = candidate.workspace === 'agent';"));
        assert!(section.contains("onclick: () => replyTo(candidate).catch(fail)"));
        assert!(
            !section.contains("api('edit'") && !section.contains("api('create'") && !section.contains("api('reply'"),
            "the slot itself writes nothing: {section}"
        );
        // The slot is faint until the reader points at it or tabs into it, and it lifts nothing.
        let css = &APP_CSS[APP_CSS.find(".distant {").expect("the distant style")..];
        let css = &css[..css.find(".distant-open {").expect("the slot's title button")];
        assert!(css.contains("opacity: .58"), "the slot is faint at rest: {css}");
        assert!(css.contains(".distant:hover, .distant:focus-within"), "focus and hover ink it");
        assert!(!css.contains("box-shadow"), "the slot takes no lift from the held Card: {css}");
        assert!(!css.contains("animation"), "the slot never animates: {css}");
        // The suggestion is a GUI read, not an MCP tool.
        assert!(
            !include_str!("mcp.rs").contains("\"distant\""),
            "a distant suggestion is no MCP tool"
        );
    }

    /// S20 (#112, AC01, AC03, AC04, AC05, AC06, AC07): one reader action selects one existing
    /// Bridge report for this browser session, the route is asked again with that exact path as
    /// one argument, a pending helper answer is polled instead of blocking a repaint, and every
    /// failure is one small status line beside the slot. Nothing in the page applies a proposal.
    #[test]
    fn the_front_end_uses_one_selected_bridge_report() {
        let start = APP_JS
            .find("// ------------------------------------------------------- bridge report (S20, #112)")
            .expect("the bridge report section");
        let section = &APP_JS[start..];
        let section = &section[..section
            .find("// ----------------------------------------------------------------- reader")
            .expect("end of the bridge report section")];
        // The reader action names the exact file and keeps the choice in the browser session.
        assert!(APP_JS.contains("['Bridge report…', useBridgeReport, false, null,"), "the Card ▾ menu offers the Bridge report");
        assert!(section.contains("const BRIDGE_SELECTION = 'zt-bridge-report';"));
        assert!(section.contains("sessionStorage.getItem(BRIDGE_SELECTION)"));
        assert!(section.contains("sessionStorage.setItem(BRIDGE_SELECTION, path)"));
        assert!(section.contains("sessionStorage.removeItem(BRIDGE_SELECTION)"));
        assert!(
            section.contains("await promptValue('Use a Bridge report'"),
            "the reader chooses one existing report path"
        );
        // The path travels as one encoded query argument; nothing scans a folder for a report.
        assert!(APP_JS.contains("(report ? '&report=' + encodeURIComponent(report) : '')"));
        assert!(!APP_JS.contains("readdir") && !APP_JS.contains("latest report"));
        // The answer is keyed by the selection, so changing it reads again; a repaint does not.
        assert!(APP_JS.contains("return [at, state.fingerprint || '', lying, bridgeReport()].join('|');"));
        assert!(section.contains("if (!report || report.status !== 'pending') return;"));
        assert!(
            APP_JS.contains("if (value && value.report && value.report.status === 'pending') scheduleBridgePoll(card.address);"),
            "a helper answer that is still pending is asked for again, never awaited in a paint"
        );
        // Every helper answer the service can report has a line, and the line is not a tray.
        for phrase in [
            "Bridge report: reading the selected report",
            "current proposal",
            "its endpoints changed, so no proposal is current",
            "no proposal names this Card",
            "Bridge report not found at the selected path",
            "Bridge report helper is not installed",
            "Bridge report helper took longer than ten seconds",
            "Bridge report is not a valid immutable report",
        ] {
            assert!(section.contains(phrase), "the status line never says `{phrase}`");
        }
        assert!(APP_JS.contains("card.context === 'regular' ? bridgeStatusSlot() : null"));
        assert!(section.contains("class: 'bridge-status', 'data-bridge-status': 'reader'"));
        // Reading or selecting a report never applies a Bridge: no write route and no proposal
        // acceptance lives in the page's bridge section.
        assert!(
            !section.contains("api('edit'") && !section.contains("api('create'") && !section.contains("api('apply'"),
            "the bridge section writes nothing: {section}"
        );
        assert!(APP_JS.contains("no proposal is applied"));
        let css = &APP_CSS[APP_CSS.find(".bridge-status {").expect("the status style")..];
        let css = &css[..css.find(".actions {").expect("the actions style")];
        assert!(css.contains(".bridge-status[hidden] { display: none; }"));
        assert!(css.contains(".bridge-status .bridge-clear:focus-visible"));
        assert!(!css.contains("animation") && !css.contains("box-shadow"), "the line is not a tray: {css}");
    }

    /// The search tray draws a folded row: the statement it stands for, its `+N`, and every member
    /// with what it is and whether it matched (S14-AC03, S14-AC05). The tray counts rows and Cards
    /// apart, a fold is a display choice of the open tray, and expanding it writes nothing.
    #[test]
    fn the_search_tray_renders_a_folded_row_and_every_member() {
        let slip = &APP_JS[APP_JS.find("function slip(hit, words) {").expect("slip")..];
        let slip = &slip[..slip.find("function guide(").expect("the end of slip")];
        assert!(
            slip.contains("hit.representative && hit.representative !== hit.address"),
            "a matching member names its canonical Card: {slip}"
        );
        assert!(
            slip.contains("dataset: { address: hit.representative }"),
            "the canonical reference is a slip the keyboard can open: {slip}"
        );
        assert!(
            slip.contains("choose(hit.representative)"),
            "the canonical reference opens that Card"
        );
        assert!(
            slip.contains("foldMarker(hit, words)"),
            "a row with members draws its fold marker"
        );
        let marker = &APP_JS[APP_JS.find("function foldMarker(hit, words) {").expect("foldMarker")..];
        let marker = &marker[..marker.find("function memberLine(").expect("the end of foldMarker")];
        for wanted in [
            "hit.members || []",
            "foldedOpen.has(hit.address)",
            "`+${behind} more stating the same statement`",
            "toggleMembers(hit.address)",
            "members.map((member) => memberLine(member, hit, words))",
        ] {
            assert!(marker.contains(wanted), "the fold marker has no `{wanted}`: {marker}");
        }
        let member = &APP_JS[APP_JS.find("function memberLine(member, hit, words) {").expect("memberLine")..];
        let member = &member[..member.find("function toggleMembers(").expect("the end of memberLine")];
        for wanted in [
            "dataset: { address: member.address }",
            "choose(member.address)",
            "member.canonical ? 'statement'",
            "member.matched",
            "filtered out",
        ] {
            assert!(member.contains(wanted), "a member line has no `{wanted}`: {member}");
        }
        // The toggle re-renders the tray from the answer already in hand: no second request, and no
        // Card is written by opening a fold.
        let toggle = &APP_JS[APP_JS.find("function toggleMembers(at) {").expect("toggleMembers")..];
        let toggle = &toggle[..toggle.find("function render() {").expect("the end of toggleMembers")];
        assert!(!toggle.contains("api("), "expanding a fold asks the server nothing: {toggle}");
        assert!(!toggle.contains("api('edit'") && !toggle.contains("api('create'"));
        // Rows and Cards are counted apart, and the weaker-row note uses the row total.
        assert!(APP_JS.contains("const rows = data.row_total == null ? data.total : data.row_total;"));
        assert!(APP_JS.contains("`best ${shown} of ${rows} rows · ${cards} cards`"));
        assert!(APP_JS.contains("`${rows} rows · ${cards} cards`"));
        assert!(APP_JS.contains("`${rows - shown} weaker rows are not shown; add a word to narrow the search.`"));
        // A member is reachable from the keyboard like a slip, and Enter opens it.
        assert!(APP_JS.contains("'.fslip, .ffold, .fslip-member, .fslip-canon'"));
        assert!(APP_JS.contains("else if (item.dataset.fold) toggleMembers(item.dataset.fold);"));
        // The fold's own styles exist, and the tray resets both kinds of fold together.
        for rule in [".fslip-canon {", ".fslip-fold-toggle {", ".fslip-members {", ".fslip-member {"] {
            assert!(APP_CSS.contains(rule), "app.css has no `{rule}`");
        }
        assert!(APP_JS.contains("const clearFolds = () => { unfolded = new Set(); foldedOpen.clear(); };"));
        assert_eq!(
            APP_JS.matches("clearFolds();").count(),
            4,
            "a new query, a new filter, a reopened tray and Esc all reset both kinds of fold"
        );
    }

    /// S16 (#158): the graph views' edge rules — which Links are Term edges, what the Map's lens
    /// shows, the Constellation's bundles — are the page's own DOM-free code (`src/gui/layout.js`),
    /// run here rather than described.
    fn layout_js(expression: &str) -> Option<Value> {
        page_module_js("layout.js", LAYOUT_JS, "L", expression)
    }

    /// #200/#201 (B2, B3; docs/model-board-blocks-proposal.md §3a): the block board's attention and
    /// ribbons. One focus block, at most four supporting blocks (previous, next, the two most linked),
    /// every other block at one receded level; one ribbon per block pair and kind, refers only behind
    /// the switch, lanes that never overlap where they share blocks, an upward rests-on ribbon marked
    /// as the forward fault, and ports per Card for the Links that leave its block.
    #[test]
    fn the_block_board_spends_attention_on_one_focus_and_bundles_links_between_blocks() {
        let Some(out) = layout_js(
            "(() => {
               const blocks = ['b0','b1','b2','b3','b4','b5','b6','b7'].map((id) => ({ id }));
               const e = (from_block, to_block, kind, count, pairs) => ({ from_block, to_block, kind, count, pairs: pairs || [] });
               const edges = [
                 e('b3', 'b1', 'rests-on', 3, [{ from: 'x3', to: 'x1' }, { from: 'x3b', to: 'x1' }]),
                 e('b3', 'b6', 'rests-on', 1, [{ from: 'y3', to: 'y6' }]),
                 e('b3', 'b0', 'rests-on', 9),
                 e('b3', 'b7', 'contrasts', 1),
                 e('b5', 'b3', 'refers', 4),
                 e('b2', 'b1', 'rests-on', 2),
               ];
               const off = L.blockLayout(blocks, edges, 'b3', { refers: false });
               const on = L.blockLayout(blocks, edges, 'b3', { refers: true });
               const head = L.blockLayout(blocks, edges, null, { refers: false });
               const only = L.blockLayout(blocks, edges, 'b3', { refers: false, focusOnly: true });
               const headOnly = L.blockLayout(blocks, edges, null, { refers: false, focusOnly: true });
               const lanes = off.ribbons.map((r) => [r.from_block, r.to_block, r.kind, r.lane, r.up, r.hot]);
               return {
                 levels: off.trays.map((t) => t.level),
                 headLevels: [...new Set(head.trays.map((t) => t.level))],
                 ribbonsOff: off.ribbons.length, ribbonsOn: on.ribbons.length,
                 ribbonsOnly: only.ribbons.length, ribbonsHeadOnly: headOnly.ribbons.length,
                 lanes,
                 portsX3: off.ports['x3'], portsX1: off.ports['x1'],
               };
             })()",
        ) else {
            return;
        };
        // b3 is the focus; b2 and b4 are its neighbours; b0 (9) and b1 (3) are its most linked.
        assert_eq!(
            out["levels"],
            json!(["support", "support", "support", "focus", "support", "far", "far", "far"]),
            "{out}"
        );
        assert_eq!(out["headLevels"], json!(["near"]), "with no focus every tray is at one level: {out}");
        assert_eq!(out["ribbonsOff"], json!(5), "refers hidden by default: {out}");
        assert_eq!(out["ribbonsOn"], json!(6), "the switch adds the refers ribbon: {out}");
        assert_eq!(out["ribbonsOnly"], json!(4), "an open block draws only its own ribbons: {out}");
        assert_eq!(out["ribbonsHeadOnly"], json!(5), "with no open block every ribbon is drawn: {out}");
        let lanes = out["lanes"].as_array().unwrap();
        let up = lanes.iter().find(|l| l[0] == "b3" && l[1] == "b6").unwrap();
        assert_eq!(up[4], json!(true), "resting on a later block points up: the forward fault: {out}");
        let down = lanes.iter().find(|l| l[0] == "b3" && l[1] == "b1").unwrap();
        assert_eq!(down[4], json!(false), "{out}");
        // Two ribbons that share blocks never share a lane.
        let span = |l: &Value| {
            let i = |s: &Value| s.as_str().unwrap()[1..].parse::<i64>().unwrap();
            (i(&l[0]).min(i(&l[1])), i(&l[0]).max(i(&l[1])), l[3].as_i64().unwrap())
        };
        for a in lanes {
            for b in lanes {
                if a == b {
                    continue;
                }
                let ((a0, a1, la), (b0, b1, lb)) = (span(a), span(b));
                if a0 < b1 && b0 < a1 {
                    assert_ne!(la, lb, "overlapping ribbons in one lane: {out}");
                }
            }
        }
        assert_eq!(out["portsX3"], json!([{ "dir": "out", "block": "b1", "count": 1 }]), "{out}");
        assert_eq!(out["portsX1"], json!([{ "dir": "in", "block": "b3", "count": 2 }]), "{out}");
    }

    /// #201 (B3; docs/model-board-blocks-proposal.md §5.2, §5.5, §5.6): with no open block the
    /// overview draws only a backbone (each block's heaviest rests-on ribbon to an earlier block,
    /// and every forward-fault ribbon), so the column stays readable; pointing at a block draws its
    /// own ribbons. A chapter block with no rests-on ribbon to an earlier block is unanchored. Each
    /// ribbon has its own slot where it meets a tray, so ribbons that end at one tray do not merge.
    /// Layout stays linear: a 500-part model lays out well under 50 ms.
    #[test]
    fn the_block_overview_draws_a_backbone_and_marks_unanchored_blocks() {
        let Some(out) = layout_js(
            "(() => {
               const blocks = [{ id: 'b0', kind: 'setting' }, ...['b1','b2','b3','b4','b5'].map((id) => ({ id, kind: 'chapter' })), { id: 'b6', kind: 'aside' }];
               const e = (from_block, to_block, kind, count) => ({ from_block, to_block, kind, count, pairs: [] });
               const edges = [
                 e('b1', 'b0', 'rests-on', 1),
                 e('b2', 'b1', 'rests-on', 3), e('b2', 'b0', 'rests-on', 5),
                 e('b3', 'b2', 'rests-on', 1), e('b3', 'b0', 'rests-on', 2),
                 e('b4', 'b5', 'rests-on', 1),
                 e('b5', 'b3', 'rests-on', 2), e('b5', 'b1', 'contrasts', 1), e('b5', 'b2', 'refers', 6),
               ];
               const head = L.blockLayout(blocks, edges, null, { focusOnly: true, backbone: true });
               const hover = L.blockLayout(blocks, edges, null, { focusOnly: true, backbone: true, hover: 'b2' });
               const all = L.blockLayout(blocks, edges, null, { focusOnly: true });
               const slots = head.ribbons.filter((r) => r.to_block === 'b0').map((r) => r.toSlot).sort();
               // A model of 500 parts: 40 blocks, 1,500 relations across them.
               const big = Array.from({ length: 40 }, (_, i) => ({ id: 'c' + i, kind: i ? 'chapter' : 'setting' }));
               const many = Array.from({ length: 1500 }, (_, i) => { const from = 1 + (i * 7) % 39; return e('c' + from, 'c' + ((i * 13) % from), i % 5 ? 'rests-on' : 'refers', 1 + (i % 3)); });
               const t0 = performance.now();
               for (let k = 0; k < 10; k += 1) L.blockLayout(big, many, null, { focusOnly: true, backbone: true });
               const ms = (performance.now() - t0) / 10;
               const bigHead = L.blockLayout(big, many, null, { focusOnly: true, backbone: true });
               return {
                 head: head.ribbons.map((r) => r.from_block + '>' + r.to_block).sort(),
                 hover: hover.ribbons.map((r) => r.from_block + '>' + r.to_block).sort(),
                 hoverLevels: [...new Set(hover.trays.map((t) => t.level))],
                 all: all.ribbons.length,
                 folded: head.folded,
                 unanchored: head.unanchored,
                 slots,
                 ms,
                 bigRibbons: bigHead.ribbons.length,
               };
             })()",
        ) else {
            return;
        };
        assert_eq!(out["head"], json!(["b1>b0", "b2>b0", "b3>b0", "b4>b5", "b5>b3"]), "the backbone and the forward fault: {out}");
        assert_eq!(out["hover"], json!(["b2>b0", "b2>b1", "b3>b2"]), "pointing at a block draws its own ribbons: {out}");
        assert_eq!(out["hoverLevels"], json!(["near"]), "pointing moves no tray: {out}");
        assert_eq!(out["all"], json!(8), "without the backbone every ribbon but refers: {out}");
        assert_eq!(out["folded"], json!(3), "the overview says how many ribbons it folds: {out}");
        assert_eq!(out["unanchored"], json!(["b4"]), "b4 rests only on a later block: {out}");
        assert_eq!(out["slots"], json!([0, 1, 2]), "three ribbons end at b0 in three slots: {out}");
        assert!(out["bigRibbons"].as_u64().unwrap() <= 40, "one backbone ribbon per block at most, plus faults: {out}");
        assert!(out["ms"].as_f64().unwrap() < 50.0, "layout is linear: {out}");
    }

    /// The model network (#200, #201): each block hangs under the earlier block it rests on most
    /// (ties go to the later block), so a spine model reads as the tree of what each chapter builds
    /// on; a block with no earlier premise is a root (the setting, or an unanchored chapter). The
    /// tree is laid out top to bottom: one layer per depth, siblings in reading order, a parent
    /// centred over its children, no two cards overlapping, the same model always the same way.
    #[test]
    fn the_model_network_hangs_each_block_under_its_main_premise_and_lays_the_tree_top_down() {
        let Some(out) = layout_js(
            "(() => {
               const blocks = ['b0','b1','b2','b3','b4','b5','b6'].map((id, i) => ({ id, kind: i ? 'chapter' : 'setting' }));
               const e = (from_block, to_block, kind, count) => ({ from_block, to_block, kind, count, pairs: [] });
               const edges = [
                 e('b1', 'b0', 'rests-on', 2),
                 e('b2', 'b1', 'rests-on', 1), e('b2', 'b0', 'rests-on', 1),
                 e('b3', 'b2', 'rests-on', 5), e('b4', 'b2', 'rests-on', 7), e('b4', 'b3', 'rests-on', 3),
                 e('b5', 'b4', 'refers', 9), e('b5', 'b6', 'rests-on', 2),
                 e('b6', 'b4', 'rests-on', 1),
               ];
               const tree = L.blockTree(blocks, edges);
               const size = (id) => (id === 'b4' ? { w: 160, h: 80 } : { w: 100, h: 50 });
               const lay = L.treeLayout(tree.roots, tree.children, size, { gapX: 10, gapY: 30 });
               const again = L.treeLayout(tree.roots, tree.children, size, { gapX: 10, gapY: 30 });
               const boxes = Object.values(lay.pos);
               let overlap = false;
               for (const a of boxes) for (const b of boxes) if (a !== b && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h) overlap = true;
               return { parent: tree.parent, roots: tree.roots, children: tree.children, pos: lay.pos, width: lay.width, height: lay.height, overlap, same: JSON.stringify(lay) === JSON.stringify(again) };
             })()",
        ) else {
            return;
        };
        assert_eq!(
            out["parent"],
            json!({ "b0": null, "b1": "b0", "b2": "b1", "b3": "b2", "b4": "b2", "b5": null, "b6": "b4" }),
            "heaviest earlier premise, ties to the later block; refers and later blocks never parent: {out}"
        );
        assert_eq!(out["roots"], json!(["b0", "b5"]), "{out}");
        assert_eq!(out["children"]["b2"], json!(["b3", "b4"]), "siblings in reading order: {out}");
        let pos = &out["pos"];
        let cx = |id: &str| pos[id]["cx"].as_f64().unwrap();
        let y = |id: &str| pos[id]["y"].as_f64().unwrap();
        assert!(y("b0") < y("b1") && y("b1") < y("b2") && y("b2") < y("b3") && y("b3") < y("b6"), "top to bottom by depth: {out}");
        assert_eq!(pos["b3"]["depth"], pos["b4"]["depth"], "siblings share a layer: {out}");
        assert!(cx("b3") < cx("b4"), "reading order left to right: {out}");
        assert!((cx("b2") - (cx("b3") + cx("b4")) / 2.0).abs() < 0.5, "a parent centred over its children: {out}");
        assert!((cx("b4") - cx("b6")).abs() < 0.5, "an only child under its parent: {out}");
        assert!(cx("b5") > cx("b0"), "a second root stands to the right: {out}");
        assert_eq!(out["overlap"], json!(false), "no two cards overlap: {out}");
        assert_eq!(out["same"], json!(true), "deterministic: {out}");
        // A small subtree tucks in beside a wide one where their layers do not meet (contours).
        let Some(tuck) = layout_js(
            "(() => {
               const children = { r: ['a', 'b'], b: ['c'], c: ['d', 'e', 'f'] };
               const lay = L.treeLayout(['r'], children, () => ({ w: 100, h: 40 }), { gapX: 14, gapY: 20 });
               return { width: lay.width, a: lay.pos.a, b: lay.pos.b, d: lay.pos.d };
             })()",
        ) else {
            return;
        };
        assert_eq!(tuck["width"], json!(328), "three cards and two gaps, not the naive 442: {tuck}");
        assert!(tuck["a"]["x"].as_f64().unwrap() + 100.0 + 14.0 <= tuck["b"]["x"].as_f64().unwrap() + 0.01, "a beside b: {tuck}");
    }

    /// A transit line that skips layers of the board never runs behind a card: it drops into the gap
    /// below its premise, runs along the free corridor between the cards of the layers it passes
    /// (the corridor nearest its own line), and enters its dependent from the gap above it. A thread
    /// between neighbouring layers stays one smooth curve.
    #[test]
    fn a_thread_that_skips_layers_runs_in_a_free_corridor_not_behind_a_card() {
        let Some(out) = layout_js(
            "(() => {
               const between = [{ x: 60, y: 100, w: 80, h: 40 }, { x: 160, y: 100, w: 80, h: 40 }];
               const routed = L.threadPath({ x: 100, y: 40 }, { x: 100, y: 240 }, between, { half: 17 });
               const up = L.threadPath({ x: 100, y: 240 }, { x: 100, y: 40 }, between, { half: 17 });
               const near = L.threadPath({ x: 100, y: 40 }, { x: 180, y: 90 }, [], { half: 17 });
               return { routed, up, near };
             })()",
        ) else {
            return;
        };
        let lane = out["routed"]["lane"].as_f64().unwrap();
        assert!((lane - 150.0).abs() < 0.01, "the corridor between the two cards, nearest the line: {out}");
        let d = out["routed"]["d"].as_str().unwrap();
        assert!(d.starts_with("M 100 40 V "), "down from the premise first: {d}");
        assert!(d.contains(" 57 ") || d.contains(" 57\n") || d.contains(",57"), "the gap below the premise (17 down): {d}");
        assert!(d.ends_with(" 240"), "into the dependent: {d}");
        assert!(out["up"]["d"].as_str().unwrap().contains(" 223"), "an upward thread leaves by the gap above its premise: {out}");
        assert!(out["near"]["d"].as_str().unwrap().contains(" C "), "neighbouring layers: one smooth curve: {out}");
        assert!(out["near"]["lane"].is_null(), "{out}");
    }

    /// A transit line turns with a smooth bend, as on a metro map: each corner of its route is
    /// rounded by the radius, or less where a leg is short, and the straight legs stay straight.
    #[test]
    fn a_transit_line_turns_with_smooth_bends() {
        let Some(out) = layout_js(
            "({ bend: L.roundedPath([[0, 0], [0, 40], [60, 40], [60, 80]], 9), short: L.roundedPath([[0, 0], [0, 6], [30, 6]], 9), straight: L.roundedPath([[0, 0], [0, 50]], 9) })",
        ) else {
            return;
        };
        assert_eq!(out["bend"], json!("M 0 0 V 31 Q 0 40 9 40 H 51 Q 60 40 60 49 V 80"), "{out}");
        assert_eq!(out["short"], json!("M 0 0 V 3 Q 0 6 3 6 H 30"), "a short leg takes a tighter bend: {out}");
        assert_eq!(out["straight"], json!("M 0 0 V 50"), "{out}");
    }

    /// A tall board (a flat model of one-card blocks, hart1995firms/15|c) folds its long lines: the
    /// plain stops along a line shrink to tabs first (`demotionOrder`: the middle of the longest line
    /// first, then termini, then interchanges; roots and kept blocks never), and a run of tabs, each
    /// the only tree child of the one before, lies left to right in one row (`foldedTreeLayout`),
    /// at most `maxRun` to a row. Cards that do not fold lay out as `treeLayout` lays them.
    #[test]
    fn a_tall_board_shrinks_plain_stops_and_folds_a_run_of_tabs_into_a_row() {
        let Some(out) = layout_js(
            "(() => {
               // s -> a -> b -> c -> d -> e, and e branches into f and g.
               const ids = ['s','a','b','c','d','e','f','g'];
               const blocks = ids.map((id, i) => ({ id, kind: i ? 'chapter' : 'setting' }));
               const children = { s: ['a'], a: ['b'], b: ['c'], c: ['d'], d: ['e'], e: ['f', 'g'] };
               const parent = { s: null, a: 's', b: 'a', c: 'b', d: 'c', e: 'd', f: 'e', g: 'e' };
               const tree = { roots: ['s'], children, parent };
               const order = L.demotionOrder(blocks, tree, [], new Set(['s']));
               const near = { w: 124, h: 74 };
               const far = { w: 44, h: 30 };
               const small = new Set(['a', 'b', 'c', 'd']);
               const size = (id) => (small.has(id) ? far : near);
               const plain = L.treeLayout(['s'], children, () => near, { gapX: 34, gapY: 30 });
               const fold = L.foldedTreeLayout(['s'], children, size, { gapX: 34, gapY: 30, runGap: 10, small: (id) => small.has(id), maxRun: 8 });
               const split = L.foldedTreeLayout(['s'], children, size, { gapX: 34, gapY: 30, runGap: 10, small: (id) => small.has(id), maxRun: 3 });
               const none = L.foldedTreeLayout(['s'], children, () => near, { gapX: 34, gapY: 30 });
               const boxes = Object.values(fold.pos);
               let overlap = false;
               for (const a of boxes) for (const b of boxes) if (a !== b && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h) overlap = true;
               return { order, runs: fold.runs, pos: fold.pos, height: fold.height, plainHeight: plain.height, splitRuns: split.runs,
                 same: JSON.stringify(none.pos) === JSON.stringify(plain.pos), overlap };
             })()",
        ) else {
            return;
        };
        let order: Vec<&str> = out["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert!(!order.contains(&"s"), "a kept block or a root never shrinks: {out}");
        assert_eq!(&order[..4], &["c", "b", "d", "a"], "the plain stops first, the middle of the line first (the later of two): {out}");
        assert_eq!(&order[4..6], &["g", "f"], "then the termini, the later first: {out}");
        assert_eq!(order[6], "e", "the interchange last: {out}");
        assert_eq!(out["runs"], json!({ "run:a": ["a", "b", "c", "d"] }), "one run along the line: {out}");
        let pos = &out["pos"];
        let y = |id: &str| pos[id]["y"].as_f64().unwrap();
        let x = |id: &str| pos[id]["x"].as_f64().unwrap();
        assert!(y("a") == y("b") && y("b") == y("c") && y("c") == y("d"), "the run lies in one row: {out}");
        assert!(x("a") < x("b") && x("b") < x("c") && x("c") < x("d"), "left to right in line order: {out}");
        assert_eq!(pos["c"]["ri"], json!(2), "each tab knows its place in the run: {out}");
        assert!(y("s") < y("a") && y("d") < y("e") && y("e") < y("f"), "the tree still reads top down: {out}");
        assert!(out["height"].as_f64().unwrap() < out["plainHeight"].as_f64().unwrap() / 2.0, "the board is less than half as tall: {out}");
        assert_eq!(out["splitRuns"], json!({ "run:a": ["a", "b", "c"] }), "a run longer than a row breaks; a single tab is no run: {out}");
        assert_eq!(out["same"], json!(true), "nothing small: the tree as treeLayout lays it: {out}");
        assert_eq!(out["overlap"], json!(false), "no two cards overlap: {out}");
    }

    /// The lines that leave one premise downward past other cards (the setting, which every chapter
    /// rests on) share one corridor: a trunk that branches off at each dependent's layer, not one
    /// corridor per line side by side. A premise with one such line, or lines to the next layer only,
    /// gets no trunk.
    #[test]
    fn the_lines_from_one_premise_share_one_trunk() {
        let Some(out) = layout_js(
            "(() => {
               const box = (x, depth, w = 100) => ({ x, y: depth * 100, w, h: 60, cx: x + w / 2, depth });
               const s = box(150, 0);
               const a = box(0, 1), b = box(300, 1);
               const c = box(20, 2), d = box(260, 2);
               const e = box(140, 3);
               const t = box(400, 0);
               const boxes = [s, a, b, c, d, e, t];
               const lines = [
                 { key: 's>c', premise: s, dependent: c }, { key: 's>d', premise: s, dependent: d }, { key: 's>e', premise: s, dependent: e },
                 { key: 's>a', premise: s, dependent: a },
                 { key: 't>e', premise: t, dependent: e },
               ];
               const lane = L.trunks(lines, boxes);
               const forced = L.threadPath({ x: 200, y: 60 }, { x: 310, y: 200 }, [a, b], { lane: lane.get('s>d') });
               return { lane: Object.fromEntries(lane), forced: forced.lane };
             })()",
        ) else {
            return;
        };
        let lane = out["lane"].as_object().unwrap();
        assert_eq!(lane.len(), 3, "the three lines that skip layers share the trunk; the rest get none: {out}");
        assert_eq!(lane["s>c"], lane["s>d"], "{out}");
        assert_eq!(lane["s>d"], lane["s>e"], "{out}");
        let x = lane["s>e"].as_f64().unwrap();
        assert!(x > 100.0 && x < 300.0, "the trunk runs in the free corridor between the cards of the layers it passes: {out}");
        assert_eq!(out["forced"], lane["s>d"], "threadPath takes the trunk's corridor: {out}");
    }

    /// The model board keeps a borrowed building block in view: the 共用 and 旁注 tabs open their
    /// shelf in place on the Model Card (each borrowed card stamped with the model it lives in, the
    /// stamp opening that model), a borrowed card opens as a member of the model the reader came
    /// from (`via`), a tall board shrinks its plain stops and folds their runs into rows, the lines of
    /// one premise share a trunk, and a name several blocks share is counted (推导1, 推导2).
    #[test]
    fn the_front_end_opens_a_shelf_keeps_the_borrowing_model_and_folds_a_tall_board() {
        let blocks = app_function("blockBoard");
        let selection = app_function("readSelection");
        assert!(selection.contains("const via = state.card?.model?.head?.address;")
            && selection.contains("readCardWithPlaces(pointer, via, revision, signal)"),
            "the reader asks for the model it came from");
        assert!(blocks.contains("const open = onHead ? shelf : (byPrefix || blocks.find(holds) || null);"), "a shelf opens on the Model Card");
        assert!(blocks.contains("if (!PLAIN[b.kind]) return go(b.head);"), "a chapter tab still opens its chapter");
        assert!(blocks.contains("class: 'mbn-home', title: `Lives in the model ${home}"), "a borrowed card names its home model");
        assert!(blocks.contains("const demotable = ZtLayout.demotionOrder(blocks, tree,"), "a tall board shrinks its plain stops");
        assert!(blocks.contains("Math.max(420, avail * TALL)"), "the height budget follows the board's width");
        assert!(blocks.contains("const trunk = ZtLayout.trunks("), "the lines of one premise share a trunk");
        assert!(blocks.contains("d = `M ${premise.cx} ${premise.y} H ${dependent.cx}`;"), "two stops of a folded run are joined by one straight leg");
        assert!(blocks.contains("seen.get(name) > 1 ? `${name}${ordinal.get(id)}` : name"), "repeated block names are counted");
        assert!(css_rule(".mbn-tick").contains("white-space: nowrap"), "a strip tab never breaks between its characters");
        assert!(css_rule(".mbn-chapter.shelf::before").contains("display: none"), "a shelf has no pin of its own");
    }

    /// I5 (#210, #205): one 共用 shelf per import. The shelf of an import names its root, how it is
    /// taken in and its home model (a stamp that opens it); the closure Cards it brings carry a
    /// `前提` mark; on the lender's board a block that other models import carries a `⧉ n` flag that
    /// lists them; the build faults list false shares, import targets and import cycles.
    #[test]
    fn the_front_end_shows_one_shelf_per_import_and_flags_what_a_model_lends() {
        let blocks = app_function("blockBoard");
        assert!(blocks.contains("const IMPORT_MODE = { block: '整块', card: '单卡', model: '整个模型' };"), "the shelf names how the block was taken in");
        assert!(blocks.contains("open.import ? homeButton(open.home"), "the shelf header opens the home model");
        assert!(blocks.contains("c.premise ? h('span', { class: 'mbn-premise', text: '前提'"), "a closure Card is marked as a premise");
        assert!(blocks.contains("const lentOf = (b) =>"), "the lender's board counts its borrowers per block");
        assert!(blocks.contains("class: 'mbn-lent'"), "a lent block carries a flag");
        assert!(blocks.contains("showBorrowers("), "pointing at the flag lists the borrowers");
        let faults = app_function("buildFaults");
        for kind in ["false_share", "import_target", "import_cycle"] {
            assert!(faults.contains(&format!("build.{kind}")), "buildFaults lists {kind}");
        }
        assert!(css_rule(".mbn-premise").contains("var(--ink-soft)"), "the premise mark is quiet");
        assert!(css_rule(".mbn-lent").contains("var(--model)"), "the lent flag has the model colour");
    }

    /// The board (#201, mental mapping): a pinned card leans a little about its pin, -1.2° to 1.2°,
    /// and the same card always leans the same way, so the board looks pinned by hand and stays put.
    #[test]
    fn a_pinned_card_leans_a_little_and_always_the_same_way() {
        let Some(out) = layout_js("({ tilts: ['K/4|a|a|5', 'K/4|a|a|5|b', 'K/4|a|a|5|c', 'K/4|a|a|7', 'K/4|a'].map(L.tilt), again: L.tilt('K/4|a|a|5') })") else {
            return;
        };
        let tilts: Vec<f64> = out["tilts"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        assert!(tilts.iter().all(|t| t.abs() <= 1.2), "a small lean: {out}");
        assert!(tilts.windows(2).any(|w| w[0] != w[1]), "cards lean differently: {out}");
        assert_eq!(out["again"].as_f64().unwrap(), tilts[0], "the same card always leans the same way");
    }

    /// #201 (B3; P3): a flag opens its two blocks side by side: one row per Link. The premises (the Cards
    /// of the block rested on) stand on the left, the Cards that rest on them on the right, each
    /// once and in Folgezettel order, and one thread per Card pair joins them.
    #[test]
    fn the_two_block_view_puts_premises_left_and_dependents_right_with_one_thread_per_pair() {
        let Some(out) = layout_js(
            "L.bridgeLayout({ from_block: 'b5', to_block: 'b3', kind: 'rests-on', count: 3, pairs: [
               { from: 'K/5|b|a', to: 'K/3|a' }, { from: 'K/5|b', to: 'K/3|a' }, { from: 'K/5|b', to: 'K/3|b|a' } ] })",
        ) else {
            return;
        };
        assert_eq!(
            out,
            json!({ "left": ["K/3|a", "K/3|b|a"], "right": ["K/5|b", "K/5|b|a"], "threads": [[0, 1], [0, 0], [1, 0]] }),
            "{out}"
        );
    }

    /// #200–#202 (B2–B4; docs/model-board-blocks-proposal.md §9): the page builds the model board
    /// in the owner's two forms. Between blocks, a transit map: each block's card hangs below its
    /// station, placed by the tree of main premises; its Links are uniform lines with smooth bends
    /// (the tree's and the faults always, the open block's own inked), a line that skips layers in a
    /// free corridor; pointing at a line lists its Card pairs and clicking it opens the two-block
    /// view. Inside a block, nesting and flags: its cards tucked under its chapter card in a cascade,
    /// the open Card pulled out with page flags on its edges. Cards slide from where they stood
    /// (300 ms, ease-in-out); colour only for the open block's station and the faults.
    #[test]
    fn the_front_end_shows_blocks_as_a_transit_map_and_a_block_inside_as_tucked_cards_with_flags() {
        let board = app_function("modelBoard");
        assert!(board.contains("if (model.blocks && model.blocks.length > 1 && (model.blocks[0].chaptered || model.parts.length > 20)) return blockBoard(card, model);"));
        let blocks = app_function("blockBoard");
        assert!(blocks.contains("const tree = ZtLayout.blockTree(blocks, edges);"), "each block hangs under its main premise");
        assert!(blocks.contains("ZtLayout.foldedTreeLayout(tree.roots, tree.children, (id) => (small.has(id) ? NET.far : sizeOf(id)), {"));
        assert!(blocks.contains("gapX: 34, gapY: 30, runGap: 10,"));
        // The transit map between blocks.
        assert!(blocks.contains("const layer = h('div', { class: 'mbn-layer' }, lines, [...nodes.values()], stations);"), "lines under the cards, stations over them");
        assert!(blocks.contains("let route = ZtLayout.threadPath(p1, p2, between, { half: 15, lane });"), "a line that skips layers takes a free corridor, a bundle its trunk");
        assert!(blocks.contains("d = ZtLayout.roundedPath(route.points, 9);"), "smooth bends");
        assert!(blocks.contains("for (const e of faults) if (!list.has(key(e))) list.set(key(e), { ...e, up: true });"), "the forward faults are always drawn");
        assert!(blocks.contains("stations.append(svg('circle', { cx: q.cx, cy: q.y, r: q.h < 40 ? 4.5 : 6, class: 'station' + state }));"), "a station on each card's upper edge");
        assert!(blocks.contains("hit.addEventListener('click', () => openBridge(flag));"), "clicking a line opens the two-block view");
        assert!(blocks.contains("showPairs(flag, x.from_block, x.to_block,"), "pointing at a line lists its Card pairs");
        assert!(blocks.contains("if (drawnFor !== b.id) draw(b.id);"), "pointing at a card draws its own lines");
        assert!(!blocks.contains("flagStrip"), "the cards on the map carry no flags: their lines show their Links");
        // Inside a block: nesting and flags.
        assert!(blocks.contains("class: 'mbn-tuck' + (pulled ? ' pulled' : '')"));
        assert!(blocks.contains("pulled ? null : h('span', { class: 'mbn-tuck-line' }"), "a tucked card shows its top strip");
        assert!(blocks.contains("const kids = allKidsOf(c);") && blocks.contains("cardFlags([c.address, ...kids])"), "the pulled-out Card carries its page flags");
        assert!(blocks.contains("const side = p.dir === 'out' ? 'left' : 'right';"), "left: the blocks it rests on; right: the blocks that rest on it");
        assert!(blocks.contains("h('ol', { class: 'mbn-proof', 'aria-label': 'Proof chain' }"), "a proof cascades under its result");
        assert!(blocks.contains("open.lead ? h('p', { class: 'mbk-lead' }, titleNodes(open.lead)) : null"), "the open block opens with its intuition");
        assert!(blocks.contains("node.style.setProperty('--tilt', `${ZtLayout.tilt(b.head)}deg`);"), "a card leans a little");
        assert!(blocks.contains("{ duration: 300, easing: 'ease-in-out' }"), "a moved card slides from where it stood");
        assert!(blocks.contains("layer.style.transform = `translateX(${place.offset}px) scale(${place.scale})`;"), "a wide tree scales as a whole");
        for key in ["'ArrowDown'", "'ArrowUp'", "'ArrowLeft'", "'ArrowRight'", "'Enter'", "'Escape'"] {
            assert!(blocks.contains(key), "the strip answers {key}");
        }
        assert!(APP_JS.contains("localStorage.getItem('zt-refers-edges') === 'on'"), "the Refers switch has its own key");
        assert!(blocks.contains("class: 'mbk-switch lens-toggle', 'aria-pressed': String(refersOn)"));
        assert!(blocks.contains("Unanchored: nothing in ${nameOf(b.id)} rests on an earlier block."), "an unanchored block carries its mark and fix");
        assert!(blocks.contains("if (bridgeOpen && (bridgeOpen.head !== model.head.address || !bridgeOpen.cards.includes(here))) bridgeOpen = null;"));
        assert!(APP_JS.contains("return { open, close, refreshPreview, hits: foundCards, get isOpen() { return isOpen; } };"));
        assert!(blocks.contains("(holdsHit(b) ? ' found' : '')"), "a search marks the blocks that hold a hit");
        // The two-block view: one row per Link, the two Cards side by side.
        let bridge = app_function("bridgeView");
        assert!(bridge.contains("threads.map(([li, ri]) => [cardEl(left[li]), cardEl(right[ri])])"), "each pair side by side in one row");
        assert!(bridge.contains("if (event.key === 'Escape' && document.body.contains(view))"), "Esc puts the blocks back");
        // The look.
        let cork = css_rule(".model-board.blocks, .mbk-bridge");
        assert!(cork.contains("var(--frame)") && cork.contains("var(--cork)") && cork.contains("var(--cork-grain)"), "a cork board in a frame: {cork}");
        assert!(css_rule(".mbn-lines .line").contains("var(--line-ink)"), "uniform muted lines");
        assert!(css_rule(".mbn-lines .tree .line").contains("stroke-width: 4"), "the main lines are bolder");
        assert!(css_rule(".mbn-lines .up .line").contains("var(--broken)"), "the forward fault is the one red line");
        assert!(css_rule(".mbn-stations .station.here").contains("var(--pointer)"), "the open block's station is the pointer's colour");
        assert!(css_rule(".mbn-flags.left .mbn-flag").contains("var(--flag-premise)"));
        assert!(css_rule(".mbn-flags.right .mbn-flag").contains("var(--flag-dependent)"));
        assert!(css_rule(".mbn-tuck").contains("margin-top: -9px"), "tucked cards overlap like a fanned cascade");
        assert!(css_rule(".mbn-tuck.pulled").contains("var(--card-shadow-lift)"), "the open Card is pulled out and lifted");
        for token in ["--cork:", "--cork-grain:", "--frame:", "--line-ink:", "--line-hot:", "--flag-premise:", "--flag-dependent:"] {
            assert_eq!(APP_CSS.matches(token).count(), 3, "{token} in the light block and both dark blocks");
        }
    }

    /// #203 (B5): on the Map, a Model Card's Links to its own parts draw no pointer thread (they are
    /// its table of contents), and the node where a part of the open model starts carries the
    /// part's name, drawn above it so the lens moves no Card.
    #[test]
    fn the_map_names_the_parts_of_a_model_and_leaves_out_its_table_of_contents() {
        let map = APP_JS;
        assert!(map.contains("const ownParts = card.model && card.model.head && card.model.head.address === card.address ? new Set((card.model.parts || []).map((p) => p.address)) : null;"));
        assert!(map.contains("card.outbound.filter((link) => !link.broken && !ownParts?.has(link.address))"));
        assert!(map.contains("if (partStarts.has(n.address)) el.dataset.part = partStarts.get(n.address);"));
        let label = css_rule(".node[data-part]::before");
        assert!(label.contains("content: attr(data-part)") && label.contains("position: absolute"), "{label}");
    }

    /// S16 (#158, S16-AC05; design 15.2): a default graph view draws no Term edge, the one switch
    /// draws them as their own edges, and neither state adds, removes or moves a Card or an
    /// ordinary edge. `A -> B` is a Term edge iff `A.term_use_targets` names `B`, inbound and
    /// outbound alike; a target also named with an announced relation keeps its ordinary edge.
    #[test]
    fn a_default_graph_view_leaves_term_edges_out_and_the_switch_draws_them_apart() {
        let Some(out) = layout_js(
            "(() => {
               const card = (address, parent, edge, links, kinds, terms) =>
                 ({ address, tree: address.split('/')[0], parent, edge, links, kinds, term_use_targets: terms });
               // 1/1 reaches 1/2 only with a Term use, rests on 1/3 and also uses its Term, refers to 1/4.
               const cards = [
                 card('1/0', null, 'root', [], {}, []),
                 card('1/1', '1/0', 'direct', ['1/2', '1/3', '1/4'], { '1/3': 'rests-on' }, ['1/2', '1/3']),
                 card('1/2', '1/1', 'direct', ['1/1'], {}, ['1/1']),
                 card('1/3', '1/2', 'direct', [], {}, []),
                 card('1/4', '1/3', 'direct', ['1/1'], { '1/1': 'illustrates' }, []),
                 card('1/5', '1/4', 'direct', [], {}, []),
               ];
               const by = new Map(cards.map((c) => [c.address, c]));
               const split = (at, on) => L.edgeSplit(by.get(at), on);
               const outline = L.outline(cards, '1/0');
               const edges = (on) => L.focusEdges((at) => by.get(at), '1/1', ['1/2', '1/3', '1/4'], ['1/2', '1/4'], on);
               const lensOf = (on) => L.focusLens(outline, '1/1', { links: edges(on).lens })
                 .nodes.map((n) => [n.address, n.x, n.y, n.w, n.h, n.role, n.lod]);
               // Two trees: 1/1 -> 2/1 is a Term use only, 1/4 -> 2/1 an ordinary Link.
               const sky = [
                 ...cards,
                 card('2/0', null, 'root', [], {}, []),
                 card('2/1', '2/0', 'direct', [], {}, []),
               ];
               sky[1] = { ...sky[1], links: [...sky[1].links, '2/1'], term_use_targets: [...sky[1].term_use_targets, '2/1'] };
               sky[4] = { ...sky[4], links: [...sky[4].links, '2/1'] };
               const plain = sky.map((c) => ({ ...c, term_use_targets: [] }));
               const ring = L.constellation(sky, []);
               const ringPlain = L.constellation(plain, []);
               return {
                 off: split('1/1', false), on: split('1/1', true),
                 older: L.edgeSplit({ links: ['1/2'], kinds: {} }, true),
                 odd: L.edgeSplit({ links: ['1/2'], kinds: { '1/2': 'term' }, term_use_targets: ['1/2'] }, false),
                 none: L.edgeSplit(undefined, true),
                 inbound: [L.isTermEdge(by.get('1/2'), '1/1'), L.isTermEdge(by.get('1/4'), '1/1'), L.isTermEdge(by.get('1/1'), '1/2')],
                 mapOff: edges(false), mapOn: edges(true),
                 lensSame: JSON.stringify(lensOf(false)) === JSON.stringify(lensOf(true)),
                 lensCards: lensOf(false).map((n) => n[0]),
                 bundles: ring.bundles, termBundles: ring.termBundles,
                 plainBundles: ringPlain.bundles, plainTermBundles: ringPlain.termBundles,
                 ringSame: JSON.stringify([...ring.pos]) === JSON.stringify([...ringPlain.pos]),
               };
             })()",
        ) else {
            eprintln!("node is not installed; the layout module was not run");
            return;
        };
        // Default: the Term-only target 1/2 has no edge; 1/3 keeps its ordinary edge, and so does
        // the plain reference 1/4.
        assert_eq!(out["off"], json!({ "links": ["1/3", "1/4"], "terms": [] }));
        // On: the Term edges come in as their own list, and the ordinary edges are the same.
        assert_eq!(out["on"], json!({ "links": ["1/3", "1/4"], "terms": ["1/2", "1/3"] }));
        // A summary without `term_use_targets` keeps every Link; a stray `term` kind or a missing
        // summary does not throw.
        assert_eq!(out["older"], json!({ "links": ["1/2"], "terms": [] }));
        assert_eq!(out["odd"], json!({ "links": ["1/2"], "terms": [] }));
        assert_eq!(out["none"], json!({ "links": [], "terms": [] }));
        // Inbound applies the same rule: 1/2 -> 1/1 is a Term edge, 1/4 -> 1/1 is not, 1/1 -> 1/2 is.
        assert_eq!(out["inbound"], json!([true, false, true]));
        // The Map: no Term arc by default, both directions with the switch on, the ordinary arcs
        // the same in both states.
        assert_eq!(out["mapOff"]["out"], json!(["1/3", "1/4"]));
        assert_eq!(out["mapOff"]["in"], json!(["1/4"]));
        assert_eq!(out["mapOff"]["termOut"], json!([]));
        assert_eq!(out["mapOff"]["termIn"], json!([]));
        assert_eq!(out["mapOn"]["out"], out["mapOff"]["out"]);
        assert_eq!(out["mapOn"]["in"], out["mapOff"]["in"]);
        assert_eq!(out["mapOn"]["termOut"], json!(["1/2", "1/3"]));
        assert_eq!(out["mapOn"]["termIn"], json!(["1/2"]));
        // The lens shows the same Cards in the same places whether the switch is on or off.
        assert_eq!(out["lensSame"], json!(true));
        for at in ["1/1", "1/2", "1/3", "1/4"] {
            assert!(out["lensCards"].as_array().unwrap().contains(&json!(at)), "{at} stays in the lens");
        }
        // The Constellation: the Term-only Link between the trees is bundled apart, the ordinary one
        // counts as before, and the ring does not move.
        assert_eq!(out["bundles"], json!([{ "a": "1", "b": "2", "count": 1 }]));
        assert_eq!(out["termBundles"], json!([{ "a": "1", "b": "2", "count": 1 }]));
        assert_eq!(out["plainBundles"], json!([{ "a": "1", "b": "2", "count": 2 }]));
        assert_eq!(out["plainTermBundles"], json!([]));
        assert_eq!(out["ringSame"], json!(true));
    }

    /// S16 (#158, S16-AC05): the page itself — one switch for the Map, the Table and the
    /// Constellation, off by default and kept in this browser, with a label, a title, a pressed
    /// state and a focus ring; Term edges drawn only behind it, dotted pencil with their own word
    /// and tip; the Model board and the reader untouched by it.
    #[test]
    fn the_front_end_draws_term_edges_only_behind_one_switch() {
        // One switch, a real button with its label and pressed state, in the stage bar.
        let button = &INDEX_HTML[INDEX_HTML.find("id=\"term-toggle\"").expect("the switch")..];
        let button = &button[..button.find("</button>").expect("end of the switch")];
        assert!(INDEX_HTML.contains("<button class=\"lens-toggle term-toggle\" id=\"term-toggle\" type=\"button\" aria-pressed=\"false\" hidden>"));
        assert!(button.contains("<span>Term uses</span>"));
        assert_eq!(INDEX_HTML.matches("id=\"term-toggle\"").count(), 1, "one switch for every view");
        let bar = &INDEX_HTML[INDEX_HTML.find("<div class=\"stage-bar\">").unwrap()..INDEX_HTML.find("<div class=\"viewport\"").unwrap()];
        assert!(bar.contains("id=\"term-toggle\""), "the switch sits in the view controls");
        // Off by default, kept like the other view options, shown in all three graph views.
        assert!(APP_JS.contains("termEdges: store.get('zt-term-edges') === '1',"));
        let set = app_function("setTermEdges");
        assert!(set.contains("store.set('zt-term-edges', on ? '1' : '0');") && set.contains("renderStage();"));
        let stage = app_function("renderStage");
        assert!(stage.contains("terms.hidden = !(inTree || onTableMode || state.mode === 'constellation');"));
        assert!(stage.contains("terms.setAttribute('aria-pressed', state.termEdges ? 'true' : 'false');"));
        assert!(stage.contains("terms.title = state.termEdges"));
        assert!(APP_JS.contains("$('#term-toggle').addEventListener('click', () => setTermEdges(!state.termEdges));"));
        // The Map draws Term arcs only from the switch's lists, and its lens does not follow the switch.
        assert!(APP_JS.contains("ZtLayout.focusEdges(summaryOf, focus, outbound, inbound, state.termEdges);"));
        assert!(APP_JS.contains("links: arcs.lens, expandAll: state.expandAll,"));
        assert!(APP_JS.contains("put('t' + address, view.focus, address, 'e-term out', { lane: 18 });"));
        assert!(APP_JS.contains("put('u' + address, address, view.focus, 'e-term in', { lane: 18 });"));
        assert!(APP_JS.contains("ZtLayout.edgeSplit(state.outline.card.get(hovered), state.termEdges);"));
        assert_eq!(APP_JS.matches("'e-term").count(), 3, "three Term arc kinds and no other");
        // The Table: threads from the same split, a Term thread named `term` with a dot for a tip.
        assert!(APP_JS.contains("const edgesOf = (address) => ZtLayout.edgeSplit(state.byAddress.get(address), state.termEdges);"));
        assert!(APP_JS.contains("const kind = term ? 'term' : (node.kinds && node.kinds[target]) || 'refers';"));
        assert!(APP_JS.contains("word.textContent = term ? 'term' : KINDS[kind].fwd;"));
        assert!(APP_JS.contains("`${card.at} uses the term ${target}`"));
        let related = app_function("relatedTo");
        assert!(related.contains("const split = edgesOf(address);"));
        assert!(related.contains("if (state.termEdges) for (const source of incomingTo(address, true)) related.add(source);"));
        // The Constellation: Term bundles and single Term lines only behind the switch.
        assert!(APP_JS.contains("if (state.termEdges) {\n        ctx.setLineDash([1.5 * px, 4 * px]);\n        for (const bundle of layout.termBundles) {")
            || APP_JS.contains("if (state.termEdges) {\r\n        ctx.setLineDash([1.5 * px, 4 * px]);\r\n        for (const bundle of layout.termBundles) {"));
        assert!(APP_JS.contains("const split = ZtLayout.edgeSplit(from, state.termEdges);"));
        // The Model board and the reader do not read the switch: Model semantics stay with it on.
        for name in ["modelBoard", "renderReader", "theoryBoard"] {
            let body = app_function(name);
            for word in ["termEdges", "edgesOf", "term_use_targets", "edgeSplit"] {
                assert!(!body.contains(word), "{name} reads `{word}`");
            }
        }
        // KINDS stays the announced kinds: a Term use is no relation kind.
        let kinds = &APP_JS[APP_JS.find("const KINDS = {").unwrap()..];
        let kinds = &kinds[..kinds.find("};").unwrap()];
        assert!(!kinds.contains("term"), "KINDS names no Term kind: {kinds}");
        // The style: dotted pencil in theme ink, not colour alone, with a focus ring on the switch.
        let arc = css_rule(".edges .e-term");
        assert!(arc.contains("stroke: var(--ink-soft)") && arc.contains("stroke-dasharray: .2 4.2") && !arc.contains('#'), "{arc}");
        let thread = css_rule(".thread.kind-term .line");
        assert!(thread.contains("stroke-dasharray: .2 4"), "{thread}");
        assert!(css_rule(".thread.hot.kind-term .line").contains("var(--ink-soft)"), "a hot Term thread stays pencil");
        assert!(css_rule(".term-toggle:focus-visible").contains("outline: 2px solid var(--accent)"));
    }

    #[test]
    fn the_front_end_names_every_relation_kind() {
        use crate::model::RelationKind;
        let kinds = &APP_JS[APP_JS.find("const KINDS = {").expect("KINDS")..];
        let kinds = &kinds[..kinds.find("};").expect("end of KINDS")];
        for kind in [
            RelationKind::RestsOn,
            RelationKind::Illustrates,
            RelationKind::Contrasts,
            RelationKind::Relaxes,
            RelationKind::Corresponds,
            RelationKind::Objects,
            RelationKind::Specializes,
            RelationKind::Refers,
        ] {
            let id = kind.id();
            assert!(
                kinds.contains(&format!("'{id}':")) || kinds.contains(&format!("\n    {id}:")),
                "app.js KINDS has no `{id}`"
            );
        }
    }

    #[test]
    fn each_css_animation_name_is_defined_once() {
        let mut seen = std::collections::BTreeSet::new();
        for rest in APP_CSS.split("@keyframes ").skip(1) {
            let name = rest.split_whitespace().next().unwrap_or_default();
            assert!(seen.insert(name), "@keyframes {name} is defined twice in app.css");
        }
    }

    // --- the optional Bridge report projection (S20, #112, design §10.3) ---

    /// Poll a projection until its run answers, as the page's next read would.
    fn wait_projection(projections: &Projections, selected: &str, at: &str, revision: &str) -> Projection {
        for _ in 0..300 {
            let projection = projections.read(selected, at, revision);
            if projection.status != "pending" {
                return projection;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("the Bridge projection never left pending");
    }

    /// S20-AC06, D309: every helper answer becomes a status the reader can show beside the
    /// ordinary term and model evidence; only a successful projection supplies candidates.
    #[test]
    fn a_bridge_projection_reports_every_helper_answer() {
        let hash = "sha256:abc";
        let status = |run| projection_from_run(run, hash);
        assert_eq!(status(HelperRun::Missing).status, "missing_helper");
        assert_eq!(status(HelperRun::Timeout).status, "timeout");
        assert_eq!(status(HelperRun::Failed("boom".into())).status, "failed");
        assert_eq!(status(HelperRun::Output("no projection here".into())).status, "invalid_report");
        assert_eq!(status(HelperRun::Output("{not json".into())).status, "invalid_report");
        let refused = status(HelperRun::Output(
            r#"{"ok":false,"step":"project","status":"invalid_report","errors":["invalid published report schema or fingerprint"]}"#.into(),
        ));
        assert_eq!(refused.status, "invalid_report");
        assert_eq!(refused.errors, vec!["invalid published report schema or fingerprint"]);
        assert_eq!(
            status(HelperRun::Output(r#"{"ok":false,"status":"failed","errors":["zt mcp failed"]}"#.into())).status,
            "failed",
            "an operational failure is not described as an invalid report"
        );
        // A successful status with no candidate is still a status, not an error.
        let stale = status(HelperRun::Output(
            r#"{"ok":true,"step":"project","status":"stale","report_id":"r-1","candidates":[],"stale":[{"proposal":"b001","why":"changed endpoint"}],"counts":{"at":1,"current":0}}"#.into(),
        ));
        assert_eq!(stale.status, "stale");
        assert!(stale.candidates.is_empty());
        assert_eq!(stale.report_id, "r-1");
        assert_eq!(
            status(HelperRun::Output(r#"{"ok":true,"status":"not_in_report","candidates":[]}"#.into())).status,
            "not_in_report"
        );
        let done = status(HelperRun::Output(
            r#"{"ok":true,"step":"project","status":"done","report_id":"r-1","candidates":[{"report":"r-1","proposal":"b003","target":"Old/1|a","relation":"contrasts"}],"counts":{"at":1,"current":1}}"#.into(),
        ));
        assert_eq!(done.status, "done");
        assert_eq!(done.candidates.len(), 1);
        assert_eq!(done.candidates[0].proposal, "b003");
        assert_eq!(done.candidates[0].target, "Old/1|a");
        assert_eq!(done.candidates[0].relation.as_deref(), Some("contrasts"));
        assert_eq!(done.counts["current"], json!(1));
        // A malformed candidate is a schema mismatch, never a silent suggestion.
        assert_eq!(
            status(HelperRun::Output(r#"{"ok":true,"status":"done","candidates":[{"proposal":"b001"}]}"#.into())).status,
            "invalid_report"
        );
        // The twenty-candidate bound holds at this seam too.
        let many: Vec<String> = (1..=25)
            .map(|i| format!(r#"{{"report":"r-1","proposal":"b{i:03}","target":"Old/{i}"}}"#))
            .collect();
        let bounded = status(HelperRun::Output(format!(
            r#"{{"ok":true,"status":"done","candidates":[{}]}}"#,
            many.join(",")
        )));
        assert_eq!(bounded.candidates.len(), BRIDGE_CANDIDATES_MAX);
    }

    /// S20-AC03, AC04: one fixed argument vector with the path as a single argument, one helper run
    /// per report content, archive revision, and Card, and a new report or revision reads again.
    #[test]
    fn the_bridge_projection_runs_once_per_report_revision_and_card() {
        let temp = tempfile::tempdir().expect("temp dir");
        let report = temp.path().join("odd & del; report.json");
        fs::write(&report, r#"{"schema":1,"report_id":"r-1"}"#).unwrap();
        let calls = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
        let seen = Arc::clone(&calls);
        let projections = Projections::new(
            PathBuf::from("zt-digest-test"),
            Duration::from_secs(5),
            Arc::new(move |program, args, _| {
                seen.lock().unwrap().push(
                    std::iter::once(program.display().to_string())
                        .chain(args.iter().cloned())
                        .collect(),
                );
                HelperRun::Output(
                    r#"{"ok":true,"step":"project","status":"done","report_id":"r-1","candidates":[{"report":"r-1","proposal":"b001","target":"Old/1|a","relation":"contrasts"}],"counts":{"at":1,"current":1}}"#
                        .into(),
                )
            }),
        );
        let selected = report.display().to_string();
        // The first read starts the run and answers pending: the reader keeps its Card and its
        // ordinary term and model evidence while the helper works.
        assert_eq!(projections.read(&selected, "0/1", "revision-1").status, "pending");
        let ready = wait_projection(&projections, &selected, "0/1", "revision-1");
        assert_eq!(ready.status, "done");
        assert_eq!(ready.candidates[0].target, "Old/1|a");
        assert_eq!(calls.lock().unwrap().len(), 1);
        // The same read is answered from memory: no helper per repaint or hover.
        let reused = projections.read(&selected, "0/1", "revision-1");
        assert_eq!(reused.status, "done");
        assert!(reused.cached, "a repeated read is answered from memory");
        assert_eq!(calls.lock().unwrap().len(), 1);
        // The exact fixed argument vector, with the whole path in one argument.
        assert_eq!(
            calls.lock().unwrap()[0],
            vec!["zt-digest-test", "bridge", "-Step", "project", "-Report", &selected, "-At", "0/1"]
        );
        assert!(
            calls.lock().unwrap()[0].iter().any(|arg| arg == &selected),
            "the path is one argument, never part of a command line"
        );
        // A changed archive revision invalidates the endpoint evidence: the next read revalidates.
        assert_eq!(projections.read(&selected, "0/1", "revision-2").status, "pending");
        assert_eq!(wait_projection(&projections, &selected, "0/1", "revision-2").status, "done");
        assert_eq!(calls.lock().unwrap().len(), 2);
        // A changed report file is a different report.
        fs::write(&report, r#"{"schema":1,"report_id":"r-2"}"#).unwrap();
        assert_eq!(projections.read(&selected, "0/1", "revision-2").status, "pending");
        assert_eq!(wait_projection(&projections, &selected, "0/1", "revision-2").status, "done");
        assert_eq!(calls.lock().unwrap().len(), 3);
    }

    /// S20-AC01, AC06: no folder is scanned and no guessed report is read; a path that names no
    /// readable file costs no helper run.
    #[test]
    fn a_bridge_projection_without_a_readable_report_starts_no_helper() {
        let temp = tempfile::tempdir().expect("temp dir");
        let calls = Arc::new(Mutex::new(0usize));
        let seen = Arc::clone(&calls);
        let projections = Projections::new(
            PathBuf::from("zt-digest-test"),
            Duration::from_secs(5),
            Arc::new(move |_, _, _| {
                *seen.lock().unwrap() += 1;
                HelperRun::Missing
            }),
        );
        let missing = temp.path().join("missing.json").display().to_string();
        let folder = temp.path().display().to_string();
        for selected in ["", "relative/proposals.json", &missing, &folder] {
            let projection = projections.read(selected, "0/1", "revision-1");
            assert_eq!(projection.status, "missing_report", "{selected}");
            assert!(projection.candidates.is_empty());
        }
        assert_eq!(*calls.lock().unwrap(), 0, "an unreadable report starts no helper");
    }

    /// S20-AC03, D260: a helper past its lifetime is cancelled instead of holding the reader.
    #[test]
    fn a_bridge_helper_past_its_lifetime_is_cancelled() {
        #[cfg(windows)]
        let (program, args) = ("cmd.exe", vec!["/c".to_string(), "ping -n 30 127.0.0.1 >nul".to_string()]);
        #[cfg(not(windows))]
        let (program, args) = ("/bin/sh", vec!["-c".to_string(), "sleep 30".to_string()]);
        let started = Instant::now();
        let run = run_helper(Path::new(program), &args, Duration::from_millis(300));
        assert!(matches!(run, HelperRun::Timeout), "a stuck helper is cancelled");
        assert!(
            started.elapsed() < Duration::from_secs(8),
            "the cancelled helper returns at its deadline"
        );
    }

    /// S16 (#116, D232, D233): a question is trimmed and bounded by the question path's own 512
    /// characters, counted as characters rather than UTF-16 units, and the kept Spread's display
    /// name is cut to the schema's 80 characters while the whole question stays in `question`.
    #[test]
    fn the_ask_question_is_trimmed_and_bounded_and_only_the_name_is_cut() {
        let Some(out) = ask_js(
            "{\
               plain: ZtAsk.askQuestion('  为什么学习  '),\
               blank: ZtAsk.askQuestion('   '),\
               missing: ZtAsk.askQuestion(undefined),\
               longest: ZtAsk.askQuestion('学'.repeat(512)),\
               too_long: ZtAsk.askQuestion('学'.repeat(513)),\
               name: ZtAsk.askName('为什么学习可能造成多重均衡？'.repeat(9)),\
               emoji: Array.from(ZtAsk.askName('😀'.repeat(100))).length,\
               emoji_units: ZtAsk.askName('😀'.repeat(100)).length\
             }",
        ) else {
            eprintln!("node is not installed; the ask module was not run");
            return;
        };
        assert_eq!(out["plain"]["ok"], json!(true), "{out}");
        assert_eq!(out["plain"]["question"], json!("为什么学习"));
        assert_eq!(out["plain"]["name"], json!("为什么学习"));
        assert_eq!(out["blank"]["ok"], json!(false), "{out}");
        assert!(
            out["blank"]["error"]
                .as_str()
                .is_some_and(|error| error.contains("nonblank")),
            "{out}"
        );
        assert_eq!(out["missing"]["ok"], json!(false), "{out}");
        assert_eq!(out["longest"]["ok"], json!(true), "{out}");
        let longest = out["longest"]["question"].as_str().expect("question");
        assert_eq!(longest.chars().count(), 512);
        assert_eq!(out["too_long"]["ok"], json!(false), "{out}");
        assert!(
            out["too_long"]["error"]
                .as_str()
                .is_some_and(|error| error.contains("512")),
            "{out}"
        );
        assert_eq!(out["name"].as_str().expect("name").chars().count(), 80);
        assert_eq!(out["emoji"], json!(80), "the cut counts characters, not UTF-16 units");
        assert_eq!(out["emoji_units"], json!(160), "{out}");
    }

    /// S16 (#116, D232, D234): an answered question becomes a temporary Table — the proposed Cards
    /// at their suggested places, each with the reason it was chosen and the fingerprint the Keep
    /// check uses — and a second question decks a different Table. Nothing here is a saved Spread.
    #[test]
    fn a_proposal_becomes_a_temporary_table_with_its_reasons() {
        let question = "为什么学习可能造成多重均衡？".repeat(9);
        let proposal = json!({
            "question": question.clone(),
            "held": "bookA/1",
            "sparse": false,
            "truncated": true,
            "matched_terms": ["多重均衡"],
            "ambiguous_terms": ["学习"],
            "spread": {
                "name": question.chars().take(80).collect::<String>(),
                "question": question.clone(),
                "cards": [
                    { "at": "bookA/1", "x": 0, "y": 0 },
                    { "at": "bookB/1", "x": 266, "y": 0 },
                ],
            },
            "cards": [
                {
                    "at": "bookA/1",
                    "title": "多重均衡的陈述",
                    "reason": "States the accepted term 多重均衡.",
                    "authored_fingerprint": "aa",
                },
                {
                    "at": "bookB/1",
                    "title": "策略互补",
                    "reason": "Reached in 1 semantic step(s) from the entry Card for 多重均衡.",
                    "authored_fingerprint": "bb",
                },
            ],
        });
        let other = json!({
            "question": "策略互补说明了什么？",
            "held": Value::Null,
            "spread": { "name": "策略互补说明了什么？", "question": "策略互补说明了什么？", "cards": [] },
            "cards": [],
        });
        let Some(out) = ask_js(&format!(
            "({{ preview: ZtAsk.askPreview({proposal}), other: ZtAsk.askPreview({other}) }})"
        )) else {
            eprintln!("node is not installed; the ask module was not run");
            return;
        };
        let preview = &out["preview"];
        assert_eq!(preview["question"], json!(question));
        assert_eq!(
            preview["name"].as_str().expect("name").chars().count(),
            80,
            "the display name is cut; the question is not: {preview}"
        );
        assert_eq!(preview["held"], json!("bookA/1"));
        assert_eq!(preview["cards"][0]["at"], json!("bookA/1"));
        assert_eq!(preview["cards"][0]["x"].as_f64(), Some(0.0));
        assert_eq!(preview["cards"][1]["x"].as_f64(), Some(266.0));
        assert_eq!(
            preview["cards"][1]["reason"],
            json!("Reached in 1 semantic step(s) from the entry Card for 多重均衡.")
        );
        assert_eq!(preview["cards"][1]["fingerprint"], json!("bb"));
        assert_eq!(preview["cards"][1]["title"], json!("策略互补"));
        assert_eq!(preview["sparse"], json!(false));
        assert_eq!(preview["truncated"], json!(true));
        assert_eq!(preview["matched_terms"], json!(["多重均衡"]));
        assert_eq!(preview["ambiguous_terms"], json!(["学习"]));
        assert_eq!(
            preview["id"], json!(format!("ask:{question}")),
            "the Table is decked for this question"
        );
        assert_ne!(preview["id"], out["other"]["id"], "another question decks another Table");
        assert_eq!(out["other"]["cards"], json!([]), "zero cards is a valid answer");
        assert_eq!(out["other"]["held"], Value::Null);
    }

    /// S16 (#116, D232): the reason of one proposed Card is readable by address, and an address the
    /// question did not propose has none.
    #[test]
    fn the_temporary_table_names_why_each_proposed_card_is_there() {
        let proposal = json!({
            "question": "多重均衡",
            "held": "bookA/1",
            "spread": { "name": "多重均衡", "question": "多重均衡", "cards": [
                { "at": "bookA/1", "x": 0, "y": 0 },
                { "at": "bookB/1", "x": 10, "y": 0 },
            ] },
            "cards": [
                { "at": "bookA/1", "title": "甲", "reason": "States the accepted term 多重均衡.", "authored_fingerprint": "aa" },
            ],
        });
        let Some(out) = ask_js(&format!(
            "(() => {{ const p = ZtAsk.askPreview({proposal}); \
               return {{ held: ZtAsk.askReason(p, 'bookA/1'), plain: ZtAsk.askReason(p, 'bookB/1'), \
                         unknown: ZtAsk.askReason(p, '9/9') }}; }})()"
        )) else {
            eprintln!("node is not installed; the ask module was not run");
            return;
        };
        assert_eq!(out["held"], json!("States the accepted term 多重均衡."));
        assert_eq!(out["plain"], json!(""), "a Card with no explanation is not given one");
        assert_eq!(out["unknown"], json!(""));
    }

    /// S16 (#116, D232, D233, D282): Keep writes one ordinary named Spread into the Spread document
    /// through the existing save shape: the earlier Spreads stay exactly as they were (questions
    /// included), the new one carries its id, cut name, whole question and positions — and none of
    /// the transient explanation or fingerprint — and the kept document is a new value, never a
    /// mutation of the document the page holds.
    #[test]
    fn keeping_a_proposal_adds_one_ordinary_spread_and_leaves_the_others_as_they_were() {
        let doc = json!({
            "current": "old",
            "spreads": [
                { "id": "old", "name": "Work", "cards": [{ "at": "1/1", "x": 0, "y": 0 }] },
                { "id": "asked", "name": "上一个问题", "question": "上一个问题",
                  "cards": [{ "at": "2/1", "x": 10, "y": 10 }] },
            ],
        });
        let question = "为什么学习可能造成多重均衡？".repeat(9);
        let proposal = json!({
            "question": question.clone(),
            "held": "bookA/1",
            "spread": {
                "name": question.chars().take(80).collect::<String>(),
                "question": question.clone(),
                "cards": [
                    { "at": "bookA/1", "x": 0, "y": 0 },
                    { "at": "bookB/1", "x": 266.4, "y": -1 },
                ],
            },
            "cards": [
                { "at": "bookA/1", "title": "甲", "reason": "States the accepted term.", "authored_fingerprint": "aa" },
                { "at": "bookB/1", "title": "乙", "reason": "One step from it.", "authored_fingerprint": "bb" },
            ],
        });
        let Some(out) = ask_js(&format!(
            "(() => {{ const doc = {doc}; const p = ZtAsk.askPreview({proposal}); \
               const kept = ZtAsk.askKeep(doc, p, 'kept-1'); \
               return {{ kept, doc, plain: ZtAsk.askKeep(doc, {{ name: 'Q', question: '', cards: p.cards }}, 'kept-2') }}; }})()"
        )) else {
            eprintln!("node is not installed; the ask module was not run");
            return;
        };
        let kept = &out["kept"];
        assert_eq!(kept["current"], json!("kept-1"), "{kept}");
        assert_eq!(kept["spreads"].as_array().expect("spreads").len(), 3);
        assert_eq!(kept["spreads"][0], doc_spread(&out["doc"], 0), "an earlier Spread is untouched");
        assert_eq!(kept["spreads"][1], doc_spread(&out["doc"], 1), "a kept question is not lost");
        let spread = &kept["spreads"][2];
        assert_eq!(spread["id"], json!("kept-1"));
        assert_eq!(spread["name"].as_str().expect("name").chars().count(), 80);
        assert_eq!(spread["question"], json!(question));
        assert_eq!(
            spread["cards"],
            json!([
                { "at": "bookA/1", "x": 0, "y": 0 },
                { "at": "bookB/1", "x": 266.4, "y": -1 },
            ]),
            "only the Spread schema's own fields are saved"
        );
        assert!(spread.get("reason").is_none() && spread["cards"][0].get("fingerprint").is_none());
        // The document the page held is unchanged: Keep builds a new one.
        assert_eq!(out["doc"]["current"], json!("old"));
        assert_eq!(out["doc"]["spreads"].as_array().expect("spreads").len(), 2);
        assert_eq!(out["doc"]["spreads"][1]["question"], json!("上一个问题"));
        assert!(
            out["plain"]["spreads"][2].get("question").is_none(),
            "a Spread without a question stores no question: {}",
            out["plain"]
        );
    }

    fn doc_spread(doc: &Value, index: usize) -> Value {
        doc["spreads"][index].clone()
    }

    /// S16 (#116, D234): before Keep, every proposed endpoint is re-read and its authored
    /// fingerprint compared with the one the answer captured. An unchanged Card is unchanged, a
    /// changed one is named with both titles, a vanished one is missing, and a new occupant of an
    /// old address is a change — never silently the Card the question selected. A proposal that
    /// captured no fingerprint cannot be trusted either.
    #[test]
    fn a_changed_or_missing_endpoint_is_named_before_keep() {
        let proposal = json!({
            "question": "多重均衡",
            "held": "bookA/1",
            "spread": { "name": "多重均衡", "question": "多重均衡", "cards": [
                { "at": "bookA/1", "x": 0, "y": 0 },
                { "at": "bookB/1", "x": 10, "y": 0 },
            ] },
            "cards": [
                { "at": "bookA/1", "title": "多重均衡的陈述", "reason": "States it.", "authored_fingerprint": "aa" },
                { "at": "bookB/1", "title": "策略互补", "reason": "One step.", "authored_fingerprint": "bb" },
            ],
        });
        let Some(out) = ask_js(&format!(
            "(() => {{ const p = ZtAsk.askPreview({proposal}); const a = {{ authored_fingerprint: 'aa', title: '多重均衡的陈述' }}; \
               return {{\
                 same: ZtAsk.askChanged(p, {{ 'bookA/1': a, 'bookB/1': {{ authored_fingerprint: 'bb', title: '策略互补' }} }}),\
                 edited: ZtAsk.askChanged(p, {{ 'bookA/1': a, 'bookB/1': {{ authored_fingerprint: 'cc', title: '策略互补（改）' }} }}),\
                 gone: ZtAsk.askChanged(p, {{ 'bookA/1': a }}),\
                 occupant: ZtAsk.askChanged(p, {{ 'bookA/1': a, 'bookB/1': {{ authored_fingerprint: 'dd', title: '现在占着这个地址的卡' }} }}),\
                 untyped: ZtAsk.askChanged({{ cards: [{{ at: 'bookB/1', title: '策略互补', fingerprint: '' }}] }}, {{ 'bookB/1': {{ authored_fingerprint: 'bb', title: '策略互补' }} }}),\
                 trimmed: ZtAsk.askWithout(p, ['bookB/1'])\
               }}; }})()"
        )) else {
            eprintln!("node is not installed; the ask module was not run");
            return;
        };
        assert_eq!(out["same"]["changed"], json!([]), "{}", out["same"]);
        assert_eq!(out["same"]["missing"], json!([]), "{}", out["same"]);
        assert_eq!(out["same"]["unchanged"], json!(["bookA/1", "bookB/1"]));
        assert_eq!(
            out["edited"]["changed"],
            json!([{ "at": "bookB/1", "then": "策略互补", "now": "策略互补（改）" }]),
            "{}",
            out["edited"]
        );
        assert_eq!(out["edited"]["unchanged"], json!(["bookA/1"]));
        assert_eq!(
            out["gone"]["missing"],
            json!([{ "at": "bookB/1", "then": "策略互补" }]),
            "{}",
            out["gone"]
        );
        assert_eq!(
            out["occupant"]["changed"][0]["now"],
            json!("现在占着这个地址的卡"),
            "a new occupant is a change, not the previously selected Card: {}",
            out["occupant"]
        );
        assert_eq!(out["occupant"]["unchanged"], json!(["bookA/1"]));
        assert_eq!(
            out["untyped"]["changed"][0]["at"],
            json!("bookB/1"),
            "a proposal with no fingerprint is never trusted silently: {}",
            out["untyped"]
        );
        // Keep saves only what is left, and the question and held Card stay with the Table.
        assert_eq!(out["trimmed"]["cards"].as_array().expect("cards").len(), 1);
        assert_eq!(out["trimmed"]["cards"][0]["at"], json!("bookA/1"));
        assert_eq!(out["trimmed"]["question"], json!("多重均衡"));
        assert_eq!(out["trimmed"]["held"], json!("bookA/1"));
    }

    /// S16 (#116, D232, D234; S16-AC01, S16-AC04, S16-AC06, S16-AC07): the shipped page offers the
    /// `ask` command, decks the answer on the temporary Table with its reasons, keeps it through the
    /// one existing Spread save path, cancels back to the previous Table, re-reads every endpoint
    /// before Keep, and guards the keys and the Table gestures while a proposal lies there. A
    /// proposal is never written: the temporary Table's changes return before the save.
    #[test]
    fn the_front_end_asks_the_box_and_keeps_only_on_the_readers_choice() {
        assert!(
            APP_JS.contains("['ask [<question>]'"),
            "the command bar offers ask: {APP_JS}"
        );
        assert!(APP_JS.contains("case 'ask': return askBox(rest.join(' '));"));
        assert!(APP_JS.contains("api('ask', { question: checked.question })"));
        assert_eq!(
            APP_JS.matches("api('spreads', body)").count(),
            1,
            "Keep and Table edits share one save route"
        );
        assert!(APP_JS.contains("const body = { base: sentBase, doc: sent };"));
        assert!(APP_JS.contains("return self.flush();"), "Keep saves immediately");
        assert!(
            !APP_JS.contains("api('spreads/") && !APP_JS.contains("api('spread'"),
            "no second write route was added for keeping"
        );
        let ask = APP_JS.find("api('ask', { question: checked.question })").expect("ask call");
        let begin = APP_JS.find("spreads.begin(ZtAsk.askPreview(proposal));").expect("begin");
        assert!(ask < begin, "a proposal is decked only after the box answered");
        assert!(
            APP_JS.contains("the question could not be answered"),
            "a failed question says so"
        );
        assert!(
            APP_JS.contains("if (preview) { renderTableCount(); return; }"),
            "a temporary Table's changes are never saved"
        );
        assert!(
            APP_JS.contains("spreads.previewing() ? spreads.held() : state.pointer"),
            "the answer's held Card is squared up and lifted on the temporary Table"
        );
        assert!(APP_JS.contains("el.classList.toggle('proposed', proposed);"));
        assert!(APP_JS.contains("const why = proposed ? ZtAsk.askReason(spreads.now(), card.at) : '';"));
        assert!(APP_JS.contains("async function keepAskSpread()"));
        assert!(
            APP_JS.contains("fresh[card.at] = await api('card?at=' + enc(card.at));"),
            "Keep re-reads each proposed endpoint"
        );
        let changed = APP_JS
            .find("const changed = ZtAsk.askChanged(preview, fresh);")
            .expect("the endpoint check");
        let kept = APP_JS
            .find("const kept = ZtAsk.askKeep(spreads.doc, keep, spreads.newId());")
            .expect("the kept document");
        assert!(changed < kept, "the recheck runs before Keep writes");
        assert!(APP_JS.contains("if (!(await askChangedDialog(changed))) return;"));
        assert!(APP_JS.contains(
            "keep = ZtAsk.askWithout(preview, changed.missing.map((card) => card.at));"
        ));
        // The changed-set dialog belongs to the keyboard too: Esc is the way back, never Keep, and
        // the dialog consumes it so the page's own Esc does not also fire.
        assert!(APP_JS.contains("// Esc is the way back, as in every other dialog: it never keeps anything."));
        assert!(APP_JS.contains("if (event.key !== 'Escape') return;"));
        assert!(
            APP_JS.contains("if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); resolve(null); }"),
            "the Ask dialog consumes its own Escape"
        );
        assert_eq!(
            APP_JS.matches("finish(true)").count(),
            1,
            "only the Keep button keeps from the changed-set dialog"
        );
        assert_eq!(
            APP_JS.matches("finish(false)").count(),
            2,
            "Esc and Back both go back, never Keep"
        );
        assert!(APP_JS.contains("await spreads.adopt(kept);"));
        assert!(APP_JS.contains("function cancelAskSpread()"));
        assert!(
            APP_JS.contains("the proposal is gone; the previous Spread is back on the Table"),
            "Cancel says the previous Table is back"
        );
        // The Table's own gestures do not change a proposal's set, and filing waits for Keep.
        for guard in [
            "the proposal is a temporary Table: Keep or Cancel it to change the Spread",
            "the Table holds a question’s proposal: Keep or Cancel it before changing the Spread",
            "the Table holds a question’s proposal: Keep or Cancel it before laying other cards",
            "a question’s proposal is not a saved Spread yet: Keep it, then file it as a card",
        ] {
            assert!(APP_JS.contains(guard), "the page guards the preview: {guard}");
        }
        // The keys belong to the page until the reader answers: y keeps, Esc cancels, and both are
        // behind the same input/desk guard as every other page key.
        assert!(APP_JS.contains(
            "case 'y': return spreads.previewing() ? run(keepAskSpread) : undefined;"
        ));
        assert!(APP_JS.contains(
            "spreads.previewing() ? cancelAskSpread() : pullout.node ? dropBack() : openRail(false)"
        ));
        let keys = &APP_JS[APP_JS.find("function installKeys()").expect("installKeys")..];
        assert!(
            keys.find("if (state.editing || finder.isOpen) return;")
                < keys.find("case 'y':"),
            "the ask keys never fire while a dialog or the search tray owns the keyboard"
        );
        assert!(
            keys.find("if (isTyping(event.target) || event.ctrlKey") < keys.find("case 'y':"),
            "the ask keys never fire inside an input"
        );
        // The page loads the module, and the bar is an element of the stage row, not a dialog over
        // the Cards: while it shows, the title and the Table's tools stand down.
        assert!(INDEX_HTML.contains("<script src=\"/ask.js\" defer></script>"));
        for id in ["ask-bar", "ask-q", "ask-terms", "ask-note", "ask-keep", "ask-cancel", "ask-open"] {
            assert!(
                INDEX_HTML.contains(&format!("id=\"{id}\"")),
                "the page carries #{id}"
            );
        }
        assert!(INDEX_HTML.contains("Ask the box"));
        let stage_bar = INDEX_HTML.find("class=\"stage-bar\"").expect("stage bar");
        let bar = INDEX_HTML.find("id=\"ask-bar\"").expect("ask bar");
        let viewport = INDEX_HTML.find("id=\"viewport\"").expect("viewport");
        assert!(
            stage_bar < bar && bar < viewport,
            "the ask bar sits in the stage row, not over the Cards"
        );
        for line in [
            "const previewing = spreads.previewing();",
            "$('#stage-title').hidden = onTableMode && previewing;",
            "$('#table-tools').hidden = !onTableMode || previewing;",
        ] {
            assert!(
                APP_JS.contains(line),
                "the title and the Table's tools stand down for the bar: {line}"
            );
        }
        // Light and dark: the bar and the reasons take their ink from the page's theme variables,
        // so both themes get the same bar; Keep and Cancel are ordinary buttons, which draw the
        // page's own focus ring.
        for rule in [".ask-bar {", ".tcard.proposed {", ".tcard .why {", ".ask-changed {"] {
            assert!(APP_CSS.contains(rule), "the stylesheet has {rule}");
        }
        let start = APP_CSS.find(".ask-bar {").expect("ask-bar rule");
        let block = &APP_CSS[start..start + APP_CSS[start..].find("\n}").expect("rule end")];
        assert!(
            !block.contains('#') && block.contains("var(--"),
            "the bar is painted from the theme, not a fixed colour: {block}"
        );
        assert!(APP_CSS.contains(
            ":focus-visible { outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent)"
        ));
        assert!(
            APP_CSS.contains(".tcard.proposed .put-back { display: none; }"),
            "a proposed Card cannot be put back before Keep or Cancel"
        );
        let why = APP_CSS.find(".tcard .why {").expect("the reason band");
        let why = &APP_CSS[why..why + APP_CSS[why..].find("\n}").expect("rule end")];
        assert!(
            why.contains("position: absolute") && why.contains("background:") && why.contains("var(--paper)"),
            "the reason is its own legible band over the ruled paper: {why}"
        );
    }

    /// S17 (#118, S17-AC01, S17-AC04, S17-AC05, S17-AC06): the shipped page files a kept Ask Spread
    /// as one agent Hub Card draft through the existing composer — `fileSpread` reads the plan, the
    /// desk states the agent Workspace and the Hub type, the placement controls choose the level and
    /// the destination, the hub precheck gates Save, and the one existing create (or guarded edit)
    /// route writes the Card. Filing itself writes nothing, and Cancel writes nothing.
    #[test]
    fn the_front_end_files_a_kept_spread_as_an_agent_hub_draft() {
        // The routes exist and read through the cached Snapshot, like `/api/ask`.
        assert!(GUI_RS.contains("(Method::Post, \"/api/hub/draft\") => self.hub_draft(body),"));
        assert!(GUI_RS.contains("(Method::Post, \"/api/hub/check\") => self.hub_check(body),"));
        assert!(GUI_RS.contains("crate::hub::draft(&snapshot, body)"));
        assert!(GUI_RS.contains("crate::hub::precheck(&snapshot, body)"));
        // `fileSpread` branches on the Spread's kept question and opens the plan, unchanged for the
        // Spreads that were never a question.
        assert!(APP_JS.contains("if (spread && spread.question) return fileAskSpread(spread, cards);"));
        assert!(APP_JS.contains("async function fileAskSpread(spread, cards)"));
        assert!(
            APP_JS.contains("plan = await api('hub/draft', { cards: addresses, question: spread.question, title: spread.name, reasons });"),
            "the page asks for the plan, and passes the reasons the answer gave"
        );
        assert!(
            APP_JS.contains("const proposal = await api('ask', { question });"),
            "a Spread kept in an earlier session reads its own question again for its reasons"
        );
        assert!(
            APP_JS.contains("if (wanted.has(card.at) && card.reason) reasons[card.at] = card.reason;"),
            "only the reasons of the Spread's own Cards are used"
        );
        // The desk states the agent Workspace and the Hub type, whatever the cabinet shows, and the
        // one create route writes a side successor at the chosen level.
        assert!(APP_JS.contains("heading: `Hub draft · ${spread.name || 'Spread'} · agent workspace`"));
        assert!(APP_JS.contains("cardType: 'hub',"));
        assert!(APP_JS.contains("h('span', { class: 'hub-ws', text: 'agent workspace'"));
        assert!(APP_JS.contains(
            "api('create', { kind: 'side', at: placement.at, text, type: 'hub', level: placement.level })"
        ));
        assert!(APP_JS.contains(
            "api('edit', { at: placement.at, text, base: placement.base })"
        ));
        assert!(
            APP_JS.contains("if (!placement || !placement.at) throw new Error('choose where the hub is filed first');"),
            "no placement is no Save"
        );
        // The placement controls: the level select and the destination select, filled from the
        // plan's legal choices, a rewrite never offered a second hub.
        assert!(APP_JS.contains("'aria-label': 'Hub level'"));
        assert!(APP_JS.contains("'aria-label': 'Destination of the hub draft'"));
        assert!(
            APP_JS.contains("const hubOptions = !hub ? [] : hub.destination && hub.destination.how === 'edit'")
                && APP_JS.contains("? [hub.destination]")
                && APP_JS.contains(": (hub.choices || []).filter((choice) => choice.how === 'side');"),
            "a rewrite goes back to the one hub it was drafted from, and a new draft to a create"
        );
        assert!(APP_JS.contains("const fillDestinations = (keepEmpty = false) => {"));
        assert!(
            APP_JS.contains("{ value: '', text: '— where is it filed? —' }"),
            "a plan with no destination asks for one inside the editor"
        );
        // The hub precheck runs with every edit and gates Save.
        assert!(APP_JS.contains("hubCheck = await hub.check(text.value, hubPlaced.level, hubPlaced.how, hubPlaced.at);"));
        assert!(APP_JS.contains("await hubPrecheck();"), "every edit rechecks the draft");
        assert!(APP_JS.contains("saveBtn.disabled = saving || pendingUploads > 0 || (hub && !hubCheck?.ok);"));
        assert!(APP_JS.contains("if (hub && !(hubCheck && hubCheck.ok)) {"));
        assert!(APP_JS.contains("the hub precheck must pass before Save; fix the named faults"));
        assert!(APP_JS.contains("h('div', { class: 'hub-fault', dataset: { fault: fault.fault } }"));
        // Cancel and an empty plan write nothing: the Save is the one write, behind `if (!address)`.
        assert!(APP_JS.contains("if (!address) return;"), "Cancel returns without writing");
        assert!(APP_JS.contains("await afterChange(address, `filed the hub draft as ${address}`);"));
        assert!(
            !APP_JS.contains("api('hub/draft', { cards: addresses, question: spread.question, title: spread.name, reasons }).then"),
            "the plan's answer is checked before the desk opens"
        );
        // The plan and the precheck are read-only: no write route is added for them.
        for route in ["api('hub/create'", "api('hub/save'", "api('hub/file'"] {
            assert!(!APP_JS.contains(route), "no second composer or write route: {route}");
        }
        // The placement bar and the fault panel are painted from the theme's own variables.
        for rule in [".hub-bar {", ".hub-ws {", ".hub-level, .hub-dest {", ".hub-fault {", ".hub-ok {"] {
            assert!(APP_CSS.contains(rule), "the stylesheet has {rule}");
        }
        let start = APP_CSS.find(".hub-bar {").expect("hub-bar rule");
        let block = &APP_CSS[start..start + APP_CSS[start..].find("\n}").expect("rule end")];
        assert!(
            !block.contains('#') && block.contains("var(--"),
            "the hub bar is painted from the theme: {block}"
        );
        // The desk's own rules are one composer: the reply, create, and insert paths still use it.
        assert_eq!(
            APP_JS.matches("function openEditor(").count(),
            1,
            "one writing desk serves every composer"
        );
    }

    /// S24 (#120, S24-AC05 check 4): the one writing desk serves Edit, a new Card, Insert and Reply
    /// as well as the hub draft, and only the hub draft has a placement (`hubPlaced` is null for
    /// every other desk). A statement the desk runs as it opens may read the placement only under
    /// `if (hub)`; any other read sits inside a handler or helper that only the hub draft's own
    /// controls call. The browser pass found `if (hubPlaced.at)` at the desk's top level, which
    /// threw on every non-hub desk (Reply and Edit showed "Cannot read properties of null").
    #[test]
    fn every_desk_but_the_hub_draft_opens_without_reading_a_hub_placement() {
        // A Windows checkout may hold the page with CRLF line ends; the desk is read line by line.
        let page = APP_JS.replace("\r\n", "\n");
        let start = page.find("function openEditor(").expect("the writing desk");
        let body = &page[start..];
        let body = &body[..body.find("\n  }\n").expect("the end of openEditor")];
        // The desk's own top level is the Promise body, six spaces in.
        for line in body.lines().filter(|line| line.contains("hubPlaced.")) {
            let indent = line.len() - line.trim_start().len();
            if indent != 6 {
                continue;
            }
            let code = line.trim_start();
            assert!(
                code.starts_with("if (hub) ") || code.contains("=> "),
                "a desk statement reads the hub placement without the hub guard: {code}"
            );
        }
        assert!(
            !page.contains("      if (hubPlaced.at) fillDestinations();"),
            "the unguarded destination fill is gone"
        );
        assert!(page.contains(
            "      if (hub) {\n        hubLevelPick.value = hubPlaced.level;\n        fillDestinations(!hubPlaced.at);\n      }"
        ));
    }

    /// S24 (#120, S24-AC05 check 2; CONTEXT "Spread"): a Spread kept from a question shows that
    /// whole question on the Table, not only its cut display name. The question lies on the Table
    /// plane as a slip at the head of the cards — above their top row, so it covers no card and
    /// moves with them — painted faint and without card stock so the held Card keeps the eye; a long
    /// question folds to three lines and the slip unfolds it. A proposal names its question in the
    /// ask bar, so the slip stands down while one lies on the Table, and fitting the view takes the
    /// slip in with the cards.
    #[test]
    fn a_spread_kept_from_a_question_shows_the_whole_question_on_the_table() {
        let plane = INDEX_HTML.find("id=\"table-plane\"").expect("the Table plane");
        let slip = INDEX_HTML.find("id=\"spread-question\"").expect("the question slip");
        let cards = INDEX_HTML.find("id=\"tcards\"").expect("the cards");
        assert!(plane < slip && slip < cards, "the slip lies on the Table plane, under the cards");
        assert!(INDEX_HTML.contains("id=\"spread-question-text\""));
        assert!(APP_JS.contains(
            "const question = !spreads.previewing() && cards.length && spread && spread.question ? spread.question : '';"
        ));
        assert!(
            APP_JS.contains("$('#spread-question-text').textContent = question;"),
            "the slip carries the whole question, never the cut name"
        );
        assert!(APP_JS.contains("slip.title = question;"));
        assert!(
            APP_JS.contains("slip.style.top = (Math.min(...cards.map((card) => card.y)) - QUESTION_GAP) + 'px';"),
            "the slip sits above the top row of cards"
        );
        let render = APP_JS.find("      paintQuestion(cards);").expect("the Table paints the slip");
        let fit = APP_JS[render..].find("if (fresh) fit(false);").expect("the first fit");
        assert!(fit > 0, "the slip is painted before the view is fitted around it");
        assert!(APP_JS.contains("const asked = questionRoom();"));
        assert!(APP_JS.contains("b.y -= asked;") && APP_JS.contains("b.h += asked;"));
        // A heading, not a card: faint ink, no stock or shadow, no blur, eased motion.
        let start = APP_CSS.find(".spread-question {").expect("the slip rule");
        let block = &APP_CSS[start..start + APP_CSS[start..].find("\n}").expect("rule end")];
        assert!(block.contains("transform: translateY(-100%);"), "it grows upward: {block}");
        assert!(block.contains("background: none;") && block.contains("color: var(--ink-soft);"));
        assert!(!block.contains("box-shadow") && !block.contains("blur("), "no lift or blur: {block}");
        assert!(block.contains("cubic-bezier(.45, 0, .25, 1)"), "it moves with ease-in-out: {block}");
        assert!(APP_CSS.contains(".spread-question .sq-text {") && APP_CSS.contains("-webkit-line-clamp: 3;"));
        assert!(APP_CSS.contains(".spread-question.open .sq-text { display: block; -webkit-line-clamp: unset; }"));
        // The Map's classes stay its own.
        assert!(!INDEX_HTML.contains("class=\"slip") && !INDEX_HTML.contains("class=\"fold"));
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::artifact::tests::{PNG, SECOND_PNG};
    use crate::ops::Successor;

    fn snapshot() -> (tempfile::TempDir, Snapshot) {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        ops::create_topic(root, Access::Owner, Workspace::Human, "# Firms\n").unwrap();
        ops::create_successor(
            root,
            Access::Owner,
            Successor::Direct,
            "0/0",
            CardType::Idea,
            None,
            "# Ownership matters\n\nbody\n",
        )
        .unwrap();
        let snapshot = Snapshot::read(root).expect("snapshot");
        (temp, snapshot)
    }

    fn app_at(root: &Path) -> App {
        App {
            root: root.to_path_buf(),
            token: "t".to_string(),
            port: 0,
            charts: Charts::default(),
            snapshots: Snapshots::new(root),
            projections: Projections::installed(),
            conn_list_cache: Mutex::default(),
            tree_cache: TreeCache::default(),
            sky_cache: SkyCache::default(),
        }
    }

    struct ImageHttp {
        app: Arc<App>,
        pool: Option<Pool>,
    }

    impl ImageHttp {
        fn new(root: &Path) -> Self {
            let server = Arc::new(Server::http("127.0.0.1:0").expect("bind GUI"));
            let mut app = app_at(root);
            app.port = server.server_addr().to_ip().expect("IP address").port();
            let app = Arc::new(app);
            let pool = serve(&server, Arc::clone(&app)).expect("serve GUI");
            Self { app, pool: Some(pool) }
        }

        fn request(&self, method: &str, path: &str, headers: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
            use std::io::{BufRead, BufReader, Read, Write};
            use std::net::TcpStream;

            let port = self.app.port;
            let mut client = TcpStream::connect(("127.0.0.1", port)).expect("connect to GUI");
            let timeout = Some(Duration::from_secs(10));
            client.set_read_timeout(timeout).unwrap();
            client.set_write_timeout(timeout).unwrap();
            write!(client, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n{headers}\r\n").unwrap();
            client.write_all(body).unwrap();
            let mut reader = BufReader::new(client);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let status = line.split_whitespace().nth(1).unwrap().parse().unwrap();
            let mut headers = String::new();
            let mut length = None;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0, "truncated HTTP headers");
                if line == "\r\n" {
                    break;
                }
                let (name, value) = line.split_once(':').unwrap();
                if name.eq_ignore_ascii_case("Content-Length") {
                    length = Some(value.trim().parse().unwrap());
                }
                headers.push_str(&line);
            }
            let mut body = vec![0; length.expect("response Content-Length")];
            reader.read_exact(&mut body).unwrap();
            (status, headers, body)
        }

        fn json(&self, method: &str, path: &str, headers: &str, body: &[u8]) -> (u16, Value) {
            let (status, _, body) = self.request(method, path, headers, body);
            (status, serde_json::from_slice(&body).expect("JSON response"))
        }

        fn post(&self, path: &str, body: &Value) -> (u16, Value) {
            let body = serde_json::to_vec(body).unwrap();
            let headers = format!("X-ZT-Token: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", body.len());
            self.json("POST", path, &headers, &body)
        }

        fn upload(&self, bytes: &[u8], authorized: bool) -> (u16, Value) {
            let token = if authorized { "X-ZT-Token: t\r\n" } else { "" };
            let headers = format!("{token}Content-Type: application/octet-stream\r\nContent-Length: {}\r\n", bytes.len());
            self.json("POST", "/api/artifact/upload", &headers, bytes)
        }
    }

    impl Drop for ImageHttp {
        fn drop(&mut self) {
            self.pool.take().unwrap().stop();
        }
    }

    fn assert_image_error(result: (u16, Value), status: u16, code: &str) -> Value {
        let (actual, value) = result;
        assert_eq!(actual, status, "{value}");
        assert_eq!(value["code"], code, "{value}");
        assert!(value["error"].is_string(), "{value}");
        value
    }

    #[test]
    fn uploads_validate_binary_images_and_deduplicate() {
        let temp = tempfile::tempdir().unwrap();
        let gui = ImageHttp::new(temp.path());
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="3"/>"#;
        for (bytes, media_type, width, height) in [(PNG, "image/png", 1, 1), (svg.as_slice(), "image/svg+xml", 2, 3)] {
            let (status, stored) = gui.upload(bytes, true);
            assert_eq!(status, 200, "{stored}");
            let digest = stored["sha256"].as_str().unwrap();
            assert!(crate::artifact::is_digest(digest), "{stored}");
            assert_eq!(stored, json!({
                "sha256": digest, "address": format!("artifact:{digest}"),
                "media_type": media_type, "bytes": bytes.len(), "width": width, "height": height,
                "deduplicated": false, "markdown": format!("![](artifact:{digest})"),
            }));
            let (status, duplicate) = gui.upload(bytes, true);
            assert_eq!(status, 200, "{duplicate}");
            assert_eq!(duplicate["sha256"], digest);
            assert_eq!(duplicate["deduplicated"], true);
        }
        assert_eq!(gui.app.snapshots.upload_queued.load(Ordering::Relaxed), 0);

        assert_image_error(gui.upload(PNG, false), 403, "invalid_gui_token");
        assert_image_error(gui.upload(b"ordinary text", true), 415, "unsupported_image");
        assert_image_error(gui.upload(b"<svg><script/></svg>", true), 422, "invalid_image");
        let size = crate::artifact::MAX_UPLOAD_BYTES + 1;
        let headers = format!("X-ZT-Token: t\r\nContent-Length: {size}\r\nExpect: 100-continue\r\n");
        assert_image_error(gui.json("POST", "/api/artifact/upload", &headers, &[]), 413, "image_too_large");

        let mut chunked = format!("{size:x}\r\n").into_bytes();
        chunked.resize(chunked.len() + size, b'x');
        chunked.extend_from_slice(b"\r\n0\r\n\r\n");
        let headers = "X-ZT-Token: t\r\nTransfer-Encoding: chunked\r\n";
        assert_image_error(gui.json("POST", "/api/artifact/upload", headers, &chunked), 413, "image_too_large");
    }

    #[test]
    fn upload_queue_refuses_excess_bytes_and_reuses_released_capacity() {
        let temp = tempfile::tempdir().unwrap();
        let gui = ImageHttp::new(temp.path());
        let queued = &gui.app.snapshots.upload_queued;
        let reservation = UploadReservation::reserve(queued, MAX_QUEUED_UPLOAD_BYTES).unwrap();
        assert_image_error(gui.upload(PNG, true), 503, "writer_busy");
        drop(reservation);
        assert_eq!(gui.upload(PNG, true).0, 200);
        assert_eq!(queued.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn artifact_download_is_same_origin_and_metadata_reports_verified_status() {
        let temp = tempfile::tempdir().unwrap();
        let gui = ImageHttp::new(temp.path());
        let (_, stored) = gui.upload(PNG, true);
        let digest = stored["sha256"].as_str().unwrap();
        let (status, headers, bytes) = gui.request("GET", &format!("/artifact/{digest}"), "", &[]);
        assert_eq!(status, 200);
        assert!(headers.to_ascii_lowercase().lines().any(|line| line == "cross-origin-resource-policy: same-origin"), "{headers}");
        assert_eq!(bytes.as_slice(), PNG);

        let metadata = |sha| {
            let (status, value) = gui.json("GET", &format!("/api/artifact?sha={sha}"), "X-ZT-Token: t\r\n", &[]);
            assert_eq!(status, 200, "{value}");
            value
        };
        assert_eq!(metadata(digest), json!({
            "sha256": digest, "held": true, "status": "present", "media_type": "image/png",
            "width": 1, "height": 1, "bytes": PNG.len(), "source": { "kind": "local" },
            "in_document": null,
        }));
        let path = crate::artifact::path(temp.path(), digest).unwrap();
        fs::write(&path, SECOND_PNG).unwrap();
        let corrupt = metadata(digest);
        assert_eq!(corrupt["status"], "corrupt");
        assert_eq!(corrupt["held"], false);
        assert!(corrupt["media_type"].is_null());
        fs::remove_file(path).unwrap();
        let missing = metadata(digest);
        assert_eq!(missing["status"], "missing");
        assert_eq!(missing["held"], false);
        assert!(missing["bytes"].is_null());
    }

    fn image_card(root: &Path, body: &str) -> String {
        let text = crate::compose_card_text("Image notes", body, "");
        ops::create_topic(root, ACCESS, Workspace::Human, &text).unwrap().0
    }

    fn store_image(root: &Path, bytes: &[u8]) -> String {
        crate::artifact::store(root, bytes, &crate::artifact::local_source()).unwrap()
    }

    fn image_edit_request(root: &Path, address: &str, digest: &str) -> Value {
        let conn = crate::open_db(root).unwrap();
        let card = crate::load_card(&conn, address).unwrap();
        json!({
            "card_id": crate::coord::card_id_of_row(&conn, card.row_id).unwrap(),
            "base_fingerprint": crate::card::authored_fingerprint(&card).unwrap(),
            "image": { "index": 0, "sha256": digest },
            "action": "remove",
        })
    }

    fn card_text(root: &Path, address: &str) -> String {
        let conn = crate::open_db(root).unwrap();
        crate::load_card(&conn, address).unwrap().text.to_string()
    }

    #[test]
    fn card_image_error_response_reports_writer_busy() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let _lock = crate::acquire_edit_lock(root, "test holder").unwrap();
        let busy = crate::acquire_edit_lock_within(root, Duration::ZERO, "edit_card_image")
            .err()
            .expect("the edit lock is already held");
        let message = busy.to_string();
        let response = api_response(Err(ApiError::card_image(busy.context("image edit failed"))));
        assert_eq!(response, (503, json!({ "error": message, "code": "writer_busy" })));
    }

    #[test]
    fn card_image_posts_caption_replace_and_remove_with_authored_fingerprints() {
        let (temp, _) = snapshot();
        let root = temp.path();
        let old = store_image(root, PNG);
        let new = store_image(root, SECOND_PNG);
        let address = image_card(root, &format!("Before.\n\n![Old caption](artifact:{old})\n\nAfter."));
        let gui = ImageHttp::new(root);
        let post = |body: &Value| gui.post("/api/card/image", body);
        let mut request = image_edit_request(root, &address, &old);
        request["action"] = json!("caption");
        request["caption"] = json!("New caption");
        request["coord_id"] = Value::Null;
        let (status, caption) = post(&request);
        assert_eq!(status, 200, "{caption}");
        assert_eq!(caption["changed"], true);
        assert_eq!(caption["address"], address);
        assert_eq!(caption["card_id"], request["card_id"]);
        assert!(card_text(root, &address).contains(&format!("![New caption](artifact:{old})")));

        request["action"] = json!("replace");
        request["replacement_sha256"] = json!(new);
        let stale = assert_image_error(post(&request), 409, "card_changed");
        assert_eq!(stale["current_fingerprint"], caption["authored_fingerprint"]);
        request["base_fingerprint"] = caption["authored_fingerprint"].clone();
        let (status, replaced) = post(&request);
        assert_eq!(status, 200, "{replaced}");
        assert_eq!(replaced["changed"], true);
        assert!(card_text(root, &address).contains(&format!("![New caption](artifact:{new})")));

        request["action"] = json!("remove");
        request["image"]["sha256"] = json!(new);
        request["base_fingerprint"] = replaced["authored_fingerprint"].clone();
        let (status, removed) = post(&request);
        assert_eq!(status, 200, "{removed}");
        assert_eq!(removed["changed"], true);
        let saved = crate::parse_card_text(&card_text(root, &address)).unwrap();
        assert_eq!(saved.body.trim().split("\n\n").map(str::trim).collect::<Vec<_>>(), ["Before.", "After."]);
    }

    #[test]
    fn card_image_posts_preserve_structured_refusals() {
        let (temp, _) = snapshot();
        let root = temp.path();
        let old = store_image(root, PNG);
        let corrupt = store_image(root, SECOND_PNG);
        let blob = crate::artifact::path(root, &corrupt).unwrap();
        fs::write(blob, PNG).unwrap();
        let address = image_card(root, &format!("A figure with a Link.\n\n![Legacy [[0/1]]](artifact:{old})"));
        let gui = ImageHttp::new(root);
        let post = |body: &Value| gui.post("/api/card/image", body);
        let mut request = image_edit_request(root, &address, &old);
        let legacy = assert_image_error(post(&request), 409, "legacy_links_in_image");
        assert_eq!(legacy["image_index"], 0);
        request["action"] = json!("replace");
        request["replacement_sha256"] = json!("e".repeat(64));
        assert_image_error(post(&request), 404, "artifact_missing");
        request["replacement_sha256"] = json!(corrupt);
        assert_image_error(post(&request), 409, "artifact_corrupt");
        request["replacement_sha256"] = json!("not-a-digest");
        assert_image_error(post(&request), 400, "invalid_digest");
        request["image"]["index"] = json!(u64::from(u32::MAX) + 1);
        assert_image_error(post(&request), 400, "invalid_request");

        let mut conn = crate::open_db(root).unwrap();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        let plan = crate::tree_lock::plan(&tx, &address, None).unwrap();
        crate::tree_lock::lock_tx(&tx, &plan).unwrap();
        tx.commit().unwrap();
        let request = image_edit_request(root, &address, &old);
        let locked = assert_image_error(post(&request), 409, "tree_locked");
        assert_eq!(locked["refusal"]["error"], "card_locked");
        assert!(card_text(root, &address).contains(&format!("![Legacy [[0/1]]](artifact:{old})")));
    }

    #[test]
    fn ordinary_gui_edit_keeps_existing_missing_and_corrupt_artifacts() {
        let (temp, _) = snapshot();
        let root = temp.path();
        let missing = store_image(root, PNG);
        let corrupt = store_image(root, SECOND_PNG);
        let figures = format!("![Missing](artifact:{missing})\n\n![Corrupt](artifact:{corrupt})");
        let address = image_card(root, &format!("Original prose.\n\n{figures}"));
        fs::remove_file(crate::artifact::path(root, &missing).unwrap()).unwrap();
        fs::write(crate::artifact::path(root, &corrupt).unwrap(), PNG).unwrap();
        let base = card_text(root, &address);
        let gui = ImageHttp::new(root);
        let (status, saved) = gui.post("/api/edit", &json!({
            "at": address,
            "base": base,
            "text": base.replace("Original prose.", "Revised prose."),
        }));
        assert_eq!(status, 200, "{saved}");
        let text = card_text(root, &address);
        assert!(text.contains("Revised prose.") && text.contains(&figures), "{text}");
    }

    #[test]
    fn literature_create_rejects_an_invalid_artifact_in_the_bibtex_title() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        let app = app_at(root);
        let (status, result) = api_response(app.route(
            &Method::Post,
            "/api/literature",
            &BTreeMap::new(),
            &json!({
                "bibtex": "@book{Book2026, title={![figure](artifact:short)}}",
                "text": "# Draft title\n\nPlain body.\n",
            }),
        ));
        assert_eq!(status, 400, "{result}");
        assert_eq!(
            result["error"],
            "the Card shows artifact:short, which must use exactly 64 lowercase ASCII hex digits",
        );
        assert!(!crate::db_path(root).exists());
    }

    #[test]
    fn literature_check_and_spreads_require_an_existing_archive() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        let app = app_at(root);
        for (method, path, body) in [
            (
                Method::Post,
                "/api/literature/check",
                json!({"bibtex": "@book{Book2026, title={A book}}"}),
            ),
            (Method::Get, "/api/spreads", Value::Null),
        ] {
            let (status, result) = api_response(app.route(&method, path, &BTreeMap::new(), &body));
            assert_eq!(status, 503, "{path}: {result}");
            assert!(result["error"].as_str().unwrap().contains("failed to open"), "{path}: {result}");
            assert!(!crate::db_path(root).exists(), "{path} created the database");
        }
    }

    #[test]
    fn gui_warmup_populates_the_catalog_without_building_a_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        crate::initialize_database(temp.path()).unwrap();
        ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Firms\n").unwrap();
        let app = Arc::new(app_at(temp.path()));
        let interrupt = Arc::new(Mutex::new(None));
        let stopping = Arc::new(AtomicBool::new(true));
        spawn_warmup(Arc::clone(&app), Arc::clone(&stopping), Arc::clone(&interrupt))
            .unwrap().join().unwrap();
        assert!(app.snapshots.gui_reads.catalog.lock().unwrap().generation.is_none());

        stopping.store(false, Ordering::Relaxed);
        spawn_warmup(Arc::clone(&app), stopping, Arc::clone(&interrupt)).unwrap().join().unwrap();
        let catalog = app.snapshots.gui_reads.catalog.lock().unwrap();
        assert!(catalog.generation.is_some());
        assert!(!catalog.trees.is_empty());
        assert!(catalog.locks.is_some());
        assert_eq!(app.snapshots.core_rebuilds(), 0);
        assert!(interrupt.lock().unwrap().is_none());
    }

    #[test]
    fn spread_post_rejects_a_stale_base_with_the_current_document() {
        let (temp, _) = snapshot();
        let app = app_at(temp.path());
        let query = BTreeMap::new();
        let post = |body: &Value| api_response(app.route(&Method::Post, "/api/spreads", &query, body));
        let get = || api_response(app.route(&Method::Get, "/api/spreads", &query, &Value::Null));
        let (_, base) = get();
        let doc = json!({ "current": "one", "spreads": [{ "id": "one", "name": "One", "cards": [] }] });
        let stale = json!({ "current": "two", "spreads": [{ "id": "two", "name": "Two", "cards": [] }] });
        let save = json!({ "base": base, "doc": doc });
        assert_eq!(post(&doc).0, 400);
        assert_eq!(post(&save), (200, doc.clone()));
        assert_eq!(post(&save), (200, doc.clone()));
        assert_eq!(
            post(&json!({ "base": base, "doc": stale })),
            (409, json!({
                "code": "spread_conflict",
                "error": "spreads changed concurrently; reload or merge against current",
                "current": doc,
            }))
        );
        assert_eq!(get(), (200, doc));
    }

    #[test]
    fn read_only_posts_bypass_the_writer_lane() {
        for path in ["/api/ask", "/api/hub/draft", "/api/hub/check", "/api/render",
                     "/api/literature/check", "/api/scholar/preview"] {
            assert!(!writes_on_post(path, &Value::Null), "{path}");
        }
        for tool in crate::connection::READ_TOOLS {
            assert!(!writes_on_post("/api/connection", &json!({ "tool": tool })), "{tool}");
        }
        for tool in crate::connection::WRITE_TOOLS {
            assert!(writes_on_post("/api/connection", &json!({ "tool": tool })), "{tool}");
        }
        assert!(writes_on_post("/api/batch", &json!({ "preview": true })));
        assert!(writes_on_post("/api/spreads", &Value::Null));
        for path in ["/api/card/styles/add", "/api/card/styles/remove", "/api/card/surface"] {
            assert!(writes_on_post(path, &Value::Null), "{path}");
        }
    }

    #[test]
    fn tree_reads_return_the_registered_role_and_each_connection_edge() {
        let (temp, _) = snapshot();
        let connection = |tool, args| crate::connection::run(temp.path(), Access::Owner, tool, &args).unwrap();
        let tree = connection("create_connection_tree", json!({ "title": "Station map" }));
        let handle = tree["tree"].as_str().unwrap();
        let station = connection("add_coordinate", json!({
            "tree": handle, "parent_coord_id": tree["root_coord_id"], "edge": "direct", "target_at": "0/1",
        }));
        let edge = connection("connect_placements", json!({
            "tree": handle, "from_placement_id": tree["root_coord_id"], "to_placement_id": station["coord_id"],
            "direction": "directed", "relation_label": "includes",
        }));
        let app = app_at(temp.path());
        let get = |id: &str| api_response(app.route(
            &Method::Get, "/api/tree", &BTreeMap::from([("id".to_string(), id.to_string())]), &Value::Null,
        ));
        let (status, result) = get(handle);
        assert_eq!(status, 200, "{result}");
        assert_eq!(result["role"], "connection");
        for field in ["attached_tree_id", "attached_to", "subtree_num"] {
            assert_eq!(result.get(field), Some(&Value::Null));
        }
        assert_eq!(result["connections"].as_array().unwrap().len(), 1);
        assert_eq!(result["connections"][0]["connection_id"], edge["connection_id"]);
        assert_eq!(result["connections"][0]["to_coord_id"], station["coord_id"]);
        assert_eq!(get("0").1["role"], "topic");
    }

    #[test]
    fn tree_reads_return_the_attachment_after_the_parent_is_renamed() {
        let (temp, _) = snapshot();
        let root = temp.path();
        ops::create_literature(
            root, Access::Owner, Workspace::Human, "@book{Hart1995, title={Firms}}", "",
        ).unwrap();
        let subtree = crate::connection::run(root, Access::Owner, "create_connection_tree", &json!({
            "attached_to": "Hart1995", "workspace": "agent",
        })).unwrap();
        ops::edit_metadata(
            root, Access::Owner, "Hart1995", "@book{HartRevised, title={Firms}}", None, Some("move"),
        ).unwrap();

        let app = app_at(root);
        let (status, tree) = api_response(app.route(
            &Method::Get, "/api/tree", &BTreeMap::from([("id".to_string(), "Hart1995~1".to_string())]), &Value::Null,
        ));
        assert_eq!(status, 200, "{tree}");
        assert_eq!(tree["root"], "Hart1995~1");
        assert_eq!(tree["role"], "connection");
        assert_eq!(tree["workspace"], "agent");
        assert_eq!(tree["attached_tree_id"], subtree["attached_tree_id"]);
        assert_eq!(tree["attached_to"], "HartRevised");
        assert_eq!(tree["subtree_num"], 1);
    }

    #[test]
    fn outbound_keeps_the_first_form_and_label_for_each_target() {
        let (temp, _, head) = term_snapshot();
        let text = format!(
            "# Links\n\n[[first@{head}]] and [[second@{head}]] alongside [[{head}]]. \
             [[0/1]] comes before [[description@0/1]].\n"
        );
        // Seed a Term use of a non-head too, so both first-occurrence orders are covered.
        let conn = crate::open_existing_db(temp.path()).unwrap();
        conn.execute("UPDATE cards SET text = ?1 WHERE location = '0/0'", [&text]).unwrap();
        let app = app_at(temp.path());
        let (status, card) = api_response(app.route(
            &Method::Get, "/api/card", &BTreeMap::from([("at".to_string(), "0/0".to_string())]), &Value::Null,
        ));
        assert_eq!(status, 200, "{card}");
        let links = card["outbound"].as_array().unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0]["address"], head.as_str());
        assert_eq!(links[0]["form"], "term");
        assert_eq!(links[0]["label"], "first");
        assert_eq!(links[0]["ordinary_and_term"], true);
        assert_eq!(links[1]["form"], "ordinary");
        assert!(links[1].get("label").is_none());
        assert_eq!(links[1]["ordinary_and_term"], true);
    }

    #[test]
    fn markdown_remaps_only_parsed_place_links_including_reference_definitions() {
        let (temp, snapshot) = snapshot();
        let conn = crate::open_existing_db(temp.path()).unwrap();
        let station = crate::coord::resolve_coordinate_path(&conn, "0/1").unwrap().coord_id;
        let body = format!(
            "[inline](place:{station}) and [**reference**][station] and [coord](place:0/1).\n\n\
             [station]: <place:{station}> \"Station title\"\n\n\
             `[inline code](place:{station})`\n\n\
             ```markdown\n[station]: place:{station}\n```\n\n\
             <!-- editor note\n[ghost]: place:{station}\n-->\n\n\
             [ghost] and ordinary prose place:{station}.\n"
        );
        let app = app_at(temp.path());
        let html = app.render_body(&body, &snapshot, None);
        assert_eq!(html.matches(&format!("href=\"#/place/{station}\"")).count(), 3, "{html}");
        assert!(
            html.contains(&format!("data-target=\"place:{station}\" title=\"Station title\"><strong>reference</strong></a>")),
            "{html}",
        );
        assert!(html.contains("data-target=\"place:0/1\">coord</a>"), "{html}");
        assert!(html.contains(&format!("<code>[inline code](place:{station})</code>")), "{html}");
        assert!(html.contains(&format!("[station]: place:{station}\n</code>")), "{html}");
        assert!(html.contains(&format!("[ghost] and ordinary prose place:{station}.")), "{html}");
        assert!(!html.contains("editor note") && !html.contains("[ghost]:"), "{html}");
    }

    #[test]
    fn chart_tags_and_captions_accept_multibyte_text() {
        assert_eq!(chart_tag("<图表>"), None);
        assert_eq!(chart_tag("<div图>"), None);
        assert_eq!(chart_tag("  <FIGURE title=\"产量\">"), Some("figure"));
        let (_temp, snapshot) = snapshot();
        let charts = Charts::default();
        let html = render_markdown("<figure><figcaption>产量与价格</figcaption></figure>\n", &snapshot, &charts);
        let id = html.split("data-chart=\"").nth(1).unwrap().split('"').next().unwrap();
        assert!(charts.get(id).unwrap().contains("<figcaption>产量与价格</figcaption>"));
    }

    #[test]
    fn one_chart_get_recovers_an_evicted_page_only_at_its_original_content_id() {
        use std::io::{Read, Write};
        use std::net::TcpStream;

        let (temp, _) = snapshot();
        let root = temp.path();
        let chart = "# Figures\n\n```chart\n<p>First caption</p>\n```\n\n<figure>Second caption</figure>\n";
        ops::edit(root, Access::Owner, "0/1", Some(chart), TypeChange::default(), None).unwrap();
        let server = Server::http("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("IP address").port();
        let mut app = app_at(root);
        app.port = port;
        let (writes, _pending) = std::sync::mpsc::channel();
        let get = |path: &str| thread::scope(|scope| {
            scope.spawn(|| {
                let request = server.recv_timeout(Duration::from_secs(5)).unwrap().expect("chart request");
                app.handle(request, &writes);
            });
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            write!(client, "GET /chart/{path}?theme=dark HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").unwrap();
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            response
        });
        let (status, card) = api_response(app.route(
            &Method::Get, "/api/card", &BTreeMap::from([("at".to_string(), "0/1".to_string())]), &Value::Null,
        ));
        assert_eq!(status, 200, "{card}");
        let path = card["html"].as_str().unwrap().split("data-chart=\"").nth(2).unwrap()
            .split('"').next().unwrap();
        let id = path.split('/').next().unwrap();
        let card_id = card["card_id"].as_str().unwrap();
        assert_eq!(path, chart_path(id, Some(card_id), 1));
        let original = app.charts.get(id).unwrap();
        let evict = |cycle| {
            for index in 0..CHART_CAPACITY {
                app.charts.add(format!("evict {cycle}/{index}"));
            }
            assert!(app.charts.get(id).is_none());
        };
        evict(0);
        assert!(get(&chart_path(id, Some(card_id), 0)).starts_with("HTTP/1.1 404"));
        assert!(app.charts.get(id).is_none());
        let recovered = get(path);
        assert!(recovered.starts_with("HTTP/1.1 200"), "{recovered}");
        assert!(recovered.contains("<figure>Second caption</figure>"), "{recovered}");
        assert!(recovered.contains("data-theme=\"dark\""), "{recovered}");
        assert_eq!(app.charts.get(id), Some(original));
        evict(1);
        let revised = chart.replace("Second caption", "Changed caption");
        ops::edit(root, Access::Owner, "0/1", Some(&revised), TypeChange::default(), None).unwrap();
        assert!(get(path).starts_with("HTTP/1.1 404"));
        assert!(app.charts.get(id).is_none());
        assert!(APP_JS.contains("dataset: { chart: print.dataset.chart"));
        assert!(!APP_JS.contains("chart-expired") && !CHART_JS.contains("chart-expired"));
    }

    /// A book with one Term list and its published head `均衡`, whose list row carries the short
    /// meaning a quiet Term link offers on hover or focus (S13, #156).
    fn term_snapshot() -> (tempfile::TempDir, Snapshot, String) {
        term_snapshot_with_meaning("双方都不改变策略")
    }

    /// The same book, with the exact `意思` cell the reader's hover text comes from.
    fn term_snapshot_with_meaning(meaning: &str) -> (tempfile::TempDir, Snapshot, String) {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        ops::create_topic(root, Access::Owner, Workspace::Human, "# Firms\n").unwrap();
        ops::create_successor(
            root,
            Access::Owner,
            Successor::Direct,
            "0/0",
            CardType::Idea,
            None,
            "# The first chapter\n\nbody\n",
        )
        .unwrap();
        let table = format!(
            "# 术语表：测试\n\n## 术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | 平衡 | {meaning} | §1.1 |\n"
        );
        let (list, _) = ops::create_successor_with_term(
            root,
            Access::Owner,
            Successor::Side,
            "0/1",
            CardType::Term,
            None,
            None,
            &table,
        )
        .unwrap();
        let (head, _) = ops::create_successor_with_term(
            root,
            Access::Owner,
            Successor::Side,
            &list,
            CardType::Term,
            None,
            Some("均衡"),
            "# 均衡\n\n## 释义\n\n两个参与者都不愿单方面改变策略。\n",
        )
        .unwrap();
        let snapshot = Snapshot::read(root).expect("snapshot");
        (temp, snapshot, head)
    }

    /// S13 (#156, US047/US048, S13-AC01/AC02): a Term use renders only its authored label in the
    /// prose font, offers the list row's short meaning and the target address, and navigates
    /// through the existing encoded Card route instead of the ordinary address/title chip.
    #[test]
    fn a_term_use_renders_only_its_label_with_the_list_row_meaning_and_encoded_route() {
        let (_temp, snapshot, head) = term_snapshot();
        let html = render_markdown(
            &format!("均衡 [[均衡@{head}]] 决定价格。"),
            &snapshot,
            &Charts::default(),
        );
        let route = head.replace('|', "%7C");
        assert!(
            html.contains(&format!(
                "<a class=\"zt-link zt-term\" href=\"#/card/{route}\" data-target=\"{head}\" data-meaning=\"双方都不改变策略\" title=\"双方都不改变策略 · {head}\">均衡</a>"
            )),
            "a Term link is its label, its list-row meaning, and its encoded route: {html}"
        );
        assert!(
            !html.contains("zt-link-addr"),
            "a Term link shows no address chip: {html}"
        );
    }

    /// S13 (#156, US048, S13-AC03): a broken Term use keeps its authored word, says in its own
    /// text why it cannot be followed (no hover needed), and offers no route; an ordinary Broken
    /// Link keeps the chip it always had.
    #[test]
    fn a_broken_term_use_keeps_its_label_and_explains_why_it_cannot_be_followed() {
        let (_temp, snapshot, _head) = term_snapshot();
        let missing = render_markdown("幽灵 [[幽灵@0/9]] 不决定价格。", &snapshot, &Charts::default());
        assert!(
            missing.contains(
                "<span class=\"zt-link zt-term broken\" data-target=\"0/9\" data-reason=\"missing\" title=\"Broken Term link: 0/9 (missing)\">幽灵 <span class=\"zt-term-note\">missing</span></span>"
            ),
            "a missing Term target is explained without hover: {missing}"
        );
        assert!(!missing.contains("#/card/"), "a broken Term use has no route: {missing}");

        let not_head = render_markdown("均衡 [[均衡@0/1]] 不决定价格。", &snapshot, &Charts::default());
        assert!(
            not_head.contains(
                "<span class=\"zt-link zt-term broken\" data-target=\"0/1\" data-reason=\"not_head\" title=\"Broken Term link: 0/1 (not a Term head)\">均衡 <span class=\"zt-term-note\">not a Term head</span></span>"
            ),
            "an existing Card that is no Term head is explained in its own words: {not_head}"
        );

        let ordinary = render_markdown("见 [[Gone]]。", &snapshot, &Charts::default());
        assert!(
            ordinary.contains("<span class=\"zt-link broken\" title=\"Broken link\">"),
            "an ordinary Broken Link keeps its chip: {ordinary}"
        );
        assert!(!ordinary.contains("zt-term"), "{ordinary}");
    }

    /// S13 (#156, S13-AC04/R0470): a term label, a list-row meaning, a target and every attribute
    /// value are data. Markup in any of them is escaped, a forged target cannot open a second
    /// attribute or a route, and the Card route is URL-encoded separately from the attributes.
    #[test]
    fn term_labels_meanings_targets_and_attributes_are_escaped_and_the_route_is_encoded() {
        let (_temp, snapshot, head) =
            term_snapshot_with_meaning("双方都\"不\"改变策略 & <b>均衡</b>");
        let hostile = "<img src=x onerror=alert(1)>均衡";
        let html = render_markdown(&format!("[[{hostile}@{head}]]"), &snapshot, &Charts::default());
        assert!(
            html.contains(&format!("href=\"#/card/{}\"", head.replace('|', "%7C"))),
            "the route is URL-encoded and names the target: {html}"
        );
        assert!(
            html.contains(&format!("data-target=\"{head}\"")),
            "the attribute keeps the authored address: {html}"
        );
        assert!(
            html.contains(&format!(
                ">{}</a>",
                escape_html(hostile)
            )),
            "a term label is text, never HTML: {html}"
        );
        assert!(
            !html.contains("<img") && html.contains("&lt;img src=x onerror=alert(1)&gt;"),
            "a hostile label runs nothing: {html}"
        );
        assert!(
            html.contains(
                "data-meaning=\"双方都&quot;不&quot;改变策略 &amp; &lt;b&gt;均衡&lt;/b&gt;\""
            ),
            "the list-row meaning is escaped: {html}"
        );
        assert!(
            html.contains(&format!(
                "title=\"双方都&quot;不&quot;改变策略 &amp; &lt;b&gt;均衡&lt;/b&gt; · {head}\""
            )),
            "the hover and focus title is escaped: {html}"
        );
        assert!(!html.contains("<b>均衡</b>"), "{html}");

        let forged = render_markdown(
            "[[均衡@0/1\" onmouseover=\"alert(1)]]",
            &snapshot,
            &Charts::default(),
        );
        assert!(
            forged.contains("data-target=\"0/1&quot; onmouseover=&quot;alert(1)\""),
            "a forged target stays inside its attribute: {forged}"
        );
        assert!(
            !forged.contains(" onmouseover=\"alert(1)\"") && !forged.contains("<script>"),
            "no attribute or element is injected: {forged}"
        );
        assert!(forged.contains("data-reason=\"missing\""), "{forged}");
        assert!(!forged.contains("#/card/"), "an unusable target has no route: {forged}");
    }

    #[test]
    fn a_snapshot_is_kept_until_another_connection_changes_the_cards() {
        let (temp, _) = snapshot();
        let snapshots = Snapshots::new(temp.path());
        let first = snapshots.get().unwrap();
        assert!(Arc::ptr_eq(&first, &snapshots.get().unwrap()));
        let fingerprint = |snapshots: &Snapshots| {
            snapshots
                .overview(|snapshot, _| Ok(json!(snapshot.fingerprint())))
                .unwrap()
        };
        let before = fingerprint(&snapshots);
        assert_eq!(
            snapshots
                .overview(|_, _| bail!("a kept overview is not built again"))
                .unwrap(),
            before
        );
        ops::edit(
            temp.path(),
            Access::Owner,
            "0/1",
            Some("# Ownership decides\n\nbody\n"),
            TypeChange::default(),
            None,
        )
        .unwrap();
        let after = snapshots.get().unwrap();
        assert!(!Arc::ptr_eq(&first, &after));
        assert_eq!(after.title("0/1"), "Ownership decides");
        assert!(Arc::ptr_eq(&after, &snapshots.get().unwrap()));
        assert_ne!(fingerprint(&snapshots), before);
    }

    /// A Link whose address holds `|` stays one Link inside a table cell (a notation card's
    /// `首次出现` column, a Term list's rows): the `|` of a Side address is not a column divider.
    /// Before the fix the row split at it and the cell showed `[[atkinson2015lectures/19` as text.
    #[test]
    fn a_link_with_a_side_address_stays_one_link_in_a_table_cell() {
        let (temp, _) = snapshot();
        ops::create_successor(
            temp.path(),
            Access::Owner,
            Successor::Side,
            "0/1",
            CardType::Idea,
            None,
            "# A side\n\nbody\n",
        )
        .unwrap();
        let snapshot = Snapshot::read(temp.path()).expect("snapshot");
        let body = "| 符号 | 含义 | 首次出现 |\n| --- | --- | --- |\n| $L$ | 工作小时数 | [[0/1|a]] |\n| $Y$ | 净收入，见 `[[0/1|a]]` | [[0/1]] |\n\n正文里的 [[0/1|a]] 照常。\n";
        let html = render_markdown(body, &snapshot, &Charts::default());
        let rows: Vec<&str> = html.split("<tr>").skip(2).collect();
        assert_eq!(rows.len(), 2, "{html}");
        for row in &rows {
            assert_eq!(row.matches("<td").count(), 3, "three cells in every row: {row}");
        }
        assert!(rows[0].contains("data-target=\"0/1|a\""), "the cell holds the Link: {}", rows[0]);
        assert!(!rows[0].contains("[["), "no raw macro is left: {}", rows[0]);
        // Inline code keeps its text exactly, and the Link in prose is unchanged.
        assert!(rows[1].contains("<code>[[0/1|a]]</code>"), "{}", rows[1]);
        assert!(rows[1].contains("data-target=\"0/1\""), "{}", rows[1]);
        let prose = &html[html.find("正文里的").unwrap()..];
        assert!(prose.contains("data-target=\"0/1|a\""), "{prose}");
    }

    #[test]
    fn table_cells_keep_math_pipes_code_pipes_and_outer_pipeless_rows_intact() {
        let (temp, _) = snapshot();
        ops::create_successor(
            temp.path(),
            Access::Owner,
            Successor::Side,
            "0/1",
            CardType::Idea,
            None,
            "# A side\n\nbody\n",
        )
        .unwrap();
        let snapshot = Snapshot::read(temp.path()).expect("snapshot");
        let body = concat!(
            "| 符号 | 含义 | 首次出现 |\n",
            "| --- | --- | --- |\n",
            "| $\\phi$ | 活跃产品线测度（$\\equiv |\\mathcal{N}|$） | [[0/1|a]] |\n",
            "| $\\|x\\|$ | 绝对值（来自 table_cell） | [[0/1]] |\n",
            "| $\\lVert x \\rVert$ | 显式范数 | [[0/1]] |\n",
            "| $a \\mid b$ | 整除关系 | [[0/1]] |\n",
            "| `$x|y$` | 代码内竖线与美元 | [[0/1]] |\n",
            "| $P^{\\$d}$ | 主导货币与 $|x|$ | [[0/1]] |\n",
            "\n",
            "符号 | 含义 | 首次出现\n",
            "--- | --- | ---\n",
            "$\\phi$ | 测度 $|\\mathcal{N}|$ | [[0/1|a]]\n",
        );
        let html = render_markdown(body, &snapshot, &Charts::default());
        let tables: Vec<&str> = html.split("<table>").skip(1).collect();
        assert_eq!(tables.len(), 2, "two tables rendered: {html}");

        let rows1: Vec<&str> = tables[0].split("<tr>").skip(2).collect();
        assert_eq!(rows1.len(), 6, "six body rows in table 1: {}", tables[0]);
        for (idx, row) in rows1.iter().enumerate() {
            assert_eq!(row.matches("<td").count(), 3, "row {idx} must have 3 cells: {row}");
        }
        assert!(rows1[0].contains(r#"<span class="math math-inline">\equiv |\mathcal{N}|</span>"#), "{}", rows1[0]);
        assert!(rows1[0].contains("data-target=\"0/1|a\""), "{}", rows1[0]);
        assert!(rows1[1].contains(r#"<span class="math math-inline">|x|</span>"#), "{}", rows1[1]);
        assert!(rows1[1].contains("data-target=\"0/1\""), "{}", rows1[1]);
        assert!(rows1[2].contains(r#"<span class="math math-inline">\lVert x \rVert</span>"#), "{}", rows1[2]);
        assert!(rows1[3].contains(r#"<span class="math math-inline">a \mid b</span>"#), "{}", rows1[3]);
        assert!(rows1[4].contains("<code>$x|y$</code>"), "{}", rows1[4]);
        assert!(rows1[4].contains("data-target=\"0/1\""), "{}", rows1[4]);
        assert!(rows1[5].contains(r#"<span class="math math-inline">P^{\$d}</span>"#), "{}", rows1[5]);
        assert!(rows1[5].contains(r#"<span class="math math-inline">|x|</span>"#), "{}", rows1[5]);

        let rows2: Vec<&str> = tables[1].split("<tr>").skip(2).collect();
        assert_eq!(rows2.len(), 1, "one body row in outer-pipeless table: {}", tables[1]);
        assert_eq!(rows2[0].matches("<td").count(), 3, "{}", rows2[0]);
        assert!(rows2[0].contains(r#"<span class="math math-inline">|\mathcal{N}|</span>"#), "{}", rows2[0]);
        assert!(rows2[0].contains("data-target=\"0/1|a\""), "{}", rows2[0]);
    }

    #[test]
    fn tex_in_dollars_and_latex_delimiters_becomes_math_spans() {
        let (_temp, snapshot) = snapshot();
        let charts = Charts::default();
        let html = render_markdown(
            "Under-investment $i<i^*$ with $x_i * y_i$ and\n\n$$R'(i^*)=1$$\n\nalso \\(a_b\\) and \\[\\sum_i c_i\\]",
            &snapshot,
            &charts,
        );
        assert!(
            html.contains(r#"<span class="math math-inline">i&lt;i^*</span>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="math math-inline">x_i * y_i</span>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="math math-display">R&#39;(i^*)=1</span>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="math math-inline">a_b</span>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="math math-display">\sum_i c_i</span>"#),
            "{html}"
        );
        // Code keeps its dollars and backslashes.
        let code = render_markdown(r"`$x$` and `\(y\)`", &snapshot, &charts);
        assert!(code.contains("<code>$x$</code>"), "{code}");
        assert!(code.contains(r"<code>\(y\)</code>"), "{code}");
    }

    #[test]
    fn chart_fences_and_raw_html_charts_become_sandboxed_frames() {
        let (_temp, snapshot) = snapshot();
        let charts = Charts::default();
        let html = render_markdown(
            "```chart\n<div class=\"c\">[[0/1]] then [[9/9]]</div>\n<script>const d = [[1, 2], [3, 4]];</script>\n```",
            &snapshot,
            &charts,
        );
        assert_eq!(html.matches("zt-chart-frame").count(), 1, "{html}");
        let id = html
            .split("data-chart=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("chart id");
        let page = charts.get(id).expect("stored chart page");
        assert!(page.contains("<div class=\"c\">[[0/1]] then [[9/9]]</div>"));
        assert!(page.contains("const d = [[1, 2], [3, 4]];"));
        assert!(
            page.contains(r#""0/1":{"exists":true,"title":"Ownership matters"}"#),
            "{page}"
        );
        assert!(
            page.contains(r#""9/9":{"exists":false,"title":""}"#),
            "{page}"
        );
        assert!(page.contains("data-theme=\"__ZT_THEME__\""));
        // No TeX in this chart, so it is served without KaTeX.
        let served = serve_chart_page(&page, "dark");
        assert!(served.contains("data-theme=\"dark\"") && served.contains("postMessage"));
        assert!(!served.contains("KaTeX_Main"));

        // A raw HTML chart runs to its closing tag across blank lines, and takes the
        // script that follows it into the same frame.
        let html = render_markdown(
            "Intro\n\n<figure>\n<svg viewBox=\"0 0 10 10\"></svg>\n\n<figcaption>Timing</figcaption>\n</figure>\n\n<script>draw()</script>\n\nAfter",
            &snapshot,
            &charts,
        );
        assert_eq!(html.matches("zt-chart-frame").count(), 1, "{html}");
        assert!(
            html.contains("<p>Intro</p>") && html.contains("<p>After</p>"),
            "{html}"
        );
        assert!(!html.contains("figcaption"), "{html}");

        // A fenced html block without `chart` stays code.
        let code = render_markdown("```html\n<div>x</div>\n```", &snapshot, &charts);
        assert!(code.contains("&lt;div&gt;x&lt;/div&gt;"), "{code}");
        assert!(!code.contains("zt-chart"), "{code}");
    }

    /// A Link to a Model part names the part by its facet, the label a reader understands, and
    /// keeps the address in the tooltip; a Link to any other Card keeps its address chip.
    #[test]
    fn a_link_to_a_model_part_shows_its_facet_and_keeps_the_address_as_a_tooltip() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        crate::initialize_database(root).expect("initialize database");
        ops::create_topic(root, Access::Owner, Workspace::Human, "# Firms\n").unwrap();
        let (head, _) = ops::create_successor(
            root,
            Access::Owner,
            Successor::Direct,
            "0/0",
            CardType::Model,
            None,
            "# 一个模型\n\n问题：工厂选多少职业？\n",
        )
        .unwrap();
        let part = crate::model::Part {
            facet: crate::model::Facet::parse("推导：利润 (13)").unwrap(),
            emphasis: None,
        };
        let (setting, _) = ops::create_successor(
            root,
            Access::Owner,
            Successor::Side,
            &head,
            CardType::Model,
            Some(part),
            "# 推导：把 (12) 代入 (11) 得利润 (13)\n\n利润。\n",
        )
        .unwrap();
        let snapshot = Snapshot::read(root).expect("snapshot");
        let html = render_markdown(
            &format!("依赖 [[{setting}]] 的结果；参照 [[0/0]]。"),
            &snapshot,
            &Charts::default(),
        );
        assert!(
            html.contains(&format!(
                "data-target=\"{setting}\" title=\"{setting}\"><span class=\"zt-link-addr zt-link-facet\">推导：利润 (13)</span>"
            )),
            "a Model part's chip shows its facet and keeps the address as the tooltip: {html}"
        );
        assert!(
            html.contains("<span class=\"zt-link-addr\">0/0</span>"),
            "another Card keeps its address chip: {html}"
        );
    }

    #[test]
    fn plain_inline_tags_render_other_html_shows_as_text_and_comments_vanish() {
        let (_temp, snapshot) = snapshot();
        let html = render_markdown(
            "H<sub>2</sub>O<br> <span onclick=\"x\">s</span> [[0/1]] <!-- editor note -->",
            &snapshot,
            &Charts::default(),
        );
        assert!(html.contains("H<sub>2</sub>O<br>"), "{html}");
        assert!(
            html.contains("&lt;span onclick=\"x\"&gt;s&lt;/span&gt;"),
            "{html}"
        );
        assert!(html.contains("class=\"zt-link\""), "{html}");
        assert!(!html.contains("editor note"), "{html}");
    }

    #[test]
    fn an_artifact_image_becomes_a_figure_with_its_caption() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        let html = render_markdown(
            &format!(
                "Before.\n\n![Figure 1: <GDP> & growth](artifact:{digest})\n\n![web](https://example.org/x.png)"
            ),
            &snapshot,
            &Charts::default(),
        );
        assert!(
            html.contains(&format!("<span class=\"zt-figure block\" data-artifact=\"{digest}\""))
                && html.contains(&format!("<img src=\"/artifact/{digest}\" alt=\"Figure 1: &lt;GDP&gt; &amp; growth\" loading=\"lazy\"><span class=\"zt-figcaption\">Figure 1: &lt;GDP&gt; &amp; growth</span></span>")),
            "{html}"
        );
        assert!(
            html.contains("<img src=\"https://example.org/x.png\""),
            "{html}"
        );
        let forged = render_markdown("![x](artifact:../../secret)", &snapshot, &Charts::default());
        assert!(forged.contains("data-artifact=\"\""), "{forged}");
    }

    #[test]
    fn artifact_captions_keep_text_after_nested_images() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        let html = render_markdown(
            &format!("![Before ![nested](https://example.org/image.png) after](artifact:{digest})"),
            &snapshot,
            &Charts::default(),
        );
        assert_eq!(html.matches("class=\"zt-figure ").count(), 1, "{html}");
        assert!(html.contains("<span class=\"zt-figcaption\">Before nested after</span>"), "{html}");
    }

    #[test]
    fn artifact_captions_join_soft_and_hard_line_breaks_with_spaces() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        let html = render_markdown(
            &format!("![First\nsecond  \nthird](artifact:{digest})"),
            &snapshot,
            &Charts::default(),
        );
        assert!(html.contains("<span class=\"zt-figcaption\">First second third</span>"), "{html}");
    }

    #[test]
    fn artifact_captions_with_pipes_keep_their_table_cell_and_image_index() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        let body = format!("| Image | Value |\n| --- | --- |\n| ![A|B](artifact:{digest}) | val |");
        assert_eq!(protect_table_pipes(&body), body.replace("A|B", "A\\|B"));
        let html = render_markdown(&body, &snapshot, &Charts::default());
        assert_eq!(html.matches("<td>").count(), 2, "{html}");
        assert!(html.contains("<td>val</td>"), "{html}");
        assert!(html.contains(&format!(
            "<span class=\"zt-figure inline\" data-artifact=\"{digest}\" data-image-index=\"0\">"
        )), "{html}");
        assert!(html.contains("<span class=\"zt-figcaption\">A|B</span>"), "{html}");
    }

    #[test]
    fn reference_artifact_captions_with_pipes_keep_their_table_cell_and_image_index() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        let body = format!(
            "| Image | Value |\n| --- | --- |\n| ![A|B][fig] | val |\n\n[fig]: artifact:{digest}"
        );
        assert_eq!(protect_table_pipes(&body), body.replace("A|B", "A\\|B"));
        let html = render_markdown(&body, &snapshot, &Charts::default());
        assert_eq!(html.matches("<th>").count(), 2, "{html}");
        assert_eq!(html.matches("<td>").count(), 2, "{html}");
        assert!(html.contains("<td>val</td>"), "{html}");
        assert!(html.contains(&format!(
            "<span class=\"zt-figure inline\" data-artifact=\"{digest}\" data-image-index=\"0\">"
        )), "{html}");
        assert!(html.contains("<span class=\"zt-figcaption\">A|B</span>"), "{html}");
    }

    #[test]
    fn card_preprocessors_preserve_literal_bangs() {
        let math = r"Preamble! \( n! \) `\(code!\)` \[ m! \] \![escaped]";
        let table = "| `code!|!` | $|x!|$ |\r\n| --- | --- |\r\n\nOutside!";
        let chart = "Before!\r\n\r\n<div title=\"!\">\r\n\r\n![Image!](/test.png)\r\n</div>\r\n\r\nAfter!";
        for (input, output, expected) in [
            (math, normalize_math_delimiters(math), r"Preamble! $n!$ `\(code!\)` $$m!$$ \![escaped]"),
            (table, protect_table_pipes(table), "| `code!\\|!` | $\\|x!\\|$ |\r\n| --- | --- |\r\n\nOutside!"),
            (chart, fence_html_charts(chart), "Before!\r\n\r\n```chart\n<div title=\"!\">\r\n\r\n![Image!](/test.png)\r\n</div>\n```\n\r\nAfter!"),
        ] {
            assert_eq!(output, expected);
            assert_eq!(bang_offsets(input).len(), bang_offsets(&output).len());
        }
    }

    #[test]
    fn artifact_rendering_matches_duplicate_occurrences_and_uses_line_layout() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        let body = format!(
            "Punctuation! \\( n! \\).\n\n  ![First!](artifact:{digest}) \t\r\n\nText ![Second](artifact:{digest}) after.\n\n![**Rich**](artifact:{digest})",
        );
        let html = render_markdown(&body, &snapshot, &Charts::default());
        assert!(html.contains(&format!("class=\"zt-figure block\" data-artifact=\"{digest}\" data-image-index=\"0\"><img src=\"/artifact/{digest}\" alt=\"First!\"")), "{html}");
        assert!(html.contains(&format!("class=\"zt-figure inline\" data-artifact=\"{digest}\" data-image-index=\"1\"><img src=\"/artifact/{digest}\" alt=\"Second\"")), "{html}");
        assert_eq!(html.matches("data-image-index=").count(), 2, "{html}");

        let portable = Portable::new("0").render(&body, &snapshot);
        assert_eq!(portable.matches("zt-figure block").count(), 2, "{portable}");
        assert_eq!(portable.matches("zt-figure inline").count(), 1, "{portable}");
        assert!(!portable.contains("data-image-index"), "{portable}");
    }

    #[test]
    fn artifact_after_fenced_raw_chart_keeps_its_authored_index() {
        let (_temp, snapshot) = snapshot();
        let digest = "ab".repeat(32);
        // The blank line ends the raw CommonMark HTML block, so the authored parser sees both
        // images. The GUI fences the entire div and renders only the second image as a figure.
        let body = format!("<div>\n\n![Hidden!](artifact:{digest})\n</div>\n\n![Visible](artifact:{digest})\n");
        assert_eq!(zt_check::markdown_images::occurrences(&body).len(), 2);
        let html = render_markdown(&body, &snapshot, &Charts::default());
        assert!(html.contains("class=\"zt-chart\""), "{html}");
        assert!(html.contains("data-image-index=\"1\""), "{html}");
        assert_eq!(html.matches("data-image-index=").count(), 1, "{html}");
    }

    #[test]
    fn a_document_link_opens_the_scholar_archive_document() {
        let (_temp, snapshot) = snapshot();
        let html = render_markdown(
            "原书：[MWG 中英对照](scholar:83)，第 41 页见 [PDF](scholar:85#page=41)；[坏](scholar:x)。",
            &snapshot,
            &Charts::default(),
        );
        assert!(
            html.contains("<a class=\"zt-doc\" href=\"/scholar/file/83\" data-doc=\"83\" title=\"Open the Scholar Archive document 83\">MWG 中英对照</a>"),
            "{html}"
        );
        assert!(html.contains("href=\"/scholar/file/85#page=41\""), "{html}");
        assert!(html.contains("<a class=\"zt-doc broken\""), "{html}");
        // An ordinary link is untouched.
        let plain = render_markdown("[web](https://example.org)", &snapshot, &Charts::default());
        assert!(
            plain.contains("<a href=\"https://example.org\">web</a>"),
            "{plain}"
        );
    }

    #[test]
    fn latex_delimiters_skip_escaped_backslashes_and_code() {
        assert_eq!(
            normalize_math_delimiters(r"a \(x\) b ```\(c\)``` \\(d)"),
            r"a $x$ b ```\(c\)``` \\(d)"
        );
        assert_eq!(normalize_math_delimiters(r"\[ y \]"), "$$y$$");
        assert_eq!(normalize_math_delimiters(r"open \( only"), r"open \( only");
    }

    /// S10 (#151): a chart names its Cards by the shared lexical scan, so an ordinary Link and a
    /// Term use both name the target address, while a name in a code span is no Link.
    #[test]
    fn a_chart_names_ordinary_and_term_links_by_their_targets() {
        let (_temp, snapshot) = snapshot();
        let page = chart_page("<p>[[0/1]] [[均衡@0/1]] `[[0/9]]` [[0/8]]</p>", &snapshot, None);
        let links = page
            .split("window.ZT_LINKS = ")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .expect("the chart's links map");
        let links: Value = serde_json::from_str(links).expect("the links map is JSON");
        assert_eq!(links["0/1"]["exists"], json!(true));
        assert_eq!(links["0/1"]["title"], json!("Ownership matters"));
        assert_eq!(links["0/8"]["exists"], json!(false));
        assert!(links.get("0/9").is_none(), "a code span is no Link: {links}");
        assert!(
            links.get("均衡@0/1").is_none(),
            "a Term use names the address, not the macro: {links}"
        );
    }

    #[test]
    fn a_chart_resolves_bare_handle_attributes_to_their_filing_addresses() {
        let (_temp, mut snapshot) = snapshot();
        snapshot.aliases.insert("~7#4".into(), "0/1".into());
        let page = chart_page(
            r#"<svg><rect data-zt="~7#4"></rect><text data-zt='0/8'></text></svg>"#,
            &snapshot,
            None,
        );
        let (_, script) = page.split_once("window.ZT_LINKS = ").expect("chart links");
        let (links, _) = script.split_once(";</script>").expect("end of links script");
        let links: Value = serde_json::from_str(links).expect("chart links JSON");
        assert_eq!(
            links["~7#4"],
            json!({ "title": "Ownership matters", "exists": true, "home": "0/1" })
        );
        assert_eq!(links["0/8"]["exists"], false);
    }

    #[test]
    fn served_chart_pages_inline_katex_with_its_fonts_when_the_chart_holds_tex() {
        let (_temp, snapshot) = snapshot();
        let served = serve_chart_page(&chart_page("<p>$x^2$</p>", &snapshot, None), "light");
        assert!(served.contains("katex"));
        assert!(served.contains("url(data:font/woff2;base64,"));
        assert!(!served.contains("url(fonts/"));
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn chart_store_forgets_the_oldest_pages_past_its_capacity() {
        let charts = Charts::default();
        let first = charts.add("page 0".to_string());
        assert_eq!(charts.add("page 0".to_string()), first);
        for n in 1..=CHART_CAPACITY {
            charts.add(format!("page {n}"));
        }
        assert!(charts.get(&first).is_none());
        assert!(charts.get(&charts.add("page 1".to_string())).is_some());
    }
}

#[cfg(test)]
mod batch_route_tests {
    use super::*;

    /// S7 (#235): `/api/batch` applies a tree plan as the owner: the preview names the plan hash, a
    /// call without it only plans, and the confirmed call commits; the human Workspace is writable.
    #[test]
    fn the_batch_route_previews_and_commits_a_tree_plan_as_the_owner() {
        let temp = tempfile::tempdir().expect("tempdir");
        crate::initialize_database(temp.path()).expect("initialize");
        let root = temp.path();
        let owner = crate::Access::Owner;
        crate::ops::create_topic(root, owner, crate::Workspace::Human, "# 书\n").unwrap();
        for (kind, at, text) in [
            (crate::ops::Successor::Direct, "0/0", "# 一\n\n一。\n"),
            (crate::ops::Successor::Side, "0/1", "# 甲\n\n甲。\n"),
            (crate::ops::Successor::Side, "0/1", "# 乙\n\n乙。\n"),
        ] {
            crate::ops::create_successor(root, owner, kind, at, crate::CardType::Idea, None, text).unwrap();
        }
        let app = App {
            root: root.to_path_buf(),
            token: "t".to_string(),
            port: 0,
            charts: Charts::default(),
            snapshots: Snapshots::new(root),
            projections: Projections::installed(),
            conn_list_cache: Mutex::default(),
            tree_cache: TreeCache::default(),
            sky_cache: SkyCache::default(),
        };
        let items = serde_json::json!([{"op_key": "gui/tidy/1/step/i0", "client_ref": "r0", "tool": "reorder",
            "arguments": {"parent": "0/1", "side": ["0/1|b", "0/1|a"]}}]);
        let post = |body: Value| {
            app.route(&Method::Post, "/api/batch", &BTreeMap::new(), &body)
                .map_err(|error| error.message)
        };
        let preview = post(serde_json::json!({"items": items, "preview": true})).expect("preview");
        assert_eq!(preview["plan"]["moved"]["0/1|a"], "0/1|b", "{preview}");
        let unconfirmed = post(serde_json::json!({"items": items})).expect("plan");
        assert_eq!(unconfirmed["applied"], false);
        let done = post(serde_json::json!({"items": items, "confirm": preview["plan_hash"]})).expect("commit");
        assert_eq!(done["applied"], true, "{done}");
        let conn = crate::open_db(root).unwrap();
        assert!(crate::load_card(&conn, "0/1|a").unwrap().text.starts_with("# 乙"));
    }
}
