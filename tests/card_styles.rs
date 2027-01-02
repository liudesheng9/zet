//! End-to-end TDD tests for Free Card Styles (docs/card-styles-proposal.md).

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use gui_client::Gui;
use mcp_client::ScratchBox;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::fs;

#[test]
fn tracer_bullet_multi_style_pure_icons_and_exclusive_surface_via_gui_api() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));

    let gui = Gui::connect(scratch.cmd());
    let bio_id = gui.post(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "Biography",
            "svg": "<svg viewBox=\"0 0 24 24\"><circle cx=\"12\" cy=\"8\" r=\"4\"/></svg>"
        }),
    )["style"]["style_id"]
        .as_str()
        .expect("bio style_id")
        .to_string();
    let egypt_id = gui.post(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "Egypt",
            "fill": "#1E3A8A",
            "edge": "#D4AF37",
            "svg": "<svg viewBox=\"0 0 24 24\"><polygon points=\"12,2 22,20 2,20\"/></svg>"
        }),
    )["style"]["style_id"]
        .as_str()
        .expect("egypt style_id")
        .to_string();
    let revisit_id = gui.post(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "Revisit",
            "fill": "#F7D6DC",
            "edge": "#8B1E2F"
        }),
    )["style"]["style_id"]
        .as_str()
        .expect("revisit style_id")
        .to_string();
    let compare_id = gui.post(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "Compare",
            "fill": "#DBEAFE",
            "edge": "#1E40AF"
        }),
    )["style"]["style_id"]
        .as_str()
        .expect("compare style_id")
        .to_string();

    let added_bio = gui.post("/api/card/styles/add", &json!({ "at": "0/1", "style_id": bio_id }));
    assert_eq!(added_bio["changed"], true);
    let added_egypt = gui.post("/api/card/styles/add", &json!({ "at": "0/1", "style_id": egypt_id }));
    assert_eq!(added_egypt["changed"], true);
    let added_revisit = gui.post("/api/card/styles/add", &json!({ "at": "0/1", "style_id": revisit_id }));
    assert_eq!(added_revisit["changed"], true);

    let mut expected_ids = vec![bio_id.clone(), egypt_id.clone(), revisit_id.clone()];
    expected_ids.sort();
    assert_eq!(added_revisit["style_ids"], json!(expected_ids));

    // Repeating an existing add is a no-op.
    let dup = gui.post("/api/card/styles/add", &json!({ "at": "0/1", "style_id": bio_id }));
    assert_eq!(dup["changed"], false);

    // Adding a second surface style conflicts (409).
    let (status, conflict) = gui.post_with(
        "/api/card/styles/add",
        &json!({ "at": "0/1", "style_id": compare_id }),
    );
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["code"], "surface_style_conflict");

    // Card detail returns plural style_ids + styles dictionary without misleading scalar `style`.
    let card = gui.get("/api/card?at=0/1");
    assert_eq!(card["style_ids"], json!(expected_ids));
    assert!(card.get("style").is_none(), "legacy scalar style must be absent: {card}");
    assert_eq!(card["styles"][&bio_id]["name"], "Biography");
    assert!(card["styles"][&bio_id]["fill"].is_null());
    assert!(card["styles"][&bio_id]["edge"].is_null());
    assert_eq!(card["styles"][&revisit_id]["fill"], "#f7d6dc");
    assert_eq!(card["can_style_card"], true);

    // Atomic surface swap keeps both seals intact.
    let swapped = gui.post("/api/card/surface", &json!({ "at": "0/1", "style_id": compare_id }));
    assert_eq!(swapped["changed"], true);
    let mut after_swap_ids = vec![bio_id.clone(), egypt_id.clone(), compare_id.clone()];
    after_swap_ids.sort();
    assert_eq!(swapped["style_ids"], json!(after_swap_ids));

    // Clearing surface to Plain (null) keeps both seals.
    let cleared_surface = gui.post("/api/card/surface", &json!({ "at": "0/1", "style_id": serde_json::Value::Null }));
    assert_eq!(cleared_surface["changed"], true);
    let mut only_seals = vec![bio_id.clone(), egypt_id.clone()];
    only_seals.sort();
    assert_eq!(cleared_surface["style_ids"], json!(only_seals));

    // Removing one seal keeps the other.
    let removed = gui.post("/api/card/styles/remove", &json!({ "at": "0/1", "style_id": bio_id }));
    assert_eq!(removed["changed"], true);
    assert_eq!(removed["style_ids"], json!([egypt_id]));

    let list = gui.get("/api/styles?workspace=agent");
    let styles = list["styles"].as_array().expect("styles array");
    let egypt_summary = styles.iter().find(|s| s["style_id"] == egypt_id).unwrap();
    assert_eq!(egypt_summary["card_count"], 1);
}

