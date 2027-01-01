//! Files and output, as the PowerShell scripts wrote them: UTF-8 without a
//! BOM, CRLF line ends on the console on Windows, and compact JSON.

use anyhow::{Context, Result};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::path::Path;

/// Default bounded byte limit per stream (`stdout` / `stderr`) captured in `zt-digest batch`.
pub const DEFAULT_CAPTURE_CAP: usize = 2 * 1024 * 1024;

/// Splits `-Name:value` or `-Name=value` at whichever delimiter (`:` or `=`) appears first,
/// so Windows drive colons inside `-Flag=C:\path` never split at `C:`.
pub(crate) fn split_flag_arg(arg: &str) -> Option<(&str, &str)> {
    let idx = match (arg.find(':'), arg.find('=')) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    Some((&arg[..idx], &arg[idx + 1..]))
}

#[derive(Default, Debug, Clone)]
pub struct CapturedOutput {
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub last_json: Option<Value>,
}

struct CaptureState {
    out: CapturedOutput,
    cap_bytes: usize,
}

thread_local! {
    static CAPTURE: RefCell<Option<CaptureState>> = const { RefCell::new(None) };
}

fn push_bounded(buf: &mut String, truncated: &mut bool, cap: usize, chunk: &str) {
    if *truncated || cap == 0 {
        if cap == 0 && !chunk.is_empty() {
            *truncated = true;
        }
        return;
    }
    let avail = cap.saturating_sub(buf.len());
    if chunk.len() <= avail {
        buf.push_str(chunk);
        return;
    }
    let mut end = avail;
    while end > 0 && !chunk.is_char_boundary(end) {
        end -= 1;
    }
    buf.push_str(&chunk[..end]);
    *truncated = true;
}

/// Captures `util::print_line`, `util::print_lines`, and `util::emit_err` on the current thread
/// until `finish()` or `Drop`, preserving the last printed JSON object/array even on truncation.
pub struct CaptureGuard {
    finished: bool,
}

impl CaptureGuard {
    pub fn finish(mut self) -> CapturedOutput {
        self.finished = true;
        CAPTURE
            .with(|cell| cell.borrow_mut().take())
            .map(|state| state.out)
            .unwrap_or_default()
    }
}

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        if !self.finished {
            CAPTURE.with(|cell| {
                let _ = cell.borrow_mut().take();
            });
        }
    }
}

pub fn begin_capture(cap_bytes: usize) -> CaptureGuard {
    CAPTURE.with(|cell| {
        *cell.borrow_mut() = Some(CaptureState {
            out: CapturedOutput::default(),
            cap_bytes,
        });
    });
    CaptureGuard { finished: false }
}

/// Emits a diagnostic line to captured `stderr` when running inside `zt-digest batch`, or process `stderr`.
pub fn emit_err(line: &str) {
    let handled = CAPTURE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return false;
        };
        push_bounded(
            &mut state.out.stderr,
            &mut state.out.stderr_truncated,
            state.cap_bytes,
            line,
        );
        push_bounded(
            &mut state.out.stderr,
            &mut state.out.stderr_truncated,
            state.cap_bytes,
            "\n",
        );
        true
    });
    if !handled {
        eprintln!("{line}");
    }
}

/// A JSON file (a BOM is ignored).
pub fn read_json(path: impl AsRef<Path>) -> Result<Value> {
    let path = path.as_ref();
    let raw = read_text(path)?;
    serde_json::from_str(&raw).with_context(|| format!("{} is not JSON", path.display()))
}

/// A UTF-8 text file without its BOM.
pub fn read_text(path: impl AsRef<Path>) -> Result<String> {
    let path = path.as_ref();
    let raw = std::fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    Ok(raw.strip_prefix('\u{FEFF}').map(str::to_string).unwrap_or(raw))
}

/// Writes UTF-8 without a BOM, making the parent folder first.
pub fn write_text(path: impl AsRef<Path>, text: &str) -> Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).with_context(|| format!("failed to make {}", parent.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("failed to write {}", path.display()))
}

