//! Integration parity, RPC-count, and fault-injection tests for D2 (`cards:start` / `ArchiveCheckCache`).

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

fn last_json(output: &Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .rfind(|l| l.trim_start().starts_with('{'))
        .unwrap_or_else(|| panic!("no JSON line in stdout: {text}\nstderr: {}", String::from_utf8_lossy(&output.stderr)));
    serde_json::from_str(line).expect("valid JSON line")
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

fn setup_three_groups(zt: &Zt) -> (PathBuf, Vec<Vec<String>>) {
    let mut mcp = zt.mcp();
    // Create an agent register so declared_register_parts is exercised
    let topic = mcp.call("create_topic", json!({"workspace":"agent","title":"词条分册与注册表","body":"词条分册根目录。"}));
    let topic_root = topic["address"].as_str().unwrap().to_string();
    let reg_part = mcp.call("create_successor", json!({"at":topic_root,"kind":"direct","type":"idea","title":"分册 A-Z","body":format!("- 概念：[[{topic_root}]]")}))["address"].as_str().unwrap().to_string();
    mcp.call("create_successor", json!({"at":reg_part,"kind":"side","type":"hub","level":"register","title":"概念注册表","body":format!("## 词条\n\n- 概念：[[{topic_root}]]\n\n## 词条分册\n\n- A-Z：[[{reg_part}]]") }));

    // Prepare 3-group book
    let source = zt._dir.path().join("book.md");
    std::fs::write(
        &source,
        "# 第一章\n\n第一组讨论融资约束。企业投资受现金流影响。\n\n# 第二章\n\n第二组讨论技术进步。研发投入提高长期增长率。\n\n# 第三章\n\n第三组讨论要素份额。资本深化改变劳动收入比重。\n\n# 参考\n\n参考文献。\n",
    ).unwrap();
    let options = zt._dir.path().join("options.json");
    std::fs::write(&options, json!({"terms": false}).to_string()).unwrap();
    let out = zt._dir.path().join("out");
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", "CardsBook",
        "-Source", source.to_str().unwrap(),
        "-BibTeX", "@book{CardsBook,title={Cards Acceleration Test},author={Tester},year={2026}}",
        "-StartHeading", "第一章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "econ",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);

    // Finish all 3 digest groups so cards/g001..g003@1 become ready
    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "digest", "-Take", "3", "-Owner", "setup",
    ]);
    let units = claimed["units"].as_array().unwrap();
    assert_eq!(units.len(), 3);
    let mut start_pairs = Vec::new();
    for u in units {
        start_pairs.push(format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap()));
    }
    let started = zt.digest_json(&[
        "group-start", "-Out", out.to_str().unwrap(), "-Units", &start_pairs.join(","),
    ]);
    let start_results = started["results"].as_array().unwrap();
    let mut owned_per_group = Vec::new();
    for (idx, sr) in start_results.iter().enumerate() {
        let g = idx + 1;
        let job: Value = serde_json::from_str(&std::fs::read_to_string(sr["job"].as_str().unwrap()).unwrap()).unwrap();
        let anchor = format!("CardsBook/{g}");
        let mut calls = vec![
            json!({
                "tool": "edit_card",
                "arguments": {
                    "at": anchor,
                    "title": format!("第 {g} 组锚点"),
                    "body": format!("第 {g} 组锚点正文足够长以便通过检查。本组讨论第 {g} 章的核心内容。"),
                    "base_fingerprint": job["inputs"]["anchor"]["fingerprint"]
                }
            }),
            json!({
                "tool": "create_successor",
                "arguments": {
                    "at": anchor,
                    "kind": "side",
                    "title": format!("第 {g} 组结论"),
                    "body": format!("第 {g} 章给出核心机制。第一个事实说明因果链条。第二个事实补充稳健性。来源：[[{anchor}]]")
                }
            }),
        ];
        if g == 1 {
            // Deliberate R22 / short-idea fault so zt-check reports a fault to match uncached parity!
            calls.push(json!({
                "tool": "create_successor",
                "arguments": {
                    "at": anchor,
                    "kind": "side",
                    "title": "过短并带裸公式",
                    "body": format!("含未闭合公式 $x 和过短正文。来源：[[{anchor}]]")
                }
            }));
        }
        let draft = json!({
            "schema_version": 1,
            "unit": sr["unit"],
            "token": sr["token"],
            "input_hash": sr["input_hash"],
            "disposition": "cards",
            "calls": calls
        });
        let draft_path = sr["draft"].as_str().unwrap();
        std::fs::write(draft_path, draft.to_string()).unwrap();
    }
    let finished = zt.digest_json(&[
        "group-finish", "-Out", out.to_str().unwrap(), "-Units", &start_pairs.join(","),
    ]);
    assert_eq!(finished["done"], 3, "{finished}");
    for g in 1..=3 {
        let owned = std::fs::read_to_string(out.join(format!("owned-g{g:02}.txt"))).unwrap();
        owned_per_group.push(owned.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect());
    }
    (out, owned_per_group)
}

