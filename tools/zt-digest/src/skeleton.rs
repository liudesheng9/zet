//! `zt-digest skeleton`: the port of `scripts/book-digest/book-skeleton.ps1`, the book's skeleton
//! (docs/digest-card-layers-proposal.md, proposal 7): the Literature Card index and the structure
//! Card. A digest writes only the Literature tree (docs/literature-only-digest-design.md); the
//! Topic bodies are zt-idea-grow's. The tool builds each frame from the manifest and the
//! book's tree. One DeepSeek job writes the short texts as JSON.
//!
//!   zt-digest skeleton -Step plan|apply -Staging <folder> -Work <folder> [-Audit <audit.json>]
//!                      [-Thesis <text>] [-Decisions <decisions.json>] [-Apply]
//!
//! -Audit is accepted for compatibility. Every step prints compact JSON as its last line.
//!
//!   plan   writes job.md (one section per group, the book's Model Cards with their levels, its
//!          Event Cards, and the SELF-CHECK line
//!          `zt-digest skeleton -Step apply …` without -Apply) and the instruction file.
//!   apply  reads out\skeleton.json and checks it; with -Apply writes the structure Card, the
//!          Literature Card index. An answer that still carries `topics` is a problem.

use crate::args::Args;
use crate::organize::common::{self, Lazy, Sb, prop, pstr};
use crate::ps::{self, CiMap, eq, field, is_in};
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;
use zt_check::mcp::{reply_error, reply_text, scope::is_topic_address};

static SEMICOLON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[；;]").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static STRUCTURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^本卡是《.*》的结构卡").unwrap());
static TERM_TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^术语表").unwrap());
static DOCUMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*原书文档").unwrap());

const PROMPT: &str = "按以上说明写出骨架 JSON 文件。最后只回复一行 JSON。";
const DOC: &str = "dsh-skeleton-instructions.zh.md";

struct Params {
    step: String,
    staging: String,
    work: String,
    thesis: String,
    decisions: String,
    apply: bool,
}

/// What the book holds, from the manifest and one Literature tree read.
struct Book {
    key: String,
    title: String,
    groups: Vec<Value>,
    anchors: Vec<String>,
    known: HashSet<String>,
    models: Vec<Value>,
    events: Vec<Value>,
    structure: Option<Value>,
    term_table: Option<String>,
}

impl Book {
    fn from_tree(manifest: &Value, tree: &Value) -> Result<Self> {
        let key = pstr(manifest, "citation_key");
        if tree["root"].as_str() != Some(key.as_str())
            || tree["workspace"] != "agent" || tree["zone"] != "literature"
        {
            bail!("no agent Literature tree `{key}`");
        }
        let cards = tree["cards"].as_array().context("incomplete skeleton tree read: missing cards")?;
        if tree["complete"] != true {
            bail!("incomplete skeleton tree read for `{key}`");
        }
        let groups: Vec<Value> = ps::pipe(prop(manifest, "groups")).into_iter().cloned().collect();
        let anchors: Vec<String> = groups.iter().map(|g| format!("{key}/{}", pstr(g, "n"))).collect();
        let mut known = HashSet::new();
        let mut models = Vec::new();
        let mut events = Vec::new();
        for card in cards {
            let address = card["address"].as_str().filter(|a| !a.is_empty())
                .context("incomplete skeleton tree read: missing Card address")?;
            if !is_topic_address(address) {
                known.insert(address.to_owned());
            }
            match card["type"].as_str() {
                Some("model") if pstr(card, "facet").is_empty() && pstr(card, "model_facet").is_empty() => {
                    models.push(card.clone());
                }
                Some("event") => events.push(card.clone()),
                _ => {}
            }
        }
        // The audit catalogue listed both in lexical address order.
        models.sort_by(|a, b| a["address"].as_str().cmp(&b["address"].as_str()));
        events.sort_by(|a, b| a["address"].as_str().cmp(&b["address"].as_str()));

        let first_anchor = format!("{key}/1");
        let structure = cards.iter().find(|c| STRUCTURE.is_match(&pstr(c, "excerpt"))).or_else(|| {
            // Older structure Cards have no marker. Look for the Side idea linking at least half of the anchors.
            cards.iter().find(|c| {
                eq(&pstr(c, "parent"), &first_anchor)
                    && eq(&pstr(c, "edge"), "side")
                    && eq(&pstr(c, "type"), "idea")
                    && !TERM_TABLE.is_match(&pstr(c, "title"))
                    && ps::pipe(prop(c, "links")).iter().filter(|l| is_in(&ps::s(l), &anchors)).count() * 2 >= anchors.len()
            })
        }).cloned();
        let term_table = cards.iter().find(|c| TERM_TABLE.is_match(&pstr(c, "title"))).map(|c| pstr(c, "address"));
        Ok(Self { key, title: pstr(manifest, "book_title"), groups, anchors, known, models, events, structure, term_table })
    }

    fn add_known_targets(&mut self, cards: &[(String, Value)]) {
        for (requested, card) in cards {
            // The former address list contained only exact addresses of agent Cards.
            if !is_topic_address(requested)
                && card["workspace"] == "agent" && card["address"].as_str() == Some(requested.as_str())
            {
                self.known.insert(requested.clone());
            }
        }
    }
}

