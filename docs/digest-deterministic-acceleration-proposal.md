# Proposal: Accelerating Deterministic Stages of the Digest & Math Digest Workflows (`zt-digest` / `zt-check` / `zt`)

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Proposal — Astra-audited (`gpt-6.2-astra` high, session `01a24e5c-133b-7d32-a02a-867ff6b01e61`), findings adjudicated (`A1`–`A18` accepted, `R1`–`R6` refuted as overdesign/over-defending); awaiting owner review (no production code modified) |
| **Date** | 2026-12-06 |
| **Repo & Live Baseline** | `E:\zet` (`ae6c0f23`) + `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py`; measured against live run `D:\zt-digest\stein2005real` on vault `D:\zt\zt.sqlite3` (`869.7 MB`, `77,322` cards, `657,847` links, `91` trees, `71` model-bearing trees holding `47,262` cards) |
| **Related Docs** | [`docs/agents/workflow-principles.md`](agents/workflow-principles.md), [`docs/math-digest-swarm-proposal.md`](math-digest-swarm-proposal.md), [`docs/math-digest-swarm-large-book-proposal.md`](math-digest-swarm-large-book-proposal.md), [`docs/digest-cost-experience.md`](digest-cost-experience.md) |
| **Chinese Edition** | [`docs/digest-deterministic-acceleration-proposal.zh.md`](digest-deterministic-acceleration-proposal.zh.md) (shared decision IDs `D1`–`D5`, audit IDs `A1`–`A18` / `R1`–`R6`, and sections `§0`–`§6`) |

---

## 0. Executive Summary

**Problem:** During the live `/zt-math-digest-swarm` run on `stein2005real` (`480` math units / `109` digest groups), pure deterministic (non-LLM) stages consumed **`~12,612s` (~3h 30m)** across completed stages and Waves 1–3 (`208/480` models built), with another **`~2h 55m`** projected for the remaining `272` models in `models` alone:

- **`models-start` (`step_brief` / `context::build`):** **`8,136s` (~2h 16m)** across Waves 1–3 (`208` models), median **`37.1s` per `context.md`**.
- **`models-fill` (`model-steps.ps1` `fill`):** **`1,987s` (~33m)** across Waves 1–3 (`75` batches), `~26.5s` per batch.
- **`digest:finish` (`group_finish_batch`):** **`954.2s` (~15.9m)** for `109` groups (`~8.75s/group`).
- **`digest:start` (`group_start_batch`):** **`761.2s` (~12.7m)** for `109` groups (`~6.98s/group`).
- **`cards:start` (`finish-batch -Layer cards -All`):** **`622.0s` (~10.4m)** for `109` units (`~5.71s/unit`).
- **`math-index-join` + `math-skeleton-apply`:** **`152.0s`** (`math-skeleton` `create_successor` loop `~118s` for `480` units).

**Root Cause:** Almost none of this time is single-item algorithmic cost. Instead, batch drivers repeat **`O(Vault)` JSON-RPC transfers (`77,322` cards via `export_titles` or `45,432` cards via `70 × get_tree`)**, re-tokenize >`50k` title strings `109×`, re-parse `3.71 MB` `math/index.json` + `491 KB` `math/units.json`, and spawn `4–5` subprocesses **once per item inside `109`-group or `80`-model loops**.

### Decision Summary (`D1`–`D5`)

