//! Deferred foreign-key checks for identified batch previews.
//! Owner: Xingtong Chen

#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use mcp_client::{Mcp, ScratchBox};
use rusqlite::Connection;
use serde_json::{Value, json};

fn item(index: usize, key: &str, tool: &str, arguments: Value) -> Value {
    json!({
        "op_key": format!("fk/preview/1/write/{key}"),
        "client_ref": index.to_string(),
        "tool": tool,
        "arguments": arguments,
    })
}

fn topic(mcp: &mut Mcp, title: &str) -> String {
    mcp.ok("create_topic", json!({"title": title}))["address"]
        .as_str()
        .expect("Topic address")
        .to_string()
}

fn archive(scratch: &ScratchBox) -> Connection {
    writer::open(scratch.archive_root.join("zt.sqlite3")).expect("open scratch archive")
}

fn stored_state(conn: &Connection) -> String {
    conn.query_row(
        "SELECT json_array(
             (SELECT value FROM metadata WHERE key = 'archive_revision'),
             (SELECT count(*) FROM cards),
             (SELECT count(*) FROM card_identity),
             (SELECT count(*) FROM coordinates),
             (SELECT count(*) FROM coordinate_edges),
             (SELECT count(*) FROM applied_ops)
         )",
        [],
        |r| r.get(0),
    )
    .expect("read stored state")
}

fn add_unrelated_broken_edge(conn: &Connection, root: &str) {
    // An invalid edge in another Tree distinguishes the full scan from a scoped check.
    conn.pragma_update(None, "foreign_keys", "OFF")
        .expect("allow the fixture's dangling edge");
    let inserted = conn
        .execute(
            "INSERT INTO coordinate_edges (
                 connection_id, tree_id, from_coord_id, to_coord_id, direction,
                 created_by, created_at_rev, updated_by, updated_at_rev
             )
             SELECT 'unrelated-edge', c.tree_id, c.coord_id, 'missing-endpoint', 'directed',
                    'owner', 0, 'owner', 0
             FROM card_identity AS i JOIN coordinates AS c ON c.coord_id = i.filing_coord_id
             WHERE i.last_address = ?1",
            [root],
        )
        .expect("insert unrelated edge");
    assert_eq!(inserted, 1);
    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("restore SQLite enforcement");
}

#[test]
fn edit_previews_skip_unrelated_foreign_keys_and_leave_the_card_unchanged() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let root = topic(&mut mcp, "Edited Topic");
    let unrelated = topic(&mut mcp, "Unrelated Topic");
    let seed = item(
        0,
        "seed",
        "create_successor",
        json!({"at": root, "title": "Original Card"}),
    );
    let committed = mcp.ok("apply_batch", json!({"items": [seed.clone()]}));
    let at = &committed["results"][0]["result"]["address"];
    let original = mcp.ok("get_card", json!({"at": at}));
    let conn = archive(&scratch);
    add_unrelated_broken_edge(&conn, &unrelated);
    let before = stored_state(&conn);
    let edit = item(
        0,
        "edit",
        "edit_card",
        json!({
            "at": at, "title": "Edited Card", "body": "The revised text explains the result.",
            "base_receipt": seed["op_key"],
        }),
    );

    for field in ["items", "preview_items"] {
        let draft = mcp.ok("apply_batch", json!({(field): [edit.clone()], "preview": true}));
        assert_eq!(draft["complete"], true, "{draft}");
        assert_eq!(draft["applied"], false, "{draft}");
        assert_eq!(draft["cards"][0]["title"], "Edited Card", "{draft}");
        assert_eq!(stored_state(&conn), before);
        assert_eq!(mcp.ok("get_card", json!({"at": at})), original);
    }
}

