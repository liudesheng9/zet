//! Tree-scoped model reports, revision fences, and indexed reads through the real MCP server.
//! Owner: Xingtong Chen

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;

use gui_client::Gui;
use mcp_client::{Mcp, ScratchBox};
use serde_json::{Value, json};

fn successor(mcp: &mut Mcp, at: &str, kind: &str, mut args: Value) -> String {
    args["at"] = json!(at);
    args["kind"] = json!(kind);
    mcp.ok("create_successor", args)["address"].as_str().unwrap().to_string()
}

fn book(mcp: &mut Mcp, key: &str, title: &str) -> String {
    mcp.ok("create_literature", json!({"bibtex":format!("@book{{{key}, title={{{title}}}}}")}));
    successor(mcp, key, "direct", json!({"title":title}))
}

struct CrossTreeModels {
    heads: [String; 4],
    proof: String,
    external_unit: String,
    block: String,
    step: String,
    setting: String,
    other_borrower: String,
}

fn cross_tree_models(mcp: &mut Mcp) -> CrossTreeModels {
    let anchor = book(mcp, "K", "Function spaces");
    let external = book(mcp, "K_2", "External results");
    let lender = successor(mcp, &external, "side", json!({
        "type":"model","level":"formal","title":"External formal model"
    }));
    let setting = successor(mcp, &lender, "side", json!({
        "facet":"设定","title":"设定：原始变量","body":"The variables are real."
    }));
    let step = successor(mcp, &setting, "direct", json!({
        "facet":"第一步","title":"第一步","body":format!("依赖 [[{setting}]]。")
    }));
    let block = successor(mcp, &step, "side", json!({
        "facet":"结果：界","title":"结果：界","body":format!("依赖 [[{step}]]。")
    }));
    let sibling_block = successor(mcp, &setting, "side", json!({
        "facet":"结果：另一个界","title":"结果：另一个界","body":format!("依赖 [[{step}]]。")
    }));
    let definition = successor(mcp, &anchor, "side", json!({
        "type":"model","form":"definition","level":"concept",
        "title":"有界函数","body":"**定义**：\n- (C1) $|f(x)|\\le M$。"
    }));
    successor(mcp, &definition, "side", json!({
        "facet":"例子","title":"例子：常函数","body":format!("例示 [[{definition}]]。")
    }));
    let theorem = successor(mcp, &anchor, "side", json!({
        "type":"model","form":"theorem","level":"formal",
        "title":"有界函数的和","body":format!("**陈述**：\n- (H1) 依赖 [[{definition}]]。")
    }));
    let premises = successor(mcp, &theorem, "side", json!({
        "facet":"前提","title":"前提：两个有界函数","body":"两个函数有界。"
    }));
    let proof = successor(mcp, &premises, "direct", json!({
        "facet":"证明：三角不等式","emphasis":"core","title":"证明：三角不等式",
        "body":format!("依赖 [[{premises}]]。按定义 [[{definition}]]。")
    }));
    let external_unit = successor(mcp, &external, "side", json!({
        "type":"model","form":"lemma","title":"有界函数的积","body":"(H1) 两个函数有界。"
    }));
    successor(mcp, &external_unit, "side", json!({
        "facet":"证明：乘积界","title":"证明：乘积界","body":format!("依赖 [[{definition}]]。")
    }));
    let upstream = successor(mcp, &external, "direct", json!({
        "title":"乘积界的应用","body":format!("依赖 [[{external_unit}]]。")
    }));
    successor(mcp, &upstream, "direct", json!({
        "title":"乘积界的另一个应用","body":format!("依赖 [[{external_unit}]]。")
    }));
    let theory = successor(mcp, &anchor, "side", json!({
        "type":"model","form":"theory","title":"有界函数的运算",
        "body":format!("**结构**：\n- [[{definition}]]\n- [[{theorem}]]\n- [[{external_unit}]]")
    }));
    let borrower = successor(mcp, &anchor, "side", json!({
        "type":"model","level":"formal","title":"Formal model importing the bound",
        "body":format!("**引入**\n\n- 整块 [[{block}]]：界。")
    }));
    let other_borrower = successor(mcp, &external, "side", json!({
        "type":"model","title":"Another model sharing the bound",
        "body":format!("**结构**：\n- [[{block}]]\n\n**引入**\n\n- 整块 [[{sibling_block}]]：另一个界。")
    }));
    CrossTreeModels {
        heads: [definition, theorem, theory, borrower],
        proof, external_unit, block, step, setting, other_borrower,
    }
}

