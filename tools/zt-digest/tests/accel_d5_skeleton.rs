//! Integration parity, chunking, RPC-count, and crash-recovery tests for D5 (`math-skeleton-apply`).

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

fn setup_math_book(zt: &Zt, key: &str, ch1_units: usize, ch2_units: usize) -> (PathBuf, Value) {
    let mut md = String::from("# 第 1 章\n\n导言段落。\n\n");
    for i in 1..=ch1_units {
        md.push_str(&format!("定义 1.{i}：设空间 $X_{i}$ 满足第 {i} 条基本公理与拓扑性质。\n\n"));
    }
    if ch2_units > 0 {
        md.push_str("# 第 2 章\n\n第二章导言。\n\n");
        for i in 1..=ch2_units {
            md.push_str(&format!("定理 2.{i}：对于任意实数 $y_{i}$ 均存在唯一紧致支撑。\n\n"));
        }
    }
    md.push_str("# 参考\n\n参考文献。\n");
    let source = zt._dir.path().join(format!("{key}.md"));
    std::fs::write(&source, md).unwrap();
    let options = zt._dir.path().join(format!("{key}_options.json"));
    std::fs::write(&options, json!({"terms": false, "models": true}).to_string()).unwrap();
    let out = zt._dir.path().join(format!("out_{key}"));
    zt.digest_json(&[
        "prepare",
        "-Out", out.to_str().unwrap(),
        "-CitationKey", key,
        "-Source", source.to_str().unwrap(),
        "-BibTeX", &format!("@book{{{key},title={{Math Skeleton Test}},author={{Rudin}},year={{2026}}}}"),
        "-StartHeading", "第 1 章",
        "-EndHeading", "参考",
        "-MinUnitChars", "1",
        "-NoFigures",
        "-Variant", "math",
        "-RunOptions", options.to_str().unwrap(),
        "-Apply",
    ]);
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(out.join("manifest.json")).unwrap()).unwrap();
    let mut index_units = Vec::new();
    let mut chapters = Vec::new();
    let mut g_idx = 0usize;
    for (c_num, (ch_id, ch_name, sec_name, prefix, form, count)) in [
        ("ch1", "第 1 章", "s01.md", "1", "definition", ch1_units),
        ("ch2", "第 2 章", "s02.md", "2", "theorem", ch2_units),
    ].into_iter().enumerate() {
        if count == 0 {
            continue;
        }
        let g = manifest["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|grp| grp["sections"].as_array().unwrap().iter().any(|x| x.as_str() == Some(sec_name)))
            .expect("group owning section");
        let group_n = g["n"].as_u64().unwrap();
        chapters.push(json!({"id": ch_id, "name": ch_name, "ranges": [{"section": sec_name}]}));
        for i in 1..=count {
            g_idx += 1;
            let line = 3 + (i - 1) * 2;
            index_units.push(json!({
                "id": format!("{prefix}.{i}"),
                "section": sec_name,
                "line": line,
                "end": line,
                "group": group_n,
                "chapter_id": ch_id,
                "chapter": ch_name,
                "form": form,
                "level": "formal",
                "name": format!("条文 {prefix}.{i}"),
            }));
        }
        let _ = c_num;
    }
    let _ = g_idx;
    let index_json = json!({
        "schema_version": 1,
        "projection_hash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "projection": {"chapters": chapters, "leaves": []},
        "units": index_units,
        "others": [],
    });
    std::fs::create_dir_all(out.join("math")).unwrap();
    std::fs::write(out.join("math/index.json"), serde_json::to_string_pretty(&index_json).unwrap()).unwrap();
    (out, index_json)
}