#[test]
fn card_style_survives_moves_refiles_renames_and_cleans_up_on_retirement_without_resurrection() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Smith2024, title={Smith}, author={S}, year={2024}}"}));
    mcp.ok("create_successor", json!({"at": "Smith2024", "title": "First", "body": "One."}));

    // Connection tree ~1 with native card ~1#1 and two mounts of Smith2024/2.
    let c1 = mcp.ok("create_connection_tree", json!({"title": "Line 1"}));
    let t1 = c1["tree"].as_str().unwrap().to_string();
    let r1 = c1["root_placement_id"].as_str().unwrap().to_string();
    let native = mcp.ok("create_connection_card", json!({"tree": t1, "parent_placement_id": r1, "edge": "direct", "title": "NativeCard", "body": "N."}));
    let native_handle = native["handle"].as_str().unwrap().to_string();
    let native_id = native["coord_id"].as_str().unwrap().to_string();

    // Connection tree ~2 to refile ~1#1 into ~2.
    let c2 = mcp.ok("create_connection_tree", json!({"title": "Line 2"}));
    let t2 = c2["tree"].as_str().unwrap().to_string();
    let r2 = c2["root_placement_id"].as_str().unwrap().to_string();
    let m2 = mcp.ok("add_coordinate", json!({"tree": t2, "parent_coord_id": r2, "edge": "direct", "target_at": native_handle}));
    let m2_id = m2["coord_id"].as_str().unwrap().to_string();

    // Create the literature Card last so its replacement also reuses its SQLite row ID.
    mcp.ok("create_successor", json!({"at": "Smith2024/1", "title": "Second", "body": "Two."}));
    mcp.ok("add_coordinate", json!({"tree": t1, "parent_coord_id": native_id, "edge": "direct", "target_at": "Smith2024/2"}));
    mcp.ok("add_coordinate", json!({"tree": t1, "parent_coord_id": native_id, "edge": "side", "target_at": "Smith2024/2"}));

    let gui = Gui::connect(scratch.cmd());
    let egypt = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "Egypt", "fill": "#fde68a", "edge": "#92400e", "svg": SEAL_SVG,
    }));
    let biography = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "Biography", "svg": ICON_SVG,
    }));
    let revisit = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "Revisit", "fill": "#f7d6dc", "edge": "#8b1e2f",
    }));
    let egypt_id = style_id(&egypt);
    let biography_id = style_id(&biography);
    let revisit_id = style_id(&revisit);
    let smith_styles = sorted_ids([egypt_id, biography_id, revisit_id]);
    let native_styles = sorted_ids([egypt_id, biography_id]);

    for id in [egypt_id, biography_id, revisit_id] {
        gui.post("/api/card/styles/add", &json!({"at": "Smith2024/2", "style_id": id}));
    }
    for id in [egypt_id, biography_id] {
        gui.post("/api/card/styles/add", &json!({"at": native_handle, "style_id": id}));
    }
    let original = gui.get("/api/card?at=Smith2024/2");
    assert_eq!(original["style_ids"], smith_styles);
    let card_id = original["card_id"].as_str().unwrap();

    let rf = mcp.ok("refile_card", json!({"at": native_handle, "to_coord_id": m2_id}));
    mcp.ok("refile_card", json!({"at": native_handle, "to_coord_id": m2_id, "confirm": rf["confirm"], "plan_hash": rf["plan_hash"], "expected_revision": rf["expected_revision"]}));
    assert_eq!(gui.get("/api/card?at=Smith2024/2")["style_ids"], smith_styles);
    let mv = mcp.ok("move_card", json!({"at": "Smith2024/2", "to": "Smith2024/1|a"}));
    mcp.ok("move_card", json!({"at": "Smith2024/2", "to": "Smith2024/1|a", "confirm": mv["confirm"], "plan_hash": mv["plan_hash"]}));
    assert_eq!(gui.get("/api/card?at=Smith2024/1|a")["style_ids"], smith_styles);
    let ren = mcp.ok("edit_literature_metadata", json!({"at": "Smith2024", "bibtex": "@book{Smith2025, title={Smith}, author={S}, year={2025}}"}));
    mcp.ok("edit_literature_metadata", json!({"at": "Smith2024", "bibtex": "@book{Smith2025, title={Smith}, author={S}, year={2025}}", "confirm": ren["confirm"]}));

    mcp.ok("set_tree_style", json!({"tree": "Smith2025", "style_id": egypt_id}));
    let moved_card = gui.get("/api/card?at=Smith2025/1|a");
    assert_eq!(moved_card["card_id"], card_id);
    assert_eq!(moved_card["style_ids"], smith_styles);
    assert_eq!(moved_card["tree_style_id"], egypt_id);
    for style in [&egypt, &biography, &revisit] {
        assert_eq!(moved_card["styles"][style_id(style)], style["style"]);
    }
    let refiled_card = gui.get(&format!("/api/card?at={native_handle}"));
    assert_eq!(refiled_card["style_ids"], native_styles);

    // Check Connection tree ~1 mounts resolve authoritative home Smith2025 and ~2 after refile.
    let conn1 = gui.post("/api/connection", &json!({"tool": "get_connection_tree", "args": {"tree": t1}}));
    let stations = conn1["coordinates"].as_array().unwrap();
    let smith_mounts: Vec<&serde_json::Value> = stations.iter().filter(|s| s["home_address"] == "Smith2025/1|a").collect();
    assert_eq!(smith_mounts.len(), 2);
    for st in smith_mounts {
        assert_eq!(st["home_tree_key"], "Smith2025");
        assert_eq!(st["home_role"], "literature");
        assert_eq!(st["style_ids"], smith_styles);
        assert_eq!(st["tree_style_id"], egypt_id);
        assert!(st.get("style").is_none());
        assert!(st.get("tree_style").is_none());
    }
    assert_eq!(conn1["styles"], moved_card["styles"]);
    let refiled_in_1 = stations.iter().find(|s| s["home_address"] == native_handle).unwrap();
    assert_eq!(refiled_in_1["home_tree_key"], t2, "refiled ~1#1 must report ~2 as its live Home");
    assert_eq!(refiled_in_1["style_ids"], native_styles);

    // Isolate the literature Card's bindings in the usage counts.
    for id in [egypt_id, biography_id] {
        let removed = gui.post("/api/card/styles/remove", &json!({"at": native_handle, "style_id": id}));
        assert_eq!(removed["changed"], true);
    }
    let library = gui.get("/api/styles?workspace=agent");
    let styles = library["styles"].as_array().unwrap();
    assert_eq!(styles.len(), 3);
    for style in styles {
        assert_eq!(style["card_count"], 1, "{style}");
        assert_eq!(style["tree_count"], if style["style_id"] == egypt_id { 1 } else { 0 });
    }

    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    let live_row = |id: &str| {
        conn.query_row("SELECT card_row FROM card_identity WHERE card_id = ?1", [id], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    let old_row = live_row(card_id);
    assert_eq!(card_assignment_count(&conn, card_id), 3);

    let del = mcp.ok("delete_card", json!({"at": "Smith2025/1|a"}));
    mcp.ok("delete_card", json!({"at": "Smith2025/1|a", "confirm": del["confirm"], "plan_hash": del["plan_hash"]}));
    assert_card_retired(&conn, card_id);
    let conn1_after = gui.post("/api/connection", &json!({"tool": "get_connection_tree", "args": {"tree": t1}}));
    let retired_mounts = conn1_after["coordinates"].as_array().unwrap().iter()
        .filter(|s| s["card_id"] == card_id).collect::<Vec<_>>();
    assert_eq!(retired_mounts.len(), 2);
    for st in retired_mounts {
        assert_eq!(st["status"], "missing");
        assert_eq!(st["style_ids"], json!([]));
        assert_eq!(st.get("tree_style_id"), Some(&Value::Null));
    }
    mcp.ok("create_successor", json!({"at": "Smith2025/1", "kind": "side", "title": "Replacement", "body": "New."}));
    let repl = gui.get("/api/card?at=Smith2025/1|a");
    let replacement_id = repl["card_id"].as_str().unwrap();
    assert_ne!(replacement_id, card_id);
    assert_eq!(live_row(replacement_id), old_row);
    assert_eq!(repl["style_ids"], json!([]));
    assert_eq!(repl["tree_style_id"], egypt_id);
    assert_eq!(card_assignment_count(&conn, replacement_id), 0);
    assert_card_retired(&conn, card_id);
}

#[test]
fn literature_filing_and_tree_deletion_preserve_then_retire_style_bindings() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Conquests", "body": "Topic 0."}));
    mcp.ok("create_topic", json!({"title": "Egypt Notes", "body": "Topic 1."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "Biography", "body": "Life and conquests."}));
    mcp.ok("create_literature", json!({"bibtex": "@book{EgyptHistory, title={History of Egypt}, author={B}, year={2024}}"}));
    mcp.ok("create_successor", json!({"at": "EgyptHistory", "title": "Early Reign", "body": "Notes."}));

    let seal = mcp.ok("create_card_style", json!({"name": "Egypt", "fill": "#fde68a", "svg": SEAL_SVG}));
    let icon = mcp.ok("create_card_style", json!({"name": "Biography", "svg": ICON_SVG}));
    let surface = mcp.ok("create_card_style", json!({"name": "Revisit", "fill": "#dbeafe"}));
    let seal_id = style_id(&seal);
    let icon_id = style_id(&icon);
    let surface_id = style_id(&surface);
    mcp.ok("set_tree_style", json!({"tree": "1", "style_id": seal_id}));
    mcp.ok("set_tree_style", json!({"tree": "EgyptHistory", "style_id": seal_id}));
    mcp.ok("add_card_style", json!({"at": "EgyptHistory", "style_id": seal_id}));
    for at in ["0/1", "EgyptHistory/1"] {
        for id in [seal_id, icon_id, surface_id] {
            mcp.ok("add_card_style", json!({"at": at, "style_id": id}));
        }
    }

    let gui = Gui::connect(scratch.cmd());
    let original = gui.get("/api/card?at=0/1");
    let topic_card_id = original["card_id"].as_str().unwrap().to_string();
    let expected = sorted_ids([seal_id, icon_id, surface_id]);
    assert_eq!(original["style_ids"], expected);
    assert_eq!(original["tree_style_id"], Value::Null);

    // Move the Filing Coordinate across Topic trees (`0/1` -> `1/1`); Literature trees reject cross-tree moves.
    let mut request = json!({
        "coord_id": "0/1",
        "destination": {"tree": "1", "parent": "1/0", "edge": "direct"},
    });
    let plan = mcp.ok("move_coordinate", request.clone());
    request["confirm"] = plan["confirm"].clone();
    request["plan_hash"] = plan["plan_hash"].clone();
    request["expected_revision"] = plan["expected_revision"].clone();
    assert_eq!(mcp.ok("move_coordinate", request)["applied"], true);
    let moved = gui.get("/api/card?at=1/1");
    assert_eq!(moved["card_id"], topic_card_id);
    assert_eq!(moved["style_ids"], expected);
    assert_eq!(moved["home_tree_key"], "1");
    assert_eq!(moved["tree_style_id"], seal_id);

    let root = gui.get("/api/card?at=EgyptHistory");
    let root_id = root["card_id"].as_str().unwrap().to_string();
    let child_card = gui.get("/api/card?at=EgyptHistory/1");
    let lit_child_id = child_card["card_id"].as_str().unwrap().to_string();
    let lit_tree_id = root["home_tree_id"].as_str().unwrap().to_string();
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    let tree_assignment_count = |tree_id: &str| -> i64 {
        conn.query_row("SELECT COUNT(*) FROM tree_style_assignments WHERE tree_id = ?1", [tree_id], |row| row.get(0))
            .unwrap()
    };
    let assert_usage = |expected: [(&str, u64, u64); 3]| {
        let library = gui.get("/api/styles?workspace=agent");
        let styles = library["styles"].as_array().unwrap();
        assert_eq!(styles.len(), expected.len());
        for (id, card_count, tree_count) in expected {
            let style = styles.iter().find(|style| style["style_id"] == id).unwrap();
            assert_eq!(style["card_count"], card_count, "{style}");
            assert_eq!(style["tree_count"], tree_count, "{style}");
        }
    };
    assert_eq!(tree_assignment_count(&lit_tree_id), 1);
    assert_usage([(seal_id, 3, 2), (icon_id, 2, 0), (surface_id, 2, 0)]);

    scratch.cmd().args(["del", "--at", "EgyptHistory", "--keep-root"])
        .write_stdin("EgyptHistory\n").assert().success();
    let kept = gui.get("/api/card?at=EgyptHistory");
    assert_eq!(kept["card_id"], root_id);
    assert_eq!(kept["style_ids"], json!([seal_id]));
    assert_eq!(kept["tree_style_id"], seal_id);
    assert_eq!(card_assignment_count(&conn, &root_id), 1);
    assert_card_retired(&conn, &lit_child_id);
    assert_usage([(seal_id, 2, 2), (icon_id, 1, 0), (surface_id, 1, 0)]);

    mcp.ok("create_successor", json!({"at": "EgyptHistory", "title": "Another Card", "body": "Another claim."}));
    let child2 = mcp.ok("add_card_style", json!({"at": "EgyptHistory/1", "style_id": icon_id}));
    let child2_id = child2["card_id"].as_str().unwrap().to_string();
    assert_eq!(card_assignment_count(&conn, &child2_id), 1);
    scratch.cmd().args(["del", "--at", "EgyptHistory"])
        .write_stdin("EgyptHistory\n").assert().success();
    assert_card_retired(&conn, &root_id);
    assert_card_retired(&conn, &child2_id);
    assert_eq!(tree_assignment_count(&lit_tree_id), 0);
    assert_usage([(seal_id, 1, 1), (icon_id, 1, 0), (surface_id, 1, 0)]);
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
    let original_locks = gui.get("/api/locks");

    let surface = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "LockedNote", "fill": "#dbeafe"}));
    let icon = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "LockedMark", "svg": ICON_SVG}));
    let surface_id = style_id(&surface);
    let icon_id = style_id(&icon);
    gui.post("/api/card/surface", &json!({"at": "0/1", "style_id": surface_id}));
    gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": icon_id}));
    gui.post("/api/tree/style", &json!({"tree": "0", "style_id": icon_id}));
    let card = gui.get("/api/card?at=0/1");
    assert_eq!(card["style_ids"], sorted_ids([surface_id, icon_id]));
    assert_eq!(card["tree_style_id"], icon_id);
    let locks = gui.get("/api/locks");
    assert_eq!(locks["locks"][0]["tree"], "0");
    assert!(locks["locks"][0]["seal"].is_string());
    assert_eq!(locks["locks"][0]["seal"], original_locks["locks"][0]["seal"]);
    assert_eq!(locks["integrity"]["ok"], true);

    // Unlock, then zt del --all clears bindings while keeping both style definitions.
    gui.unlock(lock_id);
    drop(gui);
    drop(mcp);
    scratch.cmd().args(["del", "--all"]).write_stdin("delete all\n").assert().success();

    let gui2 = Gui::connect(scratch.cmd());
    let library = gui2.get("/api/styles?workspace=agent");
    let styles = library["styles"].as_array().unwrap();
    assert_eq!(styles.len(), 2);
    for id in [surface_id, icon_id] {
        let style = styles.iter().find(|style| style["style_id"] == id).unwrap();
        assert_eq!(style["card_count"], 0);
        assert_eq!(style["tree_count"], 0);
    }
}