#[test]
fn d2_finish_batch_drain_layer_matches_uncached_faults_and_caches_archive_reads() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let (out, owned_per_group) = setup_three_groups(&zt);

    // Uncached baseline via `zt-check` (one unit at a time)
    let mut expected_faults: Vec<Vec<String>> = vec![Vec::new(); 3];
    let zt_check_manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zt-check/Cargo.toml");
    let build_chk = Command::new("cargo")
        .args(["build", "--quiet", "--manifest-path", zt_check_manifest.to_str().unwrap(), "--bin", "zt-check"])
        .status()
        .expect("build zt-check");
    assert!(build_chk.success());
    let zt_check_exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zt-check/target/debug/zt-check.exe");
    for g in 1..=3 {
        let owned_csv = owned_per_group[g - 1].join(",");
        let chk_out = Command::new(&zt_check_exe)
            .args(["--cards", &owned_csv, "--book", "CardsBook"])
            .env("ZT_CONFIG_DIR", &zt.config)
            .env("ZT_GUI_PORT", "0")
            .env("ZT_CHECK_ZT", &program)
            .output()
            .expect("run zt-check");
        assert!(chk_out.status.code().is_some_and(|c| c == 0 || c == 1), "zt-check failed: {}", String::from_utf8_lossy(&chk_out.stderr));
        let lines: Vec<String> = String::from_utf8_lossy(&chk_out.stdout)
            .lines()
            .map(|l| l.trim_end_matches('\r').to_string())
            .filter(|l| !l.is_empty() && !l.starts_with("faults:") && !l.contains("(advisory)"))
            .collect();
        expected_faults[g - 1] = lines;
    }
    assert!(!expected_faults[0].is_empty(), "group 1 must have a fault to verify parity");

    // Now run `finish-batch -Layer cards -All` through `seam-zt-mcp.cmd` with `ZT_TRACE_TOOLS`!
    let trace_path = zt._dir.path().join("cards_trace.jsonl");
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let fb = zt.digest_with_env(
        &["finish-batch", "-Out", out.to_str().unwrap(), "-Layer", "cards", "-All", "-Owner", "swarm-cards"],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace_path.to_str().unwrap()),
        ],
    );
    assert!(fb.status.success(), "finish-batch failed: {}\n{}", String::from_utf8_lossy(&fb.stdout), String::from_utf8_lossy(&fb.stderr));
    let fb_json = last_json(&fb);
    assert_eq!(fb_json["done"], 3, "{fb_json}");

    // Fault-for-fault parity across all 3 groups
    for g in 1..=3 {
        let check_json: Value = serde_json::from_str(
            &std::fs::read_to_string(out.join(format!("cards-check-g{g:03}.json"))).unwrap(),
        ).unwrap();
        let actual: Vec<String> = check_json["self_check"]["faults"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert_eq!(actual, expected_faults[g - 1], "group {g} faults must match uncached zt-check");
    }

    // The three Literature checks share one tree projection and one register read per Workspace.
    let trace = read_trace(&trace_path);
    assert_eq!(count_tool(&trace, "export_titles"), 0, "Literature checks need no global titles: {trace:?}");
    assert_eq!(count_tool(&trace, "get_tree"), 1, "get_tree called once across 3 cards units: {trace:?}");
    assert_eq!(count_tool(&trace, "get_register"), 2, "get_register called once per workspace across 3 cards units: {trace:?}");
}

