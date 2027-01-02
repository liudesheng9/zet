//! zt-digest: the book digest's tools as one binary (tools/zt-digest).
//!
//!   zt-digest call  <file|-> [-From N -Addresses a,b] [-Log f] [-Allow f] [-Moves f] [-SrcLog f] [-TopicGate f]
//!   zt-digest call  -Tool <tool> [-Json '{...}']
//!   zt-digest audit -CitationKey <key> -Out <folder> ...      (digest-audit.ps1)
//!   zt-digest card  -Step plan|apply|check|report|precheck -Work <folder> ...   (card-compiler.ps1)
//!   zt-digest model -Step <step> ...                          (model-compiler.ps1)
//!   zt-digest model-context / list-models ...                 (model-context.ps1, list-models.ps1)
//!   zt-digest finalize -Step plan|scope|refresh|final -Out <out> ...   (the finite finalization, #86)
//!   zt-digest concepts -Step prepare|judge|report|decision -Staging <folder> ...   (the concept review, #97)
//!   zt-digest register -Step plan|apply|check -Work <folder> [-Review <report>] ...   (the concept register, #101)
//!   zt-digest join  -Step plan|apply -Work <folder> [-File <selection>] ...   (existing Topic pairs and one approved join, #109)
//!   zt-digest pilot -Step plan|preflight|qualify -Staging <out> -Work <folder> ...   (the one-book pilot gate, #117)
//!   zt-digest publish -Step plan|apply|check -Work <folder> [-Register <p>] [-Hub <p>] [-File <s>] ...   (the existing-register and crossing-hub publication gate, #119)
//!   zt-digest resolve -Step plan|apply|check -Work <folder> [-File <s>] ...   (a separately selected historical resolution batch, #122)
//!   zt-digest term-cards -Step plan|jobs|precheck|check|... -Staging <folder> ...   (the Term-card compiler, #159, #166)
//!   zt-digest term-link  -Step plan|apply -Staging <folder> ...   (the deterministic Term-link pass, #160)
//!   zt-digest coverage -Out <staging> [-Group N] [-Draft <file>] [-Step]   (the notes coverage, #185)
//!
//! Each tool takes the parameters of the PowerShell script it replaces, in the
//! same `-Name value` form (names ignore case; a switch is `-Name` alone), and
//! prints what that script printed: a compiler step ends with one compact JSON
//! line. One process holds one `zt mcp` for all its reads and writes, and runs
//! zt-check in-process, so a step starts no pwsh, no helper, and no checker.

mod args;
mod audit;
mod backfill;
mod backup;
mod batch_runner;
mod figure_explain;
mod bridge;
mod calls;
mod canon;
mod cited;
mod cited_cards;
mod card;
mod check;
mod concepts;
mod coverage;
mod earlier;
mod event;
mod faults;
mod figures;
mod finalize;
mod finding;
mod gate;
mod hub;
mod ledger;
mod link_gap;
mod lockcheck;
mod math;
mod model;
mod model_explain;
mod model_map;
mod organize;
mod pilot;
mod prepare;
mod publish;
mod ps;
mod register;
mod report;
mod resolve;
mod restate;
mod skeleton;
mod snapshot;
mod term_cards;
mod term_pilot;
mod term_standard;
mod term_sync;
mod term_link;
mod terms;
mod topic_home;
mod grow;
mod grow_next;
mod topic_join;
mod util;
mod zt;

use anyhow::{Context, Result};

