//! Integration parity, fault-injection, and lease tests for D4 (`models-fill` via `-Step fill -BatchesFile`).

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

fn last_json(output: &Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .rfind(|l| l.trim_start().starts_with('{'))
        .unwrap_or_else(|| panic!("no JSON line in stdout: {text}\nstderr: {}", String::from_utf8_lossy(&output.stderr)));
    serde_json::from_str(line).expect("valid JSON line")
}

fn slug(model: &str) -> String {
    model.replace(['/', '|'], "_")
}

fn write_docs(dir: &Path) -> Vec<(String, String)> {
    let docs_dir = dir.join("docs");
    std::fs::create_dir_all(&docs_dir).unwrap();
    let mut pairs = Vec::new();
    for (flag, name) in [
        ("-BriefDoc", "brief.md"),
        ("-FillDoc", "fill.md"),
        ("-ReviewDoc", "review.md"),
    ] {
        let path = docs_dir.join(name);
        std::fs::write(&path, format!("# {name}\n")).unwrap();
        pairs.push((flag.to_string(), path.to_string_lossy().into_owned()));
    }
    pairs
}

#[test]
fn d4_fill_batches_enforces_deps_ownership_conflicts_reload_and_partial_persistence() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program);
    let source = zt._dir.path().join("fill_book.md");
    std::fs::write(
        &source,
        "# 第一章\n\n第 1 章讨论均衡模型与前置引理。\n\n命题 1：在紧凸集合上最优选择均衡存在。\n\n# 第二章\n\n第 2 章讨论后续模型。\n\n# 参考\n\n参考文献。\n",
    ).unwrap();
    let options = zt._dir.path().join("options.json");
    std::fs::write(&options, json!({"terms": false, "models": true}).to_string()).unwrap();
    let out = zt._dir.path().join("out");
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "FillBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{FillBook,title={Fill Acceleration Test},author={Tester},year={2026}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);

    // Finish both digest groups producing 5 Model candidates total (1 completed prereq + 2 in work1 + 2 in work2).
    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "digest", "-Take", "2", "-Owner", "setup",
    ]);
    let g_units = claimed["units"].as_array().unwrap();
    let g_pairs: Vec<String> = g_units
        .iter()
        .map(|u| format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap()))
        .collect();
    let started = zt.digest_json(&[
        "group-start", "-Out", out.to_str().unwrap(), "-Units", &g_pairs.join(","),
    ]);
    let sr = started["results"].as_array().unwrap();
    for g in 1..=2 {
        let anchor = format!("FillBook/{g}");
        let job: Value = serde_json::from_str(&std::fs::read_to_string(sr[g - 1]["job"].as_str().unwrap()).unwrap()).unwrap();
        let mut calls = vec![json!({
            "tool": "edit_card",
            "arguments": {
                "at": anchor,
                "title": format!("第 {g} 组锚点"),
                "body": format!("第 {g} 组锚点包含足够长正文以便通过校验。分析第 {g} 章主线与模型。"),
                "base_fingerprint": job["inputs"]["anchor"]["fingerprint"]
            }
        })];
        let specs: Vec<(&str, &str)> = if g == 1 {
            vec![
                ("concept", "前置概念模型"),
                ("formal", "正式干净模型"),
                ("formal", "正式冲突模型"),
            ]
        } else {
            vec![
                ("concept", "等待依赖模型"),
                ("concept", "独立干净模型"),
            ]
        };
        for (level, title) in specs {
            let body = if level == "formal" {
                format!("**问题**\n{title}研究核心最优化均衡机制。\n\n**目标对象与标签**\n- 对象：choice-optimum\n- 标签：equilibrium\n\n**原语与判据**\n行动集、支付函数、最优反应与均衡条件。\n\n**主要结果**\n给出存在性与比较静态结果。\n\n**结构**\n主线由设定与存在性命题构成。\n\n来源：[[{anchor}]]")
            } else {
                format!("**问题**：{title}研究核心均衡机制。\n\n**主要结果**：给出均衡性质与存在性结果。\n\n**对象**：主体、行动集合与均衡收益。\n\n来源：[[{anchor}]]")
            };
            calls.push(json!({
                "tool": "create_successor",
                "arguments": {
                    "at": anchor,
                    "kind": "side",
                    "type": "model",
                    "level": level,
                    "title": title,
                    "body": body
                }
            }));
        }
        let draft = json!({
            "schema_version": 1,
            "unit": sr[g - 1]["unit"],
            "token": sr[g - 1]["token"],
            "input_hash": sr[g - 1]["input_hash"],
            "disposition": "cards",
            "calls": calls
        });
        std::fs::write(sr[g - 1]["draft"].as_str().unwrap(), draft.to_string()).unwrap();
    }
    let gfin = zt.digest_json(&[
        "group-finish", "-Out", out.to_str().unwrap(), "-Units", &g_pairs.join(","),
    ]);
    assert_eq!(gfin["done"], 2, "{gfin}");

    // Claim all 5 Model units
    let mclaim = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "models", "-Take", "10", "-Owner", "swarm-model", "-Lease", "7200",
    ]);
    let munits = mclaim["units"].as_array().unwrap();
    assert_eq!(munits.len(), 5, "{mclaim}");
    let mut header_to_unit: std::collections::BTreeMap<String, Value> = std::collections::BTreeMap::new();
    for u in munits {
        header_to_unit.insert(u["inputs"]["header"].as_str().unwrap().to_string(), u.clone());
    }
    let headers: Vec<String> = header_to_unit.keys().cloned().collect();
    // g001 headers sorted: m_prereq, m1_clean, m2_conflict; g002 headers sorted: m3_wait, m4_clean
    let m_prereq = headers[0].clone();
    let m1_clean = headers[1].clone();
    let m2_conflict = headers[2].clone();
    let m3_wait = headers[3].clone();
    let m4_clean = headers[4].clone();

    let drive = out.join("models/drive");
    std::fs::create_dir_all(&drive).unwrap();
    let docs = write_docs(zt._dir.path());
    let doc_args: Vec<&str> = docs.iter().flat_map(|(k, v)| [k.as_str(), v.as_str()]).collect();

    // Pre-build & finish `m_prereq` with part `s` so `m1_clean` resolves a real cross-model ref (tests A11)!
    let m_prereq_unit = &header_to_unit[&m_prereq];
    let m_prereq_tok = m_prereq_unit["token"].as_i64().unwrap();
    let w_pre = out.join("models/prereq");
    zt.digest_json(
        &[
            &[
                "model", "-Step", "brief", "-Staging", out.to_str().unwrap(),
                "-Work", w_pre.to_str().unwrap(), "-Models", &m_prereq,
            ],
            doc_args.as_slice(),
        ].concat(),
    );
    std::fs::write(
        w_pre.join(slug(&m_prereq)).join("plan.json"),
        json!({
            "model": m_prereq,
            "level": "concept",
            "card": "前置模型概述核心假定。",
            "parts": [{"id": "s", "line": "main", "facet": "设定", "title": "前置设定", "spec": "定义基础概念。", "src": ["sections/s01.md:1-3"]}]
        }).to_string(),
    ).unwrap();
    zt.digest_json(&[
        "model-deps", "-Out", out.to_str().unwrap(), "-Model", &m_prereq, "-Token", &m_prereq_tok.to_string(),
    ]);
    zt.digest_json(
        &[
            &[
                "model", "-Step", "apply", "-Staging", out.to_str().unwrap(),
                "-Work", w_pre.to_str().unwrap(), "-Models", &m_prereq,
            ],
            doc_args.as_slice(),
        ].concat(),
    );
    let st_pre: Value = serde_json::from_str(&std::fs::read_to_string(w_pre.join("state.json")).unwrap()).unwrap();
    let prereq_part_addr = st_pre["models"][&m_prereq]["ids"]["s"].as_str().unwrap().to_string();
    let mut mcp = zt.mcp();
    mcp.call("edit_card", json!({
        "at": m_prereq,
        "title": "前置概念模型",
        "body": format!("**问题**\n研究核心基础假定。\n\n**主要结果**\n给出基础设定与条件。\n\n**设定**\n- [[{prereq_part_addr}]] 前置设定。\n\n来源：[[FillBook/1]]")
    }));
    mcp.call("edit_card", json!({
        "at": prereq_part_addr,
        "title": "前置设定",
        "body": format!("本设定给出基础定义与假设。第一条阐明集合结构。第二条给出单调性。来源：[[{m_prereq}]]")
    }));
    drop(mcp);
    zt.digest_json(
        &[
            &[
                "model", "-Step", "close", "-Staging", out.to_str().unwrap(),
                "-Work", w_pre.to_str().unwrap(), "-Models", &m_prereq,
            ],
            doc_args.as_slice(),
        ].concat(),
    );
    zt.digest_json(
        &[
            &[
                "model", "-Step", "report", "-Staging", out.to_str().unwrap(),
                "-Work", w_pre.to_str().unwrap(), "-Models", &m_prereq,
            ],
            doc_args.as_slice(),
        ].concat(),
    );
    let mfin = zt.digest_json(&[
        "model-finish", "-Out", out.to_str().unwrap(), "-Model", &m_prereq, "-Token", &m_prereq_tok.to_string(),
    ]);
    assert_eq!(mfin["complete"], json!(true), "m_prereq must finish cleanly: {mfin}");

    let work1 = out.join("models/batch1");
    let work2 = out.join("models/batch2");
    // Step 1: brief both batch1 and batch2 via existing batched brief
    let brief_batches = drive.join("batches.brief.json");
    std::fs::write(&brief_batches, json!([
        {"work": work1, "models": [m1_clean, m2_conflict], "jobs_file": drive.join("brief.batch1.json")},
        {"work": work2, "models": [m3_wait, m4_clean], "jobs_file": drive.join("brief.batch2.json")},
    ]).to_string()).unwrap();
    zt.digest_json(
        &[
            &[
                "model", "-Step", "brief", "-Staging", out.to_str().unwrap(),
                "-BatchesFile", brief_batches.to_str().unwrap(),
            ],
            doc_args.as_slice(),
        ].concat(),
    );

    let inv_b: Value = serde_json::from_str(&std::fs::read_to_string(work1.join(slug(&m1_clean)).join("inventory.json")).unwrap()).unwrap();
    let inv_ref_id = inv_b["items"][0]["id"].as_str().unwrap().to_string();

    // Write plans:
    // batch1: m1_clean (formal, rests on m_prereq#s + inv_ref_id) & m2_conflict (formal, ALSO claims inv_ref_id -> cross_plan_ownership_fault A13!)
    std::fs::write(
        work1.join(slug(&m1_clean)).join("plan.json"),
        json!({
            "model": m1_clean,
            "level": "formal",
            "claim_objects": ["choice-optimum"],
            "card": "研究核心均衡模型的结构与存在性。",
            "symbols": [{"symbol": "x", "meaning": "决策变量"}],
            "terms": [{"term": "均衡", "meaning": "最优选择均衡"}],
            "parts": [
                {"id": "s", "line": "main", "facet": "设定", "title": "干净模型设定", "spec": "建立模型基本设定。", "src": ["sections/s01.md:1-3"]},
                {"id": "not", "line": "side", "of": "s", "facet": "符号表与读法", "title": "符号表", "src": ["sections/s01.md:1-3"]},
                {"id": "ch1", "line": "main", "facet": "第 1 章", "title": "均衡分析", "spec": "展开存在性分析。", "src": ["sections/s01.md:1-5"]},
                {
                    "id": "r1", "line": "side", "of": "ch1", "facet": "结果：均衡存在性",
                    "title": "命题 1：均衡存在性", "spec": "在紧凸条件下最优选择均衡存在。",
                    "rests": [[format!("{m_prereq}#s"), "基于前置设定"]],
                    "source_kind": "unnumbered", "logical_force": "existence",
                    "justifications": [{"force": "omitted", "location": "external", "ref": "text §1"}],
                    "inventory_ref": inv_ref_id,
                    "src": ["sections/s01.md:5-5"]
                }
            ]
        }).to_string(),
    ).unwrap();
    std::fs::write(
        work1.join(slug(&m2_conflict)).join("plan.json"),
        json!({
            "model": m2_conflict,
            "level": "formal",
            "claim_objects": ["choice-optimum"],
            "card": "与干净模型争夺同一源条目。",
            "symbols": [{"symbol": "x", "meaning": "决策变量"}],
            "terms": [{"term": "均衡", "meaning": "最优选择均衡"}],
            "parts": [
                {"id": "s", "line": "main", "facet": "设定", "title": "冲突模型设定", "spec": "建立模型基本设定。", "src": ["sections/s01.md:1-3"]},
                {"id": "not", "line": "side", "of": "s", "facet": "符号表与读法", "title": "冲突符号表", "src": ["sections/s01.md:1-3"]},
                {"id": "ch1", "line": "main", "facet": "第 1 章", "title": "冲突章节", "spec": "展开分析。", "src": ["sections/s01.md:1-5"]},
                {
                    "id": "r1", "line": "side", "of": "ch1", "facet": "结果：冲突结论",
                    "title": "命题 2：冲突命题", "spec": "重复认领同一条目。",
                    "source_kind": "unnumbered", "logical_force": "existence",
                    "justifications": [{"force": "omitted", "location": "external", "ref": "text §1"}],
                    "inventory_ref": inv_ref_id,
                    "src": ["sections/s01.md:5-5"]
                }
            ]
        }).to_string(),
    ).unwrap();

    // batch2: m3_wait (takes unfinished m1_clean#s -> deferred waiting A12!) & m4_clean (clean concept!)
    std::fs::write(
        work2.join(slug(&m3_wait)).join("plan.json"),
        json!({
            "model": m3_wait,
            "level": "concept",
            "card": "依赖尚未完成的前置正式模型。",
            "parts": [
                {"id": "t", "line": "main", "take": format!("{m1_clean}#s")},
                {"id": "s", "line": "main", "facet": "核心机制", "title": "等待分支机理", "spec": "展开传导机制。", "src": ["sections/s02.md:1-3"]}
            ]
        }).to_string(),
    ).unwrap();
    std::fs::write(
        work2.join(slug(&m4_clean)).join("plan.json"),
        json!({
            "model": m4_clean,
            "level": "concept",
            "card": "独立概念模型可直接建造。",
            "parts": [
                {"id": "s", "line": "main", "facet": "核心机制", "title": "独立机制结论", "spec": "分析第 2 章独立机理。", "src": ["sections/s02.md:1-3"]}
            ]
        }).to_string(),
    ).unwrap();

    let renew_units: Vec<Value> = [&m1_clean, &m2_conflict, &m3_wait, &m4_clean]
        .iter()
        .map(|h| header_to_unit[*h].clone())
        .collect();
    let renew_file = drive.join("units.json");
    std::fs::write(&renew_file, serde_json::to_string_pretty(&renew_units).unwrap()).unwrap();
    let jobs1 = drive.join("fill.batch1.json");
    let jobs2 = drive.join("fill.batch2.json");
    let fill_batches = drive.join("batches.fill.json");
    std::fs::write(&fill_batches, json!([
        {"work": work1, "models": [m1_clean, m2_conflict], "jobs_file": jobs1},
        {"work": work2, "models": [m3_wait, m4_clean], "jobs_file": jobs2},
    ]).to_string()).unwrap();

    // Run batched `model -Step fill -BatchesFile ... -RenewUnits ...`
    let fill_out = zt.digest_with_env(
        &[
            &[
                "model", "-Step", "fill", "-Staging", out.to_str().unwrap(),
                "-BatchesFile", fill_batches.to_str().unwrap(),
                "-RenewUnits", renew_file.to_str().unwrap(),
            ],
            doc_args.as_slice(),
        ].concat(),
        &[],
    );
    let fill_json = last_json(&fill_out);
    // Partial failure (m2_conflict failed plan-status due to cross_plan_ownership_faults) -> rc != 0 / failed reported,
    // yet BOTH m1_clean in batch1 AND m4_clean in batch2 MUST be built and written to jobs1 & jobs2 (A13, A14)!
    assert!(jobs1.is_file(), "batch1 clean model job file must be written despite sibling ownership conflict: {fill_json}");
    assert!(jobs2.is_file(), "batch2 clean model job file must be written despite batch1 failure: {fill_json}");
    let j1: Value = serde_json::from_str(&std::fs::read_to_string(&jobs1).unwrap()).unwrap();
    let j2: Value = serde_json::from_str(&std::fs::read_to_string(&jobs2).unwrap()).unwrap();
    let ps1 = std::fs::read_to_string(drive.join("plan-status.batch1.json")).unwrap_or_default();
    let st1_raw = std::fs::read_to_string(work1.join("state.json")).unwrap_or_default();
    assert_eq!(j1.as_array().unwrap().len(), 1, "only non-conflicting m1_clean may be built in batch1: j1={j1}\nps1={ps1}\nst1={st1_raw}\nfill={fill_json}");
    assert!(j1[0]["id"].as_str().unwrap().starts_with(&slug(&m1_clean)), "wrong model built in batch1: {j1}");
    assert_eq!(j2.as_array().unwrap().len(), 1, "only non-deferred m4_clean may be built in batch2: {j2}");
    assert!(j2[0]["id"].as_str().unwrap().starts_with(&slug(&m4_clean)), "wrong model built in batch2: {j2}");

    // Verify m2_conflict was NOT built by step_apply (A13) and m3_wait was deferred to plan-deferred.json (A11/A12)!
    let st1: Value = serde_json::from_str(&std::fs::read_to_string(work1.join("state.json")).unwrap()).unwrap();
    assert_ne!(st1["models"][&m2_conflict]["status"], json!("built"), "conflicting model must never be built by apply");
    assert_eq!(st1["models"][&m1_clean]["status"], json!("built"), "clean model in batch1 must be built");
    let ref_key = format!("{m_prereq}#s");
    assert_eq!(
        st1["models"][&m1_clean]["refs"][&ref_key]["address"],
        json!(prereq_part_addr),
        "A11: model_deps refs must survive Compiler reload during apply: {st1}"
    );
    assert!(work2.join(slug(&m3_wait)).join("plan-deferred.json").is_file(), "waiting model must be deferred");
    let st2: Value = serde_json::from_str(&std::fs::read_to_string(work2.join("state.json")).unwrap()).unwrap();
    assert_eq!(st2["models"][&m4_clean]["status"], json!("built"));
    assert_ne!(st2["models"][&m3_wait]["status"], json!("built"));
    // Verify failed report lists m2_conflict
    let b1_res = fill_json["batches"].as_array().unwrap()[0].clone();
    assert!(!b1_res["result"]["failed"].as_str().unwrap_or("").is_empty(), "batch1 must report plan-status failed model: {b1_res}");
}

