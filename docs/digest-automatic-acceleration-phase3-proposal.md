# Automatic Digest Acceleration — Phase 3 Proposal & Detailed Design

Owner: Xingtong Chen
Date: 2026-12-25
Baseline commit: `9307c026` (`zt 0.82.0`, `zt-digest 0.69.0`, `zt-check 0.27.0`, post-Phase-2 `f7c94812`)
Live archive measured: `D:\zt\zt.sqlite3` (`1,605.2 MiB`, `164,087` cards, `926,449` links, `153` trees, revision `371588`)
Design review: Antigravity ↔ **GPT-6.3-Astra** (two-round adversarial convergence; session `01a2aaff-a83a-7de3-a421-0c550040378b`)
Status: Converged proposal & implementation-ready detailed design (no production code modified yet)

---

## 1. Executive Summary

Phase 2 automatic acceleration (`f7c94812`, `docs/digest-automatic-acceleration-phase2-proposal.md`, `P2-D1`–`P2-D10`) reduced automatic (non-LLM) digest wall-clock time roughly **6× per paper**, from `37.1 min/book` (`370.6 min` for 10 books) down to **`6.2 min/book` (`124.3 min` / `7,460.0 s` across 55 automatic tasks on a live 20-paper economics batch)**.

Direct log profiling of that 20-paper batch, live read-only `zt mcp` RPC benchmarks, and SQLite `EXPLAIN QUERY PLAN` inspection show that the remaining `124.3 min` is dominated by **four algorithmic/structural defects** rather than irreducible disk I/O:

1. **Four slow `zt` read RPCs + repeated whole-archive recomputation across steady-revision audits (`P3-1`):**
   - `list_broken_links` (`15.79 s/call`) loads and full-parses source Card bodies for all `564,464` `kind='term'` links before checking whether the `17,926` distinct Term targets are valid Term heads — just to return **1** broken link.
   - `list_hubs` (`9.65 s/call`) scans all `164,087` cards and `926,449` links even when the `agent` workspace has **0 Hub Cards and 0 Topic trees** (an indexed two-probe `EXISTS` check takes **1 ms**).
   - `book_audit_edges` (`7.21 s/call`) has a severe SQLite query-plan defect in `book_structure_candidates` (`3,125 ms` warm / `14,160 ms` cold for 337 rows, caused by a transient `AUTOMATIC PARTIAL COVERING INDEX` over 93,328 Idea cards — fixed to **4–18.5 ms** with three unary `+` operators!), scans all 19,645 `cited` bodies in Rust instead of prefiltering to 241 candidates, and repeats ~3.3 s of archive-wide classification (`unattributed_inbound`, `prose_structure_addresses`, `cited+term`) on every book in a 20-book steady-revision batch.
   - `export_titles` (`21.65 s` full / `3.13 s` literature) runs `411 × 2 = 822` chunked `LockView` `IN (...)` queries on an unfiltered 164k-row export, reallocates segment vectors on every comparison in `model.rs::address_order`, and is called with `{zone: "literature"}` (`109,350` rows) in **both** `term_link.rs:490` and `term_link/apply.rs:172` when only one book (`~500` rows, `13 ms` SQL) is needed.
2. **Evidence Dialogue `post-dialogue-apply` (`14m41s` / `881 s` to write 2 links, `P3-3`):**
   - `cmd_post_dialogue_apply` runs `node dialogue.mjs check <head>` once per nonempty head (`~20+` heads, 29/30 with `links=0, written=0`), rebuilding the full 126-tree archive corpus on every head, and unconditionally runs `term-link -Step relink` on every book even when `written == 0`.
   - Meanwhile `surveyCorpus` fetches 126 full `get_tree` replies solely to discover `165` empirical model heads and `2,764` Finding Cards — information `export_titles({zone: "literature"})` can supply in one read once Model rows include the already schema-enforced `model_level` column.
3. **Cross-book sibling Bridge `partial` cascade (`~13m22s` automatic + 12 extra LLM waves, `P3-4`):**
   - In the 20-paper batch, **12 of 20 books** ended `status=partial` solely because earlier sibling books appended `跨书关联：…` paragraphs to cards that were **read-only targets** of later books (`laporta1998law`, `morck1988management`, `laporta2000investor`, etc.), invalidating the target's full-body fingerprint even though its non-Bridge prose, title, identity, metadata, and model shape were byte-for-byte unchanged.
4. **Targeted correctness & safety fixes (`P3-5`):**
   - Guarding the unguarded root index `edit_card` in `cmd_tail_lists` (`zt_digest_swarm_core.py:7232`), fixing `applied.json` error swallowing (`zt_econ_swarm_commands.py:1416`), adding pre-write crash-recovery markers for Dialogue relinks, and strengthening `revalidate_verified` in `bridge/apply.rs` with `card_id` checks.

**Phase 3A** implements only the minimal, high-confidence, zero-migration, zero-daemon subset (~650–1,000 production LOC total) after explicitly **cutting `P3-2`** (cross-revision final audit reuse) and **refuting seven Astra Round 1 over-designs (`R1–R7`)**.

| Metric (20-paper batch on 164k-card archive) | Post-Phase-2 Measured | Phase 3A Target | Stretch Target |
|---|---:|---:|---:|
| Total automatic wall-clock time | **124.3 min** (`7,460 s`) | **≤ 75 min** (`≤ 4,500 s`) | **≤ 55 min** (`≤ 3,300 s`) |
| Automatic time per paper | **6.2 min/paper** | **≤ 3.75 min/paper** | **≤ 2.75 min/paper** |
| Empty `list_hubs({workspace:"agent"})` | `9.65 s` | `< 0.10 s` warm RPC (`~1 ms` SQL) | `< 0.05 s` |
| `list_broken_links({workspace:"agent"})` | `15.79 s` | `< 2.0 s` warm | `< 0.8 s` |
| `book_structure_candidates` SQL | `3.13 s` warm / `14.16 s` cold | `< 0.03 s` (verified `4–18.5 ms`) | `< 0.02 s` |
| Steady-revision scoped audit (2nd..20th book) | `~30–45 s/book` | `< 4.0 s` median | `< 2.0 s` |
| `post-dialogue-apply` (20-book batch, 1 positive head) | `881 s` (`14m41s`) | `< 45 s` (0 archive RPCs for 0-link verify) | `< 20 s` |
| Sibling-addition Bridge `partial` cascades | **12 / 20 books** | **0 / 20 books** | **0** |

---

