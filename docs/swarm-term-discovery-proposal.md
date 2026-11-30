# Proposal & Design: Fixed-Range Isolated Term Discovery and Dedicated Merge for `/zt-econ-digest-swarm`

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Agreed in principle — ready for Phase 1 implementation (`T1`–`T5`); Phase 2 Rust promotion deferred to next routine `zt-digest` release |
| **Date** | 2026-11-29 |
| **Repo baseline** | `E:\zet` (`0ddf3b71`), `zt-digest`, `zt-econ-digest 6.12.13`, `zt-econ-digest-swarm` (`zt_econ_swarm.py`) |
| **Empirical baseline** | All **27 live swarm books** across batches `21b743bc` (17 books, 2026-11-28) & `545cbca8` (10 books, 2026-11-25) vs. **6 Claude Code econ paper baselines** in `D:\zt-digest`, plus live swarm board & worker transcripts (`s1-3`, `s1-4`, `tm-1`) |
| **Adversarial review** | Astra (`gpt-6.2-astra`, high effort, standard tier; session `01a22a53-1668-7eb3-9436-6f5c4cfec584`) — all findings verified against source and adjudicated (`A1`–`A9` accepted, `R1`–`R4` refuted) in §5 |
| **Chinese edition** | [`docs/swarm-term-discovery-proposal.zh.md`](swarm-term-discovery-proposal.zh.md) (shared decision IDs `T1`–`T5`, adjudication IDs `A1`–`A9`/`R1`–`R4`, and section numbering `§0`–`§7`) |
| **Related docs** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md), [`docs/agents/digest-job-map.md`](agents/digest-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md), [`docs/post-digest-swarm-internalization-proposal.md`](post-digest-swarm-internalization-proposal.md) |

---

## 0. Executive Summary

**Core thesis:** Term discovery in `/zt-econ-digest-swarm` (Step 1) is structurally broken and under-discovers domain terminology by **2.63× across full batches** (and **3×–5× on longer multi-part papers**) relative to the Claude Code `zt-econ-digest` workflow.

The underlying Rust engine (`tools/zt-digest/src/terms.rs` + `ledger.rs`) **already** partitions every book into contiguous section ranges targeting ~30,000 UTF-16 characters (`explore-01..PP`) and aggregates all explorer proposals into a dedicated merge job (`merge.md`). Claude Code achieves deep, consistent coverage because it runs **one isolated DeepSeek conversation per emitted explorer range**, strictly separated from `cited`, followed by **one fresh Merge conversation per book**.

`/zt-econ-digest-swarm` broke that architecture at the swarm dispatch layer:

1. **Per-book + cross-stage bundling:** Coordinators packed all `explore-01..0K` parts of a book (or 2 whole books) **plus** `cited list` jobs into a single `s1-*` worker. Live transcripts show one worker loading all 4 `explore-*.md` files + `cited` instructions in a single turn and writing all 4 `explore-*.json` files in one response, and another writing 2 books' `terms` + 2 books' `cited` in a single turn.
2. **Collapsed Merge stage (`24/27` zero net row reduction):** Because one worker processed every part of a book in one context, it mentally pre-deduplicated and skimmed later parts, leaving zero cross-part overlap (`merged = 0` on 17/20 multi-part swarm books) and turning Merge into a rubber stamp. Coordinators also packed 2–3 books into each `tm-*` merge worker.
3. **Cue-only reading trap & broken Step 1 gates:** `explore-NN.md` contains only regex cues (often 0 bold words and 0–1 definition sentences in translated econ papers) while `dsh-terms-instructions.zh.md` still carries the pre-split instruction `"不要通读全书 / 少查原文"`. Meanwhile, `worker-briefs.md#step1` asks workers to run a `SELF-CHECK:` command that `zt-digest terms` does not emit, `layer-steps.ps1:730-747` masks `terms finish` failures behind `ok: true` while over-classifying transient errors as permanent `check_failed`, `check-bom --stage all --fix` can corrupt frozen `terms/out/*.json` hashes, and `cmd_cited` accepts `unit: "unclaimed"` on already-settled books.

### Locked Redesign Scope (`T1`–`T5`)

| ID | Design Pillar | Summary | Phase |
|---|---|---|---|
| **`T1`** | **Fixed-Range Isolated Explorers & Decoupled Cited** | Split `#step1` into **`#terms-explore`** (**1 emitted ~30k-char range = 1 isolated worker**, sequential waves of ≤`W`), **`#cited-list`** (1 `cited` job entry per worker, never mixed with `terms`), and **`#terms-merge`** (**1 book = 1 fresh-context worker**). | Phase 1 |
| **`T2`** | **Grounded Range Reading Inside Emitted Slices** | Keep `terms.rs` / `ledger.rs` slicing unchanged (`plan_data_hash` intact). Add explicit Swarm Range-Reading Override in `#terms-explore` to read all assigned `sections/sXX..sYY.md` (paging oversized appendix sections) under tightened specialized-concept & safe-`avoid` criteria. | Phase 1 |
| **`T3`** | **Dedicated Fresh-Context Merge & Repair Boundary** | Uniform 1-book `#terms-merge` for every book (including 1-part papers). Codify strict pre-merge vs. post-merge repair rules so frozen explorer SHA-256 hashes are never mutated. | Phase 1 |
| **`T4`** | **Consumer-Aligned Validators, BOM Freeze Protection & Accurate Gates** | Add read-only `zt_econ_swarm.py terms-check --kind explore\|merge`; protect frozen `terms/out/*.json` from `check-bom --fix`; fix `layer-steps.ps1:730-747` (`terms` finish fault handling & post-fail gate read), `cmd_layer` (`gate_complete`), and `cmd_cited` (`settled`/`unclaimed` + `cited precheck` exit-0 trap). | Phase 1 *(Phase 2 optional: Rust promotion + `terms.rs:440` `\|` fix)* |
| **`T5`** | **Deterministic Wave Manifests, Docs Sync & 2-Arm Pilot** | Add `--slices-out` wave/slice manifests in `zt_econ_swarm.py`; update `SKILL.md`, `worker-briefs.md`, and both job maps; run a 2-arm paired pilot on 2 papers in a fresh copied box. | Phase 1 |

---

## 1. Problem Statement & Empirical Evidence

### 1.1 Full-Batch Quantitative Comparison: Claude Code vs. `/zt-econ-digest-swarm`

Measured directly from each book's `terms/completion.json` and summed decoded UTF-16 lengths of `sections/s*.md` across all **27 books** in the two saved swarm batches (`21b743bc` and `545cbca8`) versus **6 recent Claude Code econ paper baselines** in `D:\zt-digest`:

