//! The Term-card writer's own SELF-CHECK (S27, #166): every writer job file names the exact
//! read-only command that checks the draft the deterministic step later checks, and that command
//! writes neither a Card nor a compiler artifact.
//!
//! The test needs a `zt` binary built from this repository (or on PATH): it starts its own service
//! on a temporary archive. `ZT_TEST_ZT` overrides the binary, `ZT_TEST_DIGEST` the `zt-digest` one.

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
        let configured = zt.run(&["config", "set", "archive_root", zt.archive.to_str().unwrap()]);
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
        let program = std::env::var("ZT_TEST_DIGEST")
            .unwrap_or_else(|_| env!("CARGO_BIN_EXE_zt-digest").to_string());
        Command::new(program)
            .args(args)
            .env("ZT_CONFIG_DIR", &self.config)
            .env("ZT_GUI_PORT", "0")
            .env("ZT_CHECK_ZT", &self.program)
            .output()
            .expect("run zt-digest")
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

const TABLE: &str = "本卡是《Test Book》的术语表。本书的卡片用左列的术语，不用右列的词。

术语表

| 术语 | 不用 | 意思 | 首次定义 |
| --- | --- | --- | --- |
| 均衡 | 平衡 | 双方都不改变选择的状态 | §1 |
| 剩余控制权 | 剩余索取权 | 合同没有写明的决定权 | §2 |

来源：[[testbook2026]]";

const SECTIONS: &str = "均衡定义为 $x^*=\\arg\\max_x u(x)$，它是没有人愿意偏离的策略。\n剩余控制权定义为合同没有写明的决定权。\n";

fn staging(parent: &Path, name: &str, key: &str) -> PathBuf {
    let dir = parent.join(name);
    std::fs::create_dir_all(dir.join("sections")).expect("make sections");
    std::fs::write(
        dir.join("manifest.json"),
        json!({
            "citation_key": key,
            "book_title": "Test Book",
            "staging": dir.to_string_lossy(),
            "source_sha256": "0".repeat(64),
        })
        .to_string(),
    )
    .expect("write manifest");
    std::fs::write(dir.join("sections").join("s01.md"), SECTIONS).expect("write section");
    dir
}

fn last_json(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_else(|| panic!("no output: {}", String::from_utf8_lossy(&output.stderr)));
    serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}"))
}

fn ok_json(output: &Output, step: &str) -> Value {
    assert!(
        output.status.success(),
        "{step}: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    last_json(output)
}

fn work(staged: &Path) -> PathBuf {
    staged.join("term-cards")
}

fn write_output(staged: &Path, job: &str, items: &[Value]) {
    std::fs::write(
        work(staged).join("out").join(format!("{job}.json")),
        json!({"terms": items}).to_string(),
    )
    .expect("write writer output");
}

fn math_draft() -> Value {
    json!({
        "term": "均衡",
        "original": "equilibrium",
        "category": "math",
        "first_defined": "§1",
        "explanation": [
            "均衡是双方都不改变选择的状态。",
            "本书用它说明市场的稳定点。",
            "均衡不等于最优。"
        ],
        "book_definition": { "text": ["§1 把均衡定义为一个不动点。"], "section": "§1", "quote": "" },
        "hypotheses": [ { "id": "H1", "text": "策略集是紧凸集。" } ],
        "definition": {
            "formula": "x^* \\in \\arg\\max_{x} u(x) \\tag{T1}",
            "reading": ["$x^*$ 是没有人愿意偏离的策略。"]
        },
        "symbols": [
            { "symbol": "$x^*$", "meaning": "均衡策略", "type": "紧凸集", "auxiliary": false }
        ],
        "equivalent_forms": [ { "formula": "u(x^*)\\ge u(x)", "reason": "由 (T1) 直接得到。" } ],
        "derivations": [ {
            "claim": "均衡是纳什均衡",
            "steps": [
                { "text": "起点是定义 (T1)。", "basis": "定义 (T1)", "formula": "x^*=x" },
                { "text": "两边比较收益。", "basis": "H1", "formula": "u(x^*)\\ge u(x)" }
            ],
            "result": "均衡是纳什均衡。"
        } ],
        "limits": [ { "case": "无", "text": "本定义没有需要说明的极限情形。", "formula": "" } ],
        "example": ["取 $u(x)=-x^2$。", "唯一均衡是 $x^*=0$。"],
        "intuition": ["没有人愿意单方面偏离。", "均衡是相互一致的选择。"],
        "distinctions": [ { "term": "剩余控制权", "text": "剩余控制权指合同没写明的决定权。" } ],
        "misreadings": ["均衡不是最优。"],
        "role_in_book": ["本书第一章用均衡定义市场结果。"]
    })
}

/// The human precheck lines, including the trailing `faults: N`.
fn fault_lines(output: &Output) -> Vec<String> {
    let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with("{\"review_bindings\":"))
        .map(str::to_string)
        .collect()
}

