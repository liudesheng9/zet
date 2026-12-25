use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::artifact::{self, ArtifactStatus, MAX_UPLOAD_BYTES, StoredArtifact};

const ADD: &str = "usage: zt artifact add <file|-> [--caption <text>] [--json]";
const INFO: &str = "usage: zt artifact info <sha256> [--json]";
const PRUNE: &str = "usage: zt artifact prune [--apply] [--confirm <token>] [--older-than <dur>] [--move-to <dir>] [--json]";

pub(crate) fn run_cli(args: &[String]) -> Result<()> {
    match args.split_first() {
        Some((cmd, args)) if cmd == "add" => {
            let (file, caption, json_output) = parse_add(args)?;
            let root = crate::require_archive_root()?;
            let added = if file == "-" {
                add(&root, io::stdin().lock(), caption)?
            } else {
                add_file(&root, Path::new(file), caption)?
            };
            if json_output {
                print_json(&added.to_json())?;
            } else {
                println!("{}", added.markdown);
            }
        }
        Some((cmd, args)) if cmd == "info" => {
            let (digest, json_output) = match args {
                [digest] => (digest, false),
                [digest, flag] if flag == "--json" => (digest, true),
                [flag, digest] if flag == "--json" => (digest, true),
                _ => bail!("{INFO}"),
            };
            let report = info(&crate::require_archive_root()?, digest)?;
            if json_output {
                print_json(&report.to_json())?;
            } else {
                report.print();
            }
        }
        Some((cmd, args)) if cmd == "prune" => {
            let options = PruneOptions::parse(args)?;
            let report = prune(&crate::require_archive_root()?, &options)?;
            if options.json_output {
                print_json(&report.to_json())?;
            } else {
                report.print(&options);
            }
        }
        _ => bail!("usage: zt artifact add|info|prune"),
    }
    Ok(())
}

fn print_json(value: &Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn parse_add(args: &[String]) -> Result<(&str, Option<&str>, bool)> {
    let mut file = None;
    let mut caption = None;
    let mut json_output = false;
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "--caption" if caption.is_none() => caption = Some(args.next().context(ADD)?),
            "--json" if !json_output => json_output = true,
            file_arg if !file_arg.starts_with("--") && file.is_none() => file = Some(file_arg),
            _ => bail!("{ADD}"),
        }
    }
    Ok((file.context(ADD)?, caption, json_output))
}

pub(crate) struct Added {
    stored: StoredArtifact,
    pub(crate) markdown: String,
}

impl Added {
    fn to_json(&self) -> Value {
        let stored = &self.stored;
        json!({
            "sha256": stored.sha256,
            "address": format!("artifact:{}", stored.sha256),
            "media_type": stored.media_type,
            "bytes": stored.bytes,
            "width": stored.width,
            "height": stored.height,
            "deduplicated": stored.deduplicated,
            "markdown": self.markdown,
        })
    }
}

pub(crate) fn add_file(root: &Path, file: &Path, caption: Option<&str>) -> Result<Added> {
    let metadata = fs::metadata(file).with_context(|| format!("failed to stat {}", file.display()))?;
    ensure!(metadata.is_file(), "{} is not a regular file", file.display());
    let input = File::open(file).with_context(|| format!("failed to open {}", file.display()))?;
    ensure!(input.metadata()?.is_file(), "{} is not a regular file", file.display());
    add(root, input, caption)
}

fn add(root: &Path, input: impl Read, caption: Option<&str>) -> Result<Added> {
    let caption = caption.unwrap_or("");
    artifact::encode_caption(caption)?;
    let mut bytes = Vec::new();
    input.take((MAX_UPLOAD_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    let stored = artifact::store_validated(root, &bytes, &artifact::local_source(), MAX_UPLOAD_BYTES)?;
    let markdown = artifact::figure_markdown(caption, &stored.sha256)?;
    Ok(Added { stored, markdown })
}

/// Visit one row per live Card, across both Workspaces, in the same read as its revision.
fn scan_cards(
    root: &Path,
    mut visit: impl FnMut(String, Option<String>, &str),
) -> Result<u64> {
    let conn = crate::open_existing_db(root)?;
    let tx = conn.unchecked_transaction()?;
    let revision = crate::link_index::revision(&tx)?;
    let has_identity: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'card_identity')",
        [],
        |row| row.get(0),
    )?;
    let mut stmt = tx.prepare(if has_identity {
        "SELECT COALESCE(c.location, c.citation_key), ci.card_id, c.text
         FROM cards c LEFT JOIN card_identity ci ON ci.card_row = c.row_id AND ci.status = 'live'"
    } else {
        "SELECT COALESCE(location, citation_key), NULL, text FROM cards"
    })?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        visit(row.get(0)?, row.get(1)?, row.get_ref(2)?.as_str()?);
    }
    Ok(revision)
}

