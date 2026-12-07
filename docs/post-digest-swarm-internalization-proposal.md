# Proposal: Internalizing Post-Digest Skills into `zt-econ-digest-swarm` (Gemini 4 Hydrogen High)

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Locked & Implemented (Phases 1 & 2) — all owner decisions `S1`–`S8` agreed (2026-11-28); Phase 3 Wave 3 Rust ports deferred per roadmap |
| **Date** | 2026-11-28 |
| **Repo baseline** | `zt-check 0.24.0`, `zt-digest 0.66.0`, `zt-econ-digest 6.12.13` (Level 2 `formal-v2` + Level 3 `empirical` + Post-Digest Binary Internalization Waves 1 & 2 + `S1`/`S7` closures) |
| **Empirical baseline** | **887 live `gemini-4-hydrogen-high` worker transcripts** (2026-11-18–27), Astra's Hydrogen-vs-Claude Model-step audit (`9479fbf8`), the 41-model L2 `formal-v2` Hydrogen rebuild (`0a3e79f3`), **live read-only `zt-check` audit of 17 fresh un-restructured `formal-v2` models & fresh `empirical` models (`bell2019tax/4\|a`)**, the 103-paper Hydrogen visual OCR audit (`feb7543d`), and the 10-paper IOF `zt-post-digest` batch (`docs/model-passes/*.md`, 2026-11-27) |
| **Chinese edition** | [`docs/post-digest-swarm-internalization-proposal.zh.md`](post-digest-swarm-internalization-proposal.zh.md) (shared decision IDs `S1`–`S8` and section numbering `§0`–`§8`) |
| **Related docs** | [`docs/econ-digest-efficiency-proposal.md`](econ-digest-efficiency-proposal.md) (`O1`–`O6`), [`docs/formal-models-proposal.md`](formal-models-proposal.md) (`F1`–`F8`, §9), [`docs/post-digest-binary-internalization.md`](post-digest-binary-internalization.md) (Waves 1–3), [`docs/agents/digest-job-map.md`](agents/digest-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) |

---

## 0. Executive Summary

**Core thesis:** Most low-level toil in `zt-post-digest` — including why an advanced model (Neon/Opus) currently has to touch Stages 1–3 before Stages 4 (`zt-model-import`) and 5 (`zt-evidence-dialogue`) can even start — comes from **two historical artifacts**:
1. **Upstream model over-splitting:** Step 2 (`digest`) splits a paper's models across 5–11 section-group Model Cards, which Step 3c (`models`) compiles separately into redundant parts.
2. **Legacy flat-spine post-processing (`zt-model-restructure`):** `zt-model-restructure` (Stage 3) was built for the old flat-main-line formal model compiler. A live read-only `zt-check` audit of **17 fresh, never-restructured Level 2 `formal-v2` models** shows **17/17 (100%) already pass `--stage restructure` and `--network` natively out of the digest**. Once pre-compile `model-map` (`S1`) stops over-splitting and three small template/gate gaps are closed inside `models-close` (`S7`), **Stages 1 (`fold`), 2 (`settings`), and 3 (`restructure`) ALL disappear as separate post-digest stages for new books**.

At the same time, **three downstream skills are intentionally kept separate from the digest workflow** — **`zt-literature-organize`** (except its purely mechanical Term-list & Cited-list tail placement), **`zt-model-illustrate`**, and **`zt-term-sync`** — both because upcoming updates specifically target those skills and because creative per-book tree organization and parametric diagram authoring belong on a stronger model (Neon/Opus).

### Final Locked Scope Split

| Category | Skills / Sub-passes | Execution Model | Status |
|---|---|---|---|
| **Internalized — Centerpiece Pre-Compile Unification** | **Pre-compile `model-map`** (between Step 2 and Step 3c, replacing post-hoc `zt-model-fold` per `O1` Option A) | **1 Gemini 4 Neon (Medium) (`gemini-4-neon-medium`) architectural call / book** + deterministic allocation + **Hydrogen (High)** canonical build | **Agreed (`S1`)** |
| **Retired from New-Book Post-Digest → Folded into Step 3c** | **Drop `zt-model-restructure` (Stage 3)** for new `formal-v2` + `empirical` + `model-map` books *(kept only as legacy repair skill)*; close empirical `**直觉**` leads / `**起点**` / `局限` anchors + wire `zt-check --settings`, `--network`, `--skip-shared` directly into Step 3c `models-close` | **Digest compiler (`zt-digest`) + Hydrogen Step 3c** *(zero extra post-digest stages for Stages 1–3)* | **Agreed (`S7`)** |
| **Internalized — Deterministic Mechanical Tail** | **Term list (`术语表`) & Cited list (`参考文献`) tail placement** (extracted from Stage 6: places Term list then Cited list at the tail of the top line, 0 LLM calls) | **Deterministic script / `zt-digest`** inside digest workflow | **Agreed (`S4`)** |
| **Internalized — Hydrogen Model-Quality Tail (Step 7)** | **1. Stage 4 (Scoped): `zt-model-import`** (hypothesis/data wiring + `imports.mjs`, escalating complex `manual: copy` rewrites)<br>**2. Stage 5: `zt-evidence-dialogue`** (empirical dialogue; incremental over current synced/same-book terms)<br>*(Transitional pre-`S1`/`S7` only: zero-move Settings/Style hygiene fallback; Stage 4b `model-explain` removed completely with no backup because Step 3c-8 already explains every Derivation part)* | **Hydrogen (High)** read-only / draft-JSON workers + deterministic coordinator engine (`zt_econ_swarm.py`) | **Agreed (`S2`, `S3`)** |
| **Explicitly Kept Separate (Outside Digest Workflow)** | **1. `zt-literature-organize` (creative book-specific organization):** source division hierarchy, crossers, nesting, summary lead rewrites/demotions<br>**2. `zt-model-illustrate` (Stage 7):** parametric SVG/HTML economic diagrams + light/dark visual verification<br>**3. `zt-term-sync`:** cross-book Term equivalence synchronization *(re-run incremental cross-book dialogue afterward when needed)* | **Stronger model (Neon / Opus)** — kept modular for upcoming skill updates | **Agreed (`S4`, `S5`, `S6`)** |
| **Dual-Track Standalone Orchestrator (`zt-post-digest`)** | **Track A (Canonical `S1`+`S7` books):** verify `post-triage` clean → skip Stages 1–3; verify/complete Step 6.5 `tail-lists` + Stages 4/5 (via swarm or standalone `S3` commands, resolving any `post_digest_handoff.json` escalations); run external creative Stage 6 (`zt-literature-organize`) and formal Stage 7 (`zt-model-illustrate`).<br>**Track B (Legacy / Escalated books):** run the full 7-stage sequence (`1. Fold` → `2. Settings` → `3. Restructure` → `4–7`), optionally delegating Stage 5 (and scoped Stage 4) to standalone `S3` Hydrogen commands after Neon/Opus finishes Stages 1–3. | **Stronger model (Neon / Opus)** + optional `S3` Hydrogen handoff | **Agreed (`S8`)** |

