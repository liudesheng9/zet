# ZT GUI Concurrent-Write High-Lag Investigation, Proposal, and Algorithmic Redesign

Owner: Xingtong Chen  
Baseline: `E:\zet` (commit `21c925e9`, `zt 0.82.0`, live archive `D:\zt\zt.sqlite3` at `1.70 GB` / `28.4 MB` WAL, `167,898–167,919` Cards: `8` Human, `~167.9k` AI agent, `174` Trees [`3` Topic, `146` Literature, `25` Connection], `202,402` Coordinates, `938,382` Link occurrences, `392 MiB` stored Card text, `0` active Locks; active background `zt-digest` / `zt mcp --scope literature` writers)  
Companion Feature Spec: [unified-attached-subtrees-proposal.en.md](unified-attached-subtrees-proposal.en.md) · [unified-attached-subtrees-proposal.zh.md](unified-attached-subtrees-proposal.zh.md)  
Scope: `src/gui.rs`, `src/ops.rs`, `src/archive.rs`, `src/link_index.rs`, `src/read.rs`, `src/connection.rs`, `src/coord.rs`, `src/coord_lock.rs`, `src/card_style.rs`, `src/spread.rs`, `src/tree_lock.rs`, `src/entry.rs`, `src/export.rs`, `src/gui/app.js`, `src/gui/connections.js`, `src/gui/portable.js`, `src/gui/portable-rules.js`, `tools/zt-digest/src/audit.rs`, `src/gui/browse_lag_tests.rs`, `src/gui/large_tree_tests.rs`, `scripts/gui-bench/`

---

## Executive Summary

Following M1–M4 (`4fdaf34c`, `docs/gui-style-and-literature-lag-redesign.en.md`), live Chrome Browser MCP profiling of the `zt` GUI (`http://127.0.0.1:4717/`) on the `167.9k`-Card archive exposed a severe, distinct failure mode whenever background writers (`zt-digest` / `zt mcp`) commit continuously to `D:\zt\zt.sqlite3`:

1. **Multi-minute hangs and HTTP 400 failures on ordinary clicks:** Opening a Card with Places (`GET /api/card?at=acemoglu2011skills&places=1`) hung for **`185.1 s` (3 min 5 s) and failed with HTTP 400** (`"the archive kept changing while the Card's places were read; read it again"`); `GET /api/tree?id=acemoglu2011skills` hung **`116.9 s`**; `GET /api/places` hung **`79.4 s` → HTTP 400**; `GET /api/search` hung **`71.9 s`**; `GET /api/card` without Places hung **`46.3 s`**; `GET /api/broken` hung **`27.8 s`**; `POST /api/connection` (`list_connection_trees`) hung **`10.7–22.2 s`**; and `GET /api/overview` repeatedly hung **`8.0–22.9 s`**. During a ~6-minute browsing pass, the `zt` daemon (PID `59312`) burned **`+262.9` CPU seconds** (`741.9 s → 1,004.8 s`) and held **`3.17 GB` Private Memory**.
2. **Root architectural flaw:** **The cost of observing a single external write in the GUI is currently proportional to the entire archive (`O(N + E)` + full body parsing, `11–14 s` per rebuild),** and interactive read endpoints enforce exact global `archive_revision` equality across an independently rebuilt `Snapshot` and fresh SQLite transactions. Whenever background writers commit faster than one `11–14 s` rebuild, readers chase moving revisions across unbounded wait loops, saturate all **4 `zt-gui` worker threads**, and starve every unrelated route — while the frontend's 4-second `watchForChanges()` poll amplifies the meltdown with 5-request `refresh()` waves and 3× coherence retries.
3. **Idle large-archive bottlenecks remain:** Even with zero background writes, `GET /api/search?q=growth` takes **`1.86–2.22 s`** (and its `folded` cache is wiped after every write), `GET /api/locks` transfers **`3.02 MB`** (`559 ms` + `328 ms` JS LongTask) despite **0 active Locks**, `GET /api/tree?id=atkinson2015lectures` transfers **`10.86 MB`** (`2.13 s` + `354 ms` LongTask), and `GET /api/sky` transfers **`26.16 MB`** (`1.78 s` + `445 ms` LongTask, `+55 MB` JS heap).

This document is the converged outcome of:
- Live Chrome Browser MCP instrumentation (`docs/gui-lag-investigation-2026-12-25.md`),
- A 5-pillar problem framework and read-only code + live SQLite benchmark audit by **Astra (`gpt-6.3-astra`, high effort)**,
- A structured refutation round in which **five over-designs/over-definitions were challenged and withdrawn** (shadow in-memory `GuiIndex`, 10-table canonical `gui_changes` trigger journal, compound `reader=1` endpoint, FTS5 trigram sidecar failing on 2-char Chinese, and loopback gzip / Sky Web Worker / 4-pool 503 circus / 16-metric APM / 6-milestone sprawl), and **three data-backed pushbacks from Astra were accepted** (per-tree `CatalogCache` for Overview, keeping `list_connection_trees` decoupled from Overview, and preserving scoped `tree_rev` cross-response compatibility between Reader and Map).

### Central Architectural Principle

> **Each GUI request reads the smallest sufficient dataset from one SQLite transaction. Expensive derived results are cached independently and invalidated according to their actual dependencies. Concurrent commits never require an already coherent read to restart.**

`ops::Snapshot` remains intact for CLI operations, export, and inherently global analyses, but is **removed from the interactive GUI's mandatory read path**.

---

## 1. Empirical Evidence

### 1.1 Live Chrome Measurements Under Concurrent Background Writes (`browsermcp`)

Captured directly against `http://127.0.0.1:4717/` (`D:\zt`, `167,898` Cards, active `zt-digest` / `zt mcp --scope literature` workers) using `ResourceTiming`, `PerformanceObserver` (`longtask`), and a non-invasive `window.fetch` wrapper:

| Phase / User Action | Endpoint | Status | TTFB (ms) | Total (ms) | Payload | Notes |
|---|---|---:|---:|---:|---:|---|
| Pre-existing user tab (`~4`) | `GET /api/overview` | 200 | 11,511 | **11,513** | 109.5 KB | Full Snapshot rebuild |
| Pre-existing user tab (`~4`) | `POST /api/connection` | 200 | 18,782 | **18,783** | 16.6 KB | Blocked on `read_cached(true)` |
| Pre-existing user tab (`~4`) | `GET /api/card?at=~4%238&places=1` | **400** | 33,504 | **33,523** | **386 B** | 3× revision-chase failure |
| Background 4 s poll | `GET /api/overview` | 200 | 11,608 / 13,664 / 22,881 | **11.6–22.9 s** | 110.2 KB | Repeated full rebuilds |
| Auto `refresh()` wave | `POST /api/connection` | 200 | 10,671 / 22,217 | **10.7–22.2 s** | 16.3 KB | Blocked on `read_cached(true)` |
| Auto `refresh()` wave | `GET /api/styles?bindings=1` | 200 | 12,264 | **12,272** | 550.4 KB | Re-fetched on content-only edit; starved |
| Click `acemoglu2011skills` | `GET /api/tree?id=acemoglu2011skills` | 200 | 6,505 / 116,885 | **6.5–116.9 s** | 1.37 MB | Revision-chasing + pool starvation |
| Click `acemoglu2011skills` | `GET /api/card?at=acemoglu2011skills&places=1` | **400** | 185,141 | **185,141** | **86 B** | >3 min wait → HTTP 400 error |
| Open Search tray (preview) | `GET /api/card?at=atkinson2015lectures` | 200 | 19,575 / 46,267 | **19.6–46.3 s** | 196.4 KB | No `places=1`, still starved by 4-thread pool |
| Open Search tray (places) | `GET /api/places?ats=atkinson2015lectures` | **400** | 79,394 | **79,395** | **81 B** | 3× revision-chase failure |
| Type `"growth"` (`entry`) | `GET /api/search?q=growth&mode=entry` | 200 | 71,909 | **71,910** | 61.7 KB | Starved behind 4-thread pool |
| Click `1 broken` pill | `GET /api/broken` | 200 | 27,790 | **27,796** | 358 B | Starved + full-body link reparse |

> **Measurement hygiene:** Chrome throttled `requestAnimationFrame` to `1 Hz` (`1000 ms/frame`) while occluded behind another window, inflating synthetic click `event.duration` (`1.5–3.5 s`) despite JS handlers taking only `3–18 ms`. All findings in this document strictly exclude occluded-window paint delays and rely on network TTFB/total, `longtask`, payload size, daemon CPU/RAM, and SQLite query timings.

### 1.2 Idle Baseline (No Concurrent Snapshot Rebuild)

| User Action | Endpoint | TTFB (ms) | Total (ms) | Payload | JS LongTask | DOM / Heap |
|---|---|---:|---:|---:|---:|---|
| Open `atkinson2015lectures` (`7,368` Cards) | `GET /api/tree?id=atkinson2015lectures` | 1,702 | **2,131** | **10.86 MB** | **354 ms** | 3,073 DOM / 57 MB |
| Open `scheiner2022baghdad~1` (`4,910` Stations) | `GET /api/tree?id=...&view=stations` | 1,366 | **1,401** | **3.23 MB** | — | 4,781 DOM / 75 MB |
| Open `Constellation` (`167.9k` Cards) | `GET /api/sky` | 1,171 | **1,780** | **26.16 MB** | **445 ms** | `+55 MB` heap (`→114 MB`) |
| Click `Locks` (**0 active Locks**) | `GET /api/locks` | 147 | **559** | **3.02 MB** | **328 ms** | Full ended-lock DOM |
| Click `ROOT` (Desk view) | *(client render)* | — | — | — | **142 + 118 ms** | 4,613 DOM |
| Idle Search (`plain`, `"growth"`) | `GET /api/search?q=growth&mode=plain` | — | **1,859** | 41.8 KB | — | Cold `folded` + linear scan |
| Idle Search (`entry`, `"growth"`) | `GET /api/search?q=growth&mode=entry` | — | **2,215** | 61.7 KB | — | `+` restatement/entry scans |

### 1.3 Read-Only Live SQLite Profile (`D:\zt\zt.sqlite3`, Astra)

Measured via read-only SQLite (`query_only=ON`, memory temp store, Node SQLite 3.50.4 binding; establishes relative query-plan cost, not Rust HTTP p95):

- **Archive facts:** `167,919` Cards, `174` Trees (`3` Topic, `146` Literature, `25` Connection), `202,402` Coordinates, `938,382` Link rows (`83,193` distinct targets), `20,530` Term Cards, `1,941` Model heads, `0` Hub Cards, `0` `is_restatement = 1`, `0` null `card_title`, **`410,893,064` bytes (`~392 MiB`) stored Card text** inside the `1.70 GB` DB.

| SQLite Operation | Warm Measured Cost | Architectural Implication |
|---|---:|---|
| Read 174 Tree roots (with titles + text) | **48 ms** | Cheap root manifest |
| Full joined Tree aggregation (`GROUP BY tree_id`, all 168k Cards) | **2,072 ms** (cold `2,747 ms`) | **Too slow for 4 s Overview poll** → needs per-tree `CatalogCache` |
| Group all Cards by workspace (`168k`) | **704–706 ms** | Derive from `CatalogCache` instead |
| Resolve distinct Link targets + aliases (`83,193`) | **~808 ms** (+ `351 ms` Term targets) | **Keep `/api/broken` count off Interactive lane** |
| Existing grouped `list_connection_trees` (`25` trees) | **392–414 ms** (cold `1,567 ms`) | **Too slow to bundle into Overview** → keep independent + cached |
| Indexed range read for `acemoglu2011skills` (`966` Cards, **with text**) | **15.6–17.5 ms** (meta `4.3–5.1 ms`, links `4.5–5.3 ms`, coords `1.1–1.3 ms`) | Direct SQLite Tree read is very fast |
| Indexed range read for `atkinson2015lectures` (`7,368` Cards, **with text**) | **135–175 ms** (meta `37–46.6 ms`, links `75–76 ms`, coords `6.8–7.1 ms`) | Direct SQLite Tree read is completely viable |
| `SELECT row_id, text FROM cards WHERE is_restatement = 1` (unindexed, 0 rows) | **371–378 ms** (`SCAN cards`) | Needs sparse partial index `cards_restatement_entries` |
| `SELECT ... FROM cards WHERE card_type='model' AND model_facet IS NULL` (unindexed) | **~550 ms** | Add sparse partial index `cards_model_heads` if registers grow |

