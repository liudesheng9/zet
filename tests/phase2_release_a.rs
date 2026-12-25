//! Release A regression coverage through the service and its SQLite archive.
//! Owner: Xingtong Chen

#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use mcp_client::{Mcp, ScratchBox};
use predicates::prelude::*;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

fn confirm(mcp: &mut Mcp, tool: &str, mut args: Value, plan: &Value) -> Value {
    for field in ["confirm", "plan_hash", "expected_revision"] {
        if let Some(value) = plan.get(field).filter(|value| !value.is_null()) {
            args[field] = value.clone();
        }
    }
    mcp.ok(tool, args)
}

fn assert_alias_state(conn: &Connection, handle: &str, home: &str, status: &str, flag: i64) {
    let stored: (String, String, i64) = conn.query_row(
        "SELECT i.last_address, i.status, i.is_handle_aliased
         FROM card_handles h JOIN card_identity i ON i.card_id = h.card_id WHERE h.handle = ?1",
        [handle],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).unwrap();
    assert_eq!(stored, (home.to_owned(), status.to_owned(), flag));
}

#[test]
fn promotion_alias_survives_generation_six_startup_repair_and_move_then_retires() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Filing Tree"}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "Anchor"}));
    mcp.ok("create_connection_tree", json!({"title": "Origin"}));
    let native = mcp.ok("create_connection_card", json!({
        "tree": "~1", "parent_coord": "~1/0", "title": "Native Card", "body": "Body."
    }));
    let handle = "~1#1";
    let source = mcp.ok("create_topic", json!({"title": "Citer", "body": format!("See [[{handle}]].")}));
    let source = source["address"].as_str().unwrap();
    let db_path = scratch.archive_root.join("zt.sqlite3");
    let db = writer::open(&db_path).unwrap();
    let promotion = json!({"at": handle, "to": "0/2"});

    assert_alias_state(&db, handle, handle, "live", 0);
    let plan = mcp.ok("promote_card", promotion.clone());
    assert_eq!(plan["applied"], false);
    assert_alias_state(&db, handle, handle, "live", 0);
    assert_eq!(confirm(&mut mcp, "promote_card", promotion, &plan)["applied"], true);
    assert_alias_state(&db, handle, "0/2", "live", 1);
    drop(mcp);
    drop(db);
    scratch.cmd().arg("down").assert().success();

    let db = writer::open(&db_path).unwrap();
    db.execute_batch(
        "DROP TRIGGER identity_after_handle_insert;
         DROP TRIGGER identity_after_insert;
         DROP TRIGGER identity_after_update;
         DROP TRIGGER identity_before_delete;
         DROP INDEX live_handle_aliases;
         DROP INDEX cards_hub_register;
         ALTER TABLE card_identity DROP COLUMN is_handle_aliased;
         CREATE TRIGGER identity_after_update AFTER UPDATE OF location, citation_key, text ON cards
         BEGIN
             UPDATE card_identity SET last_address = coalesce(NEW.location, NEW.citation_key)
             WHERE card_row = NEW.row_id;
         END;
         CREATE TRIGGER identity_before_delete BEFORE DELETE ON cards
         BEGIN
             UPDATE card_identity SET status = 'retired', card_row = NULL, filing_coord_id = NULL,
                 retired_at_rev = 1 + (SELECT CAST(value AS INTEGER) FROM metadata WHERE key = 'archive_revision')
             WHERE card_row = OLD.row_id;
         END;",
    ).unwrap();
    let generation: String = db.query_row(
        "SELECT value FROM metadata WHERE key = 'coordinates_schema_version'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(generation, "6");
    drop(db);

    scratch.cmd().arg("up").assert().success();
    let db = writer::open(&db_path).unwrap();
    assert_alias_state(&db, handle, "0/2", "live", 1);
    let index_present: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'cards_hub_register')",
        [], |r| r.get(0),
    ).unwrap();
    assert!(index_present);
    let mut mcp = scratch.mcp(&[]);
    let target = mcp.ok("get_card", json!({"at": "0/2"}));
    assert!(target["inbound"].as_array().unwrap().iter().any(|link| link["address"] == source), "{target}");

    let movement = json!({"at": "0/2", "to": "0/1|a"});
    let plan = mcp.ok("move_card", movement.clone());
    confirm(&mut mcp, "move_card", movement, &plan);
    assert_alias_state(&db, handle, "0/1|a", "live", 1);
    let target = mcp.ok("get_card", json!({"at": handle}));
    assert_eq!(target["address"], "0/1|a");
    assert!(target["inbound"].as_array().unwrap().iter().any(|link| link["address"] == source), "{target}");

    scratch.cmd().args(["status", "--check-coords"]).assert().success();
    db.execute(
        "UPDATE card_identity SET is_handle_aliased = 0 WHERE card_id = ?1",
        [native["card_id"].as_str().unwrap()],
    ).unwrap();
    scratch.cmd().args(["status", "--check-coords"]).assert().failure()
        .stdout(predicate::str::contains("handle_alias_flag_mismatch"));
    db.execute(
        "UPDATE card_identity SET is_handle_aliased = 1 WHERE card_id = ?1",
        [native["card_id"].as_str().unwrap()],
    ).unwrap();

    let deletion = json!({"card_id": native["card_id"]});
    let plan = mcp.ok("delete_card", deletion.clone());
    assert_eq!(confirm(&mut mcp, "delete_card", deletion, &plan)["applied"], true);
    assert_alias_state(&db, handle, "0/1|a", "retired", 0);
    let citer = mcp.ok("get_card", json!({"at": source}));
    assert!(citer["outbound"].as_array().unwrap().iter().any(|link| link["broken"] == true), "{citer}");
    scratch.cmd().args(["status", "--check-coords"]).assert().success();
}

