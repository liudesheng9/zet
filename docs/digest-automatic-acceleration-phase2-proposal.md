# ZET Automatic Digest Pipeline — Phase 2 (Post-D8) Acceleration Proposal & Detailed Design

Owner: Xingtong Chen

**Status:** Proposal & Detailed Design (Read-Only Forensic Audit & Adversarial Overdesign Review Completed; Ready for Implementation)  
**Empirical Baseline:** 10-paper `/zt-econ-digest-swarm` mass digest batch (`spence1973job`, `autor2003skill`, `acemoglu2005institutions`, `acemoglu2011skills`, `katz1992changes`, `acemoglu2002reversal`, `card1999causal`, `bloom2007measuring`, `cunha2007technology`, `acemoglu2018race`; **4,745** new Cards, **49** models, **771** terms, **439** verified current-journal bridges) into live archive `D:\zt` (**154,450** total Cards, **1,496.47 MiB** `zt.sqlite3` at revision `347361`; `zt 0.81.0`, `zt-digest 0.68.3`, `zt-check 0.25.2`, HEAD `4fdaf34c`, post-D1–D8 commit `18549341`).  
**Audit Provenance:** Live batch telemetry, SQLite profiling, initial 6-pillar architectural diagnosis, and 8-point overdesign refutation (`R1–R8`) by Antigravity; independent deep codebase, SQLite `EXPLAIN QUERY PLAN` / `dbstat`, staging ledger, and bug audit plus collaborative R1–R8 convergence round by **GPT-6.3-Astra** (Codex, `high` reasoning effort, standard tier, `ASTRA_SESSION=01a28f32-e3dc-7160-8807-0f0c3b604de5`). Every cited file, line number, and query plan was verified against HEAD `4fdaf34c` with zero archive or workspace mutations.

---

## 1. Executive Summary

