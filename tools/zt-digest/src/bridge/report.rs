//! The report half of the Bridge compiler: `Publish-Report` (proposals.json), `Load-Published`,
//! `Get-State`, `Render-Report` (report.md), `Report-Summary` (the last line), and
//! `Select-Proposals` (an accepted selection, checked again).

use super::answer::{self, Checked};
use super::canon::{self, ordinal_cmp, refuse, sort_unique_cs};
use super::{Bridge, ceq, field_of, get, message, ne_one};
use crate::ps::{self, ps_array, ps_count, ps_items, s, truthy};
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::sync::LazyLock;

static PROPOSAL_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^b[0-9]{3}$").unwrap());
const KIND_ORDER: [&str; 7] = ["corresponds", "contrasts", "illustrates", "relaxes", "objects", "rests-on", "specializes"];

/// `Validate-Published`: the report's schema and its content id, without the Citation key that
/// an apply also binds. The read-only projection of one selected report reuses this check
/// (§10.3, D258; S20-AC02), so a projection and an apply agree on what an immutable report is.
pub(super) fn validate_published(value: &Value) -> Result<()> {
    let id = format!("r-{}", canon::content_hash(value, &["report_id", "created_at"]));
    if !super::bridge_schema(value) || !ceq(get(value, "report_id"), &id) {
        return Err(refuse("invalid published report schema or fingerprint"));
    }
    super::validate_model_refs(value)
}

/// Write once, including when a process resumes after staging an artifact but before
/// moving current.json. A rerun with the same content id preserves the original bytes.
pub(super) fn write_immutable_json(path: &str, value: &Value, id_field: &str) -> Result<()> {
    let parent = Path::new(path).parent().context("Bridge artifact has no parent")?;
    std::fs::create_dir_all(parent)?;
    if !ps::exists(path) {
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        temporary.write_all(ps::json_pretty(value).as_bytes())?;
        temporary.as_file().sync_all()?;
        match temporary.persist_noclobber(path) {
            Ok(_) => return Ok(()),
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.error.into()),
        }
    }
    let existing = canon::read_json(path)?;
    if get(&existing, id_field) != get(value, id_field)
        || canon::content_hash(&existing, &[id_field, "created_at"]) != canon::content_hash(value, &[id_field, "created_at"])
    {
        bail!("Bridge immutable artifact already exists with different content: {path}");
    }
    Ok(())
}

fn proposal_outcomes(report: &Value, state: &Value) -> Vec<Value> {
    ps_items(get(report, "proposals")).into_iter().map(|bridge| {
        let id = field_of(&bridge, "id");
        let mut outcome = state["outcomes"].get(&id).cloned()
            .unwrap_or_else(|| json!({"status": "open", "detail": "Not accepted or applied."}));
        for name in ["id", "source", "carrier", "target", "section"] {
            outcome[name] = bridge[name].clone();
        }
        outcome
    }).collect()
}

pub(super) fn verified_proposals<'a>(report: &Value, state: &'a Value) -> impl Iterator<Item = Value> + 'a {
    ps_items(get(report, "proposals")).into_iter().filter(move |proposal| {
        state["outcomes"][field_of(proposal, "id")]["status"] == "verified"
    })
}

fn verified_new(report: &Value, state: &Value) -> Vec<Value> {
    verified_proposals(report, state).map(|proposal| {
        let mut pair = json!({"report_id": report["report_id"], "id": proposal["id"], "source": proposal["source"],
                              "carrier": proposal["carrier"], "target": proposal["target"], "kind": proposal["kind"]});
        let carrier = field_of(&proposal, "carrier");
        let target = field_of(&proposal, "target");
        let attempt = || state["attempts"].as_array().into_iter().flatten().find(|attempt| {
            attempt["status"] == "verified" && attempt["carrier"] == carrier
                && attempt["ids"].as_array().is_some_and(|ids| ids.contains(&proposal["id"]))
        });
        if let Some(id) = report["cards"][&carrier]["card_id"].as_str()
            .or_else(|| attempt()?.pointer("/edit/arguments/card_id")?.as_str())
        {
            pair["carrier_id"] = json!(id);
        }
        if let Some(id) = report["cards"][&target]["card_id"].as_str()
            .or_else(|| attempt()?["target_ids"][&target].as_str())
        {
            pair["target_id"] = json!(id);
        }
        pair
    }).collect()
}

pub(super) fn distinct_pairs(pairs: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    pairs.into_iter().filter(|pair| {
        let mut endpoints = [field_of(pair, "carrier").to_lowercase(), field_of(pair, "target").to_lowercase()];
        endpoints.sort();
        seen.insert(endpoints)
    }).collect()
}

fn verified_prior(report: &Value, state: &Value) -> Vec<Value> {
    distinct_pairs(ps_items(state.get("verified_prior").unwrap_or(&report["verified_prior"])))
}

