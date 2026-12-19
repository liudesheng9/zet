//! Scoped book audit reads through the real MCP server.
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
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

fn address(card: &Value) -> &str {
    card["address"].as_str().unwrap()
}

fn successor(mcp: &mut Mcp, at: &str, mut args: Value) -> String {
    args["at"] = json!(at);
    address(&mcp.ok("create_successor", args)).to_owned()
}

#[test]
fn tree_card_and_model_reads_share_the_archive_revision_and_identity() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex":"@book{ReadIdentity,title={Read identity}}"}));
    let head = successor(
        &mut mcp,
        "ReadIdentity",
        json!({"title":"Model", "type":"model"}),
    );
    let part = successor(
        &mut mcp,
        &head,
        json!({"title":"Setting", "kind":"side", "facet":"setting"}),
    );
    let view = mcp.ok("get_cards", json!({"addresses": [head], "view": "text"}));
    assert!(view["archive_revision"].is_u64());
    assert!(view["archive_identity"].is_object());
    for (tool, args) in [
        ("list_trees", json!({})),
        ("get_tree", json!({"tree": "ReadIdentity"})),
        ("get_card", json!({"at": "ReadIdentity"})),
    ] {
        let reply = mcp.ok(tool, args);
        assert_eq!(reply["archive_revision"], view["archive_revision"], "{tool}");
        assert_eq!(reply["archive_identity"], view["archive_identity"], "{tool}");
    }
    let model = mcp.ok("get_model", json!({"at": part}));
    assert_eq!(model["archive_revision"], view["archive_revision"]);
    assert_eq!(model["archive_identity"], view["archive_identity"]);
    assert_eq!(model["head"]["address"], view["cards"][0]["address"]);
    let card_id = model["head"]["card_id"].as_str().unwrap();
    assert!(!card_id.is_empty());
    assert_eq!(view["cards"][0]["card_id"].as_str(), Some(card_id));
}