## 2. Empirical Baseline & Root-Cause Evidence

### 2.1 Live 20-Paper Batch Automatic Timing Breakdown (`7,460.0 s` / `124.3 min`)

Extracted from the parent 20-paper `/zt-econ-digest-swarm` transcript (55 automatic background tasks, `D:\zt\zt.sqlite3` at `164,087` cards / `926,449` links):

| Rank | Stage / Automatic Task Group | Wall Time | Per-Book / Unit | Proven Dominant Cost |
|---:|---|---:|---:|---|
| 1 | `step6-plan` (`audit` + `coverage` + `finalize plan`, 20 books) | **902 s** (`15m02s`) | `45.1 s/book` | 20× cold full `audit::run()` (`export_titles`, `list_broken_links`, `list_hubs`, `book_audit_edges`) at identical revision |
| 2 | `post-dialogue-apply --audited` (30 empirical heads) | **881 s** (`14m41s`) | `29.4 s/head` | 1 full-archive `dialogue.mjs check` survey per nonempty head + unconditional `term-relink` on 0-write books; wrote only 2 links |
| 3 | `step6-finish` + `verify` (20 books) | **721 s** (`12m01s`) | `36.1 s/book` | 1 edit in `baker2016measuring` moved global `archive_revision` `368888 → 368891`, disabling scheduling-audit reuse on all 19 untouched `no_fix` books |
| 4 | `step5a-start` (Step 4b gate checks + `organize-survey`, 20 books) | **600 s** (`10m00s`) | `30.0 s/book` | 20× `organize-survey` → `common::run_audit` at identical revision |
| 5 | `step5d-bridge-apply` (`351 s`) + 12 sequential Bridge renewals (`451 s`) | **802 s** (`13m22s`) | `32–56 s/renewal` | 12/20 books hit `status=partial` due to sibling `跨书关联：` lines appended to read-only targets + full-tree `current_context` reads |
| 6 | `step4a-apply` + `step4a-finish` + `step4b-start` (20 books) | **412 s** (`6m52s`) | `20.6 s/book` | `card -Step check` Literature-catalogue reads + 60 PowerShell script spawns in `step4b-start` |
| 7 | `tail-lists` + `post-triage` (20 books) | **408 s** (`6m48s`) | `20.4 s/book` | 20× `term-link -PlanOnly` (`export_titles(literature)`), `zt-check --tree`, `model-survey.mjs` per-head subprocesses |
| 8 | `post-import-apply` (20 books) + `post-dialogue-start` (30 heads) | **344 s** (`5m44s`) | — | `dialogue.mjs surveyBatch` reading 126 `get_tree` replies + per-head `imports.mjs` / `zt-check` runs |
| 9 | `step5d-term-link` (20 books, inside `task-5711` = `350 s`) | **~325 s** (`5m25s`) | `16.3 s/book` | 20 × 3 (`plan`, `apply`, second `plan`) × `export_titles(literature)` (`3.13 s` each ≈ `188 s` alone) |
| 10 | `step5c-finish` (Figures) + `step5d-bridge-start` (20 books) | **290 s** (`4m50s`) | `14.5 s/book` | Shared Bridge plan + Figures stage publication |
| 11 | `terms-merge` + `digest:start` (`231 s`), `findings:finish` + `models-start` (`187 s`), `explain-finish` + `prepare` + `cited list` (`158 s`), `step4a-start` (`97 s`), `step4b-finish` (`97 s`), `post-report` (`91 s`) | **861 s** (`14m21s`) | — | Note `post-report` spent `~63 s` of its `91 s` solely on 20× `export_titles(literature)` inside `term-link -PlanOnly` |
| — | Remaining smaller automatic tasks (Step 2/3/5a/5b/5c transitions) | **~914 s** (`15m14s`) | — | Distributed across 25+ smaller batch steps |
| **Total** | **All 55 automatic tasks** | **7,460 s** (`124.3 min`) | **6.2 min/book** | — |

### 2.2 Live Archive Population & Read-Only RPC / SQLite Measurements

Measured on `D:\zt\zt.sqlite3` (revision `371588`, read-only):

- **Cards (`164,087`):** `164,079` agent, `8` human; by zone: `109,350` literature (`225.9 MB` text), `54,730` connection (`36.3 MB` text, all stored as `idea`), `7` topic (`1.1 KB`); `0` null `card_title`, `0` null `is_restatement`.
- **Models & Findings:** `1,854` total Model heads, `165` empirical Model heads (across `73` Literature trees), `2,764` Finding Cards; `126` Literature trees total (`125` agent + `1` human), `102` containing models or Findings.
- **Links (`926,449`):** `564,464` `kind='term'` (`60.9%`), `260,816` `NULL`, `101,169` kinded; `80,355` distinct target spellings, `17,926` distinct Term target spellings, `1` unresolved target spelling in the entire archive.
- **Hubs, Topics & Locks:** `0` Hub Cards, `0` agent Topic roots (`3` human Topic roots), `0` active Tree Locks.

| Read Operation (on `heckman1997matching`, 542 cards, 7 models, 90 terms) | Measured Time | Breakdown / Observation |
|---|---:|---|
| `export_titles({})` (ALL 164k cards) | **21,646 ms** | SQL scan+join = `4,076 ms`; remainder = 822 chunked `LockView` queries + `address_order` vector allocs + MCP double-serialization/size-check |
| `list_broken_links({workspace:"agent"})` | **15,793 ms** | Returns **1** broken link; loads & full-parses source cards for all 564,464 `kind='term'` occurrences first |
| `list_hubs({workspace:"agent"})` | **9,647 ms** | Returns **0** hubs; runs full `hub_read()` across 164k cards + 926k links (`1 ms` via dual indexed `EXISTS`!) |
| `book_audit_edges({tree:"heckman1997matching"})` | **7,208 ms** | Sub-queries: `book_structure_candidates` **`3,125 ms` warm / `14,160 ms` cold** (→ **`4–18.5 ms`** fixed!), `unattributed_inbound` `1,983 ms`, `prose_structure_addresses` `777 ms`, `cited+term` `783 ms` (→ `493 ms` single-scan), incident edges **`228 ms`** |
| `export_titles({zone:"literature"})` | **3,127 ms** | 109,350 cards; called 3× per book by `term-link` |
| `export_titles({tree:"heckman1997matching"})` SQL | **13.0 ms** | 542 rows |
| `get_tree("heckman1997matching")` | **496 ms** | 542 cards, 818 KB |
| `get_tree_models("heckman1997matching", 7 heads)` | **187 ms** | 1.16 MB |
| `get_terms("heckman1997matching")` | **130 ms** | 90 rows |
| `archive_view` (empty `get_cards`) | **47 ms** | `archive_revision = 371588` |

