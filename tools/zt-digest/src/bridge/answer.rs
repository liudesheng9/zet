//! `Test-BridgeAnswer` and `Sentence-Faults`: the BR1–BR9 checks of one judge answer (or of an
//! accepted selection) against a frozen plan or published report.

use super::{ceq, ceqv, cin, field_of, get, zt_check_json};
use crate::ps::{ps_array, ps_count, ps_items, s, truthy};
use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::LazyLock;

pub static NOTATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(符号表|notation)").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]\r\n]+)\]\]").unwrap());
static LINE_BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\r\n]").unwrap());
pub(super) static NOT_PLAIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[\r\n]|(?m)^\s*#|<!--|```|~~~|(?i:<(?:figure|div|script|svg|table)\b)").unwrap());
static DRAFT_FAULT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^bridge-draft (L1|L2|R2|R3|R4|R5|R6|R7|R9) ").unwrap());

const UNIT_FORMS: &[&str] = &["definition", "axiom", "theorem", "proposition", "lemma", "corollary"];

/// `$kindWords`: the kind word of a Bridge sentence and its Relation kind.
pub fn kind_of(word: &str) -> &'static str {
    match word {
        "对应" | "类比" => "corresponds",
        "对照" | "区别" => "contrasts",
        "例示" | "印证" | "案例" => "illustrates",
        "放宽" | "推广" => "relaxes",
        "反驳" | "批评" => "objects",
        "依赖" | "基于" => "rests-on",
        "特例" => "specializes",
        _ => "",
    }
}

/// `Unit-Head`: the Model Card of a mathematical unit.
pub fn unit_head(card: &Value) -> bool {
    ceq(get(card, "type"), "model") && !truthy(get(card, "facet")) && cin(get(card, "form"), UNIT_FORMS)
}

/// `Carrier-Allowed`.
pub(super) fn carrier_allowed(card: &Value) -> bool {
    ceq(get(card, "workspace"), "agent")
        && ceq(get(card, "kind"), "regular")
        && cin(get(card, "category"), &["idea", "event", "finding", "model"])
        && !truthy(get(card, "facet"))
        && !ceq(get(card, "form"), "theory")
        && !NOTATION.is_match(&s(get(card, "title")))
}

/// What `Test-BridgeAnswer` returns.
pub struct Checked {
    pub faults: Vec<String>,
    pub advisories: Vec<String>,
    pub proposals: Vec<Value>,
    pub none: Vec<Value>,
}

#[derive(Default)]
pub(super) struct SentenceCheck {
    pub blocking: Vec<String>,
    pub advisories: Vec<String>,
}

/// The checker emits `<address> <rule> [(advisory) ]<message>`.
pub(super) fn checker_advisory(line: &str) -> bool {
    line.splitn(3, ' ').nth(2).is_some_and(|message| message.starts_with("(advisory) "))
}

fn classify_sentence_lines(lines: Vec<String>) -> SentenceCheck {
    let mut check = SentenceCheck::default();
    for line in lines {
        if DRAFT_FAULT.is_match(&line) {
            if checker_advisory(&line) {
                check.advisories.push(line);
            } else {
                check.blocking.push(line);
            }
        }
    }
    check
}

fn contains(list: &[Value], value: &str) -> bool {
    list.iter().any(|item| ceq(item, value))
}

