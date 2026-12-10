//! MCP, WriteScope, and Term/Side orthogonality tests for Free Card Styles.

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;

use gui_client::Gui;
use mcp_client::{Mcp, ScratchBox};
use serde_json::{Value, json};

const ICON_SVG: &str =
    r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></svg>"#;
const SEAL_SVG: &str =
    r#"<svg viewBox="0 0 24 24"><polygon points="12,2 22,20 2,20" fill="currentColor"/></svg>"#;

fn style_id(created: &Value) -> &str {
    created["style"]["style_id"].as_str().expect("style ID")
}

fn sorted_ids<const N: usize>(mut ids: [&str; N]) -> Value {
    ids.sort_unstable();
    json!(&ids[..])
}

#[test]
fn mcp_manages_agent_styles_and_refuses_human_cards_even_in_agent_connection_tree() {
    let scratch = ScratchBox::up();
    let gui = Gui::connect(scratch.cmd());

    // The owner styles a Human Card before the agent mounts it.
    gui.post("/api/create", &json!({"kind": "topic", "workspace": "human", "text": "# Human Topic\n\nH."}));
    gui.post("/api/create", &json!({"kind": "direct", "at": "0/0", "text": "# Human Card\n\nH body."}));
    let human = gui.post(
        "/api/styles/create",
        &json!({"workspace": "human", "name": "HumanOnly", "fill": "#dcefea"}),
    );
    let human_style = style_id(&human);
    gui.post("/api/card/surface", &json!({"at": "0/1", "style_id": human_style}));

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

    let icon = mcp.ok(
        "create_card_style",
        json!({"workspace": "agent", "name": "AgentFlag", "svg": ICON_SVG}),
    );
    let surface = mcp.ok("create_card_style", json!({"name": "AgentRose", "fill": "#fde8e8", "edge": "#9b1c1c"}));
    let swap = mcp.ok("create_card_style", json!({"name": "AgentBlue", "fill": "#dbeafe"}));
    let icon_id = style_id(&icon);
    let surface_id = style_id(&surface);
    let swap_id = style_id(&swap);

    let native = mcp.ok("create_connection_card", json!({"tree": conn_tree, "parent_placement_id": mount_coord_id, "edge": "direct", "title": "Native", "body": "Agent note."}));
    let native_handle = native["handle"].as_str().unwrap().to_string();

    let add_icon = mcp.ok("add_card_style", json!({"at": native_handle, "style_id": icon_id}));
    assert_eq!(add_icon["changed"], true);
    assert_eq!(add_icon["address"], native_handle);
    assert_eq!(add_icon["style_ids"], json!([icon_id]));
    let add_surface = mcp.ok("add_card_style", json!({"at": native_handle, "style_id": surface_id}));
    assert_eq!(add_surface["changed"], true);
    assert_eq!(add_surface["style_ids"], sorted_ids([icon_id, surface_id]));
    assert!(
        add_surface["archive_revision"].as_u64().unwrap() > add_icon["archive_revision"].as_u64().unwrap()
    );
    let duplicate = mcp.ok("add_card_style", json!({"at": native_handle, "style_id": icon_id}));
    assert_eq!(duplicate["changed"], false);
    assert_eq!(duplicate["style_ids"], add_surface["style_ids"]);
    assert_eq!(duplicate["archive_revision"], add_surface["archive_revision"]);

    let conflict = mcp.refused("add_card_style", json!({"at": native_handle, "style_id": swap_id}));
    assert_eq!(conflict["error"], "surface_style_conflict", "{conflict}");
    let bad_surface = mcp.refused("set_card_surface", json!({"at": native_handle, "style_id": icon_id}));
    assert!(bad_surface.to_string().contains("not_a_surface_style"), "{bad_surface}");
    let native_read = mcp.ok("get_card", json!({"at": native_handle}));
    assert_eq!(native_read["card_id"], add_icon["card_id"]);
    assert_eq!(native_read["style_ids"], add_surface["style_ids"]);
    assert_eq!(native_read["archive_revision"], add_surface["archive_revision"]);
    assert_eq!(native_read["tree_style_id"], Value::Null);
    assert_eq!(native_read["styles"], json!({
        (icon_id): icon["style"],
        (surface_id): surface["style"],
    }));
    assert!(native_read.get("style").is_none());
    assert!(native_read.get("tree_style").is_none());
    assert_eq!(native_read["can_style_card"], true);
    assert_eq!(native_read["can_style_tree"], true);

    let swapped = mcp.ok("set_card_surface", json!({"at": native_handle, "style_id": swap_id}));
    assert_eq!(swapped["changed"], true);
    assert_eq!(swapped["style_ids"], sorted_ids([icon_id, swap_id]));
    let cleared = mcp.ok("set_card_surface", json!({"at": native_handle, "style_id": null}));
    assert_eq!(cleared["changed"], true);
    assert_eq!(cleared["style_ids"], json!([icon_id]));
    let removed = mcp.ok("remove_card_style", json!({"at": native_handle, "style_id": icon_id}));
    assert_eq!(removed["changed"], true);
    assert_eq!(removed["style_ids"], json!([]));

    let human_mount = format!("place:{mount_coord_id}");
    let human_read = mcp.ok("get_card", json!({"at": human_mount}));
    for value in [&human_read, &human_read["station"]] {
        assert_eq!(value["can_style_card"], false);
        assert_eq!(value["can_style_tree"], false);
        assert_eq!(value["style_ids"], json!([human_style]));
        assert_eq!(value["tree_style_id"], Value::Null);
    }
    assert_eq!(human_read["styles"][human_style], human["style"]);

    let listed = mcp.ok("list_card_styles", json!({"workspace": "all"}));
    assert_eq!(listed["styles"].as_array().unwrap().len(), 4);

    let err_human_update = mcp.refused("update_card_style", json!({"style_id": human_style, "name": "Hacked", "fill": "#111111"}));
    assert!(err_human_update.to_string().contains("human"), "{err_human_update}");

    let err_human_delete = mcp.refused("delete_card_style", json!({"style_id": human_style}));
    assert!(err_human_delete.to_string().contains("human"), "{err_human_delete}");

    for (tool, agent_style) in [
        ("add_card_style", icon_id),
        ("remove_card_style", icon_id),
        ("set_card_surface", surface_id),
    ] {
        let err = mcp.refused(tool, json!({"at": human_mount, "style_id": agent_style}));
        assert!(err.to_string().contains("human"), "{tool}: {err}");
    }
    for tool in ["add_card_style", "set_card_surface"] {
        let err = mcp.refused(tool, json!({"at": native_handle, "style_id": human_style}));
        assert!(err.to_string().contains("human"), "{tool}: {err}");
    }
    let absent = mcp.ok("remove_card_style", json!({"at": native_handle, "style_id": human_style}));
    assert_eq!(absent["changed"], false);
    assert_eq!(absent["style_ids"], json!([]));
    assert_eq!(absent["archive_revision"], removed["archive_revision"]);
    let err = mcp.refused("remove_card_style", json!({"at": human_mount, "style_id": human_style}));
    assert!(err.to_string().contains("human"), "{err}");
    let err = mcp.refused("set_card_surface", json!({"at": human_mount, "style_id": null}));
    assert!(err.to_string().contains("human"), "{err}");

    let err_human_tree = mcp.refused("set_tree_style", json!({"tree": "0", "style_id": surface_id}));
    assert!(err_human_tree.to_string().contains("human"), "{err_human_tree}");
    assert_eq!(mcp.ok("get_card", json!({"at": human_mount}))["style_ids"], json!([human_style]));
    assert_eq!(mcp.ok("get_card", json!({"at": native_handle}))["style_ids"], json!([]));
}

