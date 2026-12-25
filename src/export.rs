//! `zt export`: one tree as a folder that reads by itself (#257).
//!
//! A portable export holds exactly two files: `cards.json`, the tree's Card data with each Card's
//! rendered HTML, its models, figures and chart pages, and `index.html`, the GUI itself with no Card
//! data. It needs no `zt`, service, Scholar Archive or network: `src/gui/portable-rules.js` answers
//! the page's `/api/*` reads from `cards.json`. It is for reading: unlike a dump (`src/dump.rs`) it
//! records one tree, restores nothing, and nothing loads it back.
//!
//! Everything is read from one [`Snapshot`], so all Cards belong to one archive revision. Like a
//! dump it takes no edit lock (#253).
//!
//! The export names no machine: no archive root, no row id, no Lock fact, no artifact source. The
//! generated Reverse and Term-use sections stay behind too, because they name other trees' Cards;
//! the page derives both lists from `links` and `term_use_targets` inside the tree. For the same
//! reason a model keeps only what points out of the tree, never what points in from other trees.

use anyhow::{Context, Result, bail, ensure};
use pulldown_cmark::{CowStr, Event, LinkType, Options, Parser, Tag, TagEnd};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::coord::{self, EdgeKind, TreeRole, TreeShape};
use crate::gui::{Portable, base64, portable_viewer};
use crate::ops::{self, Snapshot};
use crate::{Card, Workspace};

const CARDS_FILE: &str = "cards.json";
const VIEWER_FILE: &str = "index.html";
const FORMAT: &str = "zt-portable-export";
const VERSION: u64 = 2;
const COORDINATE_EXPORT_VERSION: u64 = 4;
const USAGE: &str = "usage: zt export <tree> [--out <folder>]";

pub(crate) fn run(args: &[String]) -> Result<()> {
    let (tree, out) = parse_args(args)?;
    let root = crate::require_service_up()?;
    let artifact_lock = crate::artifact::lock_shared(&root)?;
    let snapshot = Snapshot::read(&root)?;
    let written = write_locked(&root, &snapshot, &tree, out, artifact_lock)?;
    println!(
        "exported {} cards of {} to {} ({:.1} MB)",
        written.cards,
        written.tree,
        written.folder.display(),
        written.bytes as f64 / 1_048_576.0
    );
    if written.outside > 0 {
        println!("{} Link targets lie outside this tree and stay inert", written.outside);
    }
    if written.missing > 0 {
        println!("{} figures are not in this archive", written.missing);
    }
    Ok(())
}

/// What one export wrote; the command line and the GUI each report it in their own words.
pub(crate) struct Written {
    pub(crate) tree: String,
    pub(crate) folder: PathBuf,
    pub(crate) cards: usize,
    pub(crate) bytes: usize,
    pub(crate) outside: usize,
    pub(crate) missing: usize,
}

/// Write one tree, named by its id or any address in it, into `folder` or the default folder.
pub(crate) fn write(
    root: &Path,
    snapshot: &Snapshot,
    tree: &str,
    out: Option<PathBuf>,
) -> Result<Written> {
    // The GUI supplies its cached Snapshot. The coordinate read checks its revision under this lock.
    let artifact_lock = crate::artifact::lock_shared(root)?;
    write_locked(root, snapshot, tree, out, artifact_lock)
}

