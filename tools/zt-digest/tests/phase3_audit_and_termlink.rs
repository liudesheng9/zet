//! Phase 3A acceptance at the persistent batch and MCP boundaries.
//! Owner: Xingtong Chen

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Output, Stdio};

#[path = "support/zt_program.rs"]
mod zt_program;

const MCP: &str = r#"
import fs from 'node:fs';
import path from 'node:path';
import readline from 'node:readline';

const dir = process.env.ZT_PHASE3_FIXTURE;
const config = JSON.parse(fs.readFileSync(path.join(dir, 'view.json'), 'utf8'));
const archive = {
    archive_revision: config.revision,
    archive_identity: {id: config.identity.repeat(32), path: dir},
    check_contract: {policy_hash: config.policy}
};
const card = (address, tree, kind, type, title, extra = {}) => ({
    address, tree, kind, type, title, card_id: `id-${address}`, workspace: 'agent',
    edge: address === tree || address === '0/0' ? 'root' : 'direct',
    body: '比较两个安排的条件。', restatement: false, links: [], kinds: {}, ...extra
});
const cards = [
    card('0/0', '0', 'topic', 'idea', '主题'),
    card('0/1', '0', 'regular', 'idea', '主题笔记'),
    card('0/2', '0', 'regular', 'hub', '枢纽'),
    card('Book2020', 'Book2020', 'literature', 'idea', '第一本书'),
    card('Book2020/1', 'Book2020', 'regular', 'term', '术语表'),
    card('Book2020/1|a', 'Book2020', 'regular', 'idea', '比较约束', {
        parent_address: 'Book2020/1', links: ['Peer2021/1|a'], kinds: {'Peer2021/1|a': 'corresponds'}
    }),
    card('Peer2021', 'Peer2021', 'literature', 'idea', '第二本书'),
    card('Peer2021/1|a', 'Peer2021', 'regular', 'idea', '比较制度'),
    card('~1', '~1', 'connection', 'idea', '关联树')
];
let emptyReads = 0;
const input = readline.createInterface({input: process.stdin});
for await (const line of input) {
    const {id, method, params} = JSON.parse(line);
    const send = result => console.log(JSON.stringify({jsonrpc: '2.0', id, result}));
    if (method === 'initialize') {
        send({serverInfo: {name: 'phase3-seam', version: '1'}});
        continue;
    }
    if (method !== 'tools/call') continue;
    const {name, arguments: args} = params;
    fs.appendFileSync(path.join(dir, 'calls.jsonl'), JSON.stringify({name, args}) + '\n');
    let view;
    switch (name) {
        case 'get_cards': {
            const selected = args.addresses.map(at => cards.find(card => card.address === at));
            view = {...archive, complete: true, missing: [], cards: selected};
            if (selected.length === 0 && ++emptyReads === 2 && config.mode === 'drift') {
                const drifted = path.join(dir, 'drifted');
                if (!fs.existsSync(drifted)) {
                    fs.writeFileSync(drifted, 'drift');
                    view.archive_revision++;
                }
            }
            break;
        }
        case 'export_titles': {
            const titles = cards.filter(card => !args.tree || args.tree === card.tree)
                .map(({body, links, kinds, ...row}) => ({
                    ...row, workspace: config.mode === 'human' ? 'human' : row.workspace
                }));
            view = {...archive, complete: true, count: titles.length, titles};
            break;
        }
        case 'book_audit_edges':
            view = {...archive, tree: args.tree,
                edges: [{source: 'Book2020/1|a', target: 'Peer2021/1|a', kind: 'corresponds'}],
                external_endpoints: [cards.find(card => card.address === 'Peer2021/1|a')]};
            if (args.include_workspace_facts === false && config.mode === 'malformed') break;
            if (args.include_workspace_facts === false && !config.mode.startsWith('legacy')) {
                view.workspace_facts_omitted = true;
            } else {
                Object.assign(view, {
                    structure_candidates: [], prose_structure_addresses: [],
                    named_term_addresses: [], cited_list_addresses: [],
                    unattributed_inbound: config.mode === 'legacy-changed' ? {} : {'0/1': ['Peer2021/1|a']}
                });
            }
            break;
        case 'get_register': view = {entries: [], parts: [], entry_next_offset: null}; break;
        case 'list_hubs': view = {hubs: [{address: '0/2'}], missing: [], counts: {total: 1}}; break;
        case 'get_hub': view = {address: '0/2', lines: [], unreached_count: 1}; break;
        case 'list_broken_links': view = {broken: [{from: 'Book2020/1|a'}]}; break;
        case 'get_terms':
            view = {...archive, list: 'Book2020/1', tree: args.at, rows: [], heads: [], complete: true};
            break;
        default:
            send({isError: true, content: [{type: 'text', text: `unexpected tool ${name}`}]});
            continue;
    }
    send({isError: false, structuredContent: view});
}
"#;

