//! Plan one model block from its ledger claims and one scoped archive read.

use super::*;
use std::fs;

const CLAIM_CHUNK: usize = 64;

pub(super) struct ModelSnapshot {
    pub(super) revision: u64,
    pub(super) models: HashMap<String, Value>,
    pub(super) head_cards: HashMap<String, Value>,
    missing: Vec<Value>,
}

pub(super) fn read_models(
    key: &str,
    identity: &Value,
    heads: &BTreeSet<String>,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Option<ModelSnapshot>> {
    if heads.is_empty() {
        return Ok(None);
    }
    let heads = heads.iter().collect::<Vec<_>>();
    let mut width = heads.len();
    let mut start = 0;
    let mut revision = None;
    let mut missing = Vec::new();
    let mut models = HashMap::new();
    let mut head_cards = HashMap::new();
    while start < heads.len() {
        let chunk = &heads[start..(start + width).min(heads.len())];
        let result = call("get_tree_models", json!({"tree": key, "heads": chunk, "include_bodies": true}));
        let read_limit = match &result {
            Ok(reply) => reply["code"] == "read_limit",
            // Zt::call exposes the server's error message rather than its structured code.
            Err(error) => {
                let message = error.to_string();
                let message = message.strip_prefix("zt: ").unwrap_or(&message);
                message == "read_limit" || message.starts_with("read_limit:")
                    || message.starts_with("read limit exceeded for ")
            }
        };
        if read_limit && chunk.len() > 1 {
            width = chunk.len() / 2;
            continue;
        }
        let mut reply = result?;
        if read_limit {
            bail!("get_tree_models read_limit for {}", chunk[0]);
        }
        if &reply["archive_identity"] != identity {
            bail!("archive_identity_mismatch: model snapshot differs from prepared contract");
        }
        if reply["tree"] != key || reply["complete"] != true {
            bail!("incomplete model snapshot for {key}");
        }
        let observed = reply["archive_revision"].as_u64().context("missing model snapshot revision")?;
        if *revision.get_or_insert(observed) != observed {
            bail!("read_view_changed: model snapshot crossed archive revisions");
        }
        let mut omissions = reply["missing"].take();
        let omissions = omissions.as_array_mut().context("missing model snapshot omissions")?;
        let reports = reply["models"].as_array_mut().context("missing model snapshot reports")?;
        if reports.len() + omissions.len() != chunk.len() {
            bail!("incomplete model snapshot head coverage for {key}");
        }
        for model in reports.drain(..) {
            let head = field(&model["head"], "address")?.to_string();
            if models.insert(head.clone(), model).is_some() {
                bail!("duplicate model snapshot report for {head}");
            }
        }
        missing.append(omissions);
        if let Value::Object(cards) = reply["head_cards"].take() {
            head_cards.extend(cards.into_iter()
                .filter(|(at, card)| card["address"].as_str() == Some(at.as_str())));
        }
        start += chunk.len();
    }
    Ok(Some(ModelSnapshot { revision: revision.context("missing model snapshot revision")?, models, head_cards, missing }))
}

fn claim_head(inputs: &Value) -> Result<&str> {
    model_header(inputs).or_else(|error| {
        ["model", "address"].into_iter().find_map(|name| {
            inputs[name].as_str().filter(|head| !head.is_empty())
        }).ok_or(error)
    })
}

/// A published units manifest is written last. Its unit/token pairs already belong to a block.
fn published_claims(work: &Path, published: &mut HashSet<(String, i64)>) -> Result<()> {
    if !work.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(work)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(suffix) = name.to_str().and_then(|name| name.strip_prefix("units")) else { continue };
        if !(suffix == ".json" || (suffix.starts_with('.') && suffix.ends_with(".json"))) {
            continue;
        }
        if !["models", "batches"].iter().all(|base| work.join(format!("{base}{suffix}")).is_file()) {
            continue;
        }
        let Ok(units) = util::read_json(entry.path()) else { continue };
        published.extend(ps::list(&units).into_iter().filter_map(|unit| {
            Some((unit["id"].as_str()?.to_string(), unit["token"].as_i64()?))
        }));
    }
    Ok(())
}