fn exercise_scoped_card_styles(mcp: &mut Mcp, at: &str, icon: &str, surface: &str) {
    let added = mcp.ok("add_card_style", json!({"at": at, "style_id": icon}));
    assert_eq!(added["style_ids"], json!([icon]));
    let surfaced = mcp.ok("set_card_surface", json!({"at": at, "style_id": surface}));
    assert_eq!(surfaced["style_ids"], sorted_ids([icon, surface]));
    let removed = mcp.ok("remove_card_style", json!({"at": at, "style_id": icon}));
    assert_eq!(removed["style_ids"], json!([surface]));
    for result in [added, surfaced, removed] {
        assert_eq!(result["changed"], true, "{at}: {result}");
    }
}

fn assert_style_scope_refused(mcp: &mut Mcp, at: &str, icon: &str, surface: &str) {
    for (tool, id) in [
        ("add_card_style", icon),
        ("remove_card_style", icon),
        ("set_card_surface", surface),
    ] {
        let refused = mcp.refused(tool, json!({"at": at, "style_id": id}));
        assert_eq!(refused["error"], "scope_refused", "{tool} at {at}: {refused}");
    }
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

    let surface = open.ok("create_card_style", json!({"name": "LitMark", "edge": "#2c5aa8"}));
    let icon = open.ok("create_card_style", json!({"name": "LitIcon", "svg": ICON_SVG}));
    let s_id = style_id(&surface);
    let icon_id = style_id(&icon);

    let mut lit_mcp = scratch.mcp(&["--scope", "literature"]);
    exercise_scoped_card_styles(&mut lit_mcp, "Smith2024/1", icon_id, s_id);
    for at in ["0/1", "Smith2024/1|a"] {
        assert_style_scope_refused(&mut lit_mcp, at, icon_id, s_id);
    }
    for (tool, args) in [
        ("create_card_style", json!({"name": "New", "fill": "#abcdef"})),
        ("update_card_style", json!({"style_id": s_id, "name": "Renamed", "edge": "#2c5aa8"})),
        ("delete_card_style", json!({"style_id": s_id})),
        ("set_tree_style", json!({"tree": "Smith2024", "style_id": s_id})),
    ] {
        let refused = lit_mcp.refused(tool, args);
        assert_eq!(refused["error"], "scope_refused", "{tool}: {refused}");
    }

    let allow_file = scratch.list_file("allow.txt", &["0/2"]);
    let beneath_file = scratch.list_file("beneath.txt", &["0/1|a"]);
    let mut allow_only = scratch.mcp(&["--allow", &allow_file]);
    assert_style_scope_refused(&mut allow_only, "0/1", icon_id, s_id);
    let mut beneath_only = scratch.mcp(&["--beneath", &beneath_file]);
    for at in ["0/2", "0/1|a"] {
        assert_style_scope_refused(&mut beneath_only, at, icon_id, s_id);
    }
    let mut scoped_mcp = scratch.mcp(&["--scope", "open", "--allow", &allow_file, "--beneath", &beneath_file]);
    exercise_scoped_card_styles(&mut scoped_mcp, "0/2", icon_id, s_id);
    let made = scoped_mcp.ok("create_successor", json!({"at": "0/1|a", "kind": "side", "title": "MadeSide", "body": "S."}));
    exercise_scoped_card_styles(&mut scoped_mcp, made["address"].as_str().unwrap(), icon_id, s_id);
    assert_eq!(scoped_mcp.ok("get_card", json!({"at": made["address"]}))["can_style_card"], true);

    for at in ["0/1", "0/1|a"] {
        assert_style_scope_refused(&mut scoped_mcp, at, icon_id, s_id);
    }
    for (tool, args) in [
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

    let egypt = mcp.ok("create_card_style", json!({
        "name": "Egypt", "fill": "#fff2cc", "edge": "#7f6000", "svg": SEAL_SVG,
    }));
    let biography = mcp.ok("create_card_style", json!({"name": "Biography", "svg": ICON_SVG}));
    let revisit = mcp.ok("create_card_style", json!({"name": "Revisit", "fill": "#f7d6dc", "edge": "#8b1e2f"}));
    let expected = sorted_ids([style_id(&egypt), style_id(&biography), style_id(&revisit)]);
    for style in [&egypt, &biography] {
        mcp.ok("add_card_style", json!({"at": head_addr, "style_id": style_id(style)}));
    }
    mcp.ok("set_card_surface", json!({"at": head_addr, "style_id": style_id(&revisit)}));

    let terms_after = mcp.ok("get_terms", json!({"at": "TermBook2024/1"}));
    let card_after = mcp.ok("get_card", json!({"at": head_addr}));
    for field in ["rows", "heads", "parts", "unfiled", "uses", "coverage", "faults"] {
        assert_eq!(terms_before[field], terms_after[field], "{field}");
    }
    assert_eq!(terms_after["heads"].as_array().unwrap().len(), 1);
    assert_eq!(terms_after["heads"][0]["address"], head_addr);
    assert_eq!(terms_after["heads"][0]["role"], "card");
    assert_eq!(terms_after["heads"][0]["uses"], 1);
    assert_eq!(terms_after["coverage"], terms_before["coverage"]);

    assert_eq!(card_before["type"], "term");
    assert_eq!(card_before["term"], "均衡");
    assert_eq!(card_before["term_role"], "card");
    assert_eq!(card_before["term_list"], "TermBook2024/1");
    assert_eq!(card_before["term_uses"], 1);
    assert_eq!(card_before["style_ids"], json!([]));
    for field in ["type", "term", "term_role", "term_list", "term_uses", "inbound", "body"] {
        assert_eq!(card_before[field], card_after[field], "{field}");
    }
    assert_eq!(card_after["style_ids"], expected);
    assert_eq!(card_after["tree_style_id"], Value::Null);

    let checker = zt_check::core::Check::new(zt_check::core::Limits::default(), false, "");
    let before_report = checker.report(std::slice::from_ref(&card_before));
    assert!(before_report.iter().any(|diagnostic| diagnostic.rule == "T1"), "{before_report:#?}");
    assert_eq!(checker.report(std::slice::from_ref(&card_after)), before_report);

    let tree_view = mcp.ok("get_connection_tree", json!({"tree": conn_tree}));
    assert_eq!(tree_view["styles"], card_after["styles"]);
    assert_eq!(tree_view["styles"].as_object().unwrap().len(), 3);
    for style in [&egypt, &biography, &revisit] {
        assert_eq!(tree_view["styles"][style_id(style)], style["style"]);
    }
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
        assert_eq!(station["type"], "term");
        assert_eq!(station["card_id"], card_after["card_id"]);
        assert_eq!(station["style_ids"], expected);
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
    let icon = open.ok("create_card_style", json!({"name": "Icon", "svg": ICON_SVG}));
    let surface_id = style_id(&style);
    let icon_id = style_id(&icon);
    let expected = sorted_ids([surface_id, icon_id]);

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
    for at in ["Lit2025/1", "1/2"] {
        open.ok("add_card_style", json!({"at": at, "style_id": icon_id}));
        open.ok("set_card_surface", json!({"at": at, "style_id": surface_id}));
    }
    open.ok("set_tree_style", json!({"tree": "Lit2025", "style_id": icon_id}));

    // 1. Literature-scoped read: true only for non-Hub Literature Cards; false for Hub, Topic, Tree.
    let mut lit = scratch.mcp(&["--scope", "literature"]);
    let lit_read = lit.ok("get_card", json!({"at": "Lit2025/1"}));
    assert_eq!(lit_read["can_style_card"], true);
    assert_eq!(lit_read["can_style_tree"], false);
    assert_eq!(lit_read["style_ids"], expected);
    assert_eq!(lit_read["tree_style_id"], icon_id);
    assert_eq!(lit_read["styles"][icon_id], icon["style"]);
    assert_eq!(lit_read["styles"][surface_id], style["style"]);
    assert_eq!(lit.ok("get_card", json!({"at": "Lit2025/1|a"}))["can_style_card"], false);
    assert_eq!(lit.ok("get_card", json!({"at": "1/2"}))["can_style_card"], false);
    let lit_tree = lit.ok("get_connection_tree", json!({"tree": conn_tree}));
    assert_eq!(lit_tree["can_style_tree"], false);
    let lit_station = lit_tree["coordinates"].as_array().unwrap().iter().find(|s| s["home_address"] == "Lit2025/1").unwrap();
    let topic_station = lit_tree["coordinates"].as_array().unwrap().iter().find(|s| s["home_address"] == "1/2").unwrap();
    assert_eq!(lit_station["can_style_card"], true);
    assert_eq!(lit_station["can_style_tree"], false);
    assert_eq!(topic_station["can_style_card"], false);
    assert_eq!(lit_station["style_ids"], expected);
    assert_eq!(lit_station["tree_style_id"], icon_id);
    assert_eq!(topic_station["style_ids"], expected);
    assert_eq!(topic_station["tree_style_id"], Value::Null);
    assert_eq!(lit_tree["styles"], lit_read["styles"]);
    for view in ["full", "text"] {
        let bulk = lit.ok("get_cards", json!({"addresses": ["Lit2025/1", "1/2"], "view": view}));
        assert_eq!(bulk["cards"][0]["can_style_card"], true);
        assert_eq!(bulk["cards"][1]["can_style_card"], false);
        assert_eq!(bulk["cards"][0]["can_style_tree"], false);
        assert_eq!(bulk["cards"][0]["style_ids"], expected);
        assert_eq!(bulk["cards"][0]["tree_style_id"], icon_id);
        assert_eq!(bulk["cards"][1]["style_ids"], expected);
        assert_eq!(bulk["cards"][1]["tree_style_id"], Value::Null);
        assert_eq!(bulk["styles"], lit_read["styles"]);
    }
    for tool in ["list_coordinates", "list_placements"] {
        let places = lit.ok(tool, json!({"at": "Lit2025/1"}));
        assert_eq!(places["styles"], lit_read["styles"]);
        for station in places["coordinates"].as_array().unwrap() {
            assert_eq!(station["can_style_card"], true);
            assert_eq!(station["can_style_tree"], false);
            assert_eq!(station["style_ids"], expected);
            assert_eq!(station["tree_style_id"], icon_id);
        }
    }

    // 2. --allow + --beneath: true only on allowed card (1/2), false on unlisted Lit2025/1, false on beneath anchor 1/1|a, false on tree.
    let allow_file = scratch.list_file("allow.txt", &["1/2"]);
    let beneath_file = scratch.list_file("beneath.txt", &["1/1|a"]);
    let mut scoped = scratch.mcp(&["--scope", "open", "--allow", &allow_file, "--beneath", &beneath_file]);
    let allowed = scoped.ok("get_card", json!({"at": "1/2"}));
    assert_eq!(allowed["can_style_card"], true);
    assert_eq!(allowed["can_style_tree"], false);
    assert_eq!(allowed["style_ids"], expected);
    assert_eq!(allowed["tree_style_id"], Value::Null);
    let unlisted = scoped.ok("get_card", json!({"at": "Lit2025/1"}));
    assert_eq!(unlisted["can_style_card"], false);
    assert_eq!(unlisted["style_ids"], expected);
    assert_eq!(unlisted["tree_style_id"], icon_id);
    assert_eq!(scoped.ok("get_card", json!({"at": "1/1|a"}))["can_style_card"], false);
    let mut beneath_only = scratch.mcp(&["--beneath", &beneath_file]);
    let anchor = beneath_only.ok("get_card", json!({"at": "1/1|a"}));
    assert_eq!(anchor["can_style_card"], false);
    assert_eq!(anchor["can_style_tree"], false);
}
