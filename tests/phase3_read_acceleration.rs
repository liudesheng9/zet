//! Phase 3A read RPC contracts through the real MCP server.
//! Owner: Xingtong Chen

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;
#[path = "support/writer.rs"]
mod writer;

use gui_client::Gui;
use mcp_client::{Mcp, ScratchBox};
use serde_json::{Value, json};

fn address(card: &Value) -> &str {
    card["address"].as_str().unwrap()
}

fn successor(mcp: &mut Mcp, at: &str, mut args: Value) -> String {
    args["at"] = json!(at);
    address(&mcp.ok("create_successor", args)).to_owned()
}

fn delete(mcp: &mut Mcp, at: &str) {
    let plan = mcp.ok("delete_card", json!({"at": at}));
    let result = mcp.ok("delete_card", json!({"at": at, "confirm": plan["confirm"]}));
    assert_eq!(result["applied"], true, "{result}");
}

#[test]
fn list_hubs_preserves_empty_and_nonempty_workspace_reports() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let gui = Gui::connect(scratch.cmd());
    let human = gui.post("/api/create", &json!({
        "kind": "topic", "workspace": "human", "text": "# Human Topic\n\nBody."
    }));
    let human_tree = address(&human).split_once('/').unwrap().0;
    let human_card = gui.post("/api/create", &json!({
        "kind": "direct", "at": address(&human), "text": "# Human member\n\nBody."
    }));
    let limits = json!({
        "max_groups": 4, "max_lines": 19, "min_reason": 3,
        "topic_min": 1, "line_min": 9, "neighbour_links": 2
    });
    let list = |mcp: &mut Mcp, workspace: &str| {
        let mut args = limits.clone();
        args["workspace"] = json!(workspace);
        mcp.ok("list_hubs", args)
    };
    assert_eq!(list(&mut mcp, "agent"), json!({
        "workspace": "agent", "limits": limits, "counts": {}, "hubs": [],
        "entries": [], "missing": []
    }));
    let human_report = list(&mut mcp, "human");
    assert_eq!(human_report, json!({
        "workspace": "human", "limits": limits, "counts": {}, "hubs": [],
        "entries": [], "missing": [{
            "level": "topic", "tree": human_tree, "anchor": address(&human_card),
            "title": "Human Topic", "cards": 1
        }]
    }));
    let mut expected_all = human_report;
    expected_all["workspace"] = Value::Null;
    assert_eq!(list(&mut mcp, "all"), expected_all);

    mcp.ok("create_literature", json!({"bibtex": "@book{HubBook,title={Hub Book}}"}));
    let member = successor(&mut mcp, "HubBook", json!({"title": "Member"}));
    let hub = successor(&mut mcp, &member, json!({
        "kind": "side", "title": "Hub", "body": format!("## Group\n\n- [[{member}]]：member reason.")
    }));
    // A stored Hub in a Literature tree exercises the Hub probe independently of Topics.
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    conn.execute("UPDATE cards SET card_type = 'hub', hub_level = 'line' WHERE location = ?1", [&hub]).unwrap();
    drop(conn);
    let agent_report = list(&mut mcp, "agent");
    assert_eq!(agent_report["counts"], json!({"line": 1}));
    assert_eq!(agent_report["hubs"][0]["address"], hub);
    assert_eq!(agent_report["missing"], json!([{"level": "register", "workspace": "agent"}]));
    let all_report = list(&mut mcp, "all");
    assert_eq!(all_report["hubs"], agent_report["hubs"]);
    assert!(all_report["missing"].as_array().unwrap().iter()
        .any(|row| row["tree"] == human_tree && row["level"] == "topic"));
    let mut args = limits.clone();
    args["at"] = json!(hub);
    let report = mcp.ok("get_hub", args);
    assert_eq!(report["address"], hub);
    assert_eq!(report["anchor"], member);
    assert_eq!(report["level"], "line");
    assert_eq!(report["limits"], limits);
    assert_eq!(report["lines"].as_array().unwrap().len(), 1);
    assert_eq!(report["lines"][0]["address"], member);
    assert_eq!(report["lines"][0]["exists"], true);
    let non_hub = mcp.refused("get_hub", json!({"at": member}));
    assert!(non_hub["error"].as_str().unwrap().contains("is not a Hub Card"));
}

