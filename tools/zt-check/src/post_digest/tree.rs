//! Literature tree structural audit (`zt-check --tree <key> [--snapshot <file>] [--format json]`).
//!
//! Mirrors `skills/zt-literature-organize/scripts/check.mjs`, using the core Term list role
//! (`term_role == "list"`), strict `source` broken-link attribution, and cycle-safe snapshot checks.

use crate::mcp::{ToolFault, Zt};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct TreeReport {
    pub top: Vec<Value>,
    pub faults: Vec<String>,
    pub ok: bool,
}

impl TreeReport {
    pub fn to_json(&self, key: &str) -> Value {
        json!({
            "key": key,
            "ok": self.ok,
            "top": self.top,
            "faults": self.faults,
        })
    }
}

fn is_whole(c: &Value) -> bool {
    let typ = c.get("type").and_then(Value::as_str).unwrap_or("");
    let edge = c.get("edge").and_then(Value::as_str).unwrap_or("");
    !matches!(typ, "idea" | "event" | "finding") && edge != "root"
}

fn is_top_address(addr: &str) -> bool {
    let Some((_, tail)) = addr.rsplit_once('/') else {
        return false;
    };
    !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())
}

/// Validate that a tree/snapshot array is non-empty, has unique non-empty addresses, exactly one
/// root (`edge == "root"` with no parent), connected parent pointers for every non-root node,
/// and no parent cycles (M8). Returns the validated single root address.
pub fn validate_tree_nodes(list: &[Value], label: &str) -> Result<String> {
    if list.is_empty() {
        bail!("{label} is empty (expected a tree with a root card)");
    }
    let mut by_addr = HashMap::with_capacity(list.len());
    let mut nodes = Vec::with_capacity(list.len());
    let mut roots: Vec<&str> = Vec::new();
    for (idx, item) in list.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            bail!("{label}[{idx}] must be a JSON object");
        };
        let addr = obj
            .get("address")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .with_context(|| format!("{label}[{idx}] lacks a non-empty string `address`"))?;
        let edge = obj.get("edge").and_then(Value::as_str).unwrap_or("");
        let parent_val = obj.get("parent");
        let parent = match parent_val {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s)) => Some(s.as_str()),
            Some(_) => bail!("{label}[{idx}] (`{addr}`) has non-string `parent`"),
        };
        if edge == "root" {
            if parent.is_some() {
                bail!("{label} root `{addr}` cannot have a parent");
            }
            roots.push(addr);
        } else if parent.is_none() {
            bail!("{label} non-root node `{addr}` lacks a `parent`");
        }
        if by_addr.insert(addr, idx).is_some() {
            bail!("{label} contains duplicate address `{addr}`");
        }
        nodes.push((addr, parent));
    }
    if roots.len() != 1 {
        bail!("{label} must have exactly one root card, found {}", roots.len());
    }
    let root_addr = roots[0];
    for (&addr, &idx) in &by_addr {
        if let Some(p) = nodes[idx].1
            && !by_addr.contains_key(p)
        {
            bail!("{label} node `{addr}` references missing parent `{p}`");
        }
    }
    #[derive(Clone, Copy)]
    enum Color {
        Unvisited,
        Visiting,
        ReachedRoot,
    }

    let mut colors = vec![Color::Unvisited; list.len()];
    colors[by_addr[root_addr]] = Color::ReachedRoot;
    let mut path = Vec::new();
    for (&start, &start_idx) in &by_addr {
        let mut cur = start_idx;
        loop {
            let (addr, parent) = nodes[cur];
            match colors[cur] {
                Color::ReachedRoot => break,
                Color::Visiting => bail!("{label} contains a parent cycle involving `{addr}`"),
                Color::Unvisited => {
                    colors[cur] = Color::Visiting;
                    path.push(cur);
                }
            }
            let Some(parent) = parent else {
                bail!("{label} node `{start}` is not connected to root `{root_addr}`");
            };
            cur = by_addr[parent];
        }
        for idx in path.drain(..) {
            colors[idx] = Color::ReachedRoot;
        }
    }
    Ok(root_addr.to_string())
}

struct TreeIndex<'a> {
    cards: &'a [Value],
    by_addr: HashMap<&'a str, &'a Value>,
    children: HashMap<&'a str, Vec<usize>>,
    sizes: Option<Vec<usize>>,
}

impl<'a> TreeIndex<'a> {
    fn new(cards: &'a [Value]) -> Self {
        let mut by_addr = HashMap::with_capacity(cards.len());
        let mut children: HashMap<&str, Vec<usize>> = HashMap::new();
        for (idx, card) in cards.iter().enumerate() {
            if let Some(addr) = card["address"].as_str() {
                by_addr.insert(addr, card);
            }
            if let Some(parent) = card["parent"].as_str().filter(|s| !s.is_empty()) {
                children.entry(parent).or_default().push(idx);
            }
        }
        let mut index = Self {
            cards,
            by_addr,
            children,
            sizes: None,
        };
        index.sizes = index.collect_subtree_sizes();
        index
    }

