# Free Card Styles: Proposal and Technical Design

Owner: Xingtong Chen  
Status: Implemented in zt 0.73.0 (2026-12-10). Design finalized after 2 rounds of review and refutation with Astra `gpt-6.2-astra` at commit `71252fac41e1975a754a34fd734f14adc712fc67`.  
Scope: `src/archive.rs`, `src/coord.rs`, `src/connection.rs`, `src/ops.rs`, `src/read.rs`, `src/scope.rs`, `src/mcp.rs`, `src/gui.rs`, `src/dump.rs`, `src/export.rs`, `src/session.rs`, `src/gui/app.js`, `src/gui/app.css`, `src/gui/connections.js`, `src/gui/portable-rules.js`, `tests/`

---

## Executive Summary

This document proposes and specifies **Free Card Styles** (`card_styles`): a user- and agent-definable visual annotation layer for ZT Cards and Trees stored in SQLite tables.

1. **Freely definable & globally editable:** Users can create named styles combining any subset of **card fill tint** (`fill`), **edge accent color** (`edge`), and a **small monochrome SVG icon** (`svg`). Editing a style definition updates every Card and Tree bound to it across the Workspace immediately.
2. **Unified with Connection-tree origin coloring:** Currently, `src/gui/connections.js` assigns ephemeral per-page-load FNV-1a hues (`treeHue`) to foreign cards mounted inside Connection trees (`~n`). This proposal unifies automatic tree-origin coloring (made deterministic by hashing permanent `tree_id` UUIDs) with optional user-customized **Tree styles** (`tree_style_assignments`), while strictly preserving ZT's `0.70.1` rule (`docs/connection-trees-free-proposal.md` §7): a regular Card inside its own Home tree stays on plain paper unless styled individually.
3. **Strictly orthogonal to `term`, `side`, and `card_type`:** Card styles live on a pure presentation layer. They never alter `cards.card_type` (`idea`, `event`, `finding`, `model`, `hub`, `term`, `cited`), Coordinate `edge` (`root`, `direct`, `side`), `model_facet`, `term_name`, `hub_level`, `literature_type`, Links, `zt-check` diagnostics, or Tree Lock seals/pins. Visually, each signal occupies a non-colliding channel.
4. **Refined through Astra debate:** Four Astra Round 1 overdesigns were explicitly refuted and pruned—(a) bespoke `[["M",12,2]]` command-array AST replaced by readable sanitized SVG subset text, (b) mandatory CAS digests on ordinary style writes replaced by `set_literature_type_scoped`-style idempotent `Immediate` transactions, (c) runtime WCAG contrast mutator replaced by ZT's existing `color-mix()` stock mixing + light/dark editor previews, and (d) portable style-ID remapping replaced by direct map keys—and Astra's initial Tree-fill inheritance was corrected to respect `0.70.1`.

---

## Part I. Product Proposal

### 1. What the User Can Do

