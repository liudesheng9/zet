# ZT GUI Performance Audit & Redesign Proposal (Combined Edition)

Owner: Xingtong Chen  
Baseline: `E:\zet` (`zt 0.71.0`, live archive `D:\zt`, revision `194308`, `80,204` Cards, largest tree `atkinson2015lectures` with `6,766` Cards)  
Scope: `src/gui.rs`, `src/gui/app.js`, `src/gui/layout.js`, `src/gui/connections.js`, `src/gui/portable.js`, `src/ops.rs`, `src/coord.rs`, `src/connection.rs`, `src/tree_lock.rs`, `scripts/gui-bench/`

---

## Executive Summary

Browser profiling of the live `zt` GUI (`http://127.0.0.1:4717/`) on an 80,204-Card archive reveals two distinct latency regressions that persist despite earlier incremental fixes (`#238`–`#256`):

1. **Long Initial Loading (>1.5 s warm on localhost; substantially worse cold):** `boot()` blocks `route()` behind `refresh(overview)`, which unconditionally downloads **`/api/graph` (78.57 MiB / 82.38 MB)** and **`/api/locks` (2.88 MiB / 3.01 MB, even with 0 active locks)**, then freezes the browser main thread for **~537 ms** parsing JSON and building archive-wide indexes (`setNodes()` / `indexNodes()`). Deep-linking directly to a Card must wait for that global refresh before starting a sequential `/api/card` → `/api/tree` (`9.31 MiB`) + `/api/connection` → `/api/distant` waterfall.
2. **Long Lag When Switching Between Cards (150–465 ms+ stalls):**
   - **Cross-tree switches** re-fetch multi-megabyte `/api/tree` payloads sequentially after `/api/card` (only the single active `state.tree` is cached) and rebuild coordinate/outline structures on every switch.
   - **Intra-tree switches** hit `state.tree` in memory yet still re-run `cardMap(rawTree)` → `setMapTree()` → `coordinateOutline()` (`CONN.outline()` + `ZtLayout.outline()` + full map rekeying), call `renderRail()` to rebuild 85+ drawers, run `ZtLayout.focusLens()` scans over the full tree `order`, and synchronously re-typeset dense KaTeX bodies (e.g., 177 formulas → 8,730 reader DOM nodes), producing **145–230 ms** main-thread long tasks on every move.
   - **Constellation mode** produces a **465 ms** long task (`sky.build()` doing `O(N × T)` `findIndex()` scans and eager rebuilds).

Following a structured problem brief and a read-only audit by Astra (`gpt-6.2-astra`, `high` effort), this document combines:
1. Empirical measurements collected via Chrome Browser MCP (`browsermcp`),
2. Verified structural and algorithmic root causes across Rust and JS,
3. Explicit **refutations and pruning of five Astra overdesigns/overdefinitions** (proliferating 11 parallel `/api/ui/*` endpoints including server-side `map-focus`, Web Worker + spatial-index + zoom-tile Constellation streaming, loopback gzip/Brotli negotiation + 32 MiB JS byte estimator + 6-clock version lattice, a half-attached progressive KaTeX coroutine scheduler + over-specified APM release matrix, and new SQLite materialized catalog tables), and
4. A lean, high-granularity **four-workstream redesign** that fixes the bottlenecks cleanly within ZT's existing architecture.

---

## 1. Observed Phenomena in Chrome (Empirical Baseline)

All measurements below were captured directly against the live `zt` daemon (`http://127.0.0.1:4717/`, `D:\zt`, `80,204` Cards: `8` Human, `80,196` AI agent, `0` active locks) in Chrome via `browsermcp` using `PerformanceNavigationTiming`, `PerformanceResourceTiming`, `PerformanceObserver` (`longtask`), a `fetch` wrapper, and DOM element counts.

### 1.1 Lag 1 — Initial Loading

