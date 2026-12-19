---
block: coordinates
title: First-class multi-coordinate Cards and Connection trees
paths:
  - "src/coord.rs"
  - "src/connection.rs"
  - "src/coord_lock.rs"
  - "src/dependencies.rs"
  - "tests/connection_*.rs"
  - "tests/coordinate_*.rs"
  - "tests/topic_attachments.rs"
  - "tests/gui_coordinates.rs"
  - "tests/literature_subtrees.rs"
  - "tests/multi_coord_*.rs"
synced: cbd3c82ebe3b
updated: 2026-12-19
---

# First-class multi-coordinate Cards and Connection trees

Owner: Xingtong Chen

## Purpose

This block implements ZET's **First-Class Multi-Coordinate Card** architecture (docs/multi-coordinate-cards-proposal.md, building on docs/multi-tree-coordinates-proposal.md and docs/connection-trees-free-proposal.md). Every live Card has one immutable identity (`card_id`), one immutable `owner_workspace`, one commit-enforced **Filing Coordinate** (`filing_coord_id`, guaranteeing `>= 1` live Coordinate in `owner_workspace`), and **zero or more Secondary Coordinates** across any `Topic`, `Literature`, or `Connection` (`~n`) tree — including **multiple Coordinates in the same Tree** and **self-ancestry by `card_id`** (while `parent_coord_id` stays strictly acyclic).

Each path identifies one Coordinate in its host Tree. A Card is cited by its current canonical address or permanent Handle. A `place:<coord_id>` bookmark follows one occurrence. Model, Math, Term, Cited, and Hub reports use the filing topology.

**Owns:** Schema generation 3 (`coordinates_schema_version = "3"`, Writer Epoch 3, `PRAGMA foreign_keys = ON`) and its unified tables (`trees`, `card_identity`, `card_handles`, `coordinates`, `coordinate_edges`, `retired_coordinates`, `applied_ops`), centralized transactional Card+Coordinate registration, unified Coordinate reads/writes (`connection::run`), the filing displacement guard, v2 Locks (`lock_coordinate_seals` `evidence_version = 2`, dual `OLD`/`NEW` SQL triggers, per-`coord_id` pins/drift/reviews), the `coord_id`-keyed Dependency Lens & seeding (`mode: "occurrences"`), the Session unified Coordinate pointer & verbs, the GUI `coord_id`-keyed Map/Crossings/repeat badges (`connections.js`), Dump v3 (`coordinates.json`), and Portable v4 export (`portable-rules.js`).

**Does not own:** Card prose rules and Links ([Cards, Workspaces and Links](cards-and-links.md)), legacy Topic/Literature Location arithmetic ([Service, CLI and storage](service-and-cli.md)), legacy Lock catalog and seal (`src/tree_lock.rs`), and Model/Math build semantics ([Models and math](models-and-math.md)).

## At a glance

| | |
|---|---|
| Entry points | `connection::run(root, access, tool, args)` (MCP, GUI `POST /api/connection`, Session); `coord::{check_generation, ensure_schema, register_root_card_tx, register_regular_card_tx, register_regular_card_at_tx, register_connection_native_tx, sync_filing_moves_tx, check_model_term_splice_guard, verify_deferred_fks_for_new_cards, check}`; `coord_lock::{snapshot, capture, host_locked, ensure_delete_allowed, ensure_moves_allowed, drift, review_source}`; `dependencies::{get, seed}` |
| Key files | `src/coord.rs` (Tree records, Card identity, paths and schema); `src/connection.rs` (read and write operations); `src/coord_lock.rs` (Coordinate seals, pins and drift reviews); `src/dependencies.rs` (Dependency Lens and seeding) |
| Depends on | [Service, CLI and storage](service-and-cli.md) for the SQLite archive, edit lock and Tree Lock gate; [Cards, Workspaces and Links](cards-and-links.md) for authored text, Links and Access |
| Used by | [Card operations](card-operations.md), [MCP server](mcp-server.md), [GUI](gui.md), and [Terminal Session](session.md) |
| Tests | `tests/multi_coord_storage.rs`, `tests/multi_coord_ops.rs`, `tests/multi_coord_locks_and_coaction.rs`, `tests/multi_coord_surfaces.rs`, `tests/multi_coord_acceptance.rs` (all 8 release-blocking acceptance cases including 62,322-Card `D:\zt` temp-copy migration), plus `tests/connection_*.rs`, `tests/coordinate_*.rs`, `tests/topic_attachments.rs`, `tests/gui_coordinates.rs`, and `src/gui.rs` Node tests of `connections.js` |

