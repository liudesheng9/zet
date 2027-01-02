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
    check_contract: {policy_hash: config.policy, archive: {revision: config.revision}},
    ...(config.reset_gen === undefined ? {} : {reset_gen: config.reset_gen})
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
const change = config.change;
const find = at => cards.find(card => card.address === at);
let model;
let incident = [{source: 'Book2020/1|a', target: 'Peer2021/1|a', kind: 'corresponds'}];
if (change) {
    const target = 'Book2020/1|a';
    const local = find(target);
    // The later revision returns the replacement Card at the same address.
    if (change === 'recreated') local.card_id = `recreated-${target}`;
    const root = 'Peer2021/1|m|a';
    const head = 'Book2020/1|m';
    local.body = change === 'local' ? '合同乙。' : '合同甲。';
    local.text = `# ${local.title}\n\n${local.body}`;
    cards.push(card('Book2020/1|b', 'Book2020', 'regular', 'idea', '另一主张',
        {edge: 'side', parent_address: 'Book2020/1'}));
    cards.push(card('Book2020/1|t', 'Book2020', 'regular', 'term', '均衡',
        {term: '均衡', body: '## 书中的说法\n\n「原书说均衡。」'}));
    cards.push(card(head, 'Book2020', 'regular', 'model', '模型', {body: `**引入**\n\n整块 [[${root}]]`}));
    const part = (address, title, body) => ({address, title, body, facet: '推导'});
    const shared = part(root, '共享推导', change === 'derivation' ? '**思路**\n\n推导乙。\n\n**解读**\n\n解释结论。' : '推导甲。');
    const added = part('Peer2021/1|m|b', '前提推导', '这个前提先于共享推导。');
    const closure = change === 'closure' ? [added] : [];
    model = {archive_revision: archive.archive_revision, archive_identity: archive.archive_identity,
        head: find(head), level: 'formal', parts: [shared, ...closure],
        imports: [{root, mode: 'block', members: [root], closure: closure.map(row => row.address)}],
        build: {order: [shared, ...closure].map(row => ({address: row.address, line: 'shared'}))}};
    for (const row of [shared, ...closure]) cards.push(card(row.address, 'Peer2021', 'regular', 'model', row.title, row));
    const a = 'Peer2021/1|a';
    const b = 'Peer2021/1|b';
    Object.assign(find(a), {parent_address: 'Peer2021/1', edge: 'side',
        body: `使用[[${change === 'label' ? '平衡' : '均衡'}@Book2020/1|t]]。`});
    cards.push(card(b, 'Peer2021', 'regular', 'idea', '第二个分册候选', {parent_address: 'Peer2021/1', edge: 'side'}));
    incident = [{source: a, target, kind: 'corresponds'}];
    local.links = [];
    local.kinds = {};
    if (change === 'inbound') incident.push({source: b, target, kind: 'corresponds'});
    if (change === 'target-live') {
        cards.push(card('Peer2021/1|z', 'Peer2021', 'regular', 'idea', '原先缺失的对象'));
        local.links.push('Peer2021/1|z');
        incident.push({source: target, target: 'Peer2021/1|z', kind: null});
    }
}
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
        case 'book_audit_edges': {
            const external = [...new Set(incident.flatMap(edge => [edge.source, edge.target]))]
                .filter(at => !at.startsWith('Book2020')).map(at => {
                    const {body, text, ...endpoint} = find(at);
                    return endpoint;
                });
            view = {...archive, tree: args.tree,
                edges: incident, external_endpoints: external};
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
        }
        case 'get_register': view = {entries: [], parts: change ? [{place: 'ok',
            address: change === 'register' ? 'Peer2021/1|a' : 'Book2020/1|b'}] : [], entry_next_offset: null}; break;
        case 'list_hubs': view = {hubs: [{address: '0/2'}], missing: [], counts: {total: 1}}; break;
        case 'get_hub': view = {address: '0/2', lines: [], unreached_count: 1}; break;
        case 'list_broken_links': view = {broken: change === 'target-live' ? [] : [{from: 'Book2020/1|a'}]}; break;
        case 'get_tree_models':
            view = {...archive, models: [model], complete: true, missing: []};
            break;
        case 'get_terms': {
            if (change === 'terms-unavailable') {
                send({isError: true, content: [{type: 'text', text: 'fixture Term evidence unavailable'}]});
                continue;
            }
            const label = change === 'label' ? '平衡' : '均衡';
            const uses = change ? [{source: 'Peer2021/1|a', target: 'Book2020/1|t', label, count: 1}] : [];
            const faults = change === 'label' ? [{fault: 'term_label_mismatch', source: 'Peer2021/1|a',
                target: 'Book2020/1|t', label, term: '均衡'}] : [];
            view = {archive_revision: archive.archive_revision, archive_identity: archive.archive_identity,
                list: 'Book2020/1', tree: args.at, rows: [], heads: [], parts: [], unfiled: [], faults,
                coverage: {rows: 0, published: 0, missing: 0, heads: 0, parts: 0, unfiled: 0, uses: uses.length},
                uses, complete: true};
            break;
        }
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
fn book_validation_shares_workspace_addresses_and_matches_public_book_findings() {
    let mut batch = Batch::new();
    batch.view(7, "baseline", "a", "normal");
    let public = batch.path("public-audit");
    let internal = batch.path("internal-audit");
    let (reply, _) = batch.audit(&public);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["stderr"].as_str().unwrap().contains("audit.workspace-index:"));
    let (reply, calls) = batch.request("audit", &[
        "-Out", internal.to_str().unwrap(), "-CitationKey", "Book2020", "-SkipModels",
        "-Profile", "book-validation",
    ]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_reads(&calls, 0, true);
    assert!(!reply["stderr"].as_str().unwrap().contains("audit.workspace-index:"), "{reply}");
    for args in args_for(&calls, "get_cards") {
        assert!(args["addresses"].as_array().unwrap().iter().all(|at| {
            at.as_str().unwrap().starts_with("Book2020")
        }), "{args}");
    }
    let report = semantic_report(&internal);
    let public_report = semantic_report(&public);
    assert_eq!(report["books"], public_report["books"]);
    assert_eq!(report["workspace"]["unattributed"]["count"], public_report["workspace"]["unattributed"]["count"]);
    assert!(report["workspace"]["unattributed"].get("list").is_none());
    assert!(report["workspace"]["unattributed"].get("orphans").is_none());
    for name in ["audit-cards.json", "audit-faults.txt"] {
        assert_eq!(fs::read(internal.join(name)).unwrap(), fs::read(public.join(name)).unwrap());
    }
    let reference = &report["sidecars"]["addresses_ref"];
    let shared = Path::new(reference["path"].as_str().unwrap());
    let addresses = fs::read(public.join("audit-addresses.txt")).unwrap();
    assert_eq!(fs::read(shared).unwrap(), addresses);
    assert_eq!(reference["count"], String::from_utf8(addresses).unwrap().lines().count());
    let other = batch.path("internal-again");
    let args = ["-Out", other.to_str().unwrap(), "-CitationKey", "Book2020", "-SkipModels",
        "-Profile", "book-validation"];
    assert_eq!(batch.dispatch("audit", &args)["ok"], true);
    assert_eq!(semantic_report(&other)["sidecars"]["addresses_ref"], *reference);
    let peer = batch.path("peer-audit");
    let (reply, calls) = batch.request("audit", &["-Out", peer.to_str().unwrap(), "-CitationKey", "Peer2021",
        "-SkipModels", "-Profile", "book-validation"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(semantic_report(&peer)["sidecars"]["addresses_ref"], *reference);
    assert!(!reply["stderr"].as_str().unwrap().contains("audit.workspace-index:"), "{reply}");
    assert_eq!(args_for(&calls, "export_titles").count(), 0);
    assert_eq!(args_for(&calls, "book_audit_edges").next().unwrap()["include_workspace_facts"], false);
    fs::write(shared, "truncated\n").unwrap();
    let reply = batch.dispatch("audit", &args);
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(reply["stderr"].as_str().unwrap().contains("SHA-256"), "{reply}");
}

fn matrix_audit(batch: &mut Batch, out: &Path, change: &str, revision: u64, policy: &str,
    retained: Option<&Path>) -> (Value, Value, Vec<Value>) {
    fs::write(batch.path("view.json"), json!({"revision": revision, "policy": policy,
        "identity": "a", "mode": "normal", "change": change,
        "reset_gen": if change == "reset" { 1 } else { 0 }}).to_string()).unwrap();
    let mut args = vec!["-Out", out.to_str().unwrap(), "-CitationKey", "Book2020", "-Profile", "book-validation"];
    if let Some(retained) = retained {
        args.extend(["-RetainedAudit", retained.to_str().unwrap()]);
    }
    let (reply, calls) = batch.request("audit", &args);
    assert_eq!(reply["ok"], true, "{reply}");
    let report = semantic_report(out);
    let certificate = read_json(&out.join("effective-input-certificate.json"));
    assert_eq!(reply["stderr"].as_str().unwrap().contains("audit.check:"), report["reused_book_computation"] == false, "{reply}");
    (report, certificate, calls)
}

#[test]
fn audit_certificate_binds_equal_length_bodies_imports_labels_register_and_incident_edges() {
    let mut batch = Batch::new();
    let scheduled = batch.path("scheduled-inputs");
    let out = batch.path("effective-inputs");
    let (baseline, certificate, _) = matrix_audit(&mut batch, &scheduled, "base", 7, "baseline", None);
    assert_eq!(baseline["effective_input_certificate"]["reuse_eligible"], true);
    let retained = scheduled.join("audit.json");
    let (control, unchanged, _) = matrix_audit(&mut batch, &out, "base", 8, "baseline", Some(&retained));
    assert_eq!(control["reused_book_computation"], true, "{control}");
    assert_eq!(control["computed_at_revision"], 7);
    assert_eq!(control["attested_at_revision"], 8);
    assert_eq!(certificate["payload_sha256"], unchanged["payload_sha256"]);
    let card_at = |at: &str| read_json(&out.join("audit-cards.json")).as_array().unwrap().iter()
        .find(|row| row["address"] == at).unwrap().clone();
    let old_body_len = card_at("Book2020/1|a")["body"].as_str().unwrap().len();
    assert_eq!(card_at("Book2020/1|a")["inbound_kinded"], 1);
    assert_eq!(baseline["books"][0]["bridges"]["in"]["books"]["Peer2021"], 1);
    assert!(!baseline["books"][0]["orphans"]["list"].as_array().unwrap().contains(&json!("Book2020/1|b")));
    let cases = [
        ("local", "members_sha256"),
        ("derivation", "models_sha256"),
        ("closure", "models_sha256"),
        ("label", "terms_sha256"),
        ("register", "classification_sha256"),
        ("inbound", "relations_sha256"),
        ("target-live", "relations_sha256"),
        ("policy", "contract_sha256"),
        ("reset", "options_sha256"),
    ];
    for (index, (change, digest)) in cases.into_iter().enumerate() {
        let policy = if change == "policy" { "different-policy" } else { "baseline" };
        let (report, changed, calls) = matrix_audit(&mut batch, &out, change, 9 + index as u64, policy, Some(&retained));
        assert_ne!(certificate[digest], changed[digest], "{change}: {digest}");
        assert_eq!(report["reused_book_computation"], false, "{change}: {report}");
        assert_eq!(report["computed_at_revision"], report["attested_at_revision"], "{change}");
        assert_eq!(args_for(&calls, "get_terms").count(), 1);
        assert!(args_for(&calls, "get_cards").all(|args| args["addresses"].as_array().unwrap()
            .iter().all(|at| at == "Peer2021/1|a" || at.as_str().unwrap().starts_with("Book2020"))), "{change}: {calls:?}");
        match change {
            "local" => {
                let body = card_at("Book2020/1|a")["body"].as_str().unwrap().to_owned();
                assert_eq!(body.len(), old_body_len);
                assert_eq!(body, "合同乙。");
            }
            "derivation" => assert_eq!(report["books"][0]["models"]["explained"], 1),
            "closure" => assert_eq!(report["books"][0]["models"]["derivations"], 2),
            "label" => assert_eq!(report["books"][0]["terms"]["faults"]["by_fault"]["term_label_mismatch"], 1),
            "register" => {
                assert_eq!(card_at("Book2020/1|a")["inbound_kinded"], 0);
                assert!(report["books"][0]["bridges"]["in"]["books"]["Peer2021"].is_null());
                assert!(report["books"][0]["orphans"]["list"].as_array().unwrap().contains(&json!("Book2020/1|b")));
            }
            "inbound" => assert_eq!(card_at("Book2020/1|a")["inbound_kinded"], 2),
            "target-live" => {
                assert_eq!(baseline["workspace"]["broken_links"], 1);
                assert_eq!(report["workspace"]["broken_links"], 0);
                assert_eq!(report["books"][0]["broken_links"], 0);
            }
            "policy" => {
                assert_eq!(report["gate"]["policy_hash"], "different-policy");
                assert_eq!(certificate["members_sha256"], changed["members_sha256"]);
            }
            "reset" => assert_eq!(certificate["members_sha256"], changed["members_sha256"]),
            _ => unreachable!(),
        }
    }
}

#[test]
fn audit_certificate_recomputes_when_an_identical_card_is_recreated_at_the_same_address() {
    let mut batch = Batch::new();
    let scheduled = batch.path("scheduled-recreated-card");
    let out = batch.path("recreated-card");
    let (baseline, original, _) = matrix_audit(&mut batch, &scheduled, "base", 7, "baseline", None);
    assert_eq!(baseline["effective_input_certificate"]["reuse_eligible"], true);
    assert_eq!(original["schema"], 1);
    let retained = scheduled.join("audit.json");
    let (control, unchanged, _) = matrix_audit(&mut batch, &out, "base", 8, "baseline", Some(&retained));
    assert_eq!(control["reused_book_computation"], true, "{control}");
    assert_eq!(original["members_sha256"], unchanged["members_sha256"]);

    let (report, changed, _) = matrix_audit(&mut batch, &out, "recreated", 9, "baseline", Some(&retained));
    assert_eq!(report["effective_input_certificate"]["reuse_eligible"], true);
    assert_eq!(report["reused_book_computation"], false, "{report}");
    assert_eq!(report["computed_at_revision"], 9);
    assert_eq!(report["attested_at_revision"], 9);
    assert_ne!(original["members_sha256"], changed["members_sha256"]);
    let card_at = |dir: &Path| read_json(&dir.join("audit-cards.json")).as_array().unwrap().iter()
        .find(|row| row["address"] == "Book2020/1|a").unwrap().clone();
    let mut before = card_at(&scheduled);
    let mut after = card_at(&out);
    assert_eq!(before["inbound_kinded"], 1);
    assert_eq!(before.as_object_mut().unwrap().remove("card_id"), Some(json!("id-Book2020/1|a")));
    assert_eq!(after.as_object_mut().unwrap().remove("card_id"), Some(json!("recreated-Book2020/1|a")));
    assert_eq!(before, after, "the replacement changes only the Card ID");
}

#[test]
fn audit_certificate_binds_quotation_only_sections_and_effective_gate_policy() {
    let mut batch = Batch::new();
    let out = batch.path("staged-audit");
    let sections = out.join("sections");
    fs::create_dir_all(&sections).unwrap();
    fs::write(out.join("manifest.json"), json!({"citation_key": "Book2020", "groups": [
        {"n": 1, "id": "g01", "sections": ["s01.md"], "anchor": "Book2020/1"}
    ]}).to_string()).unwrap();
    fs::write(sections.join("s01.md"), "用同一章节检查笔记对原文段落的覆盖情况。\n").unwrap();
    let quote = sections.join("s02.md");
    fs::write(&quote, "原书说均衡。\n").unwrap();
    let (first, original, _) = matrix_audit(&mut batch, &out, "base", 7, "baseline", None);
    assert!(!fs::read_to_string(out.join("audit-faults.txt")).unwrap().contains(" book_quote "));
    let saved = batch.path("retained-quote-audit");
    fs::create_dir(&saved).unwrap();
    for name in ["audit.json", "audit-cards.json", "audit-faults.txt", "effective-input-certificate.json"] {
        fs::copy(out.join(name), saved.join(name)).unwrap();
    }
    let retained = saved.join("audit.json");
    let (report, later, _) = matrix_audit(&mut batch, &out, "base", 8, "baseline", Some(&retained));
    assert_eq!(report["reused_book_computation"], true);
    assert_eq!(original["contract_sha256"], later["contract_sha256"]);
    let (_, policy, _) = matrix_audit(&mut batch, &out, "base", 9, "different-policy", None);
    assert_ne!(original["contract_sha256"], policy["contract_sha256"]);
    assert_eq!(original["members_sha256"], policy["members_sha256"]);
    fs::write(&quote, "原书说失衡。\n").unwrap();
    let (changed, certificate, _) = matrix_audit(&mut batch, &out, "base", 10, "baseline", Some(&retained));
    assert_eq!(changed["reused_book_computation"], false);
    assert_eq!(first["coverage_inputs"], changed["coverage_inputs"]);
    assert_ne!(original["staging_sha256"], certificate["staging_sha256"]);
    assert!(fs::read_to_string(out.join("audit-faults.txt")).unwrap().contains("Book2020/1|t book_quote "));
    let cards = read_json(&out.join("audit-cards.json"));
    assert!(cards.as_array().unwrap().iter().all(|card| card.get("verified_quotes").is_none()));
}

#[test]
fn retained_book_computation_requires_complete_term_evidence_on_both_revisions() {
    let mut batch = Batch::new();
    let complete = batch.path("complete-term-evidence");
    let unavailable = batch.path("unavailable-term-evidence");
    let refreshed = batch.path("refreshed-term-evidence");
    let (old, _, _) = matrix_audit(&mut batch, &complete, "base", 7, "baseline", None);
    assert_eq!(old["effective_input_certificate"]["reuse_eligible"], true);
    let (new, _, _) = matrix_audit(&mut batch, &unavailable, "terms-unavailable", 8, "baseline", Some(&complete.join("audit.json")));
    assert_eq!(new["reused_book_computation"], false);
    assert_eq!(new["effective_input_certificate"]["reuse_eligible"], false);
    assert_eq!(new["books"][0]["terms"]["status"], "degraded");
    let (new, _, _) = matrix_audit(&mut batch, &refreshed, "base", 9, "baseline", Some(&unavailable.join("audit.json")));
    assert_eq!(new["effective_input_certificate"]["reuse_eligible"], true);
    assert_eq!(new["reused_book_computation"], false);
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

fn prepare_clean_book(batch: &mut Batch, key: &str) -> PathBuf {
    let source = batch.path("certificate-book.md");
    fs::write(&source, concat!(
        "# 导论\n\n本书讲契约与所有权。\n\n",
        "# 第 1 章 不完全契约\n\n契约无法写明所有情形，因此所有权决定剩余控制权。\n\n",
        "# 第 2 章 债务与治理\n\n债务在违约时把控制权交给债权人，因此治理结构随融资方式改变。\n",
    )).unwrap();
    let out = batch.path(key);
    let staging = out.to_str().unwrap();
    let bibtex = format!("@book{{{key},title={{{key}}}}}");
    let setup = batch.dispatch("prepare", &[
        "-Source", source.to_str().unwrap(), "-Out", staging, "-CitationKey", key,
        "-BibTeX", &bibtex, "-StartHeading", "导论", "-EndHeading", "",
        "-MinUnitChars", "1", "-NoFigures", "-RunOptions",
        r#"{"terms":false,"events":false,"findings":false,"models":false,"hubs":false,"bridge":false}"#,
        "-Variant", "econ", "-Apply",
    ]);
    assert_eq!(setup["ok"], true, "{setup}");
    // Seed the already-completed upstream work exactly as the finalization fixture does.
    let conn = rusqlite::Connection::open(out.join("ledger.sqlite3")).unwrap();
    for (predicate, result) in [
        ("layer='digest'", r#"{"schema_version":1,"kind":"digest_completion","disposition":"verified","emitted":[],"owned":[],"receipt_keys":[]}"#),
        ("layer NOT IN ('cleanup','audit','digest')", r#"{"schema_version":1,"disposition":"verified"}"#),
    ] {
        conn.execute(&format!("UPDATE units SET state='done', attempts=1, result_json=?1 WHERE state<>'done' AND {predicate}"), [result]).unwrap();
    }
    out
}

fn schedule_prepared_book(batch: &mut Batch, key: &str, out: &Path, legacy: bool) -> PathBuf {
    let staging = out.to_str().unwrap();
    let audit = batch.dispatch("audit", &["-Out", staging, "-CitationKey", key, "-Profile", "book-validation"]);
    assert_eq!(audit["ok"], true, "{audit}");
    if legacy {
        let path = out.join("audit.json");
        let mut report = read_json(&path);
        report.as_object_mut().unwrap().remove("effective_input_certificate").unwrap();
        fs::write(path, report.to_string()).unwrap();
        fs::remove_file(out.join("effective-input-certificate.json")).unwrap();
    }
    let plan = batch.dispatch("finalize", &["-Step", "plan", "-Out", staging]);
    assert_eq!(plan["ok"], true, "{plan}");
    let plan = read_json(&out.join("finalize/audit-plan.json"));
    assert_eq!(plan["branch"], "no_fix", "{plan}");
    PathBuf::from(plan["audit"]["report"]["path"].as_str().unwrap())
}

fn schedule_clean_book(batch: &mut Batch) -> (PathBuf, PathBuf) {
    let key = "CertificateBook";
    let out = prepare_clean_book(batch, key);
    let retained = schedule_prepared_book(batch, key, &out, false);
    (out, retained)
}

#[test]
fn finalize_reattests_unrelated_edits_and_refreshes_zero_to_one_eligible_peer() {
    assert_finalization_refreshes_peer_count(0);
}

#[test]
fn finalize_reattests_an_existing_peer_set_when_an_eligible_book_is_added() {
    assert_finalization_refreshes_peer_count(100);
}

fn assert_finalization_refreshes_peer_count(initial: u64) {
    let archive = RealArchive::new();
    let peer = archive.book("Other2026", "本章比较企业融资。");
    for n in 0..initial {
        archive.successor(json!({"at": peer, "kind": "side", "title": format!("企业融资条件 {n}"), "body": "企业融资受成本约束。"}));
    }
    let mut batch = archive.batch();
    let (out, retained) = schedule_clean_book(&mut batch);
    let scheduled = read_json(&retained);
    assert_eq!(scheduled["books"][0]["bridges"]["peers"], initial);
    assert_eq!(scheduled["books"][0]["bridges"]["island"], if initial == 0 { Value::Null } else { json!(true) });
    let prior = archive.mcp("get_card", json!({"at": peer}));
    archive.mcp("edit_card", json!({"at": peer, "base": prior["text"], "body": "本章比较融资条件。"}));
    let added = archive.book("AddedPeer2027", "本章比较债务成本。");
    archive.successor(json!({"at": added, "kind": "side", "title": "企业按成本选择融资", "body": "企业融资受成本约束。"}));
    let final_reply = batch.dispatch("finalize", &["-Step", "final", "-Out", out.to_str().unwrap()]);
    assert_eq!(final_reply["ok"], true, "{final_reply}");
    assert!(!final_reply["stderr"].as_str().unwrap().contains("audit.check:"), "{final_reply}");
    let finalization = read_json(&out.join("finalize/final-report.json"));
    let entry = &finalization["audit"]["final"];
    assert_eq!(entry["reused_scheduling_audit"], false);
    assert_eq!(entry["reused_book_computation"], true);
    assert_eq!(entry["computed_at_revision"], scheduled["archive_revision"]);
    assert!(entry["computed_at_revision"].as_u64().unwrap() < entry["attested_at_revision"].as_u64().unwrap());
    let current_path = Path::new(entry["audit_path"].as_str().unwrap());
    let current = read_json(current_path);
    assert_eq!(current["books"][0]["bridges"]["peers"], initial + 1);
    assert_eq!(current["books"][0]["bridges"]["island"], true);
    for name in ["audit-cards.json", "audit-faults.txt"] {
        assert_eq!(fs::read(retained.with_file_name(name)).unwrap(), fs::read(current_path.with_file_name(name)).unwrap());
    }
    let original = read_json(&retained.with_file_name("effective-input-certificate.json"));
    let renewed = read_json(&current_path.with_file_name("effective-input-certificate.json"));
    assert_eq!(original["contract_sha256"], renewed["contract_sha256"]);
    assert_eq!(original["payload_sha256"], renewed["payload_sha256"]);
}

#[test]
fn supplied_final_report_is_verified_against_current_inputs() {
    let archive = RealArchive::new();
    let mut batch = archive.batch();
    let (out, retained) = schedule_clean_book(&mut batch);
    let supplied = retained.with_file_name("supplied.json");
    let good = read_json(&retained);
    let args = ["-Step", "final", "-Out", out.to_str().unwrap(), "-Report", supplied.to_str().unwrap()];
    for (path, replacement) in [
        ("/archive_identity/id", json!("wrong")), ("/scope", json!("WrongBook")),
        ("/gate/policy_hash", json!("wrong")), ("/limits/MaxSteps", json!(9)),
        ("/profile", json!("public")), ("/complete", json!(false)), ("/skip_models", json!(true)),
        ("/reset_gen", json!(99999)),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(path).unwrap() = replacement;
        fs::write(&supplied, bad.to_string()).unwrap();
        let result = batch.dispatch("finalize", &args);
        assert_eq!(result["ok"], false, "{path}: {result}");
    }
    for hash in ["cards_sha256", "addresses_sha256", "faults_sha256"] {
        let mut bad = good.clone();
        bad["sidecars"].as_object_mut().unwrap().remove(hash);
        fs::write(&supplied, bad.to_string()).unwrap();
        assert_eq!(batch.dispatch("finalize", &args)["ok"], false);
    }
    fs::write(&supplied, good.to_string()).unwrap();
    let extra = out.join("sections/s999.md");
    fs::write(&extra, "changed\n").unwrap();
    assert_eq!(batch.dispatch("finalize", &args)["ok"], false);
    assert!(!out.join("finalize/final-report.json").exists());
    fs::remove_file(extra).unwrap();
    let result = batch.dispatch("finalize", &args);
    assert_eq!(result["ok"], true, "{result}");
}

#[test]
fn finalize_refuses_corrupt_retained_certificate_and_bound_local_sidecars() {
    let archive = RealArchive::new();
    let mut batch = archive.batch();
    let (out, retained) = schedule_clean_book(&mut batch);
    archive.book("Changed2026", "本章说明土地契约。");
    for name in ["effective-input-certificate.json", "audit-cards.json", "audit-faults.txt"] {
        let path = retained.with_file_name(name);
        let original = fs::read(&path).unwrap();
        let mut damaged = original.clone();
        if damaged.pop().is_none() {
            damaged.push(b'x');
        }
        fs::write(&path, damaged).unwrap();
        let reply = batch.dispatch("finalize", &["-Step", "final", "-Out", out.to_str().unwrap()]);
        assert_eq!(reply["ok"], false, "{name}: {reply}");
        let error = reply["stderr"].as_str().unwrap();
        assert!(error.contains("SHA-256") && error.contains(name), "{name}: {reply}");
        assert!(!out.join("finalize/final-report.json").exists());
        fs::write(path, original).unwrap();
    }
}

#[test]
fn finalize_recomputes_when_an_uncovered_section_changes_at_the_same_archive_revision() {
    let archive = RealArchive::new();
    let mut batch = archive.batch();
    let (out, retained) = schedule_clean_book(&mut batch);
    let old = read_json(&retained);
    // This additional source is visible to the Term quote reader and absent from manifest coverage groups.
    fs::write(out.join("sections/s999.md"), "本节不在分组清单中。\n").unwrap();
    let reply = batch.dispatch("finalize", &["-Step", "final", "-Out", out.to_str().unwrap()]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["stderr"].as_str().unwrap().contains("audit.check:"), "{reply}");
    let finalization = read_json(&out.join("finalize/final-report.json"));
    let entry = &finalization["audit"]["final"];
    assert_eq!(entry["reused_scheduling_audit"], false);
    assert_eq!(entry["reused_book_computation"], false);
    assert_eq!(entry["attested_at_revision"], old["archive_revision"]);
    let old_certificate = read_json(&retained.with_file_name("effective-input-certificate.json"));
    let new_certificate = read_json(&Path::new(entry["audit_path"].as_str().unwrap())
        .with_file_name("effective-input-certificate.json"));
    assert_ne!(old_certificate["staging_sha256"], new_certificate["staging_sha256"]);
}

#[test]
fn finalize_recomputes_legacy_scheduling_audit_after_same_revision_quote_section_change() {
    let archive = RealArchive::new();
    let mut batch = archive.batch();
    let key = "CertificateBook";
    let out = prepare_clean_book(&mut batch, key);
    let section = out.join("sections/s999.md");
    fs::write(&section, "这段文字只提供引文证据。\n").unwrap();
    let retained = schedule_prepared_book(&mut batch, key, &out, true);
    let legacy = read_json(&retained);
    assert!(legacy.get("effective_input_certificate").is_none());
    assert!(!retained.with_file_name("effective-input-certificate.json").exists());
    fs::write(section, "这段引文证据已经改变。\n").unwrap();
    let reply = batch.dispatch("finalize", &["-Step", "final", "-Out", out.to_str().unwrap()]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["stderr"].as_str().unwrap().contains("audit.check:"), "{reply}");
    let finalization = read_json(&out.join("finalize/final-report.json"));
    let entry = &finalization["audit"]["final"];
    assert_eq!(entry["reused_scheduling_audit"], false);
    assert_eq!(entry["reused_book_computation"], false);
    assert_eq!(entry["attested_at_revision"], legacy["archive_revision"]);
}

#[test]
fn twenty_five_book_differential_fixture_reuses_23_and_invalidates_2() {
    let archive = RealArchive::new();
    let mut batch = archive.batch();
    let changed = ["johnson2000tunneling", "syverson2011what"];
    let keys: Vec<_> = changed.iter().map(|key| (*key).to_owned())
        .chain((0..23).map(|i| format!("fixture2027book{i:02}"))).collect();
    let prepared: Vec<_> = keys.iter().map(|key| prepare_clean_book(&mut batch, key)).collect();
    let revision = || archive.mcp("get_cards", json!({"addresses": [], "view": "text"}))["archive_revision"].as_u64().unwrap();
    let r1 = revision();
    let scheduled: Vec<_> = keys.iter().zip(&prepared).map(|(key, out)| {
        let retained = schedule_prepared_book(&mut batch, key, out, false);
        let report = read_json(&retained);
        assert_eq!(report["archive_revision"], r1, "{key}");
        assert_eq!(report["effective_input_certificate"]["reuse_eligible"], true, "{key}");
        read_json(&retained.with_file_name("effective-input-certificate.json"))
    }).collect();
    for key in changed {
        let root = archive.mcp("get_card", json!({"at": key}));
        archive.mcp("edit_card", json!({"at": key, "base": root["text"], "body": "这本书的导读正文已有更新。"}));
    }
    let r2 = revision();
    assert!(r2 > r1);
    let mut reused = 0;
    for ((key, out), old_certificate) in keys.iter().zip(&prepared).zip(&scheduled) {
        let reply = batch.dispatch("finalize", &["-Step", "final", "-Out", out.to_str().unwrap()]);
        assert_eq!(reply["ok"], true, "{key}: {reply}");
        let finalization = read_json(&out.join("finalize/final-report.json"));
        let entry = &finalization["audit"]["final"];
        let unchanged = !changed.contains(&key.as_str());
        assert_eq!(entry["reused_scheduling_audit"], false, "{key}: {entry}");
        assert_eq!(entry["reused_book_computation"], unchanged, "{key}: {entry}");
        assert_eq!(entry["computed_at_revision"], if unchanged { r1 } else { r2 }, "{key}");
        assert_eq!(entry["attested_at_revision"], r2, "{key}");
        let path = Path::new(entry["audit_path"].as_str().unwrap());
        let current = read_json(&path.with_file_name("effective-input-certificate.json"));
        assert_eq!(current["members_sha256"] == old_certificate["members_sha256"], unchanged, "{key}");
        reused += (entry["reused_book_computation"] == true) as u64;
    }
    assert_eq!((reused, keys.len() as u64 - reused), (23, 2));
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
