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
        conn_list_cache: Mutex::default(),
        tree_cache: TreeCache::default(),
        sky_cache: SkyCache::default(),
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
        let (title, restatement) = crate::card_title_meta(text).unwrap();
        tx.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace,
                               card_type, term_name, card_title, is_restatement)
             VALUES(?1, ?2, 0, ?3, ?4, ?5, 'agent', ?6, ?7, ?8, ?9)",
            rusqlite::params![location, key, lit, lit.then_some("@book{bk, title={B}}"), text, card_type, name, title, restatement],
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
    crate::link_index::rebuild(&tx).expect("populate Link index for term fixtures");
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

fn catalog_summary(app: &App, tree_id: &str) -> Arc<Value> {
    Arc::clone(&app.snapshots.gui_reads.catalog.lock().unwrap().trees[tree_id].1)
}

#[test]
fn m1_appearance_and_spread_isolation_reuses_snapshot_core() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let overview0 = get(&app, "/api/overview", &[]);
    let card = get(&app, "/api/card", &[("at", "bk/2"), ("places", "1")]);
    let card_id = card["card_id"].as_str().unwrap();
    assert_eq!(card["content_revision"], overview0["content_revision"]);
    let tree = get(&app, "/api/tree", &[("id", "bk")]);
    let tree_id = tree["tree_id"].as_str().unwrap();
    assert_eq!(tree["content_revision"], overview0["content_revision"]);
    let summary0 = catalog_summary(&app, tree_id);

    let write = |path, body: Value| {
        app.answer_write(&Method::Post, path, &BTreeMap::new(), &body)
            .unwrap_or_else(|error| panic!("{path}: {}", error.message))
    };
    let mut style_writes = 0;
    let mut after_style = |card_styles: Value, tree_styles: Value| {
        style_writes += 1;
        let overview = get(&app, "/api/overview", &[]);
        assert!(Arc::ptr_eq(&catalog_summary(&app, tree_id), &summary0));
        assert_eq!(overview["content_revision"], overview0["content_revision"]);
        assert_eq!(overview["appearance_writes"], json!(
            overview0["appearance_writes"].as_u64().unwrap() + style_writes
        ));
        assert_eq!(overview["spread_writes"], overview0["spread_writes"]);
        assert_eq!(overview["reset_gen"], overview0["reset_gen"]);
        let bindings = get(&app, "/api/styles", &[("bindings", "1")]);
        assert_eq!(bindings["archive_revision"], overview["revision"]);
        assert_eq!(bindings["content_revision"], overview["content_revision"]);
        assert_eq!(bindings["appearance_writes"], overview["appearance_writes"]);
        assert_eq!(bindings["card_styles"], card_styles);
        assert_eq!(bindings["tree_styles"], tree_styles);
        bindings
    };

    let seal_svg = r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#;
    let seal = write("/api/styles/create", json!({
        "workspace": "agent", "name": "Seal",
        "svg": seal_svg,
    }));
    let seal_id = seal["style"]["style_id"].as_str().unwrap();
    let bindings = after_style(json!({}), json!({}));
    assert_eq!(bindings["styles"][seal_id], seal["style"]);

    let surface = write("/api/styles/create", json!({
        "workspace": "agent", "name": "Surface", "fill": "#dbeafe",
    }));
    let surface_id = surface["style"]["style_id"].as_str().unwrap();
    let bindings = after_style(json!({}), json!({}));
    assert_eq!(bindings["styles"][surface_id], surface["style"]);

    write("/api/card/styles/add", json!({"at": "bk/2", "style_id": seal_id}));
    after_style(json!({(card_id): [seal_id]}), json!({}));
    write("/api/card/surface", json!({"at": "bk/2", "style_id": surface_id}));
    let mut both = [seal_id, surface_id];
    both.sort_unstable();
    after_style(json!({(card_id): both}), json!({}));

    write("/api/card/styles/remove", json!({"at": "bk/2", "style_id": seal_id}));
    after_style(json!({(card_id): [surface_id]}), json!({}));
    write("/api/card/surface", json!({"at": "bk/2", "style_id": null}));
    after_style(json!({}), json!({}));

    write("/api/tree/style", json!({"tree": "bk", "style_id": seal_id}));
    let bindings = after_style(json!({}), json!({(tree_id): seal_id}));
    let tree = get(&app, "/api/tree", &[("id", "bk")]);
    assert_eq!(tree["appearance_writes"], bindings["appearance_writes"]);
    assert!(tree.get("tree_style_id").is_none());
    assert_eq!(tree["homes"][tree_id]["key"], "bk");
    assert_eq!(bindings["tree_styles"][tree_id], seal_id);
    write("/api/tree/style", json!({"tree": "bk", "style_id": null}));
    after_style(json!({}), json!({}));

    let updated = write("/api/styles/update", json!({
        "style_id": seal_id, "name": "Renamed Seal", "svg": seal_svg,
    }));
    let bindings = after_style(json!({}), json!({}));
    assert_eq!(bindings["styles"][seal_id], updated["style"]);
    assert_eq!(bindings["styles"][seal_id]["name"], "Renamed Seal");
    write("/api/styles/delete", json!({"style_id": surface_id}));
    let bindings = after_style(json!({}), json!({}));
    assert!(bindings["styles"].get(surface_id).is_none());

    let before_spread = get(&app, "/api/overview", &[]);
    let base = get(&app, "/api/spreads", &[]);
    let mut spread_doc = json!({
        "current": "desk",
        "spreads": [{"id": "desk", "name": "Desk", "cards": [{"at": "bk/2", "x": 10.0, "y": 20.0}]}],
    });
    let saved = write("/api/spreads", json!({"base": base, "doc": spread_doc}));
    assert_eq!(saved, spread_doc);
    let after_spread = get(&app, "/api/overview", &[]);
    assert!(Arc::ptr_eq(&catalog_summary(&app, tree_id), &summary0));
    for field in ["revision", "content_revision", "appearance_writes", "reset_gen", "fingerprint"] {
        assert_eq!(after_spread[field], before_spread[field], "{field}");
    }
    let spread_writes = before_spread["spread_writes"].as_u64().unwrap();
    assert_eq!(after_spread["spread_writes"], json!(spread_writes + 1));

    ops::add_card_style(temp.path(), ACCESS, "bk/2", seal_id).unwrap();
    spread_doc["spreads"][0]["cards"][0]["x"] = json!(30.0);
    let mut conn = crate::open_existing_db(temp.path()).unwrap();
    let outcome = crate::spread::compare_and_save(&mut conn, crate::spread::SaveSpreads {
        base: saved,
        doc: spread_doc.clone(),
    }).unwrap();
    assert!(matches!(outcome, crate::spread::SaveOutcome::Saved(doc) if doc == spread_doc));

    let mixed = get(&app, "/api/overview", &[]);
    assert!(Arc::ptr_eq(&catalog_summary(&app, tree_id), &summary0));
    assert_eq!(mixed["content_revision"], before_spread["content_revision"]);
    assert_eq!(mixed["appearance_writes"], json!(after_spread["appearance_writes"].as_u64().unwrap() + 1));
    assert_eq!(mixed["spread_writes"], json!(spread_writes + 2));
    assert_eq!(mixed["reset_gen"], overview0["reset_gen"]);
    let bindings = get(&app, "/api/styles", &[("bindings", "1")]);
    assert_eq!(bindings["card_styles"], json!({(card_id): [seal_id]}));

    edit_elsewhere(temp.path(), "Content changed");
    let edited = get(&app, "/api/overview", &[]);
    assert!(!Arc::ptr_eq(&catalog_summary(&app, tree_id), &summary0));
    assert_eq!(edited["content_revision"], json!(mixed["content_revision"].as_u64().unwrap() + 1));
    assert_eq!(edited["reset_gen"], mixed["reset_gen"]);
    assert_eq!(app.snapshots.core_rebuilds(), 0);
}

#[test]
fn m1_warm_raw_sql_edit_triggers_conservative_rebuild_and_bumps_reset_gen() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let warm = get(&app, "/api/overview", &[]);
    let tree_id = warm["trees"][0]["tree_id"].as_str().unwrap();
    let before = catalog_summary(&app, tree_id);
    assert_eq!(warm["reset_gen"], json!(0));

    let text = "# Raw SQL edit\n\nThe revised Card text.\n";
    let conn = crate::open_existing_db(temp.path()).unwrap();
    assert_eq!(conn.execute("UPDATE cards SET text = ?1 WHERE location = 'bk/2'", [text]).unwrap(), 1);

    let overview = get(&app, "/api/overview", &[]);
    assert_eq!(overview["reset_gen"], json!(1));
    assert!(!Arc::ptr_eq(&catalog_summary(&app, tree_id), &before));
    assert_ne!(overview["trees"][0]["fingerprint"], warm["trees"][0]["fingerprint"]);
    assert_eq!(overview["trees"][0]["tree_rev"], warm["trees"][0]["tree_rev"]);
    assert_eq!(app.snapshots.core_rebuilds(), 0);
    for field in ["revision", "content_revision", "appearance_writes", "spread_writes"] {
        assert_eq!(overview[field], warm[field], "{field}");
    }
    let card = get(&app, "/api/card", &[("at", "bk/2"), ("text", "1")]);
    assert_eq!(card["text"], text);
}

#[test]
fn p0_05_card_and_styles_return_reset_gen() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let card = || get(&app, "/api/card", &[("at", "bk/2")]);
    let styles = || get(&app, "/api/styles", &[("bindings", "1")]);
    let conn = crate::open_existing_db(temp.path()).unwrap();
    let archive_id = crate::link_index::read_stamp(&conn).unwrap().archive_id;
    assert!(!archive_id.is_empty());
    let initial_card = card();
    let initial_styles = styles();
    assert_eq!(initial_card["archive_id"], archive_id);
    assert_eq!(initial_card["reset_gen"], 0);
    assert_eq!(initial_styles["reset_gen"], 0);

    let raw_edit = |text: &str| {
        assert_eq!(conn.execute("UPDATE cards SET text = ?1 WHERE location = 'bk/2'", [text]).unwrap(), 1);
    };
    raw_edit("# First raw edit\n\nUpdated prose.\n");
    let updated_card = card();
    assert_eq!(updated_card["title"], "First raw edit");
    assert_eq!(updated_card["archive_id"], archive_id);
    assert_eq!(updated_card["archive_revision"], initial_card["archive_revision"]);
    assert_eq!(updated_card["reset_gen"], 1);
    assert_eq!(styles()["reset_gen"], updated_card["reset_gen"]);

    raw_edit("# Second raw edit\n\nUpdated again.\n");
    let updated_styles = styles();
    assert_eq!(updated_styles["archive_revision"], initial_styles["archive_revision"]);
    assert_eq!(updated_styles["reset_gen"], 2);
    assert_eq!(card()["reset_gen"], updated_styles["reset_gen"]);
}

fn wait_for_snapshot_builder(app: &App) {
    let start = Instant::now();
    while !app.snapshots.building() {
        assert!(start.elapsed() < Duration::from_secs(5), "the builder never sampled the probe");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn audit_p0_01_concurrent_supported_write_during_probe_window_does_not_bump_reset_gen() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let warm = get(&app, "/api/overview", &[]);
    let base = get(&app, "/api/spreads", &[]);

    post(&app, "/api/styles/create", &json!({
        "workspace": "agent", "name": "Surface", "fill": "#dbeafe",
    }));
    // The metadata SELECT runs between the two data_version samples.
    let (during, ()) = read_with_concurrent_write(
        "SELECT key, value FROM metadata WHERE key IN",
        || get(&app, "/api/overview", &[]),
        || {
            let mut conn = crate::open_existing_db(temp.path()).unwrap();
            let doc = json!({"current": "desk", "spreads": [{"id": "desk", "name": "Desk", "cards": []}]});
            let saved = crate::spread::compare_and_save(&mut conn, crate::spread::SaveSpreads {
                base, doc: doc.clone(),
            }).unwrap();
            assert!(matches!(saved, crate::spread::SaveOutcome::Saved(saved) if saved == doc));
        },
    );
    let settled = get(&app, "/api/overview", &[]);
    for overview in [&during, &settled] {
        assert_eq!(overview["appearance_writes"].as_u64(), Some(warm["appearance_writes"].as_u64().unwrap() + 1));
        assert_eq!(overview["spread_writes"].as_u64(), Some(warm["spread_writes"].as_u64().unwrap() + 1));
        assert_eq!(overview["content_revision"], warm["content_revision"]);
        assert_eq!(overview["reset_gen"], warm["reset_gen"]);
    }
    assert_eq!(app.snapshots.core_rebuilds(), 0);
}

#[test]
fn audit_p0_01_probe_retry_exhaustion_returns_without_installing() {
    let temp = small_archive();
    let snapshots = Snapshots::new(temp.path());
    let warm = snapshots.fresh().unwrap();
    let root = temp.path().to_path_buf();
    let write_style = move |n| {
        ops::create_card_style(&root, ACCESS, Workspace::Agent, StyleFields {
            name: format!("Surface {n}"), fill: Some("#dbeafe".into()), edge: None, svg: None,
        }).unwrap();
    };
    write_style(1);
    let mut writes = 1;
    *snapshots.before_probe_recheck.lock().unwrap() = Some(Box::new(move || {
        if writes < 10 {
            writes += 1;
            write_style(writes);
        }
    }));

    let ephemeral = snapshots.read_cached(true, |cached, current| {
        assert!(current);
        assert_eq!(cached.reset_gen, 0);
        assert_eq!(cached.stamp.revision, cached.snapshot.revision());
        assert_eq!(cached.stamp.appearance_writes, warm.appearance_writes() + 9);
        Arc::clone(&cached.snapshot)
    }).unwrap();
    *snapshots.before_probe_recheck.lock().unwrap() = None;
    assert!(ephemeral.same_core(&warm));
    assert_eq!(ephemeral.styles_dictionary().as_object().unwrap().len(),
        warm.styles_dictionary().as_object().unwrap().len() + 9);
    assert!(Arc::ptr_eq(&snapshots.lock().current.as_ref().unwrap().snapshot, &warm));
    assert_eq!(snapshots.reset_gen(), 0);

    let latest = snapshots.fresh().unwrap();
    assert_eq!(latest.appearance_writes(), warm.appearance_writes() + 10);
    assert!(latest.same_core(&warm));
    assert_eq!(snapshots.reset_gen(), 0);
    assert!(Arc::ptr_eq(&latest, &snapshots.fresh().unwrap()));
}

#[test]
fn audit_p0_r3_01_spread_retry_exhaustion_preserves_newer_spread_stamp_in_overview() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let first = get(&app, "/api/overview", &[]);
    assert_eq!(first["spread_writes"], json!(0));
    let tree_id = first["trees"][0]["tree_id"].as_str().unwrap();
    let warm = catalog_summary(&app, tree_id);

    let write_spread = |n: usize| {
        let mut conn = crate::open_existing_db(temp.path()).unwrap();
        let base = crate::spread::load(&conn).unwrap();
        let doc = json!({
            "current": format!("s{n}"),
            "spreads": [{"id": format!("s{n}"), "name": format!("Spread {n}"), "cards": []}],
        });
        let saved = crate::spread::compare_and_save(&mut conn, crate::spread::SaveSpreads {
            base,
            doc: doc.clone(),
        }).unwrap();
        assert!(matches!(saved, crate::spread::SaveOutcome::Saved(saved) if saved == doc));
    };
    write_spread(1);
    // The tree revision query follows the stamp that pinned this Overview's read view.
    let (older, newer) = read_with_concurrent_write(
        "SELECT tree_id, tree_rev FROM trees",
        || get(&app, "/api/overview", &[]),
        || {
            for n in 2..=10 {
                write_spread(n);
            }
            get(&app, "/api/overview", &[])
        },
    );

    assert_eq!(older["spread_writes"], json!(1));
    assert_eq!(newer["spread_writes"], json!(10));
    let settled = get(&app, "/api/overview", &[]);
    for overview in [&older, &newer, &settled] {
        assert_eq!(overview["reset_gen"], first["reset_gen"]);
        assert_eq!(overview["fingerprint"], first["fingerprint"]);
    }
    assert_eq!(settled["spread_writes"], newer["spread_writes"]);
    assert!(Arc::ptr_eq(&catalog_summary(&app, tree_id), &warm));
    assert_eq!(app.snapshots.core_rebuilds(), 0);
}