fn recover_claims(p: &Prepared, owner: &str, take: usize, work: &Path) -> Result<Vec<Value>> {
    // Requeue this owner's expired claims so the next claim block can pick them up.
    let _ = reclaim_filtered(p, None, Some("models"), None, false, None, None, Some(owner), false)?;
    let conn = connect(&p.out.join("ledger.sqlite3"), false)?;
    verify_binding(&conn, p)?;
    let mut stmt = conn.prepare(
        "SELECT id,claim_token,lease_until,input_hash,inputs_json FROM units
         WHERE layer='models' AND state='claimed' AND owner=?1 AND lease_until>?2
         ORDER BY logical_key,revision,id",
    )?;
    let now = now_seconds();
    let mut held = stmt.query(params![owner, now])?;
    if take == 0 || held.next()?.is_none() {
        return Ok(Vec::new());
    }
    drop(held);
    let drive = p.out.join("models").join("drive");
    let mut published = HashSet::new();
    published_claims(&drive, &mut published)?;
    if work != drive {
        published_claims(work, &mut published)?;
    }
    let mut units = Vec::new();
    let mut held = stmt.query(params![owner, now])?;
    while let Some(row) = held.next()? {
        let id: String = row.get(0)?;
        let token: i64 = row.get(1)?;
        if published.contains(&(id.clone(), token)) {
            continue;
        }
        let lease_until: i64 = row.get(2)?;
        let input_hash: String = row.get(3)?;
        let inputs: Value = serde_json::from_str(&row.get::<_, String>(4)?)?;
        units.push(json!({"id": id, "owner": owner, "token": token, "lease_until": lease_until,
            "lease_seconds": lease_until - now, "input_hash": input_hash, "inputs": inputs}));
        if units.len() == take {
            break;
        }
    }
    Ok(units)
}

fn claim_blocks(
    take: usize,
    mut units: Vec<Value>,
    mut next_block: impl FnMut(i64, &BTreeSet<String>) -> Result<Value>,
) -> Result<Vec<Value>> {
    let mut admitted = units.iter().map(|unit| s(&unit["id"])).collect::<BTreeSet<_>>();
    while units.len() < take {
        let size = (take - units.len()).min(CLAIM_CHUNK);
        let mut claimed = next_block(size as i64, &admitted)?;
        let block = claimed["units"].as_array_mut().context("ledger claim omitted units")?;
        let count = block.len();
        for unit in block.drain(..) {
            admitted.insert(field(&unit, "id")?.to_string());
            units.push(unit);
        }
        if count < size {
            break;
        }
    }
    Ok(units)
}

fn owned_groups(out: &Path) -> Result<ps::CiMap<i64>> {
    let staging = out.to_string_lossy();
    let mut groups = ps::CiMap::new();
    for name in ps::child_files(&staging, "owned-g", ".txt") {
        let group = ps::int(&json!(&name[7..name.len() - 4]))?;
        for address in ps::read_lines(&ps::join(&staging, &name))? {
            if !address.trim().is_empty() {
                groups.insert(address.trim(), group);
            }
        }
    }
    Ok(groups)
}

fn summaries(snapshot: &ModelSnapshot, groups: &ps::CiMap<i64>) -> Result<Vec<Value>> {
    if !snapshot.missing.is_empty() {
        bail!("stale_content: missing claimed model heads {}", json!(snapshot.missing));
    }
    let mut models = Vec::with_capacity(snapshot.models.len());
    for (address, model) in &snapshot.models {
        let head = &model["head"];
        let parts = ps::list(&model["parts"]);
        let is_placeholder = |card: &Value| crate::report::is_placeholder(&s(&card["title"]), &s(&card["body"]));
        let mut placeholders = Vec::new();
        if is_placeholder(head) {
            placeholders.push(address.clone());
        }
        placeholders.extend(parts.iter().filter(|part| is_placeholder(part)).map(|part| s(&part["address"])));
        let prefix = format!("{}|", address.to_lowercase());
        let own = parts.iter().filter(|part| s(&part["address"]).to_lowercase().starts_with(&prefix)).count();
        let faults: usize = [
            "closure", "forward", "unanchored", "beyond_level", "import_target", "import_cycle",
            "empirical_shape", "estimate_unbound", "spec_unbound", "test_unbound", "variable_uncovered",
            "formal_shape", "setting_dependency", "criterion_unbound", "result_unbound",
            "proof_unbound", "experiment_unbound", "symbol_uncovered",
        ].iter().map(|name| ps::list(&model["build"][*name]).len()).sum();
        let title = snapshot.head_cards.get(address).map_or(&head["title"], |card| &card["title"]);
        models.push(json!({
            "address": address, "title": title, "group": groups.get(address), "level": model["level"],
            "form": model["form"], "parts": own, "todo": placeholders.len(), "placeholders": placeholders,
            "issues": ps::list(&model["issues"]).len(), "faults": faults,
        }));
    }
    models.sort_by(|a, b| ps::culture_cmp(&s(&a["address"]), &s(&b["address"])));
    Ok(models)
}