#[test]
fn term_faults_stay_in_the_selected_tree_while_valid_inbound_uses_remain_global() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    for key in ["foo", "foo2", "foo-bar"] {
        mcp.ok("create_literature", json!({"bibtex": format!("@book{{{key}, title={{{key}}}}}")}));
        mcp.ok("create_successor", json!({"at": key, "title": "Chapter"}));
    }
    let list = mcp.ok("create_successor", json!({
        "at": "foo/1", "kind": "side", "type": "term", "title": "术语表",
        "body": "| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | | 双方都不改变策略 | §1 |"
    }));
    let list = list["address"].as_str().unwrap();
    let head = mcp.ok("create_successor", json!({
        "at": list, "kind": "side", "type": "term", "term": "均衡", "title": "均衡"
    }));
    let head = head["address"].as_str().unwrap();

    let db = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    for (at, body) in [
        ("foo", "[[失效@foo/999]]".to_string()),
        ("foo/1", "[[失效@foo/999]] [[失效@foo/999]]".to_string()),
        ("foo2/1", format!("[[均衡@{head}]] [[失效@foo2/999]]")),
        ("foo-bar/1", "[[失效@foo-bar/999]]".to_string()),
    ] {
        db.execute(
            "UPDATE cards SET text = ?2 WHERE location = ?1 OR citation_key = ?1",
            rusqlite::params![at, format!("# Chapter\n\n{body}\n")],
        ).unwrap();
    }
    drop(db);
    scratch.cmd().arg("reindex").assert().success();

    let report = mcp.ok("get_terms", json!({"at": list}));
    let faults = report["faults"].as_array().unwrap().iter()
        .filter(|fault| fault["fault"] == "term_link_target")
        .map(|fault| (fault["source"].as_str().unwrap(), fault["target"].as_str().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(faults, [("foo", "foo/999"), ("foo/1", "foo/999"), ("foo/1", "foo/999")]);
    let uses = report["uses"].as_array().unwrap();
    assert_eq!(uses.len(), 1, "{report}");
    assert_eq!(uses[0]["source"], "foo2/1");
    assert_eq!(uses[0]["target"], head);
}

#[test]
fn a_daemon_panic_and_the_following_restart_report_the_same_launch_metadata() {
    let scratch = ScratchBox::up();
    scratch.cmd().arg("down").assert().success();
    let mut launcher = Command::new(env!("CARGO_BIN_EXE_zt"))
        .arg("up")
        .env("ZT_CONFIG_DIR", &scratch.config_dir)
        .env("ZT_GUI_PORT", "0")
        .env("ZT_MCP_OWNED_JOB", "fixture")
        .env("ZT_DAEMON_TEST_FAULT", "panic")
        .spawn().unwrap();
    let parent_pid = launcher.id();
    assert!(launcher.wait().unwrap().success());

    let run_path = scratch.archive_root.join("zt.daemon.run");
    let deadline = Instant::now() + Duration::from_secs(10);
    let run = loop {
        let run: Value = serde_json::from_str(&fs::read_to_string(&run_path).unwrap()).unwrap();
        if run["panicked"].is_u64() {
            break run;
        }
        assert!(Instant::now() < deadline, "daemon did not record its panic");
        std::thread::sleep(Duration::from_millis(25));
    };
    assert_eq!(run["parent_pid"], parent_pid);
    assert_eq!(run["zt_mcp_owned_job"], "fixture");

    let log_path = scratch.archive_root.join("zt.log");
    scratch.cmd().arg("up").assert().success();
    let log = fs::read_to_string(log_path).unwrap();
    for prefix in ["daemon panic:", "daemon abnormal exit:"] {
        let line = log.lines().find(|line| line.contains(prefix)).expect(prefix);
        assert!(line.contains(&format!("parent_pid={parent_pid}")), "{line}");
        assert!(line.contains("zt_mcp_owned_job=fixture") && line.contains("exit_code=none"), "{line}");
    }
}