pub fn cli(argv: &[String]) -> Result<i32> {
    let names = ["Step", "Staging", "Work", "Audit", "Thesis", "Decisions"];
    let a = Args::parse(&util::bind_positional(argv, &names)?, &names, &["Apply"])?;
    let step = a.choice("Step", &["plan", "apply"])?;
    let mut p = Params {
        step,
        staging: common::mandatory(&a, "Staging")?,
        work: common::mandatory(&a, "Work")?,
        thesis: a.str("Thesis"),
        decisions: a.str("Decisions"),
        apply: a.flag("Apply"),
    };
    let manifest = common::manifest(&p.staging)?;
    let key = pstr(&manifest, "citation_key");
    let planning = p.step == "plan";
    let out = ps::join(&p.work, "out");
    let mut zt = Lazy::new();
    // R328 (§15.2): plan and live apply stop before their first file or Card on a locked tree.
    if planning || p.apply {
        if let Some(refusal) = crate::lockcheck::preflight_strict(zt.get()?, "skeleton", &p.step, &key)? {
            return crate::lockcheck::stop("skeleton", &refusal);
        }
    }
    std::fs::create_dir_all(&p.work)?;
    std::fs::create_dir_all(&out)?;

    if planning {
        let (book, cards) = read_book(zt.get()?, &manifest, None, false)?;
        plan(&p, &book, &out, &cards)
    } else {
        let file = ps::join(&out, "skeleton.json");
        if !ps::exists(&file) {
            util::print_line(&ps::json_compact(&json!({ "ok": false, "error": "no skeleton.json" })))?;
            return Ok(0);
        }
        let sk = common::read_json(&file)?;
        let (book, cards) = read_book(zt.get()?, &manifest, Some(&sk), p.apply)?;
        apply(&mut p, &book, &sk, &cards, zt.get()?)
    }
}

fn read_book(zt: &mut Zt, manifest: &Value, sk: Option<&Value>, write: bool) -> Result<(Book, HashMap<String, Value>)> {
    let key = pstr(manifest, "citation_key");
    let targets = sk.map(cited_targets).unwrap_or_default();
    util::retry_changing_view(true, &[0, 0], |_| {}, || {
        let tree = zt.call("get_tree", json!({ "tree": key }))?;
        let revision = tree["archive_revision"].as_u64().context("incomplete skeleton tree read: missing archive revision")?;
        let identity = &tree["archive_identity"];
        if identity["id"].as_str().is_none_or(str::is_empty) {
            bail!("incomplete skeleton tree read: missing archive identity");
        }
        let mut book = Book::from_tree(manifest, &tree)?;
        let mut addresses = if sk.is_none() {
            book.anchors.clone()
        } else {
            targets.iter().filter(|a| !is_topic_address(a) && !book.known.contains(*a)).cloned().collect()
        };
        if write && let Some(structure) = &book.structure {
            // Read the edit base at the same revision used to identify the structure Card.
            addresses.push(pstr(structure, "address"));
        }
        addresses.sort_unstable();
        addresses.dedup();
        let mut cards = HashMap::new();
        if !addresses.is_empty() {
            let resolved = read_skeleton_cards(zt, &addresses, revision, identity, sk.is_none())?;
            if sk.is_some() {
                book.add_known_targets(&resolved);
            }
            cards.extend(resolved);
        }
        Ok((book, cards))
    })
}

// Keep the identity from each optional batch. The optional Card wrapper exposes only its revision.
fn read_skeleton_cards(zt: &mut Zt, mut addresses: &[String], revision: u64, identity: &Value, required: bool) -> Result<Vec<(String, Value)>> {
    let mut resolved = Vec::new();
    let mut width = 64;
    while !addresses.is_empty() {
        let chunk = &addresses[..addresses.len().min(width)];
        let mut reply = zt.request("get_cards", json!({"addresses": chunk, "view": "text"}))?;
        let error = reply_error(&reply);
        let mut view = match reply.pointer_mut("/result/structuredContent").filter(|v| !v.is_null()) {
            Some(view) => view.take(),
            None if error.is_some() => bail!("get_cards: {}", error.unwrap()),
            None => serde_json::from_str(&reply_text(&reply)).context("invalid skeleton Card reply")?,
        };
        if let Some(error) = error {
            if view["code"] == "read_limit" && chunk.len() > 1 {
                width = chunk.len() / 2;
                continue;
            }
            bail!("get_cards: {error}");
        }
        if view["archive_revision"].as_u64() != Some(revision) || &view["archive_identity"] != identity {
            bail!("changing read view while reading skeleton Cards");
        }
        let Value::Array(rows) = view["cards"].take() else {
            bail!("incomplete skeleton Card read: missing cards");
        };
        let missing = view["missing"].as_array().context("incomplete skeleton Card read: missing dispositions")?;
        if view["complete"].as_bool() != Some(missing.is_empty()) || (required && !missing.is_empty()) {
            bail!("incomplete skeleton Card read: missing {missing:?}");
        }
        let expected: HashSet<_> = chunk.iter().map(String::as_str).collect();
        let mut accounted = HashSet::new();
        fn requested(card: &Value) -> Option<&str> {
            card["requested"].as_str().or_else(|| card["address"].as_str())
        }
        for at in rows.iter().map(requested).chain(missing.iter().map(Value::as_str)) {
            if !at.is_some_and(|at| expected.contains(at) && accounted.insert(at)) {
                bail!("incomplete skeleton Card read: invalid requested address");
            }
        }
        if accounted != expected || rows.iter().any(|row| {
            row["address"].as_str().is_none_or(str::is_empty)
                || row["card_id"].as_str().is_none_or(str::is_empty)
        }) {
            bail!("incomplete skeleton Card read: missing requested address or Card identity");
        }
        resolved.extend(rows.into_iter().map(|card| (requested(&card).unwrap().to_owned(), card)));
        addresses = &addresses[chunk.len()..];
    }
    Ok(resolved)
}

fn level_name(level: &Value, other: &str) -> String {
    let level = ps::s(level);
    if eq(&level, "concept") {
        "概念模型".into()
    } else if eq(&level, "formal") {
        "形式模型".into()
    } else {
        other.into()
    }
}

/// `($text -replace '\s+', ' ').Trim()`.
fn one_line(text: &str) -> String {
    SPACES.replace_all(text, " ").trim().to_string()
}

/// The SELF-CHECK line of the job: apply without -Apply checks the JSON and writes nothing.
fn self_check(staging: &str, work: &str) -> String {
    format!("SELF-CHECK: `zt-digest skeleton -Step apply -Staging \"{staging}\" -Work \"{work}\"`（不要加 -Apply）")
}