struct CardReference {
    card_id: Option<String>,
    address: String,
    occurrences: usize,
}

impl CardReference {
    fn to_json(&self) -> Value {
        json!({
            "card_id": self.card_id,
            "address": self.address,
            "occurrences": self.occurrences,
        })
    }
}

struct Info {
    sha256: String,
    status: &'static str,
    media_type: Option<&'static str>,
    bytes: Option<u64>,
    width: Option<u32>,
    height: Option<u32>,
    source: Option<Value>,
    cards: Vec<CardReference>,
    total_occurrences: usize,
}

fn info(root: &Path, input: &str) -> Result<Info> {
    let digest = input.strip_prefix("artifact:").unwrap_or(input);
    ensure!(artifact::is_digest(digest), "expected a 64-digit lowercase SHA-256 digest");
    let (status, image, bytes) = artifact::inspect_stored(root, digest);
    let source = artifact::source(root, digest);
    let mut cards = BTreeMap::new();
    scan_cards(root, |address, card_id, text| {
        let (_, counts) = artifact::image_artifact_occurrences(text);
        let occurrences = counts.get(digest).copied().unwrap_or(0);
        if occurrences > 0 {
            let key = (card_id.is_some(), card_id.as_ref().unwrap_or(&address).clone());
            let card = cards.entry(key).or_insert(CardReference { card_id, address, occurrences: 0 });
            card.occurrences += occurrences;
        }
    })?;
    let mut cards: Vec<_> = cards.into_values().collect();
    cards.sort_by(|a, b| a.address.cmp(&b.address));
    let total_occurrences = cards.iter().map(|card| card.occurrences).sum();
    Ok(Info {
        sha256: digest.into(),
        status: match status {
            ArtifactStatus::Present => "present",
            ArtifactStatus::Missing => "missing",
            ArtifactStatus::Corrupt => "corrupt",
        },
        media_type: image.as_ref().map(|image| image.media_type),
        bytes,
        width: image.as_ref().and_then(|image| image.width),
        height: image.as_ref().and_then(|image| image.height),
        source,
        cards,
        total_occurrences,
    })
}

impl Info {
    fn to_json(&self) -> Value {
        let cards: Vec<_> = self.cards.iter().map(CardReference::to_json).collect();
        json!({
            "sha256": self.sha256,
            "status": self.status,
            "media_type": self.media_type,
            "bytes": self.bytes,
            "width": self.width,
            "height": self.height,
            "source": self.source,
            "cards": cards,
            "total_occurrences": self.total_occurrences,
        })
    }

    fn print(&self) {
        println!("artifact:{} ({})", self.sha256, self.status);
        println!("media type: {}", self.media_type.unwrap_or("unknown"));
        match self.bytes {
            Some(bytes) => println!("bytes: {bytes}"),
            None => println!("bytes: unknown"),
        }
        if let (Some(width), Some(height)) = (self.width, self.height) {
            println!("dimensions: {width} × {height}");
        }
        match &self.source {
            Some(source) if artifact::is_scholar_source(source) => println!("source: Scholar Archive {source}"),
            Some(source) if !source.is_null() => println!("source: {source}"),
            _ => println!("source: unknown"),
        }
        println!("{} occurrences in {} live Cards", self.total_occurrences, self.cards.len());
        for card in &self.cards {
            let id = card.card_id.as_ref().map_or_else(String::new, |id| format!(" [{id}]"));
            println!("  {}{id}: {}", card.address, card.occurrences);
        }
    }
}

struct PruneOptions {
    apply: bool,
    confirm: Option<String>,
    older_than: Duration,
    move_to: Option<PathBuf>,
    json_output: bool,
}

impl PruneOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut options = Self {
            apply: false,
            confirm: None,
            older_than: Duration::from_secs(7 * 86_400),
            move_to: None,
            json_output: false,
        };
        let mut age_given = false;
        let mut args = args.iter().map(String::as_str);
        while let Some(arg) = args.next() {
            match arg {
                "--apply" if !options.apply => options.apply = true,
                "--confirm" if options.confirm.is_none() => {
                    options.confirm = Some(args.next().context(PRUNE)?.into());
                }
                "--older-than" if !age_given => {
                    options.older_than = duration(args.next().context(PRUNE)?)?;
                    age_given = true;
                }
                "--move-to" if options.move_to.is_none() => {
                    let path = args.next().filter(|arg| !arg.is_empty() && !arg.starts_with("--"))
                        .context(PRUNE)?;
                    options.move_to = Some(std::path::absolute(path)?);
                }
                "--json" if !options.json_output => options.json_output = true,
                _ => bail!("{PRUNE}"),
            }
        }
        ensure!(options.confirm.is_none() || options.apply, "--confirm requires --apply");
        Ok(options)
    }
}

