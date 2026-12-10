# ZT Highlighting Architecture & Model/Math Card Latency Proposal (Combined Edition)

Owner: Xingtong Chen  
Baseline: `E:\zet` (`zt 0.72.0`, commit `feb10ea3`, live archive `D:\zt`, `80,204` Cards, `stein2005real` with `4,687` Cards)  
Scope: `src/model.rs`, `src/math.rs`, `src/ops.rs`, `src/gui.rs`, `src/read.rs`, `src/gui/app.js`, `src/gui/chart-frame.js`, `src/gui/app.css`, `src/gui/portable-rules.js`, `src/session.rs`

---

## Executive Summary

Live Browser MCP (`browsermcp`) profiling on `http://127.0.0.1:4717/#/card/stein2005real%2F4%7Cc%7Cd%7Ca%7Cc%7Cb` shows that while earlier GUI work (`1d279822`, `docs/gui-performance-redesign-proposal.en.md`) reduced regular Card reads to **3 ms**, clicking around a **Math unit** or **Model part** such as `stein2005real/4|c|d|a|c|b` (`非例` under definition unit `stein2005real/4|c|d|a|c`) still freezes focus/highlight transitions for **11.5–13.9 seconds** per click (`1,211 ms` on Theory Card `stein2005real/4|a`, `145–240 ms` on plain economics models).

The root cause is in the Rust Model/Math read path rather than client DOM/hover rendering (which measures `0.0–0.3 ms` on hover and `58 ms` on render):
1. `App::card()` calls `Snapshot::model_in()` → `model::structure_in_with()`, which builds `Filing::of` and `ModelParts::of_with` from scratch across all **80,204** Cards on every Model/part read.
2. For Math units, `math::unit_report()` calls `view.citers(head)` and `unit_study()` calls `citers.iter().max_by_key(|c| view.citers(c).len())`. Every faceted Model part citing `head`—and every faceted Model part citing each first-level citer—hits `model::heads_with()`, which **re-parses every `CardType::Model` Card's raw text across all 80,204 Cards** and rebuilds `Filing` + `ModelParts` each time.
3. On the client, `readSelection()` always fetches `/api/card` over HTTP without reusing cached same-revision reads, and several highlighting surfaces (`pending-target`, `wireUnitReader` label hover, `theoryBoard`, `chartSheet`, `study.open`) contain concurrency or alias-matching bugs exposed during slow transitions.

Following a structured problem brief and a read-only audit by Astra (`gpt-6.2-astra`, `high` effort), this combined proposal:
1. Maps the project's complete highlighting and focus architecture alongside live Chrome measurements;
2. Summarizes verified Rust and JS root causes and 11 concrete bugs/logical inconsistencies;
3. **Refutes and prunes four Astra overdesigns/overdefinitions** (a concurrent single-flight LRU head-report cache inside `Snapshot` before measuring post-index speed, multi-shape synthesis + pre-flight `/api/overview` validation in the client card cache, an extra `/api/card` query flag for label hover, and a synthetic 80k model-graph benchmark + brittle sub-millisecond `p95` release-gate matrix); and
4. Specifies a lean **four-pillar design** ready for implementation.

---

## 1. Observed Phenomena in Chrome (`browsermcp` Baseline)

All measurements were recorded in Chrome against the running `zt` daemon (`D:\zt`, `80,204` Cards: `8` Human, `80,196` AI agent) starting at `#/card/stein2005real%2F4%7Cc%7Cd%7Ca%7Cc%7Cb`:

