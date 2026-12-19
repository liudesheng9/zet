//! Batch ledger operations for P0-1 (`group-start`, `link-start`, `group-finish`, `link-finish`)
//! and P0-2 (`ledger done -Units|-UnitsFile`, `-UnitsFile`, `-IdsFile`).
//!
//! Each batch command validates its full target list before opening the archive, holds ONE `Zt`
//! client and ONE `Prepared` view for the book, reuses the exact single-unit verifier/transaction
//! per unit under `unit_guard` + scoped `HeartbeatGuard`, and preserves typed lock refusals
//! (exit 2, immediate stop, remaining units marked `not_run`).
use super::*;
use std::collections::HashMap;
use std::time::Instant;

const START_RETRIES: usize = 3;

/// Command-local Literature title export cache shared across fresh `group-start` units whose
/// anchor reads agree on `(archive_identity, archive_revision)`.
pub(super) struct TreeCache {
    pub(super) identity: Value,
    pub(super) revision: u64,
    pub(super) trees: Vec<Value>,
    pub(super) own_snapshot: String,
    pub(super) earlier_cache: crate::earlier::CatalogCache,
}

impl TreeCache {
    pub(super) fn matches(&self, identity: &Value, revision: u64) -> bool {
        &self.identity == identity && self.revision == revision
    }
}

#[cfg(test)]
#[test]
fn tree_cache_is_bound_to_archive_identity_and_revision() {
    let cache = TreeCache {
        identity: json!({"id":"box-a"}),
        revision: 42,
        trees: Vec::new(),
        own_snapshot: String::new(),
        earlier_cache: crate::earlier::CatalogCache::from_trees(&[]),
    };
    assert!(cache.matches(&json!({"id":"box-a"}), 42));
    assert!(!cache.matches(&json!({"id":"box-b"}), 42));
    assert!(!cache.matches(&json!({"id":"box-a"}), 43));
}

/// Command-local cache shared across `group-finish` units in one batch.
#[derive(Default)]
pub(super) struct FinishBatchCache {
    pub(super) check: zt_check::check::ArchiveCheckCache,
    pub(super) coverage: crate::coverage::GroupFinishCache,
    pub(super) math_units: Option<std::collections::HashSet<String>>,
}

fn short(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

pub(crate) fn is_transport_fault(error: &anyhow::Error) -> bool {
    if error.chain().any(|c| c.is::<zt_check::mcp::TransportFault>()) {
        return true;
    }
    let text = format!("{error:#}");
    text.contains("transport_closed")
        || text.contains("transport_timeout")
        || text.contains("service_unavailable")
        || text.contains("zt mcp is closed")
}

pub(super) fn is_archive_identity_fault(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    text.contains("archive_identity_mismatch")
        || text.contains("archive_identity_changed")
        || text.contains("archive identity mismatch")
}

fn is_read_view_changed(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    text.contains("read_view_changed")
        || text.contains("changing view")
        || text.contains("changing read view")
}

/// Parses a `-UnitsFile <path>` JSON file containing `[{"id": "...", "token": N}, ...]`
/// (the `units.json` shape) or `{"units": [...]}` or `["unit:token", ...]`.
pub(super) fn parse_units_file(path: &str) -> Result<Vec<(String, i64)>> {
    let doc = util::read_json(path).with_context(|| format!("invalid -UnitsFile {path}"))?;
    let items = if let Some(arr) = doc.as_array() {
        arr
    } else if let Some(arr) = doc.get("units").and_then(Value::as_array) {
        arr
    } else {
        bail!("-UnitsFile must contain a JSON array of {{id, token}} objects or {{\"units\": [...]}}");
    };
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        if let Some(text) = item.as_str() {
            let parsed = hold_targets(text)?;
            out.extend(parsed);
            continue;
        }
        let obj = item
            .as_object()
            .with_context(|| format!("-UnitsFile entry {idx} must be an object or \"unit:token\" string"))?;
        let unit = obj
            .get("id")
            .or_else(|| obj.get("unit"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .with_context(|| format!("-UnitsFile entry {idx} is missing a nonempty id/unit"))?;
        let token = obj
            .get("token")
            .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok())))
            .filter(|t| *t > 0)
            .with_context(|| format!("-UnitsFile entry {idx} ({unit}) needs a positive integer token"))?;
        out.push((unit.to_string(), token));
    }
    if out.is_empty() {
        bail!("-UnitsFile names no unit");
    }
    Ok(out)
}

/// Parses `-IdsFile <path>` containing `["unit1", ...]` or `[{"id": "unit1"}, ...]` or `{"ids": [...]}`.
pub(super) fn parse_ids_file(path: &str) -> Result<BTreeSet<String>> {
    let doc = util::read_json(path).with_context(|| format!("invalid -IdsFile {path}"))?;
    let items = if let Some(arr) = doc.as_array() {
        arr
    } else if let Some(arr) = doc
        .get("ids")
        .or_else(|| doc.get("units"))
        .and_then(Value::as_array)
    {
        arr
    } else {
        bail!("-IdsFile must contain a JSON array of unit ids or {{\"ids\": [...]}}");
    };
    let mut ids = BTreeSet::new();
    for (idx, item) in items.iter().enumerate() {
        let id = if let Some(s) = item.as_str() {
            s.trim()
        } else if let Some(obj) = item.as_object() {
            obj.get("id")
                .or_else(|| obj.get("unit"))
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
        } else {
            ""
        };
        if id.is_empty() {
            bail!("-IdsFile entry {idx} is missing a nonempty unit id");
        }
        ids.insert(id.to_string());
    }
    if ids.is_empty() {
        bail!("-IdsFile names no unit id");
    }
    Ok(ids)
}

/// Validates that a target list is nonempty, has positive tokens, and names each unit ID once
/// (rejecting duplicates even with different tokens).
pub(super) fn validate_unique_targets(targets: Vec<(String, i64)>) -> Result<Vec<(String, i64)>> {
    if targets.is_empty() {
        bail!("at least one <unit>:<token> target is required");
    }
    let mut seen = BTreeSet::new();
    for (unit, token) in &targets {
        if unit.trim().is_empty() {
            bail!("target unit id must not be empty");
        }
        if *token <= 0 {
            bail!("target {unit} requires a positive token");
        }
        if !seen.insert(unit.clone()) {
            bail!("target list names {unit} twice");
        }
    }
    Ok(targets)
}

/// Validates targets for `group-start`/`group-finish` (`layer == "digest"`) or
/// `link-start`/`link-finish` (`layer == "link"`), rejecting noncanonical unit IDs that could
/// alias another unit's group number.
pub(super) fn parse_layer_group_targets(
    layer: &str,
    raw: Vec<(String, i64)>,
) -> Result<Vec<(String, u64, i64)>> {
    let targets = validate_unique_targets(raw)?;
    let prefix = format!("{layer}/g");
    let mut out = Vec::with_capacity(targets.len());
    let mut seen_groups = BTreeSet::new();
    for (unit, token) in targets {
        let number = unit
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix("@1"))
            .and_then(|digits| digits.parse::<u64>().ok())
            .filter(|n| *n > 0)
            .with_context(|| format!("{unit} is not a canonical {layer}/gNNN@1 unit"))?;
        let canonical = format!("{layer}/g{number:03}@1");
        if unit != canonical {
            bail!("{unit} is not canonical; expected {canonical}");
        }
        if !seen_groups.insert(number) {
            bail!("target list names group {number} twice");
        }
        out.push((unit, number, token));
    }
    Ok(out)
}

/// Runs `group-start` for every named `(unit, group, token)` in one process with one `Zt` and
/// one `Prepared`, sharing the Literature title export cache across fresh groups at a stable
/// archive revision while keeping per-group retries on `read_view_changed`.
pub(super) fn group_start_batch(
    p: &Prepared,
    zt: &mut Zt,
    targets: &[(String, u64, i64)],
) -> Result<(Value, i32)> {
    let mut cache: Option<TreeCache> = None;
    let mut entries = Vec::with_capacity(targets.len());
    let mut records = Vec::with_capacity(targets.len());
    let mut lock: Option<Value> = None;
    let mut stop_reason: Option<&'static str> = None;
    for (idx, (unit, number, token)) in targets.iter().enumerate() {
        if lock.is_some() || stop_reason.is_some() {
            entries.push(json!({"unit": unit, "token": token, "group": number, "status": "not_run"}));
            records.push(json!({"unit": unit, "token": token, "group": number, "status": "not_run"}));
            continue;
        }
        if idx > 0
            && let Err(error) = verify_live_archive_identity(p, zt)
        {
            let msg = format!("{error:#}");
            if is_transport_fault(&error) {
                stop_reason = Some("transport");
            } else {
                stop_reason = Some("archive_identity");
            }
            entries.push(json!({
                "unit": unit, "token": token, "group": number, "status": "error", "error": short(&msg, 300),
            }));
            records.push(json!({
                "unit": unit, "token": token, "group": number, "status": "error", "error": short(&msg, 800),
            }));
            continue;
        }
        let mut last_err: Option<anyhow::Error> = None;
        let mut started_val: Option<Value> = None;
        for attempt in 1..=START_RETRIES {
            match group_start_with_cache(p, zt, *number, *token, &mut cache) {
                Ok(val) => {
                    started_val = Some(val);
                    break;
                }
                Err(error) => {
                    let retryable_view = is_read_view_changed(&error);
                    if retryable_view {
                        cache = None;
                    }
                    if retryable_view && attempt < START_RETRIES {
                        continue;
                    }
                    last_err = Some(error);
                    break;
                }
            }
        }
        if let Some(val) = started_val {
            entries.push(json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": "started",
                "job": val["job"],
                "draft": val["draft"],
                "input_hash": val["input_hash"],
                "expected_jobs": val["expected_jobs"],
                "recovered": val["recovered"],
            }));
            records.push(json!({"unit": unit, "token": token, "group": number, "status": "started", "result": val}));
        } else if let Some(error) = last_err {
            let msg = format!("{error:#}");
            if let Some(refusal) = crate::lockcheck::stopped_refusal(&error) {
                let code = crate::lockcheck::refusal_code(&refusal);
                lock = Some(refusal);
                stop_reason = Some(code);
                entries.push(json!({
                    "unit": unit, "token": token, "group": number, "status": "error",
                    "code": code, "error": short(&msg, 300),
                }));
                records.push(json!({
                    "unit": unit, "token": token, "group": number, "status": "error",
                    "code": code, "error": short(&msg, 800),
                }));
                continue;
            }
            if is_transport_fault(&error) {
                stop_reason = Some("transport");
            } else if is_archive_identity_fault(&error) {
                stop_reason = Some("archive_identity");
            }
            entries.push(json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": "error",
                "error": short(&msg, 300),
            }));
            records.push(json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": "error",
                "error": short(&msg, 800),
            }));
        }
    }
    let count = |status: &str| entries.iter().filter(|e| e["status"] == json!(status)).count();
    let names: Vec<String> = targets.iter().map(|(u, _, t)| format!("{u}:{t}")).collect();
    let folder = p.out.join("start");
    let file = folder.join(format!(
        "group-start-{}.json",
        &canon::sha256_hex(names.join(",").as_bytes())[..12]
    ));
    let persist_res = std::fs::create_dir_all(&folder).and_then(|_| {
        let payload = serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "kind": "group_start_batch",
            "stop_reason": stop_reason,
            "units": records,
        }))
        .map_err(std::io::Error::other)?;
        util::write_atomic(&file, &payload).map_err(std::io::Error::other)
    });
    let mut detail_error: Option<String> = None;
    if let Err(err) = persist_res {
        if lock.is_none() {
            return Err(err.into());
        }
        detail_error = Some(short(&format!("{err:#}"), 200));
    }
    let failed = count("error");
    let not_run = count("not_run");
    let mut line = json!({
        "schema_version": 1,
        "kind": "group_start_batch",
        "ok": failed == 0 && not_run == 0 && lock.is_none(),
        "units": entries.len(),
        "started": count("started"),
        "failed": failed,
        "not_run": not_run,
        "results": entries,
        "file": file.display().to_string(),
    });
    if let Some(reason) = stop_reason {
        line["stop_reason"] = json!(reason);
    }
    if let Some(err) = detail_error {
        line["detail_error"] = json!(err);
    }
    let mut exit = 0;
    if let Some(refusal) = lock {
        let code = crate::lockcheck::refusal_code(&refusal);
        line["code"] = json!(code);
        line["error"] = json!(code);
        line["message"] = refusal["message"]
            .as_str()
            .or_else(|| refusal["error"].as_str())
            .map(|t| json!(t))
            .unwrap_or(Value::Null);
        line["refusal"] = refusal;
        exit = crate::lockcheck::LOCKED_EXIT;
    }
    Ok((line, exit))
}

