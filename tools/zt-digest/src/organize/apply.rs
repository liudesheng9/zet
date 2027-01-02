//! `zt-digest organize-apply` (organize-apply.ps1): carries out the Topic merges and Card moves
//! that Opus decided in the Organize stage (<Work>\decisions.json) and logs them in applied.json.
//!
//! A merge moves the first Card of the dropped Topic (`<n>/1`, with every Card after it) to the
//! next free Side successor slot of `under` (a Card of the kept Topic; default `<keep>/1`), then
//! deletes the emptied Topic root. A move puts one Card with its successors under `under` the
//! same way. Prepared runs save an identified write before committing it. Other runs use the
//! helper with -Moves <Work>\moves.jsonl. Every later address is translated through the
//! `moved` maps zt returns, so a decision written before
//! the first move still names the right Card. It refuses a decision that names a Literature tree
//! Card, a Model Card or part, a Hub Card, or a Topic that is not the agent's, and a drop root
//! that still holds Cards after its move. `notes` are not applied here (the workflow hands them
//! to a card cycle, `zt-digest card -Notes`); their addresses follow the moves, and decisions.json
//! is written again. Prints {"merges","moves","refused","blocked","renamed","complete"}.
//!
//! Tree Lock (#139, S16): the stage reads a Locked tree like any other. Before a decision writes,
//! it asks the archive for the plan of its own move (`move_card` without `confirm`), which runs the
//! real Lock, pin, destination and Link-rewrite checks and answers their typed `card_locked`
//! refusal; a merge also checks the emptied root it would delete and every Link the `into`
//! re-pointing would rewrite. A blocked decision keeps its Cards in place, is reported with the
//! archive's own refusal, and no effect of it is dropped to make the run succeed: a decision whose
//! addresses belong to a blocked one is reported as its dependent. A Lock that appears after the
//! plan stops the affected write (the archive's refusal, `applied.json` written, exit 2) and keeps
//! the receipts already committed. `-DryRun` previews every mapping, into re-pointing and Side
//! compaction without writing.

use super::common::{Lazy, prop, pstr};
use crate::args::Args;
use crate::calls;
use crate::canon;
use crate::ledger::CommitRelocation;
use crate::lockcheck;
use crate::ps::{self, eq, field};
use crate::util;
use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

static ROOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\d+/0$").unwrap());
static ROOT_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/0$").unwrap());
static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\d+$").unwrap());
static LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z]+$").unwrap());

/// `$text.Substring($start)` in UTF-16 units.
fn substring16(text: &str, start: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for ch in text.chars() {
        if used >= start {
            out.push(ch);
        }
        used += ch.len_utf16();
    }
    out
}

/// Keep checkpoint order while indexing both original addresses and current targets.
#[derive(Default)]
struct Relocations {
    entries: Vec<(String, String)>,
    by_original: HashMap<String, usize>,
    by_target: HashMap<String, HashSet<usize>>,
    net_count: usize,
}

impl Relocations {
    fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.entries.iter().map(|(old, new)| (old, new))
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn insert(&mut self, old: &str, new: String) {
        let index = match self.by_original.entry(ps::key(old)) {
            std::collections::hash_map::Entry::Occupied(entry) => {
                let index = *entry.get();
                let (original, previous) = &mut self.entries[index];
                self.net_count -= (original != previous) as usize;
                let old_targets = self.by_target.get_mut(previous).expect("indexed relocation");
                old_targets.remove(&index);
                if old_targets.is_empty() {
                    self.by_target.remove(previous);
                }
                previous.clone_from(&new);
                index
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                let index = self.entries.len();
                entry.insert(index);
                self.entries.push((old.to_owned(), new.clone()));
                index
            }
        };
        self.net_count += (self.entries[index].0 != new) as usize;
        self.by_target.entry(new).or_default().insert(index);
    }

    /// Resolve one simultaneous receipt against the targets held before it.
    fn changes<'a>(
        &'a self, moved: &'a BTreeMap<String, String>,
    ) -> impl Iterator<Item = (&'a str, &'a str)> {
        moved.iter().flat_map(move |(old, new)| {
            let targets = self.by_target.get(old);
            let added = (targets.is_none() && !self.by_original.contains_key(&ps::key(old)))
                .then_some((old.as_str(), new.as_str()));
            targets.into_iter().flatten().map(move |&index| {
                (self.entries[index].0.as_str(), new.as_str())
            }).chain(added)
        })
    }

    fn net_count_after(&self, moved: &BTreeMap<String, String>) -> usize {
        let mut count = self.net_count;
        for (old, new) in self.changes(moved) {
            if let Some(&index) = self.by_original.get(&ps::key(old)) {
                count -= (old != self.entries[index].1.as_str()) as usize;
            }
            count += (old != new) as usize;
        }
        count
    }
}

/// Translate an exact address or its longest moved ancestor in the original decision.
fn get_now(map: &Relocations, address: &str) -> String {
    let normalized = ps::culture(address);
    if let Some(&index) = map.by_original.get(&ps::key(&normalized)) {
        return map.entries[index].1.clone();
    }
    for (end, delimiter) in normalized.rmatch_indices(['|', '/']) {
        let prefix = &normalized[..end];
        if let Some(&index) = map.by_original.get(&ps::key(prefix)) {
            let (old, now) = &map.entries[index];
            if old.as_str() == prefix && ps::starts_with(address, &format!("{old}{delimiter}")) {
                return now.clone() + &substring16(address, ps::len16(old));
            }
        }
    }
    address.to_owned()
}

#[derive(Debug)]
struct TreeRow {
    address: String,
    side: bool,
}

#[derive(Debug)]
struct TreeIndex {
    rows: Vec<TreeRow>,
    children: HashMap<String, Vec<usize>>,
    last_side: HashMap<String, i64>,
}

impl TreeIndex {
    fn new(cards: &[Value]) -> Self {
        let mut index = Self {
            rows: Vec::with_capacity(cards.len()),
            children: HashMap::new(),
            last_side: HashMap::new(),
        };
        for card in cards {
            let address = pstr(card, "address");
            let parent = ps::culture(&pstr(card, "parent")).to_lowercase();
            index.children.entry(parent).or_default().push(index.rows.len());
            // Count every address below a side slot, even if no row for the slot itself was read.
            let normalized = ps::culture(&address);
            for (end, _) in normalized.match_indices('|') {
                let prefix = &normalized[..end];
                let rest;
                let suffix = if normalized.as_ref() == address {
                    &address[end + 1..]
                } else {
                    rest = substring16(&address, ps::len16(prefix) + 1);
                    &rest
                };
                let label = suffix.split('|').next().unwrap_or_default();
                if LABEL.is_match(label) {
                    let number = label.encode_utf16().fold(0, |n, ch| n * 26 + (ch as i64 - 96));
                    let last = index.last_side.entry(prefix.to_owned()).or_default();
                    *last = (*last).max(number);
                }
            }
            index.rows.push(TreeRow { address, side: eq(&pstr(card, "edge"), "side") });
        }
        index
    }

    fn destination(&self, under: &str) -> String {
        let mut n = self.last_side.get(under).copied().unwrap_or(0) + 1;
        let mut label = String::new();
        while n > 0 {
            n -= 1;
            label.insert(0, char::from_u32(97 + (n % 26) as u32).unwrap_or('a'));
            n /= 26;
        }
        format!("{under}|{label}")
    }
}

/// `Test-Movable`: why a Card may not move, or None.
fn test_movable(card: Option<&Value>, what: &str) -> Option<String> {
    let Some(card) = card else { return Some(format!("{what} does not exist")) };
    if !eq(&pstr(card, "workspace"), "agent") {
        return Some(format!("{what} is not in the agent Workspace"));
    }
    let kind = pstr(card, "type");
    if ps::is_in(&kind, &["model", "hub"]) {
        return Some(format!("{what} is a {kind} Card"));
    }
    if eq(&pstr(card, "kind"), "literature") || (ps::truthy(prop(card, "tree")) && !DIGITS.is_match(&pstr(card, "tree"))) {
        return Some(format!("{what} is in a Literature tree"));
    }
    None
}

/// What one checked effect of a decision came to.
enum Check {
    /// The effect may run, with its previewed structural facts.
    Ok(Value),
    /// An active Lock keeps it in place: the archive's own refusal, or the plan's own facts.
    Blocked(Value),
    /// The decision breaks an ordinary rule (a Model Card, a Literature Card, a missing Card).
    Refused(String),
}

/// One plan item the run left in place, with the addresses it owns: a later decision that names
/// one of them waits for this one instead of being checked on its own facts.
struct Withheld {
    decision: String,
    address: String,
    /// The tree a blocked merge owns (its dropped Topic), or "" for a move.
    tree: String,
    /// The addresses a blocked move would have renamed (`mapping` keys and values).
    owns: Vec<String>,
    refusal: Value,
}

impl Withheld {
    fn to_json(&self) -> Value {
        json!({
            "decision": self.decision, "address": self.address, "tree": self.tree,
            "owns": self.owns, "refusal": self.refusal,
        })
    }

    fn from_json(value: &Value) -> Result<Self> {
        let text = |key: &str| -> Result<String> {
            value[key].as_str().map(str::to_owned)
                .with_context(|| format!("invalid Organize progress: withheld {key}"))
        };
        Ok(Self {
            decision: text("decision")?,
            address: text("address")?,
            tree: text("tree")?,
            owns: serde_json::from_value(value["owns"].clone())?,
            refusal: value["refusal"].clone(),
        })
    }
}

struct MergeCheckpoint<'a> {
    path: &'a str,
    value: &'a mut Value,
    step: usize,
}