#[test]
fn update_card_style_surface_conflict_and_surface_validation() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));
    let gui = Gui::connect(scratch.cmd());
    let revisit = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "Revisit", "fill": "#f7d6dc", "edge": "#8b1e2f",
    }));
    let seal = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "SealB", "fill": "#fde68a", "svg": SEAL_SVG,
    }));
    let revisit_id = style_id(&revisit);
    let seal_id = style_id(&seal);
    for id in [revisit_id, seal_id] {
        gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": id}));
    }
    let before = gui.get("/api/card?at=0/1");
    let bad_surface = gui.post_with("/api/card/surface", &json!({"at": "0/1", "style_id": seal_id}));
    assert_eq!(bad_surface.0, 400, "{}", bad_surface.1);

    let update = json!({"style_id": seal_id, "name": "SealB", "fill": "#fde68a", "svg": null});
    let (status, conflict) = gui.post_with("/api/styles/update", &update);
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["code"], "surface_style_conflict");
    assert_eq!(conflict["count"], 1);
    let examples = conflict["examples"].as_array().expect("conflict examples");
    assert_eq!(examples.len(), 1);
    let example = examples[0].to_string();
    assert!(example.contains("0/1") && example.contains("Revisit"), "{example}");

    let after_refusal = gui.get("/api/card?at=0/1");
    assert_eq!(after_refusal["styles"][seal_id], seal["style"]);
    assert!(after_refusal["styles"][seal_id]["svg"].is_string());
    assert_eq!(after_refusal["style_ids"], sorted_ids([revisit_id, seal_id]));
    assert_eq!(after_refusal["archive_revision"], before["archive_revision"]);

    let cleared = gui.post("/api/card/surface", &json!({"at": "0/1", "style_id": null}));
    assert_eq!(cleared["changed"], true);
    assert_eq!(cleared["style_ids"], json!([seal_id]));
    let updated = gui.post("/api/styles/update", &update);
    assert_eq!(updated["style"]["svg"], Value::Null);
    let after = gui.get("/api/card?at=0/1");
    assert_eq!(after["style_ids"], json!([seal_id]));
    assert_eq!(after["styles"][seal_id], updated["style"]);

    let (status, conflict) = gui.post_with(
        "/api/card/styles/add",
        &json!({"at": "0/1", "style_id": revisit_id}),
    );
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["code"], "surface_style_conflict");
    assert_eq!(gui.get("/api/card?at=0/1")["style_ids"], json!([seal_id]));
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

