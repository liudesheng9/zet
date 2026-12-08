# ZET Elaborated Architecture & Algorithm Design (Combined Edition)

Owner: Xingtong Chen  
Baseline: `E:\zet` (`0.71.0`, commit `cbd3c82e` working tree)  
Vocabulary: `CONTEXT.md` (domain) · `codebase-design` (`module`, `interface`, `implementation`, `depth`, `seam`, `adapter`, `leverage`, `locality`, `deletion test`)

---

## Executive Summary

Across eight `gpt-6.2-sol` (`high` effort) read-only explorations, four `gpt-6.2-astra` (`high` effort) subsystem engineering designers, and three `gpt-6.2-astra` cross-module consistency & parity audits, two root architectural causes explain almost every high-severity defect and maintenance bottleneck in ZET:

1. **Split transaction seams & pre-transaction decisions.** Authoring and structural operations frequently plan or check `WriteScope`, `Lock`s, or target existence *outside* the SQLite write transaction or before final Card metadata and implicit rewrites are known, while `src/main.rs` exposes ~20 crate-root storage helpers used alongside `ops.rs`.
2. **Conflating Card identity, Filing Coordinate, Home, and citation spelling.** Schema v2 already separates `card_identity` (`card_id`, `owner_workspace`, `filing_coord_id`) from `coordinates` and citation addresses (`Location`, `Citation key`, permanent `Handle` `~n#k`), yet multiple Lock, Model, Hub, Entry, GUI, and `zt-digest` callers still infer Home (`the Tree record containing a live Card's Filing Coordinate`) or membership from address prefixes or literal strings.

This elaborated design specifies the exact **types, SQL statements, state machines, algorithms, and module seams** for seven deepening proposals (`P01`–`P07`), with all identified overdesign and overdefending pruned out.

```mermaid
flowchart LR
    subgraph Before["Current Friction"]
        CLI["CLI / Session / GUI / MCP"] -->|bypass or pre-tx plan| ROOT["main.rs crate::* kernel"]
        CLI --> OPS["ops.rs / tree_ops.rs"]
        OPS -->|reverse dep| MCP["mcp.rs helpers"]
        OPS --> ROOT
        READ["read / model / hub / entry"] -->|prefix & literal joins| DB[("SQLite + Schema v2")]
        DIG["zt-digest (ledger / compiler)"] -->|ad-hoc regex & free_side| MCP
        DIG -->|string-scraped checks| CHK0["zt-check CLI/in-proc"]
    end
```

```mermaid
flowchart LR
    subgraph After["Deepened Architecture"]
        AD["Adapters: CLI · Session · GUI · MCP"] -->|shared invariant seam| OPS2["ops.rs + tree_ops.rs (*_tx → Applied)"]
        OPS2 --> ARCH["archive module (SQLite · edit_lock · mapping/delete · boot migrations)"]
        READ2["read::resolve + scoped fact readers"] --> ARCH
        DIG2["zt-digest"] -->|relative destination via MCP| AD
        DIG2 -->|in-process Run & scanner| CHK["zt-check::text / check::Run / core"]
    end
```

---

## Part I · Elaborated Subsystem Designs & Updated Algorithms

### P01 · Unified In-Transaction Card Authoring, Structural Seam & `archive` Kernel

#### 1.1 Exact `src/archive.rs` and `src/ops.rs` Extraction
- **Move from `src/main.rs` → `src/archive.rs`**:
  - Filesystem & diagnostic paths: `db_path`, `log_path`, `edit_lock_path`, `edit_guard_path`, `log_event`.
  - Schema & startup migrations (`1478–2352`): `initialize_database` through `ensure_markdown_cards`, `cards_table`, `math_form_values`, `CardIdentityRow`, `card_identity_rows`, `card_title_meta`, `CARD_FORMAT`.
  - Connection, card & address kernel (`2727–3255`, `3324–3405`): `Counts` through `bump_next_topic_id` (`open_db`, `Card`, `LinkLifecycle`, address grammar/arithmetic, loaders, `CARD_TEXT_READS` test counter, Topic allocator, `insert_literature_card_tx`), plus **adding** `open_existing_db` in `src/archive.rs`.
  - Edit-lock subsystem (`3408–3799`): `EDIT_LOCK_MARKER` through `acquire_edit_lock` (`EditConflict`, `EditLockError`, `EditBusy`, `EditLock`, `StaleLock`).
  - Shared mutation writers (`3942–3981`, `4034–4339`, `4401–4878`, `4890–5037`, `5088–5270`): `update_literature_text`, `citation_rename_mapping` through `replace_link_locations`, `DeleteResult` through `keep_root_verification_lines`, `apply_delete_plan` through `apply_delete_all_plan` (excluding stdout helper `print_move_verification`), `side_compaction_mapping` through `filing_link_mapping`, `MovePlan` through `count_rewritten_links`.
