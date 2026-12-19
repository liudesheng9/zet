//! The apply half of the Bridge compiler: `Current-Context` (the Cards an apply touches, read
//! fast), `Selection-States`, `Verify-Attempt`, and `Apply-Selected` (the journal in state.json,
//! guarded edits in one batch and one read after all writes).

use super::canon::{self, sort_unique_cs};
use super::{Bridge, body_text, ceq, ceqv, cin, endpoint, field_of, get, message, zt_check_json};
use crate::audit::book_of::{self, BookIndex};
use crate::calls;
use crate::ps::{self, ps_array, ps_items, s, truthy};
use anyhow::{Context as _, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use zt_check::mcp::{reply_error, reply_text};
use zt_check::text::{TitleMode, split_card_text};

static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^before L[12]\b").unwrap());
static AFTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^after L[12]\b").unwrap());
static BEFORE_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^before ").unwrap());
static AFTER_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^after ").unwrap());

/// What `Current-Context` returns.
pub(super) struct Context {
    pub index: BookIndex,
    /// address -> get_tree summary.
    pub summaries: HashMap<String, Value>,
    /// Canonical address to the fenced text projection and any needed model facts.
    pub cards: HashMap<String, Value>,
    revision: u64,
    archive_identity: Value,
}

impl Context {
    pub(super) fn check_archive(&self, published: &Value) -> Result<()> {
        let identity = &published["read_coverage"]["archive_identity"];
        if !identity.is_null() && identity["id"] != self.archive_identity["id"] {
            bail!("Bridge report belongs to a different archive");
        }
        Ok(())
    }
}

/// The ids of an attempt (`$attempt.ids`).
fn ids_of(attempt: &Value) -> Vec<String> {
    ps_items(get(attempt, "ids")).iter().map(s).collect()
}

/// `Expected-Fingerprint`: the intended fingerprint of the last verified attempt on the Card,
/// else its snapshot's.
fn expected_fingerprint(snapshot: &Value, attempts: &[Value]) -> Value {
    let address = get(snapshot, "address");
    match attempts.iter().filter(|a| ceqv(get(a, "carrier"), address) && ceq(get(a, "status"), "verified")).last() {
        Some(a) => get(a, "intended_fingerprint").clone(),
        None => get(snapshot, "fingerprint").clone(),
    }
}

/// `Expected-Book`.
fn expected_book(snapshot: &Value, attempts: &[Value]) -> Value {
    let address = get(snapshot, "address");
    match attempts
        .iter()
        .filter(|a| ceqv(get(a, "carrier"), address) && ceq(get(a, "status"), "verified") && a.get("intended_book").is_some())
        .last()
    {
        Some(a) => get(a, "intended_book").clone(),
        None => get(snapshot, "book").clone(),
    }
}

/// `Body-Fingerprint`: the fingerprint the snapshot would have with `body`.
fn body_fingerprint(snapshot: &Value, body: &str) -> String {
    let mut values: Vec<Value> = ["workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title"].iter().map(|k| get(snapshot, k).clone()).collect();
    values.push(json!(body_text(&json!(body))));
    format!("sha256:{}", canon::hash_value(&Value::Array(values)))
}

/// `Model-Shape`: the members of a Card's model and its build faults.
fn model_shape(model: &Value) -> Value {
    if !truthy(model) {
        return json!({ "members": [], "faults": [] });
    }
    let members = sort_unique_cs(ps_array(get(model, "parts")).iter().map(|p| field_of(p, "address")));
    let mut faults: Vec<String> = Vec::new();
    for kind in ["closure", "reach_in", "forward", "unanchored", "beyond_level"] {
        for fault in ps_array(&model["build"][kind]) {
            if fault.is_null() {
                continue;
            }
            faults.push(format!("{kind}|{}|{}|{}|{}", field_of(&fault, "from"), field_of(&fault, "to"), field_of(&fault, "unit"), field_of(&fault, "address")));
        }
    }
    json!({ "members": members, "faults": faults })
}

/// `@($value.Keys)`: an object's keys; anything else is one null.
fn keys_of(value: &Value) -> Value {
    match value {
        Value::Object(map) => json!(map.keys().collect::<Vec<_>>()),
        _ => json!([null]),
    }
}

/// `$object.($name)`: a property, its name compared without case.
fn property<'a>(value: &'a Value, name: &str) -> &'a Value {
    match value.as_object() {
        Some(map) => map.get(name).or_else(|| map.iter().find(|(k, _)| k.to_lowercase() == name.to_lowercase()).map(|(_, v)| v)).unwrap_or(&Value::Null),
        None => &Value::Null,
    }
}

pub(super) fn directed_relation(carrier: &Value, pair: &Value) -> bool {
    let target = field_of(pair, "target");
    pair["kind"].is_string()
        && ps_array(&carrier["links"]).iter().any(|link| ceq(link, &target))
        && ceqv(property(&carrier["kinds"], &target), &pair["kind"])
}

fn revalidate_verified(state: &mut Value, proposals: &[Value], ctx: &Context) {
    for proposal in proposals {
        let id = field_of(proposal, "id");
        let carrier = field_of(proposal, "carrier");
        let target = field_of(proposal, "target");
        let live_endpoint = |at: &str| ctx.cards.get(at).is_some_and(|card| ceq(&card["address"], at));
        let live_relation = live_endpoint(&carrier) && live_endpoint(&target)
            && ctx.summaries.get(&carrier).is_some_and(|card| directed_relation(card, proposal));
        let outcome = &mut state["outcomes"][&id];
        if outcome["status"] == "verified" && !live_relation {
            outcome["status"] = json!("stale");
            outcome["detail"] = json!("The previously verified directed Link or Relation kind changed.");
        }
    }
}

