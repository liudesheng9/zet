//! `zt-digest model-map -Step packet|validate|allocate -Staging <dir> [-Map <file>] [-Out <dir>] [-Apply]`:
//!
//! Pre-compile canonical model ownership between Step 2 (`digest`) and Step 3c (`models`)
//! (`docs/post-digest-swarm-internalization-proposal.md` S1, `docs/econ-digest-efficiency-proposal.md` O1 Option A).
//!
//! - `packet`:   reads completed groups' `model_fragments` & `note_bindings` plus every staged
//!               `sections/sNN.md` outline (headings, display equations, tables), explicitly
//!               listing zero-fragment sections for zero-seed recall (e.g. Goldsmith-Pinkham §VI).
//! - `validate`: validates a Neon architectural `model-map.json` (UTF-8 no BOM, 100% fragment
//!               coverage with single primary owner, no empirical+formal cross-level merge, explicit
//!               zero-fragment section dispositions, valid secondary refs, and owner-decision stops).
//! - `allocate`: crash-safe recoverable allocation of canonical Model Cards (`create_successor`),
//!               deferred reading-note link bindings (recording before/after fingerprints for
//!               `verify_done_group` replay), and single-transaction `models/<canon-id>@1` ledger
//!               registration.

use crate::args::Args;
use crate::canon;
use crate::lockcheck;
use crate::ps;
use crate::util;
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static HEADING_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,4}\s+(.+)$").unwrap());
static SECTION_NUM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"s(\d+)\.md$").unwrap());
static CANON_ID_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$").unwrap());
static GROUP_ANCHOR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([^/]+)/(\d+)$").unwrap());

const VALID_LEVELS: [&str; 3] = ["formal", "concept", "empirical"];
const VALID_RELATION_KINDS: [&str; 8] = [
    "rests-on",
    "illustrates",
    "contrasts",
    "relaxes",
    "corresponds",
    "objects",
    "specializes",
    "refers",
];

fn has_utf8_bom(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut prefix = [0u8; 3];
    matches!(f.read_exact(&mut prefix), Ok(()) if prefix == [0xEF, 0xBB, 0xBF])
}

fn relation_kind_word(kind: &str) -> &'static str {
    match kind.trim().to_ascii_lowercase().as_str() {
        "rests-on" => "依赖",
        "illustrates" => "例示",
        "contrasts" => "对照",
        "relaxes" => "放宽",
        "corresponds" => "对应",
        "objects" => "反驳",
        "specializes" => "特例",
        _ => "参照",
    }
}