| Target / Action | Card Type & Structure | Request / Handler | Observed Latency | Payload / Notes |
|---|---|---|---|---|
| `stein2005real/4|c|d|a|c|b` | Model part (`非例`), unit `definition`, 2 parts, `load: 8`, `discussed by 20` | `GET /api/card?at=…&places=1` | **12,851 ms** | 17,098 B; `.pending-target` + `"The box is busy"` shown |
| `stein2005real/4|c|d|a|c` (Map click) | Math unit head (`definition`, `←22`) | `GET /api/card?at=…` | **13,828 ms** | 27,093 B |
| `stein2005real/4|c|d|a|c` (Model tab click) | Same unit head with `places=1&via=…` | `GET /api/card?at=…&places=1&via=…` | **11,482 ms** | 58 ms client `longtask` after arrival |
| `stein2005real/4|c|d|a|c|a` | Sibling Model part (`例子`) | `GET /api/card?at=…&places=1` | **13,608 ms** | — |
| `stein2005real/4|a` | Theory Model Card (`form: theory`) | `GET /api/card?at=…&places=1` | **1,211 ms** | 103 buttons in `.theory-board` (84 KB DOM) |
| `arrocannarsa2026flight/3|e|a|h` | Economics Model part (`form: null`, 256 parts, 20 blocks) | `GET /api/card?at=…&places=1` | **203 ms** | `becker2025division/3|a|a`: 222 ms; `acemoglu2007equilibrium/2|a|a|f`: 188 ms; `haeckl2026dont/8|a|a|b`: 145 ms |
| `stein2005real/12|ai`, `4|c|d|a`, `stein2005real` | Regular / Term / Root Cards (non-model) | `GET /api/card?at=…` | **3 ms** | `12|ai` is 40,305 B and still completes in 3 ms |
| Auxiliary endpoints | `/api/places`, `/api/distant`, `/api/overview`, `/api/tree?id=stein2005real` | Normal reads | **2–8 ms** (`tree`: **387 ms**) | `stein2005real` tree has 4,687 Cards; `/api/sky` lazy 1,029 ms (10.5 MB) |
| Client hover / toggle | Map node `pointerenter`, Model-board `pointerenter`, `Term uses` toggle | Client JS only | **0.0–0.3 ms** | No `/api/card` triggered on map/board hover |

---

## 2. Comprehension of Highlighting Across the Project

Highlighting in ZT spans seven coordinated UI surfaces in the GUI plus one terminal TUI layer:

1. **Navigation, Focus & Pending Highlighting (`src/gui/app.js`, `src/gui/app.css`):**
   - Clicking any Card on the Map, Reader chip/link, Model tab, Model board, or Theory board invokes `go(address)` → `route()`.
   - `route()` increments a `latestOnly` sequence (`pointerLoads`), aborts any prior `AbortController`, and calls `showPending(pointer, seq)` (`app.js:2525`): after **300 ms** it adds `.reader.pending` (faded card + animated top pencil rule) and `.node.pending-target` (`box-shadow: var(--card-shadow-lift)` in `app.css:3097`); after **5,000 ms** it adds `.reader.slow` and `"The box is busy · fetching <address>"`.
   - When `readSelection()` resolves, `commitReader()` updates `state` and `renderAll()` switches committed highlights across all views: `.node.focus` + `POINTER` badge (`app.css:532`), `.edges .hot` arcs, `.drawer.on` in the cabinet (`app.js:3342`), breadcrumb pill, coordinate stamps, `.model-tab.here`, Model/Theory board focus, and Table focus.
2. **Map Hover & Crossings (`src/gui/app.js:3945, 4046`, `src/gui/connections.js:405`):**
   - Hovering a non-bundle Map node sets `hovered = address` and repaints retained SVG paths (`paintEdges()`), adding `.e-link.peek`, `.e-term.peek`, and visible Connection-tree crossings (`CONN.visibleCrossings()`).
3. **Model Board & Block Board (`src/gui/app.js:6725, 7009`):**
   - Small models (`modelBoard`) assign `here`, `near`, `mid`, `far` classes to slips and `.hot` to incident `.mb-thread` SVG arcs (`isHot`).
   - Chaptered or >20-part models (`blockBoard`) dynamically recompute `ZtLayout.blockLayout(..., { hover })` and redraw `.mbk-ribbon.hot` + `.pointing-line` on hover.
4. **Theory Board (`src/gui/app.js:7970, 8044`):**
   - `paint(focus)` assigns `here` / `near` / `keep` / `far` to `.tb-unit` nodes and toggles `.hot` / `.quiet` on `.tb-thread` groups on `pointerover` / `pointerleave`.
5. **Chart Sheet ↔ Card Cross-Highlighting (`src/gui/app.js:572, 726, 908`, `src/gui/chart-frame.js:168`):**
   - Hovering `a.zt-link[data-target]` in a Card sends `postMessage({ zt: 'hl', target })` to the enlarged sheet iframe, which applies `.zt-hl` to `[data-zt]` elements; hovering a `[data-zt]` box inside the chart posts `{ zt: 'hover', target }`, which toggles `.zt-lit` (`app.css:1830`) on matching `.card .md a.zt-link[data-target]`.