const SEAL_SVG: &str =
    r#"<svg viewBox="0 0 24 24"><path d="M12 2L22 12L12 22L2 12Z" fill="currentColor"/></svg>"#;
const ICON_SVG: &str =
    r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#;

fn style_id(created: &Value) -> &str {
    created["style"]["style_id"].as_str().expect("style ID")
}

fn sorted_ids<const N: usize>(mut ids: [&str; N]) -> Value {
    ids.sort_unstable();
    json!(&ids[..])
}

fn card_assignment_count(conn: &Connection, card_id: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM card_style_assignments WHERE card_id = ?1",
        [card_id],
        |row| row.get(0),
    ).unwrap()
}

fn assert_card_retired(conn: &Connection, card_id: &str) {
    let (status, card_row): (String, Option<i64>) = conn.query_row(
        "SELECT status, card_row FROM card_identity WHERE card_id = ?1",
        [card_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).unwrap();
    assert_eq!(status, "retired");
    assert_eq!(card_row, None);
    assert_eq!(card_assignment_count(conn, card_id), 0);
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

fn writer_fences(conn: &Connection) -> Vec<(String, String)> {
    let mut stmt = conn.prepare(
        "SELECT name, sql FROM sqlite_master WHERE type = 'trigger' AND name GLOB 'writer_epoch_*'",
    ).unwrap();
    stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn install_fixture_writer_fences(
    conn: &Connection,
    fences: Vec<(String, String)>,
    epoch: i64,
) {
    for (name, sql) in fences {
        let name = name.replace('"', "\"\"");
        assert!(sql.contains("zt_writer_epoch() IS NOT 6"), "{name}: {sql}");
        let legacy_sql = sql.replace("zt_writer_epoch() IS NOT 6", &format!("zt_writer_epoch() IS NOT {epoch}"));
        conn.execute_batch(&format!("DROP TRIGGER IF EXISTS \"{name}\"; {legacy_sql};")).unwrap();
    }
}

fn strip_appearance_for_generation_2(conn: &Connection) {
    conn.execute_batch(
        "DROP TRIGGER card_style_retire_cleanup;
         DROP TABLE card_style_assignments;
         DROP TABLE tree_style_assignments;
         DROP TABLE card_styles;
         DROP INDEX card_identity_style_owner;
         UPDATE metadata SET value = '2' WHERE key = 'coordinates_schema_version';",
    ).unwrap();
    install_fixture_writer_fences(conn, writer_fences(conn), 2);
}

fn coordinate_generation(conn: &Connection) -> String {
    conn.query_row(
        "SELECT value FROM metadata WHERE key = 'coordinates_schema_version'",
        [],
        |row| row.get(0),
    ).unwrap()
}

fn assignment_pk(conn: &Connection) -> Vec<String> {
    let mut stmt = conn.prepare(
        "SELECT name FROM pragma_table_info('card_style_assignments') WHERE pk > 0 ORDER BY pk",
    ).unwrap();
    stmt.query_map([], |row| row.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

#[test]
fn dump_v3_includes_unused_styles_and_a_v2_archive_acquires_an_empty_library() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));
    let gui = Gui::connect(scratch.cmd());
    let used = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Used", "fill": "#f7d6dc"}));
    let icon = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Icon", "svg": ICON_SVG}));
    let unused = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Unused", "edge": "#1e40af"}));
    let used_id = style_id(&used);
    let icon_id = style_id(&icon);
    let unused_id = style_id(&unused);
    for id in [used_id, icon_id] {
        gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": id}));
    }
    gui.post("/api/tree/style", &json!({"tree": "0", "style_id": used_id}));
    let card = gui.get("/api/card?at=0/1");
    let coordinates = coordinates_dump(&scratch);
    assert_eq!(coordinates["version"], 3);
    let appearance = &coordinates["appearance"];
    let styles = appearance["styles"].as_array().unwrap();
    let dumped_ids = styles.iter().map(|style| style["style_id"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(json!(dumped_ids), sorted_ids([used_id, icon_id, unused_id]));
    let mut bindings = appearance["card_styles"].as_array().unwrap().clone();
    bindings.sort_by(|a, b| a["style_id"].as_str().cmp(&b["style_id"].as_str()));
    let mut bound_ids = [used_id, icon_id];
    bound_ids.sort_unstable();
    assert_eq!(bindings, bound_ids.map(|id| json!({
        "card_id": card["card_id"], "workspace": "agent", "style_id": id,
    })).to_vec());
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
        strip_appearance_for_generation_2(&tx);
        tx.commit().unwrap();
    }
    scratch.cmd().arg("up").assert().success();
    let gui = Gui::connect(scratch.cmd());
    let restored = gui.get("/api/card?at=0/1");
    assert_eq!(restored["card_id"], card["card_id"]);
    assert_eq!(restored["home_tree_id"], card["home_tree_id"]);
    assert_eq!(restored["title"], "First");
    assert_eq!(restored["style_ids"], json!([]));
    assert_eq!(restored["tree_style_id"], Value::Null);
    assert_eq!(restored["styles"], json!({}));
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
    let icon = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Biography", "svg": ICON_SVG}));
    let off_tree = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Only on /1", "edge": "#1e40af"}));
    let unused = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "Unused", "edge": "#166534"}));
    let rose_id = style_id(&rose);
    let teal_id = style_id(&teal);
    let icon_id = style_id(&icon);
    let expected = sorted_ids([rose_id, icon_id]);
    for id in [rose_id, icon_id] {
        gui.post("/api/card/styles/add", &json!({"at": "Smith2024/2", "style_id": id}));
    }
    gui.post("/api/tree/style", &json!({"tree": "Smith2024", "style_id": teal_id}));
    gui.post("/api/card/styles/add", &json!({"at": "Smith2024/1", "style_id": style_id(&off_tree)}));

    let out = scratch.archive_root.join("styled-export");
    scratch.cmd().args(["export", "~1", "--out"]).arg(&out).assert().success();
    assert!(out.join("index.html").is_file());
    let data: Value = serde_json::from_reader(fs::File::open(out.join("cards.json")).unwrap()).unwrap();
    assert_eq!(data["version"], 4);
    let mounted = data["cards"].as_array().unwrap().iter()
        .find(|card| card["address"] == "Smith2024/2").expect("mounted Card");
    assert_eq!(mounted["home_tree_key"], "Smith2024");
    assert_eq!(mounted["home_role"], "literature");
    assert_eq!(mounted["style_ids"], expected);
    let mounts = data["coordinates"].as_array().unwrap().iter()
        .filter(|row| row["address"] == "Smith2024/2").collect::<Vec<_>>();
    assert_eq!(mounts.len(), 2);
    assert_eq!(mounts[0]["edge"], "direct");
    assert_eq!(mounts[1]["edge"], "side");
    for mount in mounts {
        assert_eq!(mount["home_tree_key"], "Smith2024");
        assert_eq!(mount["home_role"], "literature");
        assert_eq!(mount["style_ids"], expected);
    }
    let root = data["coordinates"].as_array().unwrap().iter()
        .find(|row| row["edge"] == "root").unwrap();
    assert_eq!(root["style_ids"], json!([]));
    let root_card = data["cards"].as_array().unwrap().iter()
        .find(|card| card["address"] == root["address"]).unwrap();
    assert_eq!(root_card["style_ids"], json!([]));
    let appearance = &data["appearance"];
    assert_eq!(appearance["version"], 2);
    assert_eq!(appearance["card_styles"], json!({"Smith2024/2": expected}));
    assert_eq!(appearance["tree_styles"], json!({"Smith2024": teal_id}));
    assert_eq!(appearance["tree_hues"]["~1"], 36);
    let live = gui.get("/api/card?at=Smith2024/2");
    assert_eq!(appearance["tree_hues"]["Smith2024"], live["home_hue"]);
    let styles = appearance["styles"].as_object().unwrap();
    assert_eq!(styles.len(), 3);
    assert_eq!(styles[rose_id]["name"], "Revisit");
    assert_eq!(styles[teal_id]["edge"], "#0f766e");
    assert_eq!(styles[icon_id]["name"], "Biography");
    assert_eq!(styles[icon_id]["svg"], icon["style"]["svg"]);
    assert_eq!(styles[icon_id]["fill"], Value::Null);
    assert_eq!(styles[icon_id]["edge"], Value::Null);
    assert!(!styles.contains_key(style_id(&off_tree)));
    assert!(!styles.contains_key(style_id(&unused)));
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
        ("Revisit", Some("#f7d6dc"), Some("#8b1e2f"), None),
        ("Compare", None, None, Some(r#"<svg viewBox="0 0 24 24"><path d="M4 8H20M4 16H20" fill="none" stroke="currentColor" stroke-width="3"/></svg>"#)),
        ("Question", Some("#fef3c7"), Some("#92400e"), Some(SEAL_SVG)),
    ];
    for (index, (name, fill, edge, svg)) in examples.into_iter().enumerate() {
        let before = gui.get(&format!("/api/card?at=0/{}", index + 1));
        let created = gui.post("/api/styles/create", &json!({
            "workspace": "agent", "name": name, "fill": fill, "edge": edge, "svg": svg,
        }));
        let id = style_id(&created);
        let style = &created["style"];
        assert_eq!(style["fill"], json!(fill));
        assert_eq!(style["edge"], json!(edge));
        assert_eq!(style["svg"].is_string(), svg.is_some());
        let changed = gui.post("/api/card/styles/add", &json!({"at": before["card_id"], "style_id": id}));
        assert_eq!(changed["changed"], true);
        assert_eq!(changed["card_id"], before["card_id"]);
        assert_eq!(changed["address"], format!("0/{}", index + 1));
        assert_eq!(changed["style_ids"], json!([id]));
        let after = gui.get(&format!("/api/card?at=0/{}", index + 1));
        assert_eq!(after["style_ids"], json!([id]));
        assert_eq!(after["styles"][id], *style);
        assert_eq!(after["tree_style_id"], Value::Null);
        assert_eq!(after["archive_revision"], changed["archive_revision"]);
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
        strip_appearance_for_generation_2(&tx);
        // Keep the gen2 identity and coordinate tables while reinstating the pre-Term Card schema.
        let create_sql: String = tx
            .query_row("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'cards'", [], |row| row.get(0))
            .unwrap();
        let legacy_create = create_sql
            .replacen("CREATE TABLE cards", "CREATE TABLE cards_legacy", 1)
            .replace(", 'term', 'cited'", "")
            .lines()
            .filter(|line| !["term_name", "card_title", "is_restatement", "verified_quotes"].iter().any(|column| line.contains(*column)))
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
    assert_eq!(card["style_ids"], json!([]));
    assert_eq!(card["tree_style_id"], Value::Null);
    assert!(fs::read_dir(&scratch.archive_root).unwrap().any(|entry| {
        entry.unwrap().file_name().to_string_lossy().starts_with("zt.sqlite3.pre-term-cards-")
    }));
    let conn = writer::open(&db_path).unwrap();
    assert_eq!(coordinate_generation(&conn), "6");
    assert_eq!(assignment_pk(&conn), ["card_id", "style_id"]);
    assert_eq!(conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| row.get::<_, i64>(0)).unwrap(), 0);

    let first = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "First Seal", "fill": "#fde68a", "svg": SEAL_SVG,
    }));
    let second = gui.post("/api/styles/create", &json!({
        "workspace": "agent", "name": "Second Seal", "svg": ICON_SVG,
    }));
    let first_id = style_id(&first);
    let second_id = style_id(&second);
    gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": first_id}));
    let added = gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": second_id}));
    assert_eq!(added["changed"], true);
    assert_eq!(added["style_ids"], sorted_ids([first_id, second_id]));
    assert_eq!(card_assignment_count(&conn, identity.as_str().unwrap()), 2);
}

