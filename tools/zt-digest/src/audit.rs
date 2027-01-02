//! `zt-digest audit`: the port of `scripts/book-digest/digest-audit.ps1`.
//!
//! Audit the Cards of a digested book (-CitationKey), or of every book in the agent Workspace.
//! Read-only archive access. The public profile writes `audit-addresses.txt` beside the report.
//! Book validation references a shared address inventory and can attest a retained computation.
//! Both profiles write the report, Card and fault sidecars, and a compact JSON summary.

pub mod book_of;
mod markdown;
mod measures;
mod terms;


use crate::args::Args;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use crate::ps::{self, key as ci, culture_cmp, group_by, ps_array, ps_count, eq, is_in, ps_int, ps_items, ps_sort, ps_sort_unique, field, s, truthy};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::cell::{OnceCell, RefCell, RefMut};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::Instant;
use zt_check::mcp::{reply_error, reply_json};
use zt_check::{core::Limits, text::TitleContext};

#[derive(Clone, Debug, Eq, PartialEq)]
struct GlobalAuditKey {
    archive_identity: Value,
    archive_revision: u64,
    check_contract: Value,
    scope_mode: String,
    reset_gen: Value,
}

#[derive(Default)]
struct SharedWorkspaceBase {
    all_trees: Vec<Value>,
    base_rows: Vec<Value>,
    catalogue: CatalogueOrdinals,
    workspace: WorkspaceProjection,
    register: Value,
    hubs: Value,
    hub_reports: Vec<Value>,
    broken: Vec<Value>,
    addresses: AddressInventory,
}

#[derive(Default)]
struct CatalogueOrdinals {
    positions: HashMap<String, usize>,
    folded_positions: HashMap<String, usize>,
    tree_members: HashMap<String, Vec<usize>>,
    human_members: Vec<usize>,
    known_addresses: OnceCell<HashSet<String>>,
}

impl CatalogueOrdinals {
    fn new(rows: &[Value], positions: HashMap<String, usize>) -> Self {
        let mut catalogue = Self {
            positions, folded_positions: HashMap::with_capacity(rows.len()), ..Self::default()
        };
        for (i, row) in rows.iter().enumerate() {
            catalogue.folded_positions.insert(ci(&field(row, "address")), i);
            catalogue.tree_members.entry(ci(&field(row, "tree"))).or_default().push(i);
            if row["workspace"] == "human" {
                catalogue.human_members.push(i);
            }
        }
        catalogue
    }

    fn members(&self, tree: &str) -> &[usize] {
        self.tree_members.get(&ci(tree)).map_or(&[], Vec::as_slice)
    }
}

thread_local! {
    static GLOBAL_AUDIT_SNAPSHOT: RefCell<Option<(GlobalAuditKey, Rc<SharedWorkspaceBase>)>> = const { RefCell::new(None) };
}

fn global_snapshot(key: &GlobalAuditKey) -> Option<Rc<SharedWorkspaceBase>> {
    GLOBAL_AUDIT_SNAPSHOT.with(|slot| {
        slot.borrow().as_ref().filter(|(cached, _)| cached == key)
            .map(|(_, snapshot)| Rc::clone(snapshot))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuditProfile {
    Public,
    BookValidation,
}

#[derive(Default)]
struct AddressInventory {
    text: String,
    sha256: String,
    count: usize,
}

impl AddressInventory {
    fn from_cards<'a>(cards: impl Iterator<Item = &'a Value>) -> Self {
        let mut text = String::new();
        let mut count = 0;
        for card in cards {
            text.push_str(&field(card, "address"));
            text.push_str(ps::NL);
            count += 1;
        }
        let sha256 = crate::canon::sha256_hex(text.as_bytes());
        Self { text, sha256, count }
    }

    fn share(&self, staging: &Path, identity: &Value, revision: u64) -> Result<Value> {
        let staging = std::fs::canonicalize(staging)?;
        let dir = staging.parent().unwrap_or(&staging).join(".zt-digest-audit-addresses");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.txt", self.sha256));
        if !path.try_exists()? {
            let mut pending = tempfile::NamedTempFile::new_in(&dir)?;
            pending.write_all(self.text.as_bytes())?;
            pending.as_file().sync_all()?;
            match pending.persist_noclobber(&path) {
                Ok(_) => {},
                Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {},
                Err(error) => return Err(error.error.into()),
            }
        }
        let reference = json!({
            "archive_id": identity["id"], "observed_revision": revision,
            "count": self.count, "sha256": self.sha256, "path": path,
        });
        verify_address_ref(&reference, identity, revision, &self.sha256)?;
        Ok(reference)
    }
}

fn verify_address_ref(reference: &Value, identity: &Value, revision: u64, digest: &str) -> Result<String> {
    let path = Path::new(reference["path"].as_str().context("invalid shared audit address path")?);
    if reference["archive_id"] != identity["id"] || reference["observed_revision"] != revision
        || reference["sha256"] != digest || !path.is_absolute()
    {
        bail!("invalid shared audit address binding");
    }
    let text = read_hashed(path, digest)?;
    if reference["count"] != text.lines().count() {
        bail!("shared audit address count mismatch for {}", path.display());
    }
    Ok(text)
}

pub(crate) fn read_shared_addresses(report: &Value) -> Result<Option<String>> {
    let sidecars = &report["sidecars"];
    sidecars.get("addresses_ref").map(|reference| {
        verify_address_ref(reference, &report["archive_identity"],
            report["archive_revision"].as_u64().context("missing shared audit address revision")?,
            sidecars["addresses_sha256"].as_str().context("missing shared audit address SHA-256")?)
    }).transpose()
}

fn read_hashed(path: &Path, digest: &str) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("read SHA-256 bound audit artifact {}", path.display()))?;
    if crate::canon::sha256_hex(&bytes) != digest {
        bail!("audit artifact SHA-256 mismatch for {}", path.display());
    }
    String::from_utf8(bytes).with_context(|| format!("invalid UTF-8 in {}", path.display()))
}

pub(crate) const CERTIFICATE_FILE: &str = "effective-input-certificate.json";
const CERTIFICATE_VERSION: u32 = 1;
const AUDIT_ALGORITHM_VERSION: u32 = 2;

const INPUT_DIGESTS: [&str; 9] = ["contract_sha256", "members_sha256", "relations_sha256",
    "classification_sha256", "models_sha256", "terms_sha256", "checker_inputs_sha256",
    "staging_sha256", "options_sha256"];

#[derive(Debug)]
struct EffectiveInputCertificate {
    archive_id: String,
    scope_mode: String,
    citation_key: String,
    observed_revision: u64,
    algorithm_version: u64,
    inputs: Value,
    payload_sha256: String,
}

impl EffectiveInputCertificate {
    fn parse(value: &Value) -> Result<Self> {
        let text = |key: &str| value[key].as_str().filter(|value| !value.is_empty()).map(str::to_owned)
            .with_context(|| format!("invalid audit certificate field {key}"));
        let integer = |key: &str| value[key].as_u64().with_context(|| format!("invalid audit certificate field {key}"));
        let digest = |key: &str| -> Result<String> {
            let digest = text(key)?;
            if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                bail!("invalid SHA-256 in audit certificate field {key}");
            }
            Ok(digest)
        };
        if value["schema"] != CERTIFICATE_VERSION || value["profile"] != "book_validation"
            || value.as_object().is_none_or(|fields| fields.len() != INPUT_DIGESTS.len() + 8)
        {
            bail!("invalid effective input certificate v1 schema");
        }
        let inputs = INPUT_DIGESTS.into_iter().map(|key| Ok((key.into(), json!(digest(key)?))))
            .collect::<Result<Map<String, Value>>>()?;
        Ok(Self { archive_id: text("archive_id")?, scope_mode: text("scope_mode")?,
            citation_key: text("citation_key")?, observed_revision: integer("observed_revision")?,
            algorithm_version: integer("algorithm_version")?, inputs: Value::Object(inputs),
            payload_sha256: digest("payload_sha256")? })
    }

    fn to_json(&self) -> Value {
        let mut value = self.inputs.clone();
        value["schema"] = json!(CERTIFICATE_VERSION);
        value["profile"] = json!("book_validation");
        value["archive_id"] = json!(self.archive_id);
        value["scope_mode"] = json!(self.scope_mode);
        value["citation_key"] = json!(self.citation_key);
        value["observed_revision"] = json!(self.observed_revision);
        value["algorithm_version"] = json!(self.algorithm_version);
        value["payload_sha256"] = json!(self.payload_sha256);
        value
    }
}

pub(crate) struct RetainedBookComputation {
    pub(crate) reuse_eligible: bool,
    certificate: EffectiveInputCertificate,
    certificate_text: String,
    report: Value,
    cards_text: String,
    fault_text: String,
    inline_addresses: Option<String>,
}

impl RetainedBookComputation {
    // The enclosing report is bound by the scheduling plan before this reader is called.
    pub(crate) fn read(path: &Path, report: &Value) -> Result<Option<Self>> {
        let dir = path.parent().context("scheduling audit has no directory")?;
        let certificate_path = dir.join(CERTIFICATE_FILE);
        let Some(binding) = report.get("effective_input_certificate") else {
            return Ok(None);
        };
        if binding["path"] != CERTIFICATE_FILE || !binding["reuse_eligible"].is_boolean() {
            bail!("invalid audit certificate binding");
        }
        let text = read_hashed(&certificate_path, binding["sha256"].as_str().context("missing audit certificate SHA-256")?)?;
        let value = crate::canon::parse_json(&text).context("invalid effective input certificate")?;
        let certificate = EffectiveInputCertificate::parse(&value)?;
        if report["archive_revision"] != certificate.observed_revision
            || report["archive_identity"]["id"] != certificate.archive_id
            || report["scope"] != certificate.citation_key
            || report["books"].as_array().is_none_or(|books| {
                books.len() != 1 || books[0]["key"] != certificate.citation_key
            })
        {
            bail!("invalid effective input certificate binding or schema");
        }
        let sidecar = |name, key: &str| {
            read_hashed(&dir.join(name), report["sidecars"][key].as_str()
                .with_context(|| format!("missing SHA-256 for audit sidecar {name}"))?)
        };
        let cards_text = sidecar("audit-cards.json", "cards_sha256")?;
        let fault_text = sidecar("audit-faults.txt", "faults_sha256")?;
        let inline_addresses = if read_shared_addresses(report)?.is_none() {
            Some(sidecar("audit-addresses.txt", "addresses_sha256")?)
        } else {
            None
        };
        if payload_digest(report, &cards_text, &fault_text) != certificate.payload_sha256 {
            bail!("audit payload SHA-256 mismatch for {}", path.display());
        }
        Ok(Some(Self { reuse_eligible: binding["reuse_eligible"] == true, certificate,
            certificate_text: text, report: report.clone(), cards_text, fault_text, inline_addresses }))
    }

    pub(crate) fn into_companions(self) -> Vec<(&'static str, String)> {
        let mut files = vec![("audit-faults.txt", self.fault_text), ("audit-cards.json", self.cards_text)];
        if let Some(addresses) = self.inline_addresses {
            files.push(("audit-addresses.txt", addresses));
        }
        files.push((CERTIFICATE_FILE, self.certificate_text));
        files
    }

    fn matches(&self, live: &EffectiveInputCertificate) -> bool {
        let old = &self.certificate;
        self.reuse_eligible
            && self.report["complete"] == true
            && old.archive_id == live.archive_id && old.scope_mode == live.scope_mode
            && old.citation_key == live.citation_key && old.observed_revision < live.observed_revision
            && old.algorithm_version == live.algorithm_version && old.inputs == live.inputs
    }

    fn computed_at(&self) -> u64 {
        self.report["computed_at_revision"].as_u64().unwrap_or(self.certificate.observed_revision)
    }

    pub(crate) fn matches_staging(&self, staging: &Path) -> bool {
        let checked = || -> Result<bool> {
            let cards: Vec<Value> = serde_json::from_str(&self.cards_text)?;
            let generation = term_generation(staging);
            Ok(self.certificate.algorithm_version == u64::from(AUDIT_ALGORITHM_VERSION)
                && self.certificate.inputs["staging_sha256"] == live_staging_digest(staging, &cards, None, &generation)?)
        };
        checked().unwrap_or(false)
    }
}

fn payload_digest(report: &Value, cards_text: &str, fault_text: &str) -> String {
    let mut book = report["books"][0].clone();
    if let Some(fields) = book.as_object_mut() {
        fields.remove("bridges");
        fields.remove("broken_links");
    }
    let mut coverage = report["coverage"].clone();
    strip_coverage_path(&mut coverage);
    strip_coverage_path(&mut book["coverage"]);
    crate::canon::hash_value(&json!({
        "cards_sha256": crate::canon::sha256_hex(cards_text.as_bytes()),
        "faults_sha256": crate::canon::sha256_hex(fault_text.as_bytes()),
        "book": book, "coverage": coverage, "coverage_inputs": report["coverage_inputs"],
    }))
}

fn strip_coverage_path(coverage: &mut Value) {
    if let Some(source) = coverage.get_mut("card_source").and_then(Value::as_object_mut) {
        source.remove("path");
    }
}

fn reattest_book(mut book: Value, bridges: Value, broken_links: usize, coverage: &Value) -> Value {
    book["bridges"] = bridges;
    book["broken_links"] = json!(broken_links);
    if !book["coverage"].is_null() {
        book["coverage"] = coverage.clone();
    }
    book
}

fn without_observed_revision(mut value: Value) -> Value {
    if let Some(fields) = value.as_object_mut() {
        fields.remove("archive_revision");
    }
    value
}

fn effective_contract(mut gate: Value) -> Value {
    if let Some(archive) = gate.get_mut("archive").and_then(Value::as_object_mut) {
        archive.remove("revision");
    }
    gate
}

fn staging_digest(inventory: &BTreeMap<PathBuf, String>, coverage: &Result<Option<(crate::coverage::Run, Value)>>,
    quotes: Option<&AuditQuoteInputs>, external: &Value, generation: &Value) -> String {
    use crate::coverage::Span;
    let span = |value: &Span| json!({"section": value.section, "start": value.start, "end": value.end, "raw": value.raw});
    let coverage = match coverage {
        Ok(Some((run, evidence))) => {
            let input = &run.input;
            json!({
                "book": run.book,
                "groups": input.groups.iter().map(|group| json!([group.n, group.id, group.sections, group.anchor])).collect::<Vec<_>>(),
                "sections": input.sections,
                "sources": input.sources.iter().map(|source| json!([source.address, source.spans.iter().map(&span).collect::<Vec<_>>()])).collect::<Vec<_>>(),
                "skips": input.skips.iter().map(|skip| json!([span(&skip.span), skip.reason, skip.names])).collect::<Vec<_>>(),
                "cards": input.cards.iter().map(|card| json!([card.address, card.category, card.body])).collect::<Vec<_>>(),
                "group": input.group, "notes_only": input.notes_only,
                "owners": input.owners.iter().map(|owner| json!([owner.section, owner.start, owner.end, owner.destination, owner.leaf, owner.split])).collect::<Vec<_>>(),
                "manifest_sha256": evidence["manifest_sha256"],
            })
        }
        Ok(None) => Value::Null,
        Err(error) => json!({"unavailable": format!("{error:#}")}),
    };
    crate::canon::hash_value(&json!({"section_inventory": inventory, "coverage": coverage,
        "quotes": quotes.map(|inputs| json!({"book": inputs.book, "sections": inputs.sections.iter()
            .map(|section| json!([section.file, section.sha256])).collect::<Vec<_>>()})),
        "external_inputs": external, "term_generation": generation,
    }))
}

fn live_staging_digest(staging: &Path, cards: &[Value], p: Option<&Params>, generation: &Value) -> Result<String> {
    Ok(staging_digest(&section_inventory(staging)?, &coverage_run(staging, cards),
        AuditQuoteInputs::read(staging, cards)?.as_ref(), &external_input_digests(staging, p)?, generation))
}

fn verify_staged_inputs(staging: &Path, cards: &[Value], p: &Params, expected: &Value, generation: &Value) -> Result<()> {
    let live_generation = term_generation(staging);
    if &live_generation != generation || !live_staging_digest(staging, cards, Some(p), &live_generation)
        .is_ok_and(|digest| *expected == digest)
    {
        bail!("incomplete audit inputs: changing view of staged inputs");
    }
    Ok(())
}

fn external_input_digest(path: &str) -> Result<Value> {
    if path.trim().is_empty() {
        return Ok(json!({"enabled": false}));
    }
    match std::fs::read(path) {
        Ok(bytes) => Ok(json!({"enabled": true, "path": path, "exists": true, "sha256": crate::canon::sha256_hex(&bytes)})),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(json!({"enabled": true, "path": path, "exists": false})),
        Err(error) => Err(error).with_context(|| format!("read audit input {path}")),
    }
}

fn report_input_path(path: &str, default_file: &str) -> PathBuf {
    if path.trim().is_empty() {
        return PathBuf::new();
    }
    let path = Path::new(path);
    if path.is_dir() { path.join(default_file) } else { path.to_path_buf() }
}

fn external_input_digests(staging: &Path, p: Option<&Params>) -> Result<Value> {
    let baseline = report_input_path(p.map_or("", |p| p.baseline.as_str()), "audit.json");
    let concept = p.map_or("", |p| p.concept_report.as_str());
    let review = report_input_path(concept, "concept-review.json");
    let run = report_input_path(p.map_or("", |p| p.run_report.as_str()), "run-report.json");
    let explicit_decisions = p.map_or("", |p| p.decisions.as_str());
    let decisions = if explicit_decisions.trim().is_empty() && Path::new(concept).is_dir() {
        Path::new(concept).join("decision.json")
    } else {
        PathBuf::from(explicit_decisions)
    };
    let baseline_addresses = if baseline.is_file() {
        let report = util::read_json(&baseline)?;
        report["sidecars"]["addresses_ref"]["path"].as_str().map(PathBuf::from)
            .unwrap_or_else(|| baseline.with_file_name("audit-addresses.txt"))
    } else {
        PathBuf::new()
    };
    let mut math = external_input_digest(&staging.join("math-audit.json").to_string_lossy())?;
    math["path"] = json!("math-audit.json");
    Ok(json!({
        "baseline": external_input_digest(&baseline.to_string_lossy())?,
        "baseline_addresses": external_input_digest(&baseline_addresses.to_string_lossy())?,
        "concept_report": external_input_digest(&review.to_string_lossy())?,
        "decisions": external_input_digest(&decisions.to_string_lossy())?,
        "run_report": external_input_digest(&run.to_string_lossy())?,
        "task_sheet": external_input_digest(p.map_or("", |p| p.task_sheet.as_str()))?,
        "orphan_targets": external_input_digest(p.map_or("", |p| p.orphan_targets.as_str()))?,
        "math_audit": math,
        "ledger": staged_ledger_binding(staging),
    }))
}

fn staged_ledger_binding(staging: &Path) -> Value {
    let path = staging.join("ledger.sqlite3");
    let read = || -> Result<Value> {
        if !path.try_exists()? {
            return Ok(json!({"exists": false}));
        }
        let conn = crate::ledger::connect(&path, false)?;
        Ok(json!({"exists": true, "run_id": crate::ledger::meta(&conn, "run_id")?,
            "archive_identity": crate::ledger::meta(&conn, "archive_identity")?,
            "citation_key": crate::ledger::meta(&conn, "citation_key")?,
            "preparation_hash": crate::ledger::meta(&conn, "preparation_hash")?}))
    };
    read().unwrap_or_else(|error| json!({"unavailable": format!("{error:#}")}))
}

fn section_inventory(staging: &Path) -> Result<BTreeMap<PathBuf, String>> {
    let root = staging.join("sections");
    let mut inventory = BTreeMap::new();
    let manifest = staging.join("manifest.json");
    if manifest.try_exists()? {
        inventory.insert(PathBuf::from("manifest.json"), crate::canon::sha256_hex(&std::fs::read(manifest)?));
    }
    if !root.try_exists()? {
        return Ok(inventory);
    }
    let mut pending = vec![root.clone()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                pending.push(path);
            } else if path.is_file() {
                inventory.insert(path.strip_prefix(staging)?.to_path_buf(), crate::canon::sha256_hex(&std::fs::read(&path)?));
            }
        }
    }
    Ok(inventory)
}

struct BookGraphInputs<'a> {
    members: &'a [Value],
    graph: &'a [&'a Value],
    catalogue: Option<&'a CatalogueView<'a>>,
    anchors: Option<&'a HashMap<String, usize>>,
    edges: &'a [Value],
    broken: &'a [Value],
    orphan_entries: &'a [Value],
    register_parts: &'a HashSet<String>,
    index: &'a book_of::BookIndex,
    promoted: &'a HashMap<String, String>,
}

