//! TDD integration tests for Literature-Attached Connection Subtrees
//! (`docs/literature-connection-subtrees-proposal.en.md`).

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/host_tools.rs"]
mod host_tools;
#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use gui_client::Gui;
use mcp_client::{Mcp, ScratchBox};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command as StdCommand, Stdio};
use std::{fs, path::Path};

fn create_book(mcp: &mut Mcp, key: &str, title: &str) -> String {
    let bib = format!("@book{{{key},\n  author = {{Author}},\n  title = {{{title}}},\n  year = {{2024}}\n}}");
    let res = mcp.ok("create_literature", json!({"bibtex": bib, "title": title, "body": format!("Root of {key}.") }));
    assert_eq!(res["address"], key);
    let tree = mcp.ok("get_tree_coordinates", json!({"tree": key}));
    tree["tree_id"].as_str().expect("tree_id").to_string()
}

fn confirm_mcp(mcp: &mut Mcp, tool: &str, mut args: Value) -> Value {
    let plan = mcp.ok(tool, args.clone());
    if plan["applied"] == json!(false) {
        args["confirm"] = plan["confirm"].clone();
        args["plan_hash"] = plan["plan_hash"].clone();
        args["expected_revision"] = plan["expected_revision"].clone();
        mcp.ok(tool, args)
    } else {
        plan
    }
}

fn assert_delete_apply_rechecks_attachments(scratch: &ScratchBox, root: &str, child: &Value) {
    let db = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    let child_id = child["tree_id"].as_str().unwrap();
    // Stage a real subtree row while the CLI holds the edit lock at confirmation. Its Cards,
    // Handles and Coordinates stay in place while the fixture hides and restores the Tree.
    db.pragma_update(None, "foreign_keys", "OFF").unwrap();
    db.execute("CREATE TEMP TABLE pending_attachment AS SELECT * FROM trees WHERE tree_id = ?1", [child_id]).unwrap();
    assert_eq!(db.execute("DELETE FROM trees WHERE tree_id = ?1", [child_id]).unwrap(), 1);

    let mut deleting = StdCommand::new(assert_cmd::cargo::cargo_bin("zt"))
        .args(["del", "--at", root])
        .env("ZT_CONFIG_DIR", &scratch.config_dir)
        .env("ZT_GUI_PORT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn().expect("spawn CLI delete");
    let (ready, prompt) = std::sync::mpsc::channel();
    let stdout = deleting.stdout.take().unwrap();
    let expected = format!("type `{root}` to confirm:");
    let reader = std::thread::spawn(move || {
        let mut ready = Some(ready);
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line == expected && let Some(ready) = ready.take() {
                let _ = ready.send(());
            }
        }
    });
    let at_confirmation = prompt.recv_timeout(std::time::Duration::from_secs(15)).is_ok();
    assert_eq!(db.execute("INSERT INTO trees SELECT * FROM pending_attachment", []).unwrap(), 1);
    if at_confirmation {
        writeln!(deleting.stdin.take().unwrap(), "{root}").expect("confirm CLI delete");
    } else {
        let _ = deleting.kill();
    }
    let out = deleting.wait_with_output().unwrap();
    reader.join().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(at_confirmation, "{root} did not reach delete confirmation: {err}");
    assert!(!out.status.success(), "{root} was deleted after an attachment appeared");
    assert!(err.contains("while attached subtrees exist") && err.contains(child["tree"].as_str().unwrap()), "{root}: {err}");
}

#[test]
fn attached_subtrees_follow_the_same_lifecycle_under_every_parent_role() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    create_book(&mut mcp, "Hart1995", "Firms");
    for n in 0..=13 {
        let topic = mcp.ok("create_topic", json!({"title": format!("Topic {n}"), "body": "Root."}));
        assert_eq!(topic["address"], format!("{n}/0"));
    }
    for n in 1..=4 {
        let tree = mcp.ok("create_connection_tree", json!({"title": format!("Map {n}")}));
        assert_eq!(tree["tree"], format!("~{n}"));
    }
    mcp.ok("create_connection_card", json!({
        "tree": "~1", "parent_coord": "~1/0", "title": "Refile anchor", "body": "Root of the filing branches."
    }));

    let cases = [("Hart1995", "Hart1995"), ("0", "0/0"), ("1", "1/0"), ("12", "12/0"), ("~4", "~4")];
    for (case, (parent, root)) in cases.into_iter().enumerate() {
        let parent_view = mcp.ok("get_tree_coordinates", json!({"tree": parent}));
        let parent_id = parent_view["tree_id"].as_str().unwrap();
        let groups: Vec<_> = parent_id.split('-').map(str::len).collect();
        assert_eq!(groups, [8, 4, 4, 4, 12], "{parent}: {parent_id}");
        assert!(parent_id.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()), "{parent}: {parent_id}");
        let parent_member = if parent == "~4" {
            mcp.ok("create_connection_card", json!({"tree": parent, "parent_coord": "~4/0", "title": "Member", "body": "Delete me."}))
        } else {
            mcp.ok("create_successor", json!({"at": root, "title": "Member", "body": "Delete me."}))
        };

        let child_keys: Vec<_> = (1..=12).map(|n| format!("{parent}~{n}")).collect();
        let mut children = Vec::new();
        for (index, key) in child_keys.iter().enumerate() {
            let selector = if index % 2 == 0 { parent } else { parent_id };
            let child = mcp.ok("create_connection_tree", json!({"title": key, "attached_to": selector}));
            assert_eq!(child["tree"], key.as_str());
            assert_eq!(child["attached_to"], parent);
            assert_eq!(child["attached_tree_id"], parent_id);
            assert_eq!(child["subtree_num"], index + 1);
            assert_eq!(child["coord"], format!("{key}/0"));
            if index == 0 {
                assert_delete_apply_rechecks_attachments(&scratch, root, &child);
            }
            children.push(child);
        }

        let first = &child_keys[0];
        let nested = format!("{first}~1");
        for invalid in [first.as_str(), nested.as_str(), children[0]["tree_id"].as_str().unwrap()] {
            let err = mcp.refused("create_connection_tree", json!({"title": "Nested", "attached_to": invalid}));
            assert!(err.to_string().contains("top-level tree"), "{invalid}: {err}");
        }
        for selector in [parent, parent_id] {
            let list = mcp.ok("list_connection_trees", json!({"attached_to": selector}));
            let actual: Vec<_> = list["trees"].as_array().unwrap().iter()
                .map(|tree| tree["tree"].as_str().unwrap()).collect();
            assert_eq!(actual, child_keys.iter().map(String::as_str).collect::<Vec<_>>(), "{parent}");
        }

        let native = |mcp: &mut Mcp, suffix: &str, edge: &str| {
            mcp.ok("create_connection_card", json!({
                "tree": first, "parent_coord": format!("{first}/{suffix}"), "edge": edge,
                "title": "Native claim", "body": "Evidence."
            }))
        };
        let promoted = native(&mut mcp, "0", "direct");
        assert_eq!(promoted["address"], format!("{first}#1"));
        let refiled = native(&mut mcp, "1", "direct");
        assert_eq!(refiled["coord"], format!("{first}/2"));
        let side = native(&mut mcp, "2", "side");
        assert_eq!(side["coord"], format!("{first}/2|a"));
        let after_side = native(&mut mcp, "2|a", "direct");
        let after_side_path = format!("{first}/2|a|1");
        assert_eq!(after_side["coord"], after_side_path);
        let outline = mcp.ok("get_tree_coordinates", json!({"tree": first}));
        assert!(outline["coordinates"].as_array().unwrap().iter().any(|coord| {
            coord["coord"] == after_side_path && coord["card_id"] == after_side["card_id"]
        }), "{first}: {outline}");

        let refused = mcp.refused("delete_card", json!({"at": root})).to_string();
        assert!(refused.contains("while attached subtrees exist"), "{refused}");
        for key in &child_keys {
            assert!(refused.contains(&format!("`{key}`")), "{key} missing from refusal: {refused}");
        }
        let out = scratch.cmd().args(["del", "--at", root, "--keep-root"])
            .write_stdin(format!("{root}\n")).output().unwrap();
        assert!(out.status.success(), "{root}: {}", String::from_utf8_lossy(&out.stderr));
        let kept = mcp.ok("get_tree_coordinates", json!({"tree": parent}));
        assert_eq!(kept["tree_id"], parent_id);
        assert_eq!(kept["root_coord_id"], parent_view["root_coord_id"]);
        assert_eq!(kept["total_coordinates"], 1);
        assert_eq!(mcp.ok("get_card", json!({"at": root}))["card_id"], parent_view["root_card_id"]);
        mcp.refused("get_card", json!({"at": parent_member["address"]}));
        let kept_children = mcp.ok("list_connection_trees", json!({"attached_to": parent_id}));
        let kept_ids: Vec<_> = kept_children["trees"].as_array().unwrap().iter().map(|row| &row["tree_id"]).collect();
        assert_eq!(kept_ids, children.iter().map(|child| &child["tree_id"]).collect::<Vec<_>>());
        let next = mcp.ok("create_connection_tree", json!({"title": "After keep-root", "attached_to": parent_id}));
        assert_eq!(next["tree"], format!("{parent}~13"));

        let destination = format!("13/{}", case + 1);
        let result = confirm_mcp(&mut mcp, "promote_card", json!({"at": promoted["address"], "to": destination}));
        assert_eq!(result["applied"], true, "{result}");
        let mount = mcp.ok("add_coordinate", json!({
            "tree": "~1", "parent": "~1/1", "edge": "side", "target_at": refiled["address"]
        }));
        let result = confirm_mcp(&mut mcp, "refile_card", json!({"card_id": refiled["card_id"], "to_coord_id": mount["coord_id"]}));
        assert_eq!(result["applied"], true, "{result}");
        let deleted = confirm_mcp(&mut mcp, "delete_card", json!({"at": first}));
        assert_eq!(deleted["applied"], true, "{deleted}");
        let promoted_after = mcp.ok("get_card", json!({"at": promoted["address"]}));
        assert_eq!(promoted_after["card_id"], promoted["card_id"]);
        assert_eq!(promoted_after["address"], destination);
        let refiled_after = mcp.ok("get_card", json!({"at": refiled["address"]}));
        assert_eq!(refiled_after["card_id"], refiled["card_id"]);
        let filing = mcp.ok("list_coordinates", json!({"at": refiled["address"]}));
        assert_eq!(filing["coordinates"].as_array().unwrap().len(), 1);
        assert_eq!(filing["coordinates"][0]["coord_id"], mount["coord_id"]);
    }

    for blank in ["", " \t "] {
        let err = mcp.refused("create_connection_tree", json!({"title": "Blank parent", "attached_to": blank}));
        assert!(err.to_string().contains("non-blank"), "{err}");
    }
    scratch.cmd().args(["status", "--check-coords"]).assert().success();
}

