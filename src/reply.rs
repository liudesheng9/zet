//! Reply: the Owner's answer to an agent Card, written as a human Card (S18, #99; design §10.1).
//!
//! A Reply is a GUI action, not an MCP tool: the page sends the target address, Card ID, authored
//! fingerprint and reply text, and this module writes exactly one human Card inside one
//! transaction — creating the default Topic `回应` when the reader has no human Topic to reply in.
//! Nothing is appended to the agent Card: the reply Links back to it, and the ordinary Reverse link
//! regeneration makes it visible there.

use crate::link::{LinkBody, LinkForm, LinkOccurrence};
use crate::model::RelationKind;
use crate::{Access, CardType, Workspace, coord};
use anyhow::{Context, Result, bail};
use pulldown_cmark::{Event, LinkType, OffsetIter, Options, Parser, Tag, TagEnd};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::ops::Range;
use std::path::Path;

/// The Topic a reply falls back to when the reader has no usable human Topic (D246).
pub(crate) const DEFAULT_TOPIC: &str = "回应";
/// The body the default Topic is created with: one sentence, so it is a Card like any other.
const DEFAULT_TOPIC_BODY: &str = "对代理工作区卡片的人类回应。";
/// A reply carries its own thought: a bare Link cannot be saved as a substantive reply (D244).
pub(crate) const MIN_SUBSTANCE: usize = 8;

/// The target's address, stable identity and authored fingerprint, the reply text and the reader's
/// last human Topic (absent: the default).
pub(crate) struct Request<'a> {
    pub(crate) target: &'a str,
    pub(crate) target_card_id: &'a str,
    pub(crate) base: &'a str,
    pub(crate) text: &'a str,
    pub(crate) topic: Option<&'a str>,
}

/// The result: a saved human Card, or the exact reason it was not saved and the fresh context the
/// reader needs to decide again. A refusal keeps the reader's draft, so it is not an error.
pub(crate) enum Outcome {
    Saved(Value),
    Refused(Value),
}

impl Outcome {
    pub(crate) fn into_value(self) -> Value {
        match self {
            Outcome::Saved(value) | Outcome::Refused(value) => value,
        }
    }
}

/// Write one reply Card. Owner access only: the human Workspace is the person's own. A refused
/// reply writes nothing at all: the transaction is rolled back rather than committed, so a fallback
/// Topic created on the way is not left behind.
pub(crate) fn write(root: &Path, request: &Request) -> Result<Outcome> {
    let _lock = crate::acquire_edit_lock_within(root, std::time::Duration::from_secs(20), "reply")?;
    let mut conn = crate::open_db(root)?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut changes = crate::link_index::Changes::default();
    let outcome = write_tx(&tx, request, &mut changes)?;
    match &outcome {
        Outcome::Saved(value) => {
            changes.resync(
                &tx,
                value["address"]
                    .as_str()
                    .context("reply result names no address")?,
            )?;
            changes.finish(&tx)?;
            tx.commit()?;
        }
        Outcome::Refused(_) => tx.rollback()?,
    }
    Ok(outcome)
}