---

## 2. Verified Bug & Logical Inconsistency Audit

Every item below was cross-checked directly against the `E:\zet` source tree:

### 2.1 P0 — Concurrent-Write Rebuild Cycle & Revision-Chasing Livelock (`src/gui.rs`)
1. **`fresh = false` still initiates full rebuilds (`src/gui.rs:1231–1257`):** Stale Snapshot reuse is allowed *only* while `state.building` is already `true`. After any external commit, the very first request to arrive — even `/api/overview`, `/api/card` without Places, `/api/styles?bindings=1`, `/api/search`, `/api/broken`, or `list_connection_trees` — becomes the builder and stalls for a full `11–14 s` rebuild.
2. **Continuous revision-chasing (`src/gui.rs:1215–1395`):** `Snapshots::read_cached_cancellable` acquires a transaction and rechecks the probe *before* `Snapshot::load_cancellable` runs. When a writer commits halfway through an `11 s` build, the builder installs an already-obsolete Snapshot (`rev 100` while DB is at `rev 102`); waiting readers immediately wake up, see `PRAGMA data_version` moved again, and start another `11 s` rebuild (`rev 102`), repeating indefinitely with no deadline. Meanwhile, discarding `coherent_version == false` ephemeral builds (`src/gui.rs:1351–1369`) protects against raw-SQL collisions (verified by `browse_lag_tests.rs:337,420,481`), so blindly installing ephemeral builds would be unsafe — the fix must eliminate full rebuilds from the read path instead.
3. **Unbounded latency behind 3-attempt exact-revision retry loops:**
   - `card?places=1` (`src/gui.rs:2994–3025`), `places` (`2548–2583`), `resolve?at=place:` (`2621–2669`), `tree_query_raw` (`2138–2187`), and `sky_raw` (`2722–2772`) each loop up to 3 attempts comparing an independently opened SQLite transaction against `snapshot.revision()`, calling `snapshots.fresh()` on mismatch. Because each `fresh()` call can lose multiple build races without an overall deadline, a single Card click reached **`185.1 s`** before returning HTTP 400.
4. **Unnecessary Snapshot synchronization in `list_connection_trees` (`src/gui.rs:3748–3790`):** Calls `snapshots.read_cached(false)` before the SQLite query and **`snapshots.read_cached(true)` AFTER the query already completed**, blocking a valid response for `10.7–22.2 s` solely to decide whether to insert into `conn_list_cache`.
5. **4-thread worker pool starvation (`src/gui.rs:189, 228–282`):** `REQUEST_THREADS = 4` mixes fast interactive reads with Snapshot waits, Tree/Sky single-flight waits (`gui.rs:495–528, 593–615`), Overview mutex (`1459–1468`), Lock fault recording (`3528–3542`), and `Ask` (`read.rs:2687–2694`). Once 4 requests block, even `/api/ping` and cached `/api/card` stall in the TCP accept queue. Additionally, `gui.rs:1858–1860` falls back to executing a write on a request thread if the writer channel disconnects, and `gui.rs:288–298` joins workers on shutdown without cancelling pending waits.

