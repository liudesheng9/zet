//! `zt-digest cited-cards`: the Cited Cards of a digest (#220, docs/cited-literature-cards-proposal.md).
//! Every row of the book's Cited list gets one Cited Card. DeepSeek writes each work's content as
//! JSON after it reviews how the work is used in the WHOLE source (the digest's notes often leave
//! citations out); the tool renders, checks and publishes the Cards as the list's immediate Side
//! successors in row order.
//!
//!   zt-digest cited-cards -Step plan|jobs|precheck|check|apply -Staging <folder> [-PerJob 12]
//!                         [-Tokens <job:token,...>] [-Draft <file>] [-Token <n>] [-Apply]
//!
//!   plan      groups the list's rows into writer jobs (-PerJob, 1–12), freezes cited-cards\plan.json
//!             and writes each job's file; in a prepared run it registers `citedcards/tNNN@<rev>`
//!             and `citedcards/book@<rev>`. Writes no Card. Prints {"ok","jobs","revision","rows"}.
//!   jobs      lists the writer jobs (only those -Tokens names, when given). Prints {"ok","jobs":[…]}.
//!   precheck  renders one draft (-Draft) and checks it: C3 (every location is a source line that
//!             names the work; a work with no location takes only 背景) and the zt-check rules of a
//!             Cited Card, R6 included. One fault per line, then `faults: N`.
//!   check     the readiness of every row (cited-cards\check\readiness.json). Prints {"ok","ready","not_ready"}.
//!   apply     with -Apply publishes the ready prefix of rows in order, updates a changed Card, fills
//!             the list's `引用处` and `关系` cells, and writes cited-cards\report.json. Prints
//!             {"ok","rows","committed","complete"}.

use crate::args::Args;
use crate::cited::{self, leading_bracket_ref, numbered_reference_spans};
use crate::organize::common::{self, pstr};
use crate::ps;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

const INSTRUCTION: &str = "dsh-cited-card-instructions.zh.md";
const PROMPT: &str = "按以上说明，先读各条的候选窗口。只有候选为空、被截断或有歧义时，才检索全书原文中的该条文献。再写出 JSON 文件并运行自查。最后只回复一行 JSON。";
/// The prompt of a later message of a writer conversation (`then`).
const NEXT_PROMPT: &str = "继续：按第一条消息的说明处理本条任务文件里的文献，先读各条的候选窗口。只有候选为空、被截断或有歧义时，才检索全书原文中的该条文献。再写出本条指定的 JSON 文件并运行它的自查。最后只回复一行 JSON。";
/// Works of one job, and one job is one message of a writer conversation. The owner's order of 2026-11-08
/// (docs/digest-job-messages-proposal.md): 12 works a message, 4 messages a conversation, so one DeepSeek
/// subagent writes 48 works (6 a message cost 17% more a work than one message of 12; 12 cost 4% more).
const DEFAULT_PER_JOB: usize = 12;
/// The writer jobs one conversation holds, one message each.
const MESSAGES_PER_CONVERSATION: usize = 4;
/// The most locations one Cited Card lists.
const MAX_LOCATIONS: usize = 12;
const MAX_EXCERPTS: usize = 6;
const MAX_EXCERPT_CHARS: usize = 560;
const MAX_ADJACENT_CHARS: usize = 112;
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"[。！？!?]+[”’"'」』）)]*|[.]+[”’"'」』）)]*(?:\s+|$)"#).unwrap()
});
const RELATIONS: &[&str] = zt_check::cited::RELATIONS;

struct Params {
    step: String,
    staging: String,
    per_job: usize,
    tokens: String,
    draft: String,
    token: String,
    apply: bool,
}

/// What every step reads: the book, its source lines and their headings, the Cited plan.
struct Book {
    key: String,
    title: String,
    source_path: String,
    lines: Vec<(usize, String, bool)>,
    headings: Vec<(Option<String>, Option<String>)>,
    math: Vec<Vec<Range<usize>>>,
    max_ref: u16,
    cited: Value,
    work: String,
    /// The section anchors that exist in the box, when apply has checked them: a reorganized tree moves its
    /// section Cards, and the manifest's anchors then name Cards that are gone (acemoglu2007equilibrium/10,
    /// live backfill 2026-11-07). `None` keeps every anchor (plan and precheck write no Card).
    live: std::cell::RefCell<Option<std::collections::HashSet<String>>>,
}

pub fn cli(argv: &[String]) -> Result<i32> {
    let names = ["Step", "Staging", "PerJob", "Tokens", "Draft", "Token"];
    let a = Args::parse(&util::bind_positional(argv, &names)?, &names, &["Apply"])?;
    let per_job = a.int_or("PerJob", DEFAULT_PER_JOB as i64)?;
    if !(1..=12).contains(&per_job) {
        bail!("-PerJob is 1 to 12");
    }
    let p = Params {
        step: a.choice("Step", &["plan", "jobs", "precheck", "check", "apply"])?,
        staging: common::mandatory(&a, "Staging")?,
        per_job: per_job as usize,
        tokens: a.str("Tokens"),
        draft: a.str("Draft"),
        token: a.str("Token"),
        apply: a.flag("Apply"),
    };
    let book = read_book(&p.staging)?;
    match p.step.as_str() {
        "jobs" => jobs_step(&p, &book),
        "precheck" => {
            let mut zt = crate::zt::start()?;
            precheck_step(&p, &book, &mut zt)
        }
        "check" => {
            let mut zt = crate::zt::start()?;
            check_step(&book, &mut zt)
        }
        step => {
            let mut zt = crate::zt::start()?;
            if step == "plan" || p.apply {
                if let Some(refusal) = crate::lockcheck::preflight_strict(&mut zt, "cited-cards", step, &book.key)? {
                    return crate::lockcheck::stop("cited-cards", &refusal);
                }
            }
            if step == "plan" { plan_step(&p, &book, &mut zt) } else { apply_step(&p, &book, &mut zt) }
        }
    }
}

fn read_book(staging: &str) -> Result<Book> {
    let manifest = common::manifest(staging)?;
    let key = pstr(&manifest, "citation_key");
    let mut cited = util::read_json(ps::join(&ps::join(staging, "cited"), "plan.json"))
        .context("no Cited plan; run `zt-digest cited -Step plan` first")?;
    // The Cited apply's merged rows carry what the normalize jobs split; they replace the plan's rows.
    if let Ok(merged) = util::read_json(ps::join(&ps::join(staging, "cited"), "merged.json")) {
        if merged["plan_hash"] == cited["plan_hash"] && merged["rows"].is_array() {
            cited["rows"] = merged["rows"].clone();
        }
    }
    // The file the Cited plan read (its -Source, or the manifest's source): the line numbers are its.
    let source_path = match pstr(&cited, "source") {
        frozen if !frozen.is_empty() => frozen,
        _ => pstr(&manifest, "source"),
    };
    let source = if cited["source_sha256"].is_string() {
        cited::checked_source(&cited, &manifest)?
    } else {
        let bytes = std::fs::read(&source_path).with_context(|| format!("failed to read the source {source_path}"))?;
        String::from_utf8_lossy(&bytes).trim_start_matches('\u{FEFF}').to_string()
    };
    let lines = cited::reference_lines(&source, &pstr(&cited, "heading"));
    let headings = cited::line_headings(&lines, &manifest["groups"]);
    let math = cited::source_math_ranges(&source);
    let max_ref = cited["rows"].as_array().into_iter().flatten()
        .filter_map(|row| cited::reference_number(&pstr(row, "entry"), &pstr(row, "raw"))?.parse().ok())
        .max().unwrap_or(999);
    let work = ps::join(staging, "cited-cards");
    std::fs::create_dir_all(ps::join(&work, "drafts"))?;
    Ok(Book { key, title: pstr(&manifest, "book_title"), source_path, lines, headings, math, max_ref,
        cited, work, live: std::cell::RefCell::new(None) })
}

fn plan_path(book: &Book) -> String {
    ps::join(&book.work, "plan.json")
}

fn draft_path(book: &Book, job: &str) -> String {
    ps::join(&ps::join(&book.work, "drafts"), &format!("{job}.json"))
}

fn read_plan(book: &Book) -> Result<Value> {
    let plan = util::read_json(plan_path(book)).context("no Cited Card plan; run -Step plan first")?;
    if plan["kind"] != "cited_cards_plan" {
        bail!("cited-cards\\plan.json is not a Cited Card plan");
    }
    Ok(plan)
}

/// The Cited plan's row `n`.
fn cited_row(book: &Book, n: u64) -> Option<&Value> {
    book.cited["rows"].as_array().and_then(|rows| rows.iter().find(|row| row["row"].as_u64() == Some(n)))
}

fn occurrence_lines(discovery: &Value) -> Vec<u64> {
    let mut lines: Vec<_> = discovery["candidates"].as_array().into_iter().flatten()
        .filter_map(|hit| hit["line"].as_u64().filter(|&line| line > 0))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}

/// The book's Term list body (for R6 and the writer's spellings), if it has one.
fn term_body(zt: &mut Zt, key: &str) -> Option<String> {
    let reply = zt.request("get_terms", json!({ "at": key })).ok()?;
    if reply["result"]["isError"] == true {
        return None;
    }
    let terms = zt_check::mcp::reply_json(&reply).ok()?;
    let list = terms["list"].as_str()?;
    zt.call("get_card", json!({ "at": list })).ok().map(|card| pstr(&card, "body"))
}

// --- plan ----------------------------------------------------------------------------------------

fn plan_step(p: &Params, book: &Book, zt: &mut Zt) -> Result<i32> {
    let list = cited::existing_list(zt, &book.key)?
        .context("the book has no Cited list; run the cited stage first")?;
    let rows: Vec<Value> = list["rows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|row| {
            let n = row["row"].as_u64().unwrap_or(0);
            let planned = cited_row(book, n).cloned().unwrap_or(Value::Null);
            json!({
                "row": n,
                "entry": row["entry"],
                "id": planned["id"],
                "surname": planned["surname"],
                "year": planned["year"],
                "title": planned["title"],
                "box": planned["box"],
                "occurrence_lines": occurrence_lines(&planned),
            })
        })
        .collect();
    if rows.is_empty() {
        bail!("the Cited list has no row");
    }
    let list_address = pstr(&list, "list");
    let terms = term_body(zt, &book.key);
    // Row identity and occurrence lines both bind the jobs. When either changes, carry only drafts and
    // live Cards whose work and occurrence evidence are still current.
    let same = util::read_json(plan_path(book))
        .ok()
        .is_some_and(|old| pstr(&old, "list") == list_address && old["rows"].as_array().map(Vec::as_slice) == Some(rows.as_slice()));
    let (jobs, carried) = if same {
        let old = util::read_json(plan_path(book))?;
        (job_list(p, book, &rows, &list_address), old["carried"].as_array().cloned().unwrap_or_default())
    } else {
        carry(p, book, zt, &list, &rows, terms.as_deref())?
    };
    let plan_hash = crate::canon::hash_value(&json!({ "list": list_address, "rows": rows, "jobs": jobs }));
    let old = util::read_json(plan_path(book)).ok();
    let revision = match &old {
        Some(old) if old["plan_hash"] == json!(plan_hash) => old["revision"].as_i64().unwrap_or(1),
        Some(old) => old["revision"].as_i64().unwrap_or(0) + 1,
        None => 1,
    };
    let plan = json!({
        "schema_version": 1,
        "kind": "cited_cards_plan",
        "book": book.key,
        "list": list_address,
        "revision": revision,
        "plan_hash": plan_hash,
        "per_job": p.per_job,
        "jobs": jobs,
        "carried": carried,
        "rows": rows,
    });
    util::write_atomic(plan_path(book), &ps::json_pretty(&plan))?;

    let doc = util::read_text(ps::join(&common::scripts_dir(), INSTRUCTION))?.replace("{{KEY}}", &book.key);
    util::write_atomic(ps::join(&book.work, INSTRUCTION), &doc)?;
    std::fs::create_dir_all(ps::join(&book.work, "jobs"))?;
    for job in &jobs {
        let id = pstr(job, "id");
        util::write_atomic(
            ps::join(&ps::join(&book.work, "jobs"), &format!("{id}.md")),
            &job_file(p, book, &plan, job, terms.as_deref(), false),
        )?;
        util::write_atomic(next_file(book, &id), &job_file(p, book, &plan, job, terms.as_deref(), true))?;
    }
    if std::path::Path::new(&ps::join(&p.staging, "ledger.sqlite3")).is_file() {
        let prepared = crate::ledger::Prepared::read(&p.staging, zt)?;
        crate::ledger::cited_cards_register(&prepared, &plan)?;
    }
    util::print_line(&util::compact(&json!({ "ok": true, "jobs": jobs.len(), "carried": carried.len(), "revision": revision, "rows": rows.len() })))?;
    Ok(0)
}

