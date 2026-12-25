# Unified Attached Connection Subtrees Across Literature, Topic (Idea), and Connection Trees — Proposal & Implementation Design

Owner: Xingtong Chen  
Baseline: `E:\zet` (commit `21c925e9`, `zt 0.82.0`, coordinate schema `5`, writer epoch `5`)  
Chinese Version: [unified-attached-subtrees-proposal.zh.md](unified-attached-subtrees-proposal.zh.md)  
Integrated Performance Redesign: [gui-concurrent-write-lag-redesign.en.md](gui-concurrent-write-lag-redesign.en.md) · [gui-concurrent-write-lag-redesign.zh.md](gui-concurrent-write-lag-redesign.zh.md)  
Builds On: [literature-connection-subtrees-proposal.en.md](literature-connection-subtrees-proposal.en.md), [multi-coordinate-cards-proposal.md](multi-coordinate-cards-proposal.md), [connection-trees-free-proposal.md](connection-trees-free-proposal.md)

---

## Executive Summary

ZET v5 (`zt 0.82.0`) allows **Literature trees** (`Hart1995`) to host arbitrarily many attached Connection subtrees (`Hart1995~1`, `Hart1995~2`, ...), giving readers multiple comprehension views anchored directly to a book. However, **Topic (Idea) trees** (`0`, `1`, `12`) and **standalone Connection trees** (`~4`) are currently excluded by a Literature-only `CHECK` constraint, Literature-only attachment triggers, a `split_once('~')` Handle parser, and Literature-specific GUI state (`literatureBook` / `literatureContext`).

This document defines the unified extension that gives **all three top-level tree kinds — Literature, Topic (Idea), and standalone Connection — the exact same attached Connection subtree schema, address grammar, lifecycle rules, and GUI experience**, delivered in a **single combined v5 → v6 schema migration inside Milestone M6** of the concurrent-write GUI performance redesign ([gui-concurrent-write-lag-redesign.en.md](gui-concurrent-write-lag-redesign.en.md)):