fn install_singleton_assignment_fixture(conn: &Connection, generation: i64) {
    let tx = conn.unchecked_transaction().unwrap();
    let fences = writer_fences(&tx);
    if generation == 3 {
        tx.execute_batch("DROP TRIGGER card_styles_surface_update_conflict;").unwrap();
    }
    // Copy the bindings through the generation-3 table shape and restore its triggers.
    tx.execute_batch(
        "DROP TRIGGER card_style_retire_cleanup;
         CREATE TEMP TABLE saved_card_styles AS SELECT card_id, workspace, style_id FROM card_style_assignments;
         DROP TABLE card_style_assignments;
         CREATE TABLE card_style_assignments (
             card_id TEXT NOT NULL PRIMARY KEY,
             workspace TEXT NOT NULL,
             style_id TEXT NOT NULL,
             FOREIGN KEY (card_id, workspace)
                 REFERENCES card_identity(card_id, owner_workspace) ON DELETE CASCADE,
             FOREIGN KEY (style_id, workspace)
                 REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
         );
         INSERT INTO card_style_assignments SELECT card_id, workspace, style_id FROM saved_card_styles;
         DROP TABLE saved_card_styles;
         CREATE INDEX card_style_users ON card_style_assignments(style_id, workspace);
         CREATE TRIGGER card_style_assignments_live_insert
         BEFORE INSERT ON card_style_assignments
         BEGIN
             SELECT RAISE(ABORT, 'zt: cannot style a retired Card') WHERE NOT EXISTS (
                 SELECT 1 FROM card_identity
                 WHERE card_id = NEW.card_id AND owner_workspace = NEW.workspace AND status = 'live'
             );
         END;
         CREATE TRIGGER card_style_assignments_live_update
         BEFORE UPDATE ON card_style_assignments
         BEGIN
             SELECT RAISE(ABORT, 'zt: cannot style a retired Card') WHERE NOT EXISTS (
                 SELECT 1 FROM card_identity
                 WHERE card_id = NEW.card_id AND owner_workspace = NEW.workspace AND status = 'live'
             );
         END;
         CREATE TRIGGER card_style_retire_cleanup
         AFTER UPDATE OF status ON card_identity WHEN OLD.status = 'live' AND NEW.status = 'retired'
         BEGIN
             DELETE FROM card_style_assignments WHERE card_id = NEW.card_id;
         END;",
    ).unwrap();
    tx.execute(
        "UPDATE metadata SET value = ?1 WHERE key = 'coordinates_schema_version'",
        [generation.to_string()],
    ).unwrap();
    install_fixture_writer_fences(&tx, fences, generation);
    tx.commit().unwrap();
}