/// A published Cited Card read back into its draft item (the inverse of [`render`]): its entry and the item,
/// or `None` when the body is not a rendered Cited Card.
fn parse_card(title: &str, body: &str) -> Option<(String, Value)> {
    let entry = body.lines().find_map(|l| l.strip_prefix("文献："))?.trim().to_string();
    let relations: Vec<String> = body
        .lines()
        .find_map(|l| l.strip_prefix("关系："))
        .map(|r| r.split('、').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    let section = |name: &str| -> Option<String> {
        let start = body.find(&format!("## {name}\n"))? + name.len() + 4;
        let rest = &body[start..];
        let end = ["\n## ", "\n本库中的这篇文献：", "\n来源：[["].iter().filter_map(|m| rest.find(m)).min().unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    };
    let why = section("为什么引用")?;
    let role = section("在本书研究中的作用")?;
    let relationship = section("本书与该文献的关系")?;
    static LOCATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- .*?（第 (\d+) 行）：(.*?)(?: 另见 \[\[([^\]]+)\]\])?$").unwrap());
    let locations: Vec<Value> = section("引用处")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| LOCATION.captures(l.trim()))
        .map(|c| {
            let mut l = json!({ "line": c[1].parse::<u64>().unwrap_or(0), "use": c[2].trim() });
            if let Some(see) = c.get(3) {
                l["see"] = json!(see.as_str());
            }
            l
        })
        .collect();
    let short = title.split_once('：').map(|(_, s)| s.trim().to_string())?;
    Some((entry, json!({ "short_title": short, "why": why, "role": role, "relationship": relationship, "relations": relations, "locations": locations })))
}

/// A changed list: move the old drafts aside, read the live Cited Cards back, and carry each one whose entry
/// the new list holds (same letters and digits) and whose item passes the checks against its new row. Carried
/// rows fill their own jobs, whose drafts are written now; the other rows go to writer jobs after them.
/// Returns the jobs and the carried job ids.
fn carry(p: &Params, book: &Book, zt: &mut Zt, list: &Value, rows: &[Value], terms: Option<&str>) -> Result<(Vec<Value>, Vec<Value>)> {
    let drafts = ps::join(&book.work, "drafts");
    // The drafts of the previous plan are carried too, by the entry of the row they were written for: a list
    // read again after its writers ran (morony2005iraq, 2026-11-07: authors filled in, 1,549 drafts ready)
    // keeps that work. They come before the live Cards, being newer.
    let mut old: HashMap<String, Value> = HashMap::new();
    let mut previous_occurrences: HashMap<String, Value> = HashMap::new();
    if let Ok(previous) = util::read_json(plan_path(book)) {
        let entry_of: HashMap<u64, String> = previous["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r["row"].as_u64().map(|n| (n, pstr(r, "entry"))))
            .collect();
        for row in previous["rows"].as_array().into_iter().flatten() {
            previous_occurrences.insert(cited::fold(&pstr(row, "entry")), row["occurrence_lines"].clone());
        }
        for job in previous["jobs"].as_array().into_iter().flatten() {
            for item in read_items(&draft_path(book, &pstr(job, "id"))) {
                if let Some(entry) = item["row"].as_u64().and_then(|n| entry_of.get(&n)) {
                    old.entry(cited::fold(entry)).or_insert(item);
                }
            }
        }
    }
    if std::path::Path::new(&drafts).is_dir() && std::fs::read_dir(&drafts)?.next().is_some() {
        let mut n = 1;
        while std::path::Path::new(&ps::join(&book.work, &format!("drafts-old-{n}"))).exists() {
            n += 1;
        }
        std::fs::rename(&drafts, ps::join(&book.work, &format!("drafts-old-{n}")))?;
    }
    std::fs::create_dir_all(&drafts)?;
    let addresses: Vec<String> = list["cards"].as_array().into_iter().flatten().map(|c| pstr(c, "address")).collect();
    for chunk in addresses.chunks(100) {
        let reply = zt.call("get_cards", json!({ "addresses": chunk }))?;
        for card in reply["cards"].as_array().into_iter().flatten() {
            if let Some((entry, item)) = parse_card(&pstr(card, "title"), &pstr(card, "body")) {
                old.entry(cited::fold(&entry)).or_insert(item);
            }
        }
    }
    let provisional = json!({ "rows": rows });
    let mut carried_items: Vec<Value> = Vec::new();
    let mut open: Vec<Value> = Vec::new();
    for row in rows {
        let entry = cited::fold(&pstr(row, "entry"));
        if previous_occurrences.get(&entry).is_some_and(|lines| {
            lines.as_array().map(Vec::as_slice).unwrap_or_default()
                != row["occurrence_lines"].as_array().map(Vec::as_slice).unwrap_or_default()
        }) {
            open.push(row.clone());
            continue;
        }
        let mut item = old.remove(&entry).unwrap_or(Value::Null);
        if item.is_object() {
            item["row"] = row["row"].clone();
            if item_faults(book, &provisional, &item, terms).iter().all(|(_, blocking)| !blocking) {
                carried_items.push(item);
                continue;
            }
        }
        open.push(row.clone());
    }
    let mut jobs = Vec::new();
    let mut carried = Vec::new();
    for chunk in carried_items.chunks(p.per_job) {
        let id = format!("t{:03}", jobs.len() + 1);
        util::write_atomic(draft_path(book, &id), &ps::json_pretty(&json!(chunk)))?;
        jobs.push(json!({ "id": id, "rows": chunk.iter().map(|i| i["row"].clone()).collect::<Vec<_>>() }));
        carried.push(json!(id));
    }
    for chunk in open.chunks(p.per_job) {
        let id = format!("t{:03}", jobs.len() + 1);
        jobs.push(json!({ "id": id, "rows": chunk.iter().map(|r| r["row"].clone()).collect::<Vec<_>>() }));
    }
    Ok((jobs, carried))
}

/// The writer jobs of a plan. The same list at the same size keeps its jobs. At a new size a job with a
/// draft on disk keeps its rows (morony2005iraq, 2026-11-06: the size doubled at job 145 of 396), and the
/// other rows are grouped at the new size under ids no job used, so no written draft is lost.
fn job_list(p: &Params, book: &Book, rows: &[Value], list_address: &str) -> Vec<Value> {
    let group = |rows: &[Value], first: usize| -> Vec<Value> {
        rows.chunks(p.per_job)
            .enumerate()
            .map(|(n, chunk)| json!({ "id": format!("t{:03}", first + n), "rows": chunk.iter().map(|r| r["row"].clone()).collect::<Vec<_>>() }))
            .collect()
    };
    let old = util::read_json(plan_path(book)).ok().filter(|old| pstr(old, "list") == list_address && old["rows"].as_array().map(Vec::as_slice) == Some(rows));
    let Some(old) = old else { return group(rows, 1) };
    let old_jobs = old["jobs"].as_array().cloned().unwrap_or_default();
    if old["per_job"].as_u64() == Some(p.per_job as u64) {
        return old_jobs;
    }
    let (written, open): (Vec<Value>, Vec<Value>) = old_jobs.iter().cloned().partition(|job| std::path::Path::new(&draft_path(book, &pstr(job, "id"))).is_file());
    let number = |job: &Value| pstr(job, "id").trim_start_matches('t').parse::<usize>().unwrap_or(0);
    let last = old_jobs.iter().map(number).max().unwrap_or(0);
    let open_rows: std::collections::HashSet<u64> = open.iter().flat_map(|job| job["rows"].as_array().cloned().unwrap_or_default()).filter_map(|n| n.as_u64()).collect();
    let rest: Vec<Value> = rows.iter().filter(|row| row["row"].as_u64().is_some_and(|n| open_rows.contains(&n))).cloned().collect();
    written.into_iter().chain(group(&rest, last + 1)).collect()
}

/// The follow-up text of a writer job: the job as a later message of a conversation.
fn next_file(book: &Book, id: &str) -> String {
    ps::join(&ps::join(&book.work, "jobs"), &format!("{id}.next.md"))
}

fn reference_number(book: &Book, row: &Value) -> Option<String> {
    leading_bracket_ref(&pstr(row, "entry")).or_else(|| {
        let frozen = cited_row(book, row["row"].as_u64()?)?;
        cited::reference_number(&pstr(frozen, "entry"), &pstr(frozen, "raw"))
    })
}

fn citation_spans(line: &str, find: impl Fn(&str) -> Option<Range<usize>>) -> Vec<Range<usize>> {
    let mut offset = 0;
    let mut spans = Vec::new();
    while let Some(span) = find(&line[offset..]) {
        spans.push(offset + span.start..offset + span.end);
        offset += span.end;
    }
    spans
}

struct CitationWindow {
    span: Range<usize>,
    anchor: Range<usize>,
    clipped_left: bool,
    clipped_right: bool,
    ambiguous: bool,
}

fn citation_windows(
    line: &str, reference: Option<&str>, surname: &[String], year: &str, max_ref: u16, math: &[Range<usize>],
) -> Vec<CitationWindow> {
    static EXPLANATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:however\b|because\b|thus\b|therefore\b|in particular\b|that is\b|this (?:means|implies)\b|但|因此|也就是说|具体而言|这是因为)").unwrap()
    });
    static PAGE_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*[)）]?\s*[,，]?\s*(?:pp?\.\s*\d+(?:\s*[-–—]\s*\d+)?|第\s*\d+\s*页)[)）]?").unwrap()
    });
    let cuts: Vec<_> = SENTENCE_END.find_iter(line).filter(|boundary| {
        let token = line[..boundary.start()].split_whitespace().next_back().unwrap_or_default();
        !boundary.as_str().starts_with('.') || !(matches!(token, "al" | "e.g" | "i.e" | "p" | "pp" | "cf" | "Fig" | "No")
            || token.eq_ignore_ascii_case("ref") || token.eq_ignore_ascii_case("refs")
            || (token.len() == 1 && token.as_bytes()[0].is_ascii_uppercase()))
    }).map(|boundary| boundary.end()).collect();
    let mut anchors: Vec<_> = reference.map_or_else(Vec::new, |num| numbered_reference_spans(line, num, max_ref, math))
        .into_iter().map(|span| (span, false)).collect();
    let names = citation_spans(line, |tail| cited::surname_span(tail, surname, None));
    let dates = citation_spans(line, |tail| cited::cited_year_span(tail, year));
    let mut matched = HashSet::new();
    for date in dates {
        if anchors.iter().any(|(anchor, _)| anchor.start <= date.start && date.end <= anchor.end) {
            continue;
        }
        let next = names.partition_point(|name| name.start < date.start);
        let nearest = next.checked_sub(1).into_iter().chain([next]).filter_map(|index| Some((index, names.get(index)?)))
            .filter(|(_, name)| name.start.abs_diff(date.start) <= 160
                && cuts.partition_point(|&cut| cut <= name.start) == cuts.partition_point(|&cut| cut <= date.start))
            .min_by_key(|(_, name)| name.start.abs_diff(date.start));
        if let Some((index, name)) = nearest {
            matched.insert(index);
            anchors.push((name.start.min(date.start)..name.end.max(date.end), false));
        } else if names.is_empty() {
            anchors.push((date, true));
        }
    }
    for (index, name) in names.into_iter().enumerate() {
        if !matched.contains(&index) && !anchors.iter().any(|(anchor, _)| {
            cuts.partition_point(|&cut| cut <= anchor.start) == cuts.partition_point(|&cut| cut <= name.start)
        }) {
            anchors.push((name, true));
        }
    }
    anchors.sort_by_key(|(span, _)| (span.start, span.end));
    let mut windows: Vec<CitationWindow> = Vec::new();
    for (mut anchor, ambiguous) in anchors {
        if let Some(page) = PAGE_QUALIFIER.find(&line[anchor.end..]) {
            anchor.end += page.end();
        }
        let first = cuts.partition_point(|&cut| cut <= anchor.start);
        let last = cuts.partition_point(|&cut| cut < anchor.end);
        let start = first.checked_sub(1).map_or(0, |index| cuts[index]);
        let sentence_end = cuts.get(last).copied().unwrap_or(line.len());
        let mut end = sentence_end;
        let adjacent_end = cuts.get(last + 1).copied().unwrap_or(line.len());
        let adjacent = &line[end..adjacent_end];
        if adjacent.chars().take(MAX_ADJACENT_CHARS + 1).count() <= MAX_ADJACENT_CHARS
            && EXPLANATION.is_match(adjacent.trim_start())
            && line[start..adjacent_end].chars().take(MAX_EXCERPT_CHARS + 1).count() <= MAX_EXCERPT_CHARS
        {
            end = adjacent_end;
        }
        let mut span = start..end;
        let sentence = &line[span.clone()];
        if sentence.chars().take(MAX_EXCERPT_CHARS + 1).count() > MAX_EXCERPT_CHARS {
            span = clip_window(line, span, &anchor);
        }
        let mut window = CitationWindow {
            clipped_left: span.start > start, clipped_right: span.end < sentence_end, span, anchor, ambiguous,
        };
        if let Some(previous) = windows.last_mut() && window.span.start < previous.span.end {
            let union = previous.span.start.min(window.span.start)..window.span.end.max(previous.span.end);
            let left = if window.span.start < previous.span.start { window.clipped_left } else { previous.clipped_left };
            let right = if window.span.end > previous.span.end { window.clipped_right } else { previous.clipped_right };
            let cap = MAX_EXCERPT_CHARS - usize::from(left) - usize::from(right);
            if line[union.clone()].chars().take(cap + 1).count() <= cap {
                previous.clipped_left = left;
                previous.clipped_right = right;
                previous.span = union;
                previous.anchor.end = previous.anchor.end.max(window.anchor.end);
                previous.ambiguous |= window.ambiguous;
                continue;
            }
            // Keep both occurrences when their full union would exceed the cap.
            let split = window.span.start.max(previous.anchor.end).min(previous.span.end);
            if split <= window.anchor.start {
                previous.span.end = split;
                previous.clipped_right = true;
                window.span.start = split;
                window.clipped_left = true;
            } else {
                previous.ambiguous |= window.ambiguous;
                continue;
            }
        }
        windows.push(window);
    }
    windows
}