enum WriteOutcome {
    Applied(Option<String>),
    Refused(Value),
}

fn write_op_key(run: &str, step: usize, tool: &str) -> Result<String> {
    ensure!(
        !run.is_empty() && run.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'),
        "invalid Organize operation ID"
    );
    let sub = match tool {
        "move_card" => "move",
        "delete_card" => "delete",
        _ => anyhow::bail!("unsupported Organize write: {tool}"),
    };
    Ok(format!("{run}/organize/1/step_{step}/{sub}_0"))
}

fn write_item(saved: &MergeCheckpoint<'_>, tool: &str, arguments: Value) -> Result<Value> {
    let run = saved.value["op_id"].as_str().context("missing Organize operation ID")?;
    let key = write_op_key(run, saved.step, tool)?;
    Ok(json!({"op_key": key, "client_ref": "0", "tool": tool, "arguments": arguments}))
}

fn write_receipt<'a>(reply: &'a Value, item: &Value) -> Result<&'a Value> {
    reply["results"].as_array().filter(|rows| rows.len() == 1)
        .and_then(|rows| rows.first())
        .filter(|row| row["op_key"] == item["op_key"] && row["client_ref"] == "0"
            && row["replayed"].is_boolean() && row["result"].is_object())
        .context("Organize write returned no matching receipt")
}

fn primary_move<'a>(item: &'a Value, result: &'a Value) -> Result<Option<(&'a str, &'a str)>> {
    if item["tool"] != "move_card" {
        return Ok(None);
    }
    let at = item["arguments"]["at"].as_str().context("missing Organize move source")?;
    let to = result["address"].as_str().filter(|at| !at.is_empty())
        .context("missing Organize move destination in receipt")?;
    Ok(Some((at, to)))
}

fn step_moves(
    mut moved: BTreeMap<String, String>, primary_move: Option<(&str, &str)>,
) -> BTreeMap<String, String> {
    if let Some((old, new)) = primary_move {
        moved.entry(old.to_owned()).or_insert_with(|| new.to_owned());
    }
    moved.retain(|old, new| !eq(old, new));
    moved
}

fn checkpoint_relocations(checkpoint: &Value, moves: &BTreeMap<String, String>) -> Result<Vec<CommitRelocation>> {
    if let Some(steps) = checkpoint.get("commit_relocations") {
        let mut steps = steps.as_array().context("invalid Organize checkpoint commit relocations")?
            .iter().map(CommitRelocation::from_json).collect::<Result<Vec<_>>>()?;
        steps.retain(|step| !step.moves.is_empty());
        return Ok(steps);
    }
    if moves.is_empty() {
        return Ok(Vec::new());
    }
    // The legacy aggregate revision cannot identify when each move committed.
    Ok(vec![CommitRelocation {
        moves: moves.clone(), archive_revision: None,
    }])
}

struct Organizer {
    work: String,
    dry_run: bool,
    /// Old address → address now ([ordered]@{}: keys ignore case).
    map: Relocations,
    zt: Lazy,
    /// `get_card` answers, by exact address (an address is case significant once read).
    cards: HashMap<String, Option<Value>>,
    /// Structural indexes keyed by tree id for the current read view.
    trees: HashMap<String, TreeIndex>,
    /// The Lock and pin facts every read answered, one read each.
    facts: HashMap<String, lockcheck::Facts>,
    done: Vec<Value>,
    refused: Vec<Value>,
    blocked: Vec<Value>,
    preview: Vec<Value>,
    withheld: Vec<Withheld>,
    stopped: Option<Value>,
}

impl Organizer {
    fn new(work: String, dry_run: bool) -> Self {
        Self {
            work,
            dry_run,
            map: Relocations::default(),
            zt: Lazy::new(),
            cards: HashMap::new(),
            trees: HashMap::new(),
            facts: HashMap::new(),
            done: Vec::new(),
            refused: Vec::new(),
            blocked: Vec::new(),
            preview: Vec::new(),
            withheld: Vec::new(),
            stopped: None,
        }
    }

    fn moved(&self) -> Map<String, Value> {
        self.map.iter().map(|(old, new)| (old.clone(), json!(new))).collect()
    }

    fn save_progress(
        &self, checkpoint: &mut Value, path: &str, completed_steps: usize, merge_move_done: bool,
    ) -> Result<()> {
        checkpoint["completed_steps"] = json!(completed_steps);
        checkpoint["merge_move_done"] = json!(merge_move_done);
        if !merge_move_done {
            checkpoint["merge_moved_to"] = Value::Null;
        }
        checkpoint["moved"] = Value::Object(self.moved());
        checkpoint["done"] = json!(self.done);
        checkpoint["refused"] = json!(self.refused);
        checkpoint["blocked"] = json!(self.blocked);
        checkpoint["preview"] = json!(self.preview);
        checkpoint["withheld"] = Value::Array(self.withheld.iter().map(Withheld::to_json).collect());
        checkpoint["stopped"] = json!(self.stopped);
        util::write_atomic(path, &ps::json_pretty(checkpoint))
    }

    fn save_merge_move(&self, saved: &mut MergeCheckpoint<'_>, to: &Value) -> Result<()> {
        saved.value["merge_moved_to"] = to.clone();
        self.save_progress(saved.value, saved.path, saved.step, true)
    }

    fn restore_progress(&mut self, checkpoint: &Value) -> Result<usize> {
        // Earlier checkpoints recorded only the operation ID and its opening archive view.
        let Some(count) = checkpoint.get("completed_steps") else {
            return Ok(0);
        };
        let completed_steps = serde_json::from_value(count.clone())
            .context("invalid Organize completed step count")?;
        let moved: BTreeMap<String, String> = serde_json::from_value(checkpoint["moved"].clone())
            .context("invalid Organize progress move map")?;
        for (old, new) in moved {
            self.map.insert(&old, new);
        }
        let rows = |key: &str| -> Result<&Vec<Value>> {
            checkpoint[key].as_array().with_context(|| format!("invalid Organize progress: {key}"))
        };
        self.done = rows("done")?.clone();
        self.refused = rows("refused")?.clone();
        self.blocked = rows("blocked")?.clone();
        self.preview = rows("preview")?.clone();
        self.withheld = rows("withheld")?.iter().map(Withheld::from_json).collect::<Result<_>>()?;
        self.stopped = checkpoint.get("stopped").filter(|value| !value.is_null()).cloned();
        Ok(completed_steps)
    }

    /// `Get-Card`: the Card, or None when it cannot be read.
    fn get_card(&mut self, at: &str) -> Option<Value> {
        if let Some(hit) = self.cards.get(at) {
            return hit.clone();
        }
        let value = match self.zt.get() {
            Ok(zt) => match super::common::read_first(zt, "get_card", json!({ "at": at })) {
                Ok(Value::Null) | Err(_) => None,
                Ok(card) => Some(card),
            },
            Err(_) => None,
        };
        self.cards.insert(at.to_string(), value.clone());
        value
    }

    /// The Cards of one tree, read once. Every row's Lock and pin facts are kept with the read, so
    /// a member or a pinned target is known without another call.
    fn tree_cards(&mut self, tree: &str) -> Result<&TreeIndex> {
        self.tree_cards_with(tree, |zt| {
            super::common::read_first(zt.get()?, "get_tree", json!({"tree": tree}))
        })
    }

    fn tree_cards_with(
        &mut self, tree: &str, read: impl FnOnce(&mut Lazy) -> Result<Value>,
    ) -> Result<&TreeIndex> {
        let slot = match self.trees.entry(tree.to_owned()) {
            std::collections::hash_map::Entry::Occupied(entry) => return Ok(entry.into_mut()),
            std::collections::hash_map::Entry::Vacant(entry) => entry,
        };
        let value = read(&mut self.zt).with_context(|| format!("read Organize tree `{tree}`"))?;
        let cards = prop(&value, "cards").as_array()
            .with_context(|| format!("Organize tree `{tree}` has no cards array"))?;
        for card in cards {
            self.facts.insert(pstr(card, "address"), lockcheck::facts_in(card));
        }
        Ok(slot.insert(TreeIndex::new(cards)))
    }

    /// One Card's Lock and pin facts.
    fn facts(&mut self, at: &str) -> lockcheck::Facts {
        if let Some(hit) = self.facts.get(at) {
            return hit.clone();
        }
        let facts = self.get_card(at).map(|card| lockcheck::facts_in(&card)).unwrap_or_default();
        self.facts.insert(at.to_string(), facts.clone());
        facts
    }

    /// The addresses of the Cards that stay and link `at`: the Links an `into` re-pointing would
    /// rewrite.
    fn inbound(&mut self, at: &str) -> Vec<String> {
        self.get_card(at).map(|card| lockcheck::strings(&card["inbound"])).unwrap_or_default()
    }

    /// The next free Side successor slot of `under`: this tool's own destination.
    fn destination(&mut self, under: &str) -> Result<String> {
        let tree = lockcheck::tree_id(under);
        Ok(self.tree_cards(&tree)?.destination(under))
    }