/// Runs `link-start` for every named `(unit, group, token)` in one process with one `Zt` and
/// one `Prepared`, retrying up to `START_RETRIES` times on `read_view_changed`.
pub(super) fn link_start_batch(
    p: &Prepared,
    zt: &mut Zt,
    targets: &[(String, u64, i64)],
) -> Result<(Value, i32)> {
    let mut entries = Vec::with_capacity(targets.len());
    let mut records = Vec::with_capacity(targets.len());
    let mut lock: Option<Value> = None;
    let mut stop_reason: Option<&'static str> = None;
    for (idx, (unit, number, token)) in targets.iter().enumerate() {
        if lock.is_some() || stop_reason.is_some() {
            entries.push(json!({"unit": unit, "token": token, "group": number, "status": "not_run"}));
            records.push(json!({"unit": unit, "token": token, "group": number, "status": "not_run"}));
            continue;
        }
        if idx > 0
            && let Err(error) = verify_live_archive_identity(p, zt)
        {
            let msg = format!("{error:#}");
            if is_transport_fault(&error) {
                stop_reason = Some("transport");
            } else {
                stop_reason = Some("archive_identity");
            }
            entries.push(json!({
                "unit": unit, "token": token, "group": number, "status": "error", "error": short(&msg, 300),
            }));
            records.push(json!({
                "unit": unit, "token": token, "group": number, "status": "error", "error": short(&msg, 800),
            }));
            continue;
        }
        let mut last_err: Option<anyhow::Error> = None;
        let mut started_val: Option<Value> = None;
        for attempt in 1..=START_RETRIES {
            match link_start(p, zt, *number, *token) {
                Ok(val) => {
                    started_val = Some(val);
                    break;
                }
                Err(error) => {
                    if is_read_view_changed(&error) && attempt < START_RETRIES {
                        continue;
                    }
                    last_err = Some(error);
                    break;
                }
            }
        }
        if let Some(val) = started_val {
            entries.push(json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": "started",
                "job": val["job"],
                "draft": val["draft"],
                "input_hash": val["input_hash"],
                "expected_jobs": val["expected_jobs"],
                "counts": val["counts"],
            }));
            records.push(json!({"unit": unit, "token": token, "group": number, "status": "started", "result": val}));
        } else if let Some(error) = last_err {
            let msg = format!("{error:#}");
            if let Some(refusal) = crate::lockcheck::stopped_refusal(&error) {
                let code = crate::lockcheck::refusal_code(&refusal);
                lock = Some(refusal);
                stop_reason = Some(code);
                entries.push(json!({
                    "unit": unit, "token": token, "group": number, "status": "error",
                    "code": code, "error": short(&msg, 300),
                }));
                records.push(json!({
                    "unit": unit, "token": token, "group": number, "status": "error",
                    "code": code, "error": short(&msg, 800),
                }));
                continue;
            }
            if is_transport_fault(&error) {
                stop_reason = Some("transport");
            } else if is_archive_identity_fault(&error) {
                stop_reason = Some("archive_identity");
            }
            entries.push(json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": "error",
                "error": short(&msg, 300),
            }));
            records.push(json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": "error",
                "error": short(&msg, 800),
            }));
        }
    }
    let count = |status: &str| entries.iter().filter(|e| e["status"] == json!(status)).count();
    let names: Vec<String> = targets.iter().map(|(u, _, t)| format!("{u}:{t}")).collect();
    let folder = p.out.join("start");
    let file = folder.join(format!(
        "link-start-{}.json",
        &canon::sha256_hex(names.join(",").as_bytes())[..12]
    ));
    let persist_res = std::fs::create_dir_all(&folder).and_then(|_| {
        let payload = serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "kind": "link_start_batch",
            "stop_reason": stop_reason,
            "units": records,
        }))
        .map_err(std::io::Error::other)?;
        util::write_atomic(&file, &payload).map_err(std::io::Error::other)
    });
    let mut detail_error: Option<String> = None;
    if let Err(err) = persist_res {
        if lock.is_none() {
            return Err(err.into());
        }
        detail_error = Some(short(&format!("{err:#}"), 200));
    }
    let failed = count("error");
    let not_run = count("not_run");
    let mut line = json!({
        "schema_version": 1,
        "kind": "link_start_batch",
        "ok": failed == 0 && not_run == 0 && lock.is_none(),
        "units": entries.len(),
        "started": count("started"),
        "failed": failed,
        "not_run": not_run,
        "results": entries,
        "file": file.display().to_string(),
    });
    if let Some(reason) = stop_reason {
        line["stop_reason"] = json!(reason);
    }
    if let Some(err) = detail_error {
        line["detail_error"] = json!(err);
    }
    let mut exit = 0;
    if let Some(refusal) = lock {
        let code = crate::lockcheck::refusal_code(&refusal);
        line["code"] = json!(code);
        line["error"] = json!(code);
        line["message"] = refusal["message"]
            .as_str()
            .or_else(|| refusal["error"].as_str())
            .map(|t| json!(t))
            .unwrap_or(Value::Null);
        line["refusal"] = refusal;
        exit = crate::lockcheck::LOCKED_EXIT;
    }
    Ok((line, exit))
}

/// Runs checked finishes for `digest` (`is_link == false`) or `link` (`is_link == true`) units
/// in one process with one `Zt`, one `Prepared`, token-bound draft resolution under `unit_guard`,
/// command-entry deadline enforcement, immediate typed planning-stop (`card_locked`/`scope_refused`,
/// exit 2), archive-identity mismatch stop, and transport-death stop.
pub(super) fn group_or_link_finish_batch(
    p: &Prepared,
    zt: &mut Zt,
    targets: &[(String, u64, i64)],
    is_link: bool,
    started: Instant,
) -> Result<(Value, i32)> {
    let layer = if is_link { "link" } else { "digest" };
    let kind = if is_link {
        "link_finish_batch"
    } else {
        "digest_finish_batch"
    };
    let budget = finish_batch::budget_seconds(p);
    let mut finish_cache = (!is_link).then(FinishBatchCache::default);
    let mut entries = Vec::with_capacity(targets.len());
    let mut records = Vec::with_capacity(targets.len());
    let mut remaining = Vec::new();
    let mut lock: Option<Value> = None;
    let mut stop_reason: Option<&'static str> = None;

    for (idx, (unit, number, token)) in targets.iter().enumerate() {
        if lock.is_some() || stop_reason.is_some() || started.elapsed().as_secs() >= budget {
            if stop_reason.is_none() && lock.is_none() {
                stop_reason = Some("budget");
            }
            entries.push(json!({"unit": unit, "token": token, "group": number, "status": "not_run"}));
            records.push(json!({"unit": unit, "token": token, "group": number, "status": "not_run"}));
            remaining.push(json!({"id": unit, "token": token}));
            continue;
        }
        if idx > 0
            && let Err(error) = verify_live_archive_identity(p, zt)
        {
            let msg = format!("{error:#}");
            stop_reason = Some(if is_transport_fault(&error) {
                "transport"
            } else {
                "archive_identity"
            });
            entries.push(json!({
                "unit": unit, "token": token, "group": number,
                "status": "not_run", "cause": short(&msg, 200),
            }));
            records.push(json!({
                "unit": unit, "token": token, "group": number,
                "status": "not_run", "cause": short(&msg, 800),
            }));
            remaining.push(json!({"id": unit, "token": token}));
            continue;
        }
        let outcome = if is_link {
            link_finish(p, zt, *number, *token, None, false)
        } else {
            group_finish_with_cache(p, zt, *number, *token, None, false, finish_cache.as_mut())
                .and_then(|opt| opt.context("group completion returned no result"))
        };
        let (entry, record, refusal, transport_dead, archive_mismatch) =
            settle_group_or_link(p, unit, *number, *token, is_link, outcome);
        entries.push(entry);
        records.push(record);
        if let Some(r) = refusal {
            let code = crate::lockcheck::refusal_code(&r);
            lock = Some(r);
            stop_reason = Some(code);
        } else if archive_mismatch {
            stop_reason = Some("archive_identity");
        } else if transport_dead {
            stop_reason = Some("transport");
        }
    }

    let count = |status: &str| entries.iter().filter(|e| e["status"] == json!(status)).count();
    let names: Vec<String> = targets.iter().map(|(u, _, t)| format!("{u}:{t}")).collect();
    let folder = p.out.join("finish");
    let file = folder.join(format!(
        "{layer}-{}.json",
        &canon::sha256_hex(names.join(",").as_bytes())[..12]
    ));
    let persist_res = std::fs::create_dir_all(&folder).and_then(|_| {
        let payload = serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "kind": kind,
            "stop_reason": stop_reason,
            "remaining": remaining,
            "units": records,
        }))
        .map_err(std::io::Error::other)?;
        util::write_atomic(&file, &payload).map_err(std::io::Error::other)
    });
    let mut detail_error: Option<String> = None;
    if let Err(err) = persist_res {
        if lock.is_none() {
            return Err(err.into());
        }
        detail_error = Some(short(&format!("{err:#}"), 200));
    }

    let mut line = json!({
        "schema_version": 1,
        "kind": kind,
        "ok": lock.is_none() && !matches!(stop_reason, Some("transport" | "archive_identity")),
        "units": entries.len(),
        "done": count("done"),
        "partial": count("partial"),
        "retry": count("retry"),
        "failed": count("failed"),
        "not_run": count("not_run"),
        "results": entries,
        "file": file.display().to_string(),
    });
    if let Some(reason) = stop_reason {
        line["stop_reason"] = json!(reason);
    }
    if let Some(err) = detail_error {
        line["detail_error"] = json!(err);
    }
    let mut exit = 0;
    if let Some(refusal) = lock {
        let code = crate::lockcheck::refusal_code(&refusal);
        line["code"] = json!(code);
        line["error"] = json!(code);
        line["message"] = refusal["message"]
            .as_str()
            .or_else(|| refusal["error"].as_str())
            .map(|t| json!(t))
            .unwrap_or(Value::Null);
        line["refusal"] = refusal;
        exit = crate::lockcheck::LOCKED_EXIT;
    }
    Ok((line, exit))
}