#[test]
fn audit_p0_r3_02_raw_sql_retry_exhaustion_bumps_reset_gen_and_invalidates_projections() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let first = get(&app, "/api/overview", &[]);
    assert_eq!(first["reset_gen"], json!(0));
    let query = BTreeMap::from([("id".into(), "bk".into())]);
    let read_tree = || raw_tree_json(&app, &query);
    let tree_before = read_tree();
    assert!(!tree_before.contains("Raw Title"));

    let raw_edit = |n: usize| {
        let conn = crate::open_existing_db(temp.path()).unwrap();
        assert_eq!(conn.execute(
            "UPDATE cards SET text = ?1 WHERE location = 'bk/2'",
            [format!("# Raw Title {n}\n\nBody.")],
        ).unwrap(), 1);
    };
    raw_edit(1);
    // This query runs after TreeCache has chosen a key and pinned the old read view.
    let (older, newer) = read_with_concurrent_write(
        "SELECT DISTINCT p.card_id FROM coordinates p WHERE p.tree_id =",
        read_tree,
        || {
            raw_edit(2);
            read_tree()
        },
    );
    assert!(older.contains("Raw Title 1"), "{older}");
    assert!(newer.contains("Raw Title 2"), "{newer}");
    let older: Value = serde_json::from_str(&older).unwrap();
    let latest: Value = serde_json::from_str(&newer).unwrap();
    assert_eq!(older["reset_gen"], json!(1));
    assert_eq!(latest["reset_gen"], json!(2));
    assert_eq!(older["tree_rev"], latest["tree_rev"]);
    assert_eq!(latest["content_revision"], first["content_revision"]);
    let settled = get(&app, "/api/overview", &[]);
    assert_eq!(settled["reset_gen"], latest["reset_gen"]);
    assert_eq!(app.tree_cache_hits(), 0);
    assert_eq!(read_tree(), newer);
    let cache = app.tree_cache.lock();
    assert_eq!(cache.hits, 1);
    assert_eq!(cache.entries.len(), 1);
    assert_eq!(cache.entries[0].0.reset_gen, 2);
}

#[test]
fn audit_p0_02_probe_replacement_during_cold_build_does_not_install_stale_snapshot() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    let gate = app.snapshots.build_gate.lock().unwrap();
    let builder = {
        let app = Arc::clone(&app);
        thread::spawn(move || app.snapshots.fresh().unwrap())
    };
    wait_for_snapshot_builder(&app);
    let old_version = {
        let mut state = app.snapshots.lock();
        assert!(state.current.is_none());
        let old_version = app.snapshots.version(&mut state).unwrap();
        let old_generation = state.probe_gen;
        state.probe = None;
        app.snapshots.version(&mut state).unwrap();
        assert_eq!(state.probe_gen, old_generation + 1);
        old_version
    };
    edit_elsewhere(temp.path(), "Written after replacing the probe");
    let new_version = app.snapshots.version(&mut app.snapshots.lock()).unwrap();
    assert_ne!(new_version, old_version, "the two probes must yield different versions");
    drop(gate);
    let returned = builder.join().unwrap();

    assert_eq!(returned.title("bk/2"), "Written after replacing the probe");
    let state = app.snapshots.lock();
    let installed = state.current.as_ref().unwrap();
    assert!(Arc::ptr_eq(&returned, &installed.snapshot));
    assert_eq!(installed.version, new_version);
    assert_eq!(state.core_rebuilds, 1);
    assert_eq!(state.reset_gen, 0);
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

// The caller dirties the warmed Snapshot before taking the gate. Join the builder after
// releasing the gate even if the read under test timed out.
fn during_held_snapshot_rebuild<T>(app: &App, run: impl FnOnce() -> T) -> T {
    thread::scope(|scope| {
        let gate = app.snapshots.build_gate.lock().unwrap();
        let builder = scope.spawn(|| app.snapshots.fresh().unwrap());
        wait_for_snapshot_builder(app);
        let result = run();
        drop(gate);
        builder.join().unwrap();
        result
    })
}

#[test]
fn m5_migrated_reads_bypass_snapshot_rebuild_under_concurrent_writes() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    app.snapshots.fresh().unwrap();

    let external = app_at(temp.path());
    let map = post(&external, "/api/connection", &json!({
        "tool": "create_connection_tree", "args": {"title": "External map", "workspace": "human"},
    }));
    let station = post(&external, "/api/connection", &json!({
        "tool": "add_coordinate", "args": {
            "tree": map["tree"], "parent_coord_id": map["root_coord_id"],
            "edge": "direct", "target_at": "bk/2",
        },
    }));
    let style = post(&external, "/api/styles/create", &json!({
        "workspace": "agent", "name": "External surface", "fill": "#dbeafe",
    }));
    let style_id = style["style"]["style_id"].as_str().unwrap();
    post(&external, "/api/card/styles/add", &json!({"at": "bk/2", "style_id": style_id}));

    let read_routes = |app: &App, bookmark: &str| {
        [
            get(app, "/api/card", &[("at", "bk/2"), ("places", "1")]),
            get(app, "/api/card", &[("at", "bk/2")]),
            get(app, "/api/places", &[("ats", "bk/2")]),
            get(app, "/api/resolve", &[("at", "bk/2")]),
            get(app, "/api/resolve", &[("at", bookmark)]),
            get(app, "/api/styles", &[("bindings", "1")]),
            post(app, "/api/connection", &json!({"tool": "list_connection_trees"})),
        ]
    };
    let assert_reads = |title: &str, [card, lean, places, resolved, place, styles, listing]: [Value; 7]| {
        assert_eq!(card["address"], "bk/2");
        assert_eq!(card["title"], title);
        assert_eq!(lean["title"], title);
        assert_eq!(lean["card_id"], card["card_id"]);
        assert!(lean.get("places").is_none());
        assert_eq!(card["places"], places["places"]["bk/2"]);
        assert!(card["places"].as_array().unwrap().iter().any(|row| {
            row["coord_id"] == station["coord_id"] && row["card_id"] == card["card_id"]
        }));
        assert_eq!(resolved["exists"], true);
        assert_eq!(resolved["address"], "bk/2");
        assert_eq!(resolved["title"], title);
        assert_eq!(place["coord_id"], station["coord_id"]);
        assert_eq!(place["card_id"], card["card_id"]);
        assert_eq!(place["status"], "live");
        assert_eq!(styles["styles"][style_id]["name"], "External surface");
        assert_eq!(styles["card_styles"][card["card_id"].as_str().unwrap()], json!([style_id]));
        assert_eq!(listing["trees"][0]["tree"], map["tree"]);
        assert_eq!(listing["trees"][0]["title"], "External map");
    };
    let bookmark = format!("place:{}", station["coord_id"].as_str().unwrap());
    let rebuilds = app.snapshots.core_rebuilds();
    let (early, reader, _) = during_held_snapshot_rebuild(&app, || {
        edit_elsewhere(temp.path(), "Written during the build");
        let app = Arc::clone(&app);
        let bookmark = bookmark.clone();
        within(Duration::from_secs(2), move || read_routes(&app, &bookmark))
    });
    reader.join().unwrap();
    assert_reads("Written during the build", early.expect("the migrated routes waited for the Snapshot builder"));
    assert_eq!(app.snapshots.core_rebuilds(), rebuilds + 1);

    // With no other builder, the first read after an external commit must also bypass it.
    let style_reloads = app.snapshots.style_reloads();
    edit_elsewhere(temp.path(), "Written after the build");
    assert_reads("Written after the build", read_routes(&app, &bookmark));
    assert_eq!(app.snapshots.core_rebuilds(), rebuilds + 1);
    assert_eq!(app.snapshots.style_reloads(), style_reloads);
    assert!(!app.snapshots.building());
}

#[test]
fn m5_card_markdown_place_href_stays_within_single_transaction() {
    let temp = small_archive();
    let external = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let map = external("create_connection_tree", json!({"title": "Markdown map", "workspace": "human"}));
    let parent = external("add_coordinate", json!({
        "tree": map["tree"], "parent_coord_id": map["root_coord_id"],
        "edge": "direct", "target_at": "bk/2",
    }));
    let add_side = || external("add_coordinate", json!({
        "tree": map["tree"], "parent_coord_id": parent["coord_id"],
        "edge": "side", "target_at": "bk/2",
    }));
    let first = add_side();
    let second = add_side();
    let path = first["coord"].as_str().unwrap();
    let first_id = first["coord_id"].as_str().unwrap();
    let second_id = second["coord_id"].as_str().unwrap();
    assert_ne!(first_id, second_id);
    ops::edit(
        temp.path(),
        ACCESS,
        "bk/2",
        Some(&format!("# Markdown station link\n\n[Open station](place:{path})\n")),
        TypeChange::default(),
        None,
    ).unwrap();

    let app = Arc::new(app_at(temp.path()));
    let assert_card = |card: &Value, revision: &Value, coord_id: &str| {
        assert_eq!(card["address"], "bk/2");
        assert_eq!(card["title"], "Markdown station link");
        assert_eq!(card["card_id"], first["card_id"]);
        assert_eq!(&card["archive_revision"], revision);
        let matched = card["places"].as_array().unwrap().iter()
            .find(|place| place["coord"] == path).expect("the linked path is in Places");
        assert_eq!(matched["coord_id"], coord_id);
        assert_eq!(matched["card_id"], card["card_id"]);
        let html = card["html"].as_str().unwrap();
        assert!(html.contains(&format!("href=\"#/place/{coord_id}\"")), "{html}");
    };
    let before = get(&app, "/api/card", &[("at", "bk/2"), ("places", "1")]);
    assert_card(&before, &before["archive_revision"], first_id);

    let mut reorder = json!({
        "tree": map["tree"], "parent_coord_id": parent["coord_id"],
        "order": [second["coord_id"], first["coord_id"]],
    });
    let plan = external("reorder_coordinates", reorder.clone());
    assert_eq!(plan["applied"], false, "{plan}");
    for field in ["confirm", "expected_revision", "plan_hash"] {
        reorder[field] = plan[field].clone();
    }

    let (pinned, at_places) = std::sync::mpsc::channel();
    let (resume, after_commit) = std::sync::mpsc::channel::<()>();
    let reader = {
        let app = Arc::clone(&app);
        thread::spawn(move || {
            let mut pinned = Some(pinned);
            with_request_sql_trace_observing(
                || get(&app, "/api/card", &[("at", "bk/2"), ("places", "1")]),
                move |sql| {
                    // The Places lookup runs after the request has pinned its read view.
                    if sql.contains("FROM coordinates WHERE card_id =")
                        && let Some(pinned) = pinned.take()
                        && pinned.send(()).is_ok()
                    {
                        let _ = after_commit.recv();
                    }
                },
            ).0
        })
    };
    at_places.recv_timeout(Duration::from_secs(2)).expect("the Card did not reach its Places lookup");
    let applied = external("reorder_coordinates", reorder);
    resume.send(()).unwrap();
    let during = reader.join().unwrap();
    assert_eq!(applied["changed"], true, "{applied}");
    assert_card(&during, &before["archive_revision"], first_id);

    let after = get(&app, "/api/card", &[("at", "bk/2"), ("places", "1")]);
    assert_card(&after, &applied["archive_revision"], second_id);
}

#[test]
fn m5_list_connection_trees_returns_fresh_data_without_snapshot_wait() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    let list_body = json!({"tool": "list_connection_trees", "args": {"workspace": "human"}});
    let before = post(&app, "/api/connection", &list_body);
    assert_eq!(before["trees"], json!([]));
    app.snapshots.fresh().unwrap();
    edit_elsewhere(temp.path(), "Start a Snapshot rebuild");

    let (early, reader, _) = during_held_snapshot_rebuild(&app, || {
        let app = Arc::clone(&app);
        let root = temp.path().to_path_buf();
        within(Duration::from_secs(2), move || {
            let created = crate::connection::run(&root, ACCESS, "create_connection_tree", &json!({
                "title": "New Connection", "workspace": "human", "purpose": "Initial purpose",
            })).unwrap();
            let first = post(&app, "/api/connection", &list_body);
            let updated = crate::connection::run(&root, ACCESS, "edit_connection_tree", &json!({
                "tree": created["tree"], "purpose": "New purpose",
            })).unwrap();
            let second = post(&app, "/api/connection", &list_body);
            (created, first, updated, second)
        })
    });
    reader.join().unwrap();
    let (created, first, updated, second) = early.expect("the Connection list waited for the Snapshot builder");
    assert_eq!(first["trees"][0]["tree_id"], created["tree_id"]);
    assert_eq!(first["trees"][0]["title"], "New Connection");
    assert_eq!(first["trees"][0]["purpose"], "Initial purpose");
    assert_eq!(first["archive_revision"], created["archive_revision"]);
    assert!(first["archive_revision"].as_u64().unwrap() > before["archive_revision"].as_u64().unwrap());
    assert_eq!(updated["changed"], true);
    assert_eq!(second["trees"][0]["tree_id"], created["tree_id"]);
    assert_eq!(second["trees"][0]["purpose"], "New purpose");
    assert_eq!(second["archive_revision"], updated["archive_revision"]);
    assert!(second["archive_revision"].as_u64().unwrap() > first["archive_revision"].as_u64().unwrap());
}

#[test]
fn m5_card_preserves_retired_uuid_precedence_and_handles() {
    let temp = small_archive();
    let retired_id = "a0000000-0000-4000-8000-000000000001";
    let citation_card_id = {
        let mut conn = crate::open_existing_db(temp.path()).unwrap();
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO cards(citation_key, is_topic, is_lit, bibtex, text, workspace)
             VALUES (?1, 0, 1, ?2, '# UUID citation', 'agent')",
            rusqlite::params![retired_id, format!("@book{{{retired_id}, title={{UUID citation}}}}")],
        ).unwrap();
        crate::coord::sync_raw_seeded_cards_for_test(&tx).unwrap();
        crate::link_index::rebuild(&tx).unwrap();
        let citation_card_id = crate::coord::card_id_of(&tx, retired_id).unwrap();
        tx.execute(
            "INSERT INTO card_identity(card_id, owner_workspace, status, last_address, last_title, retired_at_rev)
             VALUES (?1, 'agent', 'retired', 'bk/3', 'Deleted Card', 1)",
            [retired_id],
        ).unwrap();
        tx.commit().unwrap();
        citation_card_id
    };

    let external = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let map = external("create_connection_tree", json!({"title": "Promotion source", "workspace": "human"}));
    let native = external("create_connection_card", json!({
        "tree": map["tree"], "parent_coord_id": map["root_coord_id"], "edge": "direct",
        "title": "Promoted note", "body": "A note with a permanent Handle.",
    }));
    let handle = native["handle"].as_str().unwrap();
    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Destination\n\nBody.\n").unwrap();
    let destination = crate::direct_successor(&topic).unwrap();
    let app = Arc::new(app_at(temp.path()));
    assert_eq!(get(&app, "/api/card", &[("at", &citation_card_id)])["address"], retired_id);
    assert_eq!(get(&app, "/api/card", &[("at", handle)])["address"], handle);

    let plan = external("promote_card", json!({"at": handle, "to": destination}));
    let promoted = external("promote_card", json!({
        "at": handle, "to": destination, "confirm": plan["confirm"],
        "plan_hash": plan["plan_hash"], "expected_revision": plan["expected_revision"],
    }));
    assert_eq!(promoted["applied"], true, "{promoted}");
    let (early, reader, _) = during_held_snapshot_rebuild(&app, || {
        let app = Arc::clone(&app);
        let handle = handle.to_owned();
        within(Duration::from_secs(2), move || {
            let by_handle = get(&app, "/api/card", &[("at", &handle), ("places", "1")]);
            let retired = api_response(app.route(
                &Method::Get,
                "/api/card",
                &BTreeMap::from([
                    ("at".into(), retired_id.into()),
                    ("places".into(), "1".into()),
                ]),
                &Value::Null,
            ));
            (by_handle, retired)
        })
    });
    reader.join().unwrap();
    let (by_handle, (status, body)) = early.expect("Card identity resolution waited for the Snapshot builder");
    assert_eq!(status, 400, "the retired UUID returned its colliding Citation: {body}");
    assert!(body["error"].as_str().unwrap().contains(retired_id), "{body}");
    assert_eq!(by_handle["address"], destination);
    assert_eq!(by_handle["card_id"], native["card_id"]);
    assert_eq!(by_handle["title"], "Promoted note");
    assert_eq!(by_handle["archive_revision"], promoted["archive_revision"]);
    let places = by_handle["places"].as_array().unwrap();
    assert!(places.iter().any(|place| place["is_filing"] == true && place["coord"] == destination));
    assert!(places.iter().any(|place| place["is_filing"] == false && place["coord_id"] == native["coord_id"]));
}

