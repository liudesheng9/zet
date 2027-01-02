//! Bounded identified writes within one archive transaction.

use crate::scope::CardId;
use anyhow::{Context, Result, bail};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

#[derive(Debug)]
pub(crate) struct Conflict {
    pub(crate) address: String,
    pub(crate) reason: String,
    pub(crate) observed_body: String,
    pub(crate) observed_fingerprint: String,
}

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at `{}`", self.reason, self.address)
    }
}
impl std::error::Error for Conflict {}
impl Conflict {
    pub(crate) fn value(&self) -> Value {
        json!({"error":self.to_string(),"code":"write_conflict","address":self.address,"observed_body":self.observed_body,"observed_fingerprint":self.observed_fingerprint,"complete":false})
    }

    fn unavailable_term_head(address: &str, reason: impl std::fmt::Display) -> Self {
        Self {
            address: address.to_string(),
            reason: format!("auto_term_heads: {reason}"),
            observed_body: String::new(),
            observed_fingerprint: String::new(),
        }
    }
}

/// One resolved argument tree and every reference name that no successful item bound, so a preview
/// can tell a dependent item from an ordinary unresolved reference (R196).
struct Resolved {
    value: Value,
    missing: BTreeSet<String>,
}

impl Resolved {
    /// The ordinary failure contract: an unbound reference stops the request.
    fn checked(self) -> Result<Value> {
        match self.missing.into_iter().next() {
            Some(name) => bail!("unresolved earlier client reference `@@{name}`"),
            None => Ok(self.value),
        }
    }
}

/// The most Cards one batch may rename or delete (D3, #231): a larger reorganization is several
/// batches.
const MAX_TREE_CHANGES: usize = 2000;

/// Where every start-state Card of a batch that shifts filings is now (D1, #231). A literal address in
/// such a batch names the Card that held it when the batch started; earlier items' renames carry it
/// along, and a Card an earlier item deleted cannot be named again.
struct Follow {
    /// Filing addresses resolved from the batch's literal arguments.
    start: BTreeSet<String>,
    aliases: BTreeMap<String, String>,
    non_filing: BTreeMap<String, &'static str>,
    /// Start address to current address, for the start Cards that moved.
    current_of: BTreeMap<String, String>,
    /// Current address to start address, for the same Cards.
    start_of: BTreeMap<String, String>,
    /// Current addresses of the Cards the batch made.
    created: BTreeSet<String>,
    /// Start addresses of the deleted start Cards.
    deleted: BTreeSet<String>,
    rewritten: usize,
    breaks: BTreeSet<(String, String)>,
}

impl Follow {
    fn start(conn: &rusqlite::Connection, items: &[Value]) -> Result<Self> {
        use crate::read::ReadTarget;

        let mut start = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut aliases = BTreeMap::new();
        let mut non_filing = BTreeMap::new();
        for item in items {
            let tool = item["tool"].as_str().context("missing item tool")?;
            let op_key = item["op_key"].as_str().context("missing item op_key")?;
            if has_receipt(conn, op_key)? {
                continue;
            }
            let mut remember = |literal: &str| {
                if seen.insert(literal.to_string()) {
                    match crate::read::resolve(conn, literal)? {
                        ReadTarget::LiveCard { card, .. } => {
                            if literal != card.address {
                                aliases.insert(literal.to_string(), card.address.clone());
                            }
                            start.insert(card.address);
                        }
                        ReadTarget::SecondaryCoord { .. } => {
                            non_filing.insert(literal.to_string(), "Secondary");
                        }
                        ReadTarget::MissingCoord { .. } => {
                            non_filing.insert(literal.to_string(), "Missing");
                        }
                        _ => {}
                    }
                }
                Ok(literal.to_string())
            };
            let arguments = &item["arguments"];
            for field in Self::address_fields(tool) {
                Self::map_addresses(&arguments[field], &mut remember)?;
            }
            if tool == "edit_card"
                && let Some(heads) = arguments["auto_term_heads"].as_array()
            {
                for head in heads {
                    Self::map_addresses(&head["at"], &mut remember)?;
                }
            }
        }
        Ok(Self {
            start,
            aliases,
            non_filing,
            current_of: BTreeMap::new(),
            start_of: BTreeMap::new(),
            created: BTreeSet::new(),
            deleted: BTreeSet::new(),
            rewritten: 0,
            breaks: BTreeSet::new(),
        })
    }

    /// The current address of the start Card `literal` names.
    fn address(&self, literal: &str) -> Result<String> {
        let start = self.aliases.get(literal).map_or(literal, String::as_str);
        if self.deleted.contains(start) {
            bail!(
                "card_deleted_in_batch: `{literal}` was deleted by an earlier item of this batch"
            );
        }
        if let Some(kind) = self.non_filing.get(literal) {
            bail!("`{literal}` is a {kind} Coordinate; name a live Filing Card");
        }
        if !self.start.contains(start) {
            bail!(
                "`{literal}` names no Card at the start of this batch; name a Card the batch made by its @@client_ref"
            );
        }
        Ok(self
            .current_of
            .get(start)
            .cloned()
            .unwrap_or_else(|| start.to_string()))
    }

    /// The start address of the Card now at `current`.
    fn start_address(&self, current: &str) -> String {
        self.start_of
            .get(current)
            .cloned()
            .unwrap_or_else(|| current.to_string())
    }

    fn address_fields(tool: &str) -> impl Iterator<Item = &'static str> {
        let fields: &[&str] = if is_connection_batch_tool(tool) {
            &[]
        } else {
            &[
                "at", "before", "after", "side_of", "into", "from", "through", "parent",
                "sources", "side", "direct",
            ]
        };
        fields
            .iter()
            .copied()
            // move_card's to is a vacant slot and remains subject to tree_ops' batch rules.
            .chain((tool == "relink").then_some("to"))
    }

    fn map_addresses(value: &Value, map: &mut impl FnMut(&str) -> Result<String>) -> Result<Value> {
        match value {
            Value::String(literal) if !literal.starts_with("@@") && !literal.is_empty() => {
                Ok(json!(map(literal)?))
            }
            Value::Array(items) => Ok(Value::Array(
                items
                    .iter()
                    .map(|item| Self::map_addresses(item, map))
                    .collect::<Result<_>>()?,
            )),
            other => Ok(other.clone()),
        }
    }

    /// Map literal start-state addresses before resolving references to earlier batch items.
    fn translate(&self, tool: &str, arguments: &Value) -> Result<Value> {
        let mut translated = arguments.clone();
        let Some(fields) = translated.as_object_mut() else {
            return Ok(translated);
        };
        for name in Self::address_fields(tool) {
            if let Some(value) = fields.get(name) {
                let current = Self::map_addresses(value, &mut |literal| self.address(literal))?;
                fields.insert(name.to_string(), current);
            }
        }
        if tool == "edit_card"
            && let Some(Value::Array(heads)) = fields.get_mut("auto_term_heads")
        {
            for head in heads {
                if let Some(at) = head.get_mut("at") {
                    *at = Self::map_addresses(at, &mut |literal| {
                        self.address(literal).map_err(|error| {
                            Conflict::unavailable_term_head(literal, error).into()
                        })
                    })?;
                }
            }
        }
        if !self.current_of.is_empty() {
            for name in ["title", "body", "text"] {
                if let Some(Value::String(authored)) = fields.get(name) {
                    let body = crate::link::rewrite_body(authored, &self.current_of)?;
                    fields.insert(name.to_string(), json!(body));
                }
            }
            if let Some(paragraph) = fields.get_mut("owned_paragraph")
                && let Some(text) = paragraph["text"].as_str()
            {
                paragraph["text"] = json!(crate::link::rewrite_body(text, &self.current_of)?);
            }
        }
        Ok(translated)
    }

    /// One item renamed these Cards (current addresses, old to new).
    fn renamed(&mut self, mapping: &BTreeMap<String, String>) {
        let mut moves = Vec::new();
        for (old, new) in mapping {
            if self.created.remove(old) {
                moves.push((None, new.clone()));
            } else {
                let start = self.start_of.remove(old).unwrap_or_else(|| old.clone());
                moves.push((Some(start), new.clone()));
            }
        }
        for (start, new) in moves {
            match start {
                None => {
                    self.created.insert(new);
                }
                Some(start) => {
                    self.start_of.insert(new.clone(), start.clone());
                    self.current_of.insert(start, new);
                }
            }
        }
    }

    /// One item deleted these Cards (current addresses).
    fn removed(&mut self, deleted: &BTreeSet<String>) {
        for current in deleted {
            if self.created.remove(current) {
                continue;
            }
            let start = self.start_of.remove(current).unwrap_or_else(|| current.clone());
            self.current_of.remove(&start);
            self.deleted.insert(start);
        }
    }

    fn moved(&self) -> BTreeMap<&String, &String> {
        self.current_of.iter().filter(|(start, now)| start != now).collect()
    }

    /// How many start Cards the batch renamed or deleted, for the cap.
    fn size(&self) -> usize {
        self.moved().len() + self.deleted.len()
    }

    /// The composed plan, in start-state addresses.
    fn plan(&self) -> Value {
        json!({
            "moved": self.moved(),
            "deleted": self.deleted,
            "links_that_will_break": self.breaks.iter().map(|(source, target)| json!({"source": source, "target": target})).collect::<Vec<_>>(),
            "link_macros_rewritten": self.rewritten,
        })
    }
}

fn resolve(value: &Value, refs: &BTreeMap<String, String>, chunk_start: usize) -> Resolved {
    let mut missing = BTreeSet::new();
    let value = resolve_into(value, refs, chunk_start, &mut missing);
    Resolved { value, missing }
}

/// Resolve every reference an earlier successful item bound; an unbound reference keeps its literal
/// `@@name` and is reported, so nothing is ever fabricated for it.
fn resolve_into(
    value: &Value,
    refs: &BTreeMap<String, String>,
    chunk_start: usize,
    missing: &mut BTreeSet<String>,
) -> Value {
    match value {
        Value::String(text) => {
            let mut rest = text.as_str();
            let mut out = String::new();
            while let Some(offset) = rest.find("@@") {
                out.push_str(&rest[..offset]);
                rest = &rest[offset + 2..];
                let end = rest
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
                    .count();
                let name = &rest[..end];
                match refs.get(name).filter(|_| {
                    chunk_start == 0
                        || name
                            .parse::<usize>()
                            .is_ok_and(|index| index >= chunk_start)
                }) {
                    Some(address) => out.push_str(address),
                    None => {
                        missing.insert(name.to_string());
                        out.push_str("@@");
                        out.push_str(name);
                    }
                }
                rest = &rest[end..];
            }
            out.push_str(rest);
            Value::String(out)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|v| resolve_into(v, refs, chunk_start, missing))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), resolve_into(v, refs, chunk_start, missing)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn hash(value: &Value) -> String {
    fn canonical(value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), canonical(v)))
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .collect(),
            ),
            Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
            other => other.clone(),
        }
    }
    format!(
        "{:x}",
        Sha256::digest(canonical(value).to_string().as_bytes())
    )
}

fn request(tool: &str, arguments: &Value) -> Result<Value> {
    fn line_endings(value: &Value) -> Value {
        match value {
            Value::String(text) => json!(text.replace("\r\n", "\n")),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), line_endings(v)))
                    .collect(),
            ),
            Value::Array(items) => Value::Array(items.iter().map(line_endings).collect()),
            other => other.clone(),
        }
    }
    let mut arguments = line_endings(arguments);
    if matches!(tool, "move_card" | "move_span")
        && let Some(fields) = arguments.as_object_mut()
    {
        // Empty destination strings are omissions in tree_ops::destination.
        for field in ["before", "after", "side_of"] {
            if fields.get(field).and_then(Value::as_str) == Some("") {
                fields.remove(field);
            }
        }
    }
    let arguments = crate::ops::canonical_write_args(tool, &arguments)?;
    Ok(json!({"tool":tool,"arguments":arguments}))
}

fn fingerprint(conn: &rusqlite::Connection, address: &str) -> Result<String> {
    fingerprint_card(&crate::load_card(conn, address)?)
}

fn fingerprint_card(card: &crate::Card) -> Result<String> {
    let parsed = crate::parse_card_text(&card.text)?;
    let mut authored = json!({"title":parsed.title,"body":parsed.body.as_ref(),"bibtex":card.bibtex,"type":card.card_type.id(),"facet":card.facet.as_ref().map(crate::model::Facet::id),"emphasis":card.emphasis.map(crate::model::Emphasis::id),"level":card.level.map(crate::model::Level::id),"hub_level":card.hub_level.map(crate::hub::HubLevel::id),"form":card.form.map(crate::math::MathForm::id)});
    // A nonempty term name is part of the receipt identity, in the same field convention the digest
    // guard uses. A Card without one keeps exactly its old projection, so retained receipts stay
    // comparable (S07-AC06, R0245).
    if let Some(term) = &card.term_name {
        authored["term"] = json!(term);
    }
    Ok(hash(&authored))
}

