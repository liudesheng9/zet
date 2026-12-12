# Literature-Subtree Highlighting, Tree Switching & Card Selection Lag Proposal (Combined Edition)

Owner: Xingtong Chen

| Field | Detail |
|---|---|
| **Status** | **Implemented** in zt 0.77.0 (designed with two rounds of Astra 6.3 audit) |
| **Date** | 2026-12-11 |
| **Repository Baseline** | `E:\zet` at `4e249747` (`zt 0.76.0`, feature baseline `ca3d0f38`, live archive `D:\zt`, `83,308` Cards) |
| **Design Review & Audit** | Two rounds with **Astra** (`gpt-6.3-astra`, `high` reasoning effort, standard tier; `ASTRA_SESSION=01a266e7-12f8-7060-88ab-97a5da2d66d3`), pruned for over-design (§3) |
| **Scope** | `src/gui/app.js`, `src/gui/connections.js`, `src/gui/layout.js`, `src/gui/app.css`, `src/gui/portable-rules.js`, `src/gui.rs`, `src/connection.rs`, `src/coord.rs`, `src/ops.rs`, `src/gui/browse_lag_tests.rs`, `src/gui/large_tree_tests.rs` |
| **Builds On** | [literature-connection-subtrees-proposal.en.md](literature-connection-subtrees-proposal.en.md), [gui-performance-redesign-proposal.en.md](gui-performance-redesign-proposal.en.md), [model-math-highlighting-lag-proposal.en.md](model-math-highlighting-lag-proposal.en.md), [gui.md](wiki/gui.md), [coordinates.md](wiki/coordinates.md) |

---

## 0. Executive Summary

Live Chrome (`browsermcp`) inspection of `bowman2007oxyrhynchus` (`1,842` Cards) and its attached Connection subtree `bowman2007oxyrhynchus~1` (`3,103` native Cards + root = `3,104` Coordinates, `0` mounted, `0` connections) reveals why switching between a Literature tree and its attached subtrees—and selecting Cards inside them—feels sluggish and exhibits highlighting/UI inconsistencies:

1. **Architectural discontinuity on Connection subtrees (`readStation` vs `readSelection`):** Topic and Literature trees reuse a 6-entry `preparedTrees` LRU and 24-entry `cardCache` (`readCardWithPlaces`), making warm tree switches `0` tree-HTTP requests. In contrast, `readStation()` (`src/gui/app.js:1932–1987`) bypasses **both** caches:
   - Switching to `bowman2007oxyrhynchus~1` transfers **8.03 MB** via `POST /api/connection` (`get_connection_tree`, `192–227 ms`) every single time, because `tree_page()` (`src/connection.rs:3899–3900`) serializes the full 3,104-station array **twice** (`coordinates` and `placements`), repeats legacy aliases and host metadata on every station, and re-parses all `3,104` Cards from SQLite while ignoring `GuiSnapshot` in RAM.
   - Clicking **any Card inside `bowman2007oxyrhynchus~1`** triggers `list_coordinates(at: place:<uuid>)` (`17–23 ms`) → `get_connection_tree` (**8.03 MB again**, `205–292 ms`) → full `CONN.mapTree` + `prepareTree` + `coordinateOutline` rebuild → uncached `card?at=...`, totaling **~280–380 ms** per click and repeatedly crossing the **300 ms** `showPending` threshold (flashing `.pending-target` / `.reader.pending` on ordinary intra-subtree clicks).
   - Clicking a `<key>~<k>#<m>` Handle link inside a Literature Card (e.g., `bowman2007oxyrhynchus/2|a|1` → `bowman2007oxyrhynchus~1#85`) adds an extra `list_coordinates` redirect hop.
2. **Whole-tree expansion & layout/reflow inefficiencies:** Toggling `Whole tree` (`#lens-toggle`) on `bowman2007oxyrhynchus` produced a **192 ms** main-thread `longtask`. Astra's Node analysis showed `map.render()` builds the union DOM of old + destination visibility before calling `glidePlan()` to decide whether to snap, while `cardMap` + `coordinateOutline` builds the tree outline twice (`CONN.outline` + `ZtLayout.outline` + rekey) and `stageTop()` forces layout reads inside `cameraTarget()` after DOM writes.
3. **Highlighting & control inconsistencies:** `#cross-source` (`All crossings` dropdown) is visible on `bowman2007oxyrhynchus` even when `crossings` is `{}` and `#cross-toggle` is hidden; `paintEdges()` applies `state.crossSourceTreeId` even when `state.crossEdges` is off; `exitsAt()` scans all crossing stations per lookup; `knownPlaces()` falsely sets `complete: true` on partial local rows while `card_places_lightweight` omits `edge`; `paintSpan()` and Map `sync()` maintain separate span sets; and `api()` write invalidation clears only `cardCache`, not `preparedTrees`.

