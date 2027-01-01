//! L2 write-gate verification for `link-finish -CheckOnly`:
//! Once `4c (link-check)` is removed, `link-finish` relies on the `zt` server's own
//! ratcheted `owned_paragraph` -> `gate::check_proposed` check during both preview
//! (`-CheckOnly`) and live apply.
//!
//! This test verifies against a live temporary archive with `gate.stage=enforce`:
//! 1. Introducing a new `R22` fault (`open_formula`, an unclosed `$`) inside an
//!    `owned_paragraph` link edit is refused by `link-finish -CheckOnly`, leaving the
//!    archive unchanged.
//! 2. Adding a clean `owned_paragraph` link edit to a Card that already carried a
//!    pre-existing `R22` fault is accepted (ratcheting preserves the pre-existing fault
//!    without blocking clean link work).

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};

#[path = "support/zt_program.rs"]
mod zt_program;
use zt_program::zt_program;

struct Zt {
    _dir: tempfile::TempDir,
    config: PathBuf,
    archive: PathBuf,
    program: PathBuf,
}

impl Zt {
    fn new(program: PathBuf) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let config = dir.path().join("config");
        let archive = dir.path().join("archive");
        let zt = Self {
            _dir: dir,
            config,
            archive,
            program,
        };
        let configured = zt.run(&[
            "config",
            "set",
            "archive_root",
            zt.archive.to_str().unwrap(),
        ]);
        assert!(
            configured.status.success(),
            "config: {}",
            String::from_utf8_lossy(&configured.stderr)
        );
        let up = zt.run(&["up"]);
        assert!(
            up.status.success(),
            "up: {} {}",
            String::from_utf8_lossy(&up.stdout),
            String::from_utf8_lossy(&up.stderr)
        );
        zt
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(&self.program)
            .args(args)
            .env("ZT_CONFIG_DIR", &self.config)
            .env("ZT_GUI_PORT", "0")
            .output()
            .expect("run zt")
    }

    fn mcp(&self) -> Mcp {
        let mut child = Command::new(&self.program)
            .arg("mcp")
            .env("ZT_CONFIG_DIR", &self.config)
            .env("ZT_GUI_PORT", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start zt mcp");
        let stdin = child.stdin.take().expect("mcp stdin");
        let stdout = BufReader::new(child.stdout.take().expect("mcp stdout"));
        let mut mcp = Mcp {
            child,
            stdin,
            stdout,
            next: 1,
        };
        mcp.request(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"zt-digest-tests","version":"1"}}),
        );
        mcp.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        mcp
    }

    fn digest(&self, args: &[&str]) -> Output {
        self.digest_with_env(args, &[])
    }

    fn digest_with_env(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let program = std::env::var("ZT_TEST_DIGEST")
            .unwrap_or_else(|_| env!("CARGO_BIN_EXE_zt-digest").to_string());
        Command::new(program)
            .args(args)
            .env("ZT_CONFIG_DIR", &self.config)
            .env("ZT_GUI_PORT", "0")
            .env("ZT_CHECK_ZT", &self.program)
            .envs(envs.iter().copied())
            .output()
            .expect("run zt-digest")
    }

    fn digest_json(&self, args: &[&str]) -> Value {
        let out = self.digest(args);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "zt-digest {:?} failed:\nstdout: {stdout}\nstderr: {stderr}",
            args
        );
        let line = stdout
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| panic!("empty stdout for zt-digest {:?}", args));
        serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("invalid JSON from zt-digest {:?}: {e}: {line}", args))
    }
}

impl Drop for Zt {
    fn drop(&mut self) {
        let _ = self.run(&["down"]);
    }
}

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
}

impl Mcp {
    fn send(&mut self, value: &Value) {
        writeln!(self.stdin, "{value}").expect("write mcp");
        self.stdin.flush().expect("flush mcp");
    }

