//! Entry-first search: one ranking contract, two transports, server.
//!
//! `src/entry.rs::search` ranks an exact address, a matching register term and its entry Cards, a
//! matching hub member line and the Card it opens, a matching model head, a matching Card title,
//! then a matching authored body (§9.2, D199-D206). The MCP server's `search_cards mode: entry`
//! and the GUI's `/api/search mode=entry` return the same rows, order, counts, and evidence for
//! the same archive and query; an omitted mode keeps the existing plain order and shape. The
//! archive is a scratch one (`ZT_CONFIG_DIR`, `ZT_GUI_PORT=0`).

#![allow(dead_code)]

#[path = "support/daemon_cleanup.rs"]
mod daemon_cleanup;

use assert_cmd::Command;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::thread;
use std::time::Duration;
use tempfile::TempDir;

struct TestHome {
    _tmp: TempDir,
    config_dir: std::path::PathBuf,
    archive_root: std::path::PathBuf,
}

impl TestHome {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config_dir = tmp.path().join("config");
        let archive_root = tmp.path().join("archive");
        let home = Self {
            _tmp: tmp,
            config_dir,
            archive_root,
        };
        home.cmd()
            .args([
                "config",
                "set",
                "archive_root",
                home.archive_root.to_str().unwrap(),
            ])
            .assert()
            .success();
        home.cmd().arg("up").assert().success();
        home
    }

    fn cmd(&self) -> Command {
        let mut cmd = Command::cargo_bin("zt").expect("zt binary");
        cmd.env("ZT_CONFIG_DIR", &self.config_dir)
            .env("ZT_GUI_PORT", "0");
        cmd
    }

    fn mcp(&self) -> Mcp {
        let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("zt"))
            .arg("mcp")
            .env("ZT_CONFIG_DIR", &self.config_dir)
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
            next_id: 1,
        };
        mcp.request(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "zt-tests", "version": "1" } }),
        );
        mcp.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        mcp
    }

    /// The running service's GUI: its port and the token the page carries.
    fn gui(&self) -> Gui {
        let out = self.cmd().arg("gui").output().expect("zt gui");
        assert!(out.status.success(), "zt gui failed: {out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        let port: u16 = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("zt gui: http://127.0.0.1:"))
            .and_then(|rest| rest.trim_end_matches('/').parse().ok())
            .expect("zt gui prints its URL");
        let page = http_page(port);
        let token = page
            .split("name=\"zt-token\" content=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the page carries the GUI token")
            .to_string();
        Gui { port, token }
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        daemon_cleanup::stop_and_wait(&self.archive_root);
    }
}

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl Mcp {
    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").expect("write MCP message");
        self.stdin.flush().expect("flush MCP message");
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("read MCP reply");
        serde_json::from_str(&line).expect("MCP reply is JSON")
    }

    fn call(&mut self, name: &str, arguments: Value) -> (Value, bool) {
        let reply = self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = &reply["result"];
        (
            result["structuredContent"].clone(),
            result["isError"].as_bool().expect("isError flag"),
        )
    }

    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        let (value, is_error) = self.call(name, arguments.clone());
        assert!(!is_error, "{name}({arguments}) failed: {value}");
        value
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

struct Gui {
    port: u16,
    token: String,
}

impl Gui {
    /// One authenticated API call; the JSON body of the answer.
    fn get(&self, path: &str) -> Value {
        use std::net::TcpStream;
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).expect("connect to gui");
        let port = self.port;
        let request = format!(
            "GET {path} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{port}\r\nX-ZT-Token: {}\r\nContent-Length: 0\r\n\r\n",
            self.token
        );
        stream.write_all(request.as_bytes()).expect("send request");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read response");
        let start = response.find("\r\n\r\n").expect("header end") + 4;
        serde_json::from_str(&response[start..]).expect("JSON response")
    }
}

fn http_page(port: u16) -> String {
    use std::net::TcpStream;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to gui");
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("request page");
    let mut page = String::new();
    stream.read_to_string(&mut page).expect("read page");
    page
}

/// The body of one served file, so a test can see the page the running service actually serves.
fn http_file(port: u16, path: &str) -> String {
    use std::net::TcpStream;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to gui");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("request file");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read file");
    // A large file arrives in chunks counted in bytes; one character can straddle two of them, so
    // the chunks are joined as bytes before the answer is read as text.
    let Some(end) = response.windows(4).position(|w| w == b"\r\n\r\n") else {
        return String::from_utf8_lossy(&response).to_string();
    };
    let head = String::from_utf8_lossy(&response[..end]).to_string();
    if !head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return String::from_utf8_lossy(&response).to_string();
    }
    let mut bytes = Vec::new();
    let mut rest = &response[end + 4..];
    while let Some(line) = rest.windows(2).position(|w| w == b"\r\n") {
        let size = usize::from_str_radix(String::from_utf8_lossy(&rest[..line]).trim(), 16).expect("chunk size");
        if size == 0 {
            break;
        }
        bytes.extend_from_slice(&rest[line + 2..line + 2 + size]);
        rest = &rest[line + 2 + size + 2..];
    }
    format!("{head}\r\n\r\n{}", String::from_utf8_lossy(&bytes))
}