#[test]
fn slice1_create_seed_allocate_and_grammar() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());

    let hart_id = create_book(&mut mcp, "Hart1995", "Firms, Contracts, and Financial Structure");
    mcp.ok("create_successor", json!({"at": "Hart1995", "title": "Ch 1", "body": "Chapter 1.\n\n来源：[[Hart1995]]"}));
    create_book(&mut mcp, "A999", "High Numeric Key Book");
    create_book(&mut mcp, "Temp2024", "Temporary Book");
    mcp.ok("create_topic", json!({"title": "Main Topic", "body": "Topic root."}));

    // 1. Create attached subtrees across agent (by citation key) and human (by tree_id UUID).
    let sub1 = mcp.ok(
        "create_connection_tree",
        json!({"title": "Argument", "attached_to": "Hart1995", "purpose": "reconstruction"}),
    );
    assert_eq!(sub1["tree"], "Hart1995~1");
    assert_eq!(sub1["role"], "connection");
    assert_eq!(sub1["workspace"], "agent");
    assert_eq!(sub1["attached_tree_id"], hart_id);
    assert_eq!(sub1["attached_to"], "Hart1995");
    assert_eq!(sub1["subtree_num"], 1);
    assert_eq!(sub1["coord"], "Hart1995~1/0");

    let sub2 = gui.conn(
        "create_connection_tree",
        json!({"title": "Personal Notes", "attached_to": hart_id, "workspace": "human"}),
    );
    assert_eq!(sub2["tree"], "Hart1995~2");
    assert_eq!(sub2["workspace"], "human");
    assert_eq!(sub2["attached_tree_id"], hart_id);
    assert_eq!(sub2["attached_to"], "Hart1995");
    assert_eq!(sub2["subtree_num"], 2);

    // 2. Native Card allocation inside an attached subtree formats `<key>~<k>#<m>` without `display_num`.
    let native1 = mcp.ok(
        "create_connection_card",
        json!({
            "tree": "Hart1995~1",
            "parent_coord": "Hart1995~1/0",
            "title": "Native Claim",
            "body": "Claim in subtree."
        }),
    );
    assert_eq!(native1["address"], "Hart1995~1#1");
    assert_eq!(native1["coord"], "Hart1995~1/1");

    // 3. Seed attached subtree: preview must not consume `k`; confirm allocates `Hart1995~3`.
    let seed_args = json!({
        "from": "dependencies",
        "source_params": {"at": "Hart1995/1"},
        "title": "Seeded View",
        "attached_to": "Hart1995"
    });
    let seed_preview = mcp.ok("seed_connection_tree", seed_args.clone());
    assert_eq!(seed_preview["applied"], false, "{seed_preview}");
    let mut seed_confirm = seed_args;
    seed_confirm["confirm"] = seed_preview["confirm"].clone();
    seed_confirm["plan_hash"] = seed_preview["plan_hash"].clone();
    seed_confirm["expected_revision"] = seed_preview["expected_revision"].clone();
    let sub3 = mcp.ok("seed_connection_tree", seed_confirm);
    assert_eq!(sub3["applied"], true);
    assert_eq!(sub3["tree"], "Hart1995~3");
    assert_eq!(sub3["attached_tree_id"], hart_id);
    assert_eq!(sub3["attached_to"], "Hart1995");
    assert_eq!(sub3["subtree_num"], 3);

    // 4. `op_key` idempotence on create_connection_tree replays without consuming another `k`.
    let op_args = json!({"title": "Idempotent", "attached_to": "Hart1995", "op_key": "sub4-op"});
    let sub4_a = mcp.ok("create_connection_tree", op_args.clone());
    let sub4_b = mcp.ok("create_connection_tree", op_args);
    assert_eq!(sub4_a["tree"], "Hart1995~4");
    assert_eq!(sub4_b["tree"], "Hart1995~4");
    assert_eq!(sub4_a["tree_id"], sub4_b["tree_id"]);

    let sub5 = mcp.ok("create_connection_tree", json!({"title": "Fifth", "attached_to": "Hart1995"}));
    assert_eq!(sub5["tree"], "Hart1995~5");

    // 5. `A999~1` must not corrupt standalone `~n` numbering.
    let a_sub = mcp.ok("create_connection_tree", json!({"title": "A sub", "attached_to": "A999"}));
    assert_eq!(a_sub["tree"], "A999~1");
    let standalone = mcp.ok("create_connection_tree", json!({"title": "Standalone"}));
    assert_eq!(standalone["tree"], "~1", "A999~1 must not hijack standalone ~n");

    // 6. `card_handles` collision skipping after delete + recreate of a Citation key.
    let temp_sub = mcp.ok("create_connection_tree", json!({"title": "Temp sub", "attached_to": "Temp2024"}));
    assert_eq!(temp_sub["tree"], "Temp2024~1");
    let del_sub = mcp.ok("delete_card", json!({"at": "Temp2024~1"}));
    mcp.ok("delete_card", json!({"at": "Temp2024~1", "confirm": del_sub["confirm"], "plan_hash": del_sub["plan_hash"], "expected_revision": del_sub["expected_revision"]}));
    let del_book = mcp.ok("delete_card", json!({"at": "Temp2024"}));
    mcp.ok("delete_card", json!({"at": "Temp2024", "confirm": del_book["confirm"], "plan_hash": del_book["plan_hash"], "expected_revision": del_book["expected_revision"]}));
    create_book(&mut mcp, "Temp2024", "Temporary Book Recreated");
    let temp_sub2 = mcp.ok("create_connection_tree", json!({"title": "Temp sub 2", "attached_to": "Temp2024"}));
    assert_eq!(temp_sub2["tree"], "Temp2024~2", "retired handle Temp2024~1 must be skipped");

    // 7. Create through Hart1995~10 and check numeric sorting in `list_connection_trees(attached_to)`.
    for n in 6..=10 {
        let s = mcp.ok("create_connection_tree", json!({"title": format!("Sub {n}"), "attached_to": "Hart1995"}));
        assert_eq!(s["tree"], format!("Hart1995~{n}"));
        assert_eq!(s["subtree_num"], n);
    }
    let hart_list = mcp.ok("list_connection_trees", json!({"attached_to": "Hart1995"}));
    let listed_keys: Vec<&str> = hart_list["trees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["tree"].as_str().unwrap())
        .collect();
    assert_eq!(
        listed_keys,
        vec![
            "Hart1995~1", "Hart1995~2", "Hart1995~3", "Hart1995~4", "Hart1995~5",
            "Hart1995~6", "Hart1995~7", "Hart1995~8", "Hart1995~9", "Hart1995~10"
        ]
    );
    assert_eq!(hart_list["trees"][1]["attached_to"], "Hart1995");
    assert_eq!(hart_list["trees"][1]["attached_tree_id"], hart_id);
    assert_eq!(hart_list["trees"][1]["subtree_num"], 2);

    // `sort: "recent"` works with NULL display_num (most recently created first).
    let recent = mcp.ok("list_connection_trees", json!({"sort": "recent"}));
    let recent_trees = recent["trees"].as_array().unwrap();
    assert!(recent_trees.len() >= 12);
    assert_eq!(recent_trees[0]["tree"], "Hart1995~10");

    // 8. Link & Handle grammar checks.
    mcp.ok(
        "create_successor",
        json!({"at": "0/0", "title": "Cites subtrees", "body": "Root [[Hart1995~1]] and native [[Hart1995~1#1]]."}),
    );
    let sub_root = mcp.ok("get_card", json!({"at": "Hart1995~1"}));
    assert!(sub_root["inbound"].to_string().contains("0/1"), "{sub_root}");

    for bad in [
        "Hart1995~1/0",
        "Hart1995~1/1",
        "Hart1995~0",
        "Hart1995~01",
        "Hart1995~1~2",
        "Hart1995~1#1/1",
    ] {
        mcp.refused(
            "create_successor",
            json!({"at": "0/1", "title": "Bad link", "body": format!("See [[{bad}]].")}),
        );
    }

    // 9. Coordinate and link integrity, and parent-first dump ordering.
    let status = scratch
        .cmd()
        .args(["status", "--check-coords"])
        .output()
        .expect("zt status --check-coords");
    let status_out = String::from_utf8_lossy(&status.stdout);
    assert!(status.status.success(), "{status_out}");
    assert!(status_out.contains("coordinates: ok"), "{status_out}");

    let links = scratch.cmd().args(["status", "--check-links"]).output().expect("check-links");
    let links_json: Value = serde_json::from_slice(&links.stdout).unwrap();
    assert_eq!(links_json["ok"], true, "{links_json}");

    // Verify `zt dp` writes parent Literature rows before attached Connection rows.
    let dp_out = scratch
        .cmd()
        .arg("dp")
        .write_stdin("1\n")
        .output()
        .expect("run zt dp");
    assert!(
        dp_out.status.success(),
        "zt dp failed: {}",
        String::from_utf8_lossy(&dp_out.stderr)
    );
    let dump_dir = scratch.archive_root.join("dump");
    let archive_path = fs::read_dir(&dump_dir)
        .expect("dump dir")
        .map(|e| e.unwrap().path())
        .find(|p| p.is_file())
        .expect("dump file");
    let stem = archive_path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .split('.')
        .next()
        .unwrap();
    let tar_out = StdCommand::new(host_tools::host_tar())
        .args(["-xOf", archive_path.to_str().unwrap(), &format!("{stem}/coordinates.json")])
        .output()
        .expect("extract coordinates.json from dump");
    assert!(tar_out.status.success(), "tar failed: {}", String::from_utf8_lossy(&tar_out.stderr));
    let coords_json: Value = serde_json::from_slice(&tar_out.stdout).expect("coordinates.json");
    let trees = coords_json["trees"].as_array().expect("trees array in dump");
    let lit_pos = trees
        .iter()
        .position(|t| t["public_key"] == "Hart1995")
        .expect("Hart1995 in dump");
    let sub_pos = trees
        .iter()
        .position(|t| t["public_key"] == "Hart1995~1")
        .expect("Hart1995~1 in dump");
    assert!(
        lit_pos < sub_pos,
        "parent Literature row ({lit_pos}) must precede attached Connection row ({sub_pos}) in dump"
    );
}