fn clip_window(line: &str, sentence: Range<usize>, anchor: &Range<usize>) -> Range<usize> {
    let width = MAX_EXCERPT_CHARS - 2;
    let cite = &line[anchor.clone()];
    let left = &line[sentence.start..anchor.start];
    let right = &line[anchor.end..sentence.end];
    let padding = width - cite.chars().take(width).count();
    let before = left.chars().rev().take(padding).count();
    let after = right.chars().take(padding).count();
    let retain_left = before.min((padding / 2).max(padding.saturating_sub(after)));
    let mut start = retain_left.checked_sub(1).and_then(|offset| left.char_indices().rev().nth(offset))
        .map_or(anchor.start, |(i, _)| sentence.start + i);
    let mut end = if padding == 0 {
        cite.char_indices().nth(width).map_or(anchor.end, |(i, _)| anchor.start + i)
    } else {
        right.char_indices().nth(padding - retain_left).map_or(sentence.end, |(i, _)| anchor.end + i)
    };
    if start > sentence.start && let Some((offset, space)) = line[start..anchor.start].char_indices().take(24).find(|(_, c)| c.is_whitespace()) {
        start += offset + space.len_utf8();
    }
    if end < sentence.end && end >= anchor.end
        && let Some((offset, _)) = line[anchor.end..end].char_indices().rev().take(24).find(|(_, c)| c.is_whitespace())
    {
        end = anchor.end + offset;
    }
    start..end
}

/// Render at most six ranked excerpts, pairing adjacent English and Chinese hits in each slot.
fn write_candidate_windows(text: &mut String, book: &Book, row: &Value, discovery: &Value) {
    let candidates = discovery["candidates"].as_array().map(Vec::as_slice).unwrap_or_default();
    let is_weak = |hit: &Value| matches!(hit["match"].as_str(), Some("surname" | "weak" | "year_mismatch"));
    let mut missing_line = false;
    let mut unreadable = Vec::new();
    // Discovery ranks lines. Read each once, then deduplicate the resulting spans within it.
    let mut seen = HashSet::new();
    let hits: Vec<_> = candidates.iter()
        .filter_map(|hit| {
            let supplied = hit["line"].as_u64().and_then(|n| usize::try_from(n).ok());
            let number = supplied
                .filter(|&n| n > 0 && n <= book.lines.len());
            missing_line |= number.is_none();
            if number.is_none() && let Some(line) = supplied {
                unreadable.push(format!("`{}:{line}`", book.source_path));
            }
            number.filter(|&n| !book.lines[n - 1].2 && seen.insert(n))
                .map(|n| (n, is_weak(hit), hit["observed_year"].as_str(), hit["matched_year"].as_str()))
        })
        .collect();
    let year = pstr(row, "year");
    let reference = reference_number(book, row);
    let surname = cited::surname_tokens(&pstr(row, "surname"));
    let unparseable = discovery["parsed"] == false || row["parsed"] == false || surname.is_empty();
    let truncated = discovery["truncated"] == true || candidates.len() >= cited::MAX_CANDIDATES || missing_line;
    let ambiguous = discovery["ambiguous"] == true
        || candidates.iter().any(is_weak)
        || (!year.is_empty() && hits.iter().any(|&(n, _, _, matched)| {
            let line = &book.lines[n - 1].1;
            !cited::cites_year(line, matched.unwrap_or(&year))
                && !reference.as_deref().is_some_and(|num| {
                    !numbered_reference_spans(line, num, book.max_ref, &book.math[n - 1]).is_empty()
                })
        }));
    if unparseable {
        text.push_str(&format!("[unresolved] 本条文献的作者姓氏缺失或无法解析。请在 `{}` 用题名或编号补查。\n", book.source_path));
    }
    if truncated {
        text.push_str(&format!("[clipped] 候选行已截断或部分行号无法读取。请在全书原文 `{}` 中补查本条文献。\n", book.source_path));
        if !unreadable.is_empty() {
            text.push_str(&format!("[unresolved] 无法读取的候选位置 {}。\n", unreadable.join("、")));
        }
    }
    if ambiguous {
        text.push_str(&format!("[ambiguous] 候选行有歧义。请在全书原文 `{}` 中核实本条文献的指代。\n", book.source_path));
    }
    if hits.is_empty() {
        if !unparseable && !truncated && !ambiguous {
            if year.is_empty() && reference.is_none() {
                text.push_str(&format!("[unresolved] 本条文献缺少年份，也没有找到候选行。请在 `{}` 用题名或作者补查。\n", book.source_path));
            } else {
                text.push_str(&format!("[unresolved] 没有找到候选行。请在全书原文 `{}` 中检索本条文献。\n", book.source_path));
            }
        }
        text.push('\n');
        return;
    }

    let observed_years: HashMap<_, _> = hits.iter().filter_map(|&(number, weak, observed, _)| {
        let observed = observed.or_else(|| {
            weak.then(|| cited::near_citation_year(&book.lines[number - 1].1, &surname, &year)).flatten()
        })?;
        Some((number, observed))
    }).collect();
    let mut disagreements = BTreeMap::<&str, Vec<String>>::new();
    for &(number, _, _, _) in &hits {
        if let Some(&observed) = observed_years.get(&number) {
            disagreements.entry(observed).or_default().push(number.to_string());
        }
    }
    for (observed, lines) in disagreements {
        text.push_str(&format!("第 {} 行的年份或后缀与书目不符（书目 {year}，原文 {observed}）。\n", lines.join("、")));
    }

    let tiers: HashMap<_, _> = hits.iter().map(|&(number, weak, _, _)| (number, weak)).collect();
    let windows: HashMap<_, _> = hits.iter().map(|&(number, weak, _, matched)| {
        let date = observed_years.get(&number).copied().or(matched).unwrap_or(if weak { "" } else { year.as_str() });
        (number, citation_windows(&book.lines[number - 1].1, reference.as_deref(), &surname, date,
            book.max_ref, &book.math[number - 1]))
    }).collect();
    let mut shown = HashSet::new();
    let render = |number: usize, occurrence: usize, unaligned: bool| {
        let pointer = || format!("（核对 `{}:{number}`）", book.source_path);
        let Some(window) = windows[&number].get(occurrence) else {
            return format!("[unresolved]{}", pointer());
        };
        let excerpt = book.lines[number - 1].1[window.span.clone()].trim();
        let left = if window.clipped_left { "…" } else { "" };
        let right = if window.clipped_right { "…" } else { "" };
        let clipped = window.clipped_left || window.clipped_right;
        let ambiguous = window.ambiguous || unaligned || tiers[&number] || discovery["ambiguous"] == true;
        let status = match (clipped, ambiguous) {
            (true, true) => " [clipped] [ambiguous]",
            (true, false) => " [clipped]",
            (false, true) => " [ambiguous]",
            (false, false) => " [complete]",
        };
        let escalate = if clipped || ambiguous { pointer() } else { String::new() };
        format!("{left}{excerpt}{right}{status}{escalate}")
    };
    text.push_str("候选行摘录：\n");
    let mut slots = 0;
    'lines: for &(number, weak, _, _) in &hits {
        let partner = bilingual_partner(&book.lines, number, |other| {
            tiers.get(&other) == Some(&weak) && observed_years.get(&number) == observed_years.get(&other)
        });
        let equal_windows = |other| !windows[&number].is_empty() && windows[&number].len() == windows[&other].len();
        let unaligned = partner.is_some_and(|other| !equal_windows(other));
        for occurrence in 0..windows[&number].len().max(1) {
            if !shown.insert((number, occurrence)) {
                continue;
            }
            text.push_str(&format!("- 第 {number} 行：{}\n", render(number, occurrence, unaligned)));
            if let Some(partner) = partner.filter(|&other| equal_windows(other))
                && shown.insert((partner, occurrence))
            {
                text.push_str(&format!("  第 {partner} 行：{}\n", render(partner, occurrence, false)));
            }
            slots += 1;
            if slots == MAX_EXCERPTS {
                break 'lines;
            }
        }
    }
    let overflow: Vec<_> = hits.iter().filter(|(number, _, _, _)| {
        (0..windows[number].len().max(1)).any(|occurrence| !shown.contains(&(*number, occurrence)))
    }).collect();
    if !overflow.is_empty() {
        let index = overflow.iter().map(|&&(number, weak, _, _)| {
            let tier = if weak { "surname" } else { "strong" };
            format!("{number}:{tier}")
        }).collect::<Vec<_>>().join(", ");
        text.push_str(&format!("其余候选行索引：{index}\n"));
        text.push_str(&format!("[clipped] 其余窗口请查 `{}` 的索引行号。\n", book.source_path));
    }
    text.push('\n');
}

fn bilingual_partner(
    lines: &[(usize, String, bool)],
    number: usize,
    eligible: impl Fn(usize) -> bool,
) -> Option<usize> {
    let language = |line: &str| {
        static HAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{Han}").unwrap());
        let han = HAN.find_iter(line).count();
        let latin = line.bytes().filter(u8::is_ascii_alphabetic).count();
        han.cmp(&latin)
    };
    let source = language(&lines[number - 1].1);
    let next = lines[number..].iter().find(|(_, line, _)| !line.trim().is_empty());
    let previous = lines[..number - 1].iter().rev().find(|(_, line, _)| !line.trim().is_empty());
    [next, previous].into_iter().flatten().find_map(|(other, line, _)| {
        (eligible(*other) && source != std::cmp::Ordering::Equal && language(line) == source.reverse())
            .then_some(*other)
    })
}

/// One writer job's file: the works, the source path, the candidate windows, the Term spellings. A
/// follow-up (a later message of a writer conversation) leaves out the Term spellings and the relation
/// words, which the conversation's first message already holds.
fn job_file(p: &Params, book: &Book, plan: &Value, job: &Value, terms: Option<&str>, follow_up: bool) -> String {
    let id = pstr(job, "id");
    let draft = draft_path(book, &id);
    let mut text = format!(
        "# 文献引用卡任务 {id}\n\n本书：《{}》（文献卡 [[{}]]）\n参考文献表卡：[[{}]]\n全书原文：{}（中英对照的 Markdown；行号从第 1 行起数）\n输出文件：{draft}\n\n",
        book.title, book.key, pstr(plan, "list"), book.source_path
    );
    if follow_up {
        text.push_str("这是同一次对话里的下一条消息。共享说明、本书的术语和关系词都在第一条消息里，照第一条消息的做法写。只写本条列出的文献，要写得和只有这几篇文献时一样细，不因为前面写过别的文献而压缩。\n\n## 文献\n\n");
    }
    if let Some(body) = terms.filter(|_| !follow_up) {
        text.push_str("## 本书的术语（写左列，不用右列的词）\n\n");
        for row in zt_check::text::term_table(body) {
            text.push_str(&format!("- {}：不用 {}\n", row.term, if row.avoid.is_empty() { "—".to_string() } else { row.avoid.join("、") }));
        }
        text.push('\n');
    }
    if !follow_up {
        text.push_str(&format!("## 关系词\n\n{}\n\n## 文献\n\n", RELATIONS.join("、")));
    }
    for n in job["rows"].as_array().into_iter().flatten() {
        let n = n.as_u64().unwrap_or(0);
        let row = plan["rows"].as_array().and_then(|rows| rows.iter().find(|r| r["row"].as_u64() == Some(n))).cloned().unwrap_or(Value::Null);
        text.push_str(&format!("### 第 {n} 条（{}）\n\n文献：{}\n", pstr(&row, "id"), pstr(&row, "entry")));
        text.push_str(&format!("第一作者的姓：{}；年份：{}；题名：{}\n", pstr(&row, "surname"), pstr(&row, "year"), pstr(&row, "title")));
        if let Some(key) = row["box"].as_str() {
            text.push_str(&format!("本库中已有这篇文献：[[{key}]]\n"));
        }
        let discovery = cited_row(book, n).unwrap_or(&Value::Null);
        write_candidate_windows(&mut text, book, &row, discovery);
    }
    let first = job["rows"][0].as_u64().unwrap_or(1);
    text.push_str(&format!(
        "## 输出样例\n\n`[{{\"row\":{first},\"short_title\":\"…\",\"why\":\"…\",\"role\":\"…\",\"relationship\":\"…\",\"relations\":[\"依赖\"],\"locations\":[{{\"line\":12,\"use\":\"…\"}}]}}]`\n\nSELF-CHECK: zt-digest cited-cards -Step precheck -Staging \"{}\" -Draft \"{draft}\"\n",
        p.staging
    ));
    text
}