/// A query value for `/api/search`, percent-encoded byte by byte.
fn enc(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn address(value: Value) -> String {
    value["address"].as_str().expect("address").to_string()
}

/// A Topic its number; `n` Cards are its main line.
fn topic(mcp: &mut Mcp, title: &str, n: usize) -> String {
    let root = address(mcp.ok("create_topic", json!({ "title": title, "body": "问题。" })));
    let tree = root.trim_end_matches("/0").to_string();
    let mut at = root;
    for i in 1..=n {
        at = address(mcp.ok(
            "create_successor",
            json!({ "at": at, "title": format!("{title} 第 {i} 张卡") }),
        ));
    }
    tree
}

/// Publish one register Hub Card, the first Card of the Topic `索引`.
fn register(mcp: &mut Mcp, body: &str) -> String {
    let index = address(mcp.ok(
        "create_topic",
        json!({ "title": "索引", "body": "本主题收放代理工作区的入口。" }),
    ));
    address(mcp.ok(
        "create_successor",
        json!({
            "at": index,
            "type": "hub",
            "level": "register",
            "title": "索引：代理工作区的入口",
            "body": body,
        }),
    ))
}

fn rows(value: &Value) -> Vec<Value> {
    value["results"]
        .as_array()
        .expect("results")
        .iter()
        .cloned()
        .collect()
}

fn addresses(value: &Value) -> Vec<String> {
    rows(value)
        .iter()
        .map(|row| row["address"].as_str().expect("address").to_string())
        .collect()
}

fn position(value: &Value, address: &str) -> usize {
    addresses(value)
        .iter()
        .position(|at| at == address)
        .unwrap_or_else(|| panic!("{address} is missing from {:?}", addresses(value)))
}

#[test]
fn entry_points_precede_body_hits_and_both_transports_agree() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "增长与政策", 3);
    let one = format!("{tree}/1");
    let two = format!("{tree}/2");
    let three = format!("{tree}/3");
    // The entry target: neither its title nor its body holds the term.
    mcp.ok(
        "edit_card",
        json!({ "at": one, "title": "干中学提高生产率", "body": "累计产量提高时单位成本下降。" }),
    );
    // A body-only hit and a title hit that are not register entries.
    mcp.ok(
        "edit_card",
        json!({ "at": two, "title": "经验积累", "body": "人们在生产过程中学习。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": three, "title": "学习的外部性", "body": "知识溢出。" }),
    );
    register(&mut mcp, &format!("## 词条\n- 学习：[[{one}]]\n"));

    let entry = mcp.ok("search_cards", json!({ "query": "学习", "mode": "entry", "limit": 80 }));
    assert_eq!(entry["mode"], json!("entry"));
    assert_eq!(entry["register_missing"], json!(false));
    assert_eq!(entry["registers"][1]["workspace"], json!("agent"));
    assert_eq!(entry["registers"][1]["missing"], json!(false));
    assert_eq!(entry["registers"][1]["complete"], json!(true));
    assert_eq!(entry["register_faults"], json!([]));
    assert_eq!(entry["bounds"]["results_limit_max"], json!(200));
    assert!(entry["scanned"]["terms"].as_u64().is_some_and(|n| n > 0));
    assert_eq!(entry["scanned"]["terms_truncated"], json!(false));
    assert_eq!(entry["scanned"]["hubs_truncated"], json!(false));
    assert_eq!(
        entry["archive_fingerprint"].as_str().map(str::len),
        Some(24),
        "the reply names the read it was made from: {entry}"
    );

    // The register entry comes first, then the title hit, then the body hit.
    assert_eq!(entry["results"][0]["address"], json!(one));
    assert_eq!(entry["results"][0]["role"], json!("entry"));
    assert_eq!(entry["results"][0]["rank_tier"], json!(2));
    assert_eq!(entry["results"][0]["matched_term"], json!("学习"));
    assert_eq!(entry["results"][0]["entry_targets"], json!([one]));
    assert_eq!(entry["results"][0]["origin"]["card"], entry["registers"][1]["card"]);
    assert!(
        entry["results"][0]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("学习")),
        "{}",
        entry["results"][0]
    );
    let title = &entry["results"][position(&entry, &three)];
    assert_eq!(title["role"], json!("hit"));
    assert_eq!(title["rank_tier"], json!(5));
    let body = &entry["results"][position(&entry, &two)];
    assert_eq!(body["role"], json!("hit"));
    assert_eq!(body["rank_tier"], json!(6));
    assert!(position(&entry, &one) < position(&entry, &three));
    assert!(position(&entry, &three) < position(&entry, &two));

    // Every address appears once: a term is not a second Card.
    let mut unique = addresses(&entry);
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), addresses(&entry).len());

    // The GUI answers the same query with the same rows, order, counts, and evidence.
    let gui = home.gui();
    let route = gui.get(&format!("/api/search?q={}&mode=entry", enc("学习")));
    assert_eq!(route, entry, "one contract, two transports");
}

#[test]
fn accepted_spellings_name_the_same_targets_once() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "概念", 2);
    let one = format!("{tree}/1");
    let two = format!("{tree}/2");
    register(
        &mut mcp,
        &format!("## 词条\n- 多重均衡：[[{one}]] [[{two}]]\n- 均衡的多重性：[[{one}]] [[{two}]]\n"),
    );
    let found = mcp.ok("search_cards", json!({ "query": "均衡", "mode": "entry" }));
    let entry_rows = rows(&found)
        .into_iter()
        .filter(|row| row["role"] == json!("entry"))
        .collect::<Vec<_>>();
    assert_eq!(
        entry_rows.len(),
        2,
        "two spellings still open two Cards, each once: {found}"
    );
    assert_eq!(
        entry_rows
            .iter()
            .map(|row| row["address"].as_str().unwrap().to_string())
            .collect::<Vec<_>>(),
        vec![one.clone(), two.clone()]
    );
    for row in &entry_rows {
        assert_eq!(row["rank_tier"], json!(2));
        // The prefix spelling beats the partial one, and either names both destinations.
        assert_eq!(row["matched_term"], json!("均衡的多重性"));
        assert_eq!(row["entry_targets"], json!([one, two]));
    }
}

#[test]
fn a_register_target_that_is_also_a_body_hit_appears_once_as_an_entry() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "政策", 1);
    let target = format!("{tree}/1");
    let body = "学习在干中发生。".repeat(5);
    mcp.ok("edit_card", json!({ "at": target, "title": "干中学", "body": body }));
    register(&mut mcp, &format!("## 词条\n- 学习曲线：[[{target}]]\n"));
    let found = mcp.ok(
        "search_cards",
        json!({ "query": "学习", "mode": "entry" }),
    );
    let matches = rows(&found)
        .into_iter()
        .filter(|row| row["address"] == json!(target))
        .collect::<Vec<_>>();
    assert_eq!(matches.len(), 1, "the target appears once: {found}");
    assert_eq!(matches[0]["role"], json!("entry"));
    assert_eq!(matches[0]["rank_tier"], json!(2));
    assert_eq!(matches[0]["matched_term"], json!("学习曲线"));
}

#[test]
fn hub_member_lines_and_model_heads_are_ways_in() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "成本", 2);
    let one = format!("{tree}/1");
    let two = format!("{tree}/2");
    mcp.ok("edit_card", json!({ "at": one, "title": "干中学提高生产率", "body": "累计产量。" }));
    mcp.ok("edit_card", json!({ "at": two, "title": "经验积累", "body": "人们在生产过程中学习。" }));
    // A line hub whose member line names the subject of a Card that is not titled with it.
    let hub = address(mcp.ok(
        "create_successor",
        json!({
            "at": one,
            "kind": "side",
            "type": "hub",
            "level": "line",
            "title": "成本这一支的入口",
            "body": format!("## 邻近\n- [[{two}]]：讨论干中学的成本下降。\n"),
        }),
    ));
    let member = mcp.ok("search_cards", json!({ "query": "干中学", "mode": "entry" }));
    let row = &member["results"][position(&member, &two)];
    assert_eq!(row["role"], json!("member"));
    assert_eq!(row["rank_tier"], json!(3));
    assert_eq!(row["origin"]["card"], json!(hub));
    assert_eq!(row["origin"]["line"], json!(2), "the body line of the member row");
    assert!(
        row["matched_line"]
            .as_str()
            .is_some_and(|line| line.contains("讨论干中学")),
        "{row}"
    );
    assert!(
        position(&member, &two) < position(&member, &one),
        "the hub way in precedes the ordinary title hit: {}",
        addresses(&member).join(", ")
    );

    // A model head is a way in ahead of an ordinary title hit.
    let models = topic(&mut mcp, "模型入口", 2);
    let model = format!("{models}/1");
    let note = format!("{models}/2");
    mcp.ok(
        "edit_card",
        json!({ "at": model, "title": "学习模型", "type": "model" }),
    );
    mcp.ok("edit_card", json!({ "at": note, "title": "学习模型的笔记" }));
    let found = mcp.ok("search_cards", json!({ "query": "学习模型", "mode": "entry" }));
    let head = &found["results"][position(&found, &model)];
    assert_eq!(head["role"], json!("hit"));
    assert_eq!(head["rank_tier"], json!(4));
    assert_eq!(found["results"][position(&found, &note)]["rank_tier"], json!(5));
    assert!(position(&found, &model) < position(&found, &note));
}

