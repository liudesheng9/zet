//! MCP, WriteScope, and Term/Side orthogonality tests for Free Card Styles.

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;

use gui_client::Gui;
use mcp_client::ScratchBox;
use serde_json::{Value, json};

#[test]
fn mcp_manages_agent_styles_and_refuses_human_cards_even_in_agent_connection_tree() {
    let scratch = ScratchBox::up();
    let gui = Gui::connect(scratch.cmd());

    // Human Topic + Card, plus Human Literature Card via GUI.
    gui.post("/api/create", &json!({"kind": "topic", "workspace": "human", "text": "# Human Topic\n\nH."}));
    gui.post("/api/create", &json!({"kind": "direct", "at": "0/0", "text": "# Human Card\n\nH body."}));
    let human_style = gui.post(
        "/api/styles/create",
        &json!({"workspace": "human", "name": "HumanOnly", "fill": "#dcefea"}),
    )["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();

    let mut mcp = scratch.mcp(&[]);
    // Agent creates a Connection tree and mounts the Human Card 0/1 inside it.
    let conn = mcp.ok("create_connection_tree", json!({"title": "Agent Lens"}));
    let conn_tree = conn["tree"].as_str().unwrap().to_string();
    let root_coord = conn["root_placement_id"].as_str().unwrap().to_string();
    let mount = mcp.ok(
        "add_coordinate",
        json!({"tree": conn_tree, "parent_coord_id": root_coord, "edge": "direct", "target_at": "0/1"}),
    );
    let mount_coord_id = mount["coord_id"].as_str().unwrap().to_string();

    // Agent creates and edits an agent style, and styles an agent native card.
    let created = mcp.ok(
        "create_card_style",
        json!({"workspace": "agent", "name": "AgentFlag", "fill": "#fde8e8", "edge": "#9b1c1c", "svg": "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><circle cx=\"12\" cy=\"12\" r=\"9\"/></svg>"}),
    );
    let agent_style_id = created["style"]["style_id"].as_str().unwrap().to_string();

    let native = mcp.ok("create_connection_card", json!({"tree": conn_tree, "parent_placement_id": mount_coord_id, "edge": "direct", "title": "Native", "body": "Agent note."}));
    let native_handle = native["handle"].as_str().unwrap().to_string();

    mcp.ok("set_card_style", json!({"at": native_handle, "style_id": agent_style_id}));
    let native_read = mcp.ok("get_card", json!({"at": native_handle}));
    assert_eq!(native_read["style"]["style_id"], agent_style_id);
    assert_eq!(native_read["can_style_card"], true);
    assert_eq!(native_read["can_style_tree"], true);
    let human_read = mcp.ok("get_card", json!({"at": format!("place:{mount_coord_id}")}));
    for value in [&human_read, &human_read["station"]] {
        assert_eq!(value["can_style_card"], false);
        assert_eq!(value["can_style_tree"], false);
    }

    // Agent can list both workspaces' styles, but cannot mutate human style or style human Card (even via agent mount coord_id!).
    let listed = mcp.ok("list_card_styles", json!({"workspace": "all"}));
    assert_eq!(listed["styles"].as_array().unwrap().len(), 2);

    let err_human_update = mcp.refused("update_card_style", json!({"style_id": human_style, "name": "Hacked", "fill": "#111111"}));
    assert!(err_human_update.to_string().contains("human"), "{err_human_update}");

    let err_human_delete = mcp.refused("delete_card_style", json!({"style_id": human_style}));
    assert!(err_human_delete.to_string().contains("human"), "{err_human_delete}");

    let err_human_card = mcp.refused("set_card_style", json!({"at": format!("place:{mount_coord_id}"), "style_id": agent_style_id}));
    assert!(err_human_card.to_string().contains("human"), "{err_human_card}");

    let err_human_tree = mcp.refused("set_tree_style", json!({"tree": "0", "style_id": agent_style_id}));
    assert!(err_human_tree.to_string().contains("human"), "{err_human_tree}");
}

#[test]
fn write_scope_enforces_literature_allow_and_beneath_boundaries_for_styles() {
    let scratch = ScratchBox::up();
    let mut open = scratch.mcp(&[]);
    open.ok("create_topic", json!({"title": "Topic", "body": "Root."}));
    open.ok("create_successor", json!({"at": "0/0", "title": "TopicCard", "body": "T."}));
    open.ok("create_successor", json!({"at": "0/1", "title": "AllowedTopic", "body": "A."}));
    open.ok("create_successor", json!({"at": "0/1", "kind": "side", "title": "BeneathAnchor", "body": "B."}));
    open.ok("create_literature", json!({"bibtex": "@book{Smith2024, title={Markets}, author={Smith}, year={2024}}"}));
    open.ok("create_successor", json!({"at": "Smith2024", "title": "LitNote", "body": "L."}));
    open.ok("create_successor", json!({"at": "Smith2024/1", "kind": "side", "type": "hub", "level": "topic", "title": "LitHub", "body": "Hub."}));

    let s_id = open.ok("create_card_style", json!({"name": "LitMark", "edge": "#2c5aa8"}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();

    // 1. Literature scope: allows set_card_style on live non-Hub Literature Card; refuses Topic, Hub, library, Tree.
    let mut lit_mcp = scratch.mcp(&["--scope", "literature"]);
    lit_mcp.ok("set_card_style", json!({"at": "Smith2024/1", "style_id": s_id}));
    for (tool, args) in [
        ("create_card_style", json!({"name": "New", "fill": "#abcdef"})),
        ("update_card_style", json!({"style_id": s_id, "name": "Renamed", "edge": "#2c5aa8"})),
        ("delete_card_style", json!({"style_id": s_id})),
        ("set_tree_style", json!({"tree": "Smith2024", "style_id": s_id})),
        ("set_card_style", json!({"at": "0/1", "style_id": s_id})),
        ("set_card_style", json!({"at": "Smith2024/1|a", "style_id": s_id})),
    ] {
        let refused = lit_mcp.refused(tool, args);
        assert_eq!(refused["error"], "scope_refused", "{tool}: {refused}");
    }

    // 2. --allow + --beneath: allows only listed Card (and made_here), refuses beneath anchor and unlisted Cards.
    let allow_file = scratch.list_file("allow.txt", &["0/2"]);
    let beneath_file = scratch.list_file("beneath.txt", &["0/1|a"]);
    let mut scoped_mcp = scratch.mcp(&["--scope", "open", "--allow", &allow_file, "--beneath", &beneath_file]);
    scoped_mcp.ok("set_card_style", json!({"at": "0/2", "style_id": s_id}));
    let made = scoped_mcp.ok("create_successor", json!({"at": "0/1|a", "kind": "side", "title": "MadeSide", "body": "S."}));
    scoped_mcp.ok("set_card_style", json!({"at": made["address"], "style_id": s_id}));
    assert_eq!(scoped_mcp.ok("get_card", json!({"at": made["address"]}))["can_style_card"], true);

    for (tool, args) in [
        ("set_card_style", json!({"at": "0/1", "style_id": s_id})),
        ("set_card_style", json!({"at": "0/1|a", "style_id": s_id})),
        ("create_card_style", json!({"name": "New", "fill": "#abcdef"})),
        ("set_tree_style", json!({"tree": "0", "style_id": s_id})),
    ] {
        let refused = scoped_mcp.refused(tool, args);
        assert_eq!(refused["error"], "scope_refused", "{tool}: {refused}");
    }
}

#[test]
fn styling_a_term_head_preserves_term_and_side_orthogonality_across_coordinates() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{TermBook2024, title={Glossary Book}, author={Doe}, year={2024}}"}));
    mcp.ok("create_successor", json!({"at": "TermBook2024", "type": "term", "title": "术语表", "body": "| 术语 | 原文 | 禁用 | 简释 |\n|---|---|---|---|\n| 均衡 | equilibrium | 平衡 | 策略最优反应组合 |"}));
    let term_head = mcp.ok("create_successor", json!({"at": "TermBook2024/1", "kind": "side", "type": "term", "term": "均衡", "title": "均衡", "body": "定义：各方给定他人策略均无偏离动机。\n\n来源：[[TermBook2024]]"}));
    let head_addr = term_head["address"].as_str().unwrap().to_string();

    mcp.ok("create_successor", json!({"at": "TermBook2024/1", "title": "正文中引用术语", "body": "模型达到[[均衡@TermBook2024/1|a]]。"}));

    // Mount the same Term head in a Connection tree via a Direct coordinate and a Side coordinate.
    let conn = mcp.ok("create_connection_tree", json!({"title": "Term & Side Check"}));
    let conn_tree = conn["tree"].as_str().unwrap().to_string();
    let root_id = conn["root_placement_id"].as_str().unwrap().to_string();
    let direct_mount = mcp.ok("add_coordinate", json!({"tree": conn_tree, "parent_coord_id": root_id, "edge": "direct", "target_at": head_addr}));
    let direct_id = direct_mount["coord_id"].as_str().unwrap().to_string();
    let anchor = mcp.ok("create_connection_card", json!({"tree": conn_tree, "parent_placement_id": direct_id, "edge": "direct", "title": "Anchor", "body": "Note."}));
    let anchor_id = anchor["coord_id"].as_str().unwrap().to_string();
    mcp.ok("add_coordinate", json!({"tree": conn_tree, "parent_coord_id": anchor_id, "edge": "side", "target_at": head_addr}));

    let terms_before = mcp.ok("get_terms", json!({"at": "TermBook2024/1"}));
    let card_before = mcp.ok("get_card", json!({"at": head_addr}));

    let s_id = mcp.ok("create_card_style", json!({"name": "CoreTerm", "fill": "#fff2cc", "edge": "#7f6000", "svg": "<svg viewBox=\"0 0 24 24\"><polygon points=\"12,2 22,20 2,20\" fill=\"currentColor\"/></svg>"}))["style"]["style_id"]
        .as_str()
        .unwrap()
        .to_string();
    mcp.ok("set_card_style", json!({"at": head_addr, "style_id": s_id}));

    let terms_after = mcp.ok("get_terms", json!({"at": "TermBook2024/1"}));
    let card_after = mcp.ok("get_card", json!({"at": head_addr}));
    assert_eq!(terms_before["cards"], terms_after["cards"]);
    assert_eq!(card_before["type"], "term");
    assert_eq!(card_after["type"], "term");
    assert_eq!(card_before["term"], card_after["term"]);
    assert_eq!(card_before["term_facts"], card_after["term_facts"]);
    assert_eq!(card_before["inbound"], card_after["inbound"]);
    assert_eq!(card_after["style"]["style_id"], s_id);

    // Both Direct and Side occurrences in ~1 keep distinct edges while sharing one Card style.
    let tree_view = mcp.ok("get_connection_tree", json!({"tree": conn_tree}));
    assert_eq!(tree_view["styles"][&s_id]["name"], "CoreTerm");
    assert_eq!(tree_view["styles"][&s_id], card_after["style"]);
    let coords: Vec<&Value> = tree_view["coordinates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["home_address"] == head_addr)
        .collect();
    assert_eq!(coords.len(), 2);
    assert_eq!(coords[0]["edge"], "direct");
    assert_eq!(coords[1]["edge"], "side");
    for station in coords {
        assert_eq!(station["style_id"], s_id);
        assert_eq!(station.get("tree_style_id"), Some(&Value::Null));
        assert!(station.get("style").is_none());
        assert!(station.get("tree_style").is_none());
    }
}

#[test]
fn create_card_style_validates_workspace_and_scoped_reads_report_honest_can_style_flags() {
    let scratch = ScratchBox::up();
    let gui = Gui::connect(scratch.cmd());
    gui.post("/api/create", &json!({"kind": "topic", "workspace": "human", "text": "# Human\n\nH."}));

    let mut open = scratch.mcp(&[]);
    for workspace in ["human", "all", "ai"] {
        let err = open.refused(
            "create_card_style",
            json!({"workspace": workspace, "name": "Forbidden", "fill": "#fde68a"}),
        );
        let message = err["error"].as_str().unwrap();
        assert!(message.contains(workspace) && message.contains("agent"), "{err}");
    }
    let style = open.ok(
        "create_card_style",
        json!({"workspace": null, "name": "DefaultWorkspace", "fill": "#fde68a"}),
    );
    assert_eq!(style["style"]["workspace"], "agent");

    open.ok("create_topic", json!({"title": "AgentTopic", "body": "T."}));
    open.ok("create_successor", json!({"at": "1/0", "title": "TopicFirst", "body": "TF."}));
    open.ok("create_successor", json!({"at": "1/1", "title": "TopicCard", "body": "TC."}));
    open.ok("create_successor", json!({"at": "1/1", "kind": "side", "title": "BeneathAnchor", "body": "B."}));
    open.ok("create_literature", json!({"bibtex": "@book{Lit2025, title={Paper}, author={A}, year={2025}}"}));
    open.ok("create_successor", json!({"at": "Lit2025", "title": "LitCard", "body": "L."}));
    open.ok("create_successor", json!({"at": "Lit2025/1", "kind": "side", "type": "hub", "level": "topic", "title": "LitHub", "body": "Hub."}));
    let conn = open.ok("create_connection_tree", json!({"title": "Conn"}));
    let conn_tree = conn["tree"].as_str().unwrap().to_string();
    let root_id = conn["root_placement_id"].as_str().unwrap().to_string();
    let mount = open.ok("add_coordinate", json!({"tree": conn_tree, "parent_coord_id": root_id, "edge": "direct", "target_at": "Lit2025/1"}));
    open.ok("add_coordinate", json!({"tree": conn_tree, "parent_coord_id": mount["coord_id"], "edge": "side", "target_at": "1/2"}));

    // 1. Literature-scoped read: true only for non-Hub Literature Cards; false for Hub, Topic, Tree.
    let mut lit = scratch.mcp(&["--scope", "literature"]);
    assert_eq!(lit.ok("get_card", json!({"at": "Lit2025/1"}))["can_style_card"], true);
    assert_eq!(lit.ok("get_card", json!({"at": "Lit2025/1"}))["can_style_tree"], false);
    assert_eq!(lit.ok("get_card", json!({"at": "Lit2025/1|a"}))["can_style_card"], false);
    assert_eq!(lit.ok("get_card", json!({"at": "1/2"}))["can_style_card"], false);
    let lit_tree = lit.ok("get_connection_tree", json!({"tree": conn_tree}));
    assert_eq!(lit_tree["can_style_tree"], false);
    let lit_station = lit_tree["coordinates"].as_array().unwrap().iter().find(|s| s["home_address"] == "Lit2025/1").unwrap();
    let topic_station = lit_tree["coordinates"].as_array().unwrap().iter().find(|s| s["home_address"] == "1/2").unwrap();
    assert_eq!(lit_station["can_style_card"], true);
    assert_eq!(lit_station["can_style_tree"], false);
    assert_eq!(topic_station["can_style_card"], false);
    for view in ["full", "text"] {
        let bulk = lit.ok("get_cards", json!({"addresses": ["Lit2025/1", "1/2"], "view": view}));
        assert_eq!(bulk["cards"][0]["can_style_card"], true);
        assert_eq!(bulk["cards"][1]["can_style_card"], false);
        assert_eq!(bulk["cards"][0]["can_style_tree"], false);
    }
    for tool in ["list_coordinates", "list_placements"] {
        let places = lit.ok(tool, json!({"at": "Lit2025/1"}));
        for station in places["coordinates"].as_array().unwrap() {
            assert_eq!(station["can_style_card"], true);
            assert_eq!(station["can_style_tree"], false);
        }
    }

    // 2. --allow + --beneath: true only on allowed card (1/2), false on unlisted Lit2025/1, false on beneath anchor 1/1|a, false on tree.
    let allow_file = scratch.list_file("allow.txt", &["1/2"]);
    let beneath_file = scratch.list_file("beneath.txt", &["1/1|a"]);
    let mut scoped = scratch.mcp(&["--scope", "open", "--allow", &allow_file, "--beneath", &beneath_file]);
    assert_eq!(scoped.ok("get_card", json!({"at": "1/2"}))["can_style_card"], true);
    assert_eq!(scoped.ok("get_card", json!({"at": "1/2"}))["can_style_tree"], false);
    assert_eq!(scoped.ok("get_card", json!({"at": "Lit2025/1"}))["can_style_card"], false);
    assert_eq!(scoped.ok("get_card", json!({"at": "1/1|a"}))["can_style_card"], false);
    let mut beneath_only = scratch.mcp(&["--beneath", &beneath_file]);
    let anchor = beneath_only.ok("get_card", json!({"at": "1/1|a"}));
    assert_eq!(anchor["can_style_card"], false);
    assert_eq!(anchor["can_style_tree"], false);
}