Following a 4-pillar architectural framework designed here and audited across two rounds with **Astra 6.3** (`gpt-6.3-astra`, `high` effort), this combined proposal delivers a cohesive, low-risk fix with **zero database schema changes**, **no new endpoint families**, and **four Astra over-designs pruned**.

---

## 1. Empirical Chrome Baseline (`browsermcp`)

All live measurements below were captured in Chrome on `http://127.0.0.1:4717/#/card/bowman2007oxyrhynchus` against the running `zt 0.76.0` daemon (`D:\zt`, `83,308` Cards):

| Action / Surface | Observed Requests & Payloads | Observed Timing / Behaviour |
|---|---|---|
| Cold load `#/card/bowman2007oxyrhynchus` | `GET /api/tree?id=bowman2007oxyrhynchus` (`3.58–3.86 MB`), `/api/card` (`43.6 KB`), `/api/connection` (`list_connection_trees`, `1.5 KB`), `/api/overview` (`57.7 KB`) | `/api/tree`: `201–484 ms`; `JSON.parse`: `5.7 ms`; `ZtLayout.outline`: `5.4 ms` |
| Switch `bowman2007oxyrhynchus` → `~1` (`#/conn/bowman2007oxyrhynchus~1`) | `POST /api/connection` (`get_connection_tree`, `limit: 5000`, **8.03 MB**), `GET /api/card?at=bowman2007oxyrhynchus~1`, `POST /api/connection` (`list_coordinates`) | `get_connection_tree`: `192–227 ms` (`JSON.parse`: `12.1 ms`, `CONN.mapTree`: `9 ms`, `ZtLayout.outline`: `6 ms`); never enters `preparedTrees` |
| Select Card inside `~1` (`#/place/<uuid>`) | `list_coordinates(at: place:<uuid>)` (`23 ms`) → `get_connection_tree` (**8.03 MB**, `205–292 ms`) → `GET /api/card?at=bowman2007oxyrhynchus~1%23...` (`2.6–2.9 ms`) | **~280–380 ms** per click; crosses `300 ms` `showPending()` threshold and triggers `.pending-target` flicker |
| Switch `~1` → `bowman2007oxyrhynchus` (warm) | `0` tree fetches (hits `preparedTrees`); `GET /api/card` (`9.6 ms`) if evicted/uncached | Near-instant when `bowman2007oxyrhynchus` is in `preparedTrees` (`MAX_PREPARED_TREES = 6`) |
| Click Card inside `bowman2007oxyrhynchus` (`…/1`, `…/1\|c\|2`, `…/2`, `…/32\|bl`) | `0` tree fetches; `GET /api/card?at=...&places=1` | Usually `4.8–17.9 ms` (`112–134 ms` observed during earlier session load) |
| Toggle `Whole tree` (`#lens-toggle`) on `bowman2007oxyrhynchus` | Client-only | **192 ms** main-thread `longtask` (`32` visible nodes at end) |
| `#cross-source` on `bowman2007oxyrhynchus` | `crossings: {}` (`0` mounted in `~1`, `3,103` native) | `#cross-toggle` is hidden, yet `#cross-source` (`All crossings`) is rendered visible |

---

## 2. Verified Codebase Audit (JS & Rust Root Causes)

1. **Dual Cache & Waterfall Split (`src/gui/app.js:1739–1795, 1918–1987, 3176–3205, 8929–8986`):**
   - `readSelection()` caches Topic/Literature trees in `preparedTrees` and Cards in `cardCache` (`readCardWithPlaces`), whereas `readStation()` bypasses both: it resolves `#/place/<uuid>` via `list_coordinates`, re-fetches `get_connection_tree`, runs `CONN.mapTree` + `prepareTree` + `coordinateOutline`, and reads the station Card via raw `api('card?at=...')`.
   - Clicking a `<key>~<k>#<m>` Handle link (`app.js:3176–3186`) runs `list_coordinates(at: handle)` → redirects to `#/place/<uuid>` → re-enters `route()` → runs `readStation()` (`list_coordinates(at: place:)` + `get_connection_tree` + `card`).
   - `knownPlaces()` (`app.js:2046–2059`) sets `complete: !!(here || read || fetched)`, falsely marking a Card's places complete when only 1 of multiple occurrences is in the active tree; `known.set(id, p)` also lets a later lightweight row overwrite richer station fields (`can_edit_card`, `drift`, `portal`).
   - Write invalidation in `api()` (`app.js:283`) only calls `clearCardCache()`; adding `preparedTrees` caching for Connection hosts without invalidating `preparedTrees` and `placesCache` on acknowledged writes (and guarding late pre-write responses from committing) would cause immediate stale reads after gloss/move/detach/promote edits.