fn write_locked(
    root: &Path,
    snapshot: &Snapshot,
    tree: &str,
    out: Option<PathBuf>,
    artifact_lock: crate::artifact::ArtifactLock,
) -> Result<Written> {
    let tree = coord::Handle::parse(tree)
        .filter(|handle| handle.local.is_some())
        .and_then(|_| snapshot.by_address.get(snapshot.canonical(tree)))
        .and_then(|card| snapshot.filing(card.row_id))
        .map_or_else(
            || crate::tree_id(tree).to_string(),
            |home| home.tree_key.clone(),
        );
    let root_address = crate::tree_root_address(&tree);
    if !snapshot.by_address.contains_key(&root_address) {
        bail!("tree `{tree}` does not exist");
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_secs();
    let folder = out.unwrap_or_else(|| {
        root.join("export")
            .join(format!("{}-{seconds}", folder_name(&tree)))
    });
    let existing_empty = existing_empty_folder(&folder)?;

    let export = collect_tree(root, snapshot, &tree, &root_address, seconds, artifact_lock)?;
    let viewer = portable_viewer();
    let cards = serde_json::to_vec(&export.document)?;
    publish(&folder, existing_empty, &cards, viewer.as_bytes())?;
    Ok(Written {
        tree,
        folder,
        cards: export.cards,
        bytes: cards.len() + viewer.len(),
        outside: export.outside,
        missing: export.missing,
    })
}

fn parse_args(args: &[String]) -> Result<(String, Option<PathBuf>)> {
    match args {
        [tree] if !tree.starts_with("--") => Ok((tree.clone(), None)),
        [tree, flag, out] | [flag, out, tree] if flag == "--out" && !tree.starts_with("--") => {
            Ok((tree.clone(), Some(PathBuf::from(out))))
        }
        _ => bail!("{USAGE}"),
    }
}

/// A Citation key may hold characters a folder name may not.
fn folder_name(tree: &str) -> String {
    tree.chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') { c } else { '-' })
        .collect()
}

struct Export {
    document: Value,
    cards: usize,
    outside: usize,
    missing: usize,
}

/// Owned coordinate data from the same archive revision as the export's Card Snapshot.
struct CoordinateCapture {
    shape: TreeShape,
    identities: BTreeMap<String, coord::Identity>,
    edges: Vec<crate::connection::Edge>,
}

impl CoordinateCapture {
    fn read(db: &rusqlite::Connection, snapshot: &Snapshot, tree_key: &str) -> Result<Option<Self>> {
        let tx = db.unchecked_transaction()?;
        ensure!(
            crate::link_index::revision(&tx)? == snapshot.revision(),
            "the archive changed while the export was read; export again"
        );
        let capture = if coord::installed(&tx) || coord::is_handle(tree_key) {
            let tree = coord::resolve_any_tree(&tx, tree_key)?;
            let shape = coord::load_tree_shape(&tx, &tree)?;
            let mut identities = BTreeMap::new();
            for row in shape.by_id.values() {
                if let Entry::Vacant(entry) = identities.entry(row.card_id.clone()) {
                    entry.insert(
                        coord::identity(&tx, &row.card_id)?
                            .context("Coordinate names an unknown Card")?,
                    );
                }
            }
            let edges = crate::connection::edges_of_tree(&tx, &tree.tree_id)?;
            Some(Self { shape, identities, edges })
        } else {
            None
        };
        tx.rollback()?;
        Ok(capture)
    }
}

fn collect_tree(
    root: &Path,
    snapshot: &Snapshot,
    tree_key: &str,
    root_address: &str,
    seconds: u64,
    artifact_lock: crate::artifact::ArtifactLock,
) -> Result<Export> {
    let capture = CoordinateCapture::read(&crate::open_existing_db(root)?, snapshot, tree_key)?;
    match capture {
        Some(capture) => collect_coordinates(root, snapshot, &capture, seconds, artifact_lock),
        None => collect(root, snapshot, tree_key, root_address, seconds, artifact_lock),
    }
}

fn collect(
    root: &Path,
    snapshot: &Snapshot,
    tree: &str,
    root_address: &str,
    seconds: u64,
    artifact_lock: crate::artifact::ArtifactLock,
) -> Result<Export> {
    let members: Vec<&Card> = snapshot
        .cards
        .iter()
        .filter(|card| crate::tree_id(&card.address) == tree)
        .collect();
    let ordered = reading_order(&members, root_address);
    let portable = Portable::new(tree);
    let mut cards = Vec::with_capacity(ordered.len());
    let mut outside: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut heads = BTreeSet::new();
    let inside = |at: &str| crate::tree_id(at) == tree;
    let local = BTreeMap::new();
    let local_by_path = BTreeMap::new();
    let hubs = crate::hub::hub_index(snapshot);
    for card in &ordered {
        let (value, targets) = card_value(
            snapshot, card, &portable, &inside, &mut heads, &local, &local_by_path, &hubs,
        );
        for target in targets {
            outside.entry(target).or_default().push(card.address.clone());
        }
        cards.push(value);
    }
    let models = models_value(snapshot, heads, &inside);
    let broken = broken_links(snapshot, members);
    let (charts, figures) = portable.gathered();
    let (artifacts, missing) = stage_figures(root, &figures, artifact_lock);
    let root_card = &snapshot.by_address[root_address];
    let outside: Vec<Value> = outside
        .into_iter()
        .map(|(address, from)| {
            let title = snapshot.title(&address);
            json!({ "address": address, "title": title, "from": from })
        })
        .collect();
    let outside_count = outside.len();
    let document = json!({
        "format": FORMAT,
        "version": VERSION,
        "tree": {
            "id": tree,
            "root": root_address,
            "kind": ops::kind(root_card),
            "workspace": root_card.workspace.id(),
            "title": snapshot.title(root_address),
        },
        "exported": {
            "at": timestamp(root, seconds)?,
            "zt": env!("CARGO_PKG_VERSION"),
            "archive_revision": snapshot.revision(),
        },
        "cards": cards,
        "models": models,
        "broken": broken,
        "artifacts": artifacts,
        "charts": charts,
        "outside": outside,
    });
    Ok(Export { document, cards: ordered.len(), outside: outside_count, missing })
}

/// One Card of the export, and the Link targets it names outside the tree.
fn card_value(
    snapshot: &Snapshot,
    card: &Card,
    portable: &Portable,
    inside: &impl Fn(&str) -> bool,
    heads: &mut BTreeSet<String>,
    local: &BTreeMap<&str, String>,
    local_by_path: &BTreeMap<&str, &str>,
    hub_index: &crate::hub::HubIndex,
) -> (Value, Vec<String>) {
    let summary = snapshot.summary(card);
    let targets = summary["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|target| !inside(target))
        .map(str::to_string)
        .collect();
    let mut value = Map::new();
    for field in [
        "address", "parent", "edge", "kind", "title", "type", "facet", "emphasis", "level", "form",
        "head", "excerpt", "restatement", "links", "kinds", "term_use_targets", "term", "term_role",
        "term_list", "literature_type",
    ] {
        if !summary[field].is_null() {
            value.insert(field.to_string(), summary[field].clone());
        }
    }
    if card.card_type == crate::CardType::Model {
        let own: Vec<String> = snapshot
            .model_heads(&card.address)
            .into_iter()
            .filter(|head| inside(head))
            .collect();
        if own.is_empty() {
            // A part of no model of this tree answers for itself, as the reader's fault line does.
            let alone = snapshot
                .model_in(&card.address, None)
                .map(|model| inside_model(model, inside));
            value.insert("model".to_string(), json!(alone));
        } else {
            heads.extend(own.iter().cloned());
            value.insert("models".to_string(), json!(own));
        }
    }
    let hubs: Vec<&Value> = hub_index
        .get(snapshot.canonical(&card.address))
        .into_iter()
        .flatten()
        .filter(|hub| hub["address"].as_str().is_some_and(inside))
        .collect();
    if !hubs.is_empty() {
        value.insert("hubs".to_string(), json!(hubs));
    }
    let outbound = snapshot.outbound(&card.address);
    let broken: Vec<&str> = outbound
        .iter()
        .filter(|link| link["broken"] == true)
        .filter_map(|link| link["address"].as_str())
        .collect();
    if !broken.is_empty() {
        value.insert("broken".to_string(), json!(broken));
    }
    let ordinary_and_term: Vec<&str> = outbound
        .iter()
        .filter(|link| link["broken"] == false && link["ordinary_and_term"] == true)
        .filter_map(|link| link["address"].as_str())
        .collect();
    if !ordinary_and_term.is_empty() {
        value.insert("ordinary_and_term".to_string(), json!(ordinary_and_term));
    }
    value.insert("outbound".to_string(), json!(outbound));
    value.insert("bibtex".to_string(), json!(card.bibtex));
    let text = remap_bookmarks(authored_text(&card.text), local, local_by_path);
    value.insert("text".to_string(), json!(text));
    let body = snapshot.parsed[&card.address].body.as_ref();
    let rendered_body = remap_bookmarks(body, local, local_by_path);
    if rendered_body.as_ref() != body {
        value.insert("excerpt".to_string(), json!(ops::excerpt(&rendered_body)));
    }
    value.insert("html".to_string(), json!(portable.render(&rendered_body, snapshot)));
    (Value::Object(value), targets)
}

/// Report the selected sources in Snapshot order, resolving against the whole archive.
fn broken_links<'a>(snapshot: &Snapshot, sources: impl IntoIterator<Item = &'a Card>) -> Vec<Value> {
    let mut broken = Vec::new();
    for card in sources {
        // Snapshot construction has already validated the authored Link bodies.
        let parsed = &snapshot.parsed[&card.address];
        for link in snapshot.lifecycle.classify_for_rendering(&parsed.body) {
            let Some(reason) = link.reason else {
                continue;
            };
            broken.push(json!({
                "source": card.address,
                "title": parsed.title,
                "workspace": snapshot.workspace(&card.address).map(Workspace::id),
                "target": link.target,
                "label": link.label,
                "reason": reason.id(),
                "line": crate::link::line_around(&parsed.body, link.macro_range.start),
            }));
        }
    }
    broken
}

fn models_value(
    snapshot: &Snapshot,
    heads: BTreeSet<String>,
    inside: &impl Fn(&str) -> bool,
) -> BTreeMap<String, Value> {
    heads
        .into_iter()
        .filter_map(|head| {
            let model = snapshot.model_in(&head, Some(&head))?;
            Some((head, inside_model(model, inside)))
        })
        .collect()
}

/// A model as an export shows it: what it points at stays, and what other trees write about it
/// does not travel, for the reason the generated sections do not.
fn inside_model(mut model: Value, inside: &impl Fn(&str) -> bool) -> Value {
    let inside = |at: &Value| at.as_str().is_some_and(inside);
    if let Some(rows) = model["neighbours"].as_array_mut() {
        rows.retain(|row| row["way"] == "out" || inside(&row["card"]["address"]));
    }
    if let Some(parts) = model["parts"].as_array_mut() {
        for part in parts {
            if let Some(also) = part["also"].as_array_mut() {
                also.retain(|other| inside(&other["address"]));
            }
        }
    }
    if let Some(lent) = model["lent"].as_array_mut() {
        lent.retain(|row| inside(&row["model"]));
    }
    model
}

/// The Card text up to the generated sections: the Reverse links and the Term uses behind the
/// marker name Cards of other trees.
fn authored_text(text: &str) -> &str {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim() == crate::card::REVERSE_MARKER {
            return text[..at].trim_end();
        }
        at += line.len();
    }
    text.trim_end()
}