fn guard_edit(
    conn: &rusqlite::Connection,
    args: &Value,
    card: &crate::Card,
    current: &str,
) -> Result<()> {
    let address = &card.address;
    let literal = args.get("base_fingerprint");
    let receipt = args.get("base_receipt");
    if literal.is_none() && receipt.is_none() {
        bail!("identified edit requires an authored base_fingerprint or base_receipt");
    }
    if literal.is_some() && receipt.is_some() {
        bail!("use one authored base_fingerprint or base_receipt");
    }
    let mut expected = None;
    if let Some(value) = literal {
        expected = Some(
            value
                .as_str()
                .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
                .context("base_fingerprint must be a 64-character authored SHA-256")?
                .to_ascii_lowercase(),
        );
    }
    if let Some(key) = receipt {
        let key = key
            .as_str()
            .context("base_receipt must be an operation key")?;
        let stored: Option<String> = conn
            .query_row(
                "SELECT result_json FROM applied_ops WHERE op_key=?1",
                [key],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(stored) = stored {
            let result: Value = serde_json::from_str(&stored).context("invalid base receipt")?;
            if receipt_address(conn, &result)?.as_ref() == Some(address) {
                expected = result["after_fingerprint"].as_str().map(str::to_string);
            }
        }
        if expected.is_none() {
            expected = Some(String::new());
        }
    }
    if expected
        .as_deref()
        .is_some_and(|expected| expected != current)
    {
        let reason = if expected.as_deref() == Some("") {
            "base receipt was not found for this Card"
        } else {
            "authored base changed"
        };
        return Err(Conflict {
            address: address.to_string(),
            reason: reason.into(),
            observed_body: crate::parse_card_text(&card.text)?.body.to_string(),
            observed_fingerprint: current.to_string(),
        }
        .into());
    }
    Ok(())
}

fn guard_auto_term_heads(conn: &rusqlite::Connection, heads: &Value) -> Result<()> {
    use zt_check::term::{AUTO_LINK_LABEL, AUTO_LINK_OFF, CONTINUATION_LABEL, parse_template};

    for entry in heads.as_array().context("auto_term_heads must be an array")? {
        let at = entry["at"]
            .as_str()
            .filter(|at| !at.is_empty())
            .context("auto_term_heads entry requires a nonempty at string")?;
        let expected_id = entry["card_id"]
            .as_str()
            .context("auto_term_heads entry requires a card_id string")?;
        let expected_term = entry["term"]
            .as_str()
            .context("auto_term_heads entry requires a term string")?;
        let crate::read::ReadTarget::LiveCard { card, .. } = crate::read::resolve(conn, at)? else {
            return Err(Conflict::unavailable_term_head(at, "no live Term head").into());
        };
        let head = crate::load_card(conn, &card.address)?;
        let body = crate::parse_card_text(&head.text)?.body;
        let template = parse_template(&body);
        let reason = if crate::coord::card_id_of_row(conn, head.row_id)? != expected_id {
            "Term head card_id mismatch"
        } else if head.card_type != crate::CardType::Term
            || head.term_name.as_deref().is_none_or(|name| name.trim().is_empty())
            || template.line(CONTINUATION_LABEL).is_some()
        {
            "Card is no longer a named Term head"
        } else if !expected_term.is_empty() && head.term_name.as_deref() != Some(expected_term) {
            "Term head name changed"
        } else if template
            .line(AUTO_LINK_LABEL)
            .is_some_and(|line| line.value.trim() == AUTO_LINK_OFF)
        {
            "Term head opted out of automatic linking"
        } else {
            continue;
        };
        return Err(Conflict {
            address: head.address.clone(),
            reason: format!("auto_term_heads: {reason}"),
            observed_body: body.to_string(),
            observed_fingerprint: fingerprint_card(&head)?,
        }
        .into());
    }
    Ok(())
}

fn paragraph_spans(body: &str, paragraph: &str) -> Vec<std::ops::Range<usize>> {
    let fenced = crate::link::fenced_code_ranges(body);
    let code = crate::link::code_ranges(body);
    body.match_indices(paragraph)
        .filter_map(|(start, _)| {
            let end = start + paragraph.len();
            let before = start == 0
                || (body[..start].ends_with('\n')
                    && body[..start]
                        .lines()
                        .last()
                        .is_none_or(|line| line.trim().is_empty()));
            let after = end == body.len()
                || body[end..]
                    .strip_prefix("\r\n")
                    .or_else(|| body[end..].strip_prefix('\n'))
                    .is_some_and(|rest| {
                        rest.lines()
                            .next()
                            .is_none_or(|line| line.trim().is_empty())
                    });
            let crosses = code.iter().any(|code| {
                (code.start < start && start < code.end) || (code.start < end && end < code.end)
            });
            (before
                && after
                && !crosses
                && !fenced
                    .iter()
                    .any(|code| code.start < end && start < code.end))
            .then_some(start..end)
        })
        .collect()
}

fn owned_paragraph(
    conn: &rusqlite::Connection,
    access: crate::Access,
    args: &Value,
    current: &str,
    changes: &mut crate::link_index::Changes,
    cache: &mut BTreeMap<String, crate::artifact::ArtifactStatus>,
    gate_cache: &mut crate::gate::GateCache,
) -> Result<(Value, bool)> {
    for key in args
        .as_object()
        .context("paragraph arguments must be an object")?
        .keys()
    {
        if !["at", "base_fingerprint", "base_receipt", "owned_paragraph"].contains(&key.as_str()) {
            bail!("owned_paragraph cannot combine with argument `{key}`");
        }
    }
    let address = args["at"].as_str().context("missing paragraph at")?;
    let card = crate::load_card(conn, address)?;
    access.ensure_writable(card.workspace)?;
    let address = &card.address;
    crate::tree_lock::ensure_unlocked(conn, crate::tree_lock::Change::Edit(card.row_id))?;
    let range = crate::card::authored_body_range(&card.text)?;
    let original_body = &card.text[range.clone()];
    let spec = args["owned_paragraph"]
        .as_object()
        .context("owned_paragraph must be an object")?;
    for key in spec.keys() {
        if !["text", "replaces_receipt", "adopt_legacy"].contains(&key.as_str()) {
            bail!("unknown owned_paragraph field `{key}`");
        }
    }
    let text = spec
        .get("text")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .context("owned paragraph text must be nonempty")?;
    if text.starts_with(['\r', '\n'])
        || text.ends_with(['\r', '\n'])
        || text.lines().any(|line| line.trim().is_empty())
        || text.contains(crate::card::REVERSE_MARKER)
        || !crate::link::fenced_code_ranges(text).is_empty()
    {
        bail!(
            "owned paragraph text must be one paragraph without a generated marker or fenced code"
        );
    }
    let replaces = match spec.get("replaces_receipt") {
        None | Some(Value::Null) => None,
        Some(Value::String(key)) if !key.is_empty() => Some(key.as_str()),
        _ => bail!("replaces_receipt must be an operation key or null"),
    };
    let adopt = match spec.get("adopt_legacy") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        _ => bail!("adopt_legacy must be a boolean"),
    };
    let conflict = |reason: &str| {
        anyhow::Error::from(Conflict {
            address: address.to_string(),
            reason: reason.into(),
            observed_body: original_body.to_string(),
            observed_fingerprint: current.to_string(),
        })
    };
    let desired = paragraph_spans(original_body, text);
    let (body, adopted) = if let Some(key) = replaces {
        let stored: Option<String> = conn
            .query_row(
                "SELECT result_json FROM applied_ops WHERE op_key=?1",
                [key],
                |r| r.get(0),
            )
            .optional()?;
        let prior: Value = stored
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?
            .unwrap_or(Value::Null);
        let old = prior["owned_paragraph"]["text"]
            .as_str()
            .filter(|s| !s.is_empty());
        if receipt_address(conn, &prior)?.as_ref() != Some(address) || old.is_none() {
            return Err(conflict(
                "the named receipt does not own a paragraph of this Card",
            ));
        }
        let old = old.unwrap();
        let spans = paragraph_spans(original_body, old);
        if spans.len() == 1 {
            if old != text && !desired.is_empty() {
                return Err(conflict(
                    "both the owned and desired paragraphs are present; review duplicate content",
                ));
            }
            let mut body = original_body.to_string();
            body.replace_range(spans[0].clone(), text);
            (body, false)
        } else if spans.is_empty() && adopt && desired.len() == 1 {
            (original_body.to_string(), true)
        } else {
            return Err(conflict(if spans.is_empty() {
                "owned paragraph is absent or changed"
            } else {
                "owned paragraph occurs more than once"
            }));
        }
    } else if adopt {
        if desired.len() != 1 {
            return Err(conflict(
                "verified legacy adoption requires exactly one desired paragraph",
            ));
        }
        (original_body.to_string(), true)
    } else {
        if !desired.is_empty() {
            return Err(conflict(
                "desired paragraph is already present; explicit verified legacy adoption is required",
            ));
        }
        (
            if original_body.is_empty() {
                text.to_string()
            } else {
                format!("{original_body}\n\n{text}")
            },
            false,
        )
    };
    if paragraph_spans(&body, text).len() != 1 {
        return Err(conflict(
            "desired text is not one standalone authored paragraph in the resulting Card",
        ));
    }
    crate::link_index::validate(conn, text, None)?;
    let changed = body != original_body;
    let mut accepted = crate::gate::Accepted::none();
    if changed {
        let mut written = card.text.to_string();
        let inserted = if range.is_empty() {
            let prefix = &card.text[..range.start];
            let separator = if !prefix.ends_with('\n') {
                "\n\n"
            } else if prefix
                .lines()
                .last()
                .is_some_and(|line| !line.trim().is_empty())
            {
                "\n"
            } else {
                ""
            };
            format!("{separator}{body}\n\n")
        } else {
            body.clone()
        };
        written.replace_range(range, &inserted);
        crate::archive::require_artifacts_tx(conn, Some(&card.text), &written, Some(cache))?;
        accepted = crate::gate::check_proposed_cached(
            conn,
            &crate::gate::Candidate::edit(
                &card,
                &written,
                card.card_type,
                card.facet.clone(),
                card.emphasis,
                card.level,
                card.hub_level,
                card.form,
            ),
            Some(gate_cache),
        )?;
        let (card_title, is_restatement) = crate::card_title_meta(&written)?;
        let card_id = crate::coord::card_id_of_row(conn, card.row_id)?;
        crate::coord::collect_card_trees(conn, &card_id, changes.dirty_trees_mut())?;
        conn.execute(
            "UPDATE cards SET text=?1, card_title=?2, is_restatement=?3, verified_quotes=?4 WHERE row_id=?5",
            rusqlite::params![written, card_title, is_restatement, accepted.verified_quotes_json(), card.row_id],
        )?;
    } else {
        crate::gate::validate_level_and_form(card.level, card.form)?;
    }
    let mut result = json!({"address":address,"owned_paragraph":{"address":address,"text":text,"replaces_receipt":replaces,"adopted":adopted}});
    accepted.attach(&mut result);
    Ok((result, changed))
}

fn authored_bytes(arguments: &Value) -> usize {
    ["title", "body", "text", "bibtex"]
        .iter()
        .map(|name| arguments[name].as_str().map(str::len).unwrap_or(0))
        .sum::<usize>()
        + arguments["owned_paragraph"]["text"]
            .as_str()
            .map(str::len)
            .unwrap_or(0)
}

/// Match the thin client's concrete bindings for references to earlier chunks.
fn resolve_before(
    value: &Value,
    refs: &BTreeMap<String, String>,
    start: usize,
) -> Result<Resolved> {
    let mut missing = BTreeSet::new();
    let value = resolve_before_into(value, refs, start, &mut missing)?;
    Ok(Resolved { value, missing })
}

fn resolve_before_into(
    value: &Value,
    refs: &BTreeMap<String, String>,
    start: usize,
    missing: &mut BTreeSet<String>,
) -> Result<Value> {
    Ok(match value {
        Value::String(text) => {
            let mut rest = text.as_str();
            let mut out = String::new();
            while let Some(offset) = rest.find("@@") {
                out.push_str(&rest[..offset]);
                rest = &rest[offset + 2..];
                let end = rest.bytes().take_while(u8::is_ascii_digit).count();
                if end == 0 {
                    out.push_str("@@");
                    continue;
                }
                let name = &rest[..end];
                let n = name
                    .parse::<usize>()
                    .context("invalid numeric sequence reference")?;
                if n < start {
                    match refs.get(name) {
                        Some(address) => out.push_str(address),
                        None => {
                            missing.insert(name.to_string());
                            out.push_str("@@");
                            out.push_str(name);
                        }
                    }
                } else {
                    out.push_str("@@");
                    out.push_str(name);
                }
                rest = &rest[end..];
            }
            out.push_str(rest);
            json!(out)
        }
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|v| resolve_before_into(v, refs, start, missing))
                .collect::<Result<_>>()?,
        ),
        Value::Object(values) => Value::Object(
            values
                .iter()
                .map(|(k, v)| Ok((k.clone(), resolve_before_into(v, refs, start, missing)?)))
                .collect::<Result<_>>()?,
        ),
        other => other.clone(),
    })
}

#[cfg(test)]
fn apply(root: &Path, args: &Value, scope: &mut crate::scope::WriteScope) -> Result<Value> {
    apply_as(root, crate::Access::Agent, args, scope)
}

/// Apply with the caller's Access and the default edit patience.
pub(crate) fn apply_as(
    root: &Path,
    access: crate::Access,
    args: &Value,
    scope: &mut crate::scope::WriteScope,
) -> Result<Value> {
    apply_with_patience(root, access, args, scope, crate::ops::EDIT_PATIENCE)
}

fn is_connection_batch_tool(tool: &str) -> bool {
    matches!(
        tool,
        "create_connection_card"
            | "move_placement"
            | "move_coordinate"
            | "reorder_coordinates"
            | "detach_coordinate"
    )
}