2. **8.03 MB Connection Payload & SQLite Re-Parsing (`src/connection.rs:3831–4222`, `src/gui.rs:1578–1771, 1980–1997`):**
   - `tree_page()` writes **both** `value["coordinates"] = json!(stations)` and `value["placements"] = json!(stations)` (`connection.rs:3899–3900`), immediately doubling the station payload (~4 MB duplicated). Each station further repeats `coord_id`/`placement_id`, `parent_coord_id`/`parent_id`, `slot`/`ordinal`, `can_edit_coordinate`/`can_edit_placement`, `host`, `tree`, `tree_id`, `tree_role`, `host_workspace`, `bookmark`, and `citation`.
   - `StationRead::load` + `station_value()` (`connection.rs:4033–4222`) loads raw `cards.text` from SQLite and calls `parse_card_text()` + `ops::excerpt()` per station occurrence instead of reading live Cards from `GuiSnapshot` in RAM.
   - `App::raw_get` (`gui.rs:1980–1997`) intercepts `GET /api/tree` before `App::route` (`gui.rs:1390`); both ignore view query parameters today, and `tree_raw()` (`gui.rs:1630`, `src/ops.rs:2525`) still contains archive-wide scans across all `83,308` Cards for filing-member styles and uncached `tree_cards_raw()`.
   - `card_places_lightweight_with_styles` (`connection.rs:4353–4404`) omits `edge` (needed by `coordinateInspector` at `app.js:2264` to reject root refiling) and calls `coord::coordinate_path()` (`src/coord.rs:1769–1799`), which executes one SQLite query per structural ancestor (`O(D)` queries on a Direct chain).
3. **Client Double-Outlining, Snap-Before-Sync & Forced Reflow (`src/gui/app.js`, `src/gui/layout.js`, `src/gui/connections.js`):**
   - `cardMap()` / `CONN.mapTree()` run `CONN.outline()`, then `prepareTree()` calls `coordinateOutline()` → `ZtLayout.outline()` + `structureRanges()` + full `rekey()`, traversing and cloning every row twice.
   - In `map.render()` (`app.js:5379–5413`), the renderer builds `from`/`to` geometry and calls `sync(union(inView(from, cam), inView(to, target)))` **before** `glidePlan()` decides whether to snap (`plan.snap`). In Astra's synthetic 1,842-Card branching fixture (`WINDOW_CAP = 30`), that materialized **741** union nodes only to immediately snap to **37** destination nodes.
   - `rememberTreeResponse()` (`app.js:637–648`) runs on both `readTree()` cache hits (`1781`) and `setMapTree()` (`1731`).
   - `stageTop()` (`app.js:4814–4821`) reads `.stage-bar.offsetHeight`, mutates `#subtree-switcher.style.top`, and reads `switcher.offsetHeight` inside `cameraTarget()` after SVG/DOM writes.
   - `renderSubtreeSwitcher()` (`app.js:2876–2926`) includes `activeId` in the DOM-rebuild signature, tearing down and recreating the tab strip on every switch between `book` and `~k`.
4. **Highlighting & Visual-State Gaps (`src/gui/app.js`, `src/gui/connections.js`, `src/gui.rs:4715–4773`):**
   - `#cross-source` (`app.js:4525`) stays visible when `crossings` is empty (`bowman2007oxyrhynchus`), whereas `#cross-toggle` is hidden (`app.js:4631`). Meanwhile, `src/gui.rs:4770–4773` tests that a zero-crossing attached child stays in `#cross-source` options when populated.
   - `paintEdges()` (`app.js:5223`) passes `state.crossSourceTreeId` to `visibleCrossings` even when `state.crossEdges` is `false`; `visibleCrossings()` (`connections.js:413–420`) scans `index.all`, and `exitsAt()` (`connections.js:436–451`) scans all crossing trees/stations per call.
   - `paintSpan()` (`app.js:12491`) mutates DOM classes using textual `el.dataset.address` independently of the Map closure's `span` set (`app.js:5377`) and without host/revision scoping.
   - `applyCardAppearance()` (`app.js:826`) inserts `.zt-origin-stripe` conditionally on `.focus`/`.in`/`.out`, which are not all reflected in `content()`/`stationContent()` `dataset.sig`.
   - `showPending()` highlights only Map `.node`s; switching to a slow/cold `.subtree-tab` shows no pending tab state, while fast navigations needlessly iterate `els` to clear `pending-target`.