/// The Cards in reading order, the order of the GUI's outline (`outline` in `layout.js`): a tree
/// root's Direct run, and under each Card the runs of its Side successors. A Card the address
/// rules cannot reach comes last rather than being lost.
fn reading_order<'a>(members: &[&'a Card], root: &str) -> Vec<&'a Card> {
    let by_address: BTreeMap<&str, &Card> =
        members.iter().map(|card| (card.address.as_str(), *card)).collect();
    let mut direct: BTreeMap<String, &str> = BTreeMap::new();
    let mut sides: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for card in members {
        let Some(parent) = crate::parent_location(&card.address) else {
            continue;
        };
        if ops::edge(card) == "side" {
            sides.entry(parent).or_default().push(&card.address);
        } else {
            direct.insert(parent, &card.address);
        }
    }
    for list in sides.values_mut() {
        list.sort_by_key(|address| crate::side_label_to_number(crate::last_segment(address)));
    }
    let mut seen = BTreeSet::new();
    let mut order = Vec::with_capacity(members.len());
    visit(root, root, &direct, &sides, &mut seen, &mut order);
    for card in members {
        if !seen.contains(card.address.as_str()) {
            visit(&card.address, root, &direct, &sides, &mut seen, &mut order);
        }
    }
    order.into_iter().filter_map(|address| by_address.get(address).copied()).collect()
}

fn visit<'a>(
    at: &'a str,
    root: &str,
    direct: &BTreeMap<String, &'a str>,
    sides: &BTreeMap<String, Vec<&'a str>>,
    seen: &mut BTreeSet<&'a str>,
    order: &mut Vec<&'a str>,
) {
    if !seen.insert(at) {
        return;
    }
    order.push(at);
    let heads: Vec<&str> = if at == root {
        direct.get(at).copied().into_iter().collect()
    } else {
        sides.get(at).cloned().unwrap_or_default()
    };
    for head in heads {
        let mut step = Some(head);
        while let Some(card) = step {
            visit(card, root, direct, sides, seen, order);
            step = direct.get(card).copied();
        }
    }
}

fn stage_figures(
    root: &Path,
    figures: &BTreeSet<String>,
    artifact_lock: crate::artifact::ArtifactLock,
) -> (BTreeMap<String, Value>, usize) {
    let (mut held, missing) = artifacts(root, figures);
    let sources = scholar_sources(root, &held);
    drop(artifact_lock);
    add_explanations(sources, &mut held);
    (held, missing)
}

/// Each figure once, as base64, with how many the archive does not hold.
fn artifacts(root: &Path, figures: &BTreeSet<String>) -> (BTreeMap<String, Value>, usize) {
    let mut held = BTreeMap::new();
    let mut missing = 0;
    for digest in figures {
        match crate::artifact::read(root, digest) {
            Some((bytes, media_type)) => {
                held.insert(
                    digest.clone(),
                    json!({ "type": media_type, "base64": base64(&bytes) }),
                );
            }
            None => missing += 1,
        }
    }
    (held, missing)
}

/// Capture the provenance of the staged figures while their artifact lock is still held.
fn scholar_sources(root: &Path, artifacts: &BTreeMap<String, Value>) -> Vec<(String, u64, String)> {
    artifacts
        .keys()
        .filter_map(|digest| {
            let source = crate::artifact::source(root, digest)?;
            if !crate::artifact::is_scholar_source(&source) {
                return None;
            }
            Some((digest.clone(), source["file_id"].as_u64()?, source["path"].as_str()?.to_string()))
        })
        .collect()
}

/// Attach the available explanations after releasing the artifact lock.
fn add_explanations(sources: Vec<(String, u64, String)>, artifacts: &mut BTreeMap<String, Value>) {
    if sources.is_empty() {
        return;
    }
    let Ok(mut bridge) = crate::scholar::Bridge::connect() else { return };
    for (digest, file_id, path) in sources {
        if let Ok(Some(held)) = bridge.explanation(file_id, &path, &digest) {
            artifacts.insert(
                digest.clone(),
                json!({
                    "type": artifacts[&digest]["type"],
                    "base64": artifacts[&digest]["base64"],
                    "explanation": { "kind": held["kind"], "title": held["title"], "explanation": held["explanation"] },
                }),
            );
        }
    }
}