/// `zt-digest service-wait [-Wait <0..120>] [-Out <staging>]`: R320's stage health check.
///
/// It asks `zt status` at bounded intervals and waits at most `-Wait` seconds for the configured
/// restart/autostart path. It never launches a daemon of its own: `zt status` is the one path
/// that clears a stale record and starts one service, so concurrent stages share one restart.
/// After a valid restart it reconnects one client, which reports the archive revision the stage
/// continues on; the stage's own receipt replay is what reconciles writes the disappearance
/// interrupted. A service that stays down is one infrastructure fault (exit 4) that leaves the
/// run's units and files exactly as they are.
fn service_wait_cli(argv: &[String]) -> Result<i32> {
    let a = args::Args::parse(argv, &["Wait", "Out"], &[])?;
    let wait: u64 = if a.has("Wait") {
        a.required("Wait")?
            .parse()
            .ok()
            .filter(|seconds| *seconds <= 120)
            .context("-Wait must be a whole number of seconds from 0 through 120")?
    } else {
        120
    };
    let program = std::env::var("ZT_CHECK_ZT").unwrap_or_else(|_| "zt".to_string());
    let started = std::time::Instant::now();
    match zt_check::mcp::ensure_service(&program, std::time::Duration::from_secs(wait)) {        Ok(Some(facts)) => {
            // One client, opened after the restart: this is the reconnection the stage continues on.
            let reconnected = zt::start().is_ok();
            let archive = zt_check::mcp::observed_service().unwrap_or(facts);
            let value = serde_json::json!({
                "schema_version": 1,
                "ok": true,
                "state": "up",
                "waited_ms": started.elapsed().as_millis() as u64,
                "pid": archive.pid.clone(),
                "archive_root": archive.archive_root.as_ref().map(|root| root.display().to_string()),
                "archive_revision": archive.revision,
                "last_exit_abnormal": archive.last_exit_abnormal,
                "reconnected": reconnected,
                "stage": zt::staging().map(|out| out.display().to_string()),
            });
            util::print_line(&util::compact(&value))?;
            Ok(0)
        }
        Ok(None) => {
            // The program is not a `zt` that answers `status` (an isolated stand-in): nothing was
            // observed, so nothing is asserted about the service.
            let value = serde_json::json!({
                "schema_version": 1, "ok": true, "state": "unobserved",
                "waited_ms": started.elapsed().as_millis() as u64, "reconnected": false,
            });
            util::print_line(&util::compact(&value))?;
            Ok(0)
        }
        Err(error) => {
            let value = serde_json::json!({
                "schema_version": 1,
                "ok": false,
                "code": "infrastructure_fault",
                "waited_ms": started.elapsed().as_millis() as u64,
                "error": format!("{error:#}"),
                "stage": zt::staging().map(|out| out.display().to_string()),
            });
            util::print_line(&util::compact(&value))?;
            Ok(4)
        }
    }
}

fn main() {
    let started = std::env::var("ZT_TELEMETRY")
        .is_ok_and(|value| value == "1")
        .then(std::time::Instant::now);
    let mut argv = std::env::args().skip(1);
    let tool = argv.next().unwrap_or_default();
    let rest: Vec<String> = argv.collect();
    let code = if tool.eq_ignore_ascii_case("batch") {
        match batch_runner::cli(&rest) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("zt-digest batch: {error:#}");
                1
            }
        }
    } else {
        // A run on a copy of the box names it in its staging folder (zt-box.txt, zt_check::mcp::boxpin):
        // bind tool positional parameters once before pin discovery so relative positional paths like
        // `model-explain plan K/1 relativeWork` discover the exact same pin as `-Work relativeWork` (H2).
        let pin_args = util::bind_tool_args(&tool, &rest);
        match zt_check::mcp::boxpin::apply(&pin_args) {
            Ok(_) => run_one(&tool, &rest),
            Err(error) => {
                eprintln!("zt-digest {tool}: {error:#}");
                1
            }
        }
    };
    if let Some(started) = started {
        use std::io::Write;
        let wall_ms = started.elapsed().as_millis();
        let cache_state = if tool.eq_ignore_ascii_case("batch") { "warm" } else { "cold" };
        let _ = writeln!(
            std::io::stderr().lock(),
            "{{\"telemetry\":\"zt-digest\",\"command\":{},\"wall_ms\":{wall_ms},\"exit_code\":{code},\"version\":\"{}\",\"cache_state\":\"{cache_state}\"}}",
            serde_json::Value::String(tool),
            env!("CARGO_PKG_VERSION"),
        );
    }
    std::process::exit(code);
}