#[test]
fn an_exact_address_opens_that_card_first() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "地址", 2);
    let one = format!("{tree}/2");
    mcp.ok("edit_card", json!({ "at": one, "title": "第二张", "body": "正文。" }));
    let found = mcp.ok("search_cards", json!({ "query": one, "mode": "entry" }));
    assert_eq!(found["results"][0]["address"], json!(one));
    assert_eq!(found["results"][0]["rank_tier"], json!(1));
    assert_eq!(found["results"][0]["role"], json!("hit"));
}

#[test]
fn filters_apply_to_targets_before_rows_and_counts() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "政策", 1);
    let idea = format!("{tree}/1");
    mcp.ok(
        "edit_card",
        json!({ "at": idea, "title": "学习提高生产率", "body": "累计产量提高。" }),
    );
    let model = address(mcp.ok(
        "create_successor",
        json!({ "at": idea, "kind": "side", "title": "学习模型", "type": "model" }),
    ));
    register(&mut mcp, &format!("## 词条\n- 学习：[[{idea}]] [[{model}]]\n"));

    // An Idea-only search cannot receive the Model through the register row (D208).
    let ideas = mcp.ok(
        "search_cards",
        json!({ "query": "学习", "mode": "entry", "type": "idea" }),
    );
    assert_eq!(addresses(&ideas), vec![idea.clone()]);
    assert_eq!(ideas["results"][0]["role"], json!("entry"));
    assert_eq!(
        ideas["results"][0]["entry_targets"],
        json!([idea]),
        "the row reports the destinations that survive the filter"
    );
    assert_eq!(
        ideas["types"],
        json!({ "hub": 1, "idea": 1, "model": 1 }),
        "the type chips count every matching Card, as the plain search does, before the filter"
    );
    assert_eq!(ideas["total"], json!(1));

    // A Model-only search keeps the entry row: the term's second destination survives.
    let models = mcp.ok(
        "search_cards",
        json!({ "query": "学习", "mode": "entry", "type": "model" }),
    );
    assert_eq!(addresses(&models), vec![model.clone()]);
    assert_eq!(models["results"][0]["role"], json!("entry"));
    assert_eq!(models["results"][0]["entry_targets"], json!([model]));

    // A Workspace with neither target returns no row, but the chips keep saying what they would.
    let human = mcp.ok(
        "search_cards",
        json!({ "query": "学习", "mode": "entry", "workspace": "human" }),
    );
    assert_eq!(human["results"], json!([]));
    assert_eq!(human["total"], json!(0));
    assert_eq!(human["workspaces"], json!({ "agent": 3 }));
    assert_eq!(human["types"], json!({}));
}

#[test]
fn an_archive_without_a_register_falls_back_honestly() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "没有登记簿", 1);
    mcp.ok(
        "edit_card",
        json!({ "at": format!("{tree}/1"), "title": "一张卡", "body": "这里讨论学习。" }),
    );
    let fallback = mcp.ok("search_cards", json!({ "query": "学习", "mode": "entry" }));
    assert_eq!(fallback["mode"], json!("entry"));
    assert_eq!(fallback["register_missing"], json!(true));
    assert_eq!(fallback["registers"][0]["missing"], json!(true));
    assert_eq!(fallback["registers"][1]["missing"], json!(true));
    assert_eq!(fallback["register_faults"], json!([]));
    assert_eq!(fallback["total"], json!(1));
    assert_eq!(fallback["results"][0]["role"], json!("hit"));
    assert_eq!(fallback["results"][0]["rank_tier"], json!(6));
    // The GUI answers the same fallback, labelled the same way.
    let gui = home.gui();
    assert_eq!(
        gui.get(&format!("/api/search?q={}&mode=entry", enc("学习"))),
        fallback
    );
}

#[test]
fn a_broken_register_row_is_reported_and_left_out_of_retrieval() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "学习", 2);
    let one = format!("{tree}/1");
    let gone = address(mcp.ok(
        "create_successor",
        json!({ "at": one, "kind": "side", "title": "消失的卡" }),
    ));
    let register = register(
        &mut mcp,
        &format!("## 词条\n- 学习：[[{one}]]\n- 消失：[[{gone}]]\n"),
    );
    mcp.ok("delete_card", json!({ "at": gone, "confirm": "delete" }));
    let found = mcp.ok("search_cards", json!({ "query": "消失", "mode": "entry" }));
    assert!(
        rows(&found).iter().all(|row| row["role"] != json!("entry")),
        "the broken term is not an entry: {found}"
    );
    let faults = found["register_faults"].as_array().expect("register faults");
    assert!(
        faults.iter().any(|fault| fault["fault"] == json!("broken")
            && fault["detail"].as_str().is_some_and(|detail| detail.contains(&gone))),
        "the exact row is reported: {faults:?}"
    );
    assert!(faults.iter().all(|fault| fault["card"] == json!(register)));
    assert_eq!(found["registers"][1]["complete"], json!(false));
    // The valid row still works.
    let good = mcp.ok("search_cards", json!({ "query": "学习", "mode": "entry" }));
    assert_eq!(good["results"][0]["address"], json!(one));
    assert_eq!(good["results"][0]["role"], json!("entry"));
}

#[test]
fn plain_search_and_empty_query_listings_keep_their_contract() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "增长", 2);
    let one = format!("{tree}/1");
    mcp.ok("edit_card", json!({ "at": one, "title": "学习曲线", "body": "单位成本下降。" }));
    register(&mut mcp, &format!("## 词条\n- 学习：[[{one}]]\n"));

    // The omitted mode is plain, with the existing MCP order and the existing single key.
    let plain = mcp.ok("search_cards", json!({ "query": "学习" }));
    assert_eq!(
        plain
            .as_object()
            .map(|object| object.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["results".to_string()]),
        "the new fields exist only in entry mode: {plain}"
    );
    let explicit = mcp.ok("search_cards", json!({ "query": "学习", "mode": "plain" }));
    assert_eq!(plain, explicit, "an explicit plain mode changes nothing");
    assert!(
        plain["results"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{plain}"
    );

    // An empty query is the existing type listing, in either mode.
    let listing = mcp.ok("search_cards", json!({ "type": "hub" }));
    assert_eq!(
        mcp.ok("search_cards", json!({ "type": "hub", "mode": "entry" })),
        listing,
        "an empty query keeps the existing listing"
    );
    assert_eq!(mcp.ok("search_cards", json!({ "type": "hub", "mode": "plain" })), listing);

    // The GUI's plain presentation is its own existing lexical order: every row carries its
    // score, and the set of Cards is the same as the MCP plain set (the two legacy orders
    // already differ; entry mode is the one shared order).
    let gui = home.gui();
    let route = gui.get(&format!("/api/search?q={}&mode=plain", enc("学习")));
    assert_eq!(route["mode"], json!("plain"));
    let scores = rows(&route)
        .iter()
        .map(|row| row["score"].as_i64().expect("a plain GUI row keeps its lexical score"))
        .collect::<Vec<_>>();
    assert!(
        scores.windows(2).all(|pair| pair[0] >= pair[1]),
        "the GUI plain order keeps its lexical score: {scores:?}"
    );
    let mut mcp_set = plain["results"]
        .as_array()
        .expect("results")
        .iter()
        .map(|row| row["address"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    let mut gui_set = addresses(&route);
    mcp_set.sort();
    gui_set.sort();
    assert_eq!(mcp_set, gui_set);
    assert_eq!(route["total"], json!(scores.len()));

    // An unknown mode is refused, in both transports.
    let (value, is_error) = mcp.call("search_cards", json!({ "query": "学习", "mode": "fuzzy" }));
    assert!(is_error, "{value}");
    let refusal = gui.get("/api/search?q=x&mode=fuzzy");
    assert!(
        refusal["error"]
            .as_str()
            .is_some_and(|error| error.contains("unknown search mode")),
        "{refusal}"
    );
}

#[test]
fn the_entry_order_is_deterministic_and_bounded() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "排序", 2);
    // The two bodies differ, so the two Cards are two rows: one statement is not folded into the
    // other (S14, `a_restatement_entry_and_its_statement_fold_into_one_row` covers the fold).
    for (index, at) in [format!("{tree}/1"), format!("{tree}/2")].into_iter().enumerate() {
        mcp.ok(
            "edit_card",
            json!({ "at": at, "title": "并列的结果",
                "body": format!("并列的正文，第 {} 张。", index + 1) }),
        );
    }
    let first = mcp.ok("search_cards", json!({ "query": "并列", "mode": "entry" }));
    let second = mcp.ok("search_cards", json!({ "query": "并列", "mode": "entry" }));
    assert_eq!(first, second, "the same read and query give the same rows");
    assert_eq!(
        addresses(&first),
        vec![format!("{tree}/1"), format!("{tree}/2")],
        "natural address order breaks the final tie"
    );
    // A page is bounded, and the unbounded count is reported separately.
    let page = mcp.ok(
        "search_cards",
        json!({ "query": "并列", "mode": "entry", "limit": 1 }),
    );
    assert_eq!(page["shown"], json!(1));
    assert_eq!(addresses(&page).len(), 1);
    assert_eq!(page["total"], json!(2));
    assert_eq!(page["row_total"], json!(2));
    let clamped = mcp.ok(
        "search_cards",
        json!({ "query": "并列", "mode": "entry", "limit": 5000 }),
    );
    assert!(rows(&clamped).len() <= 200);
    assert_eq!(clamped["bounds"]["results_limit_max"], json!(200));
    assert_eq!(clamped["bounds"]["matched_line_max_chars"], json!(200));
}

