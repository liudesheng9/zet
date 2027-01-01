//! Release B checker boundary and report coverage.
//! Owner: Xingtong Chen

#![cfg(feature = "cli")]

use serde_json::json;
use zt_check::check::run;
use zt_check::post_digest::tree::{check_tree_data, format_text};

#[test]
fn triage_rejects_conflicting_options_before_opening_the_archive() {
    let cases: &[(&[&str], &str)] = &[
        (&["--post-triage-all", "--tree", "K", "--model", "K/2"], "name one input"),
        (&["--post-triage-all", "--addresses", "K/2"], "requires --tree"),
        (&["--post-triage-all", "--model", "K/2", "--settings"], "separate audit"),
        (&["--post-triage-all", "--tree", "K", "--snapshot", "saved.json"], "--snapshot"),
        (&["--post-triage-all", "--model", "K/2", "--skip-concept"], "--tree only"),
        (&["--post-triage-all", "--model", "K/2", "--heads", "K/2"], "--tree only"),
        (&["--post-triage-all", "--tree", "K", "--heads", "K/2,"], "non-empty"),
        (&["--post-triage-all", "--tree", "K", "--format", "text"], "uses --format json"),
    ];
    for &(args, expected) in cases {
        let args = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        let Err(error) = run(&args, None) else {
            panic!("accepted conflicting options {args:?}");
        };
        assert!(error.to_string().contains(expected), "{args:?}: {error:#}");
    }
}

#[test]
fn tree_report_preserves_top_line_and_snapshot_diagnostic_order() {
    let cards = vec![
        json!({"address": "K", "edge": "root", "type": "idea"}),
        json!({"address": "K/1", "edge": "direct", "parent": "K", "type": "model", "title": "Chapter 1"}),
        json!({"address": "K/2", "edge": "direct", "parent": "K/1", "type": "idea", "title": "Chapter 2"}),
        json!({"address": "K/9", "edge": "direct", "parent": "K/1", "type": "idea"}),
        json!({"address": "K/1|a", "edge": "side", "parent": "K/1", "type": "model", "title": "Nested"}),
        json!({"address": "K/1|a|a", "edge": "side", "parent": "K/1|a", "type": "idea"}),
    ];
    let link = json!({"source": "K/1", "target": "missing"});
    let broken = [json!({"source": "Other/1", "target": "K/1"}), link.clone()];
    let report = check_tree_data("K", &cards, &broken, Some(&cards[..5]));
    assert!(!report.ok);
    assert_eq!(
        format_text(&report),
        vec![
            "   1 model      4 Chapter 1".to_owned(),
            "   2 idea       1 Chapter 2".to_owned(),
            format!("broken: {link}"),
            "5 Cards before, 6 now".to_owned(),
            "Chapter 1: 2 Cards before, 3 now".to_owned(),
            "Nested: 1 Cards before, 2 now".to_owned(),
        ]
    );
}