    /// The complete mapping of moving `at` to `to`: `at` lands at `to` and each of its successors
    /// keeps its path from the moved root (a Direct successor is the next number or `|1`, a Side
    /// successor keeps its label), exactly as the archive's own move plan renames them.
    fn move_mapping(&mut self, at: &str, to: &str) -> Result<Map<String, Value>> {
        let tree = lockcheck::tree_id(at);
        let tree = self.tree_cards(&tree)?;
        let mut mapping = Map::new();
        mapping.insert(at.to_string(), Value::String(to.to_string()));
        let mut queue = vec![(at.to_string(), to.to_string())];
        while let Some((old_parent, new_parent)) = queue.pop() {
            let parent_key = ps::culture(&old_parent).to_lowercase();
            for &index in tree.children.get(&parent_key).into_iter().flatten() {
                let row = &tree.rows[index];
                let address = &row.address;
                if mapping.contains_key(address) {
                    continue;
                }
                let new = if row.side {
                    match address.strip_prefix(&format!("{old_parent}|")) {
                        Some(rest) => format!("{new_parent}|{}", rest.split('|').next().unwrap_or_default()),
                        None => continue,
                    }
                } else {
                    next_direct(&new_parent)
                };
                mapping.insert(address.clone(), Value::String(new.clone()));
                queue.push((address.clone(), new));
            }
        }
        Ok(mapping)
    }

    /// One read-only plan call: the archive answers the plan or its typed `card_locked` refusal.
    /// Nothing is written by a plan.
    fn plan_call(&mut self, tool: &str, arguments: Value, what: &str) -> Result<Check> {
        let call = json!({ "tool": tool, "arguments": arguments });
        let (done, failure) = calls::run(self.zt.get()?, &[call], &mut calls::Options::new())?;
        if let Some(failure) = failure {
            match failure.refusal.clone().filter(is_lock) {
                Some(refusal) => return Ok(Check::Blocked(refusal)),
                None => return Ok(Check::Refused(format!("{what}: {}", failure.lines().first().cloned().unwrap_or_default()))),
            }
        }
        Ok(Check::Ok(done.first().and_then(|entry| entry.value.clone()).unwrap_or(Value::Null)))
    }

    fn plan_move(
        &mut self, at: &str, under: &str, checkpoint: Option<&MergeCheckpoint<'_>>,
    ) -> Result<(Value, Check)> {
        let mut effect = json!({"at": at, "under": under, "to": null, "mapping": {}});
        let check = if let Some(saved) = checkpoint {
            let item = write_item(saved, "move_card", json!({"at": at, "side_of": under}))?;
            match self.apply_batch(json!({"preview": true, "items": [item]})) {
                Ok(Ok(plan)) => {
                    ensure!(plan["complete"] == true, "incomplete Organize move preview");
                    let row = write_receipt(&plan, &item)?;
                    let receipt = &row["result"];
                    let mapping = if row["replayed"] == true { &receipt["moved"] } else { &plan["plan"]["moved"] };
                    let to = mapping[at].as_str().or_else(|| receipt["address"].as_str())
                        .filter(|to| !to.is_empty()).context("Organize move preview has no destination")?;
                    effect["to"] = json!(to);
                    effect["mapping"] = mapping.clone();
                    let lines = plan["plan"].get("plan").filter(|lines| !lines.is_null()).unwrap_or(&receipt["plan"]);
                    Check::Ok(json!({"lines": lines}))
                }
                Ok(Err(refusal)) => Check::Blocked(refusal),
                Err(error) => Check::Refused(format!("the move: {error:#}")),
            }
        } else {
            let to = self.destination(under)?;
            effect["mapping"] = Value::Object(self.move_mapping(at, &to)?);
            effect["to"] = json!(to);
            self.plan_call("move_card", json!({"at": at, "to": to}), "the move")?
        };
        if let Check::Ok(plan) = &check {
            effect["lines"] = plan["lines"].clone();
        }
        Ok((effect, check))
    }

    fn check_write_preview(&mut self, item: &Value, plan: &Value) -> Result<Option<Value>> {
        self.check_write_preview_with(item, plan, |zt, tree| {
            super::common::read_first(zt.get()?, "get_tree_coordinates", json!({
                "tree": tree, "limit": 2, "include_connections": false,
            }))
        })
    }

    fn check_write_preview_with(
        &mut self, item: &Value, plan: &Value,
        read_coordinates: impl FnOnce(&mut Lazy, &str) -> Result<Value>,
    ) -> Result<Option<Value>> {
        ensure!(plan["complete"] == true, "incomplete Organize write preview");
        let row = write_receipt(plan, item)?;
        let replayed = row["replayed"] == true;
        let effects = if replayed { &row["result"] } else { &plan["plan"] };
        if item["tool"] == "delete_card" {
            let at = item["arguments"]["at"].as_str().context("missing Organize delete address")?;
            let deleted = &effects["deleted"];
            ensure!(
                deleted.as_array().is_some_and(|cards| {
                    matches!(cards.as_slice(), [card] if card.as_str().is_some_and(|address| eq(address, at)))
                }),
                "Organize root deletion for `{at}` would delete additional or mismatched Cards: {}",
                util::compact(deleted)
            );
            if !replayed {
                let tree = lockcheck::tree_id(at);
                let reply = read_coordinates(&mut self.zt, &tree)?;
                let revision = plan["archive_revision"].as_u64();
                ensure!(
                    revision.is_some() && reply["archive_revision"].as_u64() == revision,
                    "read_view_changed: Organize delete coordinate check for `{at}`"
                );
                ensure!(
                    !reply["next_cursor"].as_str().is_some_and(|cursor| !cursor.is_empty())
                        && reply["coordinates"].as_array().is_some_and(|rows| {
                            matches!(rows.as_slice(), [row] if row["coord"].as_str().is_some_and(|coord| eq(coord, at)))
                        }),
                    "Organize root deletion for `{at}` found hosted or secondary Coordinates at that revision"
                );
            }
        }
        if !replayed {
            let moved = serde_json::from_value(effects["moved"].clone())
                .context("invalid Organize preview move map")?;
            let primary = primary_move(item, &row["result"])?;
            let net_count = self.map.net_count_after(&step_moves(moved, primary));
            if net_count > 2000 {
                return Ok(Some(json!({
                    "error": "move_limit",
                    "message": "Organize move map exceeds the 2000-Card ledger limit; publish committed moves before continuing"
                })));
            }
        }
        Ok(None)
    }

    /// Returns the committed move destination or a refusal that stops the run.
    fn write(
        &mut self, call: Value, primary_move: Option<(&str, &str)>,
        side_of: Option<&str>, checkpoint: Option<&mut MergeCheckpoint<'_>>,
    ) -> Result<WriteOutcome> {
        if let Some(saved) = checkpoint {
            let tool = call["tool"].as_str().context("missing Organize write tool")?;
            let mut arguments = call["arguments"].as_object().context("invalid Organize write arguments")?.clone();
            arguments.remove("confirm");
            if tool == "move_card" {
                let under = side_of.context("missing Organize Side successor parent")?;
                arguments.remove("to");
                arguments.insert("side_of".into(), json!(under));
            }
            let items = [write_item(saved, tool, Value::Object(arguments))?];
            let plan = match self.apply_batch(json!({"preview": true, "items": items}))? {
                Ok(plan) => plan,
                Err(refusal) => return Ok(WriteOutcome::Refused(refusal)),
            };
            if let Some(refusal) = self.check_write_preview(&items[0], &plan)? {
                return Ok(WriteOutcome::Refused(refusal));
            }
            let confirm = plan["plan_hash"].as_str().filter(|hash| !hash.is_empty())
                .context("Organize write preview has no plan hash")?;
            let request = json!({"items": items, "confirm": confirm});
            // Save the exact request and confirmation before committing. The archive
            // accepts that confirmation again for a replay of the committed receipt.
            let merge_move_done = saved.value["merge_move_done"] == true;
            saved.value["pending_write"] = request.clone();
            self.save_progress(saved.value, saved.path, saved.step, merge_move_done)?;
            let outcome = self.commit_write(&request, saved.value)?;
            saved.value["pending_write"] = Value::Null;
            return Ok(outcome);
        }

        let moves_file = ps::join(&self.work, "moves.jsonl");
        if ps::exists(&moves_file) {
            std::fs::remove_file(&moves_file)?;
        }
        let mut options = calls::Options::new();
        options.moves = moves_file.clone();
        let (_, failure) = calls::run(self.zt.get()?, std::slice::from_ref(&call), &mut options)?;
        if let Some(failure) = failure {
            match failure.refusal.clone().filter(is_lock) {
                Some(refusal) => return Ok(WriteOutcome::Refused(refusal)),
                None => anyhow::bail!("zt: {}", failure.lines().first().cloned().unwrap_or_default()),
            }
        }
        // One write call returns at most one simultaneous move map.
        let mut moved = BTreeMap::new();
        if ps::exists(&moves_file) {
            for line in ps::read_lines(&moves_file)? {
                let entry = ps::parse_json(&line)?;
                if let Some(mapping) = entry["moved"].as_object() {
                    moved.extend(mapping.iter().map(|(old, new)| (old.clone(), ps::s(new))));
                }
            }
        }
        self.compose_write_moves(&step_moves(moved, primary_move), &call);
        Ok(WriteOutcome::Applied(primary_move.map(|(_, to)| to.to_owned())))
    }

    fn apply_batch(&mut self, request: Value) -> Result<std::result::Result<Value, Value>> {
        let raw = self.zt.get()?.request("apply_batch", request)?;
        match calls::identified_batch_reply(raw, "Organize batch reply is not JSON") {
            Ok(reply) => Ok(Ok(reply)),
            Err(error) => match lockcheck::stopped_refusal(&error).filter(is_lock) {
                Some(refusal) => Ok(Err(refusal)),
                None => Err(error),
            },
        }
    }