#[test]
fn bulk_models_match_individual_reports_across_the_tree_boundary() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let CrossTreeModels { heads, proof, external_unit, block, step, setting, other_borrower } =
        cross_tree_models(&mut mcp);
    let bulk = mcp.ok("get_tree_models", json!({"tree":"K","heads":[]}));
    assert_eq!(bulk["tree"], "K");
    assert_eq!(bulk["complete"], true);
    assert_eq!(bulk["missing"], json!([]));
    assert_eq!(bulk["count"], 4);
    assert!(bulk.get("head_cards").is_none());
    let reports = bulk["models"].as_array().unwrap();
    for (head, report) in heads.into_iter().zip(reports) {
        assert_eq!(report["head"]["address"], head.as_str());
        assert_eq!(*report, mcp.ok("get_model", json!({"at":head})), "{head}");
        assert!(report["head"]["body"].is_string());
    }
    assert_eq!(reports[0]["math"]["load"], 2, "a proof's citation is credited to its owning unit");
    let connect = reports[0]["math"]["study"].as_array().unwrap().iter()
        .find(|station| station["pass"] == "connect").unwrap();
    assert!(connect["companions"].as_array().unwrap().contains(&json!(external_unit)),
        "the two-step citation load chooses the external unit: {connect}");
    assert_eq!(reports[2]["math"]["units"], 3);
    assert!(reports[1]["parts"].as_array().unwrap().iter().any(|part|
        part["address"] == proof && part["body"].is_string()));
    assert_eq!(reports[3]["imports"][0]["closure"], json!([step, setting]));
    for address in [&block, &step] {
        let part = reports[3]["parts"].as_array().unwrap().iter()
            .find(|part| part["address"] == address.as_str()).unwrap();
        assert!(part["also"].as_array().unwrap().iter().any(|model| model["address"] == other_borrower));
    }
}

#[test]
fn bulk_models_match_the_gui_full_snapshot_across_the_tree_boundary() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let CrossTreeModels { heads, .. } = cross_tree_models(&mut mcp);
    let gui = Gui::connect(scratch.cmd());
    let gui_card = |at: &str| {
        gui.get(&format!(
            "/api/card?at={}&sides=all&inbound=all&text=1",
            at.replace('|', "%7C")
        ))
    };
    let bulk = mcp.ok("get_tree_models", json!({"tree":"K"}));
    let reports = bulk["models"].as_array().unwrap();
    assert_eq!(bulk["complete"], true);
    assert_eq!(bulk["missing"], json!([]));
    assert_eq!(reports.len(), heads.len());
    for (head, report) in heads.iter().zip(reports) {
        let card = gui_card(head);
        assert_eq!(card["archive_revision"], bulk["archive_revision"], "{head}");
        let mut expected = card["model"].clone();
        assert_eq!(expected["head"]["address"], head.as_str());
        // The Snapshot report omits authored bodies. Read them through the same GUI route,
        // as the full-Snapshot oracle in workspaces_mcp does.
        assert!(card["body"].is_string(), "missing GUI body for {head}");
        expected["head"]["body"] = card["body"].clone();
        for part in expected["parts"].as_array_mut().unwrap() {
            let at = part["address"].as_str().unwrap();
            let card = gui_card(at);
            assert_eq!(card["archive_revision"], bulk["archive_revision"], "{at}");
            assert!(card["body"].is_string(), "missing GUI body for {at}");
            part["body"] = card["body"].clone();
        }
        let mut actual = report.clone();
        assert_eq!(actual.as_object_mut().unwrap().remove("archive_revision"), Some(bulk["archive_revision"].clone()), "archive_revision for {head}");
        assert_eq!(actual.as_object_mut().unwrap().remove("archive_identity"), Some(bulk["archive_identity"].clone()), "archive_identity for {head}");
        let card_id = actual["head"].as_object_mut().unwrap().remove("card_id");
        assert!(card_id.as_ref().and_then(Value::as_str).is_some_and(|id| !id.is_empty()), "head.card_id for {head}");
        assert_eq!(&actual, &expected, "full Snapshot model for {head}");
    }
}