| Cohort | Books | Final Terms | Section UTF-16 Units | Final Terms / 1,000 Units |
|---|---:|---:|---:|---:|
| **Six Claude Code econ baselines** (`liu2026managing`, `haeckl2026dont`, `goldsmithpinkham2020bartik-empirical-vi`, `dell2010persistent`, `acemoglu2001colonial`, `brandimarti2026reorganizing`) | 6 | 608 | 394,376 | **1.542** |
| **Swarm batch `21b743bc`** (all 17 books, 2026-11-28) | 17 | 387 | 764,379 | **0.506** |
| **Swarm batch `545cbca8`** (all 10 books, 2026-11-25) | 10 | 390 | 558,610 | **0.698** |
| **Both swarm batches combined** | 27 | 777 | 1,322,989 | **0.587** (**2.63× lower**) |

Selected per-paper breakdown (with separate attribution for IOF10 batch books `levine2017smart` and `chatterjee2012spinoffs`, which were not in `21b743bc` or `545cbca8`):

| Paper | Engine / Batch | UTF-16 Chars | Explore Parts | Per-Part Rows (`explore-01..K`) | Explore Total | Final Terms | Terms / 1k | Net Row Reduction |
|---|---|---:|---:|---|---:|---:|---:|---:|
| `liu2026managing` | Claude Code | 144,683 | 6 | — | 196 | **158** | 1.09 | 38 |
| `haeckl2026dont` | Claude Code | 72,560 | 4 | `51, 35, 51, 19` | 156 | **135** | 1.86 | 21 |
| `goldsmithpinkham2020bartik-empirical-vi` | Claude Code | 59,101 | 3 | `59, 64, 15` | 138 | **105** | 1.78 | 33 |
| `acemoglu2001colonial` | Claude Code | 34,837 | 2 | `48, 30` | 78 | **75** | 2.15 | 3 |
| `brandimarti2026reorganizing` | Claude Code | 29,580 | 1 | `60` | 60 | **59** | 1.99 | 1 |
| `akcigit2010growth` | Swarm `21b743bc` | 142,420 | 4 | `13, 9, 8, 4` *(28.4k, 24.5k, 28.6k, 60.8k)* | 34 | **34** | **0.24** | **0** |
| `bell2019inventor` | Swarm `21b743bc` | 90,736 | 4 | `14, 9, 4, 1` *(25.6k, 10.6k, 49.1k, 5.4k)* | 28 | **28** | **0.31** | **0** |
| `gompers2005entrepreneurial` | Swarm `21b743bc` | 57,424 | 3 | `18, 6, 3` *(26.2k, 29.9k, 1.4k)* | 27 | **27** | **0.47** | **0** |
| `fallick2006jobhopping` | Swarm `21b743bc` | 25,340 | 1 | `13` | 13 | **13** | **0.51** | **0** |
| `evans1989estimated` | Swarm `21b743bc` | 21,554 | 1 | `8` | 8 | **8** | **0.37** | **0** |
| `levine2017smart` | Swarm (IOF10) | 66,212 | 3 | — | 27 | **26** | **0.39** | 1 |
| `chatterjee2012spinoffs` | Swarm (IOF10) | 61,770 | 3 | — | 21 | **21** | **0.34** | **0** |

> **Methodological precision:** Density per 1,000 chars compares different papers and executor models rather than gold-standard recall, and per-part raw counts depend on slice size (e.g., `gompers2005entrepreneurial` part 3 is only 1,367 chars, whereas part 2 dropped from `18` to `6` across a *larger* 29,858-char slice). What is structurally decisive is that **24/27 swarm books (including 17/20 multi-part books)** had **zero net row reduction** in Merge, directly explained by the dispatch transcripts below.

### 1.2 Live Swarm Transcript Proof of Dispatch Collapse

From `21b743bc/.system_generated/swarm/board.jsonl` and worker transcripts:

1. **Book-level + cross-stage packing (`board.jsonl:11`):**
   - `@s1-2`: `bell2019inventor (4 terms + 1 cited)`
   - `@s1-3`: `akcigit2010growth (4 terms + 2 cited)`
   - `@s1-4`: `chesbrough2002role, evans1989estimated (2 terms + 2 cited)`
   - `@tm-1..6` (`board.jsonl:24`): 2–3 books packed into every merge worker (e.g., `@tm-1` merged `aghion1990creative`, `bell2019inventor`, `akcigit2010growth`).
2. **All assigned parts collapsed into a single turn:**
   - `s1-3` (`f788a0c4`, `akcigit2010growth`, 142k chars) called `read_file` on `instructions.md`, `dsh-cited-read-instructions.zh.md`, and **all four `explore-01..04.md` in one turn**, then wrote **all four `explore-01..04.json` simultaneously in one turn** while already opening `part-r01-1.md`.
   - `s1-4` (`27f1fdff`) loaded two books' `explore-01.md` and two books' `part-r01-1.md` together and wrote all four JSON files in one turn.
3. **Direct violation of *Invariant Executor Task Range* (`SKILL.md:31-40`):**
   - Per-worker scope scaled linearly with book length (`4×` on `akcigit2010growth`; would be `22×` on `atkinson2015lectures` and `33×` on `kennedy2025land`) and mixed unrelated stages (`terms` + `cited`) and unrelated books.

---

## 2. Reference Architecture: How Claude Code (`zt-econ-digest`) Processes Term Discovery

Audited directly from `tools/zt-digest/src/terms.rs`, `tools/zt-digest/src/ledger.rs:16117-16915`, `scripts/book-digest/layer-steps.ps1`, `scripts/book-digest/workflow/modules/zt-book-terms.js`, and `scripts/book-digest/workflow/modules/zt-digest-lib.js`:

1. **Stage isolation:** `zt-book-terms` (v9) and `zt-cited-cards` (v9) are separate DAG modules; `terms` jobs never share a DeepSeek conversation with `cited`.
2. **Deterministic range slicing (`terms.rs:357-409`, `ledger.rs:16205-16313`):**
   - `layer-steps.ps1 -Layer terms -Step start` claims `terms/book@1` and invokes `zt-digest terms -Step plan -Staging <out> -Token <token>`.
   - `terms::split_parts` packs whole `sections/s*.md` files in reading order with `-ExploreChars 30000` (a soft packing target; a single section larger than 30,000 UTF-16 chars stays intact as one part).
   - `ledger::terms_job_parts` (`ledger.rs:16125`) emits one job (`terms-explore-NN`) for every part with `candidate_count > 0`, writing frozen `terms/claim-<token>/explore-NN.md` containing book headings, exact section range, part-local cues (`glossed`, top-80 frequent n-grams with `min_count = 4`, `bold`, `defs` up to `MaxCandidates = 160`), and the binding JSON envelope targeting `terms/out/explore-NN.json`.
