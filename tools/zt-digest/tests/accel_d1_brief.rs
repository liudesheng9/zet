//! Integration parity, RPC-count, and fault-injection tests for D1 (`models-start` / `BriefBatchCache`).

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
fn d1_brief_batch_cache_matches_uncached_model_context_and_reduces_rpcs() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();

    // 1. Topic tree with a model + setting + result
    let topic = mcp.call("create_topic", json!({"workspace":"agent","title":"Topic Model Tree","body":"Topic root."}));
    let topic_root = topic["address"].as_str().unwrap().to_string();
    let tm = mcp.call("create_successor", json!({"at":topic_root,"kind":"direct","type":"model","level":"formal","title":"Topic Model","body":"**问题**：Topic question.\n\n**主要结果**：Topic result.\n\n**对象**：Topic obj."}))["address"].as_str().unwrap().to_string();
    let ts = mcp.call("create_successor", json!({"at":tm,"kind":"side","type":"model","facet":"设定","title":"Topic 设定","body":"Topic setting."}))["address"].as_str().unwrap().to_string();
    mcp.call("create_successor", json!({"at":ts,"kind":"side","type":"model","facet":"结果：均衡","title":"Topic 结果","body":"Topic result card."}));

    // 2. Other Literature tree with a model + setting + result
    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@article{Other2022, title={Other}, author={A}, year={2022}}","title":"Other Paper","body":"Other intro."}));
    let om = mcp.call("create_successor", json!({"at":"Other2022","kind":"direct","type":"model","level":"formal","title":"Other Model","body":"**问题**：Other question.\n\n**主要结果**：Other result.\n\n**对象**：Other obj."}))["address"].as_str().unwrap().to_string();
    let os_addr = mcp.call("create_successor", json!({"at":om,"kind":"side","type":"model","facet":"设定","title":"Other 设定","body":"Other setting."}))["address"].as_str().unwrap().to_string();
    mcp.call("create_successor", json!({"at":os_addr,"kind":"side","type":"model","facet":"结果：存在性","title":"Other 结果","body":"Other result card."}));

    // 3. Connection tree (~1) with a native card + a mounted model (must stay excluded / not break tree grouping!)
    let conn_res = mcp.call("create_connection_tree", json!({"title":"Connection Map","body":"Connection root."}));
    let conn_root = conn_res["tree"].as_str().unwrap().to_string();
    mcp.call("create_connection_card", json!({"tree":conn_root,"parent_coord":format!("{conn_root}/0"),"type":"idea","title":"Conn Native","body":"Conn native body."}));
    mcp.call("place_card", json!({"host":conn_root,"parent_coord":format!("{conn_root}/1"),"target_at":tm}));

    // 4. Current book Curr2025 with 3 models (2 math units + 1 non-math formal model)
    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@book{Curr2025, title={Current Book}, author={B}, year={2025}}","title":"Current Book","body":"Book root."}));
    let g1 = mcp.call("create_successor", json!({"at":"Curr2025","kind":"direct","type":"idea","title":"第 1 组：基础","body":"分组 1 锚点。\n\n来源：[[Curr2025]] §1"}))["address"].as_str().unwrap().to_string();
    let m1 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","form":"definition","level":"formal","title":"定义 1.1：域","body":"**陈述**：待写。\n\n来源：[[Curr2025]] 定义 1.1（`sections/s01.md:3-5`）"}))["address"].as_str().unwrap().to_string();
    let m2 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"formal","title":"模型 1.2：均衡","body":"**问题**：Q。\n\n**主要结果**：R。\n\n**对象**：O。\n\n来源：[[Curr2025]] §2（`sections/s02.md:1-2`）"}))["address"].as_str().unwrap().to_string();
    let m3 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","form":"theorem","level":"formal","title":"定理 1.3：存在性","body":"**陈述**：待写。\n\n来源：[[Curr2025]] 定理 1.3（`sections/s01.md:7-10`）"}))["address"].as_str().unwrap().to_string();

    // Stage directory
    let staging = zt._dir.path().join("staging");
    std::fs::create_dir_all(staging.join("sections")).unwrap();
    std::fs::create_dir_all(staging.join("math")).unwrap();
    let s01 = "# 第 1 章\n\n定义 1.1 设集合 F 满足域公理。\n设加法和乘法。\n满足分配律。\n\n定理 1.3 存在最小元。\n$$x^* = \\inf A$$\n证明如下。\n由良序原理。\n";
    std::fs::write(staging.join("sections/s01.md"), s01).unwrap();
    let mut s02_bytes = b"# \xe7\xac\xac 2 \xe7\xab\xa0 ".to_vec();
    s02_bytes.extend_from_slice(b"\xff\xfe\n\xe5\x85\xb7\xe6\x9c\x89\xe9\x9d\x9e UTF-8 \xe5\xad\x97\xe8\x8a\x82\xe7\x9a\x84\xe6\xae\xb5\xe8\x90\xbd\xe3\x80\x82\n");
    std::fs::write(staging.join("sections/s02.md"), &s02_bytes).unwrap();
    let manifest = json!({
        "citation_key": "Curr2025",
        "work_id": 1,
        "file_id": 2,
        "source_sha256": "deadbeef",
        "groups": [{"n": 1, "id": "g001", "anchor": g1, "chapter": "第 1 章", "headings": ["1 基础"], "file": staging.join("group1.md"), "sections": ["s01.md"]}]
    });
    std::fs::write(staging.join("manifest.json"), manifest.to_string()).unwrap();
    let index = json!({"projection": {"objects": [
        {"id": "ch1:def:1.1", "kind": "definition", "destination": "unit:ch1:def:1.1", "statement": [{"section": "s01.md", "line": 3, "end": 5}], "proof": {"steps": []}},
        {"id": "ch1:thm:1.3", "kind": "theorem", "destination": "unit:ch1:thm:1.3", "statement": [{"section": "s01.md", "line": 7, "end": 8}], "proof": {"steps": [{"label": "第 1 步", "spans": [{"section": "s01.md", "line": 9, "end": 10}]}]}}
    ]}});
    std::fs::write(staging.join("math/index.json"), index.to_string()).unwrap();
    std::fs::write(staging.join("math/units.json"), json!({"units": [
        {"id": "定义 1.1", "object_id": "ch1:def:1.1", "address": m1},
        {"id": "定理 1.3", "object_id": "ch1:thm:1.3", "address": m3}
    ]}).to_string()).unwrap();

    // Uncached baseline via `model-context`
    let uncached_dir = zt._dir.path().join("uncached");
    std::fs::create_dir_all(&uncached_dir).unwrap();
    for (idx, m) in [&m1, &m2, &m3].iter().enumerate() {
        let out_md = uncached_dir.join(format!("m{idx}.md"));
        let res = zt.digest_with_env(&[
            "model-context",
            "-Staging", staging.to_str().unwrap(),
            "-Model", m,
            "-Out", out_md.to_str().unwrap(),
        ], &[]);
        assert!(res.status.success(), "uncached model-context {m}: {}", String::from_utf8_lossy(&res.stderr));
    }

    // Check Connection tree exclusion and Topic+Lit inclusion in uncached baseline too
    let u0 = std::fs::read_to_string(uncached_dir.join("m0.md")).unwrap();
    assert!(u0.contains(&tm), "Topic model must be in block_catalogue: {u0}");
    assert!(u0.contains(&om), "Other Lit model must be in block_catalogue: {u0}");
    assert!(!u0.contains(&conn_root), "Connection tree (~1) must stay excluded: {u0}");

    // Batched brief via `-BatchesFile` with seam trace
    let trace_path = zt._dir.path().join("trace.jsonl");
    let batches_file = zt._dir.path().join("batches.json");
    let w1 = staging.join("models/b1");
    let w2 = staging.join("models/b2");
    std::fs::write(&batches_file, json!([
        {"work": w1, "models": [m1, m2]},
        {"work": w2, "models": [m3]}
    ]).to_string()).unwrap();

    let real_zt = program.to_string_lossy().to_string();
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let res = zt.digest_with_env(
        &[
            "model", "-Step", "brief",
            "-Staging", staging.to_str().unwrap(),
            "-BatchesFile", batches_file.to_str().unwrap(),
        ],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_REAL_ZT", &real_zt),
            ("ZT_TRACE_TOOLS", trace_path.to_str().unwrap()),
        ],
    );
    assert!(res.status.success(), "batched brief failed: {}", String::from_utf8_lossy(&res.stderr));
    let out_json = last_json(&res);
    assert_eq!(out_json["ok"], true, "{out_json}");

    // Verify byte-for-byte parity of context.md across all 3 models (math units + non-math formal)
    let slug = |m: &str| m.replace(['/', '|'], "_");
    let b1_m1 = std::fs::read_to_string(w1.join(slug(&m1)).join("context.md")).unwrap();
    let b1_m2 = std::fs::read_to_string(w1.join(slug(&m2)).join("context.md")).unwrap();
    let b2_m3 = std::fs::read_to_string(w2.join(slug(&m3)).join("context.md")).unwrap();
    assert_eq!(b1_m1, std::fs::read_to_string(uncached_dir.join("m0.md")).unwrap(), "m1 context parity");
    assert_eq!(b1_m2, std::fs::read_to_string(uncached_dir.join("m1.md")).unwrap(), "m2 context parity");
    assert_eq!(b2_m3, std::fs::read_to_string(uncached_dir.join("m2.md")).unwrap(), "m3 context parity");
    assert!(w1.join(slug(&m2)).join("inventory.json").is_file(), "formal non-math model gets inventory.json");

    // Verify RPC reductions: 1 list_trees, 1 export_titles, 1 get_tree(Curr2025) (NOT 70x get_tree or 3x get_tree)
    let trace = read_trace(&trace_path);
    assert_eq!(count_tool(&trace, "list_trees"), 1, "list_trees called once per steady revision: {trace:?}");
    assert_eq!(count_tool(&trace, "export_titles"), 1, "export_titles called once per steady revision: {trace:?}");
    assert_eq!(count_tool(&trace, "get_tree"), 1, "get_tree called once for Curr2025 only: {trace:?}");
    let preflight_calls = trace
        .iter()
        .filter(|e| e["tool"] == "get_cards" && e["address_count"] == 1 && e["view"] == "text")
        .count();
    assert_eq!(preflight_calls, 1, "lockcheck::preflight cached per steady revision: {trace:?}");
}