pub(crate) const CAPABILITIES: &[&str] = &[
    "bridge-grouped-cli-v1",
    "term-cards-evidence-v2",
    "empirical-tables-index-v1",
    "formal-authored-base-v1",
    "cited-completeness-v1",
    "cited-absence-verification-v1",
    "bridge-v3-projection-v1",
];

pub(crate) fn run_one(tool: &str, rest: &[String]) -> i32 {
    // R269: a write-capable step gives its child `zt mcp` long edit patience; a read
    // or a precheck keeps the ordinary short bound.
    zt_check::mcp::child_edit_patience(if util::writes_cards(tool, rest) {
        util::WRITE_EDIT_PATIENCE_SECONDS
    } else {
        0
    });
    // R318: the invocation's staging folder ties its archive active-run marker to one run.
    zt::note_invocation(rest);
    // docs/literature-only-digest-design.md: a digest step writes only the book's Literature tree.
    // The Topic-tree, hub and register tools (idea-grow's) keep the open scope.
    zt_check::mcp::scope::set_literature_only(literature_scope(tool, rest));
    let dispatch = || match tool.to_ascii_lowercase().as_str() {
        "call" => calls::cli(&rest, false),
        "open-call" => calls::cli(&rest, true),
        "service-wait" => service_wait_cli(&rest),
        "audit" => audit::cli(&rest),
        "backup" => backup::cli(&rest),
        "card" => card::cli(&rest),
        "coverage" => coverage::cli(&rest),
        "model" => model::cli(&rest),
        "model-explain" => model_explain::cli(&rest),
        "model-map" => model_map::cli(&rest),
        "model-context" => model::context_cli(&rest),
        "list-models" => model::list_cli(&rest),
        "evidence-link" => model::evidence_link_cli(&rest),
        "hub" => hub::cli(&rest),
        "register" => register::cli(&rest),
        "bridge" => bridge::cli(&rest),
        "math" => math::cli(&rest),
        "math-settle" => ledger::math_settle_cli(&rest),
        "math-check-settle" => ledger::math_check_settle_cli(&rest),
        "event" => event::cli(&rest),
        "finding" => finding::cli(&rest),
        "terms" => terms::cli(&rest),
        "term-cards" => term_cards::cli(&rest),
        "cited" => cited::cli(&rest),
        "cited-cards" => cited_cards::cli(&rest),
        "term-pilot" => term_pilot::cli(&rest),
        "term-sync" => term_sync::cli(&rest),
        "term-link" => term_link::cli(&rest),
        "skeleton" => skeleton::cli(&rest),
        "organize-survey" => organize::survey_cli(&rest),
        "organize-apply" => organize::apply_cli(&rest),
        "figures" => figures::cli(&rest),
        "prepare" => prepare::cli(&rest),
        "source-faults" => faults::cli(&rest),
        "ledger" => ledger::cli(&rest),
        "finalize" => finalize::cli(&rest),
        "gate" => gate::cli(&rest),
        "concepts" => concepts::cli(&rest),
        "join" => topic_join::cli(&rest),
        "topic-home" => topic_home::cli(&rest),
        "grow" => grow::cli(&rest),
        "restate" => restate::cli(&rest),
        "pilot" => pilot::cli(&rest),
        "publish" => publish::cli(&rest),
        "resolve" => resolve::cli(&rest),
        "group-start" => ledger::group_start_cli(&rest),
        "group-finish" => ledger::group_finish_cli(&rest),
        "link-start" => ledger::link_start_cli(&rest),
        "link-finish" => ledger::link_finish_cli(&rest),
        "cards-finish" => ledger::cards_finish_cli(&rest),
        "book-cards-finish" => ledger::book_cards_finish_cli(&rest),
        "events-finish" => ledger::events_finish_cli(&rest),
        "findings-finish" => ledger::findings_finish_cli(&rest),
        "model-start" => ledger::model_start_cli(&rest),
        "model-finish" => ledger::model_finish_cli(&rest),
        "explain-finish" => ledger::explain_finish_cli(&rest),
        "cleanup-finish" => ledger::cleanup_finish_cli(&rest),
        "cleanup-run" => ledger::cleanup_run_cli(&rest),
        "model-deps" => ledger::model_deps_cli(&rest),
        "finish-batch" => ledger::finish_batch::cli(&rest),
        "prepare-link" => prepare::link_cli(&rest),
        "snapshot-topics" => snapshot::cli(&rest),
        "version" | "--version" | "-v" => {
            // `-Workflows`: the blueprint versions this binary embeds and stamps into a prepared run's
            // contract (live run 2026-10-26: a binary built before a blueprint bump stamped the old ones).
            if rest.iter().any(|a| a.eq_ignore_ascii_case("-Workflows")) {
                let version = |text: &str| -> String {
                    serde_json::from_str::<serde_json::Value>(text)
                        .ok()
                        .and_then(|v| v["version"].as_str().map(str::to_string))
                        .unwrap_or_default()
                };
                let json = serde_json::json!({
                    "zt_digest": env!("CARGO_PKG_VERSION"),
                    "base": version(include_str!("../../../scripts/book-digest/workflow/zt-digest-base.blueprint.json")),
                    "econ": version(include_str!("../../../scripts/book-digest/workflow/zt-econ-digest.blueprint.json")),
                    "math": version(include_str!("../../../scripts/book-digest/workflow/zt-math-digest.blueprint.json")),
                    "history": version(include_str!("../../../scripts/book-digest/workflow/zt-history-digest.blueprint.json")),
                    "zt_check": zt_check::contract::version_json(),
                    "capabilities": CAPABILITIES,
                });
                util::print_line(&util::compact(&json))?;
            } else {
                util::print_line(&format!("zt-digest {}", env!("CARGO_PKG_VERSION")))?;
            }
            Ok(0)
        }
        _ => {
            util::emit_err("usage: zt-digest <tool> [-Name value ...]\ntools: call, grow, service-wait, audit, backup, card, coverage, model, model-context, model-explain, model-map, list-models, hub, register, join, topic-home, bridge, math, math-settle, math-check-settle, event, finding, gate,\n       terms, term-cards, term-link, term-pilot, skeleton, organize-survey, organize-apply, figures, prepare, prepare-link, source-faults, snapshot-topics, ledger, finalize, concepts, pilot, publish, resolve, group-start, group-finish, link-finish, cards-finish, book-cards-finish, events-finish, findings-finish, model-finish, explain-finish, cleanup-finish, cleanup-run, model-deps, finish-batch, batch");
            Ok(2)
        }
    };
    // Share the retry waits between dispatch and its read helpers, including reads inside write steps.
    // Term-link owns a shorter retry around its archive reads, before publishing its plan or edits.
    let result = util::RetryBudget::with(&util::CHANGING_VIEW_WAITS, || {
        util::retry_changing_view(
            !tool.eq_ignore_ascii_case("term-link") && util::rereads_on_changing_view(tool, rest),
            &util::CHANGING_VIEW_WAITS,
            |seconds| std::thread::sleep(std::time::Duration::from_secs(seconds)),
            dispatch,
        )
    });
    match result {
        Ok(code) => code,
        Err(error) => {
            // R338: a step whose own write the archive refused with its typed Lock refusal answers
            // that refusal as its last stdout line and exits 2, so the Workflow stops the affected
            // write stage without reading the refusal as a provider fault or matching English text.
            if let Some(code) = crate::lockcheck::stopped_exit(tool, &error) {
                return code;
            }
            util::emit_err(&format!("zt-digest {tool}: {error:#}"));
            1
        }
    }
}

