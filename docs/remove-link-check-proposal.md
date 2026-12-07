# Proposal: Remove the `link-check` Whole-Book Card Cycle from ZT Digest Workflows

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Implemented (`zt-digest 0.67.0`, `zt-digest-base 5.13.1`, `zt-econ-digest 6.13.1`, `zt-history-digest 1.2.1`, `zt-math-digest 5.15.1`, `/zt-econ-digest-swarm`) — proposal and implementation audited by Astra (`gpt-6.2-astra`, high effort, 2026-11-28) |
| **Date** | 2026-11-28 |
| **Repo baseline** | `zt-check 0.24.0`, `zt-digest 0.66.0`, `zt-digest-base 5.12.12`, `zt-econ-digest 6.12.13`, `zt-history-digest 1.1.13`, `zt-math-digest 5.14.3`, `/zt-econ-digest-swarm` |
| **Empirical baseline** | 78 completed `cards-link` directories (**68 distinct book keys**; `25,651` picked / `23,586` reviewed Cards), receipt-joined per-pair audit across the **24 most recent swarm-digested economics books** (`1,489` Idea & Anchor Cards, `633` `4b` link receipts), and math sample (`thompson1914calculus`, `500` Cards) |
| **Chinese edition** | [`docs/remove-link-check-proposal.zh.md`](remove-link-check-proposal.zh.md) (shared decision IDs `L1`–`L5` and section numbering `§0`–`§6`) |
| **Related docs** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md), [`docs/agents/digest-job-map.md`](agents/digest-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md), [`docs/wiki/digest-workflows.md`](wiki/digest-workflows.md) |

---

## 0. Executive Summary

**Core thesis:** The `link-check` stage (`Step 4c` in `/zt-econ-digest-swarm`; `zt-link-check` in `zt-digest-base`) is both **redundant** and **actively destructive**, and should be **removed** across the digest pipeline (`L1`).