impl BookGraphInputs<'_> {
    fn digests(&self) -> (String, String) {
        use crate::canon::hash_value;
        let members: HashSet<&str> = self.members.iter().filter_map(|row| row["address"].as_str()).collect();
        let mut relevant = members.clone();
        for edge in self.edges {
            relevant.extend([edge["source"].as_str(), edge["target"].as_str()].into_iter().flatten());
        }
        let mut source_targets = BTreeMap::new();
        for card in self.members {
            relevant.extend(card["parent"].as_str());
            for target in ps::list(&card["links"]).into_iter().filter_map(Value::as_str) {
                relevant.insert(self.promoted.get(target).map_or(target, String::as_str));
                source_targets.insert(target, (book_of::source_target(target, &self.index.book_set),
                    book_of::link_book(target, &self.index.book_set)));
            }
        }
        let classify = |card: &Value| {
            let at = card["address"].as_str().filter(|at| relevant.contains(at))?;
            Some((at.to_owned(), json!({"category": self.index.category.get(at), "book": self.index.book_of.get(at),
                "register_part": self.register_parts.contains(at), "workspace": card["workspace"],
                "tree": card["tree"], "parent": card.get("parent").filter(|parent| !parent.is_null())
                    .or_else(|| card.get("parent_address")), "kind": card["kind"],
                "notation": NOTATION.is_match(&field(card, "title"))})))
        };
        let fields: BTreeMap<_, _> = if let Some(catalogue) = self.catalogue {
            relevant.iter().filter_map(|at| catalogue.get(at)).filter_map(classify).collect()
        } else {
            self.graph.iter().copied().filter_map(classify).collect()
        };
        let complete_anchors;
        let counts = if let Some(anchors) = self.anchors { anchors } else {
            complete_anchors = certificate_anchor_counts(self.graph);
            &complete_anchors
        };
        let anchors: BTreeMap<_, _> = fields.values().filter_map(|card| card["tree"].as_str())
            .filter_map(|tree| Some((tree, *counts.get(tree)?))).collect();
        let local_broken: Vec<_> = self.broken.iter().filter(|row| members.contains(broken_source(row).as_str())).collect();
        let outbound: Vec<_> = self.members.iter().map(|row| json!({"address": row["address"],
            "links": row["links"], "kinds": row["kinds"], "term_use_targets": row["term_use_targets"]})).collect();
        (
            hash_value(&json!({"endpoints": fields, "anchors": anchors, "source_targets": source_targets})),
            hash_value(&json!({"edges": self.edges, "aliases": self.promoted, "broken": local_broken,
                "outbound": outbound, "orphan_entries": self.orphan_entries})),
        )
    }
}

fn certificate_anchor_counts(graph: &[&Value]) -> HashMap<String, usize> {
    let mut anchors: HashMap<_, _> = graph.iter().filter(|card| card["kind"] == "literature")
        .filter_map(|card| card["tree"].as_str()).map(|tree| (tree.to_owned(), 0)).collect();
    for card in graph {
        if let Some(count) = card["tree"].as_str().and_then(|tree| anchors.get_mut(tree))
            && card["address"].as_str().and_then(|at| at.split_once('/')).is_some_and(|(_, tail)| {
                !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())
            })
        {
            *count += 1;
        }
    }
    anchors
}

fn broken_source(row: &Value) -> String {
    ["from", "source", "address"].into_iter().find(|key| truthy(&row[*key]))
        .map_or_else(String::new, |key| field(row, key))
}

fn read_model_dependencies(zt: &mut Zt, structures: &[Value], local: &[Value], revision: u64, identity: &Value) -> Result<Option<Vec<Value>>> {
    use std::collections::BTreeSet;
    // Model reports carry the bodies of Parts, including imported block and closure Parts.
    // Whole-model imports may also name a foreign head outside the report's body rows.
    let mut represented: HashSet<_> = local.iter().filter_map(|card| card["address"].as_str()).collect();
    let mut dependencies = BTreeSet::new();
    for model in structures {
        represented.extend(model["head"]["address"].as_str());
        represented.extend(ps::list(&model["parts"]).into_iter().filter_map(|part| {
            part["body"].is_string().then(|| part["address"].as_str()).flatten()
        }));
        for import in ps::list(&model["imports"]) {
            dependencies.extend(import["root"].as_str());
            for field in ["members", "closure"] {
                dependencies.extend(ps::list(&import[field]).into_iter().filter_map(Value::as_str));
            }
        }
    }
    let missing: Vec<_> = dependencies.into_iter().filter(|at| !represented.contains(at)).map(str::to_owned).collect();
    if missing.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let Ok((read, observed)) = zt.cards_with_identity(&missing, "text") else { return Ok(None) };
    if read.archive_revision != revision || observed.as_ref() != Some(identity) {
        bail!("incomplete audit inputs: changing view of model dependencies");
    }
    Ok(Some(read.cards))
}

fn math_check_allows_reuse(staging: &Path, key: &str, identity: &Value, revision: u64, cards: &[Value]) -> bool {
    let manifest = util::read_json(staging.join("manifest.json")).unwrap_or_default();
    let math = [&manifest["profile"], &manifest["discipline"], &manifest["run_contract"]["variant"]]
        .into_iter().any(|value| value.as_str().is_some_and(|name| name.eq_ignore_ascii_case("math")))
        || cards.iter().any(|card| !card["form"].is_null());
    let path = staging.join("math-audit.json");
    match path.try_exists() {
        Ok(false) => !math,
        Ok(true) => util::read_json(path).is_ok_and(|report| {
            report["key"] == key && report["archive_id"] == identity["id"] && report["archive_revision"] == revision
                && report["blocking"].as_u64() == Some(0)
        }),
        Err(_) => false,
    }
}

type BookTermRead = (Option<String>, std::result::Result<Value, String>);

fn read_book_terms(
    zt: &mut Zt, books: &[String], scope: &[&Value], category: &impl Fn(&Value) -> String,
    book_of: &impl Fn(&Value) -> Option<String>, revision: u64, identity: &Value,
) -> Result<Vec<BookTermRead>> {
    books.iter().map(|key| {
        let list = scope.iter().find(|card| category(card) == "terms" && book_of(card).is_some_and(|book| eq(&book, key)))
            .map(|card| field(card, "address"));
        let value = if list.is_some() {
            zt.call("get_terms", json!({"at": key})).map_err(|error| error.to_string())
        } else {
            Ok(Value::Null)
        };
        if let Ok(evidence) = &value {
            if evidence.get("archive_revision").is_some_and(|value| value.as_u64() != Some(revision))
                || evidence.get("archive_identity").is_some_and(|value| value != identity)
            {
                bail!("incomplete audit inputs: changing view of Term structure");
            }
        }
        Ok((list, value))
    }).collect()
}

fn read_authored_term_labels(
    zt: &mut Zt, term_reads: &[BookTermRead], local: &[Value], revision: u64, identity: &Value,
) -> Result<Option<Value>> {
    // get_terms names the actual users, the counts and the first label. Read only those Cards
    // to bind every occurrence in order, including correct labels among repeated mismatches.
    let mut users: BTreeMap<&str, BTreeMap<&str, u64>> = BTreeMap::new();
    for (_, value) in term_reads {
        let Ok(value) = value else { continue };
        if value["archive_identity"] != *identity || value["archive_revision"] != revision || value["complete"] != true {
            continue;
        }
        for row in ps::list(&value["uses"]) {
            let (Some(source), Some(target), Some(count)) = (row["source"].as_str(), row["target"].as_str(), row["count"].as_u64()) else {
                return Ok(None);
            };
            users.entry(source).or_default().insert(target, count);
        }
    }
    let cards: HashMap<_, _> = local.iter().filter_map(|card| Some((card["address"].as_str()?, card))).collect();
    let foreign: Vec<_> = users.keys().filter(|at| !cards.contains_key(**at)).map(|at| (*at).to_owned()).collect();
    let extra = if foreign.is_empty() {
        Vec::new()
    } else {
        let Ok((read, observed)) = zt.cards_with_identity(&foreign, "text") else { return Ok(None) };
        if read.archive_revision != revision || observed.as_ref() != Some(identity) {
            bail!("incomplete audit inputs: changing view of authored Term uses");
        }
        read.cards
    };
    let extra: HashMap<_, _> = extra.iter().filter_map(|card| Some((card["address"].as_str()?, card))).collect();
    let mut evidence = Vec::new();
    for (address, targets) in users {
        let Some(body) = cards.get(address).or_else(|| extra.get(address)).and_then(|card| card["body"].as_str()) else {
            return Ok(None);
        };
        let mut labels: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for occurrence in zt_check::text::link_occurrences(body) {
            if occurrence.is_valid_term_macro() && targets.contains_key(occurrence.target) {
                labels.entry(occurrence.target).or_default().push(occurrence.label);
            }
        }
        if targets.iter().any(|(target, count)| labels.get(target).map_or(0, Vec::len) as u64 != *count) {
            return Ok(None);
        }
        evidence.push(json!({"source": address, "labels_by_target": labels}));
    }
    Ok(Some(json!(evidence)))
}

type CheckerEntries = (Vec<Value>, String, String);

fn check_book_entries(models: Vec<CheckerEntries>, cards: Vec<CheckerEntries>, titles: &Arc<TitleContext>, limits: &Limits, quotes: Option<&AuditQuoteInputs>) -> Result<Vec<String>> {
    let _timing = crate::zt::timing("audit.check");
    let mut faults = Vec::new();
    let mut seen = HashSet::new();
    let mut quote_faults = Vec::new();
    for (quoted, inputs) in [(false, models), (true, cards)] {
        for (mut entries, setting, level) in inputs {
            if entries.is_empty() {
                continue;
            }
            if quoted && let Some(inputs) = quotes {
                quote_faults.extend(verify_audit_term_quotes(inputs, &mut entries));
            }
            let lines = zt_check::check::run_json_entries(entries, Arc::clone(titles), &setting, &level, limits.clone())
                .map_err(|error| anyhow::anyhow!("zt-check did not run: {error:#}"))?;
            faults.extend(lines.into_iter().filter(|line| FAULT_LINE.is_match(line) && seen.insert(line.clone())));
        }
    }
    faults.extend(quote_faults);
    Ok(faults)
}

pub(crate) fn clear_global_snapshot() {
    GLOBAL_AUDIT_SNAPSHOT.with(|slot| drop(slot.borrow_mut().take()));
}

#[cfg_attr(test, derive(Default))]
pub struct Params {
    pub citation_key: String,
    pub orphan_targets: String,
    pub out: String,
    pub max_sentences: i64,
    pub max_chars: i64,
    pub max_steps: i64,
    pub sample: i64,
    pub skip_models: bool,
    /// #94 S01: the seed of the reproducible annotation sample.
    pub sample_seed: i64,
    /// #94 S01: an earlier report folder or `audit.json`, the new-Card interval.
    pub baseline: String,
    /// #94 S01: a reviewed concept report's folder or `concept-review.json` (P2).
    pub concept_report: String,
    /// #94 S01: the accepted decision file beside a concept report.
    pub decisions: String,
    /// #94 S01: a run report's folder or `run-report.json` (Link jobs and exact usage, P4).
    pub run_report: String,
    /// #94 S01: the fixed manual task sheet (P9, P12/P13, P15).
    pub task_sheet: String,
}

/// One fault line: `<address> <rule> <text>`.
#[derive(Clone)]
pub struct Fault {
    pub address: String,
    pub rule: String,
    pub line: String,
}

static FAULT_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\S+ [RIEL]\d+ ").unwrap());
const BOOK_QUOTE_FAULT: &str = "book_quote";

fn is_style_fault(fault: &Fault) -> bool {
    ps::starts_ci(&fault.rule, "R") || fault.rule == BOOK_QUOTE_FAULT
}

/// The figure labels an image alt shows: `![图 2.C.1、2.C.2](artifact:…)` (the attach format) and a writer's
/// captioned alt `![图 1.1：增值税的传播](artifact:…)`. ebrill2001modern's 2|b showed 图 1.1 with a caption, and the
/// audit read the label as `1.1：增值税…` and reported 图 1.1 named but not shown.
fn alt_labels(body: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for m in SHOWN.captures_iter(body) {
        let alt = m[1].trim();
        let mut found = figure_labels(&format!("图{alt}"));
        if found.is_empty() {
            found.push(alt.to_string());
        }
        // The attach format writes 图 once and joins the later labels with 、.
        found.extend(alt.split('、').skip(1).map(|part| part.trim().to_string()).filter(|part| !part.is_empty()));
        for label in found {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    labels
}

static SHOWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[图\s?([^\]]+)\]\(artifact:").unwrap());
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[[^\]]*\]\([^)]*\)").unwrap());
static TERMS_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^术语表").unwrap());
static NOTATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(符号表|notation)").unwrap());
static THINKING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mi)^\s*\*\*思路\*\*\s*$").unwrap());
static READING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mi)^\s*\*\*解读\*\*\s*$").unwrap());
static ALT1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(?:[.\-–—][0-9A-Za-z]+)*").unwrap());
static ALT2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[IVXL]+(?:[.\-–—][0-9]+)*").unwrap());
static ALT3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[一二三四五六七八九十]+").unwrap());

/// The figure labels a text names: the .NET pattern
/// `图\s?((?:\d+(?:\.[0-9A-Za-z]+)*)|[IVXL]+|[一二三四五六七八九十]+(?![㐀-鿿]))(?![0-9A-Za-z.])`.
/// Each alternative can only succeed at its longest run (a shorter one leaves a character the
/// look-ahead refuses), so the look-aheads are tested on the next character.
pub(crate) fn figure_labels(text: &str) -> Vec<String> {
    let after_ok = |rest: &str| !rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '.');
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = text[at..].find('图') {
        let start = at + found + '图'.len_utf8();
        let mut body = start;
        if let Some(c) = text[start..].chars().next().filter(|c| c.is_whitespace()) {
            body += c.len_utf8();
        }
        let rest = &text[body..];
        let mut label = None;
        if let Some(m) = ALT1.find(rest).filter(|m| after_ok(&rest[m.end()..])) {
            label = Some(m.as_str());
        } else if let Some(m) = ALT2.find(rest).filter(|m| after_ok(&rest[m.end()..])) {
            label = Some(m.as_str());
        } else if let Some(m) = ALT3.find(rest).filter(|m| {
            let next = rest[m.end()..].chars().next();
            after_ok(&rest[m.end()..]) && !next.is_some_and(|c| ('\u{3400}'..='\u{9FFF}').contains(&c))
        }) {
            label = Some(m.as_str());
        }
        match label {
            Some(l) => {
                out.push(l.replace(['\u{2013}', '\u{2014}'], "-"));
                at = body + l.len();
            }
            None => at = start,
        }
    }
    out
}

/// `Get-Quantiles`.
fn quantiles(values: &[i64]) -> Value {
    let mut v = values.to_vec();
    v.sort();
    if v.is_empty() {
        return json!({ "n": 0 });
    }
    let at = |q: f64| v[((q * (v.len() - 1) as f64).floor() as usize).min(v.len() - 1)];
    json!({ "n": v.len(), "min": v[0], "p25": at(0.25), "median": at(0.5), "p75": at(0.75), "max": v[v.len() - 1] })
}

/// `Get-Tally`: the count per value, most first (Group-Object, then Sort-Object Count -Descending).
fn tally(items: &[String]) -> Value {
    let groups = group_by(items, |x| x.clone()).into_iter().map(|(k, g)| (k, g.len())).collect();
    tally_groups(groups)
}

fn tally_groups(mut groups: Vec<(String, usize)>) -> Value {
    ps_sort(&mut groups, |a, b| b.1.cmp(&a.1));
    let mut map = Map::new();
    for (k, n) in groups {
        map.insert(k, json!(n));
    }
    Value::Object(map)
}

/// `Bridge-Counts`: the semantic Bridges of book `key`, an actual distinct directed pair of
/// substantive Cards (idea, finding, event, model, part; not a notation table) in different
/// buckets (a book, `human`, `unattributed`), joined by a kinded Link that is not "refers".
/// `island` is true when there are none, null when a tree could not be read (`complete` false)
/// or no substantive Card outside the book exists (`peers` 0).
fn bridge_counts(graph_cards: &[&Value], edges: Option<&[Value]>, promoted: &HashMap<String, String>, index: &book_of::BookIndex,
    graph_complete: bool, key: &str, scoped: Option<(&CatalogueView<'_>, usize)>) -> Value {
    let graph_by_address = scoped.is_none().then(|| graph_cards.iter().copied()
        .filter_map(|card| Some((card["address"].as_str()?, card))).collect::<HashMap<_, _>>());
    let lookup = |at: &str| if let Some((catalogue, _)) = scoped {
        catalogue.get(at)
    } else {
        graph_by_address.as_ref()?.get(at).copied()
    };
    let endpoint = |card: &Value| bridge_eligible(card, index.category.get(card["address"].as_str().unwrap_or_default()).map(String::as_str));
    let mut books_n: [BTreeMap<String, i64>; 2] = [BTreeMap::new(), BTreeMap::new()];
    let mut human = [0i64; 2];
    let mut unattributed = [0i64; 2];
    let mut seen = HashSet::new();
    let mut count = |source: &str, target: &str, kind: &str| {
        if matches!(kind, "" | "refers" | "term") {
            return;
        }
        let Some(carrier) = lookup(source).filter(|card| endpoint(card)) else { return };
        let Some(target_card) = lookup(target).filter(|card| endpoint(card)) else { return };
        if !seen.insert((source.to_owned(), target.to_owned())) {
            return;
        }
        let (from, to) = (bridge_bucket(index, carrier), bridge_bucket(index, target_card));
        if from == to {
            return;
        }
        for (d, (ours, other)) in [(from, to), (to, from)].into_iter().enumerate() {
            if ours != key {
                continue;
            }
            match other {
                "human" => human[d] += 1,
                "unattributed" => unattributed[d] += 1,
                _ => *books_n[d].entry(other.to_owned()).or_default() += 1,
            }
        }
    };
    if let Some(edges) = edges {
        for edge in edges {
            count(&field(edge, "source"), &field(edge, "target"), &field(edge, "kind"));
        }
    } else {
        for carrier in graph_cards.iter().filter(|card| endpoint(card)) {
            let Some(kinds) = carrier["kinds"].as_object() else { continue };
            let source = field(carrier, "address");
            let mut targets = HashSet::new();
            for spelling in str_list(&carrier["links"]) {
                let Some(kind) = kinds.get(&spelling) else { continue };
                let target = canonical_target(&spelling, promoted);
                if targets.insert(target.to_owned()) {
                    count(&source, target, &s(kind));
                }
            }
        }
    }
    let peers = scoped.map(|(_, peers)| peers)
        .unwrap_or_else(|| graph_cards.iter().filter(|c| endpoint(c) && bridge_bucket(index, c) != key).count());
    // (PowerShell wrote `out` and `in` from an unordered @{}: their keys came in a random order.)
    let side = |d: usize| json!({ "books": books_n[d], "human": human[d], "unattributed": unattributed[d] });
    let mut island = Value::Null;
    if graph_complete && peers > 0 {
        let total: i64 = (0..2).map(|d| human[d] + unattributed[d] + books_n[d].values().sum::<i64>()).sum();
        island = json!(total == 0);
    }
    json!({ "out": side(0), "in": side(1), "island": island, "complete": graph_complete, "peers": peers })
}

fn bridge_eligible(card: &Value, category: Option<&str>) -> bool {
    card["kind"] == "regular" && matches!(category, Some("idea" | "finding" | "event" | "model" | "part"))
        && !NOTATION.is_match(card["title"].as_str().unwrap_or_default())
}

fn bridge_bucket<'a>(index: &'a book_of::BookIndex, card: &Value) -> &'a str {
    if card["workspace"] == "human" {
        "human"
    } else {
        card["address"].as_str().and_then(|at| index.book_of.get(at)).map_or("unattributed", String::as_str)
    }
}

fn canonical_target<'a>(spelling: &'a str, promoted: &'a HashMap<String, String>) -> &'a str {
    promoted.get(spelling).map_or(spelling, String::as_str)
}

// The text projection keeps authored spellings and omits alias lists. Resolve old handles
// through the same Link index used by book_audit_edges, without rereading any Card bodies.
fn promoted_targets(zt: &mut Zt, full: &[Value], graph: &[&Value], catalogue: Option<&CatalogueView<'_>>,
    revision: u64, identity: &Value) -> Result<HashMap<String, String>> {
    let addresses = catalogue.is_none().then(|| graph.iter().filter_map(|card| card["address"].as_str()).collect::<HashSet<_>>());
    let known = |at: &str| match catalogue {
        Some(view) => view.ordinals.positions.contains_key(at),
        None => addresses.as_ref().is_some_and(|set| set.contains(at)),
    };
    let mut handles = std::collections::BTreeSet::new();
    for card in full {
        for target in card["links"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if target.contains('~') && !known(target) {
                handles.insert(target.to_owned());
            }
        }
    }
    if handles.is_empty() {
        return Ok(HashMap::new());
    }
    let view = zt.list_links_for(&handles.iter().cloned().collect::<Vec<_>>(), Some(revision))?;
    if &view["archive_identity"] != identity {
        bail!("incomplete audit inputs: changing view across Link archive identities");
    }
    let mut promoted = HashMap::new();
    for link in view["links"].as_array().context("incomplete audit handle resolution")? {
        let (Some(spelling), Some(address)) = (link["target"].as_str(), link["target_address"].as_str()) else { continue };
        if handles.contains(spelling) && known(address) {
            promoted.insert(spelling.to_owned(), address.to_owned());
        }
    }
    Ok(promoted)
}

fn str_list(value: &Value) -> Vec<String> {
    ps_items(value).iter().map(s).collect()
}

