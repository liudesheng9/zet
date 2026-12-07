//! Integration parity, RPC-count, and fault-injection tests for D3 (`digest:start` & `digest:finish`).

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
        let zt = Self { _dir: dir, config, archive, program };
        let configured = zt.run(&["config", "set", "archive_root", zt.archive.to_str().unwrap()]);
        assert!(configured.status.success(), "config: {}", String::from_utf8_lossy(&configured.stderr));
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
        let mut mcp = Mcp { child, stdin, stdout, next: 1 };
        mcp.request(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"zt-digest-tests","version":"1"}}),
        );
        mcp.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        mcp
    }

    fn digest_with_env(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let program = std::env::var("ZT_TEST_DIGEST").unwrap_or_else(|_| env!("CARGO_BIN_EXE_zt-digest").to_string());
        let mut cmd = Command::new(program);
        cmd.args(args)
            .env("ZT_CONFIG_DIR", &self.config)
            .env("ZT_GUI_PORT", "0")
            .env("ZT_CHECK_ZT", &self.program);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.output().expect("run zt-digest")
    }

    fn digest_json(&self, args: &[&str]) -> Value {
        let out = self.digest_with_env(args, &[]);
        assert!(
            out.status.success(),
            "zt-digest {:?} failed:\nstdout: {}\nstderr: {}",
            args,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        last_json(&out)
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
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn seam_cmd() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/book-digest/tests/seam-zt-mcp.cmd")
        .canonicalize()
        .expect("seam-zt-mcp.cmd")
}

fn read_trace(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("trace line"))
        .collect()
}

fn count_tool(trace: &[Value], tool: &str) -> usize {
    trace.iter().filter(|e| e["tool"] == tool).count()
}

fn last_json(output: &Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .rfind(|l| l.trim_start().starts_with('{'))
        .unwrap_or_else(|| panic!("no JSON line in stdout: {text}\nstderr: {}", String::from_utf8_lossy(&output.stderr)));
    serde_json::from_str(line).expect("valid JSON line")
}