    fn commit_write(&mut self, request: &Value, checkpoint: &mut Value) -> Result<WriteOutcome> {
        let items = request["items"].as_array().context("missing Organize write items")?;
        let [item] = items.as_slice() else { anyhow::bail!("expected one Organize write item") };
        ensure!(item["op_key"].is_string(), "missing Organize write key");
        ensure!(
            request["confirm"].as_str().is_some_and(|hash| !hash.is_empty()),
            "missing Organize write confirmation"
        );
        let reply = match self.apply_batch(request.clone())? {
            Ok(reply) => reply,
            Err(refusal) => return Ok(WriteOutcome::Refused(refusal)),
        };
        let receipt = write_receipt(&reply, item)?;
        self.accept_write_receipt(item, &receipt["result"], checkpoint)
    }

    fn accept_write_receipt(&mut self, item: &Value, result: &Value, checkpoint: &mut Value) -> Result<WriteOutcome> {
        let moved = serde_json::from_value(result["moved"].clone())
            .context("invalid Organize receipt move map")?;
        let primary_move = primary_move(item, result)?;
        let moved = step_moves(moved, primary_move);
        self.compose_write_moves(&moved, item);
        if !moved.is_empty() {
            let steps = checkpoint["commit_relocations"].as_array_mut().context("missing Organize commit relocations")?;
            let step = CommitRelocation { moves: moved, archive_revision: result["archive_revision"].as_u64() };
            steps.push(step.to_json());
        }
        Ok(WriteOutcome::Applied(primary_move.map(|(_, to)| to.to_owned())))
    }

    fn compose_write_moves(&mut self, moved: &BTreeMap<String, String>, item: &Value) {
        let changes: Vec<_> = self.map.changes(moved)
            .map(|(old, new)| (old.to_owned(), new.to_owned())).collect();
        for (old, new) in changes {
            self.map.insert(&old, new);
        }
        // A move can rewrite inbound links and reverse links in either direction.
        // TreeIndex stores only membership and order. Lock facts also depend on pins.
        let args = &item["arguments"];
        let mut affected = std::collections::HashSet::new();
        let endpoints = match item["tool"].as_str() {
            Some("move_card") if !moved.is_empty() => Some(vec![args["at"].as_str()]),
            Some("delete_card") => Some(vec![args["at"].as_str(), args["into"].as_str()]),
            _ => None,
        };
        if let Some(points) = endpoints && points.iter().all(Option::is_some) {
            for at in points.into_iter().flatten().chain(moved.iter().flat_map(|(a, b)| [a.as_str(), b.as_str()])) {
                affected.insert(lockcheck::tree_id(at));
            }
        }
        if affected.is_empty() || affected.contains("") {
            self.cards.clear();
            self.trees.clear();
            self.facts.clear();
            return;
        }
        let touched = |at: &str| affected.contains(&lockcheck::tree_id(at));
        self.trees.retain(|tree, _| !affected.contains(tree));
        self.facts.retain(|at, facts| !touched(at) && !facts.pinned_by.iter().any(|source| touched(source)));
        self.cards.retain(|at, card| !touched(at) && card.as_ref().is_none_or(|card| {
            ["inbound", "links", "pinned_by"].iter().all(|key| {
                card[key].as_array().is_some_and(|links| links.iter().all(|link| link.as_str().is_some_and(|at| !touched(at))))
            })
        }));
    }

    fn refuse(&mut self, decision: &str, address: &str, reason: String) {
        self.refused.push(entry_of(decision, address, json!({ "reason": reason })));
        self.preview.push(entry_of(decision, address, json!({ "refused": reason })));
    }

    /// Records a decision kept in place: the archive's (or the plan's) own refusal, its complete
    /// effects, whether it is a dependent of another blocked decision, and the addresses it owns.
    fn block(&mut self, decision: &str, address: &str, refusal: Value, effect: Value, tree: &str, owns: Vec<String>) {
        let mut entry = entry_of(
            decision,
            address,
            json!({ "refusal": refusal, "dependent": false, "depends_on": Value::Null }),
        );
        for key in ["drop", "keep", "at", "to", "step"] {
            if let Some(value) = effect.get(key).filter(|value| !value.is_null()) {
                entry[key] = value.clone();
            }
        }
        self.withheld.push(Withheld {
            decision: decision.to_string(),
            address: address.to_string(),
            tree: tree.to_string(),
            owns,
            refusal,
        });
        self.blocked.push(entry);
    }

    /// The blocked decision a later decision waits for, when it names an address that decision
    /// owns. A move in a blocked merge's dropped Topic is a dependent, not a checked plan.
    fn dependent_of(&self, addresses: &[String]) -> Option<Value> {
        for withheld in &self.withheld {
            for address in addresses {
                let owns = if withheld.decision == "merge" {
                    !withheld.tree.is_empty() && eq(&lockcheck::tree_id(address), &withheld.tree)
                } else {
                    withheld.owns.iter().any(|owned| lockcheck::inside(address, owned))
                };
                if owns {
                    return Some(entry_of(
                        &withheld.decision,
                        &withheld.address,
                        json!({ "refusal": withheld.refusal }),
                    ));
                }
            }
        }
        None
    }

    fn block_dependent(&mut self, decision: &str, address: &str, depends_on: Value) {
        let mut refusal = depends_on["refusal"].clone();
        if let Some(object) = refusal.as_object_mut() {
            object.insert("blocked_by".into(), json!("dependent"));
        }
        let entry = entry_of(
            decision,
            address,
            json!({ "refusal": refusal, "dependent": true, "depends_on": depends_on }),
        );
        self.blocked.push(entry);
    }

    /// The delete step of a merge: the emptied root, the Links `into` re-points, and the Side
    /// compaction (a Topic root keeps none).
    fn delete_preview(&mut self, at: &str, into: &str) -> Check {
        let facts = self.facts(at);
        let inbound = self.inbound(at);
        let effect = json!({
            "at": at, "into": into,
            "repointed_in": inbound,
            "side_compaction": [],
        });
        if let Some(lock) = facts.lock {
            return Check::Blocked(lockcheck::blocked_card("delete", at, &lock));
        }
        if !facts.pinned_by.is_empty() {
            return Check::Blocked(lockcheck::blocked_pin("pinned-delete", at, &facts.pinned_by, None));
        }
        for source in &inbound {
            let facts = self.facts(source);
            if let Some(lock) = facts.lock {
                return Check::Blocked(lockcheck::blocked_card("edit", source, &lock));
            }
            match self.get_card(source) {
                Some(card) if !eq(&pstr(&card, "workspace"), "agent") => {
                    return Check::Refused(format!(
                        "the Link from human Card `{source}` cannot be re-pointed to `{into}`"
                    ));
                }
                _ => {}
            }
        }
        Check::Ok(effect)
    }

    fn merge(&mut self, m: &Value, mut checkpoint: Option<MergeCheckpoint<'_>>) -> Result<()> {
        let drop = get_now(&self.map, &field(m, "drop"));
        let keep = get_now(&self.map, &field(m, "keep"));
        if let Some(saved) = checkpoint.as_ref()
            && saved.value["merge_move_done"] == true
        {
            ensure!(
                saved.value["completed_steps"].as_u64() == Some(saved.step as u64),
                "Organize merge checkpoint does not match the current step"
            );
            let preview = self.preview.last()
                .filter(|p| p["decision"] == "merge" && p["drop"] == drop && p["keep"] == keep)
                .context("Organize checkpoint has no matching merge preview")?;
            let move_target = saved.value["merge_moved_to"].as_str()
                .or_else(|| preview["move"]["to"].as_str()).filter(|to| !to.is_empty())
                .context("Organize checkpoint has no merge move destination")?.to_owned();
            return self.finish_merge(m, &drop, &keep, json!(move_target), checkpoint.as_mut());
        }
        let mut why: Option<String> = None;
        if !ROOT.is_match(&drop) || !ROOT.is_match(&keep) {
            why = Some("drop and keep must be Topic roots (<n>/0)".into());
        } else if eq(&drop, &keep) {
            why = Some("drop and keep are the same Topic".into());
        }
        if why.is_none() {
            let drop_root = self.get_card(&drop);
            let keep_root = self.get_card(&keep);
            let agent = |c: &Option<Value>| c.as_ref().is_some_and(|c| eq(&pstr(c, "workspace"), "agent"));
            if !agent(&drop_root) || !agent(&keep_root) {
                why = Some("both Topics must exist in the agent Workspace".into());
            }
        }
        let under = if ps::truthy(&m["under"]) { get_now(&self.map, &field(m, "under")) } else { ROOT_END.replace(&keep, "/1").into_owned() };
        if why.is_none() && !eq(&lockcheck::tree_id(&under), &lockcheck::tree_id(&keep)) {
            why = Some(format!("under `{under}` is not in the kept Topic"));
        }
        if why.is_none() && self.get_card(&under).is_none() {
            why = Some(format!("under `{under}` does not exist"));
        }
        if let Some(why) = why {
            self.refuse("merge", &drop, why);
            return Ok(());
        }
        let first = ROOT_END.replace(&drop, "/1").into_owned();
        if let Some(depends_on) = self.dependent_of(&[drop.clone(), keep.clone()]) {
            self.block_dependent("merge", &drop, depends_on);
            return Ok(());
        }
        let tree = lockcheck::tree_id(&drop);
        let mut effect = json!({ "decision": "merge", "drop": drop, "keep": keep, "under": under });
        // 1. The move of the dropped Topic's first Card with its successors. The archive's own plan
        //    runs the Lock, pin, destination and Link-rewrite checks; a refusal blocks the whole
        //    merge before any write.
        let mut move_target = Value::Null;
        if self.get_card(&first).is_some() {
            match self.plan_move(&first, &under, checkpoint.as_ref()) {
                Ok((move_effect, Check::Blocked(refusal))) => {
                    let mut owns = vec![drop.clone()];
                    owns.extend(move_effect["to"].as_str().map(str::to_owned));
                    effect["step"] = json!("move");
                    effect["move"] = move_effect;
                    self.block("merge", &drop, refusal, effect, &tree, owns);
                    return Ok(());
                }
                Ok((_, Check::Refused(reason))) => {
                    self.refuse("merge", &drop, reason);
                    return Ok(());
                }
                Ok((move_effect, Check::Ok(_))) => {
                    move_target = move_effect["to"].clone();
                    effect["move"] = move_effect;
                }
                Err(error) if checkpoint.is_some() => return Err(error),
                Err(error) => {
                    self.refuse("merge", &drop, format!("{error:#}"));
                    return Ok(());
                }
            }
        }
        // 2. The delete of the emptied root: its own Lock and pins, and every Link `into` would
        //    re-point. Nothing is written when either is refused.
        let delete = match self.delete_preview(&drop, &keep) {
            Check::Blocked(refusal) => {
                effect["step"] = json!("delete");
                effect["delete"] = json!({ "at": drop, "into": keep, "repointed_in": [], "side_compaction": [] });
                self.block("merge", &drop, refusal, effect, &tree, vec![drop.clone(), keep.clone()]);
                return Ok(());
            }
            Check::Refused(reason) => {
                self.refuse("merge", &drop, reason);
                return Ok(());
            }
            Check::Ok(effect_delete) => effect_delete,
        };
        effect["delete"] = delete.clone();
        self.preview.push(effect.clone());
        if self.dry_run {
            self.done.push(json!({ "decision": "merge", "drop": drop, "keep": keep, "moved_to": move_target, "reason": field(m, "reason") }));
            return Ok(());
        }
        // 3. Apply in order: the move, then the emptied root.
        if let Some(to) = move_target.as_str() {
            match self.write(
                json!({ "tool": "move_card", "arguments": { "at": first, "to": to, "confirm": "move" } }),
                Some((&first, to)), Some(&under), checkpoint.as_mut(),
            ) {
                Ok(WriteOutcome::Applied(to)) => {
                    move_target = json!(to.context("Organize merge move returned no destination")?);
                    if let Some(saved) = checkpoint.as_mut() {
                        self.save_merge_move(saved, &move_target)?;
                    }
                }
                Ok(WriteOutcome::Refused(refusal)) => {
                    self.stop("merge", &drop, "move", refusal);
                    return Ok(());
                }
                Err(error) if checkpoint.is_some() => return Err(error),
                Err(error) => {
                    self.refuse("merge", &drop, format!("{error:#}"));
                    return Ok(());
                }
            }
        }
        self.finish_merge(m, &drop, &keep, move_target, checkpoint.as_mut())
    }