fn require_card_identity(current: &Value, selected_id: &Value, at: &str) -> Result<()> {
    if !ceq(&current["address"], at) || !selected_id.is_string() || current["card_id"] != *selected_id {
        bail!("changed endpoint {at} identity");
    }
    Ok(())
}

fn confirm_intent(attempt: &Value, published: &Value, ctx: &Context) -> Result<Value> {
    let carrier = field_of(attempt, "carrier");
    let card = ctx.cards.get(&carrier).context("written carrier cannot be reread")?;
    let current = endpoint(card, &ctx.index);
    let saved_id = &attempt["edit"]["arguments"]["card_id"];
    let selected_id = &published["cards"][&carrier]["card_id"];
    require_card_identity(&current, if saved_id.is_null() { selected_id } else { saved_id }, &carrier)?;
    if selected_id.is_string() {
        require_card_identity(&current, selected_id, &carrier)?;
    }
    if !ceqv(&current["body"], &attempt["intended_body"])
        || !ceqv(&current["fingerprint"], &attempt["intended_fingerprint"])
    {
        bail!("persisted carrier differs from saved intent");
    }
    Ok(current)
}

fn confirmed_intents(state: &Value, indices: &[usize], published: &Value, ctx: &Context) -> HashMap<String, Value> {
    indices.iter().filter_map(|&i| {
        let current = confirm_intent(&state["attempts"][i], published, ctx).ok()?;
        Some((field_of(&current, "address"), current["fingerprint"].clone()))
    }).collect()
}

impl Bridge {
    /// Read one coherent archive view. get_cards reports absent endpoints explicitly.
    pub(super) fn current_context(&mut self, addresses: &[String]) -> Result<Context> {
        super::retry_view(|archive_id| self.read_current_context(addresses, archive_id))
    }

    fn read_current_context(&mut self, addresses: &[String], archive_id: &mut Option<String>) -> Result<Context> {
        let fence = self.read_fence()?;
        fence.pin(archive_id)?;
        let trees = self.list_trees(&fence)?;
        let reads = self.read_endpoints(addresses, &fence, false, true)?;
        let known: HashSet<&str> = trees.iter().filter_map(|tree| tree["tree"].as_str()).collect();
        let wanted = sort_unique_cs(reads.iter().filter_map(|card| card["tree"].as_str())
            .filter(|tree| known.contains(tree)).map(str::to_string));
        let summaries = self.read_trees(&wanted.iter().map(String::as_str).collect::<Vec<_>>(), &fence)?;
        self.close_fence(&fence)?;
        let index = book_of::book_index(&trees, &summaries);
        let by_address = summaries.into_iter().map(|card| (field_of(&card, "address"), card)).collect();
        let cards = reads.into_iter().map(|card| (field_of(&card, "requested"), card)).collect();
        Ok(Context { index, summaries: by_address, cards, revision: fence.revision, archive_identity: fence.identity })
    }

    /// `Selection-States`: per accepted Bridge, ready, stale, already_linked, or verified.
    pub(super) fn selection_states(&self, chosen: &[Value], published: &Value, state: &Value, ctx: &Context) -> Vec<Value> {
        let attempts = ps_items(get(state, "attempts"));
        let outcomes = get(state, "outcomes");
        let snapshots = get(published, "cards");
        let mut results = Vec::new();
        for bridge in chosen {
            let (carrier, target) = (field_of(bridge, "carrier"), field_of(bridge, "target"));
            let mut status = "ready".to_string();
            let mut detail = String::new();
            let mut expected: HashMap<String, Value> = HashMap::new();
            let mut actual: HashMap<String, Value> = HashMap::new();
            for address in [&carrier, &target] {
                let Some(card) = ctx.cards.get(address) else {
                    status = "stale".into();
                    detail = format!("missing endpoint {address}");
                    continue;
                };
                let snapshot = snapshots.get(address).cloned().unwrap_or(Value::Null);
                let now = endpoint(card, &ctx.index);
                if !ceq(get(&now, "address"), address)
                    || (snapshot.get("card_id").is_some() && snapshot["card_id"] != now["card_id"])
                {
                    status = "stale".into();
                    detail = format!("changed endpoint {address} identity");
                }
                for name in ["workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title"] {
                    if !ceqv(get(&now, name), get(&snapshot, name)) {
                        status = "stale".into();
                        detail = format!("changed endpoint {address} {name}");
                    }
                }
                if !ceqv(get(&now, "book"), &expected_book(&snapshot, &attempts)) {
                    status = "stale".into();
                    detail = format!("changed endpoint {address} book");
                }
                expected.insert(address.clone(), snapshot);
                actual.insert(address.clone(), now);
            }
            let outcome = |status: &str, detail: &str| {
                json!({ "id": get(bridge, "id"), "source": get(bridge, "source"), "carrier": get(bridge, "carrier"), "target": get(bridge, "target"), "status": status, "detail": detail })
            };
            if status == "stale" {
                results.push(outcome(&status, &detail));
                continue;
            }
            let verified = |id: &str| outcomes.get(id).is_some_and(|o| ceq(get(o, "status"), "verified"))
                || attempts.iter().any(|a| a["status"] == "verified" && ids_of(a).iter().any(|saved| saved == id));
            let id = field_of(bridge, "id");
            let journal = verified(&id);
            let known_pair = ps_items(get(published, "proposals"))
                .iter()
                .any(|p| verified(&field_of(p, "id")) && field_of(p, "carrier") == carrier && field_of(p, "target") == target);
            let linked = ps_array(get(&actual[&carrier], "links")).iter().any(|l| ceq(l, &target))
                || ps_array(get(&actual[&target], "links")).iter().any(|l| ceq(l, &carrier));
            if journal {
                if ctx.summaries.get(&carrier).is_some_and(|card| directed_relation(card, bridge)) {
                    status = "verified".into();
                    detail = outcomes.get(&id)
                        .filter(|outcome| outcome["status"] == "verified")
                        .and_then(|outcome| outcome["detail"].as_str())
                        .filter(|detail| !detail.is_empty())
                        .unwrap_or("Previously verified accepted paragraph.")
                        .to_owned();
                } else {
                    status = "stale".into();
                    detail = "The previously verified directed Link or Relation kind changed.".into();
                }
            } else if linked && !known_pair {
                status = "already_linked".into();
                detail = "An existing Link is preserved; this is not evidence of an applied explanation.".into();
            } else {
                for address in [&carrier, &target] {
                    if !ceqv(get(&actual[address], "fingerprint"), &expected_fingerprint(&expected[address], &attempts)) {
                        status = "stale".into();
                        detail = format!("changed body or endpoint {address}");
                    }
                }
            }
            results.push(outcome(&status, &detail));
        }
        results
    }