#[test]
fn generation_3_to_6_migration_preserves_bindings_creates_backup_and_rejects_bad_pk() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));
    mcp.ok("create_successor", json!({"at": "0/1", "title": "Second", "body": "Another claim."}));
    let seal = mcp.ok("create_card_style", json!({"name": "Legacy Seal", "fill": "#fde68a", "svg": SEAL_SVG}));
    let surface = mcp.ok("create_card_style", json!({"name": "Legacy Surface", "fill": "#dbeafe"}));
    let tree_style = mcp.ok("create_card_style", json!({"name": "Legacy Tree", "edge": "#0f766e"}));
    let seal_id = style_id(&seal);
    let surface_id = style_id(&surface);
    let tree_style_id = style_id(&tree_style);
    mcp.ok("add_card_style", json!({"at": "0/1", "style_id": seal_id}));
    mcp.ok("add_card_style", json!({"at": "0/2", "style_id": surface_id}));
    mcp.ok("set_tree_style", json!({"tree": "0", "style_id": tree_style_id}));
    let before = mcp.ok("get_card", json!({"at": "0/1"}));
    let second_before = mcp.ok("get_card", json!({"at": "0/2"}));
    let card_id = before["card_id"].as_str().unwrap();
    let second_id = second_before["card_id"].as_str().unwrap();
    drop(mcp);
    scratch.cmd().arg("down").assert().success();

    let db_path = scratch.archive_root.join("zt.sqlite3");
    {
        let conn = writer::open(&db_path).unwrap();
        install_singleton_assignment_fixture(&conn, 3);
        let status = scratch.cmd().args(["status", "--check-coords"]).output().unwrap();
        assert!(status.status.success(), "{}", String::from_utf8_lossy(&status.stderr));
        let stdout = String::from_utf8_lossy(&status.stdout);
        assert!(stdout.contains("coordinates: ok"), "{stdout}");
        assert_eq!(coordinate_generation(&conn), "3");
        assert_eq!(assignment_pk(&conn), ["card_id"]);
        assert_eq!(card_assignment_count(&conn, card_id), 1);
        assert_eq!(card_assignment_count(&conn, second_id), 1);
    }
    scratch.cmd().arg("up").assert().success();
    let backups = fs::read_dir(&scratch.archive_root).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("zt.sqlite3.pre-multi-styles-v4-") && name.ends_with(".bak")
        }).collect::<Vec<_>>();
    assert_eq!(backups.len(), 1);
    let backup = Connection::open_with_flags(&backups[0], rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(coordinate_generation(&backup), "3");
    assert_eq!(assignment_pk(&backup), ["card_id"]);
    assert_eq!(card_assignment_count(&backup, card_id), 1);
    assert_eq!(card_assignment_count(&backup, second_id), 1);
    let has_surface_update_trigger: bool = backup.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master
         WHERE type = 'trigger' AND name = 'card_styles_surface_update_conflict')",
        [],
        |row| row.get(0),
    ).unwrap();
    assert!(!has_surface_update_trigger);
    let backed_up_tree_style: String = backup.query_row(
        "SELECT style_id FROM tree_style_assignments WHERE tree_id = ?1",
        [before["home_tree_id"].as_str().unwrap()],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(backed_up_tree_style, tree_style_id);
    let backup_fences = writer_fences(&backup);
    assert!(!backup_fences.is_empty());
    assert!(backup_fences.iter().all(|(_, sql)| sql.contains("zt_writer_epoch() IS NOT 3")));

    let conn = writer::open(&db_path).unwrap();
    assert_eq!(coordinate_generation(&conn), "6");
    assert_eq!(assignment_pk(&conn), ["card_id", "style_id"]);
    let migrated_fences = writer_fences(&conn);
    assert!(!migrated_fences.is_empty());
    assert!(migrated_fences.iter().all(|(_, sql)| sql.contains("zt_writer_epoch() IS NOT 6")));
    let gui = Gui::connect(scratch.cmd());
    let batch = gui.get("/api/resolve?ats=0/1,0/2");
    assert_eq!(batch["styles"], json!({
        (seal_id): seal["style"],
        (surface_id): surface["style"],
        (tree_style_id): tree_style["style"],
    }));
    for (at, prior, style_id) in [("0/1", &before, seal_id), ("0/2", &second_before, surface_id)] {
        let migrated = gui.get(&format!("/api/card?at={at}"));
        let summary = &batch["resolved"][at];
        for row in [&migrated, summary] {
            assert_eq!(row["card_id"], prior["card_id"]);
            assert_eq!(row["style_ids"], json!([style_id]));
            assert_eq!(row["tree_style_id"], tree_style_id);
        }
        assert_eq!(migrated["styles"], prior["styles"]);
    }

    // Use raw writes to exercise the migrated SQLite triggers without the API checks.
    let tx = conn.unchecked_transaction().unwrap();
    let insert = "INSERT INTO card_style_assignments (card_id, workspace, style_id)
                  VALUES (?1, 'agent', ?2)";
    let conflict = tx.execute(insert, [second_id, tree_style_id]).unwrap_err();
    assert_eq!(conflict.to_string(), "zt: a Card can have at most one surface style");
    tx.execute(insert, [second_id, seal_id]).unwrap();
    let conflict = tx.execute("UPDATE card_styles SET svg = NULL WHERE style_id = ?1", [seal_id]).unwrap_err();
    assert_eq!(conflict.to_string(), "zt: removing SVG would give a Card two surface styles");
    tx.rollback().unwrap();

    let new_seal = gui.post("/api/styles/create", &json!({"workspace": "agent", "name": "New Seal", "svg": ICON_SVG}));
    let new_seal_id = style_id(&new_seal);
    let added = gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": new_seal_id}));
    assert_eq!(added["style_ids"], sorted_ids([seal_id, new_seal_id]));
    assert_eq!(card_assignment_count(&conn, card_id), 2);
    let mut mcp = scratch.mcp(&[]);
    let del = mcp.ok("delete_card", json!({"at": "0/1"}));
    mcp.ok("delete_card", json!({"at": "0/1", "confirm": del["confirm"], "plan_hash": del["plan_hash"]}));
    assert_card_retired(&conn, card_id);
    assert_eq!(gui.get("/api/card?at=0/0")["tree_style_id"], tree_style_id);

    drop(mcp);
    drop(gui);
    scratch.cmd().arg("down").assert().success();
    install_singleton_assignment_fixture(&conn, 6);
    assert_eq!(coordinate_generation(&conn), "6");
    assert_eq!(assignment_pk(&conn), ["card_id"]);
    let refused = scratch.cmd().arg("up").assert().failure();
    let error = String::from_utf8_lossy(&refused.get_output().stderr);
    assert!(error.contains("integrity error"), "{error}");
    assert_eq!(assignment_pk(&conn), ["card_id"]);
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
    let s_icon = mcp.ok("create_card_style", json!({"name": "SharedIcon", "svg": ICON_SVG}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();
    let expected = sorted_ids([&s_card, &s_icon]);
    for at in ["Book2024/1", "Book2024/2"] {
        for id in [&s_card, &s_icon] {
            mcp.ok("add_card_style", json!({"at": at, "style_id": id}));
        }
    }
    mcp.ok("set_tree_style", json!({"tree": "Book2024", "style_id": s_tree}));

    let tree_payload = mcp.ok("get_connection_tree", json!({"tree": "~1"}));
    assert_eq!(tree_payload["styles"].as_object().unwrap().len(), 3);
    assert_eq!(tree_payload["styles"][&s_card]["name"], "SharedCard");
    assert_eq!(tree_payload["styles"][&s_icon]["name"], "SharedIcon");
    assert_eq!(tree_payload["styles"][&s_tree]["name"], "SharedTree");
    for st in tree_payload["coordinates"].as_array().unwrap() {
        assert!(st.get("style").is_none(), "{st}");
        assert!(st.get("tree_style").is_none(), "{st}");
    }
    let mounted = tree_payload["coordinates"].as_array().unwrap()
        .iter()
        .filter(|st| st["home_address"] == "Book2024/1")
        .collect::<Vec<_>>();
    assert_eq!(mounted.len(), 2);
    for st in mounted {
        assert_eq!(st["style_ids"], expected);
        assert_eq!(st["tree_style_id"], s_tree);
    }
    let raw_mcp = serde_json::to_string(&tree_payload).unwrap();
    let card_svg = serde_json::to_string(&tree_payload["styles"][&s_card]["svg"]).unwrap();
    let icon_svg = serde_json::to_string(&tree_payload["styles"][&s_icon]["svg"]).unwrap();
    let tree_svg = serde_json::to_string(&tree_payload["styles"][&s_tree]["svg"]).unwrap();
    let svg_values = [&card_svg, &icon_svg, &tree_svg];
    for svg in svg_values {
        assert_eq!(raw_mcp.matches(svg.as_str()).count(), 1, "{svg}");
    }

    let single = mcp.ok("get_card", json!({"at": "Book2024/1"}));
    assert_eq!(single["style_ids"], expected);
    assert_eq!(single["tree_style_id"], s_tree);
    assert_eq!(single["styles"], tree_payload["styles"]);
    assert!(single.get("style").is_none());
    assert!(single.get("tree_style").is_none());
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
                assert_eq!(row["style_ids"], json!([]));
            } else {
                assert_eq!(row["style_ids"], expected);
            }
        }
        let raw = serde_json::to_string(&payload).unwrap();
        for svg in svg_values {
            assert_eq!(raw.matches(svg.as_str()).count(), 1, "{svg}");
        }
    }

    let gui = Gui::connect(scratch.cmd());
    let gui_tree = gui.get("/api/tree?id=~1");
    let bindings = gui.get("/api/styles?bindings=1");
    let home_id = single["home_tree_id"].as_str().unwrap();
    let styled_card_id = single["card_id"].as_str().unwrap();
    assert!(gui_tree.get("styles").is_none());
    assert!(gui_tree.get("tree_style_id").is_none());
    for id in [&s_card, &s_icon, &s_tree] {
        assert_eq!(bindings["styles"][id], tree_payload["styles"][id]);
    }
    let raw_bindings = serde_json::to_string(&bindings).unwrap();
    for svg in svg_values {
        assert_eq!(raw_bindings.matches(svg.as_str()).count(), 1, "{svg}");
    }
    assert_eq!(bindings["card_styles"][styled_card_id], expected);
    assert_eq!(bindings["tree_styles"][home_id], s_tree);
    let home = json!({
        "key": "Book2024", "role": "literature", "hue": single["home_hue"], "can_style_tree": true,
    });
    assert_eq!(gui_tree["homes"][home_id], home);
    for station in gui_tree["coordinates"].as_array().unwrap() {
        assert!(station.get("style").is_none());
        assert!(station.get("tree_style").is_none());
        assert!(station.get("style_ids").is_none());
        assert!(station.get("tree_style_id").is_none());
        if station["home_address"] == "Book2024/1" {
            assert_eq!(station["card_id"], styled_card_id);
            assert_eq!(station["home_tree_id"], home_id);
        }
    }
    let filing_tree = gui.get("/api/tree?id=Book2024");
    let filed_card = filing_tree["cards"].as_array().unwrap()
        .iter().find(|card| card["address"] == "Book2024/1").unwrap();
    assert!(filed_card.get("style_ids").is_none());
    assert!(filed_card.get("tree_style_id").is_none());
    assert_eq!(filed_card["card_id"], styled_card_id);
    assert_eq!(filed_card["home_tree_id"], home_id);
    assert_eq!(filing_tree["homes"][home_id], home);
    assert!(filing_tree.get("styles").is_none());

    let resolved = gui.get("/api/resolve?ats=Book2024/1,Absent/1");
    assert!(resolved["archive_revision"].is_u64());
    assert_eq!(resolved["archive_revision"], filing_tree["archive_revision"]);
    assert_eq!(resolved["resolved"]["Book2024/1"]["card_id"], single["card_id"]);
    assert_eq!(resolved["resolved"].get("Absent/1"), Some(&Value::Null));

    let card_with_places = gui.get("/api/card?at=Book2024/1&places=1");
    let card_id = single["card_id"].as_str().unwrap();
    let by_id = gui.get(&format!("/api/card?at={card_id}"));
    assert_eq!(by_id["address"], "Book2024/1");
    assert_eq!(by_id["card_id"], card_id);
    assert_eq!(by_id["style_ids"], expected);
    let by_id_with_places = gui.get(&format!("/api/card?at={card_id}&places=1"));
    assert_eq!(by_id_with_places["places"], card_with_places["places"]);
    let map_places = gui.get("/api/places?ats=Book2024/1,Book2024/2");
    assert_eq!(map_places["styles"], tree_payload["styles"]);
    let raw_places = serde_json::to_string(&map_places).unwrap();
    for svg in svg_values {
        assert_eq!(raw_places.matches(svg.as_str()).count(), 1, "{svg}");
    }
    assert!(single["home_hue"].is_u64());
    for (rows, count) in [
        (&card_with_places["places"], 3),
        (&map_places["places"]["Book2024/1"], 3),
        (&map_places["places"]["Book2024/2"], 2),
    ] {
        let places = rows.as_array().unwrap();
        assert_eq!(places.len(), count);
        for place in places {
            assert_eq!(place["home_tree_id"], single["home_tree_id"]);
            assert_eq!(place["home_tree_key"], "Book2024");
            assert_eq!(place["home_role"], "literature");
            assert_eq!(place["home_hue"], single["home_hue"]);
            assert_eq!(place["style_ids"], expected);
            assert_eq!(place["tree_style_id"], s_tree);
        }
    }

    mcp.ok("set_tree_style", json!({"tree": "~1", "style_id": s_card}));
    let styled_host = mcp.ok("get_connection_tree", json!({"tree": "~1", "limit": 1}));
    assert_eq!(styled_host["tree_style_id"], s_card);
    assert!(styled_host.get("tree_style").is_none());
    assert_eq!(styled_host["styles"], json!({
        (s_card.as_str()): tree_payload["styles"][&s_card],
    }));
    let card_places = mcp.ok("list_coordinates", json!({"at": "Book2024/1"}));
    assert_eq!(card_places["styles"], tree_payload["styles"]);
    for station in card_places["coordinates"].as_array().unwrap() {
        assert_eq!(station["style_ids"], expected);
        assert_eq!(station["tree_style_id"], s_tree);
    }
}