/// The authored Link targets of one Card that a reasoning count reads: every target except a
/// source place and a Term use (S16, #158; design 10.2). A Term use is named apart in
/// `term_use_targets`, so a vocabulary reference never counts as a plain reference or a reasoning edge.
fn reasoning_links(card: &Value, books: &HashSet<String>) -> Vec<String> {
    let terms = str_list(&card["term_use_targets"]);
    str_list(&card["links"])
        .into_iter()
        .filter(|target| !book_of::source_target(target, books))
        .filter(|target| !is_in(target, &terms))
        .collect()
}

#[cfg(test)]
mod reasoning_tests {
    use super::*;
    use serde_json::json;

    /// S16-AC03 (#158): the audit's reasoning count leaves out a Term use and a source place, and
    /// still reads an ordinary Link to another Card.
    #[test]
    fn a_reasoning_count_reads_no_term_use_and_no_source_place() {
        let books: HashSet<String> = ["Hart1995".to_string()].into_iter().collect();
        let card = json!({
            "address": "6/1", "links": ["2/1|a", "Hart1995/2", "6/9", "6/9"],
            "kinds": {"6/9": "rests-on"}, "term_use_targets": ["2/1|a"]
        });
        assert_eq!(reasoning_links(&card, &books), ["6/9", "6/9"]);
        let term_only = json!({
            "address": "6/2", "links": ["2/1|a", "Hart1995"], "kinds": {}, "term_use_targets": ["2/1|a"]
        });
        assert_eq!(
            reasoning_links(&term_only, &books),
            Vec::<String>::new(),
            "a Term use is no plain reference"
        );
    }
}

/// The entries one model is checked as: its head, then each part with its facet and its line in the build
/// order. Every entry is a Model Card (`type: model`), so zt-check holds it to the Model Card limits (twice the
/// base, rule version 6). atkinson2015lectures (2026-11-02): the head entry carried no type and a null facet, so
/// zt-check measured 188 Model Card heads against the base R2 limit of 40 characters and the audit reported 259
/// sentence-length faults that the archive's own write gate passes.
fn model_check_entries(m: &Value) -> Vec<Value> {
    let mut line: HashMap<String, Value> = HashMap::new();
    for o in ps_items(&m["build"]["order"]) {
        line.insert(ci(&field(&o, "address")), json!(field(&o, "line")));
    }
    let head = &m["head"];
    let mut entries = vec![json!({ "address": field(head, "address"), "type": "model", "title": field(head, "title"), "body": field(head, "body"), "facet": null, "line": "head" })];
    for part in ps_items(&m["parts"]) {
        let a = field(&part, "address");
        entries.push(json!({
            "address": a, "type": "model", "title": field(&part, "title"), "body": field(&part, "body"), "facet": field(&part, "facet"),
            "line": line.get(&ci(&a)).cloned().unwrap_or(Value::Null)
        }));
    }
    entries
}

#[cfg(test)]
mod model_entry_tests {
    use super::*;

    #[test]
    fn every_model_entry_is_checked_as_a_model_card() {
        let m = json!({
            "head": {"address": "K/9|a", "title": "模型", "body": "问题：一句话。"},
            "parts": [{"address": "K/9|a|a", "title": "设定", "body": "设定。", "facet": "设定"}],
            "build": {"order": [{"address": "K/9|a|a", "line": 3}]},
        });
        let entries = model_check_entries(&m);
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e["type"] == "model"), "{entries:?}");
        assert_eq!(entries[0]["line"], "head");
        assert_eq!(entries[1]["facet"], "设定");
        assert_eq!(entries[1]["line"], "3");
    }
}

/// What `run` returns: the progress lines and the summary.
pub struct Outcome {
    pub summary: Value,
}

/// The audit run inside another step (the skeleton apply, the finalization's final audit), reading
/// again while the archive revision changes under it, as the `audit` tool itself does
/// (util::CHANGING_VIEW_WAITS). hickey2012wine (2026-11-11): a second digest ran beside it, its writes
/// changed the revision during the read, and the skeleton apply failed with nothing written.
pub fn run_rereading(zt: &mut Zt, p: &Params, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    run_rereading_in_staging(zt, p, Path::new(&p.out), None, host)
}

pub(crate) fn run_rereading_in_staging(zt: &mut Zt, p: &Params, staging: &Path, retained: Option<&RetainedBookComputation>, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    run_rereading_with(&util::CHANGING_VIEW_WAITS, |s| std::thread::sleep(std::time::Duration::from_secs(s)), || {
        run_in_staging(zt, p, staging, AuditProfile::BookValidation, retained, host)
    })
}

fn run_rereading_with<T>(waits: &[u64], sleep: impl FnMut(u64), step: impl FnMut() -> Result<T>) -> Result<T> {
    util::retry_changing_view(true, waits, sleep, step)
}

pub(crate) fn unknown_tool(message: &str, tool: &str) -> bool {
    let message = message.trim();
    let message = message.strip_prefix("zt: ").unwrap_or(message).to_ascii_lowercase();
    let Some(name) = message.strip_prefix("unknown tool") else { return false };
    let name = name.trim_start_matches(':').trim().trim_matches(['`', '\'', '"']);
    name.is_empty() || name == tool
}

fn model_reply_value(mut reply: Value) -> Result<Value> {
    if let Some(value) = reply.pointer_mut("/result/structuredContent").filter(|v| !v.is_null()) {
        return Ok(value.take());
    }
    reply_json(&reply).context("model reply is not JSON")
}

fn validate_model(at: &str, model: &Value) -> Result<()> {
    if model["head"]["address"].as_str() != Some(at) || !model["parts"].is_array() || !model["build"].is_object() {
        bail!("incomplete model `{at}`: missing head, parts or build");
    }
    Ok(())
}

pub(crate) fn read_models_individually(
    heads: &[&str],
    request: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Vec<Value>> {
    heads.iter().map(|&at| {
        let reply = request("get_model", json!({"at": at}))
            .with_context(|| format!("incomplete model `{at}`"))?;
        if let Some(message) = reply_error(&reply) {
            bail!("incomplete model `{at}`: {message}");
        }
        let model = model_reply_value(reply).with_context(|| format!("incomplete model `{at}`"))?;
        validate_model(at, &model)?;
        Ok(model)
    }).collect()
}

/// One tree's ordered model contexts, with smaller requests if the reply hits the read limit.
/// `None` means a stand-in explicitly reported that it lacks the bulk tool.
pub(crate) fn read_tree_models(
    tree: &str,
    heads: &[&str],
    max_heads: usize,
    revision: Option<u64>,
    allow_legacy: bool,
    request: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Option<Vec<Value>>> {
    read_tree_models_at(tree, heads, max_heads, revision, None, allow_legacy, request)
}

fn read_tree_models_at(
    tree: &str,
    heads: &[&str],
    max_heads: usize,
    mut revision: Option<u64>,
    identity: Option<&Value>,
    allow_legacy: bool,
    request: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Option<Vec<Value>>> {
    let mut models = Vec::with_capacity(heads.len());
    let mut width = max_heads.max(1);
    while models.len() < heads.len() {
        let start = models.len();
        let chunk = &heads[start..(start + width).min(heads.len())];
        let reply = request("get_tree_models", json!({"tree": tree, "heads": chunk}))
            .with_context(|| format!("get_tree_models for `{tree}`"))?;
        if let Some(message) = reply_error(&reply) {
            let fault = model_reply_value(reply).unwrap_or(Value::Null);
            let message = fault["error"].as_str().unwrap_or(&message);
            if allow_legacy && start == 0 && unknown_tool(message, "get_tree_models") {
                return Ok(None);
            }
            if fault["code"] == "read_limit" && chunk.len() > 1 {
                width = chunk.len() / 2;
                continue;
            }
            bail!("get_tree_models for `{tree}`: {message}");
        }

        let mut view = model_reply_value(reply)?;
        let observed = view["archive_revision"].as_u64()
            .with_context(|| format!("get_tree_models for `{tree}` omitted archive_revision"))?;
        if *revision.get_or_insert(observed) != observed {
            bail!("get_tree_models for `{tree}`: changing view across archive revisions");
        }
        if let Some(expected) = identity
            && !expected.is_null() && &view["archive_identity"] != expected
        {
            bail!("get_tree_models for `{tree}`: changing view across archive identities");
        }
        if let Some(at) = view["missing"].as_array().and_then(|missing| missing.first()) {
            bail!("incomplete model {at}: get_tree_models did not find the requested head");
        }
        if view["complete"] == false {
            bail!("get_tree_models for `{tree}` returned an incomplete view");
        }
        let rows = view.get_mut("models").and_then(Value::as_array_mut)
            .with_context(|| format!("get_tree_models for `{tree}` omitted models"))?;
        if rows.len() != chunk.len() {
            bail!("get_tree_models for `{tree}` returned {} models for {} heads", rows.len(), chunk.len());
        }
        for (&at, model) in chunk.iter().zip(rows.drain(..)) {
            validate_model(at, &model)?;
            models.push(model);
        }
    }
    Ok(Some(models))
}

fn read_audit_models(
    heads: &[&str],
    revision: u64,
    identity: &Value,
    allow_legacy: bool,
    mut request: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Vec<Value>> {
    const MAX_HEADS: usize = 256;
    let mut groups: Vec<(&str, Vec<(usize, &str)>)> = Vec::new();
    let mut tree_indices = HashMap::new();
    for (index, &at) in heads.iter().enumerate() {
        let tree = at.split('/').next().unwrap_or(at);
        let group = *tree_indices.entry(tree).or_insert_with(|| {
            groups.push((tree, Vec::new()));
            groups.len() - 1
        });
        groups[group].1.push((index, at));
    }

    let mut models = vec![Value::Null; heads.len()];
    for (tree, group) in groups {
        let tree_heads: Vec<&str> = group.iter().map(|&(_, at)| at).collect();
        let label = if tree_heads.len() == 1 {
            format!("incomplete audit model `{}`", tree_heads[0])
        } else {
            format!("incomplete audit model read for `{tree}`")
        };
        let Some(reports) = read_tree_models_at(tree, &tree_heads, MAX_HEADS, Some(revision), Some(identity), allow_legacy, &mut request)
            .with_context(|| label.clone())?
        else {
            return read_models_individually(heads, &mut |tool, args| {
                let reply = request(tool, args)?;
                if reply_error(&reply).is_none() {
                    let model = model_reply_value(reply.clone())?;
                    if (!identity.is_null() && &model["archive_identity"] != identity)
                        || (!model["archive_revision"].is_null() && model["archive_revision"].as_u64() != Some(revision))
                    {
                        bail!("get_model: changing view across archive revisions or identities");
                    }
                }
                Ok(reply)
            })
                .with_context(|| if heads.len() == 1 {
                    format!("incomplete audit model `{}`", heads[0])
                } else {
                    "incomplete audit model read".to_string()
                });
        };
        for ((index, _), report) in group.into_iter().zip(reports) {
            models[index] = report;
        }
    }
    Ok(models)
}

/// The audit; `host` prints a progress line (Write-Host).
fn declared_orphan_targets(p: &Params) -> Result<Vec<String>> {
    if p.orphan_targets.is_empty() {
        return Ok(Vec::new());
    }
    if p.citation_key.is_empty() {
        bail!("OrphanTargets requires one CitationKey");
    }
    let text = util::read_text(&p.orphan_targets)
        .context("incomplete declared orphan target scope")?;
    Ok(text.lines().map(str::trim).filter(|at| !at.is_empty()).map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>().into_iter().collect())
}

fn flatten_title_rows(trees: &mut [Value]) -> (Vec<Value>, HashMap<String, usize>) {
    let rows: Vec<Value> = trees.iter_mut().flat_map(|tree| {
        tree["cards"].take().as_array_mut().map(std::mem::take).into_iter().flatten()
    }).collect();
    let positions = rows.iter().enumerate()
        .map(|(i, row)| (field(row, "address"), i)).collect();
    (rows, positions)
}

#[derive(Default)]
struct WorkspaceFacts {
    structure_candidates: Vec<Value>,
    prose_structure_addresses: Vec<String>,
    named_term_addresses: Vec<String>,
    cited_list_addresses: Vec<String>,
    unattributed_inbound: Map<String, Value>,
}

const CLASSIFICATION_MARKERS: [(&str, &str); 3] = [
    ("excerpt", "本卡是《》的结构卡"),
    ("term", "x"),
    ("body", "| 编号 | 文献 |"),
];

#[derive(Default)]
struct WorkspaceProjection {
    // Keep raw titles in the catalogue and bake only the rows with workspace facts.
    global_rows: HashMap<usize, Value>,
    structure_by_index: HashMap<usize, Map<String, Value>>,
    markers_by_index: HashMap<usize, [bool; 3]>,
    unattributed_inbound: Map<String, Value>,
    inbound_spellings: HashMap<String, Vec<String>>,
    classification: OnceCell<WorkspaceClassification>,
}

struct WorkspaceClassification {
    index: RefCell<book_of::BookIndex>,
    register_parts: HashSet<String>,
    literature: HashSet<String>,
    anchors: HashMap<String, usize>,
    certificate_anchors: HashMap<String, usize>,
    tallies: WorkspaceTallies,
    eligible: usize,
    eligible_by_bucket: HashMap<String, usize>,
}

struct ScopedBookIndex<'a> {
    index: RefMut<'a, book_of::BookIndex>,
    replaced: Vec<(String, String)>,
    peers: usize,
    anchors: &'a HashMap<String, usize>,
    tallies: WorkspaceTallies,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct WorkspaceTallies {
    agent_count: usize,
    unattributed_count: usize,
    category_tallies: BTreeMap<String, usize>,
    unattributed_tallies: BTreeMap<String, usize>,
}

impl WorkspaceTallies {
    fn add(&mut self, category: &str, unattributed: bool) {
        self.agent_count += 1;
        *self.category_tallies.entry(category.to_owned()).or_default() += 1;
        if unattributed {
            self.unattributed_count += 1;
            *self.unattributed_tallies.entry(category.to_owned()).or_default() += 1;
        }
    }

    fn reclassify(&mut self, before: &str, after: &str, unattributed: bool) {
        fn change(tally: &mut BTreeMap<String, usize>, before: &str, after: &str) {
            if let Some(count) = tally.get_mut(before) {
                *count -= 1;
                if *count == 0 {
                    tally.remove(before);
                }
            }
            *tally.entry(after.to_owned()).or_default() += 1;
        }
        change(&mut self.category_tallies, before, after);
        if unattributed {
            change(&mut self.unattributed_tallies, before, after);
        }
    }

    fn render(counts: &BTreeMap<String, usize>) -> Value {
        let mut groups: Vec<_> = counts.iter().map(|(name, &count)| (name.clone(), count)).collect();
        groups.sort_by(|a, b| culture_cmp(&a.0, &b.0));
        tally_groups(groups)
    }
}

struct CatalogueView<'a> {
    rows: &'a [Value],
    ordinals: &'a CatalogueOrdinals,
    workspace: &'a WorkspaceProjection,
    overrides: &'a HashMap<usize, Value>,
}

impl<'a> CatalogueView<'a> {
    fn at(&self, i: usize) -> &'a Value {
        self.overrides.get(&i).or_else(|| self.workspace.global_rows.get(&i)).unwrap_or(&self.rows[i])
    }

    fn get(&self, address: &str) -> Option<&'a Value> {
        self.ordinals.positions.get(address).map(|&i| self.at(i))
    }

    fn measure_rows(&self, register: &Value, full: &[Value]) -> Vec<&'a Value> {
        let folded = |at: &str| self.ordinals.folded_positions.get(&ci(at)).copied();
        let mut slots: BTreeSet<_> = self.overrides.keys().copied().collect();
        // P8 follows at most two kinded hops from the register's entry targets.
        let mut frontier: BTreeSet<_> = ps::list(&register["entries"]).into_iter()
            .flat_map(|entry| ps::list(&entry["targets"]))
            .filter_map(|target| target["address"].as_str().and_then(folded)).collect();
        for _ in 0..2 {
            slots.extend(frontier.iter().copied());
            frontier = frontier.into_iter().filter_map(|i| self.at(i)["kinds"].as_object())
                .flat_map(|kinds| kinds.keys()).filter_map(|target| folded(target)).collect();
        }
        slots.extend(frontier);
        // P14 needs the destinations of human-authored links and one unread human row
        // to preserve its completeness test. Its population counts come from the base.
        let mut human_read = HashSet::new();
        for card in full.iter().filter(|card| card["workspace"] == "human") {
            if let Some(i) = card["address"].as_str().and_then(|at| self.ordinals.positions.get(at)) {
                human_read.insert(*i);
            }
            slots.extend(str_list(&card["links"]).iter().filter_map(|at| folded(at)));
        }
        slots.extend(self.ordinals.human_members.iter().find(|i| !human_read.contains(*i)).copied());
        slots.into_iter().map(|i| self.at(i)).collect()
    }

    fn apply_measure_totals(&self, baseline: &mut Value) {
        let human = self.ordinals.human_members.len();
        let measure = &mut baseline["measures"]["P14"];
        measure["values"]["value"] = json!(human);
        measure["values"]["denominator"] = json!((!self.rows.is_empty()).then_some(self.rows.len()));
        measure["human_cards"] = json!(human);
        if let Some(row) = baseline.pointer_mut("/comparison/measures/P14") {
            row["current"] = json!(human);
        }
    }
}

impl Drop for ScopedBookIndex<'_> {
    fn drop(&mut self) {
        for (address, category) in self.replaced.drain(..) {
            self.index.category.insert(address, category);
        }
    }
}

impl WorkspaceFacts {
    fn take_from(view: &mut Value) -> Result<Self> {
        fn addresses(view: &mut Value, name: &str) -> Result<Vec<String>> {
            serde_json::from_value(view[name].take())
                .with_context(|| format!("incomplete audit edge view: {name}"))
        }
        Ok(Self {
            structure_candidates: std::mem::take(view["structure_candidates"].as_array_mut()
                .context("incomplete audit edge view: structure_candidates")?),
            prose_structure_addresses: addresses(view, "prose_structure_addresses")?,
            named_term_addresses: addresses(view, "named_term_addresses")?,
            cited_list_addresses: addresses(view, "cited_list_addresses")?,
            unattributed_inbound: std::mem::take(view["unattributed_inbound"].as_object_mut()
                .context("incomplete audit edge view: unattributed_inbound")?),
        })
    }

    fn bake(self, base_rows: &[Value], positions: &HashMap<String, usize>) -> Result<WorkspaceProjection> {
        let mut projection = WorkspaceProjection {
            unattributed_inbound: self.unattributed_inbound,
            ..WorkspaceProjection::default()
        };
        for target in projection.unattributed_inbound.keys() {
            projection.inbound_spellings.entry(ci(target)).or_default().push(target.clone());
        }
        for candidate in self.structure_candidates {
            let at = field(&candidate, "address");
            let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
            let Value::Object(fields) = candidate else { bail!("incomplete audit endpoint metadata") };
            projection.structure_by_index.entry(i).or_default().extend(fields);
        }
        for (marker, addresses) in [self.prose_structure_addresses, self.named_term_addresses, self.cited_list_addresses]
            .into_iter().enumerate()
        {
            for at in addresses {
                let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
                projection.markers_by_index.entry(i).or_default()[marker] = true;
            }
        }
        for &i in projection.structure_by_index.keys().chain(projection.markers_by_index.keys()) {
            if !projection.global_rows.contains_key(&i) {
                let mut row = base_rows[i].clone();
                projection.apply_layers(i, &mut row, true);
                projection.global_rows.insert(i, row);
            }
        }
        Ok(projection)
    }
}