| Scenario | Network & Payload Observed | Main-Thread & Waterfall Timing |
|---|---|---|
| Root open (`#/`, warm daemon) | `/api/overview` (45.6 KB, 3 ms), `/api/locks` (**3.01 MB**, 124 ms), `/api/graph` (**82.38 MB / 78.57 MiB**, 286 ms), `/api/spreads` (10 ms), `/api/connection` (12 ms) | `/api/graph` finishes at `t = 497 ms`; next idle poll `/api/overview` cannot fire until `t = 830 ms` (~333 ms main-thread block after transfer on root). |
| Direct Card reload (`#/card/atkinson2015lectures/22%7Cyt`, warm daemon) | `/api/overview` at `78 ms` (4 ms) → `/api/locks` (**2.88 MiB**, 128 ms) & `/api/graph` (**78.57 MiB**, 390 ms) finish at `486 ms` → `/api/card` at `1023 ms` (20 ms, 0.05 MiB) → `/api/tree?id=atkinson2015lectures` (**9.31 MiB**, 246 ms) + `/api/connection` (43 ms) at `1077 ms` → `/api/distant` at `1501 ms` (13 ms) | **~537 ms** synchronous main-thread freeze (`486 ms → 1023 ms`) parsing/indexing 80,204 nodes; another **~178 ms** block (`1323 ms → 1501 ms`) parsing 9.31 MiB tree + rendering Map + 177 KaTeX formulas. Total > **1.5 s** even with warm daemon caches. |

### 1.2 Lag 2 — Switching Between Cards

| Action | Requests Fired (Waterfall) | Long Tasks (`>=50 ms`) & DOM Size |
|---|---|---|
| Switch to `atkinson2015lectures` root (`6,766` Cards) | `/api/card` (34–42 ms) → `/api/connection` (41 ms) + `/api/tree` (168–187 ms, **9.31 MiB**) | **434 ms** long task (first open) / **58 ms + 125 ms** (re-open); `4,443` DOM nodes. |
| Switch to `scheiner2022baghdad` (`4,406` Cards) | `/api/card` (36 ms) → `/api/connection` (30 ms) + `/api/tree` (172 ms) | **121 ms** long task; `2,919` DOM nodes. |
| Intra-tree: `atkinson2015lectures` → `1` | `/api/card` (25 ms) → `/api/connection` (43 ms) → render → `/api/distant` (30 ms) | **230 ms** long task; `2,733` DOM nodes. |
| Intra-tree: `1` → `22\|yt` (dense math) | `/api/card` (26 ms) → `/api/connection` (28 ms) → render → `/api/distant` (24 ms) | **205 ms** long task; **11,419 DOM nodes** (`.reader` alone `8,730` nodes across `177` KaTeX formulas). |
| Intra-tree Map click: `22\|yt` → `22\|kv` | `/api/card` (25 ms) → `/api/connection` (42 ms) → render → `/api/distant` (28 ms) | **219 ms** long task; `10,839` DOM nodes. |
| Browser `Back`: `22\|kv` → `22\|yt` | Re-fetches `/api/card` (22 ms) → `/api/connection` (32 ms) → re-renders 177 KaTeX spans → `/api/distant` (24 ms) | **145 ms** long task; `11,589` DOM nodes. |
| Switch to `Constellation` (`acemoglu2007equilibrium`) | None (client-only rebuild) | **465 ms** long task (`sky.build()` + double draw). |

---

## 2. Structural & Algorithmic Root-Cause Audit

### 2.1 Why Initial Loading Blocks (`boot()` → `refresh()` → `route()`)

1. **Unconditional Global Graph Barrier (`src/gui/app.js`):**
   - `boot()` (`app.js:10598–10600`) fetches `/api/overview`, awaits `refresh(overview)`, and only then calls `route()`. Moreover, `route()` (`app.js:2086`) returns early if `!state.overview`.
   - Inside `refresh()` (`app.js:2227–2335`), `state.prints` starts as `null`, so `ZtLayout.changedTrees(state.prints, prints)` requests `/api/graph`. At 80,204 Cards, `Summaries::graph()` averages **~1,027 bytes/Card** (**82.38 MB**) because each summary duplicates targets across `links`, `kinds`, `term_use_targets`, and `ordinary_and_term`, and carries `excerpt`, `lock`, and `pinned_by`.
   - `state.locksPrint` also starts as `null`, so `refresh()` simultaneously fetches `/api/locks` (**3.01 MB**). Even with 0 active locks, `tree_lock::export_with()` (`src/tree_lock.rs`) exports every **ended** Lock with its `retained_snapshot()` members and pins.
   - `refresh()` awaits one `Promise.all` over `[graph, fetched, list_connection_trees, reader, locks, spreads]`, then executes a second `/api/overview` check (`app.js:2290`), then runs `setNodes()` → `indexNodes()` (`app.js:332–383`) synchronously over all 80,204 nodes, and calls `renderAll()` for the welcome screen *before* `boot()` invokes `route()` for a deep link.