fn accounting(report: &Value, state: &Value, outcomes: &[Value]) -> Value {
    let mut counts = report["counts"].clone();
    if !counts.is_object() {
        counts = json!({});
    }
    counts["selected_sources"] = report["counts"].get("selected_sources").unwrap_or(&report["counts"]["selected"]).clone();
    counts["selected"] = json!(["new", "earlier"].iter().map(|section| ps_items(&state["accepted"][*section]).len()).sum::<usize>());
    let count = |status: &str| outcomes.iter().filter(|o| o["status"] == status).count();
    let new = distinct_pairs(verified_new(report, state));
    let all = distinct_pairs(new.iter().cloned().chain(verified_prior(report, state)));
    counts["verified_new"] = json!(new.len());
    counts["verified_prior"] = json!(all.len() - new.len());
    counts["already_linked"] = json!(count("already_linked"));
    counts["unresolved"] = json!(outcomes.len() - count("verified") - count("already_linked"));
    counts
}

pub(crate) fn publication_counts(report: &Value, state: &Value) -> Value {
    let state = if state["report_id"].is_string() && state["report_id"] == report["report_id"] { state } else { &Value::Null };
    let counts = accounting(report, state, &proposal_outcomes(report, state));
    json!({"selected": counts["selected"], "verified_new": counts["verified_new"],
           "verified_prior": counts["verified_prior"], "already_linked": counts["already_linked"],
           "unresolved": counts["unresolved"]})
}

pub(crate) fn read_publication_journal(report_path: &Path, report_id: &str) -> Result<Value> {
    let id = Path::new(report_id);
    if id.file_name().and_then(|name| name.to_str()) != Some(report_id) {
        bail!("invalid Bridge report id `{report_id}`");
    }
    let report_dir = report_path.parent().context("Bridge report has no parent directory")?;
    let work = report_dir.parent()
        .filter(|parent| parent.file_name().is_some_and(|name| name == "reports"))
        .and_then(Path::parent)
        .unwrap_or(report_dir);
    let canonical = work.join("reports").join(id).join("state.json");
    let read = |path: &Path| match std::fs::symlink_metadata(path) {
        Ok(_) => crate::util::read_json(path).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }.with_context(|| format!("the Bridge apply journal is not readable at {}", path.display()));
    // A present but unreadable canonical journal must prevent publication.
    if let Some(state) = read(&canonical)? {
        return Ok(state);
    }
    Ok(read(&report_dir.join("state.json"))?.unwrap_or(Value::Null))
}

fn unresolved_selection(report: &Value, state: &Value) -> Vec<Value> {
    let accepted: HashSet<_> = ["new", "earlier"].iter()
        .flat_map(|section| ps_items(&state["accepted"][*section])).map(|v| s(&v)).collect();
    proposal_outcomes(report, state).into_iter().filter(|p| {
        accepted.contains(&field_of(p, "id")) && !super::cin(&p["status"], &["verified", "already_linked"])
    }).collect()
}

fn initial_state(report: &Value) -> Value {
    json!({"schema": 1, "report_id": report["report_id"], "accepted": {"new": [], "earlier": []},
           "outcomes": {}, "attempts": [], "status": report["status"],
           "verified_pairs": ps_items(&report["verified_prior"]), "stale_proposals": []})
}

pub(super) fn reconciliation_required(state: &Value) -> bool {
    let blocked = |row: &Value| super::cin(&row["status"], &["written_unverified", "conflict", "prepared", "blocked"]);
    ps_items(&state["attempts"]).iter().any(blocked)
        || state["outcomes"].as_object().is_some_and(|rows| rows.values().any(blocked))
}

pub(super) fn judge_incomplete(report: &Value) -> bool {
    ps_items(&report["refused"]).iter().any(|row| row["job"] != "report")
}

pub(super) fn has_apply_journal(state: &Value) -> bool {
    !ps_items(&state["attempts"]).is_empty()
        || state["outcomes"].as_object().is_some_and(|rows| !rows.is_empty())
        || ["new", "earlier"].iter().any(|section| !ps_items(&state["accepted"][*section]).is_empty())
}

/// Markdown escaping for one table cell.
pub fn cell(value: &Value) -> String {
    s(value).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('|', "\\|").replace('\r', " ").replace('\n', " ")
}

fn cell_str(text: &str) -> String {
    cell(&json!(text))
}

fn row(cells: &[Value]) -> String {
    format!("| {} |", cells.iter().map(cell).collect::<Vec<_>>().join(" | "))
}

fn proposal_evidence(plan: &Value, proposals: &[Value], payload: &mut Map<String, Value>) -> Result<()> {
    let available = plan["cards"].as_object().context("Bridge plan omitted Cards")?;
    let mut cards = Map::new();
    let mut shapes = Map::new();
    let mut fallbacks = Map::new();
    let mut sources = std::collections::BTreeMap::<String, Vec<Value>>::new();
    for proposal in proposals {
        for role in ["carrier", "target"] {
            let at = field_of(proposal, role);
            if !cards.contains_key(&at) {
                let mut card = super::frozen_card(plan, &at)?.clone();
                super::freeze_model(&mut card, plan, &mut shapes)?;
                cards.insert(at, card);
            }
        }
        let section = field_of(proposal, "section");
        let other = if section == "new" { "target" } else { "carrier" };
        sources.entry(field_of(proposal, "source")).or_default()
            .push(json!({"address": proposal[other], "direction": section}));
    }
    let no_tables = Map::new();
    let tables = plan["term_tables"].as_object().unwrap_or(&no_tables);
    for proposal in proposals {
        let carrier = &available[&field_of(proposal, "carrier")];
        let setting = super::model_setting(super::frozen_model(plan, carrier));
        super::insert_setting(&mut cards, available, setting);
        super::retain_fallback(&mut cards, available, tables, &mut fallbacks, &field_of(carrier, "book"), setting);
    }
    payload.insert("cards".into(), Value::Object(cards));
    payload.insert("model_shapes".into(), Value::Object(shapes));
    payload.insert("term_tables".into(), Value::Object(fallbacks));
    payload.insert("plan_sources".into(), json!(sources.into_iter().map(|(at, candidates)| {
        json!({"address": at, "candidates": candidates})
    }).collect::<Vec<_>>()));
    Ok(())
}

