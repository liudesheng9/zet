# ZET Automatic Digest Pipeline: Acceleration Proposal & Detailed Design

Owner: Xingtong Chen

**Status:** Proposal & Detailed Design (Read-Only Audit Completed; Ready for Implementation)  
**Empirical Baseline:** `stein2011functional` (*Functional Analysis: Introduction to Further Topics in Analysis*, Stein & Shakarchi, `wid=35363`, `fid=4617`; **5,062** digested Cards in live archive `D:\zt` holding **118,681** total Cards; `zt 0.79.0`, `zt-digest 0.67.3`, HEAD `969f753bfb73c7a89c4d80ac3140e92f1bdc79a1`)  
**Audit Provenance:** Empirical timings, microbenchmarks, `D:\zt\zt.log` telemetry, and critical architectural audit by Antigravity; independent deep codebase, ledger-SQLite, bug, and complexity audit by **GPT-6.3-Astra** (Codex, `high` reasoning effort, session `01a271a5-09cd-7442-abe4-a6d5a0199784`), followed by line-by-line code verification and explicit refutation of over-designing, over-defining, and over-defending elements.

---

## 1. Executive Summary

During the 20.8-hour (`74,810.7 s`) `/zt-math-digest-swarm` run on `stein2011functional`, the **deterministic, non-LLM ("automatic") pipeline** accounted for **110 background commands totaling 26,761 s (446.0 min / 7.43 hours)** — roughly **36% of total wall-clock time**.

Both our independent profiling and GPT-6.3-Astra's forensic codebase audit converge on the same core diagnosis: **Rust is not slow; the pipeline repeatedly asks Rust to recompute the same archive-scale and tree-scale data structures from scratch across subprocess boundaries, unbatched single-item RPCs, and over-defensive re-verification loops.** Specifically, five structural pathologies account for over 80% of all automatic time:

1. **Per-subprocess `zt status` tax (11.3–19.0 s per cold start) multiplied by PowerShell `foreach` loops:** Every cold `zt-digest` process runs `zt status` (`zt.rs:176` → `zt-check/src/mcp.rs:166–206`), which invokes `coord::check()` (`src/coord.rs:994–1089`) and scans all 118,681 Cards with `PRAGMA foreign_key_check` plus full tree-shape reconstructions. `math-steps.ps1` spawns 395 + 201 = **596** separate `zt-digest ledger done` processes in a loop, spending **~78 minutes** in cold-start/re-parse overhead for just **121 seconds** of real post-renewal ledger work.
2. **Repeated whole-archive and whole-tree reconstructions inside `zt`:** `figures -Apply` fires 14 archive-wide `search_cards` calls (`figures.rs:819–826`), each executing `Snapshot::read(&root)` (`src/mcp.rs:628`) over all 118,681 Cards (**1.66M Card-row loads** -> 622+ s of 100% CPU in one MCP process). `models:fill` calls `get_tree` per model ($O(UB_0 + pU^2)$) and calls `list_coordinates(card_id)` after **every single one of 2,157 part placements** (`compiler.rs:2885` → `src/connection.rs:3965`), reconstructing the growing 5,062-Card tree shape 2,157 times!
3. **Unbatched single-item writes & repeated full-state disk flushes:** `models:fill` executes 2,157 individual writes (triggering 6,471 full `state.json` disk writes and repeated `apply_batch(preview: true)` whole-archive deferred FK scans via `src/coord.rs:634–650`) instead of batching all parts of one model into a single `apply_batch` using `@@client_ref`.
4. **Redundant `get_model` / `get_card` graph expansions and back-to-back double evaluation:** `math-check` issues 408 `get_model` + 408 `get_card` calls (each pulling 205–1,942 Cards via 2-hop citers and theory scans in `src/read.rs:459–552`), and then `ledger.rs:3809` executes the entire 817-RPC check **a second time back-to-back** against the exact same SQLite revision (burning 6.2 min × 2 per run × 2 runs).
5. **Memory duplication in `prepare-link`:** `card/relatedness.rs` already has a sparse inverted index, but holds up to 12 overlapping heap representations of 118,681 Cards (~9.52M owned-`String` postings), triggering 25.7 MB Rust OOM failures (`task-8243`).

In addition, the audit uncovered **1 P0 data-integrity bug** (594/596 math completion evidence files overwritten on disk by hardcoded paths `math/completion-boundary.json` and `math/completion-proof.json` in `ledger.rs:3619, 3777`), **7 P1 correctness/concurrency/recovery bugs**, and **10 P2 reliability hazards**.

### Why Our Finalized Design Cuts Automatic Time to ~65–105 min (vs. Astra's Conservative 179–270 min)

GPT-6.3-Astra's audit was forensically rigorous on root causes and bugs, but **overly conservative and over-defensive in several design choices** (retaining double-execution of `math-check`, adding a new `resolve_cards` MCP tool, keeping full-archive `PRAGMA foreign_key_check` on rolled-back previews, proposing a schema v3 ledger migration for 140 ms of savings, and building a 13-field telemetry schema + 14-scenario fault harness). After explicitly refuting those 7 over-designs (§5) and exploiting native `apply_batch` + single-transaction tree-scoped `get_tree_models`:

| Metric | Measured Baseline (`stein2011functional`) | Astra's Conservative Projection | **Finalized Design Target** |
|---|---:|---:|---:|
| Total automatic command time | **446.0 min (7.43 h)** | 179–270 min (central 220 min) | **65–105 min (central ~82 min)** |
| Automatic speedup factor | 1.0× | 1.65×–2.49× | **4.2×–6.9× (central ~5.4×)** |
| Automatic time saved | 0 | 176–267 min (2.9–4.5 h) | **341–381 min (5.7–6.4 h)** |
| Projected total run wall time (LLM unchanged) | 20.8 h | 16.4–17.9 h | **14.4–15.1 h** |
| Peak `prepare-link` RAM (119k Cards) | OOM (crash) | ≥60% reduction | **≥75% reduction (<250 MiB, zero OOM)** |

---

## 2. Empirical Performance Baseline (`stein2011functional`)

### 2.1 Measured Automatic Bottlenecks (Ranked by Wall-Clock Cost)

Extracted from `D:\zt-digest\stein2011functional\run-report.json`, the full conversation transcript (`transcript.jsonl`), background task logs (`task-*.log`), and ledger SQLite event timestamps (`D:\zt-digest\stein2011functional\ledger.sqlite3`, 21.38 MB, 1,594 units, 17,519 events):

| Rank | Automatic Stage / Procedure | Measured Time | Share of Auto (446.0m) | Share of Total (20.8h) | Empirical Workload & Scaling Signature | Representative Task IDs |
|---:|---|---:|---:|---:|---|---|
| 1 | `math-boundary-settle` + `math-boundary-apply` (Step 3e) | **83.9 min** (5,035 s) | 18.8% | 6.7% | `boundary-settle` 395 units = **63.4 m** (`9.6 s/unit` wall vs `76 ms` median post-renewal work); `boundary-apply` 1,164 Cards = **10.8 m**; repair settle (18 Cards / 9 units) = **9.7 m** | `task-7902` (3,805 s), `task-7806` (647 s), `task-7961` (583 s) |
| 2 | `models:fill` (Step 3c, 5 batches = 400 units) | **75.9 min** (4,558 s) | 17.0% | 6.1% | 2,157 part placements (2,135 `create_successor` + 22 `insert_card`); **superlinear growth**: B1[88u] 11.9m → B2[96u] 13.1m → B3[96u] 19.4m → B4[64u] 13.2m → **B5[56u] 18.4m** | 5 `models:fill` batch tasks |
| 3 | `models:start` + `models:brief` (Step 3c, 5 batches) | **52.4 min** (3,144 s) | 11.7% | 4.2% | 20 claim processes, 592 claims, 192 reclaims; **superlinear growth**: 4.2m → 10.0m → 13.1m → 11.5m → **13.6m** | 5 `models:start/brief` tasks |
| 4 | `step6-finish` (`finalize-final` + `math-check` + `cleanup` + `verify`) | **40.2 min** (2,413 s) | 9.0% | 3.2% | 2 runs: Run 1 failed on 152 M21 blockers (19.0m / 1,139s); Run 2 passed (21.2m / 1,274s). `math-check` ~6.2m × 2 per run + final global audit 4.75m (285s) | `task-9460` (1,139 s), `task-9525` (1,274 s) |
| 5 | `math-proof-apply` + `math-proof-repair` (Step 3f) | **38.4 min** (2,305 s) | 8.6% | 3.1% | `proof-apply` (31 fixes + settle 201 units) = **31.2 m** (drain = 23.8m vs 86s real work); `proof-repair` with **`repair=0`** still burned **7.2 m** (432 s)! | `task-8046` (1,873 s), `task-8041` (432 s) |
| 6 | `models:review-audit` + `models:split` (Step 3c) | **~27.5 min** (25–30m) | 6.2% | 2.2% | 3.3–4.2m per call even for **3–10 verdicts** (`task-6416` = 3m56s for 3 verdicts), yet adjacent manifest timestamps are only 5–9s apart | `task-6416` (236 s) & wave tasks |
| 7 | `models:close` + `models:finish-batch` (Step 3c, 5 batches) | **25.7 min** (1,540 s) | 5.8% | 2.1% | 4.3–5.7m per batch; repeated `refresh_shared()` + `snapshot_structures()` + `model_evidence()` rereads | 5 `models:close/finish` tasks |
| 8 | `step5c-finish` (`figures -Apply`) + `step5d-bridge-start` | **17.7 min** (1,061 s) | 4.0% | 1.4% | 33 Cards / 58 figure attachments; single `zt mcp --scope literature` burned **622+ s of 100% CPU** on 14 whole-archive `search_cards` calls | `task-9400` (1,061 s) |
| 9 | `step4b` (`prepare-link` ×2 + `link/cited/term-cards:finish`) | **10.8 min** (650 s) | 2.4% | 0.9% | `task-8243` crashed at 2m12s with **Rust OOM** (`memory allocation of 25690128 bytes failed`) over 118.7k Cards | `task-8243`, `8257`, `8268`, `8412`, `9246` |
| 10 | `step5d-bridge-apply` + `step5d-term-link` + `step6-plan` | **10.3 min** (619 s) | 2.3% | 0.8% | Scheduling audit alone = 318 s (5.3m); repeated global title/tree reads | `task-9454` (619 s) |
| 11 | `step4a-apply` + `step4a-finish` (`cards-book`) | **7.9 min** (471 s) | 1.8% | 0.6% | Repeated before/after audits + individual Card reads | `task-8203` (348 s), `task-8237` (123 s) |
| 12 | `tail-lists` (Step 6.5) | **7.5 min** (453 s) | 1.7% | 0.6% | Moving just 2 subtrees (`1|c`→`49`, `1|b`→`50`) + mandatory post-move `math-check` | `task-9538` (453 s) |
| 13 | `digest:finish` (Step 2, 48 groups) | **5.4 min** (326 s) | 1.2% | 0.4% | Per-group validation, coverage, preview, identified writes, readback | `task-1065` (326 s) |
| 14 | `step5a-start` (`organize` survey) | **4.6 min** (277 s) | 1.0% | 0.4% | Invokes full audit with model checks enabled + Topic pairwise duplicate scan | `task-9285` (277 s) |
| — | Other automatic commands (prep, index, small retries, term/cited starts) | **37.8 min** (2,268 s) | 8.5% | 3.0% | Scattered cold-start & bookkeeping commands across remaining 50+ tasks | Misc tasks |
| **Σ** | **All Automatic Pipeline Commands (110 tasks)** | **446.0 min** (26,761 s) | **100.0%** | **35.8%** | **118,681 archive Cards; 5,062 Stein Cards; 400 units; 8 theories; 2,157 parts** | — |