/// Replace a file atomically, allowing a short Windows sharing or access denial to clear.
pub fn replace_file_retry(src: &Path, dst: &Path) -> Result<()> {
    let mut result = std::fs::rename(src, dst);
    for delay_ms in [10, 20, 40, 80, 160] {
        let Err(error) = &result else { break };
        let transient = cfg!(windows)
            && (error.kind() == std::io::ErrorKind::PermissionDenied
                || matches!(error.raw_os_error(), Some(5 | 32)));
        if !transient {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        result = std::fs::rename(src, dst);
    }
    result.with_context(|| format!("replace {} with {}", dst.display(), src.display()))
}

/// Complete UTF-8 evidence publication, preserving the old file on a refused replacement.
pub(crate) fn write_atomic(path: impl AsRef<Path>, text: &str) -> Result<()> {
    let path = path.as_ref();
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    // Create a regular file so the Windows temporary attribute cannot follow the rename.
    let mut temporary = tempfile::Builder::new().make_in(parent, |path| {
        let mut options = std::fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.create_new(true).write(true).open(path)
    })
        .with_context(|| format!("create temporary artifact for {}", path.display()))?;
    temporary.write_all(text.as_bytes())?;
    temporary.as_file().sync_all()?;
    let temporary = temporary.into_temp_path();
    replace_file_retry(&temporary, path)
}

/// Appends UTF-8 text (the file is made when missing).
pub fn append_text(path: impl AsRef<Path>, text: &str) -> Result<()> {
    let path = path.as_ref();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("failed to open {}", path.display()))?;
    file.write_all(text.as_bytes())?;
    Ok(())
}

/// Compact JSON, as `ConvertTo-Json -Compress` writes it.
pub fn compact(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Prints lines in UTF-8 whatever the console code page, with the line ends
/// PowerShell writes (CRLF on Windows).
pub fn print_lines(lines: &[String]) -> Result<()> {
    let captured = CAPTURE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return false;
        };
        let mut any_json = false;
        for line in lines {
            let trimmed = line.trim();
            if (trimmed.starts_with('{') || trimmed.starts_with('['))
                && let Ok(val) = serde_json::from_str::<Value>(trimmed)
                && (val.is_object() || val.is_array())
            {
                state.out.last_json = Some(val);
                any_json = true;
            }
            push_bounded(
                &mut state.out.stdout,
                &mut state.out.stdout_truncated,
                state.cap_bytes,
                line,
            );
            push_bounded(
                &mut state.out.stdout,
                &mut state.out.stdout_truncated,
                state.cap_bytes,
                "\n",
            );
        }
        if !any_json && lines.len() > 1 {
            let joined = lines.join("\n");
            let trimmed = joined.trim();
            if (trimmed.starts_with('{') || trimmed.starts_with('['))
                && let Ok(val) = serde_json::from_str::<Value>(trimmed)
                && (val.is_object() || val.is_array())
            {
                state.out.last_json = Some(val);
            }
        }
        true
    });
    if captured {
        return Ok(());
    }
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    let mut text = String::new();
    for line in lines {
        text.push_str(line);
        text.push_str(newline);
    }
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

pub fn print_line(line: &str) -> Result<()> {
    print_lines(&[line.to_string()])
}

/// The edit patience a write-capable step gives its child `zt mcp` (R269).
///
/// A digest apply waits on the archive edit lock while its own checker and receipt
/// replay run, so it needs far more patience than an ordinary agent write. Ordinary
/// reads and prechecks keep the short default: a busy archive fails fast there.
pub const WRITE_EDIT_PATIENCE_SECONDS: u64 = 180;