2. **Global Re-Indexing on Incremental Updates (`src/gui/app.js`, `src/gui/layout.js`):**
   - `spliceTrees()` (`app.js:344–352`) replaces only changed trees on the wire (`#243`) yet flattens **all** 80,204 nodes across `state.byTree` and re-runs `indexNodes()` (`byAddress`, `inboundOf`, `termInboundOf`, `childrenOf`) from scratch.
   - Inside `indexNodes()`, `ZtLayout.edgeSplit(node, true)` (`layout.js:300–309`) runs `all.indexOf(target) === i` inside `.filter(...)`, yielding `O(d²)` per node of outdegree `d`.
3. **Cold Daemon Costs Hidden Behind `overview()` & `Snapshots` (`src/gui.rs`, `src/ops.rs`):**
   - `App::overview()` (`src/gui.rs:1465–1503`) forces `snapshot.lifecycle.broken_links()?.len()` (`src/link.rs:569`, reparsing Card bodies and line numbers just to count), `tree_prints(snapshot)` (`Snapshot::summaries()`, `src/ops.rs:2146`, serializing all 80,204 JSON summaries), and `locks_fingerprint()` (`src/gui.rs:2263`, running `tree_lock::check` + full historical `export_with` + SHA-256).
   - Thus, even if `/api/graph` were removed from the client, cold `overview()` would still force an archive-wide summary serialization.

### 2.2 Why Card Switching Lags (Cross-Tree & Intra-Tree)

1. **Waterfall & Single-Tree Cache (`src/gui/app.js:2116–2195`):**
   - `readSelection()` sequentially awaits `/api/card`, then fires `readTree(card.tree, card.archive_revision)` and `connApi('list_coordinates', { at: card.address })` together, then runs `commitReader()` → `renderAll()`, and only near the end of `renderReader()` triggers `/api/distant`.
   - Only the single active `state.tree` is cached, so bouncing `A → B → A` re-fetches and re-parses multi-MB `/api/tree` responses (`9.31 MiB` for `atkinson2015lectures`).
2. **Full Tree & Coordinate Rebuild on Every Same-Tree Switch (`src/gui/app.js:1155–1212`, `2183–2193`):**
   - Even when `readTree` returns the cached `state.tree` object, `readSelection()` unconditionally calls `cardMap(rawTree)` (`app.js:1185`), which runs `CONN.outline(tree.coordinates)`, rebuilds `byId`, `byCoord`, `byHome`, and `summaries` maps, remaps every Card's `links`, `kinds`, `term_use_targets`, and `ordinary_and_term`, and reconstructs `coordEdges`.
   - `commitReader()` then calls `setMapTree(tree)` (`app.js:1174`), which rebuilds `state.coordinatesByCard` and runs `coordinateOutline(tree)` → `ZtLayout.outline()` (`layout.js:30`) + full `rekey()` of every `Map` and Card entry. All of this `O(t + Σ k log k)` tree preparation runs on **every single intra-tree Card click**.
3. **Redundant Server Work on `/api/tree`, `/api/card`, and `/api/connection` (`src/gui.rs`, `src/ops.rs`, `src/connection.rs`):**
   - **Full-archive scan per Card read (`src/ops.rs:2402`):** `Snapshot::sides(card)` runs `self.cards.iter().filter(...)` over **all 80,204 Cards** for every regular Card click, constructs all `Value` entries, and `App::card()` (`src/gui.rs:1831`) discards all but `sides[0]`!
   - **Build-then-truncate inbound (`src/gui.rs:1780–1798`):** `App::card()` builds complete `inbound`, `reverse_links`, `term_uses` JSON vectors and `near` before slicing to `50` / `<= 16`.
   - **Double `TreeShape` load in `tree_raw()` (`src/gui.rs:1511–1629`):** `map_coordinates()` loads the host `TreeShape`, and `connection::tree_coordinates()` loads it again; `tree_raw()` also duplicates metadata across `cards` and `coordinates` (9.31 MiB for `atkinson2015lectures`).
   - **Full `TreeShape` load per Card click in `list_coordinates()` (`src/connection.rs:3855`):** Called via `/api/connection` on every navigation, `list_coordinates()` calls `shape_of(conn, &host.0)` for every distinct host of the Card—building a 6,766-row `TreeShape` just to format one stamp!
