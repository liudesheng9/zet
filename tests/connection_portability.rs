//! Dump and portable export of the coordinate storage (docs/multi-tree-coordinates-proposal.md §8.4,
//! Phase 1 exit gate "`zt dp` round-trip verified"): `zt dp` carries a versioned
//! `coordinates.json` with every identity, handle, tree, station, connection and retired station
//! from the same read; a scratch archive rebuilt from the dump resolves the old `place:<uuid>`
//! bookmark, the promoted `[[~1#1]]` handle and every `connection_id`. `zt export ~n` packages one
//! Connection tree in placement order with its connections.

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use gui_client::Gui;
use mcp_client::ScratchBox;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;

const COORDINATE_DUMP_VERSION: u64 = 3;
const COORDINATE_SCHEMA_VERSION: &str = "6";
const WRITER_EPOCH: i64 = 6;

struct Dump {
    mapping: BTreeMap<String, String>,
    manifest: Value,
    coordinates: Value,
    files: BTreeMap<String, String>,
}

fn dump(scratch: &ScratchBox) -> Dump {
    scratch.cmd().arg("dp").write_stdin("1\n").assert().success();
    let folder = scratch.archive_root.join("dump");
    let path = fs::read_dir(&folder)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "zip"))
        .expect("a ZIP dump");
    let mut archive = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let mut out = Dump { mapping: BTreeMap::new(), manifest: Value::Null, coordinates: Value::Null, files: BTreeMap::new() };
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_string();
        let Some((_, relative)) = name.split_once('/') else { continue };
        let relative = relative.to_string();
        let mut body = String::new();
        if entry.read_to_string(&mut body).is_err() {
            continue;
        }
        match relative.as_str() {
            "mapping.json" => out.mapping = serde_json::from_str(&body).unwrap(),
            "archive.json" => out.manifest = serde_json::from_str(&body).unwrap(),
            "coordinates.json" => out.coordinates = serde_json::from_str(&body).unwrap(),
            "locks.json" => {}
            _ => {
                out.files.insert(relative, body);
            }
        }
    }
    out
}

fn strip_front_matter(markdown: &str) -> &str {
    if let Some(rest) = markdown.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---\n")
    {
        return &rest[end + 5..];
    }
    markdown
}

