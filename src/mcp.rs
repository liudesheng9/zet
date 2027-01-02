//! `zt mcp`: a Model Context Protocol server for AI agents.
//!
//! The server speaks JSON-RPC 2.0 over stdio, one message per line. Its tools
//! read every Card in both Workspaces, but change only the agent Workspace:
//! the human Workspace is read-only here. Changes go through the same
//! operations as the GUI, so every Card rule still holds, and destructive
//! changes need the same typed confirmation, passed as `confirm`.

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use crate::artifact;
use crate::connection::optional_plan_hash;
use crate::literature::LiteratureType;
use crate::model::Facet;
use crate::ops::{self, Outcome, Snapshot};
use crate::{Access, McpArtifactPathPolicy};

/// Every change made through MCP is limited to the agent Workspace.
const ACCESS: Access = Access::Agent;
const SERVER_NAME: &str = "zt";
const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const COMPACT_RESULT_TEXT: &str = "Structured result.";

/// How long a write waits for a busy edit lock before refusing (R269/R315).
///
/// A person's editor holds the lock while it is open, so an ordinary agent write
/// gives up quickly instead of hanging. A digest batch client needs long patience
/// and sets `ZT_EDIT_PATIENCE=180` for its child `zt mcp`. The value is validated as
/// whole seconds from 1 through 300; anything else keeps the default 20 and is
/// reported once in the archive's log, so a silent fallback cannot hide a
/// misconfigured batch client.
const DEFAULT_EDIT_PATIENCE_SECONDS: u64 = 20;
const EDIT_PATIENCE_SECONDS: std::ops::RangeInclusive<u64> = 1..=300;

pub(crate) fn edit_patience() -> std::time::Duration {
    patience_seconds(std::env::var("ZT_EDIT_PATIENCE").ok().as_deref()).0
}

/// The one note a child with an invalid declared value writes at its start.
pub(crate) fn patience_note() -> Option<String> {
    patience_seconds(std::env::var("ZT_EDIT_PATIENCE").ok().as_deref()).1
}

/// The patience a declared value asks for, and why a declared value was refused: whole seconds
/// from 1 through 300, else the default 20.
fn patience_seconds(declared: Option<&str>) -> (std::time::Duration, Option<String>) {
    let default = std::time::Duration::from_secs(DEFAULT_EDIT_PATIENCE_SECONDS);
    let Some(declared) = declared else {
        return (default, None);
    };
    match declared.trim().parse::<u64>() {
        Ok(seconds) if EDIT_PATIENCE_SECONDS.contains(&seconds) => {
            (std::time::Duration::from_secs(seconds), None)
        }
        _ => (
            default,
            Some(format!(
                "edit patience: ZT_EDIT_PATIENCE={declared} is not a whole number of seconds from {} through {}; using the default {}",
                EDIT_PATIENCE_SECONDS.start(),
                EDIT_PATIENCE_SECONDS.end(),
                DEFAULT_EDIT_PATIENCE_SECONDS
            )),
        ),
    }
}

const INSTRUCTIONS: &str = "ZT is a slip-box of addressable Markdown Cards split into two Workspaces: \
`human` (read-only for you) and `agent` (yours to read and change). Each Workspace has two Zones: \
Topic trees (rooted at a Topic such as `3/0`) and Literature trees (rooted at a Literature Card \
named by its BibTeX Citation key, such as `Smith2024`). Card addresses are unique across both \
Workspaces: Locations look like `3/1`, `3/2|a`, or `Smith2024/1`. Link Cards by writing \
`[[address]]` in Markdown bodies; Links may cross Workspaces, but Cards and trees never move \
between them. Some trees are locked by their owner: a Card whose `lock` is set belongs to a locked \
tree. Read and link such a Card normally, and continue the thought in another, unlocked tree, \
because a locked tree takes no new Cards and none of its Cards changes. Only the owner changes \
Locks, and a Card lock never widens your Access. A `card_locked` tool error is a destination \
decision and a planning error, not a transient failure: do not retry it, do not ask for a different \
Access, do not change the database directly, and do not substitute another client's write path; \
report it and plan another destination. An accepted write may carry `warnings` (advice): keep the stored Card and improve it when the task allows. A `card_check` error is content: fix each named fault inside the task's limited fix rounds, then write again; do not resend the Card unchanged, and do not change a synonym or a relation word only to silence a check. The archive's `gate.stage` decides whether a quality rule refuses, and no client flag overrides it. Your connection may also carry a Write scope, fixed when it started: a Literature scope (Literature trees only: no Topic tree, no Hub Card, no Link to a Topic-tree Card), an allow list of Cards, or both. A `scope_refused` tool error names the tool, the address and the reason; like `card_locked` it is a planning stop, not a transient failure: do not retry it and do not look for another client to make the write; report it and plan a destination inside your scope. A new agent Topic whose title another agent Topic already has is refused with `topic_exists`, which names that Topic: file the Card under that Topic instead of creating one. Start with list_workspaces and list_trees, read with get_card or search_cards, and \
use get_cards for ordered full/text bulk reads (at most 200 addresses). search_cards `mode: entry` \
ranks ways in first, exactly as the GUI's search does: an exact address, a matching register term and \
its entry Cards, a matching hub member line and the Card it opens, a matching model head, a matching \
title, then a matching body; an omitted mode keeps the plain lexical order. A row with `folded` above \
zero stands for several Cards that state one confirmed statement: its `representative` holds the \
canonical statement and its `members` name every Card behind the row, while `total` counts Cards and \
`row_total` counts rows. A search starts no model. \
Check missing, complete and \
archive_revision. get_tree with bodies=true includes full text, and export_titles reads selected \
titles in one pass. A Term link `[[label@address]]` reads as its label in prose: pass \
`term_links: \"label\"` to get_card, get_cards or get_tree (with bodies) to receive that visible text \
for reading or prompting, and the reply is marked. The default raw read keeps the authored macros \
for an edit base, a receipt hash and a fingerprint; never edit or fingerprint projected text. \
These bulk replies have an 8 MiB encoded tool-result limit; a read_limit error \
requires a smaller chunk. If related reads have different revisions, retry once or label a changing view. \
create new trees with create_topic or create_literature, then grow them with create_successor. \
Most Cards are Idea Cards (type `idea`); a Regular Card may instead be an Event Card (`event`: one \
real-world event with its date, place, actors, and source), a Finding Card (`finding`: one \
empirical result from a source: what was measured, the data, the method, the result with its size \
or direction, its limits, and the source line), or a Model Card (`model`: one whole \
model), set with `type` on create_successor or edit_card and listed with search_cards by `type`. \
A model is presented by its Model Card (its entry point: the question and what the model shows) and \
by Model parts: Model Cards with a `facet`, a short label you choose for what the part presents in \
this model (`设定`, `均衡`, `数值例子`), and optionally an `emphasis` (`core` for what a reader must \
see, `aside` for detail). A Model Card may state one mathematical unit, named by its `form`: `definition`, `axiom`, `theorem`, `proposition`, `lemma`, or `corollary` (a unit: its Model Card holds the statement with labelled hypotheses (H1) or clauses (C1), and its parts take the fixed facets 前提, 证明思路, 证明：…, 推导：…, 结论, 直觉, 图示, 例子, 非例, 反例, 假设作用：Hi, 等价刻画, 另证, 习题, 历史), or `theory` (a Theory Card: the way into one theory, which takes in whole units by Link). A proof rests on the statement of an earlier unit (a cited premise: `依赖`, `基于`, `按定义`), never on a step inside another unit's proof (a reach-in); a narrower concept links a broader one with `特例` (specializes). get_model reports a unit's or theory's `math`: tiers, faults, load, used_by, and study order. A Model Card also carries its model's elaboration `level`: `concept` (level 1: a concept model, stated in words in the Model Card and a few parts, with no Derivation parts) or `formal` (level 2: a formal model, built self-sufficient with a derivation and Derivation parts for the steps the source skips); set it with create_successor or edit_card. Where a part is filed does not decide its model: a part belongs to the \
Model Card it is filed under and to every Model Card that imports it, so file it where it first \
connects and let one part serve several models. Another model takes a building block in with one \
line of its Model Card's `**引入**` section, never a copy: `- 单卡 [[X]]：…` takes the part X, \
`- 整块 [[X]]：…` takes X with every part under its Side successors and the parts of its home \
model they rest on, `- 整块 [[<Model Card>]]：…` a whole model (another book is fine); a Link \
from a Model Card anywhere else to another model's part is a false share. Every Link says what it is by the words before it \
in its sentence: rests on (`依赖`, `基于`), illustrates (`例示`, `案例`, `印证`), contrasts \
(`对照`, `区别`), relaxes (`放宽`, `推广`), corresponds (`对应`, `类比`, `参照`), objects (`反驳`, \
`批评`); with none, or after `引出` (the linked Card builds on this one), it is a plain reference. get_model shows a model's parts, their kinded relations, its loose parts, and its \
Links with Cards outside it, and its `build`: the members in build order (the setting, then the \
main line of Direct successors, each example beside its step, shared parts before the step that \
needs them and after the shared parts they rest on), its `chains` (runs of Derivation parts: one long step may take \
any number), and the faults that keep it from being self-sufficient (`closure`: a rests-on Link \
to a Card outside the model; `forward`: a step rests on a later step; `unanchored`: a step with no \
rests-on path to the setting; `beyond_level`: a Derivation part in a concept model; `import_target`: an `**引入**` line that names no part of another model; `import_cycle`: an imported block that rests on this model), its `imports` and, on a home model, `lent` (the models that import it). A model rests on parts, never on a whole other Model Card. To put \
a missing step between two Cards, use insert_card with `before`; \
A Hub Card (`hub`) is a way into one subject: its body lists, under `##` group headings, one list \
item per member, `- [[address]]：what this Card adds`, and states no claim of its own. Its `level` \
says how wide the subject is: `line` (one line of thought, filed as a Side successor of the Card \
where the line starts), `topic` (one Topic tree, a Side successor of `<n>/1`, linked from the Topic \
body), `field` (several Topic trees, filed under the register), or `register` (the Workspace: one \
key term per item under `## 词条` with 1 to 3 Links to the Cards that carry its substance). A hub \
lists only hubs of a lower level and reaches into other \
trees in a `邻近` group. get_hub reports a hub's lines, upper and lower hubs, and faults, and on a \
register its flattened entries too; get_register reads those entries for one Workspace (an absent \
register answers `register_missing`, not an error); list_hubs \
shows the hub graph and the hubs the policy requires but the Workspace lacks; move_card also takes `before` \
(another Card's place) and `alone` (only the Card; its chain closes the gap). move_span and delete_span move \
or delete a span (`from` through `through` on one Direct chain, each Card with its Side successors; the \
chain closes up), indent and outdent are the outline moves, reorder puts a Card's Side successors or chain \
spans in a listed order, and relink re-points Links without deleting; apply_batch takes all of them as \
items, every address read on the batch's start state, confirmed by its plan_hash. A Term Card (`type` `term`) \
defines one term: a name makes it a head (an immediate Side successor of the list) or a continuation part \
(a same-named Direct successor of a head or part), and no name makes it a Term list whose body holds the \
book's four-column term table. get_terms reads one list's rows, heads, parts, unfiled Cards, uses, coverage \
and faults; a role is computed, never stored. A named Term Card keeps the authored template: the head lines \
`术语：`, `原文：` (optional), `不用：`, `类别：`, `首次定义：` and the ordered sections, ending with its \
`来源：[[book]] locator` line; adding `自动链接：否` with a required `自动链接理由：` line records that the term \
must stay unlinked later. A continuation part starts with `类别：` and `续：[[head]]`, and its title is \
`推导（续 k/n）：…`. The checker applies the T rules to the stored Card as it does to a rendered draft. Write a direct Term use as `[[label@address]]`: the label is \
the word in the sentence (1 to 40 characters), exactly one `@` separates it from a Regular Location, and \
that address must name a Term head; a new Term use on any other Card is refused, and a label that differs \
from the head's name is reported as advice, never rewritten. Write Card text \
plainly: one statement per sentence, no semicolons, active voice, one term per meaning. Card \
bodies may hold TeX math in `$...$` or `$$...$$` and HTML charts in ```chart fences, which the GUI \
renders. delete_card, move_card, insert_card, move_span, delete_span, indent, outdent, reorder, and \
Citation key renames return a plan first; \
repeat the call with the `confirm` text the plan names to apply it. The scholar_archive_* tools read the local Scholar Archive \
(scholars, Works, abstracts, journals, workspaces, PDF/Markdown documents) through its read-only \
bridge. File a paper you use as a Literature Card and cite its DOI. To show a paper's figure in a Card, list the Work's figures with scholar_archive_read `list_work_artifacts` and take one with scholar_archive_artifact. Use store_artifact for a local image file or inline base64 image. Paste the returned `![caption](artifact:<sha256>)` Markdown into the Card body. To point a reader at the source document itself (a PDF or Markdown the archive manages), write a Document link `[label](scholar:<file_id>)` (add `#page=12` for a PDF page). scholar_archive_file returns one as `link`. \
Styles control the appearance of Cards and trees. list_card_styles reads both Workspace libraries. create_card_style makes a named agent style, and update_card_style replaces its definition. \
A pure icon uses `svg` alone. A tinted seal uses `svg` with `fill`, `edge`, or both (#RRGGBB). A Card can stack pure icons and tinted seals. \
A style with colors and no `svg` is an exclusive Card surface. Each Card can have at most one surface. \
Use add_card_style and remove_card_style to add or remove a binding on an agent Card. Use set_card_surface to replace its surface or pass an explicit null `style_id` for Plain. \
set_tree_style binds one style to an agent tree for its root, coordinate stamps, and mounts. Pass a null `style_id` to clear a Tree style.";

const MAX_JSONRPC_LINE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum LineRead {
    Eof,
    Line(String),
    TooLong,
}

fn read_bounded_line(reader: &mut impl BufRead, max_bytes: usize) -> io::Result<LineRead> {
    // The framing CR may arrive in a different chunk from the newline.
    let buffer_limit = max_bytes.saturating_add(1);
    let mut line = Vec::new();
    let mut too_long = false;
    loop {
        let chunk = match reader.fill_buf() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if chunk.is_empty() {
            if line.is_empty() && !too_long {
                return Ok(LineRead::Eof);
            }
            break;
        }
        let newline = chunk.iter().position(|&byte| byte == b'\n');
        let len = newline.unwrap_or(chunk.len());
        if !too_long {
            if len > buffer_limit - line.len() {
                line = Vec::new();
                too_long = true;
            } else {
                let needed = line.len() + len;
                if needed > line.capacity() {
                    let capacity = needed.max(line.capacity().saturating_mul(2)).min(buffer_limit);
                    line.reserve_exact(capacity - line.len());
                }
                line.extend_from_slice(&chunk[..len]);
            }
        }
        reader.consume(newline.map_or(len, |index| index + 1));
        if newline.is_some() {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            break;
        }
    }
    if too_long || line.len() > max_bytes {
        return Ok(LineRead::TooLong);
    }
    String::from_utf8(line)
        .map(LineRead::Line)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.utf8_error()))
}