Phase 1 (`18549341`, D1–D8; see [digest-automatic-acceleration-proposal.md](file:///E:/zet/docs/digest-automatic-acceleration-proposal.md)) eliminated major single-book math bottlenecks (`zt status --quick`, book-local `figures -Apply`, native `math-settle`, batched `models:fill`, `get_tree_models`, and D7 `CompactRelatedness`).

However, running a **10-book mass Econ digest** on the now-grown **154,450-Card / 1.5 GB** archive exposed a second wave of severe non-LLM ("automatic") bottlenecks:
- **308.7 minutes (5.15 hours)** of automatic background commands across Steps 0–7b (46 tasks), **plus ~61.9 minutes** reconstructed from Step 7c `post-dialogue:start` survey timestamps (**~371 minutes / 6.18 hours total** of local CPU/I/O/RPC churn!).
- A **~5.5 GB per-process RAM spike** triggering a live Rust OOM crash (`memory allocation of 4194304 bytes failed`) in `zt-digest skeleton -Step plan` (`task-4562`).
- **Four confirmed P0 integrity/concurrency/reliability defects** (including a Bridge TOCTOU lost-update race, 4 historical Bridge provenance SHA-256 mismatches after renewal, unguarded skeleton/Node edits, and the 5.5 GB audit OOM) plus **18 P1/P2 bugs**.

### The Core Structural Diagnosis

Both our profiling and GPT-6.3-Astra's independent forensic audit converge on one overarching pathology: **as the archive crossed 154k Cards (including 54,730 Connection `~` original-text Cards and 69,935 issued handles) and workloads shifted to 10-book batches, local per-book operations repeatedly trigger archive-wide SQLite scans, archive-wide JSON transfers, and redundant per-book corpus rebuilds.**

Seven specific root causes drive >85% of the ~371 minutes:

1. **Two hidden full-identity SQLite scans on every read (`~1.5 s` wasted per read!):**
   - `coord::aliases(conn)` ([src/coord.rs:1293–1307](file:///E:/zet/src/coord.rs#L1293-L1307)) scans all ~154,450 live `card_identity` rows × 69,935 `card_handles` × `cards` on **every** `Scope::new()` (`get_card`, `get_model`, `get_tree_models`, `get_tree`, `hub_read`), burning **`815–989 ms` per call to return `0 rows`**!
   - `MATCHED_LINK_TARGETS` inside `incoming_many()` ([src/read.rs:608–626, 1747–1769](file:///E:/zet/src/read.rs#L608-L626)) lets SQLite reorder the join into a second full scan of `card_identity_live_address` — changing one `JOIN` to `CROSS JOIN` cut a live single-head probe from **`618.14 ms` → `0.33 ms` (1,870× speedup)**!
2. **Whole-archive `audit::run()` + 5.5 GB RAM + 20× redundant Skeleton audits (`~82 min`):** Single-book `audit::run(-CitationKey <book>)` ([audit.rs:475–518](file:///E:/zet/tools/zt-digest/src/audit.rs#L475-L518)) fetches full bodies of **all 154,450 Cards** (349.90 MiB UTF-8 text + duplicated `text`/`body` JSON), clones all 154,442 `serde_json::Value` DOMs in RAM (~5.5 GB → OOM), writes a **44 MB** `audit-sources.json` (154,450 rows per book!), and the coordinator passes stale `-Audit organize/audit/audit.json` in three places ([zt_digest_swarm_core.py:5665, 5947, 5982](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py)), forcing **20 consecutive full-archive audits** for 10 skeletons that do not even need an audit!
3. **Bridge $O(SN)$ / $O(UN + \sum H_t^2)$ + 4,782 `get_card`s + whole-book `partial` cascades (`82.3 min`):** 14 Bridge plans read `109 × 14 = 1,526` trees (`1,396,080` summaries), rebuilt `Relatedness` 14 times, executed quadratic inner loops (`allowed`, `hits.contains`, `counts.find`), fired **4,782** individual `get_card` RPCs, and re-planned/re-judged 4 entire books because **19 proposals across 11 targets** had intervening additive cross-book Bridge writes.
4. **Step 2/3/4 hidden N+1, quadratic, and uncached loops (`96.4 min`):**
   - `digest:finish` (21.5 min): 165 sequential commits invalidate `ArchiveCheckCache` 165 times, calling global `export_titles({})` (154k rows) on every group — **even though Literature notes already have Rule I6 disabled** ([policy.rs:308–320](file:///E:/zet/tools/zt-check/src/policy.rs#L308-L320))!
   - `events:start` + `findings:start` (21.3 min): `event/layer.rs:484–488` has a helper named `get_cards()` that calls **1,861 individual `get_card` RPCs** (`824 + 1,037`) just to read `type` and `title`!
   - `models:brief` (~12 min): `model/context.rs:902–931` (`block_catalogue()`) scans the entire archive row vector once per external model head ($O(HN) \approx 1{,}786 \times 154{,}450$ per book!).
   - `findings:finish` (9.6 min): invokes uncached `check.run(zt)` across 165 groups spanning only 10 distinct revisions.
   - `prepare-link` (`step4b-start`): built **10 byte-identical `cards-all.md`** files (10.1 MB each) and rebuilt the Literature relatedness corpus 10 times.
5. **Two archive-wide Term SQL scans (`src/term.rs:451–459, 712–732`):** Subtree selection (`COALESCE(location, citation_key) = ?3` defeats indexes: **`455.67 ms` → `3.92 ms`**) and Term-link grouping (groups all 528,102 Term links globally before filtering in Rust: **`1,881 ms` → `9.47 ms`**).
6. **Step 7c `dialogue.mjs` 11× whole-archive survey explosion (`~61.9 min`):** Re-reads all 106 Literature trees and all ~135 empirical models via individual `get_model` calls **from scratch for every empirical head** (~1,166 tree reads + ~1,474 `get_model` reads just to generate **26 candidate pairs**!), while Step 7a fires **195** separate `zt-check` invocations across 39 heads.
7. **After refuting 8 overdesigns from Astra's initial draft (`R1–R8`, §5)** — cutting a new `handle_aliases` table + trigger suite, an 8-track cross-revision delta cache, a bespoke columnar CSR/Aho-Corasick Bridge engine, an 8-state additive-rebase engine, a two-table `applied_ops_v2` content-addressed dedup store, a cursor-streaming MCP protocol, a Windows memory admission scheduler, a JSONL logger/daemon supervisor, and a Rust `DialogueCorpus` rewrite — we retain **100% of the speedup and safety with a fraction of the code**.

### Projected Impact (Engineering Budgets, Pending Copied-Archive Benchmarks)

| Metric | Measured Baseline (10 Econ Books, 154k Cards) | **Phase 2 Lean Target (154k Cards)** | **Phase 2 Target at 500k Cards** |
|---|---:|---:|---:|
| Steps 0–7b automatic work (original 46-task boundary) | **308.7 min (5.15 h)** | **45–75 min (~4.1×–6.9× faster)** | ≤120–150 min |
| Step 7c `post-dialogue:start` (11 empirical surveys) | **~61.9 min** | **1–3 min (~20×–60× faster)** | ≤5–15 min |
| **Combined Steps 0–7c automatic work** | **~370.6 min (6.18 h)** | **~46–78 min (~4.8×–8.0× faster)** | **≤130–165 min** |
| Bridge combined (`start` + `apply` + renewals) | **82.3 min** | **6–14 min** | ≤25 min |
| `events:start` + `findings:start` + `models:brief` | **33.9 min** | **1.5–4 min** | ≤8 min |
| `verify-skeleton` + `step5b-finish` | **24.3 min** | **0.5–2 min** | ≤4 min |
| Step 6 (`step6-plan` + `step6-finish` + `verify`) | **28.7 min** | **4–8 min** | ≤15 min |
| Peak per-process Skeleton / Audit RAM | **~5.5 GB (OOM crash)** | **≤128 MiB (skeleton) / ≤512 MiB (audit)** | ≤256 MiB / ≤768 MiB |
| `coord::aliases()` (0 aliases) & `incoming_many()` (1 head) | **~950 ms / 618 ms** | **<0.1 ms / <1 ms** | <0.1 ms / <2 ms |

---

## 2. Empirical Baseline & Forensic Time Attribution

### 2.1 Live Archive Storage Profile (`D:\zt\zt.sqlite3` = 1,496.47 MiB, rev `347361`)

Measured read-only via SQLite `dbstat` and `length(CAST(col AS BLOB))` (correcting character-count vs UTF-8 byte-size differences):

| Table / Population | Rows | Physical (`dbstat`) / UTF-8 Payload | Key Architectural Note |
|---|---:|---:|---|
| `cards` (all) | **154,450** | **467.57 MiB** (`349.90 MiB` UTF-8 `text`) | 106 Literature + 3 Topic + 24 Connection trees (`133` total) |
| — Literature + roots (non-`~`) | **99,713** | ~302.9 MiB UTF-8 `text` | Active digest/Bridge/Link corpus |
| — Connection / original-text (`~`) | **54,730** | `46.98 MiB` UTF-8 `text` | 35.4% of all rows; 23 inbound + 56 outbound cross-boundary links |
| `applied_ops` + PK index | **343,298** | **622.70 MiB** (`484.14 MiB` `result_json`) | 41.6% of DB (`warnings` 102.8M, `moved` 97.8M, `plan` 97.4M, `check` 46.1M) |
| `links` + PK + `links_by_target` | **852,761** | **161.78 MiB** | `links` 68.18M + `links_by_target` 58.72M + PK 34.88M |
| `card_identity` | **173,083** | ~28.3 MiB payload | 154,450 live + 18,633 retired; scanned in full by `coord::aliases()` & `incoming_many()` |
| `card_handles` | **69,935** | ~6.7 MiB payload | 54,730 live + 15,205 retired; **0 promoted aliases!** |
| `coordinates` / `retired_coordinates` | **188,873 / 22,626** | ~27.9 MiB payload | Multi-coordinate filing graph |

### 2.2 Measured Automatic Wall-Clock Tasks (10-Book Econ Batch)

| Rank | Stage / Task Family | Task IDs | Measured Wall Time | Share of 308.7m | Verified Root Drivers |
|---:|---|---|---:|---:|---|
| 1 | `step5c-finish` (~10s) + `step5d-bridge-start` | `task-4742` | **37m18s** (2,238s) | 12.1% | 10 × 109 `get_tree` (`coord::aliases`), 10× `Relatedness`, $O(SN)$/$O(UN+\sum H^2)$, 3,310 `get_card`s |
| 2 | `events:start` + `findings:start` + `models:start/brief` | `task-846` | **33m53s** (2,033s) | 11.0% | 824+1,037 = **1,861** individual `get_card` RPCs (`660s+618s`) + $O(HN)$ `block_catalogue` (`~716s`) |
| 3 | `verify-skeleton` + `step5b-finish` | `task-4647` | **24m15s** (1,455s) | 7.9% | Stale `-Audit organize/audit/audit.json` forced **20×** full 154k-Card `audit::run()`! |
| 4 | `digest:finish` + `cards start` + `model-map:packet` | `task-769` | **24m03s** (1,443s) | 7.8% | 165 sequential commits → **165 distinct revisions** → 165× full `export_titles({})` (`1,292s`) |
| 5 | `step5a-start` (`organize` survey, 10 books) | `task-4475` | **21m18s** (1,278s) | 6.9% | 10 × full 154k-Card `audit::run()` (`1,060s` audit time) + 44 MB `audit-sources.json` × 10 |
| 6 | `step5d-bridge-apply` (10 books; 4 `partial`) | `task-4891` | **19m09s** (1,149s) | 6.2% | 3× `get_card` rounds per carrier/target (`current_context`, stale-base reread, verify) + sequential edits |
| 7 | `step6-finish` (`finalize-final`, `verify`, `tail-lists`) | `task-5134` | **16m49s** (1,009s) | 5.4% | 10 × full 154k-Card final audit (`668s`) at same rev `347319` as `step6-plan`! |
| 8 | `step6-plan` (10 books; **0** fix jobs emitted) | `task-5122` | **11m52s** (712s) | 3.8% | 10 × full 154k-Card scheduling audit (`673s`) |
| 9 | `step4a-finish` + `step4b-start` (`prepare-link` ×10) | `task-3596` | **10m21s** (621s) | 3.4% | 10× byte-identical `cards-all.md` (10.1 MB) + 10× `prepare-link` corpus fetch (`~405s`) |
| 10 | `digest:start` (10 books, 165 groups) | `task-487` | **9m43s** (583s) | 3.1% | Per-group `Relatedness` rebuild (`earlier.rs:364`) + cloned Literature catalogue (`536s`) |
| 11 | `findings:finish` (10 books, 520 findings) | `task-1187` | **9m33s** (573s) | 3.1% | Uncached `check.run(zt)` across 165 groups spanning only **10** revisions (`409s`) |
| 12 | `step4a-apply` (10 books, 70 jobs, 470 edited Cards) | `task-3490` | **8m50s** (530s) | 2.9% | Sequential per-Card writes + repeated reverse-link refreshes + post-apply scoped audits |
| 13 | `step5a-notes-finish` (3 books, **exit=1 OOM**) | `task-4562` | **7m50s** (470s) | 2.5% | Concurrent `skeleton` audits peaked at **~5.5 GB RAM each** → Rust OOM `4194304 bytes failed` |
| 14 | `post-triage` (Step 7a, 10 books, 39 heads) | `task-5148` | **7m43s** (463s) | 2.5% | `model-survey.mjs` per-model reads + **195** separate `zt-check` invocations (5/head) |
| 15 | 4 Sequential Bridge Renewals + `term-link` | `task-4904..5114` | **25m51s** (1,551s) | 8.4% | 4 full `bridge-r1` re-plans (`1,472` more `get_card`s) + applies for only **19** stale proposals |
| 16 | Other automatic commands (Step 0/1/3c/4b/7b) | 26 smaller tasks | **40m14s** (2,414s) | 13.0% | `models:close/explain/review-audit`, `step4b-finish`, `post-import:start` (2m41s), etc. |
| **Σ₁** | **Measured Steps 0–7b (46 tasks)** | — | **308m42s** (18,521s) | **100.0%** | — |
| **+7c** | **Step 7c `post-dialogue:start` (11 empirical surveys)** | `task-5195+` | **~61m51s** | — | Reconstructed by Astra from `pairs.json` timestamps (`15:54:34→16:51:22 UTC`); **583** large-ctx `get_model` calls (`1,062s`) for only **26** candidate pairs! |

### 2.3 Server-Side `D:\zt\zt.log` Telemetry (18-Hour Window)

- `read get_card` (logged `context_cards >= 200` only): `n = 1,342`, **`sum = 1,700.2 s` (28.3 min)**, **median `1,046 ms`**, p95 `2,451 ms`, max `4,248 ms`.
- `read get_model` (logged `>= 200` only): `n = 619`, **`sum = 1,173.2 s` (19.6 min)**, **median `1,691 ms`**, p95 `2,549 ms`, max `9,587 ms`.
- `read get_tree_models`: `n = 200`, **`sum = 372.9 s` (6.2 min)**, **median `1,596 ms`**, p95 `4,044 ms`, max `14,325 ms`.
- **11 `daemon abnormal exit` + `service restarted`** entries clustered between `2026-12-19 06:11:33–06:22:54 UTC` (preceding Step 2 digest claims; exact cause unproven because exit code / parent PID / Job Object metadata were not logged).
- **Torn log line** confirmed: `1797686192 read get_card: ... elapsed_ms=21591797686192` (non-atomic `writeln!` interleaving in `src/archive.rs:33–44`).

---

## 3. Deep Root-Cause Anatomy (Code-Verified Across All 6 Pillars)

### 3.1 Pillar 1 — Two Hidden Full-Identity SQLite Scans Inside `zt` Reads

1. **`coord::aliases(conn)` ([src/coord.rs:1293–1307](file:///E:/zet/src/coord.rs#L1293-L1307)):**
   ```sql
   SELECT h.handle, coalesce(c.location, c.citation_key) FROM card_handles h
      JOIN card_identity i ON i.card_id = h.card_id AND i.status = 'live'
      JOIN cards c ON c.row_id = i.card_row
    WHERE h.handle IS NOT coalesce(c.location, c.citation_key)
   ```
   - **Live EQP & timing:** `SCAN i USING INDEX card_identity_live_address` (154,450 live rows) → `SEARCH h` → `SEARCH c` = **`815–989 ms` per call** to return **`0 rows`** (all 54,730 live handles equal their current address; 15,205 retired; **0 promoted aliases**).
   - **Blast radius:** Called unconditionally in `Scope::new(conn)` ([src/read.rs:296–305](file:///E:/zet/src/read.rs#L296-L305)), taxing **every** `get_card`, `get_model`, `get_tree_models`, `get_tree`, `hub_read`, and `Snapshot::read`. (`get_cards(view: "text")` bypasses `Scope::new()` at `src/read.rs:1429–1446`.)
   - **Conservative wall-time attribution (Astra):** **25–45 minutes** of recoverable wall time across Steps 0–7b alone, plus a huge fraction of the 62-minute Step 7c dialogue survey.

2. **Newly Discovered by Astra — `MATCHED_LINK_TARGETS` Join Reordering in `incoming_many()` ([src/read.rs:608–626, 1747–1769](file:///E:/zet/src/read.rs#L608-L626)):**
   - The final `UNION` branch joins `target_rows r JOIN card_identity i ON i.card_row = r.card_row AND i.status = 'live' JOIN card_handles h ON h.card_id = i.card_id`.
   - SQLite's query planner reorders this join to **full-scan `card_identity_live_address`** (154,450 rows) even for a single model head!
   - **Live read-only verification (Astra):** Changing that single `JOIN` to `CROSS JOIN` (forcing `target_rows` as the outer loop):
     - Single head (`autor2003skill/3|b`): **`618.14 ms` → `0.33 ms` (1,870× speedup)**, identical 19 sources.
     - 890 locations (`acemoglu2011skills`): **`683.43 ms` → `16.24 ms` (42× speedup)**, identical 820 sources.
   - Because `context_with_cards` and `get_tree_models` call `incoming_many()` across multiple expansion waves (`src/read.rs:654–667, 964–1001`), fixing both `coord::aliases()` and `incoming_many()` cuts ordinary `get_model` / `get_card` latency by **~1.5–2.0 seconds per call**!

### 3.2 Pillar 2 — Whole-Archive `audit::run()` (5.5 GB RAM OOM) & 20× Redundant Skeleton Audits

1. **Why single-book `audit` takes ~70–120s and peaks at ~5.5 GB RAM ([audit.rs:475–549](file:///E:/zet/tools/zt-digest/src/audit.rs#L475-L549)):**
   - Even with `-CitationKey spence1973job` (108 Cards), `audit::run()` calls `read_title_trees(zt)` (all 133 trees / 154,450 rows), then `zt.cards(&addresses, "text")` over **all 154,450 addresses** (transferring 349.90 MiB UTF-8 text + duplicated `text` & `body` JSON fields, including 54,730 `~` Connection Cards!), then **clones all 154,442 `serde_json::Value` DOMs** (`audit.rs:517`: `cards = graph_cards.iter().filter(...).cloned().collect()`), and **only afterwards** slices down to the requested book (`audit.rs:536`).
   - Additionally, [audit/measures.rs:271–296](file:///E:/zet/tools/zt-digest/src/audit/measures.rs#L271-L296) enumerates `f.graph` (all 154,450 Cards) to pretty-print a **44.07 MiB `audit-sources.json`** on disk for every single book (and mixes global direct attribution with scoped model-derived attribution — **BUG P2A-09**!).
   - Across this 10-book run, four surviving audit families alone (`step5a-start` 1,060s, `skeleton` 673s × 2, `step6-plan` 673s, `step6-finish` 668s) burned **>62 minutes**, and concurrent `skeleton` audits triggered a **5.5 GB/process Rust OOM crash** (`task-4562`).
2. **Why `skeleton` ran 20+ redundant audits ([skeleton.rs:89–167](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L89-L167), `zt_digest_swarm_core.py:5665, 5947, 5982`):**
   - `skeleton.rs` only needs manifest groups, anchor excerpts (first 600 UTF-16 units), the book's own models & events, root/structure Cards, and target-existence validation for the ~20–60 links cited in `skeleton.json`.
   - Yet `skeleton.rs` depends on `audit.json` (`usable_audit()` requires exact global `archive_revision`), and the coordinator explicitly passes stale `-Audit organize/audit/audit.json` (recorded at rev `346742`) into `skeleton -Step plan`, `verify-skeleton`, AND `step5b-finish` (while revisions advanced `346749..346767`), guaranteeing 100% cache misses and **20 full-archive audits** (`24m15s`)!
   - Also in Step 6: `step6-plan` (`673s`) and `step6-finish` (`668s`) both audited all 10 books at the **exact same revision `347319`** with `0` fixes!

### 3.3 Pillar 3 — Bridge Planning, Application, TOCTOU Race, & Provenance Breakage (`82.3 min`)

1. **Planning pathology ([bridge.rs:523–795](file:///E:/zet/tools/zt-digest/src/bridge.rs#L523-L795)):**
   - Default `list_trees` already excludes Connection trees ([src/read.rs:1687–1696](file:///E:/zet/src/read.rs#L1687-L1696)), so each Bridge plan read **109 trees / 99,720 summaries** (refuting our initial 133-tree assumption). Still, 14 plans (10 initial + 4 renewals) performed **1,526 `get_tree` calls** (each paying `coord::aliases`!), **1,396,080 summary reads**, **14 `Relatedness` rebuilds**, **4,782 individual full `get_card` calls** (`3,310` initial + `1,472` renewed), and wrote **~1,016 MiB** of `plan.json`/`proposals.json`.
   - Algorithmic defects inside `bridge.rs:643–708`:
     - $O(SN)$ eligibility loop (`60 × 99,720 ≈ 6M` iterations/book) rebuilding a `HashSet<String>` of ~60k cloned strings per source and scanning `target.links` arrays linearly.
     - $O(UN + \sum_t H_t^2)$ term loop scanning all 99,720 summaries per term with `Vec::contains(&at)` (`bridge.rs:694`) and `counts.iter_mut().find(...)` (`bridge.rs:702`).
2. **Cross-book `partial` cascade (4 books, `25m51s` wasted):**
   - Forensic verification across all 4 renewed books proved **all 19 stale proposals (across 11 distinct targets)** had a frozen target fingerprint matching the pre-edit fingerprint of an earlier book's verified Bridge write (`acemoglu2011skills`: 3, `katz1992changes`: 13, `acemoglu2002reversal`: 2, `card1999causal`: 1). Only 19 proposals were stale, yet the pipeline threw away and re-planned/re-judged **4 entire books** (240 sources)!
3. **Two P0 Integrity/Concurrency Bugs Discovered by Astra:**
   - **P0 TOCTOU Lost-Update Race (`P2A-01`, [bridge/apply.rs:420–482](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs#L420-L482)):** Builds `intended_body` from `ctx.cards` at line 420, then rereads **fresh raw Card text** at line 471 and supplies that brand-new text as `base` at line 480 — silently overwriting any concurrent edit committed between lines 420 and 471 (and burning a redundant third round of `get_card` RPCs!).
   - **P0 Historical Provenance Hash Mismatch (`P2A-02`, `zt_digest_swarm_core.py:6065–6078`):** Coordinator renames `bridge/` → `bridge-r1/` and writes the renewed report into `bridge/proposals.json`. On **all 4 renewed books**, historical `publication-completion-bridge-book-2.json` SHA-256 receipts now **fail hash verification** against `bridge/proposals.json` (they match `bridge-r1/proposals.json`), while `219` earlier verified pairs stay live in SQLite (`658` total live verified pairs vs `439` reported in current journals!).

### 3.4 Pillar 4 — Step 2, Step 3, and Step 4 Automatic Hotspots (`96.4 min`)

1. **`digest:start` (`task-487`, `9m43s`):** [ledger.rs:10158–10187](file:///E:/zet/tools/zt-digest/src/ledger.rs#L10158-L10187) clones the Literature catalogue on cache hits, and [earlier.rs:364–379](file:///E:/zet/tools/zt-digest/src/earlier.rs#L364-L379) reconstructs `Relatedness` (IDF, vectors, lookup maps) from scratch for **every single one of 165 groups**.
2. **`digest:finish` (`task-769`, `24m03s`, of which `1,292s` = digest completions):** 165 sequential group commits produced **165 distinct archive revisions**, causing 165 misses in `ArchiveCheckCache` ([zt-check/src/check.rs:1117–1194](file:///E:/zet/tools/zt-check/src/check.rs#L1117-L1194)), each executing a full-archive `export_titles({})` (~2.66s SQL + JSON over 154,450 rows). **Breakthrough discovery (Round 2):** [policy.rs:308–320](file:///E:/zet/tools/zt-check/src/policy.rs#L308-L320) and [core.rs:2329–2338, 2589–2601](file:///E:/zet/tools/zt-check/src/core.rs#L2329-L2338) **already disable Rule I6 for Literature notes** — so all 165 `export_titles({})` calls during `digest:finish` were building an I6 `TitleContext` that is never even evaluated!
3. **`events:start` + `findings:start` + `models:brief` (`task-846`, `33m53s`):**
   - `events:start` (`660s`) + `findings:start` (`618s`): [event/layer.rs:484–488](file:///E:/zet/tools/zt-digest/src/event/layer.rs#L484-L488) defines `pub fn get_cards(&mut self, addresses)` which actually fires **1,861 individual full `get_card` RPCs** (`824` events + `1,037` findings) via `model::read_calls`, only to read `type` and `title` (`event/layer.rs:648–665`)!
   - `models:brief` (`~716s`): [model/context.rs:902–931](file:///E:/zet/tools/zt-digest/src/model/context.rs#L902-L931) (`block_catalogue()`) runs a nested $O(HN)$ loop (`for head in rows { rows.iter().filter(...) }`) over **1,786 external model heads × 154,450 rows** per book (`64–77s` per book before the first brief)!
4. **`findings:finish` (`task-1187`, `9m33s`):** [ledger.rs:15648–15812](file:///E:/zet/tools/zt-digest/src/ledger.rs#L15648-L15812) calls uncached `check.run(zt)` across 165 groups spanning only **10 distinct archive revisions**.
5. **`step4a` + `step4b-start` (`task-3490` 8m50s + `task-3596` 10m21s):** `card.rs` already uses a scoped audit, but applies 470 edits sequentially (per-Card edit lock + reverse-link refresh); `step4b-start` invokes `prepare-link` ([prepare.rs:1243–1386](file:///E:/zet/tools/zt-digest/src/prepare.rs#L1243-L1386)) 10 separate times, producing **10 byte-identical `cards-all.md`** files (10,126,879 bytes each) and spending ~405s repeatedly fetching all Literature bodies and rebuilding the relatedness index.
6. **PowerShell `layer-steps.ps1` correction:** `$Page = 8` (`layer-steps.ps1:48`) is dead code (never referenced); the script already uses native start/finish batches, so PowerShell overhead is secondary to the Rust/SQL bottlenecks above.

### 3.5 Pillar 5 — Term SQL Scans, `applied_ops` Storage, Connection Trees, Daemon Exits, & Torn Logging

1. **Two Newly Discovered Term SQL Bugs ([src/term.rs:451–459, 712–732](file:///E:/zet/src/term.rs#L451-L459)):**
   - Term subtree selection uses `OR COALESCE(location, citation_key) = ?3`, preventing index usage and forcing a 154k-row full table scan: **`455.67 ms` → `3.92 ms` (116× faster)** using separate indexed predicates (`location = ?3 OR citation_key = ?3`).
   - Term occurrence fault check (`src/term.rs:714–731`) runs `SELECT source, target, COUNT(*) FROM links WHERE kind = 'term' GROUP BY source, target` across **all 528,102 Term links globally**, then filters to `is_tree_member(&source, tree)` in Rust! Pushing the source-tree prefix range into SQL cut `acemoglu2011skills` from **`1,881 ms` (528,102 rows) → `9.47 ms` (3,897 rows, 198× faster)** with verified identical output.
   - Additionally, empty agent-register discovery (`cards` scan) took `~600 ms` due to missing partial index on `(card_type, hub_level)`.
2. **`applied_ops` (`622.70 MiB` actual `dbstat`, 41.6% of DB):** Refutes our ~1 GB estimate and confirms **0 measured minutes of automatic runtime cost**. Replay in `batch.rs` & `connection.rs` depends on `identity_hash`, `address`, `card_id`, `parent_card_id`, `client_binding`, `after_fingerprint`, `owned_paragraph.text`, `draft_rewrites`, `plan_hash`, `archive_revision`, AND public replay tests (`batch.rs:2762–2765`) assert result equality including `warnings`. Therefore, arbitrary age-based pruning or field stripping is unsafe; compaction is cleanly **deferred** to optional offline maintenance.
3. **Daemon abnormal exits (11 events) & torn `zt.log`:** All 11 abnormal exits occurred at `06:11:33–06:22:54 UTC` (rev `340321`, before Step 2) with no matching Windows crash/OOM event logs; parent Job Object termination (`ZT_MCP_OWNED_JOB`, `src/main.rs:1063–1072`) remains a plausible lead requiring lightweight `parent_pid`/job logging. Torn log lines arise from multi-write `writeln!` in `src/archive.rs:33–44`.

### 3.6 Pillar 6 — Step 7 Post-Digest Scripts (`post-triage` 7m43s, `post-import` ~5m, `post-dialogue` ~61m51s)

1. **Step 7a (`post-triage`, 7m43s):** Calls `skills/zt-model-fold/scripts/model-survey.mjs` (per-model reads) and then spawns **5 separate `zt-check` invocations per head** (`settings`, `network`, `premises`, `restructure`, `skip-shared`) = **195** invocations across 39 heads, each independently re-reading overlapping model structures.
2. **Step 7b (`post-import`, ~5m):** Runs `imports.mjs check` and `plan` separately (re-reading every model), and `imports.mjs:309–310` constructs edits without passing raw `base` (**BUG P2A-03**).
3. **Step 7c (`post-dialogue:start`, `~61m51s`!):** For **each** of 11 empirical model heads, [dialogue.mjs:279–345](file:///E:/zet/skills/zt-evidence-dialogue/scripts/dialogue.mjs#L279-L345) reads all 106 Literature trees and all ~135 empirical models via individual `get_model` calls (~1,166 tree reads + ~1,474 `get_model` calls; `583` large-ctx logged = `1,062s`) just to emit **26 candidate pairs**! Plus write-path defects at `dialogue.mjs:373–442`: edits omit `base`, `zt.mjs:37–40` returns error strings while `failedAt` reads object properties, and positive judgments are persisted before post-write verification!

---

## 4. Verified Bugs, Races & Logical Inconsistencies Catalog

| ID | Priority | Location | Verified Defect & Evidence | Lean Fix (in §6) |
|---|---|---|---|---|
| **P2A-01** | **P0** | [bridge/apply.rs:420–482](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs#L420-L482) | **TOCTOU lost-update race:** Builds `intended_body` from `ctx.cards`, then rereads fresh `raw` text as `base` — silently overwriting intervening edits. | Bind `intended_body` and `base` / `base_fingerprint` to the **same** observed Card read via identified `apply_batch` (eliminating the extra reread too!). |
| **P2A-02** | **P0** | `zt_digest_swarm_core.py:6065–6078`, `bridge.rs:854` | **Historical provenance hash mismatch (4 books confirmed):** Renaming `bridge/` → `bridge-r1/` breaks SHA-256 verification of `publication-completion-bridge-book-2.json`. | Persist immutable per-report paths `bridge/reports/<report_id>/proposals.json` with a `current.json` pointer; never rename published report directories. |
| **P2A-03** | **P0** | [skeleton.rs:602–603](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L602-L603), `imports.mjs:309`, `dialogue.mjs:386` | **Unguarded read-modify-write edits:** Literature root edit in `skeleton.rs` and Node edits in `imports.mjs` / `dialogue.mjs` omit authored `base`. | Supply exact read `base` (or identified `base_fingerprint`) on every edit; fail closed on conflict. |
| **P2A-04** | **P0** | [audit.rs:475–549](file:///E:/zet/tools/zt-digest/src/audit.rs#L475-L549) | **5.5 GB RAM OOM crash (live `task-4562`):** Full-archive 154k-Card body fetch + full `Value` clone terminates concurrent `skeleton` / `audit` processes. | Decouple `skeleton` from `audit` (`P2-D3`) and scope `audit::run(-CitationKey)` (`P2-D4`). |
| **P2A-05** | **P1** | `bridge.rs:854–860`, `finalize.rs:1423–1444` | **Selected vs verified conflation:** Publication coverage counts selected IDs rather than newly/previously verified writes (`442` vs `439` vs `658` live). | Record distinct `selected`, `verified_new`, `verified_prior`, `already_linked`, and `unresolved` counts. |
| **P2A-06** | **P1** | `bridge.rs` renewal flow | **Renewal drops prior verified accounting:** 219 verified pairs from round 1 remained live in SQLite (`658` total) but disappeared from current journals. | Carry forward prior verified pair records across immutable report generations (`P2-D6`). |
| **P2A-07** | **P1** | `bridge.rs:523–760`, `bridge/apply.rs:104–150` | **Missing batch revision fence:** Planning and apply combine `list_trees`, `get_tree`, and `get_card` calls without verifying one constant revision. | Check `(archive_id, archive_revision)` consistency across batched reads; retry on drift. |
| **P2A-08** | **P1** | [bridge/apply.rs:126–149](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs#L126-L149) | **RPC failure misclassified as missing endpoint:** Fallback loop silently ignores failed `get_card`s, turning transport errors into `missing endpoint`. | Return explicit transport/RPC errors; never map failed reads to `missing`. |
| **P2A-09** | **P1** | [audit/measures.rs:131–160, 271–296](file:///E:/zet/tools/zt-digest/src/audit/measures.rs#L271-L296) | **Mixed global/scoped source attribution:** Emits 154,450 global rows while populating derived model evidence only from the scoped book's models. | Scope `audit-sources.json` to the audited book (with explicit `scope` field); emit global file only on global audits. |
| **P2A-10** | **P1** | [audit.rs:731–736, 1044](file:///E:/zet/tools/zt-digest/src/audit.rs#L731-L736) | **Unfenced sidecar writes:** Writes sidecars before final completeness/consistency checks complete. | Write sidecars atomically (temp + rename) only after consistency checks pass. |
| **P2A-11** | **P1** | [src/tree_lock.rs:1326](file:///E:/zet/src/tree_lock.rs#L1326) | **Read-side Lock error masking:** Lock-generation query errors can collapse into empty read-side Lock facts (DB write triggers still protect writes). | Propagate `Result` cleanly instead of defaulting to empty lock facts. |
| **P2A-12** | **P1** | [dialogue.mjs:405–442](file:///E:/zet/skills/zt-evidence-dialogue/scripts/dialogue.mjs#L405-L442) | **Premature judgment persistence & `withCorrespondence` skip mismatch:** Saves positive judgments before verifying persisted link in `**对应**`. | Reread and verify persisted correspondence links before recording positive judgments; align `withCorrespondence` with checker rules. |
| **P2A-13** | **P1** | [zt.mjs:32–40](file:///E:/zet/skills/zt-evidence-dialogue/scripts/zt.mjs#L32-L40), `dialogue.mjs:386` | **Broken error extraction (`failedAt`):** `writes()` returns error strings while `failedAt` inspects object properties; read helpers omit cardinality checks. | Return structured `{at, ok, error}` results and assert 1:1 response cardinality. |
| **P2A-14** | **P1** | [src/main.rs:1483, 1637](file:///E:/zet/src/main.rs#L1483) | **11 unexplained daemon abnormal exits:** Missing `parent_pid` and `ZT_MCP_OWNED_JOB` telemetry in exit/panic logs. | Add `parent_pid`, `ZT_MCP_OWNED_JOB`, and observed exit code to existing exit/panic logs (`P2-D10`). |
| **P2A-15** | **P1** | [src/archive.rs:33–44](file:///E:/zet/src/archive.rs#L33-L44) | **Torn concurrent `zt.log` writes:** Multi-write `writeln!` produced `elapsed_ms=21591797686192`. | Preformat single line buffer + `write_all()` guarded by a lightweight file lock (`P2-D10`). |
| **P2A-16** | **P1** | `src/mcp.rs:400–409, 483–490` | **256 MiB MCP reply ceiling risk** on global `export_titles({})` as archive grows toward 500k Cards. | Eliminated for routine digest checks by `P2-D4`/`P2-D8`; keep existing reply caps and measure at 500k. |
| **P2A-17** | **P2** | `zt_digest_swarm_core.py:5665, 5947, 5982` | **Stale audit nomination:** Always passes `organize/audit/audit.json` even when newer `skeleton/audit/audit.json` exists. | Remove all 3 stale `-Audit` nominations (`P2-D3`). |
| **P2A-18** | **P2** | [layer-steps.ps1:48](file:///E:/zet/scripts/book-digest/layer-steps.ps1#L48) | **Dead config `$Page = 8`:** Declared and never referenced. | Delete dead variable. |
| **P2A-19** | **P2** | [event/layer.rs:484–488](file:///E:/zet/tools/zt-digest/src/event/layer.rs#L484-L488) | **Misleading `get_cards()` helper:** Issues individual `get_card` RPCs one by one (1,861× in `task-846`). | Replace with batched `get_tree` / `get_cards(view: "text")` (`P2-D5`). |
| **P2A-20** | **P2** | `src/coord.rs:1293`, `src/read.rs:608` | **Two avoidable full-identity SQLite scans** (~950 ms + ~618 ms per call). | Partial index `live_handle_aliases` + `CROSS JOIN` (`P2-D1`). |
| **P2A-21** | **P2** | [src/term.rs:451–459, 712–732](file:///E:/zet/src/term.rs#L451-L459) | **Two avoidable full-table/global-link Term SQL scans** (`455 ms` + `1,881 ms`). | Indexed column split + SQL source-range pushdown (`P2-D2`). |
| **P2A-22** | **P2** | [bridge.rs:660–665](file:///E:/zet/tools/zt-digest/src/bridge.rs#L660-L665) | **Explicit `-Books` allow-list leak:** `if let Some(book)` admits unowned targets (`book == None`) even when an explicit target-book filter is given. | Require `target_book.is_some_and(|b| self.books.contains(b))` when `!self.books.is_empty()`. |

---

## 5. Critical Audit & Refutation of Astra 6.3 Overdesign (`R1–R8`)

GPT-6.3-Astra's forensic root-cause discovery and bug verification were extraordinary. However, its Round 1 architectural draft proposed several heavy frameworks anticipating hypothetical future bottlenecks. We pushed back point-by-point (`R1–R8`) in a second adversarial round (`ASTRA_SESSION=01a28f32-e3dc-7160-8807-0f0c3b604de5`). **Astra conceded all 8 overdesigns while rightly catching 4 subtle correctness constraints in our initial shortcuts** (noted explicitly below). The table records the final converged engineering decisions:

| # | Astra Round 1 Proposal | Critique Category | Why It Was Over-Engineered (and Any Valid Constraint Astra Defended) | **Final Converged Lean Design (§6)** |
|---|---|---|---|---|
| **R1** | Brand-new `handle_aliases` `WITHOUT ROWID` table + 3 FKs + trigger suite + bulk reconciliation framework (§3.4) | **Over-designing** | `card_handles` is already 1:1 per identity (`coord.rs:306–312`) and immutable (`425–428`), and `card_identity` already updates `last_address` / `status` via existing triggers (`399–415`). A whole derived table + 3 FKs + reconciliation loop duplicates existing identity tracking. | **1-column partial index on `card_identity`** (`is_handle_aliased INTEGER NOT NULL DEFAULT 0` + `CREATE INDEX live_handle_aliases ON card_identity(card_id, last_address) WHERE status = 'live' AND is_handle_aliased = 1`), maintained transactionally alongside existing address triggers/helpers, verified by `coord::check()` (`P2-D1`). |
| **R2** | 3-mode audit framework (`BookFacts` / `BookAudit` / `ArchiveBaseline`) + 9-field 8-track `dependency_manifest` cross-revision delta engine + `SkeletonInputs` cache envelope (§4.5, §10.4) | **Over-defining & over-designing** | `finalize.rs:409–428` has **zero requirement** for cross-revision cache advancement. Once `skeleton.rs` is decoupled from `audit.rs` (<0.5s) and single-book `audit` drops to ~3–5s, an 8-track delta engine is pure bug-surface bloat. | **Standalone `skeleton`** (scoped `get_tree` + anchor excerpts + cited-target check; remove all 3 stale `-Audit` passes) + **scoped `audit::run(-CitationKey)`** preserving exact `audit.rs:155–201` semantics + strict `(archive_id, archive_revision)` fencing (`P2-D3`, `P2-D4`). |
| **R3** | Bespoke columnar `BridgeCorpus` (dense IDs, CSR/CSC graphs, eligibility bitsets, timestamped counters) + custom Aho-Corasick multi-pattern automaton (§5.2) | **Over-designing** | D7 (`card/relatedness.rs:268–287, 395–410`) **already implements** compact sparse document vectors, postings, and reusable query scratch space! Plain `HashSet`/`HashMap` + pre-folded text already fixes all quadratic bottlenecks. *(Astra rightly noted: keep full summary corpus in TF-IDF IDF statistics so rankings stay bit-identical, and add a new multi-source flag since `-Books` is a target filter.)* | **Reuse D7 `CompactRelatedness` once per multi-book batch** + precomputed eligibility/adjacency `HashSet`/`HashMap` + pre-folded strings + chunked `get_cards` (`P2-D6`). Defer Aho-Corasick unless 500k benchmarks actually show term scan >1s. |
| **R4** | 8-state cumulative Bridge journal + general additive-operation rebasing engine (§5.4, §5.6) | **Over-designing** *(with valid correctness catch on our shortcut)* | **Astra rightly refuted our Option A shortcut** (`without_bridge_lines` at `bridge/apply.rs:589` strips *every* `跨书关联：` paragraph, which would silently mask a deleted or rewritten existing Bridge on the target!). Yet a general 8-state rebasing engine is still overkill for 19 stale proposals. | **Immutable report paths** (`bridge/reports/<report_id>/proposals.json`) + **P0 TOCTOU base fix** + **Option B: stale-only partial renewal** (re-plan/re-judge *only* the ~19 stale proposals and carry forward prior verified outcomes, without an 8-state rebase engine; `P2-D6`). |
| **R5** | Full 6-structure incremental `TitleContext` delta engine across revisions (§6.2) | **Over-designing** *(leading to Round 2's best simplification!)* | **Astra rightly caught** that (a) global I6 cannot simply drop `~` cards (`core.rs:1910–2027` has no `~` exclusion), and (b) blind `rev + 1` append breaks on edited anchors — **AND discovered the far cleaner fix:** Literature notes **already have I6 disabled** (`policy.rs:308–320`, `core.rs:2329–2338, 2589–2601`)! | **Literature-only checker fast path (`P2-D8`):** When all checked Cards in a call are demonstrably outside I6 applicability (true for all 165 `digest:finish` groups!), **skip `export_titles({})` and global `TitleContext` construction completely**, reading only book membership and anchor counts via scoped queries! Zero delta-patching engine! |
| **R6** | `applied_ops_v2` + `receipt_payloads` content-addressed deduplicating blob store + codec + checksum + progressive migration (§7.1) | **Over-designing** | Confirmed **0 measured minutes of speedup** on the 308.7m pipeline. *(Astra rightly caught that `batch.rs:2762–2765` tests replay equality including `warnings`, so silent field stripping breaks the public replay contract.)* | **Cut from Phase 2 entirely.** Preserve `applied_ops` intact; defer any offline lossless compression/compaction to a low-priority storage maintenance task if DB size ever becomes operational pain. |
| **R7** | Generic cursor-based paginated streaming MCP protocol + Windows commit-memory admission controller + 7-field JSONL dedicated logger + supervising daemon harness (§7.4, §7.5, §10.3) | **Over-designing & over-defining** | Existing adaptive chunked reads (`zt-check/src/mcp.rs:729–895`) + removing full-archive body reads already eliminate the 5.5 GB RAM spike and 256 MiB risk. *(Astra rightly noted Windows `WriteFile` does not strictly guarantee multi-sector atomicity under `write_all` alone, and `src/main.rs:1637` already has a daemon panic hook.)* | **Cut all 4 frameworks.** Fix `zt.log` with a single preformatted buffer + `write_all` wrapped in a tiny cross-process file lock; add `parent_pid` & `ZT_MCP_OWNED_JOB` to existing `src/main.rs:1483,1637` logs (`P2-D10`). |
| **R8** | New Rust `DialogueCorpus` inverted-posting subsystem (§8.3) | **Over-designing** | The archive has only ~135 empirical models and ~2,297 Findings (~450 / ~7,500 at 500k Cards). The 62-minute cost was purely repeating 106 `get_tree` + 135 `get_model` calls 11 times with the `coord::aliases` + `incoming_many` tax! | **Multi-head batch mode inside `dialogue.mjs` (`P2-D9`):** Accept multiple `--heads` / `--book` in one call, load Literature trees + `get_tree_models` + deduplicated `get_cards` **once** into plain JS `Map`s, and fix the 3 P0/P1 write bugs (`base`, `failedAt`, post-write verification). |

---

## 6. Finalized Lean Implementation Design (`P2-D1` through `P2-D10`)

Every design stays inside the existing three Rust crates (`zt`, `zt-check`, `zt-digest`), the Python swarm coordinator, and the existing Step 7 Node scripts. **Zero new daemons, zero new IPC transports, zero weakened quality gates, zero weakened Tree Lock invariants.**

### `P2-D1` (P0/P1) — `live_handle_aliases` Partial Index & `MATCHED_LINK_TARGETS` `CROSS JOIN`
- **Files:** [src/coord.rs](file:///E:/zet/src/coord.rs) (`399–428, 1293–1307`), [src/read.rs](file:///E:/zet/src/read.rs) (`608–626, 1747–1769`)
- **Changes:**
  1. Add `is_handle_aliased INTEGER NOT NULL DEFAULT 0` to `card_identity` with migration backfill (`UPDATE card_identity SET is_handle_aliased = 1 WHERE status = 'live' AND EXISTS (SELECT 1 FROM card_handles h WHERE h.card_id = card_identity.card_id AND h.handle IS NOT card_identity.last_address)`) and partial index:
     ```sql
     CREATE INDEX IF NOT EXISTS live_handle_aliases
       ON card_identity(card_id, last_address)
       WHERE status = 'live' AND is_handle_aliased = 1;
     ```
  2. Maintain `is_handle_aliased` transactionally alongside the existing `card_identity` address/retirement updates and handle insertions; extend `coord::check()` to verify parity against the original full join.
  3. Rewrite `coord::aliases(conn)` to query `card_identity i INDEXED BY live_handle_aliases JOIN card_handles h ON h.card_id = i.card_id JOIN cards c ON c.row_id = i.card_row WHERE i.status = 'live' AND i.is_handle_aliased = 1`. Complexity: $O(N) \to O(|\text{aliases}|)$ (`950 ms` → **`<0.1 ms`**).
  4. In `MATCHED_LINK_TARGETS` ([src/read.rs:1747–1769](file:///E:/zet/src/read.rs#L1747-L1769)), change `target_rows r JOIN card_identity i` to `target_rows r CROSS JOIN card_identity i` (keeping the exact `ON` predicate). Complexity: $O(N) \to O(|\text{targets}| \log N)$ (`618 ms` → **`0.33 ms`**).

### `P2-D2` (P1) — Term SQL & Register Discovery Index Fixes
- **Files:** [src/term.rs](file:///E:/zet/src/term.rs) (`451–459, 712–732`), `src/archive.rs` (schema indexes)
- **Changes:**
  1. Replace `OR COALESCE(location, citation_key) = ?3` (`src/term.rs:457`) with `OR location = ?3 OR citation_key = ?3` (`455.67 ms` → **`3.92 ms`**).
  2. In `src/term.rs:714–731` (local Term-link fault check), push source-tree filtering into SQL (`WHERE kind = 'term' AND (source = ?1 OR (source >= ?2 AND source < ?3))`, where `?1 = tree`, `?2 = "{tree}/"`, `?3 = "{tree}0"` — matching `is_tree_member`), keeping the distinct global inbound-use query (`681–711`) untouched (`1,881 ms` → **`9.47 ms`**).
  3. Add a partial index `CREATE INDEX IF NOT EXISTS cards_hub_register ON cards(workspace, hub_level) WHERE card_type = 'hub'` to eliminate the `~600 ms` full `cards` scan on empty agent-register discovery.

### `P2-D3` (P0) — Standalone `skeleton` (Zero Audit Dependency) & Coordinator Cleanup
- **Files:** [tools/zt-digest/src/skeleton.rs](file:///E:/zet/tools/zt-digest/src/skeleton.rs) (`89–167, 543–604`), `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` (`5665, 5947, 5982`)
- **Changes:**
  1. Remove `common::run_audit()` from `skeleton.rs`. Load book facts directly in one revision-fenced read: `get_tree(key)` (gives every anchor, model head + level, and event + links in the book), `get_cards(anchors, view: "text")` (first 600 UTF-16 units for `plan`), and for `apply` validate the ~20–60 distinct `[[target]]` addresses actually cited in `skeleton.json` (confirming live existence + non-Topic rules via batched `get_cards(cited_targets, view: "text")`).
  2. Fix **P2A-03**: supply exact read `base` on the Literature root edit at `skeleton.rs:602–603`.
  3. Remove all three stale `-Audit organize/audit/audit.json` nominations in `zt_digest_swarm_core.py:5665–5667, 5947–5949, 5982–5984`.
  4. **Result:** Eliminates the 5.5 GB skeleton OOM permanently and cuts `verify-skeleton` + `step5b-finish` from **24m15s → ~0.5–2 min** (peak RAM ≤128 MiB).

### `P2-D4` (P0) — Scoped Single-Book `audit::run(-CitationKey)` & Step 6 Exact-Revision Reuse
- **Files:** [tools/zt-digest/src/audit.rs](file:///E:/zet/tools/zt-digest/src/audit.rs) (`450–585`), [audit/measures.rs](file:///E:/zet/tools/zt-digest/src/audit/measures.rs) (`271–296`), [finalize.rs](file:///E:/zet/tools/zt-digest/src/finalize.rs) (`1656–1693`), [src/read.rs](file:///E:/zet/src/read.rs)
- **Changes:**
  1. When `-CitationKey <book>` is set, **stop calling `zt.cards(&all_154k_addresses, "text")`** and **stop cloning `graph_cards` into `cards`** (`audit.rs:517`)!
  2. Fetch full Card bodies (`get_cards(view: "text")`) **ONLY for `<book>`** (and any external hub/model cards actually referenced by `<book>`).
  3. Compute exact inbound counts and cross-book `bridge_counts` (`audit.rs:155–201` semantics: deduplicated targets, non-`refers`, substantive non-notation endpoints, `human`/`unattributed` buckets, accepted register exclusions) via a lightweight tree-incident metadata/link query (`book_audit_edges(tree)` in `src/read.rs`, reading only `links` incident to `<book>` + endpoint metadata columns without loading 350 MiB of other books' bodies!).
  4. Scope `audit-sources.json` (`audit/measures.rs:276–296`) to the audited book when `-CitationKey` is given (fixes **P2A-09** and shrinks 44 MiB → ~0.3–1.0 MiB/book!). Write sidecars atomically after consistency verification (fixes **P2A-10**).
  5. In `finalize.rs:1656–1693`, reuse `step6-plan`'s immutable scheduling audit when `(archive_id, archive_revision, scope, policy_hash, limits, coverage_inputs)` match identically (eliminating the duplicate 668s final audit on zero-fix runs!).
  6. **Result:** Cuts `step5a-start` + `step6-plan` + `step6-finish` from **~50 min → ~6–12 min** and peak RAM from **~5.5 GB → ≤512 MiB**.

### `P2-D5` (P1) — Empirical Planning Bulk Metadata, `block_catalogue` $O(N)$ Fix, & Cached `findings:finish`
- **Files:** [tools/zt-digest/src/event/layer.rs](file:///E:/zet/tools/zt-digest/src/event/layer.rs) (`484–488, 601–665, 866–909`), [tools/zt-digest/src/model/context.rs](file:///E:/zet/tools/zt-digest/src/model/context.rs) (`791–822, 902–931`), [tools/zt-digest/src/ledger.rs](file:///E:/zet/tools/zt-digest/src/ledger.rs) (`15648–15812`)
- **Changes:**
  1. Replace `event/layer.rs:484–488` (`get_cards` N+1 loop of 1,861 `get_card`s) with a single `get_tree(key)` / bulk `get_cards(view: "text")` per book (reading only the needed `type` and `title` fields!). Also batch support-Card reads in `event/layer.rs:866–909, 1008–1040`.
  2. Replace `model/context.rs:902–931` (`block_catalogue()` $O(HN)$ nested scan over 1,786 heads × 154,450 rows) with a single $O(N)$ pass grouping model parts under their parent head address via `HashMap<&str, Vec<&Value>>`, preserving exact round-robin ordering and 40-line cap.
  3. In `ledger.rs:15648–15812` (`findings:finish`), switch `check.run(zt)` to `check.run_with_cache(zt, &mut cache)` sharing one `ArchiveCheckCache` across groups at the same revision (10 revisions across 165 groups).
  4. **Result:** Cuts `task-846` (`33m53s`) + `task-1187` (`9m33s`) = **43.4 min → ~3–6 min**!

### `P2-D6` (P0/P1) — Shared D7 Bridge Planning, Stale-Only Renewal, Immutable Reports, & P0 TOCTOU Fix
- **Files:** [tools/zt-digest/src/bridge.rs](file:///E:/zet/tools/zt-digest/src/bridge.rs) (`523–795, 854`), [tools/zt-digest/src/bridge/apply.rs](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs) (`104–287, 420–486`), `zt_digest_swarm_core.py:6050–6205`
- **Changes:**
  1. **P0 TOCTOU Fix (`P2A-01`):** In `bridge/apply.rs:420–486`, bind `intended_body` and the write precondition (`base` / `base_fingerprint`) to the **exact same observed read** (`ctx.cards`), execute via identified `apply_batch`, and remove the dangerous/redundant line 471 reread.
  2. **P0 Immutable Report Paths (`P2A-02`, `P2A-05`, `P2A-06`):** Write immutable `bridge/reports/<report_id>/proposals.json` and `bridge/plans/<plan_id>/plan.json` referenced by `bridge/current.json` (never rename `bridge/` → `bridge-r1/`). Track `selected`, `verified_new`, `verified_prior`, `already_linked`, and `unresolved` separately, preserving prior verified records across renewals.
  3. **Stale-Only Partial Renewal (Refutation R4 Option B):** Keep exact target fingerprints; when `bridge-apply` hits `status=partial` (e.g., 19 stale proposals across 11 targets), emit a renewal plan covering **only the stale proposals** (not all 60 sources of the book!).
  4. **Batch-Shared D7 Planning (`P2A-22` fixed):** Add `-SourceBooks <k1,k2,...>` (distinct from target filter `-Books`), read the 109 trees once at one fenced revision, build **one** D7 `CompactRelatedness` (preserving full summary corpus IDF statistics for bit-exact ranking!), precompute substantive eligibility & adjacency `HashSet`/`HashMap`, pre-fold searchable text once, fix `Vec::contains`/`Vec::find` to `HashSet`/`HashMap`, and batch endpoint reads with chunked `get_cards` (+ `get_tree_models` where model projections are needed). Fix `bridge/apply.rs:126–149` to propagate RPC errors instead of faking `missing endpoint` (`P2A-08`).
  5. **Result:** Cuts Bridge total from **82.3 min → ~6–14 min** and eliminates both P0 bugs!

### `P2-D7` (P1) — Cached `earlier.rs` Ranking & Batch-Shared `prepare-link` (`cards-all.md`)
- **Files:** [tools/zt-digest/src/earlier.rs](file:///E:/zet/tools/zt-digest/src/earlier.rs) (`364–379`), [tools/zt-digest/src/ledger.rs](file:///E:/zet/tools/zt-digest/src/ledger.rs) (`10158–10187`), [tools/zt-digest/src/prepare.rs](file:///E:/zet/tools/zt-digest/src/prepare.rs) (`1243–1386`), `zt_digest_swarm_core.py:5441–5455`
- **Changes:**
  1. Cache the compiled immutable `CompactRelatedness` index in `earlier.rs` keyed by `(archive_id, archive_revision, exclusion_set_hash)` and pass `&catalogue` by reference instead of cloning on hit (`ledger.rs:10158`).
  2. In `prepare-link` (`step4b-start`), add a multi-book batch entry point that fetches Literature Card texts, renders `cards-all.md`, and builds `CompactRelatedness` **once** at the Step 4b barrier (replacing 10 identical 10.1 MB builds), then applies each book's frozen gap rules independently.
  3. **Result:** Cuts `digest:start` (`9m43s`) + `step4b-start` (`~7m`) from **~17 min → ~2–3 min**.

### `P2-D8` (P1) — Literature-Only Checker Fast Path (Refutation R5) & Batched `step4a` Writes
- **Files:** [tools/zt-check/src/check.rs](file:///E:/zet/tools/zt-check/src/check.rs) (`1117–1194`), [tools/zt-digest/src/card.rs](file:///E:/zet/tools/zt-digest/src/card.rs) (`2197–2317`)
- **Changes:**
  1. Before calling `export_titles({})` at `zt-check/src/check.rs:1144`, check whether **every** Card in `batch.cards` is outside Rule I6 applicability (e.g., Literature notes where `policy.rs:308–320` already disables I6). When true, **skip `export_titles({})` and `TitleContext` construction completely**, obtaining book membership and anchor counts via lightweight scoped reads! (Zero complex cross-revision delta-patching engine!)
  2. In `card.rs:2197–2317` (`step4a-apply`), group guarded edits into identified `apply_batch` chunks (with `base_fingerprint`) so reverse-link maintenance coalesces once per chunk instead of once per Card.
  3. **Result:** Cuts `digest:finish` (`24m03s`) + `step4a-apply` (`8m50s`) from **~33 min → ~5–8 min**!

### `P2-D9` (P0/P1) — Step 7 Combined Triage Check & Multi-Head JavaScript Dialogue Survey
- **Files:** [skills/zt-evidence-dialogue/scripts/dialogue.mjs](file:///E:/zet/skills/zt-evidence-dialogue/scripts/dialogue.mjs) (`279–442`), [skills/zt-evidence-dialogue/scripts/zt.mjs](file:///E:/zet/skills/zt-evidence-dialogue/scripts/zt.mjs) (`32–55`), [skills/zt-model-import/scripts/imports.mjs](file:///E:/zet/skills/zt-model-import/scripts/imports.mjs) (`274–314`), `tools/zt-check/src/post_digest/`, `zt_econ_swarm_commands.py` (`468–510, 788–800`)
- **Changes:**
  1. **Step 7c `dialogue.mjs` multi-head batch survey:** Accept multiple `--heads` (or `--book <key>`) in one invocation; read the 106 Literature trees once, fetch empirical models via `get_tree_models` in revision-fenced batches, deduplicate estimate/Finding/Term reads (increasing `zt.mjs:50–55` chunking from 25 → 200 to match `get_cards` limit), and build plain JS `Map`s reused across all heads while preserving identical per-head `survey_id`s and deterministic pair ordering.
  2. **Step 7b/7c P0/P1 write fixes (`P2A-03`, `P2A-12`, `P2A-13`):** Pass exact read `base` on edits in `imports.mjs:309` and `dialogue.mjs:386`; return structured `{at, ok, error}` from `zt.mjs:32–40`; reread & verify persisted `**对应**` links before saving positive judgments.
  3. **Step 7a combined `zt-check` triage:** Add a single `--post-triage-all` flag to `zt-check` that loads a book's models once via `get_tree_models` and runs all 5 checks (`settings`, `network`, `premises`, `restructure`, `skip-shared`) against that shared snapshot (cutting **195** invocations → **10** book-level calls). Combine `imports.mjs check` + `plan` into one read-only pass.
  4. **Result:** Cuts Step 7 automatic time from **~75 min (`7m43s` + `~5m` + `~62m`) → ~2–5 min**!

### `P2-D10` (P2) — Safe `zt.log` Appends & Minimal Daemon Exit Diagnostics
- **Files:** [src/archive.rs](file:///E:/zet/src/archive.rs) (`33–44`), [src/main.rs](file:///E:/zet/src/main.rs) (`1063–1072, 1477–1494, 1637–1654`), [src/tree_lock.rs](file:///E:/zet/src/tree_lock.rs) (`1326`)
- **Changes:**
  1. Format each `zt.log` line into a single `String` buffer and write via `write_all()` under a small cross-process file lock on `zt.log.lock` (eliminating torn lines like `elapsed_ms=21591797686192` without a JSONL logger rewrite).
  2. Add `parent_pid`, `ZT_MCP_OWNED_JOB`, and observed child exit code to the existing `src/main.rs:1483,1637` abnormal-exit/panic records.
  3. Fix `src/tree_lock.rs:1326` to propagate lock-generation query errors rather than returning empty read-side Lock facts (`P2A-11`).

---

## 7. Prioritized Rollout Roadmap, 500k Scaling, & Focused Acceptance Tests

### 7.1 Three-Release Rollout (Highest ROI First)

| Release | Included Designs | Effort | Estimated Recovery (10-Book, 154k Cards) |
|---|---|---:|---:|
| **Release A — P0 Integrity + SQL Wins** | `P2-D1` (partial alias index + `CROSS JOIN`), `P2-D2` (Term SQL + register index), `P2-D3` (standalone `skeleton` + remove stale `-Audit`), `P2-D6` P0 fixes (TOCTOU base + immutable Bridge reports), `P2-D9` P0 write fixes, `P2-D10` (log lock + daemon diagnostics) | **S–M** | **~85–130 min** + fixes all 4 P0 bugs + kills 5.5 GB OOM |
| **Release B — Scoped Audit, I6 Fast Path, & Step 2–4 Fixes** | `P2-D4` (scoped `audit` + Step 6 exact-rev reuse), `P2-D5` (`event/layer.rs` bulk read + `block_catalogue` $O(N)$ + cached `findings:finish`), `P2-D7` (`earlier.rs` cache + batch `prepare-link`), `P2-D8` (Literature-only I6 fast path + batched `step4a`) | **M** | **~110–150 min** |
| **Release C — Multi-Book Bridge & Step 7 Batching** | `P2-D6` (batch-shared D7 Bridge planning + stale-only partial renewal), `P2-D9` (multi-head `dialogue.mjs` + combined Step 7a/7b checks) | **M** | **~95–120 min** (incl. ~58m of Step 7c) |
| **Deferred (Separate Maintenance)** | Optional offline lossless compression of `applied_ops.result_json` (`622.7 MiB` disk only, 0 min runtime); Aho-Corasick / cursor streaming / admission control **only if** 500k benchmarks prove need. | — | Disk space only |

*(Note: Release estimates overlap because `P2-D1` accelerates Reads inside `P2-D5`/`P2-D6`/`P2-D9`; combined non-overlapping total cuts `~370.6 min` → **`~46–78 min`**.)*

### 7.2 Scaling Sensitivity to 500,000 Cards (~3.24× Current Archive)

- **Without Phase 2:** Linear archive scans scale ~3.24× (`308.7m → ~1,000m`), while quadratic paths (`block_catalogue` $O(HN)$, Bridge `hits.contains` $O(\sum H_t^2)$, and 154k → 500k JSON DOM memory) scale **~10.5×** and hit fatal 16+ GB OOMs and MCP 256 MiB reply caps.
- **With Phase 2:** `coord::aliases` stays $O(|\text{aliases}|)$ (<0.1 ms), `incoming_many` stays $O(|\text{targets}| \log N)$, `skeleton` and `audit` stay $O(|B_{\text{book}}|)$, `digest:finish` skips global `export_titles`, `block_catalogue` becomes $O(N)$, and Bridge/Dialogue amortize their corpus once across the entire batch — holding a 10-book automatic workload at 500k Cards to **≤130–165 minutes** and **≤768 MiB** per audit process.

### 7.3 Focused Acceptance Test Suite (Copied-Archive Verification)

Every release must pass differential equivalence and safety checks on a disposable copy of `D:\zt`:
1. **SQL & Read Parity:** Assert `EXPLAIN QUERY PLAN` uses `live_handle_aliases` and `target_rows`-first `CROSS JOIN`; differential test `coord::aliases()`, `incoming_many()`, and both `src/term.rs` queries against the pre-change queries across 0, sparse, and promoted-alias fixtures + promotion/move/delete/rollback transactions.
2. **Audit & Skeleton Equivalence:** Bit-for-bit check of `skeleton` outputs (plans, R2 checks, applied structure Cards) and single-book `audit.json` metrics (`bridge_counts`, inbound counts, orphans, faults) against baseline; verify peak working set ≤128 MiB (skeleton) / ≤512 MiB (audit).
3. **Bridge Correctness & Recovery:** Differential ranking test for shared D7 `CompactRelatedness`; simulate concurrent carrier edit between plan and apply to assert P0 TOCTOU rejection; simulate cross-book `partial` renewal to verify historical report SHA-256 receipts stay valid, only stale proposals re-enter planning, and cumulative verified pair counts match SQLite `links`.
4. **Literature Fast Path & Empirical Planning:** Verify `digest:finish` and `findings:finish` produce identical `zt-check` diagnostics with the Literature-only I6 fast path; verify `block_catalogue` output matches byte-for-byte in round-robin order.
5. **Step 7 Parity & Guarded Writes:** Verify multi-head `dialogue.mjs survey` emits identical per-head `survey_id`s and pair lists as single-head runs; simulate concurrent edit to confirm `imports.mjs` and `dialogue.mjs` fail closed on stale `base` and never save unverified positive judgments.