// --- jobs ----------------------------------------------------------------------------------------

fn jobs_step(p: &Params, book: &Book) -> Result<i32> {
    let plan = read_plan(book)?;
    let wanted: Vec<String> = p
        .tokens
        .split(',')
        .filter_map(|pair| pair.split(':').next())
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    let jobs: Vec<Value> = plan["jobs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|job| wanted.is_empty() || wanted.contains(&pstr(job, "id")))
        // A carried job holds the live Cards read back at plan time: nothing for a writer.
        .filter(|job| !plan["carried"].as_array().is_some_and(|c| c.contains(&job["id"])))
        .map(|job| {
            let id = pstr(job, "id");
            let next = next_file(book, &id);
            if !std::path::Path::new(&next).is_file() {
                bail!("the follow-up file `{next}` is missing; rerun -Step plan");
            }
            Ok(json!({
                "id": id,
                "files": [ps::join(&book.work, INSTRUCTION), ps::join(&ps::join(&book.work, "jobs"), &format!("{id}.md"))],
                "prompt": PROMPT,
                "skills": ["asd-ste100-zh"],
                "model": cited::MODEL,
                "effort": "high",
                "answer": draft_path(book, &id),
                "next_file": next,
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    let jobs = conversations(jobs);
    util::print_line(&util::compact(&json!({ "ok": true, "jobs": jobs })))?;
    Ok(0)
}

/// The writer jobs as conversations (2026-11-08, docs/digest-job-messages-proposal.md): the jobs in their
/// order, `MESSAGES_PER_CONVERSATION` to a conversation. The first job is the entry with its full files; each
/// later job is an item of its `then` with only its follow-up text, its own draft and SELF-CHECK. Each job keeps
/// its own ledger unit, so a message is checked and completed like a job.
fn conversations(jobs: Vec<Value>) -> Vec<Value> {
    jobs.chunks(MESSAGES_PER_CONVERSATION)
        .map(|chunk| {
            let mut first = chunk[0].clone();
            first.as_object_mut().map(|map| map.remove("next_file"));
            if chunk.len() > 1 {
                first["then"] = json!(chunk[1..]
                    .iter()
                    .map(|job| json!({ "id": job["id"], "files": [job["next_file"]], "prompt": NEXT_PROMPT, "answer": job["answer"] }))
                    .collect::<Vec<_>>());
            }
            first
        })
        .collect()
}

// --- render and check ----------------------------------------------------------------------------

/// One location of a draft, resolved against the source.
struct Location {
    line: usize,
    use_text: String,
    heading: Option<String>,
    anchor: Option<String>,
}

fn locations(book: &Book, item: &Value) -> Vec<Location> {
    let mut found: Vec<Location> = item["locations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let line = l["line"].as_u64()? as usize;
            let (heading, anchor) = book.headings.get(line.checked_sub(1)?).cloned().unwrap_or((None, None));
            // A carried Card keeps the anchor it already names (the box moved it with the section); a new one takes
            // the manifest's anchor only while that Card exists.
            let anchor = match l["see"].as_str().filter(|a| !a.is_empty()) {
                Some(see) => Some(see.to_string()),
                None => anchor.filter(|a| book.live.borrow().as_ref().is_none_or(|live| live.contains(a))),
            };
            Some(Location { line, use_text: pstr(l, "use"), heading, anchor })
        })
        .collect();
    found.sort_by_key(|l| l.line);
    found.dedup_by_key(|l| l.line);
    found
}

/// `1 引言、2 模型（3 处）`, or `仅参考文献` when the book never cites the work in its text.
fn cited_at(found: &[Location]) -> String {
    if found.is_empty() {
        return "仅参考文献".into();
    }
    let mut headings: Vec<String> = Vec::new();
    for l in found {
        let h = l.heading.clone().unwrap_or_else(|| "正文".into());
        if !headings.contains(&h) {
            headings.push(h);
        }
    }
    format!("{}（{} 处）", headings.join("、"), found.len())
}

fn relations(item: &Value) -> Vec<String> {
    item["relations"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(|s| s.trim().to_string())).collect()
}

/// A Cited Card's title and body from one draft item and its plan row.
fn render(book: &Book, row: &Value, item: &Value) -> (String, String) {
    let found = locations(book, item);
    let surname = pstr(row, "surname");
    let year = pstr(row, "year");
    let short = pstr(item, "short_title");
    let head = if surname.is_empty() {
        pstr(row, "entry").chars().take(20).collect::<String>()
    } else if year.is_empty() {
        surname
    } else {
        format!("{surname}（{year}）")
    };
    let title = format!("{head}：{}", short.trim());
    let summary = cited_at(&found);
    let at_line = if found.is_empty() { summary.clone() } else { summary.replacen("（", "（共 ", 1) };
    let mut body = format!(
        "文献：{}\n引用处：{at_line}\n关系：{}\n\n## 为什么引用\n\n{}\n\n## 在本书研究中的作用\n\n{}\n\n## 本书与该文献的关系\n\n{}\n",
        pstr(row, "entry"),
        relations(item).join("、"),
        pstr(item, "why").trim(),
        pstr(item, "role").trim(),
        pstr(item, "relationship").trim(),
    );
    if !found.is_empty() {
        body.push_str("\n## 引用处\n\n");
        for l in &found {
            let heading = l.heading.clone().unwrap_or_else(|| "正文".into());
            let see = l.anchor.as_ref().map(|a| format!(" 另见 [[{a}]]")).unwrap_or_default();
            body.push_str(&format!("- {heading}（第 {} 行）：{}{see}\n", l.line, l.use_text.trim()));
        }
    }
    if let Some(key) = row["box"].as_str() {
        body.push_str(&format!("\n本库中的这篇文献：[[{key}]]\n"));
    }
    body.push_str(&format!("\n来源：[[{}]] 参考文献第 {} 条", book.key, row["row"]));
    (title, body)
}

fn is_letter_label(word: &str) -> bool {
    let letter = word.strip_suffix('.').unwrap_or(word);
    letter.len() == 1 && letter.as_bytes()[0].is_ascii_alphabetic()
}

/// Whether an R6 hit (`uses `X` for `Y`: <line>`) stands only in a section title the tool rendered: the
/// `引用处：` line is all titles and counts, and a location line is `<title>（第 N 行）：<the writer's use>`.
/// The book's own titles are never reworded (atkinson2015lectures: `公司税的影响`, `资本课税的归宿`, where the
/// Term list avoids 公司税 and 资本课税), so only the writer's text counts.
///
/// A title that opens on a letter or numeric label (`A. 聘任时点匹配质量的差异`, bedford2026learning;
/// `3.3.1. 股价驱动动机`, graham2005economic) makes the checker's snippet start after the label, so the
/// snippet no longer opens on `引用处：`. Such a snippet counts as a title when every piece (between `、`,
/// before `（`) that holds the word either stands strictly inside one of the book's own section titles or
/// equals a section title's post-label body inside a `引用处：` tail snippet (`（共 ` or a sibling title
/// prefix across `、`).
fn only_in_section_title(message: &str, titles: &[String]) -> bool {
    let Some(word) = message.split('`').nth(1) else {
        return false;
    };
    let Some((_, line)) = message.split_once("`: ") else {
        return false;
    };
    if line.starts_with("引用处：") {
        return true;
    }
    if let Some((heading, rest)) = line.strip_prefix("- ").and_then(|line| line.split_once("（第 "))
        && let Some((number, written)) = rest.split_once(" 行）：")
        && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
        && titles.iter().any(|title| title == heading)
    {
        return !written.contains(word);
    }
    if is_letter_label(word) {
        return false;
    }
    if let Some((_, written)) = line.split_once("行）：") {
        return !written.contains(word);
    }
    fn heading_body(t: &str) -> &str {
        t.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | ' ' | '-' | '—' | '–'))
            .trim()
    }
    let trimmed = line.trim();
    if trimmed.starts_with(|c: char| c.is_ascii_digit()) && trimmed.ends_with('.')
        && titles.iter().any(|t| {
            t.starts_with(trimmed) && t.as_bytes().get(trimmed.len()).is_none_or(|b| *b == b' ')
        })
    {
        return true;
    }
    let all_pieces: Vec<&str> = line
        .split('、')
        .map(|p| p.split('（').next().unwrap_or("").trim())
        .filter(|p| !p.is_empty())
        .collect();
    let pieces: Vec<&str> = all_pieces.iter().copied().filter(|p| p.contains(word)).collect();
    let at_line_tail = line.contains("（共 ")
        || all_pieces
            .iter()
            .any(|other| !other.contains(word) && titles.iter().any(|t| t.starts_with(other)));
    !pieces.is_empty()
        && pieces.iter().all(|p| {
            (p.chars().count() >= word.chars().count() + 2 && titles.iter().any(|t| t.contains(p)))
                || (at_line_tail && titles.iter().any(|t| heading_body(t) == *p))
        })
}

/// The faults of one draft item: C3 against the source, then the zt-check rules on the render.
fn item_faults(book: &Book, plan: &Value, item: &Value, terms: Option<&str>) -> Vec<(String, bool)> {
    let n = item["row"].as_u64().unwrap_or(0);
    let tag = format!("row{n}");
    let Some(row) = plan["rows"].as_array().and_then(|rows| rows.iter().find(|r| r["row"].as_u64() == Some(n))) else {
        return vec![(format!("{tag} C0 no row {n} in the Cited Card plan"), true)];
    };
    let mut faults = Vec::new();
    if pstr(item, "short_title").trim().is_empty() {
        faults.push((format!("{tag} C1 the short_title is empty"), true));
    }
    let raw_surname = pstr(row, "surname");
    let surname = cited::fold(&raw_surname);
    let surname_tokens = cited::surname_tokens(&raw_surname);
    // Some references record an Arabic article or append initials that the source omits.
    let lower_surname = raw_surname.to_lowercase();
    let bare = ["al-", "el-", "ad-", "an-", "ar-", "as-", "at-", "az-", "ash-", "al ", "el "]
        .iter()
        .find_map(|article| lower_surname.starts_with(article).then(|| &raw_surname[article.len()..]))
        .filter(|name| cited::fold(name).len() >= 4)
        .map(cited::surname_tokens)
        .unwrap_or_default();
    let first: &[String] = if surname_tokens.len() > 1 && surname_tokens[0].len() >= 4 {
        &surname_tokens[..1]
    } else {
        &[]
    };
    // Ibn Yūnus al-Miṣrī may appear as Ibn Yūnus in an endnote.
    let lead: &[String] = if surname_tokens.len() >= 3
        && ["ibn", "abu", "umm", "bint"].contains(&surname_tokens[0].as_str())
        && surname_tokens[1].len() >= 3
    {
        &surname_tokens[..2]
    } else {
        &[]
    };
    let names = [surname_tokens.as_slice(), bare.as_slice(), first, lead];
    let words: Vec<String> = pstr(row, "title")
        .split(|c: char| !c.is_alphanumeric())
        .map(cited::fold)
        // A number of three digits counts as a title word: an anonymous work is named by it (`Chronicle of 741`).
        .filter(|w| w.len() >= 4 || (w.len() == 3 && w.chars().all(|c| c.is_ascii_digit())))
        .collect();
    let year = pstr(row, "year");
    let ref_num = reference_number(book, row);
    let matched_years: HashMap<_, _> = cited_row(book, n).and_then(|row| row["candidates"].as_array())
        .into_iter().flatten().filter_map(|hit| {
            Some((hit["line"].as_u64()? as usize, hit["matched_year"].as_str()?))
        }).collect();
    let raw = item["locations"].as_array().cloned().unwrap_or_default();
    if raw.len() > MAX_LOCATIONS {
        faults.push((format!("{tag} C3 {} locations; list at most {MAX_LOCATIONS}", raw.len()), true));
    }
    for l in &raw {
        let line = l["line"].as_u64().unwrap_or(0) as usize;
        if line == 0 || line > book.lines.len() {
            faults.push((format!("{tag} C3 line {line} is not a line of the source"), true));
            continue;
        }
        if book.lines[line - 1].2 {
            faults.push((format!("{tag} C3 line {line} is the reference list itself, not a use"), true));
            continue;
        }
        let neighbors = &book.lines[line.saturating_sub(2)..(line + 1).min(book.lines.len())];
        let near_raw: Vec<&str> = neighbors
            .iter()
            .filter(|(_, _, inside)| !inside)
            .map(|(_, text, _)| text.as_str())
            .collect();
        let near = near_raw.iter().map(|text| cited::fold(text)).collect::<Vec<_>>().join(" ");
        let near_words: Vec<String> = near_raw.iter()
            .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()).map(cited::fold))
            .filter(|w| w.len() >= 6)
            .collect();
        let alias = pstr(l, "as");
        if !alias.is_empty() {
            // A work cited by its authors' initials (`AJR (2001, 2012)`): the line itself holds the initials
            // and the year, and the initials start like the surname.
            let own = &book.lines[line - 1].1;
            let shaped = (2..=8).contains(&alias.chars().count()) && alias.chars().all(|c| c.is_ascii_uppercase());
            let starts = cited::fold(&alias).chars().next() == surname.chars().next();
            if !(shaped && starts && own.contains(&alias) && (year.is_empty() || cited::cites_year(own, &year))) {
                faults.push((format!("{tag} C3 line {line} does not hold the initials `{alias}` and the year {year} of the work"), true));
            }
            continue;
        }
        // A dated citation can spell a name one letter apart or double a different consonant.
        let own_line = &book.lines[line - 1].1;
        let near_spelling = surname.len() >= 5
            && !surname_tokens.is_empty()
            && cited::cites_year(own_line, &year)
            && own_line.split(|c: char| !c.is_alphanumeric()).map(cited::fold)
                .any(|word| one_edit(&word, &surname) || cited::squeeze(&word) == cited::squeeze(&surname));
        let named = near_spelling || neighbors.iter().filter(|(_, _, inside)| !inside).any(|(line, text, _)| {
            let date = matched_years.get(line).copied().unwrap_or(&year);
            ref_num.as_deref().is_some_and(|num| {
                !numbered_reference_spans(text, num, book.max_ref, &book.math[line - 1]).is_empty()
            }) || names.iter().any(|tokens| cited::surname_citation(text, tokens, date).is_some())
        })
            // An anonymous work may be named by one title word. Preserve the spelling allowance for long words.
            || words.iter()
                .filter(|w| near.contains(w.as_str()) || (w.chars().count() >= 7 && near_words.iter().any(|x| one_edit(x, w.as_str()))))
                .count()
                >= if surname.is_empty() { words.len().clamp(1, 2) } else { 2 };
        if !named {
            faults.push((format!("{tag} C3 line {line} does not name the work (its surname or two title words)"), true));
        }
    }
    if raw.is_empty() && relations(item) != ["背景"] {
        faults.push((format!("{tag} C3 a work with no in-text location takes only 背景"), true));
    }
    let (title, body) = render(book, row, item);
    let entry = json!({
        "address": format!("{}|{}", pstr(plan, "list"), n),
        "type": "cited",
        "category": "cited",
        "tree": book.key,
        "book": book.key,
        "title": title,
        "body": body,
        "cited_entry": pstr(row, "entry"),
    });
    let check = zt_check::core::Check::new(zt_check::core::Limits::default(), false, "").with_terms(terms);
    let mut report = check.report(std::slice::from_ref(&entry));
    let letter_hit = |d: &zt_check::core::Diagnostic| {
        d.rule == "R6" && d.message.split('`').nth(1)
            .is_some_and(is_letter_label)
    };
    if report.iter().any(letter_hit) {
        // R6 splits a lettered heading at the period. Recheck the draft fields so a short
        // sentence like "B." is attributed to its actual origin even when both texts contain it.
        let prose = ["why", "role", "relationship"].into_iter().map(|key| pstr(item, key))
            .chain(locations(book, item).into_iter().map(|location| format!("- {}", location.use_text)))
            .collect::<Vec<_>>().join("\n\n");
        let mut authored = entry;
        authored["body"] = json!(prose);
        report.retain(|d| !letter_hit(d));
        report.extend(check.report(&[authored]).into_iter().filter(letter_hit));
    }
    let titles: Vec<String> = book.headings.iter().filter_map(|(h, _)| h.clone()).collect();
    for d in report {
        // The `文献：` line quotes the reference verbatim; it is never reworded, so R6 does not count there
        // (ebrill2001modern: `CVAT, VIVAT, and All That`, where the Term list avoids CVAT).
        if d.rule == "R6" && !letter_hit(&d) && (d.message.contains(": 文献：") || cited::quotes_the_reference(&d.message, &pstr(row, "entry")) || only_in_section_title(&d.message, &titles)) {
            continue;
        }
        // R6 counts here: a Cited Card keeps the book's Term spellings.
        let blocking = d.blocking() || d.rule == "R6";
        let message = format!("{tag} {} {}{}", d.rule, if blocking { "" } else { "(advisory) " }, d.message);
        faults.push((message, blocking));
    }
    faults
}

/// Whether two words differ by at most one inserted, removed, changed, or adjacently transposed letter.
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b {
        return true;
    }
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    match long.len() - short.len() {
        0 => {
            let diffs: Vec<usize> = short
                .iter()
                .zip(long.iter())
                .enumerate()
                .filter_map(|(i, (x, y))| (x != y).then_some(i))
                .collect();
            diffs.len() == 1
                || (diffs.len() == 2
                    && diffs[0] + 1 == diffs[1]
                    && short[diffs[0]] == long[diffs[1]]
                    && short[diffs[1]] == long[diffs[0]])
        }
        1 => {
            let at = short.iter().zip(long.iter()).position(|(x, y)| x != y).unwrap_or(short.len());
            short[at..] == long[at + 1..]
        }
        _ => false,
    }
}