4. **Main-Thread Layout, Rail, Reader & Constellation Bottlenecks:**
   - **`ZtLayout.focusLens` (`layout.js:122–272`):** Although `WINDOW_CAP = 30` bounds output to ~23–40 visible nodes, `focusLens` scans all `tree.order` entries (`6,766` in `atkinson`) to compute column widths, scans every hidden child in `place()` to sum `tree.size.get(kid)` and populate `bundleOf.set(kids[i], bundle)` for every hidden sibling, and builds ancestor paths with `path.unshift(at)`.
   - **`renderRail()` (`app.js:2965–3003`) & `renderTopbar()` (`app.js:3013`):** `renderAll()` invokes `renderRail()` on every card move, tearing down and recreating all 85+ drawer DOM nodes and context menus even when the active tree did not change.
   - **`typeset()` & Reader DOM (`app.js:483–494`, `5906`):** `typeset()` calls `katex.render(..., { output: 'htmlAndMathml' })` synchronously on every `.math-inline` / `.math-display` span on every Card visit (no formula cache, no rendered-Card DOM cache), creating 8,730 reader DOM nodes for `22|yt`. Meanwhile, body-table folding parses all HTML rows before hiding them.
   - **`sky.build()` (`app.js:5290–5390`):** Calls `overview.trees.findIndex()` inside a loop over 80,204 dots (`O(N × T)`), clones 80k node objects, double-draws via `show()`/`fit()`, and eagerly invalidates even when Constellation is hidden.

### 2.3 What `#240–#256` Solved vs. What Remains

| Past Fixes | Delivered | Remaining Structural Gap |
|---|---|---|
| `#239`–`#242` | Sibling window (`WINDOW_CAP=30`), keyed Map updates, viewport culling, transform-only glide, folded reader lists, lean `sides[0]` | `focusLens` still scans all `tree.order` & hidden children; `cardMap`/`outline` rebuilds every click; KaTeX & Rail rebuild every click; `Snapshot::sides` still scans 80k Cards |
| `#243`–`#246` | Cached Snapshot summaries, per-tree fingerprints for refresh, 4 GUI threads, bounded probes | `boot()` still downloads 82 MB `/api/graph`; `spliceTrees()` still reindexes all 80k nodes; `/api/tree` still 9.3 MiB and uncached across trees |
| `#247`–`#256` | Linear `term_rows`, lazy `term_meanings`, single-flight `Snapshots`, abort/latest-seq, pending UI, `locks_fingerprint`, `inbound` head=50 | `locks_fingerprint` & `/api/locks` still serialize 3 MB of ended-lock history; `App::card()` still builds full vectors before truncating; `list_coordinates` loads full `TreeShape` per click |

---

## 3. Refutation of Astra Overdesign & Overdefining

Astra's technical diagnosis of the code paths is accurate, but several parts of its proposed solution **overdesign** the transport/client machinery and **overdefine** metrics and schemas beyond what ZT needs. We explicitly reject five pieces of Astra's proposal:

1. **Refuted: Proliferating 11 Parallel `/api/ui/*` Endpoints (Especially Server-Side `GET /api/ui/map-focus`).**
   - *What Astra proposed:* Introducing `/api/ui/head`, `catalog`, `selection`, `outline`, `map-focus`, `locks/active`, `resolve`, `suggest`, `summaries`, `neighbors`, and `sky` alongside keeping all legacy `/api/*` routes.
   - *Why it is overdesign:* Doubling the HTTP API forces two parallel handler stacks in `src/gui.rs`, two routing paths in `portable.js`, and duplicated test suites. Worse, moving `focusLens` onto the server (`GET /api/ui/map-focus`) adds a network round-trip to every bundle riffle, focus-edge toggle, or link highlight, and breaks `ZtLayout`'s clean pure-JS sharing with `portable-rules.js` and `lens-bench.mjs`.
   - *Lean replacement:* Keep ZT's existing routes (`/api/overview`, `/api/card`, `/api/tree`, `/api/locks`, `/api/search`, `/api/connection`, `/api/broken`) and fix their payload/computation flaws in place; keep `focusLens` purely client-side in `O(|shown| + |edges|)` with prefix sums; add only two small lazy endpoints (`/api/resolve` for `go`/`[[` completion/broken-ancestor checks without `/api/graph`, and `/api/sky` for on-demand Constellation geometry).