#[test]
fn export_titles_keeps_model_levels_natural_order_and_lock_facts() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let root = mcp.ok("create_topic", json!({"title": "Models"}));
    let root = address(&root);
    let tree = root.split_once('/').unwrap().0;
    let pin = mcp.ok("create_topic", json!({"title": "Pinned target"}));
    let pin = address(&pin);
    let first = successor(&mut mcp, root, json!({"title": "First", "body": format!("See [[{pin}]].")}));
    let mut levels = Vec::new();
    for level in [Some("empirical"), Some("formal"), Some("concept"), None] {
        let mut args = json!({"kind": "side", "title": level.unwrap_or("Unclassified"), "type": "model"});
        if let Some(level) = level {
            args["level"] = json!(level);
        }
        let model = successor(&mut mcp, &first, args);
        levels.push((model, level));
    }
    let mut direct = first.clone();
    for number in 2..=10 {
        direct = successor(&mut mcp, &direct, json!({"title": format!("Card {number}")}));
    }
    let gui = Gui::connect(scratch.cmd());
    let lock = gui.lock(root);
    let all = mcp.ok("export_titles", json!({}));
    let scoped = mcp.ok("export_titles", json!({"tree": tree}));
    let scoped_rows = scoped["titles"].as_array().unwrap();
    let matching: Vec<_> = all["titles"].as_array().unwrap().iter()
        .filter(|row| row["tree"] == tree).cloned().collect();
    assert_eq!(&matching, scoped_rows);
    assert_eq!(scoped["archive_revision"], all["archive_revision"]);
    assert_eq!(scoped["archive_identity"], all["archive_identity"]);
    assert_eq!(all["archive_identity"]["id"].as_str().unwrap().len(), 32);
    assert!(all["archive_identity"]["path"].is_string());
    assert_eq!(scoped["complete"], true);
    assert_eq!(scoped["count"], scoped_rows.len());
    let row_at = |at: &str| all["titles"].as_array().unwrap().iter()
        .find(|row| address(row) == at).unwrap();
    for (at, level) in &levels {
        let row = row_at(at);
        assert_eq!(row["type"], "model");
        assert_eq!(row.get("level"), Some(&json!(level)));
        assert_eq!(row["lock"]["lock_id"], lock["lock_id"]);
        assert_eq!(row["lock"]["tree"], root);
    }
    assert!(row_at(&first).get("level").is_none());
    assert!(row_at(pin).get("level").is_none());
    assert_eq!(row_at(pin)["lock"], Value::Null);
    assert_eq!(row_at(pin)["pinned_by"], json!([root]));
    let pin_tree = pin.split_once('/').unwrap().0;
    assert_eq!(mcp.ok("export_titles", json!({"tree": pin_tree}))["titles"], json!([row_at(pin)]));
    let expected_addresses: Vec<_> = std::iter::once(root.to_owned())
        .chain(std::iter::once(first))
        .chain(levels.into_iter().map(|(at, _)| at))
        .chain((2..=10).map(|n| format!("{tree}/{n}")))
        .collect();
    assert_eq!(
        scoped_rows.iter().map(address).collect::<Vec<_>>(),
        expected_addresses.iter().map(String::as_str).collect::<Vec<_>>(),
    );
}