    /// `Verify-Attempt`: the persisted carrier, its Relations, the Reverse links, the Card checks,
    /// and the model boundaries. Returns the carrier's inferred book (`intended_book`).
    fn verify(
        &self, attempt: &Value, published: &Value, attempts: &[Value], ctx: &Context,
        confirmed: &HashMap<String, Value>,
    ) -> Result<Value> {
        ctx.check_archive(published)?;
        let carrier = field_of(attempt, "carrier");
        let current = confirm_intent(attempt, published, ctx)?;
        let cards = get(published, "cards");
        let before = cards.get(&carrier).cloned().unwrap_or(Value::Null);
        let after_kinds = match ctx.summaries.get(&carrier).map(|c| get(c, "kinds")) {
            Some(Value::Object(map)) => json!(map.keys().collect::<Vec<_>>()),
            _ => json!([null]),
        };
        let drafts = json!([
            { "address": "before", "title": get(&before, "title"), "body": get(&before, "body"), "category": "idea", "parent": "",
              "links": ps_array(get(&before, "links")), "kinds": keys_of(get(&before, "kinds")) },
            { "address": "after", "title": get(&current, "title"), "body": get(&current, "body"), "category": "idea", "parent": "",
              "links": ps_array(get(&current, "links")), "kinds": after_kinds },
        ]);
        let file = std::path::Path::new(&self.work).join("tmp").join(format!("changed-card-{}.json", std::process::id())).display().to_string();
        canon::save_json(&file, &drafts)?;
        let checks = zt_check_json(&file, "")?;
        let old: Vec<String> = checks.iter().filter(|l| BEFORE.is_match(l)).map(|l| BEFORE_PREFIX.replace(l, "").into_owned()).collect();
        for fault in checks.iter().filter(|l| AFTER.is_match(l)).map(|l| AFTER_PREFIX.replace(l, "").into_owned()) {
            if !old.contains(&fault) {
                bail!("new changed-Card fault: {fault}");
            }
        }
        let proposals = ps_items(get(published, "proposals"));
        for id in ids_of(attempt) {
            let bridge = proposals.iter().find(|p| ceq(get(p, "id"), &id)).cloned().unwrap_or(Value::Null);
            let target_at = field_of(&bridge, "target");
            let Some(target_card) = ctx.cards.get(&target_at) else { bail!("target cannot be reread: {target_at}") };
            let target = endpoint(target_card, &ctx.index);
            let snapshot = cards.get(&target_at).cloned().unwrap_or(Value::Null);
            let target_id = attempt["target_ids"].get(&target_at).unwrap_or(&snapshot["card_id"]);
            require_card_identity(&target, target_id, &target_at)?;
            if snapshot["card_id"].is_string() {
                require_card_identity(&target, &snapshot["card_id"], &target_at)?;
            }
            let fingerprint = confirmed.get(&target_at).cloned()
                .unwrap_or_else(|| expected_fingerprint(&snapshot, attempts));
            if !ceqv(get(&target, "fingerprint"), &fingerprint) {
                bail!("target changed: {target_at}");
            }
            if !ctx.summaries.get(&carrier).is_some_and(|card| directed_relation(card, &bridge)) {
                bail!("persisted Relation kind or Link differs from accepted sentence");
            }
            let reverse = split_card_text(target_card["text"].as_str().context("readback omitted raw Card text")?, TitleMode::Optional)?.reverse;
            let reference = format!("- [[{carrier}]]");
            if !reverse.lines().any(|line| line.strip_prefix(&reference).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))) {
                bail!("generated Reverse link is missing");
            }
            let view = json!({ "cards": cards, "term_tables": get(published, "term_tables") });
            let mut map = bridge.as_object().cloned().unwrap_or_default();
            if !super::answer::sentence_faults(&self.work, &mut map, &view)?.is_empty() {
                bail!("accepted sentence no longer passes the Card checks");
            }
        }
        let mut addresses = vec![carrier.clone()];
        addresses.extend(ps_array(get(attempt, "targets")).iter().map(s));
        for address in addresses {
            let saved = attempt.get("model_before").and_then(|m| m.get(&address));
            let baseline = match saved {
                Some(shape) => shape.clone(),
                None => model_shape(&cards.get(&address).cloned().unwrap_or(Value::Null)["model"]),
            };
            let actual = model_shape(&ctx.cards.get(&address).cloned().unwrap_or(Value::Null)["model"]);
            if canon::canonical_json(get(&baseline, "members")) != canon::canonical_json(get(&actual, "members")) {
                bail!("model membership changed at {address}");
            }
            let known = ps_array(get(&baseline, "faults"));
            for fault in ps_items(get(&actual, "faults")) {
                if !known.iter().any(|k| ceqv(k, &fault)) {
                    bail!("new model fault at {address}: {}", s(&fault));
                }
            }
        }
        // Accepted Links can change the heuristic vote. Remember only a fully verified
        // result, alongside the exact intended body fingerprint, for later retries.
        Ok(get(&current, "book").clone())
    }

    /// `Verify-Attempt` on attempt `i` of the state, then its status and outcomes.
    fn verify_into(
        &self, state: &mut Value, i: usize, published: &Value, ctx: &Context,
        confirmed: &HashMap<String, Value>, ok_detail: &str,
    ) {
        let attempts = ps_items(get(state, "attempts"));
        match self.verify(&attempts[i], published, &attempts, ctx, confirmed) {
            Ok(book) => {
                state["attempts"][i]["intended_book"] = book;
                set_attempt(state, i, "verified", ok_detail);
            }
            Err(e) => {
                set_attempt(state, i, "written_unverified", &message(&e));
            }
        }
    }

    /// Reconcile saved intents, commit guarded carrier edits, then verify the persisted results.
    /// The caller holds the work lock across application and publication.
    pub(super) fn apply_selected(&mut self, chosen: &[Value], published: &Value) -> Result<Value> {
        std::fs::create_dir_all(std::path::Path::new(&self.work).join("tmp"))?;
        let mut state = self.get_state(published)?;
        if state.get("accepted").is_none() {
            state["accepted"] = json!({ "new": [], "earlier": [] });
        }
        for section in ["new", "earlier"] {
            let mut ids: Vec<String> = ps_items(&state["accepted"][section]).iter().filter(|v| !v.is_null()).map(s).collect();
            ids.extend(chosen.iter().filter(|b| ceq(get(b, "section"), section)).map(|b| field_of(b, "id")));
            state["accepted"][section] = json!(sort_unique_cs(ids));
        }
        let verified: Vec<_> = super::report::verified_proposals(published, &state).collect();
        let prior = ps_items(&published["verified_prior"]);
        let addresses = sort_unique_cs(chosen.iter().chain(&verified).chain(&prior)
            .flat_map(|pair| [field_of(pair, "carrier"), field_of(pair, "target")]));
        let live_prior = |ctx: &Context| super::report::distinct_pairs(prior.iter().filter(|pair| {
            ctx.summaries.get(&field_of(pair, "carrier")).is_some_and(|card| directed_relation(card, pair))
        }).cloned());
        let mut ctx = self.current_context(&addresses)?;
        ctx.check_archive(published)?;
        revalidate_verified(&mut state, &verified, &ctx);
        state["verified_prior"] = json!(live_prior(&ctx));
        state["status"] = json!("partial");
        let chosen_carriers: Vec<String> = chosen.iter().map(|b| field_of(b, "carrier")).collect();
        let chosen_ids: Vec<String> = chosen.iter().map(|b| field_of(b, "id")).collect();
        // Reconcile saved intents before considering another paragraph on the same carrier.
        let open: Vec<usize> = ps_items(get(&state, "attempts"))
            .iter()
            .enumerate()
            .filter(|(_, a)| !cin(get(a, "status"), &["verified", "abandoned"]))
            .map(|(i, _)| i)
            .collect();
        let confirmed = confirmed_intents(&state, &open, published, &ctx);
        for i in open {
            let attempt = state["attempts"][i].clone();
            let carrier = field_of(&attempt, "carrier");
            if !chosen_carriers.contains(&carrier) {
                continue;
            }
            let now = ctx.cards.get(&carrier).map(|c| endpoint(c, &ctx.index));
            if attempt["edit"]["arguments"].get("card_id").is_some()
                && ctx.cards.get(&carrier).is_some_and(|card| card["card_id"] != attempt["edit"]["arguments"]["card_id"])
            {
                set_attempt(&mut state, i, "conflict", "The saved intent's carrier identity changed.");
                continue;
            }
            let now_fp = now.as_ref().map(|n| get(n, "fingerprint").clone());
            let is = |key: &str| now_fp.as_ref().is_some_and(|fp| ceqv(fp, get(&attempt, key)));
            if ids_of(&attempt).iter().any(|id| !chosen_ids.contains(id)) {
                if is("expected_fingerprint") {
                    state["attempts"][i]["status"] = json!("abandoned");
                    set_outcomes(&mut state, i, "open", "A saved intent was never written and the new selection differs; it was dropped.");
                } else if is("intended_fingerprint") {
                    self.verify_into(&mut state, i, published, &ctx, &confirmed, "Recovered persisted accepted paragraph.");
                } else {
                    set_attempt(&mut state, i, "conflict", "A saved intent holds ids outside this selection, and the carrier changed.");
                }
                continue;
            }
            if is("intended_fingerprint") {
                self.verify_into(&mut state, i, published, &ctx, &confirmed, "Recovered persisted accepted paragraph.");
            } else if now.is_none() || !is("expected_fingerprint") {
                set_attempt(&mut state, i, "conflict", "Current carrier matches neither saved expected nor intended content.");
            } else {
                state["attempts"][i]["status"] = json!("prepared");
            }
        }
        // Prepare every carrier's intent from the one read above. No write happened since it.
        let snapshots = get(published, "cards").clone();
        let mut prepared: Vec<usize> = Vec::new();
        for carrier in sort_unique_cs(chosen_carriers.iter().cloned()) {
            let mut group: Vec<Value> = chosen.iter().filter(|b| field_of(b, "carrier") == carrier).cloned().collect();
            ps::ps_sort(&mut group, |a, b| canon::culture_cmp_cs(&field_of(a, "id"), &field_of(b, "id")));
            let outcomes = self.selection_states(&group, published, &state, &ctx);
            let pending: Vec<usize> = ps_items(get(&state, "attempts"))
                .iter()
                .enumerate()
                .filter(|(_, a)| field_of(a, "carrier") == carrier && !cin(get(a, "status"), &["verified", "abandoned"]))
                .map(|(i, _)| i)
                .collect();
            if pending.iter().any(|&i| cin(&state["attempts"][i]["status"], &["conflict", "written_unverified"])) {
                // C9. Every accepted id gets an outcome: a blocked carrier names the reason.
                for bridge in &group {
                    let id = field_of(bridge, "id");
                    let known = state["outcomes"].get(&id).is_some_and(|o| cin(get(o, "status"), &["verified", "conflict", "written_unverified"]));
                    if !known {
                        state["outcomes"][&id] = json!({ "id": get(bridge, "id"), "carrier": carrier, "target": get(bridge, "target"), "status": "blocked",
                                                         "detail": "The carrier has an earlier conflict or unverified write; resolve it first." });
                    }
                }
                continue;
            }
            for outcome in outcomes {
                let id = field_of(&outcome, "id");
                state["outcomes"][id] = outcome;
            }
            let mut ready: Vec<Value> = group.iter().filter(|b| ceq(&state["outcomes"][field_of(b, "id")]["status"], "ready")).cloned().collect();
            let mut resume = pending.last().copied();
            if let Some(last) = resume {
                let saved = ids_of(&state["attempts"][last]);
                // A target of a previously saved intent can become stale before that intent
                // ever writes. Drop the old intent and prepare only the still-current pairs.
                if saved.iter().any(|id| !ready.iter().any(|b| ceq(get(b, "id"), id))) {
                    state["attempts"][last]["status"] = json!("abandoned");
                    resume = None;
                } else {
                    for bridge in ready.iter().filter(|b| !saved.contains(&field_of(b, "id"))) {
                        state["outcomes"][field_of(bridge, "id")]["status"] = json!("open");
                        state["outcomes"][field_of(bridge, "id")]["detail"] = json!("Resume the saved intent first; apply this additional id afterward.");
                    }
                    ready.retain(|b| saved.contains(&field_of(b, "id")));
                }
            }
            if ready.is_empty() {
                continue;
            }
            let current = ctx.cards.get(&carrier).cloned().unwrap_or(Value::Null);
            let mut body = body_text(get(&current, "body"));
            for bridge in &ready {
                body = with_bridge_line(&body, &field_of(bridge, "sentence"));
            }
            let i = match resume {
                Some(last) => {
                    if !ceq(&state["attempts"][last]["intended_body"], &body) {
                        bail!("saved Bridge intent differs from the body built from the observed carrier at {carrier}");
                    }
                    last
                }
                None => {
                    let targets: Vec<Value> = ready.iter().map(|b| get(b, "target").clone()).collect();
                    let snapshot = snapshots.get(&carrier).cloned().unwrap_or(Value::Null);
                    let mut attempt = Map::new();
                    attempt.insert("carrier".into(), json!(carrier));
                    attempt.insert("ids".into(), json!(ready.iter().map(|b| get(b, "id").clone()).collect::<Vec<_>>()));
                    attempt.insert("targets".into(), json!(targets));
                    attempt.insert("expected_fingerprint".into(), get(&endpoint(&current, &ctx.index), "fingerprint").clone());
                    attempt.insert("intended_body".into(), json!(body));
                    attempt.insert("intended_fingerprint".into(), json!(body_fingerprint(&snapshot, &body)));
                    attempt.insert("status".into(), json!("prepared"));
                    let target_ids: Map<_, _> = targets.iter().map(s).map(|at| {
                        let id = ctx.cards.get(&at).and_then(|card| card["card_id"].as_str())
                            .with_context(|| format!("Bridge target read omitted Card identity at {at}"))?;
                        Ok((at, json!(id)))
                    }).collect::<Result<_>>()?;
                    attempt.insert("target_ids".into(), Value::Object(target_ids));
                    // The model shape of the carrier and targets just before the edit: verification compares with it.
                    let mut before = Map::new();
                    for address in std::iter::once(carrier.clone()).chain(targets.iter().map(s)) {
                        if let Some(card) = ctx.cards.get(&address) {
                            before.insert(address, model_shape(get(card, "model")));
                        }
                    }
                    attempt.insert("model_before".into(), Value::Object(before));
                    if !state["attempts"].is_array() {
                        state["attempts"] = Value::Array(ps_items(&state["attempts"]));
                    }
                    let list = state["attempts"].as_array_mut().expect("attempts is an array");
                    list.push(Value::Object(attempt));
                    list.len() - 1
                }
            };
            let edit = edit_item(published, &self.work, i, &state["attempts"][i], &current, ctx.revision)?;
            state["attempts"][i]["edit"] = edit;
            set_outcomes(&mut state, i, "prepared", "Saved intent; no write verified yet.");
            prepared.push(i);
        }
        self.save_state(published, &state)?;
        if !prepared.is_empty() {
            // A carrier that is also a target goes first. The authored guard excludes
            // generated Reverse links, so other successful items cannot invalidate it.
            let targeted: HashSet<String> = prepared.iter().flat_map(|&i| {
                ps_items(&state["attempts"][i]["targets"]).iter().map(s).collect::<Vec<_>>()
            }).collect();
            prepared.sort_by_key(|&i| !targeted.contains(&field_of(&state["attempts"][i], "carrier")));
            let allow = std::path::Path::new(&self.work).join("tmp").join("accepted-carriers.allow.txt");
            let carriers: Vec<_> = prepared.iter().map(|&i| field_of(&state["attempts"][i], "carrier")).collect();
            std::fs::write(&allow, carriers.join("\n") + "\n")?;
            let mut writer = crate::zt::start_with(&calls::scope_lists(&allow.display().to_string(), "")?)?;
            let mut written = Vec::new();
            let mut start = 0;
            while start < prepared.len() {
                let mut end = start;
                let mut bytes = 0;
                while end < prepared.len() && end - start < 32 {
                    let body_bytes = state["attempts"][prepared[end]]["intended_body"].as_str().unwrap_or_default().len();
                    if end > start && bytes + body_bytes > 1024 * 1024 {
                        break;
                    }
                    bytes += body_bytes;
                    end += 1;
                }
                write_chunk(&mut writer, &mut state, &prepared[start..end], &mut written);
                self.save_state(published, &state)?;
                start = end;
            }
            // One fenced read after the writes. Journal confirmed writes before readback so
            // a failed RPC leaves an explicit, recoverable verification outcome.
            if !written.is_empty() {
                match self.current_context(&addresses) {
                    Ok(after) => {
                        if ctx.archive_identity["id"] != after.archive_identity["id"] {
                            bail!("Bridge archive identity changed after writing; saved intents require reconciliation");
                        }
                        ctx = after;
                        state["verified_prior"] = json!(live_prior(&ctx));
                        let done = "Persisted text, Relation, Reverse link, and model boundaries verified.";
                        let confirmed = confirmed_intents(&state, &written, published, &ctx);
                        for i in written {
                            self.verify_into(&mut state, i, published, &ctx, &confirmed, done);
                        }
                        revalidate_verified(&mut state, &verified, &ctx);
                    }
                    Err(error) => {
                        for i in written {
                            set_attempt(&mut state, i, "written_unverified", &format!("Bridge verification read failed: {error:#}"));
                        }
                    }
                }
            }
        }
        let unfinished = super::report::reconciliation_required(&state) || state["outcomes"]
            .as_object()
            .is_some_and(|m| m.values().any(|o| cin(get(o, "status"), &["stale", "conflict", "prepared", "written_unverified", "open", "blocked"])));
        state["status"] = json!(if unfinished { "partial" } else { "done" });
        self.save_state(published, &state)?;
        self.render_report(published, &state)?;
        Ok(state)
    }
}