/// The test's loader (the product has no restore command): rebuild the Cards, then the coordinate
/// storage with its original identities from the dump, using the current archive schema.
fn install(target: &ScratchBox, source: &ScratchBox, dump: &Dump) {
    target.cmd().arg("down").assert().success();
    let conn = writer::open(target.archive_root.join("zt.sqlite3")).unwrap();
    writer::strip_coordinates(&conn);
    let tx = conn.unchecked_transaction().unwrap();
    let workspaces = dump.manifest["workspaces"].as_object().unwrap();
    let types = dump.manifest["types"].as_object().unwrap();
    let mut addresses: Vec<&String> = dump.mapping.keys().collect();
    addresses.reverse();
    for address in addresses {
        let markdown = &dump.files[&dump.mapping[address]];
        let workspace = workspaces[address].as_str().unwrap();
        let card_type = types.get(address).and_then(Value::as_str).unwrap_or("idea");
        let (location, citation_key, is_lit, bibtex, text) = match dump.files.get(&format!("{address}.bib")) {
            Some(bibtex) => (None, Some(address.as_str()), 1, Some(bibtex.as_str()), strip_front_matter(markdown)),
            None => (Some(address.as_str()), None, 0, None, markdown.as_str()),
        };
        let is_topic = is_lit == 0 && address.ends_with("/0");
        tx.execute(
            "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type],
        )
        .unwrap();
    }
    tx.execute("UPDATE metadata SET value = ?1 WHERE key = 'next_topic_id'", [dump.manifest["next_topic_id"].to_string()]).unwrap();
    // Copy the current DDL, including the composite Card Style key and the style indexes.
    let source_db = writer::open(source.archive_root.join("zt.sqlite3")).unwrap();
    let copy_table = |table: &str| {
        let sql: String = source_db
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        tx.execute_batch(&sql).unwrap();
        let mut stmt = source_db
            .prepare(
                "SELECT sql FROM sqlite_master
                 WHERE type = 'index' AND tbl_name = ?1 AND sql IS NOT NULL",
            )
            .unwrap();
        for sql in stmt.query_map([table], |row| row.get::<_, String>(0)).unwrap() {
            tx.execute_batch(&sql.unwrap()).unwrap();
        }
    };
    for table in ["trees", "card_identity", "card_handles", "coordinates", "coordinate_edges", "retired_coordinates"] {
        copy_table(table);
    }
    for name in ["trees_attachment_insert", "trees_attachment_update"] {
        let sql: String = source_db.query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'trigger' AND name = ?1",
            [name],
            |row| row.get(0),
        ).unwrap();
        tx.execute_batch(&sql).unwrap();
    }
    let c = &dump.coordinates;
    assert_eq!(c["version"], COORDINATE_DUMP_VERSION);
    let insert_all = |table: &str, rows: &Value| {
        for row in rows.as_array().unwrap() {
            let map = row.as_object().unwrap();
            let columns: Vec<&String> = map.keys().collect();
            let sql = format!(
                "INSERT INTO {table}({}) VALUES({})",
                columns.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", "),
                (1..=columns.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
            );
            let values: Vec<rusqlite::types::Value> = columns
                .iter()
                .map(|c| match &map[*c] {
                    Value::Null => rusqlite::types::Value::Null,
                    Value::Number(n) => rusqlite::types::Value::Integer(n.as_i64().unwrap()),
                    Value::String(s) => rusqlite::types::Value::Text(s.clone()),
                    other => panic!("unexpected {other}"),
                })
                .collect();
            tx.execute(&sql, rusqlite::params_from_iter(values)).unwrap();
        }
    };
    for i in c["card_identity"].as_array().unwrap() {
        let live = i["status"] == "live";
        let row: Option<i64> = if live {
            Some(tx.query_row("SELECT row_id FROM cards WHERE location = ?1 OR citation_key = ?1", [i["last_address"].as_str().unwrap()], |r| r.get(0)).unwrap())
        } else {
            None
        };
        tx.execute(
            "INSERT INTO card_identity(card_id, card_row, owner_workspace, status, filing_coord_id, last_address, last_title, retired_at_rev) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                i["card_id"].as_str(),
                row,
                i["owner_workspace"].as_str(),
                i["status"].as_str(),
                i["filing_coord_id"].as_str(),
                i["last_address"].as_str(),
                i["last_title"].as_str(),
                i["retired_at_rev"].as_i64()
            ],
        )
        .unwrap();
    }
    // Replay the emitted order with attachment validation active.
    insert_all("trees", &c["trees"]);
    insert_all("card_handles", &c["card_handles"]);
    insert_all("coordinates", &c["coordinates"]);
    insert_all("coordinate_edges", &c["coordinate_edges"]);
    insert_all("retired_coordinates", &c["retired_coordinates"]);
    for (table, key) in [
        ("card_styles", "styles"),
        ("card_style_assignments", "card_styles"),
        ("tree_style_assignments", "tree_styles"),
    ] {
        copy_table(table);
        insert_all(table, &c["appearance"][key]);
    }
    tx.execute(
        "INSERT INTO metadata(key, value) VALUES('coordinates_schema_version', ?1)",
        [COORDINATE_SCHEMA_VERSION],
    ).unwrap();
    tx.execute("INSERT INTO metadata(key, value) VALUES('next_connection_id', ?1)", [c["next_connection_id"].as_str().unwrap()]).unwrap();
    // Rebuilding the chart index during startup writes metadata with the archive's fence in place.
    tx.execute_batch(&format!(
        "DELETE FROM metadata WHERE key = 'chart_index_version';
         CREATE TRIGGER writer_epoch_metadata_insert BEFORE INSERT ON metadata
         WHEN zt_writer_epoch() IS NOT {WRITER_EPOCH}
         BEGIN SELECT RAISE(ABORT, 'zt: this archive needs a newer zt writer'); END;",
    )).unwrap();
    tx.commit().unwrap();
    drop(conn);
    target.cmd().arg("up").assert().success();
    let db = writer::open(target.archive_root.join("zt.sqlite3")).unwrap();
    let generation: String = db.query_row(
        "SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(generation, COORDINATE_SCHEMA_VERSION);
    drop(db);
    target.cmd().arg("reindex").assert().success();
}