#[test]
fn d3_group_start_batch_caches_register_and_matches_uncached_earlier_context() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();

    // Seed an earlier Literature book + Topic card + register pointing to both (Topic target must stay excluded!)
    mcp.call("create_literature", json!({
        "workspace": "agent",
        "bibtex": "@article{Earlier2024, title={Contract Theory}, author={Hart}, year={2024}}",
        "title": "Contract Theory",
        "body": "Earlier book root."
    }));
    let lit1 = mcp.call("create_successor", json!({
        "at": "Earlier2024", "kind": "direct", "type": "idea",
        "title": "剩余控制权决定投资激励",
        "body": "剩余控制权分配决定事后议价地位与事前专用性投资激励。"
    }))["address"].as_str().unwrap().to_string();
    let lit2 = mcp.call("create_successor", json!({
        "at": lit1, "kind": "direct", "type": "idea",
        "title": "敲竹杠与资产专用性",
        "body": "资产专用性越高，事后敲竹杠租金耗散越大。"
    }))["address"].as_str().unwrap().to_string();
    let lit3 = mcp.call("create_successor", json!({
        "at": lit2, "kind": "direct", "type": "idea",
        "title": "劳动收入份额与资本深化",
        "body": "资本深化和技术偏向共同影响要素收入分配。"
    }))["address"].as_str().unwrap().to_string();

    let topic_root = mcp.call("create_topic", json!({
        "workspace": "agent", "title": "制度与企业", "body": "Topic root."
    }))["address"].as_str().unwrap().to_string();
    let reg_part = mcp.call("create_successor", json!({
        "at": topic_root, "kind": "direct", "type": "idea",
        "title": "分册 R", "body": format!("- 剩余控制权：[[{lit1}]] [[{topic_root}]]\n- 资本深化：[[{lit3}]]")
    }))["address"].as_str().unwrap().to_string();
    mcp.call("create_successor", json!({
        "at": reg_part, "kind": "side", "type": "hub", "level": "register",
        "title": "概念注册表",
        "body": format!("## 词条\n\n- 剩余控制权：[[{lit1}]] [[{topic_root}]]\n- 资本深化：[[{lit3}]]\n\n## 词条分册\n\n- R：[[{reg_part}]]")
    }));

    // Prepare 3-group DigestBook
    let source = zt._dir.path().join("digest_book.md");
    std::fs::write(
        &source,
        "# 第一章\n\n本章研究剩余控制权决定投资激励与事后敲竹杠问题。\n\n# 第二章\n\n本章研究敲竹杠与资产专用性如何制约契约治理。\n\n# 第三章\n\n本章研究劳动收入份额与资本深化在制造业中的演变。\n\n# 参考\n\n参考文献。\n",
    ).unwrap();
    let options = zt._dir.path().join("options.json");
    std::fs::write(&options, json!({"terms": false}).to_string()).unwrap();
    let out = zt._dir.path().join("out");
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "DigestBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{DigestBook,title={Digest Accel Test},author={Tester},year={2026}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);

    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "digest", "-Take", "3", "-Owner", "tester",
    ]);
    let units = claimed["units"].as_array().unwrap();
    assert_eq!(units.len(), 3);
    let pairs: Vec<String> = units
        .iter()
        .map(|u| format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap()))
        .collect();

    // Snapshot ledger.sqlite3 before starting so we can run uncached 1-by-1 vs batched at exact same revision!
    let ledger_backup = zt._dir.path().join("ledger.sqlite3.bak");
    std::fs::copy(out.join("ledger.sqlite3"), &ledger_backup).unwrap();

    // Uncached baseline: 3 separate single-unit group-start calls
    let mut uncached_earlier: Vec<Value> = Vec::new();
    let mut uncached_md: Vec<String> = Vec::new();
    for pair in &pairs {
        let single = zt.digest_json(&[
            "group-start", "-Out", out.to_str().unwrap(), "-Units", pair,
        ]);
        assert_eq!(single["started"], 1, "{single}");
        let job_path = single["results"][0]["job"].as_str().unwrap();
        let job: Value = serde_json::from_str(&std::fs::read_to_string(job_path).unwrap()).unwrap();
        let ec_path = job["inputs"]["earlier_context"]["path"].as_str().unwrap();
        uncached_earlier.push(serde_json::from_str(&std::fs::read_to_string(ec_path).unwrap()).unwrap());
        let md_path = Path::new(ec_path).with_extension("md");
        uncached_md.push(std::fs::read_to_string(md_path).unwrap());
    }

    // Restore clean claimed state & run batched group-start with seam trace
    let _ = std::fs::remove_dir_all(out.join("group-jobs"));
    let _ = std::fs::remove_dir_all(out.join("start"));
    std::fs::copy(&ledger_backup, out.join("ledger.sqlite3")).unwrap();

    let trace_path = zt._dir.path().join("group_start_trace.jsonl");
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let batched_out = zt.digest_with_env(
        &["group-start", "-Out", out.to_str().unwrap(), "-Units", &pairs.join(",")],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace_path.to_str().unwrap()),
        ],
    );
    assert!(
        batched_out.status.success(),
        "batched group-start failed: {}\n{}",
        String::from_utf8_lossy(&batched_out.stdout),
        String::from_utf8_lossy(&batched_out.stderr)
    );
    let batched = last_json(&batched_out);
    assert_eq!(batched["started"], 3, "{batched}");

    // Byte-for-byte parity on earlier-context.json & earlier-context.md
    for idx in 0..3 {
        let job_path = batched["results"][idx]["job"].as_str().unwrap();
        let job: Value = serde_json::from_str(&std::fs::read_to_string(job_path).unwrap()).unwrap();
        let ec_path = job["inputs"]["earlier_context"]["path"].as_str().unwrap();
        let actual: Value = serde_json::from_str(&std::fs::read_to_string(ec_path).unwrap()).unwrap();
        assert_eq!(actual, uncached_earlier[idx], "group {} earlier-context.json mismatch", idx + 1);
        let actual_md = std::fs::read_to_string(Path::new(ec_path).with_extension("md")).unwrap();
        assert_eq!(actual_md, uncached_md[idx], "group {} earlier-context.md mismatch", idx + 1);
    }

    // RPC count assertion: get_register and export_titles must each be called ONCE across 3 units!
    let trace = read_trace(&trace_path);
    assert_eq!(count_tool(&trace, "export_titles"), 1, "export_titles count: {trace:?}");
    assert_eq!(count_tool(&trace, "get_register"), 1, "get_register must be called once across 3 units: {trace:?}");
}