impl Bridge {
    /// `Publish-Report`: checks every job answer of the frozen plan, numbers the proposals, and
    /// writes the immutable proposals.json.
    pub(super) fn publish_report(&mut self, plan: &Value) -> Result<Value> {
        let mut proposals: Vec<Value> = Vec::new();
        let mut refused: Vec<Value> = Vec::new();
        let mut advisories: Vec<Value> = Vec::new();
        let mut outcomes = Map::new();
        for entry in ps_items(get(plan, "sources")) {
            let address = get(&entry, "address").clone();
            let with = ps_count(get(&entry, "candidates")) > 0;
            outcomes.insert(
                s(&address),
                json!({ "source": address, "outcome": if with { "failed" } else { "no_candidates" },
                        "why": if with { "No valid job output." } else { "No eligible candidate." } }),
            );
        }
        let mut completed = 0;
        for assignment in ps_items(get(plan, "jobs")) {
            let id = get(&assignment, "id").clone();
            let path = self.job_path("out", &s(&id), "json");
            if !ps::exists(&path) {
                refused.push(json!({ "job": id, "fault": "missing job output" }));
                continue;
            }
            let check = match canon::read_json(&path).and_then(|a| answer::test_answer(&a, plan, &assignment)) {
                Ok(check) => check,
                Err(e) => Checked { faults: vec![format!("BR1 {}", message(&e))], advisories: Vec::new(), proposals: Vec::new(), none: Vec::new() },
            };
            for fault in &check.faults {
                refused.push(json!({ "job": id, "fault": fault }));
            }
            advisories.extend(check.advisories.iter().map(|line| json!({ "job": id, "advisory": line })));
            proposals.extend(check.proposals.iter().cloned());
            for entry in &check.none {
                outcomes.insert(field_of(entry, "source"), json!({ "source": get(entry, "source"), "outcome": "none", "why": get(entry, "why") }));
            }
            if !check.proposals.is_empty() || !check.none.is_empty() {
                completed += 1;
            }
            for source in ps_items(get(&assignment, "sources")) {
                let key = s(&source);
                if check.proposals.iter().any(|p| ceq(get(p, "source"), &key)) {
                    outcomes.insert(key, json!({ "source": source, "outcome": "proposed", "why": "" }));
                } else if !ceq(&outcomes.get(&key).map(|o| o["outcome"].clone()).unwrap_or(Value::Null), "none") {
                    outcomes.insert(key, json!({ "source": source, "outcome": "refused", "why": check.faults.join(" | ") }));
                }
            }
        }
        // One sentence per directed pair: a second, different sentence refuses both.
        let mut pairs: Vec<(String, usize, bool)> = Vec::new();
        for (i, bridge) in proposals.iter().enumerate() {
            let key = format!("{}\0{}", field_of(bridge, "carrier"), field_of(bridge, "target"));
            match pairs.iter_mut().find(|(k, _, _)| *k == key) {
                None => pairs.push((key, i, false)),
                Some((_, first, conflict)) => {
                    let prior = &proposals[*first];
                    if field_of(prior, "sentence") != field_of(bridge, "sentence") || field_of(prior, "word") != field_of(bridge, "word") {
                        *conflict = true;
                        refused.push(json!({ "job": "report", "fault": format!("conflicting sentences for {} -> {}", field_of(bridge, "carrier"), field_of(bridge, "target")) }));
                    }
                }
            }
        }
        let mut ordered: Vec<(String, Value)> = pairs
            .iter()
            .filter(|(_, _, conflict)| !conflict)
            .map(|(_, i, _)| {
                let b = &proposals[*i];
                let key = ["source", "carrier", "target", "word", "sentence"].map(|k| field_of(b, k)).join("\0");
                (key, b.clone())
            })
            .collect();
        ordered.sort_by(|a, b| ordinal_cmp(&a.0, &b.0));
        let cards = get(plan, "cards");
        let mut published: Vec<Value> = Vec::new();
        for (n, (_, mut bridge)) in ordered.into_iter().enumerate() {
            let carrier_fp = get(cards.get(field_of(&bridge, "carrier")).unwrap_or(&Value::Null), "fingerprint").clone();
            let target_fp = get(cards.get(field_of(&bridge, "target")).unwrap_or(&Value::Null), "fingerprint").clone();
            let map = bridge.as_object_mut().expect("a proposal is an object");
            map.insert("id".into(), json!(format!("b{:03}", n + 1)));
            map.insert("carrier_fingerprint".into(), carrier_fp);
            map.insert("target_fingerprint".into(), target_fp);
            published.push(bridge);
        }
        for entry in outcomes.values_mut() {
            let source = field_of(entry, "source");
            entry["title"] = json!(field_of(&cards[&source], "title"));
            if ceq(get(entry, "outcome"), "proposed") && !published.iter().any(|b| ceq(get(b, "source"), &field_of(entry, "source"))) {
                entry["outcome"] = json!("refused");
                entry["why"] = json!("Conflicting pair was refused.");
            }
        }
        let section_count = |name: &str| published.iter().filter(|b| ceq(get(b, "section"), name)).count();
        let counts_in = get(plan, "counts");
        let mut counts = Map::new();
        counts.insert("eligible".into(), get(counts_in, "eligible").clone());
        counts.insert("selected_sources".into(), get(counts_in, "selected").clone());
        counts.insert("selected".into(), json!(0));
        counts.insert("verified_new".into(), json!(0));
        counts.insert("verified_prior".into(), json!(ps_items(&plan["renewal"]["verified_prior"]).len()));
        counts.insert("already_linked".into(), json!(0));
        counts.insert("unresolved".into(), json!(published.len()));
        counts.insert("omitted".into(), get(counts_in, "omitted").clone());
        counts.insert("with_candidates".into(), json!(ps_count(get(plan, "sources")) as i64 - ps_count(get(plan, "no_candidates")) as i64));
        counts.insert("proposals".into(), json!(published.len()));
        counts.insert("new".into(), json!(section_count("new")));
        counts.insert("earlier".into(), json!(section_count("earlier")));
        counts.insert("refused".into(), json!(refused.len()));
        counts.insert("advisories".into(), json!(advisories.len()));
        for class in ["proposed", "none", "no_candidates", "refused", "failed"] {
            counts.insert(format!("{class}_sources"), json!(outcomes.values().filter(|o| ceq(get(o, "outcome"), class)).count()));
        }
        let status = if ps_count(get(plan, "jobs")) > 0 && completed == 0 {
            "failed"
        } else if !refused.is_empty() {
            "partial"
        } else {
            "done"
        };
        let mut payload = Map::new();
        payload.insert("schema".into(), json!(2));
        payload.insert("plan_id".into(), get(plan, "plan_id").clone());
        payload.insert("citation_key".into(), json!(self.key));
        payload.insert("book_title".into(), json!(s(get(plan, "book_title"))));
        for field in ["profile", "options", "read_coverage", "empty_reason"] {
            payload.insert(field.into(), get(plan, field).clone());
        }
        proposal_evidence(plan, &published, &mut payload)?;
        payload.insert("proposals".into(), Value::Array(published));
        payload.insert("sources".into(), Value::Array(outcomes.into_values().collect()));
        payload.insert("omitted_sources".into(), Value::Array(ps_array(get(plan, "omitted_sources"))));
        payload.insert("refused".into(), Value::Array(refused));
        payload.insert("advisories".into(), Value::Array(advisories));
        payload.insert("counts".into(), Value::Object(counts));
        payload.insert("status".into(), json!(status));
        if !plan["renewal"].is_null() {
            let mut renewal = plan["renewal"].clone();
            renewal.as_object_mut().expect("Bridge renewal object").shift_remove("verified_prior");
            payload.insert("renewal".into(), renewal);
            payload.insert("verified_prior".into(), plan["renewal"]["verified_prior"].clone());
        }
        let mut payload = Value::Object(payload);
        super::validate_model_refs(&payload)?;
        let id = format!("r-{}", canon::content_hash(&payload, &["report_id", "created_at"]));
        payload["report_id"] = json!(id);
        payload["created_at"] = json!(canon::utc_now_o());
        let report_path = self.report_artifact(&id, "proposals.json");
        write_immutable_json(&report_path, &payload, "report_id")?;
        let payload = canon::read_json(&report_path)?;
        let plan_id = field_of(plan, "plan_id");
        if self.current.is_null() {
            let plan_path = Path::new(&self.work).join("plans").join(&plan_id).join("plan.json").display().to_string();
            write_immutable_json(&plan_path, plan, "plan_id")?;
            self.current = json!({"plan_id": plan_id, "plan_path": plan_path, "history": []});
        }
        self.current["report_id"] = json!(id);
        self.current["report_path"] = json!(report_path);
        self.current["state_path"] = json!(self.report_artifact(&id, "state.json"));
        self.current["plan_id"] = json!(plan_id);
        self.bind_current_paths()?;
        let canonical_state = self.state_path(&payload);
        let legacy_state = ps::join_path(&self.work, "state.json");
        let state = if ps::exists(&canonical_state) {
            self.read_state(&payload, &canonical_state)?
        } else if ps::exists(&legacy_state) && canon::read_json(&legacy_state)?["report_id"] == payload["report_id"] {
            self.read_state(&payload, &legacy_state)?
        } else {
            initial_state(&payload)
        };
        self.render_report(&payload, &state)?;
        self.save_state(&payload, &state)?;
        self.save_pointer()?;
        Ok(payload)
    }