    fn finish_merge(
        &mut self, m: &Value, drop: &str, keep: &str, move_target: Value,
        checkpoint: Option<&mut MergeCheckpoint<'_>>,
    ) -> Result<()> {
        let tree = lockcheck::tree_id(drop);
        let prepared = checkpoint.is_some();
        let cards = match self.tree_cards(&tree) {
            Ok(cards) => cards,
            Err(error) if prepared => return Err(error),
            Err(error) => {
                self.refuse("merge", drop, format!("{error:#}"));
                return Ok(());
            }
        };
        let left = cards.rows.iter().filter(|card| !eq(&card.address, drop)).count();
        if left > 0 {
            self.refuse("merge", drop, format!("the dropped Topic still holds {left} Cards; its root stays"));
            return Ok(());
        }
        match self.write(
            json!({ "tool": "delete_card", "arguments": { "at": drop, "into": keep, "confirm": drop } }),
            None, None, checkpoint,
        ) {
            Ok(WriteOutcome::Applied(_)) => {}
            Ok(WriteOutcome::Refused(refusal)) => {
                self.stop("merge", drop, "delete", refusal);
                return Ok(());
            }
            Err(error) if prepared => return Err(error),
            Err(error) => {
                self.refuse("merge", drop, format!("{error:#}"));
                return Ok(());
            }
        }
        self.record_merge(m, drop, keep, move_target);
        Ok(())
    }

    fn record_merge(&mut self, m: &Value, drop: &str, keep: &str, move_target: Value) {
        self.done.push(json!({ "decision": "merge", "drop": drop, "keep": keep, "moved_to": move_target, "reason": field(m, "reason") }));
    }

    fn movement(&mut self, m: &Value, checkpoint: Option<&mut MergeCheckpoint<'_>>) -> Result<()> {
        let at = get_now(&self.map, &field(m, "at"));
        let under = get_now(&self.map, &field(m, "under"));
        let card = self.get_card(&at);
        let mut why = test_movable(card.as_ref(), &format!("`{at}`"));
        if why.is_none() && ROOT.is_match(&at) {
            why = Some("a Topic root moves only by a merge".into());
        }
        if why.is_none() && self.get_card(&under).is_none() {
            why = Some(format!("under `{under}` does not exist"));
        }
        if why.is_none() && (eq(&under, &at) || ps::starts_with(&under, &format!("{at}|")) || ps::starts_with(&under, &format!("{at}/"))) {
            why = Some("a Card cannot move under itself".into());
        }
        if let Some(why) = why {
            self.refuse("move", &at, why);
            return Ok(());
        }
        if let Some(depends_on) = self.dependent_of(&[at.clone()]) {
            self.block_dependent("move", &at, depends_on);
            return Ok(());
        }
        let prepared = checkpoint.is_some();
        let (mut effect, check) = match self.plan_move(&at, &under, checkpoint.as_deref()) {
            Ok(plan) => plan,
            Err(error) if prepared => return Err(error),
            Err(error) => {
                self.refuse("move", &at, format!("{error:#}"));
                return Ok(());
            }
        };
        effect["decision"] = json!("move");
        effect["side_compaction"] = json!([]);
        let to = field(&effect, "to");
        match check {
            Check::Blocked(refusal) => {
                let mut owns = vec![at.clone()];
                owns.extend(effect["to"].as_str().map(str::to_owned));
                effect["step"] = json!("move");
                self.block("move", &at, refusal, effect, "", owns);
                return Ok(());
            }
            Check::Refused(reason) => {
                self.refuse("move", &at, reason);
                return Ok(());
            }
            Check::Ok(_) => {}
        }
        self.preview.push(effect);
        if self.dry_run {
            self.done.push(json!({ "decision": "move", "at": at, "to": to, "reason": field(m, "reason") }));
            return Ok(());
        }
        let to = match self.write(
            json!({ "tool": "move_card", "arguments": { "at": at, "to": to, "confirm": "move" } }),
            Some((&at, &to)), Some(&under), checkpoint,
        ) {
            Ok(WriteOutcome::Applied(to)) => to.context("Organize move returned no destination")?,
            Ok(WriteOutcome::Refused(refusal)) => {
                self.stop("move", &at, "move", refusal);
                return Ok(());
            }
            Err(error) if prepared => return Err(error),
            Err(error) => {
                self.refuse("move", &at, format!("{error:#}"));
                return Ok(());
            }
        };
        self.done.push(json!({ "decision": "move", "at": at, "to": to, "reason": field(m, "reason") }));
        Ok(())
    }

    fn resume_write(&mut self, m: &Value, is_merge: bool, saved: &mut MergeCheckpoint<'_>) -> Result<()> {
        let request = saved.value["pending_write"].clone();
        let item = &request["items"][0];
        let tool = item["tool"].as_str().context("missing pending Organize write tool")?;
        let run = saved.value["op_id"].as_str().context("missing Organize operation ID")?;
        let key = write_op_key(run, saved.step, tool)?;
        ensure!(
            item["op_key"].as_str() == Some(key.as_str()) && (is_merge || tool == "move_card"),
            "pending Organize write does not match the current decision"
        );
        let kind = if is_merge { "merge" } else { "move" };
        let preview = self.preview.last().filter(|p| p["decision"] == kind)
            .context("pending Organize write has no matching preview")?;
        let address = field(preview, address_key(kind));
        let keep = field(preview, "keep");
        let merge_target = saved.value.get("merge_moved_to").filter(|to| to.is_string())
            .unwrap_or(&preview["move"]["to"]).clone();
        let outcome = match self.apply_batch(json!({"preview": true, "items": request["items"]}))? {
            Ok(plan) => match self.check_write_preview(item, &plan)? {
                Some(refusal) => WriteOutcome::Refused(refusal),
                // Retain the saved confirmation. Only a committed replay can use it
                // after the archive revision has changed.
                None => self.commit_write(&request, saved.value)?,
            },
            Err(refusal) => WriteOutcome::Refused(refusal),
        };
        saved.value["pending_write"] = Value::Null;
        match outcome {
            WriteOutcome::Refused(refusal) => {
                let sub = if tool == "delete_card" { "delete" } else { "move" };
                self.stop(kind, &address, sub, refusal);
            }
            WriteOutcome::Applied(_) if tool == "delete_card" => {
                self.record_merge(m, &address, &keep, merge_target);
            }
            WriteOutcome::Applied(to) => {
                let to = to.context("Organize resumed move returned no destination")?;
                if is_merge {
                    let to = json!(to);
                    self.save_merge_move(saved, &to)?;
                    self.finish_merge(m, &address, &keep, to, Some(saved))?;
                } else {
                    self.done.push(json!({"decision": "move", "at": address, "to": to, "reason": field(m, "reason")}));
                }
            }
        }
        Ok(())
    }

    /// A Lock that appeared after the plan stops the affected write and every later decision: the
    /// archive's refusal, never a retry, and the receipts already committed stay.
    fn stop(&mut self, decision: &str, address: &str, step: &str, refusal: Value) {
        self.block(decision, address, refusal.clone(), json!({ "step": step }), "", Vec::new());
        if self.stopped.is_none() {
            self.stopped = Some(entry_of(
                decision,
                address,
                json!({ "step": step, "refusal": refusal }),
            ));
        }
    }
}