fn timestamp(root: &Path, seconds: u64) -> Result<String> {
    let at = crate::open_db(root)?.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch')",
        [seconds],
        |row| row.get(0),
    )?;
    Ok(at)
}

fn existing_empty_folder(folder: &Path) -> Result<bool> {
    match fs::read_dir(folder) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                bail!("{} already exists and is not empty", folder.display());
            }
            if !folder.symlink_metadata()?.is_dir() {
                bail!("{} is not a directory", folder.display());
            }
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn publish(folder: &Path, existing_empty: bool, cards: &[u8], viewer: &[u8]) -> Result<()> {
    if existing_empty {
        let stage = |contents: &[u8]| -> io::Result<tempfile::NamedTempFile> {
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            file.write_all(contents)?;
            Ok(file)
        };
        return publish_files(folder, stage(cards)?, stage(viewer)?);
    }

    let name = folder
        .file_name()
        .with_context(|| format!("{} names no folder", folder.display()))?;
    let parent = folder
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .with_context(|| format!("cannot create {}", parent.display()))?;
    let parent = parent.canonicalize()?;
    #[cfg(unix)]
    let staging = {
        use std::os::unix::fs::PermissionsExt;

        tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(&parent)?
    };
    #[cfg(not(unix))]
    let staging = tempfile::TempDir::new_in(&parent)?;
    let staged_folder = staging.path().join("export");
    fs::create_dir(&staged_folder)?;
    fs::write(staged_folder.join(CARDS_FILE), cards)?;
    fs::write(staged_folder.join(VIEWER_FILE), viewer)?;
    rename_noreplace(&staged_folder, &parent.join(name))
        .with_context(|| format!("cannot move the export into {}", folder.display()))
}

/// For an existing empty directory, publishing `cards.json` grants ownership of the rollback.
/// A crash between the two publications can leave `cards.json` visible without `index.html`.
fn publish_files(
    folder: &Path,
    cards: tempfile::NamedTempFile,
    viewer: tempfile::NamedTempFile,
) -> Result<()> {
    let cards_path = folder.join(CARDS_FILE);
    let viewer_path = folder.join(VIEWER_FILE);
    let published_cards = cards
        .persist_noclobber(&cards_path)
        .map_err(|error| error.error)
        .with_context(|| format!("cannot publish {}", cards_path.display()))?;
    if let Err(error) = viewer.persist_noclobber(&viewer_path) {
        drop(published_cards);
        let error = anyhow::Error::from(error.error)
            .context(format!("cannot publish {}", viewer_path.display()));
        if let Err(cleanup) = fs::remove_file(&cards_path) {
            if cleanup.kind() != io::ErrorKind::NotFound {
                return Err(error.context(format!(
                    "cannot remove {} after failed export: {cleanup}",
                    cards_path.display()
                )));
            }
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(windows)]
fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }

    let mut from: Vec<_> = from.as_os_str().encode_wide().collect();
    let mut to: Vec<_> = to.as_os_str().encode_wide().collect();
    if from.contains(&0) || to.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"));
    }
    from.push(0);
    to.push(0);
    // SAFETY: Both buffers are NUL-terminated and live through the call. Zero flags request an
    // exclusive move within the volume.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_os = "macos"))]
fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::{CString, c_char, c_int, c_uint};
    use std::os::unix::ffi::OsStrExt;

    unsafe extern "C" {
        #[cfg(target_os = "linux")]
        fn renameat2(
            from_dir: c_int,
            from: *const c_char,
            to_dir: c_int,
            to: *const c_char,
            flags: c_uint,
        ) -> c_int;
        #[cfg(target_os = "macos")]
        fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
    }

    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    #[cfg(target_os = "linux")]
    let result = {
        const AT_FDCWD: c_int = -100;
        const RENAME_NOREPLACE: c_uint = 1;
        // SAFETY: Both pointers are to live NUL-terminated paths.
        unsafe { renameat2(AT_FDCWD, from.as_ptr(), AT_FDCWD, to.as_ptr(), RENAME_NOREPLACE) }
    };
    #[cfg(target_os = "macos")]
    let result = {
        const RENAME_EXCL: c_uint = 4;
        // SAFETY: Both pointers are to live NUL-terminated paths.
        unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) }
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(any(windows, all(target_os = "linux", target_env = "gnu"), target_os = "macos")))]
fn rename_noreplace(_from: &Path, _to: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "exclusive directory rename is unavailable on this platform",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_bmp_and_static_svg_export_without_scholar_sources() -> Result<()> {
        use crate::artifact;

        let temp = tempfile::tempdir()?;
        let root = temp.path();
        crate::initialize_database(root)?;
        let mut bmp = [0; 58];
        bmp[..2].copy_from_slice(b"BM");
        for (offset, byte) in [(2, 58), (10, 54), (14, 40), (18, 1), (22, 1), (26, 1), (28, 24), (34, 4)] {
            bmp[offset] = byte;
        }
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><rect width="1" height="1"/></svg>"#;
        let bmp_digest = artifact::store(root, &bmp, &artifact::local_source())?;
        let svg_digest = artifact::store(root, svg, &artifact::local_source())?;
        let (address, _) = ops::create_topic(
            root, crate::Access::Owner, Workspace::Human,
            &format!("# Local images\n\n![Bitmap](artifact:{bmp_digest})\n\n![Vector](artifact:{svg_digest})\n\n![Bitmap again](artifact:{bmp_digest})"),
        )?;
        let lock = artifact::lock_shared(root)?;
        let snapshot = Snapshot::read(root)?;
        let export = collect_tree(root, &snapshot, crate::tree_id(&address), &address, 0, lock)?;
        assert_eq!(export.missing, 0);
        let held: BTreeMap<String, Value> = serde_json::from_value(export.document["artifacts"].clone())?;
        assert_eq!(held.len(), 2);
        assert!(scholar_sources(root, &held).is_empty());
        assert_eq!(held[&bmp_digest], json!({ "type": "image/bmp", "base64": base64(&bmp) }));
        assert_eq!(held[&svg_digest], json!({ "type": "image/svg+xml", "base64": base64(svg) }));
        Ok(())
    }

    #[test]
    fn a_marker_line_ends_the_authored_text_and_a_mention_does_not() {
        assert_eq!(
            authored_text("# T\n\nbody\n\n<!-- zt:reverse-links -->\n## Reverse links\n\n- [[x]]\n"),
            "# T\n\nbody"
        );
        assert_eq!(
            authored_text("# T\n\nthe `<!-- zt:reverse-links -->` line\n"),
            "# T\n\nthe `<!-- zt:reverse-links -->` line"
        );
    }

    #[test]
    fn a_folder_name_keeps_only_what_a_file_system_takes() {
        assert_eq!(folder_name("Smith2024"), "Smith2024");
        assert_eq!(folder_name("Hart1995~1"), "Hart1995~1");
        assert_eq!(folder_name("Hart1995-1"), "Hart1995-1");
        assert_eq!(folder_name("a:b/c"), "a-b-c");
    }

    const COORD_ID: &str = "a88ba8fb-a515-410d-ac48-4a962671feaa";

    #[test]
    fn bookmarks_remap_captured_ids_and_paths() {
        let local = BTreeMap::from([(COORD_ID, "s2".to_owned())]);
        let local_by_path = BTreeMap::from([("0/1", "s2"), ("~7#2", "s3")]);
        for (source, expected) in [
            ("[jump](place:0/1)", "[jump](place:s2)"),
            ("[jump](#/place/a88ba8fb-a515-410d-ac48-4a962671feaa)", "[jump](#/place/s2)"),
            ("[jump](#/place/0%2F1)", "[jump](#/place/s2)"),
            ("[jump](place:%7e7%232)", "[jump](place:s3)"),
            ("[jump](place:0/9)", "[jump](place:0/9)"),
        ] {
            assert_eq!(remap_bookmarks(source, &local, &local_by_path), expected);
        }
    }

    #[test]
    fn bookmark_remapping_edits_only_link_destinations() {
        let local = BTreeMap::from([(COORD_ID, "s2".to_owned())]);
        let local_by_path = BTreeMap::from([("0/1", "s2")]);
        let prose = format!("Plain place:{COORD_ID} and #/place/0/1.");
        let label = format!("place:{COORD_ID} and 0/1");
        let title = format!("place:{COORD_ID} and #/place/0/1");
        let source = format!(
            "{prose}\n\n[{label}](place:0/1 \"{title}\") and [ref][station].\n\n\
             [station]: <#/place/{COORD_ID}> \"{title}\"\n"
        );
        let expected = format!(
            "{prose}\n\n[{label}](place:s2 \"{title}\") and [ref][station].\n\n\
             [station]: <#/place/s2> \"{title}\"\n"
        );
        assert_eq!(remap_bookmarks(&source, &local, &local_by_path), expected);
    }

    #[test]
    fn bookmark_remapping_handles_entity_encoded_prefixes() {
        let local = BTreeMap::from([(COORD_ID, "s2".to_owned())]);
        let local_by_path = BTreeMap::new();
        for (source, expected) in [
            (
                format!("[station](place&#58;{COORD_ID})"),
                "[station](place:s2)",
            ),
            (
                format!("[ref][r]\n\n[r]: place&#58;{COORD_ID}"),
                "[ref][r]\n\n[r]: place:s2",
            ),
            (
                format!(r#"[station](<place&#58;{COORD_ID}> "title")"#),
                r#"[station](<place:s2> "title")"#,
            ),
        ] {
            assert_eq!(remap_bookmarks(&source, &local, &local_by_path), expected);
        }
    }

    #[test]
    fn bookmark_remapping_handles_escaped_side_paths() {
        let local = BTreeMap::new();
        let local_by_path = BTreeMap::from([("0/1|a", "s2")]);
        for (source, expected) in [
            (r"[jump](place:0/1\|a)", "[jump](place:s2)"),
            (r"[jump](#/place/0/1\|a)", "[jump](#/place/s2)"),
            ("[ref][1]\n\n[1]: #/place/0/1\\|a", "[ref][1]\n\n[1]: #/place/s2"),
            ("> [jump](\n> place:0/1\\|a)\n", "> [jump](\n> place:s2)\n"),
            (
                r#"[jump [there] \] 0/1\|a](<#/place/0/1\|a> "0/1\|a")"#,
                r#"[jump [there] \] 0/1\|a](<#/place/s2> "0/1\|a")"#,
            ),
        ] {
            assert_eq!(remap_bookmarks(source, &local, &local_by_path), expected);
        }
    }

    #[test]
    fn coordinate_capture_checks_the_snapshot_revision_and_releases_its_reader() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::initialize_database(root).unwrap();
        let (address, _) = ops::create_topic(
            root,
            crate::Access::Agent,
            Workspace::Agent,
            "# Capture\n\nA topic.\n",
        )
        .unwrap();
        let tree = crate::tree_id(&address);
        let stale = Snapshot::read(root).unwrap();
        let db = crate::open_existing_db(root).unwrap();
        crate::link_index::bump_revision(&db).unwrap();

        let error = CoordinateCapture::read(&db, &stale, tree).err().expect("stale capture refused");
        assert_eq!(error.to_string(), "the archive changed while the export was read; export again");
        assert!(db.is_autocommit(), "a refused capture releases its reader");

        let fresh = Snapshot::read(root).unwrap();
        let capture = CoordinateCapture::read(&db, &fresh, tree).unwrap().expect("coordinate tree");
        assert!(db.is_autocommit(), "a successful capture releases its reader");
        assert_eq!(capture.shape.tree.root_address(), address);
    }

    #[test]
    fn an_attached_subtree_exports_its_own_stations_and_remaps_bookmarks() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let owner = crate::Access::Owner;
        crate::initialize_database(root)?;
        ops::create_literature(
            root, owner, Workspace::Human, "@book{Hart1995, title={Firms}}", "",
        )?;
        let subtree = crate::connection::run(root, owner, "create_connection_tree", &json!({
            "attached_to": "Hart1995", "workspace": "agent",
            "body": "[native](place:Hart1995~1#4) and [station](place:Hart1995~1/2).",
        }))?;
        let mut parent = subtree["root_coord_id"].clone();
        for n in 1..=4 {
            let card = crate::connection::run(root, owner, "create_connection_card", &json!({
                "tree": "Hart1995~1", "parent_coord_id": parent, "title": format!("Station {n}"),
            }))?;
            parent = card["coord_id"].clone();
        }

        let snapshot = Snapshot::read(root)?;
        let book = collect_tree(
            root, &snapshot, "Hart1995", "Hart1995", 0, crate::artifact::lock_shared(root)?,
        )?.document;
        assert_eq!(book["version"], 4);
        assert_eq!(book["coordinates"].as_array().unwrap().len(), 1);
        assert!(book.get("connection_tree").is_none());

        let export = collect_tree(
            root, &snapshot, "Hart1995~1", "Hart1995~1", 0, crate::artifact::lock_shared(root)?,
        )?.document;
        assert_eq!(export["version"], 4);
        assert_eq!(export["tree"]["id"], "Hart1995~1");
        assert_eq!(export["connection_tree"]["stations"][2]["coord"], "Hart1995~1/2");
        assert_eq!(export["connection_tree"]["stations"][4]["address"], "Hart1995~1#4");
        let cards = export["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 5);
        let text = cards[0]["text"].as_str().unwrap();
        assert!(text.contains("[native](place:s5) and [station](place:s3)"), "{text}");
        let html = cards[0]["html"].as_str().unwrap();
        assert!(html.contains("href=\"#/place/s5\""), "{html}");
        assert!(html.contains("href=\"#/place/s3\""), "{html}");
        Ok(())
    }

    #[cfg(any(windows, all(target_os = "linux", target_env = "gnu"), target_os = "macos"))]
    #[test]
    fn an_absent_destination_receives_a_complete_export() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("nested").join("export");
        let existing_empty = existing_empty_folder(&folder).unwrap();
        assert!(!existing_empty);
        publish(&folder, existing_empty, b"cards", b"viewer").unwrap();

        assert_eq!(fs::read(folder.join(CARDS_FILE)).unwrap(), b"cards");
        assert_eq!(fs::read(folder.join(VIEWER_FILE)).unwrap(), b"viewer");
        assert_eq!(fs::read_dir(folder.parent().unwrap()).unwrap().count(), 1);
    }

    #[cfg(any(windows, all(target_os = "linux", target_env = "gnu"), target_os = "macos"))]
    #[test]
    fn an_absent_destination_refuses_files_and_directories_created_by_a_racer() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("file");
        let directory = temp.path().join("directory");
        assert!(!existing_empty_folder(&file).unwrap());
        assert!(!existing_empty_folder(&directory).unwrap());
        fs::write(&file, b"foreign").unwrap();
        fs::create_dir(&directory).unwrap();

        assert!(publish(&file, false, b"cards", b"viewer").is_err());
        assert!(publish(&directory, false, b"cards", b"viewer").is_err());
        assert_eq!(fs::read(file).unwrap(), b"foreign");
        assert!(fs::read_dir(directory).unwrap().next().is_none());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
    }

    #[test]
    fn an_existing_empty_dot_destination_can_be_published() {
        const CHILD: &str = "ZT_TEST_EXPORT_DOT_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let (_, out) = parse_args(&["Test2026".into(), "--out".into(), ".".into()]).unwrap();
            let folder = out.unwrap();
            assert!(folder.file_name().is_none());
            let existing_empty = existing_empty_folder(&folder).unwrap();
            assert!(existing_empty);
            publish(&folder, existing_empty, b"cards", b"viewer").unwrap();
            return;
        }

        // Give this test its own working directory so it can run alongside other tests.
        let temp = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .current_dir(temp.path())
            .env(CHILD, "1")
            .args([
                "--exact",
                "export::tests::an_existing_empty_dot_destination_can_be_published",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read(temp.path().join(CARDS_FILE)).unwrap(), b"cards");
        assert_eq!(fs::read(temp.path().join(VIEWER_FILE)).unwrap(), b"viewer");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
    }

    #[test]
    fn an_existing_empty_destination_has_one_publisher() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        // Both exporters observe an empty directory before either starts publishing.
        let winner = existing_empty_folder(folder).unwrap();
        let loser = existing_empty_folder(folder).unwrap();
        assert!(winner && loser);
        publish(folder, winner, b"winner's cards", b"winner's viewer").unwrap();
        fs::write(folder.join("keep.txt"), b"foreign").unwrap();
        let error = publish(folder, loser, b"loser's cards", b"loser's viewer").unwrap_err();

        assert!(error.to_string().starts_with("cannot publish"));
        assert!(error.to_string().ends_with(CARDS_FILE));
        assert_eq!(fs::read(folder.join(CARDS_FILE)).unwrap(), b"winner's cards");
        assert_eq!(fs::read(folder.join(VIEWER_FILE)).unwrap(), b"winner's viewer");
        assert_eq!(fs::read(folder.join("keep.txt")).unwrap(), b"foreign");
        assert_eq!(fs::read_dir(folder).unwrap().count(), 3);
    }

    #[test]
    fn a_viewer_collision_rolls_back_only_the_cards_this_attempt_published() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let existing_empty = existing_empty_folder(folder).unwrap();
        assert!(existing_empty);
        fs::write(folder.join(VIEWER_FILE), b"foreign viewer").unwrap();
        fs::write(folder.join("keep.txt"), b"foreign file").unwrap();
        let error = publish(folder, existing_empty, b"cards", b"viewer").unwrap_err();

        assert!(error.to_string().starts_with("cannot publish"));
        assert!(error.to_string().ends_with(VIEWER_FILE));
        assert!(!folder.join(CARDS_FILE).exists());
        assert_eq!(fs::read(folder.join(VIEWER_FILE)).unwrap(), b"foreign viewer");
        assert_eq!(fs::read(folder.join("keep.txt")).unwrap(), b"foreign file");
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    }
}

