//! `zt-digest model-context` (model-context.ps1): the context pack one model
//! elaborator starts from. Reads only.
//!
//!   zt-digest model-context -Staging <folder> -Model <address> -Out <file.md>
//!
//! The pack holds the Model Card, its parts and relations, its neighbours, the
//! Cards that link it and that it links, the book group that wrote it (from
//! owned-gNN.txt in -Staging, else the anchor it is filed under) with the
//! section files and their headings, the anchor Card, and the book's other
//! models. Prints one compact JSON line:
//! {"model","group","anchor","sections","parts","context","dependency_index"}.

use crate::ps::{self, CiMap, each, pipe, s, truthy};
use super::read_calls;
use crate::args::Args;
use crate::util;
use crate::zt::Zt;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::LazyLock;

static GROUP_OF_ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/]+/(\d+)(\||$)").unwrap());
static SOURCE_SECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"§\s*([0-9]+(?:\.[0-9]+)*)").unwrap());
static OWNED_G_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)^owned-g").unwrap());

/// Batch-scoped cache for `step_brief` / `context::build_with_cache`: lazily caches disk staging
/// files on the first fresh brief and caches archive-wide `get_tree(key)`, `anchor_card`, and
/// `list_trees({}) + export_titles({})` projections across steady `(archive_identity, archive_revision)`.
#[derive(Default)]
pub(crate) struct BriefBatchCache {
    staging: String,
    manifest: Option<Option<Value>>,
    math_loaded: bool,
    math_units_by_address: HashMap<String, String>,
    math_heads_by_address: HashMap<String, Value>,
    math_address_by_id: HashMap<String, String>,
    math_objects_by_id: HashMap<String, Value>,
    math_examples_by_unit: HashMap<String, Vec<Value>>,
    owned_groups: Option<Vec<(String, Vec<String>)>>,
    raw_bytes: HashMap<String, Option<Vec<u8>>>,
    archive_revision: Option<u64>,
    archive_identity: Option<Value>,
    pub(crate) models_by_head: CiMap<Value>,
    pub(crate) head_cards_by_addr: CiMap<Value>,
    own_tree_by_key: HashMap<String, Value>,
    dependency_index_by_key: CiMap<PathBuf>,
    anchor_cards: HashMap<String, Option<Value>>,
    other_catalogue_trees: Option<Vec<(String, Vec<Value>)>>,
    catalogue_lines_by_key: HashMap<String, Vec<String>>,
}

impl BriefBatchCache {
    fn ensure_staging(&mut self, staging: &str) {
        if self.staging != staging {
            self.staging = staging.to_string();
            self.manifest = None;
            self.math_loaded = false;
            self.math_units_by_address.clear();
            self.math_heads_by_address.clear();
            self.math_address_by_id.clear();
            self.math_objects_by_id.clear();
            self.math_examples_by_unit.clear();
            self.owned_groups = None;
            self.raw_bytes.clear();
            self.dependency_index_by_key = CiMap::new();
        }
    }

    pub(crate) fn sync_archive_view(&mut self, revision: u64, identity: &Value) {
        if self.archive_revision != Some(revision) || self.archive_identity.as_ref() != Some(identity) {
            self.invalidate_archive();
            self.archive_revision = Some(revision);
            self.archive_identity = Some(identity.clone());
        }
    }

    pub(crate) fn invalidate_archive(&mut self) {
        self.archive_revision = None;
        self.archive_identity = None;
        self.models_by_head = CiMap::new();
        self.head_cards_by_addr = CiMap::new();
        self.own_tree_by_key.clear();
        self.dependency_index_by_key = CiMap::new();
        self.anchor_cards.clear();
        self.other_catalogue_trees = None;
        self.catalogue_lines_by_key.clear();
    }

    pub(crate) fn prefetch_heads(&mut self, zt: &mut Zt, tree: &str, heads: &[String]) -> Result<()> {
        let view = super::read_one(zt, "get_tree_models", tree_model_args(tree, heads))?;
        self.store_heads(heads, &view)
    }

    pub(crate) fn store_heads(&mut self, heads: &[String], view: &Value) -> Result<()> {
        let models = view["models"].as_array().context("get_tree_models omitted models")?;
        let cards = view["head_cards"].as_object().context("get_tree_models omitted head_cards")?;
        let missing = view["missing"].as_array().context("get_tree_models omitted missing heads")?;
        let revision = view["archive_revision"].as_u64().context("get_tree_models omitted archive revision")?;
        if view["complete"] != true || view["archive_identity"].is_null() || models.len() + missing.len() != heads.len() {
            bail!("incomplete model snapshot for {}", s(&view["tree"]));
        }
        self.sync_archive_view(revision, &view["archive_identity"]);
        self.models_by_head = CiMap::new();
        self.head_cards_by_addr = CiMap::new();
        let requested = heads.iter().filter(|head| !missing.iter().any(|at| at.as_str() == Some(head.as_str())));
        for (requested, model) in requested.zip(models) {
            let at = model["head"]["address"].as_str().filter(|at| !at.is_empty())
                .context("get_tree_models returned a model without a head address")?;
            let card = cards.get(at).filter(|card| card.is_object()).context("get_tree_models omitted a head Card")?;
            self.models_by_head.insert(requested, model.clone());
            self.head_cards_by_addr.insert(requested, card.clone());
        }
        Ok(())
    }

    /// The lean head view omits navigation. Read full Cards together when a brief needs it.
    fn prefetch_head_links(&mut self, zt: &mut Zt) -> Result<()> {
        let heads: Vec<String> = self.head_cards_by_addr.iter()
            .filter(|(_, card)| !card["inbound"].is_array() || !card["outbound"].is_array())
            .map(|(head, _)| head.clone()).collect();
        for chunk in heads.chunks(200) {
            let view = super::read_one(zt, "get_cards", json!({"addresses": chunk, "view": "full"}))?;
            if view["archive_revision"].as_u64() != self.archive_revision
                || Some(&view["archive_identity"]) != self.archive_identity.as_ref()
            {
                bail!("read_view_changed: archive changed while reading model head Links");
            }
            let cards = view["cards"].as_array().filter(|cards| cards.len() == chunk.len())
                .context("incomplete model head Links")?;
            for (head, card) in chunk.iter().zip(cards) {
                if card["requested"].as_str() != Some(head.as_str())
                    || !card["inbound"].is_array() || !card["outbound"].is_array()
                {
                    bail!("incomplete model head Links for {head}");
                }
                self.head_cards_by_addr.insert(head, card.clone());
            }
        }
        Ok(())
    }

    fn load_raw_bytes(&mut self, staging: &str, rel_path: &str) -> Result<Option<&[u8]>> {
        self.ensure_staging(staging);
        if !self.raw_bytes.contains_key(rel_path) {
            let path = ps::join(staging, rel_path);
            let loaded = if ps::exists(&path) {
                Some(std::fs::read(&path)?)
            } else {
                None
            };
            self.raw_bytes.insert(rel_path.to_string(), loaded);
        }
        Ok(self.raw_bytes.get(rel_path).and_then(|o| o.as_deref()))
    }

    pub(crate) fn read_raw_file(&mut self, staging: &str, rel_path: &str) -> Result<Option<String>> {
        match self.load_raw_bytes(staging, rel_path)? {
            Some(bytes) => {
                let text = std::str::from_utf8(bytes)
                    .with_context(|| format!("file `{rel_path}` is not valid UTF-8"))?;
                Ok(Some(text.to_string()))
            }
            None => Ok(None),
        }
    }

    fn read_lines(&mut self, staging: &str, rel_path: &str) -> Result<Vec<String>> {
        match self.load_raw_bytes(staging, rel_path)? {
            Some(bytes) => {
                let text = String::from_utf8_lossy(bytes);
                let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
                Ok(ps::split_lines(text))
            }
            None => Ok(Vec::new()),
        }
    }

    pub(crate) fn manifest(&mut self, staging: &str) -> Result<Option<Value>> {
        self.ensure_staging(staging);
        if self.manifest.is_none() {
            let manifest_file = ps::join(staging, "manifest.json");
            let loaded = if ps::exists(&manifest_file) {
                Some(util::read_json(&manifest_file)?)
            } else {
                None
            };
            self.manifest = Some(loaded);
        }
        Ok(self.manifest.as_ref().and_then(|m| m.clone()))
    }

