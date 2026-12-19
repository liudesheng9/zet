//! CLI boundary coverage for Release B checker options.
//! Owner: Xingtong Chen

#![cfg(feature = "cli")]

use zt_check::check::run;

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