fn is_structural_item(tool: &str) -> bool {
    crate::tree_ops::is_structural(tool)
        || matches!(
            tool,
            "move_placement" | "move_coordinate" | "reorder_coordinates" | "detach_coordinate"
        )
}

fn is_identity_delete(tool: &str, args: &Value) -> bool {
    tool == "delete_card"
        && args.get("at").is_none_or(Value::is_null)
        && args.get("card_id").is_some_and(Value::is_string)
}

fn has_card_output(tool: &str, args: &Value) -> bool {
    if is_identity_delete(tool, args) {
        return false;
    }
    if is_connection_batch_tool(tool) {
        return matches!(
            tool,
            "create_connection_card" | "move_placement" | "move_coordinate"
        );
    }
    !crate::tree_ops::is_structural(tool)
        || matches!(
            tool,
            "insert_card" | "move_card" | "move_span" | "indent" | "outdent"
        )
}

pub(crate) fn apply_with_patience(
    root: &Path,
    access: crate::Access,
    args: &Value,
    scope: &mut crate::scope::WriteScope,
    edit_patience: Duration,
) -> Result<Value> {
    let restricted = args.get("restrict_allow").map(parse_restrict_allow).transpose()?;
    let preview = match args.get("preview") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        _ => bail!("preview must be a boolean"),
    };
    // A lean preview checks every item as a preview does and answers only the identities, addresses,
    // refusals and blocked items, so a large plan's scan stays inside the reply bound (#226).
    let lean = match args.get("lean") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        _ => bail!("lean must be a boolean"),
    };
    if lean && !preview {
        bail!("lean is a preview option; pass preview:true with lean:true");
    }
    let confirm = match args.get("confirm") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) => Some(value.clone()),
        _ => bail!("confirm must be a string"),
    };
    let sequence = args.get("preview_items").is_some();
    if sequence && !preview {
        bail!("preview_items requires preview:true");
    }
    if sequence && args.get("items").is_some() {
        bail!("cannot combine items and preview_items");
    }
    let items = args[if sequence { "preview_items" } else { "items" }]
        .as_array()
        .context("missing array argument `items` or `preview_items`")?;
    let max_items = if sequence { 1024 } else { 64 };
    if items.is_empty() || items.len() > max_items {
        bail!(
            "a {} requires 1 through {max_items} items",
            if sequence {
                "preview sequence"
            } else {
                "batch"
            }
        );
    }
    if items
        .iter()
        .any(|item| item.get("base").is_some() || item["arguments"].get("base").is_some())
    {
        bail!(
            "apply_batch items do not accept raw `base`. Use `base_fingerprint` or `base_receipt` for batch edits"
        );
    }
    let needs_confirm = items.iter().any(|item| {
        item["tool"]
            .as_str()
            .is_some_and(is_structural_item)
    });
    let track_moves = restricted.is_none()
        && (needs_confirm
            || items
                .iter()
                .any(|item| item["tool"] == "create_successor" && side_before(&item["arguments"])));
    let scoped_preview = preview
        && !track_moves
        && items.iter().all(|item| {
            matches!(
                item["tool"].as_str(),
                Some("edit_card" | "create_successor" | "create_connection_card")
            )
        });
    if restricted.is_none() && needs_confirm && sequence {
        bail!(
            "tree operations (move_card, insert_card, delete_card) go in `items`, at most 64 per batch, not in `preview_items`"
        );
    }
    let bytes: usize = items.iter().map(|i| authored_bytes(&i["arguments"])).sum();
    let max_bytes = if sequence {
        8 * 1024 * 1024
    } else {
        1024 * 1024
    };
    if bytes > max_bytes {
        bail!(
            "a {} is limited to {max_bytes} authored bytes; received {bytes}",
            if sequence {
                "preview sequence"
            } else {
                "batch"
            }
        );
    }
    for (index, item) in items.iter().enumerate() {
        let key = item["op_key"].as_str().context("missing item op_key")?;
        let parts: Vec<_> = key.split('/').collect();
        if parts.len() != 5
            || parts
                .iter()
                .any(|part| part.trim().is_empty() || part.chars().any(char::is_control))
            || parts[2].parse::<u64>().ok().filter(|n| *n > 0).is_none()
        {
            bail!(
                "op_key must have run/unit/positive-plan-revision/step/stable-item components; attempts are not key components"
            );
        }
        let name = item["client_ref"]
            .as_str()
            .context("missing item client_ref")?;
        if sequence && name != index.to_string() {
            bail!("preview sequence client_ref must be its zero-based item index");
        }
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            bail!(
                "client_ref must have 1 through 64 ASCII letters, digits, underscores or hyphens"
            );
        }
    }
    let _lock = crate::acquire_edit_lock_within(root, edit_patience, "apply_batch")?;
    let mut conn = crate::open_db(root)?;
    let mut tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    scope.bind(&tx)?;
    let archive_revision = crate::link_index::revision(&tx)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS applied_ops(op_key TEXT NOT NULL PRIMARY KEY, request_hash TEXT NOT NULL, result_json TEXT NOT NULL, committed_at TEXT NOT NULL)")?;
    let plan_hash = if restricted.is_none() && needs_confirm {
        Some(plan_hash(archive_revision, items)?)
    } else {
        None
    };
    // Keep the IDs available if a later item or the final projection fails.
    let mut touched_card_ids = Vec::new();
    let simulated = simulate(
        &mut tx,
        root,
        access,
        items,
        sequence,
        preview,
        lean,
        track_moves,
        needs_confirm,
        scope,
        restricted.as_ref(),
        scoped_preview.then_some(&mut touched_card_ids),
    );
    let preview_fks = if preview && !scoped_preview {
        crate::coord::verify_deferred_fks_in_preview(&tx)
    } else if !touched_card_ids.is_empty() {
        crate::coord::verify_deferred_fks_for_new_cards(&tx, &touched_card_ids)
    } else {
        Ok(())
    };
    match simulated {
        // R198: the outer transaction is rolled back before any response leaves this module, the
        // ordinary failure contract's error included.
        Err(error) => {
            tx.rollback()?;
            preview_fks?;
            Err(error)
        }
        Ok(simulated) if preview => {
            let plan = simulated.plan.clone();
            let mut value = if lean {
                simulated.lean(archive_revision)
            } else {
                simulated.value(archive_revision, true)
            };
            if let (Some(hash), Some(plan)) = (&plan_hash, plan) {
                value["plan_hash"] = json!(hash);
                value["plan"] = plan;
            }
            tx.rollback()?;
            preview_fks?;
            Ok(value)
        }
        Ok(mut simulated) => {
            let plan = simulated.plan.take();
            // D2: a tree-operation batch commits only under the hash of the plan its client saw. A
            // pure replay of a committed batch writes nothing, so its old hash still answers.
            if let Some(hash) = &plan_hash
                && !simulated.replayed_all
                && confirm.as_deref() != Some(hash.as_str())
            {
                let fk_check = crate::coord::verify_deferred_fks_in_preview(&tx);
                tx.rollback()?;
                fk_check?;
                if confirm.is_none() {
                    return Ok(json!({
                        "applied": false,
                        "confirm": hash,
                        "plan": plan,
                        "next": "nothing changed yet; call again with the same items and confirm = this plan hash",
                    }));
                }
                bail!(
                    "plan_changed: the archive or the items changed since this plan was made; preview the batch again"
                );
            }
            let made = std::mem::take(&mut simulated.made);
            let mut value = simulated.value(archive_revision, false);
            tx.commit()?;
            // The Cards a committed batch made are this connection's from now on (D6).
            scope.record(made);
            if let Some(plan) = plan.filter(|_| needs_confirm) {
                value["applied"] = json!(true);
                value["plan"] = plan;
            }
            Ok(value)
        }
    }
}

fn parse_restrict_allow(value: &Value) -> Result<crate::scope::RestrictedEdit> {
    let ids = value.as_array().context("restrict_allow must be an array of Card IDs")?;
    let mut restricted = crate::scope::RestrictedEdit::empty();
    for id in ids {
        let id = id.as_str()
            .filter(|id| crate::coord::is_uuid(id))
            .context("restrict_allow entries must be canonical Card UUID strings")?;
        if !restricted.insert(id.to_string()) {
            bail!("restrict_allow contains duplicate Card ID `{id}`");
        }
    }
    Ok(restricted)
}

fn has_receipt(conn: &rusqlite::Connection, op_key: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM applied_ops WHERE op_key=?1)",
        [op_key],
        |r| r.get(0),
    )?)
}

