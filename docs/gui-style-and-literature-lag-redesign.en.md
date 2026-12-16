# ZT GUI Style, Highlighting, and Literature Tree Lag — Investigation, Proposal, and Redesign

Owner: Xingtong Chen  
Baseline: `E:\zet` (commit `0785cce6`, live archive `D:\zt`, `149,700` Cards: `8` Human, `~149.7k` AI agent; 23 History Literature trees with attached `~1` original-text Connection trees; largest books `atkinson2015lectures` with `6,766` Cards and `scheiner2022baghdad` with `4,406` Cards / `7,835` Coordinates)  
Scope: `src/gui.rs`, `src/ops.rs`, `src/card_style.rs`, `src/connection.rs`, `src/spread.rs`, `src/tree_lock.rs`, `src/hub.rs`, `src/gui/app.js`, `src/gui/layout.js`, `src/gui/connections.js`, `src/gui/portable.js`, `scripts/gui-bench/`

---

## Executive Summary

Live Chrome Browser MCP profiling of the `zt` GUI (`http://127.0.0.1:4717/`) on the `149,700`-Card archive shows severe lagging across four everyday workflows that emerged or intensified as the archive nearly doubled (from `80,204` to `149,700` Cards) with the addition of **Free Card Styles** and **attached `~1` original-text Connection trees** mounted into Literature trees:

1. **Card style edits freeze the GUI for `13.5–15.2 seconds` per click:** The actual SQLite style write (`POST /api/card/styles/add` or `remove`) finishes in **`59–62 ms`**, but triggers a **`11.7–13.2 s`** full-archive `Snapshot::load()` rebuild inside `GET /api/overview`, followed by a **`733–824 ms`** `list_connection_trees` N+1 SQL scan, global eviction of all cached trees in the browser, and a **`1.6–1.7 s` (`11.2 MB`)** full `/api/tree` re-download.
2. **Cold initial opening blocks for `12–13 seconds` (and `~650 ms` even warm):** Cold boot hits the same `12–13 s` full `Snapshot::load()` + double full-text SHA-256 wall on the first `/api/overview`; even with a warm Snapshot, `list_connection_trees` spends **`462 ms`** on boot.
3. **Opening large Literature trees takes `1.9–2.8 seconds` (`11.2–14.4 MB` JSON + `600–677 ms` main-thread freeze):** `scheiner2022baghdad` (`7,835` Coordinates) serializes `14.42 MB` uncached on every open (`1,481 ms` TTFB), and any style edit in another book evicts it from client memory.
4. **Intra-tree clicks and highlighting freeze the main thread for `149–358 ms`:** Clicking `/2` in already-loaded `scheiner2022baghdad` blocks the main thread for `358 ms` (`267 + 91 ms`) because `paintEdges()` scans all crossing lines on every `glide()` frame and hover when Crossings are enabled, while `content()` / `applyCardAppearance()` rebuilds node DOM on highlight-class changes. Constellation (`/api/sky`) adds a **`3.19 s` (`17.9 MB`)** load and **`1.13 s`** main-thread stall.

Following our live profiling, full code audit of ZT's highlighting and appearance architecture, a 5-pillar framework brief, an independent read-only audit by **Astra (`gpt-6.3-astra`, high effort)**, and a structured review round in which we **refuted six over-designs/over-definitions** from Astra's initial draft (all six accepted by Astra), this document presents the final, verified, lean redesign organized into **five pillars** and **four shippable milestones (M1–M4)**.

---

## 1. Empirical Baseline (Measured Live in Chrome via Browser MCP)

All measurements were captured directly against the live `zt` daemon (`http://127.0.0.1:4717/`, `D:\zt`, `149,700` Cards) using a non-invasive `PerformanceObserver` (`longtask`) and `fetch` timing wrapper in Chrome:

| Operation | Server Latency & Transfer | Browser Main-Thread Long Tasks (`>=50 ms`) | End-to-End Lag |
|---|---|---|---|
| **Add Card seal (`Star` on `atkinson2015lectures`)** | `POST /api/card/styles/add` `59 ms` → **`GET /api/overview` `13,188 ms` (`13.2 s`)** → `POST /api/connection` `824 ms` + **`GET /api/tree` `1,726 ms` (`11.24 MB`)** + `/api/card` `30 ms` (`139 KB`) | `79 + 186 = 265 ms` | **`~15.2 s`** |
| **Remove Card seal (`Star` off `atkinson2015lectures`)** | `POST /api/card/styles/remove` `62 ms` → **`GET /api/overview` `11,657 ms` (`11.7 s`)** → `POST /api/connection` `733 ms` + **`GET /api/tree` `1,609 ms` (`11.24 MB`)** | `94 + 152 = 246 ms` | **`~13.5 s`** |
| **Initial open (`#/`, warm daemon)** | Static assets `145 ms` (`app.js` `741 KB`, `app.css` `248 KB`), `/api/overview` `5 ms`, **`/api/connection` `462 ms`**, `/api/spreads` `11 ms` | — | **`~650 ms` warm / `~12–13 s` cold** |
| **Open `scheiner2022baghdad` (`4,406` Cards, `7,835` Coords)** | **`GET /api/tree` `2,174 ms` (TTFB `1,481 ms`, `14.42 MB`)**, `/api/card` `59 ms` (`31 KB`) | `135 + 420 + 122 = 677 ms` | **`~2.8 s`** |
| **Open `atkinson2015lectures` (`6,766` Cards)** | **`GET /api/tree` `1,900 ms` (TTFB `1,404 ms`, `11.24 MB`)**, `/api/card` `25 ms` (`139 KB`) | `92 + 327 + 181 = 600 ms` | **`~2.5 s`** |
| **Open attached `~1` subtree (`scheiner2022baghdad~1`, `4,910` Coords)** | `GET /api/tree?view=stations` `634 ms` (TTFB `496 ms`, `4.19 MB`) | `54 + 50 = 104 ms` | **`~0.75 s`** |
| **Return to `scheiner2022baghdad` AFTER styling a Card in `atkinson2015lectures`** | **`GET /api/tree` `1,580 ms` (`14.42 MB` re-fetched!)** (Without a write in between, returning was cached & instant) | `140 + 220 = 360 ms` | **`~1.9 s`** |
| **Intra-tree click `/2` in loaded `scheiner2022baghdad`** | `/api/card` TTFB `16 ms` (`15 KB`), total `376 ms` (delayed by JS block) | **`267 + 91 = 358 ms`** | **`~376 ms`** |
| **Intra-tree click `/2\|a` in `scheiner2022baghdad`** | `/api/card` TTFB `16 ms`, total `166 ms` | **`85 + 64 = 149 ms`** | **`~166 ms`** |
| **Intra-tree click `/1` in `atkinson2015lectures`** | `/api/card` TTFB `18 ms`, total `186 ms` | **`111 + 55 = 166 ms`** | **`~186 ms`** |
| **Open Constellation (`149.7k` Cards)** | **`GET /api/sky` `3,189 ms` (TTFB `1,910 ms`, `17.90 MB`)** | **`149 + 985 = 1,134 ms`** | **`~4.3 s`** |
| **ROOT Desk / Switch to AI agent workspace** | — | `111 ms` / `67 ms` | **`~100 ms`** |