| ID | Target Stage | Measured Cost (`stein2005real`) | Adjudicated Fix (Incorporating Astra Bug Catches `A1`–`A18`) | Expected Impact |
|---|---|---|---|---|
| **`D1`** | `models-start` (`context::build`) | `8,136s` (`208` models, `~37.1s` median/`context.md`) | Hoist per-batch `BriefBatchCache` lazily on first fresh brief (`math/index.json`, `math/units.json`, `manifest.json`, section text lines); replace `70 × get_tree` with **`1 × list_trees({})` + `1 × export_titles({})`** per steady `archive_revision` (preserving Topic+Lit `models > 0` root order, `address_order`, `~…` buckets, and separate `get_tree(key)` for `level`); bracket model reads with batch `archive_view` | `~45m/wave` → **`< 1–2m/wave`** |
| **`D2`** | `cards:start` (`drain_layer` / `finish_batch` & `zt-check`) | `622.0s` (`109` units, `5.71s/unit`) | Pass command-lifetime `ArchiveCheckCache` (`export_titles`, `TitleContext`, `literature`, `anchors`, `declared_register_parts`, raw `get_terms` by list) through `finish_batch_cli` into **both** [`drain_layer`](file:///E:/zet/tools/zt-digest/src/ledger/finish_batch.rs#L699) and [`finish_batch`](file:///E:/zet/tools/zt-digest/src/ledger/finish_batch.rs#L426); key cleanly on `(archive_identity, archive_revision)` from verified `CardRead` + `Served.revision`; keep per-group `owners`/`models`/`lists` and both outer fences | `109 × 77k` transfers → **`1 ×`** (~6–10×) |
| **`D3`** | `digest:start` & `digest:finish` | `761.2s` + `954.2s` (`109` groups) | `digest:start`: cache **raw** `get_register` response + pre-tokenized title documents (`TokenizedCatalog`) in `TreeCache` by `archive_revision`, rebuilding lightweight TF-IDF weights with exact `exclude` parity and matching `register` per group query. `digest:finish`: cache `math/index.json`, `math/units.json`, and raw sections in `GroupFinishCache` (building fresh per-group `draft_faults` overlays); drop unsafe revision-delta splicing in favor of fast SQLite title metadata / non-racy `apply_batch` revision bounds | Eliminates `109×` title tokenization, `109×` `get_register`, `109× 3.71 MB` parses (~5–8×) |
| **`D4`** | `models-fill` | `1,987s` (`75` batches across 3 waves) | Add `"fill"` to `compiler.rs -BatchesFile` (`run_batches`), **reloading `state.json` after `model_deps_batch`** (so `header.refs` / `producer` IDs are never clobbered), requiring explicit `ok == true && !waiting` from `model_deps`, gating `step_apply` on conflict-free `plan-status` survivors, preserving partial-wave outputs + `zt-model-lib.js` caller parity | Eliminates ~300 PowerShell/`zt-digest` spawns across 3 waves (`~11m/wave` → `< 1–2m/wave`) |
| **`D5`** | `math-skeleton-apply` (`step_skeleton`) | `~118s` (`480` units, `109` groups) | Flatten `create_successor` calls in manifest group → index order and submit via [`calls::invoke_identified`](file:///E:/zet/tools/zt-digest/src/calls.rs#L355) using **chunked `<= 64`-item `apply_batch`** slices (`results[i].result.address`), keyed by stable **unit projection identity/index** (safe on partial crash/resume), followed by Theory batch and idempotent `owned-gNN.txt` / `src-gNN.txt` reconciliation | `~497` separate edit transactions → `< 15` chunks (~8×) |

---

## 1. Empirical Evidence from `stein2005real`

All measurements come directly from [ledger.sqlite3](file:///D:/zt-digest/stein2005real/ledger.sqlite3), parent run task logs (`transcript.jsonl`), `D:\zt\zt.log`, and `models/**/context.md` filesystem timestamps:

| Process | Scope | Observed Duration | Rate | Evidence Source |
|---|---|---|---|---|
| `models-start` (W1/W2/W3) | `80 + 64 + 64 = 208` models (`75` batches) | `2,948s` + `2,664s` + `2,524s` = **`8,136s`** | `37.1s` median gap/`context.md` (`28.5s–44.4s`) | `task-1578`, `task-3240`, `task-5198`; `205` inter-model `context.md` mtime gaps |
| `models-fill` (W1/W2/W3) | `208` models (`75` batches) | `684s` + `627s` + `676s` = **`1,987s`** | `~26.5s/batch` (`~9.6s/model`) | `task-2122`, `task-3758`, `task-5709`; `drive/plan-status.*.json` gaps (`16s–93s`) |
| `digest:finish` (`group_finish_batch`) | `109` groups | **`954.2s`** (`06:46:49Z`–`07:02:43Z`) | `~8.75s/group` | `ledger.sqlite3` (`digest` `completed` events) + `task-1541` |
| `digest:start` (`group_start_batch`) | `109` groups | **`761.2s`** (`06:14:26Z`–`06:27:08Z`) | `~6.98s/group` | `ledger.sqlite3` (`digest` `group_started` events) + `task-915` |
| `cards:start` (`finish-batch -Layer cards -All`) | `109` units | **`622.0s`** (`07:02:49Z`–`07:13:11Z`) | `~5.71s/unit` | `ledger.sqlite3` (`cards` `claimed`→`completed`) + `task-1541` |
| `math-index-join` + `math-skeleton-apply` | `480` units (`109` groups) | **`152.0s`** (`118s` in `step_skeleton`) | `~1.1s/group` | `task-707`; `math/index.json` (`00:01:27`) → `math/units.json` (`00:03:25`) |
| Fast contrast (`prepare`, `math-notation`, `derive`, `split`, `close`, `explain`, `finish`) | per stage / wave | **`15s–46s`** | `< 1s/model` | `task-213`, `744`, `750`, `4258`, `4686`, `5150`, `5174`, `5193`, `6113` |

In `D:\zt\zt.log` (last 25,000 lines), heavy MCP reads recorded **`521.7s`** across `3,224` `get_card` calls (`>=200` context cards), **`711.2s`** across `2,988` `get_model` calls, and **`332.0s`** across `95` large `get_cards` calls (`max 30.2s`), while `read::tree` and `read::titles` are not even logged by `log_large_context`.

---

## 2. Detailed Design (`D1`–`D5`)

### 2.1 `D1`: `models-start` (`step_brief` + `context::build`)

**Current behavior:**
1. [`context::build`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L136-L466) runs sequentially per fresh model in [`step_brief`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L3192-L3339):
   - [`owned_passages`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L74-L134) re-reads and parses `math\units.json` (`491 KB`) and `math\index.json` (`3.71 MB`) per model plus section files on every model.
   - [L150](file:///E:/zet/tools/zt-digest/src/model/context.rs#L150) calls `get_tree { "tree": key }` per model just for `"本书的其他模型"` (which uses `level`, unavailable in `export_titles`).
   - [L410-L429](file:///E:/zet/tools/zt-digest/src/model/context.rs#L410-L429) calls `list_trees`, then calls **`get_tree` on all `70` other model-bearing trees (`45,432` cards)**, triggering `70` heavy [`read::tree`](file:///E:/zet/src/read.rs#L783-L815) calls ([`Snapshot::from_cards_aliased`](file:///E:/zet/src/ops.rs#L1090-L1157) + per-card `attach_term_facts` queries) purely to pass `address`, `type`, `facet`, `title` to [`block_catalogue`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L472-L513).
2. [`run_batches`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L933-L1115) re-runs `lockcheck::preflight` on every batch (`30×` per wave).

**Adjudicated design (`A1`–`A3`, `R1`–`R2`):**
1. Add a batch-scoped `BriefBatchCache` in `model/compiler.rs` passed into `context::build_with_cache`:
   - **Lazy loading of disk files:** Initialize `manifest.json`, indexed `units_by_address` / `objects_by_id` / `examples_by_unit`, and cached raw `sections/*.md` text lazily on the **first fresh brief** (`step_brief` still takes skip/resume branches before opening any math/section file, avoiding failures on batches with zero fresh briefs). Cache raw section texts (not newline-normalized lines) so `inventory::extract_file` SHA-256 hashes stay exact when invoked for non-math formal models.
   - **Strict `block_catalogue` parity via `1 × list_trees({})` + `1 × export_titles({})`:** Bare `export_titles({})` includes Connection (`~n`) trees (`A1`). Retain one `list_trees({})` per `archive_revision` as the authority for Topic+Lit roots with `models > 0` in `address_order`, group `export_titles({})` rows by their resolved `tree` (`read.rs:849`), keep each tree's rows in `address_order` (`model.rs:404`), exclude `key`, and feed them into `block_catalogue` (whose `book` bucketing and 40-line cap stay unchanged). Keep one cached `get_tree(key)` per `archive_revision` for `"本书的其他模型"` (`level`).
   - **Revision bracketing without modifying `get_card`/`get_model` schemas (`A3`, `R1`):** Check `zt.archive_view()` once before using cached reads for a batch (`stale_claim` precheck first -> `lockcheck::preflight` once per steady revision when positively unlocked) and once after `step_brief` completes a batch; if `archive_revision` or `archive_identity` changed during that batch, invalidate `BriefBatchCache` and rerun that batch's `step_brief` before writing/returning final `context` hashes. If `list_trees` or `export_titles` fails, propagate or omit locally **without** caching an empty failure (`A2`, `R2`).

---

### 2.2 `D2`: `cards:start` (`drain_layer` / `finish_batch` & `zt-check`)

**Current behavior & catches (`A4`–`A6`):**
- `layer-steps.ps1:309` executes `finish-batch -Layer cards -All`, which routes through [`drain_layer`](file:///E:/zet/tools/zt-digest/src/ledger/finish_batch.rs#L699) (not `finish_batch` at line 426, `A4`). Both call `settle_one -> finish_one -> cards_finish`.
- Because `cards_finish` is **read-only against `D:\zt`**, `archive_revision` stays unchanged across all `109` units unless an external writer edits `D:\zt`, yet [`zt_check::check::check_cards`](file:///E:/zet/tools/zt-check/src/check.rs#L1115-L1204) re-downloads `export_titles({})` (`77,322` cards), rebuilds `TitleContext` / `literature` / `anchors`, and re-reads `declared_register_parts` and `get_terms` **`109` times**.

**Adjudicated design (`A4`–`A6`, `R3`):**
1. Add `ArchiveCheckCache` in `tools/zt-check/src/check.rs` and thread it from `finish_batch_cli` through **both** `drain_layer` and `finish_batch` -> `settle_one` -> `finish_one` -> `cards_finish`.
2. Key `ArchiveCheckCache` on `(archive_identity: Value, archive_revision: u64)`, populated only after completeness, `count`, `archive_revision`, and `archive_identity` (from `CardRead` / empty `cards([], "text")` view since `Served` carries `revision` only, `A5`) are verified equal across all cached reads.
3. Cache shared archive-wide facts only: raw title rows (or `TitleContext` base + `literature: HashSet` + `anchors: HashMap`), `declared_register_parts`, and `get_terms(list)` replies by list address (`A6`). Reconstruct per-group `active_lists`, missing heads, `TermContext` targets, `owners`/`models` (`filed == true` rule preserved), and diagnostics freshly per `check_cards` call. Preserve `zt_check`'s final fence, `Check::run` retry loop, `cards_result`'s outer fence, and the post-evidence/pre-commit `archive_revision` + `archive_identity` fence.

---

### 2.3 `D3`: `digest:start` (`earlier::build`) & `digest:finish` (`group_finish_batch`)

**Current behavior & catches (`A7`–`A10`):**
1. **`digest:start` (`761.2s`):** [`earlier::build`](file:///E:/zet/tools/zt-digest/src/earlier.rs#L226-L315) re-tokenizes `>50k` title docs and rebuilds `Relatedness::new` `109×`, and [`read_register`](file:///E:/zet/tools/zt-digest/src/earlier.rs#L94-L105) fetches `get_register` `109×`. Note: `read_register` filters entries against the group's own `query.text()` (`A7`), and `Relatedness::new` applies `exclude` **before** computing `count`, `df`, universal-term removal, and `overlap` fallback (`A8`). (Also fix the inverted predicate typo in our draft: `Relatedness` skips when `exclude(id)` returns `true`.)
2. **`digest:finish` (`954.2s`):** [`group_finish`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L10690-L11159) re-reads `math/index.json` (`3.71 MB`), `math/units.json`, and sections via [`coverage::draft_faults`](file:///E:/zet/tools/zt-digest/src/coverage.rs#L874-L882) `109×`, and calls `Check::run(zt)` after `invoke_identified` `109×`. Because each write bumps `archive_revision`—and a resumed/replayed group produces `delta = 0`—inferring "only our book changed" from `archive_revision` deltas alone is **unsound** when an external writer edits concurrently (`A9`).

**Adjudicated design (`A7`–`A10`, `R4`):**
1. **`digest:start` (`earlier::build` + `TreeCache`):**
   - Cache `raw_register: Value` and pre-tokenized catalog entries (`Vec<(address, title_text, Vec<(String, u32)>)>`) inside `TreeCache` by `archive_revision` (`A7`, `A8`).
   - Per group: run `match_register(&raw_register, &text)` in memory (`0` RPCs), and build `Relatedness::from_pretokenized(&tokenized_catalog, &exclude, KEEP)`—skipping the expensive O(chars) Chinese/English tokenization pass across `50k+` cards while preserving **bit-for-bit identical** `df`, `d >= count` universal-term filtering, cosine ties, and `overlap` ordering! (Explicitly check/test whether excluding unfinished anchors inside the `register` add-back loop at `earlier.rs:317` is desired separately—keep existing behavior until intentionally changed.)
2. **`digest:finish` (`group_finish_batch`):**
   - Add `GroupFinishCache` holding `math/units.json`, `coverage::read_owners` (`math/index.json`), and cached raw section texts by section filename; per group, assemble only that group's scoped sections in manifest order and create a fresh `Input` overlay + `source`/`skip` reads for `draft_faults` (`A10`).
   - Drop the unsafe `revision_delta` splicing proposal (`A9`) **and** reject adding a distributed change-log / cross-tree invalidation protocol (`R4`). Instead, target the true server bottleneck in [`E:\zet\src\read.rs:824-852`](file:///E:/zet/src/read.rs#L824-L852): `read::titles` (`export_titles`) currently reads and parses **all `77,322` full card markdown bodies** on every call. Storing pre-parsed `card_title` / `is_restatement` columns in `zt.sqlite3` (or scanning only changed/filtered columns) turns `export_titles` from a `~5s` full-body parse into a fast SQL index scan—accelerating `digest:finish` (`Check::run`), `D1`, and `D2` simultaneously without race-prone client cache splicing.

---

### 2.4 `D4`: `models-fill` (`compiler.rs -BatchesFile` + Python Wrapper)

**Current behavior & catches (`A11`–`A14`):**
- [`compiler.rs:765-769`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L765-L769) excludes `"fill"` from `-BatchesFile`, forcing `cmd_models_fill` into a sequential per-batch PowerShell loop (~`300` subprocesses / 3 waves).
- Four subtle invariants exist in `model-steps.ps1` `'fill'` that a naive in-process port breaks (`A11`–`A14`):
  1. `model_deps_batch` writes `producer` IDs and `header.refs` directly to each batch's `state.json`—an un-reloaded `Compiler` from `step_plan_status` would overwrite them (`A11`).
  2. `model_deps_batch` can return `{unit, error}` with no `ok` field (`finish_batch.rs:956`), which PowerShell's `$row.ok -eq $false` check fails to defer (`A12`).
  3. `step_plan_status` flags `cross_plan_ownership_faults` only in stdout JSON, so `step_apply` otherwise builds conflicting siblings (`A13`).
  4. `zt-model-lib.js:197` (repository workflow) calls `model-steps.ps1 -Step fill` directly (`A14`).

**Adjudicated design (`A11`–`A14`, `R5`):**
1. Add `"fill"` to `run_batches` (`compiler.rs`), including lock-preflight and stale-claim checks:
   - Run `renew_batch` **once** upfront across the wave's `-RenewUnits` (with `7,200s` leases, refusing only on `stale_claim`; no redundant per-batch `hold` loops, `R5`).
   - Per batch (using fresh `Compiler::load` at each stage transition):
     - Run `step_plan_status` (preserving `plan-status.<batch>.json`, `derive`, `review`, and exact conflict-free `planned` model filter `A13`).
     - Run `model_deps_batch` once across surviving `planned` units (require `ok == true && !waiting` and matching claim token before clearing a model to `apply`; defer explicit waiting/error/missing rows `A12`, then **reload** `Compiler` from `state.json` so `model_deps` refs survive `A11`).
     - Run `step_defer` + `step_apply` restricted to the surviving `planned` set, saving per-batch `jobs.<batch>.json` (empty array `[]` when all deferred) and per-model checkpoints immediately even if another batch partially fails (`A14`).
2. Switch [`cmd_models_fill`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3459-L3510) to `_zt_model_batches(args, "fill", ...)` using invocation-unique scratch/batch manifests so overlapping runs cannot collide, and delete Python's per-batch PowerShell loop (`workflow-principles.md` **One structure** rule). Retain `model-steps.ps1 -Step fill` solely for `zt-model-lib.js` direct callers.

---

### 2.5 `D5`: `math-skeleton-apply` (`step_skeleton`)

**Current behavior & catches (`A15`–`A18`):**
- [`step_skeleton`](file:///E:/zet/tools/zt-digest/src/math.rs#L1475-L1534) runs [`calls::run`](file:///E:/zet/tools/zt-digest/src/math.rs#L1058-L1071) per group, executing `480 + ~17` individual `create_successor` MCP calls (~`118s`).
- Real `apply_batch` limits commits to **`1..=64` items and `<= 1 MiB` authored bytes**, and returns committed addresses at **`results[i].result.address`** (not `results[i].address`, `A15`). `next_side_successor` also allocates serially per anchor (`A16`), `recover_allocation` adopts cards without rebuilding `owned-gNN.txt` / `src-gNN.txt` (`A17`), and position-based `op_key`s on a shrunk retry list collide (`A18`).

**Adjudicated design (`A15`–`A18`, `R6`):**
1. Flatten all pending unit `create_successor` calls in exact manifest-group -> `index["units"]` order (preserving `entry` vs `group` anchor selection and duplicate-chapter-anchor refusal, `A16`). Track each item's `group`, `unit_id`, `src`, and **stable `op_key` derived from `(run/index projection_hash, phase, stable unit_index)`** (`A18`) rather than offset in the shrunk `pending` vec.
2. Execute via `apply_batch` in chunks of `<= 64` items / `<= 1 MiB` (`A15`), reading `results[i].result.address` (and verifying count, replay, and address), followed by a separate Theory chunk after `units` addresses resolve (`A16`).
3. Reconcile `owned-gNN.txt` and `src-gNN.txt` atomically (`util::write_atomic`, deduplicated per group while keeping any non-unit lines) from the settled `made` + `units` metadata both after chunk writes and during `recover_allocation` (`A17`)—no external source-sidecar DB needed (`R6`).

---

## 3. Non-Goals & Anti-Overdesign Guardrails

1. **No multi-connection write parallelism:** `zt.edit.lock` serializes writes; concurrent writes amplify `os error 33` spin-waits (`1,470` waits already logged in `D:\zt\zt.log`).
2. **No direct SQLite bypass inside `zt-digest`/`zt-check`:** All reads stay behind `zt mcp` so lock, alias, and projection semantics stay single-sourced.
3. **No fallback switches:** Replace old slow swarm paths directly per [`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md#L35).

---

## 4. Verification Plan (Including Discriminating Resume & Fault Tests)

1. Run `cargo test -p zt`, `cargo test -p zt-check`, `cargo test -p zt-digest`, and Python tests (`test_zt_math_swarm.py`, `test_zt_econ_swarm.py`).
2. Required parity & fault-injection regression cases:
   - **`D1` parity:** `BriefBatchCache` vs uncached `model-context` produces byte-for-byte identical `context.md` across Topic+Lit+`~…` coordinate trees, mixed skips/resumes, and non-math formal models; mid-batch `archive_revision` bump triggers invalidation and clean rebuild.
   - **`D2` parity & concurrency:** `finish-batch -Layer cards -All` (`drain_layer`) matches uncached `cards_finish` fault-for-fault, detects mid-check `archive_revision` bump (`read_view_changed`), and never confuses `Service/Card` identity vs revision.
   - **`D3` parity & resume:** `earlier::build` matches uncached rankings identically including `overlap` tiebreaks under dynamic `unfinished`; **`group_finish` replayed group + concurrent unrelated external write** never leaks stale cross-tree titles.
   - **`D4` mixed batch:** Wave with 1 clean planned model, 1 `cross_plan_ownership_fault`, 1 `model_deps`-released/errored claim, and `model_deps` `header.refs` write-back preserves refs, blocks conflicting `apply`, and saves valid sibling batches cleanly.
   - **`D5` partial crash recovery:** Simulated lost chunk reply + crash between `owned-gNN.txt` and `src-gNN.txt` write recovers exact addresses, non-colliding `op_key`s, and deduplicated logs before writing `units.json`.
3. End-to-end benchmark on an isolated copy of `D:\zt-digest\stein2005real` + `D:\zt-test` measuring wall-clock speedups for `D1`–`D5`.

---

## 5. Risk Register

| Risk | Mitigation |
|---|---|
| `read::tree` vs `export_titles` projection drift for `~…` coordinates | Retain `list_trees({})` for root eligibility/order and verify coordinate tree assignment in parity test (`A1`) |
| `step_apply` overwriting `model_deps` `state.json` `refs` | Reload `Compiler` from disk after `model_deps_batch` (`A11`) |
| `step_skeleton` partial-chunk retry colliding on `item-NNNNNN` `op_key`s | Derive `op_key` from immutable `projection_hash` + `unit` index (`A18`) |
| SQLite migration risk for pre-parsed `card_title`/`restatement` columns (`D3`) | Backfill via `migrations` on DB open and fall back cleanly during migration; validate `export_titles` byte parity |

---

## 6. Astra Audit Summary & Adjudication

**Audit baseline:** Codex `gpt-6.2-astra` (`high` reasoning effort, session `01a24e5c-133b-7d32-a02a-867ff6b01e61`) reviewed the initial proposal against `E:\zet` (`ae6c0f23`) and `zt_digest_swarm_core.py`.

### 6.1 Accepted Findings (`A1`–`A18`)

- **`A1` (`D1`):** Keep `list_trees({})` alongside `export_titles({})` so Connection trees (`~n`) stay excluded and Topic+Lit `models > 0` roots retain exact `address_order`.
- **`A2` (`D1`):** Preserve `~…` bucketing, `40`-line truncation, and never cache a transient failed empty catalogue.
- **`A3` (`D1`):** `get_card` / `get_model` payloads do not return `archive_revision`; use batch `archive_view` bracketing (see `R1`) and keep `stale_claim` checks before `lockcheck::preflight`.
- **`A4` (`D2`):** `finish-batch -Layer cards -All` routes to `drain_layer` (`finish_batch.rs:699`), so `ArchiveCheckCache` must span `finish_batch_cli` into both `drain_layer` and `finish_batch`.
- **`A5` (`D2`):** `Served` carries `revision` (not `identity`); read `archive_identity` from `CardRead` (`get_cards`) and preserve both `cards_result` revision/identity fences.
- **`A6` (`D2`):** Cache archive-wide facts only (`TitleContext`, `literature`, `anchors`, `register_parts`, raw `get_terms`); rebuild `active_lists`, `owners`/`models` (`filed == true`), and consumer lookups per unit.
- **`A7` (`D3`):** `read_register` already filters by `query.text()`; cache raw `get_register` response, not per-group `Register`.
- **`A8` (`D3`):** Fix inverted `!exclude.contains(id)` typo and cache pre-tokenized titles (`TokenizedCatalog`) so dynamic `exclude` yields exact `IDF` and `overlap` parity.
- **`A9` (`D3`):** Expected-`archive_revision`-delta check is unsound under replay + concurrent external write (`delta = 1` false positive); removed in favor of fast SQLite `titles` metadata (`R4`).
- **`A10` (`D3`):** Scope `GroupFinishCache` to `math/index.json` + raw section files, constructing fresh per-group `draft_faults` overlays (`coverage.rs:801`).
- **`A11`–`A14` (`D4`):** Reload `state.json` after `model_deps_batch`, require `ok == true && !waiting`, enforce `cross_plan_ownership_faults` before `step_apply`, use isolated batch manifest files, preserve partial-wave checkpoints, and keep `model-steps.ps1 -Step fill` for `zt-model-lib.js`.
- **`A15`–`A18` (`D5`):** Respect `apply_batch` `64`-item / `1 MiB` limits and `results[i].result.address`; keep flat manifest→unit chunk order, separate Theory step, stable unit-derived `op_key`s, and idempotent `owned-gNN.txt` / `src-gNN.txt` reconciliation.

### 6.2 Refuted Overdesign & Over-Defending Recommendations (`R1`–`R6`)

| ID | Astra Suggestion | Refutation (Why It Is Overdesign / Over-Defending) |
|---|---|---|
| **`R1`** | Bracket *every individual model* (`480×`) with extra `archive_view` reads and change `get_card`/`get_model` RPC schemas to carry `archive_revision`; also pre-build lazy per-section `tables`/`inventory` caches across `step_brief` | `step_brief` runs before any model worker exists (`D:\zt` is idle unless an external job writes). Batch-level `archive_view` bracketing catches any concurrent write cleanly with `1` RPC per batch instead of `480` extra RPCs + cross-crate protocol changes. Furthermore, `stein2005real`'s `480` units are `is_math_unit_structure == true` (`compiler.rs:3271`), so `tables` and `inventory` never run at all—only lazy raw section text caching is warranted. |
| **`R2`** | Deliberately design cache behavior to preserve `context.rs:410`'s silent `.ok().unwrap_or_default()` omission of `block_catalogue` on transient read errors | `context.rs`'s `.ok()` fallback was defensive boilerplate hiding RPC failures, not a feature. Caching valid reads only while letting real `zt` errors retry/surface is simpler and safer than replicating silent empty-catalogue fallback rules. |
| **`R3`** | Worry about caching `I6`'s per-report bigram index in `zt-check/src/core.rs` (`D2`) | `cards:start` took `622s` (`5.71s/unit`) because `check_cards` serialized and parsed `77,322` cards `109×` via `export_titles` (`D:\zt\zt.log` confirms multi-second JSON-RPC reads). In-memory `I6` overlay over local title structs takes milliseconds; building mutable persistent `I6` caches inside `core.rs` adds complexity for near-zero gain. |
| **`R4`** | Add a server-proven contiguous change-log (`applied_ops` revision tracking + filing/promoted/deleted tree splice + cross-tree Register/Term/Model invalidation) for `D3` | Building a miniature MVCC change-feed protocol between `zt` and `zt-check` is severe overdesign for a 109-group step. Indexing `title` and `restatement` on SQLite `cards` inside `zt` accelerates `read::titles` (`export_titles`) at its root (`D:\zt`) with zero distributed cache-splicing state, benefiting `D1`, `D2`, and `D3` together. |
| **`R5`** | Keep per-batch lease renewal / pre-apply `ledger status` loops inside `D4` because upfront renewal might expire or drift | `models` claims carry a **`7,200s` (2-hour) lease** (`model-steps.ps1:232`), while batched Rust `fill` takes `< 60s`. Explicitly checking `model_deps_batch`'s per-unit `ok` + `waiting` + `state` reply catches every `model_deps`-released unit cleanly without adding redundant `hold` / `ledger status` RPC churn. |
| **`R6`** | Persist a new standalone source-metadata artifact / frozen operation-map file beside `units.json` for `step_skeleton` (`D5`) | `step_skeleton` runs once deterministically from immutable `math/index.json` (`projection_hash` + ordered `units`). Each unit's `src` (`sections/<file>:<line>-<end>`) and fixed index (`0..N-1`) are already deterministic in `index.json`—deriving stable `op_key`s from `projection_hash` + unit index and atomically rewriting `owned-gNN.txt`/`src-gNN.txt` requires ~15 lines with zero new state files. |
