//! #248: reads that never wait for writes, and no Term-meaning stall. Tests at the GUI's seams:
//! the Card answer, the Snapshot cache, the request pool and the page's sources.

use super::*;
use std::time::{Duration, Instant};

fn app_at(root: &Path) -> App {
    App {
        root: root.to_path_buf(),
        token: "t".repeat(32),
        port: 0,
        charts: Charts::default(),
        snapshots: Snapshots::new(root),
        projections: Projections::installed(),
    }
}

fn get(app: &App, path: &str, query: &[(&str, &str)]) -> Value {
    let query = query.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    app.route(&Method::Get, path, &query, &Value::Null)
        .unwrap_or_else(|error| panic!("{path}: {}", error.message))
}

fn post(app: &App, path: &str, body: &Value) -> Value {
    app.route(&Method::Post, path, &BTreeMap::new(), body)
        .unwrap_or_else(|error| panic!("{path}: {}", error.message))
}

fn with_sql_trace<T>(conn: &mut rusqlite::Connection, run: impl FnOnce(&rusqlite::Connection) -> T) -> (T, Vec<String>) {
    use std::cell::RefCell;
    thread_local! {
        static STATEMENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    fn trace(sql: &str) {
        STATEMENTS.with_borrow_mut(|statements| statements.push(sql.to_string()));
    }
    conn.trace(Some(trace));
    let answer = run(conn);
    conn.trace(None);
    (answer, STATEMENTS.with_borrow_mut(std::mem::take))
}

/// The n-th Side label, 1 = a, 27 = aa (the archive's order).
fn label(mut n: usize) -> String {
    let mut s = String::new();
    while n > 0 {
        n -= 1;
        s.insert(0, (b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    s
}

/// A Literature tree `bk` whose Term list `bk/1` has `heads` rows and as many Term heads
/// `bk/1|a`, `bk/1|b`, …, and a Regular Card `bk/2` that uses the fifth Term. Written straight
/// into the table: the gates are not under test, and a thousand gated writes would take minutes.
fn archive_with_term_list(heads: usize) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    crate::initialize_database(temp.path()).expect("initialize");
    let conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.unchecked_transaction().expect("seed term fixtures");
    let insert = |location: Option<&str>, key: Option<&str>, lit: bool, text: &str, card_type: &str, name: Option<&str>| {
        tx.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, term_name)
             VALUES(?1, ?2, 0, ?3, ?4, ?5, 'agent', ?6, ?7)",
            rusqlite::params![location, key, lit, lit.then_some("@book{bk, title={B}}"), text, card_type, name],
        )
        .unwrap();
    };
    insert(None, Some("bk"), true, "# 书\n\n索引。\n", "idea", None);
    let mut table = String::from("# 术语表\n\n术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n");
    for n in 1..=heads {
        table.push_str(&format!("| 术语{n} | — | 意思{n} | §{n} |\n"));
    }
    insert(Some("bk/1"), None, false, &table, "term", None);
    for n in 1..=heads {
        let name = format!("术语{n}");
        insert(Some(&format!("bk/1|{}", label(n))), None, false, &format!("# {name}\n\n{name}的定义。\n"), "term", Some(&name));
    }
    insert(Some("bk/2"), None, false, "# 一张卡\n\n这里用到[[术语5@bk/1|e]]。\n", "idea", None);
    crate::coord::sync_raw_seeded_cards_for_test(&tx).expect("register the seeded filings");
    tx.commit().expect("commit term fixtures");
    temp
}

/// #250: a Term link's meaning comes from its own list row, and the first Card that renders a
/// Term link on a fresh Snapshot does not wait for a parse of the list per head. Before #250 the
/// build parsed the whole table once per head: 40 s for atkinson's 748 heads.
#[test]
fn a_term_link_shows_its_meaning_without_a_parse_per_head() {
    let temp = archive_with_term_list(1000);
    let app = app_at(temp.path());
    // Read the Snapshot first, through a Card with no Term link, so only the meanings are timed.
    get(&app, "/api/card", &[("at", "bk/1|a")]);
    let start = Instant::now();
    let card = get(&app, "/api/card", &[("at", "bk/2")]);
    let took = start.elapsed();
    let html = card["html"].as_str().unwrap();
    assert!(html.contains("data-meaning=\"意思5\""), "{html}");
    assert!(took < Duration::from_millis(500), "the first Term-linked Card took {took:?}");
}

/// A small Literature tree `bk` (a Term list of three heads and the Card `bk/2`), for the
/// Snapshot cache tests.
fn small_archive() -> tempfile::TempDir {
    archive_with_term_list(3)
}

/// One change through Card operations, as another client would make it.
fn edit_elsewhere(root: &Path, title: &str) {
    crate::ops::edit(
        root,
        Access::Owner,
        "bk/2",
        Some(&format!("# {title}\n\n这里用到[[术语2@bk/1|b]]。\n")),
        TypeChange::default(),
        None,
    )
    .unwrap();
}

/// Run `read` on its own thread and answer what it returned within `patience`, or `None`.
fn within<T: Send + 'static>(patience: Duration, read: impl FnOnce() -> T + Send + 'static) -> (Option<T>, thread::JoinHandle<()>, std::sync::mpsc::Receiver<T>) {
    let (send, receive) = std::sync::mpsc::channel();
    let handle = thread::spawn(move || {
        let _ = send.send(read());
    });
    let answer = receive.recv_timeout(patience).ok();
    (answer, handle, receive)
}