---

## 3. Refutation of Astra Over-Design & Over-Defining

Across both consultation rounds, we explicitly **refuted and pruned** the following over-designs (and Astra confirmed all four prunings in Round 2):

1. **Refuted: Split `cards_by_id` + `coordinates` Dual Wire Schema (`GET /api/tree?id=...&view=stations`).**
   - *Astra originally proposed (Round 1 §3.2):* Returning a separate `cards_by_id` dictionary alongside `coordinates[]` and supporting a dual normalizer in JS.
   - *Why refuted:* Subtrees like `bowman2007oxyrhynchus~1` consist of 3,103 unique native Cards (`0` repeated mounts), where splitting into `cards_by_id` saves zero bytes and forces two distinct hydration schemas. Keeping **one flat `coordinates` array** (plus `styles` and `connections`) on `view=stations`—while removing the duplicate `placements` array (`-4 MB`), duplicate aliases, and book-only `cards`/`elsewhere`/`crossings`—is far simpler and eliminates >70% of the payload immediately. *(Refinement adopted from Round 2: retain optional `handle` only when `handle != home_address` so permanent citations `[[Hart1995~1#4]]` stay exact after promotion.)*
2. **Refuted: Three-Observer `stageMetrics` + Deferred Camera-Correction State Machine.**
   - *Astra originally proposed (Round 1 §4.6):* Adding a third `ResizeObserver` on `#subtree-switcher` plus a deferred camera-recentering state machine on exclusion-area changes.
   - *Why refuted:* `boot()` (`app.js:12998`) already observes `.stage-bar`, and `viewportSize()` (`app.js:4456`) already observes `#viewport`. Reusing `.stage-bar`'s observer for `barHeight` and caching `switcherHeight` when `renderSubtreeSwitcher` updates the visible bar (clearing/refreshing when returning from Table/Constellation or hidden state) eliminates forced reflow with pure arithmetic and zero camera-jump side effects.
3. **Refuted: Over-Engineered `knownPlaces` Tri-State Wrapper & Premature `HubIndex` / `edge_value` Refactors.**
   - *Astra originally proposed (Round 1 §1.8, §2.4, §3.5):* A new multi-source completeness wrapper with per-place `can_edit_card` derivation inside `card_places_lightweight`, plus adding `HubIndex` (`src/hub.rs`) and `edge_value` refactors for `/api/card`.
   - *Why refuted:* Live `/api/card` already measured **4.8–12.5 ms** on `bowman2007oxyrhynchus` (`bowman2007oxyrhynchus/2`, `2|a|7`, `32`, `32|bl`), so `HubIndex` is unrelated to tree-switch/subtree-selection lag. For places/permissions, adding `"edge": row.edge.id()` to `card_places_lightweight_with_styles` (`src/connection.rs:4390`), merging without clobbering richer prepared-station fields, falling back to `s?.can_edit_card ?? card?.writable ?? false` in `coordinateInspector`, and checking `fullRead || fetched || rows.length === expectedCount` in `knownPlaces()` solves the bugs cleanly.
4. **Refuted: Elaborate 10-Step `scripts/gui-bench/` Navigation Harness & 9-Metric / 11-Gate Matrix.**
   - *Astra originally proposed (Round 1 §8.5):* A dedicated 10-step browser probe collecting 9 metric categories and an 11-row gate matrix.
   - *Why refuted:* Consistent with `gui-performance-redesign-proposal.en.md` §3.4 and `model-math-highlighting-lag-proposal.en.md` §4, deterministic structural assertions inside existing Rust/Node tests (`src/gui/browse_lag_tests.rs`, `src/gui/large_tree_tests.rs`, `src/gui.rs`, `src/connection.rs`) plus Coordinate parity in `scripts/gui-bench/lens-bench.mjs` catch regressions without brittle harness sprawl.

*(Note: Both sides also explicitly exclude SQLite materialized tree/crossings tables, a parallel `/api/ui/*` family, server-side `focusLens`, Web Workers/spatial indexes, speculative preloading of all subtrees, or raising the 300 ms pending threshold.)*