---

## 1. Deep Empirical Capability Profile of Gemini 4 Hydrogen (High)

### 1.1 Quantitative Telemetry Across 887 Live Hydrogen Workers (2026-11-18 to 2026-11-27)

Mined directly from `transcript.jsonl` across all `gemini-4-hydrogen-high` worker sessions in the Antigravity swarm environment:

| Worker Role | Sessions (`N`) | Avg Turns | Avg Tool Calls | `faults: 0` Hits | `faults > 0` Retries | Non-Zero Cmd Exits | Silent-Park Sessions | Avg Output Tokens | Empirical Verdict |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `Step 3c-8: Model Explain` | 15 | 8.5 | 14.7 | 36 | **0** | 9 | **0** | 13.8k | **A+ (Ideal)** — bounded, hard `explain-check` |
| `Step 5c: Figure Reader` | 12 | 6.7 | 15.9 | 39 | **0** | 2 | **0** | 17.4k | **A+ (Ideal)** — bounded packet, copy IDs |
| `Step 1: Terms / Cited` | 44 | 14.3 | 36.8 | 161 | 2 | 64 | **0** | 23.3k | **A+ (Ideal)** — structured extraction/matching |
| `Step 5a: Organize Decider` | 15 | 9.7 | 19.3 | 6 | **0** | 65 | **0** | 6.9k | **A** — read-only JSON decision |
| `Step 5d: Bridge Judge` | 16 | 23.8 | 85.3 | 86 | 24 | 34 | **0** | 79.2k | **A** — read-only 12-pair judgment packets |
| `Step 0: Figure-Explain (Vision)` | 16 | 90.6 | 176.4 | 127 | 9 | 62 | 3 (19%) | 39.5k | **A** — strong vision; needs bounded slice |
| `Visual / OCR Quality Audit` | 11 | 81.2 | 253.0 | — | — | 63 | 1 (9%) | 147.2k | **A** — caught subtle table/chart/sign bugs |
| `Step 3c-5: Independent Reviewer` | 147 | 12.7 | 31.2 | 418 | 26 | 367 | 3 (2%) | 38.9k | **A-** — strong *only* with fresh context |
| `Step 4b-1/2: Link/Cited/Term` | 32 | 31.6 | 128.0 | 411 | 141 | 122 | 2 (6%) | 111.4k | **B+** — converges via `SELF-CHECK` loops |
| `Step 3c-2: Model Architect` | 46 | 20.8 | 52.7 | 233 | 132 | 71 | **0** | 63.0k | **B+** — reliable *with* `validate` + `inventory.json` |
| `Step 2: Digest Writer` | 57 | 43.2 | 171.0 | 482 | 86 | 110 | 12 (21%) | 119.8k | **B** — solid; long sessions trigger silent park |
| `Step 4a/4c: Card & Link Cycle` | 43 | 24.6 | 46.6 | 157 | 154 | 2 | 2 (5%) | 80.8k | **B** — high retry rate on R2/R4/formula rules |
| `Step 3c-3/4/6/7: Model Writer` | 286 | 21.2 | 39.5 | 1,086 | 171 | **1,336** | **154 (54%)** | 39.9k | **B-** — high cmd/JSON churn & silent-park risk |

### 1.2 Five Behavioral Properties of Hydrogen That Govern Design

1. **Exceptional inside closed, packetized judge/check loops:**
   - In `Bridge Judge` (16 sessions, 0 silent parks), `Model Explain` (15 sessions, 36/36 `faults=0`, 0 silent parks), `Figure Reader` (12 sessions, 39/39 `faults=0`, 0 silent parks), and `Terms/Cited` (44 sessions, 161/163 first-pass clean), Hydrogen behaves as a fast, high-throughput, low-friction parallel worker.
   - In the 2026-11-26 `formal-v2` rebuild (`0a3e79f3`), once roles were strictly separated and backed by `inventory.json` + `FM1`–`FM6` + `blocking_head_r2`, Hydrogen cleanly compiled **41/41 Level 2 formal models (656 filed parts)** across 9 papers with **0 Layer 1 faults, 0 `zt-check --level formal` faults, and 0 broken links**.
2. **Strong multimodal *auditing*, not creative spatial/structural *authoring*:**
   - Across 103 papers (`feb7543d`), 8 Hydrogen workers visually inspected **3,224 rendered PDF page PNGs and 497 figure crops**, accurately detecting single-digit table slips (`0.435` vs. `0.439`), `†` vs. `*`, `colspan` column shifts, and reversed arrows.
   - Authoring parametric SVG/HTML coordinate geometry (`draw.mjs`) or designing bespoke book-level section architectures (`zt-literature-organize` crossers, floating tables, discussant appendices, demote-vs-rewrite leads) requires creative global judgment better suited to Neon/Opus.