/// #251: the cache's lock is a read lock. While one reader builds the changed Snapshot, the
/// others are answered from the previous one at once, instead of waiting behind the build. The
/// build ends with the change, and the next read gets it.
#[test]
fn reads_during_a_rebuild_are_answered_from_the_previous_snapshot() {
    let temp = small_archive();
    let snapshots = Arc::new(Snapshots::new(temp.path()));
    let before = snapshots.get().unwrap();
    edit_elsewhere(temp.path(), "改过的卡");
    // Hold every build at its start, as a slow read of a large box would.
    let gate = snapshots.build_gate.lock().unwrap();
    let builder = {
        let snapshots = Arc::clone(&snapshots);
        thread::spawn(move || snapshots.get().unwrap())
    };
    let start = Instant::now();
    while !snapshots.building() {
        assert!(start.elapsed() < Duration::from_secs(5), "the builder never started");
        thread::sleep(Duration::from_millis(5));
    }
    let (stale, _, _) = within(Duration::from_secs(2), {
        let snapshots = Arc::clone(&snapshots);
        move || snapshots.get().unwrap()
    });
    let stale = stale.expect("a read during a build waited for it");
    assert!(Arc::ptr_eq(&stale, &before), "the previous Snapshot answers");
    // A read that needs the change waits for the build, and is not answered before it ends.
    let (early, waiter, late) = within(Duration::from_millis(300), {
        let snapshots = Arc::clone(&snapshots);
        move || snapshots.fresh().unwrap()
    });
    assert!(early.is_none(), "a fresh read must wait for the build");
    drop(gate);
    let built = builder.join().unwrap();
    assert_eq!(built.title("bk/2"), "改过的卡");
    let fresh = late.recv_timeout(Duration::from_secs(5)).expect("the fresh read ends with the build");
    waiter.join().unwrap();
    assert!(Arc::ptr_eq(&fresh, &built));
    assert!(Arc::ptr_eq(&snapshots.get().unwrap(), &built), "the next read gets the change");
}

/// #251: a Card the previous Snapshot lacks is not refused while a build is running: its read
/// waits for the build and opens the new Card.
#[test]
fn a_card_created_elsewhere_opens_while_a_rebuild_runs() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    get(&app, "/api/card", &[("at", "bk/2")]);
    crate::ops::create_successor(
        temp.path(),
        Access::Owner,
        crate::ops::Successor::Direct,
        "bk/2",
        CardType::Idea,
        None,
        "# 新卡\n\n新的。\n",
    )
    .unwrap();
    let gate = app.snapshots.build_gate.lock().unwrap();
    let builder = {
        let app = Arc::clone(&app);
        thread::spawn(move || get(&app, "/api/overview", &[]))
    };
    let start = Instant::now();
    while !app.snapshots.building() {
        assert!(start.elapsed() < Duration::from_secs(5), "the builder never started");
        thread::sleep(Duration::from_millis(5));
    }
    let (_, reader, answer) = within(Duration::from_millis(100), {
        let app = Arc::clone(&app);
        move || get(&app, "/api/card", &[("at", "bk/3")])
    });
    drop(gate);
    builder.join().unwrap();
    let card = answer.recv_timeout(Duration::from_secs(5)).expect("the new Card's read ends");
    reader.join().unwrap();
    assert_eq!(card["title"], "新卡");
}

/// #252: writes have their own lane. While another client holds the edit lock and five POSTs
/// wait for it (more than the GUI's request threads), a Card read is answered at once; when the
/// lock is released every POST is answered, one at a time.
#[test]
fn reads_are_answered_while_writes_wait_for_the_edit_lock() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    let temp = small_archive();
    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind"));
    let port = server.server_addr().to_ip().expect("ip").port();
    let mut app = app_at(temp.path());
    app.port = port;
    let token = app.token.clone();
    let pool = serve(&server, Arc::new(app)).expect("request threads");
    let held = crate::acquire_edit_lock(temp.path(), "another client").expect("edit lock");
    let mut writes = Vec::new();
    for n in 0..5 {
        let mut post = TcpStream::connect(("127.0.0.1", port)).unwrap();
        post.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        // Each write continues the one before it, so the writes succeed only in arrival order.
        let body = json!({ "kind": "direct", "at": format!("bk/{}", 2 + n), "text": format!("# 写{n}\n\n正文。\n") }).to_string();
        write!(
            post,
            "POST /api/create HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-ZT-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        post.flush().unwrap();
        writes.push(post);
        // Let this POST reach the lane before the next is sent: arrival order is send order.
        thread::sleep(Duration::from_millis(60));
    }
    thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    let mut read = TcpStream::connect(("127.0.0.1", port)).unwrap();
    read.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(read, "GET /api/card?at=bk%2F2 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-ZT-Token: {token}\r\nConnection: close\r\n\r\n").unwrap();
    let mut answer = String::new();
    read.read_to_string(&mut answer).expect("the read is answered while writes wait");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(started.elapsed() < Duration::from_secs(2), "the read waited {:?}", started.elapsed());
    drop(held);
    for mut post in writes {
        let mut answer = String::new();
        post.read_to_string(&mut answer).expect("each write is answered");
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    }
    // The writes went one at a time, in arrival order.
    let app = app_at(temp.path());
    for n in 0..5 {
        assert_eq!(get(&app, "/api/card", &[("at", &format!("bk/{}", 3 + n))])["title"], format!("写{n}"));
    }
    pool.stop();
}