pub(crate) fn run(args: &[String]) -> Result<()> {
    let mut scope = crate::scope::WriteScope::from_args(args)?;
    bind_startup_scope(&mut scope, crate::require_archive_root())?;
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut stdout = io::stdout().lock();
    let mut server = Server {
        scope,
        ..Server::default()
    };
    let limit = reply_limit();
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        match read_bounded_line(&mut input, MAX_JSONRPC_LINE_BYTES) {
            Ok(LineRead::Eof) => break,
            Ok(LineRead::Line(line)) if line.trim().is_empty() => continue,
            Ok(LineRead::Line(line)) => server.write_line(&line, &mut buffer, limit)?,
            Ok(LineRead::TooLong) => serde_json::to_writer(
                &mut buffer,
                &error_response(
                    Value::Null,
                    -32600,
                    "invalid request: message exceeds byte limit (16 MiB)",
                ),
            )?,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                serde_json::to_writer(
                    &mut buffer,
                    &error_response(Value::Null, -32700, "parse error: invalid UTF-8"),
                )?;
            }
            Err(error) => return Err(error).context("failed to read an MCP message"),
        }
        if !buffer.is_empty() {
            stdout.write_all(&buffer)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn bind_startup_scope(scope: &mut crate::scope::WriteScope, root: Result<PathBuf>) -> Result<()> {
    let required = scope.has_declarations();
    let root = match root {
        Ok(root) => root,
        Err(error) if required => return Err(error),
        Err(_) => return Ok(()),
    };
    // R315: report invalid edit patience once at startup.
    if let Some(note) = patience_note() {
        crate::log_event(&root, &note).ok();
    }
    let conn = match crate::open_existing_db(&root) {
        Ok(conn) => conn,
        Err(error) if required => return Err(error),
        Err(_) => return Ok(()),
    };
    let view = conn.unchecked_transaction()?;
    scope.bind(&view)?;
    view.rollback()?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    New,
    AwaitInitialized(&'static str),
    Ready(&'static str),
}

#[derive(Default)]
struct Server {
    state: State,
    /// This connection's Write scope and the Cards it has made.
    scope: crate::scope::WriteScope,
    compact_results: bool,
    restricted_batch: bool,
    corpus_export: bool,
}

impl Server {
    #[cfg(test)]
    fn handle_line(&mut self, line: &str) -> Option<String> {
        let mut buffer = Vec::new();
        self.write_line(line, &mut buffer, reply_limit()).unwrap();
        (!buffer.is_empty()).then(|| String::from_utf8(buffer).unwrap())
    }

    /// Encode one request or legacy JSON-RPC batch, leaving notifications unanswered.
    fn write_line(
        &mut self,
        line: &str,
        buffer: &mut Vec<u8>,
        limit: usize,
    ) -> serde_json::Result<()> {
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(error) => {
                return serde_json::to_writer(
                    buffer,
                    &error_response(Value::Null, -32700, &format!("parse error: {error}")),
                );
            }
        };
        match message {
            Value::Array(batch) => {
                if !matches!(
                    self.state,
                    State::AwaitInitialized("2025-03-26") | State::Ready("2025-03-26")
                ) {
                    return serde_json::to_writer(
                        buffer,
                        &error_response(
                            Value::Null,
                            -32600,
                            "invalid request: JSON-RPC batches require protocol version 2025-03-26",
                        ),
                    );
                }
                if batch.is_empty() {
                    return serde_json::to_writer(
                        buffer,
                        &error_response(Value::Null, -32600, "invalid request: empty JSON-RPC batch"),
                    );
                }
                for message in batch {
                    if let Some(reply) = self.handle(message) {
                        let separator = if buffer.is_empty() { b'[' } else { b',' };
                        buffer.push(separator);
                        reply.write(buffer, limit)?;
                    }
                }
                if !buffer.is_empty() {
                    buffer.push(b']');
                }
            }
            message => {
                if let Some(reply) = self.handle(message) {
                    reply.write(buffer, limit)?;
                }
            }
        }
        Ok(())
    }

    fn handle(&mut self, message: Value) -> Option<Reply> {
        let Some(object) = message.as_object() else {
            return Some(error_response(
                Value::Null,
                -32600,
                "invalid request: expected a JSON object",
            ).into());
        };
        let id = object.get("id");
        let valid_id = id.filter(|id| id.is_string() || id.is_i64() || id.is_u64());
        let invalid = |message| {
            Some(error_response(
                valid_id.cloned().unwrap_or(Value::Null),
                -32600,
                message,
            ).into())
        };
        if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return invalid("invalid request: jsonrpc must be \"2.0\"");
        }
        if id.is_some() && valid_id.is_none() {
            return invalid("invalid request: id must be a string or integer");
        }
        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return invalid("invalid request: method must be a string");
        };
        let params = object.get("params");
        let initialize_request = method == "initialize" && id.is_some();
        if !initialize_request
            && params.is_some_and(|params| !params.is_object() && !params.is_array())
        {
            return invalid("invalid request: params must be an object or array");
        }
        let Some(id) = id else {
            if method == "notifications/initialized"
                && let State::AwaitInitialized(version) = self.state
            {
                self.state = State::Ready(version);
            }
            return None;
        };
        let params = params.unwrap_or(&Value::Null);
        let telemetry = if method == "tools/call" && telemetry_enabled() {
            params["name"].as_str().map(|name| ToolTelemetry { name: name.to_owned(), started: Instant::now() })
        } else {
            None
        };
        Some(match self.request(method, params) {
            Ok(result) => {
                let bounded_version = match self.state {
                    State::Ready(version)
                        if method == "tools/call"
                            && result["isError"] == false
                            && bounded_read_call(
                                params["name"].as_str().unwrap_or_default(),
                                &params["arguments"],
                            ) => Some(version),
                    _ => None,
                };
                let mut value = json!({ "jsonrpc": "2.0", "id": id });
                value["result"] = result;
                Reply { value, bounded_version, telemetry }
            }
            Err(RpcError { code, message }) => Reply {
                value: error_response(id.clone(), code, &message), bounded_version: None, telemetry,
            },
        })
    }

    fn initialize(&mut self, params: &Value) -> std::result::Result<Value, RpcError> {
        let params = params
            .as_object()
            .ok_or_else(|| RpcError::invalid_params("initialize params must be an object"))?;
        let requested = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RpcError::invalid_params("initialize params must include a string `protocolVersion`")
            })?;
        let version = PROTOCOL_VERSIONS
            .iter()
            .copied()
            .find(|version| *version == requested)
            .unwrap_or(PROTOCOL_VERSIONS[0]);
        self.state = State::AwaitInitialized(version);
        let experimental = &params.get("capabilities").unwrap_or(&Value::Null)["experimental"];
        let mut negotiated = Map::new();
        for (key, enabled) in [
            ("ztCompactResults", &mut self.compact_results),
            ("ztRestrictedBatch", &mut self.restricted_batch),
            ("ztCorpusExport", &mut self.corpus_export),
        ] {
            *enabled = experimental[key].is_object()
                && experimental[key]["version"].as_u64() == Some(1);
            if *enabled {
                negotiated.insert(key.to_string(), json!({"version":1}));
            }
        }
        let mut capabilities = json!({ "tools": { "listChanged": false } });
        if !negotiated.is_empty() {
            capabilities["experimental"] = Value::Object(negotiated);
        }
        Ok(json!({
            "protocolVersion": version,
            "capabilities": capabilities,
            "serverInfo": {
                "name": SERVER_NAME,
                "title": "ZT slip-box",
                "version": crate::VERSION,
            },
            // The checker contract this stdio process carries (design 8.3,
            // R0198). The authoritative facts come from the running
            // service's read/write replies, because a proxy and a daemon
            // can be different builds.
            "zt_check_version": zt_check::VERSION,
            "check_contract": {
                "rule_version": zt_check::contract::RULE_VERSION,
                "diagnostic_schema": zt_check::contract::DIAGNOSTIC_SCHEMA,
                "applicability_version": zt_check::contract::APPLICABILITY_VERSION,
            },
            "instructions": INSTRUCTIONS,
        }))
    }

    fn request(&mut self, method: &str, params: &Value) -> std::result::Result<Value, RpcError> {
        if method == "initialize" {
            return match self.state {
                State::New => self.initialize(params),
                _ => Err(RpcError {
                    code: -32600,
                    message: "invalid request: initialize was already received".to_string(),
                }),
            };
        }
        let version = match self.state {
            State::New => return Err(RpcError::not_initialized("send initialize first")),
            State::AwaitInitialized(version) if method == "ping" => version,
            State::AwaitInitialized(_) => {
                return Err(RpcError::not_initialized(
                    "send notifications/initialized first",
                ));
            }
            State::Ready(version) => version,
        };
        match method {
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::invalid_params("missing tool `name`"))?;
                let empty = Value::Object(Map::new());
                let arguments = params.get("arguments").unwrap_or(&empty);
                if !arguments.is_object() {
                    return Err(RpcError::invalid_params(
                        "tool `arguments` must be an object",
                    ));
                }
                if name == "edit_card"
                    && arguments.get("base").is_some_and(|base| !base.is_string())
                {
                    return Err(RpcError::invalid_params(
                        "edit_card argument `base` must be a string",
                    ));
                }
                let definitions = tool_definitions();
                let Some(tool) = definitions.iter().find(|tool| tool["name"].as_str() == Some(name)) else {
                    return Err(RpcError::invalid_params(&format!("unknown tool `{name}`")));
                };
                Ok(match call_tool(name, arguments, &mut self.scope) {
                    Ok(value) => {
                        let preview = is_batch_preview(name, arguments);
                        let compact = self.compact_results
                            && (tool["annotations"]["readOnlyHint"] == true
                                || (preview && value["complete"] == true));
                        tool_result(version, value, false, compact)
                    }
                    Err(error) => tool_result(
                        version,
                        error
                            .downcast_ref::<crate::read::Limit>()
                            .map(crate::read::Limit::value)
                            .or_else(|| error.downcast_ref::<crate::read::RevisionDrift>().map(crate::read::RevisionDrift::value))
                            .or_else(||error.downcast_ref::<crate::batch::Conflict>().map(crate::batch::Conflict::value))
                            .or_else(|| error.downcast_ref::<crate::tree_lock::Refusal>().map(crate::tree_lock::Refusal::value))
                            .or_else(|| error.downcast_ref::<crate::tree_lock::IndexRefusal>().map(crate::tree_lock::IndexRefusal::value))
                            .or_else(|| error.downcast_ref::<crate::gate::Refusal>().map(crate::gate::Refusal::value))
                            .or_else(|| error.downcast_ref::<crate::gate::Incomplete>().map(crate::gate::Incomplete::value))
                            .or_else(|| error.downcast_ref::<crate::term::Placement>().map(crate::term::Placement::value))
                            .or_else(|| error.downcast_ref::<crate::scope::Refusal>().map(crate::scope::Refusal::value))
                            .or_else(|| error.downcast_ref::<crate::scope::TopicExists>().map(crate::scope::TopicExists::value))
                            .or_else(|| error.downcast_ref::<crate::card_style::SurfaceStyleConflict>().map(crate::card_style::SurfaceStyleConflict::value))
                            .unwrap_or_else(|| json!({ "error": format!("{error:#}") })),
                        true,
                        false,
                    ),
                })
            }
            "resources/list" => Ok(json!({ "resources": [] })),
            "resources/templates/list" => Ok(json!({ "resourceTemplates": [] })),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            other => Err(RpcError {
                code: -32601,
                message: format!("method not found: {other}"),
            }),
        }
    }
}

struct Reply {
    value: Value,
    bounded_version: Option<&'static str>,
    telemetry: Option<ToolTelemetry>,
}

impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Self { value, bounded_version: None, telemetry: None }
    }
}

// Keep the caller's batch prefix untouched. Consume the complete encoding so
// read_limit.actual remains exact, even after we stop retaining bytes.
struct LimitedWriter<'a> {
    buffer: &'a mut Vec<u8>,
    limit: usize,
    actual: usize,
}

impl std::io::Write for LimitedWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let keep = bytes.len().min(self.limit.saturating_sub(self.actual));
        self.buffer.extend_from_slice(&bytes[..keep]);
        self.actual += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

impl Reply {
    fn write(mut self, buffer: &mut Vec<u8>, limit: usize) -> serde_json::Result<()> {
        let start = buffer.len();
        let mut writer = LimitedWriter {
            buffer, limit: if self.bounded_version.is_some() { limit } else { usize::MAX }, actual: 0,
        };
        serde_json::to_writer(&mut writer, &self.value)?;
        let actual = writer.actual;
        if let Some(version) = self.bounded_version
            && actual > limit
        {
            buffer.truncate(start);
            self.value["result"] = tool_result(
                version,
                crate::read::Limit { kind: "reply_bytes", limit, actual }.value(),
                true,
                false,
            );
            serde_json::to_writer(&mut *buffer, &self.value)?;
        }
        if let Some(telemetry) = self.telemetry {
            telemetry.emit(&self.value["result"], buffer.len() - start);
        }
        Ok(())
    }
}

fn telemetry_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("ZT_TELEMETRY").is_some_and(|value| value == "1"))
}

struct ToolTelemetry {
    name: String,
    started: Instant,
}

impl ToolTelemetry {
    fn emit(self, result: &Value, reply_bytes: usize) {
        let event = json!({
            "telemetry": "zt",
            "version": env!("CARGO_PKG_VERSION"),
            "tool": self.name,
            "elapsed_ms": self.started.elapsed().as_millis(),
            "reply_bytes": reply_bytes,
            "compact": result["content"][0]["text"] == COMPACT_RESULT_TEXT,
            "archive_revision": result["structuredContent"]["archive_revision"],
        });
        let _ = writeln!(io::stderr().lock(), "{event}");
    }
}

fn is_batch_preview(name: &str, args: &Value) -> bool {
    name == "apply_batch" && args["preview"] == true
}

fn bounded_read_call(name: &str, args: &Value) -> bool {
    matches!(
        name,
        "export_corpus" | "book_card_audit_inputs" | "list_broken_links" | "get_cards"
            | "get_tree" | "get_tree_models" | "export_titles" | "get_terms" | "book_audit_edges"
    ) || is_batch_preview(name, args)
}

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn not_initialized(next: &str) -> Self {
        Self {
            code: -32002,
            message: format!("server not initialized: {next}"),
        }
    }

    fn invalid_params(message: &str) -> Self {
        Self {
            code: -32602,
            message: message.to_string(),
        }
    }
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_result(version: &str, value: Value, is_error: bool, compact: bool) -> Value {
    let structured = matches!(version, "2025-06-18" | "2025-11-25") && value.is_object();
    let text = if compact && structured && !is_error {
        COMPACT_RESULT_TEXT.to_string()
    } else {
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string())
    };
    let mut result = json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    });
    if structured {
        result["structuredContent"] = value;
    }
    result
}

fn archive_root() -> Result<PathBuf> {
    crate::require_service_up().context("the ZT service is not available; run `zt up`")
}

fn validate_artifact_path(path: &str) -> Result<()> {
    if path.is_empty() || path.contains('\0') {
        bail!("store_artifact requires a nonempty local path without NUL bytes");
    }
    if matches!(path.as_bytes(), [b'\\' | b'/', b'\\' | b'/', ..]) {
        bail!("UNC and Windows device paths are not allowed for store_artifact");
    }
    let bytes = path.as_bytes();
    let after_drive = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        &path[2..]
    } else {
        path
    };
    if after_drive.contains(':') {
        bail!("Windows alternate data streams are not allowed for store_artifact");
    }
    #[cfg(windows)]
    {
        let component = after_drive.rsplit(['\\', '/']).next().unwrap_or_default();
        let name = component
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end_matches(' ');
        let name = name.to_ascii_uppercase();
        if matches!(name.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
            || name
                .strip_prefix("COM")
                .or_else(|| name.strip_prefix("LPT"))
                .is_some_and(|number| {
                    matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
                })
        {
            bail!("Windows device paths are not allowed for store_artifact");
        }
    }
    Ok(())
}