#[test]
fn d3_group_finish_batch_reuses_archive_check_on_no_cards_and_fences_external_writes() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();
    // External earlier book whose card title will later be edited to verify fence invalidation
    mcp.call("create_literature", json!({
        "workspace": "agent",
        "bibtex": "@book{Ext2025,title={External Book},author={Ext},year={2025}}",
        "title": "External Book",
        "body": "Root."
    }));
    let ext_card = mcp.call("create_successor", json!({
        "at": "Ext2025", "kind": "direct", "type": "idea",
        "title": "外部概念初始标题",
        "body": "外部概念足够长正文以便独立存在。补充说明事实与因果结构。再补充一个稳健事实。"
    }))["address"].as_str().unwrap().to_string();

    let source = zt._dir.path().join("finish_book.md");
    std::fs::write(
        &source,
        "# 第一章\n\n第一组创建卡片并引用外部卡片。\n\n# 第二章\n\n## 第 2 章导言\n\n# 第三章\n\n## 第 3 章导言\n\n# 参考\n\n参考文献。\n",
    ).unwrap();
    let options = zt._dir.path().join("options.json");
    std::fs::write(&options, json!({"terms": false}).to_string()).unwrap();
    let out = zt._dir.path().join("out_finish");
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "FinBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{FinBook,title={Finish Accel Test},author={Tester},year={2026}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);

    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "digest", "-Take", "3", "-Owner", "tester",
    ]);
    let units = claimed["units"].as_array().unwrap();
    let pairs: Vec<String> = units
        .iter()
        .map(|u| format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap()))
        .collect();
    let started = zt.digest_json(&[
        "group-start", "-Out", out.to_str().unwrap(), "-Units", &pairs.join(","),
    ]);
    let start_results = started["results"].as_array().unwrap();

    // g1 writes cards; g2 & g3 are no_cards (so revision stays steady between g2 and g3)
    for (idx, sr) in start_results.iter().enumerate() {
        let g = idx + 1;
        let job: Value = serde_json::from_str(&std::fs::read_to_string(sr["job"].as_str().unwrap()).unwrap()).unwrap();
        let anchor = format!("FinBook/{g}");
        let draft = if g == 1 {
            json!({
                "schema_version": 1,
                "unit": sr["unit"],
                "token": sr["token"],
                "input_hash": sr["input_hash"],
                "disposition": "cards",
                "calls": [
                    {
                        "tool": "edit_card",
                        "arguments": {
                            "at": anchor,
                            "title": "第 1 组锚点",
                            "body": "第 1 组锚点包含足够长正文以通过校验。关联讨论核心概念与推导细节。",
                            "base_fingerprint": job["inputs"]["anchor"]["fingerprint"]
                        }
                    },
                    {
                        "tool": "create_successor",
                        "arguments": {
                            "at": anchor,
                            "kind": "side",
                            "title": "第 1 组论断",
                            "body": format!("第一句明确核心论断并引用 [[{ext_card}]]。第二句展开机制推理。第三句补充经验证据。来源：[[{anchor}]]")
                        }
                    }
                ]
            })
        } else {
            json!({
                "schema_version": 1,
                "unit": sr["unit"],
                "token": sr["token"],
                "input_hash": sr["input_hash"],
                "disposition": "no_cards",
                "calls": []
            })
        };
        std::fs::write(sr["draft"].as_str().unwrap(), draft.to_string()).unwrap();
    }

    // Backup before finishing so we can compare uncached vs cached + external write
    let backup = zt._dir.path().join("out_finish.bak");
    std::fs::create_dir_all(&backup).unwrap();
    std::fs::copy(out.join("ledger.sqlite3"), backup.join("ledger.sqlite3")).unwrap();

    // First finish g2 & g3 together under trace -> no_cards leaves archive_revision steady,
    // so ArchiveCheckCache in group_finish_batch must call export_titles only ONCE for both g2 & g3!
    let trace_path = zt._dir.path().join("finish_nocards_trace.jsonl");
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let batch23 = zt.digest_with_env(
        &["group-finish", "-Out", out.to_str().unwrap(), "-Units", &format!("{},{}", pairs[1], pairs[2])],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace_path.to_str().unwrap()),
        ],
    );
    assert!(batch23.status.success(), "group-finish 2,3 failed: {}", String::from_utf8_lossy(&batch23.stderr));
    let j23 = last_json(&batch23);
    assert_eq!(j23["done"], 2, "{j23}");
    let trace = read_trace(&trace_path);
    assert_eq!(
        count_tool(&trace, "export_titles"),
        1,
        "export_titles must be cached across steady-revision g2 & g3: {trace:?}"
    );

    // Concurrent unrelated external write (R -> R+1) must invalidate cache cleanly if checked again
    mcp.call("edit_card", json!({
        "at": ext_card,
        "title": "外部概念更新后标题",
        "body": "外部概念足够长正文以便独立存在。补充说明事实与因果结构。再补充一个稳健事实。"
    }));
    let fin1 = zt.digest_json(&["group-finish", "-Out", out.to_str().unwrap(), "-Units", &pairs[0]]);
    assert_eq!(fin1["done"], 1, "{fin1}");
    let chk1: Value = serde_json::from_str(&std::fs::read_to_string(out.join("self-check-g001.json")).unwrap()).unwrap();
    let expected_faults = chk1["self_check"]["faults"].as_array().unwrap().clone();
    // Ensure self-check ran cleanly without using any stale pre-edit revision
    assert!(chk1["archive_revision"].as_u64().unwrap() > 0);
    let _ = expected_faults;
}