#[test]
fn slice1_v4_locked_and_styled_archive_migrates_to_v6_and_checks_counter_types() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());

    let _book_id = create_book(&mut mcp, "LockBook", "Locked Styled Book");
    let style = gui.post(
        "/api/styles/create",
        &json!({"workspace": "agent", "name": "Blue", "fill": "#DBEAFE", "edge": "#1E40AF"}),
    );
    let style_id = style["style"]["style_id"].as_str().unwrap().to_string();
    gui.post("/api/tree/style", &json!({"tree": "LockBook", "style_id": style_id}));
    gui.lock("LockBook");

    drop(mcp);
    scratch.cmd().arg("down").assert().success();

    let db_path = scratch.archive_root.join("zt.sqlite3");
    {
        let conn = writer::open(&db_path).expect("open db");
        let ver: String = conn
            .query_row("SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, "6");

        // SQLite counter type discipline: non-integer `next_subtree_seq` must fail.
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        assert!(
            conn.execute("UPDATE trees SET next_subtree_seq = 1.5 WHERE public_key = 'LockBook'", []).is_err(),
            "float next_subtree_seq must be rejected"
        );
        assert!(
            conn.execute("UPDATE trees SET next_subtree_seq = 'broken' WHERE public_key = 'LockBook'", []).is_err(),
            "text next_subtree_seq must be rejected"
        );

        // Simulate a v4 locked+styled archive (v4 `trees` table without new columns + epoch 4 fences).
        conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
        let fences: Vec<(String, String)> = {
            let mut stmt = conn
                .prepare("SELECT name, sql FROM sqlite_master WHERE type = 'trigger' AND name GLOB 'writer_epoch_*'")
                .unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let coord_triggers: Vec<(String, String)> = {
            let mut stmt = conn
                .prepare(
                    "SELECT name, sql FROM sqlite_master WHERE type = 'trigger'
                     AND (tbl_name = 'trees' OR name GLOB 'coord_lock_*')",
                )
                .unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        for (name, _) in &coord_triggers {
            conn.execute_batch(&format!("DROP TRIGGER IF EXISTS \"{}\";", name.replace('"', "\"\""))).unwrap();
        }
        conn.execute_batch(
            "CREATE TEMP TABLE trees_v4_rows AS
                SELECT tree_id, role, workspace, public_key, display_num, root_card_id,
                    purpose, next_local_seq, created_at FROM trees;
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
                UNIQUE(tree_id, workspace),
                CHECK((role = 'literature' AND display_num IS NULL)
                   OR (role IN ('topic', 'connection') AND display_num IS NOT NULL AND display_num >= 0))
            );
            INSERT INTO trees SELECT * FROM trees_v4_rows;
            DROP TABLE trees_v4_rows;
            CREATE UNIQUE INDEX trees_role_num ON trees(role, display_num) WHERE display_num IS NOT NULL;",
        )
        .unwrap();
        for (name, sql) in coord_triggers {
            if name.starts_with("trees_") {
                continue;
            }
            // Restore v4 coord_lock_tree_change (whole-table UPDATE trigger) and other coord_lock_* triggers.
            let v4_sql = if name == "coord_lock_tree_change" {
                let on_idx = sql.find("ON trees").expect("ON trees in coord_lock_tree_change");
                format!("CREATE TRIGGER coord_lock_tree_change BEFORE UPDATE {}", &sql[on_idx..])
            } else {
                sql
            };
            conn.execute_batch(&format!("{v4_sql};")).unwrap();
        }
        for (name, sql) in fences {
            let v4_sql = sql.replace("zt_writer_epoch() IS NOT 6", "zt_writer_epoch() IS NOT 4");
            conn.execute_batch(&format!("DROP TRIGGER IF EXISTS \"{}\";\n{v4_sql};", name.replace('"', "\"\""))).unwrap();
        }
        // Re-register writer epoch 4 for this connection so metadata update succeeds.
        conn.create_scalar_function("zt_writer_epoch", 0, rusqlite::functions::FunctionFlags::SQLITE_UTF8, |_| Ok(4_i64)).unwrap();
        conn.execute("UPDATE metadata SET value = '4' WHERE key = 'coordinates_schema_version'", []).unwrap();
    }

    // Boot the locked and styled v4 archive and verify migration to v6.
    scratch.cmd().arg("up").assert().success();
    let conn = writer::open(&db_path).unwrap();
    let version: String = conn.query_row(
        "SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(version, "6");
    drop(conn);
    let check_locks = scratch.cmd().args(["status", "--check-locks"]).output().unwrap();
    assert!(
        check_locks.status.success(),
        "lock check after v4->v6 migration failed: {}",
        String::from_utf8_lossy(&check_locks.stdout)
    );

    let mut mcp2 = scratch.mcp(&[]);
    let tree_after = mcp2.ok("get_tree_coordinates", json!({"tree": "LockBook"}));
    assert_eq!(tree_after["tree_style_id"], style_id, "tree style must survive v4->v6 rebuild");

    // Creating an attached subtree on the locked book succeeds.
    let sub = mcp2.ok("create_connection_tree", json!({"title": "Notes on Locked Book", "attached_to": "LockBook"}));
    assert_eq!(sub["tree"], "LockBook~1");
}

#[test]
fn slice2_citation_rename_refile_and_handle_permanence() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());

    let smtih_id = create_book(&mut mcp, "Smtih2024", "Misspelled Book");
    mcp.ok("create_successor", json!({"at": "Smtih2024", "title": "Sec 1", "body": "Body.\n\n来源：[[Smtih2024]]"}));
    mcp.ok("create_topic", json!({"title": "Refile Target", "body": "Topic."}));

    // Create an attached subtree in agent workspace and another in human workspace,
    // plus a standalone Connection tree ~1 (`~8` equivalent target).
    let sub1 = mcp.ok("create_connection_tree", json!({"title": "Argument", "attached_to": "Smtih2024"}));
    assert_eq!(sub1["tree"], "Smtih2024~1");
    let native = mcp.ok(
        "create_connection_card",
        json!({"tree": "Smtih2024~1", "parent_coord": "Smtih2024~1/0", "title": "Kept Native", "body": "Original insight."}),
    );
    let native_handle = native["address"].as_str().unwrap().to_string();
    assert_eq!(native_handle, "Smtih2024~1#1");
    let native_card_id = native["card_id"].as_str().unwrap().to_string();

    // Human-owned attached child on the same agent book; links Smtih2024/1.
    let human_child = gui.conn(
        "create_connection_tree",
        json!({"title": "Human Reading", "attached_to": "Smtih2024", "workspace": "human"}),
    );
    assert_eq!(human_child["tree"], "Smtih2024~2");
    gui.conn(
        "create_connection_card",
        json!({
            "tree": "Smtih2024~2",
            "parent_coord": "Smtih2024~2/0",
            "title": "Human Note",
            "body": "Reads [[Smtih2024/1]]."
        }),
    );

    // Agent cannot rename Smtih2024 while human-owned Smtih2024~2 links Smtih2024/1 (Access::Agent).
    let agent_rename_refused = mcp.refused(
        "edit_literature_metadata",
        json!({
            "at": "Smtih2024",
            "bibtex": "@book{Smith2024,\n  author = {Smith},\n  title = {Corrected Book},\n  year = {2024}\n}"
        }),
    );
    assert!(
        agent_rename_refused.to_string().contains("human")
            || agent_rename_refused.to_string().contains("read-only"),
        "{agent_rename_refused}"
    );

    // Owner CAN rename Smtih2024 -> Smith2024; preview adds a factual line about attached subtrees.
    let new_bib = "@book{Smith2024,\n  author = {Smith},\n  title = {Corrected Book},\n  year = {2024}\n}";
    let preview = gui.post("/api/metadata", &json!({"at": "Smtih2024", "bibtex": new_bib}));
    assert_eq!(preview["confirm"], "move", "{preview}");
    let lines_text = preview["lines"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>().join("\n");
    assert!(
        lines_text.contains("attached Connection tree") && lines_text.contains("Smtih2024~1"),
        "edit_metadata preview must state attached Connection trees keep issued Handles:\n{lines_text}"
    );
    let done = gui.post("/api/metadata", &json!({"at": "Smtih2024", "bibtex": new_bib, "confirm": "move"}));
    assert_eq!(done["address"], "Smith2024");

    // Existing subtrees stay attached to the book's tree_id, keep issued Handles, and next gets Smith2024~3.
    let listed = mcp.ok("list_connection_trees", json!({"attached_to": "Smith2024"}));
    let keys: Vec<&str> = listed["trees"].as_array().unwrap().iter().map(|t| t["tree"].as_str().unwrap()).collect();
    assert_eq!(keys, vec!["Smtih2024~1", "Smtih2024~2"]);
    assert_eq!(listed["trees"][0]["attached_to"], "Smith2024");
    assert_eq!(listed["trees"][0]["attached_tree_id"], smtih_id);
    assert_eq!(listed["trees"][0]["tree_id"], sub1["tree_id"]);
    assert_eq!(listed["trees"][1]["tree_id"], human_child["tree_id"]);
    assert_eq!(mcp.ok("get_card", json!({"at": &native_handle}))["card_id"], native_card_id);
    let sub3 = mcp.ok("create_connection_tree", json!({"title": "Post-rename", "attached_to": "Smith2024"}));
    assert_eq!(sub3["tree"], "Smith2024~3");

    // Refile Smtih2024~1#1 into standalone ~1 (`~8` pattern), delete Smtih2024~1, verify [[Smtih2024~1#1]] survives.
    let dest = mcp.ok("create_connection_tree", json!({"title": "Standalone Dest"}));
    let dest_key = dest["tree"].as_str().unwrap().to_string();
    let mounted = mcp.ok(
        "add_coordinate",
        json!({"tree": &dest_key, "parent_coord_id": dest["root_placement_id"], "edge": "direct", "target_at": &native_handle}),
    );
    let mounted_coord_id = mounted["coord_id"].as_str().unwrap().to_string();
    let refiled = confirm_mcp(&mut mcp, "refile_card", json!({"card_id": &native_card_id, "to_coord_id": &mounted_coord_id}));
    assert_eq!(refiled["applied"], true);

    let del_sub = mcp.ok("delete_card", json!({"at": "Smtih2024~1"}));
    mcp.ok(
        "delete_card",
        json!({"at": "Smtih2024~1", "confirm": del_sub["confirm"], "plan_hash": del_sub["plan_hash"], "expected_revision": del_sub["expected_revision"]}),
    );

    // Original Handle still resolves to the surviving Card and can be cited in [[...]].
    let resolved = mcp.ok("get_card", json!({"at": &native_handle}));
    assert_eq!(resolved["card_id"], native_card_id);
    assert_eq!(resolved["home_tree_key"], dest_key);
    mcp.ok(
        "create_successor",
        json!({"at": "0/0", "title": "Cites surviving handle", "body": format!("See [[{native_handle}]].")}),
    );

    // Reusing Smtih2024 as a new Literature book cannot recapture Smtih2024~1 or Smtih2024~2.
    create_book(&mut mcp, "Smtih2024", "Reused Old Key");
    let reused_sub = mcp.ok("create_connection_tree", json!({"title": "Reused Sub", "attached_to": "Smtih2024"}));
    assert_eq!(reused_sub["tree"], "Smtih2024~3", "retired Smtih2024~1 and live Smtih2024~2 must both be skipped");
    let reused_native = mcp.ok(
        "create_connection_card",
        json!({"tree": "Smtih2024~3", "parent_coord": "Smtih2024~3/0", "title": "New Native", "body": "Fresh."}),
    );
    assert_eq!(reused_native["address"], "Smtih2024~3#1");
    assert_eq!(mcp.ok("get_card", json!({"at": &native_handle}))["card_id"], native_card_id);
}

#[test]
fn slice3_lock_independence_and_sql_backstops() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());

    create_book(&mut mcp, "Hart1995", "Firms and Contracts");
    mcp.ok("create_successor", json!({"at": "Hart1995", "title": "Note 1", "body": "First note.\n\n来源：[[Hart1995]]"}));

    // Lock the parent Literature book.
    gui.lock("Hart1995");

    // 1. Creating an attached subtree on a locked book succeeds, and editing the unlocked child succeeds.
    let sub1 = mcp.ok("create_connection_tree", json!({"title": "Child 1", "attached_to": "Hart1995"}));
    assert_eq!(sub1["tree"], "Hart1995~1");
    let native1 = mcp.ok(
        "create_connection_card",
        json!({"tree": "Hart1995~1", "parent_coord": "Hart1995~1/0", "title": "Child Native", "body": "Unsealed child."}),
    );
    assert_eq!(native1["address"], "Hart1995~1#1");
    let mount = mcp.ok(
        "add_coordinate",
        json!({"tree": "Hart1995~1", "parent_coord_id": sub1["root_placement_id"], "edge": "direct", "target_at": "Hart1995/1"}),
    );
    assert_eq!(mount["coord"], "Hart1995~1/1");

    // 2. Lock the attached subtree itself; verify `zt status --check-locks` is clean and v2 pin protects Hart1995/1.
    let sub_lock = gui.lock("Hart1995~1");
    let check_locks = scratch.cmd().args(["status", "--check-locks"]).output().unwrap();
    assert!(
        check_locks.status.success(),
        "lock check on Hart1995~1 failed: {}",
        String::from_utf8_lossy(&check_locks.stdout)
    );

    // 3. Create a second unlocked child Hart1995~2 on the locked parent, with a native Card refiled to standalone ~1.
    let sub2 = mcp.ok("create_connection_tree", json!({"title": "Child 2", "attached_to": "Hart1995"}));
    assert_eq!(sub2["tree"], "Hart1995~2");
    let native2 = mcp.ok(
        "create_connection_card",
        json!({"tree": "Hart1995~2", "parent_coord": "Hart1995~2/0", "title": "Movable Native", "body": "Will refile."}),
    );
    let native2_id = native2["card_id"].as_str().unwrap();
    let standalone = mcp.ok("create_connection_tree", json!({"title": "Standalone Unlocked"}));
    let mounted2 = mcp.ok(
        "add_coordinate",
        json!({"tree": standalone["tree"], "parent_coord_id": standalone["root_placement_id"], "edge": "direct", "target_at": native2["address"]}),
    );
    let refiled2 = confirm_mcp(&mut mcp, "refile_card", json!({"card_id": native2_id, "to_coord_id": mounted2["coord_id"]}));
    assert_eq!(refiled2["applied"], true);
    // Detach the remaining Secondary Coordinate from Hart1995~2 so locking Hart1995~2 leaves native2 unpinned
    // while its issued Handle remains `Hart1995~2#1` and its actual Home is unlocked `~1`.
    let detached2 = confirm_mcp(&mut mcp, "detach_coordinate", json!({"coord_id": native2["coord_id"]}));
    assert_eq!(detached2["applied"], true);
    // Lock Hart1995~2 (its issuer), while native2's Home is unlocked ~1.
    let sub2_lock = gui.lock("Hart1995~2");

    // Refile a Card into ~1? Actually test SQL backstops directly on closed/locked trees:
    drop(mcp);
    scratch.cmd().arg("down").assert().success();
    let db_path = scratch.archive_root.join("zt.sqlite3");
    {
        let conn = writer::open(&db_path).expect("open db");
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();

        // Sealed column updates and mixed updates on locked Hart1995 must fail.
        for bad_sql in [
            "UPDATE trees SET tree_id = tree_id WHERE public_key = 'Hart1995'",
            "UPDATE trees SET created_at = created_at WHERE public_key = 'Hart1995'",
            "UPDATE trees SET purpose = purpose, next_subtree_seq = 10 WHERE public_key = 'Hart1995'",
        ] {
            let err = conn.execute(bad_sql, []).expect_err("sealed update must fail");
            assert!(err.to_string().contains("locked tree"), "{bad_sql}: {err}");
        }

        // Counter-only monotonic update on locked Hart1995 succeeds, while decreasing fails.
        conn.execute(
            "UPDATE trees SET next_subtree_seq = next_subtree_seq + 1 WHERE public_key = 'Hart1995'",
            [],
        )
        .expect("counter-only update on locked Literature book must succeed");
        assert!(
            conn.execute(
                "UPDATE trees SET next_subtree_seq = 1 WHERE public_key = 'Hart1995'",
                [],
            )
            .is_err(),
            "decreasing next_subtree_seq must fail"
        );

        // `coord_lock_native_insert` blocks inserting a new Card at `Hart1995~1#99`.
        let ins_err = conn
            .execute(
                "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type, card_title, is_restatement)
                 VALUES('Hart1995~1#99', NULL, 0, 0, NULL, '# Rogue\n', 'agent', 'idea', 'Rogue', 0)",
                [],
            )
            .expect_err("coord_lock_native_insert must block Hart1995~1#99");
        assert!(ins_err.to_string().contains("locked tree"), "{ins_err}");

        // `coord_lock_native_move_in` blocks changing `cards.location` for a Card whose Home is locked `Hart1995~1`.
        let mv_err = conn
            .execute(
                "UPDATE cards SET location = 'Hart1995~1#77' WHERE location = 'Hart1995~1#1'",
                [],
            )
            .expect_err("coord_lock_native_move_in must block moving locked Hart1995~1#1");
        assert!(mv_err.to_string().contains("locked tree"), "{mv_err}");

        // Locked-issuer (`Hart1995~2`) / unlocked-Home (`~1`): `coord_lock_native_move_in` checks actual filing Home (`~1`), not issuer prefix.
        conn.execute_batch("BEGIN IMMEDIATE;").unwrap();
        conn.execute(
            "UPDATE cards SET location = '0/999' WHERE location = 'Hart1995~2#1'",
            [],
        )
        .expect("actual filing Home ~1 is unlocked");
        conn.execute_batch("ROLLBACK;").unwrap();
    }

    // Bring service back up: unlock Hart1995 and verify Hart1995/1 is STILL pinned by locked Hart1995~1!
    scratch.cmd().arg("up").assert().success();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());
    // Unlock Hart1995 (not Hart1995~1): Hart1995/1 remains pinned by Hart1995~1!
    let hart_lock_id = gui.get("/api/overview")["active_locks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["root"] == "Hart1995")
        .unwrap()["lock_id"]
        .as_i64()
        .unwrap();
    gui.unlock(hart_lock_id);

    let del_refused = mcp.refused("delete_card", json!({"at": "Hart1995/1"}));
    assert!(
        del_refused.to_string().contains("Hart1995~1") || del_refused.to_string().contains("pinned"),
        "Hart1995/1 must stay pinned by Hart1995~1: {del_refused}"
    );

    // Unlock Hart1995~1 and Hart1995~2 cleanly.
    gui.unlock(sub_lock["lock_id"].as_i64().unwrap());
    gui.unlock(sub2_lock["lock_id"].as_i64().unwrap());
    let final_locks = scratch.cmd().args(["status", "--check-locks"]).output().unwrap();
    assert!(final_locks.status.success(), "{}", String::from_utf8_lossy(&final_locks.stdout));
}