/// #251/#252: a POST's own change is what the page reads next: after a write is answered, a
/// read never gets a Snapshot from before it, even while another reader's build is running.
#[test]
fn a_read_after_a_gui_write_sees_the_write() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    get(&app, "/api/card", &[("at", "bk/2")]);
    let body = json!({ "kind": "direct", "at": "bk/2", "text": "# 页面写的\n\n正文。\n" });
    if let Err(error) = app.answer_write(&Method::Post, "/api/create", &Default::default(), &body) {
        panic!("the write: {}", error.message);
    }
    let gate = app.snapshots.build_gate.lock().unwrap();
    let builder = {
        let app = Arc::clone(&app);
        thread::spawn(move || get(&app, "/api/overview", &[]))
    };
    let start = Instant::now();
    while !app.snapshots.building() {
        assert!(start.elapsed() < Duration::from_secs(5), "the builder never started");
        thread::sleep(Duration::from_millis(5));
    }
    let (_, reader, answer) = within(Duration::from_millis(100), {
        let app = Arc::clone(&app);
        move || get(&app, "/api/tree", &[("id", "bk")])
    });
    drop(gate);
    builder.join().unwrap();
    let tree = answer.recv_timeout(Duration::from_secs(5)).expect("the read ends");
    reader.join().unwrap();
    assert!(tree.to_string().contains("页面写的"), "the read after the write sees it");
}

use super::large_tree_tests::layout_js;

/// #254: two moves whose answers arrive in reverse order end on the second Card: an answer to a
/// request that is no longer the latest is dropped.
#[test]
fn the_page_applies_only_the_answer_to_its_latest_move() {
    let Some(out) = layout_js(
        "await (async () => {
           const seq = L.latestOnly(); const shown = [];
           const answer = (card, ms) => new Promise((r) => setTimeout(() => r(card), ms));
           const move = async (to, ms) => { const n = seq.begin(); const card = await answer(to, ms); if (seq.isLatest(n)) shown.push(card); };
           await Promise.all([move('hansen2021demand/1', 60), move('hart1995firms/1', 10)]);
           return shown;
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out, json!(["hart1995firms/1"]));
}

/// #254: a Card that has not arrived after 300 ms is marked pending, and after 5 s the reader
/// also names what it waits for.
#[test]
fn a_slow_card_is_marked_pending_then_named() {
    let Some(out) = layout_js("[0, 299, 300, 4999, 5000, 30000].map((ms) => L.pendingStage(ms))") else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out, json!(["none", "none", "pending", "pending", "slow", "slow"]));
}

/// #254: `loadPointer` aborts the request it supersedes, drops a late answer (Card and tree), and
/// shows the pending mark from `pendingStage`; a dropped answer never toasts or falls back.
#[test]
fn load_pointer_applies_only_its_latest_answer() {
    let start = APP_JS.find("async function route()").expect("route");
    let load = &APP_JS[start..start + APP_JS[start..].find("\n  }\n").unwrap()];
    for needle in [
        "const seq = pointerLoads.begin();",
        "new AbortController()",
        "pointerAbort.abort()",
        "pointerLoads.isLatest(seq)",
        "showPending(",
    ] {
        assert!(load.contains(needle), "route lacks `{needle}`:\n{load}");
    }
    let checks = load.matches("if (!current()) return;").count();
    assert!(checks >= 3, "after the Card answer, its error and the tree answer: {checks}");
    let catch = &load[load.rfind("} catch (error) {").expect("the error path")..];
    assert!(
        catch.find("if (!current()) return;").unwrap() < catch.find("fail(error);").unwrap(),
        "a superseded request never toasts: {catch}"
    );
    assert!(APP_JS.contains("async function api(path, body, signal"), "api passes a signal to fetch");
    assert!(APP_CSS.contains(".reader.pending"), "the pending reader has its look");
}

/// `bk` with 60 Cards that link `bk/2` and 55 that use the Term `bk/1|a`, plus `bk/1|b` linked
/// by three Cards of its own tree.
fn archive_with_many_inbound() -> tempfile::TempDir {
    let temp = archive_with_term_list(3);
    let conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.unchecked_transaction().expect("seed inbound fixtures");
    for n in 0..60 {
        let tail = if n < 55 { "这里用到[[术语1@bk/1|a]]。" } else { "" };
        let near = if n < 3 { " 见[[bk/1|b]]。" } else { "" };
        tx.execute(
            "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type) VALUES(?1, 0, 0, ?2, 'agent', 'idea')",
            rusqlite::params![format!("bk/{}", 3 + n), format!("# 卡{n}\n\n参见[[bk/2]]。{tail}{near}\n")],
        )
        .unwrap();
    }
    crate::coord::sync_raw_seeded_cards_for_test(&tx).expect("register the seeded filings");
    tx.commit().expect("commit inbound fixtures");
    temp
}