fn plan(p: &Params, b: &Book, out: &str, by_address: &HashMap<String, Value>) -> Result<i32> {
    let key = &b.key;
    let none = Value::Null;
    let mut sb = Sb::new();
    sb.line(format!("# 骨架任务：《{}》", b.title)).blank().line(format!("把结果写入 `{}`。", ps::join(out, "skeleton.json"))).blank();
    sb.line("## 各组（锚点卡）").blank();
    for g in &b.groups {
        let a = format!("{key}/{}", pstr(g, "n"));
        let c = by_address.get(&a).unwrap_or(&none);
        let mut body = one_line(&pstr(c, "body"));
        if ps::len16(&body) > 600 {
            body = ps::cut16(&body, 600) + "…";
        }
        let headings: Vec<String> = ps::pipe(prop(g, "headings")).into_iter().map(ps::s).collect();
        sb.line(format!("### `{a}`（{}：{}）", pstr(g, "chapter"), headings.join("；")))
            .blank()
            .line(format!("标题：{}", pstr(c, "title")))
            .blank()
            .line(format!("正文：{body}"))
            .blank();
    }
    sb.line("## 模型卡").blank();
    if !b.models.is_empty() {
        for m in &b.models {
            sb.line(format!("- `{}`（{}）{}", field(m, "address"), level_name(&m["level"], "未定层级"), field(m, "title")));
        }
    } else {
        sb.line("（没有）");
    }
    sb.blank().line("## 事件卡").blank();
    if !b.events.is_empty() {
        for e in &b.events {
            let targets: Vec<String> = ps::ps_items(&e["links"]).iter().take(6).map(|l| format!("`{}`", ps::s(l))).collect();
            sb.line(format!("- `{}` {}；它链接：{}", field(e, "address"), field(e, "title"), targets.join("、")));
        }
    } else {
        sb.line("（没有）");
    }
    sb.blank();
    sb.line(self_check(&p.staging, &p.work));
    let job = ps::join(&p.work, "job.md");
    util::write_text(&job, &sb.0)?;
    let doc = util::read_text(ps::join(&common::scripts_dir(), DOC))?;
    let doc_copy = ps::join(&p.work, DOC);
    util::write_text(&doc_copy, &doc.replace("{{KEY}}", key))?;
    let last = json!({
        "groups": b.groups.len(), "models": b.models.len(), "events": b.events.len(),
        "jobs": [{ "id": "skeleton", "files": [doc_copy, job], "prompt": PROMPT }]
    });
    util::print_line(&ps::json_compact(&last))?;
    Ok(0)
}

/// `Get-Links`: resolves every `[[addr]]` or Term-link `[[label@addr]]` target address.
fn links(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for occ in zt_check::text::link_occurrences(text) {
        let raw = text.get(occ.macro_range).unwrap_or_default().to_string();
        out.push((raw, occ.target.to_string()));
    }
    out
}

fn address_list(row: &Value, name: &str) -> Vec<String> {
    row.get(name).and_then(Value::as_array).into_iter().flatten()
        .map(ps::s).filter(|a| !a.trim().is_empty()).collect()
}

/// The targets whose existence `check` tests. Anchors and model references are checked against
/// the book's own lists, and Topic bodies are refused in their entirety.
fn cited_targets(sk: &Value) -> BTreeSet<String> {
    let mut targets = BTreeSet::new();
    for (section, name) in [("chapters", "says"), ("argument", "adds"), ("models", "shows")] {
        for row in ps::pipe(&sk[section]) {
            targets.extend(links(&field(row, name)).into_iter().map(|(_, target)| target));
        }
    }
    for (section, name) in [("argument", "key_cards"), ("events", "supports")] {
        for row in ps::pipe(&sk[section]) {
            targets.extend(address_list(row, name));
        }
    }
    targets
}

/// An argument line of the structure Card.
struct Argument {
    anchor: String,
    adds: String,
    key: Vec<String>,
}

/// What `apply` builds from skeleton.json: the checked parts and the problems.
struct Checked {
    says: CiMap<String>,
    argument: Vec<Argument>,
    model_lines: Vec<String>,
    event_lines: Vec<String>,
    problems: Vec<String>,
}