    fn owned_group_of(&mut self, staging: &str, model: &str) -> Result<Option<i64>> {
        self.ensure_staging(staging);
        if self.owned_groups.is_none() {
            let mut groups = Vec::new();
            for name in ps::child_files(staging, "owned-g", ".txt") {
                let path = ps::join(staging, &name);
                let owned: Vec<String> = ps::read_lines(&path)?
                    .iter()
                    .map(|l| l.trim().to_string())
                    .collect();
                groups.push((name, owned));
            }
            self.owned_groups = Some(groups);
        }
        for (name, owned) in self.owned_groups.as_deref().unwrap_or(&[]) {
            if ps::is_in(model, owned) {
                let stem = &name[..name.len() - 4];
                return Ok(Some(ps::int(&Value::String(
                    OWNED_G_PREFIX.replace(stem, "").into_owned(),
                ))?));
            }
        }
        Ok(None)
    }

    fn ensure_math_loaded(&mut self, staging: &str) -> Result<()> {
        self.ensure_staging(staging);
        if self.math_loaded {
            return Ok(());
        }
        let units_file = ps::join(staging, "math\\units.json");
        let index_file = ps::join(staging, "math\\index.json");
        if ps::exists(&units_file) {
            let units = util::read_json(&units_file)?;
            for (kind, is_unit) in [("units", true), ("theories", false)] {
                for head in units[kind].as_array().into_iter().flatten() {
                    let Some(address) = head["address"].as_str().filter(|address| !address.is_empty()) else {
                        continue;
                    };
                    let addr = address.to_ascii_lowercase();
                    if is_unit {
                        self.math_units_by_address
                            .entry(addr.clone())
                            .or_insert_with(|| s(&head["object_id"]));
                    }
                    self.math_heads_by_address.entry(addr).or_insert_with(|| head.clone());
                    self.math_address_by_id.insert(ps::key(address), address.to_string());
                    for id in [head["id"].as_str(), head["object_id"].as_str()].into_iter().flatten() {
                        if !id.is_empty() {
                            self.math_address_by_id
                                .entry(ps::key(id))
                                .or_insert_with(|| address.to_string());
                        }
                    }
                }
            }
        }
        if !self.math_units_by_address.is_empty() && ps::exists(&index_file) {
            let index = util::read_json(&index_file)?;
            for obj in each(&index["projection"]["objects"]) {
                let id = s(&obj["id"]);
                let dest = s(&obj["destination"]);
                if !id.is_empty() {
                    self.math_objects_by_id.entry(id.clone()).or_insert_with(|| obj.clone());
                }
                if let Some(unit_id) = dest.strip_prefix("unit:")
                    && unit_id != id
                {
                    self.math_examples_by_unit
                        .entry(unit_id.to_string())
                        .or_default()
                        .push(obj.clone());
                }
            }
        }
        self.math_loaded = true;
        Ok(())
    }
}

fn scoped_same_book_others<'a>(cards: &'a Value, model: &str, cache: &BriefBatchCache) -> Vec<&'a Value> {
    let others = pipe(cards).into_iter().filter(|card| {
        ps::eq(&s(&card["type"]), "model")
            && !card["type"].is_null()
            && !truthy(&card["facet"])
            && !ps::eq(&s(&card["address"]), model)
    });
    let model_addr = model.to_ascii_lowercase();
    let Some(unit) = cache.math_heads_by_address.get(&model_addr)
        .filter(|_| cache.math_units_by_address.contains_key(&model_addr))
    else {
        return others.collect();
    };
    let Some(chapter_id) = unit["chapter_id"].as_str().filter(|id| !id.trim().is_empty()) else {
        return others.collect();
    };
    let cited_addresses: HashSet<String> = unit["cites"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|cite| cache.math_address_by_id.get(&ps::key(cite)))
        .map(|address| address.to_ascii_lowercase())
        .collect();
    others
        .filter(|other| {
            let address = s(&other["address"]).to_ascii_lowercase();
            cited_addresses.contains(&address)
                || cache.math_heads_by_address.get(&address)
                    .and_then(|head| head["chapter_id"].as_str())
                    .is_some_and(|other_chapter| ps::eq(other_chapter, chapter_id))
        })
        .collect()
}

/// The group the Model Card's source line names: the first `§x.y` it cites that a group's heading opens
/// with (`6.1 估计模型的实施`). A reorganized Literature tree renumbers the Cards, so neither the address
/// nor an old owned log tells the group any more (becker2025division/6|g is the paper's §6, group 13).
pub(crate) fn group_from_source(body: &str, groups: &[Value]) -> Option<i64> {
    for line in body.lines().filter(|l| l.contains("来源")) {
        for c in SOURCE_SECTION.captures_iter(line) {
            let number = &c[1];
            for g in groups {
                let opens = pipe(&g["headings"]).iter().any(|h| {
                    let h = s(h);
                    let head = h.trim();
                    head == number || head.strip_prefix(number).is_some_and(|rest| rest.starts_with([' ', '\u{3000}']))
                });
                if opens {
                    return g["n"].as_i64();
                }
            }
        }
    }
    None
}
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,4}\s").unwrap());

pub fn cli(argv: &[String]) -> Result<i32> {
    let a = Args::parse(argv, &["Staging", "Model", "Out"], &[])?;
    let staging = a.required("Staging")?;
    let model = a.required("Model")?;
    let out = a.required("Out")?;
    let mut zt = crate::zt::start()?;
    let summary = build(&mut zt, &staging, &model, &out)?;
    util::print_line(&ps::json_compact(&summary))?;
    Ok(0)
}

/// `$group -eq $n`-style match of a manifest group number.
fn same_number(v: &Value, n: i64) -> bool {
    match v {
        Value::Number(x) => x.as_f64() == Some(n as f64),
        Value::String(text) => ps::eq(text, &n.to_string()),
        Value::Bool(flag) => i64::from(*flag) == n,
        _ => false,
    }
}

/// Writes the pack to `out` and returns the summary line's object.
/// A mathematics unit's own passages (P1a M2.5, docs/math-digest-p1a-design.md §3): its statement,
/// its proof steps in the book's order (across sections, an Appendix included), and the examples the
/// settled projection gives to it, each with numbered lines. Empty for a Card that is no unit.
pub(crate) fn owned_passages(staging: &str, address: &str) -> Result<Vec<String>> {
    owned_passages_with_cache(staging, address, None)
}