    /// `Load-Published`.
    pub(super) fn load_published(&self) -> Result<Value> {
        self.load_published_with_plan(None)
    }

    pub(super) fn load_published_with_plan(&self, plan: Option<&Value>) -> Result<Value> {
        if self.pointer_has_plan && self.proposal_file.is_empty() {
            return Err(refuse("Bridge current generation has no published report"));
        }
        let value = canon::read_json(&self.proposal_file)?;
        validate_published(&value)?;
        if !ceq(get(&value, "citation_key"), &self.key) {
            return Err(refuse("invalid published report Citation key"));
        }
        if !self.pointer_report_id.is_empty() && value["report_id"] != self.pointer_report_id {
            return Err(refuse("mismatched Bridge generation: report_id differs from current.json"));
        }
        if !self.pointer_plan_id.is_empty() && value["plan_id"] != self.pointer_plan_id {
            return Err(refuse("mismatched Bridge generation: report plan_id differs from current.json"));
        }
        let loaded = (self.pointer_has_plan && plan.is_none()).then(|| self.load_plan()).transpose()?;
        if self.pointer_has_plan && plan.or(loaded.as_deref()).is_none_or(|p| value["plan_id"] != p["plan_id"]) {
            return Err(refuse("mismatched Bridge generation: report belongs to a different plan"));
        }
        Ok(value)
    }