### 2.2 Live Microbenchmarks & Server-Side Telemetry (`D:\zt`, 118,681 Cards)

Live measurements on the exact host machine (`D:\zt\zt.sqlite3` at revision `266839`, 118,681 Cards, 0 active locks):

| Operation | Measured Wall Time | Server-Side Execution (`D:\zt\zt.log`) | Breakdown & Implication |
|---|---:|---:|---|
| `zt status` (ordinary, 0 locks) | **11.3 s – 19.0 s** | N/A (CLI) | Prints `locks: 0 ... integrity ok` immediately, then stalls **11–18 s** inside `coordinate_status_line()` (`coord::check()`)! |
| Cold `zt-digest call` `get_cards(1 card, full)` | **22,551 ms** | **638 ms** (`ctx=215`) | **~21.9 s (97.2%)** is cold startup (`zt status` + `zt mcp` spawn + init)! |
| Cold `zt-digest call` `get_model(1 head)` | **8,651 ms** | **471 ms** (`ctx=215`) | **~8.2 s (94.6%)** is cold startup overhead. |
| `zt-digest ledger status -Layer math-check` | **2,399 ms** | N/A (ledger) | Does not call `zt`; spends ~2.4 s in `verify_schema_version()` + full-run `status_coverage_faults()` + `emission_faults()`. |
| `D:\zt\zt.log` large-context `get_card` ($\ge 200$ ctx) | — | **388.5 s** (401 calls) | Avg 969 ms, max **4,311 ms**, max `context_cards=1,942` (excludes `<200` ctx calls!). |
| `D:\zt\zt.log` large-context `get_model` ($\ge 200$ ctx) | — | **353.4 s** (294 calls) | Avg 1,202 ms, max **4,407 ms**, max `context_cards=1,150`. |
| `D:\zt\zt.log` slow `apply_batch` edit locks | — | **179.4 s** (22 logged) | Avg 8,156 ms held, max **15,398 ms**; total queue wait 11.7 s. |

### 2.3 Astra's Ledger Event Reconstruction (Smoking Gun for Settlement Overhead)

GPT-6.3-Astra queried a read-only in-memory copy of `D:\zt-digest\stein2011functional\ledger.sqlite3` (`PRAGMA quick_check = ok`) and measured the actual time between each unit's final heartbeat renewal and its `completed` event:

| Settlement Drain | Total Wall Interval | Summed Post-Renewal Work | Median Per-Unit Work | Overhead Ratio |
|---|---:|---:|---:|---:|
| First boundary drain (395 outcomes: 386 done, 9 fault) | **3,231.7 s (53.9 min)** | **~35 s** | **76 ms** | **~92× overhead!** |
| Boundary repair drain (9 completions) | **60.9 s** | ~0.6 s | 71 ms | **~95× overhead** (plus ~522 s in preceding evidence prep!) |
| Proof drain (201 completions) | **1,426.8 s (23.8 min)** | **~86 s** | **424 ms** | **~16.6× overhead!** |
| First `math-check` claim → completion (ledger second pass) | **372.7 s (6.2 min)** | — | — | Exact duplicate of preceding `math-steps.ps1` run |
| Second `math-check` claim → completion (ledger second pass) | **370.1 s (6.2 min)** | — | — | Exact duplicate of preceding `math-steps.ps1` run |

---

## 3. Deep Root-Cause Anatomy (Code-Verified)

Notation: $N = 118{,}681$ (all archive Cards), $B = 5{,}062$ (Cards in current book), $E$ (archive links), $U = 400$ (math units; $408$ heads including 8 theories), $P = 2{,}157$ (model parts), $C = 1{,}201$ (boundary candidates), $V = 1{,}079$ (proof verdicts), $T$ (total archive text bytes).

### 3.1 `zt status` Startup Tax (`11.3–19.0 s` × Hundreds of Subprocesses)

- **Call chain:** `tools/zt-digest/src/zt.rs:152–185` (`start_with()` on thread-local pool miss) → `zt_check::mcp::ensure_service()` (`tools/zt-check/src/mcp.rs:350–371`) → `observe_service()` (`166–206`) spawns `zt status` → `src/main.rs:1791–1842` (`cmd_status()`).
- **What `cmd_status()` actually does:**
  1. `running_service(&root)` (`src/main.rs:749–755`): fast daemon liveness check (milliseconds).
  2. `archive_facts(&root)` (`1452–1469`): 2 `metadata` lookups (milliseconds).
  3. `card_counts(&root)` (`src/archive.rs:946–970`): 3 separate `SELECT COUNT(*)` queries across `cards` (`total`, `is_topic=1`, `is_lit=1`).
  4. `read_lock_status(&root)` (`src/main.rs:1883–1887` → `src/tree_lock.rs:3500–3548`): returns early when 0 locks exist, but loads **all** archive Cards (`stored_cards()`, $O(T + N \log N)$) whenever ≥1 Tree Lock is active!
  5. **`coordinate_status_line(&root)` (`src/main.rs:1858–1880` → `src/coord.rs:994–1089`, `coord::check()`):** **Unconditionally runs on EVERY `zt status`!** It executes two full `cards ↔ card_identity` LEFT JOINs, a 3-table filing join, **`PRAGMA foreign_key_check`** across the entire 118,681-Card DB, builds a full live filing-coordinate map, enumerates **every tree in the archive**, calls `load_tree_shape()` for every tree, and validates every derived path string against stored home addresses!
- **Verified live proof:** Running `zt status` directly on `D:\zt` (0 locks) printed `locks: 0 trees, 0 cards, 0 pinned targets; integrity ok` almost instantly, then stalled **~18 seconds** before printing `coordinates: ok` (total 19 s).
- **Clarification (verified by Astra):** Ordinary `zt status` does **not** run full link-index reconciliation (that lives behind `zt status --check-links`, `src/main.rs:109`). The culprit is `coord::check()` (and `tree_lock::check()` when locks are active).

### 3.2 `figures -Apply` (`622+ s` of 100% CPU Inside One `zt mcp` Process)

- **Exact root cause (`tools/zt-digest/src/figures.rs:812–859`):**
  1. For each distinct printed figure label (`stein2011functional` has 7 distinct printed labels across 26 figures), `figures.rs:819–822` queues **2 archive-wide `search_cards` calls** (`"图 {label}"`, `"图{label}"` — **14 calls**).
  2. In `src/mcp.rs:626–640`, EVERY `search_cards` call executes **`let snapshot = Snapshot::read(&root)?;`** (`src/ops.rs:2093–2117`), which loads **all 118,681 Cards**, parses every Card's Markdown + links, loads all locks/aliases/filings/styles, builds the full graph, and runs lexical matching!
  3. **Work performed:** $14 \times 118{,}681 = \mathbf{1{,}661{,}534}$ **Card-row loads and full Markdown parses** just to find 33 Cards inside a 5,062-Card book!
  4. **Late filtering + correctness hazard (`figures.rs:840–858`):** Each `search_cards` caps at `limit: 200` globally across all books. Generic labels like `图 1` or `图 2` match hundreds of other books first (truncating Stein hits!), and `figures.rs:845` sends individual **full** `get_card` requests for all returned candidates before finally discarding non-Stein Cards at line 854!
  5. **Fake write batching (`figures.rs:697–704, 888–897`):** `write_batch()` delegates to `calls::run()` (`calls.rs:336–368`), which sends **individual standalone `edit_card` requests** instead of `apply_batch`.
  6. **Redundant post-read (`figures.rs:907–913`):** Immediately after editing, it calls `get_tree` + 26 chunks of `get_cards(view: "text")` to read all 5,062 book Cards — the exact single read that should have been done *first* instead of the 14 global `search_cards` calls!
- **Complexity:** Current $O(Q(T + N\log N + E) + H \cdot R_{\text{full}} + W)$ → Proposed $O(T_{\text{book}} + W_{\text{batch}})$ (from ~10.4 min to **<15 s**).

### 3.3 `math-boundary-settle` (63.4 m) & `math-proof-apply` (31.2 m)

Four stacked amplification layers:

1. **PowerShell per-unit subprocess loop (`scripts/book-digest/math-steps.ps1:117–160`):** `Settle()` claims pages of 16 units (`ledger next -Take 16`) and spawns a fresh `zt-digest ledger done` subprocess **for every single unit** — 395× for boundary + 201× for proof + 9× for repair = **605 cold processes**.
2. **Repeated `Prepared::open()` file-hashing (`tools/zt-digest/src/ledger.rs:520–706`):** Every cold `ledger done` re-reads and canonicalizes the manifest, re-hashes up to 8 categories of staging artifacts via `check_file()` (`435–443`), starts `zt` (paying the `zt status` tax), verifies archive identity, and reads the Literature root + group anchors.
3. **Per-unit full-file JSON re-parsing & $O(U \cdot C)$ filtering (`ledger.rs:3392–3619`, `3626–3777`):** Each of the 395 `boundary_finish()` calls re-parses the entire `settled.json`, scans all 1,201 candidates linearly, reconstructs rename maps, rereads surviving Cards, and opens a fresh ledger writer transaction. Each of the 201 `proof_finish()` calls calls `get_model` individually and re-parses `applied.json`.
4. **Compiler-side quadratic lookup + 1,201 individual full `get_card` calls (`tools/zt-digest/src/math.rs:2259–2268`):**
   - `step_boundary_settle()` emits **1,201 individual full `get_card`** RPCs (not batched `get_cards(view: "text")`), then runs `cards.iter().find(|c| eq(&field(c, "address"), &at))` inside a loop over all 1,201 candidates ($O(C^2) \approx 1.44\text{M}$ comparisons, plus nested review/partner scans at `2221–2248`).

### 3.4 `models:fill` (75.9 m, Superlinear Across Batches 1→5)

Verified directly in `tools/zt-digest/src/model/compiler.rs` and `src/connection.rs`:

1. **Per-part full tree-shape reconstruction (`compiler.rs:2879–2889` → `src/connection.rs:3945–3968`):** After **every single one of 2,157 part creations**, `finish_part_op()` (`2778`) calls `receipt_card_address(model, card_id)` → MCP `list_coordinates(card_id)`. Inside `zt`, `list_coordinates()` calls `shape_of(conn, &host.0)` (`src/connection.rs:3965`) → `coord::load_tree_shape()`, reconstructing the **entire growing 5,062-Card Stein coordinate tree** 2,157 times! As the tree grows from ~2,500 to 5,062 Cards across Batches 1→5, this is pure $O(P \cdot B)$ (~8M+ coordinate rows loaded and tree-shaped) — explaining the superlinear growth from 11.9m (Batch 1, 88u) to **18.4m (Batch 5, only 56u)**!
2. **Unconditional whole-tree read per model (`compiler.rs:4643` → `2666–2668`):** `build_model()` calls `self.tree_addresses(model)` → `get_tree` on **every** model even when the model is brand-new and has zero prior placement IDs to recover: $\sum_{i=1}^U B_i = O(U B_0 + p U^2)$.
3. **Single-part transactions + 3× full `state.json` rewrites per part (`compiler.rs:2753–2818`):** Each of 2,157 parts calls `save_state()` **three times** (lines `2760`, `2816`, `2785` = **6,471 full JSON serializations + atomic disk rewrites**).
4. **Unconditional `preview_part_replay()` on fresh multi-item writes (`compiler.rs:2796–2800` → `src/coord.rs:630–650`):** Whenever `requests.len() > 1` (any guarded placement), `part_op_receipt()` runs `apply_batch(preview: true)` *before* the real write even on a brand-new unseen op. Every `preview: true` runs `verify_deferred_fks_in_preview()` (`src/coord.rs:634–650`), calling `pragma_foreign_key_check(?1)` across every table in `COORDINATE_TABLES` + `card_style::TABLES` (118,681 rows each!).
5. **Repeated `get_model` / `get_card` reads (`compiler.rs:4357, 4569, 4814, 6074`):** Each model head is reconstructed 3–4 times across preflight, build, readback, and status.

### 3.5 `models:start` / `models:brief` (52.4 m), `models:close` (25.7 m), `review-audit` / `split` (27.5 m)

- **`models:start` (`model-steps.ps1:227–241`, `model/list.rs:80–107`):** `_claim_model_batches()` in `zt_digest_swarm_core.py:3365–3434` invoked `model-steps.ps1 start` **20 times**. Each invocation ran `list-models -All` (`list_trees` + `get_tree` + sequential `get_model` for **every** math head in the book — up to 408 `get_model` RPCs!) just to claim 16–24 ready units from the ledger! As more models accumulated parts, `list-models -All` scaled superlinearly (`4.2m → 13.6m`).
- **`models:brief` (`compiler.rs:4014`, `model/context.rs:423–439`):** Despite `BriefBatchCache`, fresh briefs still fire duplicate `get_model` + full `get_card` per head.
- **`models:close` (`compiler.rs:6139–6146, 6268–6287, 6384, 6632–6635`, `ledger.rs:16342–16500`):** Runs `refresh_shared()`, `snapshot_structures()`, per-model `get_model`, report pass, and `model_evidence()` sequentially — 4–5 overlapping full passes over the same models.
- **`review-audit` & `split` (`compiler.rs:5517–5530, 5620–6007`):** Astra's timestamp forensics proved the actual `review-audit` → `split` parser transition took only **5–9 seconds**, whereas the outer commands took **3.3–4.2 minutes** due to cold-start `zt status`, `Prepared::open()`, and unconditional `refresh_shared()` (`compiler.rs:5999`) re-reading every model head in the batch even on fix-only rounds with zero splits!

### 3.6 `step6-finish` & `math-check` (`40.2 m` Across 2 Runs)

1. **Per-head 2-hop graph explosion (`src/read.rs:459–552`):** `math.rs:3297–3436` (`check_value()`) sends **408 `get_model` + 408 `get_card` = 816 full reads** sequentially. Inside `zt`, `context_with_cards()` expands 2-hop incoming citers (`515–532`) and queries `theories(unit)` for every unit in scope (`533–541`), pulling **205–1,942 Cards** into a fresh `Snapshot::from_cards_aliased()` per call (`D:\zt\zt.log` confirms `350–4,407 ms` per call; ~285,000 redundant Card parses for a 5,062-Card book!).
2. **Back-to-back double execution (`math-steps.ps1:320–331` + `ledger.rs:3809`):** `math-steps.ps1` runs `check_value()` (~6.2 min), writes JSON, and immediately invokes `ledger done` → `math_check_finish()` (`ledger.rs:3783–3839`), which runs `check_value()` **all over again** (~6.2 min) against the exact same SQLite revision!
3. **Global final audit (`finalize.rs:1595–1648`, `audit.rs:313–414`):** `audit::run_rereading()` reads all 118,681 graph Cards across both workspaces (`285 s` = 4.75 min in final audit; `318 s` = 5.3 min in scheduling audit).
4. **Quadratic exercise matching (`math.rs:363–444`):** `exercise_faults()` linearly scans all chapter Cards for every printed exercise ($O(e \cdot b)$) and repeatedly walks tree/group projections (`3368–3423`).

### 3.7 `math-proof-repair` (7.2 m with `repair=0`) & `math-boundary-apply` (10.8 m)

- **`math-proof-repair` (`math-steps.ps1:299–307`):** Unconditionally runs `Math 'proof-apply'` *before* `Math 'proof-repair'`. Even when `repair=0`, `step_proof_apply()` (`math.rs:2431–2614`) issues **1,079 individual full `get_card` calls** (one per reviewed address, including `ok` verdicts) — and then the coordinator runs `proof-apply` a *second* time before final settlement!
- **`math-boundary-apply` (`math.rs:2048–2144`):** Calls unbatched `self.write_one("create_successor", ...)` (`2096`) 1,164 times via `calls::run()`, then issues **1,452 individual full `get_card` reads** (`2118–2120`, reading both the unit Card and the just-created candidate Card for each of 726 supplied parts without deduplicating repeated unit heads!).

### 3.8 `prepare-link` Memory Duplication & Rust OOM (`card/relatedness.rs:60–196`)

- **Important correction (verified by Astra & code read):** `card/relatedness.rs` **already uses a sparse inverted index (`postings`) and partial top-k selection (`score_scored()`, `164–196`)** — there is no $O(N^2)$ dense similarity matrix.
- **Actual OOM cause:** `prepare.rs:1218–1350` and `relatedness.rs:60–157` hold **12 simultaneous redundant heap representations** across all 118,681 Cards: tree JSON, address Vec, full Card JSON, gap facts, candidate metadata, concatenated texts, `tokenized`, cloned `raw` (`110–123`), `vectors: HashMap<String, Vec<(String, f64)>>`, `lookup: HashMap<String, HashMap<String, f64>>`, `postings: HashMap<String, Vec<String>>`, and `termsets: HashMap<String, Vec<String>>`. At $N=118{,}681$ and $K=80$ terms/doc, `postings` alone holds up to **9.52 million owned `String` heap allocations**, plus millions of HashMap buckets — easily exhausting RAM and crashing (`memory allocation of 25690128 bytes failed`, `task-8243`).

### 3.9 `ledger status` (2.4 s) & Core `zt` Read/Write Hotspots

- **`ledger status -Layer math-check` (`ledger.rs:7487–7795`):** Does NOT call `zt`. Instead it runs full `verify_schema_version()` (`976–1113`, including `PRAGMA foreign_key_check` and trigger SQL checks), loads & JSON-parses unit rows, and unconditionally runs `status_coverage_faults()` (`7691–7717`) + `emission_faults()` (`10748+`) across the **entire run** even when `-Layer` only asked for one layer!
- **Core `zt` `Scope::children()` (`src/read.rs:279–302`):** Runs `SELECT location FROM cards WHERE location>=?1 AND location<?2` (fetching **all descendants**, not just immediate children) and filters in Rust — quadratic on deep trees even though `coordinates_by_parent` already exists (`src/coord.rs:367–388`).
- **Core `zt` reverse-link refresh (`src/link_index.rs:399–420, 504–568`):** Already incremental (does NOT reparse all 118k Cards when index is ready), but standalone unbatched writes pay one transaction + reverse-link refresh per Card instead of coalescing targets across an `apply_batch`.
- **`tail-lists` (7.5 m, `task-9538`):** Structural moves in `src/tree_ops.rs` are already tree-scoped; the majority of the 7.5 m was the mandatory post-move `math-check` (816 full reads), not the two DB subtree moves.

---

## 4. Verified Bugs & Logical Inconsistencies Catalog

Every bug below has been independently verified against exact file lines in `E:\zet` and/or retained `D:\zt-digest\stein2011functional` artifacts.

### 4.1 P0 — Critical Integrity Bug

| ID | Location | Verified Failure Mode & Evidence | Required Minimal Fix |
|---|---|---|---|
| **BUG-01 (P0)** | `tools/zt-digest/src/ledger.rs:3619` (`boundary_finish`), `3777` (`proof_finish`), `2922–2971` (`math_record`) | **Overwritten immutable completion evidence:** Every boundary unit passes the hardcoded path `"math/completion-boundary.json"` and every proof unit passes `"math/completion-proof.json"` to `publish()`. In `stein2011functional`, **394 of 395 boundary** and **200 of 201 proof** completion records (**594 total**) point to files whose on-disk SHA-256 no longer matches the recorded hash! (Same overwrite affects `audit/book@3` vs `audit/book@4` sharing `finalize/final-audit/audit.json`.) Astra verified in-memory that all 596 original documents reconstruct bit-for-bit from ledger `result_json` + rename logs and match their stored SHA-256 hashes (no Card bodies were lost). | Write content-addressed immutable paths: `math/completions/<layer>/<sha256-prefix>-<unit-slug>.json` (and `finalize/audits/<rev>-<sha256-prefix>.json`). Provide a verified read-only-safe recovery command that reconstructs missing files from `result_json`, asserts SHA-256 equality, writes immutable artifacts, and records explicit provenance. |

### 4.2 P1 — High-Priority Correctness, Recovery & Concurrency Bugs