#[test]
fn explicit_heads_resolve_handles_and_keep_requested_order() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let topic = mcp.ok("create_topic", json!({"title":"A topic"}));
    let root = topic["address"].as_str().unwrap();
    let tree = root.split_once('/').unwrap().0;
    let anchor = successor(&mut mcp, root, "direct", json!({"title":"Anchor"}));
    let first = successor(&mut mcp, &anchor, "side", json!({"title":"First model","type":"model"}));
    let connection = mcp.ok("create_connection_tree", json!({"title":"Models waiting to be filed"}));
    let handle = format!("{}#1", connection["tree"].as_str().unwrap());
    mcp.ok("create_connection_card", json!({
        "tree":connection["tree"],"parent_coord_id":connection["root_coord_id"],
        "title":"Second model","body":"A model waiting to be filed."
    }));
    let second = format!("{anchor}|b");
    let plan = mcp.ok("promote_card", json!({"at":handle,"to":second}));
    let promoted = mcp.ok("promote_card", json!({
        "at":handle,"to":second,"confirm":plan["confirm"],"plan_hash":plan["plan_hash"],
        "expected_revision":plan["expected_revision"]
    }));
    assert_eq!(promoted["applied"], true);
    mcp.ok("edit_card", json!({"at":second,"type":"model"}));

    let missing = format!("{anchor}|z");
    let batch = mcp.ok("get_tree_models", json!({
        "tree":tree,"heads":[handle,missing,first,anchor,handle]
    }));
    assert_eq!(batch["complete"], true);
    assert_eq!(batch["missing"], json!([missing, anchor]));
    assert_eq!(batch["count"], 3);
    assert_eq!(batch["models"], json!([
        mcp.ok("get_model", json!({"at":second})),
        mcp.ok("get_model", json!({"at":first})),
        mcp.ok("get_model", json!({"at":handle}))
    ]));
}

#[test]
fn head_cards_keep_authored_text_links_and_lock_facts_at_one_revision() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let anchor = book(&mut mcp, "K", "Foundations");
    let external = book(&mut mcp, "K_2", "Examples");
    let head = successor(&mut mcp, &anchor, "side", json!({
        "type":"model","form":"definition","level":"concept","title":"有界函数",
        "body":format!("(C1) 存在 $M$。\n\n例示 [[{external}]]。")
    }));
    let gui = Gui::connect(scratch.cmd());
    gui.lock("K");

    let batch = mcp.ok("get_tree_models", json!({"tree":"K","include_bodies":true}));
    let full = mcp.ok("get_card", json!({"at":head}));
    let lean = mcp.ok("get_cards", json!({"addresses":[head],"view":"text"}));
    let facts = &batch["head_cards"][head.as_str()];
    assert_eq!(batch["archive_revision"], lean["archive_revision"]);
    assert_eq!(batch["archive_identity"], lean["archive_identity"]);
    for key in ["address", "title", "body", "text", "statement_fingerprint", "tree",
        "workspace", "type", "form", "level", "lock", "pinned_by", "writable"] {
        assert_eq!(facts[key], full[key], "{key}");
    }
    for key in ["links", "kinds", "term_use_targets", "outbound_count"] {
        assert_eq!(facts[key], lean["cards"][0][key], "{key}");
    }
    assert_eq!(facts["links"], json!([external]));
    assert!(facts["statement_fingerprint"].is_string());
    assert_eq!(facts["lock"]["tree"], "K");
    assert_eq!(facts["writable"], false);
    assert_eq!(batch["models"][0], mcp.ok("get_model", json!({"at":head})));

    let revision = batch["archive_revision"].as_i64().unwrap();
    let same = mcp.ok("get_tree_models", json!({
        "tree":"K","include_bodies":true,"expected_archive_revision":revision
    }));
    assert_eq!(same, batch);
    successor(&mut mcp, &external, "direct", json!({"title":"A later example"}));
    let reply = mcp.request("tools/call", json!({
        "name":"get_tree_models","arguments":{"tree":"K","expected_archive_revision":revision}
    }));
    let result = &reply["result"];
    let drift = &result["structuredContent"];
    assert_eq!(result["isError"], true);
    assert_eq!(drift["code"], "revision_drift");
    assert_eq!(drift["complete"], false);
    assert_eq!(drift["expected_archive_revision"], revision);
    let observed = drift["archive_revision"].as_i64().unwrap();
    assert!(observed > revision);
    assert_eq!(drift["error"], format!("changing view: expected revision {revision}, observed {observed}"));
    let content: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(&content, drift);
}