#[test]
fn d4_fill_batch_defers_model_deps_error_and_refused_unknown_producer_fail_closed() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program);
    let source = zt._dir.path().join("deps_err.md");
    std::fs::write(&source, "# 第一章\n\n测试坏依赖拒绝。\n\n# 参考\n\n文献。\n").unwrap();
    let options = zt._dir.path().join("options.json");
    std::fs::write(&options, json!({"terms": false, "models": true}).to_string()).unwrap();
    let out = zt._dir.path().join("out");
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "DepErrBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{DepErrBook,title={Deps Error Test},author={Tester},year={2026}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);
    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(), "-Layer", "digest", "-Take", "1", "-Owner", "setup",
    ]);
    let u = &claimed["units"].as_array().unwrap()[0];
    let pair = format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap());
    let started = zt.digest_json(&["group-start", "-Out", out.to_str().unwrap(), "-Units", &pair]);
    let sr = &started["results"][0];
    let job: Value = serde_json::from_str(&std::fs::read_to_string(sr["job"].as_str().unwrap()).unwrap()).unwrap();
    let draft = json!({
        "schema_version": 1,
        "unit": sr["unit"],
        "token": sr["token"],
        "input_hash": sr["input_hash"],
        "disposition": "cards",
        "calls": [
            {
                "tool": "edit_card",
                "arguments": {
                    "at": "DepErrBook/1",
                    "title": "第 1 组锚点",
                    "body": "第 1 组锚点包含足够长正文以通过校验。分析核心概念模型。",
                    "base_fingerprint": job["inputs"]["anchor"]["fingerprint"]
                }
            },
            {
                "tool": "create_successor",
                "arguments": {
                    "at": "DepErrBook/1",
                    "kind": "side",
                    "type": "model",
                    "level": "concept",
                    "title": "引用不存在模型的坏模型",
                    "body": "**问题**：引用外部不存在模型。\n\n**主要结果**：应被 model_deps 拒绝并延后。\n\n**对象**：机制。\n\n来源：[[DepErrBook/1]]"
                }
            }
        ]
    });
    std::fs::write(sr["draft"].as_str().unwrap(), draft.to_string()).unwrap();
    assert_eq!(zt.digest_json(&["group-finish", "-Out", out.to_str().unwrap(), "-Units", &pair])["done"], 1);

    let mclaim = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(), "-Layer", "models", "-Take", "4", "-Owner", "setup", "-Lease", "7200",
    ]);
    let munits = mclaim["units"].as_array().unwrap();
    let bad_model = munits[0]["inputs"]["header"].as_str().unwrap().to_string();
    let work = out.join("models/bad_ref");
    let drive = out.join("models/drive");
    std::fs::create_dir_all(&drive).unwrap();
    let docs = write_docs(zt._dir.path());
    let doc_args: Vec<&str> = docs.iter().flat_map(|(k, v)| [k.as_str(), v.as_str()]).collect();
    zt.digest_json(
        &[
            &["model", "-Step", "brief", "-Staging", out.to_str().unwrap(), "-Work", work.to_str().unwrap(), "-Models", &bad_model],
            doc_args.as_slice(),
        ].concat(),
    );
    std::fs::write(
        work.join(slug(&bad_model)).join("plan.json"),
        json!({
            "model": bad_model,
            "level": "concept",
            "card": "引用不存在的模型部分。",
            "parts": [
                {"id": "t", "line": "main", "take": "GhostBook/1|a#s"},
                {"id": "s", "line": "main", "facet": "设定", "title": "局部设定", "spec": "展开。", "src": ["sections/s01.md:1-2"]}
            ]
        }).to_string(),
    ).unwrap();
    let renew_file = drive.join("units.json");
    std::fs::write(&renew_file, serde_json::to_string_pretty(&munits).unwrap()).unwrap();
    let jobs_file = drive.join("fill.bad_ref.json");
    let fill_batches = drive.join("batches.fill.json");
    std::fs::write(&fill_batches, json!([{"work": work, "models": [bad_model], "jobs_file": jobs_file}]).to_string()).unwrap();

    let fill = zt.digest_json(
        &[
            &[
                "model", "-Step", "fill", "-Staging", out.to_str().unwrap(),
                "-BatchesFile", fill_batches.to_str().unwrap(),
                "-RenewUnits", renew_file.to_str().unwrap(),
            ],
            doc_args.as_slice(),
        ].concat(),
    );
    let bres = &fill["batches"][0]["result"];
    assert!(bres["deferred"].as_str().unwrap().contains(":refused"), "A12: unknown_producer (ok=false) must defer as refused: {fill}");
    assert!(work.join(slug(&bad_model)).join("plan-deferred.json").is_file(), "refused model plan must be set aside");
    let empty_jobs: Value = serde_json::from_str(&std::fs::read_to_string(&jobs_file).unwrap()).unwrap();
    assert_eq!(empty_jobs, json!([]), "no apply job may be emitted when all models deferred");
}