/// The hash a tree-operation batch is confirmed with: the archive revision it was planned on and its
/// canonical items (D2, #231).
fn plan_hash(archive_revision: u64, items: &[Value]) -> Result<String> {
    let canonical = items
        .iter()
        .map(|item| {
            let tool = item["tool"].as_str().context("missing item tool")?;
            Ok(json!({
                "op_key": item["op_key"],
                "client_ref": item["client_ref"],
                "request": request(tool, &item["arguments"])?,
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(hash(&json!({"archive_revision": archive_revision, "items": canonical})))
}

fn side_before(arguments: &Value) -> bool {
    arguments["before"]
        .as_str()
        .is_some_and(|before| !before.is_empty())
}

struct Receipt {
    request_hash: String,
    result: Value,
}

fn load_receipt(conn: &rusqlite::Connection, op_key: &str) -> Result<Option<Receipt>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT request_hash, result_json FROM applied_ops WHERE op_key=?1",
            [op_key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    row.map(|(request_hash, result)| {
        Ok(Receipt {
            request_hash,
            result: serde_json::from_str(&result).context("invalid stored operation result")?,
        })
    })
    .transpose()
}

fn receipt_address(conn: &rusqlite::Connection, result: &Value) -> Result<Option<String>> {
    match result["card_id"].as_str() {
        Some(card_id) => crate::coord::address_of_card_id(conn, card_id),
        None => Ok(None),
    }
}

fn replay_scope_args(
    conn: &rusqlite::Connection,
    tool: &str,
    raw: &Value,
    result: &Value,
    refs: &BTreeMap<String, String>,
) -> Result<Option<Value>> {
    let mut arguments = raw.clone();
    if tool == "create_successor" {
        // An execution address can now belong to a different Card. Without a live parent
        // identity there is no basis for recovering a grant. Open scopes need no such grant.
        let Some(parent_id) = result["parent_card_id"].as_str() else {
            return Ok(None);
        };
        let Some(parent) = crate::coord::address_of_card_id(conn, parent_id)? else {
            return Ok(None);
        };
        arguments["at"] = json!(parent);
    }
    Ok(resolve(&arguments, refs, 0).checked().ok())
}

struct CoordEffect {
    deleted: BTreeSet<String>,
    filing_moves: BTreeMap<String, String>,
    displaced_card_id: Option<String>,
}

/// One item's result. A successful preview publishes this only after releasing its savepoint.
struct ItemOutcome {
    result: Value,
    wrote: bool,
    tree: Option<crate::tree_ops::Applied>,
    coord: Option<CoordEffect>,
}

struct Draft {
    op_key: String,
    fingerprint: String,
}

/// Advance an expectation only if the Card still matched it before the batch's own rewrite.
fn verified_drafts<'a>(
    conn: &rusqlite::Connection,
    drafts: &'a BTreeMap<CardId, Draft>,
) -> Result<BTreeMap<&'a str, &'a Draft>> {
    let mut verified = BTreeMap::new();
    for (card_id, draft) in drafts {
        if let Some(address) = crate::coord::address_of_card_id(conn, card_id)?
            && fingerprint(conn, &address)? == draft.fingerprint
        {
            verified.insert(card_id.as_str(), draft);
        }
    }
    Ok(verified)
}

/// The facts one batch or preview gathered inside its transaction.
struct Simulated {
    results: Vec<Value>,
    refusals: Vec<Value>,
    blocked: Vec<Value>,
    cards: Vec<Value>,
    paragraphs: Vec<Value>,
    /// The live Cards created or recovered by operations permitted by the current scope.
    made: BTreeSet<CardId>,
    /// A tree-operation batch's composed plan, in start-state addresses.
    plan: Option<Value>,
    /// Every item replayed its receipt, so the request writes nothing.
    replayed_all: bool,
}

impl Simulated {
    /// The reply shape: a real batch answers only its results, and a preview states whether it
    /// checked the whole plan, every ordered Lock refusal and every blocked item identity.
    /// The lean preview reply: the preview's fields with each result cut to its identity and address,
    /// and no Card or paragraph projections.
    fn lean(mut self, archive_revision: u64) -> Value {
        self.results = self
            .results
            .into_iter()
            .map(|r| json!({"index":r["index"],"op_key":r["op_key"],"client_ref":r["client_ref"],"replayed":r["replayed"],"result":{"address":r["result"]["address"]}}))
            .collect();
        let mut value = self.value(archive_revision, true);
        value["lean"] = json!(true);
        value
    }

    fn value(mut self, archive_revision: u64, preview: bool) -> Value {
        if !preview {
            return json!({"results":self.results});
        }
        // Fresh preview identities are rolled back and differ on each simulation.
        for item in &mut self.results {
            if item["replayed"] == false
                && let Some(result) = item["result"].as_object_mut()
            {
                result.remove("card_id");
                result.remove("client_binding");
            }
        }
        let scan = json!({
            "items": self.results.len() + self.refusals.len() + self.blocked.len(),
            "checked": self.results.len(),
            "refused": self.refusals.len(),
            "blocked": self.blocked.len(),
        });
        let complete = self.refusals.is_empty() && self.blocked.is_empty();
        json!({
            "results": self.results,
            "preview": true,
            "applied": false,
            "complete": complete,
            "archive_revision": archive_revision,
            "scan": scan,
            "refusals": self.refusals,
            "blocked": self.blocked,
            "cards": self.cards,
            "paragraphs": self.paragraphs,
        })
    }
}

/// Run the ordinary receipt and writer path over every item. Only a preview keeps going after a
/// Lock refusal, and only a preview simulates an item inside its own savepoint (R190).
fn simulate(
    tx: &mut rusqlite::Transaction<'_>,
    root: &Path,
    access: crate::Access,
    items: &[Value],
    sequence: bool,
    preview: bool,
    lean: bool,
    track_moves: bool,
    needs_confirm: bool,
    scope: &mut crate::scope::WriteScope,
    restricted: Option<&crate::scope::RestrictedEdit>,
    mut touched_card_ids: Option<&mut Vec<String>>,
) -> Result<Simulated> {
    let mut follow = track_moves.then(|| Follow::start(tx, items)).transpose()?;
    let mut changes = crate::link_index::Changes::default();
    // Preview savepoints can roll back Card writes, but the edit lock holds throughout the batch.
    let mut artifact_cache = BTreeMap::new();
    let mut gate_cache = crate::gate::GateCache::default();
    let mut gone = BTreeSet::new();
    let (mut replayed, mut written) = (0usize, 0usize);
    let mut made = BTreeSet::new();
    let mut refs = BTreeMap::new();
    let mut ref_ids = BTreeMap::new();
    // Historical addresses are used only to match legacy receipts and earlier-chunk hashes.
    let mut historical_refs = BTreeMap::new();
    let mut verified_history = BTreeMap::new();
    let mut failed: BTreeMap<String, Value> = BTreeMap::new();
    let mut changed = BTreeSet::new();
    let mut card_written = false;
    let mut drafts = BTreeMap::new();
    let mut results = Vec::new();
    let mut refusals = Vec::new();
    let mut blocked = Vec::new();
    let mut chunk_start = 0usize;
    let mut chunk_bytes = 0usize;
    let mut sequence_bytes = 0usize;
    for (index, item) in items.iter().enumerate() {
        let op_key = item["op_key"].as_str().context("missing item op_key")?;
        let client_ref = item["client_ref"]
            .as_str()
            .context("missing item client_ref")?;
        if historical_refs.contains_key(client_ref) || failed.contains_key(client_ref) {
            bail!("duplicate client_ref `{client_ref}`");
        }
        let tool = item["tool"].as_str().context("missing item tool")?;
        let raw = &item["arguments"];
        let tree_dispatch =
            crate::tree_ops::is_structural(tool) && !is_identity_delete(tool, raw);
        let shifting = tool == "create_successor" && side_before(raw);
        let prior = load_receipt(tx, op_key)?;
        let legacy = prior
            .as_ref()
            .is_some_and(|receipt| receipt.result["identity_hash"] != true);
        let addresses = if legacy { &historical_refs } else { &refs };
        let normalized = if sequence {
            let mut normalized = resolve_before(raw, addresses, chunk_start)?;
            if index - chunk_start >= 64
                || chunk_bytes + authored_bytes(&normalized.value) > 1024 * 1024
            {
                chunk_start = index;
                chunk_bytes = 0;
                normalized = resolve_before(raw, addresses, chunk_start)?;
            }
            let bytes = authored_bytes(&normalized.value);
            if bytes > 1024 * 1024 {
                bail!("resolved sequence item {index} exceeds 1048576 authored bytes");
            }
            chunk_bytes += bytes;
            sequence_bytes += bytes;
            if sequence_bytes > 8 * 1024 * 1024 {
                bail!("resolved preview sequence exceeds 8388608 authored bytes");
            }
            normalized
        } else {
            Resolved {
                value: raw.clone(),
                missing: BTreeSet::new(),
            }
        };
        let mut missing = normalized.missing;
        let arguments = if prior.is_none() {
            // Translate the original literals first. An earlier-chunk @@ reference is already live
            // when substituted and must not be interpreted as a start-state literal.
            let translated = match &follow {
                Some(follow) => follow.translate(tool, raw)?,
                None => raw.clone(),
            };
            let translated = if sequence {
                resolve_before(&translated, &refs, chunk_start)?.value
            } else {
                translated
            };
            let resolved = resolve(&translated, &refs, chunk_start);
            missing.extend(resolved.missing);
            resolved.value
        } else {
            Value::Null
        };
        if prior.is_none()
            && let Some(name) = missing.iter().find(|name| gone.contains(*name))
        {
            bail!(
                "card_deleted_in_batch: `@@{name}` names a Card an earlier item of this batch deleted"
            );
        }
        let identity = json!({"index":index,"op_key":op_key,"client_ref":client_ref});
        if !missing.is_empty() {
            if preview {
                let mut blocked_by = Vec::new();
                let mut unbound = Vec::new();
                for name in &missing {
                    match failed.get(name) {
                        Some(identity) => blocked_by.push(identity.clone()),
                        None => unbound.push(name.clone()),
                    }
                }
                // A reference an item that was refused or blocked would have bound is blocked, not
                // an ordinary error; any other unbound reference keeps the existing contract.
                if unbound.is_empty() {
                    blocked.push(json!({
                        "index":index,
                        "op_key":op_key,
                        "client_ref":client_ref,
                        "reason":"blocked_by_refusal",
                        "blocked_by":blocked_by,
                    }));
                    failed.insert(client_ref.to_string(), identity);
                    continue;
                }
            }
            bail!(
                "unresolved earlier client reference `@@{}`",
                missing.into_iter().next().expect("a missing reference")
            );
        }
        let replay = prior.is_some();
        let run = |conn: &rusqlite::Connection, changes: &mut crate::link_index::Changes| {
            if !replay && let Some(restricted) = restricted {
                restricted.check(conn, scope, tool, &arguments)?;
            }
            let canonical = request(tool, &normalized.value)?;
            let request_hash = if legacy && needs_confirm {
                // The old structural format recorded only the canonical request.
                hash(&json!({"request":canonical}))
            } else {
                let bindings = if legacy { &historical_refs } else { &ref_ids };
                let resolved = resolve(&canonical, bindings, chunk_start).checked()?;
                hash(&json!({"request":canonical,"resolved":resolved}))
            };
            if let Some(prior) = prior {
                let matches = prior.request_hash == request_hash
                    || (sequence && !legacy && {
                        // The thin client committed preceding chunks using their execution addresses.
                        // Recover those bytes only from receipts that still prove a live identity.
                        let old = resolve_before(raw, &verified_history, chunk_start)?.checked()?;
                        let old = request(tool, &old)?;
                        let resolved = resolve(&old, &ref_ids, chunk_start).checked()?;
                        prior.request_hash == hash(&json!({"request":old,"resolved":resolved}))
                    });
                if !matches
                    || prior.result["client_binding"]["ref"]
                        .as_str()
                        .is_some_and(|name| name != client_ref)
                {
                    bail!("operation key conflict: `{op_key}`");
                }
                return Ok(ItemOutcome {
                    result: prior.result,
                    wrote: false,
                    tree: None,
                    coord: None,
                });
            }
            let verified = if tree_dispatch || shifting {
                verified_drafts(conn, &drafts)?
            } else {
                BTreeMap::new()
            };
            apply_item(
                conn,
                root,
                access,
                tool,
                arguments,
                op_key,
                client_ref,
                &request_hash,
                scope,
                &made,
                changes,
                tree_dispatch,
                track_moves,
                verified,
                preview,
                &mut artifact_cache,
                &mut gate_cache,
            )
        };
        let outcome = if preview {
            let savepoint = tx.savepoint()?;
            let mut item_changes = crate::link_index::Changes::preview_item();
            match run(&savepoint, &mut item_changes) {
                Ok(outcome) => {
                    savepoint.commit()?;
                    changes.merge(item_changes);
                    Ok(outcome)
                }
                Err(error) => {
                    savepoint.finish()?;
                    Err(error)
                }
            }
        } else {
            run(tx, &mut changes)
        };
        match outcome {
            Ok(ItemOutcome {
                mut result,
                wrote,
                tree,
                coord,
            }) => {
                let address = result["address"]
                    .as_str()
                    .context("stored operation result missing address")?;
                if wrote {
                    if tree_dispatch
                        || shifting
                        || is_connection_batch_tool(tool)
                        || is_identity_delete(tool, raw)
                    {
                        // A structural write can refile Cards or rewrite a Term table in any book.
                        gate_cache.clear();
                    } else {
                        gate_cache.invalidate_anchor(tool, address);
                    }
                }
                let card_id = result["card_id"].as_str();
                let created = tool.starts_with("create") || tool == "insert_card";
                if replay {
                    replayed += 1;
                } else {
                    written += 1;
                }
                card_written |= wrote;
                if wrote && !track_moves && !is_connection_batch_tool(tool) {
                    changed.insert(address.to_string());
                }
                if !replay
                    && tool == "create_connection_card"
                    && let Some(touched) = touched_card_ids.as_deref_mut()
                {
                    if let Some(card_id) = card_id {
                        touched.push(card_id.to_string());
                    }
                    if let Some(displaced) = coord.as_ref().and_then(|c| c.displaced_card_id.as_ref()) {
                        touched.push(displaced.clone());
                    }
                }
                if let Some(follow) = follow.as_mut() {
                    if let Some(applied) = tree {
                        for (source, target) in &applied.breaks {
                            follow.breaks.insert((
                                follow.start_address(source),
                                follow.start_address(target),
                            ));
                        }
                        follow.rewritten += applied.rewritten;
                        follow.removed(&applied.deleted);
                        follow.renamed(&applied.mapping);
                        refs.retain(|name, bound| {
                            if applied.deleted.contains(bound.as_str()) {
                                gone.insert(name.clone());
                                verified_history.remove(name);
                                if let Some(card_id) = ref_ids.get(name) {
                                    made.remove(card_id);
                                }
                                return false;
                            }
                            if let Some(new) = applied.mapping.get(bound.as_str()) {
                                *bound = new.clone();
                            }
                            true
                        });
                    } else if let Some(coord) = coord {
                        if !coord.deleted.is_empty() {
                            follow.removed(&coord.deleted);
                        }
                        if !coord.filing_moves.is_empty() {
                            follow.renamed(&coord.filing_moves);
                        }
                        if !coord.deleted.is_empty() || !coord.filing_moves.is_empty() {
                            refs.retain(|name, bound| {
                                if coord.deleted.contains(bound.as_str()) {
                                    gone.insert(name.clone());
                                    verified_history.remove(name);
                                    if let Some(card_id) = ref_ids.get(name) {
                                        made.remove(card_id);
                                    }
                                    return false;
                                }
                                if let Some(new) = coord.filing_moves.get(bound.as_str()) {
                                    *bound = new.clone();
                                }
                                true
                            });
                        }
                    } else if !replay && shifting {
                        let mapping = serde_json::from_value(result["moved"].clone())
                            .context("invalid Side-before filing mapping")?;
                        follow.renamed(&mapping);
                        follow.rewritten +=
                            result["rewritten_links"].as_u64().unwrap_or_default() as usize;
                        for bound in refs.values_mut() {
                            if let Some(new) = mapping.get(bound.as_str()) {
                                *bound = new.clone();
                            }
                        }
                    }
                    if !replay && created {
                        follow.created.insert(address.to_string());
                    }
                }
                // A later operation's receipt carries proof of the rewrites it made to earlier
                // outputs. Replay uses that evidence without accepting an unrelated current body.
                if let Some(rewrites) = result["draft_rewrites"].as_object() {
                    for (card_id, rewrite) in rewrites {
                        if let Some(draft) = drafts.get_mut(card_id)
                            && rewrite["op_key"] == draft.op_key.as_str()
                            && rewrite["before"] == draft.fingerprint.as_str()
                        {
                            draft.fingerprint = rewrite["after"]
                                .as_str()
                                .context("missing receipt rewrite fingerprint")?
                                .to_string();
                        }
                    }
                }
                historical_refs.insert(client_ref.to_string(), address.to_string());
                if has_card_output(tool, raw) {
                    if let Some(card_id) = card_id {
                        let binding = &result["client_binding"];
                        if binding["ref"] != client_ref
                            || binding["card_id"] != card_id
                            || binding["address_at_execution"] != address
                        {
                            bail!("invalid Card identity in receipt `{op_key}`");
                        }
                        // A successful preview item has already released its savepoint here.
                        if !replay
                            && tool == "create_successor"
                            && let Some(touched) = touched_card_ids.as_deref_mut()
                        {
                            touched.push(card_id.to_string());
                        }
                        // Preserve the identity token for an exact replay even if its Card is retired.
                        // Only a live lookup can make it available to a new item or a write scope.
                        ref_ids.insert(client_ref.to_string(), card_id.to_string());
                        if let Some(live) = receipt_address(tx, &result)? {
                            // Replay can resolve references for other items. Growing the Card still
                            // requires this connection to have scope for the original create.
                            if restricted.is_none()
                                && created
                                && (!replay
                                    || replay_scope_args(tx, tool, raw, &result, &refs)?
                                        .is_some_and(|arguments| {
                                            scope.check(tx, tool, &arguments, &made).is_ok()
                                        }))
                            {
                                made.insert(card_id.to_string());
                            }
                            refs.insert(client_ref.to_string(), live);
                            verified_history.insert(client_ref.to_string(), address.to_string());
                        } else {
                            gone.insert(client_ref.to_string());
                        }
                        if (preview || track_moves)
                            && let Some(expected) = result["after_fingerprint"].as_str()
                        {
                            drafts.insert(
                                card_id.to_string(),
                                Draft {
                                    op_key: op_key.to_string(),
                                    fingerprint: expected.to_string(),
                                },
                            );
                        }
                    }
                } else if is_identity_delete(tool, raw) {
                    gone.insert(client_ref.to_string());
                }
                let fields = result
                    .as_object_mut()
                    .context("invalid stored operation result")?;
                fields.remove("identity_hash");
                fields.remove("draft_rewrites");
                fields.remove("parent_card_id");
                results.push(json!({
                    "index":index, "op_key":op_key, "client_ref":client_ref,
                    "result":result, "replayed":replay,
                }));
            }
            Err(error) => {
                // R0179/R0180: a preview treats a blocking Card check like the Lock refusal it
                // already collects. The item keeps its typed refusal and identity, an independent
                // later item still simulates, and a dependent reference is blocked instead of
                // evaluated with made-up target data. A real batch stays fail-fast and names its
                // first blocking item (R0175/R0178).
                match error.downcast_ref::<crate::gate::Refusal>() {
                    Some(refusal) if preview => {
                        refusals.push(
                            json!({"index":index,"op_key":op_key,"client_ref":client_ref,"refusal":refusal.value()}),
                        );
                        failed.insert(client_ref.to_string(), identity);
                    }
                    Some(refusal) => {
                        return Err(anyhow::Error::new(
                            refusal.clone().in_batch(index, tool, op_key),
                        ));
                    }
                    // #226: a preview collects a Topic another agent Topic already names like the other
                    // destination refusals, so a client can probe a creation; a real batch fails fast on it.
                    None if preview
                        && error.downcast_ref::<crate::scope::TopicExists>().is_some() =>
                    {
                        let refusal = error
                            .downcast_ref::<crate::scope::TopicExists>()
                            .expect("a Topic title refusal");
                        refusals.push(
                            json!({"index":index,"op_key":op_key,"client_ref":client_ref,"refusal":refusal.value()}),
                        );
                        failed.insert(client_ref.to_string(), identity);
                    }
                    None if error.downcast_ref::<crate::scope::Refusal>().is_some() => {
                        let refusal = error
                            .downcast_ref::<crate::scope::Refusal>()
                            .expect("a scope refusal");
                        // D5: a preview collects a scope refusal like a Lock refusal; a real batch
                        // stops on it, names the item, and rolls back.
                        if !preview {
                            return Err(anyhow::Error::new(
                                refusal.clone().in_batch(index, tool, op_key),
                            ));
                        }
                        refusals.push(
                            json!({"index":index,"op_key":op_key,"client_ref":client_ref,"refusal":refusal.value()}),
                        );
                        failed.insert(client_ref.to_string(), identity);
                    }
                    None => match error.downcast_ref::<crate::tree_lock::Refusal>() {
                        // R195: record the refusal with its item identity and keep the plan going.
                        Some(refusal) if preview => {
                            refusals.push(
                                json!({"index":index,"op_key":op_key,"client_ref":client_ref,"refusal":refusal.value()}),
                            );
                            failed.insert(client_ref.to_string(), identity);
                        }
                        // R197: every non-Lock, non-Card-check failure keeps its current fail-fast
                        // contract.
                        _ => return Err(error),
                    },
                }
            }
        }
    }
    if restricted.is_none() && needs_confirm && replayed > 0 && written > 0 {
        bail!(
            "a tree-operation batch replays completely or not at all: {replayed} item(s) replayed and {written} item(s) are new; send the original batch, or new operation keys"
        );
    }
    if let Some(follow) = &follow
        && follow.size() > MAX_TREE_CHANGES
    {
        bail!(
            "a batch may rename or delete at most {MAX_TREE_CHANGES} Cards; this one changes {}; split it into several batches",
            follow.size()
        );
    }
    for address in changed {
        changes.resync(tx, &address)?;
    }
    if card_written {
        changes.finish(tx)?;
        if !preview {
            let commit_revision = crate::link_index::revision(tx)?;
            for row in &mut results {
                if row["replayed"] == false && row["result"].get("archive_revision").is_some() {
                    let op_key = row["op_key"].as_str().context("missing operation key")?;
                    // The stored receipt includes private replay fields stripped from the reply.
                    let mut receipt = load_receipt(tx, op_key)?.context("missing operation receipt")?;
                    receipt.result["archive_revision"] = json!(commit_revision);
                    tx.execute(
                        "UPDATE applied_ops SET result_json = ?1 WHERE op_key = ?2",
                        rusqlite::params![receipt.result.to_string(), op_key],
                    )?;
                    row["result"]["archive_revision"] = json!(commit_revision);
                }
            }
        }
    }

    let mut cards = Vec::new();
    let mut paragraphs = Vec::new();
    let mut previewed = BTreeMap::new();
    if preview {
        for (card_id, draft) in drafts {
            let Some(address) = crate::coord::address_of_card_id(tx, &card_id)? else {
                if !needs_confirm {
                    bail!("draft receipt `{}` identifies a retired Card", draft.op_key);
                }
                continue;
            };
            let card = crate::load_card(tx, &address)?;
            let observed = fingerprint_card(&card)?;
            if observed != draft.fingerprint {
                return Err(Conflict {
                    address,
                    reason: "current output differs from the final draft receipt".to_string(),
                    observed_body: crate::parse_card_text(&card.text)?.body.to_string(),
                    observed_fingerprint: observed,
                }
                .into());
            }
            if !lean {
                previewed.insert(address, card);
            }
        }
    }
    if preview && !lean {
        for receipt in &results {
            let result = &receipt["result"];
            if let Some(text) = result["owned_paragraph"]["text"].as_str()
                && let Some(address) = receipt_address(tx, result)?
            {
                let links = crate::model::read_links(text, str::to_string);
                let kinds: BTreeSet<_> = links
                    .iter()
                    .filter(|link| link.kind.names_a_relation())
                    .map(|link| link.target.clone())
                    .collect();
                let targets: BTreeSet<_> = links.iter().map(|link| link.target.clone()).collect();
                paragraphs
                    .push(json!({"address":address,"body":text,"links":targets,"kinds":kinds}));
            }
        }
        let rows = previewed
            .values()
            .map(|card| card.row_id)
            .collect::<Vec<_>>();
        let lock = crate::tree_lock::LockView::read(tx, Some(&rows))?;
        for card in previewed.values() {
            let mut entry = crate::read::text_facts(
                tx,
                card,
                &lock,
                crate::read::TermLinks::Raw,
            )?;
            if card.card_type == crate::CardType::Term
                && let Some(quotes) = crate::archive::read_verified_quotes(tx, card.row_id)?
            {
                entry["verified_quotes"] = quotes;
            }
            cards.push(entry);
        }
    }
    Ok(Simulated {
        results,
        refusals,
        blocked,
        cards,
        paragraphs,
        made,
        plan: follow.as_ref().map(Follow::plan),
        replayed_all: written == 0,
    })
}

/// Apply one new item and store its receipt in the same transaction.
fn apply_item(
    conn: &rusqlite::Connection,
    root: &Path,
    access: crate::Access,
    tool: &str,
    mut arguments: Value,
    op_key: &str,
    client_ref: &str,
    request_hash: &str,
    scope: &crate::scope::WriteScope,
    made: &BTreeSet<CardId>,
    changes: &mut crate::link_index::Changes,
    tree_dispatch: bool,
    track_moves: bool,
    verified: BTreeMap<&str, &Draft>,
    preview: bool,
    artifact_cache: &mut BTreeMap<String, crate::artifact::ArtifactStatus>,
    gate_cache: &mut crate::gate::GateCache,
) -> Result<ItemOutcome> {
    let _rewrites = scope.rewrite_guard(tool);
    scope.check(conn, tool, &arguments, made)?;
    let parent_card_id = if tool == "create_successor" {
        let at = crate::ops::string_arg(&arguments, "at")?;
        Some(crate::coord::card_id_of(conn, &at)?)
    } else {
        None
    };
    let card_output = has_card_output(tool, &arguments);
    let (mut result, wrote, tree, coord, coord_live_sources) = if tree_dispatch {
        let applied = crate::tree_ops::apply_tx(root, conn, access, tool, &arguments, changes)?;
        if let Some(address) = &applied.created {
            crate::ops::verify_inserted_card_artifacts(conn, address, Some(artifact_cache))?;
        }
        let mut result = json!({
            "address": applied.address,
            "moved": applied.mapping,
            "deleted": applied.deleted,
            "link_macros_rewritten": applied.rewritten,
            "plan": applied.lines,
        });
        applied.accepted.attach(&mut result);
        (result, applied.changed, Some(applied), None, Vec::new())
    } else if is_identity_delete(tool, &arguments) {
        let (result, deleted, mapping, changed_live_sources) =
            crate::ops::delete_identity_tx_into(
                conn,
                access,
                &arguments,
                changes,
                &mut |_, _, _| Ok(None),
                None,
            )?;
        (
            result,
            true,
            None,
            Some(CoordEffect {
                deleted,
                filing_moves: mapping,
                displaced_card_id: None,
            }),
            changed_live_sources,
        )
    } else if is_connection_batch_tool(tool) {
        let batch =
            crate::connection::apply_batch_tx(conn, access, tool, &arguments, changes, artifact_cache)?;
        let mut result = batch.value;
        if result.get("address").and_then(Value::as_str).is_none() {
            result["address"] = json!(batch.address);
        }
        (
            result,
            batch.changed,
            None,
            Some(CoordEffect {
                deleted: BTreeSet::new(),
                filing_moves: batch.filing_moves,
                displaced_card_id: batch.displaced_card_id,
            }),
            batch.changed_live_sources,
        )
    } else {
        let before = if tool == "edit_card" {
            let at = arguments["at"].as_str().context("missing edit at")?;
            let card = crate::load_card(conn, at)?;
            access.ensure_writable(card.workspace)?;
            let before = fingerprint_card(&card)?;
            guard_edit(conn, &arguments, &card, &before)?;
            let fields = arguments
                .as_object_mut()
                .context("edit arguments must be an object")?;
            if let Some(expected) = fields.remove("card_id") {
                let expected = expected.as_str().context("card_id must be a string")?;
                if crate::coord::card_id_of_row(conn, card.row_id)? != expected {
                    return Err(Conflict {
                        address: card.address,
                        reason: "edit target card_id mismatch".to_string(),
                        observed_body: crate::parse_card_text(&card.text)?.body.to_string(),
                        observed_fingerprint: before,
                    }
                    .into());
                }
            }
            if let Some(heads) = fields.remove("auto_term_heads") {
                guard_auto_term_heads(conn, &heads)?;
            }
            Some(before)
        } else {
            None
        };
        let (mut result, wrote) = if tool == "edit_card"
            && arguments.get("owned_paragraph").is_some()
        {
            owned_paragraph(
                conn,
                access,
                &arguments,
                before.as_deref().expect("edit base"),
                changes,
                artifact_cache,
                gate_cache,
            )?
        } else {
            if tool == "edit_card" {
                let fields = arguments
                    .as_object_mut()
                    .context("edit arguments must be an object")?;
                fields.remove("base_fingerprint");
                fields.remove("base_receipt");
            }
            let mut write = || crate::ops::write_card_as_into_cached(
                conn, access, tool, &arguments, Some(&mut *changes), Some(&mut *artifact_cache),
            );
            if tool == "create_successor" && side_before(&arguments) {
                write()?
            } else {
                gate_cache.with_writer(write)?
            }
        };
        if wrote && track_moves && result.get("moved").is_none() {
            let at = result["address"]
                .as_str()
                .context("write result missing address")?;
            changes.resync(conn, at)?;
        }
        result["before_fingerprint"] = json!(before);
        (result, wrote, None, None, Vec::new())
    };

    if let Some(parent_card_id) = parent_card_id {
        result["parent_card_id"] = json!(parent_card_id);
    }
    if card_output {
        let address = result["address"]
            .as_str()
            .context("write result missing address")?;
        let card = crate::load_card(conn, address)?;
        let card_id = crate::coord::card_id_of_row(conn, card.row_id)?;
        result["client_binding"] = json!({
            "ref": client_ref,
            "card_id": card_id,
            "address_at_execution": address,
        });
        result["card_id"] = json!(card_id);
        result["after_fingerprint"] = json!(fingerprint_card(&card)?);
    }
    let mut rewrites = serde_json::Map::new();
    let mut record_rewrite = |card_id: &str, draft: &Draft, at: &str| -> Result<()> {
        let after = fingerprint(conn, at)?;
        if after != draft.fingerprint {
            rewrites.insert(
                card_id.to_string(),
                json!({
                    "op_key": draft.op_key,
                    "before": draft.fingerprint,
                    "after": after,
                }),
            );
        }
        Ok(())
    };
    if let Some(applied) = &tree {
        // Tree writers collect and resync their surviving sources in the same transaction.
        for (card_id, at) in &applied.changed_live_sources {
            if let Some(draft) = verified.get(card_id.as_str()) {
                record_rewrite(card_id, draft, at)?;
            }
        }
    } else if !coord_live_sources.is_empty() {
        for (card_id, at) in &coord_live_sources {
            if let Some(draft) = verified.get(card_id.as_str()) {
                record_rewrite(card_id, draft, at)?;
            }
        }
    } else {
        for (card_id, draft) in verified {
            if let Some(at) = crate::coord::address_of_card_id(conn, card_id)? {
                record_rewrite(card_id, draft, &at)?;
            }
        }
    }
    if !rewrites.is_empty() {
        result["draft_rewrites"] = Value::Object(rewrites);
    }
    if !preview && wrote && (tree.is_some() || coord.is_some() || result.get("moved").is_some()) {
        // The batch fills this from the finalized transaction revision.
        result["archive_revision"] = Value::Null;
    }
    result["identity_hash"] = json!(true);
    conn.execute(
        "INSERT INTO applied_ops(op_key,request_hash,result_json,committed_at)
         VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        rusqlite::params![op_key, request_hash, result.to_string()],
    )?;
    Ok(ItemOutcome {
        result,
        wrote,
        tree,
        coord,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_items_reject_raw_base_before_opening_the_archive() {
        let temp = tempfile::tempdir().expect("tempdir");
        let item = json!({
            "tool": "edit_card",
            "op_key": "base/unit/1/edit/card",
            "client_ref": "0",
            "arguments": { "at": "0/1", "body": "Replacement", "base": "Stored text" },
        });
        let mut guarded_item = item.clone();
        guarded_item["arguments"]["base"] = Value::Null;
        guarded_item["arguments"]["base_fingerprint"] = json!("0".repeat(64));
        let mut top_level_base = item.clone();
        top_level_base["arguments"].as_object_mut().unwrap().remove("base");
        top_level_base["base"] = json!("Stored text");

        for args in [
            json!({ "items": [item.clone()] }),
            json!({ "preview": true, "preview_items": [guarded_item] }),
            json!({ "items": [top_level_base] }),
        ] {
            let error = apply(temp.path(), &args, &mut Default::default()).unwrap_err();
            assert!(error.to_string().contains("do not accept raw `base`"), "{error:#}");
        }
        assert!(!crate::db_path(temp.path()).exists());
    }

    /// S07-AC06/R0245: the service's receipt projection adds a nonempty Term name in one explicit
    /// field, and a Card without one keeps exactly its old projection. Both hex values are the
    /// same fixture the digest guard pins, so the two implementations are checked against one
    /// contract rather than against each other.
    #[test]
    fn the_receipt_projection_adds_a_nonempty_term_name_only() {
        let temp = tempfile::tempdir().expect("tempdir");
        crate::initialize_database(temp.path()).expect("initialize");
        let mut conn = crate::open_db(temp.path()).expect("open");
        let (root, _) = crate::create_topic(&mut conn, crate::Workspace::Agent, "# Terms\n\n")
            .expect("topic");
        let first = format!("{}/1", crate::tree_id(&root));
        crate::insert_card_with_term(
            &mut conn,
            &first,
            false,
            crate::Workspace::Agent,
            crate::CardType::Term,
            None,
            Some("均衡"),
            "# 均衡\n\n定义：",
        )
        .expect("term card");
        assert_eq!(
            fingerprint(&conn, &first).expect("fingerprint"),
            "35aaae5adf8cfe486781b0c8ddc8728f701119292b4ba93cbc1083ec8969b423"
        );
        conn.execute("UPDATE cards SET term_name = NULL WHERE location = ?1", [&first])
            .expect("clear the name");
        assert_eq!(
            fingerprint(&conn, &first).expect("fingerprint"),
            "2caa06f0e57fa7874839259b3bfa5f8d05e60c75c6266198a57869ad03726cee"
        );
    }

    /// S33 (#182): a Side placement is one identified batch item. The first call takes the named
    /// sibling's label and shifts it one on; the same operation key replays the stored receipt, so a
    /// lost reply never shifts the list a second time.
    #[test]
    fn a_side_placement_batch_item_replays_under_its_operation_key_without_moving_again() {
        let temp = tempfile::tempdir().expect("tempdir");
        crate::initialize_database(temp.path()).expect("initialize");
        let root = temp.path();
        {
            let mut conn = crate::open_db(root).expect("open");
            let (topic, _) = crate::create_topic(&mut conn, crate::Workspace::Agent, "# 书\n")
                .expect("topic");
            let parent = format!("{}/1", crate::tree_id(&topic));
            for (at, text) in [
                (parent.clone(), "# 列表\n\n第一行。\n"),
                (format!("{parent}|a"), "# 甲\n\n第一张。\n"),
                (format!("{parent}|b"), "# 乙\n\n第二张。\n"),
            ] {
                crate::insert_card_with_term(
                    &mut conn,
                    &at,
                    false,
                    crate::Workspace::Agent,
                    crate::CardType::Idea,
                    None,
                    None,
                    text,
                )
                .expect("card");
            }
        }
        let items = json!([{
            "op_key": "term-cards-0123456789abcdef/K/2/apply/r003",
            "client_ref": "r003",
            "tool": "create_successor",
            "arguments": {
                "at": "0/1",
                "kind": "side",
                "before": "0/1|b",
                "type": "term",
                "term": "丙",
                "title": "丙",
                "body": "术语：丙\n",
            },
        }]);
        let first = apply(root, &json!({ "items": items }), &mut Default::default()).expect("first batch");
        assert_eq!(first["results"][0]["replayed"], json!(false));
        assert_eq!(first["results"][0]["result"]["address"], json!("0/1|b"));
        assert_eq!(
            first["results"][0]["result"]["moved"],
            json!({"0/1|b": "0/1|c"}),
            "the reply names every shifted Card"
        );
        {
            let conn = crate::open_db(root).expect("open");
            assert!(crate::load_card(&conn, "0/1|b").expect("new").text.contains("术语：丙"));
            assert!(crate::load_card(&conn, "0/1|c").expect("shifted").text.contains("# 乙\n"));
        }
        let again = apply(root, &json!({ "items": items }), &mut Default::default()).expect("replayed batch");
        assert_eq!(again["results"][0]["replayed"], json!(true));
        assert_eq!(again["results"][0]["result"]["address"], json!("0/1|b"));
        let conn = crate::open_db(root).expect("open");
        assert!(
            crate::load_card(&conn, "0/1|c").expect("shifted once").text.contains("# 乙\n"),
            "a replay shifts nothing again"
        );
        let later: i64 = conn
            .query_row("SELECT COUNT(*) FROM cards WHERE location = '0/1|d'", [], |row| row.get(0))
            .expect("count");
        assert_eq!(later, 0, "no Card was shifted twice");
        let receipts: i64 = conn
            .query_row("SELECT COUNT(*) FROM applied_ops", [], |row| row.get(0))
            .expect("receipts");
        assert_eq!(receipts, 1, "one operation key holds one receipt");
        drop(conn);
        // The named sibling is part of the request identity: the same key with another `before`
        // conflicts instead of silently replaying a different placement.
        let mut changed = items.clone();
        changed[0]["arguments"]["before"] = json!("0/1|a");
        let error = apply(root, &json!({ "items": changed }), &mut Default::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains("operation key conflict"), "{error}");
    }

    /// S33 (#182): the placement names an immediate Side sibling, and only `kind` `side` files one.
    #[test]
    fn a_side_placement_needs_the_side_kind_and_an_immediate_side_sibling() {
        let temp = tempfile::tempdir().expect("tempdir");
        crate::initialize_database(temp.path()).expect("initialize");
        let root = temp.path();
        {
            let mut conn = crate::open_db(root).expect("open");
            let (topic, _) = crate::create_topic(&mut conn, crate::Workspace::Agent, "# 书\n")
                .expect("topic");
            let parent = format!("{}/1", crate::tree_id(&topic));
            for (at, text) in [
                (parent.clone(), "# 列表\n\n第一行。\n"),
                (format!("{parent}|a"), "# 甲\n\n第一张。\n"),
            ] {
                crate::insert_card_with_term(
                    &mut conn,
                    &at,
                    false,
                    crate::Workspace::Agent,
                    crate::CardType::Idea,
                    None,
                    None,
                    text,
                )
                .expect("card");
            }
        }
        let item = |kind: &str, before: &str| {
            json!({"items": [{
                "op_key": "term-cards-0123456789abcdef/K/2/apply/r002",
                "client_ref": "r002",
                "tool": "create_successor",
                "arguments": {
                    "at": "0/1",
                    "kind": kind,
                    "before": before,
                    "type": "term",
                    "term": "丙",
                    "title": "丙",
                    "body": "术语：丙\n",
                },
            }]})
        };
        let error = apply(root, &item("direct", "0/1|a"), &mut Default::default()).unwrap_err().to_string();
        assert!(error.contains("pass kind `side`"), "{error}");
        let error = apply(root, &item("side", "0/1"), &mut Default::default()).unwrap_err().to_string();
        assert!(error.contains("immediate Side successor"), "{error}");
        let conn = crate::open_db(root).expect("open");
        assert!(
            crate::load_card(&conn, "0/1|a").expect("sibling").text.contains("# 甲\n"),
            "a refused placement moves nothing"
        );
        let receipts: i64 = conn
            .query_row("SELECT COUNT(*) FROM applied_ops", [], |row| row.get(0))
            .unwrap_or(0);
        assert_eq!(receipts, 0, "a refused placement stores no receipt");
        let written: i64 = conn
            .query_row("SELECT COUNT(*) FROM cards WHERE location = '0/1|b'", [], |row| row.get(0))
            .expect("count");
        assert_eq!(written, 0, "a refused placement writes no Card");
    }
    /// An agent archive: Topic `0/0` with `0/1` and its Side successors `0/1|a`, `0/1|b`, then
    /// `0/2`; Topic `1/0` with `1/1`.
    fn tree_archive() -> tempfile::TempDir {
        let temp = tempfile::tempdir().expect("tempdir");
        crate::initialize_database(temp.path()).expect("initialize");
        let root = temp.path();
        let owner = crate::Access::Owner;
        let agent = crate::Workspace::Agent;
        crate::ops::create_topic(root, owner, agent, "# 甲书\n").expect("topic");
        crate::ops::create_topic(root, owner, agent, "# 乙书\n").expect("topic");
        let make = |kind, at: &str, text: &str| {
            crate::ops::create_successor(root, owner, kind, at, crate::CardType::Idea, None, text).expect("card");
        };
        make(crate::ops::Successor::Direct, "0/0", "# 一\n\n一。\n");
        make(crate::ops::Successor::Side, "0/1", "# 甲\n\n甲。\n");
        make(crate::ops::Successor::Side, "0/1", "# 乙\n\n乙。见 [[0/1|a]]。\n");
        make(crate::ops::Successor::Direct, "0/1", "# 二\n\n二。\n");
        make(crate::ops::Successor::Direct, "1/0", "# 壹\n\n壹。\n");
        temp
    }

    fn tree_item(n: usize, tool: &str, arguments: Value) -> Value {
        json!({"op_key": format!("tree/unit/1/step/i{n}"), "client_ref": format!("t{n}"), "tool": tool, "arguments": arguments})
    }

    #[test]
    fn follow_carries_handle_destinations_and_refuses_secondary_coordinates() {
        let temp = tree_archive();
        let root = temp.path();
        let host = crate::connection::run(
            root, crate::Access::Agent, "create_connection_tree", &json!({"title": "Host Tree"}),
        ).unwrap();
        let tree = host["tree"].as_str().unwrap();
        let filing_path = format!("{tree}/0");
        let secondary_path = format!("{tree}/1");
        crate::connection::run(
            root, crate::Access::Agent, "add_coordinate",
            &json!({"tree": tree, "parent": filing_path, "target_at": "0/2", "edge": "direct"}),
        ).unwrap();
        let conn = crate::open_db(root).unwrap();
        let id = crate::coord::card_id_of(&conn, "0/2").unwrap();
        conn.execute(
            "INSERT INTO card_handles(handle, card_id, origin_tree_id, local_seq)
             VALUES('~7#4', ?1, '~7', 4)",
            [&id],
        ).unwrap();

        let head_bookmark = format!(
            "place:{}",
            crate::coord::identity(&conn, &id).unwrap().unwrap().filing_coord_id.unwrap(),
        );
        let items = [
            tree_item(0, "move_card", json!({"at": filing_path, "after": "~7#4"})),
            tree_item(1, "move_card", json!({"at": "1/1", "side_of": "~7#4"})),
            tree_item(2, "insert_card", json!({"before": secondary_path})),
            tree_item(3, "edit_card", json!({
                "at": "1/1", "auto_term_heads": [{"at": head_bookmark, "card_id": id, "term": ""}],
            })),
        ];
        let mut follow = Follow::start(&conn, &items).unwrap();
        assert_eq!(
            follow.start,
            BTreeSet::from([tree.to_string(), "0/2".into(), "1/1".into()])
        );
        assert_eq!(follow.address(&filing_path).unwrap(), tree);
        assert_eq!(follow.address("~7#4").unwrap(), "0/2");

        follow.renamed(&BTreeMap::from([("0/2".into(), "0/3".into())]));
        for field in ["after", "side_of", "before", "at"] {
            let mut args = json!({});
            args[field] = json!("~7#4");
            assert_eq!(follow.translate("move_card", &args).unwrap()[field], "0/3");
        }
        let edit = follow.translate("edit_card", &items[3]["arguments"]).unwrap();
        assert_eq!(edit["auto_term_heads"][0]["at"], "0/3");
        assert!(follow.address("0/3").is_err(), "a vacant start address cannot follow");
        let error = follow.address(&secondary_path).unwrap_err();
        assert!(error.to_string().contains("Secondary Coordinate"), "{error:#}");
        follow.removed(&BTreeSet::from(["0/3".into()]));
        for literal in ["0/2", "~7#4"] {
            let error = follow.address(literal).unwrap_err();
            assert!(error.to_string().contains("card_deleted_in_batch"), "{error:#}");
        }
    }

    #[test]
    fn batch_move_request_treats_empty_destinations_as_omitted() {
        for (tool, source) in [("move_card", "at"), ("move_span", "from")] {
            let mut args = json!({"after": "0/2", "before": "", "side_of": ""});
            args[source] = json!("0/1");
            let canonical = request(tool, &args).unwrap();
            assert_eq!(canonical["arguments"]["after"], "0/2");
            assert!(canonical["arguments"].get("before").is_none());
            assert!(canonical["arguments"].get("side_of").is_none());
        }
    }

    #[test]
    fn an_edit_with_the_wrong_card_id_rolls_back_the_batch() {
        let temp = tree_archive();
        let root = temp.path();
        let conn = crate::open_db(root).unwrap();
        let original = fingerprint(&conn, "0/1").unwrap();
        let other = fingerprint(&conn, "0/2").unwrap();
        let wrong_id = crate::coord::card_id_of(&conn, "0/1").unwrap();
        drop(conn);
        let items = [
            tree_item(0, "edit_card", json!({
                "at": "0/1", "base_fingerprint": original, "body": "An earlier edit."
            })),
            tree_item(1, "edit_card", json!({
                "at": "0/2", "base_fingerprint": other, "card_id": wrong_id, "body": "Wrong Card."
            })),
        ];
        let error = apply(root, &json!({"items": items}), &mut Default::default()).unwrap_err();
        let conflict = error.downcast_ref::<Conflict>().expect("typed write conflict");
        assert_eq!(conflict.address, "0/2");
        assert!(conflict.reason.contains("card_id mismatch"));
        let conn = crate::open_db(root).unwrap();
        assert_eq!(fingerprint(&conn, "0/1").unwrap(), original);
        assert_eq!(fingerprint(&conn, "0/2").unwrap(), other);
    }

    #[test]
    fn an_edit_refuses_a_term_head_that_opted_out() {
        let temp = tree_archive();
        let root = temp.path();
        let conn = crate::open_db(root).unwrap();
        let opted_out = "# Equilibrium\n\n术语：Equilibrium\n自动链接：否\n自动链接理由：Avoid ambiguity.\n";
        conn.execute(
            "UPDATE cards SET card_type = 'term', term_name = 'Equilibrium', text = ?1
             WHERE location = '1/1'",
            [opted_out],
        ).unwrap();
        let source = crate::load_card(&conn, "0/2").unwrap();
        let base = fingerprint_card(&source).unwrap();
        let paragraph = crate::parse_card_text(&source.text).unwrap().body;
        let source_id = crate::coord::card_id_of_row(&conn, source.row_id).unwrap();
        let head_id = crate::coord::card_id_of(&conn, "1/1").unwrap();
        let item = tree_item(0, "edit_card", json!({
            "at": "0/2", "base_fingerprint": base, "card_id": source_id,
            "auto_term_heads": [{"at": "1/1", "card_id": head_id, "term": "Equilibrium"}],
            "owned_paragraph": {"text": paragraph.as_ref(), "adopt_legacy": true},
        }));
        let error = apply(root, &json!({"items": [item.clone()]}), &mut Default::default())
            .unwrap_err();
        let conflict = error.downcast_ref::<Conflict>().expect("typed write conflict");
        assert_eq!(conflict.address, "1/1");
        assert!(conflict.reason.contains("opted out"));
        assert!(!has_receipt(&conn, item["op_key"].as_str().unwrap()).unwrap());

        conn.execute(
            "UPDATE cards SET text = ?1 WHERE location = '1/1'",
            ["# Equilibrium\n\n术语：Equilibrium\n"],
        ).unwrap();
        let accepted = apply(root, &json!({"items": [item]}), &mut Default::default()).unwrap();
        assert_eq!(accepted["results"][0]["result"]["owned_paragraph"]["adopted"], true);
    }

    #[test]
    fn replaying_a_create_cannot_expand_a_narrower_scope() {
        let temp = tree_archive();
        let root = temp.path();
        let create = tree_item(0, "create_successor", json!({
            "at": "0/2", "title": "Original successor"
        }));
        let committed = apply(root, &json!({"items": [create]}), &mut Default::default())
            .expect("create under open scope");
        let allowed = root.join("narrow.allow");
        std::fs::write(&allowed, "1/1\n").expect("allow an unrelated Card");
        let mut scope = crate::scope::WriteScope::from_args(&[
            "--allow".to_string(),
            allowed.to_str().expect("allow-list path").to_string(),
        ]).expect("narrower scope");

        let replay = apply(root, &json!({"items": [create]}), &mut scope).expect("replay");
        assert_eq!(replay["results"][0]["replayed"], true);
        assert_eq!(replay["results"][0]["result"], committed["results"][0]["result"]);

        let edit = tree_item(1, "edit_card", json!({
            "at": "@@t0", "base_receipt": create["op_key"], "body": "Unauthorized edit."
        }));
        let error = apply(root, &json!({"items": [create, edit]}), &mut scope)
            .expect_err("the replay must confer no write authority");
        let refusal = error.downcast_ref::<crate::scope::Refusal>().expect("scope refusal");
        let refusal = refusal.value();
        assert_eq!(refusal["error"], "scope_refused");
        assert_eq!(refusal["reason"], "not_listed");
        assert_eq!(refusal["item"]["index"], 1);
    }

    #[test]
    fn replay_grants_follow_the_original_beneath_parent_after_its_address_is_reused() {
        let temp = tree_archive();
        let root = temp.path();
        let allow = root.join("empty.allow");
        let beneath = root.join("parent.beneath");
        std::fs::write(&allow, "").expect("empty allow list");
        let scope_beneath = |parent: &str| {
            std::fs::write(&beneath, parent).expect("write beneath list");
            crate::scope::WriteScope::from_args(&[
                "--allow".to_string(),
                allow.to_str().unwrap().to_string(),
                "--beneath".to_string(),
                beneath.to_str().unwrap().to_string(),
            ])
            .expect("beneath scope")
        };
        let create = tree_item(0, "create_successor", json!({
            "at": "0/1|a", "kind": "side", "title": "Child"
        }));
        apply(root, &json!({"items": [create]}), &mut scope_beneath("0/1|a"))
            .expect("create beneath the original parent");

        let swap = json!([tree_item(1, "reorder", json!({
            "parent": "0/1", "side": ["0/1|b", "0/1|a"]
        }))]);
        let plan = apply(root, &json!({"items": swap, "preview": true}), &mut Default::default())
            .expect("plan sibling swap");
        apply(
            root,
            &json!({"items": swap, "confirm": plan["plan_hash"]}),
            &mut Default::default(),
        )
        .expect("swap the parents");
        assert_eq!(plan["plan"]["moved"]["0/1|a"], "0/1|b");
        assert_eq!(plan["plan"]["moved"]["0/1|b"], "0/1|a");

        let edit = tree_item(2, "edit_card", json!({
            "at": "@@t0", "base_receipt": create["op_key"], "body": "Continued."
        }));
        let resume = json!({"items": [create, edit]});
        let error = apply(root, &resume, &mut scope_beneath("0/1|a"))
            .expect_err("the replacement parent cannot confer a grant");
        let refusal = error.downcast_ref::<crate::scope::Refusal>().expect("scope refusal");
        assert_eq!(refusal.value()["reason"], "not_listed");

        let done = apply(root, &resume, &mut scope_beneath("0/1|b"))
            .expect("replay beneath the original parent's live address");
        assert_eq!(done["results"][0]["replayed"], true);
        assert_eq!(done["results"][1]["result"]["address"], "0/1|b|a");
    }

    #[test]
    fn adopting_an_unchanged_paragraph_rejects_a_legacy_empirical_math_hybrid() {
        let temp = tree_archive();
        let root = temp.path();
        let seed = tree_item(0, "create_successor", json!({
            "at": "0/2", "title": "Model", "body": "Existing paragraph."
        }));
        apply(root, &json!({"items": [seed]}), &mut Default::default()).expect("seed Card");
        let conn = crate::open_db(root).expect("open archive");
        conn.execute(
            "UPDATE cards SET card_type='model', model_level='empirical', math_form='theorem'
             WHERE location='0/3'",
            [],
        ).expect("seed legacy metadata");
        let base = fingerprint(&conn, "0/3").expect("legacy fingerprint");
        drop(conn);
        let adopt = tree_item(1, "edit_card", json!({
            "at": "0/3", "base_fingerprint": base,
            "owned_paragraph": {"adopt_legacy": true, "text": "Existing paragraph."}
        }));
        let error = apply(root, &json!({"items": [adopt]}), &mut Default::default())
            .expect_err("adopting should reject the hybrid");
        assert!(error.to_string().contains("an empirical Model Card cannot have a Math form"));
        let conn = crate::open_db(root).expect("reopen archive");
        assert!(!has_receipt(&conn, adopt["op_key"].as_str().unwrap()).unwrap());
    }

    #[test]
    fn lean_side_before_preview_checks_rewrites_and_rejects_an_independent_edit() {
        let temp = tree_archive();
        let root = temp.path();
        let items = json!([
            tree_item(
                0,
                "create_successor",
                json!({
                    "at": "0/2", "title": "Source", "body": "See [[0/1|a]]."
                })
            ),
            tree_item(
                1,
                "create_successor",
                json!({
                    "at": "0/1", "kind": "side", "before": "0/1|a", "title": "New first sibling"
                })
            ),
        ]);
        let request = json!({"items": items, "preview": true, "lean": true});
        let preview = apply(root, &request, &mut Default::default()).expect("preview");
        assert_eq!(preview["complete"], true);
        let done = apply(root, &json!({"items": items}), &mut Default::default()).expect("commit");
        assert_eq!(done["results"][1]["result"]["moved"]["0/1|a"], "0/1|b");
        assert_eq!(
            apply(root, &request, &mut Default::default()).expect("replayed preview")["complete"],
            true,
        );

        let archive = crate::open_db(root).expect("open archive");
        let card = crate::load_card(&archive, "0/3").expect("source");
        assert_eq!(
            crate::parse_card_text(&card.text).unwrap().body.as_ref(),
            "See [[0/1|b]]."
        );
        let base = fingerprint_card(&card).expect("base");
        drop(archive);
        let edit = tree_item(
            2,
            "edit_card",
            json!({
                "at": "0/3", "base_fingerprint": base, "body": "Independent edit."
            }),
        );
        apply(root, &json!({"items": [edit]}), &mut Default::default()).expect("independent edit");
        let error = apply(root, &request, &mut Default::default()).expect_err("stale preview");
        assert!(error.downcast_ref::<Conflict>().is_some(), "{error:#}");
    }

    #[test]
    fn replay_binds_an_edit_to_the_live_identity_of_a_shifted_card() {
        let temp = tree_archive();
        let root = temp.path();
        let create = tree_item(
            0,
            "create_successor",
            json!({
                "at": "0/1", "kind": "side", "title": "Scoped Card"
            }),
        );
        apply(root, &json!({"items": [create]}), &mut Default::default()).expect("create");

        let shift = tree_item(
            1,
            "create_successor",
            json!({
                "at": "0/1", "kind": "side", "before": "0/1|b", "title": "New sibling"
            }),
        );
        apply(root, &json!({"items": [shift]}), &mut Default::default()).expect("shift");

        let edit = tree_item(
            2,
            "edit_card",
            json!({
                "at": "@@t0", "base_receipt": create["op_key"], "title": "Updated Card"
            }),
        );
        let done = apply(
            root,
            &json!({"items": [create, edit]}),
            &mut Default::default(),
        )
        .expect("replay and edit");
        assert_eq!(done["results"][0]["result"]["address"], "0/1|c");
        assert_eq!(done["results"][1]["result"]["address"], "0/1|d");
        assert_eq!(
            done["results"][0]["result"]["card_id"],
            done["results"][1]["result"]["card_id"],
        );
        assert_eq!(title_at(root, "0/1|d").as_deref(), Some("Updated Card"));
    }

    fn title_at(root: &Path, at: &str) -> Option<String> {
        let conn = crate::open_db(root).expect("open");
        crate::load_card(&conn, at)
            .ok()
            .map(|card| crate::parse_card_text(&card.text).expect("parse").title)
    }

    /// S3 (#231): a tree operation into a Locked tree is refused like any Lock refusal. A real batch
    /// commits nothing; its preview names the refused item, keeps checking the independent ones and
    /// reports the item that depends on the refused one as blocked.
    #[test]
    fn a_tree_operation_into_a_locked_tree_refuses_the_whole_batch_and_previews_the_refusal() {
        let temp = tree_archive();
        let root = temp.path();
        {
            let mut conn = crate::open_db(root).expect("open");
            let plan = crate::tree_lock::plan(&conn, "1/0", None).expect("lock plan");
            let tx = conn.transaction().expect("tx");
            crate::tree_lock::lock_tx(&tx, &plan).expect("lock");
            tx.commit().expect("commit");
        }
        let items = json!([
            tree_item(0, "move_card", json!({"at": "0/1|b", "before": "0/1|a"})),
            tree_item(1, "move_card", json!({"at": "0/2", "side_of": "1/1"})),
            tree_item(2, "create_successor", json!({"at": "@@t1", "kind": "side", "title": "跟随"})),
            tree_item(3, "create_successor", json!({"at": "0/1", "kind": "side", "title": "独立"})),
        ]);
        let preview = apply(root, &json!({"items": items, "preview": true}), &mut Default::default()).expect("preview");
        assert_eq!(preview["complete"], false, "{preview}");
        assert_eq!(preview["refusals"].as_array().unwrap().len(), 1, "{preview}");
        assert_eq!(preview["refusals"][0]["index"], 1);
        assert_eq!(preview["refusals"][0]["refusal"]["error"], "card_locked");
        assert_eq!(preview["blocked"][0]["index"], 2, "{preview}");
        assert_eq!(preview["scan"]["checked"], 2);
        let error = apply(root, &json!({"items": items, "confirm": preview["plan_hash"]}), &mut Default::default())
            .expect_err("a real batch stops on the Lock");
        assert!(format!("{error:#}").contains("lock"), "{error:#}");
        assert_eq!(title_at(root, "0/1|a").as_deref(), Some("甲"), "the first move rolled back");
        assert_eq!(title_at(root, "0/2").as_deref(), Some("二"));
    }

    /// S3 (#231, D3): one batch renames or deletes at most 2,000 Cards; a larger one is refused before
    /// anything is written.
    #[test]
    fn a_batch_that_renames_more_than_two_thousand_cards_is_refused() {
        let temp = tree_archive();
        let root = temp.path();
        {
            let conn = crate::open_db(root).expect("open");
            let tx = conn.unchecked_transaction().expect("tx");
            let mut at = "0/1|a".to_string();
            for n in 0..2001 {
                at = crate::direct_successor(&at).expect("next");
                tx.execute(
                    "INSERT INTO cards(location, citation_key, is_topic, is_lit, bibtex, text, workspace, card_type) VALUES(?1, NULL, 0, 0, NULL, ?2, 'agent', 'idea')",
                    rusqlite::params![at, format!("# 行{n}\n\n<!-- zt:reverse-links -->\n")],
                )
                .expect("chain card");
            }
            crate::coord::sync_raw_seeded_cards_for_test(&tx).expect("register the seeded filings");
            crate::link_index::rebuild(&tx).expect("index the seed");
            tx.commit().expect("commit");
        }
        let items = json!([tree_item(0, "move_card", json!({"at": "0/1|a", "side_of": "1/1"}))]);
        let error = apply(root, &json!({"items": items, "preview": true}), &mut Default::default())
            .expect_err("over the cap");
        assert!(format!("{error:#}").contains("at most 2000"), "{error:#}");
        assert_eq!(title_at(root, "0/1|a").as_deref(), Some("甲"));
    }

    /// S3 (#231): a committed tree-operation batch replays completely; a request that mixes its old
    /// receipts with a new tree operation is refused, because the old literals named another start.
    #[test]
    fn a_tree_operation_batch_replays_completely_or_not_at_all() {
        let temp = tree_archive();
        let root = temp.path();
        let first = json!([tree_item(0, "move_card", json!({"at": "0/1|b", "before": "0/1|a"}))]);
        let plan = apply(root, &json!({"items": first, "preview": true}), &mut Default::default()).expect("preview");
        let base_revision = plan["archive_revision"].as_u64().expect("preview revision");
        assert!(plan["results"][0]["result"].get("archive_revision").is_none());
        let done = apply(root, &json!({"items": first, "confirm": plan["plan_hash"]}), &mut Default::default())
            .expect("commit");
        assert_eq!(done["applied"], true, "{done}");
        let conn = crate::open_existing_db(root).expect("open committed archive");
        let commit_revision = crate::link_index::revision(&conn).expect("committed revision");
        assert!(commit_revision > base_revision);
        assert_eq!(done["results"][0]["result"]["archive_revision"], commit_revision);
        assert_eq!(title_at(root, "0/1|a").as_deref(), Some("乙"));
        let replay = apply(root, &json!({"items": first, "confirm": plan["plan_hash"]}), &mut Default::default())
            .expect("replay");
        assert_eq!(replay["results"][0]["replayed"], true);
        assert_eq!(replay["results"][0]["result"]["archive_revision"], commit_revision);
        let mixed = json!([
            tree_item(0, "move_card", json!({"at": "0/1|b", "before": "0/1|a"})),
            tree_item(1, "move_card", json!({"at": "0/2", "side_of": "1/1"})),
        ]);
        let error = apply(root, &json!({"items": mixed, "preview": true}), &mut Default::default())
            .expect_err("mixed replay");
        assert!(format!("{error:#}").contains("replays completely or not at all"), "{error:#}");
    }

    #[test]
    fn side_before_batch_replays_the_committed_revision() {
        let temp = tree_archive();
        let root = temp.path();
        let conn = crate::open_existing_db(root).expect("open archive");
        let base_revision = crate::link_index::revision(&conn).expect("base revision");
        let request = json!({"items": [tree_item(
            0,
            "create_successor",
            json!({
                "at": "0/1", "kind": "side", "before": "0/1|a", "title": "New first sibling"
            }),
        )]});

        let committed = apply(root, &request, &mut Default::default()).expect("commit");
        let result = &committed["results"][0]["result"];
        assert_eq!(result["moved"]["0/1|a"], "0/1|b");
        let commit_revision = crate::link_index::revision(&conn).expect("committed revision");
        assert!(commit_revision > base_revision);
        assert_eq!(result["archive_revision"], commit_revision);

        let replay = apply(root, &request, &mut Default::default()).expect("replay");
        assert_eq!(replay["results"][0]["replayed"], true);
        assert_eq!(&replay["results"][0]["result"], result);
        assert_eq!(crate::link_index::revision(&conn).unwrap(), commit_revision);
    }

    /// Every Regular Card by its unique title: its address and the titles its Links reach (`?` for a
    /// target that names no Card).
    fn identities(root: &Path) -> BTreeMap<String, (String, Vec<String>)> {
        let conn = crate::open_db(root).expect("open");
        let cards = crate::load_cards(&conn).expect("cards");
        let titles: BTreeMap<String, String> = cards
            .iter()
            .map(|card| (card.address.clone(), crate::parse_card_text(&card.text).expect("parse").title))
            .collect();
        cards
            .iter()
            .filter(|card| !crate::is_tree_root(card))
            .map(|card| {
                let body = crate::parse_card_text(&card.text).expect("parse").body;
                let links = crate::link::LinkBody::parse(&body)
                    .expect("links")
                    .occurrences()
                    .iter()
                    .map(|o| titles.get(o.target).cloned().unwrap_or_else(|| "?".to_string()))
                    .collect();
                (titles[&card.address].clone(), (card.address.clone(), links))
            })
            .collect()
    }

    /// S3 (#231): random batches of up to eight tree operations, every address read on the start
    /// state. After each commit every surviving Card stands where the composed plan says, no deleted
    /// Card remains, and every Link reaches the same Card it reached before; in test builds the
    /// batch's one refresh also proves the Link index against a fresh parse.
    #[test]
    fn random_tree_batches_keep_every_card_where_the_plan_says_and_every_link_on_its_card() {
        let mut seen = BTreeSet::new();
        for seed in [3_u64, 11, 29, 57, 101, 211, 307, 401] {
            let temp = tree_archive();
            let root = temp.path();
            let owner = crate::Access::Owner;
            let mut n = 0;
            for (at, kind) in [("0/1|a", "side"), ("0/1|a", "direct"), ("0/2", "side"), ("0/2", "direct"), ("1/1", "side"), ("1/1", "direct"), ("0/2|a", "side")] {
                let kind = if kind == "side" { crate::ops::Successor::Side } else { crate::ops::Successor::Direct };
                let links = ["0/1", "0/1|a", "0/2", "1/1"][n % 4];
                let text = format!("# 卡{n}\n\n卡{n}的正文。见 [[{links}]]。\n");
                let _ = crate::ops::create_successor(root, owner, kind, at, crate::CardType::Idea, None, &text);
                n += 1;
            }
            let before = identities(root);
            let start: Vec<String> = before.values().map(|(at, _)| at.clone()).collect();
            let mut state = seed;
            let mut next = || {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (state >> 33) as usize
            };
            let mut items: Vec<Value> = Vec::new();
            for attempt in 0..40 {
                if items.len() == 8 {
                    break;
                }
                let a = start[next() % start.len()].clone();
                let b = start[next() % start.len()].clone();
                // A span runs from `a` to the next Card on its chain when the start state has one.
                let longer = next() % 2 == 0;
                let through = crate::direct_successor(&a)
                    .ok()
                    .filter(|after| longer && start.contains(after))
                    .unwrap_or_else(|| a.clone());
                // A reorder reverses the Side successors of a Card that has at least two.
                let side_children = |parent: &String| -> Vec<String> {
                    let mut children: Vec<String> = start
                        .iter()
                        .filter(|at| crate::parent_location(at).as_deref() == Some(parent.as_str()))
                        .filter(|at| crate::immediate_side_label(at, parent).is_some())
                        .cloned()
                        .collect();
                    children.sort_by_key(|at| crate::side_label_to_number(crate::last_segment(at)));
                    children.reverse();
                    children
                };
                let parents: Vec<&String> = start.iter().filter(|at| side_children(at).len() >= 2).collect();
                let parent = parents[next() % parents.len()].clone();
                let children = side_children(&parent);
                // Each batch opens with a reorder, so the later items must follow its renames.
                let kind = if attempt == 0 { 9 } else { next() % 10 };
                let (tool, arguments) = match kind {
                    0 => ("move_card", json!({"at": a, "before": b})),
                    1 => ("move_card", json!({"at": a, "side_of": b})),
                    2 => ("move_card", json!({"at": a, "after": b})),
                    3 => ("move_card", json!({"at": a, "before": b, "alone": true})),
                    4 => ("delete_card", json!({"at": a, "into": b})),
                    5 => ("move_span", json!({"from": a, "through": through, "side_of": b})),
                    6 => ("indent", json!({"at": a, "through": through})),
                    7 => ("outdent", json!({"at": a})),
                    8 => ("delete_span", json!({"from": a, "through": through, "into": b})),
                    _ => ("reorder", json!({"parent": parent, "side": children})),
                };
                let mut candidate = items.clone();
                candidate.push(json!({"op_key": format!("rand/s{seed}/1/step/i{attempt}"), "client_ref": format!("r{attempt}"), "tool": tool, "arguments": arguments}));
                if let Ok(preview) = apply(root, &json!({"items": candidate, "preview": true}), &mut Default::default())
                    && preview["complete"] == true
                {
                    items = candidate;
                }
            }
            assert!(items.len() >= 3, "seed {seed}: only {} items formed a valid batch", items.len());
            let preview = apply(root, &json!({"items": items, "preview": true}), &mut Default::default()).expect("preview");
            let done = apply(root, &json!({"items": items, "confirm": preview["plan_hash"]}), &mut Default::default())
                .expect("commit");
            assert_eq!(done["plan"], preview["plan"], "seed {seed}: the commit ran the previewed plan");
            seen.extend(items.iter().map(|item| item["tool"].as_str().unwrap_or_default().to_string()));
            let plan = &done["plan"];
            let deleted: BTreeSet<String> = plan["deleted"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            let gone_titles: BTreeSet<&String> = before.iter().filter(|(_, (at, _))| deleted.contains(at)).map(|(title, _)| title).collect();
            let after = identities(root);
            for (title, (at, links)) in &before {
                if deleted.contains(at) {
                    assert!(!after.contains_key(title), "seed {seed}: deleted {title} remains");
                    continue;
                }
                let expected = plan["moved"].get(at).and_then(Value::as_str).unwrap_or(at);
                let (now, links_now) = after.get(title).unwrap_or_else(|| panic!("seed {seed}: {title} vanished"));
                assert_eq!(now, expected, "seed {seed}: {title} is not where the plan says: {plan}");
                for (old, new) in links.iter().zip(links_now) {
                    if !gone_titles.contains(old) {
                        assert_eq!(old, new, "seed {seed}: a Link of {title} changed its Card");
                    }
                }
            }
        }
        for tool in ["move_card", "delete_card", "move_span", "indent", "outdent", "delete_span", "reorder"] {
            assert!(seen.contains(tool), "no committed batch exercised {tool}: {seen:?}");
        }
    }
    /// S5 (#233): a reorder item swaps two Side branches inside a batch; its addresses are read on
    /// the start state like every other item.
    #[test]
    fn a_reorder_item_swaps_two_side_branches() {
        let temp = tree_archive();
        let root = temp.path();
        let items = json!([tree_item(0, "reorder", json!({"parent": "0/1", "side": ["0/1|b", "0/1|a"]}))]);
        let preview = apply(root, &json!({"items": items, "preview": true}), &mut Default::default()).expect("preview");
        assert_eq!(preview["plan"]["moved"], json!({"0/1|a": "0/1|b", "0/1|b": "0/1|a"}), "{preview}");
        apply(root, &json!({"items": items, "confirm": preview["plan_hash"]}), &mut Default::default()).expect("commit");
        assert_eq!(title_at(root, "0/1|a").as_deref(), Some("乙"));
        assert_eq!(title_at(root, "0/1|b").as_deref(), Some("甲"));
    }
}