/// Returns true if `arg` enables `-Open` (`-Open`, `-Open:true`, `-Open:$true`, `-Open=true`).
pub(crate) fn is_open_flag(arg: &str) -> bool {
    if arg.eq_ignore_ascii_case("-Open") {
        return true;
    }
    if let Some((name, val)) = util::split_flag_arg(arg)
        && name.eq_ignore_ascii_case("-Open")
    {
        let v = val.trim().trim_start_matches('$');
        return v.eq_ignore_ascii_case("true") || v == "1";
    }
    false
}

/// Whether this invocation runs in the Literature scope: every digest step, the helper `call`, and
/// `organize-apply` unless given `-Open` (a Topic merge run by hand or by a later idea-grow round).
/// `open-call` is the helper in the open scope, a command of its own that no digest job's approval
/// allows (docs/agent-write-scope-proposal.md, D10).
const OPEN_TOOLS: &[&str] = &[
    "open-call", "backup", "grow", "hub", "register", "gate", "join", "topic-home", "publish", "resolve", "pilot",
    "restate", "snapshot-topics", "service-wait", "list-models", "version", "--version", "-v",
];

fn literature_scope(tool: &str, rest: &[String]) -> bool {
    let tool = tool.to_ascii_lowercase();
    if tool == "call" {
        return true;
    }
    if tool == "organize-apply" {
        return !rest.iter().any(|a| is_open_flag(a));
    }
    !OPEN_TOOLS.contains(&tool.as_str())
}