fn write_tx(
    conn: &Connection,
    request: &Request,
    changes: &mut crate::link_index::Changes,
) -> Result<Outcome> {
    let target_card_id = request.target_card_id.trim();
    if target_card_id.is_empty() {
        bail!("a reply needs the target's card_id");
    }
    if request.base.trim().is_empty() {
        bail!("a reply needs the target's authored fingerprint");
    }
    let address = match resolved_identity(conn, request.target)? {
        Some((address, card_id)) if card_id == target_card_id => Some(address),
        _ => coord::address_of_card_id(conn, target_card_id)?,
    };
    let Some(address) = address else {
        let identity = coord::identity(conn, target_card_id)?;
        return Ok(Outcome::Refused(json!({
            "saved": false,
            "reason": "target_changed",
            "detail": "the reply target is no longer live",
            "target": {
                "card_id": target_card_id,
                "address": identity.as_ref().map_or(request.target, |i| i.last_address.as_str()),
                "title": identity.as_ref().map(|i| i.last_title.as_str()),
                "workspace": identity.as_ref().and_then(|i| i.owner_workspace).map(Workspace::id),
                "authored_fingerprint": Value::Null,
            },
        })));
    };
    let target = crate::load_card(conn, &address)?;
    let fingerprint = crate::card::authored_fingerprint(&target)?;
    let title = crate::parse_card_text(&target.text)?.title;
    let context = json!({
        "card_id": target_card_id,
        "address": target.address,
        "title": title,
        "workspace": target.workspace.id(),
        "authored_fingerprint": fingerprint,
    });
    if target.workspace != Workspace::Agent {
        return Ok(Outcome::Refused(json!({
            "saved": false,
            "reason": "target_not_agent",
            "detail": format!("`{}` is in the {} Workspace; a Reply answers an agent Card", target.address, target.workspace.id()),
            "target": context,
        })));
    }
    if fingerprint != request.base.trim() {
        return Ok(Outcome::Refused(json!({
            "saved": false,
            "reason": "target_changed",
            "detail": "the agent Card changed since you opened Reply; read it again and save once more",
            "target": context,
        })));
    }
    let parsed = crate::parse_card_text(request.text)?;
    let body = &parsed.body;
    let links = LinkBody::parse(body)?;
    let mut target_link = None;
    for (index, occurrence) in links.occurrences().iter().enumerate() {
        if occurrence.form == LinkForm::Ordinary
            && resolved_identity(conn, occurrence.target)?
                .is_some_and(|(_, card_id)| card_id == target_card_id)
        {
            target_link = Some((index, occurrence));
            break;
        }
    }
    let Some((index, link)) = target_link else {
        return Ok(Outcome::Refused(json!({
            "saved": false,
            "reason": "target_link_missing",
            "detail": format!("the reply must link `{}` in its own sentence", target.address),
            "target": context,
        })));
    };
    let Some((kind, substance)) = opening_paragraph(body).and_then(|(paragraph, markdown)| {
        let range = &link.macro_range;
        if range.start < paragraph.start || range.end > paragraph.end {
            return None;
        }
        let prefix = &body[..range.start];
        if prefix.char_indices().any(|(index, ch)| {
            ch == '\n' && crate::model::ends_sentence(body, index, ch)
        }) {
            return None;
        }
        let kind = match prefix.trim() {
            "印证" => RelationKind::Illustrates,
            "反驳" => RelationKind::Objects,
            "放宽" => RelationKind::Relaxes,
            "对应" => RelationKind::Corresponds,
            _ => return None,
        };
        let substance = substance_of(body, range.end, &links.occurrences()[index + 1..], markdown);
        Some((kind, substance))
    }) else {
        return Ok(Outcome::Refused(json!({
            "saved": false,
            "reason": "link_unkinded",
            "detail": "put one relation word right before the Link to the agent Card: 印证, 反驳, 放宽, or 对应",
            "target": context,
        })));
    };
    if substance < MIN_SUBSTANCE {
        return Ok(Outcome::Refused(json!({
            "saved": false,
            "reason": "reply_bare",
            "detail": "a bare Link is not a reply: write the thought and the conditions it rests on",
            "target": context,
            "substance": substance,
        })));
    }
    let destination = destination(conn, request.topic)?;
    let (parent, edge) = placement(conn, &destination.address)?;
    // A locked human destination is a kept refusal, not an error: the reader's draft stays in the
    // desk, the refusal names the Locked tree, and the transaction is rolled back (R061, T09).
    // Both insert paths check the title and artifact availability on the final Card in this transaction.
    let written = if edge == crate::ops::Successor::Side
        && coord::secondary_coordinate_at(conn, &parent)?.is_some()
    {
        // The standard successor helper loads its parent as a Card. Here the Side slot belongs
        // to the Secondary Coordinate itself, which the regular insert resolves by its path.
        let address = crate::next_side_successor(conn, &parent, &Default::default())?;
        crate::insert_card_tx(
            conn, &address, false, Workspace::Human, CardType::Idea, None, request.text,
        )
        .map(|accepted| (address, accepted))
    } else {
        crate::ops::create_successor_tx(
            conn, Access::Owner, edge, &parent, CardType::Idea, None, request.text,
        )
    };
    let (address, accepted) = match written {
        Ok(written) => written,
        Err(error) => match error.downcast_ref::<crate::tree_lock::Refusal>() {
            Some(refusal) => {
                return Ok(Outcome::Refused(json!({
                    "saved": false,
                    "reason": "locked_destination",
                    "detail": format!(
                        "the reply was not saved: {}; choose another human Topic",
                        refusal
                    ),
                    "refusal": refusal.value(),
                    "target": context,
                    "destination": {
                        "topic": destination.address,
                        "title": destination.title,
                    },
                })));
            }
            None => {
                if let Some(refusal) = error.downcast_ref::<crate::gate::Refusal>() {
                    return Ok(Outcome::Refused(json!({
                        "saved": false,
                        "reason": "card_check",
                        "detail": "the reply was not saved; correct the fault lines and save once more",
                        "check": refusal.value(),
                        "target": context,
                    })));
                }
                return Err(error);
            }
        },
    };
    if destination.created {
        crate::ops::collect_card_creation(conn, &destination.address, changes)?;
    }
    crate::ops::collect_card_creation(conn, &address, changes)?;
    let mut saved = json!({
        "saved": true,
        "address": address,
        "kind": kind.id(),
        "target": context,
        "destination": {
            "topic": destination.address,
            "title": destination.title,
            "created_topic": destination.created,
            "parent": parent,
            "edge": if edge == crate::ops::Successor::Direct { "direct" } else { "side" },
        },
    });
    accepted.attach(&mut saved);
    Ok(Outcome::Saved(saved))
}