> [!NOTE]
> Standalone micro-benchmark sums (`21.6 + 15.8 + 9.6 + 7.2 = 54.3 s`) exceed observed per-book stage averages (`30–45 s`) because of OS page-cache warming and projection differences across sequential batch calls, and because a raw `zt mcp` client at the default 8 MiB limit can pay serialization cost on a rejected oversized reply (`P3A-19`). Acceptance criteria below therefore use warm copied-archive replays with full payload/completeness checks rather than mechanical multiplication of cold micro-benchmarks.

---

## 3. Detailed Architecture & Design — Phase 3A (Approved Scope)

Phase 3A consists of **five cohesive, minimal changes** (~650–1,000 production LOC total), zero schema migrations, zero new background daemons, and zero protocol rewrites.

### 3.1 `P3-1` — Core `zt` Read-RPC Algorithmic Fixes & Single-Slot Batch Audit Sharing

#### `P3-1A`. `list_broken_links` — Candidate-First Target Resolution (`src/read.rs:2200`)

**Root cause:** `src/read.rs::broken()` queries every missing-target link **and** every `kind='term'` link (`564,464` rows), then loads and parses every participating source card (`load_card` + `parse_card_text` + `LinkBody::parse`) *before* checking `crate::term::is_head(&tx, address)`.

**Exact Term-head contract (`src/term.rs:292–335`):** `head_of_with` requires: (1) canonical target exists, (2) `card_type == CardType::Term`, (3) `term_name.is_some()` (preserving `Some("")` vs `None`), (4) `!valid_positive_number(last_segment(at))`, (5) `parent_location(at)` exists, and (6) immediate parent is `CardType::Term` with `term_name.is_none()`. Do **not** re-implement this in SQL; reuse `crate::term::head_addresses`.

**Algorithm (inside one read transaction):**
1. **Pass 1 — Resolve distinct target spellings (`~117–358 ms`):**
   ```sql
   WITH targets AS MATERIALIZED (
       SELECT DISTINCT target
       FROM links INDEXED BY links_by_target
   )
   SELECT l.target,
          COALESCE(t.location, t.citation_key, i.last_address) AS canonical,
          COALESCE(t.workspace, i.owner_workspace) AS target_workspace
   FROM targets l
   LEFT JOIN cards t
       ON t.location = l.target OR t.citation_key = l.target
   LEFT JOIN card_handles h ON h.handle = l.target
   LEFT JOIN card_identity i ON i.card_id = h.card_id AND i.status = 'live'
   ```
   Direct-card matches take precedence over handles; retired identities are excluded. Any spelling with `target_workspace IS NULL` goes into `missing_targets`.
2. **Pass 2 — Classify valid Term heads in Rust via `crate::term::head_addresses`:**
   Query `SELECT COALESCE(location, citation_key), card_type, term_name FROM cards WHERE card_type = 'term'` (~20,510 rows) and pass directly to `crate::term::head_addresses(...)` to build `valid_heads: BTreeSet<String>`. Collect distinct `kind = 'term'` target spellings whose `canonical` is `Some(addr)` and `!valid_heads.contains(addr)` into `not_head_targets` (ensuring disjointness from `missing_targets`).
3. **Pass 3 — Fetch ONLY broken link occurrences via `links_by_target`:**
   ```sql
   WITH bad AS (
       SELECT value AS target, 'missing' AS reason FROM json_each(?1)
       UNION ALL
       SELECT value AS target, 'not_head' AS reason FROM json_each(?2)
   )
   SELECT l.source, l.ord, l.target, bad.reason
   FROM bad
   CROSS JOIN links l INDEXED BY links_by_target ON l.target = bad.target
   JOIN cards s ON s.location = l.source OR s.citation_key = l.source
   WHERE (?3 IS NULL OR s.workspace = ?3)
     AND (bad.reason = 'missing' OR l.kind = 'term')
   ORDER BY l.source, l.ord
   ```
4. **Pass 4 — Exact existing rendering:** Run `load_card`, `parse_card_text`, `LinkBody::parse`, ordinal verification, `BrokenReason::id()`, `line_around`, and `crate::coord::missing_mounts(&tx, workspace)?` exclusively on the returned candidate rows.

**Documented invariant boundary (`P3A-14`):** The old path incidentally parsed every card with a valid Term link and could surface unrelated `links`-index drift on valid links. Under candidate-first resolution, `list_broken_links` assumes a consistent `links` index (while still strictly checking every candidate source) and leaves full index-drift verification to `zt status --check-links`.

---

#### `P3-1B`. `list_hubs` — Exact Two-Probe `EXISTS` Empty Fast Path (`src/read.rs:2384`)

**Root cause:** `src/read.rs::hubs()` unconditionally executes `hub_read(&tx)` (scanning all 164k cards and 926k links — `9.65 s`) even when `at.is_none()` and the target workspace has **0 Hub Cards and 0 Topic roots**.

**Soundness proof (`src/hub.rs:2212, 2294, 2354`):** `Graph::list` produces `hubs`/`counts` from Hub Cards in the workspace, `entries` and missing Topic/Line hubs from Topic roots in the workspace, and missing/duplicate Register hubs *only* when at least one Hub Card exists in that workspace. Therefore `(0 hubs && 0 topic roots)` in the requested scope guarantees `hubs: []`, `entries: []`, `missing: []`, `counts: {}` with exact `limits.json()`.

**Exact SQL (two independent probes — NEVER combine into a single `OR` scan on `cards`!):**
- Probe 1 (uses existing partial index `cards_hub_register` on `cards(workspace, hub_level) WHERE card_type = 'hub'`):
  ```sql
  SELECT EXISTS(SELECT 1 FROM cards WHERE card_type = 'hub' AND (?1 IS NULL OR workspace = ?1))
  ```
- Probe 2 (coordinates installed — 153-row `trees` table; legacy fallback uses `cards.is_topic = 1`):
  ```sql
  SELECT EXISTS(SELECT 1 FROM trees WHERE role = 'topic' AND (?1 IS NULL OR workspace = ?1))
  ```
Measured SQL time: **1 ms** (vs. `594 ms` warm / `11,233 ms` cold for a combined `OR` scan). Apply strictly when `at.is_none()`.

---