fn read_artifact_path(path: &str, policy: McpArtifactPathPolicy) -> Result<Vec<u8>> {
    if matches!(policy, McpArtifactPathPolicy::Disabled) {
        bail!("local path input is disabled for store_artifact by owner config");
    }
    validate_artifact_path(path)?;
    let path = fs::canonicalize(path).context("failed to resolve the local image path")?;
    #[cfg(windows)]
    {
        // Canonical paths use the verbatim namespace even for ordinary local files.
        let resolved = path.to_string_lossy();
        if resolved
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(r"\\?\UNC\"))
            || (resolved.starts_with(r"\\") && !resolved.starts_with(r"\\?\"))
        {
            bail!("the image path resolves to a UNC or Windows device path");
        }
    }
    if let McpArtifactPathPolicy::AllowedRoots(roots) = policy {
        let mut allowed = false;
        for root in roots {
            let root = fs::canonicalize(&root)
                .with_context(|| format!("failed to resolve MCP artifact root {}", root.display()))?;
            if !root.is_dir() {
                bail!("MCP artifact root {} is not a directory", root.display());
            }
            allowed |= path.starts_with(&root);
        }
        if !allowed {
            bail!("the image path is outside the allowed MCP artifact roots");
        }
    }
    if !fs::metadata(&path).context("failed to inspect the local image file")?.is_file() {
        bail!("store_artifact requires a regular file");
    }
    let file = fs::File::open(path).context("failed to open the local image file")?;
    let metadata = file.metadata().context("failed to inspect the opened image file")?;
    if !metadata.is_file() {
        bail!("store_artifact requires a regular file");
    }
    if metadata.len() > artifact::MAX_UPLOAD_BYTES as u64 {
        bail!("image exceeds 16 MiB limit");
    }
    let mut bytes = Vec::new();
    file.take(artifact::MAX_UPLOAD_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .context("failed to read the local image file")?;
    if bytes.len() > artifact::MAX_UPLOAD_BYTES {
        bail!("image exceeds 16 MiB limit");
    }
    Ok(bytes)
}

fn decode_artifact_base64(text: &str) -> Result<Vec<u8>> {
    // Count before allocating and decode from the original text, without a second encoded buffer.
    let input = text.bytes().filter(|&byte| !byte.is_ascii_whitespace() && byte != b'\x0b');
    let max_bytes = artifact::MAX_MCP_BASE64_BYTES;
    let max_encoded = max_bytes.div_ceil(3) * 4;
    let len = input.clone().take(max_encoded + 1).count();
    if len > max_encoded {
        bail!("decoded image exceeds 4 MiB limit");
    }
    if len == 0 || len % 4 != 0 {
        bail!("invalid standard base64 image data");
    }
    let padding = input.clone().rev().take(2).take_while(|&byte| byte == b'=').count();
    let decoded_len = len / 4 * 3 - padding;
    if decoded_len > max_bytes {
        bail!("decoded image exceeds 4 MiB limit");
    }
    let mut decoded = Vec::with_capacity(decoded_len);
    let mut bits = 0u16;
    let mut pending = 0;
    for byte in input.take(len - padding) {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => bail!("invalid standard base64 image data"),
        };
        bits = (bits << 6) | u16::from(value);
        pending += 6;
        if pending >= 8 {
            pending -= 8;
            decoded.push((bits >> pending) as u8);
            bits &= (1 << pending) - 1;
        }
    }
    // Padded quartets must also have zero unused bits.
    if bits != 0 {
        bail!("invalid standard base64 image data");
    }
    Ok(decoded)
}

fn store_local_artifact(
    root: &Path,
    args: &Value,
    path_policy: impl FnOnce() -> Result<McpArtifactPathPolicy>,
) -> Result<Value> {
    if args
        .as_object()
        .is_some_and(|fields| fields.keys().any(|name| !matches!(name.as_str(), "path" | "data_base64" | "caption")))
    {
        bail!("store_artifact accepts only `path`, `data_base64`, and `caption` arguments");
    }
    let argument = |name: &str| {
        args.get(name)
            .map(|value| value.as_str().with_context(|| format!("argument `{name}` must be a string")))
            .transpose()
    };
    let caption = argument("caption")?.unwrap_or("");
    artifact::encode_caption(caption)?;
    let (bytes, limit) = match (argument("path")?, argument("data_base64")?) {
        (Some(path), None) => (read_artifact_path(path, path_policy()?)?, artifact::MAX_UPLOAD_BYTES),
        (None, Some(data)) => (decode_artifact_base64(data)?, artifact::MAX_MCP_BASE64_BYTES),
        _ => bail!("store_artifact requires exactly one of `path` or `data_base64`"),
    };
    let stored = artifact::store_validated(root, &bytes, &artifact::local_source(), limit)?;
    let markdown = artifact::figure_markdown(caption, &stored.sha256)?;
    Ok(json!({
        "sha256": stored.sha256,
        "address": format!("artifact:{}", stored.sha256),
        "media_type": stored.media_type,
        "bytes": stored.bytes,
        "markdown": markdown,
        "deduplicated": stored.deduplicated,
    }))
}

fn call_tool(name: &str, args: &Value, scope: &mut crate::scope::WriteScope) -> Result<Value> {
    if name == "scholar_archive_artifact" {
        let root = archive_root()?;
        let file_id = args
            .get("file_id")
            .and_then(Value::as_u64)
            .context("missing integer argument `file_id`")?;
        let path = ops::string_arg(args, "path")?;
        let caption = args.get("caption").and_then(Value::as_str);
        let mut bridge = crate::scholar::Bridge::connect()?;
        return crate::scholar::keep_artifact(&mut bridge, &root, file_id, &path, caption);
    }
    if name.starts_with("scholar_archive_") {
        return call_scholar_tool(name, args);
    }
    let root = archive_root()?;
    if name != "delete_card" && crate::connection::is_tool(name) {
        return crate::connection::run_scoped(&root, ACCESS, name, args, scope);
    }
    match name {
        "store_artifact" => store_local_artifact(&root, args, crate::mcp_artifact_path_policy),
        "apply_batch" => {
            crate::batch::apply_with_patience(&root, ACCESS, args, scope, edit_patience())
        }
        "export_corpus" => crate::read::export_corpus(&root, args),
        "book_card_audit_inputs" => crate::read::book_card_audit_inputs(&root, args),
        "list_workspaces" => crate::read::workspaces(&root),
        "list_card_styles" => ops::list_card_styles(&root, ops::optional_workspace(args)?),
        "create_card_style" => {
            match args.get("workspace") {
                None | Some(Value::Null) => {}
                Some(Value::String(workspace)) if workspace == "agent" => {}
                Some(other) => bail!("create_card_style accepts only \"agent\" or null for workspace (received {other})"),
            }
            ops::create_card_style_scoped(
                &root, ACCESS, crate::Workspace::Agent,
                crate::card_style::StyleFields::from_args(args)?, Some(scope),
            )
        }
        "update_card_style" => ops::update_card_style_scoped(
            &root, ACCESS, &ops::string_arg(args, "style_id")?,
            crate::card_style::StyleFields::from_args(args)?, Some(scope),
        ),
        "delete_card_style" => ops::delete_card_style_scoped(
            &root, ACCESS, &ops::string_arg(args, "style_id")?, Some(scope),
        ),
        "add_card_style" => ops::add_card_style_scoped(
            &root, ACCESS,
            crate::scope::card_style_target(args).context("missing string argument `at`")?,
            &ops::string_arg(args, "style_id")?, Some(scope),
        ),
        "remove_card_style" => ops::remove_card_style_scoped(
            &root, ACCESS,
            crate::scope::card_style_target(args).context("missing string argument `at`")?,
            &ops::string_arg(args, "style_id")?, Some(scope),
        ),
        "set_card_surface" => {
            let target = crate::scope::card_style_target(args).context("missing string argument `at`")?;
            args.get("style_id").context("missing argument `style_id` (pass null for Plain)")?;
            ops::set_card_surface_scoped(
                &root, ACCESS, target, crate::card_style::optional_arg(args, "style_id")?, Some(scope),
            )
        }
        "set_tree_style" => ops::set_tree_style_scoped(
            &root, ACCESS, &ops::string_arg(args, "tree")?,
            crate::card_style::optional_arg(args, "style_id")?, Some(scope),
        ),
        "list_trees" => {
            crate::read::trees(&root, ops::optional_workspace(args)?, optional_zone(args)?)
        }
        "get_tree" => {
            let tree = ops::string_arg(args, "tree")?;
            let bodies = args
                .get("bodies")
                .map(|v| v.as_bool().context("argument `bodies` must be a boolean"))
                .transpose()?
                .unwrap_or(false);
            let term_links = term_links_arg(args)?;
            if term_links == crate::read::TermLinks::Label && !bodies {
                bail!(
                    "get_tree projects bodies only; pass bodies: true with term_links: \"label\", or omit term_links"
                );
            }
            crate::read::tree(&root, &tree, bodies, term_links)
        }
        "export_titles" => {
            let tree = args.get("tree")
                .map(|v| v.as_str().context("argument `tree` must be a string"))
                .transpose()?;
            crate::read::titles(&root, ops::optional_workspace(args)?, optional_zone(args)?, tree)
        }
        "book_audit_edges" => {
            let tree = ops::string_arg(args, "tree")?;
            if tree.trim().is_empty() {
                bail!("argument `tree` must be non-empty");
            }
            let extra_addresses = args.get("extra_addresses")
                .map(|v| {
                    v.as_array().context("argument `extra_addresses` must be an array")?.iter()
                        .map(|v| v.as_str().map(str::to_string).context("each extra address must be a string"))
                        .collect::<Result<Vec<_>>>()
                })
                .transpose()?
                .unwrap_or_default();
            let include_workspace_facts = args
                .get("include_workspace_facts")
                .map(|v| v.as_bool().context("argument `include_workspace_facts` must be a boolean"))
                .transpose()?
                .unwrap_or(true);
            let mut conn = crate::open_existing_db(&root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
            let result = crate::read::book_audit_edges(&tx, &tree, &extra_addresses, include_workspace_facts)?;
            tx.commit()?;
            Ok(result)
        }
        "get_card" | "get_cards" => card_read(&root, name, args, scope),
        "get_model" => {
            let at = ops::string_arg(args, "at")?;
            crate::read::model(&root, &at)
        }
        "get_tree_models" => {
            let tree = ops::string_arg(args, "tree")?;
            let heads = args.get("heads")
                .map(|v| {
                    v.as_array().context("argument `heads` must be an array")?.iter()
                        .map(|v| v.as_str().map(str::to_string).context("each head must be a string"))
                        .collect::<Result<Vec<_>>>()
                })
                .transpose()?
                .unwrap_or_default();
            let revision = args.get("expected_archive_revision")
                .map(|v| v.as_i64().context("argument `expected_archive_revision` must be an integer"))
                .transpose()?;
            crate::read::tree_models(
                &root, &tree, &heads, ops::optional_bool(args, "include_bodies")?, revision,
            )
        }
        "get_hub" => {
            let at = ops::string_arg(args, "at")?;
            let limits = crate::hub::Limits::from_args(args)?;
            let entries = crate::entry::EntryArgs::from_args(args)?;
            crate::read::hubs(&root, Some(&at), None, &limits, &entries)
        }
        "list_hubs" => {
            let limits = crate::hub::Limits::from_args(args)?;
            crate::read::hubs(
                &root,
                None,
                ops::optional_workspace(args)?,
                &limits,
                &crate::entry::EntryArgs::default(),
            )
        }
        "get_register" => {
            let workspace = crate::Workspace::parse(&ops::string_arg(args, "workspace")?)?;
            let entries = crate::entry::EntryArgs::from_args(args)?;
            let terms_for = ops::optional_string(args, "at")?;
            let terms_for = (!terms_for.is_empty()).then_some(terms_for);
            crate::read::register(&root, workspace, &entries, terms_for.as_deref())
        }
        "get_terms" => {
            // The structure is read whole in one revision; a page bound would silently cut the
            // rows, heads, parts or uses a coverage decision needs (S08-AC04).
            for bound in ["limit", "offset", "entry_limit", "entry_offset", "rows_limit"] {
                if args.get(bound).is_some_and(|value| !value.is_null()) {
                    bail!("get_terms reads the whole list and takes no page bound; remove `{bound}`");
                }
            }
            crate::read::terms(&root, &ops::string_arg(args, "at")?)
        }
        "get_cited" => crate::read::cited(&root, &ops::string_arg(args, "at")?),
        "ask_box" => {
            let ask = crate::entry::AskArgs::from_args(args)?;
            crate::read::ask(&root, &ask)
        }
        "search_cards" => {
            let mode = crate::entry::Mode::from_args(args)?;
            let snapshot = Snapshot::read(&root)?;
            let card_type = ops::optional_card_type(args)?;
            let form = ops::optional_form(args)?.flatten();
            // With a type or a form, the query may be left out to list every Card of it.
            let query = match (card_type, form) {
                (None, None) => ops::string_arg(args, "query")?,
                _ => ops::optional_string(args, "query")?,
            };
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(30)
                .clamp(1, crate::entry::SEARCH_LIMIT_MAX as u64) as usize;
            // An empty query stays the existing type/form listing, in every mode (D198, US024).
            if mode == crate::entry::Mode::Entry && !query.trim().is_empty() {
                return Ok(crate::entry::search(
                    &snapshot,
                    &crate::entry::SearchArgs {
                        query,
                        workspace: ops::optional_workspace(args)?,
                        card_type,
                        form,
                        limit,
                    },
                ));
            }
            Ok(json!({
                "results": snapshot.search_in(&query, ops::optional_workspace(args)?, card_type, form, limit),
            }))
        }
        "list_links" => {
            let cross_only = if args.get("cross_only").is_some_and(|v| !v.is_null()) {
                ops::optional_bool(args, "cross_only")?
            } else {
                ops::optional_bool(args, "cross_workspace_only")?
            };
            let targets = args
                .get("targets")
                .filter(|v| !v.is_null())
                .map(|v| {
                    serde_json::from_value::<Vec<String>>(v.clone())
                        .context("argument `targets` must be an array of strings")
                })
                .transpose()?;
            let cursor = args
                .get("cursor")
                .filter(|v| !v.is_null())
                .map(|v| v.as_str().context("argument `cursor` must be a string"))
                .transpose()?;
            let limit = args
                .get("limit")
                .filter(|v| !v.is_null())
                .map(|v| v.as_u64().context("argument `limit` must be a positive integer"))
                .transpose()?;
            crate::read::links(
                &root,
                ops::optional_workspace(args)?,
                cross_only,
                targets.as_deref(),
                cursor,
                limit,
            )
        }
        "list_broken_links" => {
            let tree = match args.get("tree") {
                None => None,
                Some(tree) => Some(tree.as_str().context("tree must be a string")?),
            };
            let sources = args.get("sources").map(|sources| {
                sources.as_array().context("sources must be an array")?.iter().map(|source| {
                    source.as_str().map(str::to_string).context("sources must contain strings")
                }).collect::<Result<Vec<_>>>()
            }).transpose()?;
            crate::read::broken_scoped(
                &root, ops::optional_workspace(args)?, tree, sources.as_deref(),
            )
        }
        "create_topic" | "create_literature" | "create_successor" | "edit_card" => {
            // R316: the wait line names the tool that waited.
            let operation = match name {
                "create_topic" => "create_topic",
                "create_literature" => "create_literature",
                "create_successor" => "create_successor",
                _ => "edit_card",
            };
            let _lock = crate::acquire_edit_lock_within(&root, edit_patience(), operation)?;
            let mut conn = crate::open_existing_db(&root)?;
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let _rewrites = scope.rewrite_guard(name);
            scope.bind(&tx)?;
            scope.check(&tx, name, args, &Default::default())?;
            let mut changes = crate::link_index::Changes::default();
            let (result, changed) =
                ops::write_card_as_into(&root, &tx, ACCESS, name, args, Some(&mut changes))?;
            let address = result["address"]
                .as_str()
                .context("write result missing address")?;
            if changed {
                // Side-before already resynced the inserted Card in this accumulator.
                if result.get("moved").is_none() {
                    changes.resync(&tx, address)?;
                }
                // The Card operations and Link resync collect DirtyTrees in this accumulator.
                // Finish flushes them and advances the tree-write and archive revisions together.
                changes.finish(&tx)?;
            }
            let created = (name != "edit_card")
                .then(|| crate::coord::card_id_of(&tx, address))
                .transpose()?;
            tx.commit()?;
            scope.record(created);
            Ok(result)
        }
        "edit_literature_metadata" => {
            let outcome = ops::edit_metadata_scoped(
                &root,
                ACCESS,
                &ops::string_arg(args, "at")?,
                &ops::string_arg(args, "bibtex")?,
                None,
                args.get("confirm").and_then(Value::as_str),
                Some(scope),
            )?;
            Ok(plan_or_done(outcome))
        }
        "set_literature_type" => ops::set_literature_type_scoped(
            &root,
            ACCESS,
            &ops::string_arg(args, "at")?,
            LiteratureType::parse(&ops::string_arg(args, "literature_type")?)?,
            Some(scope),
        ),
        "delete_card" => {
            if args.get("card_id").is_some_and(|value| !value.is_null()) {
                return crate::connection::run_scoped(&root, ACCESS, name, args, scope);
            }
            let into = ops::optional_string(args, "into")?;
            let at = ops::string_arg(args, "at")?;
            let outcome = ops::delete_reviewed_scoped(
                &root,
                ACCESS,
                &at,
                (!into.is_empty()).then_some(into.as_str()),
                args.get("confirm").and_then(Value::as_str),
                optional_plan_hash(args)?,
                Some(scope),
            )?;
            Ok(plan_or_done(outcome))
        }
        "move_card" => {
            let to = ops::optional_string(args, "to")?;
            let before = ops::optional_string(args, "before")?;
            let target = match (to.is_empty(), before.is_empty()) {
                (false, false) => bail!("give either `to` or `before`, not both"),
                (true, true) => bail!("missing string argument `to` or `before`"),
                (false, true) => ops::Target::To(to),
                (true, false) => ops::Target::Before(before),
            };
            let alone = ops::optional_bool(args, "alone")?;
            let at = ops::string_arg(args, "at")?;
            let outcome = ops::move_card_scoped(
                &root,
                ACCESS,
                &at,
                &target,
                alone,
                args.get("confirm").and_then(Value::as_str),
                optional_plan_hash(args)?,
                Some(scope),
            )?;
            Ok(plan_or_done(outcome))
        }
        "move_span" | "delete_span" | "indent" | "outdent" | "reorder" | "relink" => {
            let outcome = ops::tree_tool_scoped(
                &root,
                ACCESS,
                name,
                args,
                args.get("confirm").and_then(Value::as_str),
                optional_plan_hash(args)?,
                Some(scope),
            )?;
            Ok(plan_or_done(outcome))
        }
        "insert_card" => {
            let before = ops::string_arg(args, "before")?;
            args.get("title").context("missing string argument `title`")?;
            let (meta, text) = ops::insert_request(&root, args)?;
            let outcome = ops::insert_card_scoped(
                &root,
                ACCESS,
                &before,
                &meta,
                &text,
                args.get("confirm").and_then(Value::as_str),
                optional_plan_hash(args)?,
                Some(scope),
            )?;
            Ok(plan_or_done(outcome))
        }
        other => bail!("unknown tool `{other}`"),
    }
}

/// A plan that still needs confirmation says so plainly; nothing has changed.
fn plan_or_done(outcome: Outcome) -> Value {
    match outcome {
        Outcome::Confirm { confirm, lines, plan_hash } => {
            let mut value = json!({
                "applied": false,
                "confirm": confirm,
                "plan": lines,
                "next": format!("nothing changed yet; call again with confirm = \"{confirm}\" to apply"),
            });
            if let Some(hash) = plan_hash {
                value["plan_hash"] = json!(hash);
                value["next"] = json!(format!("nothing changed yet; call again with confirm = \"{confirm}\" and this plan_hash to apply exactly this plan"));
            }
            value
        }
        Outcome::Done(mut value) => {
            value["applied"] = json!(true);
            value
        }
    }
}

fn card_read(
    root: &std::path::Path,
    name: &str,
    args: &Value,
    scope: &crate::scope::WriteScope,
) -> Result<Value> {
    if name == "get_card" {
        let at = ops::string_arg(args, "at")?;
        let mut card = crate::read::card(root, &at, term_links_arg(args)?, scope)?;
        if card["type"] == "term" {
            let identity = card["archive_identity"]["id"].clone();
            let revision = card["archive_revision"].clone();
            attach_verified_quotes(root, &identity, &revision, std::slice::from_mut(&mut card))?;
        }
        return Ok(card);
    }
    let addresses = args
        .get("addresses")
        .and_then(Value::as_array)
        .context("missing array argument `addresses`")?
        .iter()
        .map(|v| v.as_str().map(str::to_string).context("each address must be a string"))
        .collect::<Result<Vec<_>>>()?;
    let text = match args
        .get("view")
        .map(|v| v.as_str().context("argument `view` must be full or text"))
        .transpose()?
        .unwrap_or("full")
    {
        "full" => false,
        "text" => true,
        other => bail!("unknown Card view `{other}`; expected full or text"),
    };
    let canonical_links = args.get("canonical_links").map(|value| {
        value.as_bool().context("argument `canonical_links` must be a boolean")
    }).transpose()?.unwrap_or(false);
    let mut result = crate::read::cards(root, &addresses, text, term_links_arg(args)?, canonical_links, scope)?;
    let identity = result["archive_identity"]["id"].clone();
    let revision = result["archive_revision"].clone();
    if let Some(cards) = result["cards"].as_array_mut() {
        attach_verified_quotes(root, &identity, &revision, cards)?;
    }
    Ok(result)
}

// Keep the supplemental read pinned to the same archive revision as the Card projection.
fn attach_verified_quotes(
    root: &std::path::Path,
    identity: &Value,
    revision: &Value,
    cards: &mut [Value],
) -> Result<()> {
    if !cards.iter().any(|card| card["type"] == "term") {
        return Ok(());
    }
    let mut conn = crate::open_existing_db(root)?;
    let tx = conn.transaction()?;
    let archive_id: String = tx.query_row(
        "SELECT value FROM metadata WHERE key = 'archive_id'", [], |row| row.get(0),
    )?;
    if identity.as_str() != Some(archive_id.as_str())
        || revision.as_u64() != Some(crate::link_index::revision(&tx)?)
    {
        bail!("incomplete verified_quotes read: changing archive view");
    }
    let mut stmt = tx.prepare_cached("SELECT row_id FROM cards WHERE location = ?1")?;
    for card in cards.iter_mut().filter(|card| card["type"] == "term") {
        let address = card["address"].as_str().context("missing Term Card address")?;
        let row_id = stmt.query_row([address], |row| row.get(0))?;
        if let Some(quotes) = crate::archive::read_verified_quotes(&tx, row_id)? {
            card["verified_quotes"] = quotes;
        }
    }
    Ok(())
}

/// R0273 (S12, #154): the optional label projection of `get_card`, `get_cards` and `get_tree`. An
/// absent value is the raw read; `raw` states that default; `label` returns the visible prose and
/// makes the reply carry the projection marker.
fn term_links_arg(args: &Value) -> Result<crate::read::TermLinks> {
    match args.get("term_links") {
        None | Some(Value::Null) => Ok(crate::read::TermLinks::Raw),
        Some(Value::String(value)) => match value.as_str() {
            "raw" => Ok(crate::read::TermLinks::Raw),
            "label" => Ok(crate::read::TermLinks::Label),
            other => bail!("unknown term_links value `{other}`; expected raw or label"),
        },
        Some(_) => bail!("argument `term_links` must be a string: raw or label"),
    }
}

fn optional_zone(args: &Value) -> Result<Option<&'static str>> {
    match args.get("zone").and_then(Value::as_str) {
        None => Ok(None),
        // An explicit `all` asks for every Zone, the Connection trees included.
        Some("all") => Ok(Some("all")),
        Some("topic") | Some("topics") => Ok(Some("topic")),
        Some("literature") => Ok(Some("literature")),
        Some("connection") | Some("connections") => Ok(Some("connection")),
        Some(other) => bail!("unknown zone `{other}`; expected topic, literature or connection"),
    }
}

fn tool(
    name: &str,
    title: &str,
    description: &str,
    properties: Value,
    required: &[&str],
    read_only: bool,
    destructive: bool,
) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "title": title,
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "idempotentHint": read_only || matches!(name, "apply_batch" | "store_artifact"),
            "openWorldHint": false,
        },
    })
}