#[test]
fn d2_finish_batch_detects_mid_check_revision_bump_and_never_uses_stale_cache() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let (out, _) = setup_three_groups(&zt);

    // Edit an unrelated Literature Card after the first scoped tree read, before forwarding its reply.
    let mut mcp = zt.mcp();
    mcp.call("create_literature", json!({"workspace":"agent","bibtex":"@book{ExtraLit, title={Extra}, author={E}, year={2026}}","title":"外部并发修改测试","body":"初始正文。"}));
    drop(mcp);

    let proxy_js = zt._dir.path().join("cards_bump_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("cards_bump_proxy.cmd");
    let flag_file = zt._dir.path().join("cards_bumped.flag");
    let trace_file = zt._dir.path().join("cards_bump_trace.jsonl");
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
  if (tool) fs.appendFileSync({:?}, JSON.stringify({{ tool }}) + '\n');
  const reply = await ask(msg);
  if (tool === 'get_tree' && !fs.existsSync({:?})) {{
    fs.writeFileSync({:?}, '1');
    const editRes = await ask({{ jsonrpc: '2.0', id: own++, method: 'tools/call', params: {{ name: 'edit_card', arguments: {{ at: 'ExtraLit', body: '并发写入的新正文。' }} }} }});
    if (editRes.error || editRes.result?.isError) throw new Error('edit failed: ' + JSON.stringify(editRes));
  }}
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            trace_file.to_string_lossy(),
            flag_file.to_string_lossy(),
            flag_file.to_string_lossy()
        ),
    ).unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    // Claim cards/g001@1 and run `finish-batch -Units`: mid-check bump invalidates the read view,
    // Check::run re-reads the tree and cards_result detects read_view_changed (`retry: 1`).
    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "cards", "-Take", "1", "-Owner", "cards-bump",
    ]);
    let u = &claimed["units"][0];
    let target = format!("{}:{}", u["id"].as_str().unwrap(), u["token"].as_i64().unwrap());
    let fb = zt.digest_with_env(
        &["finish-batch", "-Out", out.to_str().unwrap(), "-Units", &target],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(fb.status.success(), "finish-batch failed: {}", String::from_utf8_lossy(&fb.stderr));
    let fb_json = last_json(&fb);
    assert_eq!(fb_json["retry"], 1, "cards_result outer fence must detect mid-check bump: {fb_json}");
    assert!(flag_file.is_file(), "mid-check bump must have fired");
    let trace = read_trace(&trace_file);
    assert_eq!(count_tool(&trace, "export_titles"), 0, "Literature checks need no global titles: {trace:?}");
    assert!(count_tool(&trace, "get_tree") >= 2, "must re-read the tree after the mid-check bump: {trace:?}");
}