/// `Sentence-Faults`: the Card checks of the Bridge sentence as a draft Card (with the term
/// table of the carrier's model setting, else of the carrier's book), as `bridge-draft` fault
/// lines. Sets `term_check` on the Bridge.
pub(super) fn sentence_faults(bridge: &mut Map<String, Value>, plan: &Value) -> Result<SentenceCheck> {
    let sentence = bridge.get("sentence").cloned().unwrap_or(Value::Null);
    let target = bridge.get("target").cloned().unwrap_or(Value::Null);
    let mut entries = vec![json!({
        "address": "bridge-draft", "title": "跨书关联", "body": sentence, "category": "idea", "parent": "",
        "links": [target.clone()], "kinds": [target]
    })];
    let cards = get(plan, "cards");
    let carrier = cards.get(s(bridge.get("carrier").unwrap_or(&Value::Null))).unwrap_or(&Value::Null);
    let has_terms = |at: &str| !at.is_empty() && cards.get(at).is_some_and(|c| s(get(c, "body")).contains("术语表"));
    let mut at = super::model_setting(super::frozen_model(plan, carrier)).to_owned();
    if !has_terms(&at) {
        at = String::new();
    }
    let book = get(carrier, "book");
    if at.is_empty() && truthy(book) && get(plan, "term_tables").get(s(book)).is_some() {
        at = s(&plan["term_tables"][s(book)]);
    }
    let mut setting = String::new();
    if has_terms(&at) {
        setting = at.clone();
        let card = &cards[&at];
        entries.push(json!({ "address": at, "title": get(card, "title"), "body": get(card, "body"), "category": "terms" }));
    }
    bridge.insert("term_check".into(), json!(if setting.is_empty() { "unavailable" } else { "passed" }));
    #[cfg(test)]
    if let Some(lines) = TEST_SENTENCE_LINES.with(|lines| lines.borrow().clone()) {
        return Ok(classify_sentence_lines(lines));
    }
    let lines = zt_check_json(entries, &setting)?;
    Ok(classify_sentence_lines(lines))
}

#[cfg(test)]
thread_local! {
    static TEST_SENTENCE_LINES: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(super) fn with_sentence_lines<T>(lines: &[&str], check: impl FnOnce() -> T) -> T {
    struct Reset(Option<Vec<String>>);
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_SENTENCE_LINES.with(|lines| lines.replace(self.0.take()));
        }
    }
    let _reset = Reset(TEST_SENTENCE_LINES.with(|slot| slot.replace(Some(lines.iter().map(|s| s.to_string()).collect()))));
    check()
}