/// #255: a Card answer carries at most fifty inbound, Reverse-link and Term-use entries with
/// their counts, the in-tree inbound sources the Map's arcs need when there are at most sixteen,
/// and the stored text only when asked. `inbound=all` and `text=1` give everything.
#[test]
fn a_card_answer_is_lean_until_the_reader_asks_for_more() {
    let temp = archive_with_many_inbound();
    let app = app_at(temp.path());
    let card = get(&app, "/api/card", &[("at", "bk/2")]);
    assert!(card.get("text").is_none(), "the stored text comes on request");
    assert_eq!(card["inbound"].as_array().unwrap().len(), 50);
    assert_eq!(card["reverse_links"].as_array().unwrap().len(), 50);
    assert_eq!((card["inbound_count"].clone(), card["reverse_count"].clone()), (json!(60), json!(60)));
    assert_eq!(card["inbound_near"], Value::Null, "more than sixteen in-tree sources draw no arcs");
    let all = get(&app, "/api/card", &[("at", "bk/2"), ("inbound", "all"), ("text", "1")]);
    assert_eq!(all["inbound"].as_array().unwrap().len(), 60);
    assert_eq!(all["reverse_links"].as_array().unwrap().len(), 60);
    assert!(all["text"].as_str().unwrap().contains("# 一张卡"), "{}", all["text"]);

    let head = get(&app, "/api/card", &[("at", "bk/1|a")]);
    assert_eq!(head["term_uses"].as_array().unwrap().len(), 50);
    assert_eq!(head["term_use_count"], 55);
    let head = get(&app, "/api/card", &[("at", "bk/1|a"), ("inbound", "all")]);
    assert_eq!(head["term_uses"].as_array().unwrap().len(), 55);

    let near = get(&app, "/api/card", &[("at", "bk/1|b")]);
    assert_eq!(near["inbound_near"], json!(["bk/3", "bk/4", "bk/5"]));
}

#[test]
fn overview_counts_broken_occurrences_and_keeps_summaries_lazy() {
    let temp = small_archive();
    let conn = crate::open_db(temp.path()).unwrap();
    conn.execute(
        "UPDATE cards SET text = ?1 WHERE location = 'bk/2'",
        ["# Source\n\n[[Gone]] and [[Gone]], alongside [[term@bk/2]] and [[bk/1]].\n"],
    ).unwrap();
    let app = app_at(temp.path());
    let overview = get(&app, "/api/overview", &[]);
    let snapshot = app.snapshot().unwrap();
    let count = snapshot.lifecycle.broken_link_count().unwrap();
    assert_eq!(count, 3);
    assert_eq!(count, snapshot.lifecycle.broken_links().unwrap().len());
    assert_eq!(overview["broken"], json!(count));
    assert!(!snapshot.summaries_initialized());
    assert_eq!(overview["trees"][0]["fingerprint"], snapshot.tree_prints()["bk"]);
}

/// #255: the overview follows Lock changes and only needs the active Lock badges.
#[test]
fn the_locks_fingerprint_moves_with_the_locks_only() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let overview = || get(&app, "/api/overview", &[]);
    let before = overview();
    let healthy = json!({"ok": true, "fault_count": 0, "latched_count": 0});
    assert!(before["locks"].as_str().is_some_and(|print| print.len() == 24));
    assert_eq!(before["active_locks"], json!([]));
    assert_eq!(before["lock_integrity"], healthy);
    edit_elsewhere(temp.path(), "又改了");
    let after_edit = overview();
    for field in ["locks", "active_locks", "lock_integrity"] {
        assert_eq!(after_edit[field], before[field]);
    }
    let (other, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Other\n\nBody.\n").unwrap();

    let mut conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.transaction().unwrap();
    crate::link_index::rebuild(&tx).unwrap();
    tx.commit().unwrap();
    let apply = |path, mut body: Value| {
        let plan = post(&app, path, &body);
        body["confirm"] = plan["confirm"].clone();
        body["plan_hash"] = plan["plan"]["plan_hash"].clone();
        let answer = post(&app, path, &body);
        assert_eq!(answer["applied"], true, "{answer}");
        answer["lock"]["lock_id"].clone()
    };
    let topic_id = apply("/api/lock", json!({"root": other}));
    let topic_locked = overview();
    assert_eq!(topic_locked["active_locks"][0]["lock_id"], topic_id);
    assert_eq!(topic_locked["active_locks"][0]["root"], other);
    assert_eq!(topic_locked["active_locks"][0]["tree"], crate::tree_id(&other));
    apply("/api/unlock", json!({"lock_id": topic_id}));

    let id = apply("/api/lock", json!({"root": "bk"}));
    let locked = overview();
    assert_ne!(locked["locks"], after_edit["locks"]);
    assert_eq!(locked["active_locks"][0]["lock_id"], id);
    assert_eq!(locked["active_locks"][0]["root"], "bk");
    assert_eq!(locked["active_locks"][0]["tree"], "bk");
    assert_eq!(locked["active_locks"][0]["seal_intact"], true);
    assert_eq!(locked["lock_integrity"], healthy);

    apply("/api/lock/note", json!({"lock_id": id, "note": "Reviewed"}));
    let noted = overview();
    assert_ne!(noted["locks"], locked["locks"]);
    assert_eq!(noted["active_locks"][0]["note"], "Reviewed");
    assert_eq!(noted["active_locks"][0]["seal"], locked["active_locks"][0]["seal"]);
    assert_eq!(noted["lock_integrity"], healthy);
    ops::edit(temp.path(), ACCESS, &other, Some("# Edited\n\nBody.\n"), TypeChange::default(), None).unwrap();
    let edited_elsewhere = overview();
    for field in ["locks", "active_locks", "lock_integrity"] {
        assert_eq!(edited_elsewhere[field], noted[field]);
    }

    // Even an event that leaves the Lock row alone changes the history fingerprint.
    conn.execute(
        "INSERT INTO lock_events(lock_id, action, at, detail) VALUES (?1, 'reseal', 'now', '{}')",
        [id.as_i64().unwrap()],
    ).unwrap();
    let resealed = overview();
    assert_ne!(resealed["locks"], noted["locks"]);
    assert_eq!(resealed["active_locks"], noted["active_locks"]);

    conn.execute_batch("DROP TRIGGER lock_no_change").unwrap();
    let faulted = overview();
    assert_ne!(faulted["locks"], resealed["locks"]);
    assert_eq!(faulted["active_locks"][0]["seal_intact"], false);
    assert_eq!(faulted["lock_integrity"]["ok"], false);
    assert!(faulted["lock_integrity"]["fault_count"].as_u64().unwrap() > 0);
    crate::tree_lock::startup_guard(&conn).unwrap();
    let latched = overview();
    assert_ne!(latched["locks"], faulted["locks"]);
    assert_eq!(latched["active_locks"][0]["seal_intact"], false);
    assert_eq!(latched["lock_integrity"]["fault_count"], 0);
    assert!(latched["lock_integrity"]["latched_count"].as_u64().unwrap() > 0);

    apply("/api/unlock", json!({"lock_id": id}));
    let unlocked = overview();
    assert_ne!(unlocked["locks"], latched["locks"]);
    assert_ne!(unlocked["locks"], before["locks"], "history still has a generation");
    assert_eq!(unlocked["active_locks"], json!([]));
    assert_eq!(unlocked["lock_integrity"], healthy);
    let (summary, statements) = with_sql_trace(&mut conn, |conn| crate::tree_lock::active_summary(conn).unwrap());
    assert_eq!(unlocked["locks"], summary.fingerprint);
    assert!(statements.iter().any(|sql| sql.contains("MAX(event_id), COUNT(*)")));
    assert!(!statements.iter().any(|sql| sql.contains("FROM lock_events") && sql.contains("detail")));
    assert!(!statements.iter().any(|sql| sql.contains("FROM cards")));
}

