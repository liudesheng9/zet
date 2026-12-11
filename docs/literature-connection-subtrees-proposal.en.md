# Literature-Attached Connection Subtrees in ZET (Design Proposal)

Owner: Xingtong Chen

| Field | Detail |
|---|---|
| **Status** | **Design Proposal** (audited across two rounds with Astra; no codebase, schema, or archive changes applied yet) |
| **Date** | 2026-12-11 |
| **Repository Baseline** | `E:\zet` checkout `bffb509c` (`zt 0.75.0`, coordinate schema generation `4`, writer epoch `4`) |
| **Design Review & Audit** | Two-round audit by **Astra** (`gpt-6.2-astra`, `high` reasoning effort, standard tier; session `01a26401-c77b-7a22-a56c-3677e1a71931`), monitored and pruned for over-design (§7) |
| **Chinese Version** | [literature-connection-subtrees-proposal.zh.md](literature-connection-subtrees-proposal.zh.md) |
| **Builds On** | [multi-coordinate-cards-proposal.md](multi-coordinate-cards-proposal.md), [connection-trees-free-proposal.md](connection-trees-free-proposal.md), [coordinates.md](wiki/coordinates.md), [gui.md](wiki/gui.md) |

---

## 0. Executive Summary

### Motivation

In ZET today (`zt 0.75.0`), a Literature tree (`<citation-key>`, e.g., `Hart1995`) stores the source work's own notes in a closed reading order (`Hart1995/1`, `Hart1995/1|a`, ...): foreign Cards cannot enter it (`MC3`), and it represents one linear/Folgezettel digest of the source. Meanwhile, Connection trees (`~n`, 关联树) live in a global pool (`~1`, `~2`, ...) separated from any specific book in the cabinet, desk, and Literature tree view; inside a Literature tree's view, Connection trees appear only as faint `Crossings` threads when they happen to share Cards.

To give a reader **multiple rich comprehension views inside one Literature tree's view** (e.g., an argument reconstruction, an empirical comparison map, a theorem-dependency reading guide, or personal study threads alongside an agent-digested book), a Literature tree needs to host **arbitrarily many ("infinite") attached subtrees** whose type is **Connection tree**:

1. **Simple, Literature-Anchored Coordinate Policy (`<citation-key>~<k>`):** An attached Connection subtree uses `public_key = <citation-key>~<k>` (for `k = 1, 2, 3, ...`, monotonically allocated per Literature tree and never reused), root Card `<citation-key>~<k>`, navigation root `<citation-key>~<k>/0`, and native Card Handles `<citation-key>~<k>#<m>`. Inside the subtree, the coordinate policy is **100% identical** to every other ZET tree (`Direct` / `Side` sparse slots `/1`, `/1|a`, `/2`, ...).
2. **Unified Backend Storage (`trees` + `coordinates`):** No separate subtree table is created. Attached subtrees are first-class `role = 'connection'` rows in `trees` linked to their parent Literature `tree_id` via `attached_tree_id` and `subtree_num`, reusing `coordinates`, `coordinate_edges`, `card_identity`, `card_handles`, `coord_lock`, and `card_styles`.
3. **First-Class Presence in the Literature GUI View:** Opening a Literature tree (or any of its attached subtrees) displays a **Subtree Switcher** bar right inside the Literature tree view (`Book · Hart1995 | ~1 Argument | ~2 Evidence | + New subtree`), supports one-click **Add to subtree…** from book Cards or the Table, lets `Crossings` filter to a specific attached subtree, and preserves full Connection tree capabilities (mounts from anywhere in the archive, repeat occurrences, native `idea`/`event`/`finding` Cards, Tree connections, independent Locks).
4. **Lean Scope (Over-Design Refuted):** Portable export stays single-tree v4 (no v5 multi-tree bundle rewrite), the parent subtree counter lives directly on `trees.next_subtree_seq` with a column-scoped Lock trigger (no dynamic `metadata` counter rows or custom dump serializer), and the cabinet avoids synthetic cross-workspace book-reference groups (§7).

---

## 1. Subtree Coordinate & Naming Policy

### 1.1 Address Grammar

| Form | Role / Meaning | Citable in `[[…]]`? | Example |
|---|---|---|---|
| `<citation-key>` | Parent Literature root Card & tree key | Yes | `Hart1995` |
| `<citation-key>~<k>` | Attached Connection subtree root Card & `public_key` (`k >= 1`) | Yes (permanent Handle) | `Hart1995~1` |
| `<citation-key>~<k>/0` | Navigation coordinate of the subtree root | No (`[[…]]` refuses; use `[[Hart1995~1]]`) | `Hart1995~1/0` |
| `<citation-key>~<k>/<path>` | Internal Direct/Side station coordinates (identical to any tree) | No (use `place:<coord_id>` or Card address) | `Hart1995~1/1`, `Hart1995~1/2\|a` |
| `<citation-key>~<k>#<m>` | Native Card Handle (`m >= 1`) issued by the attached subtree | Yes (permanent Handle) | `Hart1995~1#4` |
| `place:<coord_id>` | Stable bookmark to one specific station occurrence | Markdown link `[label](place:<uuid>)` | `place:550e8400-...` |