3. **Strict 1-emitted-part = 1-isolated-conversation (`zt-book-terms.js:34`, `zt-digest-lib.js:551`):**
   - Haiku managers receive up to 8 jobs per chunk file, but call `deepseek_run` **separately for each job entry**. Explorer `k` never sees sibling parts or other books, giving every ~30k-char slice a full single-turn reasoning budget.
4. **Deterministic aggregation + dedicated fresh Merge (`ledger.rs:16324-16447`):**
   - `layer-steps.ps1 -Layer terms -Step apply` runs `zt-digest terms -Step merge -Staging <out> -Token <token>`.
   - `terms_merge` validates every emitted explorer file (exists, ≤16 MiB, valid UTF-8 JSON with duplicate-key rejection via `canon::parse_json`, exact binding `unit`/`token`/`input_hash`/`part`), freezes every explorer's raw byte SHA-256 into `terms/claim-<token>/merge.json`, groups all rows by case-folded `term` via `terms::merge_text` into `merge.md`, and emits **1 dedicated `terms-merge` job** run in a fresh DeepSeek conversation writing `terms/out/terms.json`.
5. **Deterministic Apply & Gate (`ledger.rs:16548-16848`):**
   - `layer-steps.ps1 -Layer terms -Step finish` runs `zt-digest terms -Step apply -Staging <out> -Token <token> -Apply`.
   - `terms_apply` re-verifies frozen explorer hashes, enforces exact merge envelope (`disposition: "terms"`, non-empty `terms`, 6 allowed top-level keys) and `claimed_table` rules (4 exact row keys, non-empty `term`/`meaning`/`section`, table-safe chars, unique case-folded `term`, no `avoid` naming another selected term, frozen positive `MaxTerms`), previews the identified archive call with `zt-check`, writes `<staging>/terms.md` and the `术语表` Term Card (`<key>/1|a`), verifies the persisted card, and marks `terms/book@1` `done`.

---

## 3. Architecture & Detailed Engineering Design (`T1`–`T5`)

### 3.1 Before vs. After Architecture

```mermaid
flowchart LR
    subgraph BEFORE["Current /zt-econ-digest-swarm Step 1 (Broken)"]
        B0["layer terms start + cited list"] --> B1["s1-k worker: 1-2 whole books\nALL explore-01..0K + ALL cited jobs\nin ONE context -> 1-turn dump"]
        B1 --> B2["layer terms apply\n(24/27 books: 0 net merge reduction)"]
        B2 --> B3["tm-m worker: 2-3 books\nin ONE context -> rubber stamp"]
        B3 --> B4["layer terms finish\n(stale gate, ok:true on fail)"]
    end

    subgraph AFTER["Redesigned Step 1 (T1-T5)"]
        A0["layer terms start --slices-out"] --> A1["Wave 1..W: #terms-explore (te-*)\nSTRICTLY 1 emitted ~30k range / worker\nreads assigned sections/sXX..sYY.md"]
        A0c["cited list (separate)"] --> A1c["#cited-list (cl-*)\nSTRICTLY 1 cited job entry / worker\nchecks printed faults: 0 line"]
        A1 --> A2["terms-check --kind explore\n(pre-merge repair on same token)"]
        A2 --> A3["layer terms apply --slices-out\n(freezes explorer SHA-256 hashes)"]
        A3 --> A4["Wave 1..M: #terms-merge (tm-*)\nSTRICTLY 1 book / fresh worker\ndeduplicate + avoid + earliest section"]
        A4 --> A5["terms-check --kind merge\n(pre-finish repair: terms.json only)"]
        A5 --> A6["layer terms finish (fixed)\nasserts ok==true AND gate_complete==true"]
        A1c --> A6c["cited list-finish\n(skips settled; requires unit==done)"]
    end
```

### 3.2 `T1` — Strict Role Separation & Wave Dispatch Rules

Replace `#step1` with three dedicated worker roles:

| Sub-stage | Worker Brief & Names | Fixed Per-Worker Scope (Invariant) | Strictly Forbidden | Concurrency & Wave Rule |
|---|---|---|---|---|
| **Step 1a-1: Terms Explore** | `#terms-explore` (`te-1..N`) | **Exactly 1 emitted explorer job** (`terms-explore-NN`, ~30k-char packing target, 1 book) | ≥2 parts of same book; ≥2 books; mixing with `cited` or `terms-merge` | Sequential waves of ≤`W` workers (default `W = 12`); retire every worker before launching next wave |
| **Step 1a-2: Cited List Read** | `#cited-list` (`cl-1..M`) | **Exactly 1 `cited` job entry** (main file + all ordered `then` parts, up to 4 × 60 lines) | Mixing with `terms`; ≥2 books in 1 worker | Runs in its own worker pool (parallel with `te-*` or sequential wave) |
| **Step 1b: Terms Merge** | `#terms-merge` (`tm-1..K`) | **Exactly 1 book's `terms-merge` job** (fresh context) | Reusing any `te-*` worker; ≥2 books in 1 merge worker | Sequential waves of ≤`W` workers if batch has >`W` books |

**Sizing examples under Invariant Executor Task Range (`W = 12`):**
- 1 short paper (1 emitted part): 1 `te-1` → 1 `tm-1`.
- `akcigit2010growth` (142k chars, 4 emitted parts): 4 parallel `te-1..4` (1 slice each) → 1 `tm-1`.
- 17-paper batch (32 emitted parts): 3 short waves (`12 + 12 + 8` `te-*` workers, ~4–6 min total) → 2 waves (`12 + 5` `tm-*` workers).
- 600k-char monograph (`atkinson2015lectures`, 22 emitted parts): 2 waves (`12 + 10` `te-*` workers) → 1 `tm-1`.

### 3.3 `T2` — Grounded Range Reading Inside Each Emitted Slice