/// The live identity behind an address or Handle, without loading Card text.
fn resolved_identity(conn: &Connection, spelling: &str) -> Result<Option<(String, String)>> {
    let Some(address) = coord::canonical(conn, spelling)? else {
        return Ok(None);
    };
    let card_id = conn
        .prepare_cached(
            "SELECT i.card_id FROM cards d JOIN card_identity i ON i.card_row = d.row_id
             WHERE (d.location = ?1 OR d.citation_key = ?1) AND i.status = 'live'",
        )?
        .query_row([&address], |row| row.get::<_, String>(0))
        .optional()?;
    Ok(card_id.map(|id| (address, id)))
}

/// The parsed Card body has already dropped leading blank lines. Keep the Markdown offsets in
/// the body so they can be compared with the Link macro ranges.
fn opening_paragraph(body: &str) -> Option<(Range<usize>, OffsetIter<'_>)> {
    let end: usize = body
        .split_inclusive('\n')
        .take_while(|line| !line.trim().is_empty())
        .map(str::len)
        .sum();
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_MATH;
    let mut markdown = Parser::new_ext(&body[..end], options).into_offset_iter();
    let (Event::Start(Tag::Paragraph), paragraph) = markdown.next()? else {
        return None;
    };
    Some((paragraph, markdown))
}

/// Count visible Markdown prose after the opening Link, omitting later ZET macros and autolinks.
fn substance_of(
    body: &str,
    opening_link_end: usize,
    later_links: &[LinkOccurrence<'_>],
    markdown: OffsetIter<'_>,
) -> usize {
    let count = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).count();
    let mut autolink = false;
    markdown
        .take_while(|(event, _)| !matches!(event, Event::End(TagEnd::Paragraph)))
        .filter_map(|(event, range)| match event {
            Event::Start(Tag::Link { link_type, .. }) => {
                autolink = matches!(link_type, LinkType::Autolink | LinkType::Email);
                None
            }
            Event::End(TagEnd::Link) => {
                autolink = false;
                None
            }
            Event::Text(text) if !autolink && range.end > opening_link_end => Some((text, range)),
            _ => None,
        })
        .map(|(text, range)| {
            let mut from = range.start.max(opening_link_end);
            let first = later_links.partition_point(|link| link.macro_range.end <= from);
            let mut macros = later_links[first..]
                .iter()
                .map(|link| &link.macro_range)
                .take_while(|link| link.start < range.end)
                .peekable();
            if from == range.start && macros.peek().is_none() {
                return count(&text);
            }
            let mut visible = 0;
            for link in macros {
                visible += count(&body[from..link.start.max(from)]);
                from = link.end.min(range.end);
            }
            visible + count(&body[from..range.end])
        })
        .sum()
}

/// The human Topic a reply goes into: the one the reader used, when it still exists; else a human
/// Topic named `回应`; else that Topic, created now. A vanished address falls back rather than
/// following a stale numeric occupant (D247).
struct Destination {
    address: String,
    title: String,
    created: bool,
}