impl WorkspaceProjection {
    fn book_index<'a>(&'a self, trees: &[Value], base_rows: &[Value], positions: &HashMap<String, usize>, overrides: &HashMap<usize, Value>,
        register_parts: &HashSet<String>, book: &str) -> Option<ScopedBookIndex<'a>> {
        let base_at = |i: usize| self.global_rows.get(&i).unwrap_or(&base_rows[i]);
        // Scoped metadata and prose may change a category, but the cached census
        // requires the same filing, ownership and Literature roots.
        if overrides.iter().any(|(&i, overlay)| {
            let base = base_at(i);
            ["address", "tree", "workspace"].iter().any(|key| overlay[*key] != base[*key])
                || (overlay["kind"] == "literature") != (base["kind"] == "literature")
        }) {
            return None;
        }
        let cached = self.classification.get_or_init(|| {
            let _timing = crate::zt::timing("audit.workspace-index");
            let graph: Vec<_> = (0..base_rows.len()).map(&base_at).collect();
            let index = book_of::book_index_with_parts(trees, &graph, register_parts);
            let literature: HashSet<_> = trees.iter().filter(|tree| tree["kind"] == "literature")
                .map(|tree| field(tree, "tree")).collect();
            static ANCHOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/]+/\d+$").unwrap());
            let mut anchors = HashMap::new();
            let certificate_anchors = certificate_anchor_counts(&graph);
            let mut tallies = WorkspaceTallies::default();
            let mut eligible = 0;
            let mut eligible_by_bucket = HashMap::new();
            for card in graph {
                let at = card["address"].as_str().unwrap_or_default();
                let tree = card["tree"].as_str().unwrap_or_default();
                if literature.contains(tree) && ANCHOR.is_match(at) {
                    *anchors.entry(tree.to_owned()).or_default() += 1;
                }
                if card["workspace"] == "agent" {
                    tallies.add(index.category.get(at).map(String::as_str).unwrap_or_default(), !index.book_of.contains_key(at));
                }
                if bridge_eligible(card, index.category.get(at).map(String::as_str)) {
                    eligible += 1;
                    *eligible_by_bucket.entry(bridge_bucket(&index, card).to_owned()).or_default() += 1;
                }
            }
            WorkspaceClassification { index: RefCell::new(index), register_parts: register_parts.clone(),
                literature, anchors, certificate_anchors, tallies, eligible, eligible_by_bucket }
        });
        let mut scope = ScopedBookIndex { index: cached.index.borrow_mut(), replaced: Vec::new(),
            anchors: &cached.certificate_anchors, tallies: cached.tallies.clone(),
            peers: cached.eligible - cached.eligible_by_bucket.get(book).copied().unwrap_or_default() };
        let register_overrides = cached.register_parts.symmetric_difference(register_parts)
            .filter_map(|at| positions.get(at).copied())
            .filter(|i| !overrides.contains_key(i))
            .map(|i| (i, base_at(i)));
        for (i, row) in overrides.iter().map(|(&i, row)| (i, row)).chain(register_overrides) {
            let at = row["address"].as_str().unwrap_or_default();
            let category = zt_check::graph::category_with_parts(row, &cached.literature, &cached.anchors, register_parts);
            let old = scope.index.category.get(at).map(String::as_str);
            if bridge_bucket(&scope.index, row) != book {
                scope.peers += bridge_eligible(row, Some(&category)) as usize;
                scope.peers -= bridge_eligible(base_at(i), old) as usize;
            }
            if old != Some(category.as_str())
                && let Some(current) = scope.index.category.get_mut(at)
            {
                let before = std::mem::replace(current, category);
                if row["workspace"] == "agent" {
                    scope.tallies.reclassify(&before, &scope.index.category[at], !scope.index.book_of.contains_key(at));
                }
                scope.replaced.push((at.to_owned(), before));
            }
        }
        Some(scope)
    }

    fn apply_layers(&self, i: usize, row: &mut Value, include_markers: bool) {
        if let Some(fields) = self.structure_by_index.get(&i) {
            for (key, value) in fields {
                row[key] = value.clone();
            }
        }
        if include_markers && let Some(markers) = self.markers_by_index.get(&i) {
            for ((key, marker), present) in CLASSIFICATION_MARKERS.into_iter().zip(markers) {
                if *present {
                    row[key] = json!(marker);
                }
            }
        }
    }

    fn graph_rows<'a>(&'a self, base_rows: &'a [Value], overrides: &'a HashMap<usize, Value>) -> Vec<&'a Value> {
        let mut rows: Vec<&Value> = base_rows.iter().collect();
        for (&i, row) in self.global_rows.iter().chain(overrides) {
            rows[i] = row;
        }
        rows
    }
}

/// Rebuild just the incident endpoints and full Cards from raw titles. This keeps
/// endpoint fields before the workspace layers and excludes markers on full Cards.
fn scoped_graph(base_rows: &[Value], positions: &HashMap<String, usize>, full: &[Value],
    external_endpoints: &[Value], workspace: &WorkspaceProjection) -> Result<HashMap<usize, Value>> {
    let mut overrides = HashMap::new();
    for endpoint in external_endpoints {
        let at = field(endpoint, "address");
        let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
        let row = overrides.entry(i).or_insert_with(|| base_rows[i].clone());
        for (key, value) in endpoint.as_object().context("incomplete audit endpoint metadata")? {
            row[key] = value.clone();
        }
    }
    let full_addresses: HashSet<&str> = full.iter().filter_map(|card| card["address"].as_str()).collect();
    for (&i, row) in &mut overrides {
        let in_full_read = base_rows[i]["address"].as_str().is_some_and(|at| full_addresses.contains(at));
        workspace.apply_layers(i, row, !in_full_read);
    }
    // The index needs classification inputs only. The body projections stay in
    // their ordered read for language checks, source evidence and sidecars.
    for card in full {
        let at = field(card, "address");
        let i = *positions.get(&at).with_context(|| format!("incomplete audit catalogue for `{at}`"))?;
        let row = overrides.entry(i).or_insert_with(|| {
            let mut row = base_rows[i].clone();
            workspace.apply_layers(i, &mut row, false);
            row
        });
        for key in ["kind", "type", "term", "facet", "title", "edge", "parent", "tree", "workspace",
            "excerpt", "restatement", "links", "kinds"] {
            if let Some(value) = card.get(key) {
                row[key] = value.clone();
            }
        }
        // The shared classifier also reads these two roles from prose.
        if card["type"] == "cited" || row["restatement"].is_null() {
            row["body"] = card["body"].clone();
        }
    }
    Ok(overrides)
}

