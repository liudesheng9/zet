# Proposal: Large-Book Readiness, Job-Map Alignment, and Scoped Updates for `/zt-math-digest-swarm`

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Proposal — Astra-audited (`gpt-6.2-astra` high, session `01a236c7-939d-7722-b367-d49b01664c9a`), findings adjudicated (`A1`–`A21`, `R1`–`R3`); awaiting owner review (no production code or `D:\zt` modified) |
| **Date** | 2026-12-02 |
| **Repo & Skills Baseline** | `E:\zet` working tree + `C:\Users\chenx\.gemini\config\skills\{_shared\zt_digest_swarm_core.py, zt-econ-digest-swarm\, zt-math-digest-swarm\}` (`test_zt_math_swarm.py` has 51 test methods, `test_zt_econ_swarm.py` has 60 test methods) |
| **Related Docs** | [`docs/math-digest-swarm-proposal.md`](math-digest-swarm-proposal.md), [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md), [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md), [`docs/digest-cost-experience.md`](digest-cost-experience.md), [`docs/math-digest-p1a-design.md`](math-digest-p1a-design.md), [`docs/model-passes/mascolell1995microeconomic.md`](model-passes/mascolell1995microeconomic.md) |
| **Chinese Edition** | [`docs/math-digest-swarm-large-book-proposal.zh.md`](math-digest-swarm-large-book-proposal.zh.md) (shared decision IDs `B1`–`B7`, audit IDs `A1`–`A21`/`R1`–`R3`, sections `§0`–`§6`) |

---

## 0. Executive Summary

**Goal:** Qualify `/zt-math-digest-swarm` for large mathematics textbooks—specifically Walter Rudin's *Principles of Mathematical Analysis* (3rd ed., "Baby Rudin")—by verifying exact per-subagent task ranges across `/zt-econ-digest-swarm` and `/zt-math-digest-swarm`, incorporating empirical operational lessons from the just-completed `mascolell1995microeconomic` run (*Microeconomic Theory*, Mas-Colell, Whinston & Green 1995), auditing Baby Rudin's Scholar Archive readiness, and defining minimal, bug-free updates.