fn check(sk: &Value, b: &Book) -> Checked {
    let mut problems: Vec<String> = Vec::new();
    let test_text = |problems: &mut Vec<String>, at: &str, text: &str| {
        if let Err(fault) = zt_check::text::parse_links(text) {
            problems.push(format!("{at}: invalid link syntax ({fault:?})"));
        }
        for (raw, target) in links(text) {
            if is_topic_address(&target) || !b.known.contains(&target) {
                problems.push(format!("{at}: {raw} does not exist"));
            }
        }
        if SEMICOLON.is_match(text) {
            problems.push(format!("{at}: a semicolon"));
        }
    };
    let strings = |v: &Value| -> Vec<String> { ps::pipe(v).into_iter().map(ps::s).collect() };

    let mut says: CiMap<String> = CiMap::new();
    let mut seen_chapters: HashSet<String> = HashSet::new();
    for c in ps::pipe(&sk["chapters"]) {
        let anchor = field(c, "anchor");
        if !is_in(&anchor, &b.anchors) {
            problems.push(format!("chapters: `{anchor}` is no anchor"));
            continue;
        }
        if !seen_chapters.insert(ps::key(&anchor)) {
            problems.push(format!("chapters: duplicate anchor `{anchor}`"));
            continue;
        }
        let text = field(c, "says");
        let trimmed = text.trim();
        if trimmed.is_empty() {
            problems.push(format!("{anchor}: says is empty"));
            continue;
        }
        says.insert(&anchor, trimmed.to_string());
        test_text(&mut problems, &anchor, &text);
        if let Some(g) = b.groups.iter().find(|g| ps::eq(&format!("{}/{}", b.key, pstr(g, "n")), &anchor)) {
            let line = format!("- 第 {} 组（{}）：{trimmed} → [[{anchor}]]", pstr(g, "n"), pstr(g, "chapter"));
            for fault in zt_check::check::line_r2_faults(&line) {
                problems.push(format!("{anchor}: R2 on index line {fault}"));
            }
            for fault in zt_check::check::line_r4_faults(&line) {
                problems.push(format!("{anchor}: R4 on index line {fault}"));
            }
            for fault in zt_check::check::line_r5_faults(&line) {
                problems.push(format!("{anchor}: R5 on index line {fault}"));
            }
        }
    }
    for anchor in &b.anchors {
        if !seen_chapters.contains(&ps::key(anchor)) {
            problems.push(format!("chapters: missing anchor `{anchor}`"));
        }
    }

    let mut argument = Vec::new();
    let mut seen_args: HashSet<String> = HashSet::new();
    for a in ps::pipe(&sk["argument"]) {
        let anchor = field(a, "anchor");
        if !is_in(&anchor, &b.anchors) {
            problems.push(format!("argument: `{anchor}` is no anchor"));
            continue;
        }
        if !seen_args.insert(ps::key(&anchor)) {
            problems.push(format!("argument: duplicate anchor `{anchor}`"));
            continue;
        }
        let adds = field(a, "adds").trim().to_string();
        if adds.is_empty() {
            problems.push(format!("{anchor}: argument adds is empty"));
        }
        let raw_keys = address_list(a, "key_cards");
        if raw_keys.len() > 3 {
            problems.push(format!("{anchor}: more than 3 key_cards ({})", raw_keys.len()));
        }
        let mut key = Vec::new();
        for k in raw_keys {
            if zt_check::mcp::scope::is_topic_address(&k) || !b.known.contains(&k) {
                problems.push(format!("{anchor}: key_card `[[{k}]]` is invalid or unknown"));
            } else if key.len() < 3 {
                key.push(k);
            }
        }
        test_text(&mut problems, &anchor, &adds);
        let keys_tail = if key.is_empty() {
            String::new()
        } else {
            format!(" 关键卡片：{}。", key.iter().map(|k| format!("[[{k}]]")).collect::<Vec<_>>().join("、"))
        };
        let rendered = format!("- [[{anchor}]]：{adds}{keys_tail}");
        for fault in zt_check::check::line_r2_faults(&rendered) {
            problems.push(format!("{anchor}: R2 on argument line {fault}"));
        }
        for fault in zt_check::check::line_r4_faults(&rendered) {
            problems.push(format!("{anchor}: R4 on argument line {fault}"));
        }
        for fault in zt_check::check::line_r5_faults(&rendered) {
            problems.push(format!("{anchor}: R5 on argument line {fault}"));
        }
        argument.push(Argument { anchor, adds, key });
    }
    for anchor in &b.anchors {
        if !seen_args.contains(&ps::key(anchor)) {
            problems.push(format!("argument: missing anchor `{anchor}`"));
        }
    }

    let mut model_set: CiMap<&Value> = CiMap::new();
    for m in &b.models {
        model_set.insert(&field(m, "address"), m);
    }
    let mut model_lines = Vec::new();
    let mut seen_models: HashSet<String> = HashSet::new();
    if !(b.models.is_empty() && sk["models"].as_array().is_some_and(Vec::is_empty)) {
        for m in ps::pipe(&sk["models"]) {
            let address = field(m, "address");
            let Some(model) = model_set.get(&address) else {
                problems.push(format!("models: `{address}` is no Model Card of the book"));
                continue;
            };
            if !seen_models.insert(ps::key(&address)) {
                problems.push(format!("models: duplicate model `{address}`"));
                continue;
            }
            let shows = field(m, "shows").trim().to_string();
            if shows.is_empty() {
                problems.push(format!("{address}: shows is empty"));
            }
            test_text(&mut problems, &address, &shows);
            let level = level_name(&model["level"], "模型");
            let mut both = if m.get("built_on_by").is_some_and(Value::is_array) {
                strings(m.get("built_on_by").unwrap_or(&Value::Null))
            } else {
                Vec::new()
            };
            if m.get("builds_on").is_some_and(Value::is_array) {
                both.extend(strings(m.get("builds_on").unwrap_or(&Value::Null)));
            }
            both.retain(|x| !x.trim().is_empty());
            for x in &both {
                if !model_set.contains(x) {
                    problems.push(format!("{address}: model reference `{x}` is no Model Card of the book"));
                }
            }
            let later = ps::select_unique(both.into_iter().filter(|x| model_set.contains(x)));
            let tail = if later.is_empty() {
                String::new()
            } else {
                format!(" 依赖它的模型：{}。", later.iter().map(|x| format!("[[{x}]]")).collect::<Vec<_>>().join("、"))
            };
            let rendered = format!("- [[{address}]]（{level}）：{shows}{tail}");
            for fault in zt_check::check::line_r2_faults(&rendered) {
                problems.push(format!("{address}: R2 on model line {fault}"));
            }
            for fault in zt_check::check::line_r4_faults(&rendered) {
                problems.push(format!("{address}: R4 on model line {fault}"));
            }
            for fault in zt_check::check::line_r5_faults(&rendered) {
                problems.push(format!("{address}: R5 on model line {fault}"));
            }
            model_lines.push(rendered);
        }
    }
    for m in &b.models {
        let addr = field(m, "address");
        if !seen_models.contains(&ps::key(&addr)) {
            problems.push(format!("models: missing model `{addr}`"));
        }
    }

    let event_set: HashSet<String> = b.events.iter().map(|e| ps::key(&field(e, "address"))).collect();
    let mut event_lines = Vec::new();
    let mut seen_events: HashSet<String> = HashSet::new();
    if !(b.events.is_empty() && sk["events"].as_array().is_some_and(Vec::is_empty)) {
        for e in ps::pipe(&sk["events"]) {
            let address = field(e, "address");
            if !event_set.contains(&ps::key(&address)) {
                problems.push(format!("events: `{address}` is no Event Card of the book"));
                continue;
            }
            if !seen_events.insert(ps::key(&address)) {
                problems.push(format!("events: duplicate event `{address}`"));
                continue;
            }
            let raw_supports = address_list(e, "supports");
            if raw_supports.len() > 3 {
                problems.push(format!("{address}: more than 3 supports ({})", raw_supports.len()));
            }
            let mut supports = Vec::new();
            for s_addr in raw_supports {
                if zt_check::mcp::scope::is_topic_address(&s_addr) || !b.known.contains(&s_addr) {
                    problems.push(format!("{address}: support `[[{s_addr}]]` is invalid or unknown"));
                } else if supports.len() < 3 {
                    supports.push(s_addr);
                }
            }
            let what = if supports.is_empty() {
                "本书的论证".to_string()
            } else {
                supports.iter().map(|x| format!("[[{x}]]")).collect::<Vec<_>>().join("、")
            };
            let rendered = format!("- [[{address}]]：例示 {what} 的观点。");
            for fault in zt_check::check::line_r2_faults(&rendered) {
                problems.push(format!("{address}: R2 on event line {fault}"));
            }
            for fault in zt_check::check::line_r4_faults(&rendered) {
                problems.push(format!("{address}: R4 on event line {fault}"));
            }
            for fault in zt_check::check::line_r5_faults(&rendered) {
                problems.push(format!("{address}: R5 on event line {fault}"));
            }
            event_lines.push(rendered);
        }
    }
    for e in &b.events {
        let addr = field(e, "address");
        if !seen_events.contains(&ps::key(&addr)) {
            problems.push(format!("events: missing event `{addr}`"));
        }
    }

    if ps::pipe(&sk["topics"]).iter().any(|t| ps::truthy(t)) {
        problems.push("topics: a digest writes no Topic body; Topic trees are zt-idea-grow's".to_string());
    }
    Checked { says, argument, model_lines, event_lines, problems }
}