6. **Unit Reader & Study Desk Label-Chip Highlighting (`src/gui/app.js:7808–7872, 8256`):**
   - `chipLabels()` turns `(H1)` / `（C1）` into `.lchip` buttons. `wireLabels()` toggles `.lchip.on` and `.lchip-lift` on matching `[data-labels]` elements on hover/focus. On a unit's Model Card, `wireUnitReader()` lazily triggers `Promise.all(model.parts.map(p => cardAt(p.address)))` on first hover/focus to populate `.mb-slip[data-at]` `data-labels`.
7. **Table, Constellation, Term Tooltips & TUI Session:**
   - Table (`app.js:5154, 5311`) repaints `.thread.hot/.warm/.faint` on `.tcard` hover; Constellation (`app.js:5890, 6033`) draws focus/hover sprays on canvas; Term links (`app.js:8639`) position `.zt-term-tip` on `pointerenter`/`focus`; Terminal Session (`src/session.rs:1776, 1808, 2724`) highlights links with ink/underline and screen/editor selections with reverse video.

**Why highlighting lags on `stein2005real/4|c|d|a|c|b`:** The pending-target highlight appears at 300 ms and stalls for 11.5–13.9 s solely because `readSelection()` is blocked waiting for `GET /api/card`.

---

## 3. Root-Cause Diagnosis & Bugs / Inconsistencies Found

### 3.1 Backend Latency Root Causes (`src/gui.rs`, `src/ops.rs`, `src/model.rs`, `src/math.rs`)

1. **No shared `ModelIndex` on `Snapshot` (`src/ops.rs:1996, 2401`, `src/model.rs:1349`):**
   - `Snapshot` caches `model_heads` for `model_heads_at()`, but `Snapshot::model_in()` calls `model::structure_in_with()`, which unconditionally builds `Filing::of(by_address)` and `ModelParts::of_with(...)` across all **80,204** Cards on every Model/part read (~150–240 ms even on `form: null` economics models).
2. **`heads_with` catastrophe in `unit_report` & `unit_study` (`src/math.rs:351, 386, 591, 705`, `src/model.rs:843–869`):**
   - `unit_report` calls `view.citers(head)`, which calls `view.citer(source)` → `model::heads(source, ...)` → `model::heads_with()`. For every citing **Model part** (non-head, faceted), `heads_with` **re-parses every `CardType::Model` Card in the entire 80,204-Card archive from raw `card.text`**, rebuilds `Filing::of`, and rebuilds `ModelParts::of_with`.
   - `unit_study` (`src/math.rs:705`) then executes `citers.iter().max_by_key(|citer| view.citers(citer).len())`, repeating that `heads_with` full-archive scan for every citer of every first-level citer (e.g., `stein2005real/4|c|d|a|c` has load 8 across high-load theorems/propositions, triggering dozens/hundreds of full 80k-Card rebuilds = **11.5–13.9 s**).
3. **Redundant `unit_of`, `theory_report`, and `lent_report` work:**
   - `build_report` (`src/model.rs:2509`) calls `view.unit_of(&read.target)` → `model::heads()` instead of checking the already-computed `models`.
   - `theory_report` (`src/math.rs:946`) builds a second `Filing::of` + `ModelParts::of` inside `structure_in_with` and rescans `theories_of` repeatedly across `tools` and `users` (~1.2 s on `stein2005real/4|a`).
   - `lent_report` (`src/model.rs:1667`) re-parses borrower raw `card.text` via `parse_card_text` despite `Snapshot::parsed` already holding every parsed Card.

### 3.2 Verified Bugs & Logical Inconsistencies (Backend & Client)