/// The write body and the guard both come from the single observed carrier.
fn edit_item(published: &Value, work: &str, i: usize, attempt: &Value, observed: &Value, revision: u64) -> Result<Value> {
    let at = field_of(attempt, "carrier");
    if !ceq(get(observed, "address"), &at) || !observed["body"].is_string() {
        bail!("Bridge carrier read omitted authored content at {at}");
    }
    let id = observed["card_id"].as_str().context("Bridge carrier read omitted Card identity")?;
    let arguments = json!({
        "at": at, "body": attempt["intended_body"], "base_fingerprint": calls::authored_fingerprint(observed), "card_id": id,
    });
    // The item identifies this exact decision and base. The revision distinguishes an
    // explicitly reapplied intent after an external undo from the original receipt.
    let key = canon::hash_value(&json!([work, i, revision, arguments]));
    Ok(json!({"op_key": format!("{}/bridge/1/apply/{key}", field_of(published, "report_id")),
              "client_ref": i.to_string(), "tool": "edit_card", "arguments": arguments}))
}

/// A failed unseen item rolls back its chunk. Isolate the rejected edit and keep
/// the same operation keys and original guards for all retryable siblings.
fn write_chunk(writer: &mut crate::zt::Zt, state: &mut Value, indices: &[usize], written: &mut Vec<usize>) {
    let items: Vec<Value> = indices.iter().map(|&i| state["attempts"][i]["edit"].clone()).collect();
    let raw = match writer.request("apply_batch", json!({"items": items})) {
        Ok(raw) => raw,
        Err(error) => {
            for &i in indices {
                set_attempt(state, i, "written_unverified", &format!("Bridge batch receipt unavailable: {error:#}"));
            }
            return;
        }
    };
    if let Some(error) = reply_error(&raw) {
        let fault = raw["result"]["structuredContent"].as_object().map(|m| Value::Object(m.clone()))
            .or_else(|| serde_json::from_str(&reply_text(&raw)).ok()).unwrap_or_default();
        let code = fault["code"].as_str().unwrap_or("apply_batch");
        let position = fault["item"]["index"].as_u64().and_then(|index| usize::try_from(index).ok())
            .filter(|&index| index < indices.len())
            .or_else(|| items.iter().position(|item| item["arguments"]["at"] == fault["address"]));
        let status = if code == "write_conflict" { "conflict" } else { "blocked" };
        if let Some(position) = position {
            set_attempt(state, indices[position], status, &format!("{code}: {error}"));
            for rest in [&indices[..position], &indices[position + 1..]] {
                if !rest.is_empty() {
                    write_chunk(writer, state, rest, written);
                }
            }
        } else if indices.len() > 1 {
            let (first, rest) = indices.split_at(indices.len() / 2);
            write_chunk(writer, state, first, written);
            write_chunk(writer, state, rest, written);
        } else {
            set_attempt(state, indices[0], status, &format!("{code}: {error}"));
        }
        return;
    }
    let result = calls::identified_batch_reply(raw, "Bridge batch receipt is not JSON");
    let valid = result.as_ref().ok().and_then(|value| value["results"].as_array()).is_some_and(|rows| {
        rows.len() == items.len() && rows.iter().zip(&items).all(|(row, item)| {
            row["op_key"] == item["op_key"] && row["client_ref"] == item["client_ref"]
                && row["result"]["address"] == item["arguments"]["at"] && row["replayed"].is_boolean()
        })
    });
    for &i in indices {
        if valid {
            written.push(i);
        }
        let detail = if valid { "Write receipt returned; verification pending." } else { "Incomplete Bridge batch receipt; verify the saved intent on retry." };
        set_attempt(state, i, "written_unverified", detail);
    }
}