- **Emitted-part scope (zero Rust contract churn):** Phase 1 dispatches every **emitted** explorer job from `zt-digest terms -Step plan` (`ledger::terms_job_parts`). `terms.rs`'s `split_parts` (`ExploreChars = 30000`, intact section files) and `dsh-terms-instructions.zh.md` stay untouched so `plan_data_hash`, `prompt_contract == 2`, and Claude Code remain 100% unaffected.
- **Explicit Swarm Range-Reading Override:** Because `dsh-terms-instructions.zh.md:7,19,21` carries the pre-split whole-book heuristic (`"不要通读全书 / 少查原文"`), `#terms-explore` explicitly overrides only that reading heuristic while keeping every selection, `avoid`, `meaning`, `section`, and binding rule intact:
  1. Treat `ExploreChars = 30000` as a **packing target**, not a hard cap (whole sections stay intact, e.g., `akcigit2010growth/s30.md` = 60,846 UTF-16 chars, `bell2019inventor/s15.md` = 49,141). The slice manifest gives the worker the exact `sections` list and `char_count`.
  2. Read every assigned `sections/sXX.md..sYY.md` completely; whenever a large appendix section exceeds `read_file`'s 800-line / 46 KB window, page through with `StartLine`/`EndLine` so prose, definitions, and table notes are never truncated (skimming pure numeric data rows).
  3. **Tightened selection criterion:** Select **specialized concepts with dedicated meaning in the work** (model names, core mechanisms, author-defined terms, key defined variables/estimators/econometric designs, institutional/sample constructs). Do **not** dump generic everyday words or bare variable labels lacking specialized meaning. Populate `avoid` **only** for true same-concept aliases/alternate translations (never a distinct concept, never a substring of `term`, never another selected `term`; leave `avoid: []` when unsure to prevent downstream R6 false positives).

### 3.4 `T3` — Dedicated Fresh-Context Merge & Pre-/Post-Merge Repair Boundary

- **Uniform structure ("One structure, no fallback"):** Every book — including 1-part papers — flows through `layer terms apply` → 1 fresh `#terms-merge` worker → `layer terms finish`. On 1-part papers, Merge acts as an independent normalization & `avoid`-safety QA pass and unconditionally satisfies `ledger.rs:16573`.
- **Large monograph monitoring bound:** 1 book = 1 merge worker already handles 785–915 final terms in Claude Code (`kennedy2025land`, `scheiner2022baghdad`). Do **not** build speculative hierarchical tree-merge in Phase 1; treat ~800–1,000 candidate rows as an operational monitoring hypothesis (log prompt bytes, runtime, and output completeness).
- **Strict Repair Boundary (Preventing Frozen-Hash Failures):**

| Phase | Mutable Outputs | Repair Procedure on Missing / Invalid File | Forbidden Action |
|---|---|---|---|
| **Pre-merge** (before `layer terms apply` succeeds for book `K`) | `terms/out/explore-NN.json` | 1. Ensure failed worker is `kill`ed.<br>2. Spawn replacement `#terms-explore` for **only** the missing/invalid part under the **same token**.<br>3. Re-run `terms-check --kind explore` → re-run `layer terms apply --keys K`. (`terms_merge` does **not** fault the unit on failure.) | **NEVER** re-run `layer terms start` for one missing explorer — `start` reclaims claims and increments `token`, invalidating all sibling explorer bindings. |
| **Post-merge** (after `layer terms apply` succeeds and writes `merge.json`) | `terms/out/terms.json` **ONLY** | 1. Ensure failed merge worker is `kill`ed.<br>2. Spawn replacement `#terms-merge` for book `K` (reusing the same frozen `merge.md`).<br>3. Re-run `terms-check --kind merge` → re-run `layer terms finish --keys K`. | **NEVER** edit, re-write, or strip BOM on any `explore-NN.json` after `merge.json` exists — `terms_apply` re-checks their frozen SHA-256 hashes (`ledger.rs:16579`). |

### 3.5 `T4` — Engine, Validator & Gate Specifications

#### 3.5.1 `zt_econ_swarm.py terms-check` (Two Consumer-Aligned Read-Only Validators)

CLI signature:
```powershell
& $PY $ENG terms-check --kind explore --staging "<Staging>" --file "<explore-NN.json>" --part <N>
& $PY $ENG terms-check --kind merge   --staging "<Staging>" --file "<terms.json>"
```