#[test]
fn broken_links_preserve_occurrences_term_heads_handles_and_workspace_scope() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let agent = mcp.ok("create_topic", json!({"title": "Agent source"}));
    let agent = address(&agent);
    let tree = agent.split_once('/').unwrap().0;
    let gui = Gui::connect(scratch.cmd());
    let human = gui.post("/api/create", &json!({
        "kind": "topic", "workspace": "human", "text": "# Human source\n\nBody."
    }));
    let human = address(&human);

    mcp.ok("create_literature", json!({"bibtex": "@book{Terms,title={Terms}}"}));
    let idea = successor(&mut mcp, "Terms", json!({"title": "Idea"}));
    let list = successor(&mut mcp, &idea, json!({
        "kind": "side", "title": "术语表：测试", "type": "term",
        "body": "## 术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | 平衡 | 双方都不改变策略 | §1.1 |"
    }));
    let head = successor(&mut mcp, &list, json!({
        "kind": "side", "title": "均衡", "type": "term", "term": "均衡"
    }));
    let part = successor(&mut mcp, &head, json!({
        "title": "Term part", "type": "term", "term": "均衡", "body": "扩展定义。"
    }));
    let unfiled = successor(&mut mcp, &idea, json!({"kind": "side", "title": "Unfiled term"}));
    let empty_head = successor(&mut mcp, &list, json!({"kind": "side", "title": "Empty head"}));
    let empty_nonhead = successor(&mut mcp, &empty_head, json!({"kind": "side", "title": "Empty non-head"}));

    successor(&mut mcp, agent, json!({"title": "Promotion anchor"}));
    let origin = mcp.ok("create_connection_tree", json!({"title": "Origin"}));
    let native = mcp.ok("create_connection_card", json!({
        "tree": origin["tree"], "parent_coord_id": origin["root_coord_id"], "title": "Promoted Idea"
    }));
    let live = address(&native);
    let home = format!("{tree}/2");
    let plan = mcp.ok("promote_card", json!({"at": live, "to": home}));
    assert_eq!(mcp.ok("promote_card", json!({
        "at": live, "to": home, "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
        "expected_revision": plan["expected_revision"]
    }))["applied"], true);
    assert_eq!(mcp.ok("get_card", json!({"at": live}))["address"], home);
    let doomed = mcp.ok("create_connection_tree", json!({"title": "Doomed"}));
    let native = mcp.ok("create_connection_card", json!({
        "tree": doomed["tree"], "parent_coord_id": doomed["root_coord_id"], "title": "To retire"
    }));
    let retired = address(&native);
    delete(&mut mcp, doomed["tree"].as_str().unwrap());

    // Seed retained occurrences whose targets would be rejected by the current writer.
    let mut conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    conn.pragma_update(None, "ignore_check_constraints", true).unwrap();
    let tx = conn.transaction().unwrap();
    for (at, name) in [
        (&unfiled, "Unfiled"), (&empty_head, ""), (&empty_nonhead, ""),
    ] {
        assert_eq!(tx.execute(
            "UPDATE cards SET card_type = 'term', term_name = ?1 WHERE location = ?2",
            rusqlite::params![name, at],
        ).unwrap(), 1);
    }
    let seed = |source: &str, title: &str, workspace: &str,
                links: &[(&str, Option<&str>, Option<&str>)]| {
        let mut expected = Vec::new();
        let mut body = String::new();
        for (ord, &(target, label, reason)) in links.iter().enumerate() {
            let line = match label {
                Some(label) => format!("Occurrence {ord}: [[{label}@{target}]]."),
                None => format!("Occurrence {ord}: [[{target}]]."),
            };
            body.push_str(&line);
            body.push_str("\n\n");
            tx.execute(
                "INSERT INTO links(source, ord, target, kind) VALUES(?1, ?2, ?3, ?4)",
                rusqlite::params![source, ord, target, label.map(|_| "term")],
            ).unwrap();
            if let Some(reason) = reason {
                expected.push(json!({
                    "source": source, "title": title, "workspace": workspace, "target": target,
                    "label": label, "line": line, "reason": reason
                }));
            }
        }
        assert_eq!(tx.execute(
            "UPDATE cards SET text = ?1 WHERE location = ?2",
            rusqlite::params![format!("# {title}\n\n{body}"), source],
        ).unwrap(), 1);
        expected
    };
    let expected_agent = seed(agent, "Agent source", "agent", &[
        ("999/1", None, Some("missing")),
        (&head, Some("均衡"), None),
        (&empty_head, Some("Empty"), None),
        (&list, None, None),
        (&list, Some("List"), Some("not_head")),
        (&part, Some("Part"), Some("not_head")),
        (&idea, Some("Idea"), Some("not_head")),
        (&unfiled, Some("Unfiled"), Some("not_head")),
        (&empty_nonhead, Some("Empty child"), Some("not_head")),
        (live, None, None),
        (retired, None, Some("missing")),
        ("999/1", Some("Missing term"), Some("missing")),
        ("999/1", None, Some("missing")),
        ("MissingBook", None, Some("missing")),
    ]);
    let expected_human = seed(human, "Human source", "human", &[
        (&head, Some("均衡"), None),
        ("MissingBook", None, Some("missing")),
    ]);
    tx.commit().unwrap();
    let tree_reply = mcp.ok("get_tree", json!({"tree": tree}));
    let all = mcp.ok("list_broken_links", json!({}));
    assert!(!all["archive_identity"].is_null(), "{all}");
    assert!(all["archive_revision"].as_u64().is_some(), "{all}");
    assert_eq!(all["archive_identity"], tree_reply["archive_identity"]);
    assert_eq!(all["archive_revision"], tree_reply["archive_revision"]);
    for (workspace, expected) in [("agent", &expected_agent), ("human", &expected_human)] {
        assert_eq!(
            mcp.ok("list_broken_links", json!({"workspace": workspace})),
            json!({
                "broken": expected,
                "archive_identity": all["archive_identity"],
                "archive_revision": all["archive_revision"],
            }),
        );
    }
    let mut expected_all = expected_agent;
    expected_all.extend(expected_human);
    expected_all.sort_by_cached_key(|row| row["source"].as_str().unwrap().to_owned());
    assert_eq!(all, json!({
        "broken": expected_all,
        "archive_identity": tree_reply["archive_identity"],
        "archive_revision": tree_reply["archive_revision"],
    }));

    let mut agent_only = all.clone();
    agent_only["broken"].as_array_mut().unwrap().retain(|row| row["source"] == agent);
    assert_eq!(mcp.ok("list_broken_links", json!({"tree": tree})), agent_only);
    assert_eq!(mcp.ok("list_broken_links", json!({"sources": [agent, agent]})), agent_only);
    assert_eq!(mcp.ok("list_broken_links", json!({"tree": tree, "sources": [agent, human]})), agent_only);
    assert_eq!(mcp.ok("list_broken_links", json!({"sources": []}))["broken"], json!([]));

    conn.execute("UPDATE links SET ord = 100 WHERE source = ?1 AND ord = 0", [agent]).unwrap();
    let drift = mcp.refused("list_broken_links", json!({}));
    assert!(drift["error"].as_str().unwrap().contains("Link index drift"), "{drift}");
    let mut human_only = all;
    human_only["broken"].as_array_mut().unwrap().retain(|row| row["source"] == human);
    assert_eq!(mcp.ok("list_broken_links", json!({"sources": [human]})), human_only);
}