fn owned_passages_with_cache(
    staging: &str,
    address: &str,
    mut cache: Option<&mut BriefBatchCache>,
) -> Result<Vec<String>> {
    let (unit, examples) = if let Some(c) = cache.as_deref_mut() {
        c.ensure_math_loaded(staging)?;
        let Some(object_id) = c.math_units_by_address.get(&address.to_ascii_lowercase()).cloned() else {
            return Ok(Vec::new());
        };
        let Some(unit) = c.math_objects_by_id.get(&object_id).cloned() else {
            return Ok(Vec::new());
        };
        let examples = c.math_examples_by_unit.get(&object_id).cloned().unwrap_or_default();
        (unit, examples)
    } else {
        let units_file = ps::join(staging, "math\\units.json");
        let index_file = ps::join(staging, "math\\index.json");
        if !ps::exists(&units_file) || !ps::exists(&index_file) {
            return Ok(Vec::new());
        }
        let units = util::read_json(&units_file)?;
        let Some(object_id) = pipe(&units["units"])
            .into_iter()
            .find(|u| ps::eq(&s(&u["address"]), address))
            .map(|u| s(&u["object_id"]))
            .filter(|o| !o.is_empty())
        else {
            return Ok(Vec::new());
        };
        let index = util::read_json(&index_file)?;
        let objects: Vec<Value> = each(&index["projection"]["objects"]).into_iter().cloned().collect();
        let Some(unit) = objects.iter().find(|o| s(&o["id"]) == object_id).cloned() else {
            return Ok(Vec::new());
        };
        let examples = objects
            .into_iter()
            .filter(|o| s(&o["destination"]) == format!("unit:{object_id}") && s(&o["id"]) != object_id)
            .collect();
        (unit, examples)
    };
    let section_no = |file: &str| file.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<u64>().unwrap_or(0);
    let mut local_lines: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    let mut text_of = |span: &Value| -> Result<Vec<String>> {
        let file = s(&span["section"]);
        let lines: Vec<String> = if let Some(c) = cache.as_deref_mut() {
            c.read_lines(staging, &format!("sections\\{file}"))?
        } else {
            if !local_lines.contains_key(&file) {
                let path = ps::join(staging, &format!("sections\\{file}"));
                local_lines.insert(file.clone(), if ps::exists(&path) { ps::read_lines(&path)? } else { Vec::new() });
            }
            local_lines[&file].clone()
        };
        let (a, b) = (span["line"].as_u64().unwrap_or(0) as usize, span["end"].as_u64().unwrap_or(0) as usize);
        // A line shared with another destination shows only this unit's columns (P1a, Astra round 19).
        let (c0, c1) = (span["col"].as_u64().map(|c| c as usize), span["end_col"].as_u64().map(|c| c as usize));
        Ok((a..=b)
            .filter(|n| *n >= 1 && *n <= lines.len())
            .map(|n| {
                let chars: Vec<char> = lines[n - 1].chars().collect();
                let from = if n == a { c0.unwrap_or(0).min(chars.len()) } else { 0 };
                let to = if n == b { c1.unwrap_or(chars.len()).min(chars.len()) } else { chars.len() };
                format!("{n}│ {}", chars[from..to.max(from)].iter().collect::<String>())
            })
            .collect())
    };
    let locator = |span: &Value| format!("`sections/{}:{}-{}`", s(&span["section"]), s(&span["line"]), s(&span["end"]));
    let mut out = vec!["## 本单元的原文（写这个单元只依据这些行；证明按书的顺序排列）".to_string(), String::new()];
    for span in each(&unit["statement"]) {
        out.push(format!("### 陈述 {}", locator(span)));
        out.extend(text_of(span)?);
        out.push(String::new());
    }
    let mut steps: Vec<&Value> = each(&unit["proof"]["steps"]);
    steps.sort_by_key(|st| (section_no(&s(&st["spans"][0]["section"])), st["spans"][0]["line"].as_u64().unwrap_or(0)));
    for st in steps {
        for span in each(&st["spans"]) {
            let label = s(&st["label"]);
            out.push(format!("### 证明{} {}", if label.is_empty() { String::new() } else { format!(" {label}") }, locator(span)));
            out.extend(text_of(span)?);
            out.push(String::new());
        }
    }
    for ex in &examples {
        for span in each(&ex["statement"]) {
            out.push(format!("### 属于本单元的例 {} {}", s(&ex["id"]), locator(span)));
            out.extend(text_of(span)?);
            out.push(String::new());
        }
    }
    Ok(out)
}

pub fn build(zt: &mut Zt, staging: &str, model: &str, out: &str) -> Result<Value> {
    build_with_cache(zt, staging, model, out, None)
}

pub(crate) fn tree_model_args(tree: &str, heads: &[String]) -> Value {
    json!({"tree": tree, "heads": heads, "include_bodies": true})
}

fn write_dependency_index(staging: &str, book: &str, tree: &Value) -> Result<Option<PathBuf>> {
    let identity = &tree["archive_identity"];
    let Some(revision) = tree["archive_revision"].as_u64().filter(|_| !identity.is_null()) else {
        return Ok(None);
    };
    let cards = tree["cards"].as_array().context("get_tree omitted dependency index Cards")?;
    let mut text = format!(
        "# 本书依赖索引\nOwner: Xingtong Chen\n\nbook: {book}\narchive_identity: {identity}\narchive_revision: {revision}\n\n\
         从下列地址选出相关卡片，用 `get_cards` 按地址读取正文。避免用 `search_cards` 扫描全库。\n\n"
    );
    for card in cards {
        let kind = card["type"].as_str().unwrap_or_default();
        let address = card["address"].as_str().unwrap_or_default();
        if !matches!(kind, "model" | "finding")
            || !address.split_once('/').is_some_and(|(key, _)| ps::eq(key, book))
        {
            continue;
        }
        let title = s(&card["title"]).split_whitespace().collect::<Vec<_>>().join(" ");
        text.push_str(&format!("- [[{address}]] {title} ({kind}"));
        for field in ["facet", "level"] {
            if let Some(value) = card[field].as_str().filter(|value| !value.is_empty()) {
                text.push_str(&format!(", {field}={value}"));
            }
        }
        text.push(')');

        let excerpt = card["excerpt"].as_str().or_else(|| card["body"].as_str()).unwrap_or_default();
        let excerpt = excerpt.split_whitespace().collect::<Vec<_>>().join(" ");
        if !excerpt.is_empty() {
            let mut chars = excerpt.chars();
            text.push_str(" — ");
            text.extend(chars.by_ref().take(160));
            if chars.next().is_some() {
                text.push('…');
            }
        }
        text.push('\n');
    }

    let models = std::path::absolute(staging)?.join("models");
    let mut path = models.join("dependency-index.md");
    let mut previous = std::fs::read_to_string(&path).ok();
    // Staging normally belongs to one book. An ad hoc context for another book gets its own index.
    if previous.as_deref().and_then(|md| md.lines().find_map(|line| line.strip_prefix("book: ")))
        .is_some_and(|previous_book| !ps::eq(previous_book, book))
    {
        let key = crate::canon::sha256_hex(book.to_ascii_lowercase().as_bytes());
        path = models.join(format!("dependency-index-{key}.md"));
        previous = std::fs::read_to_string(&path).ok();
    }
    if previous.as_deref() != Some(text.as_str()) {
        std::fs::create_dir_all(&models)?;
        util::write_atomic(&path, &text)?;
    }
    Ok(Some(path))
}