- **Common read-only contract:**
  - Never mutates any file, never touches `ledger.sqlite3`, never acquires or renews leases/heartbeats.
  - Resolves the active `terms/claim-<token>/job.json` (reading `layer-steps/terms/units.json` token first, falling back to latest `terms/claim-*/job.json`), normalizes Windows `\\?\` extended-length prefixes via canonical path comparison (`os.path.realpath` / strip `\\?\` for comparison while preserving original locators).
  - Enforces: file exists, byte size ≤ `16 * 1024 * 1024` (16 MiB), valid UTF-8, **no leading UTF-8 BOM (`EF BB BF`)**, valid JSON with **duplicate-key rejection** (`object_pairs_hook` checking repeated keys per object, matching `canon::parse_json` at `canon.rs:267`).
  - Prints one diagnostic line per fault and a final line `faults: <N>`; exits `0` iff `N == 0`, else `1`.

- **`--kind explore` rules (aligned with `ledger.rs:16360` `terms_merge` + `dsh-terms-instructions.zh.md`):**
  1. Canonical `--file` matches `job["explore"]` entry for `--part N`.
  2. Top-level exact keys: `{"schema_version", "unit", "token", "input_hash", "part", "terms"}`; exact binding: `schema_version == 1`, `unit == "terms/book@1"`, `token == job["token"]`, `input_hash == job["input_hash"]`, `part == N`.
  3. `terms` is a JSON array (**empty `[]` is permitted** for a single slice; **`max_terms` is NOT applied** so proposals are never capped before Merge).
  4. Every row in `terms` is a JSON object with exact keys `{"term", "avoid", "meaning", "section"}`:
     - `term`, `meaning`, `section` are non-empty trimmed strings; no `` ` ``, `\n`, `\r`, `\t`; `term` contains no `|`.
     - `avoid` is a list of strings; each non-empty entry contains no `|`, `` ` ``, `、`, `\n`, `\r`, `\t`, does not equal `term` (case-insensitive), is not a substring of `term`, and does not name another `term` in the same part (case-insensitive).
     - No duplicate `term` (case-insensitive) within the part.
     - `meaning` has ≤30 non-whitespace Chinese/text chars (warning/fault aligned with prompt rule) and no semicolons (`；`/`;`).

- **`--kind merge` rules (aligned with `ledger.rs:16584` `terms_apply` + `terms.rs:548` `claimed_table`):**
  1. Canonical `--file` matches `job["answer"]` (`<Staging>/terms/out/terms.json`).
  2. Top-level exact keys: `{"schema_version", "unit", "token", "input_hash", "disposition", "terms"}`; exact binding: `schema_version == 1`, `unit == "terms/book@1"`, `token == job["token"]`, `input_hash == job["input_hash"]`, `disposition == "terms"`.
  3. `terms` is a **non-empty** JSON array (`len >= 1`). If frozen `job["inputs"]["parameters"]["max_terms"] > 0`, `len(terms) <= max_terms`.
  4. Same strict row-schema, forbidden-char, case-folded `term` uniqueness, `avoid`-collision (`avoid` cannot name another selected `term` or substring of its own `term`), and `meaning` (≤30 chars, no semicolons) checks as above.

- **Batch pre-apply convenience:** Add `--batch-check --manifest <batch.json> --kind explore|merge` (or invoke inside coordinator pre-step) so the coordinator verifies 100% of explorer outputs (plus non-empty union per book) before `layer terms apply`, and 100% of `terms.json` before `layer terms finish`.

#### 3.5.2 `zt_econ_swarm.py` `--slices-out` Wave/Slice Manifest Schema

When running:
```powershell
& $PY $ENG layer --manifest '<SCRATCH>/batch.json' terms start --jobs-out '<SCRATCH>/step1_terms_explore.json' --slices-out '<SCRATCH>/step1_terms_explore_slices.json' --max-concurrent 12
& $PY $ENG layer --manifest '<SCRATCH>/batch.json' terms apply --jobs-out '<SCRATCH>/step1_terms_merge.json' --slices-out '<SCRATCH>/step1_terms_merge_slices.json' --max-concurrent 12
```
- Existing flat `--jobs-out` is **preserved unchanged** for `progress` and backward compatibility.
- `--slices-out` writes a structured JSON manifest derived read-only from `terms/claim-<token>/job.json` (and `merge.json` for `apply`) **without modifying any frozen ledger artifact**:

```json
{
  "stage": "terms-explore",
  "max_concurrent": 12,
  "total_slices": 32,
  "waves": [
    {
      "wave": 1,
      "slices": [
        {
          "worker": "te-1",
          "book": "akcigit2010growth",
          "staging": "D:/zt-digest/akcigit2010growth",
          "id": "terms-explore-01",
          "unit": "terms/book@1",
          "token": 1,
          "part": 1,
          "emitted_parts": 4,
          "physical_parts": 4,
          "sections": ["s01.md", "s02.md", "...", "s13.md"],
          "char_count": 28438,
          "files": [".../instructions.md", ".../explore-01.md"],
          "output": ".../terms/out/explore-01.json",
          "check_cmd": "C:/Users/chenx/AppData/Local/Python/bin/python3.exe C:/Users/chenx/.gemini/config/skills/zt-econ-digest-swarm/scripts/zt_econ_swarm.py terms-check --kind explore --staging \"D:/zt-digest/akcigit2010growth\" --file \"D:/zt-digest/akcigit2010growth/terms/out/explore-01.json\" --part 1"
        }
      ]
    }
  ]
}
```

- **Integrity check in `cmd_layer`:** If `j.get("jobs", 0) > 0`, fail closed if `j["file"]` is missing or `len(jlist) != int(j["jobs"])` (closing the silent missing-file bug).

#### 3.5.3 `cmd_check_bom` Freeze Protection (`zt_econ_swarm.py:963-1001`)

- Add `"terms": ["terms/out/*.json"]` to `patterns` and CLI `--stage` choices (`digest|models|organize|bridge|terms|all`).
- Before stripping BOM in place (`--fix`), treat any file matching `terms/out/*.json` as **immutable (report-only)** whenever `terms/claim-*/merge.json` or `terms/completion.json` exists in that book's staging folder (exact analog of the existing `plan.json` / `context.md` freeze guard at line 985). This closes the latent `--stage all --fix` hash-corruption hazard.

#### 3.5.4 `scripts/book-digest/layer-steps.ps1:730-747` (`terms` Finish Fix)

Current defects at `layer-steps.ps1:730-747`:
1. `$gate = Gate` is read **before** `Fail-Unit` (stale gate).
2. `Fail-Unit $u $cause 'check_failed'` hardcodes `'check_failed'`, forcing transient `read_view_changed` / edit-lock / transport faults into permanent `failed` instead of retryable (`ledger.rs:20165`).
3. Replies `ok = $true` even when `terms -Step apply` failed.
4. Does not reconcile via `Unit-States` if `terms -Step apply` returned unreadable output after committing.

Exact replacement logic for `if ($Layer -eq 'terms')`:
```powershell
if ($Layer -eq 'terms') {
    $u = $units[0]
    $a = Run @('terms', '-Step', 'apply', '-Staging', $Out, '-Token', "$($u.token)", '-Apply')
    $aLock = Batch-LockRefusal $a
    if ($aLock) {
        $gate = Gate
        Fail-PlanningStop 'apply' $aLock @{ mid = $mid; gate = $gate; refusal = $aLock.refusal }
        break
    }
    if ($a.json -and ($a.json.ok -eq $true -or $a.json.state -eq 'done')) {
        $results += @{ unit = $u.id; status = 'done'; terms = [int]$a.json.terms; card = "$($a.json.card)" }
        $gate = Gate
        Reply (@{ ok = $true; layer = 'terms' } + (Results-Line $results) + @{ terms = [int]$a.json.terms; with_avoid = [int]$a.json.with_avoid; card = "$($a.json.card)" } + (Gate-Fields $gate)) @{ results = $results; mid = $mid; report = $a.json; gate = $gate }
    }
    # Reconcile ambiguous/unreadable reply against ledger before faulting (prevents post-commit double-fault).
    if (-not $a.json) {
        $said = @(Unit-States $u.id) | Select-Object -First 1
        if ($said -and ($said.state -eq 'done' -or $said.state -eq 'noop')) {
            $results += @{ unit = $u.id; status = 'done'; from = 'ledger' }
            $gate = Gate
            Reply (@{ ok = $true; layer = 'terms' } + (Results-Line $results) + (Gate-Fields $gate)) @{ results = $results; mid = $mid; report = $a.json; gate = $gate }
        }
    }
    $cause = if ($a.json -and $a.json.error) { "$($a.json.error)" } else { Tail $a.tail }
    # Omit hardcoded 'check_failed' so the ledger classifies transient read_view_changed / lock / transport vs. content faults.
    $status = Fail-Unit $u $cause
    $results += @{ unit = $u.id; status = $status; cause = (Tail $cause) }
    $gate = Gate
    Fail 'terms apply' $cause @{ results = $results; mid = $mid; report = $a.json; gate = $gate } (Results-Line $results)
}
```
- **Compatibility with Claude Code (`zt-digest-lib.js:655`):** `layerRun` already branches on `!finished.ok` and logs `finished.error`; returning `Fail 'terms apply' $cause` surfaces the real failure reason immediately instead of hiding it behind `ok: true`.
- **`zt_econ_swarm.py cmd_layer`:** On `action == "finish"` for `terms` (and other enabled layers), require `j.get("ok") is True and j.get("gate_complete") is True` (treating `units == 0` with `gate_complete == False` carefully so excluded/disabled layers are not falsely failed).

#### 3.5.5 `zt_econ_swarm.py cmd_cited` False-Success Fix (`zt_econ_swarm.py:1105-1133`)

- During `cited list`, persist per-book `settled: bool(j.get("settled"))` into `<SCRATCH>/step1_cited_state.json` (or beside `--jobs-out`).
- During `cited list-finish`, skip books already marked `settled == True`, and for every finished book require `j.get("ok") is True and j.get("unit") == "done"` — explicitly failing if `unit == "unclaimed"`.

---

## 4. Worker Brief Templates (Drop-In Replacements for `references/worker-briefs.md`)

### 4.1 `#terms-explore` (Step 1a-1 — 1 Emitted ~30k-Char Range Per Worker)