#[cfg(test)]
mod scope_tests {
    use super::literature_scope;

    #[test]
    fn digest_steps_run_in_the_literature_scope() {
        for tool in ["group-finish", "link-finish", "card", "event", "finding", "bridge", "skeleton", "finalize", "prepare", "model", "math", "organize-apply", "organize-survey", "Card"] {
            assert!(literature_scope(tool, &[]), "{tool}");
        }
        assert!(literature_scope("call", &["-".into(), "-Allow".into(), "x".into()]));
    }

    #[test]
    fn idea_grow_and_hub_tools_keep_the_open_scope() {
        for tool in ["grow", "hub", "register", "restate", "gate", "topic-home", "join", "publish"] {
            assert!(!literature_scope(tool, &[]), "{tool}");
        }
        assert!(literature_scope("call", &["-".into(), "-open".into()]));
        assert!(!literature_scope("open-call", &["-".into()]));
        assert!(literature_scope("organize-apply", &["-Work".into(), "w".into()]));
        assert!(!literature_scope("organize-apply", &["-Work".into(), "w".into(), "-Open".into()]));
        assert!(!literature_scope("organize-apply", &["-Work".into(), "w".into(), "-Open:true".into()]));
        assert!(!literature_scope("organize-apply", &["-Work".into(), "w".into(), "-Open:$true".into()]));
    }
}

#[cfg(test)]
mod version_tests {
    #[test]
    fn workflow_version_exposes_embedded_checker_and_digest_capabilities() {
        let capture = crate::util::begin_capture(4096);
        assert_eq!(super::run_one("version", &["-Workflows".into()]), 0);
        let version = capture.finish().last_json.unwrap();
        assert_eq!(version["zt_digest"], env!("CARGO_PKG_VERSION"));
        for workflow in ["base", "econ", "math", "history"] {
            assert!(version[workflow].as_str().is_some_and(|v| !v.is_empty()), "{version}");
        }
        assert_eq!(version["zt_check"], zt_check::contract::version_json());
        assert_eq!(version["zt_check"]["capabilities"]["term_links"], true);
        assert_eq!(version["zt_check"]["capabilities"]["term_cards"], true);
        let capabilities = version["capabilities"].as_array().unwrap();
        for required in [
            "bridge-grouped-cli-v1",
            "term-cards-evidence-v2",
            "empirical-tables-index-v1",
            "formal-authored-base-v1",
            "cited-completeness-v1",
            "cited-absence-verification-v1",
            "bridge-v3-projection-v1",
        ] {
            assert!(capabilities.iter().any(|capability| capability == required), "{required}: {version}");
        }
    }
}