/// Validates optional `model_fragments` and `note_bindings` in an econ group draft (`ledger.rs::group_finish`).
/// Returns `Ok(true)` when the draft activates model-map mode (`model_fragments` present,
/// `schema_version == 2`, or `contract_model_map == true`).
pub(crate) fn validate_group_draft_fragments(
    draft: &Value,
    calls: &[Value],
    contract_model_map: bool,
) -> Result<bool> {
    let has_frags = draft.get("model_fragments").is_some();
    let has_bindings = draft.get("note_bindings").is_some();
    let active = contract_model_map || has_frags || draft["schema_version"] == 2;
    if !has_frags && !has_bindings {
        return Ok(active);
    }

    let mut frag_ids = BTreeSet::new();
    if let Some(val) = draft.get("model_fragments") {
        let arr = val.as_array().context("group draft `model_fragments` must be an array")?;
        for (i, frag) in arr.iter().enumerate() {
            let obj = frag
                .as_object()
                .with_context(|| format!("model_fragments[{i}] must be an object"))?;
            let fid = obj
                .get("fragment_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .with_context(|| format!("model_fragments[{i}] lacks non-empty string `fragment_id`"))?;
            if !frag_ids.insert(fid.to_string()) {
                bail!("model_fragments[{i}] duplicates fragment_id `{fid}`");
            }
            let level = obj
                .get("level")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if !VALID_LEVELS.contains(&level) {
                bail!(
                    "model_fragments[{i}] (`{fid}`) has invalid level `{level}` (expected formal|concept|empirical)"
                );
            }
            let title = obj
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if title.is_empty() {
                bail!("model_fragments[{i}] (`{fid}`) lacks non-empty string `title`");
            }
            let spans = obj
                .get("spans")
                .and_then(Value::as_array)
                .with_context(|| format!("model_fragments[{i}] (`{fid}`) lacks `spans` array"))?;
            if spans.is_empty()
                || spans
                    .iter()
                    .any(|s| s.as_str().map(str::trim).is_none_or(str::is_empty))
            {
                bail!("model_fragments[{i}] (`{fid}`) `spans` must be a non-empty array of strings");
            }
        }
    }

    if let Some(val) = draft.get("note_bindings") {
        let arr = val.as_array().context("group draft `note_bindings` must be an array")?;
        for (i, bind) in arr.iter().enumerate() {
            let obj = bind
                .as_object()
                .with_context(|| format!("note_bindings[{i}] must be an object"))?;
            let op_idx = obj
                .get("note_op")
                .and_then(Value::as_u64)
                .with_context(|| format!("note_bindings[{i}] lacks integer `note_op`"))?
                as usize;
            if op_idx >= calls.len() {
                bail!(
                    "note_bindings[{i}] `note_op` {op_idx} is out of range (calls.len() == {})",
                    calls.len()
                );
            }
            let fid = obj
                .get("fragment_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .with_context(|| format!("note_bindings[{i}] lacks non-empty string `fragment_id`"))?;
            if !frag_ids.is_empty() && !frag_ids.contains(fid) {
                bail!("note_bindings[{i}] references unknown fragment_id `{fid}`");
            }
            let rk = obj
                .get("relation_kind")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("refers");
            if !VALID_RELATION_KINDS.contains(&rk) {
                bail!("note_bindings[{i}] has invalid relation_kind `{rk}`");
            }
        }
    }

    Ok(active)
}

/// Checks whether a group call violates econ model-map ownership by directly creating or retyping
/// an archive Model Card during Step 2 (`digest`).
pub(crate) fn econ_model_map_violation(tool: &str, args: &Value) -> Option<String> {
    let typ = args.get("type").and_then(Value::as_str).unwrap_or("");
    if matches!(tool, "create_successor" | "insert_card" | "retype_card")
        && typ.eq_ignore_ascii_case("model")
    {
        return Some(
            "model-map mode: econ group writers record `model_fragments` and `note_bindings` instead of creating or retyping archive Model Cards".to_string(),
        );
    }
    None
}

/// Loads authorized `(address -> (from_fingerprint, to_fingerprint))` transitions written by
/// `model-map -Step allocate -Apply` so `verify_done_group` accepts deferred reading-note bindings
/// while still failing on any unrelated 1-character drift.
pub(crate) fn load_authorized_bindings(staging: &Path) -> Result<BTreeMap<String, (String, String)>> {
    let path = staging.join("model-map").join("bindings-applied.json");
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let val = util::read_json(&path)?;
    let mut out = BTreeMap::new();
    for item in val["bindings"].as_array().into_iter().flatten() {
        let Some(addr) = item["address"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(from_fp) = item["from_fingerprint"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(to_fp) = item["to_fingerprint"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        out.insert(addr.to_string(), (from_fp.to_string(), to_fp.to_string()));
    }
    Ok(out)
}

/// Returns ordered `(spans, groups, canonical_id)` for an allocated canonical model address when
/// `<staging>/model-map/allocated.json` exists.
pub(crate) fn allocated_model_info(staging: &str, model_addr: &str) -> Option<(String, Vec<String>, Vec<u64>)> {
    let path = Path::new(staging).join("model-map").join("allocated.json");
    if !path.is_file() {
        return None;
    }
    let val = util::read_json(&path).ok()?;
    for m in val["models"].as_array()? {
        if ps::eq(m["address"].as_str().unwrap_or(""), model_addr) {
            let cid = m["canonical_id"].as_str().unwrap_or("").to_string();
            let spans: Vec<String> = m["spans"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let groups: Vec<u64> = m["groups"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .collect();
            return Some((cid, spans, groups));
        }
    }
    None
}

/// Returns `head_address -> BTreeSet<group_number_string>` for all canonical models in
/// `<staging>/model-map/allocated.json` so `evidence-link` can match Findings across all spanned groups.
pub(crate) fn allocated_groups_by_model(staging: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    if staging.trim().is_empty() {
        return out;
    }
    let path = Path::new(staging).join("model-map").join("allocated.json");
    if !path.is_file() {
        return out;
    }
    let Ok(val) = util::read_json(&path) else {
        return out;
    };
    for m in val["models"].as_array().into_iter().flatten() {
        let Some(addr) = m["address"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let groups: BTreeSet<String> = m["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))
            .collect();
        if !groups.is_empty() {
            out.insert(addr.to_string(), groups);
        }
    }
    out
}

fn span_section_file(span: &str) -> Option<String> {
    let before = span.split(':').next().unwrap_or(span).trim().replace('\\', "/");
    let leaf = before.rsplit('/').next().unwrap_or(&before);
    if leaf.ends_with(".md") && !leaf.is_empty() {
        Some(leaf.to_string())
    } else {
        None
    }
}

/// Pure packet builder: collects all group `model_fragments` and `note_bindings` plus every
/// `sections/sNN.md` outline and explicitly flags zero-fragment sections.
pub fn build_packet(staging: &Path) -> Result<Value> {
    let manifest_path = staging.join("manifest.json");
    let manifest = util::read_json(&manifest_path)
        .with_context(|| format!("missing or unreadable {}", manifest_path.display()))?;
    let citation_key = manifest["citation_key"]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("manifest.json lacks `citation_key`")?
        .to_string();
    let book_title = manifest["book_title"]
        .as_str()
        .unwrap_or(&citation_key)
        .to_string();

    let groups_raw = manifest["groups"].as_array().cloned().unwrap_or_default();
    let mut section_to_group: BTreeMap<String, u64> = BTreeMap::new();
    let mut group_anchors: BTreeSet<String> = BTreeSet::new();
    let mut group_summaries = Vec::new();
    for g in &groups_raw {
        let n = g["n"].as_u64().unwrap_or(0);
        if n > 0 {
            group_anchors.insert(format!("{citation_key}/{n}"));
        }
        let secs: Vec<String> = g["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        for sname in &secs {
            section_to_group.insert(sname.clone(), n);
        }
        group_summaries.push(json!({
            "n": n,
            "anchor": format!("{citation_key}/{n}"),
            "chapter": g["chapter"].as_str().unwrap_or(""),
            "headings": g["headings"],
            "sections": secs,
        }));
    }

    // Collect model_fragments & note_bindings from completed groups (`completion-gNNN.json` only).
    let mut fragments = Vec::new();
    let mut bindings = Vec::new();
    let mut touched_sections: BTreeSet<String> = BTreeSet::new();
    let mut incomplete_groups: Vec<u64> = Vec::new();
    let mut seen_fragment_ids: BTreeMap<String, u64> = BTreeMap::new();
    let mut duplicate_source_fragments: Vec<String> = Vec::new();
    let mut group_nums: Vec<u64> = groups_raw.iter().filter_map(|g| g["n"].as_u64()).collect();
    group_nums.sort_unstable();
    for n in &group_nums {
        let comp_path = staging.join(format!("completion-g{n:03}.json"));
        if !comp_path.is_file() {
            incomplete_groups.push(*n);
            continue;
        }
        let doc = util::read_json(&comp_path)?;
        for f in doc["model_fragments"].as_array().into_iter().flatten() {
            let mut f_obj = f.clone();
            if let Some(fid) = f_obj["fragment_id"].as_str().filter(|s| !s.is_empty()) {
                if let Some(&prev_g) = seen_fragment_ids.get(fid) {
                    duplicate_source_fragments.push(format!(
                        "duplicate fragment_id `{fid}` across group {prev_g} and group {n}"
                    ));
                } else {
                    seen_fragment_ids.insert(fid.to_string(), *n);
                }
            }
            if let Some(map) = f_obj.as_object_mut() {
                map.entry("group".to_string()).or_insert_with(|| json!(n));
                map.entry("anchor".to_string())
                    .or_insert_with(|| json!(format!("{citation_key}/{n}")));
            }
            for sp in f["spans"].as_array().into_iter().flatten() {
                if let Some(sec) = sp.as_str().and_then(span_section_file) {
                    touched_sections.insert(sec);
                }
            }
            fragments.push(f_obj);
        }
        for b in doc["note_bindings"].as_array().into_iter().flatten() {
            let mut b_obj = b.clone();
            if let Some(map) = b_obj.as_object_mut() {
                map.entry("group".to_string()).or_insert_with(|| json!(n));
            }
            bindings.push(b_obj);
        }
    }

    // Scan sections/*.md for source outline and zero-fragment sections.
    let mut section_files: Vec<String> = Vec::new();
    let sec_dir = staging.join("sections");
    if sec_dir.is_dir() {
        for entry in std::fs::read_dir(&sec_dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".md") && !name.eq_ignore_ascii_case("index.md") && entry.path().is_file() {
                section_files.push(name);
            }
        }
    }
    section_files.sort_by(|a, b| {
        let na = SECTION_NUM_RE
            .captures(a)
            .and_then(|c| c[1].parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        let nb = SECTION_NUM_RE
            .captures(b)
            .and_then(|c| c[1].parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        na.cmp(&nb).then_with(|| a.cmp(b))
    });

    let mut sections_outline = Vec::new();
    let mut zero_fragment_sections = Vec::new();
    for name in &section_files {
        let text = util::read_text(sec_dir.join(name))?;
        let lines: Vec<&str> = text.lines().collect();
        let headings: Vec<String> = lines
            .iter()
            .filter_map(|l| HEADING_RE.captures(l.trim()).map(|c| c[1].trim().to_string()))
            .collect();
        let display_eqs = text.matches("$$").count() / 2;
        let tables = text.matches("<table").count()
            + lines
                .iter()
                .filter(|l| {
                    let t = l.trim();
                    t.starts_with('|') && t.contains("---")
                })
                .count();
        let has_fragments = touched_sections.contains(name);
        let group_n = section_to_group.get(name).copied();
        let sec_rel = format!("sections/{name}");
        sections_outline.push(json!({
            "section": sec_rel,
            "file": name,
            "group": group_n,
            "lines": lines.len(),
            "headings": headings,
            "display_equations": display_eqs,
            "tables": tables,
            "has_fragments": has_fragments,
        }));
        if !has_fragments && !text.trim().is_empty() {
            zero_fragment_sections.push(sec_rel);
        }
    }

    Ok(json!({
        "schema_version": 1,
        "citation_key": citation_key,
        "book_title": book_title,
        "groups": group_summaries,
        "group_anchors": group_anchors.into_iter().collect::<Vec<_>>(),
        "incomplete_groups": incomplete_groups,
        "duplicate_source_fragments": duplicate_source_fragments,
        "sections": sections_outline,
        "fragments": fragments,
        "note_bindings": bindings,
        "zero_fragment_sections": zero_fragment_sections,
    }))
}

/// Renders `packet.md` for the 1-call Neon architectural gatekeeper (`S1`).
pub fn render_packet_md(packet: &Value) -> String {
    let key = packet["citation_key"].as_str().unwrap_or("");
    let title = packet["book_title"].as_str().unwrap_or(key);
    let mut md = format!("# Pre-Compile Model Map Packet: `{key}` ({title})\n\nOwner: Xingtong Chen\n\n");
    md.push_str("## 1. Step 2 Model Fragments\n\n");
    let frags = packet["fragments"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if frags.is_empty() {
        md.push_str("_No `model_fragments` emitted by Step 2._\n\n");
    } else {
        for f in frags {
            let fid = f["fragment_id"].as_str().unwrap_or("");
            let lvl = f["level"].as_str().unwrap_or("");
            let ft = f["title"].as_str().unwrap_or("");
            let anchor = f["anchor"].as_str().unwrap_or("");
            let spans: Vec<&str> = f["spans"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let sum = f["summary"].as_str().unwrap_or("");
            md.push_str(&format!(
                "- **`{fid}`** (`{lvl}`, anchor `{anchor}`, spans `{}`): {ft} — {sum}\n",
                spans.join(", ")
            ));
        }
        md.push('\n');
    }

    md.push_str("## 2. Full Source Section Outline\n\n");
    md.push_str("| Section | Group | Lines | Eqs | Tables | Has Fragments | Headings |\n");
    md.push_str("| --- | ---: | ---: | ---: | ---: | --- | --- |\n");
    for s in packet["sections"].as_array().into_iter().flatten() {
        let sec = s["section"].as_str().unwrap_or("");
        let grp = s["group"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "-".into());
        let lines = s["lines"].as_u64().unwrap_or(0);
        let eqs = s["display_equations"].as_u64().unwrap_or(0);
        let tbls = s["tables"].as_u64().unwrap_or(0);
        let has_f = if s["has_fragments"].as_bool() == Some(true) { "yes" } else { "**ZERO**" };
        let heads: Vec<&str> = s["headings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .take(4)
            .collect();
        md.push_str(&format!(
            "| `{sec}` | {grp} | {lines} | {eqs} | {tbls} | {has_f} | {} |\n",
            heads.join(" / ").replace('|', "\\|")
        ));
    }
    md.push('\n');
    let anchors: Vec<_> = packet["group_anchors"].as_array().into_iter().flatten()
        .filter_map(Value::as_str).map(|anchor| format!("`{anchor}`")).collect();
    if !anchors.is_empty() {
        md.push_str(&format!("Valid `group_anchors`: {}\n\n", anchors.join(", ")));
    }

    let zeros = packet["zero_fragment_sections"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    md.push_str("## 3. Zero-Fragment Sections Requiring Explicit Disposition\n\n");
    if zeros.is_empty() {
        md.push_str("_None — every non-empty section has at least one fragment._\n");
    } else {
        for z in zeros {
            if let Some(sec) = z.as_str() {
                md.push_str(&format!("- `{sec}`\n"));
            }
        }
    }
    md.push_str(r#"
## 4. model-map.json output schema

Write one UTF-8 JSON object without a BOM.

| Field | Type and rules |
| --- | --- |
| `schema_version` | Integer `1`. |
| `citation_key` | String equal to the packet's citation key. |
| `models` | Array of canonical model objects. Use `[]` if the book has no models. |
| `discarded_fragments` | Array of objects with `fragment_id` (a packet ID) and `reason` (non-empty string). |
| `zero_fragment_sections` | Array of objects with `section`, `disposition`, and `reason` (all strings). |

Each model object has the following fields.

| Field | Type and rules |
| --- | --- |
| `canonical_id` | Unique string matching `^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$`. |
| `level` | One of `formal`, `concept`, or `empirical`. Keep theory and empirical tests in separate models and relate them with `secondary_refs`. |
| `title`, `question` | Non-empty strings naming the model and the question it answers. |
| `anchor` | One of the packet's `group_anchors`. |
| `spans` | Non-empty array of canonical source span strings. |
| `fragments` | Array of packet fragment IDs. May be empty for a model discovered in a zero-fragment section. Each packet fragment must appear exactly once across all model ownership and discards. |
| `secondary_refs` | Optional array of existing canonical IDs. References do not claim ownership of another model's fragments. |
| `needs_owner_decision`, `owner_question` | Optional boolean and string. Set the flag to true and give the specific question if the owner's decision is needed. Validation then reports `owner_decision_needed` after all other faults are cleared. |

### Canonical spans

Use a listed section path such as `sections/s02.md` for a whole section, or append
`:7` for one line or `:7-12` for an inclusive range. Line numbers start at 1
and must be ordered and within the section's line count. Use source lines from
each section covered by a claimed fragment. A model may also cite additional
sections, such as an appendix that supplies the proof.

### Zero-fragment dispositions

Use one row per section listed under Zero-Fragment Sections and give a non-empty
reason grounded in the source. Use `no_model` for a section with no model,
`absorbed_into:<id>` or `attach_to:<id>` for material belonging to an existing
canonical model, or `new_model:<id>` for an independently discovered model.
Every referenced ID must occur in `models`, whose `spans` must include that
section. Use an empty disposition array when the packet lists no such sections.

### Minimal valid example

For an example packet with one fragment `g001-f1` and no zero-fragment sections

```json
{
  "schema_version": 1,
  "citation_key": "Example2026",
  "models": [{
    "canonical_id": "investment",
    "level": "concept",
    "title": "Investment incentives",
    "question": "How does control affect investment?",
    "anchor": "Example2026/1",
    "spans": ["sections/s01.md:1"],
    "fragments": ["g001-f1"]
  }],
  "discarded_fragments": [],
  "zero_fragment_sections": []
}
```
"#);
    md
}

/// Deterministic validator for `model-map.json` against `packet.json`.
pub fn validate_map(packet: &Value, map: &Value) -> Value {
    let mut faults: Vec<String> = Vec::new();
    let expected_key = packet["citation_key"].as_str().unwrap_or("");
    if map["schema_version"] != 1 {
        faults.push("schema_version must be 1".to_string());
    }
    let map_key = map["citation_key"].as_str().unwrap_or("");
    if map_key != expected_key {
        faults.push(format!(
            "citation_key mismatch: map has `{map_key}`, expected `{expected_key}`"
        ));
    }

    let valid_anchors: BTreeSet<String> = packet["group_anchors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();

    let mut frag_level: BTreeMap<String, String> = BTreeMap::new();
    let mut frag_sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in packet["fragments"].as_array().into_iter().flatten() {
        if let Some(fid) = f["fragment_id"].as_str().filter(|s| !s.is_empty()) {
            frag_level.insert(fid.to_string(), f["level"].as_str().unwrap_or("").to_string());
            let secs: Vec<String> = f["spans"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().and_then(span_section_file))
                .collect();
            frag_sections.insert(fid.to_string(), secs);
        }
    }
    for g in packet["incomplete_groups"].as_array().into_iter().flatten() {
        if let Some(n) = g.as_u64() {
            faults.push(format!("incomplete_group: group {n} lacks completion-g{n:03}.json"));
        }
    }
    for dup in packet["duplicate_source_fragments"].as_array().into_iter().flatten() {
        if let Some(msg) = dup.as_str() {
            faults.push(format!("duplicate_source_fragment: {msg}"));
        }
    }
    let mut section_lines: BTreeMap<String, usize> = BTreeMap::new();
    for sec in packet["sections"].as_array().into_iter().flatten() {
        if let (Some(rel), Some(lines)) = (sec["section"].as_str(), sec["lines"].as_u64()) {
            section_lines.insert(rel.to_string(), lines as usize);
        }
        if let (Some(file), Some(lines)) = (sec["file"].as_str(), sec["lines"].as_u64()) {
            section_lines.insert(file.to_string(), lines as usize);
        }
    }

    let models = map["models"].as_array().cloned().unwrap_or_else(|| {
        faults.push("`models` must be an array".to_string());
        Vec::new()
    });

    let mut canon_ids: BTreeSet<String> = BTreeSet::new();
    let mut canon_sections: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut assigned_owner: BTreeMap<String, String> = BTreeMap::new();
    let mut owner_questions: Vec<Value> = Vec::new();

    for (idx, m) in models.iter().enumerate() {
        let Some(obj) = m.as_object() else {
            faults.push(format!("models[{idx}] must be an object"));
            continue;
        };
        let cid = obj.get("canonical_id").and_then(Value::as_str).unwrap_or("").trim();
        if cid.is_empty() || !CANON_ID_RE.is_match(cid) {
            faults.push(format!("models[{idx}]: invalid canonical_id `{cid}`"));
            continue;
        }
        if !canon_ids.insert(cid.to_string()) {
            faults.push(format!("duplicate canonical_id `{cid}`"));
        }
        let lvl = obj.get("level").and_then(Value::as_str).unwrap_or("").trim();
        if !VALID_LEVELS.contains(&lvl) {
            faults.push(format!("{cid}: invalid level `{lvl}` (expected formal|concept|empirical)"));
        }
        let title = obj.get("title").and_then(Value::as_str).unwrap_or("").trim();
        if title.is_empty() {
            faults.push(format!("{cid}: missing non-empty `title`"));
        }
        let question = obj.get("question").and_then(Value::as_str).unwrap_or("").trim();
        if question.is_empty() {
            faults.push(format!("{cid}: missing non-empty `question`"));
        }
        let anchor = obj.get("anchor").and_then(Value::as_str).unwrap_or("").trim();
        if anchor.is_empty() || (!valid_anchors.is_empty() && !valid_anchors.contains(anchor)) {
            faults.push(format!("{cid}: invalid anchor `{anchor}`"));
        }
        let spans = obj.get("spans").and_then(Value::as_array);
        if spans.is_none_or(|a| a.is_empty() || a.iter().any(|x| x.as_str().map(str::trim).is_none_or(str::is_empty))) {
            faults.push(format!("{cid}: `spans` must be a non-empty array of strings"));
        } else if let Some(arr) = spans
            && !section_lines.is_empty()
        {
            for sp_val in arr {
                let sp = sp_val.as_str().unwrap_or("").trim();
                let (sec_part, range_part) = match sp.split_once(':') {
                    Some((a, b)) => (a.trim(), Some(b.trim())),
                    None => (sp, None),
                };
                let max_lines = section_lines.get(sec_part).copied().or_else(|| {
                    span_section_file(sp).and_then(|f| section_lines.get(&f).copied())
                });
                let Some(max_lines) = max_lines else {
                    faults.push(format!("invalid_span: {cid} span `{sp}` names unknown section file"));
                    continue;
                };
                if let Some(range) = range_part {
                    let (a_str, b_str) = range.split_once('-').unwrap_or((range, range));
                    let parsed = (a_str.trim().parse::<usize>(), b_str.trim().parse::<usize>());
                    match parsed {
                        (Ok(a), Ok(b)) if a >= 1 && a <= b && (max_lines == 0 || b <= max_lines) => {}
                        _ => faults.push(format!(
                            "invalid_span: {cid} span `{sp}` line range out of bounds (file has {max_lines} lines)"
                        )),
                    }
                }
                let entry = canon_sections.entry(cid.to_string()).or_default();
                entry.insert(sec_part.to_string());
                if let Some(f) = span_section_file(sp) {
                    entry.insert(f.clone());
                    entry.insert(format!("sections/{f}"));
                }
            }
        }

        let m_frags = obj.get("fragments").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut seen_levels: BTreeSet<String> = BTreeSet::new();
        for fv in &m_frags {
            let Some(fid) = fv.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                faults.push(format!("{cid}: `fragments` contains non-string entry"));
                continue;
            };
            if !frag_level.contains_key(fid) {
                faults.push(format!("unknown_fragment: {cid} claims unknown fragment `{fid}`"));
                continue;
            }
            if let Some(prev) = assigned_owner.insert(fid.to_string(), cid.to_string()) {
                faults.push(format!(
                    "duplicate_fragment: fragment `{fid}` owned by both `{prev}` and `{cid}`"
                ));
            }
            if let Some(fl) = frag_level.get(fid) {
                seen_levels.insert(fl.clone());
            }
            if !section_lines.is_empty()
                && let Some(req_secs) = frag_sections.get(fid)
            {
                let covered = canon_sections.get(cid);
                for sec_file in req_secs {
                    if !covered.is_some_and(|set| set.contains(sec_file)) {
                        faults.push(format!(
                            "uncovered_fragment_span: {cid} claims fragment `{fid}` (in `{sec_file}`), but its `spans` do not include `{sec_file}`"
                        ));
                    }
                }
            }
        }
        // A theory (formal/concept) and its empirical test are two models joined by an import.
        let has_emp = seen_levels.contains("empirical") || lvl == "empirical";
        let has_non_emp = seen_levels.iter().any(|l| l == "formal" || l == "concept")
            || matches!(lvl, "formal" | "concept");
        if has_emp && has_non_emp && !seen_levels.is_empty() {
            faults.push(format!(
                "mixed_level_merge: {cid} ({lvl}) mixes empirical and non-empirical fragments ({:?}); keep theory and empirical test separate",
                seen_levels
            ));
        }

        if obj.get("needs_owner_decision").and_then(Value::as_bool) == Some(true) {
            owner_questions.push(json!({
                "canonical_id": cid,
                "question": obj.get("owner_question").and_then(Value::as_str).unwrap_or("ambiguous model boundary"),
            }));
        }
    }

    // Secondary references must point to valid canonical_ids.
    for m in &models {
        let cid = m["canonical_id"].as_str().unwrap_or("");
        for sref in m["secondary_refs"].as_array().into_iter().flatten() {
            if let Some(target) = sref.as_str()
                && !canon_ids.contains(target)
            {
                faults.push(format!(
                    "invalid_secondary_ref: {cid} references unknown canonical_id `{target}`"
                ));
            }
        }
    }

    // Discarded fragments (explicitly excluded with reason).
    for (idx, d) in map["discarded_fragments"].as_array().into_iter().flatten().enumerate() {
        let fid = d["fragment_id"].as_str().unwrap_or("").trim();
        let reason = d["reason"].as_str().unwrap_or("").trim();
        if fid.is_empty() || !frag_level.contains_key(fid) {
            faults.push(format!("discarded_fragments[{idx}]: unknown fragment_id `{fid}`"));
            continue;
        }
        if reason.is_empty() {
            faults.push(format!("discarded_fragments[{idx}] (`{fid}`): missing `reason`"));
        }
        if let Some(prev) = assigned_owner.insert(fid.to_string(), "discarded".to_string()) {
            faults.push(format!(
                "duplicate_fragment: fragment `{fid}` both owned by `{prev}` and listed in discarded_fragments"
            ));
        }
    }

    // 100% fragment coverage check.
    for fid in frag_level.keys() {
        if !assigned_owner.contains_key(fid) {
            faults.push(format!("uncovered_fragment: fragment `{fid}` is not assigned to any canonical model or discarded_fragments"));
        }
    }

    // Explicit dispositions for every zero-fragment section.
    let expected_zeros: BTreeSet<String> = packet["zero_fragment_sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let mut disposed_zeros: BTreeSet<String> = BTreeSet::new();
    for (idx, z) in map["zero_fragment_sections"].as_array().into_iter().flatten().enumerate() {
        let sec = z["section"].as_str().unwrap_or("").trim();
        let disp = z["disposition"].as_str().unwrap_or("").trim();
        let reason = z["reason"].as_str().unwrap_or("").trim();
        if sec.is_empty() {
            faults.push(format!("zero_fragment_sections[{idx}]: missing `section`"));
            continue;
        }
        if reason.is_empty() {
            faults.push(format!("zero_fragment_sections[{idx}] (`{sec}`): missing `reason`"));
        }
        let disp_valid = if disp == "no_model" {
            true
        } else if let Some(cid) = disp
            .strip_prefix("absorbed_into:")
            .or_else(|| disp.strip_prefix("attach_to:"))
            .or_else(|| disp.strip_prefix("new_model:"))
        {
            let cid = cid.trim();
            if !canon_ids.contains(cid) {
                faults.push(format!(
                    "zero_fragment_sections[{idx}] (`{sec}`): disposition `{disp}` names unknown canonical_id `{cid}`"
                ));
                false
            } else if !section_lines.is_empty()
                && !canon_sections
                    .get(cid)
                    .is_some_and(|secs| secs.contains(sec) || span_section_file(sec).is_some_and(|f| secs.contains(&f)))
            {
                faults.push(format!(
                    "disposition_span_mismatch: zero_fragment_sections[{idx}] (`{sec}`) disposed as `{disp}` but canonical model `{cid}` does not include `{sec}` in its `spans`"
                ));
                false
            } else {
                true
            }
        } else {
            false
        };
        if !disp_valid {
            faults.push(format!(
                "zero_fragment_sections[{idx}] (`{sec}`): invalid disposition `{disp}` (expected no_model | absorbed_into:<id> | attach_to:<id> | new_model:<id>)"
            ));
        }
        disposed_zeros.insert(sec.to_string());
    }
    for z in &expected_zeros {
        if !disposed_zeros.contains(z) {
            faults.push(format!(
                "missing_zero_fragment_disposition: zero-fragment section `{z}` lacks an explicit disposition"
            ));
        }
    }

    if !faults.is_empty() {
        return json!({
            "ok": false,
            "status": "invalid",
            "models": models.len(),
            "fragments_covered": assigned_owner.len(),
            "fragments_total": frag_level.len(),
            "faults": faults,
        });
    }
    if !owner_questions.is_empty() {
        return json!({
            "ok": false,
            "status": "owner_decision_needed",
            "models": models.len(),
            "fragments_covered": assigned_owner.len(),
            "fragments_total": frag_level.len(),
            "questions": owner_questions,
            "faults": [],
        });
    }
    json!({
        "ok": true,
        "status": "valid",
        "models": models.len(),
        "fragments_covered": assigned_owner.len(),
        "fragments_total": frag_level.len(),
        "faults": [],
    })
}

/// Inserts a deferred reading-note binding link before the `来源：` line (or at end); returns `None`
/// if `[[canon_addr]]` is already present in `body` (idempotent).
pub fn apply_note_binding_text(body: &str, canon_addr: &str, relation_kind: &str, note: &str) -> Option<String> {
    if body.contains(&format!("[[{canon_addr}]]")) {
        return None;
    }
    let word = relation_kind_word(relation_kind);
    let tail = note.trim().trim_end_matches(['。', '.']);
    let line = if tail.is_empty() {
        format!("{word} [[{canon_addr}]]：关联对应规范模型。")
    } else {
        format!("{word} [[{canon_addr}]]：{tail}。")
    };
    let lines: Vec<&str> = body.lines().collect();
    let src_idx = lines.iter().rposition(|l| {
        let t = l.trim_start();
        t.starts_with("来源：") || t.starts_with("来源:") || t.starts_with("- 来源") || t.starts_with("**来源**")
    });
    Some(match src_idx {
        Some(k) => {
            let mut out = lines[..k].join("\n").trim_end().to_string();
            out.push_str(&format!("\n\n{line}\n\n"));
            out.push_str(&lines[k..].join("\n"));
            out
        }
        None => format!("{}\n\n{line}", body.trim_end()),
    })
}

fn canonical_model_card_body(key: &str, m: &Value) -> String {
    let question = m["question"].as_str().unwrap_or("").trim();
    let spans: Vec<&str> = m["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let span_note = if spans.is_empty() {
        String::new()
    } else {
        format!("（{}）", spans.join("、"))
    };
    format!("**问题**\n{question}\n\n来源：[[{key}]]{span_note}")
}

fn groups_from_spans_and_anchor(packet: &Value, m: &Value) -> Vec<u64> {
    let mut sec_to_grp: BTreeMap<String, u64> = BTreeMap::new();
    for s in packet["sections"].as_array().into_iter().flatten() {
        if let (Some(file), Some(g)) = (s["file"].as_str(), s["group"].as_u64()) {
            sec_to_grp.insert(file.to_string(), g);
        }
    }
    let mut groups = BTreeSet::new();
    if let Some(anchor) = m["anchor"].as_str()
        && let Some(cap) = GROUP_ANCHOR_RE.captures(anchor)
        && let Ok(n) = cap[2].parse::<u64>()
    {
        groups.insert(n);
    }
    for sp in m["spans"].as_array().into_iter().flatten() {
        if let Some(file) = sp.as_str().and_then(span_section_file)
            && let Some(&g) = sec_to_grp.get(&file)
        {
            groups.insert(g);
        }
    }
    groups.into_iter().collect()
}

fn step_packet(staging: &Path, out_dir: &Path) -> Result<i32> {
    let packet = build_packet(staging)?;
    let md = render_packet_md(&packet);
    std::fs::create_dir_all(out_dir)?;
    let json_path = out_dir.join("packet.json");
    let md_path = out_dir.join("packet.md");
    util::write_atomic(&json_path, &serde_json::to_string_pretty(&packet)?)?;
    util::write_atomic(&md_path, &md)?;
    let summary = json!({
        "ok": true,
        "step": "packet",
        "citation_key": packet["citation_key"],
        "groups": packet["groups"].as_array().map_or(0, Vec::len),
        "fragments": packet["fragments"].as_array().map_or(0, Vec::len),
        "zero_fragment_sections": packet["zero_fragment_sections"].as_array().map_or(0, Vec::len),
        "packet_json": json_path.display().to_string(),
        "packet_md": md_path.display().to_string(),
    });
    util::print_line(&util::compact(&summary))?;
    Ok(0)
}

fn load_or_build_packet(staging: &Path, _out_dir: &Path) -> Result<Value> {
    // Always rebuild fresh from staging completions + sections so stale cached packets
    // can never certify modified or incomplete group completions.
    build_packet(staging)
}

fn validate_file(staging: &Path, out_dir: &Path, map_path: &Path) -> Result<(i32, Value)> {
    let invalid = |fault: String| (1, json!({"ok":false, "status":"invalid", "faults":[fault]}));
    let bytes = std::fs::read(map_path).with_context(|| format!("failed to read {}", map_path.display()))?;
    if bytes.starts_with(b"\xef\xbb\xbf") {
        return Ok(invalid(format!("UTF-8 BOM detected in {}; rewrite without BOM", map_path.display())));
    }
    let map = match serde_json::from_slice(&bytes) {
        Ok(map) => map,
        Err(error) => return Ok(invalid(format!("failed to parse model-map JSON {}: {error}", map_path.display()))),
    };
    let packet = load_or_build_packet(staging, out_dir)?;
    let result = validate_map(&packet, &map);
    let code = match result["status"].as_str() {
        Some("valid") => 0,
        Some("owner_decision_needed") => 3,
        _ => 1,
    };
    Ok((code, result))
}

fn step_validate(staging: &Path, out_dir: &Path, map_path: &Path) -> Result<i32> {
    let (code, result) = validate_file(staging, out_dir, map_path)?;
    util::print_line(&util::compact(&result))?;
    Ok(code)
}

fn step_allocate(staging: &Path, out_dir: &Path, map_path: &Path, apply: bool) -> Result<i32> {
    if has_utf8_bom(map_path) {
        bail!("UTF-8 BOM detected in {}; rewrite without BOM", map_path.display());
    }
    let packet = load_or_build_packet(staging, out_dir)?;
    let map = util::read_json(map_path)
        .with_context(|| format!("failed to parse model-map JSON {}", map_path.display()))?;
    let validation = validate_map(&packet, &map);
    if validation["ok"].as_bool() != Some(true) {
        util::print_line(&util::compact(&validation))?;
        return Ok(if validation["status"] == "owner_decision_needed" { 3 } else { 1 });
    }
    let key = packet["citation_key"].as_str().unwrap_or("").to_string();
    let map_hash = canon::hash_value(&map);
    let models = map["models"].as_array().cloned().unwrap_or_default();

    let mut create_calls = Vec::new();
    let mut plan_items = Vec::new();
    for m in &models {
        let cid = m["canonical_id"].as_str().unwrap_or("");
        let anchor = m["anchor"].as_str().unwrap_or("");
        let level = m["level"].as_str().unwrap_or("formal");
        let title = m["title"].as_str().unwrap_or("");
        let body = canonical_model_card_body(&key, m);
        create_calls.push(json!({
            "tool": "create_successor",
            "arguments": {
                "at": anchor,
                "kind": "side",
                "type": "model",
                "level": level,
                "title": title,
                "body": body,
            }
        }));
        plan_items.push(json!({
            "canonical_id": cid,
            "anchor": anchor,
            "level": level,
            "title": title,
            "spans": m["spans"],
            "groups": groups_from_spans_and_anchor(&packet, m),
            "fragments": m["fragments"],
        }));
    }

    if !apply {
        let preview = json!({
            "ok": true,
            "step": "allocate",
            "applied": false,
            "map_hash": map_hash,
            "models": plan_items,
            "note_bindings": packet["note_bindings"].as_array().map_or(0, Vec::len),
        });
        util::print_line(&util::compact(&preview))?;
        return Ok(0);
    }

    let canonical_out = staging.join("model-map");
    if apply && out_dir != canonical_out {
        bail!(
            "model-map -Step allocate -Apply must write to the authoritative staging directory {} (got {}); omit -Out on -Apply",
            canonical_out.display(),
            out_dir.display()
        );
    }

    let mut zt = crate::zt::start()?;
    if let Some(refusal) = lockcheck::preflight_strict(&mut zt, "model-map", "allocate", &key)? {
        return lockcheck::stop("model-map", &refusal);
    }

    // Pre-check existing allocation / ledger state BEFORE any archive mutation so a drifted
    // model-map never creates duplicate heads before failing registration (Astra #6).
    let existing_alloc_path = out_dir.join("allocated.json");
    if existing_alloc_path.is_file() {
        let prev = util::read_json(&existing_alloc_path)?;
        if prev["map_hash"].as_str() != Some(map_hash.as_str()) {
            bail!(
                "model-map allocation conflict: {} already allocated map_hash {:?}, refusing changed map_hash {:?}",
                existing_alloc_path.display(),
                prev["map_hash"].as_str(),
                map_hash
            );
        }
    }
    let has_contract = staging.join("manifest.json").is_file()
        && util::read_json(staging.join("manifest.json"))
            .ok()
            .is_some_and(|m| m.get("run_contract").is_some_and(Value::is_object));
    let ledger_exists = staging.join("ledger.sqlite3").is_file();
    if has_contract && !ledger_exists {
        bail!(
            "missing {} for prepared run; refusing canonical head allocation without ledger registration",
            staging.join("ledger.sqlite3").display()
        );
    }
    if ledger_exists {
        crate::ledger::precheck_canonical_models(staging, &mut zt, &plan_items, &map_hash)?;
    }

    // Persist allocation intent BEFORE the first archive mutation for crash-safe recovery.
    // OperationPrefix MUST match `run/unit/positive-decimal-revision/step` (calls.rs:444).
    std::fs::create_dir_all(out_dir)?;
    let prefix = format!("model-map-{key}/allocate/1/create");
    let plan_doc = json!({
        "schema_version": 1,
        "citation_key": key,
        "map_hash": map_hash,
        "op_prefix": prefix,
        "models": plan_items,
    });
    util::write_atomic(out_dir.join("allocation-plan.json"), &serde_json::to_string_pretty(&plan_doc)?)?;

    let receipts = if create_calls.is_empty() {
        Vec::new()
    } else {
        crate::calls::invoke_identified(&mut zt, &create_calls, &prefix)?
    };
    if receipts.len() != models.len() {
        bail!(
            "model-map allocation returned {} receipts for {} canonical models",
            receipts.len(),
            models.len()
        );
    }

    let mut frag_to_canon: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut allocated_models = Vec::new();
    for (idx, (m, receipt)) in models.iter().zip(&receipts).enumerate() {
        let cid = m["canonical_id"].as_str().unwrap_or("").to_string();
        let address = receipt["result"]["address"]
            .as_str()
            .filter(|s| !s.is_empty())
            .with_context(|| format!("receipt[{idx}] for `{cid}` lacks address"))?
            .to_string();
        let fp = receipt["result"]["after_fingerprint"]
            .as_str()
            .unwrap_or("")
            .to_string();
        for fv in m["fragments"].as_array().into_iter().flatten() {
            if let Some(fid) = fv.as_str() {
                frag_to_canon.insert(fid.to_string(), (cid.clone(), address.clone()));
            }
        }
        allocated_models.push(json!({
            "canonical_id": cid,
            "address": address,
            "level": m["level"],
            "anchor": m["anchor"],
            "title": m["title"],
            "spans": m["spans"],
            "groups": groups_from_spans_and_anchor(&packet, m),
            "fragments": m["fragments"],
            "fingerprint": fp,
        }));
    }

    // Load any previously recorded bindings up front so retries recognize already-authorized transitions.
    let bindings_path = out_dir.join("bindings-applied.json");
    let mut merged_bindings: BTreeMap<String, Value> = BTreeMap::new();
    if bindings_path.is_file()
        && let Ok(prev_doc) = util::read_json(&bindings_path)
    {
        for prev in prev_doc["bindings"].as_array().into_iter().flatten() {
            if let Some(addr) = prev["address"].as_str().filter(|s| !s.is_empty()) {
                merged_bindings.insert(addr.to_string(), prev.clone());
            }
        }
    }

    // Load authorized trailing backlink lines recorded by `events` / `findings` layers if they ran
    // before `model-map -Step allocate`, so drift checking stays SHA-256 exact while accepting
    // strictly proven sibling-layer backlinks.
    let authorized_layer_links = load_authorized_layer_links(staging);

    // Apply deferred reading-note link bindings exactly once and record before/after fingerprints.
    let mut applied_bindings = Vec::new();
    let bind_prefix = format!("model-map-{key}/allocate/1/bind");
    let mut edit_calls = Vec::new();
    let mut bind_meta = Vec::new();
    let mut recovered_bindings: BTreeMap<String, (String, String, Vec<(String, String, String)>)> = BTreeMap::new();
    let mut staged_bodies: BTreeMap<String, (String, String, Option<String>)> = BTreeMap::new();
    for b in packet["note_bindings"].as_array().into_iter().flatten() {
        let Some(note_addr) = b["address"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(fid) = b["fragment_id"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some((cid, canon_addr)) = frag_to_canon.get(fid) else {
            continue;
        };
        let (orig_fp, current_body, stripped_fp) = if let Some(entry) = staged_bodies.get(note_addr) {
            entry.clone()
        } else {
            let read = zt.cards(&[note_addr.to_string()], "text")?;
            let Some(card) = read.cards.first() else {
                continue;
            };
            let orig_fp = crate::calls::authored_fingerprint(card);
            let body = card["body"].as_str().unwrap_or("").to_string();
            let stripped_fp = authorized_layer_links
                .get(note_addr)
                .and_then(|allowed| stripped_layer_fingerprint(card, allowed));
            staged_bodies.insert(
                note_addr.to_string(),
                (orig_fp.clone(), body.clone(), stripped_fp.clone()),
            );
            (orig_fp, body, stripped_fp)
        };
        let expected_before = b["before_fingerprint"].as_str().unwrap_or("").trim();
        let prev_authorized_to = merged_bindings
            .get(note_addr)
            .and_then(|v| v["to_fingerprint"].as_str())
            .unwrap_or("");
        let rk = b["relation_kind"].as_str().unwrap_or("refers");
        let note_text = b["note"].as_str().unwrap_or("");
        let before_ok = expected_before.is_empty()
            || orig_fp == expected_before
            || orig_fp == prev_authorized_to
            || stripped_fp.as_deref() == Some(expected_before);
        if let Some(next_body) = apply_note_binding_text(&current_body, canon_addr, rk, note_text) {
            if !before_ok {
                bail!(
                    "note_binding_drift: card `{note_addr}` changed since group completion (expected `{expected_before}`, live `{orig_fp}`)"
                );
            }
            staged_bodies.insert(
                note_addr.to_string(),
                (orig_fp.clone(), next_body.clone(), stripped_fp),
            );
            bind_meta.push((note_addr.to_string(), fid.to_string(), cid.clone(), canon_addr.clone(), orig_fp));
        } else if !expected_before.is_empty() && orig_fp != expected_before && !merged_bindings.contains_key(note_addr) {
            // Crash-recovery path: canonical link was committed in an earlier interrupted allocate
            // before `bindings-applied.json` was written; reconstruct the exact (before -> live) transition.
            recovered_bindings
                .entry(note_addr.to_string())
                .or_insert_with(|| (expected_before.to_string(), orig_fp.clone(), Vec::new()))
                .2
                .push((fid.to_string(), cid.clone(), canon_addr.clone()));
        }
    }
    // Emit one edit per distinct note card with `base_fingerprint` required by identified `edit_card` (calls.rs:532).
    let mut distinct_notes: BTreeMap<String, (String, String, Vec<(String, String, String)>)> = BTreeMap::new();
    for (note_addr, fid, cid, canon_addr, orig_fp) in bind_meta {
        let body = staged_bodies[&note_addr].1.clone();
        distinct_notes
            .entry(note_addr)
            .or_insert_with(|| (orig_fp, body, Vec::new()))
            .2
            .push((fid, cid, canon_addr));
    }
    let mut note_order = Vec::new();
    for (note_addr, (orig_fp, body, entries)) in distinct_notes {
        edit_calls.push(json!({
            "tool": "edit_card",
            "arguments": { "at": note_addr, "body": body, "base_fingerprint": orig_fp }
        }));
        note_order.push((note_addr, orig_fp, entries));
    }
    if !edit_calls.is_empty() {
        let edit_receipts = crate::calls::invoke_identified(&mut zt, &edit_calls, &bind_prefix)?;
        for ((note_addr, orig_fp, entries), r) in note_order.into_iter().zip(&edit_receipts) {
            let to_fp = r["result"]["after_fingerprint"].as_str().unwrap_or("").to_string();
            applied_bindings.push(json!({
                "address": note_addr,
                "from_fingerprint": orig_fp,
                "to_fingerprint": to_fp,
                "targets": entries.into_iter().map(|(fid, cid, addr)| json!({"fragment_id": fid, "canonical_id": cid, "canonical_address": addr})).collect::<Vec<_>>(),
            }));
        }
    }
    for (note_addr, (from_fp, to_fp, entries)) in recovered_bindings {
        applied_bindings.push(json!({
            "address": note_addr,
            "from_fingerprint": from_fp,
            "to_fingerprint": to_fp,
            "targets": entries.into_iter().map(|(fid, cid, addr)| json!({"fragment_id": fid, "canonical_id": cid, "canonical_address": addr})).collect::<Vec<_>>(),
        }));
    }
    for cur in &applied_bindings {
        if let Some(addr) = cur["address"].as_str().filter(|s| !s.is_empty()) {
            merged_bindings.insert(addr.to_string(), cur.clone());
        }
    }
    util::write_atomic(
        &bindings_path,
        &serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "citation_key": key,
            "map_hash": map_hash,
            "bindings": merged_bindings.into_values().collect::<Vec<_>>(),
        }))?,
    )?;

    let registered_units = if staging.join("ledger.sqlite3").is_file() {
        crate::ledger::register_canonical_models(staging, &mut zt, &allocated_models, &map_hash)?
    } else {
        Vec::new()
    };

    // Publish `allocated.json` only AFTER canonical-unit ledger registration succeeds (fail-closed provenance).
    let allocated_doc = json!({
        "schema_version": 1,
        "citation_key": key,
        "map_hash": map_hash,
        "models": allocated_models,
    });
    util::write_atomic(
        out_dir.join("allocated.json"),
        &serde_json::to_string_pretty(&allocated_doc)?,
    )?;

    let summary = json!({
        "ok": true,
        "step": "allocate",
        "applied": true,
        "citation_key": key,
        "map_hash": map_hash,
        "models": allocated_models.len(),
        "bindings_applied": applied_bindings.len(),
        "registered_units": registered_units,
        "allocated_file": out_dir.join("allocated.json").display().to_string(),
    });
    util::print_line(&util::compact(&summary))?;
    Ok(0)
}

pub fn cli(argv: &[String]) -> Result<i32> {
    let names = ["Step", "Staging", "Map", "Out"];
    let a = Args::parse(&util::bind_positional(argv, &names)?, &names, &["Apply"])?;
    let step = a.choice("Step", &["packet", "validate", "allocate"])?;
    let staging_str = a.required("Staging")?;
    let staging = PathBuf::from(&staging_str);
    let out_dir = {
        let given = a.str("Out");
        if given.is_empty() {
            staging.join("model-map")
        } else {
            PathBuf::from(given)
        }
    };
    match step.as_str() {
        "packet" => step_packet(&staging, &out_dir),
        "validate" => {
            let map_path = PathBuf::from(a.required("Map")?);
            step_validate(&staging, &out_dir, &map_path)
        }
        "allocate" => {
            let map_path = PathBuf::from(a.required("Map")?);
            step_allocate(&staging, &out_dir, &map_path, a.flag("Apply"))
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_staging() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sections")).unwrap();
        std::fs::write(
            root.join("manifest.json"),
            serde_json::to_string_pretty(&json!({
                "citation_key": "bergin2026exchange",
                "book_title": "Exchange Rates and Global Value Chains",
                "groups": [
                    {"n": 1, "chapter": "§1 Introduction", "headings": ["1 Introduction"], "sections": ["s01.md"]},
                    {"n": 2, "chapter": "§2 Formal Model", "headings": ["2 Model"], "sections": ["s02.md"]},
                    {"n": 3, "chapter": "§3 Empirical Panel", "headings": ["3 Empirics"], "sections": ["s03.md"]},
                    {"n": 4, "chapter": "§4 Robustness", "headings": ["4 Robustness"], "sections": ["s04.md"]}
                ]
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(root.join("sections/s01.md"), "# 1 Introduction\n\nOverview text.\n").unwrap();
        std::fs::write(
            root.join("sections/s02.md"),
            "# 2 Model\n\n$$Y_t = A_t K_t^\\alpha$$\n",
        )
        .unwrap();
        std::fs::write(
            root.join("sections/s03.md"),
            "# 3 Empirics\n\n<table><tr><td>Var</td><td>(1)</td></tr></table>\n",
        )
        .unwrap();
        std::fs::write(
            root.join("sections/s04.md"),
            "# 4 Robustness\n\n## 4.1 Appendix Proof\n\n$$\\beta = 1$$\n",
        )
        .unwrap();
        std::fs::write(root.join("completion-g001.json"), r#"{"model_fragments":[],"note_bindings":[]}"#).unwrap();
        std::fs::write(root.join("completion-g004.json"), r#"{"model_fragments":[],"note_bindings":[]}"#).unwrap();
        std::fs::write(
            root.join("completion-g002.json"),
            serde_json::to_string_pretty(&json!({
                "model_fragments": [{
                    "fragment_id": "g002-f1",
                    "level": "formal",
                    "title": "DSGE model of exchange rates",
                    "summary": "Two-country DSGE with GVC",
                    "spans": ["sections/s02.md:1-3"]
                }],
                "note_bindings": [{
                    "note_op": 0,
                    "address": "bergin2026exchange/2|a",
                    "fragment_id": "g002-f1",
                    "relation_kind": "rests-on",
                    "note": "本节推导来自该理论模型"
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("completion-g003.json"),
            serde_json::to_string_pretty(&json!({
                "model_fragments": [{
                    "fragment_id": "g003-e1",
                    "level": "empirical",
                    "title": "Panel regression on GVC pass-through",
                    "summary": "Country-sector panel",
                    "spans": ["sections/s03.md:1-3"]
                }],
                "note_bindings": []
            }))
            .unwrap(),
        )
        .unwrap();
        dir
    }

    #[test]
    fn packet_collects_fragments_and_flags_zero_fragment_sections() {
        let dir = sample_staging();
        let pkt = build_packet(dir.path()).unwrap();
        assert_eq!(pkt["citation_key"], "bergin2026exchange");
        assert_eq!(pkt["fragments"].as_array().unwrap().len(), 2);
        let zeros: Vec<&str> = pkt["zero_fragment_sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(zeros, vec!["sections/s01.md", "sections/s04.md"]);
        let md = render_packet_md(&pkt);
        assert!(md.contains("g002-f1") && md.contains("sections/s04.md"), "{md}");
    }

    #[test]
    fn packet_documents_the_whole_map_and_its_example_validates() {
        let md = render_packet_md(&json!({"citation_key":"Example2026"}));
        for field in [
            "schema_version", "citation_key", "models", "discarded_fragments", "zero_fragment_sections",
            "canonical_id", "level", "title", "question", "anchor", "spans", "fragments",
            "secondary_refs", "needs_owner_decision", "owner_question", "fragment_id", "section",
            "disposition", "reason", "no_model", "absorbed_into:<id>", "attach_to:<id>", "new_model:<id>",
            "inclusive range", "Line numbers start at 1",
        ] {
            assert!(md.contains(field), "missing {field}");
        }
        let example = md.split_once("```json\n").unwrap().1.split_once("\n```").unwrap().0;
        let example: Value = serde_json::from_str(example).unwrap();
        let packet = json!({
            "citation_key":"Example2026",
            "group_anchors":["Example2026/1"],
            "sections":[{"section":"sections/s01.md","file":"s01.md","lines":1}],
            "fragments":[{"fragment_id":"g001-f1","level":"concept","spans":["sections/s01.md:1"]}],
            "zero_fragment_sections":[]
        });
        assert_eq!(validate_map(&packet, &example)["status"], "valid");
    }

    #[test]
    fn validate_file_reports_bom_and_malformed_json_and_preserves_owner_exit() {
        let dir = sample_staging();
        let path = dir.path().join("map.json");
        for (bytes, diagnostic) in [(b"\xef\xbb\xbf{}".as_slice(), "UTF-8 BOM"), (b"{".as_slice(), "failed to parse model-map JSON")] {
            std::fs::write(&path, bytes).unwrap();
            let (code, result) = validate_file(dir.path(), dir.path(), &path).unwrap();
            assert_eq!(code, 1);
            assert_eq!(result["ok"], false);
            assert_eq!(result["status"], "invalid");
            assert!(result["faults"][0].as_str().unwrap().contains(diagnostic));
        }
        let map = json!({
            "schema_version":1, "citation_key":"bergin2026exchange",
            "models":[{"canonical_id":"main","level":"formal","title":"汇率传导","question":"汇率如何传导？",
                "anchor":"bergin2026exchange/2","spans":["sections/s02.md"],"fragments":["g002-f1"],
                "needs_owner_decision":true,"owner_question":"是否拆分模型？"}],
            "discarded_fragments":[{"fragment_id":"g003-e1","reason":"example excludes the empirical model"}],
            "zero_fragment_sections":[
                {"section":"sections/s01.md","disposition":"no_model","reason":"引言"},
                {"section":"sections/s04.md","disposition":"no_model","reason":"本例单列附录"}
            ]
        });
        std::fs::write(&path, map.to_string()).unwrap();
        let (code, result) = validate_file(dir.path(), dir.path(), &path).unwrap();
        assert_eq!(code, 3, "{result}");
        assert_eq!(result["status"], "owner_decision_needed");
        assert_eq!(result["questions"][0]["question"], "是否拆分模型？");
    }

    #[test]
    fn validate_map_enforces_coverage_no_mixed_level_zero_section_recall_and_owner_stop() {
        let dir = sample_staging();
        let pkt = build_packet(dir.path()).unwrap();

        let valid = json!({
            "schema_version": 1,
            "citation_key": "bergin2026exchange",
            "models": [
                {
                    "canonical_id": "dsge-main",
                    "level": "formal",
                    "title": "两国外生冲击下的全球价值链 DSGE 模型",
                    "question": "汇率波动如何经由中间品贸易传导？",
                    "anchor": "bergin2026exchange/2",
                    "spans": ["sections/s02.md:1-3", "sections/s04.md:1-5"],
                    "fragments": ["g002-f1"]
                },
                {
                    "canonical_id": "panel-passthrough",
                    "level": "empirical",
                    "title": "全球价值链汇率传导面板估计",
                    "question": "跨国行业层面的汇率传导弹性有多大？",
                    "anchor": "bergin2026exchange/3",
                    "spans": ["sections/s03.md:1-3"],
                    "fragments": ["g003-e1"],
                    "secondary_refs": ["dsge-main"]
                }
            ],
            "zero_fragment_sections": [
                {"section": "sections/s01.md", "disposition": "no_model", "reason": "引言综述"},
                {"section": "sections/s04.md", "disposition": "attach_to:dsge-main", "reason": "附录证明属于主 DSGE 模型"}
            ]
        });
        let r_ok = validate_map(&pkt, &valid);
        assert_eq!(r_ok["ok"], json!(true), "{r_ok}");
        assert_eq!(r_ok["status"], json!("valid"));
        assert!(render_packet_md(&pkt).contains("Owner: Xingtong Chen"));

        // Invalid span (missing file / out-of-bounds line) is rejected
        let mut bad_span = valid.clone();
        bad_span["models"][0]["spans"] = json!(["sections/missing.md:900-950"]);
        let r_span = validate_map(&pkt, &bad_span);
        assert_eq!(r_span["ok"], json!(false));
        assert!(r_span["faults"].to_string().contains("invalid_span"), "{r_span}");

        // Zero-fragment section disposition `attach_to:<cid>` / `absorbed_into:<cid>` must be covered by `<cid>.spans` (Astra R2 #7)
        let mut bad_disp = valid.clone();
        bad_disp["models"][0]["spans"] = json!(["sections/s02.md:1-3"]);
        let r_disp = validate_map(&pkt, &bad_disp);
        assert_eq!(r_disp["ok"], json!(false));
        assert!(r_disp["faults"].to_string().contains("disposition_span_mismatch"), "{r_disp}");

        // Incomplete group or duplicate fragment_id blocks validation
        let mut inc_pkt = pkt.clone();
        inc_pkt["incomplete_groups"] = json!([4]);
        inc_pkt["duplicate_source_fragments"] = json!(["duplicate fragment_id `f1` across group 2 and group 3"]);
        let r_inc = validate_map(&inc_pkt, &valid);
        assert_eq!(r_inc["ok"], json!(false));
        assert!(r_inc["faults"].to_string().contains("incomplete_group"), "{r_inc}");
        assert!(r_inc["faults"].to_string().contains("duplicate_source_fragment"), "{r_inc}");

        // Mixed empirical + formal merge + uncovered zero-fragment section -> invalid
        let bad = json!({
            "schema_version": 1,
            "citation_key": "bergin2026exchange",
            "models": [{
                "canonical_id": "merged-all",
                "level": "formal",
                "title": "强行合并理论与实证",
                "question": "测试",
                "anchor": "bergin2026exchange/2",
                "spans": ["sections/s02.md:1-3"],
                "fragments": ["g002-f1", "g003-e1"]
            }],
            "zero_fragment_sections": [
                {"section": "sections/s01.md", "disposition": "no_model", "reason": "引言"}
            ]
        });
        let r_bad = validate_map(&pkt, &bad);
        assert_eq!(r_bad["ok"], json!(false));
        let faults_str = r_bad["faults"].to_string();
        assert!(faults_str.contains("mixed_level_merge"), "{r_bad}");
        assert!(faults_str.contains("missing_zero_fragment_disposition") && faults_str.contains("sections/s04.md"), "{r_bad}");

        // Ambiguous model boundary triggers owner_decision_needed stop
        let mut ambiguous = valid.clone();
        ambiguous["models"][0]["needs_owner_decision"] = json!(true);
        ambiguous["models"][0]["owner_question"] = json!("§4 是否应拆为独立模型？");
        let r_amb = validate_map(&pkt, &ambiguous);
        assert_eq!(r_amb["ok"], json!(false));
        assert_eq!(r_amb["status"], json!("owner_decision_needed"));
    }

    #[test]
    fn validate_map_rejects_canonical_spans_missing_claimed_fragment_section() {
        let pkt = json!({
            "schema_version": 1,
            "citation_key": "K",
            "group_anchors": ["K/2", "K/7"],
            "sections": [
                {"section": "sections/s02.md", "file": "s02.md", "group": 2, "lines": 100},
                {"section": "sections/s07.md", "file": "s07.md", "group": 7, "lines": 80}
            ],
            "fragments": [
                {"fragment_id": "g002-f1", "level": "formal", "title": "Main", "spans": ["sections/s02.md:1-50"]},
                {"fragment_id": "g007-f1", "level": "formal", "title": "Appendix", "spans": ["sections/s07.md:1-40"]}
            ],
            "zero_fragment_sections": []
        });
        let missing_appendix_span = json!({
            "schema_version": 1,
            "citation_key": "K",
            "models": [{
                "canonical_id": "main-model",
                "level": "formal",
                "title": "主模型",
                "question": "研究创新机制",
                "anchor": "K/2",
                "spans": ["sections/s02.md:1-50"],
                "fragments": ["g002-f1", "g007-f1"]
            }],
            "discarded_fragments": [],
            "zero_fragment_sections": []
        });
        let r = validate_map(&pkt, &missing_appendix_span);
        assert_eq!(r["ok"], json!(false));
        let faults_str = r["faults"].to_string();
        assert!(faults_str.contains("uncovered_fragment_span"), "{faults_str}");
        assert!(faults_str.contains("s07.md"), "{faults_str}");
    }

    #[test]
    fn group_draft_validation_accepts_fragments_and_rejects_archive_model_creates() {
        let calls = vec![json!({"tool": "create_successor", "arguments": {"at": "K/2", "kind": "side", "type": "idea", "title": "笔记", "body": "内容"}})];
        let draft = json!({
            "schema_version": 2,
            "model_fragments": [{"fragment_id": "g002-f1", "level": "formal", "title": "M", "summary": "S", "spans": ["sections/s02.md:1-10"]}],
            "note_bindings": [{"note_op": 0, "fragment_id": "g002-f1", "relation_kind": "rests-on"}]
        });
        assert!(validate_group_draft_fragments(&draft, &calls, false).unwrap());
        assert!(econ_model_map_violation("create_successor", &json!({"type": "model"})).is_some());
        assert!(econ_model_map_violation("retype_card", &json!({"type": "model"})).is_some());
        assert!(econ_model_map_violation("create_successor", &json!({"type": "idea"})).is_none());
    }

    #[test]
    fn deferred_note_binding_inserts_before_source_line_idempotently() {
        let body = "核心结论。\n\n来源：[[K]] §2";
        let once = apply_note_binding_text(body, "K/2|b", "rests-on", "推导基于该模型").unwrap();
        assert_eq!(once, "核心结论。\n\n依赖 [[K/2|b]]：推导基于该模型。\n\n来源：[[K]] §2");
        assert!(apply_note_binding_text(&once, "K/2|b", "rests-on", "推导基于该模型").is_none());
    }

    #[test]
    fn allocated_model_and_binding_helpers_read_staging_artifacts_and_writes_cards_flag() {
        let dir = tempfile::tempdir().unwrap();
        let mm = dir.path().join("model-map");
        std::fs::create_dir_all(&mm).unwrap();
        std::fs::write(
            mm.join("allocated.json"),
            serde_json::to_string_pretty(&json!({
                "schema_version": 1,
                "citation_key": "K",
                "map_hash": "abc123",
                "models": [{
                    "canonical_id": "emp-panel",
                    "address": "K/3|a",
                    "level": "empirical",
                    "spans": ["sections/s03.md:1-80", "sections/s07.md:10-40"],
                    "groups": [3, 7]
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            mm.join("bindings-applied.json"),
            serde_json::to_string_pretty(&json!({
                "schema_version": 1,
                "citation_key": "K",
                "map_hash": "abc123",
                "bindings": [{
                    "address": "K/3|b",
                    "from_fingerprint": "fp-before",
                    "to_fingerprint": "fp-after"
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        let staging_str = dir.path().to_string_lossy().to_string();
        let info = allocated_model_info(&staging_str, "K/3|a").unwrap();
        assert_eq!(info.0, "emp-panel");
        assert_eq!(info.1, vec!["sections/s03.md:1-80", "sections/s07.md:10-40"]);
        assert_eq!(info.2, vec![3, 7]);
        assert!(allocated_model_info(&staging_str, "K/9|z").is_none());

        let groups_map = allocated_groups_by_model(&staging_str);
        assert_eq!(
            groups_map.get("K/3|a"),
            Some(&BTreeSet::from(["3".to_string(), "7".to_string()]))
        );

        let bindings = load_authorized_bindings(dir.path()).unwrap();
        assert_eq!(
            bindings.get("K/3|b"),
            Some(&("fp-before".to_string(), "fp-after".to_string()))
        );

        // util::writes_cards only treats `model-map -Step allocate -Apply` as card-writing.
        let s_vec = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!crate::util::writes_cards("model-map", &s_vec(&["-Step", "packet", "-Staging", "x"])));
        assert!(!crate::util::writes_cards("model-map", &s_vec(&["-Step", "validate", "-Staging", "x", "-Map", "m"])));
        assert!(!crate::util::writes_cards("model-map", &s_vec(&["-Step", "allocate", "-Staging", "x", "-Map", "m"])));
        assert!(crate::util::writes_cards("model-map", &s_vec(&["-Step", "allocate", "-Staging", "x", "-Map", "m", "-Apply"])));
    }

    #[test]
    fn authorized_layer_links_strip_only_recorded_event_and_finding_backlinks() {
        let dir = tempfile::tempdir().unwrap();
        let f_dir = dir.path().join("findings");
        let e_dir = dir.path().join("events");
        std::fs::create_dir_all(&f_dir).unwrap();
        std::fs::create_dir_all(&e_dir).unwrap();
        std::fs::write(
            f_dir.join("state.json"),
            serde_json::to_string_pretty(&json!({
                "applied": {
                    "fd-g001": {
                        "entries": [
                            {"card": "K/1|d", "title": "82% 受访者偏好确定收益", "supports": ["K/1|c|8"]}
                        ]
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            e_dir.join("state.json"),
            serde_json::to_string_pretty(&json!({
                "applied": {
                    "ev-g001": {
                        "entries": [
                            {"card": "K/1|e", "title": "1979 年实验室决策实验", "supports": ["K/1|c|8"]}
                        ]
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let base_body = "核心结论。\n\n来源：[[K/1]] §2";
        let base_card = json!({"title": "确定性效应", "body": base_body, "type": "idea"});
        let expected_fp = crate::calls::authored_fingerprint(&base_card);

        let allowed = load_authorized_layer_links(dir.path());
        let set = allowed.get("K/1|c|8").expect("expected authorized lines");

        // Live card with both authorized Event and Finding trailing backlink paragraphs matches exact SHA-256.
        let with_both = format!(
            "{base_body}\n\n案例 [[K/1|e]]：1979 年实验室决策实验。\n\n印证 [[K/1|d]]：82% 受访者偏好确定收益。"
        );
        let live_ok = json!({"title": "确定性效应", "body": with_both, "type": "idea"});
        assert_eq!(stripped_layer_fingerprint(&live_ok, set).as_deref(), Some(expected_fp.as_str()));

        // Any unauthorized 1-character body edit fails to match expected_fp.
        let tampered = format!(
            "核心结论！\n\n来源：[[K/1]] §2\n\n印证 [[K/1|d]]：82% 受访者偏好确定收益。"
        );
        let live_tampered = json!({"title": "确定性效应", "body": tampered, "type": "idea"});
        assert_ne!(stripped_layer_fingerprint(&live_tampered, set).as_deref(), Some(expected_fp.as_str()));

        // An unrecorded backlink paragraph is NOT stripped.
        let unrecorded = format!(
            "{base_body}\n\n印证 [[K/1|z]]：未登记发现。"
        );
        let live_unrecorded = json!({"title": "确定性效应", "body": unrecorded, "type": "idea"});
        assert_eq!(stripped_layer_fingerprint(&live_unrecorded, set), None);
    }
}

/// Loads exact backlink lines (`案例 [[card]]：title。` / `印证 [[card]]：title。`) recorded in
/// `<staging>/events/state.json` and `<staging>/findings/state.json` keyed by supported Idea Card address.
fn load_authorized_layer_links(staging: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (dir, kind) in [("events", "案例"), ("findings", "印证")] {
        let path = staging.join(dir).join("state.json");
        let Ok(doc) = util::read_json(&path) else {
            continue;
        };
        let Some(applied) = doc["applied"].as_object() else {
            continue;
        };
        for job in applied.values() {
            for entry in job["entries"].as_array().into_iter().flatten() {
                let Some(card) = entry["card"].as_str().filter(|s| !s.is_empty()) else {
                    continue;
                };
                let title = entry["title"].as_str().unwrap_or("");
                let line = crate::event::layer::link_line(kind, card, title);
                for sup in entry["supports"].as_array().into_iter().flatten() {
                    if let Some(addr) = sup.as_str().filter(|s| !s.is_empty()) {
                        out.entry(addr.to_string()).or_default().insert(line.clone());
                    }
                }
            }
        }
    }
    out
}

/// Strips trailing `\n\n`-separated paragraphs whose non-empty lines are ALL in `allowed_lines`
/// (matching `event/layer.rs`'s `format!("{}\n\n{joined}", body.trim_end())`), then returns the
/// SHA-256 `authored_fingerprint` of the stripped Card if at least one authorized paragraph was removed.
fn stripped_layer_fingerprint(card: &Value, allowed_lines: &BTreeSet<String>) -> Option<String> {
    let orig = card["body"].as_str()?;
    let mut trimmed = orig.trim_end();
    let mut stripped_any = false;
    while let Some(idx) = trimmed.rfind("\n\n") {
        let tail = &trimmed[idx + 2..];
        let lines: Vec<&str> = tail.lines().filter(|l| !l.trim().is_empty()).collect();
        if !lines.is_empty() && lines.iter().all(|l| allowed_lines.contains(*l)) {
            trimmed = trimmed[..idx].trim_end();
            stripped_any = true;
        } else {
            break;
        }
    }
    if !stripped_any {
        return None;
    }
    let mut cloned = card.clone();
    cloned["body"] = json!(trimmed);
    Some(crate::calls::authored_fingerprint(&cloned))
}
