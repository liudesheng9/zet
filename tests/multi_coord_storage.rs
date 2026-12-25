//! Coordinate generation and writer fencing, the commit-enforced Filing Coordinate floor,
//! and sparse Side slot preservation (docs/multi-coordinate-cards-proposal.md §§3, 5, 11).

#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use mcp_client::ScratchBox;
use rusqlite::{Connection, functions::FunctionFlags};
use serde_json::json;

fn register_epoch(conn: &Connection, epoch: i64) {
    conn.create_scalar_function("zt_writer_epoch", 0, FunctionFlags::SQLITE_UTF8, move |_| Ok(epoch))
        .expect("register writer epoch");
}

#[test]
fn fresh_archive_installs_schema_v6_epoch_6_and_enforces_filing_floor_at_commit() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);

    // Create a Topic tree and a Literature tree through public interfaces.
    let topic = mcp.ok("create_topic", json!({"title": "Foundations", "body": "Root claim."}));
    let topic_root = topic["address"].as_str().expect("topic address").to_string();
    let t1 = mcp.ok("create_successor", json!({"at": &topic_root, "title": "First", "body": "Body."}));
    let t1_addr = t1["address"].as_str().expect("t1 address").to_string();
    let lit = mcp.ok(
        "create_literature",
        json!({
            "bibtex": "@article{Smith2024,\n  author={Smith},\n  title={Paper},\n  year={2024}\n}",
            "title": "Smith 2024",
            "body": "Summary."
        }),
    );
    assert_eq!(lit["address"], "Smith2024");

    // Verify generation 6 metadata, tables, and writer epoch 6.
    let db_path = scratch.archive_root.join("zt.sqlite3");
    let conn = writer::open(&db_path).expect("open db");
    conn.pragma_update(None, "foreign_keys", "ON").expect("fk on");
    let version: String = conn
        .query_row("SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0))
        .expect("schema version");
    assert_eq!(version, "6", "fresh archive must install coordinates_schema_version = 6");

    // Both Topic and Literature trees exist in unified `trees` and `coordinates`.
    let tree_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM trees", [], |r| r.get(0))
        .expect("trees count");
    assert_eq!(tree_count, 2);

    let (card_id, filing_coord_id, owner_ws): (String, String, String) = conn
        .query_row(
            "SELECT card_id, filing_coord_id, owner_workspace FROM card_identity WHERE last_address = ?1 AND status = 'live'",
            [&t1_addr],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("live identity with filing_coord_id");
    assert!(!card_id.is_empty());
    assert!(!filing_coord_id.is_empty());
    assert_eq!(owner_ws, "agent");

    // Commit-enforced >= 1 floor: deleting a Card's only Coordinate MUST fail at COMMIT.
    conn.execute_batch("BEGIN IMMEDIATE;").expect("begin");
    conn.execute("DELETE FROM coordinates WHERE coord_id = ?1", [&filing_coord_id])
        .expect("deferred fk allows statement");
    let commit_err = conn.execute_batch("COMMIT;");
    assert!(commit_err.is_err(), "COMMIT must fail when a live Card has 0 Coordinates");
    let _ = conn.execute_batch("ROLLBACK;");
    drop(conn);

    // Epoch-2 through epoch-5 writers are refused on both metadata and Card Styles.
    for epoch in 2..=5 {
        let old = Connection::open(&db_path).expect("open old writer");
        register_epoch(&old, epoch);
        for sql in [
            "UPDATE metadata SET value = '2' WHERE key = 'coordinates_schema_version'",
            "INSERT INTO card_styles (style_id, workspace, name, fill) VALUES ('old', 'agent', 'Old', '#112233')",
        ] {
            let error = old.execute(sql, []).expect_err("epoch-6 fence must refuse old writers");
            assert!(
                error.to_string().contains("this archive needs a newer zt writer"),
                "writer epoch {epoch}, statement {sql}: {error}"
            );
        }
    }

    let status = scratch
        .cmd()
        .args(["status", "--check-coords"])
        .output()
        .expect("zt status --check-coords");
    assert!(
        status.status.success(),
        "status --check-coords failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let stdout = String::from_utf8_lossy(&status.stdout);
    assert!(stdout.contains("coordinates: ok"), "expected coordinates: ok, got:\n{stdout}");

    // Unknown future schema version ('7') is refused without modifying the database.
    drop(mcp);
    scratch.cmd().arg("down").assert().success();
    let conn = writer::open(&db_path).expect("open db");
    conn.execute("UPDATE metadata SET value = '7' WHERE key = 'coordinates_schema_version'", [])
        .expect("set future version");
    drop(conn);
    let refused = scratch.cmd().arg("up").output().expect("zt up on v7");
    assert!(!refused.status.success(), "future schema version 7 must be refused on startup");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("unsupported coordinate storage generation 7"), "{stderr}");
    let conn = writer::open(&db_path).expect("reopen db");
    let version: String = conn
        .query_row("SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0))
        .expect("schema version after refusal");
    assert_eq!(version, "7");
}

#[test]
fn current_binary_refuses_legacy_v1_generation_and_preserves_sparse_side_slots() {
    let scratch = ScratchBox::up();
    let db = scratch.archive_root.join("zt.sqlite3");
    let mut mcp = scratch.mcp(&[]);

    // Build sparse 0/1|a and 0/1|c (gap at |b preserved by broken link).
    let _ = mcp.ok("create_topic", json!({"title": "Sparse Topic", "body": "Root."}));
    let _ = mcp.ok("create_successor", json!({"at": "0/0", "title": "First", "body": "Body."}));
    let _ = mcp.ok("create_successor", json!({"at": "0/1", "kind": "side", "title": "Side A", "body": "A."}));
    let _ = mcp.ok("create_successor", json!({"at": "0/1", "kind": "side", "title": "Side B", "body": "B."}));
    let _ = mcp.ok("create_successor", json!({"at": "0/1", "kind": "side", "title": "Side C", "body": "C."}));
    let _ = mcp.ok(
        "create_literature",
        json!({
            "bibtex": "@article{LitA,\n  author={Author},\n  title={Book A},\n  year={2020}\n}",
            "title": "LitA",
            "body": "Book."
        }),
    );
    let _ = mcp.ok("create_successor", json!({"at": "LitA", "title": "Note 1", "body": "See [[0/1|b]]."}));
    let plan = mcp.ok("delete_card", json!({"at": "0/1|b"}));
    let _ = mcp.ok(
        "delete_card",
        json!({
            "at": "0/1|b",
            "confirm": plan["confirm"],
            "plan_hash": plan["plan_hash"],
        }),
    );

    // Verify sparse slot 3 (0/1|c) is preserved in `coordinates` without compaction.
    let conn = writer::open(&db).expect("open db");
    let slot_c: i64 = conn
        .query_row(
            "SELECT co.slot FROM coordinates co JOIN card_identity i ON i.filing_coord_id = co.coord_id WHERE i.last_address = '0/1|c'",
            [],
            |r| r.get(0),
        )
        .expect("slot of 0/1|c");
    assert_eq!(slot_c, 3, "sparse slot of 0/1|c MUST remain 3 (never compacted)");
    drop(conn);

    // Stop the service and verify startup refuses generation '1' without mutating the DB.
    drop(mcp);
    scratch.cmd().arg("down").assert().success();
    {
        let conn = writer::open(&db).expect("open db");
        conn.execute("UPDATE metadata SET value = '1' WHERE key = 'coordinates_schema_version'", [])
            .expect("mark v1");
    }
    let refused = scratch.cmd().arg("up").output().expect("zt up on v1");
    assert!(
        !refused.status.success(),
        "the current binary must refuse legacy generation 1"
    );
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("unsupported coordinate storage generation 1"),
        "expected clear generation-1 refusal, got: {stderr}"
    );
    let conn = writer::open(&db).expect("reopen db");
    let ver: String = conn
        .query_row("SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ver, "1", "refused generation-1 DB must remain unmodified");
}

#[test]
fn fenced_v5_archive_migrates_to_v6_with_its_literature_attachment() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Hart1995, title={Firms}}"}));
    let child = mcp.ok("create_connection_tree", json!({"title": "Notes", "attached_to": "Hart1995"}));
    let native = mcp.ok("create_connection_card", json!({
        "tree": "Hart1995~1", "parent_coord": "Hart1995~1/0", "title": "Claim", "body": "Evidence."
    }));
    drop(mcp);
    scratch.cmd().arg("down").assert().success();

    {
        let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
        let mut stmt = conn.prepare(
            "SELECT name, sql FROM sqlite_master WHERE type = 'trigger' AND name GLOB 'writer_epoch_*'",
        ).unwrap();
        let fences: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap().collect::<rusqlite::Result<_>>().unwrap();
        conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
        conn.execute_batch(
            "BEGIN;
             CREATE TEMP TABLE v5_rows AS SELECT tree_id, role, workspace, public_key, display_num,
                 root_card_id, purpose, next_local_seq, created_at, attached_tree_id, subtree_num,
                 next_subtree_seq FROM trees;
             DROP TABLE trees;
             CREATE TABLE trees (
                 tree_id TEXT NOT NULL PRIMARY KEY,
                 role TEXT NOT NULL CHECK(role IN ('literature', 'topic', 'connection')),
                 workspace TEXT NOT NULL CHECK(workspace IN ('human', 'agent')),
                 public_key TEXT NOT NULL UNIQUE,
                 display_num INTEGER,
                 root_card_id TEXT NOT NULL UNIQUE REFERENCES card_identity(card_id) DEFERRABLE INITIALLY DEFERRED,
                 purpose TEXT CHECK(purpose IS NULL OR (length(purpose) BETWEEN 1 AND 32
                     AND instr(purpose, char(10)) = 0 AND instr(purpose, char(13)) = 0)),
                 next_local_seq INTEGER NOT NULL DEFAULT 1 CHECK(next_local_seq >= 1),
                 created_at TEXT NOT NULL,
                 attached_tree_id TEXT REFERENCES trees(tree_id) DEFERRABLE INITIALLY DEFERRED,
                 subtree_num INTEGER,
                 next_subtree_seq INTEGER NOT NULL DEFAULT 1
                     CHECK(typeof(next_subtree_seq) = 'integer' AND next_subtree_seq >= 1),
                 UNIQUE(tree_id, workspace),
                 CHECK((role = 'literature' AND display_num IS NULL AND attached_tree_id IS NULL AND subtree_num IS NULL)
                    OR (role = 'topic' AND display_num IS NOT NULL AND display_num >= 0
                        AND attached_tree_id IS NULL AND subtree_num IS NULL AND next_subtree_seq = 1)
                    OR (role = 'connection' AND attached_tree_id IS NULL AND display_num IS NOT NULL AND display_num >= 1
                        AND subtree_num IS NULL AND next_subtree_seq = 1)
                    OR (role = 'connection' AND attached_tree_id IS NOT NULL AND display_num IS NULL
                        AND subtree_num IS NOT NULL AND typeof(subtree_num) = 'integer' AND subtree_num >= 1
                        AND next_subtree_seq = 1))
             );
             INSERT INTO trees SELECT * FROM v5_rows;
             DROP TABLE v5_rows;
             CREATE UNIQUE INDEX trees_role_num ON trees(role, display_num) WHERE display_num IS NOT NULL;
             CREATE UNIQUE INDEX trees_attached_num ON trees(attached_tree_id, subtree_num) WHERE attached_tree_id IS NOT NULL;",
        ).unwrap();
        for (name, sql) in fences {
            let old_sql = sql.replace("zt_writer_epoch() IS NOT 6", "zt_writer_epoch() IS NOT 5");
            assert_ne!(old_sql, sql, "{name}");
            conn.execute_batch(&format!("DROP TRIGGER IF EXISTS {name}; {old_sql};")).unwrap();
        }
        let mark_v5 = "UPDATE metadata SET value = '5' WHERE key = 'coordinates_schema_version'";
        let refused = conn.execute(mark_v5, []).expect_err("v5 metadata fence must be active");
        assert!(refused.to_string().contains("newer zt writer"), "{refused}");
        register_epoch(&conn, 5);
        assert_eq!(conn.execute(mark_v5, []).unwrap(), 1);
        // Startup rebuilds the chart index under the v5 fence before migrating coordinates.
        assert_eq!(conn.execute("DELETE FROM metadata WHERE key = 'chart_index_version'", []).unwrap(), 1);
        conn.execute_batch("COMMIT;").unwrap();
    }

    scratch.cmd().arg("up").assert().success();
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    let version: String = conn.query_row(
        "SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(version, "6");
    let tree_rev: i64 = conn.query_row(
        "SELECT tree_rev FROM trees WHERE public_key = 'Hart1995~1'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(tree_rev, 0);
    register_epoch(&conn, 5);
    let refused = conn.execute(
        "UPDATE metadata SET value = value WHERE key = 'coordinates_schema_version'", [],
    ).expect_err("migration must install the v6 writer fence");
    assert!(refused.to_string().contains("newer zt writer"), "{refused}");
    drop(conn);

    let mut mcp = scratch.mcp(&[]);
    let migrated = mcp.ok("get_tree_coordinates", json!({"tree": "Hart1995~1"}));
    assert_eq!(migrated["tree_id"], child["tree_id"]);
    assert_eq!(migrated["attached_tree_id"], child["attached_tree_id"]);
    assert_eq!(migrated["subtree_num"], 1);
    assert_eq!(mcp.ok("get_card", json!({"at": "Hart1995~1#1"}))["card_id"], native["card_id"]);
    let next = mcp.ok("create_connection_tree", json!({"title": "More notes", "attached_to": "Hart1995"}));
    assert_eq!(next["tree"], "Hart1995~2");
    scratch.cmd().args(["status", "--check-coords"]).assert().success();
}

#[test]
fn coordinate_check_reports_attachment_ordinal_parent_depth_and_counter_faults() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    for title in ["Zero", "One"] {
        mcp.ok("create_topic", json!({"title": title, "body": "Root."}));
    }
    for parent in ["0", "1", "1", "1"] {
        mcp.ok("create_connection_tree", json!({"title": "Notes", "attached_to": parent}));
    }
    scratch.cmd().args(["status", "--check-coords"]).assert().success();

    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
    // Bypass the SQL backstops to check detection of damage in an existing archive.
    conn.execute_batch(
        "BEGIN;
         DROP TRIGGER trees_attachment_update;
         DROP TRIGGER card_handles_permanent_update;
         UPDATE trees SET public_key = '1~8' WHERE public_key = '1~1';
         UPDATE card_handles SET handle = '1~8' WHERE handle = '1~1';
         UPDATE cards SET location = '1~8' WHERE location = '1~1';
         UPDATE trees SET attached_tree_id = 'missing-parent' WHERE public_key = '1~2';
         UPDATE trees SET attached_tree_id = (SELECT tree_id FROM trees WHERE public_key = '1~8')
             WHERE public_key = '1~3';
         UPDATE trees SET next_subtree_seq = 1 WHERE public_key = '0';
         COMMIT;",
    ).unwrap();
    drop(conn);

    let out = scratch.cmd().args(["status", "--check-coords"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!out.status.success(), "{stdout}");
    let faults: Vec<serde_json::Value> = stdout.lines()
        .filter_map(|line| line.strip_prefix("coordinate fault: "))
        .map(|line| serde_json::from_str(line).expect("coordinate fault JSON"))
        .collect();
    for (kind, tree) in [
        ("attachment_root_handle", "1~8"),
        ("attachment_parent", "1~2"),
        ("attachment_parent", "1~3"),
        ("attachment_counter", "0~1"),
    ] {
        assert!(faults.iter().any(|f| f["kind"] == kind && f["tree"] == tree), "{kind} for {tree}:\n{stdout}");
    }
}