/// The next Direct successor address of one changed address: the next number, or `|1` after a
/// Side label (`A/1|a` → `A/1|a|1`), exactly as the archive renumbers it.
fn next_direct(address: &str) -> String {
    let last = address.rsplit_once('|').map(|(_, segment)| segment).or_else(|| address.rsplit_once('/').map(|(_, segment)| segment)).unwrap_or(address);
    match last.parse::<u64>() {
        Ok(number) => match address.rsplit_once('|') {
            Some((prefix, _)) => format!("{prefix}|{}", number + 1),
            None => match address.rsplit_once('/') {
                Some((topic, _)) => format!("{topic}/{}", number + 1),
                None => (number + 1).to_string(),
            },
        },
        Err(_) => format!("{address}|1"),
    }
}

/// The field that names a decision's own address.
fn address_key(decision: &str) -> &'static str {
    if decision == "merge" { "drop" } else { "at" }
}

/// One JSON object carrying a decision's name, its own address and `fields`.
fn entry_of(decision: &str, address: &str, fields: Value) -> Value {
    let mut object = Map::new();
    object.insert("decision".into(), json!(decision));
    object.insert(address_key(decision).into(), json!(address));
    if let Value::Object(fields) = fields {
        for (key, value) in fields {
            object.insert(key, value);
        }
    }
    Value::Object(object)
}

fn is_lock(refusal: &Value) -> bool {
    crate::lockcheck::is_planning_stop(refusal)
}

fn finish_apply(
    work: &str,
    staging: &Path,
    zt: &mut Lazy,
    mut checkpoint: Value,
    pending_path: Option<&str>,
) -> Result<i32> {
    let op_id = checkpoint["op_id"].as_str().filter(|id| !id.is_empty());
    let result = &checkpoint["result"];
    let mut moves = BTreeMap::new();
    for (old, new) in result["moved"].as_object().context("missing Organize move map")? {
        let new = new.as_str().context("invalid Organize move target")?;
        if !eq(old, new) {
            moves.insert(old.clone(), new.to_owned());
        }
    }
    let manifests = if result["dry_run"] == true {
        Vec::new()
    } else if let Some(op_id) = op_id {
        let steps = checkpoint_relocations(&checkpoint, &moves)?;
        if steps.is_empty() && moves.is_empty() {
            Vec::new()
        } else {
            // Manual ledger relocation can replay this payload with applied.json and its op_id.
            let out = staging.to_string_lossy();
            let relocation = crate::ledger::record_commit_moves_with_op_revisions(
                &out, zt.get()?, &moves, &steps, Some(op_id),
            )?.context("Organize ledger disappeared before recording moves")?;
            let manifests = if relocation["reused"] == true && result["manifests"].is_array() {
                &result["manifests"]
            } else {
                &relocation["manifests"]
            };
            ps::pipe(manifests).into_iter().map(ps::s).collect()
        }
    } else if !moves.is_empty() {
        crate::ledger::relocate_manifests(staging, &moves)?
    } else {
        Vec::new()
    };
    if op_id.is_some() {
        checkpoint["result"]["moved"] = json!(moves);
    }
    checkpoint["result"]["manifests"] = json!(manifests);
    if let Some(path) = pending_path {
        // Keep the result of the first relocation when replay has no files left to rewrite.
        util::write_atomic(path, &ps::json_pretty(&checkpoint))?;
    }
    if checkpoint["translated_decisions"].is_object() {
        let path = ps::join(work, "decisions.json");
        let current = super::common::read_json(&path)?;
        let translated = &checkpoint["translated_decisions"];
        if &current != translated {
            ensure!(
                checkpoint["decisions_sha256"].as_str() == Some(canon::hash_value(&current).as_str()),
                "Organize decisions changed before publishing the translated notes"
            );
            util::write_atomic(&path, &ps::json_pretty(translated))?;
        }
    }
    util::write_atomic(ps::join(work, "applied.json"), &ps::json_pretty(&checkpoint["result"]))?;
    if let Some(path) = pending_path {
        std::fs::remove_file(path)?;
    }
    let stopped = &checkpoint["result"]["stopped"];
    if !stopped.is_null() {
        return lockcheck::stop("organize", &stopped["refusal"]);
    }
    util::print_line(&ps::json_compact(&checkpoint["summary"]))?;
    Ok(0)
}