fn duration(input: &str) -> Result<Duration> {
    let unit_start = input.char_indices().next_back().map_or(0, |(index, _)| index);
    let (number, unit) = input.split_at(unit_start);
    let multiplier = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3_600,
        "d" => 86_400,
        _ => bail!("invalid duration `{input}` (use an integer followed by s, m, h, or d)"),
    };
    ensure!(!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()), "invalid duration `{input}`");
    let seconds = number.parse::<u64>()?.checked_mul(multiplier).context("duration is too large")?;
    Ok(Duration::from_secs(seconds))
}

#[derive(Default)]
struct FileTotals {
    count: usize,
    bytes: u64,
}

impl FileTotals {
    fn to_json(&self) -> Value {
        json!({ "count": self.count, "bytes": self.bytes })
    }

    fn record(&mut self, bytes: u64) {
        self.count += 1;
        self.bytes += bytes;
    }
}

struct Candidate {
    sha256: String,
    file: String,
    bytes: u64,
    mtime_secs: i64,
    sidecar_present: bool,
    mtime: SystemTime,
}

impl Candidate {
    fn to_json(&self) -> Value {
        json!({
            "sha256": self.sha256,
            "file": self.file,
            "bytes": self.bytes,
            "mtime_secs": self.mtime_secs,
            "sidecar_present": self.sidecar_present,
        })
    }
}

struct Plan {
    archive_revision: u64,
    older_than_secs: u64,
    move_to: Option<PathBuf>,
    referenced: FileTotals,
    eligible: FileTotals,
    within_grace: FileTotals,
    corrupt: FileTotals,
    candidates: Vec<Candidate>,
}

impl Plan {
    fn to_json(&self) -> Value {
        let candidates: Vec<_> = self.candidates.iter().map(Candidate::to_json).collect();
        json!({
            "archive_revision": self.archive_revision,
            "older_than_secs": self.older_than_secs,
            "move_to": self.move_to,
            "referenced": self.referenced.to_json(),
            "eligible": self.eligible.to_json(),
            "within_grace": self.within_grace.to_json(),
            "corrupt": self.corrupt.to_json(),
            "candidates": candidates,
        })
    }
}

fn prune_plan(root: &Path, options: &PruneOptions, now: SystemTime) -> Result<Plan> {
    let mut referenced = BTreeSet::new();
    let archive_revision = scan_cards(root, |_, _, text| referenced.extend(artifact::references(text)))?;
    let mut plan = Plan {
        archive_revision,
        older_than_secs: options.older_than.as_secs(),
        move_to: options.move_to.clone(),
        referenced: FileTotals::default(),
        eligible: FileTotals::default(),
        within_grace: FileTotals::default(),
        corrupt: FileTotals::default(),
        candidates: Vec::new(),
    };
    let folder = artifact::folder(root);
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(plan),
        Err(error) => return Err(error).with_context(|| format!("failed to scan {}", folder.display())),
    };
    let mut statuses = BTreeMap::new();
    for entry in entries {
        let entry = entry?;
        let Ok(file) = entry.file_name().into_string() else { continue };
        let Some((digest, extension)) = file.rsplit_once('.') else { continue };
        if !artifact::is_digest(digest) || !matches!(extension, "png" | "jpg" | "gif" | "webp" | "svg" | "bmp") {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let bytes = metadata.len();
        match statuses.entry(digest.to_owned()).or_insert_with(|| artifact::verify(root, digest)) {
            ArtifactStatus::Missing => continue,
            ArtifactStatus::Corrupt => {
                plan.corrupt.record(bytes);
                continue;
            }
            ArtifactStatus::Present => {}
        }
        let sidecar = verified_sidecar(&folder, digest, &file, bytes);
        if sidecar.is_err() {
            plan.corrupt.record(bytes);
        }
        if referenced.contains(digest) {
            plan.referenced.record(bytes);
            continue;
        }
        let Ok(sidecar) = sidecar else { continue };
        let sidecar_present = sidecar.is_some();
        let mtime = metadata.modified()?;
        if now.duration_since(mtime).is_ok_and(|age| age >= options.older_than) {
            let (mtime_secs, _) = mtime_key(mtime);
            plan.eligible.record(bytes);
            plan.candidates.push(Candidate { sha256: digest.into(), file, bytes, mtime_secs, sidecar_present, mtime });
        } else {
            plan.within_grace.record(bytes);
        }
    }
    plan.candidates.sort_by(|a, b| (&a.sha256, &a.file).cmp(&(&b.sha256, &b.file)));
    Ok(plan)
}

