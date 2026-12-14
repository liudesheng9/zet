# Proposal: 2D Optimization (Vertical Merge × Landscape Expand) for Both ZT Digest Swarms

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | **Approved — Revised Combination B locked** (Releases 1 + 2; owner approved Combination B on 2026-12-12 and delegated `LE5` shape; **implementation deferred per owner instruction** — no code, skill, job map, or `D:\zt` modified). Audited by **Astra** (`gpt-6.3-astra`, `high` effort, standard tier; session `01a26c5e-c664-7681-a67e-88e332baa56f`), code-verified (`A1`–`A9`), and adjudicated (`R1`–`R7`) |
| **Date** | 2026-12-12 |
| **Scope** | `/zt-math-digest-swarm` & `/zt-econ-digest-swarm` ([`_shared/zt_digest_swarm_core.py`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py), `E:\zet` at `969f753b`) |
| **Target Executor** | `gemini-4-hydrogen-high` (Gemini 4 Hydrogen, High); Step `2.5` Econ `model-map` remains `gemini-4-neon-medium` |
| **Empirical Baseline** | 4 completed live swarms: `stein2005real` (`2,555` Hydrogen workers), `rudin1976principles` (`1,997`), `mascolell1995microeconomic` (`589` Hydrogen + `1` Neon), 17-paper Econ batch `21b743bc` (`348` Hydrogen + `17` Neon) |
| **Chinese Edition** | [`docs/digest-swarm-2d-optimization-proposal.zh.md`](digest-swarm-2d-optimization-proposal.zh.md) (shared decision IDs `P0`, `VM1`–`VM5`, `LE1`–`LE5`, audit IDs `A1`–`A9`, refutation IDs `R1`–`R7`, and sections `§0`–`§6`) |
| **Related Docs** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md), [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md), [`docs/agents/digest-job-map.md`](agents/digest-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md), [`docs/digest-cost-experience.md`](digest-cost-experience.md), [`docs/math-digest-swarm-4x-job-range-proposal.md`](math-digest-swarm-4x-job-range-proposal.md), [`docs/swarm-term-discovery-proposal.md`](swarm-term-discovery-proposal.md), [`docs/econ-digest-efficiency-proposal.md`](econ-digest-efficiency-proposal.md) |

---

## 0. Executive Summary

> [!IMPORTANT]
> **P0 Correctness Catch Before Any Cost Tuning:** Astra discovered — and we verified directly in [`ledger.rs:16417-16434`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16417-L16434) and [`zt_digest_swarm_core.py:4351-4371`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4351-L4371) — that completed models can pass `models-finish` while `state.json` still holds an unexecuted `rereview` request (`review → fix → split → writer repair → pending_reviews empty → close → finish`). Across `1,000` live completed models, **`56` outstanding `rereview` entries across `33` models** (Rudin `17`, Mas-Colell `20`, 17-paper Econ batch `19`) slipped past completion. Close this gate first.

**Problem:** Across our four completed live swarms, `stein2005real` (`480` math units) spawned **`2,555` Hydrogen workers** (`5,110` board posts; `72.7%` in Step `3c`) because Math `4×` bundling stayed gated in shadow mode, while `/zt-econ-digest-swarm` still rejects `--bundles-out` (`mascolell1995microeconomic` spawned `589` Hydrogen workers; `batch_21b743bc` spawned `348` Hydrogen workers with `17` separate `org`, `17` `sk`, and `17` `ma` workers on small papers).

**Core Strategic Finding (2D Physics of Gemini 4 Hydrogen High):**
Auditing both job maps, the Rust/PowerShell/Python engines, and exact summed `PLANNER_RESPONSE` token telemetry reveals a sharp asymmetry between the two optimization dimensions:

1. **Landscape Expand (`LE`) delivers the bulk of proven, risk-free worker AND token savings.**
   - Live Rudin `4×` telemetry vs. `1×` proves stage-local multi-turn bundling saves **both** worker spawns **and** real tokens on Hydrogen:
     - Formal review `mr` (normalized per 4 packets): **-75%** workers, **-61%–64%** uncached input (`437k → 156k–172k`), **-26%–51%** cached input (`3,341k → 1,631k–2,489k`), **-62%–63%** output (`104k → 38k–40k`).
     - Term Cards `tc` (Rudin `4×`, `214` units vs. Stein `1×`, `173` units): **-55.0%** workers (`120 → 54`), **-39.2%** uncached input (`25.15M → 15.30M`), **-10.5%** cached input (`360.75M → 323.03M`), **-35.1%** output (`7.26M → 4.71M`) despite +24% more term units.
   - Extending `pack_job_bundles` to `/zt-econ-digest-swarm` (fixing two verified Econ bugs: `chapter="unknown"` singletons and empirical `ALLOW` target counting), enabling `4×` same-chapter Math `2a` bundling, piloting single-turn `≤12`-target Math `mr` and `6×` concept `mw`, raising `bdr` to `6×`, and packing small Econ papers across `org`/`sk`/`ma`/`tm` unlocks large horizontal savings while preserving every native packet, `ALLOW` fence, and `SELF-CHECK`.