| # | Location | Bug / Logical Inconsistency |
|---|---|---|
| 1 | `src/math.rs:338, 373, 424, 660, 923` vs `src/ops.rs:1951, 2004` | **Promoted Handles disappear from Math reports:** `Snapshot::inbound` stores canonical addresses, while `math::View::reads` uses `str::to_string` without resolving Handles via `canonical()`. Links to promoted Handles navigate in the UI yet drop out of `load`, `citers`, `unit_premises`, `tools`, and `theory_members`. |
| 2 | `src/math.rs:351` vs `src/math.rs:946, 1042` | **Dual Unit/Theory load implementations:** `unit_report` resolves citers through `model::heads`, while `theory_report` uses `ModelParts::of` directly; both can disagree with alias-aware Model reports. |
| 3 | `src/math.rs:262, 283` vs `src/model.rs:907` | **Fence/Link inconsistency in `section_links`:** `theory_members` / `section_links` scans raw lines without `fenced_code_ranges` and accepts `LinkForm::Term`, whereas `model::section_lines` is fence-aware and ordinary-link only. |
| 4 | `src/model.rs:1123` vs `src/model.rs:1641` | **`lent_report` lists rejected imports:** `单卡 [[whole_head]]` is rejected during `expand_with_filing`, yet `lent_report` still emits the borrower because it reads raw `import_lines` without checking expansions. |
| 5 | `src/model.rs:1768, 1942, 1951` | **`分部` divisions ignore Handles:** `parse_divisions` and `part_faults` compare raw link targets instead of resolving canonical addresses. |
| 6 | `src/math.rs:622` vs `CONTEXT.md:282`, `tests/math_units.rs:562`; `src/math.rs:705` | **Documented semantic quirks to preserve:** `building_block` counts own theory + distinct external citing theories (tested in `math_units.rs:562`), and `top_user` `max_by_key` breaks ties toward the last citer in Folgezettel order (including non-unit Cards). Refactors must preserve both explicitly. |
| 7 | `src/gui/app.js:2539` vs `3734` | **Pending Map highlight race:** `setClass()` resets `el.className` when `ztBase` changes, erasing `.pending-target`; coordinate routes (`#/place/…`) also need `coordId` matching rather than `.node[data-address]` alone. |
| 8 | `src/gui/app.js:726, 798` & `chart-frame.js:168` | **Chart Sheet stale `lit` & Handle mismatch:** `chartSheet.open()` can replace the iframe without resetting `lit`, and literal `target` matching misses `Handle` ↔ `Home` equivalence (`home` already exported in `ZT_LINKS` at `gui.rs:3608`). |
| 9 | `src/gui/app.js:8055, 8092` & `6894` | **Theory/Model board hover & double-draw:** Moving into gaps on `theoryBoard` leaves stale hover; `ResizeObserver` calls `paint(open)` and clobbers active hover; initial `setTimeout(draw)` + `ResizeObserver(draw)` draws twice on mount. |
| 10 | `src/gui/app.js:7830, 7858` | **Unit label hover (`wireUnitReader`) races:** First `(H1)` hover fires N `/api/card` calls, uses global `document.querySelector('.mb-slip[data-at=…]')` (mutating a replacement board if the user navigated away), and clears `.lchip.on` on pointer-leave even while keyboard focus remains. |
| 11 | `src/gui/app.js:6560, 7749, 8230` | **`study.open` loses `via` & `cardCache` rejection race:** `study.open(card.address)` re-fetches via `cardAt` without `via`, losing borrowed-unit context; `cardCache` deletes on `.catch()` unconditionally, letting an aborted/older-fingerprint rejection evict a newer in-flight promise. |

---

## 4. Refutation of Astra Overdesign & Overdefining

Astra's code audit is accurate on the root causes and bugs above, but four parts of Astra's proposal add unnecessary complexity or premature specifications. We explicitly refute and prune them:

1. **Refuted: Concurrent Single-Flight Bounded LRU Head-Report Cache inside `Snapshot` (with 3-field Selection Overlay).**
   - *Astra proposed:* Adding a concurrent per-head report cache with non-blocking single-flight coordination inside `Snapshot`, plus overlaying `models`/`facet`/`emphasis` per part.
   - *Why it is overdesign:* Once `ModelIndex` and `MathIndex` eliminate the archive-wide scans and `parse_card_text` loops, a small unit (`stein2005real/4|c|d|a|c`, 2 parts, 8 citers) builds its report in a few milliseconds, and the client cache makes intra-model tab switches (`Model -> 例子 -> 非例 -> Model`) zero-HTTP (`0 ms`). Adding concurrent per-key single-flight LRU machinery inside `Snapshot` before profiling post-index head assembly adds lock/eviction complexity for an unmeasured second-order cost.
2. **Refuted: Multi-Shape Client Cache Synthesis (`places`/`text`/`sides=all`/`inbound=all`) & Pre-Flight `/api/overview` Validation.**
   - *Astra proposed:* Caching all Card endpoint shapes in one client store with alias backfill and validating cached navigation hits against `/api/overview` if immediate external-write freshness is required.
   - *Why it is overdesign:* Checking `/api/overview` before a cached navigation hit adds a network round-trip to every click, defeating zero-HTTP switching; ZT's existing `state.preparedTrees` already bounds cross-client staleness by the 4 s heartbeat + immediate post-write invalidation. Rare explicit actions (`text=1` for Edit, `sides=all`, `inbound=all`) should simply bypass the cache, while the read cache only needs standard reads (`places=1` as a strict superset of default `cardAt`).