fn fault_count(lines: &[String]) -> i64 {
    let last = lines.last().unwrap_or_else(|| panic!("the precheck printed nothing"));
    last.strip_prefix("faults: ")
        .and_then(|n| n.parse::<i64>().ok())
        .unwrap_or_else(|| panic!("the precheck printed no `faults: N` line: {}", lines.join(" | ")))
}

fn zt_with_term_table() -> Zt {
    let zt = Zt::new(zt_program().expect("this seam needs a zt binary or ZT_TEST_ZT"));
    let mut mcp = zt.mcp();
    mcp.call(
        "create_literature",
        json!({"bibtex":"@book{testbook2026, title={Test Book}}","body":"一本测试书。"}),
    );
    mcp.call(
        "create_successor",
        json!({"at":"testbook2026","kind":"direct","title":"本书的结构","body":"锚点。"}),
    );
    mcp.call(
        "create_successor",
        json!({"at":"testbook2026/1","kind":"side","type":"term","title":"术语表：《Test Book》的 2 个术语","body":TABLE}),
    );
    zt
}

fn math_draft_with_unlisted_symbols() -> Value {
    let mut draft = math_draft();
    draft["definition"]["formula"] = json!(r"x^*=u(x)+\zeta+\alpha+\zeta \tag{T1}");
    draft["derivations"][0]["steps"][0]["formula"] = json!(r"x^*=x+\alpha");
    draft
}

#[test]
fn term_plan_distinguishes_currency_and_editorial_marks_from_defining_math() {
    let zt = zt_with_term_table();
    let holder = tempfile::tempdir().unwrap();
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    std::fs::write(staged.join("sections/s01.md"), concat!(
        r"均衡是指双方都不改变选择，收入可为 \$100,000 或 \$7,500–\$9,999/月。", "\n",
        r"均衡旁的脚注为 $^{20}$，外文为 $bakkā'ūn$。", "\n",
        r"剩余控制权定义为满足 $x + y = 1$ 的选择。", "\n",
        "剩余控制权也可以定义为下式：\n$$y = ax + b$$\n",
    )).unwrap();
    ok_json(&zt.digest(&["term-cards", "-Step", "plan", "-Staging", stage]), "plan");
    let plan: Value = serde_json::from_str(&std::fs::read_to_string(work(&staged).join("plan.json")).unwrap()).unwrap();
    let currency = &plan["rows"][0]["classification"];
    assert_eq!(currency["kind"], "concept", "{currency}");
    assert_eq!(currency["evidence"], json!([]));
    assert_eq!(currency["candidates"]["formula_occurrences"], 0);
    let math = &plan["rows"][1]["classification"];
    assert_eq!(math["kind"], "math", "{math}");
    let evidence: Vec<_> = math["evidence"].as_array().unwrap().iter()
        .filter_map(|item| item["formula"].as_str()).collect();
    assert_eq!(evidence, ["$x + y = 1$", "$$y = ax + b$$"]);
}