    fn report_artifact(&self, id: &str, name: &str) -> String {
        Path::new(&self.work).join("reports").join(id).join(name).display().to_string()
    }

    pub(super) fn immutable_report_path(&self, published: &Value) -> Result<String> {
        let id = field_of(published, "report_id");
        let path = self.report_artifact(&id, "proposals.json");
        if self.proposal_file != path {
            // Keep the exact bytes of pre-pointer reports, including their historical root copy.
            let parent = Path::new(&path).parent().context("missing Bridge report directory")?;
            std::fs::create_dir_all(parent)?;
            if !ps::exists(&path) {
                let mut file = tempfile::NamedTempFile::new_in(parent)?;
                file.write_all(&std::fs::read(&self.proposal_file)?)?;
                file.as_file().sync_all()?;
                file.persist_noclobber(&path).map_err(|e| e.error)?;
            }
            let immutable = canon::read_json(&path)?;
            validate_published(&immutable)?;
            if immutable["report_id"] != published["report_id"] {
                return Err(refuse("mismatched Bridge generation: immutable copy belongs to a different report"));
            }
            if ps::exists(&ps::join_path(&self.work, "state.json")) {
                let state = self.get_state(published)?;
                self.save_state(published, &state)?;
            }
        }
        Ok(path)
    }

    fn pointer_journal_path(&self, published: &Value) -> Option<&str> {
        if self.pointer_has_plan && !self.proposal_file.is_empty()
            && (self.pointer_report_id.is_empty() || published["report_id"] == self.pointer_report_id)
        {
            self.pointer_state_path.as_deref()
        } else {
            None
        }
    }

    fn state_path(&self, published: &Value) -> String {
        self.pointer_journal_path(published).map(str::to_owned)
            .unwrap_or_else(|| self.report_artifact(&field_of(published, "report_id"), "state.json"))
    }

    pub(super) fn get_state(&self, published: &Value) -> Result<Value> {
        let canonical = self.state_path(published);
        let legacy = ps::join_path(&self.work, "state.json");
        if ps::exists(&canonical) {
            return self.read_state(published, &canonical);
        }
        if self.pointer_journal_path(published).is_some() {
            return Err(refuse(format!("Bridge apply journal is missing: {canonical}")));
        }
        if ps::exists(&legacy) {
            return self.read_state(published, &legacy);
        }
        Ok(initial_state(published))
    }

    fn read_state(&self, published: &Value, path: &str) -> Result<Value> {
        let state = canon::read_json(path)?;
        if ne_one(get(&state, "schema")) || !super::ceqv(get(&state, "report_id"), get(published, "report_id")) {
            return Err(refuse("apply state belongs to a different report"));
        }
        Ok(state)
    }

    pub(super) fn save_state(&self, published: &Value, state: &Value) -> Result<()> {
        let mut state = state.clone();
        let outcomes = proposal_outcomes(published, &state);
        state["counts"] = accounting(published, &state, &outcomes);
        state["unresolved_proposals"] = json!(unresolved_selection(published, &state));
        state["stale_proposals"] = json!(outcomes.iter().filter(|o| o["status"] == "stale").collect::<Vec<_>>());
        state["verified_pairs"] = json!(distinct_pairs(
            verified_new(published, &state).into_iter().chain(verified_prior(published, &state))
        ));
        let path = self.state_path(published);
        std::fs::create_dir_all(Path::new(&path).parent().context("missing Bridge state directory")?)?;
        super::save_bridge_json(&path, &state)?;
        let legacy = ps::join_path(&self.work, "state.json");
        if path != legacy {
            super::save_bridge_json(&legacy, &state)?;
        }
        Ok(())
    }

    pub(super) fn report_history_entry(&self) -> Result<Value> {
        let plan = ps::exists(&self.plan_file).then(|| self.load_plan()).transpose()?;
        let published = self.load_published_with_plan(plan.as_deref())?;
        let path = self.immutable_report_path(&published)?;
        let state = self.get_state(&published)?;
        if !ps::exists(&self.state_path(&published)) {
            self.save_state(&published, &state)?;
        }
        let plan_id = field_of(&published, "plan_id");
        let plan_path = if let Some(plan) = plan {
            if plan["plan_id"] != published["plan_id"] {
                return Err(refuse("Bridge report history does not match its plan"));
            }
            let path = Path::new(&self.work).join("plans").join(&plan_id).join("plan.json").display().to_string();
            write_immutable_json(&path, &plan, "plan_id")?;
            json!(path)
        } else {
            Value::Null
        };
        Ok(json!({"plan_id": plan_id, "plan_path": plan_path, "report_id": published["report_id"],
                  "report_path": path, "state_path": self.state_path(&published)}))
    }