#[test]
fn a_register_part_is_evidence_not_a_competitor() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "政策", 2);
    let one = format!("{tree}/1");
    let two = format!("{tree}/2");
    mcp.ok(
        "edit_card",
        json!({ "at": one, "title": "干中学提高生产率", "body": "累计产量提高。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": two, "title": "经验积累", "body": "人们在生产过程中学习。" }),
    );
    // The register keeps no rows itself: its declared part holds them, so the part's body repeats
    // the term far more often than either target does.
    let index = address(mcp.ok(
        "create_topic",
        json!({ "title": "索引", "body": "本主题收放代理工作区的入口。" }),
    ));
    let register = address(mcp.ok(
        "create_successor",
        json!({
            "at": index,
            "type": "hub",
            "level": "register",
            "title": "索引：代理工作区的入口",
            "body": "## 词条分册\n",
        }),
    ));
    let part = address(mcp.ok(
        "create_successor",
        json!({
            "at": register,
            "kind": "side",
            "title": "词条 A–F",
            "body": format!("## 词条\n- 学习：[[{one}]]\n- 学习曲线：[[{two}]]\n"),
        }),
    ));
    mcp.ok(
        "edit_card",
        json!({ "at": register, "body": format!("## 词条分册\n- [[{part}]] A–F\n") }),
    );

    let found = mcp.ok("search_cards", json!({ "query": "学习", "mode": "entry" }));
    assert_eq!(found["registers"][1]["entry_total"], json!(2));
    let row = &found["results"][position(&found, &one)];
    assert_eq!(row["role"], json!("entry"));
    assert_eq!(row["rank_tier"], json!(2));
    assert_eq!(row["origin"]["card"], json!(part));
    assert_eq!(row["origin"]["part"], json!(part));
    assert_eq!(row["entry_targets"], json!([one]));
    // The part opens nothing itself: its repeating rows never outrank a real destination.
    let at_part = position(&found, &part);
    assert_eq!(found["results"][at_part]["rank_tier"], json!(6));
    assert!(position(&found, &one) < at_part);
    assert!(position(&found, &two) < at_part);
    // The declared part is never a target and never a term.
    assert!(
        rows(&found).iter().all(|row| row["role"] != json!("entry") || row["address"] != json!(part)),
        "{found}"
    );
}

#[test]
fn the_form_filter_applies_to_targets_before_rows_and_counts() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "形式", 1);
    let idea = format!("{tree}/1");
    mcp.ok(
        "edit_card",
        json!({ "at": idea, "title": "学习提高生产率", "body": "累计产量提高。" }),
    );
    // A unit states the same term with a Math form; the term names both destinations.
    let unit = address(mcp.ok(
        "create_successor",
        json!({
            "at": idea,
            "kind": "side",
            "title": "学习定理",
            "type": "model",
            "form": "theorem",
        }),
    ));
    register(&mut mcp, &format!("## 词条\n- 学习：[[{idea}]] [[{unit}]]\n"));

    let theorem = mcp.ok(
        "search_cards",
        json!({ "query": "学习", "mode": "entry", "form": "theorem" }),
    );
    assert_eq!(addresses(&theorem), vec![unit.clone()]);
    assert_eq!(theorem["results"][0]["role"], json!("entry"));
    assert_eq!(theorem["results"][0]["rank_tier"], json!(2));
    assert_eq!(
        theorem["results"][0]["entry_targets"],
        json!([unit]),
        "the row names only the destination that survives the form filter"
    );
    assert_eq!(theorem["total"], json!(1));

    // A form no target states returns no row: a term with no surviving destination is not usable.
    let theory = mcp.ok(
        "search_cards",
        json!({ "query": "学习", "mode": "entry", "form": "theory" }),
    );
    assert_eq!(theory["results"], json!([]));
    assert_eq!(theory["total"], json!(0));
    assert_eq!(theory["types"], json!({}));
}

#[test]
fn the_cached_gui_read_follows_a_register_row_and_a_title_edit() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "政策", 2);
    let one = format!("{tree}/1");
    let two = format!("{tree}/2");
    mcp.ok("edit_card", json!({ "at": two, "title": "别的题目", "body": "与它无关。" }));
    let register = register(&mut mcp, &format!("## 词条\n- 学习：[[{one}]]\n"));
    let gui = home.gui();
    let route = format!("/api/search?q={}&mode=entry", enc("学习"));
    // The first answer fills the GUI's cached Snapshot.
    let first = gui.get(&route);
    assert_eq!(first["results"][0]["address"], json!(one));
    assert_eq!(first["results"][0]["role"], json!("entry"));
    let fingerprint = first["archive_fingerprint"].clone();
    assert!(fingerprint.as_str().is_some_and(|value| value.len() == 24));

    // A register row edit retargets the term; the next read must not serve the old ranking.
    mcp.ok(
        "edit_card",
        json!({ "at": register, "body": format!("## 词条\n- 学习：[[{two}]]\n") }),
    );
    let retargeted = gui.get(&route);
    assert_eq!(retargeted["results"][0]["address"], json!(two));
    assert_eq!(retargeted["results"][0]["role"], json!("entry"));
    assert_ne!(
        retargeted["archive_fingerprint"], fingerprint,
        "the reply names the read it was made from"
    );

    // A title edit reaches the ranking too: the Card becomes a title hit, not a body hit.
    mcp.ok("edit_card", json!({ "at": two, "title": "学习曲线" }));
    let retitled = gui.get(&route);
    let row = &retitled["results"][position(&retitled, &two)];
    assert_eq!(row["role"], json!("entry"), "the term row outranks the title: {row}");
    assert_eq!(row["rank_tier"], json!(2));
    // A Card that only its body names is an ordinary body hit, below every entry.
    mcp.ok("edit_card", json!({ "at": one, "title": "甲", "body": "这里讨论学习。" }));
    let body = gui.get(&route);
    let row = &body["results"][position(&body, &one)];
    assert_eq!(row["role"], json!("hit"));
    assert_eq!(row["rank_tier"], json!(6));
    assert!(position(&body, &two) < position(&body, &one));
}