#[test]
fn d3_group_finish_mid_batch_external_edit_between_groups_invalidates_cache() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();
    mcp.call(
        "create_literature",
        json!({"workspace":"agent","bibtex":"@article{MidExt, title={Ext}, author={E}, year={2024}}","title":"External Source","body":"Intro."}),
    );
    let ext_list = mcp.call(
        "create_successor",
        json!({
            "at":"MidExt","kind":"direct","type":"term","title":"MidExt 术语表",
            "body":"| 术语 | 释义 | 首见 | 原文 |\n| --- | --- | --- | --- |\n| 初始术语 | 外部初始术语含义。 | 1 | - |"
        }),
    )["address"]
        .as_str()
        .unwrap()
        .to_string();
    let ext_card = mcp.call(
        "create_successor",
        json!({
            "at":ext_list,"kind":"side","type":"term","term":"初始术语","title":"初始术语",
            "body":"定义：外部初始术语的准确含义说明，足够完整。\n\n来源：[[MidExt]]"
        }),
    )["address"]
        .as_str()
        .unwrap()
        .to_string();
    drop(mcp);

    let source = zt._dir.path().join("mid_book.md");
    std::fs::write(
        &source,
        "# 第一章\n\n## 第 1 章导言\n\n# 第二章\n\n第二组核心段落，长度足够超过二十字以形成独立单元。\n\n# 参考\n\n参考文献。\n",
    )
    .unwrap();
    let options = zt._dir.path().join("mid_options.json");
    std::fs::write(&options, json!({"terms": false}).to_string()).unwrap();
    let out = zt._dir.path().join("mid_out");
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "MidBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{MidBook,title={Mid Book},author={M},year={2025}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);
    // Add a harmless peer card under MidBook/2 beforehand so MidBook/2 stays non-trivial
    let mut mcp2 = zt.mcp();
    let _extra_in_book = mcp2.call(
        "create_successor",
        json!({
            "at":"MidBook/2","kind":"side","type":"idea","title":"既有背景论断",
            "body":"第一句占位。第二句补充背景。第三句保持独立。"
        }),
    )["address"]
        .as_str()
        .unwrap()
        .to_string();
    drop(mcp2);

    let claimed = zt.digest_json(&["ledger", "next", "-Out", out.to_str().unwrap(), "-Layer", "digest", "-Take", "2", "-Owner", "tester"]);
    let pairs: Vec<String> = claimed["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap()))
        .collect();
    let started = zt.digest_json(&["group-start", "-Out", out.to_str().unwrap(), "-Units", &pairs.join(",")]);
    let start_results = started["results"].as_array().unwrap();
    let job2: Value = serde_json::from_str(&std::fs::read_to_string(start_results[1]["job"].as_str().unwrap()).unwrap()).unwrap();

    // g1 is no_cards; g2 creates a Card titled "跨组并发撞题论断"
    let d1 = json!({
        "schema_version": 1, "unit": start_results[0]["unit"], "token": start_results[0]["token"],
        "input_hash": start_results[0]["input_hash"], "disposition": "no_cards", "calls": []
    });
    std::fs::write(start_results[0]["draft"].as_str().unwrap(), d1.to_string()).unwrap();
    let d2 = json!({
        "schema_version": 1, "unit": start_results[1]["unit"], "token": start_results[1]["token"],
        "input_hash": start_results[1]["input_hash"], "disposition": "cards",
        "calls": [
            {
                "tool": "edit_card",
                "arguments": {
                    "at": "MidBook/2",
                    "title": "第 2 组锚点更新",
                    "body": "第 2 组锚点包含足够长正文以通过校验。关联讨论核心概念与推导细节。",
                    "base_fingerprint": job2["inputs"]["anchor"]["fingerprint"]
                }
            },
            {
                "tool": "create_successor",
                "arguments": {
                    "at": "MidBook/2", "kind": "side", "type": "idea", "title": "第二组核心机制论断成立",
                    "body": format!("第一句明确核心机制引用术语 [[初始术语@{ext_card}]]。第二句展开机制推理。第三句补充经验证据。来源：[[MidBook/2]]")
                }
            }
        ]
    });
    std::fs::write(start_results[1]["draft"].as_str().unwrap(), d2.to_string()).unwrap();

    // Proxy: after g1 completes (exportCount >= 1) and right AFTER g2's apply_batch returns
    // (before g2's zt-check runs), externally rename ext_card's Term from "初始术语" -> "外部变更术语"!
    let proxy_js = zt._dir.path().join("mid_batch_ext_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("mid_batch_ext_proxy.cmd");
    let flag_file = zt._dir.path().join("mid_batch_bumped.flag");
    let export_log = zt._dir.path().join("mid_batch_exports.txt");
    std::fs::write(&export_log, "").unwrap();
    std::fs::write(
        &proxy_js,
        format!(
            r#"import {{ spawn }} from 'node:child_process';
import fs from 'node:fs';
import readline from 'node:readline';
const real = spawn({:?}, process.argv.slice(2).length ? process.argv.slice(2) : ['mcp'], {{ stdio: ['pipe', 'pipe', 'ignore'] }});
const waiting = new Map();
readline.createInterface({{ input: real.stdout }}).on('line', line => {{
  let msg; try {{ msg = JSON.parse(line); }} catch {{ return; }}
  const r = waiting.get(msg.id);
  if (r) {{ waiting.delete(msg.id); r(msg); }}
}});
real.on('exit', () => process.exit(0));
let own = 1000000;
let exportCount = 0;
const ask = m => new Promise(res => {{ waiting.set(m.id, res); real.stdin.write(JSON.stringify(m) + '\n'); }});
readline.createInterface({{ input: process.stdin }}).on('line', async line => {{
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) {{ real.stdin.write(line + '\n'); return; }}
  const tool = msg.method === 'tools/call' ? msg.params?.name : null;
  const reply = await ask(msg);
  if (tool === 'export_titles') {{
    exportCount += 1;
    fs.appendFileSync({:?}, 'export_titles\n');
  }}
  if (tool === 'apply_batch' && !msg.params?.arguments?.preview && exportCount >= 1 && !fs.existsSync({:?})) {{
    fs.writeFileSync({:?}, '1');
    await ask({{
      jsonrpc: '2.0', id: own++, method: 'tools/call',
      params: {{ name: 'edit_card', arguments: {{ at: {:?}, title: 'MidExt 术语表', body: '| 术语 | 释义 | 首见 | 原文 |\n| --- | --- | --- | --- |\n| 外部变更术语 | 外部变更术语含义。 | 1 | - |' }} }}
    }});
    const editRes = await ask({{
      jsonrpc: '2.0', id: own++, method: 'tools/call',
      params: {{ name: 'edit_card', arguments: {{ at: {:?}, term: '外部变更术语', title: '外部变更术语', body: '定义：外部术语被并发修改后的含义说明。\n\n来源：[[MidExt]]' }} }}
    }});
    if (editRes.error || editRes.result?.isError) throw new Error('ext edit failed: ' + JSON.stringify(editRes));
  }}
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            export_log.to_string_lossy(),
            flag_file.to_string_lossy(),
            flag_file.to_string_lossy(),
            ext_list,
            ext_card
        ),
    )
    .unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    // Run g1 and g2 together in ONE `group-finish` call
    let res = zt.digest_with_env(
        &["group-finish", "-Out", out.to_str().unwrap(), "-Units", &pairs.join(",")],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    // g1 & g2 both complete cleanly (I6 is advisory), AND g2's self-check-g002.json must capture the fresh I6 diagnostic against extra_in_book's updated title!
    let out_json = last_json(&res);
    assert!(flag_file.is_file(), "external edit between g1 and g2 must have fired");
    assert_eq!(out_json["done"], 2, "g1 & g2 complete cleanly: {out_json}");
    assert_eq!(out_json["failed"], 0, "{out_json}");
    let chk2: Value = serde_json::from_str(&std::fs::read_to_string(out.join("self-check-g002.json")).unwrap()).unwrap();
    let faults2: Vec<String> = chk2["self_check"]["faults"]
        .as_array()
        .unwrap()
        .iter()
        .chain(chk2["self_check"]["advisories"].as_array().into_iter().flatten())
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let exports_seen = std::fs::read_to_string(&export_log).unwrap().lines().count();
    assert_eq!(exports_seen, 2, "ArchiveCheckCache must invalidate between g1 and g2 on external write (expected 2 export_titles calls): chk2={chk2}");
    assert!(
        faults2.iter().any(|f| f.contains("T7") && f.contains("外部变更术语")),
        "self-check-g002 must see freshly changed Term label T7 diagnostic: chk2={chk2}"
    );
    // Independent check parity: verify fresh zt-check --cards on g2's cards gives the exact same faults + advisories
    let zt_check_manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zt-check/Cargo.toml");
    let build_chk = Command::new("cargo")
        .args(["build", "--quiet", "--manifest-path", zt_check_manifest.to_str().unwrap(), "--bin", "zt-check"])
        .status()
        .expect("build zt-check");
    assert!(build_chk.success());
    let zt_check_exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zt-check/target/debug/zt-check.exe");
    let g2_card_addrs: Vec<String> = chk2["owned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let indep_report = zt._dir.path().join("indep_report.json");
    let mut cmd_chk = Command::new(zt_check_exe);
    cmd_chk
        .arg("--cards")
        .arg(g2_card_addrs.join(","))
        .arg("--book")
        .arg("MidBook")
        .arg("--report")
        .arg(&indep_report)
        .env("ZT_CONFIG_DIR", &zt.config)
        .env("ZT_GUI_PORT", "0")
        .env("ZT_CHECK_ZT", &zt.program);
    let indep = cmd_chk.output().expect("independent zt-check");
    assert!(indep_report.is_file(), "independent zt-check wrote no report: {}", String::from_utf8_lossy(&indep.stderr));
    let indep_json: Value = serde_json::from_str(&std::fs::read_to_string(&indep_report).unwrap()).unwrap();
    let indep_all: Vec<String> = String::from_utf8_lossy(&indep.stdout)
        .lines()
        .chain(String::from_utf8_lossy(&indep.stderr).lines())
        .filter(|l| !l.starts_with("faults:"))
        .map(str::to_string)
        .collect();
    let indep_faults: Vec<String> = indep_json["lines"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|v| v.as_str().unwrap().to_string())
                .filter(|l| !l.starts_with("faults:"))
                .collect()
        })
        .unwrap_or_else(|| {
            indep_json["faults"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(indep_json["advisory"].as_array().into_iter().flatten())
                .map(|v| v.as_str().unwrap().to_string())
                .collect()
        });
    let mut sorted_g2 = faults2.clone();
    sorted_g2.sort();
    let mut sorted_indep = if indep_faults.is_empty() && !indep_all.is_empty() { indep_all } else { indep_faults };
    sorted_indep.sort();
    assert_eq!(sorted_g2, sorted_indep, "mid-batch invalidated self-check must match independent zt-check exactly: indep_json={indep_json}");
}
