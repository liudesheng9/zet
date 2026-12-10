//! End-to-end TDD tests for Free Card Styles (docs/card-styles-proposal.md).

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use gui_client::Gui;
use mcp_client::ScratchBox;
use serde_json::{Value, json};
use std::fs;

#[test]
fn tracer_bullet_create_assign_read_and_clear_card_style_via_gui_api() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));

    let gui = Gui::connect(scratch.cmd());
    let created = gui.post(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "Revisit",
            "fill": "#F7D6DC",
            "edge": "#8B1E2F",
            "svg": "<svg viewBox=\"0 0 24 24\"><path d=\"M12 2L22 12L12 22L2 12Z\" fill=\"currentColor\"/></svg>"
        }),
    );
    let style_id = created["style"]["style_id"]
        .as_str()
        .expect("style_id")
        .to_string();
    assert_eq!(created["style"]["name"], "Revisit");
    assert_eq!(created["style"]["fill"], "#f7d6dc");
    assert_eq!(created["style"]["edge"], "#8b1e2f");

    let assigned = gui.post(
        "/api/card/style",
        &json!({ "at": "0/1", "style_id": style_id }),
    );
    assert_eq!(assigned["changed"], true);

    let card = gui.get("/api/card?at=0/1");
    assert_eq!(card["style"]["style_id"], style_id);
    assert_eq!(card["style"]["name"], "Revisit");
    assert_eq!(card["can_style_card"], true);

    let list = gui.get("/api/styles?workspace=agent");
    let styles = list["styles"].as_array().expect("styles array");
    assert_eq!(styles.len(), 1);
    assert_eq!(styles[0]["card_count"], 1);

    let cleared = gui.post(
        "/api/card/style",
        &json!({ "at": "0/1", "style_id": serde_json::Value::Null }),
    );
    assert_eq!(cleared["changed"], true);

    let card_after = gui.get("/api/card?at=0/1");
    assert!(card_after["style"].is_null());
}