fn destination(conn: &Connection, wanted: Option<&str>) -> Result<Destination> {
    if let Some(at) = wanted.map(str::trim).filter(|at| !at.is_empty()) {
        if let Some(card) = crate::load_card(conn, at).ok().filter(|card| {
            card.is_topic && card.workspace == Workspace::Human && !card.is_lit
        }) {
            let title = crate::parse_card_text(&card.text)?.title;
            return Ok(Destination {
                address: card.address,
                title,
                created: false,
            });
        }
    }
    let mut statement = conn.prepare(
        "SELECT COALESCE(location,citation_key) FROM cards WHERE workspace=?1 AND is_topic=1 AND is_lit=0 ORDER BY COALESCE(location,citation_key)",
    )?;
    let topics = statement
        .query_map([Workspace::Human.id()], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(statement);
    for address in topics {
        let card = crate::load_card(conn, &address)?;
        let title = crate::parse_card_text(&card.text)?.title;
        if title.trim() == DEFAULT_TOPIC {
            return Ok(Destination {
                address,
                title,
                created: false,
            });
        }
    }
    let text = format!("# {DEFAULT_TOPIC}\n\n{DEFAULT_TOPIC_BODY}\n");
    let (address, _) =
        crate::ops::create_topic_tx(conn, Access::Owner, Workspace::Human, &text)?;
    Ok(Destination {
        address,
        title: DEFAULT_TOPIC.to_string(),
        created: true,
    })
}

/// Where in the Topic the reply is filed, computed fresh at save time: a Side successor of the
/// Topic's last Regular Card in Folgezettel order, or a Direct successor of an empty Topic.
/// When only Secondary Coordinates occupy the Topic, use the last one as a Side parent.
fn placement(conn: &Connection, topic: &str) -> Result<(String, crate::ops::Successor)> {
    let tree = coord::resolve_any_tree(conn, topic)?;
    let mut statement = conn.prepare_cached(
        "SELECT d.location FROM trees t
         JOIN coordinates c ON c.tree_id = t.tree_id
         JOIN card_identity i ON i.card_id = c.card_id
         JOIN cards d ON d.row_id = i.card_row
         WHERE c.tree_id = ?1 AND i.filing_coord_id = c.coord_id AND i.status = 'live'
           AND d.is_topic = 0 AND d.is_lit = 0",
    )?;
    let mut last: Option<String> = None;
    for address in statement.query_map([&tree.tree_id], |row| row.get::<_, String>(0))? {
        let address = address?;
        if last
            .as_ref()
            .is_none_or(|last| crate::model::address_order(last, &address).is_lt())
        {
            last = Some(address);
        }
    }
    if let Some(last) = last {
        return Ok((last, crate::ops::Successor::Side));
    }
    let shape = coord::load_tree_shape(conn, &tree)?;
    if shape.by_coord.contains_key(&crate::direct_successor(topic)?)
        && let Some(last) = shape.by_coord
            .into_keys()
            .filter(|path| path != topic)
            .max_by(|a, b| crate::model::address_order(a, b))
    {
        return Ok((last, crate::ops::Successor::Side));
    }
    Ok((topic.to_string(), crate::ops::Successor::Direct))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{self, Successor};

    fn archive() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        crate::initialize_database(dir.path()).unwrap();
        dir
    }

    fn topic(root: &Path, workspace: Workspace, title: &str) -> String {
        ops::create_topic(root, Access::Owner, workspace, &format!("# {title}\n"))
            .unwrap()
            .0
    }

    fn successor(root: &Path, parent: &str, edge: Successor, title: &str) -> String {
        ops::create_successor(
            root,
            Access::Owner,
            edge,
            parent,
            CardType::Idea,
            None,
            &format!("# {title}\n\n范围由融资条件决定。\n"),
        )
        .unwrap()
        .0
    }

    fn fingerprint(conn: &Connection, at: &str) -> String {
        crate::card::authored_fingerprint(&crate::load_card(conn, at).unwrap()).unwrap()
    }

    #[test]
    fn a_reply_needs_its_own_thought_beyond_the_link() {
        let dir = archive();
        let root = dir.path();
        let topic = topic(root, Workspace::Agent, "融资约束");
        let target = successor(root, &topic, Successor::Direct, "适用范围");
        let conn = crate::open_db(root).unwrap();
        let card_id = coord::card_id_of(&conn, &target).unwrap();
        let base = fingerprint(&conn, &target);
        let reply = |body: &str| {
            write(
                root,
                &Request {
                    target: &target,
                    target_card_id: &card_id,
                    base: &base,
                    text: &format!("# 外部融资影响适用范围\n\n{body}"),
                    topic: None,
                },
            )
            .unwrap()
            .into_value()
        };

        let bare = reply(&format!(
            "印证 [[{target}]]：可用 [[{topic}]] ``Extra ` 12345`` [[术语@{target}]]\n　\n此段不计入回应正文。"
        ));
        assert_eq!(bare["reason"], "reply_bare", "{bare}");
        assert_eq!(bare["substance"], 2);

        for (markup, substance) in [
            ("[x](https://example.org)", 1),
            ("<https://example.org>", 0),
            ("<!-- comment -->", 0),
        ] {
            let bare = reply(&format!("印证 [[{target}]]：{markup}"));
            assert_eq!(bare["reason"], "reply_bare", "{bare}");
            assert_eq!(bare["substance"], substance, "{markup}: {bare}");
        }

        for boundary in ["## 条件", "```text", "***", "> 另一条结论", "- 另一条结论"] {
            let bare = reply(&format!("印证 [[{target}]]：可用\n{boundary}\n此段不计入回应正文。"));
            assert_eq!(bare["reason"], "reply_bare", "{boundary}: {bare}");
            assert_eq!(bare["substance"], 2);
        }

        for body in [
            format!("因此印证 [[{target}]]：外部融资越贵，适用范围越窄。"),
            format!("印证  \n[[{target}]]：外部融资越贵，适用范围越窄。"),
            format!("一个先行段落。\n\n印证 [[{target}]]：外部融资越贵，适用范围越窄。"),
            format!("印证 [[{topic}]]，也印证 [[{target}]]：外部融资越贵，适用范围越窄。"),
        ] {
            let unkinded = reply(&body);
            assert_eq!(unkinded["reason"], "link_unkinded", "{unkinded}");
        }
        let term = reply(&format!("印证 [[术语@{target}]]：外部融资越贵，适用范围越窄。"));
        assert_eq!(term["reason"], "target_link_missing", "{term}");

        let saved = reply(&format!("印证\n  [[{target}]]：外部融资越贵，\n适用范围越窄。"));
        assert_eq!(saved["saved"], true, "{saved}");
        assert_eq!(saved["kind"], "illustrates");
        let kind: Option<String> = conn
            .query_row(
                "SELECT kind FROM links WHERE source = ?1 AND target = ?2",
                rusqlite::params![saved["address"].as_str().unwrap(), target],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kind.as_deref(), Some("illustrates"));
    }

    #[test]
    fn a_reply_rebinds_by_card_id_and_never_follows_the_wrong_occupant() {
        let dir = archive();
        let root = dir.path();
        let other = topic(root, Workspace::Agent, "当前占位");
        let target = successor(root, &other, Successor::Direct, "真正的目标");
        let conn = crate::open_db(root).unwrap();
        let card_id = coord::card_id_of(&conn, &target).unwrap();
        let base = fingerprint(&conn, &target);
        let text = format!("# 适用范围随成本收窄\n\n印证 [[{target}]]：外部融资越贵，适用范围越窄。");
        let request = Request {
            target: &other,
            target_card_id: &card_id,
            base: &base,
            text: &text,
            topic: None,
        };

        let wrong_link = format!("# 适用范围随成本收窄\n\n印证 [[{other}]]：外部融资越贵，适用范围越窄。");
        let refused = write(root, &Request { text: &wrong_link, ..request })
            .unwrap()
            .into_value();
        assert_eq!(refused["reason"], "target_link_missing", "{refused}");
        assert_eq!(refused["target"]["address"], target);

        let stale = write(root, &Request { target: "999/9", base: "stale", ..request })
            .unwrap()
            .into_value();
        assert_eq!(stale["reason"], "target_changed", "{stale}");
        assert_eq!(stale["target"], json!({
            "card_id": card_id, "address": target, "title": "真正的目标",
            "workspace": "agent", "authored_fingerprint": base,
        }));

        let saved = write(root, &request).unwrap().into_value();
        assert_eq!(saved["saved"], true, "{saved}");
        assert_eq!(saved["target"]["address"], target);
        assert_eq!(saved["target"]["card_id"], card_id);
    }

    #[test]
    fn a_reply_resolves_a_promoted_handle_in_the_request_and_link() {
        let dir = archive();
        let root = dir.path();
        let topic = topic(root, Workspace::Agent, "归档主题");
        let first = successor(root, &topic, Successor::Direct, "主题首张卡片");
        let run = |tool, args| crate::connection::run(root, Access::Owner, tool, &args).unwrap();
        let tree = run("create_connection_tree", json!({"title": "连接树", "workspace": "agent"}));
        let native = run("create_connection_card", json!({
            "tree": tree["tree"], "parent_coord": tree["coord"],
            "title": "原生卡片", "body": "融资成本决定适用范围。",
        }));
        let handle = native["address"].as_str().unwrap();
        let card_id = native["card_id"].as_str().unwrap();
        let target = crate::direct_successor(&first).unwrap();
        let plan = run("promote_card", json!({"at": handle, "to": target}));
        run("promote_card", json!({
            "at": handle, "to": target, "confirm": plan["confirm"],
            "plan_hash": plan["plan_hash"], "expected_revision": plan["expected_revision"],
        }));
        let conn = crate::open_db(root).unwrap();
        assert_eq!(coord::canonical(&conn, handle).unwrap().as_deref(), Some(target.as_str()));

        let saved = write(
            root,
            &Request {
                target: handle,
                target_card_id: card_id,
                base: &fingerprint(&conn, &target),
                text: &format!("# 控制权的适用边界\n\n对应 [[{handle}]]：外部融资越贵，适用范围越窄。"),
                topic: None,
            },
        )
        .unwrap()
        .into_value();
        assert_eq!(saved["saved"], true, "{saved}");
        assert_eq!(saved["target"]["address"], target);
        assert_eq!(saved["target"]["card_id"], card_id);
    }

    #[test]
    fn placement_counts_only_filing_coordinates_in_the_destination_tree() {
        let dir = archive();
        let root = dir.path();
        let destination = topic(root, Workspace::Human, "回应主题");
        let other = topic(root, Workspace::Human, "另一主题");
        let foreign = successor(root, &other, Successor::Direct, "另一主题的卡片");
        let conn = crate::open_db(root).unwrap();
        assert_eq!(placement(&conn, &destination).unwrap(), (destination.clone(), Successor::Direct));

        let first = successor(root, &destination, Successor::Direct, "主题首张卡片");
        let last = successor(root, &first, Successor::Direct, "主题末张卡片");
        successor(root, &first, Successor::Side, "主题旁支卡片");
        let first_id = coord::card_id_of(&conn, &first).unwrap();
        let filing = coord::identity(&conn, &first_id)
            .unwrap()
            .unwrap()
            .filing_coord_id
            .unwrap();
        crate::connection::run(
            root,
            Access::Owner,
            "add_coordinate",
            &json!({
                "tree": destination, "parent_coord_id": filing, "edge": "side", "target_at": foreign,
            }),
        )
        .unwrap();
        let foreign_id = coord::card_id_of(&conn, &foreign).unwrap();
        assert_eq!(coord::coordinates_of_card(&conn, &foreign_id).unwrap().len(), 2);

        assert_eq!(placement(&conn, &destination).unwrap(), (last, Successor::Side));
    }

    #[test]
    fn a_reply_files_beside_a_topics_only_secondary_coordinate() {
        let dir = archive();
        let root = dir.path();
        let destination = topic(root, Workspace::Human, "回应主题");
        let agent = topic(root, Workspace::Agent, "代理主题");
        let target = successor(root, &agent, Successor::Direct, "适用范围");
        let conn = crate::open_db(root).unwrap();
        let card_id = coord::card_id_of(&conn, &target).unwrap();
        let mount = crate::connection::run(
            root,
            Access::Owner,
            "add_coordinate",
            &json!({
                "tree": destination, "parent_coord": destination, "edge": "direct", "card_id": card_id,
            }),
        )
        .unwrap();
        assert_eq!(destination, "0/0");
        assert_eq!(mount["coord"], "0/1");
        assert!(coord::canonical(&conn, "0/1").unwrap().is_none());
        assert_eq!(
            placement(&conn, &destination).unwrap(),
            ("0/1".to_string(), Successor::Side)
        );

        let saved = write(
            root,
            &Request {
                target: &target,
                target_card_id: &card_id,
                base: &fingerprint(&conn, &target),
                text: &format!("# 外部融资收窄适用范围\n\n印证 [[{target}]]：外部融资越贵，适用范围越窄。"),
                topic: Some(&destination),
            },
        )
        .unwrap()
        .into_value();
        assert_eq!(saved["saved"], true, "{saved}");
        assert_eq!(saved["address"], "0/1|a");
        assert_eq!(saved["destination"]["parent"], "0/1");
        assert_eq!(saved["destination"]["edge"], "side");
        let filed = coord::resolve_coordinate_path(&conn, "0/1|a").unwrap();
        assert_eq!(filed.parent_coord_id.as_deref(), mount["coord_id"].as_str());
        let reply_id = coord::card_id_of(&conn, "0/1|a").unwrap();
        let identity = coord::identity(&conn, &reply_id).unwrap().unwrap();
        assert_eq!(identity.filing_coord_id.as_deref(), Some(filed.coord_id.as_str()));
    }
}