#[test]
fn the_cached_gui_read_follows_a_part_and_a_hub_member_line() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "成本", 2);
    let one = format!("{tree}/1");
    let two = format!("{tree}/2");
    let gui = home.gui();
    let route = format!("/api/search?q={}&mode=entry", enc("学习"));
    // A Card with no hub way in yet: only its own body names the term.
    mcp.ok("edit_card", json!({ "at": one, "title": "干中学", "body": "学习在生产中发生。" }));
    let before = gui.get(&route);
    assert_eq!(before["results"][position(&before, &one)]["role"], json!("hit"));

    // A hub member line added to the open Card's hub makes the Card a way in (tier 3), and the
    // GUI's cached Snapshot must follow the Link edit.
    let hub = address(mcp.ok(
        "create_successor",
        json!({
            "at": one,
            "kind": "side",
            "type": "hub",
            "level": "line",
            "title": "这一支的入口",
        }),
    ));
    mcp.ok(
        "edit_card",
        json!({ "at": hub, "body": format!("## 邻近\n- [[{two}]] 讨论学习的外部性。\n") }),
    );
    mcp.ok("edit_card", json!({ "at": two, "title": "经验积累" }));
    let way_in = gui.get(&route);
    let row = &way_in["results"][position(&way_in, &two)];
    assert_eq!(row["role"], json!("member"));
    assert_eq!(row["rank_tier"], json!(3));
    assert_eq!(row["origin"]["card"], json!(hub));

    // A declared part of the register moves the row's origin without changing the row's target.
    let index = address(mcp.ok(
        "create_topic",
        json!({ "title": "索引", "body": "本主题收放代理工作区的入口。" }),
    ));
    let register = address(mcp.ok(
        "create_successor",
        json!({
            "at": index,
            "type": "hub",
            "level": "register",
            "title": "索引：代理工作区的入口",
            "body": "## 词条分册\n",
        }),
    ));
    let part = address(mcp.ok(
        "create_successor",
        json!({
            "at": register,
            "kind": "side",
            "title": "词条 A–F",
            "body": format!("## 词条\n- 学习：[[{one}]]\n"),
        }),
    ));
    mcp.ok(
        "edit_card",
        json!({ "at": register, "body": format!("## 词条分册\n- [[{part}]] A–F\n") }),
    );
    let declared = gui.get(&route);
    let row = &declared["results"][position(&declared, &one)];
    assert_eq!(row["role"], json!("entry"));
    assert_eq!(row["rank_tier"], json!(2));
    assert_eq!(row["origin"]["card"], json!(part));
    assert_eq!(row["origin"]["part"], json!(part));
}

/// A restatement entry and the substantive Card it names are one statement: the query returns one
/// row, the substantive Card is the representative, and every member is exposed (§9.2, D209,
/// S14-AC01, S14-AC03). The register is not needed for the entry to be confirmed: §4.5 is a Card
/// convention, so an archive whose Workspace holds no register still folds.
#[test]
fn a_restatement_entry_and_its_statement_fold_into_one_row() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "分解与就业", 3);
    let terminal = format!("{tree}/1");
    let entry = format!("{tree}/2");
    let other = format!("{tree}/3");
    mcp.ok(
        "edit_card",
        json!({ "at": terminal, "title": "斯卢茨基分解的陈述",
            "body": "补偿需求项与收入效应项合计决定就业。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": entry, "title": "分解的陈述入口",
            "body": format!("这里只留入口。\n\n## 同述入口\n\n- [[{terminal}]] 给出补偿需求项的完整陈述。") }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": other, "title": "无关的另一张卡", "body": "这里讨论别的事情。" }),
    );

    let found = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_eq!(found["register_missing"], json!(true), "no register is needed: {found}");
    let folded = rows(&found)
        .into_iter()
        .filter(|row| row["address"] == json!(terminal) || row["address"] == json!(entry))
        .collect::<Vec<_>>();
    assert_eq!(folded.len(), 1, "one row for one statement: {found}");
    let row = &folded[0];
    assert_eq!(
        row["address"],
        json!(terminal),
        "the substantive statement is the representative: {row}"
    );
    assert_eq!(row["representative"], json!(terminal));
    assert_eq!(row["folded"], json!(1));
    assert_eq!(row["members_truncated"], json!(false));
    assert_eq!(row["member_total"], json!(2));
    let members = row["members"].as_array().expect("members").clone();
    assert_eq!(members.len(), 2, "every member is exposed: {row}");
    assert_eq!(members[0]["address"], json!(terminal));
    assert_eq!(members[0]["canonical"], json!(true));
    assert_eq!(members[0]["matched"], json!(true));
    assert_eq!(members[0]["role"], json!("hit"));
    assert_eq!(members[1]["address"], json!(entry));
    assert_eq!(members[1]["canonical"], json!(false));
    assert_eq!(members[1]["matched"], json!(true));
    assert_eq!(members[1]["role"], json!("hit"));
    // The row is where its best-ranked member was, and keeps that member's evidence.
    assert_eq!(row["role"], json!("hit"));
    assert_eq!(row["rank_tier"], json!(6));
    // Counts name Cards apart from rows: two matching Cards are one row.
    assert_eq!(found["total"], json!(2));
    assert_eq!(found["row_total"], json!(1));
    assert_eq!(found["folded_total"], json!(1));
    assert_eq!(found["shown"], json!(1));
    assert_eq!(addresses(&found), vec![terminal.clone()]);

    // One contract, two transports.
    let gui = home.gui();
    assert_eq!(
        gui.get(&format!("/api/search?q={}&mode=entry", enc("补偿需求项"))),
        found
    );
    // The running service serves the tray that draws the fold: `+N`, every member, and the
    // canonical reference a matching member names.
    let js = http_file(gui.port, "/app.js");
    for wanted in [
        "function foldMarker(hit, words)",
        "function memberLine(member, hit, words)",
        "more stating the same statement",
        "fslip-canon",
    ] {
        assert!(js.contains(wanted), "the served page has no `{wanted}`");
    }
}