2. **Vertical Merge (`VM`) wins big when eliminating redundant work (`VM2` Math Brief→Architect, `VM4` Organize→Skeleton, `VM5` Review cascade compression), and loses on tokens when naively keeping heavy `4×` writer sessions alive (`VM1`).**
   - **Zero-Rust breakthrough on `VM2`:** Verified in [`ledger.rs:16386-16415`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16386-L16415) and [`zt_digest_swarm_core.py:3404-3406`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3404-L3406) — Rust never hashes or requires `brief.md` for Math planning; only Python's 20-byte check requires it. Folding Math `3c-1 Brief` directly into `3c-2 Architect` requires **zero Rust changes** and eliminates `480` Stein / `374` Rudin `mb` jobs outright!
   - **Token-physics trap on `VM1 × LE1`:** Reusing a `4×` `mw` writer across `fill → derive` projects **`+40.21M`** extra cached reads across 10 Rudin Batch 6 bundles to save **`273k`** startup tokens (break-even `p_c / p_u ≈ 0.68%`), with context peaking at **`469k`**, and `fill`/`derive` emit identical full `files` (`480/480`, `187/187`). Unrestricted `4×` warm continuation is therefore **dropped**.

**Approved Architecture (Locked — Revised Combination B, Two Lean Releases):**
- **Release 1 (Zero-Rust):** `P0` (`rereview` gate + strict `-Need`) + graduate Math `4×` + `4×` same-chapter Math `2a` + `VM2` (direct Math `concept` → `formal` architect without `mb`) + `VM4` (`org → sk` warm continuation + small-paper cross-book packing) + `VM5` (6-point writer checklist + `Round ≥ 3` substance-only review) + `LE1`/`LE2`/`LE3`/`LE4` (Econ shared bundler with fixed keys/targets, single-turn `≤12`-target Math `mr`, `6×` concept `mw`, `6×` `bdr`, small-paper `ma`/`tm` packing).
- **Release 2 (Targeted Minimal Rust):** Native `rereview` closure in `ledger.rs` + locked `LE5` same-book catalog scoping in `context.rs:667` (`math_unit` scoped to same-chapter + cited-premise heads; `0` new files, `0` ledger/source-review schema changes, `R1`) + `terms.rs:141` numeric section sort + isolated `45k` `-ExploreChars` pilot.

---

## 1. Empirical Baseline: Four Live Swarms & Exact Hydrogen Telemetry

### 1.1 Worker Distribution Across Completed Swarms

| Run | Swarm | Total Workers (Hydrogen / Neon) | Step `3c` Share | Largest Bottlenecks |
|---|---|---:|---:|---|
| **`stein2005real`** (2026-12-07) | Math (`1×`) | **`2,555`** / `0` | **`1,857` (`72.7%`)** | `480 mb`, `480 mw` (`266` concept, `204` w/ 0 child parts!), `187 md`, `187 mr`, `228 ms/mr2..9`, `120 bd + 120 bdr`, `120 tc`, `109 di`, `54 mp`, `41+20 mi/mir`, `36 lk` |
| **`rudin1976principles`** (2026-12-04) | Math (`1×` B1–B5, `4×` B6 & `3e`–`5d`) | **`1,997`** / `0` | **`~1,620` (`81%`)** | `374 mb`, `365 mw`, `196 md`, `196 mr`, `487` review JSONs (up to `mr7`); `4×` cut `bd`→`19`, `bdr`→`19`, `mp`→`14`, `lc`→`9`, `tc`→`54`, `mt`→`1`, `br`→`2` |
| **`mascolell1995microeconomic`** (2026-12-01) | Econ textbook (`1×`) | **`589`** / `1` | **`311` (`52.8%`)** | `66 mw`, `46 mr`, `35 ms`, `35 mc`, `33 mb`, `30 md`, `30 mr2`, `24 ma`; `55 dg`, `49 te`, `28 fig`, `26+8 cb`, `16 lk`, `12 ef`, `10 fg` |
| **`batch_21b743bc`** (2026-11-29) | Econ 17 papers (`1×` / ad-hoc) | **`348`** / `17` | **`120` (`34.5%`)** | `17 ma`, `17 org`, `17 sk`, `25 br`, `25 mw`, `19 mc`, `36 dg`, `32 cb`, `20 tc`, `15 ef`, `13 fg`; `survey.md` = `0.8–1.4 KB`, `skeleton/job.md` = `3.2–39.3 KB` |

### 1.2 Live Hydrogen Capacity & Exact Token Economics (Summed `PLANNER_RESPONSE` Telemetry)

Measured directly from retained `transcript.jsonl` files on `gemini-4-hydrogen-high`:

| Comparison / Pool | Workers | Uncached Input | Cached Input | Output | Max Context | Med. Duration | Headroom Verdict |
|---|---:|---:|---:|---:|---:|---:|---|
| **Term Cards:** Stein `1×` (`173` units) vs. Rudin `4×` (`214` units) | `120 → 54` (**-55.0%**) | `25.15M → 15.30M` (**-39.2%**) | `360.75M → 323.03M` (**-10.5%**) | `7.26M → 4.71M` (**-35.1%**) | `298k` | `452s` | **Sweet spot at `4×`** (do not raise to `8×`) |
| **Formal Review (per 4 packets):** Rudin B5 `mr2` (`1×` sample) vs. B6 `mr1` / `mr2` (`4×`) | `4 → 1` (**-75%**) | `437k → 156k / 172k` (**-64% / -61%**) | `3,341k → 1,631k / 2,489k` (**-51% / -26%**) | `104k → 40k / 38k` (**-62% / -63%**) | `126k–170k` | `382s–430s` | **Large headroom** (ideal for 1-turn `4–6` units `≤12` targets) |
| **Boundary Write `bd` (`4×` Rudin)** | `19` | — | — | `78.6k` med | `311.5k` | `643s` | **At ceiling at `4×`** (keep `4×`) |
| **Boundary Review `bdr` (`4×` Rudin)** | `19` | — | — | `24.5k` med | `149.2k` | `294s` | **Headroom** (`6×` safe; caught `1.5–1.8%` `wrong`, never remove) |
| **Proof `mp` (`4×` Rudin)** | `14` | — | — | `56.0k` med | `217.9k` | `451s` | **At ceiling at `4×`** (`0` repairs; keep `4×`) |
| **Links `lc` (`4×` Rudin)** | `9` | — | — | `40.4k` med | `247.6k` | `443s` | **At ceiling at `4×`** (keep `4×`) |
| **Figures `fr` (`1×` Stein)** | `7` | `96.7k` med | `248.5k` med | `20.4k` med | `100.4k` | `81s` | **Large headroom** (`4×` safe) |
| **Organize `org` (`1×` Stein)** | `1` | `105.4k` | `887.7k` | `8.8k` | `103.3k` | `61s` | **Tiny payload** (`1.1 KB` `survey.md`!) |

**Structural contrast between the two swarms:**
- **Math books (`stein2005real`, `rudin1976principles`):** Hundreds of tiny units (`418–480` units; `47–55%` `concept` with `0–4` parts; `formal` avg `1.21–2.37` `推导` parts). `context.md` repeats **`45.0–49.1 KB`** of same-book model catalog in every unit (`23.56 MB` duplicated on Stein, `18.62 MB` on Rudin).
- **Econ papers (post-`S1` `-ModelMap`):** Only `1–6` large canonical models per paper (`22–96` parts each), surrounded by tiny `1`-book stages (`organize/survey.md` `0.8–1.4 KB`, `skeleton/job.md` `3.2–39.3 KB`, `terms.json` `2.7–8.5 KB`). Econ textbooks (MWG) sit in between (`65` medium formal models, med `29` parts, `264` groups, `1,266` terms).

---

## 2. Verified 2D Proposals: Vertical Merge (`VM`) × Landscape Expand (`LE`)

### 2.1 Vertical Merge Proposals (`P0`, `VM1`–`VM5`)

| ID | Proposal | Swarms | Verdict & Concrete Mechanism | Quality / Code Invariant |
|---|---|---|---|---|
| **`P0`** | **Close `rereview` Completion Gap + Strict `-Need`** | Both | Check `rereview == []` alongside `pending_reviews == []` & `needs_split == false` in [`zt_digest_swarm_core.py:4351-4371`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4351-L4371) (Release 1) and [`ledger.rs:16431`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16431) (Release 2). Pass `-StrictAudit` to `-Need` split at [`zt_digest_swarm_core.py:3752`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3752) and reject unmatched/malformed tuples. | Closes **56 live unverified `rereview` entries** across 33 models; prevents silent `-Need` drops. |
| **`VM1`** | **Warm `#models-writer` Lifecycle** (`fill → derive → split → close → explain`) | Econ (narrow) / **Skip on Math `4×`** | **Do NOT use unrestricted `4×` warm continuation** (projected `+40.21M` cached reads vs. `273k` saved; `469k` peak; `fill`/`derive` emit identical full `files`). Use warm continuation **only** if a single-model Econ writer has immediate `split`/`close` repairs (where `compiler.rs` actually emits shorter `continuation_files`), or keep clean stage-local bundling everywhere (`R4`). | Always obey newly emitted `ALLOW` per turn; never reuse old addresses after a split. |
| **`VM2`** | **Fold `3c-1 Brief` Directly Into `3c-2 Architect`** | Math (**High Priority**), Econ `concept` | **Zero Rust changes needed!** Keep native `zt-digest model -Step brief` (produces `context.md` + `steps.brief` + hash + any resumed fill/derive jobs!). Skip spawning `#models-brief` workers for Math `concept` (first) and Math `formal` (after 1 small pilot); pass `brief: null` in `cmd_models_architect_jobs` (relaxing [`zt_digest_swarm_core.py:3405`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3405)) so `#models-architect` plans directly from `context.md` (`本单元的原文`). Keep `mb` for large Econ formal/empirical models (`inventory.json` / `tables.json`). | Preserve resumed content jobs from `model -Step brief` (`compiler.rs:4022-4031`); keep architect packet size at `16` (`concept`) / `12–16` (`formal`), NOT `8` (`R3`). |
| **`VM3`** | **Pair `3a Events` + `3b Findings`** | Econ | **Deprioritized / Drop custom matcher.** `event.rs` and `finding.rs` filter groups independently (`0/35` exact matches on MWG, `0/12` on Akcigit, only `11/92` across 17 papers). Let `LE1` pack Events and Findings cleanly via `pack_job_bundles` instead. | Zero wasted matcher complexity. |
| **`VM4`** | **Warm `5a Organize → 5b Skeleton` Continuation** | Both (highest ROI on Econ batches) | Keep `org` worker alive across deterministic `step5a-finish`; continue into `skeleton` iff `organize` published AND `skeleton-start` succeeded AND book emitted a skeleton job (write empty `[]` for `step5a_notes_jobs.json` when empty to prevent stale files). Combine with `LE4` on small Econ papers (`34 → ~5` workers on 17 papers!). | Preserves `verify-skeleton` (31-char cap + native dry-run) and `cards-notes` branch. |
| **`VM5`** | **Compress Multi-Round Formal Review Cascades** | Both (highest ROI on Math) | 1. Fix `rereview` gate (`P0`).<br>2. Add a 6-point mandatory self-check checklist to `#models-writer` targeting the exact top Round 1–2 faults (`(H1)` hypothesis labels: `144` Stein / `240` Rudin; `起点` dependencies: `166` / `239`; step algebra: `101` / `197`; post-split `思路`/`解读` consistency: `83` / `124`).<br>3. On `Round ≥ 3` (`--changed`), restrict reviewer fixes to mathematical/logical/condition/dependency/notation errors (no cosmetic prose ping-pong, `R7`), with automatic recovery escalation at Round `5` (`3` for Econ) — never auto-accepting open `rereview`. | Cuts Stein (`9` rounds) / Rudin (`7` rounds) cascades at the root while keeping 100% independent math verification. *(Note: `close -Explain` does not exist in `compiler.rs:608`; keep `close` and `explain` commands separate.)* |