    fn children(&self, address: &str) -> &[usize] {
        self.children
            .get(address)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn address(&self, idx: usize) -> &'a str {
        self.cards[idx]["address"].as_str().unwrap_or("")
    }

    fn collect_subtree_sizes(&self) -> Option<Vec<usize>> {
        if self.by_addr.contains_key("") || self.by_addr.len() != self.cards.len() {
            return None;
        }
        let mut order = Vec::with_capacity(self.cards.len());
        for (idx, card) in self.cards.iter().enumerate() {
            if card["parent"]
                .as_str()
                .is_none_or(|parent| !self.by_addr.contains_key(parent))
            {
                order.push(idx);
            }
        }
        let mut next = 0;
        while let Some(&idx) = order.get(next) {
            order.extend_from_slice(self.children(self.address(idx)));
            next += 1;
        }
        if order.len() != self.cards.len() {
            return None;
        }

        // Reverse parent-first order so every child's size is ready before its parent's.
        let mut sizes = vec![1; self.cards.len()];
        for idx in order.into_iter().rev() {
            let descendants: usize = self.children(self.address(idx))
                .iter()
                .map(|&child| sizes[child])
                .sum();
            sizes[idx] = 1 + descendants;
        }
        Some(sizes)
    }

    fn subtree_size(&self, idx: usize) -> usize {
        match &self.sizes {
            Some(sizes) => sizes[idx],
            None => self.count_unique(vec![idx], HashSet::new()),
        }
    }

    fn unit_size(&self, idx: usize) -> usize {
        let addr = self.address(idx);
        if !is_top_address(addr) {
            return self.subtree_size(idx);
        }
        let side_children = self.children(addr).iter().copied()
            .filter(|&child| self.cards[child]["edge"].as_str() != Some("direct"));
        1 + match &self.sizes {
            Some(sizes) => side_children.map(|child| sizes[child]).sum(),
            None => self.count_unique(side_children.collect(), HashSet::from([addr])),
        }
    }

    fn count_unique(&self, mut pending: Vec<usize>, mut visited: HashSet<&'a str>) -> usize {
        // The public data-only helpers also accept unvalidated arrays. Keep their
        // address deduplication for duplicate or cyclic input.
        pending.reverse();
        let mut count = 0;
        while let Some(idx) = pending.pop() {
            let addr = self.address(idx);
            if visited.insert(addr) {
                count += 1;
                pending.extend(self.children(addr).iter().rev().copied());
            }
        }
        count
    }
}

/// Whole units whose size changed between two snapshots.
/// Units are matched by `(type, title)` as sorted size multisets.
pub fn unit_changes(old: &[Value], list: &[Value]) -> Vec<String> {
    indexed_unit_changes(&TreeIndex::new(old), &TreeIndex::new(list))
}

fn indexed_unit_changes(old: &TreeIndex<'_>, list: &TreeIndex<'_>) -> Vec<String> {
    fn sizes(index: &TreeIndex<'_>) -> BTreeMap<(String, String), Vec<usize>> {
        let mut out: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
        for (idx, c) in index.cards.iter().enumerate().filter(|(_, c)| is_whole(c)) {
            let typ = c.get("type").and_then(Value::as_str).unwrap_or("").to_string();
            let title = c.get("title").and_then(Value::as_str).unwrap_or("").to_string();
            out.entry((typ, title)).or_default().push(index.unit_size(idx));
        }
        for v in out.values_mut() {
            v.sort_unstable();
        }
        out
    }

    let before = sizes(old);
    let now = sizes(list);
    let mut keys: std::collections::BTreeSet<&(String, String)> = before.keys().collect();
    keys.extend(now.keys());
    let mut faults = Vec::new();
    for key in keys {
        let (_, title) = key;
        let clip: String = title.chars().take(40).collect();
        match (before.get(key), now.get(key)) {
            (Some(want), Some(got)) if want == got => continue,
            (Some(want), Some(got)) => {
                let want_s = want.iter().map(usize::to_string).collect::<Vec<_>>().join("+");
                let got_s = got.iter().map(usize::to_string).collect::<Vec<_>>().join("+");
                faults.push(format!("{clip}: {want_s} Cards before, {got_s} now"));
            }
            (Some(want), None) => {
                let want_s = want.iter().map(usize::to_string).collect::<Vec<_>>().join("+");
                faults.push(format!("{clip}: {want_s} Cards before, 0 now (unit missing)"));
            }
            (None, Some(got)) => {
                let got_s = got.iter().map(usize::to_string).collect::<Vec<_>>().join("+");
                faults.push(format!("{clip}: 0 Cards before, {got_s} now (unit added)"));
            }
            (None, None) => unreachable!(),
        }
    }
    faults
}