#### `P3-1C`. `book_audit_edges` Planner Fix + Single-Scan Cited Prefilter + Minimal 1-Slot `GlobalAuditSnapshot`

**1. Fix `book_structure_candidates` SQLite query-plan bug (`src/read.rs:1894–1901`):**
SQLite currently chooses a transient `AUTOMATIC PARTIAL COVERING INDEX (card_type=? AND is_lit=? AND is_topic=?)` over all 93,328 Idea cards (`3,125 ms` warm / `14,160 ms` cold for 337 rows). Adding unary `+` to **all three** equality predicates disqualifies that transient index and restores the `location` range index without hardcoding internal index names or changing schema:

```sql
-- Unary `+` on all three predicates prevents SQLite from constructing a transient
-- AUTOMATIC PARTIAL COVERING INDEX over all Idea cards instead of using the location range index.
SELECT c.location, book.public_key, anchor.location
FROM trees book
CROSS JOIN cards anchor
    ON anchor.location = book.public_key || '/1'
CROSS JOIN cards c
    ON c.location >= anchor.location || '|'
   AND c.location <  anchor.location || '}'
WHERE book.role = 'literature'
  AND +c.card_type = 'idea'
  AND +c.is_lit = 0
  AND +c.is_topic = 0
  AND length(c.location) > length(anchor.location) + 1
  AND substr(c.location, length(anchor.location) + 2) NOT GLOB '*[^a-z]*'
ORDER BY c.location
```
- **Verified result:** `2,685–3,125 ms` warm → **`4 ms`** (SQLite 3.50.4) / **`18.5 ms`** (Node SQLite), exact ordered parity across all 337 rows!
- **Note:** Putting `+` on `card_type` alone is NOT enough (SQLite builds another transient index on `(is_lit, is_topic)`). Verify the plan on bundled `libsqlite3-sys` (SQLite 3.46.0) during implementation.

**2. Single-scan `book_audit_term_and_cited_addresses` prefilter (`src/read.rs:1956`):**
Do **not** split into two separate `cards` scans (measured slower in SQL: `1,231 ms` vs `783 ms`). Use **one** combined scan with the necessary substring prefilter for `zt_check::cited::is_list_body`:
```sql
SELECT COALESCE(location, citation_key), CASE WHEN card_type = 'cited' THEN text END
FROM cards
WHERE (card_type = 'cited' AND instr(text, '编号') > 0 AND instr(text, '文献') > 0)
   OR (card_type = 'term' AND term_name IS NOT NULL AND term_name <> '')
```
Measured **`493 ms`** in SQL while cutting Rust body parses from `19,645` Cited cards down to **`241`** candidates (exact parity on valid cards).

**3. Connection Cards stay in `workspace.unattributed` (`A4`):**
`tools/zt-digest/src/audit/book_of.rs:65–72` assigns an agent Card to a book only when its tree is an agent Literature tree, so all `54,730` agent Connection Cards belong to `workspace.unattributed` and `audit-addresses.txt`. Do **not** filter them out.

**4. Split global vs. incident projection in `book_audit_edges` + Minimal 1-Slot `GlobalAuditSnapshot` in `zt-digest batch` (`R4`):**
Across `step5a-start` (20 books), `step6-plan` (20 books), and `step6-finish` (20 books), all 20 books execute inside ONE persistent `zt-digest batch` process at the **exact same `archive_revision`** (57 of 60 audits are steady-revision hits!).
- Add an explicit optional flag `include_workspace_facts: bool` (default `true` for full backward compatibility) to `book_audit_edges`. When `false`, `book_audit_edges` returns only `{archive_revision, archive_identity, tree, edges, external_endpoints, workspace_facts_omitted: true}` (`~228 ms` SQL) — skipping the `~3.25 s` of archive-wide global queries (`unattributed_inbound` `1,983 ms`, `prose_structure_addresses` `777 ms`, `cited+term` `493 ms`, `book_structure_candidates` `4 ms`). An omitted array is never treated as empty unless `workspace_facts_omitted: true` and a matching global snapshot is bound.
- Inside `zt-digest` batch state, hold **at most one** `Option<Arc<GlobalAuditSnapshot>>` keyed strictly by:
  ```rust
  struct GlobalAuditKey {
      archive_identity: Value,
      archive_revision: u64,
      check_contract: Value,
      scope_mode: String, // e.g. literature vs open
  }
  ```
  *(Verified in `src/tree_lock.rs:1997, 2053, 2078, 3767`: every lock, unlock, note edit, and lock fault calls `crate::link_index::bump_revision(conn)?`, so `archive_revision` already invalidates lock changes — no extra `lock_generation` field is needed!)*
- `GlobalAuditSnapshot` caches the immutable global read outputs (`all_trees`, `structure_candidates`, `prose_structure_addresses`, `named_term_addresses`, `cited_list_addresses`, `unattributed_inbound`, `broken`, `hubs`, `hub_reports`, `register`) **only after** a closing revision fence verifies consistency.
- **Avoid cloning 164k JSON rows (`R4`):** Replace `tree["cards"].take()` mutation in `audit.rs::scoped_graph()` with an immutable global row slice plus sparse owned replacements for only the book's ~500 cards and ~few-dozen external endpoints, assembled as an ordered `Vec<&Value>` (~1.25 MiB on 64-bit). Preserve exact existing overlay ordering and `bridge_counts` global eligible-peer calculation (`audit.rs:215`).

---

#### `P3-1D`. `term-link` — Book-Scoped Title Export at BOTH Call Sites (`A1`)

**Root cause:** Both `tools/zt-digest/src/term_link.rs:490` (`plan_with`) **and** `tools/zt-digest/src/term_link/apply.rs:172` (`run_with`) call `export_titles({"zone": "literature"})` (`3.13 s`, 109,350 rows) solely to extract one book's addresses (`~500` rows, `13 ms` SQL).

**Design:** Extract one helper `read_book_titles(zt: &mut Zt, key: &str) -> Result<Value>` used by both call sites:
1. Run `is_topic_tree(key)` check *before* the RPC (preserving exact Topic-refusal error text).
2. Call `zt.call("export_titles", json!({"tree": key, "zone": "literature"}))` — do **not** pass `"workspace": "agent"` so a human Literature tree still yields the exact `"human Workspace"` error in `ensure_book_tree`.
3. Translate only recognized missing-tree errors from `resolve_any_tree` to the exact `ensure_book_tree` `"tree `{key}` does not exist"` error (never masking transport/DB errors).
4. Keep `ensure_book_tree`, `complete`, `count`, and title/body/Term revision-equality fences unchanged.

