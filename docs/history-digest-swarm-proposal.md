# Proposal & Detailed Design: Migrating `zt-history-digest` to `/zt-history-digest-swarm` on the Shared Swarm Core

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Proposal & Detailed Design (audited by **Astra** `gpt-6.3-astra`, `high` effort, standard tier, session `01a2731a-fdad-70e3-82b1-25b9b05b3ea1`; code-verified `A1`–`A13` and adjudicated `R1`–`R5`; ready for owner review — no production code, installed skills, job maps, or `D:\zt` modified) |
| **Date** | 2026-12-13 |
| **Repo & Engine Baseline** | `E:\zet` at commit `18549341` (`zt 0.80.0`, `zt-digest 0.68.0`, `zt-check 0.25.2`, `zt-digest-base 5.13.1`, `zt-econ-digest 6.13.1`, `zt-math-digest 5.15.1`, `zt-history-digest 1.2.1`); shared swarm engine `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` (`7,242` lines) |
| **Target Skill & Entrypoint** | `C:\Users\chenx\.gemini\config\skills\zt-history-digest-swarm\` (`SKILL.md`, `scripts/zt_history_swarm.py`, `scripts/test_zt_history_swarm.py`, `references/{job-map,worker-briefs,quality-and-recovery}.md`) |
| **Target Executor** | `gemini-4-hydrogen-high` (**Gemini 4 Hydrogen, High**) for all parallel cognitive workers; **`0` Neon calls** (no `model-map`); **`0 LLM`** deterministic coordinator steps |
| **Empirical Baseline** | 11 real `group_by="chapter"` history books under `D:\zt-digest\` (`machiavelli1883discourses`, `malleson2019fayum`, `sylla2018hamilton`, `rowlandson1996landowners`, `bowman2007oxyrhynchus`, `hickey2012wine`, `borrut2016christians`, `kennedy2001armies`, `kennedy2025land`, `sijpesteijn2013shaping`, `ugolini2017evolution`) plus 4 pre-chapter legacy history runs |
| **Chinese Edition** | [`docs/history-digest-swarm-proposal.zh.md`](history-digest-swarm-proposal.zh.md) (shared decision IDs `H1`–`H7`, Astra finding IDs `F01`–`F15`, accepted items `A1`–`A13`, refutations `R1`–`R5`, and section numbering `§0`–`§7`) |
| **Related Docs** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md), [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md), [`docs/agents/digest-job-map.md`](agents/digest-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md), [`docs/math-digest-swarm-proposal.md`](math-digest-swarm-proposal.md), [`docs/digest-swarm-2d-optimization-proposal.md`](digest-swarm-2d-optimization-proposal.md), [`docs/digest-group-boundary-proposal.md`](digest-group-boundary-proposal.md), [`docs/swarm-term-discovery-proposal.md`](swarm-term-discovery-proposal.md), [`docs/remove-link-check-proposal.md`](remove-link-check-proposal.md) |

---

## 0. Executive Summary

**Core thesis:** Migrate the third and final Claude Code digest workflow — `zt-history-digest` (`v1.2.1`, currently Haiku managers + Opus Organize + DeepSeek subagents) — to an Antigravity swarm skill **`/zt-history-digest-swarm`** built directly on the **exact same shared Python coordinator** (`_shared/zt_digest_swarm_core.py`) as `/zt-econ-digest-swarm` and `/zt-math-digest-swarm`. Because `zt-history-digest` is the pure ZT digest base plus the history card supplement (`dsh-history-cards.zh.md`) and `-GroupBy chapter` — with **zero** Model, Event, Finding, or Math layers — the migration is **100% zero-Rust and zero-PowerShell**: it adds one static `HISTORY_PROFILE` to `_shared/zt_digest_swarm_core.py`, fixes `13` code-verified Python/contract gaps (`A1`–`A13`, many shared across variants), and ships a ~35-line thin entrypoint `zt_history_swarm.py` (`extra_registrars=()`).

Four verified findings from auditing `zt-history-digest.blueprint.json`, `dsh-history-cards.zh.md`, `tools/zt-digest/src/{prepare,ledger,coverage,term_cards,card,figures,bridge,skeleton,finalize,report,term_link}.rs`, `scripts/book-digest/{layer,cited,term,book}-steps.ps1`, `_shared/zt_digest_swarm_core.py`, and 11 real `group_by="chapter"` history books govern this design:

1. **Zero variant-only stages, 100% shared-core reuse:** Every active stage of `zt-history-digest` (`0a` preflight/backup, `0b` figure-explain, `0c` prepare, `1a-1` terms-explore, `1a-2` cited-list, `1b` terms-merge, `2a` digest, `2b` cards, `4a` cards-book, `4b` link/cited-cards/term-cards, `5a` organize, `5b` skeleton, `5c` figures, `5d` bridge/term-link, `6a–6d` audit/finalize/cleanup/verify, `6.5` tail-lists) already exists in `_shared/zt_digest_swarm_core.py`. Steps `0d` (math skeleton/notation), `2.5` (Neon `model-map`), `3a–3g` (events, findings, models, explain, evidence-link, math boundary/proof), `4c` (`link-check`, permanently removed), `5-pre` (math theory), `6c-2` (math check), and `7` (post-digest model passes) are all cleanly absent.
2. **All swarm improvements since Claude Code are preserved verbatim (`H2`):** Multi-book batch execution, persistent `ZtBatchSession` (`NDJSON`), automated Step `0a` preflight + `VACUUM INTO` backup + identity-checked reuse, Step `0b` `4 × 8` bundled Figure-Explain, Step `1` Swarm Term Discovery (`T1`–`T5`: `1×` isolated `~30k` ranges + range-reading override + `terms-check` + concurrent `1a-2` `#cited-list` + `LE4` fresh `tm-*` packing), Step `2a` adaptive bundling, Step `4a-fix`/`4b-1a`/`5c`/`5d-1`/`6b` `LE1` `4×` bundling, `link-check` (`Step 4c`) removal parity (`link_barrier_layer = "organize"`), Step `5a→5b` `VM4 + LE4` warm continuation + multi-book packing (`≤4` books / `≤80 KB` `skeleton/job.md`), `verify-skeleton` R2 dry-run guard, zero-staleness multi-book `5c → 5d-1 → 5d-2` barriers, fail-closed Step `6` finalization + `verify`, Step `6.5` deterministic `tail-lists` (`S4`), BOM/Lock guards, and `child_keys` (`book:id`) identity.
3. **History's defining mechanical difference is `-GroupBy chapter` → multi-part `then` digest jobs (and oversized whole-group Step `4a` review jobs):** Across the 11 real `group_by="chapter"` history books, two distinct structural regimes appear:
   - **Multi-section chapter-bounded groups** (`sijpesteijn2013shaping`: 16/16 groups, up to **15** sections / `14` `then` entries, med `24,728` chars; `hickey2012wine`: up to 12 sections; `ugolini2017evolution`: up to 12; `kennedy2025land`: 33/43 groups, up to 9). Here `ledger.rs:10394` emits `prompt.md` (Section 1, with `SELF-CHECK:` stripped) plus `then = [part-2.md .. part-N.md]` (carrying both `SELF-CHECK:` lines only on the final `part-N.md`). Each such job MUST run **`1×` solo**, exhausting its entire ordered `then` schedule into `draft.json`, and `cmd_progress` cannot be used to release the Step `2a` barrier (`A2`).
   - **Single-section short chapters** (`machiavelli1883discourses`: 105 groups, 102 with `then == []`, med `2,952` chars; `rowlandson1996landowners`: 36/44 single-section). Packing up to **`4×` remaining single-section groups within the same book capped at `≤25,000` combined UTF-16 source chars** (`1` group/turn via `pack_job_bundles`) cuts Machiavelli from **`105 → 30` workers (`-71.4%`)** while automatically keeping every multi-section `then` group and every `>25k` group strictly `1×` solo (`A6`).
4. **Hardening caught by our audit + Astra (`A1`–`A13`, with `R1`–`R5` over-design refuted):** Adding `HISTORY_PROFILE` exposed real Python core defects that affect history immediately (and benefit econ/math too): missing `-GroupBy chapter` and `group_by`/blueprint-version checks in `_prepare_argv` / `_prepared_identity_issue`, scattered `variant == "econ"` gates that would silently swallow `--bundles-out` on `step5a-*` for history, dropped `then` in digest `--slices-out` and underweighted `pack_buckets`, `cmd_step4b_start` defaulting missing `kind` to `"math"`, `cmd_verify` reading nonexistent `rr["contracts"]["base_version"]` instead of `rr["identity"]["workflow"]["base_version"]` and ignoring `coverage.uncovered`, and `cmd_tail_lists` checking `cards_changed > 0` before checking `complete`/`cards_refused` and omitting a post-relink `zt-check --tree`. Meanwhile, we explicitly refute `5` over-designed or over-defending items from Astra's review (`R1`–`R5`) — keeping the migration **zero-Rust and zero-PowerShell**.

### Decision Summary (`H1`–`H7`)