3. **Refuted: New Optional `/api/card` Query Flag (`?unit_labels=1`) for Label Hover.**
   - *Astra proposed:* Adding an extra query parameter to `/api/card` just for `wireUnitReader` label projections.
   - *Why it is overdefined:* Unit models are small (typically 2–12 parts). Returning a compact `part_labels` map directly inside `model.math` on unit heads (only when labels exist, ~15 lines in `src/math.rs`) removes the N hover fetches cleanly without expanding the HTTP query surface.
4. **Refuted: Dual-Gate Allowlist Diff Harness, Synthetic 80k Model Generator, and Fixed `p95 < 1 ms` / `≤ 10 ms` Release-Gate Matrix.**
   - *Astra proposed:* A custom two-stage field-allowlist JSON diff framework, a synthetic 80k Model-graph generator for `gui-bench`, and hard-coded `p95 < 1 ms` / `p95 <= 10 ms` machine thresholds.
   - *Why it is overdefined:* Consistent with `docs/gui-performance-redesign-proposal.en.md` §3.4, hard-coded millisecond `p95` thresholds are brittle across machines, and bespoke allowlist frameworks duplicate ZT's existing Rust test suites. Use ZT's existing tests (`tests/model_structure.rs`, `tests/math_units.rs`, `src/gui/browse_lag_tests.rs`, `src/gui/large_tree_tests.rs`) with lightweight `#[cfg(test)]` build counters and CI-safe latency ceilings, plus a small unit workload in `scripts/gui-bench/cold-card.mjs`.

---

## 5. Final Consolidated 4-Pillar Design Proposal

```mermaid
flowchart LR
    subgraph S["Snapshot (src/ops.rs, once per archive revision)"]
        MI["OnceLock&lt;ModelIndex&gt;<br/>filing, parts_by_head, heads_by_part, imports"]
        MAI["OnceLock&lt;MathIndex&gt;<br/>theories_by_unit, lazy typed links, memoized citers & premises"]
    end
    CARD["GET /api/card (src/gui.rs) & read::model (src/read.rs)"] --> MI
    CARD --> MAI
    subgraph C["GUI Client (src/gui/app.js)"]
        CACHE["cardReadCache (LRU, keyed by revision + address + via + places)"]
        HL["Synchronous Highlighting<br/>pending-target from route state, board-scoped labels, canonical chart hl"]
    end
    CARD --> CACHE --> HL
```

### Pillar 1 — Snapshot-Level Shared Model & Math Indexes (`src/ops.rs`, `src/model.rs`, `src/math.rs`, `src/read.rs`)

1. **Replace `Snapshot::model_heads` with `OnceLock<ModelIndex>` (`src/ops.rs`, `src/model.rs`):**
   - Store owned canonical addresses in `ModelIndex`: `filed_head_by_part`, `parts_by_head`, `heads_by_part` (filed head first, then others in `address_order`), and `imports_by_head` (including malformed declarations for diagnostics and valid `Expanded` blocks/closures).
   - Build `ModelIndex` once lazily on first `model_heads_at` or `model_in` call using `Snapshot::parsed` and `Snapshot::canonical` (zero `parse_card_text` calls; non-model Cards return `None` before initializing `ModelIndex`).
   - Pass `&ModelIndex` into `structure_in_with`, `build_report`, `lent_report` (reusing `imports_by_head` / `Snapshot::parsed`), and `math::View`.
2. **Add `OnceLock<MathIndex>` for `math::View` (`src/ops.rs`, `src/math.rs`):**
   - Initialize lazily only when a Model has a `MathForm` (`theory` or unit), keeping plain economics models untouched.
   - Precompute bidirectional Theory membership (`members_by_theory`, `theories_by_unit`) using fence-aware ordinary-link scanning and canonical resolution.
   - Lazily memoize per-source classified ordinary/term links (`read_link_kinds_from_parsed` with canonical targets), per-target canonical `citers(target)` vectors (using `Snapshot::reverse_inbound` + `ModelIndex` first-head collapse, shared by both `unit_report` and `theory_report`), and per-unit `(premises, statement_premises)`.
   - Export `part_labels` inside `unit_report`'s JSON (mapping member address → label list) when non-empty so unit label hover requires zero extra `/api/card` requests.