fn settle_group_or_link(
    p: &Prepared,
    unit: &str,
    number: u64,
    token: i64,
    is_link: bool,
    finished: Result<Value>,
) -> (Value, Value, Option<Value>, bool, bool) {
    let transport_dead = finished.as_ref().err().is_some_and(is_transport_fault);
    let archive_mismatch = finished.as_ref().err().is_some_and(is_archive_identity_fault);
    let cause = match &finished {
        Ok(v) if v["state"] == json!("done") || v["complete"] == json!(true) => {
            let status = if v["status"] == json!("partial") {
                "partial"
            } else {
                "done"
            };
            let mut entry = json!({
                "unit": unit,
                "token": token,
                "group": number,
                "status": status,
                "disposition": v["disposition"],
            });
            if !is_link {
                if let Some(owned) = v["owned"].as_array() {
                    entry["owned"] = json!(owned.len());
                }
                if v["recovered"] == true {
                    entry["recovered"] = json!(true);
                }
            } else {
                entry["counts"] = v["counts"].clone();
                entry["quality"] = v["quality"].clone();
                entry["changed"] = v["changed"].clone();
            }
            return (
                entry,
                json!({"unit": unit, "token": token, "group": number, "status": status, "result": v}),
                None,
                false,
                false,
            );
        }
        Ok(v) => v["fault"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .map(str::to_string)
            .or_else(|| (!v["fault"].is_null()).then(|| util::compact(&v["fault"])))
            .unwrap_or_else(|| "the checked completion did not complete".into()),
        Err(error) => format!("{error:#}"),
    };
    let cause = short(&cause, 800);
    let result = finished.as_ref().ok().cloned().unwrap_or(Value::Null);
    if let Err(error) = &finished
        && let Some(refusal) = crate::lockcheck::stopped_refusal(error)
    {
        let code = crate::lockcheck::refusal_code(&refusal);
        let fault = json!({
            "schema_version": 1,
            "unit": unit,
            "input_hash": "",
            "code": code,
            "cause": short(&format!("{cause} {}", util::compact(&refusal)), 800),
        });
        let recorded = fail(p, unit, token, "content", &fault).is_ok();
        return (
            json!({
                "unit": unit, "token": token, "group": number, "status": "failed",
                "code": code, "cause": short(&cause, 200), "recorded": recorded,
            }),
            json!({
                "unit": unit, "token": token, "group": number, "status": "failed",
                "fault": fault, "recorded": recorded,
            }),
            Some(refusal),
            false,
            false,
        );
    }
    if archive_mismatch {
        return (
            json!({
                "unit": unit, "token": token, "group": number, "status": "not_run",
                "code": "archive_identity_mismatch", "cause": short(&cause, 200), "recorded": false,
            }),
            json!({
                "unit": unit, "token": token, "group": number, "status": "not_run",
                "code": "archive_identity_mismatch", "cause": cause, "recorded": false,
            }),
            None,
            transport_dead,
            true,
        );
    }
    match finish_batch::held_state(p, unit) {
        Ok(Some((state, _, _, disposition))) if state == "done" => {
            // Only stale-token replays or post-commit hook failures count as already-done; an
            // actual integrity/verification error or transport death on a done unit must surface
            // instead of masquerading as a clean verified pass.
            let stale_or_post_commit = !transport_dead
                && (cause.contains("stale_claim")
                    || cause.contains("injected completion fault: after_commit"));
            if stale_or_post_commit {
                return (
                    json!({
                        "unit": unit, "token": token, "group": number,
                        "status": "done", "disposition": disposition, "from": "ledger",
                    }),
                    json!({
                        "unit": unit, "token": token, "group": number,
                        "status": "done", "from": "ledger", "result": result, "cause": cause,
                    }),
                    None,
                    false,
                    false,
                );
            }
            let code = cause_code(&cause);
            return (
                json!({
                    "unit": unit, "token": token, "group": number,
                    "status": "failed", "ledger_state": "done", "verified": false,
                    "disposition": disposition, "code": code,
                    "cause": short(&cause, 200), "recorded": false,
                }),
                json!({
                    "unit": unit, "token": token, "group": number,
                    "status": "failed", "ledger_state": "done", "verified": false,
                    "disposition": disposition, "code": code,
                    "result": result, "cause": cause, "recorded": false,
                }),
                None,
                transport_dead,
                false,
            );
        }
        Ok(Some((state, now, _, _))) if state != "claimed" || now != token => {
            let status = if state == "failed" { "failed" } else { "retry" };
            return (
                json!({
                    "unit": unit, "token": token, "group": number, "status": status,
                    "cause": short(&format!("the ledger holds {unit} {state}"), 200),
                    "recorded": false,
                }),
                json!({
                    "unit": unit, "token": token, "group": number, "status": status,
                    "ledger_state": state, "result": result, "cause": cause,
                }),
                None,
                transport_dead,
                false,
            );
        }
        _ => {}
    }
    let code = cause_code(&cause);
    let class = fault_class(code).unwrap_or("content");
    let fault = json!({"schema_version": 1, "unit": unit, "input_hash": "", "code": code, "cause": cause});
    let (status, recorded, refused) = match fail(p, unit, token, class, &fault) {
        Ok(res) => {
            let actual = if res["state"].as_str() == Some("failed") {
                "failed"
            } else {
                "retry"
            };
            (actual, true, Value::Null)
        }
        Err(error) => (
            if class == "retryable" { "retry" } else { "failed" },
            false,
            json!(short(&format!("{error:#}"), 300)),
        ),
    };
    (
        json!({
            "unit": unit, "token": token, "group": number,
            "status": status, "code": code, "cause": short(&cause, 200), "recorded": recorded,
        }),
        json!({
            "unit": unit, "token": token, "group": number,
            "status": status, "fault": fault, "recorded": recorded,
            "refused": refused, "result": result,
        }),
        None,
        transport_dead,
        false,
    )
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum DoneBatchFamily {
    TermCardsJob,
    CitedCardsJob,
    Boundary,
    Proof,
}

/// Immutable evidence is parsed once and borrowed by these indexes for the full drain.
struct BoundaryEvidence<'a> {
    candidates: &'a [Value],
    candidates_by_unit: HashMap<&'a str, Vec<usize>>,
    reviews_by_addr: HashMap<&'a str, &'a Value>,
    deletions_by_addr: HashMap<&'a str, &'a Value>,
    partners_by_addr: HashMap<(&'a str, &'a str), &'a str>,
    renames: &'a [Value],
    resolved: HashMap<String, String>,
    base_back: BTreeMap<String, String>,
}

fn first_by_address(rows: &[Value]) -> HashMap<&str, &Value> {
    let mut index = HashMap::new();
    for row in rows {
        if let Ok(address) = field(row, "address") {
            index.entry(address).or_insert(row);
        }
    }
    index
}

impl<'a> BoundaryEvidence<'a> {
    fn new(settled: &'a Value) -> Result<Self> {
        let candidates = settled["candidates"].as_array()
            .context("the settled boundary record enumerates no candidates")?;
        let reviews_by_addr = first_by_address(settled["reviews"].as_array()
            .context("the settled boundary record holds no reviews")?);
        let deletions_by_addr = first_by_address(settled["deleted"].as_array()
            .context("the settled boundary record holds no deletions")?);
        let mut candidates_by_unit: HashMap<_, Vec<_>> = HashMap::new();
        let mut partners_by_addr = HashMap::new();
        for (i, candidate) in candidates.iter().enumerate() {
            let Some(unit) = candidate["unit"].as_str() else { continue };
            candidates_by_unit.entry(unit).or_default().push(i);
            if let (Some(address), Some(partner)) = (candidate["address"].as_str(), candidate["partner"].as_str())
                && !partner.is_empty()
            {
                partners_by_addr.entry((unit, address)).or_insert(partner);
            }
        }
        let renames = settled["renames"].as_array().map(Vec::as_slice).unwrap_or_default();
        let mut resolved: HashMap<String, String> = HashMap::new();
        // Moves within one deletion are simultaneous. Only later entries can resolve
        // the destination of an entry; a later sibling may move through several addresses.
        for entry in renames.iter().rev() {
            let step = entry["moved"].as_object().into_iter().flatten().filter_map(|(from, to)| {
                let to = to.as_str()?;
                Some((from.clone(), resolved.get(to).cloned().unwrap_or_else(|| to.to_string())))
            }).collect::<Vec<_>>();
            resolved.extend(step);
        }
        let mut produced = HashSet::new();
        let mut originals = BTreeSet::new();
        for entry in renames {
            if let Some(moved) = entry["moved"].as_object() {
                for from in moved.keys() {
                    if !produced.contains(from.as_str()) {
                        originals.insert(from.as_str());
                    }
                }
                for to in moved.values().filter_map(Value::as_str) {
                    produced.insert(to);
                }
            }
        }
        let base_back = originals.into_iter().filter(|from| !deletions_by_addr.contains_key(*from))
            .filter_map(|from| {
                let to = resolved.get(from)?;
                (to.as_str() != from).then(|| (to.clone(), from.to_string()))
            }).collect();
        Ok(Self { candidates, candidates_by_unit, reviews_by_addr, deletions_by_addr,
            partners_by_addr, renames, resolved, base_back })
    }

    fn candidates_for(&self, unit: &str) -> impl Iterator<Item = &'a Value> + '_ {
        let candidates = self.candidates;
        self.candidates_by_unit.get(unit).into_iter().flatten().map(move |i| &candidates[*i])
    }

    fn resolve<'b>(&'b self, address: &'b str) -> &'b str {
        self.resolved.get(address).map(String::as_str).unwrap_or(address)
    }

    fn rename_back(&self, candidates: &[&Value]) -> Result<std::borrow::Cow<'_, BTreeMap<String, String>>> {
        let mut back = std::borrow::Cow::Borrowed(&self.base_back);
        for candidate in candidates {
            let from = field(candidate, "address")?;
            let to = self.resolve(from);
            if from != to && !self.deletions_by_addr.contains_key(from)
                && back.get(to).is_none_or(|existing| existing.as_str() < from)
            {
                back.to_mut().insert(to.to_string(), from.to_string());
            }
        }
        Ok(back)
    }

    fn needs_model(&self, head: &str) -> bool {
        self.candidates_for(head).any(|row| row["address"].as_str()
            .is_some_and(|at| self.deletions_by_addr.contains_key(at)))
    }
}