fn build_statuses(out: &Path) -> ps::CiMap<String> {
    let mut states = Vec::new();
    for entry in fs::read_dir(out.join("models")).into_iter().flatten().flatten() {
        let path = entry.path().join("state.json");
        if let Ok(modified) = fs::metadata(&path).and_then(|metadata| metadata.modified()) {
            states.push((modified, path));
        }
    }
    states.sort();
    let mut statuses = ps::CiMap::new();
    for (_, path) in states {
        if let Ok(state) = util::read_json(path)
            && let Some(models) = state["models"].as_object()
        {
            for (address, model) in models {
                statuses.insert(address, s(&model["status"]));
            }
        }
    }
    statuses
}

fn batches(models: &[Value], statuses: &ps::CiMap<String>, a: &Args, sizes: [usize; 3]) -> Vec<Value> {
    let csv = |name| a.str(name).split(',').filter(|item| !item.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let only = csv("Only");
    let skip = csv("SkipForms");
    let level = a.str("Level");
    let mut todo = Vec::new();
    for model in models {
        let address = s(&model["address"]);
        if ps::is_in(&s(&model["form"]), &skip) || (!only.is_empty() && !ps::is_in(&address, &only)) {
            continue;
        }
        let actual = s(&model["level"]);
        let failed = statuses.get(&address).is_some_and(|status| !status.is_empty() && !ps::is_in(status, &MODEL_STATES));
        let built = model["parts"].as_u64().unwrap_or(0) > 0
            && ["issues", "todo", "faults"].iter().all(|key| model[*key] == 0);
        if built && !failed && !a.flag("Rebuild") && (level.is_empty() || ps::eq(&level, &actual)) {
            continue;
        }
        let group = model["group"].as_i64().filter(|group| *group != 0).unwrap_or_else(|| {
            address.split_once('/').and_then(|(_, path)| path.split('|').next())
                .and_then(|group| group.parse().ok()).unwrap_or(0)
        });
        let effective = if level.is_empty() { &actual } else { &level };
        let kind = if ps::eq(effective, "concept") { 0 } else if ps::eq(effective, "empirical") { 2 } else { 1 };
        todo.push((group, address, kind));
    }
    todo.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| ps::culture_cmp(&a.1, &b.1)));
    let mut batches = Vec::new();
    for (index, kind) in ["concept", "formal", "empirical"].into_iter().enumerate() {
        let addresses = todo.iter().filter(|model| model.2 == index).map(|model| &model.1).collect::<Vec<_>>();
        batches.extend(addresses.chunks(sizes[index]).map(|part| json!({"kind": kind, "models": part})));
    }
    batches
}

fn gate(p: &Prepared) -> Result<Value> {
    let mut conn = writer(p)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    verify_binding(&tx, p)?;
    close_enumerations(&tx)?;
    tx.commit()?;
    Ok(gate_brief(&status_lean(&p.out, "models", None)?, "models"))
}

fn save(path: &Path, value: &Value) -> Result<()> {
    fs::create_dir_all(path.parent().context("missing model manifest directory")?)?;
    util::write_atomic(path, &serde_json::to_string_pretty(value)?)
}

fn reply(p: &Prepared, mut line: Value, detail: Value, lane: &str, exit: i32) -> Result<i32> {
    let name = if lane.is_empty() { "start.json".into() } else { format!("start.{lane}.json") };
    let path = p.out.join("models").join("drive-lines").join(name);
    save(&path, &json!({"line": line, "detail": detail}))?;
    line["detail"] = json!(path);
    util::print_line(&util::compact(&line))?;
    Ok(exit)
}