#[test]
fn m5_resolve_reports_invalid_coordinate_error_instead_of_swallowing() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let external = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let map = external("create_connection_tree", json!({"title": "Coordinate paths", "workspace": "human"}));
    let host = map["tree"].as_str().unwrap();
    let first = external("add_coordinate", json!({
        "tree": host, "parent_coord_id": map["root_coord_id"], "edge": "direct", "target_at": "bk/1",
    }));
    let second = external("add_coordinate", json!({
        "tree": host, "parent_coord_id": first["coord_id"], "edge": "direct", "target_at": "bk/2",
    }));
    let valid = get(&app, "/api/resolve", &[("at", second["coord"].as_str().unwrap())]);
    assert_eq!(valid["exists"], true);
    assert_eq!(valid["address"], "bk/2");
    assert_eq!(valid["coord_id"], second["coord_id"]);

    // A missing station and a noncanonical spelling of the live second station are both errors.
    for target in [format!("{host}/99"), format!("{host}/1|1")] {
        let query = BTreeMap::from([("at".to_owned(), target.clone())]);
        let (status, body) = api_response(app.route(&Method::Get, "/api/resolve", &query, &Value::Null));
        assert_eq!(status, 400, "invalid Coordinate {target} was accepted: {body}");
        assert!(body["error"].as_str().unwrap().contains(&target), "{body}");
    }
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

/// #251: the Card route opens a newly created Card while the old Snapshot is being rebuilt.
#[test]
fn a_card_created_elsewhere_opens_while_a_rebuild_runs() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    app.snapshots.fresh().unwrap();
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
    let (early, reader, _) = during_held_snapshot_rebuild(&app, || {
        let app = Arc::clone(&app);
        within(Duration::from_secs(2), move || get(&app, "/api/card", &[("at", "bk/3")]))
    });
    reader.join().unwrap();
    let card = early.expect("the new Card waited for the Snapshot builder");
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

/// #251/#252: after the write is answered, a Tree read gets the change while a Snapshot builds.
#[test]
fn a_read_after_a_gui_write_sees_the_write() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    app.snapshots.fresh().unwrap();
    let before = get(&app, "/api/tree", &[("id", "bk")]);
    let body = json!({ "kind": "direct", "at": "bk/2", "text": "# 页面写的\n\n正文。\n" });
    if let Err(error) = app.answer_write(&Method::Post, "/api/create", &Default::default(), &body) {
        panic!("the write: {}", error.message);
    }
    let (early, reader, _) = during_held_snapshot_rebuild(&app, || {
        let app = Arc::clone(&app);
        within(Duration::from_secs(2), move || get(&app, "/api/tree", &[("id", "bk")]))
    });
    reader.join().unwrap();
    let tree = early.expect("the Tree read waited for the Snapshot builder");
    assert!(tree["tree_rev"].as_u64().unwrap() > before["tree_rev"].as_u64().unwrap());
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

/// #254: `route` aborts the request it supersedes, drops a late answer (Card and tree), and
/// shows the pending mark from `pendingStage`; a dropped answer never toasts or falls back.
#[test]
fn load_pointer_applies_only_its_latest_answer() {
    let start = APP_JS.find("async function route(").expect("route");
    let load = &APP_JS[start..start + APP_JS[start..].find("\n  }\n").unwrap()];
    for needle in [
        "const seq = pointerLoads.begin();",
        "new AbortController()",
        "pointerAbort.abort()",
        "pointerLoads.isLatest(seq)",
        "showPending(",
        "const selected = () => current() && !signal.aborted",
        "const { kind, entry: prepared, error } = await selection.loadMap(selected);",
        "if (!selected() || kind === 'superseded') return;",
    ] {
        assert!(load.contains(needle), "route lacks `{needle}`:\n{load}");
    }
    let checks = load.matches("if (!current()) return;").count();
    assert!(checks >= 3, "after the Card answer, missing Card resolution, and errors: {checks}");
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
    crate::link_index::rebuild(&tx).expect("populate the Link index for raw fixture");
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
    crate::link_index::rebuild(&conn).unwrap();
    let app = app_at(temp.path());
    // Direct route calls have no Heavy lane. A cold Overview can report no completed result.
    let cold = get(&app, "/api/overview", &[]);
    assert_eq!(cold["broken"], 0);
    assert!(cold["broken_as_of"].is_null());
    let broken = get(&app, "/api/broken", &[]);
    assert_eq!(broken["broken_count"], 3);
    let occurrences = broken["broken"].as_array().unwrap();
    assert_eq!(occurrences.len(), 3);
    assert_eq!(occurrences.iter().filter(|link| link["target"] == "Gone").count(), 2);
    assert_eq!(occurrences.iter().filter(|link| link["target"] == "bk/2").count(), 1);

    let overview = get(&app, "/api/overview", &[]);
    assert_eq!(overview["broken"], broken["broken_count"]);
    assert_eq!(overview["broken_as_of"], broken["broken_as_of"]);
    assert_eq!(overview["broken_as_of"], overview["content_revision"]);
    assert_eq!(overview["trees"][0]["fingerprint"], cold["trees"][0]["fingerprint"]);
    assert!(app.tree_cache.lock().entries.is_empty());
    assert_eq!(app.snapshots.core_rebuilds(), 0);
}

#[test]
fn m2_cold_overview_and_tree_parse_links_once_and_cache_hub_index() {
    let temp = small_archive();
    let conn = crate::open_db(temp.path()).unwrap();
    conn.execute(
        "UPDATE cards SET card_type = 'hub', hub_level = 'line', text = ?1 WHERE location = 'bk/2'",
        ["# Hub\n\n## Reading\n- [[bk]]: The book.\n- [[bk/1]]: Its glossary.\n- [[bk/1|a]]: A definition.\n\nUses [[术语2@bk/1|b]] and mentions [[Gone]].\n"],
    ).unwrap();
    crate::link_index::rebuild(&conn).unwrap();

    let app = app_at(temp.path());
    let broken = get(&app, "/api/broken", &[]);
    assert_eq!(broken["broken_count"], 1);
    let before = crate::link::link_body_parse_calls();
    let overview = get(&app, "/api/overview", &[]);
    assert_eq!(crate::link::link_body_parse_calls(), before);
    let tree = get(&app, "/api/tree", &[("id", "bk")]);
    let parses = crate::link::link_body_parse_calls() - before;
    let cards = tree["cards"].as_array().unwrap().len();
    assert!(parses <= cards, "{parses} Link parses for {cards} Cards");
    assert_eq!(tree["archive_revision"], overview["revision"]);
    assert_eq!(overview["broken"], broken["broken_count"]);
    assert_eq!(overview["broken_as_of"], overview["content_revision"]);
    assert_eq!(get(&app, "/api/tree", &[("id", "bk")]), tree);
    assert_eq!(app.tree_cache_hits(), 1);
    assert_eq!(crate::link::link_body_parse_calls(), before + parses);

    for at in ["bk", "bk/1", "bk/1|a"] {
        let card = get(&app, "/api/card", &[("at", at)]);
        assert_eq!(card["hubs"][0]["address"], "bk/2");
    }
    assert_eq!(app.snapshots.core_rebuilds(), 0);
}