#[test]
fn active_lock_summary_handles_an_archive_without_lock_tables() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL)").unwrap();
    let summary = crate::tree_lock::active_summary(&conn).unwrap();
    assert!(summary.active_locks.is_empty());
    assert_eq!(summary.integrity, json!({"ok": false, "fault_count": 1, "latched_count": 0}));
    assert_eq!(summary.fingerprint.len(), 24);
}

#[test]
fn card_sides_are_bounded_to_immediate_children_in_snapshot_order() {
    let temp = small_archive();
    let mut conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.transaction().unwrap();
    let mut children: Vec<_> = (1..=27).map(|n| format!("bk/2|{}", label(n))).collect();
    children.extend(["bk/2|z|z".to_string(), "bk/2|z|aa".to_string()]);
    for at in &children {
        tx.execute(
            "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type)
             VALUES (?1, 0, 0, '# Side', 'agent', 'idea')",
            [at],
        ).unwrap();
    }
    crate::coord::sync_raw_seeded_cards_for_test(&tx).unwrap();
    tx.commit().unwrap();
    let app = app_at(temp.path());
    let first = get(&app, "/api/card", &[("at", "bk/2|z")]);
    assert_eq!(first["sides_count"], 2);
    assert_eq!(first["sides"].as_array().unwrap().len(), 1);
    assert_eq!(first["sides"][0]["address"], "bk/2|z|aa");
    let all = get(&app, "/api/card", &[("at", "bk/2"), ("sides", "all")]);
    assert_eq!(all["sides_count"], 27);
    let addresses: Vec<_> = all["sides"].as_array().unwrap().iter()
        .map(|side| side["address"].as_str().unwrap()).collect();
    let mut expected: Vec<_> = children[..27].iter().map(String::as_str).collect();
    expected.sort();
    assert_eq!(addresses, expected);

    let mut snapshot = Snapshot::read(temp.path()).unwrap();
    snapshot.cards.clear(); // The address index alone answers Side navigation.
    assert_eq!(json!(snapshot.sides(&snapshot.by_address["bk/2"])), all["sides"]);
    assert!(snapshot.sides(&snapshot.by_address["bk"]).is_empty());
}