- **Create and edit named styles:** In a Workspace's style library, define any number of reusable named styles (e.g. *Core Claim*, *Revisit*, *Counterexample*, *Open Question*). Every visual property—`fill`, `edge`, and `svg`—is optional, as long as at least one is set.
- **Apply or clear in one action:** From any Card in the Map, Table, or Reader, open the **Style** menu to search and pick a style, or choose **Use default** to clear it. Modifying a named style once updates all Cards and Trees referencing it in that Workspace.
- **Customize Tree appearance:** From any Tree menu (cabinet drawer, desk stack, or root Card's **Tree appearance** action—kept explicitly separate from **Card style** on the root Card), pick a named style for that Tree or reset to **Automatic palette**.
- **Starter style suggestions (created on demand):** The UI can offer a small built-in set of one-click templates (e.g. **Revisit** with a diamond SVG, **Compare** with parallel bars, **Question** with a question mark, **Core** with a star/bullseye). These are ordinary user-editable definitions created in `card_styles` only when chosen, with zero special status in `zt-check` or workflows.

### 2. The Deciding Example

Suppose Literature Tree `Smith2024` has a teal Tree style (`edge` = teal, `fill` = teal, `svg` = book icon). One of its Cards, `Smith2024/3`, has a Card style **Revisit** (`fill` = rose, `edge` = dark red, `svg` = diamond). Now mount `Smith2024/3` twice inside Connection Tree `~7`.

| Visual Feature | Result on Both Mounts in `~7` | Result Inside `Smith2024`'s Own Map |
|---|---|---|
| **Card face (`fill`)** | Rose tint (`fill` of **Revisit**) | Rose tint (`fill` of **Revisit**) |
| **Top origin stripe** | Teal (`Smith2024` Tree style) — stays visible even when Card style sets all 3 fields | None (not a foreign mount) |
| **Right edge accent (`edge`)** | Full-height dark-red interior bar on the right | Full-height dark-red interior bar on the right |
| **Card SVG (`svg`)** | Rose **Revisit** diamond beside the title | Rose **Revisit** diamond beside the title |
| **Home address stamp** | `Smith2024/3` in teal with book icon | `Smith2024/3` in teal with book icon |
| **Coordinate properties** | Each mount keeps its own `~7` path, `direct`/`side` edge, gloss, and tree connections | Keeps its `Smith2024/3` Filing Coordinate & `direct`/`side` edge |

- Clear **Revisit** on `Smith2024/3`: both mounts in `~7` automatically fall back to `Smith2024`'s teal origin tint (and keep the teal top stripe and book stamp), while inside `Smith2024` the Card returns to plain `--stock` paper.
- Edit **Revisit** from rose to amber: both mounts in `~7`, `Smith2024/3` in its Home map, the Table, and the Reader update together immediately.
- Change `Smith2024`'s Tree style from teal to indigo: the top origin stripe and `Smith2024` stamps update to indigo everywhere, even while **Revisit** stays applied to `Smith2024/3`.
- Other unstyled regular Cards inside `Smith2024` remain on plain `--stock` in `Smith2024`'s own Map (per `0.70.1`), while their foreign mounts in `~7` automatically receive `Smith2024`'s indigo origin color.

### 3. Key Product Decisions

| Decision | Choice & Rationale |
|---|---|
| **Cardinality** | **One optional named style per Card, one optional named style per Tree, zero styles per Coordinate.** Keeps mental model simple and avoids stacking-precedence rules. A Card carries its semantic style across every mount; a Tree carries its origin appearance. |
| **Tree style scope (`0.70.1` rule)** | **Tree style = origin appearance, NOT home-map member fill.** Applies to: (1) foreign mounts of that Tree's Cards in Connection/Topic trees, (2) the Tree's root Card (when the root has no Card style), (3) cabinet drawer / desk stack, and (4) origin/home stamps everywhere. Regular Cards inside their own Home tree stay on plain stock unless given an explicit Card style—preventing 6,766-card Literature trees from turning into a solid color wall. |
| **Workspace ownership** | **Each Workspace (`human`, `agent`) owns its `card_styles` library.** Agents cannot modify styles bound to human Cards; human Cards mounted in an agent tree retain their human appearance. |
| **Tree Locks** | **Styling is allowed on Locked trees** (subject to Workspace Access and WriteScope), following ZT's `literature_types` precedent (`src/literature.rs:46`). Locks protect authored prose and structure; visual styling alters neither `text` nor lock fingerprints. |
| **`zt del --all`** | **Clears all Card and Tree style bindings, retains `card_styles` library.** Deleting all Cards/Trees clears assignments, while keeping the user's curated style palette ready for reuse. |

---

## Part II. Technical Design

### 4. Database Schema & Identity Lifecycle (`zt.sqlite3`)

Three tables are added to the SQLite schema alongside a composite unique index on `card_identity`:

```sql
CREATE TABLE card_styles (
    style_id   TEXT NOT NULL PRIMARY KEY,
    workspace  TEXT NOT NULL CHECK (workspace IN ('human', 'agent')),
    name       TEXT NOT NULL COLLATE NOCASE
               CHECK (length(name) BETWEEN 1 AND 64),
    fill       TEXT CHECK (fill IS NULL OR (
                   length(fill) = 7 AND substr(fill, 1, 1) = '#'
                   AND substr(fill, 2) NOT GLOB '*[^0-9a-f]*')),
    edge       TEXT CHECK (edge IS NULL OR (
                   length(edge) = 7 AND substr(edge, 1, 1) = '#'
                   AND substr(edge, 2) NOT GLOB '*[^0-9a-f]*')),
    svg        TEXT CHECK (svg IS NULL OR (
                   length(CAST(svg AS BLOB)) BETWEEN 1 AND 4096)),
    CHECK (fill IS NOT NULL OR edge IS NOT NULL OR svg IS NOT NULL),
    UNIQUE (workspace, name),
    UNIQUE (style_id, workspace)
);

CREATE UNIQUE INDEX card_identity_style_owner
    ON card_identity(card_id, owner_workspace);

CREATE TABLE card_style_assignments (
    card_id    TEXT NOT NULL PRIMARY KEY,
    workspace  TEXT NOT NULL,
    style_id   TEXT NOT NULL,
    FOREIGN KEY (card_id, workspace)
        REFERENCES card_identity(card_id, owner_workspace),
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);

CREATE TABLE tree_style_assignments (
    tree_id    TEXT NOT NULL PRIMARY KEY,
    workspace  TEXT NOT NULL,
    style_id   TEXT NOT NULL,
    FOREIGN KEY (tree_id, workspace)
        REFERENCES trees(tree_id, workspace) ON DELETE CASCADE,
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);

CREATE INDEX card_style_users ON card_style_assignments(style_id, workspace);
CREATE INDEX tree_style_users ON tree_style_assignments(style_id, workspace);
```

#### Why `card_id` and `tree_id` (and not `row_id`, `coord_id`, or `cards` columns)
- **`row_id`** can be reused by SQLite after deletion; **`coord_id`** only identifies one occurrence. `card_id` (`card_identity`) is immutable across moves, refiles, citation-key renames, and multiple mounts. Callers may select a Card via a Coordinate (`coord_id` / station), which the backend resolves to its live `card_id` before writing.
- Storing styles in side tables rather than altering `cards` leaves the `cards` schema and `tree_lock` protection triggers (`src/tree_lock.rs`) completely untouched.
- Composite FKs `(card_id, workspace)` and `(style_id, workspace)` enforce at the database level that a Card or Tree can only bind a style from its own Workspace (`trees` already has `UNIQUE(tree_id, workspace)` at `src/coord.rs:270`).

#### Retirement & Cleanup Triggers
Because `card_identity` rows are **retired, never deleted** (`src/coord.rs:402`), an FK alone does not clear `card_style_assignments` when a Card is deleted. Add two triggers on `card_identity`:
1. **`BEFORE INSERT` / `BEFORE UPDATE` on `card_style_assignments`**: reject (`RAISE(ABORT, ...)`) if the target `card_identity.status != 'live'`.
2. **`AFTER UPDATE OF status ON card_identity WHEN OLD.status = 'live' AND NEW.status = 'retired'`**: `DELETE FROM card_style_assignments WHERE card_id = NEW.card_id;` in the same statement transaction.

#### Lifecycle Matrix

| Operation | Behavior |
|---|---|
| `move_card`, compaction, citation-key rename | `card_id` and `tree_id` never change; Card and Tree styles follow automatically. |
| `refile_card`, promotion, reanchoring | Card keeps its `card_style_assignments` row; foreign-mount origin color updates to the new Filing Coordinate's `home_tree_id`. |
| Remove/move/rebind Secondary Coordinate | Unchanged Card binding; a rebound station displays the replacement `card_id`'s style. |
| `delete_card` | `identity_before_delete` retires `card_identity` → cleanup trigger deletes `card_style_assignments`. Surviving missing mounts show missing dashed frame; reusing the old address/row_id never resurrects old styles. |
| `zt del --at <root> --keep-root` | Root Card binding and `tree_style_assignments` remain; only retired Cards lose bindings. Repeated no-op keeps revision unchanged. |
| Whole-Tree delete (`delete_tree_hosts`) | `ON DELETE CASCADE` on `trees` removes `tree_style_assignments`. Surviving foreign/reanchored Cards keep their Card bindings. |
| `zt del --all` | `delete_all_hosts` deletes `trees` (cascading `tree_style_assignments`); `DELETE FROM cards` retires all `card_identity` rows (trigger-clearing `card_style_assignments`). `card_styles` definitions survive. |

#### Normalization Rules
- **Name:** Outer whitespace trimmed, control characters (NUL, `\r`, `\n`) rejected, 1–64 Unicode scalar values (UI inputs normalize via NFC; no Unicode UCD crate dependency added server-side). SQLite `COLLATE NOCASE` prevents ASCII case-variant collisions within one Workspace.
- **Colors (`fill`, `edge`):** Accepted as `#RRGGBB` (case-insensitive) at the API, normalized and stored as lowercase `#rrggbb`.
- **Update semantics:** Full replacement of `name`, `fill`, `edge`, `svg` (`null` clears an optional field, subject to `fill IS NOT NULL OR edge IS NOT NULL OR svg IS NOT NULL`). `style_id` and `workspace` are immutable after creation.

---

### 5. Migration, Writer Fencing (`SCHEMA_VERSION = 3`, `WRITER_EPOCH = 3`), and Locks

#### Why Bump Coordinate Generation & Writer Epoch to `3`
`src/coord.rs:449` (`writer_fence_sql`) enumerates *all non-SQLite tables* and installs `BEFORE INSERT/UPDATE/DELETE` triggers checking `zt_writer_epoch() IS NOT {WRITER_EPOCH}`. Keeping generation `2` would allow an older epoch-2 binary to overwrite or fence the new style tables incompatibly.

#### Exact Startup Handoff Sequence
In `src/archive.rs` + `src/coord.rs`:
1. `coord::check_generation` explicitly recognizes `None` (pre-coordinate), `"2"` (upgrade source), and `"3"` (current), rejecting `"1"` or unknown `>= "4"` before modifying anything.
2. `tree_lock` pre-migration checks, `cards_previous` restoration, and `startup_guard` run first as today (Tree Lock generation remains `2`; `cards` table and Lock triggers are untouched).
3. On a generation-`2` archive, take and `VACUUM INTO` + `PRAGMA quick_check` a consistent backup under the startup edit lock (same pattern as `coord::backup_archive` at `src/coord.rs:541`).
4. Because generation-`2` tables already enforce `zt_writer_epoch() = 2` on writes before handoff, run the upgrade in one `BEGIN IMMEDIATE` transaction using a migration-private connection whose `zt_writer_epoch()` initially returns `2` (for dropping/updating if needed, or after dropping `writer_epoch_*` triggers):
   - Create `card_styles`, `card_style_assignments`, `tree_style_assignments`, the `card_identity_style_owner` index, and retirement triggers.
   - Install `writer_epoch_*` triggers with `WRITER_EPOCH = 3` across all tables (including the three new tables).
   - Switch the migration connection's `zt_writer_epoch()` to `3`, update `metadata` (`coordinates_schema_version = '3'`), run `PRAGMA foreign_key_check` across all coordinate + style tables, and commit.
5. Normal writers always register `WRITER_EPOCH = 3` only (no writer downgrade option).
6. On generation-`3` startup, verify all three style tables exist (missing style tables on a generation-`3` archive = storage integrity error, not silent empty palette) before reinstalling fences.
7. Update existing hard-coded `"2"` / `"3"` test fixtures in `tests/multi_coord_storage.rs:39`, `tests/multi_coord_acceptance.rs:685`, `tests/support/writer.rs:28`, `tests/connection_portability.rs:73`, and `src/coord.rs:893` (move unsupported-future-generation test fixture to `"4"` and keep an explicit epoch-2 writer rejection test).

#### Locks & WriteScope Authority
- **Locks:** Style operations do **not** check Tree Locks or pin targets, do not alter `lock_members.authored_fp` or `lock_coordinate_seals`, and do not trigger pin drift. They expose separate UI flags `can_style_card` and `can_style_tree` (distinct from `can_edit_card` and `can_edit_coordinate`; missing stations always have `can_style_card = false`).
- **Access (`human` vs `agent`):**
  - Owner GUI: may manage styles in both Workspaces; each Card/Tree may bind only a style in its own Workspace.
  - Agent MCP (`Access::AgentOnly`): may read both Workspaces' styles, and create/update/delete/assign only within `agent` Workspace. An agent-hosted Connection tree mounting a human Card cannot style that human Card or its human Home Tree.
- **WriteScope (`src/scope.rs`):** Explicitly register all style tools in `WriteScope::check_literature` and `WriteScope::check_allowed` (important: `check_allowed` at `src/scope.rs:447` must NOT fall through on unrecognized tool names!):
  - **Literature scope:** `set_card_style` allowed only when the resolved live Card's Home tree is a Literature tree and the Card is not a Hub; `create_card_style`, `update_card_style`, `delete_card_style`, `set_tree_style` refused (library/tree-wide side effects).
  - **`--allow` / `--beneath` scope:** `set_card_style` allowed only if the resolved `card_id` is in `allowed` or `made_here` (`--beneath` anchor confers no style right on the anchor itself); library/tree-wide mutations refused.
  - **GUI:** Register all write endpoints in `gui.rs::writes_on_post` (`src/gui.rs:197`).

---

### 6. Origin Resolution & Connection-Tree Integration

#### Authoritative Home Resolution (Fixing String-Prefix Inference)
Currently, `src/gui/connections.js:305` (`treeOf(home_address)`) and `src/gui/portable-rules.js:457` (`role(s.address)`) infer a mounted Card's Home tree from its address string. For a Connection-native Card `~7#4` refiled into `~8` (or promoted into Topic `3`), the address prefix no longer matches its live Home.
- **Fix:** Always resolve live Home from `card_identity.filing_coord_id → coordinates.tree_id → trees`, emitting `home_tree_id` (UUID), `home_tree_key` (`public_key`), and `home_role` on every live station (`src/connection.rs`), live archive Card, and topic coordinate summary, and emitting `home_tree_key` + `home_role` (without leaking raw archive UUIDs) on portable v4 Card/Coordinate records. Keep legacy address inference *only* when reading pre-existing v2/v3/v4 portable files that lack `home_tree_key`.
- **Foreignness predicate:** A Coordinate is a **foreign mount** iff `status == 'live' && home_tree_id != host_tree_id` (using `home_tree_key != host_tree_key` in portable exports). Same-tree repeats (`is_filing == false` with `home_tree_id == host_tree_id`) are **not** foreign mounts.

#### Deterministic Automatic Palette
- Replace the page-order-dependent `given` collision-probing map in `src/gui/connections.js:260` with a pure deterministic formula shared identically between Rust and JS:
  - Connection trees (`role == 'connection'`): `OWN_HUE = 36` (matching `--lit` / D6).
  - Topic & Literature trees: `PALETTE[FNV1a_32(canonical_lowercase_tree_uuid) % 9]`, keeping the exact 9 existing hues `[112, 140, 164, 190, 214, 280, 300, 328, 354]` (which exclude gold pointer `~85`, blue link `~255`, and red/orange near `36`).
- Result: Zero database rows needed for automatic colors; every Tree keeps a stable hue across renames, restarts, navigation order, and portable exports (export records the computed hue alongside `home_tree_key`). Hash collisions on >9 trees are resolved by the source tree key on every stamp or by customizing the Tree's style.

#### Visual Precedence & Non-Colliding CSS Channels

| Visual Channel | Resolution Order | Rendering Mechanism & CSS Contract |
|---|---|---|
| **Face tint (`--zt-fill`)** | 1. Explicit **Card `fill`**<br>2. If **foreign mount** (in Connection or Topic tree): Explicit **Home Tree `fill`**, else automatic Home tint (`--tree-h`)<br>3. If **Tree root**: Explicit **Tree `fill`**, else existing role root tint (`--topic-soft` / `--lit-soft`)<br>4. Otherwise: existing surface `--stock` (including `0.70.1` plain stock for cards at Home) | Mixed once via `color-mix(in oklab, var(--zt-fill) var(--tree-stock), var(--stock))` (`11%` light / `14%` dark, matching `src/gui/app.css:3143`), applied strictly to `background-color` so ruled `background-image` lines stay intact. Slips mix onto their slip stock/desk base. |
| **Top origin stripe** | Only on **live foreign mounts**: Explicit **Home Tree `edge`** → explicit **Home Tree `fill`** → automatic Home `--tree-ink` | 3 px top accent bar (`border-top` on `.node.station` foreign mounts, or interior top stripe on Hub/Reader headers so Hub's `::before` guide tab stays unoccluded). Never shown on regular cards at Home, native Connection cards, or roots. |
| **Right Card edge (`--zt-edge`)** | Explicit **Card `edge`** only | Full-height **3 px interior right bar** (an `aria-hidden`, `pointer-events:none` child inside `.node`, `.tcard`, `.card-head`, and concrete `.mbn-node`), inset neatly from corners so it never collides with `.node.focus` outer pointer border/glow/`::after` pill (`bottom:-9px; right:10px`), `.node.folded` outer stack shadows, `.tcard .put-back` (`top:-9px; right:-9px`, higher `z-index`), left `.role-path` / `.model-part` / `.slip.in/.out` marks, or top origin/Hub borders. |
| **Card SVG (`svg`)** | Explicit **Card `svg`** only | Fixed-size monochrome icon (`14px` in `near`/`focus`/Table/Reader, `10px` in `slip`) placed beside the title with reserved flex slot so titles ellipsize cleanly. Accessible `aria-label` / `title` names the style (even for color-only styles). |
| **Home / Coordinate Stamp** | Home Tree explicit (`fill`, `edge`, `svg`) or automatic `--tree-h` | Shows the Home Tree's own colors and optional Tree `svg` on the stamp, so even when a Card overrides face tint, its origin remains legible at a glance. Stamps for other Coordinates use those Coordinates' host Tree appearance. |
| **Missing mount** | Always overrides all decorative channels | Keeps dashed `--broken` border, struck title, `missing` badge, gloss, and pointer focus (`src/gui/app.css:3172`). |

**Station `typeStamp` alignment:** In `src/connection.rs:3945`, `src/gui/connections.js:316`, and `src/gui/app.js:3880`, carry `facet`, `emphasis`, `level`, and `form` on live stations so `stationContent` renders the exact same `typeStamp` and Model/Hub classes as `content()`.

---

### 7. Orthogonality to `term`, `side`, and `card_type`

| Category | Why Uninterrupted & How Enforced |
|---|---|
| **`term` Cards (`card_type = 'term'`)** | Term role (`Term list`, `Term head`, `Term part` from `src/term.rs:179`), `.type-stamp.term` (`--term` ink), dotted Term-use link underlines (`src/gui/app.css:825`), broken-Term underlines, `get_terms`, and `zt-check` R6 rules do not read `card_styles`. Styling a Term Card changes only its optional tint, right bar, and badge; its stamp and Term semantics stay intact. |
| **`side` Cards (`edge = 'side'`)** | Folgezettel coordinates, `|a` slot ordering, outline indentation (`src/gui/layout.js:32`), and dashed `.e-side` map connectors (`src/gui/app.css:468`) read `coordinates.edge`, never styles. A styled Term head shown via both a `direct` and a `side` Coordinate shares one `card_id` style while keeping distinct `direct` vs `side` geometry. |
| **`model`, `hub`, `event`, `finding`, `cited`** | Type stamps (`.type-stamp`), Hub guide tabs (`.guide-tab` / `::before`), Model board divider tabs (`.model-tabs`) and `mbn-node` layout, and `zt-check` layers (`I/E/F/L`) remain completely independent. On Model Board, only concrete Card tiles (`.mbn-node` keyed by `b.head` where representing a head) show Card styles; computed chapters, groups, and relation arcs remain unstyled. |

---

### 8. Safe Small SVG Subset & Sanitization

Instead of an arbitrary XML blob (`innerHTML` XSS risk) or a restrictive custom JSON command-array AST, `card_styles.svg` stores **canonical sanitized SVG markup** validated strictly in Rust (zero new crate dependencies):

1. **Input bounds:** Max `16 KiB` UTF-8 input; canonical output max `4 KiB`.
2. **Grammar & Allowlist (fail-closed):**
   - Reject `<!DOCTYPE`, `<!ENTITY`, `<?`, `<script>`, `<style>`, `<foreignObject>`, `<use>`, `<image>`, `<text>`, `<animate*>`, `id`, `class`, `style=`, `on*`, `href`/`xlink:href`, `url(...)`, or non-SVG namespaces.
   - Root must be `<svg>` (with optional standard `xmlns="http://www.w3.org/2000/svg"`, finite positive `viewBox` width/height—allowing finite negative `viewBox` min-x/min-y—and optional static `width`/`height` stripped during canonicalization).
   - Children: `1..=16` primitive geometric elements (`path`, `circle`, `rect`, `line`, `polyline`, `polygon`).
   - Attributes: finite bounded numeric coordinates/radii/lengths (`cx, cy, r, x, y, width, height, rx, ry, x1, y1, x2, y2, stroke-width, opacity`), `fill-rule` (`nonzero`|`evenodd`), `stroke-linecap` (`butt`|`round`|`square`), `stroke-linejoin` (`miter`|`round`|`bevel`), `points` (validated finite number pairs, `>= 2` pairs), and `d` validated by a real path-data grammar parser (finite numeric operands, exact command arity for `M/L/H/V/C/S/Q/T/A/Z` and lowercase forms, valid `0/1` arc flags, bounded command count `<= 256`).
   - Monochrome paint normalization: `fill` and `stroke` normalize strictly to `none` or `currentColor` (single-color literal fills/strokes on imported icons map to `currentColor`), so icons inherit `--ink` / theme contrast automatically.
3. **Canonical emission & Safe DOM rendering:** Rust re-emits `<svg viewBox="..."><path .../>...</svg>` from parsed values. Both live GUI (`app.js`) and portable reader (`portable-rules.js`) re-validate the canonical geometry and build DOM nodes strictly via `document.createElementNS('http://www.w3.org/2000/svg', tag)`—**never `innerHTML`**. In a tampered portable `cards.json`, an invalid style decoration is ignored with a diagnostic while the Card remains readable.

---

### 9. Operations, APIs, Caching, Dump, and Portable Export

#### Shared Core Operations (`src/card_style.rs` + `src/ops.rs`)
Six operations (`list_card_styles` runs in a read-only transaction without taking the write `_lock`; the five mutating operations take `_lock` + `BEGIN IMMEDIATE` with `changed` check and single `link_index::bump_revision` on mutation):
1. `list_card_styles(workspace?: "human" | "agent" | "all")` — returns definitions + usage counts (`card_count`, `tree_count`).
2. `create_card_style(workspace, name, fill?, edge?, svg?)` — returns created style + revision.
3. `update_card_style(style_id, name, fill, edge, svg)` — full replacement (`null` clears optional field); returns updated style + `changed` + revision.
4. `delete_card_style(style_id)` — deletes definition (`ON DELETE CASCADE` clears Card/Tree bindings), counts actual `affected_cards` and `affected_trees` before delete, bumps revision once if deleted or if bindings existed.
5. `set_card_style(target, style_id: Option<String>)` — resolves `target` (address, Handle, `place:<coord_id>`, or `card_id`) to live `card_id`, verifies Workspace & `WriteScope`, writes/deletes `card_style_assignments`.
6. `set_tree_style(tree, style_id: Option<String>)` — resolves `tree` (`public_key`, Handle, or `tree_id`) to `trees`, verifies Workspace & `WriteScope`, writes/deletes `tree_style_assignments`.

#### GUI Routes, MCP Tools, and Snapshot Caching
- **GUI HTTP routes (`src/gui.rs`):**
  - `GET /api/styles` (or included summary dictionary in `/api/overview` + on-demand full list)
  - `POST /api/styles/create`, `POST /api/styles/update`, `POST /api/styles/delete`, `POST /api/card/style`, `POST /api/tree/style` — all registered in `writes_on_post` and routed through `answer_write`.
- **Snapshot & Read Integration:**
  - Read `card_styles`, `card_style_assignments`, and `tree_style_assignments` in bounded bulk queries inside the same read transaction as `Snapshot` (`src/ops.rs` / `src/gui.rs`).
  - Include compact style dictionary / style digests in `/api/overview`, `/api/tree`, `/api/card`, `/api/connection` (`get_tree`), and MCP read projections (`src/read.rs`) so repeated mounts never duplicate SVG payloads or trigger N+1 SQL queries.
  - **DOM & State Cache Invalidation (`src/gui/app.js`):** Add an **appearance signature** (effective Card fill/edge/svg digest + effective Home Tree fill/edge/svg/hue + `home_tree_id`) to `dataset.sig` in `content()`, `stationContent()`, and Table `content()`, clearing stale CSS vars (`--zt-fill`, `--zt-edge`, `--tree-h`), classes, and badge nodes when cleared or reused.
- **MCP (`src/mcp.rs`):** Expose `list_card_styles`, `create_card_style`, `update_card_style`, `delete_card_style`, `set_card_style`, `set_tree_style` with `Access::AgentOnly` and explicit `WriteScope` enforcement.
- **Terminal Session (`src/session.rs`):** Display `[style: <name>]` quietly on the Card detail header when styled (no complex terminal SVG rendering).

#### Dump (`zt dp`) and Portable Export (`zt export`)
- **`zt dp` (`src/coord.rs:2858`, `src/dump.rs:598`):** Bump `coordinates.json` version from `2` to `3`, adding a required `appearance` object: `{ "styles": [...], "card_styles": [...], "tree_styles": [...] }` (sorted by stable IDs, including unused `card_styles`). Legacy v2 dumps deserialize as an empty style library; v3 dumps missing `appearance` fail validation.
- **`zt export` (`src/export.rs`):** Keep the two-file package (`index.html` + `cards.json`) and existing v2/v4 formats intact. On v4 exports, add an optional `appearance` block containing only referenced entries:
  - `styles`: map `{ "<style_id>": { name, fill, edge, svg } }`
  - `card_styles`: map `{ "<exported_card_address>": "<style_id>" }`
  - `tree_styles`: map `{ "<tree_public_key>": "<style_id>" }`
  - `tree_hues`: map `{ "<tree_public_key>": <hue_u16> }`
  - Add `home_tree_key` and `home_role` to live exported Cards/Coordinates (`export::card_value`, `export::collect_coordinates`). Keep `portable-rules.js` read-only (refuse any style mutation) and validate `appearance` defensively.

---

### 10. Addendum (zt 0.74.0): Tree icons are seals

The owner reviewed six seal designs. A Tree style with an `svg` now draws a **seal**: its own small box at the head of each Card's top row, in the Home tree's colours, tilted against the coordinate stamp beside it. The `edge` colour draws the rim and the icon. When the style also has a `fill`, the fill colour fills the box. A one-colour style draws an outline seal. The three chosen designs (A outline, C faience tile, E gold on lapis) are therefore one rule with different colours, and no schema field was added. The icon no longer sits inside the coordinate stamp. Text ink on the stock takes whichever of the style's two colours contrasts better with the paper, per theme (`light-dark()`), so a gold edge never writes a coordinate in gold on cream.

In zt 0.74.1 a **Card** style with an `svg` draws the same seal, on that one Card, just before its coordinates, and leaves the face plain. The first use marks the 353 Cards on Egypt in eight history books that are not wholly about Egypt with the style the Egypt books carry as their Tree style. A Card style without an `svg` still tints the face and draws the right edge bar.

---

## Part III. Astra Discussion & Refutation Summary

1. **Refuted Overdesign #1 (Custom `badge_json` Path AST):** Replaced Astra's bespoke `[["M",12,2]]` JSON command-array dialect (which dropped `<circle>`, `<rect>`, `<line>`, `<polygon>`, `<polyline>`, and `A/S/T`) with canonical sanitized SVG subset text validated by a zero-dependency Rust parser and rendered via `createElementNS`.
2. **Refuted Overdesign #2 (Mandatory CAS Digests on Style Edits):** Replaced Astra's `expected_previous_style_id`, `expected_digest`, and `expected_archive_revision` protocol with `set_literature_type_scoped`-style idempotent `Immediate` transactions (plus a simple GUI confirmation dialog when deleting an in-use style).
3. **Refuted Overdesign #3 (Runtime WCAG Compositing Solver):** Replaced JS luminance math and synthesized keylines with ZT's existing `color-mix(in oklab, ...)` stock mixing and live light/dark editor previews.
4. **Refuted Overdesign #4 (Portable Style-ID Remapping):** Removed unnecessary `st1`/`st2` remapping in `cards.json`, keying `styles` by `style_id` directly while keeping existing `s1` station IDs.
5. **Corrected Logical Inconsistency (`0.70.1` Tree Fill):** Rejected Astra's Round 1 proposal to make `tree_style_assignments` tint every Card inside its own Home tree (which contradicted `0.70.1` and would wash out 6,766-card Literature trees). Restricted Tree style to origin/root/drawer/stamp/foreign-mount appearance.
6. **Refined Edge Placement:** Upgraded Astra's small vertically-centered right tick to a full-height 3 px interior right bar across Map, Table, Reader header, and concrete Model Board tiles.

---

## Part IV. Implementation Acceptance Gates (To Verify Once Built)

1. **Identity & Lifecycle:** Style a Card mounted twice in `~7`, move it, refile it (`~7#4` → `~8`), rename its Tree, delete it, and reuse its old address/`row_id`. Verify both mounts track the live Card, foreign origin updates on refile, and retirement cleans bindings without resurrection. Exercise `--keep-root`, whole-Tree delete, and `zt del --all` (bindings gone, library kept).
2. **Migration & Fencing:** Test fresh generation-3 init, generation-2 → 3 upgrade (with `VACUUM INTO` backup and `cards_previous` fixture), epoch-2 writer rejection, unknown generation `4` rejection, and storage fault when a generation-3 archive lacks style tables.
3. **Locks, Workspaces & Scope:** Verify styling works on Locked/pinned targets without changing lock fingerprints or pin drift; verify agent MCP cannot style human Cards/Trees, Literature scope refuses library/Tree mutations and Hub cards, and `--allow`/`--beneath` checks resolved `card_id`s.
4. **Orthogonality (`term`, `side`, `card_type`):** Style a Term head rendered via both a `direct` and a `side` Coordinate; verify identical `zt-check`, Term reports, Link/Reverse-link sets, `.type-stamp.term`, `.e-side` connectors, and `direct`/`side` layout before and after styling.
5. **Visual Coexistence & Refresh:** Browser tests across Map (`near`/`focus`/`slip`/folded/native/foreign-mount/missing/portal), Table (`.put-back` hit target), Reader (header-only tint, body untouched), and Model Board; verify live refresh when only a shared style's `svg` or `name` is edited, and zero stale state from in-flight responses.
6. **SVG Security & Portable Parity:** Fuzz/unit tests in Rust & JS rejecting `<script>`, `on*`, `<use>`, `url()`, `<!ENTITY`, `NaN`/`Infinity`, oversized paths; verify tampered `cards.json` falls back safely without executable DOM nodes or network requests, and live vs portable exports match on the `Smith2024` deciding example.
7. **Dump & Scale:** Round-trip `coordinates.json` v3 in a disposable reconstruction test (including unused styles, empty library, legacy v2 fallback); verify bounded SQL queries and deduplicated SVG payloads on a Connection tree with heavy repeats.