### Byte Breakdown of the `14.42 MB` `/api/tree?id=scheiner2022baghdad` Payload

| JSON Key | Size | Count / Composition |
|---|---:|---|
| `cards` | `5.01 MB` | `4,406` full Card summaries |
| `coordinates` | `4.41 MB` | `7,835` Coordinate rows (repeating host, Home tree, permissions, style IDs, and legacy aliases) |
| `crossings` | `1.87 MB` | `~1` stations, structure lines, `exits` + `exits_by_coord`, duplicated `placement_id` aliases |
| `coordinate_cards` | `1.73 MB` | `2,359` full summaries of mounted `~1` original-text Cards |
| `elsewhere` | `1.40 MB` | `2,359` cross-tree occurrence lists repeating external host metadata |
| **Total** | **`14.42 MB`** | Re-serialized from scratch on every uncached open |

---

## 2. Comprehension of Highlighting & Free Card Styles in ZT

ZT's visual highlighting system spans **two distinct layers** that are currently tangled together in both caching and DOM rendering:

### 2.1 Persistent Appearance — Free Card Styles (`src/card_style.rs`, `src/ops.rs`, `src/gui/app.js`)
- **Storage model:** Each Workspace owns a style library (`card_styles`: `style_id`, `name`, optional `#rrggbb` `fill`, optional `#rrggbb` `edge`, optional sanitized `svg`).
  - **Surface style** (`svg IS NULL`): tints the Card face (`--zt-fill`) and/or draws a right edge bar (`.zt-edge-bar`, `--zt-edge`). SQLite triggers enforce **at most one surface per Card** (`surface_style_conflict` `409`).
  - **Seal style** (`svg IS NOT NULL`, including pure icon styles with null colors): rendered as a small `.zt-seal` box on the Card's top row (`.zt-seals`), inheriting paint via `currentColor` / `--seal-ink` / `--seal-body`. Any number of seals may bind to a Card (`card_style_assignments`, keyed by `(card_id, style_id)`).
  - **Tree style** (`tree_style_assignments`, keyed by `tree_id`): sets a Tree's ink (`--tree-ink`), drawer/stamp color, Home seal (`.zt-home-seal`), and foreign-card origin stripe (`.zt-origin-stripe`) / root fill.