**Savings:** ~5–7 min across `step5d-term-link` (60 reads), `tail-lists` (20 reads), `post-report` (20 reads), and relinks (~40–75 LOC).

---

#### `P3-1E`. `export_titles` — Unchunked `LockView` + Cached Natural Sort Keys

1. **`LockView::read` (`src/read.rs:1636`):** When `tree.is_none()` (unfiltered or zone-wide export), call `LockView::read(&tx, None)?` (2 queries over the tiny active-locks tables) instead of `LockView::read(&tx, Some(&title_rows))`, which currently splits 164,087 rows into `411 × 2 = 822` prepared `IN (...)` queries (`src/tree_lock.rs:1316`). Keep `Some(&title_rows)` for single-tree exports.
2. **Precomputed sort keys for `address_order` (`src/model.rs:446`):** Currently `address_order(a, b)` allocates two `Vec<(u8, u64, &str)>` on every comparison during a 164k-row sort. Precompute owned/borrowed segment keys once per row (e.g., `sort_by_cached_key` or an index-key vector) preserving exact segment parsing, numeric order, side-label length-then-lexical order, and final raw-address tie-break.

---

### 3.2 `P3-2` — Cross-Revision Final Audit Reuse: **EXPLICITLY CUT**

In the 20-paper batch, `step6-finish` spent `721 s` because 1 edit in `baker2016measuring` moved global `archive_revision` `368888 → 368891`, causing all 19 untouched `no_fix` books to miss `finalize.rs:1706–1725` (`scheduled["archive_revision"] == live["archive_revision"]`).

**Why we explicitly cut cross-revision reuse:**
- A per-book fingerprint **cannot** prove that `audit.json` is unchanged when global `archive_revision` advances: external edits can change incoming `bridges`, `orphans`, `workspace.broken_links`, `workspace.hubs`, `workspace.unattributed`, Register navigation parts, or external model membership while the book's own tree is byte-identical.
- Building a sound cross-revision dependency invalidator recreates the exact fragile complexity Phase 2 rejected — yet once `P3-1` drops steady-revision scoped audits to `~2–4 s`, running all 19 fresh audits takes only **~40–75 s total**!
- **Decision:** Keep `finalize.rs:1706–1725` and `R300` (`changed > 0 ⇒ final_revision > plan_revision`, `changed == 0 ⇒ final_revision >= plan_revision`) completely untouched (**0 LOC**).

---

### 3.3 `P3-3` — Evidence Dialogue Acceleration & Integrity Fixes

**Targets:** `src/read.rs:1581`, `skills/zt-evidence-dialogue/scripts/dialogue.mjs`, `zt_econ_swarm_commands.py:1177–1440`.

#### 1. Additive `level` on Model rows in `export_titles` (`R2`, ~15 LOC in `src/read.rs`)
- `src/archive.rs:265` schema-enforces `CHECK(model_level IS NULL OR (card_type = 'model' AND model_facet IS NULL))`, and `src/ops.rs:3354` (`card.facet.as_ref()?`) guarantees that `model_level == 'empirical' ⇒ model_facet IS NULL ⇒ get_tree.head IS NULL`.
- Select `c.model_level` in `src/read.rs::titles()` and emit `"level"` **only when `card_type == "model"`** (including `null` for un-leveled models, avoiding ~160k unnecessary `null` fields on non-model rows). Verified no existing `export_titles` test forbids an additive field.
- In `dialogue.mjs::surveyCorpus`: replace 126 sequential `get_tree` calls with ONE `export_titles({zone: "literature"})` (both workspaces!). Discover all `2,764` Findings (`type === 'finding'`) and all `165` empirical heads (`type === 'model' && !facet && level === 'empirical'`) across the exact `73` empirical trees, then call `get_tree_models` ONLY for those 73 trees!
- **Compatibility guard:** If any Model row lacks the `"level"` property (`!Object.hasOwn(row, 'level')`), fall back cleanly to the existing `list_trees` + `get_tree` path (never silently discovering 0 empirical models on an older server). Preserve tree order, within-tree order, both workspaces, `--book` all-head mode, pair numbering, and `survey_id`.