#[test]
fn broken_links_report_missing_mounts_without_broken_textual_links() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Evidence,title={Evidence}}"}));
    let outside = successor(&mut mcp, "Evidence", json!({"title": "Mounted Card"}));
    let root = mcp.ok("create_topic", json!({"title": "Mount host"}));
    let root = address(&root);
    let tree = root.split_once('/').unwrap().0;
    let anchor = successor(&mut mcp, root, json!({"title": "Anchor"}));
    let coordinates = mcp.ok("get_tree_coordinates", json!({"tree": tree}));
    let parent = coordinates["coordinates"].as_array().unwrap().iter()
        .find(|row| row["coord"] == anchor).unwrap();
    let mount = mcp.ok("add_coordinate", json!({
        "tree": tree, "parent_coord_id": parent["coord_id"], "edge": "side", "target_at": outside
    }));
    delete(&mut mcp, &outside);
    let all = mcp.ok("list_broken_links", json!({}));
    assert_eq!(all["broken"], json!([]));
    let mounts = all["missing_mounts"].as_array().unwrap();
    assert_eq!(mounts.len(), 1, "{all}");
    assert_eq!(mounts[0]["coord_id"], mount["coord_id"]);
    assert_eq!(mounts[0]["host"], root);
    assert_eq!(mounts[0]["last_address"], outside);
    assert_eq!(mcp.ok("list_broken_links", json!({"workspace": "agent"})), all);
    assert_eq!(mcp.ok("list_broken_links", json!({"tree": tree})), all);
    assert_eq!(mcp.ok("list_broken_links", json!({"sources": [format!("place:{}", mount["coord_id"].as_str().unwrap())]})), all);
    assert!(mcp.ok("list_broken_links", json!({"tree": "Evidence"})).get("missing_mounts").is_none());
    assert_eq!(mcp.ok("list_broken_links", json!({"workspace": "human"})), json!({
        "broken": [],
        "archive_identity": all["archive_identity"],
        "archive_revision": all["archive_revision"],
    }));
}

#[test]
fn book_audit_edges_defaults_to_workspace_facts_and_can_omit_them() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    for key in ["Audit", "Peer"] {
        mcp.ok("create_literature", json!({"bibtex": format!("@book{{{key},title={{{key}}}}}")}));
    }
    successor(&mut mcp, "Audit", json!({"title": "Anchor", "body": "See [[Peer]]."}));
    let cited_list = successor(&mut mcp, "Audit/1", json!({
        "kind": "side", "type": "cited", "title": "References",
        "body": "本卡是《Audit》的参考文献表。\n\n| 编号 | 文献 | 年份 | 引用处 | 关系 |\n| --- | --- | --- | --- | --- |\n| 1 | Example work | 2020 | §1 | 背景 |\n\n来源：[[Audit]] 参考文献"
    }));
    let cited_work = successor(&mut mcp, &cited_list, json!({
        "kind": "side", "type": "cited", "title": "Example work",
        "body": "文献：Example work\n\n## 为什么引用\n\n它介绍了研究背景。\n\n来源：[[Audit]] 参考文献第 1 条"
    }));
    let default = mcp.ok("book_audit_edges", json!({"tree": "Audit"}));
    let full = mcp.ok("book_audit_edges", json!({"tree": "Audit", "include_workspace_facts": true}));
    assert_eq!(default, full);
    assert!(full.get("workspace_facts_omitted").is_none());
    assert_eq!(full["cited_list_addresses"], json!([cited_list]));
    let fields = [
        "structure_candidates", "prose_structure_addresses", "named_term_addresses",
        "cited_list_addresses", "unattributed_inbound",
    ];
    assert!(fields.iter().all(|&field| full.get(field).is_some()), "{full}");
    assert!(full["edges"].as_array().unwrap().iter()
        .any(|edge| edge["source"] == "Audit/1" && edge["target"] == "Peer"));
    assert_eq!(full["external_endpoints"][0]["address"], "Peer");
    let incident = json!({
        "archive_revision": full["archive_revision"], "archive_identity": full["archive_identity"],
        "tree": "Audit", "edges": full["edges"], "external_endpoints": full["external_endpoints"],
        "workspace_facts_omitted": true
    });
    let read_incident = |mcp: &mut Mcp| {
        mcp.ok("book_audit_edges", json!({"tree": "Audit", "include_workspace_facts": false}))
    };
    assert_eq!(read_incident(&mut mcp), incident);

    // An unreadable Cited Card lacking the markers is outside the body prefilter.
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    conn.execute("UPDATE cards SET text = '文献 only' WHERE location = ?1", [&cited_work]).unwrap();
    assert_eq!(mcp.ok("book_audit_edges", json!({"tree": "Audit"})), full);
    // With both markers, the full projection parses this body. The incident projection bypasses it.
    conn.execute("UPDATE cards SET text = '编号 文献' WHERE location = ?1", [&cited_work]).unwrap();
    assert!(mcp.refused("book_audit_edges", json!({"tree": "Audit"}))["error"]
        .as_str().unwrap().contains(&cited_work));
    assert_eq!(read_incident(&mut mcp), incident);
}

