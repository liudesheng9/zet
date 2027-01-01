//! The zt helper (`zt-digest call`), the Rust form of `skills/zt/scripts/zt-mcp.ps1`.
//!
//! It runs a JSON array of calls (or one call) through one `zt mcp` in order
//! and prints one compact line per call: `N ok <address>` for writes,
//! `N <json>` for reads, `N error <message>` on failure, after which the last
//! line is `resume: -From N -Addresses a0,a1,...` and the exit code is 1.
//! A failure the archive answered with a typed refusal also prints one line
//! before the resume line: `<code> <compact JSON>` (for example
//! `card_locked {"error":"card_locked","tree":"K","reason":"create-inside",...}`),
//! so a Lock refusal keeps its tree, Lock id, reason and hint across this
//! helper boundary and is never retried as a provider or transient fault.
//!
//!   `@@N`      in any string argument: the address call N returned (0-based).
//!   -From N -Addresses a0,...   skip the calls before N; their addresses still resolve `@@`.
//!   -Log f     append the address of every Card a create call makes.
//!   -Allow f   only those Cards (one per line) and Cards made in this run may change.
//!   -Beneath f these earlier Cards take only a new Side successor.
//!   -Moves f   append {"i":N,"moved":{...}} per call that renumbered Cards.
//!   -SrcLog f  append `<address>\t<src>` per Card made from a call with a `src` field
//!              (the helper removes `src` before the call reaches zt).
//!   append_card {at, text}: add a paragraph to the end of a Card (helper-only call); the edit
//!              carries the text it read as its base, so a change in between is refused.
//!
//! The Write scope is the server's (docs/agent-write-scope-proposal.md): `call` starts its `zt mcp`
//! with `--scope literature` and passes `-Allow`/`-Beneath` as `--allow`/`--beneath`; `open-call` is
//! the same helper in the open scope, for hand work on Topic trees, and no digest job's approval
//! allows it. A write outside the scope fails with the server's typed `scope_refused` line.
//!
//! The digest tools run the same code in-process through `run` and `invoke`.

use crate::args::Args;
use crate::ledger::{ManifestEdit, edit_manifests};
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use zt_check::mcp::{reply_error, reply_text};

/// The tree operations a zt 0.51 batch item may be (PRD #228): a chunk holding one is confirmed by
/// its plan hash.
const TREE_TOOLS: [&str; 9] = ["move_card", "insert_card", "delete_card", "move_span", "delete_span", "indent", "outdent", "reorder", "relink"];

#[derive(Default)]
pub struct Options {
    pub from: usize,
    pub addresses: Vec<String>,
    pub log: String,
    pub moves: String,
    pub src_log: String,
}

impl Options {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The `zt mcp` declarations of an allow list and a beneath list (`--allow f`, `--beneath f`): the
/// server enforces them for every write of the connection that starts with them. An empty path
/// declares nothing.
pub fn scope_lists(allow: &str, beneath: &str) -> Result<Vec<String>> {
    let mut declared = Vec::new();
    for (flag, path) in [("--allow", allow), ("--beneath", beneath)] {
        if !path.is_empty() {
            let full = std::path::absolute(path).with_context(|| format!("cannot resolve {flag} list `{path}`"))?;
            declared.extend([flag.to_string(), full.to_string_lossy().into_owned()]);
        }
    }
    Ok(declared)
}

/// A connection that may change only these Cards (and the Cards it makes): the list goes to a file
/// under `work` and `zt mcp` starts with `--allow` on it.
pub fn start_allowed(work: &str, name: &str, addresses: &[String]) -> Result<Zt> {
    let path = std::path::Path::new(work).join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, addresses.iter().map(|a| format!("{a}\n")).collect::<String>())
        .with_context(|| format!("cannot write the allow list {}", path.display()))?;
    crate::zt::start_with(&scope_lists(&path.to_string_lossy(), "")?)
}

/// One call that succeeded.
pub struct Done {
    #[allow(dead_code)]
    pub index: usize,
    /// The line the helper prints for it.
    pub line: String,
    /// A read's answer (the reply text as JSON), or None for a write or a non-JSON answer.
    pub value: Option<Value>,
}

/// The call that failed: its index, the message, and the addresses so far.
pub struct Failure {
    pub index: usize,
    pub message: String,
    pub resolved: Vec<String>,
    /// The typed refusal the MCP replied with, when it sent one (R183, R338). A `card_locked`
    /// refusal keeps its tree, Lock id, reason and hint as JSON across this helper boundary, so a
    /// caller recognizes a Lock without matching English text and never retries it as a fault.
    pub refusal: Option<Value>,
}

impl Failure {
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("{} error {}", self.index, one_line(&self.message))];
        if let Some(refusal) = &self.refusal {
            lines.push(format!("{} {}", refusal_code(refusal), util::compact(refusal)));
            // S27 (#166, R0447): the blocking fault lines of a `card_check` refusal are the content
            // a writer must fix. They follow the refusal's JSON, one per line, exactly as the
            // checker wrote them, so no writer parses the JSON or the message to find them.
            lines.extend(self.refusal_fault_lines());
        }
        lines.push(format!("resume: -From {} -Addresses {}", self.index, self.resolved.join(",")));
        lines
    }

    /// The blocking fault lines of a `card_check` refusal (S27, #166, R0447): the refusal's own
    /// `faults` array without the lines the checker marked `(advisory)`. Any other refusal carries
    /// none, and a Lock keeps exactly its three lines.
    pub fn refusal_fault_lines(&self) -> Vec<String> {
        let Some(refusal) = self.refusal.as_ref().filter(|refusal| refusal["error"] == json!("card_check")) else {
            return Vec::new();
        };
        refusal["faults"]
            .as_array()
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|line| !line.is_empty() && !line.contains("(advisory)"))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The `error` code of a structured refusal (`card_locked`, a read limit, a batch conflict).
fn refusal_code(refusal: &Value) -> &str {
    refusal["error"].as_str().unwrap_or("refusal")
}

/// The structured refusal of an MCP error reply: the reply's `structuredContent` when it carries an
/// `error` code. A transport-level error reply has none, and stays text only.
pub(crate) fn refusal_of(reply: &Value) -> Option<Value> {
    let structured = reply["result"]["structuredContent"].as_object()?;
    structured.get("error").and_then(Value::as_str)?;
    Some(Value::Object(structured.clone()))
}

/// The one message line of a typed refusal: its code and the sentence the archive wrote, so the
/// text a person or an agent reads still explains what stopped and why.
fn typed_message(message: &str, refusal: &Option<Value>) -> String {
    match refusal {
        Some(refusal) => match refusal["message"].as_str() {
            Some(said) => format!("{}: {said}", refusal_code(refusal)),
            None => message.to_string(),
        },
        None => message.to_string(),
    }
}

pub(crate) fn identified_batch_reply(raw: Value, invalid_json: &'static str) -> Result<Value> {
    identified_batch_reply_at(raw, invalid_json, None)
}

fn recovery_message(start: usize) -> String {
    format!("identified chunk starting at call {start}: commit status unknown; repeat the same accepted input and OperationPrefix to recover")
}

fn identified_batch_reply_at(mut raw: Value, invalid_json: &'static str, commit_start: Option<usize>) -> Result<Value> {
    if let Some(message) = reply_error(&raw) {
        let mut refusal = refusal_of(&raw).or_else(|| {
            if !raw["result"]["structuredContent"].is_null() {
                return None;
            }
            serde_json::from_str::<Value>(&reply_text(&raw))
                .ok()
                .filter(|refusal| refusal["error"].is_string())
        });
        if let (Some(start), Some(refusal)) = (commit_start, refusal.as_mut())
            && let Some(index) = refusal["item"]["index"].as_u64().filter(|&index| index < 64)
        {
            refusal["failed_op"] = json!(start as u64 + index);
        }
        let said = typed_message(&message, &refusal);
        match refusal {
            Some(refusal) if crate::lockcheck::is_planning_stop(&refusal) => {
                return Err(crate::lockcheck::Stopped(refusal).into());
            }
            Some(refusal) => bail!("zt: {said} {}", util::compact(&refusal)),
            None => match commit_start {
                Some(start) => bail!("{}: zt: {said}", recovery_message(start)),
                None => bail!("zt: {said}"),
            },
        }
    }
    let decoded = match raw.get_mut("result").and_then(|result| result.get_mut("structuredContent")) {
        Some(value) if value.is_object() => Ok(value.take()),
        None | Some(Value::Null) => serde_json::from_str(&reply_text(&raw)).context(invalid_json),
        Some(_) => Err(anyhow::anyhow!("apply_batch structuredContent must be a JSON object")),
    };
    let reply = if let Some(start) = commit_start { decoded.with_context(|| recovery_message(start))? } else { decoded? };
    // Previews return refusals as rows, including the archive's typed planning stops.
    if let Some(refusals) = reply["refusals"].as_array().filter(|rows| !rows.is_empty()) {
        if let Some(stop) = refusals.iter().map(|row| &row["refusal"])
            .find(|refusal| crate::lockcheck::is_planning_stop(refusal))
        {
            return Err(crate::lockcheck::Stopped(stop.clone()).into());
        }
        bail!("zt: preview refused {}", util::compact(&reply["refusals"]));
    }
    Ok(reply)
}

static WS_NEWLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\r?\n\s*").unwrap());
static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@@(\d+)").unwrap());

fn one_line(message: &str) -> String {
    WS_NEWLINE.replace_all(message, " ").into_owned()
}

/// `@@N` in every string of a value: the address of call N.
fn resolve_refs(value: &Value, resolved: &[String]) -> Result<Value> {
    Ok(match value {
        Value::String(text) => {
            let mut error = None;
            let out = REF.replace_all(text, |c: &regex::Captures| {
                let n: usize = c[1].parse().unwrap_or(usize::MAX);
                match resolved.get(n).filter(|a| !a.is_empty()) {
                    Some(a) => a.clone(),
                    None => {
                        error.get_or_insert(format!("@@{} has no address yet", &c[1]));
                        String::new()
                    }
                }
            });
            if let Some(error) = error {
                bail!(error);
            }
            Value::String(out.into_owned())
        }
        Value::Object(map) => {
            let mut copy = Map::new();
            for (k, v) in map {
                copy.insert(k.clone(), resolve_refs(v, resolved)?);
            }
            Value::Object(copy)
        }
        Value::Array(list) => Value::Array(list.iter().map(|v| resolve_refs(v, resolved)).collect::<Result<_>>()?),
        other => other.clone(),
    })
}

