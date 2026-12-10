//! A Card's coordinates in every tree (zt 0.67.0): the page reads, with each Topic or Literature
//! tree, where its Cards also stand (Connection-tree stations and Topic-side mounts), so the Map
//! and the reader can stamp every coordinate on the Card's head.

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;

use gui_client::Gui;
use mcp_client::ScratchBox;
use serde_json::{Value, json};
use std::{fs, path::Path};

#[test]
fn a_tree_answer_names_where_its_cards_also_stand() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_literature", json!({"bibtex": "@book{Coord2020, title={Coordinates}}"}));
    mcp.ok("create_successor", json!({"at": "Coord2020", "title": "一", "body": "一。\n\n来源：[[Coord2020]] §1"}));
    mcp.ok("create_successor", json!({"at": "Coord2020/1", "title": "二", "body": "二。\n\n来源：[[Coord2020]] §2"}));
    mcp.ok("create_literature", json!({"bibtex": "@book{Other2020, title={Other}}"}));
    mcp.ok("create_connection_tree", json!({"title": "Reading line"}));
    mcp.ok("place_card", json!({"host": "~1", "parent_coord": "~1/0", "target_at": "Coord2020", "gloss": "the book"}));
    mcp.ok("place_card", json!({"host": "~1", "parent_coord": "~1/1", "target_at": "Coord2020/2"}));
    mcp.ok("create_topic", json!({"title": "Topic", "body": "t"}));
    mcp.ok("create_successor", json!({"at": "0/0", "title": "Anchor", "body": "a"}));
    mcp.ok("add_coordinate", json!({"tree": "0", "parent_coord": "0/1", "edge": "side", "target_at": "Coord2020/2"}));

    let gui = Gui::connect(scratch.cmd());
    let tree = gui.get("/api/tree?id=Coord2020");
    let elsewhere = &tree["elsewhere"];
    assert_eq!(elsewhere["Coord2020"][0]["coord"], "~1/1", "{tree}");
    assert_eq!(elsewhere["Coord2020"][0]["host"], "~1");
    assert_eq!(elsewhere["Coord2020"][0]["gloss"], "the book");
    let second: Vec<&str> = elsewhere["Coord2020/2"].as_array().unwrap().iter().filter_map(|p| p["coord"].as_str()).collect();
    assert_eq!(second, vec!["0/1|a", "~1/2"], "a station and a Topic Secondary Coordinate, in coordinate order");
    assert!(elsewhere.get("Coord2020/1").is_none(), "a Card that stands nowhere else has no entry");
    // Another book with the same prefix of letters is not read into this one.
    let other = gui.get("/api/tree?id=Other2020");
    assert_eq!(other["elsewhere"], json!({}));

    // A card outside the open tree (the Table, a preview) asks for every coordinate of its Card.
    let places = gui.get("/api/places?ats=Coord2020/2,Coord2020/1,Missing2020/9");
    assert_eq!(places["archive_revision"], tree["archive_revision"], "{places}");
    let coords = |at: &str| -> Vec<(String, bool)> {
        places["places"][at].as_array().unwrap().iter()
            .map(|p| (p["coord"].as_str().unwrap().to_string(), p["is_filing"].as_bool().unwrap())).collect()
    };
    assert_eq!(coords("Coord2020/2"), vec![("0/1|a".into(), false), ("Coord2020/2".into(), true), ("~1/2".into(), false)]);
    assert_eq!(coords("Coord2020/1"), vec![("Coord2020/1".into(), true)]);
    assert_eq!(places["places"]["Missing2020/9"], json!([]), "an address with no Card has no places");
}

#[test]
fn an_export_keeps_bookmark_destinations_and_tree_metadata_at_the_captured_revision() {
    let scratch = ScratchBox::up();
    let mut mcp = scratch.mcp(&[]);
    mcp.ok("create_topic", json!({"title": "Agent source", "body": "Source text."}));

    let gui = Gui::connect(scratch.cmd());
    let tree = gui.conn("create_connection_tree", json!({"workspace": "human", "title": "Reading line"}));
    let handle = tree["tree"].as_str().unwrap();
    let mount = gui.conn("add_coordinate", json!({
        "tree": handle, "parent_coord_id": tree["root_placement_id"], "edge": "direct", "target_at": "0/0",
    }));
    let id = mount["coord_id"].as_str().unwrap();
    let body = format!(
        "Plain place:{id}. [inline](place:{id}) and [reference][ref].\n\n\
         `[code](place:{id})`\n\n<!-- [comment](place:{id}) -->\n\n\
         ```md\n[fenced]: place:{id}\n```\n\n\
         [ref]: <place:{id}> \"place:{id}\"\n[unused]: place:{id}"
    );
    let source = gui.conn("create_connection_card", json!({
        "tree": handle, "parent_placement_id": id, "title": "Bookmarks", "body": body,
    }));
    let edge_note = format!("Literal place:{id} in the edge note.");
    let edge = gui.conn("connect_placements", json!({
        "tree": handle, "from_placement_id": source["coord_id"], "to_placement_id": id,
        "direction": "directed", "relation_label": "references", "note": edge_note,
    }));

    let result = gui.post("/api/export", &json!({"tree": handle}));
    let folder = Path::new(result["folder"].as_str().unwrap());
    let data: Value = serde_json::from_slice(&fs::read(folder.join("cards.json")).unwrap()).unwrap();
    assert_eq!(data["exported"]["archive_revision"], edge["archive_revision"]);
    assert_eq!(data["tree"]["kind"], "connection");
    assert_eq!(data["tree"]["workspace"], "human");
    let cards = data["cards"].as_array().unwrap();
    let mounted = cards.iter().find(|card| card["address"] == "0/0").unwrap();
    assert_eq!(mounted["workspace"], "agent");
    let card = cards.iter().find(|card| card["address"] == source["address"]).unwrap();
    assert!(card.get("workspace").is_none(), "the native Card inherits the tree Workspace");

    let station = data["coordinates"][1]["coord_id"].as_str().unwrap();
    assert_eq!(data["coordinates"][1]["address"], "0/0");
    let connection = &data["connection_tree"]["connections"][0];
    assert_eq!(connection["from"], data["coordinates"][2]["coord_id"]);
    assert_eq!(connection["to"], station);
    assert_eq!(connection["note"], edge_note);

    let text = card["text"].as_str().unwrap();
    for expected in [
        format!("[inline](place:{station})"),
        format!("[ref]: <place:{station}> \"place:{id}\""),
        format!("[unused]: place:{station}"),
        format!("Plain place:{id}."),
        format!("`[code](place:{id})`"),
        format!("<!-- [comment](place:{id}) -->"),
        format!("[fenced]: place:{id}"),
    ] {
        assert!(text.contains(&expected), "missing {expected:?} in {text}");
    }
    let html = card["html"].as_str().unwrap();
    assert_eq!(html.matches(&format!("href=\"#/place/{station}\"")).count(), 2, "{html}");
    assert_eq!(html.matches(&format!("data-target=\"place:{station}\"")).count(), 2, "{html}");
    assert!(html.contains(&format!("<code>[code](place:{id})</code>")), "{html}");
    assert!(html.contains(&format!("[fenced]: place:{id}")), "{html}");
    assert!(!html.contains(&format!("href=\"#/place/{id}\"")), "{html}");
}
