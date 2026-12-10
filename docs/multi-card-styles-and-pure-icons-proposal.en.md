# Multi-Style Composition and Pure Icon Styles: Proposal and Technical Design

Owner: Xingtong Chen  
Status: Proposal (extends `zt` 0.74.1 at commit `39a56b2a`; builds on `docs/card-styles-proposal.md`). Design finalized after 2 rounds of review and refutation with Astra `gpt-6.2-astra`.  
Scope: `src/card_style.rs`, `src/coord.rs`, `src/archive.rs`, `src/ops.rs`, `src/read.rs`, `src/connection.rs`, `src/mcp.rs`, `src/scope.rs`, `src/gui.rs`, `src/dump.rs`, `src/export.rs`, `src/session.rs`, `src/gui/app.js`, `src/gui/app.css`, `src/gui/connections.js`, `src/gui/portable-rules.js`, `skills/zt/SKILL.md`, `tests/`

---

## Executive Summary

This proposal extends ZT's **Free Card Styles** (`card_styles`, introduced in `0.73.0` and updated with seals in `0.74.0`–`0.74.1`) from a single style per Card to **unordered multi-style composition with first-class pure icon styles**:

1. **Respect the `0.73.0`–`0.74.1` framework:** Preserve the unified `card_styles` definition table (`style_id`, `workspace`, `name`, `fill`, `edge`, `svg`), Workspace isolation (`human` vs `agent`), immutable `card_id` / `tree_id` identity bindings, `0.70.1` plain-paper Home trees, Tree Lock compatibility, and strict orthogonality to `card_type`, `side`, and `term`.
2. **First-class pure icon styles & rich icon library:** Recognize `svg`-only definitions (`fill = NULL, edge = NULL, svg IS NOT NULL`) as **pure icon styles** rendered as crisp monochrome outline seals on bare paper alongside tinted seal styles (such as *Ancient Egypt*'s gold-on-lapis seal). Split the static starter catalog so **surface starters** (`Revisit`, `Compare`, `Question`, `Core`) are color-only (`svg: null`) while a broader **icon starter catalog** offers subject/nature pure-icon presets on demand (e.g., *Ancient Egypt*, *Person / Biography*, *Primary Source*, *Law / Institution*, *Economy / Trade*, *Religion / Culture*, *Place / Geography*, *Method / Model*).
3. **Unordered multi-style composition per Card with channel-capacity rules:** A Card holds an unordered set of `style_id` bindings (`PRIMARY KEY (card_id, style_id)`), displayed in deterministic `style_id` order (no user-managed ordering or drag-sorting). Because style elements have different physical capacities on an index card:
   - **Seals / Icons (`svg IS NOT NULL`) are stackable:** Any number of pure-icon or tinted-seal styles can coexist on one Card (e.g. *Ancient Egypt* + *Person / Biography*), rendered side-by-side in a unified seal group after the Home Tree seal (still deduplicating a Card seal whose `style_id` matches the Home Tree's `tree_style_id`).
   - **Card Surfaces (`svg IS NULL`) are exclusive:** A Card has one paper face (`fill`) and one right edge bar (`edge`), so at most **one** surface style (`svg IS NULL`) may bind to a Card alongside its seals. Trees keep their single `tree_style_assignments` binding.
4. **Refined through two rounds of Astra debate:**
   - **Refuted Overdesign #1 (`expected_style_ids` CAS & Apply/Cancel modal):** Replaced Astra's modal draft + `expected_style_ids` optimistic-concurrency conflict flow with an **immediate-toggle, stay-open** Style Picker backed by serialized per-click writes (`add_card_style`, `remove_card_style`, `set_card_surface`), keeping 1-click speed and protecting concurrent seals without CAS boilerplate.
   - **Refuted Overdesign #2 (Legacy `style: null` fallback lie & redundant Card write tools):** Rejected returning `style: null` / `style_id: null` on Cards with 2+ styles (which misleads callers into thinking a Card is unstyled) and pruned 4 Card-binding tools (`set_card_style`, `set_card_styles`, `add_card_style`, `remove_card_style`) down to 3 orthogonal tools (`add_card_style`, `remove_card_style`, `set_card_surface`) with clean `style_ids` + `styles` dictionary across live ZT, isolating legacy scalar compatibility strictly at the portable reader boundary (`portable-rules.js`).
   - **Caught bugs & gaps:** Fixed `STARTER_STYLES` currently blocking face tints on all 4 starters (`svg` present on `Revisit`), unified `[Home seal] [Card seals...]` order (fixing `coordinateHead` vs `applyCardAppearance` inversion), enforced `BEFORE UPDATE OF svg` conflict protection when a seal becomes a surface, fixed `Finder` & `connections.js` style forwarding, and decoupled `DUMP_VERSION = 3` from storage `SCHEMA_VERSION = 4`.

---

## Part I. Product Proposal

### 1. Conceptual Model: Two Roles in One Unified `card_styles` Table

Every definition in `card_styles` continues to hold `{ style_id, workspace, name, fill, edge, svg }`, with no extra table or `kind` enum column. Its visual behavior on a Card derives directly from whether `svg` is set (already established in `zt 0.74.1`):

| Derived Role | Definition Shape | Visual Appearance on a Card | Multiplicity per Card |
|---|---|---|---|
| **Pure Icon Style** | `svg IS NOT NULL`, `fill = NULL`, `edge = NULL` | Monochrome outline seal (`.zt-card-seal`, transparent body, `var(--ink)` rim & glyph on Cards; `currentColor` for Tree seals). | **Many** (unordered set) |
| **Tinted Seal Style** | `svg IS NOT NULL`, `edge` and/or `fill` set | Self-contained colored seal box (`edge` = rim + icon; `fill` = box background when `edge` is also set; otherwise outline seal in the single set color), leaving the Card face untouched (`0.74.1`). | **Many** (unordered set) |
| **Card Surface Style** | `svg IS NULL`, `fill` and/or `edge` set | Card face tint (`fill`, mixed via `color-mix` onto `--stock`) and/or full-height 3 px interior right edge bar (`edge`). | **At most 1** per Card |

**Why this cleanly solves "some elements can coexist, some cannot":**
- **Icons/Seals** sit in discrete boxes along the top row—each seal owns its own tiny badge (or outline glyph), so attaching *Ancient Egypt* (gold-on-lapis seal), *Person / Biography* (pure outline seal), and *Primary Source* (pure outline seal) to the same Card produces three unambiguous, non-interfering seals.
- **Face tint (`fill`) and right edge bar (`edge`)** on a `svg IS NULL` style belong to the entire index card's surface. Allowing at most one surface style per Card prevents muddied overlapping tints or competing right-edge bars, while letting any Card combine **one surface style** (e.g., *Revisit*) with **any number of icon/seal styles** (e.g., *Ancient Egypt* + *Person / Biography*).
- **Order does not matter:** Bindings are stored as a mathematical set `(card_id, style_id)`. Display order is deterministic (`style_id` ascending on the wire/DOM, so renaming a style updates its label without jumping seals around).

### 2. The Deciding Example

Suppose:
- Topic Tree `0` (Conquests) has no Tree style.
- Topic Tree `1` (Egypt Notes) has Tree style **Egypt** (`fill` = `#1e3a8a` lapis, `edge` = `#d4af37` gold, `svg` = pyramid glyph).
- The workspace also defines:
  - **Biography** (`fill = null, edge = null, svg = <person-scroll>`) — a **pure icon style**.
  - **Revisit** (`fill = "#f7d6dc", edge = "#8b1e2f", svg = null`) — a **surface style**.
- Card `0/1` discusses the biography of an ancient Egyptian commander. The owner attaches **Egypt**, **Biography**, and **Revisit** to the Card and mounts it twice in Connection Tree `~7`. The owner then moves its Filing Coordinate to `1/1` in Egypt Notes.

| Visual Channel | In Conquests (Home) | On Both Mounts in `~7` | After Refiling to `1/1` in Egypt Notes |
|---|---|---|---|
| **Face tint (`--zt-fill`)** | Rose (`Revisit`) | Rose (`Revisit`) | Rose (`Revisit`) |
| **Right edge bar (`--zt-edge`)** | Dark red (`Revisit`) | Dark red (`Revisit`) | Dark red (`Revisit`) |
| **Top origin stripe** | None (at Home) | Conquests origin color | Egypt Notes gold/lapis ink on the mounts in `~7` |
| **Seal group on top row** | `[Egypt Card seal]` + `[Biography outline seal]` | `[Egypt Card seal]` + `[Biography outline seal]` | `[Egypt Home seal]` + `[Biography outline seal]`. The Home seal suppresses the duplicate **Egypt** Card seal. All three Card bindings remain stored. |
| **Clear `Revisit` (`Plain`)** | Face returns to plain `--stock` and both seals stay | Face falls back to the Conquests origin tint and both seals stay | Face returns to plain `--stock` at Home and both visible seals stay |

### 3. User Workflow & Picker Experience

1. **Immediate-toggle Style Picker (stay-open):**
   - Opening **Style** on a Card shows two clear sections backed by the same Workspace library:
     - **Icons & Seals** (`svg IS NOT NULL`): searchable checklist of all seal/pure-icon definitions in that Workspace. Checking or unchecking an icon sends `add_card_style` or `remove_card_style` immediately without closing the picker, so tagging a Card with 2–3 icons takes 2–3 rapid clicks and never overwrites unrelated styles.
     - **Card Surface** (`svg IS NULL`): radio group starting with **Plain (no surface)** followed by all color-only styles in that Workspace. Selecting one calls `set_card_surface` atomically without touching any attached seals.
   - **Starter catalogs (created on demand):**
     - Clicking an unused **Starter icon** creates a pure-icon definition (`fill: null, edge: null, svg`) in `card_styles` and immediately binds it to the Card.
     - Clicking an unused **Starter surface** creates a color-only definition (`fill, edge, svg: null`) in `card_styles` and sets it as the Card's surface.
   - A **Close** button (or `Esc`) dismisses the picker; a serialized request queue ensures rapid clicks commit in exact click order.
2. **Style Editor:**
   - Dynamically labels `fill` and `edge` as **Seal body / Seal rim & icon** when an SVG is present, and **Face tint / Right bar** when SVG is empty.
   - Starter icon buttons in the editor copy **only `svg`** into the editor's SVG box without overwriting the user's chosen `fill`/`edge` colors.
   - If editing a style removes its `svg` (turning a seal into a surface) while any Card already pairs it with another surface style, the server rejects that edit cleanly with `surface_style_conflict` (reporting count and sample addresses) and keeps the editor open.
3. **Tree Appearance:**
   - Unchanged: each Tree still takes at most one Tree style (`tree_style_assignments`) via single-select picker (`Automatic palette` to clear).

---

## Part II. Technical Design

### 4. Database Schema, Exclusivity Triggers, and Migration (`SCHEMA_VERSION = "4"`)

#### Schema (`src/card_style.rs`)
Keep `card_styles` and `tree_style_assignments` unchanged. Replace `card_style_assignments`'s primary key from `(card_id)` to `(card_id, style_id)`:

```sql
CREATE TABLE card_style_assignments (
    card_id   TEXT NOT NULL,
    workspace TEXT NOT NULL,
    style_id  TEXT NOT NULL,
    PRIMARY KEY (card_id, style_id),
    FOREIGN KEY (card_id, workspace)
        REFERENCES card_identity(card_id, owner_workspace) ON DELETE CASCADE,
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);

CREATE INDEX card_style_users ON card_style_assignments(style_id, workspace);
```

- **No redundant `(card_id)` index:** `PRIMARY KEY (card_id, style_id)` already provides leftmost-prefix lookup for listing/clearing one Card's bindings and `card_style_retire_cleanup`. `card_style_users` serves `COUNT(*)`, `ON DELETE CASCADE`, and conflict checks. Keep an ordinary rowid table (`verify_coordinate_fks` in `src/coord.rs:590` reads `rowid` as `i64`).
- **Two-boundary surface exclusivity enforcement:**
  1. **Assignment boundary (`BEFORE INSERT` & `BEFORE UPDATE` on `card_style_assignments`):** Check live identity (`card_identity.status = 'live'`) as today, AND if the incoming `NEW.style_id` has `svg IS NULL`, reject (`RAISE(ABORT, 'zt: a Card can have at most one surface style')`) when another row exists for `NEW.card_id` whose `card_styles.svg IS NULL` (excluding `(NEW.card_id, NEW.style_id)` for idempotency, and excluding `(OLD.card_id, OLD.style_id)` on `UPDATE`).
  2. **Definition boundary (`BEFORE UPDATE OF svg ON card_styles`):** Guarded by `WHEN OLD.svg IS NOT NULL AND NEW.svg IS NULL`: reject (`RAISE(ABORT, 'zt: removing SVG would give a Card two surface styles')`) if any `card_id` bound to `OLD.style_id` also has a different assignment `b` whose `card_styles.svg IS NULL`.
  - In `card_style::update_style` (inside `BEGIN IMMEDIATE`), run the same conflict query beforehand to return a structured `surface_style_conflict` error containing `{ count, examples: [{ address, conflicting_style }] }` (bounded to e.g. 5 samples) before SQLite's trigger fires.

#### Migration & Writer Fencing (`SCHEMA_VERSION = "4"`, `WRITER_EPOCH = 4`)
In `src/archive.rs`, `src/coord.rs`, and `src/card_style.rs`:
1. **`archive::initialize_database` (`src/archive.rs:56`):** Register the matching pre-migration epoch (`2` when `schema_version == Some("2")`, `3` when `schema_version == Some("3")`) before startup checks run metadata writes under existing fences.
2. **`coord::check_generation` (`src/coord.rs:498`):** Recognize `None`, `"2"`, `"3"`, and `"4"`; reject `"1"` or `>= "5"` cleanly without touching the DB.
3. **`coord::ensure_schema` (`src/coord.rs:644`):**
   - `None` (fresh or pre-coordinate): install generation-4 tables directly (keeping existing pre-coordinate backup).
   - `Some("2")`: take verified `VACUUM INTO` + `PRAGMA quick_check` backup (`pre-styles-v4`), drop `WRITER_TRIGGERS`, install generation-4 style tables/triggers directly, register `WRITER_EPOCH = 4`, record generation `"4"`, and verify FKs.
   - `Some("3")`: verify generation-3 style tables exist, take verified `VACUUM INTO` backup (`pre-multi-styles-v4`), and inside one `BEGIN IMMEDIATE`:
     1. Drop `WRITER_TRIGGERS`.
     2. **Explicitly drop `card_style_retire_cleanup` on `card_identity` before touching `card_style_assignments`** (avoiding stale/renamed trigger SQL pointing at a dropped/temp table).
     3. Copy `(card_id, workspace, style_id)` into a temp table, drop `card_style_assignments`, recreate `card_style_assignments` with `PRIMARY KEY (card_id, style_id)`, `card_style_users`, and all assignment/exclusivity/retirement triggers, copy rows back, verify row counts + live status + `verify_coordinate_fks`, reinstall `writer_fence_sql` (`WRITER_EPOCH = 4`), switch connection epoch to `4`, record `"4"`, and commit.
   - `Some("4")`: verify all three style tables exist **and** verify `card_style_assignments` actually has the composite `(card_id, style_id)` PK (via `PRAGMA table_info(card_style_assignments)` `pk > 0` count == 2), then reinstall schema/fences idempotently.
4. **Read-only compatibility (`src/card_style.rs:192, 458, 481`):** `list_styles`, `read_archive_styles`, and `card_style_name` accept `Some("3") | Some(SCHEMA_VERSION)` so read-only openings of an un-upgraded generation-3 archive still read its existing singleton styles instead of appearing empty.
5. **Test fixtures:** Update generation/epoch fixtures (`tests/support/writer.rs`, `tests/multi_coord_storage.rs`, `tests/multi_coord_acceptance.rs`, `tests/card_styles.rs`, `src/coord.rs`), moving the future-generation test to `"5"` and keeping explicit **epoch-2 and epoch-3 writer rejection** tests.

---

### 5. Backend APIs, MCP Tools, Read Projections, and `WriteScope`

#### Storage & Read Projections (`src/card_style.rs`, `src/ops.rs`, `src/read.rs`, `src/connection.rs`, `src/gui.rs`, `src/session.rs`)
- Change `ArchiveStyles.card_styles` from `BTreeMap<String, String>` to `BTreeMap<String, Vec<String>>`, populated via `ORDER BY card_id, style_id` (ascending binary `style_id` order). Keep `tree_styles: BTreeMap<String, String>` singular.
- Replace scalar Card projections cleanly across live ZT (**no misleading `style: null` on multi-styled Cards**):
  - **Detail views (`get_card`, `/api/card`):** Emit `style_ids: Vec<String>` (`[]` when unstyled), `tree_style_id: Option<String>`, and a response-level `styles` dictionary `{ "<style_id>": CardStyle }` covering all referenced Card and Tree styles (plus `archive_revision` on MCP `get_card` to match HTTP `/api/card`). Returned `station`/`coordinate` rows carry the same `style_ids` and `tree_style_id`.
  - **Bulk/list/tree/place views (`get_cards`, `get_tree`, `get_connection_tree`, `get_tree_coordinates`, `list_coordinates`, `/api/tree`, `/api/connection`, `/api/places`, batch `/api/resolve?ats=...`, `Snapshot::summary`):** Every live Card/station/place row carries `style_ids: [...]` and `tree_style_id: ...` (`[]` / `null` on missing stations), paired with one deduplicated top-level `styles` dictionary `{ "<style_id>": CardStyle }`. Single-target `/api/resolve?at=...&summary=1` retains its existing response keys without a top-level `styles` dictionary. On `/api/overview`, include `tree_style_id` on Tree summaries (overview already carries the full `styles` dictionary).
  - **Root Card vs Host Tree (`read::tree`):** Keep root Card `style_ids` explicitly distinct from host Tree `tree_style_id`.
  - **Terminal Session (`src/session.rs:444`):** `card_style_names(conn, row_id)` returns ordered names joined quietly (e.g., `[styles: Egypt, Person, Revisit]`).

#### Write Operations (`src/ops.rs`, `src/mcp.rs`, `src/gui.rs`, `src/scope.rs`)
Replace singular `set_card_style` with **three** orthogonal Card-binding primitives (all inside `ops::style_transaction`, resolving live `card_id` from address / Handle / `place:<coord_id>` / `card_id`, enforcing Workspace ownership and Tree Lock independence):

| MCP Tool | HTTP POST Route | Arguments & Semantics |
|---|---|---|
| `add_card_style` | `/api/card/styles/add` | `(at, style_id)` (`target` alias for `at`). Adds `(card_id, style_id)`. Idempotent (`changed: false` if already present). Fails with `surface_style_conflict` (HTTP `409` / MCP error) if adding a second distinct `svg IS NULL` surface style. |
| `remove_card_style` | `/api/card/styles/remove` | `(at, style_id)`. Removes `(card_id, style_id)`. Idempotent (`changed: false` if absent after target authorization). |
| `set_card_surface` | `/api/card/surface` | `(at, style_id: Option<String>)` (key required; `null` = Plain). Atomically sets the Card's exclusive `svg IS NULL` style (replacing any prior surface style or clearing it when `null`) while leaving all bound `svg IS NOT NULL` seal styles untouched. Refuses a `style_id` whose definition has `svg IS NOT NULL` (`not_a_surface_style`). |

- All three return `{ card_id, address, style_ids, changed, archive_revision }` and bump `archive_revision` once iff `changed == true`.
- Keep `create_card_style`, `update_card_style`, `delete_card_style`, `set_tree_style`, and `list_card_styles` unchanged (except `update_card_style`'s `surface_style_conflict` check).
- **`WriteScope` (`src/scope.rs`):** Route all three Card-binding tools (`add_card_style`, `remove_card_style`, `set_card_surface`) through **one shared Card-style scope classifier** in all four places (`check` Literature branch, `check` `--beneath` branch, `check_literature`, and `check_allowed`), preserving every existing guard (`--scope literature` allows live non-Hub Literature Cards only; `--allow`/`--beneath` checks resolved `card_id` in `allowed`/`made_here`; restricted scopes refuse library edits and `set_tree_style`). Register all three HTTP POST routes in `gui::writes_on_post` (`src/gui.rs:197`).

---

### 6. Dump (`zt dp`) and Portable Export (`zt export`)

1. **Dump (`src/dump.rs`, `src/coord.rs:2888`, `src/card_style.rs:439`):**
   - **Keep `DUMP_VERSION = 3`!** `coordinates.json` v3 already defines `appearance.card_styles` as a JSON array of `{ card_id, workspace, style_id }` objects (`src/dump.rs:561`).
   - Fix `card_style::dump_export` to serialize directly from the multi-row `card_styles` map/rows ordered by `(card_id, style_id)`.
   - Decouple `tests/connection_portability.rs`'s dump reconstruction helper from `DUMP_VERSION` (parse v3 dump into generation-4 storage, and test a multi-styled Card round-tripping through dump reconstruction).
2. **Portable Export (`src/export.rs`, `src/gui/portable-rules.js`):**
   - Keep outer `cards.json` `version = 4`, and bump inner `appearance.version` (`src/export.rs:1094`) from `1` to `2`.
   - Emit `style_ids: [...]` on exported Cards/Coordinates and `appearance.card_styles: { "<card_address>": ["<style_id>", ...] }`. Keep `appearance.tree_styles` scalar and `appearance.styles` deduplicated to referenced definitions only.
   - In `portable-rules.js`: normalize **both** `appearance.version = 1` (legacy scalar `card_styles[addr]` / `row.style` / `row.style_id`) and `appearance.version = 2` (`style_ids` arrays; an explicit empty `[]` overrides stale scalar fields). Keep malformed-decoration warnings non-fatal, and ensure an invalid SVG on a tinted seal never leaks its colors onto the Card face. Mark the new POST routes as read-only refused in `portable-rules.js`.

---

### 7. GUI Rendering, Pure-Icon CSS, Layout Budgets, and Cache Invalidation

1. **Appearance Resolution & Precedence (`src/gui/app.js`):**
   - Resolve every Card's bindings into `{ homeSeal, cardSeals, surfaceStyle, treeStyle, homeKey, homeTreeId, hue, foreign, isRoot, missing }`:
     - **`surfaceStyle`:** the unique bound style with `svg == null` (if any).
     - **`cardSeals`:** all bound styles with `svg != null` (pure icons and tinted seals) in deterministic `style_id` order, **excluding** any seal whose `style_id === treeStyle?.style_id` (deduplicated visually against `homeSeal`, while kept in storage).
   - **Precedence:**
     - **Face tint (`--zt-fill`):** `surfaceStyle.fill` → (if `foreign` or `isRoot`) `treeStyle.fill` → automatic `--tree-tint` (for `foreign`) → `--stock` (respecting `0.70.1`). Attached seals never block a Card's `surfaceStyle`, `foreign` origin tint, or `isRoot` tint.
     - **Right edge bar (`--zt-edge`):** `surfaceStyle.edge` only.
     - **Top origin stripe:** `foreign` live mounts only (Home Tree ink).
     - **Missing mount:** overrides all decoration.
2. **Pure-Icon Seal Ink (`src/gui/app.js:732`, `src/gui/app.css:3365`):**
   - In `styleSeal(style)`: emit inline `--seal-ink` **only** when `edge ?? fill` is non-null (`--seal-body` remains `edge && fill ? fill : 'transparent'`).
   - In `app.css`: set `.zt-seal { --seal-ink: currentColor; ... }` (preserving colored Tree drawers, stacks, and connection chips) and `.zt-card-seal { --seal-ink: var(--ink); }` (so pure-icon Card seals stay crisp even on `--ink-soft` `.node.slip` cards).
3. **Unified Seal Group & Display Budgets Across Views:**
   - Replace the separate `homeSeal` inside `#coord-stamps` and `applyCardAppearance`'s `row.before(seal)` with **one `.zt-seals` container** (`Home` seal first, then `cardSeals` in `style_id` order), fixing the current Reader inversion where Card seal rendered before Home seal.
   - **Layout budgets (grounded in `layout.js:133` & `app.css:499, 2002`):**
     - **Reader (`.card-head`):** wraps freely; shows all seals with accessible names.
     - **Map `.node.focus` (`304×136`):** shows up to available top-row budget (wrapping or compact `+N` if unusually large).
     - **Map `.node.near` (`236×76`, 18 px `.top` above margin line) & Table `.tcard` (`236×150`, 18 px `.top`):** cap at **Home + 2 Card seals** + `+N` pill (tooltip/aria lists all seal names).
     - **Map `.node.slip` (`236×30`, single line):** cap at **Home + 1 Card seal** + `+N` pill so address and title stay readable.
     - **Model Board (`.mbn-node`):** render the seal group inside concrete `b.head` tiles (including `.shrunk` tiles) and re-apply after `settle()`.
     - **Finder (`showPreview.draw`), Pull-out, Study Desk:** pass resolved appearance to `applyCardAppearance` so previews match Reader/Map/Table.
     - **Connection adapter (`src/gui/connections.js:261`):** forward `style_ids` + `tree_style_id` + `styles` dictionary instead of scalar `style`/`styleId`.
4. **Cache Invalidation (`src/gui/app.js`):**
   - **`appearanceSignature`:** include `[styleSignature(s) for each canonical Card style]` + Tree signature + home/foreign/root/missing flags so editing any bound style's `name`, `fill`, `edge`, or `svg` repaints DOM nodes even when `style_ids` membership did not change.
   - **Incremental dictionary merges:** merge page/place `styles` dictionaries via `rememberStyle`, reserving `replaceStyles` strictly for full `GET /api/styles` / `overview` responses. Guard async `placeRow` & Finder previews against stale `archive_revision` and prevent `placeRow` from clobbering `.zt-seals`.
5. **Split Starter Catalogs (`src/gui/app.js:9498`):**
   - **`STARTER_SURFACES`** (`svg: null`): *Revisit* (`#f7d6dc` / `#8b1e2f`), *Compare* (`#dbeafe` / `#1e40af`), *Question* (`#fef3c7` / `#92400e`), *Core* (`#dcfce7` / `#166534`).
   - **`STARTER_ICONS`** (pure icons, `fill: null, edge: null`): *Egypt*, *Biography / Person*, *Primary Source*, *Law / Institution*, *Economy / Trade*, *Religion / Culture*, *Place / Geography*, *Method / Model* (plus geometric markers like Diamond, Star, Question).

---

## Part III. Astra Discussion & Refutation Summary

| Topic | Astra Round 1 Proposal | Final Decision After Debate |
|---|---|---|
| **Picker Concurrency & Save Flow** | Batch modal with `Apply`/`Cancel`, `expected_style_ids` CAS precondition, and mismatch conflict banner. | **Refuted & Pruned:** Replaced by immediate-toggle, stay-open Picker with serialized per-click writes (`add_card_style`, `remove_card_style`, `set_card_surface`), preserving concurrent seals without CAS boilerplate. |
| **Live Wire Compatibility** | Keep dual scalar `style`/`style_id` (returning `null` on `>= 2` styles) + keep `set_card_style` (returning `multiple_card_styles`) alongside 3 new tools. | **Refuted & Simplified:** Dropped misleading `null`-on-multi scalar fallback and redundant `set_card_style` / `set_card_styles` across live ZT; standardized on `style_ids` + `styles` and 3 write primitives, keeping legacy scalar fallback strictly at `portable-rules.js`. |
| **Surface Exclusivity & Global Edits** | At most 1 `svg IS NULL` surface style per Card, enforced on `card_style_assignments` + `BEFORE UPDATE OF svg` trigger returning `surface_style_conflict`. | **Adopted:** Cleanly models single card face/edge capacity while keeping `update_card_style` atomic and safe. |
| **Pure-Icon Ink & Starters** | Initially suggested global `var(--ink)` fallback in `styleSeal` and identified the `STARTER_STYLES` `svg` bug. | **Refined:** Scoped `var(--ink)` fallback to `.zt-card-seal` while keeping `currentColor` on `.zt-seal` (preserving Tree drawers/chips), and split `STARTER_SURFACES` vs `STARTER_ICONS`. |
| **Dump & Portable Versions** | Confirmed `DUMP_VERSION = 3` needs no bump; `cards.json` keeps `version = 4` with `appearance.version = 2`. | **Adopted:** Matches `src/dump.rs:561` and `src/export.rs:1094` without unnecessary dump format churn. |

---

## Part IV. Implementation Acceptance Gates (To Verify Once Built)

1. **Multi-Style & Pure-Icon Lifecycle:** Bind *Egypt* (tinted seal) + *Biography* (pure outline seal) + *Revisit* (surface) to one Card; verify moves, refiles (including refiling into an *Egypt*-styled Tree suppressing only the duplicate seal while keeping all 3 bindings), repeated mounts in `~n`, `--keep-root`, whole-Tree delete, `zt del --all`, and Card retirement cleanup.
2. **Surface Exclusivity & Global Edit Guard:** Verify `add_card_style` rejects a second surface style with `surface_style_conflict` (`409` / MCP error), `set_card_surface` swaps surfaces or clears to `null` atomically without disturbing seals, and `update_card_style` stripping `svg` from a co-assigned seal fails atomically with conflict details while succeeding once the conflict is cleared.
3. **Migration & Fencing (`3 → 4` and `2 → 4`):** Test fresh generation-4 init, generation `2 → 4` and `3 → 4` upgrades (with `VACUUM INTO` backups, `card_style_retire_cleanup` drop/recreate, and populated multi-row verification), epoch-2 & epoch-3 writer rejections, unknown generation `5` rejection, wrong-PK detection on generation `4`, and read-only reads on un-upgraded generation `3`.
4. **Access, Locks & `WriteScope`:** Verify all 3 write tools enforce `Access::AgentOnly`, `WriteScope` (`literature`, `--allow`, `--beneath` anchor denial), and Tree Lock independence.
5. **GUI Views, Layout Budgets, & Refresh:** Rendered browser/Node tests for `[Home seal] [Card seals...]` order, pure-icon `var(--ink)` vs Tree `currentColor`, `.slip` / `.near` / `.tcard` `+N` overflow with 6+ seals, Reader wrapping, Finder preview appearance, Model Board `b.head` tiles, and definition-only live DOM refresh via `appearanceSignature`.
6. **Dump & Portable Parity:** Round-trip a multi-styled Card through `coordinates.json` v3 dump reconstruction; verify `cards.json` v4 (`appearance.version = 2`) and backward compatibility of `portable-rules.js` against both v1 scalar and v2 array exports (including empty `[]` override and rejected-SVG non-leakage).