pub(crate) fn build_with_cache(
    zt: &mut Zt,
    staging: &str,
    model: &str,
    out: &str,
    mut cache: Option<&mut BriefBatchCache>,
) -> Result<Value> {
    // Mandatory parameters refuse an empty string, as PowerShell's binder does.
    for (name, value) in [("Staging", staging), ("Model", model), ("Out", out)] {
        if value.is_empty() {
            bail!("Cannot bind argument to parameter '{name}' because it is an empty string.");
        }
    }
    let key = model.split('/').next().unwrap_or_default().to_string();
    let (mut card, mut structure, mut found) = (None, None, None);
    if let Some(c) = cache.as_deref_mut() {
        c.ensure_staging(staging);
        c.prefetch_head_links(zt)?;
        card = c.head_cards_by_addr.get(model).cloned();
        structure = c.models_by_head.get(model).cloned();
        found = c.own_tree_by_key.get(&key).cloned();
    }
    let card = match card {
        Some(card) => card,
        None => super::get_card(zt, &json!(model))?,
    };
    let structure = match structure {
        Some(structure) => structure,
        None => super::read_one(zt, "get_model", json!({"at": model}))?,
    };
    let found = if let Some(found) = found {
        found
    } else {
        // The book's own tree, not search_cards: a search stops at 200 results.
        let found = super::read_one(zt, "get_tree", json!({"tree": key}))?;
        if let Some(c) = cache.as_deref_mut() {
            let identity = &found["archive_identity"];
            if let Some(revision) = found["archive_revision"].as_u64().filter(|_| !identity.is_null()) {
                if c.archive_revision.is_some()
                    && (c.archive_revision != Some(revision) || c.archive_identity.as_ref() != Some(identity))
                {
                    bail!("read_view_changed: archive changed while reading the tree for {key}");
                }
                c.sync_archive_view(revision, identity);
            }
            c.own_tree_by_key.insert(key.clone(), found.clone());
        }
        found
    };

    // Which group wrote the Model Card: the one its source line names first (a reorganized tree renumbers the
    // Cards, so an owned log may name an old address), then the owned log, then the address.
    let manifest = if let Some(c) = cache.as_deref_mut() {
        c.manifest(staging)?
    } else {
        let manifest_file = ps::join(staging, "manifest.json");
        if ps::exists(&manifest_file) { Some(util::read_json(&manifest_file)?) } else { None }
    };
    let mut group: Option<i64> = manifest
        .as_ref()
        .and_then(|m| group_from_source(&s(&card["body"]), &pipe(&m["groups"]).into_iter().cloned().collect::<Vec<_>>()));
    if group.is_none() {
        if let Some(c) = cache.as_deref_mut() {
            group = c.owned_group_of(staging, model)?;
        } else {
            for name in ps::child_files(staging, "owned-g", ".txt") {
                let path = ps::join(staging, &name);
                let owned: Vec<String> = ps::read_lines(&path)?.iter().map(|l| l.trim().to_string()).collect();
                if ps::is_in(model, &owned) {
                    let stem = &name[..name.len() - 4];
                    group = Some(ps::int(&Value::String(OWNED_G_PREFIX.replace(stem, "").into_owned()))?);
                    break;
                }
            }
        }
    }
    if group.unwrap_or(0) == 0
        && let Some(c) = GROUP_OF_ADDRESS.captures(model)
    {
        group = Some(ps::int(&Value::String(c[1].to_string()))?);
    }
    let anchor = group.filter(|g| *g != 0).map(|g| format!("{key}/{g}"));

    let anchor_card = match &anchor {
        Some(anchor) => {
            if let Some(c) = cache.as_deref_mut() {
                if let Some(cached) = c.anchor_cards.get(anchor).cloned() {
                    cached
                } else {
                    match read_calls(zt, &[("get_card", json!({ "at": anchor }))]) {
                        Ok(v) => {
                            let loaded = v.into_iter().next();
                            c.anchor_cards.insert(anchor.clone(), loaded.clone());
                            loaded
                        }
                        Err(_) => None,
                    }
                }
            } else {
                read_calls(zt, &[("get_card", json!({ "at": anchor }))]).ok().and_then(|v| v.into_iter().next())
            }
        }
        None => None,
    };

    let mut md = String::new();
    let mut line = |text: &str| {
        md.push_str(text);
        md.push_str("\r\n");
    };
    line(&format!("# 模型上下文：[[{model}]]"));
    line("");
    let level = s(&structure["level"]);
    let level_name = if ps::eq(&level, "concept") && !structure["level"].is_null() {
        "第 1 层，概念模型（concept）"
    } else if ps::eq(&level, "formal") && !structure["level"].is_null() {
        "第 2 层，形式模型（formal）"
    } else if ps::eq(&level, "empirical") && !structure["level"].is_null() {
        "第 3 层，实证模型（empirical）"
    } else {
        "未定（按模型说明第 0 步决定）"
    };
    line(&format!("细化层级：{level_name}"));
    line("");
    line("## 模型卡（DeepSeek 写的原稿，需要对照原文核实）");
    line("");
    line(&format!("**{}**", s(&card["title"])));
    line("");
    line(s(&card["body"]).trim());
    line("");
    if !pipe(&structure["parts"]).is_empty() {
        line("## 已有的模型分卡");
        line("");
        for part in each(&structure["parts"]) {
            let filed_elsewhere = ps::is_false(&part["filed"]);
            let place = if filed_elsewhere { "（归档在别处，由模型卡的 Link 纳入）" } else { "" };
            let also = pipe(&part["also"]).iter().map(|x| format!("[[{}]]", s(&x["address"]))).collect::<Vec<_>>().join("、");
            let emphasis = if truthy(&part["emphasis"]) { format!(" ({})", s(&part["emphasis"])) } else { String::new() };
            let also = if also.is_empty() { String::new() } else { format!("（也属于 {also}）") };
            line(&format!("- [[{}]] `{}`{emphasis}{place}{also}：{}", s(&part["address"]), s(&part["facet"]), s(&part["title"])));
        }
        line("");
        if !pipe(&structure["relations"]).is_empty() {
            line("已有的关系（类型取自 Link 紧前的词；refers 表示没有关系词）：");
            line("");
            for relation in each(&structure["relations"]) {
                line(&format!(
                    "- [[{}]] → [[{}]] `{}`：{}",
                    s(&relation["from"]),
                    s(&relation["to"]),
                    s(&relation["kind"]),
                    s(&relation["note"])
                ));
            }
            line("");
        }
    }
    let neighbours = pipe(&structure["neighbours"]);
    if !neighbours.is_empty() {
        line("## 模型外的邻居（与模型的卡互相链接的卡，带关系类型）");
        line("");
        for n in neighbours {
            line(&format!(
                "- [[{}]] → [[{}]] `{}`（{}）：{}",
                s(&n["from"]),
                s(&n["to"]),
                s(&n["kind"]),
                s(&n["card"]["title"]),
                s(&n["note"])
            ));
        }
        line("");
    }
    let part_addresses: Vec<String> = pipe(&structure["parts"]).iter().map(|p| s(&p["address"])).collect();
    let inbound: Vec<&Value> =
        pipe(&card["inbound"]).into_iter().filter(|r| !ps::is_in(&s(&r["address"]), &part_addresses)).filter(|r| !r.is_null()).collect();
    if !inbound.is_empty() {
        line("## 讨论这个模型的卡片（链接到它）");
        line("");
        for r in inbound {
            line(&format!("- [[{}]]（{}）{}", s(&r["address"]), s(&r["workspace"]), s(&r["title"])));
        }
        line("");
    }
    let outbound: Vec<&Value> = pipe(&card["outbound"]).into_iter().filter(|r| !truthy(&r["broken"])).filter(|r| !r.is_null()).collect();
    if !outbound.is_empty() {
        line("## 模型卡链接的卡片（改写时保留这些链接）");
        line("");
        for r in outbound {
            line(&format!("- [[{}]]（{}）{}", s(&r["address"]), s(&r["workspace"]), s(&r["title"])));
        }
        line("");
    }

    // S1 pre-compile model-map: expose all ordered source spans and spanned groups for canonical models.
    if let Some((canon_id, spans, groups)) = crate::model_map::allocated_model_info(staging, model) {
        line(&format!("## 规范模型跨组原文范围（model-map：`{canon_id}`）"));
        line("");
        if !groups.is_empty() {
            let g_list = groups.iter().map(|g| format!("第 {g} 组")).collect::<Vec<_>>().join("、");
            line(&format!("本规范模型跨越以下分组：{g_list}。"));
            line("");
            if let Some(m) = &manifest {
                for &g_num in &groups {
                    if let Some(ge) = pipe(&m["groups"]).into_iter().find(|e| same_number(&e["n"], g_num as i64)) {
                        for name in pipe(&ge["sections"]) {
                            let path = ps::join(staging, &format!("sections\\{}", s(name)));
                            line(&format!("- 第 {g_num} 组小节：`{path}`"));
                        }
                    }
                }
                line("");
            }
        }
        for sp in &spans {
            line(&format!("- 原文范围：`{sp}`"));
        }
        line("");
    }
    let entry = match (&manifest, group.filter(|g| *g != 0)) {
        (Some(m), Some(g)) => pipe(&m["groups"]).into_iter().find(|e| same_number(&e["n"], g)).cloned(),
        _ => None,
    };
    // A mathematics unit reads its own passages first (P1a M2.5); its group's sections stay a lookup.
    let mut local_cache = BriefBatchCache::default();
    let owned = owned_passages_with_cache(
        staging,
        model,
        Some(cache.as_deref_mut().unwrap_or(&mut local_cache)),
    )?;
    for text in &owned {
        line(text);
    }
    line("## 来源");
    line("");
    let body = s(&card["body"]);
    let sources: Vec<&str> = body.split('\n').filter(|l| l.contains("来源")).collect();
    if !sources.is_empty() {
        line(&format!("模型卡的来源行：{}", sources.join(" / ")));
        line("");
    }
    let g = group.unwrap_or(0);
    let anchor_text = anchor.clone().unwrap_or_default();
    if let Some(entry) = &entry {
        let headings = pipe(&entry["headings"]).iter().map(|h| s(h)).collect::<Vec<_>>().join("；");
        line(&format!("第 {g} 组（锚点 [[{anchor_text}]]），{}；小节：{headings}。", s(&entry["chapter"])));
        line("");
        if owned.is_empty() {
            line(&format!("DeepSeek 写这张模型卡时读的就是这一组的原文：`{}`。小节文件与其中的标题（行号: 标题）：", s(&entry["file"])));
        } else {
            line(&format!("本单元所在组的原文（只供查找上下文；单元只依据上面“本单元的原文”）：`{}`。小节文件与其中的标题（行号: 标题）：", s(&entry["file"])));
        }
        line("");
        for name in pipe(&entry["sections"]) {
            let rel = format!("sections\\{}", s(name));
            let path = ps::join(staging, &rel);
            line(&format!("- `{path}`"));
            let lines = if let Some(c) = cache.as_deref_mut() {
                c.read_lines(staging, &rel)?
            } else if ps::exists(&path) {
                ps::read_lines(&path)?
            } else {
                Vec::new()
            };
            for (n, text) in lines.iter().enumerate() {
                if HEADING.is_match(text) {
                    line(&format!("  - {}: {}", n + 1, text.trim()));
                }
            }
        }
        line("");
    } else if g != 0 {
        line(&format!(
            "第 {g} 组（锚点 [[{anchor_text}]]）。暂存目录里没有 manifest.json：用 Select-String 在 `{staging}\\sections\\*.md` 或 `{staging}\\book.zh.md` 里找来源小节；若暂存目录不在，用 scholar_archive_* 工具读原书。"
        ));
        line("");
    } else {
        line(&format!("找不到这张模型卡所属的组：按来源行在 `{staging}\\book.zh.md` 里检索，或用 scholar_archive_* 工具读原书。"));
        line("");
    }
    let index = match &manifest {
        Some(m) => s(&m["index"]),
        None => ps::join(staging, "sections\\index.md"),
    };
    let source = match &manifest {
        Some(m) => s(&m["source"]),
        None => String::new(),
    };
    for (label, path) in [("全书索引", index), ("全书合并文本", ps::join(staging, "book.zh.md")), ("双语原文（只读）", source.clone())] {
        if !path.is_empty() && ps::exists(&path) {
            line(&format!("- {label}：`{path}`"));
        }
    }
    line("");
    // The chapter's endnotes: the definitions a model may need but the digest range leaves out
    // (R310). Read-only reference text, with the chapter's missing notes kept visible.
    let chapter = entry.as_ref().map(|e| s(&e["chapter"])).unwrap_or_default();
    let notes_block = if chapter.is_empty() {
        None
    } else {
        manifest
            .as_ref()
            .and_then(|m| m["notes"]["chapters"].as_array())
            .and_then(|list| list.iter().find(|c| ps::eq(&s(&c["chapter"]), &chapter) && c["present"] == true))
            .and_then(|record| crate::prepare::notes::reference_block(record, &source))
    };
    if let Some(block) = notes_block {
        for text in block.lines() {
            line(text);
        }
    }

    if let Some(anchor_card) = &anchor_card {
        line(&format!("## 本组锚点卡 [[{anchor_text}]]：这一部分在全书中的位置"));
        line("");
        line(&format!("**{}**", s(&anchor_card["title"])));
        line("");
        let mut body = s(&anchor_card["body"]).trim().to_string();
        if ps::len16(&body) > 1600 {
            body = ps::cut16(&body, 1600) + "……";
        }
        line(&body);
        line("");
    }

    let others = scoped_same_book_others(&found["cards"], model, cache.as_deref().unwrap_or(&local_cache));
    if !others.is_empty() {
        line("## 本书的其他模型（可链接；不要重复它们的内容）");
        line("");
        for other in others {
            let level = if truthy(&other["level"]) { format!(" ({})", s(&other["level"])) } else { String::new() };
            line(&format!("- [[{}]] {}{level}", s(&other["address"]), s(&other["title"])));
        }
        line("");
    }
    // The building blocks of other books' models (#212, owner decision 4): a plan imports one with a
    // take (its address; `"block": true` for a 整块 block) instead of restating it.
    // Read once per steady archive_revision via 1 x list_trees({}) + 1 x export_titles({}) so
    // Connection (`~n`) trees stay excluded and Topic+Lit `models > 0` roots preserve exact
    // address_order without 70+ get_tree calls.
    let catalogue = if let Some(lines) = cache
        .as_deref()
        .and_then(|c| c.catalogue_lines_by_key.get(&key.to_ascii_lowercase()).cloned())
    {
        lines
    } else {
        let mut owned_trees: Option<Vec<(String, Vec<Value>)>> = None;
        let trees_ref: &[(String, Vec<Value>)] = if let Some(c) = cache.as_deref()
            && let Some(trees) = c.other_catalogue_trees.as_ref()
        {
            trees.as_slice()
        } else {
            let expected_rev = cache.as_deref().and_then(|c| c.archive_revision);
            let trees = fetch_other_catalogue_trees(zt, expected_rev)?;
            if let Some(c) = cache.as_deref_mut() {
                c.other_catalogue_trees = Some(trees);
                c.other_catalogue_trees.as_deref().unwrap()
            } else {
                owned_trees.insert(trees).as_slice()
            }
        };
        let rows: Vec<Value> = trees_ref
            .iter()
            .filter(|(tree, _)| !ps::eq(tree, &key))
            .flat_map(|(_, cards)| cards.iter().cloned())
            .collect();
        let lines = block_catalogue(&rows, &key, 40);
        if let Some(c) = cache.as_deref_mut() {
            c.catalogue_lines_by_key
                .insert(key.to_ascii_lowercase(), lines.clone());
        }
        lines
    };
    if !catalogue.is_empty() {
        line("## 其他书的构件（可引入：plan 的 take 写它的地址，整块的加 \"block\": true；不要写复本）");
        line("");
        for entry in catalogue {
            line(&entry);
        }
        line("");
    }

    let dependency_index = match cache.as_deref_mut() {
        Some(c) => match c.dependency_index_by_key.get(&key).filter(|path| path.is_file()) {
            Some(path) => Some(path.clone()),
            None => {
                let path = write_dependency_index(staging, &key, &found)?;
                if let Some(path) = &path {
                    c.dependency_index_by_key.insert(&key, path.clone());
                }
                path
            }
        },
        None => write_dependency_index(staging, &key, &found)?,
    };
    util::write_text(out, &md)?;
    let mut sections: Vec<Value> = match &entry {
        Some(e) => pipe(&e["sections"]).into_iter().cloned().collect(),
        None => Vec::new(),
    };
    // S1 cross-group canonical models: include all spanned groups' sections in machine-readable
    // `sections` (anchor group first, then remaining spanned groups) so empirical table extraction
    // searches the model's own spanned groups before unrelated book groups (Astra #8).
    if let (Some(m), Some((_, _, spanned_groups))) = (&manifest, crate::model_map::allocated_model_info(staging, model)) {
        for g_num in spanned_groups {
            if let Some(ge) = pipe(&m["groups"]).into_iter().find(|e| same_number(&e["n"], g_num as i64)) {
                for name in pipe(&ge["sections"]) {
                    if !sections.contains(name) {
                        sections.push(name.clone());
                    }
                }
            }
        }
    }
    Ok(json!({
        "model": model,
        "group": group,
        "anchor": anchor,
        "sections": sections,
        "parts": pipe(&structure["parts"]).len(),
        "context": out,
        "dependency_index": dependency_index,
    }))
}