```text
You are a ZT Econ Digest Step 1a-1 Terms Explorer running on Gemini 4 Hydrogen (High).
You own EXACTLY ONE fixed literature range from ONE book (listed in your slice below).
Do NOT touch any other part, any other book, or any `cited` job.

EXACT PROCEDURE:
1. Read `C:\Users\chenx\.claude\skills\asd-ste100-zh\SKILL.md`, the book's `instructions.md`, and your assigned `explore-NN.md` ONCE.
2. SWARM RANGE-READING OVERRIDE:
   - Your slice covers ONLY the assigned section files (`sections/sXX.md`..`sYY.md`, exact `char_count` listed in your slice).
   - Ignore the whole-book "不要通读全书 / 少查原文" shortcut in `instructions.md`. Read EVERY section file in your assigned range completely using `read_file` (if a long appendix section exceeds the reader window, page through with `StartLine`/`EndLine`; skim pure numeric table rows while reading all prose, definitions, and table notes).
   - Keep EVERY selection, `avoid`, `meaning`, `section`, and JSON binding rule in `instructions.md` intact:
     * Extract specialized concepts with dedicated meaning in the work (model names, core mechanisms, author-defined terms, key defined variables/estimators/econometric designs, institutional/sample constructs). Do NOT extract generic everyday words or bare variable labels without specialized meaning.
     * Put a word in `avoid` ONLY if it is a true alias or alternate translation of the EXACT SAME concept (never a distinct concept, never a substring of `term`, never another selected `term`; leave `avoid: []` when unsure).
     * Keep `meaning` concise (<= 30 Chinese chars, ASD-STE100-zh, no semicolons) and record the earliest defining/introducing `section` in your slice.
     * Extract independently for your range — do not guess what other slices will propose and do not artificially cap the count.
3. Write UTF-8 JSON (NO BOM via `write_file`) to the exact `output` path in your slice, preserving every binding field (`schema_version`, `unit`, `token`, `input_hash`, `part`).
4. Run the exact `check_cmd` (`zt_econ_swarm.py terms-check --kind explore ...`) until the final line prints `faults: 0` (exit 0), up to 3 fix attempts.
5. Do NOT run `apply` or `finish`.
6. Post `@coordinator [done] <book> part=<P>/<E>: terms=<T>, faults=0`.
```

### 4.2 `#cited-list` (Step 1a-2 — 1 Cited Job Entry Per Worker, Decoupled from Terms)

```text
You are a ZT Econ Digest Step 1a-2 Cited List Reader running on Gemini 4 Hydrogen (High).
You own EXACTLY ONE `cited` job entry (and its ordered `then` parts) from ONE book.
Do NOT touch any `terms` job or any other book.

EXACT PROCEDURE:
1. Read `C:\Users\chenx\.claude\skills\asd-ste100-zh\SKILL.md` and `dsh-cited-read-instructions.zh.md` ONCE.
2. Process your main part file and EVERY item in its `then` array ONE PART AT A TIME, IN ORDER:
   a. Read the part `.md` file completely.
   b. Write UTF-8 JSON (NO BOM via `write_file`) to the exact output path named in that part file.
   c. Run that part's exact `SELF-CHECK:` (`zt-digest cited -Step precheck ...`). CRITICAL: `cited precheck` exits 0 even when faults exist — you MUST verify the final printed line is literally `faults: 0` (up to 3 fix attempts).
3. Do NOT run `list-finish`.
4. Post `@coordinator [done] cited-list <book> <job_id>: parts=<P>, all faults=0`.
```

### 4.3 `#terms-merge` (Step 1b — 1 Book Per Fresh-Context Worker)

```text
You are a FRESH-CONTEXT ZT Econ Digest Step 1b Terms Merger running on Gemini 4 Hydrogen (High).
You own EXACTLY ONE book's `terms-merge` job (listed in your slice below).
Do NOT touch any other book and NEVER edit any `terms/out/explore-*.json` file (their SHA-256 hashes are frozen).

EXACT PROCEDURE:
1. Read `C:\Users\chenx\.claude\skills\asd-ste100-zh\SKILL.md`, `merge-instructions.md`, and `merge.md` completely.
2. Merge all explorer rows into one clean book term table:
   - Collapse exact duplicates and same-concept synonyms into one canonical `term` (using the book's defining/most common translation), placing rejected same-concept aliases in `avoid`.
   - Keep genuinely distinct concepts separate (never put a distinct concept into `avoid`). Verify no `avoid` word names another selected `term` or is a substring of its own `term`.
   - Use targeted `Select-String` in `sections/` ONLY when genuinely uncertain whether two candidates are the same concept or which spelling the book defines.
   - Pick the earliest defining `section` across proposals; write concise `meaning` (<= 30 Chinese chars, ASD-STE100-zh, no semicolons).
   - Remove ordinary everyday words or accidental non-terms, but NEVER drop genuine domain terms just to make the table shorter.
3. Write UTF-8 JSON (NO BOM via `write_file`) to `<Staging>\terms\out\terms.json`, preserving all binding fields (`schema_version`, `unit`, `token`, `input_hash`, `disposition: "terms"`).
4. Run the exact `check_cmd` (`zt_econ_swarm.py terms-check --kind merge ...`) until the final line prints `faults: 0` (exit 0), up to 3 fix attempts.
5. Do NOT run `layer-steps.ps1 -Step finish`.
6. Post `@coordinator [done] terms-merge <book>: terms=<T>, with_avoid=<A>, merged=<M>, faults=0`.
```

---