/// The structure Card's body.
fn structure_body(marker: &str, key: &str, c: &Checked) -> Result<String> {
    let mut sb = Sb::new();
    sb.line(marker).blank().line("## 论证").blank();
    let mut keyed: Vec<(i64, &Argument)> = Vec::new();
    for a in &c.argument {
        let last = a.anchor.split('/').next_back().unwrap_or_default().to_string();
        keyed.push((ps::int(&Value::String(last))?, a));
    }
    ps::ps_sort(&mut keyed, |x, y| x.0.cmp(&y.0));
    for (_, a) in keyed {
        let keys = if a.key.is_empty() {
            String::new()
        } else {
            format!(" 关键卡片：{}。", a.key.iter().map(|k| format!("[[{k}]]")).collect::<Vec<_>>().join("、"))
        };
        sb.line(format!("- [[{}]]：{}{keys}", a.anchor, a.adds));
    }
    if !c.model_lines.is_empty() {
        sb.blank().line("## 模型").blank();
        for l in &c.model_lines {
            sb.line(l);
        }
    }
    if !c.event_lines.is_empty() {
        sb.blank().line("## 事件").blank();
        for l in &c.event_lines {
            sb.line(l);
        }
    }
    sb.blank().line(format!("来源：[[{key}]]"));
    Ok(sb.0.trim_end().to_string())
}

fn guarded_edit(at: &str, card: &Value, title: Option<&str>, body: &str) -> Result<Value> {
    if card["address"].as_str() != Some(at) {
        bail!("edit base for `{at}` resolved to a different Card");
    }
    let base = card["text"].as_str().with_context(|| format!("missing raw edit base for `{at}`"))?;
    let mut arguments = json!({ "at": at, "base": base, "body": body });
    if let Some(title) = title {
        arguments["title"] = json!(title);
    }
    Ok(json!({ "tool": "edit_card", "arguments": arguments }))
}