Four core findings govern this proposal (after Astra's read-only audit of code, tests, MWG transcripts, Rudin files, and Scholar Archive):

1. **Both swarms share ~70% of stages via [`zt_digest_swarm_core.py`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py), and large books expose three concrete gaps—not all of which need code changes:**
   - **Step 3c architect emission (`B1`):** `models-start` claims up to `--take 64 --max-batches 32` new units *plus* restores all matching unexpired held claims, and [`cmd_models_architect_jobs`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L2724-L2792) merges every `todo` unit of a book into **one** `#models-architect` job. Meanwhile, [`cmd_models_finish`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3544-L3549) checks whole-layer `models` completion and exits `1` whenever open units remain—so naively lowering `models-start` defaults to `--take 16 --max-batches 1` would break intermediate waves and fail an existing econ test (`test_math_models_start_claims_more_than_one_block_and_passes_docs`). The clean fix is bounding `#models-architect` **packet emission** (or adding an explicit wave-commit outcome distinct from final gate closure) while preserving default claim/finish behavior and filtering recovered + new `todo` models accurately.
   - **Step 2a `digest` worker slicing (`B2`):** `cmd_layer` **already** supports `--slices-out --max-concurrent 12` for `digest` (`_build_layer_slices_manifest` generic slice branch, [`zt_digest_swarm_core.py:1562-1706`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L1562-L1706)), emitting 1 slice per group in waves of `<= 12`. No new Python flags or `workers=None` hacks are needed—only updating the math skill/job-map to use `--jobs-out ... --slices-out ... --max-concurrent 12` (joining slices to full jobs by book and ID).
   - **4-digit Term ID regex (`B3`):** [`E:\zet\scripts\book-digest\term-steps.ps1:270`](file:///E:/zet/scripts/book-digest/term-steps.ps1#L270) still uses `^(.+-r\d{3}-).*$`, breaking automatic self-review verdict re-binding (`<job_id>-r1000-self.json`) on books with `>= 1,000` terms.
2. **Empirical evidence from `mascolell1995microeconomic` (`1,286,427` chars, `264` groups, `65` models, `1,266` terms, `380` cited works, `5,406` → `5,484` cards):**
   - Bounded Step 3c passes (`17 + 16 + 16 + 16` via `--take`) proved operationally feasible (`17` models finished Wave 1; `64/65` finished across the four passes before targeted `-Rebuild` on `67|b`), though `models-finish` returned `exit 1` on intermediate waves while open units remained.
   - Large-book failure modes hit in production: (a) Step 4b `term-steps.ps1:270` skipped `234` verdicts at `r1000+`; (b) Step 5b `skeleton` Group `177` failed native `line_r2_faults` (`42 > 40` chars on the fixed rendered index prefix alone, missed by Python `verify-skeleton`); (c) `>1,000`-card Term subtrees exceeded the `240s` `zt-digest call` MCP deadline during `term-cards` `reorder_side` (a 15-swap/30-card chunked trial **also timed out at `242.5s`**; only full atomic `reorder` via direct `zt` MCP succeeded in `548.6s`, and `tail-lists` Term move took `254.6s` rewriting `57,968` link macros); (d) `2` decorative unlabeled Part-divider images (`kind: "logo"`) caused `verify_report.json` to finish `settled=true, content_complete=true, placeholders=0, broken_links=0` yet `ok=false, quality_complete=false, gaps=2`.
3. **Baby Rudin is NOT in Scholar Archive yet (`E:\google_scholar_archive\data\archive.sqlite3`):** Neither `works` nor `work_files` holds Rudin. Disk currently holds the full PDF ([`E:\Principles of Mathematical Analysis Third Edition.pdf`](file:///E:/Principles%20of%20Mathematical%20Analysis%20Third%20Edition.pdf), `2,067,761` bytes, ~330 pages) and the Nov 23 Ch. 1–3 bilingual OCR slice ([`Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md`](file:///E:/OCR_Bilingual/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md), `248,225` chars, `5,823` lines, `80` headings). Moreover, `/zt-math-digest-swarm` has not yet run its copied-box Ch. 1–3 Rudin pilot, which must isolate **both** ZT (`D:\zt-test\...`) and Scholar Archive (`explain-save`).
4. **Full-book math checks & one-book exceptions (`B4`, `B7`):** `step_notation` (`math.rs:1395`) truncates `"引入记号的句子"` globally at `count >= 200` (reached at line `5,379` in Ch. 1–3 raw text; `56 + 93 + 71 = 220` raw matches across Ch. 1–3), and several `[*]` stages (`terms-merge`, `organize`, `skeleton`, `math-notation`) plus `math-theory` (`chunks(4)`) and `figures`/`bridge` have book-level or multi-unit inputs that must be measured honestly on the pilot before tuning.

### Decision Summary (`B1`–`B7`)

| ID | Decision | Scope | Adjudicated Action |
|---|---|---|---|
| **`B1`** | **Bound `#models-architect` Packets Without Breaking Claim/Finish Gates** | `zt_digest_swarm_core.py` (`cmd_models_architect_jobs`), `SKILL.md`, `job-map.md` | Preserve `models-start` defaults (`--take 64 --max-batches 32`) and `models-finish` gate contract; instead cap **emitted architect packets** (counting filtered `todo` units across both recovered and new claims, e.g., `<= 16` units per architect job) **or** split wave-commit vs. final-gate status cleanly. Test 17-unit and repeated-`models-start` resume flows. |
| **`B2`** | **Use Existing `--slices-out` for 1-Group Step 2a `digest` Waves** | `zt-math-digest-swarm` `SKILL.md` + `job-map.md` (0 code bloat) | Use existing `layer digest start --jobs-out ... --slices-out ... --max-concurrent 12` (joining slices to full jobs by book and ID). Keep `pack_buckets` / `--workers 12` unchanged; do not add redundant flags or `workers=None`. |
| **`B3`** | **Fix 4-Digit Term Row Verdict Regex** | `E:\zet\scripts\book-digest\term-steps.ps1:270` + `term-steps.tests.ps1` | Change `^(.+-r\d{3}-).*$` to `^(.+-r\d+-).*$`. Add Pester regression tests using real job-prefixed names (`t1000-r999-self.json`, `t1000-r1000-self.json`), verifying freshness and neighboring-row isolation. Runs live from repo (no Rust rebuild). |
| **`B4`** | **Measure `math-notation` by Printed Chapter Before Changing Rust** | `E:\zet\tools\zt-digest\src\math.rs:1388-1407` | Measure `notation/job.md` candidates & bytes per printed chapter on the prepared Rudin pilot first. Only if late chapters are starved, allocate the fixed sentence budget across nonempty chapters first rather than in raw file order (not per-section `20` × `250`). |
| **`B5`** | **Fix Step 5b Index-Line Guard & Document Real Timeout/Lease Recovery** | `verify-skeleton` / `skeleton.rs`, `quality-and-recovery.md` | Require native `skeleton -Step apply` dry-run as the Step 5b acceptance check (catching Group 177-style rendered index-line R2 faults) and fix long immutable headings properly. Remove chunked-reorder advice; document post-timeout receipt/tree reconciliation, mid-apply Boundary `state.json` reconciliation, and 7,200s lease awareness (`Step 4a` / `3g`). |
| **`B6`** | **Qualify Ch. 1–3 Rudin on Fully Isolated ZT + Scholar Targets First** | Scholar Archive + `D:\zt-test\...` | Manually archive `Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3` (marked as Ch. 1–3 excerpt) into an **isolated** Scholar Archive target alongside a copied ZT box (`D:\zt-test\...`), run the pilot with explicit layer flags and independent Rudin gates (`140` main items, `75` exercises, `1.19` Appendix proof, `blocking == 0`), then OCR + archive full Rudin. |
| **`B7`** | **Treat 1-Book & Multi-Unit Stages Honestly via Measurement** | `terms-merge`, `organize`, `skeleton`, `3c`/`3e`/`3f`/`5-pre`/`5c`/`5d`/`6c-2` | Record exact input bytes, judgment counts, and memory/latency on the pilot (`terms/merge.json`, `skeleton/job.md`, `organize/survey.md`, Figures `list.md`, Bridge `eligible/selected/omitted`, `math -Step check`) instead of calling them "compact JSON". Keep `zt-literature-organize`, `zt-model-illustrate`, and `zt-term-sync` external. |

---

## 1. Econ vs. Math Swarm Job-Map Comparison & Complete Fixed-Range Table

### 1.1 Structural Comparison (`/zt-econ-digest-swarm` vs. `/zt-math-digest-swarm`)

Both workflows share `zt_digest_swarm_core.py`, `ZtBatchSession`, UTF-8 no-BOM guards, serialized coordinator commits, and `gemini-4-hydrogen-high` executors:

- **Shared identical mechanics:** `0a` Preflight/Backup, `0b` Figure-Explain, `1a-1` Terms Explore, `1a-2` Cited List Read, `1b` Terms Merge, `2a` Digest Reading Notes (profile-specific writer contract), `2b` Per-Group Cards Check, `3c-1..9` Role-Separated Model Compiler + Explain, `4a` Cards-Book, `4b` Links + Cited Cards + Term Cards (Step 4c `link-check` permanently removed in both), `5a` Organize, `5b` Skeleton, `5c` Figures, `5d` Bridge + Term-Link, `6a–6d` Audit/Finalize/Cleanup/Verify, `6.5` Tail-Lists.
- **Econ-only stages:** `2.5` `#model-map` (**1 Gemini 4 Neon Medium call/book**), `3a` Events, `3b` Findings, `3d` Evidence-Link, and `7a–7d` Internalized Post-Digest Model Passes (`post-triage`, `post-hygiene`, `post-import`, `post-dialogue`, `post-report`).
- **Math-only stages:** `0d-1` `#math-index` + `math-index-join` (+ repair wave), `0d-2` `math-skeleton-apply`, `0d-3` `#math-notation`, `3e` `#math-boundary` + fresh `#math-boundary-review`, `3f` fresh `#math-proof` (+ repair wave), `3g` `models-explain-drain`, `5-pre` `#math-theory` (between Step 4b and Step 5a), and `6c-2` `math-check` (between `finalize -Step final` and `cleanup-run`, verified by `math_audit["blocking"] == 0` in `6d` and read-only `math -Step check` in `6.5`).

### 1.2 Complete Job Map (Distinguishing Hard Caps, Soft Packing Targets, and 1-Book Exceptions)

Entries marked `[*]` are **book-scoped** exceptions to book-size-independent scaling. Entries marked `(~)` are **soft packing targets** where indivisible groups/sections or final lines can exceed the target.

| Step | Stage | Worker Pool & Model | Task Range per Worker / Job | Cap Kind | Source of Size / Bound |
|---|---|---|---|---|---|
| **0a** | Preflight & Backup | Coordinator (`0 LLM`) | Whole batch manifest | Deterministic | `preflight --backup --dry-run` |
| **0b** | Figure-Explain | `#figure-explain` (Hydrogen High) | **≤8 images** | Hard cap | `IMAGES_PER_JOB = 8` (`figure_explain.rs:25`) |
| **0c** | Prepare | Coordinator (`0 LLM`) | 1 book/call (~25k chars, ≤3 units/group) | Soft target `(~)` | `--max-chars 25000 --max-units 3` |
| **0d-1** | Math Index *(math)* | `#math-index` (Hydrogen High) | **1 slice (~30k chars, whole groups)**; waves ≤12 | Soft target `(~)` | `-IndexChars 30000` (`math.rs:535`) |
| **0d-2** | Math Skeleton *(math)* | Coordinator (`0 LLM`) | 1 book/call | Deterministic | `math-steps.ps1 -Step skeleton` |
| **0d-3** | Math Notation *(math)* | `#math-notation` (Hydrogen High) | **1 book[*]** (≤80 distinct `(symbol, meaning)` pairs) | Book-scoped / hard row cap | `MaxSymbols = 80` (`math.rs:709,2865`) |
| **1a-1** | Terms Explore | `#terms-explore` (Hydrogen High) | **1 range (~30k UTF-16 chars, whole sections)**; waves ≤12 | Soft target `(~)` | `-ExploreChars 30000` (`terms.rs:360`) |
| **1a-2** | Cited List Read | `#cited-list` (Hydrogen High) | **1 entry = 4 `then` × ~60 lines / 12k chars** (up to 75/15k if overshooting line) | Soft target `(~)` | `cited.rs:519` |
| **1b** | Terms Merge | `#terms-merge` (Hydrogen High) | **1 book[*]** (all explorer rows; fresh context; waves ≤12) | Book-scoped `[*]` | 1 merge job/book |
| **2a** | Digest Notes | `#digest` (Hydrogen High) | **1 group (~25k chars, ≤3 units)** via `--slices-out` (`B2`) | Soft target `(~)` | `prepare` + `_build_layer_slices_manifest` |
| **2b** | Offline Cards | Coordinator (`0 LLM`) | Per-group offline check | Deterministic | `layer cards start` |
| **2.5** | Model Map *(econ)* | `#model-map` (**Neon Medium**) | **1 book[*]** (read-only JSON map) | Book-scoped `[*]` | 1 packet/book |
| **3a–3b** | Events / Findings *(econ)* | `#events-findings` (Hydrogen High) | **3 digest groups** (Findings: ≤16 cands **per group** = ≤48/job) | Hard cap | `-GroupsPerJob 3`, `finding.rs:11` |
| **3c-1** | Models Brief | `#models-brief` (Hydrogen High) | **1 model / math unit** | Hard cap | `brief-job.md` |
| **3c-2** | Models Architect | `#models-architect` (Hydrogen High) | **1 book's ready batch[*]** *(fix `B1`: cap packet emission)* | Book/batch-scoped `[*]` | `cmd_models_architect_jobs:2781` |
| **3c-3..8** | Models Writer (Fill/Derive/Split/Close/Explain) | `#models-writer` (Hydrogen High) | **1 model / math unit** | Hard cap | per-unit `ALLOW` / `explain` |
| **3c-5** | Independent Review | `#models-reviewer` (Hydrogen High) | **Econ:** ≤12 parts/cards · **Math:** **all `推导` targets of 1 unit** (`fresh context`) | Unit-scoped (unbounded targets) | `compiler.rs:4144,2059` |
| **3c-9** | Models Finish | Coordinator (`0 LLM`) | Serialized per book | Deterministic | `models-finish --strict-head-r2` |
| **3d** | Evidence-Link *(econ)* | Coordinator (`0 LLM`) | 1 book/call | Deterministic | `evidence-link` |
| **3e** | Math Boundary *(math)* | `#math-boundary` + `#math-boundary-review` | **Write:** **≤4 units/job** · **Review:** **all `supplied` parts of 1 batch** | Unit/batch-scoped | `math.rs:1536,1698` |
| **3f** | Math Proof *(math)* | `#math-proof` (Hydrogen High) | **≤4 formal results/job** (+1 repair wave if needed) | Unit-scoped | `math.rs:1962` |
| **3g** | Explain Drain *(math)* | `#models-writer` (Hydrogen High) | **1 explain unit** | Hard cap | `models-explain-drain` |
| **4a** | Cards-Book | `#card-cycle` (Hydrogen High) | **~40 Cards** in **≤12-Card `then` parts** (oversized single group stays whole); **16** orphan; **8** fix | Soft group / hard fix | `card.rs:3502` |
| **4b-1a** | Links | `#step4b-link-cited` (Hydrogen High) | **≤3 groups** or **~30 gaps** (single >30-gap group stays whole) | Soft target `(~)` | `Join-LinkJobs` (`layer-steps.ps1:165`) |
| **4b-1b** | Cited Cards | `#step4b-link-cited` (Hydrogen High) | **≤48 works = 4 `then` × ≤12 works** | Hard cap | `-PerJob 12, 4 msgs` |
| **4b-2** | Term Cards | `#step4b-term-cards` (Hydrogen High) | **Concept:** **≤48 terms (4 × 12)** · **Math:** **≤2 terms** + self-review | Hard cap | `-PerJob 12 -MathPerJob 2` |
| **5-pre** | Math Theory *(math)* | `#math-theory` (Hydrogen High) | **1–4 Theory Cards** (`chunks(4)`), ≤7 `main_results`, all chapter order + thm/def headers | Hard card count / variable prompt | `math.rs:2366-2395` |
| **5a** | Organize | `#organize` (Hydrogen High) | **1 book[*]** (thesis ≤40 chars, notes only) | Book-scoped `[*]` | `organize/survey.md` |
| **5b** | Skeleton | `#skeleton` (Hydrogen High) | **1 book[*]** (summaries ≤31 chars; index lines ≤40 chars) | Book-scoped `[*]` | `skeleton.rs:204,315` |
| **5c** | Figures | `#figures` (Hydrogen High) | **≤80 Cards/job** + **whole book `list.md`** | Hard card cap + book list | `figures.rs:615,656` |
| **5d-1** | Bridge Judge | `#bridge` (Hydrogen High) | **≤12 sources/job** (from ≤60 sources/book × ≤5+2 candidates) | Hard job cap / 60-source book cap | `bridge.rs:574,688,731` |
| **5d-2** | Term-Link | Coordinator (`0 LLM`) | 1 book/call (all Bridge published first) | Deterministic | `second_cards_changed == 0` |
| **6a–6d** | Audit, Fix, Finish, Verify | `#card-cycle` (`6b`: **≤8 Cards/job**); else `0 LLM` | Fix **≤8 Cards/job**; `6c-2` `math-check` (`0 LLM`) | Hard fix cap | `PerJob = 8`; `math_audit["blocking"] == 0` |
| **6.5** | Tail-Lists | Coordinator (`0 LLM`) | 1 book/call (splits two lists if `>1,000` each or `>1,900` sum; escalates `>2,000` single move) | Hard 2,000 rename cap | `zt_digest_swarm_core.py:4821,4854`, `batch.rs:47` |
| **7a–7d** | Post-Digest *(econ)* | `#post-hygiene`/`#post-import` (**1 book[*]**); `#post-dialogue` (**≤12 pairs/msg**) | `12` pairs/msg + mandatory coordinator audit | Book `[*]` / Hard cap | `pairs.slice(i, i + 12)` |

---

## 2. Empirical Lessons from *Microeconomic Theory* (`mascolell1995microeconomic`)

The large economics textbook digested in this workspace on 2026-11-30 – 2026-12-01 is Mas-Colell, Whinston & Green (1995), ***Microeconomic Theory*** (`mascolell1995microeconomic`, Scholar Archive `wid=26566`, `fid=83`, `1,286,427` prepared characters across `264` groups, `65` models, `1,266` terms, `380` cited works, `5,406` cards → `5,484` after external `zt-literature-organize`). *(By contrast, `Books/Macro (Kaplan)` `wid=30030`/`fid=2403` in Scholar Archive has no digest run yet.)*

Seven concrete operational lessons emerged from the MWG artifacts and coordinator transcript:

1. **Step 0 source normalization is mandatory:** Dry-run `prepare` caught 4 coverage ellipsis flags (verified original), 22 TOC `# ` headings, and missing/clipped section headings (`Preface`, `19.F`, 4 clipped sections), repaired and relinked in Scholar Archive before Step 0c.
2. **Wave sizing in Step 2a & Step 3c:**
   - Step 2a ran `55` Digest buckets across `264` groups (~4–5 groups/worker) rather than `1` group/worker; switching to `--slices-out` enforces the intended `1`-group slice cleanly.
   - Step 3c ran 4 bounded waves (`17 + 16 + 16 + 16` via `--take`): `17` models committed in Wave 1 (`models-finish` still exited `1` because `48` open units remained in the book), and `64/65` models committed across the four passes before `67|b` required a targeted `-Rebuild`. This establishes operational feasibility of ~16-unit architect passes (not an A/B quality measurement).
3. **Silent-parked workers in Step 4a (`50` jobs):** Worker `cb1-10` finished job `fix-19` and parked in `waiting` before starting `fix-20`; `progress --jobs` caught the missing output, `cb1-10` was retired, and replacement `cb2-1` completed `fix-20` and `fix-21`.
4. **4-digit Term ID regex bug (`term-steps.ps1:270`):** At `1,266` terms (`>= 1,000`), `$stem -replace '^(.+-r\d{3}-).*$', '$1'` failed to bind `234` verified `{"ok":true}` self-review verdicts (`r1000+`), requiring manual binding and reopening `132` units.
5. **Step 5b Skeleton rendered-line R2 failure on Group `177`:** `verify-skeleton` checks only `models` and `events`, missing native [`skeleton.rs:314-318`](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L314-L318), which enforces R2 (`<= 40` chars) on `- 第 N 组（<chapter>）：<says> → [[anchor]]`. MWG Group `177`'s fixed prefix alone measured `42` chars, failing `sk-1` until bypassed during recovery.
6. **Large-subtree `240s` MCP deadline (`place.rs` + `tail-lists`):**
   - `term-cards -Step apply` timed out (`>240s`) reordering `189` out-of-order cards under `1|b` (`1,266` children, because `reorder_side` in [`src/place.rs:528-531`](file:///E:/zet/src/place.rs#L528-L531) shifts every occupied child slot). A bounded 15-swap/30-card chunked trial **also timed out at `242.5s`** (and `reorder_side` requires the full sibling list). Only full atomic `reorder` via direct `zt` MCP succeeded (`548.6s`).
   - `tail-lists` hit the `240s` `zt-digest call` deadline moving `1|b` (`1,278` cards, rewriting `57,968` link macros); direct `zt` MCP `move_span` succeeded in `254.6s`. Note that `tail-lists` (`split_batches`) splits *two list moves* when both lists exist and either `> 1,000` or their sum `> 1,900`, and escalates if a single move exceeds `2,000` cards (`src/batch.rs:47`), while `240s` (`mcp.rs:89`) is the per-exchange transport deadline.
7. **Ledger settled ≠ `verify` green (`gaps=2`):** MWG settled all `2,170` ledger units (`0` placeholders, `0` broken links), yet [`verify_report.json`](file:///D:/zt-digest/mascolell1995microeconomic/swarm-artifacts/verify_report.json) finished `ok=false, complete=false, quality_complete=false, gaps=2` because `2` decorative unlabeled Part-divider images (`kind: "logo"`, [`figures.rs:332`](file:///E:/zet/tools/zt-digest/src/figures.rs#L332)) receive no citation and are flagged `unmatched` by [`finalize.rs:1363`](file:///E:/zet/tools/zt-digest/src/finalize.rs#L1363). Recognizing them as `logo` at 0b does *not* clear Finalize/Verify.

---

## 3. Baby Rudin Readiness & Archive Prerequisites

Checking `E:\google_scholar_archive\data\archive.sqlite3` (`works` and `work_files`) confirms:

- **Not in Scholar Archive yet:** No Rudin work or file record exists in `archive.sqlite3`.
- **Disk assets:**
  - Full PDF: [`E:\Principles of Mathematical Analysis Third Edition.pdf`](file:///E:/Principles%20of%20Mathematical%20Analysis%20Third%20Edition.pdf) (`2,067,761` bytes, ~330 pages).
  - Ch. 1–3 pilot bilingual OCR: [`Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md`](file:///E:/OCR_Bilingual/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md) (`300,067` bytes, `248,225` chars, `5,823` lines, `80` headings, `28` relative image refs).

**Qualification sequence (`B6`):**
1. **Isolate both write targets for the Ch. 1–3 pilot:** Because `0b figure-explain` saves into Scholar Archive (`explain-save`) and `pdf-ocr-archive` defaults to the live Scholar root (and handles books manually), create **both** an isolated copied ZT box (`D:\zt-test\...`, `ZT_CONFIG_DIR`) **and** an isolated Scholar Archive target/service. Archive the Ch. 1–3 slice explicitly as a Ch. 1–3 excerpt of Rudin (3rd ed.).
2. **Qualify the Ch. 1–3 pilot first:** `/zt-math-digest-swarm` has unit tests only (`copied-box Rudin pilot pending` in [`zt-math-digest-swarm-job-map.md`](file:///E:/zet/docs/agents/zt-math-digest-swarm-job-map.md#L10)). Run Step 0 (`preflight --backup --dry-run` with pinned archive/backup dirs) → Step 6.5 on Ch. 1–3, explicitly logging which layers are enabled vs. excluded (`figures`/`bridge` disabled in [`math-digest-p1a-design.md`](file:///E:/zet/docs/math-digest-p1a-design.md) must not be claimed as full-book Figures/Bridge qualification).
3. **Then OCR, archive, and digest full Rudin:** Run `mineru-windows-ocr` + `pdf-ocr-bilingual-swarm` on the 330-page PDF, archive it manually into Scholar Archive, clear all `preflight --dry-run` flags, and run `/zt-math-digest-swarm`.

---

## 4. Risk Assessment & Scoped Updates

### 4.1 Verified Large-Book Risks

| Severity | Risk on Big Math Books / Full Rudin | Code Evidence |
|---|---|---|
| **High** | **Unbounded `#models-architect` packet (`B1`).** `cmd_models_architect_jobs` combines all recovered + new `todo` models of a book into 1 worker; naively lowering `models-start` defaults breaks `models-finish` intermediate waves and `test_zt_econ_swarm.py:2088`. | [`zt_digest_swarm_core.py:2597-2792,3544`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L2597-L2792), [`test_zt_econ_swarm.py:2088`](file:///C:/Users/chenx/.gemini/config/skills/zt-econ-digest-swarm/scripts/test_zt_econ_swarm.py#L2088) |
| **High** | **4-digit Term verdict regex bug (`B3`).** `-r\d{3}-` fails at `>= 1,000` terms (`r1000+`). | [`term-steps.ps1:270`](file:///E:/zet/scripts/book-digest/term-steps.ps1#L270) |
| **High** | **Step 2a multi-group collapse if `--workers` stays default `12` (`B2`).** Using `--slices-out --max-concurrent 12` avoids it immediately with zero core changes. | [`zt_digest_swarm_core.py:1562-1706,5168`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L1562-L1706) |
| **Medium** | **Step 5b native index-line R2 fault (`B5`).** `verify-skeleton` ignores `chapters` index lines (`- 第 N 组（<chapter>）：...`), which failed at `42 > 40` on MWG Group `177`. | [`skeleton.rs:314-318`](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L314-L318), [`zt_digest_swarm_core.py:4003`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4003) |
| **Medium** | **`math-notation` early-chapter cutoff (`B4`).** `step_notation` breaks globally at `count >= 200` (`math.rs:1395`); on raw Ch. 1–3 Rudin text, `56+93+71=220` lines already match (hitting `200` at line `5,379`). | [`math.rs:1388-1407`](file:///E:/zet/tools/zt-digest/src/math.rs#L1388-L1407) |
| **Medium** | **Variable packet sizes & 7,200s lease horizon (`B5`, `B7`).** `terms-merge` (MWG `272 KB`, `2,299` rows), `skeleton` (MWG `387 KB`), Figures `list.md` (whole book), Bridge (`60×5+2` = up to `84` pairs/job, omitting `>60` eligible sources), `3c` review (`all_targets` of 1 unit), `3e`/`3f` (`4` units + batch supplied review), `5-pre` (`chunks(4)`), and `Step 4a` / `3g` `7,200s` leases can grow on dense books. Mid-apply Boundary interruptions before `state.json` save (`math.rs:1727`) leave cards without persisted state. | [`figures.rs:615`](file:///E:/zet/tools/zt-digest/src/figures.rs#L615), [`bridge.rs:574,688`](file:///E:/zet/tools/zt-digest/src/bridge.rs#L574), [`math.rs:1680-1727,2374`](file:///E:/zet/tools/zt-digest/src/math.rs#L1680-L1727), [`ledger.rs:6767`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L6767) |
| **Medium** | **Whole-book verification memory/latency & `240s` MCP calls.** `math` audit holds all `get_model` replies + `chunks(100)` exercise reads; `>1,000`-card subtrees can exceed `240s` `zt-digest call` deadlines. (Note: `t-100.json` has **no** 2-digit ceiling; [`ps.rs:439`](file:///E:/zet/tools/zt-digest/src/ps.rs#L439) and [`zt_math_swarm.py:456`](file:///C:/Users/chenx/.gemini/config/skills/zt-math-digest-swarm/scripts/zt_math_swarm.py#L456) support `>=100`.) | [`math.rs:2614,2656`](file:///E:/zet/tools/zt-digest/src/math.rs#L2614), [`mcp.rs:89`](file:///E:/zet/tools/zt-check/src/mcp.rs#L89) |

### 4.2 Scoped Small Updates

1. **`E:\zet\scripts\book-digest\term-steps.ps1:270` (`B3`):** One-line fix `-r\d{3}-` → `-r\d+-` (+ `term-steps.tests.ps1` regression for `r999`/`r1000` with job prefix and freshness check). Runs live from repo.
2. **`zt_digest_swarm_core.py` (`B1`):** Keep `models-start` defaults intact; update `cmd_models_architect_jobs` to bound emitted architect packet size (counting filtered `todo` units across recovered + new claims, e.g., `--max-models-per-architect 16`) **or** add explicit intermediate-wave commit status if sequential claim-and-finish waves are desired. Update both econ & math skill docs and tests if any shared contract changes.
3. **`zt-math-digest-swarm` docs (`B2`, `B5`, `B6`, `B7`):**
   - Switch Step 2a `digest` dispatch guidance to `layer digest start --jobs-out ... --slices-out ... --max-concurrent 12` (no core Python change).
   - Require native `skeleton -Step apply` dry-run in Step 5b; document `240s` timeout tree/receipt reconciliation, Boundary pre-`state.json` card/receipt reconciliation, `7,200s` Step 4a/3g lease awareness (`reclaim`), and two-target pilot isolation (`B6`).
4. **Deferred / Pilot-Gated (`B4`):** Measure `notation/job.md` per printed chapter, `math-audit` peak memory/time, Figures `list.md` bytes, Bridge `eligible/selected/omitted`, and dense `math-theory`/`3e`/`3f` packet sizes during the Ch. 1–3 Rudin pilot before touching Rust (`math.rs` / `place.rs`).

---

## 5. Qualification & Release Checklist

1. **PowerShell & harness tests (live from repo for `B3`):**
   - Run `Invoke-Pester E:\zet\scripts\book-digest\tests\term-steps.tests.ps1` (with new `t1000-r999-self.json` / `t1000-r1000-self.json` cases) and `node E:\zet\scripts\book-digest\tests\framework-harness.mjs`.
2. **Swarm core & variant tests (for `B1` and any shared core/doc change):**
   - Run `python3 test_zt_math_swarm.py` and `python3 test_zt_econ_swarm.py` (testing bounded architect emission across recovered + new batches, 13-group `digest` `--slices-out` 12+1 waves, and preserved `models-start` `[64, 1]` econ behavior).
   - Sync both `docs/agents/zt-math-digest-swarm-job-map.md` and `docs/agents/zt-econ-digest-swarm-job-map.md` (plus skill `SKILL.md` / `references/`) if shared core behavior changes.
3. **Repo Wiki & Rust release gates (only if Rust touched):**
   - Run `node ~/.claude/skills/project-wiki/scripts/wiki.mjs check` (`0` stale blocks) in the same commit as any code change.
   - Only if `B4` (`math.rs`) or `place.rs` is modified: run `cargo test` in `E:\zet\tools\zt-digest` and rebuild/deploy per [`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md#L195-L207).
4. **Isolated Copied-Box Ch. 1–3 Baby Rudin Pilot (`D:\zt-test\...` + isolated Scholar target):**
   - Verify `preflight --backup --dry-run`, `math-index` expected inventory (`140` numbered main-text items, `75` exercises, unnumbered items, Theorem `1.19` Appendix proof attachment), Ch. 2 exercise/hint readback, `verify` exit `0`, `math_audit["blocking"] == 0`, `tail-lists` clean, and log exact enabled vs. excluded layers and packet/memory measurements before running full Baby Rudin.

---

## 6. Astra Adversarial Audit & Adjudication (`A1`–`A21`, `R1`–`R3`)

Astra (`gpt-6.2-astra`, `reasoning_effort="high"`, standard tier; session `01a236c7-939d-7722-b367-d49b01664c9a`) audited the initial draft in read-only mode against `zt_digest_swarm_core.py`, `zt_econ_swarm.py`, `zt_math_swarm.py`, both Python test suites, `term-steps.ps1`, `math.rs`, `skeleton.rs`, `figures.rs`, `bridge.rs`, `place.rs`, `batch.rs`, `mcp.rs`, MWG artifacts/transcript, Rudin disk files, and Scholar Archive.

### 6.1 Accepted Findings (`A1`–`A21`)

| Astra `#` | Severity | Verified Against Code/Logs | Resolution Folded Into Proposal |
|---|---|---|---|
| **#1–#3** | `BUG` | True (`zt_digest_swarm_core.py:2597,2636,2781,3544`; `test_zt_econ_swarm.py:2088`; MWG `L1469`) | **Accepted (`A1`–`A3`):** Redesigned `B1` so `models-start` defaults & `models-finish` gate stay intact while bounding architect packet emission across recovered + new `todo` units. |
| **#4** | `OVERDESIGN` | True (`zt_digest_swarm_core.py:1562-1706,5168`) | **Accepted (`A4`):** Dropped new flags / `workers=None` in `B2`; adopted existing `layer digest start --slices-out --max-concurrent 12`. |
| **#5** | `BUG` | True (`term-steps.ps1:212,267-271`; `term_cards.rs:3178`) | **Accepted (`A5`):** Kept 1-line regex fix `B3` and corrected §5 test filenames to job-prefixed `t1000-r999/1000-self.json`. |
| **#6** | `INCONSISTENCY` | True (MWG `L446,L3200,L3335,L3347`) | **Accepted (`A6`):** Corrected §2 MWG facts (`55` Digest buckets, `17` in Wave 1, `64/65` across 4 passes, `fix-19`/`fix-20` separate jobs on `cb1-10` → `cb2-1`), framing `16` as feasible rather than A/B quality-proven. |
| **#7** | `BUG` | True (`math.rs:69,709,1369,1388`; Rudin Ch. 1–3 `56+93+71=220`, #200 at L5379) | **Accepted (`A7`):** Made `B4` measurement-gated by printed chapter on the prepared pilot; dropped naive `20/section × 250` cap. |
| **#8–#9** | `BUG` / `INCONSISTENCY` | True (MWG `L4293,L4315,L4535`; `place.rs:512-531`; `batch.rs:47`; `mcp.rs:89`) | **Accepted (`A8`–`A9`):** Removed failed chunked-reorder advice (`242.5s` timeout); separated `1,000`/`1,900`/`2,000` card thresholds from `240s` MCP deadline. |
| **#10** | `BUG` | True (`figures.rs:332`; `finalize.rs:1363`; `verify_report.json:14`) | **Accepted (`A10`):** Clarified MWG `verify` failed (`ok=false, gaps=2`) due to `logo` images and recognizing `logo` at 0b does not clear `verify`. |
| **#11–#12** | `GAP` | True (`pdf-ocr-archive/SKILL.md:8,97`; `math.rs:593,2800`; `math-digest-p1a-design.md:165-169`) | **Accepted (`A11`–`A12`):** Required dual ZT + Scholar isolation and independent Rudin Ch. 1–3 inventory/fidelity gates + explicit layer-exclusion reporting in `B6`/§5. |
| **#13** | `BUG` | True (`skeleton.rs:314-318`; `zt_digest_swarm_core.py:4003`; MWG `L4355`) | **Accepted (`A13`):** Added MWG Group `177` (`42 > 40` index-line R2 fault) to §2 and required native `skeleton -Step apply` dry-run in `B5`. |
| **#14–#16** | `GAP` / `INCONSISTENCY` | True (MWG `merge.json`/`skeleton/job.md`/`organize/survey.md`; `cited.rs:519`; `card.rs:3502`; `finding.rs:11`; `math.rs:1536,1962,2374`; `compiler.rs:4144`) | **Accepted (`A14`–`A16`):** Distinguished hard caps, soft packing targets, and book-scoped `[*]` stages with real MWG byte counts and 4-unit/`all_targets` caveats. |
| **#17–#20** | `GAP` | True (`zt_digest_swarm_core.py:3400,3598,3632`; `ledger.rs:6767`; `math.rs:1680-1727,2614,2656`; `figures.rs:615`; `bridge.rs:574,688`; `ps.rs:439`) | **Accepted (`A17`–`A20`):** Documented 7,200s Step 4a/3g lease horizon, mid-apply Boundary `state.json` recovery, Figures `list.md` + Bridge `60×5+2` scaling, whole-book memory/latency measurement, and confirmed no `t-100` filename cap. |
| **#21** | `INCONSISTENCY` | True (`workflow-principles.md:195-207`) | **Accepted (`A21`):** Added `math-digest-swarm-large-book-proposal.zh.md`, `framework-harness.mjs`, `term-steps.tests.ps1`, `wiki.mjs check`, and econ map sync to §5. |

### 6.2 Refuted Overdesign / Over-Defending (`R1`–`R3`)

While Astra's factual findings (`#1`–`#21`) are verified, three implementation extensions implied by those findings are **refuted** under [`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md) ("Keep it simple / Do not overbuild"):

1. **`R1` (against building automatic mid-wave lease-renewal machinery for `#17`):** Step 4a (`cards-book`) already enforces an explicit `lease_until <= now + 60` check (`zt_digest_swarm_core.py:3632`) and recovers cleanly via `ledger reclaim` (proven on MWG). Adding a background lease-renewal loop in Python is overbuilding; documenting 7,200s wave sizing and `reclaim` recovery suffices.
2. **`R2` (against changing `figures.rs`/`finalize.rs` for decorative `logo` exclusions in `#10`):** Keeping `verify`'s `gaps == 0` gate strict is right, and altering Rust `figures`/`finalize` figure-classification contracts is out of scope for this small-update pass; recording the MWG `logo` gap behavior accurately suffices unless the owner requests a separate `figures`/`finalize` change.
3. **`R3` (against building an automated Boundary archive-diff reconstructor for `#18`):** Carrying the existing receipt-and-live-card reconciliation procedure in `quality-and-recovery.md:44` + one resume test suffices; building a speculative new Python archive-reconstruction subsystem before any pilot failure is over-defending.
