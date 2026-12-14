# ★ JOB MAP — `/zt-econ-digest-swarm` (Antigravity Swarm Edition) ★

Owner: Xingtong Chen

> **READ THIS FIRST** before running, resizing, or modifying `/zt-econ-digest-swarm` (`C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\`). This map records every stage, model & effort assignment, job unit size, swarm execution pattern, and commit/verification gate.
>
> **Keep this map true.** Whenever a stage changes its model/effort, job unit size, wave pattern, or commit gate, update this file and `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\job-map.md` in the same change.

| | |
|---|---|
| Map written | 2026-11-29 (Step 1 redesign `T1`–`T5`) |
| Map updated | 2026-12-12 |
| Status | **Implemented — Revised Combination B (Releases 1 + 2)** |
| Target workflow | `/zt-econ-digest-swarm` (replicates `.claude/workflows/zt-econ-digest.js` v6.12.13 + internalized post-digest passes `S1`–`S7`) |
| Skill path | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\` (`SKILL.md`, `references/worker-briefs.md`, `references/job-map.md`, `scripts/zt_econ_swarm.py`) |
| Code audited | `zt_econ_swarm.py`, `zt_econ_swarm_commands.py`, `_shared/zt_digest_swarm_core.py`, `tools/zt-digest/src/finalize.rs`, `scripts/book-digest/{layer,cited,term,model}-steps.ps1`, `tools/zt-digest/src/{terms,card,figures,figure_explain,bridge,model/compiler,model/inventory,model/tables,model_map}.rs`, `skills/zt-evidence-dialogue/scripts/dialogue.mjs`, `skills/zt-model-import/scripts/imports.mjs` |
| Read with | [digest-job-map.md](digest-job-map.md) (Claude Code / DeepSeek job map), [workflow-principles.md](workflow-principles.md) (owner's working rules), [post-digest-swarm-internalization-proposal.md](../post-digest-swarm-internalization-proposal.md) (`S1`–`S7` design), [swarm-term-discovery-proposal.md](../swarm-term-discovery-proposal.md) (`T1`–`T5` Step 1 design), [Revised Combination B](../digest-swarm-2d-optimization-proposal.md) |

---

## 1. Model Roster & Effort Policy

| Role | Antigravity Model ID | Display Name & Effort | Scope |
|---|---|---|---|
| **Coordinator** | Active session model | Coordinator session | Runs the thin `zt_econ_swarm.py` entry point over `_shared/zt_digest_swarm_core.py` (with persistent `zt-digest batch` NDJSON session), manages `swarm` waves & `plan.json`, runs all serialized archive commits/publishes, and audits Step 7c `same: true` dialogue winners. Never delegates `apply`/`publish`/`finish-batch` to workers. |
| **Bulk Swarm Executors** | `gemini-4-hydrogen-high` | **Gemini 4 Hydrogen (High)** | Every parallel cognitive worker in Steps 0, 1, 2, 3a/3b, 3c-1..8, 4a/4b, 5a/5b/5c/5d, 6 fix, and 7b/7c. |
| **Step 2.5 Architectural Gatekeeper (`S1`)** | `gemini-4-neon-medium` | **Gemini 4 Neon (Medium)** | Pre-compile `model-map` (`#model-map`): **1 read-only call per book** between Step 2 and Step 3c to decide canonical model ownership, fragment coverage, and `zero_fragment_sections` dispositions before Step 3c compiles any model. Pinned to **Medium effort** (owner decision, 2026-11-28). |
| **Deterministic Engine Steps** | `— (0 LLM)` | No model | Pure Rust/Python/PowerShell/Node commands (`preflight`, `prepare`, `evidence-link`, `term-link`, `verify`, `tail-lists`, `post-triage`, `post-report`, and all `start`/`apply`/`finish`/`publish` transitions). |
| **Decoupled External Skills (`S4`–`S6` / Track B)** | Outside this swarm | Neon / Opus (external) | Legacy escalations in `post_digest_handoff.json` (`zt-model-fold`, `zt-model-restructure`), creative `zt-literature-organize` (`S4`), `zt-model-illustrate` (`S5`), and independent `zt-term-sync` (`S6`). |

> **Quota-safe model switching:** Check `swarm(action="models")` before launching heavy waves. If a worker hits quota or rate limits, switch it in place with `swarm(action="model", name="<worker>", model="<fallback>")` while `waiting` — never `kill` and `add` mid-job.

---

## 2. Execution Patterns & Invariant Task Range

> **Core Principle:** Batch size and individual literature size may vary, but **one executor worker's task range must stay fixed**. Always scale out by spawning more fixed-scope workers or sequential waves (`total_jobs ÷ fixed_per_worker_task_range`) — never by stretching a worker's slice or collapsing separated roles into one session.

| Pattern | How It Runs in Swarm | Where Used |
|---|---|---|
| **One-Turn Job / Fixed Slice** | A worker processes one self-contained packet, writes UTF-8 no-BOM JSON via `write_file`, runs every `SELF-CHECK:` until `faults: 0`, and posts `@coordinator [done]`. | `1a-1` Terms Explore and `2a` Digest stay `1×` and reject `--bundles-out`. Also used for standalone `post-hygiene` and oversized packets that run solo. |
| **Stateless Bundled Dispatch** | `*_bundles.json` assigns compatible packets at **one packet per turn**. Entries keep the existing `children` ID list and add `child_keys` (`book:id`) for backward-compatible cross-book identity (`R6`). Each packet keeps its inputs, `ALLOW`, outputs, and checks. | Default `4×` where enabled, with the caps and cross-book exceptions in the stage table. |
| **Warm continuation** | Keep the `org` worker for an eligible `sk` follow-up after coordinator publication and planning. | Steps `5a` and `5b` (`VM4` + `LE4`). |
| **Multi-Part (`then`) Job** | The planner chains up to 4 fixed-size sub-parts (`then` array, e.g. 4 × 12 cards/items) inside one job entry. The worker processes the main file and every `then` item **strictly one part at a time, in order**, running the final `SELF-CHECK:` to `faults: 0`. | Step 1 (`cited` list read: 4 × 60 lines), Step 4a main and Step 5a notes card cycles (`≤40` cards in `≤12`-card parts), Step 4b (`cited-cards`: 4 × 12 works; concept `term-cards`: 4 × 12 terms). |
| **Role-Separated Multi-Wave State Machine** | Coordinator drives deterministic transitions between **strictly separated worker roles** (`#models-brief` → `#models-architect` → `#models-writer` fill/derive → **fresh-context** `#models-reviewer` → `#models-writer` split/close/explain). A writer never reviews its own cards. | Step 3c (Models + Explain). |
| **1-Call Read-Only Gatekeeper** | Coordinator builds a compact book packet, spawns 1 read-only **Gemini 4 Neon (Medium)** worker per book (`model="gemini-4-neon-medium"`), validates the JSON map, and allocates canonical heads atomically. | Step 2.5 (`model-map`, `S1`). |
| **0-LLM Deterministic Step** | Coordinator runs `zt_econ_swarm.py` directly against `zt-digest` / `zt-check` / `node` / `pwsh`; zero workers spawned. | `preflight`, `prepare`, `cards` (per-group offline check), `evidence-link`, `term-link`, `step6-plan`, `step6-finish`, `verify`, `tail-lists`, `post-triage`, `post-report`, and all `apply`/`finish`/`publish` gates. |

---

## 3. Complete Stage-by-Stage Job Map

### Step 0 — Preflight, Backup, Figure-Explain & Prepare

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **0a. Preflight & Backup** | `preflight --backup --dry-run` | `—` | `0 LLM` (Coordinator) | Whole batch manifest | Deterministic SQLite `VACUUM INTO` backup + `PRAGMA integrity_check` + dry-run `prepare` | Asserts `zt_up`, `integrity_ok`, `pwsh_ok`, `backup_ok`, `existing_trees == []`; ellipsis refusals verified manually into `%APPDATA%/zt/coverage-judged/<sha256>.json` |
| **0b. Figure-Explain** | `figure-explain-start` → `zt-digest figures -Step explain-finish -Work <w> -Model gemini-4-hydrogen-high` | `#figure-explain` (`fig-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 8` images** (`*_bundles.json`) | One 8-image packet per turn. Read images via `read_file` and write JSON for each packet. | Job `SELF-CHECK:` until `faults: 0`; `explain-finish` asserts `ok=true, open=0, refused=0`. Size: `IMAGES_PER_JOB = 8` (`figure_explain.rs:25`) |
| **0c. Prepare (`-Variant econ -ModelMap`)** | `prepare` | `—` | `0 LLM` (Coordinator) | 1 book per call | Deterministic chunking into digest groups + ledger init (with `-ModelMap` enabled by default; `--no-model-map` legacy) | Asserts `ok=true, groups > 0`. Size: `--max-chars 25000`, `--max-units 3`, `-MaxAttempts 3`, `-DshRunCap 1200` (`zt_econ_swarm.py:905-916`) |

---

### Step 1 — Terms & Cited List

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **1a-1. Terms Explore** | `layer terms start --slices-out --max-concurrent 12` → `terms-check --batch-check --kind explore` → `check-bom --stage terms` | `#terms-explore` (`te-1..N`) | `gemini-4-hydrogen-high` | **Exactly 1 emitted explorer range** (~30,000 UTF-16 chars by default, whole sections) | **`1×` isolated worker** in waves of `≤12` via `--slices-out`. Rejects `--bundles-out`. Keep Terms and Cited List Read in separate pools. | Run slice `check_cmd` to `faults: 0`, batch-check the non-empty union per book, and report BOM before apply. Release 2 sorts fresh sections numerically in `terms.rs` and verifies legacy claim order against frozen hashes in `ledger.rs`. `layer-steps.ps1` forwards a positive `-ExploreChars`, with a native default of `30000` and `45000` gated on copied-box qualification. |
| **1a-2. Cited List Read** | `cited list` → `cited list-finish` | `#cited-list` (`cl-1..M`) | `gemini-4-hydrogen-high` | **Exactly 1 `cited` job entry** (**4 parts × ≤60 lines / ≤12,000 chars** = up to **240 reference lines**) | Multi-Part (`then`, 4 parts in order) in dedicated `cl-*` pool (never mixed with `terms`, never >=2 books) | Per-part `SELF-CHECK:` (`cited precheck` exits 0 even with faults — MUST verify final printed line is literally `faults: 0`); `cited list-finish` skips `settled: true` books and asserts `unit == "done"` (rejects `"unclaimed"`). Size: `PART_LINES = 60`, `PART_CHARS = 12000`, `PARTS_PER_JOB = 4` (`cited.rs`) |
| **1b. Terms Merge (`LE4`)** | `layer terms apply --slices-out --bundles-out <file> --max-concurrent 12` → `terms-check --batch-check --kind merge` → `check-bom --stage terms` → `layer terms finish` | `#terms-merge` (`tm-1..K`) | `gemini-4-hydrogen-high` | **Up to `4` tiny papers and `≤300` combined candidate rows**, with books above `150` rows `1×` solo | Fresh `tm-*` workers never reuse `te-*`. Process one book per turn in waves of `≤12` and preserve frozen `explore-*.json`. | Slice `check_cmd` (`zt_econ_swarm.py terms-check --kind merge`, exit 0, `faults: 0`); `layer-steps.ps1` `terms finish` reconciles unreadable output via `Unit-States`, omits hardcoded `'check_failed'`, reads post-fail gate; `cmd_layer` asserts `ok == true` AND `gate_complete == true` |

---

### Step 2 — Core Digest Reading Notes & Per-Group Card Checks

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **2a. Digest Reading Notes** | `layer digest start --workers <W> --buckets-out` → `check-bom --stage digest` → `layer digest finish` | `#digest` (`dg-1..N`) | `gemini-4-hydrogen-high` | **1 digest group** (soft cap **25,000 chars**, **≤3 units**); emits `model_fragments` + `note_bindings` under `-ModelMap` | One-Turn Job per group (`1×`, rejects `--bundles-out`). `pack_buckets` balances by file byte-weight across the requested `<W>` workers (CLI default `--workers 12`; coordinator sizes `<W>` and splits into waves from `total_groups ÷ fixed_groups_per_worker`) | **Both** `group-finish -CheckOnly` AND `coverage` (`faults: 0`); `check-bom`; `layer digest finish` asserts `gate_complete: true`. Size: `--max-chars 25000`, `--max-units 3` (`prepare`), `pack_buckets` (`zt_econ_swarm.py:1052`) |
| **2b. Per-Group Offline Cards Check** | `layer cards start` | `—` | `0 LLM` (Coordinator) | Per-group offline check | Deterministic check after `digest finish` | Asserts `cards` `gate_complete: true` (`layer-steps.ps1`) |

---

### Step 2.5 — Pre-Compile `model-map` (`S1`, Architectural Gatekeeper)

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **2.5. Pre-Compile `model-map`** | `model-map-packet` → `model-map-apply` | `#model-map` (`mm-<key>`) | **`gemini-4-neon-medium`** (**Gemini 4 Neon, Medium**) | **1 book packet** (`packet.md` + `packet.json`: all `model_fragments` & `zero_fragment_sections`) | **1-Call Read-Only Gatekeeper** (1 Neon Medium call per book; zero `zt` writes; writes `<out>/model-map/model-map.json`) | Worker runs read-only `zt-digest model-map -Step validate` until `ok: true`; coordinator `model-map-apply` enforces 100% fragment coverage, no mixed empirical+formal merges, no BOM, allocates canonical heads + `models/<canon-id>@1` units (exit `3` `owner_decision_needed` / exit `2` `card_locked` stops cleanly). Size: 1 packet / book (`zt_econ_swarm.py:3258-3326`, `model_map.rs`) |

---

### Step 3 — Economics Layers (Events, Findings, Role-Separated Models, Explain, Evidence-Link)

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **3a. Events (`LE1`)** | `layer events start` → `layer events finish` | `#events-findings` (`ef-1..N`) | `gemini-4-hydrogen-high` | **Up to `4` same-book packets** of 3 digest groups each | Stateless `ef-*` bundles (one packet/turn). Runs in parallel with 3b. | Exact `SELF-CHECK:` until `faults: 0`; `events finish` asserts `gate_complete: true`. Size: `-GroupsPerJob 3` (`event.rs`) |
| **3b. Findings (`LE1`)** | `layer findings start` → `layer findings finish` | `#events-findings` (`fg-1..N`) | `gemini-4-hydrogen-high` | **Up to `4` same-book packets** of 3 digest groups each (≤16 candidates per packet) | Stateless `fg-*` bundles (one packet/turn). Runs in parallel with 3a. | Exact `SELF-CHECK:` until `faults: 0`; `findings finish` asserts `gate_complete: true`. Size: `-GroupsPerJob 3`, `-MaxCandidates 16` (`finding.rs`) |
| **3c-1. Models Brief (`LE1`)** | `models-start` (deterministic `inventory.json` L2 formal / `tables.json` empirical + brief jobs) | `#models-brief` (`mb-1..N`) | `gemini-4-hydrogen-high` | **Up to `4` models per book per worker** (one packet/turn: `brief-job.md`, `context.md`, `inventory.json` or `tables.json`) | Role-Separated Wave 1 before Architect. Claim up to `--take 64` units/book. Resolve `mb-*` bundle keys from `state.json`, `plan.json`, `model-map/allocated.json`, and `manifest.json` to avoid `chapter="unknown"` singletons. Empirical compiler batch `perEmpirical = 4`. | Writes UTF-8 no-BOM `brief.md` with exact `sections/sNN.md:from-to` spans, logical forces, and deferred proof spans (`zt_econ_swarm.py:1347`, `model-steps.ps1:50`) |
| **3c-2. Models Architect (`LE4`)** | `models-architect-jobs` (`--max-models-per-architect 16`) | `#models-architect` (`ma-1..K`) | `gemini-4-hydrogen-high` | **Up to `4` small books and `≤12` models per bundle**, with homogeneous `kind` (formal or empirical). Larger or mixed-kind packets run solo. | Role-Separated Wave 2. Keep native packets of `≤16` filtered `todo` units. Schedule staging-exclusive waves (`≤1` active validator per staging directory) to prevent `source-faults.json` races. Workers plan only. | Pre-writing coverage audit + `zt-digest model -Step validate` per model until `faults: 0` with `MODEL_LIMITS` (`MaxSentences=12, MaxChars=400, MaxSteps=6, MaxExplainSentences=16, MaxExplainChars=600`, `cmd_models_architect_jobs` / `MODEL_LIMITS` in `_shared/zt_digest_swarm_core.py`) |
| **3c-3. Models Fill (`LE2`, `VM5`)** | `models-fill` | `#models-writer` (`mw-1..N`) | `gemini-4-hydrogen-high` | **`1–2×` packets with `≤60` combined child parts** (oversized `>60` solo). Each packet covers the Model Card and non-derivation parts, including `**直觉**` and empirical `**起点**`/`**直觉**`/`局限`. | Role-Separated Wave 3. Edit only the current packet's `ALLOW` list. | Apply the `VM5` 6-point writer checklist and run `CHECK:` / `SELF-CHECK:` to `faults: 0`. Enforce R2 (`≤40` Chinese chars/sentence) and the BOM guard on hash-bound `plan.json`. |
| **3c-4. Models Derive (`P0`, `LE1`)** | `models-derive [--need-file]` | `#models-writer` (`md-1..N`) | `gemini-4-hydrogen-high` | **Up to `4` model packets**, each covering maximal contiguous Side-branch `推导` runs | Role-Separated Wave 4. Strictly validate `-Need` tuples, refusing malformed or unmatched entries. Complete `-Need` split repairs with `-StrictAudit` before dependent derivations. | Apply the `VM5` 6-point writer checklist and run `CHECK:` to `faults: 0`. Return `{"status":"split","address":"...","need":N}` for a part that needs splitting. |
| **3c-5. Independent Model Review (`LE1`, `R6`, `VM5`/`R7`)** | `models-review [--changed]` | `#models-reviewer` (`mr-1..N`) | `gemini-4-hydrogen-high` | **Up to `4` packets with `≤12` targets per bundle**, separating `_review_kind` (`formal` vs. `empirical`). Count empirical cards strictly from `ALLOW`. | Fresh-context Wave 5 (`--changed` for follow-up). Auto-detect rounds from `_work` by grouping consecutive review sequence numbers and persist assignments across retries. `Round ≥ 3` limits changes to substantive errors in math, logic, conditions, dependencies, or notation. | Formal clause review is required even with zero algebraic derivations and writes `ok`/`fix`/`split` verdicts for every assigned address. Empirical reviews fix mismatches under `ALLOW` and run `CHECK:` to `faults: 0`. |
| **3c-6. Review Audit & Split/Fix (`LE1`, `R6`, `VM5`/`R7`)** | `models-split --review-jobs` → `models-review --changed` if repairs ran | `#models-writer` (if `split_jobs > 0`) | `gemini-4-hydrogen-high` | **Up to `4` repair packets per worker**. Follow-up review keeps the `3c-5` kind and target caps. | Role-Separated Wave 6 (`review-audit` + `split -StrictAudit`). Use the auto-detected round for changed review and escalate unresolved work to recovery at the Round `3` cap. | Require valid schema, 100% address coverage, zero BOM, and preservation of middle-of-branch Side splits. |
| **3c-7. Models Close** | `models-close [--report-if-needed]` | `#models-writer` (if `close_jobs > 0`) | `gemini-4-hydrogen-high` | **Up to `4` follow-up repair packets** (one model each) covering build faults, L2 Layer 1 + `FM1`–`FM6` + `inventory.json` fidelity, empirical number fidelity, `待写`, `S7` `--settings`/`--network`/`--skip-shared`, and head R2. | Role-Separated Wave 7 with `relax_chapter_le=8`. Up to **3 close rounds** (`--report-if-needed` on final round). | Loops until `faults == 0` and `follow_jobs == 0` (`zt_econ_swarm.py:1875`) |
| **3c-8. Models Explain** | `models-explain` → `models-explain-apply` | `#models-writer` (if `jobs > 0`) | `gemini-4-hydrogen-high` | **Up to `4` model packets** covering maximal contiguous `推导` chain explanations (`-Batch`), with fix jobs per refused part | Role-Separated Wave 8 with `relax_chapter_le=8`. Up to **3 `explain-apply` fix rounds**. | `SELF-CHECK:` until `faults: 0`; `explain-apply` enforces `refused == 0, blocked == 0` (`zt_econ_swarm.py:1925,1965`) |
| **3c-9. Models Finish & Head-R2 Gate** | `check-bom --stage models` → `models-finish --strict-head-r2` | `—` | `0 LLM` (Coordinator) | Whole batch (serialized per book) | Deterministic `review-audit` + single `-UnitsFile` `finish-batch` per book | `P0` requires `rereview == []` for each model. Python `cmd_models_finish` checks formal and empirical batches for the exact address before `#`. Native `ledger.rs::validate_rereview` runs unconditionally. Require `models_complete=true, open=0, explain_complete=true, blocking_head_r2=0` and propagate `card_locked` (exit 2). |
| **3d. Evidence-Link** | `evidence-link` | `—` | `0 LLM` (Coordinator) | 1 book per call | Deterministic linking of Finding Cards to empirical model estimates | `zt-digest evidence-link` (`cmd_evidence_link` in `scripts/zt_econ_swarm_commands.py`, registered by `zt_econ_swarm.py`) |

---

### Step 4 — Whole-Book Cards, Links, Cited Cards & Term Cards

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **4a. Whole-Book Card Cycle (`cards-book`)** | `step4a-start` → `step4a-apply` → `step4a-finish` | `#card-cycle` (`cb-1..N`, fix `cbf-*`) | `gemini-4-hydrogen-high` | Main packets hold **≤40 Cards** in parts of **≤12**, and orphan packets hold **≤16 Cards**. Fix workers take **up to `4 × 8` Cards**. | Multi-Part (`then`, in order) for main work. Dispatch one `cbf-*` bundle round if `step4a_fix_jobs.json` is non-empty. | Final-part `SELF-CHECK:` until `faults: 0`; `step4a-finish` asserts `cards-book` `done` & `quality_complete=true`. Size: `CARDS_PER_JOB = 40`, `CARDS_PER_PART = 12`, `PerJob = 8`, and `orphan_jobs` sizes orphan packets at `2 × PerJob` (`card.rs`) |
| **4b-1a. Links** | `step4b-start` (`prepare-link` + `layer link start`) → `step4b-finish --only link` | `#step4b-link-cited` (`lc-1..N`) | `gemini-4-hydrogen-high` | **Up to `4×` Link packets** (`≤3` groups or `≤30` link gaps per packet) | One Link packet per turn. Verify every output in `expected_outputs`. Run in the same wave as 4b-1b Cited Cards. | Exact `SELF-CHECK:` until `faults: 0`; `link:finish` asserts `gate_complete: true`; server write gate (`owned_paragraph` → `gate::check_proposed`) enforces ratcheted `R22`. Size: `Join-LinkJobs` max 3 groups / 30 gaps (`layer-steps.ps1:143,166`) |
| **4b-1b. Cited Cards** | `step4b-start` (`cited start -PerJob 12`) → `step4b-finish --only cited` | `#step4b-link-cited` (`lc-1..N`) | `gemini-4-hydrogen-high` | **48 cited works** (**4 `then` parts × 12 works**) | Multi-Part (`then`, 4 parts in order); paired with 4b-1a | Exact `SELF-CHECK:` until `faults: 0`; `cited:finish` asserts `book == "done"`. Size: `-PerJob 12`, `MESSAGES_PER_CONVERSATION = 4` (`zt_econ_swarm.py:2284`, `cited_cards.rs`) |
| **4b-2. Term Cards (+ Math Self-Review)** | `step4b-start` (`term-cards start`) → `step4b-finish --only term-cards --retry` | `#step4b-term-cards` (`tc-1..N`) | `gemini-4-hydrogen-high` | **Concept:** `1×`, 48 terms (`4 × 12` via `then`). **Math:** up to `4 × 2` terms with self-review. | Process Concept `then` in order and Math as one 2-term packet per turn (including promoted Math rows). Run one retry wave if `retry > 0`. | Exact `SELF-CHECK:` until `faults: 0` + verdict files; `term-cards:finish` asserts `book == "done"`. Size: `-PerJob 12 -MathPerJob 2` (`zt_econ_swarm.py:2288`, `term_cards.rs`) |

---

### Step 5 — Organize, Skeleton, Figures, Bridge & Term-Link

> **Zero-Staleness Multi-Book Barrier:** Finish `5c (figures)` across **ALL** books → run `5d-1 (bridge)` across **ALL** books (renewing any `partial` sibling books sequentially) → **ONLY THEN** run `5d-2 (term-link)` across ALL books.

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **5a-0. Organize Survey & Step 4b Gate** | `step5a-start` | `—` | `0 LLM` (Coordinator) | Whole batch (1 book per call) | Verifies all three Step 4b gates (`link`, `cited`, `term-cards`) per book, then runs `zt-digest organize-survey` | Refuses `organize-survey` if any Step 4b gate is open (`zt_econ_swarm.py:cmd_step5a_start`) |
| **5a. Organize Decisions (`VM4`, `LE4`)** | `check-bom --stage organize` → `step5a-finish` (→ `step5a-notes-finish` if `notes > 0`) | `#organize` (`org-1..N`); `#card-cycle` for optional `cards-notes` | `gemini-4-hydrogen-high` | **Up to `4` small books** (one `organize/survey.md` → `decisions.json` per turn) | Read-only `org` decides `merges: []`, `moves: []`, thesis `≤40` Chinese chars, and Literature-tree notes only. `step5a-finish` always writes `step5a_notes_jobs.json` (including `[]`) and emits `warm_continue_eligible` and `job_md_bytes` for skeleton jobs. | BOM check + `organize-apply` + `publish organize`. Run the optional `cards-notes` branch up to `max_jobs=30`. Warm continuation requires successful publication and `skeleton-start`, an emitted skeleton job, and no pending notes. |
| **5b. Skeleton (`VM4`, `LE4`)** | `verify-skeleton` → `step5b-finish` | `#skeleton` (`sk-1..N`) | `gemini-4-hydrogen-high` | **Up to `4` books with `≤80 KB` combined `skeleton/job.md`** (one book/turn, output `out/skeleton.json`) | Continue eligible `org` workers into `sk`. Dispatch cold Skeleton jobs separately, with oversized books solo. `step5b-finish` publishes skeleton and plans figures. | Worker runs dry-run `skeleton -Step apply` (`problems: []`); coordinator `verify-skeleton` enforces **≤31 Chinese chars** per model/event summary AND native `skeleton -Step apply` dry-run (catching `chapters` index-line R2 faults) (`cmd_verify_skeleton` in `_shared/zt_digest_swarm_core.py`) |
| **5c. Figures** | (planned by `step5b-finish`) → `step5c-finish` | `#figures` (`fr-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 80` Cards** (`jNNN.md`, one packet/turn) | Copy `F1`/`F2` IDs from `list.md`. Finish Figures for every enabled book before Bridge. | Exact `SELF-CHECK:` until `faults: 0`; `step5c-finish` applies & publishes `figures` for all books. Size: `CARDS_PER_JOB = 80` (`figures.rs:588`) |
| **5d-1. Bridge Judge** | `step5d-bridge-start` → `step5d-bridge-apply` | `#bridge` (`br-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 12` selected source Cards** (from up to **60 sources × 5 candidates** per book) | Read-only judge, one packet per turn. Renew any `partial` sibling book sequentially (`bridge` auto-archived to `bridge-r1`). | Exact `SELF-CHECK:` until `faults: 0`; `bridge-report` + `bridge-apply -Accept all -Apply`. Size: `chunks(12)` (`bridge.rs:731`), `--max-sources 60 --candidates 5` (`zt_econ_swarm.py:5155-5156`) |
| **5d-2. Term-Link** | `step5d-term-link` | `—` | `0 LLM` (Coordinator) | 1 book per call (runs **after ALL books finish Bridge**) | Deterministic `term-link` (`-Occurrences first`) + idempotence check | Asserts `status in ("done", "relinked")` and **`second_cards_changed == 0`** (`zt_econ_swarm.py:2688`) |

---

### Step 6 — Audit, Finalize, Cleanup, Verification & Tail-List Placement (`S4`)

Read the Rust `branch_of` result in the plan's `branch` field. `fix` opens the correction cycle, `conflict` reports a conflicting disposition, `unresolved` reports blocked or stale work, and `no_fix` means no correction cycle is planned. Treat `status: partial` or `complete: false` as a stop condition. The shared coordinator currently falls through to cleanup on a failed finalization. A21 requires checking each return code and gating cleanup on successful, complete finalization.

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **6a. Audit, Coverage & Finalize Plan** | `step6-plan` | `—` | `0 LLM` (Coordinator) | Whole batch | Deterministic `audit` + `coverage` + `finalize -Step plan` | Emits `step6_fix_jobs.json` only for `branch == "fix"` (`cmd_step6_plan` in the shared core) |
| **6b. Finalize Fix (Conditional)** | `step6-fix-apply` → `step6-fix-scope` | `#card-cycle` (`ff-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 8` targeted Cards** (`PerJob = 8`) | One `ff-*` fix packet per turn and up to one extra round, followed by `finalize scope`, `refresh`, and finalization `term-link`. | `SELF-CHECK:` until `faults: 0`; `finalize scope/refresh` + `term-link` convergence (`cmd_step6_fix_apply` and `cmd_step6_fix_scope` in the shared core) |
| **6c. Finalize Final & Zero-DeepSeek Cleanup** | `step6-finish` | `—` | `0 LLM` (Coordinator) | Whole batch | Deterministic `finalize -Step final` + `cleanup-run -Step settle-empty -Report` | Publishes `run-report.json` / `run-report.md` (`cmd_step6_finish` in the shared core) |
| **6d. Mandatory Batch Verification** | `verify` | `—` | `0 LLM` (Coordinator) | Whole batch + archive | Deterministic end-to-end gate | Exit `0` (`ok=true`): `settled`, `content_complete`, `quality_complete`, `cleanup_complete`, `complete`, `gaps=0`, `placeholders=0`, `coverage=100%`, `broken_links=0`, `layer_faults=0`, `zt status` integrity & coordinates ok (`zt_econ_swarm.py:2935`) |
| **6.5. Deterministic Tail-List Placement (`S4`)** | `tail-lists` | `—` | `0 LLM` (Coordinator) | 1 book (`术语表`, `参考文献` moved to top-line tail `[Term, Cited]`) | Previewed atomic `apply_batch` (auto-splits into 2 batches if either list `> 1000` or combined `> 1900` cards; escalates if `> 2000`) | Asserts `complete=true, refusals=[], links_that_will_break=[]`, updates root index tail entries only, verifies `zt-check --tree` (`broken_links == 0`) + `term-link -PlanOnly` (`cards_changed == 0`) (`zt_econ_swarm.py:3392-3657`) |

---

### Step 7 — Internalized Post-Digest Passes (`S2`, `S3`, `S7`)

> **Standalone Handoff (`S3`):** `post-import-*` and `post-dialogue-*` both accept `--books <keys>` and `--models <heads...>` so they also run standalone after external Neon/Opus legacy repair or right after an independent `zt-term-sync` run.

| Step / Stage | Engine Command(s) | Worker Brief & Names | Model & Effort | 1 Job Unit Covers | Pattern & Fixed Worker Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **7a. Deterministic Gate Triage (`S7`)** | `post-triage` | `—` | `0 LLM` (Coordinator) | 1 book (`model-survey.mjs` + `zt-check --settings/--network/--premises/--stage restructure/--skip-shared`) | Deterministic classifier (`clean` / `zero_move_hygiene` / `escalate`); skips `concept` models; escalates unmapped multi-model books lacking `model-map/allocated.json` | Writes `<out>/post-digest/triage.json` and appends escalations to `post_digest_handoff.json` (`zt_econ_swarm.py:3838`) |
| **7b-fallback. Zero-Move Hygiene (`§5.4`)** | `post-hygiene-apply` (only if triage == `zero_move_hygiene`) | `#post-hygiene` (`ph-<key>`) | `gemini-4-hydrogen-high` | **1 book's** zero-move body-only faults | One-Turn **Read-Only** worker writing `edits.json` (no moves/creates/deletes) | Coordinator guards via `zt-check --draft-diff` + `--json`, runs `term-relink`, re-verifies `--settings`/`--network`/`--skip-shared` (`zt_econ_swarm.py:3984`) |
| **7b. Stage 4 Scoped Model Import (`§5.3`, `LE4`)** | `post-import-start` → `post-import-apply` | `#post-import` (`pi-*`) | `gemini-4-hydrogen-high` | **Up to `8` models across small books** (`packet.json` for each book's surviving non-concept heads). Clean books take **0 LLM turns**. | Read-only worker, one book per turn. Write `import-spec.json` (`wire_premises`, `clear_false_shares`, `polish_descriptions ≤35` chars, `escalate` for `manual: copy` / `mixed singleton`). | Coordinator applies under `--draft-diff`, runs `imports.mjs apply` (≤2 rounds until empty `plan.changes`), `term-relink`, `imports.mjs check`, `zt-check --stage final --skip-shared` (`zt_econ_swarm.py:4081-4300`) |
| **7c. Stage 5 Evidence Dialogue (`§5.2`, `S6`, `LE4`)** | `post-dialogue-start` → `post-dialogue-lint` → **Coordinator audit** → `post-dialogue-apply --audited` | `#post-dialogue` (`pd-*`) | `gemini-4-hydrogen-high` | **Up to `4 × 12` candidate pairs** (`judge-k.md` → `answers-k.jsonl`, one packet/turn) | Read-only JSONL judge. Keep `_head`, `survey_id`, `output_part`, and `answers_merged` on each packet. Log `synced_terms / total_terms`. The coordinator audits every `same: true` winner before `--audited` apply. | Deterministic `post-dialogue-lint` enforces no BOM, 100% pair coverage, verdict/kind consistency, R2 `<= 40` chars, R3 no semicolons, R22 no bare LaTeX, `survey_id` + `winners_hash` binding; `dialogue.mjs apply` + `check` + `term-relink`. Size: `pairs.slice(i, i + 12)` (`dialogue.mjs:233`, `zt_econ_swarm.py:4314-4637`) |
| **7d. Post-Digest Report & Final Term-Link** | `post-report` | `—` | `0 LLM` (Coordinator) | 1 book → `docs/model-passes/<key>.md` | Deterministic report + final convergence check | Writes report (`Owner: Xingtong Chen`); asserts `term-link -Step relink -PlanOnly` has `cards_changed == 0, cards_refused == 0, complete != false` (`zt_econ_swarm.py:4700`) |

---

## 4. Decoupled External Skills (Not Run Inside This Swarm)

| External Skill | Why Outside `zt-econ-digest-swarm` | Trigger / Entry |
|---|---|---|
| Legacy `zt-model-fold` / `zt-model-restructure` | Track B fallback for pre-`model-map` multi-head books or structural move faults (`S1`/`S7` eliminate them for new books) | Listed in `post_digest_handoff.json` from Step 7a (`post-triage`) or Step 7b (`post-import`) |
| Creative `zt-literature-organize` (`S4`) | Bespoke section splitting, crosser resolution, wrapper dissolution, and summary-lead rewrites stay on a stronger model (Neon/Opus); mechanical `[Term, Cited]` tail placement is already done in Step 6.5 | Run separately after Step 7 if custom section layout is desired |
| `zt-model-illustrate` (`S5`) | Parametric SVG authoring needs final post-Stage-6 addresses and stronger visual-design judgment | Run separately after final addresses settle |
| `zt-term-sync` (`S6`) | Cross-book Term equivalence linking across the box stays independent (`ROWS_PER_JOB = 300`, `term_sync.rs`); afterward run standalone `post-dialogue-*` for newly unlocked cross-book pairs | Run independently whenever synchronizing Terms across books |

---

## 5. Quick Operational Checkpoints for Coordinators

1. **Silent-parked worker check:** Run `zt_econ_swarm.py progress --jobs <master_jobs.json>` to spot missing outputs before assuming a wave is hung; wake parked workers in place instead of killing and restarting (`quality-and-recovery.md#1`).
2. **UTF-8 BOM guard:** Workers must always write JSON via `write_file` (never `Set-Content`). Run `check-bom` before `terms apply`, `terms finish`, `digest finish`, `models-finish`, and `step5a-finish`; `check-bom --stage terms` is report-only, and never strip BOM in place on hash-bound `plan.json` after `state.json` records `plan_hash` or on `terms/out/*.json` once `merge.json` or `completion.json` exists.
3. **Never bypass Step 2.5 Neon Medium effort:** Always pass `model="gemini-4-neon-medium"` when spawning the `#model-map` gatekeeper worker in Step 2.5 (`1` call per book).
4. **Never collapse Step 3c roles:** Brief (`mb-*`), book-level Architect (`ma-*`), Writer (`mw-*`/`md-*`), and fresh-context Reviewer (`mr-*`) must always run in separate waves with separate worker contexts.
5. **Retire workers promptly:** Kill each worker immediately after `@coordinator [done]` and update `.system_generated/swarm/plan.json` at every wave transition.