#[test]
fn book_audit_edges_advertises_and_requires_a_boolean_workspace_facts_flag() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let tools = mcp.request("tools/list", json!({}));
    let tool = tools["result"]["tools"].as_array().unwrap().iter()
        .find(|tool| tool["name"] == "book_audit_edges").unwrap();
    let schema = &tool["inputSchema"];
    let flag = &schema["properties"]["include_workspace_facts"];
    assert_eq!(flag["type"], "boolean");
    assert_eq!(flag["default"], true);
    assert_eq!(schema["required"], json!(["tree"]));
    for value in [Value::Null, json!("false"), json!(0)] {
        let error = mcp.refused("book_audit_edges", json!({
            "tree": "Audit", "include_workspace_facts": value
        }));
        assert_eq!(error["error"], "argument `include_workspace_facts` must be a boolean");
    }
}

#[test]
fn export_corpus_pages_by_row_id_under_the_serialized_byte_limit() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let empty = mcp.ok("export_corpus", json!({"profile":"link_corpus"}));
    assert_eq!(empty["total"], 0);
    assert_eq!(empty["rows"], json!([]));
    assert_eq!(empty["complete"], true);
    assert!(empty["next_cursor"].is_null());
    let gui = Gui::connect(scratch.cmd());
    let human = gui.post("/api/literature", &json!({"workspace":"human",
        "bibtex":"@book{HumanBook,title={Human Book}}", "text":"# Human Book\n\nHuman excerpt."}));
    assert_eq!(human["address"], "HumanBook");
    for key in ["Zulu", "Alpha", "Middle"] {
        mcp.ok("create_literature", json!({"bibtex": format!("@book{{{key},title={{{key}}}}}")}));
        successor(&mut mcp, key, json!({"title":"Member", "body":"非 ASCII 内容".repeat(25)}));
    }
    mcp.ok("create_topic", json!({"title":"Topic"}));
    let connection = mcp.ok("create_connection_tree", json!({"title":"Unexported"}));
    let check = |profile: &str, mcp: &mut Mcp| {
        let full = mcp.ok("export_corpus", json!({"profile":profile}));
        let rows = full["rows"].as_array().unwrap();
        assert_eq!(full["total"], rows.len());
        assert_eq!(full["complete"], true);
        assert_eq!(rows[0]["address"], "HumanBook");
        assert_eq!(rows[1]["address"], "Zulu");
        assert!(!rows.iter().any(|row| row["tree"] == connection["tree"]));
        let mut cursor = Value::Null;
        let mut emitted = Vec::new();
        let max_bytes = rows.iter().map(|row| row.to_string().len()).max().unwrap() + 385;
        while emitted.len() < rows.len() {
            let page = mcp.ok("export_corpus", json!({"profile":profile, "cursor":cursor, "max_rows":2, "max_bytes":max_bytes}));
            assert!(page.to_string().len() <= max_bytes, "{page}");
            assert_eq!(page["archive_revision"], full["archive_revision"]);
            assert_eq!(page["archive_identity"], full["archive_identity"]);
            assert_eq!(page["total"], full["total"]);
            assert_eq!(page["complete"], page["next_cursor"].is_null());
            let page_rows = page["rows"].as_array().unwrap();
            assert!(!page_rows.is_empty() && page_rows.len() <= 2);
            emitted.extend_from_slice(page_rows);
            cursor = page["next_cursor"].clone();
            if let Some(cursor) = cursor.as_str() {
                assert!(cursor.starts_with(&format!("v2:{}:{profile}:{}:", full["archive_identity"]["id"].as_str().unwrap(), full["archive_revision"])));
            }
        }
        assert!(cursor.is_null());
        assert_eq!(&emitted, rows);
        full
    };
    let link = check("link_corpus", &mut mcp);
    let bridge = check("bridge_corpus", &mut mcp);
    assert_eq!(link["total"], 7);
    assert_eq!(bridge["total"], 8);
    assert_eq!(link["rows"][2]["content"], "非 ASCII 内容".repeat(25));
    let first_page = mcp.ok("export_corpus", json!({"profile":"link_corpus", "max_rows":2}));
    let one_row = mcp.ok("export_corpus", json!({"profile":"link_corpus",
        "cursor":first_page["next_cursor"], "max_rows":1}));
    let capped = mcp.ok("export_corpus", json!({"profile":"link_corpus",
        "cursor":first_page["next_cursor"], "max_rows":2, "max_bytes":one_row.to_string().len()}));
    assert_eq!(capped, one_row);
    let oversized = mcp.refused("export_corpus", json!({"profile":"link_corpus",
        "cursor":first_page["next_cursor"], "max_bytes":link["rows"][2].to_string().len() - 1}));
    assert_eq!(oversized["code"], "read_limit");
    for args in [json!({"profile":"unknown"}), json!({"profile":"link_corpus","cursor":"r:+1"}),
        json!({"profile":"link_corpus","cursor":"v1:1:2:-3"}),
        json!({"profile":"link_corpus","cursor":"v1:1:2:18446744073709551616"}),
        json!({"profile":"bridge_corpus","max_rows":0}), json!({"profile":"bridge_corpus","max_bytes":1.5})] {
        assert!(mcp.refused("export_corpus", args)["error"].is_string());
    }
}