/// Exact duplicate statements fold; a changed sign, a changed assumption, a formula with a different
/// condition, and a Card that states no claim do not (§4.5, D087, S14-AC01, S14-AC06). The narrow
/// normalization is the archive's own exact fingerprint: line endings, outer whitespace and a
/// separately labelled source line are ignored, and nothing else is.
#[test]
fn an_exact_duplicate_statement_folds_but_a_changed_sign_or_assumption_stays_apart() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "陈述", 9);
    let positive = format!("{tree}/1");
    let duplicate = format!("{tree}/2");
    let negative = format!("{tree}/3");
    let assumption = format!("{tree}/4");
    let formula = format!("{tree}/5");
    let negated_formula = format!("{tree}/6");
    let source_only = format!("{tree}/7");
    let source_only_two = format!("{tree}/8");
    mcp.ok(
        "edit_card",
        json!({ "at": positive, "title": "甲",
            "body": format!("学习提高生产率。\n\n来源：[[{tree}/0]]") }),
    );
    // The same statement with another line ending and no source line: one exact fingerprint.
    mcp.ok(
        "edit_card",
        json!({ "at": duplicate, "title": "乙", "body": "学习提高生产率。\r\n" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": negative, "title": "丙", "body": "学习不提高生产率。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": assumption, "title": "丁", "body": "在完全竞争下，学习提高生产率。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": formula, "title": "戊", "body": "$生产率 = a x$" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": negated_formula, "title": "己", "body": "$生产率 = -a x$" }),
    );
    // A source line is evidence, not a claim: two Cards whose body is only a source line hold no
    // statement at all, so they never fold.
    mcp.ok(
        "edit_card",
        json!({ "at": source_only, "title": "庚",
            "body": format!("来源：[[{tree}/0]] 生产率") }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": source_only_two, "title": "辛",
            "body": format!("出处：[[{tree}/0]] 生产率") }),
    );

    let found = mcp.ok("search_cards", json!({ "query": "生产率", "mode": "entry", "limit": 50 }));
    let folded = rows(&found)
        .into_iter()
        .filter(|row| row["address"] == json!(positive) || row["address"] == json!(duplicate))
        .collect::<Vec<_>>();
    assert_eq!(folded.len(), 1, "one exact statement is one row: {found}");
    assert_eq!(folded[0]["address"], json!(positive), "{found}");
    assert_eq!(folded[0]["representative"], json!(positive));
    assert_eq!(folded[0]["folded"], json!(1));
    assert_eq!(folded[0]["member_total"], json!(2));
    assert_eq!(
        folded[0]["members"]
            .as_array()
            .expect("members")
            .iter()
            .map(|member| member["address"].as_str().unwrap().to_string())
            .collect::<Vec<_>>(),
        vec![positive.clone(), duplicate.clone()]
    );

    // A changed sign, a changed assumption and a formula with a different condition stay as
    // separate rows: no similarity, shared formula or shared term folds them.
    for at in [
        &negative,
        &assumption,
        &formula,
        &negated_formula,
        &source_only,
        &source_only_two,
    ] {
        let row = &found["results"][position(&found, at)];
        assert_eq!(row["address"], json!(at), "{found}");
        assert_eq!(row["folded"], json!(0), "{at} is its own row: {row}");
        assert_eq!(row["members"], json!(null), "{at} has no confirmed group: {row}");
        assert_eq!(row["member_total"], json!(1));
    }
    // Eight matching Cards are seven rows: one fold, and no source-only Card is a statement.
    assert_eq!(found["total"], json!(8));
    assert_eq!(found["row_total"], json!(7));
    assert_eq!(found["folded_total"], json!(1));
}

/// A chain (an entry that names another entry) and a cycle (two entries that name each other) are
/// reported, never confirmed, and never folded: only a direct terminal reference is accepted
/// evidence, and no transitive union of entries ever groups Cards (§4.5, D085, S14-AC02).
#[test]
fn an_entry_chain_or_cycle_never_folds() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "链条", 5);
    let terminal = format!("{tree}/1");
    let entry = format!("{tree}/2");
    let chained = format!("{tree}/3");
    let cycle_one = format!("{tree}/4");
    let cycle_two = format!("{tree}/5");
    mcp.ok(
        "edit_card",
        json!({ "at": terminal, "title": "甲的陈述", "body": "补偿需求项决定就业。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": entry, "title": "甲的入口",
            "body": format!("补偿需求项见甲的陈述。\n\n## 同述入口\n\n- [[{terminal}]] 完整陈述。") }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": chained, "title": "甲的入口的入口",
            "body": format!("补偿需求项见甲的入口。\n\n## 同述入口\n\n- [[{entry}]] 指向另一个入口。") }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": cycle_one, "title": "循环甲",
            "body": format!("补偿需求项的循环甲。\n\n## 同述入口\n\n- [[{cycle_two}]] 循环。") }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": cycle_two, "title": "循环乙",
            "body": format!("补偿需求项的循环乙。\n\n## 同述入口\n\n- [[{cycle_one}]] 循环。") }),
    );
    // A register reports the entries of its Workspace: the chain and the cycle are named there.
    register(&mut mcp, &format!("## 词条\n- 斯卢茨基分解：[[{terminal}]]\n"));

    let found = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    let kinds = found["register_faults"]
        .as_array()
        .expect("register faults")
        .iter()
        .filter_map(|fault| fault["kind"].as_str())
        .collect::<Vec<_>>();
    assert!(kinds.contains(&"chain"), "a chain is reported: {found}");
    assert!(kinds.contains(&"cycle"), "a cycle is reported: {found}");

    // The direct entry still folds with its terminal.
    let row = &found["results"][position(&found, &terminal)];
    assert_eq!(row["folded"], json!(1), "{found}");
    assert_eq!(row["member_total"], json!(2));
    // The chained entry and both cycle Cards stay their own rows.
    for at in [&chained, &cycle_one, &cycle_two] {
        let row = &found["results"][position(&found, at)];
        assert_eq!(row["folded"], json!(0), "{at} is its own row: {row}");
        assert_eq!(row["members"], json!(null), "{at} has no confirmed group: {row}");
    }
    assert_eq!(found["total"], json!(5));
    assert_eq!(found["row_total"], json!(4));
    assert_eq!(found["folded_total"], json!(1));
}

/// When the canonical Card is filtered out but a member matches, the row shows the matching member
/// with its canonical reference instead of hiding the group (§9.2, D209, S14-AC05).
#[test]
fn the_canonical_filtered_out_shows_the_matching_member_with_its_reference() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "模型与入口", 2);
    let canonical = format!("{tree}/1");
    let entry = format!("{tree}/2");
    mcp.ok(
        "edit_card",
        json!({ "at": canonical, "type": "model", "title": "分解的模型",
            "body": "补偿需求项由模型给出。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": entry, "title": "模型的陈述入口",
            "body": format!("补偿需求项的入口。\n\n## 同述入口\n\n- [[{canonical}]] 完整陈述。") }),
    );

    // An Idea-only search keeps the entry and drops the Model Card.
    let ideas = mcp.ok(
        "search_cards",
        json!({ "query": "补偿需求项", "mode": "entry", "type": "idea" }),
    );
    let row = &ideas["results"][position(&ideas, &entry)];
    assert_eq!(row["address"], json!(entry), "the matching member is the row: {ideas}");
    assert_eq!(row["representative"], json!(canonical), "its canonical reference is named");
    assert_eq!(row["folded"], json!(0));
    assert_eq!(row["member_total"], json!(2));
    let members = row["members"].as_array().expect("members").clone();
    assert_eq!(members[0]["address"], json!(canonical));
    assert_eq!(members[0]["canonical"], json!(true));
    assert_eq!(members[0]["matched"], json!(true));
    assert_eq!(members[0]["kept"], json!(false), "the canonical fails the type filter");
    assert_eq!(members[1]["address"], json!(entry));
    assert_eq!(members[1]["canonical"], json!(false));
    assert_eq!(members[1]["kept"], json!(true));
    assert!(
        !addresses(&ideas).contains(&canonical),
        "a filtered-out canonical is never a row: {ideas}"
    );
    assert_eq!(ideas["total"], json!(1));
    assert_eq!(ideas["row_total"], json!(1));

    // The other direction: with the Model type only the canonical survives, and it is the row.
    let models = mcp.ok(
        "search_cards",
        json!({ "query": "补偿需求项", "mode": "entry", "type": "model" }),
    );
    let row = &models["results"][position(&models, &canonical)];
    assert_eq!(row["address"], json!(canonical));
    assert_eq!(row["representative"], json!(canonical));
    assert_eq!(row["folded"], json!(0));
    assert_eq!(row["member_total"], json!(2));
    let members = row["members"].as_array().expect("members").clone();
    assert_eq!(members[1]["address"], json!(entry));
    assert_eq!(members[1]["kept"], json!(false), "the entry fails the type filter");
    assert_eq!(models["total"], json!(1));
}

