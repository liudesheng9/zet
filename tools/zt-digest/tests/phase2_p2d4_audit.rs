//! Scratch-archive acceptance for the single-book audit and its evidence files.
//! Owner: Xingtong Chen

use rusqlite::{Connection, OpenFlags, params};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "support/zt_program.rs"]
mod zt_program;

struct Scratch {
    root: tempfile::TempDir,
    zt: PathBuf,
}

impl Scratch {
    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = Command::new(program);
        command.env("ZT_CONFIG_DIR", self.root.path().join("config"))
            .env("ZT_GUI_PORT", "0");
        command
    }

    fn run_zt(&self, args: &[&str]) {
        success(self.command(&self.zt).args(args).output().unwrap());
    }

    fn mcp(&self, tool: &str, arguments: Value) -> Value {
        let mut child = self.command(&self.zt).arg("mcp")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().unwrap();
        {
            let mut input = child.stdin.take().unwrap();
            for request in [
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-06-18","capabilities":{},
                    "clientInfo":{"name":"phase2-p2d4-audit","version":"1"},
                }}),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":tool,"arguments":arguments}}),
            ] {
                writeln!(input, "{request}").unwrap();
            }
        }
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{tool}: {stdout}\n{}", String::from_utf8_lossy(&output.stderr));
        let reply = stdout.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|reply| reply["id"] == 2).unwrap_or_else(|| panic!("{tool}: missing MCP reply in {stdout}"));
        assert_eq!(reply["result"]["isError"], false, "{tool}: {reply}");
        reply["result"]["structuredContent"].clone()
    }

    fn audit(&self, args: &[&str]) -> Output {
        let program = std::env::var_os("ZT_TEST_DIGEST")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_zt-digest").into());
        self.command(program).env("ZT_CHECK_ZT", &self.zt)
            .arg("audit").args(args).output().unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = self.command(&self.zt).arg("down").output();
    }
}