/// The Topic title comparison the server's Topic title rule uses too (one implementation).
pub use zt_check::scope::{similarity, title_key};

/// The concept gate's lock: the file opened with no sharing, for at most 120 seconds of waiting.
pub(crate) struct Gate(#[allow(dead_code)] std::fs::File);

pub(crate) fn lock_gate(path: &str) -> Result<Gate> {
    let full = std::path::absolute(path)?;
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        match options.open(&full) {
            Ok(file) => return Ok(Gate(file)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(error.into()),
            Err(_) => {
                if Instant::now() > deadline {
                    bail!("the Topic gate `{path}` stayed locked for 120 seconds");
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

fn arg_str(arguments: &Value, key: &str) -> String {
    match &arguments[key] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Single-call replies can identify their output by address alone.
fn single_call_reference_address<'a>(tool: &str, result: &'a Value) -> Option<&'a str> {
    if matches!(tool, "delete_card" | "delete_span" | "relink" | "reorder")
        || result.get("card_id").is_some_and(|id| !id.is_string())
    {
        return None;
    }
    result["address"].as_str().filter(|address| !address.is_empty())
}

fn reference_address<'a>(tool: &str, result: &'a Value) -> Option<&'a str> {
    result.get("card_id").and_then(Value::as_str).filter(|id| !id.is_empty())?;
    single_call_reference_address(tool, result)
}


/// Finds decoded control characters that can result from under-escaped TeX in authored text.
pub(crate) fn control_char_faults(text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut math_ranges = None;
    for (at, ch) in text.char_indices() {
        let fault = match ch {
            '\u{0008}' => "U+0008 backspace",
            '\u{000C}' => "U+000C form feed",
            '\t' => {
                let tail = &text[at + 1..];
                let stem_end = tail.find(|ch: char| !ch.is_ascii_alphabetic()).unwrap_or(tail.len());
                let stem = &tail[..stem_end];
                if !matches!(
                    stem,
                    "ext" | "extbf" | "extit" | "extrm" | "exttt" | "extsf" | "extnormal"
                        | "ag" | "heta" | "imes" | "ilde" | "o" | "op" | "au"
                        | "riangle" | "riangleleft" | "riangleright" | "an" | "anh" | "frac"
                ) {
                    continue;
                }

                let in_math = math_ranges
                    .get_or_insert_with(|| zt_check::text::math_ranges(text))
                    .iter()
                    .any(|range| range.contains(&at));
                let before = text[..at].rsplit('\n').next().unwrap_or_default().trim_end();
                let after_stem = &tail[stem_end..];
                let after = after_stem.trim_start_matches([' ', '\t']);
                let adjacent_tex = before.ends_with(['$', '\\', '^', '_', '{', '=', '+', '-'])
                    || after.starts_with(['$', '\\', '^', '_', '{', '}', '=', '+', '-']);
                let bare_arrow = stem == "o" && after_stem.starts_with(' ');
                let distinctive = !matches!(stem, "o" | "op" | "au" | "an" | "ag");
                // Outside math, a leading tab in a Markdown line is indentation.
                if !in_math && (before.is_empty() || !(adjacent_tex || bare_arrow || distinctive)) {
                    continue;
                }
                "U+0009 tab in a damaged TeX escape"
            }
            _ => continue,
        };
        faults.push(format!("{fault} at byte {at}"));
    }
    faults
}

/// Validate the call envelope without restricting the MCP tool registry.
fn preflight_call_schema(calls: &[Value]) -> Result<()> {
    for (index, call) in calls.iter().enumerate() {
        let call = call.as_object().with_context(|| format!("call {index}: expected a JSON object"))?;
        let tool = call.get("tool")
            .and_then(Value::as_str)
            .filter(|tool| !tool.trim().is_empty())
            .with_context(|| format!(r#"call {index}: "tool" must be a nonempty string"#))?;
        let replacement = match tool {
            "read_card" => Some("get_card"),
            "update_card" => Some("edit_card"),
            "write_card" => Some("edit_card or create_successor"),
            "get_cards_batch" => Some("get_cards"),
            _ => None,
        };
        if let Some(replacement) = replacement {
            bail!("call {index}: unknown tool `{tool}`. Use {replacement} instead.");
        }
        let arguments = call.get("arguments");
        if arguments.is_none()
            && let Some(field) = ["args", "params", "input", "payload"]
                .into_iter()
                .find(|field| call.contains_key(*field))
        {
            bail!(r#"call {index}: use "arguments" instead of "{field}""#);
        }
        if let Some(field) = [
            "at", "address", "addresses", "body", "title", "text", "facet", "type",
            "query", "tree", "before", "after", "to", "into",
        ]
        .into_iter()
        .find(|field| call.contains_key(*field))
        {
            bail!(r#"call {index}: move top-level "{field}" inside "arguments""#);
        }
        if arguments.is_some_and(|value| !value.is_object()) {
            bail!(r#"call {index}: "arguments" must be a JSON object"#);
        }
    }
    Ok(())
}

/// Validate call envelopes and decoded authored text before any call in the list can commit.
fn preflight_call_text(calls: &[Value]) -> Result<()> {
    preflight_call_schema(calls)?;
    for (index, call) in calls.iter().enumerate() {
        let args = &call["arguments"];
        let fields = ["title", "body", "text", "bibtex", "facet", "term"]
            .into_iter()
            .map(|field| (field, &args[field]))
            .chain([("owned_paragraph.text", &args["owned_paragraph"]["text"])]);
        for (field, value) in fields {
            if let Some(text) = value.as_str() {
                let faults = control_char_faults(text);
                if !faults.is_empty() {
                    bail!("call {index} {field}: {}", faults.join(", "));
                }
            }
        }

        if call["tool"] == "apply_batch" {
            for field in ["items", "preview_items"] {
                if let Some(items) = args[field].as_array() {
                    preflight_call_text(items).with_context(|| format!("call {index} {field}"))?;
                }
            }
        }
    }
    Ok(())
}

/// Runs the calls in order, then records the confirmed creates even if a later call failed.
pub fn run(zt: &mut Zt, calls: &[Value], options: &mut Options) -> Result<(Vec<Done>, Option<Failure>)> {
    preflight_call_text(calls)?;
    let mut log_lines = Vec::new();
    let mut src_log_lines = Vec::new();
    let outcome = run_calls(zt, calls, options, &mut log_lines, &mut src_log_lines);
    let mut edits = Vec::new();
    if !log_lines.is_empty() {
        edits.push(ManifestEdit::AppendLines { path: options.log.clone(), lines: log_lines });
    }
    if !src_log_lines.is_empty() {
        edits.push(ManifestEdit::AppendLines { path: options.src_log.clone(), lines: src_log_lines });
    }
    if !edits.is_empty() {
        edit_manifests(&edits)?;
    }
    outcome
}

fn run_calls(
    zt: &mut Zt,
    calls: &[Value],
    options: &Options,
    log_lines: &mut Vec<String>,
    src_log_lines: &mut Vec<String>,
) -> Result<(Vec<Done>, Option<Failure>)> {
    let mut done = Vec::new();
    let mut resolved: Vec<String> = (0..options.from).map(|i| options.addresses.get(i).cloned().unwrap_or_default()).collect();
    macro_rules! fail {
        ($i:expr, $message:expr) => {
            return Ok((done, Some(Failure { index: $i, message: $message.to_string(), resolved, refusal: None })))
        };
        ($i:expr, $message:expr, $refusal:expr) => {
            return Ok((done, Some(Failure { index: $i, message: $message.to_string(), resolved, refusal: $refusal })))
        };
    }
    for (i, call) in calls.iter().enumerate().skip(options.from) {
        let call_tool = call["tool"].as_str().unwrap_or_default().to_string();
        let mut arguments = match resolve_refs(call.get("arguments").unwrap_or(&json!({})), &resolved) {
            Ok(a) => a,
            Err(error) => fail!(i, error),
        };
        let mut tool = call_tool.clone();
        if tool == "append_card" {
            let at = arg_str(&arguments, "at");
            let current = zt.request("get_card", json!({ "at": at }))?;
            if reply_error(&current).is_some() {
                fail!(i, format!("cannot read `{at}`"));
            }
            let read = &current["result"]["structuredContent"];
            let body = arg_str(read, "body");
            let text = arg_str(&arguments, "text");
            // D8: the text read is the edit's base, so a write between the read and this edit is
            // refused ("changed since it was opened") instead of being overwritten.
            arguments = json!({ "at": at, "body": format!("{}\n\n{}", body.trim_end(), text.trim()), "base": read["text"] });
            tool = "edit_card".to_string();
        }
        // `src` is for the source log only; zt never sees it.
        let mut src = String::new();
        if let Some(map) = arguments.as_object_mut()
            && let Some(value) = map.remove("src")
        {
            src = match value {
                Value::String(s) => s,
                Value::Null => String::new(),
                other => other.to_string(),
            };
        }
        let reply = zt.request(&tool, arguments)?;
        if let Some(message) = reply_error(&reply) {
            let refusal = refusal_of(&reply);
            let message = typed_message(&message, &refusal);
            fail!(i, message, refusal);
        }
        let structured = &reply["result"]["structuredContent"];
        let address = structured["address"].as_str().map(str::to_string);
        resolved.push(single_call_reference_address(&call_tool, structured).unwrap_or_default().to_string());
        if let Some(address) = &address
            && call_tool.starts_with("create")
        {
            if !options.log.is_empty() {
                log_lines.push(format!("{address}\n"));
            }
            if !options.src_log.is_empty() && !src.is_empty() {
                // When both options name one file, keep its per-Card line order.
                let lines = if options.log == options.src_log { &mut *log_lines } else { &mut *src_log_lines };
                lines.push(format!("{address}\t{src}\n"));
            }
        }
        if !options.moves.is_empty()
            && let Some(moved) = structured["moved"].as_object().filter(|m| !m.is_empty())
        {
            util::append_text(&options.moves, &format!("{}\n", util::compact(&json!({ "i": i, "moved": moved }))))?;
        }
        let write = ["create", "edit", "append", "move", "insert", "delete"].iter().any(|p| call_tool.starts_with(p));
        match address.filter(|_| write) {
            Some(address) => done.push(Done { index: i, line: format!("{i} ok {address}"), value: None }),
            None => {
                let (value, shown) = if structured.is_object() {
                    (Some(structured.clone()), util::compact(structured))
                } else {
                    let text = reply_text(&reply);
                    let value = serde_json::from_str::<Value>(&text).ok();
                    let shown = value.as_ref().map(util::compact).unwrap_or_else(|| text.clone());
                    (value.filter(|_| text.trim_start().starts_with('{')), shown)
                };
                done.push(Done { index: i, line: format!("{i} {shown}"), value });
            }
        }
    }
    Ok((done, None))
}

/// `Invoke-Zt`: runs the calls and returns the answers of the reads (objects
/// only), in order. A failed call is an error `zt: <message>`.
pub fn invoke(zt: &mut Zt, calls: &[Value]) -> Result<Vec<Value>> {
    let (done, failure) = run(zt, calls, &mut Options::new())?;
    if let Some(failure) = failure {
        bail!("zt: {}", one_line(&failure.message));
    }
    Ok(done.into_iter().filter_map(|d| d.value).collect())
}

/// One read call; its answer.
#[allow(dead_code)]
pub fn read(zt: &mut Zt, tool: &str, arguments: Value) -> Result<Value> {
    invoke(zt, &[json!({ "tool": tool, "arguments": arguments })])?
        .into_iter()
        .next()
        .with_context(|| format!("{tool}: no answer"))
}

/// Apply an immutable accepted call list with archive receipts. Retrying starts
/// at the beginning and recovers each original address from its receipt. Each
/// chunk is atomic; the full list is not. The caller still verifies its outputs.
pub(crate) fn invoke_identified(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
) -> Result<Vec<Value>> {
    Ok(execute_identified(zt, calls, prefix, false, false, None, true)?.0)
}

/// Apply an identified call list whose outputs are staged for a later publication step: the
/// register's parts, and the root shell they are filed under, are rewritten by the root call that
/// follows them (D189). Only the receipts are returned; the caller's own fresh read of the staged
/// Cards is the completion evidence. A final output still uses [`invoke_identified`].
pub(crate) fn invoke_identified_staged(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
) -> Result<Vec<Value>> {
    Ok(execute_identified(zt, calls, prefix, false, false, None, false)?.0)
}

/// Apply an immutable accepted call list whose Topic creation was cleared by a concept decision
/// (S07, #100). A committed operation returns its receipt before any new concept decision; an
/// uncommitted `create_topic` takes the archive-shared Topic gate, revalidates the decision and
/// holds the lock until its receipt is known (D146–D153).
pub(crate) fn invoke_identified_gated(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
    concept: &Value,
) -> Result<Vec<Value>> {
    Ok(execute_identified(zt, calls, prefix, false, false, Some(concept), true)?.0)
}

/// Validate a complete accepted sequence against real archive validators. The
/// server simulates normal write chunks, then rolls back before returning.
pub(crate) fn preview_identified(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
) -> Result<Value> {
    let (receipts, draft) = execute_identified(zt, calls, prefix, true, false, None, false)?;
    let draft = draft.context("incomplete identified preview: no draft")?;
    if draft["preview"] != true
        || draft["applied"] != false
        || draft["complete"] != true
        || !draft["archive_revision"].is_u64()
    {
        bail!("incomplete identified preview");
    }
    let mut expected = BTreeMap::new();
    for receipt in &receipts {
        expected.insert(
            receipt["result"]["address"]
                .as_str()
                .context("incomplete preview address")?,
            receipt["result"]["after_fingerprint"]
                .as_str()
                .context("incomplete preview fingerprint")?,
        );
    }
    let cards = draft["cards"]
        .as_array()
        .context("incomplete preview Cards")?;
    if cards.len() != expected.len() {
        bail!("incomplete preview Card count");
    }
    for card in cards {
        let at = card["address"]
            .as_str()
            .context("incomplete preview Card address")?;
        if card["workspace"] != "agent"
            || expected.remove(at) != Some(authored_fingerprint(card).as_str())
        {
            bail!("incomplete preview authored output at {at}");
        }
    }
    Ok(draft)
}

/// Apply an immutable accepted call list cleanly across `<= 64`-item / `<= 1 MiB` `apply_batch`
/// chunks with caller-supplied stable 5-segment `op_key`s (`run/unit/rev/step/item`).
/// The caller resolves replayed Cards whose historical addresses no longer hold their IDs.
pub(crate) fn invoke_identified_keys(
    zt: &mut Zt,
    items: &[(String, Value)],
) -> Result<Vec<Value>> {
    invoke_keyed(zt, items, None)
}

/// Confirm a merge cleanup only when the archive plans to delete exactly its source Card.
pub(crate) fn invoke_identified_single_delete(
    zt: &mut Zt, key: &str, from: &str, into: &str, expected_source_id: Option<&str>,
    expected_target_id: Option<&str>,
) -> Result<Value> {
    let items = [json!({
        "op_key": key, "client_ref": "0", "tool": "delete_card",
        "arguments": {"at": from, "into": into}
    })];
    let raw = zt.request("apply_batch", json!({"preview": true, "items": items}))?;
    let plan = identified_batch_reply(raw, "merge cleanup preview is not JSON")?;
    if plan["complete"] != true {
        bail!("incomplete merge cleanup preview for `{from}`");
    }

    let replay = plan["results"].as_array().filter(|rows| rows.len() == 1)
        .and_then(|rows| rows.first())
        .filter(|row| row["replayed"] == true && row["op_key"].as_str() == Some(key)
            && row["result"].is_object());
    let mut deleted = plan.get("deleted").filter(|value| !value.is_null())
        .unwrap_or(&plan["plan"]["deleted"]);
    // A pure replay has an empty composed plan and retains its original deletion in the receipt.
    if deleted.as_array().is_some_and(Vec::is_empty)
        && let Some(receipt) = replay
    {
        deleted = &receipt["result"]["deleted"];
    }
    if !deleted.as_array().is_some_and(|cards| {
        matches!(cards.as_slice(), [card] if card.as_str().is_some_and(|at| at.eq_ignore_ascii_case(from)))
    }) {
        bail!(
            "merge cleanup preview for `{from}` would delete additional or mismatched Cards: {}",
            util::compact(deleted)
        );
    }

    if replay.is_none() {
        let source = merge_cleanup_id(key, from, "source_id", expected_source_id)?;
        let target = merge_cleanup_id(key, into, "target_id", expected_target_id)?;
        let read = zt.cards(&[from.to_string(), into.to_string()], "text")?;
        check_merge_cleanup_cards(&read.cards, [(from, source), (into, target)])?;
        // Confirm binds to the preview revision, so the identity must be read at that revision.
        if Some(read.archive_revision) != plan["archive_revision"].as_u64() {
            bail!("read_view_changed: merge cleanup identity check");
        }
    }

    let confirm = plan["plan_hash"].as_str().filter(|hash| !hash.is_empty())
        .context("merge cleanup preview has no plan hash")?;
    let raw = zt.request("apply_batch", json!({"items": items, "confirm": confirm}))?;
    let reply = identified_batch_reply(raw, "merge cleanup receipt is not JSON")?;
    let receipt = reply["results"].as_array().filter(|rows| rows.len() == 1)
        .and_then(|rows| rows.first())
        .filter(|row| row["op_key"].as_str() == Some(key) && row["result"].is_object())
        .context("merge cleanup returned no matching operation receipt")?;
    Ok(receipt["result"].clone())
}

fn merge_cleanup_id<'a>(key: &str, at: &str, field: &str, id: Option<&'a str>) -> Result<&'a str> {
    id.filter(|id| !id.is_empty())
        .with_context(|| format!("merge cleanup operation `{key}` is missing its recorded {field} for `{at}`"))
}

fn check_merge_cleanup_cards(cards: &[Value], expected: [(&str, &str); 2]) -> Result<()> {
    for (index, (at, id)) in expected.into_iter().enumerate() {
        if !cards.get(index).is_some_and(|card| card["address"].as_str() == Some(at)
            && card["card_id"].as_str() == Some(id))
        {
            bail!("merge cleanup target `{at}` identity changed");
        }
    }
    Ok(())
}

pub(crate) fn invoke_identified_keys_with_chunk_cb<F>(
    zt: &mut Zt,
    items: &[(String, Value)],
    mut on_chunk: F,
) -> Result<Vec<Value>>
where
    F: FnMut(usize, &[Value]) -> Result<()>,
{
    invoke_keyed(zt, items, Some(&mut on_chunk))
}

fn invoke_keyed(
    zt: &mut Zt,
    items: &[(String, Value)],
    on_chunk: Option<&mut dyn FnMut(usize, &[Value]) -> Result<()>>,
) -> Result<Vec<Value>> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let mut keys = Vec::with_capacity(items.len());
    let mut calls = Vec::with_capacity(items.len());
    for (key, call) in items {
        let segments: Vec<_> = key.split('/').collect();
        if segments.len() != 5
            || segments.iter().any(|s| s.is_empty())
            || segments[2].parse::<u64>().ok().filter(|n| *n > 0).is_none()
        {
            bail!(
                "identified item key `{key}` must be run/unit/positive-plan-revision/step/stable-item"
            );
        }
        keys.push(key.clone());
        calls.push(call.clone());
    }
    Ok(execute_identified_with_keys(
        zt,
        &calls,
        "",
        Some(&keys),
        false,
        false,
        None,
        true,
        on_chunk,
    )?
    .0)
}

fn execute_identified(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
    preview: bool,
    lean: bool,
    concept: Option<&Value>,
    verify: bool,
) -> Result<(Vec<Value>, Option<Value>)> {
    execute_identified_with_keys(zt, calls, prefix, None, preview, lean, concept, verify, None)
}

#[allow(clippy::too_many_arguments)]
fn execute_identified_with_keys(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
    custom_keys: Option<&[String]>,
    preview: bool,
    lean: bool,
    concept: Option<&Value>,
    verify: bool,
    mut on_chunk: Option<&mut dyn FnMut(usize, &[Value]) -> Result<()>>,
) -> Result<(Vec<Value>, Option<Value>)> {
    preflight_call_text(calls)?;
    if let Some(keys) = custom_keys {
        if keys.len() != calls.len() {
            bail!("identified custom_keys length ({}) != calls length ({})", keys.len(), calls.len());
        }
    } else {
        let segments: Vec<_> = prefix.split('/').collect();
        if segments.len() != 4
            || segments.iter().any(|s| s.is_empty())
            || segments[2].parse::<u64>().ok().filter(|n| *n > 0).is_none()
        {
            bail!(
                "OperationPrefix must be run/unit/positive-plan-revision/step, without an attempt component"
            );
        }
    }
    let key_for = |index: usize| -> String {
        match custom_keys {
            Some(keys) => keys[index].clone(),
            None => format!("{prefix}/item-{index:06}"),
        }
    };
    fn arguments(
        value: &Value,
        resolved: &[Option<String>],
        index: usize,
        start: usize,
    ) -> Result<Value> {
        Ok(match value {
            Value::String(text) => {
                let mut error = None;
                let replaced = REF.replace_all(text, |capture: &regex::Captures| {
                    let n = capture[1].parse::<usize>().unwrap_or(usize::MAX);
                    if n >= index {
                        error = Some(format!("call {index}: @@{n} is not an earlier result"));
                        String::new()
                    } else if n < start {
                        match resolved.get(n).and_then(Option::as_ref) {
                            Some(address) => address.clone(),
                            None => {
                                error =
                                    Some(format!("call {index}: @@{n} has no committed address"));
                                String::new()
                            }
                        }
                    } else {
                        format!("@@{n}")
                    }
                });
                if let Some(error) = error {
                    bail!(error);
                }
                json!(replaced.into_owned())
            }
            Value::Array(values) => Value::Array(
                values
                    .iter()
                    .map(|v| arguments(v, resolved, index, start))
                    .collect::<Result<_>>()?,
            ),
            Value::Object(values) => Value::Object(
                values
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), arguments(v, resolved, index, start)?)))
                    .collect::<Result<_>>()?,
            ),
            other => other.clone(),
        })
    }
    fn authored_bytes(arguments: &Value) -> usize {
        ["title", "body", "text", "bibtex", "base"]
            .iter()
            .map(|key| arguments[key].as_str().map(str::len).unwrap_or(0))
            .sum::<usize>()
            + arguments["owned_paragraph"]["text"]
                .as_str()
                .map(str::len)
                .unwrap_or(0)
    }
    if preview && (calls.is_empty() || calls.len() > 1024) {
        bail!("identified preview requires 1 through 1024 operations");
    }
    // Reject unsupported operations, forward dependencies and oversized single
    // items before committing any chunk. No placeholder makes a target exist.
    for (index, call) in calls.iter().enumerate() {
        let tool = call["tool"].as_str().unwrap_or_default();
        if !matches!(tool, "create_topic" | "create_literature" | "create_successor" | "edit_card")
            && !TREE_TOOLS.contains(&tool)
        {
            bail!("identified call {index}: unsupported write tool");
        }
        if !call["arguments"].is_object() {
            bail!("identified call {index}: arguments must be an object");
        }
        arguments(&call["arguments"], &[], index, 0)?;
        if call["tool"] == "edit_card" {
            // The batch validates Card identity and automatic Term heads against its write view.
            // Keep both guards in the forwarded arguments.
            let args = &call["arguments"];
            if args.get("base").is_some() {
                bail!(
                    "identified call {index}: use an authored base_fingerprint/base_receipt; raw base belongs to single edit_card"
                );
            }
            let earlier = args["at"]
                .as_str()
                .and_then(|at| at.strip_prefix("@@"))
                .and_then(|n| n.parse::<usize>().ok())
                .is_some_and(|n| n < index);
            if args.get("base_fingerprint").is_none()
                && args.get("base_receipt").is_none()
                && !earlier
            {
                bail!(
                    "identified call {index}: edit requires an authored base or an earlier accepted result reference"
                );
            }
        }
        if authored_bytes(&call["arguments"]) > 1024 * 1024 {
            bail!("identified call {index}: exceeds 1048576 authored bytes");
        }
    }
    // D6 (#226): the server checks an allow list chunk by chunk, and one chunk is atomic. A list
    // that needs more than one chunk is scanned first with a lean preview (no bodies come back), so
    // a call outside the list still writes nothing at all.
    let total: usize = calls.iter().map(|call| authored_bytes(&call["arguments"])).sum();
    if !preview && zt.declares("--allow") && (calls.len() > 64 || total > 1024 * 1024) {
        execute_identified(zt, calls, prefix, true, true, None, false)?;
    }
    let mut resolved = Vec::new();
    let mut done = Vec::new();
    let mut draft = None;
    while done.len() < calls.len() {
        let start = done.len();
        let mut items = Vec::new();
        let mut bytes = 0;
        for index in start..if preview {
            calls.len()
        } else {
            calls.len().min(start + 64)
        } {
            let mut args = arguments(&calls[index]["arguments"], &resolved, index, start)?;
            if calls[index]["tool"] == "edit_card"
                && args.get("base_fingerprint").is_none()
                && args.get("base_receipt").is_none()
            {
                let n = calls[index]["arguments"]["at"]
                    .as_str()
                    .and_then(|at| at.strip_prefix("@@"))
                    .and_then(|n| n.parse::<usize>().ok())
                    .context("identified edit missing an earlier base reference")?;
                args["base_receipt"] = json!(key_for(n));
            }
            let size = authored_bytes(&args);
            if !preview && bytes + size > 1024 * 1024 {
                if items.is_empty() {
                    bail!("identified call {index}: resolved input exceeds 1048576 authored bytes");
                }
                break;
            }
            bytes += size;
            items.push(json!({"op_key":key_for(index),"client_ref":index.to_string(),"tool":calls[index]["tool"],"arguments":args}));
        }
        let count = items.len();
        // S07 (#100): a Topic creation in this chunk needs the concept gate. A committed operation
        // is replayed by that same call, so its receipt comes back before any new decision; an
        // uncommitted one takes the archive-shared lock, revalidates the decision and holds the lock
        // until its receipt is known.
        let mut concept_lock: Option<crate::gate::Held> = None;
        if !preview
            && let Some(decision) = concept
        {
            for (offset, item) in items.iter().enumerate() {
                if item["tool"] != "create_topic" {
                    continue;
                }
                let peek = zt.call(
                    "apply_batch",
                    json!({"preview":true,"preview_items":[item.clone()]}),
                )?;
                let replayed = peek["results"]
                    .as_array()
                    .and_then(|results| results.first())
                    .is_some_and(|result| result["replayed"] == json!(true));
                if replayed {
                    continue;
                }
                if concept_lock.is_none() {
                    concept_lock = Some(crate::gate::acquire(zt, decision)?);
                }
                let expected = decision["proposed"]["title"].as_str().unwrap_or_default();
                let wanted = item["arguments"]["title"].as_str().unwrap_or_default();
                if title_key(expected) != title_key(wanted) {
                    bail!(
                        "identified call {} creates Topic `{wanted}`, which the concept decision did not clear (`{expected}`)",
                        start + offset
                    );
                }
            }
        }
        // Only tree tools need a plan hash. A Side successor filed before a sibling is an ordinary
        // create request, and its receipt carries any shifted addresses.
        let requires_confirmation = items
            .iter()
            .any(|item| item["tool"].as_str().is_some_and(|tool| TREE_TOOLS.contains(&tool)));
        let request = if preview {
            if requires_confirmation {
                json!({"preview":true,"lean":lean,"items":items})
            } else if lean {
                json!({"preview":true,"lean":true,"preview_items":items})
            } else {
                json!({"preview":true,"preview_items":items})
            }
        } else if requires_confirmation {
            let planned = zt.request("apply_batch", json!({"preview":true,"items":items}))?;
            let plan = identified_batch_reply(planned, "apply_batch preview is not JSON")?;
            if plan["complete"] != true {
                bail!("zt: identified chunk starting at call {start} has refused or blocked items: {}", util::compact(&plan["refusals"]));
            }
            json!({"items":items,"confirm":plan["plan_hash"]})
        } else {
            json!({"items":items})
        };
        let commit_start = (!preview).then_some(start);
        let raw = zt.request("apply_batch", request).with_context(|| match commit_start {
            Some(start) => recovery_message(start),
            None => format!("identified preview starting at call {start}"),
        })?;
        drop(concept_lock);
        let reply = identified_batch_reply_at(raw, "incomplete identified batch: the answer is not JSON", commit_start)?;
        let incomplete = |reason| match commit_start {
            Some(start) => format!("{}: {reason}", recovery_message(start)),
            None => reason,
        };
        let results = reply["results"]
            .as_array()
            .with_context(|| incomplete("incomplete identified batch: missing results".to_string()))?;
        if results.len() != count {
            bail!(
                "{}", incomplete(format!("incomplete identified batch: {} of {count} results", results.len()))
            );
        }
        for (offset, result) in results.iter().enumerate() {
            let index = start + offset;
            if result["client_ref"].as_str() != Some(index.to_string().as_str())
                || result["op_key"].as_str() != Some(key_for(index).as_str())
                || !result["replayed"].is_boolean()
            {
                bail!(
                    "{}", incomplete(format!("incomplete identified batch: result identity/order mismatch at call {index}"))
                );
            }
            let outcome = &result["result"];
            outcome["address"]
                .as_str()
                .filter(|s| !s.is_empty())
                .with_context(|| incomplete("incomplete identified batch: no allocated address".to_string()))?;
            // Follow the address changes in receipt order, including replays, so later chunks
            // resolve @@ references to the same Cards. Side placements also return a moved map.
            let moved = outcome["moved"].as_object().filter(|map| !map.is_empty());
            let deleted = outcome["deleted"].as_array().filter(|list| !list.is_empty());
            if moved.is_some() || deleted.is_some() {
                for bound in &mut resolved {
                    let Some(at) = bound else { continue };
                    if deleted.is_some_and(|list| {
                        list.iter().any(|item| item.as_str() == Some(at.as_str()))
                    }) {
                        *bound = None;
                    } else if let Some(to) = moved
                        .and_then(|map| map.get(at.as_str()))
                        .and_then(Value::as_str)
                    {
                        *at = to.to_string();
                    }
                }
            }
            let tool = calls[index]["tool"].as_str().unwrap_or_default();
            resolved.push(reference_address(tool, outcome).map(str::to_string));
            done.push(result.clone());
        }
        if !preview && let Some(cb) = on_chunk.as_deref_mut() {
            cb(start, results)?;
        }
        if preview {
            draft = Some(reply);
        }
    }
    if !preview && verify {
        verify_identified(zt, &done, custom_keys.is_some() && on_chunk.is_none())?;
    }
    Ok((done, draft))
}

/// Validate the real transaction draft, then run only the Link paragraph rules.
/// No preview result is a receipt or a guarantee that a later base still matches.
fn precheck_identified(
    zt: &mut Zt,
    calls: &[Value],
    prefix: &str,
) -> Result<Vec<String>> {
    let bytes: usize = calls
        .iter()
        .map(|c| {
            ["title", "body", "text", "bibtex", "base"]
                .iter()
                .map(|k| c["arguments"][k].as_str().map(str::len).unwrap_or(0))
                .sum::<usize>()
                + c["arguments"]["owned_paragraph"]["text"]
                    .as_str()
                    .map(str::len)
                    .unwrap_or(0)
        })
        .sum();
    if calls.is_empty()
        || calls.len() > 64
        || bytes > 1024 * 1024
        || calls
            .iter()
            .any(|c| c["tool"] != "edit_card" || !c["arguments"]["owned_paragraph"].is_object())
    {
        bail!(
            "CheckOnly requires 1 through 64 receipt-owned paragraph edits within one 1048576-byte batch; check each accepted Link draft separately"
        );
    }
    let (receipts, draft) = execute_identified(zt, calls, prefix, true, false, None, false)?;
    let draft = draft.context("incomplete Link draft: no preview")?;
    if draft["preview"] != true || draft["applied"] != false || draft["complete"] != true {
        bail!("incomplete Link draft: explicit complete, unapplied preview required");
    }
    let revision = draft["archive_revision"]
        .as_u64()
        .context("incomplete Link draft: missing revision")?;
    let mut expected = BTreeMap::new();
    for receipt in &receipts {
        expected.insert(
            receipt["result"]["address"]
                .as_str()
                .context("incomplete Link draft address")?,
            receipt["result"]["after_fingerprint"]
                .as_str()
                .context("incomplete Link draft fingerprint")?,
        );
    }
    let cards = draft["cards"]
        .as_array()
        .context("incomplete Link draft: missing Cards")?;
    if cards.len() != expected.len() {
        bail!("incomplete Link draft: wrong Card count");
    }
    for card in cards {
        let address = card["address"]
            .as_str()
            .context("incomplete Link draft Card address")?;
        if card["workspace"] != "agent"
            || expected.remove(address) != Some(authored_fingerprint(card).as_str())
        {
            bail!("incomplete Link draft: authored output mismatch at `{address}`");
        }
    }
    if !expected.is_empty() {
        bail!("incomplete Link draft: {} accepted outputs were not previewed", expected.len());
    }
    let paragraphs = draft["paragraphs"]
        .as_array()
        .context("incomplete Link draft: missing paragraphs")?;
    if paragraphs.len() != receipts.len() {
        bail!("incomplete Link draft: wrong paragraph count");
    }
    let mut entries = Vec::new();
    for (paragraph, receipt) in paragraphs.iter().zip(&receipts) {
        let address = receipt["result"]["address"].as_str().unwrap();
        if paragraph["address"] != address
            || paragraph["body"] != receipt["result"]["owned_paragraph"]["text"]
            || !paragraph["body"].is_string()
            || ["links", "kinds"].iter().any(|key| {
                paragraph[key]
                    .as_array()
                    .is_none_or(|values| values.iter().any(|v| !v.is_string()))
            })
        {
            bail!("incomplete Link draft: paragraph identity or Link facts mismatch");
        }
        let title = cards
            .iter()
            .find(|card| card["address"] == address)
            .and_then(|card| card["title"].as_str())
            .context("incomplete Link draft: missing Card title")?;
        entries.push(json!({"address":address,"title":title,"body":paragraph["body"],"links":paragraph["links"],"kinds":paragraph["kinds"],"category":"idea"}));
    }
    // The preview is one transaction's own projection, so its completeness and fingerprints
    // above are the whole check. A later empty read would refuse a preview merely because
    // another client committed unrelated work; the draft names its own revision instead.
    let mut file = tempfile::NamedTempFile::new()?;
    serde_json::to_writer(&mut file, &entries)?;
    std::io::Write::flush(&mut file)?;
    let check = crate::check::Check {
        json: file.path().to_string_lossy().into_owned(),
        ..Default::default()
    };
    let checked = zt_check::check::run_lines(&check.args(), None)
        .context("Link draft checker did not run")?;
    if !checked.iter().any(|line| {
        line.strip_prefix("faults: ")
            .is_some_and(|count| count.parse::<usize>().is_ok())
    }) {
        bail!("Link draft checker did not report completeness");
    }
    let mut faults: Vec<_> = checked
        .into_iter()
        .filter(|line| {
            line.split_whitespace().nth(1).is_some_and(|rule| {
                ["L1", "L2", "R2", "R3", "R4", "R5", "R7", "R9", "R18", "R19"].contains(&rule)
            })
        })
        .collect();
    // The published `(advisory)` tag is the one advisory decision (S06, R0187): a
    // caller counts blockers, never every printed line.
    let count = faults
        .iter()
        .filter(|line| !line.contains("(advisory)"))
        .count();
    faults.insert(0, format!("preview: not_applied revision={revision}"));
    faults.push(format!("faults: {count}"));
    Ok(faults)
}
/// A receipt proves a historical commit. Completion additionally needs current
/// authored outputs to match the final accepted write for each address, seen in one
/// coherent read. Another client's commit is not this unit's fault: the archive
/// revision moves for unrelated work, so only the unit's own outputs are compared.
fn verify_identified(zt: &mut Zt, receipts: &[Value], allow_relocated_replays: bool) -> Result<()> {
    let mut expected = BTreeMap::new();
    for receipt in receipts {
        let result = &receipt["result"];
        let moved = result["moved"].as_object();
        if moved.is_some() && result.get("after_fingerprint").is_none() {
            // Tree operations can rewrite earlier outputs and carry no authored fingerprint.
            expected.clear();
            continue;
        }
        if let Some(moved) = moved.filter(|map| !map.is_empty()) {
            if result["rewritten_links"].as_u64() == Some(0) {
                expected = expected
                    .into_iter()
                    .map(|(at, fingerprint)| {
                        let address = moved.get(&at).and_then(Value::as_str).map(str::to_owned);
                        (address.unwrap_or(at), fingerprint)
                    })
                    .collect();
            } else {
                // A Side placement can also rewrite Links of earlier outputs.
                expected.clear();
            }
        }
        expected.insert(
            result["address"]
                .as_str()
                .context("receipt missing address")?
                .to_string(),
            (
                result["after_fingerprint"]
                    .as_str()
                    .context("receipt missing authored fingerprint")?
                    .to_string(),
                result["card_id"].as_str().filter(|id| {
                    allow_relocated_replays && receipt["replayed"] == true && !id.is_empty()
                }),
            ),
        );
    }
    if expected.is_empty() {
        return Ok(());
    }
    let addresses = expected.keys().cloned().collect::<Vec<_>>();
    if expected.values().all(|(_, id)| id.is_none()) {
        let read = zt.cards(&addresses, "text")?;
        let fingerprints = expected.into_iter().map(|(at, (hash, _))| (at, hash)).collect();
        return verified_outputs(&fingerprints, &read.cards);
    }

    // A renumber may vacate the historical address or put a different Card there.
    // Keep the original receipt intact so the caller can resolve that Card by ID.
    let read = zt.cards_optional(&addresses, "text")?;
    let mut fingerprints = BTreeMap::new();
    let mut cards = Vec::new();
    for (at, card) in read.resolved {
        let (hash, id) = expected.remove(&at).context("unexpected identified output address")?;
        if id.is_some_and(|id| card["card_id"].as_str() != Some(id) || card["address"] != at) {
            continue;
        }
        fingerprints.insert(at, hash);
        cards.push(card);
    }
    for (at, (hash, id)) in expected {
        if id.is_none() {
            fingerprints.insert(at, hash);
        }
    }
    verified_outputs(&fingerprints, &cards)
}

/// Every accepted output must be present, in the agent Workspace, with exactly its
/// accepted authored fingerprint. The count check makes a deleted output a refusal
/// instead of a silently skipped one, so a separate whole-archive revision refresh is
/// unnecessary — and would wrongly refuse a unit whose neighbour committed meanwhile.
fn verified_outputs(expected: &BTreeMap<String, String>, cards: &[Value]) -> Result<()> {
    if cards.len() != expected.len() {
        bail!(
            "incomplete identified output verification: {} of {} accepted outputs were returned",
            cards.len(),
            expected.len()
        );
    }
    let mut remaining = expected.clone();
    for card in cards {
        let address = card["address"]
            .as_str()
            .context("incomplete identified output address")?;
        let fingerprint = authored_fingerprint(card);
        if card["workspace"] != "agent" || remaining.remove(address).as_deref() != Some(&fingerprint)
        {
            bail!(
                "identified output changed: `{address}` no longer matches its accepted receipt; keep the current Card and use a newly accepted plan revision for a correction"
            );
        }
    }
    if !remaining.is_empty() {
        bail!(
            "incomplete identified output verification: {} accepted outputs were not returned",
            remaining.len()
        );
    }
    Ok(())
}

/// The archive receipt projection uses standard JSON and excludes generated text. A nonempty term
/// name joins it in the same field convention the service uses; a Card without one keeps exactly
/// its old projection, so retained receipts stay comparable (S07-AC06, R0245).
pub(crate) fn authored_fingerprint(card: &Value) -> String {
    let model = card["type"] == "model";
    let hub = card["type"] == "hub";
    let mut authored = json!({"title":card["title"],"body":card["body"],"bibtex":card["bibtex"],"type":card["type"],"facet":card["facet"],"emphasis":card["emphasis"],"level":if model{card["level"].clone()}else{Value::Null},"hub_level":if hub{card["level"].clone()}else{Value::Null},"form":card["form"]});
    if let Some(term) = card["term"].as_str().filter(|term| !term.is_empty()) {
        authored["term"] = json!(term);
    }
    crate::canon::sha256_hex(crate::canon::canonical(&authored).to_string().as_bytes())
}

fn identified_success_line(index: usize, receipt: &Value, compact: bool) -> String {
    let result = &receipt["result"];
    let address = result["address"].as_str().expect("validated receipt address");
    let mut line = format!("{index} ok {address}");
    if !compact {
        return line;
    }
    if let Some(fingerprint) = result["after_fingerprint"].as_str() {
        line += &format!(" after_fingerprint={fingerprint}");
    }
    if let Some(revision) = result["archive_revision"].as_u64() {
        line += &format!(" revision={revision}");
    }
    // The service only commits a checked result if it has no blocking diagnostics.
    // Accepted warnings include legacy diagnostics, which are advisory too.
    if result["check"]["complete"] == true && let Some(warnings) = result["warnings"].as_array() {
        line += &format!(" blocking=0 advisory={}", warnings.len());
    }
    line
}

/// `zt-digest call` (the Literature scope) and `zt-digest open-call` (the open scope).
pub fn cli(argv: &[String], open: bool) -> Result<i32> {
    if argv.iter().any(|arg| arg == "--help" || arg == "-h" || arg.eq_ignore_ascii_case("-Help")) {
        let command = if open { "open-call" } else { "call" };
        util::print_lines(&[
            format!("Usage: zt-digest {command} <file|-> [-Allow <file>]"),
            format!("       zt-digest {command} -Tool <name> [-Json <object>] [-Allow <file>]"),
            "Pass a JSON call object or an array of calls. Use - to read from stdin.".into(),
            r#"[{"tool":"get_card","arguments":{"at":"<address>"}}]"#.into(),
            "Read with get_card, get_cards, or get_model. Write with edit_card. Use -Allow to scope writes.".into(),
        ])?;
        return Ok(0);
    }
    let a = Args::parse(
        argv,
        &["File", "From", "Addresses", "Log", "Allow", "Beneath", "Moves", "SrcLog", "Tool", "Json", "OperationPrefix", "ConceptGate"],
        &["CheckOnly", "Open"],
    )?;
    if a.flag("Open") {
        // D10: the open scope is a command of its own, so a job cannot widen its scope by a switch.
        bail!(if open {
            "open-call is already the open scope; drop -Open"
        } else {
            "the helper has no -Open switch; hand work on Topic trees runs `zt-digest open-call` with the same arguments"
        });
    }
    let declared = scope_lists(&a.str("Allow"), &a.str("Beneath"))?;
    let calls: Vec<Value> = if a.has("Tool") {
        let arguments: Value = serde_json::from_str(&a.str_or("Json", "{}")).context("-Json is not JSON")?;
        vec![json!({ "tool": a.str("Tool"), "arguments": arguments })]
    } else {
        let file = if a.has("File") { a.str("File") } else { a.positional.first().cloned().context("give a file, or - for stdin")? };
        let source = if file == "-" {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
            text.strip_prefix('\u{FEFF}').map(str::to_string).unwrap_or(text)
        } else {
            util::read_text(&file)?
        };
        match serde_json::from_str::<Value>(&source).context("the calls are not JSON")? {
            Value::Array(list) => list,
            one => vec![one],
        }
    };
    preflight_call_schema(&calls)?;
    if a.flag("CheckOnly") && !a.has("OperationPrefix") {
        bail!("CheckOnly requires OperationPrefix and a receipt-owned Link draft");
    }
    if a.has("OperationPrefix") {
        if ["From","Addresses","Log","Moves","SrcLog"].iter().any(|name|a.has(name)) {
            bail!("OperationPrefix replays accepted writes from the beginning and cannot combine with legacy resume, logs or moves");
        }
        let mut zt=crate::zt::start_with(&declared)?;
        if a.flag("CheckOnly") {
            let lines=precheck_identified(&mut zt,&calls,&a.required("OperationPrefix")?)?;
            let code=if lines.last().is_some_and(|line|line=="faults: 0") {0}else{1};
            util::print_lines(&lines)?;
            return Ok(code);
        }
        // S07 (#100): a concept decision may accompany an identified Topic creation. It is the one
        // combination the legacy Topic gate options cannot express, so it is permitted here and
        // nowhere else; the decision file is checked against the live concept inputs at the write.
        let results = if a.has("ConceptGate") {
            let concept = crate::canon::read_json(&a.required("ConceptGate")?)?;
            crate::gate::check_decision(&concept)?;
            invoke_identified_gated(&mut zt,&calls,&a.required("OperationPrefix")?,&concept)?
        } else {
            invoke_identified(&mut zt,&calls,&a.required("OperationPrefix")?)?
        };
        // Open-call qualification consumers parse the entire address-only line.
        let lines: Vec<_> = results.iter().enumerate().map(|(index, result)| identified_success_line(index, result, !open)).collect();
        util::print_lines(&lines)?;
        return Ok(0);
    }
    if a.has("ConceptGate") {
        bail!("ConceptGate requires OperationPrefix and a receipt-owned Topic creation");
    }
    let mut options = Options::new();
    options.from = a.int_or("From", 0)?.max(0) as usize;
    options.addresses = a.str("Addresses").split(',').map(|s| s.trim().to_string()).collect();
    options.log = a.str("Log");
    options.moves = a.str("Moves");
    options.src_log = a.str("SrcLog");
    let mut zt = crate::zt::start_with(&declared)?;
    let (done, failure) = run(&mut zt, &calls, &mut options)?;
    let mut lines: Vec<String> = done.into_iter().map(|d| d.line).collect();
    let code = match &failure {
        Some(failure) => {
            lines.extend(failure.lines());
            1
        }
        None => 0,
    };
    util::print_lines(&lines)?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    #[test]
    fn identified_receipt_keeps_success_prefix_and_distinguishes_missing_check_data() {
        let receipt = json!({"result": {"address": "K/1|a", "after_fingerprint": "abc", "archive_revision": 17,
            "check": {"complete": true}, "warnings": [{"legacy": true}, {"legacy": false}]}});
        assert_eq!(identified_success_line(3, &receipt, true),
            "3 ok K/1|a after_fingerprint=abc revision=17 blocking=0 advisory=2");
        assert_eq!(identified_success_line(3, &receipt, false), "3 ok K/1|a");
        let clean = json!({"result": {"address": "K/1|a", "check": {"complete": true}, "warnings": []}});
        assert_eq!(identified_success_line(0, &clean, true), "0 ok K/1|a blocking=0 advisory=0");
        let no_check = json!({"result": {"address": "K/1|a"}});
        assert_eq!(identified_success_line(0, &no_check, true), "0 ok K/1|a");
    }

    #[test]
    fn identified_refusals_keep_typed_errors_and_only_name_known_failed_operations() {
        for code in ["card_locked", "card_check"] {
            let refusal = json!({"error": code, "message": "refused",
                "item": {"index": 2, "tool": "edit_card", "op_key": "run/u/1/fix/66"}});
            let reply = json!({"result": {"isError": true, "structuredContent": refusal}});
            let error = identified_batch_reply_at(reply, "invalid reply", Some(64)).unwrap_err();
            let display = format!("{error:#}");
            assert!(display.contains(code) && display.contains("\"failed_op\":66"), "{display}");
            if code == "card_locked" {
                let stopped = crate::lockcheck::stopped_refusal(&error).unwrap();
                assert_eq!(stopped["error"], code);
                assert_eq!(stopped["item"], refusal["item"]);
            }
        }
        let reply = json!({"result": {"isError": true, "structuredContent": {"error": "card_check", "message": "refused"}}});
        let unidentified = identified_batch_reply_at(reply, "invalid reply", Some(0)).unwrap_err().to_string();
        assert!(unidentified.contains("card_check") && !unidentified.contains("failed_op"));
        let lost = identified_batch_reply_at(json!({"error": {"message": "connection closed"}}),
            "invalid reply", Some(64)).unwrap_err();
        let display = format!("{lost:#}");
        assert!(display.contains("commit status unknown") && display.contains("OperationPrefix"));
        assert!(!display.contains("failed_op"), "{display}");
    }
    use super::*;

    #[test]
    fn call_help_flags_print_the_canonical_json_schema() {
        let mut failures = Vec::new();
        for flag in ["--help", "-h", "-Help"] {
            let capture = util::begin_capture(util::DEFAULT_CAPTURE_CAP);
            let outcome = cli(&[flag.into()], false);
            let output = capture.finish();
            if !matches!(&outcome, Ok(0))
                || !output.stdout.to_ascii_lowercase().contains("usage")
                || !output.stdout.contains(r#""tool""#)
                || !output.stdout.contains(r#""arguments""#)
            {
                failures.push(format!("{flag}: returned {outcome:?}, output {output:?}"));
            }
        }
        assert!(
            failures.is_empty(),
            "expected help with the call schema:\n{}",
            failures.join("\n")
        );
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn run_and_invoke_keep_compact_structured_reads_and_legacy_text_reads() {
        with_preflight_test_mcp("calls::tests::run_and_invoke_keep_compact_structured_reads_and_legacy_text_reads", |_| {
            let mut zt = crate::zt::start().unwrap();
            assert!(zt.supports_compact_results());
            let calls = [
                json!({"tool":"list_workspaces"}),
                json!({"tool":"get_card","arguments":{"at":"K/2"}}),
            ];
            let expected = [json!({"workspaces":["human","agent"]}), json!({"address":"K/2"})];
            let (done, failure) = run(&mut zt, &calls, &mut Options::new()).unwrap();
            assert!(failure.is_none());
            assert_eq!(done.len(), expected.len());
            for (i, (entry, value)) in done.iter().zip(&expected).enumerate() {
                assert_eq!(entry.value.as_ref(), Some(value));
                assert_eq!(entry.line, format!("{i} {}", util::compact(value)));
            }
            assert_eq!(invoke(&mut zt, &calls).unwrap(), expected);
        });
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn decoded_call_preflight_rejects_corruption_before_any_edit() {
        with_preflight_test_mcp(
            "calls::tests::decoded_call_preflight_rejects_corruption_before_any_edit",
            check_decoded_write_batches,
        );
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn call_batch_preflight_rejects_malformed_calls_before_any_edit() {
        with_preflight_test_mcp(
            "calls::tests::call_batch_preflight_rejects_malformed_calls_before_any_edit",
            check_call_batch_schema,
        );
    }

    #[cfg(any(unix, windows))]
    fn with_preflight_test_mcp(test: &str, check_batches: fn(&std::path::Path)) {
        const ROOT: &str = "ZT_DIGEST_PREFLIGHT_TEST_ROOT";
        if let Some(root) = std::env::var_os(ROOT) {
            let root = std::path::PathBuf::from(root);
            if std::env::var_os("ZT_DIGEST_PREFLIGHT_TEST_MCP").is_some() {
                record_preflight_test_edits(&root.join("edits.jsonl"));
            } else {
                check_batches(&root);
            }
            return;
        }

        let root = tempfile::tempdir().unwrap();
        let exe = std::env::current_exe().unwrap();
        #[cfg(windows)]
        let (name, script) = ("preflight-mcp.cmd", format!(
            "@echo off\r\nset \"ZT_DIGEST_PREFLIGHT_TEST_MCP=1\"\r\n\"%ZT_DIGEST_PREFLIGHT_TEST_EXE%\" --exact {test} --nocapture\r\n"
        ));
        #[cfg(unix)]
        let (name, script) = ("preflight-mcp", format!(
            "#!/bin/sh\nexport ZT_DIGEST_PREFLIGHT_TEST_MCP=1\nexec \"$ZT_DIGEST_PREFLIGHT_TEST_EXE\" --exact {test} --nocapture\n"
        ));
        let shim = root.path().join(name);
        std::fs::write(&shim, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o700)).unwrap();
        }

        // Set the MCP executable only in the subprocess. The rest of the test suite keeps its own environment.
        let output = std::process::Command::new(&exe)
            .args(["--exact", test, "--nocapture"])
            .env(ROOT, root.path())
            .env("ZT_DIGEST_PREFLIGHT_TEST_EXE", &exe)
            .env_remove("ZT_DIGEST_PREFLIGHT_TEST_MCP")
            .env("ZT_CHECK_ZT", shim)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[cfg(any(unix, windows))]
    fn run_preflight_batch(
        root: &std::path::Path,
        batch: &str,
    ) -> (Result<i32>, util::CapturedOutput, Vec<Value>) {
        let file = root.join("calls.json");
        let log = root.join("edits.jsonl");
        let argv = ["-File".to_string(), file.to_str().unwrap().to_string()];
        std::fs::write(&log, "").unwrap();
        std::fs::write(&file, batch).unwrap();
        let capture = util::begin_capture(util::DEFAULT_CAPTURE_CAP);
        let outcome = cli(&argv, false);
        let output = capture.finish();
        let edits = std::fs::read_to_string(&log).unwrap();
        let edits = edits.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (outcome, output, edits)
    }

    #[cfg(any(unix, windows))]
    fn check_decoded_write_batches(root: &std::path::Path) {
        let first = r#"{"at":"K/1","body":"First edit."}"#;
        let run_batch = |second: &str| {
            let batch = format!(
                "[\n\t{{\"tool\":\"edit_card\",\"arguments\":{first}}},\n\t{{\"tool\":\"edit_card\",\"arguments\":{second}}}\n]\n"
            );
            let (outcome, _, edits) = run_preflight_batch(root, &batch);
            (outcome, edits)
        };

        let clean = r#"{"at":"K/2","body":"\tIndented Markdown\n\n$$\\text{case}=\\beta+\\frac{1}{2}\\tag{1}$$"}"#;
        let (outcome, edits) = run_batch(clean);
        assert!(matches!(&outcome, Ok(0)), "clean batch returned {outcome:?}");
        let expected: Vec<Value> = [first, clean].iter().map(|args| serde_json::from_str(args).unwrap()).collect();
        assert_eq!(edits, expected);

        let mut failures = Vec::new();
        for bad in [
            r#"{"at":"K/2","body":"$\beta$"}"#,
            r#"{"at":"K/2","body":"$\frac{1}{2}$"}"#,
            r#"{"at":"K/2","title":"Broken\btitle"}"#,
            r#"{"at":"K/2","owned_paragraph":{"text":"Broken\fparagraph"}}"#,
            r#"{"at":"K/2","body":"$\text{case}$"}"#,
            r#"{"at":"K/2","body":"$$x=1\tag{1}$$"}"#,
            r#"{"at":"K/2","body":"$\theta=1$"}"#,
            r#"{"at":"K/2","body":"$a\times b$"}"#,
            r#"{"at":"K/2","body":"$\tilde{x}$"}"#,
            r#"{"at":"K/2","body":"$x\to y$"}"#,
            r#"{"at":"K/2","body":"$x^\top$"}"#,
            r#"{"at":"K/2","body":"$\tau=1$"}"#,
            r#"{"at":"K/2","body":"$\triangle ABC$"}"#,
        ] {
            let (outcome, edits) = run_batch(bad);
            if matches!(&outcome, Ok(0)) || !edits.is_empty() {
                failures.push(format!("{bad}: returned {outcome:?}, committed {edits:?}"));
            }
        }
        assert!(failures.is_empty(), "corrupt batches reached the archive:\n{}", failures.join("\n"));
    }

    #[cfg(any(unix, windows))]
    fn check_call_batch_schema(root: &std::path::Path) {
        let valid = json!([
            {"tool": "list_workspaces"},
            {"tool": "list_workspaces", "arguments": {}},
            {"tool": "append_card", "arguments": {"at": "K/1", "text": "Appended paragraph."}}
        ]);
        let (outcome, output, edits) = run_preflight_batch(root, &valid.to_string());
        assert!(matches!(&outcome, Ok(0)), "valid batch returned {outcome:?}: {output:?}");
        assert_eq!(edits, [json!({
            "at": "K/1", "base": "# Test card\n\nOriginal paragraph.",
            "body": "Original paragraph.\n\nAppended paragraph."
        })]);

        let first = json!({"tool": "edit_card", "arguments": {"at": "K/1", "body": "First edit."}});
        let cases: [(&str, Value, &[&str]); 7] = [
            (
                "args key",
                json!({"tool": "edit_card", "args": {"at": "K/2"}}),
                &["arguments", "1"],
            ),
            (
                "top-level payload",
                json!({"tool": "edit_card", "at": "K/2", "body": "x"}),
                &["arguments"],
            ),
            (
                "read alias",
                json!({"tool": "read_card", "arguments": {"at": "K/2"}}),
                &["read_card", "get_card"],
            ),
            (
                "write alias",
                json!({"tool": "update_card", "arguments": {"at": "K/2", "body": "x"}}),
                &["update_card", "edit_card"],
            ),
            (
                "array arguments",
                json!({"tool": "edit_card", "arguments": []}),
                &["arguments"],
            ),
            (
                "string arguments",
                json!({"tool": "edit_card", "arguments": "x"}),
                &["arguments"],
            ),
            (
                "null arguments",
                json!({"tool": "get_card", "arguments": null}),
                &["1", "arguments", "JSON", "object"],
            ),
        ];
        let mut failures = Vec::new();
        for (case, second, expected) in cases {
            let batch = json!([&first, second]).to_string();
            let (outcome, output, edits) = run_preflight_batch(root, &batch);
            let diagnostic = match &outcome {
                Ok(_) => format!("{}\n{}", output.stdout, output.stderr),
                Err(error) => format!("{error:#}\n{}\n{}", output.stdout, output.stderr),
            };
            let missing = expected.iter().any(|word| {
                !diagnostic
                    .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                    .any(|part| part == *word)
            });
            if matches!(&outcome, Ok(0)) || !edits.is_empty() || missing {
                failures.push(format!(
                    "{case}: expected a refusal mentioning {expected:?} before any edit, returned {outcome:?}, edits {edits:?}, diagnostic {diagnostic:?}"
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "batch schema preflight failed:\n{}",
            failures.join("\n")
        );
    }

    #[cfg(any(unix, windows))]
    fn record_preflight_test_edits(log: &std::path::Path) {
        use std::io::{self, BufRead, Write};
        let mut edits = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
        let mut stdout = io::stdout().lock();
        writeln!(stdout).unwrap();
        for line in io::stdin().lock().lines() {
            let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let Some(id) = request.get("id") else { continue };
            let result = match request["method"].as_str() {
                Some("initialize") => json!({
                    "serverInfo": {"version": "test"},
                    "capabilities": {"experimental": {"ztCompactResults": {"version": 1}}}
                }),
                Some("tools/call") => {
                    let tool = request["params"]["name"].as_str().unwrap();
                    let arguments = &request["params"]["arguments"];
                    match tool {
                        "edit_card" if arguments["at"].is_string() && arguments["body"].is_string() => {
                            writeln!(edits, "{arguments}").unwrap();
                            json!({
                                "structuredContent": {"address": arguments["at"]},
                                "content": [{"type": "text", "text": "edited"}]
                            })
                        }
                        "get_card" if arguments["at"] == "K/1" => json!({
                            "structuredContent": {
                                "body": "Original paragraph.",
                                "text": "# Test card\n\nOriginal paragraph."
                            },
                            "content": [{"type": "text", "text": "Structured result."}]
                        }),
                        "get_card" if arguments["at"] == "K/2" => json!({
                            "content": [{"type": "text", "text": "{\"address\":\"K/2\"}"}]
                        }),
                        "list_workspaces" if arguments == &json!({}) => {
                            json!({
                                "structuredContent": {"workspaces": ["human", "agent"]},
                                "content": [{"type": "text", "text": "Structured result."}]
                            })
                        }
                        _ => {
                            let reply = json!({"jsonrpc": "2.0", "id": id, "error": {
                                "code": -32602, "message": format!("unsupported call: {tool}")
                            }});
                            writeln!(stdout, "{reply}").unwrap();
                            stdout.flush().unwrap();
                            continue;
                        }
                    }
                }
                method => panic!("unexpected MCP method {method:?}"),
            };
            let reply = json!({"jsonrpc": "2.0", "id": id, "result": result});
            writeln!(stdout, "{reply}").unwrap();
            stdout.flush().unwrap();
        }
    }

    #[test]
    fn merge_cleanup_requires_both_recorded_ids_for_a_fresh_delete() {
        let key = "run/model/1/merge-cleanup/item";
        for (at, field) in [("K/1|a", "source_id"), ("K/1|b", "target_id")] {
            for missing in [None, Some("")] {
                let err = merge_cleanup_id(key, at, field, missing).unwrap_err();
                assert_eq!(err.to_string(), format!(
                    "merge cleanup operation `{key}` is missing its recorded {field} for `{at}`"
                ));
            }
        }
    }

    #[test]
    fn merge_cleanup_refuses_a_replaced_or_misaddressed_destination() {
        let expected = [("K/1|a", "source"), ("K/1|b", "target")];
        let source = json!({"address": "K/1|a", "card_id": "source"});
        for target in [
            json!({"address": "K/1|b", "card_id": "replacement"}),
            json!({"address": "K/1|c", "card_id": "target"}),
        ] {
            let err = check_merge_cleanup_cards(&[source.clone(), target], expected).unwrap_err();
            assert_eq!(err.to_string(), "merge cleanup target `K/1|b` identity changed");
        }
        check_merge_cleanup_cards(&[source, json!({"address": "K/1|b", "card_id": "target"})], expected).unwrap();
    }

    #[test]
    fn refs_resolve_and_fail_without_address() {
        let resolved = vec!["3/1".to_string(), String::new()];
        let v = resolve_refs(&json!({ "at": "@@0", "body": ["see [[@@0]]"] }), &resolved).unwrap();
        assert_eq!(v, json!({ "at": "3/1", "body": ["see [[3/1]]"] }));
        assert_eq!(resolve_refs(&json!("@@1"), &resolved).unwrap_err().to_string(), "@@1 has no address yet");
        assert!(resolve_refs(&json!("@@7"), &resolved).is_err());
    }

    fn card(address: &str, body: &str, workspace: &str) -> Value {
        json!({"address":address,"title":"A part","body":body,"bibtex":"","type":"model",
            "facet":"设定","emphasis":"","level":"formal","hub_level":"","form":"","workspace":workspace})
    }

    #[test]
    fn a_typed_refusal_keeps_its_json_and_the_resume_line_ends_the_output() {
        let refusal = json!({"error":"card_locked","message":"card `K/1` is inside locked tree `K`; a locked tree takes no new Cards",
            "tree":"K","cards":["K/1"],"reason":"create-inside","hint":"unlock the tree in the GUI first",
            "locks":[{"lock_id":2,"tree":"K"}]});
        let reply = json!({"result":{"isError":true,"content":[{"type":"text","text":"..."}],"structuredContent":refusal}});
        let got = refusal_of(&reply).expect("a structured refusal");
        assert_eq!(got, refusal);
        let failure = Failure {
            index: 1,
            message: typed_message("card_locked", &Some(got.clone())),
            resolved: vec!["0/0".into()],
            refusal: Some(got),
        };
        let lines = failure.lines();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], "1 error card_locked: card `K/1` is inside locked tree `K`; a locked tree takes no new Cards");
        assert!(lines[1].starts_with("card_locked {"), "{}", lines[1]);
        let quoted = lines[1].strip_prefix("card_locked ").unwrap();
        let parsed: Value = serde_json::from_str(quoted).expect("the structured line is JSON");
        assert_eq!(parsed["tree"], json!("K"));
        assert_eq!(parsed["reason"], json!("create-inside"));
        assert_eq!(parsed["locks"][0]["lock_id"], json!(2));
        assert_eq!(lines[2], "resume: -From 1 -Addresses 0/0");

        // A transport-level error reply carries no structured refusal: its text is all there is.
        let plain = json!({"error":{"code":-32602,"message":"unknown tool `nope`"}});
        assert_eq!(refusal_of(&plain), None);
        assert_eq!(
            typed_message("unknown tool `nope`", &None),
            "unknown tool `nope`"
        );
        let quiet = Failure { index: 0, message: "unknown tool `nope`".into(), resolved: vec![], refusal: None };
        assert_eq!(quiet.lines(), vec!["0 error unknown tool `nope`", "resume: -From 0 -Addresses "]);
    }

    #[test]
    fn a_card_check_refusal_keeps_its_blocking_fault_lines_for_the_fix_cycle() {
        // S27 (#166, R0447): a refused write is content, not a provider fault. The refusal's own
        // blocking fault lines travel with the failure, so a writer reads the lines it must fix.
        let refusal = json!({"error":"card_check","address":"K/1","blocking":1,
            "faults":["K/1 R3 分号把两句连在一起。","K/1 R2 (advisory) 一句很长的话。"],
            "message":"1 blocking fault"});
        let reply = json!({"result":{"isError":true,"content":[{"type":"text","text":"..."}],"structuredContent":refusal}});
        let got = refusal_of(&reply).expect("a structured refusal");
        let failure = Failure {
            index: 0,
            message: typed_message("1 blocking fault", &Some(got.clone())),
            resolved: vec![],
            refusal: Some(got),
        };
        assert_eq!(failure.refusal_fault_lines(), vec!["K/1 R3 分号把两句连在一起。".to_string()]);
        let lines = failure.lines();
        assert_eq!(lines[0], "0 error card_check: 1 blocking fault");
        assert!(lines[1].starts_with("card_check {"), "{}", lines[1]);
        assert_eq!(lines[2], "K/1 R3 分号把两句连在一起。");
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(lines[3], "resume: -From 0 -Addresses ");

        // Any other refusal has no fault lines; a Lock keeps exactly its old three lines.
        let locked = json!({"error":"card_locked","message":"locked","tree":"K"});
        let failure = Failure { index: 1, message: "locked".into(), resolved: vec![], refusal: Some(locked) };
        assert!(failure.refusal_fault_lines().is_empty());
        assert_eq!(failure.lines().len(), 3, "{:?}", failure.lines());
    }

    #[test]
    fn accepted_outputs_must_all_return_unchanged() {
        let first = card("9/1", "第一版正文。", "agent");
        let second = card("9/1|a", "第二步正文。", "agent");
        let mut expected = BTreeMap::new();
        expected.insert("9/1".to_string(), authored_fingerprint(&first));
        expected.insert("9/1|a".to_string(), authored_fingerprint(&second));

        // One coherent read that returns every accepted output unchanged completes, whatever
        // another client did to the archive revision meanwhile (that fact is not passed in).
        verified_outputs(&expected, &[first.clone(), second.clone()]).unwrap();

        // A changed output is refused with the correction rule.
        let edited = card("9/1", "另一版正文。", "agent");
        let changed = verified_outputs(&expected, &[edited, second.clone()]).unwrap_err().to_string();
        assert!(changed.starts_with("identified output changed: `9/1`"), "{changed}");

        // A deleted output is a refusal, not a silently skipped address.
        let missing = verified_outputs(&expected, &[second.clone()]).unwrap_err().to_string();
        assert!(missing.contains("1 of 2 accepted outputs were returned"), "{missing}");

        // So is a reply that repeats one address instead of returning the other.
        let repeated = verified_outputs(&expected, &[first.clone(), first.clone()]).unwrap_err().to_string();
        assert!(repeated.contains("no longer matches its accepted receipt"), "{repeated}");

        // And a human Card is never accepted as an agent unit's output.
        let human = card("9/1", "第一版正文。", "human");
        let foreign = verified_outputs(&expected, &[human, second]).unwrap_err().to_string();
        assert!(foreign.starts_with("identified output changed: `9/1`"), "{foreign}");
    }

    /// S07-AC06/R0245: a nonempty Term name joins the receipt projection in the service's field
    /// convention, and a Card without one keeps exactly its old projection. The two hex values are
    /// the service test's fixture, so both implementations are checked against one contract.
    #[test]
    fn a_nonempty_term_name_joins_the_receipt_projection_only() {
        let card = json!({"title":"均衡","body":"定义：","bibtex":null,"type":"term","facet":null,"emphasis":null,"level":null,"hub_level":null,"form":null,"term":"均衡"});
        assert_eq!(
            authored_fingerprint(&card),
            "35aaae5adf8cfe486781b0c8ddc8728f701119292b4ba93cbc1083ec8969b423"
        );
        let mut list = card.clone();
        list["term"] = json!(null);
        assert_eq!(
            authored_fingerprint(&list),
            "2caa06f0e57fa7874839259b3bfa5f8d05e60c75c6266198a57869ad03726cee"
        );
        // An empty string is no name too.
        list["term"] = json!("");
        assert_eq!(
            authored_fingerprint(&list),
            "2caa06f0e57fa7874839259b3bfa5f8d05e60c75c6266198a57869ad03726cee"
        );
    }
}