    fn recv(&mut self) -> Value {
        loop {
            let mut line = String::new();
            let read = self.stdout.read_line(&mut line).expect("read mcp");
            assert!(read > 0, "zt mcp closed its stdout");
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                return value;
            }
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        loop {
            let value = self.recv();
            if value["id"] == json!(id) {
                if !value["error"].is_null() {
                    panic!("mcp {method} failed: {value}");
                }
                return value["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.request("tools/call", json!({"name":tool,"arguments":arguments}));
        if result["isError"] == json!(true) {
            panic!("{tool} was refused: {result}");
        }
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("{tool} returned no text: {result}"));
        serde_json::from_str(text).unwrap_or_else(|error| panic!("{tool}: {error}: {text}"))
    }

    fn revision(&mut self) -> u64 {
        self.call("get_cards", json!({"addresses":[],"view":"text"}))["archive_revision"]
            .as_u64()
            .expect("archive revision")
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn write_json(path: &Path, value: &Value) {
    std::fs::write(path, serde_json::to_string_pretty(value).unwrap()).unwrap();
}

#[cfg(windows)]
#[test]
fn scoped_card_cycle_and_link_preparation_skip_global_title_exports() {
    let zt = Zt::new(zt_program().expect("zt binary on PATH or ZT_TEST_ZT"));
    let mut mcp = zt.mcp();
    let root = zt._dir.path();
    for key in ["ScopedBook", "PeerBook", "UnrelatedBook"] {
        mcp.call("create_literature", json!({"bibtex":format!("@book{{{key},title={{{key}}}}}")}));
    }
    for tree in ["ScopedBook", "PeerBook"] {
        mcp.call("create_successor", json!({"at":tree,"kind":"direct","title":"金融约束"}));
    }
    mcp.call("create_successor", json!({"at":"ScopedBook/1","kind":"side","title":"融资约束限制设备投入",
        "body":"融资成本决定设备投入。贷款条件收紧时，企业减少设备购置。设备投资下降限制下一期产能。来源：[[ScopedBook/1]]"}));
    mcp.call("create_successor", json!({"at":"PeerBook/1","kind":"side","title":"信用市场限制企业投资",
        "body":"依据 [[ScopedBook/1|a]]：贷款收紧减少设备支出。企业因此缩小投资规模。"}));

    let seam = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/book-digest/tests/seam-zt-mcp.cmd")
        .canonicalize().unwrap();
    let path = std::env::join_paths(std::iter::once(zt.program.parent().unwrap().to_owned())
        .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap();
    let trace = root.join("scoped-tools.jsonl");
    let run = |args: &[&str]| {
        let output = zt.digest_with_env(args, &[
            ("PATH", path.to_str().unwrap()),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace.to_str().unwrap()),
            ("ZT_FAIL_EXPORT_TITLES", "1"),
        ]);
        assert!(output.status.success(), "{args:?}\n{}\n{}", String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr));
    };
    let read = |path: &Path| -> Value { serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap() };
    let work = root.join("cards");
    let work_arg = work.to_str().unwrap();
    run(&["card", "-Step", "plan", "-Work", work_arg, "-Book", "ScopedBook", "-NoOrphans"]);
    let before = read(&work.join("before/audit-cards.json"));
    let target = before.as_array().unwrap().iter().find(|card| card["address"] == "ScopedBook/1|a").unwrap();
    assert_eq!(target["category"], "idea");
    assert_eq!(target["inbound"], json!(["PeerBook/1|a"]));
    assert_eq!(target["inbound_kinded"], 1);
    let state = read(&work.join("state.json"));
    let catalogue = std::fs::read_to_string(state["known_addresses"]["path"].as_str().unwrap()).unwrap();
    assert!(catalogue.lines().any(|at| at == "UnrelatedBook"));
    assert!(!before.as_array().unwrap().iter().any(|card| card["tree"] == "UnrelatedBook"));

    mcp.call("edit_card", json!({"at":"ScopedBook/1|a","title":"贷款约束限制设备投入"}));
    run(&["card", "-Step", "check", "-Work", work_arg, "-NoOrphans"]);
    let after = read(&work.join("after/audit.json"));
    assert_eq!(after["orphan_check"]["changed_cards"], json!(["ScopedBook/1|a"]));
    assert_eq!(read(&work.join("state.json"))["known_addresses"], state["known_addresses"]);
    assert!(!work.join("after/audit-addresses.txt").exists());

    let stage = root.join("link-prepared");
    std::fs::create_dir(&stage).unwrap();
    write_json(&stage.join("manifest.json"), &json!({"citation_key":"ScopedBook","groups":[
        {"n":1,"id":"g01","anchor":"ScopedBook/1","headings":[],"sections":[]}
    ]}));
    std::fs::write(stage.join("owned-g01.txt"), "ScopedBook/1|a\n").unwrap();
    run(&["prepare-link", "-Staging", stage.to_str().unwrap(), "-Brief"]);
    assert!(stage.join("link-gap-g01.json").is_file());
    let tools: Vec<Value> = std::fs::read_to_string(trace).unwrap().lines()
        .map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(tools.iter().filter(|row| row["tool"] == "book_card_audit_inputs").count(), 2);
    assert_eq!(tools.iter().filter(|row| row["tool"] == "export_corpus").count(), 1);
    assert!(tools.iter().all(|row| row["tool"] != "export_titles"));
    assert!(tools.iter().filter(|row| row["tool"] == "get_cards")
        .all(|row| row["address_count"].as_u64().is_some_and(|count| count <= 2)));
}

#[test]
fn link_finish_check_only_refuses_new_r22_and_ratchets_preexisting_r22() {
    let zt = Zt::new(zt_program().expect("zt binary on PATH or ZT_TEST_ZT"));
    let root = zt._dir.path();
    let out = root.join("prepared");
    let source = root.join("book.md");
    let options = root.join("options.json");
    std::fs::write(
        &source,
        "# 第一章\n\n企业的融资约束影响生产选择与投资回报。\n\n# 第二章\n\n资本市场摩擦决定长期产出水平。\n\n# 参考\n未选择。\n",
    )
    .unwrap();
    write_json(&options, &json!({"terms": false}));

    // Prepare and complete group 1 while archive gate.stage is advisory so we can seed one
    // Card (`pre_faulty`) that already carries a pre-existing R22 fault.
    zt.digest_json(&[
        "prepare",
        "-Source",
        source.to_str().unwrap(),
        "-Out",
        out.to_str().unwrap(),
        "-CitationKey",
        "GateBook",
        "-BibTeX",
        "@book{GateBook,title={Gate book}}",
        "-StartHeading",
        "第一章",
        "-EndHeading",
        "参考",
        "-MinUnitChars",
        "1",
        "-NoFigures",
        "-Variant",
        "econ",
        "-RunOptions",
        options.to_str().unwrap(),
        "-Apply",
    ]);

    let claim = zt.digest_json(&[
        "ledger",
        "next",
        "-Out",
        out.to_str().unwrap(),
        "-Layer",
        "digest",
        "-Take",
        "1",
        "-Owner",
        "gate-test",
    ])["units"][0]
        .clone();
    let token = claim["token"].as_i64().unwrap().to_string();
    let started = zt.digest_json(&[
        "group-start",
        "-Out",
        out.to_str().unwrap(),
        "-Group",
        "1",
        "-Token",
        &token,
    ]);
    let job: Value = serde_json::from_str(
        &std::fs::read_to_string(started["job"].as_str().unwrap()).unwrap(),
    )
    .unwrap();

    let clean_body = "融资成本影响企业的生产选择。贷款收紧使企业减少设备投入。投入减少限制下一期的生产能力。来源：[[GateBook/1]]";
    // Pre-existing R22 (`bare_latex`, `\lambda` outside `$...$`) in the second Card, accepted
    // while archive is advisory. Unlike an unclosed `$` (which swallows appended paragraphs),
    // `bare_latex` carries a stable ratchet key so an unrelated clean link edit stays allowed.
    let preexisting_r22_body =
        "资本回报率受外生参数 \\lambda 约束。信贷摩擦放大利率波动。企业因此推迟资本更新。来源：[[GateBook/1]]";

    let group_draft = json!({
        "schema_version": 1,
        "unit": claim["id"],
        "token": claim["token"],
        "input_hash": started["input_hash"],
        "disposition": "cards",
        "calls": [
            {
                "tool": "edit_card",
                "arguments": {
                    "at": "GateBook/1",
                    "title": "融资约束影响企业投资",
                    "body": "融资约束改变企业的投资选择。企业减少设备投入，生产能力随之下降。",
                    "base_fingerprint": job["inputs"]["anchor"]["fingerprint"]
                }
            },
            {
                "tool": "create_successor",
                "arguments": {
                    "at": "GateBook/1",
                    "kind": "side",
                    "title": "贷款收紧限制企业投入",
                    "body": clean_body
                }
            },
            {
                "tool": "create_successor",
                "arguments": {
                    "at": "GateBook/1",
                    "kind": "side",
                    "title": "信贷摩擦放大利率波动",
                    "body": preexisting_r22_body
                }
            }
        ]
    });
    let draft_path = PathBuf::from(started["draft"].as_str().unwrap());
    write_json(&draft_path, &group_draft);
    let group = zt.digest_json(&[
        "group-finish",
        "-Out",
        out.to_str().unwrap(),
        "-Group",
        "1",
        "-Token",
        &token,
        "-Draft",
        draft_path.to_str().unwrap(),
    ]);

    // Verify group-finish wired link/g001@1 directly to organize/book@1 (no link-check).
    let link_emitted = group["emitted"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "link/g001@1")
        .expect("emitted link/g001@1");
    let link_deps = link_emitted["dependencies"].as_array().unwrap();
    assert!(
        link_deps
            .iter()
            .any(|d| d["unit"] == "organize/book@1" && d["needs"] == "link/g001@1" && d["condition"] == "settled"),
        "expected link/g001@1 settled dependency on organize/book@1, got: {link_deps:#?}"
    );
    assert!(
        !link_deps.iter().any(|d| d["unit"] == "link-check/book@1"),
        "link-check must not appear in emitted deps: {link_deps:#?}"
    );

    // Create a cross-group target Card inside the same book (`GateBook/2|a`), then promote archive to `enforce`.
    let mut mcp = zt.mcp();
    let target_card = mcp.call(
        "create_successor",
        json!({"at": "GateBook/2", "kind": "side", "title": "资本市场摩擦决定产出", "body": "资本市场摩擦决定企业的长期产出水平。来源：[[GateBook/2]]"}),
    )["address"]
        .as_str()
        .expect("target address")
        .to_string();

    let enforce = zt.run(&["config", "set", "gate.stage", "enforce"]);
    assert!(
        enforce.status.success(),
        "enforce failed: {} {}",
        String::from_utf8_lossy(&enforce.stdout),
        String::from_utf8_lossy(&enforce.stderr)
    );

    // Complete cards/g001@1 so link/g001@1 becomes ready.
    let cards_claim = zt.digest_json(&[
        "ledger",
        "next",
        "-Out",
        out.to_str().unwrap(),
        "-Layer",
        "cards",
        "-Take",
        "1",
        "-Owner",
        "gate-test",
    ])["units"][0]
        .clone();
    let cards_token = cards_claim["token"].as_i64().unwrap().to_string();
    zt.digest_json(&[
        "cards-finish",
        "-Out",
        out.to_str().unwrap(),
        "-Group",
        "1",
        "-Token",
        &cards_token,
    ]);

    let link_claim = zt.digest_json(&[
        "ledger",
        "next",
        "-Out",
        out.to_str().unwrap(),
        "-Layer",
        "link",
        "-Take",
        "1",
        "-Owner",
        "gate-test",
    ])["units"][0]
        .clone();
    let link_token = link_claim["token"].as_i64().unwrap().to_string();
    let clean_card = group["substantive"][0].as_str().unwrap();
    let faulty_card = group["substantive"][1].as_str().unwrap();
    let clean_receipt = group["receipt_keys"][1].as_str().unwrap();
    let faulty_receipt = group["receipt_keys"][2].as_str().unwrap();

    let link_draft_path = out.join("link-g001-draft.json");
    let rev_before = mcp.revision();

    // Case 1: Introducing a NEW R22 fault (unclosed `$`) in owned_paragraph MUST be refused
    // by the enforcing archive's write gate during `link-finish -CheckOnly`.
    let bad_draft = json!({
        "schema_version": 1,
        "unit": "link/g001@1",
        "token": link_claim["token"],
        "input_hash": link_claim["input_hash"],
        "calls": [
            {
                "tool": "edit_card",
                "arguments": {
                    "at": clean_card,
                    "base_receipt": clean_receipt,
                    "owned_paragraph": {"text": format!("依赖 [[{target_card}]]，后者给出 $x 融资约束。")}
                }
            },
            {
                "tool": "edit_card",
                "arguments": {
                    "at": faulty_card,
                    "base_receipt": faulty_receipt,
                    "owned_paragraph": {"text": format!("对应 [[{target_card}]]，后者说明融资约束机制。")}
                }
            }
        ],
        "dispositions": [
            {"at": "GateBook/1", "outcome": "no_link", "reason": "锚点只承接本组的写作分支。"}
        ]
    });
    write_json(&link_draft_path, &bad_draft);
    let refused = zt.digest(&[
        "link-finish",
        "-Out",
        out.to_str().unwrap(),
        "-Group",
        "1",
        "-Token",
        &link_token,
        "-Draft",
        link_draft_path.to_str().unwrap(),
        "-CheckOnly",
    ]);
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        !refused.status.success(),
        "expected R22 refusal, but succeeded: {combined}"
    );
    assert!(
        combined.contains("R22") && combined.contains("open_formula"),
        "expected R22 open_formula refusal detail, got: {combined}"
    );
    assert_eq!(mcp.revision(), rev_before, "refused check-only must not write");

    // Case 2: Clean owned_paragraph on BOTH the clean Card AND the Card that ALREADY had
    // a pre-existing R22 fault MUST pass `link-finish -CheckOnly` (ratchet allows pre-existing faults).
    let good_draft = json!({
        "schema_version": 1,
        "unit": "link/g001@1",
        "token": link_claim["token"],
        "input_hash": link_claim["input_hash"],
        "calls": [
            {
                "tool": "edit_card",
                "arguments": {
                    "at": clean_card,
                    "base_receipt": clean_receipt,
                    "owned_paragraph": {"text": format!("依赖 [[{target_card}]]，后者给出这家企业的融资约束。")}
                }
            },
            {
                "tool": "edit_card",
                "arguments": {
                    "at": faulty_card,
                    "base_receipt": faulty_receipt,
                    "owned_paragraph": {"text": format!("对应 [[{target_card}]]，后者说明融资约束机制。")}
                }
            }
        ],
        "dispositions": [
            {"at": "GateBook/1", "outcome": "no_link", "reason": "锚点只承接本组的写作分支。"}
        ]
    });
    write_json(&link_draft_path, &good_draft);
    let checked = zt.digest_json(&[
        "link-finish",
        "-Out",
        out.to_str().unwrap(),
        "-Group",
        "1",
        "-Token",
        &link_token,
        "-Draft",
        link_draft_path.to_str().unwrap(),
        "-CheckOnly",
    ]);
    assert_eq!(checked["check_only"], json!(true));
    assert_eq!(checked["applied"], json!(false));
    assert_eq!(checked["complete"], json!(true));
    assert_eq!(mcp.revision(), rev_before, "check-only leaves archive untouched");
}
