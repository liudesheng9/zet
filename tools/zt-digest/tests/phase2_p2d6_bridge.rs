//! Scratch-archive Bridge planning, application, and renewal acceptance.
//! Owner: Xingtong Chen

use rusqlite::{Connection, OpenFlags, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "support/zt_program.rs"]
mod zt_program;

struct Scratch {
    root: tempfile::TempDir,
    zt: PathBuf,
    digest: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let scratch = Self {
            root: tempfile::tempdir().unwrap(),
            zt: zt_program::zt_program().expect("set ZT_TEST_ZT to the freshly built zt"),
            digest: std::env::var_os("ZT_TEST_DIGEST")
                .map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_zt-digest"))),
        };
        let archive = scratch.path("archive");
        success(scratch.command(&scratch.zt)
            .args(["config", "set", "archive_root", archive.to_str().unwrap()]).output().unwrap());
        success(scratch.command(&scratch.zt).arg("up").output().unwrap());
        let mut calls = Vec::new();
        for (key, count) in [("New2026", 3), ("Old2020", 3), ("Third2022", 1)] {
            fs::create_dir(scratch.path(key)).unwrap();
            calls.push(json!({"tool":"create_literature","arguments":{
                "bibtex":format!("@book{{{key},title={{{key}}},year={{2020}}}}"),
            }}));
            calls.push(json!({"tool":"create_successor","arguments":{
                "at":key,"title":"第一组","body":"§1 控制权与投资",
            }}));
            for i in 1..=count {
                calls.push(json!({"tool":"create_successor","arguments":{
                    "at":format!("{key}/1"),"kind":"side","title":format!("控制权和投资决策 {i}"),
                    "body":format!("控制权改变企业投资的激励。来源：[[{key}]] §1。"),
                }}));
            }
        }
        scratch.calls(&calls);
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command.env("ZT_CONFIG_DIR", self.path("config")).env("ZT_GUI_PORT", "0");
        command
    }

    fn digest(&self) -> Command {
        let mut command = self.command(&self.digest);
        command.env("ZT_CHECK_ZT", &self.zt);
        command
    }

    fn calls(&self, calls: &[Value]) {
        let file = self.path("calls.json");
        save(&file, &json!(calls));
        success(self.digest().arg("open-call").arg("-File").arg(file).output().unwrap());
    }

    fn tool_json(&self, tool: &str, arguments: Value) -> Value {
        let output = self.digest().args(["open-call", "-Tool", tool, "-Json", &arguments.to_string()])
            .output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{tool}: {stdout} {}", String::from_utf8_lossy(&output.stderr));
        let line = stdout.lines().next().unwrap().strip_prefix("0 ").unwrap();
        serde_json::from_str(line).unwrap_or_else(|err| panic!("{tool}: {line}: {err}"))
    }

    fn bridge(&self, step: &str, key: &str) -> Command {
        let mut cmd = self.digest();
        cmd.args(["bridge", "-Step", step, "-CitationKey", key, "-Staging"]).arg(self.path(key));
        if step == "lookup" {
            cmd.arg("-Work").arg(self.work(key));
        }
        cmd
    }

    fn work(&self, key: &str) -> PathBuf {
        self.path(key).join("bridge")
    }

    fn pointer(&self, key: &str) -> Value {
        load(&self.work(key).join("current.json"))
    }

    fn write_answers(&self, key: &str, pairs: &[(&str, &str)], jobs: std::ops::Range<usize>) {
        let pointer = self.pointer(key);
        let plan_path = self.work(key).join(pointer["plan_path"].as_str().unwrap());
        let plan = load(&plan_path);
        let work = if pointer["history"].as_array().unwrap().is_empty() {
            self.work(key)
        } else {
            plan_path.parent().unwrap().to_path_buf()
        };
        for (n, job) in plan["jobs"].as_array().unwrap().iter().enumerate() {
            if !jobs.contains(&n) {
                continue;
            }
            let mut sources = Vec::new();
            for source in job["sources"].as_array().unwrap() {
                let at = source.as_str().unwrap();
                let bridges: Vec<_> = pairs.iter().filter(|(carrier, _)| carrier == &at)
                    .map(|(carrier, target)| {
                        let row = plan["sources"].as_array().unwrap().iter().find(|p| p["address"] == at).unwrap();
                        assert!(row["candidates"].as_array().unwrap().iter().any(|c| c["address"] == *target));
                        json!({"carrier": carrier, "target": target, "word": "对应",
                            "sentence": format!("对应 [[{target}]]：控制权改变投资激励。"),
                            "why": "两张卡均讨论控制权和投资。"})
                    }).collect();
                let none = if bridges.is_empty() { "这个候选没有可证实的关联。" } else { "" };
                sources.push(json!({"source": at, "bridges": bridges, "none": none}));
            }
            let out = work.join("out").join(format!("{}.json", job["id"].as_str().unwrap()));
            save(&out, &json!({"schema": 1, "plan_id":plan["plan_id"],"job":job["id"],"sources":sources}));
        }
    }

    fn report(&self, key: &str, pairs: &[(&str, &str)]) -> Value {
        self.write_answers(key, pairs, 0..usize::MAX);
        let report = success(self.bridge("report", key).output().unwrap());
        assert_eq!(report["status"], "done", "{report}");
        assert_eq!(report["counts"]["new"], pairs.len());
        report
    }

    fn apply(&self, key: &str, report: &Value) -> Command {
        let mut cmd = self.bridge("apply", key);
        cmd.args(["-ReportId", report["report_id"].as_str().unwrap(), "-Accept", "all", "-Apply"]);
        cmd
    }

    fn db(&self) -> Connection {
        Connection::open_with_flags(self.path("archive/zt.sqlite3"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
    }

    fn seam(&self, cmd: &mut Command) {
        let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/book-digest/tests/seam-zt-mcp.mjs")).unwrap();
        // Extend the existing seam for this fixture's identified-write and text-read hooks.
        // Both hooks still execute against the real scratch archive through the existing server.
        let anchor = "  const reply = await ask(message)";
        assert!(source.contains(anchor));
        let dispatch = "  const tool = message.method === 'tools/call' ? message.params.name : ''";
        assert!(source.contains(dispatch));
        let source = source.replacen(dispatch, concat!(
            "  if (message.method === 'initialize' && env.BRIDGE_LEGACY) {\n",
            "    delete message.params.capabilities.experimental.ztRestrictedBatch\n",
            "    delete message.params.capabilities.experimental.ztCorpusExport\n",
            "    return send(await ask(message))\n",
            "  }\n",
            "  const tool = message.method === 'tools/call' ? message.params.name : ''",
        ), 1);
        let source = source.replacen(anchor, concat!(
            "  if (tool === 'get_tree') fs.appendFileSync(env.BRIDGE_READS, at.tree + '\\n')\n",
            "  if (tool === 'get_tree_models') fs.appendFileSync(env.BRIDGE_READS, 'models ' + at.tree + ' ' + at.heads.join(',') + '\\n')\n",
            "  if (tool === 'get_card') fs.appendFileSync(env.BRIDGE_READS, 'card ' + at.at + '\\n')\n",
            "  if (tool === 'export_corpus') {\n",
            "    fs.appendFileSync(env.BRIDGE_READS, 'corpus ' + at.profile + '\\n')\n",
            "    if (env.BRIDGE_PAGE_ROWS) at.max_rows = Number(env.BRIDGE_PAGE_ROWS)\n",
            "  }\n",
            "  if (tool === 'get_cards' || tool === 'apply_batch') {\n",
            "    const ids = at.items?.map(item => item.arguments.card_id)\n",
            "    const entry = {tool, ids, restrict:at.restrict_allow, args:process.argv.slice(2), pid:process.pid}\n",
            "    fs.appendFileSync(env.BRIDGE_SCOPES, JSON.stringify(entry) + '\\n')\n",
            "  }\n",
            "  if (tool === 'get_cards' && at.addresses.includes(env.BRIDGE_FAIL_CARD))\n",
            "    return send(fault(message.id, 'simulated Bridge endpoint RPC failure'))\n",
            "  if (tool === 'get_cards' && env.BRIDGE_UNREADABLE_AFTER_WRITE && flag(env.BRIDGE_WRITE_FLAG))\n",
            "    return send(fault(message.id, 'simulated post-write read failure'))\n",
            "  if (tool === 'apply_batch' && at.items.some(item => item.arguments.at === env.BRIDGE_RACE_CARD) && !flag(env.BRIDGE_RACE_FLAG)) {\n",
            "    fs.writeFileSync(env.BRIDGE_RACE_FLAG, '')\n",
            "    const current = (await call('get_card', { at: env.BRIDGE_RACE_CARD })).result.structuredContent\n",
            "    const edit = await call('edit_card', { at: env.BRIDGE_RACE_CARD, body: current.body + '\\n\\n并行编辑保留这句话。' })\n",
            "    if (failed(edit)) return send(fault(message.id, 'concurrent edit fixture failed'))\n",
            "  }\n",
            "  const reply = await ask(message)\n",
            "  if (tool === 'export_corpus' && at.cursor && env.BRIDGE_CORRUPT_PAGE && !failed(reply)) {\n",
            "    const value = reply.result.structuredContent\n",
            "    if (env.BRIDGE_CORRUPT_PAGE === 'total') value.total += 1\n",
            "    if (env.BRIDGE_CORRUPT_PAGE === 'duplicate') value.rows[1].card_id = value.rows[0].card_id\n",
            "    if (env.BRIDGE_CORRUPT_PAGE === 'cursor') value.next_cursor = at.cursor\n",
            "    reply.result.content = [{type:'text', text:JSON.stringify(value)}]\n",
            "  }\n",
            // The planner may reconnect on retry, so share the one-shot marker across children.
            "  if (tool === 'get_cards' && at.addresses.length && env.BRIDGE_DRIFT_REVISION && !failed(reply)) {\n",
            "    const value = reply.result.structuredContent\n",
            "    if (env.BRIDGE_DRIFT_REVISION === 'always' || !flag(env.BRIDGE_DRIFT_FLAG)) {\n",
            "      if (env.BRIDGE_DRIFT_REVISION === 'once') fs.writeFileSync(env.BRIDGE_DRIFT_FLAG, '')\n",
            "      value.archive_revision += 1\n",
            "      reply.result.content = [{type:'text', text:JSON.stringify(value)}]\n",
            "    }\n",
            "  }\n",
            "  if (tool === 'apply_batch' && !failed(reply)) fs.writeFileSync(env.BRIDGE_WRITE_FLAG, '')\n",
            "  if (tool === 'get_cards' && env.BRIDGE_CAPTURE_AT && flag(env.BRIDGE_WRITE_FLAG) && !failed(reply)) {\n",
            "    const card = reply.result.structuredContent.cards.find(card => card.address === env.BRIDGE_CAPTURE_AT)\n",
            "    if (card) fs.writeFileSync(env.BRIDGE_CAPTURE_VIEW, JSON.stringify({canonical: at.canonical_links, links: card.links, kinds: card.kinds}))\n",
            "  }\n",
            "  if (tool === 'get_cards' && flag(env.BRIDGE_WRITE_FLAG) && env.BRIDGE_REPLACED_CARD && !failed(reply)) {\n",
            "    const value = reply.result.structuredContent\n",
            "    const card = value.cards.find(card => card.address === env.BRIDGE_REPLACED_CARD)\n",
            "    if (card) card.card_id = 'replacement-id'\n",
            "    reply.result.content = [{type:'text', text:JSON.stringify(value)}]\n",
            "  }",
        ), 1).replace("spawn('zt',", "spawn(env.BRIDGE_REAL_ZT,");
        fs::write(self.path("bridge-seam.mjs"), source).unwrap();
        let wrapper = if cfg!(windows) {
            let path = self.path("bridge-seam.cmd");
            fs::write(&path, "@node \"%~dp0bridge-seam.mjs\" %*\r\n").unwrap();
            path
        } else {
            let path = self.path("bridge-seam.sh");
            fs::write(&path, "#!/bin/sh\nexec node \"$(dirname \"$0\")/bridge-seam.mjs\" \"$@\"\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            }
            path
        };
        cmd.env("ZT_CHECK_ZT", wrapper).env("BRIDGE_REAL_ZT", &self.zt)
            .env("BRIDGE_READS", self.path("reads.txt")).env("BRIDGE_RACE_FLAG", self.path("raced"))
            .env("BRIDGE_WRITE_FLAG", self.path("written")).env("BRIDGE_DRIFT_FLAG", self.path("drifted"))
            .env("BRIDGE_SCOPES", self.path("scope.jsonl"));
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = self.command(&self.zt).arg("down").output();
    }
}

fn save(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn reply(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.lines().last().unwrap_or_default())
        .unwrap_or_else(|_| panic!("stdout: {stdout}\nstderr: {}", String::from_utf8_lossy(&output.stderr)))
}

fn success(output: Output) -> Value {
    assert!(output.status.success(), "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    if String::from_utf8_lossy(&output.stdout).lines().last().is_some_and(|l| l.starts_with('{')) {
        reply(&output)
    } else {
        Value::Null
    }
}

fn sha256(path: &Path) -> String {
    let result = Command::new("node").args(["-e", concat!(
        "const fs=require('node:fs');const crypto=require('node:crypto');",
        "process.stdout.write(crypto.createHash('sha256').update(fs.readFileSync(process.argv[1])).digest('hex'));",
    )]).arg(path).output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn bridge_conflict_preserves_concurrent_carrier_edit() {
    let scratch = Scratch::new();
    success(scratch.bridge("plan", "New2026").output().unwrap());
    let carrier = "New2026/1|a";
    let report = scratch.report("New2026", &[(carrier, "Old2020/1|a")]);
    let mut apply = scratch.apply("New2026", &report);
    scratch.seam(&mut apply);
    apply.env("BRIDGE_RACE_CARD", carrier);
    let result = success(apply.output().unwrap());
    assert!(scratch.path("raced").is_file());
    assert_eq!(result["status"], "partial", "{result}");
    assert_eq!(result["outcomes"][0]["status"], "conflict");
    assert!(result["outcomes"][0]["detail"].as_str().unwrap().contains("write_conflict"));
    let db = scratch.db();
    let text: String = db.query_row("SELECT text FROM cards WHERE location = ?1", [carrier], |r| r.get(0)).unwrap();
    assert!(text.contains("并行编辑保留这句话。"));
    assert!(!text.contains("跨书关联："));
    let retry = success(scratch.apply("New2026", &report).output().unwrap());
    assert_eq!(retry["status"], "partial");
}

#[test]
fn bridge_batch_and_stale_only_renewal_keep_immutable_report_and_live_pairs() {
    let scratch = Scratch::new();
    let batch = scratch.path("books.json");
    save(&batch, &json!(["New2026", "Old2020"].map(|key| json!({
        "key":key, "staging":scratch.path(key), "work":scratch.work(key), "renew":false,
    }))));
    let mut command = scratch.digest();
    command.args(["bridge", "-Step", "plan", "-BatchFile"]).arg(batch);
    scratch.seam(&mut command);
    let batch_result = success(command.output().unwrap());
    assert_eq!(batch_result["books"].as_array().unwrap().len(), 2);
    let reads = fs::read_to_string(scratch.path("reads.txt")).unwrap();
    assert_eq!(reads.lines().filter(|line| *line == "corpus bridge_corpus").count(), 1);
    assert!(!reads.lines().any(|line| ["New2026", "Old2020", "Third2022"].contains(&line)));

    let pairs = [
        ("New2026/1|a", "Old2020/1|a"),
        ("New2026/1|b", "Old2020/1|b"),
        ("New2026/1|c", "Old2020/1|c"),
    ];
    let new = scratch.report("New2026", &pairs);
    let old = scratch.report("Old2020", &[("Old2020/1|a", "Third2022/1|a")]);
    let report_path = PathBuf::from(new["report_path"].as_str().unwrap());
    let hash = sha256(&report_path);
    assert_eq!(success(scratch.apply("Old2020", &old).output().unwrap())["counts"]["verified_new"], 1);
    scratch.calls(&[
        json!({"tool":"edit_card","arguments":{
            "at":pairs[1].1, "body":"控制权通过改变管理者承担的投资风险，影响企业的投资决策。",
        }}),
        json!({"tool":"edit_card","arguments":{
            "at":pairs[2].0, "body":format!("控制权改变企业投资的激励。\n\n参见 [[{}]]。", pairs[2].1),
        }}),
    ]);
    let first = success(scratch.apply("New2026", &new).output().unwrap());
    assert_eq!(first["status"], "partial", "{first}");
    for (metric, expected) in [("selected", 3), ("verified_new", 1), ("verified_prior", 0), ("already_linked", 1), ("unresolved", 1)] {
        assert_eq!(first["counts"][metric], expected, "{metric}: {first}");
    }
    assert!(first["outcomes"].as_array().unwrap().iter().any(|outcome| {
        outcome["carrier"] == pairs[0].0 && outcome["target"] == pairs[0].1 && outcome["status"] == "verified"
    }), "{first}");
    let first_state = PathBuf::from(first["state_path"].as_str().unwrap());
    let state_hash = sha256(&first_state);
    let first_markdown = PathBuf::from(first["report"].as_str().unwrap());
    let markdown_hash = sha256(&first_markdown);
    let first_plan = PathBuf::from(scratch.pointer("New2026")["plan_path"].as_str().unwrap());
    let plan_hash = sha256(&first_plan);
    let state = load(&first_state);
    assert_eq!(state["stale_proposals"][0]["source"], pairs[1].0);
    assert_eq!(state["stale_proposals"][0]["carrier"], pairs[1].0);
    assert_eq!(state["stale_proposals"][0]["target"], pairs[1].1);

    let renewal = success(scratch.bridge("plan", "New2026").arg("-Renew").output().unwrap());
    assert_eq!(renewal["selected"], 1);
    assert_eq!(renewal["renewed"], true);
    let pointer = scratch.pointer("New2026");
    assert_eq!(pointer["history"][0]["report_path"], new["report_path"]);
    let plan = load(Path::new(pointer["plan_path"].as_str().unwrap()));
    assert_eq!(plan["sources"].as_array().unwrap().len(), 1);
    assert_eq!(plan["sources"][0]["address"], pairs[1].0);
    assert_eq!(plan["sources"][0]["candidates"], json!([{"address":pairs[1].1,"via":["renewal"]}]));
    assert_eq!(plan["renewal"]["proposals"][0]["id"], state["stale_proposals"][0]["id"]);
    assert_eq!(plan["renewal"]["verified_prior"].as_array().unwrap().len(), 1);
    let prior = &plan["renewal"]["verified_prior"][0];
    let previous = load(&report_path);
    assert_eq!(prior["carrier"], pairs[0].0);
    assert_eq!(prior["target"], pairs[0].1);
    assert_eq!(prior["carrier_id"], previous["cards"][pairs[0].0]["card_id"]);
    assert_eq!(prior["target_id"], previous["cards"][pairs[0].1]["card_id"]);

    let next = scratch.report("New2026", &pairs[1..2]);
    let second = success(scratch.apply("New2026", &next).output().unwrap());
    assert_eq!(second["status"], "done", "{second}");
    for (metric, expected) in [("selected", 1), ("verified_new", 1), ("verified_prior", 1), ("already_linked", 0), ("unresolved", 0)] {
        assert_eq!(second["counts"][metric], expected, "{metric}: {second}");
    }
    assert_ne!(next["report_path"], new["report_path"]);
    assert_eq!(sha256(&report_path), hash);
    assert_eq!(sha256(&first_state), state_hash);
    assert_eq!(sha256(&first_markdown), markdown_hash);
    assert_eq!(sha256(&first_plan), plan_hash);
    let state = load(Path::new(second["state_path"].as_str().unwrap()));
    let verified = state["verified_pairs"].as_array().unwrap();
    assert_eq!(verified.len(), 2);
    let db = scratch.db();
    let live: i64 = db.query_row(
        "SELECT count(*) FROM links WHERE source LIKE 'New2026/%' AND target LIKE 'Old2020/%' AND kind = 'corresponds'",
        [], |r| r.get(0),
    ).unwrap();
    assert_eq!(live, verified.len() as i64);
    for pair in verified {
        let matching: i64 = db.query_row(
            "SELECT count(*) FROM links WHERE source = ?1 AND target = ?2 AND kind = ?3",
            params![pair["carrier"].as_str(), pair["target"].as_str(), pair["kind"].as_str()], |r| r.get(0),
        ).unwrap();
        assert_eq!(matching, 1, "{pair}");
    }
}

#[test]
fn bridge_endpoint_failure_and_revision_drift_fail_closed() {
    let scratch = Scratch::new();
    let mut plan = scratch.bridge("plan", "New2026");
    scratch.seam(&mut plan);
    plan.env("BRIDGE_DRIFT_REVISION", "always");
    let output = plan.output().unwrap();
    assert!(!output.status.success());
    assert!(reply(&output)["errors"][0].as_str().unwrap().contains("changing view"));
    assert!(!scratch.work("New2026").join("current.json").exists());

    let mut plan = scratch.bridge("plan", "New2026");
    scratch.seam(&mut plan);
    plan.env("BRIDGE_DRIFT_REVISION", "once");
    success(plan.output().unwrap());
    assert!(scratch.path("drifted").is_file());
    let report = scratch.report("New2026", &[("New2026/1|a", "Old2020/1|a")]);
    let mut apply = scratch.apply("New2026", &report);
    scratch.seam(&mut apply);
    apply.env("BRIDGE_FAIL_CARD", "Old2020/1|a");
    let output = apply.output().unwrap();
    assert!(!output.status.success());
    let failure = reply(&output);
    assert_eq!(failure["status"], "failed");
    let details = failure["errors"][0].as_str().unwrap();
    assert!(details.contains("simulated Bridge endpoint RPC failure"), "{failure}");
    assert!(!details.contains("missing endpoint"));
    let state_path = Path::new(report["state_path"].as_str().unwrap());
    let initial = sha256(state_path);
    assert!(load(state_path)["attempts"].as_array().unwrap().is_empty());

    let mut apply = scratch.apply("New2026", &report);
    scratch.seam(&mut apply);
    apply.env("BRIDGE_DRIFT_REVISION", "always");
    let output = apply.output().unwrap();
    assert!(!output.status.success());
    assert!(reply(&output)["errors"][0].as_str().unwrap().contains("changing view"));
    assert_eq!(sha256(state_path), initial);
}

#[test]
fn bridge_unverified_write_blocks_renewal_and_uses_the_canonical_journal() {
    let scratch = Scratch::new();
    let key = "New2026";
    let carrier = "New2026/1|a";
    success(scratch.bridge("plan", key).output().unwrap());
    let report = scratch.report(key, &[(carrier, "Old2020/1|a")]);
    let state_path = Path::new(report["state_path"].as_str().unwrap());
    let legacy = scratch.work(key).join("state.json");
    let stale_root = fs::read(&legacy).unwrap();
    let ledger = scratch.path(key).join("ledger.sqlite3");
    fs::write(&ledger, b"").unwrap(); // An incomplete apply must not enter publication.
    let mut apply = scratch.apply(key, &report);
    scratch.seam(&mut apply);
    let partial = success(apply.env("BRIDGE_UNREADABLE_AFTER_WRITE", "1").output().unwrap());
    assert_eq!(partial["status"], "partial");
    assert_eq!(partial["complete"], false);
    assert!(partial.get("publication").is_none());
    assert_eq!(load(state_path)["attempts"][0]["status"], "written_unverified");
    assert!(scratch.path("written").is_file());

    fs::write(legacy, stale_root).unwrap();
    let state_hash = sha256(state_path);
    let output = scratch.bridge("plan", key).arg("-Renew").output().unwrap();
    assert!(!output.status.success());
    assert!(reply(&output)["errors"][0].as_str().unwrap().contains("reconciling"));
    assert_eq!(scratch.pointer(key)["report_id"], report["report_id"]);
    assert_eq!(sha256(state_path), state_hash);

    fs::remove_file(ledger).unwrap();
    let recovered = success(scratch.apply(key, &report).output().unwrap());
    assert_eq!(recovered["status"], "done");
    assert_eq!(recovered["counts"]["verified_new"], 1);
    let state = load(state_path);
    assert_eq!(state["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(state["outcomes"]["b001"]["status"], "verified");
    assert_eq!(state["outcomes"]["b001"]["detail"], "Recovered persisted accepted paragraph.");
}

#[test]
fn bridge_readback_rejects_replacement_target_with_the_same_text() {
    let scratch = Scratch::new();
    let key = "New2026";
    let target = "Old2020/1|a";
    success(scratch.bridge("plan", key).output().unwrap());
    let report = scratch.report(key, &[("New2026/1|a", target)]);
    let mut apply = scratch.apply(key, &report);
    scratch.seam(&mut apply);
    let result = success(apply.env("BRIDGE_REPLACED_CARD", target).output().unwrap());
    assert_eq!(result["status"], "partial");
    assert_eq!(result["outcomes"][0]["status"], "written_unverified");
    assert!(result["outcomes"][0]["detail"].as_str().unwrap().contains(&format!("changed endpoint {target} identity")));
}

#[test]
fn bridge_applying_b_rechecks_previously_verified_a_in_the_same_report() {
    let scratch = Scratch::new();
    let key = "New2026";
    let a = ("New2026/1|a", "Old2020/1|a");
    let b = ("New2026/1|b", "Old2020/1|b");
    success(scratch.bridge("plan", key).output().unwrap());
    let report = scratch.report(key, &[a, b]);
    let published = load(Path::new(report["report_path"].as_str().unwrap()));
    let id_for = |carrier: &str| published["proposals"].as_array().unwrap().iter()
        .find(|p| p["carrier"] == carrier).unwrap()["id"].as_str().unwrap();
    let apply = |id: &str| success(scratch.bridge("apply", key).args([
        "-ReportId", report["report_id"].as_str().unwrap(), "-Accept", id, "-Apply",
    ]).output().unwrap());

    let first = apply(id_for(a.0));
    assert_eq!(first["counts"]["verified_new"], 1);
    scratch.calls(&[json!({"tool":"edit_card", "arguments":{
        "at": a.0, "body": "这张卡的桥接关系已移除。",
    }})]);
    let second = apply(id_for(b.0));
    assert_eq!(second["counts"]["verified_new"], 1, "{second}");
    let state = load(Path::new(second["state_path"].as_str().unwrap()));
    assert_eq!(state["outcomes"][id_for(a.0)]["status"], "stale");
    assert_eq!(state["outcomes"][id_for(b.0)]["status"], "verified");
    let pairs = state["verified_pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0]["carrier"], b.0);
}

#[test]
fn bridge_renewal_drops_a_deleted_historical_carrier() {
    let scratch = Scratch::new();
    let key = "New2026";
    let stale = ("New2026/1|a", "Old2020/1|a");
    let deleted = ("New2026/1|c", "Old2020/1|c");
    success(scratch.bridge("plan", key).output().unwrap());
    let report = scratch.report(key, &[stale, deleted]);
    scratch.calls(&[json!({"tool":"edit_card", "arguments":{
        "at": stale.1, "body": "控制权改变投资期限。",
    }})]);
    let first = success(scratch.apply(key, &report).output().unwrap());
    assert_eq!(first["status"], "partial");
    let state = load(Path::new(first["state_path"].as_str().unwrap()));
    assert_eq!(state["verified_pairs"].as_array().unwrap().len(), 1);
    assert_eq!(state["verified_pairs"][0]["carrier"], deleted.0);

    scratch.calls(&[json!({"tool":"delete_card", "arguments":{"at": deleted.0, "confirm": "delete"}})]);
    let exists: bool = scratch.db().query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE location = ?1)", [deleted.0], |row| row.get(0),
    ).unwrap();
    assert!(!exists);
    let renewed = success(scratch.bridge("plan", key).arg("-Renew").output().unwrap());
    assert_eq!(renewed["renewed"], true);
    let plan = load(Path::new(renewed["plan_path"].as_str().unwrap()));
    assert_eq!(plan["renewal"]["verified_prior"], json!([]));
    assert_eq!(plan["renewal"]["proposals"][0]["carrier"], stale.0);
}

#[test]
fn bridge_renewal_drops_removed_and_degraded_historical_relations() {
    let scratch = Scratch::new();
    let key = "New2026";
    let pairs = [
        ("New2026/1|a", "Old2020/1|a"),
        ("New2026/1|b", "Old2020/1|b"),
        ("New2026/1|c", "Old2020/1|c"),
    ];
    success(scratch.bridge("plan", key).output().unwrap());
    let report = scratch.report(key, &pairs);
    scratch.calls(&[json!({"tool":"edit_card","arguments":{"at":pairs[2].1,"body":"控制权改变投资期限。"}})]);
    let first = success(scratch.apply(key, &report).output().unwrap());
    assert_eq!(first["counts"]["verified_new"], 2);
    assert_eq!(first["status"], "partial");
    scratch.calls(&[
        json!({"tool":"edit_card","arguments":{"at":pairs[0].0,"body":"这张卡的桥接链接已移除。"}}),
        json!({"tool":"edit_card","arguments":{"at":pairs[0].1,"body":format!("对应 [[{}]]：现在只有反方向关系。", pairs[0].0)}}),
        json!({"tool":"edit_card","arguments":{"at":pairs[1].0,"body":format!("参见 [[{}]]。", pairs[1].1)}}),
    ]);
    let preview = success(scratch.bridge("apply", key).args([
        "-ReportId", report["report_id"].as_str().unwrap(), "-Accept", "all",
    ]).output().unwrap());
    for (carrier, _) in &pairs[..2] {
        let rows = preview["outcomes"].as_array().unwrap();
        let outcome = rows.iter().find(|o| o["carrier"] == *carrier).unwrap();
        assert_eq!(outcome["status"], "stale", "{outcome}");
    }
    let renewed = success(scratch.bridge("plan", key).arg("-Renew").output().unwrap());
    let plan = load(Path::new(renewed["plan_path"].as_str().unwrap()));
    assert_eq!(plan["renewal"]["verified_prior"], json!([]));
    assert_eq!(plan["renewal"]["proposals"].as_array().unwrap().len(), 1);
    let next = scratch.report(key, &pairs[2..]);
    let final_result = success(scratch.apply(key, &next).output().unwrap());
    assert_eq!(final_result["counts"]["verified_prior"], 0);
    assert_eq!(load(Path::new(final_result["state_path"].as_str().unwrap()))["verified_pairs"].as_array().unwrap().len(), 1);
}

#[test]
fn bridge_partial_judging_resumes_only_missing_jobs_on_the_frozen_plan() {
    let scratch = Scratch::new();
    let key = "New2026";
    let calls: Vec<_> = (4..=13).map(|i| json!({"tool":"create_successor","arguments":{
        "at":"New2026/1","kind":"side","title":format!("控制权和投资决策 {i}"),
        "body":"控制权改变企业投资的激励。来源：[[New2026]] §1。",
    }})).collect();
    scratch.calls(&calls);
    let original = success(scratch.bridge("plan", key).output().unwrap());
    assert_eq!(original["jobs"].as_array().unwrap().len(), 2);
    let path = Path::new(original["plan_path"].as_str().unwrap());
    let plan = load(path);
    let carrier = plan["jobs"][0]["sources"][0].as_str().unwrap();
    let pairs = [(carrier, "Old2020/1|a")];
    scratch.write_answers(key, &pairs, 0..1);
    let answer = scratch.work(key).join("out").join("br-001.json");
    let answer_hash = sha256(&answer);
    let plan_hash = sha256(path);
    let partial = success(scratch.bridge("report", key).output().unwrap());
    assert_eq!(partial["status"], "partial");
    assert_eq!(partial["counts"]["proposals"], 1);

    let resumed = success(scratch.bridge("plan", key).arg("-Renew").output().unwrap());
    assert_eq!(resumed["plan_id"], partial["plan_id"]);
    assert_eq!(resumed["jobs"].as_array().unwrap().len(), 1);
    assert_eq!(resumed["jobs"][0]["id"], "br-002");
    assert_eq!(sha256(path), plan_hash);
    assert_eq!(sha256(&answer), answer_hash);
    scratch.write_answers(key, &pairs, 1..2);
    let complete = success(scratch.bridge("report", key).output().unwrap());
    assert_eq!(complete["status"], "done");
    assert_eq!(complete["counts"]["new"], 1);
    assert_eq!(load(Path::new(complete["report_path"].as_str().unwrap()))["proposals"][0]["carrier"], carrier);
    assert_ne!(complete["report_id"], partial["report_id"]);
}

#[test]
fn source_books_share_a_plan_batch_with_tree_model_projections() {
    let scratch = Scratch::new();
    scratch.calls(&["New2026/1|a", "New2026/1|b"].map(|at| json!({
        "tool":"edit_card","arguments":{"at":at,"type":"model","level":"concept"},
    })));
    let staging = scratch.path("{key}");
    let mut plan = scratch.digest();
    plan.args(["bridge", "-Step", "plan", "-SourceBooks", "New2026, Old2020", "-Books", "Third2022", "-Staging"]).arg(staging);
    scratch.seam(&mut plan);
    let result = success(plan.output().unwrap());
    for key in ["New2026", "Old2020"] {
        let pointer = scratch.pointer(key);
        let frozen = load(Path::new(pointer["plan_path"].as_str().unwrap()));
        assert_eq!(frozen["citation_key"], key);
        assert_eq!(frozen["options"]["books"], json!(["Third2022"]));
        assert!(frozen["sources"].as_array().unwrap().iter().all(|source| {
            source["candidates"].as_array().unwrap().iter().all(|c| c["address"] == "Third2022/1|a")
        }));
    }
    assert_eq!(result["books"].as_array().unwrap().len(), 2);
    let reads = fs::read_to_string(scratch.path("reads.txt")).unwrap();
    let batch: Vec<_> = reads.lines().filter(|line| line.starts_with("models New2026 ")).collect();
    assert_eq!(batch.len(), 1, "{reads}");
    assert!(batch[0].contains("New2026/1|a") && batch[0].contains("New2026/1|b"));
    assert!(!reads.lines().any(|line| line.starts_with("card New2026/1|")));
}

#[test]
fn paged_bridge_corpus_matches_legacy_ranking_and_refuses_bad_pages() {
    let scratch = Scratch::new();
    let key = "New2026";
    for (fault, expected) in [
        ("total", "inconsistent Bridge corpus page"),
        ("duplicate", "duplicate Bridge corpus"),
        ("cursor", "Bridge corpus cursor did not advance"),
    ] {
        let mut command = scratch.bridge("plan", key);
        scratch.seam(&mut command);
        let output = command.env("BRIDGE_PAGE_ROWS", "2").env("BRIDGE_CORRUPT_PAGE", fault).output().unwrap();
        assert!(!output.status.success());
        assert!(reply(&output)["errors"][0].as_str().unwrap().contains(expected));
        assert!(!scratch.work(key).join("current.json").exists());
    }

    let mut paged = scratch.bridge("plan", key);
    scratch.seam(&mut paged);
    let paged = success(paged.env("BRIDGE_PAGE_ROWS", "2").output().unwrap());
    let mut legacy = scratch.bridge("plan", key);
    legacy.arg("-Work").arg(scratch.path("legacy-corpus"));
    scratch.seam(&mut legacy);
    let legacy = success(legacy.env("BRIDGE_LEGACY", "1").output().unwrap());
    let read_plan = |result: &Value| load(Path::new(result["plan_path"].as_str().unwrap()));
    for field in ["counts", "jobs", "sources", "no_candidates", "omitted_sources", "book_title", "read_coverage"] {
        assert_eq!(read_plan(&paged)[field], read_plan(&legacy)[field], "{field}");
    }
    let reads = fs::read_to_string(scratch.path("reads.txt")).unwrap();
    assert!(reads.lines().filter(|line| *line == "corpus bridge_corpus").count() > 3);
    for tree in ["New2026", "Old2020", "Third2022"] {
        assert_eq!(reads.lines().filter(|line| *line == tree).count(), 1);
    }
}

#[test]
fn current_pointer_resolves_relative_paths_and_binds_the_whole_generation() {
    let scratch = Scratch::new();
    let key = "New2026";
    let work = scratch.work(key);
    let current_path = work.join("current.json");
    let pair = ("New2026/1|a", "Old2020/1|a");
    success(scratch.bridge("plan", key).output().unwrap());
    let first = scratch.report(key, &[pair]);
    let mut active = scratch.pointer(key);
    for name in ["plan_path", "report_path", "state_path"] {
        let relative = Path::new(active[name].as_str().unwrap()).strip_prefix(&work).unwrap();
        active[name] = json!(relative);
    }
    let custom = work.join("relative-journal.json");
    let mut state = load(&work.join(active["state_path"].as_str().unwrap()));
    state["status"] = json!("partial");
    save(&custom, &state);
    active["state_path"] = json!("relative-journal.json");
    save(&current_path, &active);
    let reported = success(scratch.bridge("report", key).current_dir(scratch.root.path()).output().unwrap());
    assert_eq!(reported["report_id"], first["report_id"]);
    assert_eq!(reported["status"], "partial");
    assert_eq!(Path::new(reported["state_path"].as_str().unwrap()), custom.as_path());

    let legacy = work.join("state.json");
    assert_eq!(load(&legacy)["report_id"], first["report_id"]);
    let legacy_before = fs::read(&legacy).unwrap();
    let mut missing = active.clone();
    missing["state_path"] = json!("missing-journal.json");
    save(&current_path, &missing);
    let apply = scratch.apply(key, &first).output().unwrap();
    let missing_path = work.join("missing-journal.json");
    assert!(!apply.status.success());
    assert!(reply(&apply)["errors"][0].as_str().unwrap()
        .contains(&format!("Bridge apply journal is missing: {}", missing_path.display())));
    assert_eq!(fs::read(&legacy).unwrap(), legacy_before);
    assert!(!missing_path.exists());

    let mut wrong_report = active.clone();
    wrong_report["report_id"] = json!("r-another-report");
    save(&current_path, &wrong_report);
    let report = scratch.bridge("report", key).output().unwrap();
    assert!(!report.status.success());
    assert!(reply(&report)["errors"][0].as_str().unwrap().contains("report_id differs"));

    let second = success(scratch.bridge("plan", key).args(["-MaxSources", "1"])
        .arg("-Work").arg(scratch.path("other-work")).output().unwrap());
    assert_ne!(first["plan_id"], second["plan_id"]);
    fs::copy(second["plan_path"].as_str().unwrap(), work.join("other-plan.json")).unwrap();
    let mut mixed = active.clone();
    mixed["plan_path"] = json!("other-plan.json");
    save(&current_path, &mixed);
    let lookup = scratch.bridge("lookup", key).args(["-Addresses", pair.0]).output().unwrap();
    assert!(!lookup.status.success());
    assert!(reply(&lookup)["errors"][0].as_str().unwrap().contains("mismatched Bridge generation"));

    mixed["plan_id"] = second["plan_id"].clone();
    save(&current_path, &mixed);
    let apply = scratch.apply(key, &first).output().unwrap();
    assert!(!apply.status.success());
    assert!(reply(&apply)["errors"][0].as_str().unwrap().contains("report plan_id differs"));
    mixed.as_object_mut().unwrap().shift_remove("plan_id");
    save(&current_path, &mixed);
    let report = scratch.bridge("report", key).output().unwrap();
    assert!(!report.status.success());
    assert!(reply(&report)["errors"][0].as_str().unwrap().contains("report belongs to a different plan"));

    let stale_root = work.join("proposals.json");
    fs::copy(first["report_path"].as_str().unwrap(), &stale_root).unwrap();
    let plan_only = json!({"plan_id":second["plan_id"],"plan_path":"other-plan.json","history":[]});
    save(&current_path, &plan_only);
    let apply = scratch.apply(key, &first).output().unwrap();
    assert!(!apply.status.success());
    assert!(reply(&apply)["errors"][0].as_str().unwrap().contains("no published report"));
    scratch.write_answers(key, &[], 0..usize::MAX);
    let new = success(scratch.bridge("report", key).output().unwrap());
    assert_eq!(new["status"], "done");
    assert_eq!(new["plan_id"], second["plan_id"]);
    assert_ne!(new["report_id"], first["report_id"]);
    assert_eq!(load(&stale_root)["report_id"], first["report_id"]);
}

#[test]
fn apply_keeps_full_tree_category_and_canonical_first_relation_in_readback() {
    let scratch = Scratch::new();
    let key = "New2026";
    let pair = ("New2026/1|a", "Old2020/1|a");
    let anchors: Vec<_> = (1..7).map(|n| json!({"tool":"create_successor","arguments":{
        "at":format!("Old2020/{n}"), "title":format!("章节 {}", n + 1),
    }})).collect();
    scratch.calls(&anchors);
    let body = "控制权改变企业投资的激励。见 [[Old2020/1]]、[[Old2020/2]]、[[Old2020/3]]。";
    scratch.calls(&[json!({"tool":"edit_card","arguments":{"at":pair.1,"body":body}})]);
    scratch.calls(&[
        json!({"tool":"create_topic","arguments":{"title":"投资的旁证"}}),
        json!({"tool":"create_connection_tree","arguments":{"title":"永久引用的来源"}}),
    ]);
    let connection = scratch.tool_json("get_tree_coordinates", json!({"tree":"~1"}));
    let handle = "~1#1";
    scratch.calls(&[json!({"tool":"create_connection_card","arguments":{
        "tree":"~1", "parent_coord_id":connection["root_coord_id"], "title":"控制权的实际案例",
    }})]);
    let home = "0/1";
    let promote = scratch.tool_json("promote_card", json!({"at":handle,"to":home}));
    let promoted = scratch.tool_json("promote_card", json!({"at":handle,"to":home,"confirm":promote["confirm"],
        "plan_hash":promote["plan_hash"],"expected_revision":promote["expected_revision"]}));
    assert_eq!(promoted["applied"], true);

    let planned = success(scratch.bridge("plan", key).output().unwrap());
    let plan = load(Path::new(planned["plan_path"].as_str().unwrap()));
    assert_eq!(plan["cards"][pair.1]["category"], "idea");
    assert!(plan["cards"].get("Old2020/1").is_none());
    let report = scratch.report(key, &[pair]);
    let edited = format!("{body}\n\n跨书关联：例示 [[{handle}]]：控制权改变投资激励。\n\n跨书关联：对照 [[{home}]]：控制权的安排不同。");
    scratch.calls(&[json!({"tool":"edit_card","arguments":{"at":pair.1,"body":edited}})]);
    let captured = scratch.path("endpoint-view.json");
    let mut apply = scratch.apply(key, &report);
    scratch.seam(&mut apply);
    apply.env("BRIDGE_CAPTURE_AT", pair.1).env("BRIDGE_CAPTURE_VIEW", &captured);
    let applied = success(apply.output().unwrap());
    assert_eq!(applied["counts"]["verified_new"], 1, "{applied}");
    let observed = load(&captured);
    let tree = scratch.tool_json("get_tree", json!({"tree":"Old2020"}));
    let full = tree["cards"].as_array().unwrap().iter().find(|card| card["address"] == pair.1).unwrap();
    assert_eq!(observed["canonical"], true);
    assert_eq!(observed["links"], full["links"]);
    assert_eq!(observed["kinds"], full["kinds"]);
    assert_eq!(observed["kinds"][home], "illustrates");
    assert!(!observed["links"].as_array().unwrap().contains(&json!(handle)));
}

#[test]
fn schema_two_keeps_only_reachable_evidence_and_publishes_generation_paths() {
    let scratch = Scratch::new();
    let key = "New2026";
    let head = "Old2020/1|a";
    let part = "Old2020/1|a|a";
    let terms = (0..420).map(|row| format!("| 术语{row} | 不用的词{row} |\n")).collect::<String>();
    let table = format!("术语表\n\n| 术语 | 不使用的词 |\n| --- | --- |\n{terms}");
    scratch.calls(&[
        json!({"tool":"edit_card","arguments":{"at":head,"type":"model","level":"concept"}}),
        json!({"tool":"create_successor","arguments":{"at":head,"kind":"side","type":"model","facet":"设定",
            "title":"控制权和投资决策的设定","body":"控制权改变企业投资的激励。"}}),
        json!({"tool":"create_successor","arguments":{
            "at":"Third2022/1","kind":"side","title":"术语表：外书","body":table,
        }}),
    ]);
    let planned = success(scratch.bridge("plan", key).output().unwrap());
    let plan_path = Path::new(planned["plan_path"].as_str().unwrap());
    let plan = load(plan_path);
    assert_eq!(plan["schema"], 2);
    assert!(plan.get("book_of").is_none());
    assert_eq!(plan["cards"][head]["model_ref"], head);
    assert_eq!(plan["cards"][part]["model_ref"], head);
    assert!(plan["cards"][part].get("model").is_none());
    assert_eq!(plan["model_shapes"].as_object().unwrap().len(), 1);
    assert_eq!(plan["model_shapes"][head]["members"], json!([part]));
    assert_eq!(plan["term_tables"], json!({}));
    assert_eq!(plan["read_coverage"]["term_tables"], 1);
    assert!(plan["cards"].as_object().unwrap().len() > 2);
    assert!(plan["cards"].get("Third2022/1|b").is_none());
    assert!(!scratch.work(key).join("plan.json").exists());
    assert!(fs::metadata(plan_path).unwrap().len() < table.len() as u64);
    let lookup = scratch.bridge("lookup", key).args(["-Addresses", "Third2022/1|b"]).output().unwrap();
    assert!(!lookup.status.success());
    assert!(reply(&lookup)["errors"][0].as_str().unwrap().contains("not in the frozen plan"));

    let result = scratch.report(key, &[("New2026/1|a", part)]);
    let report_path = Path::new(result["report_path"].as_str().unwrap());
    let report = load(report_path);
    assert_eq!(report["schema"], 2);
    assert!(!scratch.work(key).join("proposals.json").exists());
    assert_eq!(scratch.pointer(key)["report_path"], result["report_path"]);
    assert_eq!(report["cards"].as_object().unwrap().len(), 2);
    assert!(report["cards"].get(head).is_none());
    assert_eq!(report["model_shapes"], plan["model_shapes"]);
    assert_eq!(report["term_tables"], json!({}));
    assert_eq!(report["proposals"][0]["term_check"], "unavailable");
    assert_eq!(report["plan_sources"], json!([{"address":"New2026/1|a",
        "candidates":[{"address":part,"direction":"new"}]}]));
    let none = report["sources"].as_array().unwrap().iter().find(|source| source["source"] == "New2026/1|b").unwrap();
    assert_eq!(none["title"], plan["cards"]["New2026/1|b"]["title"]);
    assert!(fs::metadata(report_path).unwrap().len() < fs::metadata(plan_path).unwrap().len());
    let mut apply = scratch.apply(key, &result);
    scratch.seam(&mut apply);
    let applied = success(apply.output().unwrap());
    assert_eq!(applied["counts"]["verified_new"], 1, "{applied}");
    let reads = fs::read_to_string(scratch.path("reads.txt")).unwrap();
    assert_eq!(reads.lines().filter(|line| *line == format!("models Old2020 {head}")).count(), 2);
    assert!(!reads.lines().any(|line| line == "Old2020" || line.starts_with("card ")));
}

#[test]
fn legacy_root_plan_and_report_still_read_and_apply() {
    fn legacy(value: &mut Value, id: &str, prefix: &str) {
        value["schema"] = json!(1);
        let root = value.as_object_mut().unwrap();
        root.shift_remove("model_shapes");
        root.shift_remove(id);
        root.shift_remove("created_at");
        for card in root.get_mut("cards").unwrap().as_object_mut().unwrap().values_mut() {
            assert!(card.as_object_mut().unwrap().shift_remove("model_ref").unwrap().is_null());
            card["model"] = Value::Null;
        }
        let mut canonical = value.clone();
        canonical.sort_all_objects();
        let hash = Sha256::digest(serde_json::to_vec(&canonical).unwrap());
        value[id] = json!(format!("{prefix}-{hash:x}"));
    }

    let scratch = Scratch::new();
    let key = "New2026";
    let pair = ("New2026/1|a", "Old2020/1|a");
    let planned = success(scratch.bridge("plan", key).output().unwrap());
    let mut plan = load(Path::new(planned["plan_path"].as_str().unwrap()));
    let published = scratch.report(key, &[pair]);
    let mut report = load(Path::new(published["report_path"].as_str().unwrap()));
    legacy(&mut plan, "plan_id", "p");
    report["plan_id"] = plan["plan_id"].clone();
    report["plan_sources"] = plan["sources"].clone();
    for entry in report["sources"].as_array_mut().unwrap() {
        entry.as_object_mut().unwrap().shift_remove("title");
    }
    legacy(&mut report, "report_id", "r");
    let work = scratch.work(key);
    save(&work.join("plan.json"), &plan);
    save(&work.join("proposals.json"), &report);
    fs::remove_file(work.join("current.json")).unwrap();
    fs::remove_file(work.join("state.json")).unwrap();

    let looked_up = success(scratch.bridge("lookup", key).args(["-Addresses", pair.0]).output().unwrap());
    assert_eq!(looked_up["plan_id"], plan["plan_id"]);
    let applied = success(scratch.apply(key, &report).output().unwrap());
    assert_eq!(applied["report_id"], report["report_id"]);
    assert_eq!(applied["counts"]["verified_new"], 1);
    assert_eq!(load(Path::new(applied["state_path"].as_str().unwrap()))["schema"], 1);
}

#[test]
fn schema_two_foreign_math_carrier_retains_its_setting_and_term_fallback() {
    let scratch = Scratch::new();
    let key = "New2026";
    let source = "New2026/1|a";
    let carrier = "Old2020/1|a";
    let setting = "Old2020/1|a|a";
    let fallback = "Old2020/1|d";
    scratch.calls(&[
        json!({"tool":"edit_card","arguments":{"at":source,"type":"model","form":"definition","level":"formal"}}),
        json!({"tool":"edit_card","arguments":{"at":carrier,"type":"model","level":"concept"}}),
        json!({"tool":"create_successor","arguments":{"at":carrier,"kind":"side","type":"model","facet":"设定",
            "title":"投资的设定","body":"企业投资依赖控制权配置。"}}),
        json!({"tool":"create_successor","arguments":{"at":"Old2020/1","kind":"side","title":"术语表：投资",
            "body":"术语表\n\n| 术语 | 不使用的词 |\n| --- | --- |\n| 控制权 | 支配权 |"}}),
    ]);
    let planned = success(scratch.bridge("plan", key).args(["-Profile", "math", "-Books", "Old2020"]).output().unwrap());
    let plan = load(Path::new(planned["plan_path"].as_str().unwrap()));
    assert_eq!(plan["cards"][carrier]["model_ref"], carrier);
    assert_eq!(plan["model_shapes"][carrier]["setting"], setting);
    assert_eq!(plan["model_shapes"][carrier]["members"], json!([setting]));
    assert_eq!(plan["term_tables"], json!({"Old2020":fallback}));
    assert_eq!(plan["jobs"][0]["sources"], json!([source]));
    save(&scratch.work(key).join("out/br-001.json"), &json!({
        "schema":1, "plan_id":plan["plan_id"], "job":"br-001", "sources":[{
            "source":source, "none":"", "bridges":[{
                "carrier":carrier, "target":source, "word":"依赖", "why":"投资模型使用控制权的定义。",
                "sentence":format!("依赖 [[{source}]]：用控制权的定义刻画投资激励。"),
            }],
        }],
    }));
    let published = success(scratch.bridge("report", key).output().unwrap());
    let report = load(Path::new(published["report_path"].as_str().unwrap()));
    assert_eq!(report["schema"], 2);
    assert_eq!(report["proposals"][0]["section"], "earlier");
    assert_eq!(report["proposals"][0]["term_check"], "passed");
    assert_eq!(report["cards"].as_object().unwrap().len(), 4);
    assert_eq!(report["model_shapes"].as_object().unwrap().len(), 2);
    assert_eq!(report["cards"][setting]["model_ref"], Value::Null);
    assert_eq!(report["term_tables"], json!({"Old2020":fallback}));
    assert_eq!(report["plan_sources"], json!([{"address":source,"candidates":[{
        "address":carrier, "direction":"earlier",
    }]}]));
    let mut apply = scratch.bridge("apply", key);
    apply.args(["-ReportId", published["report_id"].as_str().unwrap(), "-AcceptEarlier", "all", "-Apply"]);
    scratch.seam(&mut apply);
    let applied = success(apply.output().unwrap());
    assert_eq!(applied["counts"]["verified_new"], 1, "{applied}");
    let reads = fs::read_to_string(scratch.path("reads.txt")).unwrap();
    for tree in ["Old2020", "New2026"] {
        assert_eq!(reads.lines().filter(|line| line.starts_with(&format!("models {tree} "))).count(), 2, "{reads}");
        assert!(!reads.lines().any(|line| line == tree));
    }
}

#[test]
fn bridge_restricts_each_retry_on_the_pooled_client_and_falls_back_for_legacy_servers() {
    for legacy in [false, true] {
        let scratch = Scratch::new();
        let key = "New2026";
        success(scratch.bridge("plan", key).output().unwrap());
        let carrier = "New2026/1|a";
        let report = scratch.report(key, &[(carrier, "Old2020/1|a"), ("New2026/1|b", "Old2020/1|b")]);
        let mut apply = scratch.apply(key, &report);
        scratch.seam(&mut apply);
        apply.env("BRIDGE_RACE_CARD", carrier);
        if legacy {
            apply.env("BRIDGE_LEGACY", "1");
        }
        let result = success(apply.output().unwrap());
        assert_eq!(result["counts"]["verified_new"], 1, "{result}");
        assert_eq!(result["outcomes"][0]["status"], "conflict");
        let trace: Vec<Value> = fs::read_to_string(scratch.path("scope.jsonl")).unwrap()
            .lines().map(|row| serde_json::from_str(row).unwrap()).collect();
        let reader = trace.iter().find(|event| event["tool"] == "get_cards").unwrap();
        let writes: Vec<_> = trace.iter().filter(|event| event["tool"] == "apply_batch").collect();
        assert_eq!(writes.len(), 2);
        assert_eq!(writes[0]["ids"].as_array().unwrap().len(), 2);
        assert_eq!(writes[1]["ids"].as_array().unwrap().len(), 1);
        for write in writes {
            let args = write["args"].as_array().unwrap();
            if legacy {
                assert!(args.iter().any(|arg| arg == "--allow"));
                assert!(write.get("restrict").is_none());
                assert_ne!(write["pid"], reader["pid"]);
            } else {
                assert!(args.iter().all(|arg| arg != "--allow"));
                let mut ids = write["ids"].as_array().unwrap().clone();
                ids.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
                ids.dedup();
                assert_eq!(write["restrict"], json!(ids));
                assert_eq!(write["pid"], reader["pid"]);
            }
        }
        let reads = fs::read_to_string(scratch.path("reads.txt")).unwrap_or_default();
        assert!(!reads.lines().any(|line| ["New2026", "Old2020"].contains(&line)));
    }
}