struct ProofEvidence<'a> {
    reviewed: &'a [Value],
    verdicts_by_unit: HashMap<&'a str, Vec<usize>>,
    verdicts_by_addr: HashMap<(&'a str, &'a str), &'a Value>,
    accepted_fps: HashMap<(&'a str, &'a str), &'a str>,
}

impl<'a> ProofEvidence<'a> {
    fn new(applied: &'a Value) -> Result<Self> {
        let reviewed = applied["reviewed"].as_array().context("the applied proof record holds no review")?;
        let mut verdicts_by_unit: HashMap<_, Vec<_>> = HashMap::new();
        let mut verdicts_by_addr = HashMap::new();
        let mut accepted_fps = HashMap::new();
        for (i, row) in reviewed.iter().enumerate() {
            let Some(unit) = row["unit"].as_str() else { continue };
            verdicts_by_unit.entry(unit).or_default().push(i);
            if let Ok(address) = field(row, "address") {
                verdicts_by_addr.entry((unit, address)).or_insert(row);
                let key = if row["verdict"] == "fix" { "after" } else { "before" };
                if let Ok(fingerprint) = field(row, key) {
                    accepted_fps.entry((unit, address)).or_insert(fingerprint);
                }
            }
        }
        Ok(Self { reviewed, verdicts_by_unit, verdicts_by_addr, accepted_fps })
    }

    fn verify_unique_verdicts(&self, unit: &str) -> Result<()> {
        let mut seen = HashSet::new();
        for i in self.verdicts_by_unit.get(unit).into_iter().flatten() {
            let address = field(&self.reviewed[*i], "address")?;
            if !seen.insert(address) {
                bail!("the proof step `{address}` is reviewed twice");
            }
        }
        Ok(())
    }

    fn verdict(&self, unit: &str, address: &str) -> Option<&'a Value> {
        self.verdicts_by_addr.get(&(unit, address)).copied()
    }

    fn accepted_fingerprint(&self, unit: &str, address: &str, row: &'a Value) -> Result<&'a str> {
        self.accepted_fps.get(&(unit, address)).copied().map_or_else(
            || field(row, if row["verdict"] == "fix" { "after" } else { "before" }),
            Ok,
        )
    }
}

enum MathSettleEvidence<'a> {
    Boundary(BoundaryEvidence<'a>),
    Proof(ProofEvidence<'a>),
}

struct LoadedMathEvidence {
    value: Value,
    path: PathBuf,
    sha256: String,
}

impl LoadedMathEvidence {
    fn verify_unchanged(&self) -> Result<()> {
        let bytes = std::fs::read(&self.path).context("math settle evidence changed during settlement")?;
        if canon::sha256_hex(&bytes) != self.sha256 {
            bail!("math settle evidence changed during settlement");
        }
        Ok(())
    }
}

impl<'a> MathSettleEvidence<'a> {
    fn read(out: &Path, family: DoneBatchFamily, path: &Path) -> Result<LoadedMathEvidence> {
        let (relative, kind) = match family {
            DoneBatchFamily::Boundary => ("math/boundary/settled.json", "boundary_settle"),
            DoneBatchFamily::Proof => ("math/proof/applied.json", "proof_apply"),
            _ => bail!("math settlement requires boundary or proof"),
        };
        let expected = out.join(relative);
        let path = std::fs::canonicalize(out.join(path)).context("math settle evidence does not exist")?;
        if path != std::fs::canonicalize(&expected)? {
            bail!("math settle requires the evidence at {}", expected.display());
        }
        let bytes = std::fs::read(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let sha256 = canon::sha256_hex(&bytes);
        let value: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
            .with_context(|| format!("{} is not JSON", path.display()))?;
        if value["schema_version"] != 1 || value["kind"] != kind {
            bail!("invalid {kind} evidence");
        }
        // Older applied reports lack verdict_hashes. Verify every answer when the map is present.
        if family == DoneBatchFamily::Proof
            && let Some(hashes) = value.get("verdict_hashes")
        {
            let hashes = hashes.as_object().context("proof verdict_hashes must be an object")?;
            verify_proof_answer_hashes(&out.join("math/proof/out"), hashes)?;
        }
        Ok(LoadedMathEvidence { value, path, sha256 })
    }

    fn new(family: DoneBatchFamily, value: &'a Value) -> Result<Self> {
        match family {
            DoneBatchFamily::Boundary => Ok(Self::Boundary(BoundaryEvidence::new(value)?)),
            DoneBatchFamily::Proof => Ok(Self::Proof(ProofEvidence::new(value)?)),
            _ => bail!("math settlement requires boundary or proof"),
        }
    }

    fn verify(&self, target: &MathSettleTarget, snapshot: &MathSettleSnapshot) -> Result<(Value, MathOutputs)> {
        match self {
            Self::Boundary(index) => verify_boundary(target, index, snapshot),
            Self::Proof(index) => verify_proof(target, index, snapshot),
        }
    }

    fn snapshot(&self, p: &Prepared, zt: &mut Zt, targets: &[MathSettleTarget]) -> Result<MathSettleSnapshot> {
        let mut snapshot = MathSettleSnapshot::default();
        let mut heads = BTreeSet::new();
        let mut addresses = BTreeSet::new();
        let mut needs_models = false;
        for target in targets {
            let Ok(head) = field(&target.plan, "unit") else { continue };
            match self {
                Self::Boundary(index) => {
                    let head_now = index.resolve(head);
                    heads.insert(head_now.to_string());
                    addresses.insert(head_now.to_string());
                    needs_models |= index.needs_model(head);
                    for candidate in index.candidates_for(head) {
                        if let Ok(address) = field(candidate, "address")
                            && !index.deletions_by_addr.contains_key(address)
                        {
                            addresses.insert(index.resolve(address).to_string());
                        }
                    }
                }
                Self::Proof(_) => {
                    needs_models = true;
                    heads.insert(head.to_string());
                    addresses.insert(head.to_string());
                    if let Ok(steps) = planned_review_steps(&target.plan) {
                        addresses.extend(steps);
                    }
                }
            }
        }
        let identity = &p.contract["archive_identity"];
        let mut model_revision = None;
        if needs_models {
            let key = field(&p.contract, "citation_key")?;
            let mut response = zt.call("get_tree_models", json!({"tree":key,"heads":heads}))?;
            if response["tree"] != key || response["complete"] != true || &response["archive_identity"] != identity {
                bail!("incomplete or mismatched archive view for math settlement models");
            }
            model_revision = Some(response["archive_revision"].as_u64().context("missing math model archive revision")?);
            let models = response["models"].as_array_mut().context("missing math models")?;
            for model in models.drain(..) {
                let head = field(&model["head"], "address")?.to_string();
                snapshot.models.insert(head, model);
            }
            if let Self::Boundary(index) = self {
                for target in targets {
                    if let Ok(head) = field(&target.plan, "unit")
                        && index.needs_model(head)
                        && let Some(model) = snapshot.models.get(index.resolve(head))
                    {
                        // The deletion verifier checks every current part for the removed
                        // fingerprint, including parts outside the candidate list.
                        addresses.extend(boundary_model_parts(model).filter_map(Result::ok).map(str::to_string));
                    }
                }
            }
        }
        if !addresses.is_empty() {
            let addresses = addresses.into_iter().collect::<Vec<_>>();
            let (cards, revision) = match zt.cards_with_identity(&addresses, "text") {
                Ok((read, observed_identity)) => {
                    if observed_identity.as_ref() != Some(identity) {
                        bail!("archive identity changed during math settlement");
                    }
                    (addresses.into_iter().zip(read.cards).collect(), read.archive_revision)
                }
                Err(error) if error.to_string().starts_with("incomplete Card read: ")
                    && error.to_string().contains("required addresses; missing") =>
                {
                    // Recover the readable Cards in one optional bulk read so a missing
                    // Card can refuse its own units while independent units still settle.
                    let before = zt.archive_view()?;
                    let read = zt.cards_optional(&addresses, "text")?;
                    let after = zt.archive_view()?;
                    if [&before, &after].into_iter().any(|view| {
                        &view["archive_identity"] != identity || view["archive_revision"] != read.archive_revision
                    }) {
                        bail!("changing read view during math settlement");
                    }
                    (read.resolved.into_iter().collect(), read.archive_revision)
                }
                Err(error) => return Err(error),
            };
            if model_revision.is_some_and(|expected| revision != expected) {
                bail!("changing read view across the math models and Cards");
            }
            snapshot.cards = cards;
        }
        Ok(snapshot)
    }
}

fn verify_proof_answer_hashes(dir: &Path, hashes: &serde_json::Map<String, Value>) -> Result<()> {
    for (name, digest) in hashes {
        if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', ':']) {
            bail!("invalid proof answer filename `{name}` in applied.json");
        }
        let path = dir.join(name);
        let bytes = std::fs::read(&path)
            .with_context(|| format!("cannot read hashed proof answer {}", path.display()))?;
        let observed = canon::sha256_hex(&bytes);
        if digest.as_str() != Some(observed.as_str()) {
            bail!("proof answer `{name}` changed since applied.json was written");
        }
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if hashes.is_empty() && error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("cannot list {}", dir.display())),
    };
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let folded = name.to_string_lossy().to_ascii_lowercase();
        if folded.starts_with("p-") && folded.ends_with(".json")
            && !name.to_str().is_some_and(|name| hashes.contains_key(name))
        {
            bail!("unhashed proof answer {} appeared after applied.json was written", entry.path().display());
        }
    }
    Ok(())
}

#[derive(Default)]
struct MathSettleSnapshot {
    models: HashMap<String, Value>,
    cards: HashMap<String, Value>,
}

impl MathSettleSnapshot {
    fn model(&self, head: &str) -> Result<&Value> {
        self.models.get(head).with_context(|| format!("the archive has no model at `{head}`"))
    }

    fn card(&self, address: &str) -> Result<&Value> {
        self.cards.get(address).with_context(|| format!("the archive has no Card at `{address}`"))
    }
}

pub(super) struct MathSettleTarget {
    pub(super) unit: String,
    token: i64,
    input_hash: String,
    plan: Value,
}

fn boundary_model_parts(model: &Value) -> impl Iterator<Item = Result<&str>> {
    model["parts"].as_array().into_iter().flatten().map(|part| field(part, "address"))
}

fn math_card_output(card: &Value, purpose: &str) -> Result<(String, String, String, String, Value)> {
    let address = field(card, "address")?;
    Ok((format!("card/{address}"), "card".to_string(), address.to_string(),
        crate::calls::authored_fingerprint(card), json!({"purpose":purpose})))
}