3. **Silent-park ("emit-no-tool-call") hazard and command churn scale with stateful multi-step loops:**
   - `Model Writer` hit silent-park turns in **54% of sessions** (154/286; 13 needing explicit coordinator wakeups) and recorded **1,336 non-zero command exits** (105 JSON parse errors, 13 UTF-8 BOM errors).
   - **Design rule:** Never ask Hydrogen to run ad-hoc stateful multi-batch tree surgery (`apply_batch`, parking, masking, retyping, tracking rename maps, `delete_card into`). Have Hydrogen write **UTF-8 no-BOM declarative JSON/JSONL drafts** via `write_file`, while the deterministic coordinator (`zt_econ_swarm.py` + `zt-digest` / `zt-check`) executes every archive mutation sequentially.
4. **Role collapse destroys adversarial judgment (Astra Audit `9479fbf8`):**
   - When one Hydrogen worker handled brief + architect + writer + reviewer across up to 16 models in one context, its formal review catch rate collapsed to **0.0% (0/57 `fix`/`split` vs. 31.6% in Claude/DeepSeek)** and it accepted a truncated coefficient (`-3.4e-3` rendered as `-3.4`).
   - **Design rule:** Every internalized post-digest cognitive step MUST run in a **fresh-context, single-role worker** within a **fixed bounded packet** (`<= 12` dialogue pairs per message, or `1` compact book-level import/hygiene packet) — preserving `zt-econ-digest-swarm`'s *Invariant Executor Task Range* principle.
5. **Natural Chinese prose density causes R2/R3/R22 drift unless mechanically gated:**
   - Astra measured that Hydrogen naturally writes denser multi-clause Chinese prose (`93.2%` of Model Card heads failed R2 `>40` chars when R2 was non-blocking; even Neon Medium emitted 12 Stage 5 `**对应**` reason sentences in `c8a68ef6` that required post-pass R2 cleanup).
   - **Design rule:** Every internalized Hydrogen text output (`reason` sentences, `**引入**` descriptions, `**起点**`, `**直觉**` leads) MUST pass a **deterministic pre-apply lint check** (`zt-check` / R2/R3/R22 + `zt-check --draft-diff`) before committing.

---

## 2. Why Post-Hoc `zt-model-fold` Fails on Hydrogen — And Why Pre-Compile `model-map` Is the Centerpiece (`S1`)

### 2.1 The Domino Effect Observed Across Real Papers

In the 2026-11-27 10-paper IOF batch (`docs/model-passes/*.md`) and the 7-paper efficiency audit (`docs/econ-digest-efficiency-proposal.md`):

- **Unfolded papers required almost zero Stage 1–4 work:** `anton1995startups` (1 formal `formal-v2` model) passed Stages 1, 2, 3, and 4 with **0 writes**; `muendler2012employee` (1 empirical model) needed **0 moves** and only minor `**起点**` / `**直觉**` text additions.
- **Over-split papers triggered massive post-digest churn:**
  - `econ-digest-efficiency-proposal.md` (7 papers): **96 compiled heads → 25 surviving heads**, forcing **>390 duplicate Cards** to be deleted in Stages 2–3 (`bergin2026exchange`: 127 deleted; `furceri2026divide`: 154 deleted; `riboni2026presidential`: 72 deleted).
  - 2026-11-27 IOF10 batch (10 papers): **50 compiled heads → 31 surviving heads** (`chatterjee2012spinoffs` 7→2, `gottlieb2022career` 11→6, `levine2017smart` 7→4, `shaw2019productivity` 6→3, `babina2024entrepreneurial` 5→4).

### 2.2 Three Reasons Post-Hoc `zt-model-fold` (Step 7) Must NOT Run on Hydrogen

1. **Post-hoc fold *creates* the worst Stages 2–3 surgery instead of removing it:** Gluing 5 already-compiled 30-part models onto one head produces a 130–165 part model with 5 duplicate `数据`/`变量表`/`设计`/`规格：基准` trees (or 5 duplicate `符号表与读法`), 7 colliding `假设 1`/`假设 2` labels, and 6–11 nested chapter wrappers. Stages 4 and 5 **still cannot run** until someone executes heavy `apply_batch` + `delete_card into` dissolution while rescuing unique numbers and formulas from deleted copies.
2. **No deterministic semantic safety net on unlinked singletons:** `model-survey.mjs` frequently finds **zero structural links** joining split models (`babina2024entrepreneurial`: 5 unlinked singletons; `riboni2026presidential`: 11). A wrong fold decision (merging two distinct datasets/estimands, or missing an Appendix B proof head) **still passes `zt-check --stage fold` with exit 0** and silently corrupts Stages 2–5.
3. **Fragile multi-step retype state machine (pre-Wave 3):** Folding compiled heads today requires stripping `**结构**`, migrating `**引入**`, moving Idea-note chains to anchors, parking subtrees, masking Links across *all* referring heads, retyping 1 Card per call, and restoring rename maps — matching Hydrogen's highest-friction failure profile (54% silent-park / 1,336 cmd exits).

### 2.3 The Centerpiece Fix: Pre-Compile `model-map` with a 1-Call Neon Gatekeeper (`S1`)

Unify model identity **inside the digest workflow *between Step 2 (`digest`) and Step 3c (`models`)*** — before any model parts are built (`econ-digest-efficiency-proposal.md` `O1` Option A):

| Comparison | Post-Hoc `zt-model-fold` (Step 7) | Pre-Compile `model-map` (Between Step 2 & Step 3c) |
|---|---|---|
| **When model boundaries are decided** | After Step 3c compiles 5–11 separate models | **Before Step 3c builds a single part** (over compact Step 2 `model_fragments` + source outline) |
| **Duplicate Cards compiled & deleted** | 18–154 duplicate Cards/paper | **Zero** — each canonical model is compiled once |
| **Advanced model (Neon) workload** | Heavy multi-turn Stages 1–3 surgery (fold + dissolve + rewrite) | **1 tiny architectural call per book (~10 s)** to decide the canonical model table; **zero low-level Card editing** |
| **Hydrogen swarm unlock** | Blocked at Stages 2–3 on ~70% of papers | **Unlocks Hydrogen end-to-end across Step 3c + Stages 4–5** on nearly every paper |