#[test]
fn card_style_survives_moves_refiles_renames_and_cleans_up_on_retirement_without_resurrection() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Smith2024, title={Smith}, author={S}, year={2024}}"}));
    mcp.ok("create_successor", json!({"at": "Smith2024", "title": "First", "body": "One."}));
    mcp.ok("create_successor", json!({"at": "Smith2024/1", "title": "Second", "body": "Two."}));

    // Connection tree ~1 with native card ~1#1 and two mounts of Smith2024/2.
    let c1 = mcp.ok("create_connection_tree", json!({"title": "Line 1"}));
    let t1 = c1["tree"].as_str().unwrap().to_string();
    let r1 = c1["root_placement_id"].as_str().unwrap().to_string();
    let m1 = mcp.ok("add_coordinate", json!({"tree": t1, "parent_coord_id": r1, "edge": "direct", "target_at": "Smith2024/2"}));
    let m1_id = m1["coord_id"].as_str().unwrap().to_string();
    let native = mcp.ok("create_connection_card", json!({"tree": t1, "parent_placement_id": m1_id, "edge": "direct", "title": "NativeCard", "body": "N."}));
    let native_handle = native["handle"].as_str().unwrap().to_string();
    let native_id = native["coord_id"].as_str().unwrap().to_string();
    mcp.ok("add_coordinate", json!({"tree": t1, "parent_coord_id": native_id, "edge": "side", "target_at": "Smith2024/2"}));

    // Connection tree ~2 to refile ~1#1 into ~2.
    let c2 = mcp.ok("create_connection_tree", json!({"title": "Line 2"}));
    let t2 = c2["tree"].as_str().unwrap().to_string();
    let r2 = c2["root_placement_id"].as_str().unwrap().to_string();
    let m2 = mcp.ok("add_coordinate", json!({"tree": t2, "parent_coord_id": r2, "edge": "direct", "target_at": native_handle}));
    let m2_id = m2["coord_id"].as_str().unwrap().to_string();

    let gui = Gui::connect(scratch.cmd());
    let s1 = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Amber", "fill": "#fde68a", "edge": "#92400e"}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();
    let s_tree = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "TealTree", "fill": "#99f6e4", "edge": "#0f766e", "svg": "<svg viewBox=\"0 0 24 24\"><rect x=\"4\" y=\"4\" width=\"16\" height=\"16\" rx=\"2\"/></svg>"}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();

    gui.post("/api/tree/style", &json!({"tree": "Smith2024", "style_id": s_tree}));
    gui.post("/api/card/style", &json!({"at": "Smith2024/2", "style_id": s1}));
    gui.post("/api/card/style", &json!({"at": native_handle, "style_id": s1}));

    // Refile ~1#1 into ~2, move Smith2024/2, and rename Smith2024 -> Smith2025.
    let rf = mcp.ok("refile_card", json!({"at": native_handle, "to_coord_id": m2_id}));
    mcp.ok("refile_card", json!({"at": native_handle, "to_coord_id": m2_id, "confirm": rf["confirm"], "plan_hash": rf["plan_hash"], "expected_revision": rf["expected_revision"]}));
    let mv = mcp.ok("move_card", json!({"at": "Smith2024/2", "to": "Smith2024/1|a"}));
    mcp.ok("move_card", json!({"at": "Smith2024/2", "to": "Smith2024/1|a", "confirm": mv["confirm"], "plan_hash": mv["plan_hash"]}));
    let ren = mcp.ok("edit_literature_metadata", json!({"at": "Smith2024", "bibtex": "@book{Smith2025, title={Smith}, author={S}, year={2025}}"}));
    mcp.ok("edit_literature_metadata", json!({"at": "Smith2024", "bibtex": "@book{Smith2025, title={Smith}, author={S}, year={2025}}", "confirm": ren["confirm"]}));

    let moved_card = gui.get("/api/card?at=Smith2025/1|a");
    assert_eq!(moved_card["style"]["style_id"], s1);
    assert_eq!(moved_card["tree_style"]["style_id"], s_tree);
    let refiled_card = gui.get(&format!("/api/card?at={native_handle}"));
    assert_eq!(refiled_card["style"]["style_id"], s1);

    // Check Connection tree ~1 mounts resolve authoritative home Smith2025 and ~2 after refile.
    let conn1 = gui.post("/api/connection", &json!({"tool": "get_connection_tree", "args": {"tree": t1}}));
    let stations = conn1["coordinates"].as_array().unwrap();
    let smith_mounts: Vec<&serde_json::Value> = stations.iter().filter(|s| s["home_address"] == "Smith2025/1|a").collect();
    assert_eq!(smith_mounts.len(), 2);
    for st in &smith_mounts {
        assert_eq!(st["home_tree_key"], "Smith2025");
        assert_eq!(st["home_role"], "literature");
        assert_eq!(st["style_id"], s1);
        assert_eq!(st["tree_style_id"], s_tree);
        assert!(st.get("style").is_none());
        assert!(st.get("tree_style").is_none());
    }
    assert_eq!(conn1["styles"][&s1]["style_id"], s1);
    assert_eq!(conn1["styles"][&s_tree]["style_id"], s_tree);
    let refiled_in_1 = stations.iter().find(|s| s["home_address"] == native_handle).unwrap();
    assert_eq!(refiled_in_1["home_tree_key"], t2, "refiled ~1#1 must report ~2 as its live Home");

    // Delete Smith2025/1|a -> retirement cleans its assignment; reusing the address must not resurrect s1.
    let del = mcp.ok("delete_card", json!({"at": "Smith2025/1|a"}));
    mcp.ok("delete_card", json!({"at": "Smith2025/1|a", "confirm": del["confirm"], "plan_hash": del["plan_hash"]}));
    let conn1_after = gui.post("/api/connection", &json!({"tool": "get_connection_tree", "args": {"tree": t1}}));
    for st in conn1_after["coordinates"].as_array().unwrap().iter().filter(|s| s["status"] == "missing") {
        assert_eq!(st.get("style_id"), Some(&Value::Null));
        assert_eq!(st.get("tree_style_id"), Some(&Value::Null));
    }
    mcp.ok("create_successor", json!({"at": "Smith2025/1", "kind": "side", "title": "Replacement", "body": "New."}));
    let repl = gui.get("/api/card?at=Smith2025/1|a");
    assert!(repl["style"].is_null(), "address reuse must not resurrect old style");
}