/// One mathematical unit's boundary work (R239). Every candidate the plan enumerated
/// keeps its own disposition; a supplied candidate carries its independent review; a
/// rejected one is gone through the archive's confirmed deletion and names what was
/// removed. A batch count is never the record, and no candidate may disappear silently.
fn verify_boundary(
    target: &MathSettleTarget, evidence: &BoundaryEvidence<'_>, snapshot: &MathSettleSnapshot,
) -> Result<(Value, MathOutputs)> {
    let MathSettleTarget { unit, token, input_hash, plan } = target;
    let at = field(plan, "unit")?;
    let mine = evidence.candidates_for(at).collect::<Vec<_>>();
    if mine.is_empty() {
        bail!("`{unit}` planned boundary work and the settle record holds no candidate for it");
    }
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for candidate in &mine {
        let address = field(candidate, "address")?;
        if !seen.insert(address.to_string()) {
            bail!("boundary candidate `{address}` is recorded twice");
        }
        if field(candidate, "facet")?.trim().is_empty() {
            bail!("boundary candidate `{address}` names no facet");
        }
        let supplied = candidate["supplied"] == true;
        let review = evidence.reviews_by_addr.get(address).copied();
        let verdict = match review {
            Some(review) => field(review, "verdict")?.to_string(),
            // A supplied candidate is the one an independent review decides; a part the
            // book itself gave needs no review.
            None if supplied => {
                bail!("the supplied boundary candidate `{address}` has no independent review")
            }
            None => "book".to_string(),
        };
        if verdict == "unreviewed" {
            bail!("the supplied boundary candidate `{address}` has no independent review");
        }
        if !["wrong", "ok", "book"].contains(&verdict.as_str()) {
            bail!("unknown boundary review verdict `{verdict}` for `{address}`");
        }
        let now = evidence.resolve(address);
        match evidence.deletions_by_addr.get(address).copied() {
            // A rejected supplied part, or the role part that named it, is removed through
            // the archive's own confirmed deletion: the record names what went and the
            // confirmation issued for exactly that Card.
            Some(deletion) => {
                if verdict == "wrong"
                    && review
                        .map(|r| r["reason"].as_str().unwrap_or_default().trim().is_empty())
                        .unwrap_or(true)
                {
                    bail!("the rejected boundary candidate `{address}` names no reason");
                }
                if verdict != "wrong" && supplied {
                    bail!("the supplied boundary candidate `{address}` was deleted without a review judging it wrong");
                }
                if field(deletion, "confirm")?.trim().is_empty()
                    || field(deletion, "removed")?.trim().is_empty()
                    || field(deletion, "reason")?.trim().is_empty()
                {
                    bail!("the deletion of `{address}` records no confirmed operation");
                }
                removed.push(json!({"address":address,"reason":field(deletion, "reason")?,"removed":field(deletion, "removed")?}));
            }
            None => {
                if verdict == "wrong" {
                    bail!("the rejected boundary candidate `{address}` was not deleted through the confirmed path");
                }
                if supplied && verdict != "ok" {
                    bail!("the kept supplied boundary candidate `{address}` has no review judging it");
                }
                kept.push((address, now, field(candidate, "fingerprint")?));
            }
        }
    }
    // The archive decides which parts are there: a kept candidate is the same Card at
    // the address the recorded mapping gives it, and a rejected one is gone from the
    // unit's own model. Nothing may have vanished behind the count.
    let removed_addresses = removed.iter().map(|row| field(row, "address"))
        .collect::<Result<HashSet<_>>>()?;
    let back = evidence.rename_back(&mine)?;
    for candidate in &mine {
        let address = field(candidate, "address")?;
        if let Some(partner) = evidence.partners_by_addr.get(&(at, address))
            && removed_addresses.contains(partner)
            && !evidence.deletions_by_addr.contains_key(address)
        {
            bail!("the part `{address}` that names the rejected `{partner}` was not deleted through the confirmed path");
        }
    }
    let mut outputs = Vec::with_capacity(kept.len());
    for (address, now, fingerprint) in &kept {
        let card = snapshot.card(now)
            .with_context(|| format!("a kept boundary candidate of `{at}` is gone from the archive"))?;
        if field(card, "address")? != *now || !same_recorded_part(card, &back, fingerprint) {
            bail!("the kept boundary candidate `{address}` is no longer the part this settle recorded");
        }
        outputs.push(math_card_output(card, "boundary_candidate")?);
    }
    if !removed.is_empty() {
        let model = snapshot.model(evidence.resolve(at))?;
        let present = boundary_model_parts(model)
            .map(|address| Ok(crate::calls::authored_fingerprint(snapshot.card(address?)?)))
            .collect::<Result<HashSet<_>>>()?;
        for part in &removed {
            if present.contains(field(part, "removed")?) {
                bail!(
                    "the rejected boundary candidate `{}` is recorded as deleted and is still part of {at}",
                    field(part, "address")?
                );
            }
        }
    }
    let result = json!({
        "schema_version":1,
        "kind":"boundary_completion",
        "unit":unit,
        "token":token,
        "layer":"boundary",
        "state":"done",
        "reused":false,
        "input_hash":input_hash,
        "disposition":"settled",
        "candidates":mine.len(),
        "kept":kept.len(),
        "removed":removed,
        "renames":evidence.renames,
        "need":plan["need"],
        "checks":{"candidates":mine.len(),"kept":kept.len(),"removed":removed.len()}
    });
    Ok((result, outputs))
}

/// One selected formal result's proof review (R240). Every proof step of the unit as it
/// stands now has a verdict: an accepted fix was written and kept every Link it had, an
/// untouched step is the very Card the review read, and a refused correction stays a
/// named obligation instead of quietly completing.
fn verify_proof(
    target: &MathSettleTarget, evidence: &ProofEvidence<'_>, snapshot: &MathSettleSnapshot,
) -> Result<(Value, MathOutputs)> {
    let MathSettleTarget { unit, token, input_hash, plan } = target;
    let at = field(plan, "unit")?;
    let planned = ordered_review_steps(plan)?;
    // Check the proof as it stands now, including every main-line proof step.
    let model = snapshot.model(at)?;
    let current = model["build"]["order"]
        .as_array()
        .context("the unit's model has no build order")?
        .iter()
        .filter(|step| step["line"] == "main")
        .filter(|step| {
            step["facet"]
                .as_str()
                .is_some_and(crate::math::is_proof_step)
        })
        .map(|step| field(step, "address").map(str::to_string))
        .collect::<Result<Vec<_>>>()?;
    if current.is_empty() {
        bail!("`{unit}` was selected for proof review and its model has no proof step now");
    }
    if current != planned {
        bail!("the proof of `{at}` changed since it was planned; re-run the proof review");
    }
    evidence.verify_unique_verdicts(at)?;
    let mut fixed = 0;
    let mut untouched = 0;
    for step in &current {
        let entry = evidence.verdict(at, step)
            .with_context(|| format!("the selected proof step `{step}` was not reviewed"))?;
        let verdict = field(entry, "verdict")?;
        match verdict {
            "ok" => untouched += 1,
            "fix" => {
                if field(entry, "before")? == field(entry, "after")? {
                    bail!("the accepted proof fix for `{step}` did not change the step");
                }
                fixed += 1;
            }
            "refused" => bail!(
                "the refused correction of `{step}` in `{at}` remains a named obligation: {}",
                field(entry, "reason")?
            ),
            other => bail!("unknown proof verdict `{other}` for `{step}`"),
        }
    }
    // P1a M2.6 (M20): the statement was checked against the book, clause by clause: a verdict on
    // the unit's head, `ok` or an accepted fix that changed it. A refused statement fix stays open.
    let head_entry = evidence.verdict(at, at).with_context(|| format!(
        "the statement of `{at}` was not checked against the book (no verdict on the unit's head)"
    ))?;
    match field(head_entry, "verdict")? {
        "ok" => {}
        "fix" => {
            if field(head_entry, "before")? == field(head_entry, "after")? {
                bail!("the accepted statement fix for `{at}` did not change the head");
            }
            fixed += 1;
        }
        "refused" => bail!("the refused correction of the statement of `{at}` remains a named obligation"),
        verdict => bail!("unknown statement verdict `{verdict}` for `{at}`"),
    }
    // The live head is the text the verdict judged: unchanged after `ok`, the written fix after `fix`.
    let live = crate::calls::authored_fingerprint(snapshot.card(at)?);
    let want = evidence.accepted_fingerprint(at, at, head_entry)?;
    if live != want {
        bail!("the statement of `{at}` changed after its review without an accepted fix");
    }
    let mut outputs = Vec::with_capacity(current.len());
    for address in &current {
        let card = snapshot.card(address)
            .with_context(|| format!("a reviewed proof step of `{at}` is gone from the archive"))?;
        let entry = evidence.verdict(at, address).context("missing proof review entry")?;
        let fingerprint = crate::calls::authored_fingerprint(card);
        let body = card["body"].as_str().unwrap_or_default();
        match field(entry, "verdict")? {
            "ok" => {
                if fingerprint != evidence.accepted_fingerprint(at, address, entry)? {
                    bail!("the reviewed proof step `{address}` changed after its review without an accepted fix");
                }
            }
            "fix" => {
                if fingerprint != evidence.accepted_fingerprint(at, address, entry)? {
                    bail!("the accepted proof fix for `{address}` is not the step the archive holds");
                }
                // A correction keeps every Link the step had: the plan cites its premises.
                let links = zt_check::text::link_occurrences(body);
                for link in entry["kept_links"]
                    .as_array()
                    .context("the accepted proof fix records no kept Link")?
                {
                    let link = link.as_str().context("invalid kept Link")?;
                    if !links.iter().any(|occurrence| occurrence.target.eq_ignore_ascii_case(link)) {
                        bail!("the accepted proof fix for `{address}` dropped the Link to `{link}`");
                    }
                }
            }
            _ => {}
        }
        outputs.push(math_card_output(card, "proof_step")?);
    }
    let result = json!({
        "schema_version":1,
        "kind":"proof_completion",
        "unit":unit,
        "token":token,
        "layer":"proof",
        "state":"done",
        "reused":false,
        "input_hash":input_hash,
        "disposition":"reviewed",
        "steps":current.len(),
        "fixed":fixed,
        "untouched":untouched,
        "checks":{"proof_steps":current.len(),"fixed":fixed}
    });
    Ok((result, outputs))
}

pub(super) fn finish_math_unit(
    p: &Prepared, unit: &str, token: i64, zt: &mut Zt, path: &Path, family: DoneBatchFamily,
) -> Result<Value> {
    let _guard = unit_guard(p, unit)?;
    let (claimed, _, _, done, _heartbeat) = finish_claim(p, unit, token)?;
    if done {
        return reuse_math_record(p, unit);
    }
    let path = std::path::absolute(path)?;
    let loaded = MathSettleEvidence::read(&p.out, family, &path)?;
    let evidence = MathSettleEvidence::new(family, &loaded.value)?;
    let target = MathSettleTarget {
        unit: unit.to_string(), token, input_hash: claimed.input_hash.clone(),
        plan: unit_inputs(p, unit)?["plan"].clone(),
    };
    let snapshot = evidence.snapshot(p, zt, std::slice::from_ref(&target))?;
    let (result, outputs) = evidence.verify(&target, &snapshot)?;
    math_record(p, unit, token, &claimed, false, result, &outputs, None)
}