## Concepts

- **Unified Coordinate table.** Every Topic, Literature, and Connection tree has one row in `trees(tree_id, role, workspace, public_key, display_num, root_card_id, ...)` and every occurrence of every Card (Filing or Secondary) has one row in `coordinates(coord_id, tree_id, host_workspace, card_id, parent_coord_id, edge, slot, gloss)`. There is **no** `UNIQUE(tree_id, card_id)` constraint; same-tree repeats and self-ancestry by `card_id` are first-class while `parent_coord_id` stays strictly acyclic.
- **Home and Handles.** `src/coord.rs` resolves `card_identity.filing_coord_id` through `coordinates.tree_id` to the Home Tree record. A Link can cite `[[~7#4]]` after that Card is refiled into `~8`. The read reports `~8` as Home, and the Lock on root `~8` governs the Card. The Handle records the issuing tree.
- **Projection (`crossings`) and `elsewhere`.** Both use `coord_id`. `elsewhere` lists every other Coordinate of a Card including same-tree siblings. `crossings` preserves parallel assertions, equal-Card/different-`coord_id` lines, Missing hops, and `exits_by_coord` without Cartesian expansion.

## Architecture

`src/connection.rs` dispatches each tool, reads the host outline, and applies Coordinate changes. `src/coord.rs` owns Tree and Coordinate records, path resolution, and registration. `src/coord_lock.rs` handles the host's seal, pins, and drift evidence. `src/dependencies.rs` derives the Dependency Lens and seeds Connection trees from its results.

```mermaid
flowchart LR
    clients["MCP, GUI, Session"] --> connection["connection.rs"]
    connection --> coord["coord.rs"]
    connection --> locks["coord_lock.rs and tree_lock.rs"]
    connection --> lens["dependencies.rs"]
    coord --> archive[("SQLite archive")]
    locks --> archive
    lens --> archive
```

## Interfaces

Call tools by name through MCP or send `{tool, args}` to GUI `POST /api/connection`. The Session uses the same core through its [station commands](session.md). The [MCP server](mcp-server.md) documents the request and result fields.

| Operation | Tools and result |
|---|---|
| Read Coordinates | `list_coordinates` takes `at` or `card_id` and returns the Card's occurrences. `get_tree_coordinates` takes `tree` and optional `limit` and `cursor` and returns outline-ordered Coordinates at one archive revision. A stale cursor requires a new read from the first page. |
| Change Coordinates | `add_coordinate`, `add_coordinates`, `move_coordinate`, `reorder_coordinates`, `detach_coordinate`, `refile_card`, and `rebind_coordinate` operate on Card and Coordinate identities. Placement takes a host Tree, destination parent, and edge. Refile takes a Card and its destination `to_coord_id`. A write returns its effects or a plan when confirmation is required. |
| Connection tree and Lens operations | `list_connection_trees`, `get_connection_tree`, `create_connection_tree`, `edit_connection_tree`, `create_connection_card`, `connect_placements`, `edit_connection`, `delete_connection`, `extract_branch`, `promote_card`, `get_dependencies`, and `seed_connection_tree`. The owner can acknowledge Coordinate-pin drift with `review_source`. |
| Legacy adapters | `place_card`, `list_placements`, `list_connections`, `list_side_mounts`, `edit_placement`, `move_placement`, `unplace`, and `rebind_placement`. |