#[test]
fn m2_active_lock_overview_avoids_stored_cards_full_text_scan_and_stays_coherent() {
    let temp = tempfile::tempdir().unwrap();
    crate::initialize_database(temp.path()).unwrap();
    let (root, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nBody.\n").unwrap();
    let writer = app_at(temp.path());
    let plan = post(&writer, "/api/lock", &json!({"root": root}));
    let locked = post(&writer, "/api/lock", &json!({
        "root": root, "confirm": plan["confirm"], "plan_hash": plan["plan"]["plan_hash"],
    }));
    assert_eq!(locked["applied"], true);

    let app = app_at(temp.path());
    let before = crate::tree_lock::stored_cards_full_text_reads();
    let overview = get(&app, "/api/overview", &[]);
    assert_eq!(crate::tree_lock::stored_cards_full_text_reads(), before);
    assert_eq!(overview["active_locks"][0]["lock_id"], locked["lock"]["lock_id"]);
    assert_eq!(overview["active_locks"][0]["seal_intact"], true);
    assert_eq!(overview["lock_integrity"]["ok"], true);

    let conn = crate::open_db(temp.path()).unwrap();
    let trigger: String = conn.query_row(
        "SELECT sql FROM sqlite_schema WHERE name = 'lock_no_change'", [], |row| row.get(0),
    ).unwrap();
    conn.execute_batch("PRAGMA ignore_check_constraints = ON").unwrap();
    let tx = conn.unchecked_transaction().unwrap();
    tx.execute_batch("DROP TRIGGER lock_no_change").unwrap();
    tx.execute("UPDATE cards SET workspace = 'elsewhere' WHERE location = ?1", [&root]).unwrap();
    // Restore the trigger so the fault must come from the stored metadata.
    tx.execute_batch(&trigger).unwrap();
    tx.commit().unwrap();
    assert_eq!(crate::load_card(&conn, &root).unwrap().workspace, Workspace::Human);

    let faulted = get(&app, "/api/overview", &[]);
    assert_eq!(faulted["revision"], overview["revision"]);
    assert_eq!(faulted["lock_integrity"]["ok"], false);
    assert!(faulted["lock_integrity"]["fault_count"].as_u64().unwrap() >= 1);
    assert_eq!(faulted["active_locks"][0]["seal_intact"], false);
    assert_eq!(crate::tree_lock::stored_cards_full_text_reads(), before);
}

#[test]
fn audit_p0_03_active_lock_overview_and_appearance_writes_do_zero_extra_link_parses() {
    let temp = tempfile::tempdir().unwrap();
    crate::initialize_database(temp.path()).unwrap();
    let (outside, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Outside\n\nBody.\n").unwrap();
    let (root, _) = ops::create_topic(
        temp.path(), ACCESS, Workspace::Human, &format!("# Locked\n\nSee [[{outside}]].\n"),
    ).unwrap();
    ops::edit(
        temp.path(), ACCESS, &outside, Some(&format!("# Outside\n\nSee [[{root}]].\n")),
        TypeChange::default(), None,
    ).unwrap();
    let writer = app_at(temp.path());
    let plan = post(&writer, "/api/lock", &json!({"root": root}));
    let locked = post(&writer, "/api/lock", &json!({
        "root": root, "confirm": plan["confirm"], "plan_hash": plan["plan"]["plan_hash"],
    }));
    assert_eq!(locked["applied"], true);

    let app = app_at(temp.path());
    let catalog = &app.snapshots.gui_reads.catalog;
    get(&app, "/api/tree", &[("id", crate::tree_id(&root))]);
    assert!(catalog.lock().unwrap().locks.is_none());
    let broken = get(&app, "/api/broken", &[]);
    assert_eq!(broken["broken_count"], 0);
    let before = crate::link::link_body_parse_calls();
    let full_text_reads = crate::tree_lock::stored_cards_full_text_reads();
    let overview = get(&app, "/api/overview", &[]);
    let locks = Arc::clone(catalog.lock().unwrap().locks.as_ref().unwrap());
    let after_cold = crate::link::link_body_parse_calls();
    assert!(after_cold - before <= 2, "the cold Lock summary parsed more than the two fixture Cards");
    assert_eq!(crate::tree_lock::stored_cards_full_text_reads(), full_text_reads);
    assert_eq!(overview["broken_as_of"], broken["broken_as_of"]);
    assert_eq!(overview["active_locks"][0]["lock_id"], locked["lock"]["lock_id"]);
    assert_eq!(overview["active_locks"][0]["seal_intact"], true);
    assert_eq!(overview["lock_integrity"]["ok"], true);

    let write = |path, body: Value| {
        let written = post(&app, path, &body);
        let updated = get(&app, "/api/overview", &[]);
        assert_eq!(updated["revision"], written["archive_revision"], "{path}");
        assert_eq!(updated["active_locks"], overview["active_locks"], "{path}");
        assert!(Arc::ptr_eq(catalog.lock().unwrap().locks.as_ref().unwrap(), &locks), "{path}");
        assert_eq!(crate::link::link_body_parse_calls(), after_cold, "{path}");
        written
    };
    let svg = r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#;
    let seal = write("/api/styles/create", json!({"workspace": "human", "name": "Seal", "svg": svg}));
    let seal_id = seal["style"]["style_id"].as_str().unwrap();
    let surface = write("/api/styles/create", json!({"workspace": "human", "name": "Surface", "fill": "#dbeafe"}));
    let surface_id = surface["style"]["style_id"].as_str().unwrap();
    write("/api/card/styles/add", json!({"at": outside, "style_id": seal_id}));
    write("/api/card/surface", json!({"at": outside, "style_id": surface_id}));
    write("/api/card/styles/remove", json!({"at": outside, "style_id": seal_id}));
    write("/api/card/surface", json!({"at": outside, "style_id": null}));
    write("/api/tree/style", json!({"tree": crate::tree_id(&outside), "style_id": seal_id}));
    write("/api/tree/style", json!({"tree": crate::tree_id(&outside), "style_id": null}));
    write("/api/styles/update", json!({"style_id": seal_id, "name": "Renamed Seal", "svg": svg}));
    write("/api/styles/delete", json!({"style_id": surface_id}));
    assert_eq!(app.snapshots.core_rebuilds(), 0);
    assert_eq!(crate::tree_lock::stored_cards_full_text_reads(), full_text_reads);
}

#[test]
fn audit_p0_03_lock_detects_one_missing_occurrence_of_a_duplicate_link() {
    let temp = tempfile::tempdir().unwrap();
    crate::initialize_database(temp.path()).unwrap();
    let (target, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Target\n\nBody.\n").unwrap();
    let (root, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Locked\n\nBody.\n").unwrap();
    let (source, _) = ops::create_successor(
        temp.path(), ACCESS, ops::Successor::Direct, &root, CardType::Idea, None,
        &format!("# Source\n\n[[{target}]] [[{target}]]\n"),
    ).unwrap();
    let app = app_at(temp.path());
    let plan = post(&app, "/api/lock", &json!({"root": root}));
    let locked = post(&app, "/api/lock", &json!({
        "root": root, "confirm": plan["confirm"], "plan_hash": plan["plan"]["plan_hash"],
    }));
    assert_eq!(locked["applied"], true);
    let read_overview = || app.overview().unwrap_or_else(|error| panic!("{}", error.message));
    assert_eq!(read_overview()["active_locks"][0]["seal_intact"], true);

    let conn = crate::open_existing_db(temp.path()).unwrap();
    assert_eq!(conn.execute(
        "DELETE FROM links WHERE rowid = (SELECT rowid FROM links WHERE source = ?1 LIMIT 1)",
        [&source],
    ).unwrap(), 1);
    let remaining: String = conn.query_row("SELECT target FROM links WHERE source = ?1", [&source], |row| row.get(0)).unwrap();
    assert_eq!(remaining, target);

    let tx = conn.unchecked_transaction().unwrap();
    let snapshot = Snapshot::load(&tx).unwrap();
    let parses = crate::link::link_body_parse_calls();
    let full_text_reads = crate::tree_lock::stored_cards_full_text_reads();
    let summary = crate::tree_lock::active_summary_with_snapshot(&tx, &snapshot).unwrap();
    assert_eq!(crate::link::link_body_parse_calls(), parses);
    assert_eq!(summary.active_locks[0]["seal_intact"], false);
    assert_eq!(summary.integrity, json!({"ok": false, "fault_count": 1, "latched_count": 0}));

    let overview = read_overview();
    assert_eq!(overview["active_locks"], json!(summary.active_locks));
    assert_eq!(overview["lock_integrity"], summary.integrity);
    assert_eq!(crate::tree_lock::stored_cards_full_text_reads(), full_text_reads);
    // The compact summary exposes the count. Verify the kind in the detailed integrity scan.
    let integrity = crate::tree_lock::check(&tx).unwrap();
    assert_eq!(integrity.faults.len(), 1);
    assert_eq!(integrity.faults[0].kind, "index-changed");
    assert_eq!(integrity.faults[0].subject, source);
}

#[test]
fn m2_gui_list_connection_trees_caches_across_style_and_spread_writes() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let write = |path, body: Value| {
        app.answer_write(&Method::Post, path, &BTreeMap::new(), &body)
            .unwrap_or_else(|error| panic!("{path}: {}", error.message))
    };
    let create = |title| write("/api/connection", json!({
        "tool": "create_connection_tree", "args": {"title": title, "workspace": "human"},
    }));
    let first = create("First map");
    let seal = write("/api/styles/create", json!({
        "workspace": "agent", "name": "Seal",
        "svg": r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#,
    }));
    get(&app, "/api/overview", &[]);
    let list = || post(&app, "/api/connection", &json!({"tool": "list_connection_trees"}));
    let initial = list();
    assert_eq!(initial["trees"].as_array().unwrap().len(), 1);
    assert_eq!(initial["trees"][0]["tree"], first["tree"]);
    let before = app.conn_list_cache_hits();
    let (hit, statements) = with_request_sql_trace(list);
    assert_eq!(hit, initial);
    // M5 checks the lightweight metadata stamp instead of touching Snapshot or scanning trees.
    assert!(
        statements.iter().all(|sql| {
            !sql.contains("FROM trees") && !sql.contains("FROM cards") && !sql.contains("FROM links")
        }),
        "the warm list scanned archive tables: {statements:?}"
    );
    assert_eq!(app.conn_list_cache_hits(), before + 1);

    let styled = write("/api/card/styles/add", json!({"at": "bk/2", "style_id": seal["style"]["style_id"]}));
    let base = get(&app, "/api/spreads", &[]);
    let doc = json!({"current": "desk", "spreads": [{"id": "desk", "name": "Desk", "cards": []}]});
    assert_eq!(write("/api/spreads", json!({"base": base, "doc": doc})), doc);
    let after = list();
    assert_eq!(app.conn_list_cache_hits(), before + 2);
    assert_eq!(after["trees"], initial["trees"]);
    assert_eq!(after["archive_revision"], styled["archive_revision"]);
    assert_eq!(after["content_revision"], initial["content_revision"]);
    assert!(after["content_revision"].is_u64());
    assert!(after["archive_revision"].as_u64().unwrap() > initial["archive_revision"].as_u64().unwrap());

    let second = create("Second map");
    let after_create = list();
    assert_eq!(app.conn_list_cache_hits(), before + 2);
    let trees = after_create["trees"].as_array().unwrap();
    assert_eq!(trees.len(), 2);
    assert!(trees.iter().any(|tree| tree["tree"] == first["tree"]));
    assert!(trees.iter().any(|tree| tree["tree"] == second["tree"]));

    let conn = crate::open_existing_db(temp.path()).unwrap();
    let handle = first["tree"].as_str().unwrap();
    let title = "Raw SQL replacement title";
    let text = format!("# {title}\n\nBody.\n");
    assert_eq!(conn.execute("UPDATE cards SET text = ?1 WHERE location = ?2", [text.as_str(), handle]).unwrap(), 1);
    let recovered = list();
    let tree = recovered["trees"].as_array().unwrap().iter()
        .find(|tree| tree["tree"] == handle).unwrap();
    assert_eq!(tree["title"], title);
    assert_eq!(recovered["archive_revision"], after_create["archive_revision"]);
    assert_eq!(recovered["content_revision"], after_create["content_revision"]);
    assert_eq!(list(), recovered);
}

#[test]
fn audit_p1_04_connection_list_result_crossing_a_reset_is_not_cached() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    let created = post(&app, "/api/connection", &json!({
        "tool": "create_connection_tree", "args": {"title": "Before reset", "workspace": "human"},
    }));
    let before = get(&app, "/api/overview", &[]);
    let (queried, query_ready) = std::sync::mpsc::channel();
    let (resume, continue_list) = std::sync::mpsc::channel();
    app.conn_list_cache.lock().unwrap().after_query = Some(Box::new(move || {
        queried.send(()).unwrap();
        continue_list.recv_timeout(Duration::from_secs(5)).unwrap();
    }));

    let list_body = json!({"tool": "list_connection_trees"});
    let reader = {
        let app = Arc::clone(&app);
        let body = list_body.clone();
        thread::spawn(move || post(&app, "/api/connection", &body))
    };
    query_ready.recv_timeout(Duration::from_secs(5)).expect("the Connection list finished its query");
    let conn = crate::open_existing_db(temp.path()).unwrap();
    let tree = created["tree"].as_str().unwrap();
    assert_eq!(conn.execute(
        "UPDATE cards SET text = '# After reset\n\nBody.\n' WHERE location = ?1",
        [tree],
    ).unwrap(), 1);
    assert_eq!(crate::link_index::revision(&conn).unwrap(), before["revision"].as_u64().unwrap());
    let reset = get(&app, "/api/overview", &[]);
    assert_eq!(reset["reset_gen"], json!(1));
    resume.send(()).unwrap();

    let older = reader.join().unwrap();
    assert_eq!(older["trees"][0]["title"], "Before reset");
    assert_eq!(older["archive_revision"], before["revision"]);
    assert_eq!(older["reset_gen"], before["reset_gen"]);
    assert!(app.conn_list_cache.lock().unwrap().entries.is_empty());
    let current = post(&app, "/api/connection", &list_body);
    assert_eq!(current["trees"][0]["title"], "After reset");
    assert_eq!(current["archive_revision"], older["archive_revision"]);
    assert_eq!(current["reset_gen"], reset["reset_gen"]);
    assert_eq!(app.conn_list_cache.lock().unwrap().stamp, Some((
        current["connection_list_writes"].as_u64().unwrap(),
        current["reset_gen"].as_u64().unwrap(),
    )));
    assert_eq!(post(&app, "/api/connection", &list_body), current);
    assert_eq!(app.conn_list_cache_hits(), 1);
}

#[test]
fn m2_gui_start_warms_catalog_styles_and_locks_in_background() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    let catalog = &app.snapshots.gui_reads.catalog;
    assert_eq!(app.snapshots.core_rebuilds(), 0);
    assert!(catalog.lock().unwrap().trees.is_empty());

    let interrupt = Arc::new(Mutex::new(None));
    let warmup = spawn_warmup(Arc::clone(&app), Arc::new(AtomicBool::new(false)), Arc::clone(&interrupt)).unwrap();
    let start = Instant::now();
    while catalog.lock().unwrap().trees.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(5), "the overview did not warm up");
        thread::sleep(Duration::from_millis(5));
    }
    warmup.join().unwrap();
    assert!(catalog.lock().unwrap().locks.is_some());
    assert!(catalog.lock().unwrap().styles.is_some());
    assert!(app.snapshots.gui_reads.generation().last.is_some());
    assert!(!app.snapshots.gui_reads.broken.pending.load(Ordering::Relaxed));
    assert!(app.snapshots.gui_reads.broken.current.lock().unwrap().is_none());
    assert_eq!(app.snapshots.core_rebuilds(), 0);
    assert!(interrupt.lock().unwrap().is_none());

    let stopping_app = Arc::new(app_at(temp.path()));
    spawn_warmup(Arc::clone(&stopping_app), Arc::new(AtomicBool::new(true)), interrupt)
        .unwrap().join().unwrap();
    assert!(stopping_app.snapshots.gui_reads.catalog.lock().unwrap().trees.is_empty());
    assert_eq!(stopping_app.snapshots.core_rebuilds(), 0);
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
    let (mut elsewhere, crossings) = crate::connection::tree_coordinates(&conn, host).unwrap();
    for rows in elsewhere.as_object_mut().unwrap().values_mut() {
        for row in rows.as_array_mut().unwrap() {
            let fields = row.as_object_mut().unwrap();
            fields.remove("placement_id");
            if fields["gloss"].is_null() {
                fields.remove("gloss");
            }
        }
    }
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
    let revision = app.snapshot().unwrap().content_revision();
    assert_eq!(plain, json!({
        "exists": true, "address": "bk/2", "workspace": "agent", "title": "一张卡",
        "kind": "regular", "tree": "bk", "summary": null, "content_revision": revision,
    }));
    let found = get(&app, "/api/resolve", &[("at", &alias), ("summary", "1")]);
    assert_eq!(found["exists"], true);
    assert_eq!(found["address"], to);
    assert_eq!(found["title"], "Promoted");
    assert_eq!(found["summary"]["address"], to);
    let missing = get(&app, "/api/resolve", &[("at", "bk/4|a|1")]);
    assert_eq!(missing, json!({
        "exists": false, "address": "bk/4|a|1", "ancestor": "bk/2", "content_revision": revision,
    }));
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
fn audit_p0_10_batch_resolve_content_revision_tracks_card_edits() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let resolve = || get(&app, "/api/resolve", &[("ats", "bk/2,bk/99")]);
    let before = resolve();
    let revision = before["content_revision"].as_u64().unwrap();
    assert_eq!(before["resolved"]["bk/2"]["address"], "bk/2");

    post(&app, "/api/styles/create", &json!({
        "workspace": "agent", "name": "Surface", "fill": "#dbeafe",
    }));
    let styled = resolve();
    assert_eq!(styled["content_revision"].as_u64(), Some(revision));
    assert!(styled["archive_revision"].as_u64().unwrap() > before["archive_revision"].as_u64().unwrap());

    edit_elsewhere(temp.path(), "Edited Card");
    let edited = resolve();
    assert_eq!(edited["content_revision"].as_u64(), Some(revision + 1));
    assert_eq!(edited["resolved"]["bk/2"]["title"], "Edited Card");
}

#[test]
fn m7_search_cache_matches_snapshot_find_and_reuses_unaffected_shards() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    crate::initialize_database(root).unwrap();
    let (tree_a, _) = ops::create_topic(root, ACCESS, Workspace::Human,
        "# Growth in equilibrium\n\n增长模型讨论经济均衡。\n").unwrap();
    let (tree_b, _) = ops::create_topic(root, ACCESS, Workspace::Agent,
        "# A model of growth\n\n经济模型，长期均衡。\n").unwrap();
    let connection = |tool, args| crate::connection::run(root, ACCESS, tool, &args).unwrap();
    let map = connection("create_connection_tree", json!({"title": "Promotion source", "workspace": "human"}));
    let native = connection("create_connection_card", json!({
        "tree": map["tree"], "parent_coord_id": map["root_coord_id"], "edge": "direct",
        "title": "A promoted note", "body": "The original Handle remains a reference.",
    }));
    let handle = native["handle"].as_str().unwrap();
    let destination = crate::direct_successor(&tree_a).unwrap();
    let plan = connection("promote_card", json!({"at": handle, "to": destination}));
    let promoted = connection("promote_card", json!({
        "at": handle, "to": destination, "confirm": plan["confirm"],
        "plan_hash": plan["plan_hash"], "expected_revision": plan["expected_revision"],
    }));
    assert_eq!(promoted["applied"], true, "{promoted}");

    let app = app_at(root);
    let snapshot = Snapshot::read(root).unwrap();
    assert_eq!(snapshot.canonical(handle), destination);
    let search = |query: &str, workspace: Option<Workspace>, card_type: Option<CardType>| {
        get(&app, "/api/search", &[
            ("q", query),
            ("ws", workspace.map_or("all", Workspace::id)),
            ("type", card_type.map_or("all", CardType::id)),
            ("mode", "plain"),
        ])
    };
    let stats = || app.snapshots.gui_reads.search.lock().unwrap().stats();
    let full_reads = crate::archive::CARD_TEXT_READS.with(|count| count.get());
    for query in ["growth", "均衡", "模型", "经", "，", "。", handle, &destination, ""] {
        let mut expected = snapshot.find(query, None, None, SEARCH_LIMIT);
        expected["mode"] = json!("plain");
        assert_eq!(search(query, None, None), expected, "query {query:?}");
        if query == "growth" {
            assert_eq!(expected["total"], 2);
            let (shards, rebuilt) = stats();
            assert!(shards >= 2);
            assert_eq!(rebuilt, shards, "the cold search builds all Filing shards");
        }
    }
    let filter = (Some(Workspace::Agent), Some(CardType::Idea));
    let mut expected = snapshot.find("growth", filter.0, filter.1, SEARCH_LIMIT);
    expected["mode"] = json!("plain");
    assert_eq!(search("growth", filter.0, filter.1), expected);
    assert_eq!(crate::archive::CARD_TEXT_READS.with(|count| count.get()), full_reads);
    assert_eq!(app.snapshots.core_rebuilds(), 0);
    let (shards, rebuilt) = stats();
    assert_eq!(rebuilt, 0);

    ops::edit(root, ACCESS, &tree_a, Some("# Growth and cycles\n\nA changed body.\n"),
        TypeChange::default(), None).unwrap();
    let after = search("growth", None, None);
    assert_eq!(stats(), (shards, 1), "only Tree A's Filing shard was rebuilt");
    let rows = after["results"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["address"] == tree_a && row["title"] == "Growth and cycles"));
    assert!(rows.iter().any(|row| row["address"] == tree_b && row["title"] == "A model of growth"));
    let mut expected = Snapshot::read(root).unwrap().find("growth", None, None, SEARCH_LIMIT);
    expected["mode"] = json!("plain");
    assert_eq!(after, expected);
}

#[test]
fn sky_uses_compact_snapshot_order_and_preserves_mixed_edges() {
    let temp = small_archive();
    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nBody.\n").unwrap();
    let conn = crate::open_db(temp.path()).unwrap();
    conn.execute(
        "UPDATE cards SET text = ?1, card_title = 'Source' WHERE location = 'bk/2'",
        [format!("# Source\n\n[[one@bk/1|a]] [[{topic}]] [[bk/1|a]] [[two@bk/1|b]] [[Gone]] [[again@bk/1|a]] [[stale@bk/1]].\n")],
    ).unwrap();
    crate::link_index::rebuild(&conn).unwrap();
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
    // The Term list is a live NotHead target and still appears among the Term edges.
    assert_eq!(nodes[index("bk/2")], json!([1, "bk/2", list, "direct", 0, "Source", [a, index(&topic)], [a, b, list]]));
}

#[test]
fn m8_sql_sky_runs_without_snapshot_and_zero_link_parses() {
    let temp = small_archive();
    let connection = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let tree = connection("create_connection_tree", json!({
        "title": "Sky map", "workspace": "human", "attached_to": "bk",
    }));
    let mount = connection("add_coordinate", json!({
        "tree": tree["tree"], "parent_coord_id": tree["root_coord_id"], "edge": "direct",
        "target_at": "bk/1",
    }));
    let native = connection("create_connection_card", json!({
        "tree": tree["tree"], "parent_coord_id": mount["coord_id"], "edge": "side",
        "title": "A native Card", "body": "See [[bk/1|a]].",
    }));
    let app = app_at(temp.path());
    let seal = post(&app, "/api/styles/create", &json!({
        "workspace": "agent", "name": "Sky surface", "fill": "#dbeafe",
    }));
    let before_parses = crate::link::link_body_parse_calls();
    let before_text = crate::archive::CARD_TEXT_READS.with(|count| count.get());
    let sky = get(&app, "/api/sky", &[]);
    let nodes = sky["nodes"].as_array().unwrap();
    let index = |address: &Value| nodes.iter().position(|node| node[1] == *address).unwrap();
    let root = index(&tree["tree"]);
    let card = index(&native["address"]);
    let target = index(&json!("bk/1|a"));
    assert_eq!(nodes[root][2], -1);
    assert_eq!(nodes[card], json!([
        nodes[root][0], native["address"], root, "side", 0, "A native Card", [target], [],
    ]));
    assert_eq!(app.sky_cache_hits(), 0);
    assert_eq!(crate::link::link_body_parse_calls(), before_parses);
    assert_eq!(crate::archive::CARD_TEXT_READS.with(|count| count.get()), before_text);
    assert_eq!(app.snapshots.core_rebuilds(), 0);

    post(&app, "/api/card/styles/add", &json!({"at": "bk/2", "style_id": seal["style"]["style_id"]}));
    let before_parses = crate::link::link_body_parse_calls();
    let styled = get(&app, "/api/sky", &[]);
    assert_eq!(styled["appearance_writes"], sky["appearance_writes"].as_u64().unwrap() + 1);
    assert_eq!(styled["content_revision"], sky["content_revision"]);
    assert_eq!(styled["trees"], sky["trees"]);
    assert_eq!(styled["nodes"], sky["nodes"]);
    assert_eq!(app.sky_cache_hits(), 1);
    assert_eq!(crate::link::link_body_parse_calls(), before_parses);

    let base = get(&app, "/api/spreads", &[]);
    let doc = json!({"current": "desk", "spreads": [{"id": "desk", "name": "Desk", "cards": []}]});
    assert_eq!(post(&app, "/api/spreads", &json!({"base": base, "doc": doc})), doc);
    let before_parses = crate::link::link_body_parse_calls();
    assert_eq!(get(&app, "/api/sky", &[]), styled);
    assert_eq!(app.sky_cache_hits(), 2);
    assert_eq!(crate::link::link_body_parse_calls(), before_parses);
    assert_eq!(app.snapshots.core_rebuilds(), 0);
}