fn mtime_key(mtime: SystemTime) -> (i64, u32) {
    match mtime.duration_since(UNIX_EPOCH) {
        Ok(age) => (age.as_secs() as i64, age.subsec_nanos()),
        Err(error) => {
            let age = error.duration();
            let nanos = age.subsec_nanos();
            if nanos == 0 { (-(age.as_secs() as i64), 0) }
            else { (-(age.as_secs() as i64) - 1, 1_000_000_000 - nanos) }
        }
    }
}

fn confirmation(plan: &Plan) -> Result<String> {
    let files: Vec<_> = plan.candidates.iter()
        .map(|file| (&file.sha256, &file.file, file.bytes, mtime_key(file.mtime)))
        .collect();
    let binding = serde_json::to_vec(&(plan.archive_revision, plan.older_than_secs, &plan.move_to, files))?;
    Ok(format!("prune-{}", &artifact::sha256_hex(&binding)[..16]))
}

enum PruneReport {
    Plan {
        applied: bool,
        confirm: Option<String>,
        plan: Plan,
    },
    Applied {
        applied: bool,
        pruned_count: usize,
        pruned_bytes: u64,
        corrupt: FileTotals,
        moved_to: Option<PathBuf>,
        digests: Vec<String>,
    },
}

fn prune(root: &Path, options: &PruneOptions) -> Result<PruneReport> {
    let Some(token) = &options.confirm else {
        // A preview creates no lock file and writes nothing. Only the locked rescan authorizes removal.
        let plan = prune_plan(root, options, SystemTime::now())?;
        if options.apply && plan.candidates.is_empty() {
            return Ok(applied_report(plan));
        }
        let confirm = options.apply.then(|| confirmation(&plan)).transpose()?;
        return Ok(PruneReport::Plan { applied: false, confirm, plan });
    };
    let _edit_lock = crate::acquire_edit_lock_within(root, Duration::from_secs(15), "artifact prune")?;
    let _artifact_lock = artifact::lock_exclusive(root)?;
    let plan = prune_plan(root, options, SystemTime::now())?;
    ensure!(*token == confirmation(&plan)?, "artifact prune plan changed or confirmation token is invalid; run `zt artifact prune --apply` again with the same options");
    if !plan.candidates.is_empty() {
        apply_plan(root, &plan)?;
    }
    Ok(applied_report(plan))
}

fn applied_report(plan: Plan) -> PruneReport {
    PruneReport::Applied {
        applied: true,
        pruned_count: plan.eligible.count,
        pruned_bytes: plan.eligible.bytes,
        corrupt: plan.corrupt,
        moved_to: plan.move_to,
        digests: plan.candidates.into_iter().map(|file| file.sha256).collect(),
    }
}

fn verified_sidecar(
    folder: &Path,
    digest: &str,
    blob_name: &str,
    blob_bytes: u64,
) -> Result<Option<(PathBuf, Vec<u8>)>> {
    let path = folder.join(format!("{digest}.json"));
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("failed to stat {}", path.display())),
    };
    ensure!(metadata.is_file(), "sidecar {} is not a regular file", path.display());
    let raw = fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
    ensure!(artifact::validate_sidecar(&raw, digest, Some(blob_name), Some(blob_bytes)).is_some(),
        "invalid provenance sidecar {}", path.display());
    Ok(Some((path, raw)))
}

fn apply_plan(root: &Path, plan: &Plan) -> Result<()> {
    let folder = artifact::folder(root);
    if let Some(destination) = &plan.move_to {
        fs::create_dir_all(destination)?;
        ensure!(destination.canonicalize()? != folder.canonicalize()?, "--move-to must be outside the source artifact directory itself");
        // Keep every original until all destination copies have been verified.
        for file in &plan.candidates {
            let source = folder.join(&file.file);
            let mut bytes = Vec::new();
            File::open(&source)?.take((MAX_UPLOAD_BYTES + 1) as u64).read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 == file.bytes && artifact::sha256_hex(&bytes) == file.sha256,
                "source artifact {} changed during the move", file.sha256);
            persist_copy(destination, &file.file, &bytes, |copy| {
                artifact::sha256_hex(copy) == file.sha256
            })?;
            if let Some((_, bytes)) = verified_sidecar(&folder, &file.sha256, &file.file, file.bytes)? {
                let name = format!("{}.json", file.sha256);
                persist_copy(destination, &name, &bytes, |copy| copy == bytes.as_slice())?;
            }
        }
    }
    for file in &plan.candidates {
        let sidecar = verified_sidecar(&folder, &file.sha256, &file.file, file.bytes)?;
        let path = folder.join(&file.file);
        fs::remove_file(&path).with_context(|| format!("failed to remove {}", path.display()))?;
        if let Some((path, _)) = sidecar {
            fs::remove_file(&path).with_context(|| format!("failed to remove {}", path.display()))?;
        }
    }
    Ok(())
}