/// Whether this tool invocation can write Cards and so needs the long edit patience.
///
/// The test is the step or switch that performs the write, never the tool name alone:
/// every compiler tool also has read-only plan, check and report steps. The helper
/// (`call`) always writes; `organize-apply` and `figures` write; `prepare` writes only
/// with `-Apply`; a compiler step writes with `-Apply` or in one of the listed write
/// steps, and `group-finish`/`link-finish` apply their checked draft.
pub fn writes_cards(tool: &str, argv: &[String]) -> bool {
    let mut step = String::new();
    let mut apply = false;
    let mut plan_only = false;
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    let parse_bool = |val: &str| {
        let v = val.trim().trim_start_matches('$');
        !v.eq_ignore_ascii_case("false") && v != "0"
    };
    while i < argv.len() {
        let a = &argv[i];
        if let Some(rest) = a.strip_prefix('-') {
            if let Some((name, val)) = split_flag_arg(rest) {
                if name.eq_ignore_ascii_case("Step") {
                    step = val.to_ascii_lowercase();
                } else if name.eq_ignore_ascii_case("Apply") {
                    apply = parse_bool(val);
                } else if name.eq_ignore_ascii_case("PlanOnly") {
                    plan_only = parse_bool(val);
                }
            } else if rest.eq_ignore_ascii_case("Step") {
                if let Some(val) = argv.get(i + 1) {
                    step = val.to_ascii_lowercase();
                    i += 1;
                }
            } else if rest.eq_ignore_ascii_case("Apply") {
                apply = true;
            } else if rest.eq_ignore_ascii_case("PlanOnly") {
                plan_only = true;
            } else if matches!(
                rest.to_ascii_lowercase().as_str(),
                "staging" | "work" | "out" | "citationkey" | "occurrences" | "cards" | "round"
                    | "token" | "model" | "models" | "file" | "job" | "source"
            ) {
                i += 1;
            }
        } else {
            positional.push(a.as_str());
        }
        i += 1;
    }
    if step.is_empty() && let Some(&first_pos) = positional.first() {
        step = first_pos.to_ascii_lowercase();
    }
    if matches!(
        tool.to_ascii_lowercase().as_str(),
        "call" | "open-call" | "organize-apply" | "figures" | "group-finish" | "link-finish" | "term-sync" | "evidence-link"
    ) {
        return true;
    }
    if tool.eq_ignore_ascii_case("term-link") && step == "relink" {
        return !plan_only;
    }
    if tool.eq_ignore_ascii_case("model-explain") {
        return matches!(step.as_str(), "apply" | "finish");
    }
    if tool.eq_ignore_ascii_case("model-map") {
        return step == "allocate" && apply;
    }
    if tool.eq_ignore_ascii_case("skeleton") && step == "apply" && !apply {
        // `skeleton -Step apply` without -Apply is the read-only draft precheck.
        return false;
    }
    if tool.eq_ignore_ascii_case("model") && matches!(step.as_str(), "fill" | "close" | "report") {
        // `fill` writes model parts, `close` runs `refresh_shared()`, and `report` runs `complete_structures()`.
        return true;
    }
    apply
        || matches!(
            step.as_str(),
            "apply"
                | "explain-apply"
                | "notation-apply"
                | "boundary-apply"
                | "proof-apply"
                | "theory-apply"
                | "resume"
                | "split"
        )
}

/// The waits (seconds) before each rerun of a read-only step whose read set saw the archive
/// revision change. The revision is global: a write to any tree (another digest on the same box,
/// a hand edit) changes it under a whole-book read (live run hansen2021demand 2026-10-29: the
/// the Organize survey and the Term-link plan all refused while a second digest
/// wrote). The design rule is to retry the read set, then report the changing view.
pub const CHANGING_VIEW_WAITS: [u64; 5] = [5, 10, 20, 40, 60];