fn fetch_other_catalogue_trees(zt: &mut Zt, expected_revision: Option<u64>) -> Result<Vec<(String, Vec<Value>)>> {
    let answers = read_calls(zt, &[("list_trees", json!({})), ("export_titles", json!({}))])?;
    let trees_reply = answers.first().context("list_trees returned no answer")?;
    let titles_reply = answers.get(1).context("export_titles returned no answer")?;
    let titles = titles_reply["titles"]
        .as_array()
        .context("incomplete block_catalogue title export")?;
    if titles_reply["complete"] != true || titles_reply["count"].as_u64() != Some(titles.len() as u64) {
        bail!("incomplete block_catalogue title export");
    }
    if let Some(expected) = expected_revision
        && titles_reply["archive_revision"].as_u64() != Some(expected)
    {
        bail!("read_view_changed: block_catalogue archive revision changed");
    }
    let mut by_tree: HashMap<String, Vec<Value>> = HashMap::new();
    for row in titles {
        let tree = s(&row["tree"]);
        if !tree.is_empty() {
            by_tree.entry(tree).or_default().push(row.clone());
        }
    }
    let tree_list = trees_reply["trees"]
        .as_array()
        .context("incomplete list_trees response: missing trees array")?;
    let mut out = Vec::new();
    for t in tree_list {
        if ps::int(&t["models"]).unwrap_or(0) > 0 {
            let tree = s(&t["tree"]);
            let cards = by_tree.remove(&tree).unwrap_or_default();
            out.push((tree, cards));
        }
    }
    Ok(out)
}