### 2.2 P0 — SQLite Concurrency, WAL & Stamp Blind Spots
1. **Mutex-held SQLite I/O & long WAL read transactions:** `Snapshots::version()` and `probe_version_if_same()` (`src/gui.rs:1400–1423`) execute SQLite operations while holding the shared Snapshot mutex (with `rusqlite 0.32.1`'s default `5,000 ms` busy timeout). Full `Snapshot::load_cancellable` also holds a WAL read transaction open for the entire `11–14 s` parse/index cycle, pinning the WAL read mark and delaying checkpoints.
2. **Compound raw-SQL + supported-write blind spot (`src/link_index.rs:110–152`, `src/gui.rs:1297–1319`):** `content_revision = archive_revision - appearance_writes` classifies a raw SQL body edit followed by a style edit (or Spread save) before the next poll as `ReloadStyles` / `Reuse`, keeping an obsolete Card core. `gui.rs:1240,1426–1430` also treats `PRAGMA data_version` as an ordered watermark even though SQLite only guarantees connection-local change detection.
3. **Bundled SQLite version advisory (separate maintenance item):** `Cargo.lock` pins `rusqlite 0.32.1` / `libsqlite3-sys 0.30.1` bundling **SQLite 3.46.0**, which falls in the range affected by SQLite's documented WAL-reset corruption race (`≤ 3.51.2`, fixed in `3.51.3`). No corruption is observed here, but upgrading bundled SQLite should be tracked as an independent maintenance task.

### 2.3 P1 — Cross-Revision Inconsistency & Hidden Cost Bugs
1. **Per-link DB open in Markdown rendering (`src/gui.rs:4057–4077`):** `place_href()` calls `crate::open_existing_db(root)` per qualifying Markdown coordinate link, mixing a later DB state into a Card rendered from an older Snapshot and paying one DB open per link.
2. **Split-revision Lock panel & GET-path edit lock (`src/gui.rs:3528–3542`, `tree_lock.rs:3711–3727`):** `tree_lock::check(&conn)` and `tree_lock::export_with(&conn, &integrity)` run in separate transactions; `GET /api/locks` can also block for up to 20 s acquiring the edit lock to record faults and serializes **3.02 MB** of ended-lock history even when `active_locks == 0`.
3. **Ordinary `resolve` mixes revisions & swallows errors (`src/gui.rs:2689–2702`):** Resolves a coordinate path in SQLite, then looks up its identity in an older Snapshot, collapsing coordinate errors via `if let Ok(...)`.
4. **`spread::follow()` omits `bump_spread_writes` (`src/spread.rs:80–107`):** Rewrites Spreads on moves/deletes without incrementing `spread_writes`. Previously masked only because `refresh()` re-fetched Spreads on every content edit.
5. **Swallowed abort error during JSON decode (`src/gui/app.js:276`):** `try { data = await response.json(); } catch {}` converts an `AbortError` during body parsing into an empty `{}` success object.
6. **Frontend amplification & appearance coupling (`src/gui/app.js:743–761, 4092–4241, 11440–11454, 14395–14402`):** `watchForChanges()` → `refresh()` fires 5 concurrent requests on every content bump and retries the whole wave up to 3× on `sameRevision(listing, overview.revision)`. `needsAppearanceBindings()` keys on `content_revision`, re-downloading **550 KB** `/api/styles?bindings=1` on every content-only write; `effectiveStyleIds` and `takeAppearanceBindings` also rely on `bindingsContentRevision` and must be updated together. Plus: search ticket advances *after* debounce (`4496–4527`), superseded search errors still call `fail()` (`4523`), preview reads are uncancelled (`4800–4816`), Lock panel reload uses an unbounded `while` loop (`12004–12016`), and `heartbeat()` can overlap (`14325–14344`).
7. **Full-archive hidden scans on idle routes:**
   - `/api/broken` (`src/gui.rs:3288`, `src/link.rs:599–616`) reparses **every Card body** in the archive instead of reusing indexed `links` discovery (`src/read.rs:2216–2300`).
   - `Snapshot::lexical()` (`src/ops.rs:3695`) does `self.parsed[&card.address]` (`168k` `BTreeMap` lookups!) on every Card *before* checking if any term matched, solely for a late title-length penalty.
   - `entry::restatement_sections()` (`src/entry.rs:1113–1125`) scans all `167,919` bodies even though `0` Cards have `is_restatement = 1`.
   - `SnapshotCore` (`src/ops.rs:2135–2163, 2662–2693`) — note: `Card.text` is `Arc<str>` (not duplicated by `by_address` clones), **but** `SnapshotCore` still duplicates `by_address: BTreeMap<String, Card>` alongside `address_index: HashMap<String, usize>`, allocates separate `parsed` bodies, and expands compact integer inbound vectors (`2538–2541`) back into three string-cloned `BTreeMap<String, BTreeSet<String>>` graphs (`2662–2693`).

---

## 3. Refutation of Over-Design & Convergence Decisions

Both models explicitly debated and pruned over-engineering before locking the final design:

| Proposal Element | Disposition | Rationale |
|---|---|---|
| **Shadow in-memory `GuiIndex` graph DB** (`cards`, `outgoing`, `incoming`, `aliases`) | **Refuted & Withdrawn** | SQLite already indexes `cards`, `links`, `card_identity`, `coordinates`, `trees`, `card_styles`, and `locks` transactionally. Duplicating the whole graph in daemon RAM adds massive sync complexity without solving Overview or Search cleanly. |
| **10-table canonical `gui_changes` trigger journal + pruning + request-local delta overlays (`G < H` / `G > H`)** | **Refuted & Withdrawn** | Fires triggers on every `zt-digest` / `zt mcp` bulk write, grows WAL during unattended overnight digests, requires pruning/gap recovery, and complicates schema/dump contracts. Replaced by a **fixed-size in-place `trees.tree_rev` column (`174` rows, `O(1)` space, zero pruning)**. |
| **Compound `GET /api/card?at=...&places=1&reader=1` (embedding full Trees inside `/api/card`)** | **Refuted & Withdrawn** | Couples 20 ms Card reads with 10+ MB Tree serialization, forces Card reads onto the Heavy lane, and complicates `portable.js`. Keep Card and Tree separate and parallel; render the Card immediately and attach the Map asynchronously. |
| **Bundling `GET /api/overview?connections=1`** | **Withdrawn (Astra data pushback accepted)** | Live SQLite measurement showed grouped `list_connection_trees` costs **`392–414 ms` warm (`1,567 ms` cold)** — far above the 30 ms heartbeat budget. Keep it independent, remove its Snapshot calls, and cache selectively. |
| **FTS5 `trigram` external sidecar database** | **Refuted & Withdrawn** | **Algorithmic flaw:** SQLite FTS5 `trigram` requires `≥ 3` Unicode characters and **cannot accelerate 2-character Chinese terms** (`均衡`, `制度`, `增长`, `税收`, `货币`, `模型`, `行会`) that dominate this archive, while adding sidecar watermark-sync complexity. Replaced by **lazy per-tree folded-text shards** + optional 512-byte bilingual signature filter. |
| **Loopback HTTP gzip, Sky Web Worker, 4-pool + 503 overload protocol, 16-metric telemetry suite, 6 milestones** | **Refuted & Withdrawn** | Already rejected in prior design or disproportionate to the problem. Replaced by **2 read lanes (`Interactive` + `Heavy`) + existing `Writer` lane**, HTTP 503 reserved strictly for SQLite busy/unavailability, focused `scripts/gui-bench/` timing, and **4 milestones (M5–M8)**. |
| **Full SQL Overview on every 4 s poll** | **Refined (Astra data pushback accepted)** | Live SQLite measurement showed full joined Tree aggregation costs **`2,072 ms`**. Replaced by a tiny **`CatalogCache`** of `~174` per-tree summaries refreshed incrementally via `trees.tree_rev` (`O(T + Σ size(d))`). |
| **Dropping all Card↔Tree coherence checks** | **Refined (Astra pushback accepted)** | Independent transactions can race if a Card moves between Trees during parallel Card + Tree fetch. Keep scoped **`(card_id, home_tree_id, home_tree_rev)`** compatibility checks (render Reader immediately; reconcile Map once if incompatible, never unbounded retry). |

---

## 4. Converged Algorithmic Architecture

### 4.1 High-Level Component Model

The GUI replaces one monolithic `Snapshots` cache with **transaction-scoped SQLite reads** plus **six small, independent, purpose-specific caches** (each protected by its own short-held lock, never held across SQLite I/O or HTTP writes):

```rust
struct GuiReads {
    catalog: CatalogCache,     // ~174 per-tree summaries keyed by (tree_id, tree_rev)
    trees: TreeCache,          // bounded serialized Tree/Station responses (6 entries + byte cap)
    connections: ConnListCache,// selective Connection listing cache (no Snapshot dependency)
    sky: SkyCache,             // single on-demand Constellation payload
    search: SearchCache,       // lazy per-tree folded-text shards (+ optional bilingual signatures)
    broken: BrokenCache,       // cached indexed broken-target classification & count
}
```

**Publication Invariant:** Every response is computed inside one SQLite WAL read transaction (`open_gui_reader`: dedicated connection, required SQL functions registered, `query_only=ON`, bounded busy timeout, deferred read transaction). Once its first `SELECT` pins SQLite's MVCC snapshot, concurrent commits **cannot invalidate that read**. A completed result is always returned to its caller; it updates a cache only if its generation does not regress.

### 4.2 Per-Tree Revision Counter (`trees.tree_rev`) & Unified v6 Subtrees Schema

Instead of an append-only change journal, ship **one combined v5 → v6 `trees` table rebuild in M6** (`SCHEMA_VERSION = 6`, `WRITER_EPOCH = 6`, adding `Some("5") => coord::register_writer_epoch(&conn, 5)?` in `src/archive.rs:64` so fenced v5 archives migrate cleanly, and fixing `src/coord.rs:3374` dump ordering to `ORDER BY attached_tree_id IS NOT NULL, role, public_key, tree_id`):

1. **Unified 1-level attached Connection subtrees** ([unified-attached-subtrees-proposal.en.md](unified-attached-subtrees-proposal.en.md)): Relax `trees` `CHECK` and attachment triggers from `role = 'literature'` to all top-level trees (`attached_tree_id IS NULL`: Literature `Hart1995~k`, Topic/Idea `0~k` / `1~k`, standalone Connection `~4~k`), enforcing immutable `(tree_id, role, attached_tree_id, subtree_num)` and monotonic `next_subtree_seq` / `tree_rev`. Keep `next_subtree_seq` and `tree_rev` outside `coord_lock_tree_change`'s sealed column list (`src/coord_lock.rs:104`).
2. **Three minimal durable invalidation additions:**
   - `trees.tree_rev INTEGER NOT NULL DEFAULT 0` (`O(|trees|) ≈ 174` rows, constant space, zero pruning, zero journal gaps, zero per-row write triggers).
   - `metadata.tree_revision_writes` (tracks content-revision bumps with `tree_rev` maintenance).
   - `metadata.connection_list_writes` (tracks mutations affecting visible `list_connection_trees` fields, allowing `ConnListCache` and the GUI Subtree Switcher to stay warm during unrelated unmounted Literature/Topic Card body edits).
- **Writer contract (`DirtyTrees { ids: BTreeSet<String>, all: bool, connection_list: bool }`):** Collect both **pre-mutation and post-mutation** dirty Tree UUIDs inside each supported write transaction and flush once at the existing revision-bump boundary (`UPDATE trees SET tree_rev = tree_rev + 1 WHERE tree_id IN (SELECT value FROM json_each(?1))`, or all `~174` rows for rare structural ops).
- **Dependency rules (critical for cross-tree correctness):**
  - *Create/delete empty attached subtree `P~k`*: Add/remove `P~k`, bump `connection_list_writes`; **keep unrelated parent `P`'s Map warm** (Subtree Switcher & counts read from `ConnListCache`).
  - *Authored Card edit*: Filing Home + every host mounting that `card_id` (via `coordinates_by_card`). Leave `connection_list_writes` untouched unless root title, purpose, Lock state, or counts change.
  - *Changed outbound Links*: Old and new canonical target Filing Trees (including promoted Handle aliases) + mounted projections (ensuring `B.inbound` in Tree `Y` stays accurate).
  - *Coordinate / edge / portal-count mutation*: Source and destination hosts + affected crossing/elsewhere hosts + `connection_list_writes`.
  - *Move / promotion / rename / compaction / Model-Term structural change / Lock change*: Affected Trees (including children displaying parent metadata on Literature rename) or conservative `all = true`.
  - *Appearance-only / Spread-only writes*: Do **not** bump `tree_rev` or `connection_list_writes`; tracked independently via `appearance_writes` and `spread_writes`.
- **Old-writer & raw-SQL safety boundary:**
  - Compare `(C₁ - C₀) == (W₁ - W₀)` where `C = archive_revision - appearance_writes` and `W = tree_revision_writes`. Any mismatch triggers a conservative full cache reset.
  - **Explicit raw-SQL boundary:** SQLite's `PRAGMA data_version` detects an isolated raw SQL edit (triggering full reset when stamps are unchanged), but no counter-only scheme can distinguish an uncooperative raw SQL edit that commits right before a supported write between two polls (and raw SQL can desync `links`/`card_title`/`is_restatement`). Arbitrary raw SQL writers must either participate in invalidation or run the existing repair/reindex workflow; GUI GET requests never silently mutate the archive.

### 4.3 Per-Route Algorithms & Complexity

| Route | Algorithm | Complexity (168k → 500k) | Lane |
|---|---|---|---|
| `GET /api/card?at=...&places=1` | Single-tx `card_in_tx()`: resolve target (preserving retired UUID precedence & handles), load Card + scoped neighbours + bounded `links` heads (`50`) + `inbound_near` (`16`) + `card_places_lightweight_with_styles` + Lock annotations + pre-resolved Markdown `place_href` map (zero extra DB opens). | `O(deg(card) + \|places\|)` — independent of `N` | Interactive |
| `GET /api/places`, `GET /api/resolve` | Single-tx direct SQLite lookup using `card_identity`, `coordinates`, `card_handles`, `card_styles`. Zero `Snapshot` calls or retries. | `O(\|targets\|)` | Interactive |
| `GET /api/styles?bindings=1` | Direct single-tx `card_style::read_archive_styles(&tx)` + stamp. Zero `Snapshot` calls. | `O(\|bindings\|)` | Interactive |
| `GET /api/overview` | Single-tx `CatalogCache`: read `ArchiveStamp` + 174 `(tree_id, tree_rev)` rows; reuse unchanged `TreeSummary` entries; recompute only dirty Trees using indexed range query (`src/read.rs:1720–1744`) for Topic/Literature and Filing join for Connection trees; aggregate workspace totals from summaries; attach `broken_count` + `broken_as_of` from async `BrokenCache`; opaque revision-based refresh token instead of full-text SHA-256. | `O(T + Σ size(d))` for dirty set `D` (typically 0–1 Trees) | Interactive |
| `POST /api/connection` (`list_connection_trees`) | Remove both `snapshots.read_cached` calls (`gui.rs:3748,3777`). Accept any top-level `attached_to` (Literature, Topic `0`/`1`, standalone Connection `~4`, or UUID). Key `ConnListCache` by `(archive_id, reset_gen, connection_list_writes)` + normalized filter; nonblocking cache insert. | `O(1)` cached; `~400 ms` cold on Heavy | Interactive (hit) / Heavy (miss) |
| `GET /api/tree[?view=stations]` | Single-tx `tree_in_tx()`: indexed address range for Topic/Literature (`[0/, 00)`/`[1/, 10)` safely exclude `0~1`/`1~1`; `16 ms` for 966 Cards, `135–175 ms` for 7,368 Cards), Filing join for all Connection trees (`~4`, `~4~1`, `1~1`, `Hart1995~1`), batched `json_each(?1)` for foreign mounts/links; keep `view=stations` lean (no eager `elsewhere`/`crossings` fan-out); cached in `TreeCache` (6 entries + byte cap, preserving `stations` view key). | `O(K + E_K)` (+ overlapping foreign shapes on Literature/Topic Maps) | Heavy (miss) / Interactive (hit) |
| `GET /api/broken` & Overview broken count | Share `read.rs:2216–2300` indexed target classification (`broken_targets` + `broken_count` via `links_by_target` preserving multiplicity + aliases + Term-head checks). Cache by `content_revision`; Overview shows last completed count + `broken_as_of` without blocking Interactive threads. | Indexed `links_by_target`; full body parse only for actual broken sources | Heavy |
| `GET /api/locks` | Default `GET /api/locks?summary=1` uses `tree_lock::active_summary` (`< 10 KB` when 0 active Locks) + compact historical headers; `GET /api/locks?id=<n>` loads retained members/pins lazily when user expands a historical `<details>`. Fault recording moves to Writer lane; final check + export share one transaction. | `O(\|active_locks\|)` | Interactive |
| `GET /api/distant` | Scoped `distant_in_tx()` reusing `read.rs:2528–2543` register lookup; skips Model scan when `terms.is_empty()` (`0` Hub Cards in live archive); sparse partial index `cards_model_heads` if registers grow; Bridge helper runs strictly *outside* SQLite tx. | Scoped to Card + register (+ Model heads if needed) | Heavy |
| `GET /api/sky` | On-demand SQL projection (`cards` metadata without `text`, `links`, `coordinates`) using temporary dense `u32` maps discarded after serialization; single cached generation; coalesced frontend refresh. | `O(N + E)` on demand only | Heavy |
| `GET /api/search` | **Per-Tree Folded-Text Shards (`SearchCache`) + Optional Bilingual Signatures** (detailed in §4.4). | `O(changed_shard)` update; `~10–60 ms` warm bilingual query | Heavy |

### 4.4 Bilingual Chinese + English Search Algorithm (`SearchCache`)

Astra's live read-only experiment on the `167,919`-Card corpus (`309.2 MiB` compact folded searchable text) established both the exact memory budget and the superiority of a **per-tree sharded folded-text cache** with an optional **4,096-bit (512-byte/Card) bilingual signature** (setting 2 deterministic bits per basic Han unigram, adjacent Han bigram, and ASCII alphanumeric trigram):

| Query (Live `168k` Corpus) | Cards Passing Signature | True Matches | Contiguous Byte Scan | Signature + Exact Verification |
|---|---:|---:|---:|---:|
| `growth` (English) | 1,593 | 1,490 | 39–42 ms | **8–12 ms** |
| `均衡` (2-char Chinese) | 10,184 | 9,625 | 202–213 ms | **32–36 ms** |
| `模型` (2-char Chinese) | 22,265 | 21,010 | 157–172 ms | **48–59 ms** |
| `行会` (2-char Chinese) | 2,398 | 402 | 108–111 ms | **11 ms** |
| `经` (1-char Chinese) | 42,415 | 39,412 | 126–131 ms | **80–85 ms** |

**Design & Exact Semantics:**
```rust
struct SearchShard {
    tree_id: String,
    tree_rev: u64,
    docs: Vec<SearchDoc>,              // local byte ranges for address, title, body + title_chars + flags
    bytes: Box<[u8]>,                  // contiguous lowercased UTF-8, separated by field (no cross-field match)
    signatures: Option<Box<[[u64; 64]]>>, // optional 512 B/Card (82 MiB @ 168k; 244 MiB @ 500k)
}
```
1. **Zero full-archive invalidation on edits:** Each shard is keyed by Filing `(tree_id, tree_rev)` (so refiled natives like `1~1#4` in `~4~1` live in their Filing Home's shard while retaining their permanent Handle alias). Editing a Card in one tree rebuilds only dirty shards while **all unaffected shards stay warm**. (Because `tree_rev` also covers cross-tree projection dependencies, a cross-tree link or mount edit may conservatively refresh affected dependency shards; avoid introducing a separate search revision column unless M7 benchmarks prove it needed.)
2. **Exact semantic preservation:**
   - Store `title_chars: u32` in `SearchDoc`, eliminating the `168k` `self.parsed[&card.address]` `BTreeMap` lookups per query (`ops.rs:3695`).
   - Add sparse partial index `CREATE INDEX cards_restatement_entries ON cards(row_id) WHERE is_restatement = 1;` (and track restatement flag per shard) so `entry::restatement_sections()` drops from `168k` body scans to `O(|restatement_cards|)`.
   - **Zero false negatives:** Signature filter applies *only* to the lexical candidate path for terms having supported grams (exact scan fallback for single punctuation, math symbols, Japanese/extended Unicode); every surviving candidate is verified against the exact existing Rust substring scorer, caps (5 non-overlapping body hits), bonuses, tie-breaking, and `entry::search` register/Hub/Model/alias/fold rules.
   - **Lean-first gate:** Benchmark Rust `memchr::memmem` contiguous scan on `SearchShard.bytes` first; enable the 512-byte signature array *only* if measured warm 2-char Chinese queries exceed budget (and allow evicting signatures before folded bytes under memory pressure at 500k Cards).

### 4.5 Execution Isolation & SQLite Concurrency

| Lane | Threads | Responsibilities |
|---|---:|---|
| **Interactive** | 4 | `/api/ping`, `/api/overview`, `/api/card`, `/api/places`, `/api/resolve`, `/api/styles`, cached `list_connection_trees`, `/api/locks?summary=1` |
| **Heavy** | 2 | `/api/tree` (miss), `/api/sky`, `/api/search`, `/api/broken`, `/api/distant`, `/api/ask`, cold `list_connection_trees`, read prep of `/api/export` |
| **Writer** | 1 | Existing ordered GUI mutations + Lock fault recording |

- Transfer `Request` ownership via a bounded channel to Heavy *before* executing heavy work — an Interactive thread never waits synchronously on a Heavy thread.
- Preserve single-flight deduplication for identical Heavy jobs (Tree/Sky) without parking multiple threads on one build.
- Map genuine SQLite busy timeout / DB unavailability to HTTP `503` (preserving `400` for bad args and `409` for conflicts).
- Simplify `zt-gui-warmup` (`gui.rs:339`): stop running full `Snapshot::load`; warm only the archive stamp, 174-tree `CatalogCache`, style dictionary, and active-lock summary (cancellable on shutdown; never blocks Card reads).

### 4.6 Frontend Decoupling, Unified Subtrees, Coherence & Cancellation (`src/gui/app.js`, `src/spread.rs`)

1. **Decouple `watchForChanges()` (`app.js:14424–14459`):** Replace the 5-request `refresh()` storm and 3× `requireCoherent` retry loop with independent, targeted checks:
   - `appearance` changed (`appearance_writes` or `reset_gen` moved) → `syncAppearanceBindings()`
   - `spreads` changed (`spread_writes` moved, now also bumped by `spread::follow()` in `src/spread.rs:101`) → `syncSpreadsIfNeeded()`
   - `connection_list_writes` moved → `refreshConnectionListing()` (updates `state.connListing` keyed by `(archiveId, resetGen, connectionListWrites)`)
   - Currently selected Card/Tree's `tree_rev` changed → `reconcileSelection()` (otherwise **zero** Tree or Card re-fetches!).
2. **Unified `parentTreeContext()` & Non-Lockstep Subtree Switcher (`app.js:3117–3366, 3522`):**
   - Generalize `literatureBook()` / `literatureContext()` into one UUID-based `parentTreeContext()` supporting Literature, Topic (`0`, `1`), and standalone Connection (`~4`) parents, separating `state.conn` (Connection renderer) from `isAttached` (child subtree).
   - Remove the brittle global `(state.connTreesContentRevision ?? state.connTreesRevision) === book.revision` lockstep gate from `attachedSubtrees()`, `attachmentReady()`, and `subtreeCounts()`. Keep the last complete listing for `(archiveId, resetGen)` visible and interactive during same-generation background refreshes (disabling creation only on incomplete boot, archive reset, or deleted parent; server validates authoritatively on submit).
   - Fix Cabinet cross-workspace visibility (`app.js:3522`), nested `subdrawers()` + `N sub` pills across all three zones, breadcrumb/abbreviation `~` parsing (`5103, 5672`), empty-tree check (`3466`), and 3-role deletion fallback.
3. **Fix authoritative appearance bindings together (`app.js:743–761, 11440–11454, 14395–14402`):** Replace `bindingsContentRevision` with `bindingsComplete` + `(bindingResetGen, appearanceWrites)`. On content mutations that retire/delete styled Cards (`card_style.rs:108`), reconcile affected identities or advance an appearance signal cleanly without conflating content-only writes with appearance-only writes.
4. **Decouple Reader display from Map attachment (`app.js:3871–3943`):** Start `/api/card?at=...&places=1` and speculative `/api/tree` in parallel as today, but **commit and render the Reader Card immediately** once `/api/card` returns (`~20 ms`). When the Tree resolves (or from `preparedTrees`), verify minimal scoped compatibility `(reset_gen, card_id, host_tree_id, host_tree_rev)` (plus `coord_id` on stations, reading `host_tree_rev` from the Card's `places` projection so foreign mounts stay exact) — if incompatible due to a concurrent move, reconcile the Map once (never unbounded retry, never blocking Reader display).
5. **Fix cancellation & error-handling bugs:**
   - Propagate `AbortError` and reject malformed `200` JSON in `api()` (`app.js:276`).
   - Advance search ticket immediately on input (before 110 ms debounce), abort superseded search & preview fetches, and suppress `fail()` for aborted/superseded requests (`4496–4528, 4800–4816`).
   - Bound `resolve` hydration concurrency (`3810–3815`), replace unbounded Lock reload `while` loop (`12004–12016`), coalesce Sky invalidations (`4064, 8211–8239`), and make `heartbeat()` single-flight (`14325–14344`).
   - Keep full `portable.js` compatibility (versions 2–4, single-tree export; fix `connections.js:225` and `portable-rules.js:412` Direct-after-Side regexes and `linkFacts` path hints) by treating `tree_rev` / `connection_list_writes` / `broken_as_of` as optional live stamps.

---

## 5. Shippable Milestones (M5–M8) & Verification Plan

### M5 — Stop Concurrent-Write Read Starvation (Schema v5)
- **Scope:** `src/gui.rs`, `src/read.rs`, `src/connection.rs`, `src/spread.rs`, `src/gui/app.js`, `src/gui/browse_lag_tests.rs`.
- **Changes:** Interactive (4) + Heavy (2) + Writer (1) lanes; `open_gui_reader`; single-transaction `card_in_tx` (with pre-resolved `place_href`), `places`, `resolve`, `styles?bindings=1`; remove both Snapshot calls from `list_connection_trees` (temporary conservative invalidation until M6); eliminate global revision retry loops on migrated routes; fix `spread::follow()` `bump_spread_writes`; decouple Reader render from Map wait + fix `app.js:276` JSON abort propagation.
- **Gate:** Under continuous background commits (faster than 1/s), Ping, Card+Places, Places, Resolve, Styles, and Connection listing complete with **0 HTTP 400 revision-chasing errors** and **0 Snapshot rebuild waits**.

### M6 — Unified Attached Subtrees (v6), Scoped Tree Reads, Selective Refresh & Summary Locks
- **Scope:** `src/archive.rs`, `src/coord.rs`, `src/coord_lock.rs`, `src/connection.rs`, `src/link_index.rs`, `src/ops.rs`, `src/gui.rs`, `src/tree_lock.rs`, `src/mcp.rs`, `tools/zt-digest/src/audit.rs`, `src/gui/app.js`, `src/gui/connections.js`, `src/gui/portable-rules.js`, `src/gui/large_tree_tests.rs`.
- **Changes:** Single combined v5 → v6 migration (`SCHEMA_VERSION = 6`, `WRITER_EPOCH = 6`, epoch-5 startup registration in `archive.rs:64`, parent-first dump order in `coord.rs:3374`) adding `trees.tree_rev`, `tree_revision_writes`, `connection_list_writes`, and generalized 1-level attachment across Literature, Topic (`0`/`1`), and standalone Connection (`~4`); non-recursive `Handle::parse` & JS Direct-after-Side grammar fix; MC3 automatic reanchor fix (`literature_owns`); `DirtyTrees` contract; direct SQLite `tree_in_tx` (keeping `view=stations` lean with zero eager Crossings) + `TreeCache` byte cap; `CatalogCache` Overview; async `BrokenCache`; unified `parentTreeContext()` switcher, Cabinet nesting/cross-workspace visibility, decoupled `watchForChanges()` & `state.connListing` (no global lockstep), fixed `needsAppearanceBindings`/`effectiveStyleIds`; `GET /api/locks?summary=1` + lazy historical Lock details + Writer-lane fault recording.
- **Gate:** All 3 parent roles pass full subtree lifecycle, Lock, dump-replay, and GUI suites; editing Tree `X` leaves Tree `Y` cached, switcher interactive, `ConnListCache` warm on unmounted body edits, **0** `/api/styles?bindings=1` downloads, **0** Spread downloads, **0** full Snapshot rebuilds, and `< 10 KB` Locks summary when 0 active Locks.

### M7 — Bilingual Search Acceleration
- **Scope:** `src/ops.rs`, `src/entry.rs`, `src/archive.rs`, `src/gui.rs`.
- **Changes:** Sparse partial index `cards_restatement_entries`; lazy Filing-UUID `SearchShard` cache with `title_chars` (eliminating `168k` `BTreeMap` lookups); fix `entry.rs:1568,1603` entry-search Filing Home metadata; Rust contiguous byte-scan benchmark + optional 512-byte bilingual signature filter (Han unigram/bigram + ASCII trigram); scoped register/Model entry candidate loading.
- **Gate:** Exact differential equivalence against `Snapshot::find` and `entry::search` (apart from documented Filing Home correction) across `growth`, `均衡`, `制度`, `增长`, `模型`, `行会`, `经`, promoted Handles (`Hart1995~1#4`, `1~1#4`, `~4~1#4`), math/punctuation, and concurrent-write tests; unaffected shards stay warm.

### M8 — Global Views (`Distant` / `Sky`), Warmup Cleanup & 168k/500k Qualification
- **Scope:** `src/gui.rs`, `src/entry.rs`, `src/export.rs`, `src/gui/app.js`, `src/gui/portable-rules.js`, `scripts/gui-bench/`.
- **Changes:** Scoped `distant_in_tx` (fixing `entry.rs:2430,3600,3812` Filing Home in Distant/Ask, optional `cards_model_heads` partial index, Bridge helper outside SQLite tx); on-demand SQL `Sky` using `trees.root_card_id` and temporary `u32` maps; minimal `zt-gui-warmup`; promoted-Handle export resolution (`export.rs:77–84`) + Portable v2–4 regression tests; 168k & 500k concurrent-write qualification across all 3 parent roles.
- **Gate:** Zero mandatory full `Snapshot::load` on interactive GUI routes; portable viewer passes; concurrent-write benchmark passes at 168k and 500k Cards.

### Engineering Acceptance Targets (`168k` Cards Under Continuous Writes)

| Operation | Measured Before | Target (p95 Under Continuous Writes) |
|---|---:|---:|
| `GET /api/ping` (while Heavy lane saturated) | Starved | **< 100 ms** |
| `GET /api/card?at=...&places=1` | 33.5–185.1 s → HTTP 400 | **< 200 ms (0 × HTTP 400)** |
| `GET /api/overview` (unchanged / 1-Tree edit) | 8.0–22.9 s | **< 50 ms / < 200 ms** |
| `POST /api/connection` (`list_connection_trees`, cached) | 10.7–22.2 s | **< 100 ms** |
| `GET /api/tree` (`7,368` Cards, warm / cold) | 2.13 s idle / 116.9 s busy | **< 150 ms / < 1.5 s** (server) |
| `GET /api/search` (`growth` / 2-char Chinese, warm) | 1.86–71.91 s | **< 200 ms / < 350 ms** |
| `GET /api/locks?summary=1` (0 active Locks) | 559 ms / 3.02 MB | **< 100 ms / < 10 KB** |
| Subtree Switcher disappearances on unrelated writes | Hidden on lockstep miss | **0** |
| Unrelated `ConnListCache` rebuilds on unmounted body edits | Every content edit | **0** |
| Unnecessary `/api/styles?bindings=1` on content-only edit | 550 KB every poll | **0** |
| Full `Snapshot` rebuilds per ordinary Card edit | 1+ (`11–14 s` each) | **0** |
| Revision-chasing HTTP 400 failures under supported writes | Frequent | **0** |