#[test]
fn book_card_audit_inputs_joins_group_members_and_book_context() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    for key in ["AuditBook", "PeerBook", "UnrelatedBook"] {
        mcp.ok("create_literature", json!({"bibtex": format!("@book{{{key},title={{{key}}}}}")}));
    }
    let anchor = successor(&mut mcp, "AuditBook", json!({"title":"Anchor"}));
    let member = successor(&mut mcp, &anchor, json!({"kind":"side","title":"Member","body":"See [[PeerBook]]."}));
    let table = successor(&mut mcp, &anchor, json!({"kind":"side","title":"术语表：示例","body":"The book's terminology."}));
    let external = successor(&mut mcp, "PeerBook", json!({"title":"Carrier","body":format!("Illustrates [[{member}]] and [[{anchor}]].")}));
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    let quotes = json!([{"quote":"Example"}]);
    conn.execute("UPDATE cards SET verified_quotes = ?1 WHERE location = ?2", rusqlite::params![quotes.to_string(), member]).unwrap();
    let view = mcp.ok("book_card_audit_inputs", json!({"tree":"AuditBook","scope":"group",
        "declared_addresses":[member,"MissingBook",external]}));
    assert_eq!(view["complete"], true);
    assert_eq!(view["members"].as_array().unwrap().len(), 1);
    let row = &view["members"][0];
    assert_eq!(row["address"], member);
    assert_eq!(row["parent"], anchor);
    assert_eq!(row["body"], "See [[PeerBook]].");
    assert_eq!(row["verified_quotes"], quotes);
    let tree = mcp.ok("get_tree", json!({"tree":"AuditBook"}));
    let member_summary = tree["cards"].as_array().unwrap().iter().find(|row| row["address"] == member).unwrap();
    assert_eq!(member_summary["verified_quotes"], quotes);
    assert_eq!(view["declared_members"][0]["card_id"], row["card_id"]);
    assert_eq!(view["declared_members"][1]["exists"], false);
    assert_eq!(view["declared_members"][2]["tree"], "PeerBook");
    let carrier = view["incoming_sources"].as_array().unwrap().iter().find(|row| row["address"] == external).unwrap();
    assert_eq!(carrier["targets"], json!([anchor, member]));
    assert_eq!(carrier["kinds"][member.as_str()], "illustrates");
    assert_eq!(carrier["kinds"][anchor.as_str()], "illustrates");
    assert_eq!(view["parent_context"][0]["address"], anchor);
    assert_eq!(view["term_table"]["address"], table);
    assert_eq!(view["classification_facts"]["anchors"], json!({"AuditBook":1,"PeerBook":1}));
    assert_eq!(view["link_aliases"]["PeerBook"], "PeerBook");
    let book = mcp.ok("book_card_audit_inputs", json!({"tree":"AuditBook","include_orphan_context":false}));
    assert_eq!(book["members"].as_array().unwrap().len(), 4);
    assert_eq!(book["incoming_sources"], json!([]));
    assert_eq!(book["archive_identity"], view["archive_identity"]);
    assert_eq!(book["archive_revision"], view["archive_revision"]);
}