#[test]
fn d5_skeleton_uses_chunked_apply_batch_and_writes_theory_links() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    // 70 units across 2 printed chapters (> 64 single apply_batch chunk!)
    let (out, index_json) = setup_math_book(&zt, "MathSkel", 35, 35);
    assert_eq!(index_json["units"].as_array().unwrap().len(), 70);

    let trace_path = zt._dir.path().join("skeleton_trace.jsonl");
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let skel_out = zt.digest_with_env(
        &["math", "-Step", "skeleton", "-Staging", out.to_str().unwrap(), "-Apply"],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace_path.to_str().unwrap()),
        ],
    );
    assert!(skel_out.status.success(), "math skeleton failed: {}\n{}", String::from_utf8_lossy(&skel_out.stdout), String::from_utf8_lossy(&skel_out.stderr));
    let skel = last_json(&skel_out);
    assert_eq!(skel["ok"], json!(true), "{skel}");
    assert_eq!(skel["created"], json!(70), "{skel}");

    // D5 assertions: zero individual create_successor calls; apply_batch chunks of <= 64 items
    let trace = read_trace(&trace_path);
    assert_eq!(count_tool(&trace, "create_successor"), 0, "step_skeleton must use apply_batch, not sequential create_successor: {trace:?}");
    let batch_calls: Vec<&Value> = trace.iter().filter(|e| e["tool"] == "apply_batch").collect();
    assert!(batch_calls.len() >= 3, "expected >= 3 apply_batch calls (2 unit chunks + 1 theory chunk): {batch_calls:?}");
    for call in &batch_calls {
        let count = call["item_count"].as_u64().unwrap_or(0);
        assert!(count >= 1 && count <= 64, "apply_batch chunk violated 1..=64 limit: {call}");
    }

    // Verify units.json addresses and Theory cards linking all unit addresses
    let units_doc: Value = serde_json::from_str(&std::fs::read_to_string(out.join("math/units.json")).unwrap()).unwrap();
    let units = units_doc["units"].as_array().unwrap();
    assert_eq!(units.len(), 70);
    assert!(units.iter().all(|u| u["address"].as_str().is_some_and(|a| a.starts_with("MathSkel/"))));
    let theories = units_doc["theories"].as_array().unwrap();
    assert_eq!(theories.len(), 2, "expected 2 chapter theory cards: {units_doc}");
    let mut mcp = zt.mcp();
    for th in theories {
        let addr = th["address"].as_str().unwrap();
        let card = mcp.call("get_card", json!({"at": addr}));
        let body = card["body"].as_str().unwrap();
        for uaddr in th["units"].as_array().unwrap() {
            assert!(body.contains(&format!("[[{}]]", uaddr.as_str().unwrap())), "theory {addr} missing link to {uaddr}: {body}");
        }
    }

    // Verify owned-gNN.txt and src-gNN.txt logs have exact counts without duplicates
    let owned1: Vec<String> = std::fs::read_to_string(out.join("owned-g01.txt")).unwrap().lines().map(str::to_string).collect();
    let owned2: Vec<String> = std::fs::read_to_string(out.join("owned-g02.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(owned1.len(), 35);
    assert_eq!(owned2.len(), 35);
    let src1: Vec<String> = std::fs::read_to_string(out.join("src-g01.txt")).unwrap().lines().map(str::to_string).collect();
    let src2: Vec<String> = std::fs::read_to_string(out.join("src-g02.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(src1.len(), 35);
    assert_eq!(src2.len(), 35);
}

#[test]
fn d5_skeleton_crash_recovery_adopts_orphans_reconciles_logs_and_is_idempotent() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let (out, index_json) = setup_math_book(&zt, "MathRec", 6, 0);
    let units = index_json["units"].as_array().unwrap();
    assert_eq!(units.len(), 6);

    // Simulate a crash mid-skeleton before `math/units.json` is written:
    // Units 0 and 1 were committed to the archive, AND owned-g01.txt/src-g01.txt have
    // a stale duplicated entry alongside a legitimate non-unit card line (`MathRec/1|z`).
    let mut mcp = zt.mcp();
    let mut orphan_addrs = Vec::new();
    for u in &units[0..2] {
        let uid = u["id"].as_str().unwrap();
        let src = format!("sections/{}:{}-{}", u["section"].as_str().unwrap(), u["line"], u["end"]);
        let res = mcp.call("create_successor", json!({
            "at": "MathRec/1", "kind": "side", "type": "model",
            "form": u["form"], "level": u["level"],
            "title": format!("{uid}：待写"),
            "body": format!("**陈述**：待写。\n\n来源：[[MathRec]] {uid}（`{src}`）")
        }));
        orphan_addrs.push((res["address"].as_str().unwrap().to_string(), src));
    }
    drop(mcp);
    std::fs::write(
        out.join("owned-g01.txt"),
        format!("MathRec/1|z\n{}\n{}\n", orphan_addrs[0].0, orphan_addrs[0].0),
    ).unwrap();
    std::fs::write(
        out.join("src-g01.txt"),
        format!("MathRec/1|z\tsections/s01.md:1-1\n{}\t{}\n{}\t{}\n", orphan_addrs[0].0, orphan_addrs[0].1, orphan_addrs[0].0, orphan_addrs[0].1),
    ).unwrap();

    // Recovery run under trace: must adopt 0..2, write ONLY 2..6 (4 items in 1 apply_batch) + 1 theory card, and deduplicate logs!
    let trace_path = zt._dir.path().join("recover_trace.jsonl");
    let path_env = format!(
        "{};{}",
        program.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let seam = seam_cmd();
    let rec = zt.digest_with_env(
        &["math", "-Step", "skeleton", "-Staging", out.to_str().unwrap(), "-Apply"],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace_path.to_str().unwrap()),
        ],
    );
    assert!(rec.status.success(), "recovery failed: {}\n{}", String::from_utf8_lossy(&rec.stdout), String::from_utf8_lossy(&rec.stderr));
    let rec_json = last_json(&rec);
    assert_eq!(rec_json["created"], json!(4), "only the 4 uncreated units should be written: {rec_json}");
    let trace = read_trace(&trace_path);
    assert_eq!(count_tool(&trace, "create_successor"), 0);
    let counts: Vec<u64> = trace.iter().filter(|e| e["tool"] == "apply_batch").map(|e| e["item_count"].as_u64().unwrap()).collect();
    assert_eq!(counts, vec![4, 1], "expected 1 batch of 4 units + 1 batch of 1 theory card: {trace:?}");

    // owned-g01.txt & src-g01.txt must contain non-unit line `MathRec/1|z` + 6 unique unit lines (0 duplicates!)
    let owned: Vec<String> = std::fs::read_to_string(out.join("owned-g01.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(owned.len(), 7, "1 non-unit line + 6 deduplicated unit lines: {owned:?}");
    assert!(owned.contains(&"MathRec/1|z".to_string()));
    assert_eq!(owned.iter().filter(|a| *a == &orphan_addrs[0].0).count(), 1);
    let src_lines: Vec<String> = std::fs::read_to_string(out.join("src-g01.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(src_lines.len(), 7, "1 non-unit src line + 6 deduplicated unit src lines: {src_lines:?}");

    // Re-running is 100% idempotent (0 writes)
    let trace2_path = zt._dir.path().join("idempotent_trace.jsonl");
    let idem = zt.digest_with_env(
        &["math", "-Step", "skeleton", "-Staging", out.to_str().unwrap(), "-Apply"],
        &[
            ("PATH", &path_env),
            ("ZT_CHECK_ZT", seam.to_str().unwrap()),
            ("ZT_TRACE_TOOLS", trace2_path.to_str().unwrap()),
        ],
    );
    assert!(idem.status.success());
    let trace2 = read_trace(&trace2_path);
    assert_eq!(count_tool(&trace2, "apply_batch"), 0);
    assert_eq!(count_tool(&trace2, "create_successor"), 0);
}

#[test]
fn d5_skeleton_per_chunk_reconcile_survives_mid_batch_drop_and_preserves_stable_op_keys() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    // 66 units in ch1: chunk 1 commits 64, chunk 2 commits remaining 2.
    let (out, index_json) = setup_math_book(&zt, "MathDrop", 66, 0);
    assert_eq!(index_json["units"].as_array().unwrap().len(), 66);

    // Custom proxy records submitted op_keys and intentionally fails the SECOND apply_batch call once!
    let proxy_js = zt._dir.path().join("drop_chunk2_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("drop_chunk2_proxy.cmd");
    let log_file = zt._dir.path().join("chunk_drop_log.json");
    std::fs::write(&log_file, json!({"apply_calls": 0, "dropped": false, "op_keys": []}).to_string()).unwrap();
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
  if (tool === 'apply_batch' && Array.isArray(msg.params?.arguments?.items)) {{
    const st = JSON.parse(fs.readFileSync({:?}, 'utf8'));
    st.apply_calls += 1;
    st.op_keys.push(msg.params.arguments.items.map(i => i.op_key));
    if (st.apply_calls === 2 && !st.dropped) {{
      st.dropped = true;
      fs.writeFileSync({:?}, JSON.stringify(st));
      process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: msg.id, result: {{ isError: true, content: [{{ type: 'text', text: 'simulated chunk-2 transport drop' }}] }} }}) + '\n');
      return;
    }}
    fs.writeFileSync({:?}, JSON.stringify(st));
  }}
  const reply = await ask(msg);
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            log_file.to_string_lossy(),
            log_file.to_string_lossy(),
            log_file.to_string_lossy(),
        ),
    )
    .unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    // 1. Run 1 drops on chunk 2 after chunk 1 (64 items) commits!
    let run1 = zt.digest_with_env(
        &["math", "-Step", "skeleton", "-Staging", out.to_str().unwrap(), "-Apply"],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(!run1.status.success(), "chunk-2 failure must fail skeleton run 1");

    // Verify per-chunk reconciliation ALREADY flushed all 64 committed chunk-1 addresses to owned-g01.txt & src-g01.txt!
    let owned_mid: Vec<String> = std::fs::read_to_string(out.join("owned-g01.txt")).unwrap().lines().map(str::to_string).collect();
    let src_mid: Vec<String> = std::fs::read_to_string(out.join("src-g01.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(owned_mid.len(), 64, "A17: all 64 chunk-1 addresses must be reconciled immediately before chunk-2 drop: {}", owned_mid.len());
    assert_eq!(src_mid.len(), 64, "A17: all 64 chunk-1 src lines must be reconciled immediately before chunk-2 drop: {}", src_mid.len());

    // 2. Run 2 retries: commits ONLY the remaining 2 units with exact stable op_keys item-000064 & item-000065!
    let run2 = zt.digest_with_env(
        &["math", "-Step", "skeleton", "-Staging", out.to_str().unwrap(), "-Apply"],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(run2.status.success(), "recovery run 2 failed: {}\n{}", String::from_utf8_lossy(&run2.stdout), String::from_utf8_lossy(&run2.stderr));
    let log_val: Value = serde_json::from_str(&std::fs::read_to_string(&log_file).unwrap()).unwrap();
    let op_batches = log_val["op_keys"].as_array().unwrap();
    // Call 0 = 64 items, Call 1 = dropped 2 items, Call 2 = retried 2 items, Call 3 = 1 theory card
    assert_eq!(op_batches.len(), 4, "expected 4 apply_batch calls across run1+run2: {log_val}");
    assert_eq!(op_batches[1], op_batches[2], "A18: retried chunk-2 units must keep identical immutable op_keys: {log_val}");
    assert!(op_batches[2][0].as_str().unwrap().contains("MathDrop-"), "op_key must bind book key: {log_val}");
    assert!(op_batches[2][0].as_str().unwrap().ends_with("/item-000064"));
    assert!(op_batches[2][1].as_str().unwrap().ends_with("/item-000065"));

    let owned_final: Vec<String> = std::fs::read_to_string(out.join("owned-g01.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(owned_final.len(), 66, "final owned-g01.txt must contain all 66 unique units");
}

#[test]
fn d5_skeleton_splits_chunks_at_1mib_authored_bytes_independent_of_64_item_cap() {
    let Some(program) = zt_program() else {
        panic!("zt binary is required for integration test");
    };
    let zt = Zt::new(program.clone());
    let (out, mut index_json) = setup_math_book(&zt, "MathBytes", 2, 2);
    // Pad all 4 units across 2 printed chapters with 400 KiB names:
    // - Single unit call ~400 KiB (< 1 MiB), 4 units split into [2, 2] chunks (~800 KiB <= 1 MiB each).
    // - Each chapter Theory card links 2 units (~800 KiB < 1 MiB), so 2 Theory cards split into [1, 1] chunks!
    let big_pad = "a".repeat(400_000);
    for u in index_json["units"].as_array_mut().unwrap() {
        u["name"] = json!(big_pad);
    }
    std::fs::write(out.join("math/index.json"), serde_json::to_string(&index_json).unwrap()).unwrap();

    // Proxy intercepts `apply_batch` to record item counts & respond with synthetic allocated addresses
    // and matching `get_cards` during `verify_identified` (so 1 MiB chunking runs end-to-end without DB bloat).
    let proxy_js = zt._dir.path().join("bytes_cap_proxy.mjs");
    let proxy_cmd = zt._dir.path().join("bytes_cap_proxy.cmd");
    let counts_file = zt._dir.path().join("bytes_chunk_counts.json");
    std::fs::write(&counts_file, "[]").unwrap();
    std::fs::write(
        &proxy_js,
        format!(
            r#"import {{ spawn }} from 'node:child_process';
import crypto from 'node:crypto';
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
const created = new Map();
let seq = 100;
readline.createInterface({{ input: process.stdin }}).on('line', async line => {{
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.id === undefined) {{ real.stdin.write(line + '\n'); return; }}
  const tool = msg.method === 'tools/call' ? msg.params?.name : null;
  const args = msg.params?.arguments || {{}};
  if (tool === 'apply_batch' && Array.isArray(args.items)) {{
    const counts = JSON.parse(fs.readFileSync({:?}, 'utf8'));
    counts.push(args.items.length);
    fs.writeFileSync({:?}, JSON.stringify(counts));
    const results = args.items.map((item) => {{
      const addr = `MathBytes/1|x${{seq++}}`;
      const typ = item.arguments.type || 'model';
      const lvl = item.arguments.level || null;
      const frm = item.arguments.form || null;
      const cardObj = {{
        address: addr,
        card_id: `mock-${{addr}}`,
        workspace: 'agent',
        title: item.arguments.title,
        body: item.arguments.body,
        type: typ,
        level: lvl,
        form: frm,
        facet: null, emphasis: null, hub_level: null, bibtex: null, term: null
      }};
      created.set(addr, cardObj);
      const canon = {{
        bibtex: null,
        body: cardObj.body,
        emphasis: null,
        facet: null,
        form: cardObj.form,
        hub_level: null,
        level: typ === 'model' ? cardObj.level : null,
        title: cardObj.title,
        type: typ
      }};
      const fp = crypto.createHash('sha256').update(JSON.stringify(canon)).digest('hex');
      return {{ client_ref: item.client_ref, op_key: item.op_key, replayed: false, result: {{ address: addr, after_fingerprint: fp }} }};
    }});
    process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: msg.id, result: {{ content: [{{ type: 'text', text: JSON.stringify({{ results }}) }}] }} }}) + '\n');
    return;
  }}
  if (tool === 'get_cards' && Array.isArray(args.addresses) && args.addresses.some(a => created.has(a))) {{
    const cards = args.addresses.map(a => created.get(a)).filter(Boolean);
    if (cards.length === args.addresses.length) {{
      const metaReply = await ask({{ jsonrpc: '2.0', id: `meta-${{msg.id}}`, method: 'tools/call', params: {{ name: 'get_cards', arguments: {{ addresses: [], view: 'text' }} }} }});
      const meta = metaReply.result.structuredContent || JSON.parse(metaReply.result.content[0].text);
      process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: msg.id, result: {{ content: [{{ type: 'text', text: JSON.stringify({{ cards, missing: [], complete: true, archive_revision: meta.archive_revision, archive_identity: meta.archive_identity }}) }}] }} }}) + '\n');
      return;
    }}
  }}
  const reply = await ask(msg);
  process.stdout.write(JSON.stringify(reply) + '\n');
}});
"#,
            program.to_string_lossy(),
            counts_file.to_string_lossy(),
            counts_file.to_string_lossy(),
        ),
    )
    .unwrap();
    std::fs::write(&proxy_cmd, format!("@node \"{}\" %*\r\n", proxy_js.display())).unwrap();

    let res = zt.digest_with_env(
        &["math", "-Step", "skeleton", "-Staging", out.to_str().unwrap(), "-Apply"],
        &[("ZT_CHECK_ZT", proxy_cmd.to_str().unwrap())],
    );
    assert!(res.status.success(), "1 MiB chunked skeleton failed: {}\n{}", String::from_utf8_lossy(&res.stdout), String::from_utf8_lossy(&res.stderr));
    let counts: Vec<u64> = serde_json::from_str(&std::fs::read_to_string(&counts_file).unwrap()).unwrap();
    // Units: 4 items @ ~400 KiB -> [2, 2]; Theories: 2 items @ ~800 KiB -> [1, 1]
    assert_eq!(counts, vec![2, 2, 1, 1], "4x ~400 KiB units + 2x ~800 KiB theories must split at <= 1 MiB into [2, 2, 1, 1]: {counts:?}");
}