/// Publish without replacing an unrelated destination. An identical copy can survive a retry.
fn persist_copy(
    folder: &Path,
    name: &str,
    bytes: &[u8],
    verify: impl FnOnce(&[u8]) -> bool,
) -> Result<()> {
    let path = folder.join(name);
    match fs::symlink_metadata(&path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut temp = tempfile::NamedTempFile::new_in(folder)?;
            temp.write_all(bytes)?;
            temp.as_file().sync_all()?;
            if let Err(error) = temp.persist_noclobber(&path) {
                if error.error.kind() != io::ErrorKind::AlreadyExists {
                    return Err(error.error).with_context(|| format!("failed to copy to {}", path.display()));
                }
            }
        }
        Err(error) => return Err(error).with_context(|| format!("failed to stat {}", path.display())),
    }
    let metadata = fs::symlink_metadata(&path)?;
    ensure!(metadata.is_file() && metadata.len() == bytes.len() as u64, "destination conflicts with {}", path.display());
    let mut copy = Vec::new();
    File::open(&path)?.take(bytes.len() as u64 + 1).read_to_end(&mut copy)?;
    ensure!(verify(&copy), "destination contents differ at {}", path.display());
    Ok(())
}

impl PruneReport {
    fn to_json(&self) -> Value {
        match self {
            Self::Plan { applied, confirm, plan } => {
                let mut report = plan.to_json();
                report["applied"] = json!(applied);
                if let Some(confirm) = confirm {
                    report["confirm"] = json!(confirm);
                }
                report
            }
            Self::Applied { applied, pruned_count, pruned_bytes, corrupt, moved_to, digests } => json!({
                "applied": applied,
                "pruned_count": pruned_count,
                "pruned_bytes": pruned_bytes,
                "corrupt": corrupt.to_json(),
                "moved_to": moved_to,
                "digests": digests,
            }),
        }
    }