#[test]
fn locked_trees_allow_styling_without_changing_lock_seals_and_del_all_keeps_style_library() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "LockedTopic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "Child", "body": "Body."}));

    let gui = Gui::connect(scratch.cmd());
    let lock = gui.lock("0/0");
    let lock_id = lock["lock_id"].as_i64().unwrap();

    let s1 = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "LockedNote", "fill": "#dbeafe"}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();
    // Styling on a Locked tree succeeds and leaves lock integrity intact.
    gui.post("/api/card/style", &json!({"at": "0/1", "style_id": s1}));
    gui.post("/api/tree/style", &json!({"tree": "0", "style_id": s1}));
    let locks = gui.get("/api/locks");
    assert_eq!(locks["locks"][0]["tree"], "0");
    assert_eq!(locks["integrity"]["ok"], true);

    // Unlock, then zt del --all clears bindings while keeping the style definition.
    gui.unlock(lock_id);
    drop(gui);
    drop(mcp);
    scratch.cmd().args(["del", "--all"]).write_stdin("delete all\n").assert().success();

    let gui2 = Gui::connect(scratch.cmd());
    let styles = gui2.get("/api/styles?workspace=agent")["styles"].as_array().unwrap().clone();
    assert_eq!(styles.len(), 1);
    assert_eq!(styles[0]["style_id"], s1);
    assert_eq!(styles[0]["card_count"], 0);
    assert_eq!(styles[0]["tree_count"], 0);
}

#[test]
fn svg_sanitizer_accepts_geometric_icons_and_rejects_unsafe_markup() {
    let scratch = ScratchBox::up();
    let gui = Gui::connect(scratch.cmd());

    // Valid Lucide-like stroke icon with root fill="none" stroke="currentColor" stroke-width="2"
    let ok_svg = gui.post_with(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "ValidCircle",
            "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-2 -2 28 28\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\"><circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M8 12 A 4 4 0 0 1 16 12\"/></svg>"
        }),
    );
    assert_eq!(ok_svg.0, 200, "valid SVG must succeed: {}", ok_svg.1);

    for bad in [
        "<svg viewBox=\"0 0 24 24\"><script>alert(1)</script><circle cx=\"12\" cy=\"12\" r=\"5\"/></svg>",
        "<svg viewBox=\"0 0 24 24\"><path d=\"M0 0 L10 10\" onclick=\"alert(1)\"/></svg>",
        "<svg viewBox=\"0 0 24 24\"><use href=\"#x\"/></svg>",
        "<svg viewBox=\"0 0 24 24\"><foreignObject width=\"10\" height=\"10\"/></svg>",
        "<!DOCTYPE svg><svg viewBox=\"0 0 24 24\"><circle cx=\"1\" cy=\"1\" r=\"1\"/></svg>",
        "<svg viewBox=\"0 0 24 24\"><path d=\"M0 0\" fill=\"url(#grad)\"/></svg>",
        "<svg viewBox=\"0 0 0 24\"><circle cx=\"1\" cy=\"1\" r=\"1\"/></svg>",
        "<svg><circle cx=\"1\" cy=\"1\" r=\"1\"/></svg>",
    ] {
        let resp = gui.post_with(
            "/api/styles/create",
            &json!({"workspace": "agent", "name": "BadSvg", "svg": bad}),
        );
        assert_ne!(resp.0, 200, "unsafe SVG must be rejected: {bad}");
    }
}

fn coordinates_dump(scratch: &ScratchBox) -> Value {
    scratch.cmd().arg("dp").write_stdin("1\n").assert().success();
    let path = fs::read_dir(scratch.archive_root.join("dump"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "zip"))
        .expect("ZIP dump");
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let name = archive.file_names()
        .find(|name| name.ends_with("/coordinates.json"))
        .expect("coordinates.json in dump")
        .to_string();
    serde_json::from_reader(archive.by_name(&name).unwrap()).expect("coordinate dump JSON")
}