fn start_args(argv: &[String]) -> Result<Args> {
    // Shared model-steps options are accepted so its start can forward the same arguments.
    Args::parse(argv, &[
        "Out", "Work", "CitationKey", "Owner", "Take", "Lease", "Only", "SkipForms", "Level",
        "PerConcept", "PerSonnet", "PerEmpirical", "Lane", "Step", "Models", "Units", "Need",
        "BriefDoc", "FillDoc", "ReviewDoc", "MaxSentences", "MaxChars", "MaxSteps",
        "MaxExplainSentences", "MaxExplainChars", "Tool",
    ], &["KeepClaims", "ReleaseAll", "Rebuild", "Changed", "IndependentReview", "Batch", "SkipRenew"])
}

pub(super) fn cli(argv: &[String]) -> Result<i32> {
    let a = start_args(argv)?;
    if !a.positional.is_empty() {
        bail!("unexpected model-start arguments: {}", a.positional.join(" "));
    }
    if a.has("Step") {
        a.choice("Step", &["start"])?;
    }
    if a.has("Models") && !a.str("Models").split(',').any(|item| !item.trim().is_empty()) {
        bail!("start requires a non-empty -Models selection");
    }
    let out = a.required("Out")?;
    let owner = a.str_or("Owner", "models");
    if owner.trim().is_empty() || owner.len() > 256 {
        bail!("-Owner must be nonempty and at most 256 bytes");
    }
    let take = a.int_or("Take", 8)?;
    let lease = a.int_or("Lease", 7200)?;
    if !(0..=i64::from(i32::MAX)).contains(&take) || !(0..=LEASE_MAX).contains(&lease) {
        bail!("-Take must be a nonnegative 32-bit integer and -Lease must be from 0 through {LEASE_MAX}");
    }
    let sizes = [
        a.int_or("PerConcept", 2)?.max(1) as usize,
        a.int_or("PerSonnet", 8)?.max(1) as usize,
        a.int_or("PerEmpirical", 4)?.max(1) as usize,
    ];
    let lane = a.str("Lane");
    if lane.chars().any(|ch| ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        bail!("-Lane must be usable in a manifest filename");
    }
    let _timing = crate::zt::timing("model-start");
    let (p, mut zt) = Prepared::open(&out, true)?;
    let key = field(&p.contract, "citation_key")?;
    let citation_key = a.str("CitationKey");
    if !citation_key.trim().is_empty() && !ps::eq(citation_key.trim(), key) {
        bail!("-CitationKey does not match the prepared book {key}");
    }
    if let Some(refusal) = crate::lockcheck::preflight_strict(&mut zt, "model-start", "start", key)? {
        return crate::lockcheck::stop("model-start", &refusal);
    }
    // A retry under the same owner must not recover claims another start is still publishing.
    let _guard = unit_guard(&p, &format!("model-start/{owner}"))?;
    drain_pending_if_any(&p.out)?;
    let default_work = p.out.join("models").join("drive");
    let work = Some(a.str("Work")).filter(|path| !path.trim().is_empty()).map(PathBuf::from).unwrap_or(default_work);
    let take = take as usize;
    let recovered = if a.flag("KeepClaims") {
        recover_claims(&p, &owner, take, &work)?
    } else {
        let owner_fence = (!a.flag("ReleaseAll")).then_some(owner.as_str());
        let release = reclaim_filtered(&p, None, Some("models"), None, true, None, None, owner_fence, false)?;
        if let Some(first) = ps::list(&release["blocked"]).into_iter().chain(ps::list(&release["skipped"])).next() {
            let error = format!("{}: {}", s(&first["unit"]), s(&first["reason"]));
            return reply(&p, json!({"ok": false, "step": "release", "code": first["reason"], "error": error}), release, &lane, 2);
        }
        Vec::new()
    };
    let units = claim_blocks(take, recovered, |size, admitted| {
        next_filtered(&p, "models", Some(size), &owner, 0, lease, None, None,
            (!admitted.is_empty()).then_some(admitted))
    })?;
    let heads = units.iter().map(|unit| {
        claim_head(&unit["inputs"]).map(str::to_string).with_context(|| format!("claim {}", unit["id"]))
    }).collect::<Result<BTreeSet<_>>>()?;
    let snapshot = read_models(key, &p.contract["archive_identity"], &heads, |tool, args| zt.call(tool, args))?;
    let (models, batches) = if let Some(snapshot) = &snapshot {
        let models = summaries(snapshot, &owned_groups(&p.out)?)?;
        let observed = snapshot.models.keys().map(|head| head.to_lowercase()).collect::<HashSet<_>>();
        if let Some(head) = heads.iter().find(|head| !observed.contains(&head.to_lowercase())) {
            bail!("stale_content: claimed model head {head} moved");
        }
        let batches = batches(&models, &build_statuses(&p.out), &a, sizes);
        (models, batches)
    } else {
        (Vec::new(), Vec::new())
    };
    let gate = gate(&p)?;
    let units = units.into_iter().map(|mut unit| -> Result<Value> {
        let inputs = &unit["inputs"];
        let head = claim_head(inputs)?;
        let brief = brief_inputs(inputs)
            .filter(|brief| ["header", "model"].iter().any(|name| brief[*name].as_str() == Some(head)))
            .unwrap_or_else(|| json!({"model": head}));
        unit["inputs"] = brief;
        Ok(unit)
    }).collect::<Result<Vec<_>>>()?;
    let suffix = if lane.is_empty() { ".json".into() } else { format!(".{lane}.json") };
    save(&work.join(format!("models{suffix}")), &json!(models))?;
    save(&work.join(format!("batches{suffix}")), &json!(batches))?;
    save(&work.join(format!("units{suffix}")), &json!(units))?;
    let plan = batches.iter().map(|batch| {
        let short = ps::list(&batch["models"]).into_iter().filter_map(Value::as_str)
            .map(|at| at.split_once('/').map_or(at, |(_, path)| path)).collect::<Vec<_>>();
        format!("{}:{}", s(&batch["kind"]), short.join(","))
    }).collect::<Vec<_>>().join(";");
    reply(&p, json!({
        "ok": true, "units": units.len(), "claimed": units.len(), "models": models.len(),
        "batches": batches.len(), "plan": plan, "gate_complete": gate["complete"], "gate_open": gate["counts"]["open"],
    }), json!({"units": units, "models": models, "batches": batches, "gate": gate}), &lane, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model_ledger(out: &Path, count: usize) -> Prepared {
        let out = fs::canonicalize(out).unwrap();
        let contract = json!({"variant": "econ", "citation_key": "K", "groups": [], "options": {}});
        let p = Prepared { out, hash: canon::hash_value(&contract), contract };
        let mut conn = connect(&p.out.join("ledger.sqlite3"), true).unwrap();
        create_schema(&conn).unwrap();
        conn.pragma_update(None, "user_version", 2).unwrap();
        let tx = conn.transaction().unwrap();
        let target = target(&p.contract).unwrap();
        for (key, value) in [
            ("schema_version", json!(2)),
            ("run_id", json!("run")),
            ("invocation", json!(1)),
            ("preparation", p.contract.clone()),
            ("preparation_hash", json!(p.hash)),
            ("target", target.clone()),
        ] {
            put_meta(&tx, key, &value).unwrap();
        }
        for layer in ps::list(&target["enabled"]) {
            seal(&tx, layer.as_str().unwrap()).unwrap();
        }
        for n in 1..=count {
            let at = format!("K/{n}|a");
            let frozen = match n {
                1 => json!({"kind": "model_adopted", "model": at}),
                2 => json!({"address": at}),
                _ => json!({"header": at}),
            };
            register(&tx, "models", &format!("id-{n:03}"), 1, &frozen, None, false).unwrap();
        }
        tx.commit().unwrap();
        p
    }

    #[test]
    fn claims_96_in_two_transactions_and_reads_frozen_heads() {
        let dir = tempfile::tempdir().unwrap();
        let p = model_ledger(dir.path(), 100);
        let mut sizes = Vec::new();
        let units = claim_blocks(96, Vec::new(), |size, admitted| {
            sizes.push(size);
            next_filtered(&p, "models", Some(size), "worker", 0, 7200, None, None,
                (!admitted.is_empty()).then_some(admitted))
        }).unwrap();
        assert_eq!(sizes, [64, 32]);
        assert_eq!(units.len(), 96);
        for (i, unit) in units.iter().enumerate() {
            let inputs = frozen_inputs(&p, unit["id"].as_str().unwrap()).unwrap();
            assert_eq!(unit["inputs"], inputs);
            assert_eq!(claim_head(&inputs).unwrap(), format!("K/{}|a", i + 1));
        }
        let drive = p.out.join("models").join("drive");
        save(&drive.join("models.first.json"), &json!([])).unwrap();
        save(&drive.join("batches.first.json"), &json!([])).unwrap();
        save(&drive.join("units.first.json"), &json!(units[..64])).unwrap();
        let recovered = recover_claims(&p, "worker", 96, &drive).unwrap();
        assert_eq!(recovered.len(), 32);
        assert_eq!(recovered[0]["id"], units[64]["id"]);
        assert_eq!(recovered[0]["token"], units[64]["token"]);
    }

    #[test]
    fn keep_claims_reclaims_only_the_owners_expired_models() {
        let dir = tempfile::tempdir().unwrap();
        let p = model_ledger(dir.path(), 3);
        let own = next(&p, "models", 2, "worker", 0, 7200).unwrap();
        let expired = &own["units"][0];
        let live = &own["units"][1];
        let other = next(&p, "models", 1, "other", 0, 7200).unwrap();
        let foreign = &other["units"][0];
        let conn = writer(&p).unwrap();
        for unit in [expired, foreign] {
            conn.execute("UPDATE units SET lease_until=1 WHERE id=?1", [s(&unit["id"])]).unwrap();
        }

        let recovered = recover_claims(&p, "worker", 3, &p.out.join("models/drive")).unwrap();
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0]["id"], live["id"]);
        assert_eq!(recovered[0]["token"], live["token"]);
        assert_eq!(recovered[0]["lease_until"], live["lease_until"]);

        let units = claim_blocks(3, recovered, |size, admitted| {
            next_filtered(&p, "models", Some(size), "worker", 0, 7200, None, None, Some(admitted))
        }).unwrap();
        assert_eq!(units.len(), 2);
        assert_eq!(units[1]["id"], expired["id"]);
        assert_eq!(units[1]["owner"], "worker");
        assert_eq!(units[1]["token"], expired["token"].as_i64().unwrap() + 2);
        let held: (String, String, i64, i64) = conn.query_row(
            "SELECT state,owner,claim_token,lease_until FROM units WHERE id=?1",
            [s(&foreign["id"])],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).unwrap();
        assert_eq!(held, ("claimed".to_string(), "other".to_string(), foreign["token"].as_i64().unwrap(), 1));
    }

    fn report(at: &str, level: &str, form: &str, body: &str) -> Value {
        json!({
            "head": {"address": at, "title": at, "body": body}, "level": level, "form": form,
            "parts": [{"address": format!("{at}|a"), "body": "written"}, {"address": "K/100|a", "body": "written"}],
            "issues": [], "build": {},
        })
    }

    #[test]
    fn start_reads_no_models_for_empty_claims_and_one_scoped_snapshot_otherwise() {
        let identity = json!({"id": "test"});
        assert!(read_models("K", &identity, &BTreeSet::new(), |tool, _| {
            panic!("empty claims called {tool}")
        }).unwrap().is_none());

        let heads = BTreeSet::from(["K/1|a".to_string(), "K/2|a".to_string()]);
        let snapshot = read_models("K", &identity, &heads, |tool, args| {
            assert_eq!(tool, "get_tree_models");
            assert_eq!(args, json!({"tree": "K", "heads": ["K/1|a", "K/2|a"], "include_bodies": true}));
            Ok(json!({"tree":"K", "complete":true, "archive_identity":identity, "archive_revision":7, "missing":[],
                "models":[report("K/1|a", "concept", "definition", "written"), report("K/2|a", "formal", "theorem", "written")]}))
        }).unwrap().unwrap();
        assert_eq!(snapshot.models.len(), 2);
        assert_eq!(snapshot.revision, 7);
    }

    #[test]
    fn model_start_halves_read_limited_chunks_and_refuses_revision_drift() {
        let identity = json!({"id": "test"});
        let heads = BTreeSet::from(["K/1|a".to_string(), "K/2|a".to_string()]);
        for second_revision in [7, 8] {
            let mut widths = Vec::new();
            let mut revision = 7;
            let result = read_models("K", &identity, &heads, |_, args| {
                let chunk = args["heads"].as_array().unwrap();
                widths.push(chunk.len());
                if chunk.len() > 1 {
                    bail!("zt: read limit exceeded for reply_bytes: 9 > 8; reduce the requested chunk");
                }
                let at = chunk[0].as_str().unwrap();
                let reply = json!({"tree":"K","complete":true,"archive_identity":identity,
                    "archive_revision":revision,"missing":[],
                    "models":[report(at, "formal", "theorem", "written")]});
                revision = second_revision;
                Ok(reply)
            });
            assert_eq!(widths, [2, 1, 1]);
            if second_revision == 7 {
                assert_eq!(result.unwrap().unwrap().models.len(), 2);
            } else {
                assert!(result.err().unwrap().to_string().contains("read_view_changed"));
            }
        }
    }

    #[test]
    fn summaries_and_batches_match_the_script_filters_and_latest_build_status() {
        let mut pending = report("K/10|a", "concept", "definition", "待写");
        pending["parts"][0]["body"] = json!("待写");
        pending["issues"] = json!([{"kind": "issue"}]);
        pending["build"]["proof_unbound"] = json!([{}, {}]);
        let reports = [
            pending,
            report("K/2|a", "formal", "theorem", "written"),
            report("K/4|a", "empirical", "aggregate", "written"),
            report("K/9|a", "concept", "definition", "待写"),
        ];
        let heads = reports.iter().map(|row| s(&row["head"]["address"])).collect();
        let snapshot = read_models("K", &Value::Null, &heads, |_, _| Ok(json!({
            "tree": "K", "archive_identity": null, "archive_revision": 1, "complete": true,
            "missing": [], "models": reports,
            "head_cards": {"K/10|a": {"address": "K/10|a", "title": "Tree title"}},
        }))).unwrap().unwrap();
        let mut groups = ps::CiMap::new();
        groups.insert("k/10|a", 1);
        let models = summaries(&snapshot, &groups).unwrap();
        assert!(models.contains(&json!({
            "address":"K/10|a", "title":"Tree title", "group":1, "level":"concept", "form":"definition",
            "parts":1, "todo":2, "placeholders":["K/10|a", "K/10|a|a"], "issues":1, "faults":2,
        })));
        assert!(models.iter().find(|m| m["address"] == "K/2|a").unwrap()["group"].is_null());

        let dir = tempfile::tempdir().unwrap();
        for (batch, stamp, status) in [("a", 200, "failed"), ("z", 100, "reviewed")] {
            let path = dir.path().join("models").join(batch).join("state.json");
            save(&path, &json!({"models": {"k/2|a": {"status": status}}})).unwrap();
            fs::File::options().write(true).open(path).unwrap().set_times(
                fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH + Duration::from_secs(stamp)),
            ).unwrap();
        }
        let statuses = build_statuses(dir.path());
        assert_eq!(statuses.get("K/2|a").map(String::as_str), Some("failed"));
        let plan = |args: &[&str]| {
            let args = args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
            batches(&models, &statuses, &start_args(&args).unwrap(), [2, 8, 4])
        };
        assert_eq!(plan(&[]), vec![
            json!({"kind":"concept", "models":["K/10|a","K/9|a"]}),
            json!({"kind":"formal", "models":["K/2|a"]}),
        ]);
        assert_eq!(plan(&["-SkipForms", "DEFINITION"]),
            vec![json!({"kind":"formal", "models":["K/2|a"]})]);
        assert_eq!(plan(&["-SkipForms", "DEFINITION", "-Only", "k/4|a", "-Rebuild"]),
            vec![json!({"kind":"empirical", "models":["K/4|a"]})]);
        assert!(plan(&["-Only", "K/4|a"]).is_empty());
        assert_eq!(plan(&["-Only", "K/4|a", "-Level", "concept"]),
            vec![json!({"kind":"concept", "models":["K/4|a"]})]);
    }
}