#[test]
fn gui_card_read_and_style_add_prefer_uuid_over_a_matching_citation_key() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));

    // A citation key may start with a letter, so find a UUID with that prefix.
    let mut parent = "0/0".to_string();
    let (address, card_id) = (1..=64).find_map(|index| {
        mcp.ok("create_successor", json!({"at": parent, "title": "Topic Card", "body": "Claim."}));
        parent = format!("0/{index}");
        let card = mcp.ok("get_card", json!({"at": parent}));
        let card_id = card["card_id"].as_str().unwrap();
        matches!(card_id.chars().next(), Some('a'..='f'))
            .then(|| (parent.clone(), card_id.to_string()))
    }).expect("a Card UUID starting with a hex letter");
    mcp.ok("create_literature", json!({
        "bibtex": format!("@book{{{card_id}, title={{Collision}}, author={{A}}, year={{2024}}}}"),
    }));

    let topic_style = mcp.ok("create_card_style", json!({"name": "Topic Surface", "fill": "#dbeafe"}));
    let root_style = mcp.ok("create_card_style", json!({"name": "Literature Surface", "fill": "#f7d6dc"}));
    let seal = mcp.ok("create_card_style", json!({"name": "Seal", "svg": SEAL_SVG}));
    let topic_style_id = style_id(&topic_style);
    let root_style_id = style_id(&root_style);
    let seal_id = style_id(&seal);
    mcp.ok("add_card_style", json!({"at": address, "style_id": topic_style_id}));

    let gui = Gui::connect(scratch.cmd());
    let root = gui.get(&format!("/api/tree?id={card_id}"));
    let root_card = root["cards"].as_array().unwrap().iter()
        .find(|card| card["address"] == card_id.as_str()).unwrap();
    let root_id = root_card["card_id"].as_str().unwrap();
    assert_ne!(root_id, card_id.as_str());
    mcp.ok("add_card_style", json!({"at": root_id, "style_id": root_style_id}));
    let root_url = format!("/api/card?at={root_id}&places=1");
    assert_eq!(gui.get(&root_url)["style_ids"], json!([root_style_id]));

    let by_id = gui.get(&format!("/api/card?at={card_id}"));
    assert_eq!(by_id["address"], address);
    assert_eq!(by_id["card_id"], card_id);
    assert_eq!(by_id["style_ids"], json!([topic_style_id]));

    let added = gui.post("/api/card/styles/add", &json!({"at": card_id, "style_id": seal_id}));
    assert_eq!(added["changed"], true);
    assert_eq!(added["address"], address);
    assert_eq!(added["card_id"], card_id);
    let expected = sorted_ids([topic_style_id, seal_id]);
    assert_eq!(added["style_ids"], expected);
    assert_eq!(gui.get(&format!("/api/card?at={address}&places=1"))["style_ids"], expected);
    assert_eq!(gui.get(&root_url)["style_ids"], json!([root_style_id]));

    let plan = mcp.ok("delete_card", json!({"at": address}));
    assert_eq!(plan["applied"], false);
    let deleted = mcp.ok("delete_card", json!({
        "at": address, "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
    }));
    assert_eq!(deleted["applied"], true);
    let conn = Connection::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    assert_card_retired(&conn, &card_id);

    for places in ["", "&places=1"] {
        let (status, body) = gui.get_with(&format!("/api/card?at={card_id}{places}"));
        assert_eq!(status, 400, "{body}");
        assert_eq!(body["error"], format!("card `{card_id}` does not exist"));
    }
    let (status, body) = gui.post_with(
        "/api/card/styles/add",
        &json!({"at": card_id, "style_id": seal_id}),
    );
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"], format!("`{card_id}` does not name a live Card"));
    assert_eq!(gui.get(&format!("/api/card?at={root_id}"))["style_ids"], json!([root_style_id]));
}