/// §8.4 Dump: the round trip keeps every identity, handle, station, connection and bookmark.
#[test]
fn a_dump_rebuilds_an_archive_where_handles_bookmarks_and_connections_resolve() {
    let source = ScratchBox::up();
    let mut mcp = source.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Hart1995, title={Firms}}"}));
    mcp.ok("create_topic", json!({"title": "Home topic", "body": "topic"}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "first"}));
    mcp.ok("create_connection_tree", json!({"title": "Portable map", "purpose": "literature-group"}));
    let attached: Vec<_> = ["Hart1995", "0", "~1"].into_iter().map(|parent| {
        mcp.ok("create_connection_tree", json!({"title": "Attached map", "attached_to": parent}))
    }).collect();
    let hart = mcp.ok("place_card", json!({"host": "~1", "parent_coord": "~1/0", "target_at": "Hart1995", "gloss": "The book."}));
    let native = mcp.ok("create_connection_card", json!({"tree": "~1", "parent_coord": "~1/1", "title": "要提升的论断", "body": "论断。"}));
    let stay = mcp.ok("create_connection_card", json!({"tree": "~1", "parent_coord": "~1/2", "title": "留在树里的卡", "body": format!("见 [[~1#1]] 与 [[Hart1995]]。")}));
    let edge = mcp.ok("connect_placements", json!({"tree": "~1", "from_placement_id": native["placement_id"], "to_placement_id": hart["placement_id"], "direction": "directed", "relation_label": "extends"}));
    let plan = mcp.ok("promote_card", json!({"at": "~1#1", "to": "0/2"}));
    mcp.ok("promote_card", json!({"at": "~1#1", "to": "0/2", "confirm": plan["confirm"], "plan_hash": plan["plan_hash"], "expected_revision": plan["expected_revision"]}));
    let gui = Gui::connect(source.cmd());
    let bookmark = format!("place:{}", hart["placement_id"].as_str().unwrap());
    gui.post("/api/create", &json!({"kind": "topic", "workspace": "human", "text": format!("# Human\n\nCites [[~1#1]] and bookmarks [the book's station]({bookmark}).\n")}));
    let style = mcp.ok("create_card_style", json!({"name": "Marked", "fill": "#aabbcc"}));
    let style_id = style["style"]["style_id"].as_str().unwrap();
    let icon = mcp.ok(
        "create_card_style",
        json!({
            "name": "PureIcon",
            "svg": r#"<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="4"/></svg>"#,
        }),
    );
    let icon_id = icon["style"]["style_id"].as_str().unwrap();
    let unused = mcp.ok("create_card_style", json!({"name": "Unused", "edge": "#315780"}));
    mcp.ok("add_card_style", json!({"at": "Hart1995", "style_id": style_id}));
    mcp.ok("add_card_style", json!({"at": "Hart1995", "style_id": icon_id}));
    mcp.ok("set_tree_style", json!({"tree": "Hart1995", "style_id": style_id}));
    mcp.ok("set_tree_style", json!({"tree": "~1", "style_id": style_id}));
    let before = mcp.ok("get_connection_tree", json!({"tree": "~1"}));
    drop(mcp);

    let mut style_ids = [style_id, icon_id];
    style_ids.sort_unstable();
    let d = dump(&source);
    let c = &d.coordinates;
    assert_eq!(c["version"], COORDINATE_DUMP_VERSION, "{c}");
    assert_eq!(c["appearance"]["styles"].as_array().unwrap().len(), 3);
    let hart = c["card_identity"].as_array().unwrap().iter()
        .find(|identity| identity["last_address"] == "Hart1995").unwrap();
    let assignments = c["appearance"]["card_styles"].as_array().unwrap();
    assert!(assignments.iter().all(|assignment| assignment["card_id"] == hart["card_id"]));
    let mut dumped_style_ids: Vec<_> = assignments.iter()
        .map(|assignment| assignment["style_id"].as_str().unwrap()).collect();
    dumped_style_ids.sort_unstable();
    assert_eq!(dumped_style_ids.as_slice(), style_ids.as_slice());
    let tree_assignments = c["appearance"]["tree_styles"].as_array().unwrap();
    assert_eq!(tree_assignments.len(), 2);
    assert!(tree_assignments.iter().all(|assignment| assignment["style_id"] == style_id));
    assert_eq!(c["card_handles"].as_array().unwrap().len(), 3 + attached.len(), "{c}");
    assert_eq!(c["coordinate_edges"][0]["connection_id"], edge["connection_id"]);
    assert!(d.mapping.contains_key("0/2") && d.mapping.contains_key("~1#2") && d.mapping.contains_key("~1"), "{:?}", d.mapping.keys());

    let target = ScratchBox::up();
    install(&target, &source, &d);
    let mut mcp = target.mcp(&[]);
    for original in attached {
        let replayed = mcp.ok("get_tree_coordinates", json!({"tree": original["tree"]}));
        for field in ["tree_id", "attached_tree_id", "attached_to", "subtree_num"] {
            assert_eq!(replayed[field], original[field], "{}: {field}", original["tree"]);
        }
    }
    assert_eq!(mcp.ok("get_card", json!({"at": "~1#1"}))["address"], "0/2", "the promoted handle resolves");
    let mounted = mcp.ok("get_card", json!({"at": &bookmark}));
    assert_eq!(mounted["address"], "Hart1995", "the bookmark resolves");
    assert_eq!(mounted["style_ids"], json!(style_ids));
    assert_eq!(mounted["tree_style_id"], style_id);
    assert_eq!(
        mounted["styles"],
        json!({ (style_id): style["style"], (icon_id): icon["style"] }),
    );
    let after = mcp.ok("get_connection_tree", json!({"tree": "~1"}));
    assert_eq!(after["tree_style_id"], style_id);
    let listed = mcp.ok("list_card_styles", json!({}));
    let unused_id = unused["style"]["style_id"].as_str().unwrap();
    for (id, card_count, tree_count) in [(style_id, 1, 2), (icon_id, 1, 0), (unused_id, 0, 0)] {
        let entry = listed["styles"].as_array().unwrap().iter()
            .find(|style| style["style_id"] == id).expect("style in reconstructed library");
        assert_eq!(entry["card_count"], card_count, "{entry}");
        assert_eq!(entry["tree_count"], tree_count, "{entry}");
    }
    let ids = |v: &Value| -> Vec<(String, String)> {
        v["placements"].as_array().unwrap().iter().map(|p| (p["placement_id"].as_str().unwrap().to_string(), p["coord"].as_str().unwrap().to_string())).collect()
    };
    assert_eq!(ids(&after), ids(&before));
    assert_eq!(after["connections"][0]["connection_id"], edge["connection_id"]);
    assert_eq!(after["connections"][0]["relation_label"], "extends");
    assert_eq!(after["purpose"], "literature-group");
    assert_eq!(mcp.ok("get_card", json!({"at": stay["handle"]}))["title"], "留在树里的卡");
    let out = target.cmd().args(["status", "--check-links"]).output().unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["ok"], true, "{report}");
    // The never-reused allocator travels too.
    assert_eq!(mcp.ok("create_connection_tree", json!({"title": "Next"}))["tree"], "~2");
}