pub(super) fn ready_math_chunk(
    tx: &Transaction, family: DoneBatchFamily, chunk: i64, seen_units: &HashSet<String>,
) -> Result<Vec<MathSettleTarget>> {
    math_chunk(tx, family, chunk, seen_units, None)
}

fn math_chunk(
    tx: &Transaction, family: DoneBatchFamily, chunk: i64, seen_units: &HashSet<String>,
    held: Option<(&str, i64)>,
) -> Result<Vec<MathSettleTarget>> {
    let layer = match family {
        DoneBatchFamily::Boundary => "boundary",
        DoneBatchFamily::Proof => "proof",
        _ => bail!("math settlement requires boundary or proof"),
    };
    let mut statement = tx.prepare(
        "SELECT id,claim_token,input_hash,inputs_json FROM units
         WHERE layer=?1 AND id NOT IN (SELECT value FROM json_each(?2))
           AND ((?4 IS NULL AND state='ready')
             OR (state='claimed' AND owner=?4 AND lease_until>?5))
         ORDER BY logical_key,revision,id LIMIT ?3",
    )?;
    let (owner, now) = held.map_or((None, 0), |(owner, now)| (Some(owner), now));
    let rows = statement.query_map(params![layer, serde_json::to_string(seen_units)?, chunk, owner, now], |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)?, row.get(2)?, row.get::<_, String>(3)?))
    })?;
    rows.map(|row| {
        let (unit, prior_token, input_hash, raw) = row?;
        let mut inputs: Value = serde_json::from_str(&raw)?;
        let token = if held.is_some() { prior_token } else { prior_token.checked_add(1).context("claim token exhausted")? };
        Ok(MathSettleTarget { unit, token, input_hash, plan: inputs["plan"].take() })
    }).collect()
}

pub(super) fn math_settle(argv: &[String]) -> Result<i32> {
    let a = Args::parse(argv, &["Out", "Layer", "Evidence", "Chunk", "Owner", "Lease"], &[])?;
    if !a.positional.is_empty() {
        bail!("unexpected math-settle positional arguments");
    }
    let layer = a.choice("Layer", &["boundary", "proof"])?;
    let family = if layer == "boundary" { DoneBatchFamily::Boundary } else { DoneBatchFamily::Proof };
    let chunk = a.int_or("Chunk", 32)?;
    if chunk <= 0 {
        bail!("-Chunk must be positive");
    }
    let (owner, lease) = math_settle_owner_lease(&a)?;
    let path = PathBuf::from(a.required("Evidence")?);
    let (p, mut zt) = Prepared::open(&a.required("Out")?, false)?;
    let loaded = MathSettleEvidence::read(&p.out, family, &path)?;
    let evidence = MathSettleEvidence::new(family, &loaded.value)?;
    let mut conn = writer(&p)?;
    verify_binding(&conn, &p)?;
    let lease = claim_lease(lease_seconds(), lease);
    let mut seen_units = HashSet::new();
    let mut refused = Vec::new();
    let mut settled = 0;
    loop {
        let observed_at = now_seconds();
        let mut expired = expired_math_claims(&conn, &layer, &owner, observed_at)?;
        expired.retain(|(unit, _)| !seen_units.contains(unit));
        if !expired.is_empty() {
            let release = reclaim_filtered(&p, None, Some(&layer), None, false, None, Some(&expired), Some(&owner), false)?;
            for entry in ["blocked", "skipped"].into_iter().flat_map(|key| ps::list(&release[key])) {
                let unit = field(entry, "unit")?;
                seen_units.insert(unit.to_string());
                refused.push(format!("{unit}: {}", field(entry, "reason")?));
            }
        }
        let mut guards = Vec::new();
        let targets = {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            verify_binding(&tx, &p)?;
            let now = now_seconds();
            reconcile(&tx, now)?;
            let mut page = math_chunk(&tx, family, chunk, &seen_units, Some((&owner, observed_at)))?;
            let resumed = !page.is_empty();
            if !resumed {
                page = ready_math_chunk(&tx, family, chunk, &seen_units)?;
            }
            if page.is_empty() {
                tx.commit()?;
                break;
            }
            let until = now.checked_add(lease).context("claim lease out of range")?;
            let mut targets = Vec::new();
            for target in page {
                let guard = match unit_guard(&p, &target.unit) {
                    Ok(guard) => guard,
                    Err(error) if error.to_string().starts_with("lock_busy:") => {
                        seen_units.insert(target.unit.clone());
                        refused.push(format!("{}: {error:#}", target.unit));
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                if resumed {
                    match renew_in_tx_with_lease(&tx, &target.unit, target.token, lease) {
                        Ok(_) => {}
                        // The next iteration reclaims a lease that expired during this scan.
                        Err(error) if error.to_string().starts_with("stale_claim:") => continue,
                        Err(error) => return Err(error),
                    }
                } else {
                    record_ready_claim(&tx, &target.unit, &owner, target.token, &target.input_hash, until)?;
                }
                seen_units.insert(target.unit.clone());
                guards.push(guard);
                targets.push(target);
            }
            tx.commit()?;
            targets
        };
        if targets.is_empty() {
            continue;
        }
        let fenced = targets.iter().map(|target| (target.unit.clone(), target.token)).collect::<Vec<_>>();
        let heartbeat = start_chunk_heartbeat(&p, fenced.clone());
        let snapshot = match evidence.snapshot(&p, &mut zt, &targets) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                drop(heartbeat);
                drop(guards);
                let error = match reclaim_filtered(
                    &p, None, Some(&layer), None, true, None, Some(&fenced), Some(&owner), true,
                ) {
                    Ok(release) if release["reclaimed"].as_array().is_some_and(|rows| rows.len() == fenced.len()) => {
                        format!("{error:#}")
                    }
                    Ok(release) => format!("{error:#}; claim surrender incomplete: {release}"),
                    Err(release_error) => format!("{error:#}; claim surrender failed: {release_error:#}"),
                };
                util::print_line(&serde_json::to_string(&json!({
                    "ok":false,"layer":layer,"settled":settled,"refused":refused,"error":error
                }))?)?;
                return Ok(1);
            }
        };
        let outcomes = targets.iter().map(|target| -> Result<_> {
            let (result, outputs) = evidence.verify(target, &snapshot)?;
            let result = publish_math_record(&p.out, &target.unit, target.token, result, None)?;
            Ok((result, outputs))
        }).collect::<Vec<_>>();

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        verify_binding(&tx, &p)?;
        let now = now_seconds();
        for (target, outcome) in targets.iter().zip(outcomes) {
            let MathSettleTarget { unit, token, input_hash, .. } = target;
            let claimed = claim(&tx, unit, *token)?;
            if &claimed.input_hash != input_hash {
                bail!("stale_claim: input changed for {unit}");
            }
            let progress: String = tx.query_row("SELECT progress_json FROM units WHERE id=?1", [unit], |r| r.get(0))?;
            pending_jobs(unit, &serde_json::from_str(&progress)?)?;
            let outcome = outcome.and_then(|verified| {
                if let Some((need, _, state)) = dependency_states(&tx, unit)?.into_iter()
                    .find(|(_, condition, state)| !dependency_ready(condition, state))
                {
                    bail!("prerequisite `{need}` became {state} during math settlement");
                }
                Ok(verified)
            });
            match outcome {
                Ok((result, outputs)) => {
                    commit_math_record(&tx, unit, *token, &claimed, &result, &outputs)?;
                    settled += 1;
                }
                Err(error) => {
                    let reason = format!("math_settle_refused: {error:#}");
                    let fault = json!({"unit":unit,"code":"math_settle_refused","cause":reason});
                    fail_claim(&tx, &p, unit, *token, &claimed, "retryable", &fault, now)?;
                    refused.push(format!("{unit}: {reason}"));
                }
            }
        }
        reconcile(&tx, now)?;
        loaded.verify_unchanged()?;
        tx.commit()?;
    }
    util::print_line(&serde_json::to_string(&json!({
        "ok":true,"layer":layer,"settled":settled,"refused":refused,"error":Value::Null
    }))?)?;
    Ok(0)
}

/// Validates that all targets in `ledger done -Units|-UnitsFile` belong to one shared-readiness
/// job family (`termcards/t*` OR `citedcards/t*`). Book publication units keep single-unit `done`.
pub(super) fn validate_done_batch_targets(
    raw: Vec<(String, i64)>,
) -> Result<(DoneBatchFamily, Vec<(String, i64)>)> {
    let targets = validate_unique_targets(raw)?;
    let mut family: Option<DoneBatchFamily> = None;
    for (unit, _) in &targets {
        let f = if let Some(rest) = unit.strip_prefix("termcards/") {
            if rest.starts_with("book@") {
                bail!("ledger done batch supports job units only; book unit {unit} uses single-unit done");
            }
            DoneBatchFamily::TermCardsJob
        } else if let Some(rest) = unit.strip_prefix("citedcards/") {
            if rest.starts_with("book@") {
                bail!("ledger done batch supports job units only; book unit {unit} uses single-unit done");
            }
            DoneBatchFamily::CitedCardsJob
        } else {
            bail!("ledger done batch supports termcards or citedcards job units only, not {unit}");
        };
        match family {
            Some(prev) if prev != f => {
                bail!("ledger done batch cannot mix termcards and citedcards units in one call");
            }
            None => family = Some(f),
            _ => {}
        }
    }
    Ok((family.unwrap(), targets))
}