/// Folding happens after the full scoped match set and before the page limit: the counts name
/// matching Cards apart from displayed rows, a page boundary never splits a group, and every
/// matching member is recoverable from the row that folded it (§9.2, D209, S14-AC04).
#[test]
fn folding_happens_before_the_page_limit_and_every_member_is_recoverable() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "大组", 9);
    let terminal = format!("{tree}/1");
    mcp.ok(
        "edit_card",
        json!({ "at": terminal, "title": "甲的陈述", "body": "补偿需求项决定就业。" }),
    );
    let mut entries = Vec::new();
    for index in 2..=7 {
        let at = format!("{tree}/{index}");
        mcp.ok(
            "edit_card",
            json!({ "at": at, "title": format!("甲的入口 {index}"),
                "body": format!("补偿需求项见第 {index} 处。\n\n## 同述入口\n\n- [[{terminal}]] 完整陈述。") }),
        );
        entries.push(at);
    }
    let singles = vec![format!("{tree}/8"), format!("{tree}/9")];
    for (index, at) in singles.iter().enumerate() {
        mcp.ok(
            "edit_card",
            json!({ "at": at, "title": format!("别的说法 {}", index + 1),
                "body": format!("补偿需求项的另一陈述 {}", index + 1) }),
        );
    }

    // A page of one row: the whole group is one row, and its members are all named.
    let page = mcp.ok(
        "search_cards",
        json!({ "query": "补偿需求项", "mode": "entry", "limit": 1 }),
    );
    assert_eq!(page["shown"], json!(1));
    assert_eq!(page["total"], json!(9), "nine matching Cards");
    assert_eq!(page["row_total"], json!(3), "one row for the group, two singles");
    assert_eq!(page["folded_total"], json!(6));
    let row = &page["results"][0];
    assert_eq!(row["address"], json!(terminal));
    assert_eq!(row["folded"], json!(6));
    assert_eq!(row["member_total"], json!(7));
    assert_eq!(row["members_truncated"], json!(false));
    let members = row["members"]
        .as_array()
        .expect("members")
        .iter()
        .map(|member| member["address"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    let mut expected = vec![terminal.clone()];
    expected.extend(entries.iter().cloned());
    assert_eq!(members, expected, "every member is recoverable: {row}");
    assert!(
        row["members"].as_array().expect("members").iter().all(|member| member["matched"] == json!(true)
            && member["kept"] == json!(true)),
        "every member of the group matched and survived the filters: {row}"
    );

    // The whole page: the two singles are their own rows, in address order after the group.
    let all = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_eq!(addresses(&all), {
        let mut expected = vec![terminal.clone()];
        expected.extend(singles.iter().cloned());
        expected
    });
    assert_eq!(all["shown"], json!(3));
    // The same read and query give the same rows, so the fold is deterministic.
    let again = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_eq!(all, again);
}

/// Grouping is derived from the read, so it follows a revision change: a statement that is no longer
/// exact stops folding, and the confirmed entry keeps folding through the same edit (§9.2,
/// S14-AC07). Nothing about a group is stored.
#[test]
fn folding_follows_a_revision_change() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "修订", 3);
    let terminal = format!("{tree}/1");
    let duplicate = format!("{tree}/2");
    let entry = format!("{tree}/3");
    mcp.ok(
        "edit_card",
        json!({ "at": terminal, "title": "甲的陈述", "body": "补偿需求项决定就业。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": duplicate, "title": "乙", "body": "补偿需求项决定就业。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": entry, "title": "甲的入口",
            "body": format!("补偿需求项的入口。\n\n## 同述入口\n\n- [[{terminal}]] 完整陈述。") }),
    );
    let before = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_eq!(before["total"], json!(3));
    assert_eq!(before["row_total"], json!(1), "one statement, three Cards");
    assert_eq!(before["folded_total"], json!(2));
    assert_eq!(before["results"][position(&before, &terminal)]["folded"], json!(2));

    // A changed statement is a different claim: it stops folding, while the entry still does.
    mcp.ok(
        "edit_card",
        json!({ "at": duplicate, "title": "乙", "body": "补偿需求项不决定就业。" }),
    );
    let changed = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_ne!(
        changed["archive_fingerprint"], before["archive_fingerprint"],
        "the read names its revision"
    );
    assert_eq!(changed["total"], json!(3));
    assert_eq!(changed["row_total"], json!(2), "the group lost its duplicate: {changed}");
    assert_eq!(changed["folded_total"], json!(1));
    assert_eq!(changed["results"][position(&changed, &terminal)]["folded"], json!(1));
    assert_eq!(changed["results"][position(&changed, &duplicate)]["folded"], json!(0));

    // Writing the statement back groups the three Cards again, from the same read.
    mcp.ok(
        "edit_card",
        json!({ "at": duplicate, "title": "乙", "body": "补偿需求项决定就业。" }),
    );
    let again = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_eq!(again["total"], json!(3));
    assert_eq!(again["row_total"], json!(1));
    assert_eq!(again["folded_total"], json!(2));

    // Removing the entry's section is a revision change too: the group is then the two statements.
    mcp.ok(
        "edit_card",
        json!({ "at": entry, "title": "甲的入口", "body": "补偿需求项的入口。" }),
    );
    let without_entry = mcp.ok("search_cards", json!({ "query": "补偿需求项", "mode": "entry" }));
    assert_eq!(without_entry["total"], json!(3));
    assert_eq!(without_entry["row_total"], json!(2));
    assert_eq!(without_entry["folded_total"], json!(1));
    let row = &without_entry["results"][position(&without_entry, &terminal)];
    assert_eq!(row["folded"], json!(1));
    assert_eq!(row["member_total"], json!(2), "only the duplicate is left: {row}");
}