## 5. Independent Review by Astra (`gpt-6.2-astra`, High) & Engineering Adjudication

Astra independently audited `E:\zet` (`0ddf3b71`), `zt_econ_swarm.py`, `SKILL.md`, `worker-briefs.md`, both live batch manifests, and saved `terms/` artifacts (`ASTRA_SESSION=01a22a53-1668-7eb3-9436-6f5c4cfec584`). Every claim was verified against the codebase before adjudicating below.

### 5.1 Accepted Findings (`A1`–`A9`)

| ID | Astra Finding | Code Verification | Incorporated Into Design |
|---|---|---|---|
| **A1** | Full 27-book pooled gap is **2.63×** (`0.587` vs. `1.542 / 1k`), `24/27` (`17/20` multi-part) zero net row reduction; `levine2017smart` & `chatterjee2012spinoffs` were not in `21b743bc`/`545cbca8`; Gompers part 3 was 1,367 chars. | Verified against batch manifests & `completion.json`. | §1.1 corrected with exact full-batch metrics and attribution. |
| **A2** | `terms_job_parts` drops parts with `candidate_count == 0` (`ledger.rs:16125`), so Phase 1 covers *emitted* parts unless ledger contracts change. | Verified at `ledger.rs:16133`. | `T1`/`T2` explicitly scoped to every **emitted** part; `emitted_parts` vs. `physical_parts` recorded in slice manifest. |
| **A3** | Explorer (`terms_merge`) and Merge (`terms_apply`) enforce **different** schemas (`[]` allowed & uncapped on explorer; strict envelope, `disposition: "terms"`, non-empty, `claimed_table` + `max_terms` on merge). | Verified at `ledger.rs:16360, 16584`, `terms.rs:548`. | Split `terms-check` into distinct `--kind explore` and `--kind merge` validators (§3.5.1). |
| **A4** | `canon::parse_json` strips one leading BOM and rejects duplicate keys (`canon.rs:259`), while `json_artifact` hashes raw bytes — so `check-bom --stage all --fix` can break frozen `terms/out/*.json` hashes. | Verified at `canon.rs:259`, `zt_econ_swarm.py:985`. | `check-bom --stage terms` is report-only; `--fix` protects frozen `terms/out/*.json` once `merge.json` or `completion.json` exists (§3.5.3). |
| **A5** | `dsh-terms-instructions.zh.md:7,19,21` conflicts with full-range reading, and adding `char_count` to `claimed_parts` breaks `plan_data_hash` (`ledger.rs:16119`). | Verified at `ledger.rs:16119`, `dsh-terms-instructions.zh.md:19`. | Added explicit Swarm Range-Reading Override in `#terms-explore` (§4.1); `char_count`/`sections` computed only in Python `--slices-out` (§3.5.2). |
| **A6** | `layer-steps.ps1:730-747` hardcodes `'check_failed'` (turning transient faults permanent), reads stale `$gate`, and returns `ok: true`; `cmd_layer` ignores `gate_complete`. | Verified at `layer-steps.ps1:730-747`. | Exact `layer-steps.ps1` fix + `Unit-States` reconciliation + scoped `cmd_layer` `gate_complete` check (§3.5.4). |
| **A7** | Pre-merge repair can rewrite `explore-NN.json` under the same token, while post-merge freezes explorer SHA-256 hashes. | Verified at `ledger.rs:16369, 16579`. | Codified pre-merge vs. post-merge repair boundary table (§3.4). |
| **A8** | `zt-digest cited -Step precheck` exits `0` even with `faults: N > 0` (`cited.rs:788`); `cited list -SkipDone` + `list-finish` can return `unit: "unclaimed"` accepted by `cmd_cited`. | Verified at `cited.rs:788`, `zt_econ_swarm.py:1105`. | Fixed `cmd_cited` (§3.5.5) and `#cited-list` brief (§4.2). |
| **A9** | Tighten extraction criteria to prevent noisy variables / false R6 `avoid` aliases; note `terms.rs:440` replaces `|` with space in `merge_text` vs. `｜` in `terms.rs:542`. | Verified at `terms.rs:440, 542`. | Tightened `T2` & `#terms-explore` (§3.3, §4.1); queued `terms.rs:440` 1-line fix for Phase 2 (§7). |

### 5.2 Refuted Over-Defensive / Over-Designed Suggestions (`R1`–`R4`)

Grounded in [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) (*"Keep it simple... Do not overbuild... One structure, no fallback"*):

| ID | Astra Recommendation | Engineering Refutation |
|---|---|---|
| **R1** | **Overhaul zero-cue enumeration & completion invariants** (`ledger.rs:16125, 9217`) so zero-cue physical parts also spawn explorers and have a new all-empty completion contract. | `scan_candidates` extracts top-80 frequent 2–7 char Chinese n-grams with `min_count >= 4` (`terms.rs:396`). Across all **27 swarm books**, **6 Claude baselines**, and **22–33 part monographs** (`atkinson2015lectures`, `kennedy2025land`), **0** substantive prose parts hit `candidate_count == 0` (counts ranged 82–343/book). Skipping a degenerate zero-cue stub is a feature, not a bug. Rewriting Rust completion invariants for an unencountered edge case is pure over-defense. |
| **R2** | **Gate Phase 1 on two Rust shared validators + non-heartbeat ledger check path + Claude Code `zt-digest-lib.js:559` allowlist & blueprint version bump.** | **0/27** live swarm books failed `terms_merge` or `terms_apply` due to validator drift — the live failure was **2.63×–4.6× under-discovery from worker bundling**. Coupling a swarm dispatch fix to a Rust binary rebuild + Claude Code manager allowlist + blueprint version bump (`zt-digest version -Workflows`) adds heavy cross-workflow blast radius for a secondary guard. Consumer-aligned `zt_econ_swarm.py terms-check --kind explore\|merge` provides immediate protection with zero Claude Code risk; Rust unification belongs in Phase 2. |
| **R3** | **Require a 3-arm blind-scored experiment (re-running old bundling) and block on repairing the unrelated stale `ledger-terms.tests.ps1` fixture + 6 new ledger test suites.** | 27 live swarm books already prove bundled dispatch collapses discovery and yields `24/27` zero net merge reduction; re-running the broken arm wastes tokens to re-confirm a proven bug. A lean **2-arm paired pilot** (Arm A: isolation-only vs. Arm B: isolation + full-range override on 2 fresh copied-box papers + 20-term / 10-alias spot audit) answers the only open question directly. Phase 1 tests belong in `test_zt_econ_swarm.py` and `layer-steps.tests.ps1`; `ledger-terms.tests.ps1` belongs with Phase 2 if/when `ledger.rs` changes. |
| **R4** | **Add extra concurrency / lease / `merge["prompt"]` recheck plumbing** for 7,200 s queues and late-worker overwrites. | A wave of 12 1-slice `#terms-explore` workers finishes in ~1–2 minutes (a 17-paper, 32-part batch finishes in ~4–6 minutes — <5% of the 7,200 s lease). Existing swarm discipline (`swarm(action="kill")` before respawning any replacement) already prevents concurrent writes to the same `explore-NN.json`. Documenting the pre-merge vs. post-merge repair boundary (§3.4) is sufficient. |