- **Identity invariant:** Card styles follow permanent `card_id` (UUID) across moves, refiles, and secondary mounts; Tree styles follow permanent `tree_id`. Locks and pins do **not** govern appearance.
- **Rendering path (`app.js:736–925`):** `cardAppearance()` resolves `surfaceStyle`, `cardSeals` (suppressing a Card seal if identical to the Home tree's seal), `treeStyle`, `hue`, and `foreign`. `applyCardAppearance()` strips and re-creates `--zt-fill`, `--zt-edge`, `.zt-edge-bar`, `.zt-origin-stripe`, `.zt-seals`, `aria-description`, and tooltip text, with LOD caps (`slip`: 1, `near`/`tcard`: 2, `focus`: 6, Reader: unbounded).

### 2.2 Transient Navigation & Relation Highlighting (`src/gui/app.js`, `src/gui/layout.js`, `src/gui/connections.js`)
- **Focus lens roles:** `ZtLayout.focusLens()` assigns each visible node a role (`role-focus`, `role-path`, `role-linked`, `role-context`), LOD (`focus`, `near`, `slip`), and linked classes (`in`, `out`, `on-table`, `in-span`, `pending-target`).
- **Edge & Crossing highlighting (`paintEdges()`, `app.js:5708–5819`):** Draws structural tree edges, Pointer Link arcs (`e-link out|in`, nearest `ARC_LIMIT = 10` full, rest `faint`), Term arcs (`e-term`, dotted), Tree connections (`e-cross conn hot`), Crossings (`CONN.visibleCrossings()`), and hover peek arcs (`e-link peek`, `e-term peek`).
- **Why the two layers clash today:**
  1. On the **server**, persistent appearance is folded into the global `Snapshot`, `archive_revision`, and `Snapshot::fingerprint()`, so toggling one seal invalidates all `149.7k` parsed Cards and all cached Trees.
  2. On the **client**, transient highlight classes (`role-*`, `in`, `out`) are baked into `content()`'s DOM-rebuild signature (`el.dataset.sig`), so moving the Pointer tears down and re-runs `el.replaceChildren()` + `applyCardAppearance()` (including XML-parsing every SVG via `buildSafeSvg()`) on nodes whose actual Card content did not change!

---

## 3. Verified Root-Cause & Bug Audit (Combined with Astra)

All root causes and bugs below were verified directly against `E:\zet` (`0785cce6`):

### 3.1 Server-Side Bottlenecks & Bugs
1. **Monolithic `Snapshot::load()` rebuilt on every write (`src/gui.rs:756–957`, `src/ops.rs:2173–2378`):**
   - `Snapshots::read()` invalidates the entire `149.7k`-Card `Snapshot` whenever SQLite `PRAGMA data_version` moves, and `App::answer_write()` sets `state.wanted = version` so the next read waits for a full rebuild.
   - **Verified exact work (with Astra's correction on parse count):** Cold overview runs `load_cards()` over all `149.7k` full texts, `parse_card_text()` once per Card, **two** full-archive `LinkBody::parse()` passes (inbound indexing + `lifecycle.broken_link_count()`), **four** simultaneous copies of Card text/bodies in memory (`cards[i].text`, `by_address[addr].text`, `parsed[addr].body`, `lifecycle.cards[i].body`), and **two** full-text SHA-256 passes (`snapshot.fingerprint()` + `snapshot.tree_prints()`). During a rebuild, the old `Arc<GuiSnapshot>` stays alive simultaneously, doubling peak RAM and allocator pressure.
2. **Hidden Spread-save rebuild bug (`src/spread.rs:49–67`):**
   - `spread::compare_and_save()` writes `gui_spreads` to `metadata` without advancing `archive_revision`, yet still moves SQLite `PRAGMA data_version`. Saving or dragging a Card on the Table therefore triggers the exact same `12–13 s` full `Snapshot` rebuild!
3. **Lock integrity coherence bug & hidden full-archive scan (`src/tree_lock.rs:2820–2845`, `3502–3697`; `src/gui.rs:1532–1572`):**
   - `App::overview()` opens a **separate** DB connection after `Snapshots::get()` to call `tree_lock::active_summary()`, so a concurrent write can mix `Snapshot` revision `R` with Lock summary revision `R+1`.
   - When active Locks exist, `active_summary()` → `check()` calls `stored_cards()`, re-reading full text of every Card from SQLite a second time.
4. **N+1 SQL queries in `list_connection_trees` (`src/connection.rs:3972–4065`):**
   - Iterates all Connection trees (`25+` trees, `~60k+` Coordinates) and issues `>5` SQL queries per tree (`host_locked`, `root_title`, `COUNT/COUNT(DISTINCT)` join over `coordinates` + `card_identity`, `coordinate_edges` count, parent lookup), costing **`462–824 ms`** on boot and every `refresh()`.
5. **Uncached, redundant `/api/tree` construction (`src/gui.rs:1813–2001`, `src/connection.rs:1139–1165`, `4585–4810`):**
   - `tree_cards_raw()` re-runs `snapshot.summary(card)` (parsing Links, allocating intermediate outbound objects, computing excerpts/model/term fields) for all `4,406–6,766` Cards on every request because `Snapshot.summaries` is cold without `/api/graph`.
   - `connection::edge_value()` executes per-endpoint identity + full Card load + `parse_card_text()` N+1 queries.
   - `projections()` loads full `TreeShape` for every foreign tree (including non-Connection Topic/Literature trees that never enter `crossings_of()`).
   - `card_places_lightweight()` (`src/connection.rs:4590`) re-reads the entire `ArchiveStyles` from SQLite on every `/api/card?places=1` call instead of reusing the Snapshot's styles.
6. **Full-archive Hub scan on every Card read (`src/gui.rs:2458`, `src/hub.rs:720–733`):**
   - `hub::hubs_of()` scans all `149.7k` Cards on every `/api/card` request instead of lazily caching `hub::hub_index()` on the Snapshot.
7. **`tree_prints()` vs `fingerprint()` inconsistency (`src/ops.rs:2450–2616`):**
   - `tree_prints()` hashes only filing-tree Card content/locks and omits styles, Coordinate topology, foreign mounts, and crossings, while `fingerprint()` includes global revision and styles. Simply removing `sameRevision()` from client cache pruning would therefore introduce stale-tree bugs unless appearance and content revisions are cleanly separated.
8. **Constellation `/api/sky` reparsing & handle parentage bug (`src/gui.rs:2185–2249`):**
   - Calls `LinkBody::parse()` over all `149.7k` Cards on every call and derives parent via `parent_location(card.address)`, which fails for native Connection Cards with permanent Handles (`Book~1#17`), hanging them flat under the root.

### 3.2 Client-Side Bottlenecks & Bugs
1. **Unconditional `invalidateArchiveReads()` trap (`src/gui/app.js:283`):**
   - `api()` calls `invalidateArchiveReads()` after **every** POST except `'spreads'`, wiping `preparedTrees` *before* the style picker even receives its response!
2. **Global `refresh()` after every style click (`src/gui/app.js:3780–3960`, `10874–10954`, `11154–11173`):**
   - `openStylePicker` → `enqueue()` discards the mutation's returned `{card_id, style_ids, archive_revision}` and calls `await refresh()`, which triggers `/api/overview`, `clearCardCache()`, `prunePreparedTrees()` (evicting **all** cached trees via `!sameRevision`), `list_connection_trees`, `/api/spreads`, and full `/api/tree` re-download.
   - `renderedBody()` (`app.js:8158`) keys on `card.archive_revision`, so toggling a seal evicts the 8-entry rendered Markdown/KaTeX cache!
3. **Full crossing scan on every glide frame & hover (`src/gui/app.js:5708–5819`, `src/gui/connections.js:467–493`):**
   - When `Crossings` is ON (`state.crossEdges === true`, persisted in `localStorage` `zt-cross-edges`), `CONN.visibleCrossings()` returns `index.all` (all `2,400–4,000` crossing lines) on every `glide()` animation frame and every hover. Furthermore, `glide()` paints edges on its final frame and then calls `cull()`, duplicating the final edge paint.
4. **Full DOM teardown on highlight changes & repeated `buildSafeSvg()` (`src/gui/app.js:168`, `812–888`, `5317–5484`):**
   - `content()` and `stationContent()` compute `cardAppearance()`, `placesOf()`, `placesKey()`, `appearanceSignature()`, and `JSON.stringify(exits)` *before* checking `el.dataset.sig`, and include `n.role`, `linkedIn`, `linkedOut` in `el.dataset.sig` — triggering `el.replaceChildren()` + `applyCardAppearance()` + XML SVG re-parsing on highlight-only changes.
   - Rapid clicks reset the shared `settleMarks()` 400 ms timer, letting `leaving` DOM nodes accumulate until clicks pause.
   - `applyTreeInk()` (`app.js:900–908`) sets `--tree-ink` when a color exists but never removes it when clearing a Tree style back to automatic ink.
   - **Correctness bug on repeated mounts (`app.js:5907–5911`):** A foreign mounted Card falls back to filtering `card.inbound` (capped at 50 by the server), silently dropping in-host sources beyond 50.
5. **Constellation client overhead (`src/gui/app.js:7458–7795`):**
   - `unpackSky()` converts numeric target indices back to address strings and allocates `149.7k` rich JS objects; `pick()` linearly scans all `149.7k` dots on every pointer move.

---

## 4. Refutation of Astra Over-Design & Over-Definition

During our review round with Astra (`gpt-6.3-astra`), we audited Astra's initial 2,300-line draft and **explicitly refuted six over-designed / over-defined proposals**. Astra accepted all six simplifications while contributing concrete safeguards that we retain in Section 5:

| # | Astra Initial Proposal | Why Refuted (Over-Design / Over-Definition) | Lean Replacement Adopted |
|---|---|---|---|
| **1** | **Dual `/api/tree?format=compact` (`format: 2`) positional-tuple wire schema** (`[coord_id, card_index, parent_index, ...]`), dual decoders (`decodeCompactTree` / `decodeLegacyTree`), and `normalize_legacy == normalize_compact` test harness | Doubles server serialization and JS decoding, ruins DevTools readability, and risks drift with Portable Export. On `127.0.0.1` loopback, once server TTFB drops from `1.48 s` to `<100 ms`, transferring `4–6 MB` of clean JSON takes `~20–30 ms`. | Keep **one readable JSON schema** on `/api/tree`, slimmed in place: hoist constant `homes[tree_id]` & host permissions, strip duplicate `placement_id` aliases and style fields from GUI responses (keeping MCP `get_tree_coordinates` intact), lean connection endpoints, and server-side caching. |
| **2** | **9-factor `projection_fingerprint` + `GET /api/tree?known=<fingerprint>` (`{unchanged: true}`) wire protocol** + server-side partial cross-tree dependency tracking | Over 95% of observed cache evictions came from appearance writes bumping global `archive_revision`. With `content_revision = archive_revision - appearance_writes`, appearance edits already preserve all `preparedTrees` with **zero** network calls. | Key server tree LRU `(tree_id, view)` and client `preparedTrees` by **`content_revision`** (plus archive identity & generation). Accept conservative invalidation on genuine content edits; cache serialized content payloads separately from the volatile `archive_revision` envelope. |
| **3** | **Separate SQL `read_catalog()` + two-phase "pending" `overview` UI state machine** (returning pending broken/lock states completed later by the 4 s poll) | Deep links (`#/card/...`) and the first book click still require `Snapshot`. A two-phase pending overview duplicates catalog SQL and introduces half-populated Lock/Broken UI states. | First optimize `Snapshot::load()` itself (1× Card text via `Arc<str>`, 1× Link parse, 1× digest, coherent Lock reuse) and run **async warm-up of Snapshot + overview on `gui::start()`** through the existing single-builder cache. Revisit SQL-only reads only if post-content-edit cold loads still exceed budgets after measurement. |
| **4** | **UX-changing 400-node linked-lens cap + new expansion affordance (§6.5); 10-field `el.ztRender` sub-versioning engine; 2-layer `placesOf` cache** | Live Chrome profiling of the `358 ms` click stall showed only `~40–60` `.node` elements on screen — unbounded lenses were not the cause. 10-field versioning and dual places caches are over-engineered. | Keep existing lens UX. Move highlight classes (`role-*`, `in`, `out`, `on-table`) **before** `el.dataset.sig`; control `.zt-origin-stripe` visibility in CSS; separate `applyCardAppearance()` with cached safe SVG templates; add a 1-line single-place fast path in `placesOf()` + `overviewTreesById.get()` in `treeName()`. |
| **5** | **Stripping all non-root titles from `/api/sky` + async `/api/resolve` hover flicker; 5-TypedArray rewrite; upfront dual-canvas compositing** | Async hover title fetching degrades UX with address-then-title flicker; mandatory TypedArrays and dual canvases add complexity before measuring single-canvas grouped drawing. | Keep titles in `/api/sky`, use precomputed Snapshot links (0 extra `LinkBody::parse`), cache `/api/sky` by `content_revision`, fix native Connection Card parentage, keep numeric indices in plain JS arrays, add **2-stage tree-disc `pick()`** + rAF hover coalescing. Add a base canvas only if measured hover redraw exceeds `16 ms`. |
| **6** | **9-phase roadmap (P0–P8) including speculative P8 (`link_index::Changes` incremental Card-edit patching), 15-row arbitrary p95 matrix, and 13 bespoke `probe.js` timing marks** | Partial in-memory patching of Reverse links, Term heads, Hub/Model indexes, and Broken counts is a major bug factory for infrequent text edits; 15 arbitrary p95 numbers and 13 custom marks are brittle. | Drop P8; collapse into **4 shippable milestones (M1–M4)** guarded by **12 deterministic structural assertions** and **6 human-facing end-to-end budgets**. |

---

## 5. Final Consolidated Architecture & Technical Design

### 5.1 Architecture Overview

```mermaid
flowchart LR
    subgraph DB["SQLite (zt.sqlite3)"]
        ST["metadata: archive_id, archive_revision (R), appearance_writes (A), spread_writes (S)"]
        DATA["cards, coordinates, links, locks, card_styles, gui_spreads"]
    end

    subgraph Daemon["zt GUI Server (src/gui.rs)"]
        PROBE["Snapshots (1 probe conn + 4-field ArchiveStamp)"]
        CORE["Arc&lt;SnapshotCore&gt;\n(keyed by content_revision = R - A)"]
        APP["Arc&lt;ArchiveStyles&gt;\n(reloaded cheaply on ΔA > 0)"]
        TCACHE["TreeCache LRU (4-6)\n(tree_id, view) -> content JSON"]
        SKYCACHE["SkyCache\n(keyed by content_revision)"]
        WARM["gui::start() async warm-up\n(Snapshot + overview)"]
    end

    subgraph Browser["Browser GUI (src/gui/app.js)"]
        ASTORE["Appearance Store\n(definitions, cardBindings by card_id, treeBindings by tree_id)"]
        PLRU["preparedTrees LRU (6)\n(valid while content_revision matches)"]
        MAP["Map Renderer\n(drawn-endpoint crossingCandidates,\nclass-only highlight toggle,\ncached safe SVG templates)"]
    end

    ST --> PROBE
    DATA --> CORE
    DATA --> APP
    WARM --> PROBE
    PROBE --> CORE
    PROBE --> APP
    CORE --> TCACHE
    CORE --> SKYCACHE
    APP -->|"/api/styles?bindings=1 & POST deltas"| ASTORE
    TCACHE -->|"/api/tree (slim readable JSON)"| PLRU
    ASTORE --> MAP
    PLRU --> MAP
```

---

### 5.2 Pillar 1 — Four-Field `ArchiveStamp`, Decoupled `SnapshotCore`, & Fast Single-Pass Reconstruction

#### 5.2.1 Four-Field `ArchiveStamp` (Separating Content, Appearance, and Spreads)
Keep `archive_revision` (`R`) as the authoritative transaction revision in `metadata`, and add two lightweight integer rows in `metadata` (no new tables or indexes):
- `appearance_writes` (`A`): incremented inside `ops::style_transaction()` (`src/ops.rs:396`) **only when `changed == true`**, in the same SQLite transaction as `bump_revision(&tx)` (so all 7 style mutations advance both `R` and `A`).
- `spread_writes` (`S`): incremented inside `spread::compare_and_save()` (`src/spread.rs:49`) immediately after `store(&tx, &doc)` **only on actual changed saves** (never inside `spread::follow()`, which already runs inside revision-bumping structural Card transactions; unchanged retries and conflicts advance nothing).

Define:
```rust
struct ArchiveStamp {
    archive_id: String,
    revision: u64,          // R
    appearance_writes: u64, // A
    spread_writes: u64,     // S
}
// content_revision = R.checked_sub(A)
```

| Operation | ΔR | ΔA | ΔS | Server Action on Next Read |
|---|---:|---:|---:|---|
| Card/Tree/Definition style edit (changed) | `+1` | `+1` | `0` | **Reload `ArchiveStyles` only (`~1–5 ms`), reuse `Arc<SnapshotCore>`** |
| No-op style edit / `409` conflict | `0` | `0` | `0` | Zero work |
| Spread save (`POST /api/spreads`, changed) | `0` | `0` | `+1` | **Retain `SnapshotCore` & `ArchiveStyles`, advance probe version** |
| Mixed external style + Spread writes | `+1` | `+1` | `>=1` | **Reload `ArchiveStyles` only, reuse `Arc<SnapshotCore>`** |
| Card edit, Lock, Coordinate, Move, Delete | `>=1` | `0` | `0` | Rebuild `SnapshotCore` (fast single-pass) |
| Unexplained `data_version` move (`ΔR=0, ΔA=0, ΔS=0`, e.g., raw SQL) | `0` | `0` | `0` | **Conservative full rebuild + bump `reset_gen` so server/client caches clear** |

**Exact classification & coherence rules (`src/gui.rs` `Snapshots::read()`):**
1. Keep the existing persistent probe connection (`PRAGMA data_version`), single-builder mutex + `Condvar`, and `wanted` read-your-own-write floor (sampling probe version *before* the read transaction so a later external write is never tagged with an older snapshot).
2. When `data_version` moves, open **one** SQLite read transaction, read `ArchiveStamp`, and classify:
   - `archive_id` changed, counters regressed, or `R < A` → full reset (`reset_all`).
   - `new.content_revision() != old.content_revision()` → rebuild `SnapshotCore` + `ArchiveStyles` + Lock summary inside the same read transaction.
   - `new.appearance_writes > old.appearance_writes` → reload `ArchiveStyles` only (`Snapshot::with_styles(stamp, styles)` reusing `Arc::clone(&core)`).
   - `new.spread_writes > old.spread_writes` → retain current `Arc<GuiSnapshot>`, update cached `stamp` and `probe_version`.
   - Otherwise (unexplained raw SQL modification) → conservative full rebuild, clear `TreeCache` & `SkyCache`, and increment an in-memory `reset_gen` exposed in `/api/overview` so browsers reset `archiveReadGeneration`.
3. **Supported-writer boundary:** Under ZT's CLI/MCP/GUI write protocol, every content/Lock/coordinate write advances `R`. Raw unversioned SQL combined with a legitimate style/Spread write is documented as outside the incremental classification guarantee; isolated raw SQL (including warm-cache `browse_lag_tests.rs:405`) is caught by the conservative fallback.

#### 5.2.2 Decoupled `SnapshotCore` & Fast Single-Pass Construction (`src/ops.rs`, `src/tree_lock.rs`, `src/hub.rs`)
Split `Snapshot` into:
- `core: Arc<SnapshotCore>`: immutable Cards (`text: Arc<str>` to eliminate 4× full-text duplication across `cards`, `by_address`, `parsed`, and `lifecycle`), single-pass parsed envelopes & `CardLinks` (computing outbound targets, inbound/reverse/term sets, relation kinds, and `broken_count` in **one** `LinkBody::parse` pass instead of 2+ passes), `filings`, `cards_by_tree`, `card_by_id`, lazy `hub_index` (fixing `hub::hubs_of()` scanning `149.7k` Cards per `/api/card`), Lock view, and per-Card framed SHA-256 `CardDigest` (computed once per Card so `fingerprint()` and `tree_prints()` hash 32-byte digests instead of hashing hundreds of MB of full Markdown text twice — never changing Lock/Reply authored fingerprints).
- `styles: Arc<ArchiveStyles>`: definitions, `card_styles`, `tree_styles`, replaced cheaply via `Snapshot::with_styles()`.
- **Coherent Lock summary (`src/gui.rs`, `src/tree_lock.rs`):** Compute `active_summary` inside the **same** read transaction as `SnapshotCore` (fixing the `R` vs `R+1` race), and avoid calling `stored_cards()` to re-read `149.7k` texts when verifying active Locks (reusing Snapshot Card data while preserving raw-storage integrity checks for malformed metadata).
- **Async Startup Warm-Up (`src/gui.rs` `gui::start()`):** Immediately after binding the loopback HTTP server, spawn a background warm-up that populates both `Snapshot` and its cached `overview` via the existing single-builder `Snapshots::overview()` path (no duplicate cache; first incoming HTTP request shares the in-flight build).

---

### 5.3 Pillar 2 — Surgical Client-Side Style Patching & Cache Coherence (`src/gui/app.js`)

1. **Exempt Appearance Routes in `api()` (`app.js:283`):**
   - Explicitly classify the seven appearance routes (`card/styles/add`, `card/styles/remove`, `card/surface`, `tree/style`, `styles/create`, `styles/update`, `styles/delete`) alongside `spreads`:
     - Do **not** call `invalidateArchiveReads()` on success.
     - Do **not** block them behind `spreads.flush()` (style writes cannot move or delete Spread members).
2. **Centralized Browser Appearance Store (`app.js`):**
   - Resolve every Card's styles by permanent `card_id` and every Home Tree's style by `home_tree_id` (never by mutable address, which can be reused after deletion):
     ```js
     const appearance = {
       revision: null,          // last authoritative archive_revision or appearance_writes
       definitions: new Map(),  // style_id -> style
       cardBindings: new Map(), // card_id -> string[] (explicit [] overrides embedded data!)
       treeBindings: new Map(), // tree_id -> string | null (explicit null overrides!)
       deleted: new Set(),      // deleted style_ids never resurrected by stale responses
     };
     ```
   - `effectiveStyleIds(card, occurrence)` checks `appearance.cardBindings.has(cardId)` (not truthiness!) before falling back to embedded `style_ids`. Same `.has(treeId)` rule for `treeBindings`.
3. **Surgical Local Commit (`openStylePicker`, `openStyleEditor`):**
   - Replace `await refresh()` after style writes with `commitAppearance(result)`:
     - Update `appearance.cardBindings` / `treeBindings` / `definitions` / `deleted` directly from the POST response `{card_id, style_ids, archive_revision, content_revision, appearance_writes}` (all style POSTs return these three stamps).
     - Serialize appearance writes across overlapping dialogs using one promise queue; preserve starter-creation success even if attachment fails; reconcile via `GET /api/styles?bindings=1` only if `content_revision` moved or a revision gap/conflict occurred.
     - Repaint only currently visible surfaces matching the changed `card_id` / `tree_id` / `style_id` (drawn Map `.node`s in `els`, Reader head, Rail drawers, subtree tabs, Table/Model/Study cards). **Zero `/api/overview`, zero `list_connection_trees`, zero `/api/tree` re-download, zero `preparedTrees` eviction.**
   - Fix `applyTreeInk()` (`app.js:900–908`) to `el.style.removeProperty('--tree-ink')` when a Tree style is cleared back to automatic palette.
4. **External Style & Multi-Tab Spread Sync (`watchForChanges()`, `GET /api/styles?bindings=1`):**
   - `/api/overview` returns `{revision, content_revision, appearance_writes, spread_writes, reset_gen, ...}`.
   - On the existing 4 s poll:
     - `reset_gen` moved or `content_revision` changed → normal `refresh()` (updates catalog, invalidates `preparedTrees`).
     - `content_revision` unchanged & `appearance_writes` increased → fetch `GET /api/styles?bindings=1` (compact sparse maps `{styles, card_styles, tree_styles}`), replace `appearance` store, repaint visible elements — **retain all `preparedTrees` and `renderedCards`!**
     - `content_revision` unchanged & `spread_writes` increased → fetch only `/api/spreads` and apply guarded `spreads.take()` (no full `refresh()`).
5. **Decouple `preparedTrees` and `renderedBody()` from Appearance Revision:**
   - Keep `preparedTrees` valid while `entry.generation === archiveReadGeneration && entry.content_revision === state.contentRevision` (preserving strict `archive_revision` coherence on writes, previews, confirmations, paging, exports, and Locks).
   - Key `renderedBody()` (`app.js:8158`) by `${card.card_id}:${card.content_revision}:${card.authored_fingerprint}:${card.workspace}` so toggling a seal never evicts KaTeX-rendered Markdown DOM!
   - **Mounted `~1` example:** Card `X` (Home `scheiner2022baghdad~1`, mounted 3× in `scheiner2022baghdad`) gets a Star seal → one entry in `appearance.cardBindings.set(X.card_id, [...])` → every visible occurrence updates immediately and off-screen occurrences render updated when scrolled in, with `0` Snapshot rebuilds and `0` tree downloads.

---

### 5.4 Pillar 3 — Grouped `list_connection_trees` & Slim, Cached `/api/tree`

1. **Single Grouped SQL Query for `list_connection_trees` (`src/connection.rs:3972–4065`):**
   - Replace the per-tree N+1 loop (`>5 × N` queries) with one CTE query aggregating `coordinates` + `card_identity` (`GROUP BY t.tree_id`) and `coordinate_edges` (`GROUP BY t.tree_id`) separately (preventing row multiplication), joining `trees` (parent `public_key`), `cards` (`card_title` with `text` fallback), and active `locks`.
   - Preserves `IS NOT` mounted counts (including retired identities), root exclusion from native/mounted, untitled root-handle titles, Unicode filtering, scope checks, and ordering.
   - Cache the GUI owner listing by `content_revision` and query options (bypassed completely on style/Spread writes).
2. **Readable Slim `/api/tree` — Single Schema, No Positional Tuples (`src/gui.rs`, `src/connection.rs`, `src/gui/app.js`):**
   - Keep **one readable keyed JSON schema** (no `format=2` tuple arrays, no dual decoders; keep MCP `get_tree_coordinates` contract intact):
     - **Hoist constants:** Emit a tiny `homes: { [tree_id]: { key, role, hue, can_style_tree } }` dictionary and host-level `can_edit_coordinate` once instead of repeating them on all `7,835` coordinates.
     - **Drop redundant fields on GUI tree responses:** Remove duplicate `placement_id` / `from_placement_id` / `to_placement_id` aliases, drop `exits` when `exits_by_coord` is present, omit per-row `style_ids` / `tree_style_id` (resolved by the appearance store), and omit null/default summary fields where safe.
     - **Lean connections & foreign shapes:** Replace `edge_value()`'s per-endpoint SQL+parse N+1 with lean endpoint IDs (matching `station_tree_raw()`); only build foreign `TreeShape`s when needed (skipping non-Connection hosts when not needed for crossings, or computing `elsewhere` without full shapes for single-mount foreign trees).
     - **Reuse single-pass `SnapshotCore` data:** Build summaries directly from precomputed `CardLinks` + cached excerpts (zero `LinkBody::parse` during `/api/tree`).
     - **Pass `ArchiveStyles` to `card_places_lightweight_with_styles()`** in `/api/card?places=1` and `/api/places` so Card reads stop re-reading style tables from SQLite.
   - **Server-Side `TreeCache` LRU (`src/gui.rs`):**
     - Cache `4–6` recent `(tree_id, view)` serialized **content-only** JSON bodies keyed by `content_revision` (with per-key single-flight sharing and outside the global Snapshot mutex).
     - Wrap the cached content body with the tiny volatile envelope (`archive_revision`, `content_revision`, `appearance_writes`) on response so cached projections never advertise stale transaction revisions after style edits.
   - **Portable Export Compatibility (`src/export.rs`, `src/gui/portable.js`):** Keep portable export versions 2–4 working offline unchanged (`normalizeCoordinateTree()` falls back cleanly when legacy aliases or inline `styles` are present).

---

### 5.5 Pillar 4 — Smooth Intra-Tree Clicking, Highlighting, & Hover (`src/gui/app.js`, `src/gui/connections.js`)

1. **Drawn-Endpoint `crossingCandidates()` Union (`src/gui/connections.js`, `src/gui/app.js:5766–5803`):**
   - Store monotonic `line.order` during `crossingIndex()` construction.
   - When `Crossings` is ON (`state.crossEdges === true`), instead of iterating `index.all` (`2,400–4,000` lines), collect unique candidate lines from `index.byEnd.get(id)` and `index.byEnd.get(pathOf(id))` across only the **`drawnIds` (`els.keys()`, ~30–60 nodes)**, filter by optional `sourceTreeId`, and sort by `line.order`.
   - Preserves the exact `els.has(from) || els.has(to)` visibility rule, focus/hover endpoint preference, repeated-coordinate logic, and lane assignment — verified equivalent by Astra across 1,200 synthetic cases (dropping candidate work from `3,429` lines to `~18` lines on a typical lens!).
2. **Separate Edge Selection from Per-Frame Geometry (`paintEdges()`):**
   - Split `paintEdges()` into:
     - `prepareVisibleEdges()` — runs on lens change, visible-set change, toggle change, or hover change (computes visible edges, endpoints, lanes, classes, and tooltips once).
     - `paintEdgeGeometry(plan, geometry)` — runs during `glide()` frames, updating `d` attributes **only** on paths whose endpoints moved, and eliminating the duplicate final-frame `paintEdges()` call when `glide()` hands off to `cull()`.
3. **Class-Only Highlight Updates & Cached Safe SVG Templates (`app.js:168`, `812–888`, `5317–5484`):**
   - Apply transient highlight classes (`role-*`, `in`, `out`, `on-table`) via `setClass()` **before** checking `el.dataset.sig`, and remove `n.role`, `linkedIn`, `linkedOut` from `el.dataset.sig` so clicking a neighbor never triggers `el.replaceChildren()` on unchanged cards.
   - Control `.zt-origin-stripe` visibility on foreign stations via CSS classes instead of adding/removing the element in `applyCardAppearance()`.
   - Cache validated SVG DOM templates in `sealTemplates: Map<style_id, SVGElement>` (cloned via `cloneNode(true)`, invalidated when that style's SVG changes) so `buildSafeSvg()` stops re-parsing XML on every seal render.
   - Clean up previous `leaving` elements immediately when a new navigation starts (preventing DOM accumulation during rapid clicking).
4. **Hot-Path Micro-Fixes:**
   - Add a fast path in `placesOf()` for single-place Filing Coordinates (`occurrence?.places === 1`), avoiding array merging/sorting on the majority of nodes.
   - Replace `treeName()`'s linear search over `overview.trees` with `state.overviewTreesById.get()`.
   - Fix the repeated-mount inbound truncation bug (`app.js:5907–5911`) by deriving in-host inbound sources from the prepared tree's local index rather than the 50-capped `card.inbound` slice.

---

### 5.6 Pillar 5 — Lean Constellation (`src/gui.rs:2185–2249`, `src/gui/app.js:7458–7795`)

1. **Server (`App::sky()`):**
   - Iterate precomputed `SnapshotCore` links (`0` additional `LinkBody::parse()` calls), keep titles in the response (zero hover flicker), and cache the serialized JSON in `SkyCache` keyed by `content_revision` (unaffected by style/Spread writes).
   - Fix native Connection Card (`Book~1#17`) parentage by walking its Filing Coordinate ancestry to the nearest same-tree Filing ancestor (falling back to the tree root if immediate parents are foreign mounts).
2. **Client (`sky` in `app.js`):**
   - Keep numeric indices directly in ordinary JS arrays (avoiding `unpackSky()`'s `149.7k` address-string expansions and object clones).
   - **Two-stage tree-disc `pick()`:** First test pointer distance against each tree's bounding circle `(cx, cy, r + hitRadius)`, then scan only dots in intersecting discs (preserving nearest-dot tie-breaking across overlapping discs).
   - Coalesce pointer hover to `requestAnimationFrame` and batch dot drawing by tree/style. (Add an offscreen base canvas **only** if post-change profiling shows hover redraw still exceeds `16 ms`.)

---

## 6. Four-Milestone Implementation Plan (M1–M4)

| Milestone | Scope | Primary Shippable Outcome |
|---|---|---|
| **M1 — Appearance & Spread Isolation** | 4-field `ArchiveStamp` (`R, A, S`); `SnapshotCore` + `ArchiveStyles` split; exempt 7 appearance routes in `api()` (`app.js:283`); browser `appearance` store (`card_id`/`tree_id`); surgical style patching & surface repaint; `GET /api/styles?bindings=1` + `spread_writes` poll sync; `content_revision`-keyed `preparedTrees` & `renderedBody`; `applyTreeInk` clear fix; `card_places_lightweight_with_styles` reuse | Card/Tree styling drops from **`13.5–15.2 s` → `≤150 ms`**; Spread saves trigger **`0`** Snapshot rebuilds; styling one book never evicts other cached books |
| **M2 — Fast Snapshot, Startup, & Catalog** | Single-pass `LinkBody::parse` & `Arc<str>` shared Card text; single-pass `CardDigest` SHA-256; coherent single-transaction Lock summary without redundant `stored_cards()`; async warm-up of Snapshot + overview on `gui::start()`; grouped SQL `list_connection_trees` + cache; lazy `hub_index` on Snapshot | Cold opening and genuine post-edit rebuilds drop by **`≥70%`**; `list_connection_trees` drops from **`462–824 ms` → `<30 ms` warm / `<150 ms` uncached** |
| **M3 — Slim Cached `/api/tree` & Smooth Map Interaction** | Single-schema readable slim `/api/tree` (hoisted `homes`, dropped aliases/styles, lean `edge_value`); server `(tree_id, view)` content-revision LRU; drawn-endpoint `crossingCandidates`; split `prepareVisibleEdges` / `paintEdgeGeometry`; highlight classes outside `el.dataset.sig` + CSS `.zt-origin-stripe`; cached safe SVG templates; bounded `leaving` cleanup; `placesOf` single-place fast path; repeated-mount inbound fix | Large book opening drops from **`2.1–2.8 s` → `<150 ms` cached / much faster cold**; intra-tree clicks drop from **`149–358 ms` → `<50 ms`** with smooth hover & glide |
| **M4 — Lean Constellation** | Precomputed Snapshot links in `App::sky()`; Filing-based native Connection parentage; `content_revision` sky cache; numeric client indices; 2-stage tree-disc `pick()`; rAF hover coalescing | Constellation opens in **`≤1.5 s`** with **`≤16 ms`** hover and zero extra archive Link parses |

---

## 7. Verification Checklist

### 7.1 Deterministic Structural Release Gates (Rust & JS Unit / Integration Tests)
1. **Appearance isolation:** Adding/removing a seal, setting/clearing a surface, setting/clearing a Tree style, or editing/deleting a style definition causes **0** full `SnapshotCore` loads, **0** archive Link parses, **0** `/api/tree` downloads, **0** `list_connection_trees` calls, **0** `/api/spreads` calls, and **0** Markdown re-renders.
2. **Spread isolation:** Saving/reordering a Spread (`POST /api/spreads`) causes **0** `SnapshotCore` rebuilds and **0** `ArchiveStyles` reloads; concurrent tabs sync via `spread_writes` without full `refresh()`.
3. **External & mixed coherence:** External MCP/CLI style writes and interleaved style + Spread writes reuse `Arc<SnapshotCore>`; genuine Card, Lock, or Coordinate writes invalidate `content_revision`-keyed caches.
4. **Unversioned raw SQL recovery:** Warm-cache raw SQL edits (`ΔR=0, ΔA=0, ΔS=0`) trigger full conservative rebuild, clear server `TreeCache`/`SkyCache`, and bump `reset_gen` so clients reset caches.
5. **Race & identity safety:** Late responses cannot resurrect deleted styles, overwrite newer revisions, or apply styles to a reused address belonging to a different `card_id`.
6. **Multi-coordinate fidelity:** A Card filed in `Book~1` and mounted multiple times in `Book` updates all visible occurrences immediately on style or Home-tree style edits, and clears `--tree-ink` cleanly on reset.
7. **Highlight DOM preservation:** Highlight-only transitions (`role-*`, `in`, `out`) rebuild **0** unchanged Card faces; `same_tree_click` performs **0** outline or crossing-index rebuilds.
8. **Crossing equivalence:** Drawn-endpoint `crossingCandidates()` matches full-scan selection for endpoints, ordering, lanes, exits, and source-tree filtering.
9. **Constellation fidelity:** `App::sky()` executes **0** `LinkBody::parse()` calls and parents native Connection Cards (`Book~1#17`) under their nearest same-tree Filing ancestor.
10. **Portable Export compatibility:** Offline portable exports (versions 2–4) retain full rendering, navigation, and appearance behavior.
11. **Lock & conflict safety:** All existing Lock integrity, `409 surface_style_conflict`, `409 spread_conflict`, and read-your-own-write tests pass.
12. **Benchmark fidelity:** Update `scripts/gui-bench/lens-bench.mjs` to include real Link neighborhoods and Literature coordinate summaries (fixing the current `null`-summary gap).

### 7.2 Human-Facing Performance Budgets (Measured on Representative `~150k`-Card Isolated Archive)

| Interaction | Observed Baseline (`149.7k` Cards) | Target Budget |
|---|---:|---:|
| Card or Tree style toggle | `13.5–15.2 s` | **`≤150 ms`** |
| Return to previously opened book (after styling another book) | `1.9 s` (`14.42 MB`) | **`≤150 ms`** (`0` bytes transferred) |
| Cached large-tree server response (`/api/tree`) | `1.3–1.5 s` TTFB | **`≤100 ms`** TTFB |
| Ordinary intra-tree click | `149–358 ms` long task | **No main-thread task `≥50 ms`** |
| Cold startup & post-content-edit reconstruction | `12–13 s` | **`≥70%` reduction** from baseline |
| Constellation first view & hover | `4.3 s` / full-scan hover | **`≤1.5 s`** first view / **`≤16 ms`** hover |
