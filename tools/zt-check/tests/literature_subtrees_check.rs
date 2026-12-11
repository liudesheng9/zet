use serde_json::json;
use zt_check::core::{Check, Limits, is_literature_note};
use zt_check::scope::{literature_violation, topic_links};
use zt_check::text::literature_tree;

#[test]
fn attached_subtree_addresses_are_not_literature_notes_or_books() {
    for addr in ["Hart1995~1", "Hart1995~1#4", "Hart1995~1/2", "Hart1995~1/2|a"] {
        assert_eq!(literature_tree(addr), None, "{addr} must not resolve to a literature_tree");
    }
    assert_eq!(literature_tree("Hart1995").as_deref(), Some("Hart1995"));
    assert_eq!(literature_tree("Hart1995/2").as_deref(), Some("Hart1995"));

    let entries = vec![json!({
        "address": "Hart1995~1/2",
        "tree": "Hart1995~1",
        "workspace": "agent",
        "category": "idea",
        "title": "Subtree Station",
        "body": "Notes."
    })];
    assert!(!is_literature_note(&entries[0]));
    let diagnostics = Check::new(Limits::default(), false, "").report(&entries);
    assert!(
        diagnostics.iter().all(|d| d.address == "Hart1995~1/2"),
        "{diagnostics:?}"
    );
}

#[test]
fn literature_scope_catches_attached_subtree_links() {
    assert_eq!(
        topic_links("See [[Hart1995~1]] and [[Hart1995~1#4]] and [[Hart1995/2]]."),
        vec!["Hart1995~1", "Hart1995~1#4"]
    );
    let violation = literature_violation(
        "create_successor",
        &json!({"at": "Hart1995", "title": "Bad", "body": "See [[Hart1995~1#4]]."}),
    );
    assert!(violation.is_some(), "literature_violation must reject [[Hart1995~1#4]]");
}