    fn print(&self, options: &PruneOptions) {
        match self {
            Self::Plan { confirm, plan, .. } => {
                println!("archive revision: {}", plan.archive_revision);
                for (label, totals) in [
                    ("referenced", &plan.referenced),
                    ("unreferenced eligible", &plan.eligible),
                    ("unreferenced within grace", &plan.within_grace),
                    ("corrupt", &plan.corrupt),
                ] {
                    println!("{label}: {} files, {} bytes", totals.count, totals.bytes);
                }
                if let Some(token) = confirm {
                    for file in &plan.candidates {
                        println!("  {}: {} bytes, mtime {} (Unix seconds)", file.file, file.bytes, file.mtime_secs);
                    }
                    let destination = plan.move_to.as_ref().map_or_else(String::new, |path| {
                        let path = path.display().to_string();
                        let quoted = if cfg!(windows) { path.replace('\'', "''") } else { path.replace('\'', "'\\''") };
                        format!(" --move-to '{quoted}'")
                    });
                    println!("zt artifact prune --apply --confirm {token} --older-than {}s{destination}", options.older_than.as_secs());
                }
            }
            Self::Applied { pruned_count, pruned_bytes, corrupt, moved_to, .. } => {
                if let Some(destination) = moved_to {
                    println!("pruned {pruned_count} artifacts ({pruned_bytes} bytes) into {}", destination.display());
                } else {
                    println!("pruned {pruned_count} artifacts ({pruned_bytes} bytes)");
                }
                if corrupt.count > 0 {
                    println!("corrupt: {} files, {} bytes", corrupt.count, corrupt.bytes);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifact::tests::{PNG, SECOND_PNG};
    use crate::{Access, Workspace};

    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;

    fn store(root: &Path, bytes: &[u8]) -> Result<String> {
        Ok(artifact::store_validated(root, bytes, &artifact::local_source(), MAX_UPLOAD_BYTES)?.sha256)
    }

    fn args(flags: &[&str]) -> Vec<String> {
        flags.iter().map(|flag| (*flag).to_string()).collect()
    }

    fn prune_args(flags: &[&str]) -> Result<PruneOptions> {
        PruneOptions::parse(&args(flags))
    }

    fn token(report: PruneReport) -> String {
        match report {
            PruneReport::Plan { applied: false, confirm: Some(token), .. } => token,
            _ => panic!("expected a confirmation plan"),
        }
    }

    fn set_modified(path: &Path, when: SystemTime) -> Result<()> {
        fs::OpenOptions::new().write(true).open(path)?.set_modified(when)?;
        Ok(())
    }

    #[test]
    fn add_reads_a_file_encodes_the_caption_and_reports_deduplication_in_json() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let path = root.join("input image.png");
        fs::write(&path, PNG)?;
        for flags in [
            args(&["--caption", "A [detail] & notes", path.to_str().unwrap(), "--json"]),
            args(&["--json", path.to_str().unwrap(), "--caption", "A [detail] & notes"]),
        ] {
            assert_eq!(parse_add(&flags)?, (path.to_str().unwrap(), Some("A [detail] & notes"), true));
        }
        let first = add_file(root, &path, Some("A [detail] & notes"))?;
        let second = add(root, PNG, None)?;
        let digest = artifact::sha256_hex(PNG);
        assert_eq!(first.to_json(), json!({
            "sha256": digest, "address": format!("artifact:{digest}"),
            "media_type": "image/png", "bytes": PNG.len(), "width": 1, "height": 1,
            "deduplicated": false, "markdown": format!("![A &#91;detail&#93; &amp; notes](artifact:{digest})")
        }));
        assert_eq!(second.to_json()["deduplicated"], true);
        assert_eq!(second.markdown, format!("![](artifact:{digest})"));
        assert_eq!(artifact::source(root, &digest), Some(artifact::local_source()));
        assert!(add_file(root, root, None).is_err());
        let oversized = io::repeat(0).take(MAX_UPLOAD_BYTES as u64 + 32);
        let error = add(root, oversized, None).err().unwrap();
        assert!(error.to_string().contains(&format!("image has {} bytes", MAX_UPLOAD_BYTES + 1)));
        Ok(())
    }

    #[test]
    fn info_counts_live_card_occurrences_across_workspaces_for_each_status() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        crate::initialize_database(root)?;
        let digest = store(root, PNG)?;
        let (human, _) = crate::ops::create_topic(
            root, Access::Owner, Workspace::Human,
            &format!("# Human topic\n\n![one](artifact:{digest}) and ![two][figure].\n\n[figure]: artifact:{digest}"),
        )?;
        let (agent, _) = crate::ops::create_topic(
            root, Access::Owner, Workspace::Agent,
            &format!("# Agent topic\n\n<div>Chart</div>\n![third](artifact:{digest})\n\n[ordinary link](artifact:{digest})"),
        )?;
        let report = info(root, &format!("artifact:{digest}"))?;
        assert_eq!(report.status, "present");
        assert_eq!(report.total_occurrences, 3);
        assert_eq!(report.media_type, Some("image/png"));
        assert_eq!(report.bytes, Some(PNG.len() as u64));
        assert_eq!((report.width, report.height), (Some(1), Some(1)));
        for (at, count) in [(human, 2), (agent, 1)] {
            let card = report.cards.iter().find(|card| card.address == at).unwrap();
            assert_eq!(card.occurrences, count);
            assert!(card.card_id.is_some());
        }
        let path = artifact::path(root, &digest).unwrap();
        fs::write(&path, b"damaged")?;
        let corrupt = info(root, &digest)?;
        assert_eq!(corrupt.status, "corrupt");
        assert_eq!(corrupt.total_occurrences, 3);
        fs::remove_file(path)?;
        let missing = info(root, &digest)?;
        assert_eq!(missing.status, "missing");
        assert_eq!(missing.bytes, None);
        assert_eq!(missing.total_occurrences, 3);
        assert!(info(root, "not-a-digest").is_err());
        Ok(())
    }

    #[test]
    fn info_falls_back_to_the_card_address_on_legacy_archives() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let db = rusqlite::Connection::open(crate::db_path(root))?;
        db.execute_batch(
            "CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE cards(row_id INTEGER PRIMARY KEY, location TEXT, citation_key TEXT, text TEXT NOT NULL);",
        )?;
        let digest = "a".repeat(64);
        db.execute("INSERT INTO cards VALUES (1, NULL, 'Example2026', ?1)", [format!("![a](artifact:{digest})")])?;
        let card = info(root, &digest)?.cards.pop().unwrap();
        assert!(card.card_id.is_none());
        assert_eq!(card.address, "Example2026");
        assert_eq!(card.occurrences, 1);
        Ok(())
    }

    #[test]
    fn prune_dry_run_reports_grace_references_and_corruption_without_changing_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        crate::initialize_database(root)?;
        let eligible = store(root, PNG)?;
        let recent = store(root, SECOND_PNG)?;
        let referenced = store(root, SVG)?;
        let folder = artifact::folder(root);
        let corrupt = folder.join(format!("{}.png", "f".repeat(64)));
        let stray = folder.join("notes.txt");
        fs::write(&corrupt, b"broken")?;
        fs::write(&stray, b"keep")?;
        let old = UNIX_EPOCH + Duration::from_secs(86_400);
        set_modified(&artifact::path(root, &eligible).unwrap(), old)?;
        set_modified(&artifact::path(root, &referenced).unwrap(), old)?;
        crate::ops::create_topic(
            root, Access::Owner, Workspace::Agent, &format!("# Referenced\n\n<div>Chart</div>\n![a](artifact:{referenced})"),
        )?;
        let lock = root.join("zt.artifacts.lock");
        fs::remove_file(&lock)?;
        let options = prune_args(&["--older-than", "30m", "--json"])?;
        let report = prune(root, &options)?.to_json();
        assert_eq!(report["applied"], false);
        assert_eq!(report["eligible"], json!({ "count": 1, "bytes": PNG.len() }));
        assert_eq!(report["within_grace"], json!({ "count": 1, "bytes": SECOND_PNG.len() }));
        assert_eq!(report["referenced"], json!({ "count": 1, "bytes": SVG.len() }));
        assert_eq!(report["corrupt"], json!({ "count": 1, "bytes": 6 }));
        assert_eq!(report["candidates"][0]["sha256"], eligible);
        assert_eq!(report["candidates"][0]["mtime_secs"], 86_400);
        assert_eq!(report["candidates"][0]["sidecar_present"], true);
        assert!(!lock.exists());
        assert_eq!(artifact::verify(root, &recent), ArtifactStatus::Present);
        let mut options = prune_args(&["--apply", "--older-than", "30m"])?;
        options.confirm = Some(token(prune(root, &options)?));
        let PruneReport::Applied { pruned_count: 1, .. } = prune(root, &options)? else {
            panic!("confirmation should prune exactly the old unreferenced image");
        };
        assert_eq!(artifact::verify(root, &eligible), ArtifactStatus::Missing);
        assert!(!folder.join(format!("{eligible}.json")).exists());
        assert_eq!(artifact::verify(root, &referenced), ArtifactStatus::Present);
        assert_eq!(artifact::verify(root, &recent), ArtifactStatus::Present);
        assert_eq!(fs::read(corrupt)?.as_slice(), b"broken");
        assert_eq!(fs::read(stray)?.as_slice(), b"keep");
        Ok(())
    }