#[test]
fn dump_v3_includes_unused_styles_and_a_v2_archive_acquires_an_empty_library() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));
    let gui = Gui::connect(scratch.cmd());
    let used = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Used", "fill": "#f7d6dc"}));
    let unused = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Unused", "edge": "#1e40af"}));
    let used_id = &used["style"]["style_id"];
    let unused_id = &unused["style"]["style_id"];
    gui.post("/api/card/style", &json!({"at": "0/1", "style_id": used_id}));
    gui.post("/api/tree/style", &json!({"tree": "0", "style_id": used_id}));
    let card = gui.get("/api/card?at=0/1");
    let coordinates = coordinates_dump(&scratch);
    assert_eq!(coordinates["version"], 3);
    let appearance = &coordinates["appearance"];
    let mut ids = [used_id.as_str().unwrap(), unused_id.as_str().unwrap()];
    ids.sort_unstable();
    let styles = appearance["styles"].as_array().unwrap();
    assert_eq!(styles.iter().map(|style| style["style_id"].as_str().unwrap()).collect::<Vec<_>>(), ids.to_vec());
    assert_eq!(appearance["card_styles"], json!([{
        "card_id": card["card_id"], "workspace": "agent", "style_id": used_id,
    }]));
    assert_eq!(appearance["tree_styles"], json!([{
        "tree_id": card["home_tree_id"], "workspace": "agent", "style_id": used_id,
    }]));

    // The dump has no CLI restore command. With the same coordinate rows, construct the
    // pre-appearance storage layout a version-2 dump can describe and open it with the service.
    drop(gui);
    drop(mcp);
    scratch.cmd().arg("down").assert().success();
    {
        let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        tx.execute_batch(
            "DROP TRIGGER card_style_retire_cleanup;
             DROP TABLE card_style_assignments;
             DROP TABLE tree_style_assignments;
             DROP TABLE card_styles;
             DROP INDEX card_identity_style_owner;
             UPDATE metadata SET value = '2' WHERE key = 'coordinates_schema_version';",
        ).unwrap();
        let fences = {
            let mut statement = tx.prepare(
                "SELECT name, sql FROM sqlite_master
                 WHERE type = 'trigger' AND name GLOB 'writer_epoch_*'",
            ).unwrap();
            let rows = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))).unwrap();
            rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
        };
        for (name, sql) in fences {
            let name = name.replace('"', "\"\"");
            let legacy_sql = sql.replace("zt_writer_epoch() IS NOT 3", "zt_writer_epoch() IS NOT 2");
            tx.execute_batch(&format!("DROP TRIGGER \"{name}\"; {legacy_sql};")).unwrap();
        }
        tx.commit().unwrap();
    }
    scratch.cmd().arg("up").assert().success();
    let gui = Gui::connect(scratch.cmd());
    let restored = gui.get("/api/card?at=0/1");
    assert_eq!(restored["card_id"], card["card_id"]);
    assert_eq!(restored["home_tree_id"], card["home_tree_id"]);
    assert_eq!(restored["title"], "First");
    assert!(restored["style"].is_null());
    assert!(restored["tree_style"].is_null());
    assert_eq!(gui.get("/api/styles?workspace=all")["styles"], json!([]));
}