/// Portable v4 carries one row per Coordinate and one body per live Card (§8.9).
fn collect_coordinates(
    root: &Path,
    snapshot: &Snapshot,
    capture: &CoordinateCapture,
    seconds: u64,
    artifact_lock: crate::artifact::ArtifactLock,
) -> Result<Export> {
    let CoordinateCapture { shape, identities, edges } = capture;
    let tree = &shape.tree;
    let is_connection = tree.role == TreeRole::Connection;
    let handle = tree.handle();
    let local: BTreeMap<&str, String> = shape
        .order
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), format!("s{}", i + 1)))
        .collect();
    let mut local_by_path: BTreeMap<&str, &str> = shape
        .order
        .iter()
        .map(|id| (shape.coord[id].as_str(), local[id.as_str()].as_str()))
        .collect();
    // A native Card handle bookmarks its Filing Coordinate, even if the Card is mounted again.
    if is_connection {
        for id in &shape.order {
            let identity = &identities[shape.by_id[id].card_id.as_str()];
            if identity.live
                && identity.filing_coord_id.as_ref() == Some(id)
                && coord::Handle::parse(&identity.last_address).is_some_and(|h| h.local.is_some())
            {
                local_by_path.insert(identity.last_address.as_str(), local[id.as_str()].as_str());
            }
        }
    }
    let mut included = Vec::new();
    let mut included_set = BTreeSet::new();
    let mut home_trees = BTreeMap::from([(
        tree.public_key.as_str(),
        (tree.tree_id.as_str(), tree.role),
    )]);
    let mut missing_ids = BTreeMap::new();
    let mut coordinates = Vec::with_capacity(shape.order.len());
    for id in &shape.order {
        let p = &shape.by_id[id];
        let station_id = &local[id.as_str()];
        let identity = &identities[p.card_id.as_str()];
        let is_filing = identity.filing_coord_id.as_deref() == Some(p.coord_id.as_str());
        let origin = match (p.edge, is_filing, tree.role) {
            (EdgeKind::Root, _, _) => "root",
            (_, true, TreeRole::Connection) => "native",
            (_, true, _) => "filing",
            (_, false, TreeRole::Connection) => "mount",
            _ => "secondary",
        };
        let mut coordinate = json!({
            "coord_id": station_id,
            "station": station_id,
            "coord": shape.coord[id],
            "edge": p.edge.id(),
            "slot": p.slot,
            "parent": p.parent_coord_id.as_deref().map(|parent| &local[parent]),
            "gloss": p.gloss.as_deref().map(|gloss| remap_bookmarks(gloss, &local, &local_by_path)),
            "is_filing": is_filing,
            "address": identity.last_address,
            "home_workspace": identity.owner_workspace.map(Workspace::id),
            "origin": origin,
        });
        if identity.live {
            let card = snapshot
                .by_address
                .get(&identity.last_address)
                .filter(|card| Some(card.row_id) == identity.card_row)
                .with_context(|| {
                    format!("live Card `{}` is missing from the snapshot", identity.last_address)
                })?;
            coordinate["title"] = json!(snapshot.title(&card.address));
            coordinate["state"] = json!("in-package");
            let home = snapshot.filing(card.row_id).context("exported Card has no Home tree")?;
            coordinate["home_tree_key"] = json!(home.tree_key);
            coordinate["home_role"] = json!(home.role.id());
            let ids = snapshot.card_style_ids(&p.card_id);
            coordinate["style_ids"] = json!(ids);
            home_trees.insert(home.tree_key.as_str(), (home.tree_id.as_str(), home.role));
            if included_set.insert(card.address.clone()) {
                included.push(card);
            }
        } else {
            // Repeats of one retired Card share a local identity, even if its address was reused.
            let missing_id = missing_ids
                .entry(p.card_id.as_str())
                .or_insert_with(|| format!("missing:{station_id}"));
            coordinate["card_id"] = json!(&*missing_id);
            coordinate["title"] = json!(identity.last_title);
            coordinate["state"] = json!("missing");
            coordinate["detail"] = json!("Missing mount (deleted in archive)");
        }
        coordinates.push(coordinate);
    }
    let connections: Vec<Value> = edges
        .iter()
        .map(|e| {
            let from = local.get(e.from.as_str()).context("Connection source is outside its tree")?;
            let to = local.get(e.to.as_str()).context("Connection target is outside its tree")?;
            Ok(json!({
                "from": from,
                "to": to,
                "direction": if e.directed { "directed" } else { "neutral" },
                "relation_label": e.label,
                "relation_kind": e.kind,
                "note": e.note.as_deref().map(|note| remap_bookmarks(note, &local, &local_by_path)),
                "state": "in-package local assertion",
                "provenance": format!("In this tree · {handle}"),
            }))
        })
        .collect::<Result<_>>()?;
    let portable = Portable::with_members(&handle, included_set.clone());
    let mut cards = Vec::with_capacity(included.len());
    let mut outside: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut authored = Vec::new();
    let mut heads = BTreeSet::new();
    let inside = |at: &str| included_set.contains(at);
    let hubs = crate::hub::hub_index(snapshot);
    let mut styles = BTreeMap::new();
    let mut card_styles: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut tree_styles = BTreeMap::new();
    let mut tree_hues = BTreeMap::new();
    for (key, (id, role)) in home_trees {
        tree_hues.insert(key, snapshot.tree_hue(id, role));
        if let Some(style) = snapshot.tree_style(id) {
            styles.insert(style.style_id.as_str(), style);
            tree_styles.insert(key, style.style_id.as_str());
        }
    }
    for card in &included {
        let (mut value, targets) = card_value(
            snapshot, card, &portable, &inside, &mut heads, &local, &local_by_path, &hubs,
        );
        let home = snapshot.filing(card.row_id).context("exported Card has no Home tree")?;
        value["home_tree_key"] = json!(home.tree_key);
        value["home_role"] = json!(home.role.id());
        let card_styles_for_card = snapshot.card_styles(&home.card_id);
        let ids: Vec<&str> = card_styles_for_card.iter().map(|s| s.style_id.as_str()).collect();
        value["style_ids"] = json!(ids);
        if !card_styles_for_card.is_empty() {
            for style in &card_styles_for_card {
                styles.insert(style.style_id.as_str(), *style);
            }
            card_styles.insert(card.address.as_str(), ids);
        }
        // Search and card reads inherit the host Workspace only for Cards owned there.
        if card.workspace != tree.workspace {
            value["workspace"] = json!(card.workspace.id());
        }
        for target in targets {
            outside.entry(target).or_default().push(card.address.clone());
        }
        if is_connection {
            for target in value["links"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|target| inside(target))
            {
                authored.push(json!({
                    "from": card.address,
                    "to": target,
                    "state": "in-package authored Link",
                }));
            }
        }
        cards.push(value);
    }
    let models = models_value(snapshot, heads, &inside);
    let mut broken = broken_links(snapshot, snapshot.cards.iter().filter(|card| inside(&card.address)));
    for row in &mut broken {
        row["state"] = json!("broken in archive");
    }
    let (charts, figures) = portable.gathered();
    let (artifacts, missing) = stage_figures(root, &figures, artifact_lock);
    let outside: Vec<Value> = outside
        .into_iter()
        .map(|(address, from)| json!({"address": address, "title": snapshot.title(&address), "from": from, "state": "outside this export"}))
        .collect();
    let outside_count = outside.len();
    let root_address = tree.root_address();
    let mut document = json!({
        "format": FORMAT,
        "version": COORDINATE_EXPORT_VERSION,
        "tree": {
            "id": handle,
            "root": root_address,
            "kind": tree.role.id(),
            "workspace": tree.workspace.id(),
            "title": snapshot.title(&root_address),
        },
        "exported": {
            "at": timestamp(root, seconds)?,
            "zt": env!("CARGO_PKG_VERSION"),
            "archive_revision": snapshot.revision(),
        },
        "cards": cards,
        "models": models,
        "broken": broken,
        "artifacts": artifacts,
        "charts": charts,
        "outside": outside,
        "coordinates": coordinates,
        "appearance": {
            "version": 2,
            "styles": styles.into_iter().map(|(id, style)| (id, json!({
                "name": style.name, "fill": style.fill, "edge": style.edge, "svg": style.svg,
            }))).collect::<BTreeMap<_, _>>(),
            "card_styles": card_styles,
            "tree_styles": tree_styles,
            "tree_hues": tree_hues,
        },
    });
    if is_connection {
        document["connection_tree"] = json!({
            "handle": handle,
            "purpose": tree.purpose,
            "stations": coordinates,
            "connections": connections,
            "authored_links": authored,
        });
    } else {
        document["connections"] = json!(connections);
    }
    Ok(Export { document, cards: included.len(), outside: outside_count, missing })
}