1. **Strict 1-Level Top-Level Attachment (`attached_tree_id IS NULL`):** Any top-level tree — Literature (`Hart1995`), Topic/Idea (`0`, `1`, `12`), or standalone Connection (`~4`) — can host arbitrarily many attached Connection subtrees (`Hart1995~k`, `0~k`, `1~k`, `~4~k`, with native Handles `<parent>~<k>#<m>`). Attached subtrees themselves cannot host nested subtrees (`~4~1~2`, `1~1~2`, `Hart1995~1~2` rejected), guaranteeing a cycle-free 1-level hierarchy and uniform UX.
2. **Unified Backend Storage (`trees` v6):** Zero new tables and zero new API route families. Reuses `attached_tree_id`, `subtree_num`, and `next_subtree_seq` on `trees`, generalizes the `CHECK` constraint and attachment triggers from `role = 'literature'` to `attached_tree_id IS NULL`, and combines the v5 → v6 rebuild with M6's `trees.tree_rev` column so `trees` is rebuilt **only once**.
3. **Unified GUI Experience (`parentTreeContext()`):** Replaces Literature-only context and `state.conn`-as-child conflations with one UUID-based `parentTreeContext()`. All three top-level tree views share the same **Subtree Switcher** (`[Topic 1] [~1 ...] [+]`, `[Book Hart1995] [~1 ...] [+]`, `[Connection ~4] [~1 ...] [+]`), quick **Add to subtree… / New subtree** flows, **Cabinet nested drawers + `N sub` pills** (with cross-workspace children visible in their own Workspace's Connection drawer), and deletion fallback.
4. **Performance-First Integration & Pruned Scope:** Decouples the Subtree Switcher and Cabinet counts from brittle global revision lockstep using one lean `connection_list_writes` metadata counter, keeps `GET /api/tree?view=stations` lean (zero eager `elsewhere`/`crossings` fan-out), keeps Portable v4 single-tree export, and fixes verified P0/P1 defects uncovered during our two-round audit with **Astra (`gpt-6.3-astra`, high effort)**.

---

## 1. Depth Policy & Unified Address Grammar

### 1.1 Strict One-Level Attachment Invariant

> **A tree may host attached Connection subtrees if and only if `attached_tree_id IS NULL`.**

| Parent Role | Parent `public_key` | Parent Root Card | Child Root (`public_key`) | Child Nav Root | Child Native Handle |
|---|---|---|---|---|---|
| Literature | `Hart1995` | `Hart1995` | `Hart1995~1` | `Hart1995~1/0` | `Hart1995~1#4` |
| Topic (Idea) | `0` | `0/0` | `0~1` | `0~1/0` | `0~1#4` |
| Topic (Idea) | `12` | `12/0` | `12~1` | `12~1/0` | `12~1#4` |
| Standalone Connection | `~4` | `~4` | `~4~1` | `~4~1/0` | `~4~1#4` |

- **Why strict 1-level (no recursive `~4~1~2`):** Relationships between two attached subtrees are already represented cleanly via mounted root portals, shared Cards, and `coordinate_edges`. Strict 1-level attachment mathematically precludes attachment cycles (distinct from valid bidirectional Card mounts in the coordinate graph), keeps the Subtree Switcher and Cabinet indentation flat and uniform across all three zones, keeps Handle syntax bounded, and preserves simple parent-first ordering (`ORDER BY attached_tree_id IS NOT NULL`).
- **Topic `0` is valid:** Verified in `src/archive.rs:1142–1144, 1492–1536` and `src/coord.rs:279–286` (`display_num >= 0`). Thus `0`, `0/0`, `0~1`, and `0~1#4` are valid; `~0` and `~0~1` remain invalid. Never use JS/SQL truthiness checks on Topic keys.

### 1.2 Exact Non-Recursive Grammar (Rust & JavaScript)

```text
positive       = [1-9][0-9]*
topic          = "0" | positive
citation       = validated existing Citation key (excl. Windows reserved stems)
standalone     = "~" positive
parent         = citation | topic | standalone
connection     = standalone | parent "~" positive
handle         = connection [ "#" positive ]
coordinate     = connection "/" ( "0" | regular_path )
regular_path   = positive ( "|" (positive | [a-z]+) )*
```

- **Rust `Handle::parse` (`src/coord.rs:104–114`):** Currently uses `tree_key.split_once('~')`, which fails on `~4~1` (returning `("", "4~1")`). Replace with `rsplit_once('~')` plus a **non-recursive** prefix validator:
  ```rust
  let (prefix, number) = tree_key.rsplit_once('~')?;
  handle_number(number)?; // positive decimal <= i64::MAX
  if prefix.is_empty() {
      // Standalone Connection (~4)
  } else if let Some(n) = prefix.strip_prefix('~') {
      handle_number(n)?; // Attached to standalone Connection (~4~1)
  } else if crate::valid_topic_id(prefix) {
      prefix.parse::<i64>().ok()?; // Attached to Topic (0~1, 12~1)
  } else {
      crate::literature::validate_citation_key(prefix).ok()?; // Attached to Literature (Hart1995~1)
  }
  ```
  Never validate `prefix` by calling `Handle::parse` recursively (that would silently admit `~4~1~2`). Reject `~`, `~0`, `~01`, `00~1`, `01~1`, `~0~1`, `1~0`, `1~~1`, `1/2~1`, `1~1~2`, `~4~1~2`, `Hart1995~1~2`, `~4#1~1`, `1~1#0`, `1~1#4/1`, `CON~1`, and `[[1~1/2]]` citations (station paths remain non-citable).
- **JavaScript grammar fix (`src/gui/connections.js:225–246`, `src/gui/portable-rules.js:412–429`):**
  Astra verified that BOTH existing JS modules use `(?:\|[a-z]+)*` for the coordinate path tail, which already rejects valid Direct-after-Side navigation paths like `~4/2|a|1` and `Hart1995~1/2|a|1`! Update both to:
  ```javascript
  const CONNECTION_ADDRESS =
    /^(?<handle>(?:(?<key>[A-Za-z][A-Za-z0-9_-]{0,127})|(?<topic>0|[1-9]\d*)|~(?<parent>[1-9]\d*))?~(?<tree>[1-9]\d*))(?:#(?<card>[1-9]\d*)|\/(?<path>0|[1-9]\d*(?:\|(?:[1-9]\d*|[a-z]+))*))?$/;
  ```
  Retain `BigInt` `MAX_I64` validation strictly inside `connectionAddress()`, and keep ordinary numeric `subtree_num` sorting/display in `app.js`.
- **SQL ASCII range safety (verified in SQLite):** `[1/, 10)` excludes `1~1` (`~` = 126 > `0` = 48); `[0/, 00)` excludes `0~1`; `[~4#, ~4$)` excludes `~4~1#4` (`~` = 126 > `$` = 36); `[1~1#, 1~1$)` isolates `1~1#4` from `1~10#4`.
- **Standalone Connection allocator fix (`src/connection.rs:1215–1239`):** Narrow the `card_handles` recovery scan from `handle GLOB '~[0-9]*' AND instr(handle, '#') = 0` (which matches `~4~1`!) to `local_seq = 0 AND handle GLOB '~[1-9]*' AND substr(handle, 2) NOT GLOB '*[^0-9]*'`.
- **Additional verified address-classifier fixes:**
  - `src/coord.rs:588–603` (tighten retired-Topic negative leading-tilde check to numeric Topic root) and `src/coord.rs:2340` (`secondary_coordinate_at`: replace leading-tilde check with Connection-coordinate check).
  - `tools/zt-digest/src/audit.rs:266–289`: replace `target.starts_with('~')` with Connection-Handle-aware check (`contains('~')`) so promoted `Hart1995~1#4` and `1~1#4` aliases are resolved. (Verified: `tools/zt-check/src/text.rs:146–147`, `scope.rs`, and the rest of `zt-digest` already exclude `~` anywhere.)

---

## 2. Schema v6, Combined Migration, Lifecycle & Locks

### 2.1 Unified `trees` v6 Schema (Combined With Performance Redesign M6)

Bump `SCHEMA_VERSION` (`5 → 6`) and `WRITER_EPOCH` (`5 → 6`) **once** in M6, adding `tree_rev` alongside generalized attachment:

| Role | `display_num` | `attached_tree_id` | `subtree_num` | `next_subtree_seq` | `tree_rev` |
|---|---:|---|---:|---:|---:|
| Literature | `NULL` | `NULL` | `NULL` | `≥ 1` | `≥ 0` |
| Topic (Idea) | `≥ 0` (integer) | `NULL` | `NULL` | `≥ 1` | `≥ 0` |
| Standalone Connection | `≥ 1` (integer) | `NULL` | `NULL` | `≥ 1` | `≥ 0` |
| Attached Connection | `NULL` | Parent `tree_id` | `≥ 1` (integer) | `1` | `≥ 0` |

- **Lean attachment triggers (`src/coord.rs:450–475`):**
  - `trees_attachment_insert` (`BEFORE INSERT`): require `NEW.attached_tree_id <> NEW.tree_id` and `EXISTS (SELECT 1 FROM trees WHERE tree_id = NEW.attached_tree_id AND attached_tree_id IS NULL)`.
  - `trees_attachment_update` (`BEFORE UPDATE`): forbid changing `tree_id`, `role`, `attached_tree_id`, `subtree_num`, forbid changing `public_key` when `OLD.role <> 'literature'`, and require monotonic `next_subtree_seq >= OLD.next_subtree_seq` and `tree_rev >= OLD.tree_rev`.
- **Two critical P0 migration & dump fixes caught by Astra:**
  1. **Startup writer-epoch registration (`src/archive.rs:62–68`):** Must add `Some("5") => coord::register_writer_epoch(&conn, 5)?` so a v6 binary can open and migrate a fenced v5 archive during startup!
  2. **Dump parent-first ordering (`src/coord.rs:3374`):** Currently `SELECT * FROM trees ORDER BY role <> 'literature', role, public_key`, which puts `0~1` and `1~1` *before* `0` and `1`, breaking replay with attachment triggers enabled! Fix to `ORDER BY attached_tree_id IS NOT NULL, role, public_key, tree_id`.
- **Compatibility guard:** Keep `has_tree_attachment_columns()` (`coord.rs:1517–1529`, `connection.rs:4043–4062`) checking strictly the 3 attachment columns; query `(tree_id, tree_rev)` independently so v5 read-only/legacy checks never break.
- **Persistent metadata additions (only 2 scalar counters):** `tree_revision_writes` and `connection_list_writes` in `metadata`.

### 2.2 Creation, Seeding, Locks, Deletion, MC3 Reanchoring & Scope

- **Parent resolution (`src/connection.rs:1242–1254`):** Replace the Literature-only predicate with `tree.filter(|tree| tree.attached_tree_id.is_none())`. Accept exact top-level `public_key` (`"Hart1995"`, `"0"`, `"1"`, `"~4"`) or top-level `tree_id` UUID (UUID precedence preserved); reject empty/whitespace strings, Card paths (`"1/0"`, `"1/2"`, `"~4#1"`), and attached child keys/UUIDs (`"1~1"`, `"~4~1"`). Do **not** use `coord::resolve_tree` (numeric shorthand `"1"` would ambiguously alias `~1` instead of Topic `1`!). Update MCP tool descriptions/schemas at `src/mcp.rs:1855–1936`.
- **Lock independence (`src/coord_lock.rs:104–141`):**
  - `coord_lock_tree_change` seals `(tree_id, role, workspace, public_key, display_num, root_card_id, purpose, next_local_seq, created_at, attached_tree_id, subtree_num)` and leaves **both `next_subtree_seq` and `tree_rev` outside the sealed column list** (verified in SQLite: advancing either counter succeeds on a locked parent while any sealed-column or mixed update is refused).
  - `coord_lock_native_insert` (`GLOB '*~*#*'`) and `coord_lock_native_move_in` already enforce Locks identically on `1~1#4` and `~4~1#4`.
  - Attachment creates no implicit pin and never inherits Lock state.
- **Deletion & `--keep-root`:**
  - Full parent deletion (`zt del --at Hart1995`, `zt del --at 1/0`, `zt del --at ~4`) **refuses consistently across all three roles** while any attached subtree exists (removing the `card.is_lit` check at `src/archive.rs:3017–3019` and `TreeRole::Literature` check at `src/coord.rs:1615–1639`), listing blocking children in preview and rechecking at apply time.
  - `--keep-root` (already supported for all three root roles in CLI) preserves parent `tree_id`, root Coordinate, attached children, and `next_subtree_seq`.
  - **P0 MC3 Reanchoring Defect Fixed (`src/coord.rs:2769–2823, 3027–3040`):** `connection.rs:683–706` (`literature_owns`) lets a Literature book mount Cards filed in its own attached subtrees (`Hart1995~1`). When `Hart1995~1` is deleted, automatic reanchoring into an unrelated Connection tree can violate `literature_owns`. Reuse `literature_owns` during automatic reanchoring: choose an admissible surviving Connection host deterministically, or refuse with an explicit refile/unplace instruction. Also fix `coord.rs:3226–3247` to locate the home station by current Filing Home rather than issuing Handle prefix.
- **Workspace & MCP Scope (`src/scope.rs`):** Cross-workspace attachment remains allowed for all three parent roles (`Access::ensure_writable(child.workspace)`). `zt mcp --scope literature` continues to allow reads and refuse all writes to any attached subtree regardless of parent role.
- **Concise `coord::check` (`src/coord.rs:1179–1226`):** Verify cross-row invariants not covered by SQL `CHECK`: referenced parent exists and has `attached_tree_id IS NULL`, `parent.next_subtree_seq > MAX(subtree_num)`, root Handle matches `(card_id, origin_tree_id, local_seq = 0)` **and its final ordinal equals `subtree_num`** (catching `public_key = 1~8` vs `subtree_num = 1`), and `literature_owns` admission holds.

---

## 3. Unified GUI Design (`src/gui/app.js`, `connections.js`, `app.css`, `portable-rules.js`)

### 3.1 Role-Neutral `parentTreeContext()` (Eliminating `state.conn` Conflation)

Keep `state.conn` strictly for Connection station rendering/tools, and introduce one UUID-based family anchor:

```javascript
function parentTreeContext() {
  const host = state.conn?.tree ?? state.tree;
  if (!host?.tree_id) return null;
  const parentId = host.attached_tree_id ?? host.tree_id;
  const parent = treeSummaryByUuid(parentId);
  return {
    id: parentId,
    key: parent?.tree ?? (host.attached_tree_id ? host.attached_to : host.tree),
    role: parent?.kind ?? parent?.role ?? (host.attached_tree_id ? CONN.roleOf(host.attached_to) : host.role),
    root: parent?.root ?? (parent?.kind === 'topic' ? `${parent.tree}/0` : host.attached_to),
    hostId: host.tree_id,
    isAttached: host.attached_tree_id != null,
  };
}
```

Every place in `app.js` that previously assumed `Boolean(state.conn)` meant "child subtree" is updated to use `parentTreeContext()`:
- Switcher visibility (`app.js:3279`): use `isAttached` explicitly (so a standalone Connection `~4` with 0 children stays clean with no empty tab row, while `~4` with children shows `[Connection ~4] [~1 ...] [+]`).
- Active tab (`3281`): use `hostId` explicitly.
- Card subtree menu (`3444–3447`): remove unconditional `state.conn` exclusion; read places from both `state.homeExtras?.places` and `state.conn?.places` (`2243–2251`), passing `card_id` to `place_card`; capture child `workspace` when opening the creation dialog (`3046–3051`).
- Tree ▾ menu (`5304–5310`, `12508–12533`): expose uniformly on Topic, Literature, and Connection hosts; offer `New subtree` only on top-level hosts (`!isAttached`). Fix empty-tree delete heuristic (`3466`) to check authoritative `total_coordinates === 1 && connections === 0`.
- Breadcrumb & coordinate abbreviation (`5103–5134`, `5672–5676`): replace `indexOf('~')` / `split('~')[0]` with UUID parent resolution.
- Deletion fallback (`3471–3478`, `4192–4200`): deleting active `~4~1` returns to `~4`; deleting `1~1` returns to `1/0`; deleting `Hart1995~1` returns to `Hart1995`; deleting a sibling stays in place.

### 3.2 Cabinet, Desk, Crossings & Portable v4

- **Cabinet & Desk (`app.js:3519–3542, 4938–5041, 5410–5510`):**
  - **Same-workspace parent & child:** Nest child rows (`~1`, `~2`, ...) under their parent drawer in **all three zones** (Topic zone, Literature zone, and standalone Connection zone), using the shared `subdrawers()` helper and `N sub` count pill (counting all readable children across both Workspaces).
  - **Cross-workspace child:** Fix `app.js:3522` (`&& !t.attached_tree_id` previously hid cross-workspace children!) so an attached subtree whose parent belongs to the other Workspace appears as a flat row in its own Workspace's Connection drawer (never synthesizing a foreign-parent group). Include parent title/attachment changes in `syncConnectionDrawers` / `renderRail` / `renderDesk` signatures.
- **Crossings (Lean Performance Policy):**
  - **Literature and Topic Maps** keep full Crossings + Source filter (`All crossings` or any attached child `~1, ~2, ...`), fixing repeated-occurrence exits.
  - **Connection station views (`GET /api/tree?view=stations`) stay lean with ZERO eager `elsewhere`/`crossings` in M6**, preventing foreign-shape fan-out lag (`projections_for_gui`) on Connection trees. Connection trees already show `places` badges (`×2`, `×3`), `coordinate_edges`, and the Subtree Switcher.
- **Portable v4 (`src/export.rs`, `src/gui/portable-rules.js`):** Keep single-tree v4 (`export::folder_name` already preserves `~`); resolve promoted native Handles via canonical Card + current Filing Home before selecting export tree (`export.rs:77–84`); update `portable-rules.js` grammar (`412–429`), `nearestAncestor` (`700–721`), and `linkFacts` (`1175–1190`, rejecting station paths like `B~1/2` as Handle hints); hide switcher in `PORTABLE` mode.

---

## 4. Integration With M5–M8 Concurrent-Write Performance Redesign

This feature is woven directly into [gui-concurrent-write-lag-redesign.en.md](gui-concurrent-write-lag-redesign.en.md) with zero duplicated work:

1. **Combined v5 → v6 Migration in M6:** Adds `trees.tree_rev` + generalized top-level attachment constraints/triggers in one single `trees` table rebuild (`SCHEMA_VERSION = 6`, `WRITER_EPOCH = 6`, epoch-5 startup registration).
2. **Selective Listing Invalidation (`connection_list_writes`):** `ConnListCache` keys on `(archive_id, reset_gen, connection_list_writes)` instead of global `content_revision`. Ordinary unmounted Literature/Topic Card edits do **not** bump `connection_list_writes`, keeping `list_connection_trees` warm and the Subtree Switcher flicker-free.
3. **Eliminating the Global Revision Gate in `app.js:3134–3154`:** Replace `(state.connTreesContentRevision ?? state.connTreesRevision) === book.revision` with `state.connListing` keyed by `(archiveId, resetGen, connectionListWrites)`. During a same-generation background listing refresh, the last complete listing remains visible and `+ New subtree` stays interactive (disabled only on incomplete boot, archive reset, or deleted parent; server validates authoritatively on submit).
4. **Minimal Scoped Reader↔Map Coherence:** Validate `(reset_gen, card_id, host_tree_id, host_tree_rev)` (plus `coord_id` on stations, reading `host_tree_rev` from the Card's `places` projection so foreign mounts stay exact). Render Reader immediately; reconcile Map at most once if moved.
5. **Search, Distant, Ask & Sky Alignment (M7–M8):** `SearchShard` keys by Filing `tree_id` UUID (honestly noting unaffected shards stay warm while `tree_rev` also tracks cross-tree projection dependencies); M7/M8 fix `src/entry.rs` (`1568, 2430, 3600, 3812`) to resolve Filing Home rather than issuing Handle prefix; `Sky` derives roots from `trees.root_card_id` without adding artificial attachment edges.

---

## 5. Refuted Over-Designs & Over-Defending Decisions (Converged With Astra)

Every over-design or over-defending mechanism raised during review was explicitly challenged and pruned (all five accepted by Astra):

1. **Refuted — Recursive multi-level subtrees (`~4~1~2`):** Unneeded; strict 1-level top-level attachment prevents cycles and keeps UI/dump/grammar simple.
2. **Refuted — Extra defensive SQLite triggers (`BEFORE INSERT` anti-`INSERT OR REPLACE`, `parent.next_subtree_seq > NEW.subtree_num` in insert trigger, `typeof(next_local_seq)`):** No `INSERT OR REPLACE INTO trees` writer exists in `zt`, and putting counter bounds in insert triggers makes fixtures brittle; `coord::check` already enforces counter and ordinal consistency.
3. **Refuted — `BigInt` suffix parsing/sorting across `app.js` for `> 2^53` subtrees on one tree:** Keep `BigInt` only inside `CONNECTION_ADDRESS` grammar validation (`MAX_I64`); keep ordinary numeric `subtree_num` sorting/display in UI.
4. **Refuted — Eager `elsewhere` & `crossings` inside `GET /api/tree?view=stations` in M6:** Would trigger `projections_for_gui` fan-out across huge overlapping trees and re-introduce lag into Connection views.
5. **Refuted — Dual `usableListing()`/`currentListing()` gate flicker-disabling `+ New subtree` + 9-field Reader↔Map coherence tuple + Portable v5 multi-tree bundle:** Replaced by single `(archiveId, resetGen, connectionListWrites)` listing state, minimal `(reset_gen, card_id, host_tree_id, host_tree_rev[, coord_id])` check, and single-tree Portable v4.

---

## 6. Verification & Regression Plan (Merged Into M6–M8)

1. **Parameterized 3-role lifecycle suite (`Hart1995`, `0`, `1`, `12`, `~4`):** Creation by key and UUID, ordinal ordering (`~1..~12`), rejection of nested attachment (`1~1~1`, `~4~1~1`, child UUID), Topic `0` (`0~1`, `0/0`), native Handles (`P~1#1`), Direct-after-Side paths (`P~1/2|a|1`), refiling/promotion Handle permanence, full parent delete refusal + apply-time recheck, `--keep-root` preservation, MC3 automatic reanchor enforcement, and Literature rename stability.
2. **Schema v6 migration, Locks & Dump:** Direct upgrades from v2/v3/v4/v5 (verifying epoch-5 startup registration), locked-parent `next_subtree_seq` + `tree_rev` updates vs. sealed-column refusal, `coord_lock_native_insert`/`move_in` on `1~1#4` and `~4~1#4`, parent-first dump replay with attachment triggers enabled, and `coord::check` root-Handle ordinal agreement.
3. **GUI & Concurrency gates:** Standalone Connection with 0 vs. ≥1 children, foreign Card mounted inside `~4~1` keeping switcher on `~4`, cross-workspace child visibility in Cabinet, delete fallback across all 3 roles, `zt-digest/src/audit.rs` promoted alias resolution, and **zero switcher disappearance / zero unrelated `ConnListCache` rebuilds / zero HTTP 400 revision-chasing errors** under continuous concurrent writes at 168k and 500k Cards.