### 2.2 Landscape Expand Proposals (`LE1`–`LE5`)

| ID | Proposal | Swarms | Concrete Mechanism & Verified Code Fixes | Expected Impact |
|---|---|---|---|---|
| **`LE1`** | **Graduate Math `4×` + Enable Shared Bundler on Econ** | Both | Graduate Math `4×` (`0b`, `0d-1`, `3c`, `3e`, `3f`, `3g`, `4a-fix`, `4b-1a`, `4b-2` math, `5-pre`, `5c`, `5d-1`, `6b`) from shadow mode to default. Enable `pack_job_bundles` on Econ (`zt_digest_swarm_core.py:637,1861,2273,3222,4647,5294` + `zt_econ_swarm_commands.py:1154,1576`) **after fixing two bugs Astra caught**: (a) resolve Econ model keys from compiler `state.json`/`plan.json` instead of `_load_math_book_meta` (which returns `chapter="unknown"` → singletons!), and (b) separate `_review_kind` (`formal` vs. `empirical`) and count empirical targets from `ALLOW` (not defaulting to `1`, which would pack `48` empirical cards!). | Stein `3c`: `1,857 → 568` (`-69.4%`); Stein downstream `3e`–`5d`: `-65–75%`. Unifies Econ textbooks (MWG) & paper batches on one deterministic packer. |
| **`LE2`** | **Adaptive Cognitive-Unit Packing & Single-Turn `mr`** | Both | 1. **Math `mr` (`3c-5/6`):** Pilot **1-turn** fresh reviewer for `4` (then `6`) compatible units with `≤12` total `推导` targets (`1` invocation, separate native `review-*.json` per unit, full `review-audit`; Stein `415 → 130` at `4×`, `103` at `6×`, zero multi-turn wave barriers!). Remember `-Changed` requires live `get_card` rereads.<br>2. **Math `concept` `mw`:** Pack **`6×`** (`≤16` child parts + head/byte cap; Stein `266 → 50` vs. `72` at `4×`). Econ `mw`: **`1–2×`** capped at `≤60` parts (oversized `75–96`-part models run `1×` alone; MWG `66 → ~45`).<br>3. **Math `2a` Digest:** Enable **`4×` same-chapter bundling** of existing groups (capped at `≤25k` source chars, dropping Stein `109 → 30–33` and Rudin `108 → 32–35` with **zero Rust/anchor churn** — defer `-GroupBy chapter`, which simulates `52` groups on Stein and risks `math.rs:1456` dual-chapter refusal).<br>4. **`1a-1` Terms Explore:** Keep strictly `1` isolated worker per slice (no cross-turn pre-dedup!); in Release 2 fix `terms.rs:141` numeric section sort + forward `-ExploreChars` to pilot `45k` (`Stein 21 → 13`, `MWG 49 → 31`). | Cuts Math `2a`, `concept mw`, and `mr` latency/overhead without violating attention caps. |
| **`LE3`** | **Selective `K` Tuning on Proven Low-Headroom Pools** | Math | Raise **`bdr` (`3e` Boundary Review)** from `4× → 6×` (`149k` ctx / `24.5k` out at `4×`; Stein `119 → 20` vs. `30`, stop at `6×` since `8×` saves only 5 workers). Keep **`bd` (`311k`), `tc` math (`298k`), `lc` (`248k`), `mp` (`218k`)** fixed at `4×`. Keep **`4a` main, `4b-1b`, `4b-2` concept, `1a-2`** unbundled (already 4-turn!). | Targets headroom empirically without overloading saturated `4×` pools. |
| **`LE4`** | **Cross-Book Packing of Small Econ Papers** | Econ batches | Pack small books across a multi-paper batch (1 book/turn, strict size caps; large books automatically run `1×` alone):<br>- **`org → sk` (`VM4 + LE4`):** `≤4` books & `≤80 KB` combined `skeleton/job.md` (`17` papers: `34 → ~5` workers).<br>- **Small `ma` (`3c-2`):** `≤4` books & `≤12` models (same formal/empirical kind, **≤1 active validator per staging dir** so `source-faults.json` at `faults.rs:418` never races; `17 → ~5` workers).<br>- **Small `tm` (`1b`):** Fresh worker (never ran `te`), `≤4` tiny papers (`≤300` combined candidate rows, 1 book/turn; books `>150` rows stay `1×`; `17 → ~5` workers, `R5`).<br>- **`7b pi` / `7c pd`:** `pi` `≤8` models across small books; `pd` `4 × 12` pairs preserving `_head`/`survey_id`/`output_part` and mandatory coordinator audit. | Cuts small-paper batch overhead dramatically while keeping big books isolated. |
| **`LE5`** | **Slim the `45–49 KB` Repeated Same-Book Catalog in `context.md`** | Math (highest ROI) | Currently [`context.rs:667-678`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L667-L678) embeds `49.1 KB` (Stein) / `45.0 KB` (Rudin) of `## 本书的其他模型` into every single unit's `context.md` (`23.56 MB` / `18.62 MB` duplicated!). **Locked design (`D2`, `R1`):** In `context.rs:667`, scope embedded `## 本书的其他模型` for `math_unit` to **same-chapter + cited-premise heads** (preserving current-model exclusion; Econ keeps full same-book catalog unchanged since MWG is only `7.1 KB`). Requires **`0` new files**, **`0` extra worker `read_file` calls**, and **`0` `ledger.rs` / `source-review.json` schema changes** (existing `context_hash` covers everything). | Cuts Math `context.md` by **~80%** (`59.8 KB → ~11–14 KB`), directly accelerating `VM2` direct `ma` and cutting token reads. |