/// Completes a batch of Term-card or Cited-card job units against ONE parsed, hashed, indexed
/// `readiness.json` snapshot. Does not fault or release claims on failure: callers inspect
/// per-unit `status` (`done` | `stale_claim` | `error`) to drive stale recovery, Term `-Retry`,
/// or final content failure.
pub(super) fn done_batch(
    p: &Prepared,
    family: DoneBatchFamily,
    targets: &[(String, i64)],
    outputs_path: &Path,
) -> Result<Value> {
    let (expected_path, expected_kind, array_key) = match family {
        DoneBatchFamily::TermCardsJob => (
            p.out.join("term-cards").join("check").join("readiness.json"),
            "term_cards_readiness",
            "terms",
        ),
        DoneBatchFamily::CitedCardsJob => (
            p.out.join("cited-cards").join("check").join("readiness.json"),
            "cited_cards_readiness",
            "rows",
        ),
        _ => bail!("use math-settle for boundary and proof settlement"),
    };
    if !expected_path.is_file() {
        bail!(
            "the readiness artifact `{}` is missing; rerun -Step check",
            path_to_string(&expected_path)
        );
    }
    let canon_given = std::fs::canonicalize(outputs_path).context("missing completion evidence")?;
    let canon_expected = std::fs::canonicalize(&expected_path)?;
    if canon_given != canon_expected {
        bail!("completion evidence locator mismatch");
    }
    let raw_bytes = std::fs::read(&canon_given).context("failed to read readiness evidence")?;
    let snapshot_sha = canon::sha256_hex(&raw_bytes);
    let raw_text = std::str::from_utf8(&raw_bytes)
        .context("readiness evidence is not valid UTF-8")?;
    let artifact = canon::parse_json(raw_text).context("invalid readiness JSON evidence")?;
    if artifact["schema_version"] != 1 || artifact["kind"] != expected_kind {
        bail!("not a {expected_kind} artifact");
    }

    // Build an O(1) lookup table keyed by (job_id, row_number) once for the entire batch,
    // refusing duplicate keys before any unit commits so batch verification can never diverge from
    // first-match single-unit verification.
    let mut index: HashMap<(String, u64), Value> = HashMap::new();
    if let Some(items) = artifact[array_key].as_array() {
        for item in items {
            if let (Some(job_id), Some(row_num)) = (
                item["job"].as_str(),
                item["row"].as_u64(),
            ) {
                let key = (job_id.to_string(), row_num);
                if index.insert(key, item.clone()).is_some() {
                    bail!("duplicate readiness entry for job `{job_id}` row {row_num}");
                }
            }
        }
    }

    // Retain an immutable content-addressed copy of the readiness generation used by committed rows.
    let snapshot_copy = expected_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("readiness-{}.json", &snapshot_sha[..12]));
    if !snapshot_copy.is_file() {
        util::write_atomic(&snapshot_copy, raw_text)?;
    }

    let mut results = Vec::with_capacity(targets.len());
    let mut done_n = 0usize;
    let mut stale_n = 0usize;
    let mut error_n = 0usize;
    let mut not_run_n = 0usize;
    let mut stop_reason: Option<&'static str> = None;

    for (unit, token) in targets {
        if stop_reason.is_some() {
            not_run_n += 1;
            results.push(json!({
                "unit": unit,
                "token": token,
                "status": "not_run",
            }));
            continue;
        }
        let outcome = match family {
            DoneBatchFamily::TermCardsJob => termcards_job_finish_indexed(
                p,
                unit,
                *token,
                outputs_path,
                &canon_given,
                &snapshot_copy,
                &artifact,
                &snapshot_sha,
                &index,
            ),
            DoneBatchFamily::CitedCardsJob => citedcards_job_finish_indexed(
                p,
                unit,
                *token,
                outputs_path,
                &canon_given,
                &snapshot_copy,
                &artifact,
                &snapshot_sha,
                &index,
            ),
            _ => unreachable!("math settlement uses its own evidence index"),
        };
        match outcome {
            Ok(v) => {
                done_n += 1;
                let mut entry = json!({
                    "unit": unit,
                    "token": token,
                    "status": "done",
                });
                if v["reused"] == true {
                    entry["reused"] = json!(true);
                }
                results.push(entry);
            }
            Err(error) => {
                let text = format!("{error:#}");
                if text.contains("readiness evidence changed during batch completion") {
                    stop_reason = Some("readiness_changed");
                    not_run_n += 1;
                    results.push(json!({
                        "unit": unit,
                        "token": token,
                        "status": "not_run",
                        "code": "readiness_changed",
                        "cause": short(&text, 300),
                    }));
                    continue;
                }
                let held = finish_batch::held_state(p, unit).ok().flatten();
                let ledger_state = held.as_ref().map(|(s, _, _, _)| s.as_str());
                let committed = held
                    .as_ref()
                    .is_some_and(|(s, tok, _, _)| s == "done" && *tok == *token);
                if text.contains("stale_claim") {
                    stale_n += 1;
                    let mut entry = json!({
                        "unit": unit,
                        "token": token,
                        "status": "stale_claim",
                        "cause": short(&text, 300),
                    });
                    if let Some(st) = ledger_state {
                        entry["ledger_state"] = json!(st);
                    }
                    results.push(entry);
                } else {
                    error_n += 1;
                    let mut entry = json!({
                        "unit": unit,
                        "token": token,
                        "status": "error",
                        "code": cause_code(&text),
                        "cause": short(&text, 300),
                    });
                    if let Some(st) = ledger_state {
                        entry["ledger_state"] = json!(st);
                    }
                    if committed {
                        entry["committed"] = json!(true);
                    }
                    results.push(entry);
                }
            }
        }
    }

    let mut reply = json!({
        "schema_version": 1,
        "kind": "ledger_done_batch",
        "ok": stale_n == 0 && error_n == 0 && not_run_n == 0 && stop_reason.is_none(),
        "units": results.len(),
        "done": done_n,
        "stale": stale_n,
        "errors": error_n,
        "not_run": not_run_n,
        "snapshot": path_to_string(&snapshot_copy),
        "results": results,
    });
    if let Some(reason) = stop_reason {
        reply["stop_reason"] = json!(reason);
    }
    Ok(reply)
}

#[allow(clippy::too_many_arguments)]
fn termcards_job_finish_indexed(
    p: &Prepared,
    unit: &str,
    token: i64,
    path: &Path,
    canon_path: &Path,
    snapshot_copy: &Path,
    artifact: &Value,
    snapshot_sha: &str,
    index: &HashMap<(String, u64), Value>,
) -> Result<Value> {
    let rest = unit
        .strip_prefix("termcards/")
        .context("not a Term-card unit")?;
    let (key, revision) = rest
        .split_once('@')
        .context("invalid Term-card unit")?;
    let revision: i64 = revision.parse().context("invalid Term-card revision")?;
    let inputs = unit_inputs(p, unit)?;
    let kind = field(&inputs, "kind")?;
    if inputs["schema_version"] != 1 || kind != "term_card_job" || key == "book" {
        bail!("the Term-card unit `{unit}` does not carry a job plan input");
    }
    if inputs["plan_revision"].as_i64() != Some(revision) {
        bail!("the Term-card unit `{unit}` is bound to another plan revision");
    }
    finish_claim_checked(p, unit, token)?;
    let _guard = unit_guard(p, unit)?;
    // Verify claim/done state and row readiness BEFORE touching the claim's activity timestamp
    // with a heartbeat renewal, so unready rows stay releasable for `-Retry`.
    let (_claimed, _progress, _run, done) = finish_claim_checked(p, unit, token)?;
    if done {
        return Ok(json!({"schema_version":1,"unit":unit,"state":"done","reused":true}));
    }
    let bound = |value: &Value, expected: &Value| -> Result<()> {
        if value != expected {
            bail!("the Term-card readiness is bound to another plan; rerun -Step plan");
        }
        Ok(())
    };
    bound(&artifact["book"], &inputs["book"])?;
    bound(&artifact["plan_revision"], &inputs["plan_revision"])?;
    bound(&artifact["plan_hash"], &inputs["plan_hash"])?;
    bound(&artifact["list"]["body_sha256"], &inputs["list_sha256"])?;
    bound(&artifact["source"]["fingerprint"], &inputs["source_fingerprint"])?;

    let job = &inputs["job"];
    let id = field(job, "id")?;
    let rows = job["rows"]
        .as_array()
        .filter(|rows| !rows.is_empty())
        .context("the Term-card job names no row")?;
    let mut verified = Vec::with_capacity(rows.len());
    for row in rows {
        let number = row.as_u64().context("invalid Term-card row number")?;
        let term = index
            .get(&(id.to_string(), number))
            .with_context(|| format!("the readiness result holds no row {number} of job `{id}`"))?;
        if term["status"] != "ready" {
            bail!(
                "row {number} of the Term-card job `{id}` is `{}`, not ready",
                term["status"].as_str().unwrap_or("unknown")
            );
        }
        verified.push(json!({
            "row": number,
            "term": term["term"],
            "draft_sha256": term["draft_sha256"],
            "render_sha256": term["render_sha256"],
        }));
    }
    let result = json!({
        "schema_version": 1,
        "kind": "termcards_completion",
        "unit": unit,
        "token": token,
        "job": id,
        "rows": verified,
        "readiness": {"path": path_to_string(path), "snapshot": path_to_string(snapshot_copy), "sha256": snapshot_sha},
    });
    let mut conn = writer(p)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    verify_binding(&tx, p)?;
    let claimed = claim(&tx, unit, token)?;
    let current_sha = canon::sha256_hex(&std::fs::read(canon_path)?);
    if current_sha != snapshot_sha {
        bail!("readiness evidence changed during batch completion; rerun -Step check");
    }
    output(
        &tx,
        unit,
        "completion",
        "file",
        &path_to_string(snapshot_copy),
        snapshot_sha,
        &result,
    )?;
    completion_fault(p, "after_outputs")?;
    tx.execute(
        "UPDATE units SET state='done',result_json=?2,completed_at=?3,lease_until=NULL,retry_after=NULL,fault_class=NULL,fault_json=NULL WHERE id=?1",
        params![unit, canon::canonical_json(&result), canon::utc_now_o()],
    )?;
    event(
        &tx,
        unit,
        Some(&claimed.owner),
        Some(token),
        "completed",
        &json!({"disposition":"verified","kind":result["kind"]}),
    )?;
    completion_fault(p, "before_commit")?;
    tx.commit()?;
    completion_fault(p, "after_commit")?;
    let mut line = result;
    line["state"] = json!("done");
    Ok(line)
}