fn read_items(path: &str) -> Vec<Value> {
    util::read_json(path).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn precheck_step(p: &Params, book: &Book, zt: &mut Zt) -> Result<i32> {
    if p.draft.is_empty() {
        bail!("-Draft is required for -Step precheck");
    }
    let plan = read_plan(book)?;
    let terms = term_body(zt, &book.key);
    let items = match util::read_json(&p.draft) {
        Ok(Value::Array(items)) => items,
        _ => {
            util::print_lines(&["draft C0 the draft is not a JSON array".into(), "faults: 1".into()])?;
            return Ok(0);
        }
    };
    let mut lines = Vec::new();
    let mut count = 0;
    for item in &items {
        for (line, blocking) in item_faults(book, &plan, item, terms.as_deref()) {
            count += usize::from(blocking);
            lines.push(line);
        }
    }
    lines.push(format!("faults: {count}"));
    util::print_lines(&lines)?;
    Ok(0)
}

/// Every plan row's readiness: its draft item and its blocking faults.
fn readiness(book: &Book, plan: &Value, terms: Option<&str>) -> (Vec<Value>, HashMap<u64, Value>) {
    let mut items: HashMap<u64, Value> = HashMap::new();
    let mut rows = Vec::new();
    for job in plan["jobs"].as_array().into_iter().flatten() {
        let id = pstr(job, "id");
        let drafted: HashMap<u64, Value> = read_items(&draft_path(book, &id))
            .into_iter()
            .filter_map(|item| item["row"].as_u64().map(|n| (n, item)))
            .collect();
        for n in job["rows"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            let (status, faults) = match drafted.get(&n) {
                None => ("missing", Vec::new()),
                Some(item) => {
                    let faults: Vec<String> = item_faults(book, plan, item, terms).into_iter().filter(|(_, b)| *b).map(|(l, _)| l).collect();
                    if faults.is_empty() {
                        items.insert(n, item.clone());
                        ("ready", faults)
                    } else {
                        ("faults", faults)
                    }
                }
            };
            rows.push(json!({ "row": n, "job": id, "status": status, "faults": faults }));
        }
    }
    rows.sort_by_key(|r| r["row"].as_u64());
    (rows, items)
}

fn check_step(book: &Book, zt: &mut Zt) -> Result<i32> {
    let plan = read_plan(book)?;
    let terms = term_body(zt, &book.key);
    let (rows, _) = readiness(book, &plan, terms.as_deref());
    let ready = rows.iter().filter(|r| r["status"] == "ready").count();
    let artifact = json!({
        "schema_version": 1,
        "kind": "cited_cards_readiness",
        "book": book.key,
        "plan_revision": plan["revision"],
        "plan_hash": plan["plan_hash"],
        "rows": rows,
    });
    let dir = ps::join(&book.work, "check");
    std::fs::create_dir_all(&dir)?;
    util::write_atomic(ps::join(&dir, "readiness.json"), &ps::json_pretty(&artifact))?;
    util::print_line(&util::compact(&json!({ "ok": true, "ready": ready, "not_ready": rows.len() - ready })))?;
    Ok(0)
}

// --- apply ---------------------------------------------------------------------------------------

/// The most items and authored bytes one identified call carries (the archive's own real-batch bound).
const BATCH_ITEMS: usize = 64;
const BATCH_BYTES: usize = 1024 * 1024;

/// Write Cards (edits or creates) in identified `apply_batch` calls of at most [`BATCH_ITEMS`] items and
/// [`BATCH_BYTES`] authored bytes, in row order, so each is appended after the last and nothing moves.
/// atkinson2015lectures (2026-11-02): 1,589 rows, and one `create_successor` call per Card cost about
/// 5 s of fixed archive time each. Answers each call's slots with the addresses it created; the
/// operation keys make a retry replay the archive's own receipts.
fn write_in_batches(zt: &mut Zt, cards: &[(usize, Value)]) -> Result<Vec<(Vec<usize>, Vec<String>)>> {
    let bytes = |item: &Value| pstr(&item["arguments"], "title").len() + pstr(&item["arguments"], "body").len();
    let mut calls: Vec<Vec<&(usize, Value)>> = Vec::new();
    let mut size = 0usize;
    for card in cards {
        let fits = calls
            .last()
            .is_some_and(|call| call.len() < BATCH_ITEMS && size + bytes(&card.1) <= BATCH_BYTES);
        if !fits {
            calls.push(Vec::new());
            size = 0;
        }
        size += bytes(&card.1);
        calls.last_mut().expect("a call").push(card);
    }
    let mut answered = Vec::new();
    for call in calls {
        let items: Vec<&Value> = call.iter().map(|(_, item)| item).collect();
        let reply = zt.request("apply_batch", json!({ "items": items }))?;
        if let Some(message) = zt_check::mcp::reply_error(&reply) {
            bail!("apply_batch refused the Cited Cards {}: {message}", pstr(items[0], "client_ref"));
        }
        let value = zt_check::mcp::reply_json(&reply)
            .context("the apply_batch answer is not JSON")?;
        let results = value["results"].as_array().cloned().unwrap_or_default();
        if results.len() != items.len() {
            bail!("apply_batch answered {} of {} Cited Cards", results.len(), items.len());
        }
        let mut addresses = Vec::new();
        for (item, result) in items.iter().zip(&results) {
            let address = pstr(&result["result"], "address");
            if result["client_ref"] != item["client_ref"] || address.is_empty() {
                bail!("apply_batch answered another item than {}", pstr(item, "client_ref"));
            }
            addresses.push(address);
        }
        answered.push((call.iter().map(|(slot, _)| *slot).collect(), addresses));
    }
    Ok(answered)
}

fn apply_step(p: &Params, book: &Book, zt: &mut Zt) -> Result<i32> {
    let plan = read_plan(book)?;
    let hash = pstr(&plan, "plan_hash");
    let run = format!("cited-cards-{}", &hash[..16.min(hash.len())]);
    let terms = term_body(zt, &book.key);
    let (states, items) = readiness(book, &plan, terms.as_deref());
    let list = cited::existing_list(zt, &book.key)?.context("the book has no Cited list")?;
    let anchors: Vec<String> = book.headings.iter().filter_map(|(_, a)| a.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let mut live = std::collections::HashSet::new();
    for chunk in anchors.chunks(200) {
        let reply = zt.call("get_cards", json!({ "addresses": chunk, "view": "text" }))?;
        live.extend(reply["cards"].as_array().into_iter().flatten().map(|c| pstr(c, "address")));
    }
    *book.live.borrow_mut() = Some(live);
    let list_address = pstr(&list, "list");
    if list_address != pstr(&plan, "list") {
        bail!("the Cited list moved from {} to {list_address}; rerun -Step plan", pstr(&plan, "list"));
    }
    let existing = list["cards"].as_array().cloned().unwrap_or_default();
    let plan_rows = plan["rows"].as_array().cloned().unwrap_or_default();
    let mut published = Vec::new();
    // The new Cards, gathered in row order and created in identified batches after the loop.
    let mut new_cards: Vec<(usize, Value)> = Vec::new();
    let mut cells: HashMap<u64, (String, String)> = HashMap::new();
    let mut stop: Option<String> = None;
    // The current text of every published Card, read in bulk: a backfill compares about 1,500 Cards, and a read
    // and an edit per Card took about half a second each (live backfill 2026-11-07).
    let mut current: HashMap<String, (String, String, String)> = HashMap::new();
    // Every Link into a Cited Card from outside the list, with the work its Card holds now: the Cards are written in
    // row order, so a row that moves takes another address, and the Link must follow its work (live backfill
    // 2026-11-07: removing repeats moved later rows).
    let mut inbound: Vec<(String, String, String)> = Vec::new();
    if p.apply {
        let addresses: Vec<String> = existing.iter().map(|c| pstr(c, "address")).collect();
        for chunk in addresses.chunks(200) {
            let reply = zt.call("get_cards", json!({ "addresses": chunk }))?;
            for card in reply["cards"].as_array().into_iter().flatten() {
                let address = pstr(card, "address");
                let entry = pstr(card, "body").lines().find_map(|l| l.strip_prefix("文献：").map(str::to_string)).unwrap_or_default();
                for source in card["inbound"].as_array().into_iter().flatten().map(|x| pstr(x, "address")) {
                    if !source.starts_with(&list_address) {
                        inbound.push((source, address.clone(), cited::fold(&entry)));
                    }
                }
                current.insert(address, (pstr(card, "title"), pstr(card, "body"), crate::calls::authored_fingerprint(card)));
            }
        }
    }
    let mut edits: Vec<(usize, Value)> = Vec::new();
    for (index, row) in plan_rows.iter().enumerate() {
        let n = row["row"].as_u64().unwrap_or(0);
        let Some(item) = items.get(&n) else {
            stop = Some(format!("row {n} is not ready"));
            break;
        };
        let (title, body) = render(book, row, item);
        let address = match existing.get(index) {
            Some(card) => {
                let address = pstr(card, "address");
                if card["names_row"].as_u64().is_some_and(|named| named != n) {
                    stop = Some(format!("the Card {address} names another row"));
                    break;
                }
                let base = current.get(&address).map(|(_, _, f)| f.clone()).unwrap_or_default();
                let changed = current.get(&address).is_none_or(|(t, b, _)| *t != title || b.trim_end() != body.trim_end());
                if p.apply && changed {
                    edits.push((
                        published.len(),
                        json!({
                            "op_key": format!("{run}/{}/{}/apply/e{n:04}", book.key, plan["revision"]),
                            "client_ref": format!("e{n:04}"),
                            "tool": "edit_card",
                            "arguments": { "at": address, "title": title, "body": body, "base_fingerprint": base },
                        }),
                    ));
                }
                address
            }
            None if p.apply => {
                new_cards.push((
                    published.len(),
                    json!({
                        "op_key": format!("{run}/{}/{}/apply/c{n:04}", book.key, plan["revision"]),
                        "client_ref": format!("c{n:04}"),
                        "tool": "create_successor",
                        "arguments": { "at": list_address, "kind": "side", "type": "cited", "title": title, "body": body },
                    }),
                ));
                String::new()
            }
            None => String::new(),
        };
        let found = locations(book, item);
        cells.insert(n, (cited_at(&found), relations(item).join("、")));
        published.push(json!({ "row": n, "card": address, "status": "committed" }));
    }
    // Edits first, in identified batches: they keep their addresses, so the new Cards still append after them.
    write_in_batches(zt, &edits)?;
    for (slots, created) in write_in_batches(zt, &new_cards)? {
        for (slot, address) in slots.into_iter().zip(created) {
            published[slot]["card"] = json!(address);
        }
    }
    // A complete publication owns every Cited Card of the list: one filed beyond the rows is stale (the list
    // got shorter after a parser fix; live backfill of grossman2002integration) and is removed.
    let mut removed = 0usize;
    let mut relinked = 0usize;
    if p.apply && stop.is_none() && published.len() == plan_rows.len() {
        // Each Link goes to the Card that now holds its work, before any stale Card is deleted.
        let home: HashMap<String, String> = plan_rows
            .iter()
            .zip(&published)
            .map(|(row, done)| (cited::fold(&pstr(row, "entry")), pstr(done, "card")))
            .collect();
        for (source, old, entry) in &inbound {
            match home.get(entry) {
                Some(target) if target != old && !target.is_empty() => {
                    zt.call("relink", json!({ "from": old, "to": target, "sources": [source] }))?;
                    relinked += 1;
                }
                _ => {}
            }
        }
        // From the last one back, in start-state batches of BATCH_ITEMS: deleting a Side successor renumbers only
        // the later ones, so each batch names addresses no earlier batch moved. A tree batch previews and commits
        // under its own plan hash (zt 0.51, PRD #228).
        let stale: Vec<String> = existing.iter().skip(plan_rows.len()).map(|c| pstr(c, "address")).collect();
        for chunk in stale.rchunks(BATCH_ITEMS) {
            let items: Vec<Value> = chunk
                .iter()
                .rev()
                .map(|a| json!({ "op_key": format!("{run}/{}/{}/delete/{}", book.key, plan["revision"], a.replace(['/', '|'], "-")), "client_ref": format!("d-{}", a.replace(['/', '|'], "-")), "tool": "delete_card", "arguments": { "at": a } }))
                .collect();
            let planned = zt.request("apply_batch", json!({ "preview": true, "items": items }))?;
            if let Some(message) = zt_check::mcp::reply_error(&planned) {
                bail!("apply_batch refused deleting {}: {message}", chunk[0]);
            }
            let plan = zt_check::mcp::reply_json(&planned).context("the apply_batch preview is not JSON")?;
            if plan["complete"] != true {
                bail!("deleting {} is blocked: {}", chunk[0], plan["refusals"]);
            }
            let done = zt.request("apply_batch", json!({ "items": items, "confirm": plan["plan_hash"] }))?;
            if let Some(message) = zt_check::mcp::reply_error(&done) {
                bail!("apply_batch did not delete {}: {message}", chunk[0]);
            }
            removed += chunk.len();
        }
    }
    // The list's 引用处 and 关系 cells follow the published Cards.
    if p.apply && !cells.is_empty() {
        let table: Vec<(String, String, String, String)> = list["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                let n = row["row"].as_u64().unwrap_or(0);
                let (at, relation) = cells
                    .get(&n)
                    .cloned()
                    .unwrap_or_else(|| (pstr(row, "cited_at"), pstr(row, "relation")));
                (pstr(row, "entry"), pstr(row, "year"), at, relation)
            })
            .collect();
        let (title, body) = cited::list_card(&book.title, &book.key, &table);
        let current = zt.call("get_card", json!({ "at": list_address }))?;
        if pstr(&current, "title") != title || pstr(&current, "body").trim_end() != body.trim_end() {
            zt.call("edit_card", json!({ "at": list_address, "title": title, "body": body }))?;
        }
    }
    let complete = stop.is_none() && published.len() == plan_rows.len();
    let report = json!({
        "schema_version": 1,
        "kind": "cited_cards_report",
        "claim_token": p.token.parse::<i64>().ok(),
        "book": book.key,
        "plan_revision": plan["revision"],
        "plan_hash": plan["plan_hash"],
        "applied": p.apply,
        "complete": complete,
        "stop": stop,
        "rows": published,
        "removed": removed,
        "relinked": relinked,
        "readiness": states,
    });
    util::write_atomic(ps::join(&book.work, "report.json"), &ps::json_pretty(&report))?;
    let mut line = json!({ "ok": true, "rows": plan_rows.len(), "committed": published.len() });
    if complete {
        line["complete"] = json!(true);
    }
    if removed > 0 {
        line["removed"] = json!(removed);
    }
    if relinked > 0 {
        line["relinked"] = json!(relinked);
    }
    util::print_line(&util::compact(&line))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn adaptive_windows_complete_long_arguments_and_escalate_oversized_text() {
        let sentence = format!("Smith (1999) finds that {}the aggregate effect vanishes after the reform. However, the local effect remains.",
            "the estimated effect depends on the available comparison group, ".repeat(4));
        assert!(sentence.chars().count() > 240);
        let oversized = format!("{}Smith (1999) {}.", "baseline sample ".repeat(90), "does not identify the effect ".repeat(90));
        let source = format!("{sentence}\n{oversized}");
        let book = cited_job_book(&source, json!([]));
        let row = json!({"entry": "Smith (1999). Effects.", "surname": "Smith", "year": "1999",
            "candidates": [{"line": 1}, {"line": 2}]});
        let mut text = String::new();
        write_candidate_windows(&mut text, &book, &row, &row);
        assert!(text.contains(&format!("第 1 行：{sentence} [complete]")), "{text}");
        let clipped = text.lines().find(|line| line.starts_with("- 第 2 行")).unwrap();
        assert!(clipped.contains("Smith (1999)") && clipped.contains("…")
            && clipped.contains("[clipped]") && clipped.contains("book.md:2"), "{clipped}");
        assert!(clipped.split_once(" [").unwrap().0.split_once('：').unwrap().1.chars().count() <= MAX_EXCERPT_CHARS);
    }

    #[test]
    fn citation_windows_merge_by_occurrence_and_keep_distinct_windows_on_one_line() {
        let line = "Smith (1999) defines the comparison, and Smith (1999) motivates the first test. Smith (1999) reports a separate result.";
        let book = cited_job_book(line, json!([]));
        let row = json!({"entry": "Smith (1999). Effects.", "surname": "Smith", "year": "1999",
            "candidates": [{"line": 1}, {"line": 1}]});
        let mut text = String::new();
        write_candidate_windows(&mut text, &book, &row, &row);
        assert_eq!(text.matches("- 第 1 行：").count(), 2, "{text}");
        assert!(text.contains("motivates the first test. [complete]") && text.contains("a separate result. [complete]"), "{text}");
    }

    #[test]
    fn merged_citation_window_keeps_the_ambiguity_of_an_adjacent_surname_only_mention() {
        let line = "Smith (1999) estimates the average effect. However, Smith qualifies the result for rural markets.";
        let surname = cited::surname_tokens("Smith");
        let windows = citation_windows(line, None, &surname, "1999", 0, &[]);
        assert_eq!(windows.len(), 1);
        assert!(windows[0].ambiguous);

        let book = cited_job_book(line, json!([]));
        let row = json!({"entry": "Smith (1999). Effects.", "surname": "Smith", "year": "1999",
            "candidates": [{"line": 1}]});
        let mut text = String::new();
        write_candidate_windows(&mut text, &book, &row, &row);
        assert!(text.contains(&format!("{line} [ambiguous]（核对 `book.md:1`）")), "{text}");
    }

    #[test]
    fn bilingual_occurrences_align_and_weak_or_unresolved_hits_keep_exact_pointers() {
        let source = "Smith (1999) describes the sample. Smith (1999) qualifies the estimate.\nSmith（1999）描述研究样本。Smith（1999）限定估计的适用范围。\nSmith outlines a different estimate.\nOCR unreadable.";
        let book = cited_job_book(source, json!([]));
        let row = json!({"entry": "Smith (1999). Effects.", "surname": "Smith", "year": "1999",
            "candidates": [{"line": 1}, {"line": 2}, {"line": 3, "match": "surname"}, {"line": 4}]});
        let mut text = String::new();
        write_candidate_windows(&mut text, &book, &row, &row);
        let paired = text.split("\n- 第 1 行：").skip(1).collect::<Vec<_>>();
        assert_eq!(paired.len(), 2, "{text}");
        assert!(paired[0].contains("describes the sample") && paired[0].contains("  第 2 行：Smith（1999）描述"), "{text}");
        assert!(paired[1].contains("qualifies the estimate") && paired[1].contains("  第 2 行：Smith（1999）限定"), "{text}");
        assert!(text.lines().any(|line| line.contains("[ambiguous]") && line.contains("book.md:3")), "{text}");
        assert!(text.lines().any(|line| line.contains("[unresolved]") && line.contains("book.md:4")), "{text}");
    }
    use super::*;

    /// 2026-11-08 (docs/digest-job-messages-proposal.md): nine writer jobs of twelve works are three conversations
    /// of four, four and one messages; a later message reads only its follow-up text and keeps its own draft.
    #[test]
    fn writer_jobs_run_as_conversations_of_four_messages() {
        assert_eq!(DEFAULT_PER_JOB, 12);
        let jobs: Vec<Value> = (1..=9)
            .map(|n| json!({ "id": format!("t{n:03}"), "files": ["I.md", format!("jobs\\t{n:03}.md")], "prompt": PROMPT, "answer": format!("drafts\\t{n:03}.json"), "next_file": format!("jobs\\t{n:03}.next.md") }))
            .collect();
        let entries = conversations(jobs);
        let shape: Vec<(String, usize)> = entries.iter().map(|e| (pstr(e, "id"), e["then"].as_array().map_or(0, Vec::len))).collect();
        assert_eq!(shape, vec![("t001".into(), 3), ("t005".into(), 3), ("t009".into(), 0)]);
        assert_eq!(entries[0]["files"], json!(["I.md", "jobs\\t001.md"]));
        assert_eq!(entries[0]["then"][2], json!({ "id": "t004", "files": ["jobs\\t004.next.md"], "prompt": NEXT_PROMPT, "answer": "drafts\\t004.json" }));
        assert!(entries.iter().all(|e| e.get("next_file").is_none()));
        assert!(entries[2].get("then").is_none(), "a lone job is one message");
    }

    /// Live backfill 2026-11-07: a reorganized tree moved its section Cards, so the manifest's anchor
    /// (`acemoglu2007equilibrium/10`) named no Card and the publication was refused. A carried Card keeps the
    /// anchor its own body names; the parse reads it back with the rest of the item.
    #[test]
    fn a_published_card_reads_back_into_its_item_with_its_anchors() {
        let body = "文献：Smith, J. (1999). Bargaining.\n引用处：1 引言（共 1 处）\n关系：依赖、对照\n\n## 为什么引用\n\n说明谈判。\n\n## 在本书研究中的作用\n\n给出起点。\n\n## 本书与该文献的关系\n\n依赖它。\n\n## 引用处\n\n- 1 引言（第 3 行）：本书用它说明谈判。 另见 [[tiny2026/7|a]]\n- 2 模型（第 9 行）：再次引用。\n\n来源：[[tiny2026]] 参考文献第 1 条";
        let (entry, item) = parse_card("Smith（1999）：谈判的作用", body).expect("a rendered Card");
        assert_eq!(entry, "Smith, J. (1999). Bargaining.");
        assert_eq!(item["short_title"], json!("谈判的作用"));
        assert_eq!(item["relations"], json!(["依赖", "对照"]));
        assert_eq!(item["relationship"], json!("依赖它。"));
        assert_eq!(item["locations"][0], json!({ "line": 3, "use": "本书用它说明谈判。", "see": "tiny2026/7|a" }));
        assert_eq!(item["locations"][1], json!({ "line": 9, "use": "再次引用。" }));
        assert!(parse_card("标题", "不是文献引用卡。").is_none());
    }

    #[test]
    fn only_in_section_title_handles_numeric_prefix_exact_body_matches() {
        let titles = vec![
            "3.3.1. 股价驱动动机".to_string(),
            "3.3.5. 债券契约".to_string(),
            "4.4. 信息披露".to_string(),
        ];
        assert!(only_in_section_title("uses `股价驱动动机` for `股价动机`: 股价驱动动机（共 2 处）", &titles));
        assert!(only_in_section_title("uses `股价驱动动机` for `股价动机`: 股价驱动动机、4.4.", &titles));
        assert!(only_in_section_title("uses `债券契约` for `债务契约`: 债券契约（共 4 处）", &titles));
        assert!(!only_in_section_title("uses `股价驱动动机` for `股价动机`: 作者检验股价驱动动机。", &titles));
        assert!(!only_in_section_title("uses `债券契约` for `债务契约`: 债券契约与股权激励。", &titles));
    }

    fn cited_job_book(source: &str, rows: Value) -> Book {
        let lines = cited::reference_lines(source, "");
        let headings = cited::line_headings(&lines, &json!([]));
        Book {
            key: "paper2026".into(),
            title: "A Short Paper".into(),
            source_path: "book.md".into(),
            lines,
            headings,
            math: cited::source_math_ranges(source),
            max_ref: 999,
            cited: json!({ "rows": rows }),
            work: "cited-cards".into(),
            live: std::cell::RefCell::new(None),
        }
    }

    fn cited_job_params() -> Params {
        Params {
            step: "plan".into(),
            staging: "staging".into(),
            per_job: DEFAULT_PER_JOB,
            tokens: String::new(),
            draft: String::new(),
            token: String::new(),
            apply: false,
        }
    }

    #[test]
    fn writer_job_files_keep_ranked_citation_sentences_and_original_line_numbers() {
        let source = "An unrelated paragraph.\n\n\nPrior work gives a baseline. Smith (1999) provides evidence. Another approach follows.\n\nSee [1–3, p. 8] for the alternative estimates.\n";
        let rows = json!([{
            "row": 1, "id": "smith1999", "entry": "[2] Smith (1999). Bargaining.", "surname": "Smith", "year": "1999",
            "candidates": [
                { "line": 6, "heading": null, "anchor": null, "text": "See [1–3, p. 8] for the alternative estimates." },
                { "line": 4, "heading": null, "anchor": null, "text": "Smith (1999) provides evidence." },
                { "line": 6, "heading": null, "anchor": null, "text": "See [1–3, p. 8] for the alternative estimates." }
            ]
        }]);
        let plan = json!({ "list": "paper2026/1|a", "rows": rows });
        let book = cited_job_book(source, plan["rows"].clone());
        let job = json!({ "id": "t001", "rows": [1] });
        for follow_up in [false, true] {
            let text = job_file(&cited_job_params(), &book, &plan, &job, None, follow_up);
            let numbered = "第 6 行：See [1–3, p. 8] for the alternative estimates.";
            let author_date = "第 4 行：Smith (1999) provides evidence.";
            assert_eq!(text.matches(numbered).count(), 1, "{text}");
            assert_eq!(text.matches(author_date).count(), 1, "{text}");
            assert!(text.find(numbered).unwrap() < text.find(author_date).unwrap(), "{text}");
            for omitted in ["An unrelated paragraph.", "Prior work gives a baseline.", "Another approach follows."] {
                assert!(!text.contains(omitted), "{text}");
            }
            assert!(!text.contains("不是全部"), "an ordinary row should not direct the writer to scan the whole source:\n{text}");
        }
    }

    #[test]
    fn writer_jobs_align_bilingual_citations_without_spending_two_excerpt_slots() {
        let english = "Smith (2014a) reports an effect only in rural markets.";
        let chinese = "Smith（2014a）报告的效应仅限农村市场。";
        let remaining = [130, 135, 140, 145, 150, 155];
        for translation_line in [126, 127] {
            let mut lines = vec![String::new(); 160];
            lines[0] = "# Results".into();
            lines[124] = english.into();
            lines[translation_line - 1] = chinese.into();
            for line in remaining {
                lines[line - 1] = format!("Smith (2014a) supplies a separate observation at marker {line}.");
            }
            lines[159] = "The authors also discuss Smith without naming a work.".into();
            let candidates: Vec<_> = [125, translation_line].into_iter().chain(remaining).chain([160])
                .map(|line| {
                    let mut hit = json!({"line": line, "heading": "Results", "anchor": null, "text": lines[line - 1]});
                    if line == 160 {
                        hit["match"] = json!("surname");
                    }
                    hit
                }).collect();
            let plan = json!({"list": "paper2026/1|a", "rows": [{
                "row": 1, "id": "smith2014a", "entry": "Smith (2014a). Market effects.",
                "surname": "Smith", "year": "2014a", "candidates": candidates,
            }]});
            let book = cited_job_book(&lines.join("\n"), plan["rows"].clone());
            let job = json!({"id": "t001", "rows": [1]});
            let text = job_file(&cited_job_params(), &book, &plan, &job, None, false);
            let excerpt_section = text.split_once("候选行摘录：").unwrap().1;
            let (excerpt_text, tail) = excerpt_section.split_once("其余候选行索引：").unwrap();
            let entries: Vec<_> = excerpt_text.trim_start().strip_prefix("- ").unwrap()
                .trim_end().split("\n- ").collect();
            assert_eq!(entries.len(), 6, "{text}");
            let pair = entries[0];
            assert!(pair.contains(english) && pair.contains(chinese), "one entry must preserve both qualified excerpts: {text}");
            for number in [125, translation_line] {
                let coordinate = Regex::new(&format!(r"(?:^|[^0-9]){number}(?:[^0-9]|$)")).unwrap();
                assert!(coordinate.is_match(pair), "missing line {number} from the aligned entry: {pair}");
            }
            assert!(text.contains("全书原文：book.md"), "missing source for English verification: {text}");
            for (entry, line) in entries[1..].iter().zip(remaining) {
                assert!(entry.contains(format!("marker {line}.").as_str()), "excerpt rank changed: {text}");
            }
            assert_eq!(tail.lines().next().unwrap().trim(), "155:strong, 160:surname", "{text}");
        }
    }

    #[test]
    fn writer_job_files_mark_empty_truncated_and_ambiguous_discovery_rows() {
        let source = (1..=61)
            .map(|line| format!("Jones (2000) supplies observation {line}.\n"))
            .collect::<Vec<_>>()
            .concat()
            + "Smith makes this argument without a date.\n";
        let capped: Vec<Value> = source.lines().take(60).enumerate()
            .map(|(index, text)| json!({ "line": index + 1, "heading": null, "anchor": null, "text": text }))
            .collect();
        let weak = json!({ "line": 62, "heading": null, "anchor": null, "text": "Smith makes this argument without a date." });
        let rows = json!([
            { "row": 1, "id": "lee2001", "entry": "Lee (2001). Prices.", "surname": "Lee", "year": "2001", "candidates": [] },
            { "row": 2, "id": "jones2000", "entry": "Jones (2000). Wages.", "surname": "Jones", "year": "2000", "candidates": capped },
            { "row": 3, "id": "smith1999a", "entry": "Smith (1999a). Bargaining.", "surname": "Smith", "year": "1999a", "candidates": [weak.clone()] },
            { "row": 4, "id": "smith1999b", "entry": "Smith (1999b). Prices.", "surname": "Smith", "year": "1999b", "candidates": [weak] }
        ]);
        let plan = json!({ "list": "paper2026/1|a", "rows": rows });
        let book = cited_job_book(&source, plan["rows"].clone());
        let job = json!({ "id": "t001", "rows": [1, 2, 3, 4] });
        let text = job_file(&cited_job_params(), &book, &plan, &job, None, false);
        for (row, labels) in [
            (1, &["没有找到候选", "无候选", "为空", "空缺"][..]),
            (2, &["截断", "达到上限"][..]),
            (3, &["歧义", "不确定", "待消歧"][..]),
            (4, &["歧义", "不确定", "待消歧"][..]),
        ] {
            let start = format!("### 第 {row} 条");
            let (_, rest) = text.split_once(start.as_str()).expect("job row");
            let row_text = rest.split("\n### ").next().unwrap().split("\n## ").next().unwrap();
            assert!(labels.iter().any(|label| row_text.contains(*label)), "missing discovery status in row {row}:\n{row_text}");
        }
    }

    #[test]
    fn empty_candidate_windows_distinguish_uncited_unparseable_ambiguous_and_unreadable_rows() {
        let book = cited_job_book("# Results\nNo references are named here.\n", json!([]));
        let uncited = json!({
            "entry": "Lee (2001). Prices.", "surname": "Lee", "year": "2001",
            "parsed": true, "candidates": [],
        });
        let diagnostics = |row: &Value| {
            let mut text = String::new();
            write_candidate_windows(&mut text, &book, row, row);
            text
        };
        let empty = diagnostics(&uncited);
        let uncited_labels = ["没有找到候选", "无候选", "未发现引用", "未找到引用", "未见引用"];
        assert!(uncited_labels.iter().any(|label| empty.contains(*label)), "{empty}");

        let unparseable = json!({
            "entry": "The Economist. Special issue (2001).", "surname": "", "year": "2001",
            "parsed": false, "candidates": [],
        });
        let mut ambiguous = uncited.clone();
        ambiguous["ambiguous"] = json!(true);
        let mut unreadable = uncited;
        unreadable["candidates"] = json!([{"line": 999}]);
        for (row, labels) in [
            (&unparseable, &["解析", "作者缺失", "缺少姓氏", "无姓氏"][..]),
            (&ambiguous, &["歧义", "待消歧", "不确定"][..]),
            (&unreadable, &["截断", "无法读取", "超出范围"][..]),
        ] {
            let text = diagnostics(row);
            assert!(labels.iter().all(|label| !empty.contains(*label)), "a parsed uncited row got a warning: {empty}");
            assert!(labels.iter().any(|label| text.contains(*label)), "missing diagnostic for {row}: {text}");
            assert!(!text.contains("候选行摘录："), "there are no readable excerpts: {text}");
        }
    }

    #[test]
    fn candidate_windows_explain_year_and_suffix_disagreements() {
        for (expected, observed) in [("1991", "1992"), ("2014a", "2014b")] {
            let mention = format!("Smith ({observed}) reports different estimates.");
            let source = format!("# Results\n{mention}\n");
            let book = cited_job_book(&source, json!([]));
            let row = json!({
                "entry": format!("Smith ({expected}). Bargaining."), "surname": "Smith",
                "year": expected, "parsed": true,
                "candidates": [{"line": 2, "match": "surname", "text": mention}],
            });
            let mut text = String::new();
            write_candidate_windows(&mut text, &book, &row, &row);
            let labels = ["歧义", "年份不符", "年份不同", "年份不一致", "后缀不符", "后缀不同"];
            assert!(labels.iter().any(|label| text.contains(*label)), "missing warning: {text}");
            assert!(text.contains(expected) && text.contains(observed),
                "the warning and its evidence must expose both dates ({expected} vs {observed}): {text}");
        }
    }

    #[test]
    fn writer_job_files_bound_ranked_excerpts_and_index_overflow_without_weakening_c3() {
        let mut lines = vec![String::new(); 175];
        lines[0] = "Unrelated opening paragraph.".into();
        let mut ranked = Vec::new();
        for index in 0..15 {
            let line = 100 + index * 5;
            let strong = index % 2 == 1 || index == 14;
            let cite = if strong { "Smith (1999)" } else { "Smith" };
            let sentence = if index % 4 < 2 {
                format!("{cite} supplies evidence for claim {index}.")
            } else {
                format!("作者引用 {cite} 论证命题 {index}。")
            };
            let background = if index == 1 {
                "The archive distinguishes two source series and tracks their coverage ".repeat(12)
            } else if index % 4 < 2 {
                "The appendix describes the sampling procedure in detail. ".repeat(12)
            } else {
                "附录详细说明了样本的收集程序和资料的整理步骤。".repeat(12)
            };
            lines[line - 2] = "Unrelated neighboring paragraph.".into();
            lines[line - 1] = format!("{background}{sentence} {background}");
            ranked.push((line, strong, sentence));
        }
        ranked.sort_by_key(|(_, strong, _)| !*strong);
        let candidates: Vec<_> = ranked.iter().map(|(line, strong, _)| {
            let clipped: String = lines[*line - 1].chars().take(240).collect();
            let mut hit = json!({ "line": line, "text": clipped, "heading": null, "anchor": null });
            if !*strong {
                hit["match"] = json!("surname");
            }
            hit
        }).collect();
        let plan = json!({ "list": "paper2026/1|a", "rows": [
            { "row": 1, "id": "smith1999", "entry": "Smith (1999). Bargaining over Contracts.",
              "surname": "Smith", "year": "1999", "title": "Bargaining over Contracts", "candidates": candidates },
            { "row": 2, "id": "jones2000", "entry": "Jones (2000). Wages.",
              "surname": "Jones", "year": "2000", "title": "Wages",
              "candidates": [{ "line": 175, "text": "Jones (2000) reports wages." }, { "line": 176 }] }
        ]});
        lines[174] = "Jones (2000) reports wages.".into();
        let book = cited_job_book(&lines.join("\n"), plan["rows"].clone());
        let job = json!({ "id": "t001", "rows": [1, 2] });
        let text = job_file(&cited_job_params(), &book, &plan, &job, None, false);
        let (row_text, truncation_row) = text.split_once("### 第 2 条").unwrap();
        assert!(row_text.contains("歧义"), "{row_text}");
        assert!(truncation_row.contains("截断"), "{truncation_row}");

        for (line, should_pass) in [(ranked[6].0, true), (ranked[8].0, true), (1, false)] {
            let item = json!({
                "row": 1, "short_title": "文献的用法", "relations": ["依赖"],
                "why": "本书引用这项研究。", "role": "它提供证据。", "relationship": "本书沿用其论证。",
                "locations": [{ "line": line, "use": "本书在此引用这项研究。" }]
            });
            let faults = item_faults(&book, &plan, &item, None);
            let c3_blocked = faults.iter().any(|(fault, blocking)| *blocking && fault.contains(" C3 "));
            assert_eq!(!c3_blocked, should_pass, "line {line}: {faults:?}");
        }

        let mut previous = 0;
        for (line, _, sentence) in &ranked[..6] {
            let position = row_text.find(sentence.as_str()).unwrap_or_else(|| panic!("missing excerpt at line {line}"));
            assert!(position > previous, "excerpt at line {line} is out of rank order");
            let label = row_text[..position].rsplit('\n').next().unwrap();
            let numbered = Regex::new(&format!(r"(?:^|[^0-9]){line}(?:[^0-9]|$)")).unwrap();
            assert!(numbered.is_match(label), "missing original line number {line}: {label}");
            previous = position;
        }
        assert!(row_text.lines().filter_map(|line| line.strip_prefix("- 第 ").and_then(|line| line.split_once('：')))
            .all(|(_, excerpt)| excerpt.split_once(" [").unwrap().0.chars().count() <= MAX_EXCERPT_CHARS));
        for (line, _, sentence) in &ranked[6..] {
            assert!(!row_text.contains(sentence.as_str()), "overflow line {line} includes an excerpt");
        }
        assert!(!row_text.contains("Unrelated neighboring paragraph."));
        assert!(!row_text.contains("The appendix describes the sampling procedure in detail. ".repeat(3).as_str()));
        assert!(!row_text.contains("附录详细说明了样本的收集程序和资料的整理步骤。".repeat(3).as_str()));

        let index = Regex::new(r"\b([0-9]+):(strong|surname|weak)\b").unwrap();
        let overflow: Vec<_> = index.captures_iter(row_text).map(|hit| {
            (hit[1].parse::<usize>().unwrap(), hit.get(2).unwrap().as_str() == "strong")
        }).collect();
        let expected: Vec<_> = ranked[6..].iter().map(|(line, strong, _)| (*line, *strong)).collect();
        assert_eq!(overflow, expected);
    }

    #[test]
    fn first_and_follow_up_prompts_limit_full_source_scans_to_flagged_rows() {
        for prompt in [PROMPT, NEXT_PROMPT] {
            assert!(["候选", "行窗", "原文窗口"].iter().any(|word| prompt.contains(*word)), "{prompt}");
            assert!(["仅", "只有", "只在", "只对"].iter().any(|word| prompt.contains(*word)), "{prompt}");
            for labels in [&["空", "没有", "无候选"][..], &["截断", "上限"][..], &["歧义", "不确定"][..]] {
                assert!(labels.iter().any(|label| prompt.contains(*label)), "{prompt}");
            }
            assert!(["全书原文", "全文", "完整原文"].iter().any(|word| prompt.contains(*word)), "{prompt}");
        }
    }

    #[test]
    fn precheck_uses_numbered_ranges_and_exact_year_free_surnames() {
        let source = "See [1–3].\n\n\nSee [[2]] and [9, pp. 2–3].\n\n\nSmith proposes a different explanation.\n\n\nSmithsonian collections illustrate the point.\n";
        let book = cited_job_book(source, json!([]));
        let plan = json!({ "list": "paper2026/1|a", "rows": [
            { "row": 1, "entry": "[2] Jones (2000). Collective Bargaining.", "surname": "Jones", "year": "2000", "title": "Collective Bargaining" },
            { "row": 2, "entry": "Smith (1999). Wage Adjustment.", "surname": "Smith", "year": "1999", "title": "Wage Adjustment" }
        ]});
        for (row, line, should_pass) in [(1, 1, true), (1, 4, false), (2, 7, true), (2, 10, false)] {
            let item = json!({
                "row": row, "short_title": "文献的用法",
                "why": "本书引用这项研究。", "role": "它提供了分析的起点。", "relationship": "本书沿用其论证。",
                "relations": ["依赖"], "locations": [{ "line": line, "use": "本书在此引用这项研究。" }]
            });
            let faults = item_faults(&book, &plan, &item, None);
            let has_c3 = faults.iter().any(|(fault, _)| fault.contains(" C3 "));
            assert_eq!(!has_c3, should_pass, "row {row}, line {line}: {faults:?}");
        }
    }

    #[test]
    fn numbered_windows_and_c3_share_parentheses_reference_words_and_math_exclusions() {
        let cases = [
            ("Earlier work (15) estimates the difference.", Some("(15)")),
            ("参见（15）。", Some("（15）")),
            ("See (12, 14–16, 19) for estimates.", Some("(12, 14–16, 19)")),
            ("See (14-16) for estimates.", Some("(14-16)")),
            ("See Ref. 15 for estimates.", Some("Ref. 15")),
            ("See Refs. 14, 15 for estimates.", Some("Refs. 14, 15")),
            ("See refs. 2, 9, and 15 for estimates.", Some("refs. 2, 9, and 15")),
            ("See (2, 9, and 15) for estimates.", Some("(2, 9, and 15)")),
            ("See reference 15 for estimates.", Some("reference 15")),
            ("See references 14–16 for estimates.", Some("references 14–16")),
            ("比较文献15的结果。", Some("文献15")),
            ("参见文献 14–16。", Some("文献 14–16")),
            ("参见文献 2、9 和 15。", Some("文献 2、9 和 15")),
            ("参见文献 2 与 15。", Some("文献 2 与 15")),
            ("参见文献 2 及 15。", Some("文献 2 及 15")),
            ("参见（2、9 及 15）。", Some("（2、9 及 15）")),
            ("参见参考文献 15。", Some("参考文献 15")),
            ("Estimated from $f(15)$ and $[15]$.", None),
            (r"Equation \tag{15} and equation \tag {(15)}.", None),
            ("See (2002), (0.003), (p. 15), (table 15), (fig. 15), (i), and (ii).", None),
            ("Compare (15, 24), ref. 15.7 and [p. 15].", None),
            ("See refs. 2, 15, and 24.", None),
        ];
        let rows = json!([{ "row": 1, "entry": "15. Miller (2001). Estimation.", "surname": "Miller",
            "year": "2001", "title": "Estimation" }]);
        let plan = json!({ "list": "paper2026/1|a", "rows": rows });
        for (line, expected) in cases {
            let mut book = cited_job_book(line, json!([]));
            book.max_ref = 23;
            let windows = citation_windows(line, Some("15"), &[], "", book.max_ref, &book.math[0]);
            assert_eq!(windows.len(), usize::from(expected.is_some()), "{line}");
            if let Some(span) = expected {
                assert_eq!(&line[windows[0].anchor.clone()], span, "{line}");
                assert_eq!(line[windows[0].span.clone()].trim(), line);
            }
            let item = json!({
                "row": 1, "short_title": "估算", "why": "沿用该估算方法。", "role": "提供估算方法。",
                "relationship": "本书沿用其方法。", "relations": ["依赖"],
                "locations": [{ "line": 1, "use": "本书在此沿用该方法。" }]
            });
            let faults = item_faults(&book, &plan, &item, None);
            assert_eq!(!faults.iter().any(|(fault, _)| fault.contains(" C3 ")), expected.is_some(), "{line}: {faults:?}");
        }
    }

    #[test]
    fn r6_letter_prefix_exemption_is_limited_to_generated_locations() {
        let titles = vec!["B. Do These Results Apply As Well to Large Stocks?".to_string()];
        let message = |line: &str| format!("uses `B` for `账面市值比`: {line}");
        for generated in [
            "引用处：B. Do These Results Apply As Well to Large Stocks?（共 1 处）",
            "- B. Do These Results Apply As Well to Large Stocks?（第 7 行）：作者比较了大股票。",
        ] {
            assert!(only_in_section_title(&message(generated), &titles), "{generated}");
        }
        for written in [
            "B.",
            "B. 比率上升。",
            "B. 比率见第 7 行）：作者比较了大股票。",
            "- B. Do These Results Apply As Well to Large Stocks?（第 7 行）：B. 比率上升。",
        ] {
            assert!(!only_in_section_title(&message(written), &titles), "{written}");
        }
    }

    #[test]
    fn numbered_bracket_citations_match_without_matching_pages() {
        let names_bracket_ref = |line, num| !numbered_reference_spans(line, num, 999, &[]).is_empty();
        assert_eq!(leading_bracket_ref("[1] BERGE, C.: Topological Spaces."), Some("1".into()));
        assert_eq!(leading_bracket_ref("1. BESSLER, S. A.: Theory."), Some("1".into()));
        assert_eq!(leading_bracket_ref("1970. Not a ref number."), None);
        assert_eq!(leading_bracket_ref("Smith (1999)."), None);
        assert!(names_bracket_ref(r"compact \[1, p. 69].", "1"));
        assert!(!names_bracket_ref(r"compact \[1, p. 69].", "69"));
        assert!(names_bracket_ref(r"measure \[9, p. 870; 19, p. 52]", "19"));
        assert!(!names_bracket_ref(r"measure \[9, p. 870; 19, p. 52]", "52"));
        assert!(names_bracket_ref(r"studies \[6,8,13]", "8"));
        assert!(names_bracket_ref(r"samples \[14 and 16]", "16"));
        assert!(!names_bracket_ref(r"see [[book/1|a]]", "1"));
        assert!(cited::cites_year("Hall (1999a, b) shows", "1999b"));
        assert!(cited::cites_year("Barro (1983a,b) finds", "1983b"));
        assert!(!cited::cites_year("Hall (1999a, c) shows", "1999b"));
        assert!(one_edit("gormely", "gormley"));
        assert!(!one_edit("gormely", "grmoley"));
    }
}