fn tool_definitions() -> Vec<Value> {
    let style_id = json!({"type": "string", "description": "The style's stable ID."});
    let style_binding = json!({"type": ["string", "null"], "description": "Style ID. Omit or pass null to clear the binding."});
    let style_target = json!({"type": "string", "description": "A Location, Citation key, Handle, place bookmark, or live Card ID."});
    let style_name = json!({"type": "string", "description": "The style's name within its Workspace."});
    let style_color = json!({"type": ["string", "null"], "description": "A color in #RRGGBB form."});
    let style_svg = json!({"type": ["string", "null"], "description": "A small monochrome SVG icon made of geometric primitives."});
    let card_style_tool = |name, title, description, binding: &Value| {
        let mut definition = tool(
            name, title, description,
            json!({"at": style_target, "target": style_target, "style_id": binding}),
            &["style_id"], false, false,
        );
        definition["inputSchema"]["anyOf"] = json!([{"required": ["at"]}, {"required": ["target"]}]);
        definition
    };
    let surface_binding = json!({
        "type": ["string", "null"],
        "description": "The surface style's stable ID. Pass null for Plain.",
    });
    let workspace_filter = json!({
        "type": "string",
        "enum": ["human", "agent", "all"],
        "description": "Only this Workspace; omit for both.",
    });
    let at = json!({
        "type": "string",
        "description": "A Card address: a Location such as `3/1|a` or a Citation key such as `Smith2024`.",
    });
    let literature_type = json!({
        "type": "string",
        "enum": ["history", "economics", "mathematics", "others"],
        "description": "What kind of work this is. `others` when omitted at creation.",
    });
    let confirm = json!({
        "type": "string",
        "description": "The confirmation text returned by the plan. Omit it to see the plan without changing anything.",
    });
    let plan_hash = json!({
        "type": "string",
        "description": "The hash returned by the tool's plan. A changed plan is refused as stale.",
    });
    let body = json!({
        "type": "string",
        "description": "Markdown body. Write `[[address]]` to link any Card in either Workspace.",
    });
    let batch_item = json!({
        "type": "object",
        "properties": {
            "op_key": { "type": "string", "pattern": "^[^/]+/[^/]+/[1-9][0-9]*/[^/]+/[^/]+$" },
            "client_ref": { "type": "string", "pattern": "^[A-Za-z0-9_-]{1,64}$" },
            "tool": {
                "type": "string",
                "enum": ["create_topic", "create_literature", "create_successor", "create_connection_card",
                    "edit_card", "move_card", "insert_card", "delete_card", "move_span", "delete_span",
                    "indent", "outdent", "reorder", "relink", "move_placement", "move_coordinate",
                    "reorder_coordinates", "detach_coordinate"],
            },
            "arguments": {
                "type": "object",
                "description": "Batch edit_card takes base_fingerprint or base_receipt. Omit raw base.",
                "not": { "required": ["base"] },
            },
        },
        "required": ["op_key", "client_ref", "tool", "arguments"],
        "additionalProperties": false,
    });
    let facet = |description: &str| {
        json!({
            "type": "string",
            "maxLength": Facet::MAX_CHARS,
            "description": format!(
                "{description} A short label of your choice (at most {} characters), in the Card's language, naming what this part presents in this model (`设定`, `均衡`, `数值例子`, `两种情形`); no fixed list or order.",
                Facet::MAX_CHARS
            ),
        })
    };
    let emphasis = |description: &str| {
        json!({
            "type": "string",
            "enum": ["core", "aside", ""],
            "description": description,
        })
    };
    let level = |description: &str| {
        json!({
            "type": "string",
            "enum": ["concept", "formal", "empirical", "line", "topic", "field", "register", ""],
            "description": description,
        })
    };
    let form = |description: &str| {
        json!({
            "type": "string",
            "enum": ["theory", "definition", "axiom", "theorem", "proposition", "lemma", "corollary", ""],
            "description": description,
        })
    };
    let card_type = |description: &str| {
        json!({
            "type": "string",
            "enum": ["idea", "event", "finding", "model", "hub", "term", "cited"],
            "description": description,
        })
    };
    let verified_quotes = json!({
        "type": "array",
        "description": "Compiler-verified book quote provenance for this Term Card. On edit, omit to retain eligible records or pass [] to clear.",
        "items": {
            "type": "object",
            "properties": {
                "quote": {"type": "string", "minLength": 1},
                "section": {"type": "string", "minLength": 1},
                "source_sha256": {"type": "string", "pattern": "^[0-9a-fA-F]{64}$"}
            },
            "required": ["quote", "section", "source_sha256"],
            "additionalProperties": false
        }
    });
    let term = |description: &str| {
        json!({
            "type": ["string", "null"],
            "description": description,
            "maxLength": crate::term::MAX_NAME_CHARS,
        })
    };
    let limit =
        |description: &str| json!({ "type": "integer", "minimum": 1, "description": description });
    // R0273/R0275 (S12, #154): the one optional read projection. `raw` is the default; `label`
    // returns the visible prose a reader sees and marks the reply, so projected text is never
    // mistaken for an edit base or a fingerprint input.
    let term_links = || {
        json!({
            "type": "string",
            "enum": ["raw", "label"],
            "default": "raw",
            "description": "`raw` (default) keeps the authored Term-link macros; `label` returns the visible prose and marks the reply with `term_links: \"label\"`. Projected text is never an edit base or a fingerprint input.",
        })
    };
    let entry_offset = json!({
        "type": "integer",
        "minimum": 0,
        "description": "Skip this many flattened register entries (default 0).",
    });
    let entry_limit = json!({
        "type": "integer",
        "minimum": 1,
        "maximum": 1000,
        "description": "Most flattened register entries to return (default 200, maximum 1000).",
    });
    let hub_limits = json!({
        "max_groups": limit("Most groups a hub may hold (default 7)."),
        "max_lines": limit("Most member lines a hub may hold (default 25)."),
        "min_reason": limit("Fewest characters of a line's reason (default 8)."),
        "topic_min": limit("Cards in a Topic tree that require a topic hub (default 7)."),
        "line_min": limit("Cards in a branch that require a line hub (default 12)."),
        "neighbour_links": limit("Links between two trees that make them neighbours (default 3)."),
    });
    vec![
        tool(
            "list_workspaces",
            "List workspaces",
            "List the human and agent Workspaces with their Topic and Literature Zones, Card counts, and your access (the human Workspace is read-only).",
            json!({}),
            &[],
            true,
            false,
        ),
        tool(
            "list_trees",
            "List trees",
            "List tree roots (Topics and Literature Cards) with their Workspace, Zone, title, size, how many Event Cards, Finding Cards, and models each holds, and `locked` (whether an active Tree Lock governs that tree).",
            json!({
                "workspace": workspace_filter,
                "zone": { "type": "string", "enum": ["topic", "literature", "connection", "all"], "description": "Only this Zone; omit for both Topic and Literature trees. `connection` lists the Connection trees (`~n`) here too." },
            }),
            &[],
            true,
            false,
        ),
        tool(
            "get_tree",
            "Get tree",
            "Every Card of one tree, root first, with its type (idea, event, finding, model, hub, term), edge (root, direct, side), parent, excerpt, Links, and the Card's active Lock facts (`lock`, `pinned_by`). `links` keeps every authored target; `kinds` names only the announced relations (a plain reference and a Term use are left out), and `term_use_targets` names the targets this Card reaches with a Term use, so a graph view can omit those edges by default without losing the Card or its ordinary relations. With `bodies: true`, also each body, stored text and BibTeX; pass `term_links: \"label\"` with it to read the visible prose a Term link shows instead of the authored macro, marked in the reply.",
            json!({ "tree": { "type": "string", "description": "A tree id (Topic number or Citation key) or any address in the tree." },"bodies":{"type":"boolean","description":"Include complete body, stored text and BibTeX in each summary."},"term_links":term_links() }),
            &["tree"],
            true,
            false,
        ),
        tool(
            "export_titles",
            "Export titles",
            "Read titles in one selected-text pass, filtered by Tree, Workspace and Zone. Each row carries the live `card_id` when available, `restatement` when the Card holds the derived navigation role of an accepted restatement entry (a `## 同述入口` section), and its active Lock facts (`lock`, `pinned_by`). Model rows include `level`, null when unclassified. Returns the count and archive revision without Card bodies.",
            json!({"tree":{"type":"string","description":"Select the root and Cards filed in this tree."},"workspace":workspace_filter,"zone":{"type":"string","enum":["topic","literature","connection","all"]}}),
            &[],
            true,
            false,
        ),
        tool(
            "book_audit_edges",
            "Read book audit edges",
            "Read live Links incident to a tree or extra addresses, with canonical endpoints and the first non-Term relation kind. Returns external endpoint metadata at one archive revision and identity. By default, also returns workspace facts such as Literature structure candidates and inbound sources for agent Cards outside Literature trees. Includes no Card bodies.",
            json!({
                "tree": {"type": "string", "minLength": 1},
                "extra_addresses": {"type": "array", "items": {"type": "string"}},
                "include_workspace_facts": {
                    "type": "boolean",
                    "default": true,
                    "description": "Include archive-wide audit facts. Set false to return only incident edges and external endpoints with workspace_facts_omitted set to true."
                }
            }),
            &["tree"],
            true,
            false,
        ),
        tool(
            "get_card",
            "Get card",
            "Read one Card: its title, Markdown body, stored text, type (idea, event, finding, model, hub, term, or cited), Model facet, BibTeX, Workspace, whether you may change it, neighbors, and Links in and out. The body and stored text keep the authored Term-link macros by default; `term_links: \"label\"` returns the visible prose a Term link shows and marks the reply. `restatement` is the derived navigation role of an accepted restatement entry (a `## 同述入口` section, never a stored field), and `statement_fingerprint` is the exact authored statement hash: line endings, outer whitespace and separately labelled source lines are ignored, while formulas, values, signs, variables, negation, assumptions and scope are kept (a Term macro reads as its visible label). A Model Card or Model part also reports `model`: its model's structure. `lock` is `null` or `{lock_id, tree, since}`, where `tree` is the Locked tree's root address; `pinned_by` lists the sorted, deduplicated roots of the active Locks whose Cards link this one; `writable` is this agent's Workspace permission and no active Lock, so a pinned target stays writable while a Locked member does not.",
            json!({ "at": at, "term_links": term_links() }),
            &["at"],
            true,
            false,
        ),
        tool(
            "get_cards",
            "Get cards",
            "Read ordered Card addresses, Handles, Coordinate paths, or place: bookmarks in one archive revision. Each found row carries its requested spelling, canonical address, Card id, Home Tree, and the Coordinate id when the request names an occurrence. Missing and removed Coordinates have their own details. The full view includes model, hub and navigation facts. The text view includes authored targets, announced Relation kinds, and Term-use targets. Both views include restatement, statement_fingerprint, lock, pinned_by and writable. The default retains authored Term links. Pass term_links: \"label\" for visible prose in body, text and excerpts. archive_identity identifies the archive even with an empty address list.",
            json!({"addresses":{"type":"array","items":{"type":"string"},"maxItems":200},"view":{"type":"string","enum":["full","text"],"default":"full"},"term_links":term_links(),"canonical_links":{"type":"boolean","default":false,"description":"Resolve Link targets to canonical addresses in the text view."}}),
            &["addresses"],
            true,
            false,
        ),
        tool(
            "get_model",
            "Get model",
            "Read a whole model from its Model Card or any of its Model parts: `models` (every model the Card belongs to; the first is shown); the Model Card; its parts, in the order the Model Card names them and then in filing order, with their facets, emphasis, and bodies, whether each is filed under the Model Card or joined by its Link (`filed`), and the other models it serves (`also`); the `relations` between parts (each Link from one part to another, with its `kind` (rests-on, illustrates, contrasts, relaxes, corresponds, objects, or refers) and the sentence that makes it); the `loose` parts in no relation; the `neighbours`, Links between the model and Cards outside it either way, with kind and sentence; how many outside Cards discuss it; and `issues` (a part that belongs to no model). `level` is the Model Card's elaboration level (concept, formal, or null), and `build` gives the build order, the Derivation chains (`chains`: each run of Derivation parts with the members `after` and `before` it), and the faults (`closure`, `reach_in` (a rests-on Link into a part of another mathematical unit), `forward`, `unanchored`, `import_target` (an `**引入**` line that names no part of another model), `import_cycle` (an imported block that rests on this model), and for a concept model `beyond_level`); `cited` lists the cited premises (rests-on Links to the Model Card of a mathematical unit, or to the book's notation table), which are no fault; `tolerated` lists premises of shared parts that stay in their home model (a `单卡` import leaves them; `整块` brings them in), and `false_share` the Links from the Model Card outside `结构` and `**引入**` that still make another model's part a member. `imports` lists each `**引入**` line (root, title, mode `card`/`block`/`model`, home, members, closure, interface: its result and notation Cards) and each legacy （共用） share; `lent` (on a home model) lists the Model Cards that import its blocks. Each build-order entry of a shared part names its `import` (or `legacy`), and a closure Card carries `premise`. `blocks` gives one `shared` block per import. `form` is the Math form; `math` is the unit report (labels, tiers, core, crux, budget, faults, theories, load, building_block, used_by, and `study`: the stations of Learn mode) or, for a Theory Card, the theory report (units in dependency order with weight and load, main_results, objects, cycle, forward, tools, users, faults, and study passes).",
            json!({ "at": at }),
            &["at"],
            true,
            false,
        ),
        tool(
            "get_tree_models",
            "Get tree models",
            "Read Model Cards, mathematical units, and theories at one archive revision. Omit `heads` or pass an empty list for all Model heads filed in `tree` in reading order. Explicit heads are resolved in request order and unavailable heads are listed in `missing`. Each entry has the same report and bodies as `get_model`. Set `include_bodies` for an additional `head_cards` map with the authored Card text, Link facts and active Lock facts. Pass `expected_archive_revision` to refuse a changing view.",
            json!({
                "tree":{"type":"string","description":"Citation key or Topic tree id."},
                "heads":{"type":"array","items":{"type":"string"}},
                "include_bodies":{"type":"boolean","default":false},
                "expected_archive_revision":{"type":"integer"},
            }),
            &["tree"],
            true,
            false,
        ),
        tool(
            "get_hub",
            "Get hub",
            "Read one Hub Card as a hub: its `level` (line, topic, field, register), `anchor` (the Card it is filed under), `groups`, and `lines` (each member with its group, title, type, tree, Relation kind, and reason); its `lower` and `upper` hubs; how many Cards its range holds; its `faults` (level, anchor-title, oversize, flat, bare, broken, shape, empty, duplicate-target, upward, cycle, unanchored, duplicate, unlisted, isolated); and the advice: `mirror` (it only repeats its own tree in address order), `candidates` (Cards of its range that link two or more members but are in no line), `unreached` (Cards of its range that no hub reaches, directly or through a Card above them), and `one_book` (a topic hub whose members carry one book's source evidence while an accepted register term links a member to a treatment of the same subject sourced from another book that the hub lists nowhere; `one_book.sources` is the hub's own evidence, empty when unknown; `one_book.candidates` names each such treatment with its address, `term`, `member`, and the `source` it adds; `one_book.unknown` names a treatment whose source evidence this read cannot see. It is advice only and null for a hub that is not a topic hub or a read without evidence). On a register its `词条` rows are checked by their own grammar (`shape`, `empty`, `oversize` above three Links, `duplicate-target`, one `broken` per missing target, and one `ambiguous` per term label written with different destinations) and it adds the flattened `entries` projection of `get_register` (every target of every term, the declared `词条分册` parts with their accepted labels, `duplicates`, bounded target bodies, `entry_total`, `entry_next_offset`, `complete`, `archive_revision`, `archive_identity`); the register's `faults` list then holds both the hub policy's own checks and the entry projection's faults, with a row fault both check listed once. `entry_offset` and `entry_limit` page that projection only and never truncate the hub report. The limits may be set per call.",
            {
                let mut properties = hub_limits.clone();
                properties["at"] = at.clone();
                properties["entry_offset"] = entry_offset.clone();
                properties["entry_limit"] = entry_limit.clone();
                properties
            },
            &["at"],
            true,
            false,
        ),
        tool(
            "list_hubs",
            "List hubs",
            "The hub graph of a Workspace: every Hub Card with its level, tree, line count, upper and lower hubs, fault names, `mirror`, and unreached count; `counts` per level; `entries`: each Topic body's `## 入口` section (one to three entry Links with what each adds) with its `tree`, `card`, `entries`, `valid`, and the `fault` that keeps the requirement standing (`entry-shape`, `entry-target`, `entry-bare`); and `missing`: the hubs the policy requires but the Workspace lacks (a topic hub for a Topic tree of `topic_min` or more Cards, a line hub at the first Card of a branch of `line_min` or more Cards or with 2 or more Model Cards, and one register per Workspace that holds hubs). An accepted, valid entry section satisfies the topic-hub requirement, so such a tree is not reported missing; a removed or broken section returns the advice and its fault is named on the missing row. Pass the limits a run chose to check against them.",
            {
                let mut properties = hub_limits.clone();
                properties["workspace"] = workspace_filter.clone();
                properties
            },
            &[],
            true,
            false,
        ),
        tool(
            "get_register",
            "Get register",
            "Read the concept register of one Workspace: the Hub Card of level `register` and its accepted `entries`, one per term row of the `词条` section (or the older `关键词` section). Each entry names its `term`, its origin (`card`, `line`, and the declared `part` when it lives in one), every one of its one to three `targets` (address, title, type, Workspace, `exists`, and the bounded authored `body` with `body_chars`, `body_lines`, `body_truncated`), whether it is `complete`, and its `faults`. The view also carries the declared `parts` (each with the accepted initial range its `词条分册` row states, its address, title, `place`, and row count), `duplicates` (a row an earlier equivalent row already serves, left behind by an interrupted publication and counted once), the register's own `faults` (a row fault; a part fault: `part-place`, `part-missing`, `part-hub`, `part-duplicate`, `part-nested`, or `part-unlisted`; a `part-label` fault when a declaration states no accepted range; one `ambiguous` fault when one term label is written with different destinations, where every destination stays its own entry and no sense is chosen; a restatement fault whose `kind` is `malformed`, `self`, `missing`, `workspace`, `not-substantive`, `chain` or `cycle`), `complete`, `terms_by_card` (which terms name each target), the confirmed `restatements` (`## 同述入口` entries, each naming its `entry`, its `substantive` Card and the `terminal` it holds, with `title`), the `bounds` of the body projection, and the `archive_revision`/`archive_identity` it was read at. Pass `at` to name one Card: `terms_at` echoes it and `terms` lists every accepted term that Card carries, from the register rows that name it and from the terms its own substantive title and prose state (not a `来源` line, a navigation list, a Hub Card, a tree root, or a register part); a scoped label is matched whole. `entry_offset` and `entry_limit` page the entries (default 200, maximum 1000); `entry_next_offset` is null on the last page. A Workspace with no register answers `register_missing: true` with no entries, not an error; two registers are reported, never chosen between.",
            {
                let mut properties = serde_json::Map::new();
                properties.insert(
                    "workspace".to_string(),
                    json!({
                        "type": "string",
                        "enum": ["human", "agent"],
                        "description": "The Workspace whose register to read.",
                    }),
                );
                properties.insert("entry_offset".to_string(), entry_offset.clone());
                properties.insert("entry_limit".to_string(), entry_limit.clone());
                properties.insert(
                    "at".to_string(),
                    json!({
                        "type": "string",
                        "description": "One Card address to name the accepted terms it carries: `terms_at` echoes it and `terms` lists the register rows that name it plus the accepted terms its own substantive title and prose state, in register order. A navigation Card (a Hub Card, a tree root, the register, or one of its parts) or a `来源` line and a `邻近`/`入口`/`词条` list adds no term.",
                    }),
                );
                Value::Object(properties)
            },
            &["workspace"],
            true,
            false,
        ),
        tool(
            "get_cited",
            "Get cited works",
            "Read the computed structure of one Cited list (the works a book cites): `rows` (the list body's five-column table `编号`, `文献`, `年份`, `引用处`, `关系` in source order, each with the `card` that states it), `cards` (the list's immediate Side successors of type `cited` in order, each with its address, title, the `row` it states by order and the row its source line `参考文献第 n 条` names), `unfiled` `cited` Cards of the list's subtree, the `faults` (`cited_unfiled`, `cited_row_without_card`, `cited_card_without_row`, `cited_row_mismatch`), `coverage` (rows, cards, missing), and the `archive_revision`/`archive_identity` it was read at. A Cited list Card is a `cited` Card whose parent is not one; the roles are computed, never stored. `at` names a Cited list, any Card under one, or a tree that holds exactly one Cited list.",
            json!({
                "at": {
                    "type": "string",
                    "description": "A Cited list address, any Card under one, or a tree that holds exactly one Cited list.",
                },
            }),
            &["at"],
            true,
            false,
        ),
        tool(
            "get_terms",
            "Get terms",
            "Read the computed structure of one Term list: `rows` (the list body's four-column table in source order, each with its `term`, `avoid`, `meaning`, `defined`, the `heads` that publish it by exact spelling, and `published`), `row_duplicates` (raw rows whose names are the same exactly or only in case, which the compatibility table reader would fold into one row and a publication must resolve first), `heads` (each with its address, exact `term`, title, wire `role` `card`, the `parts` it continues and its `uses` count), `parts` (each with the `head` it continues), `unfiled` Cards of the list's subtree, `uses` (each stored Term use: source, title, target, authored label, occurrence count), the structure `faults` (the seven placement and coverage faults `term_unfiled`, `term_duplicate`, `term_row_without_card`, `term_card_without_row`, `term_part_name`, `term_label_mismatch`, `term_link_target`, plus the T8 table-shape faults `extra_column` for a row wider than the four columns and `hidden_comment` for an HTML comment in the list body; the coverage faults carry their `rule` `T8`, the others name their own fault), `coverage` (rows, raw_rows, published, missing, heads, parts, unfiled, uses), and the `archive_revision`/`archive_identity` it was read at. A role is computed from the Card type, its exact name and its placement; nothing stores it. `at` names a Term list, any Card under one, or a tree that holds exactly one Term list; a tree with several lists is refused by name, never silently read as the first. The read is whole and takes no page bound.",
            json!({
                "at": {
                    "type": "string",
                    "description": "A Term list address, any Card under one, or a tree that holds exactly one Term list.",
                },
            }),
            &["at"],
            true,
            false,
        ),
        tool(
            "ask_box",
            "Ask the box",
            "Gather an explained, bounded Spread proposal from one question, without saving it. The question is matched against the accepted register terms of the selected Workspaces (a scoped label is matched whole; a bare word that states several accepted scoped senses exposes every sense and names itself in `ambiguous_terms`); when no accepted term matches, a small character-bigram overlap against titles and model names seeds the set and the `fallback` says the match is low confidence. From at most six matched terms and twelve distinct entry Cards it walks at most two authored semantic steps in either direction, at most 200 substantive Cards and 1,000 examined Links, and keeps each Link's own from/to direction and Relation kind, so an inbound rests-on stays the neighbour's claim. Generated Reverse links, `来源`/`出处` locators, `邻近`/`入口`/`词条`/`词条分册`/`同述入口` navigation, Hub and Structure member lists, Broken links and source tree roots are never walked; a Hub Card an entry row names supplies its members as entries. The reply holds the best entry Card and up to `limit` explained Cards, each with the term or exact path that justifies it, the term/origin evidence, its authored fingerprint, and the `threads` between selected Cards (authored Links only; a plain reference stays `refers`). `sparse` is true below five justified Cards and zero Cards is a valid answer; `truncated` is true when a bound was reached, and `counts`/`bounds`/`excluded` report the work and the cut. `registers` and `faults` name a missing or duplicate register and every register row that supplied no evidence. The proposal also carries the `archive_revision` and `archive_identity` it was read at. Read-only: it starts no model, writes no Card and saves no Spread.",
            json!({
                "question": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": 512,
                    "description": "The question, at most 512 characters. It is matched against accepted register terms; no model translates it into hidden synonyms.",
                },
                "workspace": workspace_filter,
                "limit": {
                    "type": "integer",
                    "minimum": 5,
                    "maximum": 9,
                    "description": "How many Cards the proposal holds (5 to 9, default 7); a size outside the range is clamped to it.",
                },
            }),
            &["question"],
            true,
            false,
        ),
        tool(
            "search_cards",
            "Search cards",
            "Case-insensitive full-text search over Card addresses, titles, and bodies. Each result names the Card's type and its active Lock facts (`lock`, `pinned_by`); retrieval and ranking are unchanged. With `type` or `form`, only Cards of that type or Math form match, and `query` may be empty or left out to list every Card of it (the existing listing, in every mode). `mode: entry` ranks ways in first, exactly as the GUI's search does: an exact address, a matching register term and its entry Cards, a matching hub member line and the Card it opens, a matching model head, a matching Card title, then a matching authored body. Inside a tier, exact matches precede prefixes and partial hits, the current lexical score orders the rest, and natural address order breaks the final tie. Each row keeps the summary fields and adds `role` (`entry`, `member`, or `hit`), `rank_tier` (1 to 6), `matched_term` or `matched_line`, `reason`, the navigation `origin`, and the term's surviving `entry_targets`. A confirmed restatement is one row: an accepted `## 同述入口` entry and the substantive Card it names, or two Idea Cards whose exact statement fingerprints are equal (line endings, outer whitespace and a separately labelled source line ignored; formulas, values, signs, variables, negation, assumptions and scope kept; a Model part, Event Card or Finding Card never folds on an equal body, because its facet, labels or source are part of its meaning). That row reports `representative` (the canonical substantive Card), `folded` (how many matching rows it replaces), `members` (every member with its `role`, whether it is an `entry` or `substantive` statement, `matched`, `kept`, `canonical`), and `member_total`; a row in no confirmed group reports `members: null`. `total` counts matching Cards, `row_total` counts rows after folding and before the page limit, and `folded_total` names the difference. `registers`, `register_missing`, `register_faults`, `bounds`, `scanned`, and `archive_fingerprint` state the evidence and the bounded work. A search starts no model. An omitted `mode` is `plain`, the existing lexical order and result shape.",
            json!({
                "query": { "type": "string", "description": "Text to find; required unless `type` or `form` is given." },
                "mode": { "type": "string", "enum": ["plain", "entry"], "description": "`plain` (default) keeps the existing lexical order; `entry` ranks register terms and hub ways in before ordinary title and body hits." },
                "type": card_type("Only Cards of this type: idea, event (Event Cards), finding (Finding Cards), model (Model Cards), hub (Hub Cards), or term (Term Cards)."),
                "form": form("Only Model Cards of this Math form: theory (Theory Cards) or a unit (definition, axiom, theorem, proposition, lemma, corollary)."),
                "workspace": workspace_filter,
                "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "Default 30." },
            }),
            &[],
            true,
            false,
        ),
        tool(
            "list_links",
            "List links",
            "Distinct Links by source and authored target, with the Workspace at each end. Filtered and paged reads include archive_identity. Target-scoped and paged reads also include the current Card identity at each end. A Term use carries kind and label. Use cross_only to see how the two Workspaces connect.",
            json!({
                "workspace": workspace_filter,
                "cross_only": { "type": "boolean" },
                "cross_workspace_only": { "type": "boolean", "description": "Alias for cross_only." },
                "targets": {
                    "type": "array", "items": { "type": "string" },
                    "description": "Limit to these target addresses or Handles, including their equivalent spellings."
                },
                "cursor": {
                    "type": "string",
                    "description": "Continue from the previous page's next_cursor using the same filters."
                },
                "limit": { "type": "integer", "minimum": 1, "description": "Maximum Links per page." },
            }),
            &[],
            true,
            false,
        ),
        tool(
            "export_corpus",
            "Export a corpus page",
            "Read one bounded page of the link or bridge corpus.",
            json!({
                "profile": {"type":"string","enum":["link_corpus","bridge_corpus"]},
                "cursor": {"type":["string","null"]},
                "max_rows": {"type":"integer"},
                "max_bytes": {"type":"integer"},
            }),
            &["profile"],
            true,
            false,
        ),
        tool(
            "book_card_audit_inputs",
            "Read book Card audit inputs",
            "Read the Card inputs for a book or group audit.",
            json!({
                "tree": {"type":"string"},
                "scope": {"type":"string","enum":["book","group"]},
                "declared_addresses": {"type":"array","items":{"type":"string"}},
                "include_orphan_context": {"type":"boolean"},
            }),
            &["tree"],
            true,
            false,
        ),
        tool(
            "list_broken_links",
            "List broken links",
            "Links whose target Card no longer exists, and Term uses whose target row is not a Term head. A Term row carries the authored `label` and `reason` (`missing` or `not_head`).",
            json!({
                "workspace": workspace_filter,
                "tree": {"type":"string"},
                "sources": {"type":"array","items":{"type":"string"}},
            }),
            &[],
            true,
            false,
        ),
        {
            let mut batch = tool(
                "apply_batch",
                "Apply identified Card writes",
                "Atomically apply 1–64 ordered Topic/Literature/Connection/successor creates or content/type edits, with at most 1 MiB of authored input including nested paragraph text. Stable op_key: run/unit/positive-plan-revision/step/stable-item; no attempt component. A later item can use @@client_ref from an earlier new or replayed result. A `create_successor` item may pass `before` with `kind` `side` to take the place of that Side child, shifting it and every later Side successor one label on in the same transaction. Edits require exactly one authored base_fingerprint or same-Card base_receipt, excluding generated Reverse links. An edit may instead of body/metadata supply owned_paragraph {text, replaces_receipt?, adopt_legacy?}: append or replace exactly the named receipt's single paragraph; explicit legacy adoption requires one exact existing span. Matching keys replay original allocated results; changed content or reference bindings conflict. One failed unseen item rolls back every unseen write and receipt. preview:true validates the same transaction and returns complete draft Cards/paragraph facts, then rolls back all changes; a preview is never a commit receipt. A preview simulates each item in its own savepoint, so a Tree Lock or blocking Card-check refusal answers complete:false with every independently refused item in refusals and its dependents in blocked, while the other items still simulate; a real batch names its first blocking item instead. Ordinary validation failures still fail the whole request. Agent Access and ordinary Card/model/Link/artifact validators apply. Destructive operations retain their separate confirmation path. Tree and Coordinate operations (move_card, insert_card, delete_card, move_placement, move_coordinate, reorder_coordinates, detach_coordinate) are items too: in a batch that holds one, every literal Filing address names the Card that held it when the batch started and follows it through earlier items' moves (a Card an earlier item deleted answers card_deleted_in_batch); move_card names its destination by a Card with exactly one of after (becomes its Direct successor), side_of (its next Side successor) or before (takes its place), never to; delete_card takes at or card_id. Such a batch is confirmed by the plan, not by a word: preview returns plan (moved, deleted, links_that_will_break, link_macros_rewritten, in start addresses) and plan_hash; a real call without confirm answers {applied:false, confirm:plan_hash, plan} and writes nothing; with confirm equal to that hash it commits and answers applied:true with the plan; a changed archive or item list answers plan_changed. It renames or deletes at most 2000 Cards, Reverse links refresh once for the whole batch, it replays completely or not at all, and tree/coordinate structural operations are not accepted in preview_items.",
                json!({"confirm":{"type":"string","description":"For a batch with a tree operation: the plan_hash its preview (or an unconfirmed call) returned. Without it such a batch only returns its plan."},"preview":{"type":"boolean","description":"Validate and return the transaction draft, then roll back all Cards, receipts, allocation and index changes. No write is applied; Tree Lock, Card-check, Write scope (scope_refused) and Topic title (topic_exists) refusals are aggregated with complete:false, refusals and blocked items."},"lean":{"type":"boolean","description":"With preview:true only: answer each result as its identity and address alone, with no Card or paragraph projections, so a large plan's scan stays inside the reply bound."},"items":{"type":"array","minItems":1,"maxItems":64,"items":batch_item},"preview_items":{"type":"array","minItems":1,"maxItems":1024,"items":batch_item,"description":"Read-only complete sequence, exclusive with items and requiring preview:true. At most 8 MiB authored input. Numeric client_ref equals the zero-based sequence index; references to earlier chunks bind exactly as the thin client's 64-item/1-MiB writes. Tree Lock and Card-check refusals aggregate across chunk boundaries. All simulated changes roll back."}}),
                &[],
                false,
                false,
            );
            batch["inputSchema"]["properties"]["restrict_allow"] = json!({
                "type":"array",
                "items":{"type":"string"},
                "description":"Allow new edit_card items only for these live Card IDs, within the session's Write scope. An empty list permits only receipt replays."
            });
            batch["inputSchema"]["oneOf"] = json!([{"required":["items"],"not":{"required":["preview_items"]}},{"required":["preview","preview_items"],"properties":{"preview":{"const":true}},"not":{"required":["items"]}}]);
            batch
        },
        tool(
            "create_topic",
            "Create topic",
            "Start a new Topic tree in the agent Workspace's Topic Zone. Returns the new Topic Location, such as `7/0`.",
            json!({
                "title": { "type": "string", "description": "The Topic name (one line)." },
                "body": { "type": "string", "description": "A short description in Markdown." },
                "workspace": { "type": "string", "enum": ["agent"], "description": "Always the agent Workspace." },
            }),
            &["title"],
            false,
            false,
        ),
        tool(
            "create_literature",
            "Create literature card",
            "Start a new Literature tree in the agent Workspace's Literature Zone from one BibTeX entry. Its entry key becomes the Citation key and its `title` field the Card title.",
            json!({
                "bibtex": { "type": "string", "description": "Exactly one BibTeX entry with a title field, e.g. `@book{Smith2024, title = {Example}}`." },
                "body": body,
                "workspace": { "type": "string", "enum": ["agent"], "description": "Always the agent Workspace." },
                "literature_type": literature_type,
            }),
            &["bibtex"],
            false,
            false,
        ),
        tool(
            "create_successor",
            "Create successor card",
            "Add a Card to an agent tree after the Card at `at`: a direct successor continues the line (`3/1` -> `3/2`), a side successor branches (`3/1` -> `3/1|a`; not from a tree root). Set `type` to `event` for an Event Card (one real-world event), `finding` for a Finding Card (one empirical result from a source), `model` for a Model Card (one whole model), `hub` for a Hub Card (a way into one subject), or `term` for a Term Card (one term's explanation, with its exact `term` name; a named Term Card is a head only as an immediate Side successor of a Term list). With `kind` `side`, `before` files the new Card in the place of that Side child: it takes that sibling's label, and that sibling and every later Side successor of `at` move one label on with their whole subtrees (the reply's `moved` map lists every new address), so a list keeps its order when a row is added between published rows. Set `facet` to make a Model part: a Model Card presenting one part of a model. It belongs to the Model Card it is filed under, if any, and to every Model Card that links it, so it may be filed wherever it first connects; `emphasis` marks it `core` or `aside`. A Model Card (type model, no facet) may carry its model's elaboration `level`.",
            json!({
                "at": at,
                "kind": { "type": "string", "enum": ["direct", "side"], "description": "Default direct." },
                "before": { "type": "string", "description": "For `kind` side: the immediate Side successor of `at` whose place the new Card takes; it and every later Side successor move one label on. Needs `kind` side; with a Direct successor the new Card takes the next place after `at`." },
                "title": { "type": "string", "description": "The Card title (one line)." },
                "body": body,
                "type": card_type("The Card type: idea (default), event, finding, model, hub, term, or cited."),
                "facet": facet("Make the new Card a Model part presenting this facet of its model (implies type model)."),
                "emphasis": emphasis("For a Model part: core (the heart of the model, what a reader must see first) or aside (detail a reader may skip); omit for a regular part."),
                "term": term("For a Term Card (type term): its exact term name, one line of at most 40 characters. Omit or null for a candidate Term list."),
                "verified_quotes": verified_quotes,
                "level": level("For a Model Card (type model, no facet): concept (level 1, a concept model: stated in words, no Derivation parts), formal (level 2, a formal model: self-sufficient, with a derivation and Derivation parts), or empirical (level 3, an empirical model: estimated from data, its parts in the empirical roles 数据/设计/规格/估计/检验 read from their facet prefixes); omit when not yet decided. For a Hub Card (type hub): line, topic, field, or register."),
                "form": form("For a Model Card (type model, no facet) that states a mathematical unit: definition, axiom, theorem, proposition, lemma, or corollary; or theory for a Theory Card, the way into one theory. Omit for an ordinary model."),
            }),
            &["at", "title"],
            false,
            false,
        ),
        tool(
            "edit_card",
            "Edit card",
            "Change an agent Card. Pass `title` and/or `body` to replace just those parts, or `text` for the whole Markdown document (`# Title` then the body). Pass `type` to make a Regular Card an Idea, Event, Finding, Model, Hub, Term, or Cited Card, `facet` to make a Model Card a Model part or rename its facet (an empty `facet` makes it a Model Card again), `emphasis` to mark a part core or aside (empty for regular), `level` to set a Model Card's elaboration level (concept, formal or empirical; empty for none), and `form` to set the mathematical unit a Model Card states (theory, definition, axiom, theorem, proposition, lemma, corollary; empty for none); each may be given alone. Reverse links are regenerated automatically.",
            json!({
                "at": at,
                "title": { "type": "string", "description": "New title (not for Literature Cards)." },
                "body": body,
                "type": card_type("New Card type: idea, event, finding, model, hub, term, or cited (event, finding, model, hub, term, and cited only for Regular Cards)."),
                "facet": facet("New Model facet (implies type model); empty for none."),
                "emphasis": emphasis("New emphasis of a Model part: core, aside, or empty for a regular part."),
                "term": term("New exact term name of a Term Card; null or an empty string clears it, and a type change away from term clears it. Omit to keep it."),
                "verified_quotes": verified_quotes,
                "level": level("New elaboration level of a Model Card (concept, formal or empirical), or new hub level of a Hub Card (line, topic, field, or register); empty for none."),
                "form": form("New Math form of a Model Card: theory, definition, axiom, theorem, proposition, lemma, or corollary; empty for none."),
                "text": { "type": "string", "description": "The whole Card Markdown; overrides title and body." },
                "base": { "type": "string", "description": "The stored text you read; refuse the edit if the Card changed since." },
            }),
            &["at"],
            false,
            false,
        ),
        tool(
            "edit_literature_metadata",
            "Edit literature metadata",
            "Replace the BibTeX of an agent Literature Card. A new entry key renames the whole Literature tree and rewrites Links to it, so it first returns a plan to confirm with `move`.",
            json!({ "at": at, "bibtex": { "type": "string" }, "confirm": confirm }),
            &["at", "bibtex"],
            false,
            true,
        ),
        tool(
            "set_literature_type",
            "Set literature type",
            "Change what kind of work an agent Literature Card is: `history`, `economics`, `mathematics`, or `others`. It changes no Card text and works on a locked tree. `list_trees` and `get_card` report it; a Card nothing has declared reads as `others`.",
            json!({ "at": at, "literature_type": literature_type }),
            &["at", "literature_type"],
            false,
            false,
        ),
        tool(
            "list_card_styles", "List Card styles",
            "List style definitions and their Card and Tree usage counts.",
            json!({"workspace": workspace_filter}), &[], true, false,
        ),
        tool(
            "create_card_style", "Create Card style",
            "Create a named style in the agent Workspace. Supply a fill, edge, or SVG.",
            json!({"workspace": {"type": ["string", "null"], "enum": ["agent", null], "default": "agent"},
                   "name": style_name, "fill": style_color, "edge": style_color, "svg": style_svg}),
            &["name"], false, false,
        ),
        tool(
            "update_card_style", "Update Card style",
            "Replace an agent style definition. Omitted optional fields are cleared.",
            json!({"style_id": style_id, "name": style_name, "fill": style_color, "edge": style_color, "svg": style_svg}),
            &["style_id", "name"], false, false,
        ),
        tool(
            "delete_card_style", "Delete Card style",
            "Delete an agent style definition and clear all of its bindings.",
            json!({"style_id": style_id}), &["style_id"], false, true,
        ),
        card_style_tool(
            "add_card_style", "Add Card style",
            "Add a pure icon, a tinted seal, or a surface to a live agent Card. Supply at or its alias target. A Card can have one surface.",
            &style_id,
        ),
        card_style_tool(
            "remove_card_style", "Remove Card style",
            "Remove one style from a live agent Card. Supply at or its alias target.",
            &style_id,
        ),
        card_style_tool(
            "set_card_surface", "Set Card surface",
            "Replace the surface of a live agent Card or pass null for Plain. Supply at or its alias target.",
            &surface_binding,
        ),
        tool(
            "set_tree_style", "Set Tree style",
            "Set or clear the style of an agent Tree.",
            json!({"tree": {"type": "string", "description": "Tree key, Handle, or Tree ID."}, "style_id": style_binding}),
            &["tree"], false, false,
        ),
        tool(
            "delete_card",
            "Delete card",
            "Delete an agent Card. Use exactly one of `at` for the legacy subtree delete or `card_id` for an identity delete. Deleting a non-root Card by identity preserves its filed descendants. The plan lists incoming Links that would break. Use `into` to redirect those Links to a surviving Card. Review the plan and return its confirmation word and plan_hash. An identity delete confirmation also requires the plan's expected_revision.",
            json!({
                "at": { "type": "string", "description": "Card address for legacy deletion of the Card and its successors. A root address selects the entire tree." },
                "card_id": { "type": "string", "description": "Live Card identity for deletion. Filed descendants of a non-root Card survive." },
                "children": { "type": "string", "enum": ["reattach", "detach"], "default": "reattach", "description": "Policy for child Coordinates when deleting by card_id." },
                "into": { "type": "string", "description": "A Card that stays and now holds the deleted Card's content: every Link to a deleted Card is re-pointed to it." },
                "confirm": confirm,
                "plan_hash": plan_hash,
                "expected_revision": { "type": "integer", "minimum": 0, "description": "Archive revision returned by the identity-delete plan." },
                "op_key": { "type": "string", "description": "Idempotency key for an identity delete." },
            }),
            &[],
            false,
            true,
        ),
        tool(
            "move_card",
            "Move card",
            "Move an agent Regular Card and its successors to a new Location in the agent Workspace, rewriting Links. Give `to` for a free slot, or `before` to move into the place of an existing Card: that Card and its subtree move down and follow the moved Card. With `alone: true` only the Card moves (it must have no Side successors) and its Direct successor chain moves up one place to close the gap; `alone` with `before` reorders one step of a chain in one call. All addresses are today's addresses. Literature tree Cards stay in their tree; nothing moves between Workspaces. Returns a plan of every renamed address first; confirm with `move`.",
            json!({
                "at": at,
                "to": { "type": "string", "description": "A free Location: the next direct or side successor slot of an existing Card." },
                "before": { "type": "string", "description": "An existing Regular Card whose place the moved Card takes; it moves down one place (or by the length of the moved chain)." },
                "alone": { "type": "boolean", "description": "Move only this Card, not its successors; its Direct successors move up to close the gap. Default false." },
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["at"],
            false,
            true,
        ),
        tool(
            "insert_card",
            "Insert card",
            "Insert a new Card between two Cards of an agent tree: it takes the place of the Regular Card `before`, which moves down one place with its whole subtree and becomes the new Card's Direct successor (`X/2` -> new Card, old `X/2` -> `X/3`, …; before `P|a` the old `P|a` becomes `P|a|1`). Use it to add a missing step to a chain, such as a Derivation part between two parts of a model. The new Card's metadata, including its level and Math form, is saved in the same transaction as the insert. Write Links in today's addresses, and they follow the move. Returns a plan of every renamed address first; confirm with `insert`.",
            json!({
                "before": { "type": "string", "description": "The existing Regular Card whose place the new Card takes." },
                "title": { "type": "string", "description": "The Card title (one line)." },
                "body": body,
                "type": card_type("The Card type: idea (default), event, finding, model, hub, term, or cited."),
                "facet": facet("Make the new Card a Model part presenting this facet of its model (implies type model); a Derivation part's facet starts with `推导`."),
                "emphasis": emphasis("For a Model part: core or aside; omit for a regular part."),
                "term": term("For a Term Card (type term): its exact term name. Omit or null for a candidate Term list."),
                "level": level("For a Model Card with no facet: concept, formal, or empirical. For a Hub Card: line, topic, field, or register."),
                "hub_level": { "type": "string", "enum": ["line", "topic", "field", "register"], "description": "Explicit level for a Hub Card. A Hub level may also be supplied in `level`." },
                "form": form("Math form for a Model Card with no facet. Empirical Models do not take a Math form."),
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["before", "title"],
            false,
            true,
        ),
        tool(
            "move_span",
            "Move span",
            "Move a span of an agent tree: the Cards `from` through `through` (consecutive Direct successors on one chain; `through` defaults to `from`), each with its Side successors. The Cards after the span on its chain move up to close the gap. Name the destination by a Card with exactly one of `after` (the span becomes its Direct successor line, and its old Direct successor follows the span), `side_of` (the span becomes its next Side branch) or `before` (the span takes its place and it moves down). Links, Reverse links and Spreads follow. Returns a plan first; confirm with `move`. Inside apply_batch it is an item like move_card.",
            json!({
                "from": { "type": "string", "description": "The first Card of the span." },
                "through": { "type": "string", "description": "The last Card of the span, on the Direct chain after `from`; omit for the span of one Card." },
                "after": { "type": "string", "description": "The span becomes this Card's Direct successor line." },
                "side_of": { "type": "string", "description": "The span becomes this Card's next Side branch." },
                "before": { "type": "string", "description": "The span takes this Card's place; it moves down after the span." },
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["from"],
            false,
            true,
        ),
        tool(
            "delete_span",
            "Delete span",
            "Delete a span of an agent tree: the Cards `from` through `through` (consecutive Direct successors on one chain; `through` defaults to `from`), each with its Side successors. The Cards after the span on its chain move up into its place, so the chain keeps no gap; when a Link to the span would then land on a Card that moved up, pass `into` with a Card that stays and takes those Links. Returns a plan first; confirm with `delete`.",
            json!({
                "from": { "type": "string", "description": "The first Card of the span." },
                "through": { "type": "string", "description": "The last Card of the span; omit for the span of one Card." },
                "into": { "type": "string", "description": "A Card that stays and takes over every Link to a deleted Card." },
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["from"],
            false,
            true,
        ),
        tool(
            "indent",
            "Indent",
            "Outline move: make the span starting at `at` (with `through`, or the span of one Card: the Card with its Side successors) the last Side branch of the Card before `at` on its Direct chain. The Cards after the span close the gap. A Card that opens its chain has nothing to indent under. Returns a plan first; confirm with `move`.",
            json!({
                "at": { "type": "string", "description": "The first Card of the span." },
                "through": { "type": "string", "description": "The last Card of the span; omit for one Card." },
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["at"],
            false,
            true,
        ),
        tool(
            "outdent",
            "Outdent",
            "Outline move: take the span that starts the Side branch `at` (with `through`, or the span of one Card) out of the branch and put it right after the branch's parent on the parent's chain; the parent's old Direct successor follows it. The rest of the branch stays on the parent. Indent then outdent of the same Card restores its place. Returns a plan first; confirm with `move`.",
            json!({
                "at": { "type": "string", "description": "A Side successor: the first Card of the span." },
                "through": { "type": "string", "description": "The last Card of the span; omit for one Card." },
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["at"],
            false,
            true,
        ),
        tool(
            "reorder",
            "Reorder",
            "Put the children of an agent Card in a new order. `side`: every current Side successor of `parent`, listed once each in the new order; each keeps its whole branch. `direct`: the Direct chain after `parent` as spans [from, through] (or [card]) in the new order, covering the whole chain once; each Card keeps its Side successors. A list that misses or adds a child answers reorder_set_mismatch. Returns a plan first; confirm with `move`.",
            json!({
                "parent": { "type": "string", "description": "The Card whose children move." },
                "side": { "type": "array", "items": { "type": "string" }, "description": "Every Side successor of `parent`, in the new order." },
                "direct": { "type": "array", "items": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 2 }, "description": "The spans of the Direct chain after `parent`, in the new order." },
                "confirm": confirm,
                "plan_hash": plan_hash,
            }),
            &["parent"],
            false,
            true,
        ),
        tool(
            "relink",
            "Relink",
            "Re-point authored Links from the Card `from` to the Card `to` without deleting anything: in every agent Card that links `from`, or only in the listed `sources`. A Term use keeps its label and must still name a Term head. A human Card is never rewritten; a locked source is refused. Applies at once and answers the rewritten sources.",
            json!({
                "from": { "type": "string", "description": "The Card the Links name now." },
                "to": { "type": "string", "description": "The Card they should name." },
                "sources": { "type": "array", "items": { "type": "string" }, "description": "Only these Cards (each must link `from`); omit for every Card that links it." },
                "plan_hash": plan_hash,
            }),
            &["from", "to"],
            false,
            true,
        ),
        scholar_tool(
            "scholar_archive_status",
            "Scholar Archive status",
            "Connect to the local Scholar Archive through the read-only bridge (pairing and starting it automatically) and report its archive identity, counts, and the read tools it offers.",
            json!({}),
            &[],
        ),
        scholar_tool(
            "scholar_archive_read",
            "Read Scholar Archive",
            &format!(
                "Run one of Scholar Archive's read tools through the bridge and return its result: scholars, Works (titles, authors, years, venues, abstracts, DOIs, sources, versions, topics), journals, workspaces, linked PDF/Markdown files, source labels and history, duplicates, jobs, and semantic search. Tools: {}. Start with list_scholars, list_works, get_work, list_work_files, or semantic_search; list_work_artifacts lists a Work's figures for scholar_archive_artifact; pass the tool's own arguments in `arguments` (scholar_archive_status lists each schema). Nothing can change the archive.",
                crate::scholar::READ_TOOLS.join(", ")
            ),
            json!({
                "tool": { "type": "string", "enum": crate::scholar::READ_TOOLS, "description": "The Scholar Archive read tool." },
                "arguments": { "type": "object", "description": "That tool's arguments, as its schema names them." },
            }),
            &["tool"],
        ),
        scholar_tool(
            "scholar_archive_sql",
            "Query Scholar Archive",
            "Run one read-only SQL statement (a SELECT or a schema pragma such as `PRAGMA table_info(works)`) on Scholar Archive's SQLite database, or on its vector database. Writes, ATTACH, and other pragmas are refused. Tables include scholars, works, work_sources, work_files, workspaces, workspace_works, source_labels, and scholar_source_updates.",
            json!({
                "sql": { "type": "string", "description": "One SELECT statement; `?` placeholders take `params`." },
                "params": { "type": "array", "description": "Values for the `?` placeholders." },
                "limit": { "type": "integer", "minimum": 1, "maximum": 10000, "description": "Most rows to return; default 500." },
                "database": { "type": "string", "enum": ["archive", "vectors"], "description": "Which database; default archive." },
            }),
            &["sql"],
        ),
        scholar_tool(
            "scholar_archive_file",
            "Read Scholar Archive document",
            "Fetch the bytes of a PDF or Markdown document that Scholar Archive manages (a `file_id` from list_work_files or get_work), verify its SHA-256, and keep a copy in ZET's cache. Markdown and text come back as `text`; for a PDF, open the returned `path`. `link` is the Document link `[name](scholar:<file_id>)` that lets a Card's reader open the document in the GUI.",
            json!({
                "file_id": { "type": "integer", "minimum": 1, "description": "The document's file_id." },
                "max_text_bytes": { "type": "integer", "minimum": 0, "description": "Largest text document to return inline; default 1000000." },
            }),
            &["file_id"],
        ),
        {
            let mut value = tool(
                "store_artifact",
                "Store a local image",
                "Store a validated local or inline image by SHA-256 and return the Markdown to paste into a Card body. Supply exactly one of `path` or `data_base64`.",
                json!({
                    "path": { "type": "string", "description": "Path to a local image file (PNG, JPEG, GIF, WebP, BMP, or static SVG; up to 16 MiB). Mutually exclusive with `data_base64`." },
                    "data_base64": { "type": "string", "description": "Standard base64-encoded image bytes (up to 4 MiB decoded). Mutually exclusive with `path`." },
                    "caption": { "type": "string", "description": "Optional plain-text figure caption for the returned Markdown." },
                }),
                &[],
                false,
                false,
            );
            value["inputSchema"]["oneOf"] = json!([
                { "required": ["path"] },
                { "required": ["data_base64"] },
            ]);
            value
        },
        {
            // Reads the Scholar Archive, but keeps the image in this archive's artifact store.
            let mut value = tool(
                "scholar_archive_artifact",
                "Take a figure from Scholar Archive",
                "Copy one artifact (a figure or table image of a Work's Markdown, as `list_work_artifacts` lists it: its Markdown's `file_id` and its `path`) into this archive's artifact store, verified by SHA-256, and return the `markdown` that shows it in a Card: `![caption](artifact:<sha256>)`. Use `store_artifact` for local or inline base64 images. The returned `path` is the local image, which you can open to see the figure. `caption` overrides the caption the archive read from the Markdown.",
                json!({
                    "file_id": { "type": "integer", "minimum": 1, "description": "The Markdown document's file_id (the artifact's `file_id`)." },
                    "path": { "type": "string", "description": "The artifact's path below the archive's files folder, exactly as listed." },
                    "caption": { "type": "string", "description": "The figure's caption in the Card; default the archive's caption." },
                }),
                &["file_id", "path"],
                false,
                false,
            );
            value["annotations"]["openWorldHint"] = json!(true);
            value
        },
        scholar_tool(
            "scholar_archive_export",
            "Export Scholar Archive",
            "Export the whole archive, or one scholar's Works, as JSON, CSV, or BibTeX through the bridge. The export is saved in ZET's cache; small ones also come back as `text`.",
            json!({
                "scholar_id": { "type": "integer", "minimum": 1, "description": "Only this scholar; omit for the whole archive." },
                "format": { "type": "string", "enum": ["json", "csv", "bibtex"], "description": "Default json." },
                "view": { "type": "string", "enum": ["profile", "combined"], "description": "combined unions a verified person's profiles; default profile." },
            }),
            &[],
        ),
    ]
    .into_iter()
    .chain(connection_tool_definitions())
    .collect()
}

/// Coordinate tools, Connection-tree adapters, and the Dependency Lens.
fn connection_tool_definitions() -> Vec<Value> {
    let s = |d: &str| json!({"type": "string", "description": d});
    let attached_to = json!({
        "type": "string",
        "pattern": "\\S",
        "description": "Optional top-level parent by current key or tree_id (UUID): Literature (`Hart1995`), Topic (`0`, `1`), or standalone Connection (`~4`). Attachment has one level. An attached subtree cannot host another subtree. Empty and whitespace-only strings are rejected."
    });
    let confirm = json!({"type": "string", "description": "The confirmation word the plan returned. Send the plan's expected_revision and plan_hash with it."});
    let expected = json!({"type": "integer", "description": "The archive_revision the plan was made at; a changed archive refuses the confirmation."});
    let plan_hash = json!({"type": "string", "description": "The plan_hash of the plan; a changed plan refuses the confirmation."});
    let op_key = json!({"type": "string", "description": "Idempotency key: the same key and request replay the stored answer; a different request under the same key is refused."});
    let gloss_updates = json!({"type": "object", "description": "Gloss review keyed by coord_id (also returned as placement_id). Supply a string to keep or replace the gloss, or null to clear it. Include each Coordinate the plan flags for review.", "additionalProperties": {"type": ["string", "null"]}});
    let kinds = json!({"type": "string", "enum": crate::coord::RELATION_KINDS, "description": "Optional canonical Relation kind, for local filtering only. rests-on, illustrates, relaxes, objects and specializes need direction: directed."});
    let preview = json!({"type": "boolean", "description": "Preview the operation without committing changes."});
    let tree = s("A Topic or Literature tree, a Connection tree such as `~7`, or a tree_id.");
    let coord_id = s("The Coordinate ID, current path, or place:<uuid> bookmark.");
    let placement_id = s("Legacy alias for coord_id.");
    let parent_coord_id = s("The parent Coordinate ID.");
    let parent_coord = s("The parent Coordinate's path or place:<uuid> bookmark.");
    let parent = s("Alias for parent_coord.");
    let edge = json!({"type": "string", "enum": ["direct", "side"], "description": "The edge from the parent. Defaults to direct."});
    let before_coord_id = s("Insert before this Side child of the same parent.");
    let before = s("Alias for before_coord_id. Accepts a Coordinate ID, path, or bookmark.");
    let slot = json!({"type": "integer", "minimum": 1, "description": "An explicit Side slot. Omit before_coord_id and before when supplying slot."});
    let card_id = s("The Card identity.");
    let at = s("A Card address, handle, Coordinate path or place:<uuid> bookmark.");
    let target_at = s("The target Card's address, handle, Coordinate path or place:<uuid> bookmark.");
    vec![
        tool("list_coordinates", "List a Card's Coordinates",
            "List every Coordinate of the Card, including its Filing Coordinate and repeated occurrences in the same tree. Supply at or card_id. A retired identity lists its surviving Missing Coordinates.",
            json!({"at": at, "card_id": card_id}),
            &[], true, false),
        tool("get_tree_coordinates", "Read a tree's Coordinates",
            "Read a page of a Topic, Literature or Connection tree's Coordinate outline. Each occurrence has its own coord_id, including repeated Cards. Supply next_cursor from the previous page to continue at the same archive revision.",
            json!({
                "tree": tree,
                "limit": {"type": "integer", "minimum": 1, "maximum": 5000, "description": "Page size. Defaults to 500."},
                "cursor": s("The previous page's next_cursor."),
                "include_connections": {"type": "boolean", "description": "Include tree-local connections. Defaults to true."},
            }),
            &["tree"], true, false),
        tool("add_coordinate", "Add a Coordinate",
            "Add a fresh Coordinate for a live Card, even if it already occurs in this tree. Supply a parent and identify the Card with target_at, card_id or target_coord_id. A change to filing paths or an existing gloss can require a plan confirmed with add.",
            json!({
                "tree": tree, "parent_coord_id": parent_coord_id, "parent_coord": parent_coord, "parent": parent,
                "edge": edge, "target_at": target_at, "card_id": card_id, "target_coord_id": coord_id,
                "before_coord_id": before_coord_id, "before": before, "slot": slot,
                "gloss": s("Optional positional gloss. Use one plain line of at most 240 characters without Links."),
                "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected,
                "plan_hash": plan_hash, "op_key": op_key, "preview": preview,
            }),
            &["tree"], false, false),
        tool("add_coordinates", "Add ordered Coordinates",
            "Add a fresh Coordinate for every target in order, including repeated targets. Supply a parent. The new Coordinates form a Direct chain or an ordered set of Side children. A change to filing paths or an existing gloss can require a plan confirmed with add.",
            json!({
                "tree": tree, "parent_coord_id": parent_coord_id, "parent_coord": parent_coord, "parent": parent,
                "edge": edge,
                "targets": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 500,
                    "description": "Ordered Card addresses, handles, Card IDs, Coordinate IDs, paths or bookmarks."},
                "before_coord_id": before_coord_id, "before": before,
                "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected,
                "plan_hash": plan_hash, "op_key": op_key, "preview": preview,
            }),
            &["tree", "targets"], false, false),
        tool("move_coordinate", "Move a Coordinate",
            "Move the Coordinate named by coord_id or placement_id. The destination needs a parent and defaults to the source tree. Review any flagged glosses and cross-tree boundary connections in the plan, then confirm with move.",
            json!({
                "coord_id": coord_id, "placement_id": placement_id,
                "destination": {"type": "object", "properties": {
                    "tree": tree, "parent_coord_id": parent_coord_id, "parent_coord": parent_coord,
                    "parent": parent, "parent_placement_id": s("Legacy alias for parent_coord_id."),
                    "edge": edge, "before_coord_id": before_coord_id, "before": before, "slot": slot,
                }, "additionalProperties": false},
                "mode": {"type": "string", "enum": ["subtree", "alone", "span"], "description": "Move the whole subtree (default), the selected Coordinate alone, or a Direct span ending at through_coord_id."},
                "through_coord_id": s("End Coordinate ID of a Direct span when mode is `span`."),
                "span_end_coord_id": s("Alias for through_coord_id when mode is `span`."),
                "gloss_updates": gloss_updates,
                "boundary_edges": {"type": "string", "enum": ["delete"], "description": "Approve deleting connections between moved Coordinates and Coordinates that stay in the source tree."},
                "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash,
                "op_key": op_key, "preview": preview,
            }),
            &["destination"], false, true),
        tool("reorder_coordinates", "Reorder Side Coordinates",
            "Reorder the Side children of the parent named by parent_coord_id or parent_coord. List every Side child once. Review the plan before confirming with reorder.",
            json!({
                "tree": tree, "parent_coord_id": parent_coord_id, "parent_coord": parent_coord,
                "order": {"type": "array", "items": {"type": "string"}, "description": "Every Side child in the desired order, by Coordinate ID, path or bookmark."},
                "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash,
                "op_key": op_key, "preview": preview,
            }),
            &["tree", "order"], false, true),
        tool("detach_coordinate", "Detach a Coordinate",
            "Detach the non-root Coordinate named by coord_id or placement_id. For a Coordinate with children, choose whether to reattach them or detach the whole branch. Detaching a Filing Coordinate requires a surviving replacement in the Card's owner Workspace. Review the plan before confirming with detach.",
            json!({
                "coord_id": coord_id, "placement_id": placement_id,
                "children": {"type": "string", "enum": ["reattach", "detach"]},
                "reattach_to": s("With children: reattach, a Coordinate in the same tree outside the branch that takes the children as Side successors."),
                "replacement_filing_coord_id": s("A surviving Coordinate of the same Card in its owner Workspace."),
                "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected,
                "plan_hash": plan_hash, "op_key": op_key, "preview": preview,
            }),
            &[], false, true),
        tool("refile_card", "Change a Card's Filing Coordinate",
            "Choose a new Filing Coordinate for the Card identified by card_id or at. The destination must be an existing Coordinate of the Card in its owner Workspace. Review changes to the canonical address and Links before confirming with refile.",
            json!({
                "card_id": card_id, "at": at,
                "to_coord_id": s("The Card's new Filing Coordinate, by ID, path or bookmark."),
                "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash,
                "op_key": op_key, "preview": preview,
            }),
            &["to_coord_id"], false, true),
        tool("rebind_coordinate", "Rebind a Missing Coordinate",
            "Replace a Missing non-root Coordinate named by coord_id or placement_id with a fresh Coordinate for a live Card named by target_at or card_id. Review the flagged glosses and decide each incident connection before confirming with rebind.",
            json!({
                "coord_id": coord_id, "placement_id": placement_id, "target_at": target_at, "card_id": card_id,
                "connection_dispositions": {"type": "object", "description": "Decisions keyed by connection_id.",
                    "additionalProperties": {"type": "string", "enum": ["keep", "delete"]}},
                "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected,
                "plan_hash": plan_hash, "op_key": op_key, "preview": preview,
            }),
            &[], false, true),
        tool("list_side_mounts", "List Topic-side mounts",
            "Legacy read for `+k` Topic-side mounts, retired under MC1. Returns an empty mounts array with retired set to true. Use add_coordinate directly on a Topic tree and get_tree_coordinates to read its outline.",
            json!({"at": s("The Topic Card.")}),
            &["at"], true, false),
        tool("list_connection_trees", "List Connection trees",
            "List standalone (`~n`) and attached (`Hart1995~1`, `0~1`, `1~1`, `~4~1`) Connection trees with title, Workspace, purpose, counts, and Lock and edit status. Attached trees include the parent's current key and tree_id and the subtree number. `sort` is `number` (default) or `recent` (newest first). Filtering by `attached_to` returns the immediate subtrees of one top-level tree in subtree-number order.",
            json!({"workspace": {"type": "string", "enum": ["human", "agent", "all"]}, "purpose": s("Only trees with this shelf tag."), "query": s("Only trees whose title, handle or purpose contains this text."), "sort": {"type": "string", "enum": ["number", "recent"]}, "attached_to": attached_to}),
            &[], true, false),
        tool("get_connection_tree", "Read a Connection tree",
            "Read one Connection tree: its root and its stations in outline order (each with placement_id, coord such as `~7/2|a`, card_id, home_address, home_role, home_workspace, host_workspace, status live|missing, origin mount|native, title, gloss, can_edit_card, can_edit_placement; a mounted tree root is one `portal` station and its home tree is never expanded), and its tree connections (coordinate_edges) with provenance \"In this tree · ~n\" and a sentence for each directed assertion. Coordinates change when the tree is reorganized; placement_id and connection_id never do.",
            json!({"tree": s("A Connection tree key (`~7`, `Hart1995~1`, `0~1`, `1~1`, or `~4~1`), standalone number (`7`), or tree_id."), "limit": {"type": "integer", "minimum": 1, "maximum": 5000}, "cursor": s("next_cursor of the previous page."), "include_connections": {"type": "boolean"}}),
            &["tree"], true, false),
        tool("list_placements", "List a Card's stations",
            "Every tree a Card stands in besides its home: its stations in Connection trees and its Topic-side mounts, with coordinates and glosses. Name the Card by `at` (an address, handle, coordinate or place:<uuid>) or by `card_id` (also a retired Card, whose stations are Missing mounts).",
            json!({"at": s("A Card address, handle, coordinate or place:<uuid>."), "card_id": s("A Card identity.")}),
            &[], true, false),
        tool("list_connections", "List tree connections",
            "The tree connections of one Connection tree, or of one station (`incoming`, `outgoing`, `neutral`), with the labels already used in the tree.",
            json!({"tree": s("`~7` or the tree_id."), "placement_id": s("Only this station's connections (a placement_id, coordinate or place:<uuid>).")}),
            &["tree"], true, false),
        tool("get_dependencies", "Dependency Lens",
            "The cross-book dependency graph of one Card computed from authored Card-body Links (rests-on by default): its prerequisites and its dependents, each edge with the exact carrier Card and the exact invoking sentence (byte ranges into the carrier body), cycles, reach_in diagnostics, and a prerequisite-first seed order. scope `card` reads the Card's own Links; scope `unit` aggregates a Model or Math unit's statement, premises and proof or derivation steps. overlay_tree compares a Connection tree's working connections (authored, tree_local, both) without changing the authored closure. Term links count only with include_terms.",
            json!({"at": s("The Card (address or handle)."), "scope": {"type": "string", "enum": ["card", "unit"]}, "depth": {"type": "integer", "minimum": 1, "maximum": 3}, "max_nodes": {"type": "integer", "minimum": 1, "maximum": 2000}, "include_terms": {"type": "boolean"}, "kinds": {"type": "array", "items": {"type": "string"}, "description": "Relation kinds that count as dependence; default [\"rests-on\"]."}, "overlay_tree": s("A Connection tree to compare.")}),
            &["at"], true, false),
        tool("create_connection_tree", "Create a Connection tree",
            "Create a Connection tree (关联树) where Cards from any tree can be mounted, freely arranged, and connected. The root Card has an optional title and body. A root without a title is listed as untitled. Returns the citable root handle (`~n`, `Hart1995~1`, `0~1`, `1~1`, or `~4~1`) and the root placement. Pass `attached_to` to attach the tree to a top-level Literature, Topic, or standalone Connection tree. Write permission follows the new tree's Workspace. `purpose` is a short shelf tag.",
            json!({"title": s("Optional title of the root Card."), "body": s("Optional text of the root Card (Markdown)."), "purpose": s("Optional shelf tag, at most 32 characters."), "workspace": {"type": "string", "enum": ["human", "agent"], "description": "Default: agent (you may write only the agent Workspace)."}, "attached_to": attached_to, "op_key": op_key}),
            &[], false, false),
        tool("edit_connection_tree", "Edit a Connection tree's shelf tag",
            "Set or clear (null) the shelf tag `purpose` of a Connection tree. Its title and framing text are its root Card's text: edit them with edit_card at `~n`.",
            json!({"tree": s("`~7`."), "purpose": {"type": ["string", "null"]}, "op_key": op_key}),
            &["tree"], false, false),
        tool("place_card", "Mount a Card",
            "Mount existing Cards from either Workspace into an editable Connection tree as Direct or Side successors. Pass target_at or card_id for one Card, or targets for several. With edge direct they form a chain and the parent's old Direct successor follows the last Card. With edge side they become Side children, optionally inserted before a sibling. For a Card already in the tree, this tool returns an existing Coordinate. Use add_coordinate for intentional repeats. Under MC1, +k Topic-side mounts (edge: attach) are retired. Use add_coordinate directly on a Topic tree.",
            json!({"host": s("The Connection tree (`~7`)."), "parent_coord": s("The parent station's coordinate, such as `~7/2`."), "parent_placement_id": s("Or the parent station's placement_id."), "edge": edge, "target_at": s("The Card to mount (an address or handle)."), "targets": {"type": "array", "items": {"type": "string"}, "maxItems": 500, "description": "Several Cards to mount in this order (addresses, Citation keys or handles)."}, "card_id": card_id, "gloss": s("Optional positional gloss: one plain line, at most 240 characters, no Links."), "before": s("Insert before this Side sibling."), "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &[], false, false),
        tool("create_connection_card", "Write a native Card in a Connection tree",
            "Write a new Idea, Event or Finding Card whose home is the Connection tree, at a new station. It gets a permanent handle `~n#k` ([[~7#4]]) that survives reordering, promotion and the tree's deletion. The ordinary write gate applies; an Event or Finding cites its real source, never the tree. Model, Hub, Term and Cited Cards are not authored natively (native_structure_required): mount them instead.",
            json!({"tree": s("`~7`."), "parent_coord": s("The parent station."), "parent_placement_id": s("Or its placement_id."), "edge": {"type": "string", "enum": ["direct", "side"]}, "type": {"type": "string", "enum": ["idea", "event", "finding"]}, "title": s("The Card's title."), "body": s("Markdown body."), "gloss": s("Optional positional gloss."), "before": s("Insert before this Side sibling."), "gloss_updates": gloss_updates, "op_key": op_key}),
            &["tree", "title"], false, false),
        tool("edit_placement", "Edit a station's gloss",
            "Set (a string) or clear (null) the positional gloss of one station: why this Card sits at this spot. No Card is written.",
            json!({"placement_id": s("A placement_id, coordinate or place:<uuid>."), "gloss": {"type": ["string", "null"]}, "base_gloss": {"type": ["string", "null"], "description": "The gloss you read; a changed gloss refuses the edit."}, "op_key": op_key}),
            &["placement_id"], false, false),
        tool("move_placement", "Move a station",
            "Move one station inside its Connection tree (or a Topic-side mount beside another Card of its Topic). The station carries its Side branches; its old Direct continuation closes the gap; at the destination a displaced Direct successor continues after it. Every station whose structural predecessor changes and has a gloss must be reviewed in gloss_updates. Tree connections follow their placement IDs unchanged, and no Card or Link is rewritten. Returns a plan first; confirm with `move`.",
            json!({"placement_id": s("The station to move."), "destination": {"type": "object", "description": "{parent_coord | parent_placement_id, edge: direct|side, before?} or, for a Topic-side mount, {anchor_at, before?}."}, "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &["placement_id", "destination"], false, true),
        tool("unplace", "Detach a station",
            "Remove one station (never the mounted Card) from its tree. A station with successors needs children: \"reattach\" (its Direct continuation takes its place and its Side branches follow; or reattach_to a station) or \"detach\" (the whole branch is removed). Incident tree connections are deleted and listed in the plan. A native Card's home station is refused: delete or promote the Card. Returns a plan first; confirm with `unplace`.",
            json!({"placement_id": s("The station."), "children": {"type": "string", "enum": ["reattach", "detach"]}, "reattach_to": s("A station outside the branch that takes the children as Side successors."), "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &["placement_id"], false, true),
        tool("rebind_placement", "Repair a Missing mount",
            "Give a Missing mount (a station whose Card was deleted at its home) a live Card. The station gets a new placement_id; every incident connection needs an explicit disposition (keep: recreated on the new station; delete), and changed glosses are reviewed. Returns a plan first; confirm with `rebind`.",
            json!({"placement_id": s("The Missing station."), "target_at": s("The replacement Card."), "card_id": s("Or its identity."), "connection_dispositions": {"type": "object", "additionalProperties": {"type": "string", "enum": ["keep", "delete"]}}, "gloss_updates": gloss_updates, "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &["placement_id"], false, true),
        tool("connect_placements", "Connect two stations",
            "Record a tree connection between two stations of one Connection tree (any two, including the root and adjacent stations). The default is a neutral, blank quick-connect (no direction, no claim); add direction, a free relation_label (1–32 characters, never translated into a kind), a canonical relation_kind and a plain-text note (at most 400 characters, no Links) when ready. One blank connection per pair; many labeled assertions per pair are allowed. It writes no Card and no Link.",
            json!({"tree": s("`~7`."), "from_placement_id": s("The first station (a placement_id, coordinate or place:<uuid>)."), "to_placement_id": s("The second station."), "direction": {"type": "string", "enum": ["neutral", "directed"]}, "relation_label": s("Free label in the author's words."), "relation_kind": kinds, "note": s("Plain-text note."), "op_key": op_key}),
            &["tree", "from_placement_id", "to_placement_id"], false, false),
        tool("edit_connection", "Edit a tree connection",
            "Change a tree connection: direction, relation_label, relation_kind, note (null clears a field), or reverse_endpoints of a directed one. Its connection_id stays.",
            json!({"connection_id": s("The connection."), "direction": {"type": "string", "enum": ["neutral", "directed"]}, "relation_label": {"type": ["string", "null"]}, "relation_kind": {"type": ["string", "null"]}, "note": {"type": ["string", "null"]}, "reverse_endpoints": {"type": "boolean"}, "base_updated_at_rev": {"type": "integer", "description": "updated_at_rev you read; a newer change refuses the edit."}, "op_key": op_key}),
            &["connection_id"], false, false),
        tool("delete_connection", "Delete a tree connection",
            "Delete one tree connection; nothing else changes. Returns a plan first; confirm with `delete`.",
            json!({"connection_id": s("The connection."), "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &["connection_id"], false, true),
        tool("extract_branch", "Copy a branch into a new Connection tree",
            "Copy one station and its branch into a new Connection tree: the stations (fresh placement IDs; native Cards stay at home and become mounts in the copy) and every connection with both endpoints inside (fresh IDs). The original tree is unchanged; boundary connections are listed and stay behind. Returns a plan first; confirm with `extract`.",
            json!({"source_tree": s("`~7`."), "root_placement_id": s("The top station of the branch."), "title": s("Optional title of the new tree's root Card."), "purpose": s("Optional shelf tag."), "workspace": {"type": "string", "enum": ["human", "agent"]}, "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &["source_tree", "root_placement_id"], false, false),
        tool("promote_card", "Promote a native Card into a Topic tree",
            "Move the home of a native Connection-tree Card (`~7#4`) to a free Location of a Topic tree in the same Workspace. Only its home changes: [[~7#4]] keeps resolving to it (also after the tree is deleted), and its station, gloss, children and connections stay. A Topic that already mounts the Card needs duplicate_resolution \"detach\". Returns a plan first; confirm with `promote`.",
            json!({"at": s("The native Card (`~7#4`)."), "card_id": s("Or its identity."), "to": s("The free Topic Location, such as `3/6`."), "destination_topic": s("Optional check: the Topic number."), "duplicate_resolution": {"type": "string", "enum": ["detach"]}, "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key}),
            &["to"], false, true),
        tool("seed_connection_tree", "Seed a Connection tree",
            "Create a Connection tree with a Direct chain from Hub members, a saved Spread, a Dependency Lens prerequisite order, or an ordered search or outline selection. By default the first occurrence of each Card is used. Set mode to occurrences to include repeats in source order. Pass `attached_to` to seed a subtree under a top-level Literature, Topic, or standalone Connection tree. Seeding creates no tree connections. Review the plan before confirming with seed.",
            json!({
                "from": {"type": "string", "enum": ["hub", "spread", "dependencies", "search", "outline"]},
                "source_params": {"type": "object", "description": "hub: {at}, spread: {name | id}, dependencies: {at, scope?, depth?, order?: [addresses]}, search or outline: {cards: [ordered Card or Coordinate identifiers]} (order is an alias for cards)."},
                "mode": {"type": "string", "enum": ["unique", "occurrences"], "description": "unique (default) keeps the first occurrence of each Card. occurrences keeps intentional repeats."},
                "title": s("Optional title of the new tree's root Card."),
                "purpose": s("Optional shelf tag."),
                "workspace": {"type": "string", "enum": ["human", "agent"]},
                "attached_to": attached_to,
                "confirm": confirm, "expected_revision": expected, "plan_hash": plan_hash, "op_key": op_key,
            }),
            &["from", "source_params"], false, false),
        tool("review_source", "Mark a mounted source reviewed",
            "Owner action on a locked host. Record review of the current source fingerprint for the occurrence named by coord_id or placement_id. The fingerprint and Lock must still match the review shown to you.",
            json!({"coord_id": coord_id, "placement_id": placement_id, "reviewed_fp": s("The current fingerprint you reviewed."), "lock_id": {"type": "integer", "description": "The Lock the review was shown under."}, "note": s("Optional note of up to 400 characters.")}),
            &["reviewed_fp", "lock_id"], false, false),
    ]

}

/// Scholar Archive bridge tools only read, and reach a separate local archive.
fn scholar_tool(
    name: &str,
    title: &str,
    description: &str,
    properties: Value,
    required: &[&str],
) -> Value {
    let mut value = tool(name, title, description, properties, required, true, false);
    value["annotations"]["openWorldHint"] = json!(true);
    value
}

fn call_scholar_tool(name: &str, args: &Value) -> Result<Value> {
    let mut bridge = crate::scholar::Bridge::connect()?;
    match name {
        "scholar_archive_status" => {
            let hello = bridge.hello()?;
            let status = bridge.call("archive_status", &json!({}))?;
            Ok(json!({
                "connected": true,
                "url": bridge.url(),
                "read_only": hello["read_only"],
                "archive_uuid": hello["archive_uuid"],
                "database": hello["database"],
                "tools": hello["tools"],
                "status": status,
            }))
        }
        "scholar_archive_read" => {
            let tool = ops::string_arg(args, "tool")?;
            let arguments = args.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if !arguments.is_object() {
                bail!("`arguments` must be an object");
            }
            Ok(json!({ "tool": tool, "result": bridge.call(&tool, &arguments)? }))
        }
        "scholar_archive_sql" => {
            let params = args.get("params").cloned().unwrap_or_else(|| json!([]));
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(500);
            let database = match ops::optional_string(args, "database")?.as_str() {
                "" => "archive".to_string(),
                other => other.to_string(),
            };
            bridge.sql(&ops::string_arg(args, "sql")?, &params, limit, &database)
        }
        "scholar_archive_file" => {
            let file_id = args
                .get("file_id")
                .and_then(Value::as_u64)
                .context("missing integer argument `file_id`")?;
            let limit = args
                .get("max_text_bytes")
                .and_then(Value::as_u64)
                .unwrap_or(1_000_000) as usize;
            let copy = bridge.file(file_id, None)?;
            let mut value = copy.summary();
            value["link"] = json!(crate::scholar::document_markdown(&copy.name, file_id));
            if let Some(text) = copy.text(limit) {
                value["text"] = json!(text);
            }
            Ok(value)
        }
        "scholar_archive_export" => {
            let scholar = args.get("scholar_id").and_then(Value::as_u64);
            let format = match ops::optional_string(args, "format")?.as_str() {
                "" => "json".to_string(),
                other => other.to_string(),
            };
            let view = match ops::optional_string(args, "view")?.as_str() {
                "" => "profile".to_string(),
                other => other.to_string(),
            };
            let answer = bridge.export(scholar, &format, &view)?;
            let path = crate::scholar::export_path(scholar, &format)?;
            std::fs::write(&path, &answer.body)
                .with_context(|| format!("failed to write {}", path.display()))?;
            let mut value = json!({ "path": path.display().to_string(), "bytes": answer.body.len(), "format": format });
            if answer.body.len() <= 1_000_000 {
                value["text"] = json!(String::from_utf8_lossy(&answer.body));
            }
            Ok(value)
        }
        other => bail!("unknown tool `{other}`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_artifact_tools_are_advertised() {
        let tools = tool_definitions();
        let artifact_tools: Vec<_> = tools
            .iter()
            .filter(|tool| tool["name"].as_str().unwrap().contains("artifact"))
            .collect();
        assert_eq!(artifact_tools.len(), 2);
        assert!(artifact_tools.iter().any(|tool| tool["name"] == "scholar_archive_artifact"));
        let store = artifact_tools.iter().find(|tool| tool["name"] == "store_artifact").unwrap();
        let properties = store["inputSchema"]["properties"].as_object().unwrap();
        assert_eq!(properties.len(), 3);
        for name in ["path", "data_base64", "caption"] {
            assert_eq!(properties[name]["type"], "string");
        }
        assert!(properties.get("target").is_none());
        assert_eq!(store["annotations"]["readOnlyHint"], false);
        assert_eq!(store["annotations"]["destructiveHint"], false);
        assert_eq!(store["annotations"]["idempotentHint"], true);
        assert_eq!(store["annotations"]["openWorldHint"], false);
    }

    #[test]
    fn bounded_lines_count_payload_bytes_under_lf_and_crlf() -> io::Result<()> {
        let data = b"12345678\n12345678\r\n123456789\n123456789\r\n1234567\r\r\n12345678\r";
        for capacity in [1, 3, data.len()] {
            let mut input = io::BufReader::with_capacity(capacity, &data[..]);
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line("12345678".into()));
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line("12345678".into()));
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::TooLong);
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::TooLong);
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line("1234567\r".into()));
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::TooLong);
            assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Eof);
        }
        Ok(())
    }

    #[test]
    fn bounded_lines_drain_oversized_messages_and_recover() -> io::Result<()> {
        let input = &b"12345678\n1234567890123456789\n{}\r\n\nlast"[..];
        let mut input = io::BufReader::with_capacity(3, input);
        assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line("12345678".into()));
        assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::TooLong);
        assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line("{}".into()));
        assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line(String::new()));
        assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Line("last".into()));
        assert_eq!(read_bounded_line(&mut input, 8)?, LineRead::Eof);

        // Stream a large message without constructing it in memory, even at EOF.
        let data = io::repeat(b'a').take(MAX_JSONRPC_LINE_BYTES as u64 + 1);
        let mut input = io::BufReader::new(data);
        assert_eq!(read_bounded_line(&mut input, MAX_JSONRPC_LINE_BYTES)?, LineRead::TooLong);
        assert_eq!(read_bounded_line(&mut input, MAX_JSONRPC_LINE_BYTES)?, LineRead::Eof);
        Ok(())
    }

    #[test]
    fn unsafe_path_syntax_is_refused_before_filesystem_access() {
        for (path, message) in [
            ("", "nonempty"),
            ("a\0.png", "NUL"),
            (r"\\server\share\a.png", "UNC"),
            ("//server/share/a.png", "UNC"),
            (r"\\.\COM1", "device"),
            (r"\\?\C:\a.png", "device"),
            (r"C:\tmp\a.png:secret", "alternate data streams"),
            ("a.png:ads", "alternate data streams"),
        ] {
            let error = read_artifact_path(path, McpArtifactPathPolicy::AnyRegularFile).unwrap_err();
            assert!(error.to_string().contains(message), "{path:?}: {error:#}");
        }
    }

    #[test]
    fn path_input_is_confined_to_regular_files_under_canonical_roots() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let allowed = temp.path().join("allowed");
        let outside = temp.path().join("allowed-other");
        fs::create_dir(&allowed)?;
        fs::create_dir(&outside)?;
        let png = artifact::tests::PNG;
        fs::write(allowed.join("inside.png"), png)?;
        fs::write(outside.join("outside.png"), png)?;
        let policy = || McpArtifactPathPolicy::AllowedRoots(vec![allowed.clone()]);
        let inside = allowed.join("inside.png");
        assert_eq!(read_artifact_path(inside.to_str().unwrap(), policy())?.as_slice(), png);
        assert!(
            read_artifact_path(inside.to_str().unwrap(), McpArtifactPathPolicy::Disabled)
                .unwrap_err().to_string().contains("disabled for store_artifact by owner config")
        );
        assert!(
            read_artifact_path(allowed.to_str().unwrap(), policy())
                .unwrap_err().to_string().contains("regular file")
        );
        for path in [outside.join("outside.png"), allowed.join("../allowed-other/outside.png")] {
            let error = read_artifact_path(path.to_str().unwrap(), policy()).unwrap_err();
            assert!(error.to_string().contains("outside the allowed MCP artifact roots"));
        }
        #[cfg(unix)]
        {
            let link = allowed.join("escape.png");
            std::os::unix::fs::symlink(outside.join("outside.png"), &link)?;
            let error = read_artifact_path(link.to_str().unwrap(), policy()).unwrap_err();
            assert!(error.to_string().contains("outside the allowed MCP artifact roots"));
        }
        Ok(())
    }

    #[test]
    fn path_input_stores_an_image_and_does_not_echo_rejected_file_bytes() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("input.png");
        let args = json!({ "path": path.to_str().unwrap() });
        let policy = || Ok(McpArtifactPathPolicy::AnyRegularFile);
        let secret = "private text inside an invalid image";
        fs::write(&path, secret)?;
        let error = store_local_artifact(temp.path(), &args, policy).unwrap_err();
        assert!(error.downcast_ref::<artifact::ValidationError>().is_some());
        assert!(!format!("{error:#}").contains(secret));

        fs::write(&path, artifact::tests::PNG)?;
        let stored = store_local_artifact(temp.path(), &args, policy)?;
        assert_eq!(stored["media_type"], "image/png");

        fs::File::create(&path)?.set_len(artifact::MAX_UPLOAD_BYTES as u64 + 1)?;
        let error = store_local_artifact(temp.path(), &args, policy).unwrap_err();
        assert!(error.to_string().contains("16 MiB"));
        Ok(())
    }

    #[test]
    fn inline_artifacts_store_png_and_static_svg_with_canonical_captions() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let png = artifact::tests::PNG;
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;
        let path_policy = || panic!("inline storage does not consult the path policy");
        for (bytes, media_type) in [(png, "image/png"), (&svg[..], "image/svg+xml")] {
            let base64 = crate::gui::base64(bytes);
            let (head, tail) = base64.split_at(3);
            let args = json!({ "data_base64": format!(" {head}\t\r\n{tail} "), "caption": "A & [B]" });
            let stored = store_local_artifact(temp.path(), &args, path_policy)?;
            let digest = artifact::sha256_hex(bytes);
            let (held, held_type) = artifact::read(temp.path(), &digest).expect("verified artifact");
            assert_eq!(held.as_slice(), bytes);
            assert_eq!(held_type, media_type);
            assert_eq!(stored, json!({
                "sha256": digest,
                "address": format!("artifact:{digest}"),
                "media_type": media_type,
                "bytes": bytes.len(),
                "markdown": format!("![A &amp; &#91;B&#93;](artifact:{digest})"),
                "deduplicated": false,
            }));
            assert_eq!(
                store_local_artifact(temp.path(), &args, path_policy)?["deduplicated"],
                true
            );
        }
        Ok(())
    }

    #[test]
    fn inline_artifacts_enforce_the_decoded_limit_and_refuse_malformed_inputs() -> Result<()> {
        let max = artifact::MAX_MCP_BASE64_BYTES;
        let mut base64 = crate::gui::base64(&vec![0; max]);
        assert_eq!(decode_artifact_base64(&base64)?.len(), max);
        let last = base64.len();
        base64.replace_range(last - 2.., "A=");
        assert!(decode_artifact_base64(&base64).unwrap_err().to_string().contains("4 MiB"));
        for invalid in ["", "AAAA====", "AA=A", "AA", "AA-_", "AB==", "AAB=", "===="] {
            assert!(decode_artifact_base64(invalid).is_err(), "{invalid:?}");
        }

        let temp = tempfile::tempdir()?;
        let path_policy = || panic!("invalid arguments must not consult the path policy");
        for args in [json!({}), json!({ "path": "a.png", "data_base64": "AAAA" })] {
            let error = store_local_artifact(temp.path(), &args, path_policy).unwrap_err();
            assert!(error.to_string().contains("exactly one"));
        }
        let args = json!({ "path": "a.png", "target": "0/0" });
        let error = store_local_artifact(temp.path(), &args, path_policy).unwrap_err();
        assert!(error.to_string().contains("accepts only"));
        let hostile = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
        let args = json!({ "data_base64": crate::gui::base64(hostile) });
        let error = store_local_artifact(temp.path(), &args, path_policy).unwrap_err();
        assert!(error.downcast_ref::<artifact::ValidationError>().is_some());
        Ok(())
    }

    #[test]
    fn startup_requires_an_archive_for_either_scope_list() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().to_path_buf();
        let list = root.join("scope.txt");
        std::fs::write(&list, "0/1\n")?;
        let mut open = crate::scope::WriteScope::from_args(&[])?;
        assert!(!open.has_declarations());
        bind_startup_scope(&mut open, Err(anyhow::anyhow!("no archive root")))?;
        bind_startup_scope(&mut open, Ok(root.clone()))?;

        for flag in ["--allow", "--beneath"] {
            let args = [flag.to_string(), list.to_string_lossy().into_owned()];
            let mut scope = crate::scope::WriteScope::from_args(&args)?;
            assert!(scope.has_declarations());
            assert!(
                bind_startup_scope(&mut scope, Err(anyhow::anyhow!("no archive root"))).is_err()
            );
            assert!(bind_startup_scope(&mut scope, Ok(root.clone())).is_err());
        }
        // Opening a database file is insufficient if it has no archive identity to bind.
        drop(crate::open_db(&root)?);
        let args = ["--allow".to_string(), list.to_string_lossy().into_owned()];
        let mut scope = crate::scope::WriteScope::from_args(&args)?;
        assert!(bind_startup_scope(&mut scope, Ok(root)).is_err());
        Ok(())
    }

    const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

    fn reply(server: &mut Server, message: Value) -> Value {
        let line = server
            .handle_line(&message.to_string())
            .expect("JSON-RPC reply");
        serde_json::from_str(&line).expect("valid JSON reply")
    }

    fn initialize(server: &mut Server, version: &str) -> Value {
        reply(
            server,
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": { "protocolVersion": version },
            }),
        )
    }

    #[test]
    fn card_readback_agrees_on_identity_for_filing_bookmarks_and_addresses() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (address, _) = crate::ops::create_topic(
            root, crate::Access::Agent, crate::Workspace::Agent, "# Card\n\nBody.\n",
        ).unwrap();
        let conn = crate::open_existing_db(root).unwrap();
        let card_id = crate::coord::card_id_of(&conn, &address).unwrap();
        let filing = crate::coord::identity(&conn, &card_id).unwrap().unwrap().filing_coord_id.unwrap();
        let bookmark = format!("place:{filing}");
        let scope = crate::scope::WriteScope::default();
        let single = card_read(root, "get_card", &json!({"at":bookmark}), &scope).unwrap();
        let bulk = card_read(root, "get_cards", &json!({"addresses":[address, bookmark]}), &scope).unwrap();
        assert_eq!(single["requested"], bookmark);
        assert_eq!(single["station"]["coord_id"], filing);
        assert_eq!(bulk["cards"][0]["requested"], address);
        for key in ["requested", "address", "card_id", "tree", "coord_id"] {
            assert_eq!(single[key], bulk["cards"][1][key], "{key}");
        }
    }

    #[test]
    fn edit_patience_is_a_bounded_whole_number_of_seconds() {
        let default = std::time::Duration::from_secs(20);
        assert_eq!(patience_seconds(None), (default, None));
        assert_eq!(
            patience_seconds(Some("180")),
            (std::time::Duration::from_secs(180), None)
        );
        assert_eq!(
            patience_seconds(Some(" 1 ")),
            (std::time::Duration::from_secs(1), None)
        );
        assert_eq!(
            patience_seconds(Some("300")),
            (std::time::Duration::from_secs(300), None)
        );
        // An unreadable or out-of-range value keeps the ordinary short bound instead of hanging
        // a write, and its one note repeats the refused value and the default that applied.
        for value in ["0", "301", "-5", "1.5", "abc", ""] {
            let (patience, note) = patience_seconds(Some(value));
            assert_eq!(patience, default, "{value}");
            let note = note.unwrap_or_else(|| panic!("{value} is refused with a note"));
            assert!(note.contains(&format!("ZT_EDIT_PATIENCE={value}")), "{note}");
            assert!(note.contains("1 through 300"), "{note}");
            assert!(note.contains("default 20"), "{note}");
        }
    }

    #[test]
    fn insert_card_accepts_the_create_successor_metadata() {
        let tools = tool_definitions();
        let find = |name: &str| {
            tools
                .iter()
                .find(|tool| tool["name"] == name)
                .unwrap()
                .clone()
        };
        let (insert, create) = (find("insert_card"), find("create_successor"));
        let insert_fields = insert["inputSchema"]["properties"].as_object().unwrap();
        for field in create["inputSchema"]["properties"]
            .as_object()
            .unwrap()
            .keys()
        {
            if !["at", "kind", "verified_quotes"].contains(&field.as_str()) {
                assert!(insert_fields.contains_key(field), "insert_card is missing `{field}`");
            }
        }
        assert!(insert_fields.contains_key("hub_level"));
        let edit = find("edit_card");
        assert_eq!(
            create["inputSchema"]["properties"]["verified_quotes"],
            edit["inputSchema"]["properties"]["verified_quotes"],
        );
    }

    #[test]
    fn initialize_negotiates_a_known_protocol_version() {
        let mut server = Server::default();
        let reply = initialize(&mut server, "2025-06-18");
        assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(reply["result"]["serverInfo"]["name"], "zt");
        let reply = initialize(&mut Server::default(), "1999-01-01");
        assert_eq!(reply["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    }

    #[test]
    fn initialize_with_null_id_leaves_the_server_new() {
        let mut server = Server::default();
        let response = reply(
            &mut server,
            json!({
                "jsonrpc": "2.0", "id": null, "method": "initialize",
                "params": { "protocolVersion": "2025-06-18" },
            }),
        );
        assert_eq!(response["error"]["code"], -32600);
        assert_eq!(response.get("id"), Some(&Value::Null));
        assert_eq!(server.state, State::New);
    }

    #[test]
    fn invalid_initialize_params_leave_the_server_new() {
        let mut server = Server::default();
        let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" });
        assert_eq!(reply(&mut server, request.clone())["error"]["code"], -32602);
        assert_eq!(server.state, State::New);
        for params in [json!([]), Value::Null, json!({}), json!({ "protocolVersion": 42 })] {
            let mut message = request.clone();
            message["params"] = params;
            let response = reply(&mut server, message.clone());
            assert_eq!(response["error"]["code"], -32602, "{message}");
            assert_eq!(response["id"], 1);
            assert_eq!(server.state, State::New, "{message}");
        }
        let response = initialize(&mut server, "2025-06-18");
        assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(server.state, State::AwaitInitialized("2025-06-18"));
    }

    /// S17-AC01/AC02 (#140): the server's instructions carry the owner's Lock policy in the
    /// agent's own terms — a locked Card stays readable and linkable, the thought continues in
    /// another tree, only the owner changes Locks — and never a Lock route, a token or a bypass.
    #[test]
    fn initialize_states_the_lock_policy_without_a_route_or_a_token() {
        let mut server = Server::default();
        let reply = initialize(&mut server, "2025-06-18");
        let said = reply["result"]["instructions"].as_str().unwrap();
        let lower = said.to_lowercase();
        for expected in [
            "`lock`",
            "locked tree",
            "read and link",
            "another, unlocked tree",
            "only the owner changes locks",
            "`card_locked`",
            "planning error",
            "do not retry",
            "access",
            "database",
        ] {
            assert!(lower.contains(expected), "the instructions never say {expected}: {said}");
        }
        // R325: agent-facing material names no Lock route and no way to acquire a token or a
        // different Access; the owner's own GUI stays out of the agent's instructions.
        for refused in ["/api/", "X-ZT-Token", "zt-token", "token=", "cannot be bypassed by", "unlock_card", "lock_card"] {
            assert!(!said.contains(refused), "the instructions mention {refused}: {said}");
        }
        // S28 (#170): the instructions state the check contract's two answers — accepted advice is
        // stored with the Card, a card_check refusal is content to fix, and the gate stage is the
        // archive's, not the client's.
        for expected in ["`card_check`", "advice", "warnings", "gate.stage"] {
            assert!(lower.contains(expected), "the instructions never say {expected}: {said}");
        }
        // #227: the instructions state the Write scope's refusal as a planning stop, beside the
        // Lock's, and the Topic title rule's refusal.
        for expected in ["write scope", "`scope_refused`", "`topic_exists`", "file the card under that topic"] {
            assert!(lower.contains(expected), "the instructions never say {expected}: {said}");
        }
    }

    #[test]
    fn operational_requests_require_both_steps_of_initialization() {
        let mut server = Server::default();
        let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
        let ping = json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" });
        let call = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call" });
        let initialized_request =
            json!({ "jsonrpc": "2.0", "id": 5, "method": "notifications/initialized" });
        assert!(server.handle_line(INITIALIZED).is_none());
        assert_eq!(server.state, State::New);
        assert_eq!(reply(&mut server, list.clone())["error"]["code"], -32002);
        assert_eq!(reply(&mut server, ping.clone())["error"]["code"], -32002);

        initialize(&mut server, "2025-06-18");
        assert_eq!(server.state, State::AwaitInitialized("2025-06-18"));
        assert_eq!(reply(&mut server, list.clone())["error"]["code"], -32002);
        assert_eq!(
            reply(&mut server, initialized_request)["error"]["code"],
            -32002
        );
        assert_eq!(reply(&mut server, call)["error"]["code"], -32002);
        assert_eq!(reply(&mut server, ping)["result"], json!({}));
        assert_eq!(initialize(&mut server, "2025-03-26")["error"]["code"], -32600);
        assert_eq!(server.state, State::AwaitInitialized("2025-06-18"));

        assert!(server.handle_line(INITIALIZED).is_none());
        assert_eq!(server.state, State::Ready("2025-06-18"));
        assert!(reply(&mut server, list)["result"]["tools"].is_array());
        assert_eq!(initialize(&mut server, "2025-03-26")["error"]["code"], -32600);
        assert_eq!(server.state, State::Ready("2025-06-18"));
    }

    #[test]
    fn invalid_json_rpc_envelopes_get_invalid_request_errors() {
        let mut server = Server::default();
        initialize(&mut server, "2025-06-18");
        for message in [
            json!({ "id": 2, "method": "ping" }),
            json!({ "jsonrpc": "1.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": 2.0, "method": "notifications/initialized" }),
            json!({ "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0" }),
            json!({ "jsonrpc": "2.0", "method": 42 }),
            json!({ "jsonrpc": "2.0", "method": "ping", "id": true }),
            json!({ "jsonrpc": "2.0", "method": "ping", "params": null }),
            json!(42),
        ] {
            let response = reply(&mut server, message.clone());
            assert_eq!(response["jsonrpc"], "2.0", "{message}");
            assert_eq!(response["error"]["code"], -32600, "{message}");
        }
        assert_eq!(server.state, State::AwaitInitialized("2025-06-18"));
    }

    #[test]
    fn ping_accepts_only_string_or_integer_request_ids() {
        let mut server = Server::default();
        initialize(&mut server, "2025-06-18");
        assert!(server.handle_line(INITIALIZED).is_none());
        for id in [Value::Null, json!(1.5), json!(1.0), json!(true), json!([]), json!({})] {
            let response = reply(&mut server, json!({ "jsonrpc": "2.0", "id": id, "method": "ping" }));
            assert_eq!(response["error"]["code"], -32600, "{id}");
            assert_eq!(response.get("id"), Some(&Value::Null));
        }
        for id in [json!("ping"), json!(i64::MIN), json!(u64::MAX)] {
            let response = reply(&mut server, json!({ "jsonrpc": "2.0", "id": id, "method": "ping" }));
            assert_eq!(response["id"], id);
            assert_eq!(response["result"], json!({}));
        }
    }

    #[test]
    fn json_rpc_batches_are_scoped_to_the_negotiated_version() {
        let ping = json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" });
        let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let batch = json!([notification, ping, 42]);
        let mut server = Server::default();
        assert_eq!(reply(&mut server, batch.clone())["error"]["code"], -32600);
        assert_eq!(server.state, State::New);

        for &version in PROTOCOL_VERSIONS {
            let mut server = Server::default();
            initialize(&mut server, version);
            let response = reply(&mut server, batch.clone());
            if version == "2025-03-26" {
                assert_eq!(server.state, State::Ready(version));
                assert_eq!(
                    response,
                    json!([
                        { "jsonrpc": "2.0", "id": 2, "result": {} },
                        { "jsonrpc": "2.0", "id": null, "error": {
                            "code": -32600, "message": "invalid request: expected a JSON object"
                        } },
                    ])
                );
                assert_eq!(reply(&mut server, json!([]))["error"]["code"], -32600);
                assert!(server.handle_line(&format!("[{INITIALIZED}]")).is_none());
                let response = reply(&mut server, json!([ping]));
                assert_eq!(response, json!([{ "jsonrpc": "2.0", "id": 2, "result": {} }]));
            } else {
                assert_eq!(response["error"]["code"], -32600, "{version}");
                assert_eq!(server.state, State::AwaitInitialized(version));
                assert!(server.handle_line(INITIALIZED).is_none());
                assert_eq!(reply(&mut server, batch.clone())["error"]["code"], -32600, "{version}");
            }
        }
    }

    #[test]
    fn structured_content_requires_protocol_2025_06_18_or_later() {
        for &version in PROTOCOL_VERSIONS {
            for (payload, is_error) in [
                (json!({ "ok": true }), false),
                (json!({ "error": "failed" }), true),
            ] {
                let result = tool_result(version, payload.clone(), is_error, false);
                assert_eq!(result["isError"], is_error, "{version}");
                let text = result["content"][0]["text"].as_str().unwrap();
                assert_eq!(serde_json::from_str::<Value>(text).unwrap(), payload);
                if matches!(version, "2024-11-05" | "2025-03-26") {
                    assert!(result.get("structuredContent").is_none(), "{version}");
                } else {
                    assert_eq!(result["structuredContent"], payload, "{version}");
                }
            }
        }
    }

    #[test]
    fn experimental_capabilities_negotiate_only_version_one_objects() {
        let mut server = Server::default();
        let response = reply(&mut server, json!({
            "jsonrpc":"2.0", "id":1, "method":"initialize", "params": {
                "protocolVersion":"2025-11-25", "capabilities":{"experimental":{
                    "ztCompactResults":{"version":1},
                    "ztRestrictedBatch":{"version":1},
                    "ztCorpusExport":{"version":1},
                    "unknown":{"version":1}
                }}
            }
        }));
        assert_eq!(response["result"]["capabilities"]["experimental"], json!({
            "ztCompactResults":{"version":1}, "ztRestrictedBatch":{"version":1},
            "ztCorpusExport":{"version":1}
        }));

        let response = reply(&mut Server::default(), json!({
            "jsonrpc":"2.0", "id":1, "method":"initialize", "params": {
                "protocolVersion":"2025-06-18", "capabilities":{"experimental":{
                    "ztCompactResults":true, "ztRestrictedBatch":{"version":1.0},
                    "ztCorpusExport":{"version":2}
                }}
            }
        }));
        assert_eq!(response["result"]["capabilities"], json!({"tools":{"listChanged":false}}));
    }

    #[test]
    fn compact_content_requires_a_successful_structured_object() {
        let object = json!({"value":"正文"});
        let compact = tool_result("2025-06-18", object.clone(), false, true);
        assert_eq!(compact, json!({
            "content":[{"type":"text","text":"Structured result."}],
            "structuredContent":object,
            "isError":false,
        }));
        for (version, value, is_error) in [
            ("2025-03-26", object.clone(), false),
            ("2025-06-18", object.clone(), true),
            ("2025-11-25", json!(["正文"]), false),
            ("2025-11-25", json!(null), false),
        ] {
            assert_eq!(
                tool_result(version, value.clone(), is_error, true),
                tool_result(version, value, is_error, false),
            );
        }
    }

    #[test]
    fn overflowing_writer_counts_without_retaining_the_tail() {
        let mut prefix = b"[1,".to_vec();
        let mut writer = LimitedWriter { buffer: &mut prefix, limit: 7, actual: 0 };
        let text = "正文\n".repeat(1000);
        serde_json::to_writer(&mut writer, &text).unwrap();
        assert_eq!(writer.actual, serde_json::to_vec(&text).unwrap().len());
        assert_eq!(prefix.len(), 10);
        assert!(prefix.starts_with(b"[1,"));
    }

    #[test]
    fn bounded_reply_measures_encoded_json_rpc_bytes() {
        let value = json!({
            "jsonrpc":"2.0", "id":"正文",
            "result":tool_result("2025-06-18", json!({"body":"正文\n".repeat(50)}), false, true),
        });
        let mut buffer = Vec::new();
        let expected = value.to_string();
        let size = expected.len();
        let reply = || Reply { value: value.clone(), bounded_version: Some("2025-06-18"), telemetry: None };
        reply().write(&mut buffer, size).unwrap();
        assert_eq!(buffer.as_slice(), expected.as_bytes());
        buffer.clear();
        reply().write(&mut buffer, size - 1).unwrap();
        let smaller: Value = serde_json::from_slice(&buffer).unwrap();
        assert_eq!(smaller["id"], "正文");
        assert_eq!(smaller["result"]["isError"], true);
        let error = &smaller["result"]["structuredContent"];
        assert_eq!(error["code"], "read_limit");
        assert_eq!(error["limit_kind"], "reply_bytes");
        assert_eq!(error["actual"], size);
        assert_eq!(error["limit"], size - 1);
    }

    #[test]
    fn standalone_edit_card_rejects_non_string_base() {
        let mut server = Server::default();
        initialize(&mut server, "2025-06-18");
        assert!(server.handle_line(INITIALIZED).is_none());
        for base in [json!(42), json!(true), json!([]), json!({}), Value::Null] {
            let response = reply(
                &mut server,
                json!({
                    "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                    "params": {
                        "name": "edit_card",
                        "arguments": { "at": "0/1", "body": "Replacement", "base": base },
                    },
                }),
            );
            assert_eq!(response["error"]["code"], -32602, "{base}");
            assert_eq!(response["error"]["message"], "edit_card argument `base` must be a string");
        }
    }

    #[test]
    fn notifications_get_no_reply_and_unknown_methods_are_errors() {
        let mut server = Server::default();
        initialize(&mut server, "2025-06-18");
        assert!(server.handle_line(INITIALIZED).is_none());
        let reply: Value = serde_json::from_str(
            &server
                .handle_line(r#"{"jsonrpc":"2.0","id":"x","method":"bogus"}"#)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(reply["error"]["code"], -32601);
        let reply: Value = serde_json::from_str(&server.handle_line("{not json").unwrap()).unwrap();
        assert_eq!(reply["error"]["code"], -32700);
    }

    #[test]
    fn every_tool_has_a_unique_name_and_object_schema() {
        let tools = tool_definitions();
        let mut names = tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect::<Vec<_>>();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), tools.len());
        for tool in &tools {
            assert_eq!(tool["inputSchema"]["type"], "object");
            for required in tool["inputSchema"]["required"].as_array().unwrap() {
                assert!(
                    tool["inputSchema"]["properties"]
                        .get(required.as_str().unwrap())
                        .is_some()
                );
            }
        }
    }

    #[test]
    fn new_trees_cannot_target_the_human_workspace() {
        // A create names the agent Workspace by default; MCP writes as the agent, whose Access refuses
        // the human Workspace in every writer (S6 #234 moved the check into the writers).
        assert_eq!(
            ops::requested_workspace(&json!({})).unwrap(),
            crate::Workspace::Agent
        );
        let human = ops::requested_workspace(&json!({ "workspace": "human" })).unwrap();
        assert!(ACCESS.ensure_writable(human).is_err());
    }
}

/// The largest encoded read reply this connection returns. An LLM client keeps the 8 MiB default, so a tool result
/// stays small; a program client (zt-digest through zt-check's MCP client) may raise it for its own `zt mcp` process
/// with `ZT_READ_LIMIT_BYTES`, up to 256 MiB (atkinson2015lectures, 2026-11-01: the 4,400-Card tree of one book was
/// an 8.8 MB `get_tree` reply even without bodies). A value that does not parse, or one below the default, keeps it.
fn reply_limit() -> usize {
    reply_limit_from(std::env::var("ZT_READ_LIMIT_BYTES").ok().as_deref())
}

fn reply_limit_from(value: Option<&str>) -> usize {
    const DEFAULT: usize = 8 * 1024 * 1024;
    const MAX: usize = 256 * 1024 * 1024;
    value.and_then(|v| v.trim().parse::<usize>().ok()).map(|v| v.clamp(DEFAULT, MAX)).unwrap_or(DEFAULT)
}

#[cfg(test)]
mod reply_limit_tests {
    #[test]
    fn a_program_client_may_raise_the_reply_limit_for_its_connection() {
        assert_eq!(super::reply_limit_from(None), 8 * 1024 * 1024);
        assert_eq!(super::reply_limit_from(Some("67108864")), 64 * 1024 * 1024);
        assert_eq!(super::reply_limit_from(Some("1024")), 8 * 1024 * 1024, "never below the default");
        assert_eq!(super::reply_limit_from(Some("999999999999")), 256 * 1024 * 1024, "capped");
        assert_eq!(super::reply_limit_from(Some("many")), 8 * 1024 * 1024);
    }
}