| ID | Location | Verified Failure Mode & Evidence | Required Minimal Fix |
|---|---|---|---|
| **BUG-02 (P1)** | `scripts/book-digest/math-steps.ps1:122` vs `157` | **Settlement pagination premature-exit bug:** Line 122 claims `-Take 16`, while line 157 checks `if (-not $fresh -and $page.Count -lt 64) { break }`. Because `16 < 64` is always true, a full page of 16 already-seen retryable units terminates the drain loop even when unseen ready units sit behind them. | Set `$pageSize = 16` in both places (short term); eliminate the PowerShell loop entirely via native `math-settle` that passes an `exclude_ids` set in-process so seen units are never re-claimed in the same drain. |
| **BUG-03 (P1)** | `tools/zt-digest/src/math.rs:2070–2144` (`step_boundary_apply`) | **Non-idempotent boundary creation:** Creates up to 1,164 Cards via un-keyed `calls::run()` and only saves `state.json` after finishing batches. A mid-run crash strands created Cards and causes retries to allocate duplicate Cards or overwrite recorded candidate lists. | Freeze deterministic `op_key` plan before writing, execute via identified `apply_batch`, persist receipts per batch chunk, and reconcile committed `op_key` receipts before creating anything new. |
| **BUG-04 (P1)** | `tools/zt-digest/src/math.rs:2273–2276` (`step_boundary_settle`) | **Destructive retry deletes rename journal:** `if ps::exists(&moves_log) { std::fs::remove_file(&moves_log)?; }` wipes `settle-moves.jsonl` at the start of `step_boundary_settle()`. If a prior attempt committed some Side-successor deletions (renumbering siblings) and crashed before writing `settled.json`, retrying destroys the rename history needed to resolve candidate addresses. | Never delete `settle-moves.jsonl` on retry; use an append-only attempt-tagged journal and compose rename maps chronologically on resume. |
| **BUG-05 (P1)** | `tools/zt-digest/src/math.rs:2577` (`step_proof_apply`) | **Unguarded read-modify-write (TOCTOU overwrite):** Reads and fingerprints the Card at `2501–2513`, then writes `{"tool":"edit_card","arguments":{"at":address,"body":new}}` at `2577` **without `base` or `base_fingerprint`**. Any intervening edit is silently overwritten. (Audit `compiler.rs:5498–5508` and `6268–6286` for the same pattern.) | Switch to identified `apply_batch` edits carrying `base_fingerprint` (or pass original `text` as `base` in standalone edits). |
| **BUG-06 (P1)** | `tools/zt-digest/src/lockcheck.rs:105–123` (`lock_of` / `preflight`) | **Fail-open Tree Lock preflight:** Returns `Ok(None)` (unlocked) on any MCP reply error or malformed JSON, allowing mutation workflows to prepare and stage work against a locked or unreachable archive (archive-side write lock still blocks commits, wasting compute). A strict fail-closed `preflight_strict()` already exists at `129–203`! | Replace all mutation-workflow calls to `lockcheck::preflight()` with `lockcheck::preflight_strict()`, failing closed on transport/parse errors and emitting typed `card_locked` on locked trees. |
| **BUG-07 (P1)** | `tools/zt-digest/src/math.rs:3297–3559` (`check_value`) | **Unfenced multi-revision read skew in `math-check`:** Executes 817+ separate MCP reads across `get_tree`, `get_model`, and `get_card` without verifying a single constant `(archive_id, archive_revision)` across all reads (only the exercise slice at `3402–3415` checks revisions), and omits `archive_revision` from the output report (`3551–3559`). | Bind the entire evaluation to one `(archive_id, archive_revision)` (naturally guaranteed by single-tx `get_tree_models` + revision-checked `cards_with_identity`), retry on drift, and record both fields in the report. |
| **BUG-08 (P1)** | `tools/zt-digest/src/math.rs:363–369, 409–410, 411–444` (`title_label` & `exercise_faults`) | **M21 title grammar mismatch + non-consecutive `dedup()` bug:** `title_label()` rejects chapter-qualified titles like `习题 1（2）：...` and `第 10 节问题 1*：...` (causing 152 false-positive M21 blockers and 80 manual title rewrites on `stein2011functional`), while `chapters.dedup()` at line `410` only removes *consecutive* duplicates instead of unique chapters. | Replace `chapters.dedup()` with a `BTreeSet`/insertion-order unique set; introduce one shared canonical label parser accepting chapter-qualified display forms disambiguated via existing `card_source_spans()` (`math.rs:370–402`), and align writer prompt templates with `math/source.rs`. |

### 4.3 P2 — Medium-Priority Reliability & Correctness Hazards

| ID | Location | Hazard | Minimal Fix |
|---|---|---|---|
| **BUG-09** | `tools/zt-digest/src/figures.rs:819–855` | Global `limit: 200` on `search_cards` lets other books' `图 1` / `图 2` displace and silently drop Stein figures. | Eliminated automatically by book-local scanning (§6.6). |
| **BUG-10** | `tools/zt-digest/src/model.rs:51–67` | Non-object MCP replies are silently skipped from the returned `Vec`, shifting positional alignment for callers. | Return `Result<Vec<Value>>` requiring 1:1 response cardinality. |
| **BUG-11** | `tools/zt-digest/src/math.rs:2262–2267` | Missing Card in linear `.find()` silently inserts `Value::Null` fingerprint instead of failing. | Index by address in `HashMap` and bail on missing/duplicate candidate. |
| **BUG-12** | `tools/zt-digest/src/zt.rs:29–65` | Thread-local pool key omits `archive_id` and recomputes key on `Drop` from mutable env vars. | Store immutable `(scope_mode, edit_patience, archive_id)` key at client creation. |
| **BUG-13** | `scripts/book-digest/math-steps.ps1:325–328` | Dereferences `math-check` status JSON without checking `$LASTEXITCODE` or response shape. | Check exit code and explicit JSON shape before branching. |
| **BUG-14** | `tools/zt-digest/src/ledger.rs:856–865` | Oversized-WAL checkpoint errors are silently discarded. | Keep nonblocking behavior, log warning + checkpoint frame stats. |
| **BUG-15** | `tools/zt-digest/src/model/compiler.rs:5999, 6268–6287` | `step_split()` calls `refresh_shared()` unconditionally on fix-only rounds with 0 splits. | Only refresh shared references when a split/structural change occurred. |
| **BUG-16** | `src/archive.rs:951–963` | Failed `COUNT(*)` queries collapse to `0` via `.unwrap_or(0)` in `card_counts()`. | Propagate `Result` and print `unavailable` on DB error (consistent with `locks:`/`coordinates:`). |
| **BUG-17** | `tools/zt-digest/src/math.rs:3548`, `ledger.rs:3818` | Diagnostics/comments cite `M1–M18` even though `M19` and `M21` are active blockers. | Update rule range strings to match active rule registry (`M0–M21`). |

---

## 5. Critical Audit & Refutation of GPT-6.3-Astra's Over-Designing / Over-Defining / Over-Defending

GPT-6.3-Astra's empirical audit (ledger timing forensics, exact P0 evidence-overwrite proof, 118,681-Card denominator correction, `figures.rs` search diagnosis, `list_coordinates` tree-shape discovery, `relatedness.rs` sparse-index correction) is **exceptional and 100% verified against the source code**.