#[test]
fn scoped_title_export_uses_exact_home_trees_and_stable_ids() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let first = book(&mut mcp, "K", "First book");
    book(&mut mcp, "K_2", "Second book");
    book(&mut mcp, "Kx2", "Third book");
    let chosen = successor(&mut mcp, &first, "side", json!({"title":"A filed Card"}));
    let export = mcp.ok("export_titles", json!({"tree":"K","workspace":"agent","zone":"literature"}));
    assert_eq!(export["count"], 3);
    let titles = export["titles"].as_array().unwrap();
    for (row, at) in titles.iter().zip(["K", first.as_str(), chosen.as_str()]) {
        let card = mcp.ok("get_card", json!({"at":at}));
        assert_eq!(row["tree"], "K");
        assert_eq!(row["address"], at);
        assert!(row["card_id"].is_string());
        assert_eq!(row["card_id"], card["card_id"]);
        assert!(row.get("text").is_none());
    }
    let underscored = mcp.ok("export_titles", json!({"tree":"K_2"}));
    assert_eq!(underscored["count"], 2);
    assert!(underscored["titles"].as_array().unwrap().iter().all(|row| row["tree"] == "K_2"));
    assert!(mcp.refused("export_titles", json!({"tree":"k_2"}))["error"].as_str().unwrap().contains("does not exist"));
    assert_eq!(mcp.ok("export_titles", json!({"tree":"K","zone":"topic"}))["count"], 0);
    assert_eq!(mcp.ok("export_titles", json!({}))["count"], 7);
}

#[test]
fn indexed_filing_children_keep_direct_and_immediate_side_navigation() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    let anchor = book(&mut mcp, "Deep", "Deep model tree");
    let head = successor(&mut mcp, &anchor, "side", json!({"title":"Model","type":"model"}));
    let first = successor(&mut mcp, &head, "direct", json!({"title":"Setting","facet":"设定"}));
    let side = successor(&mut mcp, &head, "side", json!({"title":"Aside","facet":"设定：旁支"}));
    let other_side = successor(&mut mcp, &head, "side", json!({"title":"Another aside","facet":"设定：另支"}));
    let mut parent = side.clone();
    for depth in 0..12 {
        parent = successor(&mut mcp, &parent, "side", json!({
            "title":format!("Nested part {depth}"),"facet":"设定：旁支"
        }));
    }
    let card = mcp.ok("get_card", json!({"at":head}));
    assert_eq!(card["parent"]["address"], anchor);
    assert_eq!(card["direct"]["address"], first);
    let sides = card["sides"].as_array().unwrap().iter()
        .map(|child| child["address"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(sides, [side.as_str(), other_side.as_str()]);
    let report = mcp.ok("get_model", json!({"at":head}));
    assert_eq!(report["parts"].as_array().unwrap().len(), 15);
    assert!(report["parts"].as_array().unwrap().iter().any(|part| part["address"] == parent));
    assert_eq!(mcp.ok("get_tree_models", json!({"tree":"Deep"}))["models"], json!([report]));
}