#[test]
fn d1_brief_zero_fresh_batch_skips_lazy_disk_loads_and_transient_error_propagates() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();
    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@book{Lazy2025, title={Lazy}, author={L}, year={2025}}","title":"Lazy Book","body":"Root."}));
    let g1 = mcp.call("create_successor", json!({"at":"Lazy2025","kind":"direct","type":"idea","title":"第 1 组","body":"锚点。"}))["address"].as_str().unwrap().to_string();
    // Already-built model (concept level, non-empty body + built part, no 待写)
    let built_m = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"concept","title":"Built Model","body":"**问题**：Q。\n\n**主要结果**：R。\n\n**对象**：O。\n\n来源：[[Lazy2025]] §1"}))["address"].as_str().unwrap().to_string();
    mcp.call("create_successor", json!({"at":built_m,"kind":"side","type":"model","facet":"设定","title":"Built 设定","body":"已写设定。\n\n来源：[[Lazy2025]] §1"}));
    // Fresh unwritten model
    let fresh_m = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"formal","title":"Fresh Model","body":"**问题**：待写。\n\n来源：[[Lazy2025]] §1"}))["address"].as_str().unwrap().to_string();

    let staging = zt._dir.path().join("staging");
    std::fs::create_dir_all(staging.join("math")).unwrap();
    // Deliberately invalid math/index.json & manifest.json: zero-fresh batch must never open them.
    std::fs::write(staging.join("math/index.json"), "{corrupt json").unwrap();
    std::fs::write(staging.join("math/units.json"), "{corrupt json").unwrap();
    std::fs::write(staging.join("manifest.json"), json!({"citation_key": "Lazy2025", "groups": []}).to_string()).unwrap();

    let batches_skip = zt._dir.path().join("batches_skip.json");
    let w_skip = staging.join("models/bskip");
    std::fs::write(&batches_skip, json!([{"work": w_skip, "models": [built_m]}]).to_string()).unwrap();
    let res_skip = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", batches_skip.to_str().unwrap()],
        &[],
    );
    assert!(res_skip.status.success(), "zero-fresh batch should skip without opening math/*.json: {}", String::from_utf8_lossy(&res_skip.stderr));
    let out_skip = last_json(&res_skip);
    assert_eq!(out_skip["ok"], true, "{out_skip}");
    assert_eq!(out_skip["jobs"].as_array().unwrap().len(), 0);

    // Transient export_titles error on a fresh brief must propagate instead of caching empty catalogue (A2/R2)
    std::fs::remove_file(staging.join("math/index.json")).unwrap();
    std::fs::remove_file(staging.join("math/units.json")).unwrap();
    let batches_fail = zt._dir.path().join("batches_fail.json");
    let w_fail = staging.join("models/bfail");
    std::fs::write(&batches_fail, json!([{"work": w_fail, "models": [fresh_m]}]).to_string()).unwrap();
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let res_fail = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", batches_fail.to_str().unwrap()],
        &[("PATH", &path_env), ("ZT_CHECK_ZT", seam.to_str().unwrap()), ("ZT_FAIL_EXPORT_TITLES", "1")],
    );
    assert!(!res_fail.status.success(), "transient export_titles error must fail, not cache empty: {}", String::from_utf8_lossy(&res_fail.stdout));
}