#[allow(clippy::too_many_arguments)]
fn citedcards_job_finish_indexed(
    p: &Prepared,
    unit: &str,
    token: i64,
    path: &Path,
    canon_path: &Path,
    snapshot_copy: &Path,
    artifact: &Value,
    snapshot_sha: &str,
    index: &HashMap<(String, u64), Value>,
) -> Result<Value> {
    let inputs = unit_inputs(p, unit)?;
    let kind = field(&inputs, "kind")?;
    if kind != "cited_cards_job" {
        bail!("the Cited Card unit `{unit}` does not carry a job plan input");
    }
    finish_claim_checked(p, unit, token)?;
    let _guard = unit_guard(p, unit)?;
    let (_claimed, _progress, _run, done) = finish_claim_checked(p, unit, token)?;
    if done {
        return Ok(json!({"schema_version":1,"unit":unit,"state":"done","reused":true}));
    }
    if artifact["plan_hash"] != inputs["plan_hash"]
        || artifact["plan_revision"] != inputs["plan_revision"]
    {
        bail!("the Cited Card evidence is bound to another plan; rerun -Step plan");
    }
    let id = field(&inputs["job"], "id")?;
    let rows = inputs["job"]["rows"].as_array().cloned().unwrap_or_default();
    for n in &rows {
        let number = n.as_u64().context("invalid Cited Card row number")?;
        let status = index
            .get(&(id.to_string(), number))
            .and_then(|s| s["status"].as_str())
            .unwrap_or("missing");
        if status != "ready" {
            bail!("row {n} of the Cited Card job `{id}` is `{status}`, not ready");
        }
    }
    let result = json!({
        "schema_version": 1,
        "kind": "citedcards_completion",
        "unit": unit,
        "token": token,
        "rows": rows,
        "evidence": {"path": path_to_string(path), "snapshot": path_to_string(snapshot_copy), "sha256": snapshot_sha},
    });
    let mut conn = writer(p)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    verify_binding(&tx, p)?;
    let claimed = claim(&tx, unit, token)?;
    let current_sha = canon::sha256_hex(&std::fs::read(canon_path)?);
    if current_sha != snapshot_sha {
        bail!("readiness evidence changed during batch completion; rerun -Step check");
    }
    output(
        &tx,
        unit,
        "completion",
        "file",
        &path_to_string(snapshot_copy),
        snapshot_sha,
        &result,
    )?;
    tx.execute(
        "UPDATE units SET state='done',result_json=?2,completed_at=?3,lease_until=NULL,retry_after=NULL,fault_class=NULL,fault_json=NULL WHERE id=?1",
        params![unit, canon::canonical_json(&result), canon::utc_now_o()],
    )?;
    event(
        &tx,
        unit,
        Some(&claimed.owner),
        Some(token),
        "completed",
        &json!({"disposition":"verified","kind":result["kind"]}),
    )?;
    tx.commit()?;
    let mut line = result;
    line["state"] = json!("done");
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_chunk_resumes_only_unexpired_unseen_claims_of_the_same_owner() {
        let mut conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();
        let tx = conn.transaction().unwrap();
        for (key, owner, until) in [("a", "owner", 60), ("b", "other", 60), ("c", "owner", 30), ("d", "owner", 60)] {
            tx.execute(
                "INSERT INTO units(id,layer,logical_key,revision,state,inputs_json,input_hash,owner,claim_token,lease_until,created_at)
                 VALUES(?1,'proof',?1,1,'claimed','{}','hash',?2,7,?3,'now')",
                params![key, owner, until],
            ).unwrap();
        }
        let seen = HashSet::from(["a".to_string()]);
        let resumed = math_chunk(&tx, DoneBatchFamily::Proof, 1, &seen, Some(("owner", 30))).unwrap();
        assert_eq!(resumed.len(), 1);
        assert_eq!((resumed[0].unit.as_str(), resumed[0].token), ("d", 7));
    }

    #[test]
    fn math_settle_evidence_refuses_changed_or_missing_bytes_before_commit() {
        let dir = tempfile::tempdir().unwrap();
        for (family, relative, kind) in [
            (DoneBatchFamily::Boundary, "math/boundary/settled.json", "boundary_settle"),
            (DoneBatchFamily::Proof, "math/proof/applied.json", "proof_apply"),
        ] {
            let path = dir.path().join(relative);
            let value = json!({"schema_version": 1, "kind": kind});
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, format!("\u{feff}{value}")).unwrap();
            let loaded = MathSettleEvidence::read(dir.path(), family, &path).unwrap();
            assert_eq!(loaded.value, value);
            loaded.verify_unchanged().unwrap();

            // Removing the BOM preserves the parsed value but changes the evidence bytes.
            std::fs::write(&path, value.to_string()).unwrap();
            let changed = loaded.verify_unchanged().unwrap_err();
            assert_eq!(changed.to_string(), "math settle evidence changed during settlement");
            std::fs::remove_file(&path).unwrap();
            let missing = loaded.verify_unchanged().unwrap_err();
            assert_eq!(missing.to_string(), "math settle evidence changed during settlement");
        }
    }

    #[test]
    fn proof_answer_hashes_refuse_modified_missing_or_unlisted_answers() {
        let dir = tempfile::tempdir().unwrap();
        let answer = dir.path().join("p-one.json");
        std::fs::write(&answer, "{}").unwrap();
        let hashes = json!({"p-one.json":canon::sha256_hex(b"{}")});
        let hashes = hashes.as_object().unwrap();
        verify_proof_answer_hashes(dir.path(), hashes).unwrap();
        std::fs::write(&answer, "{ }").unwrap();
        assert!(verify_proof_answer_hashes(dir.path(), hashes).unwrap_err().to_string().contains("changed"));
        std::fs::remove_file(&answer).unwrap();
        assert!(verify_proof_answer_hashes(dir.path(), hashes).unwrap_err().to_string().contains("cannot read"));
        std::fs::write(&answer, "{}").unwrap();
        std::fs::write(dir.path().join("P-extra.JSON"), "{}").unwrap();
        assert!(verify_proof_answer_hashes(dir.path(), hashes).unwrap_err().to_string().contains("unhashed"));
    }

    #[test]
    fn proof_verification_requires_a_changed_head_and_exact_kept_link_targets() {
        let head = "K/2|a";
        let step = "K/2|a|a";
        let steps = json!([{"address":step,"facet":"结论","line":"main"}]);
        let target = MathSettleTarget {
            unit: "proof/unit@1".into(), token: 1, input_hash: "hash".into(),
            plan: json!({"unit":head,"steps":steps}),
        };
        let mut snapshot = MathSettleSnapshot::default();
        snapshot.models.insert(head.into(), json!({"build":{"order":steps}}));
        let head_card = json!({"address":head,"body":"checked statement"});
        let head_fingerprint = crate::calls::authored_fingerprint(&head_card);
        snapshot.cards.insert(head.into(), head_card);
        for (head_before, body, expected) in [
            (head_fingerprint.as_str(), "valid [[K/1]]", Some("did not change the head")),
            ("older", "different [[K/10]]", Some("dropped the Link")),
            ("older", "different [[K/1|a]]", Some("dropped the Link")),
            ("older", "exact [[premise@k/1]]", None),
        ] {
            let step_card = json!({"address":step,"body":body});
            let applied = json!({"reviewed":[
                {"unit":head,"address":head,"verdict":"fix","before":head_before,"after":head_fingerprint},
                {"unit":head,"address":step,"verdict":"fix","before":"older",
                 "after":crate::calls::authored_fingerprint(&step_card),"kept_links":["K/1"]}
            ]});
            snapshot.cards.insert(step.into(), step_card);
            let evidence = ProofEvidence::new(&applied).unwrap();
            let verified = verify_proof(&target, &evidence, &snapshot);
            if let Some(expected) = expected {
                assert!(verified.unwrap_err().to_string().contains(expected));
            } else {
                assert!(verified.is_ok());
            }
        }
    }

    #[test]
    fn layer_group_targets_require_canonical_unique_ids() {
        let ok = parse_layer_group_targets(
            "digest",
            vec![("digest/g001@1".into(), 2), ("digest/g012@1".into(), 3)],
        )
        .unwrap();
        assert_eq!(ok, vec![("digest/g001@1".into(), 1, 2), ("digest/g012@1".into(), 12, 3)]);
        assert!(parse_layer_group_targets("digest", vec![("digest/g1@1".into(), 1)]).is_err());
        assert!(parse_layer_group_targets("digest", vec![("digest/g0001@1".into(), 1)]).is_err());
        assert!(parse_layer_group_targets("digest", vec![("link/g001@1".into(), 1)]).is_err());
        assert!(
            parse_layer_group_targets(
                "digest",
                vec![("digest/g001@1".into(), 1), ("digest/g001@1".into(), 2)]
            )
            .unwrap_err()
            .to_string()
            .contains("twice")
        );
        assert!(parse_layer_group_targets("link", vec![("link/g002@1".into(), 0)]).is_err());
    }

    #[test]
    fn done_batch_targets_require_single_job_family() {
        let (fam, list) = validate_done_batch_targets(vec![
            ("termcards/t001@2".into(), 3),
            ("termcards/t013@2".into(), 4),
        ])
        .unwrap();
        assert_eq!(fam, DoneBatchFamily::TermCardsJob);
        assert_eq!(list.len(), 2);

        let (fam2, _) = validate_done_batch_targets(vec![("citedcards/t001@1".into(), 1)]).unwrap();
        assert_eq!(fam2, DoneBatchFamily::CitedCardsJob);

        assert!(validate_done_batch_targets(vec![("termcards/book@2".into(), 1)]).is_err());
        assert!(validate_done_batch_targets(vec![("citedcards/book@1".into(), 1)]).is_err());
        assert!(
            validate_done_batch_targets(vec![
                ("termcards/t001@2".into(), 1),
                ("citedcards/t001@1".into(), 1),
            ])
            .is_err()
        );
        assert!(validate_done_batch_targets(vec![("digest/g001@1".into(), 1)]).is_err());
    }

    #[test]
    fn units_and_ids_files_parse_standard_shapes() {
        let dir = tempfile::tempdir().unwrap();
        let ufile = dir.path().join("units.json");
        std::fs::write(
            &ufile,
            r#"[{"id":"termcards/t001@1","token":5,"extra":true},{"unit":"termcards/t013@1","token":6}]"#,
        )
        .unwrap();
        let parsed = parse_units_file(&ufile.to_string_lossy()).unwrap();
        assert_eq!(
            parsed,
            vec![("termcards/t001@1".into(), 5), ("termcards/t013@1".into(), 6)]
        );

        let ifile = dir.path().join("ids.json");
        std::fs::write(&ifile, r#"["termcards/t001@1", {"id":"termcards/t013@1"}]"#).unwrap();
        let ids = parse_ids_file(&ifile.to_string_lossy()).unwrap();
        assert!(ids.contains("termcards/t001@1"));
        assert!(ids.contains("termcards/t013@1"));
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn transport_and_archive_identity_fault_classifiers_cover_closed_client() {
        assert!(is_transport_fault(&anyhow::anyhow!("zt mcp is closed")));
        assert!(is_transport_fault(&anyhow::anyhow!("transport_closed: pipe broke")));
        assert!(!is_transport_fault(&anyhow::anyhow!("stale_claim: unit changed")));
        assert!(is_archive_identity_fault(&anyhow::anyhow!(
            "archive_identity_mismatch: live archive differs"
        )));
        assert!(is_archive_identity_fault(&anyhow::anyhow!(
            "archive_identity_changed: group-start"
        )));
        assert!(!is_archive_identity_fault(&anyhow::anyhow!("read_view_changed")));
    }

    #[test]
    fn planning_stop_code_preserves_scope_refused_and_card_locked() {
        assert_eq!(
            crate::lockcheck::refusal_code(&json!({"error": "scope_refused"})),
            "scope_refused"
        );
        assert_eq!(
            crate::lockcheck::refusal_code(&json!({"code": "scope_refused"})),
            "scope_refused"
        );
        assert_eq!(
            crate::lockcheck::refusal_code(&json!({"error": "card_locked"})),
            "card_locked"
        );
    }

    #[test]
    fn finish_batch_rejects_noncanonical_group_aliases() {
        assert!(finish_batch::validate_batch_targets(vec![("cards/g1@1".into(), 1)]).is_err());
        assert!(finish_batch::validate_batch_targets(vec![("events/g01@1".into(), 1)]).is_err());
        assert!(finish_batch::validate_batch_targets(vec![("findings/g1@1".into(), 1)]).is_err());
        assert!(finish_batch::validate_batch_targets(vec![("cards/g001@1".into(), 1)]).is_ok());
        assert!(finish_batch::validate_batch_targets(vec![("events/g001@1".into(), 1)]).is_ok());
        assert!(finish_batch::validate_batch_targets(vec![("findings/g001@1".into(), 1)]).is_ok());
    }
}