2. **Refuted: Constellation Web Worker + `Float32Array` Geometry Buffers + Spatial R-Tree/Grid + Zoom Tiles.**
   - *What Astra proposed:* Offloading `sky.build()` to a Web Worker, packing typed arrays, building a spatial index for hit-testing, and streaming zoom tiles from `GET /api/ui/sky`.
   - *Why it is overdesign:* The archive has ~85 trees and ~80,204 dots. `sky.build()` took 465 ms primarily because of an `O(N × T)` `overview.trees.findIndex()` loop inside an 80k iteration, duplicating 80k rich JS objects, and double-drawing (`show()` + `fit()`). Replacing `findIndex()` with a `Map` (`O(1)`), computing lightweight `[x, y, r, treeIdx]` tuples lazily *only* when Constellation is opened, and dropping the double draw brings Constellation well within interactive range without Web Worker IPC or tile streaming.

3. **Refuted: `tiny_http` Gzip/Brotli Content Negotiation, 32 MiB JS Byte-Budget Estimator, and 6-Clock Version Lattice + `409 archive_moved`.**
   - *What Astra proposed:* Implementing `Accept-Encoding` gzip/Brotli negotiation with `Vary` and per-encoding ETag caches in `tiny_http`, a "32 MiB estimated prepared-data budget" LRU in JS, and six independent opaque version tokens (`archive_id`, `catalog_version`, `outline_version`, `projection_version`, `features_version`, `active_locks_version`) with a new `409 archive_moved` protocol.
   - *Why it is overdesign:* On `127.0.0.1` loopback, 40 KB responses already transfer in **3 ms**; the 82 MB problem is solved by *not sending 82 MB*, not by compressing it. JavaScript cannot measure object memory accurately, so estimating "32 MiB" is brittle guesswork—a simple **count-bounded LRU (`MAX_PREPARED_TREES = 6`)** is 10 lines and deterministic. Likewise, existing `archive_revision`, per-tree `fingerprint`, and `locks` fingerprint already maintain coherence without a 6-clock version lattice.

4. **Refuted: Half-Attached Progressive KaTeX Coroutine Scheduler & Over-Specified APM Telemetry / Release-Gate Matrix.**
   - *What Astra proposed:* Attaching only the heading and first visible body blocks, then running cancellable `requestAnimationFrame`-budgeted KaTeX typesetting for remaining blocks while trying to preserve `Ctrl+F`, print, disclosure, and accessibility—plus adding 10 server counters, 8 browser marks, and rigid `p95 ≤ 100 ms` / `≤ 256 KiB` release gates.
   - *Why it is overdesign / overdefining:* Partial DOM attachment breaks native browser `Ctrl+F` find-in-page, anchor/hash scrolling, and `wireMarkdown`/`wireUnitReader` invariants, introducing complex race conditions on rapid `Back`. Simple, zero-risk wins come first: (a) a client LRU **KaTeX formula cache** (`(tex, displayMode) -> html`), (b) a small **rendered Card DOM/fragment cache** (e.g., last 8 Cards, making `Back` onto `22|yt` instant), and (c) `content-visibility: auto` on normal-flow `.md > *` blocks so off-screen formulas skip layout/paint. Similarly, verification should rely on deterministic structural invariants (zero `/api/graph` and `/api/locks` on boot; zero `/api/tree` and `outline()` on cached tree switches) and `scripts/gui-bench/` bounds rather than a premature APM telemetry suite.

5. **Refuted: New SQLite Materialized Catalog Tables & Schema Migrations.**
   - *What Astra proposed:* Maintaining transactional catalog aggregates in SQLite or an external projection cache.
   - *Why it is overdesign:* `GuiSnapshot` already holds all Cards in memory, and an indexed query over ~85 tree roots takes milliseconds. Computing lightweight overview metadata lazily on `GuiSnapshot` (without `Snapshot::summaries()` or `broken_links()` body reparses) avoids schema migrations and write-path triggers entirely.