/// Use the parser's source ranges to edit the URL alone, preserving labels and titles.
/// Reference uses follow the rewritten definitions.
fn remap_bookmarks<'a>(
    text: &'a str,
    local: &BTreeMap<&str, String>,
    local_by_path: &BTreeMap<&str, &str>,
) -> Cow<'a, str> {
    if local.is_empty() && local_by_path.is_empty() {
        return Cow::Borrowed(text);
    }
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH;
    let parser = Parser::new_ext(text, options).into_offset_iter();
    let mut replacements = BTreeMap::new();
    let mut record = |dest: &CowStr<'_>, span: std::ops::Range<usize>, slot: Option<&str>| {
        let url: &str = dest.as_ref();
        let (prefix, rest) = if let Some(rest) = url.strip_prefix("place:") {
            ("place:", rest)
        } else if let Some(rest) = url.strip_prefix("#/place/") {
            ("#/place/", rest)
        } else {
            return;
        };
        let Some(key) = decode_bookmark_suffix(rest) else { return };
        let Some(station) = local
            .get(key.as_ref())
            .map(String::as_str)
            .or_else(|| local_by_path.get(key.as_ref()).copied())
        else {
            return;
        };
        let raw_url = match dest {
            CowStr::Borrowed(url) => *url,
            _ => match slot.and_then(bookmark_destination_token) {
                Some(raw_url) => raw_url,
                None => return,
            },
        };
        // The destination token excludes angle brackets and surrounding parentheses.
        let Some(start) = (raw_url.as_ptr() as usize).checked_sub(text.as_ptr() as usize) else {
            return;
        };
        let end = start + raw_url.len();
        if start >= span.start && end <= span.end {
            if raw_url.starts_with(prefix) {
                replacements.insert(start + prefix.len(), (end, Cow::Borrowed(station)));
            } else {
                replacements.insert(start, (end, Cow::Owned(format!("{prefix}{station}"))));
            }
        }
    };
    for (_, definition) in parser.reference_definitions().iter() {
        let slot = match &definition.dest {
            CowStr::Borrowed(_) => None,
            _ => reference_bookmark_slot(&text[definition.span.clone()]),
        };
        record(&definition.dest, definition.span.clone(), slot);
    }
    let mut pending_inline = Vec::new();
    let mut previous_end = 0;
    for (event, span) in parser {
        match event {
            Event::Start(Tag::Link { link_type: LinkType::Inline, dest_url, .. })
                if !matches!(dest_url, CowStr::Borrowed(_)) =>
            {
                // An inline link's children cover the label, including any nested or escaped
                // brackets. An empty label ends just after its opening bracket.
                previous_end = span.start + 1;
                pending_inline.push((span, dest_url));
                continue;
            }
            Event::End(TagEnd::Link)
                if pending_inline.last().is_some_and(|(open_span, _)| open_span == &span) =>
            {
                let (_, dest_url) = pending_inline.pop().unwrap();
                let slot = text
                    .get(previous_end..span.end)
                    .and_then(|tail| after_bookmark_spacing(tail).strip_prefix("]("));
                record(&dest_url, span.clone(), slot);
            }
            Event::Start(Tag::Link {
                link_type: LinkType::Inline | LinkType::Autolink,
                dest_url,
                ..
            }) => record(&dest_url, span.clone(), text.get(span.clone())),
            _ => {}
        }
        previous_end = span.end;
    }
    if replacements.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut output = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, (end, replacement)) in replacements {
        output.push_str(&text[copied..start]);
        output.push_str(&replacement);
        copied = end;
    }
    output.push_str(&text[copied..]);
    Cow::Owned(output)
}

fn reference_bookmark_slot(source: &str) -> Option<&str> {
    let label = source.strip_prefix('[')?;
    let mut chars = label.char_indices();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            ']' => return label[index + 1..].strip_prefix(':'),
            _ => {}
        }
    }
    None
}

fn bookmark_destination_token(slot: &str) -> Option<&str> {
    let slot = after_bookmark_spacing(slot);
    if let Some(wrapped) = slot.strip_prefix('<') {
        wrapped.split_once('>').map(|(url, _)| url)
    } else {
        slot.split(|ch: char| ch.is_ascii_whitespace() || matches!(ch, ')' | '>')).next()
    }
}

fn after_bookmark_spacing(source: &str) -> &str {
    // The parser skips block quote markers when the destination continues on a new line.
    source.trim_start_matches(|ch: char| ch.is_ascii_whitespace() || ch == '>')
}

fn decode_bookmark_suffix(text: &str) -> Option<Cow<'_, str>> {
    if !text.contains('%') {
        return Some(Cow::Borrowed(text));
    }
    let mut bytes = text.bytes();
    let mut decoded = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
        } else {
            decoded.push(byte);
        }
    }
    String::from_utf8(decoded).ok().map(Cow::Owned)
}