/// `Test-BridgeAnswer`: the faults of one answer, and its proposals and none reasons when its
/// envelope holds.
pub fn test_answer(answer: &Value, plan: &Value, assignment: &Value) -> Result<Checked> {
    let mut faults: Vec<String> = Vec::new();
    let mut advisories = Vec::new();
    let mut proposals: Vec<Map<String, Value>> = Vec::new();
    let mut none: Vec<Value> = Vec::new();
    let envelope = match answer.as_object() {
        None => false,
        Some(m) => {
            ["schema", "plan_id", "job", "sources"].iter().all(|k| m.contains_key(*k))
                && (m["schema"].is_i64() || m["schema"].is_u64())
                && m["schema"].as_i64() == Some(1)
                && ceqv(&m["plan_id"], get(plan, "plan_id"))
                && ceqv(&m["job"], get(assignment, "id"))
                && m["sources"].is_array()
        }
    };
    if !envelope {
        return Ok(Checked { faults: vec!["BR1 invalid answer envelope, schema, plan, or job".into()], advisories, proposals: Vec::new(), none: Vec::new() });
    }
    let assigned = ps_array(get(assignment, "sources"));
    let cards = get(plan, "cards");
    let key = get(plan, "citation_key");
    let books = ps_array(&plan["options"]["books"]);
    let mut seen: HashSet<String> = HashSet::new();
    let mut pairs: HashSet<String> = HashSet::new();
    let mut envelope_ok = true;
    for result in ps_items(&answer["sources"]) {
        let valid = match result.as_object() {
            None => false,
            Some(m) => {
                ["source", "bridges", "none"].iter().all(|k| m.contains_key(*k))
                    && m["source"].is_string()
                    && assigned.iter().any(|a| ceqv(&m["source"], a))
                    && seen.insert(s(&m["source"]))
                    && m["bridges"].is_array()
                    && m["none"].is_string()
            }
        };
        if !valid {
            faults.push("BR1 invalid, unassigned, or repeated source result".into());
            envelope_ok = false;
            continue;
        }
        let source = s(&result["source"]);
        let reason = s(&result["none"]);
        let bridges = ps_items(&result["bridges"]);
        if bridges.is_empty() {
            if reason.trim().is_empty() || LINE_BREAK.is_match(&reason) {
                faults.push(format!("BR8 {source} needs a one-line none reason"));
            } else {
                none.push(json!({ "source": source, "why": reason }));
            }
            continue;
        }
        if !reason.is_empty() || bridges.len() > 2 {
            faults.push(format!("BR6 {source} needs one or two Bridges and an empty none"));
            continue;
        }
        let source_plan = ps_items(get(plan, "sources")).into_iter().find(|p| ceq(get(p, "address"), &source)).unwrap_or(Value::Null);
        let candidates = ps_items(get(&source_plan, "candidates"));
        let supports = |at: &str, direction: &str| candidates.iter().any(|candidate| {
            ceq(&candidate["address"], at) && (plan["schema"] != 2 || candidate["direction"].as_str()
                .is_none_or(|directions| directions.split(',').any(|name| name == direction)))
        });
        for answer_bridge in bridges {
            let start = faults.len();
            let Some(m) = answer_bridge.as_object() else {
                faults.push(format!("BR1 {source} Bridge is not an object"));
                continue;
            };
            let mut fields_ok = true;
            for name in ["carrier", "target", "word", "sentence", "why"] {
                if !matches!(m.get(name), Some(Value::String(t)) if !t.trim().is_empty()) {
                    faults.push(format!("BR8 {source} invalid {name}"));
                    fields_ok = false;
                }
            }
            if !fields_ok {
                continue;
            }
            let text = |name: &str| s(&m[name]);
            let (carrier_at, target_at, word, sentence, why) = (text("carrier"), text("target"), text("word"), text("sentence"), text("why"));
            let mut bridge = Map::new();
            for (k, v) in [("source", &source), ("carrier", &carrier_at), ("target", &target_at), ("word", &word), ("sentence", &sentence), ("why", &why)] {
                bridge.insert(k.into(), json!(v));
            }
            let new = carrier_at == source && supports(&target_at, "new");
            let earlier = target_at == source && supports(&carrier_at, "earlier");
            if !new && !earlier {
                faults.push(format!("BR2 {source} pair is not a supplied candidate in either direction"));
            }
            let (Some(carrier), Some(target)) = (cards.get(&carrier_at), cards.get(&target_at)) else {
                faults.push(format!("BR3 {source} endpoint snapshot missing"));
                continue;
            };
            if !carrier_allowed(carrier)
                || !cin(get(target, "category"), &["idea", "event", "finding", "model", "part"])
                || !ceq(get(target, "kind"), "regular")
                || ceq(get(target, "form"), "theory")
                || NOTATION.is_match(&s(get(target, "title")))
            {
                faults.push(format!("BR3 {source} ineligible carrier or target"));
            }
            let source_card = cards.get(&source).unwrap_or(&Value::Null);
            if !ceq(get(source_card, "workspace"), "agent") || !ceqv(get(source_card, "book"), key) || (new && ceqv(get(target, "book"), key)) {
                faults.push(format!("BR3 {source} endpoint is not outside the selected source book"));
            }
            let other = if new { target } else { carrier };
            if ps_count(&plan["options"]["books"]) > 0
                && (!truthy(get(other, "book")) || !books.iter().any(|b| ceqv(get(other, "book"), b)))
            {
                faults.push(format!("BR3 {source} endpoint is outside the target-book filter"));
            }
            let renewal = &plan["renewal"];
            if !renewal.is_null()
                && !ps_items(&renewal["judge_sources"]).iter().any(|p| ceq(get(p, "address"), &source))
                && !ps_items(&renewal["proposals"]).iter().any(|p| {
                    ceq(get(p, "source"), &source) && ceq(get(p, "carrier"), &carrier_at) && ceq(get(p, "target"), &target_at)
                })
            {
                faults.push(format!("BR2 {source} pair or direction was not selected for renewal"));
            }
            bridge.insert("section".into(), json!(if new { "new" } else { "earlier" }));
            let kind = kind_of(&word);
            bridge.insert("kind".into(), json!(kind));
            if kind.is_empty() {
                faults.push(format!("BR4 {source} unknown kind word"));
            }
            let carrier_model = ceq(get(carrier, "type"), "model");
            if carrier_model && truthy(get(target, "facet")) {
                faults.push(format!("BR4 {source} a Model Card cannot take in a Model part through a Bridge"));
            }
            if carrier_model && (word == "印证" || word == "案例") {
                faults.push(format!("BR4 {source} a Model Card carrier takes no evidence word (印证, 案例)"));
            }
            if kind == "rests-on" && (truthy(get(target, "facet")) || (carrier_model && !unit_head(target))) {
                faults.push(format!("BR4 {source} invalid rests-on boundary"));
            }
            if kind == "specializes" && (!ceq(get(carrier, "form"), "definition") || !ceq(get(target, "form"), "definition")) {
                faults.push(format!("BR4 {source} specialization requires two Definition heads"));
            }
            if earlier
                && (!unit_head(target)
                    || !cin(get(carrier, "type"), &["idea", "model"])
                    || !truthy(get(carrier, "book"))
                    || ceqv(get(carrier, "book"), key)
                    || !(word == "依赖" || word == "基于"))
            {
                faults.push(format!("BR4 {source} invalid earlier-carrier exception"));
            }
            let links: Vec<_> = LINK.captures_iter(&sentence).collect();
            let placed = Regex::new(&format!(r"{}\s*\[\[{}\]\]", regex::escape(&word), regex::escape(&target_at))).map(|r| r.is_match(&sentence)).unwrap_or(false);
            if links.len() != 1 || links[0][1] != *target_at || !placed {
                faults.push(format!("BR5 {source} needs exactly one correctly targeted Link immediately after its kind word"));
            }
            let pair = format!("{carrier_at}\0{target_at}");
            if pairs.contains(&format!("{target_at}\0{carrier_at}")) {
                faults.push(format!("BR6 {source} the reverse pair is already proposed: one relation per pair of Cards"));
            }
            if !pairs.insert(pair) {
                faults.push(format!("BR6 {source} repeated directed pair"));
                // A conflicting second sentence cannot silently leave the first executable.
                let mut i = proposals.len();
                while i > 0 {
                    i -= 1;
                    let prior = Value::Object(proposals[i].clone());
                    if field_of(&prior, "carrier") == carrier_at
                        && field_of(&prior, "target") == target_at
                        && (field_of(&prior, "word") != word || field_of(&prior, "sentence") != sentence)
                    {
                        proposals.remove(i);
                    }
                }
            }
            if contains(&ps_array(get(carrier, "links")), &target_at) || contains(&ps_array(get(target, "links")), &carrier_at) {
                faults.push(format!("BR7 {source} pair is already linked"));
            }
            if NOT_PLAIN.is_match(&sentence) || NOT_PLAIN.is_match(&why) {
                faults.push(format!("BR8 {source} sentence and why must be plain single lines"));
            }
            if faults.len() == start {
                let check = sentence_faults(&mut bridge, plan)?;
                faults.extend(check.blocking.into_iter().map(|line| format!("BR9 {source} {line}")));
                advisories.extend(check.advisories.into_iter().map(|line| format!("BR9 {source} {line}")));
            }
            if faults.len() == start {
                proposals.push(bridge);
            }
        }
    }
    if seen.len() != ps_count(get(assignment, "sources")) {
        faults.push("BR1 every assigned source must appear exactly once".into());
        envelope_ok = false;
    }
    Ok(Checked {
        faults,
        advisories,
        proposals: if envelope_ok { proposals.into_iter().map(Value::Object).collect() } else { Vec::new() },
        none: if envelope_ok { none } else { Vec::new() },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(at: &str, book: &str, kind_type: &str, category: &str, form: &str, facet: &str) -> Value {
        json!({ "address": at, "workspace": "agent", "kind": "regular", "type": kind_type, "category": category, "book": book,
                "form": form, "facet": facet, "title": "可独立理解的卡片", "body": "卡片正文。", "links": [] })
    }

    fn plan() -> Value {
        let mut cards = Map::new();
        cards.insert("0/1".into(), card("0/1", "New2026", "idea", "idea", "", ""));
        cards.insert("0/2".into(), card("0/2", "New2026", "model", "model", "", ""));
        cards.insert("Old/1|a".into(), card("Old/1|a", "Old", "idea", "idea", "", ""));
        cards.insert("Old/1|c".into(), card("Old/1|c", "Old", "model", "part", "", "推导"));
        json!({ "plan_id": "p-1", "citation_key": "New2026", "options": { "books": [] }, "cards": cards, "term_tables": {},
                "sources": [{ "address": "0/1", "candidates": [{ "address": "Old/1|a" }, { "address": "Old/1|c" }] },
                            { "address": "0/2", "candidates": [{ "address": "Old/1|c" }] }] })
    }

    fn one(source: &str, carrier: &str, target: &str, word: &str, sentence: &str) -> Value {
        json!({ "schema": 1, "plan_id": "p-1", "job": "br-001", "sources": [{ "source": source, "none": "",
                "bridges": [{ "carrier": carrier, "target": target, "word": word, "sentence": sentence, "why": "两张卡讨论相同的机制。" }] }] })
    }

    fn faults(answer: &Value, sources: &[&str]) -> Vec<String> {
        let assignment = json!({ "id": "br-001", "sources": sources });
        test_answer(answer, &plan(), &assignment).unwrap().faults
    }

    #[test]
    fn sentence_check_matches_offline_blocking_and_advisory_lines() {
        let reference = tempfile::tempdir().unwrap();
        let path = reference.path().join("draft.json").display().to_string();
        let setting = "New2026/terms";
        let terms = "术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 清算 | 卖资产 | 变现 | §1 |\n";
        let sentence = "对应 [[Old/1|a]]：双方卖资产；双方买资产。";
        let table = json!({"address":setting, "title":"设定", "body":terms, "category":"terms"});
        super::super::canon::save_json(&path, &json!([
            {"address":"bridge-draft", "title":"跨书关联", "body":sentence, "category":"idea",
             "parent":"", "links":["Old/1|a"], "kinds":["Old/1|a"]},
            table,
        ])).unwrap();
        let args = crate::check::Check { json: path, setting: setting.into(), ..Default::default() }.args();
        let expected = classify_sentence_lines(crate::check::run_lines_offline(&args).unwrap());
        assert!(expected.blocking.iter().any(|line| line.starts_with("bridge-draft R3 ")));
        assert!(expected.advisories.iter().any(|line| line.starts_with("bridge-draft R6 (advisory) ")));

        let mut plan = plan();
        plan["cards"][setting] = table;
        plan["term_tables"]["New2026"] = json!(setting);
        let mut bridge = json!({"carrier":"0/1", "target":"Old/1|a", "sentence":sentence}).as_object().unwrap().clone();
        let checked = sentence_faults(&mut bridge, &plan).unwrap();
        assert_eq!(checked.blocking, expected.blocking);
        assert_eq!(checked.advisories, expected.advisories);
        assert_eq!(bridge["term_check"], "passed");
    }

    #[test]
    fn schema_two_term_check_uses_the_model_setting_then_the_carriers_table() {
        let mut plan = plan();
        let carrier = "Old/1|a";
        let target = "0/2";
        let setting = "Old/1|a|a";
        let fallback = "Old/1|t";
        plan["schema"] = json!(2);
        plan["cards"][carrier]["model_ref"] = json!(carrier);
        plan["model_shapes"] = json!({(carrier):{"head":carrier,"members":[setting],"faults":[],"setting":setting}});
        plan["term_tables"] = json!({"Old":fallback});
        plan["cards"][setting] = json!({"body":"术语表"});
        plan["cards"][fallback] = json!({"body":"一般说明"});
        let mut bridge = json!({"carrier":carrier, "target":target, "sentence":"依赖 [[0/2]]：两处使用同一定义。"})
            .as_object().unwrap().clone();
        let check = |bridge: &mut Map<String, Value>, plan: &Value| {
            with_sentence_lines(&[], || sentence_faults(bridge, plan)).unwrap();
            bridge["term_check"].clone()
        };
        assert_eq!(check(&mut bridge, &plan), "passed");
        plan["cards"][setting]["body"] = json!("缺少术语证据");
        assert_eq!(check(&mut bridge, &plan), "unavailable");
        plan["cards"][fallback]["body"] = json!("术语表");
        assert_eq!(check(&mut bridge, &plan), "passed");
    }

    #[test]
    fn r6_advice_admits_a_proposal_and_only_a_severity_prefix_counts() {
        let assignment = json!({"id":"br-001", "sources":["0/1"]});
        let answer = one("0/1", "0/1", "Old/1|a", "对应", "对应 [[Old/1|a]]：两张卡解释同一项价格机制。");
        for (line, advisory) in [
            ("bridge-draft R6 (advisory) uses another term", true),
            ("bridge-draft R6 uses another term", false),
            ("bridge-draft R6 uses another term: sentence (advisory) text", false),
        ] {
            let check = with_sentence_lines(&[line], || test_answer(&answer, &plan(), &assignment)).unwrap();
            assert_eq!(check.proposals.len(), advisory as usize, "{:?}", check.faults);
            assert_eq!(check.faults.len(), (!advisory) as usize);
            assert_eq!(check.advisories.len(), advisory as usize);
        }
    }

    #[test]
    fn envelopes_and_rules_before_the_card_check() {
        assert_eq!(faults(&json!({ "schema": 1.0, "plan_id": "p-1", "job": "br-001", "sources": [] }), &["0/1"]), vec!["BR1 invalid answer envelope, schema, plan, or job"]);
        assert_eq!(faults(&json!({ "schema": 1, "plan_id": "p-1", "job": "br-001", "sources": [] }), &["0/1"]), vec!["BR1 every assigned source must appear exactly once"]);
        let no_reason = json!({ "schema": 1, "plan_id": "p-1", "job": "br-001", "sources": [{ "source": "0/1", "bridges": [], "none": " " }] });
        assert_eq!(faults(&no_reason, &["0/1"]), vec!["BR8 0/1 needs a one-line none reason"]);
        let f = faults(&one("0/1", "0/1", "Old/1|c", "依赖", "依赖 [[Old/1|c]]：理由。"), &["0/1"]);
        assert_eq!(f, vec!["BR4 0/1 invalid rests-on boundary"]);
        let f = faults(&one("0/2", "0/2", "Old/1|c", "对应", "对应 [[Old/1|c]]：理由。"), &["0/2"]);
        assert_eq!(f, vec!["BR4 0/2 a Model Card cannot take in a Model part through a Bridge"]);
        let f = faults(&one("0/1", "0/1", "Old/1|a", "引出", "对应 [[Old/1|a]] [[0/2]]"), &["0/1"]);
        assert_eq!(
            f,
            vec![
                "BR4 0/1 unknown kind word",
                "BR5 0/1 needs exactly one correctly targeted Link immediately after its kind word"
            ]
        );
        let f = faults(&one("0/1", "0/1", "9/9", "对应", "对应 [[9/9]]：理由。"), &["0/1"]);
        assert_eq!(f, vec!["BR2 0/1 pair is not a supplied candidate in either direction", "BR3 0/1 endpoint snapshot missing"]);
        let f = faults(&one("0/1", "0/1", "Old/1|a", "对应", "对应 [[Old/1|a]]：<div>理由</div>"), &["0/1"]);
        assert_eq!(f, vec!["BR8 0/1 sentence and why must be plain single lines"]);
    }
}