#[test]
fn grouped_precheck_bindings_keep_a_sibling_edit_and_refuse_a_stale_promoted_verdict() {
    let zt = zt_with_term_table();
    let holder = tempfile::tempdir().unwrap();
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    std::fs::write(staged.join("sections/s01.md"), "均衡是指双方都不改变选择的状态。\n").unwrap();
    ok_json(&zt.digest(&[
        "term-cards", "-Step", "plan", "-Staging", stage, "-PerJob", "2",
    ]), "plan");
    let term_work = work(&staged);
    let precheck = || {
        let output = zt.digest(&["term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001"]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut lines = stdout.lines().rev();
        assert_eq!(lines.next(), Some("faults: 0"), "{stdout}");
        let summary: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
        let bindings = summary["review_bindings"].as_array().unwrap();
        assert_eq!(bindings.len(), 1, "{summary}");
        bindings[0].clone()
    };
    let check = || {
        ok_json(&zt.digest(&["term-cards", "-Step", "check", "-Staging", stage, "-Jobs", "t001"]), "check");
        serde_json::from_str::<Value>(&std::fs::read_to_string(term_work.join("check/readiness.json")).unwrap()).unwrap()
    };
    let answer = |binding: &Value| term_work.join("review/answers")
        .join(format!("{}.json", binding["answer_stem"].as_str().unwrap()));

    let mut math = math_draft();
    let mut sibling = json!({
        "term": "剩余控制权",
        "category": "concept",
        "first_defined": "§2",
        "explanation": ["它是对资产用途的决定权。", "它适用于合同没有写明的用途。", "它与经营权不同。"],
        "book_definition": {"text": ["§2 把这个词定义为合同没有写明的决定权。"], "section": "§2", "quote": ""},
        "distinctions": [{"term": "均衡", "text": "均衡指双方都不改变选择。"}],
        "misreadings": ["§2 区分剩余控制权和收益。"],
        "role_in_book": ["§2 用它解释企业边界。"]
    });
    write_output(&staged, "t001", &[math.clone(), sibling.clone()]);
    let original = precheck();
    assert_eq!(original["job"], "t001");
    assert_eq!(original["row"], 1);
    assert_eq!(original["term"], "均衡");
    assert_eq!(original["promoted"], true);
    let readiness = check();
    let row = &readiness["terms"][0];
    assert_eq!(row["review"]["binding"], original["binding"]);
    assert_eq!(row["draft_sha256"], original["draft_sha256"]);
    assert_eq!(row["render_sha256"], original["render_sha256"]);
    let verdict = json!({"ok": true, "binding": original["binding"]});
    std::fs::write(answer(&original), verdict.to_string()).unwrap();

    sibling["explanation"][0] = json!("这项权利决定资产如何使用。");
    write_output(&staged, "t001", &[math.clone(), sibling.clone()]);
    assert_eq!(precheck(), original);
    assert_eq!(check()["terms"][0]["review"]["status"], "approved");

    math["explanation"][2] = json!("均衡不等于社会最优。");
    write_output(&staged, "t001", &[math, sibling]);
    let changed = precheck();
    assert_ne!(original["binding"], changed["binding"]);
    assert_ne!(original["answer_stem"], changed["answer_stem"]);
    assert_eq!(check()["terms"][0]["review"]["status"], "stale");
    std::fs::write(answer(&changed), verdict.to_string()).unwrap();
    let readiness = check();
    assert_eq!(readiness["terms"][0]["status"], "needs_review");
    assert_eq!(readiness["terms"][0]["review"]["status"], "invalid");
    assert_eq!(readiness["terms"][0]["review"]["reason"], "review binding does not match current draft/render");
}

#[test]
fn grouped_precheck_collapses_only_file_parse_errors() {
    let zt = zt_with_term_table();
    let mut mcp = zt.mcp();
    let table = TABLE.replace(
        "\n\n来源：",
        "\n| 约束 | — | 选择的条件 | §3 |\n| 反应 | — | 条件变化后的选择 | §4 |\n| 权利 | — | 行动的许可 | §5 |\n\n来源：",
    );
    mcp.call("edit_card", json!({"at": "testbook2026/1|a", "body": table}));
    let holder = tempfile::tempdir().unwrap();
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    ok_json(&zt.digest(&[
        "term-cards", "-Step", "plan", "-Staging", stage, "-PerJob", "2",
    ]), "plan");
    // The first job is the math row. The remaining four concept rows form two jobs.
    std::fs::write(work(&staged).join("out/t002.json"), "\u{feff}{bad").unwrap();
    std::fs::write(work(&staged).join("out/t004.json"), "{\"terms\":[").unwrap();
    let mut math = math_draft();
    math["explanation"] = json!([
        "状态已经确定；参与者继续行动。",
        "参与者被要求改变选择。",
        "每个人都权衡收益。"
    ]);
    write_output(&staged, "t001", &[math]);
    let precheck = zt.digest(&[
        "term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001,t002,t004",
    ]);
    let lines = fault_lines(&precheck);
    assert_eq!(precheck.status.code(), Some(0));
    assert_eq!(fault_count(&lines), 4, "{lines:#?}");
    assert!(lines.iter().any(|line| line.starts_with("t002 json_parse rows r002-r003: ")), "{lines:#?}");
    assert!(lines.iter().any(|line| line.starts_with("t004 json_parse rows r004-r005: ")), "{lines:#?}");
    assert!(!lines.iter().any(|line| line.contains(" missing ")), "{lines:#?}");
    for rule in ["R3", "R4"] {
        assert!(lines.iter().any(|line| line.starts_with(&format!("t001/r001 {rule} "))), "{lines:#?}");
    }

    let checked = ok_json(&zt.digest(&[
        "term-cards", "-Step", "check", "-Staging", stage, "-Jobs", "t002,t004",
    ]), "check");
    for job in checked["jobs"].as_array().unwrap() {
        let artifact: Value = serde_json::from_str(
            &std::fs::read_to_string(job["check"].as_str().unwrap()).unwrap(),
        ).unwrap();
        assert_eq!(artifact["ok"], false);
        assert_eq!(artifact["missing"].as_array().unwrap().len(), 2);
        for row in artifact["terms"].as_array().unwrap() {
            assert_eq!(row["status"], "missing");
            assert!(row["draft_sha256"].is_null() && row["render_sha256"].is_null());
        }
    }

    std::fs::write(work(&staged).join("out/t002.json"), "\u{feff} \n").unwrap();
    let empty = zt.digest(&[
        "term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t002",
    ]);
    let lines = fault_lines(&empty);
    assert_eq!(empty.status.code(), Some(0));
    assert_eq!(fault_count(&lines), 2, "{lines:#?}");
    assert!(lines.iter().all(|line| !line.contains(" json_parse ")), "{lines:#?}");
}

#[test]
fn precheck_uses_staged_quote_bytes_instead_of_writer_provenance() {
    let zt = zt_with_term_table();
    let holder = tempfile::tempdir().unwrap();
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    let quote = format!("{}被作者列为必要条件。", "甲".repeat(41));
    std::fs::write(staged.join("sections/s02.md"), format!("\u{feff}{quote}\n")).unwrap();
    ok_json(&zt.digest(&["term-cards", "-Step", "plan", "-Staging", stage]), "plan");
    let mut math = math_draft();
    math["book_definition"]["quote"] = json!(quote);
    let precheck = |draft| {
        write_output(&staged, "t001", &[draft]);
        let output = zt.digest(&[
            "term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001",
        ]);
        assert_eq!(output.status.code(), Some(0));
        fault_lines(&output)
    };
    let lines = precheck(math.clone());
    assert_eq!(fault_count(&lines), 0, "{lines:#?}");
    let altered = quote.replace("必要", "充分");
    math["book_definition"]["quote"] = json!(altered);
    let lines = precheck(math.clone());
    assert_eq!(fault_count(&lines), 1, "{lines:#?}");
    assert!(lines.iter().any(|line| line.starts_with("t001/r001 schema book_definition.quote: ")), "{lines:#?}");
    math["verified_quotes"] = json!([{
        "quote": altered, "section": "s02.md", "source_sha256": "a".repeat(64)
    }]);
    let lines = precheck(math);
    assert!(lines.iter().any(|line| line.starts_with("t001/r001 schema ") && line.contains("verified_quotes")), "{lines:#?}");
}

#[test]
fn short_fabricated_and_altered_quotes_block_precheck_readiness_and_audit() {
    let zt = zt_with_term_table();
    let holder = tempfile::tempdir().unwrap();
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    let genuine = "企业将收益存入统一账户。";
    std::fs::write(staged.join("sections/s02.md"), format!("\u{feff}{genuine}\n")).unwrap();
    ok_json(&zt.digest(&["term-cards", "-Step", "plan", "-Staging", stage]), "plan");

    let mut mcp = zt.mcp();
    let address = mcp.call("create_successor", json!({
        "at": "testbook2026/1|a", "kind": "side", "type": "term", "term": "均衡",
        "title": "均衡", "body": format!("## 书中的说法\n\n「{genuine}」"),
    }));
    let address = address["address"].as_str().unwrap();
    let audit = || {
        ok_json(&zt.digest(&[
            "audit", "-Out", stage, "-CitationKey", "testbook2026", "-SkipModels",
        ]), "audit");
        std::fs::read_to_string(staged.join("audit-faults.txt")).unwrap()
    };
    assert!(!audit().contains(&format!("{address} book_quote ")));

    for quote in ["企业每月重新计算成本。", "企业将收益存入同一账户。"] {
        let mut draft = math_draft();
        draft["book_definition"]["quote"] = json!(quote);
        write_output(&staged, "t001", &[draft]);
        let precheck = zt.digest(&[
            "term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001",
        ]);
        let lines = fault_lines(&precheck);
        assert_eq!(precheck.status.code(), Some(0));
        assert_eq!(fault_count(&lines), 1, "{quote}: {lines:#?}");
        assert!(lines[0].starts_with("t001/r001 schema book_definition.quote: "), "{lines:#?}");

        let checked = ok_json(&zt.digest(&[
            "term-cards", "-Step", "check", "-Staging", stage, "-Jobs", "t001",
        ]), "check");
        assert_eq!(checked["jobs"][0]["faults"], 1, "{checked}");
        assert_eq!(checked["terms"][0]["status"], "needs_fix", "{checked}");
        let artifact: Value = serde_json::from_str(
            &std::fs::read_to_string(checked["jobs"][0]["check"].as_str().unwrap()).unwrap(),
        ).unwrap();
        assert_eq!(artifact["ok"], false);
        assert_eq!(artifact["terms"][0]["blocking"], 1);
        assert_eq!(artifact["terms"][0]["schema_faults"][0]["path"], "book_definition.quote");
        let readiness: Value = serde_json::from_str(
            &std::fs::read_to_string(work(&staged).join("check/readiness.json")).unwrap(),
        ).unwrap();
        assert_eq!(readiness["terms"][0]["status"], "needs_fix", "{readiness}");

        mcp.call("edit_card", json!({
            "at": address, "body": format!("## 书中的说法\n\n「{quote}」"),
        }));
        let faults = audit();
        assert!(faults.lines().any(|line| line.starts_with(&format!("{address} book_quote "))), "{faults}");
        for rule in ["R2", "R3", "R4", "R5", "R7"] {
            assert!(!faults.lines().any(|line| line.starts_with(&format!("{address} {rule} "))), "{faults}");
        }
        let report: Value = serde_json::from_str(
            &std::fs::read_to_string(staged.join("audit.json")).unwrap(),
        ).unwrap();
        assert_eq!(report["books"][0]["style"]["by_rule"]["book_quote"], 1, "{report}");
    }
}

#[test]
fn precheck_summarizes_advisory_t4_keys_while_check_keeps_each_diagnostic() {
    let zt = zt_with_term_table();
    let holder = tempfile::tempdir().expect("work");
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    ok_json(&zt.digest(&["term-cards", "-Step", "plan", "-Staging", stage]), "plan");

    write_output(&staged, "t001", &[math_draft_with_unlisted_symbols()]);
    let precheck = zt.digest(&["term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001"]);
    assert!(precheck.status.success(), "{}", String::from_utf8_lossy(&precheck.stderr));
    let lines = fault_lines(&precheck);
    assert_eq!(fault_count(&lines), 0, "{lines:#?}");

    let checked = ok_json(
        &zt.digest(&["term-cards", "-Step", "check", "-Staging", stage, "-Jobs", "t001"]),
        "check",
    );
    let artifact = checked["jobs"][0]["check"].as_str().expect("check artifact path");
    let check: Value = serde_json::from_str(&std::fs::read_to_string(artifact).unwrap()).unwrap();
    let expected_keys = ["u", r"\zeta", r"\alpha"];
    let diagnostics: Vec<_> = check["terms"][0]["diagnostics"]
        .as_array()
        .expect("structured diagnostics")
        .iter()
        .filter(|diagnostic| diagnostic["rule"] == "T4")
        .collect();
    assert_eq!(diagnostics.len(), expected_keys.len(), "{check:#}");
    for (diagnostic, key) in diagnostics.iter().zip(expected_keys) {
        assert_eq!(**diagnostic, json!({
            "address": "t001/r001",
            "rule": "T4",
            "fault": "symbol_uncovered",
            "key": key,
            "message": format!("the formula symbol `{key}` is not in the symbol table; a LaTeX scan is approximate"),
            "severity": "advise",
            "legacy": false,
            "scope": "local",
        }));
    }

    let t4_lines: Vec<_> = lines.iter().filter(|line| line.contains(" T4 ")).collect();
    assert_eq!(t4_lines.len(), 1, "{lines:#?}");
    let summary = t4_lines[0]
        .strip_prefix("t001/r001 T4 (advisory) 3 possible unlisted symbols: ")
        .expect("one advisory line names the term and distinct symbol count");
    let symbols: Vec<_> = summary
        .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '，' | '、' | '`'))
        .filter(|key| !key.is_empty())
        .collect();
    assert_eq!(symbols, expected_keys);
}