/// Set an attempt and each of its proposal outcomes.
fn set_attempt(state: &mut Value, i: usize, status: &str, detail: &str) {
    state["attempts"][i]["status"] = json!(status);
    set_outcomes(state, i, status, detail);
}

/// `Set-Outcomes`: one outcome per id of the attempt.
fn set_outcomes(state: &mut Value, i: usize, status: &str, detail: &str) {
    let attempt = state["attempts"][i].clone();
    if !state["outcomes"].is_object() {
        state["outcomes"] = json!({});
    }
    for id in ps_items(get(&attempt, "ids")) {
        state["outcomes"][s(&id)] = json!({ "id": id, "carrier": get(&attempt, "carrier"), "status": status, "detail": detail });
    }
}

/// `[IO.File]::Open(path, OpenOrCreate, ReadWrite, FileShare.None)`.
pub(super) fn open_lock(path: &str) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let file = options.open(path)?;
    #[cfg(not(windows))]
    file.try_lock().map_err(std::io::Error::other)?;
    Ok(file)
}

/// The body with one more `跨书关联：` paragraph. A Model Card's **引入** section takes every line
/// after its heading as an import, so the paragraph goes before that section, after any earlier
/// Bridge paragraph; on any other Card it closes the body.
pub(crate) fn with_bridge_line(body: &str, sentence: &str) -> String {
    let paragraph = format!("跨书关联：{sentence}");
    match body.find("\n\n**引入**") {
        Some(at) => format!("{}\n\n{paragraph}{}", &body[..at], &body[at..]),
        None => format!("{body}\n\n{paragraph}"),
    }
}