### 2.3 Explicit Anti-Patterns (Rejected Combination C)

- **Never collapse independent adversarial review into writers:** Keep `#models-reviewer` (`mr`), `#math-boundary-review` (`bdr`), and `#math-proof` (`mp`) fresh-context.
- **Never fuse `step_fill` + `step_derive` in Rust:** Unnecessary transaction/split-state blast radius.
- **Never stuff 4 heavy packets into 1 prompt or double-nest `4×` into existing `then` stages** (`4a`, `4b-1b`, `4b-2` concept, `1a-2`).
- **Never mix `terms-explore` with `cited` or bundle multiple `terms-explore` slices into one multi-turn conversation** (prevents the `2.63×` discovery collapse documented in [`swarm-term-discovery-proposal.md`](swarm-term-discovery-proposal.md)).

---

## 3. Design Combinations Comparison

| Dimension | Combination A (Zero-Rust Subset — Release 1 Only) | Combination B — **APPROVED (Releases 1 + 2)** | Combination C (**Rejected**) |
|---|---|---|---|
| **Included Proposals** | `P0` (Python `rereview` + strict `-Need`) + `VM2` (direct Math `ma`) + `VM4` (`org→sk`) + `VM5` (checklist + R3+ substance review) + `LE1` (Math `4×` + Econ bundler) + `LE2` (1-turn `mr`, `6×` concept `mw`, `4×` Math `2a`) + `LE3` (`6×` `bdr`) + `LE4` (small-paper `org/sk/ma/tm`) | Everything in **Combination A** + Release 2 Rust: native `ledger.rs` `rereview` gate + lean `LE5` (`context.rs:667` catalog slimming) + `terms.rs:141` numeric sort & `-ExploreChars 45000` pilot | Rust `fill+derive` fusion, removing `bdr`, pushing `bd`/`mp`/`tc` to `8×`, unrestricted `4×` warm `VM1` |
| **Stein (`2,555` baseline)** | **`~640–700` workers (`-73% to -75%`)** before `VM5` cascade drop; **`~540–620` (`-76% to -79%`)** if checklist halves Round 2–9 cascades | Same worker floor (**`-76% to -80%`**) **PLUS** `~80%` smaller `context.md` (`59.8→11 KB`) and `21→13` `te` workers — **much lower real token cost** | Higher context/cached-read cost & quality regressions |
| **Rudin (`1,997` baseline)** | **`~520–600` workers (`-70% to -74%`)** | **`~500–580` workers (`-71% to -75%`)** + `~80%` smaller `context.md` | Same quality/cost hazards |
| **MWG (`589` Hydrogen)** | **`~240–290` workers (`-51% to -59%`)** | **`~220–270` workers (`-54% to -63%`)** (`te` `49→31`, cleaner context) | Risk of truncating 30–55 part Econ models |
| **17-paper Econ (`348` Hydrogen)** | **`~240–275` workers (`-21% to -31%` vs. ad-hoc baseline; `-55%+` vs. strict `1×`)** via `VM4`+`LE4` (`org/sk/ma/tm`) + `LE1` | Same + cleaner `te` & native `rereview` closure | Risk of cross-paper mixing bugs |
| **Code Blast Radius** | Python + worker briefs + job maps only (**0 Rust**) | Python + 3 small, isolated Rust changes (`ledger.rs`, `context.rs`, `terms.rs`) | Deep `compiler.rs` rewrite |