#[test]
fn successor_previews_roll_back_fresh_cards_and_exclude_refusals_and_replays() {
    let scratch = ScratchBox::up();
    let mut open = scratch.mcp(&[]);
    let allowed = topic(&mut open, "Allowed Topic");
    let outside = topic(&mut open, "Outside Topic");
    let replay_root = topic(&mut open, "Earlier Work");
    let replay = item(
        0,
        "earlier",
        "create_successor",
        json!({"at": replay_root, "title": "Earlier Card"}),
    );
    let committed = open.ok("apply_batch", json!({"items": [replay.clone()]}));
    let replayed_id = committed["results"][0]["result"]["card_id"]
        .as_str()
        .expect("committed Card ID");
    let list = scratch.list_file("allowed.txt", &[&allowed, &replay_root]);
    let mut scoped = scratch.mcp(&["--allow", &list]);
    let conn = archive(&scratch);
    let before = stored_state(&conn);
    let fresh = |index| {
        item(
            index,
            "fresh",
            "create_successor",
            json!({"at": allowed, "title": "Fresh successor"}),
        )
    };

    let draft = scoped.ok("apply_batch", json!({"items": [fresh(0)], "preview": true}));
    assert_eq!(draft["complete"], true, "{draft}");
    assert_eq!(draft["results"][0]["replayed"], false, "{draft}");
    let address = &draft["results"][0]["result"]["address"];
    assert!(address.is_string(), "{draft}");
    assert_eq!(stored_state(&conn), before);

    // The old receipt can replay even though its Card has a pre-existing filing defect.
    conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
    assert_eq!(
        conn.execute(
            "UPDATE card_identity SET filing_coord_id = 'missing-filing' WHERE card_id = ?1",
            [replayed_id],
        )
        .unwrap(),
        1,
    );
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let refused = item(
        1,
        "refused",
        "create_successor",
        json!({"at": outside, "title": "Outside"}),
    );
    let mixed = scoped.ok(
        "apply_batch",
        json!({"preview_items": [replay, refused, fresh(2)], "preview": true, "lean": true}),
    );
    assert_eq!(mixed["complete"], false, "{mixed}");
    assert_eq!(
        mixed["scan"],
        json!({"items": 3, "checked": 2, "refused": 1, "blocked": 0}),
        "{mixed}",
    );
    assert_eq!(
        mixed["refusals"][0]["refusal"]["error"], "scope_refused",
        "{mixed}",
    );
    assert_eq!(mixed["results"][0]["replayed"], true, "{mixed}");
    assert_eq!(mixed["results"][1]["index"], 2, "{mixed}");
    assert_eq!(&mixed["results"][1]["result"]["address"], address, "{mixed}");
    assert_eq!(stored_state(&conn), before);
}

#[test]
fn a_fresh_successors_broken_filing_fails_preview_and_commit() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let root = topic(&mut mcp, "Topic");
    let conn = archive(&scratch);
    conn.execute_batch(
        "CREATE TRIGGER break_preview_filing AFTER INSERT ON coordinates WHEN NEW.edge = 'direct'
         BEGIN
             UPDATE card_identity SET filing_coord_id = 'missing-filing'
             WHERE card_id = NEW.card_id;
         END;",
    )
    .expect("install fixture trigger");
    let before = stored_state(&conn);
    let create = item(
        0,
        "broken",
        "create_successor",
        json!({"at": root, "title": "Broken Card"}),
    );

    for field in ["items", "preview_items"] {
        let error = mcp.refused(
            "apply_batch",
            json!({(field): [create.clone()], "preview": true, "lean": true}),
        );
        let message = error["error"].as_str().expect("preview error");
        assert!(
            message.contains("preview foreign-key violation in card_identity"),
            "{error}",
        );
        assert!(message.contains("filing_coord_id"), "{error}");
        assert_eq!(stored_state(&conn), before);
    }

    let error = mcp.refused("apply_batch", json!({"items": [create]}));
    assert!(
        error["error"]
            .as_str()
            .unwrap()
            .contains("FOREIGN KEY constraint failed"),
        "{error}",
    );
    assert_eq!(stored_state(&conn), before);
}

#[test]
fn structural_previews_and_unconfirmed_plans_check_untouched_edges() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let root = topic(&mut mcp, "Reorganized Topic");
    let unrelated = topic(&mut mcp, "Unrelated Topic");
    let direct = mcp.ok("create_successor", json!({"at": root, "title": "Direct Card"}));
    let parent = &direct["address"];
    let side = mcp.ok(
        "create_successor",
        json!({"at": parent, "kind": "side", "title": "Side Card"}),
    );
    let sibling = &side["address"];
    let conn = archive(&scratch);
    add_unrelated_broken_edge(&conn, &unrelated);
    let before = stored_state(&conn);
    let delete = item(0, "delete", "delete_card", json!({"at": sibling}));
    let insert = item(
        0,
        "shift",
        "create_successor",
        json!({"at": parent, "kind": "side", "before": sibling, "title": "Inserted Card"}),
    );

    for request in [
        json!({"items": [delete.clone()], "preview": true}),
        json!({"items": [delete]}),
        json!({"items": [insert.clone()], "preview": true}),
        json!({"preview_items": [insert], "preview": true}),
    ] {
        let error = mcp.refused("apply_batch", request);
        assert!(
            error["error"]
                .as_str()
                .unwrap()
                .contains("preview foreign-key violation in coordinate_edges"),
            "{error}",
        );
        assert_eq!(stored_state(&conn), before);
    }
}