#[test]
fn d2_finish_batch_refuses_identity_swap_and_incomplete_closing_fence() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let (out, owned_per_group) = setup_three_groups(&zt);

    let claimed = zt.digest_json(&[
        "ledger", "next", "-Out", out.to_str().unwrap(),
        "-Layer", "cards", "-Take", "2", "-Owner", "cards-fence",
    ]);
    let u1 = &claimed["units"][1];
    let target1 = format!("{}:{}", u1["id"].as_str().unwrap(), u1["token"].as_i64().unwrap());

    let mode_file = zt._dir.path().join("fence_mode.json");
    let proxy_js = zt._dir.path().join("cards_fence_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("cards_fence_proxy.cmd");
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
const ask = m => new Promise(res => {{ waiting.set(m.id, res); real.stdin.write(JSON.stringify(m) + '\n'); }});
readline.createInterface({{ input: process.stdin }}).on('line', async line => {{
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) {{ real.stdin.write(line + '\n'); return; }}
  const tool = msg.method === 'tools/call' ? msg.params?.name : null;
  const args = msg.params?.arguments || {{}};
  const st = JSON.parse(fs.readFileSync({:?}, 'utf8'));
  const reply = await ask(msg);
  if (tool === 'get_tree') {{
    st.seen_tree = true;
    fs.writeFileSync({:?}, JSON.stringify(st));
  }}
  if (tool === 'get_cards' && Array.isArray(args.addresses) && args.addresses.length === 0 && st.seen_tree && (reply.result?.structuredContent || reply.result?.content?.[0]?.text)) {{
    const body = reply.result.structuredContent || JSON.parse(reply.result.content[0].text);
    if (st.mode === 'swap_identity') {{
      body.archive_identity = {{ ...body.archive_identity, id: 'swapped-other-box', archive_id: 'swapped-other-box' }};
      reply.result.content[0].text = JSON.stringify(body);
      reply.result.structuredContent = body;
    }} else if (st.mode === 'incomplete_fence') {{
      body.complete = false;
      body.missing = ['missing-fence-sentinel'];
      reply.result.content[0].text = JSON.stringify(body);
      reply.result.structuredContent = body;
    }}
  }}
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            mode_file.to_string_lossy(),
            mode_file.to_string_lossy()
        ),
    )
    .unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    // 1. Different archive_identity at identical archive_revision on closing fence must fail closed immediately in zt-check
    let zt_check_manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zt-check/Cargo.toml");
    let build_chk = Command::new("cargo")
        .args(["build", "--quiet", "--manifest-path", zt_check_manifest.to_str().unwrap(), "--bin", "zt-check"])
        .status()
        .expect("build zt-check");
    assert!(build_chk.success());
    let zt_check_exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zt-check/target/debug/zt-check.exe");
    std::fs::write(&mode_file, json!({"mode": "swap_identity", "seen_tree": false}).to_string()).unwrap();
    let swap_report = zt._dir.path().join("swap_report.json");
    let res_swap = Command::new(&zt_check_exe)
        .args(["--cards", &owned_per_group[0].join(","), "--report", swap_report.to_str().unwrap()])
        .env("ZT_CONFIG_DIR", &zt.config)
        .env("ZT_GUI_PORT", "0")
        .env("ZT_CHECK_ZT", &proxy_cmd)
        .output()
        .expect("run zt-check swap_identity");
    assert!(!res_swap.status.success(), "identity swap at same revision must fail closed: {}", String::from_utf8_lossy(&res_swap.stdout));
    let swap_combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&res_swap.stdout),
        String::from_utf8_lossy(&res_swap.stderr)
    );
    assert!(
        swap_combined.contains("changing read view") || swap_combined.contains("archive identity changed"),
        "expected read-view / identity error, got: {swap_combined}"
    );
    assert!(!out.join("cards-check-g001.json").exists(), "failed check must not persist check output");

    // 2. Incomplete closing get_cards([], "text") fence on group 2 must fail closed via cards_with_identity
    std::fs::write(&mode_file, json!({"mode": "incomplete_fence", "seen_tree": false}).to_string()).unwrap();
    let res_inc = zt.digest_with_env(
        &["finish-batch", "-Out", out.to_str().unwrap(), "-Units", &target1],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    let inc_json = last_json(&res_inc);
    assert_eq!(inc_json["done"], 0, "incomplete closing fence must never complete: {inc_json}");
    let inc_cause = inc_json["results"][0]["cause"].as_str().unwrap_or("");
    assert!(inc_cause.contains("incomplete Card read"), "expected incomplete Card read, got: {inc_json}");
    assert!(!out.join("cards-check-g002.json").exists(), "incomplete closing fence must not persist check output");
}