/// The canonical substantive Card is the representative even when the query named only the entry
/// that points at it: an accepted entry is navigation for the statement, so the row shows the
/// statement and its `reason` names the entry the query matched (§9.2, D209).
#[test]
fn the_canonical_statement_answers_a_query_that_matched_only_its_entry() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "入口", 2);
    let statement = format!("{tree}/1");
    let entry = format!("{tree}/2");
    mcp.ok(
        "edit_card",
        json!({ "at": statement, "title": "分解的说法", "body": "补偿需求项决定就业。" }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": entry, "title": "分解的陈述入口",
            "body": format!("这里只留入口。\n\n## 同述入口\n\n- [[{statement}]] 完整陈述。") }),
    );
    let found = mcp.ok("search_cards", json!({ "query": "陈述入口", "mode": "entry" }));
    assert_eq!(found["total"], json!(1), "only the entry matched: {found}");
    assert_eq!(found["row_total"], json!(1));
    let row = &found["results"][0];
    assert_eq!(row["address"], json!(statement), "the statement is the row: {row}");
    assert_eq!(row["representative"], json!(statement));
    assert_eq!(row["folded"], json!(0));
    assert_eq!(row["member_total"], json!(2));
    assert!(
        row["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains(&format!("[[{entry}]]"))),
        "the reason names the entry the query matched: {row}"
    );
    let members = row["members"].as_array().expect("members").clone();
    assert_eq!(members[1]["address"], json!(entry));
    assert_eq!(members[1]["statement"], json!("entry"));
    assert_eq!(members[1]["matched"], json!(true));
    assert_eq!(members[1]["role"], json!("hit"));
    assert_eq!(members[0]["matched"], json!(false), "the statement itself holds no query word");
    assert_eq!(members[0]["statement"], json!("substantive"));
}

/// Only an Idea Card states the claim a fold may hide: two Model parts, Findings or Events with
/// equal text are not a demonstrated restatement, because their meaning is also their facet, their
/// labelled lines and source, or what happened (§4.5, S14-AC01, S14-AC06).
#[test]
fn two_identical_model_parts_or_findings_never_fold() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "结构化卡", 4);
    let setting = format!("{tree}/1");
    let assumption = format!("{tree}/2");
    let finding = format!("{tree}/3");
    let finding_two = format!("{tree}/4");
    // Two Model parts of one book's model: the same unfinished text, two different facets.
    for (at, facet) in [(&setting, "设定"), (&assumption, "假设")] {
        mcp.ok(
            "edit_card",
            json!({ "at": at, "type": "model", "facet": facet, "title": format!("{facet}：市场结构"),
                "body": "市场上有两家厂商。" }),
        );
    }
    // Two Finding Cards whose result line is the same but whose measured data differ, joined by the
    // same wording; the source line is dropped by the fingerprint, so only the type keeps them apart.
    mcp.ok(
        "edit_card",
        json!({ "at": finding, "type": "finding", "title": "发现一",
            "body": format!("测量：厂商数量。\n数据：两家厂商。\n方法：回归。\n结果：厂商数量下降。\n局限：样本小。\n来源：[[{setting}]]") }),
    );
    mcp.ok(
        "edit_card",
        json!({ "at": finding_two, "type": "finding", "title": "发现二",
            "body": format!("测量：厂商数量。\n数据：两家厂商。\n方法：回归。\n结果：厂商数量下降。\n局限：样本小。\n来源：[[{assumption}]]") }),
    );
    let found = mcp.ok("search_cards", json!({ "query": "厂商", "mode": "entry" }));
    assert_eq!(found["total"], json!(4), "{found}");
    assert_eq!(found["row_total"], json!(4), "no row folds: {found}");
    assert_eq!(found["folded_total"], json!(0));
    for at in [&setting, &assumption, &finding, &finding_two] {
        let row = &found["results"][position(&found, at)];
        assert_eq!(row["folded"], json!(0), "{at} is its own row: {row}");
        assert_eq!(row["members"], json!(null), "{at} has no confirmed group: {row}");
    }
}

#[test]
fn an_exact_term_precedes_a_prefix_term_whatever_the_score() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "均衡", 2);
    let exact = format!("{tree}/1");
    let prefix = format!("{tree}/2");
    mcp.ok("edit_card", json!({ "at": exact, "title": "甲", "body": "无关。" }));
    // The prefix term's target repeats the query, so its lexical score is the higher one.
    mcp.ok(
        "edit_card",
        json!({ "at": prefix, "title": "乙", "body": "学习。学习。学习。学习。" }),
    );
    register(
        &mut mcp,
        &format!("## 词条\n- 学习：[[{exact}]]\n- 学习曲线：[[{prefix}]]\n"),
    );
    let found = mcp.ok("search_cards", json!({ "query": "学习", "mode": "entry" }));
    assert_eq!(found["results"][position(&found, &exact)]["matched_term"], json!("学习"));
    assert_eq!(
        found["results"][position(&found, &prefix)]["matched_term"],
        json!("学习曲线")
    );
    assert!(
        found["results"][position(&found, &exact)]["score"]
            .as_i64()
            .is_some_and(|score| found["results"][position(&found, &prefix)]["score"]
                .as_i64()
                .is_some_and(|other| score < other)),
        "the prefix term's target scores higher: {found}"
    );
    assert!(
        position(&found, &exact) < position(&found, &prefix),
        "the exact label precedes the prefix label before any score: {}",
        addresses(&found).join(", ")
    );
}

#[test]
fn within_a_tier_the_lexical_score_orders_the_ties() {
    let home = TestHome::new();
    let mut mcp = home.mcp();
    let tree = topic(&mut mcp, "政策", 2);
    let once = format!("{tree}/1");
    let thrice = format!("{tree}/2");
    // Neither title holds the term, so both are body hits; the repeated body scores higher.
    mcp.ok("edit_card", json!({ "at": once, "title": "甲", "body": "这里讨论学习。" }));
    mcp.ok(
        "edit_card",
        json!({ "at": thrice, "title": "乙", "body": "学习。学习。学习。" }),
    );
    let found = mcp.ok("search_cards", json!({ "query": "学习", "mode": "entry" }));
    assert_eq!(found["results"][position(&found, &once)]["rank_tier"], json!(6));
    assert_eq!(found["results"][position(&found, &thrice)]["rank_tier"], json!(6));
    assert!(
        found["results"][position(&found, &thrice)]["score"]
            .as_i64()
            .is_some_and(|score| score > found["results"][position(&found, &once)]["score"].as_i64().unwrap_or(i64::MAX)),
        "{found}"
    );
    assert!(
        position(&found, &thrice) < position(&found, &once),
        "the higher lexical score orders a tie inside the tier: {}",
        addresses(&found).join(", ")
    );

    // One term with three destinations: every row names all three, and address order breaks the
    // remaining tie.
    let unit_tree = topic(&mut mcp, "均衡", 3);
    let one = format!("{unit_tree}/1");
    let two = format!("{unit_tree}/2");
    let three = format!("{unit_tree}/3");
    register(
        &mut mcp,
        &format!("## 词条\n- 均衡：[[{one}]] [[{two}]] [[{three}]]\n"),
    );
    let tied = mcp.ok("search_cards", json!({ "query": "均衡", "mode": "entry" }));
    let entry_rows = rows(&tied)
        .into_iter()
        .filter(|row| row["role"] == json!("entry"))
        .collect::<Vec<_>>();
    assert_eq!(
        entry_rows
            .iter()
            .map(|row| row["address"].as_str().unwrap().to_string())
            .collect::<Vec<_>>(),
        vec![one.clone(), two.clone(), three.clone()],
        "natural address order breaks the final tie: {tied}"
    );
    assert!(entry_rows.iter().all(|row| row["entry_targets"] == json!([one, two, three])));
}