#[test]
fn d1_brief_mid_batch_revision_bump_invalidates_and_rebuilds_cleanly() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();

    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@article{Other2022, title={Other}, author={A}, year={2022}}","title":"Other Paper","body":"Other intro."}));
    let om = mcp.call("create_successor", json!({"at":"Other2022","kind":"direct","type":"model","level":"formal","title":"Old Other Title","body":"**问题**：Q.\n\n**主要结果**：R.\n\n**对象**：O."}))["address"].as_str().unwrap().to_string();

    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@book{Bump2025, title={Bump}, author={B}, year={2025}}","title":"Bump Book","body":"Root."}));
    let g1 = mcp.call("create_successor", json!({"at":"Bump2025","kind":"direct","type":"idea","title":"第 1 组","body":"锚点。"}))["address"].as_str().unwrap().to_string();
    let m1 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"formal","title":"Model 1","body":"**问题**：待写。\n\n来源：[[Bump2025]] §1"}))["address"].as_str().unwrap().to_string();
    let m2 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"formal","title":"Model 2","body":"**问题**：待写。\n\n来源：[[Bump2025]] §1"}))["address"].as_str().unwrap().to_string();

    let staging = zt._dir.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("manifest.json"), json!({"citation_key": "Bump2025", "groups": []}).to_string()).unwrap();

    // Custom proxy script: after the first export_titles reply, mutates `om` title via edit_card!
    let proxy_js = zt._dir.path().join("bump_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("bump_proxy.cmd");
    let flag_file = zt._dir.path().join("bumped.flag");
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
const ask = m => new Promise(res => {{ waiting.set(m.id, res); real.stdin.write(JSON.stringify(m) + '\n'); }});
readline.createInterface({{ input: process.stdin }}).on('line', async line => {{
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) {{ real.stdin.write(line + '\n'); return; }}
  const tool = msg.method === 'tools/call' ? msg.params?.name : null;
  const reply = await ask(msg);
  if (tool === 'export_titles' && !fs.existsSync({:?})) {{
    fs.writeFileSync({:?}, '1');
    await ask({{ jsonrpc: '2.0', id: own++, method: 'tools/call', params: {{ name: 'edit_card', arguments: {{ at: {:?}, title: 'Updated Other Title', body: '**问题**：Q.\n\n**主要结果**：R.\n\n**对象**：O.' }} }} }});
  }}
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            flag_file.to_string_lossy(),
            flag_file.to_string_lossy(),
            om
        ),
    ).unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    let batches_file = zt._dir.path().join("batches.json");
    let w1 = staging.join("models/b1");
    let w2 = staging.join("models/b2");
    std::fs::write(&batches_file, json!([
        {"work": w1, "models": [m1]},
        {"work": w2, "models": [m2]}
    ]).to_string()).unwrap();

    let res = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", batches_file.to_str().unwrap()],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(res.status.success(), "brief with mid-batch bump failed: {}", String::from_utf8_lossy(&res.stderr));
    assert!(flag_file.is_file(), "bump must have fired");

    let slug = |m: &str| m.replace(['/', '|'], "_");
    let c1 = std::fs::read_to_string(w1.join(slug(&m1)).join("context.md")).unwrap();
    let c2 = std::fs::read_to_string(w2.join(slug(&m2)).join("context.md")).unwrap();
    assert!(c1.contains("Updated Other Title"), "batch 1 must rebuild with new title after invalidation: {c1}");
    assert!(c2.contains("Updated Other Title"), "batch 2 must see invalidated fresh title: {c2}");
    let w1_st: Value = serde_json::from_str(&std::fs::read_to_string(w1.join("state.json")).unwrap()).unwrap();
    assert_eq!(w1_st["seq"], 0, "brief seq stays 0 across retry: {w1_st}");
    assert_eq!(w1_st["jobs"], json!({}), "brief jobs map stays clean across retry: {w1_st}");
    assert!(w1_st["models"][&m1]["steps"]["brief"]["context_hash"].as_str().is_some(), "retry must persist valid brief state: {w1_st}");
}