#### 2. Local 0-Link Verification + Single Batched `check --heads` for Positive Heads (`R3`)
- **Why:** In our 20-paper batch, 29 of 30 heads had `links === 0 && written === 0` — zero archive cards were edited! Zero downstream scripts read `second/pairs.json`.
- **For 0-link heads (`applied.links.length === 0 && applied.written.length === 0`):** Perform local verification with **0 archive RPCs**:
  1. Read `applied.json` directly (never using `readApplied()`'s silent missing-file fallback for a nonempty surveyed head).
  2. Assert strict persisted schema (note: `applied.json.errors` is an **array** `failures`, whereas CLI stdout `errors` is an integer `failures.length || unverified.size` at `dialogue.mjs:591–595`!):
     ```javascript
     applied.head === head &&
     Array.isArray(applied.errors) && applied.errors.length === 0 &&
     Array.isArray(applied.unverified) && applied.unverified.length === 0 &&
     !applied.verification_error &&
     Array.isArray(applied.links) && applied.links.length === 0 &&
     Array.isArray(applied.written) && applied.written.length === 0
     ```
  3. Load `judgedKeys(readJudged(judgedPath))` once and assert `unjudged(pairs, keys).length === 0` — closing `P3A-09` (the pre-existing bug where `dialogue.mjs check` never verified that negative verdicts were durably persisted!).
- **For positive-link heads (`applied.links.length > 0`):** Run **one** batched `node dialogue.mjs check --heads <h1,h2,...> --out <temp_dir> --json` per archive environment (reusing `surveyBatch`'s existing `swarmSlug` + temp-dir installation pattern — no new `--manifest` schema!). Inside `checkBatch`:
  1. One `withRevision` read checks all applied endpoints + builds one shared `surveyCorpus`.
  2. After the revision-fenced read succeeds (never inside the retryable callback!), write each head's `second/` output, verify `broken === 0`, `missing_links === 0`, `proposed_again === 0`, AND verify `unjudged(originalPairs, keys).length === 0`.

#### 3. Actual-Write `term-relink` Accounting + Pre-Write Crash-Recovery Marker (`A7` / `P3A-04` / `P3A-05`)
- Remove the unconditional `touched_books.add(key)` and the silent `except Exception: pass` around `applied.json` at `zt_econ_swarm_commands.py:1408–1418`.
- **Pre-write crash safety:** `dialogue.mjs:545` commits `edit_card` *before* writing `applied.json` at line 591. Therefore, for any head with `same_true_count > 0`, `cmd_post_dialogue_apply` MUST follow this sequence:
  1. Persist `pending_relink_books` (potential carrier books from `lint["same_true_winners"]` + any previously unresolved `pending_relink_books`) to `<post_dir>/dialogue_pending_relink.json` **BEFORE** invoking `dialogue.mjs apply`.
  2. Run `dialogue.mjs apply`, then strictly parse `applied.json` and assert `len(applied["written"]) == j_a["written"]`.
  3. Narrow this head's newly added pending books strictly to actual owning books of `applied["written"]` (merging with any still-unrelinked books from an earlier crashed run).
  4. Run `_zt_term_relink_and_verify` ONLY on `pending_relink_books`, and remove each book from `dialogue_pending_relink.json` only after its relink + `-PlanOnly` convergence succeeds.
  5. On an interrupted run where `applied.json` is missing/partial, the pre-write pending marker ensures the next retry still relinks/verifies the affected books even if the retry observes `written == 0`.

---

### 3.4 `P3-4` — Eliminating the 12-Book Bridge Sibling `partial` Cascade

**Targets:** `tools/zt-digest/src/bridge/apply.rs` (`selection_states`, `apply_selected`, `verify`, `revalidate_verified`, `with_bridge_line`), reusing `tools/zt-digest/src/bridge/answer.rs::kind_of`.

**Design principle (`R1`):** Relax target freshness using **append-only structural reconstruction** (zero cross-book sibling report/journal CLI plumbing!). Keep **carriers strict** in Phase 3A (no carrier rebase).

#### Exact `compatible_target` Predicate
Given `baseline_snapshot` (from the last verified attempt's `intended_body`/`intended_book` if one exists on that endpoint, else the immutable report snapshot) and live `current_card`:

1. **Exact identity & metadata (strict):** `address`, non-null `card_id` (legacy reports without `card_id` stay strict!), `workspace`, `tree`, `kind`, `type`, `facet`, `emphasis`, `level`, `form`, `title`, `book`, and `category` MUST all match identically.
2. **Exact `model_shape` with real evidence (`Trap A`):** If either side is a Model Card/part, require actual non-null `model` evidence on **both** sides before comparing `model_shape` (members + all 5 build-fault lists); if model evidence is absent on either side, fail closed to `stale`.
3. **Strict append-only reconstruction via `with_bridge_line`:**
   - Normalize line endings via `body_text`.
   - Find the exact insertion boundary on `baseline_body` matching `apply.rs:713–718`:
     ```rust
     let slot = baseline_body.find("\n\n**引入**").unwrap_or(baseline_body.len());
     ```
   - Require `current_body` to begin with `&baseline_body[..slot]` and end with `&baseline_body[slot..]` (with strictly non-empty inserted slice between them).
   - Parse the inserted slice as `\n\n`-separated paragraphs; require every inserted paragraph to:
     - Start with `"跨书关联："`, with remainder `sentence`;
     - Reject embedded `\r`/`\n` and non-plain Markdown/HTML constructs using existing `answer::NOT_PLAIN`;
     - Contain **exactly one** ordinary `[[target]]` link, preceded immediately by one of the **14 authoritative Bridge relation words** verified via `answer::kind_of` (`对应`/`类比`, `对照`/`区别`, `例示`/`印证`/`案例`, `放宽`/`推广`, `反驳`/`批评`, `依赖`/`基于`, `特例` — `bridge/answer.rs:22–33`);
     - Not point back to the proposed `carrier` (which `already_linked` already catches before freshness).
   - Verify exact round-trip reconstruction:
     ```rust
     let mut rebuilt = baseline_body.to_owned();
     for sentence in &validated_additions {
         rebuilt = with_bridge_line(&rebuilt, sentence);
     }
     rebuilt == current_body
     ```
   This guarantees zero deletion, zero rewriting, zero reordering of existing paragraphs (including duplicates), and byte-identical non-Bridge prose.

#### Lifecycle & Verification Consistency (`A8`, `Trap B`)
- **`selection_states`:** Keep `already_linked` bidirectional check (lines `243–260`) unchanged. Keep `carrier` strict (`actual[carrier].fingerprint == expected_fingerprint`). For `target`, accept exact fingerprint match OR `compatible_target(...)`.
- **`apply_selected`:** When preparing a new attempt, record `"target_fingerprints": { "<target>": "<exact observed sha256>" }` alongside `target_ids` and `model_before` (backward-compatible optional attempt field; immutable `proposals.json` and `report_id` untouched).
- **Resumed `prepared` attempt (`Trap B`):** If an unwritten `prepared` attempt is resumed and any target's live fingerprint differs from its saved `target_fingerprints`, abandon and rebuild the unwritten attempt (subject to `compatible_target`) rather than writing and failing `verify()`. Never rebase an already-written (`written_unverified`) or ambiguous attempt.
- **`verify()` (`bridge/apply.rs:316–320`):** Check target fingerprint in exact precedence order:
  1. Confirmed same-batch intended fingerprint (`confirmed.get(&target_at)`),
  2. Saved preparation-time observed fingerprint (`attempt["target_fingerprints"].get(&target_at)`),
  3. Legacy `expected_fingerprint(&snapshot, attempts)`.
  Fail closed if the target mutates *during* the write batch itself.
- **`revalidate_verified` (`bridge/apply.rs:120`):** Strengthen to verify stored `card_id` for both carrier and target whenever the report/attempt provides `card_id` (closing `P3A-10`: preventing deleted-and-recreated cards at the same address from preserving a stale `verified` outcome).

---

### 3.5 `P3-5` — Mandatory Safety Fix & Minimal Timing

1. **Guard `tail-lists` root index edit (`zt_digest_swarm_core.py:7232`, `A10`):** Pass the observed `base` (`root_card["text"]`) or `base_fingerprint` + `card_id` on `edit_card` for `<book_key>` so a concurrent root edit cannot be silently overwritten.
2. **Coarse `ZT_TIMING=1` instrumentation (`R6`):** Reuse existing `tools/zt-digest/src/zt.rs:146::timing()` with 5 coarse labels (`audit.global`, `audit.book`, `audit.check`, `bridge.apply`, `dialogue.check`) — ~20 LOC, no custom telemetry framework.

---

## 4. Phase 3B — Profile-Gated Follow-Ups (Only If >60 s on 20 Books Post-3A)

Do **not** implement these until a copied-archive replay of Phase 3A measures the new timing distribution and proves an individual item still exceeds **60 s** on a 20-paper batch:

| ID | Candidate | Estimated Saving | Gate Condition |
|---|---|---:|---|
| `P3B-1` | `bridge/apply.rs:174::current_context` — derive endpoint summaries from `get_cards(view:"text")` instead of reading whole endpoint trees via `get_tree` (mirroring `bridge.rs::projection_context`) | `80–200 s` | Post-3A `step5d-bridge-apply` > `90 s` |
| `P3B-2` | `model-survey.mjs` onto `get_tree_models` + multi-head `imports.mjs check-plan` + combined `Stage::Final` + `skip_shared` in `zt-check` (never reusing `Stage::Restructure` as `Stage::Final`!) | `75–200 s` | Post-3A `post-triage` + `post-import` > `120 s` |
| `P3B-3` | `card.rs::invoke_scoped_audit_once` sharing the immutable Literature catalogue on identical revision | `40–110 s` | Post-3A `step4a` > `90 s` |
| `P3B-4` | `tools/zt-digest/src/model/context.rs::fetch_other_catalogue_trees` avoiding discarded Connection rows | `10–45 s` | Post-3A `models-start` cold catalogue > `60 s` |
| `P3B-5` | `src/mcp.rs:400` counting-writer size check & `src/read.rs::trees` (`list_trees`) grouped tally | `20–80 s` | Post-3A `export_titles` / `list_trees` still > `60 s` |

---

## 5. Antigravity ↔ GPT-6.3-Astra Adversarial Review Record

This design was forged through two full rounds of independent codebase verification (`E:\zet` HEAD `9307c026` + read-only `D:\zt\zt.sqlite3`) between Antigravity and **GPT-6.3-Astra** (`high` effort, `standard` tier).

### 5.1 Key Bugs & Algorithmic Catches Contributed by Astra (Accepted & Verified)

| ID | Astra Catch (Verified Against Repo) | Disposition |
|---|---|---|
| `A1` | Second `export_titles(literature)` call site in `tools/zt-digest/src/term_link/apply.rs:172` | **Accepted** (`P3-1D`) |
| `A2` | `list_hubs` empty check must be **two separate `EXISTS` probes** (`1 ms`), not a combined `OR` scan (`594 ms` warm / `11.2 s` cold) | **Accepted** (`P3-1B`) |
| `A3` | `list_broken_links` must reuse `src/term.rs::head_addresses` (preserving `Some("")` vs `None`) and document trusted-index boundary | **Accepted** (`P3-1A`) |
| `A4` | All 54,730 agent Connection Cards belong to `workspace.unattributed` (`book_of.rs:65–72`); blind exclusion corrupts `audit.json` | **Accepted** (`P3-1C`) |
| `A5` | Reject `P3-2` (cross-revision audit reuse): per-book fingerprint cannot guarantee global/inbound/bridge parity | **Accepted (Cut)** (`P3-2`) |
| `A6` | `LockView::read(&tx, Some(164k))` runs 822 queries (`tree_lock.rs:1316`) + `model.rs:446::address_order` allocates per comparison | **Accepted** (`P3-1E`) |
| `A7` | Dialogue bugs: `check()` skips negative-judgment proof, `applied.json` `except Exception: pass`, `applied.json.errors` is an array (not int), and pre-write crash-recovery relink marker is required | **Accepted** (`P3-3`) |
| `A8` | Bridge bugs: bare `without_bridge_lines` hides deletions/rewrites; 14 authoritative words in `bridge/answer.rs:22–33` (`例示/印证/案例`, `特例`, not `例证`/`特化`); `verify()` needs saved `target_fingerprints`; Trap A (require real model evidence) & Trap B (revalidate resumed `prepared` attempts); `revalidate_verified` needs `card_id`; keep carriers strict | **Accepted** (`P3-4`) |
| `A9` | `bridge/apply.rs:174::current_context` reads whole endpoint trees twice per apply | **Accepted** (`P3B-1`) |
| `A10` | `cmd_tail_lists` root `edit_card` (`zt_digest_swarm_core.py:7232`) has no base/fingerprint guard | **Accepted** (`P3-5`) |
| `A11` | `model-survey.mjs:67` spawns per-head subprocesses via `zt.mjs`; `--post-triage-all` runs `Stage::Restructure` (not `Stage::Final`) | **Accepted** (`P3B-2`) |

### 5.2 Over-Design & Over-Defining Designs Explicitly Refuted by Antigravity (`R1–R7`, All Accepted by Astra in Round 2)

| ID | Astra Round 1 Proposal (Refuted) | Why It Was Over-Design / Over-Defining | Converged Lean Alternative |
|---|---|---|---|
| `R1` | **Bridge Condition 4:** Cross-book sibling report/journal provenance plumbing into `zt-digest bridge -Step apply` (`+70–140 LOC`, new multi-book CLI surface) | `bridge-apply` never edits targets; passing 19 sibling staging paths breaks single-book CLI isolation and partial retries | Append-only structural reconstruction via `with_bridge_line` + `answer::kind_of` + `NOT_PLAIN` + exact `card_id`/metadata/`model_shape` (0 new CLI flags) |
| `R2` | **Bespoke `export_titles({projection: "evidence"})` server mode** (`+90–160 LOC` in `src/mcp.rs`/`src/read.rs`) | `cards.model_level` is already schema-enforced (`archive.rs:265`, `ops.rs:3354`); inventing a skill-specific projection sub-protocol bloats `zt` | Emit `"level"` on Model rows in `export_titles` (~15 LOC) + safe fallback on older servers |
| `R3` | **Dialogue `check --manifest <file>` JSON schema + full-archive `surveyCorpus` on 0-link heads** (`+130–230 LOC`) | `surveyBatch` already routes per-book dirs via `--heads` + `swarmSlug`; 0-link heads edited 0 cards and nothing reads `second/pairs.json` | Local journal verification (`0` archive RPCs) for 0-link heads + single `check --heads` batch for positive heads only |
| `R4` | **Sprawling 9-field audit overlay cache (`330–600 LOC`) + extra `lock_generation` cache key** | Lock writes already call `link_index::bump_revision` (`tree_lock.rs:1997, 2053, 2078, 3767`); mutating 164k rows via `.take()` is unnecessary | Single 1-slot `Option<Arc<GlobalAuditSnapshot>>` keyed by `(identity, revision, check_contract, scope)` + borrowed `Vec<&Value>` over sparse per-book replacements |
| `R5` | **PowerShell batch driver hosting (`P3-5B`, `+120–250 LOC`)** | Refactoring legacy PowerShell state machines into re-entrant functions with manual state-reset is brittle for an unmeasured `35–90 s` | **Cut completely.** If Step 4b remains >60 s post-3A, replace directly with native `zt-digest` calls |
| `R6` | **25-field structured telemetry schema (`§10.1`, `+80–140 LOC` as Order 0 prerequisite)** | `tools/zt-digest/src/zt.rs:146` already ships `ZT_TIMING=1` | Reuse `ZT_TIMING=1` with 5 coarse phase timers (~20 LOC) |
| `R7` | **Building speculative P1/P2 items up front** (MCP counting writer, `list_trees` grouped rewrite, `bridge` endpoint rewrite, `card.rs` cache) | Unmeasured residual share after Phase 3A cuts ~45–60 min | Strict **Phase 3A → copied-archive profile → Phase 3B (>60 s materiality gate)** |

### 5.3 Explicit Cut-List (What NOT to Build)

- Cross-revision audit dependency manifests / per-tree revision schema (`P3-2`)
- Persistent cross-process audit cache or new background daemons
- Materialized orphan table or persistent structure-classification/FTS columns
- General Bridge carrier-rebase engine (defer unless live runs show carrier interference)
- Bare `without_bridge_lines` equality (conceals deletions/rewrites)
- Cross-book sibling-journal CLI plumbing into `bridge -Step apply` (`R1`)
- Bespoke `export_titles({projection: "evidence"})` sub-protocol (`R2`)
- `dialogue.mjs check --manifest` schema (`R3`)
- PowerShell function-hosting batch driver (`R5`)
- Streaming MCP protocol, raising global MCP reply limits, or parallel archive writes
- Blind Connection-Card exclusion from audits (`A4`)

---

## 6. Implementation Order & Verification Plan

### 6.1 Phase 3A Implementation Order (~650–1,000 Production LOC)

| Step | Work Item | Files | Est. LOC | Risk |
|---:|---|---|---:|---|
| 1 | `P3-1B`: `list_hubs` dual `EXISTS` empty fast path | `src/read.rs` | 35–60 | Low |
| 2 | `P3-1D`: Book-scoped `term-link` title export (plan + apply) | `tools/zt-digest/src/term_link.rs`, `term_link/apply.rs` | 40–75 | Low |
| 3 | `P3-1E`: `LockView::read(&tx, None)` + cached `address_order` sort keys + additive Model `level` in `export_titles` | `src/read.rs`, `src/model.rs` | 55–105 | Low |
| 4 | `P3-1A`: `list_broken_links` candidate-first resolution | `src/read.rs` | 100–160 | Medium |
| 5 | `P3-1C`: `book_structure_candidates` 3× unary `+`, single-scan `cited+term`, `include_workspace_facts`, 1-slot `GlobalAuditSnapshot` | `src/read.rs`, `src/mcp.rs`, `tools/zt-digest/src/audit.rs`, `batch_runner.rs` | 200–320 | Medium |
| 6 | `P3-3`: Dialogue `level`-based `surveyCorpus`, local 0-link check, `check --heads` batch, actual-write relink + pre-write recovery marker | `skills/zt-evidence-dialogue/scripts/dialogue.mjs`, `zt_econ_swarm_commands.py` | 160–260 | Medium |
| 7 | `P3-4`: Bridge target append-only compatibility (`with_bridge_line` + `answer::kind_of`), `target_fingerprints` in `verify()`, Trap A/B, `card_id` in `revalidate_verified` | `tools/zt-digest/src/bridge/apply.rs` | 130–200 | Medium |
| 8 | `P3-5`: Guard `tail-lists` root `edit_card` + 5 coarse `ZT_TIMING=1` timers | `zt_digest_swarm_core.py`, `tools/zt-digest/src/audit.rs` | 30–50 | Low |

### 6.2 Mandatory Parity & Regression Verification

1. **SQLite planner verification on bundled SQLite 3.46.0:** Assert via `EXPLAIN QUERY PLAN` inside a Rust test that `book_structure_candidates` uses `cards` location range index (zero `AUTOMATIC PARTIAL COVERING INDEX`) and returns exact ordered parity.
2. **Differential parity suites on a copied snapshot of `D:\zt\zt.sqlite3`:**
   - `list_broken_links`: byte-identical ordered occurrences, reasons, labels, lines, and `missing_mounts` across `None`, `Agent`, and `Human`.
   - `list_hubs`: byte-identical output across `Agent` (empty fast path), `Human` (3 Topic trees), `None`, and `get_hub(at)`.
   - `export_titles`: identical order, counts, Lock decorations, and additive `level` on Model rows only; verify older-server fallback in `dialogue.mjs`.
   - Scoped `audit`: identical `audit.json` semantic fields and deterministic sidecars (`audit-faults.txt`, `audit-cards.json`, `audit-addresses.txt`) with cache cold vs. warm; forced cache invalidation on revision bump, lock/unlock, policy change, and archive identity swap.
   - `term-link`: identical plans, edits, errors (Topic key, human tree, missing key, `_` key), and convergence.
3. **Bridge target & recovery fixtures:** Cover all 16 failure/recovery scenarios — 1 and N sibling additions, rewritten old Bridge (rejected), deleted duplicate Bridge (rejected), Model card `**引入**` slot, target-also-carrier in same batch, mutual carrier cycle, resumed `prepared` attempt after new target addition (`Trap B`), deleted-and-recreated card at same address (`revalidate_verified`), missing model evidence (`Trap A`), locked card, `already_linked` reverse pair, and new model closure fault.
4. **Dialogue recovery & parity fixtures:** Identical `pairs.json` / `survey_id` / message contents; 0-link local check failing closed on missing `judged-*.jsonl` entry or non-empty `applied.json.errors` array; simulated crash between `edit_card` and `applied.json` proving the pre-write `dialogue_pending_relink.json` marker forces relink on retry.
5. **Copied-archive end-to-end timing replay:** Replay steady-revision 20-book `step5a-start`, `step5d-bridge-apply`, `step5d-term-link`, `step6-plan`, `step6-finish`, `tail-lists`, `post-dialogue-start`, `post-dialogue-apply`, and `post-report` on a copied archive (`ZT_TIMING=1`) and decide Phase 3B strictly against the `> 60 s` per-item materiality gate.