#[test]
fn card_places_include_repeated_stations_without_loading_a_tree_shape() {
    let temp = small_archive();
    {
        let conn = crate::open_db(temp.path()).unwrap();
        crate::regenerate_reverse_links_tx(&conn).unwrap();
        crate::link_index::rebuild(&conn).unwrap();
    }
    let connection = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let tree = connection("create_connection_tree", json!({"title": "Map", "workspace": "human"}));
    let host = tree["tree"].as_str().unwrap();
    let first = connection("add_coordinate", json!({
        "tree": host, "parent_coord_id": tree["root_coord_id"], "edge": "direct", "target_at": "bk/2",
    }));
    let second = connection("add_coordinate", json!({
        "tree": host, "parent_coord_id": first["coord_id"], "edge": "direct", "target_at": "bk/2",
        "gloss": "Read again",
    }));
    let app = app_at(temp.path());
    assert!(get(&app, "/api/card", &[("at", "bk/2")]).get("places").is_none());
    let card = get(&app, "/api/card", &[("at", "bk/2"), ("places", "1")]);
    let card_id = card["card_id"].as_str().unwrap();
    let places = card["places"].as_array().unwrap();
    assert_eq!(places.len(), 3);
    assert_eq!(places[0]["coord"], "bk/2");
    assert_eq!(places[0]["is_filing"], true);
    assert_eq!(places[0]["places"], 3);
    assert_eq!(places[0]["repeat_count"], 1);
    assert_eq!(places[1]["coord_id"], first["coord_id"]);
    assert_eq!(places[2]["coord_id"], second["coord_id"]);
    assert_eq!(places[2]["gloss"], "Read again");
    for (index, place) in places[1..].iter().enumerate() {
        assert_eq!(place["coord"], format!("{host}/{}", index + 1));
        assert_eq!(place["coord_id"], place["placement_id"]);
        assert_eq!(place["tree"], host);
        assert_eq!(place["host"], host);
        assert_eq!(place["tree_role"], "connection");
        assert_eq!(place["host_workspace"], "human");
        assert_eq!(place["is_filing"], false);
        assert_eq!(place["can_edit_coordinate"], true);
        assert_eq!(place["can_edit_placement"], true);
        assert_eq!(place["status"], "live");
        assert_eq!(place["places"], 3);
        assert_eq!(place["repeat_count"], 2);
        assert_eq!(place["card_id"], card_id);
    }

    let mut conn = crate::open_existing_db(temp.path()).unwrap();
    let (lightweight, statements) = with_sql_trace(&mut conn, |conn| {
        crate::connection::card_places_lightweight(conn, ACCESS, card_id).unwrap()
    });
    assert_eq!(places, &lightweight);
    assert!(statements.iter().any(|sql| sql.contains("FROM coordinates WHERE card_id =")));
    assert!(!statements.iter().any(|sql| sql.contains("FROM coordinates WHERE tree_id =")));
    let agent = crate::connection::card_places_lightweight(&conn, Access::Agent, card_id).unwrap();
    assert_eq!(agent[0]["can_edit_coordinate"], true);
    assert_eq!(agent[1]["can_edit_coordinate"], false);

    let tree = get(&app, "/api/tree", &[("id", host)]);
    assert_eq!(tree["coordinate_cards"]["bk/2"]["title"], card["title"]);
    assert!(tree["coordinates"].as_array().unwrap().iter().all(|row| row.get("title").is_none()));
    assert_eq!(tree["coordinates"][1]["home_address"], "bk/2");
    let (elsewhere, crossings) = crate::connection::tree_coordinates(&conn, host).unwrap();
    assert_eq!(tree["elsewhere"], elsewhere);
    assert_eq!(tree["crossings"], crossings);
    let tree_id = crate::coord::resolve_any_tree(&conn, host).unwrap().tree_id;
    let shape_query = format!("FROM coordinates WHERE tree_id = '{tree_id}' ORDER BY coord_id");
    let snapshot = app.snapshot().unwrap();
    let (_, statements) = with_sql_trace(&mut conn, |conn| {
        App::map_coordinates(conn, &snapshot, host).unwrap()
    });
    assert_eq!(statements.iter().filter(|sql| sql.contains(&shape_query)).count(), 1);

    let path = format!("{host}/2");
    let bookmark = format!("place:{}", second["coord_id"].as_str().unwrap());
    for target in [&path, &bookmark] {
        let resolved = get(&app, "/api/resolve", &[("at", target)]);
        assert_eq!(resolved["exists"], true);
        assert_eq!(resolved["coord_id"], second["coord_id"]);
    }
    let plan = post(&app, "/api/delete", &json!({"at": "bk/2"}));
    post(&app, "/api/delete", &json!({
        "at": "bk/2", "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
    }));
    let missing = get(&app, "/api/tree", &[("id", host)]);
    assert_eq!(missing["coordinates"][1]["status"], "missing");
    assert_eq!(missing["coordinates"][1]["home_address"], "bk/2");
    assert_eq!(missing["coordinates"][1]["title"], card["title"]);
}

