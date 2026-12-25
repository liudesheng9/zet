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
    for (workspace, expected) in [("agent", &expected_agent), ("human", &expected_human)] {
        assert_eq!(
            mcp.ok("list_broken_links", json!({"workspace": workspace})),
            json!({"broken": expected}),
        );
    }
    let mut expected_all = expected_agent;
    expected_all.extend(expected_human);
    expected_all.sort_by_cached_key(|row| row["source"].as_str().unwrap().to_owned());
    assert_eq!(mcp.ok("list_broken_links", json!({})), json!({"broken": expected_all}));

    conn.execute("UPDATE links SET ord = 100 WHERE source = ?1 AND ord = 0", [agent]).unwrap();
    let drift = mcp.refused("list_broken_links", json!({}));
    assert!(drift["error"].as_str().unwrap().contains("Link index drift"), "{drift}");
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
    assert_eq!(mcp.ok("list_broken_links", json!({"workspace": "human"})), json!({"broken": []}));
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