fn apply(p: &mut Params, b: &Book, sk: &Value, cards: &HashMap<String, Value>, zt: &mut Zt) -> Result<i32> {
    let key = &b.key;
    let c = check(sk, b);
    if !c.problems.is_empty() {
        util::print_line(&ps::json_compact(&json!({ "ok": false, "problems": c.problems })))?;
        return Ok(0);
    }

    // The thesis: -Thesis, else decisions.json, else the title the structure Card has.
    if p.thesis.is_empty() && !p.decisions.is_empty() && ps::exists(&p.decisions) {
        p.thesis = field(&common::read_json(&p.decisions)?, "thesis");
    }
    if p.thesis.trim().is_empty() {
        p.thesis = match &b.structure {
            Some(s) => pstr(s, "title"),
            None => format!("《{}》的论证结构", b.title),
        };
    }
    let marker = format!("本卡是《{}》的结构卡：按阅读顺序列出全书的论证、模型与事件。", b.title);
    let body = structure_body(&marker, key, &c)?;
    let mut written = Map::new();
    if p.apply {
        let call = match &b.structure {
            Some(s) => {
                let at = pstr(s, "address");
                let card = cards.get(&at).with_context(|| format!("missing structure Card `{at}`"))?;
                guarded_edit(&at, card, Some(&p.thesis), &body)?
            }
            None => json!({ "tool": "create_successor", "arguments": { "at": format!("{key}/1"), "kind": "side", "title": p.thesis, "body": body } }),
        };
        let lines = common::write_all(zt, &[call])?;
        let structure_at = common::first_ok(&lines);
        written.insert("structure".into(), json!(structure_at));
        // Writing the structure can update the root's generated reverse links. Read the root
        // afterwards and use that same read for its document lines and the edit's raw base.
        let root = common::read_first(zt, "get_card", json!({ "at": key }))?;
        let root_body = pstr(&root, "body");
        let docs: Vec<&str> = root_body.split('\n').filter(|l| DOCUMENT.is_match(l)).collect();
        let mut index = Sb::new();
        index.line(format!("《{}》的索引：每组一行，写出它讲了什么，再链接它的锚点卡。", b.title)).blank();
        for g in &b.groups {
            let a = format!("{key}/{}", pstr(g, "n"));
            let text = match c.says.get(&a) {
                Some(t) => t.clone(),
                None => ps::pipe(prop(g, "headings")).into_iter().map(ps::s).collect::<Vec<_>>().join("；"),
            };
            index.line(format!("- 第 {} 组（{}）：{text} → [[{a}]]", pstr(g, "n"), pstr(g, "chapter")));
        }
        index.blank().line(format!("全书的论证结构见 [[{structure_at}]]。"));
        if let Some(t) = &b.term_table {
            index.line(format!("本书的术语见 [[{t}]]。"));
        }
        if !docs.is_empty() {
            index.blank().line(docs.join("\n"));
        }
        let root_edit = guarded_edit(key, &root, None, index.0.trim_end())?;
        common::write_all(zt, &[root_edit])?;
        written.insert("literature".into(), json!(key));
    }
    let last = json!({
        "ok": true, "thesis": p.thesis, "argument": c.argument.len(), "models": c.model_lines.len(), "events": c.event_lines.len(),
        "problems": c.problems, "written": written
    });
    util::print_line(&ps::json_compact(&last))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        Book {
            key: "K".into(),
            title: "书".into(),
            groups: vec![json!({ "n": 1, "chapter": "一", "headings": ["甲"] }), json!({ "n": 2, "chapter": "二", "headings": ["乙", "丙"] })],
            anchors: vec!["K/1".into(), "K/2".into()],
            known: ["K/1", "K/2", "K/1|a", "K/2|a", "K/1|b", "K/2|b", "5/1", "5/2"].iter().map(|s| s.to_string()).collect(),
            models: vec![json!({ "address": "K/1|a", "level": "concept", "title": "模型" })],
            events: vec![json!({ "address": "K/2|a", "category": "event", "book": "K" })],
            structure: None,
            term_table: None,
        }
    }

    #[test]
    fn book_facts_come_from_the_manifest_and_tree_summary() {
        let manifest = json!({ "citation_key": "K", "book_title": "书", "groups": [{ "n": 1 }, { "n": 2 }] });
        let mut tree = json!({
            "root": "K", "workspace": "agent", "zone": "literature", "complete": true, "archive_revision": 19,
            "cards": [
                { "address": "K", "type": "idea", "title": "索引" },
                { "address": "K/1", "type": "idea" },
                { "address": "K/1|a", "type": "model", "facet": null, "level": "concept", "title": "概念" },
                { "address": "K/1|a|a", "type": "model", "facet": "setting", "title": "设定" },
                { "address": "K/1|a|b", "type": "model", "model_facet": "results", "title": "结论" },
                { "address": "K/1|b", "type": "idea", "parent": "K/1", "edge": "side", "title": "术语表", "links": ["K/1", "K/2"] },
                { "address": "K/1|c", "type": "idea", "parent": "K/1", "edge": "side", "title": "旧结构", "links": ["K/2"] },
                { "address": "K/2", "type": "idea" },
                { "address": "K/2|a", "type": "event", "title": "事件二", "links": ["K/2", "Other/1"] },
                { "address": "K/10|a", "type": "event", "title": "事件十", "links": ["K/1"] },
                { "address": "K/10|b", "type": "model", "level": "formal", "title": "形式" },
                { "address": "K/10|c", "type": "idea", "title": "论证结构", "excerpt": "本卡是《书》的结构卡：按阅读顺序列出论证。" }
            ]
        });
        let facts = Book::from_tree(&manifest, &tree).unwrap();
        assert_eq!(facts.title, "书");
        assert_eq!(facts.anchors, ["K/1", "K/2"]);
        assert_eq!(facts.models.iter().map(|m| (pstr(m, "title"), pstr(m, "level"))).collect::<Vec<_>>(),
            [("形式".to_owned(), "formal".to_owned()), ("概念".to_owned(), "concept".to_owned())]);
        assert_eq!(facts.events.len(), 2);
        assert_eq!(facts.events[0]["address"], "K/10|a");
        assert_eq!(facts.events[1]["title"], "事件二");
        assert_eq!(facts.events[1]["links"], json!(["K/2", "Other/1"]));
        assert!(facts.known.contains("K/1|a|a"));
        assert!(!facts.known.contains("Other/1"));
        assert_eq!(facts.structure.unwrap()["address"], "K/10|c");
        assert_eq!(facts.term_table.as_deref(), Some("K/1|b"));

        tree["cards"].as_array_mut().unwrap().pop().unwrap();
        let legacy = Book::from_tree(&manifest, &tree).unwrap();
        assert_eq!(legacy.structure.unwrap()["address"], "K/1|c");
    }

    #[test]
    fn scoped_targets_use_exact_live_agent_addresses_and_still_refuse_topic_key_cards_and_supports() {
        let sk = json!({
            "chapters": [{ "anchor": "K/1", "says": "见 [[Other/1]]。" }, { "anchor": "K/2", "says": "见 [[6/2]]。" }],
            "argument": [
                { "anchor": "K/1", "adds": "承接 [[均衡@Other/1]]。", "key_cards": ["Other/1", "K/1|b", "6/2"] },
                { "anchor": "K/2", "adds": "第二组。", "key_cards": ["other/1", "Human/1", " "] }
            ],
            "models": [{ "address": "K/1|a", "shows": "依赖 [[Missing/3]]。", "builds_on": ["K/1|a"] }],
            "events": [{ "address": "K/2|a", "supports": ["Other/1", "6/2"] }]
        });
        let mut facts = book();
        let targets = cited_targets(&sk);
        assert_eq!(targets.iter().map(String::as_str).collect::<Vec<_>>(),
            ["6/2", "Human/1", "K/1|b", "Missing/3", "Other/1", "other/1"]);
        let external = targets.iter().filter(|a| !facts.known.contains(*a)).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(external, ["6/2", "Human/1", "Missing/3", "Other/1", "other/1"]);
        // get_cards reports Missing/3 in `missing`, with no corresponding resolved row.
        facts.add_known_targets(&[
            ("6/2".into(), json!({ "address": "6/2", "workspace": "agent" })),
            ("Human/1".into(), json!({ "address": "Human/1", "workspace": "human" })),
            ("Other/1".into(), json!({ "address": "Other/1", "workspace": "agent" })),
            ("other/1".into(), json!({ "address": "Other/1", "workspace": "agent" })),
        ]);
        assert!(!facts.known.contains("6/2"));
        assert!(facts.known.contains("Other/1"));
        let checked = check(&sk, &facts);
        for problem in [
            "K/1: key_card `[[6/2]]` is invalid or unknown",
            "K/2: key_card `[[other/1]]` is invalid or unknown",
            "K/2: key_card `[[Human/1]]` is invalid or unknown",
            "K/1|a: [[Missing/3]] does not exist",
            "K/2: [[6/2]] does not exist",
            "K/2|a: support `[[6/2]]` is invalid or unknown",
        ] {
            assert!(checked.problems.iter().any(|p| p == problem), "{problem}: {:?}", checked.problems);
        }
        assert!(!checked.problems.iter().any(|p| p.contains("Other/1")), "{:?}", checked.problems);
        assert_eq!(checked.argument[0].key, ["Other/1", "K/1|b"]);
    }

    #[test]
    fn both_existing_card_edits_carry_the_exact_raw_text() {
        let structure = json!({ "address": "K/1|c", "body": "旧结构。", "text": "# 旧结构\r\n\r\n旧结构。\r\n" });
        let root = json!({ "address": "K", "body": "原书文档：[[K/1]]", "text": "# 旧索引\n\n原书文档：[[K/1]]\n\n" });
        let structure_edit = guarded_edit("K/1|c", &structure, Some("论点"), "新结构。").unwrap();
        let root_edit = guarded_edit("K", &root, None, "新索引。\n\n原书文档：[[K/1]]").unwrap();
        assert_eq!(structure_edit, json!({ "tool": "edit_card", "arguments": {
            "at": "K/1|c", "title": "论点", "base": structure["text"], "body": "新结构。"
        } }));
        assert_eq!(root_edit, json!({ "tool": "edit_card", "arguments": {
            "at": "K", "base": root["text"], "body": "新索引。\n\n原书文档：[[K/1]]"
        } }));
        assert!(guarded_edit("K", &json!({ "address": "K", "body": "旧索引。" }), None, "新索引。").is_err());
        assert!(guarded_edit("K", &structure, None, "新索引。").is_err());
    }

    // The index line's sentences are measured with its group label and arrow link, so the writer shortens says itself.
    #[test]
    fn an_index_line_is_measured_with_its_group_label() {
        let fits = check(&json!({ "chapters": [{ "anchor": "K/1", "says": "简单模型决定企业边界。第二句可以很长很长很长很长很长很长很长很长很长很长很长。" }] }), &book());
        assert!(!fits.problems.iter().any(|p| p.contains("R2 on index line")), "{:?}", fits.problems);
        let long = check(&json!({ "chapters": [{ "anchor": "K/2", "says": "简单模型用敲竹杠扭曲、搜寻摩擦与纵向一体化的治理成本共同决定企业的边界与组织模式。" }] }), &book());
        assert!(long.problems.iter().any(|p| p.starts_with("K/2: R2 on index line")), "{:?}", long.problems);
        // A long second sentence on an index line is also caught.
        let long_second = check(&json!({ "chapters": [{ "anchor": "K/1", "says": "简单模型决定企业边界。第二句把敲竹杠扭曲、搜寻摩擦与纵向一体化的治理成本以及事后分配机制全部展开并逐一比较和检验。" }] }), &book());
        assert!(long_second.problems.iter().any(|p| p.starts_with("K/1: R2 on index line")), "{:?}", long_second.problems);
    }

    fn skeleton_for_prose_checks() -> Value {
        json!({
            "chapters": [
                {"anchor": "K/1", "says": "作者整理数据。"},
                {"anchor": "K/2", "says": "作者比较两组。"}
            ],
            "argument": [
                {"anchor": "K/1", "adds": "作者定义样本。"},
                {"anchor": "K/2", "adds": "作者解释结果。"}
            ],
            "models": [{"address": "K/1|a", "shows": "模型解释效应。"}],
            "events": [{"address": "K/2|a", "supports": ["K/1"]}]
        })
    }

    #[test]
    fn rendered_skeleton_lines_report_r4_passive_voice() {
        let mut b = book();
        let mut sk = skeleton_for_prose_checks();
        sk["chapters"][0]["says"] = json!("数据被作者整理为面板。");
        sk["argument"][1]["adds"] = json!("样本被研究者重新加权。");
        sk["models"][0]["shows"] = json!("该效应被模型解释。");

        // Event lines have fixed prose. A synthetic support renders a Term link with visible prose.
        let support = "协议被董事会批准@K/1";
        b.known.insert(support.into());
        sk["events"][0]["supports"] = json!([support]);

        let checked = check(&sk, &b);
        let missing: Vec<_> = ["K/1", "K/2", "K/1|a", "K/2|a"]
            .into_iter()
            .filter(|at| {
                !checked.problems.iter().any(|problem| {
                    problem.starts_with(&format!("{at}:")) && problem.contains("R4")
                })
            })
            .collect();
        assert!(missing.is_empty(), "missing R4 at {missing:?}: {:?}", checked.problems);
    }

    #[test]
    fn skeleton_dry_run_checks_r5_on_all_rendered_lines() {
        let mut b = book();
        let mut sk = skeleton_for_prose_checks();
        let clean = check(&sk, &b);
        assert!(clean.problems.is_empty(), "{:?}", clean.problems);

        sk["chapters"][0]["says"] = json!("作者对数据加以整理。");
        sk["argument"][1]["adds"] = json!("作者对结果作出解释。");
        sk["models"][0]["shows"] = json!("模型对效应加以说明。");
        // Event prose is fixed. A synthetic support supplies the displayed Link label.
        let support = "董事会作出决定@K/1";
        b.known.insert(support.into());
        sk["events"][0]["supports"] = json!([support]);

        let checked = check(&sk, &b);
        for prefix in [
            "K/1: R5 on index line ",
            "K/2: R5 on argument line ",
            "K/1|a: R5 on model line ",
            "K/2|a: R5 on event line ",
        ] {
            assert!(checked.problems.iter().any(|problem| problem.starts_with(prefix)),
                "{prefix}: {:?}", checked.problems);
        }
    }

    #[test]
    fn skeleton_r4_exempts_fixed_nouns_and_parties() {
        let b = book();
        let mut sk = skeleton_for_prose_checks();
        for exempt in [
            "模型以收入为被解释变量。",
            "被积函数在闭区间上连续。",
            "被收购方接受报价。",
            "被投资方签署协议。",
        ] {
            sk["models"][0]["shows"] = json!(exempt);
            let checked = check(&sk, &b);
            assert!(
                !checked.problems.iter().any(|p| p.contains("R4")),
                "{exempt}: {:?}",
                checked.problems
            );
        }

        sk["models"][0]["shows"] = json!("被投资方的协议被董事会批准。");
        let checked = check(&sk, &b);
        assert!(checked.problems.iter().any(|p| p.contains("R4")), "{:?}", checked.problems);
    }

    #[test]
    fn skeleton_r4_ignores_passives_inside_link_targets_and_inline_math() {
        let mut b = book();
        let mut sk = skeleton_for_prose_checks();
        let passive = "数据被作者整理为面板";
        let target = format!("{passive}/1");
        b.known.insert(target.clone());
        for hidden in [
            format!("详见 [[{target}]]。"),
            format!("详见 [[面板数据@{target}]]。"),
            format!(r"作者用 $\text{{{passive}}}$ 表示转换。"),
        ] {
            sk["chapters"][0]["says"] = json!(hidden);
            let checked = check(&sk, &b);
            assert!(checked.problems.is_empty(), "{hidden}: {:?}", checked.problems);
        }

        sk["chapters"][0]["says"] = json!(format!("{passive}。"));
        let checked = check(&sk, &b);
        assert!(checked.problems.iter().any(|p| p.contains("R4")), "{:?}", checked.problems);
    }

    #[test]
    fn skeleton_json_is_checked_for_completeness_r2_and_valid_links() {
        let clean = json!({
            "chapters": [{ "anchor": "K/1", "says": "第一组。" }, { "anchor": "K/2", "says": "第二组。" }],
            "argument": [{ "anchor": "K/2", "adds": "其次[[均衡@K/1|b]]。", "key_cards": ["K/2|b"] }, { "anchor": "K/1", "adds": "首先。", "key_cards": ["K/1|b"] }],
            "models": [{ "address": "K/1|a", "shows": "说明企业边界由剩余控制权决定。", "built_on_by": ["K/1|a"] }],
            "events": [{ "address": "k/2|a", "supports": [] }]
        });
        let ok_res = check(&clean, &book());
        assert!(ok_res.problems.is_empty(), "{:?}", ok_res.problems);
        assert_eq!(ok_res.model_lines, ["- [[K/1|a]]（概念模型）：说明企业边界由剩余控制权决定。 依赖它的模型：[[K/1|a]]。"]);
        assert_eq!(ok_res.event_lines, ["- [[k/2|a]]：例示 本书的论证 的观点。"]);
        let body = structure_body("标记", "K", &ok_res).unwrap();
        let nl = ps::NL;
        assert!(body.starts_with(&format!("标记{nl}{nl}## 论证{nl}{nl}- [[K/1]]：首先。 关键卡片：[[K/1|b]]。{nl}- [[K/2]]：其次[[均衡@K/1|b]]。 关键卡片：[[K/2|b]]。{nl}{nl}## 模型")));
        assert!(body.ends_with(&format!("{nl}{nl}来源：[[K]]")));

        // Invalid key_cards, topic links, duplicate/missing rows, and R2 length faults all fail validation.
        let dirty = json!({
            "chapters": [{ "anchor": "K/1", "says": "第一组。" }, { "anchor": "K/1", "says": "重复。" }, { "anchor": "K/9", "says": "不是锚点。" }],
            "argument": [{ "anchor": "K/1", "adds": "首先。", "key_cards": ["5/1", "99/9"] }, { "anchor": "X/1", "adds": "x" }],
            "models": [{ "address": "K/1|a", "shows": "这个模型详细分析了不完全契约下的专用性投资、事后谈判摩擦以及纵向一体化对剩余控制权分配的综合影响。", "built_on_by": ["K/9|z"] }],
            "events": [{ "address": "k/2|a", "supports": ["5/2"] }],
            "topics": [{ "root": "5/0", "body": "依赖 [[5/1]]。" }]
        });
        let c = check(&dirty, &book());
        assert!(c.problems.iter().any(|p| p == "chapters: `K/9` is no anchor"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p == "chapters: duplicate anchor `K/1`"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p == "chapters: missing anchor `K/2`"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p == "K/1: key_card `[[5/1]]` is invalid or unknown"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p == "K/1: key_card `[[99/9]]` is invalid or unknown"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p == "argument: missing anchor `K/2`"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p.starts_with("K/1|a: R2 on model line")), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p.contains("model reference `K/9|z`")), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p == "k/2|a: support `[[5/2]]` is invalid or unknown"), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p.starts_with("topics:")), "{:?}", c.problems);
        assert_eq!(self_check("D:\\s", "D:\\s\\skeleton"), "SELF-CHECK: `zt-digest skeleton -Step apply -Staging \"D:\\s\" -Work \"D:\\s\\skeleton\"`（不要加 -Apply）");
    }
}