#[test]
fn precheck_prints_and_counts_each_configured_blocking_t4() {
    let zt = zt_with_term_table();
    let configured = zt.run(&["config", "set", "gate.agent.T4", "block"]);
    assert!(configured.status.success(), "{}", String::from_utf8_lossy(&configured.stderr));

    let holder = tempfile::tempdir().expect("work");
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    ok_json(&zt.digest(&["term-cards", "-Step", "plan", "-Staging", stage]), "plan");
    write_output(&staged, "t001", &[math_draft_with_unlisted_symbols()]);

    let precheck = zt.digest(&["term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001"]);
    assert!(precheck.status.success(), "{}", String::from_utf8_lossy(&precheck.stderr));
    let lines = fault_lines(&precheck);
    assert_eq!(fault_count(&lines), 3, "{lines:#?}");
    let t4_lines: Vec<_> = lines.iter().filter(|line| line.contains(" T4 ")).collect();
    assert_eq!(t4_lines.len(), 3, "{lines:#?}");
    for key in ["u", r"\zeta", r"\alpha"] {
        let prefix = format!("t001/r001 T4 the formula symbol `{key}` ");
        assert!(t4_lines.iter().any(|line| line.starts_with(&prefix)), "{lines:#?}");
    }
}

#[test]
fn the_term_card_writer_self_check_checks_the_exact_draft_and_writes_nothing() {
    let program = zt_program().expect(
        "this seam needs a zt binary: build the repository (cargo build) or set ZT_TEST_ZT",
    );
    let zt = Zt::new(program);
    let mut mcp = zt.mcp();
    mcp.call(
        "create_literature",
        json!({"bibtex":"@book{testbook2026, title={Test Book}}","body":"一本测试书。"}),
    );
    mcp.call(
        "create_successor",
        json!({"at":"testbook2026","kind":"direct","title":"本书的结构","body":"锚点。"}),
    );
    mcp.call(
        "create_successor",
        json!({"at":"testbook2026/1","kind":"side","type":"term","title":"术语表：《Test Book》的 2 个术语","body":TABLE}),
    );
    let revision = mcp.revision();

    let holder = tempfile::tempdir().expect("work");
    let staged = staging(holder.path(), "book", "testbook2026");
    let stage = staged.to_str().unwrap();
    ok_json(&zt.digest(&["term-cards", "-Step", "plan", "-Staging", stage]), "plan");

    // The job file names the exact read-only self-check of that job, and the writer is told that a
    // run without a `faults:` line did not check.
    let said = ok_json(&zt.digest(&["term-cards", "-Step", "jobs", "-Staging", stage]), "jobs");
    let job_file = PathBuf::from(said["jobs"][0]["files"][1].as_str().expect("job file"));
    let job_text = std::fs::read_to_string(&job_file).expect("read job file");
    let self_check = format!(
        "SELF-CHECK: zt-digest term-cards -Step precheck -Staging \"{stage}\" -Jobs t001"
    );
    assert!(job_text.contains(&self_check), "{job_text}");
    assert!(job_text.contains("faults: 0"), "the writer must be told the goal: {job_text}");
    assert!(
        job_text.contains("没有打印 `faults:` 行"),
        "the writer must be told that a run without a `faults:` line is no check: {job_text}"
    );

    // Before the writer writes anything the self-check reports the missing output, and it has
    // written neither a compiler artifact nor a Card.
    let state_before = std::fs::read(work(&staged).join("state.json")).ok();
    let precheck = zt.digest(&["term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001"]);
    let lines = fault_lines(&precheck);
    assert_eq!(precheck.status.code(), Some(0), "{}", String::from_utf8_lossy(&precheck.stderr));
    assert_eq!(fault_count(&lines), 1, "{}", lines.join(" | "));
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("t001/r001 missing the writer wrote no output file")),
        "{}",
        lines.join(" | ")
    );
    assert!(!work(&staged).join("check").join("t001.json").exists(), "the precheck wrote a check artifact");
    assert!(!work(&staged).join("check").join("readiness.json").exists(), "the precheck wrote readiness");
    assert_eq!(
        std::fs::read(work(&staged).join("state.json")).ok(),
        state_before,
        "the precheck wrote the compiler state"
    );

    // A draft the deterministic check would refuse fails here too, with the same rule and the same
    // provisional address, and still nothing is written.
    let mut faulty = math_draft();
    faulty["derivations"][0]["steps"][0]["text"] = json!("显然成立。");
    write_output(&staged, "t001", &[faulty]);
    let precheck = zt
        .digest(&["term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001"])
        ;
    let lines = fault_lines(&precheck);
    assert_eq!(precheck.status.code(), Some(0), "{}", String::from_utf8_lossy(&precheck.stderr));
    assert_eq!(fault_count(&lines), 1, "{}", lines.join(" | "));
    assert!(
        lines.iter().any(|line| line.starts_with("t001/r001 T6 ")),
        "{}",
        lines.join(" | ")
    );
    assert!(!work(&staged).join("check").join("t001.json").exists(), "the precheck wrote a check artifact");
    assert_eq!(mcp.revision(), revision, "the precheck wrote to the archive");

    // The deterministic step reads the same draft the same way: its diagnostics are the precheck's.
    let checked = ok_json(
        &zt.digest(&["term-cards", "-Step", "check", "-Staging", stage, "-Jobs", "t001"]),
        "check",
    );
    assert_eq!(checked["jobs"][0]["ok"], false, "{checked}");
    let check = serde_json::from_str::<Value>(
        &std::fs::read_to_string(work(&staged).join("check").join("t001.json")).expect("check artifact"),
    )
    .expect("check JSON");
    let mut rules: Vec<String> = check["terms"][0]["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["rule"].as_str().unwrap_or_default().to_string())
        .collect();
    rules.sort();
    assert_eq!(rules, vec!["T4".to_string(), "T6".to_string()], "{check}");

    // The corrected draft passes the self-check: no blocking line, and the one advisory line keeps
    // the checker's own `(advisory)` tag and is not counted.
    write_output(&staged, "t001", &[math_draft()]);
    let precheck = zt
        .digest(&["term-cards", "-Step", "precheck", "-Staging", stage, "-Jobs", "t001"])
        ;
    let lines = fault_lines(&precheck);
    assert_eq!(fault_count(&lines), 0, "{}", lines.join(" | "));
    assert!(
        lines[..lines.len() - 1].iter().all(|line| line.contains(" (advisory) ")),
        "an uncounted line must carry the checker's advisory tag: {}",
        lines.join(" | ")
    );
    assert_eq!(mcp.revision(), revision, "the precheck wrote to the archive");
}