fn run_in_staging(zt: &mut Zt, p: &Params, staging: &Path, profile: AuditProfile, retained: Option<&RetainedBookComputation>, host: &mut dyn FnMut(&str)) -> Result<Outcome> {
    let out_dir = p.out.clone();
    std::fs::create_dir_all(&out_dir)?;
    let sw = Instant::now();
    let secs = |sw: &Instant| ps_int(sw.elapsed().as_secs_f64());

    // The empty read also publishes the running service's check contract: the rules, policy,
    // limits, stage and capabilities that would decide a write (S26, #169, R0441).
    let contract_view = zt.archive_view().context("incomplete audit archive identity")?;
    let revision = contract_view["archive_revision"]
        .as_u64()
        .context("incomplete audit archive revision")?;
    let gate = contract_view["check_contract"].clone();
    if !gate.is_object() {
        bail!("incomplete audit check contract");
    }
    // #94 S01: the archive's own identity, so a report names the archive it measured and a
    // later comparison can refuse a baseline from another one.
    let identity = contract_view["archive_identity"].clone();
    let scoped = !p.citation_key.is_empty();
    let internal = profile == AuditProfile::BookValidation;
    if internal && !scoped {
        bail!("-Profile book-validation requires -CitationKey");
    }
    let scope_mode = if zt_check::mcp::scope::literature_only() { "literature" } else { "open" };
    let cache_key = GlobalAuditKey {
        archive_identity: identity.clone(),
        archive_revision: revision,
        check_contract: gate.clone(),
        scope_mode: scope_mode.into(),
        reset_gen: contract_view["reset_gen"].clone(),
    };
    let cached = scoped.then(|| global_snapshot(&cache_key)).flatten();
    let _t_global = cached.is_none().then(|| crate::zt::timing("audit.global"));
    let mut cold = SharedWorkspaceBase::default();
    let (all_trees, base_rows, ordinals) = if let Some(snapshot) = &cached {
        (&snapshot.all_trees, &snapshot.base_rows, &snapshot.catalogue)
    } else {
        cold.all_trees = crate::snapshot::read_title_trees(zt)?;
        for tree in &mut cold.all_trees {
            if tree["archive_revision"].as_u64() != Some(revision) {
                bail!("incomplete audit inputs: changing title view");
            }
            let rows = ps::list(&tree["cards"]);
            let count = rows.len();
            let title = rows.iter().find(|card| field(card,"edge")=="root")
                .context("incomplete audit catalogue: missing tree root")?["title"].clone();
            tree["count"] = json!(count);
            tree["title"] = title;
        }
        if scoped {
            let (rows, positions) = flatten_title_rows(&mut cold.all_trees);
            cold.catalogue = CatalogueOrdinals::new(&rows, positions);
            cold.base_rows = rows;
        }
        (&cold.all_trees, &cold.base_rows, &cold.catalogue)
    };
    let positions = &ordinals.positions;
    let trees: Vec<Value> = all_trees.iter().filter(|t| t["workspace"] == "agent")
        .map(|t| json!({"tree": t["tree"], "kind": t["kind"], "title": t["title"], "count": t["count"]}))
        .collect();
    let all_books: Vec<String> = trees.iter().filter(|t| eq(&field(t, "kind"), "literature")).map(|t| field(t, "tree")).collect();
    let mut books = all_books.clone();
    if scoped {
        if !books.contains(&p.citation_key) {
            bail!("no agent Literature tree `{}`", p.citation_key);
        }
        books = vec![p.citation_key.clone()];
    }
    let tree_info: HashMap<String, &Value> = trees.iter().map(|t| (ci(&field(t, "tree")), t)).collect();
    let topic_trees: Vec<String> = trees.iter().filter(|t| eq(&field(t, "kind"), "topic")).map(|t| field(t, "tree")).collect();
    let (register, hubs, hub_reports, broken) = if let Some(snapshot) = &cached {
        (&snapshot.register, &snapshot.hubs, &snapshot.hub_reports, &snapshot.broken)
    } else {
        // The register's `词条分册` declaration identifies navigation Cards (§8.5, D188).
        cold.register = read_register(zt)?;
        (cold.hubs, cold.hub_reports, cold.broken) = read_hubs_and_broken(zt)?;
        (&cold.register, &cold.hubs, &cold.hub_reports, &cold.broken)
    };
    drop(_t_global);

    let _t_book = scoped.then(|| crate::zt::timing("audit.book"));
    let extra_addresses = declared_orphan_targets(p)?;
    let mut addresses: Vec<String> = if scoped {
        ordinals.members(&p.citation_key).iter().map(|&i| &base_rows[i])
            .filter(|card| card["tree"] == p.citation_key).map(|card| field(card, "address")).collect()
    } else {
        all_trees.iter().flat_map(|tree| ps::list(&tree["cards"]))
            .map(|card| field(card, "address")).collect()
    };
    if !extra_addresses.is_empty() {
        for at in &extra_addresses {
            let i = *positions.get(at).with_context(|| format!("incomplete orphan target `{at}`"))?;
            let card = &base_rows[i];
            if card["workspace"] != "agent" {
                bail!("orphan target `{at}` must be an agent Card");
            }
            let tree = field(card, "tree");
            if tree != p.citation_key {
                if all_books.contains(&tree) {
                    bail!("orphan target `{at}` belongs to another Literature tree");
                }
                addresses.push(at.clone());
            }
        }
    }
    let (read, graph_identity) = zt.cards_with_identity(&addresses, "text")?;
    if read.archive_revision != revision || graph_identity.as_ref() != Some(&identity) {
        bail!("incomplete audit inputs: changing graph view");
    }
    let mut returned_workspace = None;
    let edge_view = if scoped {
        let mut args = json!({"tree": p.citation_key, "extra_addresses": extra_addresses});
        if cached.is_some() {
            args["include_workspace_facts"] = json!(false);
        }
        let mut view = zt.call("book_audit_edges", args)?;
        if view["archive_revision"].as_u64() != Some(revision) || view["archive_identity"] != identity {
            return Err(anyhow::anyhow!("changing view across archive revisions or identities")
                .context("incomplete audit inputs: changing edge view"));
        }
        if view["tree"] != p.citation_key || !view["edges"].is_array() || !view["external_endpoints"].is_array() {
            bail!("incomplete audit edge view");
        }
        if view["workspace_facts_omitted"] == true {
            if cached.is_none() {
                bail!("incomplete audit edge view: workspace facts omitted without a snapshot");
            }
        } else {
            let workspace = WorkspaceFacts::take_from(&mut view)?.bake(base_rows, positions)?;
            if cached.is_some() {
                // Older servers and stand-ins can answer with a complete workspace projection.
                returned_workspace = Some(workspace);
            } else {
                cold.workspace = workspace;
            }
        }
        Some(view)
    } else {
        None
    };
    let graph_complete = true;
    let mut full_cards = read.cards;
    for card in &mut full_cards {
        card["parent"] = card["parent_address"].clone();
    }
    let read_trees = if scoped {
        full_cards.iter().filter_map(|card| card["tree"].as_str()).collect::<HashSet<_>>().len()
    } else {
        trees.len()
    };
    let read_cards = full_cards.iter().filter(|c| c["workspace"] == "agent").count();
    host(&format!("read {read_cards} Cards in {read_trees} trees ({} s)", secs(&sw)));

    let workspace_projection = returned_workspace.as_ref().unwrap_or_else(|| {
        cached.as_deref().map_or(&cold.workspace, |snapshot| &snapshot.workspace)
    });
    let register_parts: HashSet<String> = ps_items(&register["parts"])
        .iter()
        .filter(|part| field(part, "place") == "ok")
        .map(|part| field(part, "address"))
        .filter(|address| !address.is_empty())
        .collect();
    let overrides = edge_view.as_ref().map(|view| {
        let external_endpoints = view["external_endpoints"].as_array().context("incomplete audit external endpoints")?;
        scoped_graph(base_rows, positions, &full_cards, external_endpoints, workspace_projection)
    }).transpose()?;
    let catalogue = overrides.as_ref().map(|rows| CatalogueView {
        rows: base_rows, ordinals, workspace: workspace_projection, overrides: rows,
    });
    let scoped_index = overrides.as_ref().and_then(|rows| {
        workspace_projection.book_index(all_trees, base_rows, positions, rows, &register_parts, &p.citation_key)
    });
    let slim = catalogue.as_ref().zip(scoped_index.as_ref()).filter(|_| internal);
    let graph: Vec<&Value> = if slim.is_some() {
        Vec::new()
    } else if let Some(overrides) = &overrides {
        workspace_projection.graph_rows(base_rows, overrides)
    } else {
        full_cards.iter().collect()
    };
    let graph_cards = graph.as_slice();
    let promoted = promoted_targets(zt, &full_cards, graph_cards, slim.map(|(view, _)| view), revision, &identity)?;
    let cards: Vec<&Value> = graph_cards.iter().copied().filter(|c| c["workspace"] == "agent").collect();
    let full_index;
    let index = if let Some(scoped_index) = &scoped_index {
        &*scoped_index.index
    } else {
        full_index = book_of::book_index_with_parts(all_trees, graph_cards, &register_parts);
        &full_index
    };
    let category_of = |at: &str| index.category.get(at).cloned().unwrap_or_default();
    let category = |c: &Value| category_of(&field(c, "address"));
    let book_of = |c: &Value| index.book_of.get(&field(c, "address")).cloned();
    let edges = edge_view.as_ref().and_then(|view| view["edges"].as_array()).map(Vec::as_slice);
    let bridge_counts = |key: &str| bridge_counts(graph_cards, edges, &promoted, index, graph_complete, key,
        catalogue.as_ref().zip(scoped_index.as_ref()).map(|(view, scope)| (view, scope.peers)));

    let mut scope: Vec<&Value> = full_cards.iter().filter(|c| book_of(c).is_some_and(|b| is_in(&b, &books))).collect();
    let unattributed: Vec<&Value> = cards.iter().copied().filter(|c| book_of(c).is_none()).collect();
    if !scoped {
        scope.extend(unattributed.iter().copied());
    }
    // I6 compares non-Literature Idea titles throughout the Workspace.
    let (title_context, title_rows) = if scope.iter().any(|card| {
        category(card) == "idea" && zt_check::text::literature_tree(&field(card, "tree")).is_none()
    }) {
        let title_row = |card: &Value| json!({
            "address": card["address"], "title": card["title"], "workspace": card["workspace"],
            "restatement": card["restatement"] == true,
        });
        let title_rows: Vec<_> = if let Some((view, _)) = slim {
            // I6 requires the complete title projection when the selected key is outside its grammar.
            (0..view.rows.len()).map(|i| title_row(view.at(i))).collect()
        } else if scoped {
            graph_cards.iter().copied().map(title_row).collect()
        } else {
            all_trees.iter().flat_map(|tree| ps::list(&tree["cards"])).map(title_row).collect()
        };
        (TitleContext::from_titles(&title_rows), title_rows)
    } else {
        (TitleContext::default(), Vec::new())
    };
    let title_context = Arc::new(title_context);

    // Complete model contexts are required only for the requested report scope.
    let heads: Vec<&Value> = if p.skip_models { Vec::new() } else { scope.iter().copied().filter(|c| eq(&category(c), "model")).collect() };
    let head_addresses = heads.iter()
        .map(|head| head["address"].as_str().context("incomplete audit model: missing address"))
        .collect::<Result<Vec<_>>>()?;
    let structures = read_audit_models(&head_addresses, revision, &identity, crate::zt::service_program().is_none(), |tool, args| {
        zt.request(tool, args)
    }).context("incomplete audit model read")?;
    let model_dependencies = if scoped && !p.skip_models {
        read_model_dependencies(zt, &structures, &full_cards, revision, &identity)?
    } else {
        None
    };
    drop(_t_book);
    // address (case ignored) -> (title, body)
    let mut bodies: HashMap<String, (String, String)> = HashMap::new();
    let mut facets: HashMap<String, String> = HashMap::new();
    for m in &structures {
        if truthy(&m["head"]) {
            bodies.insert(ci(&field(&m["head"], "address")), (field(&m["head"], "title"), field(&m["head"], "body")));
        }
        for part in ps_items(&m["parts"]) {
            bodies.insert(ci(&field(&part, "address")), (field(&part, "title"), field(&part, "body")));
            facets.insert(ci(&field(&part, "address")), field(&part, "facet"));
        }
    }
    let missing: Vec<&Value> = scope
        .iter()
        .copied()
        .filter(|c| !bodies.contains_key(&ci(&field(c, "address"))) && !(p.skip_models && is_in(&category(c), &["model", "part"])))
        .collect();
    let unread: Vec<String> = Vec::new();
    for card in missing {
        bodies.insert(ci(&field(card,"address")),(field(card,"title"),field(card,"body")));
    }
    host(&format!("read {} bodies, {} models ({} s)", bodies.len(), structures.len(), secs(&sw)));

    // --- Card language: the in-process zt-check JSON evaluator ---
    let limits = Limits {
        max_sentences: p.max_sentences,
        max_chars: p.max_chars,
        max_steps: p.max_steps,
        ..Limits::default()
    };
    let mut in_model: HashSet<String> = HashSet::new();
    let mut model_entries = Vec::new();
    for m in &structures {
        if !truthy(&m["head"]) {
            continue;
        }
        let entries = model_check_entries(m);
        for entry in &entries {
            in_model.insert(ci(&field(entry, "address")));
        }
        model_entries.push((entries, field(&m["build"], "setting"), field(m, "level")));
    }
    // The link graph of the Workspace: who links each Card, and how many Idea Cards link it with a kind word.
    let mut inbound_from: HashMap<String, Vec<String>> = HashMap::new();
    let mut kinded_from: HashMap<String, i64> = HashMap::new();
    for c in &full_cards {
        let source = field(c, "address");
        let kinded = ps::keys(&c["kinds"]);
        let cat = category(c);
        let mut targets = HashSet::new();
        let mut kinded_targets = HashSet::new();
        for spelling in str_list(&c["links"]) {
            let target = canonical_target(&spelling, &promoted);
            let folded = ci(target);
            if targets.insert(folded.clone()) {
                inbound_from.entry(folded.clone()).or_default().push(source.clone());
            }
            if target != source && is_in(&spelling, &kinded) && eq(&cat, "idea") && kinded_targets.insert(folded.clone()) {
                *kinded_from.entry(folded).or_default() += 1;
            }
        }
    }
    if let Some(edges) = edges {
        let full: HashSet<&str> = full_cards.iter().filter_map(|card| card["address"].as_str()).collect();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        for edge in edges {
            let source = edge["source"].as_str().context("incomplete audit edge source")?;
            let target = edge["target"].as_str().context("incomplete audit edge target")?;
            let folded = ci(target);
            if !full.contains(source) && seen.insert((folded.clone(), source.to_owned())) {
                inbound_from.entry(folded.clone()).or_default().push(source.to_owned());
                if target != source && edge["kind"].as_str().is_some_and(|kind| kind != "term")
                    && category_of(source) == "idea"
                {
                    *kinded_from.entry(folded).or_default() += 1;
                }
            }
        }
        // For other agent trees only orphan status is reported. Include every
        // authored source (even when neither end is in the selected book).
        let mut record_sources = |target: &str, sources: &Value| -> Result<()> {
            for source in sources.as_array().context("incomplete unattributed inbound list")? {
                let source = source.as_str().context("incomplete unattributed inbound source")?;
                if !full.contains(source) && seen.insert((target.to_owned(), source.to_owned())) {
                    inbound_from.entry(target.to_owned()).or_default().push(source.to_owned());
                }
            }
            Ok(())
        };
        if internal {
            let full_folded: HashSet<_> = full.iter().map(|at| ci(at)).collect();
            for target in &full_folded {
                if let Some(spellings) = workspace_projection.inbound_spellings.get(target) {
                    for spelling in spellings {
                        record_sources(target, &workspace_projection.unattributed_inbound[spelling])?;
                    }
                }
            }
        } else {
            for (target, sources) in &workspace_projection.unattributed_inbound {
                record_sources(&ci(target), sources)?;
            }
        }
        for sources in inbound_from.values_mut() {
            sources.sort_by_key(|source| positions.get(source.as_str()).copied().unwrap_or(usize::MAX));
        }
    }
    let orphaned = |c: &Value| {
        zt_check::graph::is_orphan(
            &field(c, "address"),
            &category(c),
            inbound_from
                .get(&ci(&field(c, "address")))
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        )
    };
    let orphan_targets = if p.orphan_targets.is_empty() {
        scope.clone()
    } else {
        let by_address: HashMap<String, &Value> = full_cards.iter().map(|card| (field(card, "address"), card)).collect();
        extra_addresses.iter().map(|at| by_address.get(at).copied()
            .with_context(|| format!("incomplete orphan target `{at}`")))
            .collect::<Result<Vec<_>>>()?
    };
    let orphan_entries: Vec<_> = orphan_targets
        .iter()
        .map(|c| {
            let at = ci(&field(c, "address"));
            json!({
                "address": c["address"], "workspace": c["workspace"], "category": category(c),
                "inbound": inbound_from.get(&at).map(Vec::as_slice).unwrap_or_default(),
                "inbound_kinded": kinded_from.get(&at).copied().unwrap_or(0)
            })
        })
        .collect();
    let mut orphan_check = zt_check::graph::orphan_report(&orphan_entries, revision, &[])?;
    orphan_check["changes_since"] = json!("command_start");
    // A book's term table: a Card of its Literature tree whose title starts with 术语表.
    let mut term_card: HashMap<String, String> = HashMap::new();
    let term_projection;
    let term_candidates = if let Some((view, _)) = slim {
        term_projection = ordinals.members(&p.citation_key).iter().map(|&i| view.at(i))
            .filter(|card| card["workspace"] == "agent").collect::<Vec<_>>();
        &term_projection
    } else {
        &cards
    };
    for c in term_candidates {
        let tree = field(c, "tree");
        if is_in(&tree, &all_books) && TERMS_TITLE.is_match(&field(c, "title")) && !term_card.contains_key(&ci(&tree)) {
            term_card.insert(ci(&tree), field(c, "address"));
        }
    }
    let rest: Vec<Value> = scope
        .iter()
        .filter(|c| !in_model.contains(&ci(&field(c, "address"))) && bodies.contains_key(&ci(&field(c, "address"))))
        .map(|c| {
            let a = field(c, "address");
            let (title, body) = bodies[&ci(&a)].clone();
            json!({
                "address": a, "title": title, "body": body, "card_id": c["card_id"],
                "facet": facets.get(&ci(&a)).cloned().map(Value::String).unwrap_or(Value::Null), "line": null,
                "category": category(c), "tree": field(c, "tree"), "workspace": field(c, "workspace"), "book": book_of(c).map(Value::String).unwrap_or(Value::Null),
                "parent": field(c, "parent"), "links": str_list(&c["links"]), "kinds": ps::keys(&c["kinds"]),
                // The computed Term facts a finalization round reads back (S26, #169): a changed
                // Card that is a Term list or a named Term Card is a mapping change, and the audit's
                // snapshot is the before-state the scope step compares with.
                "type": field(c, "type"), "term": c["term"].clone(),
                "term_role": c["term_role"].clone(), "term_list": c["term_list"].clone(),
                "auto_link": if eq(&category(c), "term") { json!(!crate::term_link::auto_link_off(&body)) } else { Value::Null },
                // The kinded relation of each Link, which I7 reads; the array above keeps its order.
                "relations": c["kinds"].clone(),
                "inbound": inbound_from.get(&ci(&a)).cloned().unwrap_or_default(),
                "inbound_kinded": kinded_from.get(&ci(&a)).copied().unwrap_or(0)
            })
        })
        .collect();
    // Freeze the ordered language inputs before the quote checker enriches its own copies.
    let card_entries: Vec<_> = group_by(&rest, |e| field(e, "book")).into_iter().map(|(name, group)| {
        let setting = if name.is_empty() { String::new() } else { term_card.get(&ci(&name)).cloned().unwrap_or_default() };
        (group, setting, String::new())
    }).collect();
    let term_generation = term_generation(staging);
    let term_reads = read_book_terms(zt, &books, &scope, &category, &book_of, revision, &identity)?;
    let sections = (scoped && (internal || !p.skip_models)).then(|| section_inventory(staging)).transpose()?;
    let term_labels = if sections.is_some() {
        read_authored_term_labels(zt, &term_reads, &full_cards, revision, &identity)?
    } else {
        None
    };
    // Coverage reads and overlays the frozen Card snapshot before its validator runs.
    let coverage_run = coverage_run(staging, &rest);
    let quote_inputs = AuditQuoteInputs::read(staging, &rest)?;
    let external_inputs = sections.as_ref().map(|_| external_input_digests(staging, Some(p))).transpose()?;
    let coverage_inputs = match &coverage_run {
        Ok(Some((_, inputs))) => inputs.clone(),
        Ok(None) => absent_coverage(),
        Err(_) => Value::Null,
    };
    let (classification, relations) = if sections.is_some() {
        let facts = BookGraphInputs {
            members: &full_cards, graph: graph_cards, edges: edges.unwrap_or_default(),
            broken, orphan_entries: &orphan_entries, register_parts: &register_parts,
            catalogue: slim.map(|(view, _)| view), anchors: slim.map(|(_, scope)| scope.anchors),
            index, promoted: &promoted,
        };
        facts.digests()
    } else {
        (String::new(), String::new())
    };
    let mut certificate = sections.as_ref().map(|sections| {
        use crate::canon::hash_value;
        let models: Vec<_> = structures.iter().cloned().map(without_observed_revision).collect();
        let terms: Vec<_> = term_reads.iter().map(|(list, value)| {
            let value = match value {
                Ok(value) => without_observed_revision(value.clone()),
                Err(error) => json!({"error": error}),
            };
            json!({"list": list, "structure": value})
        }).collect();
        EffectiveInputCertificate {
            archive_id: field(&identity, "id"),
            scope_mode: scope_mode.into(),
            citation_key: p.citation_key.clone(),
            observed_revision: revision,
            algorithm_version: u64::from(AUDIT_ALGORITHM_VERSION),
            inputs: json!({
                "contract_sha256": hash_value(&effective_contract(gate.clone())),
                "members_sha256": hash_value(&json!({"cards": full_cards, "tree": tree_info.get(&ci(&p.citation_key))})),
                "relations_sha256": relations,
                "classification_sha256": classification,
                "models_sha256": hash_value(&json!({"models": models, "dependencies": model_dependencies})),
                "terms_sha256": hash_value(&json!({"books": terms, "generation": term_generation, "labels": term_labels})),
                "checker_inputs_sha256": hash_value(&json!({"models": model_entries, "cards": card_entries, "titles": title_rows,
                    "limits": limits.to_json()})),
                "staging_sha256": staging_digest(sections, &coverage_run, quote_inputs.as_ref(),
                    external_inputs.as_ref().unwrap_or(&Value::Null), &term_generation),
                "options_sha256": hash_value(&json!({"orphan_targets": extra_addresses, "skip_models": p.skip_models,
                    "sample": p.sample, "sample_seed": p.sample_seed, "baseline": p.baseline,
                    "concept_report": p.concept_report, "decisions": p.decisions, "run_report": p.run_report,
                    "task_sheet": p.task_sheet, "reset_gen": [contract_view["reset_gen"], identity["reset_gen"]],
                    "server_version": zt.server_version()})),
            }),
            payload_sha256: String::new(),
        }
    });
    let reuse_eligible = certificate.is_some() && !p.skip_models && coverage_run.is_ok() && term_labels.is_some()
        && model_dependencies.is_some()
        && math_check_allows_reuse(staging, &p.citation_key, &identity, revision, &full_cards)
        && external_inputs.as_ref().is_some_and(|inputs| {
            let ledger = &inputs["ledger"];
            ledger["exists"] == false || (ledger["exists"] == true && term_generation["available"] == true
                && ledger["archive_identity"] == identity && ledger["citation_key"] == p.citation_key)
        })
        && gate["policy_hash"].as_str().is_some_and(|hash| !hash.is_empty())
        && term_reads.iter().all(|(list, value)| list.is_none() || value.as_ref().is_ok_and(|evidence| {
            evidence["complete"] == true && evidence["archive_identity"] == identity
                && evidence["archive_revision"] == revision && evidence["list"] == json!(list)
                && ["rows", "published", "missing", "heads", "parts", "unfiled", "uses"].iter()
                    .all(|key| evidence["coverage"][*key].is_u64())
                && ["rows", "heads", "parts", "uses", "unfiled", "faults"].iter().all(|key| evidence[*key].is_array())
        }))
        && structures.iter().all(|model| model["head"]["body"].is_string() && model["build"]["order"].is_array()
            && model["imports"].is_array()
            && ps::list(&model["parts"]).iter().all(|part| part["address"].is_string() && part["body"].is_string()));
    let reused = retained.filter(|old| reuse_eligible && certificate.as_ref().is_some_and(|live| old.matches(live)));
    let (cards_text, reused_fault_text, coverage, fault_lines) = if let Some(old) = reused {
        let mut coverage = old.report["coverage"].clone();
        if !rest.is_empty() && coverage["card_source"].is_object() {
            coverage["card_source"]["path"] = json!(Path::new(&out_dir).join("audit-cards.json"));
        }
        (old.cards_text.clone(), Some(&old.fault_text), coverage, old.fault_text.lines().map(str::to_owned).collect())
    } else {
        let cards_text = ps::json_pretty(&json!(rest));
        let coverage = finish_coverage(coverage_run, Path::new(&out_dir), &rest);
        let fault_lines = check_book_entries(model_entries, card_entries, &title_context, &limits, quote_inputs.as_ref())?;
        (cards_text, None, coverage, fault_lines)
    };
    let faults: Vec<Fault> = fault_lines
        .iter()
        .map(|line| {
            let mut parts = line.splitn(3, ' ');
            Fault {
                address: parts.next().unwrap_or_default().to_string(),
                rule: parts.next().unwrap_or_default().to_string(),
                line: line.clone(),
            }
        })
        .collect();
    host(&format!("Card language: {} faults ({} s)", faults.len(), secs(&sw)));

    // --- the Workspace ---
    let broken_from: Vec<String> = broken.iter().map(broken_source).collect();

    // --- per book ---
    let limits = json!({ "MaxSentences": p.max_sentences, "MaxChars": p.max_chars, "MaxSteps": p.max_steps });
    let unattributed_style = if !p.citation_key.is_empty() {
        Value::Null
    } else {
        let set: HashMap<String, String> = unattributed.iter().map(|c| (ci(&field(c, "address")), category(c))).collect();
        let uf: Vec<&Fault> = faults.iter().filter(|f| set.contains_key(&ci(&f.address))).collect();
        let mut by_cat = Map::new();
        for (name, group) in group_by(&uf, |f| set[&ci(&f.address)].clone()) {
            by_cat.insert(name, tally(&group.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()));
        }
        json!({
            "faults": uf.len(),
            "cards_with_faults": ps_sort_unique(&uf.iter().map(|f| f.address.clone()).collect::<Vec<_>>()).len(),
            "by_rule": tally(&uf.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
            "by_category": by_cat
        })
    };
    let hub_entries = ps_items(&hubs["hubs"]);
    let (agent_count, unattributed_count, category_tallies, unattributed_tallies) = if let Some((_, scope)) = slim {
        let tallies = &scope.tallies;
        (tallies.agent_count, tallies.unattributed_count, WorkspaceTallies::render(&tallies.category_tallies),
            WorkspaceTallies::render(&tallies.unattributed_tallies))
    } else {
        (cards.len(), unattributed.len(), tally(&cards.iter().map(|c| category(c)).collect::<Vec<_>>()),
            tally(&unattributed.iter().map(|c| category(c)).collect::<Vec<_>>()))
    };
    let mut unattributed_row = json!({
        "count": unattributed_count,
        "by_category": unattributed_tallies,
    });
    if !internal {
        unattributed_row["orphans"] = json!(unattributed.iter().filter(|c| orphaned(c))
            .map(|c| field(c, "address")).collect::<Vec<_>>());
    }
    unattributed_row["style"] = unattributed_style;
    if !internal {
        unattributed_row["list"] = json!(unattributed.iter().map(|c| field(c, "address")).collect::<Vec<_>>());
    }
    let mut workspace = json!({
        "trees": trees.len(),
        "topic_trees": topic_trees.len(),
        "books": all_books.len(),
        "cards": agent_count,
        "cards_by_category": category_tallies,
        "topic_tree_sizes": quantiles(&trees.iter().filter(|t| eq(&field(t, "kind"), "topic")).map(|t| t["count"].as_i64().unwrap_or(0)).collect::<Vec<_>>()),
        "hubs": {
            "counts": hubs["counts"].clone(),
            "missing": ps_count(&hubs["missing"]),
            "with_faults": hub_entries.iter().filter(|h| ps_count(&h["faults"]) > 0).count(),
            "missing_list": ps_array(&hubs["missing"])
        },
        "broken_links": broken.len(),
        "unattributed": unattributed_row
    });
    let mut book_reports: Vec<Value> = Vec::new();
    for (key, (term_list, term_read)) in books.iter().zip(term_reads) {
        if let Some(old) = reused {
            let members: HashSet<_> = scope.iter().map(|card| ci(&field(card, "address"))).collect();
            let local_broken = broken_from.iter().filter(|at| members.contains(&ci(at))).count();
            book_reports.push(reattest_book(old.report["books"][0].clone(), bridge_counts(key), local_broken, &coverage));
            continue;
        }
        let mine: Vec<&Value> = scope.iter().copied().filter(|c| book_of(c).is_some_and(|b| eq(&b, key))).collect();
        let mine_set: HashMap<String, &Value> = mine.iter().map(|c| (ci(&field(c, "address")), *c)).collect();
        let regular: Vec<&Value> = mine.iter().copied().filter(|c| !eq(&category(c), "root")).collect();
        let writing: Vec<&Value> = mine.iter().copied().filter(|c| is_in(&category(c), &["idea", "event", "finding"])).collect();

        // Topic trees with Cards of the book.
        let in_topics: Vec<&Value> = mine.iter().copied().filter(|c| is_in(&field(c, "tree"), &topic_trees)).collect();
        let tree_rows: Vec<Value> = group_by(&in_topics, |c| field(c, "tree"))
            .into_iter()
            .map(|(name, group)| {
                let t = tree_info.get(&ci(&name)).copied().unwrap_or(&Value::Null);
                json!({ "tree": name, "title": field(t, "title"), "cards": group.len(), "size": t["count"].as_i64().unwrap_or(0) })
            })
            .collect();
        let majority = tree_rows.iter().filter(|r| r["cards"].as_i64().unwrap_or(0) * 2 > r["size"].as_i64().unwrap_or(0)).count();

        // Card language and Card layer. The standalone heuristics (R20, R21) are advice in
        // the pilot, so they are reported apart from the blocking style faults (D138).
        let my_style: Vec<&Fault> = faults.iter()
            .filter(|f| mine_set.contains_key(&ci(&f.address)) && is_style_fault(f))
            .collect();
        let my_faults: Vec<&Fault> = my_style.iter().copied().filter(|f| !f.line.contains("(advisory)")).collect();
        let my_advice: Vec<&Fault> = my_style.iter().copied().filter(|f| f.line.contains("(advisory)")).collect();
        let my_layer: Vec<&Fault> = faults.iter()
            .filter(|f| mine_set.contains_key(&ci(&f.address)) && !is_style_fault(f))
            .collect();
        let mut rule_by_category = Map::new();
        for (name, group) in group_by(&my_faults, |f| category(mine_set[&ci(&f.address)])) {
            rule_by_category.insert(name, tally(&group.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()));
        }

        // Orphans, source lines, kinded Links.
        let orphan_scope=if p.orphan_targets.is_empty() {regular.clone()} else {orphan_targets.clone()};
        let orphans: Vec<&Value> = orphan_scope.iter().copied().filter(|c| orphaned(c)).collect();
        let no_source: Vec<&Value> = writing
            .iter()
            .copied()
            .filter(|c| {
                !str_list(&c["links"]).iter().any(|t| {
                    book_of::source_target(t, &index.book_set) && book_of::link_book(t, &index.book_set).is_some_and(|b| eq(b, key))
                })
            })
            .collect();
        let mut refers = 0usize;
        let mut unkinded: Vec<&Value> = Vec::new();
        for c in &writing {
            let kinded = ps::keys(&c["kinds"]);
            let others = reasoning_links(c, &index.book_set);
            refers += others.iter().filter(|t| !is_in(t, &kinded)).count();
            let parent = field(c, "parent");
            if !kinded.iter().any(|k| !eq(k, &parent)) {
                unkinded.push(c);
            }
        }

        // Models.
        let mut model_rows: Vec<Value> = Vec::new();
        for (head, m) in heads.iter().zip(&structures) {
            if !book_of(head).is_some_and(|b| eq(&b, key)) {
                continue;
            }
            let b = &m["build"];
            let n = json!({
                "closure": ps_count(&b["closure"]), "forward": ps_count(&b["forward"]),
                "unanchored": ps_count(&b["unanchored"]), "beyond_level": ps_count(&b["beyond_level"])
            });
            let derived: Vec<Value> = ps_items(&m["parts"]).into_iter().filter(|part| ps::starts_with(&field(part, "facet"), "推导")).collect();
            let explained = derived.iter().filter(|part| THINKING.is_match(&field(part, "body")) && READING.is_match(&field(part, "body"))).count();
            model_rows.push(json!({
                "address": field(head, "address"), "title": field(head, "title"), "level": m["level"].clone(),
                "parts": ps_count(&m["parts"]), "issues": ps_count(&m["issues"]), "faults": n,
                "self_sufficient": model_self_sufficient(m), "derivations": derived.len(), "explained": explained
            }));
        }

        // Figures: named but not shown.
        let mut shown_labels: Vec<String> = Vec::new();
        let mut shown_set: HashSet<String> = HashSet::new();
        for c in &regular {
            if is_in(&category(c), &["hub", "anchor"]) {
                continue;
            }
            let Some((_, body)) = bodies.get(&ci(&field(c, "address"))) else { continue };
            for label in alt_labels(body) {
                if shown_set.insert(ci(&label)) {
                    shown_labels.push(label);
                }
            }
        }
        let mut named: Vec<Value> = Vec::new();
        for c in &regular {
            if is_in(&category(c), &["hub", "anchor"]) {
                continue;
            }
            let Some((title, body)) = bodies.get(&ci(&field(c, "address"))) else { continue };
            let plain = IMAGE.replace_all(&format!("{title}\n{body}"), "").into_owned();
            let shown_here: HashSet<String> = alt_labels(body).iter().map(|label| ci(label)).collect();
            for label in ps_sort_unique(&figure_labels(&plain)) {
                if shown_here.contains(&ci(&label)) {
                    continue;
                }
                named.push(json!({ "address": field(c, "address"), "figure": label, "known": shown_set.contains(&ci(&label)) }));
            }
        }

        let mut topics_list = tree_rows.clone();
        ps_sort(&mut topics_list, |a, b| (-a["cards"].as_i64().unwrap_or(0)).cmp(&-b["cards"].as_i64().unwrap_or(0)));
        let level_names: Vec<String> = model_rows.iter().map(|r| if truthy(&r["level"]) { s(&r["level"]) } else { "none".into() }).collect();
        let sum = |k: &str| model_rows.iter().map(|r| r[k].as_i64().unwrap_or(0)).sum::<i64>();
        let known = named.iter().filter(|n| n["known"] == true).count();
        // A published "(advisory)" line is advice in every rule, whatever its
        // layer (S06, R0187): the severity rides on the line, so no caller keeps a
        // private advisory list.
        let layer_hard: Vec<&&Fault> = my_layer
            .iter()
            .filter(|f| !f.line.contains("(advisory)"))
            .collect();
        // S26 (#169, R0441): the book's Term coverage, uses, faults and quality, built from the
        // archive's computed Term structure and the bodies this audit already read.
        let book_terms = if term_list.is_some() {
                terms::build(&terms::Facts {
                    list: term_list,
                    terms: term_read,
                    book: &mine,
                    bodies: &bodies,
                    category: &category_of,
                    faults: &faults,
                    generation: term_generation.clone(),
                })
        } else {
            terms::skipped()
        };
        book_reports.push(json!({
            "key": key,
            "title": field(tree_info.get(&ci(key)).copied().unwrap_or(&Value::Null), "title"),
            "bridges": bridge_counts(key),
            "cards": mine.len(),
            "cards_by_category": tally(&mine.iter().map(|c| category(c)).collect::<Vec<_>>()),
            "cards_in_topic_trees": in_topics.len(),
            "unread": unread.iter().filter(|a| mine_set.contains_key(&ci(a))).cloned().collect::<Vec<_>>(),
            "topics": {
                "trees": tree_rows.len(), "majority": majority,
                "sizes": quantiles(&tree_rows.iter().map(|r| r["size"].as_i64().unwrap_or(0)).collect::<Vec<_>>()),
                "list": topics_list
            },
            "style": {
                "cards_checked": mine.iter().filter(|c| bodies.contains_key(&ci(&field(c, "address")))).count(),
                "faults": my_faults.len(),
                "advisory": my_advice.len(),
                "cards_with_faults": ps_sort_unique(&my_faults.iter().map(|f| f.address.clone()).collect::<Vec<_>>()).len(),
                "by_rule": tally(&my_faults.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
                "advice_by_rule": tally(&my_advice.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
                "by_category": rule_by_category
            },
            "layer": {
                "faults": layer_hard.len(),
                "advisory": my_layer.len() - layer_hard.len(),
                "cards_with_faults": ps_sort_unique(&layer_hard.iter().map(|f| f.address.clone()).collect::<Vec<_>>()).len(),
                "by_rule": tally(&my_layer.iter().map(|f| f.rule.clone()).collect::<Vec<_>>()),
                "term_table": term_card.get(&ci(key)).cloned().map(Value::String).unwrap_or(Value::Null)
            },
            "orphans": {
                "count": orphans.len(),
                "by_category": tally(&orphans.iter().map(|c| category(c)).collect::<Vec<_>>()),
                "list": orphans.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
            },
            "no_source": {
                "count": no_source.len(), "of": writing.len(),
                "by_category": tally(&no_source.iter().map(|c| category(c)).collect::<Vec<_>>()),
                "list": no_source.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
            },
            "unkinded": {
                "count": unkinded.len(), "of": writing.len(), "refers_links": refers,
                "list": unkinded.iter().map(|c| field(c, "address")).collect::<Vec<_>>()
            },
            "models": {
                "count": model_rows.len(),
                "levels": tally(&level_names),
                "not_self_sufficient": model_rows.iter().filter(|r| !truthy(&r["self_sufficient"])).count(),
                "with_issues": model_rows.iter().filter(|r| truthy(&r["issues"])).count(),
                "derivations": sum("derivations"),
                "explained": sum("explained"),
                "list": model_rows
            },
            "figures": {
                "shown_labels": shown_labels.len(),
                "missing_known": known, "missing_unknown": named.len() - known,
                "list": named
            },
            "terms": book_terms,
            // #188: the run's Literature-note coverage belongs to the book its staging folder names.
            "coverage": if coverage["status"] == json!("complete") && eq(&ps::s(&coverage["book"]), key) { coverage.clone() } else { Value::Null },
            "broken_links": broken_from.iter().filter(|a| mine_set.contains_key(&ci(a))).count()
        }));
    }
    // The Workspace's Term coverage is the books' own sections, never a second derivation.
    workspace["terms"] = terms::aggregate(&book_reports);
    let scope_name = if p.citation_key.is_empty() { "agent".to_string() } else { p.citation_key.clone() };
    // --- #94 S01: the reproducible baseline ---
    let inputs = read_inputs(p, graph_cards, slim.map(|(view, _)| view), &identity, revision)?;
    let measure_projection;
    let measure_graph: &[&Value] = if let Some((view, _)) = slim {
        measure_projection = view.measure_rows(register, &full_cards);
        &measure_projection
    } else {
        graph_cards
    };
    let (mut baseline, sources) = measures::build(&measures::Facts {
        p,
        scope: &scope_name,
        books: &books,
        cards: &scope,
        graph: measure_graph,
        full_cards: &full_cards,
        trees: &trees,
        index,
        models: &structures,
        hubs: hub_reports,
        register: Some(register),
        book_rows: &book_reports,
        workspace_row: &workspace,
        revision,
        identity: &identity,
        faults: &faults,
        baseline: inputs.baseline.as_ref(),
        concept: inputs.concept.as_ref(),
        run_report: inputs.run.as_ref(),
        sheet: &inputs.sheet,
        zt_version: &zt.server_version(),
    })?;
    if let Some((view, _)) = slim {
        view.apply_measure_totals(&mut baseline);
    }
    let mut sorted = faults.clone();
    ps_sort(&mut sorted, |a, b| culture_cmp(&a.address, &b.address));
    let fault_text: String = reused_fault_text.cloned().unwrap_or_else(|| {
        sorted.iter().map(|f| format!("{}{}", f.line, ps::NL)).collect()
    });
    if cached.is_none() {
        cold.addresses = if let Some((view, _)) = slim {
            AddressInventory::from_cards(view.rows.iter().filter(|card| card["workspace"] == "agent"))
        } else {
            AddressInventory::from_cards(cards.iter().copied())
        };
    }
    let addresses = cached.as_deref().map_or(&cold.addresses, |base| &base.addresses);
    let seconds = secs(&sw);
    let mut report = json!({
        "generated": ps::local_minute(),
        "complete": true,
        "skip_models": p.skip_models,
        "archive_revision": revision,
        "archive_identity": identity,
        "orphan_targets": p.orphan_targets,
        "sidecars": {
            "addresses_sha256": addresses.sha256,
            "cards_sha256": crate::canon::sha256_hex(cards_text.as_bytes()),
            "faults_sha256": crate::canon::sha256_hex(fault_text.as_bytes()),
        },
        "scope": scope_name,
        "orphan_check": orphan_check,
        "limits": limits,
        "seconds": seconds,
        "workspace": workspace,
        "coverage": coverage,
        "coverage_inputs": coverage_inputs,
        "books": book_reports,
        // The running service's own check contract (R0441): rule version, effective policy,
        // limits, stage and syntax capabilities. An audit answers under these facts, so a reader
        // can compare it with the gate that would decide a write.
        "gate": gate,
        "baseline": baseline
    });
    let certificate_text = if let Some(certificate) = &mut certificate {
        certificate.payload_sha256 = payload_digest(&report, &cards_text, &fault_text);
        let text = ps::json_pretty(&certificate.to_json());
        report["effective_input_certificate"] = json!({
            "path": CERTIFICATE_FILE, "sha256": crate::canon::sha256_hex(text.as_bytes()),
            "reuse_eligible": reuse_eligible,
        });
        Some(text)
    } else {
        None
    };
    if internal {
        report["profile"] = json!("book_validation");
        report["reset_gen"] = contract_view["reset_gen"].clone();
        report["sidecars"]["addresses_ref"] = addresses.share(staging, &identity, revision)?;
        report["reused_book_computation"] = json!(reused.is_some());
        report["computed_at_revision"] = json!(reused.map_or(revision, RetainedBookComputation::computed_at));
        report["attested_at_revision"] = json!(revision);
    }
    let card_count = agent_count;
    // --- files ---
    let sources_text = ps::json_pretty(&sources);
    let markdown = markdown::render(&report, p);
    let report_text = ps::json_pretty(&report);
    let mut files = vec![("audit-cards.json", cards_text.as_str()), ("audit-sources.json", sources_text.as_str()),
        ("audit-faults.txt", fault_text.as_str()), ("audit.md", markdown.as_str())];
    if !internal {
        files.push(("audit-addresses.txt", &addresses.text));
    }
    if let Some(text) = &certificate_text {
        files.push((CERTIFICATE_FILE, text));
    }
    files.push(("audit.json", &report_text));
    publish_sidecars(Path::new(&out_dir), &files, || {
        let view = zt.archive_view()?;
        if view["archive_revision"].as_u64() != Some(revision) || view["archive_identity"] != identity
            || view["check_contract"] != gate || view["reset_gen"] != contract_view["reset_gen"]
        {
            bail!("incomplete audit inputs: changing read view");
        }
        if let Some(certificate) = &certificate {
            verify_staged_inputs(staging, &rest, p, &certificate.inputs["staging_sha256"], &term_generation)?;
        }
        Ok(())
    })?;
    drop(scoped_index);
    if scoped && cached.is_none() {
        GLOBAL_AUDIT_SNAPSHOT.with(|slot| *slot.borrow_mut() = Some((cache_key, Rc::new(cold))));
    }

    // --- summary line ---
    let w = &report["workspace"];
    let summary = json!({
        "scope": report["scope"], "out": p.out, "seconds": seconds, "cards": card_count,
        "hubs_missing": w["hubs"]["missing"], "broken_links": w["broken_links"], "unattributed": w["unattributed"]["count"],
        "baseline": {
            "complete": report["baseline"]["complete"],
            "measures_known": report["baseline"]["measures"].as_object()
                .map(|measures| measures.values().filter(|measure| measure["known"] == json!(true)).count())
                .unwrap_or(0),
            "measures": report["baseline"]["measures"].as_object().map(serde_json::Map::len).unwrap_or(0),
            "missing": ps::ps_count(&report["baseline"]["evidence"]["missing"])
        },
        // S26 (#169): the Term quality of the whole scope and of each book, beside the audit's own
        // completion. `terms.status` is the quality; `complete` above only says the read finished.
        "terms": w["terms"],
        // #188: the prepared run's Literature-note coverage, as findings that never fail the audit.
        "coverage": {
            "status": report["coverage"]["status"],
            "book": report["coverage"]["book"],
            "units": report["coverage"]["units"],
            "covered": report["coverage"]["covered"],
            "skipped": report["coverage"]["skipped"],
            "uncovered": report["coverage"]["uncovered"],
            "pct": report["coverage"]["pct"],
            "c3": ps_count(&report["coverage"]["c3"]),
            "uncovered_units": ps_count(&report["coverage"]["uncovered_units"]),
        },
        "gate": {
            "stage": report["gate"]["stage"], "rule_version": report["gate"]["rule_version"],
            "policy_hash": report["gate"]["policy_hash"],
        },
        "books": ps_items(&report["books"]).iter().map(|b| json!({
            "key": b["key"], "cards": b["cards"], "topic_trees": b["topics"]["trees"], "style_faults": b["style"]["faults"],
            "style_advisory": b["style"]["advisory"],
            "bridges": b["bridges"],
            "layer_faults": b["layer"]["faults"], "layer_advisory": b["layer"]["advisory"],
            "orphans": b["orphans"]["count"], "no_source": b["no_source"]["count"], "unkinded": b["unkinded"]["count"],
            "models": b["models"]["count"], "not_self_sufficient": b["models"]["not_self_sufficient"],
            "derivations": b["models"]["derivations"], "explained": b["models"]["explained"],
            "terms": b["terms"]["status"], "term_rows": b["terms"]["rows"], "term_published": b["terms"]["published"],
            "term_heads": b["terms"]["heads"], "term_parts": b["terms"]["parts"],
            "term_uses": b["terms"]["uses"]["total"], "term_faults": b["terms"]["faults"]["total"],
            "term_no_use": b["terms"]["no_use"]["heads"].as_array().map(Vec::len).unwrap_or(0),
            "figures_missing": b["figures"]["missing_known"].as_i64().unwrap_or(0) + b["figures"]["missing_unknown"].as_i64().unwrap_or(0)
        })).collect::<Vec<_>>()
    });
    Ok(Outcome { summary })
}

/// Prepare the entire set privately before checking the archive one last time.
/// Each persist replaces the destination atomically. The report is published last.
pub(crate) fn publish_sidecars(out: &Path, files: &[(&str, &str)], fence: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut staged = Vec::with_capacity(files.len());
    for (name, text) in files {
        let path = out.join(name);
        if path.is_dir() {
            bail!("audit output is a directory: {}", path.display());
        }
        // A regular temporary file keeps the Windows temporary attribute off the published file.
        let mut pending = tempfile::Builder::new().make_in(out, |temp_path| {
            let mut options = std::fs::OpenOptions::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            options.create_new(true).write(true).open(temp_path)
        })
            .with_context(|| format!("create temporary audit artifact for {}", path.display()))?;
        pending.write_all(text.as_bytes())?;
        pending.as_file().sync_all()?;
        staged.push((pending, path));
    }
    fence()?;
    for (pending, path) in staged {
        let temp_path = pending.into_temp_path();
        crate::util::replace_file_retry(&temp_path, &path)
            .with_context(|| format!("atomically publish audit artifact {}", path.display()))?;
    }
    Ok(())
}

struct AuditQuoteInputs {
    book: String,
    sections: Vec<crate::term_cards::Section>,
}

impl AuditQuoteInputs {
    fn read(staging: &Path, entries: &[Value]) -> Result<Option<Self>> {
        let mut quoted = entries.iter().filter(|entry| has_audit_quote(entry)).peekable();
        let manifest = staging.join("manifest.json");
        if quoted.peek().is_none() || !manifest.is_file() || !staging.join("sections").is_dir() {
            return Ok(None);
        }
        let book = field(&util::read_json(manifest)?, "citation_key");
        if book.trim().is_empty() || !quoted.any(|entry| eq(&field(entry, "book"), &book)) {
            return Ok(None);
        }
        let sections = crate::term_cards::read_sections(&staging.to_string_lossy())?;
        Ok(Some(Self { book, sections }))
    }
}

fn has_audit_quote(entry: &Value) -> bool {
    entry["type"] == "term"
        && zt_check::term::book_quote_lines(entry["body"].as_str().unwrap_or_default()).next().is_some()
}

fn verify_audit_term_quotes(inputs: &AuditQuoteInputs, entries: &mut [Value]) -> Vec<String> {
    let mut faults = Vec::new();
    for entry in entries.iter_mut().filter(|entry| has_audit_quote(entry) && eq(&field(entry, "book"), &inputs.book)) {
        let body = entry["body"].as_str().unwrap_or_default();
        let (quotes, unmatched) = crate::term_cards::verify_term_quotes_against_staging(body, &inputs.sections);
        let address = field(entry, "address");
        for line in unmatched {
            faults.push(format!(
                "{address} {BOOK_QUOTE_FAULT} body line {} does not match any staged section verbatim",
                line + 1,
            ));
        }
        if !quotes.is_empty() {
            entry["verified_quotes"] = json!(quotes);
        }
    }
    faults
}

// The coverage reader supplies staging inputs and may see an older Card snapshot on disk.
// Overlay the exact audit snapshot in memory before measuring or identifying those inputs.
fn coverage_run(staging: &Path, cards: &[Value]) -> Result<Option<(crate::coverage::Run, Value)>> {
    let manifest = staging.join("manifest.json");
    if !manifest.try_exists()? {
        return Ok(None);
    }
    let manifest_hash = crate::canon::sha256_hex(&std::fs::read(manifest)?);
    let mut run = crate::coverage::read_run(staging, None)?;
    if !cards.is_empty() {
        run.input.cards = cards.iter().map(|card| crate::coverage::CardRecord {
            address: field(card, "address"),
            category: field(card, "category"),
            body: field(card, "body"),
        }).collect();
        run.snapshot_cards = run.input.cards.len();
    }
    // Input consists of ordered collections and scalar fields. Include the texts,
    // spans and ownership themselves so equal coverage counts cannot mask a change.
    let hash = crate::canon::sha256_hex(format!("{:?}", run.input).as_bytes());
    Ok(Some((run, json!({"manifest_sha256": manifest_hash, "input_sha256": hash}))))
}

fn absent_coverage() -> Value {
    json!({"status": "absent"})
}

pub(crate) fn coverage_inputs(staging: &Path, cards: &[Value]) -> Result<Value> {
    Ok(coverage_run(staging, cards)?.map_or_else(absent_coverage, |(_, inputs)| inputs))
}

pub(crate) fn term_generation(staging: &Path) -> Value {
    terms::generation(staging)
}

fn finish_coverage(run: Result<Option<(crate::coverage::Run, Value)>>, out: &Path, cards: &[Value]) -> Value {
    let run = match run {
        Ok(Some((run, _))) => run,
        Ok(None) => return Value::Null,
        Err(error) => {
            let reason: String = format!("{error:#}").chars().take(400).collect();
            return json!({"status": "unavailable", "reason": reason});
        }
    };
    let coverage = crate::coverage::report(&run.input);
    let uncovered: Vec<_> = coverage.sections.iter().flat_map(|section| {
        section.detail.iter().filter(|unit| unit.covered_by.is_empty() && unit.skip.is_none()).map(|unit| {
            let line = if unit.end > unit.start { format!("{}-{}", unit.start, unit.end) } else { unit.start.to_string() };
            json!({"section": section.file, "line": line, "text": crate::coverage::clip(&unit.text, 60)})
        })
    }).collect();
    let c3: Vec<_> = coverage.cards.iter().flat_map(|card| card.missing.iter()
        .map(|number| json!({"address": card.address, "number": number}))).collect();
    let path = if cards.is_empty() { run.snapshot_path } else { out.join("audit-cards.json").display().to_string() };
    json!({
        "status": "complete", "book": run.book,
        "units": coverage.units, "covered": coverage.covered, "skipped": coverage.skipped,
        "uncovered": coverage.uncovered, "pct": coverage.pct(),
        "faults": {
            "c1": coverage.faults_c1, "c2": coverage.faults_c2, "c3": coverage.faults_c3,
            "c4": coverage.faults_c4, "counted": coverage.counted(),
        },
        "uncovered_units": uncovered, "c3": c3,
        "card_source": {"path": path, "cards": run.snapshot_cards},
    })
}

/// #94 S01's named inputs: every one is optional, and an input that was named but cannot be read
/// is an error rather than a silent absence.
struct Inputs {
    baseline: Option<measures::Baseline>,
    concept: Option<measures::Concept>,
    run: Option<measures::Input>,
    sheet: Value,
}

fn read_inputs(p: &Params, graph_cards: &[&Value], catalogue: Option<&CatalogueView<'_>>, identity: &Value, revision: u64) -> Result<Inputs> {
    let baseline = if p.baseline.trim().is_empty() {
        None
    } else {
        let report_path = report_input_path(&p.baseline, "audit.json");
        if !report_path.is_file() {
            bail!("the baseline report `{}` does not exist", report_path.display());
        }
        let report = util::read_json(&report_path)?;
        if report["scope"].as_str().is_none() || report["workspace"].is_null() {
            bail!("`{}` is not an audit report: it names no scope or Workspace", report_path.display());
        }
        // A baseline from another archive, or from a later revision, cannot define what is new.
        if let Some(id) = report["baseline"]["evidence"]["archive"]["id"].as_str()
            && !id.is_empty()
            && id != field(identity, "id")
        {
            bail!("the baseline report `{}` measures another archive", report_path.display());
        }
        if let Some(before) = report["archive_revision"].as_u64()
            && before > revision
        {
            bail!("the baseline report `{}` is at revision {before}, later than this read's {revision}", report_path.display());
        }
        let beside = report_path.parent().unwrap_or(std::path::Path::new(".")).join("audit-addresses.txt");
        let shared = read_shared_addresses(&report)?;
        let text = if shared.is_some() {
            shared
        } else if beside.is_file() {
            let bytes = std::fs::read(&beside).with_context(|| format!("failed to read {}", beside.display()))?;
            Some(String::from_utf8(bytes).with_context(|| format!("invalid UTF-8 in {}", beside.display()))?)
        } else {
            None
        };
        let (addresses, addresses_sha256) = if let Some(text) = text {
            let hash = crate::canon::sha256_hex(text.as_bytes());
            let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
            let known = text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned).collect();
            (Some(known), Some(hash))
        } else {
            (None, None)
        };
        let sources = report["baseline"]["sources"].as_object().map(|_| report["baseline"]["sources"].clone());
        Some(measures::Baseline { path: report_path.display().to_string(), report, addresses, addresses_sha256, sources })
    };
    let concept = if p.concept_report.trim().is_empty() {
        None
    } else {
        let dir = std::path::Path::new(&p.concept_report);
        let review_path = report_input_path(&p.concept_report, "concept-review.json");
        if !review_path.is_file() {
            bail!("the concept report `{}` does not exist", review_path.display());
        }
        let review = util::read_json(&review_path)?;
        if review["report_id"].as_str().is_none_or(str::is_empty) {
            bail!("`{}` is not a concept review: it names no report id", review_path.display());
        }
        let decisions_path = if !p.decisions.trim().is_empty() {
            std::path::PathBuf::from(&p.decisions)
        } else if dir.is_dir() {
            dir.join("decision.json")
        } else {
            std::path::PathBuf::new()
        };
        let decisions = if !decisions_path.as_os_str().is_empty() && decisions_path.is_file() {
            let json = util::read_json(&decisions_path)?;
            Some(measures::Input { path: decisions_path.display().to_string(), json })
        } else {
            None
        };
        Some(measures::Concept { review: measures::Input { path: review_path.display().to_string(), json: review }, decisions })
    };
    let run = if p.run_report.trim().is_empty() {
        None
    } else {
        let path = report_input_path(&p.run_report, "run-report.json");
        if !path.is_file() {
            bail!("the run report `{}` does not exist", path.display());
        }
        let json = util::read_json(&path)?;
        if !json["usage"].is_object() {
            bail!("`{}` is not a run report: it records no usage", path.display());
        }
        Some(measures::Input { path: path.display().to_string(), json })
    };
    let owned_addresses;
    let addresses = if let Some(view) = catalogue.filter(|_| !p.task_sheet.trim().is_empty()) {
        view.ordinals.known_addresses.get_or_init(|| view.ordinals.positions.keys().cloned().collect())
    } else {
        owned_addresses = if p.task_sheet.trim().is_empty() { HashSet::new() } else {
            graph_cards.iter().map(|card| field(card, "address")).collect()
        };
        &owned_addresses
    };
    let sheet = measures::task_sheet(&p.task_sheet, addresses)?;
    Ok(Inputs { baseline, concept, run, sheet })
}

/// The agent Workspace's accepted register entries, every page of them (#94 S01, P8).
fn read_register(zt: &mut Zt) -> Result<Value> {
    const PAGE: i64 = 1000;
    let mut page = zt.call("get_register", json!({ "workspace": "agent", "entry_offset": 0, "entry_limit": PAGE }))?;
    let mut last = 0i64;
    while let Some(next) = page["entry_next_offset"].as_i64() {
        if next <= last {
            bail!("incomplete audit register: the page cursor did not advance from {last}");
        }
        last = next;
        let more = zt.call("get_register", json!({ "workspace": "agent", "entry_offset": next, "entry_limit": PAGE }))?;
        let rows = more["entries"].as_array().cloned().unwrap_or_default();
        page["entries"].as_array_mut().context("incomplete audit register: entries")?.extend(rows);
        page["entry_next_offset"] = more["entry_next_offset"].clone();
    }
    Ok(page)
}

fn read_hubs_and_broken(zt: &mut Zt) -> Result<(Value, Vec<Value>, Vec<Value>)> {
    let hubs = zt.call("list_hubs", json!({"workspace": "agent"}))
        .context("incomplete audit hub read")?;
    let mut broken_read = zt.call("list_broken_links", json!({"workspace": "agent"}))
        .context("incomplete audit Broken link read")?;
    let broken = std::mem::take(broken_read["broken"].as_array_mut()
        .context("incomplete audit Broken link list")?);
    let hub_entries = hubs["hubs"].as_array().context("incomplete audit hub data")?;
    if !hubs["missing"].is_array() || !hubs["counts"].is_object() {
        bail!("incomplete audit hub data");
    }
    // #94 S01: each hub's parsed report supplies its lines and unreached count.
    let hub_reports = hub_entries.iter()
        .map(|hub| {
            let at = field(hub, "address");
            let report = zt.call("get_hub", json!({ "at": at })).with_context(|| format!("incomplete audit hub `{at}`"))?;
            if report["lines"].is_array() && report["unreached_count"].is_number() {
                Ok(report)
            } else {
                bail!("incomplete audit hub `{at}`: missing lines or unreached count")
            }
        })
        .collect::<Result<_>>()?;
    Ok((hubs, hub_reports, broken))
}

/// `zt-digest audit`.
pub fn cli(argv: &[String]) -> Result<i32> {
    let params = [
        "CitationKey", "Out", "MaxSentences", "MaxChars", "MaxSteps", "Throttle", "Chunk", "Sample", "OrphanTargets", "SampleSeed", "Baseline",
        "ConceptReport", "Decisions", "RunReport", "TaskSheet", "Profile", "RetainedAudit",
    ];
    let a = Args::parse(&util::bind_positional(argv, &params)?, &params, &["SkipModels"])?;
    let profile = match a.str("Profile").as_str() {
        "" | "public" => AuditProfile::Public,
        "book-validation" => AuditProfile::BookValidation,
        _ => bail!("-Profile must be public or book-validation"),
    };
    // Accept existing wrappers' integer options. The bulk path owns its
    // server-limited chunk size and always uses this command's one client.
    let _legacy_read_options = (a.int_or("Throttle",1)?,a.int_or("Chunk",200)?);
    let p = Params {
        citation_key: a.str("CitationKey"),
        orphan_targets: a.str("OrphanTargets"),
        out: a.required("Out")?,
        max_sentences: a.int_or("MaxSentences", 12)?,
        max_chars: a.int_or("MaxChars", 400)?,
        max_steps: a.int_or("MaxSteps", 6)?,
        sample: a.int_or("Sample", 15)?,
        skip_models: a.flag("SkipModels"),
        sample_seed: a.int_or("SampleSeed", 1)?,
        baseline: a.str("Baseline"),
        concept_report: a.str("ConceptReport"),
        decisions: a.str("Decisions"),
        run_report: a.str("RunReport"),
        task_sheet: a.str("TaskSheet"),
    };
    let retained = a.str("RetainedAudit");
    let retained = if retained.trim().is_empty() {
        None
    } else {
        if profile != AuditProfile::BookValidation {
            bail!("-RetainedAudit requires -Profile book-validation");
        }
        let path = Path::new(&retained);
        let report = util::read_json(path)?;
        RetainedBookComputation::read(path, &report)?
    };
    let mut zt = crate::zt::start()?;
    let outcome = run_in_staging(&mut zt, &p, Path::new(&p.out), profile, retained.as_ref(), &mut |line| {
        let _ = util::print_line(line);
    })?;
    util::print_line(&ps::json_compact(&outcome.summary))?;
    Ok(0)
}


/// Whether a model reads on its own: no open closure, forward or unanchored fault (and, at concept
/// level, nothing beyond its level), and no placeholder left in its head or any part. An unwritten
/// skeleton is never self-sufficient (docs/math-digest-redesign-proposal.md, Bug C).
pub(crate) fn model_self_sufficient(m: &Value) -> bool {
    let b = &m["build"];
    let n = |k: &str| ps_count(&b[k]) as i64;
    let open = n("closure") + n("forward") + n("unanchored") + if eq(&field(m, "level"), "concept") { n("beyond_level") } else { 0 };
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let unwritten = crate::report::is_placeholder(&text(&m["head"], "title"), &text(&m["head"], "body"))
        || ps_items(&m["parts"]).iter().any(|p| crate::report::is_placeholder(&text(p, "title"), &text(p, "body")));
    open == 0 && !unwritten
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_certificate(revision: u64) -> EffectiveInputCertificate {
        EffectiveInputCertificate {
            archive_id: "a".repeat(32), scope_mode: "literature".into(), citation_key: "Book2020".into(),
            observed_revision: revision, algorithm_version: u64::from(AUDIT_ALGORITHM_VERSION),
            inputs: Value::Object(INPUT_DIGESTS.into_iter().map(|key| (key.into(), json!("b".repeat(64)))).collect()),
            payload_sha256: "c".repeat(64),
        }
    }

    #[test]
    fn certificate_reuse_requires_all_nine_input_digests_and_eligible_archive() {
        let old = RetainedBookComputation {
            reuse_eligible: true,
            certificate: input_certificate(7), certificate_text: String::new(),
            report: json!({"complete": true, "effective_input_certificate": {"reuse_eligible": true}}),
            cards_text: "[]".into(), fault_text: String::new(), inline_addresses: None,
        };
        assert!(old.matches(&input_certificate(8)));
        assert!(!old.matches(&input_certificate(7)));
        for key in INPUT_DIGESTS {
            let mut live = input_certificate(8);
            live.inputs[key] = json!("d".repeat(64));
            assert!(!old.matches(&live), "{key}");
        }
        let mut other = input_certificate(8);
        other.archive_id = "e".repeat(32);
        assert!(!old.matches(&other));
        let mut ineligible = old;
        ineligible.reuse_eligible = false;
        assert!(!ineligible.matches(&input_certificate(8)));
    }

    #[test]
    fn book_payload_reused_with_fresh_peers_and_island_at_zero_and_at_one_hundred() {
        let ours = json!({"address":"Book2020/1|a", "tree":"Book2020", "kind":"regular", "type":"idea", "workspace":"agent"});
        let trees = [json!({"tree":"Book2020", "kind":"literature", "workspace":"agent"}),
            json!({"tree":"Peer2021", "kind":"literature", "workspace":"agent"})];
        let members = [ours.clone()];
        let peers: Vec<_> = (0..101).map(|i| json!({"address": format!("Peer2021/1|a|{i}"), "tree":"Peer2021",
            "kind":"regular", "type":"idea", "workspace":"agent"})).collect();
        let (parts, aliases) = (HashSet::new(), HashMap::new());
        let facts = |count| {
            let graph: Vec<_> = std::iter::once(&ours).chain(peers[..count].iter()).collect();
            let index = book_of::book_index_with_parts(&trees, &graph, &parts);
            let digests = BookGraphInputs { members: &members, graph: &graph, catalogue: None, anchors: None, edges: &[], broken: &[],
                orphan_entries: &[], index: &index, promoted: &aliases, register_parts: &parts }.digests();
            (digests, bridge_counts(&graph, Some(&[]), &aliases, &index, true, "Book2020", None))
        };
        for (before, after, old_island) in [(0, 1, Value::Null), (100, 101, json!(true))] {
            let (old_inputs, old_bridges) = facts(before);
            let (new_inputs, new_bridges) = facts(after);
            assert_eq!(old_inputs, new_inputs);
            assert_eq!(old_bridges["island"], old_island);
            let book = json!({"key":"Book2020", "bridges":old_bridges, "broken_links":0,
                "coverage":null, "style":{"faults":2}});
            let current = reattest_book(book.clone(), new_bridges, 0, &Value::Null);
            assert_eq!(current["bridges"]["peers"], after);
            assert_eq!(current["bridges"]["island"], true);
            let payload = |book| payload_digest(&json!({"books":[book], "coverage":null}), "[]", "faults\n");
            assert_eq!(payload(book), payload(current));
        }
    }

    #[test]
    fn retained_certificate_distinguishes_legacy_from_normalized_payload_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.json");
        assert!(RetainedBookComputation::read(&path, &json!({"complete":true})).unwrap().is_none());
        let (cards, faults, addresses) = ("[]", "", "Book2020\n");
        let mut report = json!({"complete":true, "scope":"Book2020", "archive_revision":7,
            "archive_identity":{"id":"a".repeat(32)}, "books":[{"key":"Book2020", "coverage":null, "cards":1}],
            "sidecars":{"cards_sha256":crate::canon::sha256_hex(cards.as_bytes()),
                "faults_sha256":crate::canon::sha256_hex(faults.as_bytes()),
                "addresses_sha256":crate::canon::sha256_hex(addresses.as_bytes())}});
        let mut certificate = input_certificate(7);
        certificate.payload_sha256 = payload_digest(&report, cards, faults);
        let text = certificate.to_json().to_string();
        report["effective_input_certificate"] = json!({"path":CERTIFICATE_FILE, "reuse_eligible":true,
            "sha256":crate::canon::sha256_hex(text.as_bytes())});
        for (name, content) in [(CERTIFICATE_FILE, text.as_str()), ("audit-cards.json", cards),
            ("audit-faults.txt", faults), ("audit-addresses.txt", addresses)] {
            std::fs::write(dir.path().join(name), content).unwrap();
        }
        assert!(RetainedBookComputation::read(&path, &report).unwrap().is_some());
        report["books"][0]["cards"] = json!(2);
        let error = RetainedBookComputation::read(&path, &report).err().unwrap();
        assert!(error.to_string().contains("payload SHA-256 mismatch"), "{error:#}");
    }

    #[test]
    fn audit_verifies_term_quotes_only_for_the_manifest_book() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path();
        std::fs::create_dir(staging.join("sections")).unwrap();
        std::fs::write(staging.join("manifest.json"), r#"{"citation_key":"BookA"}"#).unwrap();
        std::fs::write(staging.join("sections/s01.md"), "\u{feff}原书说均衡。\n").unwrap();
        let body = "## 书中的说法\n\n「原书说均衡。」";
        let mut entries = [
            json!({"type": "term", "book": "BookA", "body": body}),
            json!({"address": "BookB/1", "type": "term", "book": "BookB", "body": body.replace("原书", "此书")}),
            json!({"type": "idea", "book": "BookA", "body": body}),
            json!({"address": "BookA/1", "type": "term", "book": "BookA", "body": body.replace("原书", "此书")}),
        ];
        let quotes = AuditQuoteInputs::read(staging, &entries).unwrap().unwrap();
        let faults = verify_audit_term_quotes(&quotes, &mut entries);
        assert_eq!(entries[0]["verified_quotes"][0]["quote"], "原书说均衡。");
        assert!(entries[1..].iter().all(|entry| entry.get("verified_quotes").is_none()));
        assert_eq!(faults.len(), 1, "{faults:#?}");
        assert!(faults[0].starts_with("BookA/1 book_quote "));
    }

    #[test]
    fn global_snapshot_requires_the_entire_key_and_clears_with_the_pool() {
        let key = GlobalAuditKey {
            archive_identity: json!({"id": "original", "path": "archive"}),
            archive_revision: 7,
            check_contract: json!({"policy_hash": "original"}),
            scope_mode: "literature".into(),
            reset_gen: json!(0),
        };
        let snapshot = Rc::new(SharedWorkspaceBase::default());
        let seed = || GLOBAL_AUDIT_SNAPSHOT.with(|slot| {
            *slot.borrow_mut() = Some((key.clone(), Rc::clone(&snapshot)));
        });
        seed();
        assert!(Rc::ptr_eq(&snapshot, &global_snapshot(&key).unwrap()));
        for different in [
            GlobalAuditKey { archive_identity: json!({"id": "replacement", "path": "archive"}), ..key.clone() },
            GlobalAuditKey { archive_revision: 8, ..key.clone() },
            GlobalAuditKey { check_contract: json!({"policy_hash": "updated"}), ..key.clone() },
            GlobalAuditKey { scope_mode: "open".into(), ..key.clone() },
            GlobalAuditKey { reset_gen: json!(1), ..key.clone() },
        ] {
            assert!(global_snapshot(&different).is_none(), "{different:?}");
        }
        for clear in [clear_global_snapshot, crate::zt::evict_pooled, crate::zt::drain_batch_pool] {
            seed();
            clear();
            assert!(global_snapshot(&key).is_none());
        }
    }

    #[test]
    fn shared_book_index_restores_categories_and_peer_counts_after_a_scoped_overlay() {
        let projection = WorkspaceProjection::default();
        let trees = [json!({"tree":"Book2020", "kind":"literature", "workspace":"agent"}),
            json!({"tree":"Peer2021", "kind":"literature", "workspace":"agent"})];
        let cards = [
            json!({"address":"Book2020/1|a", "tree":"Book2020", "kind":"regular", "type":"idea", "workspace":"agent"}),
            json!({"address":"Peer2021/1|a", "tree":"Peer2021", "kind":"regular", "type":"idea", "workspace":"agent"}),
        ];
        let parts = HashSet::from([String::from("Book2020/1|a")]);
        let positions = cards.iter().enumerate().map(|(i, card)| (field(card, "address"), i)).collect();
        let mut term = cards[1].clone();
        term["type"] = json!("term");
        term["term"] = json!("均衡");
        let overlays = HashMap::from([(1, term)]);
        {
            let scoped = projection.book_index(&trees, &cards, &positions, &overlays, &parts, "Book2020").unwrap();
            assert_eq!(scoped.index.category["Book2020/1|a"], "register-part");
            assert_eq!(scoped.index.category["Peer2021/1|a"], "term");
            assert_eq!(scoped.peers, 0);
        }
        let warm = projection.book_index(&trees, &cards, &positions, &HashMap::new(), &parts, "Book2020").unwrap();
        assert_eq!(warm.index.category["Peer2021/1|a"], "idea");
        assert_eq!(warm.peers, 1);
    }

    #[test]
    fn warm_book_validation_matches_cold_anchors_tallies_and_report_measures() {
        let trees = [json!({"tree":"Book2020", "kind":"literature", "workspace":"agent"}),
            json!({"tree":"Peer2021", "kind":"literature", "workspace":"agent"})];
        let row = |address, tree, kind, workspace| {
            json!({"address":address, "tree":tree, "kind":kind, "workspace":workspace,
                "type":"idea", "title":"Card title"})
        };
        let rows = [
            row("Book2020", "Book2020", "literature", "agent"),
            row("Book2020/1", "Book2020", "regular", "agent"),
            row("Book2020/1|a", "Book2020", "regular", "agent"),
            row("Peer2021", "Peer2021", "literature", "agent"),
            row("Peer2021/1", "Peer2021", "regular", "agent"),
            row("Peer2021/2", "Peer2021", "regular", "agent"),
            row("Peer2021/1|a", "Peer2021", "regular", "agent"),
            row("1/1", "1", "regular", "agent"),
            row("2/1", "2", "regular", "human"),
            row("2/2", "2", "regular", "human"),
        ];
        let positions = rows.iter().enumerate().map(|(i, row)| (field(row, "address"), i)).collect();
        let ordinals = CatalogueOrdinals::new(&rows, positions);
        assert_eq!(ordinals.members("book2020"), &[0, 1, 2]);
        let mut edited = rows[2].clone();
        edited["links"] = json!(["Peer2021/1|a"]);
        edited["kinds"] = json!({"Peer2021/1|a":"corresponds"});
        let full = [edited.clone()];
        let overrides = HashMap::from([(2, edited)]);
        let parts = HashSet::from(["1/1".to_owned()]);
        let register = json!({"register":"0/1", "parts":[{"address":"1/1"}], "entry_total":1,
            "entries":[{"complete":true, "targets":[{"address":"Book2020/1|a", "exists":true}]}]});
        let edges = [json!({"source":"Book2020/1|a", "target":"Peer2021/1|a", "kind":"corresponds"})];
        let params = Params { citation_key: "Book2020".into(), ..Params::default() };
        let books = vec![params.citation_key.clone()];
        let result = |projection: &WorkspaceProjection, warm: bool| {
            let view = CatalogueView { rows: &rows, workspace: projection, overrides: &overrides, ordinals: &ordinals };
            let scoped = projection.book_index(&trees, &rows, &ordinals.positions, &overrides, &parts, "Book2020").unwrap();
            let complete;
            let graph_cards = if warm { &[][..] } else {
                complete = projection.graph_rows(&rows, &overrides);
                complete.as_slice()
            };
            let sparse;
            let graph = if warm {
                sparse = view.measure_rows(&register, &full);
                sparse.as_slice()
            } else { graph_cards };
            let selected = [view.get("Book2020/1|a").unwrap()];
            let (mut baseline, sources) = measures::build(&measures::Facts {
                p: &params, scope: &params.citation_key, books: &books, cards: &selected, graph,
                full_cards: &full, trees: &trees, index: &scoped.index, models: &[], hubs: &[],
                register: Some(&register), book_rows: &[], workspace_row: &Value::Null, revision: 7,
                identity: &Value::Null, faults: &[], baseline: None, concept: None, run_report: None,
                sheet: &Value::Null, zt_version: "fixture",
            }).unwrap();
            if warm { view.apply_measure_totals(&mut baseline); }
            let digests = BookGraphInputs { members: &full, graph: graph_cards, catalogue: warm.then_some(&view),
                anchors: warm.then_some(scoped.anchors), edges: &edges, broken: &[], orphan_entries: &[],
                register_parts: &parts, index: &scoped.index, promoted: &HashMap::new() }.digests();
            assert_eq!(scoped.tallies.agent_count, 8);
            assert_eq!(scoped.tallies.unattributed_count, 1);
            assert_eq!(scoped.tallies.unattributed_tallies.get("register-part"), Some(&1));
            assert_eq!(scoped.anchors.get("Book2020"), Some(&1));
            assert_eq!(scoped.anchors.get("Peer2021"), Some(&2));
            assert_eq!(baseline["measures"]["P14"]["human_cards"], 2);
            let lookup = warm.then_some((&view, scoped.peers));
            json!({"baseline": baseline, "sources": sources, "digests": digests,
                "cards_by_category": WorkspaceTallies::render(&scoped.tallies.category_tallies),
                "unattributed_by_category": WorkspaceTallies::render(&scoped.tallies.unattributed_tallies),
                "bridges": bridge_counts(graph_cards, Some(&edges), &HashMap::new(), &scoped.index, true, "Book2020", lookup)})
        };
        let cold = result(&WorkspaceProjection::default(), false);
        let cached = WorkspaceProjection::default();
        let initial = cached.book_index(&trees, &rows, &ordinals.positions, &overrides, &HashSet::new(), "Book2020").unwrap();
        assert_eq!(initial.tallies.unattributed_tallies.get("idea"), Some(&1));
        drop(initial);
        assert_eq!(ps::json_pretty(&cold), ps::json_pretty(&result(&cached, true)));
        let counts = cached.classification.get().unwrap();
        assert_eq!(counts.tallies.unattributed_tallies.get("idea"), Some(&1));
        assert_eq!(counts.index.borrow().category["1/1"], "idea");
    }

    #[test]
    fn scoped_graph_overlays_in_order_without_mutating_base_rows() {
        let base = [
            json!({"address": "Book/1", "title": "original", "excerpt": "original", "body": "original"}),
            json!({"address": "Other/1", "title": "original", "excerpt": "original", "term": "original", "body": "original"}),
            json!({"address": "Book/2", "type": "cited", "restatement": false, "body": "original"}),
            json!({"address": "~1", "kind": "connection"}),
            json!({"address": "Other/2", "title": "untouched Term"}),
            json!({"address": "Book/3", "title": "raw title", "restatement": false}),
        ];
        let original = base.clone();
        let positions = base.iter().enumerate().map(|(i, row)| (field(row, "address"), i)).collect();
        let endpoints = [
            json!({"address": "Book/1", "title": "endpoint", "excerpt": "endpoint"}),
            json!({"address": "Other/1", "title": "endpoint", "excerpt": "endpoint", "edge": "side"}),
        ];
        let facts = WorkspaceFacts {
            structure_candidates: vec![
                json!({"address": "Book/1", "title": "candidate", "excerpt": "candidate", "term": "candidate"}),
                json!({"address": "Other/1", "title": "candidate", "excerpt": "candidate", "term": "candidate", "body": "candidate", "links": ["Book/1"]}),
                json!({"address": "Book/3", "links": ["Book/2"]}),
            ],
            prose_structure_addresses: vec!["Book/1".into(), "Other/1".into()],
            named_term_addresses: vec!["Book/1".into(), "Other/1".into(), "Other/2".into()],
            cited_list_addresses: vec!["Book/1".into(), "Other/1".into(), "Book/2".into(), "Book/3".into()],
            ..WorkspaceFacts::default()
        };
        let full = [
            json!({"address": "Book/1", "title": "full", "body": "full"}),
            json!({"address": "Book/2", "type": "cited", "restatement": false, "body": "cited body"}),
            json!({"address": "Book/3", "title": "full without a body overlay", "body": "full prose"}),
        ];
        let workspace = facts.bake(&base, &positions).unwrap();
        let overrides = scoped_graph(&base, &positions, &full, &endpoints, &workspace).unwrap();
        assert_eq!(overrides.len(), 4);
        let graph = workspace.graph_rows(&base, &overrides);
        let expected = json!([
            {"address": "Book/1", "title": "full", "excerpt": "candidate", "body": "full", "term": "candidate"},
            {"address": "Other/1", "title": "candidate", "excerpt": "本卡是《》的结构卡", "term": "x", "body": "| 编号 | 文献 |", "edge": "side", "links": ["Book/1"]},
            {"address": "Book/2", "type": "cited", "restatement": false, "body": "cited body"},
            {"address": "~1", "kind": "connection"},
            {"address": "Other/2", "title": "untouched Term", "term": "x"},
            {"address": "Book/3", "title": "full without a body overlay", "restatement": false, "links": ["Book/2"]},
        ]);
        assert_eq!(serde_json::to_string(&graph).unwrap(), expected.to_string());
        assert!(std::ptr::eq(graph[3], &base[3]));
        assert!(std::ptr::eq(graph[4], &workspace.global_rows[&4]));
        assert_eq!(base, original);
    }

    #[test]
    fn audit_batches_by_tree_and_preserves_head_order_with_or_without_bulk_support() {
        let heads = ["Beta/2", "Alpha/1", "Beta/1"];
        let identity = json!({"id": "archive"});
        let model = |at: &str| json!({"head": {"address": at}, "parts": [], "build": {}});
        for bulk_supported in [true, false] {
            let mut calls = Vec::new();
            let models = read_audit_models(&heads, 7, &identity, true, |tool, args| {
                calls.push((tool.to_owned(), args.clone()));
                if tool == "get_model" {
                    let mut report = model(args["at"].as_str().unwrap());
                    report["archive_revision"] = json!(7);
                    report["archive_identity"] = identity.clone();
                    return Ok(model_reply(report));
                }
                if !bulk_supported {
                    return Ok(json!({"error": {"code": -32602, "message": "unknown tool `get_tree_models`"}}));
                }
                let models: Vec<_> = args["heads"].as_array().unwrap().iter()
                    .map(|at| model(at.as_str().unwrap())).collect();
                Ok(model_reply(json!({"archive_revision": 7, "archive_identity": identity,
                    "models": models, "missing": [], "complete": true})))
            }).unwrap();
            let expected = heads.map(|at| {
                let mut report = model(at);
                if !bulk_supported {
                    report["archive_revision"] = json!(7);
                    report["archive_identity"] = identity.clone();
                }
                report
            });
            assert_eq!(models.as_slice(), expected.as_slice());
            let beta = ("get_tree_models".to_owned(), json!({"tree": "Beta", "heads": ["Beta/2", "Beta/1"]}));
            if bulk_supported {
                assert_eq!(calls, [beta, ("get_tree_models".to_owned(), json!({"tree": "Alpha", "heads": ["Alpha/1"]}))]);
            } else {
                let expected = std::iter::once(beta)
                    .chain(heads.map(|at| ("get_model".to_owned(), json!({"at": at}))))
                    .collect::<Vec<_>>();
                assert_eq!(calls, expected);
            }
        }
    }

    fn model_reply(value: Value) -> Value {
        json!({"result": {"structuredContent": value}})
    }

    #[test]
    fn audit_refuses_model_views_without_the_expected_identity() {
        let expected = json!({"id": "archive"});
        let model = json!({"head": {"address": "Book/1"}, "parts": [], "build": {}});
        for bulk_supported in [true, false] {
            for identity in [None, Some(json!({"id": "other"}))] {
                let result = read_audit_models(&["Book/1"], 7, &expected, true, |tool, _| {
                    let mut view = match tool {
                        "get_tree_models" if bulk_supported => json!({"archive_revision": 7,
                            "models": [model], "missing": [], "complete": true}),
                        "get_tree_models" => return Ok(json!({"error": {"code": -32602,
                            "message": "unknown tool `get_tree_models`"}})),
                        "get_model" => model.clone(),
                        _ => panic!("unexpected tool {tool}"),
                    };
                    if let Some(identity) = &identity {
                        view["archive_identity"] = identity.clone();
                    }
                    Ok(model_reply(view))
                });
                assert!(util::is_changing_view(&result.unwrap_err()));
            }
        }
    }

    #[test]
    fn audit_shrinks_model_reads_on_limits_and_refuses_a_changed_revision() {
        let addresses: Vec<String> = (1..=257).map(|index| format!("Book/{index}")).collect();
        let heads: Vec<&str> = addresses.iter().map(String::as_str).collect();
        for (last_revision, last_identity) in [(7, "archive"), (8, "archive"), (7, "other")] {
            let mut widths = Vec::new();
            let result = read_audit_models(&heads, 7, &json!({"id": "archive"}), true, |tool, args| {
                assert_eq!(tool, "get_tree_models");
                let chunk = args["heads"].as_array().unwrap();
                widths.push(chunk.len());
                if chunk.len() > 128 {
                    return Ok(json!({"result": {"isError": true, "structuredContent": {
                        "error": "reply limit", "code": "read_limit", "limit_kind": "reply_bytes",
                    }}}));
                }
                let (revision, identity) = if chunk[0] == "Book/257" { (last_revision, last_identity) } else { (7, "archive") };
                let models: Vec<_> = chunk.iter().map(|at| json!({
                    "head": {"address": at}, "parts": [], "build": {},
                })).collect();
                Ok(model_reply(json!({"archive_revision": revision, "archive_identity": {"id": identity}, "models": models, "missing": [], "complete": true})))
            });
            assert_eq!(widths, [256, 128, 128, 1]);
            if last_revision == 7 && last_identity == "archive" {
                let models = result.unwrap();
                let observed: Vec<&str> = models.iter().map(|m| m["head"]["address"].as_str().unwrap()).collect();
                assert_eq!(observed, heads);
            } else {
                assert!(util::is_changing_view(&result.unwrap_err()));
            }
        }
    }

    #[test]
    fn an_unwritten_model_is_never_self_sufficient() {
        // thompson1914calculus: the audit printed `Not self-sufficient: 0 of 225` over 158 skeletons.
        let clean = json!({"closure":[],"forward":[],"unanchored":[],"beyond_level":[]});
        let skeleton = json!({"level":"formal","build":clean,"head":{"title":"4.1 幂法则：待写","body":"**陈述**：待写。"},"parts":[]});
        assert!(!model_self_sufficient(&skeleton));
        let part_left = json!({"level":"formal","build":clean,"head":{"title":"幂法则","body":"**陈述**：……"},"parts":[{"title":"证明","body":"待写"}]});
        assert!(!model_self_sufficient(&part_left));
        let written = json!({"level":"formal","build":clean,"head":{"title":"幂法则","body":"**陈述**：若 $y=x^n$……"},"parts":[{"title":"证明","body":"展开 $(x+dx)^n$……"}]});
        assert!(model_self_sufficient(&written));
        let open = json!({"level":"formal","build":{"closure":[{"fix":"x"}],"forward":[],"unanchored":[],"beyond_level":[]},"head":{"title":"幂法则","body":"写好了"},"parts":[]});
        assert!(!model_self_sufficient(&open));
    }

    #[test]
    fn an_audit_inside_a_step_reads_again_while_another_run_writes() {
        // hickey2012wine (2026-11-11): the skeleton apply's audit saw the revision change once and failed.
        let mut calls = 0;
        let got: Result<u32> = run_rereading_with(&[0, 0], |_| {}, || {
            calls += 1;
            if calls < 3 { anyhow::bail!("incomplete audit inputs: changing read view") } else { Ok(7) }
        });
        assert_eq!(got.unwrap(), 7);
        assert_eq!(calls, 3);
    }

    #[test]
    fn a_captioned_alt_shows_its_figure_label() {
        assert_eq!(alt_labels("![图 1.1：增值税的传播](artifact:aa)\n![图 1.1（续）：图例](artifact:bb)"), vec!["1.1"]);
        assert_eq!(alt_labels("![图 2.C.1、2.C.2](artifact:cc)"), vec!["2.C.1", "2.C.2"]);
        assert_eq!(alt_labels("![图 IV](artifact:dd) ![](artifact:ee)"), vec!["IV"]);
    }

    #[test]
    fn figure_names_follow_the_dotnet_pattern() {
        assert_eq!(figure_labels("见图 2–3 与图 I.1。"), vec!["2-3", "I.1"]);
        assert_eq!(figure_labels("见图 2.C.1 与图3，图 IV 和图十二。"), vec!["2.C.1", "3", "IV", "十二"]);
        // A label followed by a dot, a Latin letter, or a Han character after a Chinese numeral is no name.
        // (Checked against [regex]::Matches in pwsh: only `X`, a Roman numeral, is a name here.)
        assert_eq!(figure_labels("图 2.1. 图 3a 图三角 图X"), vec!["X"]);
        assert_eq!(figure_labels("图2.1：说明"), vec!["2.1"]);
    }

    fn bridge_fixture() -> (Vec<Value>, Vec<Value>) {
        let trees = vec![
            json!({ "tree": "New2026", "kind": "literature", "workspace": "agent" }),
            json!({ "tree": "Old2020", "kind": "literature", "workspace": "agent" }),
            json!({ "tree": "Lone2030", "kind": "literature", "workspace": "agent" }),
        ];
        let card = |address: &str, tree: &str, links: Value, kinds: Value| {
            json!({ "address": address, "tree": tree, "kind": "regular", "type": "idea", "workspace": "agent", "title": "观点", "links": links, "kinds": kinds })
        };
        let cards = vec![
            json!({ "address": "New2026", "tree": "New2026", "kind": "literature", "type": "idea", "workspace": "agent", "links": [], "kinds": {} }),
            card("New2026/1", "New2026", json!([]), json!({})),
            card("New2026/1|a", "New2026", json!(["Old2020/1|a", "New2026"]), json!({ "Old2020/1|a": "corresponds" })),
            card("Old2020/1", "Old2020", json!([]), json!({})),
            card("Old2020/1|a", "Old2020", json!(["Old2020"]), json!({})),
            card("Lone2030/1", "Lone2030", json!([]), json!({})),
            card("Lone2030/1|a", "Lone2030", json!(["Lone2030"]), json!({})),
        ];
        (trees, cards)
    }

    // The assertion of bridge-planning.tests.ps1 that made a get_tree read fail through a fake
    // helper ("incomplete external reads leave semantic isolation unknown rather than true"):
    // the Rust audit reads through its own `zt mcp`, so the seam is gone and the rule is tested here.
    #[test]
    fn an_incomplete_read_leaves_the_island_unknown() {
        let (trees, cards) = bridge_fixture();
        let index = book_of::book_index(&trees, &cards);
        let read = [Some(json!({ "cards": [] })), None, Some(json!({ "cards": [] }))];
        let complete = read.iter().all(Option::is_some) && read.len() == trees.len();
        assert!(!complete);
        let graph: Vec<&Value> = cards.iter().collect();
        let promoted = HashMap::new();
        let b = bridge_counts(&graph, None, &promoted, &index, complete, "New2026", None);
        assert_eq!(b["complete"], json!(false));
        assert!(b["island"].is_null());
        // The same graph read in full: one Bridge out of New2026, one into Old2020, and Lone2030 is an island.
        let b = bridge_counts(&graph, None, &promoted, &index, true, "New2026", None);
        assert_eq!(b["out"]["books"]["Old2020"], json!(1));
        assert_eq!(b["island"], json!(false));
        assert_eq!(bridge_counts(&graph, None, &promoted, &index, true, "Old2020", None)["in"]["books"]["New2026"], json!(1));
        let lone = bridge_counts(&graph, None, &promoted, &index, true, "Lone2030", None);
        assert_eq!(lone["island"], json!(true));
        assert!(lone["peers"].as_i64().unwrap() > 0);
        // A book alone: no peers, so not an island.
        let alone: Vec<Value> = cards.iter().filter(|c| field(c, "tree") == "Lone2030").cloned().collect();
        let index = book_of::book_index(&trees, &alone);
        let graph: Vec<&Value> = alone.iter().collect();
        let b = bridge_counts(&graph, None, &promoted, &index, true, "Lone2030", None);
        assert!(b["island"].is_null());
        assert_eq!(b["peers"], json!(0));
    }

    #[test]
    fn scoped_bridges_equal_global_bridges() {
        let (mut trees, mut cards) = bridge_fixture();
        let source = "New2026/1|a";
        let mut add = |at: &str, tree: &str, workspace: &str, title: &str, links: Value, kinds: Value| {
            cards.push(json!({"address": at, "tree": tree, "workspace": workspace,
                "kind": "regular", "type": "idea", "title": title, "links": links, "kinds": kinds}));
        };
        add("Old2020/2", "Old2020", "agent", "Second anchor", json!([]), json!({}));
        add("Old2020/3", "Old2020", "agent", "Third anchor", json!([]), json!({}));
        add("Old2020/1|b", "Old2020", "agent", "Contents",
            json!([source, "Old2020/1", "Old2020/2", "Old2020/3"]), json!({source: "corresponds"}));
        add("Old2020/2|a", "Old2020", "agent", "Notation", json!([source]), json!({source: "corresponds"}));
        add("Old2020/3|a", "Old2020", "agent", "Reference", json!([source]), json!({source: "refers"}));
        add("Human1999/1|a", "Human1999", "human", "Human peer", json!([source]), json!({source: "corresponds"}));
        add("0/1", "0", "agent", "Topic peer", json!([source]), json!({source: "contrasts"}));
        add("0/2", "0", "agent", "Register part", json!([source]), json!({source: "corresponds"}));
        add("0/3", "0", "agent", "Unkinded peer", json!([source]), json!({}));
        let structure = cards.iter_mut().find(|c| c["address"] == "Old2020/1|b").unwrap();
        structure["parent"] = json!("Old2020/1");
        structure["edge"] = json!("side");
        trees.push(json!({"tree":"Human1999", "kind":"literature", "workspace":"human"}));
        trees.push(json!({"tree":"0", "kind":"topic", "workspace":"agent"}));
        for tree in &mut trees {
            tree["cards"] = json!(cards.iter().filter(|card| card["tree"] == tree["tree"]).map(|card| {
                let mut title = card.clone();
                for field in ["links", "kinds", "parent", "edge"] {
                    title.as_object_mut().unwrap().remove(field);
                }
                title
            }).collect::<Vec<_>>());
        }
        let mut edges = Vec::new();
        for card in &cards {
            let from = field(card, "address");
            for to in str_list(&card["links"]) {
                if from == source || to == source {
                    edges.push(json!({"source": from, "target": to, "kind": card["kinds"][&to]}));
                }
            }
        }
        edges.push(edges[0].clone());
        let full = cards.iter().filter(|c| c["tree"] == "New2026").cloned().collect::<Vec<_>>();
        let facts = WorkspaceFacts {
            structure_candidates: vec![json!({
                "address": "Old2020/1|b", "tree": "Old2020", "parent_address": "Old2020/1", "edge": "side",
                "links": [source, "Old2020/1", "Old2020/2", "Old2020/3"],
            })],
            ..WorkspaceFacts::default()
        };
        let parts = HashSet::from(["0/2".to_owned()]);
        let global = book_of::book_index_with_parts(&trees, &cards, &parts);
        let (base_rows, positions) = flatten_title_rows(&mut trees);
        let workspace = facts.bake(&base_rows, &positions).unwrap();
        let overrides = scoped_graph(&base_rows, &positions, &full, &[], &workspace).unwrap();
        let metadata = workspace.graph_rows(&base_rows, &overrides);
        let scoped = book_of::book_index_with_parts(&trees, &metadata, &parts);
        assert_eq!(global.category, scoped.category);
        assert_eq!(global.book_of, scoped.book_of);
        let promoted = HashMap::new();
        let actual = bridge_counts(&metadata, Some(&edges), &promoted, &scoped, true, "New2026", None);
        let graph: Vec<&Value> = cards.iter().collect();
        let expected = bridge_counts(&graph, None, &promoted, &global, true, "New2026", None);
        assert_eq!(ps::json_compact(&actual), ps::json_compact(&expected));
        assert_eq!(actual["out"], json!({"books":{"Old2020":1}, "human":0, "unattributed":0}));
        assert_eq!(actual["in"], json!({"books":{}, "human":1, "unattributed":1}));
        assert_eq!(actual["peers"], 6);
        assert_eq!(actual["island"], false);
    }

    #[test]
    fn failed_sidecar_fence_leaves_old_evidence_and_no_partial_output() {
        let out = tempfile::tempdir().unwrap();
        let old = out.path().join("audit.json");
        std::fs::write(&old, "old").unwrap();
        let files = [("audit-cards.json", "cards"), ("audit.json", "new")];
        let refused = publish_sidecars(out.path(), &files, || bail!("changing read view"));
        assert!(refused.is_err());
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 1);
        assert!(publish_sidecars(out.path(), &files, || Ok(())).is_ok());
        assert_eq!(std::fs::read_to_string(old).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(out.path().join("audit-cards.json")).unwrap(), "cards");
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 2);
    }

    #[test]
    fn certified_publication_fence_refuses_changed_coverage_skips_quote_source_and_external_input() {
        let stage = tempfile::tempdir().unwrap();
        let staging = stage.path();
        let out = staging.join("publication");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(staging.join("sections")).unwrap();
        std::fs::write(staging.join("manifest.json"), json!({"citation_key":"Book2020", "groups":[
            {"n":1, "id":"g01", "anchor":"Book2020/1", "sections":["s01.md"]}
        ]}).to_string()).unwrap();
        std::fs::write(staging.join("sections/s01.md"), "本节说明企业为什么在需求变化以后调整融资的安排。\n").unwrap();
        let rest = [json!({"address":"Book2020/1|t", "book":"Book2020", "type":"term", "category":"term",
            "body":"## 书中的说法\n\n「原书说均衡。」"})];
        let quote = staging.join("sections/s02.md");
        let decisions = staging.join("decision.json");
        let params = Params { decisions: decisions.to_string_lossy().into_owned(), ..Params::default() };
        std::fs::write(&quote, "原书说均衡。\n").unwrap();
        std::fs::write(out.join("audit.json"), "old").unwrap();
        let generation = term_generation(staging);
        for (path, changed) in [
            (staging.join("coverage-skips-g01.json"), r#"[{"src":"s01.md:1","reason":"重复","names":"s02.md:1"}]"#),
            (quote, "原书说失衡。\n"),
            (decisions.clone(), "{}"),
            (decisions, r#"{"revision":2}"#),
        ] {
            let expected = json!(live_staging_digest(staging, &rest, Some(&params), &generation).unwrap());
            let error = publish_sidecars(&out, &[("audit-cards.json", "[]"), ("audit.json", "new")], || {
                std::fs::write(&path, changed)?;
                verify_staged_inputs(staging, &rest, &params, &expected, &generation)
            }).unwrap_err();
            assert!(error.to_string().contains("changing view of staged inputs"), "{}: {error:#}", path.display());
            assert_eq!(std::fs::read_to_string(out.join("audit.json")).unwrap(), "old");
            assert!(!out.join("audit-cards.json").exists());
        }
    }

    #[test]
    fn math_audit_reuse_requires_current_nonblocking_evidence_when_applicable() {
        let stage = tempfile::tempdir().unwrap();
        let staging = stage.path();
        let identity = json!({"id":"archive"});
        assert!(math_check_allows_reuse(staging, "Book2020", &identity, 7, &[]));
        assert!(!math_check_allows_reuse(staging, "Book2020", &identity, 7, &[json!({"form":"proof"})]));
        std::fs::write(staging.join("manifest.json"), r#"{"discipline":"math"}"#).unwrap();
        assert!(!math_check_allows_reuse(staging, "Book2020", &identity, 7, &[]));
        let path = staging.join("math-audit.json");
        for (report, expected) in [
            (json!({"key":"Book2020", "archive_id":"archive", "archive_revision":7, "blocking":0}), true),
            (json!({"key":"Book2020", "archive_id":"archive", "archive_revision":7}), false),
            (json!({"key":"Book2020", "archive_id":"archive", "archive_revision":6, "blocking":0}), false),
            (json!({"key":"Book2020", "archive_id":"archive", "archive_revision":7, "blocking":1}), false),
            (json!({"key":"Peer2021", "archive_id":"archive", "archive_revision":7, "blocking":0}), false),
            (json!({"key":"Book2020", "archive_id":"another", "archive_revision":7, "blocking":0}), false),
        ] {
            std::fs::write(&path, report.to_string()).unwrap();
            assert_eq!(math_check_allows_reuse(staging, "Book2020", &identity, 7, &[]), expected, "{report}");
        }
    }

    #[test]
    fn quantiles_and_tallies() {
        assert_eq!(quantiles(&[5, 1, 3, 2]), json!({ "n": 4, "min": 1, "p25": 1, "median": 2, "p75": 3, "max": 5 }));
        assert_eq!(quantiles(&[]), json!({ "n": 0 }));
        let t = tally(&["idea", "anchor", "idea", "event", "anchor", "idea"].map(String::from));
        assert_eq!(ps::json_compact(&t), r#"{"idea":3,"anchor":2,"event":1}"#);
    }
}