---

## 6. Phase 1 Implementation Plan, Test Matrix & Paired Pilot

### 6.1 File-by-File Change List (Phase 1)

| File | Concrete Changes |
|---|---|
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py` | 1. Add `cmd_terms_check` (`terms-check --kind explore\|merge` + `--batch-check`, duplicate-key JSON check, canonical `\\?\` path match, 16 MiB cap, `faults: N`).<br>2. Extend `cmd_layer` with `--slices-out` & `--max-concurrent` (default 12), missing/mismatched `jobs.json` fail-closed check, and `gate_complete == True` check on enabled `terms finish`.<br>3. Extend `cmd_check_bom` with report-only `--stage terms` and frozen `terms/out/*.json` protection under `--fix` (`--stage all --fix`).<br>4. Fix `cmd_cited` to track `settled: true`, skip `list-finish` on settled books, and require `unit == "done"`. |
| `E:\zet\scripts\book-digest\layer-steps.ps1` | Fix `terms` finish branch (lines 730–747): `Unit-States` reconciliation on unreadable output, omit hardcoded `'check_failed'` in `Fail-Unit`, read `$gate = Gate` *after* `Fail-Unit`, fail with `ok: false` + `error` on failure. |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\SKILL.md` | Update Step 1 procedure to use `--slices-out`, separate `te-*` / `cl-*` / `tm-*` waves, `terms-check` gates, and the pre-/post-merge repair boundary. |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\worker-briefs.md` | Replace `#step1` with `#terms-explore`, `#cited-list`, and `#terms-merge` (§4.1–§4.3). |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\job-map.md` & `E:\zet\docs\agents\zt-econ-digest-swarm-job-map.md` | Update Step 1 rows (`1a-1`, `1a-2`, `1b`) in lockstep to reflect fixed 1-slice `#terms-explore`, decoupled `#cited-list`, 1-book `#terms-merge`, and `terms-check` gates. |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\test_zt_econ_swarm.py` & `E:\zet\scripts\book-digest\tests\layer-steps.tests.ps1` | Unit tests covering all new guards & failure modes (§6.2). |

### 6.2 Unit Test Matrix (Phase 1)

1. **`terms-check --kind explore`:** valid non-empty draft (`faults: 0`); valid empty `terms: []` (`faults: 0`); ignores positive `max_terms`; rejects BOM, duplicate JSON keys, wrong `part`/`token`/`input_hash`, canonical path mismatch (with/without `\\?\`), forbidden chars (`|`, `` ` ``, `;`), `avoid` naming sibling `term` or substring of `term`, >16 MiB file.
2. **`terms-check --kind merge`:** valid draft (`faults: 0`); rejects empty `terms: []`, wrong `disposition`, extra top-level key, exceeding positive frozen `max_terms`, cross-row `avoid` collision, duplicate case-folded `term`.
3. **`cmd_layer` `--slices-out` & gates:** verifies 1-job-per-slice wave grouping (`32 jobs` at `W=12` → `12 + 12 + 8` waves), `emitted_parts` vs. `physical_parts`, accurate `sections` & `char_count`, fails on missing/mismatched `jobs.json`, fails `terms finish` when `gate_complete == False`.
4. **`cmd_check_bom` freeze guard:** `--stage terms` reports BOM without stripping; `--stage all --fix` refuses to strip BOM on `terms/out/*.json` when `terms/claim-1/merge.json` or `terms/completion.json` exists.
5. **`cmd_cited`:** skips `list-finish` on `settled: true` books; fails on `unit: "unclaimed"`.
6. **`layer-steps.tests.ps1`:** verifies `terms` finish failure returns `ok: false`, records post-fail gate, and does not hardcode `'check_failed'` for transient errors.

### 6.3 Paired 2-Arm Pilot Protocol (Fresh Copied Box, Live `D:\zt` Untouched)

- **Papers:** `akcigit2010growth` (142,420 chars, 4 parts; old swarm = 34 terms / 0 merged) and `fallick2006jobhopping` (25,340 chars, 1 part; old swarm = 13 terms).
- **Isolation:** Fresh `zt-digest prepare` in a copied test box (no existing Terms Card → avoids `legacy_adoption_required` and path-binding drift).
- **Two arms (same model `gemini-4-hydrogen-high`, same partition):**
  - **Arm A (Isolation only):** 1-slice `#terms-explore` + 1-book `#terms-merge` using cue-first instructions.
  - **Arm B (Isolation + Full-Range Override):** 1-slice `#terms-explore` with `T2` range-reading override + 1-book `#terms-merge`.
- **Scoring:** Final term count, terms / 1k chars, net merge reduction (`ExploreRows - FinalTerms`), wall-clock runtime, plus manual spot-audit of 20 sampled terms, 10 sampled `avoid` aliases, and `section` locators against source. Lock Arm B if recall improves cleanly without precision or R6-alias regression; otherwise lock Arm A.

---

## 7. Phase 2 Roadmap (Deferred — Next Routine `zt-digest` Release)

Tracked cleanly outside Phase 1 so the swarm fix ships immediately with zero Claude Code blueprint churn:

1. Extract shared `validate_explore_answer` and `validate_merge_answer` in `tools/zt-digest/src/terms.rs` and expose read-only non-heartbeat `zt-digest terms -Step check -Staging <out> -Token <n> [-Part <p>|-Merge]`, retiring the duplicate Python check logic in `zt_econ_swarm.py`.
2. Fix `tools/zt-digest/src/terms.rs:440` (`merge_text`) to replace `|` with full-width `｜` (matching `terms.rs:542`) so absolute-value bars like `|a_n|` survive into `merge.md`.
3. If Claude Code also adopts `SELF-CHECK:` in `explore-NN.md` / `merge.md`, add `zt-digest terms -Step check` to the Haiku manager allowlist in `scripts/book-digest/workflow/modules/zt-digest-lib.js:559` in the same coordinated release.
4. Repair the pre-existing stale fixture in `scripts/book-digest/tests/ledger-terms.tests.ps1`.