#[test]
fn resolve_accepts_addresses_handles_and_batches_and_finds_ancestors() {
    let temp = small_archive();
    {
        let conn = crate::open_db(temp.path()).unwrap();
        crate::regenerate_reverse_links_tx(&conn).unwrap();
        crate::link_index::rebuild(&conn).unwrap();
    }
    let app = app_at(temp.path());
    let topic = post(&app, "/api/create", &json!({"kind": "topic", "workspace": "agent", "text": "# Topic\n\nBody.\n"}));
    let root = topic["address"].as_str().unwrap();
    let to = crate::direct_successor(root).unwrap();
    let connection = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let tree = connection("create_connection_tree", json!({"title": "Alias source", "workspace": "agent"}));
    let host = tree["tree"].as_str().unwrap();
    connection("create_connection_card", json!({
        "tree": host, "parent_coord_id": tree["root_coord_id"], "title": "Promoted", "body": "Body.",
    }));
    let alias = format!("{host}#1");
    let plan = connection("promote_card", json!({"at": alias, "to": to}));
    connection("promote_card", json!({
        "at": alias, "to": to, "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
        "expected_revision": plan["expected_revision"],
    }));

    let plain = get(&app, "/api/resolve", &[("at", "bk/2")]);
    assert_eq!(plain, json!({
        "exists": true, "address": "bk/2", "workspace": "agent", "title": "一张卡",
        "kind": "regular", "tree": "bk", "summary": null,
    }));
    let found = get(&app, "/api/resolve", &[("at", &alias), ("summary", "1")]);
    assert_eq!(found["exists"], true);
    assert_eq!(found["address"], to);
    assert_eq!(found["title"], "Promoted");
    assert_eq!(found["summary"]["address"], to);
    let missing = get(&app, "/api/resolve", &[("at", "bk/4|a|1")]);
    assert_eq!(missing, json!({"exists": false, "address": "bk/4|a|1", "ancestor": "bk/2"}));
    let batch = get(&app, "/api/resolve", &[("ats", &format!("bk/2,{alias},bk/4|a|1"))]);
    assert_eq!(batch["resolved"]["bk/2"]["address"], "bk/2");
    assert_eq!(batch["resolved"][alias.as_str()], found["summary"]);
    assert_eq!(batch["resolved"]["bk/4|a|1"], Value::Null);
    let too_many = std::iter::repeat_n("bk/2", 401).collect::<Vec<_>>().join(",");
    let query = BTreeMap::from([("ats".to_string(), too_many)]);
    assert_eq!(api_response(app.route(&Method::Get, "/api/resolve", &query, &Value::Null)).0, 400);
    assert!(!app.snapshot().unwrap().summaries_initialized());
}