**Why `<citation-key>~<k>` is unambiguous and capability-consistent:**
- **Function & feature consistency:** `~` is already ZET's universal sigil for Connection trees (`~7`), while `<citation-key>` identifies the Literature tree. Combining them as `<citation-key>~<k>` reads directly as *"Connection subtree `k` attached to Literature `<citation-key>`"*.
- **Zero parser collision:** `literature::validate_citation_key` (`src/literature.rs:132`) strictly constrains Citation keys to `^[A-Za-z][A-Za-z0-9_-]{0,127}$` (plus Windows reserved stems). Neither `~`, `/`, `|`, `#`, `@`, nor `+` can appear in a Citation key, Topic ID, or Folgezettel segment.
- **Unbounded capacity:** `k` is a canonical positive decimal (`1, 2, 3, ...`, `k >= 1`, no leading zero, bounded only by SQLite `i64::MAX`), allowing arbitrarily many subtrees per Literature tree.
- **Strict validation:** Validate the prefix with `validate_citation_key`, `k` and `m` with canonical positive-decimal parsing (`positive`), and reject `~0`, `~01`, nested attachments (`Hart1995~1~2`), extra `#`, mixed Handle/path forms (`Hart1995~1#4/1`), or `[[Hart1995~1/1]]` citations (keeping `is_card_address` narrow so movable station paths stay non-citable).

### 1.2 Why Issued Prefixes Stay Immutable Across Citation-Key Renames

A deliberate architectural decision is what `<citation-key>` in `Hart1995~1` means over time: **it records the book's Citation key at the moment the subtree was created**, while the **parent-child attachment is bound by `attached_tree_id` (the Literature tree's immutable `tree_id` UUID)**, not by string matching on the prefix.

If `Hart1995` is later renamed via `edit_metadata` (e.g., typo fix `Smtih2024` -> `Smith2024`, or disambiguation `Hart1995` -> `Hart1995a`):
- Existing `Smtih2024~1` remains attached to the book's `tree_id`, continues to appear inside `Smith2024`'s switcher, and keeps its issued Handle `Smtih2024~1` and native Handles `Smtih2024~1#4`.
- The next subtree created on `Smith2024` receives `Smith2024~2` (`k` stays a monotonic issuance ordinal; gaps are allowed if subtrees are deleted).
- The `edit_metadata` preview adds one factual line when attached subtrees exist (e.g., `"1 attached Connection tree keeps its issued Handle Smtih2024~1"`), without requiring a second confirmation.
- In the GUI switcher under `Smith2024`, tabs display the ordinal and title (`~1 Notes`, `~2 Comparisons`), while the tooltip/reader shows the durable Handle (`Smtih2024~1 · attached to Smith2024`).

**Why co-renaming issued subtree Handles is rejected:**
1. **`card_handles` permanence contract (`src/coord.rs:294`, `src/coord.rs:409`):** `card_handles` has `PRIMARY KEY (handle)`, `UNIQUE (card_id)`, and unconditional `UPDATE`/`DELETE` abort triggers. By contract (`CONTEXT.md:125`), `address_for_filing` (`src/connection.rs:2858`) preserves a Card's issued Handle even after it is refiled into `~8` or after its issuing tree is deleted; co-renaming cannot safely mutate `card_handles` or rewrite external exports/notes.
2. **Cross-workspace authority (`src/workspace.rs:88`):** An agent allowed to rename an `agent`-workspace book (`edit_literature_metadata`) lacks `Access::Agent` authority to rename a `human`-owned attached subtree or rewrite `human` Link sources.
3. **Lock & pin integrity (`src/coord_lock.rs:416`, `src/ops.rs:908`):** Locked subtrees and pin evidence (`observed_authored_fp`, observed target addresses) cannot be silently rewritten during a book metadata edit. (Conversely, a locked child that pins an affected book Card—or holds a locked Card whose `[[Hart1995/1]]` Link needs rewriting—still blocks the book rename via normal pin/Link checks; attachment itself creates no pin.)

---

## 2. Backend Database Schema, Allocation & Migration

### 2.1 Unified `trees` Schema Extension

Attached subtrees reuse `trees`, `cards`, `card_identity`, `card_handles`, `coordinates`, `coordinate_edges`, `retired_coordinates`, and `card_styles`. The attachment lives on **`trees`**:

| Tree Kind | `role` | `display_num` | `attached_tree_id` | `subtree_num` | `next_subtree_seq` |
|---|---|---|---|---|---|
| Literature | `'literature'` | `NULL` | `NULL` | `NULL` | `>= 1` (monotonic next `k`) |
| Topic | `'topic'` | `>= 0` (Topic num) | `NULL` | `NULL` | `1` (unused) |
| Standalone Connection (`~n`) | `'connection'` | `>= 1` (global num) | `NULL` | `NULL` | `1` (unused) |
| Attached Connection (`<key>~<k>`) | `'connection'` | `NULL` | Parent Literature `tree_id` | `>= 1` | `1` (unused) |

Key schema invariants on `trees`:
- **Columns added:**
  - `attached_tree_id TEXT REFERENCES trees(tree_id) DEFERRABLE INITIALLY DEFERRED` (self-FK with `NO ACTION`)
  - `subtree_num INTEGER`
  - `next_subtree_seq INTEGER NOT NULL DEFAULT 1 CHECK(next_subtree_seq >= 1)`
- **Four-branch exhaustive `CHECK`:**
  - `(role = 'literature' AND display_num IS NULL AND attached_tree_id IS NULL AND subtree_num IS NULL)`
  - `OR (role = 'topic' AND display_num IS NOT NULL AND display_num >= 0 AND attached_tree_id IS NULL AND subtree_num IS NULL AND next_subtree_seq = 1)`
  - `OR (role = 'connection' AND attached_tree_id IS NULL AND display_num IS NOT NULL AND display_num >= 1 AND subtree_num IS NULL AND next_subtree_seq = 1)`
  - `OR (role = 'connection' AND attached_tree_id IS NOT NULL AND display_num IS NULL AND subtree_num IS NOT NULL AND typeof(subtree_num) = 'integer' AND subtree_num >= 1 AND next_subtree_seq = 1)`
  *(Note: checking `subtree_num IS NOT NULL AND typeof(subtree_num) = 'integer' AND subtree_num >= 1` is critical because SQLite allows `NULL` to pass a plain `CHECK(subtree_num >= 1)`.)*
- **Indexes:**
  - Retain `trees_role_num ON trees(role, display_num) WHERE display_num IS NOT NULL` (covers Topic and standalone Connection trees).
  - Add `CREATE UNIQUE INDEX IF NOT EXISTS trees_attached_num ON trees(attached_tree_id, subtree_num) WHERE attached_tree_id IS NOT NULL;`
  - Add `CREATE INDEX IF NOT EXISTS trees_by_attached ON trees(attached_tree_id) WHERE attached_tree_id IS NOT NULL;`
- **Parent-role & immutability triggers:** Because a SQLite self-FK cannot verify the referenced row's `role`, enforce via `BEFORE INSERT` / `BEFORE UPDATE` triggers (plus Rust writer validation) that:
  1. `attached_tree_id` references an existing `trees` row with `role = 'literature'` (which automatically forbids self-attachment and nested subtree-of-subtree attachment);
  2. Once issued, `attached_tree_id` and `subtree_num` on a Connection row are immutable, and a referenced Literature row's `role` cannot change away from `'literature'`;
  3. `next_subtree_seq` on a Literature row never decreases (`NEW.next_subtree_seq >= OLD.next_subtree_seq`).

### 2.2 Lock-Safe Allocation & Collision Avoidance