    pub(super) fn renewal_input(&self) -> Result<Value> {
        if !self.renew || !ps::exists(&self.proposal_file) {
            return Ok(Value::Null);
        }
        let published = self.load_published()?;
        let state = self.get_state(&published)?;
        let unresolved = unresolved_selection(&published, &state);
        if reconciliation_required(&state) || unresolved.iter().any(|row| row["status"] != "stale") {
            return Err(refuse("Bridge renewal requires reconciling outstanding attempts with bridge -Step apply -Apply on this report"));
        }
        let proposals: Vec<_> = proposal_outcomes(&published, &state).into_iter()
            .filter(|row| row["status"] == "stale").collect();
        if published["status"] != "done" || proposals.is_empty() {
            return Ok(Value::Null);
        }
        Ok(json!({
            "from_report_id": get(&published, "report_id"),
            "proposals": proposals,
            "verified_prior": verified_new(&published, &state).into_iter()
                .chain(verified_prior(&published, &state)).collect::<Vec<_>>(),
            "archive_identity": published["read_coverage"]["archive_identity"],
        }))
    }

    /// `Render-Report`: report.md.
    pub(super) fn render_report(&self, published: &Value, state: &Value) -> Result<()> {
        let mut lines: Vec<String> = Vec::new();
        let key = get(published, "citation_key");
        let title = get(published, "book_title");
        let book = if truthy(title) { format!("{}（{}）", s(title), s(key)) } else { s(key) };
        let options = get(published, "options");
        lines.push(format!("# 跨书桥接报告：{book}"));
        lines.push("Owner: Xingtong Chen".into());
        lines.push(String::new());
        lines.push(format!("Plan: {}", field_of(published, "plan_id")));
        lines.push(format!("Report: {}", field_of(published, "report_id")));
        lines.push(format!(
            "Generated: {}. Profile: {}. Source limit: {}. Similarity candidates: {}, plus at most two term matches.",
            field_of(published, "created_at"),
            field_of(published, "profile"),
            field_of(options, "max_sources"),
            field_of(options, "candidates")
        ));
        lines.push("Retrieval uses title twice plus excerpt, existing 80-term TF-IDF, and literal preferred terms. This is a bounded search, not an exhaustive semantic search. Attribution is inferred at planning time.".into());
        lines.push(format!("Status: {}. Counts: {}.", field_of(published, "status"), ps::json_compact(get(published, "counts"))));
        lines.push(format!("Read coverage: {}.", ps::json_compact(get(published, "read_coverage"))));
        if truthy(get(published, "empty_reason")) {
            lines.push(field_of(published, "empty_reason"));
        }
        lines.push("Acceptance is for these exact sentences and this report id. New and earlier carriers require separate selections. A digest run applies every new-carrier proposal of its own report at once; earlier carriers write into another book and need an explicit selection.".into());
        lines.push(String::new());
        lines.push("## 按目标书".into());
        lines.push(String::new());
        lines.push(format!("| Target book or bucket | Proposals | {} |", KIND_ORDER.join(" | ")));
        lines.push(format!("| --- | --- |{}", " --- |".repeat(KIND_ORDER.len())));
        let cards = get(published, "cards");
        let card = |at: &str| cards.get(at).cloned().unwrap_or(Value::Null);
        let proposals = ps_items(get(published, "proposals"));
        let mut groups: Vec<(String, i64, Vec<(String, i64)>)> = Vec::new();
        for bridge in &proposals {
            let other = if ceq(get(bridge, "section"), "earlier") { card(&field_of(bridge, "carrier")) } else { card(&field_of(bridge, "target")) };
            let bucket = if ceq(get(&other, "workspace"), "human") {
                "human".to_string()
            } else if truthy(get(&other, "book")) {
                field_of(&other, "book")
            } else {
                "unattributed".to_string()
            };
            let at = match groups.iter().position(|g| g.0 == bucket) {
                Some(at) => at,
                None => {
                    groups.push((bucket, 0, Vec::new()));
                    groups.len() - 1
                }
            };
            let group = &mut groups[at];
            group.1 += 1;
            let kind = field_of(bridge, "kind");
            match group.2.iter_mut().find(|(k, _)| ps::key(k) == ps::key(&kind)) {
                Some((_, n)) => *n += 1,
                None => group.2.push((kind, 1)),
            }
        }
        groups.sort_by(|a, b| ordinal_cmp(&a.0, &b.0));
        for (bucket, total, kinds) in &groups {
            let counts: Vec<String> = KIND_ORDER.iter().map(|k| kinds.iter().find(|(x, _)| ps::key(x) == *k).map_or(0, |(_, n)| *n).to_string()).collect();
            lines.push(format!("| {} | {total} | {} |", cell_str(bucket), counts.join(" | ")));
        }
        let outcomes = get(state, "outcomes");
        for section in ["new", "earlier"] {
            lines.push(String::new());
            lines.push(if section == "new" { "## 写入新书卡片的提议" } else { "## 写入旧书卡片的提议（需要单独同意）" }.into());
            lines.push(String::new());
            lines.push("| id | Source | Carrier | Relation | Target | Exact sentence | Reason | State |".into());
            lines.push("| --- | --- | --- | --- | --- | --- | --- | --- |".into());
            for bridge in proposals.iter().filter(|b| ceq(get(b, "section"), section)) {
                let (carrier, target) = (card(&field_of(bridge, "carrier")), card(&field_of(bridge, "target")));
                let id = field_of(bridge, "id");
                let status = match outcomes.get(&id) {
                    Some(o) => get(o, "status").clone(),
                    None => json!("open"),
                };
                let source = field_of(bridge, "source");
                lines.push(row(&[
                    get(bridge, "id").clone(),
                    json!(format!("{source} {}", field_of(&card(&source), "title"))),
                    json!(format!("{} {}", field_of(bridge, "carrier"), field_of(&carrier, "title"))),
                    get(bridge, "word").clone(),
                    json!(format!("{} {}", field_of(bridge, "target"), field_of(&target, "title"))),
                    get(bridge, "sentence").clone(),
                    get(bridge, "why").clone(),
                    status,
                ]));
            }
        }
        lines.extend(["", "## 没有桥接的源卡", "", "| Source | Outcome | Reason |", "| --- | --- | --- |"].map(String::from));
        for entry in ps_items(get(published, "sources")) {
            if !ceq(get(&entry, "outcome"), "proposed") {
                let source = field_of(&entry, "source");
                let title = entry["title"].as_str().map(str::to_owned)
                    .or_else(|| cards.get(&source).map(|c| field_of(c, "title"))).unwrap_or_default();
                lines.push(row(&[json!(format!("{source} {title}")), get(&entry, "outcome").clone(), get(&entry, "why").clone()]));
            }
        }
        lines.extend(["", "## 因上限而未选的源卡", "", "| Source | Title | Reason |", "| --- | --- | --- |"].map(String::from));
        for entry in ps_items(get(published, "omitted_sources")) {
            if truthy(&entry) {
                lines.push(format!("| {} | {} | Source cap |", cell(get(&entry, "address")), cell(get(&entry, "title"))));
            }
        }
        lines.extend(["", "## 拒绝和失败", "", "| Job | Fault |", "| --- | --- |"].map(String::from));
        for entry in ps_items(get(published, "refused")) {
            lines.push(format!("| {} | {} |", cell(get(&entry, "job")), cell(get(&entry, "fault"))));
        }
        let advisories = ps_items(get(published, "advisories"));
        if !advisories.is_empty() {
            lines.extend(["", "## 建议", "", "| Job | Advisory |", "| --- | --- |"].map(String::from));
            for entry in advisories {
                lines.push(row(&[entry["job"].clone(), entry["advisory"].clone()]));
            }
        }
        lines.extend(["", "## 应用与未完成的验证", "", "| id | Carrier | State | Detail |", "| --- | --- | --- | --- |"].map(String::from));
        if let Some(map) = outcomes.as_object() {
            for (id, o) in map {
                lines.push(row(&[json!(id), get(o, "carrier").clone(), get(o, "status").clone(), get(o, "detail").clone()]));
            }
        }
        lines.push(format!("Apply counts: {}.", ps::json_compact(&accounting(published, state, &proposal_outcomes(published, state)))));
        let text = lines.join("\n") + "\n";
        let path = self.report_artifact(&field_of(published, "report_id"), "report.md");
        std::fs::create_dir_all(Path::new(&path).parent().context("missing Bridge report directory")?)?;
        crate::util::write_atomic(&path, &text)?;
        if !self.has_history() {
            crate::util::write_atomic(ps::join_path(&self.work, "report.md"), &text)?;
        }
        Ok(())
    }