#[test]
fn m4_sky_uses_zero_link_parses_caches_by_content_revision_and_parents_native_connection_cards() {
    let temp = small_archive();
    {
        let conn = crate::open_db(temp.path()).unwrap();
        crate::regenerate_reverse_links_tx(&conn).unwrap();
        crate::link_index::rebuild(&conn).unwrap();
    }
    let connection = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let tree = connection("create_connection_tree", json!({
        "title": "Book map", "workspace": "human", "attached_to": "bk",
    }));
    assert_eq!(tree["tree"], "bk~1");
    let mount1 = connection("add_coordinate", json!({
        "tree": "bk~1", "parent_coord_id": tree["root_coord_id"], "edge": "direct", "target_at": "bk/1",
    }));
    let native1 = connection("create_connection_card", json!({
        "tree": "bk~1", "parent_coord_id": mount1["coord_id"], "edge": "direct",
        "title": "First native", "body": "Under a mount.",
    }));
    assert_eq!(native1["address"], "bk~1#1");
    let mount2 = connection("add_coordinate", json!({
        "tree": "bk~1", "parent_coord_id": native1["coord_id"], "edge": "direct", "target_at": "bk/2",
    }));
    let native2 = connection("create_connection_card", json!({
        "tree": "bk~1", "parent_coord_id": mount2["coord_id"], "edge": "side",
        "title": "Second native", "body": "Under a mount beneath a native Card.",
    }));
    assert_eq!(native2["address"], "bk~1#2");

    let app = app_at(temp.path());
    let seal = post(&app, "/api/styles/create", &json!({
        "workspace": "agent", "name": "Seal",
        "svg": r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#,
    }));
    let initial = get(&app, "/api/overview", &[]);
    let before_parses = crate::link::link_body_parse_calls();
    let raw = app.raw_get("/api/sky", &BTreeMap::new()).expect("raw sky route")
        .unwrap_or_else(|error| panic!("/api/sky: {}", error.message));
    let sky: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(crate::link::link_body_parse_calls(), before_parses);
    assert_eq!(app.sky_cache_hits(), 0);
    let index = |sky: &Value, address: &str| {
        sky["nodes"].as_array().unwrap().iter().position(|node| node[1] == address).unwrap()
    };
    let root = index(&sky, "bk~1");
    let first = index(&sky, "bk~1#1");
    let second = index(&sky, "bk~1#2");
    assert_eq!(sky["nodes"][root][2], -1);
    assert_eq!(sky["nodes"][root][3], "root");
    assert_eq!(sky["nodes"][first][2], root);
    assert_eq!(sky["nodes"][first][3], "direct");
    assert_eq!(sky["nodes"][second][2], first);
    assert_eq!(sky["nodes"][second][3], "side");
    assert_eq!(get(&app, "/api/sky", &[]), sky);
    assert_eq!(app.sky_cache_hits(), 1);

    post(&app, "/api/card/styles/add", &json!({"at": "bk/2", "style_id": seal["style"]["style_id"]}));
    let base = get(&app, "/api/spreads", &[]);
    let doc = json!({"current": "desk", "spreads": [{"id": "desk", "name": "Desk", "cards": []}]});
    assert_eq!(post(&app, "/api/spreads", &json!({"base": base, "doc": doc})), doc);
    let after_appearance = get(&app, "/api/sky", &[]);
    assert_eq!(app.sky_cache_hits(), 2);
    assert_eq!(after_appearance["archive_revision"], initial["revision"].as_u64().unwrap() + 1);
    assert_eq!(after_appearance["appearance_writes"], initial["appearance_writes"].as_u64().unwrap() + 1);
    assert_eq!(after_appearance["content_revision"], sky["content_revision"]);
    assert_eq!(after_appearance["trees"], sky["trees"]);
    assert_eq!(after_appearance["nodes"], sky["nodes"]);

    edit_elsewhere(temp.path(), "Edited title");
    let edited = get(&app, "/api/sky", &[]);
    assert_eq!(app.sky_cache_hits(), 2);
    assert_eq!(edited["content_revision"], sky["content_revision"].as_u64().unwrap() + 1);
    assert_eq!(edited["nodes"][index(&edited, "bk/2")][5], "Edited title");

    let reset_gen = app.snapshots.gui_reads.generation().reset_gen;
    let conn = crate::open_existing_db(temp.path()).unwrap();
    assert_eq!(conn.execute(
        "UPDATE cards SET text = ?1, card_title = 'Raw SQL title' WHERE location = 'bk/2'",
        ["# Raw SQL title\n\nAn unversioned edit.\n"],
    ).unwrap(), 1);
    let raw_edited = get(&app, "/api/sky", &[]);
    assert_eq!(app.sky_cache_hits(), 2);
    assert_eq!(app.snapshots.gui_reads.generation().reset_gen, reset_gen + 1);
    assert_eq!(raw_edited["archive_revision"], edited["archive_revision"]);
    assert_eq!(raw_edited["content_revision"], edited["content_revision"]);
    assert_eq!(raw_edited["nodes"][index(&raw_edited, "bk/2")][5], "Raw SQL title");
    // Re-sync the Link index after simulating an external raw-SQL edit so the subsequent supported write can verify integrity.
    crate::link_index::rebuild(&conn).unwrap();

    // A Connection root has one Direct child. Inserting a native child at the root moves the
    // old Direct mount beneath it, so check the root child and the updated mount ancestry here.
    let native3 = connection("create_connection_card", json!({
        "tree": "bk~1", "parent_coord_id": tree["root_coord_id"], "edge": "direct",
        "title": "Third native", "body": "Directly under the root.",
    }));
    assert_eq!(native3["address"], "bk~1#3");
    let final_sky = get(&app, "/api/sky", &[]);
    let third = index(&final_sky, "bk~1#3");
    assert_eq!(final_sky["nodes"][third][2], index(&final_sky, "bk~1"));
    assert_eq!(final_sky["nodes"][third][3], "direct");
    assert_eq!(final_sky["nodes"][index(&final_sky, "bk~1#1")][2], third);
    assert_eq!(final_sky["nodes"][index(&final_sky, "bk~1#2")][2], index(&final_sky, "bk~1#1"));
}

/// #255: boot and polling use the Overview's Lock badges. The page reads Lock details,
/// stored Markdown, and full inbound lists on demand, and draws arcs from `inbound_near`.
#[test]
fn the_page_reads_what_the_lean_answer_leaves_out_on_request() {
    for name in ["boot", "refresh", "watchForChanges", "updateFromOverview", "takeOverview"] {
        let start = APP_JS.find(&format!("function {name}(")).unwrap_or_else(|| panic!("missing {name}"));
        let body = &APP_JS[start..start + APP_JS[start..].find("\n  }\n").unwrap()];
        assert!(!body.contains("api('locks") && !body.contains("loadLocks("), "{name} fetched Locks");
    }
    assert!(APP_JS.contains("card.inbound_near"), "the Map's arcs come from inbound_near");
    for needle in [
        "async function cardWith(card, part)",
        "card = await cardWith(card, 'text');",
        "(await cardWith(card, 'text')).text",
        "referredBy(await cardWith(card, 'inbound'))",
        "(await cardWith(card, 'inbound')).term_uses",
        "if (overview.locks !== state.locksPrint || JSON.stringify(overview.lock_integrity) !== JSON.stringify(state.lockIntegrity)) {\n      state.locks = null;\n      locksGeneration++;",
        "state.locksPrint = overview.locks;",
        "state.activeLocks = overview.active_locks || [];",
        "const summary = await api('locks?summary=1');",
        "if (generation !== locksGeneration) continue;\n        state.locks = summary;",
        "locks = await loadLocks();",
        "await api('locks?id=' + enc(lock.lock_id))",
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
    crate::link_index::rebuild(&tx).expect("populate Link index for math fixture");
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
    let head = get(&app, "/api/card", &[("at", "bk/1")]);
    let warm_start = Instant::now();
    let example = get(&app, "/api/card", &[("at", "bk/1|a")]);
    let warm_took = warm_start.elapsed();
    let theory = get(&app, "/api/card", &[("at", "bk/20")]);
    // M5 serves /api/card directly from a single SQLite transaction without touching the shared Snapshot.
    assert_eq!(snapshot.model_index_builds(), 0);
    assert_eq!(snapshot.math_index_builds(), 0);
    assert_eq!(snapshot.citers_builds(), 0);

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

#[test]
fn snapshot_lazy_indexes_serve_tree_cards_and_card_by_id_without_summaries() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let topic = post(&app, "/api/create", &json!({
        "kind": "topic", "workspace": "agent", "text": "# Topic\n\nTopic body.\n",
    }));
    let child = post(&app, "/api/create", &json!({
        "kind": "direct", "at": topic["address"], "text": "# Child\n\nChild body.\n",
    }));
    post(&app, "/api/create", &json!({
        "kind": "direct", "at": child["address"], "text": "# Second child\n\nChild body.\n",
    }));

    // This UUID is also a valid Citation key, used by a different, live Literature Card.
    let retired_id = "a0000000-0000-4000-8000-000000000001";
    let unknown_id = "a0000000-0000-4000-8000-000000000002";
    let mut conn = crate::open_existing_db(temp.path()).unwrap();
    let tx = conn.transaction().unwrap();
    tx.execute(
        "INSERT INTO cards(citation_key, is_topic, is_lit, bibtex, text, workspace)
         VALUES (?1, 0, 1, ?2, '# UUID citation', 'agent')",
        rusqlite::params![retired_id, format!("@book{{{retired_id}, title={{UUID citation}}}}")],
    )
    .unwrap();
    crate::coord::sync_raw_seeded_cards_for_test(&tx).unwrap();
    tx.execute(
        "INSERT INTO card_identity(card_id, owner_workspace, status, last_address, last_title, retired_at_rev)
         VALUES (?1, 'agent', 'retired', 'bk/3', 'Deleted Card', 1)",
        [retired_id],
    )
    .unwrap();
    tx.commit().unwrap();

    let snapshot = app.snapshot().unwrap();
    let book_indices: Vec<_> = snapshot.cards
        .iter()
        .enumerate()
        .filter_map(|(index, card)| (snapshot.filing_tree(card) == "bk").then_some(index))
        .collect();
    assert_eq!(book_indices.len(), 6);
    assert_eq!(snapshot.cards_by_tree("bk"), book_indices.as_slice());
    assert!(snapshot.cards_by_tree("nonexistent").is_empty());

    let expected = &snapshot.by_address["bk/2"];
    let card_id = snapshot.card_id(expected.row_id).unwrap();
    let card = snapshot.card_by_id(card_id).expect("live Card by UUID");
    assert_eq!(card.row_id, expected.row_id);
    assert_eq!(card.address, "bk/2");
    assert!(snapshot.by_address[retired_id].is_lit);
    assert!(snapshot.card_by_id(retired_id).is_none());
    assert!(snapshot.card_by_id(unknown_id).is_none());

    let raw = snapshot.tree_cards_raw("bk").expect("raw summaries for bk");
    let fresh = Snapshot::read(temp.path()).unwrap();
    assert_eq!(Some(raw), fresh.summaries().tree_cards("bk"));
    assert!(!snapshot.summaries_initialized());

    let live = get(&app, "/api/card", &[("at", card_id)]);
    assert_eq!(live["address"], "bk/2");
    assert_eq!(live["card_id"], card_id);
    let query = BTreeMap::from([("at".to_string(), retired_id.to_string())]);
    let (status, body) = api_response(app.route(&Method::Get, "/api/card", &query, &Value::Null));
    assert_eq!(
        status, 400,
        "a retired UUID takes precedence over its matching Citation key: {body}",
    );
}

#[test]
fn coordinate_path_recursive_cte_handles_deep_chains_and_integrity_errors() {
    use crate::coord::{coordinate, coordinate_path, resolve_coordinate_path};

    let temp = tempfile::tempdir().unwrap();
    crate::initialize_database(temp.path()).unwrap();
    let mut conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.transaction().unwrap();
    let seed = |address: &str, topic: bool| {
        tx.execute(
            "INSERT INTO cards(location, is_topic, is_lit, text, workspace)
             VALUES (?1, ?2, 0, '# Coordinate fixture', 'agent')",
            rusqlite::params![address, topic],
        )
        .unwrap();
    };
    for depth in 0..=40 {
        seed(&format!("0/{depth}"), depth == 0);
    }
    seed("0/40|c", false);
    seed("1/0", true);
    crate::coord::sync_raw_seeded_cards_for_test(&tx).unwrap();
    tx.commit().unwrap();

    let side_row = resolve_coordinate_path(&conn, "0/40|c").unwrap();
    assert_eq!(side_row.slot, Some(3));
    let (path, statements) = with_sql_trace(&mut conn, |conn| {
        coordinate_path(conn, &side_row).unwrap()
    });
    assert_eq!(path, "0/40|c");

    let first = resolve_coordinate_path(&conn, "0/1").unwrap();
    let other_root = resolve_coordinate_path(&conn, "1/0").unwrap();
    let absent_parent = crate::coord::new_uuid().unwrap();
    let cycle = format!("cycle at Coordinate {}", side_row.coord_id);
    let check_error = |conn: &rusqlite::Connection, expected: &str| {
        let row = coordinate(conn, &side_row.coord_id).unwrap().unwrap();
        assert_eq!(coordinate_path(conn, &row).unwrap_err().to_string(), expected);
    };
    // Give each corrupt chain its own rolled-back transaction on this fixture connection.
    conn.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    for (parent, expected) in [
        (Some(side_row.coord_id.as_str()), cycle.as_str()),
        (Some(absent_parent.as_str()), "Coordinate's parent is missing"),
        (Some(other_root.coord_id.as_str()), "Coordinate's parent is in a different Tree"),
        (None, "Coordinate does not lead to its Tree root"),
    ] {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "UPDATE coordinates SET parent_coord_id = ?1 WHERE coord_id = ?2",
            rusqlite::params![parent, first.coord_id],
        )
        .unwrap();
        check_error(&tx, expected);
        tx.rollback().unwrap();
    }
    let tx = conn.transaction().unwrap();
    tx.execute("UPDATE coordinates SET slot = NULL WHERE coord_id = ?1", [&side_row.coord_id])
        .unwrap();
    check_error(&tx, "missing Side slot");
    tx.rollback().unwrap();

    let coordinate_reads = statements.iter()
        .filter(|sql| {
            let normalized = sql.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
            let normalized = normalized.to_ascii_lowercase();
            normalized.contains("from coordinates") || normalized.contains("join coordinates")
        })
        .count();
    assert!(
        coordinate_reads <= 1,
        "resolving a 40-hop chain queried Coordinates {coordinate_reads} times",
    );
}

fn archive_with_book_subtree_mount() -> (tempfile::TempDir, Value, Value) {
    let temp = small_archive();
    {
        let conn = crate::open_db(temp.path()).unwrap();
        crate::regenerate_reverse_links_tx(&conn).unwrap();
        crate::link_index::rebuild(&conn).unwrap();
    }
    let connection = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let tree = connection("create_connection_tree", json!({
        "title": "Book map", "workspace": "human", "attached_to": "bk",
    }));
    assert_eq!(tree["tree"], "bk~1");
    let mount = connection("add_coordinate", json!({
        "tree": "bk~1", "parent_coord_id": tree["root_coord_id"], "edge": "direct", "target_at": "bk/2",
    }));
    (temp, tree, mount)
}