/// Declared positional parameter order for EVERY tool that accepts PowerShell-style positional
/// arguments (`bind_positional`). Used once before boxpin discovery, retry eligibility, and write
/// classification so all three agree 100% with each command's actual dispatch schema (H2, M1/L1).
pub fn positional_params(tool: &str) -> Option<&'static [&'static str]> {
    match tool.to_ascii_lowercase().as_str() {
        "audit" => Some(&[
            "CitationKey", "Out", "MaxSentences", "MaxChars", "MaxSteps", "Throttle", "Chunk",
            "Sample", "OrphanTargets", "SampleSeed", "Baseline", "ConceptReport", "Decisions",
            "RunReport", "TaskSheet",
        ]),
        "bridge" => Some(&[
            "Step", "Staging", "CitationKey", "Work", "Profile", "MaxSources", "Candidates",
            "Books", "Job", "ReportId", "Accept", "AcceptEarlier", "Report", "At",
        ]),
        "card" => Some(&[
            "Step", "Work", "Book", "Staging", "Groups", "PerJob", "Sample", "Seed", "Rules",
            "MaxCards", "Notes", "MaxJobs", "Job", "File", "Cards",
        ]),
        "cited" => Some(&["Step", "Staging", "Heading", "Source", "Draft", "Token"]),
        "cited-cards" => Some(&["Step", "Staging", "PerJob", "Tokens", "Draft", "Token"]),
        "concepts" => Some(&["Step", "Staging", "Work", "File", "MaxTopics", "MaxRestatements"]),
        "coverage" => Some(&["Out", "Group", "Draft"]),
        "event" => Some(&["Step", "Staging", "Work", "Job", "GroupsPerJob"]),
        "figures" => Some(&[
            "CitationKey", "FileId", "Staging", "Source", "MinFigureBytes", "Report", "Batch",
            "FiguresFile", "Step", "Job",
        ]),
        "finalize" => Some(&[
            "Step", "Out", "Report", "FixWork", "Layer", "Changes", "Coverage", "Scope",
            "Decisions", "Applied", "Skeleton",
        ]),
        "finding" => Some(&["Step", "Staging", "Work", "Job", "GroupsPerJob", "MaxCandidates"]),
        "hub" => Some(&["Step", "Work", "File", "Limits", "Trees", "PerJob"]),
        "join" => Some(&["Step", "Work", "File", "Similar", "MaxPairs", "MaxOperations"]),
        "math" => Some(&[
            "Step", "Staging", "Out", "UnitsPerJob", "Supply", "MainResults", "CoreBudget",
            "MaxSymbols", "Job", "IndexChars",
        ]),
        "model-explain" => Some(&["Step", "Model", "Work"]),
        "model-map" => Some(&["Step", "Staging", "Map", "Out"]),
        "organize-apply" => Some(&["Work"]),
        "organize-survey" => Some(&["Staging", "Work", "Notes", "Similar", "CrossLinks", "Small", "Topics"]),
        "pilot" => Some(&["Step", "Staging", "Work", "File", "Project", "RunReport", "Audit", "Cards", "Sample"]),
        "prepare" => Some(&[
            "Source", "Out", "CitationKey", "BibTeX", "BookTitle", "StartHeading", "EndHeading",
            "SkipHeadings", "MaxChars", "MaxUnits", "GroupBy", "MinUnitChars", "FileId",
            "MinFigureBytes", "MaxEventCandidates", "NoteMaxChars", "Instructions", "Variant",
            "RunOptions", "Book", "MaxAttempts", "DshRunCap", "Extend",
        ]),
        "prepare-link" => Some(&["Staging", "TitleChars"]),
        "publish" => Some(&["Step", "Work", "Register", "Hub", "File"]),
        "register" => Some(&["Step", "Work", "Review", "Readings"]),
        "resolve" => Some(&["Step", "Work", "File"]),
        "restate" => Some(&[
            "Step", "Staging", "Work", "Cards", "File", "OperationPrefix", "Merges", "MaxCandidates",
        ]),
        "skeleton" => Some(&["Step", "Staging", "Work", "Audit", "Thesis", "Decisions"]),
        "snapshot-topics" => Some(&["Out", "TitleChars"]),
        "terms" => Some(&[
            "Step", "Staging", "MaxTerms", "MaxCandidates", "ExploreChars", "OperationPrefix", "Token",
        ]),
        "term-cards" => Some(&[
            "Step", "Staging", "PerJob", "MathPerJob", "MaxStepsPerCard", "MaxProse", "Jobs",
            "Token", "Tokens",
        ]),
        "term-link" => Some(&[
            "Step", "Staging", "CitationKey", "Occurrences", "Cards", "Round", "Token",
        ]),
        "term-pilot" => Some(&[
            "Step", "Staging", "Work", "Book", "Copy", "File", "RunReport", "SecondPlan",
            "ClaudeUsage", "Project", "Decision",
        ]),
        "topic-home" => Some(&[
            "Step", "Work", "Report", "File", "OperationPrefix", "MaxItems", "MaxCarriers",
        ]),
        _ => None,
    }
}