#[test]
fn exporting_a_connection_tree_carries_only_its_referenced_card_and_home_styles() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Smith2024, title={Smith}, author={S}, year={2024}}"}));
    mcp.ok("create_successor", json!({"at": "Smith2024", "title": "First", "body": "One."}));
    mcp.ok("create_successor", json!({"at": "Smith2024/1", "title": "Second", "body": "Two."}));
    let conn = mcp.ok("create_connection_tree", json!({"title": "Smith connections"}));
    let root_id = conn["root_placement_id"].as_str().unwrap().to_string();
    let first = mcp.ok("add_coordinate", json!({"tree": "~1", "parent_coord_id": root_id, "edge": "direct", "target_at": "Smith2024/2"}));
    let first_id = first["coord_id"].as_str().unwrap().to_string();
    mcp.ok("add_coordinate", json!({"tree": "~1", "parent_coord_id": first_id, "edge": "side", "target_at": "Smith2024/2"}));

    let gui = Gui::connect(scratch.cmd());
    let rose = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Revisit", "fill": "#f7d6dc", "edge": "#8b1e2f"}));
    let teal = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Smith", "fill": "#99f6e4", "edge": "#0f766e"}));
    let off_tree = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Only on /1", "edge": "#1e40af"}));
    let unused = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Unused", "edge": "#166534"}));
    let id = |style: &Value| style["style"]["style_id"].as_str().unwrap().to_string();
    let rose_id = id(&rose);
    let teal_id = id(&teal);
    gui.post("/api/card/style", &json!({"at": "Smith2024/2", "style_id": rose_id}));
    gui.post("/api/tree/style", &json!({"tree": "Smith2024", "style_id": teal_id}));
    gui.post("/api/card/style", &json!({"at": "Smith2024/1", "style_id": id(&off_tree)}));

    let out = scratch.archive_root.join("styled-export");
    scratch.cmd().args(["export", "~1", "--out"]).arg(&out).assert().success();
    assert!(out.join("index.html").is_file());
    let data: Value = serde_json::from_reader(fs::File::open(out.join("cards.json")).unwrap()).unwrap();
    assert_eq!(data["version"], 4);
    let mounted = data["cards"].as_array().unwrap().iter()
        .find(|card| card["address"] == "Smith2024/2").expect("mounted Card");
    assert_eq!(mounted["home_tree_key"], "Smith2024");
    assert_eq!(mounted["home_role"], "literature");
    assert_eq!(mounted["style_id"], rose_id);
    let mounts = data["coordinates"].as_array().unwrap().iter()
        .filter(|row| row["address"] == "Smith2024/2").collect::<Vec<_>>();
    assert_eq!(mounts.len(), 2);
    assert_eq!(mounts[0]["edge"], "direct");
    assert_eq!(mounts[1]["edge"], "side");
    for mount in mounts {
        assert_eq!(mount["home_tree_key"], "Smith2024");
        assert_eq!(mount["home_role"], "literature");
        assert_eq!(mount["style_id"], rose_id);
    }
    let appearance = &data["appearance"];
    assert_eq!(appearance["version"], 1);
    assert_eq!(appearance["card_styles"], json!({"Smith2024/2": rose_id}));
    assert_eq!(appearance["tree_styles"], json!({"Smith2024": teal_id}));
    assert_eq!(appearance["tree_hues"]["~1"], 36);
    let live = gui.get("/api/card?at=Smith2024/2");
    assert_eq!(appearance["tree_hues"]["Smith2024"], live["home_hue"]);
    let styles = appearance["styles"].as_object().unwrap();
    assert_eq!(styles.len(), 2);
    assert_eq!(styles[&rose_id]["name"], "Revisit");
    assert_eq!(styles[&teal_id]["edge"], "#0f766e");
    assert!(!styles.contains_key(&id(&off_tree)));
    assert!(!styles.contains_key(&id(&unused)));
}