## Behaviour

### Read and write transactions

`src/coord.rs` stores `card_identity.is_handle_aliased` as a 0/1 flag for a live Card with a Handle different from its current address. Migration backfills it, and triggers maintain it in the same transaction as address changes, Handle registration and retirement. `coord::aliases()` reads through the `live_handle_aliases` partial index and joins the matching Handle rows. `coord::check()` recomputes the flag from the stored Handles and reports any mismatch (P2-D1).

1. `connection::run_scoped` uses a read transaction for an outline or list, so emitted paths and permissions come from one archive revision.
2. A write takes the edit lock and uses an immediate transaction. It checks write scope, host access, Locks, and the effects of the proposed outline. An unapplied plan or preview rolls back.
3. Every Card creation flows through `coord::{register_root_card_tx, register_regular_card_tx, register_regular_card_at_tx, register_connection_native_tx}` inside a `SAVEPOINT` so `card_identity` and `coordinates`, plus any `trees` and `card_handles` rows, satisfy the deferred foreign keys atomically.

### Placement and filing

- **Indexed child lookups.** `side_slots` and `direct_child` in `src/connection.rs` take a Tree ID and a parent Coordinate ID. They use the partial indexes for Side and Direct slots. The temporary outline for same-Tree splices uses the same keys.
- **Incident Tree connections.** Move, detach, and rebind plans in `src/connection.rs` look up each requested Coordinate as a source and as a destination within its host Tree. A SQL `UNION` returns each matching connection ID once, including when both endpoints are selected. The plan reads those rows in creation-revision and connection-ID order.
- **Sparse `slot` preservation.** Side branches store their explicit positive `slot` (`a=1, b=2, c=3, ...`) and derive Side labels from `slot`, preserving all legacy sparse sibling gaps (`303` sparse Side groups in `D:\zt`) with zero compaction and zero address rewrites.
- **Host admission (`MC1`, `MC3`, `MC4`).**
  - `MC1`: Legacy Topic `+k` shelves (`EdgeKind::Attach`) are retired; Topic trees admit Secondary Coordinates onto standard Direct/Side slots (`0/1|a`), sharing the Single-Coordinate-Space with Filing Coordinates.
  - `MC3`: Literature trees admit repeated Secondary Coordinates of their own Cards and refuse foreign Cards. A book owns the Cards filed in it (including its root) and, since zt 0.78.0, the Cards filed in its attached subtrees `<key>~k` (`connection.rs::literature_owns`), so an original-text paragraph in `<key>~1` can stand as a Side successor of the Literature Card digested from it. Cards of another book's subtree or of a standalone `~n` stay foreign.
  - `MC4`: Scholarly structures (`model`, `math`, `term`, `cited`, `hub`) read Filing Coordinates only. `src/link.rs` uses `secondary_coordinate_at` to refuse a Secondary Coordinate path in `[[…]]` and give the canonical citation and `place:<coord_id>` bookmark.
  - **Filing displacement (M5).** `src/connection.rs` compares the old and proposed outlines. A Secondary splice that changes a Topic or Literature Filing Coordinate's citation address or Model or Term filing ancestry requires explicit authorization for the affected filing. `add_coordinate` authorizes no filing moves. Use a free Side slot or a Connection tree `~n` for the occurrence.

`src/connection.rs::set_filing` changes the live Filing pointer only when the Card still holds the expected old `filing_coord_id`. The planner includes repositioned Filings in Lock checks even if their Card address stays the same. `src/coord.rs::verify_deferred_fks_in_preview` checks deferred foreign keys in the rollback path so a preview cannot approve a plan whose commit would violate them.

### Locks and Link rewrites