- **Division of labor:** A single **Gemini 4 Neon (Medium)** (`gemini-4-neon-medium`) read-only worker per book inspects each book's compact `model_fragments` + source outline and emits the canonical `model-map.json` (plus explicit dispositions for zero-fragment sections, catching omissions like Goldsmith-Pinkham §VI). A deterministic script validates 100% fragment coverage and allocates canonical heads atomically. **Hydrogen (High)** then performs 99% of the token workload (Step 2 digest, Step 3c canonical compilation, Step 7 post-digest tail).

---

## 3. Why `zt-model-restructure` (Stage 3) Can Be Dropped for New Models (`S7`)

### 3.1 Live Read-Only Audit on Fresh Un-Restructured Models (`D:\zt`, 2026-11-28)

`zt-model-restructure` was designed for the legacy flat-main-line formal compiler (`设定 → 推导 → 命题`). Under the upgraded **Level 2 `formal-v2`** and **Level 3 `empirical`** compilers, the digest now builds the intuition spine, Side proof routes, and empirical evidence spine natively.

A live read-only `zt-check` sweep over **17 freshly built, never-restructured Level 2 `formal-v2` models** (sampled across all 9 formal books from `0a3e79f3`: `klette2004innovating`, `haltiwanger2013creates`, `acemoglu2018innovation`, `garciamacia2019destructive`, `akcigit2023happened`, `akcigit2025transformative`, `aghion2026nobel`, `jones2009burden`, `bell2019tax`) plus fresh un-post-digested **Level 3 `empirical`** models (`bell2019tax/4|a` and all unfolded IOF10 empirical models) proves:

| Live Read-Only Gate | Fresh `formal-v2` (17 models, never restructured) | Fresh `empirical` (`bell2019tax/4\|a` + unfolded IOF10 models) | Root Cause & Disposition |
|---|---|---|---|
| `zt-check --stage restructure` | **17 / 17 PASS (100%)** | **PASS (100%)** | Natively satisfied by the digest compiler |
| `zt-check --network` | **17 / 17 PASS (100%)** *(0 forward, 0 unanchored, 0 lead, 0 parts)* | **0 structural faults** — fails *only* on missing `**直觉**` (`lead`) on `数据`/`假说`/`设计`/`规格：基准` | Structural spine is clean; fix empirical skeleton template in `empirical.rs` |
| `zt-check --skip-shared` | 8 / 17 PASS *(only `R22` bare LaTeX & 4 `FM5`)* | Occasional `R22` bare LaTeX + `loose: 1` on off-spine `局限` | Pure card-form lint + `局限` anchor — **not** tree restructuring |
| `zt-check --settings` | **2 / 17 PASS** *(missing `记` symbol rows, `first`-appearance pointers, `repeat`, 1 `校准` inside `<head>\|a`)* | Fails *only* on missing `**起点**` (`start`) on `样本`/`测量`/`描述` | **Settings-table hygiene (Stage 2)** — fold `--settings` check into `models-close` |

Moreover, across all 10 IOF papers on 2026-11-27 (`docs/model-passes/*.md`):
- Every **unfolded** model required **0 tree moves** in Stage 3 (`anton1995startups/2|a` was **0 writes** across Stages 1–4).
- Every structural move in Stage 3 (dissolving 6–11 inner chapter wrappers, converting folded Model Cards into `第 k 章`, clearing `unanchored`) existed **solely because Stage 1 (`zt-model-fold`) glued split models together**.

### 3.2 Exact Retirement Contract (`S7`) — Three Small Compiler Closures + Preserved Gates

Retiring `zt-model-restructure` from the new-book workflow requires **zero loss of rigor** when paired with three small closures directly inside Step 3c (`zt-digest`):