#[test]
fn slice4_parent_book_deletion_and_keep_root() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());

    let hart_id = create_book(&mut mcp, "Hart1995", "Firms, Contracts, and Financial Structure");
    mcp.ok("create_successor", json!({"at": "Hart1995", "title": "Ch 1", "body": "Ch 1.\n\n来源：[[Hart1995]]"}));
    mcp.ok("create_successor", json!({"at": "Hart1995/1", "title": "Ch 2", "body": "Ch 2.\n\n来源：[[Hart1995]]"}));
    mcp.ok("create_topic", json!({"title": "Topic", "body": "Topic root."}));

    // Preview deleting Hart1995 BEFORE any attached subtree exists -> succeeds as a plan.
    let stale_del_plan = mcp.ok("delete_card", json!({"at": "Hart1995"}));
    assert_eq!(stale_del_plan["applied"], false);

    // Now attach an unlocked agent subtree and a locked human subtree AFTER preview!
    let sub1 = mcp.ok("create_connection_tree", json!({"title": "Agent Sub", "attached_to": "Hart1995"}));
    assert_eq!(sub1["tree"], "Hart1995~1");
    mcp.ok(
        "add_coordinate",
        json!({"tree": "Hart1995~1", "parent_coord_id": sub1["root_placement_id"], "edge": "direct", "target_at": "Hart1995/1"}),
    );
    let sub2 = gui.conn(
        "create_connection_tree",
        json!({"title": "Human Sub", "attached_to": "Hart1995", "workspace": "human"}),
    );
    assert_eq!(sub2["tree"], "Hart1995~2");
    gui.lock("Hart1995~2");

    // 1. Applying the stale preview MUST refuse!
    let _apply_refused = mcp.refused(
        "delete_card",
        json!({
            "at": "Hart1995",
            "confirm": stale_del_plan["confirm"],
            "plan_hash": stale_del_plan["plan_hash"],
            "expected_revision": stale_del_plan["expected_revision"]
        }),
    );

    // 2. Planning a new full delete via CLI (`zt del --at Hart1995`) and MCP MUST refuse and list keys, Workspaces, and Lock state.
    let plan_refused = mcp.refused("delete_card", json!({"at": "Hart1995"}));
    let plan_msg = plan_refused.to_string();
    assert!(plan_msg.contains("Hart1995~1") && plan_msg.contains("Hart1995~2"), "{plan_msg}");
    assert!(plan_msg.contains("agent") && plan_msg.contains("human"), "{plan_msg}");
    assert!(plan_msg.contains("locked") || plan_msg.contains("unlocked"), "{plan_msg}");

    let cli_del = scratch.cmd().args(["del", "--at", "Hart1995"]).write_stdin("Hart1995\n").output().unwrap();
    assert!(!cli_del.status.success(), "zt del --at Hart1995 must fail while attached subtrees exist");
    let cli_err = String::from_utf8_lossy(&cli_del.stderr);
    assert!(cli_err.contains("Hart1995~1") && cli_err.contains("Hart1995~2"), "{cli_err}");

    // 3. `--keep-root` is refused while locked Hart1995~2 pins nothing unless Hart1995/2 or Hart1995/1 is mounted there;
    //    mount Hart1995/2 in locked Hart1995~2 -> keep-root refuses due to active pin!
    let sub2_lock_id = gui.get("/api/overview")["active_locks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["root"] == "Hart1995~2")
        .unwrap()["lock_id"]
        .as_i64()
        .unwrap();
    gui.unlock(sub2_lock_id);
    gui.conn(
        "add_coordinate",
        json!({"tree": "Hart1995~2", "parent_coord_id": sub2["root_placement_id"], "edge": "direct", "target_at": "Hart1995/2"}),
    );
    let sub2_relock = gui.lock("Hart1995~2");
    let keep_root_pinned = scratch
        .cmd()
        .args(["del", "--at", "Hart1995", "--keep-root"])
        .write_stdin("Hart1995\n")
        .output()
        .unwrap();
    assert!(
        !keep_root_pinned.status.success(),
        "keep-root must refuse while Hart1995/2 is pinned by Hart1995~2"
    );

    // Unlock Hart1995~2 -> `--keep-root` succeeds, preserving parent tree_id, attached subtrees, ordinals, and next_subtree_seq,
    // and turning deleted book mounts into Missing Coordinates!
    gui.unlock(sub2_relock["lock_id"].as_i64().unwrap());
    let keep_root_ok = scratch
        .cmd()
        .args(["del", "--at", "Hart1995", "--keep-root"])
        .write_stdin("Hart1995\n")
        .output()
        .unwrap();
    assert!(
        keep_root_ok.status.success(),
        "zt del --at Hart1995 --keep-root failed: {}",
        String::from_utf8_lossy(&keep_root_ok.stderr)
    );
    let keep_stdout = String::from_utf8_lossy(&keep_root_ok.stdout);
    assert!(keep_stdout.contains("Missing mount"), "keep-root preview must mention Missing mounts:\n{keep_stdout}");

    let sub1_after = mcp.ok("get_tree_coordinates", json!({"tree": "Hart1995~1"}));
    assert_eq!(sub1_after["attached_tree_id"], hart_id);
    assert_eq!(sub1_after["subtree_num"], 1);
    assert_eq!(sub1_after["coordinates"][1]["status"], "missing");

    // Next subtree created after --keep-root gets Hart1995~3 (next_subtree_seq preserved!).
    let sub3 = mcp.ok("create_connection_tree", json!({"title": "After Keep Root", "attached_to": "Hart1995"}));
    assert_eq!(sub3["tree"], "Hart1995~3");

    // 4. Child subtree deletion: native Card surviving only in a Topic tree requires prior refiling;
    //    native Card surviving in another Connection tree reanchors cleanly.
    let native_topic = mcp.ok(
        "create_connection_card",
        json!({"tree": "Hart1995~3", "parent_coord": "Hart1995~3/0", "title": "Mounted In Topic", "body": "Body."}),
    );
    let topic_root_id = mcp.ok("get_tree_coordinates", json!({"tree": "0"}))["root_placement_id"].clone();
    mcp.ok(
        "add_coordinate",
        json!({"tree": "0", "parent_coord_id": topic_root_id, "edge": "direct", "target_at": native_topic["address"]}),
    );
    mcp.refused("delete_card", json!({"at": "Hart1995~3"}));

    // Delete Hart1995~1 -> parent Hart1995 still refuses full delete while Hart1995~2 and ~3 exist,
    // and once all attached subtrees are deleted, Hart1995 full delete succeeds.
    confirm_mcp(&mut mcp, "delete_card", json!({"at": "Hart1995~1"}));
    let del2_plan = gui.post("/api/delete", &json!({"at": "Hart1995~2"}));
    gui.post("/api/delete", &json!({"at": "Hart1995~2", "confirm": "Hart1995~2", "plan_hash": del2_plan["plan_hash"]}));
    // Refile native_topic? Actually detach its Topic mount or retire Hart1995~3 cleanly by detaching Topic mount first.
    let topic_tree = mcp.ok("get_tree_coordinates", json!({"tree": "0"}));
    let topic_mount_id = topic_tree["coordinates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["card_id"] == native_topic["card_id"])
        .unwrap()["coord_id"]
        .as_str()
        .unwrap()
        .to_string();
    confirm_mcp(&mut mcp, "detach_coordinate", json!({"coord_id": topic_mount_id}));
    confirm_mcp(&mut mcp, "delete_card", json!({"at": "Hart1995~3"}));

    // Now full delete of Hart1995 succeeds!
    let final_del = confirm_mcp(&mut mcp, "delete_card", json!({"at": "Hart1995"}));
    assert_eq!(final_del["applied"], true);
}

#[test]
fn slice5_scope_reads_sky_and_scholarly_isolation() {
    let scratch = ScratchBox::up();
    let mut open_mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());

    create_book(&mut open_mcp, "Hart1995", "Firms and Contracts");
    open_mcp.ok(
        "create_successor",
        json!({"at": "Hart1995", "title": "Sec 1", "body": "Book claim.\n\n来源：[[Hart1995]]"}),
    );
    open_mcp.ok(
        "create_successor",
        json!({
            "at": "Hart1995/1",
            "title": "Model Head",
            "type": "model",
            "level": "concept",
            "body": "A conceptual model.\n\n来源：[[Hart1995]]"
        }),
    );

    let sub1 = open_mcp.ok("create_connection_tree", json!({"title": "Argument", "attached_to": "Hart1995"}));
    let sub1_key = sub1["tree"].as_str().unwrap().to_string();
    let sub1_root = sub1["root_placement_id"].as_str().unwrap().to_string();
    assert_eq!(sub1_key, "Hart1995~1");

    // Mount Hart1995/1 (regular book Card) and Hart1995/2 (Model Card) inside Hart1995~1.
    let mount_book = open_mcp.ok(
        "add_coordinate",
        json!({"tree": &sub1_key, "parent_coord_id": &sub1_root, "edge": "direct", "target_at": "Hart1995/1"}),
    );
    let mount_book_coord_id = mount_book["coord_id"].as_str().unwrap().to_string();
    open_mcp.ok(
        "add_coordinate",
        json!({"tree": &sub1_key, "parent_coord_id": &mount_book_coord_id, "edge": "direct", "target_at": "Hart1995/2"}),
    );

    // Native Card inside Hart1995~1 that links [[Hart1995/1]].
    let native1 = open_mcp.ok(
        "create_connection_card",
        json!({
            "tree": &sub1_key,
            "parent_coord_id": &mount_book_coord_id,
            "edge": "side",
            "title": "Native Comment",
            "body": "Comments on [[Hart1995/1]]."
        }),
    );
    let native1_handle = native1["address"].as_str().unwrap().to_string();
    let native1_card_id = native1["card_id"].as_str().unwrap().to_string();
    let native1_coord_id = native1["coord_id"].as_str().unwrap().to_string();

    // Native Finding Card inside Hart1995~1 checks against the book its `来源` line names (`Hart1995`).
    let native_finding = open_mcp.ok(
        "create_connection_card",
        json!({
            "tree": &sub1_key,
            "parent_coord_id": &mount_book_coord_id,
            "edge": "side",
            "type": "finding",
            "title": "Empirical Finding",
            "body": "测量：投资\n数据：1990-1995\n方法：OLS\n结果：正向\n局限：小样本\n来源：[[Hart1995]]"
        }),
    );
    assert_eq!(native_finding["address"], "Hart1995~1#2");

    // Style setup for style-scope checks.
    let style = gui.post(
        "/api/styles/create",
        &json!({"workspace": "agent", "name": "Tag", "fill": "#FEF3C7", "edge": "#D97706"}),
    );
    let style_id = style["style"]["style_id"].as_str().unwrap().to_string();

    // 1. Under `zt mcp --scope literature`: reads on Hart1995~1 succeed; ALL writes to attached subtrees fail.
    let mut lit_mcp = scratch.mcp(&["--scope", "literature"]);
    assert_eq!(lit_mcp.ok("get_connection_tree", json!({"tree": &sub1_key}))["tree"], sub1_key);
    assert_eq!(lit_mcp.ok("get_tree_coordinates", json!({"tree": &sub1_key}))["tree"], sub1_key);
    assert_eq!(lit_mcp.ok("get_card", json!({"at": &native1_handle}))["address"], native1_handle);
    assert!(lit_mcp.ok("list_connection_trees", json!({"attached_to": "Hart1995"}))["trees"].as_array().unwrap().len() == 1);

    // Direct writes to Hart1995~1 / Hart1995~1#1 via address, Handle, card_id, place:, batch, and styles must refuse.
    lit_mcp.refused("create_connection_tree", json!({"title": "Disallowed", "attached_to": "Hart1995"}));
    lit_mcp.refused("seed_connection_tree", json!({"from": "dependencies", "source_params": {"at": "Hart1995/1"}, "title": "Disallowed Seed", "attached_to": "Hart1995"}));
    lit_mcp.refused("place_card", json!({"host": &sub1_key, "parent_coord": "Hart1995~1/0", "edge": "direct", "target_at": "Hart1995"}));
    lit_mcp.refused("add_coordinate", json!({"tree": &sub1_key, "parent_coord_id": &sub1_root, "edge": "side", "target_at": "Hart1995"}));
    lit_mcp.refused("edit_card", json!({"at": &sub1_key, "title": "Changed", "body": "Changed."}));
    lit_mcp.refused("edit_card", json!({"at": &native1_handle, "title": "Changed", "body": "Changed."}));
    lit_mcp.refused("edit_card", json!({"at": format!("place:{native1_coord_id}"), "title": "Changed", "body": "Changed."}));
    // Editing even a Literature Card via its `place:<coord_id>` inside Hart1995~1 must be refused by Literature scope!
    lit_mcp.refused("edit_card", json!({"at": format!("place:{mount_book_coord_id}"), "title": "Via Subtree Mount", "body": "Should fail."}));
    lit_mcp.refused("delete_card", json!({"at": &native1_handle}));
    lit_mcp.refused("delete_card", json!({"card_id": &native1_card_id}));
    lit_mcp.refused("delete_card", json!({"at": format!("place:{native1_coord_id}")}));
    lit_mcp.refused("add_card_style", json!({"at": &native1_handle, "style_id": &style_id}));
    lit_mcp.refused("set_tree_style", json!({"tree": &sub1_key, "style_id": &style_id}));
    lit_mcp.refused(
        "apply_batch",
        json!({"items": [{"tool": "edit_card", "op_key": "batch-sub-1", "arguments": {"at": &native1_handle, "title": "Batch Edit", "body": "Nope."}}]}),
    );

    // Authoring [[Hart1995~1]] or [[Hart1995~1#1]] inside a Literature Card is refused under --scope literature.
    lit_mcp.refused(
        "create_successor",
        json!({"at": "Hart1995/1", "title": "Links Subtree", "body": "See [[Hart1995~1]].\n\n来源：[[Hart1995]]"}),
    );
    lit_mcp.refused(
        "create_successor",
        json!({"at": "Hart1995/1", "title": "Links Subtree Native", "body": "See [[Hart1995~1#1]].\n\n来源：[[Hart1995]]"}),
    );

    // Indirect Link rewrite: renaming Hart1995 would rewrite [[Hart1995/1]] inside Hart1995~1#1 -> refused!
    let rename_refused = lit_mcp.refused(
        "edit_literature_metadata",
        json!({
            "at": "Hart1995",
            "bibtex": "@book{Hart1995a,\n  author = {Hart},\n  title = {Firms and Contracts},\n  year = {1995}\n}"
        }),
    );
    assert!(
        rename_refused.to_string().contains("Connection")
            || rename_refused.to_string().contains("scope")
            || rename_refused.to_string().contains("connection_tree"),
        "{rename_refused}"
    );

    // Mounting a Model Card inside Hart1995~1 confers no model membership on the subtree or its natives.
    assert_eq!(open_mcp.ok("get_card", json!({"at": &sub1_key}))["model"], Value::Null);
    assert_eq!(open_mcp.ok("get_card", json!({"at": &native1_handle}))["model"], Value::Null);

    // Direct edit of Hart1995/1 by its Literature address SUCCEEDS under --scope literature even while mounted in Hart1995~1!
    lit_mcp.ok(
        "edit_card",
        json!({"at": "Hart1995/1", "title": "Sec 1 Updated", "body": "Updated book claim.\n\n来源：[[Hart1995]]"}),
    );

    // 2. `export_titles` (`zone: "literature"`) MUST NOT leak Hart1995~1 or Hart1995~1#1; `zone: "connection"` includes them!
    let lit_titles = lit_mcp.ok("export_titles", json!({"zone": "literature"}));
    let lit_addrs: Vec<&str> = lit_titles["titles"].as_array().unwrap().iter().map(|t| t["address"].as_str().unwrap()).collect();
    assert!(!lit_addrs.contains(&"Hart1995~1"), "Hart1995~1 leaked into literature titles: {lit_addrs:?}");
    assert!(!lit_addrs.contains(&"Hart1995~1#1"), "Hart1995~1#1 leaked into literature titles: {lit_addrs:?}");
    let conn_titles = lit_mcp.ok("export_titles", json!({"zone": "connection"}));
    let conn_addrs: Vec<&str> = conn_titles["titles"].as_array().unwrap().iter().map(|t| t["address"].as_str().unwrap()).collect();
    assert!(conn_addrs.contains(&"Hart1995~1") && conn_addrs.contains(&"Hart1995~1#1"), "{conn_addrs:?}");

    // 3. `list_trees`: default excludes Connection trees, while `zone: "connection"` includes Hart1995~1 with accurate count!
    let default_trees = lit_mcp.ok("list_trees", json!({}));
    assert!(
        !default_trees["trees"].as_array().unwrap().iter().any(|t| t["tree"] == "Hart1995~1"),
        "default list_trees must omit Connection trees"
    );
    let conn_trees = lit_mcp.ok("list_trees", json!({"zone": "connection"}));
    let sub_entry = conn_trees["trees"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tree"] == "Hart1995~1")
        .expect("Hart1995~1 in list_trees(zone=connection)");
    assert_eq!(sub_entry["count"], 3, "Hart1995~1 + Hart1995~1#1 + Hart1995~1#2 = 3 filed Cards");

    // 4. `GET /api/sky` succeeds cleanly and includes Hart1995~1 as a Connection tree!
    let sky = gui.get("/api/sky");
    assert!(
        sky["trees"].as_array().unwrap().iter().any(|t| t["tree"] == "Hart1995~1" && t["kind"] == "connection"),
        "App::sky must include Hart1995~1 cleanly: {sky}"
    );
}

#[test]
fn slice6_gui_api_crossings_and_portable_v4_export() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok(
        "create_literature",
        json!({"bibtex": "@book{Hart1995,\n  author = {Hart, Oliver},\n  title = {Firms, Contracts, and Financial Structure},\n  year = {1995}\n}"}),
    );
    mcp.ok(
        "create_successor",
        json!({"at": "Hart1995", "title": "Property Rights", "body": "Claim.\n\n来源：[[Hart1995]] §1"}),
    );
    mcp.ok(
        "create_successor",
        json!({"at": "Hart1995/1", "title": "Second Sec", "body": "More.\n\n来源：[[Hart1995]] §2"}),
    );

    let gui = Gui::connect(scratch.cmd());
    // Seed an untitled cross-Workspace attached subtree and mount Hart1995/1 twice in it.
    let sub1 = gui.conn("create_connection_tree", json!({"workspace": "human", "attached_to": "Hart1995"}));
    let sub1_handle = sub1["tree"].as_str().unwrap().to_owned();
    assert_eq!(sub1_handle, "Hart1995~1");

    let s_a = gui.conn(
        "add_coordinate",
        json!({"tree": &sub1_handle, "parent_coord_id": sub1["root_placement_id"], "edge": "direct", "target_at": "Hart1995/1"}),
    );
    let s_b = gui.conn(
        "add_coordinate",
        json!({"tree": &sub1_handle, "parent_coord_id": s_a["coord_id"], "edge": "direct", "target_at": "Hart1995/1"}),
    );
    let native = gui.conn(
        "create_connection_card",
        json!({"tree": &sub1_handle, "parent_placement_id": s_b["coord_id"], "title": "Synthesis", "body": "Across repeated mounts."}),
    );
    gui.conn(
        "connect_placements",
        json!({
            "tree": &sub1_handle,
            "from_placement_id": s_a["coord_id"],
            "to_placement_id": native["coord_id"],
            "direction": "directed",
            "relation_label": "motivates"
        }),
    );

    // GUI /api/tree?id=Hart1995 exposes target_coord_ids in crossings so book Map jumps directly to crossing stations.
    let book_tree = gui.get("/api/tree?id=Hart1995");
    let occ_coord_id = book_tree["coordinates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["coord"] == "Hart1995/1")
        .unwrap()["coord_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let cross_sub1 = &book_tree["crossings"]["Hart1995~1"];
    assert!(!cross_sub1.is_null(), "crossings must include Hart1995~1: {book_tree}");
    let matching_stations: Vec<&str> = cross_sub1["stations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["target_coord_ids"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id == occ_coord_id.as_str()))
        })
        .filter_map(|s| s["coord_id"].as_str())
        .collect();
    assert_eq!(
        matching_stations.len(),
        2,
        "repeated mount of Hart1995/1 must expose both crossing station IDs via target_coord_ids: {cross_sub1}"
    );

    // Exporting Hart1995~1 keeps literal `~` in folder name and produces single-tree Portable v4.
    let export_res = gui.post("/api/export", &json!({"tree": &sub1_handle}));
    let folder = Path::new(export_res["folder"].as_str().unwrap());
    let folder_name = folder.file_name().unwrap().to_string_lossy();
    assert!(
        folder_name.starts_with("Hart1995~1-"),
        "export folder name must preserve literal `~`: got {folder_name}"
    );
    let data: Value = serde_json::from_slice(&fs::read(folder.join("cards.json")).unwrap()).unwrap();
    assert_eq!(data["format"], "zt-portable-export");
    assert_eq!(data["version"], 4);
    assert_eq!(data["tree"]["root"], "Hart1995~1");
    assert_eq!(data["tree"]["kind"], "connection");
}

#[test]
fn astra_audit_regressions_and_concurrent_allocation() {
    // 1. Concurrent multi-writer subtree allocation on one book produces distinct sequential handles.
    let conc = ScratchBox::up();
    let mut cmcp = conc.mcp(&[]);
    create_book(&mut cmcp, "Conc2025", "Concurrent Allocation");
    drop(cmcp);
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for i in 0..2 {
            let conc_ref = &conc;
            handles.push(scope.spawn(move || {
                let mut m = conc_ref.mcp(&[]);
                let res = m.ok(
                    "create_connection_tree",
                    json!({"attached_to": "Conc2025", "workspace": "agent", "title": format!("Thread {i}")}),
                );
                res["tree"].as_str().unwrap().to_owned()
            }));
        }
        let mut created: Vec<String> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        created.sort();
        assert_eq!(created, vec!["Conc2025~1".to_string(), "Conc2025~2".to_string()]);
    });

    // 2. Permanent Handle resolution in `zt export`, Session `ls`, `--scope literature` bookmarks & capabilities,
    // and strict coordinate resolution on invalid subpath.
    let scratch = ScratchBox::up();
    let mut open_mcp = scratch.mcp(&[]);
    create_book(&mut open_mcp, "Hart1995", "Firms");
    open_mcp.ok(
        "create_successor",
        json!({"at": "Hart1995", "title": "Ch 1", "body": "Body.\n\n来源：[[Hart1995]] §1"}),
    );
    let sub1 = open_mcp.ok("create_connection_tree", json!({"attached_to": "Hart1995", "workspace": "agent"}));
    let sub1_handle = sub1["tree"].as_str().unwrap().to_owned();
    let standalone = open_mcp.ok("create_connection_tree", json!({"workspace": "agent", "title": "Home Line"}));
    let standalone_handle = standalone["tree"].as_str().unwrap().to_owned();
    let native = open_mcp.ok(
        "create_connection_card",
        json!({
            "tree": &sub1_handle,
            "parent_placement_id": sub1["root_placement_id"],
            "title": "Refiled Note",
            "body": "Notes.\n\n来源：[[Hart1995]] §1"
        }),
    );
    let issued_handle = native["address"].as_str().unwrap().to_owned();
    assert_eq!(issued_handle, "Hart1995~1#1");
    let dst = open_mcp.ok(
        "add_coordinate",
        json!({"tree": &standalone_handle, "parent_coord_id": standalone["root_placement_id"], "edge": "direct", "target_at": &issued_handle}),
    );
    confirm_mcp(&mut open_mcp, "refile_card", json!({"at": &issued_handle, "to_coord_id": dst["coord_id"]}));

    // Delete issuer Hart1995~1 completely (its child was refiled into ~1!).
    let gui = Gui::connect(scratch.cmd());
    let del_plan = gui.post("/api/delete", &json!({"at": &sub1_handle}));
    gui.post("/api/delete", &json!({"at": &sub1_handle, "confirm": del_plan["confirm"], "plan_hash": del_plan["plan_hash"]}));

    // `zt export Hart1995~1#1` exports filing Home `~1`, NOT missing `Hart1995~1`!
    let export_out = scratch.cmd()
        .args(["export", &issued_handle])
        .output()
        .expect("run zt export");
    assert!(
        export_out.status.success(),
        "zt export on refiled permanent handle should export ~1: stdout={} stderr={}",
        String::from_utf8_lossy(&export_out.stdout),
        String::from_utf8_lossy(&export_out.stderr)
    );

    // Session `ls` on Hart1995~1#1 lists `~1`, NOT deleted `Hart1995~1`.
    let sess_input = format!("ws agent\ngo {issued_handle}\nls\nq\n");
    let sess_out = scratch.cmd()
        .write_stdin(sess_input)
        .output()
        .expect("run line session");
    let sess_stdout = String::from_utf8_lossy(&sess_out.stdout);
    assert!(
        sess_stdout.contains(&format!("Connection tree {standalone_handle}/0")),
        "Session ls should list filing Home {standalone_handle}, not deleted issuer: {sess_stdout}"
    );

    // Seed Hart1995~2, mount Hart1995/1, add a native Card, then test `--scope literature` style + capability flags + bogus subpath.
    let sub2 = open_mcp.ok("create_connection_tree", json!({"attached_to": "Hart1995", "workspace": "agent"}));
    let sub2_handle = sub2["tree"].as_str().unwrap().to_owned();
    let mounted_book = open_mcp.ok(
        "add_coordinate",
        json!({"tree": &sub2_handle, "parent_coord_id": sub2["root_placement_id"], "edge": "direct", "target_at": "Hart1995/1"}),
    );
    let style = open_mcp.ok("create_card_style", json!({"workspace": "agent", "name": "Warm", "fill": "#fff7ea"}));
    let style_id = style["style"]["style_id"].as_str().unwrap();

    // Bogus subpath `Hart1995~2/not-a-path` must be rejected by get_connection_tree even when `Hart1995~2` exists!
    open_mcp.refused("get_connection_tree", json!({"tree": format!("{sub2_handle}/not-a-path")}));

    let mut lit_mcp = scratch.mcp(&["--scope", "literature"]);
    // Styling Hart1995/1 through its `place:` bookmark inside Hart1995~2 must be refused under --scope literature.
    lit_mcp.refused(
        "add_card_style",
        json!({"at": format!("place:{}", mounted_book["coord_id"].as_str().unwrap()), "style_id": style_id}),
    );

    // Scoped reads under `--scope literature` must report `can_edit_* = false` for Hart1995~2 and its coordinates.
    let listed = lit_mcp.ok("list_connection_trees", json!({"attached_to": "Hart1995"}));
    assert_eq!(listed["trees"][0]["can_edit_tree"], false, "{listed}");
    let got = lit_mcp.ok("get_connection_tree", json!({"tree": &sub2_handle}));
    assert_eq!(got["can_edit_tree"], false, "{got}");
    assert_eq!(got["coordinates"][0]["can_edit_coordinate"], false, "{got}");
    assert_eq!(got["coordinates"][0]["can_edit_card"], false, "{got}");
}