    #[test]
    fn prune_reports_corrupt_sidecars_for_artifacts_referenced_by_footnotes() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        crate::initialize_database(root)?;
        let referenced = store(root, PNG)?;
        let eligible = store(root, SECOND_PNG)?;
        let blob = artifact::path(root, &referenced).unwrap();
        let sidecar = artifact::folder(root).join(format!("{referenced}.json"));
        let (address, _) = crate::ops::create_topic(
            root, Access::Owner, Workspace::Agent,
            &format!("# Referenced\n\nResult[^1]\n\n[^1]: ![plot](artifact:{referenced})"),
        )?;
        fs::write(&sidecar, b"{")?;

        let info = info(root, &referenced)?;
        assert_eq!(info.status, "present");
        assert_eq!(info.total_occurrences, 1);
        assert_eq!(info.cards[0].address, address);
        let mut options = prune_args(&["--apply", "--older-than", "0s"])?;
        let preview = prune(root, &options)?.to_json();
        let totals = json!({ "count": 1, "bytes": PNG.len() });
        assert_eq!(preview["referenced"], totals);
        assert_eq!(preview["corrupt"], totals);
        assert_eq!(preview["eligible"]["count"], 1);
        assert_eq!(preview["candidates"][0]["sha256"], eligible);

        options.confirm = Some(preview["confirm"].as_str().unwrap().to_owned());
        let applied = prune(root, &options)?.to_json();
        assert_eq!(applied["corrupt"], totals);
        assert_eq!(applied["digests"], json!([eligible]));
        assert_eq!(fs::read(blob)?.as_slice(), PNG);
        assert_eq!(fs::read(sidecar)?.as_slice(), b"{");
        Ok(())
    }

    #[test]
    fn prune_reports_and_preserves_invalid_sidecars_when_deleting_or_moving() -> Result<()> {
        for move_artifacts in [false, true] {
            let temp = tempfile::tempdir()?;
            let root = temp.path();
            crate::initialize_database(root)?;
            let folder = artifact::folder(root);
            let mut protected = Vec::new();
            for (index, bytes) in [PNG, SECOND_PNG, SVG].into_iter().enumerate() {
                let digest = store(root, bytes)?;
                let blob = artifact::path(root, &digest).unwrap();
                let sidecar = folder.join(format!("{digest}.json"));
                let raw = match index {
                    0 => b"{".to_vec(),
                    1 => b"17".to_vec(),
                    _ => serde_json::to_vec(&json!({
                        "sha256": digest, "file": blob.file_name().unwrap().to_str().unwrap(), "bytes": bytes.len(),
                    }))?,
                };
                fs::write(&sidecar, &raw)?;
                protected.push((blob, bytes, sidecar, raw));
            }
            let eligible = store(root, br#"<svg width="2" height="2"/>"#)?;
            let destination = root.join("moved");
            let mut options = prune_args(&["--apply", "--older-than", "0s"])?;
            if move_artifacts {
                options.move_to = Some(destination.clone());
            }
            let preview = prune(root, &options)?.to_json();
            assert_eq!(preview["corrupt"]["count"], 3);
            assert_eq!(preview["eligible"]["count"], 1);
            options.confirm = Some(preview["confirm"].as_str().unwrap().to_owned());
            let applied = prune(root, &options)?.to_json();
            assert_eq!(applied["corrupt"]["count"], 3);
            assert_eq!(applied["digests"], json!([eligible]));
            assert_eq!(artifact::verify(root, &eligible), ArtifactStatus::Missing);
            for (blob, bytes, sidecar, raw) in protected {
                assert_eq!(fs::read(&blob)?, bytes);
                assert_eq!(fs::read(&sidecar)?, raw);
                assert!(!destination.join(blob.file_name().unwrap()).exists());
                assert!(!destination.join(sidecar.file_name().unwrap()).exists());
            }
        }
        Ok(())
    }

    #[test]
    fn prune_rejects_a_stale_plan_after_a_timestamp_change_or_new_card_reference() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        crate::initialize_database(root)?;
        let digest = store(root, PNG)?;
        let path = artifact::path(root, &digest).unwrap();
        let old = UNIX_EPOCH + Duration::from_secs(86_400);
        set_modified(&path, old)?;
        let mut options = prune_args(&["--older-than", "0s", "--apply"])?;
        options.confirm = Some(token(prune(root, &options)?));
        assert!(path.is_file(), "planning keeps the blob");
        set_modified(&path, old + Duration::from_millis(500))?;
        assert!(prune(root, &options).err().unwrap().to_string().contains("plan changed"));
        assert!(path.is_file());

        options.confirm = None;
        options.confirm = Some(token(prune(root, &options)?));
        crate::ops::create_topic(
            root, Access::Owner, Workspace::Human, &format!("# New reference\n\n![a](artifact:{digest})"),
        )?;
        assert!(prune(root, &options).err().unwrap().to_string().contains("plan changed"));
        assert!(path.is_file());
        options.confirm = None;
        assert!(matches!(prune(root, &options)?, PruneReport::Applied { pruned_count: 0, .. }));
        Ok(())
    }

    #[test]
    fn prune_moves_verified_copies_and_keeps_the_source_on_destination_conflict() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        crate::initialize_database(root)?;
        let digest = store(root, PNG)?;
        let path = artifact::path(root, &digest).unwrap();
        let sidecar = artifact::folder(root).join(format!("{digest}.json"));
        let destination = root.join("moved images");
        let mut options = prune_args(&["--apply", "--older-than", "0s", "--move-to", destination.to_str().unwrap()])?;
        let confirm = token(prune(root, &options)?);
        assert!(!destination.exists());
        options.confirm = Some(confirm);
        fs::create_dir(&destination)?;
        let target = destination.join(format!("{digest}.png"));
        fs::write(&target, vec![0; PNG.len()])?;
        assert!(prune(root, &options).is_err());
        assert_eq!(fs::read(&path)?, PNG);
        assert!(sidecar.is_file());
        fs::remove_file(&target)?;
        let expected_sidecar = fs::read(&sidecar)?;
        let report = prune(root, &options)?.to_json();
        assert_eq!(report["digests"], json!([digest]));
        assert_eq!(report["pruned_count"], 1);
        assert_eq!(report["pruned_bytes"], PNG.len());
        assert_eq!(artifact::sha256_hex(&fs::read(target)?), digest);
        assert_eq!(fs::read(destination.join(format!("{digest}.json")))?, expected_sidecar);
        assert!(!path.exists() && !sidecar.exists());
        Ok(())
    }

    #[test]
    fn duration_accepts_the_four_units_and_rejects_invalid_or_overflowing_input() -> Result<()> {
        for (input, seconds) in [("0s", 0), ("30m", 1_800), ("24h", 86_400), ("7d", 604_800)] {
            assert_eq!(duration(input)?, Duration::from_secs(seconds));
        }
        for input in ["", "-1s", "+7d", "1w", "1.5h", "7日", "18446744073709551615d"] {
            assert!(duration(input).is_err(), "{input}");
        }
        assert_eq!(prune_args(&[])?.older_than, Duration::from_secs(604_800));
        assert!(prune_args(&["--confirm", "token"]).is_err());
        Ok(())
    }
}