However, in its proposed designs (§4–§11 of Astra's report), Astra exhibited **seven clear instances of over-designing, over-defining, or over-defending** that would add unnecessary code complexity, bloat the MCP tool schema, or leave **~140 minutes of avoidable runtime on the table**. Below is our explicit refutation of each one and the leaner, faster replacement adopted in §6:

| # | Astra Proposal (Section) | Critique Category | Why It Is Wrong / Over-Engineered (Code-Verified) | Adopted Replacement in §6 |
|---|---|---|---|---|
| **R1** | **Keep back-to-back double execution of `math-check`** (§3.11, §7.5: run full 408-head check in `math-steps.ps1`, then re-run full 408-head check again in `ledger.rs:3809` at the same revision) | **Over-defending** | The re-run in `math_check_finish()` exists to defend against a *hand-edited external JSON file*. When one trusted Rust subcommand (`math-check-settle`) reads the archive once, computes M0–M21 once, writes the immutable artifact, and commits the ledger unit directly in-process, there is **no untrusted file boundary**. Running the same deterministic Rust function twice back-to-back on the same SQLite revision adds **0% safety** and wastes **2× compute (6.2 min/run)**! | Preserve re-check **only** when `ledger done` consumes an external `-Outputs` file. Add native `zt-digest math-check-settle` that loads once, evaluates once, publishes immutable evidence, and commits directly. |
| **R2** | **Add a brand-new MCP tool `resolve_cards`** (§7.2.2) to replace `list_coordinates` in `compiler.rs:2885` | **Over-designing** | Look at `compiler.rs:2772–2786`: on all 2,157 normal placements, `apply_batch` **already returns `receipt["address"]` and `receipt["moved"]`** from the committing transaction! Calling a second MCP tool (`resolve_cards`) after every placement is pure waste. Every new MCP tool also permanently bloats LLM system tool-schema tokens across all agents! | Use `receipt["address"]` directly on fresh `apply_batch` commits (**0 extra RPCs**!). For rare crash-recovery replays, resolve via already-cached `export_titles(tree)` or optional `card_ids` filter on existing `get_cards(view: "text")`. **No new `resolve_cards` tool.** |
| **R3** | **Versioned `zt status --ready --json` schema + legacy fallback parser + 7-field client pool key** (§7.1, §7.6) | **Over-defining** | `zt` and `zt-digest` live in the **exact same monorepo** (`E:\zet`) and build/release together; a `schema_version: 1` JSON readiness protocol plus dual legacy-version parsing is pure boilerplate. Worse, a 7-field composite client key for a 1-slot thread-local pool inside a short-lived CLI process is overkill. | Add `zt status --quick` (15 lines in `src/main.rs`) emitting the **exact existing key-value lines** (`state`, `pid`, `archive_root`, `revision`) while skipping `coord::check()`, `tree_lock::check()`, and `card_counts()`. Zero parser rewrite in `zt-check/src/mcp.rs`! Use a clean 3-tuple pool key `(scope_mode, edit_patience, archive_id)`. Also move `coord::check()` in ordinary `zt status` behind `--check-coords` (matching `--check-links` & `--check-locks`) so even human `zt status` runs in <150 ms. |
| **R4** | **Keep `PRAGMA foreign_key_check` across all 118,681 rows on every `apply_batch(preview: true)`** (§4.2) & keep `preview_part_replay()` | **Over-defending** | `src/coord.rs:634–650` runs `pragma_foreign_key_check(?1)` over every row of `COORDINATE_TABLES` + `card_style::TABLES` on every rolled-back `preview: true` savepoint! And `compiler.rs:2796` calls `preview_part_replay()` before *every* multi-item write even on brand-new unseen operations that never crashed! | (1) In `compiler.rs:2796`, call `preview_part_replay()` **only on crash recovery** (when `op` already existed in `state.json` prior to this invocation); fresh writes rely on native `op_key` idempotency in `apply_batch`. (2) In `src/coord.rs:634–650`, skip whole-table `pragma_foreign_key_check` on non-structural `preview: true` savepoints (or restrict FK verification to affected `tree_id`/`card_row` rows; real commits still enforce SQLite FKs unconditionally). |
| **R5** | **Ledger Schema v3 migration + 3rd speculative index (`units_layer_state_order`) + legacy compatibility suite** (§5.3) | **Over-designing** | Astra's own SQLite benchmark proved the two missing indexes (`created_by`, `events(unit_id, event, seq)`) cost only **35–40 ms + 90–106 ms = ~140 ms total** across all 48 digest groups! Building a full schema v2→v3 migration, updating strict schema-SQL verifiers (`ledger.rs:1020–1032`), and maintaining legacy-reader fixtures for **0.14 seconds out of 26,761 seconds (0.0005%)** is classic low-ROI engineering. | **Reject Schema v3 migration for now.** Implement `-CountsOnly` in `ledger status` (cuts 2.4 s → <30 ms with **zero schema changes**) and batch `emission_faults()` queries in Rust using one `SELECT id, created_by FROM units` hash map in RAM (eliminating 48 per-group queries with zero DDL changes!). |
| **R6** | **13-field JSON telemetry schema across 3 crates + 14-scenario fault-injection harness + 4-field `ExerciseKey` struct** (§6 P1 M21, §11.1, §11.4) | **Over-defining** | (a) Plumbing 13 counters + 11 phase timers across `zt`, `zt-check`, and `zt-digest` is heavy instrumentation infrastructure before fixing obvious 60-minute bottlenecks. (b) 14 crash scenarios include many redundant permutations of already-tested SQLite/MCP invariants. (c) `math.rs:370–402` **already has `card_source_spans()` and `span_overlaps_card()`** — threading a new 4-field `ExerciseKey { chapter, printed_label, source_section, source_line }` through 5 subsystems is unnecessary when a 25-line canonical label parser + existing source-span disambiguator fixes all 80 Stein M21 cases. | (a) Emit lightweight `ZT_TIMING=1` stderr phase lines + existing `zt.log` counters. (b) Ship **5 focused crash/concurrency tests** targeting the exact 5 boundaries this work touches (§9.2). (c) Use a single shared `canonical_exercise_label()` + existing `card_source_spans()` for M21. |
| **R7** | **Chunked 16–32 head `get_models` + new `ModelWave` caching struct, leaving `models:fill` at 31–49m and `math-check` at ~180s** (§7.2.3, §7.4, §9) | **Under-exploiting algorithms** | Astra's `get_models` (16–32 heads) still rebuilds overlapping 1,000-Card snapshots 13–26 times per book, and Astra kept small per-part placement commits in `models:fill`. Meanwhile `src/batch.rs` **already supports 64-item `apply_batch` with `@@client_ref`** (`src/mcp.rs:1295`), and `src/read.rs` can load one 5,062-Card book + 1-hop boundary **once** in a single read transaction (`get_tree_models`) and compute all 408 reports in **~1–2 seconds total**! | (1) Build **tree-scoped `get_tree_models(tree)`** (1 SQLite read tx, 1 `Snapshot`, 1 `ModelIndex`, all 408 reports in ~2 s instead of 372 s!). (2) In `models:fill`, pack all parts of one model (~5.4 parts avg) into **1 `apply_batch` using `@@client_ref`**, cutting 2,157 transactions + 6,471 `state.json` saves to ~400 batches + ~400–800 saves! No separate persistent `ModelWave` cache subsystem needed — just pass immutable function-scoped structs. |

---

## 6. Detailed Acceleration Design (Implementation-Ready)

The architecture stays strictly inside the existing three Rust binaries (`zt`, `zt-check`, `zt-digest`) and coordinator. **No new daemon, no new IPC transport, no new database, and no weakening of any deterministic quality gate or Tree Lock invariant.**

```text
Swarm Coordinator (zt_digest_swarm_core.py)
   │  (reuses existing ZtBatchSession persistent pipe)
   ▼
zt-digest (Rust)
   ├── [D1] Immutable content-addressed completion evidence (fixes P0 BUG-01)
   ├── [D2] Sub-100ms readiness (`zt status --quick`) + 3-tuple client pool key
   ├── [D3] Native `math-settle` (boundary/proof, extends DoneBatchFamily) + unified proof apply/repair
   ├── [D4] Single-pass revision-fenced `math-check-settle` + minimal M21 canonicalizer
   ├── [D5] Ledger-driven `model-start` + per-model `apply_batch(@@client_ref)` + direct `receipt["address"]`
   ├── [D6] Book-local `figures` scanner + batched `apply_batch` edits
   ├── [D7] Two-pass CSR `CompactRelatedness` (u32 doc/term IDs, >75% RAM cut)
   └── [D8] `ledger status -CountsOnly` + in-RAM `emission_faults` map (zero schema migration)
   │
   ▼  Existing MCP stdio pipe (`zt-check/src/mcp.rs`)
zt mcp (Rust)
   ├── `zt status --quick` (skip coord/lock full scans) & `zt status --check-coords`
   ├── `export_titles(tree, workspace)` scoped SQL predicate
   ├── `get_tree_models(tree)` (1 read tx, 1 Snapshot, 1 ModelIndex → all heads in ~2s)
   ├── Scoped FK check on `preview: true` savepoints (`src/coord.rs:634`)
   └── Indexed `Scope::children()` via `coordinates_by_parent` (`src/read.rs:279`)
   │
   ▼
D:\zt\zt.sqlite3 (WAL, existing Tree Lock triggers, existing apply_batch `applied_ops` receipts)
```

---

### 6.1 Design 1 (P0): Immutable Completion Evidence & Verified Recovery

**Files:** `tools/zt-digest/src/ledger.rs` (`2922–2971`, `3619`, `3777`, `9895–9899`), `tools/zt-digest/src/finalize.rs`

1. **Path scheme:** Replace hardcoded `"math/completion-boundary.json"` (`ledger.rs:3619`) and `"math/completion-proof.json"` (`ledger.rs:3777`) with deterministic, collision-free per-unit immutable paths:
   ```rust
   fn completion_artifact_relpath(layer: &str, unit: &str, token: i64, payload_sha256: &str) -> String {
       let unit_hash = &crate::canon::sha256_hex(unit.as_bytes())[..12];
       let content_prefix = &payload_sha256[..12];
       format!("math/completions/{layer}/{unit_hash}-t{token}-{content_prefix}.json")
   }
   ```
   Apply the same revision-qualified naming to finalization audits: `finalize/audits/rev-{revision}-{content_prefix}.json` (keep `finalize/final-audit/audit.json` as an optional human-convenience latest copy, never the hashed ledger reference).
2. **Write-once atomic publish:** In `publish()`, write temp file in the same directory, compute SHA-256, `rename` atomically only if target does not exist (if identical content already exists, reuse idempotently; if different content exists at same path, `bail!`).
3. **Recovery subcommand (`zt-digest ledger recover-math-evidence -Out <staging>`):**
   - Opens `ledger.sqlite3` read-only first, reads all `completed` boundary/proof units whose recorded artifact path fails SHA-256 check.
   - Reconstructs each original JSON document from `units.result_json` + retained rename logs (preserving original field order), verifies reconstructed SHA-256 **bit-for-bit equals** the recorded `events`/`outputs` SHA-256, writes the immutable file under `math/completions/<layer>/...`, and appends a single provenance event (`evidence_relocated`) without modifying historical completion hashes.

---

### 6.2 Design 2 (P0): Lightweight Readiness (`zt status --quick`) & Pool Hardening

**Files:** `src/main.rs` (`108–111`, `1791–1888`), `tools/zt-check/src/mcp.rs` (`166–206`), `tools/zt-digest/src/zt.rs` (`24–85`, `152–185`)

1. **CLI split in `src/main.rs`:**
   - Add `zt status --quick`: executes **only** `Config::load()`, `running_service(&root)`, `archive_facts(&root)` (2 `metadata` rows: `archive_id`, `archive_revision`), and `daemon_run_path`/`daemon_last_exit_path` reads. Emits the exact same `key: value` format (`state: up`, `pid: ...`, `archive_root: ...`, `revision: ...`). **Zero** `coord::check()`, **zero** `tree_lock::check()`, **zero** `COUNT(*)` table scans. Target latency: **<50 ms** (down from 11.3–19.0 s = **>200× faster**).
   - Add `zt status --check-coords` (parallel to existing `--check-links` and `--check-locks`) for explicit full coordinate integrity checks, and consider omitting full `coord::check()` from default `zt status` (or gating it behind `--full` / `--check-coords`) while keeping `--check-locks`, `--check-links`, and `--check-coords` comprehensive.
2. **Client startup (`tools/zt-check/src/mcp.rs:166–206`):**
   - `observe_service()` invokes `zt status --quick` instead of `zt status`. Because the output format is identical, existing line parsing stays unchanged.
   - Retain all existing safety guarantees: verified `archive_root`, live daemon PID check, restart-if-down behavior, and `boxpin` archive-ID verification inside `zt mcp`.
3. **3-tuple pool key (`tools/zt-digest/src/zt.rs:24–85`):**
   ```rust
   #[derive(Clone, Debug, Eq, PartialEq)]
   struct PoolKey {
       scope_mode: String,
       edit_patience_ms: u64,
       archive_id: String,
   }
   ```
   Store `PoolKey` on the pooled `Zt` instance at creation time (not recomputed from env vars on `Drop`), and verify `archive_id` matches before reuse.

---

### 6.3 Design 3 (P0): Native Rust Math Settlement & Unified Proof Pipeline

**Files:** `tools/zt-digest/src/ledger/batch.rs` (`844–885`), `tools/zt-digest/src/ledger.rs` (`3392–3777`), `tools/zt-digest/src/math.rs` (`2048–2614`), `scripts/book-digest/math-steps.ps1` (`117–160`, `291–307`)

#### A. Native `zt-digest math-settle` (Replaces `math-steps.ps1:Settle`)

```text
zt-digest math-settle -Out <staging> -Layer <boundary|proof> -Evidence <relpath> [-Chunk 32] [-Lease 1800] [-Owner math-steps]
```

Extend existing `DoneBatchFamily` (`ledger/batch.rs:844–885`, which already powers Term & Cited batch settlement) with `Boundary` and `Proof` variants:

1. **One-time setup (O(1) per drain, NOT O(U)):**
   - Call `Prepared::open()` **once** (manifest + 8 artifact hashes + single pooled `Zt` client).
   - Parse `settled.json` (boundary) or `applied.json` (proof) **once** and verify its SHA-256.
   - Build $O(1)$ lookup indexes in memory:
     - **Boundary:** `candidates_by_unit: HashMap<String, Vec<usize>>`, `reviews_by_addr`, `deletions_by_addr`, `partners_by_addr`, plus chronological `RenameChain` (preserving exact multi-step sibling renumbering order!).
     - **Proof:** `verdicts_by_unit: HashMap<String, Vec<usize>>`, `verdicts_by_addr`, `accepted_fps`.
2. **Drain loop with `seen_units: HashSet<String>` (fixes BUG-02 permanently):**
   - Claim next `Chunk` (32) ready units in one SQLite transaction, filtering out `seen_units` so retryable failures never spin or truncate unseen pages.
   - Acquire per-unit guards + start chunk lease renewal heartbeat.
   - **Bulk archive verification (zero per-unit RPC storms):**
     - Collect union of all required surviving Card addresses across the 32 units → **1 bulk `zt_check::mcp::Zt::cards_with_identity()`** call (`view: "text"`, chunks of 200, revision-fenced).
     - For proof units (or boundary units needing model check): fetch all needed model heads in **1 `get_tree_models` or `get_models` call** (Design 4).
   - Evaluate every unit's deterministic completion rules independently in RAM (preserving 100% of existing checks: fingerprints, kept links, proof-step order, boundary pairs).
   - Publish each passing unit's immutable completion file (`Design 1`) **before** starting the ledger write transaction.
   - Open **one `BEGIN IMMEDIATE` ledger transaction** for the chunk: re-verify preparation hash, per-unit `claim_token`, lease expiry, and dependencies; commit all eligible `done` / `fault` transitions + `outputs` + `events` atomically.
   - Never hold a ledger write lock across MCP I/O; never claim cross-DB atomicity between `zt.sqlite3` and `ledger.sqlite3` (immutable evidence + idempotent token checks provide exact crash-safe recovery).
3. **Complexity:** $O(U \cdot (T_{\text{status}} + T_{\text{prep}} + C)) \longrightarrow O(C + U + R + D + \lceil B_{\text{needed}}/200 \rceil)$.
   - **Expected time:** 395 boundary units: **63.4 min → ~25–45 s**; 201 proof units: **23.8 min → ~30–60 s**!

#### B. Compiler-Side Fixes in `math.rs` (`boundary-apply`, `boundary-settle`, `proof-apply`, `proof-repair`)

1. **`step_boundary_apply()` (`math.rs:2048–2144`):**
   - Freeze deterministic `op_key` per planned candidate before writing (fixes **BUG-03**).
   - Batch compatible `create_successor` calls (up to 64/batch, using `@@client_ref` when hypothesis-role cards link counterexample cards) via real `apply_batch` instead of 1,164 standalone `write_one()` calls.
   - Deduplicate unit head addresses before reading and fetch all needed unit + created Cards in bulk `get_cards(view: "text")` chunks of 200 (eliminating 1,452 individual full `get_card` RPCs).
2. **`step_boundary_settle()` (`math.rs:2198–2330`):**
   - Replace 1,201 individual full `get_card` calls with **6 bulk `get_cards(view: "text")` calls** (chunks of 200).
   - Replace $O(C^2)$ `cards.iter().find(...)` (`2264`) with a `HashMap<&str, &Value>` lookup (failing explicitly on missing candidate — fixes **BUG-11**).
   - **Stop deleting `settle-moves.jsonl`** (`2273–2276`, fixes **BUG-04**); append per-attempt move records and compose chronologically.
   - Batch independent deletions (or keep reverse-order `delete_card` inside one confirmed `apply_batch` per unit/tree so reverse links refresh once per batch instead of 22 times!).
3. **Unified `proof-apply` + `proof-repair` (`math.rs:2431–2614`, `math-steps.ps1:299–307`):**
   - Replace 1,079 individual full `get_card` calls with **6 bulk `get_cards(view: "text")` calls** (`cards_with_identity`).
   - Apply all accepted proof fixes via **1–2 `apply_batch` calls carrying `base_fingerprint`** (fixes **BUG-05** TOCTOU overwrite and eliminates 31 per-edit transactions + 31 individual rereads).
   - Emit both `applied.json` (with `archive_id`, `archive_revision`, verdict file hashes) and `repair` job count in **one single pass**; when `repair == 0`, proceed directly into `math-settle -Layer proof` reusing the already-verified `applied.json` (eliminating the redundant 7.2-minute `proof-repair` pass!).

---

### 6.4 Design 4 (P0/P1): Tree-Scoped `get_tree_models`, Single-Pass `math-check-settle`, & Minimal M21 Fix

**Files:** `src/read.rs` (`455–610`), `src/mcp.rs`, `tools/zt-digest/src/math.rs` (`327–450`, `3297–3559`), `tools/zt-digest/src/ledger.rs` (`3783–3839`)

#### A. New Tree-Scoped Bulk Read: `get_tree_models` (in `src/read.rs`)

Why `get_model` × 408 takes 372 s: each call builds a separate `Snapshot` of 205–1,942 overlapping Cards (re-parsing ~285,000 Cards total!) because `context_with_cards()` pulls 2-hop citers and theories separately per head.

**Algorithm for `get_tree_models(tree, heads?, include_bodies?, expected_archive_revision?)`:**
1. Open **one** SQLite read transaction (`conn.transaction()`), read `(archive_id, archive_revision)`. If `expected_archive_revision` is given and mismatches, return typed `revision_drift`.
2. Load all live Cards belonging to `tree` in **one single SQL query** (for Stein: 5,062 rows, ~40 ms SQLite read).
3. Load the **exact 1-hop + 2-hop external boundary** needed by `math` / `model` reports via **set-based SQL joins** on `links` (only external targets/sources outside `tree`, deduplicated once across the entire book — typically a few hundred Cards, not 408 × 1,000!).
4. Construct **one** `Snapshot::from_cards_aliased()` and **one** `ModelIndex` (`src/ops.rs:2748–2817`, `src/model.rs:1332` `structure_in_indexed()`).
5. Compute the exact `snapshot.model(&head)` report for every requested head (or every unit/theory head in `tree`) against that single shared `ModelIndex`, attaching `head.body` (and optional `parts[].body` when requested) directly from `snapshot.parsed` — **completely eliminating the second 408-call `get_card` loop!**
6. Stream/return compact JSON bounded by the 64 MiB read limit (if `heads` subset is requested, chunk cleanly at e.g. 64–128 heads per call, or return all 408 heads with bodies in ~8–15 MB — well under 64 MiB!).

**Equivalence guarantee:** Unit-test `get_tree_models("stein2011functional")` output bit-for-bit against 408 individual `get_model()` calls on a copied Stein archive fixture (verifying that extra in-tree Cards in the shared `Snapshot` never alter ownership, imports, reach-in detection, `load`, `used_by`, or theory boundaries).

**Complexity:** $O(U \cdot C_{\text{ctx}} \log C_{\text{ctx}}) \approx 285{,}000$ Card parses → $O((B + B_{\text{ext}}) \log(B + B_{\text{ext}})) \approx 5{,}500$ Card parses (**~50× less CPU**; 372 s → **~3–10 s**!).

#### B. Single-Pass Revision-Fenced `math-check-settle` (Refutation R1)

1. Refactor `math.rs:3297` `check_value()` into:
   - `load_math_snapshot(zt, key)` → 1 `get_tree_models(tree, include_bodies: true)` + bounded `get_cards(view: "text")` for non-model Cards (exercises/exposition), asserting identical `(archive_id, archive_revision)` across all calls (fixes **BUG-07**).
   - `evaluate_math(&snapshot, &source_index)` → pure deterministic Rust evaluation of M0–M21 with $O(1)$ `HashMap<String, Vec<&Card>>` exercise-by-chapter-and-label indexing (replacing $O(e \cdot b)$ scans at `math.rs:411–442`).
2. Add `zt-digest math-check-settle -Out <staging>`: runs `load_math_snapshot` **once**, runs `evaluate_math` **once**, records `archive_id` + `archive_revision` in the report, publishes immutable completion evidence (`Design 1`), and commits `math-check/book@1` directly in the ledger if `blocking == 0` (leaving `ledger done -Outputs <external_file>` with its existing re-evaluation guard for untrusted external callers).
3. **Result:** Cuts `math-check` from **~12.4 min/run** (2× 6.2 min) down to **~15–30 seconds**! Also accelerates `tail-lists` (Step 6.5, 7.5 min → **<45 s**) since its main cost was the post-move `math-check`!

#### C. Minimal M21 Exercise Canonicalizer (Refutation R6, Fixes BUG-08)

- Replace `chapters.dedup()` (`math.rs:410`) with an insertion-order unique `Vec` backed by `HashSet<String>`.
- Extract one shared 25-line function `canonical_exercise_label(chapter: &str, title: &str) -> Option<String>` used by both `math/source.rs` and `math.rs:363`:
  - Strips leading `第 <sec> 节` prefix when present; strips `习题`/`问题`; strips parenthesized chapter qualifiers like `（2）` or `(Ch. 2)`; normalizes trailing `*` and `.`.
  - When a Card's normalized bare number `n` matches a section-qualified index label `sec.n` (e.g., `问题 1` vs `9.1`) OR fails exact match, disambiguate using the **already-implemented `span_overlaps_card()` (`math.rs:391–402`)** before emitting a blocker!
  - Still blocks genuine missing exercises, duplicates, and unresolvable label collisions.

---

### 6.5 Design 5 (P0/P1): Zero-Waste Model Scaffolding (`models:start/brief/fill/close/split`)

**Files:** `tools/zt-digest/src/model/compiler.rs`, `tools/zt-digest/src/model/context.rs`, `scripts/book-digest/model-steps.ps1`, `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py`

1. **Ledger-driven `zt-digest model-start` (cuts `models:start/brief` from 52.4 m → ~4–8 m):**
   - Stop calling `list-models -All` (`model-steps.ps1:227–241`) on every claim wave!
   - Instead, `zt-digest model-start -Out <staging> -Owner swarm-models -Take 96 -Lease 7200`:
     1. Claims up to `Take` eligible model units directly from `ledger.sqlite3` (in bounded ledger transactions) + recovers currently held claims.
     2. Reads model head addresses directly from frozen `inputs_json`.
     3. Fetches live state **only for the claimed heads + their direct dependencies** via `get_tree_models` (1 call instead of 20 × 408 `get_model` calls!).
     4. Generates briefs using the single revision-fenced snapshot (eliminating duplicate `get_model` + `get_card` at `compiler.rs:4014` and `context.rs:423–439`).
   - Keep `list-models -All` strictly for manual inventory audits.
2. **Per-model `apply_batch` with `@@client_ref` + direct `receipt["address"]` (cuts `models:fill` from 75.9 m → ~6–12 m):**
   - **Skip `tree_addresses()` (`compiler.rs:4643`)** when `model` has no prior placement IDs, moves, or merges to reconcile (**eliminates 400 growing `get_tree` calls**, $O(UB_0 + pU^2) \to O(1)$!).
   - **Pack all parts of one model into 1 `apply_batch`** (up to 64 items; Stein averages 5.4 parts/model):
     - Assign deterministic `op_key` per part + `client_ref` (`"p0"`, `"p1"`, ...) so dependent parts reference earlier parts in the same transaction via `@@p0` (already supported by `src/batch.rs`!).
     - Save intent to `state.json` **once before** the model's `apply_batch`, and commit all returned receipts **once after** — cutting **6,471 full `state.json` disk rewrites → ~800** (or 1 per model wave batch).
   - **Eliminate all 2,157 `list_coordinates()` calls (`compiler.rs:2885` → `src/connection.rs:3965`) — Refutation R2:**
     - On fresh `apply_batch` commits, read `address` directly from each item's `receipt["address"]` (and apply `receipt["moved"]` if any). Zero calls to `list_coordinates`, zero `coord::load_tree_shape()` rebuilds!
     - Only on crash-recovery replay (`op["complete"] == true` with subsequent moves) resolve stale `card_id`s in bulk from a single cached `export_titles(tree)` map.
   - **Crash-only `preview_part_replay()` (`compiler.rs:2796`) — Refutation R4:**
     - Only call `preview_part_replay()` when an operation was **already recorded** in `state.json` before this process started (recovery path). On fresh first-attempt writes, call `apply_batch` directly (which already validates & enforces `op_key` idempotency atomically!).
3. **Streamlined `models:close`, `review-audit`, and `split` (cuts 53.2 m → ~6–10 m):**
   - In `step_close()` (`compiler.rs:6139`) and `finish-batch`: fetch all batch model heads **once** via `get_tree_models(tree, heads: batch_heads)` and pass that immutable snapshot through `snapshot_structures()`, fault checks, report generation, and `model_evidence()` (1 read pass instead of 5).
   - In `step_split()` (`compiler.rs:5999`): skip `refresh_shared()` entirely when `splits_applied == 0` (fixes **BUG-15**). When splits occur, refresh only heads that actually import/link the split part.
   - Route `review-audit` + `split` through the coordinator's existing persistent `ZtBatchSession` so cold startup is paid zero times per wave.

---

### 6.6 Design 6 (P1): Book-Local `figures` Engine + Scoped `export_titles`

**Files:** `src/read.rs` (`1087–1148`), `tools/zt-digest/src/figures.rs` (`808–925`)

1. **Extend `export_titles` (`src/read.rs:1087`)** with an optional `"tree": "<key>"` filter (SQL `WHERE` predicate using existing `location`/`citation_key`/coordinate tree filter — zero full-archive scan).
2. **Rewrite `figures.rs:811–916` discovery & apply:**
   - Step 1: Call `lockcheck::preflight_strict()` (fixes **BUG-06**).
   - Step 2: Call `export_titles(tree: key, workspace: "agent")` once to get all 5,062 addresses in this book, excluding root and section anchors.
   - Step 3: Fetch all 5,062 Cards' authored text **once** via `zt_check::mcp::Zt::cards_with_identity()` (`view: "text"`, 26 chunks of 200).
   - Step 4: Compile one combined `RegexSet` / Aho-Corasick matcher for all printed labels (`图 {label}`, `图{label}`) and scan the 5,062 in-memory bodies locally in **<50 ms**! Merge reader-supplied `related` associations.
   - Step 5: Filter to Cards with actual figure additions, build identified `apply_batch` items with `base_fingerprint` (chunks of 64), and commit in **1 `apply_batch` call** (33 Cards + 1 root = 34 items, 1 SQLite transaction, 1 reverse-link refresh!).
   - Step 6: Compute `figure_presence()` directly from the updated in-memory `bodies` slice (updating the 33 edited entries in memory instead of re-fetching 5,062 Cards a second time!).
3. **Result:** Eliminates **14 full-archive `Snapshot::read()` scans (1.66M Card loads)**, eliminates **BUG-09** (200-hit cross-book truncation), cuts 34 standalone write transactions to 1 `apply_batch`, and eliminates 26 redundant post-read chunks. **`figures -Apply`: 622+ s → ~5–12 s (~60× speedup)!**

---

### 6.7 Design 7 (P1): Compact Two-Pass CSR `CompactRelatedness` (Eliminates OOM)

**Files:** `tools/zt-digest/src/card/relatedness.rs`, `tools/zt-digest/src/prepare.rs` (`1218–1350`)

Keep the existing `Relatedness` struct untouched for any caller needing `termsets`/overlap fallback, and add `CompactRelatedness` for `prepare-link` (which only calls `find()`):

```rust
#[derive(Clone, Copy)]
struct CompactPosting {
    doc: u32,      // 4 bytes (supports up to 4.29B Cards)
    weight: f64,   // 8 bytes (exact bit-identical TF-IDF score parity; 16-byte aligned struct)
}

pub struct CompactRelatedness {
    addresses: Vec<String>,           // doc_id -> address (1 allocation per doc)
    term_ids: HashMap<String, u32>,   // dropped after build if only internal doc queries!
    doc_offsets: Vec<u32>,            // CSR offsets into doc_terms/doc_weights (length N+1)
    doc_terms: Vec<u32>,              // flat top-K weighted term IDs per doc
    doc_weights: Vec<f64>,            // flat L2-normalized TF-IDF weights (f64 for exact parity)
    post_offsets: Vec<u32>,           // CSR offsets into postings (length V+1)
    postings: Vec<CompactPosting>,    // flat CSR posting list (12–16 bytes/entry, 0 heap allocs!)
}
```

**Two-pass bounded-memory build algorithm (zero duplicate full-corpus copies):**
- **Pass 1 (DF & Vocabulary):** Stream chunks of 200 Cards from `zt` (`get_cards(view: "text")`); immediately extract `(address, title, body)` needed for gap classification, tokenize each Card into a temporary `Vec<(u32, u32)>`, increment `df[term_id]`, and **drop the raw JSON & Card text** (retain only compact `(doc_id, title_tokens, body_tokens)` OR re-stream compact `(title, body)` slice — never retaining tree JSON + Card JSON + `raw` + `lookup` + `termsets` simultaneously!).
- **Pass 2 (CSR Materialization):** Compute exact `f64` TF-IDF weights using identical tokenizer, title weighting, DF formula, L2 normalization, and top-`K` (`keep=80`) truncation; sort by weight + deterministic tie-break; write directly into flat pre-allocated `doc_terms`/`doc_weights` and two-pass counting-sort CSR `postings` (`post_offsets` + `postings` Vec).
- **Query (`find(doc_id, top_5)`):** Accumulate dot products into a reusable `Vec<f64>` + touched-index sparse reset list (`touched: Vec<u32>`, zero `HashMap` allocations per query!), then `select_nth_unstable_by` with identical tie-breaking!
- **Memory math at $N = 118{,}681$, $K = 80$ (max 9.52M postings, typical ~4–6M):**
  - Old `Relatedness` + `prepare.rs`: ~1.5–2.8+ GiB (12 redundant structures + millions of `String` heap allocs + HashMaps → OOM!).
  - `CompactRelatedness` (using `f64` weights for 100% bit-identical scores): `postings` (16 B × ~5M = ~80 MiB) + `doc_terms/weights` (~60 MiB) + `addresses` (~6 MiB) ≈ **~150–220 MiB total** (**~80–90% peak RAM reduction**, zero OOM even at 250k+ Cards, plus **5×–10× faster query scoring** due to cache-contiguous CSR + sparse array accumulator!).

---

### 6.8 Design 8 (P2): Zero-Migration Ledger Optimization, Scoped Preview FKs, & Indexed `Scope::children()`

1. **Lightweight `ledger status -CountsOnly` (`ledger.rs:7720–7795`) — Refutation R5:**
   - When `-CountsOnly` is passed, execute one single `SELECT layer, state, COUNT(*) FROM units WHERE (?1='' OR layer=?1) GROUP BY layer, state` + `invocation_counts` — **skipping** unit row JSON deserialization, `status_coverage_faults()`, `publication_current()`, and `emission_faults()`, and marking `"projection": "counts_only"` in output so callers never confuse it with a full gate audit. **Latency: 2,399 ms → <25 ms (~100× faster) with ZERO schema migration.**
   - Inside full `emission_faults()` (`ledger.rs:10836`): load `SELECT id, created_by FROM units WHERE created_by IS NOT NULL` **once** into a `HashMap<String, Vec<String>>` in RAM instead of executing 48 unindexed table scans — capturing the producer-scan speedup with zero DDL change!
2. **Scoped `verify_deferred_fks_in_preview` (`src/coord.rs:630–650`) — Refutation R4:**
   - Non-structural `apply_batch(preview: true)` items (pure `create_successor` / `edit_card` with no `move_card` / `delete_card`) cannot corrupt untouched archive coordinate rows; verify foreign keys only for touched `row_id`/`coord_id`s on preview (real commits still run full SQLite deferred FK checks at `COMMIT`).
3. **Indexed `Scope::children()` (`src/read.rs:279–302`):**
   - When `coord::installed(conn)` is true, query immediate side children via existing `coordinates_by_parent` index (`src/coord.rs:367–388`) instead of scanning the entire descendant prefix range `location >= '{at}|' AND location < '{at}}'` and discarding nested subtrees in Rust.
4. **Targeted improvements for remaining stages:**
   - **`bridge-start` (`bridge.rs:485–579`):** Replace per-tree `get_tree` + per-head `get_model` loop with `export_titles` + `get_tree_models`.
   - **`step6-plan` & `organize-survey` (`finalize.rs:408`, `organize/survey.rs:64`):** Pass revision-fenced audit snapshot cleanly when `archive_revision` has not changed; keep final `audit::run_rereading()` fresh at Step 6 finish, but load book/archive Cards via `export_titles` + `get_cards(view: "text")` where full model contexts are not needed (note: `organize/common.rs:87–104` only needs book-local models, not all 118k archive models!).
   - **`cards-book` & `digest:finish` / `link:finish`:** Replace individual before-state `get_card` loops with bulk `cards_with_identity(view: "text")` and share `Prepared::open()` across groups in one batch call.

---

## 7. Language & Runtime Consolidation Matrix

**Principle:** Move *only* loops that cross process/IPC boundaries per item or multiply archive/ledger scans into Rust (`zt-digest`). Do **not** rewrite thin, once-per-stage PowerShell wrappers (which would add regression surface for <1 second of savings).

| Script / Component | Priority | Verdict | Concrete Action |
|---|---|---|---|
| `scripts/book-digest/math-steps.ps1` | **P0** | **Move hot loops to Rust** | Replace `Settle()` (`117–160`) with `zt-digest math-settle`; merge `proof-apply` + `proof-repair` (`299–307`) into one native Rust call; route `math-check` (`320–331`) to `zt-digest math-check-settle`. |
| `scripts/book-digest/model-steps.ps1` | **P0** | **Move `start` claim loop to Rust** | Replace `list-models -All` + `ledger next` loop (`227–241`) with native `zt-digest model-start`. Keep existing native batch invocations (`fill`, `close`, `split`, `finish-batch`). |
| `zt_digest_swarm_core.py` (shared coordinator) | **P1** | **Keep Python; thin routing updates** | Route `review-audit`, `split`, `math-settle`, `model-start`, and `-CountsOnly` status checks through existing persistent `ZtBatchSession` (`262–425`). |
| `scripts/book-digest/layer-steps.ps1` | P2 | **Keep as thin wrapper** | Already delegates to native `finish-batch` (`770–777`) and `-All` claims (`488`). |
| `scripts/book-digest/term-steps.ps1` | P2 | **Keep as thin wrapper** | Already uses `ledger done -UnitsFile` (`169, 282, 361`). |
| `scripts/book-digest/cited-steps.ps1` | P2 | **Keep as thin wrapper** | Already uses native batch completion (`216, 255, 297`). |

---

## 8. Quantified Speedup Budget Table

Comparing measured `stein2011functional` baseline (446.0 min) against GPT-6.3-Astra's conservative projection and our finalized design (after refutations R1–R7):

| Automatic Stage | Baseline (min) | Astra Estimate (min) | **Finalized Design Target (min)** | Primary Acceleration Drivers |
|---|---:|---:|---:|---|
| 1. `math-boundary-settle` + `boundary-apply` | 83.9 | 17–29 | **3–6** | Native `math-settle` (eliminates 404 cold starts & $O(U \cdot C)$ re-parses) + `apply_batch` + bulk `get_cards(text)` + HashMap lookup |
| 2. `models:fill` (5 batches, 2,157 parts) | 75.9 | 31–49 | **6–12** | Eliminate 2,157 `list_coordinates` tree rebuilds (direct `receipt["address"]`), per-model `apply_batch(@@client_ref)`, skip `get_tree`, crash-only preview |
| 3. `models:start` + `models:brief` (5 batches) | 52.4 | 13–25 | **4–8** | Native ledger-driven `model-start` (eliminates 20× `list-models -All`) + `get_tree_models` + deduplicated brief reads |
| 4. `step6-finish` (`finalize-final` + `math-check` ×2) | 40.2 | 14–24 | **8–13** | Single-pass `math-check-settle` (R1) + `get_tree_models` (~20 s vs 12.4 m!) + M21 fix (avoids 2nd full retry run!); final global audit stays ~4–5 m |
| 5. `math-proof-apply` + `math-proof-repair` | 38.4 | 8–16 | **2–4** | Native `math-settle -Layer proof` + unified single-pass apply/repair + bulk `get_cards(text)` + batched `apply_batch` fixes |
| 6. `models:review-audit` + `models:split` | 27.5 | 20–26 | **3–6** | Persistent `ZtBatchSession` + `zt status --quick` + skip `refresh_shared()` on fix-only rounds (BUG-15) |
| 7. `models:close` + `models:finish-batch` | 25.7 | 12–19 | **4–7** | Single `get_tree_models` per batch shared across close, snapshot, report, and `model_evidence()` |
| 8. `figures -Apply` + `bridge-start` | 17.7 | 4–9 | **2–4** | Book-local `figures` (622 s → <12 s, 0 archive-wide searches) + `apply_batch` + `get_tree_models` in `bridge-start` |
| 9. `step4b` (`prepare-link` + finishes) | 10.8 | 5–8 | **3–5** | `CompactRelatedness` (zero OOM, no failed `task-8243` retry, cache-hot CSR scoring) + `zt status --quick` |
| 10. `bridge-apply` + `term-link` + `step6-plan` | 10.3 | 5–8 | **4–6** | Scoped `export_titles(tree)` + batched carrier edits + reuse revision-fenced audit input |
| 11. `cards-book` (`step4a`) | 7.9 | 4–6 | **3–4** | Bulk `cards_with_identity(text)` + identified `apply_batch` |
| 12. `tail-lists` (Step 6.5) | 7.5 | 4–6 | **1–2** | Post-move `math-check` drops from ~6.2 m → ~20 s via `get_tree_models` |
| 13. `digest:finish` (Step 2, 48 groups) | 5.4 | 2–4 | **2–3** | Shared `Prepared::open()` + `zt status --quick` + scoped preview FK check |
| 14. `step5a-start` (`organize` survey) | 4.6 | 3–4 | **2–3** | Book-local `get_tree_models` instead of full-archive model context |
| 15. Other automatic commands (50+ misc tasks) | 37.8 | 37.8 | **18–22** | `zt status --quick` (~15 s saved × 50+ cold invocations ≈ 12–15 m) + `ledger status -CountsOnly` |
| **Total Automatic Time** | **446.0 min (7.43 h)** | **179–270 min** | **65–105 min (~82 min central)** | **4.2×–6.9× automatic speedup (saves 5.7–6.4 hours!)** |

*Note:* If any background tasks overlap with LLM worker time in a parallel swarm wave, wall-clock savings equal the critical-path portion of the 5.7–6.4 hours saved; on `stein2011functional`, nearly all major automatic stages (`models:start/fill/close`, `boundary-settle`, `proof-apply`, `figures`, `step6-finish`) are sequential synchronization barriers directly on the critical path.

---

## 9. Phased Implementation Roadmap & Acceptance Suite

### 9.1 Three Focused Releases

#### Release 1 — P0 Recovery Integrity, Readiness & Native Math Settlement (Highest ROI: ~145–160 min saved)
1. **BUG-01 (P0):** Content-addressed immutable completion paths (`Design 1`) + `ledger recover-math-evidence` verified recovery command.
2. **Design 2:** `zt status --quick` + `zt status --check-coords`, switch `zt-check/src/mcp.rs:observe_service()` to `--quick`, 3-tuple pool key (`BUG-12`).
3. **Design 3:** Native `zt-digest math-settle` (`boundary` & `proof`), unified single-pass `proof-apply/repair`, `math.rs` bulk reads + HashMap lookup + batched `boundary-apply` (`BUG-02`, `BUG-03`, `BUG-04`, `BUG-05`, `BUG-11`).
4. **BUG-06 & Design 8a:** Switch all mutation preflights to `lockcheck::preflight_strict()`; add `ledger status -CountsOnly` + in-RAM `emission_faults` map (zero schema migration).

#### Release 2 — Tree-Scoped Models, Zero-Waste Model Scaffolding & `figures` (~155–185 min saved)
1. **Design 4:** `get_tree_models(tree)` in `src/read.rs` + single-pass revision-fenced `math-check-settle` (`BUG-07`) + minimal M21 canonicalizer & unique chapters (`BUG-08`, `BUG-17`).
2. **Design 5:** Ledger-driven `model-start`; per-model `apply_batch(@@client_ref)` with direct `receipt["address"]` (0 `list_coordinates`), conditional `tree_addresses()`, crash-only `preview_part_replay()`, scoped `verify_deferred_fks_in_preview` (`src/coord.rs:634`), conditional `refresh_shared()` (`BUG-15`).
3. **Design 6:** Scoped `export_titles(tree)` + book-local `figures` engine (`BUG-09`).

#### Release 3 — Memory-Safe `CompactRelatedness` & Remaining Polish (~20–35 min saved + Zero OOM)
1. **Design 7:** Two-pass CSR `CompactRelatedness` for `prepare-link` (eliminate OOM at 120k–250k+ Cards).
2. **Design 8c & P2 sweep:** Indexed `Scope::children()` via `coordinates_by_parent`, `bridge-start` / `organize-survey` / `cards-book` bulk read upgrades, remaining P2 fixes (`BUG-10`, `BUG-13`, `BUG-14`, `BUG-16`).

### 9.2 Verification, Benchmark & Lean Crash Acceptance Suite

All qualification runs execute strictly on **copied archives (`119k` Cards) and copied staging directories** (never live `D:\zt`), with lightweight `ZT_TIMING=1` phase timings.

#### Performance Gates (Copied 119k-Card Stein Fixture)

| Benchmark | Measured Baseline | Acceptance Target |
|---|---:|---:|
| `zt status --quick` (p95) | 11,300–19,000 ms | **≤150 ms** |
| Cold 1-Card `get_cards(view: "text")` (p95) | 22,551 ms | **≤600 ms** |
| `ledger status -Layer math-check -CountsOnly` (p95) | 2,399 ms | **≤50 ms** |
| 395-unit `math-settle -Layer boundary` | 3,805 s (63.4 m) | **≤60 s** |
| 201-unit `math-settle -Layer proof` | 1,427 s (23.8 m) | **≤90 s** |
| `figures -Apply` (Stein, 33 Cards / 58 links) | 622+ s CPU | **≤20 s** (0 archive-wide searches) |
| `get_tree_models("stein2011functional")` (408 heads) | ~372 s (816 RPCs) | **≤15 s** (1 read tx) |
| Full `math-check-settle` (408 heads + 259 exercises) | ~740 s (2 passes) | **≤45 s** (1 pass) |
| `models:fill` (400 units / 2,157 parts) | 4,558 s (75.9 m) | **≤720 s (12 m)** (0 `list_coordinates` on fresh) |
| `prepare-link` (119k Cards) | OOM crash | **No OOM; peak RAM ≤300 MiB (≥75% cut)** |

#### Correctness Equivalence Gates
- **Exact parity** against baseline on copied Stein fixture for: `get_tree_models` vs 408 individual `get_model` responses; `CompactRelatedness::find()` top-5 candidates & scores vs legacy `Relatedness::find()`; M0–M20 fault sets (400 units, 8 theories; M21 diff explicitly reviewed for the 80 Stein title cases); `zt status --check-locks`, `--check-links`, and `--check-coords` all `ok`; 100% of ledger completion artifact paths resolving to on-disk files matching their recorded SHA-256.

#### Focused 5-Boundary Crash & Concurrency Tests (Refutation R6)
1. **Immutable evidence crash:** Crash after writing `math/completions/...json` but before `ledger.sqlite3` `COMMIT` → retry produces exact idempotent completion with matching SHA-256 and zero overwritten sibling files.
2. **Model `apply_batch` crash + `op_key` replay:** Crash after `zt.sqlite3` commits a model's 6-part `apply_batch` but before `state.json` records receipts → recovery invokes `preview_part_replay` / `op_key` replay, recovers all 6 `card_id`s and `address`es with **zero duplicate Cards**.
3. **Boundary delete retry:** Crash mid-deletion after 5 of 22 Side-successor deletions → retry preserves append-only `settle-moves.jsonl`, composes rename map chronologically, and resolves every surviving candidate Card cleanly.
4. **Proof TOCTOU guard:** Concurrent edit modifies a proof step between `proof-apply` read and write → `apply_batch` rejects with `base_fingerprint` mismatch instead of silently overwriting.
5. **Strict lock preflight + revision drift:** Lock destination tree (or return MCP transport error) before mutation stage → `preflight_strict()` fails closed (`card_locked` or infra error, zero staged mutations); mutate unrelated Card during `math-check-settle` → `expected_archive_revision` mismatch triggers clean read-only restart.