#[test]
fn mc3_a_book_admits_repeated_coordinates_of_its_own_subtree_cards_only() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    create_book(&mut mcp, "Hart1995", "Firms");
    mcp.ok("create_successor", json!({"at": "Hart1995", "title": "Ch 1", "body": "Chapter 1.\n\n来源：[[Hart1995]]"}));
    create_book(&mut mcp, "Other2024", "Another Book");

    let native_in = |mcp: &mut Mcp, tree: Value| -> String {
        let card = mcp.ok(
            "create_connection_card",
            json!({"tree": tree["tree"], "parent_placement_id": tree["root_placement_id"], "edge": "direct",
                   "title": "Original paragraph", "body": "A verbatim paragraph of the source."}),
        );
        card["address"].as_str().expect("handle").to_string()
    };
    let own = mcp.ok("create_connection_tree", json!({"title": "Original text", "attached_to": "Hart1995"}));
    let own_card = native_in(&mut mcp, own);
    let other = mcp.ok("create_connection_tree", json!({"title": "Other text", "attached_to": "Other2024"}));
    let other_card = native_in(&mut mcp, other);
    let standalone = mcp.ok("create_connection_tree", json!({"title": "Standalone"}));
    let standalone_card = native_in(&mut mcp, standalone);

    // A Card filed in the book's own attached subtree takes a Side Coordinate in the book.
    let placed = mcp.ok(
        "add_coordinate",
        json!({"tree": "Hart1995", "parent": "Hart1995/1", "edge": "side", "target_at": &own_card}),
    );
    assert_eq!(placed["coord"], "Hart1995/1|a");
    let coords = mcp.ok("list_coordinates", json!({"at": &own_card}));
    assert_eq!(coords["coordinates"].as_array().map(Vec::len), Some(2), "{coords}");

    // Cards of another book's subtree or of a standalone Connection tree stay foreign.
    for foreign in [&other_card, &standalone_card] {
        let err = mcp
            .refused(
                "add_coordinate",
                json!({"tree": "Hart1995", "parent": "Hart1995/1", "edge": "side", "target_at": foreign}),
            )
            .to_string();
        assert!(err.contains("MC3"), "got: {err}");
    }

    let foreign_mount = mcp.ok("add_coordinate", json!({
        "tree": "~1", "parent": "~1/1", "edge": "side", "target_at": &own_card
    }));
    let err = mcp.refused("delete_card", json!({"at": "Hart1995~1"})).to_string();
    assert!(err.contains("MC3") && err.contains(&own_card), "{err}");
    assert!(err.contains("refile_card") && err.contains("unplace"), "{err}");
    let unchanged = mcp.ok("list_coordinates", json!({"at": &own_card}));
    assert!(unchanged["coordinates"].as_array().unwrap().iter().any(|coord| {
        coord["tree"] == "Hart1995~1" && coord["is_filing"] == true
    }), "{unchanged}");

    let sibling = mcp.ok("create_connection_tree", json!({"title": "More original text", "attached_to": "Hart1995"}));
    assert_eq!(sibling["tree"], "Hart1995~2");
    let admissible = mcp.ok("add_coordinate", json!({
        "tree": sibling["tree"], "parent_coord_id": sibling["root_coord_id"], "edge": "direct", "target_at": &own_card
    }));
    let deleted = confirm_mcp(&mut mcp, "delete_card", json!({"at": "Hart1995~1"}));
    assert_eq!(deleted["applied"], true, "{deleted}");
    let surviving = mcp.ok("list_coordinates", json!({"at": &own_card}));
    let coords = surviving["coordinates"].as_array().unwrap();
    let filing = coords.iter().find(|coord| coord["is_filing"] == true).unwrap();
    assert_eq!(filing["coord_id"], admissible["coord_id"]);
    assert_eq!(filing["home_tree_key"], "Hart1995~2");
    for id in [&placed["coord_id"], &foreign_mount["coord_id"]] {
        assert!(coords.iter().any(|coord| &coord["coord_id"] == id && coord["is_filing"] == false), "{surviving}");
    }
    scratch.cmd().args(["status", "--check-coords"]).assert().success();
}