/// Binds positional arguments according to `tool`'s schema when known, returning the bound argv
/// (or a clone of `argv` unchanged if the tool has no positional schema or has extra tokens that
/// the tool's own parser should report).
pub fn bind_tool_args(tool: &str, argv: &[String]) -> Vec<String> {
    if let Some(params) = positional_params(tool)
        && let Ok(bound) = bind_positional(argv, params)
    {
        return bound;
    }
    argv.to_vec()
}

/// Extracts the effective `-Step` value using the same `:`/`=`, positional, and last-wins rules
/// as `Args::parse` (M1/L1).
fn effective_step(tool: &str, argv: &[String]) -> String {
    let bound = bind_tool_args(tool, argv);
    let mut step = String::new();
    let mut i = 0;
    while i < bound.len() {
        let a = &bound[i];
        if let Some(rest) = a.strip_prefix('-')
            && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        {
            if let Some((name, val)) = split_flag_arg(rest) {
                if name.eq_ignore_ascii_case("Step") {
                    step = val.to_ascii_lowercase();
                }
            } else if rest.eq_ignore_ascii_case("Step") {
                if let Some(val) = bound.get(i + 1) {
                    step = val.to_ascii_lowercase();
                    i += 1;
                }
            } else if matches!(
                rest.to_ascii_lowercase().as_str(),
                "staging" | "work" | "out" | "citationkey" | "occurrences" | "cards" | "round"
                    | "token" | "model" | "models" | "file" | "job" | "source" | "book" | "groups"
                    | "perjob" | "sample" | "seed" | "rules" | "maxcards" | "notes" | "maxjobs"
            ) {
                i += 1;
            }
        }
        i += 1;
    }
    step
}

/// The steps that only read the archive and then write their own staging file, so a rerun repeats
/// the whole read set and nothing else (no ledger claim, no Card write).
pub fn rereads_on_changing_view(tool: &str, argv: &[String]) -> bool {
    let step = effective_step(tool, argv);
    match tool.to_ascii_lowercase().as_str() {
        // `prepare-link` reads the archive and writes only its staging plan files.
        "audit" | "organize-survey" | "prepare-link" => true,
        // `card -Step check` and `-Step report` read every Card of the cycle and write only their own files.
        "card" => matches!(step.as_str(), "plan" | "check" | "report"),
        "term-link" => step == "plan",
        _ => false,
    }
}

/// A refusal of a read set whose archive revision changed while it was read.
pub fn is_changing_view(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    text.contains("changing view")
        || text.contains("changing read view")
        || text.contains("the archive changed while")
}

thread_local! {
    static RETRY_WAITS: Cell<Option<&'static [u64]>> = const { Cell::new(None) };
}

/// Shares one changing-view wait schedule across all reads in a dispatch on this thread.
pub(crate) struct RetryBudget(());

impl RetryBudget {
    pub(crate) fn with<T>(waits: &'static [u64], run: impl FnOnce() -> T) -> T {
        let _guard = RETRY_WAITS.with(|remaining| {
            if remaining.get().is_some() {
                return None;
            }
            remaining.set(Some(waits));
            Some(Self(()))
        });
        run()
    }
}

impl Drop for RetryBudget {
    fn drop(&mut self) {
        RETRY_WAITS.with(|remaining| remaining.set(None));
    }
}