1. **Column-scoped `coord_lock_tree_change` (`src/coord_lock.rs:104`):**
   Currently `coord_lock_tree_change` fires `BEFORE UPDATE ON trees WHEN {old_tree}` for *every* column. Replace it with an explicit column-list trigger covering every sealed/identity column of `trees`, leaving only `next_subtree_seq` mutable on a locked Literature tree:
   ```sql
   CREATE TRIGGER IF NOT EXISTS coord_lock_tree_change
   BEFORE UPDATE OF
       tree_id, role, workspace, public_key, display_num, root_card_id,
       purpose, next_local_seq, created_at, attached_tree_id, subtree_num
   ON trees
   WHEN {old_tree}
   BEGIN SELECT RAISE(ABORT, 'zt: card is in a locked tree'); END;
   ```
   *(Confirmed by Astra via SQLite probe: updating `tree_id` or `created_at` is blocked, mixed updates like `SET next_subtree_seq = 2, purpose = purpose` are blocked, and `SET next_subtree_seq = ?` alone succeeds on a locked Literature book without weakening the book's Lock or `snapshot_v2` coordinate seal.)*
2. **Atomic subtree ordinal allocation (`create_tree_tx`):**
   - Resolve `attached_to` inside the immediate write transaction (accepting a Literature `public_key` or `tree_id` UUID, verifying `role = 'literature'`).
   - Read `next_subtree_seq` from the parent Literature row, advance `k` past any collision in `card_handles` (critical when a deleted Literature tree's Citation key is later reused for a new Literature tree, since `card_handles` retains retired Handles permanently) or `trees.public_key`, check `i64::MAX` overflow, update `trees.next_subtree_seq = k + 1` in a counter-only `UPDATE`, create the root Card (`cards.location = public_key`, `is_lit = 0`, `is_topic = 0`, `bibtex = NULL`), call `coord::register_root_card_tx`, and insert the `card_handles` row `(public_key, card_id, tree_id, 0)`.
   - Previews and rolled-back transactions consume no `k`; `op_key` receipt replay returns the committed tree without re-allocating.
3. **Fix existing Connection allocators (`src/connection.rs:1181`, `src/connection.rs:1526`):**
   - **Bug fixed:** `next_connection_number` currently queries `MAX(CAST(substr(handle, 2) AS INTEGER)) FROM card_handles WHERE instr(handle, '#') = 0`. An attached key like `A999~1` would parse `substr('A999~1', 2)` as `999`, corrupting standalone `~n` numbering! Restrict that recovery scan to standalone root Handles (`handle GLOB '~[0-9]*' AND instr(handle, '#') = 0`).
   - **Bug fixed:** `allocate_native_handle` currently errors if `tree.display_num` is `None`. Format the native Handle from `tree.public_key` (`format!("{}#{local}", tree.public_key)`), which works identically for `~7#4` and `Hart1995~1#4`.

### 2.3 Migration & Dump Compatibility

- Bump `coord::SCHEMA_VERSION` (`4` → `5`) and `coord::WRITER_EPOCH` (`4` → `5`) in `src/coord.rs:14-18` (retaining existing v2/v3/v4 upgrade paths).
- Because SQLite cannot relax the existing `trees` `CHECK` constraint via `ALTER TABLE ADD COLUMN`, rebuild `trees` using ZET's existing table-rebuild discipline (inserting parent Literature rows before attached rows, verifying `card_style_assignments` / `tree_style_assignments` and Lock evidence before/after rebuild, reinstalling writer fences and triggers, and running `PRAGMA foreign_key_check`).
- **Dump (`src/coord.rs:2968`, `src/dump.rs:553`):** Because `coord::dump_export` already executes `SELECT * FROM trees` and builds JSON from column names, `attached_tree_id`, `subtree_num`, and `next_subtree_seq` travel through the existing coordinate dump automatically—with `trees` ordered so parent Literature rows appear before attached Connection rows on restore.
- **Integrity (`coord::check`):** Extend `coord::check` (`src/coord.rs:887`) to verify every attached tree references a `role = 'literature'` parent, has `subtree_num >= 1`, has a matching root Handle in `card_handles`, and has `parent.next_subtree_seq > MAX(subtree_num)`.

---

## 3. Codebase Audit: Grammar, Guards, Locks, Scope & Digest Tools

Audit across `src/`, `tools/zt-check/`, and `tools/zt-digest/` revealed concrete places where Connection trees were assumed to start with `~` (or have `display_num`). All must route through a shared grammar and/or `card_identity.filing_coord_id → coordinates.tree_id → trees`:

| Area | Verified Hazard / Current Assumption | Required Change |
|---|---|---|
| **Core grammar & resolvers** (`src/coord.rs:69,1286`) | `TreeRole::of_address`, `Handle::parse`, `Coordinate::parse`, `resolve_tree` assume `~<n>` only. | Support both `~<n>` and `<citation-key>~<k>` in `Handle` and `Coordinate` (preserving numeric shorthand `7` / `~7` for standalone trees and exact `public_key` / UUID resolution). Keep `is_card_address` rejecting `<key>~<k>/<path>`. |
| **Archive helpers & structural writers** (`src/archive.rs:1140,3283`, `src/place.rs:45`, `src/tree_ops.rs:107`) | `archive::tree_id("Hart1995~1#4")` returns `"Hart1995~1#4"` instead of `"Hart1995~1"`; `is_tree_root`, `is_tree_member`, `descendant_locations` use slash/tilde heuristics. | Route through the shared `Handle` / `Coordinate` parser and filing lookups (`read::resolve`); keep Topic/Literature Location arithmetic out of Connection writes. |
| **Reads, counts & Constellation** (`src/read.rs:1087,1199`, `src/ops.rs:2652,3282`, `src/gui.rs:1874`) | `read::trees` discovers Connection roots with `GLOB '~[0-9]*'` and counts with `starts_with('~')`; `Snapshot::trees` and `ops::zone` check leading `~`; `App::sky` fails with `"filing tree ... has no root"` if `is_tree_root` misses `Hart1995~1`. | Enumerate Connection roots from `trees` / `TreeRole::of_address` and count filed Cards via filing ID. Keep `list_trees` defaulting to Topic + Literature and include attached children in Connection/all queries. |
| **Links, Write Gate & Scholarly structures** (`src/link.rs:468`, `src/gate.rs:1025`, `src/card_type.rs:73`, `src/model.rs:295`, `src/math.rs:318`) | Guards check `address.starts_with('~')` or `coord::is_handle`; `gate` derives source book differently for `~`; `model`/`math` exclude Connection natives by leading `~`. | Replace leading-`~` checks with `Handle::parse` / `TreeRole::of_address` / Home `role`. Mounting a Model/Math/Term/Cited/Hub Card in `Hart1995~1` never confers scholarly membership on the subtree. |
| **SQL Lock backstops** (`src/coord_lock.rs:129-139`, `src/tree_lock.rs:147,1696,3079`) | `coord_lock_native_insert` checks `NEW.location LIKE '~%#%'`; `coord_lock_native_move_in` checks `GLOB '~*#*' OR LIKE '~%/%'`; `tree_lock` checks `starts_with('~')`. | Match Connection native Handles via `card_handles` / `trees` join or generalized `~`+`#` pattern on `cards.location` / `trees.role = 'connection'` so SQL triggers enforce locks on `Hart1995~1#4` identically to `~1#4`. |
| **SQLite range scans** (`src/read.rs:285,1014,1199`, `src/archive.rs:2307`) | Verified safe in SQLite probe: `[Hart1995/, Hart19950)` excludes `Hart1995~1` (`~` = ASCII 126, `/` = 47, `0` = 48), and `[Hart1995~1#, Hart1995~1$)` isolates `Hart1995~1#4` from `Hart1995~10#4`. | Keep bounded ASCII range scans; never replace them with `LIKE 'Hart1995%'` (which would also mis-match valid `_` keys). |
| **Session, Seed & Extract** (`src/session.rs:2915`, `src/session/command.rs:485`, `src/dependencies.rs:760`, `src/connection.rs:2722`) | Session target routing and tree listing check leading `~`. `seed` and `extract` call `create_tree_tx`. | Update Session parsers via shared `Handle`; pass optional `attached_to` through `create_tree_tx` / `seed_connection_tree` (standalone remains default when omitted). |
| **`zt-check` & `zt-digest`** (`tools/zt-check/src/text.rs:146`, `scope.rs:35`, `tools/zt-digest/src/...`) | `BOOK_CARD` (`^[^\d\|~][^/\|]*$`) and `BOOK_ANCHOR` (`^[^\d\|~][^/\|]*/\d+$`) exclude `~` only in the **first** char, misclassifying `Hart1995~1` and `Hart1995~1/2` as Literature notes! `zt-digest` has parallel leading-`~` splits. | Fix regexes (`~` forbidden anywhere in `BOOK_CARD` / `BOOK_ANCHOR`) and update `zt-digest` address classifiers (`snapshot::title_trees`, `model::compiler`, `card`, `link_gap`, `term_link`, `grow`), preserving compiler split IDs (`D11~2`) in their own plan grammar. |

---

## 4. Workspace, Admission, Deletion, Lock & Scope Semantics

| Operation / Rule | Specification |
|---|---|
| **Workspace ownership** | An attached subtree may belong to **either** `human` or `agent` Workspace, independent of its parent Literature tree's Workspace, gated by `Access::ensure_writable(child.workspace)`. Thus the human owner can keep personal `human` comprehension subtrees on an `agent`-digested book (protected from `zt mcp` writes), while an open agent can create `agent` subtrees. |
| **Card admission & refiling** | Identical to standalone Connection trees: mounts any live Card from anywhere in the archive (including repeat occurrences of the same Card and Tree roots as single-station portals), authors native `idea`/`event`/`finding` Cards, and supports `coordinate_edges`. Refiling follows `ensure_same_tree_kind_boundary`: a Card filed in `Hart1995~1` can refile to/from Topic or other Connection trees in its owner Workspace, never into a Literature tree. |
| **Lock independence** | Locking `Hart1995` seals `Hart1995`'s Cards and Coordinates and **still allows** creating a new attached Connection subtree `Hart1995~k` (via §2.2) or editing an unlocked child subtree. Locking `Hart1995~1` seals `Hart1995~1` and pins its live external mounts (including mounted `Hart1995` Cards) under existing v2 Lock/pin/drift rules. Attachment creates no implicit pin. |
| **Delete parent book (`zt del --at Hart1995`)** | **Refuse full book deletion while attached subtrees exist.** List the blocking subtrees (keys, Workspaces, Lock state) in `archive::plan_delete` and recheck at apply time. No silent cascade delete and no `--force` flag: the owner explicitly deletes or keeps each attached subtree. |
| **Empty parent book (`zt del --at Hart1995 --keep-root`)** | **Permitted** (subject to normal pins/locks). Preserves the parent `tree_id`, attached subtrees, ordinals, and `next_subtree_seq`. Any Cards deleted from `Hart1995` become Missing Coordinates in attached subtrees that mounted them, previewed in the delete plan; active pins refuse the delete. |
| **Delete one attached subtree (`zt del --at Hart1995~1`)** | Uses standard Connection-tree delete classification (`coord::classify_tree_filings`): defining root `Hart1995~1` retires, mounted external Cards stay at home, native Cards with an eligible surviving Connection host reanchor (or require prior refiling if surviving only in a Topic tree), otherwise retire. Permanent Handles and `subtree_num` remain un-reused. |
| **MCP Write Scope (`zt mcp --scope literature`)** | Permits reads of attached subtrees, and **refuses all writes** to any attached subtree (even `agent`-owned ones), enforced across `create_connection_tree`, `seed_connection_tree`, `place_card`, `add_coordinate`, edits by `card_id`/Handle/`place:`, deletes, styles, and indirect Link rewrites (`scope::ensure_literature_host_allowed`). |

---

## 5. Backend API & MCP Surfaces

Extend the existing Connection endpoints (`src/connection.rs`, `src/mcp.rs`, `src/gui.rs`) with no redundant route family:

1. **Summary fields (`tree_summary_with_lock`, shared by `list_connection_trees` and `get_connection_tree`):**
   - Always include `"attached_tree_id": string | null`, `"attached_to": string | null` (the parent's **current** `public_key`), and `"subtree_num": number | null`.
   - Fix `list_connection_trees(sort = "recent")` (`src/connection.rs:3741`) to sort by `created_at DESC, tree_id DESC` instead of reversing `ORDER BY display_num` (which breaks when attached trees have `display_num IS NULL`).
   - Add optional filter `attached_to` (Literature `public_key` or `tree_id` UUID) to `list_connection_trees`; when supplied, return attached subtrees sorted numerically by `subtree_num ASC`. Unfiltered calls return all Connection trees as today.
2. **Creation & Seeding (`create_connection_tree`, `seed_connection_tree`):**
   - Add optional `attached_to` (Literature `public_key` or `tree_id` UUID) to both tool inputs and MCP schemas (`src/mcp.rs:1778`).
   - Both return `tree`, `tree_id`, `role`, `workspace`, `attached_tree_id`, `attached_to`, and `subtree_num`.
   - `seed_connection_tree` binds `attached_to` and `workspace` into its preview/confirm plan so a previewed seed creates and populates the subtree atomically in one transaction.
3. **GUI `POST /api/connection` & Revision Consistency:**
   - The GUI reuses `POST /api/connection` (`list_connection_trees`, `create_connection_tree`, `seed_connection_tree`, `place_card`, `edit_connection_tree`, `get_connection_tree`).
   - `state.connTrees` retains the `archive_revision` of its listing; the GUI renders the Literature Subtree Switcher and enables creation once listing and host revisions agree (preventing deep-link/boot race conditions).

---

## 6. GUI Design: Literature View, Subtree Switcher, Crossings & Portable Export

### 6.1 Inside the Literature Tree View (`src/gui/app.js`, `src/gui/index.html`, `src/gui/app.css`)

1. **Context Anchor = Viewed Host (`attached_tree_id`):**
   - Whether the user is viewing the Literature book itself (`state.tree` with `kind === 'literature'`), a regular Card inside that book, or an attached Connection subtree (`state.conn.tree` with `attached_tree_id != null`), the **Subtree Switcher** is anchored to that Literature book's `tree_id`.
   - **Important:** If the user clicks a foreign Card (e.g., Topic `3/2`) mounted inside `Hart1995~1`, `readStationCard` reads `3/2` at Home, the switcher **remains on `Hart1995` (`~1` selected)**, and the cabinet stays on `Hart1995~1`'s Workspace; Card prose/title edits check `can_edit_card` (Home permissions), while station moves/gloss/mounts/tree actions check `can_edit_coordinate` (host permissions). An explicit "Open at Home" action leaves the book context.
2. **Subtree Switcher Bar:**
   - Placed in the Map stage right below/beside the stage header (rendered before `renderStage` takes its Connection early return at `src/gui/app.js:4193`, hidden in Table, Constellation, and Portable modes):
     `[Book · Hart1995]  [~1 Argument]  [~2 Evidence (human)]  [... / Filter]  [+ New subtree]`
   - Ordered numerically by `subtree_num` (`~1, ~2, ..., ~10`).
   - Shows all readable attached subtrees across both Workspaces; cross-Workspace children carry a subtle Workspace badge (`human` / `agent`).
   - Untitled subtrees display `~<k> (untitled)` (updating `untitledRoot` at `src/gui/app.js:2025` for `<key>~<k>`).
   - Horizontally scrollable with a compact searchable popover/filter when a book accumulates many subtrees.
3. **Quick-Mount & Creation Inside the Literature View:**
   - **From a book Card (Map context menu / Reader action row) or the Table:**
     - *"Add to subtree…"* → chooses an existing `Hart1995~k` (inserting after the subtree's root coordinate UUID with `edge: "direct"`, or after a selected station) via `place_card`, reusing gloss review and `already_placed` handling.
     - *"New subtree from this Card"* / *"New subtree from Table"* → calls `seed_connection_tree` with `attached_to: book.tree_id` (and chosen Workspace).
     - *"+ New subtree"* on the switcher → creates an empty attached subtree via `create_connection_tree` (defaulting to current `state.workspace`, or letting the user pick `human`/`agent` when viewing an `agent` book in Owner mode) and opens it immediately.
4. **Crossings Source Filter & Exit-Coordinate Fix (`src/gui/connections.js`, `src/gui/app.js:4819`):**
   - On the Literature book's main Map, `#cross-toggle` keeps its focus/hover vs whole-Map toggle, plus a compact **Source filter** (`All crossings` default, or pick a specific attached subtree `~1`, `~2`, ...).
   - Keep `CONN.crossingIndex` cached on the full `crossings` object for stable lane offsets (`14 px`), and filter `visibleCrossings` output by the selected tree UUID so switching filters only repaints. Reset the filter when leaving the book or if the selected child is deleted.
   - **Exit identity bug fixed:** `exits_by_coord` is keyed by the *crossing station's* `coord_id`, whereas the book Map holds the *book occurrence's* `coord_id`. Match the book occurrence UUID against `stations[].target_coord_ids` to read the right `exits_by_coord` entry and jump directly to that station (offering a choice if a Card appears multiple times in the crossing subtree).

### 6.2 Cabinet, Desk, Routing, Menus & Deletion Fallback

- **Cabinet & Desk (`renderRail`, `renderConnectionDrawers`, `renderDesk`, `connectionZone`):**
  - Literature drawers and desk stacks stay in their own Workspace and display a quiet subtree count pill (e.g., `2 subtrees`) computed from **all readable** attached subtrees grouped by `attached_tree_id`. Include that count in `treesSig` and `deskSignature` so adding a `human` subtree to an `agent` book updates the `agent` book's pill immediately.
  - Each attached Connection tree appears in its **own Workspace's** Connection drawer/zone list with its `<key>~<k>` address (and parent book title in tooltip, included in `syncConnectionDrawers`'s signature), keeping cross-Workspace `human` subtrees directly discoverable in the `human` workspace.
- **Routing (`connections.js`, `app.js`):**
  - Update `connections.js::treeOf` and `roleOf` (currently `^~\d+` and `startsWith('~')`) so `Hart1995~1`, `Hart1995~1#4`, and `Hart1995~1/2` resolve to tree `Hart1995~1` and role `'connection'`.
  - Update `app.js::addressTree`, `go`, and `route` (`/^~\d+$/`, `/^~\d+#\d+$/`, and `listed.home.startsWith('~')` at `app.js:2876-2885`), preferring server `tree_id`, `home_tree_id`, `home_role`, and `filing_coord_id` over prefix heuristics.
- **Menus & Locks (`app.js:10323,10734`, `lock.js:434`):**
  - Fix `lockKind` in `app.js` so `<key>~<k>` reads as `"Connection tree"`.
  - `Tree ▾` menu targets the active book or active child subtree (`Export`, `Lock / Unlock`, `Edit purpose` calling `edit_connection_tree`, `Delete tree`).
- **Deletion Fallback (`app.js:2723,3220`):**
  - Capture the displayed **host `tree_id` and `attached_tree_id`** before deletion/refresh.
  - If the active station disappears, reopen the surviving host root; if the active child subtree is deleted, fall back to its surviving parent Literature book (resolved by `attached_tree_id` -> current `public_key` from fresh overview); if a sibling subtree is deleted, stay in place without redirecting.

### 6.3 Portable Export (`src/export.rs`, `src/gui/portable-rules.js`)

- Keep **single-tree Portable v4** (`zt export Hart1995` exports the Literature tree; `zt export Hart1995~1` exports that attached Connection subtree).
- Fix `export::folder_name` (`src/export.rs:117`) to preserve literal `~` (preventing `Hart1995~1` from colliding with valid Citation key `Hart1995-1`).
- Update `export::write`, `portable-rules.js` (`treeKey`, `roleOf`, `nearestAncestor`, `linkFacts`), and `connectionAnswer` (checking requested tree identity against the packaged tree instead of returning the packaged tree for any Connection lookup). Hide the Subtree Switcher in `PORTABLE` mode.

---

## 7. Astra Review Summary & Refuted Over-Designs

Astra conducted two full read-only audits across the Rust core, SQLite schema/triggers, `zt-check`, `zt-digest`, `export.rs`, and the JS GUI (`session 01a26401-c77b-7a22-a56c-3677e1a71931`).

### 7.1 High-Value Bugs & Traps Caught by Astra (Adopted)
1. **`next_connection_number` (`src/connection.rs:1181`):** `MAX(CAST(substr(handle, 2) AS INTEGER))` parses `A999~1` as `999`, corrupting global `~n` allocation unless scoped to `GLOB '~[0-9]*'`.
2. **`allocate_native_handle` (`src/connection.rs:1526`):** Requires `tree.display_num`, which would fail on the first native Card in every attached subtree; switched to `tree.public_key`.
3. **SQL Lock backstop gap (`src/coord_lock.rs:129-139`):** `coord_lock_native_insert` / `move_in` match only leading `~`, leaving `<key>~<k>#<m>` unprotected at the SQLite layer.
4. **`zt-check` regex collision (`tools/zt-check/src/text.rs:146`):** `BOOK_CARD` / `BOOK_ANCHOR` exclude `~` only at character 0, misclassifying `Hart1995~1` and `Hart1995~1/2` as Literature notes.
5. **GUI routing, exit & cache traps:** `treeOf` / `roleOf` / `listed.home.startsWith('~')` misrouting `Hart1995~1#4`; `folder_name` colliding `Hart1995~1` with `Hart1995-1`; `exits_by_coord` keyed by crossing-station UUID rather than book-occurrence UUID; `list_trees(sort="recent")` reversing `display_num` when `display_num` is `NULL`; `portable-rules.js::connectionAnswer` returning the packaged tree for any requested key.

### 7.2 Astra Over-Designs Explicitly Refuted & Replaced
1. **Rejected: Portable Export v5 Multi-Tree Bundle.** Astra's Round 1 proposal introduced a new v5 bundle payload combining a Literature tree and all its attached subtrees, package-wide station IDs, and an offline switcher/dispatcher rewrite. **Refuted:** `CONTEXT.md:80` and `connection-trees-free-proposal.md:90` define `zt export` as a single-tree export. Keeping v4 single-tree export + fixing `folder_name` and `portable-rules.js` address/identity checks achieves full correctness with minimal code.
2. **Rejected: Dynamic `metadata` Counter Keys (`subtree_seq:<uuid>`) + Custom Dump Serializer.** Astra's Round 1 proposal stored `next_subtree_seq` in `metadata` and bumped the dump format to export dynamic keys solely to avoid touching `coord_lock_tree_change`. **Refuted:** Putting `next_subtree_seq` directly on `trees` (alongside `next_local_seq`) and scoping `coord_lock_tree_change` to the 11 sealed columns (`tree_id, role, workspace, public_key, display_num, root_card_id, purpose, next_local_seq, created_at, attached_tree_id, subtree_num`) is simpler, self-contained, and dumped automatically by `SELECT * FROM trees` in `coord::dump_export`.
3. **Rejected: Synthetic "Book-Reference Group" in the Human Cabinet.** Astra's Round 1 proposal added synthetic foreign-book reference drawers to the human cabinet so human children of agent books could be seen in the Literature zone. **Refuted:** Keep Literature drawers strictly in their own Workspace (with an all-workspace subtree count pill), and list each attached Connection tree in its own Workspace's Connection drawer/zone while the Literature view's switcher shows all readable attached subtrees across Workspaces.

---

## 8. Acceptance & Verification Gate (For Implementation)

1. **Concurrent & cross-workspace allocation:** Create attached subtrees on one book in both `human` and `agent` Workspaces; verify unique monotonic `k`, zero consumption on preview/rollback, `op_key` idempotence, `card_handles` collision skipping after delete/recreate of a Citation key, and zero impact of `A999~1` on standalone `~n`.
2. **Citation-key rename & Handle permanence:** Rename `Smtih2024` -> `Smith2024`, refile `Smtih2024~1#4` into `~8`, delete `Smtih2024~1`, and verify `[[Smtih2024~1#4]]` resolves to the surviving Card and cannot be recaptured if `Smtih2024` is reused.
3. **Locks & SQL triggers:** Create a new attached subtree on a locked Literature book; verify `coord_lock_tree_change` still blocks sealed column updates (including `tree_id`/`created_at` and mixed updates); verify `coord_lock_native_insert` / `move_in` and v2 pins block unauthorized SQL/Rust writes on `<key>~<k>#<m>`.
4. **Book deletion & `--keep-root`:** Verify full book delete refuses while attached subtrees exist (even one added after preview); verify `--keep-root` preserves attached subtrees and converts deleted book mounts into Missing Coordinates.
5. **Scope & digest tools:** Verify `zt mcp --scope literature` refuses writes to all attached subtrees across address, Handle, UUID, bookmark, batch, and Link-rewrite paths; verify `zt-check` and `zt-digest` classify `Hart1995~1` and `Hart1995~1#4` as Connection trees/Handles rather than Literature notes.
6. **GUI & Portable v4:** With `~1`, `~2`, `~10`, untitled child, repeated mounts, and cross-Workspace child: verify numeric switcher ordering, foreign-Card host retention, per-child Crossings filter + `target_coord_ids` exit navigation, deletion fallback to surviving parent, and single-tree v4 export (`Hart1995` vs `Hart1995~1` distinct folders, offline `Absent~5` rejection).
