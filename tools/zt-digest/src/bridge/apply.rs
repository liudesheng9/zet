//! The apply half of the Bridge compiler: `Current-Context` (the Cards an apply touches, read
//! fast), `Selection-States`, `Verify-Attempt`, and `Apply-Selected` (the journal in state.json,
//! guarded edits in one batch and one read after all writes).

use super::answer::{NOT_PLAIN, checker_advisory, kind_of};
use super::canon::{self, sort_unique_cs};
use super::{Bridge, body_text, ceq, ceqv, cin, endpoint, endpoint_fingerprint, field_of, frozen_model, get, message, zt_check_json};
use crate::audit::book_of::{self, BookIndex};
use crate::calls;
use crate::ps::{self, ps_array, ps_items, s, truthy};
use anyhow::{Context as _, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use zt_check::mcp::{reply_error, reply_text};
use zt_check::text::{LinkForm, TitleMode, parse_links, split_card_text};

static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^before L[12]\b").unwrap());
static AFTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^after L[12]\b").unwrap());
static BEFORE_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^before ").unwrap());
static AFTER_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^after ").unwrap());

/// What `Current-Context` returns.
pub(super) struct Context {
    pub index: BookIndex,
    /// Address to the fenced Link and Relation facts.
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
    match last_verified_attempt(snapshot, attempts) {
        Some(attempt) => attempt["intended_fingerprint"].clone(),
        None => snapshot["fingerprint"].clone(),
    }
}

fn last_verified_attempt<'a>(snapshot: &Value, attempts: &'a [Value]) -> Option<&'a Value> {
    let address = get(snapshot, "address");
    attempts.iter().rev().find(|a| ceqv(get(a, "carrier"), address) && ceq(get(a, "status"), "verified"))
}

/// `Expected-Book`.
#[cfg(test)]
fn expected_book(snapshot: &Value, attempts: &[Value]) -> Value {
    let address = get(snapshot, "address");
    match attempts
        .iter()
        .rev()
        .find(|a| ceqv(get(a, "carrier"), address) && ceq(get(a, "status"), "verified") && a.get("intended_book").is_some())
    {
        Some(a) => get(a, "intended_book").clone(),
        None => get(snapshot, "book").clone(),
    }
}

fn prepared_target_fingerprint(attempt: &Value, at: &str, snapshot: &Value, attempts: &[Value]) -> Value {
    attempt["target_fingerprints"].get(at).cloned().unwrap_or_else(|| expected_fingerprint(snapshot, attempts))
}

fn prepared_targets_changed(attempt: &Value, snapshots: &Value, attempts: &[Value], ctx: &Context) -> bool {
    ps_items(&attempt["targets"]).iter().map(s).any(|at| {
        let expected = prepared_target_fingerprint(attempt, &at, &snapshots[&at], attempts);
        !ctx.cards.get(&at).is_some_and(|card| ceqv(&endpoint(card, &ctx.index)["fingerprint"], &expected))
    })
}

/// `Body-Fingerprint`: the fingerprint the snapshot would have with `body`.
fn body_fingerprint(snapshot: &Value, body: &str) -> String {
    endpoint_fingerprint(snapshot, &json!(body_text(&json!(body))))
}