---

## 4. Final Consolidated Design Proposal

### Architecture Overview

```mermaid
flowchart LR
    subgraph Boot["Fast Initial Load (No 82 MB Graph / No 3 MB Lock History)"]
        B1["boot()"] -->|parallel| OV["GET /api/overview (slim: tree metadata + broken_count + active_locks)"]
        B1 -->|if deep link| SEL["GET /api/card?at=...&places=1"]
        B1 -->|if tree not cached| TR["GET /api/tree?id=... (slim)"]
    end
    subgraph Switch["Fast Card Switching (Zero Waterfall, Cached Prepared Tree)"]
        LRU["Client LRU (max 6 prepared trees, keyed by tree + revision)"]
        CARD_LRU["Client LRU (max 8 rendered Card fragments + KaTeX cache)"]
        FOCUS["ZtLayout.focusLens O(|shown| + |edges|) via prefix sums"]
    end
    subgraph Lazy["On-Demand Only"]
        LOCKS["GET /api/locks (only when Lock panel opens)"]
        SKY["GET /api/sky (only when Constellation opens)"]
        RES["GET /api/resolve (go / [[ completion / ancestor lookup)"]
    end
```

### Workstream A — Eliminate Global Boot Blockers (`boot()`, `/api/overview`, `/api/locks`)

1. **Slim `/api/overview` (Server `src/gui.rs`, `src/ops.rs`, `src/tree_lock.rs`):**
   - Stop calling `tree_prints(snapshot)` (`Snapshot::summaries()`) inside cold `App::overview()` unless summary fingerprints are actually needed—or compute per-tree change fingerprints from `(card_revision_max, count, coord_revision)` / per-tree content hashes without allocating 80,204 `serde_json::Value` summary objects.
   - Replace `snapshot.lifecycle.broken_links()?.len()` (which reparses bodies and tracks line numbers) with a fast `broken_link_count()` counter.
   - Replace `locks_fingerprint()`'s full `tree_lock::export_with()` (3.01 MB historical export + SHA-256) with an **active-locks-only summary** (`active_locks: [{lock_id, root, tree, seal}]` + `integrity: {ok, fault_count, latched_count}` + `locks_gen` counter from `tree_lock` metadata).
2. **Decouple `/api/graph` and `/api/locks` from `boot()` / `refresh()` (`src/gui/app.js`):**
   - Remove the unconditional `/api/graph` fetch from `refresh()` on initial load. Remove `setNodes()` / `indexNodes()` archive-wide rebuilds from boot and `spliceTrees()`.
   - Remove `/api/locks` from `refresh()`; the Cabinet and Reader lock badges render from `overview.active_locks`, and full `/api/locks` (including ended-lock `retained_snapshot` history) loads lazily when the user opens the Lock panel (`lockPanel()`).
   - Allow `boot()` to launch `route()` immediately in parallel with `overview` when `location.hash` already specifies a Card (`#/card/...`), committing the Reader as soon as both card + tree (and overview metadata needed for workspace/header) resolve, without waiting for Cabinet/Desk DOM for unused screens.
3. **Replace `state.byAddress` Callers (`src/gui/app.js`, `src/gui.rs`):**
   - Add a tiny `GET /api/resolve?at=<target>` (returns `{exists, address, workspace, title, kind, coord_id?, ancestor?}`) for `go()`, `knownAncestor()`, and Spread validation, and use existing `GET /api/search` for `[[` completion and recent-history lookup.
   - `GET /api/broken` continues serving full broken-link occurrences when the Broken Links dialog opens.

### Workstream B — Zero-Waterfall Card Switching & Server Fast Paths

1. **Client Prepared-Tree LRU Cache (`src/gui/app.js`):**
   - Replace single-slot `state.tree` with a small count-bounded LRU (`MAX_PREPARED_TREES = 6`), keyed by `(tree_id, archive_revision)` (and invalidated per tree when `overview.trees[t].fingerprint` changes).
   - Store the **already-prepared** `{ rawTree, mapTree, outline, byCoordId, byHome, coordinatesByCard }` inside the LRU entry.
   - On **same-tree switches** (`1 → 22|yt → 22|kv → Back`) and **cross-tree bounces** (`atkinson → scheiner → atkinson`), `readSelection()` and `commitReader()` reuse the cached `outline` and coordinate maps directly—**zero `/api/tree` fetch, zero `cardMap()`, and zero `ZtLayout.outline()` rebuilds**.