1. **Order clarification:** `link-check` does **not** run before cross-group linking (`4b-1a`). What runs *before* `4b-1a (link)` is `4a (cards-book)` (whole-book fidelity/coverage/orphan review) and deterministic `prepare-link` (**0 LLM**, required to compute each group's semantic link gaps). `4c (link-check)` runs **after** `4b` (`link`, `cited-cards`, `term-cards`) and **before** `5a (organize)` / `5d (bridge, term-link)`.
2. **Duplicate whole-book cycle with near-zero legitimate yield:** Because `link-check` invokes `zt-digest card -Step plan` with `-Staging` and no `-Cards` filter (`tools/zt-digest/src/card.rs:1895-2047`), it re-reviews every eligible Idea & Anchor Card in the book (`CARDS_PER_JOB = 40`, `CARDS_PER_PART = 12`). Across the **24 most recent econ swarm books (`1,489` Cards)**, removing `4c` eliminates **56 of 120 recorded `4a + 4c` jobs (`46.7%`)**, while `4c` entered with **`0` hard deterministic faults**, added **`0` coverage fills (`adds`)**, and linked only **`6` residual orphans** (`0.4%`, compared to `541` already linked in `4a`).
3. **Actively destroys `4b`'s cross-group semantic links (receipt-joined proof):** `4b (link)` requires workers to append kinded cross-group links (`依赖`/`承接`/`例示`/`对照`/`对应`/`印证`/`反驳 [[target]]：...`). Immediately afterward, `4c (link-check)` feeds those same Cards to `dsh-card-instructions.zh.md` line 50, which orders workers to downgrade any cross-card link claim not supported by that Card's own source lines to neutral unkinded `另见 [[...]]`. Joining the 24 recent runs' `link-completion-g*.json` receipts to `cards-link` before/after snapshots by `(book, source, target)` proves: **of `633` kinded source–target pairs written by `4b` (all `633` kinded entering `4c`), `593` (`93.7%`) retained the target but lost their link kind during `4c` (`580` literally became `另见 [[same target]]`) — leaving only `40` (`6.3%`) kinded after `4c` and `27` (`4.3%`) kinded at final audit.**
4. **Original rule rationale is obsolete and the real write gate already exists:** `zt-link-check.js` justified the stage because *"the link pass can add R2, R4, and I2 faults."* Since issue `#184` (`tools/zt-check/src/policy.rs:1318-1334`), `R2`, `R3`, `R4`, `R5`, `R7`, `I1`, `I6`, `I7` are **`Off`** on Literature notes and `I2`, `I4`, `L1`, `L2`, `L3` are **`Advise`**. Meanwhile, the `zt` MCP server's `owned_paragraph` handler (`src/batch.rs:583`, `src/gate.rs:747-785`) **already runs a before/after ratcheted `gate::check_proposed`** during both `link-finish -CheckOnly` (`preview_identified`) and live apply (`invoke_identified`), refusing newly introduced blocking faults (`R18` repeated prose, `R19` repeated title, `R22` open/bare formula, `T10` Term formula) without falsely refusing clean edits on already-faulty Cards.

### Decision Summary (`L1`–`L5`)

| ID | Decision | Scope | Recommendation |
|---|---|---|---|
| **`L1`** | Remove `link-check` stage & module (`zt-link-check.js`, `step4c-*`) | All digest variants (`econ`, `history`, `math`) + `/zt-econ-digest-swarm` | **Remove globally** (per `workflow-principles.md`: *"One structure, no fallback"*). Keep `prepare-link` (0 LLM) and `4a (cards-book)`. |
| **`L2`** | Rely on the server's existing ratcheted write gate (`owned_paragraph`) — do NOT add a duplicate baseline-less offline check | `src/batch.rs`, `src/gate.rs`, `tools/zt-digest/src/ledger.rs` | Keep `LINK_RULES = "L1,L2"` in `link_self_check`; verify via tests that `owned_paragraph`'s existing before/after `gate::check_proposed` refuses newly introduced `R18`/`R19`/`R22` blockers in enforcing mode while permitting clean edits on Cards with pre-existing faults (and respecting advisory mode). |
| **`L3`** | Rewire ledger dependencies & move `organize-survey` | `ledger.rs`, `finalize.rs`, `pilot.rs`, `zt-digest-base.blueprint.json`, `zt-finalize.js`, `zt_econ_swarm.py` | Add `"link"` to `TERM_LINK_WRITERS` (`success` deps, matching all other Card writers) and to `publication_sources` of `"theory"` and `"organize"` ONLY (leave `"audit"`, `"skeleton"`, `"figures"`, `"bridge"`, `"hubs"` unchanged so pending `link` units never deadlock `finalize -Step plan`); attach `link/gNNN@1` (`settled`) directly to `theory/book@1` (math when enabled) or `organize/book@1` (otherwise); move `organize-survey` into `step5a-start` (verifying all three 4b gates first). |
| **`L4`** | Contract version bump + read-only `ledger status` compatibility for legacy runs | Blueprints (`5.13.0` / `6.13.0` / `1.2.0` / `5.15.0`) + `zt-digest 0.67.0` | Minor bump cleanly separates new runs via `Prepared::read_mode`'s `patch_compatible` gate. Preserve read-only `ledger status` compatibility on historical `<= 5.12.x` stagings by gating `"link-check"` in `target(contract)` on `base_version < 5.13`. Finish any in-flight `5.12.x` run before deploying `0.67.0` + new runners. |
| **`L5`** | Handling of `4a (cards-book)` link-stripping (`dsh-card-instructions.zh.md` line 50) | `4a (cards-book)` only (runs *before* `4b`) | **Default `L5-A` (recommended):** keep `4a` strict unchanged. This guarantees **Card-level** cross-group link coverage (any Idea Card left with no qualifying cross-group kinded link is picked up by `prepare-link` and re-linked by `4b` after reading the target Card), while acknowledging it does not restore every individual downgraded edge if another qualifying link remains. |

---

## 1. Current Architecture & Empirical Audit

### 1.1 Exact Step 4 Ordering in the Job Map

In `docs/agents/zt-econ-digest-swarm-job-map.md` (§3, Step 4) and `zt-digest-base.blueprint.json`:

```text
Step 4a: cards-book         (LLM, whole book, 40 cards/job, 12/part)
   │     Checks faithfulness, 21 rules, C1–C3 coverage, bulk orphans
   ▼
Step 4b-1a (prep): prepare-link  (0 LLM, deterministic Rust)
   │     Computes per-group gap set (no_semantic_link, orphan, anchor_position_missing)
   │     + TF-IDF candidate targets from Literature trees
   ▼
Step 4b-1a: link + link-finish   (LLM on gaps only: ≤3 groups or ≤30 gaps/job + 0-LLM gate)
   │     Appends receipt-bound owned_paragraph (kinded cross-group link / anchor position)
   │     Server gate checks ratcheted new blockers; link_verify checks kinded cross-group/anchor
   │     (Runs alongside 4b-1b cited-cards and 4b-2 term-cards)
   ▼
Step 4c: link-check         (LLM, whole book again, 40 cards/job, 12/part)  ◄── TARGET FOR REMOVAL
   │     Re-runs full zt-digest card cycle over all eligible Idea & Anchor Cards
   │     + publishes link-check/book@1 + runs organize-survey
   ▼
Step 5a: organize → 5b: skeleton → 5c: figures → 5d-1: bridge → 5d-2: term-link
```

Two implementation facts matter here:
- **`prepare-link` is NOT `link-check`.** `prepare-link` (`tools/zt-digest/src/prepare.rs:1174-1350`, `link_gap.rs`) is a 0-LLM deterministic scanner that runs *before* `link` workers so only Cards with genuine cross-group gaps receive jobs. It stays.
- **`link-check` is NOT a link-only check.** In `tools/zt-digest/src/card.rs:1895-2047`, `group_plan` activates whenever `-Staging` contains `manifest.json` and neither `-Cards` nor `-Notes` is passed (bounded only by `-MaxCards` / extension scope when set). Because `step4c-start` (`zt_econ_swarm.py:2340`) and `zt-link-check.js` call `zt-digest card -Step plan` with `-Staging` and no `-Cards` filter, `4c` re-reads and re-judges every eligible Idea & Anchor Card in the book — accounting for **56 of the 120 recorded `4a + 4c` jobs (`46.7%`)** across the 24 recent swarm books.

### 1.2 Quantitative Evidence from Production Runs (`D:\zt-digest\`)

Direct read-only aggregation and receipt-pair join across `D:\zt-digest\*` (`cards-book/state.json`, `link-completion-g*.json`, `cards-link/state.json`, `cards-link/before` & `after`, and final `audit` snapshots):

#### A. Last 24 Swarm-Digested Economics Books (`1,489` Idea & Anchor Cards)

| Metric | Step 4a (`cards-book`) | Step 4b-1a (`link`) | Step 4c (`link-check`) |
|---|---:|---:|---:|
| Recorded jobs (4a vs 4c) | 64 jobs | — | **56 jobs** (`46.7%` of `4a + 4c`) |
| Cards / gaps processed | 1,489 Cards | 644 gaps (`633` receipt pairs written) | **1,489 Cards** (all eligible Cards re-reviewed) |
| Incoming hard deterministic faults (`audit-faults.txt`) | 1 | 0 (`owned_paragraph` gate + `link-finish`) | **0** |
| Coverage fills (`adds`) | 0 | — | **0** |
| Orphan links added (`orphan_links`) | **541** | — | **6** (`0.4%`) |
| `fix` verdicts | 201 | — | 46 |
| `unfaithful` verdicts | 198 | — | **1,154** (`598` on Cards `4b` changed) |
| — observed kinded→plain Card transitions (`unfaithful` Cards) | 142 | — | **1,135** *(includes mixed fidelity+link edits)* |
| **Receipt-joined `4b` kinded pairs (`633` entering `4c`)** | — | **633 kinded (100%)** | **Only `40` kinded after `4c` (`6.3%`); `593` (`93.7%`) lost kind (`580` → literal `另见 [[target]]`); `27` (`4.3%`) kinded at final audit** |

*(Note: Because some `unfaithful` verdicts correct both a prose detail and a link in the same rewrite — e.g. `babina2024entrepreneurial/1` — subtracting `1,135` from `1,154` does not isolate non-link fidelity edits. The decisive metric is the exact receipt-pair join: `593` of `633` newly built `4b` cross-group kinded pairs were stripped of their kind by `4c`.)*

#### B. Historical Denominator (`78` Directories / `68` Distinct Book Keys) & Math Reference

- **Historical aggregate (`78` `cards-link/report.json` directories representing `68` distinct book keys, including copied staging folders):** `25,651` `picked` / `23,586` reviewed `cards` (`4a` recorded `1,876` jobs / `3,214` parts across `cards/` and `cards-book/`; `4c` recorded `1,187` jobs / `2,325` parts). Raw pre-`4c` hard fault lines totaled `251` (`199` `R6`, `51` `I3` including one November `5.12.5` run `goldsmithpinkham2020bartik-empirical-vi`, `1` `I2`), and **`0`** across the 24 recent swarm books.
- **Math variant (`thompson1914calculus`, `500` Cards):** `4a` ran `16` jobs / `51` parts; `4b` wrote `366` links; `4c` (scoped to `L1,L2`) then ran `16` jobs / `49` parts across all `500` Cards with **`0` incoming hard faults, `0` adds, and `0` orphan links added** (leaving `101` advisory orphans unchanged).

### 1.3 Root Cause of the Link-Destruction Bug

`4b` and `4c` enforce directly contradictory instructions on the same paragraph:

- **`4b` (`scripts/book-digest/dsh-link-instructions.zh.md:36`):**
  > *"档案从 Link 前的词读出关系种类，所以在这个句子里写清是哪种关系（`依赖`、`承接`、`例示`、`对照`、`放宽`、`推广`、`对应`、`反驳`）。只写‘相关’或只给地址不算：句子没有说出联系，缺口就没有补上。"*
- **`4c` (`scripts/book-digest/dsh-card-instructions.zh.md:50`):**
  > *"每一句都要由本卡自己的原文行支持，带 Link 的句子也一样：另一张卡的论断（`依赖 [[某卡]]：……`、`对照 [[某卡]]：……`）不是本卡原文行的依据。原文行没有说出这层关系时，删去这句话里的论断，Link 改成中性引用 `另见 [[某卡]]`。"*

Traceable live examples from `cards-link/state.json`:

- **`babina2024entrepreneurial/1|c`** (`4b` receipt: `对应 [[babina2024entrepreneurial/3|a|a|3]]：概念模型据此推出高风险高成长与跨行业的实证预期。`):
  - `4c` verdict (`unfaithful`): *"原文行仅为标题、作者与摘要，未提及概念模型及后文实证预期，将文末对应关系改为中性引用。"*
- **`muendler2012employee/2|a`** (`4b` receipt: `对应 [[muendler2012employee/11|a|3]]：引言提出的法律形式区分在附录 D 落地为衍生企业与剥离分拆判别规则。`):
  - `4c` verdict (`unfaithful`): *"原文行未提及附录 D 的判别规则，将文末对应关系改为中性引用。"*
- **`klette2004innovating/1|c`** (`4b` receipt: `对应 [[klette2004innovating/4|a]] 展开的行业与一般均衡模型，本文摘要先总览统一框架的各层机制。`):
  - `4c` verdict (`unfaithful`): *"原文行（s01.md:1-21）未提及 `[[klette2004innovating/4|a]]` 及其展开的模型，删去 Link 句中的论断并改为中性引用。"*

Because a cross-group link connects *two different digest groups*, one Card's own source lines rarely provide evidentiary support for another section's Card or downstream derivation. Running `dsh-card-instructions.zh.md` line 50 right after `4b` therefore strips `93.7%` of `4b`'s kinded cross-group edges back into plain `另见` references.

### 1.4 Why `zt-link-check.js`'s Rule Rationale Is Obsolete

`scripts/book-digest/workflow/modules/zt-link-check.js:7` states:
> *"In mode `full` the block cycles have already fixed the book, so the check runs every hard rule (the link pass can add R2, R4, and I2 faults)."*

Against the current `zt-check` policy catalog (`tools/zt-check/src/policy.rs:1282-1334`, `#184`) and the `zt` MCP server write gate (`src/batch.rs:583`, `src/gate.rs:747-785`):

| Rule family | Effective policy on Literature notes (`is_literature_note`) | Already gated during `4b (link)`? |
|---|---|---|
| `R2, R3, R4, R5, R7, I1, I6, I7` | **`Off`** (not emitted) | N/A |
| `R6` (avoid-word list) | **`Advise`** default for agent (configurable) | Advisory unless archive overrides to `block`, in which case server `gate::check_proposed` ratchets it |
| `R9, R12, I2, I4, R20, R21, L1, L2, L3` | **`Advise`** (non-blocking) | `link_verify` directly enforces kinded cross-group targets on `owned_paragraph` (`ledger.rs:11921-11942`) |
| `I5` (orphan, graph rule) | **`Advise`** (`policy.rs:1285-1288`, never a write blocker) | `4a` links bulk orphans (`541`), `4b` receives `ORPHAN` gaps (`link_gap.rs:304-312`); see `§3` for residual `0.4%` trade-off |
| `R18` (repeated prose), `R19` (repeated title), `R22` (open/bare formula; `T10` on Term Cards), `I3` (source line) | **`Block`** | **Yes — `owned_paragraph` already calls `gate::check_proposed` (`src/batch.rs:583`)** with before/after ratcheting (`src/gate.rs:750-770`) during both `link-finish -CheckOnly` (`preview_identified`) and live apply (`invoke_identified`), refusing any newly introduced blocker in enforcing mode |
| Service invariants (`envelope`, `fields`, `address`, `links` target exists) | **Mandatory server invariant** | **Yes** — refused by `zt` MCP server during `preview_identified` / `invoke_identified` |

---

## 2. Detailed Design (`L1`–`L5`)

### `L1` — Remove `link-check` Globally Across All Digest Variants & `/zt-econ-digest-swarm`

Per `docs/agents/workflow-principles.md` (*"One structure, no fallback — when a design changes, delete the old path in the same change"*):
- Delete `scripts/book-digest/workflow/modules/zt-link-check.js`.
- In `scripts/book-digest/workflow/zt-digest-base.blueprint.json`:
  - Remove the `link-check` stage definition.
  - Rewire slot `after-link` to `after: ["link", "term-cards", "cited-cards"]` (so the resolved stage graph wires `organize` — and `math-theory` in the math variant — directly after `link`, `term-cards`, and `cited-cards`).
  - Remove the `linkCheck: { "$ref": "stages.link-check.output" }` param binding on the `report` stage (`line 1396`).
  - Remove `"link-check"` from mode `link`.
- Remove `"link-check"` from every variant mode list: `zt-econ-digest.blueprint.json` (`models`, `events`, `findings`, `resume`), `zt-history-digest.blueprint.json` (`resume`), and `zt-math-digest.blueprint.json` (`models`, `resume`).
- In `scripts/book-digest/workflow/modules/zt-digest-report.js`: remove the `linkCheck` param and report `cardsReport = { book: or(p.cardsBook, null), groups: layerSummary(p.cards) }`.
- In `scripts/book-digest/workflow/modules/zt-finalize.js:42`: change `Z.settledOnResume('finalize', ['audit', 'link-check'])` to `Z.settledOnResume('finalize', ['audit'])`.
- In `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py`: delete `cmd_step4c_start`, `cmd_step4c_apply`, `_finish_link_check_and_survey`, `cmd_step4c_finish`, and their CLI subparsers.
- **Explicitly kept:** `prepare-link` (0 LLM), `link` + `link-finish`, `4a (cards-book)`, and Step 6 `audit` + conditional `finalize`.

### `L2` — Rely on the Existing Ratcheted Server Write Gate (No Redundant Offline Check)

- During `link-finish -CheckOnly` (`preview_identified`) and live apply (`invoke_identified`), `owned_paragraph` in `src/batch.rs:583` **already** invokes `gate::check_proposed` (`src/gate.rs:747-785`), which loads archive policy, compares the before and proposed Card via `policy::ratchet`, and refuses any **newly introduced** blocking fault (`R18`, `R19`, `R22`, `T10`, etc.) in enforcing mode while honoring advisory mode and never falsely refusing a clean edit on a Card with a pre-existing fault.
- Therefore, **do NOT add a duplicate baseline-less offline `R18/R19/R22` check into `link_self_check`** (which lacks before-Card baselines and would both override advisory rollout mode and falsely reject clean links on Cards with pre-existing faults).
- Keep `LINK_RULES = "L1,L2"` in `tools/zt-digest/src/ledger.rs:11428` (and `zt-link-pass.js:42`) unchanged, and add an explicit integration test proving that `link-finish -CheckOnly` (via `preview_identified` → `owned_paragraph` → `gate::check_proposed`) refuses a newly introduced `R22` fault in an enforcing archive while allowing a clean link paragraph on a Card that already carried an existing `R22` fault.
- *(Out of scope: fixing the pre-existing `adopt_legacy` unchanged-receipt replay edge case in `link_done` is unrelated to removing `link-check` and stays out of this change.)*

### `L3` — Rewire Ledger Dependencies Safely & Move `organize-survey`

Removing `"link-check"` from the ledger requires updating five exact seams without breaking partial modes or `finalize -Step plan`:

1. **Remove `"link-check"` from ledger & finalize tables:**
   - `tools/zt-digest/src/ledger.rs`: remove `"link-check"` from `BOOK` (`line 84`), `PUBLICATION` (`line 164`), `EXPLANATION_CONSUMERS` (`line 200`), `TERM_LINK_PUBLICATIONS` (`line 2068`), `publication_sources` (`line 185`), `publication_artifacts` (`line 3923`), `gap_kind` (`line 5646`), and the `aggregate` match (`line 7128`). *(In `COMMON` / `target()`, see `L4` below for read-only legacy `<= 5.12.x` status compatibility.)*
   - `tools/zt-digest/src/finalize.rs`: remove the `("link-check", ...)` row from `REFRESH` (`line 81`) and `"link-check"` from `run_stage` (`line 1433`). Note that removing `"link-check"` leaves **zero** `derived_by_branch = true` layers callable via `finalize -Step refresh` (`audit` always finishes via `finalize -Step final` and refuses `-Step refresh -Layer audit` at `finalize.rs:1294`).
2. **Preserve Term-Link's dependency on `link` (`ledger.rs:2061`):**
   - Add `"link"` to `TERM_LINK_WRITERS`:
     ```rust
     const TERM_LINK_WRITERS: &[&str] = &[
         "digest", "events", "findings", "models", "explain", "boundary", "proof", "link", "notes",
     ];
     ```
   - **Failure-semantics note:** `register_term_link` (`ledger.rs:2151-2152`) wires `success` dependencies on every `TERM_LINK_WRITERS` unit (collected at first registration), matching `"digest"`, `"events"`, `"findings"`, and `"models"`. If a `link/gNNN@1` unit fails, `termlink/book@1` stays blocked rather than claiming a whole-book completion over an incomplete Link pass (and the PowerShell `term-steps.ps1:449` unclaimed partial-apply fallback remains unchanged).
3. **Preserve the post-`link` book barrier without stranding `finalize` or partial modes (`ledger.rs`):**
   - **Barrier in `group_finish` (`ledger.rs:11055-11056, 11187-11194`) and `registration_deps_ok` (`ledger.rs:9776-9780`):**
     - Previously `group_finish` inserted a `settled` dependency from `link-check/book@1` onto each emitted `link/gNNN@1` child; leaving that write after dropping `link-check/book@1` causes a SQLite foreign-key error (`deps.unit_id REFERENCES units(id)`).
     - **Fix:** When `group_finish` emits `link/gNNN@1`, wire `settled` onto the immediate post-`link` book publication enabled in the run's target:
       - `theory/book@1` when `"theory"` is enabled (`math` variant with `theory != false`; `organize/book@1` already depends on `theory/book@1` at `ledger.rs:9908-9910`);
       - `organize/book@1` otherwise (`econ`, `history`, or `math` with `theory == false`).
     - Update `registration_deps_ok` symmetrically so `theory/book@1` (when `"theory"` enabled) or `organize/book@1` (otherwise) accepts `link/gNNN@1` (`settled`) child deps.
     - Remove `publication_prerequisite("theory") = Some("link-check")` (`ledger.rs:215`) and `needs.push(("link-check/book@1", "settled"))` (`ledger.rs:9920-9922`).
   - **Scoped `publication_sources` update (`ledger.rs:182-195`):**
     - Add `"link"` **ONLY** to `"theory"` (`&["digest", "models", "link", "explain"]`) and `"organize"` (`&["digest", "models", "link", "notes", "explain"]`).
     - **Explicitly do NOT add `"link"` to `"audit"`, `"skeleton"`, `"figures"`, `"bridge"`, or `"hubs"`:** Those layers never had `"link"` in `publication_sources` before; adding `"link"` to `"audit"` would cause `register_publication_unit` (`ledger.rs:1155-1161`) to attach `settled` dependencies on pending `link/gNNN@1` units to `audit/book@N`, which would deadlock `finalize -Step plan` on any staging with pending Link work (and `"hubs"` filters by `result.trees`, which `link_completion` does not emit).
4. **Update `pilot.rs` preflight check cleanly (`pilot.rs:446-482, 1128-1133`):**
   - `pilot.rs` runs at **fresh preflight** (before any `digest/gNNN@1` runs, so zero `link/gNNN@1` units exist yet; the existing `link.check_covers_groups` check passes at preflight because `preparation_registration` gave `link-check/book@1` initial `settled` deps on every `digest/gNNN@1`).
   - **Fix:** At preflight, replace `link_check_needs` / `link.check_covers_groups` with checking that the immediate post-`link` barrier (`theory/book@1` when enabled, else `organize/book@1`) covers every prepared `digest/gNNN@1` group. Verify exact emitted `link/gNNN@1` child dependencies and `settled` conditions in `ledger.rs` post-`group_finish` unit tests.
5. **Move `organize-survey` into `step5a-start` in `/zt-econ-digest-swarm`:**
   - Add a 0-LLM `step5a-start` command in `zt_econ_swarm.py` that first verifies all three Step 4b gates (`link`, `cited`, `term-cards` — guarding against partial `step4b-finish --only` runs) for every book, and then runs `zt-digest organize-survey -Staging <out> -Work <out>/organize` before dispatching `#organize` workers.

### `L4` — Contract Boundary & Legacy Staging Compatibility

- Bump minor versions across the synchronized release set:
  - `zt-digest-base`: `5.12.12` → **`5.13.0`**
  - `zt-econ-digest`: `6.12.13` → **`6.13.0`**
  - `zt-history-digest`: `1.1.13` → **`1.2.0`**
  - `zt-math-digest`: `5.14.3` → **`5.15.0`**
  - `zt-digest`: `0.66.0` → **`0.67.0`**
- **Two distinct compatibility paths (`ledger.rs:504` vs `ledger.rs:6336`):**
  1. **Active writes / resume (`Prepared::read_mode`, `ledger.rs:504`):** `patch_compatible` rejects writing to or resuming `<= 5.12.x` stagings with `5.13.0` / `0.67.0`. Finish any in-flight `5.12.x` run **before** deploying `0.67.0` and updating the JS/Python runners (an old `zt-digest.exe` alone cannot resume a `5.12.x` workflow after the `link-check` stage is removed from the runners).
  2. **Read-only inspection (`zt-digest ledger status` / `status -Summary`, `ledger.rs:6336`):** Plain `ledger status` reads SQLite directly and checks `meta("target") == target(meta("preparation"))` without going through `Prepared::read_mode`. To prevent `0.67.0` from failing `ledger status` on all 78 existing `<= 5.12.x` staging directories in `D:\zt-digest\`, make `target(contract)` omit `"link-check"` for `base_version >= 5.13` (all new runs) while recognizing `"link-check"` in historical `<= 5.12.x` contracts for read-only status inspection.

### `L5` — Optional Follow-Up Decision: `4a (cards-book)` Link-Stripping Rule

In the 24-book audit, `4a (cards-book)` had `142` `unfaithful` Cards with observed kind-to-plain link transitions under `dsh-card-instructions.zh.md` line 50 (while contributing `541` orphan links, `201` fixes, and real source-fidelity catches).

- **Option `L5-A` (Recommended default — no change to `4a` prompt):** Keep `4a` strict unchanged.
  - **What `L5-A` guarantees (Card-level gap repair, NOT 100% edge restoration):** Any owned Idea Card left with *zero* qualifying cross-group kinded links (because `4a` downgraded its link to `另见` = `refers`, ignored by `link_gap.rs:373`) is automatically selected as `no_semantic_link` by `prepare-link` and given a target-verified cross-group link by `4b`. Across the `142` `4a`-downgraded Cards in production, `4b` wrote new links on `91`, marked `49` as `already_linked` (each already carried another qualifying cross-group kinded link), and marked `2` as `no_link`.
  - Once `4c` is removed, `4b`'s verified cross-group links are no longer fed into a whole-book `dsh-card-instructions.zh.md` pass. *(Note: targeted single-Card cycles — `Organize` notes or `finalize` fix — still use `dsh-card-instructions.zh.md` if triggered on a specific Card, which occurs on 0 Cards on clean runs.)*
- **Option `L5-B` (Alternative):** Narrow `dsh-card-instructions.zh.md` line 50 so `4a` preserves structural cross-card links written during Step 2. *(Higher risk of keeping Step 2 claims written without reading the target Card.)*

---

## 3. Coverage Analysis & Explicit Trade-Offs

| Historical responsibility of `4c (link-check)` | Status after removal | Extra LLM cost |
|---|---|---:|
| Verify `4b` links are kinded, cross-group, and non-parent | `link_verify` inside `link-finish` (`ledger.rs:11850-11996`) — **already running** | 0 |
| Verify anchor `在全书中的位置` | `link_verify` checks the `在全书中的位置` prefix and a kinded target on `linked` anchors (`ledger.rs:11915-11930`) and exact-one-position on `already_linked` anchors (`ledger.rs:11944-11951`); `duplicate`/`unlinked` anchors may close as `no_link` per `dsh-link-instructions.zh.md:31` (unchanged) | 0 |
| Verify every Link target exists in the archive | `zt` MCP server invariant during `preview_identified` / `invoke_identified` — **already running** | 0 |
| Catch `R2–R7, I1, I2, I4, L1, L2` on Literature notes | `Off` or `Advise` on Literature notes since `#184` (`policy.rs:1282-1334`); `L1,L2` remain in `link_self_check` for non-Literature cards | 0 |
| Catch newly introduced `R18, R19, R22` (`T10`) blockers | **`L2`**: already refused by `owned_paragraph` → `gate::check_proposed` (`src/batch.rs:583`, `src/gate.rs:747`) with before/after ratcheting during both `-CheckOnly` preview and live apply | 0 |
| Handle residual orphans (`I5`) | **Explicit accepted trade-off:** `I5` defaults to **`Advise`** (`policy.rs:1285-1288`), so `finalize` does not auto-fix it (`finalize.rs:294`). Because `4a` already links bulk orphans (`541` in 24 books) and `4b` receives `ORPHAN` gaps (`link_gap.rs:304-312`), residual orphans entering `4c` were only **6 Cards (`0.4%`) across 24 books**. Leaving those ~0.4% reported in Step 6 `audit` (`orphans.count`) is overwhelmingly preferable to spending `56` whole-book jobs and destroying `593` of `633` (`93.7%`) `4b` cross-group kinded links. | 0 |
| Guarantee `link` completes before `organize` / `theory` / `term-link` | **`L3`**: `link/gNNN@1` (`settled`) wired to `theory/book@1` or `organize/book@1`; `"link"` added to `TERM_LINK_WRITERS` (`success`) and `"theory"`/`"organize"` `publication_sources` | 0 |
| Trigger `organize-survey` | **`L3`**: 0-LLM `step5a-start` in `zt_econ_swarm.py` after verifying all three Step 4b gates | 0 |

---

## 4. Implementation File Map

| Layer | Files | Concrete Change |
|---|---|---|
| **Rust `zt-digest`** | `tools/zt-digest/Cargo.toml`, `tools/zt-digest/Cargo.lock`, `src/ledger.rs`, `src/finalize.rs`, `src/pilot.rs` | Bump `0.66.0 → 0.67.0`; implement `L2` verification test (ratcheted `owned_paragraph` `R22` refusal + pre-faulty Card pass), `L3` (remove `link-check` from tables/gates/`REFRESH`/`run_stage`; add `"link"` to `TERM_LINK_WRITERS` and `"theory"`/`"organize"` `publication_sources` only; wire `link/gNNN@1` `settled` onto `theory/book@1` or `organize/book@1`; update `registration_deps_ok` and `pilot.rs` preflight digest-coverage check), and `L4` (`target()` read-only `<= 5.12.x` compatibility). Rebuild & deploy `zt-digest.exe`. |
| **Workflow blueprints & modules** | `scripts/book-digest/workflow/zt-digest-base.blueprint.json`, `zt-{econ,history,math}-digest.blueprint.json`, `zt-{econ,history,math}-digest.sim.json`, `modules/zt-link-check.js` (delete), `modules/zt-digest-report.js`, `modules/zt-finalize.js` | Bump versions (`5.13.0` / `6.13.0` / `1.2.0` / `5.15.0`); remove `link-check` stage, mode entries, and `report` stage `stages.link-check.output` binding (`line 1396`); rewire `after-link` to `after: ["link", "term-cards", "cited-cards"]`; update `zt-digest-report.js` (`cardsReport`) and `zt-finalize.js:42` (`['audit']`); reinstall frozen scripts via `assemble.mjs install`. |
| **Harnesses & PowerShell tests** | `scripts/book-digest/tests/framework-harness.mjs`, `scripts/book-digest/tests/finalize.tests.ps1`, `scripts/book-digest/tests/ledger-math.tests.ps1` | Update resolved `organize`/`math-theory` predecessor assertions (no `after-link` stage exists after slot expansion), mode lists, resume fixtures, and finalize refresh fixtures (**0 `-Step refresh` calls** and **1 `-Step final` audit call**); update PowerShell finalize and math-ledger integration tests. |
| **Swarm skill & engine** | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py`, `SKILL.md`, `references/job-map.md`, `references/worker-briefs.md`, `references/quality-and-recovery.md` | Delete `step4c-start/apply/finish`; add `step5a-start` (verifies `link`, `cited`, `term-cards` gates per book then runs `organize-survey`); update Step 4/5 docs, `#card-cycle` header, and recovery guide. |
| **Job maps, protocol & wiki** | `docs/agents/zt-econ-digest-swarm-job-map.md`, `docs/agents/digest-job-map.md`, `skills/zt-digest-protocol/SKILL.md`, `docs/wiki/digest-workflows.md`, `docs/wiki/zt-digest.md` | Update Step 4 rows, stage graph, protocol, and developer wiki in the same commit (`node ~/.claude/skills/project-wiki/scripts/wiki.mjs check`). |

---

## 5. Verification Plan

1. **Rust test suite:** `cargo test --manifest-path tools/zt-digest/Cargo.toml`:
   - `owned_paragraph` / `link-finish -CheckOnly` (enforcing archive): rejects newly introduced `R22` on a `changed` Card while allowing a clean link paragraph on a Card with a pre-existing `R22` fault;
   - `preparation_registration`, `group_finish`, `registration_deps_ok`, and `register_term_link` without `link-check` across `econ`, `history`, and `math` (`theory: true` and `theory: false`);
   - `target()` read-only `ledger status` compatibility on a `5.12.x` fixture alongside `5.13.0` target exclusion;
   - `finalize::layers` (0 derived refreshes) and `pilot.rs` preflight checks without `link-check`.
2. **Framework, JS & PowerShell test suites:**
   - `node ~/.claude/skills/workflow-framework-protocol/tools/assemble.mjs verify` on `econ`, `history`, and `math`;
   - `node scripts/book-digest/tests/framework-harness.mjs` and `node scripts/book-digest/tests/bridge-workflow-harness.mjs`;
   - `scripts/book-digest/tests/finalize.tests.ps1` and `scripts/book-digest/tests/ledger-math.tests.ps1`.
3. **Wiki freshness check:** `node ~/.claude/skills/project-wiki/scripts/wiki.mjs check` returns 0 stale blocks.
4. **Copied-box single-book pilot (econ):** Run one short economics paper through `/zt-econ-digest-swarm` on a copied box (`D:\zt-test\...`) from Step 0 to Step 7:
   - Assert `zt_econ_swarm.py verify` exits `0` (`complete=true`, `settled=true`, `content_complete=true`, `quality_complete=true`, `cleanup_complete=true`, `broken_links=0`, `layer_faults=0`, `coverage=100%`) AND explicitly observe `term_link_2nd_changed == 0` (not `None`).
   - Run the exact **receipt-pair join** (`(source, target)` from `link-completion-g*.json` against final `audit` snapshot) and verify kinded retention jumps from the **`4.3%` (`27/633`)** historical final-audit baseline to **~100%**, while Step 4 card-cycle jobs drop by **~47%**.

---

## 6. Risks & Non-Goals

- **Risk 1 — In-flight `5.12.x` stagings:** Finish any active `5.12.x` run before deploying `zt-digest 0.67.0` and the updated runners (`L4`). Read-only `ledger status` on historical `<= 5.12.x` folders remains supported via `L4`'s version-aware `target()`.
- **Risk 2 — Single-stage & repair modes:** Each mode keeps its exact blueprint stage set minus `link-check`:
  - Base `mode=link`: `args → source → prepare → link-prepare → link → [organize if args.organize==true] → figures → term-link → cleanup → report` (no `audit` stage, unchanged).
  - Econ `mode=models` / `events` / `findings`: `<layer> → link-prepare → link → organize → term-link → audit → cleanup → report` (omits `figures`/`bridge`/`finalize`, unchanged).
  - `mode=finalize` / `mode=complete`: do not run `link`, and because `"link"` is NOT added to `"audit"`'s `publication_sources` (`L3`), `finalize -Step plan` never deadlocks on pending `link` units.
  - Math `mode=models` / `resume`: `theory/book@1` directly replaces `link-check/book@1` as the post-`link` settled barrier when `theory` is enabled, and falls back to `organize/book@1` when `args.theory: false` (standalone `mode=math` / `mode=explain` do not schedule `link` or `organize`).
- **Non-goal:** This proposal does **not** retroactively restore kinded cross-group links on the 24 already-finished econ books whose `4b` edges were downgraded to `另见` by `4c` (per `workflow-principles.md`, finished books are not automatically rerun; any backfill is a separate owner decision).