#[test]
fn card_places_lightweight_includes_edge_without_tree_shape() {
    let (temp, _, mount) = archive_with_book_subtree_mount();
    crate::connection::run(temp.path(), ACCESS, "add_coordinate", &json!({
        "tree": "bk~1", "parent_coord_id": mount["coord_id"], "edge": "side", "target_at": "bk/2",
    }))
    .unwrap();

    let card_id = mount["card_id"].as_str().unwrap();
    let mut conn = crate::open_existing_db(temp.path()).unwrap();
    let (lightweight, statements) = with_sql_trace(&mut conn, |conn| {
        crate::connection::card_places_lightweight(conn, ACCESS, card_id).unwrap()
    });
    assert_eq!(
        statements.iter().filter(|sql| sql.contains("FROM coordinates WHERE tree_id =")).count(),
        0,
        "places must not load a TreeShape: {statements:?}",
    );
    let app = app_at(temp.path());
    let card = get(&app, "/api/card", &[("at", "bk/2"), ("places", "1")]);
    assert_eq!(card["places"].as_array().unwrap(), &lightweight);
    assert_eq!(lightweight.len(), 3);
    for (coord, edge, is_filing, repeat_count) in [
        ("bk/2", "direct", true, 1),
        ("bk~1/1", "direct", false, 2),
        ("bk~1/1|a", "side", false, 2),
    ] {
        let row = lightweight.iter().find(|row| row["coord"] == coord)
            .unwrap_or_else(|| panic!("no place at {coord}: {lightweight:?}"));
        assert_eq!(row["edge"], edge, "edge at {coord}");
        assert_eq!(row["is_filing"], is_filing, "filing at {coord}");
        assert_eq!(row["repeat_count"], repeat_count, "host repeats at {coord}");
        assert_eq!(row["places"], 3, "total places at {coord}");
        assert!(row.get("can_edit_card").is_none(), "unexpected Card permission at {coord}");
    }
}

#[test]
fn resolve_place_returns_host_metadata_status_and_revision() {
    let (temp, tree, mount) = archive_with_book_subtree_mount();
    crate::connection::run(temp.path(), ACCESS, "create_connection_card", &json!({
        "tree": "bk~1", "parent_coord_id": mount["coord_id"], "edge": "direct",
        "title": "Native Card", "body": "Notes from the book map.",
    }))
    .unwrap();
    ops::create_topic(temp.path(), ACCESS, Workspace::Agent, "# Topic\n\nTopic body.\n").unwrap();

    let app = app_at(temp.path());
    let conn = crate::open_existing_db(temp.path()).unwrap();
    let bookmark = format!("place:{}", mount["coord_id"].as_str().unwrap());
    let resolve = |at: &str| get(&app, "/api/resolve", &[("at", at)]);
    let live_revision = crate::link_index::revision(&conn).unwrap();
    let live_content = app.snapshot().unwrap().content_revision();
    let live = resolve(&bookmark);

    let plan = post(&app, "/api/delete", &json!({"at": "bk/2"}));
    post(&app, "/api/delete", &json!({
        "at": "bk/2", "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
    }));
    let missing_revision = crate::link_index::revision(&conn).unwrap();
    assert!(missing_revision > live_revision);
    let missing_content = app.snapshot().unwrap().content_revision();
    let missing = resolve(&bookmark);

    assert_eq!(resolve("bk~1#1"), json!({
        "exists": true, "address": "bk~1#1", "workspace": "human", "title": "Native Card",
        "kind": "regular", "tree": "bk~1", "summary": null, "content_revision": missing_content,
    }));
    assert_eq!(resolve("bk/1"), json!({
        "exists": true, "address": "bk/1", "workspace": "agent", "title": "术语表",
        "kind": "regular", "tree": "bk", "summary": null, "content_revision": missing_content,
    }));
    for (answer, status, address, revision, content_revision) in [
        (live, "live", Some("bk/2"), live_revision, live_content),
        (missing, "missing", None, missing_revision, missing_content),
    ] {
        assert_eq!(answer, json!({
            "exists": true, "coord_id": mount["coord_id"], "card_id": mount["card_id"],
            "host_tree": "bk~1", "host_tree_id": tree["tree_id"], "host_role": "connection",
            "status": status, "address": address, "archive_revision": revision, "content_revision": content_revision,
        }));
    }

    let unknown = format!("place:{}", crate::coord::new_uuid().unwrap());
    assert_eq!(resolve(&unknown), json!({
        "exists": false, "address": unknown, "ancestor": null, "archive_revision": missing_revision,
        "content_revision": missing_content,
    }));
}

fn station_view_query(id: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("id".into(), id.into()), ("view".into(), "stations".into())])
}

fn raw_tree_json(app: &App, query: &BTreeMap<String, String>) -> String {
    app.raw_get("/api/tree", query)
        .expect("raw tree route")
        .unwrap_or_else(|error| panic!("raw tree response: {}", error.message))
}

#[test]
fn audit_p1_04_concurrent_same_key_tree_cache_shares_single_flight() {
    let temp = small_archive();
    let app = Arc::new(app_at(temp.path()));
    app.snapshots.fresh().unwrap();
    let gate = app.tree_cache.build_gate.lock().unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    let readers = [send.clone(), send].map(|send| {
        let app = Arc::clone(&app);
        thread::spawn(move || {
            let query = BTreeMap::from([("id".into(), "bk".into())]);
            send.send(raw_tree_json(&app, &query)).unwrap();
        })
    });
    let start = Instant::now();
    loop {
        {
            let cache = app.tree_cache.lock();
            if cache.waiters == 1 {
                assert_eq!(cache.in_flight.len(), 1);
                assert!(cache.entries.is_empty());
                break;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(5), "the second request never waited for the build");
        thread::sleep(Duration::from_millis(5));
    }
    drop(gate);
    let first = receive.recv_timeout(Duration::from_secs(5)).expect("the first tree response");
    let second = receive.recv_timeout(Duration::from_secs(5)).expect("the second tree response");
    for reader in readers {
        reader.join().unwrap();
    }
    assert_eq!(first, second);
    let cache = app.tree_cache.lock();
    assert_eq!(cache.entries.len(), 1);
    assert_eq!(cache.hits, 1);
    assert_eq!(cache.waiters, 0);
    assert!(cache.in_flight.is_empty());
}

#[test]
fn audit_p1_04_older_tree_builder_cannot_replace_a_newer_entry() {
    let cache = TreeCache::default();
    let old_key = TreeCacheKey {
        archive_id: "archive".into(), content_revision: 1, reset_gen: 0,
        tree_key: "bk".into(), stations: false,
    };
    let new_key = TreeCacheKey { content_revision: 2, ..old_key.clone() };
    let older = cache.get_or_build(old_key).err().expect("older builder");
    let newer = cache.get_or_build(new_key.clone()).err().expect("newer builder");
    assert_eq!(cache.lock().in_flight.len(), 2);

    let expected = newer.finish("newer tree".into());
    let returned = older.finish("older tree".into());
    assert_eq!(returned.as_str(), "older tree");
    let hit = cache.get_or_build(new_key).ok().expect("the newer entry is cached");
    assert!(Arc::ptr_eq(&hit, &expected));
    let state = cache.lock();
    assert_eq!(state.entries.len(), 1);
    assert!(state.in_flight.is_empty());
}

#[test]
fn m3_tree_cache_serves_hits_across_style_and_spread_writes_with_fresh_envelope() {
    let (temp, host, mount) = archive_with_book_subtree_mount();
    let app = app_at(temp.path());
    let write = |path, body| {
        app.answer_write(&Method::Post, path, &BTreeMap::new(), &body)
            .unwrap_or_else(|error| panic!("{path}: {}", error.message))
    };
    let seal = write("/api/styles/create", json!({
        "workspace": "agent", "name": "Seal",
        "svg": r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#,
    }));
    let book = |id: &str| get(&app, "/api/tree", &[("id", id)]);
    let stations = |id: &str| get(&app, "/api/tree", &[("id", id), ("view", "stations")]);
    let original_book = book("bk");
    let original_stations = stations("bk~1");
    assert_eq!(app.tree_cache_hits(), 0);
    assert_eq!(book(original_book["tree_id"].as_str().unwrap()), original_book);
    assert_eq!(stations(host["tree_id"].as_str().unwrap()), original_stations);
    assert_eq!(app.tree_cache_hits(), 2);

    let added = write("/api/card/styles/add", json!({"at": "bk/2", "style_id": seal["style"]["style_id"]}));
    let styled_book = book("bk");
    let styled_stations = stations("bk~1");
    assert_eq!(app.tree_cache_hits(), 4);
    let without_envelope = |mut value: Value| {
        let fields = value.as_object_mut().unwrap();
        for key in ["archive_revision", "content_revision", "appearance_writes"] {
            fields.remove(key);
        }
        value
    };
    for (after, before) in [(&styled_book, original_book), (&styled_stations, original_stations)] {
        assert_eq!(after["archive_revision"], added["archive_revision"]);
        assert_eq!(after["archive_revision"].as_u64(), Some(before["archive_revision"].as_u64().unwrap() + 1));
        assert_eq!(after["appearance_writes"].as_u64(), Some(before["appearance_writes"].as_u64().unwrap() + 1));
        assert_eq!(after["content_revision"], before["content_revision"]);
        assert_eq!(without_envelope(after.clone()), without_envelope(before));
    }

    let base = get(&app, "/api/spreads", &[]);
    let doc = json!({"current": "desk", "spreads": [{"id": "desk", "name": "Desk", "cards": []}]});
    assert_eq!(write("/api/spreads", json!({"base": base, "doc": doc})), doc);
    assert_eq!(book("bk"), styled_book);
    assert_eq!(stations("bk~1"), styled_stations);
    assert_eq!(app.tree_cache_hits(), 6);

    let title_of_book_card = |tree: &Value| {
        tree["cards"].as_array().unwrap().iter().find(|card| card["address"] == "bk/2").unwrap()["title"].clone()
    };
    let reset_gen = styled_book["reset_gen"].as_u64().unwrap();
    edit_elsewhere(temp.path(), "M3 content edit");
    let edited_book = book("bk");
    let edited_stations = stations("bk~1");
    assert_eq!(app.tree_cache_hits(), 6);
    assert_eq!(edited_book["reset_gen"], reset_gen);
    assert_eq!(edited_stations["reset_gen"], reset_gen);
    assert_eq!(edited_book["content_revision"].as_u64(), Some(styled_book["content_revision"].as_u64().unwrap() + 1));
    assert_eq!(title_of_book_card(&edited_book), "M3 content edit");
    assert_eq!(station_by_id(&edited_stations, &mount["coord_id"])["title"], "M3 content edit");

    let conn = crate::open_existing_db(temp.path()).unwrap();
    let text = "# M3 raw edit\n\nFresh text after an unstamped write.\n";
    assert_eq!(conn.execute("UPDATE cards SET text = ?1 WHERE location = 'bk/2'", [text]).unwrap(), 1);
    let raw_book = book("bk");
    let raw_stations = stations("bk~1");
    assert_eq!(app.tree_cache_hits(), 6);
    assert_eq!(raw_book["reset_gen"], reset_gen + 1);
    assert_eq!(raw_stations["reset_gen"], reset_gen + 1);
    assert_eq!(raw_book["tree_rev"], edited_book["tree_rev"]);
    assert_eq!(raw_stations["tree_rev"], edited_stations["tree_rev"]);
    assert_eq!(raw_book["archive_revision"], edited_book["archive_revision"]);
    assert_eq!(raw_book["content_revision"], edited_book["content_revision"]);
    assert_eq!(title_of_book_card(&raw_book), "M3 raw edit");
    let raw_station = station_by_id(&raw_stations, &mount["coord_id"]);
    assert_eq!(raw_station["title"], "M3 raw edit");
    assert_eq!(raw_station["excerpt"], "Fresh text after an unstamped write.");
}

#[test]
fn m3_slim_tree_hoists_homes_omits_aliases_and_uses_zero_link_parses() {
    let (temp, host, mount) = archive_with_book_subtree_mount();
    let connection = |tool, args| crate::connection::run(temp.path(), ACCESS, tool, &args).unwrap();
    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nBody.\n").unwrap();
    let (other_topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Other topic\n\nBody.\n").unwrap();
    let topic_mount = connection("add_coordinate", json!({
        "tree": "bk~1", "parent_coord_id": mount["coord_id"], "edge": "side",
        "target_at": topic,
    }));
    let repeated = connection("add_coordinate", json!({
        "tree": "bk~1", "parent_coord_id": mount["coord_id"], "edge": "direct", "target_at": "bk/2",
    }));
    let secondary = connection("add_coordinate", json!({
        "tree": crate::tree_id(&other_topic), "parent": other_topic, "edge": "direct",
        "target_at": "bk/2", "gloss": "Read in the Topic",
    }));
    let edge = connection("connect_placements", json!({
        "tree": "bk~1", "from_coord_id": mount["coord_id"], "to_coord_id": repeated["coord_id"],
        "direction": "directed", "note": "Same Card, different Coordinates.",
    }));

    let conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.unchecked_transaction().unwrap();
    tx.execute("UPDATE cards SET card_type = 'model', model_facet = '设定' WHERE location = 'bk/2'", []).unwrap();
    tx.execute(
        "INSERT INTO cards(location, is_topic, is_lit, text, workspace, card_type)
         VALUES ('bk/3', 0, 0, ?1, 'agent', 'model')",
        ["# Model\n\n依赖 [[bk/2]]。\n"],
    ).unwrap();
    crate::coord::sync_raw_seeded_cards_for_test(&tx).unwrap();
    tx.commit().unwrap();

    let app = app_at(temp.path());
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.model_index_builds(), 0);
    let before = crate::link::link_body_parse_calls();
    let (map, sql) = with_request_sql_trace(|| get(&app, "/api/tree", &[("id", "bk~1")]));
    let book = get(&app, "/api/tree", &[("id", "bk")]);
    let stations = get(&app, "/api/tree", &[("id", "bk~1"), ("view", "stations")]);
    assert_eq!(crate::link::link_body_parse_calls(), before);
    assert_eq!(map["coordinate_cards"]["bk/2"]["head"], "bk/3");
    assert_eq!(map["coordinate_cards"]["bk/2"]["head"], snapshot.summary(&snapshot.by_address["bk/2"])["head"]);
    let root = book["cards"].as_array().unwrap().iter().find(|row| row["address"] == "bk").unwrap();
    for field in ["facet", "form", "level", "emphasis", "head", "term", "term_role", "term_list",
        "restatement", "links", "term_use_targets", "ordinary_and_term", "kinds", "lock", "pinned_by",
        "style_ids", "tree_style_id", "home_tree_key", "home_role", "home_hue", "can_style_tree"]
    {
        assert!(root.get(field).is_none(), "{field}: {root}");
    }

    let host_id = host["tree_id"].as_str().unwrap();
    let book_id = book["tree_id"].as_str().unwrap();
    let topic_id = station_by_id(&stations, &topic_mount["coord_id"])["home_tree_id"].as_str().unwrap();
    for answer in [&map, &stations] {
        assert_eq!(answer["can_edit_coordinate"], true);
        for (id, key, role) in [(host_id, "bk~1", "connection"), (book_id, "bk", "literature"),
            (topic_id, crate::tree_id(&topic), "topic")]
        {
            assert_eq!(answer["homes"][id], json!({
                "key": key, "role": role, "hue": answer["homes"][id]["hue"], "can_style_tree": true,
            }));
            assert!(answer["homes"][id]["hue"].as_u64().is_some_and(|hue| u16::try_from(hue).is_ok()));
        }
        assert!(answer.get("styles").is_none());
        assert!(answer.get("tree_style_id").is_none());
        for row in answer["coordinates"].as_array().unwrap() {
            for field in ["placement_id", "can_edit_coordinate", "can_edit_placement", "style_ids",
                "tree_style_id", "home_tree_key", "home_role", "home_hue", "can_style_tree"]
            {
                assert!(row.get(field).is_none(), "{field}: {row}");
            }
        }
        assert_eq!(answer["connections"][0], json!({
            "connection_id": edge["connection_id"], "from_coord_id": mount["coord_id"],
            "to_coord_id": repeated["coord_id"], "direction": edge["direction"],
            "relation_label": edge["relation_label"], "relation_kind": edge["relation_kind"],
            "note": "Same Card, different Coordinates.",
        }));
    }
    let book_elsewhere = map["elsewhere"]["bk/2"].as_array().unwrap();
    let filing = book_elsewhere.iter().find(|row| row["is_filing"] == true).unwrap();
    assert_eq!(filing["coord"], "bk/2");
    assert_eq!(filing["tree_id"], book_id);
    assert!(filing.get("gloss").is_none());
    let secondary_place = book_elsewhere.iter().find(|row| row["coord_id"] == secondary["coord_id"]).unwrap();
    assert_eq!(secondary_place["coord"], secondary["coord"]);
    assert_eq!(secondary_place["gloss"], "Read in the Topic");
    let topic_place = &map["elsewhere"][topic.as_str()][0];
    assert_eq!(topic_place["coord"], topic);
    assert_eq!(topic_place["tree_id"], topic_id);
    let other_topic_id = secondary_place["tree_id"].as_str().unwrap();
    for id in [book_id, topic_id, other_topic_id] {
        let shape_query = format!("FROM coordinates WHERE tree_id = '{id}' ORDER BY coord_id");
        assert!(sql.iter().all(|sql| !sql.contains(&shape_query)), "loaded foreign shape {id}");
    }
    for row in map["elsewhere"].as_object().unwrap().values().flat_map(|rows| rows.as_array().unwrap()) {
        assert!(row.get("placement_id").is_none(), "{row}");
    }
    let cross = &book["crossings"]["bk~1"];
    assert!(cross.get("exits").is_none());
    assert!(cross["exits_by_coord"].is_object());
    assert_eq!(cross["stations"].as_array().unwrap().len(), 2);
    for station in cross["stations"].as_array().unwrap() {
        assert!(station.get("placement_id").is_none());
        assert_eq!(station["home_address"], "bk/2");
        assert_eq!(station["target_coord_ids"], json!([filing["coord_id"]]));
    }
    let lines = cross["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    for line in lines {
        assert!(line.get("from_placement_id").is_none() && line.get("to_placement_id").is_none());
        assert_eq!(line["from_coord_id"], mount["coord_id"]);
        assert_eq!(line["to_coord_id"], repeated["coord_id"]);
    }
    assert_eq!(lines.iter().find(|line| line["kind"] == "connection").unwrap()["note"],
        "Same Card, different Coordinates.");
}

#[test]
fn station_view_returns_identical_flat_json_from_raw_get_and_route() {
    let (temp, tree, mount) = archive_with_book_subtree_mount();
    let app = app_at(temp.path());
    let connection = |tool: &str, args| post(&app, "/api/connection", &json!({"tool": tool, "args": args}));
    let native = connection("create_connection_card", json!({
        "tree": "bk~1", "parent_coord_id": mount["coord_id"], "title": "Native note", "body": "Reading notes.",
    }));
    let edge = connection("connect_placements", json!({
        "tree": "bk~1", "from_coord_id": mount["coord_id"], "to_coord_id": native["coord_id"],
    }));
    for (address, title) in [("0/0", "First Topic"), ("1/0", "Second Topic")] {
        let text = format!("# {title}\n\nTopic body.\n");
        let (at, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, &text).unwrap();
        assert_eq!(at, address);
    }
    let standalone = connection("create_connection_tree", json!({"title": "Standalone"}));
    assert_eq!(standalone["tree"], "~1");

    let legacy = get(&app, "/api/tree", &[("id", "bk~1")]);
    let default_query = BTreeMap::from([("id".into(), "bk~1".into())]);
    let legacy_raw: Value = serde_json::from_str(&raw_tree_json(&app, &default_query)).unwrap();
    assert_eq!(legacy, legacy_raw);
    for key in ["cards", "coordinate_cards", "elsewhere", "crossings"] {
        assert!(legacy.get(key).is_some(), "default tree response lacks {key}");
    }
    assert!(legacy.get("placements").is_none());
    assert_eq!(legacy["cards"].as_array().unwrap().len(), 2);
    assert_eq!(legacy["coordinate_cards"]["bk/2"]["address"], "bk/2");
    assert_eq!(legacy["connections"][0]["from_coord_id"], edge["from_coord_id"]);

    let mcp = connection("get_connection_tree", json!({"tree": "bk~1"}));
    assert_eq!(mcp["coordinates"].as_array().unwrap().len(), 3);
    assert_eq!(mcp["coordinates"], mcp["placements"]);
    assert_eq!(mcp["root_placement_id"], tree["root_coord_id"]);
    assert_eq!(mcp["total_placements"], 3);
    assert_eq!(mcp.get("next_cursor"), Some(&Value::Null));
    assert!(mcp["counts"].is_string());
    assert_eq!(mcp["coordinates"][1]["placement_id"], mount["coord_id"]);
    assert_eq!(mcp["connections"][0]["connection_id"], edge["connection_id"]);
    assert!(mcp["connections"][0]["sentence"].is_string());

    let query = station_view_query("bk~1");
    let raw: Value = serde_json::from_str(&raw_tree_json(&app, &query)).unwrap();
    let (status, routed) = api_response(app.route(&Method::Get, "/api/tree", &query, &Value::Null));
    assert_eq!(status, 200, "{routed}");
    assert_eq!(raw, routed);
    for key in [
        "tree", "tree_id", "role", "workspace", "title", "untitled", "purpose", "attached_tree_id",
        "attached_to", "subtree_num", "root_coord_id", "archive_revision", "total_coordinates",
        "locked", "can_edit_tree", "can_edit_coordinate", "hue", "can_style_tree", "homes",
        "coordinates", "connections",
    ] {
        assert!(raw.get(key).is_some(), "station view lacks {key}");
    }
    for key in [
        "cards", "coordinate_cards", "placements", "elsewhere", "crossings", "root_placement_id",
        "total_placements", "counts", "next_cursor", "styles", "tree_style_id",
    ] {
        assert!(raw.get(key).is_none(), "station view includes {key}");
    }
    assert_eq!(raw["tree"], "bk~1");
    assert_eq!(raw["role"], "connection");
    assert_eq!(raw["tree_id"], tree["tree_id"]);
    assert_eq!(raw["root_coord_id"], tree["root_coord_id"]);
    assert_eq!(raw["attached_to"], "bk");
    assert_eq!(raw["total_coordinates"], 3);
    let rows = raw["coordinates"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        for key in [
            "placement_id", "parent_id", "ordinal", "can_edit_placement", "host", "tree", "tree_id",
            "tree_role", "host_workspace", "bookmark", "citation", "repeat_count",
            "can_edit_coordinate", "style_ids", "tree_style_id", "home_tree_key", "home_hue",
        ] {
            assert!(row.get(key).is_none(), "station includes {key}: {row}");
        }
    }
    assert_eq!(raw["connections"].as_array().unwrap().len(), 1);
    assert_eq!(raw["connections"][0]["connection_id"], edge["connection_id"]);

    for id in ["bk", "1"] {
        let query = station_view_query(id);
        assert!(app.raw_get("/api/tree", &query).expect("raw tree route").is_err(), "raw accepted {id}");
        let (status, body) = api_response(app.route(&Method::Get, "/api/tree", &query, &Value::Null));
        assert_eq!(status, 400, "stations view for {id}: {body}");
    }
}

fn read_with_concurrent_write<T: Send, U>(
    pause_at: &'static str,
    read: impl FnOnce() -> T + Send,
    write: impl FnOnce() -> U,
) -> (T, U) {
    thread::scope(|scope| {
        let (reached, ready) = std::sync::mpsc::channel();
        let (resume, resumed) = std::sync::mpsc::channel();
        let reader = scope.spawn(move || {
            let mut reached = Some(reached);
            with_request_sql_trace_observing(read, move |sql| {
                if sql.contains(pause_at)
                    && let Some(reached) = reached.take()
                    && reached.send(()).is_ok()
                {
                    let _ = resumed.recv();
                }
            }).0
        });
        ready.recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|error| panic!("reader did not reach {pause_at}: {error}"));
        let after_write = write();
        resume.send(()).unwrap();
        (reader.join().unwrap(), after_write)
    })
}