    /// `Report-Summary`: the last line of report and apply.
    pub(super) fn report_summary(&self, published: &Value, state: &Value, what: &str) -> Value {
        let status = if ceq(get(published, "status"), "done") { get(state, "status").clone() } else { get(published, "status").clone() };
        let outcomes = proposal_outcomes(published, state);
        let counts = accounting(published, state, &outcomes);
        let mut by_status: Vec<(String, i64)> = Vec::new();
        for o in &outcomes {
            let k = field_of(o, "status");
            match by_status.iter_mut().find(|(x, _)| ps::key(x) == ps::key(&k)) {
                Some((_, n)) => *n += 1,
                None => by_status.push((k, 1)),
            }
        }
        let by_status: Map<String, Value> = by_status.into_iter().map(|(k, n)| (k, json!(n))).collect();
        let changed = sort_unique_cs(
            ps_items(get(state, "attempts"))
                .iter()
                .filter(|a| super::cin(get(a, "status"), &["verified", "written_unverified"]))
                .map(|a| field_of(a, "carrier")),
        );
        let few = outcomes.len() <= 30;
        let mut out = Map::new();
        out.insert("ok".into(), json!(super::cin(&status, &["done", "skipped"])));
        out.insert("step".into(), json!(what));
        out.insert("status".into(), status);
        out.insert("judge_status".into(), published["status"].clone());
        out.insert("citation_key".into(), json!(self.key));
        out.insert("plan_id".into(), get(published, "plan_id").clone());
        out.insert("report_id".into(), get(published, "report_id").clone());
        out.insert("counts".into(), counts);
        out.insert("outcome_counts".into(), Value::Object(by_status));
        out.insert("outcomes".into(), Value::Array(if few { outcomes } else { Vec::new() }));
        out.insert("outcomes_in".into(), if few { json!("") } else { json!(self.state_path(published)) });
        out.insert("changed_carriers".into(), json!(changed));
        let id = field_of(published, "report_id");
        out.insert("report".into(), json!(self.report_artifact(&id, "report.md")));
        out.insert("report_path".into(), json!(self.proposal_file));
        out.insert("state_path".into(), json!(self.state_path(published)));
        Value::Object(out)
    }