/// `Model-Shape`: the members of a Card's model and its build faults.
pub(super) fn model_shape(model: &Value) -> Value {
    if model["head"].is_string() {
        return json!({"members": model["members"], "faults": model["faults"]});
    }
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

/// A read-only target may have acquired Bridge paragraphs at the writer's insertion slot.
fn same_frozen_head(frozen: &Value, current: &Value) -> bool {
    !frozen["head"].is_string() || (frozen["head"] == current["head"]["address"]
        && (frozen["head_card_id"].is_null() || current["head"]["card_id"].is_null()
            || frozen["head_card_id"] == current["head"]["card_id"]))
}

fn compatible_target(baseline: &Value, frozen: &Value, current_card: &Value, current_endpoint: &Value, carrier: &str) -> bool {
    if !baseline["card_id"].as_str().is_some_and(|id| !id.is_empty())
        || current_endpoint["address"] != baseline["address"]
        || current_endpoint["card_id"] != baseline["card_id"]
        || ["workspace", "tree", "kind", "type", "facet", "emphasis", "level", "form", "title", "book", "category"]
            .iter().any(|name| !ceqv(get(current_endpoint, name), get(baseline, name)))
    {
        return false;
    }
    if (ceq(&baseline["type"], "model") || ceq(&current_endpoint["type"], "model"))
        && (!frozen.is_object() || !current_card["model"].is_object()
            || !same_frozen_head(frozen, &current_card["model"])
            || (frozen["head"].is_string() && super::model_setting(frozen) != super::model_setting(&current_card["model"]))
            || model_shape(frozen) != model_shape(&current_card["model"]))
    {
        return false;
    }

    let baseline_body = body_text(&baseline["body"]);
    let current_body = body_text(&current_endpoint["body"]);
    let slot = baseline_body.find("\n\n**引入**").unwrap_or(baseline_body.len());
    if current_body.len() <= baseline_body.len() {
        return false;
    }
    let Some(inserted) = current_body.strip_prefix(&baseline_body[..slot])
        .and_then(|tail| tail.strip_suffix(&baseline_body[slot..]))
        .and_then(|inserted| inserted.strip_prefix("\n\n")) else { return false };

    let mut rebuilt = baseline_body.clone();
    for paragraph in inserted.split("\n\n") {
        let Some(sentence) = paragraph.strip_prefix("跨书关联：") else { return false };
        if sentence.is_empty() || NOT_PLAIN.is_match(sentence) {
            return false;
        }
        let Ok(links) = parse_links(sentence) else { return false };
        let [link] = links.as_slice() else { return false };
        let prefix = &sentence[..link.macro_range.start];
        let suffix = &sentence[link.macro_range.end..];
        if link.form != LinkForm::Ordinary || link.target.trim().is_empty() || link.target.contains(['[', ']', '@', '`'])
            || prefix.contains("[[") || prefix.contains("]]") || suffix.contains("[[") || suffix.contains("]]")
            || ceq(&json!(link.target), carrier)
        {
            return false;
        }
        // The answer checker allows whitespace between the relation word and its Link.
        let prefix = prefix.trim_end();
        if !prefix.char_indices().rev().any(|(start, _)| !kind_of(&prefix[start..]).is_empty()) {
            return false;
        }
        rebuilt = with_bridge_line(&rebuilt, sentence);
    }
    rebuilt == current_body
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

pub(super) fn prior_relation<'a>(pair: &Value, mut card_at: impl FnMut(&str) -> Option<&'a Value>) -> bool {
    let carrier = field_of(pair, "carrier");
    let target = field_of(pair, "target");
    let (Some(carrier), Some(target)) = (card_at(&carrier), card_at(&target)) else { return false };
    [("carrier", "carrier_id", carrier), ("target", "target_id", target)].into_iter().all(|(role, id, card)| {
        card["address"] == pair[role] && pair[id].as_str().is_none_or(|expected| card["card_id"] == expected)
    }) && directed_relation(carrier, pair)
}

fn verified_endpoint_ids_match(proposal: &Value, snapshots: &Value, attempts: &[Value], index: &VerifyIndex<'_>, ctx: &Context) -> bool {
    let id = field_of(proposal, "id");
    let carrier = field_of(proposal, "carrier");
    let target = field_of(proposal, "target");
    let live_endpoint = |at: &str| ctx.cards.get(at).filter(|card| ceq(&card["address"], at));
    let (Some(live_carrier), Some(live_target)) = (live_endpoint(&carrier), live_endpoint(&target)) else {
        return false;
    };
    let matches_id = |current: &Value, stored: Option<&Value>| stored.is_none_or(|id| current["card_id"] == *id);
    matches_id(live_carrier, snapshots[&carrier].get("card_id"))
        && matches_id(live_target, snapshots[&target].get("card_id"))
        && index.by_id.get(&id).into_iter().flatten().map(|&i| &attempts[i])
            .filter(|attempt| ceq(&attempt["carrier"], &carrier)).all(|attempt| {
            matches_id(live_carrier, attempt["edit"]["arguments"].get("card_id"))
                && matches_id(live_target, attempt["target_ids"].get(&target))
        })
}

fn revalidate_verified(state: &mut Value, proposals: &[Value], published: &Value, ctx: &Context) {
    let index = VerifyIndex::new(published, state);
    for proposal in proposals {
        let id = field_of(proposal, "id");
        let carrier = field_of(proposal, "carrier");
        if state["outcomes"][&id]["status"] != "verified" {
            continue;
        }
        let same = verified_endpoint_ids_match(proposal, &published["cards"], attempts_of(state), &index, ctx);
        let outcome = &mut state["outcomes"][&id];
        if !same {
            outcome["status"] = json!("stale");
            outcome["detail"] = json!("A previously verified endpoint changed identity or is missing.");
        } else if !ctx.summaries.get(&carrier).is_some_and(|card| directed_relation(card, proposal)) {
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

// Borrow immutable proposals and index positions in the mutable journal.
// Recovery may verify a predecessor during the same pass.
struct VerifyIndex<'a> {
    proposals: HashMap<&'a str, &'a Value>,
    by_id: HashMap<String, Vec<usize>>,
    latest_book: HashMap<String, usize>,
    latest: HashMap<String, usize>,
    successors: HashMap<String, HashMap<String, usize>>,
}

impl<'a> VerifyIndex<'a> {
    fn new(published: &'a Value, state: &Value) -> Self {
        let proposals = ps::list(&published["proposals"]).into_iter()
            .filter_map(|p| Some((p["id"].as_str()?, p))).collect();
        let mut index = Self {
            proposals, by_id: HashMap::new(), latest_book: HashMap::new(),
            latest: HashMap::new(), successors: HashMap::new(),
        };
        for (i, attempt) in attempts_of(state).iter().enumerate() {
            if attempt["status"] == "verified" { index.record(i, attempt); }
        }
        index
    }

    fn record(&mut self, i: usize, attempt: &Value) {
        let carrier = field_of(attempt, "carrier");
        for id in ids_of(attempt) {
            self.by_id.entry(id).or_default().push(i);
        }
        if attempt.get("intended_book").is_some() {
            self.latest_book.entry(carrier.clone()).and_modify(|n| *n = (*n).max(i)).or_insert(i);
        }
        self.latest.entry(carrier.clone()).and_modify(|n| *n = (*n).max(i)).or_insert(i);
        if let Some(from) = attempt["expected_fingerprint"].as_str()
            && attempt["intended_fingerprint"] != from {
            self.successors.entry(carrier).or_default().entry(from.to_owned())
                .and_modify(|n| *n = (*n).min(i)).or_insert(i);
        }
    }
}

fn attempts_of(state: &Value) -> &[Value] {
    match &state["attempts"] {
        Value::Array(items) => items,
        Value::Null => &[],
        one => std::slice::from_ref(one),
    }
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
        let mut reads = self.read_endpoints(addresses, &fence, false, true)?;
        let index = if book_of::tree_anchor_counts(&trees).is_some() {
            book_of::book_index(&trees, &reads)
        } else {
            // Older tree lists omit anchor counts. Their full summaries also supply
            // canonical Link targets and kinds when the text projection omits them.
            let names: Vec<_> = {
                let touched: HashSet<_> = reads.iter().filter_map(|card| card["tree"].as_str()).collect();
                trees.iter().filter_map(|tree| tree["tree"].as_str())
                    .filter(|tree| touched.contains(tree)).collect()
            };
            let summaries = self.read_trees(&names, &fence)?;
            let index = book_of::book_index(&trees, &summaries);
            let by_address: HashMap<_, _> = summaries.iter().filter_map(|card| {
                Some((card["address"].as_str()?, card))
            }).collect();
            for card in &mut reads {
                if let Some(row) = card["address"].as_str().and_then(|at| by_address.get(at)) {
                    card["links"] = row["links"].clone();
                    card["kinds"] = row["kinds"].clone();
                }
            }
            index
        };
        self.close_fence(&fence)?;
        let by_address = reads.iter().map(|card| (field_of(card, "address"), json!({
            "links": card["links"], "kinds": card["kinds"],
        }))).collect();
        let cards = reads.into_iter().map(|card| (field_of(&card, "requested"), card)).collect();
        Ok(Context { index, summaries: by_address, cards, revision: fence.revision, archive_identity: fence.identity })
    }

    /// `Selection-States`: per accepted Bridge, ready, stale, already_linked, or verified.
    pub(super) fn selection_states(&self, chosen: &[Value], published: &Value, state: &Value, ctx: &Context) -> Vec<Value> {
        self.indexed_selection(chosen, published, state, ctx, &VerifyIndex::new(published, state))
    }

    fn indexed_selection(&self, chosen: &[Value], published: &Value, state: &Value, ctx: &Context, index: &VerifyIndex<'_>) -> Vec<Value> {
        let attempts = attempts_of(state);
        let outcomes = get(state, "outcomes");
        let book = |address: &str| index.latest_book.get(address).map(|&i| &attempts[i]["intended_book"])
            .unwrap_or(&published["cards"][address]["book"]);
        let verified = |id: &str| outcomes.get(id).is_some_and(|o| ceq(get(o, "status"), "verified"))
            || index.by_id.contains_key(id);
        let verified_pairs: HashSet<_> = index.proposals.values()
            .filter(|p| verified(&field_of(p, "id")))
            .map(|p| (field_of(p, "carrier"), field_of(p, "target"))).collect();
        let snapshots = get(published, "cards");
        let mut results = Vec::new();
        for bridge in chosen {
            let (carrier, target) = (field_of(bridge, "carrier"), field_of(bridge, "target"));
            let mut status = "ready".to_string();
            let mut detail = String::new();
            let mut actual: HashMap<String, Value> = HashMap::new();
            for address in [&carrier, &target] {
                let Some(card) = ctx.cards.get(address) else {
                    status = "stale".into();
                    detail = format!("missing endpoint {address}");
                    continue;
                };
                let snapshot = &snapshots[address];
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
                if !ceqv(get(&now, "book"), book(address)) {
                    status = "stale".into();
                    detail = format!("changed endpoint {address} book");
                }
                if !same_frozen_head(frozen_model(published, &snapshot), &card["model"]) {
                    status = "stale".into();
                    detail = format!("changed or unavailable model evidence at {address}");
                }
                actual.insert(address.clone(), now);
            }
            let outcome = |status: &str, detail: &str| {
                json!({ "id": get(bridge, "id"), "source": get(bridge, "source"), "carrier": get(bridge, "carrier"), "target": get(bridge, "target"), "status": status, "detail": detail })
            };
            if status == "stale" {
                results.push(outcome(&status, &detail));
                continue;
            }
            let id = field_of(bridge, "id");
            let journal = verified(&id);
            let known_pair = verified_pairs.contains(&(carrier.clone(), target.clone()));
            let linked = ps_array(get(&actual[&carrier], "links")).iter().any(|l| ceq(l, &target))
                || ps_array(get(&actual[&target], "links")).iter().any(|l| ceq(l, &carrier));
            if journal {
                if !verified_endpoint_ids_match(bridge, snapshots, attempts, index, ctx) {
                    status = "stale".into();
                    detail = "A previously verified endpoint changed identity or is missing.".into();
                } else if ctx.summaries.get(&carrier).is_some_and(|card| directed_relation(card, bridge)) {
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
                    let snapshot = &snapshots[address];
                    let current = &actual[address];
                    let prior = index.latest.get(address).map(|&i| &attempts[i]);
                    let expected = prior.map_or(&snapshot["fingerprint"], |a| &a["intended_fingerprint"]);
                    if ceqv(&current["fingerprint"], expected) {
                        continue;
                    }
                    if address == &target {
                        let mut baseline = snapshot.clone();
                        if let Some(attempt) = prior {
                            baseline["body"] = attempt["intended_body"].clone();
                            baseline["fingerprint"] = attempt["intended_fingerprint"].clone();
                            baseline["book"] = book(address).clone();
                        }
                        if compatible_target(&baseline, frozen_model(published, snapshot), &ctx.cards[address], current, &carrier) {
                            continue;
                        }
                    }
                    status = "stale".into();
                    detail = format!("changed body or endpoint {address}");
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
        confirmed: &HashMap<String, Value>, index: &VerifyIndex<'_>,
    ) -> Result<(Value, Vec<Value>)> {
        ctx.check_archive(published)?;
        let carrier = field_of(attempt, "carrier");
        let current = confirm_intent(attempt, published, ctx)?;
        let cards = get(published, "cards");
        let before = cards.get(&carrier).unwrap_or(&Value::Null);
        let after_kinds = match ctx.summaries.get(&carrier).map(|c| get(c, "kinds")) {
            Some(Value::Object(map)) => json!(map.keys().collect::<Vec<_>>()),
            _ => json!([null]),
        };
        let drafts = vec![
            json!({ "address": "before", "title": get(before, "title"), "body": get(before, "body"), "category": "idea", "parent": "",
                    "links": ps_array(get(before, "links")), "kinds": keys_of(get(before, "kinds")) }),
            json!({ "address": "after", "title": get(&current, "title"), "body": get(&current, "body"), "category": "idea", "parent": "",
                    "links": ps_array(get(&current, "links")), "kinds": after_kinds }),
        ];
        let checks = zt_check_json(drafts, "")?;
        let old: Vec<String> = checks.iter().filter(|l| BEFORE.is_match(l) && !checker_advisory(l))
            .map(|l| BEFORE_PREFIX.replace(l, "").into_owned()).collect();
        for fault in checks.iter().filter(|l| AFTER.is_match(l) && !checker_advisory(l))
            .map(|l| AFTER_PREFIX.replace(l, "").into_owned())
        {
            if !old.contains(&fault) {
                bail!("new changed-Card fault: {fault}");
            }
        }
        let mut advisories = Vec::new();
        for id in ids_of(attempt) {
            let bridge = *index.proposals.get(id.as_str()).context("unknown attempt proposal")?;
            let target_at = field_of(&bridge, "target");
            let Some(target_card) = ctx.cards.get(&target_at) else { bail!("target cannot be reread: {target_at}") };
            let target = endpoint(target_card, &ctx.index);
            let snapshot = cards.get(&target_at).unwrap_or(&Value::Null);
            let target_id = attempt["target_ids"].get(&target_at).unwrap_or(&snapshot["card_id"]);
            require_card_identity(&target, target_id, &target_at)?;
            if snapshot["card_id"].is_string() {
                require_card_identity(&target, &snapshot["card_id"], &target_at)?;
            }
            let mut fingerprint = confirmed.get(&target_at).unwrap_or_else(|| {
                attempt["target_fingerprints"].get(&target_at)
                    .or_else(|| index.latest.get(&target_at).map(|&i| &attempts[i]["intended_fingerprint"]))
                    .unwrap_or(&snapshot["fingerprint"])
            });
            if !confirmed.contains_key(&target_at) && let Some(edges) = index.successors.get(&target_at) {
                for _ in 0..edges.len() {
                    let Some(&next) = fingerprint.as_str().and_then(|fp| edges.get(fp)) else { break };
                    fingerprint = &attempts[next]["intended_fingerprint"];
                }
            }
            if !ceqv(get(&target, "fingerprint"), fingerprint) {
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
            let mut map = ["sentence", "target", "carrier"].into_iter()
                .map(|k| (k.to_owned(), bridge[k].clone())).collect();
            let check = super::answer::sentence_faults(&mut map, published)?;
            if !check.blocking.is_empty() {
                bail!("accepted sentence no longer passes the Card checks: {}", check.blocking.join(" | "));
            }
            advisories.extend(check.advisories.into_iter().map(|line| json!({"id": id, "advisory": line})));
        }
        let mut addresses = vec![carrier.clone()];
        addresses.extend(ps_array(get(attempt, "targets")).iter().map(s));
        for address in addresses {
            let saved = attempt.get("model_before").and_then(|m| m.get(&address));
            let frozen = frozen_model(published, &cards[&address]);
            let actual_model = &ctx.cards.get(&address).unwrap_or(&Value::Null)["model"];
            if !same_frozen_head(frozen, actual_model) {
                bail!("changed or unavailable model evidence at {address}");
            }
            let legacy_shape;
            let baseline = if let Some(saved) = saved {
                saved
            } else if frozen["head"].is_string() {
                frozen
            } else {
                legacy_shape = model_shape(frozen);
                &legacy_shape
            };
            let actual = model_shape(actual_model);
            if canon::canonical_json(get(baseline, "members")) != canon::canonical_json(get(&actual, "members")) {
                bail!("model membership changed at {address}");
            }
            let known = ps_array(get(baseline, "faults"));
            for fault in ps_items(get(&actual, "faults")) {
                if !known.iter().any(|k| ceqv(k, &fault)) {
                    bail!("new model fault at {address}: {}", s(&fault));
                }
            }
        }
        // Accepted Links can change the heuristic vote. Remember only a fully verified
        // result, alongside the exact intended body fingerprint, for later retries.
        Ok((get(&current, "book").clone(), advisories))
    }

    /// `Verify-Attempt` on attempt `i` of the state, then its status and outcomes.
    fn verify_indexed(
        &self, state: &mut Value, i: usize, published: &Value, ctx: &Context,
        confirmed: &HashMap<String, Value>, ok_detail: &str, index: &mut VerifyIndex<'_>,
    ) {
        let attempts = attempts_of(state);
        match self.verify(&attempts[i], published, attempts, ctx, confirmed, index) {
            Ok((book, advisories)) => {
                state["attempts"][i]["intended_book"] = book;
                if !advisories.is_empty() {
                    state["attempts"][i]["advisories"] = json!(advisories);
                }
                set_attempt(state, i, "verified", ok_detail);
                index.record(i, &state["attempts"][i]);
            }
            Err(e) => {
                set_attempt(state, i, "written_unverified", &message(&e));
            }
        }
    }

    #[cfg(test)]
    fn verify_into(&self, state: &mut Value, i: usize, published: &Value, ctx: &Context,
        confirmed: &HashMap<String, Value>, detail: &str) {
        let mut index = VerifyIndex::new(published, state);
        self.verify_indexed(state, i, published, ctx, confirmed, detail, &mut index);
    }

    /// Reconcile the journal and prepare guarded edits against one fenced read.
    fn prepare_writes(&self, chosen: &[Value], published: &Value, state: &mut Value, ctx: &Context) -> Result<Vec<usize>> {
        let snapshots = &published["cards"];
        let chosen_carriers: HashSet<String> = chosen.iter().map(|b| field_of(b, "carrier")).collect();
        let chosen_ids: HashSet<String> = chosen.iter().map(|b| field_of(b, "id")).collect();
        // Reconcile saved intents before considering another paragraph on the same carrier.
        let mut index = VerifyIndex::new(published, state);
        let open: Vec<usize> = attempts_of(state)
            .iter()
            .enumerate()
            .filter(|(_, a)| !cin(get(a, "status"), &["verified", "abandoned"]))
            .map(|(i, _)| i)
            .collect();
        let originally_prepared: HashSet<usize> = open.iter().copied()
            .filter(|&i| state["attempts"][i]["status"] == "prepared")
            .collect();
        let confirmed = confirmed_intents(state, &open, published, ctx);
        let mut retryable = HashSet::new();
        for i in open {
            let attempt = &state["attempts"][i];
            let carrier = field_of(&attempt, "carrier");
            if !chosen_carriers.contains(&carrier) {
                continue;
            }
            let now = ctx.cards.get(&carrier).map(|c| endpoint(c, &ctx.index));
            if attempt["edit"]["arguments"].get("card_id").is_some()
                && ctx.cards.get(&carrier).is_some_and(|card| card["card_id"] != attempt["edit"]["arguments"]["card_id"])
            {
                set_attempt(state, i, "conflict", "The saved intent's carrier identity changed.");
                continue;
            }
            let now_fp = now.as_ref().map(|n| get(n, "fingerprint").clone());
            let is = |key: &str| now_fp.as_ref().is_some_and(|fp| ceqv(fp, get(&attempt, key)));
            if ids_of(&attempt).iter().any(|id| !chosen_ids.contains(id)) {
                if is("intended_fingerprint") {
                    self.verify_indexed(state, i, published, ctx, &confirmed, "Recovered persisted accepted paragraph.", &mut index);
                } else if originally_prepared.contains(&i) && is("expected_fingerprint") {
                    state["attempts"][i]["status"] = json!("abandoned");
                    set_outcomes(state, i, "open", "A saved intent was never written and the new selection differs; it was dropped.");
                } else {
                    set_attempt(state, i, "conflict", "A saved intent holds ids outside this selection and its write could not be reconciled.");
                }
                continue;
            }
            if is("intended_fingerprint") {
                self.verify_indexed(state, i, published, ctx, &confirmed, "Recovered persisted accepted paragraph.", &mut index);
            } else if now.is_none() || !is("expected_fingerprint") {
                set_attempt(state, i, "conflict", "Current carrier matches neither saved expected nor intended content.");
            } else {
                // Keep the original journal status until the next receipt. A retry of the
                // saved edit is possible, but only an originally prepared intent can be rebuilt.
                retryable.insert(i);
            }
        }
        // Prepare every carrier's intent from the one read above. No write happened since it.
        let mut prepared: Vec<usize> = Vec::new();
        let mut groups: HashMap<String, Vec<&Value>> = HashMap::new();
        for proposal in chosen {
            groups.entry(field_of(proposal, "carrier")).or_default().push(proposal);
        }
        let mut outcomes_by_carrier: HashMap<String, Vec<Value>> = HashMap::new();
        for outcome in self.indexed_selection(chosen, published, state, ctx, &index) {
            outcomes_by_carrier.entry(field_of(&outcome, "carrier")).or_default().push(outcome);
        }
        let mut pending_by_carrier: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, attempt) in attempts_of(state).iter().enumerate() {
            if !cin(get(attempt, "status"), &["verified", "abandoned"]) {
                pending_by_carrier.entry(field_of(attempt, "carrier")).or_default().push(i);
            }
        }
        for carrier in sort_unique_cs(chosen_carriers) {
            let mut group = groups.remove(&carrier).unwrap_or_default();
            ps::ps_sort(&mut group, |a, b| canon::culture_cmp_cs(&field_of(a, "id"), &field_of(b, "id")));
            let outcomes = outcomes_by_carrier.remove(&carrier).unwrap_or_default();
            let pending = pending_by_carrier.remove(&carrier).unwrap_or_default();
            if pending.iter().any(|&i| !retryable.contains(&i) && cin(&state["attempts"][i]["status"], &["conflict", "written_unverified"])) {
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
            let mut ready: Vec<&Value> = group.iter().filter(|b| ceq(&state["outcomes"][field_of(b, "id")]["status"], "ready")).cloned().collect();
            let mut resume = pending.last().copied();
            if let Some(last) = resume {
                let attempts = attempts_of(state);
                let attempt = &attempts[last];
                let saved = ids_of(attempt);
                if saved.iter().any(|id| !ready.iter().any(|b| ceq(get(b, "id"), id)))
                    || prepared_targets_changed(attempt, snapshots, &attempts, ctx)
                {
                    if attempt["status"] != "prepared" {
                        retain_unresolved_attempt(state, last);
                        continue;
                    }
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
                    let target_fingerprints = targets.iter().map(s).map(|at| {
                        let current = endpoint(&ctx.cards[&at], &ctx.index);
                        (at, current["fingerprint"].clone())
                    }).collect();
                    attempt.insert("target_fingerprints".into(), Value::Object(target_fingerprints));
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
            let status = field_of(&state["attempts"][i], "status");
            set_outcomes(state, i, &status, "Saved intent; no write verified yet.");
            prepared.push(i);
        }
        Ok(prepared)
    }

    /// Reconcile saved intents, commit guarded carrier edits, then verify the persisted results.
    /// The caller holds the work lock across application and publication.
    pub(super) fn apply_selected(&mut self, chosen: &[Value], published: &Value) -> Result<Value> {
        let _timing = crate::zt::timing("bridge.apply");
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
        let live_prior = |ctx: &Context| super::report::distinct_pairs(prior.iter()
            .filter(|pair| prior_relation(pair, |at| ctx.cards.get(at))).cloned());
        let mut ctx = self.current_context(&addresses)?;
        ctx.check_archive(published)?;
        revalidate_verified(&mut state, &verified, published, &ctx);
        state["verified_prior"] = json!(live_prior(&ctx));
        state["status"] = json!("partial");
        let mut prepared = self.prepare_writes(chosen, published, &mut state, &ctx)?;
        self.save_state(published, &state)?;
        if !prepared.is_empty() {
            // A carrier that is also a target goes first. The authored guard excludes
            // generated Reverse links, so other successful items cannot invalidate it.
            let targeted: HashSet<String> = prepared.iter().flat_map(|&i| {
                ps_items(&state["attempts"][i]["targets"]).iter().map(s).collect::<Vec<_>>()
            }).collect();
            prepared.sort_by_key(|&i| !targeted.contains(&field_of(&state["attempts"][i], "carrier")));
            let restricted = self.zt.as_ref().context("Bridge archive client is missing")?
                .supports_restricted_batch();
            let mut legacy_writer = if restricted {
                None
            } else {
                let allow = std::path::Path::new(&self.work).join("tmp").join("accepted-carriers.allow.txt");
                let carriers: Vec<_> = prepared.iter().map(|&i| field_of(&state["attempts"][i], "carrier")).collect();
                std::fs::write(&allow, carriers.join("\n") + "\n")?;
                Some(crate::zt::start_with(&calls::scope_lists(&allow.display().to_string(), "")?)?)
            };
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
                {
                    let writer = match legacy_writer.as_mut() {
                        Some(writer) => writer,
                        None => self.zt.as_mut().context("Bridge archive client is missing")?,
                    };
                    let mut request = |tool: &str, args| writer.request(tool, args);
                    write_chunk(&mut request, restricted, &mut state, &prepared[start..end], &mut written);
                }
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
                        let mut index = VerifyIndex::new(published, &state);
                        for i in written {
                            self.verify_indexed(&mut state, i, published, &ctx, &confirmed, done, &mut index);
                        }
                        revalidate_verified(&mut state, &verified, published, &ctx);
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
fn write_chunk(request: &mut impl FnMut(&str, Value) -> Result<Value>, restricted: bool, state: &mut Value, indices: &[usize], written: &mut Vec<usize>) {
    let items: Vec<Value> = indices.iter().map(|&i| state["attempts"][i]["edit"].clone()).collect();
    let mut args = json!({"items": items});
    if restricted {
        args["restrict_allow"] = json!(sort_unique_cs(items.iter().map(|item| field_of(&item["arguments"], "card_id"))));
    }
    let raw = match request("apply_batch", args) {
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
                    write_chunk(request, restricted, state, rest, written);
                }
            }
        } else if indices.len() > 1 {
            let (first, rest) = indices.split_at(indices.len() / 2);
            write_chunk(request, restricted, state, first, written);
            write_chunk(request, restricted, state, rest, written);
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

fn retain_unresolved_attempt(state: &mut Value, i: usize) {
    let status = if state["attempts"][i]["status"] == "written_unverified" { "written_unverified" } else { "conflict" };
    set_attempt(state, i, status, "An endpoint changed for a saved intent with an unresolved write.");
}

/// `Set-Outcomes`: one outcome per id of the attempt.
fn set_outcomes(state: &mut Value, i: usize, status: &str, detail: &str) {
    let ids = ids_of(&state["attempts"][i]);
    let carrier = state["attempts"][i]["carrier"].clone();
    if !state["outcomes"].is_object() {
        state["outcomes"] = json!({});
    }
    for id in ids {
        state["outcomes"][&id] = json!({ "id": id, "carrier": carrier, "status": status, "detail": detail });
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

    const CARRIER: &str = "New/1|a";
    const TARGET: &str = "Old/1|a";
    const THIRD: &str = "Third/1|a";
    const BODY: &str = "控制权改变投资激励。";
    const SIBLING: &str = "对照 [[Sibling/1|a]]：两处机制适用的条件不同。";

    struct Fixture {
        _dir: tempfile::TempDir,
        bridge: Bridge,
        ctx: Context,
        report: Value,
        chosen: Vec<Value>,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join("tmp")).unwrap();
            Self {
                bridge: Bridge { work: dir.path().display().to_string(), ..Bridge::default() },
                _dir: dir,
                ctx: Context {
                    index: BookIndex { category: HashMap::new(), book_of: HashMap::new(), books: Vec::new(), book_set: HashSet::new() },
                    summaries: HashMap::new(), cards: HashMap::new(), revision: 1, archive_identity: json!({"id":"archive"}),
                },
                report: json!({"report_id":"r-fixture", "cards":{}, "proposals":[], "read_coverage":{"archive_identity":{"id":"archive"}}}),
                chosen: Vec::new(),
            }
        }

        fn pair() -> Self {
            let mut fixture = Self::new();
            fixture.add_card(CARRIER);
            fixture.add_card(TARGET);
            fixture.add_pair("b001", CARRIER, TARGET);
            fixture
        }

        fn add_card(&mut self, at: &str) {
            let tree = at.split_once('/').unwrap().0;
            self.ctx.index.book_of.insert(at.into(), tree.into());
            self.ctx.index.category.insert(at.into(), "idea".into());
            self.ctx.cards.insert(at.into(), json!({
                "address":at, "tree":tree, "card_id":format!("id-{at}"), "kind":"regular", "type":"idea",
                "workspace":"agent", "title":"控制权与投资", "body":BODY, "links":[],
            }));
            self.snapshot(at);
        }

        fn snapshot(&mut self, at: &str) {
            self.report["cards"][at] = self.endpoint(at);
            self.report["cards"][at]["kinds"] = json!({});
        }

        fn compact_report(&mut self) {
            let mut shapes = Map::new();
            for card in self.report["cards"].as_object_mut().unwrap().values_mut() {
                super::super::freeze_model(card, &Value::Null, &mut shapes).unwrap();
            }
            self.report["schema"] = json!(2);
            self.report["model_shapes"] = Value::Object(shapes);
            super::super::validate_model_refs(&self.report).unwrap();
        }

        fn add_pair(&mut self, id: &str, carrier: &str, target: &str) {
            let pair = json!({
                "id":id, "source":carrier, "carrier":carrier, "target":target, "section":"new", "kind":"corresponds",
                "sentence":format!("对应 [[{target}]]：两张卡均讨论控制权如何改变投资。"),
            });
            self.report["proposals"].as_array_mut().unwrap().push(pair.clone());
            self.chosen.push(pair);
        }

        fn endpoint(&self, at: &str) -> Value {
            endpoint(&self.ctx.cards[at], &self.ctx.index)
        }

        fn card_mut(&mut self, at: &str) -> &mut Value {
            self.ctx.cards.get_mut(at).unwrap()
        }

        fn append(&mut self, at: &str, sentence: &str) {
            let card = self.card_mut(at);
            card["body"] = json!(with_bridge_line(card["body"].as_str().unwrap(), sentence));
        }

        fn assert_status(&self, state: &Value, expected: &str) {
            let outcomes = self.bridge.selection_states(&self.chosen, &self.report, state, &self.ctx);
            assert_eq!(outcomes[0]["status"], expected, "{}", outcomes[0]);
        }

        fn prepare(&self, state: &mut Value) -> Vec<usize> {
            self.bridge.prepare_writes(&self.chosen, &self.report, state, &self.ctx).unwrap()
        }

        fn persist(&mut self, attempts: &[Value]) {
            for attempt in attempts {
                let carrier = field_of(attempt, "carrier");
                let mut kinds = self.ctx.summaries.get(&carrier).map(|card| card["kinds"].clone()).unwrap_or(json!({}));
                let card = self.card_mut(&carrier);
                card["body"] = attempt["intended_body"].clone();
                for target in ps_items(&attempt["targets"]) {
                    kinds[target.as_str().unwrap()] = json!("corresponds");
                    card["links"].as_array_mut().unwrap().push(target);
                }
                let links = card["links"].clone();
                self.ctx.summaries.insert(carrier, json!({"links":links, "kinds":kinds}));
            }
            let mut reverse: HashMap<String, Vec<String>> = HashMap::new();
            for (at, card) in &self.ctx.cards {
                for target in ps_items(&card["links"]) {
                    reverse.entry(s(&target)).or_default().push(format!("- [[{at}]]"));
                }
            }
            for (at, card) in &mut self.ctx.cards {
                let title = card["title"].as_str().unwrap();
                let body = card["body"].as_str().unwrap();
                let text = format!("# {title}\n\n{body}");
                card["text"] = json!(match reverse.get(at) {
                    Some(lines) => format!("{text}\n\n{}\n{}", zt_check::text::REVERSE_MARKER, lines.join("\n")),
                    None => text,
                });
            }
        }

        fn verify(&self, state: &Value, i: usize, confirmed: &HashMap<String, Value>) -> Result<(Value, Vec<Value>)> {
            self.bridge.verify(&state["attempts"][i], &self.report, attempts_of(state), &self.ctx, confirmed, &VerifyIndex::new(&self.report, state))
        }

        fn model_target(&mut self, facet: &str) {
            let card = self.card_mut(TARGET);
            card["type"] = json!("model");
            card["facet"] = json!(facet);
            card["body"] = json!(format!("{BODY}\n\n**引入**\n\n- 单卡 [[Third/1|a]]：共同前提。"));
            card["model"] = json!({"parts":[{"address":"Old/1|a|b"}], "build":{}});
            let category = if facet.is_empty() { "model" } else { "part" };
            self.ctx.index.category.insert(TARGET.into(), category.into());
            self.snapshot(TARGET);
        }
    }

    #[test]
    fn live_verification_needs_no_checker_files() {
        let mut f = Fixture::pair();
        let tmp = f._dir.path().join("tmp");
        std::fs::remove_dir(&tmp).unwrap();
        let mut state = json!({"attempts":[], "outcomes":{}});
        assert_eq!(f.prepare(&mut state), vec![0]);
        f.persist(&ps_items(&state["attempts"]));
        f.verify(&state, 0, &HashMap::new()).unwrap();
        assert!(!tmp.exists());
    }

    #[test]
    fn live_verification_accepts_r6_advice_and_refuses_blocking_r6() {
        let mut f = Fixture::pair();
        let mut state = json!({"attempts":[], "outcomes":{}});
        assert_eq!(f.prepare(&mut state), vec![0]);
        f.persist(&ps_items(&state["attempts"]));
        for (line, passes) in [
            ("bridge-draft R6 (advisory) uses another term", true),
            ("bridge-draft R6 uses another term", false),
            ("bridge-draft R6 uses another term: sentence (advisory) text", false),
        ] {
            let verified = crate::bridge::answer::with_sentence_lines(&[line], || f.verify(&state, 0, &HashMap::new()));
            if passes {
                assert_eq!(verified.unwrap().1[0]["advisory"], line);
            } else {
                assert!(verified.unwrap_err().to_string().contains(line));
            }
        }
    }

    #[test]
    fn one_or_many_sibling_additions_use_the_observed_target_fingerprint() {
        for additions in [1, 14] {
            let mut f = Fixture::pair();
            let original = f.report.clone();
            let words = ["对应", "类比", "对照", "区别", "例示", "印证", "案例", "放宽", "推广", "反驳", "批评", "依赖", "基于", "特例"];
            for (i, word) in words.iter().take(additions).enumerate() {
                f.append(TARGET, &format!("两处{word}\t[[Sibling/{i}|a]]：理由。"));
            }
            let mut state = json!({"attempts":[], "outcomes":{}});
            f.assert_status(&state, "ready");
            assert_eq!(f.prepare(&mut state), vec![0]);
            let observed = f.endpoint(TARGET)["fingerprint"].clone();
            assert_ne!(observed, f.report["cards"][TARGET]["fingerprint"]);
            assert_eq!(state["attempts"][0]["target_fingerprints"][TARGET], observed);
            let attempts = ps_items(&state["attempts"]);
            f.persist(&attempts);
            f.verify(&state, 0, &HashMap::new()).unwrap();
            assert_eq!(f.report, original);
        }
    }

    #[test]
    fn rewriting_an_existing_bridge_or_deleting_a_duplicate_is_stale() {
        for existing_count in [1, 2] {
            let mut f = Fixture::pair();
            for _ in 0..existing_count {
                f.append(TARGET, SIBLING);
            }
            f.snapshot(TARGET);
            f.card_mut(TARGET)["body"] = json!(BODY);
            let replacement = if existing_count == 1 { "类比 [[Sibling/1|a]]：改写的理由。" } else { SIBLING };
            f.append(TARGET, replacement);
            f.append(TARGET, "区别 [[Sibling/1|b]]：新增的比较足够长。");
            f.assert_status(&Value::Null, "stale");
        }
    }

    #[test]
    fn prose_and_metadata_changes_are_stale_and_carriers_stay_strict() {
        let mut f = Fixture::pair();
        f.card_mut(TARGET)["body"] = json!(format!("{BODY}\n\n改写的正文。"));
        f.assert_status(&Value::Null, "stale");
        for (field, value) in [("title", "新的标题"), ("emphasis", "changed"), ("tree", "Different"), ("level", "formal")] {
            let mut f = Fixture::pair();
            f.append(TARGET, SIBLING);
            f.card_mut(TARGET)[field] = json!(value);
            f.assert_status(&Value::Null, "stale");
        }
        let mut f = Fixture::pair();
        f.append(TARGET, SIBLING);
        f.ctx.index.category.insert(TARGET.into(), "finding".into());
        f.assert_status(&Value::Null, "stale");
        let mut f = Fixture::pair();
        f.append(CARRIER, SIBLING);
        f.assert_status(&Value::Null, "stale");
    }

    #[test]
    fn malformed_sibling_paragraphs_are_stale() {
        for sentence in [
            "", "例证 [[Sibling/1|a]]", "特化 [[Sibling/1|a]]", "参见 [[Sibling/1|a]]", "对应理由 [[Sibling/1|a]]",
            "对应没有链接", "对应 [[Sibling/1|a]] [[Sibling/2|a]]", "对应 [[术语@Sibling/1|a]]",
            "对应 [[Sibling/1|a]]：<div>说明。</div>", "对应 [[Sibling/1|a]]<!--说明-->",
            "# 对应 [[Sibling/1|a]]", "对应 [[Sibling/1|a]]\n说明。", "对应 [[Sibling/1|a]]\r说明。",
            "对应 [[Sibling/1|a]] ```片段```", "对应 [[]]", "对应 [[Sibling/1|a]] [[", "对应 [[New/1|a]]",
            "`对应 [[Sibling/1|a]]`", "对应 [[Sibling/1|a]]：`对应 [[Sibling/2|a]]`",
        ] {
            let mut f = Fixture::pair();
            f.append(TARGET, SIBLING);
            f.append(TARGET, sentence);
            f.assert_status(&Value::Null, "stale");
        }
    }

    #[test]
    fn sibling_bridge_on_a_model_fits_only_before_the_import_section() {
        let mut f = Fixture::pair();
        f.model_target("");
        let initial = f.report["cards"][TARGET]["body"].as_str().unwrap().to_owned();
        f.append(TARGET, SIBLING);
        f.assert_status(&Value::Null, "ready");
        f.card_mut(TARGET)["body"] = json!(format!("{initial}\n\n跨书关联：{SIBLING}"));
        f.assert_status(&Value::Null, "stale");
    }

    #[test]
    fn model_head_and_part_require_real_evidence_on_both_sides() {
        for facet in ["", "推导"] {
            for missing_in_report in [false, true] {
                let mut f = Fixture::pair();
                f.model_target(facet);
                // The empty model's shape equals the shape of null. Identity of shape alone is insufficient.
                f.card_mut(TARGET)["model"] = json!({});
                f.snapshot(TARGET);
                f.append(TARGET, SIBLING);
                if missing_in_report {
                    f.report["cards"][TARGET].as_object_mut().unwrap().remove("model");
                } else {
                    f.card_mut(TARGET)["model"] = Value::Null;
                }
                f.assert_status(&Value::Null, "stale");
            }
        }
    }

    #[test]
    fn all_model_build_fault_lists_and_model_membership_must_match() {
        for fault in ["closure", "reach_in", "forward", "unanchored", "beyond_level"] {
            let mut f = Fixture::pair();
            f.model_target("");
            f.append(TARGET, SIBLING);
            f.card_mut(TARGET)["model"]["build"][fault] = json!([{"from":TARGET, "to":THIRD}]);
            f.assert_status(&Value::Null, "stale");
        }
        let mut f = Fixture::pair();
        f.model_target("");
        f.append(TARGET, SIBLING);
        f.card_mut(TARGET)["model"]["parts"] = json!([]);
        f.assert_status(&Value::Null, "stale");
    }

    #[test]
    fn target_baseline_uses_the_last_same_report_verified_body_and_expected_book() {
        let mut f = Fixture::pair();
        let first = with_bridge_line(BODY, "对应 [[Third/1|a]]：第一次已验证的说明。");
        let last = with_bridge_line(&first, "类比 [[Third/1|b]]：第二次已验证的说明。");
        let snapshot = &f.report["cards"][TARGET];
        let state = json!({"attempts":[
            {"carrier":TARGET, "status":"verified", "intended_body":first,
             "intended_fingerprint":body_fingerprint(snapshot, &first), "intended_book":"Changed"},
            {"carrier":TARGET, "status":"verified", "intended_body":last,
             "intended_fingerprint":body_fingerprint(snapshot, &last)},
            {"carrier":TARGET, "status":"written_unverified", "intended_body":"Unverified",
             "intended_fingerprint":"sha256:unverified", "intended_book":"Unverified"},
        ]});
        f.ctx.index.book_of.insert(TARGET.into(), "Changed".into());
        f.card_mut(TARGET)["body"] = json!(last);
        f.append(TARGET, SIBLING);
        f.assert_status(&state, "ready");
        f.card_mut(TARGET)["body"] = json!(with_bridge_line(&first, SIBLING));
        f.assert_status(&state, "stale");
    }

    #[test]
    fn target_carrier_readback_prefers_confirmed_then_saved_then_legacy_fingerprint() {
        let mut f = Fixture::pair();
        f.add_card(THIRD);
        f.add_pair("b002", TARGET, THIRD);
        let mut state = json!({"attempts":[], "outcomes":{}});
        let indices = f.prepare(&mut state);
        assert_eq!(indices.len(), 2);
        let first = *indices.iter().find(|&&i| state["attempts"][i]["carrier"] == CARRIER).unwrap();
        let second = *indices.iter().find(|&&i| state["attempts"][i]["carrier"] == TARGET).unwrap();
        assert_ne!(state["attempts"][first]["target_fingerprints"][TARGET], state["attempts"][second]["intended_fingerprint"]);
        let attempts = ps_items(&state["attempts"]);
        f.persist(&attempts);
        let confirmed = confirmed_intents(&state, &indices, &f.report, &f.ctx);
        assert_eq!(confirmed.len(), 2);
        f.verify(&state, first, &confirmed).unwrap();
        f.verify(&state, second, &confirmed).unwrap();

        // An unrelated verified edit cannot replace the saved fingerprint. A legacy
        // attempt without a saved fingerprint still uses the last verified fingerprint.
        state["attempts"][second]["status"] = json!("verified");
        state["attempts"][second]["expected_fingerprint"] = json!(body_fingerprint(&f.report["cards"][TARGET], "另一个正文版本。"));
        let error = f.verify(&state, first, &HashMap::new()).unwrap_err();
        assert_eq!(error.to_string(), format!("target changed: {TARGET}"));
        state["attempts"][first].as_object_mut().unwrap().remove("target_fingerprints");
        f.verify(&state, first, &HashMap::new()).unwrap();
    }

    #[test]
    fn partially_verified_batch_recovers_from_the_saved_target_fingerprint() {
        let mut f = Fixture::pair();
        f.add_card(THIRD);
        f.add_pair("b002", TARGET, THIRD);
        let mut state = json!({"attempts":[], "outcomes":{}});
        let indices = f.prepare(&mut state);
        assert_eq!(indices.len(), 2);
        let attempts = ps_items(&state["attempts"]);
        let first = attempts.iter().position(|attempt| attempt["carrier"] == CARRIER).unwrap();
        let second = attempts.iter().position(|attempt| attempt["carrier"] == TARGET).unwrap();
        assert_eq!(attempts[first]["target_fingerprints"][TARGET], attempts[second]["expected_fingerprint"]);
        f.persist(&attempts);
        set_attempt(&mut state, first, "written_unverified", "Readback interrupted.");
        f.bridge.verify_into(&mut state, second, &f.report, &f.ctx, &HashMap::new(), "verified");
        assert_eq!(state["outcomes"]["b002"]["status"], "verified", "{}", state["outcomes"]["b002"]);
        assert!(!confirmed_intents(&state, &[first], &f.report, &f.ctx).contains_key(TARGET));
        f.verify(&state, first, &HashMap::new()).unwrap();

        let mut disconnected = state.clone();
        disconnected["attempts"][second]["expected_fingerprint"] = json!(body_fingerprint(&f.report["cards"][TARGET], "另一个正文版本。"));
        assert!(f.prepare(&mut disconnected).is_empty());
        assert_eq!(disconnected["outcomes"]["b001"]["status"], "written_unverified");
        assert_eq!(disconnected["outcomes"]["b001"]["detail"], format!("target changed: {TARGET}"));

        assert!(f.prepare(&mut state).is_empty());
        assert_eq!(state["outcomes"]["b001"]["status"], "verified", "{}", state["outcomes"]["b001"]);
        assert_eq!(state["outcomes"]["b001"]["detail"], "Recovered persisted accepted paragraph.");
    }

    #[test]
    fn a_sibling_addition_observed_after_a_verified_target_edit_remains_the_baseline() {
        let mut f = Fixture::pair();
        f.add_card(THIRD);
        let first_pair = f.chosen.pop().unwrap();
        f.add_pair("b002", TARGET, THIRD);
        let mut state = json!({"attempts":[], "outcomes":{}});
        assert_eq!(f.prepare(&mut state), vec![0]);
        f.persist(&ps_items(&state["attempts"]));
        f.bridge.verify_into(&mut state, 0, &f.report, &f.ctx, &HashMap::new(), "verified");
        assert_eq!(state["outcomes"]["b002"]["status"], "verified", "{}", state["outcomes"]["b002"]);

        f.append(TARGET, SIBLING);
        f.chosen = vec![first_pair];
        assert_eq!(f.prepare(&mut state), vec![1]);
        assert_ne!(state["attempts"][1]["target_fingerprints"][TARGET], state["attempts"][0]["intended_fingerprint"]);
        f.persist(&[state["attempts"][1].clone()]);
        f.verify(&state, 1, &HashMap::new()).unwrap();
    }

    #[test]
    fn resumed_unwritten_attempt_is_rebuilt_after_target_drift() {
        for legacy in [false, true] {
            let mut f = Fixture::pair();
            let mut state = json!({"attempts":[], "outcomes":{}});
            assert_eq!(f.prepare(&mut state), vec![0]);
            if legacy {
                state["attempts"][0].as_object_mut().unwrap().remove("target_fingerprints");
                state["attempts"][0].as_object_mut().unwrap().remove("model_before");
                assert_eq!(f.prepare(&mut state), vec![0], "a current legacy intent can still resume");
            }
            let original_fingerprints = state["attempts"][0]["target_fingerprints"].clone();
            f.append(TARGET, SIBLING);
            f.assert_status(&state, "ready");
            assert_eq!(f.prepare(&mut state), vec![1]);
            assert_eq!(state["attempts"][0]["status"], "abandoned");
            assert_eq!(state["attempts"][0]["target_fingerprints"], original_fingerprints);
            assert_eq!(state["attempts"][1]["status"], "prepared");
            assert_eq!(state["attempts"][1]["target_fingerprints"][TARGET], f.endpoint(TARGET)["fingerprint"]);
            assert_eq!(state["attempts"][1]["model_before"][TARGET], model_shape(&f.ctx.cards[TARGET]["model"]));
            f.persist(&[state["attempts"][1].clone()]);
            f.bridge.verify_into(&mut state, 1, &f.report, &f.ctx, &HashMap::new(), "verified");
            assert_eq!(state["attempts"][1]["status"], "verified", "{}", state["outcomes"]["b001"]);
        }
    }

    #[test]
    fn written_unverified_and_ambiguous_attempts_keep_the_saved_target_fingerprint() {
        for status in ["written_unverified", "conflict"] {
            let mut f = Fixture::pair();
            let mut state = json!({"attempts":[], "outcomes":{}});
            assert_eq!(f.prepare(&mut state), vec![0]);
            state["attempts"][0]["status"] = json!(status);
            assert_eq!(f.prepare(&mut state), vec![0], "the exact same intent can retry");
            assert_eq!(state["attempts"][0]["status"], status);
            let saved = state["attempts"][0].clone();
            f.append(TARGET, SIBLING);
            f.assert_status(&state, "ready");
            for _ in 0..2 {
                assert!(f.prepare(&mut state).is_empty());
                assert_eq!(state["attempts"], json!([saved]));
                assert_eq!(state["outcomes"]["b001"]["status"], status);
            }
        }
    }

    #[test]
    fn changed_selection_abandons_only_an_originally_prepared_attempt() {
        for status in ["prepared", "written_unverified", "conflict"] {
            let mut f = Fixture::pair();
            let mut state = json!({"attempts":[], "outcomes":{}});
            assert_eq!(f.prepare(&mut state), vec![0]);
            set_attempt(&mut state, 0, status, "Saved earlier selection.");
            assert_eq!(f.endpoint(CARRIER)["fingerprint"], state["attempts"][0]["expected_fingerprint"]);
            assert_eq!(f.endpoint(TARGET)["fingerprint"], state["attempts"][0]["target_fingerprints"][TARGET]);

            f.add_card(THIRD);
            f.chosen.clear();
            f.add_pair("b002", CARRIER, THIRD);
            let writes = f.prepare(&mut state);
            if status == "prepared" {
                assert_eq!(writes, vec![1]);
                assert_eq!(state["attempts"][0]["status"], "abandoned");
                assert_eq!(state["outcomes"]["b001"]["status"], "open");
            } else {
                assert!(writes.is_empty());
                assert_eq!(state["attempts"].as_array().unwrap().len(), 1);
                assert_eq!(state["attempts"][0]["status"], "conflict");
                assert_eq!(state["outcomes"]["b001"]["status"], "conflict");
                assert_eq!(state["outcomes"]["b002"]["status"], "blocked");
            }
        }
    }

    #[test]
    fn target_addition_during_the_write_batch_fails_readback() {
        let mut f = Fixture::pair();
        f.append(TARGET, SIBLING);
        let mut state = json!({"attempts":[], "outcomes":{}});
        assert_eq!(f.prepare(&mut state), vec![0]);
        f.persist(&ps_items(&state["attempts"]));
        f.append(TARGET, "依赖 [[Sibling/2|a]]：写入期间新增的说明。");
        let error = f.verify(&state, 0, &HashMap::new()).unwrap_err();
        assert_eq!(error.to_string(), format!("target changed: {TARGET}"));
        f.bridge.verify_into(&mut state, 0, &f.report, &f.ctx, &HashMap::new(), "verified");
        assert_eq!(state["outcomes"]["b001"]["status"], "written_unverified");
    }

    #[test]
    fn new_model_closure_fault_after_write_fails_verification() {
        let mut f = Fixture::pair();
        f.model_target("");
        let mut state = json!({"attempts":[], "outcomes":{}});
        assert_eq!(f.prepare(&mut state), vec![0]);
        f.persist(&ps_items(&state["attempts"]));
        f.verify(&state, 0, &HashMap::new()).unwrap();

        f.card_mut(TARGET)["model"]["build"]["closure"] = json!([{"from":TARGET, "to":THIRD}]);
        assert_eq!(f.endpoint(TARGET)["fingerprint"], state["attempts"][0]["target_fingerprints"][TARGET]);
        let error = f.verify(&state, 0, &HashMap::new()).unwrap_err();
        assert_eq!(error.to_string(), format!("new model fault at {TARGET}: closure|{TARGET}|{THIRD}||"));
        f.bridge.verify_into(&mut state, 0, &f.report, &f.ctx, &HashMap::new(), "verified");
        assert_eq!(state["outcomes"]["b001"]["status"], "written_unverified");
    }

    #[test]
    fn verified_endpoints_must_keep_their_address_and_stored_identity() {
        for at in [CARRIER, TARGET] {
            for evidence in ["report", "attempt"] {
                let mut f = Fixture::pair();
                let mut state = json!({"attempts":[], "outcomes":{}});
                assert_eq!(f.prepare(&mut state), vec![0]);
                f.persist(&ps_items(&state["attempts"]));
                set_attempt(&mut state, 0, "verified", "verified");
                if evidence == "attempt" {
                    f.report["cards"][at].as_object_mut().unwrap().remove("card_id");
                } else if at == CARRIER {
                    state["attempts"][0]["edit"]["arguments"].as_object_mut().unwrap().remove("card_id");
                } else {
                    state["attempts"][0]["target_ids"].as_object_mut().unwrap().remove(at);
                }
                let original = f.ctx.cards[at].clone();
                let previous_fp = f.endpoint(at)["fingerprint"].clone();
                f.card_mut(at)["card_id"] = json!("replacement-id");
                assert_eq!(f.endpoint(at)["fingerprint"], previous_fp);
                revalidate_verified(&mut state, &f.chosen, &f.report, &f.ctx);
                assert_eq!(state["outcomes"]["b001"]["status"], "stale");
                assert_eq!(state["attempts"][0]["status"], "verified");
                f.assert_status(&state, "stale");

                f.ctx.cards.insert(at.into(), original);
                f.card_mut(at)["address"] = json!("moved-address");
                state["outcomes"]["b001"]["status"] = json!("verified");
                revalidate_verified(&mut state, &f.chosen, &f.report, &f.ctx);
                assert_eq!(state["outcomes"]["b001"]["status"], "stale");
                f.ctx.cards.remove(at);
                state["outcomes"]["b001"]["status"] = json!("verified");
                revalidate_verified(&mut state, &f.chosen, &f.report, &f.ctx);
                assert_eq!(state["outcomes"]["b001"]["status"], "stale");
            }
        }
    }

    #[test]
    fn reverse_link_to_the_carrier_takes_precedence_over_target_freshness() {
        let mut f = Fixture::pair();
        f.append(TARGET, &format!("对应 [[{CARRIER}]]：相同机制。"));
        f.card_mut(TARGET)["links"] = json!([CARRIER]);
        f.assert_status(&Value::Null, "already_linked");
    }

    #[test]
    fn legacy_target_without_a_valid_report_identity_stays_strict() {
        for card_id in [Value::Null, json!(""), json!(123)] {
            let mut f = Fixture::pair();
            if card_id.is_null() {
                f.report["cards"][TARGET].as_object_mut().unwrap().remove("card_id");
                f.assert_status(&Value::Null, "ready");
            } else {
                f.report["cards"][TARGET]["card_id"] = card_id.clone();
                f.card_mut(TARGET)["card_id"] = card_id;
            }
            f.append(TARGET, SIBLING);
            f.assert_status(&Value::Null, "stale");
        }
    }

    #[test]
    fn a_locked_read_only_target_with_a_sibling_bridge_needs_no_edit() {
        let mut f = Fixture::pair();
        f.card_mut(TARGET)["locked"] = json!(true);
        f.append(TARGET, SIBLING);
        let mut state = json!({"attempts":[], "outcomes":{}});
        assert_eq!(f.prepare(&mut state), vec![0]);
        assert_eq!(state["attempts"][0]["edit"]["arguments"]["at"], CARRIER);
        assert_eq!(state["attempts"][0]["target_fingerprints"][TARGET], f.endpoint(TARGET)["fingerprint"]);
    }

    #[test]
    fn a_locked_carrier_refusal_blocks_the_write_without_scheduling_verification() {
        let f = Fixture::pair();
        let mut state = json!({"attempts":[], "outcomes":{}});
        let indices = f.prepare(&mut state);
        assert_eq!(indices, vec![0]);
        let refusal = json!({"error":"card_locked", "message":"The carrier's tree is locked.", "tree":"New", "cards":[CARRIER]});
        let mut request = |tool: &str, args: Value| {
            assert_eq!(tool, "apply_batch");
            assert_eq!(args["items"].as_array().unwrap().len(), 1);
            assert_eq!(args["items"][0]["arguments"]["at"], CARRIER);
            Ok(json!({"result": {
                "isError":true, "structuredContent":refusal, "content":[{"type":"text", "text":refusal.to_string()}],
            }}))
        };
        let mut written = Vec::new();
        write_chunk(&mut request, false, &mut state, &indices, &mut written);
        assert!(written.is_empty());
        assert_eq!(state["attempts"][0]["status"], "blocked");
        assert_eq!(state["outcomes"]["b001"]["status"], "blocked");
        assert!(state["outcomes"]["b001"]["detail"].as_str().unwrap().contains("card_locked"));
    }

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

    fn carrier_cycle(schema_two: bool) {
        let mut f = Fixture::new();
        let addresses = ["New/1|a", "Old/1|a", "New/1|b", "Old/1|b"];
        for at in addresses {
            f.add_card(at);
        }
        f.add_card(THIRD);
        for (i, &carrier) in addresses.iter().enumerate() {
            let target = addresses[(i + 1) % addresses.len()];
            f.add_pair(&format!("b{:03}", i + 1), carrier, target);
        }
        // The first carrier also writes a Bridge to a read-only target modified by a sibling.
        f.add_pair("b005", addresses[0], THIRD);
        if schema_two {
            let at = addresses[1];
            f.card_mut(at)["type"] = json!("model");
            f.card_mut(at)["model"] = json!({"head":{"address":at},"parts":[],"build":{}});
            f.ctx.index.category.insert(at.into(), "model".into());
            f.snapshot(at);
            f.compact_report();
        }
        f.append(THIRD, SIBLING);
        let mut state = json!({"schema":1,"report_id":f.report["report_id"],"attempts":[], "outcomes":{}});
        let indices = f.prepare(&mut state);
        assert_eq!(indices.len(), addresses.len());
        f.persist(&ps_items(&state["attempts"]));
        if schema_two {
            for &i in &indices {
                set_attempt(&mut state, i, "written_unverified", "lost the receipt after persistence");
            }
            f.bridge.save_state(&f.report, &state).unwrap();
            state = f.bridge.get_state(&f.report).unwrap();
            assert_eq!(state["schema"], 1);
            assert!(f.prepare(&mut state).is_empty(), "persisted carrier edits must never be resent");
            for attempt in ps_items(&state["attempts"]) {
                assert_eq!(attempt["status"], "verified");
            }
            assert_eq!(state["outcomes"]["b005"]["status"], "verified");
            return;
        }
        let confirmed = confirmed_intents(&state, &indices, &f.report, &f.ctx);
        assert_eq!(confirmed.len(), addresses.len());
        assert!(!confirmed.contains_key(THIRD));
        for i in indices {
            f.bridge.verify_into(&mut state, i, &f.report, &f.ctx, &confirmed, "verified");
            let id = state["attempts"][i]["ids"][0].as_str().unwrap();
            assert_eq!(state["attempts"][i]["status"], "verified", "{}", state["outcomes"][id]);
        }
        assert_eq!(state["outcomes"]["b005"]["status"], "verified");
    }

    #[test]
    fn simultaneous_carrier_cycle_verifies_all_persisted_intents() {
        carrier_cycle(false);
    }

    #[test]
    fn schema_two_simultaneous_carrier_cycle_recovers_the_schema_one_journal() {
        carrier_cycle(true);
    }

    #[test]
    fn schema_two_unavailable_model_evidence_cannot_authorize_target_reuse() {
        for missing_frozen in [true, false] {
            let mut f = Fixture::pair();
            f.model_target("推导");
            f.card_mut(TARGET)["model"]["head"] = json!({"address":"Old/1"});
            f.snapshot(TARGET);
            if missing_frozen {
                f.report["cards"][TARGET]["model"] = Value::Null;
            }
            f.compact_report();
            if !missing_frozen {
                f.card_mut(TARGET)["model"] = Value::Null;
                f.assert_status(&Value::Null, "stale");
            }
            f.append(TARGET, SIBLING);
            f.assert_status(&Value::Null, "stale");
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