/// Capture connections opened by the synchronous request on this test thread.
fn with_request_sql_trace<T>(run: impl FnOnce() -> T) -> (T, Vec<String>) {
    with_request_sql_trace_observing(run, |_| {})
}

fn with_request_sql_trace_observing<T>(
    run: impl FnOnce() -> T,
    observe: impl FnMut(&str) + 'static,
) -> (T, Vec<String>) {
    use rusqlite::{auto_extension, ffi};
    use std::ffi::{c_char, c_int};

    struct Trace {
        statements: Vec<String>,
        observe: Box<dyn FnMut(&str)>,
    }
    thread_local! {
        static TRACE: RefCell<Option<Trace>> = const { RefCell::new(None) };
    }
    fn record(sql: &str) {
        TRACE.with_borrow_mut(|trace| {
            if let Some(trace) = trace {
                trace.statements.push(sql.to_string());
                (trace.observe)(sql);
            }
        });
    }
    fn attach(mut conn: rusqlite::Connection) -> rusqlite::Result<()> {
        if TRACE.with_borrow(Option::is_some) {
            conn.trace(Some(record));
        }
        Ok(())
    }
    unsafe extern "C" fn initialize(
        db: *mut ffi::sqlite3,
        error: *mut *mut c_char,
        _: *const ffi::sqlite3_api_routines,
    ) -> c_int {
        // SAFETY: SQLite supplies the open handle and error pointer to this callback.
        unsafe { auto_extension::init_auto_extension(db, error, attach) }
    }
    struct TraceGuard;
    impl Drop for TraceGuard {
        fn drop(&mut self) {
            auto_extension::cancel_auto_extension(initialize);
            TRACE.with_borrow_mut(|trace| *trace = None);
        }
    }

    static REGISTRATION: Mutex<()> = Mutex::new(());
    let _registration = REGISTRATION.lock().unwrap_or_else(|error| error.into_inner());
    // SAFETY: initialize only installs a callback on the supplied handle, and never opens a DB.
    unsafe { auto_extension::register_auto_extension(initialize) }.unwrap();
    let _guard = TraceGuard;
    TRACE.with_borrow_mut(|trace| {
        *trace = Some(Trace { statements: Vec::new(), observe: Box::new(observe) });
    });
    let result = run();
    let statements = TRACE.with_borrow_mut(|trace| trace.take().unwrap().statements);
    (result, statements)
}

fn station_by_id<'a>(view: &'a Value, id: &Value) -> &'a Value {
    view["coordinates"].as_array().expect("coordinates array")
        .iter().find(|row| &row["coord_id"] == id)
        .unwrap_or_else(|| panic!("station {id} is missing"))
}

#[test]
fn p0_01_heavy_coalescing_never_serves_pre_commit_tree_or_sky() {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    for (url, pause_at, revision) in [
        ("/api/tree?id=bk", "SELECT DISTINCT p.card_id FROM coordinates", "tree_rev"),
        ("/api/sky", "SELECT c.row_id, COALESCE(c.location, c.citation_key), c.card_title", "content_revision"),
    ] {
        let temp = small_archive();
        let server = Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let mut app = app_at(temp.path());
        app.port = port;
        let (writes, _pending) = mpsc::channel();
        let (sender, queued) = mpsc::sync_channel(HEAVY_QUEUE);
        let heavy = HeavyReads { sender, followers: Arc::default() };
        let stopping = AtomicBool::new(false);
        let dispatch = || {
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            write!(client, "GET {url} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-ZT-Token: {}\r\nConnection: close\r\n\r\n", app.token).unwrap();
            let request = server.recv_timeout(Duration::from_secs(5)).unwrap().expect("HTTP read");
            let previous = HEAVY_READS.with(|lane| lane.replace(Some(heavy.clone())));
            app.handle(request, &writes);
            HEAVY_READS.with(|lane| lane.replace(previous));
            client
        };
        let response = |mut client: TcpStream| -> Value {
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 200"), "{url}: {response}");
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
        };

        let first = dispatch();
        let HeavyJob::Request(leader) = queued.try_recv().expect("the first read was queued") else {
            panic!("expected a Heavy HTTP request");
        };
        let (_, (follower, newer, job)) = read_with_concurrent_write(
            pause_at,
            || app.answer_read(leader, &heavy.followers, &stopping),
            || {
                let follower = dispatch();
                assert!(matches!(queued.try_recv(), Err(mpsc::TryRecvError::Empty)),
                    "{url} should coalesce before the commit");
                edit_elsewhere(temp.path(), "Title committed during Heavy read");
                let newer = dispatch();
                (follower, newer, queued.try_recv())
            },
        );
        let HeavyJob::Request(job) = job.expect("the post-commit read must have its own Heavy job") else {
            panic!("expected a post-commit Heavy HTTP request");
        };
        app.answer_read(job, &heavy.followers, &stopping);
        let before = response(first);
        assert_eq!(response(follower), before, "{url}");
        let after = response(newer);
        assert!(after[revision].as_u64().unwrap() > before[revision].as_u64().unwrap(), "{url}");
        assert!(!before.to_string().contains("Title committed during Heavy read"), "{url}");
        assert!(after.to_string().contains("Title committed during Heavy read"), "{url}");
        assert!(heavy.followers.lock().unwrap().is_empty());
    }
}

fn audit_connection(app: &App, tool: &str, args: Value) -> Value {
    post(app, "/api/connection", &json!({ "tool": tool, "args": args }))
}

fn audit_connection_tree_four(app: &App) -> Value {
    let mut tree = Value::Null;
    for number in 1..=4 {
        tree = audit_connection(app, "create_connection_tree", json!({
            "workspace": "human", "title": format!("Connection tree {number}"),
        }));
        assert_eq!(tree["tree"], format!("~{number}"));
    }
    tree
}

fn audit_mount(app: &App, parent: &Value, target: &str) -> Value {
    let mounted = audit_connection(app, "add_coordinate", json!({
        "tree": "~4", "parent_coord_id": parent, "edge": "direct", "target_at": target,
    }));
    assert_eq!(mounted["applied"], true, "{mounted}");
    mounted
}

fn assert_audit_tree_invalidated(before: &Value, after: &Value) {
    assert_eq!(after["reset_gen"], before["reset_gen"], "the write should stay scoped");
    assert!(after["tree_rev"].as_u64().unwrap() > before["tree_rev"].as_u64().unwrap());
}

#[test]
fn p0_02_portal_count_invalidates_on_home_create_delete() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nTopic prose.\n").unwrap();
    assert_eq!(topic, "0/0");
    let tree = audit_connection_tree_four(&app);
    let portal = audit_mount(&app, &tree["root_coord_id"], "0/0");
    let stations = || get(&app, "/api/tree", &[("id", "~4"), ("view", "stations")]);
    let before = stations();
    let hits = app.tree_cache_hits();
    assert_eq!(stations(), before);
    assert_eq!(app.tree_cache_hits(), hits + 1);
    assert_eq!(station_by_id(&before, &portal["coord_id"])["portal"]["cards"], 1);

    let child = post(&app, "/api/create", &json!({
        "kind": "direct", "at": "0/0", "text": "# Ordinary successor\n\nNo secondary coordinates.\n",
    }));
    assert_eq!(child["address"], "0/1");
    let created = stations();
    assert_audit_tree_invalidated(&before, &created);
    assert_eq!(station_by_id(&created, &portal["coord_id"])["portal"]["cards"], 2);

    let plan = post(&app, "/api/delete", &json!({ "at": child["address"] }));
    let deleted = post(&app, "/api/delete", &json!({
        "at": child["address"], "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
    }));
    assert_eq!(deleted["deleted"], 1, "{deleted}");
    let after = stations();
    assert_audit_tree_invalidated(&created, &after);
    assert_eq!(station_by_id(&after, &portal["coord_id"])["portal"]["cards"], 1);
}