#[test]
fn d4_fill_lease_7200_binding_guards_and_partial_retry_recovery() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());

    let staging = zt._dir.path().join("staging");
    let out = zt._dir.path().join("out");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let source = staging.join("book.md");
    std::fs::write(
        &source,
        "# 第一章\n\n第一节阐述第一个独立机制。足够长的文本以满足切分需求。\n\n第二节阐述第二个独立机制。足够长的文本以满足切分需求。\n\n# 参考\n",
    )
    .unwrap();
    let options = zt._dir.path().join("options.json");
    std::fs::write(&options, json!({"terms": false}).to_string()).unwrap();

    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "RetryBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{RetryBook,title={Retry Book},author={T},year={2026}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);

    let claimed = zt.digest_json(&["ledger", "next", "-Out", out.to_str().unwrap(), "-Layer", "digest", "-Take", "1", "-Owner", "setup"]);
    let u = &claimed["units"].as_array().unwrap()[0];
    let pair = format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap());
    let started = zt.digest_json(&["group-start", "-Out", out.to_str().unwrap(), "-Units", &pair]);
    let sr = &started["results"][0];
    let job: Value = serde_json::from_str(&std::fs::read_to_string(sr["job"].as_str().unwrap()).unwrap()).unwrap();
    let draft = json!({
        "schema_version": 1,
        "unit": sr["unit"],
        "token": sr["token"],
        "input_hash": sr["input_hash"],
        "disposition": "cards",
        "calls": [
            {
                "tool": "edit_card",
                "arguments": {
                    "at": "RetryBook/1",
                    "title": "第 1 组锚点",
                    "body": "第 1 组锚点包含足够长正文以通过校验。分析两个独立概念模型。",
                    "base_fingerprint": job["inputs"]["anchor"]["fingerprint"]
                }
            },
            {
                "tool": "create_successor",
                "arguments": {
                    "at": "RetryBook/1", "kind": "side", "type": "model", "level": "concept",
                    "title": "模型甲", "body": "**问题**：甲。\n\n**主要结果**：甲结果。\n\n**对象**：机制甲。\n\n来源：[[RetryBook/1]]"
                }
            },
            {
                "tool": "create_successor",
                "arguments": {
                    "at": "RetryBook/1", "kind": "side", "type": "model", "level": "concept",
                    "title": "模型乙", "body": "**问题**：乙。\n\n**主要结果**：乙结果。\n\n**对象**：机制乙。\n\n来源：[[RetryBook/1]]"
                }
            }
        ]
    });
    std::fs::write(sr["draft"].as_str().unwrap(), draft.to_string()).unwrap();
    assert_eq!(zt.digest_json(&["group-finish", "-Out", out.to_str().unwrap(), "-Units", &pair])["done"], 1);

    // Claim models with a SHORT 10s lease so we prove -Step fill renews them to 7,200s!
    let mclaim = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(), "-Layer", "models", "-Take", "4", "-Owner", "fill-worker", "-Lease", "10",
    ]);
    let munits = mclaim["units"].as_array().unwrap().clone();
    assert_eq!(munits.len(), 2);
    let m1 = munits[0]["inputs"]["header"].as_str().unwrap().to_string();
    let m2 = munits[1]["inputs"]["header"].as_str().unwrap().to_string();
    let slug = |m: &str| m.replace(['/', '|'], "_");
    let work = out.join("models/batch1");
    let drive = out.join("models/drive");
    std::fs::create_dir_all(&drive).unwrap();
    let docs = write_docs(zt._dir.path());
    let doc_args: Vec<&str> = docs.iter().flat_map(|(k, v)| [k.as_str(), v.as_str()]).collect();

    zt.digest_json(&[&["model", "-Step", "brief", "-Staging", out.to_str().unwrap(), "-Work", work.to_str().unwrap(), "-Models", &format!("{m1},{m2}")], doc_args.as_slice()].concat());

    // m1 is clean concept; m2 initially has an invalid empty parts plan (fails plan-status)
    let clean_plan = |m: &str| json!({
        "model": m, "level": "concept", "card": format!("概念模型 {m}。"),
        "parts": [{"id": "s", "line": "main", "facet": "核心机制", "title": format!("{m} 结论"), "spec": "分析机制。", "src": ["sections/s01.md:1-2"]}]
    });
    std::fs::write(work.join(slug(&m1)).join("plan.json"), clean_plan(&m1).to_string()).unwrap();
    std::fs::write(work.join(slug(&m2)).join("plan.json"), json!({"model": m2, "level": "formal", "card": "坏计划", "parts": []}).to_string()).unwrap();

    let jobs_file = drive.join("fill.batch1.json");
    let batches_file = drive.join("batches.fill.json");
    std::fs::write(&batches_file, json!([{"work": work, "models": [m1, m2], "jobs_file": jobs_file}]).to_string()).unwrap();

    // 1. Omitting -RenewUnits on `-Step fill -BatchesFile` must fail closed
    let missing_renew = zt.digest_with_env(
        &[&["model", "-Step", "fill", "-Staging", out.to_str().unwrap(), "-BatchesFile", batches_file.to_str().unwrap()], doc_args.as_slice()].concat(),
        &[],
    );
    assert!(!missing_renew.status.success(), "-Step fill -BatchesFile without -RenewUnits must fail closed");

    // 2. Forged units.json binding (unit 0 claiming m2 instead of ledger's m1) must fail closed
    let forged_file = drive.join("units.forged.json");
    let mut forged = munits.clone();
    forged[0]["inputs"]["header"] = json!(m2);
    std::fs::write(&forged_file, serde_json::to_string(&forged).unwrap()).unwrap();
    let forged_res = zt.digest_with_env(
        &[&["model", "-Step", "fill", "-Staging", out.to_str().unwrap(), "-BatchesFile", batches_file.to_str().unwrap(), "-RenewUnits", forged_file.to_str().unwrap()], doc_args.as_slice()].concat(),
        &[],
    );
    assert!(!forged_res.status.success(), "mismatched unit->model binding in -RenewUnits must fail closed");

    // 3. Partial units file omitting m2 must prevent m2 from entering apply even if repaired;
    // with full units.json on partial failure: m1 builds + gets 7,200s lease renewal while m2 fails.
    let renew_file = drive.join("units.json");
    std::fs::write(&renew_file, serde_json::to_string_pretty(&munits).unwrap()).unwrap();
    let now_before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let partial_out = zt.digest_with_env(
        &[&["model", "-Step", "fill", "-Staging", out.to_str().unwrap(), "-BatchesFile", batches_file.to_str().unwrap(), "-RenewUnits", renew_file.to_str().unwrap()], doc_args.as_slice()].concat(),
        &[],
    );
    let partial_json = serde_json::from_str::<Value>(
        String::from_utf8_lossy(&partial_out.stdout).lines().rfind(|l| l.trim_start().starts_with('{')).unwrap_or(""),
    ).unwrap_or_else(|e| panic!("bad json {e}: {}", String::from_utf8_lossy(&partial_out.stdout)));
    assert!(!partial_out.status.success(), "partial failure must exit non-zero: {partial_json}");
    assert_eq!(partial_json["ok"], json!(false), "partial failure must report ok=false: {partial_json}");
    for ren in partial_json["renew"]["renewed"].as_array().unwrap() {
        let lu = ren["lease_until"].as_i64().unwrap();
        assert!(lu >= now_before + 7000, "D4 fill renewal must grant 7200s lease floor, got {lu} vs now {now_before}");
    }
    let partial_jobs: Value = serde_json::from_str(&std::fs::read_to_string(&jobs_file).unwrap()).unwrap();
    assert_eq!(partial_jobs.as_array().unwrap().len(), 1, "m1 clean job saved on partial failure: {partial_jobs}");
    let m1_job_id = partial_jobs[0]["id"].as_str().unwrap().to_string();

    // 4. Repair m2's plan.json and retry: must emit BOTH m1's recovered job (same ID, no duplicate build/seq) AND m2's new job!
    std::fs::write(work.join(slug(&m2)).join("plan.json"), clean_plan(&m2).to_string()).unwrap();
    let retry_json = zt.digest_json(
        &[&["model", "-Step", "fill", "-Staging", out.to_str().unwrap(), "-BatchesFile", batches_file.to_str().unwrap(), "-RenewUnits", renew_file.to_str().unwrap()], doc_args.as_slice()].concat(),
    );
    assert_eq!(retry_json["ok"], true, "{retry_json}");
    let retry_jobs: Value = serde_json::from_str(&std::fs::read_to_string(&jobs_file).unwrap()).unwrap();
    let ids: Vec<&str> = retry_jobs.as_array().unwrap().iter().map(|j| j["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 2, "retry after partial failure must recover m1 job + build m2 job: {retry_jobs}");
    assert_eq!(ids[0], m1_job_id, "recovered m1 job ID must stay identical without duplicate seq/cards");

    // 5. Built model without saved fill_jobs must fail closed on batch retry rather than silently dropping its job
    let mut st_val: Value = serde_json::from_str(&std::fs::read_to_string(work.join("state.json")).unwrap()).unwrap();
    st_val["models"][&m1]["fill_jobs"] = json!([]);
    std::fs::write(work.join("state.json"), serde_json::to_string_pretty(&st_val).unwrap()).unwrap();
    let missing_jobs_retry = zt.digest_with_env(
        &[&["model", "-Step", "fill", "-Staging", out.to_str().unwrap(), "-BatchesFile", batches_file.to_str().unwrap(), "-RenewUnits", renew_file.to_str().unwrap()], doc_args.as_slice()].concat(),
        &[],
    );
    assert!(!missing_jobs_retry.status.success(), "built model lacking fill_jobs must fail closed on retry");
}