| ID | Decision | Scope | Concrete Design |
|---|---|---|---|
| **`H1`** | **Shared Core + `HISTORY_PROFILE` + Thin Entrypoint (`0` Rust / `0` PS1)** | `_shared/zt_digest_swarm_core.py`, `zt_history_swarm.py` | Add `HISTORY_PROFILE` (`variant="history"`, `group_by="chapter"`, `has_models=False`, `bundle_small_books=True`, `bridge_profile="book"`, `link_barrier_layer=None`, `has_math_stages=False`, `has_post_digest=False`) and a ~35-line `zt_history_swarm.py` (`extra_registrars=()`). Keep Rust `zt-digest` and PowerShell `*-steps.ps1` untouched (`R1`, `R2`, `R5`). |
| **`H2`** | **Preserve All Swarm Improvements Over Claude Code** | Steps `0a`–`6.5` | Maintain `ZtBatchSession`, `gemini-4-hydrogen-high` roster (`0` Neon), `T1`–`T5` Step `1` term discovery + concurrent `cited-list`, `LE1` `4×` bundling (`0b`, `4a-fix`, `4b-1a`, `5c`, `5d-1`, `6b`), `LE4` small-book packing (`1b` `tm-*`, `5a/5b` `org→sk`), `VM4` warm `org→sk` continuation, `link-check` (`4c`) removal parity, fail-closed Step `6`, and `S4` Step `6.5` `tail-lists`. |
| **`H3`** | **Adaptive Step `2a` History Digest (`group_by="chapter"` + `then` Guard)** | `cmd_layer`, `_emit_layer_bundles`, `#digest` brief | Pass `-GroupBy chapter` in `_prepare_argv`. In `step2-digest` bundling for `history`: any job with `bool(job.get("then"))` or missing/`>25,000` source chars runs **`1×` solo**; single-section `then == []` groups pack up to **`4×` same-book groups capped at `≤25,000` combined UTF-16 source chars** (`1` group/turn). Fix `pack_buckets` & `--slices-out` to preserve `then`; distinguish bundle `turn_count` from intra-packet `then` continuation (`A2`, `A5`, `A6`, `A7`). |
| **`H4`** | **Notes-Only & Zero-Math Enforcement Across Digest, Terms & Verify** | `prepare`, `digest`, `step4b-start`, `verify`, parser | Enforce `dsh-history-cards.zh.md` (`C5` + `notes_only_fault`), omit all `models-*` subcommands from `build_core_parser` when `not profile.has_models`, restrict `layer` choices to `terms|digest|cards|link`, reject non-`concept` `term-cards` jobs in `history` (explicitly ignoring `term-steps.ps1`'s boilerplate math-promotion text in the worker brief, `A10`/`R5`), and verify `identity.variant == "history"`, `placeholders.status == "verified"`, `model_count == 0`, `part_count == 0` (`A12`). |
| **`H5`** | **Unify `bundle_small_books` (`VM4 + LE4`) Across Econ & History** | `core.py:655, 667, 5498, 5591, 5677` | Replace scattered `variant == "econ"` checks with `profile.bundle_small_books` (`True` for `econ` and `history`, `False` for `math`), enabling `LE4` fresh `tm-*` bundling (`≤4` small works & `≤300` rows, `>150` solo) and `VM4 + LE4` `org → sk` warm continuation (`≤4` books & `≤80 KB` combined `skeleton/job.md`, `>80 KB` solo) while keeping conditional `cards-notes` → `step5a-notes-finish` intact (`A11`). |
| **`H6`** | **Fix Shared Verification, Reuse & Step `6.5` `tail-lists` Gaps** | `_prepared_identity_issue`, `cmd_verify`, `cmd_tail_lists` | Check `group_by` and blueprint major.minor compatibility on staging reuse (`A12`); read `rr["identity"]["workflow"]["base_version"]` (fixing the nonexistent `contracts` key bug) and require `coverage.uncovered == 0` while keeping `c2`/`c4` telemetry non-blocking (`A3`/`R3`); require clean complete `-PlanOnly` before conditional `tail-lists` relink and re-run `zt-check --tree` after any relink write (`A13`). |
| **`H7`** | **Lean Verification & Isolated Copied-Box History Pilot** | `test_zt_history_swarm.py` + `D:\zt-test\...` | Run 100% regression on `test_zt_econ_swarm.py` and `test_zt_math_swarm.py`, add focused unit tests covering `H1`–`H6` (`A1`–`A13`), and qualify one short history book (or multi-section chapter slice) end-to-end on an isolated copied box (`D:\zt-test\...`, never `D:\zt`) before live rollout. Keep `zt-literature-organize`, `zt-term-sync` (`-Type history`), `zt-original-text-subtree`, and `zt-idea-grow` external. |

---

## 1. Empirical Baseline & Cross-Workflow Comparison

### 1.1 Empirical Profile of Real History Books (`D:\zt-digest\`, `group_by="chapter"`)

Measured read-only from the 11 `group_by="chapter"` history runs on disk (plus replay of the proposed Python packers by Astra):

| Book (`CitationKey`) | Groups | Sections | Multi-Sec Groups (`then != []`) | Max Secs/Grp (`then` len) | Med. Group Chars | Terms (`te` / `tm` rows) | Figs (`fig_j`) | `org` KB | `sk` KB | Proposed `2a` Bundles | Proposed `5a/5b` |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `machiavelli1883discourses` | 105 | 111 | 3 | 4 (`3`) | 2,952 | 230 (`9` / `381`) | 1 (`0`) | 1.6 | **195.7** | **30** (`-71%`) | Cold solo (`>80 KB`) |
| `malleson2019fayum` | 20 | 44 | 12 | 6 (`5`) | 15,452 | 255 (`10` / `428`) | 70 (`9`) | 1.4 | 35.1 | ~14–16 | Warm `org→sk` |
| `sylla2018hamilton` | 19 | 31 | 8 | 5 (`4`) | 10,564 | 279 (`10` / `395`) | 2 (`8`) | 1.5 | 34.8 | ~11–12 | Warm `org→sk` |
| `rowlandson1996landowners` | 44 | 59 | 8 | 4 (`3`) | 8,039 | 390 (`16` / `546`) | 17 (`9`) | 3.7 | 74.8 | ~20–24 | Warm `org→sk` |
| `bowman2007oxyrhynchus` | 38 | 90 | 20 | 7 (`6`) | 20,274 | 774 (`28` / `1,172`) | 129 (`13`) | 2.1 | 65.9 | ~26–28 | Warm `org→sk` |
| `hickey2012wine` | 19 | 67 | 14 | 12 (`11`) | 19,366 | 305 (`12` / `441`) | 6 (`8`) | 1.3 | 35.5 | **19** (solo) | Warm `org→sk` |
| `borrut2016christians` | 14 | 54 | 13 | 6 (`5`) | 23,160 | 341 (`12` / `453`) | 22 (`7`) | 1.8 | 26.0 | ~14 (solo) | Warm `org→sk` |
| `kennedy2001armies` | 15 | 56 | 11 | 8 (`7`) | 13,050 | 267 (`8` / `360`) | 5 (`9`) | 1.1 | 28.5 | ~12–13 | Warm `org→sk` |
| `kennedy2025land` | 43 | 151 | 33 | 9 (`8`) | 21,006 | 785 (`33` / `974`) | 89 (`16`) | 2.3 | 79.2 | ~36–37 | Warm `org→sk` |
| `sijpesteijn2013shaping` | 16 | 127 | **16** | **15 (`14`)** | 24,728 | 230 (`14` / `417`) | 57 (`13`) | 0.8 | 33.5 | **16** (solo) | Warm `org→sk` |
| `ugolini2017evolution` | 13 | 65 | **13** | **12 (`11`)** | 22,774 | 458 (`8` / `607`) | 1 (`8`) | 2.7 | 24.1 | **13** (solo) | Warm `org→sk` |

**Key empirical takeaways that shape the design:**
- **Two `2a` regimes:** Monograph books with sub-sections pack into `13–43` multi-section `then` groups (up to `15` sections / `24.7k` chars), whereas chapter-per-heading classics like Machiavelli produce `105` tiny `~3k`-char single-section chapters. Adaptive bundling handles both cleanly with one rule.
- **Step `4a` oversized whole groups are normal (`A9`):** Because chapter-bounded groups hold `~40–90` Cards, `10` of the `11` books had Step `4a` review jobs exceeding `40` Cards (Hickey `94` Cards in `9` parts, Kennedy *Armies* `89`, Sijpesteijn `87`, Sylla `78`, Ugolini `72`).
- **Step `0b` / `5c` Figures and `5d-1` Bridge save heavily under `4×` bundling:** Figure-heavy monographs (`bowman` `129` figs / `13` jobs, `kennedy2025` `89` figs / `16` jobs, `sijpesteijn` `57` figs / `13` jobs) drop `4×` on both `0b` and `5c`, and `5`-job Bridge (`60` max sources ÷ `12`) drops from `5 → 2` workers per book.
- **Step `5a` Organize notes happen in real history books (`A11`):** Borrut (`5` notes), Kennedy *Land* (`1`), and Sylla (`1`) all triggered the conditional `cards-notes` detour before Skeleton.
- **Step `5a→5b` `VM4 + LE4` fits 10 of 11 books:** `org` surveys are `0.8–3.7 KB`; `10/11` `skeleton/job.md` files are `24.1–79.2 KB ≤ 80 KB` (eligible for warm `org→sk` continuation), while Machiavelli's `195.7 KB` (`200,437` bytes) automatically falls back to cold `1×` solo!
- **Step `1b` Terms Merge monographs stay solo automatically:** All 11 full monographs have `360–1,172` candidate rows (`>150`), so `LE4`'s `solo_if_fn` (`rows > 150`) runs them `1×` solo while allowing batches of short history essays/articles (`≤150` rows each, `≤300` combined, `≤4` works) to share a fresh `tm-*` worker.

### 1.2 Cross-Workflow Structural Comparison (Four-Way Matrix)

| Stage / Phase | `/zt-econ-digest-swarm` (Current) | `/zt-math-digest-swarm` (Current) | `zt-history-digest` v1.2.1 (Claude Code) | `/zt-history-digest-swarm` (Proposed Target) | Structural Class |
|---|---|---|---|---|---|
| **0a. Preflight & Backup** | `preflight --backup --dry-run` (`-Variant econ -ModelMap`) | `preflight --backup --dry-run` (`-Variant math`) | Manual dry-run `prepare -GroupBy chapter` + `args`/`source` | `preflight --backup --dry-run` (`-Variant history -GroupBy chapter`, `dsh-history-cards.zh.md`, `VACUUM INTO`, archive/heading pins) | **Shared + Profile Hook** |
| **0b. Figure-Explain** | `figure-explain-start` (`4 × 8` imgs) → `explain-finish` | `figure-explain-start` (`4 × 8` imgs) → `explain-finish` | Separate `zt-figure-explain` workflow | **Identical** (`4 × 8` imgs via `step0_fig_bundles.json`, require `open == 0 && refused == 0`, `A8`) | **Shared Identical** |
| **0c. Prepare** | `prepare` (`-Variant econ -ModelMap`) | `prepare` (`-Variant math`, `keep_exercises=true`) | `book-steps.ps1 prepare` (`-Variant history -GroupBy chapter`) | `prepare` (`-Variant history -GroupBy chapter`, `dsh-digest-base.zh.md,dsh-history-cards.zh.md`, no `-ModelMap`; identity + `group_by` + blueprint-compat check `A12`) | **Shared + Profile Hook** |
| **0d. Math Skeleton & Notation** | *Absent* | `math-index` → `math-skeleton` → `math-notation` | *Absent* | *Absent* | **Math-Only** |
| **1a-1. Terms Explore** | `#terms-explore` (`1×` `~30k` slice, waves `≤12`) → `terms-check` | **Identical** | `terms` explorers (`8`/Haiku manager, `~30k`) | **Identical** (`1×` isolated slice via `--slices-out`, Range-Reading Override, `terms-check --batch-check --kind explore` + `check-bom` before `apply`, `A8`) | **Shared Identical** |
| **1a-2. Cited List Read** | `#cited-list` (`1×`, `4×60` lines, concurrent `cl-*`) | **Identical** | `zt-cited-cards` list (`4×60` lines) | **Identical** (concurrent `cl-*` pool, `swarm-list-state.json`, `list-finish` asserts `unit == "done"` or settled reuse) | **Shared Identical** |
| **1b. Terms Merge** | `#terms-merge` (`LE4`: `≤4` tiny / `≤300` rows, `>150` solo) | `#terms-merge` (`1×` fresh/book) | `terms-merge` (`1` fresh DeepSeek/book) | **Same as Econ `LE4`** (`bundle_small_books=True`: fresh `tm-*`, `≤4` small works & `≤300` rows, `>150` solo; `terms-check --kind merge` + `check-bom` + `terms finish`) | **Shared (`LE4`)** |
| **2a. Digest Reading Notes** | `1×` via `--buckets-out` (`model_fragments`) | `4×` same-chapter (`≤25k` chars) via `*_bundles.json` | `group-start` (`group_by="chapter"`, `then` = `1` msg/unit, `C5` notes-only) | **Adaptive History Bundler (`H3`):** `then != []` or `>25k` → **`1×` solo** (exhaust full `then` into `draft.json`); `then == []` & `≤25k` → **`4×` same-book (`≤25k`)**; `check-bom --stage digest` → `layer digest finish` (`gate_complete=true`, `A1`) | **Shared + History Policy** |
| **2b. Per-Group Offline Cards** | `layer cards start` (`0 LLM`, `_finish_gate_ok`) | **Identical** | `zt-cards-layer` | **Identical** (`0 LLM`, asserts `gate_complete=true`) → **direct to Step `4a`** | **Shared Identical** |
| **2.5. `model-map` (Neon)** | `1` **`gemini-4-neon-medium`** call/book | *Absent* | *Absent* | *Absent* | **Econ-Only** |
| **3a–3g. Events / Findings / Models / Math** | `3a` Events, `3b` Findings, `3c` Models, `3d` Evidence-Link | `3c` Math Units, `3e` Boundary, `3f` Proof, `3g` Explain Drain | *Absent* (`fill: {}`, refuses `models/events/findings: true`) | *Absent* (`models-*` omitted from CLI; `layer` rejects `events`/`findings`/`explain`) | **Econ / Math Only** |
| **4a. Whole-Book Card Cycle** | `1×` main (`40`-card target in `12`-card `then`); `4 × ≤8` fix | **Identical** | `zt-cards-book` (`40` target, `12`/part, `16` orphan, `8` fix) | **Identical** (`step4a-start/apply/finish`, `40`-card soft target keeping oversized chapter groups whole `A9`, `4 × ≤8` `cbf-*` fix, `quality_complete=true`) | **Shared Identical** |
| **4b-1a. Links** | `4×` native `Join-LinkJobs` (`≤3` groups / `≤30` gaps) | **Identical** (`math-link-prefix.md`) | `prepare-link` + `link` (`link-prefix.md`) | **Identical** (`4×` via `step4b_link_bundles.json`, `link-prefix.md`, verify all `expected_outputs`) | **Shared Identical** |
| **4b-1b. Cited Cards** | `1×`, `4 × 12` `then` works | **Identical** | `cited-cards` (`4 × 12` `then`) | **Identical** (`1×`, `4 × 12` `then`, `no_list` supported cleanly) | **Shared Identical** |
| **4b-2. Term Cards** | Concept `1×` (`4×12`); Math `4 × 2` (+ self-review) | **Identical** | `term-cards` (100% `concept` `4×12`, `no_math_in_a_history_book`) | **100% `concept` `1×` (`4 × 12` `then`)** + 1 retry wave; rejects unexpected non-`concept` `kind`, prohibits promotion/verdicts in brief (`A10`, `R5`) | **Shared + History Guard** |
| **4c. `link-check`** | **REMOVED** | **REMOVED** | **REMOVED** (`v1.2.1`, `base 5.13.1`) | **REMOVED** (`link_barrier_layer = None` → routes `4b` directly to `5a`) | **Removed Parity** |
| **5-pre. Math Theory** | *Absent* | `4 × (1–4)` Theory Cards | *Absent* | *Absent* | **Math-Only** |
| **5a. Organize** | `VM4 + LE4` (`≤4` books `org-*`) + conditional `cards-notes` | `1×` `org-*` + `VM4` + `cards-notes` | Opus `zt-organize` + `cards-notes` | **Same as Econ `VM4 + LE4`** (`≤4` books `org-*`, Hydrogen High, conditional `cards-notes` → `step5a-notes-finish`, `A11`) | **Shared (`VM4 + LE4`)** |
| **5b. Skeleton** | `VM4 + LE4` (`≤4` books / `≤80 KB`), `verify-skeleton` | `1×` `sk-*` + `VM4`, `verify-skeleton` | `zt-digest skeleton` + `publish` | **Same as Econ `VM4 + LE4`** (`≤4` books / `≤80 KB` warm or cold; `>80 KB` solo; `verify-skeleton` dry-run R2 guard) | **Shared (`VM4 + LE4`)** |
| **5c. Figures** | `4 × ≤80` Cards (`step5c_fig_bundles.json`), all-book barrier | **Identical** | `zt-figures` (`≤80` Cards/job) | **Identical** (`4 × ≤80` Cards, all-book barrier; 0-figure books still publish cleanly) | **Shared Identical** |
| **5d-1. Bridge** | `4 × ≤12` sources (`-Profile book`, `60×5`), all-book barrier | `4 × ≤12` sources (`-Profile math`) | `zt-bridge` (`profile: "book"`) | **Identical to Econ** (`-Profile book`, `4 × ≤12` via `step5d_bridge_bundles.json`, auto-renew `partial` → `bridge-r1`) | **Shared Identical** |
| **5d-2. Term-Link** | `step5d-term-link` (`0 LLM`, `second_cards_changed == 0`) | **Identical** | `zt-term-link` (`0 LLM`) | **Identical** (runs after ALL enabled Bridge books publish) | **Shared Identical** |
| **6a–6d. Finalize & Verify** | `step6-plan` → `6b` (`4 × ≤8` fix) → `step6-finish` → `verify` | Same + `6c-2 math-check` | `audit` → `finalize` → `cleanup` → `report` | **Identical to Econ** + fixed `identity.workflow.base_version`, `uncovered == 0`, `identity.variant == "history"`, `placeholders.status == "verified"`, `models == 0`, `parts == 0` (`A3`, `A12`) | **Shared + Hardened** |
| **6.5. Tail-List Placement** | `tail-lists` (`0 LLM`, `[Term, Cited]` tail + relink) | Same + read-only `math check` | *Manual / `zt-literature-organize`* | **Identical to Econ** + fail-closed initial `-PlanOnly` check & post-relink `zt-check --tree` (`A13`) | **Shared + Hardened** |
| **7. Post-Digest Passes** | `post-triage/hygiene/import/dialogue/report` | *Absent* | *Absent* | *Absent* (decoupled external skills: `zt-literature-organize`, `zt-term-sync`, `zt-original-text-subtree`, `zt-idea-grow`) | **Econ-Only** |

---

## 2. Preserved Swarm Improvements Over Claude Code `zt-history-digest` (`H2`)

Every architectural, quality, and efficiency improvement introduced when migrating `zt-econ-digest` and `zt-math-digest` to Antigravity swarms is carried over cleanly into `/zt-history-digest-swarm`:

1. **Deterministic Python Coordinator + Persistent `ZtBatchSession` (`NDJSON`):** Eliminates Haiku drive managers, DSMP 400-character JSON-line truncation/retyping failures, and per-command process overhead. All commits (`apply`, `publish`, `finish`, `tail-lists`) remain serialized in the coordinator; workers never mutate ledger or archive state directly.
2. **Unified `gemini-4-hydrogen-high` Executor Roster (`0` Neon / `0` Opus / `0` DeepSeek Desktop):** Replaces multi-provider splits (Haiku + Opus Organize + DeepSeek Harness) with a single uniform Hydrogen High worker pool, zero DeepSeek conversation cleanup (`cleanup-run -Step settle-empty -Report`), and quota-safe in-place switching via `swarm(action="model")`.
3. **Native Multi-Book Batch Orchestration with Zero-Staleness Barriers:** One `batch.json` drives `1..N` history monographs or articles together, enforcing batch-wide barriers (`Step 4b → Step 5a`, `Step 5c Figures → Step 5d-1 Bridge → Step 5d-2 Term-Link`) so sibling books never produce stale Bridge targets.
4. **Automated Step `0a` Preflight, WAL-Safe SQLite Backup & Identity-Checked Reuse:** Automates `pwsh >= 7.5` / `zt status` / `zt-digest` / `zt-check` verification, WAL-safe `VACUUM INTO` + `PRAGMA integrity_check` backup, fresh-tree check, dry-run `prepare -Variant history -GroupBy chapter` (surfacing source flags before launch per `workflow-principles.md`), and identity + `group_by` + blueprint-compatibility verification before reusing an existing ledger (`A12`).
5. **Integrated Step `0b` Figure-Explain (`4 × 8` Bundled):** Eliminates running a separate `zt-figure-explain` workflow ahead of time, packing `4 × 8` images per worker with `read_file` inspection and explicit `open == 0 && refused == 0` gating (`A8`).
6. **Step `1` Swarm Term Discovery (`T1`–`T5`) + Concurrent Cited List (`R3`) + `LE4` Merge:** Preserves strict `1×` isolated `~30k` explorer ranges (`--slices-out`, rejecting `--bundles-out`), Swarm Range-Reading Override (preventing the `2.63×` discovery collapse), numeric section sorting (`terms.rs:141`), read-only `terms-check --batch-check` before `apply` (`A8`), concurrent `cl-*` Cited List reading with persisted settled state, and `LE4` fresh `tm-*` small-work bundling (`≤4` works / `≤300` rows, `>150` solo).
7. **Step `2a` Adaptive History Digest (`H3`):** Preserves `-GroupBy chapter` (`digest-group-boundary-proposal.md`) and `then` multi-part depth (`1×` solo for every multi-section chapter group) while adding `LE2`-style `4×` same-book bundling (`≤25,000` UTF-16 source chars, `1` group/turn) for single-section short chapters (cutting Machiavelli from `105 → 30` workers).
8. **`LE1` `4×` Bundling Across All Stateless Pools + `link-check` (`4c`) Removal Parity:** `4×` wave-broadcast bundling on `0b` (`fig-*`), `4a-fix` (`cbf-*`), `4b-1a` (`lc-*`), `5c` (`fr-*`), `5d-1` (`br-*`), and `6b` (`ff-*`), with backward-compatible `child_keys` (`book:id`) and zero `link-check` overhead.
9. **`VM4 + LE4` Warm `5a Organize → 5b Skeleton` Continuation + `verify-skeleton` R2 Guard:** Reuses eligible `org` workers directly for `sk` (halving Step `5a+5b` spawns on single books and cutting multi-book batches up to `80%+`) while auto-isolating oversized `>80 KB` books (Machiavelli `195.7 KB`), preserving the conditional `cards-notes` detour (`A11`), and gating Skeleton writes with native `skeleton -Step apply` dry-run before `-Apply`.
10. **Fail-Closed Step `6` Verification + Step `6.5` Deterministic `tail-lists` (`S4`):** Automates `[术语表, 参考文献]` top-line tail placement (with `>1,000`/`>1,900` two-batch auto-split, `>2,000` escalation, root index tail update, `zt-check --tree`, and `term-link -PlanOnly` convergence + post-relink check `A13`).
11. **Operational Guards Everywhere:** UTF-8 no-BOM enforcement + frozen hash-bound `check-bom` refusal, typed `card_locked` / `scope_refused` exit-`2` propagation, `progress --jobs` output telemetry (with explicit non-barrier guard for multipart `then` drafts `A2`), and `.system_generated/swarm/plan.json` wave tracking.

---

## 3. Target Job Map (`/zt-history-digest-swarm`)

### 3.1 Model Roster & Effort Policy (`history`)

| Role | Antigravity Model ID | Display Name & Effort | Scope |
|---|---|---|---|
| **Coordinator** | Active session model | Coordinator session | Runs `zt_history_swarm.py` over shared `_shared/zt_digest_swarm_core.py` (with persistent `ZtBatchSession`), manages `swarm` waves & `plan.json`, runs all `0 LLM` steps and serialized ledger commits/publishes. Never delegates `apply`/`publish`/`finish` to workers. |
| **Bulk Swarm Executors** | `gemini-4-hydrogen-high` | **Gemini 4 Hydrogen (High)** | Every parallel cognitive worker in Steps `0b`, `1a-1`, `1a-2`, `1b`, `2a`, `4a`, `4b-1a`, `4b-1b`, `4b-2`, `5a`, `5b`, `5c`, `5d-1`, and `6b`. |
| **Deterministic Engine Steps** | `— (0 LLM)` | No model | `preflight`, `prepare (-Variant history -GroupBy chapter)`, `cards start`, `prepare-link`, `verify-skeleton`, `term-link`, `step6-plan`, `step6-finish`, `verify`, `tail-lists`, and all `start`/`apply`/`finish`/`publish` transitions. |
| **Decoupled External Skills** | Outside this swarm | Neon / Opus / independent | Creative `zt-literature-organize`, `zt-term-sync` (`-Type history`), `zt-original-text-subtree` (`<key>~1` verbatim bilingual subtree), and `zt-idea-grow` (Topic trees, Hubs, concept register). |

> **Quota-safe model switching:** Check `swarm(action="models")` before heavy waves. If a worker hits quota or rate limits while `waiting`, switch it in place with `swarm(action="model", name="<worker>", model="<fallback>")` — never `kill` and `add` mid-job.

### 3.2 Complete Stage-by-Stage Job Map (`/zt-history-digest-swarm`)

> **Pipeline topology:** `0a → 0b → 0c → (1a-1 ∥ 1a-2) → 1b → 2a → 2b → 4a → 4b → 5a (+ conditional cards-notes) → 5b → 5c → 5d-1 → 5d-2 → 6a → (conditional 6b) → 6c → 6d → 6.5`.
> Steps `0d`, `2.5`, `3a–3g`, `4c`, `5-pre`, `6c-2`, and `7` do **not** exist in `/zt-history-digest-swarm`.

| Step / Stage | Coordinator Commands (`zt_history_swarm.py` / Core) | Worker Brief & Names | Model & Effort | 1 Job Unit / Bundle Covers | Execution Pattern & Fixed Scope | Self-Check / Gate & Where Size Is Set |
|---|---|---|---|---|---|---|
| **0a. Preflight & Backup** | `preflight --backup --dry-run` *(pinned archive/backup; optional heading filters)* | `—` | `0 LLM` | Whole batch manifest | Deterministic SQLite `VACUUM INTO` + `PRAGMA integrity_check` + dry-run `prepare -Variant history -GroupBy chapter` (`dsh-history-cards.zh.md`, `-NoEventCandidates`) | Asserts `pwsh >= 7.5`, `zt_up`, `integrity_ok`, `coordinates_ok`, `backup["ok"]`, `existing_trees == []` on fresh runs, 0 unresolved source faults (normalize/dismiss per `workflow-principles.md`) |
| **0b. Figure-Explain** | `figure-explain-start --work <W>` → `zt-digest figures -Step explain-finish -Work <W> -Model gemini-4-hydrogen-high` | `#figure-explain` (`fig-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 8` images** (`8`/turn via `step0_fig_bundles.json`) | Wave-broadcast Turn `1..4` (`read_file` on images; `IMAGES_PER_JOB = 8` preserved) | Per-packet `SELF-CHECK:` to `faults: 0`; `explain-finish` MUST assert `ok == true`, **`open == 0`**, AND **`refused == 0`** (`A8`) |
| **0c. Prepare (`-Variant history -GroupBy chapter`)** | `prepare` *(implicit `HISTORY_PROFILE`; forwards heading filters)* | `—` | `0 LLM` | 1 book per call | Deterministic chapter-bounded chunking (`-MaxChars 25000 -GroupBy chapter`, `-MaxUnits` ignored natively; merges `<1,000`-char units first `A4`; no `-ModelMap`). Sets root `literature_type = "history"` (`prepare.rs:1174`) | Asserts `ok == true`, `groups > 0`; existing-ledger reuse checks identity, `group_by == "chapter"`, AND blueprint major.minor compatibility (`A12`) |
| **1a-1. Terms Explore** | `layer terms start --slices-out --max-concurrent 12` → `terms-check --batch-check --kind explore` → `check-bom --stage terms` | `#terms-explore` (`te-1..N`) | `gemini-4-hydrogen-high` | **Exactly 1 emitted explorer range** (`~30,000` UTF-16 chars, whole sections) | **`1×` isolated worker** via `--slices-out` (waves `≤12`; rejects `--bundles-out`). Swarm Range-Reading Override; never mixed with `cited` | Per-slice `check_cmd` to `faults: 0`; **`terms-check --batch-check --kind explore` + report-only `check-bom --stage terms` MUST pass BEFORE `layer terms apply`** (`A8`). Numeric sort in `terms.rs:141` |
| **1a-2. Cited List Read** | `cited list` → `cited list-finish` | `#cited-list` (`cl-1..M`) | `gemini-4-hydrogen-high` | **1 `cited` job entry** (`4` `then` parts × `≤60` lines / `≤12,000` chars = `≤240` lines) | Dedicated `cl-*` pool concurrent with `1a-1`. Exhaust main + all `then` parts in order | Per-part `SELF-CHECK:` (`cited precheck` exits 0 with faults — MUST confirm final line literally prints `faults: 0`); `list-finish` skips settled books and asserts `unit == "done"` |
| **1b. Terms Merge (`LE4`)** | `layer terms apply --slices-out --bundles-out` → `terms-check --batch-check --kind merge` → `check-bom --stage terms` → `layer terms finish` | `#terms-merge` (`tm-1..K`) | `gemini-4-hydrogen-high` | **Up to `4` small works & `≤300` combined rows** (`>150` rows auto `1×` solo) | Fresh `tm-*` worker (never reuses `te-*`), 1 book/turn, waves `≤12`; preserves frozen `explore-*.json` hashes. All full history monographs (`360–1,172` rows) run `1×` solo automatically | Slice `check_cmd` (`terms-check --kind merge`, exit 0, `faults: 0`) + `--batch-check` + `check-bom` + `layer terms finish` (`ok == true && gate_complete == true`) |
| **2a. Digest Reading Notes (`H3`)** | `layer digest start --jobs-out --slices-out` *(emits `step2_digest_bundles.json`)* → `check-bom --stage digest` → `layer digest finish` (`A1`) | `#digest` (`di-1..N`) | `gemini-4-hydrogen-high` | **Multi-section (`then != []`) or `>25k`:** strictly **`1×` solo** (`1` chapter-bounded group, `2..15` observed messages, one initial plus up to 14 ordered `then` continuations). **Single-section (`then == []`, `≤25k`):** up to **`4×` same-book groups** (`≤25,000` combined UTF-16 source chars, `1` group/turn) | Dispatch strictly from `step2_digest_bundles.json`. Multi-section worker reads `shared-prefix.md` (`dsh-history-cards.zh.md`) + `prompt.md`, then exhausts **every** `then` part (`part-2.md`..`part-N.md`) in order appending to `draft.json` without compressing earlier parts (`A6`). **Do NOT use `progress` alone to release finish barrier (`A2`)** | Both exact `SELF-CHECK:` commands (`group-finish -CheckOnly` AND `coverage`, located in final `part-N.md` for `then` jobs) to `faults: 0` (`C5` + `notes_only_fault` refuse Model/Event/Finding Cards). `check-bom --stage digest` → `layer digest finish` asserts `gate_complete == true` (`A1`) |
| **2b. Per-Group Offline Cards** | `layer cards start` | `—` | `0 LLM` | Per-group offline check | Deterministic check strictly after `layer digest finish`; transitions **directly to Step `4a`** | Asserts `_finish_gate_ok` and `gate_complete == true` |
| **4a. Whole-Book Card Cycle** | `step4a-start` → `step4a-apply` → `step4a-finish` | `#card-cycle` (`cb-1..N`, fix `cbf-*`) | `gemini-4-hydrogen-high` | Main: **`40`-Card soft packing target** in `≤12`-Card `then` parts (oversized whole groups up to `~94` Cards / `9` parts kept intact `A9`) + `16`-Card orphan packets. Fix: **`4 × ≤8` Cards** | Main stays `1×` (exhaust every `then` part in order, never cap at `4` parts); conditional fix wave bundles `≤4` `cbf-*` packets via `step4a_fix_bundles.json` | Final-part `SELF-CHECK:` to `faults: 0` (C2 file-only advisory rule on multi-section groups); `step4a-finish` asserts `cards-book` `done` & `quality_complete == true` |
| **4b-1a. Links** | `step4b-start --out-dir` (`prepare-link` + `layer link start`) → `step4b-finish --only link` | `#step4b-link-cited` (`lc-1..N`) | `gemini-4-hydrogen-high` | **Up to `4×` native `Join-LinkJobs` entries** (`≤3` groups / `≤30` gaps per entry) | `1` native Link entry/turn via `step4b_link_bundles.json`; verify every group draft in `expected_outputs`. Uses `link-prefix.md` (`ledger.rs:23112`) | Per-group `SELF-CHECK:` to `faults: 0`; `link:finish` `gate_complete == true`; `owned_paragraph` R22 ratchet |
| **4b-1b. Cited Cards** | *(planned by `step4b-start`)* → `step4b-finish --only cited` | `#step4b-link-cited` (`lc-1..N`) | `gemini-4-hydrogen-high` | **48 cited works** (`4` `then` parts × `12` works) | `1×`, exhaust `then` parts in order; `no_list` books settle cleanly with `0` jobs | Per-part `SELF-CHECK:` to `faults: 0`; `cited:finish` asserts `book == "done"` (or `no_list`) |
| **4b-2. Term Cards (100% Concept)** | *(planned by `step4b-start`)* → `step4b-finish --only term-cards --retry` | `#step4b-term-cards` (`tc-1..N`) | `gemini-4-hydrogen-high` | **48 concept terms** (`4` `then` parts × `12` terms); **`0` math terms** | `1×`, exhaust `then` parts in order. **Prohibit math promotion and verdict generation** (`A10`: ignore `term-steps.ps1` boilerplate promotion text, never read `dsh-term-review-instructions.zh.md`, never write `*-self.json`). Run 1 retry wave if `retry > 0` | Per-part `SELF-CHECK:` to `faults: 0` (`term_cards.rs:2778` refuses `category: "math"`); coordinator rejects non-`concept` `kind` on `history`; `term-cards:finish` asserts `book == "done"` |
| **5a-0. Organize Survey & 4b Gate** | `step5a-start --out-dir` | `—` | `0 LLM` | Whole batch | Asserts all 3 Step `4b` gates (`link`, `citedcards`, `termcards`) for EVERY book before writing any `survey.md` (`link-check` absent) | Refuses `organize-survey` if any Step `4b` gate is open; emits `step5a_org_bundles.json` + `swarm-org-worker.json` |
| **5a. Organize (`VM4 + LE4`)** | `check-bom --stage organize` → `step5a-finish --out-dir` *(+ conditional `cards-notes` → `step5a-notes-finish --keys <affected>`, `A11`)* | `#organize` (`org-1..N`); `#card-cycle` for optional `cards-notes` | `gemini-4-hydrogen-high` | **Up to `4` books** (`1` `survey.md` → `decisions.json` per turn) | Read-only `org` writes `thesis ≤40` chars, `merges: []`, `moves: []`, `notes` (Idea Cards & anchors inside `[[<key>]]` only). Keep `org` waiting while `step5a-finish` runs. If `step5a_notes_jobs.json` is non-empty, run `#card-cycle` + `step5a-notes-finish --keys <affected>` and reload `step5b_skeleton_*` (`A11`) | BOM check + `organize-apply` + `publish organize`. `warm_continue_eligible: true` requires publish ok, `skeleton-start` ok, `jobs > 0`, `notes == 0`, AND `job_md_bytes <= 80 KiB` (cumulative `≤80 KiB` / `≤4` books per `org` worker) |
| **5b. Skeleton (`VM4 + LE4`)** | `verify-skeleton` → `step5b-finish --jobs-out` | `#skeleton` (`sk-1..N` or warm `org-*`) | `gemini-4-hydrogen-high` | **Up to `4` books & `≤80 KiB` combined `skeleton/job.md`** (`>80 KiB` e.g. Machiavelli `195.7 KiB` runs cold `1×` solo) | Send emitted Skeleton packet to waiting `org` worker where `warm_continue_eligible: true`; dispatch fresh cold `sk-*` for oversized books, spillover books, and post-`cards-notes` books | Worker runs dry-run `skeleton -Step apply` (`problems: []`); coordinator `verify-skeleton` enforces BOM + native dry-run (catching `chapters`/`argument` R2 faults); `step5b-finish` asserts `publish skeleton` ok and plans Figures |
| **5c. Figures** | *(planned by `step5b-finish`)* → `step5c-finish` | `#figures` (`fr-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 80` Cards** (`jNNN.md`, `1` packet/turn via `step5c_fig_bundles.json`) | Read `list.md` once; copy `F1`/`F2` IDs (never printed labels). Finish & publish Figures across **ALL** enabled books (including 0-figure books!) before Bridge | Exact `SELF-CHECK:` to `faults: 0`; `step5c-finish` applies & publishes `figures` (`CARDS_PER_JOB = 80`) |
| **5d-1. Bridge Judge** | `step5d-bridge-start` (`-Profile book`) → `step5d-bridge-apply` | `#bridge` (`br-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × 12` selected sources** (up to `60` sources × `5` candidates/book = `≤5` native jobs/book) | Read-only judge, `1` packet/turn via `step5d_bridge_bundles.json`. Renew any `partial` sibling book sequentially (`bridge` auto-archived to `bridge-r1`) retaining full batch membership | Exact `SELF-CHECK:` to `faults: 0`; `bridge-report` + `bridge-apply -Accept all -Apply` (or `publish bridge` when `new == 0`) |
| **5d-2. Term-Link** | `step5d-term-link` | `—` | `0 LLM` | 1 book per call (runs **after ALL books publish Bridge**) | Deterministic `term-link` (`-Occurrences first`) + idempotence check | Asserts `status in ("done", "relinked")` and **`second_cards_changed == 0`** |
| **6a. Audit & Finalize Plan** | `step6-plan --out-dir` | `—` | `0 LLM` | Whole batch | Deterministic `audit` + `coverage -Step` + `finalize -Step plan` | Preserves `fix` / `conflict` / `unresolved` / `no_fix`; emits `step6_fix_jobs.json` + `step6_fix_bundles.json` only for `fix` |
| **6b. Finalize Fix (Conditional)** | `step6-fix-apply` → `step6-fix-scope` | `#card-cycle` (`ff-1..N`) | `gemini-4-hydrogen-high` | **Up to `4 × ≤8` targeted Cards** (`PerJob = 8`) | `1` packet/turn via `step6_fix_bundles.json` (up to 1 extra round), then `finalize scope`, `refresh`, and finalization `term-link` | `SELF-CHECK:` to `faults: 0`; clean RCs at every transition; stops on `partial`/`complete: false` |
| **6c. Finalize Final & Cleanup** | `step6-finish --out-dir` | `—` | `0 LLM` | Whole batch | Fail-closed sequence: `finalize -Step final` (require `status == "done" && complete == true`) → `cleanup-run -Step settle-empty -Report` | Publishes `run-report.json` / `run-report.md` (`complete=true, settled=true, placeholders=0`) |
| **6d. Mandatory Batch Verify** | `verify --json-out` | `—` | `0 LLM` | Whole batch + pinned archive | Deterministic end-to-end gate | Exit `0` (`ok=true`): `zt_ok`, `complete`/`settled`/`content_complete`/`quality_complete`/`cleanup_complete`, `gaps == 0`, `placeholders == 0`, **`placeholders.status == "verified"`**, **`identity.variant == "history"`**, **`models == 0`**, **`parts == 0`**, **`coverage_uncovered == 0`** (`pct == 100`, `A3`), `broken_links == 0`, `layer_faults == 0`, `residual == 0`, `term_link_2nd_changed == 0` (using `identity.workflow.base_version`, `A12`) |
| **6.5. Tail-List Placement (`S4`)** | `tail-lists --json-out` | `—` | `0 LLM` | 1 book (`[术语表, 参考文献]` → top-line tail) | Previewed atomic `apply_batch` (auto-splits if `>1,000` or combined `>1,900`; escalates if `>2,000`), updates root index tail entries only | `apply_batch` `complete=true`, `zt-check --tree` `faults == []`, initial `term-link -PlanOnly` MUST be `ok && complete && cards_refused == 0` before any conditional relink, AND if relink writes cards, **re-run `zt-check --tree` afterward** (`A13`) |

---

## 4. Detailed Technical Design (`H1`, `H3`–`H6`)

### 4.1 `VariantProfile` & `HISTORY_PROFILE` Contract (`_shared/zt_digest_swarm_core.py`)

Extend `VariantProfile` (`core.py:38–83`) with **three minimal, non-breaking fields** (defaulting so existing `ECON_PROFILE` and `MATH_PROFILE` callers require zero signature churn):

```python
@dataclass(frozen=True)
class VariantProfile:
    variant: str
    prepare_instructions: str
    use_model_map: bool
    skip_forms: tuple[str, ...]
    compiler_docs: Mapping[str, str]
    architect_supplement: str | None
    bridge_profile: str
    link_barrier_layer: str | None
    has_math_stages: bool
    has_post_digest: bool
    direct_formal: bool = False
    single_turn_math_review: bool = False
    concept_mw_6x: bool = False
    group_by: str | None = None          # NEW: "chapter" for history; None for econ/math
    has_models: bool = True              # NEW: False for history; True for econ/math
    bundle_small_books: bool = False     # NEW: True for econ & history (LE4 tm/org/sk); False for math
```

| Field | `ECON_PROFILE` | `MATH_PROFILE` | `HISTORY_PROFILE` |
|---|---|---|---|
| `variant` | `"econ"` | `"math"` | `"history"` |
| `group_by` | `None` | `None` | `"chapter"` |
| `prepare_instructions` | `"dsh-digest-base.zh.md,dsh-model-fragments.zh.md"` | `"dsh-digest-base.zh.md,dsh-model-cards.zh.md"` | `"dsh-digest-base.zh.md,dsh-history-cards.zh.md"` |
| `use_model_map` | `True` *(opt-out `--no-model-map`)* | `False` | `False` |
| `skip_forms` | `()` | `("theory",)` | `()` |
| `compiler_docs` | `{}` | `{"BriefDoc": ..., "FillDoc": ..., "ReviewDoc": ...}` | `{}` |
| `architect_supplement` | `None` | `E:\zet\scripts\book-digest\model-architect-math.md` | `None` |
| `bridge_profile` | `"book"` | `"math"` | `"book"` |
| `link_barrier_layer` | `None` | `"theory"` | `None` |
| `has_models` | `True` | `True` | `False` |
| `has_math_stages` | `False` | `True` | `False` |
| `has_post_digest` | `True` | `False` | `False` |
| `bundle_small_books` | `True` | `False` | `True` |

### 4.2 Exact Changes in `_shared/zt_digest_swarm_core.py` (Line-by-Line Specification)

Every modification is strictly scoped to `_shared/zt_digest_swarm_core.py` (preserving 100% backward compatibility with `zt_econ_swarm.py` and `zt_math_swarm.py`):

1. **Profile-driven bundling eligibility (`core.py:647–671`, `5498`, `5591`, `5677`):**
   - `_layer_bundle_stage(layer, action, variant)` (accepting `profile: VariantProfile` or keeping `variant` signature and checking `profile.bundle_small_books`):
     - `action == "start"` and `layer == "digest"` and `variant in ("math", "history")` → `"step2-digest"`.
     - `action == "apply"` and `layer == "terms"` and `variant in ("econ", "history")` → `"step1-terms-merge"`.
   - `_validate_output_args`: keep `emits_bundles = False` only when `not profile.bundle_small_books` on `step5a-start`/`step5a-finish`/`step5a-notes-finish` (and `variant == "math"` on `models-architect-jobs`).
   - Replace the three `variant == "econ"` / `variant != "econ"` checks in `cmd_step5a_start:5498`, `_emit_skeleton_bundles:5591`, and `cmd_step5a_finish:5677` with `profile.bundle_small_books`.

2. **Preparation & Reuse Identity Guard (`core.py:926–1000`, `A12`):**
   - `_prepare_argv`: when `profile.group_by` is non-empty, append `["-GroupBy", profile.group_by]`. (Both `preflight --dry-run` and `prepare` call `_prepare_argv`, so dry-run and apply stay identical.)
   - `_prepared_identity_issue`:
     - Check `options.get("group_by") == profile.group_by` (treating `""` as `None`), refusing silent reuse of a heading-grouped staging folder for a chapter-grouped history run (or vice versa).
     - `zt-digest prepare` stores `base_version` and `variant_version` in `manifest.json → run_contract.contracts` and the corresponding ledger `preparation` record. `run-report.json` stores both versions under `identity.workflow`.
     - Check prepared blueprint compatibility against the active `zt-digest version -Workflows` contract (`major.minor` match and `prepared_patch <= tool_patch`, mirroring `ledger.rs:793–800` `patch_compatible` on both `base_version` and `variant_version`), refusing legacy `1.0.x`/`1.1.x` stagings at `prepare` instead of mid-run!
   - `_is_layer_excluded:2092`: add `if layer in ("models", "explain") and variant == "history": return True` alongside the existing `events`/`findings` guard.

3. **Step `2a` Adaptive History Digest Bundling + `then` Preservation (`core.py:1535–1550`, `2345–2349`, `2494–2516`, `H3`, `A5`, `A6`, `A7`):**
   - `pack_buckets:1540–1545`: sum file bytes across BOTH `j.get("files", [])` AND `[f for sub in (j.get("then") or []) for f in (sub.get("files") or [])]` so multi-section `then` jobs are never underweighted (`A5`).
   - `_build_layer_slices_manifest:2345–2349`: when `job.get("then")` is non-empty, preserve normalized `sl["then"]` (with cleaned file paths and prompts) in the slice entry so `--slices-out` never loses the continuation schedule (`A5`).
   - `_emit_layer_bundles:2499–2505`: when `stage == "step2-digest"`:
     - For `variant == "math"`: unchanged (`group_key_fn={"book": j["_book"], "chapter": j["_digest_chapter"]}`, `max_targets=25_000`, `solo_if_fn=lambda j: j["_source_chars"] is None`).
     - For `variant == "history"`:
       ```python
       _emit_stage_bundles(
           args, _digest_bundle_inputs(jobs), stage=stage,
           max_bundle=4, max_targets=25_000,
           group_key_fn=lambda j: {"book": j["_book"]},
           target_weight_fn=lambda j: j["_source_chars"] or 0,
           solo_if_fn=lambda j: bool(j.get("then")) or j["_source_chars"] is None or j["_source_chars"] > 25_000,
           fallback_jobs_out=fallback,
       )
       ```
     - **Verified behavior (replayed on saved books):** `Sijpesteijn` (`16 → 16` solo), `Hickey` (`19 → 19` solo), `Ugolini` (`13 → 13` solo), `Machiavelli` (`105 → 30` bundles, max `4` packets/bundle, `≤25,000` UTF-16 source chars). On sparse retries (`g002` + `g004`), remaining single-section groups pack in input order within the same book (`A7`/`R4`).
     - **Important contract (`A6`):** Bundle `turn_count` measures **packets per worker** (`1` for a solo multi-section chapter, `1..4` for bundled single-section chapters), NOT native `then` messages. A solo multi-section packet carries `turn_count == 1` with `len(packet["then"]) == N - 1` (Sijpesteijn `g015` has 15 messages: 1 initial and 14 continuations), and the worker MUST exhaust every `then` item in order before completion.

4. **Step `4b-2` History Term-Cards Kind Guard (`core.py:5361–5373`, `A10`):**
   - In `cmd_step4b_start`, before emitting `step4b_term_bundles.json`:
     - When `_profile(args).variant == "history"`, validate that every emitted job has `str(j.get("kind") or "").lower() == "concept"` (fail closed with exit `1` if any job has missing or non-`concept` `kind`!).
     - Emit history bundles with stage `step4b-term-cards`, `max_bundle=1`, and worker prefix `tc`. Each concept job keeps its native conversation of one initial message and up to three `then` continuations of up to 12 terms each.

5. **Step `6d` Verification Fixes (`core.py:6284–6489`, `A3`, `A12`):**
   - `_read_verify_metrics`: also read `coverage_uncovered = _metric_int(coverage.get("uncovered"))` and informational `coverage_counted_faults = _metric_int((coverage.get("faults") or {}).get("counted"))`.
   - `cmd_verify`:
     - Read `workflow = (rr.get("identity") or {}).get("workflow") or {}` and `base_ver = str(workflow.get("base_version") or "")` (fixing the bug where line 6461 looked up nonexistent `rr["contracts"]["base_version"]`, `A12`).
     - Require `row["coverage_uncovered"] == 0` alongside `row["coverage_pct"] == 100` (`A3`), while keeping `coverage_counted_faults` non-blocking telemetry (`R3`).
     - When `_profile(args).variant == "history"`, also assert:
       - `(rr.get("identity") or {}).get("variant") == "history"`,
       - `(rr.get("placeholders") or {}).get("status") == "verified"`,
       - `row["models"] == 0` and `row["parts"] == 0` (`A12`).

6. **Step `6.5` `tail-lists` Relink Guard & Post-Relink Check (`core.py:6915–6933`, `A13`):**
   - Require `zt_ok(rc_tl, j_tl)`, explicit `complete is True`, and an explicit `cards_refused == 0` from the initial `-PlanOnly` result before considering `cards_changed`. Missing fields fail this gate.
   - Only when that initial plan is clean AND `not _profile(args).has_math_stages and tl_changed is not None and tl_changed > 0`: run `_zt_term_relink_and_verify(...)`, AND immediately re-run `zt-check --tree <key> --format json` requiring `rc == 0 and ok is True and faults == []` so no post-relink tree defect can escape undetected!

7. **Parser Hygiene (`core.py:6976–7241`, `H4`):**
   - Register the `11` `models-*` subcommands (`models-start` .. `models-finish`) **only when `profile.has_models` is `True`**.
   - For `history`, register the positional `layer` argument with argparse `choices=("terms", "digest", "cards", "link")`. For `math` and `econ`, retain unconstrained positional parsing for backward compatibility. The existing `test_zt_math_swarm.py` contract expects exit `1` from `_validate_output_args` for invalid output arguments. A parser rejection would exit `2`.
   - Keep `--max-units` optional on `prepare` (`prepare.rs` ignores it under `-GroupBy chapter`, matching `book-steps.ps1:281–282`).

### 4.3 Thin Entrypoint (`zt_history_swarm.py`)

`C:\Users\chenx\.gemini\config\skills\zt-history-digest-swarm\scripts\zt_history_swarm.py` mirrors `zt_econ_swarm.py` (41 lines), with zero variant-only subcommands:

```python
"""History digest swarm CLI and compatibility exports."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "_shared"))

import zt_digest_swarm_core as _core

HISTORY_PROFILE = _core.HISTORY_PROFILE


def __getattr__(name: str) -> Any:
    return getattr(_core, name)


def __dir__() -> list[str]:
    return sorted(set(globals()) | set(dir(_core)))


def build_parser() -> argparse.ArgumentParser:
    return _core.build_core_parser(HISTORY_PROFILE, __file__, ())


def main() -> int:
    args = build_parser().parse_args()
    return int(args.fn(args))


__all__ = [name for name in __dir__() if not name.startswith("_")]


if __name__ == "__main__":
    sys.exit(main())
```

### 4.4 History Worker Brief Specifications (`references/worker-briefs.md`)

`/zt-history-digest-swarm` has **12 distinct worker roles, each with its own brief** (dropping all 5 econ model/event/finding briefs, the Neon `#model-map` brief, all 3 econ post-digest briefs, and all 5 math-only briefs):

| Worker Brief | Pool Prefix | Shared vs. History Delta |
|---|---|---|
| `#figure-explain` | `fig-*` | **Identical** to Econ/Math (`4 × 8` images/worker via `step0_fig_bundles.json`; `read_file` on images; `SELF-CHECK` to `faults: 0`). |
| `#terms-explore` | `te-*` | **Identical** to Econ/Math (`1×` `~30k` slice via `--slices-out`, Range-Reading Override, `terms-check --kind explore` via `zt_history_swarm.py`), with history-specific domain cue: extract historical institutions, offices, titles, social groups, legal/tax/administrative terms, and historiographical concepts — never bare dates, generic words, or foreign transliterations in `$...$` treated as formulas. |
| `#cited-list` | `cl-*` | **Identical** to Econ/Math (`1×` entry, ordered `then` parts, verify final printed line is literally `faults: 0`). |
| `#terms-merge` | `tm-*` | **Identical** to Econ `LE4` (fresh worker, `≤4` small works & `≤300` rows, `>150` solo, `terms-check --kind merge` via `zt_history_swarm.py`). |
| `#digest` | `di-*` | **History-specialized (`H3`, `A2`, `A6`):** Reads `zettelkasten/SKILL.md`, `asd-ste100-zh/SKILL.md`, and `shared-prefix.md` (which embeds `dsh-history-cards.zh.md`: **no Model/Event/Finding Cards**, distinguish primary sources / rival historians / author's judgment, preserve primary-source names/dates & period terms, file historiographical debates as Side successors). **Two packet shapes in `step2_digest_bundles.json`:** (a) **Solo multi-section chapter (`then` non-empty):** read `prompt.md`, write Part 1 calls into `draft.json`, then process EVERY item in `then` (`part-2.md`..`part-N.md`) strictly one part at a time in order, appending new calls to `draft.json` without compressing earlier parts, finalize the anchor edit, and run BOTH `SELF-CHECK:` commands from the final `part-N.md` (`group-finish -CheckOnly` and `coverage`, checking `C5`) until `faults: 0`; (b) **Bundled single-section chapters (`then` empty, up to `4×` `≤25k`):** process one group per turn and run both `SELF-CHECK:` commands per group. Never report `@coordinator [done]` before all `then` parts and both final checks pass `faults: 0`. |
| `#card-cycle` | `cb-*`, `cbf-*`, `ff-*` | **Identical** to Econ/Math, with explicit `A9` note: oversized chapter-bounded groups (`>40` Cards, up to `~94` Cards / `9` `then` parts) are normal in history — process **every** `then` part in order (never cap at `4` parts), run final-part `SELF-CHECK:` to `faults: 0`, and never emit Model/Event/Finding Card types. |
| `#step4b-link-cited` | `lc-*` | **Identical** to Econ/Math (`4×` Link entries verifying all `expected_outputs`; `1×` Cited Cards `4 × 12` `then` parts). |
| `#step4b-term-cards` | `tc-*` | **History-specialized (`A10`, `R5`):** `1×` `concept` job (`4 × 12` `then` parts). Explicitly instructs: `category` is **ALWAYS `concept`**; **IGNORE** the boilerplate math-promotion / `*-self.json` verdict text appended by `term-steps.ps1`; do **NOT** read `dsh-term-review-instructions.zh.md`; do **NOT** write any `*-self.json` verdict files; never treat transliterated foreign words or footnote marks (`$bakkā'ūn$`, `$^{e}$`) as mathematical formulas. |
| `#organize` & `#skeleton` | `org-*`, `sk-*` | **Same as Econ `VM4 + LE4` (`A11`):** `#organize` allows `notes` ONLY on Idea Cards or anchors inside `[[<CitationKey>]]` (no Event/Model references), waits for `warm_continue_eligible: true` (or retires if `cards-notes` triggers or `>80 KiB`). `#skeleton` runs native `skeleton -Step apply` dry-run (no `models`/`events` lines in history; focuses on `chapters` index-line R2 compliance and `argument` clarity). |
| `#figures` & `#bridge` | `fr-*`, `br-*` | **Identical** to Econ (`fr-*` `4 × ≤80` Cards copying `F1`/`F2` IDs; `br-*` read-only `-Profile book` `4 × ≤12` sources). |

### 4.5 Known Engine-Level Boundaries (Unchanged from Claude Code `zt-history-digest v1.2.1`)

- **Chapter endnotes (`F02` / `R2`):** As documented in [`docs/digest-group-boundary-proposal.md`](digest-group-boundary-proposal.md#L64), `prepare.rs` attaches endnotes using only the first unit's `chapter` and `ledger.rs` constructs writer prompts from `sections/sNN.md` (`0/11` real history books had group-level `notes`). This is an existing cross-variant `zt-digest` boundary, not a swarm migration regression, and remains tracked separately rather than expanding this migration into Rust.
- **Legacy pre-`1.2.1` stagings (`A12`):** Historical `D:\zt-digest\` runs (`1.0.26–1.1.10`) have incompatible minor versions and legacy `link-check` ledgers; use them as read-only test fixtures, never as resumable `1.2.1` runs.

---

## 5. Implementation File Map & Verification Plan (`H7`)

### 5.1 Planned File Map (No Files Modified Until Owner Approves Implementation)

| Layer | Target Files | Change Summary |
|---|---|---|
| **Shared Swarm Engine** | `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` | Add `HISTORY_PROFILE` + `group_by`, `has_models`, `bundle_small_books` fields; update `_layer_bundle_stage`, `_validate_output_args`, `_prepare_argv`, `_prepared_identity_issue` (`group_by` + blueprint compat `A12`), `pack_buckets` & `_build_layer_slices_manifest` (`then` `A5`), `_emit_layer_bundles` (`step2-digest` adaptive history rule `H3`), `_is_layer_excluded`, `cmd_step4b_start` (history `concept`-only guard `A10`), `cmd_step5a_*`/`_emit_skeleton_bundles` (`bundle_small_books`), `cmd_verify` (`identity.workflow.base_version`, `uncovered == 0`, history zero-model check `A3`/`A12`), `cmd_tail_lists` (`A13`), and `build_core_parser` (`has_models` + history-only `layer` choices). |
| **History Swarm Skill** | `C:\Users\chenx\.gemini\config\skills\zt-history-digest-swarm\` (`SKILL.md`, `scripts/zt_history_swarm.py`, `scripts/test_zt_history_swarm.py`, `references/job-map.md`, `references/worker-briefs.md`, `references/quality-and-recovery.md`) | Thin ~35-line CLI entrypoint, full coordinator runbook, 12 distinct history worker briefs, recovery playbook, and focused unit test suite. Per `link-skills`, Antigravity natively discovers real skill directories under `C:\Users\chenx\.gemini\config\skills\` without duplicate `skills.json` registration. |
| **Repo Job Maps & Docs** | `E:\zet\docs\agents\zt-history-digest-swarm-job-map.md`, `E:\zet\docs\agents\digest-job-map.md`, `E:\zet\AGENTS.md`, `E:\zet\docs\wiki\digest-workflows.md` | Add `/zt-history-digest-swarm` restart pointer and cross-links; verify `wiki.mjs check` = 0 stale blocks. |
| **Rust / PowerShell** | **None (`0` files)** | Zero-Rust, zero-PowerShell migration (`R1`, `R2`, `R5`). |

### 5.2 Verification Plan (`H7`)

1. **Zero-Regression on Existing Swarms:** Run full `test_zt_econ_swarm.py` and `test_zt_math_swarm.py` after updating `_shared/zt_digest_swarm_core.py` — require **100% pass** (proving zero regressions on `ECON_PROFILE` and `MATH_PROFILE`).
2. **Focused History & Shared-Fix Unit Suite (`test_zt_history_swarm.py`, `0 LLM`):**
   - `HISTORY_PROFILE` CLI & parser hygiene: `models-*` subcommands absent; `layer` rejects `events`/`findings`/`explain`; `preflight --dry-run` and `prepare` emit `-Variant history -GroupBy chapter -Instructions dsh-digest-base.zh.md,dsh-history-cards.zh.md -NoEventCandidates` without `-ModelMap`.
   - `_prepared_identity_issue`: rejects `group_by` mismatch and rejects legacy incompatible blueprint versions (`1.0.26` / `1.1.10` vs `1.2.1`) (`A12`).
   - Step `2a` bundler & `then` handling: multi-section `then != []` groups (e.g. Sijpesteijn’s 15-message fixture, with one initial message and 14 `then` continuations) stay `1×` solo (`turn_count == 1`, full `then` preserved); single-section short chapters (Machiavelli-shaped fixture) pack `≤4×` & `≤25,000` UTF-16 chars; `>25,000` stays `1×` solo; `pack_buckets` includes `then[*].files` bytes; `--slices-out` preserves `then` (`A5`, `A6`).
   - Step `4b-2` guard: `step4b-start` rejects non-`concept` or missing `kind` on `history` and keeps `concept` at `1×` (`A10`).
   - Step `5a/5b` `VM4 + LE4`: `step5a-start` emits `step5a_org_bundles.json` + `swarm-org-worker.json`; `step5a-finish` sets `warm_continue_eligible=True` for `≤80 KiB` books without notes, `False` for `>80 KiB` (Machiavelli `200,437`-byte fixture) and for books with `cards-notes` detour (`A11`).
   - Step `6d` `verify`: reads `identity.workflow.base_version` (not `contracts`), fails on `coverage.uncovered > 0` even when `pct == 100` (`A3`), keeps `c2 > 0` with `uncovered == 0` passing (`R3`), fails if `identity.variant != "history"`, `placeholders.status != "verified"`, `models > 0`, or `parts > 0` (`A12`).
   - Step `6.5` `tail-lists`: fails immediately if initial `-PlanOnly` has `complete == false` or `cards_refused > 0` even when `cards_changed > 0`, and verifies `zt-check --tree` runs **again** after a conditional relink write (`A13`).
3. **Isolated Copied-Box End-to-End Pilot (`D:\zt-test\...`, never `D:\zt`):**
   - Pin an isolated copied box (`zt-box.txt` + isolated Scholar Archive if testing `0b`) and run one short history book (or 2–3 chapter slice exercising BOTH multi-section `then` groups and `cards-notes`/`figures`/`bridge`) end-to-end from Step `0a` through Step `6.5`.
   - Assert `verify` exit `0` (`complete=true, settled=true, models=0, parts=0, uncovered=0, broken_links=0, layer_faults=0, residual=0, term_link_2nd_changed=0`) and `tail-lists` exit `0` (`zt-check --tree` clean, `term-link -PlanOnly` `0` changes).

---

## 6. Astra Adversarial Audit & Engineering Adjudication (`F01`–`F15` → `A1`–`A13` / `R1`–`R5`)

**Astra (`gpt-6.3-astra`, `reasoning_effort="high"`, standard tier; `ASTRA_SESSION=01a2731a-fdad-70e3-82b1-25b9b05b3ea1`)** independently audited `E:\zet` (`18549341`), `_shared/zt_digest_swarm_core.py`, `zt-history-digest.blueprint.json`, Rust/PowerShell sources, and saved artifacts from all 11 real `group_by="chapter"` history books, replaying the proposed Python packing and validation helpers read-only and returning **15 findings (`F01`–`F15`: 5 bugs, 4 inconsistencies, 6 gaps)**.

We verified every finding directly against the source files and live completed swarms (`rudin1976principles`, `stein2005real`, `mascolell1995microeconomic`, `hickey2012wine`, `machiavelli1883discourses`), and adjudicated each against [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) (*"Keep it simple... One structure, no fallback... Do not overbuild"*).

### 6.1 Adjudication Summary

- **Accepted (`A1`–`A13`):** **10 findings accepted in full + 3 split-accepted** — covering genuine Python coordinator bugs (`F04`, `F05`-`uncovered`, `F07`, `F14`, `F15`), missing stage gates (`F03`, `F10`, `F13`), and real history behavioral contracts (`F06`, `F08`, `F09`-doc, `F11`, `F12`-Python/brief). All are folded into `§§0–5` above.
- **Refuted (`R1`–`R5`):** **2 findings refuted in full (`F01`, `F02`) + 3 over-defensive / over-designed recommendations split-refuted (`F05`-`counted`, `F09`-code, `F12`-PS1)** — keeping the migration cleanly **zero-Rust and zero-PowerShell** and preventing a breaking false-positive `verify` regression on clean live books.

### 6.2 Finding-by-Finding Matrix (`F01`–`F15`)

| Astra ID | Astra Class | Astra Summary (Labeled as Astra's) | Our Code Verification | Ruling | Proposal Action / Rationale |
|---|---|---|---|---|---|
| **`F01`** | `BUG` | `group_start` (`ledger.rs:10435–10459`) does not record `part-2.md..part-N.md` SHA-256 hashes in `job["artifacts"]`; recommends Rust fix in `ledger.rs`. | Confirmed in `ledger.rs:10435–10459`. | **Refute (`R1`)** | Over-defending for a swarm migration. `part-N.md` are read-only prompts derived from hash-bound `sections/sNN.md`, workers write only `draft.json`, and `group-finish` validates source hashes + full `coverage`/`zt-check`. Do not break zero-Rust migration for hypothetical prompt-file tampering. |
| **`F02`** | `BUG` | Chapter endnotes use only first unit's `chapter` (`prepare.rs:1032`) and `ledger.rs` never delivers notes to writer prompts; recommends Rust fix in `prepare.rs` + `ledger.rs`. | Confirmed in `prepare.rs:1032–1056`, `ledger.rs:10408`. Already deferred in `digest-group-boundary-proposal.md:64,118`; `0/11` history books had group notes. | **Refute (`R2`)** | Out-of-scope cross-variant Rust feature work, not a swarm migration bug. Document as known engine boundary (§4.5) and keep zero-Rust scope. |
| **`F03`** | `GAP` | Step `2` sequence jumped from worker SELF-CHECKs to `layer cards start` without explicitly listing `check-bom --stage digest` → `layer digest finish` (`gate_complete == true`). | Confirmed (`core.py:2525–2535`). | **Accept (`A1`)** | Added mandatory `layer digest start → workers → check-bom --stage digest → layer digest finish (gate_complete=true) → layer cards start` chain (§3.2). |
| **`F04`** | `BUG` | `cmd_progress` reports `done: 1, pending: 0` after the initial message of a 15-message Digest job (with 14 `then` continuations) writes a partial `draft.json`. | Confirmed (`core.py:1403–1494`). | **Accept (`A2`)** | Treated `progress` strictly as output-presence telemetry for multipart digest jobs; barrier releases only on worker final `[done]` after all `then` parts + both final `SELF-CHECK`s (§3.2, §4.4). |
| **`F05`** | `BUG` | `coverage.rs:317` rounds `pct` to a whole integer and `-Step` exits `0`; Astra recommends requiring BOTH `uncovered == 0` AND `faults.counted == 0` in `verify`. | Confirmed rounding in `coverage.rs:317`, **AND** checked live swarms: `stein2005real` (`uncovered=0, c2=21`) and `mascolell1995microeconomic` (`uncovered=0, c2=124`). | **Split (`A3` + `R3`)** | **`A3`:** Require `coverage.uncovered == 0` alongside `pct == 100` in `verify`. **`R3`:** Refute `faults.counted == 0` as a hard blocker (would break clean live books with non-blocking multi-section/post-stage `C2` counts; keep `counted` as telemetry). |
| **`F06`** | `INCONSISTENCY` | `-GroupBy chapter` is chapter-bounded (still splits at `25k` chars and merges `<1k` units before grouping, e.g. Malleson group 3), not strictly 1:1 with chapters. | Confirmed (`prepare.rs:344–369, 420–451`). | **Accept (`A4`)** | Standardized terminology to *chapter-bounded digest group* and pinned `bool(job.get("then"))` as sole multipart indicator (§3.2, §4.2). |
| **`F07`** | `BUG` | Generic `--slices-out` drops `then`, and `pack_buckets` omits `then[*].files` bytes (`47,103` omitted bytes on Sijpesteijn `g015`). | Confirmed (`core.py:1540–1545, 2345–2349`). | **Accept (`A5`)** | Preserve `then` in digest slices, include `then[*].files` in `pack_buckets`, and make `step2_digest_bundles.json` the sole execution manifest (§4.2). |
| **`F08`** | `INCONSISTENCY` | Bundle `turn_count` counts bundle packets (`1` for a solo chapter with one initial message and 14 `then` continuations), not native `then` messages. | Confirmed (`core.py:1776–1919`); Astra replay verified `Sijpesteijn 16→16`, `Machiavelli 105→30`. | **Accept (`A6`)** | Explicitly separated bundle packet turns from intra-packet `then` continuation in §3.2, §4.2, and `#digest` brief (§4.4). |
| **`F09`** | `GAP` | Same-book packing preserves input order rather than checking numeric group adjacency on sparse retries (`g002` + `g004`). | Confirmed (`core.py:1856–1895`). | **Split (`A7` + `R4`)** | **`A7`:** Documented as *"up to 4 remaining single-section groups in input order within the same book"*. **`R4`:** Refuted adding numeric-gap splitting code (packing sparse small retries is a feature, not a bug). |
| **`F10`** | `GAP` | Step `0b` `explain-finish` exits `0` with `ok: true` even when `open > 0` or `refused > 0`; Step `1` must keep `terms-check --batch-check --kind explore` + `check-bom --stage terms` before `layer terms apply`. | Confirmed (`figure_explain.rs:338–348`, `core.py:3003–3137`). | **Accept (`A8`)** | Restored both explicit gates in §3.2 (`0b` `open == 0 && refused == 0`; `1a-1` batch explore check + BOM before `terms apply`). |
| **`F11`** | `INCONSISTENCY` | Step `4a`'s `40`-Card target is soft — Rust keeps oversized groups whole (`10/11` saved books >40 Cards, up to Hickey `94` Cards in `9` parts). | Confirmed (`card.rs:46–53, 664–681`, `hickey2012wine/cards/fix-13.md`). | **Accept (`A9`)** | Documented `40` as soft packing target keeping oversized whole chapter groups intact; worker brief mandates exhausting all `then` parts (§3.2, §4.4). |
| **`F12`** | `INCONSISTENCY` | `term-steps.ps1:210–221` injects `dsh-term-review-instructions.zh.md` + math promotion text + `verdicts` into every concept job; `core.py:5365` labels stage `step4b-term-cards-math`. | Confirmed (`term-steps.ps1:210–221`, `core.py:5361–5371`). | **Split (`A10` + `R5`)** | **`A10`:** Reject non-`concept` `kind` in `cmd_step4b_start` for `history`, and explicitly forbid math promotion / verdict files in the history `#step4b-term-cards` brief (§4.2, §4.4). **`R5`:** Refuted editing shared `term-steps.ps1` just to strip a harmless 1-sentence conditional note already overridden by `term_cards.rs:1261` and the worker brief. |
| **`F13`** | `GAP` | Conditional `5a` `cards-notes` cycle + `step5a-notes-finish` occurs in real history runs (Borrut `5` notes, Kennedy *Land* `1`, Sylla `1`) and postpones Skeleton planning. | Confirmed (`core.py:5639–5732`). | **Accept (`A11`)** | Restored full conditional `cards-notes` → `step5a-notes-finish --keys <affected>` → cold Skeleton reload branch in §3.2 and §4.4. |
| **`F14`** | `GAP` | `_prepared_identity_issue` misses blueprint patch compatibility (accepts `1.0.26–1.1.10` stagings rejected by `1.2.1`); `cmd_verify:6461` reads nonexistent `rr["contracts"]["base_version"]` instead of `rr["identity"]["workflow"]["base_version"]`. | Confirmed live in `run-report.json` (`rudin`, `stein`, `mwg`, `hickey`, `machiavelli` all store `identity.workflow.base_version`; no `contracts` key exists!). | **Accept (`A12`)** | Added blueprint compatibility + `group_by` check in `_prepared_identity_issue`, fixed `cmd_verify` to read `identity.workflow.base_version`, and added `identity.variant == "history"`, `placeholders.status == "verified"`, `models == 0`, `parts == 0` assertions (§4.2). |
| **`F15`** | `GAP` | Step `6.5` `cmd_tail_lists` inherits econ auto-relink (`has_math_stages=False`), checks `cards_changed > 0` before `complete`/`cards_refused`, and runs `zt-check --tree` only *before* relink. | Confirmed (`core.py:6906–6932`, `term_link.rs:346`). | **Accept (`A13`)** | Checked `zt_ok && complete && cards_refused == 0` BEFORE conditional relink, documented the inherited relink path explicitly, and required a post-relink `zt-check --tree` pass (§3.2, §4.2). |

### 6.3 Summary of Refuted Over-Design / Over-Defending (`R1`–`R5`)

1. **`R1` (against `F01` Rust `part-N.md` artifact hashing):** `part-2.md..part-N.md` are deterministic read-only prompt files generated from hash-bound `sections/sNN.md`. Workers write only `draft.json`, which `group-finish` validates against source hashes + full `coverage` + `zt-check`. Triggering a Rust schema change, `zt-digest` release bump, and binary rebuild for a theoretical post-planning prompt-file tamper is over-defensive and breaks zero-Rust migration simplicity.
2. **`R2` (against `F02` Rust chapter-endnote redesign):** Endnote delivery is already an explicitly deferred engine limitation across all variants (`digest-group-boundary-proposal.md:64,118`) and affects `0/11` real history books on disk. Bundling a cross-variant Rust `prepare.rs`/`ledger.rs` feature into the history swarm migration violates scope discipline (*"Do not overbuild"*).
3. **`R3` (against `F05` making `coverage.faults.counted == 0` a hard `verify` blocker):** While closing the rounding hole with `coverage.uncovered == 0` (`A3`) is genuinely valuable, live completed swarms (`stein2005real` `c2=21`, `mascolell1995microeconomic` `c2=124`, both `uncovered=0`) prove that post-stage/multi-section `C2` counts remain non-zero on clean books (matching `worker-briefs.md:239`). Blocking `verify` on `counted == 0` would cause false failures across clean books; keeping `counted` as telemetry preserves accuracy without over-gating.
4. **`R4` (against `F09` adding numeric-gap splitting in `step2-digest` packer):** On normal runs, groups enter in numeric order; on sparse retries (`g002` + `g004`), packing small remaining single-section groups into one worker (`1` group/turn, `≤25k` chars) saves retry workers without any quality downside. Clarifying the doc wording (`A7`) beats adding unnecessary gap-splitting code.
5. **`R5` (against `F12` modifying shared `term-steps.ps1` for history):** Rust `term_cards.rs:839,1261,2778` already forces every history term to `concept`, tells the worker `category 一律写 concept`, and refuses `math` drafts; Python `cmd_step4b_start` (`A10`) rejects non-`concept` jobs and our `#step4b-term-cards` brief explicitly prohibits math promotion and `*-self.json` verdict files. Adding variant-specific manifest parsing into shared PowerShell `term-steps.ps1` creates cross-workflow script churn for zero functional gain.

---

## 7. Open Decisions for Owner Sign-Off

| ID | Topic | Recommended Default | Owner Action |
|---|---|---|---|
| **`O1`** | **Approve Zero-Rust / Zero-PS1 Scope (`H1`, `R1`, `R2`, `R5`)** | Implement `/zt-history-digest-swarm` strictly in Python (`_shared/zt_digest_swarm_core.py` + `zt_history_swarm.py`), skill docs, and tests; leave `F01`/`F02` out of this migration. | Confirm approval to proceed with implementation |
| **`O2`** | **Approve Adaptive Step `2a` History Bundler (`H3`)** | Multi-section `then != []` and `>25k` groups run `1×` solo; single-section `then == []` short chapters pack up to `4×` same-book (`≤25,000` UTF-16 source chars, `1` group/turn). | Confirm or opt to keep all history `2a` strictly `1×` |
| **`O3`** | **Select Copied-Box Pilot Book (`H7`)** | Pick one short/medium history book (or 2–3 chapter slice exercising multi-section `then` groups, e.g. a 3-chapter slice of `malleson2019fayum` or a new queued history book) on an isolated `D:\zt-test\...` box before first live `D:\zt` run. | Name pilot book or delegate selection to implementation session |