#[test]
fn revisit_compare_and_question_can_be_applied_as_ordinary_workspace_styles() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    for index in 0..3 {
        mcp.ok("create_successor", json!({"at": format!("0/{index}"), "title": format!("Card {index}"), "body": "Claim."}));
    }
    let gui = Gui::connect(scratch.cmd());
    let examples = [
        ("Revisit", "#f7d6dc", "#8b1e2f", r#"<svg viewBox="0 0 24 24"><path d="M12 2L22 12L12 22L2 12Z" fill="currentColor"/></svg>"#),
        ("Compare", "#dbeafe", "#1e40af", r#"<svg viewBox="0 0 24 24"><path d="M4 8H20M4 16H20" fill="none" stroke="currentColor" stroke-width="3"/></svg>"#),
        ("Question", "#fef3c7", "#92400e", r#"<svg viewBox="0 0 24 24"><path d="M7 8A5 5 0 1 1 16 11Q12 14 12 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="12" cy="20" r="1" fill="currentColor"/></svg>"#),
    ];
    for (index, (name, fill, edge, svg)) in examples.into_iter().enumerate() {
        let before = gui.get(&format!("/api/card?at=0/{}", index + 1));
        let created = gui.post("/api/styles/create", &json!({
            "workspace": "agent", "name": name, "fill": fill, "edge": edge, "svg": svg,
        }));
        let style = &created["style"];
        let changed = gui.post("/api/card/style", &json!({"at": before["card_id"], "style_id": style["style_id"]}));
        assert_eq!(changed["changed"], true);
        let after = gui.get(&format!("/api/card?at=0/{}", index + 1));
        assert_eq!(after["style"], *style);
        assert_eq!(after["authored_fingerprint"], before["authored_fingerprint"]);
    }
    let library = gui.get("/api/styles?workspace=agent");
    let styles = library["styles"].as_array().unwrap();
    assert_eq!(styles.len(), 3);
    for style in styles {
        assert_eq!(style["card_count"], 1);
        assert_eq!(style["tree_count"], 0);
    }
}

#[test]
fn combined_legacy_cards_table_upgrade_and_gen2_appearance_upgrade_succeeds() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Legacy Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Body."}));
    let identity = mcp.ok("get_card", json!({"at": "0/1"}))["card_id"].clone();
    drop(mcp);
    scratch.cmd().arg("down").assert().success();

    let db_path = scratch.archive_root.join("zt.sqlite3");
    {
        let conn = writer::open(&db_path).unwrap();
        conn.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        tx.execute_batch(
            "DROP TRIGGER card_style_retire_cleanup;
             DROP TABLE card_style_assignments;
             DROP TABLE tree_style_assignments;
             DROP TABLE card_styles;
             DROP INDEX card_identity_style_owner;
             UPDATE metadata SET value = '2' WHERE key = 'coordinates_schema_version';",
        )
        .unwrap();
        let fences = {
            let mut statement = tx
                .prepare("SELECT name, sql FROM sqlite_master WHERE type = 'trigger' AND name GLOB 'writer_epoch_*'")
                .unwrap();
            statement
                .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        for (name, sql) in fences {
            let name = name.replace('"', "\"\"");
            let legacy_sql = sql.replace("zt_writer_epoch() IS NOT 3", "zt_writer_epoch() IS NOT 2");
            tx.execute_batch(&format!("DROP TRIGGER \"{name}\"; {legacy_sql};")).unwrap();
        }
        // Keep the gen2 identity and coordinate tables while reinstating the pre-Term Card schema.
        let create_sql: String = tx
            .query_row("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'cards'", [], |row| row.get(0))
            .unwrap();
        let legacy_create = create_sql
            .replacen("CREATE TABLE cards", "CREATE TABLE cards_legacy", 1)
            .replace(", 'term', 'cited'", "")
            .lines()
            .filter(|line| !["term_name", "card_title", "is_restatement"].iter().any(|column| line.contains(*column)))
            .collect::<Vec<_>>()
            .join("\n")
            .replace("CHECK(math_form IS NULL OR (card_type = 'model' AND model_facet IS NULL)),",
                     "CHECK(math_form IS NULL OR (card_type = 'model' AND model_facet IS NULL))");
        let cols = "row_id, location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, model_facet, model_emphasis, model_level, hub_level, math_form";
        tx.execute_batch(&format!(
            "{legacy_create};
            INSERT INTO cards_legacy ({cols}) SELECT {cols} FROM cards;
            DROP TABLE cards;
            ALTER TABLE cards_legacy RENAME TO cards;"
        ))
        .unwrap();
        tx.commit().unwrap();
    }

    scratch.cmd().arg("up").assert().success();
    let gui = Gui::connect(scratch.cmd());
    let card = gui.get("/api/card?at=0/1");
    assert_eq!(card["title"], "First");
    assert_eq!(card["card_id"], identity);
    assert!(card["style"].is_null());
    assert!(fs::read_dir(&scratch.archive_root).unwrap().any(|entry| {
        entry.unwrap().file_name().to_string_lossy().starts_with("zt.sqlite3.pre-term-cards-")
    }));
    let conn = writer::open(&db_path).unwrap();
    assert_eq!(conn.query_row(
        "SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |row| row.get::<_, String>(0)
    ).unwrap(), "3");
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| row.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn connection_tree_and_map_payloads_deduplicate_styles_by_id() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Book2024, title={Book}, author={A}, year={2024}}"}));
    mcp.ok("create_successor", json!({"at": "Book2024", "title": "First", "body": "One."}));
    mcp.ok("create_successor", json!({"at": "Book2024/1", "title": "Second", "body": "Two."}));
    let conn = mcp.ok("create_connection_tree", json!({"title": "Dedup"}));
    let root_id = conn["root_placement_id"].as_str().unwrap().to_string();
    let first = mcp.ok("add_coordinate", json!({"tree": "~1", "parent_coord_id": root_id, "edge": "direct", "target_at": "Book2024/1"}));
    let first_id = first["coord_id"].as_str().unwrap().to_string();
    mcp.ok("add_coordinate", json!({"tree": "~1", "parent_coord_id": first_id, "edge": "direct", "target_at": "Book2024/2"}));
    mcp.ok("add_coordinate", json!({"tree": "~1", "parent_coord_id": first_id, "edge": "side", "target_at": "Book2024/1"}));

    let unique_svg = "<svg viewBox=\"0 0 24 24\"><path d=\"M3 12L12 3L21 12L12 21Z\" fill=\"currentColor\"/></svg>";
    let tree_svg = "<svg viewBox=\"0 0 24 24\"><rect x=\"4\" y=\"4\" width=\"16\" height=\"16\"/></svg>";
    let s_card = mcp.ok("create_card_style", json!({"name": "SharedCard", "fill": "#fde68a", "svg": unique_svg}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();
    let s_tree = mcp.ok("create_card_style", json!({"name": "SharedTree", "edge": "#0f766e", "svg": tree_svg}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();
    mcp.ok("set_card_style", json!({"at": "Book2024/1", "style_id": s_card}));
    mcp.ok("set_card_style", json!({"at": "Book2024/2", "style_id": s_card}));
    mcp.ok("set_tree_style", json!({"tree": "Book2024", "style_id": s_tree}));

    let tree_payload = mcp.ok("get_connection_tree", json!({"tree": "~1"}));
    assert_eq!(tree_payload["styles"].as_object().unwrap().len(), 2);
    assert_eq!(tree_payload["styles"][&s_card]["name"], "SharedCard");
    assert_eq!(tree_payload["styles"][&s_tree]["name"], "SharedTree");
    for st in tree_payload["coordinates"].as_array().unwrap() {
        assert!(st.get("style").is_none(), "station must reference style_id instead of embedding inline style: {st}");
        assert!(st.get("tree_style").is_none(), "station must reference tree_style_id instead of embedding inline tree_style: {st}");
    }
    let mounted = tree_payload["coordinates"].as_array().unwrap()
        .iter()
        .filter(|st| st["home_address"] == "Book2024/1")
        .collect::<Vec<_>>();
    assert_eq!(mounted.len(), 2);
    for st in mounted {
        assert_eq!(st["style_id"], s_card);
        assert_eq!(st["tree_style_id"], s_tree);
    }
    let raw_mcp = serde_json::to_string(&tree_payload).unwrap();
    let card_svg = serde_json::to_string(&tree_payload["styles"][&s_card]["svg"]).unwrap();
    let tree_svg = serde_json::to_string(&tree_payload["styles"][&s_tree]["svg"]).unwrap();
    assert_eq!(raw_mcp.matches(card_svg.as_str()).count(), 1, "Card SVG must appear once in styles");
    assert_eq!(raw_mcp.matches(tree_svg.as_str()).count(), 1, "Tree SVG must appear once in styles");

    let single = mcp.ok("get_card", json!({"at": "Book2024/1"}));
    assert_eq!(single["style"], tree_payload["styles"][&s_card]);
    assert_eq!(single["tree_style"], tree_payload["styles"][&s_tree]);
    let addresses = ["Book2024/1", "Book2024/2"];
    let bulk_payloads = [
        mcp.ok("get_cards", json!({"addresses": addresses, "view": "text"})),
        mcp.ok("get_cards", json!({"addresses": addresses, "view": "full"})),
        mcp.ok("get_tree", json!({"tree": "Book2024"})),
    ];
    for payload in bulk_payloads {
        let cards = payload["cards"].as_array().unwrap();
        assert_eq!(payload["styles"], tree_payload["styles"]);
        for row in cards {
            assert!(row.get("style").is_none(), "{row}");
            assert!(row.get("tree_style").is_none(), "{row}");
            assert_eq!(row["tree_style_id"], s_tree);
            assert_eq!(row["home_tree_key"], "Book2024");
            assert_eq!(row["home_tree_id"], single["home_tree_id"]);
            if row["address"] == "Book2024" {
                assert_eq!(row.get("style_id"), Some(&Value::Null));
            } else {
                assert_eq!(row["style_id"], s_card);
            }
        }
        let raw = serde_json::to_string(&payload).unwrap();
        assert_eq!(raw.matches(card_svg.as_str()).count(), 1);
        assert_eq!(raw.matches(tree_svg.as_str()).count(), 1);
    }

    let gui = Gui::connect(scratch.cmd());
    let gui_tree = gui.get("/api/tree?id=~1");
    let raw_gui = serde_json::to_string(&gui_tree).unwrap();
    assert_eq!(gui_tree["styles"].as_object().unwrap().len(), 2);
    assert_eq!(raw_gui.matches(card_svg.as_str()).count(), 1, "GUI /api/tree must deduplicate Card SVG");
    assert_eq!(raw_gui.matches(tree_svg.as_str()).count(), 1, "GUI /api/tree must deduplicate Tree SVG");
    for station in gui_tree["coordinates"].as_array().unwrap() {
        assert!(station.get("style").is_none());
        assert!(station.get("tree_style").is_none());
        if station["home_address"] == "Book2024/1" {
            assert_eq!(station["style_id"], s_card);
            assert_eq!(station["tree_style_id"], s_tree);
        }
    }
    let filing_tree = gui.get("/api/tree?id=Book2024");
    let filed_card = filing_tree["cards"].as_array().unwrap()
        .iter().find(|card| card["address"] == "Book2024/1").unwrap();
    assert_eq!(filed_card["style_id"], s_card);
    assert!(single["card_id"].is_string());
    assert_eq!(filed_card["card_id"], single["card_id"]);
    assert_eq!(filing_tree["styles"][&s_card]["name"], "SharedCard");

    let resolved = gui.get("/api/resolve?ats=Book2024/1,Absent/1");
    assert!(resolved["archive_revision"].is_u64());
    assert_eq!(resolved["archive_revision"], filing_tree["archive_revision"]);
    assert_eq!(resolved["resolved"]["Book2024/1"]["card_id"], single["card_id"]);
    assert_eq!(resolved["resolved"].get("Absent/1"), Some(&Value::Null));

    let card_with_places = gui.get("/api/card?at=Book2024/1&places=1");
    let places = card_with_places["places"].as_array().unwrap();
    assert_eq!(places.len(), 3);
    assert!(single["home_hue"].is_u64());
    for place in places {
        assert_eq!(place["home_tree_id"], single["home_tree_id"]);
        assert_eq!(place["home_tree_key"], "Book2024");
        assert_eq!(place["home_role"], "literature");
        assert_eq!(place["home_hue"], single["home_hue"]);
        assert_eq!(place["style_id"], s_card);
        assert_eq!(place["tree_style_id"], s_tree);
    }

    mcp.ok("set_tree_style", json!({"tree": "~1", "style_id": s_card}));
    let styled_host = mcp.ok("get_connection_tree", json!({"tree": "~1", "limit": 1}));
    assert_eq!(styled_host["tree_style_id"], s_card);
    assert_eq!(styled_host["tree_style"], styled_host["styles"][&s_card]);
    let card_places = mcp.ok("list_coordinates", json!({"at": "Book2024/1"}));
    assert_eq!(card_places["styles"][&s_card]["name"], "SharedCard");
    assert_eq!(card_places["styles"][&s_tree]["name"], "SharedTree");
    for station in card_places["coordinates"].as_array().unwrap() {
        assert_eq!(station["style_id"], s_card);
        assert_eq!(station["tree_style_id"], s_tree);
    }
}