*(Accounting honesty: Stein's `-73%` replay holds repair incidence fixed at observed `1×` rates; actual total API cost follows $\text{Cost} = p_u U + p_c C + p_o O$ and must be recorded directly via summed `PLANNER_RESPONSE` token telemetry.)*

---

## 4. Independent Audit by Astra (`gpt-6.3-astra`, High) & Engineering Adjudication

Astra (`ASTRA_SESSION=01a26c5e-c664-7681-a67e-88e332baa56f`) independently audited `E:\zet` (`969f753b`), `_shared/zt_digest_swarm_core.py`, both skills, all four live registries, and retained `state.json`/`review-*.json`/`transcript.jsonl` files.

### 4.1 Astra's Verified Findings We Accepted (`A1`–`A9`)

| ID | Astra Finding (Labeled as Astra's) | Our Code Verification | Action Taken |
|---|---|---|---|
| **A1** | Completed models can pass `models-finish` with non-empty `rereview` (`56` live entries across `33` models: Rudin `17`, MWG `20`, 17-paper Econ `19`). | Verified at [`ledger.rs:16431`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16431) & [`zt_digest_swarm_core.py:4358`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4358). | Made **P0** fix in Release 1 (Python) & Release 2 (Rust). |
| **A2** | `VM2` needs **0 Rust changes**: Rust hashes `context.md` and `steps.brief`, never `brief.md`; only Python `cmd_models_architect_jobs:3405` checks `brief.md` (`>= 20` bytes). Must preserve resumed content jobs emitted by `model -Step brief`. | Verified at [`ledger.rs:16386-16415`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16386-L16415) & [`zt_digest_swarm_core.py:3405`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3405). | Promoted `VM2` directly into **Release 1** (Zero-Rust). |
| **A3** | Unrestricted `VM1 × LE1` (`4×` warm `mw→md`) projects **`+40.21M`** cached reads vs. `273k` startup savings (`0.68%` break-even) and `469k` peak; `fill`/`derive` have `continuation_files == files` (`480/480`, `187/187`). | Verified against `zt_digest_swarm_core.py:1722` & Rudin B6 telemetry. | **Dropped** `4×` warm `fill→derive` continuation. |
| **A4** | `cmd_models_derive` runs `-Need` split without `-StrictAudit` and can drop unmatched work keys. | Verified at [`zt_digest_swarm_core.py:3752`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3752). | Folded into **P0** Release 1 fixes. |
| **A5** | Econ bundling currently breaks in 2 ways: `_model_job_bundle_key_fn` returns `chapter="unknown"` → singletons, and empirical `mr` lacks `addresses` → `_job_target_count` returns `1` (packing `48` cards!). | Verified at [`zt_digest_swarm_core.py:3231-3244`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3231-L3244) & `1771`. | Fixed in `LE1` spec (state/plan metadata keys + `ALLOW` target count + `_review_kind` split). |
| **A6** | `VM3` (`Events + Findings`) has almost zero exact group-list overlap (`0/35` MWG, `0/12` Akcigit, `11/92` across 17 papers). | Verified in `event.rs` / `finding.rs` & live manifests. | Deprioritized `VM3` (use generic `LE1` bundling). |
| **A7** | `VM4` continuation requires `organize` published + `skeleton-start` ok + skeleton job emitted (not `notes == 0` alone); stale `step5a_notes_jobs.json` hazard; `close -Explain` does not exist in `compiler.rs:608`. | Verified at `zt_digest_swarm_core.py:4864` & `compiler.rs`. | Tightened `VM4` guard and dropped `close -Explain`. |
| **A8** | Math `2a` `-GroupBy chapter` simulates `~52` groups on Stein (not `28`) and risks `math.rs:1456` dual-chapter refusal; same-chapter `4×` bundling of existing groups yields `30–33` (Stein) / `32–35` (Rudin) with 0 anchor churn. | Verified against `prepare.rs:425` & `math.rs:1456`. | Adopted same-chapter `4×` `2a` bundling; deferred `-GroupBy chapter`. |
| **A9** | Exact Stein/Rudin Round 1–2 fault taxonomy shows `(H1)` hypothesis labels & `起点` dependencies dominate; `faults.rs:418` requires ≤1 concurrent `validate` per staging dir; `(book, id)` composite identity needed for cross-book bundles (`176` jobs had only `28` bare IDs). | Verified against `context.rs` / `zt_digest_swarm_core.py`. | Folded into `VM5`, `LE4`, and bundle child identity. |

### 4.2 Refutation of Astra's Over-Design & Over-Defending Recommendations (`R1`–`R7`)

Per [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) (*"Keep it simple... One structure, no fallback... Do not overbuild"*), we explicitly **refute** seven over-designed or over-defending elements in Astra's report:

| ID | Astra Recommendation | Engineering Refutation (Why Over-Design / Over-Defending) | Lean Replacement We Keep |
|---|---|---|---|
| **`R1`** | **Content-addressed `models/catalogs/<sha256>.md` store + new `steps.brief` / `source-review.json` / `ledger.rs` catalog-hash verification (`Astra §12`)** | `## 本书的其他模型` (`context.rs:667`) is an **advisory cross-link hint list**, not primary source evidence (`source-review.json` checks source spans, not sibling model titles). Furthermore, `math-skeleton-apply` (Step `0d-2`) and Econ `model-map-apply` (Step `2.5`) allocate all book model heads *before* Step `3c` starts — the list is already static across all Step `3c` waves. Adding a content-addressed directory and modifying `source-review.json` + `ledger.rs` completion contracts is severe over-engineering. | **Locked (`D2`):** Filter `context.rs:667` for `math_unit` to **same-chapter + cited-premise heads** (`49 KB → ~4 KB`, zero new files, zero extra tool calls, zero `ledger.rs`/`source-review.json` schema changes; Econ keeps full catalog). |
| **`R2`** | **Require 8 separate multi-arm paid copied-box experiments + 12 mandatory fixtures before graduating already-tested pools (`Astra §15`)** | Rudin already ran `4×` live on `b6` + `3e` + `3f` + `4b` + `5-pre` + `5d`, passed full `verify` (`ok=true, blocking=0`), and demonstrated `-35% to -64%` real token savings. Requiring 8 multi-arm paid experiments blocks immediate savings behind expensive bureaucracy. | Cover all deterministic invariants (`rereview`, strict `-Need`, `(book, id)`, `ALLOW` target count, `VM4`, `VM2` resumed jobs) with **0-LLM unit tests**. Run only **2 lean copied-box pilots** for genuinely new cognitive shapes: (1) single-turn Math `mr` + `6×` concept `mw`, and (2) `VM2` direct Math `ma` (16-unit slice). Graduate live-proven `4×` pools immediately after `P0`. |
| **`R3`** | **Halve `#models-architect` capacity (`16 → 8`) for `VM2` direct Math planning (`Astra §5.3`)** | `#models-architect` already reads `context.md` (`59.8 KB × 16`) plus `16` `brief.md` files (`worker-briefs.md:86`). Removing `brief.md` *reduces* `ma`'s read load, and `204/266` Stein `concept` units have `0` child parts. Halving to `8` wastes `+30` extra `ma` workers on Stein, especially once `LE5` shrinks `context.md` from `59.8 KB → ~11 KB`. | Keep `16` units/packet for Math `concept` direct `ma`, and test `12–16` for Math `formal` directly (never default to `8`). |
| **`R4`** | **11-state warm writer lifecycle machine (`NEW → ... → RETIRED`) + `300k`/`350k` context predictor + 8 per-pool warm policies (`Astra §4.5`)** | Astra's own calculation (`+40.21M` cached reads vs. `273k` startup savings, `0.68%` break-even) already disproved `4×` warm `fill→derive` reuse. Keeping an 11-state in-memory session tracker and context estimator across 8 sub-pool rules for a speculative, likely cost-negative feature violates *"One structure, no fallback."* | **Drop `VM1` for Math `4×` bundles** (clean stage-local bundling is one simple structure). Keep warm reuse only as a minimal, zero-state-machine continuation for single-model Econ `split`/`close` repairs if ever needed. |
| **`R5`** | **Defer small-paper `1b Terms Merge` cross-book packing indefinitely & avoid committing Econ `LE1` (`Astra §9.2.C, §11`)** | `swarm-term-discovery-proposal.md` proved that *reusing `te` workers* or *stuffing multiple books into 1 turn* broke merge — not running `≤4` tiny `3–9 KB` Econ papers (`≤300` combined candidate rows) in a **fresh** `tm` worker at **1 book per turn** (while books `>150` rows stay `1×`). Likewise, Econ's ad-hoc `25`-worker historical packing is undocumented and fragile; migrating Econ onto the deterministic `pack_job_bundles` engine is strictly cleaner and safer. | Include size-capped fresh `tm` bundling (`≤4` tiny papers, `≤300` rows, 1 book/turn) in `LE4`, and migrate Econ cleanly onto `pack_job_bundles` in Release 1. |
| **`R6`** | **Add new manual `--round` & `--explore-chars` CLI flags and breaking `schema_version: 2` `children` type change (`Astra §13.1–13.2`)** | Requiring coordinators to manually pass `--round 3` invites operator error when the coordinator can auto-detect round depth from existing `review-*.json` files. Breaking `children: list[str]` to `list[dict]` churns existing tests unnecessarily when `child_keys: ["book:id", ...]` (alongside `packet["book"]` + `packet["id"]`) is backward-compatible. Exposing `--explore-chars` as a CLI knob contradicts keeping tuning in one small policy table. | Auto-detect review round from `_work`; keep `children` backward-compatible alongside `(book, id)` keys; keep `ExploreChars` in the variant profile once qualified. |
| **`R7`** | **Only halt at review-round cap without stopping Round 3+ stylistic ping-pong between fresh reviewers (`Astra §2.3, §8`)** | Closing `rereview` (`P0`) guarantees no unverified fix slips through — which is essential — but without constraining `Round ≥ 3` fresh reviewers from nitpicking prose phrasing (`思路`/`解读` rewording seen in Stein `review-50`), books will still stall at the cap and force manual owner recovery. | On `Round ≥ 3` (`--changed`), instruct fresh reviewers to emit `fix` **only for mathematical, logical, condition, dependency, or notation errors** (no stylistic rewrites of accurate prose), while keeping `rereview == []` mandatory before finish. |

---

## 5. Locked Two-Release Blueprint (Combination B — Implementation Deferred)

### Release 1 — Zero-Rust Dispatch, `P0` Gate & `VM2` Direct Math Architect
1. **P0 Correctness (`_shared/zt_digest_swarm_core.py`):**
   - `cmd_models_finish` (`:4351-4371`): read each completing model's `state.json` entry and refuse completion whenever `rereview` is non-empty (alongside existing `pending_reviews` and `needs_split` checks).
   - `cmd_models_derive` (`:3752`): pass `-StrictAudit` on `-Need` splits; validate every `(work, address, need)` tuple against exactly one canonical active work directory, rejecting malformed `need < 2`, duplicate targets, and unmatched tuples.
2. **Bundler Unification (`LE1`–`LE4` in `_shared/zt_digest_swarm_core.py` & `zt_econ_swarm_commands.py`):**
   - Graduate Math `4×` (`0b`, `0d-1`, `3c`, `3e`, `3f`, `3g`, `4a-fix`, `4b-1a`, `4b-2` math, `5-pre`, `5c`, `5d-1`, `6b`) from shadow mode to default.
   - Enable `4×` same-chapter Math `2a` bundling (capped at `≤25k` source chars) and raise `bdr` (`3e` review) from `4× → 6×`.
   - Open `pack_job_bundles` to Econ (`:637,1861,2273,3222,4647,5294` + `zt_econ_swarm_commands.py:1154,1576`): resolve Econ model keys from `state.json`/`plan.json` (never `_load_math_book_meta` → `"unknown"`), split `_review_kind` (`formal` vs. `empirical`), count empirical review targets from `ALLOW` (keeping `≤12` cards/bundle), cap Econ `mw` at `1–2×` & `≤60` parts (oversized `>60` solo), add backward-compatible `(book, id)` `child_keys`, auto-detect review round from `_work`, and add `LE4` cross-book small-paper bundling (`org/sk` `≤4` books / `≤80 KB`; `ma` `≤4` books / `≤12` models with ≤1 validator per staging dir; fresh `tm` `≤4` tiny papers / `≤300` rows, 1 book/turn; `pi` `≤8` models; `pd` `4 × 12` pairs).
   - Support `mode: "single_turn"` (`turn_count: 1` with `len(packets) ≤ 6` & `target_count ≤ 12`) for Pilot 1 Math `mr`, and `6×` (`≤16` child parts) for Pilot 1 Math `concept` `mw`.
3. **Vertical Wins (`VM2`, `VM4`, `VM5` in `_shared/zt_digest_swarm_core.py`, `SKILL.md`, `references/worker-briefs.md`):**
   - `VM2`: keep native `zt-digest model -Step brief` (preserving resumed fill/derive jobs from `compiler.rs:4022-4031`); suppress LLM `#models-brief` jobs for eligible Math units (`concept` default immediately, `formal` gated behind Pilot 2); relax `cmd_models_architect_jobs:3405` to emit `brief: null` for `direct_source_planning` while keeping `16`-unit `concept` / `12–16`-unit `formal` packets (`R3`).
   - `VM4`: continue warm `org` worker into `skeleton` iff `organize` published + `skeleton-start` succeeded + book emitted a skeleton job; write empty `[]` for `step5a_notes_jobs.json` when empty to prevent stale files.
   - `VM5`: add the 6-point self-check checklist to `#models-writer` and add the `Round ≥ 3` substance-only review instruction to `#models-reviewer` (`R7`).
4. **Tests, Docs Sync & 2 Lean Copied-Box Pilots (when implementation is ordered):**
   - Extend `test_zt_math_swarm.py` & `test_zt_econ_swarm.py` to cover every `P0`/bundler/`VM2`/`VM4` invariant.
   - Sync `docs/agents/zt-econ-digest-swarm-job-map.md`, `docs/agents/zt-math-digest-swarm-job-map.md`, and skill mirrors in the same commit as the code change.
   - Run Pilot 1 (1-turn Math `mr` + `6×` concept `mw`) and Pilot 2 (`VM2` direct Math `formal` `ma` at `12–16` units) on a 1-chapter copied-box slice before enabling those two pools as default.

### Release 2 — Minimal Rust Efficiency Upgrades
1. **Native `rereview` Gate (`tools/zt-digest/src/ledger.rs:16431`):** Mirror `P0` `rereview == []` check natively in `model_finish` (+ unit test).
2. **Locked `LE5` Catalog Scoping (`tools/zt-digest/src/model/context.rs:667`):** For `math_unit`, filter embedded `## 本书的其他模型` to **same-chapter + cited-premise heads** (keeping self-exclusion; Econ unchanged). Eliminates `~20+ MB` of repeated catalog bloat with `0` new files, `0` extra worker reads, and `0` `ledger.rs`/`source-review.json` schema changes (`D2`, `R1`).
3. **Terms Explore (`tools/zt-digest/src/terms.rs:141` + `scripts/book-digest/layer-steps.ps1:212`):** Fix numeric section filename sorting for fresh claims (preserving existing claims during recovery) and run one isolated `30k` vs. `45k` `-ExploreChars` quality comparison.

---

## 6. Locked Decisions Log (`D1`–`D3`)

| ID | Decision | Owner / Authority | Locked Resolution (2026-12-12) |
|---|---|---|---|
| **`D1`** | **Target Design Combination** | Owner approved | **Revised Combination B (Releases 1 + 2)** is approved; Combination C remains rejected. |
| **`D2`** | **`LE5` Catalog Shape (`context.rs:667`)** | Delegated by owner | Locked to **scoped same-chapter + cited-premise heads inside `context.md` for `math_unit`** (full catalog preserved for Econ; zero new files, zero extra tool calls, zero `ledger.rs`/`source-review.json` schema changes). |
| **`D3`** | **Implementation Timing** | Owner instruction | **Proposal & design combination locked only — do not implement now.** Keep production code, skills, job maps (`docs/agents/zt-*-digest-swarm-job-map.md`), and `D:\zt` untouched until an explicit implementation launch is ordered. |