/// The building blocks other books' models offer (#212): for each Model Card outside the book `key`,
/// its setting (the first Side successor whose facet starts with 设定, a 整块 block) and up to three
/// result Cards (结果, 命题, 定理, 引理, 推论), one line each. Books take turns, one model each, so a list
/// cut at `max` lines still shows every book.
pub(crate) fn block_catalogue(rows: &[Value], key: &str, max: usize) -> Vec<String> {
    let own = format!("{key}/");
    let is_model = |r: &Value| ps::eq(&s(&r["type"]), "model");
    let heads: Vec<_> = rows.iter()
        .filter(|r| is_model(r) && !truthy(&r["facet"]))
        .map(|r| (s(&r["address"]), r))
        .filter(|(at, _)| !at.starts_with(&own))
        .collect();
    let mut parts_by_head: HashMap<&str, Vec<&Value>> =
        heads.iter().map(|(at, _)| (at.as_str(), Vec::new())).collect();
    // A nested part matched every ancestor head's prefix in the original scan.
    for part in rows.iter().filter(|r| is_model(r) && truthy(&r["facet"])) {
        let at = s(&part["address"]);
        if at.starts_with(&own) {
            continue;
        }
        for (end, _) in at.match_indices('|') {
            if let Some(group) = parts_by_head.get_mut(&at[..end]) {
                group.push(part);
            }
        }
    }
    let mut book_index = HashMap::<String, usize>::new();
    let mut books: Vec<Vec<Vec<String>>> = Vec::new();
    for (at, head) in &heads {
        let mut out = Vec::new();
        let parts = &parts_by_head[at.as_str()];
        out.push(format!("- [[{at}]] {}", s(&head["title"])));
        let setting = parts.iter().find(|r| {
            let rest = &s(&r["address"])[at.len() + 1..];
            !rest.contains('|') && rest.chars().all(|c| c.is_ascii_lowercase()) && s(&r["facet"]).starts_with("设定")
        });
        if let Some(setting) = setting {
            out.push(format!("  - 整块 [[{}]] {}", s(&setting["address"]), s(&setting["title"])));
        }
        let results = parts
            .iter()
            .filter(|r| ["结果", "命题", "定理", "引理", "推论"].iter().any(|p| s(&r["facet"]).starts_with(p)))
            .take(3);
        for r in results {
            out.push(format!("  - 单卡 [[{}]] {}", s(&r["address"]), s(&r["title"])));
        }
        let book = at.split('/').next().unwrap_or_default().to_string();
        let index = *book_index.entry(book).or_insert_with(|| {
            books.push(Vec::new());
            books.len() - 1
        });
        books[index].push(out);
    }
    let mut out = Vec::new();
    let mut queue: std::collections::VecDeque<_> = books.into_iter().map(Vec::into_iter).collect();
    while out.len() < max {
        let Some(mut models) = queue.pop_front() else { break };
        if let Some(lines) = models.next() {
            out.extend(lines);
            if !models.as_slice().is_empty() {
                queue.push_back(models);
            }
        }
    }
    out.truncate(max);
    out
}

#[cfg(test)]
mod tests {
    use super::{BriefBatchCache, block_catalogue, scoped_same_book_others};
    use serde_json::{Value, json};
    use crate::ps::{self, s, truthy};