2. **Eliminate the `/api/connection` Waterfall (`src/gui.rs`, `src/connection.rs`, `src/gui/app.js`):**
   - Include lightweight `places` stamps (`[{coord_id, coord, tree, tree_role, is_filing, can_edit_coordinate, status}]`) directly in `GET /api/card?places=1` (computed without loading a full 6,766-row `TreeShape`—walk the card's own coordinate parent chain via `coord::coordinate_path` or a single-card SQL CTE, since a card typically has 1–3 coordinates!).
   - When opening a Card whose tree is not yet in the LRU, if the tree key is already visible from the URL prefix (`atkinson2015lectures/...`) or `overview`, issue `/api/card` and `/api/tree` **in parallel** rather than sequentially (falling back to a second fetch only on a handle/redirect mismatch).
   - Dispatch `/api/distant` asynchronously *after* `paintReader()` yields, keeping it completely off the switch critical path.
3. **Eliminate Server-Side Full-Archive Scans in `App::card()` & `tree_raw()` (`src/ops.rs`, `src/gui.rs`, `src/connection.rs`):**
   - **`Snapshot::sides()` (`src/ops.rs:2402`):** Replace the O(80,204) `self.cards.iter().filter(...)` scan with a `BTreeMap` range scan on `self.by_address.range(format!("{addr}|")..)` (breaking once prefix no longer matches) or a precomputed `immediate_sides` index on `Snapshot`. Only materialize `sides[0]` unless `parts.all_sides` is true; count the rest without building `serde_json::Value`.
   - **`App::card()` (`src/gui.rs:1776–1798`):** Count `inbound`, `reverse_links`, and `term_uses` lengths directly from `Snapshot`'s maps (`self.inbound.get(addr).map_or(0, Vec::len)`), serialize only `.take(INBOUND_HEAD)` unless `parts.all_inbound`, and stop `inbound_near` collection at 17 items (`take(17)`).
   - **`tree_raw()` (`src/gui.rs:1511–1629`):** Share one `TreeShape` load between `map_coordinates()` and `connection::tree_coordinates()` instead of loading it twice from SQLite, and omit redundant fields duplicated across `cards` and `coordinates` (e.g., do not repeat `title`/`home_address` when the summary already provides them in `cards`).

### Workstream C — Algorithmic & DOM Speedups (`layout.js`, `app.js`, `sky`)

1. **`O(|shown| + |edges|)` `ZtLayout.focusLens` & `O(d)` `edgeSplit` (`src/gui/layout.js`):**
   - In `ZtLayout.edgeSplit(node, showTerms)` (`layout.js:300`), replace `all.indexOf(target) === i` with a `Set` (`seenTerms`), reducing `O(d²)` to `O(d)`. Same for `focusEdges()` (`layout.js:322`) using `Set` membership instead of `.includes()`.
   - In `ZtLayout.outline()` (`layout.js:30`), precompute `prefixSize` arrays for each parent's `kids` list (`prefixSize[i+1] = prefixSize[i] + 1 + size(kids[i])`).
   - In `ZtLayout.focusLens()` (`layout.js:122`):
     - Compute `columnOf` widths by iterating only `shown` nodes rather than scanning all `tree.order` (`6,766` nodes).
     - In `place()`, iterate only the kept window indices + linked children on `kids` (using `prefixSize` differences in `O(1)` to compute folded/bundle `cards` counts instead of looping over every hidden sibling and writing `bundleOf.set(kids[i], bundle)` for thousands of hidden items). Resolve hidden-predecessor bundle edges via binary search on the parent's small list of bundle intervals (`<= 2` intervals per windowed parent).
     - Replace `path.unshift(at)` in `pathTo()` (`layout.js:80`) with `push` + `reverse()`.
2. **Incremental Rail & Topbar Updates (`src/gui/app.js`):**
   - Key the Rail DOM by `(workspace, catalogVersion/treesKey, locksSignature)` so same-tree and cross-tree Card switches **never rebuild 85+ drawer DOM elements or rewire tree menus**—simply toggle `.on` on the previous and new active drawer elements!
   - Build Topbar breadcrumbs directly from the cached LRU `byCoordId` map without rebuilding a temporary `Map` on every switch.
3. **Reader KaTeX Cache, Fragment LRU & CSS Containment (`src/gui/app.js`, `src/gui/app.css`):**
   - Cache rendered KaTeX output by `(tex, displayMode)` in a bounded LRU (`MAX_KATEX = 2000`) so repeated economics/math symbols render via string/node lookup instead of re-parsing TeX.
   - Cache the prepared reader DOM fragment (`.md` + wired links/math) for the last `8` visited Cards (keyed by `(card_id, archive_revision, authored_fingerprint)`), making `Back`/`Forward` and repeated Card bounces effectively instant (~0 ms KaTeX cost).
   - Add `content-visibility: auto; contain-intrinsic-size: auto 80px;` to direct children of `.md` (`src/gui/app.css`) so large math-heavy Cards (`22|yt`, 8,730 DOM nodes) skip off-screen layout and paint.
   - Fold/slice huge generated HTML tables (Term/Cited lists) at row 50 *before* inserting into DOM templates.
4. **Lightweight On-Demand Constellation (`src/gui/app.js`, `src/gui.rs`):**
   - Replace `overview.trees.findIndex()` in `sky.build()` (`app.js:5299`) with an `O(1)` `Map(tree -> index)`.
   - Make `sky.invalidate()` set a dirty flag only; defer `sky.build()` until `state.mode === 'constellation'`.
   - Remove the double draw between `sky.show()` and `sky.fit()`.
   - Once `/api/graph` is removed from `boot()`, serve a compact `GET /api/sky` endpoint (tree discs + inter-tree bundle counts + compact node `[treeIdx, depth, parentIdx, inbound]` tuples) **only when Constellation is opened**.

### Workstream D — Compatibility, Phased Rollout & Verification

- **Portable Export (`src/gui/portable.js`, `src/gui/portable-rules.js`):** Keep `cards.json` format unchanged. `portable.js` already serves `/api/*` from in-memory `cards.json` and can answer `/api/resolve` and `/api/sky` directly in-process with zero schema breakage.
- **MCP & Domain Parity:** `src/mcp.rs` (`get_card`, `get_connection_tree`, `list_coordinates`, `ask_box`) and `src/ops.rs` public semantics remain unchanged.
- **Phased Rollout:**
  1. *Phase 1 (Client-only, zero wire risk):* Prepared-tree LRU (`MAX=6`) skipping `cardMap`/`outline` rebuilds, `layout.js` `O(|shown|)` `focusLens` + `O(d)` `edgeSplit`, Rail `.on`-class toggle, KaTeX + Card fragment cache, `sky` `Map` + lazy build.
  2. *Phase 2 (Server hot-path wins):* `Snapshot::sides()` `BTreeMap` range scan, bounded `App::card()` serialization, single `TreeShape` in `tree_raw()`, inline `places` stamps without full `TreeShape`, parallel `/api/card` + `/api/tree`.
  3. *Phase 3 (Boot unblocking):* Slim `/api/overview`, lazy `/api/locks`, remove `/api/graph` from `boot()`, add `/api/resolve`, decouple `route()` from `refresh()`.
  4. *Phase 4 (Constellation endpoint):* On-demand compact `/api/sky`.
- **Verification:**
  - `cargo test --all-targets` (existing unit + `large_tree_tests.rs`, `browse_lag_tests.rs`, `gui_coordinates.rs`, `portable_export.rs`).
  - `node scripts/gui-bench/lens-bench.mjs` extended to verify `focusLens` node-visit counts stay `O(|shown|)` regardless of `N=6,766`.
  - `node scripts/gui-bench/cold-card.mjs` + `scripts/gui-bench/probe.js` on an isolated test box verifying: (a) zero `/api/graph` and `/api/locks` calls on `boot()`, (b) zero `/api/tree` and `outline()` calls on same-tree or cached A→B→A switches, and (c) elimination of >50 ms long tasks on warm navigation.