    /// `Select-Proposals`: the accepted proposals (-Accept for new carriers, -AcceptEarlier for
    /// earlier ones), bound to -ReportId and checked again as one answer.
    pub(super) fn select_proposals(&self, published: &Value) -> Result<Vec<Value>> {
        if (!self.accept.is_empty() || !self.accept_earlier.is_empty() || self.apply) && !ceq(get(published, "report_id"), &self.report_id) {
            return Err(refuse("acceptance must name this exact published report id"));
        }
        let proposals = ps_items(get(published, "proposals"));
        let mut chosen: Vec<Value> = Vec::new();
        let mut ids: HashSet<String> = HashSet::new();
        for section in ["new", "earlier"] {
            let input = if section == "new" { &self.accept } else { &self.accept_earlier };
            if input.is_empty() {
                continue;
            }
            let values: Vec<String> = if input == "all" {
                proposals.iter().filter(|p| ceq(get(p, "section"), section)).map(|p| field_of(p, "id")).collect()
            } else {
                input.split(',').map(|v| v.trim().to_string()).collect()
            };
            for id in values {
                if !PROPOSAL_ID.is_match(&id) || !ids.insert(id.clone()) {
                    return Err(refuse("invalid or repeated accepted proposal id"));
                }
                let found: Vec<&Value> = proposals.iter().filter(|p| ceq(get(p, "id"), &id) && ceq(get(p, "section"), section)).collect();
                if found.len() != 1 {
                    return Err(refuse("unknown id or id in the wrong acceptance section"));
                }
                chosen.push(found[0].clone());
            }
        }
        let empty_new = self.apply && self.accept == "all" && self.accept_earlier.is_empty()
            && published["counts"]["new"] == 0;
        if chosen.is_empty() && (self.apply || !self.report_id.is_empty()) && !empty_new {
            return Err(refuse("a report id or write switch requires a nonempty accepted selection"));
        }
        if !chosen.is_empty() {
            let sources = sort_unique_cs(chosen.iter().map(|b| field_of(b, "source")));
            let answer_sources: Vec<Value> = sources
                .iter()
                .map(|source| json!({ "source": source, "bridges": chosen.iter().filter(|b| ceq(get(b, "source"), source)).cloned().collect::<Vec<_>>(), "none": "" }))
                .collect();
            let answer = json!({ "schema": 1, "plan_id": get(published, "plan_id"), "job": "apply", "sources": answer_sources });
            let view = json!({ "schema": get(published, "schema"), "plan_id": get(published, "plan_id"), "citation_key": get(published, "citation_key"), "profile": get(published, "profile"),
                               "options": get(published, "options"), "cards": get(published, "cards"), "term_tables": get(published, "term_tables"),
                               "model_shapes": get(published, "model_shapes"),
                               "sources": get(published, "plan_sources"), "renewal": get(published, "renewal") });
            let Checked { faults, .. } = answer::test_answer(&answer, &view, &json!({ "id": "apply", "sources": sources }))?;
            if !faults.is_empty() {
                return Err(refuse(format!("accepted proposals fail validation: {}", faults.join(" | "))));
            }
        }
        Ok(chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::tests::judging_fixture;

    #[test]
    fn report_and_accepted_selection_keep_r6_advice_nonblocking() {
        let dir = tempfile::tempdir().unwrap();
        let (mut bridge, plan) = judging_fixture(dir.path());
        let advisory = "bridge-draft R6 (advisory) uses another term";
        let published = answer::with_sentence_lines(&[advisory], || bridge.publish_report(&plan)).unwrap();
        assert_eq!(published["status"], "done");
        assert_eq!(published["counts"]["proposals"], 2);
        assert_eq!(published["counts"]["refused"], 0);
        assert_eq!(published["counts"]["advisories"], 2);
        let markdown = std::fs::read_to_string(dir.path().join("report.md")).unwrap();
        assert!(markdown.contains(advisory));
        bridge.report_id = field_of(&published, "report_id");
        bridge.accept = "b001".into();
        assert_eq!(answer::with_sentence_lines(&[advisory], || bridge.select_proposals(&published)).unwrap().len(), 1);
        for blocking in ["bridge-draft R6 uses another term", "bridge-draft R6 message includes (advisory) text"] {
            let refusal = answer::with_sentence_lines(&[blocking], || bridge.select_proposals(&published)).unwrap_err();
            assert!(refusal.to_string().contains(blocking));
            let report = answer::with_sentence_lines(&[blocking], || bridge.publish_report(&plan)).unwrap();
            assert_eq!(report["status"], "failed");
            assert_eq!(report["counts"]["proposals"], 0);
            assert_eq!(report["counts"]["refused"], 2);
            assert_eq!(report["counts"]["advisories"], 0);
        }
    }
}