struct Batch {
    child: Child,
    stdout: BufReader<ChildStdout>,
    root: tempfile::TempDir,
}

impl Batch {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("phase3-seam.mjs"), MCP).unwrap();
        let wrapper;
        #[cfg(windows)]
        {
            wrapper = root.path().join("phase3-seam.cmd");
            fs::write(&wrapper, "@node \"%~dp0phase3-seam.mjs\" %*\r\n").unwrap();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            wrapper = root.path().join("phase3-seam");
            fs::write(&wrapper, "#!/bin/sh\nexec node \"$(dirname \"$0\")/phase3-seam.mjs\" \"$@\"\n").unwrap();
            fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut command = digest_command();
        command.env("ZT_CHECK_ZT", wrapper)
            .env("ZT_PHASE3_FIXTURE", root.path())
            .env("ZT_CONFIG_DIR", root.path().join("config"));
        Self::start(root, command)
    }

    fn start(root: tempfile::TempDir, mut command: Command) -> Self {
        let mut child = command.arg("batch")
            .env("ZT_TIMING", "1")
            .stdin(Stdio::piped()).stdout(Stdio::piped())
            .spawn().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self { child, stdout, root }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn view(&self, revision: u64, policy: &str, identity: &str, mode: &str) {
        fs::write(self.path("view.json"), json!({"revision": revision, "policy": policy,
            "identity": identity, "mode": mode}).to_string()).unwrap();
    }

    fn request(&mut self, tool: &str, args: &[&str]) -> (Value, Vec<Value>) {
        fs::write(self.path("calls.jsonl"), "").unwrap();
        let reply = self.dispatch(tool, args);
        let calls = fs::read_to_string(self.path("calls.jsonl")).unwrap().lines()
            .map(|line| serde_json::from_str(line).unwrap()).collect();
        (reply, calls)
    }

    fn dispatch(&mut self, tool: &str, args: &[&str]) -> Value {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{}", json!({"id": 1, "tool": tool, "args": args})).unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn audit(&mut self, out: &Path) -> (Value, Vec<Value>) {
        self.request("audit", &["-Out", out.to_str().unwrap(), "-CitationKey", "Book2020", "-SkipModels"])
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn args_for<'a>(calls: &'a [Value], tool: &'a str) -> impl Iterator<Item = &'a Value> {
    calls.iter().filter(move |call| call["name"] == tool).map(|call| &call["args"])
}

fn assert_reads(calls: &[Value], cold: usize, warm: bool) {
    for tool in ["export_titles", "get_register", "list_hubs", "get_hub", "list_broken_links"] {
        assert_eq!(args_for(calls, tool).count(), cold, "{tool}: {calls:?}");
    }
    let edge_calls: Vec<_> = args_for(calls, "book_audit_edges").collect();
    assert_eq!(edge_calls.len(), if warm { 1 } else { cold });
    for args in edge_calls {
        assert_eq!(args["tree"], "Book2020");
        if warm {
            assert_eq!(args["include_workspace_facts"], false);
        } else {
            assert!(args.get("include_workspace_facts").is_none());
        }
    }
}

fn semantic_report(out: &Path) -> Value {
    let mut report = read_json(&out.join("audit.json"));
    let fields = report.as_object_mut().unwrap();
    fields.remove("generated");
    fields.remove("seconds");
    report
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn digest_command() -> Command {
    let program = std::env::var_os("ZT_TEST_DIGEST")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_zt-digest").into());
    Command::new(program)
}

fn successful(output: Output) -> Output {
    assert!(output.status.success(), "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    output
}

struct RealArchive {
    root: tempfile::TempDir,
    zt: PathBuf,
}

impl RealArchive {
    fn new() -> Self {
        let archive = Self {
            root: tempfile::tempdir().unwrap(),
            zt: zt_program::zt_program().expect("set ZT_TEST_ZT to the freshly built zt"),
        };
        let path = archive.root.path().join("archive");
        successful(archive.command().args(["config", "set", "archive_root", path.to_str().unwrap()])
            .output().unwrap());
        successful(archive.command().arg("up").output().unwrap());
        archive
    }

    fn configure(&self, command: &mut Command) {
        command.env("ZT_CONFIG_DIR", self.root.path().join("config")).env("ZT_GUI_PORT", "0");
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.zt);
        self.configure(&mut command);
        command
    }

    fn batch(&self) -> Batch {
        let mut command = digest_command();
        self.configure(&mut command);
        command.env("ZT_CHECK_ZT", &self.zt);
        Batch::start(tempfile::tempdir().unwrap(), command)
    }

    fn mcp(&self, name: &str, args: Value) -> Value {
        let mut child = self.command().arg("mcp")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().unwrap();
        {
            let mut input = child.stdin.take().unwrap();
            for request in [
                json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{
                    "protocolVersion":"2025-06-18", "capabilities":{},
                    "clientInfo":{"name":"phase3-audit", "version":"1"},
                }}),
                json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0", "id":2, "method":"tools/call", "params":{"name":name, "arguments":args}}),
            ] {
                writeln!(input, "{request}").unwrap();
            }
        }
        let output = successful(child.wait_with_output().unwrap());
        let stdout = String::from_utf8_lossy(&output.stdout);
        let reply = stdout.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|reply| reply["id"] == 2).unwrap_or_else(|| panic!("{name}: no reply in {stdout}"));
        assert_eq!(reply["result"]["isError"], false, "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    }

    fn book(&self, key: &str, anchor_body: &str) -> String {
        let root = self.mcp("create_literature", json!({
            "bibtex": format!("@book{{{key}, title={{{key}}}}}"), "body": "一本测试书。"
        }));
        assert_eq!(root["address"], key);
        self.successor(json!({"at": key, "kind": "direct", "title": "第一章", "body": anchor_body}))
    }

    fn successor(&self, args: Value) -> String {
        self.mcp("create_successor", args)["address"].as_str().unwrap().to_owned()
    }
}

impl Drop for RealArchive {
    fn drop(&mut self) {
        let _ = self.command().arg("down").output();
    }
}

fn assert_audit_parity(cold: &Path, warm: &Path) {
    assert_eq!(semantic_report(cold), semantic_report(warm));
    for name in ["audit-addresses.txt", "audit-cards.json", "audit-faults.txt", "audit-sources.json"] {
        assert_eq!(fs::read(cold.join(name)).unwrap(), fs::read(warm.join(name)).unwrap(), "{name}");
    }
}

fn real_audit(batch: &mut Batch, key: &str, out: &Path, cold: bool) -> Value {
    let reply = batch.dispatch("audit", &["-Out", out.to_str().unwrap(), "-CitationKey", key]);
    assert_eq!(reply["ok"], true, "{reply}");
    let timing = reply["stderr"].as_str().unwrap();
    assert_eq!(timing.contains("[zt-timing] audit.global:"), cold, "{reply}");
    semantic_report(out)
}

#[test]
fn scoped_audits_reuse_only_fenced_workspace_facts_with_cold_warm_parity() {
    let mut batch = Batch::new();
    let cold = batch.path("cold");
    batch.view(7, "baseline", "a", "drift");
    let (reply, calls) = batch.audit(&cold);
    assert_eq!(reply["ok"], true, "{reply}");
    // The seam moves the first closing revision. Its retry reopens the original
    // view, so it would hit an entry published before the first fence passed.
    assert!(batch.path("drifted").is_file());
    assert_reads(&calls, 2, false);

    let report = semantic_report(&cold);
    assert_eq!(report["books"][0]["bridges"]["out"]["books"]["Peer2021"], 1);
    assert_eq!(report["workspace"]["broken_links"], 1);
    let unattributed = &report["workspace"]["unattributed"];
    assert!(unattributed["list"].as_array().unwrap().contains(&json!("~1")));
    assert!(!unattributed["orphans"].as_array().unwrap().contains(&json!("0/1")));
    assert!(fs::read_to_string(cold.join("audit-addresses.txt")).unwrap().lines().any(|at| at == "~1"));

    for mode in ["warm", "legacy"] {
        batch.view(7, "baseline", "a", mode);
        let out = batch.path(mode);
        let (reply, calls) = batch.audit(&out);
        assert_eq!(reply["ok"], true, "{reply}");
        assert_reads(&calls, 0, true);
        assert_audit_parity(&cold, &out);
        let timings = reply["stderr"].as_str().unwrap();
        assert!(timings.contains("[zt-timing] audit.book:"));
        assert!(timings.contains("[zt-timing] audit.check:"));
        assert!(!timings.contains("[zt-timing] audit.global:"));
    }

    batch.view(7, "baseline", "a", "legacy-changed");
    let out = batch.path("legacy-changed");
    let (reply, calls) = batch.audit(&out);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_reads(&calls, 0, true);
    let report = semantic_report(&out);
    assert!(report["workspace"]["unattributed"]["orphans"].as_array().unwrap().contains(&json!("0/1")));

    batch.view(7, "baseline", "a", "malformed");
    let malformed = batch.path("malformed");
    let (reply, calls) = batch.audit(&malformed);
    assert_eq!(reply["ok"], false, "{reply}");
    assert_reads(&calls, 0, true);
    assert!(reply["stderr"].as_str().unwrap().contains("incomplete audit edge view"));
    assert!(!malformed.join("audit.json").exists());

    for (name, revision, policy, identity) in [
        ("new-revision", 8, "baseline", "a"),
        ("new-policy", 8, "updated", "a"),
        ("new-identity", 8, "updated", "b"),
        ("old-key", 7, "baseline", "a"),
    ] {
        batch.view(revision, policy, identity, "warm");
        let out = batch.path(name);
        let (reply, calls) = batch.audit(&out);
        assert_eq!(reply["ok"], true, "{reply}");
        assert_reads(&calls, 1, false);
        assert!(reply["stderr"].as_str().unwrap().contains("[zt-timing] audit.global:"));
    }
}

#[test]
fn term_link_plan_and_apply_read_only_the_book_titles() {
    let mut batch = Batch::new();
    let staging = batch.path("staging");
    fs::create_dir(&staging).unwrap();
    fs::write(staging.join("manifest.json"), r#"{"citation_key":"Book2020"}"#).unwrap();
    let staging = staging.to_str().unwrap();
    batch.view(7, "baseline", "a", "normal");
    let (plan, calls) = batch.request("term-link", &["-Step", "plan", "-Staging", staging]);
    assert_eq!(plan["ok"], true, "{plan}");
    let scoped_args = json!({"tree": "Book2020", "zone": "literature"});
    assert_eq!(args_for(&calls, "export_titles").collect::<Vec<_>>(), [&scoped_args]);

    batch.view(7, "baseline", "a", "human");
    let (apply, calls) = batch.request("term-link", &["-Step", "apply", "-Staging", staging, "-Apply"]);
    assert_eq!(apply["ok"], false, "{apply}");
    assert_eq!(args_for(&calls, "export_titles").collect::<Vec<_>>(), [&scoped_args]);
    assert_eq!(args_for(&calls, "get_cards").count(), 0);
    assert!(apply["stderr"].as_str().unwrap().contains(
        "the book tree `Book2020` is in the human Workspace; the pass changes only the agent Workspace"
    ));
}

#[test]
fn real_book_audits_alternate_at_one_revision_then_refresh_after_an_edit() {
    let archive = RealArchive::new();
    let alpha_anchor = archive.book("Alpha", "本章讨论企业如何融资。");
    let beta_anchor = archive.book("Beta", "本章讨论买者如何选择数量。");
    let alpha_model = archive.successor(json!({"at": alpha_anchor, "kind": "side",
        "title": "融资模型", "body": "问题：企业能否融资。", "type": "model", "level": "formal"}));
    let beta_model = archive.successor(json!({"at": beta_anchor, "kind": "side",
        "title": "选择模型", "body": "问题：买者如何选择数量。", "type": "model", "level": "formal"}));
    archive.successor(json!({"at": beta_anchor, "kind": "side", "title": "书的论证结构",
        "body": "本卡是《Beta》的结构卡：按阅读顺序列出全书的论证。"}));

    let mut batch = archive.batch();
    let alpha_cold = batch.path("alpha-cold");
    let beta_warm = batch.path("beta-warm");
    let alpha_warm = batch.path("alpha-warm");
    let beta_warm_again = batch.path("beta-warm-again");
    let alpha = real_audit(&mut batch, "Alpha", &alpha_cold, true);
    let beta = real_audit(&mut batch, "Beta", &beta_warm, false);
    real_audit(&mut batch, "Alpha", &alpha_warm, false);
    real_audit(&mut batch, "Beta", &beta_warm_again, false);
    assert_eq!(alpha["archive_revision"], beta["archive_revision"]);
    assert_eq!(alpha["books"][0]["models"]["count"], 1);
    assert_eq!(alpha["books"][0]["models"]["list"][0]["address"], alpha_model);
    assert_eq!(beta["books"][0]["models"]["count"], 1);
    assert_eq!(beta["books"][0]["models"]["list"][0]["address"], beta_model);
    assert_audit_parity(&alpha_cold, &alpha_warm);
    {
        let mut reference = archive.batch();
        let beta_cold = reference.path("beta-cold");
        real_audit(&mut reference, "Beta", &beta_cold, true);
        assert_audit_parity(&beta_cold, &beta_warm);
        assert_audit_parity(&beta_cold, &beta_warm_again);
    }

    let before = beta["archive_revision"].as_u64().unwrap();
    let prior = archive.mcp("get_card", json!({"at": alpha_anchor}));
    archive.mcp("edit_card", json!({"at": alpha_anchor, "base": prior["text"],
        "body": "本章讨论企业如何融资。第二节讨论还款条件。"}));
    let revision = archive.mcp("get_cards", json!({"addresses": [], "view": "text"}))["archive_revision"]
        .as_u64().unwrap();
    assert!(revision > before);
    let beta_after = batch.path("beta-after-edit");
    let refreshed = real_audit(&mut batch, "Beta", &beta_after, true);
    assert_eq!(refreshed["archive_revision"].as_u64(), Some(revision));
    let beta_after_warm = batch.path("beta-after-edit-warm");
    real_audit(&mut batch, "Beta", &beta_after_warm, false);
    assert_audit_parity(&beta_after, &beta_after_warm);
}

#[test]
fn real_audit_resolves_promoted_attached_subtree_handles() {
    let archive = RealArchive::new();
    let book = archive.mcp("create_literature", json!({
        "bibtex": "@book{Hart1995, title={Firms, Contracts, and Financial Structure}}",
    }));
    assert_eq!(book["address"], "Hart1995");
    let destination = archive.mcp("create_topic", json!({"title": "Promoted claims"}));
    assert_eq!(destination["address"], "0/0");
    let topic = archive.mcp("create_topic", json!({"title": "Topic with a subtree"}));
    assert_eq!(topic["address"], "1/0");
    for number in 1..=4 {
        let tree = archive.mcp("create_connection_tree", json!({"title": format!("Connection {number}")}));
        assert_eq!(tree["tree"], format!("~{number}"));
    }

    let cases = [
        ("Hart1995", "Hart1995~1#4", "0/1"),
        ("1", "1~1#4", "0/2"),
        ("~4", "~4~1#4", "0/3"),
    ];
    for (host, alias, home) in cases {
        let subtree = archive.mcp("create_connection_tree", json!({"attached_to": host}));
        let mut parent = subtree["coord"].as_str().unwrap().to_owned();
        for number in 1..=4 {
            let native = archive.mcp("create_connection_card", json!({
                "tree": subtree["tree"], "parent_coord": parent, "edge": "direct",
                "title": format!("Claim {number} from {host}"),
            }));
            parent = native["coord"].as_str().unwrap().to_owned();
            if number == 4 {
                assert_eq!(native["address"], alias);
            }
        }
        let plan = archive.mcp("promote_card", json!({"at": alias, "to": home}));
        let promoted = archive.mcp("promote_card", json!({
            "at": alias, "to": home, "confirm": plan["confirm"], "plan_hash": plan["plan_hash"],
            "expected_revision": plan["expected_revision"],
        }));
        assert_eq!(promoted["applied"], true, "{promoted}");
        assert_eq!(promoted["address"], home);
    }

    let aliases = cases.map(|(_, alias, _)| alias);
    let source = archive.successor(json!({
        "at": "Hart1995", "kind": "direct", "title": "Claims about ownership",
        "body": format!("See [[{}]], [[{}]], and [[{}]].", aliases[0], aliases[1], aliases[2]),
    }));
    let mut batch = archive.batch();
    let out = batch.path("promoted-handles");
    // A workspace audit builds inbound edges from the authored Link spellings.
    let reply = batch.dispatch("audit", &["-Out", out.to_str().unwrap(), "-SkipModels"]);
    assert_eq!(reply["ok"], true, "{reply}");

    let cards = read_json(&out.join("audit-cards.json"));
    let card_at = |at: &str| cards.as_array().unwrap().iter()
        .find(|card| card["address"] == at).unwrap_or_else(|| panic!("audit omitted {at}"));
    assert_eq!(card_at(&source)["links"], json!(aliases));
    for (_, alias, home) in cases {
        assert_eq!(card_at(home)["inbound"], json!([source]), "{alias} should resolve to {home}");
    }
}

#[test]
fn real_underscore_key_term_link_applies_the_frozen_bodies_and_converges() {
    let archive = RealArchive::new();
    let key = "Audit_Key";
    let anchor = archive.book(key, "生产函数影响均衡。均衡是稳定的。");
    let list = archive.successor(json!({
        "at": anchor, "kind": "side", "title": "术语表：《Audit_Key》的 1 个术语", "type": "term",
        "body": concat!("术语表：《Audit_Key》的 1 个术语。本书的卡片用左列的术语。\n\n术语表\n\n",
            "| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n",
            "| 均衡 | — | 稳定状态 | §1 |\n\n来源：[[Audit_Key]]")
    }));
    let head = archive.successor(json!({"at": list, "kind": "side", "title": "均衡", "type": "term", "term": "均衡",
        "body": "术语：均衡\n类别：概念\n首次定义：§1\n\n## 释义\n\n均衡是稳定的状态。\n\n来源：[[Audit_Key]] §1"}));
    let mut batch = archive.batch();
    let staging = batch.path("underscore-book");
    fs::create_dir(&staging).unwrap();
    fs::write(staging.join("manifest.json"), json!({"citation_key": key, "book_title": key}).to_string()).unwrap();
    let plan_path = staging.join("term-link/plan.json");
    let apply_path = staging.join("term-link/apply.json");
    let staging = staging.to_str().unwrap();
    let plan_args = ["-Step", "plan", "-Staging", staging, "-CitationKey", key];
    let apply_args = ["-Step", "apply", "-Staging", staging, "-CitationKey", key, "-Apply"];
    let reply = batch.dispatch("term-link", &plan_args);
    assert_eq!(reply["ok"], true, "{reply}");
    let plan = read_json(&plan_path);
    assert_eq!(plan["book"]["citation_key"], key);
    let changed: Vec<_> = plan["cards"].as_array().unwrap().iter().filter(|card| card["changed"] == true).collect();
    let source = changed.iter().find(|card| card["address"] == anchor).expect("the anchor gains a Term link");
    assert!(source["new_body"].as_str().unwrap().contains(&format!("[[均衡@{head}]]")));

    let reply = batch.dispatch("term-link", &apply_args);
    assert_eq!(reply["ok"], true, "{reply}");
    let applied = read_json(&apply_path);
    assert_eq!(applied["complete"], true);
    assert_eq!(applied["book"]["citation_key"], key);
    assert_eq!(applied["plan"]["hash"], plan["plan_hash"]);
    assert_eq!(applied["plan"]["revised"], false);
    assert_eq!(applied["summary"]["cards_written"].as_u64(), Some(changed.len() as u64));
    for card in changed {
        let live = archive.mcp("get_card", json!({"at": card["address"]}));
        assert_eq!(live["body"], card["new_body"], "{}", card["address"]);
    }

    let reply = batch.dispatch("term-link", &plan_args);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(read_json(&plan_path)["counts"]["cards_changed"], 0);
    let reply = batch.dispatch("term-link", &apply_args);
    assert_eq!(reply["ok"], true, "{reply}");
    let converged = read_json(&apply_path);
    assert_eq!(converged["no_op"], true);
    assert_eq!(converged["summary"]["cards_written"], 0);
    assert_eq!(converged["archive"]["revision_after"], applied["archive"]["revision_after"]);
}