#[test]
fn m1_style_and_spread_writes_report_stamps_and_expose_bindings_snapshot() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Claim."}));

    let gui = Gui::connect(scratch.cmd());
    let ov0 = gui.get("/api/overview");
    let rev0 = ov0["revision"].as_u64().expect("overview revision");
    let content0 = ov0["content_revision"].as_u64().expect("overview content_revision");
    let app0 = ov0["appearance_writes"].as_u64().expect("overview appearance_writes");
    let spread0 = ov0["spread_writes"].as_u64().expect("overview spread_writes");
    let reset0 = ov0["reset_gen"].as_u64().expect("overview reset_gen");
    assert_eq!(content0, rev0 - app0);
    assert_eq!(app0, 0);
    assert_eq!(spread0, 0);
    assert_eq!(reset0, 0);

    let created = gui.post(
        "/api/styles/create",
        &json!({
            "workspace": "agent",
            "name": "Star",
            "svg": ICON_SVG
        }),
    );
    let star_id = style_id(&created).to_string();
    assert_eq!(created["archive_revision"].as_u64(), Some(rev0 + 1));
    assert_eq!(created["content_revision"].as_u64(), Some(content0));
    assert_eq!(created["appearance_writes"].as_u64(), Some(1));

    let added = gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": star_id}));
    let card_id = added["card_id"].as_str().expect("card_id").to_string();
    assert_eq!(added["changed"], true);
    assert_eq!(added["archive_revision"].as_u64(), Some(rev0 + 2));
    assert_eq!(added["content_revision"].as_u64(), Some(content0));
    assert_eq!(added["appearance_writes"].as_u64(), Some(2));

    // No-op add keeps all counters unchanged.
    let dup = gui.post("/api/card/styles/add", &json!({"at": "0/1", "style_id": star_id}));
    assert_eq!(dup["changed"], false);
    assert_eq!(dup["archive_revision"].as_u64(), Some(rev0 + 2));
    assert_eq!(dup["content_revision"].as_u64(), Some(content0));
    assert_eq!(dup["appearance_writes"].as_u64(), Some(2));

    let tree_styled = gui.post("/api/tree/style", &json!({"tree": "0", "style_id": star_id}));
    let tree_id = tree_styled["tree_id"].as_str().expect("tree_id").to_string();
    assert_eq!(tree_styled["changed"], true);
    assert_eq!(tree_styled["archive_revision"].as_u64(), Some(rev0 + 3));
    assert_eq!(tree_styled["content_revision"].as_u64(), Some(content0));
    assert_eq!(tree_styled["appearance_writes"].as_u64(), Some(3));

    // Compact sparse bindings snapshot via GET /api/styles?bindings=1.
    let bindings = gui.get("/api/styles?bindings=1");
    assert_eq!(bindings["archive_revision"].as_u64(), Some(rev0 + 3));
    assert_eq!(bindings["content_revision"].as_u64(), Some(content0));
    assert_eq!(bindings["appearance_writes"].as_u64(), Some(3));
    assert_eq!(bindings["styles"][&star_id]["name"], "Star");
    assert_eq!(bindings["card_styles"][&card_id], json!([star_id]));
    assert_eq!(bindings["tree_styles"][&tree_id], json!(star_id));

    // /api/card and /api/tree carry content_revision.
    let card = gui.get("/api/card?at=0/1&places=1");
    assert_eq!(card["content_revision"].as_u64(), Some(content0));
    let tree = gui.get("/api/tree?id=0");
    assert_eq!(tree["content_revision"].as_u64(), Some(content0));

    // Saving a Spread advances spread_writes only (revision, content_revision, appearance_writes stay fixed).
    let base = gui.get("/api/spreads");
    let doc = json!({
        "current": "s1",
        "spreads": [{"id": "s1", "name": "Desk", "cards": [{"at": "0/1", "x": 10, "y": 20}]}]
    });
    let saved = gui.post("/api/spreads", &json!({"base": base, "doc": doc}));
    assert_eq!(saved["current"], "s1");

    let ov1 = gui.get("/api/overview");
    assert_eq!(ov1["revision"].as_u64(), Some(rev0 + 3));
    assert_eq!(ov1["content_revision"].as_u64(), Some(content0));
    assert_eq!(ov1["appearance_writes"].as_u64(), Some(3));
    assert_eq!(ov1["spread_writes"].as_u64(), Some(1));
    assert_eq!(ov1["reset_gen"].as_u64(), Some(0));

    // Identical Spread retry does not advance spread_writes.
    let _retry = gui.post("/api/spreads", &json!({"base": base, "doc": doc}));
    let ov2 = gui.get("/api/overview");
    assert_eq!(ov2["spread_writes"].as_u64(), Some(1));
}
