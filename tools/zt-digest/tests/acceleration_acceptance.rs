//! Acceptance tests for the five crash and concurrency boundaries in the acceleration proposal §9.2.
//! Owner: Xingtong Chen

use rusqlite::{Connection, OpenFlags, params};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::time::{Duration, UNIX_EPOCH};

#[path = "support/zt_program.rs"]
mod zt_program;

const BOOK: &str = "K";
const BIBTEX: &str = "@book{K,title={Acceptance Fixture}}";
const HEAD: &str = "K/1|a";
const PROOF_FACET: &str = "证明：平方非负";
const REJECTED_EXAMPLE: &str = "这个例子不满足假设。";

struct Zt {
    dir: tempfile::TempDir,
    config: PathBuf,
    archive: PathBuf,
    program: PathBuf,
}

impl Zt {
    fn new() -> Self {
        let program = zt_program::zt_program().expect("set ZT_TEST_ZT to the compiled zt binary");
        let dir = tempfile::tempdir().expect("scratch archive and staging");
        let zt = Self {
            config: dir.path().join("config"),
            archive: dir.path().join("archive"),
            dir,
            program,
        };
        success(&zt.run(&["config", "set", "archive_root", path_str(&zt.archive)]));
        success(&zt.run(&["up"]));
        zt
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .env("ZT_CONFIG_DIR", &self.config)
            .env("ZT_GUI_PORT", "0");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(&self.program).args(args).output().expect("run zt")
    }

    fn digest_command(&self, args: &[&str]) -> Command {
        let program = std::env::var_os("ZT_TEST_DIGEST")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_zt-digest").into());
        let mut command = self.command(program);
        command
            .args(args)
            .env("ZT_CHECK_ZT", &self.program)
            .env("ZT_COVERAGE_JUDGED", self.dir.path().join("coverage-judged"));
        command
    }

    fn digest(&self, args: &[&str]) -> Output {
        self.digest_command(args).output().expect("run zt-digest")
    }

    fn mcp(&self) -> Mcp {
        let mut child = self.command(&self.program)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start zt mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut mcp = Mcp { child, stdin, stdout, next: 1 };
        mcp.request("initialize", json!({
            "protocolVersion":"2025-06-18", "capabilities":{},
            "clientInfo":{"name":"zt-digest-tests","version":"1"}
        }));
        mcp.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        mcp
    }