/// Whether `c` is a Term list head (`term_role == "list"`, falling back to `type == "term"` with
/// absent `term_list` only when `term_role` is omitted in minimal fixtures) or a Cited list head.
fn is_list_head(c: &Value, by_addr: &HashMap<&str, &Value>) -> bool {
    let typ = c.get("type").and_then(Value::as_str).unwrap_or("");
    if typ == "term" {
        if let Some(role) = c.get("term_role").and_then(Value::as_str) {
            return role == "list";
        }
        let has_term_list = c
            .get("term_list")
            .is_some_and(|v| !v.is_null() && v.as_bool() != Some(false) && v.as_str() != Some(""));
        return !has_term_list;
    }
    if typ == "cited" {
        // A Cited list head is a `cited` card whose parent is NOT a `cited` card (Cited Cards are
        // Side children of the Cited list head; adjacent top-line Term + Cited lists stay distinct).
        let parent_is_cited = c
            .get("parent")
            .and_then(Value::as_str)
            .and_then(|p| by_addr.get(p))
            .is_some_and(|p| p.get("type").and_then(Value::as_str) == Some("cited"));
        return !parent_is_cited;
    }
    false
}

fn source_belongs_to_book(source: &str, key: &str) -> bool {
    source == key || source.starts_with(&format!("{key}/"))
}