---

## 4. Combined 4-Pillar Design Specification

```mermaid
flowchart TD
    subgraph Client["GUI Client (src/gui/app.js, layout.js, connections.js)"]
        ROUTE["route() / archiveReadGeneration"]
        CACHE["Unified preparedTrees (LRU 6, keyed by tree key)<br/>+ cardReadCache (LRU 24)"]
        OUTLINE["Single-Pass ZtLayout.coordinateOutline()<br/>(UUID-keyed, iterative, directOf/sidesOf/incidentEdges)"]
        MAP["Snap-Before-Sync map.render()<br/>+ Pure stageTop() + Indexed Crossings/Exits"]
    end
    subgraph Server["Rust GUI Server (src/gui.rs, connection.rs, coord.rs, ops.rs)"]
        RAW["raw_get() + App::route()<br/>GET /api/tree?id=...&view=stations"]
        SNAP["GuiSnapshot (RAM Cards, titles, styles)<br/>+ lazy cards_by_tree & O(1) UUID lookup"]
        PLACES["card_places_lightweight (+ edge, CTE path)<br/>+ /api/resolve?at=place:<uuid> (+ host metadata)"]
    end
    ROUTE --> CACHE
    CACHE -- "Cold Connection / Book" --> RAW
    RAW --> SNAP
    ROUTE -- "Cold Handle / Station Card" --> PLACES
    CACHE --> OUTLINE --> MAP
```

### Pillar 1 — Unified Tree & Card Read/Cache Model (`src/gui/app.js`, `src/gui.rs`)

1. **One `preparedTrees` LRU (`MAX_PREPARED_TREES = 6`) for all tree roles:**
   - Key `preparedTrees` by canonical public tree key (`3`, `bowman2007oxyrhynchus`, `bowman2007oxyrhynchus~1`, `~7`—never `conn:<handle>`), storing `treeUuid` (`tree_id`), `role`, `archive_revision`, `fingerprint`, `rootCoordId`, `rawTree`, `preparedTree`, `outline`, `byCoordId`, `byCoord`, `byHome`, `coordinatesByCard`, `filingByCardId`, `byAddress`, `directOf`, `sidesOf`, `incidentEdges`, and `crossIndex`.
   - Keep `preparedTrees` entries strictly free of mutable navigation state (`station`, `card`, `places`, `lens`, `companion`, `hovered`, `windows`); `state.conn` remains a lightweight per-navigation view over the cached entry.
   - **P0 Invariant:** Connection hosts must always populate `preparedTrees` via the canonical station projection (`view=stations` on live server; `CONN.mapTree` on legacy/Portable), never mixing incompatible entry shapes under the same key. Never promote an old-revision Connection entry merely because its own filing `fingerprint` did not move (mounted foreign Cards could have changed).