    fn db(&self) -> Connection {
        Connection::open_with_flags(self.archive.join("zt.sqlite3"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("open scratch archive read-only")
    }

    fn prepare(&self, variant: &str) -> PathBuf {
        let source = self.dir.path().join("source.md");
        fs::write(&source, "# 导论\n\n本章讨论实数的平方。平方是非负的。\n\n# 参考\n\n略。\n").unwrap();
        let staging = self.dir.path().join("staging");
        let result = ok_json(&self.digest(&[
            "prepare", "-Source", path_str(&source), "-Out", path_str(&staging),
            "-CitationKey", BOOK, "-BibTeX", BIBTEX, "-BookTitle", "Acceptance Fixture",
            "-StartHeading", "导论", "-EndHeading", "参考", "-MinUnitChars", "1",
            "-NoFigures", "-NoEventCandidates", "-Variant", variant, "-Apply", "-Brief",
        ]));
        assert_eq!(result["groups"], 1, "{result}");
        staging
    }

    fn staging(&self) -> PathBuf {
        let staging = self.dir.path().join("staging");
        write_json(&staging.join("manifest.json"), &json!({
            "citation_key": BOOK, "book_title": "Acceptance Fixture", "staging": staging,
        }));
        staging
    }

    fn math(&self, staging: &Path, step: &str) -> Output {
        self.digest(&["math", "-Step", step, "-Staging", path_str(staging)])
    }

    fn lock_tree(&self, root: &str) {
        let output = self.run(&["gui"]);
        success(&output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let port = stdout.lines().find_map(|line| line.strip_prefix("port: "))
            .expect("scratch GUI port").parse().unwrap();
        let page = gui_request(port, "GET", "/", "", "");
        let (_, rest) = page.split_once("name=\"zt-token\" content=\"").expect("GUI token");
        let (token, _) = rest.split_once('"').unwrap();
        let post = |body: &Value| serde_json::from_str::<Value>(&gui_request(
            port, "POST", "/api/lock", token, &body.to_string(),
        )).expect("lock reply");
        let plan = post(&json!({"root":root}));
        assert_eq!(plan["applied"], false, "{plan}");
        let locked = post(&json!({"root":root, "confirm":"lock", "plan_hash":plan["plan"]["plan_hash"]}));
        assert_eq!(locked["applied"], true, "{locked}");
        assert_eq!(locked["lock"]["root"], root);
    }
}

impl Drop for Zt {
    fn drop(&mut self) {
        let _ = self.command(&self.program).arg("down").output();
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

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        loop {
            let mut line = String::new();
            assert!(self.stdout.read_line(&mut line).expect("read mcp") > 0, "mcp closed: {method}");
            if let Ok(reply) = serde_json::from_str::<Value>(&line)
                && reply["id"] == id
            {
                assert!(reply["error"].is_null(), "{method}: {reply}");
                return reply["result"].clone();
            }
        }
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        let result = self.request("tools/call", json!({"name":name,"arguments":arguments}));
        assert_eq!(result["isError"], false, "{name}: {result}");
        serde_json::from_str(string(&result["content"][0]["text"])).expect("MCP tool JSON")
    }

    fn refused(&mut self, name: &str, arguments: Value) -> Value {
        let result = self.request("tools/call", json!({"name":name,"arguments":arguments}));
        assert_eq!(result["isError"], true, "{name}: {result}");
        let refusal = &result["structuredContent"];
        assert!(refusal.is_object(), "{name}: {result}");
        refusal.clone()
    }

    fn cards(&mut self, addresses: &[&str]) -> Value {
        let result = self.call("get_cards", json!({"addresses":addresses,"view":"text"}));
        assert_eq!(result["complete"], true, "{result}");
        result
    }

    fn card(&mut self, at: &str) -> Value {
        let result = self.cards(&[at]);
        assert_eq!(result["cards"][0]["address"], at, "{result}");
        result["cards"][0].clone()
    }

    fn literature(&mut self, key: &str) {
        let root = self.call("create_literature", json!({
            "bibtex": format!("@book{{{key},title={{Acceptance Fixture}}}}"), "body":"全书索引。"
        }));
        assert_eq!(root["address"], key);
    }

    fn successor(&mut self, at: &str, kind: &str, mut fields: Value) -> String {
        fields["at"] = json!(at);
        fields["kind"] = json!(kind);
        string(&self.call("create_successor", fields)["address"]).to_owned()
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn gui_request(port: u16, method: &str, path: &str, token: &str, body: &str) -> String {
    let address = std::net::SocketAddr::from(([127_u8, 0, 0, 1], port));
    let timeout = Duration::from_secs(10);
    let mut stream = TcpStream::connect_timeout(&address, timeout).expect("connect to scratch GUI");
    stream.set_read_timeout(Some(timeout)).unwrap();
    stream.set_write_timeout(Some(timeout)).unwrap();
    write!(stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nX-ZT-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len(),
    ).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read GUI reply");
    let (headers, body) = response.split_once("\r\n\r\n").expect("GUI HTTP response");
    assert_eq!(headers.split_whitespace().nth(1), Some("200"), "{response}");
    body.to_owned()
}

fn success(output: &Output) {
    assert!(output.status.success(), "{}\nstdout: {}\nstderr: {}", output.status,
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

fn last_json(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().rev().find(|line| !line.trim().is_empty())
        .unwrap_or_else(|| panic!("no JSON: {}", String::from_utf8_lossy(&output.stderr)));
    serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}"))
}

fn ok_json(output: &Output) -> Value {
    success(output);
    last_json(output)
}

fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("expected a string: {value}"))
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("UTF-8 scratch path")
}

fn read_json(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn write_json(path: &Path, value: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn file_sha256(path: &Path) -> String {
    let bytes = fs::read(path).expect("read file for SHA-256");
    sha256(path, &bytes)
}

fn sha256(_scratch: &Path, data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bits.to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(add);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

fn authored_fingerprint(scratch: &Path, card: &Value) -> String {
    let projection = json!({
        "bibtex": card["bibtex"], "body": card["body"], "emphasis": card["emphasis"],
        "facet": card["facet"], "form": card["form"], "hub_level": null,
        "level": if card["type"] == "model" { card["level"].clone() } else { Value::Null },
        "title": card["title"], "type": card["type"],
    });
    sha256(scratch, &serde_json::to_vec(&projection).unwrap())
}

fn math_head(mcp: &mut Mcp, title: &str) -> String {
    mcp.successor("K/1", "side", json!({
        "type":"model", "form":"proposition", "level":"formal", "title":title,
        "body":"(C1) 实数的平方非负。",
    }))
}

fn proof_step(mcp: &mut Mcp, head: &str) -> String {
    mcp.successor(head, "side", json!({
        "facet":PROOF_FACET, "title":PROOF_FACET,
        "body":"实数与自身相乘，乘积非负。",
    }))
}

fn seed_claim(db: &Connection, unit: &str, owner: &str, token: i64, inputs: &Value, input_hash: &str) {
    let (layer, key) = unit.split_once('/').unwrap();
    let (key, rev) = key.rsplit_once('@').unwrap();
    assert_eq!(rev, "1");
    db.execute(
        "INSERT INTO units(id,layer,logical_key,revision,state,attempts,owner,claim_token,
                           lease_until,inputs_json,input_hash,created_at)
         VALUES(?1,?2,?3,1,'claimed',1,?4,?5,unixepoch()+3600,?6,?7,'fixture')",
        params![unit, layer, key, owner, token, inputs.to_string(), input_hash],
    ).unwrap();
}

fn completion_path(staging: &Path, layer: &str, unit_hash: &str, token: i64, sha: &str) -> PathBuf {
    staging.join(format!("math/completions/{layer}/{}-t{token}-{}.json", &unit_hash[..12], &sha[..12]))
}

fn completion_rows(db: &Connection, unit: &str) -> (Value, String, String, Value) {
    let row: (String, String, String, String) = db.query_row(
        "SELECT u.result_json,o.locator,o.fingerprint,o.data_json FROM units u
         JOIN outputs o ON o.unit_id=u.id WHERE u.id=?1 AND u.state='done'
           AND o.output_key='result' AND o.kind='file'",
        [unit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    (serde_json::from_str(&row.0).unwrap(), row.1, row.2, serde_json::from_str(&row.3).unwrap())
}

fn card_locations(db: &Connection) -> Vec<(String, String)> {
    db.prepare("SELECT i.card_id, coalesce(c.location,c.citation_key) FROM cards c
                JOIN card_identity i ON i.card_row=c.row_id AND i.status='live' ORDER BY i.card_id")
        .unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn receipt(db: &Connection, key: &str) -> Value {
    let raw: String = db.query_row("SELECT result_json FROM applied_ops WHERE op_key=?1", [key], |r| r.get(0)).unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn file_snapshot(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut entries = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if entry.file_type().unwrap().is_dir() {
                entries.insert(relative, None);
                dirs.push(path);
            } else {
                entries.insert(relative, Some(fs::read(path).unwrap()));
            }
        }
    }
    entries
}

fn stamp(path: &Path) -> std::time::SystemTime {
    fs::File::options().write(true).open(path).unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_600_000_000)).unwrap();
    modified(path)
}

fn modified(path: &Path) -> std::time::SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn immutable_evidence_replay_and_legacy_recovery() {
    let zt = Zt::new();
    let staging = zt.prepare("math");
    let mut mcp = zt.mcp();
    let mut ledger = Connection::open(staging.join("ledger.sqlite3")).unwrap();
    let boundary_file = staging.join("math/boundary/settled.json");
    let proof_file = staging.join("math/proof/applied.json");
    let mut boundary = json!({
        "schema_version":1, "kind":"boundary_settle", "candidates":[],
        "reviews":[], "deleted":[], "renames":[],
    });
    let mut proof = json!({"schema_version":1, "kind":"proof_apply", "reviewed":[]});
    let mut obligations = Vec::new();
    for n in 1_i64..=3 {
        let head = math_head(&mut mcp, &format!("命题 {n}：平方非负"));
        if n <= 2 {
            let step = proof_step(&mut mcp, &head);
            for address in [&head, &step] {
                let card = mcp.card(address);
                proof["reviewed"].as_array_mut().unwrap().push(json!({
                    "unit":head, "address":address, "verdict":"ok",
                    "before":authored_fingerprint(zt.dir.path(), &card),
                }));
            }
            obligations.push(("proof", n, json!({"plan":{"unit":head,
                "steps":[{"address":step,"facet":PROOF_FACET}]}}), &proof_file));
        }
        let example = mcp.successor(&head, "side", json!({
            "facet":"例子", "title":"例子：零的平方", "body":"零的平方是零。",
        }));
        boundary["candidates"].as_array_mut().unwrap().push(json!({
            "unit":head, "address":example, "facet":"例子", "supplied":false,
            "fingerprint":authored_fingerprint(zt.dir.path(), &mcp.card(&example)),
        }));
        obligations.push(("boundary", n, json!({"plan":{"unit":head,"need":["example"]}}), &boundary_file));
    }
    write_json(&boundary_file, &boundary);
    write_json(&proof_file, &proof);

    // Keep the payload bytes and old modification times so a silent overwrite cannot pass.
    let mut originals = Vec::new();
    for (layer, n, inputs, outputs) in obligations {
        let unit = format!("{layer}/{}@1", string(&inputs["plan"]["unit"]));
        let token = n + 6;
        let input_hash = sha256(zt.dir.path(), &serde_json::to_vec(&inputs).unwrap());
        seed_claim(&ledger, &unit, "acceptance", token, &inputs, &input_hash);
        let mut expected = json!({
            "schema_version":1, "kind":format!("{layer}_completion"), "unit":unit, "token":token,
            "layer":layer, "state":"done", "reused":false, "input_hash":input_hash,
            "disposition":if layer == "boundary" { "settled" } else { "reviewed" },
        });
        if layer == "boundary" {
            expected["candidates"] = json!(1);
            expected["kept"] = json!(1);
            expected["removed"] = json!([]);
            expected["renames"] = json!([]);
            expected["need"] = json!(["example"]);
            expected["checks"] = json!({"candidates":1,"kept":1,"removed":0});
        } else {
            expected["steps"] = json!(1);
            expected["fixed"] = json!(0);
            expected["untouched"] = json!(1);
            expected["checks"] = json!({"proof_steps":1,"fixed":0});
        }
        let payload = serde_json::to_vec_pretty(&expected).unwrap();
        let sha = sha256(zt.dir.path(), &payload);
        let unit_hash = sha256(zt.dir.path(), unit.as_bytes());
        let path = completion_path(&staging, layer, &unit_hash, token, &sha);
        let crash_time = if layer == "boundary" && n == 3 {
            // Simulate publication immediately before the ledger transaction committed.
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &payload).unwrap();
            let state: String = ledger.query_row("SELECT state FROM units WHERE id=?1", [&unit], |r| r.get(0)).unwrap();
            assert_eq!(state, "claimed");
            let outputs: i64 = ledger.query_row("SELECT COUNT(*) FROM outputs WHERE unit_id=?1", [&unit], |r| r.get(0)).unwrap();
            assert_eq!(outputs, 0);
            Some(stamp(&path))
        } else {
            assert!(!path.exists(), "duplicate completion path {}", path.display());
            None
        };
        let token_arg = token.to_string();
        let args = ["ledger", "done", "-Out", path_str(&staging), "-Unit", &unit,
            "-Token", &token_arg, "-Outputs", path_str(outputs)];
        let result = ok_json(&zt.digest(&args));
        let locator = fs::canonicalize(&path).unwrap();
        expected["result"] = json!({"path":locator,"sha256":sha});
        assert_eq!(result, expected);
        assert_eq!(fs::read(&path).unwrap(), payload);
        assert_eq!(file_sha256(&path), sha);
        if let Some(time) = crash_time {
            assert_eq!(modified(&path), time, "prepublished completion was overwritten");
            let replay = ok_json(&zt.digest(&args));
            assert_eq!(replay["reused"], true);
            assert_eq!(replay["result"], expected["result"]);
            assert_eq!(modified(&path), time);
        }
        let time = stamp(&path);
        originals.push((layer, n, unit, token, path, sha, payload, time));
    }
    let completions = staging.join("math/completions");
    assert_eq!(fs::read_dir(completions.join("boundary")).unwrap().count(), 3);
    assert_eq!(fs::read_dir(completions.join("proof")).unwrap().count(), 2);
    for (_, _, unit, _, path, sha, payload, time) in &originals {
        assert_eq!(modified(path), *time, "later unit overwrote {unit}");
        assert_eq!(fs::read(path).unwrap(), *payload);
        let (result, locator, fingerprint, output) = completion_rows(&ledger, unit);
        assert_eq!(PathBuf::from(&locator), fs::canonicalize(path).unwrap());
        assert_eq!(&fingerprint, sha);
        assert_eq!(result["result"], output);
    }

    // An old run kept a single filename per layer. The latest bytes survived while these
    // three units still pointed there with their own historical fingerprints.
    let tx = ledger.transaction().unwrap();
    let mut displaced = Vec::new();
    for (layer, n, unit, token, path, sha, payload, _) in &originals {
        let legacy = staging.join(format!("math/completion-{layer}.json"));
        fs::write(&legacy, payload).unwrap();
        if (*layer == "boundary" && *n <= 2) || (*layer == "proof" && *n == 1) {
            let old = fs::canonicalize(legacy).unwrap();
            tx.execute("UPDATE units SET result_json=json_set(result_json,'$.result.path',?2) WHERE id=?1",
                params![unit, path_str(&old)]).unwrap();
            tx.execute("UPDATE outputs SET locator=?2,data_json=json_set(data_json,'$.path',?2)
                        WHERE unit_id=?1 AND output_key='result'", params![unit, path_str(&old)]).unwrap();
            fs::remove_file(path).unwrap();
            displaced.push((unit, token, path, sha, payload, old));
        }
    }
    tx.commit().unwrap();
    assert_eq!(displaced.len(), 3);
    for (unit, _, path, sha, _, _) in &displaced {
        assert!(!path.exists());
        let (layer, _) = unit.split_once('/').unwrap();
        assert_ne!(&file_sha256(&staging.join(format!("math/completion-{layer}.json"))), *sha);
    }
    let history = |db: &Connection| -> Vec<(i64, String)> {
        db.prepare("SELECT seq,facts_json FROM events WHERE event='completed' ORDER BY seq")
            .unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap().collect::<rusqlite::Result<_>>().unwrap()
    };
    let before = history(&ledger);
    assert_eq!(before.len(), 5);
    let recover = ["ledger", "recover-math-evidence", "-Out", path_str(&staging)];
    assert_eq!(ok_json(&zt.digest(&recover)), json!({"ok":true,"checked":5,"intact":2,"recovered":3,"failed":0}));
    for (unit, token, path, sha, payload, old) in displaced {
        let new = fs::canonicalize(path).unwrap();
        assert_eq!(fs::read(&new).unwrap(), *payload);
        assert_eq!(file_sha256(path), *sha);
        let (result, locator, fingerprint, output) = completion_rows(&ledger, unit);
        assert_eq!(locator, path_str(&new));
        assert_eq!(&fingerprint, sha);
        assert_eq!(result["result"], json!({"path":new,"sha256":sha}));
        assert_eq!(output, result["result"]);
        let facts: String = ledger.query_row(
            "SELECT facts_json FROM events WHERE unit_id=?1 AND claim_token=?2 AND event='evidence_relocated'",
            params![unit, token], |r| r.get(0),
        ).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&facts).unwrap(), json!({"old_path":old,"new_path":new,"sha256":sha}));
    }
    assert_eq!(ok_json(&zt.digest(&recover)), json!({"ok":true,"checked":5,"intact":5,"recovered":0,"failed":0}));
    assert_eq!(history(&ledger), before);
    let relocated: i64 = ledger.query_row("SELECT COUNT(*) FROM events WHERE event='evidence_relocated'", [], |r| r.get(0)).unwrap();
    assert_eq!(relocated, 3);

    let owner = "math-steps boundary";
    let token = 10_i64;
    let head = math_head(&mut mcp, "命题 4：平方非负");
    let example = mcp.successor(&head, "side", json!({
        "facet":"例子", "title":"例子：一的平方", "body":"一的平方是一。",
    }));
    boundary["candidates"].as_array_mut().unwrap().push(json!({
        "unit":head, "address":example, "facet":"例子", "supplied":false,
        "fingerprint":authored_fingerprint(zt.dir.path(), &mcp.card(&example)),
    }));
    write_json(&boundary_file, &boundary);
    let unit = format!("boundary/{head}@1");
    let inputs = json!({"plan":{"unit":head,"need":["example"]}});
    let input_hash = sha256(zt.dir.path(), &serde_json::to_vec(&inputs).unwrap());
    seed_claim(&ledger, &unit, owner, token, &inputs, &input_hash);
    let mut expected = json!({
        "schema_version":1, "kind":"boundary_completion", "unit":unit, "token":token,
        "layer":"boundary", "state":"done", "reused":false, "input_hash":input_hash,
        "disposition":"settled", "candidates":1, "kept":1, "removed":[], "renames":[],
        "need":["example"], "checks":{"candidates":1,"kept":1,"removed":0},
    });
    let payload = serde_json::to_vec_pretty(&expected).unwrap();
    let sha = sha256(zt.dir.path(), &payload);
    let unit_hash = sha256(zt.dir.path(), unit.as_bytes());
    let path = completion_path(&staging, "boundary", &unit_hash, token, &sha);
    // Crash after the immutable file publish while the ledger still holds the live claim.
    assert!(!path.exists());
    fs::write(&path, &payload).unwrap();
    let claim_state = || -> (String, i64) {
        ledger.query_row("SELECT state,claim_token FROM units WHERE id=?1", [&unit],
            |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    assert_eq!(claim_state(), ("claimed".to_string(), token));
    let claimed_owner: String = ledger.query_row("SELECT owner FROM units WHERE id=?1", [&unit], |r| r.get(0)).unwrap();
    assert_eq!(claimed_owner, owner);
    let outputs: i64 = ledger.query_row("SELECT COUNT(*) FROM outputs WHERE unit_id=?1", [&unit], |r| r.get(0)).unwrap();
    assert_eq!(outputs, 0);
    let published = file_snapshot(&completions);
    let times: Vec<_> = published.iter().filter(|(_, bytes)| bytes.is_some()).map(|(file, _)| {
        let file = completions.join(file);
        let time = stamp(&file);
        (file, time)
    }).collect();

    let settled = ok_json(&zt.digest(&["math-settle", "-Out", path_str(&staging), "-Layer", "boundary",
        "-Evidence", "math/boundary/settled.json", "-Owner", owner]));
    assert_eq!(settled["settled"], 1, "{settled}");
    assert_eq!(settled["refused"], json!([]));
    assert_eq!(claim_state(), ("done".to_string(), token));
    let locator = fs::canonicalize(&path).unwrap();
    expected["result"] = json!({"path":locator,"sha256":sha});
    let (result, recorded_path, fingerprint, output) = completion_rows(&ledger, &unit);
    assert_eq!(result, expected);
    assert_eq!(PathBuf::from(recorded_path), locator);
    assert_eq!(fingerprint, sha);
    assert_eq!(output, expected["result"]);
    assert_eq!(file_sha256(&path), sha);
    assert_eq!(file_snapshot(&completions), published);
    for (file, time) in times {
        assert_eq!(modified(&file), time, "rewrote {}", file.display());
    }
}

#[test]
fn model_batch_interruption_recovers_without_duplicate_cards() {
    let zt = Zt::new();
    let staging = zt.prepare("econ");
    let mut mcp = zt.mcp();
    let head = mcp.successor("K/1", "side", json!({
        "type":"model", "level":"concept", "title":"实数平方的概念模型", "body":"问题：平方为何非负？",
    }));
    assert_eq!(head, HEAD);
    let work = staging.join("models/batch");
    let state_path = work.join("state.json");
    let manifest = read_json(&staging.join("manifest.json"));
    let section = format!("sections/{}:1", string(&manifest["groups"][0]["sections"][0]));
    let mut state = json!({
        "order":[head], "models":{(head.as_str()):{"level":"concept","status":"planned",
            "ids":{},"titles":{},"derive":[],"main":[],"split":0,"steps":{}}},
        "jobs":{}, "rereview":[], "reviews":[], "seq":0,
    });
    write_json(&state_path, &state);
    let parts = [
        ("A", "机制", "乘法规则", "说明实数相乘。"),
        ("B", "结论", "非负结果", "说明平方的符号。"),
        ("S", "背景", "绝对值", "说明绝对值的用途。"),
        ("O", "局限", "定义域", "说明讨论限于实数。"),
    ];
    let mut parts = parts.into_iter().map(|(id, facet, title, spec)| json!({
        "id":id, "facet":facet, "title":title, "spec":spec, "src":[section],
    })).collect::<Vec<_>>();
    parts[2]["line"] = json!("side");
    parts[2]["of"] = json!("A");
    parts[3]["line"] = json!("off");
    write_json(&work.join("K_1_a/plan.json"), &json!({
        "model":head, "level":"concept", "card":"解释实数平方为何非负。", "parts":parts,
    }));
    let db = zt.db();
    let card_count = || db.query_row("SELECT COUNT(*) FROM cards", [], |r| r.get::<_, i64>(0)).unwrap();
    let before = card_locations(&db);
    let before_count = card_count();
    let applied = ok_json(&zt.digest(&["model", "-Step", "apply", "-Work", path_str(&work), "-Staging", path_str(&staging)]));
    assert_eq!(applied["models"][0]["status"], "built", "{applied}");

    let built_state = read_json(&state_path);
    let built = &built_state["models"][&head];
    let committed = card_locations(&db);
    assert_eq!(committed.len(), before.len() + 4);
    assert_eq!(card_count(), before_count + 4);
    let mut saved_ops = built["ops"].as_object().unwrap().clone();
    assert_eq!(saved_ops.len(), 4);
    let mut pending = BTreeMap::new();
    let mut identities = BTreeMap::new();
    for (key, op) in &mut saved_ops {
        let stored = receipt(&db, key);
        assert_eq!(op["op_key"], key.as_str());
        assert_eq!(op["complete"], true);
        assert_eq!(op["card_id"], stored["card_id"]);
        assert_eq!(op["address"], stored["address"]);
        let location = (string(&stored["card_id"]).to_owned(), string(&stored["address"]).to_owned());
        assert!(committed.contains(&location));
        assert!(!before.contains(&location));
        let index: usize = string(&op["client_ref"]).strip_prefix('p').unwrap().parse().unwrap();
        assert!(pending.insert(index, key.clone()).is_none());
        identities.insert(key.clone(), stored);
        for field in ["complete", "receipt", "address", "card_id"] {
            op.as_object_mut().unwrap().remove(field);
        }
    }
    // Roll state.json and Card bodies back to the exact checkpoint right after the create
    // apply_batch committed and before Phase B skeleton edits or receipt recording ran.
    for stored in identities.values() {
        let addr = string(&stored["address"]);
        let card = mcp.cards(&[addr])["cards"][0].clone();
        if card["body"] != "待写" {
            mcp.call("edit_card", json!({"at": addr, "body": "待写", "base": card["text"]}));
        }
    }
    let head_card = mcp.cards(&[&head])["cards"][0].clone();
    mcp.call("edit_card", json!({"at": head, "body": "问题：平方为何非负？", "base": head_card["text"]}));
    let replay = &mut state["models"][&head];
    replay["plan_hash"] = built["plan_hash"].clone();
    replay["building"] = json!(true);
    replay["pending_build_batch"] = json!(pending.into_values().collect::<Vec<_>>());
    replay["ops"] = Value::Object(saved_ops);
    write_json(&state_path, &state);

    let ledger = Connection::open(staging.join("ledger.sqlite3")).unwrap();
    let unit = "models/g001-m0001@1";
    let inputs = json!({"header":head});
    seed_claim(&ledger, unit, "acceptance", 1, &inputs, &sha256(zt.dir.path(), &serde_json::to_vec(&inputs).unwrap()));
    let batches = staging.join("batches.json");
    let renew = staging.join("renew.json");
    write_json(&batches, &json!([{"work":work,"models":[head]}]));
    write_json(&renew, &json!([{"unit":unit,"token":1}]));
    let filled = ok_json(&zt.digest(&["model", "-Step", "fill", "-Staging", path_str(&staging),
        "-BatchesFile", path_str(&batches), "-RenewUnits", path_str(&renew)]));
    assert_eq!(filled["ok"], true, "{filled}");
    let recovered = read_json(&state_path);
    let current = &recovered["models"][&head];
    assert_eq!(current["status"], "built", "{current}");
    assert!(current.get("pending_build_batch").is_none());
    assert_eq!(current["ops"].as_object().unwrap().len(), 4);
    for (key, stored) in identities {
        let op = &current["ops"][&key];
        assert_eq!(op["complete"], true);
        assert_eq!(op["card_id"], stored["card_id"]);
        assert_eq!(op["address"], stored["address"]);
        assert_eq!(op["receipt"]["card_id"], stored["card_id"]);
        assert_eq!(op["receipt"]["address"], stored["address"]);
        assert_eq!(current["ids"][string(&op["part_id"])], stored["address"]);
        assert_eq!(receipt(&db, &key), stored);
    }
    assert_eq!(card_locations(&db), committed, "fill changed the Card identity/address set");
    assert_eq!(card_count(), before_count + 4, "fill inserted duplicate Cards");
}

fn write_journal(path: &Path, rows: &[Value]) -> Vec<u8> {
    let text = rows.iter().map(|row| format!("{row}\n")).collect::<String>();
    fs::write(path, &text).unwrap();
    text.into_bytes()
}

fn read_journal(path: &Path) -> Vec<Value> {
    fs::read_to_string(path).unwrap().lines()
        .map(|line| serde_json::from_str(line).expect("journal row")).collect()
}

#[test]
fn boundary_settle_retry_preserves_rename_journal() {
    let zt = Zt::new();
    let staging = zt.staging();
    let mut mcp = zt.mcp();
    mcp.literature(BOOK);
    assert_eq!(mcp.successor(BOOK, "direct", json!({"title":"章入口","body":"本章讨论实数。"})), "K/1");
    assert_eq!(math_head(&mut mcp, "平方非负"), HEAD);
    let mut candidates = Vec::new();
    let mut verdicts = Vec::new();
    let mut fingerprints = Vec::new();
    for (i, suffix) in ['a', 'b', 'c', 'd', 'e'].into_iter().enumerate() {
        let address = mcp.successor(HEAD, "side", json!({
            "facet":"例子", "title":format!("例子 {}", i + 1),
            "body":format!("第 {} 个候选例子。", i + 1),
        }));
        assert_eq!(address, format!("{HEAD}|{suffix}"));
        let card = mcp.card(&address);
        assert!(card["card_id"].is_string());
        fingerprints.push(authored_fingerprint(zt.dir.path(), &card));
        candidates.push(json!({"address":address,"unit":HEAD,"facet":"例子","supplied":true,"card_id":card["card_id"]}));
        verdicts.push(json!({"address":address,"verdict":if i < 3 { "wrong" } else { "ok" },"reason":REJECTED_EXAMPLE}));
    }
    let boundary = staging.join("math/boundary");
    write_json(&boundary.join("state.json"), &json!({"created":{"b-01":candidates}}));
    write_json(&boundary.join("out/v-b-01.json"), &json!({"verdicts":verdicts}));

    let mut moves = Vec::new();
    let mut deletions = Vec::new();
    // The first two confirmed deletions already committed. Each shifts the next rejected Card
    // into |a, and the journals retain the original addresses alongside the live move maps.
    let target = format!("{HEAD}|a");
    for (i, candidate) in candidates[..2].iter().enumerate() {
        assert_eq!(mcp.card(&target)["card_id"], candidate["card_id"]);
        let key = format!("acceptance/boundary/1/settle/d{i}");
        let ops = json!([{"op_key":key,"client_ref":"d0","tool":"delete_card","arguments":{"at":target}}]);
        let preview = mcp.call("apply_batch", json!({"items":ops,"preview":true}));
        assert_eq!(preview["plan"]["deleted"], json!([target]));
        let confirm = &preview["plan_hash"];
        let result = mcp.call("apply_batch", json!({"items":ops,"confirm":confirm}));
        assert_eq!(result["applied"], true, "{result}");
        let moved = &result["results"][0]["result"]["moved"];
        assert_eq!(moved.as_object().unwrap().len(), 4 - i);
        moves.push(json!({"i":i,"op_key":key,"moved":moved}));
        deletions.push(json!({"address":candidate["address"],"unit":HEAD,"facet":"例子",
            "reason":REJECTED_EXAMPLE,"confirm":confirm,"removed":fingerprints[i],"moved":moved,"op_key":key}));
    }
    let moves_path = boundary.join("settle-moves.jsonl");
    let deletions_path = boundary.join("settle-deletions.jsonl");
    let old_moves = write_journal(&moves_path, &moves);
    let old_deletions = write_journal(&deletions_path, &deletions);
    assert_eq!(mcp.card(&target)["card_id"], candidates[2]["card_id"]);

    let result = ok_json(&zt.math(&staging, "boundary-settle"));
    assert_eq!(result["deleted"], 3, "{result}");
    assert_eq!(result["kept"], 2, "{result}");
    assert_eq!(result["unreviewed"], 0, "{result}");
    assert!(fs::read(&moves_path).unwrap().starts_with(&old_moves));
    assert!(fs::read(&deletions_path).unwrap().starts_with(&old_deletions));
    let journal = read_journal(&moves_path);
    let deletion_journal = read_journal(&deletions_path);
    assert_eq!(journal.len(), 3);
    assert_eq!(deletion_journal.len(), 3);
    let settled = read_json(&boundary.join("settled.json"));
    assert_eq!(settled["renames"].as_array().unwrap().len(), 3);
    assert_eq!(settled["deleted"].as_array().unwrap().len(), 3);
    for i in 0..3 {
        assert_eq!(journal[i]["i"], i);
        assert_eq!(settled["renames"][i]["moved"], journal[i]["moved"]);
        assert_eq!(settled["deleted"][i]["address"], candidates[i]["address"]);
        assert_eq!(deletion_journal[i]["removed"], fingerprints[i]);
    }
    assert_eq!(settled["renames"][2]["moved"], json!({"K/1|a|b":"K/1|a|a","K/1|a|c":"K/1|a|b"}));
    assert_eq!(settled["candidates"].as_array().unwrap().len(), 5);
    for (i, live) in [(3, "K/1|a|a"), (4, "K/1|a|b")] {
        let original = string(&candidates[i]["address"]);
        let recorded = settled["candidates"].as_array().unwrap().iter()
            .find(|row| row["address"] == original).expect("survivor recorded");
        let mut address = original;
        for rename in settled["renames"].as_array().unwrap() {
            if let Some(next) = rename["moved"][address].as_str() {
                address = next;
            }
        }
        assert_eq!(address, live);
        let card = mcp.card(live);
        assert_eq!(card["card_id"], candidates[i]["card_id"]);
        assert_eq!(recorded["fingerprint"], fingerprints[i]);
        assert_eq!(recorded["fingerprint"], authored_fingerprint(zt.dir.path(), &card));
    }
    let live_cards = card_locations(&zt.db());
    assert_eq!(live_cards.len(), 5, "Literature root, anchor, unit head and two survivors");
    for deleted in &candidates[..3] {
        assert!(!live_cards.iter().any(|(id, _)| deleted["card_id"] == id.as_str()));
    }
}

#[test]
fn proof_apply_rejects_concurrent_edit_via_base_fingerprint() {
    let zt = Zt::new();
    let staging = zt.staging();
    let mut mcp = zt.mcp();
    mcp.literature(BOOK);
    assert_eq!(mcp.successor(BOOK, "direct", json!({"title":"章入口","body":"本章讨论实数。"})), "K/1");
    let head = math_head(&mut mcp, "平方非负");
    let step = proof_step(&mut mcp, &head);
    let base = mcp.cards(&[&step]);
    let card = &base["cards"][0];
    let before = authored_fingerprint(zt.dir.path(), card);
    let proof = staging.join("math/proof");
    let fixed_body = "若实数非负，两因子均非负。否则两因子均为负。两种情形的乘积均非负。";
    let plan = json!({"units":[{"unit":head,"model":head,"form":"proposition",
        "steps":[{"address":step,"facet":PROOF_FACET}],"fingerprints":{(step.as_str()):before}}]});
    let verdict = proof.join("out/p-01.json");
    write_json(&proof.join("plan.json"), &plan);
    write_json(&verdict, &json!({"verdicts":[{"address":step,"verdict":"fix",
        "reason":"分别说明两种符号。","body":fixed_body}]}));

    let edit = json!({"op_key":"acceptance/proof/1/proof-apply/p0","client_ref":"p0","tool":"edit_card",
        "arguments":{"at":step,"card_id":card["card_id"],"body":fixed_body,"base_fingerprint":before}});
    let preview = mcp.call("apply_batch", json!({"items":[edit],"preview":true}));
    assert_eq!(preview["complete"], true, "the edit must be valid before the race: {preview}");
    assert_eq!(preview["results"][0]["result"]["before_fingerprint"], before);
    let pending = proof.join("apply-pending.json");
    let mut operation = edit.clone();
    operation["review_index"] = json!(0);
    // Freeze the write as proof-apply does after reading and judging the review, then edit
    // through a separate client before allowing the frozen write to reach apply_batch.
    write_json(&pending, &json!({
        "plan_hash":sha256(zt.dir.path(), &serde_json::to_vec(&plan).unwrap()),
        "applied":{"schema_version":1,"kind":"proof_apply","ok":0,"fixed":1,"refused":0,
            "reviewed":[{"unit":head,"address":step,"verdict":"fix","reason":"分别说明两种符号。",
                "before":before,"kept_links":[]}], "accepted":{},
            "archive_id":base["archive_identity"]["id"],"archive_revision":base["archive_revision"],
            "verdict_hashes":{"p-01.json":file_sha256(&verdict)}},
        "edits":[operation],"completed":0,"refused_parts":[],"repair_cards":{},
    }));
    let intervening = "乘积的符号由两个因子的符号共同决定。";
    zt.mcp().call("edit_card", json!({"at":step,"body":intervening,"base":card["text"]}));
    let after_edit = mcp.cards(&[&step]);
    assert_eq!(after_edit["cards"][0]["body"], intervening);
    assert_ne!(after_edit["archive_revision"], base["archive_revision"]);

    let refused = mcp.refused("apply_batch", json!({"items":[edit]}));
    assert_eq!(refused["code"], "write_conflict", "{refused}");
    assert_eq!(refused["address"], step);
    assert_eq!(refused["observed_body"], intervening);
    assert_eq!(refused["observed_fingerprint"], authored_fingerprint(zt.dir.path(), &after_edit["cards"][0]));

    let apply = zt.math(&staging, "proof-apply");
    assert!(!apply.status.success(), "stale proof checkpoint applied: {apply:?}");
    let stderr = String::from_utf8_lossy(&apply.stderr);
    assert!(stderr.contains("\"code\":\"write_conflict\""), "{stderr}");
    assert_eq!(read_json(&pending)["recheck"], true);
    assert_eq!(read_json(&pending)["completed"], 0);
    assert!(!proof.join("applied.json").exists());
    assert_eq!(mcp.cards(&[&step]), after_edit);

    let recheck = ok_json(&zt.math(&staging, "proof-apply"));
    assert_eq!(recheck["fixed"], 0, "{recheck}");
    assert_eq!(recheck["refused"], 1, "{recheck}");
    assert_eq!(mcp.cards(&[&step]), after_edit);
}

#[test]
fn strict_lock_preflight_and_revision_drift_fencing() {
    let zt = Zt::new();
    let staging = zt.staging();
    let mut mcp = zt.mcp();
    mcp.literature(BOOK);
    let anchor = mcp.successor(BOOK, "direct", json!({"title":"章入口","body":"本章讨论实数。"}));
    let head = math_head(&mut mcp, "平方非负");
    let example = mcp.successor(&anchor, "side", json!({
        "title":"平方曲线", "body":"图 2.C.1 显示平方曲线。",
    }));

    let bytes = b"\x89PNG\r\n\x1a\nacceleration fixture";
    let sha = sha256(zt.dir.path(), bytes);
    let artifacts = zt.archive.join("artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    fs::write(artifacts.join(format!("{sha}.png")), bytes).unwrap();
    let figures = staging.join("figures.json");
    let report = staging.join("figures-report.json");
    write_json(&figures, &json!({"figures":[{"name":"curve.png","labels":["2.C.1"],
        "sha256":sha,"alt":"图 2.C.1","path":"images/curve.png",
        "line":format!("![图 2.C.1](artifact:{sha})")}]}));
    let dry = ok_json(&zt.digest(&["figures", "-CitationKey", BOOK, "-Staging", path_str(&staging),
        "-FiguresFile", path_str(&figures), "-NoDocuments"]));
    assert_eq!(dry["cards"], 1, "the unlocked tree has a real pending figure edit: {dry}");

    zt.lock_tree(BOOK);
    let wanted = [BOOK, anchor.as_str(), head.as_str(), example.as_str()];
    let before = mcp.cards(&wanted);
    let db = zt.db();
    let locations = card_locations(&db);
    let receipt_count = || db.query_row("SELECT COUNT(*) FROM applied_ops", [], |r| r.get::<_, i64>(0)).unwrap();
    let receipts_before = receipt_count();
    let staged_before = file_snapshot(&staging);
    let artifacts_before = file_snapshot(&artifacts);
    let apply = zt.digest(&["figures", "-Apply", "-CitationKey", BOOK, "-Staging", path_str(&staging),
        "-FiguresFile", path_str(&figures), "-NoDocuments", "-Report", path_str(&report)]);
    assert_eq!(apply.status.code(), Some(2), "{apply:?}");
    assert_eq!(last_json(&apply)["code"], "card_locked");
    assert_eq!(file_snapshot(&staging), staged_before);
    assert_eq!(file_snapshot(&artifacts), artifacts_before);
    assert_eq!(mcp.cards(&wanted), before);
    assert_eq!(card_locations(&db), locations);
    assert_eq!(receipt_count(), receipts_before);

    let models = mcp.call("get_tree_models", json!({"tree":BOOK}));
    let revision = models["archive_revision"].as_u64().unwrap();
    assert_eq!(models["count"], 1);
    assert_eq!(models["models"][0]["head"]["address"], head);
    mcp.literature("Other");
    let observed = mcp.cards(&[])["archive_revision"].as_u64().unwrap();
    assert!(observed > revision);
    let drift = mcp.refused("get_tree_models", json!({"tree":BOOK,"expected_archive_revision":revision}));
    assert_eq!(drift["code"], "revision_drift");
    assert_eq!(drift["complete"], false);
    assert_eq!(drift["expected_archive_revision"], revision);
    assert_eq!(drift["archive_revision"], observed);

    let quick = zt.run(&["status", "--quick"]);
    success(&quick);
    let stdout = String::from_utf8_lossy(&quick.stdout);
    assert!(stdout.lines().any(|line| line == "state: up"), "{stdout}");
    assert!(stdout.lines().any(|line| line.strip_prefix("revision: ").and_then(|rev| rev.parse().ok()) == Some(observed)), "{stdout}");
    assert!(!stdout.lines().any(|line| line.starts_with("coordinates:")), "{stdout}");
    let checked = zt.run(&["status", "--check-coords"]);
    success(&checked);
    let stdout = String::from_utf8_lossy(&checked.stdout);
    assert!(stdout.lines().any(|line| line == "coordinates: ok"), "{stdout}");

    math_check_settlement_rejects_missing_unit();
}

fn math_check_settlement_rejects_missing_unit() {
    // Use a separate prepared run for the positive and blocking math-check cases.
    let zt = Zt::new();
    let staging = zt.prepare("math");
    let mut mcp = zt.mcp();
    let head = mcp.successor("K/1", "side", json!({
        "type":"model", "form":"proposition", "level":"concept", "title":"平方非负",
        "body":"(H1) $x$ 是实数。\n\n(C1) $x^2$ 非负。",
    }));
    let manifest = read_json(&staging.join("manifest.json"));
    let sections = manifest["groups"][0]["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 1);
    let section = string(&sections[0]);
    let source = fs::read_to_string(staging.join("sections").join(section)).unwrap();
    let lines: Vec<_> = source.trim_start_matches('\u{feff}').lines().collect();
    let mut leaves = Vec::new();
    let object = "ch1:proposition:1";
    let destination = format!("unit:{object}");
    let mut statements = 0;
    for (index, line) in lines.iter().map(|line| line.trim()).enumerate() {
        if line.is_empty() {
            continue;
        }
        let line_number = index + 1;
        let leaf = format!("{section}:{line_number}-{line_number}");
        if line.starts_with('#') {
            leaves.push(json!({"id":leaf,"leaf":leaf,"obligation":"none"}));
        } else {
            statements += 1;
            leaves.push(json!({"destination":destination,"id":leaf,"leaf":leaf,
                "object_id":object,"obligation":"write"}));
        }
    }
    assert_eq!(statements, 1, "the prepared fixture has one single-line statement");
    // The projection is in canonical key order for its content hash, before adding `hash`.
    let mut projection = json!({
        "complete":true, "faults":[], "leaves":leaves,
        "objects":[{"destination":destination,"id":object,"kind":"proposition"}],
        "source":{"sections":{(section):sha256(zt.dir.path(), lines.join("\n").as_bytes())}},
    });
    let index_hash = sha256(zt.dir.path(), &serde_json::to_vec(&projection).unwrap());
    projection["hash"] = json!(index_hash);
    let units = json!([{"address":head,"form":"proposition","id":"u0001","object_id":object}]);
    write_json(&staging.join("math/index.json"), &json!({
        "complete":true,"projection_hash":index_hash,"projection":projection,"units":units,
    }));
    let allocation_path = staging.join("math/units.json");
    let mut allocation = json!({
        "complete":true,"index_hash":index_hash,"units":units,
    });
    write_json(&allocation_path, &allocation);

    // Retain a native audit report and seed its completed publication in the scratch ledger.
    let view = mcp.cards(&[]);
    let revision = view["archive_revision"].as_u64().unwrap();
    let archive_id = string(&view["archive_identity"]["id"]);
    success(&zt.digest(&["audit", "-CitationKey", BOOK, "-Out", path_str(&staging)]));
    let audit = fs::canonicalize(staging.join("audit.json")).unwrap();
    assert_eq!(read_json(&audit)["archive_revision"], revision);
    let fingerprint = file_sha256(&audit);
    let artifact = json!({"path":audit,"sha256":fingerprint});
    let publication = json!({"unit":"audit/book@1","revision":1,"state":"done",
        "graph_revision":revision,"artifacts":{"report":artifact}});
    let mut ledger = Connection::open(staging.join("ledger.sqlite3")).unwrap();
    let tx = ledger.transaction().unwrap();
    assert_eq!(tx.execute(
        "UPDATE units SET state='done',completed_at=datetime('now'),result_json=?1
         WHERE id='audit/book@1'",
        [publication.to_string()],
    ).unwrap(), 1);
    tx.execute(
        "INSERT INTO outputs(unit_id,output_key,kind,locator,fingerprint,data_json)
         VALUES('audit/book@1','report','file',?1,?2,?3)",
        params![path_str(&audit), fingerprint, artifact.to_string()],
    ).unwrap();
    for key in ["barrier/audit", "barrier/math-check"] {
        assert_eq!(tx.execute("UPDATE meta SET value='{\"sealed\":true}' WHERE key=?1", [key]).unwrap(), 1);
    }
    tx.commit().unwrap();

    let state = || -> String {
        ledger.query_row("SELECT state FROM units WHERE id='math-check/book@1'", [], |r| r.get(0)).unwrap()
    };
    let completion_count = || -> i64 {
        ledger.query_row(
            "SELECT COUNT(*) FROM events WHERE unit_id='math-check/book@1' AND event='completed'",
            [], |r| r.get(0),
        ).unwrap()
    };
    assert_ne!(state(), "done");
    let check = ["math-check-settle", "-Out", path_str(&staging), "-Owner", "math-steps math-check"];
    // Drift the first addressed Card read after the model and tree reads. The audit
    // stays pinned to the real revision, which the retried snapshot must recover.
    let seam = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/book-digest/tests/seam-zt-mcp.cmd");
    let zt_bin = std::path::absolute(&zt.program).unwrap();
    let inherited_path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(
        std::iter::once(zt_bin.parent().unwrap().to_path_buf())
            .chain(std::env::split_paths(&inherited_path)),
    ).unwrap();
    let output = zt.digest_command(&check)
        .env("ZT_CHECK_ZT", seam)
        .env("PATH", path)
        .env("ZT_DRIFT_REVISION", "once")
        .env("ZT_DRIFT_MIN_ADDRESSES", "1")
        .output()
        .expect("run math-check-settle through the MCP seam");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("changing view; reading again").count(), 1, "{stderr}");
    let clean = ok_json(&output);
    assert_eq!(clean["archive_revision"], revision, "{clean}");
    assert_eq!(clean["ok"], true, "{clean}");
    assert_eq!(clean["settled"], 1, "{clean}");
    assert_eq!(state(), "done");
    assert_eq!(completion_count(), 1);
    let report = read_json(&staging.join("math-audit.json"));
    assert_eq!(report["units"], 1);
    assert_eq!(report["faults"], 0, "{report}");
    assert_eq!(report["blocking"], 0);
    assert_eq!(report["archive_id"], archive_id);
    assert_eq!(report["archive_revision"], revision);

    // Leave the allocated unit unfiled to trigger M0 at the published archive revision.
    allocation["units"][0]["address"] = Value::Null;
    write_json(&allocation_path, &allocation);
    let output = zt.digest(&check);
    let blocked = last_json(&output);
    assert_eq!(blocked["ok"], false, "{blocked}");
    assert_eq!(blocked["settled"], 0, "{blocked}");
    let report = read_json(&staging.join("math-audit.json"));
    assert_eq!(report["archive_revision"], revision);
    assert_eq!(report["blocking"], 1, "{report}");
    assert_eq!(report["by_rule"]["M0"], 1, "{report}");
    assert_ne!(state(), "done", "the blocking recheck must invalidate the prior completion");
    assert_eq!(completion_count(), 1, "the blocking recheck recorded a completion");
}