#[test]
fn sky_uses_compact_snapshot_order_and_preserves_mixed_edges() {
    let temp = small_archive();
    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nBody.\n").unwrap();
    let conn = crate::open_db(temp.path()).unwrap();
    conn.execute(
        "UPDATE cards SET text = ?1 WHERE location = 'bk/2'",
        [format!("# Source\n\n[[one@bk/1|a]] [[{topic}]] [[bk/1|a]] [[two@bk/1|b]] [[Gone]] [[again@bk/1|a]].\n")],
    ).unwrap();
    let app = app_at(temp.path());
    let sky = get(&app, "/api/sky", &[]);
    let snapshot = app.snapshot().unwrap();
    assert!(!snapshot.summaries_initialized());
    assert_eq!(sky["archive_revision"], snapshot.revision());
    let trees = sky["trees"].as_array().unwrap();
    assert_eq!(trees.len(), 2);
    assert_eq!(trees[0], json!({
        "tree": crate::tree_id(&topic), "root": topic, "workspace": "human",
        "kind": "topic", "title": "Topic", "count": 1,
    }));
    assert_eq!(trees[1], json!({
        "tree": "bk", "root": "bk", "workspace": "agent", "kind": "literature", "title": "书", "count": 6,
    }));
    let nodes = sky["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), snapshot.cards.len());
    for (node, card) in nodes.iter().zip(&snapshot.cards) {
        assert_eq!(node.as_array().unwrap().len(), 8);
        assert_eq!(node[1], card.address);
    }
    let index = |address: &str| nodes.iter().position(|node| node[1] == address).unwrap();
    let a = index("bk/1|a");
    let b = index("bk/1|b");
    let list = index("bk/1");
    assert_eq!(nodes[a], json!([1, "bk/1|a", list, "side", 1, "术语1", [], []]));
    assert_eq!(nodes[index("bk/2")], json!([1, "bk/2", list, "direct", 0, "Source", [a, index(&topic)], [a, b]]));
}

/// #255: the page reads the Locks only when the overview's fingerprint moved, draws the Map's
/// inbound arcs from `inbound_near`, and fetches what the lean answer leaves out when the reader
/// asks for it: the stored text for the writing desk and the Stored Markdown fold, and every
/// inbound entry for `+N more` and the Term uses.
#[test]
fn the_page_reads_what_the_lean_answer_leaves_out_on_request() {
    let start = APP_JS.find("  function refresh(").expect("refresh");
    let refresh = &APP_JS[start..start + APP_JS[start..].find("\n  }\n").unwrap()];
    assert!(!refresh.contains("api('locks')"), "refresh never reads /api/locks on boot or poll");
    assert!(APP_JS.contains("|| overview.locks !== state.locksPrint) await refresh(overview);"));
    assert!(!refresh.contains("api('overview'), api('spreads'), api('locks')"), "no Locks read on every refresh");
    assert!(APP_JS.contains("card.inbound_near"), "the Map's arcs come from inbound_near");
    for needle in [
        "async function cardWith(card, part)",
        "card = await cardWith(card, 'text');",
        "(await cardWith(card, 'text')).text",
        "referredBy(await cardWith(card, 'inbound'))",
        "(await cardWith(card, 'inbound')).term_uses",
        "if (overview.locks !== state.locksPrint) state.locks = null;",
        "state.locksPrint = overview.locks;",
        "state.locks = await api('locks');",
        "if (!lockFlight) state.locks = null;",
    ] {
        assert!(APP_JS.contains(needle), "app.js lacks `{needle}`");
    }
}

#[test]
fn a_math_unit_and_its_parts_answer_fast_with_multi_level_model_part_citers() {
    let temp = tempfile::tempdir().expect("tempdir");
    crate::initialize_database(temp.path()).expect("initialize");
    let mut conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.transaction().unwrap();
    tx.execute(
        "INSERT INTO cards(citation_key, is_topic, is_lit, bibtex, text, workspace, card_type)
         VALUES ('bk', 0, 1, '@book{bk, title={B}}', '# Book', 'agent', 'idea')",
        [],
    )
    .unwrap();
    let model = |at: &str, form: Option<&str>, facet: Option<&str>, text: &str| {
        tx.execute(
            "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type, math_form, model_facet)
             VALUES (?1, 0, 0, ?2, 'agent', 'model', ?3, ?4)",
            rusqlite::params![at, text, form, facet],
        )
        .unwrap();
    };
    model(
        "bk/1",
        Some("definition"),
        None,
        "# 定义\n\n(H1) 条件。\n- (C1) 定义条款。",
    );
    model("bk/1|a", None, Some("例子"), "# 例子\n\n满足 (H1)。");
    model(
        "bk/1|b",
        None,
        Some("非例"),
        "# 非例\n\n依赖 [[bk/1]]。不满足 (C1)。",
    );
    for n in 2..=9 {
        model(
            &format!("bk/{n}"),
            Some("theorem"),
            None,
            &format!("# 定理 {n}"),
        );
        for (side, facet) in [("a", "前提"), ("b", "证明：第一步")] {
            model(
                &format!("bk/{n}|{side}"),
                None,
                Some(facet),
                &format!("# {facet}\n\n依赖 [[bk/1]]。"),
            );
        }
    }
    for n in 10..=19 {
        let premise = 2 + (n - 10) % 4;
        model(
            &format!("bk/{n}"),
            Some("theorem"),
            None,
            &format!("# 定理 {n}"),
        );
        model(
            &format!("bk/{n}|a"),
            None,
            Some("证明：第一步"),
            &format!("# 证明\n\n依赖 [[bk/{premise}]]。"),
        );
    }
    let members = (1..=9)
        .map(|n| format!("- [[bk/{n}]]\n"))
        .collect::<Vec<_>>()
        .join("");
    model(
        "bk/20",
        Some("theory"),
        None,
        &format!("# 理论\n\n**结构**：\n{members}"),
    );
    for n in 21..=320 {
        model(&format!("bk/{n}"), None, None, &format!("# 模型 {n}\n\n模型陈述。"));
        model(&format!("bk/{n}|a"), None, Some("设定"), "# 设定\n\n模型设定。");
    }
    crate::coord::sync_raw_seeded_cards_for_test(&tx).expect("register the seeded filings");
    tx.commit().unwrap();

    let app = app_at(temp.path());
    get(&app, "/api/card", &[("at", "bk")]); // Warm the Snapshot before the first Model read.
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.model_index_builds(), 0);
    assert_eq!(snapshot.math_index_builds(), 0);
    assert_eq!(snapshot.citers_builds(), 0);

    let start = Instant::now();
    let non_example = get(&app, "/api/card", &[("at", "bk/1|b")]);
    let took = start.elapsed();
    // The definition and its eight citers each need a vector, including empty vectors.
    assert_eq!(snapshot.citers_builds(), 9);
    let head = get(&app, "/api/card", &[("at", "bk/1")]);
    let warm_start = Instant::now();
    let example = get(&app, "/api/card", &[("at", "bk/1|a")]);
    let warm_took = warm_start.elapsed();
    let theory = get(&app, "/api/card", &[("at", "bk/20")]);
    assert_eq!(snapshot.model_index_builds(), 1);
    assert_eq!(snapshot.math_index_builds(), 1);
    assert_eq!(snapshot.citers_builds(), 9);

    let math = &head["model"]["math"];
    assert_eq!(math["labels"], json!(["H1", "C1"]));
    assert_eq!(math["load"], 8);
    for card in [&example, &non_example] {
        assert_eq!(card["model"]["head"]["address"], "bk/1");
        assert_eq!(&card["model"]["math"], math);
    }
    let order = theory["model"]["math"]["order"]
        .as_array()
        .expect("Theory order");
    assert_eq!(order.len(), 9);
    let definition = order
        .iter()
        .find(|unit| unit["address"] == "bk/1")
        .expect("definition in Theory order");
    assert_eq!(definition["load"], math["load"]);
    let theorem = order
        .iter()
        .find(|unit| unit["address"] == "bk/2")
        .expect("theorem in Theory order");
    assert_eq!(theorem["cites"], json!(["bk/1"]));
    assert_eq!(theorem["load"], 3);

    let part_labels = math["part_labels"].as_object().unwrap_or_else(|| {
        panic!("expected math.part_labels by address (the first Model part read took {took:?})")
    });
    for (at, label) in [("bk/1|a", "H1"), ("bk/1|b", "C1")] {
        assert!(
            part_labels
                .get(at)
                .and_then(Value::as_array)
                .is_some_and(|labels| labels.contains(&json!(label))),
            "{at} should name {label} in {part_labels:?}"
        );
    }
    assert!(
        took < Duration::from_millis(100),
        "the first Model part read took {took:?}"
    );
    assert!(
        warm_took < Duration::from_millis(50),
        "the warm sibling read took {warm_took:?}"
    );
}