3. **Unify `read::model_value` (`src/read.rs:91`):**
   - Route scoped `read::model` Snapshots through the same `ModelIndex`/`MathIndex` path (with `Snapshot::canonical` resolution), keeping scoped SQL loading intact.

### Pillar 2 — Bug & Logical Inconsistency Fixes

1. **Backend semantic & Handle-resolution fixes:**
   - Pass `&|t| snapshot.canonical(t).to_string()` into `math::View` so `citers`, `unit_premises`, `tools`, `theories_of`, and `theory_members` resolve promoted Handles consistently with `structure_in_with`.
   - Unify `section_links` (`src/math.rs:283`) on fence-aware ordinary-link scanning (`model::section_lines` behavior); resolve targets in `parse_divisions` (`src/model.rs:1942`) before `part_faults`.
   - Compute `lent_report` (`src/model.rs:1641`) from accepted `imports_by_head` expansions (excluding rejected `单卡 [[whole_head]]` imports) without raw `parse_card_text`.
   - Preserve tested `building_block` and `top_user` (`max_by_key` last tie) semantics explicitly.
2. **Client highlighting & race fixes (`src/gui/app.js`, `src/gui/chart-frame.js`):**
   - Derive `.pending-target` from active `state.navigation` during Map node `sync()`, matching both filing addresses and `coordId` stations.
   - Canonicalize `chartSheet` `hl`/`hover` comparisons using `ZT_LINKS[t]?.home || t` in `chart-frame.js` and `canonical` / `target` in `app.js`, and reset `lit` in `chartSheet.open()`.
   - Track `pointed` explicitly in `theoryBoard`, repaint `pointed ?? open` on resize, and coalesce `draw()` into `requestAnimationFrame` in both `modelBoard` and `theoryBoard`.
   - Scope `wireLabels` and `wireUnitReader` strictly to the active board container (reading `part_labels` synchronously when present, checking container `.isConnected` on fallback) and track pointer hover vs. keyboard focus separately.
   - Pass `card.model.head.address` / effective context into `study.open()` so shared parts keep their borrowed unit.

### Pillar 3 — Lean Client Card-Read Cache (`src/gui/app.js`)

- Upgrade `cardCache` into a small count-bounded LRU (e.g. `MAX_CARD_CACHE = 24`) keyed by `(archive_revision, canonicalOrRequestedAddress, via || '')` for standard reads:
  - `readSelection()` reads/writes the `places=1` entry; `cardAt()` reuses an existing `places=1` entry if present, otherwise fetches and caches the default entry (`places=1` is a strict superset).
  - `cardWith(card, 'text')` and `cardWith(card, 'inbound')` bypass the cache so Edit and `+N more` always read fresh/full payloads.
  - Abortable navigation keeps its own `AbortController` separate from background `cardAt()` calls; `.catch()` removes a cache entry only if the stored promise identity still matches (`===`); any acknowledged write or `state.revision` change clears the cache.
  - Preserve `portable.js` / `portable-rules.js` offline adapter behavior unchanged.

### Pillar 4 — Lean Verification Plan

1. **Exact Parity & Bug Regression Tests (`tests/model_structure.rs`, `tests/math_units.rs`, `src/read.rs`):**
   - Assert exact `serde_json::Value` parity before/after indexing on representative Model, Unit, Theory, shared-block, and `via` fixtures.
   - Add targeted unit tests for promoted Handle resolution in `math::View`, fence-aware `theory_members`, `lent_report` rejected `单卡` whole-head imports, `分部` Handle resolution, and `unit_load == theory_order.load`.
2. **Deterministic Work Counts & Latency Ceilings (`src/gui/browse_lag_tests.rs`):**
   - Add `#[cfg(test)]` build counters on `Snapshot` (`model_index_builds`, `math_index_builds`, `citers_builds`): opening head → `非例` → `例子` → head on one revision initializes `ModelIndex` and `MathIndex` at most once; ordinary Card reads initialize neither; `citers(citer)` builds once per target.
   - Add a multi-level citer fixture (e.g., definition cited by Model parts of high-load theorems) verifying warm `/api/card` latency stays well under CI-safe bounds (`< 50 ms`).
3. **Client JS & Bench Checks (`src/gui/large_tree_tests.rs`, `scripts/gui-bench/cold-card.mjs`):**
   - Node tests for `cardCache` fingerprint/rejection race, `via` separation, and `wireLabels` board isolation.
   - Add a Math unit / Model part target to `scripts/gui-bench/cold-card.mjs` to measure real daemon cold/warm latency before and after implementation.