/// The body without the `跨书关联：` paragraphs this stage appends to a carrier, so a writer
/// that owns the rest of the Card can tell the Bridge's lines from a rewrite.
pub(crate) fn without_bridge_lines(body: &str) -> String {
    body.split("\n\n").filter(|paragraph| !paragraph.starts_with("跨书关联：")).collect::<Vec<_>>().join("\n\n")
}

/// A rewrite of a Card that keeps the Card's own Bridge paragraphs: the draft (whose writer saw the
/// body without them) loses any it carries, and every `跨书关联：` paragraph of `old` goes back in
/// its order, before a Model Card's **引入** section (goldsmithpinkham2020bartik, 2026-11-12).
pub(crate) fn keep_bridge_lines(old: &str, draft: &str) -> String {
    let mut body = without_bridge_lines(draft);
    for paragraph in old.split("\n\n").filter(|p| p.starts_with("跨书关联：")) {
        body = with_bridge_line(&body, &paragraph["跨书关联：".len()..]);
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identified_edit_binds_the_observed_body_and_card_identity() {
        let observed = json!({"address":"New/1","card_id":"stable-card-id","body":"观察到的正文。",
            "title":"标题","type":"idea","text":"# 标题\n\n观察到的正文。"});
        let report = json!({"report_id":"r-observed"});
        let attempt = json!({"carrier":"New/1","intended_body":with_bridge_line("观察到的正文。", "对应 [[Old/1]]：说明。")});
        let item = edit_item(&report, "work", 0, &attempt, &observed, 9).unwrap();
        assert_eq!(item["tool"], "edit_card");
        assert_eq!(item["arguments"]["card_id"], observed["card_id"]);
        assert_eq!(item["arguments"]["base_fingerprint"], calls::authored_fingerprint(&observed));
        assert_eq!(item["arguments"]["body"], attempt["intended_body"]);
        let mut with_reverse = observed.clone();
        with_reverse["text"] = json!("# 标题\n\n观察到的正文。\n\n<!-- zt:reverse-links -->\n## Reverse links\n\n- [[Old/2]]");
        assert_eq!(edit_item(&report, "work", 0, &attempt, &with_reverse, 9).unwrap(), item);
        let mut edited = observed;
        edited["body"] = json!("并行编辑后的正文。");
        assert_ne!(item["arguments"]["base_fingerprint"], calls::authored_fingerprint(&edited));
    }

    #[test]
    fn simultaneous_carrier_cycle_verifies_all_persisted_intents() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("tmp")).unwrap();
        let bridge = Bridge { work: dir.path().display().to_string(), ..Bridge::default() };
        let mut ctx = Context {
            index: BookIndex { category: HashMap::new(), book_of: HashMap::new(), books: Vec::new(), book_set: HashSet::new() },
            summaries: HashMap::new(), cards: HashMap::new(), revision: 1, archive_identity: json!({"id":"archive"}),
        };
        let addresses = ["New/1|a", "Old/1|a", "New/1|b", "Old/1|b"];
        let mut report = json!({"cards": {}, "proposals": [], "read_coverage":{"archive_identity":{"id":"archive"}}});
        let mut attempts = Vec::new();
        for (i, &carrier) in addresses.iter().enumerate() {
            let next = (i + 1) % addresses.len();
            let target = addresses[next];
            let incoming = addresses[(i + addresses.len() - 1) % addresses.len()];
            let sentence = format!("对应 [[{target}]]：两张卡均讨论控制权如何改变投资。");
            let body = "控制权改变投资激励。";
            let title = "控制权与投资";
            let card_id = format!("card-{i}");
            let mut card = json!({"address":carrier, "card_id":card_id, "kind":"regular", "type":"idea",
                                  "workspace":"agent", "title":title, "body":body, "links":[]});
            let mut snapshot = endpoint(&card, &ctx.index);
            snapshot["kinds"] = json!({});
            report["cards"][carrier] = snapshot.clone();
            let id = format!("b{:03}", i + 1);
            report["proposals"].as_array_mut().unwrap().push(json!({
                "id":id, "carrier":carrier, "target":target, "kind":"corresponds", "sentence":sentence,
            }));
            let written = with_bridge_line(body, &sentence);
            let target_ids = Map::from_iter([(target.to_owned(), json!(format!("card-{next}")))]);
            attempts.push(json!({
                "carrier":carrier, "ids":[id], "targets":[target], "status":"written_unverified",
                "intended_body":written, "intended_fingerprint":body_fingerprint(&snapshot, &written),
                "edit":{"arguments":{"card_id":card_id}}, "target_ids":target_ids,
            }));
            card["body"] = json!(written);
            card["links"] = json!([target]);
            card["text"] = json!(format!("# {title}\n\n{written}\n\n{}\n- [[{incoming}]]", zt_check::text::REVERSE_MARKER));
            ctx.cards.insert(carrier.to_owned(), card);
            let mut kinds = Map::new();
            kinds.insert(target.into(), json!("corresponds"));
            ctx.summaries.insert(carrier.to_owned(), json!({"links":[target],"kinds":kinds}));
        }
        let mut state = json!({"attempts":attempts});
        let indices: Vec<_> = (0..addresses.len()).collect();
        let confirmed = confirmed_intents(&state, &indices, &report, &ctx);
        assert_eq!(confirmed.len(), addresses.len());
        for i in indices {
            bridge.verify_into(&mut state, i, &report, &ctx, &confirmed, "verified");
            let id = state["attempts"][i]["ids"][0].as_str().unwrap();
            assert_eq!(state["attempts"][i]["status"], "verified", "{}", state["outcomes"][id]);
        }
    }

    #[test]
    fn model_shapes_and_expected_values() {
        assert_eq!(model_shape(&Value::Null), json!({ "members": [], "faults": [] }));
        let model = json!({ "parts": [{ "address": "b" }, { "address": "a" }, { "address": "b" }],
                            "build": { "closure": [{ "from": "a", "to": "x" }], "forward": null } });
        assert_eq!(model_shape(&model), json!({ "members": ["a", "b"], "faults": ["closure|a|x||"] }));
        let snapshot = json!({ "address": "0/1", "fingerprint": "sha256:a", "book": "New" });
        let attempts = vec![
            json!({ "carrier": "0/1", "status": "verified", "intended_fingerprint": "sha256:b", "intended_book": "Old" }),
            json!({ "carrier": "0/1", "status": "written_unverified", "intended_fingerprint": "sha256:c" }),
        ];
        assert_eq!(expected_fingerprint(&snapshot, &attempts), json!("sha256:b"));
        assert_eq!(expected_book(&snapshot, &attempts), json!("Old"));
        assert_eq!(expected_fingerprint(&snapshot, &attempts[1..]), json!("sha256:a"));
        assert_eq!(property(&json!({ "Old/1|A": "rests-on" }), "old/1|a"), &json!("rests-on"));
        assert_eq!(keys_of(&Value::Null), json!([null]));
    }

    /// acemoglu2001colonial/2|b (live 2026-11-09): two Bridge lines appended after the Model Card's
    /// **引入** section were read as imports (`import_target`), so the model lost its closure.
    #[test]
    fn a_bridge_paragraph_goes_before_the_import_section_of_a_model_card() {
        let card = "问题：A？\n\n**关联**\n\n参照 [[k/2|a]]：一句。\n\n**引入**\n\n- 单卡 [[k/2|a|a]]：同一批参与者";
        let once = with_bridge_line(card, "对照 [[o/3|d|a]]：一句。");
        let twice = with_bridge_line(&once, "对照 [[o/5|e]]：二句。");
        assert_eq!(
            twice,
            "问题：A？\n\n**关联**\n\n参照 [[k/2|a]]：一句。\n\n跨书关联：对照 [[o/3|d|a]]：一句。\n\n跨书关联：对照 [[o/5|e]]：二句。\n\n**引入**\n\n- 单卡 [[k/2|a|a]]：同一批参与者"
        );
        assert_eq!(without_bridge_lines(&twice), card);
        assert_eq!(with_bridge_line("问题：A？", "对照 [[o/1]]：一句。"), "问题：A？\n\n跨书关联：对照 [[o/1]]：一句。");
    }

    /// goldsmithpinkham2020bartik (2026-11-12): the link-check card cycle saw the Bridge's paragraphs
    /// and rewrote 17 of them as bare `另见 [[…]]`; the writer now sees the body without them, and
    /// the apply puts the Card's own Bridge paragraphs back after the draft.
    #[test]
    fn a_rewrite_keeps_the_cards_own_bridge_paragraphs() {
        let old = "问题：A？\n\n来源：[[k]] §I\n\n跨书关联：对应 [[o/6|c|a]]：两处都一句。\n\n跨书关联：对照 [[p/1]]：二句。";
        let draft = "问题：A，改写。\n\n来源：[[k]] §I";
        assert_eq!(
            keep_bridge_lines(old, draft),
            "问题：A，改写。\n\n来源：[[k]] §I\n\n跨书关联：对应 [[o/6|c|a]]：两处都一句。\n\n跨书关联：对照 [[p/1]]：二句。"
        );
        // a draft that still carries a Bridge paragraph does not get it twice
        let carried = format!("{draft}\n\n跨书关联：对照 [[p/1]]：二句。");
        assert_eq!(keep_bridge_lines(old, &carried), keep_bridge_lines(old, draft));
        // a Model Card keeps them before its **引入** section
        let model_old = "问题：B？\n\n跨书关联：对照 [[o/1]]：一句。\n\n**引入**\n\n- 单卡 [[k/2|a]]：x";
        let model_draft = "问题：B，改写。\n\n**引入**\n\n- 单卡 [[k/2|a]]：x";
        assert_eq!(keep_bridge_lines(model_old, model_draft), "问题：B，改写。\n\n跨书关联：对照 [[o/1]]：一句。\n\n**引入**\n\n- 单卡 [[k/2|a]]：x");
        assert_eq!(keep_bridge_lines("问题：C？", "问题：C，改写。"), "问题：C，改写。");
    }

    #[test]
    fn bridge_paragraphs_are_stripped_and_nothing_else() {
        let authored = "问题：A？\n\n来源：参照 [[k]] §导论。";
        let bridged = format!("{authored}\n\n跨书关联：对照 [[o/2|b]]：一句。\n\n跨书关联：对应 [[p/1]]：二句。");
        assert_eq!(without_bridge_lines(&bridged), authored);
        assert_eq!(without_bridge_lines(authored), authored);
        let inline = "问题：A？跨书关联：不是独立段落。";
        assert_eq!(without_bridge_lines(inline), inline);
    }
}