#[test]
fn d1_brief_state_rollback_strict_lock_and_transient_anchor_recovery() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let mut mcp = zt.mcp();

    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@book{Guard2025, title={Guard}, author={G}, year={2025}}","title":"Guard Book","body":"Root."}));
    let g1 = mcp.call("create_successor", json!({"at":"Guard2025","kind":"direct","type":"idea","title":"第 1 组","body":"分组锚点正文。"}))["address"].as_str().unwrap().to_string();
    let m1 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"formal","title":"Model 1","body":"**问题**：待写。\n\n来源：[[Guard2025]] §1"}))["address"].as_str().unwrap().to_string();
    let m2 = mcp.call("create_successor", json!({"at":g1,"kind":"side","type":"model","level":"formal","title":"Model 2","body":"**问题**：待写。\n\n来源：[[Guard2025]] §1"}))["address"].as_str().unwrap().to_string();

    let staging = zt._dir.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(
        staging.join("manifest.json"),
        json!({"citation_key": "Guard2025", "groups": [{"n": 1, "id": "g001", "anchor": g1}]}).to_string(),
    ).unwrap();

    // 1. Seed initial state on w1 (simulate resumed brief where a previous model already incremented seq)
    let w1 = staging.join("models/b1");
    let res_seed = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-Work", w1.to_str().unwrap(), "-Models", &m1],
        &[],
    );
    assert!(res_seed.status.success(), "seed brief: {}", String::from_utf8_lossy(&res_seed.stderr));
    let before_state = std::fs::read_to_string(w1.join("state.json")).unwrap();
    let before_val: Value = serde_json::from_str(&before_state).unwrap();
    let before_seq = before_val["seq"].as_u64().unwrap();

    // Remove model m1 body from work or run with m2 appended on a double-bump proxy so both attempts hit read_view_changed
    let proxy_js = zt._dir.path().join("guard_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("guard_proxy.cmd");
    let state_file = zt._dir.path().join("guard_state.json");
    std::fs::write(&state_file, json!({"mode": "double_bump", "bumps": 0, "anchor_failed": false}).to_string()).unwrap();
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
let own = 2000000;
const ask = m => new Promise(res => {{ waiting.set(m.id, res); real.stdin.write(JSON.stringify(m) + '\n'); }});
readline.createInterface({{ input: process.stdin }}).on('line', async line => {{
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) {{ real.stdin.write(line + '\n'); return; }}
  const tool = msg.method === 'tools/call' ? msg.params?.name : null;
  const cfg = JSON.parse(fs.readFileSync({:?}, 'utf8'));
  if (tool === 'get_cards' && cfg.mode === 'fail_lock_preflight' && msg.params?.arguments?.addresses?.length === 1) {{
    process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: msg.id, result: {{ isError: true, content: [{{ type: 'text', text: 'transient preflight error' }}] }} }}) + '\n');
    return;
  }}
  if (tool === 'get_card' && msg.params?.arguments?.at === {:?} && cfg.mode === 'transient_anchor' && !cfg.anchor_failed) {{
    cfg.anchor_failed = true;
    fs.writeFileSync({:?}, JSON.stringify(cfg));
    process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: msg.id, result: {{ isError: true, content: [{{ type: 'text', text: 'transient get_card error' }}] }} }}) + '\n');
    return;
  }}
  const reply = await ask(msg);
  if (tool === 'get_cards' && cfg.mode === 'return_locked' && (reply.result?.structuredContent || reply.result?.content?.[0]?.text)) {{
    const body = reply.result.structuredContent || JSON.parse(reply.result.content[0].text);
    if (Array.isArray(body.cards) && body.cards[0]?.address === 'Guard2025') {{
      body.cards[0].lock = {{ lock_id: 99, tree: 'Guard2025', since: '2026-01-01T00:00:00Z' }};
      reply.result.content[0].text = JSON.stringify(body);
      reply.result.structuredContent = body;
    }}
  }}
  if (tool === 'export_titles' && cfg.mode === 'double_bump') {{
    cfg.bumps += 1;
    fs.writeFileSync({:?}, JSON.stringify(cfg));
    await ask({{ jsonrpc: '2.0', id: own++, method: 'tools/call', params: {{ name: 'create_literature', arguments: {{ workspace: 'agent', bibtex: `@article{{BumpExtra${{cfg.bumps}}, title={{Extra}}, author={{E}}, year={{2025}}}}`, title: `Extra ${{cfg.bumps}}`, body: 'Extra.' }} }} }});
  }}
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            state_file.to_string_lossy(),
            g1,
            state_file.to_string_lossy(),
            state_file.to_string_lossy(),
        ),
    ).unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    // 2. Two view changes across both attempts must fail AND restore pre-attempt state.json cleanly
    let b_double = zt._dir.path().join("batches_double.json");
    std::fs::write(&b_double, json!([{"work": w1, "models": [m1, m2]}]).to_string()).unwrap();
    let res_double = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", b_double.to_str().unwrap()],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(!res_double.status.success(), "double view_changed must fail: {}", String::from_utf8_lossy(&res_double.stdout));
    let double_combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&res_double.stdout),
        String::from_utf8_lossy(&res_double.stderr)
    );
    assert!(double_combined.contains("read_view_changed"), "expected read_view_changed failure, got: {double_combined}");
    let cfg_after_double: Value = serde_json::from_str(&std::fs::read_to_string(&state_file).unwrap()).unwrap();
    assert_eq!(cfg_after_double["bumps"].as_u64(), Some(2), "both attempts must have observed export_titles: {cfg_after_double}");
    let after_rollback = std::fs::read_to_string(w1.join("state.json")).unwrap();
    let after_val: Value = serde_json::from_str(&after_rollback).unwrap();
    assert_eq!(after_val["seq"].as_u64().unwrap(), before_seq, "state.json seq must roll back on rejected brief attempts");
    assert_eq!(after_rollback, before_state, "state.json bytes must be restored identically on read_view_changed abort");

    // 3. Single transient lock preflight failure must fail closed (preflight_strict) instead of caching unlocked
    std::fs::write(&state_file, json!({"mode": "fail_lock_preflight", "bumps": 0, "anchor_failed": false}).to_string()).unwrap();
    let w_lock = staging.join("models/block");
    let b_lock = zt._dir.path().join("batches_lock.json");
    std::fs::write(&b_lock, json!([{"work": w_lock, "models": [m1]}]).to_string()).unwrap();
    let res_pf = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", b_lock.to_str().unwrap()],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(!res_pf.status.success(), "transient preflight read error must fail closed via preflight_strict");
    let pf_combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&res_pf.stdout),
        String::from_utf8_lossy(&res_pf.stderr)
    );
    assert!(pf_combined.contains("cannot verify Lock state"), "expected preflight_strict failure, got: {pf_combined}");

    // 4. Locked book explicitly refuses cleanly via preflight_strict (after prior transient error never cached unlocked)
    std::fs::write(&state_file, json!({"mode": "return_locked", "bumps": 0, "anchor_failed": false}).to_string()).unwrap();
    let res_locked = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", b_lock.to_str().unwrap()],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(!res_locked.status.success(), "locked tree must refuse brief");
    let out_locked = last_json(&res_locked);
    assert_eq!(out_locked["batches"][0]["status"], "locked", "{out_locked}");

    // 5. Transient get_card anchor failure on model 1 must NOT poison anchor_cards cache for model 2
    std::fs::write(&state_file, json!({"mode": "transient_anchor", "bumps": 0, "anchor_failed": false}).to_string()).unwrap();
    let w_anc = staging.join("models/banc");
    let b_anc = zt._dir.path().join("batches_anc.json");
    std::fs::write(&b_anc, json!([{"work": w_anc, "models": [m1, m2]}]).to_string()).unwrap();
    let res_anc = zt.digest_with_env(
        &["model", "-Step", "brief", "-Staging", staging.to_str().unwrap(), "-BatchesFile", b_anc.to_str().unwrap()],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(res_anc.status.success(), "anchor recovery batch failed: {}", String::from_utf8_lossy(&res_anc.stderr));
    let slug = |m: &str| m.replace(['/', '|'], "_");
    let m2_ctx = std::fs::read_to_string(w_anc.join(slug(&m2)).join("context.md")).unwrap();
    assert!(m2_ctx.contains("分组锚点正文。"), "model 2 must still receive real anchor block after model 1 transient get_card error: {m2_ctx}");
}