pub fn check_tree_data(
    key: &str,
    list: &[Value],
    broken: &[Value],
    snapshot: Option<&[Value]>,
) -> TreeReport {
    let index = TreeIndex::new(list);
    let by_addr = &index.by_addr;

    let mut top_cards = Vec::new();
    let mut visited_top: HashSet<&str> = HashSet::new();
    let mut cur = list
        .iter()
        .position(|x| x.get("edge").and_then(Value::as_str) == Some("root"));
    while let Some(idx) = cur {
        let addr = index.address(idx);
        if !visited_top.insert(addr) {
            break;
        }
        if list[idx]["edge"].as_str() == Some("direct") {
            top_cards.push(idx);
        }
        cur = index.children(addr).iter().copied()
            .find(|&child| list[child]["edge"].as_str() == Some("direct"));
    }

    let mut top = Vec::with_capacity(top_cards.len());
    let prefix = format!("{key}/");
    for (i, &idx) in top_cards.iter().enumerate() {
        let c = &list[idx];
        let addr = index.address(idx);
        let next_size = top_cards
            .get(i + 1)
            .filter(|&&next| list[next]["address"].is_string())
            .map(|&next| index.subtree_size(next))
            .unwrap_or(0);
        let own = index.subtree_size(idx).saturating_sub(next_size);
        let loc = addr.strip_prefix(prefix.as_str()).unwrap_or(addr);
        top.push(json!({
            "address": addr,
            "location": loc,
            "type": c.get("type").and_then(Value::as_str).unwrap_or(""),
            "own": own,
            "title": c.get("title").and_then(Value::as_str).unwrap_or(""),
        }));
    }

    let top_cards: Vec<&Value> = top_cards.into_iter().map(|idx| &list[idx]).collect();
    let mut faults = Vec::new();
    let top_addrs: HashSet<&str> = top_cards
        .iter()
        .filter_map(|c| c.get("address").and_then(Value::as_str))
        .collect();
    let list_heads: Vec<&str> = list
        .iter()
        .filter(|c| is_list_head(c, by_addr))
        .filter_map(|c| c.get("address").and_then(Value::as_str))
        .collect();
    for addr in &list_heads {
        if !top_addrs.contains(addr) {
            faults.push(format!("a list ({addr}) is not on the top line"));
        }
    }
    if let Some(first) = top_cards.iter().position(|c| is_list_head(c, by_addr))
        && top_cards[first..].iter().any(|c| !is_list_head(c, by_addr))
    {
        faults.push("a content Card stands after a list".to_string());
    }
    let first_cited = top_cards.iter().position(|c| {
        is_list_head(c, by_addr) && c.get("type").and_then(Value::as_str) == Some("cited")
    });
    let last_term = top_cards.iter().rposition(|c| {
        is_list_head(c, by_addr) && c.get("type").and_then(Value::as_str) == Some("term")
    });
    if let (Some(fc), Some(lt)) = (first_cited, last_term)
        && fc < lt
    {
        faults.push("Cited list stands before Term list on the top line (expected Term list, then Cited list)".to_string());
    }

    for b in broken {
        let source = b
            .get("source")
            .or_else(|| b.get("from"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if source_belongs_to_book(source, key) {
            let s = b.to_string();
            let clip: String = s.chars().take(160).collect();
            faults.push(format!("broken: {clip}"));
        }
    }

    if let Some(old) = snapshot {
        if old.len() != list.len() {
            faults.push(format!("{} Cards before, {} now", old.len(), list.len()));
        }
        faults.extend(indexed_unit_changes(&TreeIndex::new(old), &index));
    }

    let ok = faults.is_empty();
    TreeReport { top, faults, ok }
}

pub fn format_text(r: &TreeReport) -> Vec<String> {
    let mut out = Vec::new();
    for t in &r.top {
        let loc = t["location"].as_str().unwrap_or("");
        let typ = t["type"].as_str().unwrap_or("");
        let own = t["own"].as_u64().unwrap_or(0);
        let title: String = t["title"].as_str().unwrap_or("").chars().take(50).collect();
        out.push(format!("{loc:>4} {typ:<6} {own:>5} {title}"));
    }
    if r.faults.is_empty() {
        out.push("no fault".to_string());
    } else {
        out.extend(r.faults.iter().cloned());
    }
    out
}

/// Normalizes a requested tree key or member address to its tree ID (`src/main.rs::tree_id`).
fn expected_tree_id(requested: &str) -> &str {
    let trimmed = requested.trim();
    if trimmed.contains('~')
        && let Some((tree, _)) = trimmed.split_once(['#', '/'])
    {
        return tree;
    }
    trimmed
        .split_once('/')
        .map(|(tree, _)| tree)
        .unwrap_or(trimmed)
}

/// Validates the live `get_tree` envelope (`archive_revision`, `tree` matching requested tree ID,
/// `root`, `zone == "literature"`, `complete == true`, and connected `cards` rooted at `tree`) (M8).
pub fn validate_tree_envelope(tree_reply: &Value, requested: &str) -> Result<(u64, String, Vec<Value>)> {
    let expected = expected_tree_id(requested);
    if expected.is_empty() {
        bail!("requested tree key cannot be empty");
    }
    let rev_before = tree_reply["archive_revision"]
        .as_u64()
        .context("get_tree answer lacks `archive_revision`")?;
    let canonical_key = tree_reply["tree"]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("get_tree answer lacks non-empty `tree` key")?
        .to_string();
    if canonical_key != expected {
        bail!(
            "get_tree returned tree `{canonical_key}`, expected `{expected}` (from requested `{requested}`)"
        );
    }
    match tree_reply["zone"].as_str() {
        Some("literature") => {}
        Some(other) => bail!("`{canonical_key}` is in the `{other}` zone, not a Literature tree"),
        None => bail!("get_tree answer for `{canonical_key}` lacks `zone` (expected `literature`)"),
    }
    if tree_reply["complete"].as_bool() != Some(true) {
        bail!("get_tree answer for `{canonical_key}` is not `complete: true`");
    }
    let declared_root = tree_reply["root"]
        .as_str()
        .filter(|s| !s.is_empty())
        .with_context(|| format!("get_tree answer for `{canonical_key}` lacks non-empty `root`"))?;
    if declared_root != canonical_key {
        bail!(
            "get_tree answer for `{canonical_key}` declares mismatched root `{declared_root}`"
        );
    }
    let list = tree_reply["cards"]
        .as_array()
        .cloned()
        .context("get_tree answer lacks `cards` array")?;
    let live_root = validate_tree_nodes(&list, "tree")?;
    if live_root != canonical_key {
        bail!("get_tree cards root `{live_root}` does not match requested tree `{canonical_key}`");
    }
    Ok((rev_before, canonical_key, list))
}

/// Retry a drifting view (`None`) while returning other read errors immediately.
fn retry_read_view<T>(mut read: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    const MAX_ATTEMPTS: usize = 3;
    for attempt in 1..=MAX_ATTEMPTS {
        if let Some(inputs) = read()? {
            return Ok(inputs);
        }
        if attempt < MAX_ATTEMPTS {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
    bail!("incomplete checker inputs: changing read view");
}

fn tree_view_matches(
    tree_revision: u64,
    tree_identity: Option<&Value>,
    broken_reply: &Value,
    closing_revision: u64,
    closing_identity: Option<&Value>,
) -> bool {
    // Older broken-link replies may omit fence fields. Opening and closing reads still agree.
    tree_revision == closing_revision
        && broken_reply
            .get("archive_revision")
            .is_none_or(|revision| revision.as_u64() == Some(tree_revision))
        && tree_identity.is_some_and(|identity| Some(identity) == closing_identity)
        && broken_reply
            .get("archive_identity")
            .is_none_or(|identity| Some(identity) == closing_identity)
}

fn rejects_tree_argument(error: &anyhow::Error) -> bool {
    let Some(fault) = error.downcast_ref::<ToolFault>() else {
        return false;
    };
    if fault.rpc_code == Some(-32602) {
        return true;
    }
    let message = fault.message.to_ascii_lowercase();
    [
        "invalid params",
        "invalid parameter",
        "invalid argument",
        "invalid_params",
        "unknown parameter",
        "unknown argument",
        "unknown field",
        "unexpected parameter",
        "unexpected argument",
        "unexpected field",
        "unrecognized parameter",
        "unrecognized argument",
        "unrecognized field",
        "additional properties",
    ]
    .into_iter()
    .any(|pattern| message.contains(pattern))
}

pub fn run_live(
    zt: &mut Zt,
    key: &str,
    snapshot: Option<&str>,
    json_out: bool,
) -> Result<(Vec<String>, u8, usize)> {
    let (canonical_key, list, broken) = retry_read_view(|| {
        let tree_reply = zt.call("get_tree", json!({ "tree": key }))?;
        let (rev_before, canonical_key, list) = validate_tree_envelope(&tree_reply, key)?;
        let tree_identity = tree_reply
            .get("archive_identity")
            .filter(|id| !id.is_null());
        let broken_reply = match zt.call("list_broken_links", json!({"tree": canonical_key})) {
            Err(error) if rejects_tree_argument(&error) => zt.call("list_broken_links", json!({}))?,
            reply => reply?,
        };
        let broken = broken_reply["broken"]
            .as_array()
            .context("list_broken_links answer lacks `broken` array")?;
        for (idx, b) in broken.iter().enumerate() {
            let Some(obj) = b.as_object() else {
                bail!("list_broken_links broken[{idx}] must be a JSON object");
            };
            let has_src = obj
                .get("source")
                .or_else(|| obj.get("from"))
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty());
            if !has_src {
                bail!("list_broken_links broken[{idx}] lacks a string `source`");
            }
        }
        let (after, after_identity) = zt.cards_with_identity(&[], "text")?;
        let matches = tree_view_matches(
            rev_before,
            tree_identity,
            &broken_reply,
            after.archive_revision,
            after_identity.as_ref(),
        );
        Ok(matches.then(|| (canonical_key, list, broken.to_vec())))
    })?;
    let snap_cards = match snapshot {
        Some(path) => {
            let raw = std::fs::read_to_string(path)
                .with_context(|| format!("failed to read snapshot {path}"))?;
            let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
            let parsed: Value =
                serde_json::from_str(raw).with_context(|| format!("{path} is not valid JSON"))?;
            let arr = parsed
                .as_array()
                .cloned()
                .with_context(|| format!("snapshot {path} must be a JSON array of cards"))?;
            let snap_root = validate_tree_nodes(&arr, path)?;
            if snap_root != canonical_key {
                bail!(
                    "snapshot {path} is rooted at `{snap_root}`, not requested tree `{canonical_key}`"
                );
            }
            Some(arr)
        }
        None => None,
    };
    let report = check_tree_data(&canonical_key, &list, &broken, snap_cards.as_deref());
    let fault_count = report.faults.len();
    let exit = if report.ok { 0 } else { 1 };
    let lines = if json_out {
        vec![serde_json::to_string_pretty(&report.to_json(&canonical_key))?]
    } else {
        format_text(&report)
    };
    Ok((lines, exit, fault_count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::stub_tool_exchange;
    use serde_json::json;

    fn stub_tree(
        mut opening_identity: impl FnMut() -> Option<Value> + Send + 'static,
        mut broken: impl FnMut(&Value) -> Value + Send + 'static,
    ) -> Zt {
        stub_tool_exchange(move |request| {
            assert_eq!(request["method"], "tools/call");
            let args = &request["params"]["arguments"];
            let result = match request["params"]["name"].as_str() {
                Some("get_tree") => {
                    assert_eq!(*args, json!({"tree": "K/1"}));
                    let mut result = json!({
                        "tree": "K", "root": "K", "zone": "literature", "complete": true,
                        "archive_revision": 7,
                        "cards": [card("K", None, "root", "idea", "Book")]
                    });
                    if let Some(identity) = opening_identity() {
                        result["archive_identity"] = identity;
                    }
                    result
                }
                Some("list_broken_links") => return broken(args),
                Some("get_cards") => {
                    assert_eq!(*args, json!({"addresses": [], "view": "text"}));
                    json!({
                        "cards": [], "missing": [], "complete": true,
                        "archive_revision": 7, "archive_identity": {"id": "A"}
                    })
                }
                name => panic!("unexpected MCP tool {name:?}"),
            };
            json!({"result": {"structuredContent": result}})
        })
    }

    #[test]
    fn live_tree_scopes_broken_links_to_the_canonical_tree() {
        let mut zt = stub_tree(|| Some(json!({"id": "A"})), |args| {
            assert_eq!(*args, json!({"tree": "K"}));
            json!({"result": {"structuredContent": {
                "broken": [], "archive_revision": 7, "archive_identity": {"id": "A"}
            }}})
        });
        assert_eq!(run_live(&mut zt, "K/1", None, false).unwrap(),
            (vec!["no fault".to_owned()], 0, 0));
    }

    #[test]
    fn live_tree_reports_same_revision_drift_for_missing_or_changed_opening_identity() {
        for opening_identity in [None, Some(Value::Null), Some(json!({"id": "B"}))] {
            let mut zt = stub_tree(
                move || opening_identity.clone(),
                |args| {
                    assert_eq!(*args, json!({"tree": "K"}));
                    json!({"result": {"structuredContent": {
                        "broken": [], "archive_revision": 7, "archive_identity": {"id": "A"}
                    }}})
                },
            );
            assert_eq!(
                run_live(&mut zt, "K/1", None, false).unwrap_err().to_string(),
                "incomplete checker inputs: changing read view"
            );
        }
    }

    #[test]
    fn live_tree_retries_when_opening_identity_returns_on_the_next_read() {
        let mut identities = [None, Some(json!({"id": "A"}))].into_iter();
        let mut broken = [json!([{"source": "K", "target": "Missing/1"}]), json!([])].into_iter();
        let mut zt = stub_tree(
            move || identities.next().expect("at most two opening reads"),
            move |args| {
                assert_eq!(*args, json!({"tree": "K"}));
                json!({"result": {"structuredContent": {
                    "broken": broken.next().expect("at most two broken-link reads"),
                    "archive_revision": 7
                }}})
            },
        );
        assert_eq!(
            run_live(&mut zt, "K/1", None, false).unwrap(),
            (vec!["no fault".to_owned()], 0, 0)
        );
    }

    #[test]
    fn live_tree_falls_back_when_legacy_server_rejects_tree_argument() {
        for refusal in [
            json!({"error": {"code": -32602, "message": "Invalid params"}}),
            json!({"error": {"code": -32000, "message": "Unknown parameter `tree`"}}),
            json!({"result": {"isError": true, "content": [{
                "type": "text", "text": "{\"error\":\"unknown parameter: tree\"}"
            }]}}),
            json!({"result": {"isError": true,
                "content": [{"type": "text", "text": "Structured result."}],
                "structuredContent": {"error": "unknown parameter: tree"}
            }}),
        ] {
            let link = json!({"source": "K", "target": "Missing/1"});
            let expected = format!("broken: {link}");
            let mut scoped = false;
            let mut zt = stub_tree(|| Some(json!({"id": "A"})), move |args| {
                if !scoped {
                    assert_eq!(*args, json!({"tree": "K"}));
                    scoped = true;
                    return refusal.clone();
                }
                assert_eq!(*args, json!({}));
                let result = json!({"broken": [{"source": "Other/1", "target": "K"}, link]});
                json!({"result": {"content": [{"type": "text", "text": result.to_string()}]}})
            });
            assert_eq!(run_live(&mut zt, "K/1", None, false).unwrap(), (vec![expected], 1, 1));
        }
    }

    #[test]
    fn live_tree_returns_unrelated_broken_link_errors() {
        let mut zt = stub_tree(|| Some(json!({"id": "A"})), |args| {
            assert_eq!(*args, json!({"tree": "K"}));
            json!({"error": {"code": -32603, "message": "archive unavailable"}})
        });
        assert_eq!(run_live(&mut zt, "K/1", None, false).unwrap_err().to_string(),
            "zt: archive unavailable");
    }

    fn read_test_views(
        broken: &[Value],
        closing_revision: u64,
        closing_identity: &Value,
    ) -> (Result<usize>, usize) {
        let tree_identity = json!({"id": "A"});
        let mut attempts = 0;
        let result = retry_read_view(|| {
            let broken_reply = &broken[attempts];
            attempts += 1;
            let matches = tree_view_matches(
                7,
                Some(&tree_identity),
                broken_reply,
                closing_revision,
                Some(closing_identity),
            );
            Ok(matches.then_some(attempts))
        });
        (result, attempts)
    }

    #[test]
    fn coherent_tree_reads_succeed_on_the_first_attempt() {
        let identity = json!({"id": "A"});
        let broken = [json!({"archive_revision": 7, "archive_identity": identity})];

        let (result, attempts) = read_test_views(&broken, 7, &identity);

        assert_eq!(result.unwrap(), 1);
        assert_eq!(attempts, 1);
    }

    #[test]
    fn tree_read_retries_transient_revision_drift() {
        let identity = json!({"id": "A"});
        let broken = [
            json!({"archive_revision": 6, "archive_identity": identity}),
            json!({"archive_revision": 7, "archive_identity": identity}),
        ];

        let (result, attempts) = read_test_views(&broken, 7, &identity);

        assert_eq!(result.unwrap(), 2);
        assert_eq!(attempts, 2);
    }

    #[test]
    fn tree_read_reports_persistent_drift_after_three_attempts() {
        let identity = json!({"id": "A"});
        let reply = json!({"archive_revision": 7, "archive_identity": identity});
        let broken = [reply.clone(), reply.clone(), reply];

        let (result, attempts) = read_test_views(&broken, 8, &identity);

        assert_eq!(
            result.unwrap_err().to_string(),
            "incomplete checker inputs: changing read view"
        );
        assert_eq!(attempts, 3);
    }

    #[test]
    fn tree_read_retries_identity_drift_at_the_same_revision() {
        let identity = json!({"id": "A"});
        let other_identity = json!({"id": "B"});
        let broken = [
            json!({"archive_revision": 7, "archive_identity": other_identity}),
            json!({"archive_revision": 7, "archive_identity": identity}),
        ];

        let (result, attempts) = read_test_views(&broken, 7, &identity);

        assert_eq!(result.unwrap(), 2);
        assert_eq!(attempts, 2);
    }

    #[test]
    fn tree_read_uses_closing_view_for_legacy_broken_links_reply() {
        let identity = json!({"id": "A"});
        let other_identity = json!({"id": "B"});
        let legacy = json!({"broken": []});
        let (result, attempts) = read_test_views(std::slice::from_ref(&legacy), 7, &identity);

        assert_eq!(result.unwrap(), 1);
        assert_eq!(attempts, 1);
        assert!(!tree_view_matches(7, Some(&identity), &legacy, 8, Some(&identity)));
        assert!(!tree_view_matches(7, Some(&identity), &legacy, 7, Some(&other_identity)));
    }

    #[test]
    fn attached_connection_requests_use_the_subtree_id() {
        for address in ["Hart1995~1", "Hart1995~1#4", "Hart1995~1/2"] {
            assert_eq!(expected_tree_id(address), "Hart1995~1");
        }
    }

    fn card(address: &str, parent: Option<&str>, edge: &str, typ: &str, title: &str) -> Value {
        json!({ "address": address, "parent": parent, "edge": edge, "type": typ, "title": title })
    }

    #[test]
    fn deep_tree_validation_preserves_parent_diagnostics() {
        const DEPTH: usize = 20_000;
        let mut cards = vec![card("K", None, "root", "idea", "Book")];
        for i in 1..=DEPTH {
            let address = format!("K/{i}");
            let parent = if i == 1 { "K".to_owned() } else { format!("K/{}", i - 1) };
            cards.push(card(&address, Some(&parent), "direct", "idea", "Chapter"));
        }
        assert_eq!(validate_tree_nodes(&cards, "snap").unwrap(), "K");

        cards[1]["parent"] = json!("K/1");
        assert_eq!(validate_tree_nodes(&cards, "snap").unwrap_err().to_string(),
            "snap contains a parent cycle involving `K/1`");

        cards[1]["parent"] = json!("K/missing");
        assert_eq!(validate_tree_nodes(&cards, "snap").unwrap_err().to_string(),
            "snap node `K/1` references missing parent `K/missing`");

        cards[1]["parent"] = Value::Null;
        assert_eq!(validate_tree_nodes(&cards, "snap").unwrap_err().to_string(),
            "snap non-root node `K/1` lacks a `parent`");
    }

    #[test]
    fn deep_direct_chain_reports_each_top_card_with_its_own_size() {
        const DEPTH: usize = 20_000;
        let mut cards = vec![card("K", None, "root", "idea", "Book")];
        for i in 1..=DEPTH {
            let address = format!("K/{i}");
            let parent = if i == 1 { "K".to_owned() } else { format!("K/{}", i - 1) };
            cards.push(card(&address, Some(&parent), "direct", "model", "Chapter"));
        }
        let report = check_tree_data("K", &cards, &[], Some(&cards));
        assert!(report.ok, "{:?}", report.faults);
        assert_eq!(report.top.len(), DEPTH);
        for (i, row) in report.top.iter().enumerate() {
            let location = (i + 1).to_string();
            assert_eq!(row["location"].as_str(), Some(location.as_str()));
            assert_eq!(row["own"], 1);
        }
    }

    fn unit(address: &str, parent: &str, n: usize) -> Vec<Value> {
        let mut out = vec![json!({
            "address": address,
            "parent": parent,
            "edge": "side",
            "type": "model",
            "facet": "规格",
            "title": "规格：基准"
        })];
        for i in 0..n {
            let ch = (b'a' + i as u8) as char;
            let a = format!("{address}|{ch}");
            out.push(card(&a, Some(address), "side", "idea", &a));
        }
        out
    }

    #[test]
    fn unit_changes_compares_multiset_of_sizes_per_type_and_title() {
        let mut before = vec![
            card("K", None, "root", "idea", "K"),
            card("K/1", Some("K"), "direct", "idea", "K/1"),
            card("K/2", Some("K/1"), "direct", "idea", "K/2"),
        ];
        before.extend(unit("K/1|a", "K/1", 3));
        before.extend(unit("K/2|a", "K/2", 1));

        let mut reordered = vec![
            card("K", None, "root", "idea", "K"),
            card("K/1", Some("K"), "direct", "idea", "K/1"),
            card("K/2", Some("K/1"), "direct", "idea", "K/2"),
        ];
        reordered.extend(unit("K/1|a", "K/1", 1));
        reordered.extend(unit("K/2|a", "K/2", 3));
        assert!(unit_changes(&before, &reordered).is_empty());

        let mut shrunk = vec![
            card("K", None, "root", "idea", "K"),
            card("K/1", Some("K"), "direct", "idea", "K/1"),
            card("K/2", Some("K/1"), "direct", "idea", "K/2"),
        ];
        shrunk.extend(unit("K/1|a", "K/1", 2));
        shrunk.extend(unit("K/2|a", "K/2", 1));
        assert_eq!(unit_changes(&before, &shrunk).len(), 1);
    }

    #[test]
    fn live_term_role_adjacent_lists_strict_broken_source_and_cyclic_snapshot_guards() {
        // Real core shape: Term list has term_role:"list" + term_list:"K/2"; adjacent Cited list is K/3;
        // an unfiled Term card K/1|a has term_role:"card" and term_list:null -> must NOT be flagged as a list!
        let clean_list = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", Some("K"), "direct", "idea", "Chapter 1"),
            json!({ "address": "K/1|a", "parent": "K/1", "edge": "side", "type": "term", "term_role": "card", "term_list": null, "title": "术语" }),
            json!({ "address": "K/2", "parent": "K/1", "edge": "direct", "type": "term", "term_role": "list", "term_list": "K/2", "title": "术语表" }),
            json!({ "address": "K/3", "parent": "K/2", "edge": "direct", "type": "cited", "title": "参考文献" }),
            json!({ "address": "K/3|a", "parent": "K/3", "edge": "side", "type": "cited", "title": "引用卡" }),
        ];
        // Broken link from another book pointing to K/99 must NOT be attributed to K;
        // broken link from root K pointing to X/9 MUST be attributed to K!
        let broken = vec![
            json!({ "source": "Other/1", "target": "K/99", "reason": "missing" }),
            json!({ "source": "K", "target": "X/9", "reason": "missing" }),
        ];
        let r = check_tree_data("K", &clean_list, &broken, None);
        assert_eq!(r.faults.len(), 1, "{:?}", r.faults);
        assert!(r.faults[0].contains("X/9"), "{:?}", r.faults);

        // Misplaced Term list (with term_role:"list" and term_list:"K/1|b") MUST be caught!
        let misplaced = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", Some("K"), "direct", "idea", "Chapter 1"),
            json!({ "address": "K/1|b", "parent": "K/1", "edge": "side", "type": "term", "term_role": "list", "term_list": "K/1|b", "title": "术语表" }),
        ];
        let rm = check_tree_data("K", &misplaced, &[], None);
        assert!(!rm.ok);
        assert!(rm.faults.iter().any(|f| f.contains("K/1|b")), "{:?}", rm.faults);

        // Cyclic parent snapshot must fail validation cleanly instead of recursing forever.
        let cyclic = vec![
            card("K/1", Some("K/2"), "side", "model", "A"),
            card("K/2", Some("K/1"), "side", "model", "B"),
        ];
        assert!(validate_tree_nodes(&cyclic, "snap").is_err());

        // P1-5: dangling parent pointer must fail validation cleanly.
        let dangling = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", Some("K/missing"), "direct", "idea", "Orphan"),
        ];
        assert!(validate_tree_nodes(&dangling, "snap").is_err());

        // P1-5: unit_changes reports vanished and newly added whole-unit keys even when total card count matches.
        let snap_before = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", Some("K"), "direct", "model", "Model A"),
        ];
        let snap_after = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", Some("K"), "direct", "model", "Model B"),
        ];
        let diff = unit_changes(&snap_before, &snap_after);
        assert_eq!(diff.len(), 2, "must report both vanished Model A and added Model B: {diff:?}");

        // P1-5: Cited list before Term list on top line must be flagged.
        let wrong_order = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", Some("K"), "direct", "idea", "Chapter 1"),
            json!({ "address": "K/2", "parent": "K/1", "edge": "direct", "type": "cited", "title": "参考文献" }),
            json!({ "address": "K/3", "parent": "K/2", "edge": "direct", "type": "term", "term_role": "list", "term_list": "K/3", "title": "术语表" }),
        ];
        let r_order = check_tree_data("K", &wrong_order, &[], None);
        assert!(!r_order.ok);
        assert!(r_order.faults.iter().any(|f| f.contains("Cited") && f.contains("Term")), "{:?}", r_order.faults);

        // M8: empty list, multiple roots, and non-root missing parent must all fail validation.
        assert!(validate_tree_nodes(&[], "snap").is_err());
        let multi_root = vec![
            card("K", None, "root", "idea", "Book 1"),
            card("K2", None, "root", "idea", "Book 2"),
        ];
        assert!(validate_tree_nodes(&multi_root, "snap").is_err());
        let orphan_non_root = vec![
            card("K", None, "root", "idea", "Book"),
            card("K/1", None, "direct", "idea", "No parent"),
        ];
        assert!(validate_tree_nodes(&orphan_non_root, "snap").is_err());

        // M8: live get_tree envelope requires zone == "literature", complete == true, matching root,
        // and root agreement with cards; snapshot root is returned for book-identity verification.
        let valid_env = json!({
            "archive_revision": 1,
            "tree": "K",
            "root": "K",
            "zone": "literature",
            "complete": true,
            "cards": [card("K", None, "root", "idea", "Book"), card("K/1", Some("K"), "direct", "idea", "Ch1")]
        });
        assert!(validate_tree_envelope(&valid_env, "K").is_ok());
        assert!(validate_tree_envelope(&valid_env, "K/1").is_ok());
        assert!(validate_tree_envelope(&valid_env, "OtherBook").is_err());
        let mut no_zone = valid_env.clone();
        no_zone.as_object_mut().unwrap().remove("zone");
        assert!(validate_tree_envelope(&no_zone, "K").is_err());
        let mut incomplete = valid_env.clone();
        incomplete["complete"] = json!(false);
        assert!(validate_tree_envelope(&incomplete, "K").is_err());
        let mut wrong_root = valid_env.clone();
        wrong_root["cards"] = json!([card("WrongBook", None, "root", "idea", "Book")]);
        assert!(validate_tree_envelope(&wrong_root, "K").is_err());
        assert_eq!(
            validate_tree_nodes(&[card("WrongBook", None, "root", "idea", "Other")], "snap").unwrap(),
            "WrongBook"
        );
    }
}