- **Keep in `src/main.rs`**: `Config`, `require_service_up`, daemon/heartbeat lifecycle, `cmd_*`, `dump_view`, argument parsing, editor invocation, `shell_*`, stdout printers (`print_*`, `read_confirmation`), CLI tests.
- **Break `mcp.rs` reverse dependencies**: Move `write_card_as`, `insert_request`, `successor_kind`, `successor_part_type`, `canonical_write_args`, and shared scalar/enum parsers (`optional_bool`, `string_arg`, `literature_type_arg`, `optional_string`, `title_arg`, `optional_workspace`, `requested_workspace`, `optional_card_type`, `optional_term`, `term_for_type`, `optional_form`, `optional_facet`, `optional_emphasis`) from `src/mcp.rs` → `src/ops.rs`. Pass `edit_patience: Duration` explicitly into `batch::apply_as` instead of calling `mcp::edit_patience()` (`src/batch.rs:794`).
- **Lock & transaction ordering invariant**:
  1. Outer writers acquire `edit_lock` → open connection → `BEGIN IMMEDIATE`.
  2. Whole-archive delete (`src/main.rs:4341`) retains `edit_lock → session_registration_lock → prune/check active Sessions → confirmation → write tx/commit → release registration → release edit_lock`.
  3. Interactive `$EDITOR` paths (Session and CLI `shell_edit` at `src/main.rs:3885`) release any preflight guard **before** launching the external editor, then reacquire `edit_lock` and re-verify `Visit`/Card identity and `base` inside the save transaction (never holding SQLite's writer slot across user editing).
  4. Any `*_tx` / `*_into` function takes `&Connection` (accepting `&Transaction` / `&Savepoint`), acquires **no** filesystem lock, starts/commits **no** transaction, and publishes **no** connection grants. Callers already holding `edit_lock` + `tx` call `*_tx` directly without self-deadlock.
  5. Update the boot-order test (`src/tree_lock.rs:5529`, keeping CLI dispatch assertions at `:5583` on `src/main.rs`) and database opener test (`src/tree_lock.rs:6548`, updating its opener exemption at `:6530`) for `src/archive.rs`.

#### 1.2 Converged `*_tx` → `Applied` → Rollback/Commit & Deterministic `plan_hash`
```rust
pub(crate) type CardId = String;

pub(crate) struct Write<'a> {
    pub root: &'a Path,
    pub access: Access,
    pub tool: &'static str,
    pub scope: &'a WriteScope,
    pub made_here: &'a BTreeSet<CardId>,
}

pub(crate) struct Applied {
    pub address: String,
    pub mapping: BTreeMap<String, String>, // filing projection
    pub deleted: BTreeSet<String>,
    pub created: Option<String>,
    pub rewritten: usize,
    pub breaks: Vec<(String, String)>,
    pub lines: Vec<String>,
    pub accepted: gate::Accepted,
    pub confirmation: Option<String>,
    pub surviving_parent: Option<String>,
    pub delete_state_hash: Option<String>,
    pub changed: bool,
    pub changed_live_sources: Vec<(CardId, String)>, // surviving changed sources for resync/fingerprint
    pub retired_ids: Vec<CardId>,                    // recorded before DELETE FROM cards
}
```
- **Convergence**: Route `ops::{delete_reviewed, move_card, insert_card_with_term, tree_tool}` through `tree_ops::{delete_tx, move_tx, insert_tx, apply_tx}` inside one private `ops` transaction owner (`BEGIN IMMEDIATE` under `edit_lock`). Single `move_card` accepts `to` or `before`; Batch `move_card` accepts `after`, `side_of`, or `before`; both yield `place::Target` for `move_tx`.
- **Pre-delete evidence & response shapes**: In `delete_tx`, resolve `at`, build `DeletePlan`, capture `confirmation` (root address for tree root, `"delete"` for subtree), verification lines, retired IDs, and pre-delete `coord::delete_state` (including explicit kept-root host case) **before** mutating rows. Compute `surviving_parent` from the original parent and test existence **after** compaction. Ordinary `delete_reviewed` returns `{ deleted: deleted.len(), moved, address: surviving_parent }`; `tree_tool` returns `{ address, moved, deleted, link_macros_rewritten }`.
- **Scoped confirmation rule**:
  - For the converged address-based tools (`delete_reviewed`, `move_card`, `insert_card_with_term`, `tree_tool`), compute `plan_hash` as lowercase hex SHA-256 of canonical sorted JSON over `{ v: 1, archive, revision, tool, request (CRLF→LF, no transport/hash fields), word, address, parent, moved, deleted, created_at, rewritten, breaks, delete_state }`.
  - **Crucial invariant**: `plan_hash` never hashes UI presentation `lines` or newly allocated preview UUIDs (`coord::new_uuid()` pending parents or new `card_id`s), so repeated previews produce identical hashes.
  - Confirmation word must match; word-only confirmation remains accepted for compatibility (`tests/self_sufficient_models.rs:443`, `tests/tree_tools.rs:49`, `tests/connection_locks.rs:289`), and if `plan_hash` is supplied (wired through MCP/GUI/`Outcome`), mismatch aborts with stale-plan error. `connection::run` and structural `batch` keep their existing stricter hash-required contracts.

#### 1.3 Final Metadata, Unconditional `Empirical + MathForm`, Artifacts & `WriteScope`
- **Unified `CreateMeta`**:
  ```rust
  #[derive(Clone, Debug, Default)]
  pub(crate) struct CreateMeta {
      pub card_type: CardType,
      pub part: Option<model::Part>,
      pub level: Option<model::Level>,
      pub hub_level: Option<hub::HubLevel>,
      pub form: Option<math::MathForm>,
      pub term: Option<String>,
  }
  ```
  Pass `&CreateMeta` through **both** `insert_card_tx_with_term` and `place::apply_insert_plan_into` (`create_side_before_tx_with_term`, `src/ops.rs:234`, `src/place.rs:246`). Populate `Candidate::create(&meta)` and bind all metadata columns in the single `INSERT` (after placement Link remapping on `Side-before`). Migrate GUI `App::create` onto this same atomic call, removing the second `ops::edit` transaction and post-create MCP setters (`src/mcp.rs:847`).
- **`update_literature_metadata` (`src/main.rs:4065`)**: Open `BEGIN IMMEDIATE` before loading old Card / testing `base` / computing scope; snapshot old Card, parsed body, and old-side gate facts before staging rename/topology; gate title changes using `before = old_card` and `proposed = rewritten_body_at_new_key`; commit BibTeX, text, `card_title`, and `is_restatement` together.
- **Unconditional `Empirical + MathForm` rule**: After resolving edit/create fields against `before` (including automatic clears when leaving Model head), unconditionally reject `level == Some(Level::Empirical) && form.is_some()` **before** advisory policy conversion or no-change fast paths, in one `UPDATE` (so legacy hybrids can repair either field in one edit, while `Formal + MathForm` remains valid).
- **Markdown image-destination `Artifact` validation**: Replace raw `artifact:` substring scanning (`src/artifact.rs:132`) with a `pulldown_cmark` image-event iterator (`Event::Start(Tag::Image { dest_url, .. })`) on parsed authored body (ignoring inline/fenced code and ordinary links). Any `artifact:<suffix>` must have 64 lowercase ASCII hex digits and pass `artifact::path(root, digest).is_some()`. Run this check on all authored-body writes (MCP, Batch, GUI, Session, Reply, and `connection.rs` native/root creation) so `CONTEXT.md:71` holds uniformly (while `artifact::read` continues verifying SHA-256 bytes on read).
- **In-transaction `WriteScope` & `card_id`-bound receipts**:
  1. Bind `WriteScope { kind, allow: Option<BTreeSet<CardId>>, beneath: BTreeSet<CardId>, made: BTreeSet<CardId>, archive_id }` at MCP startup by resolving declared names once; preserve `None` (absent) vs `Some(empty)` (restrictive: contributes no allow-list entries, while `made`, `made_here`, and permitted `beneath` Side creation still apply), and a missing declared entry grants nothing.
  2. Normalize `CardType` via `CardType::parse` (trim + case-fold in both server and `tools/zt-check/src/scope.rs:52`).
  3. Move ALL pre-lock MCP scope checks (`src/mcp.rs:399, 403, 602, 646`, including Connection and identity-delete scope checks) and thread-local `RewriteGuard` (`src/scope.rs:38`) inside the actual writers/transactions (`connection::run`, `ops::delete_identity_tx`, `tree_ops`, `batch`). Resolve `relink` sources identically for absent and `null` `sources`, check all surviving rewrite sources (ordinary, Term, and `chart_links`, including Topic and Connection Cards) against `Access`, `Lock`, and `WriteScope`.
  4. Store `card_id` (and `after_fingerprint` only for identified live Card outputs whose fingerprint was captured, never on deleted/destination-only structural receipts like `delete`/`relink`) inside `applied_ops.result_json`. Resolve `made_here`, `client_ref` (`@@`), `base_receipt`, and `owned_paragraph.replaces_receipt` by live `card_id` (`address_of_card_id`), storing `{ref, card_id, address_at_execution}` on `@@` receipts so replay verifies identity before reconstructing old hashes. Legacy receipts without provable identity answer identical replays only and never grant new writes. Stage grants until outer commit succeeds; pass caller `Access` through `batch::owned_paragraph`.

---

### P02 · Card Identity, Filing Coordinate, Home & Lock/Session Invariants

#### 2.1 Explicit `FilingChange` & Tree-Record Boundary (`F1`–`F3`, `F9`)
```rust
#[derive(Clone, Debug)]
pub(crate) struct FilingChange {
    pub(crate) card_id: String,
    pub(crate) old_filing_coord_id: String,
    pub(crate) new_filing_coord_id: String,
    pub(crate) old_home_tree: TreeRecord,
    pub(crate) new_home_tree: TreeRecord,
}

fn ensure_same_tree_kind_boundary(from: &coord::TreeRecord, to: &coord::TreeRecord) -> Result<()> {
    if from.workspace != to.workspace { bail!("a Filing Coordinate must stay in its owner's Workspace"); }
    if from.tree_id == to.tree_id { return Ok(()); }
    if from.role == coord::TreeRole::Literature { bail!("Literature tree Cards cannot leave `{}`", from.public_key); }
    if to.role == coord::TreeRole::Literature { bail!("Cards filed elsewhere cannot enter Literature tree `{}`", to.public_key); }
    Ok(())
}
```
- **Home pointer CAS & cross-tree moves**: Capture `old_home_tree` before topology changes and `new_home_tree` from destination shape; update `card_identity` with `WHERE card_id = :card AND status = 'live' AND filing_coord_id = :old_coord` when changing pointer, and check both old and new `TreeRecord`s even when `filing_coord_id` stays identical (e.g., `(C, F, F, A, B)` cross-tree `move_station` out of Literature!). Apply `ensure_same_tree_kind_boundary` on `move_station`, `refile_card`, `detach_coordinate` replacement, `DeleteCoordinates::reanchor`, and legacy Card moves.
- **Rust Lock checks & SQL triggers**: Add `tree_lock::Change::Filing(&[FilingChange])` checking `lock_members`, `old_home_tree.root_address()`, Link pins + placement pins (`PinnedMove`), and `new_home_tree.root_address()` (`MoveInside`), plus `Change::LinkRewrites(&literal_rewrites)`. Replace `coord_lock_native_move_in` (`src/coord_lock.rs`) so `NEW.location GLOB '~*#*'` verifies `card_identity.filing_coord_id` → `coordinates.tree_id` → `trees` (`role = 'connection'`) and checks `locks` on **that actual Home Tree** (`t.public_key`) rather than the Handle prefix. Extend `coord_lock_filing_change` and cross-Tree coordinate `UPDATE` triggers to enforce both `lock_pins (target_row)` and placement pins + both hosts.
- **Secondary displacement guard (`F3`)**: Capture live Filings before staging (`coord_id`, `card_id`, `card_type`, old address). Extend `filing_path_changes` with an explicit **authorized Filing IDs** set:
  - Empty for Secondary additions and Secondary-initiated moves;
  - Explicit replacement ID only for `detach` replacement;
  - Selected branch **plus** destination-chain shifts / reattached filed children for reviewed Filing moves and `children: reattach` deletes (`src/connection.rs:1886, 3214`).
  - Walk before/after `TreeShape` propagating `ancestor_changed` whenever `(tree_id, parent_coord_id, edge, slot)` differs (removing the equal-path shortcut at `src/connection.rs:2689`): refuse any unauthorized Home change, citation change, or Model/Term structural-ancestry shift. Keep sparse Side slots usable; amend `docs/multi-coordinate-cards-proposal.md:110` alongside `CONTEXT.md`, and **split** `tests/multi_coord_audit_regressions.rs:358` (`m5_mixed_filing_and_secondary_move_and_reorder`) so Secondary-displacement refusal is tested without deleting independent coverage of mixed-subtree moves and sibling reorder.
- **`CONTEXT.md` updates (`F9`)**: Update `Tree root`, `Topic tree`, `Literature tree`, `Filing Coordinate`, `Home`, `Secondary Coordinate`, `Workspace`, `Zone`, `Lock`, `Pinned target`, `Link`, `Location`, `Handle`, and `Regular Card` (`CONTEXT.md:94–222`) to match Tree-record Home resolution, Connection-root Locks, Handle citations, and Link-pin vs Coordinate-pin rules.

#### 2.2 Session Identity & Soft-Wrap-Safe `Reply` (`F4`, `F7`, `F8`)
- **Session `Visit` (`src/session.rs`, `src/session/command.rs`, `src/session/station.rs`)**: Resolve `Visit { pointer, workspace, coord_id, card_id }` by `card_id`/`coord_id` on arrival, **before** dispatch in both line adapter and TUI `Enter` (`src/session.rs:152, 1188`), and **re-verify** inside the write transaction under `edit_lock` (after releasing any pre-editor guard and reacquiring for save) before mutating—if the subject moved, retired, or rebound, show notice/recovery and cancel the pending pointer-dependent command. Include `workspace` in `SessionState::remember` equality; accept only `[parent]` (Direct) or `[parent, "side"]` (Side) in `station::execute` (`move-place`, rejecting unknown tokens) and verify `edge.tree_id == here.tree_id && (edge.from == here.coord_id || edge.to == here.coord_id)` on `edit-conn`/`unconnect`; compute `draw_tui` row budgets in `usize` with `saturating_sub`.
- **Opening-paragraph `Reply` parser (`src/reply.rs:69–208`)**:
  1. Require GUI/request target `card_id` alongside authored fingerprint (resolving Handles via `coord::canonical` before loading target).
  2. Parse body once with `LinkBody::parse`; locate the **first nonblank paragraph** (up to the next blank line or block boundary, allowing Markdown soft wraps per `CONTEXT.md:185` rather than cutting at a single `\n`).
  3. Match exact opening cue (`印证`/`反驳`/`放宽`/`对应`) + optional whitespace (`tests/cli_service.rs:5170` uses `印证 [[…]]`; allows a Markdown soft wrap between cue and `[[…]]`) + immediately following **ordinary** `Link` occurrence; resolve target `card_id` and compare against target ID (yielding `link_unkinded` or `target_link_missing`).
  4. Count `char::is_alphanumeric` from `macro_range.end` through the end of the opening paragraph (excluding subsequent Link macros and code spans) and require `>= 8` (`MIN_SUBSTANCE`).
  5. Replace archive-wide `reply::placement` scan with a `tree_id`-keyed Filing join folded by `model::address_order`.

---

### P03 · Coherent Batch Publication, `link_index` & Local `place`

- **Batch savepoints & incremental source indexing (`A4`, `A5`)**:
  1. **Separate the three structural flags** (`src/batch.rs:738, 832, 1410`, `tools/zt-digest/src/calls.rs:707`):
     - *Moved-address tracking & per-item source resync*: enabled for any argument-carrying shift (`before`, `after`, `side_of`, `move_span`, etc.), including `create_successor { kind: "side", before: ... }`.
     - *Tree-tool dispatch*: routes `move_card` / `insert_card` / `delete_card` / span / outline / `relink` to `tree_ops::apply_tx`.
     - *Structural confirmation requirement*: preserves `batch.rs:1552` so a create/edit-only Batch with `create_successor(kind=side, before=...)` commits immediately on first call and replays without requiring confirmation!
  2. Make `link_index::Changes` `#[derive(Clone, Default)]`.
     - For **real executing Batches**, mutate `&mut changes` directly inside the single outer `BEGIN IMMEDIATE` (no per-item `Changes` clone or savepoint needed—outer rollback already reverts everything on failure).
     - For **previews (`simulate`)** that continue after individual refusals, open a savepoint per item `i`, clone `changes` into `trial`, run the item with `&mut trial`, resync surviving changed source identities inside the item (`trial.resync(db, live_addr)` on creates/edits/relink-sources, **not** on deleted old addresses!), and **only after `RELEASE SAVEPOINT` succeeds** assign `changes = trial` and publish bindings/grants/results tagged with original index `i`.
  3. **Complete deferred FK verification in preview**: Because SQLite `RELEASE SAVEPOINT` does not fire `DEFERRABLE INITIALLY DEFERRED` foreign keys (`src/coord.rs:264, 308, 331`), check **all** affected deferred FK relationships (tree roots, `card_handles`, `card_identity`, `coordinates.parent_coord_id`, and **both** `coordinate_edges` endpoints—even on untouched edge rows when an endpoint moves/deletes!) on the final simulated state before returning a successful result across **every rollback-based structural preview** (including standalone previews outside Batch, `src/ops.rs:845`).
  4. **`Side-before` & revision bump**: Pass Batch `&mut Changes` into `place::apply_insert_plan_into` (removing inner `finish()`). Ensure `lean` preview still runs final-fingerprint conflict checks (`src/batch.rs:1308`), adjusting expected fingerprints when later `Side-before` items rewrite an earlier Batch Card; ensure unindexed changed Batches increment archive revision once via the transaction owner (`src/link_index.rs:370`).
- **`delete_into`, `relink`, and `chart_links` rebuild (`A6`, `A7`)**: Collect inbound sources across `links ∪ chart_links` for all `coord::spellings` of deleted/relinked Cards; capture `(card_id, row_id, old_address, old_authored_body)` before mutation; rewrite targets once; gate against `Some(&old_authored_body)` and verify redirected `LinkForm::Term` targets satisfy `term::is_head` at their post-compaction address; delete old `chart_links` rows for moved or chart-modified sources and rebuild from final bodies' `chart_targets` instead of `rekey("chart_links", mapping)`.
- **Local `TreeLocations` (`src/place.rs`)**: Replace archive-wide `addresses()` with `tree_locations(db, source_tree, destination_tree)` querying `location >= k + "/" AND location < k + "0"` (plus `citation_key = k` for Literature roots) and loading `TreeShape::by_coord` for those 1–2 trees (`filing` vs `occupied`). Send full Coordinate mapping to `coord` sync and only the **filing projection** (`filing_link_mapping`) to Batch `Follow`, receipts, and counts (`src/batch.rs:167, 1119`). Allocate temporary parking slots (`src/coord.rs:2047`) against the **affected parent's occupancy** (`MAX(slot)`) rather than archive-wide `MAX(slot) + 1_000_000`.

---

### P04 · Unified Read Resolution, Scholarly Algorithms & `zt-check` Seam

- **Variant-accurate `read::resolve` (`F5`)**:
  ```rust
  pub(crate) enum ReadTarget {
      LiveCard { card: Live, coord_id: Option<String> },
      SecondaryCoord { card: Live, coord_id: String },
      MissingCoord { coord_id: String, card_id: String, host_tree: String, last_address: String, last_title: String },
      Missing { removed_coord_id: Option<String> },
  }
  ```
  Propagate SQL errors (`?`), resolve `place:<uuid>` → stored `location = ?1 OR citation_key = ?1` → live `card_handles.handle = ?1` (Home from `filing_coord_id`, never prefix!) → topology `coordinate_at`. In `get_cards`, resolve unique spellings once, **load each resolved live Card row once across aliases**, and emit per-position rows (`requested`, `address`, `card_id`, `tree`, `coord_id?`, `missing_coordinates`). Unify `tools/zt-check/src/mcp.rs:538` strict (`cards_with_identity`) and optional (`cards_optional`) chunk decoders, requiring `archive_id` + `card_id` consistency.
- **Handle-aware `read::links` (`F6`)**: Use `WITH firsts AS (SELECT source, target, MIN(ord) AS ord FROM links GROUP BY source, target)` joined to `cards t` and `LEFT JOIN card_handles h ... LEFT JOIN card_identity i ... ON i.status = 'live'` so `tw = COALESCE(t.workspace, i.owner_workspace)` is resolved **before** Workspace filtering; group output by source and parse each source's text once for Term labels (`read::broken` and `dependencies::evidence` likewise).
- **Process-free `zt-check` → `zet` fact seam (`M2`, `M10`)**:
  - Move common authored envelope splitting (`split_card_text(text, TitleMode) -> Result<CardEnvelope, EnvelopeError>`) into `zt_check::text`.
  - Expose `pub fn zt_check::formal::split_table_cells(line: &str) -> Vec<&str>`, fixing `trim_matches('|')` to strip **at most one** leading and trailing `|` delimiter so `||B|C|` retains its empty first column.
  - Share `zt_check::text::link_occurrences` (excluding both forms in code, and **Term uses only** in math per `tools/zt-check/src/text.rs:1830`), safe binary-range book queries (`b + "/1|"..b + "/1}"` avoiding `_` `LIKE` wildcards), and deterministic notation selection (`<head>|a|a` → one-hop `沿用` → head's directly declared `引入` in authored order).
- **Scholarly algorithms (`M1`, `M3`–`M9`)**:
  - **`filed_head` (`M1`)**: Walk immediate scholarly filing predecessor (`FilingNode { address, card_type, has_facet, parent }`) with cycle check, stopping at non-Model barriers and nested heads, supporting prospective create/edit/compaction overlays in `gate::gather`. Cut any special Model-ancestry walk for native Connection Handles (they cannot be Model Cards).
  - **Imports & `take_run` (`M3`, `M4`)**: Parse `**引入**` stripping section marker before list bullet and retaining malformed nonempty items for `build.import_target`. Expand `单卡`/`整块` strictly within `filed_head == L` (plus `L` same-home `rests-on` FIFO closure, stopping at nested heads). Derive `heads` by inverting `parts_by_head` (`P ∈ parts_of(H) ⇔ H ∈ heads(P)`). Store each shared `Runs` vector once; in `take_run`, expand wanted runs recursively and schedule actual `prerequisite → dependent` edges with per-run ready sets (`O((V+E) log V)`), running `dependencies::components` once on the shared-premise graph so any shared cycle fails `self_sufficient`. For **`Tolerated premise`**, enforce **`Q == L || filed_head(Q) == Some(L)`** (NOT `parts_by_head[L].contains(Q)`, which would wrongly tolerate a third-model part imported by `L`!).
  - **Empirical & Math (`M5`, `M6`)**: Extend `empirical::PartView` with `relaxes` for off-main-line `Spec` variants locally inside `empirical::faults`; update `CONTEXT.md:296` for explicit `Formal` L2 checks. In `math::theory_report`, precompute unit parts once, run Kahn with book-rank priority + single SCC pass, and in `study.path` previsit `M` and insert into `needed` **only when `visited.insert(premise)` succeeds** (excluding `M` from its own path).
  - **Register, `entry`, Term & SQL (`M7`–`M9`, Perf)**: One `RegisterInputs` validator requiring a direct filing Side child of Register with type Idea + two-stage batch body loading (root + all accepted parts) feeding `entry::read_view`, `read::register_view`, `hubs_of`, and `zt-check`; deduplicate Register entries in `View::deduplicate` via `HashMap<(String, Vec<String>), usize>` keyed by exact `term` and a sorted, normalized copy of its distinct target addresses; build `entry::gather` `Seed` before `Entry::Vacant` insertion (zero `seeds.last_mut()`); validate **every** Term use occurrence in `term::structure` while keeping first-label display. Apply indexed SQL fixes: `tree_id` on `side_slots` / `direct_child`, `UNION` endpoint filter on `incident_edges`, `location = ?1 OR citation_key = ?1` on `coord::spellings`, normalized key/bigram indexes on `entry`/I6/E5.

---

### P05 · Startup Migration Ownership, Daemon State Machine, Publication & MCP

- **Single-owner startup (`S3`)**: `initialize_database(root)` acquires ONE outer `edit_lock` and opens ONE live mutable `Connection` (removing inner `edit_lock` acquisitions from **both** pre-migration and post-migration integrity checks at `src/main.rs:1572, 1596`, `ensure_title_metadata_columns`, startup `link_index::ensure`, and `coord::ensure_schema`, while keeping internal SQLite migration transactions/`VACUUM INTO` independent and permitting the separate read-only backup verification connection). Remove migrations from `require_service_up` and `Snapshot::read` (using `open_existing_db` so reads never create missing files). Keep explicit `reindex`'s own lock.
- **Non-queued daemon election (`S3`)**: Use a short `lifecycle` file lock protecting `Starting(run_id)` / `Ready { run_id, pid, gui: { url | error } }` / `Stopping`, **released across migration, bind, and exit waits**, and separated from the permanent `lifetime` `try_lock` (losing child exits immediately). Publish degraded GUI bind warnings explicitly without blocking CLI/MCP; enforce `lifecycle -> sessions` lock order so no delayed child becomes ready after `down`.
- **`next_topic_id` & OS fixes (`S1`, `S4`)**: Seed `'0'` on fresh DB bootstrap; on existing archives without key, verify zero Topic-allocation evidence (no live/retired Topic roots or Tree records) before returning `0` read-only and upserting `'1'` on first create; fail closed on corrupt metadata. Fix `try_acquire_edit_lock` (`try_lock` on guard, monotonic deadline before retry), `SetTimer` failure fallback to 250 ms polling (`src/shutdown.rs:75`), absolute `ZT_CONFIG_DIR`/`archive_root` quoting (`src/autostart.rs:64`), and `zt-boot` launch error logging (`src/bin/zt-boot.rs:10`).
- **Exclusive no-clobber publication (`S2`)**:
  - `dump::run`: Stage inside private `dump/.tmp/<TempDir>/`, close/sync compressor output, publish via same-filesystem no-replace (`fs::hard_link` / native `NOREPLACE`), leaving final file owned by caller.
  - `export::publish`: For absent destinations, stage in private `TempDir` on parent volume and publish via `NOREPLACE`; for **existing empty directories** (`tests/portable_export.rs:419`), stage both files on destination volume and `persist_noclobber` `cards.json` then `index.html` (winner cleans up only `cards.json` if `index.html` fails; loser cleans nothing; foreign files survive; document narrow crash-between-files qualification).
- **Scholar, Artifact & MCP (`S5`–`S7`)**: Scope Scholar cache at `<root>/scholar-cache/<source-hash>/files/<file-id>/<sha256>` with `NamedTempFile` + authenticated digest verification (`X-Zet-Bridge-File-Sha256` or signed digest); bound `wait_until_up` probe timeouts by `min(remaining, 1s)`; return explicit partial `{ complete: false, figures, skipped, failed }` from `keep_figures` and separate outcomes from `unpair`; let `artifact::store` verify and atomically repair corrupt target files. In `mcp::Server`, maintain `New | AwaitInitialized(ver) | Ready(ver)` enforcing JSON-RPC 2.0 envelopes, version-scoped batching (`2025-03-26` only) & `structuredContent` (`>= 2025-06-18`), rejecting non-string `base` on standalone `edit_card` and raw `base` on Batch (`base_fingerprint`/`base_receipt`).

---

### P06 · GUI Refresh Coherence, Action Subject, Spread CAS & Portable

- **Staged `refresh()` & `actionSubject()` inside `app.js` (`G1`–`G3`)**: Keep all live GUI state inside `app.js` using `ZtLayout.latestOnly()` (`refreshLoads`, `lensLoads`, `carrierLoads`, `pointerLoads`). Stage overview, `changedTrees`, host tree, Connection listing, and reader projection in locals; validate revision consistency (`card.card_id === station.card_id && card.address === station.home_address && card.archive_revision === tree.archive_revision`) before synchronously committing `state` and acknowledging `fingerprint`/`revision` (leaving optional `locks` failures independently retryable). Never let a background `refresh` overwrite a pending navigation hash. Drive typed commands, shortcuts, and buttons from one `actionSubject()` returning `{ kind: 'root' | 'pending' | 'card' | 'coordinate', ... }`.
- **Spread `{ base, doc }` CAS (`G4`)**:
  - `spread::load`: return `empty()` only on absent row; propagate parse/validation errors so `spread::follow` rolls back rather than wiping corrupt Spreads.
  - `POST /api/spreads`: `compare_and_save(conn, SaveSpreads { base, doc })` inside `BEGIN IMMEDIATE` (normalize both inputs, check idempotent `current == doc` → `Saved(current)` **before** `current != base` → HTTP 409 `{ code: "spread_conflict", error, current }`, wired through `gui.rs:3669` and `app.js:64` error adapters). Update `tests/ask_spread.rs:520` and `portable-rules.js:462`.
  - `app.js` & `portable.js`: Maintain `{ base, doc, editGen, ackGen, dirty, inFlight, sent, sentBase }`, keeping `dirty = true` until ack, comparing **normalized** `base`/`doc` and acknowledging the server-returned normalized `saved` document, retrying exact `{ D0, D1 }` on lost reply before `{ D1, D2 }`, guarding `take(remote)` on `{editGen, ackGen}` + `!dirty && !inFlight && !conflict`, and isolating flush errors so unrelated browsing/`refresh` continues while dependent Card mutations abort. In `portable-rules.js`, apply page-local `{ base, doc }` CAS against `ix.spreads`, and fix `portable.js:68` so it persists only on HTTP 200 success (zero `navigator.locks` ceremony).
- **Export capture, Markdown remapping & Portable (`G5`–`G9`)**:
  - Capture `CoordinateCapture { shape, identities, edges }` in a short DB block after asserting `link_index::revision == snapshot.revision()`, `rollback()` immediately, then run rendering, assets, and Scholar calls.
  - Remap `place:` destinations at Markdown parse time (`Parser::into_offset_iter` + `reference_definitions()`) **and** anchor rendering (`src/gui.rs:2669`), leaving literal code/comments/prose untouched.
  - Export optional `ordinary_and_term: Vec<String>` alongside `links` & `term_use_targets` (plus preserving first-occurrence form & label on live/lean/Portable `outbound`, and rekeying in `app.js:3709`). Emit `data-target` (authored citation) and `data-meaning` on portable anchors, switching both click (`app.js:7803`) and Space (`app.js:7849`) navigation to canonical `href`, with `linkFacts` fallback when attributes are absent on existing v2–v4 exports. Preserve `#/place/` and `#/conn/` startup routes, Missing stations, and `card.workspace ?? tree.workspace` / `tree.kind` search facets.
  - Classify pure POST reads off the `Writes` FIFO lane (keeping `GET /api/locks` edit-lock fault recording as-is); pass `TreeRecord.role` and per-edge `connections` in `tree_raw`; fix UTF-8 slicing in `chart_tag`; regenerate evicted stored charts in **one GET** via `card_id` + ordinal copied onto enlarged sheets **and verify regenerated `chart_id` matches the requested `<id>` before serving** (no `chart-expired` `postMessage` protocol); clean `showFigure` Escape listener in one `close()`; bound `document::serve` with a 2-worker `DocumentPool(sync_channel(16))` and injective hex `figure_anchor(path)`.

---

### P07 · `zt-digest` Compiler Delegation, Ledger Evidence, Relocation & Frontier

- **Affirmative & Directory-Bound Model Fill (`D1`)**: Route checked-in PowerShell/JS fill through `apply_fill(&mut self, permits: &[FillPermit { model, unit, token, work_dir, plan_sha256 }])` via `-BatchesFile`. Require 1:1 `plan-status` (`faults == 0`) + `model_deps_batch_excluding` (passing `work_dir`, requiring `ok: true, waiting: false, state: "claimed", plan_hash == permit.plan_sha256`), propagate producer unavailability across in-batch `take`/`of`/`rests`/`imports` edges, reject empty `$Models` fallback to "all models", and carry both admitted **and resumed** models through `explain`.
- **Relative Placement & Receipt Recovery (`D2`)**: Fix Batch start-state literal translation (`src/batch.rs:118`) and `tools/zt-check/src/scope.rs:62` (`after`, `side_of`); implement 3-way `tree_ops::destination` (`before: X` → `Before`; `after: X` → `To(next)` if vacant, `Before(next)` if filed, explicit refusal if Secondary/Missing; `side_of: X` → `next_side_successor` over `occupied`). Remove `direct_slot`/`free_side` from `compiler.rs` in favor of `before`/`after`/`side_of` on both `build_model` and `split_part`, persisting `op_key` + planned IDs before sending, failing closed on tree read errors, and recovering lost replies via `card_id` receipts.
- **Structured Checker, Scanners, `proof_finish` & `D5` (`D4`–`D7`)**: Expose `Vec<Diagnostic>` alongside `status` and `lines` on `zt_check::check::Run` (`check.rs:1900`), plus `evaluate_required` distinguishing `Complete` vs `Incomplete` vs draft `local` scope. Replace ledger regexes with `zt_check::text::link_occurrences` (`foreign_targets_masked`, `links_of`, `paragraph_targets` via `paragraph_facts` separated from `kinded_links`) and `zt_check` chart `data-zt` rewrites (`fingerprint_before_renames`). Fix `proof_finish` (`ledger.rs:3407`) by indexing submitted reviews once per `BTreeMap::entry` and rejecting duplicates. Use `zt_check::formal::split_table_cells` in `term_cards::notation_rows` (`D4`). For `D5`, pass `auto_term_heads: [{at, card_id, term}]` plus expected source `card_id` inside Batch item edits, checking head opt-out in ZET's commit tx and validating `archive_id` + `card_id` on `cards_optional` readback. Fix `D6`/`D7` (verify complete denominators, `math_check_finish` comparing full `faults` count **and** `list` diagnostics, and fatal compiler close/move->ledger failure at `compiler.rs:4363`).
- **Simultaneous Relocation & Prefix Baseline (`D3`)**:
  - Schema v2 (`ledger.sqlite3`, updating both v1 schema markers and `verify_schema` at `ledger.rs:861`): add `relocation_ops(op_id PK, payload_sha256, event_seq)`, `manifest_baselines(manifest_path, original_frozen_sha256, prefix_len, prefix_sha256, PRIMARY KEY (manifest_path, original_frozen_sha256))`, and `pending_relocations(manifest_path PK, event_seq, before_sha256, after_sha256, after_bytes)`.
  - Bind each `op_id` to its payload and archive commit order across writers; align the 512-pair cap (`ledger.rs:3799`) with ZET's 2,000-Card Batch limit. Apply each `moved` map simultaneously (`next(at) = moved.get(at).unwrap_or(at)`), verify matching stored `payload_sha256` before treating a repeated `op_id` as an idempotent replay (rejecting payload mismatches), and swap `outputs` via `stage(unit_id, old_key, tmp_key, new_key, new_at)` TEMP table + two `UPDATE ... FROM` statements (SQLite `3.46.0 >= 3.33.0`).
  - Use a run-local `manifest lock -> ledger writer tx` spanning `relocate`, `frozen_owned`, `card::add_owned`, `card::append_src` (`src-gNN.txt`, `card.rs:1251`), `card::set_src` (full manifest rewrite, `card.rs:1255, 2349`), `calls.rs` `-Log`/`-SrcLog`, and `organize/apply.rs`: verify prior `(prefix_len, prefix_sha256)` in one byte pass, compute new bytes & updated prefix baseline, insert `pending_relocations`, commit SQLite **before** draining via `util::write_atomic` (on drain: overwrite only `before_sha256`, ack existing `after_sha256`, fail on any third hash; drain pending rows before any manifest read/append, keeping appended split Cards in scope).
- **Ordered Frontier `reconcile` & `claim_projection` (Perf follow-up)**: Keep the existing `reconcile` sweep until repository parity tests cover `fault.by` supersession (`ledger.rs:7179`), global `cleanup/book@1` predicate (`:7199`), and readiness events (`:7236`), then ship the two-set ordered frontier (`child_id > processed_id` → `current`; `<= processed_id` → `next_round`) and transactional `claim_projection`.

---

## Part II · Defect Groups & Performance Candidates

| Group | Severity | Primary Files | Elaborated Resolution |
|---|---|---|---|
| **A1–A9** | P1 / P2 | `ops.rs`, `tree_ops.rs`, `place.rs`, `gate.rs`, `scope.rs`, `batch.rs`, `link_index.rs`, `mcp.rs`, `connection.rs`, `artifact.rs` | Extracted `archive.rs` + `ops` argument parsers; converged `*_tx` → `Applied` + UUID-free `plan_hash` (scoped optional hash on address tools); `CreateMeta` on both insert paths; unconditional `!(Empirical && MathForm)`; `pulldown_cmark` image `Artifact` check; in-tx `WriteScope` (`allow: Option<…>`, Connection & identity-delete moved in-tx) + `card_id`-bound receipts; preview-only `Changes` savepoints + full deferred-FK preview check + `chart_links` body rebuild. |
| **F1–F9** | P1 / P2 | `coord.rs`, `connection.rs`, `tree_lock.rs`, `coord_lock.rs`, `reply.rs`, `session/*.rs`, `read.rs`, `CONTEXT.md` | `FilingChange` with `TreeRecord`s + SQL `coord_lock` triggers; `ensure_same_tree_kind_boundary` over Tree records; authorized-set Secondary displacement guard (+ `multi-coordinate-cards-proposal.md` & split test); `Visit` resolution before dispatch & under edit lock (release pre-editor guard before `$EDITOR`) + TUI/station fixes; variant `read::resolve` + Handle-first `read::links` CTE; opening-paragraph soft-wrap-safe `Reply` (`印证 [[…]]` whitespace) + `tree_id` placement; `CONTEXT.md` F9 sync. |
| **M1–M10** | P1 / P2 | `model.rs`, `model/empirical.rs`, `math.rs`, `hub.rs`, `entry.rs`, `term.rs`, `gate.rs`, `zt-check/src/*` | `filed_head` (non-Model barrier & nested-head stop) with candidate overlay; `ImportItem` (marker-before-bullet) + Home-bounded `expand_imports` + inverted `heads`; single `Runs` + `take_run` ready-set + SCC; `Tolerated premise` (`Q == L || filed_head(Q) == Some(L)`); local L3 `relaxes` + `CONTEXT.md` M5; `study.path` previsit `M`; `RegisterInputs` validator + 2-stage load; normalized `View::deduplicate` (`sorted_targets`) & pre-built `gather` `Seed`; per-occurrence Term check; process-free `zt-check` envelope, `split_table_cells` (single outer `|`), `link_occurrences`, literal book query & authored-order `引入` notation. |
| **S1–S7** | P1 / P2 | `main.rs`, `archive.rs`, `dump.rs`, `export.rs`, `shutdown.rs`, `autostart.rs`, `zt-boot.rs`, `scholar.rs`, `artifact.rs`, `mcp.rs` | Single outer `edit_lock` + single live DB conn in `initialize_database` (no inner startup locks on both integrity checks or migrations; no read migrations; `open_existing_db` for snapshots); `lifecycle` lock (released across migration/bind/exit) + `run_id` daemon election + degraded GUI status; fresh/legacy/corrupt `next_topic_id`; exclusive `TempDir` + `persist_noclobber` (supporting empty export dirs); monotonic lock deadline, `SetTimer` fallback, absolute autostart & `zt-boot` logs; archive-scoped Scholar cache with digest verify, bounded `wait_until_up`, partial `keep_figures`/`unpair`, `artifact::store` repair; `Server` state machine + JSON-RPC 2.0 + distinct standalone/Batch `base`. |
| **G1–G9** | P1 / P2 | `gui.rs`, `gui/app.js`, `connections.js`, `spread.rs`, `export.rs`, `portable*.js`, `document.rs`, `doc.js` | Staged revision-coherent `refresh()` + `ZtLayout.latestOnly()` + `card_id`/rev station pairing + `actionSubject()` inside `app.js`; Spread `{base, doc}` CAS (`BEGIN IMMEDIATE`, `current == doc` before stale-base, normalized retry `{D0,D1}`, 409 error wiring, `portable.js` HTTP-200-only persist, flush isolation); `CoordinateCapture` (snapshot-revision equality) before render/I/O; AST `place:` + ref-def remapping + `ordinary_and_term` + first-occurrence `outbound` + `data-target`/`data-meaning` (`href` nav) + fallback + `ws`/`tree.kind` search; pure-read POST routing, UTF-8 `chart_tag`, 1-GET chart recovery + `chart_id` verify, `showFigure::close()`, `DocumentPool`, hex `figure_anchor`. |
| **D1–D7+** | P1 / P2 | `model-steps.ps1`, `ledger.rs`, `model/compiler.rs`, `math.rs`, `term_cards.rs`, `term_link/apply.rs`, `tree_ops.rs`, `zt-check/src/check.rs` | Directory-bound `FillPermit` + affirmative plan-hash join + admitted/resumed `explain`; 3-way `tree_ops::destination` + relative `build_model`/`split_part` + receipt recovery; `check::Run` `Vec<Diagnostic>` + `evaluate_required`; `link_occurrences`/`paragraph_facts`/chart fingerprint rewrite; `proof_finish` duplicate rejection; `D4` cell splitter; `D5` `auto_term_heads` + source `card_id` + `cards_optional` archive check; `D3` `relocation_ops`/`manifest_baselines` (composite PK)/`pending_relocations` + TEMP swap + `manifest lock` (`card::append_src`, `card::set_src`) + fatal move/record; `D6`/`D7` (complete denominators + `faults` count + `list` diagnostics). |
| **Perf** | Expected Payoff | `place.rs`, `coord.rs`, `connection.rs`, `link_index.rs`, `dependencies.rs`, `entry.rs`, `hub.rs`, `term.rs`, `model.rs`, `math.rs`, `zt-check`, `ledger.rs` | `TreeLocations` + parent-local slot parking; `tree_id` + endpoint SQL indexes; `location = ?1 OR citation_key = ?1`; single-pass source parsing & single Card-row load across aliases; `entry`/I6/E5 normalized key/bigram indexes; ordered two-set frontier `reconcile` (`child_id > processed_id` vs `<=`) + transactional `claim_projection` (follow-up). |

---

## Part III · Rejected Overdesign / Overdefending & Retained Deep Modules

### Rejected Overdesign & Overdefending
1. **`TransactionLocalPlan` IR (`Round 1 P2`)**: SQLite transaction rollback around `*_tx` → `Applied` already computes exact effects once without a dual-path plan interpreter.
2. **Duplicate pre-lock checks, preview-only `Changes` cloning on real Batches, & universal optional-hash weakening**: Only interactive `$EDITOR` launches keep a pre-editor check (releasing lock while editing); `trial = changes.clone()` + savepoints run **only in preview (`simulate`)**, never on real Batches; scoped optional `plan_hash` applies only to converged address tools and hashes structured effects rather than UI wording lines.
3. **Nested `link_index::ensure` / integrity locks on startup & `open_db` on Snapshot reads**: Bootstrap holds one outer `edit_lock` across independent migration transactions; snapshots use `open_existing_db`.
4. **Windows TxF / refusing empty-dir exports**: Exclusive `persist_noclobber` (`cards.json` → `index.html`) preserves Windows empty-dir exports cleanly without TxF.
5. **7th stateful JS module, `navigator.locks` in `portable.js`, `chart-expired` `postMessage`, `RecordLockFaults` writer job**: Live state stays in `app.js`; Portable Spreads use page-local `{base, doc}`; stored charts recover synchronously in 1 GET (`chart_id`-verified); `GET /api/locks` already acquires the edit lock cleanly.
6. **Physical-line cutoff on `Reply` & special native-Handle `find_head`**: `Reply` checks the opening paragraph (supporting Markdown soft wraps); native Handles resolve before `find_head`.
7. **Chronological reverse string-rewriting (`Round 1 D3`) & blind monolith splitting**: `manifest_baselines` + `relocation_ops` + `pending_relocations` replaces inverse string reconstruction; only `archive.rs` is extracted to break the `main.rs` circular dependency and `ledger.rs` delegates misplaced parsers.

### Retained Deep Modules (Deletion Test)
Keep `TreeShape`, `place`, `connection::run`, SQL Lock triggers alongside Rust refusals, `Snapshot`, `LinkLifecycle::reverse_sections`, `zt_check::core::Check`, `ledger` claims/receipts, `Target::{Gui, Portable}`, `ZtLayout`, `artifact`, `features`, and platform adapters (`autostart`, `shutdown`, `zt-boot`).

---

## Part IV · Six-Wave Implementation Sequence

1. **Wave 1 · `archive` Extraction, Authoring Seam & Batch (`P01`, `P03`)**: Extract `src/archive.rs` (moving boot-order inspection `tree_lock.rs:5529` while keeping CLI assertions at `:5583` on `main.rs`, and updating `:6530`/`6548` opener exemption; adding `open_existing_db`) and `ops` argument parsers; move Connection and identity-delete scope checks inside their writers; separate Batch & `calls.rs` structural classifiers (`moved` tracking vs `tree_ops` dispatch vs confirmation, preserving `batch.rs:1552`); converge `ops`/`tree_ops` (`*_tx` → `Applied` + UUID-free `plan_hash`); pass `CreateMeta` through both insert paths + GUI; enforce Markdown image `Artifact` check + `card_id`-bound Batch receipts (capturing `after_fingerprint` only for live outputs); preview-only savepoint `Changes` + complete deferred-FK preview check (including standalone structural previews) + `delete_into`/`relink`/`rekey` + `TreeLocations` & parent-local parking.
2. **Wave 2 · Filing, Session, `Reply` & Model Metadata (`P02`, `M5` parity)**: `FilingChange` + Tree-record `ensure_same_tree_kind_boundary` + `coord_lock` SQL triggers; authorized-set Secondary displacement guard (update `multi-coordinate-cards-proposal.md` & split `m5_mixed_filing_and_secondary_move_and_reorder` test); Session `Visit` identity (release lock before `$EDITOR`, re-verify under save lock) + TUI/station fixes; opening-paragraph `Reply` (cue + whitespace + Link) + `tree_id` placement; unconditional `!(Empirical && MathForm)` across Wave 1 writers/edit; update `CONTEXT.md` + wiki docs (`F9`, `M5`).
3. **Wave 3 · Startup, Publication & MCP (`P05`)**: Single outer `edit_lock` + single live DB conn in `initialize_database` (no inner startup locks on integrity checks or migrations, no read migrations, `open_existing_db`); `lifecycle` lock (released across migration/bind/exit) + `run_id` daemon election + degraded GUI reporting; `next_topic_id` rules; exclusive `dump`/`export` (`persist_noclobber` for empty dirs); lock patience, `SetTimer`, autostart, `zt-boot`; archive-scoped Scholar cache with digest verify, bounded probes, partial `keep_figures`/`unpair`, `artifact::store`; strict MCP `Server` (JSON-RPC 2.0) + standalone/Batch `base`.
4. **Wave 4 · Reads, Scholarly Rules & `zt-check` Seam (`P04`, `M5` `relaxes`)**: Process-free `zt-check` envelope, `split_table_cells` (single outer `|`), `link_occurrences`, variant `read::resolve` (single load per Card row), Handle-aware `read::links` CTE, and unified `mcp.rs` readback; `filed_head`, `ImportItem`/`expand_imports`/`heads`, `Runs`/`take_run`/SCC, `Tolerated premise` (`Q == L || filed_head(Q) == Some(L)`), local L3 `relaxes`, `study.path` previsit `M`, `RegisterInputs`, `View::deduplicate`/`gather`, per-occurrence Term check; SQL index & `entry`/I6/E5 indexing wins.
5. **Wave 5 · GUI, Spread & Portable (`P06`)**: `app.js` staged revision-consistent `refresh()` + `latestOnly` + station/Card pairing + `actionSubject()`; Spread `{base, doc}` CAS (`BEGIN IMMEDIATE`, `current == doc` before stale-base, normalized retry `{D0,D1}`, 409 error adapters, `portable.js` HTTP-200-only persist, flush isolation, `tests/ask_spread.rs`); `CoordinateCapture` (snapshot-revision check) tx release; AST `place:` + ref-def remapping + `ordinary_and_term` + `data-target`/`data-meaning` (`href` nav) + fallback + `ws`/`tree.kind` search; pure-read POST routing, UTF-8 `chart_tag`, 1-GET chart recovery + `chart_id` check, `showFigure::close()`, `DocumentPool`, hex `figure_anchor`.
6. **Wave 6 · `zt-digest` Compiler & Ledger (`P07`)**: Land Batch start-state Handle/Secondary resolution, `scope.rs` `after`/`side_of`, 3-way `tree_ops::destination`, and `D5` `auto_term_heads` + source `card_id` first; switch workflow fill to `apply_fill(FillPermit)` with `work_dir` + plan hash + admitted/resumed `explain`; delegate `build_model`/`split_part` placement; expose `check::Run` `Vec<Diagnostic>` + `evaluate_required`, replace ledger scanners, fix `proof_finish`, land `D4`/`D6`/`D7` (complete denominators, `faults` + `list`, fatal move/record); migrate `ledger.sqlite3` v2 (`relocation_ops`, `manifest_baselines` composite PK, `pending_relocations`, both schema markers & `verify_schema`) + TEMP swap + `manifest lock` (`card::append_src`, `card::set_src`) + commit-before-drain; ship ordered frontier `reconcile` + `claim_projection` after parity verification covering `fault.by`, `cleanup/book@1`, and readiness events.