/// §8.4 Portable export: `zt export ~1` packages the tree in placement order, one copy per included
/// Card, the tree connections by package-local endpoints, and distinguishes Missing mounts.
#[test]
fn a_connection_tree_exports_in_placement_order_with_its_connections() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Gone2020, title={Gone}}"}));
    mcp.ok("create_successor", json!({"at": "Gone2020", "title": "将被删除", "body": "内容。\n\n来源：[[Gone2020]] §1"}));
    mcp.ok("create_literature", json!({"bibtex": "@book{Kept2020, title={Kept}}"}));
    mcp.ok("create_connection_tree", json!({"title": "Export me"}));
    let a = mcp.ok("place_card", json!({"host": "~1", "parent_coord": "~1/0", "target_at": "Kept2020"}));
    let b = mcp.ok("place_card", json!({"host": "~1", "parent_coord": "~1/1", "target_at": "Gone2020/1"}));
    mcp.ok("create_connection_card", json!({"tree": "~1", "parent_coord": "~1/2", "title": "本地卡", "body": "见 [[Kept2020]]。"}));
    mcp.ok("connect_placements", json!({"tree": "~1", "from_placement_id": b["placement_id"], "to_placement_id": a["placement_id"], "direction": "directed", "relation_label": "uses"}));
    let plan = mcp.ok("delete_card", json!({"at": "Gone2020/1"}));
    mcp.ok("delete_card", json!({"at": "Gone2020/1", "confirm": plan["confirm"]}));
    let marked = mcp.ok("create_card_style", json!({"name": "Exported", "fill": "#aabbcc"}));
    let marked_id = marked["style"]["style_id"].as_str().unwrap();
    let excluded = mcp.ok("create_card_style", json!({"name": "Outside", "edge": "#315780"}));
    let excluded_id = excluded["style"]["style_id"].as_str().unwrap();
    mcp.ok("add_card_style", json!({"at": "Kept2020", "style_id": marked_id}));
    mcp.ok("set_tree_style", json!({"tree": "Kept2020", "style_id": marked_id}));
    mcp.ok("set_tree_style", json!({"tree": "Gone2020", "style_id": excluded_id}));
    let out_dir = scratch.archive_root.join("exported");
    let out = scratch.cmd().args(["export", "~1", "--out"]).arg(&out_dir).output().expect("export");
    assert!(out.status.success(), "{} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let data_file = fs::read_dir(&out_dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json") || p.to_string_lossy().ends_with(".data.js")).expect("export data");
    let text = fs::read_to_string(&data_file).unwrap();
    let json_start = text.find('{').unwrap();
    let json_end = text.rfind('}').unwrap();
    let data: Value = serde_json::from_str(&text[json_start..=json_end]).expect("export JSON");
    let tree = &data["connection_tree"];
    assert_eq!(tree["handle"], "~1", "{data}");
    let stations = tree["stations"].as_array().unwrap();
    let coords: Vec<&str> = stations.iter().map(|s| s["coord"].as_str().unwrap()).collect();
    assert_eq!(coords, vec!["~1/0", "~1/1", "~1/2", "~1/3"]);
    assert_eq!(stations[2]["state"], "missing", "{data}");
    assert_eq!(stations[1]["state"], "in-package");
    assert_eq!(stations[1]["home_tree_key"], "Kept2020");
    assert_eq!(stations[1]["home_role"], "literature");
    assert_eq!(stations[1]["style_ids"], json!([marked_id]));
    assert!(stations[2].get("style_ids").is_none());
    let mounted = data["cards"].as_array().unwrap().iter()
        .find(|card| card["address"] == "Kept2020").unwrap();
    assert_eq!(mounted["home_tree_key"], "Kept2020");
    assert_eq!(mounted["home_role"], "literature");
    assert_eq!(mounted["style_ids"], json!([marked_id]));
    let appearance = &data["appearance"];
    assert_eq!(appearance["version"], 2);
    assert_eq!(appearance["card_styles"]["Kept2020"], json!([marked_id]));
    assert_eq!(appearance["tree_styles"]["Kept2020"], marked_id);
    assert_eq!(appearance["tree_hues"]["~1"], 36);
    assert!(appearance["tree_hues"]["Kept2020"].is_number());
    assert!(appearance["tree_hues"].get("Gone2020").is_none());
    assert!(appearance["styles"].get(excluded_id).is_none());
    let conn = &tree["connections"][0];
    assert_eq!(conn["from"], stations[2]["station"]);
    assert_eq!(conn["state"], "in-package local assertion");
    assert!(!text.contains(scratch.archive_root.to_string_lossy().as_ref()), "no local path leaks");
    assert!(!text.contains("row_id"), "no row identity leaks");
}