2. **Refactor `readStation()` into three clean routes:**
   - **Route A (`#/conn/<handle>`):** Lookup `preparedTrees` by `<handle>` at current `revision` (fetching `/api/tree?id=<handle>&view=stations` only on miss); resolve root via `rootCoordId`; read root Card via `readCardWithPlaces(rootAddress, undefined, revision, signal)`. **Result:** warm `book <-> ~k` switches make `0` tree requests (and `0` Card requests if cached).
   - **Route B (`#/place/<uuid>`):** Search `state.prepared` then the `<= 6` `preparedTrees` entries via `Map.get(uuid)`. On a hit, **skip `list_coordinates` completely** and read only the live Card via `readCardWithPlaces` (missing stations make `0` Card requests). On a cold miss, call extended `/api/resolve?at=place:<uuid>` (returning `{ exists, coord_id, card_id, host_tree, host_tree_id, host_role, status, address, archive_revision }` under the same Snapshot revision check), then fetch host tree + live Card in parallel.
   - **Route C (`<key>~<k>#<m>` Handle links):** Fold `app.js:3176–3186` directly into `readSelection()` using `readCardWithPlaces(handle, undefined, revision, signal, options)` (**explicitly omitting `via`** so a prior Model Card does not pollute the read or retry eviction). Inspect the filing occurrence (`card.places.find(p => p.is_filing)` in live mode; in **Portable mode**, fall back to packaged occurrence when a single-tree export lacks the Card's external Home):
     - If `tree_role === 'connection'`: load the filing `host` (`p.tree`), verify identity/revision, canonicalize URL to `#/place/<filing_coord_id>` via `history.replaceState`, and reuse the already-fetched `card` and `places`.
     - If `tree_role !== 'connection'` (promoted to Topic/Literature): open as an ordinary Home selection (`state.conn = null`, `#/card/<card.address>`), loading its Home tree via `readTree`.
     - **P0 Fix:** Update `app.js:3196–3200` to call `nav.arrive(dest.kind === 'place' ? 'place:' + dest.value : dest.value)` from the **resolved canonical hash**, not unconditionally `'place:' + coordId(...)`.
     - Update `state.excursion` clearing (`app.js:3203`) based on committed selection (`if (selection.conn || selection.activeCoordId || !selection.card) state.excursion = null`) rather than initial `parsed.kind`.
3. **Global Read Invalidation Generation (`archiveReadGeneration`):**
   - Replace bare `clearCardCache()` in `api()` (`app.js:283`) on acknowledged archive writes (excluding Spread saves, unconfirmed plans, previews, and errors) with `invalidateArchiveReads()`, which increments `archiveReadGeneration`, clears `preparedTrees`, `cardCache`, `placesCache`, and bumps `resolveGeneration`.
   - Capture `generation` at the start of `route()`, `readTree()`, `readCardWithPlaces()`, `readStation()`, `askPlaces()`, and `refresh()`. Reject both **cache insertion** and **final `commitReader()` / `refresh()` state publication** when `generation !== archiveReadGeneration`. Propagate `{ fresh: true }` on `archive_moved` retries through Connection reads as well.
4. **Fix `knownPlaces()` Completeness & Permission Merge (`src/gui/app.js:2046–2059, 2254–2266`, `src/connection.rs:4390`):**
   - Add `"edge": row.edge.id()` to `card_places_lightweight_with_styles` and replace `coord::coordinate_path`'s per-ancestor SQL loop with a single `WITH RECURSIVE` query (preserving cycle, host, root, and Side-slot checks).
   - In `knownPlaces(home)`, include `state.conn?.places` in `fullRead`, compute `complete = Boolean(fullRead || fetched) || (Number.isInteger(expectedCount) && rows.length === expectedCount)`, and merge by `coord_id` preferring the prepared station row over lightweight `places` rows so `can_edit_card`, `drift`, and `portal` are never clobbered.
   - In `coordinateInspector()`, use `const editableCard = s?.can_edit_card ?? card?.writable ?? false` and require an explicit live non-root filing row for refiling.

### Pillar 2 — Lean Server Read Path (`src/gui.rs`, `src/connection.rs`, `src/ops.rs`)

1. **Route `GET /api/tree?id=<tree>&view=stations` through both `raw_get()` and `App::route()` (`src/gui.rs:1313, 1390, 1991`):**
   - **P0 Invariant:** Both `App::raw_get` and `App::route` must parse `view=stations` and delegate to the same builder (branching *before* building filing-member `cards` summaries, `elsewhere`, and `crossings`). Leave default `GET /api/tree?id=<tree>` and `POST /api/connection` (`get_connection_tree`) untouched for MCP and existing callers.
2. **Snapshot-Backed Flat Station Projection:**
   - Inside the existing revision-matched read transaction (`link_index::revision(&read) == snapshot.revision()`), load `TreeShape` once, fetch minimal per-tree identity/drift/portal/lock facts, and resolve live Card `title`, `type`, `facet`, `emphasis`, `level`, `form`, and `styles` directly from `GuiSnapshot` in RAM (computing `ops::excerpt(&parsed.body)` at most once per distinct live Card, zero `cards.text` reload or `parse_card_text` loop!).
   - Add lazy `cards_by_tree` and `card_by_id` indexes on `Snapshot` (`src/ops.rs`) so `tree_raw()` style collection (`gui.rs:1630`), `tree_cards_raw()`, and UUID resolution (`gui.rs:2104`) avoid scanning all `83,308` Cards.
   - Emit **one flat `coordinates` array** (no `placements` duplicate, no `placement_id`/`parent_id`/`ordinal`/`can_edit_placement` aliases, no repeated per-station `host`/`tree`/`tree_id`/`tree_role`/`host_workspace`/`bookmark`), plus optional `handle` only when `handle != home_address`, `styles`, and `connections`. Normalize legacy property aliases once on client ingestion (`tree.placements = tree.coordinates` if needed by legacy callers; `citation` derived as `[[${row.handle ?? row.home_address}]]`).
   - Support complete unpaged response for `view=stations` (matching `/api/tree` semantics), while preserving paged fallback (`>5000` cursor abort on revision mismatch) in `readStation` if `next_cursor` is ever present.

### Pillar 3 — Single-Pass Outline, Snap-Before-Sync & Reflow Elimination (`src/gui/app.js`, `src/gui/layout.js`, `src/gui/connections.js`)

1. **Single-Pass `ZtLayout.coordinateOutline(rows, summaries, connections)`:**
   - Build one Coordinate-UUID-keyed outline iteratively in `layout.js` (keeping `ZtLayout.outline()` intact for address-only legacy/Portable callers), storing structural parents (`directOf`, `sidesOf`), outline parents (`up`, `kids`, `kidIndex`), `prefixSize`, `structureRanges`, `repeatCount`, `byHome`, and `incidentEdges` in one pass without running `CONN.outline` + `ZtLayout.outline` + `rekey`.
   - Use `directOf` and `sidesOf` for arrow-key navigation (`app.js:12829`), and retain only `[root, ...last 3]` when building `#trail` breadcrumbs (`app.js:4423`).
2. **Snap-Before-Sync in `map.render()` (`src/gui/app.js:5379–5413`):**
   - Compute `target = cameraTarget(k)` and `plan = ZtLayout.glidePlan(...)` **before** building `born` or unioning `inView(from, cam)`.
   - When `snap = fresh || plan.snap || reduceMotion()`: **cancel any active `glide()` (`frame++`, `gliding = false`)** so an in-flight RAF callback cannot overwrite the snapped state, then `sync(inView(to, target), EMPTY_SET, to)` and paint directly at `(to, target)`—eliminating ~95% of transient DOM allocations on `Whole tree` jumps.
   - In `sync()`, iterate `want` via `view.index.get(id)` instead of scanning all `view.nodes`, return `shownCount` from `focusLens()`, and mutate only moving entries on glide frames rather than cloning `new Map(to)` per frame.
3. **One-Time Appearance Registration & Pure `stageTop()`:**
   - Register `rememberTreeResponse()` once per newly prepared entry/generation instead of twice on warm hits (`app.js:1731, 1781`).
   - Cache `barHeight` inside the existing `.stage-bar` `ResizeObserver` (`app.js:12998`) and update cached `switcherHeight` whenever `renderSubtreeSwitcher()` renders the visible bar (clearing/re-measuring cleanly when returning from `hidden` or Table/Constellation), making `stageTop()` a pure calculation with zero forced layout.

### Pillar 4 — Highlighting & Visual-State Consistency (`src/gui/app.js`, `src/gui/connections.js`, `src/gui/app.css`)

1. **Crossings Visibility & Indexed Lookups (`app.js:4516–4535, 4630–4635, 5218–5253`, `connections.js:389–452`):**
   - Keep `renderCrossingSource()` populating attached-child options (preserving the `src/gui.rs:4770–4773` invariant), but set `select.hidden = !!state.conn || !onMap() || !state.crossEdges || !hasCrossings` where `hasCrossings = Object.keys(state.tree?.crossings || {}).length > 0`, so `#cross-source` and `#cross-toggle` always agree.
   - Pass `state.crossEdges ? state.crossSourceTreeId : null` into `CONN.visibleCrossings()` so a hidden filter never silently restricts default focus/hover crossing arcs when the overlay toggle is off.
   - Extend `CONN.crossingIndex()` with `byTreeId`, `exitsByTarget`, and `stationsById` built once per tree response so `visibleCrossings()` and `exitsAt()` run in `O(degree)` instead of scanning all projection lines/stations.
2. **Pending, Hover, Span & Appearance Consistency:**
   - Track pending target cleanly (`coordId` / `address` / `treeId`) and apply `.pending-target` to a destination `.subtree-tab` after `300 ms` (retaining `aria-current="location"` on the committed tab until commit); track marked nodes so fast `0–50 ms` navigations do not scan `els` to clear marks never set.
   - Coalesce `onpointerenter` / `onpointerleave` edge updates with `onNextFrame()` (`app.js:306`), use prepared `directOf`/`sidesOf` for `structural()`, use `incidentEdges` for Connection arcs and `connectionChips()`, and clear stale `hovered` on host change, cull, or snap.
   - Unify `paintSpan()` (`app.js:12491`) and `sync()` (`app.js:5107`) on one host- and revision-scoped `spanMark = { treeId, revision, from, through, coordIds }`, clearing on host exit or mutation.
   - Include `in`/`out`/`focus` visual-state flags (or pure CSS visibility) for `.zt-origin-stripe` so `dataset.sig` never leaves stale stripes when link highlights change.
3. **Incremental Switcher & Cabinet Updates (`app.js:2876–2926, 3031–3048, 4335–4355`):**
   - Separate the switcher's structural tab signature from `activeId`: toggling `aria-current="location"` between book and subtree tabs updates two attributes instead of rebuilding tab DOM (`preserve` scroll on intra-subtree clicks; update overflow mask accurately via `scrollLeft` + `clientWidth` vs `scrollWidth`).
   - Precompute `connectionTreesById`, `subtreesByBookId`, and `subtreeCountsByBookId` when `overview`/`connTrees` update so `renderRail()` and `syncConnectionDrawers()` only toggle `.on` on intra-host or cross-subtree clicks.

---

## 5. Edge-Case & Portable Compatibility Matrix

- **Multi-page (`>5,000` Coordinates):** `readStation` accumulates complete pages with matching `archive_revision` and `tree_id`, discarding partials on stale cursor and never caching incomplete trees in `preparedTrees`.
- **Cross-Workspace & Foreign Mounts:** `human` subtree on `agent` book stays in the same switcher; Cabinet tracks viewed host Workspace; foreign Card prose/Links read from Home while Map/switcher/Cabinet stay on host; `can_edit_card` vs `can_edit_coordinate` remain strictly separate.
- **Repeated Coordinates & Missing Coordinates:** Shared cached `card` data with independent `coord_id` focus, gloss, and Connection edges; Missing Coordinates never fetch `/api/card` by `last_address`.
- **Parent Citation-Key Rename & Subtree/Station Deletion:** Parent attachment tracks immutable `attached_tree_id`; active-subtree delete falls back to surviving parent by `attached_tree_id`; sibling-subtree delete preserves current selection and clears deleted `crossSourceTreeId` only once a coherent listing confirms removal.
- **Portable v4 Export (`src/gui/portable-rules.js`, `src/gui/portable.js`):** Single-tree v4 contract stays unchanged. Add `card_id -> occurrences` index in `portable-rules.js`, normalize onto the shared prepared-tree shape, and **do not** require a local `is_filing` row on Route C when a single-tree Portable package holds a foreign mount.

---

## 6. Verification Plan (Structural & Regression Gates)

No rigid machine-dependent millisecond gates; assert structural invariants in existing suites:

1. **`src/gui/browse_lag_tests.rs`:** SQL-trace tests verifying `GET /api/tree?id=...&view=stations` runs zero `cards.text` / `parse_card_text` loops per station, loads `TreeShape` once, reuses `GuiSnapshot`, keeps global `summaries()` lazy, preserves `edge` and action facts on `card_places_lightweight`, tests `coordinate_path` CTE on a deep Direct chain, and verifies mixed-revision coherence.
2. **`src/gui/large_tree_tests.rs`:**
   - Navigation & cache tests (`B/1`, `B/2`, `B~1` with native/mounted/repeated/missing, `B~2`, `~7`): `0` tree requests on warm intra-subtree clicks and warm `B <-> B~1` switches; `0` outline rebuilds on warm selections; `0` Card reads on Missing stations and cached revisits; `1` Card read + canonical Home hash + no inherited `via` on promoted `<key>~<k>#<m>`; late pre-write responses blocked from cache **and** commit; stale cursor never caches partial host.
   - Layout & snap tests: `coordinateOutline` parity with `outline` (sparse Side slots, structural vs outline parents, deep nesting); 1,842-Card branching fixture verifies snap-before-sync materializes only destination-visible nodes and cancels prior `glide()` frame.
   - Highlighting tests: exact UUID pending selection, `.pending-target` preserved across `setClass`, switcher tab `.pending-target` + single `aria-current`, unified `spanMark` across `cull`/`sync`, `.zt-origin-stripe` refresh, hover clear on snap/host change, `#cross-source` hidden on empty crossings yet retaining zero-crossing children on mixed projections, and hidden `crossSourceTreeId` ignored when `crossEdges` is off.
3. **`src/gui.rs` & `src/connection.rs`:** Verify `raw_get()` and `App::route()` emit identical flat `view=stations` JSON (strictly smaller than MCP `get_connection_tree`, permanent `handle` citation preserved, `5,001`-station pagination/stale-cursor coherence), plus Portable foreign-mount Route C parity.
4. **`scripts/gui-bench/lens-bench.mjs`:** Extend to accept Coordinate-prepared trees (`view=stations`) and report outline duration, lens size, destination-visible count, and snap decision.