1. **Empirical skeleton template alignment (`tools/zt-digest/src/model/empirical.rs` + `dsh-fill-instructions.zh.md`):**
   - Include `**直觉**` in the fill skeleton of `数据`, `假说`, `设计`, and `规格：基准` (making fresh empirical models pass `--network` **100% out of the box**, matching `formal-v2`'s 17/17 pass rate).
   - Include `**起点**` in the fill skeleton of data-tree children (`样本`, `测量`, `描述`), eliminating empirical `--settings` `start` faults.
2. **Off-spine `局限` anchor (`loose: 0`):** Pre-populate a plain reference line (`见设定 [[...]]` / `见设计 [[...]]`) in the `局限` card skeleton for both formal and empirical models.
3. **Wire `zt-check --settings`, `--network`, and `--skip-shared` (`R22`, `FM1`–`FM6`, `EM1`–`EM5`) into `models-close`:**
   - Bare LaTeX (`R22`), notation `first`/`notation` drift, missing `**起点**`/`**直觉**`, and other body-level settings/network/skip-shared faults are caught and repaired while the Step 3c writer is still open (structural filing faults like a misfiled `校准` card are flagged by `--settings` and escalated cleanly rather than moved during close) — eliminating **both** Stage 2 (`settings`) and Stage 3 (`restructure`) as standalone post-digest stages for new canonical models.
   - **Keep the read-only `zt-check` assertions (`--network`, `--settings`, `--premises`, `--stage restructure`, `--skip-shared`) at Step 7a triage** — we drop the *manual restructure stage*, never the *verification checks*.
4. **Legacy retention boundary:** Keep `skills/zt-model-restructure` intact as an **on-demand legacy repair skill** exclusively for the 166 older flat-spine formal heads in `D:\zt` or any book folded post-hoc before pre-compile `model-map` ships.

---

## 4. Stage-by-Stage Assessment of `zt-post-digest` (+ `zt-term-sync`)

### 4.1 Full Summary Matrix (Grounded in Live Audit, 2026-11-27 IOF10 Telemetry & Owner Decisions)

| Stage | Skill | Real Evidence (IOF10 + 17 Fresh `formal-v2` Audit) | Deterministic Tooling Today (`zt-check 0.24.0` / `zt-digest 0.66.0`) | Final Placement & Model Role |
|---|---|---|---|---|
| **Pre-3c / Stage 1** | **Model Unification** (`model-map` replacing `zt-model-fold`) | 50 → 31 heads in IOF10 (7/10 papers needed folds) | `model-survey.mjs` + `zt-check --stage fold`; `O1` Option A `model-map` proposed | **Internalized (`S1`, Agreed):** Replace post-hoc fold with **Pre-Compile `model-map`** (1 Neon call/book). Keep Step 7a read-only `model-survey` triage for legacy/unmapped books; escalate multi-head post-hoc fold to Neon. |
| **Stage 2** | `zt-model-settings` | Fresh `formal-v2`: 2/17 pass `--settings` (notation `first`/`notation` rows, `repeat`, 1 `校准`). Fresh `empirical`: only missing `**起点**` on `样本`/`测量` | `zt-check --settings --format json` (100% Rust) | **Fold into Step 3c `models-close` (`S7`, Agreed):** Wire `--settings` into `models-close` + add empirical `**起点**` template. Keep transitional Step 7b zero-move hygiene until `models-close` tightening ships. |
| **Stage 3** | `zt-model-restructure` | Fresh `formal-v2`: **17/17 pass `--stage restructure` & `--network`**. Fresh `empirical`: 0 structural faults, only missing `**直觉**` leads & `loose: 1` | `zt-check --network`, `--premises`, `--stage restructure`, `--skip-shared`, `--draft-diff` (100% Rust) | **DROPPED for new books (`S7`, Agreed):** Add empirical `**直觉**` leads + `局限` anchor + wire `--network`/`--skip-shared` into `models-close`. Retain `zt-model-restructure` only as an on-demand legacy repair skill. |
| **Stage 4** | `zt-model-import` (steps 1–7, 9) | 3 books 0 imports; 7 books wired `假说 → 结果` (`单卡`) + shared `数据`/`测量` (`整块`), 0–3 false shares | `imports.mjs plan/apply/check` handles ~80% deterministically (Wave 3 `zt-digest model-import` planned) | **Internalized (Scoped Hydrogen):** Hydrogen outputs declarative premise-wiring + false-share + description JSON; coordinator runs `formula-guard` + `imports.mjs apply/check`; escalate `manual: copy` deletions. |
| **Stage 4b (Removed)** | `zt-model-import` Step 8 (`model-explain`) | 9/10 IOF10 books `nothing to explain`; Step 3c-8 already explains every Derivation part | `zt-digest model-explain` remains in binary only for Wave 2 standalone tooling | **REMOVED from swarm & post-digest sequence (no backup, 2026-11-28):** Redundant after `S1`+`S7` eliminate post-hoc proof-chain moves; totally removed from `zt_econ_swarm.py`, `worker-briefs.md`, `SKILL.md`, and `S3`. |
| **Stage 5** | `zt-evidence-dialogue` | 1,496 pairs judged across 24 empirical models → **12 `same: true`** (`1 印证`, `11 对照`), 0 DeepSeek cost | `dialogue.mjs survey/apply/check` (Wave 3 `zt-digest evidence-dialogue` planned) | **Internalized (Immediate #1 Hydrogen):** Mirror of Step 5d `#bridge` (12-pair read-only JSONL + pre-apply R2/R3/R22 `reason` lint + coordinator audit of `same: true`). Reports `synced_terms / total_terms`; incremental cross-book rerun stays cheap after standalone `zt-term-sync`. |
| **Stage 6 (Part A — Mechanical)** | **Term-list & Cited-list tail placement** | **10/10** papers had `术语表` (`1\|b`) and `参考文献` (`1\|a`) buried under section `1` in reverse order | Atomic `apply_batch` / `batch.mjs` preview+commit (`0` broken links) | **Internalized (`S4`, Agreed — Deterministic, 0 LLM):** Place `术语表` then `参考文献` cleanly at the tail of the top line inside the digest workflow (with root index update). |
| **Stage 6 (Part B — Creative)** | **`zt-literature-organize`** (sections, crossers, nesting, summary leads) | 8/10 papers needed creative crosser resolution, floating-table placement, wrapper dissolution, and summary-lead rewrites | `zt-check --tree --snapshot` in Rust; `batch.mjs`/`leads.mjs` in Node | **Kept Separate (`S4`, Agreed — Stronger Model):** Different books require bespoke structural organization, and upcoming updates target `zt-literature-organize`. Pass to Neon/Opus after digest. |
| **Stage 7** | **`zt-model-illustrate`** | N/A on 8/10 papers; 2 formal models (`anton` 5 charts/16 PNGs; `chatterjee` 17 charts/40 PNGs) needed 4–11 visual layout fixes | `zt-check --charts` in Rust; `draw.mjs`/`apply.mjs`/`verify.mjs` stay in Node | **Kept Separate (`S5`, Agreed — Stronger Model):** Upcoming updates target `zt-model-illustrate`; runs on Neon/Opus after Stage 6 (`O3`). Hydrogen only optional for read-only PNG visual QA. |
| **Post-Digest Companion** | **`zt-term-sync`** | Cross-book Term equivalence linking | **100% Rust** (`zt-digest term-sync -Step status\|start\|review\|apply`) | **Kept Separate (`S6`, Agreed — Independent Skill):** Excluded from digest workflow because upcoming updates specifically target `zt-term-sync`. Run independently when requested; afterward, incremental `post-dialogue` can pick up newly synced cross-book pairs without re-judging old ones. |

---

## 5. Detailed Guardrails for Each Internalized Component

### 5.1 Deterministic Term-List & Cited-List Tail Placement (Extracted from Stage 6, `S4`)
- **Problem eliminated:** Today, every digested paper leaves `参考文献` (`1|a`) and `术语表` (`1|b`) nested under top Card `1` in reversed order, forcing Stage 6 on 100% of books to rewrite 500–800 links just to move reference lists to the tail.
- **Internalized mechanism (0 LLM calls):**
  - At the end of Step 6 `verify` (before Stage 6 handoff), a deterministic coordinator step detects the book's Term list (`term_role == "list"`) and Cited list (`cited_role == "list"` or facet/title match) and checks whether they already occupy the final two top-line slots in `[Term list, Cited list]` order.
  - If not, execute **one atomic `apply_batch`** (preview `complete: true`, `refusals: []`, `links_that_will_break: []`, splitting into two batches whenever either list exceeds 1,000 Cards to stay inside the 2,000-Card rename limit), update the root index's tail entries, and verify `zt-check --tree <key>` (0 broken links, list-placement clean) and `term-link -Step relink -PlanOnly` (`cards_changed == 0`; running `term-link -Step relink` if moving Term addresses shifted any Term links).
  - **Strict boundary:** Moves **only** the Term list and Cited list (plus root-index tail entries and Term-link convergence). Makes zero section-splitting, crosser, nesting, or summary-lead decisions — leaving all creative book-level tree organization cleanly to standalone `zt-literature-organize` on a stronger model.

### 5.2 Stage 5: `zt-evidence-dialogue` (Immediate Hydrogen Drop-In)
- **Packet shape:** `dialogue.mjs survey <head>` emits read-only 12-pair `judge-k.md` files; Hydrogen workers make zero `zt` writes (read-only over `judge-k.md`) and output strict JSONL (`{"pair","same","verdict","kind","reason"}`) per `references/judge.zh.md`.
- **Mandatory guardrails:**
  1. **Pre-apply `reason` lint in `zt_econ_swarm.py`:** Enforce R2 sentence length (`<= 40` Chinese chars per sentence), no semicolons (`R3`), no bare LaTeX (`R22`), and valid `kind` (`印证`/`反驳`/`对照` when `same: true`, `none` when `false`). Directly prevents the 12-card post-Stage-5 `**对应**` cleanup observed in `c8a68ef6`.
  2. **Coordinator audit of `same: true` winners:** Positive rate is <1% (`12 / 1,496` in IOF10), so the coordinator inspects every `same: true` pair in one turn before running `apply`, neutralizing any Hydrogen generosity bias.
  3. **Interaction with separate `zt-term-sync` (`O4` / `S6`):** Runs dialogue over **same-book + already-synced cross-book terms**, suppresses book-wide-head-term-only within-book noise, and explicitly reports `synced_terms / total_terms`. Because every verdict is persisted in `judged-*.jsonl` by `statementKey`, re-running standalone `post-dialogue` after a later `zt-term-sync` judges **only** the newly unlocked cross-book pairs at near-zero cost.

### 5.3 Stage 4: Scoped `zt-model-import` (Hydrogen + Deterministic `imports.mjs`)
- Coordinator runs `imports.mjs check --json` and `imports.mjs plan --json` in book/lender order.
- When `plan` is empty and no sibling-model references exist, complete in 0 LLM turns (~30% of papers).
- Otherwise one read-only Hydrogen worker per book reads the surviving Model Cards + `plan --json` and emits a declarative JSON spec: `wire_premises` (`假说` → formal/concept `结果`, `数据`/`测量` → upstream book data block), `clear_false_shares`, `polish_descriptions` (`<= 35` chars), and `escalate` (any `manual: copy` deletion/rewrite or `mixed singleton` conflict).
- Coordinator applies edits under `zt-check --draft-diff`, runs `imports.mjs apply` (up to 2 rounds until `nothing to import`), runs `zt-digest term-link -Step relink`, and enforces `imports.mjs check` + `zt-check --model <head> --stage final` + `--skip-shared`.
- *(Note: Former Stage 4b `model-explain` refresh has been totally removed from `/zt-econ-digest-swarm` with no fallback/backup — Step 3c-8 already explains every Derivation part.)*

### 5.4 Transitional Zero-Move Hygiene Fallback (For Legacy / Pre-`S7` Books)
- For pre-`S7` or transitional books whose models still show strictly **zero-move** faults (`start`, `equation`, `unused`, `cite`, `notation`/`first`, `lead`, `loose`, `R2`/`R3`/`R22`) at Step 7a triage, a lightweight Step 7b fallback on Hydrogen emits declarative `edits.json` guarded by `zt-check --draft-diff`. Any structural move fault immediately escalates to `post_digest_handoff.json`. On new `S1`+`S7` canonical books, Step 7a routes directly to `clean` (0 hygiene LLM turns).

### 5.5 Standalone `zt-post-digest` Skill Alignment (`S8`)
- **`skills/zt-post-digest/SKILL.md` is updated to a dual-track orchestrator** so standalone post-digest sessions stay consistent with `zt-econ-digest-swarm` (`S1`–`S7`) without weakening any gate:
  1. **Mandatory entry gate (read-only triage before deciding track):** Run `post-triage` (`model-survey.mjs` + `zt-check --settings`, `--network`, `--premises`, `--stage restructure`, `--skip-shared` on every surviving head) and inspect `post_digest_handoff.json` + saved stage artifacts (`tail_lists.json`, `import_result.json`, `dialogue_result.json`).
  2. **Track A — Canonical Books (`S1` + `S7`, or clean single-model books; `post-triage` = `clean`):**
     - **Stages 1–3 (`fold`, `settings`, `restructure`) are skipped only because the read-only `post-triage` gate proved zero fold candidates and zero blocking structural/settings/network/restructure/skip-shared faults (with `--premises` executing cleanly; `--premises` hits are advisory).**
     - **Stage 4 (`zt-model-import`), Stage 5 (`zt-evidence-dialogue`), and Stage 6 Part A (`tail-lists`):** verify if already completed by `zt-econ-digest-swarm` (checking real stage artifacts + live gates); run only missing stages or escalated items from `post_digest_handoff.json` (e.g., `manual: copy` deletions/rewrites).
     - **External Stronger-Model Tail (`S4`–`S6`):** run **Stage 6 Part B (Creative `zt-literature-organize`)** and **Stage 7 (`zt-model-illustrate`, formal models only)** in order; `zt-term-sync` remains strictly independent (if run later, optionally invoke standalone `post-dialogue` for incremental cross-book pairs).
  3. **Track B — Legacy / Unmapped / Escalated Books (`post-triage` = `escalate` or pre-`S1`/`S7` books):**
     - Preserves the **full 7-stage sequence in exact fixed order** (`1. Fold` → `2. Settings` → `3. Restructure` → `4. Import` → `5. Evidence dialogue` → `6. Literature organize` → `7. Illustrate`).
     - If `post-triage` returns `zero_move_hygiene` (zero fold candidates, strictly zero-move faults), optionally resolve via `post-hygiene-apply` (guarded by `zt-check --draft-diff`) and re-verify `post-triage == clean` to enter Track A.
     - After Neon/Opus finishes Stages 1–3 on Track B, Stage 5 (`post-dialogue`) — and scoped Stage 4 (`post-import`) — may be handed off to the standalone `S3` Hydrogen swarm commands (`zt_econ_swarm.py`).
  4. **Shared invariants preserved across both tracks:** Live box only on explicit user request; WAL-safe backup (`zt-digest backup`) before every writing stage; `card_locked` stops immediately; `zt-digest term-link -Step relink -CitationKey <key>` + `-PlanOnly` (`cards_changed == 0`, `complete == true`, `cards_refused == 0`) after every card-writing stage and at close; honest report in `docs/model-passes/<key>.md` (`Owner: Xingtong Chen`). Planning-only mode (`Report the plan without running it`) classifies Track A vs. Track B read-only before listing stages.

---

## 6. Target End-to-End Hybrid Swarm Architecture

```mermaid
flowchart TD
    S2["Step 2: Digest Reading Notes (Hydrogen)<br/>Notes + draft model_fragments & note_bindings<br/>(no throwaway seed Model Cards)"] --> MM["Step 2.5: Pre-Compile model-map (1 Neon Medium Call / Book, S1)<br/>Pure architectural ownership decision + zero-seed recall<br/>Deterministic script validates & allocates canonical heads"]
    MM --> S3["Step 3c: Canonical Model Compilation (Hydrogen, S7)<br/>formal-v2 & empirical spines built ONCE; empirical 起点/直觉/局限 native;<br/>models-close enforces --settings + --network + --skip-shared<br/>(Retires separate Stages 1, 2, and 3 for new books!)"]
    S3 --> S46["Steps 4-6: Cards, Links, Terms, Figures, Bridge, Verify (Hydrogen)"]
    S46 --> TL["Step 6.5: Deterministic Tail-List Placement (0 LLM, S4)<br/>Move Term list then Cited list to tail of top line<br/>(previewed atomic batch + root index update)"]
    TL --> T["Step 7a: Deterministic Post-Digest Gate Check (0 LLM)<br/>model-survey + zt-check --settings/--network/--premises/--skip-shared"]
    T -->|"Legacy / Pre-model-map multi-head fold<br/>or rare structural move fault"| ESC["Emit post_digest_handoff.json<br/>Escalate legacy repair to Neon/Opus"]
    T -->|"Clean canonical model<br/>(standard path after S1 + S7)"| S4A["Step 7b: Stage 4 Scoped Import (Hydrogen + imports.mjs)<br/>Hypothesis/Data wiring + apply/check (escalate manual: copy)"]
    S4A --> S5["Step 7c: Stage 5 Evidence Dialogue (Hydrogen + dialogue.mjs)<br/>12-pair JSONL + R2 reason lint + coordinator audit of same=true<br/>(reports synced_terms/total_terms)"]
    S5 --> REL["Step 7d: Final Term-Relink (PlanOnly=0) + docs/model-passes/<key>.md"]
    REL --> SEP["Kept Separate (Stronger Model / Independent Updates, S4-S6):<br/>1. zt-literature-organize (creative section/crosser/lead layout)<br/>2. zt-model-illustrate (formal SVG diagrams on final addresses)<br/>3. zt-term-sync (+ optional incremental cross-book dialogue rerun)"]
```

### Key Architectural Guarantees
1. **Stages 1–3 retired cleanly without weakening checks:** New `formal-v2` and `empirical` models built with `S1` + `S7` enforce `--network`, `--settings`, and `--skip-shared` inside Step 3c `models-close` and verify `--stage restructure` at Step 7a `post-triage` — no book ever reaches Stage 4 or Stage 5 with unresolved structural or card-form faults.
2. **Clean modularity for upcoming skill updates:** `zt-literature-organize`, `zt-model-illustrate`, and `zt-term-sync` remain completely decoupled from the digest swarm's state machine.
3. **Zero ad-hoc archive writes by Step 7 post-digest Hydrogen workers:** Step 7 workers write declarative JSON/JSONL drafts only (Step 3c model writers remain bounded to their `ALLOW` files); the coordinator owns all `VACUUM INTO` backups (`zt-digest backup`), `zt-check --draft-diff` guards, atomic tail-list moves, Step 7 archive writes, and `term-link -Step relink` convergence.
4. **Standalone handoff compatibility:** Step 7b–7c (`post-import`, `post-dialogue`) can also run standalone on legacy books after Neon finishes legacy repair, or incrementally for cross-book dialogue right after a standalone `zt-term-sync` run.

---

## 7. Phased Delivery Roadmap

| Phase | Scope | Key Deliverables | Dependency |
|---|---|---|---|
| **Phase 1 (Immediate, Low Risk)** | Internalize **Deterministic Term/Cited Tail-List Placement (`S4`)** and **Stage 5 (`zt-evidence-dialogue`)** (both as Step 6.5/7 tail and standalone post-Neon / post-`term-sync` commands) | Subcommands in `zt_econ_swarm.py` (`tail-lists`, `post-dialogue`) + read-only brief in `worker-briefs.md` + pre-apply R2/R3/R22 `reason` lint + `same: true` coordinator audit | None — works immediately on `zt-digest 0.65.0` & `dialogue.mjs` |
| **Phase 2 (Retire Stages 1–3 for New Books)** | **(a) `S7` Compiler Closures:** Empirical `**起点**`/`**直觉**`/`局限` skeletons + wire `zt-check --settings`, `--network`, `--skip-shared` into `models-close` (retiring `zt-model-restructure` for new books); **(b) `S1` Pre-Compile `model-map` (`O1` Option A)** with **1 Neon Medium (`gemini-4-neon-medium`) gatekeeper call/book** between Step 2 and Step 3c; **(c)** Add **Step 7a Gate Check + Stage 4 Scoped Import** | `empirical.rs` + `dsh-fill-instructions.zh.md` + `compiler.rs` (`models-close` gates) + `zt-digest model-map` + Step 2 `model_fragments` + `imports.mjs` swarm driver | Copied-box pilot on Bergin & Goldsmith-Pinkham §VI (`econ-digest-efficiency-proposal.md` Q1) |
| **Phase 3 (Binary Hardening — Wave 3)** | Swap remaining Node helpers (`imports.mjs`, `dialogue.mjs`, tail-list move) to native Rust commands under `zt-digest` while keeping **`zt-literature-organize`**, **`zt-model-illustrate`**, and **`zt-term-sync`** cleanly external | Wave 3 Rust commands (`zt-digest model-import`, `evidence-dialogue`, list-tail helper) | [`docs/post-digest-binary-internalization.md`](post-digest-binary-internalization.md) Wave 3 |

---

## 8. Decisions Matrix (`S1`–`S8`)

| ID | Decision | Status | Contract |
|---|---|---|---|
| **S1** | **Model unification boundary:** Do NOT run post-hoc `zt-model-fold` on Hydrogen at Step 7; instead internalize **Pre-Compile `model-map` (`O1` Option A)** between Step 2 and Step 3c with a **1-call Gemini 4 Neon (Medium) (`gemini-4-neon-medium`) architectural gatekeeper** per book | **Agreed (2026-11-28)** | Eliminates duplicate compilation & post-fold Stages 2–3 dissolution at the source; Hydrogen compiles each canonical model once. |
| **S2** | **Implementation scope:** Deliver **both Phase 1 and Phase 2** (deterministic Term/Cited tail-list placement + `evidence-dialogue` + transitional zero-move hygiene + Stage 4 scoped import + `S1` `model-map` + `S7` `models-close`; Stage 4b `model-explain` totally removed with no backup) | **Agreed (2026-11-28)** | Full Phase 1 + Phase 2 implemented and unit/integration tested; Phase 3 Wave 3 Rust ports remain cleanly deferred. |
| **S3** | **Standalone handoff commands:** Expose `post-import` and `post-dialogue` as standalone Hydrogen swarm commands for post-Neon legacy runs or post-`zt-term-sync` incremental runs | **Agreed (2026-11-28)** | Saves Neon tokens on 300–800+ pair dialogue batches and enables cheap incremental cross-book dialogue after standalone `zt-term-sync`. |
| **S4** | **Stage 6 (`zt-literature-organize`) split:** **Internalize** deterministic Term-list (`术语表`) & Cited-list (`参考文献`) tail placement into the digest workflow; **keep the rest of `zt-literature-organize` separate** on a stronger model (Neon/Opus) | **Agreed (2026-11-28)** | Automates the 100%-mechanical list placement while preserving creative per-book organization on a stronger model and isolating upcoming skill updates. |
| **S5** | **Stage 7 (`zt-model-illustrate`):** Keep parametric SVG authoring **separate** outside the digest workflow on a stronger model (**Neon/Opus**) after Stage 6 (`O3`) | **Agreed (2026-11-28)** | Preserves publication-grade diagram layout quality and isolates upcoming `zt-model-illustrate` updates from the digest swarm. |
| **S6** | **`zt-term-sync`:** Keep **`zt-term-sync` completely outside** the digest workflow (no `--with-term-sync` coupling inside `zt-econ-digest-swarm`) | **Agreed (2026-11-28)** | Keeps `zt-term-sync` decoupled for upcoming updates; Stage 5 dialogue inside the digest reports `synced_terms / total_terms` and supports incremental reruns after standalone `zt-term-sync`. |
| **S7** | **Drop `zt-model-restructure` (Stage 3) for new books & tighten Step 3c `models-close`:** Retire `zt-model-restructure` from the standard new-book pipeline (keep as on-demand legacy repair skill only); close empirical `**起点**`/`**直觉**`/`局限` skeleton gaps and wire `zt-check --settings`, `--network`, and `--skip-shared` directly into Step 3c `models-close` | **Agreed (2026-11-28)** | Backed by 17/17 (100%) native `--stage restructure` & `--network` pass rate on fresh `formal-v2` models; eliminates Stages 1, 2, and 3 as separate post-digest stages for new canonical books while preserving every `zt-check` gate. |
| **S8** | **Update standalone `skills/zt-post-digest/SKILL.md` to dual-track (Track A canonical fast path + Track B legacy 7-stage path):** Align `zt-post-digest` with `S1`–`S7` via mandatory read-only `post-triage` routing, verifying internalized swarm stages instead of redoing them, handling `post_digest_handoff.json` escalations, and documenting external Stage 6 Part B + Stage 7 + independent `zt-term-sync` | **Agreed (2026-11-28)** | Keeps standalone `zt-post-digest` and `zt-econ-digest-swarm` 100% consistent while preserving the full 7-stage repair path for legacy/escalated books with zero weakened gates. |