fn success(output: Output) {
    assert!(output.status.success(), "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

fn read_json(dir: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
}

fn seeded_archive() -> Scratch {
    let scratch = Scratch {
        root: tempfile::tempdir().unwrap(),
        zt: zt_program::zt_program().expect("set ZT_TEST_ZT to the freshly built zt"),
    };
    let archive = scratch.root.path().join("archive");
    fs::create_dir(&archive).unwrap();
    // Seed before the first startup so its migrations assign real Card identities,
    // filing coordinates and cached titles, including for the human-only fixture.
    // Include the current Card types and model levels so startup keeps the seeded Term name.
    let database = archive.join("zt.sqlite3");
    let conn = Connection::open(&database).unwrap();
    conn.execute_batch(
        "CREATE TABLE cards (
            row_id INTEGER PRIMARY KEY, location TEXT UNIQUE, citation_key TEXT UNIQUE,
            is_topic INTEGER NOT NULL, is_lit INTEGER NOT NULL, bibtex TEXT, text TEXT NOT NULL,
            workspace TEXT NOT NULL,
            card_type TEXT NOT NULL CHECK(card_type IN ('idea', 'event', 'finding', 'model', 'hub', 'term', 'cited')),
            model_facet TEXT, model_emphasis TEXT,
            model_level TEXT CHECK(model_level IS NULL OR model_level IN ('concept', 'formal', 'empirical')),
            hub_level TEXT, math_form TEXT, term_name TEXT,
            card_title TEXT, is_restatement INTEGER,
            CHECK(term_name IS NULL OR card_type = 'term')
         );
         CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         INSERT INTO metadata VALUES ('next_topic_id', '1');",
    ).unwrap();
    for (book, workspace) in [("A2020", "agent"), ("B2020", "agent"), ("Human2020", "human")] {
        conn.execute(
            "INSERT INTO cards(citation_key,is_topic,is_lit,bibtex,text,workspace,card_type)
             VALUES (?1,0,1,?2,?3,?4,'idea')",
            params![book, format!("@book{{{book},title={{{book}}}}}"), format!("# {book}\n"), workspace],
        ).unwrap();
        let anchors = if workspace == "human" { 1 } else { 3 };
        for n in 1..=anchors {
            conn.execute(
                "INSERT INTO cards(location,is_topic,is_lit,text,workspace,card_type)
                 VALUES (?1,0,0,?2,?3,'idea')",
                params![format!("{book}/{n}"), format!("# 来源章节 {n}\n\n本章介绍实数。\n"), workspace],
            ).unwrap();
        }
    }
    let add = |at: &str, workspace: &str, kind: &str, title: &str, body: &str| {
        conn.execute(
            "INSERT INTO cards(location,is_topic,is_lit,text,workspace,card_type)
             VALUES (?1,?2,0,?3,?4,?5)",
            params![at, at == "0/0", format!("# {title}\n\n{body}\n"), workspace, kind],
        ).unwrap();
    };
    let a_idea_body = concat!(
        "对应 [[B2020/1|a]]：两张卡都讨论控制权影响投资的机制。\n",
        "对应 [[B2020/2|a]]：这一章节目录列出投资约束的来由。\n",
        "对照 [[Human2020/1|a]]：另一套安排也会影响投资。");
    add("A2020/1|a", "agent", "idea", "控制权影响投资", a_idea_body);
    add("A2020/1|b", "agent", "finding", "样本中的投资增加", "样本中的投资增加。");
    add("A2020/1|c", "agent", "event", "投资政策出台", "该政策于本年出台。");
    add("A2020/1|d", "agent", "model", "投资的概念模型", "问题：投资由什么决定？");
    add("A2020/1|d|a", "agent", "model", "设定", "投资者持有控制权。");
    add("A2020/1|e", "agent", "idea", "全书章节", "[[A2020/1]] [[A2020/2]] [[A2020/3]]");
    let b_idea_body = "对应 [[A2020/1|a]]：控制权改变投资者的预期收益。";
    add("B2020/1|a", "agent", "idea", "控制权改变激励", b_idea_body);
    add("B2020/1|b", "agent", "idea", "章节目录", concat!(
        "[[B2020/1]] [[B2020/2]] [[B2020/3]]\n",
        "对应 [[A2020/1|a]]：读这一章可以比较投资约束。"));
    add("B2020/1|c", "agent", "idea", "投资背景材料", "参见 [[A2020/1|a]]。");
    // This Structure Card is outside the first anchor's candidate branches.
    add("B2020/2|a", "agent", "idea", "各章导览", concat!(
        "本卡是《B2020》的结构卡。\n",
        "对应 [[A2020/1|a]]：该卡说明本书章节中的投资约束。"));
    add("B2020/2|b", "agent", "term", "术语表", concat!(
        "| 术语 | 不用 | 意思 | 首次定义 |\n",
        "| --- | --- | --- | --- |\n",
        "| 均衡 | | 双方都不改变策略 | §2 |"));
    add("B2020/2|b|a", "agent", "term", "均衡", "双方都不改变策略。");
    add("B2020/3|a", "agent", "cited", "引用文献", concat!(
        "| 编号 | 文献 | 年份 | 引用处 | 关系 |\n",
        "| --- | --- | --- | --- | --- |\n",
        "| 1 | [[A2020]] | 2020 | §3 | 背景 |"));
    add("Human2020/1|a", "human", "idea", "风险改变投资选择",
        "对应 [[A2020/1|a]]：风险在两种安排下都改变投资选择。");
    add("0/0", "agent", "idea", "投资", "投资主题。");
    add("A2020/1|f", "agent", "hub", "概念注册表", concat!(
        "## 词条\n\n",
        "- 样本投资：[[A2020/1|b]]\n",
        "- 投资主题：[[0/0]]"));
    conn.execute("UPDATE cards SET model_level='concept' WHERE location='A2020/1|d'", []).unwrap();
    conn.execute("UPDATE cards SET model_facet='设定' WHERE location='A2020/1|d|a'", []).unwrap();
    conn.execute("UPDATE cards SET term_name='均衡' WHERE location='B2020/2|b|a'", []).unwrap();
    conn.execute("UPDATE cards SET hub_level='register' WHERE location='A2020/1|f'", []).unwrap();
    drop(conn);
    scratch.run_zt(&["config", "set", "archive_root", archive.to_str().unwrap()]);
    scratch.run_zt(&["up"]);
    // Promote into a Topic through the normal writer. A2020 cites the original handle
    // so its outbound Bridge must resolve to the now-filed substantive Card.
    let connection = scratch.mcp("create_connection_tree", json!({"title":"审计关联树"}));
    let native = scratch.mcp("create_connection_card", json!({
        "tree":connection["tree"], "parent_placement_id":connection["root_placement_id"],
        "title":"风险与回报需要一起评估",
        "body":"对照 [[A2020/1|a]]：风险和控制权增加投资时的成本不同。",
    }));
    let handle = native["handle"].as_str().unwrap();
    let plan = scratch.mcp("promote_card", json!({"at":handle,"to":"0/1"}));
    let applied = scratch.mcp("promote_card", json!({
        "at":handle, "to":"0/1", "confirm":plan["confirm"], "plan_hash":plan["plan_hash"],
        "expected_revision":plan["expected_revision"],
    }));
    assert_eq!(applied["applied"], true);
    scratch.mcp("edit_card", json!({
        "at":"B2020/1|a",
        "body":format!("{b_idea_body}\n对应 [[0/1]]：这张卡讨论投资和风险之间的关系。"),
    }));
    scratch.mcp("edit_card", json!({
        "at":"A2020/1|a",
        "body":format!("{a_idea_body}\n\n对照 [[{handle}]]：风险也会改变投资的预期回报。"),
    }));
    scratch.run_zt(&["reindex"]);
    let conn = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let term_name: Option<String> = conn.query_row(
        "SELECT term_name FROM cards WHERE location = ?1",
        ["B2020/2|b|a"],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(term_name.as_deref(), Some("均衡"), "startup must preserve the fixture's Term name");
    scratch
}

#[test]
fn book_audit_matches_global_metrics_and_writes_scoped_source_evidence() {
    let scratch = seeded_archive();
    let global = scratch.root.path().join("global");
    let scoped = scratch.root.path().join("scoped");
    success(scratch.audit(&["-Out", global.to_str().unwrap()]));
    success(scratch.audit(&["-Out", scoped.to_str().unwrap(), "-CitationKey", "A2020"]));

    let global_report = read_json(&global, "audit.json");
    let book_report = read_json(&scoped, "audit.json");
    assert_eq!(book_report["scope"], "A2020");
    assert_eq!(book_report["archive_revision"], global_report["archive_revision"]);
    assert_eq!(book_report["complete"], true);
    assert_eq!(book_report["books"], json!([global_report["books"][0]]));
    let book = &book_report["books"][0];
    let global_book = &global_report["books"][0];
    assert_eq!(book["cards"], 11);
    assert_eq!(book["models"]["count"], 1);
    assert_eq!(book["cards_by_category"]["structure"], 1);
    assert_eq!(book["cards_by_category"]["finding"], 1);
    assert_eq!(book["cards_by_category"]["event"], 1);
    assert!(book["orphans"]["list"].as_array().unwrap().contains(&json!("A2020/1|c")));
    assert_eq!(book["bridges"], json!({
        "out": {"books": {"B2020": 1}, "human": 1, "unattributed": 1},
        "in": {"books": {"B2020": 1}, "human": 1, "unattributed": 1},
        "island": false, "complete": true, "peers": 4,
    }));
    assert_eq!(book["bridges"].to_string(), global_book["bridges"].to_string());
    let global_measures = &global_report["baseline"]["measures"];
    let scoped_measures = &book_report["baseline"]["measures"];
    assert_eq!(scoped_measures["P7"], global_measures["P7"]);
    assert_eq!(scoped_measures["P7"]["cross_book_lines"]["observed_lines"], 2);
    assert_eq!(scoped_measures["P7"]["unsupported"]["value"], 1);
    assert_eq!(scoped_measures["P8"], global_measures["P8"]);
    assert_eq!(scoped_measures["P8"]["known"], true);
    assert_eq!(scoped_measures["P8"]["values"]["navigation_targets"], 1);
    assert_eq!(scoped_measures["P14"]["values"], global_measures["P14"]["values"]);
    assert_eq!(scoped_measures["P14"]["human_cards"], 3);
    assert_eq!(global_measures["P14"]["to_agent_links"]["authored"], 1);
    assert_eq!(scoped_measures["P14"]["known"], false);
    assert!(scoped_measures["P14"]["to_agent_links"]["authored"].is_null());
    for field in ["cards", "trees", "topic_trees", "books", "cards_by_category", "broken_links", "hubs"] {
        assert_eq!(book_report["workspace"][field], global_report["workspace"][field], "{field}");
    }
    let categories = &book_report["workspace"]["cards_by_category"];
    assert_eq!(categories.to_string(), global_report["workspace"]["cards_by_category"].to_string());
    assert_eq!(categories["structure"], 3);
    assert_eq!(categories["term"], 1);
    assert_eq!(categories["terms"], 1);
    assert_eq!(categories["cited-list"], 1);
    assert_eq!(book_report["workspace"]["cards"], 25);
    assert_eq!(book_report["workspace"]["unattributed"]["orphans"], json!([]));
    let addresses = fs::read_to_string(scoped.join("audit-addresses.txt")).unwrap();
    assert_eq!(addresses.lines().count(), 25);
    assert_eq!(addresses, fs::read_to_string(global.join("audit-addresses.txt")).unwrap());
    assert_eq!(book_report["sidecars"]["addresses_sha256"], global_report["sidecars"]["addresses_sha256"]);

    let global_cards = read_json(&global, "audit-cards.json");
    let expected: Vec<_> = global_cards.as_array().unwrap().iter()
        .filter(|card| card["tree"] == "A2020").cloned().collect();
    let scoped_cards = read_json(&scoped, "audit-cards.json");
    assert_eq!(scoped_cards, json!(expected));
    let endpoint = scoped_cards.as_array().unwrap().iter().find(|card| card["address"] == "A2020/1|a").unwrap();
    assert!(endpoint["inbound"].as_array().unwrap().contains(&json!("B2020/1|a")));
    let faults = fs::read_to_string(scoped.join("audit-faults.txt")).unwrap();
    let global_faults = fs::read_to_string(global.join("audit-faults.txt")).unwrap();
    let mut scoped_faults: Vec<_> = faults.lines().collect();
    let mut expected_faults: Vec<_> = global_faults.lines()
        .filter(|line| line.starts_with("A2020 ") || line.starts_with("A2020/")).collect();
    scoped_faults.sort_unstable();
    expected_faults.sort_unstable();
    assert_eq!(scoped_faults, expected_faults);

    let sources = read_json(&scoped, "audit-sources.json");
    assert_eq!(sources["scope"], "A2020");
    let cards = sources["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 11);
    assert!(cards.iter().all(|card| card["inferred"] == "A2020"));
    let sources = read_json(&global, "audit-sources.json");
    assert_eq!(sources["scope"], "agent");
    assert_eq!(sources["cards"].as_array().unwrap().len(), 28);

    let targets = scratch.root.path().join("orphan-targets.txt");
    fs::write(&targets, "0/1\nA2020/1|c\n").unwrap();
    success(scratch.audit(&["-Out", scoped.to_str().unwrap(), "-CitationKey", "A2020",
        "-OrphanTargets", targets.to_str().unwrap()]));
    let report = read_json(&scoped, "audit.json");
    assert_eq!(report["orphan_check"]["targets"], json!(["0/1", "A2020/1|c"]));
    assert_eq!(report["orphan_check"]["list"], json!(["A2020/1|c"]));
    assert_eq!(report["orphan_check"]["inbound_from_idea_with_kind"]["0/1"], 2);
    assert_eq!(read_json(&scoped, "audit-sources.json")["cards"].as_array().unwrap().len(), 11);

    let files = ["audit-addresses.txt", "audit-cards.json", "audit-sources.json", "audit-faults.txt",
        "audit.md", "audit.json"];
    let before: Vec<_> = files.iter().map(|name| fs::read(scoped.join(name)).unwrap()).collect();
    let missing_baseline = scratch.root.path().join("missing-baseline.json");
    let refused = scratch.audit(&["-Out", scoped.to_str().unwrap(), "-CitationKey", "A2020",
        "-Baseline", missing_baseline.to_str().unwrap()]);
    assert!(!refused.status.success());
    for (name, bytes) in files.iter().zip(before) {
        assert_eq!(fs::read(scoped.join(name)).unwrap(), bytes, "{name}");
    }
}