/// Runs `step` again after a changing view, using the active budget or the local `waits`.
/// A step that writes Cards is never rerun: only a read-only step's whole read set is repeated.
pub fn retry_changing_view<T>(
    read_only: bool,
    waits: &[u64],
    mut sleep: impl FnMut(u64),
    mut step: impl FnMut() -> Result<T>,
) -> Result<T> {
    let mut tries = waits.iter().copied();
    loop {
        match step() {
            Err(error) if read_only && is_changing_view(&error) => {
                let wait = RETRY_WAITS.with(|remaining| match remaining.get() {
                    Some(waits) => waits.split_first().map(|(&wait, rest)| {
                        remaining.set(Some(rest));
                        wait
                    }),
                    None => tries.next(),
                });
                let Some(wait) = wait else { return Err(error) };
                emit_err(&format!("changing view; reading again in {wait} s: {error:#}"));
                sleep(wait);
            }
            other => return other,
        }
    }
}

/// The last line of a compiler step: the step's result as compact JSON.
#[allow(dead_code)]
pub fn print_last(value: &Value) -> Result<()> {
    print_line(&compact(value))
}

/// PowerShell's positional binding: a value that follows no parameter name goes to the next
/// parameter of `params` (in declaration order) that was not named. Returns the arguments with
/// each such value named, for `Args::parse`; a value left over is an error, as in PowerShell.
pub fn bind_positional(argv: &[String], params: &[&str]) -> Result<Vec<String>> {
    let is_name = |a: &str| a.len() > 1 && a.starts_with('-') && a[1..].chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    let mut named: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        if is_name(arg) {
            let (name, inline) = match split_flag_arg(&arg[1..]) {
                Some((name, _)) => (name.to_ascii_lowercase(), true),
                None => (arg[1..].to_ascii_lowercase(), false),
            };
            out.push(arg.clone());
            if params.iter().any(|p| p.eq_ignore_ascii_case(&name)) && !inline && i + 1 < argv.len() {
                out.push(argv[i + 1].clone());
                i += 1;
            }
            named.push(name);
        } else {
            positional.push(arg.clone());
        }
        i += 1;
    }
    let mut free = params.iter().filter(|p| !named.contains(&p.to_ascii_lowercase()));
    for value in positional {
        match free.next() {
            Some(p) => {
                out.push(format!("-{p}"));
                out.push(value);
            }
            None => anyhow::bail!("a positional parameter cannot be found that accepts argument '{value}'"),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_write_step_gets_long_edit_patience_and_a_read_step_keeps_the_short_bound() {
        // The helper and the two apply-only tools always write.
        assert!(writes_cards("call", &argv(&["-", "-Allow", "a.txt"])));
        assert!(writes_cards("organize-apply", &argv(&["-Work", "D:\\w"])));
        assert!(writes_cards("figures", &argv(&["-CitationKey", "K"])));
        assert!(writes_cards("group-finish", &argv(&["-Out", "D:\\o", "-Group", "1"])));
        // A compiler step writes only in an apply step or with -Apply.
        assert!(writes_cards("card", &argv(&["-Step", "apply", "-Work", "D:\\w"])));
        assert!(!writes_cards("card", &argv(&["-Step", "plan", "-Work", "D:\\w"])));
        assert!(!writes_cards("card", &argv(&["-Step", "precheck", "-Job", "j"])));
        assert!(writes_cards("prepare", &argv(&["-Source", "s.md", "-Out", "D:\\o", "-Apply"])));
        assert!(!writes_cards("prepare", &argv(&["-Source", "s.md", "-Out", "D:\\o"])));
        // The skeleton's read-only draft precheck names -Step apply without -Apply.
        assert!(!writes_cards("skeleton", &argv(&["-Step", "apply", "-Work", "D:\\w"])));
        assert!(writes_cards("skeleton", &argv(&["-Step", "apply", "-Work", "D:\\w", "-Apply"])));
        // Every write step of the model and math compilers.
        for step in ["apply", "explain-apply", "notation-apply", "boundary-apply", "proof-apply", "theory-apply", "resume", "split", "fill", "close", "report"] {
            assert!(writes_cards("model", &argv(&["-Step", step])), "{step}");
        }
        assert!(writes_cards("model", &argv(&["-Step:close"])));
        assert!(writes_cards("model", &argv(&["-Step=close"])));
        for step in ["brief", "plan", "plan-status", "validate", "review-audit", "explain-check", "explain-report"] {
            assert!(!writes_cards("model", &argv(&["-Step", step])), "{step}");
        }
        assert_eq!(WRITE_EDIT_PATIENCE_SECONDS, 180);

        // Post-digest Wave 1 tools: positional & named steps, plus -PlanOnly:$false.
        assert!(writes_cards("term-link", &argv(&["-Step", "relink", "-CitationKey", "K"])));
        assert!(writes_cards("term-link", &argv(&["relink", "-CitationKey", "K"])));
        assert!(!writes_cards("term-link", &argv(&["-Step", "relink", "-CitationKey", "K", "-PlanOnly"])));
        assert!(writes_cards("term-link", &argv(&["-Step", "relink", "-CitationKey", "K", "-PlanOnly:$false"])));
        assert!(!writes_cards("model-explain", &argv(&["-Step", "plan", "-Model", "K/1|a"])));
        assert!(!writes_cards("model-explain", &argv(&["plan", "-Model", "K/1|a"])));
        assert!(writes_cards("model-explain", &argv(&["-Step", "apply", "-Model", "K/1|a"])));
        assert!(writes_cards("model-explain", &argv(&["apply", "-Model", "K/1|a"])));
        assert!(writes_cards("model-explain", &argv(&["finish", "-Model", "K/1|a"])));
    }

    #[test]
    fn a_read_only_step_reads_again_after_a_changing_view() {
        // Live run hansen2021demand: a second digest wrote while the Term-link plan read the book.
        let mut calls = 0;
        let mut slept = Vec::new();
        let got = retry_changing_view(true, &[1, 2, 3], |s| slept.push(s), || {
            calls += 1;
            if calls < 3 {
                anyhow::bail!("incomplete Card read: changing view across archive revisions")
            }
            Ok(7)
        });
        assert_eq!(got.unwrap(), 7);
        assert_eq!(calls, 3);
        assert_eq!(slept, vec![1, 2]);
    }

    #[test]
    fn only_the_pure_read_steps_read_again() {
        assert!(rereads_on_changing_view("audit", &argv(&["-CitationKey", "K"])));
        assert!(rereads_on_changing_view("organize-survey", &argv(&["-Work", "D:\\w"])));
        assert!(rereads_on_changing_view("card", &argv(&["-Step", "plan", "-Work", "D:\\w"])));
        // haeckl2026dont (2026-11-11): the link check's whole-book card check met a second digest's writes.
        assert!(rereads_on_changing_view("card", &argv(&["-Step", "check", "-Work", "D:\\w", "-Compact"])));
        // liu2026managing (2026-11-11): the whole-book cycle's report met haeckl2026dont's writes.
        assert!(rereads_on_changing_view("card", &argv(&["-Step", "report", "-Work", "D:\\w"])));
        // liu2026managing (2026-11-11): the Link preparation read its gap scope while haeckl2026dont wrote.
        assert!(rereads_on_changing_view("prepare-link", &argv(&["-Staging", "D:\\s"])));
        assert!(rereads_on_changing_view("term-link", &argv(&["-Step", "plan", "-Staging", "D:\\s"])));
        assert!(!rereads_on_changing_view("term-link", &argv(&["-Step", "apply", "-Staging", "D:\\s"])));
        assert!(!rereads_on_changing_view("card", &argv(&["-Step", "apply", "-Work", "D:\\w"])));
        // A step that claims a ledger unit is never rerun.
        assert!(!rereads_on_changing_view("group-start", &argv(&["-Out", "D:\\o"])));
        assert!(!rereads_on_changing_view("ledger", &argv(&["claim"])));

        // M1/L1: `-Step=plan`, `-Step:plan`, positional `plan`, and last-wins repeated `-Step`
        // must match `Args::parse` dispatch exactly.
        assert!(rereads_on_changing_view("term-link", &argv(&["-Step=plan", "-Staging=D:\\s"])));
        assert!(rereads_on_changing_view("term-link", &argv(&["-Step:plan", "-Staging:D:\\s"])));
        assert!(rereads_on_changing_view("term-link", &argv(&["plan", "D:\\s"])));
        assert!(!rereads_on_changing_view("term-link", &argv(&["-Step", "plan", "-Step", "apply", "-Staging", "D:\\s"])));
        assert!(rereads_on_changing_view("term-link", &argv(&["-Step", "apply", "-Step=plan", "-Staging", "D:\\s"])));
        assert!(rereads_on_changing_view("card", &argv(&["check", "D:\\w"])));
        assert!(!rereads_on_changing_view("card", &argv(&["-Step", "plan", "-Step", "apply", "-Work", "D:\\w"])));
    }

    #[test]
    fn a_changing_view_that_never_settles_is_still_reported() {
        let mut calls = 0;
        let got: Result<()> = retry_changing_view(true, &[1, 1], |_| {}, || {
            calls += 1;
            anyhow::bail!("incomplete Card inputs: changing read view")
        });
        assert!(is_changing_view(&got.unwrap_err()));
        assert_eq!(calls, 3);
    }

    #[test]
    fn nested_retries_stop_when_the_shared_budget_runs_out() {
        let mut inner_waits = Vec::new();
        let mut outer_waits = Vec::new();
        let mut dispatches = 0;
        let mut reads = 0;
        let got: Result<()> = RetryBudget::with(&[1, 2, 3], || {
            retry_changing_view(true, &[10, 20, 30], |s| outer_waits.push(s), || {
                dispatches += 1;
                retry_changing_view(true, &[10, 20, 30], |s| inner_waits.push(s), || {
                    reads += 1;
                    anyhow::bail!("changing view")
                })
            })
        });
        assert!(is_changing_view(&got.unwrap_err()));
        assert_eq!(inner_waits, [1, 2, 3]);
        assert!(outer_waits.is_empty());
        assert_eq!((dispatches, reads), (1, 4));
    }

    #[test]
    fn retries_at_both_levels_spend_the_same_budget() {
        let mut inner_waits = Vec::new();
        let mut outer_waits = Vec::new();
        let got: Result<()> = RetryBudget::with(&[1, 2], || {
            retry_changing_view(true, &[], |s| outer_waits.push(s), || {
                let mut first = true;
                retry_changing_view(true, &[], |s| inner_waits.push(s), || {
                    if std::mem::take(&mut first) {
                        anyhow::bail!("changing view while reading")
                    }
                    Ok(())
                })?;
                anyhow::bail!("changing view across reads")
            })
        });
        assert_eq!(got.unwrap_err().to_string(), "changing view while reading");
        assert_eq!(inner_waits, [1]);
        assert_eq!(outer_waits, [2]);
        let mut local_waits = Vec::new();
        let _: Result<()> = retry_changing_view(true, &[3], |s| local_waits.push(s), || {
            anyhow::bail!("changing view")
        });
        assert_eq!(local_waits, [3]);
    }

    #[test]
    fn a_write_step_or_another_fault_is_never_rerun() {
        let mut calls = 0;
        let got: Result<()> = retry_changing_view(false, &[1, 1], |_| {}, || {
            calls += 1;
            anyhow::bail!("incomplete Card read: changing view across archive revisions")
        });
        assert!(got.is_err());
        assert_eq!(calls, 1);
        let mut calls = 0;
        let got: Result<()> = retry_changing_view(true, &[1, 1], |_| {}, || {
            calls += 1;
            anyhow::bail!("incomplete Card read: 3 of 4 required addresses")
        });
        assert!(got.is_err());
        assert_eq!(calls, 1);
        // The organize survey wraps the audit's refusal in its own context.
        let wrapped = anyhow::anyhow!("incomplete Card read: changing view across archive revisions")
            .context("digest-audit failed");
        assert!(is_changing_view(&wrapped));
    }
}