#[test]
fn book_card_audit_inputs_selects_term_table_titles_in_binary_address_order() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex":"@book{Book,title={Book}}"}));
    let mut at = "Book".to_owned();
    for n in 1..=10 {
        let title = if [2, 10].contains(&n) { format!("术语表 {n}") } else { format!("Chapter {n}") };
        at = successor(&mut mcp, &at, json!({"title":title}));
        assert_eq!(at, format!("Book/{n}"));
    }
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    conn.execute("UPDATE cards SET card_type = 'term' WHERE location = 'Book/1'", []).unwrap();
    for title in [Some("\t\u{3000}术语表 10"), None] {
        conn.execute("UPDATE cards SET card_title = ?1 WHERE location = 'Book/10'", [title]).unwrap();
        let audit = mcp.ok("book_card_audit_inputs", json!({"tree":"Book"}));
        assert_eq!(audit["term_table"]["address"], "Book/10");
        assert_eq!(audit["term_table"]["title"], "术语表 10");
        assert_eq!(audit["classification_facts"]["anchors"]["Book"], 10);
    }
}

#[test]
fn bridge_corpus_preserves_promoted_identity_and_matches_tree_link_facts() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let topic = mcp.ok("create_topic", json!({"title":"Host"}));
    let tree = address(&topic).split_once('/').unwrap().0;
    let first = successor(&mut mcp, address(&topic), json!({"title":"Anchor"}));
    let connection = mcp.ok("create_connection_tree", json!({"title":"Origin"}));
    let native = mcp.ok("create_connection_card", json!({"tree":connection["tree"],
        "parent_coord_id":connection["root_coord_id"],"title":"Movable"}));
    let handle = address(&native);
    let original_id = mcp.ok("get_card", json!({"at":handle}))["card_id"].clone();
    assert!(original_id.is_string());
    let home = format!("{tree}/2");
    let plan = mcp.ok("promote_card", json!({"at":handle,"to":home}));
    assert_eq!(mcp.ok("promote_card", json!({"at":handle,"to":home,"confirm":plan["confirm"],
        "plan_hash":plan["plan_hash"],"expected_revision":plan["expected_revision"]}))["applied"], true);

    mcp.ok("create_literature", json!({"bibtex":"@book{Terms,title={Terms}}"}));
    let source = successor(&mut mcp, "Terms", json!({"title":"Source"}));
    let list = successor(&mut mcp, &source, json!({"kind":"side","title":"术语表：测试","type":"term",
        "body":"## 术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | 平衡 | 双方都不改变策略 | §1.1 |"}));
    let term = successor(&mut mcp, &list, json!({"kind":"side","title":"均衡","type":"term","term":"均衡"}));
    let body = format!("See [[{handle}]]. Illustrates [[{handle}]] and [[{first}]]. Contrasts [[{home}]]. [[均衡@{term}]]。");
    // Keep both authored spellings in the fixture even if a write would normalize them.
    let mut conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    let tx = conn.transaction().unwrap();
    tx.execute("UPDATE cards SET text = ?1 WHERE location = ?2", rusqlite::params![format!("# Source\n\n{body}\n"), source]).unwrap();
    for (ord, (target, kind)) in [
        (handle, None), (handle, Some("illustrates")), (&first, Some("illustrates")),
        (&home, Some("contrasts")), (&term, Some("term")),
    ].into_iter().enumerate() {
        tx.execute("INSERT INTO links VALUES (?1, ?2, ?3, ?4)", rusqlite::params![source, ord, target, kind]).unwrap();
    }
    tx.commit().unwrap();

    let bridge = mcp.ok("export_corpus", json!({"profile":"bridge_corpus"}));
    let lookup = |at: &str| bridge["rows"].as_array().unwrap().iter().find(|row| row["address"] == at).unwrap();
    let view = mcp.ok("get_tree", json!({"tree":"Terms"}));
    for at in [&source, &term] {
        let expected = view["cards"].as_array().unwrap().iter().find(|row| row["address"] == at.as_str()).unwrap();
        for field in ["links", "kinds", "inbound", "term"] {
            assert_eq!(lookup(at)[field], expected[field], "{at} {field}");
        }
    }
    assert_eq!(lookup(&source)["links"], json!([home, first, term]));
    assert_eq!(lookup(&source)["kinds"][home.as_str()], "illustrates");
    assert_eq!(lookup(&source)["kinds"][first.as_str()], "illustrates");
    assert_eq!(lookup(&term)["inbound"], 1);
    assert_eq!(lookup(&term)["term"], "均衡");
    assert_eq!(lookup(&home)["inbound"], 1);
    assert_eq!(lookup(&home)["card_id"], original_id);
    let cards = mcp.ok("get_cards", json!({"addresses":[handle,&term],"view":"text"}));
    assert_eq!(cards["cards"][0]["card_id"], lookup(&home)["card_id"]);
    assert_eq!(cards["cards"][0]["address"], home);
    assert_eq!(cards["cards"][1]["term"], lookup(&term)["term"]);
    let raw = mcp.ok("get_cards", json!({"addresses":[source],"view":"text"}));
    let canonical = mcp.ok("get_cards", json!({"addresses":[source],"view":"text","canonical_links":true}));
    assert_eq!(raw["cards"][0]["links"], json!([handle, first, home, term]));
    assert_eq!(raw["cards"][0]["kinds"][handle], "illustrates");
    assert_eq!(raw["cards"][0]["kinds"][home.as_str()], "contrasts");
    assert_eq!(canonical["cards"][0]["links"], lookup(&source)["links"]);
    assert_eq!(canonical["cards"][0]["kinds"], lookup(&source)["kinds"]);
    assert_eq!(canonical["cards"][0]["body"], raw["cards"][0]["body"]);
    assert_eq!(canonical["cards"][0]["term_use_targets"], json!([term]));
    assert_eq!(mcp.refused("get_cards", json!({"addresses":[source],"view":"text","canonical_links":"true"}))["error"],
        "argument `canonical_links` must be a boolean");
    let trees = mcp.ok("list_trees", json!({"zone":"literature"}));
    assert_eq!(trees["trees"][0]["tree"], "Terms");
    assert_eq!(trees["trees"][0]["count"], 4);
    assert_eq!(trees["trees"][0]["anchors"], 1);
    let link = mcp.ok("export_corpus", json!({"profile":"link_corpus"}));
    let row = link["rows"].as_array().unwrap().iter().find(|row| row["address"] == source).unwrap();
    assert_eq!(row["content"], body);
    let audit = mcp.ok("book_card_audit_inputs", json!({"tree":"Terms","scope":"group","declared_addresses":[source]}));
    assert_eq!(audit["link_aliases"][handle], home);

    let tx = conn.transaction().unwrap();
    tx.execute("UPDATE cards SET text = '# Movable' || char(10,10) || 'See [[MissingBook]].' WHERE location = ?1", [&home]).unwrap();
    tx.execute("INSERT INTO links VALUES (?1, 0, 'MissingBook', NULL)", [&home]).unwrap();
    tx.commit().unwrap();
    let broken = mcp.ok("list_broken_links", json!({"sources":[handle]}));
    assert_eq!(broken["broken"].as_array().unwrap().len(), 1);
    assert_eq!(broken["broken"][0]["source"], home);
}