#[test]
fn book_audit_edges_match_the_full_text_view() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    for key in ["Audit", "Audit_Peer", "AbsentBook"] {
        mcp.ok("create_literature", json!({"bibtex":format!("@book{{{key}, title={{{key}}}}}")}));
    }
    for (at, title) in [("Audit", "First"), ("Audit/1", "Second"), ("Audit/2", "Third")] {
        successor(&mut mcp, at, json!({"title":title}));
    }
    successor(&mut mcp, "Audit_Peer", json!({"title":"Peer claim","body":"对照 [[Audit/1]]：两种方法。"}));
    let notation = successor(&mut mcp, "Audit_Peer/1", json!({"kind":"side","title":"Notation"}));
    let part = successor(&mut mcp, "Audit_Peer/1", json!({"kind":"side","title":"Setting","facet":"setting"}));
    let list = successor(&mut mcp, "Audit_Peer/1", json!({
        "kind":"side","type":"term","title":"术语表：测试",
        "body":"## 术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | 平衡 | 双方都不改变策略 | §1.1 |"
    }));
    let term = successor(&mut mcp, &list, json!({"kind":"side","type":"term","term":"均衡","title":"均衡"}));
    let cited_list = successor(&mut mcp, "Audit_Peer/1", json!({
        "kind":"side","type":"cited","title":"Audit_Peer references",
        "body":"本卡是《Audit_Peer》的参考文献表。\n\n| 编号 | 文献 | 年份 | 引用处 | 关系 |\n| --- | --- | --- | --- | --- |\n| 1 | Example work | 2020 | §1 | 背景 |\n\n来源：[[Audit_Peer]] 参考文献"
    }));
    let cited = successor(&mut mcp, &cited_list, json!({
        "kind":"side","type":"cited","title":"Example work",
        "body":"文献：Example work\n\n## 为什么引用\n\n它介绍了研究背景。\n\n来源：[[Audit_Peer]] 参考文献第 1 条"
    }));
    let peer_second = successor(&mut mcp, "Audit_Peer/1", json!({"title":"Peer second section"}));
    let prose_structure = successor(&mut mcp, &peer_second, json!({
        "kind":"side","title":"Peer organization",
        "body":"本卡是《Audit_Peer》的结构卡。\n\n依据 [[Audit/1]]：说明两书的组织方式。"
    }));
    let marker_only = successor(&mut mcp, &peer_second, json!({
        "kind":"side","title":"Peer note",
        "body":"这一节给出一个例子。\n\n原文引用：本卡是《Audit_Peer》的结构卡。"
    }));

    let topic = mcp.ok("create_topic", json!({"title":"Agent Topic"}));
    let topic_tree = address(&topic).split_once('/').unwrap().0;
    let extra = successor(&mut mcp, address(&topic), json!({"title":"Explicit target","body":"见 [[Audit_Peer]]。"}));
    let connection = mcp.ok("create_connection_tree", json!({"title":"Connection"}));
    let handle = format!("{}#1", connection["tree"].as_str().unwrap());
    mcp.ok("create_connection_card", json!({
        "tree":connection["tree"],"parent_coord_id":connection["root_coord_id"],"title":"Promoted Idea"
    }));
    let promoted = format!("{topic_tree}/2");
    let plan = mcp.ok("promote_card", json!({"at":handle,"to":promoted}));
    let applied = mcp.ok("promote_card", json!({
        "at":handle,"to":promoted,"confirm":plan["confirm"],"plan_hash":plan["plan_hash"],
        "expected_revision":plan["expected_revision"]
    }));
    assert_eq!(applied["applied"], true);

    let gui = Gui::connect(scratch.cmd());
    let human_root = gui.post("/api/create", &json!({
        "kind":"topic","workspace":"human","text":format!("# Human Topic\n\n见 [[{handle}]]。\n")
    }));
    let human = gui.post("/api/create", &json!({
        "kind":"direct","at":address(&human_root),"text":"# Human note\n\n依据 [[Audit/1]]：说明。\n"
    }));
    mcp.ok("edit_card", json!({"at":notation,"body":format!("见 [[{extra}]]，另见 [[{extra}]]。")}));
    mcp.ok("edit_card", json!({
        "at":"Audit/1",
        "body":format!("见 [[Audit_Peer/1]]。\n\n依据 [[Audit_Peer/1]]：第一种联系。\n\n对照 [[Audit_Peer/1]]：另一种联系。\n\n见 [[Audit/1]]、[[{notation}]]、[[{part}]]、[[{}]] 和 [[AbsentBook]]。\n\n依据 [[{handle}]]：使用此结论。\n\n见 [[{promoted}]] 和 [[均衡@{term}]]。", address(&human))
    }));
    let structure = successor(&mut mcp, "Audit/1", json!({
        "kind":"side","title":"Organization",
        "body":format!("见 [[Audit/1]]、[[Audit/2]] 和 [[Audit/3]]。参见 [[均衡@{term}]]。")
    }));
    assert_eq!(structure, "Audit/1|a");
    successor(&mut mcp, &structure, json!({"kind":"side","title":"Nested branch"}));

    let deletion = mcp.ok("delete_card", json!({"at":"AbsentBook"}));
    let deleted = mcp.ok("delete_card", json!({"at":"AbsentBook","confirm":deletion["confirm"]}));
    assert_eq!(deleted["applied"], true);
    let broken = mcp.ok("list_broken_links", json!({}));
    assert!(broken["broken"].as_array().unwrap().iter()
        .any(|link| link["source"] == "Audit/1" && link["target"] == "AbsentBook"), "{broken}");

    // The current writer stores a plain reference as NULL. Seed a literal refers
    // occurrence to cover the reader's handling of that indexed kind as well.
    let conn = writer::open(scratch.archive_root.join("zt.sqlite3")).unwrap();
    assert_eq!(conn.execute(
        "UPDATE links SET kind = 'refers' WHERE source = ?1", [address(&human)],
    ).unwrap(), 1);
    drop(conn);

    let export = mcp.ok("export_titles", json!({}));
    let mut addresses: Vec<_> = export["titles"].as_array().unwrap().iter().map(address).collect();
    addresses.push(&handle);
    let full = mcp.ok("get_cards", json!({"view":"text","addresses":addresses}));
    assert_eq!(full["complete"], true);
    let cards = full["cards"].as_array().unwrap();
    let by_address: BTreeMap<_, _> = cards.iter().map(|card| (address(card), card)).collect();
    let alias = cards.last().unwrap();
    assert_eq!(alias["requested"], handle);
    assert_eq!(address(alias), promoted);
    assert_eq!(by_address["Audit/1"]["kinds"]["Audit_Peer/1"], "rests-on");
    assert_eq!(by_address["Audit/1"]["kinds"][&handle], "rests-on");
    assert!(by_address["Audit/1"]["links"].as_array().unwrap().contains(&json!(handle)));

    let scoped = mcp.ok("book_audit_edges", json!({"tree":"Audit"}));
    let expanded = mcp.ok("book_audit_edges", json!({"tree":"Audit","extra_addresses":[extra,extra]}));
    // Promotion currently files into Topics. Reading that tree exercises the
    // target-driven handle lookup without putting the carrier in the source range.
    let topic_read = mcp.ok("book_audit_edges", json!({"tree":topic_tree}));
    for (result, tree, extras) in [
        (&scoped, "Audit", &[][..]),
        (&expanded, "Audit", &[extra.as_str()][..]),
        (&topic_read, topic_tree, &[][..]),
    ] {
        assert_eq!(result["tree"], tree);
        assert_eq!(result["archive_revision"], full["archive_revision"]);
        assert_eq!(result["archive_identity"], full["archive_identity"]);
        assert_eq!(result["prose_structure_addresses"], json!([prose_structure]));
        assert_eq!(result["named_term_addresses"], json!([term]));
        assert_eq!(result["cited_list_addresses"], json!([cited_list]));

        let mut expected_edges = BTreeMap::new();
        let mut expected_inbound: BTreeMap<_, BTreeSet<_>> = by_address.values()
            .filter(|card| card["workspace"] == "agent" && !matches!(card["tree"].as_str(), Some("Audit" | "Audit_Peer")))
            .map(|card| (address(card), BTreeSet::new())).collect();
        for (&source, &card) in &by_address {
            for link in card["links"].as_array().unwrap() {
                let spelling = link.as_str().unwrap();
                let target = if spelling == handle { promoted.as_str() } else { spelling };
                let kind = card["kinds"][spelling].clone();
                if card["tree"] == tree || by_address[target]["tree"] == tree
                    || extras.contains(&source) || extras.contains(&target)
                {
                    let pair = expected_edges.entry((source, target)).or_insert(Value::Null);
                    if pair.is_null() {
                        *pair = kind.clone();
                    }
                }
                if let Some(sources) = expected_inbound.get_mut(target)
                    && (!card["term_use_targets"].as_array().unwrap().contains(link) || !kind.is_null())
                {
                    sources.insert(source);
                }
            }
        }
        let edges = result["edges"].as_array().unwrap();
        let actual_edges: BTreeMap<_, _> = edges.iter().map(|edge| (
            (edge["source"].as_str().unwrap(), edge["target"].as_str().unwrap()),
            edge["kind"].clone(),
        )).collect();
        assert_eq!(edges.len(), actual_edges.len(), "duplicate directed pairs");
        assert_eq!(actual_edges, expected_edges);
        assert_eq!(result["unattributed_inbound"], json!(expected_inbound));

        let external: BTreeSet<_> = expected_edges.keys().flat_map(|&(source, target)| [source, target])
            .filter(|at| by_address[at]["tree"] != tree).collect();
        let endpoints = result["external_endpoints"].as_array().unwrap();
        assert_eq!(endpoints.iter().map(address).collect::<Vec<_>>(), external.into_iter().collect::<Vec<_>>());
        for card in endpoints {
            let full_card = by_address[address(card)];
            let projected: serde_json::Map<String, Value> = [
                "address", "tree", "workspace", "kind", "type", "facet", "title", "parent_address", "edge",
            ].into_iter().map(|key| (key.to_owned(), full_card[key].clone())).collect();
            assert_eq!(*card, Value::Object(projected));
        }
    }
    assert_eq!(scoped["unattributed_inbound"][&promoted], json!([address(&human_root), "Audit/1"]));
    assert_eq!(scoped["unattributed_inbound"][&extra], json!([notation]));
    assert!(!scoped["external_endpoints"].as_array().unwrap().iter().any(|card| address(card) == address(&human_root)));

    let candidates = json!([
        {"address":structure,"tree":"Audit","parent_address":"Audit/1","edge":"side","links":["Audit/1","Audit/2","Audit/3"]},
        {"address":notation,"tree":"Audit_Peer","parent_address":"Audit_Peer/1","edge":"side","links":[extra]}
    ]);
    assert_eq!(scoped["structure_candidates"], candidates);
    let books = HashSet::from(["Audit".to_owned(), "Audit_Peer".to_owned()]);
    let anchors = HashMap::from([("Audit".to_owned(), 3), ("Audit_Peer".to_owned(), 2)]);
    let mut from_candidate = candidates[0].clone();
    for key in ["kind", "type", "title"] {
        from_candidate[key] = by_address[structure.as_str()][key].clone();
    }
    assert_eq!(zt_check::core::category(&from_candidate, &books, &anchors), "structure");
    assert_eq!(zt_check::core::category(by_address[structure.as_str()], &books, &anchors), "structure");
    for (at, category) in [
        (prose_structure, "structure"), (marker_only, "idea"), (term, "term"),
        (list, "terms"), (cited_list, "cited-list"), (cited, "cited"),
    ] {
        assert_eq!(zt_check::core::category(by_address[at.as_str()], &books, &anchors), category);
    }
}

#[test]
fn book_audit_edges_validates_arguments_and_advertises_read_only() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let reply = mcp.request("tools/list", json!({}));
    let tool = reply["result"]["tools"].as_array().unwrap().iter()
        .find(|tool| tool["name"] == "book_audit_edges").unwrap();
    assert_eq!(tool["annotations"]["readOnlyHint"], true);
    assert_eq!(tool["annotations"]["idempotentHint"], true);
    assert_eq!(tool["inputSchema"]["required"], json!(["tree"]));
    for args in [json!({}), json!({"tree":""}), json!({"tree":"  "}), json!({"tree":7})] {
        let error = mcp.refused("book_audit_edges", args);
        assert!(error["error"].as_str().unwrap().contains("`tree`"), "{error}");
    }
    for extras in [json!(null), json!("A"), json!([7])] {
        let error = mcp.refused("book_audit_edges", json!({"tree":"Audit","extra_addresses":extras}));
        assert!(error["error"].as_str().unwrap().contains("extra"), "{error}");
    }
}