#[test]
fn p0_03_crossing_exit_invalidates_on_outside_child_change() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nTopic prose.\n").unwrap();
    assert_eq!(topic, "0/0");
    let a = post(&app, "/api/create", &json!({
        "kind": "direct", "at": "0/0", "text": "# Card A\n\nA Topic Card.\n",
    }));
    assert_eq!(a["address"], "0/1");
    let tree = audit_connection_tree_four(&app);
    let mounted_a = audit_mount(&app, &tree["root_coord_id"], "0/1");
    let a_id = mounted_a["coord_id"].as_str().unwrap();
    let topic = || get(&app, "/api/tree", &[("id", "0")]);
    let before = topic();
    let hits = app.tree_cache_hits();
    assert_eq!(topic(), before);
    assert_eq!(app.tree_cache_hits(), hits + 1);
    assert_eq!(before["crossings"]["~4"]["exits_by_coord"][a_id], 0);

    let mounted_b = audit_mount(&app, &mounted_a["coord_id"], "bk/2");
    let added = topic();
    assert_audit_tree_invalidated(&before, &added);
    assert_eq!(added["crossings"]["~4"]["exits_by_coord"][a_id], 1);

    let plan = audit_connection(&app, "detach_coordinate", json!({ "coord_id": mounted_b["coord_id"] }));
    let detached = audit_connection(&app, "detach_coordinate", json!({
        "coord_id": mounted_b["coord_id"], "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
        "expected_revision": plan["expected_revision"],
    }));
    assert_eq!(detached["applied"], true, "{detached}");
    let after = topic();
    assert_audit_tree_invalidated(&added, &after);
    assert_eq!(after["crossings"]["~4"]["exits_by_coord"][a_id], 0);
}

#[test]
fn p0_04_connection_root_rename_invalidates_foreign_crossings() {
    let temp = small_archive();
    let app = app_at(temp.path());
    let tree = audit_connection_tree_four(&app);
    let first = audit_mount(&app, &tree["root_coord_id"], "bk/1");
    audit_mount(&app, &first["coord_id"], "bk/2");
    let book = || get(&app, "/api/tree", &[("id", "bk")]);
    let before = book();
    let hits = app.tree_cache_hits();
    assert_eq!(book(), before);
    assert_eq!(app.tree_cache_hits(), hits + 1);
    assert_eq!(before["crossings"]["~4"]["stations"].as_array().unwrap().len(), 2);
    assert_eq!(before["crossings"]["~4"]["title"], "Connection tree 4");

    ops::edit(temp.path(), ACCESS, "~4", Some("# Renamed crossing host\n\nConnection tree prose.\n"),
        TypeChange::default(), None).unwrap();
    let after = book();
    assert_audit_tree_invalidated(&before, &after);
    assert_eq!(after["crossings"]["~4"]["title"], "Renamed crossing host");
}

#[test]
fn station_view_projects_all_card_states_without_reparsing_or_card_text_sql() {
    let temp = small_archive();
    {
        let conn = crate::open_db(temp.path()).unwrap();
        crate::regenerate_reverse_links_tx(&conn).unwrap();
        crate::link_index::rebuild(&conn).unwrap();
    }
    let app = Arc::new(app_at(temp.path()));
    let connection = |tool: &str, args| post(&app, "/api/connection", &json!({"tool": tool, "args": args}));
    let tree = connection("create_connection_tree", json!({"attached_to": "bk", "workspace": "human"}));
    assert_eq!(tree["tree"], "bk~1");
    let mount = |parent: &Value, at: &str, edge: &str| connection("add_coordinate", json!({
        "tree": "bk~1", "parent_coord_id": parent, "target_at": at, "edge": edge,
    }));
    let first = mount(&tree["root_coord_id"], "bk/2", "direct");
    let repeated = mount(&first["coord_id"], "bk/2", "side");
    let native = |parent: &Value, title: &str, body: &str| connection("create_connection_card", json!({
        "tree": "bk~1", "parent_coord_id": parent, "title": title, "body": body,
    }));
    let kept = native(&first["coord_id"], "Native note", "Notes kept in the map.");
    let promoted = native(&kept["coord_id"], "Promoted note", "Notes filed in the Topic.");
    assert_eq!(kept["handle"], "bk~1#1");
    assert_eq!(promoted["handle"], "bk~1#2");

    let (topic, _) = ops::create_topic(temp.path(), ACCESS, Workspace::Human, "# Topic\n\nOriginal body.\n").unwrap();
    assert_eq!(topic, "0/0");
    let plan = connection("promote_card", json!({"at": "bk~1#2", "to": "0/1"}));
    let applied = connection("promote_card", json!({
        "at": "bk~1#2", "to": "0/1", "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
        "expected_revision": plan["expected_revision"],
    }));
    assert_eq!(applied["applied"], true, "{applied}");
    let child = post(&app, "/api/create", &json!({
        "kind": "direct", "at": "0/1", "text": "# Topic child\n\nThird filing member.\n",
    }));
    assert_eq!(child["address"], "0/2");
    let portal = mount(&promoted["coord_id"], "0/0", "direct");

    let disposable = post(&app, "/api/create", &json!({
        "kind": "direct", "at": "bk/2", "text": "# Deleted note\n\nThis note will be removed.\n",
    }));
    let missing = mount(&portal["coord_id"], disposable["address"].as_str().unwrap(), "direct");
    let plan = post(&app, "/api/delete", &json!({"at": disposable["address"]}));
    let deleted = post(&app, "/api/delete", &json!({
        "at": disposable["address"], "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
    }));
    assert_eq!(deleted["deleted"], 1, "{deleted}");

    let directed = connection("connect_placements", json!({
        "tree": "bk~1", "from_coord_id": kept["coord_id"], "to_coord_id": first["coord_id"],
        "direction": "directed", "relation_label": "draws on", "relation_kind": "rests-on",
        "note": "The note uses the book passage.",
    }));
    let neutral = connection("connect_placements", json!({
        "tree": "bk~1", "from_coord_id": kept["coord_id"], "to_coord_id": first["coord_id"],
        "direction": "neutral",
    }));
    let lock = |root: &str| {
        let plan = post(&app, "/api/lock", &json!({"root": root}));
        let applied = post(&app, "/api/lock", &json!({
            "root": root, "confirm": plan["confirm"], "plan_hash": plan["plan"]["plan_hash"],
        }));
        assert_eq!(applied["applied"], true, "{applied}");
        applied["lock"]["lock_id"].clone()
    };
    let book_lock = lock("bk");

    let read_stations = || {
        let snapshot = app.snapshot().unwrap();
        assert!(!snapshot.summaries_initialized());
        let before = crate::card::parse_card_text_calls();
        let (view, statements) = with_request_sql_trace(|| {
            get(&app, "/api/tree", &[("id", "bk~1"), ("view", "stations")])
        });
        assert_eq!(crate::card::parse_card_text_calls(), before, "warm station read reparsed Card text");
        assert!(Arc::ptr_eq(&snapshot, &app.snapshot().unwrap()));
        assert!(!snapshot.summaries_initialized());
        let sql: Vec<_> = statements.iter().map(|sql| {
            sql.split_ascii_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
        }).collect();
        let tree_id = tree["tree_id"].as_str().unwrap();
        let shape_query = format!("from coordinates where tree_id = '{tree_id}' order by coord_id");
        assert_eq!(sql.iter().filter(|sql| sql.contains(&shape_query)).count(), 1, "TreeShape reads: {sql:?}");
        let card_reads: Vec<_> = sql.iter().filter(|sql| sql.contains("from cards")).collect();
        assert!(card_reads.is_empty(), "warm station read queried cards: {card_reads:?}");
        view
    };

    let untitled = read_stations();
    assert_eq!(untitled["untitled"], true);
    assert_eq!(untitled["title"], "");
    assert_eq!(untitled["locked"], false);
    assert_eq!(untitled["can_edit_coordinate"], true);
    assert_eq!(station_by_id(&untitled, &tree["root_coord_id"])["title"], "bk~1");

    let kept_row = station_by_id(&untitled, &kept["coord_id"]);
    assert_eq!(kept_row["status"], "live");
    assert_eq!(kept_row["home_address"], "bk~1#1");
    assert_eq!(kept_row["title"], "Native note");
    assert_eq!(kept_row["excerpt"], "Notes kept in the map.");
    assert_eq!(kept_row["type"], "idea");
    assert!(kept_row.get("handle").is_none());
    let promoted_row = station_by_id(&untitled, &promoted["coord_id"]);
    assert_eq!(promoted_row["home_address"], "0/1");
    assert_eq!(promoted_row["handle"], "bk~1#2");
    assert_eq!(promoted_row["is_filing"], false);
    for id in [&first["coord_id"], &repeated["coord_id"]] {
        let row = station_by_id(&untitled, id);
        assert_eq!(row["status"], "live");
        assert_eq!(row["home_address"], "bk/2");
        assert_eq!(row["places"], 3);
        assert!(row.get("repeat_count").is_none());
        assert_eq!(row["can_edit_card"], false);
        assert!(row.get("can_edit_coordinate").is_none());
    }
    assert_eq!(station_by_id(&untitled, &portal["coord_id"])["portal"], json!({
        "tree": "0", "role": "topic", "cards": 3,
    }));
    let missing_row = station_by_id(&untitled, &missing["coord_id"]);
    assert_eq!(missing_row["status"], "missing");
    assert_eq!(missing_row["home_address"], disposable["address"]);
    assert_eq!(missing_row["title"], "Deleted note");
    assert_eq!(missing_row["excerpt"], "");
    assert_eq!(missing_row.get("type"), Some(&Value::Null));
    assert!(missing_row.get("style_ids").is_none());
    assert_eq!(missing_row["home_role"], "literature");
    assert_eq!(missing_row["can_edit_card"], false);
    assert!(missing_row.get("can_edit_coordinate").is_none());

    let connections = untitled["connections"].as_array().unwrap();
    assert_eq!(connections.len(), 2);
    for edge in [directed, neutral] {
        let actual = connections.iter().find(|row| row["connection_id"] == edge["connection_id"])
            .expect("parallel Connection edge");
        assert_eq!(actual, &json!({
            "connection_id": edge["connection_id"], "from_coord_id": edge["from_coord_id"],
            "to_coord_id": edge["to_coord_id"], "direction": edge["direction"],
            "relation_label": edge["relation_label"], "relation_kind": edge["relation_kind"], "note": edge["note"],
        }));
    }

    ops::edit(temp.path(), ACCESS, "bk~1", Some("# Book map\n\nCollected notes.\n"), TypeChange::default(), None).unwrap();
    let portal_fingerprint = || {
        let conn = crate::open_existing_db(temp.path()).unwrap();
        crate::card::authored_fingerprint(&crate::load_card(&conn, "0/0").unwrap()).unwrap()
    };
    let observed = portal_fingerprint();
    let host_lock = lock("bk~1");
    ops::edit(temp.path(), ACCESS, "0/0", Some("# Topic\n\nRevised body.\n"), TypeChange::default(), None).unwrap();
    let current = portal_fingerprint();
    assert_ne!(observed, current);
    let titled = read_stations();
    assert_eq!(titled["untitled"], false);
    assert_eq!(titled["title"], "Book map");
    assert_eq!(titled["locked"], true);
    assert_eq!(titled["can_edit_tree"], false);
    assert_eq!(station_by_id(&titled, &tree["root_coord_id"])["title"], "Book map");
    let pinned = station_by_id(&titled, &portal["coord_id"]);
    assert_eq!(pinned["can_edit_card"], true);
    assert_eq!(titled["can_edit_coordinate"], false);
    assert!(pinned.get("can_edit_coordinate").is_none());
    let drift = &pinned["drift"];
    assert_eq!(drift["lock_id"], host_lock);
    assert_eq!(drift["observed_fp"], observed);
    assert_eq!(drift["current_fp"], current);
    assert_eq!(drift["differs"], true);
    assert_eq!(drift["reviewed"], false);

    let plan = post(&app, "/api/unlock", &json!({"lock_id": book_lock}));
    let unlocked = post(&app, "/api/unlock", &json!({
        "lock_id": book_lock, "confirm": plan["confirm"], "plan_hash": plan["plan"]["plan_hash"],
    }));
    assert_eq!(unlocked["applied"], true, "{unlocked}");
    let old_snapshot = app.snapshot().unwrap();
    let title = "Revised book note";
    let excerpt = "The mounted note has a new body.";
    ops::edit(
        temp.path(), ACCESS, "bk/2", Some(&format!("# {title}\n\n{excerpt}\n")),
        TypeChange::default(), None,
    ).unwrap();
    let db = crate::open_existing_db(temp.path()).unwrap();
    let current_db_revision = crate::link_index::revision(&db).unwrap();
    assert!(old_snapshot.revision() < current_db_revision);

    // Keep the previous Snapshot available while the station read sees the new SQLite revision.
    let gate = app.snapshots.build_gate.lock().unwrap();
    let builder = {
        let app = Arc::clone(&app);
        thread::spawn(move || app.snapshot().unwrap())
    };
    let start = Instant::now();
    while !app.snapshots.building() {
        assert!(start.elapsed() < Duration::from_secs(5), "the builder never started");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(Arc::ptr_eq(&old_snapshot, &app.snapshot().unwrap()));
    let (early, reader, _) = within(Duration::from_millis(300), {
        let app = Arc::clone(&app);
        move || get(&app, "/api/tree", &[("id", "bk~1"), ("view", "stations")])
    });
    drop(gate);
    builder.join().unwrap();
    reader.join().unwrap();
    let updated = early.expect("stations read the new SQLite revision while the Snapshot builder was held");
    assert_eq!(updated["archive_revision"], current_db_revision);
    for id in [&first["coord_id"], &repeated["coord_id"]] {
        let row = station_by_id(&updated, id);
        assert_eq!(row["home_address"], "bk/2");
        assert_eq!(row["title"], title);
        assert_eq!(row["excerpt"], excerpt);
    }
    assert_eq!(app.snapshot().unwrap().revision(), current_db_revision);
}

#[test]
fn station_view_5001_coordinates_is_complete_unpaged_and_smaller_than_mcp() {
    let (temp, tree, mount) = archive_with_book_subtree_mount();
    let mut conn = crate::open_db(temp.path()).unwrap();
    let tx = conn.transaction().unwrap();
    // The root and its Direct mount already exist. Add a wide Side list in one write.
    let inserted = tx.execute(
        "WITH RECURSIVE slots(slot) AS (
             SELECT 1 UNION ALL SELECT slot + 1 FROM slots WHERE slot < 4999
         )
         INSERT INTO coordinates(coord_id, tree_id, host_workspace, card_id, parent_coord_id, edge, slot)
         SELECT zt_uuid_v4(), ?1, 'human', ?2, ?3, 'side', slot FROM slots",
        rusqlite::params![
            tree["tree_id"].as_str().unwrap(), mount["card_id"].as_str().unwrap(), mount["coord_id"].as_str().unwrap(),
        ],
    ).unwrap();
    assert_eq!(inserted, 4999);
    crate::link_index::bump_revision(&tx).unwrap();
    tx.commit().unwrap();

    let app = app_at(temp.path());
    let raw = raw_tree_json(&app, &station_view_query("bk~1"));
    let view: Value = serde_json::from_str(&raw).unwrap();
    let rows = view["coordinates"].as_array().unwrap();
    assert_eq!(rows.len(), 5001);
    assert_eq!(view["total_coordinates"], 5001);
    assert!(view.get("next_cursor").is_none());

    let page = |args| post(&app, "/api/connection", &json!({"tool": "get_connection_tree", "args": args}));
    let first = page(json!({"tree": "bk~1", "limit": 5000}));
    let cursor = first["next_cursor"].as_str().expect("second MCP page cursor");
    let second = page(json!({"tree": "bk~1", "limit": 5000, "cursor": cursor}));
    let first_rows = first["coordinates"].as_array().unwrap();
    let second_rows = second["coordinates"].as_array().unwrap();
    assert_eq!(first_rows.len(), 5000);
    assert_eq!(second_rows.len(), 1);
    assert_eq!(second.get("next_cursor"), Some(&Value::Null));
    assert!(rows.iter().map(|row| &row["coord_id"])
        .eq(first_rows.iter().chain(second_rows).map(|row| &row["coord_id"])));
    let mcp_bytes = serde_json::to_vec(&first).unwrap().len() + serde_json::to_vec(&second).unwrap().len();
    assert!(raw.len() < mcp_bytes, "station view: {} bytes, MCP pages: {mcp_bytes} bytes", raw.len());
}