pub fn cli(argv: &[String]) -> Result<i32> {
    let names = ["Work"];
    let a = Args::parse(&util::bind_positional(argv, &names)?, &names, &["DryRun", "Open"])?;
    let work = super::common::mandatory(&a, "Work")?;
    let dry_run = a.flag("DryRun");
    let decisions_file = ps::join(&work, "decisions.json");
    let mut o = Organizer::new(work.clone(), dry_run);
    let staging = Path::new(&work).parent()
        .filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let pending_path = ps::join(&work, "apply-pending.json");
    let has_ledger = !dry_run && staging.join("ledger.sqlite3").try_exists()?;
    let _run_lock = if has_ledger {
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(ps::join(&work, "apply.lock"))?;
        lock.try_lock().context("Organize apply is already running for this work folder")?;
        Some(lock)
    } else {
        None
    };
    let mut decisions = super::common::read_json(&decisions_file)?;
    let pending = !dry_run && Path::new(&pending_path).try_exists()?;
    ensure!(!pending || has_ledger, "Organize checkpoint requires its staging ledger");
    let prepared = has_ledger
        && (pending || ps::ps_count(&decisions["merges"]) > 0 || ps::ps_count(&decisions["moves"]) > 0);
    let decisions_hash = canon::hash_value(&decisions);
    let mut checkpoint = json!({"decisions_sha256": decisions_hash, "commit_relocations": []});
    let mut completed_steps = 0;
    if prepared {
        crate::ledger::recover_manifests(staging)?;
        let archive = o.zt.get()?.archive_view()?;
        if pending {
            checkpoint = super::common::read_json(&pending_path)?;
            ensure!(
                checkpoint["op_id"].as_str().is_some_and(|id| !id.is_empty()),
                "Organize checkpoint has no operation ID"
            );
            ensure!(
                checkpoint["archive_identity"].is_null()
                    || checkpoint["archive_identity"] == archive["archive_identity"],
                "Organize checkpoint belongs to a different archive"
            );
            if checkpoint["result"].is_object() {
                return finish_apply(&work, staging, &mut o.zt, checkpoint, Some(&pending_path));
            }
            ensure!(
                checkpoint["decisions_sha256"] == decisions_hash,
                "Organize decisions changed since the pending apply started"
            );
            completed_steps = o.restore_progress(&checkpoint)?;
            if checkpoint.get("commit_relocations").is_none() {
                let moves = o.map.iter().filter(|(old, new)| !eq(old, new))
                    .map(|(old, new)| (old.clone(), new.clone())).collect();
                let steps = checkpoint_relocations(&checkpoint, &moves)?;
                checkpoint["commit_relocations"] = Value::Array(steps.iter().map(CommitRelocation::to_json).collect());
            }
            checkpoint["archive_identity"] = archive["archive_identity"].clone();
        } else {
            let canonical_work = std::fs::canonicalize(&work)?;
            let op_id = canon::hash_value(&json!([
                "organize-apply", canonical_work.to_string_lossy(), decisions_hash,
                archive["archive_identity"], archive["archive_revision"]
            ]));
            checkpoint["op_id"] = json!(op_id);
            checkpoint["archive_identity"] = archive["archive_identity"].clone();
            checkpoint["archive_revision"] = archive["archive_revision"].clone();
            o.save_progress(&mut checkpoint, &pending_path, 0, false)?;
        }
    }

    let mut steps = ps::pipe(&decisions["merges"]);
    let merge_count = steps.len();
    steps.extend(ps::pipe(&decisions["moves"]));
    ensure!(completed_steps <= steps.len(), "Organize progress exceeds the decision count");
    ensure!(
        checkpoint["merge_move_done"] != true || completed_steps < merge_count,
        "Organize checkpoint has a saved move outside the merge steps"
    );
    ensure!(
        checkpoint["pending_write"].is_null() || (prepared && completed_steps < steps.len()),
        "Organize checkpoint has a pending write outside the decision list"
    );
    for (index, decision) in steps.into_iter().enumerate().skip(completed_steps) {
        if o.stopped.is_some() {
            break;
        }
        let mut saved = prepared.then_some(MergeCheckpoint {
            path: &pending_path, value: &mut checkpoint, step: index,
        });
        // Reuse the accepted request before looking up any addresses it may have changed.
        if let Some(saved) = saved.as_mut().filter(|saved| !saved.value["pending_write"].is_null()) {
            o.resume_write(decision, index < merge_count, saved)?;
        } else if index < merge_count {
            o.merge(decision, saved)?;
        } else {
            o.movement(decision, saved.as_mut())?;
        }
        if prepared {
            // Count every processed decision, including refusals and merges that
            // moved Cards before their root deletion was refused.
            o.save_progress(&mut checkpoint, &pending_path, index + 1, false)?;
        }
    }
    // The notes name Cards by the addresses Opus read: translate them, so the card cycle finds them.
    let mut translated = 0;
    if !dry_run && !o.map.is_empty() && ps::ps_count(&decisions["notes"]) > 0 {
        let mut translate = |n: &mut Value| {
            let old = field(n, "address");
            let now = get_now(&o.map, &old);
            if !eq(&now, &old) {
                if let Some(map) = n.as_object_mut() {
                    map.insert("address".into(), Value::String(now));
                }
                translated += 1;
            }
        };
        match decisions.get_mut("notes") {
            Some(Value::Array(list)) => list.iter_mut().for_each(&mut translate),
            Some(one) => translate(one),
            None => {}
        }
        if translated > 0 {
            checkpoint["translated_decisions"] = decisions.clone();
        }
    }
    let moved = o.moved();
    let count = |what: &str| o.done.iter().filter(|d| eq(&field(d, "decision"), what)).count();
    let complete = o.stopped.is_none() && o.blocked.is_empty();
    // S10 (docs/workflow-simplicity-proposal.md): the decider's product is read from its file, never from its
    // answer: the count of notes (whether the notes cycle runs) and whether the thesis is there.
    checkpoint["summary"] = json!({
        "merges": count("merge"), "moves": count("move"),
        "refused": o.refused.len(), "blocked": o.blocked.len(),
        "renamed": o.map.len(), "complete": complete,
        "notes": ps::ps_count(&decisions["notes"]),
        "thesis": !field(&decisions, "thesis").trim().is_empty(),
    });
    checkpoint["result"] = json!({
        "schema_version": 1,
        "dry_run": dry_run,
        "complete": complete,
        "done": o.done,
        "refused": o.refused,
        "blocked": o.blocked,
        "preview": o.preview,
        "stopped": o.stopped,
        "moved": moved,
        "notes_translated": translated,
    });
    if prepared {
        let op_id = checkpoint["op_id"].clone();
        checkpoint["result"]["op_id"] = op_id;
        // Publish the exact move map before touching the ledger. A retry uses this
        // map and its pre-mutation ID even if the archive revision has advanced.
        util::write_atomic(&pending_path, &ps::json_pretty(&checkpoint))?;
    }
    finish_apply(
        &work, staging, &mut o.zt, checkpoint, prepared.then_some(pending_path.as_str()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_keeps_unaffected_tree_indexes_and_drops_dependent_reads() {
        let mut o = Organizer::new(String::new(), false);
        for tree in ["A", "B", "C"] {
            o.trees.insert(tree.into(), TreeIndex::new(&[]));
        }
        o.cards.insert("C/1".into(), Some(json!({"links":["A/1"],"inbound":[],"pinned_by":[]})));
        o.compose_write_moves(&BTreeMap::from([("A/1".into(), "B/1".into())]),
            &json!({"tool":"move_card","arguments":{"at":"A/1"}}));
        assert_eq!(o.trees.len(), 1);
        assert!(o.trees.contains_key("C") && o.cards.is_empty());
        o.compose_write_moves(&BTreeMap::new(), &Value::Null);
        assert!(o.trees.is_empty());
    }

    #[test]
    fn failed_tree_read_does_not_cache_an_empty_tree() {
        let mut organizer = Organizer::new(String::new(), false);
        let error = organizer.tree_cards_with("15", |_| anyhow::bail!("transient tree read"))
            .unwrap_err();
        assert!(format!("{error:#}").contains("transient tree read"));
        assert!(!organizer.trees.contains_key("15"));
        let cards = json!([{"address": "15/0"}, {"address": "15/2"}]);
        let found = organizer.tree_cards_with("15", |_| Ok(json!({"cards": cards}))).unwrap();
        assert_eq!(found.rows.iter().map(|row| row.address.as_str()).collect::<Vec<_>>(), ["15/0", "15/2"]);
    }

    #[test]
    fn delete_preview_must_name_only_the_empty_root() {
        let mut organizer = Organizer::new(String::new(), false);
        let item = json!({"op_key": "run/organize/1/step_0/delete_0",
            "tool": "delete_card", "arguments": {"at": "15/0"}});
        let mut plan = json!({
            "complete": true, "archive_revision": 7,
            "plan": {"deleted": ["15/0", "15/2"], "moved": {}},
            "results": [{"op_key": item["op_key"], "client_ref": "0", "replayed": false, "result": {}}]
        });
        let error = organizer.check_write_preview_with(&item, &plan, |_, _| {
            panic!("overbroad deletion should be refused before the coordinate read")
        }).unwrap_err();
        assert!(error.to_string().contains("15/2"));
        plan["plan"]["deleted"] = json!(["15/0"]);
        let clean = json!({"archive_revision": 7, "coordinates": [{"coord": "15/0"}]});
        assert!(organizer.check_write_preview_with(&item, &plan, |_, tree| {
            assert_eq!(tree, "15");
            Ok(clean.clone())
        }).unwrap().is_none());
        for reply in [
            json!({"archive_revision": 7, "coordinates": [
                {"coord": "15/0"}, {"coord": "15/1", "role": "secondary"}
            ]}),
            json!({"archive_revision": 7, "coordinates": [{"coord": "15/0"}], "next_cursor": "more"}),
        ] {
            let error = organizer.check_write_preview_with(&item, &plan, |_, _| Ok(reply)).unwrap_err();
            assert!(error.to_string().contains("found hosted or secondary Coordinates"));
        }
        let mut stale = clean;
        stale["archive_revision"] = json!(8);
        let error = organizer.check_write_preview_with(&item, &plan, |_, _| Ok(stale)).unwrap_err();
        assert!(error.to_string().contains("read_view_changed"));

        plan["results"][0]["replayed"] = json!(true);
        plan["results"][0]["result"]["deleted"] = json!(["15/0", "15/2"]);
        let no_live_read = |_: &mut Lazy, _: &str| -> Result<Value> {
            panic!("a replay should use its receipt only")
        };
        assert!(organizer.check_write_preview_with(&item, &plan, no_live_read).is_err());
        plan["results"][0]["result"]["deleted"] = json!(["15/0"]);
        assert!(organizer.check_write_preview_with(&item, &plan, no_live_read).unwrap().is_none());
    }

    #[test]
    fn preview_stops_before_exceeding_the_cumulative_move_limit() {
        let mut organizer = Organizer::new(String::new(), false);
        for n in 1..=2000 {
            organizer.map.insert(&format!("15/{n}"), format!("12/{n}"));
        }
        let item = json!({"op_key": "run/organize/1/step_0/move_0",
            "tool": "move_card", "arguments": {"at": "13/1", "side_of": "14/1"}});
        let mut plan = json!({
            "complete": true,
            "plan": {"moved": {"13/1": "14/1|a"}},
            "results": [{"op_key": item["op_key"], "client_ref": "0", "replayed": false,
                "result": {"address": "14/1|a"}}]
        });
        let refusal = organizer.check_write_preview(&item, &plan).unwrap().unwrap();
        assert_eq!(refusal["error"], "move_limit");
        assert_eq!(organizer.map.len(), 2000);
        plan["plan"]["moved"]["12/1"] = json!("15/1");
        assert!(organizer.check_write_preview(&item, &plan).unwrap().is_none());
        plan["plan"]["moved"] = json!({"13/1": "14/1|a"});
        plan["results"][0]["replayed"] = json!(true);
        plan["results"][0]["result"]["moved"] = json!({"13/1": "14/1|a"});
        assert!(organizer.check_write_preview(&item, &plan).unwrap().is_none());
    }

    #[test]
    fn organize_write_keys_are_stable_and_distinguish_merge_phases() {
        assert_eq!(write_op_key("run-abc", 3, "move_card").unwrap(), "run-abc/organize/1/step_3/move_0");
        assert_eq!(write_op_key("run-abc", 3, "delete_card").unwrap(), "run-abc/organize/1/step_3/delete_0");
        assert_ne!(write_op_key("run-abc", 3, "move_card").unwrap(), write_op_key("run-abc", 4, "move_card").unwrap());
        assert!(write_op_key("run/abc", 3, "move_card").is_err());
    }

    #[test]
    fn legacy_checkpoint_does_not_assign_its_aggregate_revision_to_moves() {
        let checkpoint = json!({"relocation_revision": 12});
        let moves = BTreeMap::from([("A".into(), "B".into())]);
        let steps = checkpoint_relocations(&checkpoint, &moves).unwrap();
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].moves, moves);
        assert_eq!(steps[0].archive_revision, None);
    }

    #[test]
    fn checkpoint_preserves_each_committed_move_map_and_revision() {
        let work = tempfile::tempdir().unwrap();
        let folder = work.path().to_string_lossy();
        let path = ps::join(&folder, "apply-pending.json");
        let mut organizer = Organizer::new(folder.to_string(), false);
        let mut checkpoint = json!({"commit_relocations": [], "relocation_revision": 99});
        let move_item = json!({"tool":"move_card", "arguments":{"at":"A"}});
        let move_result = json!({"address":"B", "moved":{"same":"same"}, "archive_revision":10});
        organizer.accept_write_receipt(&move_item, &move_result, &mut checkpoint).unwrap();
        let delete_item = json!({"tool":"delete_card"});
        organizer.accept_write_receipt(&delete_item, &json!({"moved":{}, "archive_revision":11}), &mut checkpoint).unwrap();
        organizer.accept_write_receipt(&delete_item, &json!({"moved":{"X":"Y"}, "archive_revision":12}), &mut checkpoint).unwrap();
        organizer.accept_write_receipt(&delete_item, &json!({"moved":{"P":"Q"}}), &mut checkpoint).unwrap();
        organizer.save_progress(&mut checkpoint, &path, 3, false).unwrap();

        let saved = super::super::common::read_json(&path).unwrap();
        let moves = serde_json::from_value(saved["moved"].clone()).unwrap();
        let steps = checkpoint_relocations(&saved, &moves).unwrap();
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0].moves, BTreeMap::from([("A".into(), "B".into())]));
        assert_eq!(steps[0].archive_revision, Some(10));
        assert_eq!(steps[1].moves, BTreeMap::from([("X".into(), "Y".into())]));
        assert_eq!(steps[1].archive_revision, Some(12));
        assert_eq!(steps[2].moves, BTreeMap::from([("P".into(), "Q".into())]));
        assert_eq!(steps[2].archive_revision, None);
    }

    #[test]
    fn resume_keeps_the_completed_steps_and_move_map() {
        let work = tempfile::tempdir().unwrap();
        let folder = work.path().to_string_lossy();
        let path = ps::join(&folder, "apply-pending.json");
        let mut original = Organizer::new(folder.to_string(), false);
        original.map.insert("15/1", "12/1|a".to_owned());
        original.done.push(json!({"decision": "merge", "drop": "15/0"}));
        original.refuse("move", "14/1", "missing Card".to_owned());
        original.block(
            "move", "13/1", json!({"error": "card_locked"}), json!({}), "", vec!["13/1".to_owned()],
        );
        original.preview.push(json!({"decision": "merge", "drop": "15/0"}));
        let mut checkpoint = json!({"op_id": "same-op", "archive_revision": 10});
        original.save_progress(&mut checkpoint, &path, 3, false).unwrap();

        let saved = super::super::common::read_json(&path).unwrap();
        let mut resumed = Organizer::new(folder.to_string(), false);
        assert_eq!(resumed.restore_progress(&saved).unwrap(), 3);
        assert_eq!(saved["op_id"], "same-op");
        assert_eq!(get_now(&resumed.map, "15/1|b"), "12/1|a|b");
        assert_eq!(resumed.done, original.done);
        assert_eq!(resumed.refused, original.refused);
        assert_eq!(resumed.blocked, original.blocked);
        assert_eq!(resumed.preview, original.preview);
        assert!(resumed.dependent_of(&["13/1|a".to_owned()]).is_some());
    }

    #[test]
    fn resume_checks_the_root_without_repeating_a_saved_merge_move() {
        let work = tempfile::tempdir().unwrap();
        let folder = work.path().to_string_lossy();
        let path = ps::join(&folder, "apply-pending.json");
        let decision = json!({"drop": "15/0", "keep": "12/0"});
        let mut original = Organizer::new(folder.to_string(), false);
        original.map.insert("15/1", "12/1|a".to_owned());
        original.preview.push(json!({
            "decision": "merge", "drop": "15/0", "keep": "12/0", "move": {"to": "12/1|a"}
        }));
        let mut checkpoint = json!({"op_id": "same-op"});
        original.save_progress(&mut checkpoint, &path, 2, true).unwrap();

        let mut saved = super::super::common::read_json(&path).unwrap();
        let mut resumed = Organizer::new(folder.to_string(), false);
        let step = resumed.restore_progress(&saved).unwrap();
        assert_eq!(step, 2);
        assert_eq!(saved["merge_move_done"], true);
        resumed.cards.insert("15/0".into(), None);
        resumed.cards.insert("12/0".into(), None);
        resumed.trees.insert("15".into(), TreeIndex::new(&[json!({"address": "15/2"})]));

        resumed.merge(&decision, Some(MergeCheckpoint { path: &path, value: &mut saved, step })).unwrap();
        assert_eq!(get_now(&resumed.map, "15/1"), "12/1|a");
        let reason = "the dropped Topic still holds 1 Cards; its root stays";
        assert_eq!(
            resumed.preview,
            [
                original.preview[0].clone(),
                json!({"decision": "merge", "drop": "15/0", "refused": reason}),
            ]
        );
        assert_eq!(resumed.refused[0]["reason"], reason);
        resumed.save_progress(&mut saved, &path, step + 1, false).unwrap();
        assert_eq!(saved["merge_move_done"], false);
        assert_eq!(saved["completed_steps"], 3);
    }

    #[test]
    fn addresses_follow_the_renames_longest_first() {
        let mut map = Relocations::default();
        map.insert("15/1", "12/1|a".to_string());
        map.insert("15/1|b", "12/3|a".to_string());
        assert_eq!(get_now(&map, "15/1|b|a"), "12/3|a|a");
        assert_eq!(get_now(&map, "15/1/2"), "12/1|a/2");
        assert_eq!(get_now(&map, "15/1"), "12/1|a");
        assert_eq!(get_now(&map, "15/10"), "15/10");
        assert_eq!(get_now(&map, ""), "");
    }

    #[test]
    fn subtree_moves_and_side_compaction_preserve_plans_and_original_addresses() {
        let mut organizer = Organizer::new(String::new(), false);
        let rows = json!([
            {"address": "15/0"},
            {"address": "15/1", "parent": "15/0", "edge": "direct"},
            {"address": "15/1|a", "parent": "15/1", "edge": "side"},
            {"address": "15/1|a|1", "parent": "15/1|a", "edge": "direct"},
            {"address": "15/2", "parent": "15/1", "edge": "direct"}
        ]);
        organizer.tree_cards_with("15", |_| Ok(json!({"cards": rows}))).unwrap();
        let rows = json!([
            {"address": "12/1"}, {"address": "12/1|a"}, {"address": "12/1|b"}
        ]);
        organizer.tree_cards_with("12", |_| Ok(json!({"cards": rows}))).unwrap();
        let to = organizer.destination("12/1").unwrap();
        assert_eq!(to, "12/1|c");
        let first = organizer.move_mapping("15/1", &to).unwrap();
        assert_eq!(
            first.keys().map(String::as_str).collect::<Vec<_>>(),
            ["15/1", "15/1|a", "15/2", "15/1|a|1"]
        );
        assert_eq!(Value::Object(first.clone()), json!({
            "15/1": "12/1|c", "15/1|a": "12/1|c|a", "15/2": "12/1|c|1",
            "15/1|a|1": "12/1|c|a|1"
        }));
        let first = serde_json::from_value(Value::Object(first)).unwrap();
        let compact = [
            ("12/1|a", "12/2|a"), ("12/1|b", "12/1|a"), ("12/1|c", "12/1|b"),
            ("12/1|c|a", "12/1|b|a"), ("12/1|c|1", "12/1|b|1"),
            ("12/1|c|a|1", "12/1|b|a|1"),
        ].into_iter().map(|(old, new)| (old.to_owned(), new.to_owned())).collect();
        let mut legacy = BTreeMap::new();
        for moved in [&first, &compact] {
            crate::ledger::compose_moves(&mut legacy, moved);
            assert_eq!(organizer.map.net_count_after(moved),
                legacy.iter().filter(|(old, new)| old != new).count());
            organizer.compose_write_moves(moved, &Value::Null);
            assert_eq!(organizer.map.iter().map(|(old, new)| (old.clone(), new.clone()))
                .collect::<BTreeMap<_, _>>(), legacy);
        }
        assert_eq!(get_now(&organizer.map, "15/1|a|1"), "12/1|b|a|1");
        assert_eq!(get_now(&organizer.map, "15/1|a|2"), "12/1|b|a|2");
        assert_eq!(get_now(&organizer.map, "12/1|a"), "12/2|a");
        assert_eq!(get_now(&organizer.map, "12/1|b"), "12/1|a");
        let rows = json!([
            {"address": "12/1"}, {"address": "12/1|a"}, {"address": "12/1|b"},
            {"address": "12/1|b|a"}, {"address": "12/1|b|a|1"},
            {"address": "12/1|b|1"}
        ]);
        organizer.tree_cards_with("12", |_| Ok(json!({"cards": rows}))).unwrap();
        assert_eq!(organizer.destination("12/1").unwrap(), "12/1|c");
        assert_eq!(organizer.destination("12/1|b").unwrap(), "12/1|b|b");
    }

    #[test]
    fn the_next_side_slot_counts_letters_as_digits() {
        let destination = |list: &[&str]| {
            let rows: Vec<_> = list.iter().map(|at| json!({"address": at})).collect();
            TreeIndex::new(&rows).destination("12/1")
        };
        assert_eq!(destination(&["12/0", "12/1", "12/2|a"]), "12/1|a");
        assert_eq!(destination(&["12/1|a", "12/1|b|a", "12/1|c/1", "12/10|z"]), "12/1|c");
        assert_eq!(destination(&["12/1|z"]), "12/1|aa");
        assert_eq!(destination(&["12/1|az"]), "12/1|ba");
        assert_eq!(destination(&["12/1|1"]), "12/1|a");
    }

    #[test]
    fn movable_cards() {
        assert_eq!(test_movable(None, "`x`").unwrap(), "`x` does not exist");
        let card = |w: &str, t: &str, k: &str, tree: &str| json!({ "workspace": w, "type": t, "kind": k, "tree": tree });
        assert_eq!(test_movable(Some(&card("human", "idea", "regular", "3")), "`x`").unwrap(), "`x` is not in the agent Workspace");
        assert_eq!(test_movable(Some(&card("agent", "model", "regular", "3")), "`x`").unwrap(), "`x` is a model Card");
        assert_eq!(test_movable(Some(&card("agent", "idea", "regular", "Key2024")), "`x`").unwrap(), "`x` is in a Literature tree");
        assert!(test_movable(Some(&card("agent", "idea", "regular", "3")), "`x`").is_none());
    }

    #[test]
    fn a_merge_names_its_own_address_and_a_move_names_its_at() {
        assert_eq!(address_key("merge"), "drop");
        assert_eq!(address_key("move"), "at");
        assert!(is_lock(&json!({"code": "card_locked"})));
        assert!(is_lock(&json!({"error": "card_locked"})));
        assert!(!is_lock(&json!({"error": "read_limit"})));
        assert!(!is_lock(&Value::Null));
    }
}