#[test]
fn mcp_telemetry_is_opt_in_and_measures_the_encoded_reply() {
    use std::io::Write;

    let scratch = ScratchBox::up();
    let invoke = |enabled| {
        let mut command = scratch.mcp_command(&[]);
        if enabled { command.env("ZT_TELEMETRY", "1"); } else { command.env_remove("ZT_TELEMETRY"); }
        let mut child = command.spawn().unwrap();
        {
            let mut stdin = child.stdin.take().unwrap();
            for message in [
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-06-18","capabilities":{"experimental":{"ztCompactResults":{"version":1}}},
                    "clientInfo":{"name":"zt-tests","version":"1"}}}),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_trees"}}),
                json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"unknown_tool"}}),
            ] {
                writeln!(stdin, "{message}").unwrap();
            }
        }
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        let events = stderr.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|event| event["telemetry"] == "zt").collect::<Vec<_>>();
        (String::from_utf8(output.stdout).unwrap(), events)
    };

    assert!(invoke(false).1.is_empty());
    let (stdout, events) = invoke(true);
    let mut replies = stdout.lines().skip(1);
    let success = replies.next().unwrap();
    let error = replies.next().unwrap();
    assert!(replies.next().is_none());
    assert_eq!(events.len(), 2);
    let success_value: Value = serde_json::from_str(success).unwrap();
    let revision = &success_value["result"]["structuredContent"]["archive_revision"];
    assert!(revision.is_u64());
    assert_eq!(events[0]["tool"], "list_trees");
    assert_eq!(events[0]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(events[0]["reply_bytes"], success.len());
    assert_eq!(events[0]["compact"], true);
    assert_eq!(&events[0]["archive_revision"], revision);
    assert!(events[0]["elapsed_ms"].is_number());
    assert_eq!(events[1]["tool"], "unknown_tool");
    assert_eq!(events[1]["reply_bytes"], error.len());
    assert_eq!(events[1]["compact"], false);
    assert!(events[1]["archive_revision"].is_null());
}