    #[test]
    fn p4_12_same_book_dependency_index_reuses_and_refreshes_the_archive_view() {
        use std::{fs, path::Path, process::Command};
        use std::time::{Duration, UNIX_EPOCH};

        const STAGING_ENV: &str = "ZT_P412_CONTEXT_STAGING";
        const MCP_ENV: &str = "ZT_P412_CONTEXT_MCP";
        const EXE_ENV: &str = "ZT_P412_CONTEXT_TEST_EXE";
        const TEST: &str = "model::context::tests::p4_12_same_book_dependency_index_reuses_and_refreshes_the_archive_view";

        if std::env::var_os(MCP_ENV).is_some() {
            serve_dependency_index_fixture(Path::new(&std::env::var_os(STAGING_ENV).unwrap()));
            return;
        }
        let Some(staging) = std::env::var_os(STAGING_ENV).map(std::path::PathBuf::from) else {
            // Isolate ZT_CHECK_ZT and the fixture from other tests and the installed archive.
            let staging = tempfile::tempdir().unwrap();
            let exe = std::env::current_exe().unwrap();
            #[cfg(windows)]
            let (name, script) = ("dependency-index-mcp.cmd", format!(
                "@echo off\r\nset \"{MCP_ENV}=1\"\r\n\"%{EXE_ENV}%\" --exact {TEST} --nocapture\r\n"
            ));
            #[cfg(unix)]
            let (name, script) = ("dependency-index-mcp", format!(
                "#!/bin/sh\nexport {MCP_ENV}=1\nexec \"${EXE_ENV}\" --exact {TEST} --nocapture\n"
            ));
            let shim = staging.path().join(name);
            fs::write(&shim, script).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
            }
            let output = Command::new(&exe).args(["--exact", TEST, "--nocapture"])
                .env(STAGING_ENV, staging.path()).env(EXE_ENV, &exe).env("ZT_CHECK_ZT", shim)
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success() && stdout.contains("1 passed"), "{stdout}\n{}",
                String::from_utf8_lossy(&output.stderr));
            return;
        };

        let revision_file = staging.join("archive-revision.txt");
        fs::write(&revision_file, "40").unwrap();
        let identity = json!("dependency-index-fixture");
        let mut zt = crate::zt::start().unwrap();
        let mut cache = BriefBatchCache::default();
        let mut build = |model, name: &str, revision| {
            cache.sync_archive_view(revision, &identity);
            let out = staging.join(name);
            super::build_with_cache(&mut zt, staging.to_str().unwrap(), model, out.to_str().unwrap(), Some(&mut cache))
                .expect("build a model's context from the fixture archive")
        };
        let index_path = |summary: &Value| {
            let path = summary["dependency_index"].as_str().filter(|path| !path.is_empty())
                .expect("the context summary must name the same-book dependency index");
            let path = fs::canonicalize(staging.join(path)).expect("dependency index file exists");
            assert!(path.starts_with(fs::canonicalize(&staging).unwrap()), "index is outside staging: {path:?}");
            path
        };
        let trace = || fs::read_to_string(staging.join("get-tree.log")).unwrap();

        let first = build("IndexBook/1|a", "model-a.md", 40);
        assert_eq!(trace().lines().collect::<Vec<_>>(), ["IndexBook"]);
        let path = index_path(&first);
        let contents = fs::read_to_string(&path).unwrap();
        for entry in ["IndexBook/1|a", "模型甲", "IndexBook/1|b", "模型乙", "IndexBook/1|c", "初始发现"] {
            assert!(contents.contains(entry), "same-book index omitted {entry}: {contents}");
        }
        for unrelated in ["IndexBook/1|d", "OtherBook/1|a"] {
            assert!(!contents.contains(unrelated), "same-book index included {unrelated}: {contents}");
        }

        fs::File::options().write(true).open(&path).unwrap().set_times(
            fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
        ).unwrap();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        let second = build("IndexBook/1|b", "model-b.md", 40);
        assert_eq!(index_path(&second), path, "models in the same book must share the index");
        assert_eq!(trace().lines().collect::<Vec<_>>(), ["IndexBook"], "steady revision re-fetched get_tree");
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified, "steady revision rewrote the index");

        fs::write(&revision_file, "41").unwrap();
        let refreshed = build("IndexBook/1|b", "model-b-refreshed.md", 41);
        assert_eq!(trace().lines().collect::<Vec<_>>(), ["IndexBook", "IndexBook"], "revision change must read a fresh tree once");
        let updated = fs::read_to_string(index_path(&refreshed)).unwrap();
        for entry in ["IndexBook/1|a", "IndexBook/1|b", "IndexBook/1|e", "修订后的发现"] {
            assert!(updated.contains(entry), "refreshed index omitted {entry}: {updated}");
        }
        assert!(!updated.contains("IndexBook/1|c") && !updated.contains("初始发现"), "stale Finding remains: {updated}");
    }

    fn serve_dependency_index_fixture(staging: &std::path::Path) {
        use std::{fs, io::{self, BufRead, Write}};

        let card = |address: &str, kind: &str, title: &str| json!({
            "address": address, "tree": address.split('/').next().unwrap(), "type": kind,
            "title": title, "workspace": "agent", "kind": "regular", "body": "档案中的卡片正文。",
            "inbound": [], "outbound": [],
        });
        let mut stdout = io::stdout().lock();
        for line in io::stdin().lock().lines() {
            let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let Some(id) = request.get("id") else { continue };
            let revision = fs::read_to_string(staging.join("archive-revision.txt")).unwrap().parse::<u64>().unwrap();
            let models = [card("IndexBook/1|a", "model", "模型甲"), card("IndexBook/1|b", "model", "模型乙")];
            let finding = if revision == 40 {
                card("IndexBook/1|c", "finding", "初始发现")
            } else {
                card("IndexBook/1|e", "finding", "修订后的发现")
            };
            let reply = match request["method"].as_str().unwrap() {
                "initialize" => json!({"serverInfo": {"version": "dependency-index-fixture"}}),
                "tools/call" => {
                    let args = &request["params"]["arguments"];
                    let value = match request["params"]["name"].as_str().unwrap() {
                        "get_card" => match args["at"].as_str().unwrap() {
                            "IndexBook/1|a" => models[0].clone(),
                            "IndexBook/1|b" => models[1].clone(),
                            "IndexBook/1" => card("IndexBook/1", "idea", "本组锚点"),
                            address => panic!("unexpected Card request: {address}"),
                        },
                        "get_model" => json!({"head": args["at"], "parts": [], "level": "concept"}),
                        "get_tree" => {
                            let tree = args["tree"].as_str().unwrap();
                            assert_eq!(tree, "IndexBook");
                            let mut trace = fs::OpenOptions::new().create(true).append(true)
                                .open(staging.join("get-tree.log")).unwrap();
                            writeln!(trace, "{tree}").unwrap();
                            json!({"tree": tree, "archive_revision": revision, "archive_identity": "dependency-index-fixture",
                                "cards": [models[0], models[1], finding, card("IndexBook/1|d", "idea", "本书想法")]})
                        }
                        "list_trees" => json!({"trees": [{"tree": "IndexBook", "models": 2}, {"tree": "OtherBook", "models": 1}]}),
                        "export_titles" => json!({"complete": true, "count": 1, "archive_revision": revision,
                            "titles": [card("OtherBook/1|a", "model", "别书模型")]}),
                        tool => panic!("unexpected MCP tool: {tool}"),
                    };
                    json!({"structuredContent": value})
                }
                method => panic!("unexpected MCP method: {method}"),
            };
            writeln!(stdout, "{}", json!({"jsonrpc": "2.0", "id": id, "result": reply})).unwrap();
            stdout.flush().unwrap();
        }
    }

    fn reference_block_catalogue(rows: &[Value], key: &str, max: usize) -> Vec<String> {
        let own = format!("{key}/");
        let is_model = |r: &Value| ps::eq(&s(&r["type"]), "model");
        let mut books: Vec<(String, Vec<Vec<String>>)> = Vec::new();
        for head in rows.iter().filter(|r| is_model(r) && !truthy(&r["facet"]) && !s(&r["address"]).starts_with(&own)) {
            let mut out = Vec::new();
            let at = s(&head["address"]);
            let under = format!("{at}|");
            let parts = rows.iter().filter(|r| is_model(r) && truthy(&r["facet"]) && s(&r["address"]).starts_with(&under)).collect::<Vec<_>>();
            out.push(format!("- [[{at}]] {}", s(&head["title"])));
            let setting = parts.iter().find(|r| {
                let rest = &s(&r["address"])[under.len()..];
                !rest.contains('|') && rest.chars().all(|c| c.is_ascii_lowercase()) && s(&r["facet"]).starts_with("设定")
            });
            if let Some(setting) = setting {
                out.push(format!("  - 整块 [[{}]] {}", s(&setting["address"]), s(&setting["title"])));
            }
            let results = parts
                .iter()
                .filter(|r| ["结果", "命题", "定理", "引理", "推论"].iter().any(|p| s(&r["facet"]).starts_with(p)))
                .take(3);
            for r in results {
                out.push(format!("  - 单卡 [[{}]] {}", s(&r["address"]), s(&r["title"])));
            }
            let book = at.split('/').next().unwrap_or_default().to_string();
            match books.iter_mut().find(|(b, _)| *b == book) {
                Some((_, models)) => models.push(out),
                None => books.push((book, vec![out])),
            }
        }
        let mut out = Vec::new();
        let rounds = books.iter().map(|(_, models)| models.len()).max().unwrap_or(0);
        for k in 0..rounds {
            for (_, models) in &books {
                if let Some(lines) = models.get(k) {
                    out.extend(lines.iter().cloned());
                }
            }
        }
        out.truncate(max);
        out
    }

    #[test]
    fn block_catalogue_matches_the_nested_scan_at_every_cap() {
        let rows: Vec<_> = [
            ("A/1|a|x", "设定：嵌套"), ("A/1", ""), ("B/1", ""),
            ("A/1|b", "设定：直接"), ("A/1|c", "设定：第二个"),
            ("A/1|a", ""), ("A/1|a|x|a", "结果"),
            ("B/1|a", "推论"), ("B/1|b", "引理"),
            ("A/1|a|b", "定理"), ("A/1|d", "命题"), ("A/1|e", "引理"),
            ("A/2", ""), ("B/2", ""), ("A/2|a", "推论"),
            ("Own/1", ""), ("Own/1|a", "命题"), ("C/1", ""),
        ].into_iter().map(|(at, facet)| json!({
            "address": at, "title": at, "type": "model", "facet": facet,
        })).chain([json!({"address":"A/1|f","type":"idea","facet":"定理"})]).collect();
        for cap in 0..=rows.len() + 1 {
            assert_eq!(block_catalogue(&rows, "Own", cap), reference_block_catalogue(&rows, "Own", cap));
        }
    }


    fn same_book_fixture(cites: &[&str]) -> (tempfile::TempDir, Value) {
        let dir = tempfile::tempdir().unwrap();
        let math = dir.path().join("math");
        std::fs::create_dir(&math).unwrap();
        let units = json!({
            "units": [
                {"address": "K/1|a", "chapter_id": "ch1", "id": "定理 1.20"},
                {"address": "K/1|b", "chapter_id": "ch1", "object_id": "ch1:theorem:1.21"},
                {"address": "K/1|c", "chapter_id": "ch1"},
                {"address": "K/1|d", "chapter_id": "ch1"},
                {"address": "K/2|a", "chapter_id": "ch2", "cites": cites},
                {"address": "K/2|b", "chapter_id": "CH2"},
                {"address": "K/2|b|1", "chapter_id": "ch2"},
                {"address": "K/3|a", "chapter_id": "ch3"},
                {"address": "K/4|a", "chapter_id": " "}
            ],
            "theories": [{"address": "K/2|t", "chapter_id": "ch2"}]
        });
        std::fs::write(math.join("units.json"), units.to_string()).unwrap();
        let mut cards: Vec<Value> = [
            "K/3|a", "K/1|b", "K/2|a", "K/2|t", "K/1|c", "K/2|b", "K/1|a", "K/1|d", "K/4|a", "K/4|b",
        ]
        .into_iter()
        .map(|address| json!({"address": address, "type": "model"}))
        .collect();
        cards.extend([
            json!({"address": "K/2|b|1", "type": "model", "facet": "result"}),
            json!({"address": "K/2|c", "type": "idea"}),
            json!({"address": "K/2|d", "type": null}),
        ]);
        (dir, json!(cards))
    }

    fn same_book_addresses<'a>(cards: &'a Value, model: &str, cache: &BriefBatchCache) -> Vec<&'a str> {
        scoped_same_book_others(cards, model, cache)
            .into_iter()
            .map(|card| card["address"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn math_unit_catalogue_keeps_chapter_heads_and_resolves_citations_in_card_order() {
        let (dir, cards) = same_book_fixture(&["定理 1.20", "CH1:THEOREM:1.21", "k/1|d"]);
        let mut cache = BriefBatchCache::default();
        cache.ensure_math_loaded(&dir.path().to_string_lossy()).unwrap();
        assert_eq!(
            same_book_addresses(&cards, "k/2|a", &cache),
            ["K/1|b", "K/2|t", "K/2|b", "K/1|a", "K/1|d"],
        );
    }

    #[test]
    fn math_unit_catalogue_skips_unallocated_citations() {
        let (dir, cards) = same_book_fixture(&["定理 1.20", "外部引理", "OtherBook/1|b"]);
        let mut cache = BriefBatchCache::default();
        cache.ensure_math_loaded(&dir.path().to_string_lossy()).unwrap();
        assert_eq!(same_book_addresses(&cards, "K/2|a", &cache), ["K/2|t", "K/2|b", "K/1|a"]);
    }

    #[test]
    fn same_book_catalogue_keeps_all_heads_when_unit_chapter_is_unavailable() {
        let (dir, cards) = same_book_fixture(&[]);
        let mut cache = BriefBatchCache::default();
        cache.ensure_math_loaded(&dir.path().to_string_lossy()).unwrap();
        let all_heads = &cards.as_array().unwrap()[..10];
        for model in ["K/4|a", "K/4|b", "K/2|t"] {
            let expected: Vec<&Value> = all_heads.iter().filter(|card| card["address"] != model).collect();
            assert_eq!(scoped_same_book_others(&cards, model, &cache), expected);
        }

        let without_units = tempfile::tempdir().unwrap();
        cache.ensure_math_loaded(&without_units.path().to_string_lossy()).unwrap();
        assert!(cache.math_heads_by_address.is_empty() && cache.math_address_by_id.is_empty());
        assert_eq!(
            same_book_addresses(&cards, "K/2|a", &cache),
            ["K/3|a", "K/1|b", "K/2|t", "K/1|c", "K/2|b", "K/1|a", "K/1|d", "K/4|a", "K/4|b"],
        );
    }

    // #212 (I7 of #205): the architect sees the building blocks of other books' models, so a plan can
    // import one (owner decision 4) instead of restating it: per model its setting (a 整块 block) and
    // a few result Cards; this book's models and Cards that are no model's parts stay out; the list
    // stops at `max` lines.
    // 2026-11-09, the live migration of the empirical models: zt-literature-organize renumbered the trees, so
    // `becker2025division/6|g` (the paper's §6) read as group 6 (§4) by its address, and an owned log still named
    // `ebrill2001modern/5|a` from before the reorganization. The Model Card's source line names its sections.
    #[test]
    fn the_source_line_names_the_models_group() {
        let groups = vec![
            json!({"n": 6, "headings": ["4 封闭经济中的劳动分工", "4.1 封闭经济中的利润最大化"]}),
            json!({"n": 12, "headings": ["5.2 基准模型中的开放经济均衡"]}),
            json!({"n": 13, "headings": ["6 模型的结构估计与量化", "6.1 估计模型的实施", "6.2 出口固定成本"]}),
        ];
        assert_eq!(super::group_from_source("问题。\n\n来源：[[B]] §6、§6.1、§6.2", &groups), Some(13));
        assert_eq!(super::group_from_source("来源：[[B]] §5.2", &groups), Some(12));
        assert_eq!(super::group_from_source("来源：[[B]] §5", &groups), None, "5 is no heading's number (5.2 is another section)");
        assert_eq!(super::group_from_source("没有来源行。", &groups), None);
    }

    #[test]
    fn the_catalogue_lists_other_books_settings_and_results() {
        let row = |address: &str, title: &str, facet: Option<&str>| json!({ "address": address, "title": title, "facet": facet, "type": "model" });
        let rows = vec![
            row("A2020/2|a", "模型 A：要素偏向", None),
            row("A2020/2|a|a", "设定：两种要素", Some("设定")),
            row("A2020/2|a|a|a", "符号表", Some("符号表与读法")),
            row("A2020/2|a|a|1", "第 1 章：直觉", Some("第 1 章：直觉")),
            row("A2020/2|a|a|1|a", "结果：偏向", Some("结果：偏向")),
            row("A2020/2|a|a|2|a", "命题 2：唯一", Some("命题 2")),
            row("B2021/4|a", "模型 B：本书", None),
            row("B2021/4|a|a", "设定：本书", Some("设定")),
            json!({ "address": "A2020/1", "title": "一张想法卡", "facet": null, "type": "idea" }),
        ];
        let lines = block_catalogue(&rows, "B2021", 20);
        assert_eq!(
            lines,
            [
                "- [[A2020/2|a]] 模型 A：要素偏向",
                "  - 整块 [[A2020/2|a|a]] 设定：两种要素",
                "  - 单卡 [[A2020/2|a|a|1|a]] 结果：偏向",
                "  - 单卡 [[A2020/2|a|a|2|a]] 命题 2：唯一",
            ]
        );
        assert_eq!(block_catalogue(&rows, "B2021", 2).len(), 2, "bounded");
        assert!(block_catalogue(&rows, "A2020", 20).iter().all(|l| !l.contains("A2020")), "its own book stays out");
    }

    // #212 on the live box: the first book's models filled the whole list. Books take turns, one model
    // each, so a bounded list still shows every book.
    #[test]
    fn the_catalogue_takes_one_model_of_each_book_in_turn() {
        let head = |address: &str| json!({ "address": address, "title": address, "facet": null, "type": "model" });
        let rows = vec![head("A2020/1|a"), head("A2020/2|a"), head("A2020/3|a"), head("C2022/1|a"), head("C2022/2|a")];
        let lines = block_catalogue(&rows, "B2021", 3);
        assert_eq!(lines, ["- [[A2020/1|a]] A2020/1|a", "- [[C2022/1|a]] C2022/1|a", "- [[A2020/2|a]] A2020/2|a"]);
    }

    // P1a M2.5: a math unit's writer reads the unit's own passages, not its group's sections.
    #[test]
    fn a_math_unit_reads_its_own_passages_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().to_string_lossy().to_string();
        std::fs::create_dir_all(dir.path().join("sections")).unwrap();
        std::fs::create_dir_all(dir.path().join("math")).unwrap();
        std::fs::write(dir.path().join("sections").join("s01.md"), "# 第1章\n\n1.19 定理。存在一个有序域。\n\n证明放在附录。").unwrap();
        std::fs::write(dir.path().join("sections").join("s07.md"), "# 附录\n\n第 1 步 分割的定义。\n\n第 2 步 序的定义。").unwrap();
        let index = json!({"projection": {"objects": [
            {"id": "ch1:theorem:1.19", "kind": "theorem", "destination": "unit:ch1:theorem:1.19",
             "statement": [{"section": "s01.md", "line": 3, "end": 5}],
             "proof": {"status": "deferred_in_slice", "steps": [
                 {"label": "第 2 步", "spans": [{"section": "s07.md", "line": 5, "end": 5}]},
                 {"label": "第 1 步", "spans": [{"section": "s07.md", "line": 3, "end": 3}]}]}},
            {"id": "ch1:example:1.9", "kind": "example", "destination": "unit:ch1:theorem:1.19", "statement": [{"section": "s01.md", "line": 5, "end": 5, "col": 0, "end_col": 4}], "proof": {"steps": []}}
        ]}});
        std::fs::write(dir.path().join("math").join("index.json"), index.to_string()).unwrap();
        std::fs::write(dir.path().join("math").join("units.json"), json!({"units": [{"id": "定理 1.19", "object_id": "ch1:theorem:1.19", "address": "K/1|a"}]}).to_string()).unwrap();
        let text = super::owned_passages(&staging, "K/1|a").unwrap().join("\n");
        let statement = text.find("### 陈述").unwrap();
        let (one, two) = (text.find("第 1 步 分割").unwrap(), text.find("第 2 步 序").unwrap());
        assert!(statement < one && one < two, "the statement, then the steps in the book's order: {text}");
        assert!(text.contains("3│ 1.19 定理") && text.contains("`sections/s07.md:3-3`"), "{text}");
        assert!(text.contains("### 属于本单元的例") && text.contains("5│ 证明放在
"), "only the example's columns of a shared line: {text}");
        assert!(super::owned_passages(&staging, "K/9|z").unwrap().is_empty(), "a Card that is no unit gets no block");
    }
}