- **Locks v2.** `lock_coordinate_seals` enforces `evidence_version = 2` for every active Lock, sealing full `coordinates` + `coordinate_edges` + ordered lock-time pin baselines (`observed_authored_fp`) while allowing live external source text to drift (`review_source` accepts `coord_id`), guarded by dual `OLD`/`NEW` SQL triggers (`coord_lock_placement_*`, `coord_lock_edge_*`, `coord_lock_tree_*`, `coord_lock_filing_change`, `coord_pin_*`).
- **Filing and Link rewrites.** `src/tree_lock.rs` checks both Home Tree roots and both kinds of pin before a filing change. A Link pin stores the authored source and target row. A Coordinate pin stores the hosted occurrence and target identity, with advisory drift for edits to the target. Literal Link rewrites check the Lock of the source whose text changes. See [the Lock gate](card-operations.md#the-lock-gate).

### Portable Coordinate capture

`CoordinateCapture::read` in `src/export.rs` compares the archive revision with the Card Snapshot inside one SQLite read transaction. It captures the selected Tree's outline, one identity record per Card ID, and the Tree's connections. A revision mismatch asks the caller to export again. The transaction closes before Card rendering, figure collection, and file publication.

The export assigns package-local station IDs (`s1`, `s2`, …) in outline order. `remap_bookmarks` rewrites `place:<coord_id>` and `#/place/<coord_id>` link destinations, including entity-encoded forms such as `place&#58;<coord_id>`, for included Coordinates in Card Markdown, Coordinate glosses, and connection notes. It handles inline links, autolinks, and Markdown reference definitions. The parser supplies the destination's source span, so a matching ID in a label, title, or code example stays intact. Card HTML is rendered from the remapped Markdown and uses `#/place/<station>` for the local route.

## Data and storage

- Tables: `trees`, `card_identity`, `card_handles`, `coordinates`, `coordinate_edges`, `retired_coordinates`, `applied_ops`, and Lock tables `lock_coordinate_seals`, `lock_placements`, `lock_connections`, `lock_placement_pins`, `lock_source_reviews`.
- `src/coord.rs` defines `coordinates_one_direct` on `(tree_id, parent_coord_id)` and `coordinates_side_slot` on `(tree_id, parent_coord_id, slot)`. It also defines `coordinate_edges_by_from` on `(tree_id, from_coord_id)` and `coordinate_edges_by_to` on `(tree_id, to_coord_id)`.
- **Commit-enforced `>= 1` Filing floor.** `card_identity` stores `owner_workspace` and `filing_coord_id` with `CHECK((status = 'live' AND card_row IS NOT NULL AND filing_coord_id IS NOT NULL AND retired_at_rev IS NULL) OR ...)` and `FOREIGN KEY (filing_coord_id, card_id, owner_workspace) REFERENCES coordinates(coord_id, card_id, host_workspace) DEFERRABLE INITIALLY DEFERRED`. SQLite enforces at `COMMIT` that every live Card retains at least one live Coordinate in its `owner_workspace`.
- `PRAGMA foreign_keys = ON` is enabled in both `initialize_database` and `open_db`.
- `coord::check_generation` accepts generations `2`, `3`, and `4` and archives that predate coordinate storage. It rejects generation `1` and future markers before migration. Generation `4` verifies the presence of `card_styles`, `card_style_assignments` (with `(card_id, style_id)` composite primary key), and `tree_style_assignments` before restoring indexes and fences. Writer Epoch 4 fences every table, including these style tables.
- Composite foreign keys keep Card and Tree bindings in their respective owner Workspaces. Retiring a Card removes all of its bindings, and deleting a Tree or a style definition cascades to its bindings.
- **Dump v3 and Portable v4.** `zt dp` writes `coordinates.json` version `3` with identities, handles, trees, coordinates, edges, and retired coordinates. Its required `appearance` object includes every style definition and both binding lists (ordered by `(card_id, style_id)`). `zt export` writes one row per occurrence and one body per live Card, with Home tree keys and roles, and includes `appearance` version `2` (`style_ids` arrays on Cards/Coordinates and `card_styles[address]` arrays).
- **Station appearance.** `connection::station_value` reads a live Card's Home from its Filing Coordinate and reports the Home tree ID, key, role, and deterministic hue. Live stations carry `style_ids`, `tree_style_id`, and separate Workspace permission flags. Missing stations have empty `style_ids`, null tree style and Home tree IDs, and both style permission flags are false.

## Configuration

The block uses the selected `archive_root` and the calling client's Workspace access and write scope. The archive schema marker and Writer Epoch are compatibility rules in `src/coord.rs`. The Lens seeding request can select `mode: "occurrences"`; that option is local to the request.

## Usage

For an existing Card at `0/1`, the MCP call sequence below follows `tests/multi_coord_ops.rs`.

1. Call `create_connection_tree` with `{"title":"Reading notes"}`. Keep the returned `tree` and `root_placement_id`.
2. Call `add_coordinate` with that `tree`, the root ID as `parent_coord_id`, `edge: "direct"`, and `target_at: "0/1"`. Keep the returned `coord_id` for the bookmark `[Reading notes](place:<coord_id>)`.
3. Read the outline using `get_tree_coordinates` with that `tree`, or pass `{"at":"0/1"}` to `list_coordinates` for all occurrences. Cite the Card as `[[0/1]]`.

## Testing

`src/export.rs` exercises revision mismatch and release of the Coordinate read transaction. `tests/gui_coordinates.rs` covers a version 4 export with inline and reference-definition bookmarks, including an unused reference definition and literal IDs in prose, titles, code, comments, and an edge note.

`tests/multi_coord_audit_regressions.rs` covers a refused Direct splice before a filed Topic Card and a legal mixed Direct chain built at free tips and by explicit refiling. It also checks that filing reorder preserves the intervening Secondary Side slot.

```bash
cargo test --test multi_coord_storage --test multi_coord_ops --test multi_coord_locks_and_coaction --test multi_coord_surfaces --test multi_coord_acceptance
cargo test --test connection_trees --test connection_locks --test connection_dependencies --test topic_attachments --test coordinate_storage --test connection_portability --test connection_session --test coordinate_review_fixes --test coordinate_third_review --test gui_coordinates
cargo test --bin zt gui::tests::the_connection
```

## Decisions and pitfalls

- Preserve the distinction between `coord_id` and `card_id` when traversing an outline. A repeated Card can appear under itself while the Coordinate parent graph remains acyclic.
- Use the explicit registration helpers for new Card rows. The retired `identity_after_insert` trigger (`DROP TRIGGER IF EXISTS identity_after_insert`) no longer creates identities implicitly.
- Resolve Locks and filing admission from the current Home Tree record. A Handle can keep the issuing tree's number after a refile.

## Change history

- `2026-12-19` — **zt 0.82.0**: P2-D1 adds the transactional Handle-alias flag, indexed lookup and parity check.

- `2026-12-10` — Added appearance to station reads and dump v3. The dump reconstruction fixture restores both kinds of binding and unused styles.

- `2026-12-09` — Installed the style tables under coordinate generation 3 and Writer Epoch 3. Coordinate dumps use format version 2.

- `2026-12-08` — GUI performance redesign (`src/connection.rs`): added `tree_coordinates_with_shape` so `App::tree_raw` reuses one loaded `TreeShape` between coordinate projection and connection summaries, and added `card_places_lightweight` for `/api/card?places=1` (walks each occurrence's parent chain via `coord::coordinate_path` without loading a full `TreeShape`).

- `2026-12-08` — Coordinate previews check deferred constraints. Filing pointer updates compare the prior pointer and include moved Filings in the Lock check.

- 2026-12-08 — P06 captures Coordinate data at the Card Snapshot's revision and remaps `place:` destinations in Portable Markdown, including reference definitions (`src/export.rs`).
- 2026-12-08 — P04 uses the existing Tree-scoped child and endpoint indexes for placement and incident-connection lookups.
- 2026-12-08 — Filing changes use Home Tree records and the Lock gates for filing and literal Link rewrites. Secondary splices in Topic and Literature trees refuse unauthorized changes to filing.
- 2026-11-28: First-Class Multi-Coordinate Cards (`docs/multi-coordinate-cards-proposal.md`, `P1`–`P5`): Schema v2 (`coordinates_schema_version = "2"`, Writer Epoch 2, `PRAGMA foreign_keys = ON`), commit-enforced `filing_coord_id` floor, sparse `slot` preservation, atomic v1 → v2 migration with indexed bulk materialization (~10s on a 62,322-Card copy of `D:\zt`), `MC1` `+k` retirement, `MC3` Literature admission, `MC4` `model`/`term` splice guard & Secondary-Coordinate link refusal, 9 new Coordinate MCP tools, Locks v2 dual `OLD`/`NEW` triggers & per-`coord_id` drift review, GUI `coord_id` keying & `×N` badges, unified Session Coordinate verbs, Dump v2 & Portable v4.
- 2026-11-26: zt 0.70.0, free Connection trees (`docs/connection-trees-free-proposal.md`).
- 2026-11-24: zt 0.65.0–0.68.0, initial Multi-tree coordinates Phases 1–4.
- 2026-12-11: **Literature-Attached Connection Subtrees** (`docs/literature-connection-subtrees-proposal.en.md`, schema v5): `Handle` & `Coordinate` grammar extended with attached subtree handles (`<citation_key>~<n>`, `<key>~<n>#<m>`, `<key>~<n>/<k>`); `trees` adds `attached_tree_id`, `subtree_num`, `next_subtree_seq`; atomic per-book subtree allocation; Citation-key rename & Literature refile cascade across attached subtree handles while keeping `~` handles permanent; lock triggers & `tree_lock` member validation across both standalone and attached handles; parent book delete / `--keep-root` refusal while any attached subtree exists (`tests/literature_subtrees.rs`).
- 2026-12-11: **Literature Subtree Highlighting & Station Lag Fix** (`docs/literature-subtree-highlighting-lag-proposal.en.md`): replaced the N-hop `coord::coordinate_path` loop in `src/coord.rs` with a single `WITH RECURSIVE ancestors` CTE preserving all 5 integrity checks (cycle, missing parent, cross-tree parent, non-root chain end, missing parent slot); added `"edge": row.edge.id()` to `connection::card_places_lightweight_with_styles` (`src/connection.rs`).
- 2026-12-11: **MC3 admits a book's own subtree Cards** (zt 0.78.0): `check_admission` and `check_literature_survivors` in `src/connection.rs` call `literature_owns`, so a Card filed in `<key>~k` may take Secondary Coordinates in `<key>` (`tests/literature_subtrees.rs::mc3_a_book_admits_repeated_coordinates_of_its_own_subtree_cards_only`).
- `2026-12-15`: **Connection/Coordinate batching in `apply_batch`**: `src/connection.rs` adds `connection::apply_batch_tx` and `BatchCoordResult` to execute `create_connection_card`, `move_placement`, `move_coordinate`, `reorder_coordinates`, and `detach_coordinate` inside a single `apply_batch` transaction (sharing `link_index::Changes` and omitting per-op `coordinates` arrays when `in_batch == true`); `station_in` resolves Connection Handles (`coord::is_handle`) via `card_handles JOIN card_identity` so `@@client_ref` parent->child chaining works inside Connection batches (`tests/structural_batch.rs`).
- `2026-12-15`: **Grouped `list_connection_trees` & Slim GUI Projections (`docs/gui-style-and-literature-lag-redesign.en.md`)**: replaced the N+1 SQL loop in `connection::list_trees` with one grouped CTE SQL query (separate `coord_counts`/`edge_counts` CTEs, live root text parsing for raw-SQL recovery, and `content_revision` stamp); added `connection::tree_coordinates_for_gui` omitting GUI-only `placement_id`/`exits` aliases and avoiding full foreign `TreeShape` loads for single-mount Topic/Literature hosts while keeping MCP `projections`/`get_tree_coordinates` unchanged.
