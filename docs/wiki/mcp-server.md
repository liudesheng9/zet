---
block: mcp-server
title: MCP server
paths:
  - "src/mcp.rs"
  - "src/read.rs"
  - "src/scope.rs"
  - "tests/write_scope.rs"
  - "tests/structural_batch.rs"
  - "tests/tree_tools.rs"
  - "tests/workspaces_mcp.rs"
  - "tests/term_structure.rs"
  - "tests/term_projection.rs"
  - "tests/term_editing.rs"
  - "tests/card_styles_mcp.rs"
  - "tests/tree_models_and_reads.rs"
  - "tests/phase2_release_b_read.rs"
  - "tests/phase3_read_acceleration.rs"
  - ".mcp.json"
synced: cbd3c82ebe3b
updated: 2027-01-01
---

# MCP server

Owner: Xingtong Chen

## Purpose

`zt mcp` is the Model Context Protocol server that lets AI agents (Claude Code, Codex, and DeepSeek Harness through a helper script) work in the slip-box. It speaks JSON-RPC 2.0 over stdio, one message per line, and offers every Card operation as an MCP tool. It acts with agent Access: it reads every Card in both Workspaces, but it changes only the agent Workspace, and it refuses any change that would rewrite the body of a human Card. It also offers six `scholar_archive_*` tools that read the local Scholar Archive through the Scholar Archive bridge. The block exists so that agents get the same Card rules as the human's own tools (it calls the same operations as the GUI) without any way to change the human's Cards. The server is a thin adapter: it parses arguments, calls `src/ops.rs` and `src/scholar.rs`, and wraps the results as MCP tool results.

**Owns:** the stdio JSON-RPC loop and its error codes, protocol version negotiation, the server instructions text (`INSTRUCTIONS`), the tool list with its input schemas and annotations, per-request indexed read selection in `src/read.rs`, the mapping from tool arguments to operation calls, the fixed `ACCESS = Access::Agent`, the plan/confirm result shape (`plan_or_done`), and the project-level client config `.mcp.json`.

**Does not own:** the Card operations and their plans ([Card operations](card-operations.md)); the Access rules themselves, Workspaces, Card types, and Links ([Cards, Workspaces and Links](cards-and-links.md)); the model, build, and math reports ([Models and math](models-and-math.md)); hub reports and limits ([Hub Cards](hub-cards.md)); the bridge protocol, pairing, artifacts, and caches ([Scholar bridge](scholar-bridge.md)); the service lifecycle, `zt` command dispatch, and schema migrations ([Service, CLI and storage](service-and-cli.md)); registering the server in agent clients and the `zt-mcp.ps1` helper ([Agent skills](agent-skills.md)).

## At a glance

| | |
|---|---|
| Entry points | `zt mcp` (dispatched in `src/main.rs` to `mcp::run()`); per line `Server::handle_line`; per tool `call_tool` and `call_scholar_tool` in `src/mcp.rs` |
| Key files | `src/mcp.rs` — the whole server: transport loop, JSON-RPC dispatch, `INSTRUCTIONS`, `tool_definitions()`, argument parsers, tool handlers, unit tests. `tests/workspaces_mcp.rs` — integration tests that run a real service and a real `zt mcp` child process. `.mcp.json` — project-scope Claude Code config that launches `zt mcp` as the stdio server `zt` |
| Depends on | [Card operations](card-operations.md) (`ops::create_topic`, `create_literature`, `create_successor`, `edit`, `edit_metadata`, `delete`, `move_card`, `insert_card`, `Snapshot`), [Cards, Workspaces and Links](cards-and-links.md) (`Access`, `Workspace`, `CardType`, `workspace::counts`, and the computed Term structure `term::structure`, `term::facts`, `term::Placement`), [Models and math](models-and-math.md) (`model::Part`, `Facet`, `Emphasis`, `Level`, `math::MathForm`), [Hub Cards](hub-cards.md) (`hub::Graph`, `hub::Limits`, `hub::hubs_of`, `entry::EntryArgs`, `entry::View`), [Scholar bridge](scholar-bridge.md) (`scholar::Bridge`, `keep_artifact`, `READ_TOOLS`, `document_markdown`, `export_path`; `artifact::require_present`), [Service, CLI and storage](service-and-cli.md) (`require_service_up`, `compose_card_text`, `parse_card_text`, `open_existing_db`, `load_card`, `VERSION`); crates `serde_json`, `anyhow` |
| Used by | [Agent skills](agent-skills.md) (`skills/zt/SKILL.md`, `skills/zt/scripts/zt-mcp.ps1`, `scripts/install-agent-integrations.ps1`), [Digest scripts](digest-scripts.md) (`scripts/book-digest/zt-calls.ps1` and the compilers call tools through `zt-mcp.ps1`, including `get_register`), [Digest workflows](digest-workflows.md) (`scripts/book-digest/workflow/modules/zt-digest-lib.js`) |
| Tests | `src/mcp.rs` (`mod tests`), `src/read.rs` (`mod tests`, including `EXPLAIN QUERY PLAN` assertion for `COVERING INDEX links_term_target_source` and `NOT INDEXED` fallback), `tests/workspaces_mcp.rs`, `tests/term_structure.rs`, `tests/term_editing.rs` (the reads and writes an editor uses: `outbound`/`list_links` Term kind and label, tree counts and summaries, CLI and GUI authoring, the batch enum, and the write/preview check replies); tool-specific MCP coverage also in `tests/card_types.rs`, `tests/hub_cards.rs`, `tests/register_entries.rs`, `tests/math_units.rs`, `tests/model_levels.rs`, `tests/model_structure.rs`, `tests/self_sufficient_models.rs`, `tests/scholar_bridge.rs` |

## Concepts

- `MCP server` — the glossary term (`CONTEXT.md`): the server started with `zt mcp`, JSON-RPC over stdio, every Card operation as a tool, agent Access. Held by `Server` and `run()` in `src/mcp.rs`.
- `Access` — which Workspaces a client may change (`src/workspace.rs`). The server fixes `const ACCESS: Access = Access::Agent`; `Access::can_write` is true only for `Workspace::Agent`, `ensure_writable` fails with "the human workspace is read-only for AI agents; only the agent workspace can be changed", and `ensure_link_rewrites_allowed` refuses a rename mapping that would rewrite a `[[target]]` macro in a human Card's body ("this change would rewrite Links in human workspace Card `…`, which is read-only for AI agents").
- `Workspace` and `Zone` — `human` and `agent`; each with a Topic zone and a Literature zone. Tools take `workspace` as `human`, `agent`, or `all`, and `zone` as `topic`, `literature`, or `all` (`optional_workspace`, `optional_zone` in `src/mcp.rs`).
- `Card address` — a Location (`3/1|a`), Citation key (`Smith2024`), or Handle (`~7#4`). It is the `at` argument of most tools. The Filing Coordinate's Tree record gives the Card's Home even when a Handle was issued by another tree (`src/coord.rs`).
- `Card type` — `idea`, `event`, `finding`, `model`, `hub`, `term` (`CardType`); the `type` argument. A Term Card also takes the `term` argument (S07, #149): omitted creates a candidate list or preserves the name on an edit, null or a trimmed-empty string clears it, and a string sets the exact name (at most 40 scalar values, no `[`, `]`, `@`, `|`, backtick).
- `Term role`, `Term list`, `Term head`, `Term part` — the computed Term structure (S08, #150; [Cards, Workspaces and Links](cards-and-links.md)). A Term Card with no name is a `list`; a named Term Card that is an immediate Side successor of a list is a head (the wire role `card`); a named same-name Direct successor of a head or part is a `part`; any other named Term Card is `unfiled`. No read stores the role: `term::facts` recomputes it for every Card read, and `get_terms` reads one list whole.
- `Term use` — one stored `[[label@address]]` macro (S10, #151): the write validates it against a currently computed head and indexes it with `kind = 'term'` at the address, and `get_terms`, `get_card` and the Card reads publish the uses, labels and the two label/target faults. A label mismatch is advice and never rewrites the authored word. A read that projects text (`term_links: "label"`, S12, #154) shows the label the reader sees and leaves the stored macro untouched.
- `Model facet`, `Emphasis`, `Elaboration level`, `Math form`, `Hub level` — the `facet`, `emphasis`, `level`, and `form` arguments. `level` is one argument for both the model level (`concept`, `formal`) and the hub level (`line`, `topic`, `field`, `register`); `ops::parse_level_arg` splits it.
- `Plan` and `confirm` — destructive operations return `ops::Outcome::Confirm { confirm, lines }` until the caller repeats the call with the named confirmation text; `plan_or_done` in `src/mcp.rs` turns it into `{ applied: false, confirm, plan, next }`.
- `Snapshot` — a set of Cards with parsed text and its Link graph (`ops::Snapshot` in `src/ops.rs`). Search, the GUI and Session retain full archive Snapshots; indexed MCP views supply a selected context to the same calculations.
- `Register` and `Register entry` — the one Hub Card of level `register` in a Workspace, whose `## 词条` rows are terms with one to three Links to the Cards that carry their substance. `get_register` returns the disposable entry view `entry::View` builds: every target of every term (not only the first), each target's bounded authored body, origins, faults, the declared `词条分册` parts with their accepted initial-range labels, rows an earlier equivalent row already serves (`duplicates`), and the archive revision/identity. One label written with different destinations is one `ambiguous` fault that keeps every destination as its own entry, never a chosen sense. There is no concept database: the rows are the only association, and two accepted spellings are two rows with the same targets. `at` asks for one Card's `terms`: the rows that name it plus the accepted labels its own substantive title and prose state (a Card carries a term it writes, not only one a row links).
- `Scholar Archive bridge` — the signed, read-only connection to the Scholar Archive (`scholar::Bridge` in `src/scholar.rs`); the `scholar_archive_*` tools use it.
- `Artifact` and `Document link` — `![caption](artifact:<sha256>)` and `[label](scholar:<file_id>)`. `store_artifact` and `scholar_archive_artifact` return image Markdown. `scholar_archive_file` returns the Document link.

## Architecture

Transport, catalogue and argument adapters are in `src/mcp.rs`; `src/read.rs` supplies indexed request projections. Transaction writers and identified receipts belong to [Card operations](card-operations.md). The server adapter has five parts:

| Component | Items in `src/mcp.rs` | Job |
|---|---|---|
| Transport loop | `run()`, `read_bounded_line` | Reads stdin in bounded lines, skips blank lines, writes each reply as one line to stdout and flushes. Ends at EOF. |
| JSON-RPC dispatcher | `Server`, `handle_line`, `handle`, `request`, `RpcError`, `error_response` | Parses one message or a batch, separates requests, notifications, and client responses, and routes methods. |
| Tool catalogue | `INSTRUCTIONS`, `tool()`, `scholar_tool()`, `tool_definitions()` | The server instructions text and every tool's name, title, description, JSON Schema, and annotations. |
| Card tool handlers | `call_tool`, `archive_root`, `plan_or_done`, the argument parsers (`string_arg`, `optional_string`, `title_arg`, `optional_workspace`, `target_workspace`, `optional_card_type`, `optional_form`, `optional_facet`, `optional_emphasis`, `optional_zone`) | Check the service, parse arguments, call `ops::*`, `Snapshot`, and `hub::*`, and shape results. |
| Bridge tool handlers | `call_scholar_tool`, plus the `scholar_archive_artifact` branch at the top of `call_tool` | Open a `scholar::Bridge` and forward the call. |

```mermaid
flowchart LR
    Client["MCP client<br/>(Claude Code, Codex, zt-mcp.ps1)"] -- "JSON line on stdin" --> Run["run()"]
    Run --> HL["Server::handle_line<br/>(batch or single)"]
    HL --> H["Server::handle<br/>(request / notification)"]
    H --> R["Server::request<br/>(initialize, ping, tools/list, tools/call, ...)"]
    R -- "tools/list" --> TD["tool_definitions()"]
    R -- "tools/call" --> CT["call_tool"]
    CT -- "scholar_archive_*" --> CS["call_scholar_tool"]
    CT -- "scholar_archive_artifact" --> KA["scholar::keep_artifact"]
    CT -- "Card tools" --> AR["archive_root()<br/>= require_service_up"]
    AR --> OPS["ops::* / Snapshot / hub::Graph<br/>(ACCESS = Agent)"]
    OPS --> DB[("zt.sqlite3")]
    CS --> BR["scholar::Bridge"]
    KA --> BR
    KA --> ART[("archive artifacts/")]
    BR -- "signed HTTP" --> SA["Scholar Archive<br/>127.0.0.1:8765"]
    R -- "one JSON line on stdout" --> Client
```

`src/mcp.rs` handles each line before reading the next, so replies arrive in request order. The server retains its protocol state and Write scope for the connection. Tools that use the archive open it per request and can see committed changes from other clients.

## Interfaces

Identified `edit_card` also supports `owned_paragraph` with exact `text`, optional `replaces_receipt` and explicit `adopt_legacy` (default false). The source and paragraph are retained in the archive receipt; changed/ambiguous spans conflict. Mixed full-body/metadata edits are refused. Nested paragraph text counts toward the 1 MiB input cap. Single `edit_card` refuses this batch-only mode instead of ignoring it.

`apply_batch {preview: true, items: [...]}` validates the evolving transaction and returns ordered results, final `cards` and proposed `paragraphs` with derived `links`/`kinds`, then rolls back before returning. Explicit `preview`, `applied: false`, `complete` and base `archive_revision` fields distinguish a draft from a commit. The existing lean `src/read.rs::text_facts` projection reads uncommitted Cards and the synchronized transactional Link index. Preview Cards therefore carry the same Links, kind facts, parent and edge metadata as persisted scoped text reads; a new parser or connection would give a different view. The normal 8 MiB encoded reply bound also covers previews. An oversized preview is already rolled back when the server returns `read_limit`; normal apply results keep their existing shape. See [Card operations](card-operations.md) for ownership and preview validation.

A preview simulates each item in its own savepoint, so a Tree Lock or blocking Card-check refusal rolls back that item and the independent items after it keep running. The reply then carries `complete: false`, ordered `refusals` (`{index, op_key, client_ref, refusal}`, the same typed `card_locked` or `card_check` object the single-Card writers answer, so a Card-check entry keeps its `faults`, `diagnostics`, `zt_check_version` and `policy_hash`), `blocked` (`{index, op_key, client_ref, reason: "blocked_by_refusal", blocked_by: [item identity]}` for an item whose `@@` reference a refused or blocked item would have bound) and `scan: {items, checked, refused, blocked}`, so a client never treats the report as a fully checked plan. `results`, `cards` and `paragraphs` then describe only the items that really simulated or replayed. Every other failure (a validation error, a `write_conflict`, an unbound reference, an incomplete check) keeps its existing isError answer and rolls the whole request back, and a real batch stays fail-fast and atomic: it names its first blocking item and rolls everything back instead of aggregating.

A `preview: true` request may add `lean: true` (#226). The preview checks every item exactly as before, but each `results` entry is cut to `{op_key, client_ref, replayed, result: {address}}`, `cards` and `paragraphs` are empty, and the reply carries `lean: true`. A client uses it to scan a large plan for refusals without the bodies coming back, which keeps the reply inside the 8 MiB bound. `lean` without `preview: true` is refused. A preview also collects a `topic_exists` refusal as one `refusals` entry, as it does `card_locked`, `card_check` and `scope_refused`, so a client can probe a Topic creation without the whole preview failing.

The same tool supports an exclusive `preview_items` sequence when `preview` is exactly true. It accepts 1–1024 numeric, zero-based references and at most 8 MiB authored input, simulates the thin client's normal 64-item/1-MiB chunk bindings and replays existing receipts, then rolls back every simulated change. It aggregates Tree Lock and Card-check refusals and blocked dependents exactly as `items` does, across those chunk boundaries. `items` and `preview_items` cannot be combined. The JSON Schema exposes these two input alternatives; actual writes still require the original bounded `items` input. Complete sequence previews remain subject to the encoded reply limit.

`apply_batch` accepts `items` with `op_key`, `client_ref`, `tool` and `arguments`. Supported tools are `create_topic`, `create_literature`, `create_successor` and `edit_card`; a `create_successor` item may pass `before` with `kind: side` to file the new Card in the place of that Side child, shifting it and every later Side successor one label on inside the same transaction (S33, #182). A batch has 1–64 items and at most 1,048,576 UTF-8 bytes across authored title/body/text/BibTeX/base inputs. `@@name` resolves an earlier result in placement or authored input; forward/unknown references fail. Agent Access, artifacts, Link validation, base guards and model/type constraints use the ordinary write validators inside the evolving transaction.

Tree operations are items too (S3, #231): `move_card` (exactly one of `after`, `side_of`, `before`; `to` is refused, because an empty slot cannot follow a Card), `insert_card` and `delete_card` (with `into`). A batch that holds one is a tree-operation batch: `batch::Follow` reads every literal address (`at`, `before`, `after`, `side_of`, `into`, and the Links an authored title, body or text names) on the batch's start state and carries it through the renames of earlier items, a Side placement's included; a literal that names no start Card, or one an earlier item deleted (`card_deleted_in_batch`), is refused, and `@@client_ref` bindings follow the same renames. Every tree operation runs through `tree_ops::apply_tx` with the single tools' Access, Link-rewrite and Lock checks, all items share one `link_index::Changes`, and the batch refreshes Reverse links, Term uses and the revision once. Such a batch is confirmed by its plan (D2): a preview answers `plan` (`moved` and `deleted` in start addresses, `links_that_will_break`, `link_macros_rewritten`) and `plan_hash` (the archive revision and the canonical items); a real call without `confirm` answers `{applied: false, confirm: plan_hash, plan}` and writes nothing; a different hash answers `plan_changed`; the committed reply adds `applied: true` and the plan. Its request hashes cover the arguments as sent, an item that already holds its receipt is not translated, and a request that mixes old receipts with new items is refused, so a lost reply replays completely. At most 2,000 start Cards are renamed or deleted per batch (`MAX_TREE_CHANGES`), and `preview_items` refuses tree operations. A batch of only creates and edits keeps its old contract.

The response has ordered `results`, each retaining its operation key, client reference, exact write result and `replayed` flag. The write result also carries before/after authored fingerprints (a create has no before fingerprint). `src/batch.rs` stamps newly committed tree writes and `create_successor` Side-before writes that return `moved` with the finalized transaction revision in `results[].result.archive_revision`. Replay returns the original receipt revision. A Side-before create reports only Filing moves in `moved`. Receipts keep their original execution addresses. Later writes resolve live references through the stored `card_id`. Retired identities cannot bind a new target. A changed payload or changed resolved binding under an existing key fails. Any failed unseen item rolls back all unseen writes and receipts; previously committed receipts survive. The batch publishes one Link-index/Reverse-link update over the affected union and one Card revision. Each ordinary MCP create/edit uses the same `write_card_tx` parser and transaction writers. A rolled-back batch leaves no receipt, so a corrected request starts over instead of replaying a broken prefix. See [zt-digest](zt-digest.md) for the helper and compiler that drive this boundary in deterministic chunks and verify their outputs against the receipts.

An identified edit requires one `arguments.base_fingerprint` (authored SHA-256) or `arguments.base_receipt` (earlier operation key for the same Card). Its base excludes generated Reverse links and includes editable metadata. Stale/misaddressed bases return a structured tool error with `code: "write_conflict"`, address, observed body/fingerprint and `complete: false`. The server checks it within the write transaction. The existing single `edit_card` raw `base` contract is unchanged; batch-only guard fields are explicitly rejected on that single-operation path. Raw `base` is refused in a batch.

`src/batch.rs` accepts optional `arguments.card_id` and `arguments.auto_term_heads` on identified edits. The latter takes `{at, card_id, term}` entries. A replaced edit target or a missing, replaced, renamed, continued or opted-out head fails the edit with `write_conflict` in the same transaction. For operations that shift Filings, `Follow` translates start-state Handles and Filing Coordinates before resolving client references. A replayed create extends the scope only when its original parent passes the current scope under its live identity. See [Card operations](card-operations.md).

### The structured Lock refusal (S09, #132)

Every MCP writer reports one typed objection when an active Tree Lock forbids the effect: `{error: "card_locked", message, tree, cards, reason, hint}`, plus `sources` (the locked source Cards whose Links pin the target) and `locks` (`[{lock_id, tree}]`) when a Lock blocks. `tree` is the canonical blocking Locked tree's **root address**, `cards` the sorted, deduplicated affected Card addresses, and `reason` one of `edit`, `delete`, `move`, `create-inside`, `move-inside`, `pinned-move`, `pinned-delete`. `hint` names the owner action. The object travels in the existing tool result: `isError: true`, `structuredContent` carrying the fields and the text content holding the same JSON. It is mapped by downcasting `tree_lock::Refusal`, beside `read::Limit` and `batch::Conflict`; no client parses English to recover it. A Lock plan whose derived Link index disagrees refuses with the separate `index_integrity` object instead. The Workspace gate still answers first for an agent write to a human Card, and `plan_changed`, `already_locked`, `not_locked`, invalid arguments and integrity faults remain distinct outcomes. There is no MCP Lock tool: owner authority stays on the GUI routes.

A pure receipt replay is not a write. `apply_batch` checks the stored receipt before it runs any writer, so replaying a committed operation after the owner locks its result answers the stored `result` verbatim (with `replayed: true`), performs no Card mutation and adds no current Lock annotation to the historical receipt. A **new** `op_key` that asks for the same edit is refused with `card_locked`, even when the proposed text equals the stored text. A batch whose earlier items are valid and whose later item is refused rolls back every unseen Card, receipt, Topic allocation, Link row and revision inside its one transaction, while receipts committed before it survive; item count, authored-byte, local-reference and transaction bounds are unchanged.

### The structured write check (S04, #146)

Every MCP writer reaches `gate::check_proposed` inside its transaction. A successful write keeps its existing fields and adds `warnings` (`[{rule, fault, message, legacy}]`, the message/key bounded to 2000 characters for transport) and `check` (`{complete: true, rule_version, policy_hash, stage}`); the shell routes print the same lines, and the GUI returns them beside the save result.

A blocking write answers the typed `card_check` object instead of a generic message: `{error: "card_check", address, blocking, faults: [clipped lines], diagnostics: [structured faults], zt_check_version, policy_hash, message}`. `faults` are the checker's ordered human lines; `diagnostics` are the structured faults (`address`, `rule`, `fault`, `key`, `message`, `severity`, `legacy`, `scope`, plus `truncated: true` when a long `message` or `key` was clipped); the human `message` starts `card_check: N blocking fault(s)` and repeats the fault lines. It travels in the existing tool result (`isError: true`, `structuredContent` carrying the fields), mapped by downcasting `gate::Refusal` beside `tree_lock::Refusal`. A real `apply_batch` refusal adds `item {index, tool, op_key}`, prefixes the message with `batch item N (tool): `, and rolls back the whole batch, receipts included. A `preview` instead collects that `card_check` object as one `refusals` entry, keeps checking the independent items and answers `complete: false` (S05, #147); a dependent item's `@@` reference to the refused candidate is named in `blocked`, never resolved against an invented address. An unreadable policy/stage or an over-budget context answers `check_incomplete` (`reason` `policy`, `stage` or `context_budget`) instead of a pass. The archive's `gate.stage` decides whether a policy `block` refuses (`enforce`) or is reported as advice (`advisory`, the rollout default); mandatory envelope/Link/Access/Lock invariants refuse in both stages.

### Indexed and bulk read views

In `src/read.rs`, `MATCHED_LINK_TARGETS` uses a `CROSS JOIN` to keep resolved target rows on the outer side of the live identity lookup before expanding their Handles (P2-D1). `get_tree`, `get_terms`, `list_trees`, `get_model`, and `get_tree_models` return `archive_revision` and `archive_identity` from the same read transaction as their data. Each model report from `get_model` and `get_tree_models` also includes `head.card_id` (F15/R2-01).

`src/read.rs` opens the existing SQLite archive and resolves each exact stored address, Handle, or Coordinate, including `place:<uuid>` bookmarks. Resolution reads identity and Home before fetching Card bodies. Both `get_card` and `get_cards` report `requested`, `card_id`, and the Card's current Home in `tree`. A Coordinate input also reports `coord_id`. Single-Card reads add the `station` projection.

`get_cards` resolves each distinct spelling once and computes the projection once per canonical address. It then emits the hits and misses in request order, including repeats. `missing_coordinates` describes surviving Coordinates of deleted Cards and includes their Card ID, host Tree, and last address and title. `removed_coordinates`, when present, identifies requested bookmarks or Coordinate IDs for retired placements.

`list_links` and `list_broken_links` in `src/read.rs` resolve stored addresses and live Handle aliases in SQL. `list_links` takes the first indexed occurrence of each pair and parses a source body once if it needs Term labels. `list_broken_links` retains each broken occurrence and caches the current Term-head check by canonical target address within the request.

`get_cards` also returns `archive_identity: {id, path}` from the same read transaction. `id` is the existing random 128-bit `metadata.archive_id`, retained as its original 32 hexadecimal characters; `path` is the resolved archive directory. An empty address list provides identity/revision without Card bodies. Reads validate the stored identity and refuse a missing/malformed value rather than generating one. Replacing the database at the same path produces a different identity; a consistent SQLite restore preserves it, and deleting every Card still keeps it (	ests/workspaces_mcp.rs proves it through zt del --all, the command that replaced zt clear). Ledger binding must compare identity as well as path and verify actual outputs after restoration. No second identifier or new metadata table is introduced.

`get_cards` also returns `check_contract` (S06 / #148): the stable rule version, the diagnostic schema and applicability version, the checker build, both Workspaces' effective policy and its SHA-256 hash, the checker's limits, the write-gate stage, the archive identity plus the read's revision, and the syntax capabilities (`term_links`, `term_cards`). The empty-address read therefore publishes every fact a self-check needs to decide whether its own rules and policy are the gate's (see [Service, CLI and storage](service-and-cli.md#the-published-check-contract-srcreadrs-s06--148)). The MCP `initialize` result additionally declares `zt_check_version` and the three contract versions of the proxy build; a client compares that declaration with the read reply's contract, because a stdio proxy and the daemon can be different builds.

`src/read.rs` owns per-request SQLite read transactions for `get_card`, `get_cards`, `get_tree`, `get_terms`, `get_model`, `get_tree_models`, `list_trees`, `list_links`, `list_broken_links`, `list_workspaces`, `get_hub`, `list_hubs`, and `get_register`. Each reader uses `open_existing_db` and propagates connection or query errors. An absent database fails at open without creating `zt.sqlite3`. An existing file without the required schema fails on query. The module has no persistent cache. It supplies a selected context to `Snapshot::from_cards` (or `Snapshot::from_cards_aliased` in `get_tree_models`), reusing the existing model/build/math calculations; the GUI and Session keep their full Snapshot lifecycle and remain the independent oracle (`tests/tree_models_and_reads.rs` verifies `get_tree_models` against the live GUI `Snapshot::read` oracle). `Scope::children()` queries `coordinates_by_parent` when live `card_identity` exists for the parent and falls back per-parent to the legacy `cards` range scan for raw-SQL fixtures.

`src/read.rs::links` binds scoped and paged `list_links` answers to `archive_identity` and `archive_revision`, including empty results. It resolves Handle aliases for the target and Workspace filters. Pagination uses `next_cursor`, which binds the last source and occurrence ordinal to the revision. The cursor is applied after grouping so a later occurrence does not reappear on another page. Requests with `targets`, `cursor` or `limit` also receive `source_id`, `source_address`, `target_id` and `target_address`.

Reads project Term links only when asked (S12, #154; design 10.4): `read::TermLinks::{Raw, Label}` decides whether `body` and `text` keep the authored macro or carry the visible prose from the shared `zt_check::text::strip_term_links`. The `excerpt` is a display summary and always carries the visible prose (S29, #171): a map node, tree row or search row never shows a Term use's hidden address, in either mode. `Raw` is the default and every other read path (batch previews, models, hubs, registers, dump and export) keeps it; `Label` marks the reply with `term_links: "label"`, so projected text is identifiable and is never an edit base or a fingerprint input. `statement_fingerprint` and `restatement` are always computed from the raw authored body, so both modes answer the same fingerprint for one Card.

Ordinary Card reads load the requested Card, indexed inbound/outbound neighbours, immediate navigation and relevant hub bodies. The request-local `Scope` collector expands the requested model's members and, for a requested Theory report, its units. Boundary models supply ownership, citation and title context without recursively expanding unrelated neighbours' models. Shared owners/members, external premises, incoming users/theories and plain citers' users remain present for the existing build/math reports. A tree summary loads the exact tree and its one-hop references, without computing every model. Contexts of at least 200 Cards produce a `zt.log` entry with Card count, revision and elapsed milliseconds; required context is not truncated to meet a latency target.

| Read | Contract |
|---|---|
| `get_cards({addresses,view?,term_links?})` | At most 200 addresses. Default `full` has the Card content fields of `get_card`; `text` returns title/body/text, BibTeX, type/facet/emphasis/level/form, the exact Term `term`/`term_role`/`term_list`/`term_uses` facts on a Term Card (S14, #161), Workspace, the derived `restatement` navigation role and the exact `statement_fingerprint`, and basic identity without model/hub calculations. It also supplies cheap summary facts (`excerpt`, `edge`, valid `links`, the announced `kinds`, `term_use_targets`, and `parent_address`) from the existing parser/index so scoped digest clients need no tree scan for them. `links` keeps every authored target; `kinds` names only the announced relations (a plain reference and a Term use are left out); `term_use_targets` names the targets reached with a Term use, which is no reasoning Link (S16, #158). `cards` preserves request order and duplicates for found addresses; `missing` preserves missing request occurrences. `complete` is false if any address is missing. Includes one `archive_revision` and the persisted `archive_identity`. `term_links: "raw"` (default) returns the authored macros in `body`/`text`; `term_links: "label"` returns the visible prose (`strip_term_links`, S12, #154) and adds `term_links: "label"` to the reply and to each projected Card. The `excerpt` is projected in both modes (S29, #171). |
| `get_tree({tree,bodies?,term_links?})` | Existing summary fields plus `archive_revision` and `complete`. Each summary carries the same `links`/`kinds`/`term_use_targets` triple (S16, #158). A Term Card summary adds its exact `term` name, `term_role`, `term_list` and `term_uses` (one small chain walk and one count per Term Card; S14, #161). With `bodies: true`, each summary adds `body`, `text` and `bibtex`. Exact root plus indexed `<tree>/` range, followed by existing membership filtering and ZET address ordering; case and `_` in Citation keys do not broaden selection. `term_links: "label"` projects the body and stored text and marks the reply and each Card (the excerpt is already projected in both modes, S29); it requires `bodies: true`, because a summary has no body to project. |
| `get_terms({at})` | One Term list read whole in one transaction: the list Card, its subtree's Term Cards and every stored Term use. No page bound and no silent truncation; an oversized encoded reply hits the same 8 MiB limit as the other bulk reads. See [Behaviour → get_terms](#get_terms). |
| `get_tree_models({tree,heads?,include_bodies?,expected_archive_revision?})` | Bulk model report for one tree (D4/D8, `docs/digest-automatic-acceleration-proposal.md`): opens one read transaction, checks `expected_archive_revision` (failing with typed `code: "revision_drift"` on mismatch), loads the tree plus one-hop cross-tree/incoming boundary Cards into one `Snapshot::from_cards_aliased()` and one `ModelIndex`, and returns `models` (each identical to `get_model`), optional `head_cards` (when `include_bodies: true`), `missing`, `archive_revision`, `archive_identity`, and `complete`. Subject to the same 8 MiB `read_limit` bound. |
| `export_titles({workspace?,zone?,tree?})` | `titles` contains address, `card_id`, tree, Workspace, type, facet, title, additive `level` on Model rows (including `null`, omitted on non-Model rows; Phase 3A `P3-3`), and the `restatement` role for `## 同述入口` navigation. Optional `tree` filters in SQL to the exact root plus `<tree>/` range (D6). `src/read.rs` reads the stored `card_title` and `is_restatement` columns and parses a Card body only if either stored value is missing; unfiltered exports (`tree.is_none()`) read `LockView::read(&tx, None)` without chunked `IN (...)` queries and sort with precomputed `model::address_sort_key` keys (Phase 3A `P3-1E`). `count`, `complete`, and `archive_revision` describe the selected result. |
| `book_audit_edges({tree,extra_addresses?,include_workspace_facts?})` | Read-only tool in `src/mcp.rs`. `src/read.rs` returns canonical indexed edges incident to the tree or supplied addresses, external endpoint metadata and audit classification inputs without loading Card bodies for the edge projection. `book_structure_candidates` uses three unary `+` predicates to keep the `location` range index, and `book_audit_term_and_cited_addresses` prefilters Cited bodies on `编号` + `文献` in one scan. Optional boolean `include_workspace_facts` (default `true`; non-booleans rejected) returns only `{archive_revision, archive_identity, tree, edges, external_endpoints, workspace_facts_omitted: true}` when `false` for steady-revision batch reuse (Phase 3A `P3-1C`). |
| Indexed lists | Workspace SQL counts and occurrence-based Broken link counts; roots with range counts for trees, including `terms` (S14, #161); distinct source-target pairs for `list_links`, where a pair whose first authored occurrence is a Term use also carries `kind: "term"` and the authored `label` from its source body (S14, #161); candidate-first `list_broken_links` resolves distinct target spellings first, classifies valid Term heads in Rust via `term::head_addresses`, and loads/parses source bodies only for broken candidate occurrences (plus `missing_mounts`; Phase 3A `P3-1A`). |
| Hub policy | Global policy enumerates Card metadata/title lines, Topic Card bodies (a Topic body carries its `## 入口` entry section), Hub Card bodies and indexed relationships once. It does not load ordinary bodies. The existing `hub::Graph` computes levels, faults, coverage, candidates, the entry sections and policy results using that input. When `at.is_none()`, `list_hubs` runs two independent indexed `EXISTS` probes (`cards` partial hub index + `trees` topic role, with legacy `is_topic = 1` fallback) and skips `hub_read` when both are empty (Phase 3A `P3-1B`). |
| `get_register` / `get_hub` on a register | The same one-pass hub read (every Card's heading line, every Hub Card's and Topic Card's body, the Link index) inside one transaction, plus the authored bodies of the register's term targets and declared parts and of every immediate Side successor of the register, which is how an undeclared part is told from an ordinary Card (D049, D182: a deliberate projection extension, because ordinary bodies are not otherwise loaded). `src/entry.rs` projects each target within the fixed bounds (1,200 characters and 24 lines), pages the entries, and adds `archive_revision`/`archive_identity`. It also scans the Workspace for `## 同述入口` sections and resolves each confirmed entry to its terminal substantive Card, reporting a malformed, self-, missing, cross-Workspace, non-substantive, chain or cycle section as a `restatement` fault that records no confirmed row (#107 S08). With `at`, it reads that one Card's authored body to derive the terms the Card itself states (§9.1 D196); no other ordinary body enters the read. On a register, `get_hub` keeps the hub policy's own `faults` (H5's row checks and H8's line reasons) beside the entry view's row, part, restatement and ambiguous-label faults, with a row fault both check listed once (D276: the existing report fields remain). No cache. `get_register` checks register addresses in the requested Workspace first and skips `hub_read` when the register is missing or duplicated. |
| `get_hub` (any level) · `one-book` evidence | `get_hub` checks the exact stored address and Card type before loading the Hub graph. It then uses the same one-pass hub read plus the authored bodies `one-book` advice needs (D166): the members of the hub the request names and the accepted register's term targets in its Workspace, at most 800 addresses. A Card beyond that bound keeps unknown source evidence, so the advice stays absent rather than guessed. `list_hubs` loads no such bodies, so its hub summaries carry no `one_book` advice. |

The text view also returns `outbound_count`, the number of distinct authored Link targets including Broken links. Repeated occurrences count once and fenced text does not count, matching `get_card.outbound.length`. The existing indexed query uses a left existence join to retain this count while still returning only valid targets in `links`/`kinds`. This preserves the digest's structure/index ownership guard without calculating the full Card view.

### The active Lock facts a read carries (S03, #126)

Every Card object and Card summary names the active Locks that govern it, additively and from the same read:

- `lock` is `null`, or `{lock_id, tree, since}` where `tree` is the Locked tree's **root address** and `since` its UTC start. An unlocked Card always answers `null`.
- `pinned_by` lists the sorted, deduplicated roots of the Card's active Link pins. A Card with no Link pins answers `[]`. Several members of one Locked tree name that root once. A Card can be a member and a pinned target at the same time.
- `writable` reports the client's permission to edit the Card's text based on its owner Workspace and Home Lock. Both Link pins and Coordinate pins are enforced for filing changes and deletes, including when a filing change keeps its Handle (`src/tree_lock.rs`).

The fields appear on `get_card`, both `get_cards` views (the lean `text` view answers exactly what `full` does, at the same revision), `get_tree` with and without `bodies`, `search_cards` rows in both modes, `export_titles` rows (which destination planning reads) and, as `locked: true|false`, on `list_trees` rows. The existing Card `tree` field keeps the tree id and `root` keeps its meaning. Model and hub reports name their Cards with bare `{address, title, …}` references and are unchanged; `ask_box`'s and entry search's selection and ranking rules are untouched, so the annotations they return are descriptive only. `get_cards`' `text` view reads one `LockView` for the whole request, so a lean read issues no query per Card.

The encoded tool result for `get_cards`, `get_tree`, `export_titles` and `get_terms` has an 8 MiB limit, counting both pretty text and structured content. A limit error has `isError: true`, `error`, `code: "read_limit"`, `limit_kind` (`addresses` or `reply_bytes`), `limit`, `actual`, and `complete: false`; it returns no partial Cards. The caller reduces its chunk. If several reads have different revisions, callers retry once or record a changing view. Unknown bulk view values/types, malformed addresses arrays and nonboolean `bodies` fail explicitly.

### Command and client config

```text
zt mcp [--scope literature|open] [--allow <file>] [--beneath <file>]
```

Dispatched as `[cmd, rest @ ..] if cmd == "mcp" => mcp::run(rest)` in `src/main.rs`. The arguments declare the connection's **Write scope** (see below); without them the connection is open with no allow list, exactly as before the Write scope existed. `WriteScope::from_args` (`src/scope.rs`) parses them before the first message: an unknown argument, an unknown scope, a flag without its value or an unreadable list file ends the process with an error on stderr, so a client never runs in a wider scope than it asked for. It does not need the service to be up to start or to answer `initialize` and `tools/list`.

### The Write scope (D1–D9, #225)

One connection's limit on which agent Cards it may change, on top of Access and Locks (`CONTEXT.md`; `docs/agent-write-scope-proposal.md`). `Server` holds one `scope::WriteScope`: its kind, its allow list, its beneath list and the Cards this connection made. `WriteScope::check(conn, tool, args, made_here)` runs for every writer: inside the write transaction for `create_topic`, `create_literature`, `create_successor` and `edit_card`; before the plan for `edit_literature_metadata`, `delete_card`, `move_card` and `insert_card` (which open their own transaction; the check reads only the named addresses and the named Card's type); and in `batch::apply_item` for every `apply_batch` item after the receipt check (a pure replay is not a write), on the resolved arguments.

- **Literature scope** (`--scope literature`): refuses `create_topic`; any write whose `at`, `before`, `to` or `into` is a Topic-tree Card (reason `topic_tree`); `type: hub` and an edit, move or delete of an existing Hub Card (`hub`); and authored `title`/`body`/`text`/`owned_paragraph.text` that links a Topic-tree Card (`topic_link`; Term uses by their target, the generated Reverse links ignored). The address and link facts come from `zt_check::scope` (`is_topic_address`, `topic_links`), the same code the `zt mcp` client uses.
- **Allow list** (`--allow <file>`, one address per line): a Card may change when it is listed, when this connection made it (`made`: creates of committed requests and replayed create receipts), or when an earlier item of the same request made it (`made_here`). `create_topic`, `create_literature`, `edit_literature_metadata`, `set_literature_type`, `move_card`, `insert_card` and `delete_card` are refused (`structural`), and so is `create_successor` with `before` (`renumbers`). Other cases answer `not_listed`.
- **Beneath list** (`--beneath <file>`): a listed earlier Card takes only a new Side successor; a Direct successor or an edit answers `beside_only`.

Style writes check the scope in the same transaction as the mutation. Literature scope permits a Card style binding when the live Filing Coordinate is in a Literature tree and the stored Card type permits it. It refuses Hub Cards with `hub`, other Home trees with `topic_tree` or `connection_tree`, definition writes with `library`, and Tree style writes with `tree_style`. An allow or beneath list limits styling to listed or newly made Cards. A beneath anchor alone receives `not_listed`. Definition and Tree style mutations receive `structural` under those lists.

A refusal is the typed `scope_refused`: `{error, message, tool, at, scope, reason}`, carried in `structuredContent` with `isError: true` and mapped by downcasting `scope::Refusal` beside `card_locked`. A real batch stops on it, adds `item {index, tool, op_key}`, prefixes the message with `batch item N (tool): ` and rolls back; a preview collects it as one `refusals` entry, keeps simulating independent items and names dependents in `blocked`. Nothing a refused call names is stored. The made Cards belong to one connection only: a new `zt mcp` with the same list starts with none, except the creates it replays.

### The Topic title rule (D7, #225)

For agent Access, `create_topic` (a single call or a batch item, inside `write_card_tx`) refuses a title whose key (whitespace, punctuation and symbols removed, lower case: `zt_check::scope::title_key`) equals an agent Topic's key. When the owner lowers the threshold below 1, it also refuses a title whose character-bigram Dice similarity with one (`zt_check::scope::similarity`) reaches it. The refusal is the typed `topic_exists` `{error, message, title, root, existing_title, similarity}`. It holds in every scope and runs under the edit lock, so two writers cannot both pass it. The threshold is the archive metadata row `scope.topic_similarity` (default 1.0: equal keys only; at 0.8 the rule already refuses `Topic 1` beside `Topic 0` and `Unrelated 0` beside `Related`), set with `zt config set scope.topic_similarity <0..1|default>`; it is not a `gate.*` row, because every `gate.*` row is read as a Card-check policy override. Human Topics do not count, and the GUI is not affected.

`.mcp.json` registers the server for Claude Code in this repository:

```json
{
  "mcpServers": {
    "zt": { "type": "stdio", "command": "zt", "args": ["mcp"] }
  }
}
```

It expects `zt` on `PATH`. `scripts/install-agent-integrations.ps1` approves this entry (`enabledMcpjsonServers`) and also registers the same server at user scope with the absolute `zt.exe` path, so tools appear as `mcp__zt__<tool>`.

### JSON-RPC methods

| Method | Params | Result |
|---|---|---|
| `initialize` | `protocolVersion` (optional) | `{ protocolVersion, capabilities: { tools: { listChanged: false } }, serverInfo: { name: "zt", title: "ZT slip-box", version: crate::VERSION }, zt_check_version, check_contract: { rule_version, diagnostic_schema, applicability_version }, instructions: INSTRUCTIONS }`. The version is the requested one when it is in `PROTOCOL_VERSIONS` (`2025-11-25`, `2025-06-18`, `2025-03-26`, `2024-11-05`), else `2025-11-25`. `zt_check_version` and the three contract versions are this stdio build's declaration (R0198); the authoritative contract for a check comes from the running service's `get_cards` reply. |
| `ping` | none | `{}` |
| `tools/list` | ignored | `{ tools: tool_definitions() }` (no pagination) |
| `tools/call` | `name` (string), `arguments` (object, default `{}`) | an MCP tool result (see below) |
| `resources/list` | ignored | `{ resources: [] }` |
| `resources/templates/list` | ignored | `{ resourceTemplates: [] }` |
| `prompts/list` | ignored | `{ prompts: [] }` |
| `notifications/initialized` | notification | Advances `AwaitInitialized` to `Ready`. Sends no reply. |
| any other notification | notification | no reply |

### Error codes

| Code | When | Message |
|---|---|---|
| `-32700` | the line is not JSON | `parse error: <serde error>` (id `null`) |
| `-32600` | a message is not a JSON object | `invalid request: expected a JSON object` (id `null`) |
| `-32600` | a message has an `id` but no string `method` | `invalid request: missing method` |
| `-32601` | unknown method | `method not found: <method>` |
| `-32002` | a request arrives before its handshake step | `server not initialized: send initialize first` or `server not initialized: send notifications/initialized first` |
| `-32602` | `tools/call` without a string `name` | `missing tool `name`` |
| `-32602` | `tools/call` whose `arguments` is not an object | `tool `arguments` must be an object` |
| `-32602` | `tools/call` with a name not in `tool_definitions()` | `unknown tool `<name>`` |

A tool that runs and fails is **not** a JSON-RPC error. `tool_result` returns `{ content: [{ type: "text", text: <pretty JSON> }], isError: true, structuredContent: { error: "<anyhow chain>" } }`. A tool that succeeds returns the same shape with `isError: false` and its value as `structuredContent` (only when the value is an object) and as pretty-printed text.

### Server instructions text

`INSTRUCTIONS` in `src/mcp.rs` is sent in the `initialize` result; clients show it to the model. In order, it states:

1. The two Workspaces (`human` read-only, `agent` read-write), their two Zones, address forms, and that Links cross Workspaces but Cards and trees never move between them.
2. The owner's Lock policy (S17, #140): a Card whose `lock` is set belongs to a locked tree; the agent reads and links it normally and continues the thought in another, unlocked tree; only the owner changes Locks, and a Card lock never widens Access; a `card_locked` tool error is a destination decision and a planning error, not a transient failure, so it is never retried, answered with a different Access, worked on through the database or replaced by another client's write path. Beside it (S28, #170): an accepted write may carry `warnings` (advice), which are kept; a `card_check` error is content to fix inside the task's limited fix rounds, never resent unchanged or silenced with a synonym or relation-word change; and the archive's `gate.stage` decides whether a quality rule refuses, with no client flag overriding it. Beside it (#227): the connection may carry a Write scope fixed at its start (a Literature scope, an allow list, or both); a `scope_refused` error names the tool, the address and the reason and, like `card_locked`, is a planning stop that is never retried or routed through another client; a new agent Topic whose title another agent Topic has is refused with `topic_exists`, and the Card is filed under that Topic.
3. Where to start (`list_workspaces`, `list_trees`, `get_card`, `search_cards`, `create_topic`, `create_literature`, `create_successor`), and that `search_cards mode: entry` ranks ways in first exactly as the GUI does while an omitted mode keeps the plain order.
4. Card types: Idea, Event, Finding, Model, Hub, and Term Cards, set with `type`; a Term Card names its term with `term`, and a Term list's rows, heads, parts, uses and faults are read with `get_terms` (a role is computed, never stored). A named Term Card follows the authored template the checker's T rules read: the `术语：`/`原文：`/`不用：`/`类别：`/`首次定义：` head lines, the fixed section order ending with `来源：[[book]] locator`, and `自动链接：否` plus a required `自动链接理由：` to keep the term unlinked; a continuation part starts with `类别：`/`续：[[head]]` and is titled `推导（续 k/n）：…`. A direct Term use is written `[[label@address]]`: the label is the word in the sentence (1–40 characters), exactly one `@` separates it from a Regular Location, the address must name a Term head, a new use on any other Card is refused, and a label that differs from the head's name is reported as advice and never rewritten (S10, #151).
5. Models: the Model Card, Model parts with `facet` and `emphasis`, Math forms (the unit forms with their fixed facet set, and `theory`), cited premises versus reach-ins, `特例`, the `math` report, and the elaboration `level` (`concept`, `formal`).
6. That a part belongs to the Model Card it is filed under and to every Model Card that links it.
7. Relation kinds by the words before a Link (`依赖`, `基于`, `例示`, `案例`, `印证`, `对照`, `区别`, `放宽`, `推广`, `对应`, `类比`, `参照`, `反驳`, `批评`; `引出` and no word give a plain reference).
8. What `get_model` reports: parts, relations, loose parts, neighbours, `build` order, `chains`, and the faults `closure`, `forward`, `unanchored`, `beyond_level`; that a model rests on parts, not on a whole Model Card; `insert_card` with `before` for a missing step.
9. Hub Cards: the `- [[address]]：…` line format, hub levels and where each is filed, the `邻近` group, `get_hub` and `list_hubs`; `move_card` `before` and `alone`.
10. The Card language (one statement per sentence, no semicolons, active voice, one term per meaning), TeX and ```` ```chart ```` fences.
11. That `delete_card`, `move_card`, `insert_card`, and Citation key renames return a plan first and need the `confirm` text.
12. The `scholar_archive_*` tools: file a used paper as a Literature Card with its DOI; take figures with `list_work_artifacts` then `scholar_archive_artifact` and paste the returned `![caption](artifact:<sha256>)`; write Document links `[label](scholar:<file_id>)`, which `scholar_archive_file` returns as `link`.

The text partly repeats `skills/zt/SKILL.md` and `CONTEXT.md`. When a Card rule or a tool changes, update the three together. The Lock paragraph names no GUI route and no token: the owner's own unlock action stays outside the agent's instructions.

### Tools

`list_card_styles(workspace?)` lists both Workspace libraries by default and reports assignment counts. `create_card_style`, `update_card_style`, and `delete_card_style` manage agent definitions (`create_card_style` refuses `workspace: "human"` explicitly; `update_card_style` refuses with `surface_style_conflict` if stripping `svg` would give any Card two surface styles). `add_card_style`, `remove_card_style`, and `set_card_surface` accept a Location, Citation key, Handle, `place:<coord_id>`, or live Card ID in `at` or its alias `target` (`set_card_surface` requires `style_id` and accepts `null` for Plain; `add_card_style` refuses a second surface style with `surface_style_conflict`). `set_tree_style` accepts a Tree key or stable ID, where an omitted or null `style_id` clears the binding.

`get_card`, both `get_cards` views, `get_tree`, `get_connection_tree`, and `list_coordinates` report style and live Home tree facts as `style_ids` (sorted array) and `tree_style_id` resolved from a response-level `styles` dictionary (and `get_card` includes `archive_revision`). `can_style_card` and `can_style_tree` reflect both Workspace Access and any active `WriteScope` (`--scope literature`, `--allow`, `--beneath`).

Every tool's `inputSchema` is an object with `additionalProperties: false`. `tool()` sets the annotations `readOnlyHint` and `idempotentHint` to the `read_only` flag, `destructiveHint` to the `destructive` flag, and `openWorldHint: false`; `scholar_tool()` makes a read-only tool with `openWorldHint: true`. "RO" below means `readOnlyHint: true`; "D" means `destructiveHint: true`. Unless a row says otherwise, every Card tool first calls `archive_root()` and fails with "the ZT service is not available; run `zt up`: …" when the service is down.

#### Read tools (both Workspaces)

| Tool | Hints | Arguments (required in bold) | Result | Errors |
|---|---|---|---|---|
| `list_workspaces` | RO | none | `{ workspaces: [{ id, label, access: "read-only" \| "read-write", zones: { topic: { trees }, literature: { trees } }, cards }], cards, broken_links }` | service down |
| `list_trees` | RO | `workspace`, `zone` (`topic`, `topics`, `literature`, `all`) | `{ trees: [{ tree, root, workspace, kind, title, excerpt, count, events, findings, models, terms, locked, … }] }` from `Snapshot::trees`; `locked` is whether an active Tree Lock governs that tree, and `terms` counts every Term Card of the tree (S14, #161) | `unknown zone`, unknown workspace |
| `get_tree` | RO | **`tree`** (a tree id or any address in it), `bodies`, `term_links` (`raw` default, `label`; needs `bodies: true`) | `{ tree, root, workspace, zone, title, cards: [Snapshot::summary] }`, each summary carrying `lock`, `pinned_by` and, on a Term Card, `term_role`, `term_list` and `term_uses`; a projected read adds `term_links: "label"` to the reply and to each Card | "tree `x` does not exist"; "get_tree projects bodies only; pass bodies: true with term_links: \"label\", or omit term_links"; unknown `term_links` value |
| `get_card` | RO | **`at`**, `term_links` (`raw` default, `label`) | `{ address, tree, workspace, writable, kind, type, term, term_role, term_list, term_uses, facet, emphasis, level, form, model, hubs, title, body, text, bibtex, citation_key, lock, pinned_by, parent, direct, sides, outbound, inbound }`; the three `term_*` facts are present only on a Term Card. `term_links: "label"` returns the visible prose in `body`/`text` and adds `term_links: "label"`; `statement_fingerprint` stays computed from the raw body | "card `x` does not exist"; unknown `term_links` value |
| `get_terms` | RO | **`at`** (a Term list, any Card under one, or a tree that holds exactly one) | `read::terms` → `term::structure`: `list`, `title`, `workspace`, `tree`, `rows` (source order with `term`, `avoid`, `meaning`, `defined`, `heads`, `published`), `row_duplicates`, `heads` (`address`, `term`, `title`, `role` `card`, `parts`, `uses`), `parts` (`head`), `unfiled`, `uses` (`source`, `source_title`, `target`, `label`, `count`), `faults`, `coverage` (`rows`, `raw_rows`, `published`, `missing`, `heads`, `parts`, `unfiled`, `uses`), `complete`, `archive_revision`, `archive_identity` | "card `x` does not exist"; "`x` is not a Term list and is not under one"; "tree `t` has no Term list"; "tree `t` has N Term lists (…); name the one to read"; "get_terms reads the whole list and takes no page bound; remove `<arg>`"; the typed `term_placement` (`reason` `depth` or `cycle`) |
| `book_audit_edges` | RO | **`tree`**, `extra_addresses` | Indexed incident edges, external endpoint metadata, audit classification inputs, `archive_revision` and `archive_identity` | invalid arguments or read failure |
| `get_model` | RO | **`at`** (Model Card or Model part) | `Snapshot::model(at)` with `head.body`, `head.card_id`, each `parts[].body`, `archive_revision` and `archive_identity` added | "card `x` does not exist"; "`x` is not a Model Card or Model part; set type `model` first" |
| `get_hub` | RO | **`at`**, `max_groups`, `max_lines`, `min_reason`, `topic_min`, `line_min`, `neighbour_links`, `entry_offset`, `entry_limit` | `hub::Graph::report(at, limits)` with its advice (`mirror`, `candidates`, `unreached`, and `one_book`: a cross-book treatment an accepted register term links to a member, with its address and source, `unknown` for evidence the read cannot see); on a register, plus the flattened entry projection of `get_register` (the two page arguments apply to that projection only), and its `faults` keep the hub policy's own line checks beside the entry faults (a row fault once) | from `hub::Limits::from_args`, `entry::EntryArgs::from_args`, and `report` |
| `list_hubs` | RO | `workspace` and the same six limits | `hub::Graph::list(workspace, limits)`: the hub graph, `entries` (each Topic body's `## 入口` section with its `valid` flag and fault), and `missing` (which skips a topic hub a valid entry section replaces) | as above |
| `get_register` | RO | **`workspace`** (`human` or `agent`), `entry_offset`, `entry_limit` (default 200, clamped to 1–1000), `at` (one Card address) | `read::register`: the register's entry view — `register`, `title`, `entries` (every target of every term with its bounded authored body), `parts` (label, address, title, place, row count), `duplicates`, `faults` (row; part: `part-place`, `part-missing`, `part-hub`, `part-duplicate`, `part-nested`, `part-unlisted`, `part-label`; restatement; and one `ambiguous` fault per label with different destinations), `complete`, `terms_by_card`, `restatements`, `bounds`, `archive_revision`, `archive_identity`, and, with `at`, `terms_at` and `terms` (the accepted terms that Card carries: its register rows and the labels its own substantive title and prose state, §9.1 D196); a register-less Workspace answers `register_missing: true` with no entries | unknown workspace; from `entry::EntryArgs::from_args` |
| `search_cards` | RO | `query` (required unless `type` or `form` is given), `mode` (`plain` default, `entry`), `type`, `form`, `workspace`, `limit` (default 30, clamped to 1–200) | omitted or `mode: plain`: `{ results: Snapshot::search_in(...) }`, the existing order and shape. `mode: entry`: `entry::search` (`results` with `role`/`rank_tier`/evidence and the fold fields `folded`/`member_total`/`representative`/`members`/`members_truncated`, `total`, `row_total`, `folded_total`, `workspaces`, `types`, `registers`, `register_missing`, `register_faults`, `bounds`, `scanned`, `archive_fingerprint`) — the same value the GUI's `/api/search mode=entry` returns. An empty query keeps the existing type/form listing in either mode. | "missing string argument `query`"; ``unknown search mode `x`; expected plain or entry`` |
| `ask_box` | RO | **`question`** (nonblank, at most 512 Unicode characters), `workspace` (`human`/`agent`/`all`, default `all`), `limit` (5 to 9, default 7, clamped) | `read::ask` → `entry::gather`: one unsaved Spread proposal — `question`, `workspace`, `limit`, `matched_terms` and `terms` (each with its first occurrence `at`, register `origins`, and `targets`), `ambiguous_terms`, `fallback` (`kind: bigram`, `confidence: low`, `explanation`, `matched`), `registers`, `faults`, `held`, `spread` (`name`, `question`, `cards` with `x`/`y`), `cards` (each with `term`, `origin`, `via_hub`, `depth`, `seed`, `path`, `statement`, `reason`, `authored_fingerprint`, `position`), `reasons`, `threads`, `excluded`, `sparse`, `truncated`, `counts`, `bounds`, `archive_revision`, `archive_identity` — the same value the GUI's `POST /api/ask` returns. Read-only: it starts no model, writes no Card, and saves no Spread. | "argument `question` must be a nonblank question"; "argument `question` is longer than 512 characters"; unknown workspace; "argument `limit` must be a whole number of 5 to 9" |
| `list_links` | RO | `workspace` (a Link is kept when either end is in it), `cross_workspace_only` | `{ links: [{ source, source_workspace, target, target_workspace, broken }] }`; a Term use adds `kind: "term"` and the authored `label`, while an ordinary Link keeps the existing row shape (S14, #161) | service down |
| `list_broken_links` | RO | `workspace` | `{ broken: Snapshot::broken(workspace) }`: one row per Broken occurrence with `source`, `title`, `workspace`, `target`, `label` (the authored word of a Term use, `null` for an ordinary Link), `reason` (`missing` or `not_head`) and `line` (S11, #153) | service down |

#### Write tools (agent Workspace only)

Every successful write adds `warnings` (each `{rule, fault, message, legacy}`, bounded for transport) and `check {complete, rule_version, policy_hash, stage}` to the result fields below; a blocking Card-check fault answers the typed `card_check` object described in "The structured write check (S04, #146)", and a refused call rolls its transaction back.

| Tool | Hints | Arguments (required in bold) | Result | Errors and rules |
|---|---|---|---|---|
| `create_topic` | none | **`title`**, `body`, `workspace` (schema enum `agent`) | `{ address, workspace }` | `workspace: "human"` is refused by `target_workspace`; title must be one non-empty line; artifacts must be held |
| `set_literature_type` | none | **`at`**, **`literature_type`** | `{ address, literature_type, changed }` | a Card that is no Literature Card refused; human Card refused; an unknown type refused with the four names; refused under an allow list (`structural`); a Topic address refused under the Literature scope |
| `create_literature` | none | **`bibtex`**, `body`, `workspace`, `literature_type` | `{ address, workspace }` (address = Citation key) | as `create_topic`; BibTeX errors from `ops::create_literature` |
| `create_successor` | none | **`at`**, **`title`**, `kind` (`direct` default, `side`), `before` (with `kind` side: the immediate Side child the new Card takes the place of, shifting that child and every later one one label on), `body`, `type`, `facet`, `emphasis`, `level`, `form`, `term` | `{ address, type, facet, emphasis, level, form }`, plus `moved` and `rewritten_links` for a side placement | "unknown successor kind"; "only Model Cards can have a Model facet"; `level`/`form` only on a Model Card without a facet (`LEVEL_NEEDS_MODEL_CARD`, `FORM_NEEDS_MODEL_CARD`); a hub level only on `type: hub` (`LEVEL_NEEDS_HUB_CARD`); `at` in the human Workspace is refused |
| `edit_card` | none | **`at`**, `title`, `body`, `text`, `type`, `facet`, `emphasis`, `level`, `form`, `term`, `base` | `{ address }` | human Card refused; `title` on a Literature Card refused ("change it with edit_literature_metadata"); `text` without a `# Title` heading refused; `base` that differs from the stored text: "card `x` changed since it was opened" |
| `edit_literature_metadata` | D | **`at`**, **`bibtex`**, `confirm` | a plan with `confirm: "move"` when the Citation key changes, else `{ address, applied: true }` | Citation key conflict; a rename that would rewrite a human Card's Link |
| `delete_card` | D | **`at`**, `into`, `confirm`, `plan_hash` | a plan with its `plan_hash` (`confirm` is `delete`, or the Tree root's address for a root), then `{ deleted, moved, address, applied: true }`; a passed `plan_hash` that no longer matches (the delete would now remove more or other Cards, or its lines changed) is refused as stale | human Card refused; Side successor compaction or `into` re-pointing that would rewrite a human Card's Link is refused |
| `move_card` | D | **`at`**, `to` or `before` (exactly one), `alone`, `confirm` | a plan with `confirm: "move"`, then `{ address, moved, applied: true }` | "give either `to` or `before`, not both"; "missing string argument `to` or `before`"; "argument `alone` must be true or false"; "Cards cannot move between workspaces"; human Link rewrites refused |
| `insert_card` | D | **`before`**, **`title`**, `body`, `type`, `facet`, `emphasis`, `level`, `hub_level`, `form`, `term`, `confirm`, `plan_hash` | a plan with `confirm: "insert"`, then `{ address, moved, applied: true }` | the same creation metadata as `create_successor`. Agent Access can refuse Link rewrites in the human Workspace. |

A plan result is `{ applied: false, confirm, plan: [lines], next: "nothing changed yet; call again with confirm = \"<text>\" to apply" }`. A wrong `confirm` returns the plan again; it is not an error.

#### Local artifact tool

`store_artifact` takes exactly one of `path` (up to 16 MiB) or `data_base64` (standard base64, up to 4 MiB decoded), plus an optional plain-text `caption`. It returns `{ sha256, address, media_type, bytes, markdown, deduplicated }`. It is a local, non-destructive, idempotent write to the Artifact store. The service must be up. The schema has no Card, Workspace or `target` field.

#### Scholar Archive tools

| Tool | Hints | Arguments (required in bold) | Result | Errors |
|---|---|---|---|---|
| `scholar_archive_status` | RO, open world | none | `{ connected: true, url, read_only, archive_uuid, database, tools, status }` from `Bridge::hello` and the read tool `archive_status` | bridge errors |
| `scholar_archive_read` | RO, open world | **`tool`** (enum `scholar::READ_TOOLS`), `arguments` (object) | `{ tool, result }` from `Bridge::call` | "`arguments` must be an object"; "`x` is not a Scholar Archive read tool; the bridge offers: …" |
| `scholar_archive_sql` | RO, open world | **`sql`**, `params` (array, default `[]`), `limit` (default 500), `database` (`archive` default, `vectors`) | `{ columns, rows, truncated }` from `Bridge::sql` | the archive refuses writes, `ATTACH`, and non-schema pragmas |
| `scholar_archive_file` | RO, open world | **`file_id`**, `max_text_bytes` (default 1000000) | `FileCopy::summary()` (`file_id, name, relative_path, path, bytes, sha256`) plus `link` (the Document link) and, for `.md`/`.markdown`/`.txt` within the limit, `text` | "missing integer argument `file_id`"; missing `archive_root` for the cache, SHA-256 mismatch, or invalid response signature |
| `scholar_archive_artifact` | not RO, not destructive, open world | **`file_id`**, **`path`**, `caption` | `{ sha256, address, markdown, caption, work_id, file_id, path, media_type, bytes }` from `scholar::keep_artifact` | needs the service (it writes into the archive's `artifacts/`); bridge errors; SHA-256 mismatch |
| `scholar_archive_export` | RO, open world | `scholar_id`, `format` (`json` default, `csv`, `bibtex`), `view` (`profile` default, `combined`) | `{ path, bytes, format }` plus `text` when the export is at most 1000000 bytes | write failure of the cache file |

### Negotiated digest reads and previews

In `initialize.params.capabilities.experimental`, request any subset of `{"ztCompactResults":{"version":1},"ztRestrictedBatch":{"version":1},"ztCorpusExport":{"version":1}}`. Check the returned `capabilities.experimental` for each object independently. A Boolean or floating-point version does not negotiate v1.

With compact results, successful read-only calls and complete `apply_batch` previews carry the full value in `structuredContent` and the text `Structured result.`. Incomplete previews, errors and writes keep their ordinary envelope. The reply limit counts the complete encoded JSON-RPC message, including the ID and escaping. The encoder keeps at most the byte budget of a bounded reply before replacing an overflow with `read_limit` and the exact byte count in `actual`.

`export_corpus` accepts `profile` (`link_corpus` or `bridge_corpus`), optional `cursor`, `max_rows` and `max_bytes`. Continue with `next_cursor` until `complete`. A v2 cursor binds archive ID, profile, revision, last row ID and total. Reject old, damaged or incompatible cursors and restart the export. The checksum detects accidental edits and carries no write authority. `book_card_audit_inputs` takes `tree`, optional `scope` (`book` or `group`), `declared_addresses` and `include_orphan_context`. Its coherent projection includes members, incoming sources, parents, the Term table, aliases and classification facts for the relevant Literature trees.

## Behaviour

Ordinary and identified writes share the storage guard against an extra leading Card title in a newly supplied body. The one legitimate envelope heading is parsed first. A new bad write returns `duplicate leading title` and rolls back allocation/prior unseen batch writes. An unrelated metadata/type edit may preserve a legacy authored title/body fault for review; quality rules R18/R19 still report existing corruption. Public cases are in `tests/workspaces_mcp.rs`.

### Start-up and handshake

1. `run()` parses the Write scope. When the configured database opens with `open_existing_db`, it binds scope in a short read transaction. `bind_startup_scope` fails startup if a declared `--allow` or `--beneath` scope cannot be bound. Without either declaration, an unavailable archive can be opened later. The server then locks stdout and reads stdin one line at a time until EOF. Blank lines are skipped. A read failure ends the process with `failed to read an MCP message`.
2. The client sends `initialize`. `src/mcp.rs` negotiates the protocol version, advances the server from `New` to `AwaitInitialized`, and returns capabilities, `serverInfo`, and `INSTRUCTIONS`.
3. After receiving the `initialize` reply, the client sends `notifications/initialized` without an `id`. The server advances to `Ready` and sends no reply.
4. The client sends `tools/list`; `request` returns `tool_definitions()`.

In `New`, requests other than `initialize` return `-32002`. In `AwaitInitialized`, `ping` can succeed, while operational requests such as `tools/list` and `tools/call` return `-32002` until the notification arrives. `Ready` serves operational requests. A second `initialize` returns `-32600`.

### One line

1. `handle_line` parses the line as JSON. A parse failure is answered with `-32700` and id `null`.
   The JSON-RPC stdin limit is 16 MiB of payload per line with either LF or CRLF framing. `read_bounded_line` consumes input with `fill_buf` and `consume`. It drains an oversized line through its newline and answers with `-32600` and id `null`. The next line is processed normally.
2. `src/mcp.rs` accepts nonempty JSON-RPC batches only after negotiating `2025-03-26`. It handles each element in order and returns the replies as one array. A batch of only notifications gets no reply. An empty batch or a batch outside that protocol version returns `-32600`.
3. `handle` requires an object with `jsonrpc: "2.0"` and a string `method`. An ID, when present, must be a string or integer. Invalid envelopes return `-32600`. A valid notification has no ID and gets no reply.

`src/scope.rs` binds declared writable names to live Card IDs. A structural change also checks each surviving source whose ordinary Link, Term use or chart target would be rewritten. The Literature scope refuses a Topic-tree, Connection-tree or Hub source in that check with typed `scope_refused`.

### A tool call

1. `request` checks `name` and `arguments`, and that `name` is in `tool_definitions()`; failures are `-32602`.
2. `call_tool(name, arguments)` runs. Its `Ok(value)` becomes `tool_result(version, value, false)`. An error is encoded with `isError: true` and its typed payload when available. `structuredContent` is sent for `2025-06-18` and later, and older negotiated versions receive the text content.
3. In `call_tool`, `scholar_archive_artifact` is handled first: `archive_root()`, then `scholar::Bridge::connect()`, then `scholar::keep_artifact(bridge, root, file_id, path, caption)`.
4. Other `scholar_archive_*` tools call `call_scholar_tool` and can run while ZET is down. `scholar_archive_file` needs a configured archive root for its document cache.
5. Every Card tool and `store_artifact` call `archive_root()` = `crate::require_service_up()` with the context "the ZT service is not available; run `zt up`".
6. Indexed reads open one SQLite read transaction through `src/read.rs`, select their required context and shape JSON with the existing domain calculations. Search retains a full `Snapshot::read(&root)`.
7. For ordinary create and edit tools, `src/mcp.rs` takes the edit lock and opens one immediate transaction. `src/ops.rs` validates submitted text and metadata inside that transaction. Structural tools use the plan and confirmation path, and `apply_batch` has its own transaction in `src/batch.rs`. `ZT_EDIT_PATIENCE` controls the wait for ordinary creates, edits, and batches (1–300 seconds, default 20). The tool name appears in the wait log.

### Service readiness

`zt mcp` does not run `zt up`. It talks to the database directly; it needs the service only as a gate. `require_service_up` in `src/main.rs`:

1. `require_archive_root` reads `archive_root` from the config; with none, the call fails ("archive_root is not configured; run `zt config set archive_root <path>`").
2. `is_service_up` checks the state and lifetime lock in `src/main.rs`. It uses a ready service, waits for the admitted startup, or starts one replacement for a stale daemon. A deliberately stopped service stays down.
3. The elected daemon owns initialization and schema migration. The tool handler checks service readiness, then the read path opens the existing archive.

So a crashed service comes back on the next MCP call, but a service stopped with `zt down` stays down and every Card tool fails until `zt up`. The check runs on every call, so one long-lived `zt mcp` process survives `zt down` and `zt up` (`mcp_protocol_errors_and_service_state_are_reported`). `zt mcp` is not a Session and holds no lock between calls, so it never blocks `zt down` (`docs/workspaces-and-mcp-design.md`).

### Read everything, write the agent Workspace only

- Reads ignore Access: every read tool sees both Workspaces. `list_workspaces` reports `access` per Workspace and `get_card` reports `writable`, both from `ACCESS.can_write`.
- `create_topic` and `create_literature` pick the Workspace with `target_workspace`: omitted means `agent`; `human` fails with the read-only error before anything is written.
- `create_successor`, `insert_card`, `edit_card`, `edit_literature_metadata`, `delete_card`, and `move_card` pass `ACCESS` to `ops`, which refuses a human Card. `ops::write_card_as_into` checks the Workspace in the transaction before it composes an edit.
- Agent changes whose rename mapping would rewrite a Link in a human Card's body are refused: moving or renumbering an agent Card a human Card links to, renaming a linked Citation key, a delete whose Side successor compaction renumbers a linked Card, and `into` re-pointing. Deleting a linked agent Card is allowed: it leaves a Broken link in the human Card, whose body is unchanged (`mcp_refuses_agent_changes_that_would_rewrite_links_in_human_cards`).
- Regenerated Reverse links on a human Card are not a change to it, so an agent Link into a human Card is allowed.

### get_terms

`get_terms {at}` reads one Term list whole (S08, #150) through `read::terms` → `term::structure`, in one transaction:

1. **Which list.** `at` may name the list itself, any Card under it, or a tree root (Topic or Literature). The nearest list on the placement chain wins. A tree root selects its only Term list; a tree with several lists is refused with every address listed, never the first by address. A Card that is neither a list nor under one, a tree with no list, and a missing Card are separate visible errors.
2. **Rows.** `zt_check::text::term_table` reads the list body's four-column table in source order (R6's own row parse: `不用` splits on `、,，/`, `—`/`无` means none, a later same-name row replaces the earlier one). Each row carries `row`, `term`, `avoid`, `meaning`, `defined`, the `heads` that publish it by exact spelling, and `published`. `row_duplicates` separately reports the raw rows whose names are the same exactly or only in case, because the compatibility reader folds them while a publication must resolve them first (`term_rows_raw`, `term_row_duplicates` in zt-check's shared text module).
3. **Roles.** `term::place` walks each named Term Card's placement chain (Side successor of a list = head, wire role `card`; same-name Direct successor of a head or part = part; anything else = unfiled). A chain is followed at most `MAX_CHAIN` (128) steps and stops on a revisited address; either case answers the typed `term_placement` error instead of a cut structure.
4. **Uses.** Each `kind = 'term'` row in the Link index counts as one use. `src/term.rs` reads each source's authored labels once. A grouped `uses` row carries the source title, the first authored label for that source and target, and the occurrence count. Every occurrence whose label differs from the head's exact name produces a fault, including uses from other Trees.
5. **Faults.** The seven faults of design 9.2 in a fixed order: `term_unfiled`, `term_duplicate`, `term_row_without_card`, `term_card_without_row`, `term_part_name`, `term_label_mismatch` (a stored use's label differs from the target head's exact name), `term_link_target` (a Term use of this list's own tree whose target is missing or is not a head). Since S09 (#152) the three coverage faults carry `rule: "T8"`, and two table-shape faults are added: `extra_column` for a row wider than the four template columns (with `row` and `columns`) and `hidden_comment` for an HTML comment in the list body other than the generated Reverse marker (with `line` and `comment`); both also carry `rule: "T8"`. Coverage and placement faults are reported, never refused; a valid head needs no other row to exist.
6. **Coverage and binding.** `coverage` counts rows, raw rows, published and missing rows, heads, parts, unfiled Cards and uses; `complete: true`; `archive_revision` and `archive_identity` come from the same transaction. The read takes no page bound: `limit`, `offset`, `entry_limit`, `entry_offset` or `rows_limit` is refused by name rather than ignored, and an encoded reply over 8 MiB is the ordinary `read_limit` error.

The same computed facts appear on every Card read: `term_role` (`list`, `card`, `part`, `unfiled`, or absent for another Card type), `term_list` (the owning list, itself for a list) and `term_uses` (how many stored Term uses name the Card) on `get_card`, both `get_cards` views, `get_tree` and the `Snapshot::summary` projections (`get_tree`, `/api/tree`, `/api/graph`). Since S14 (#161) a Term Card summary also names its exact `term` beside them, so an editor completes a head by name; the lean `text` view answers the same four facts from the one per-Card read it already makes.

### Search modes (`search_cards`)

`search_cards` has two contracts (D198, D275, D278):

- **Omitted or `mode: plain`** — the existing behaviour: `Snapshot::search_in` over address, title, and body, an empty query listing every Card of `type`/`form`, and the reply `{ results: [...] }` with no new keys. An existing caller keeps its order and shape (US024). Clamp: `limit` 1–200, default 30.
- **`mode: entry` with a non-empty query** — `entry::search(snapshot, &SearchArgs { query, workspace, card_type, form, limit })`, the same function the GUI calls. It returns the ranked rows (exact address, register term and its entry Cards, hub member line and the Card it opens, model head, title, body), their roles and evidence, the fold fields of a confirmed restatement row (`folded`, `member_total`, `representative`, `members`, `members_truncated`; an equal statement folds only between Idea Cards, or through an accepted entry), the counts of matching Cards against rows (`total`, `row_total`, `folded_total`), the per-Workspace register summary and faults, the named bounds, the actual scan counts, and `archive_fingerprint`. See [Hub Cards](hub-cards.md#entry-first-search) for the row and reply shapes and [Restatement folding](hub-cards.md#restatement-folding) for what may fold.
- **`mode: entry` with an empty query** — the existing type/form listing, unchanged. A form/type listing is not a query to rank (D209), and folding applies to no listing.
- An unknown mode is a tool error: ``unknown search mode `fuzzy`; expected plain or entry``.

The handler reads the Snapshot itself (one `SELECT`, so one coherent read), and only the entry path calls the ranking. It starts no model, writes nothing, and adds no cache: the ranking is a projection over that read.

### edit_card text rules

1. The type change is built from `type`, `facet`, `emphasis`, `level`, `form`; each is `None` when absent, and `facet`, `emphasis`, `level`, `form` are `Some(None)` (clear) for `null`, `""`, or `none` (and `regular` for emphasis).
2. If a type change is given and none of `text`, `title`, `body` is present, only the type changes.
3. Else `text` replaces the whole document; or `title` and `body` replace their parts and the missing part is kept from the stored text (`compose_card_text`).
4. `ops::write_card_as_into` in `src/ops.rs` reads the Card, composes and validates the resulting text, and checks `base` against the stored text. `src/mcp.rs` holds the edit lock and a single `BEGIN IMMEDIATE` transaction through that work, the Card write, and Link-index updates.

### create_successor with level or form

`src/mcp.rs` passes the request to `ops::write_card_as_into`. `CreateMeta` carries the final type, facet, emphasis, model or hub level, Math form, and Term name. The insert, any Side placement shifts and Link changes, and the metadata commit in one transaction. `insert_card` also parses `CreateMeta` using `ops::insert_request` before applying the confirmed placement.

### Scholar Archive delegation

`scholar_archive_artifact` takes figures from a Work's Markdown. Its catalogue description points to `store_artifact` for local files and inline base64 images.

1. `Bridge::connect()` (`src/scholar.rs`) loads `scholar-bridge.json` beside the config file; with none it pairs automatically (`scholar-archive bridge pair --client zet`).
2. Each request is signed. `Bridge::request` recovers once from an offline archive by running `scholar-archive start` and waiting up to 30 s (unless `ZT_SCHOLAR_NO_START` is set), and once from a lost pairing by pairing again.
3. `scholar_archive_status` → `hello` + `call("archive_status")`; `scholar_archive_read` → `call(tool, arguments)`, which refuses names outside `READ_TOOLS` before sending; `scholar_archive_sql` → `sql`; `scholar_archive_file` → `file(file_id, None)` (verified, cached under `<archive_root>/scholar-cache/<sha256-of-bridge-url>/files/<file_id>/<sha256-of-bytes>`); `scholar_archive_export` → `export`, written to `scholar::export_path` (`scholar-archive/exports/scholar-archive-<all|scholar-N>.<json|csv|bib>`); `scholar_archive_artifact` → `keep_artifact`, which lists the Work's artifacts to find the caption, fetches and verifies the bytes, and stores them with `artifact::store` in the archive's `artifacts/` folder.
4. Nothing on the bridge changes the Scholar Archive; see [Scholar bridge](scholar-bridge.md).

### Rules

- Replies keep request order; there is no concurrency inside one server. Several `zt mcp` processes may run at once; the edit lock in `ops` serializes their writes.
- The server opens a fresh database view for each read. `src/read.rs` uses projections for targeted tools. `search_cards` reads a full `Snapshot` through `src/ops.rs`.
- The server does not validate arguments against the input schemas. It reads only the names it knows and ignores the rest; `additionalProperties: false` is a hint for clients.
- `limit` in `search_cards` is clamped to 1–200; `limit` in `scholar_archive_sql` is passed through (the archive enforces 1–10000).

## Data and storage

Card tools use the archive’s `zt.sqlite3`. Both artifact tools write to `<archive_root>/artifacts/`. `scholar_archive_file` writes verified documents to `<archive_root>/scholar-cache/`. `scholar_archive_export` uses the config directory’s `scholar-archive/exports/`. See [Scholar bridge](scholar-bridge.md).

### Wire format

One JSON-RPC 2.0 message (or batch) per line, UTF-8, in both directions. Example exchange, from `scripts/install-agent-integrations.ps1` and `tests/workspaces_mcp.rs`:

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"zt-tests","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"create_topic","arguments":{"title":"Agent Research","body":"What the agent is exploring."}}}
```

The reply to id 2 (pretty JSON in `text`, the same value in `structuredContent`):

```json
{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"{\n  \"address\": \"1/0\",\n  \"workspace\": \"agent\"\n}"}],"isError":false,"structuredContent":{"address":"1/0","workspace":"agent"}}}
```

A plan reply's `structuredContent`:

```json
{"applied":false,"confirm":"move","plan":["..."],"next":"nothing changed yet; call again with confirm = \"move\" to apply"}
```

A tool failure's `structuredContent`:

```json
{"error":"the human workspace is read-only for AI agents; only the agent workspace can be changed"}
```

## Configuration

| Setting | Where | Default | Effect |
|---|---|---|---|
| `archive_root` | `config.toml` (`zt config set archive_root <path>`) | none | The archive the Card tools use. Without it every Card tool fails. |
| `mcp_artifact_roots` | `config.toml` (`zt config set mcp_artifact_roots <roots\|off\|default>`) | any regular local file | `off` or `none` disables `path`. Otherwise use absolute directory paths separated by `;` on Windows or `:` on Unix. Both the config command and the MCP path policy reject relative entries. `default` or an empty value clears the setting. Inline base64 is independent of this policy. |
| `ZT_CONFIG_DIR` | env var | `%APPDATA%\zt` (Windows), `~/.config/...` elsewhere (`config_file` in `src/main.rs`) | Folder of `config.toml`, the bridge credential `scholar-bridge.json`, and the `scholar-archive/` cache. The tests set it to a temp folder. |
| `ZT_GUI_PORT` | env var | 4717 | Not read by `src/mcp.rs`, but a service restarted from an MCP call starts its GUI on it; the tests set `0`. |
| `ZT_SCHOLAR_ARCHIVE` | env var | `%LOCALAPPDATA%\ScholarArchive\bin\scholar-archive.cmd` | The `scholar-archive` command used to pair and start the archive (`src/scholar.rs`). |
| `ZT_SCHOLAR_NO_START` | env var | unset | When set, an offline Scholar Archive is not started; the bridge call fails. |
| `PROTOCOL_VERSIONS` | const in `src/mcp.rs` | `2025-11-25`, `2025-06-18`, `2025-03-26`, `2024-11-05` | Versions `initialize` accepts; the first is the fallback. |
| `.mcp.json` `mcpServers.zt` | repository root | `zt mcp` over stdio | How Claude Code launches the server in this repository. |

## Usage

### Talk to the server by hand

```powershell
@'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_workspaces","arguments":{}}}
'@ | zt mcp
```

### Two-step destructive calls

From `tests/workspaces_mcp.rs`:

```json
{"name":"move_card","arguments":{"at":"1/1|a","to":"1/2"}}
{"name":"move_card","arguments":{"at":"1/1|a","to":"1/2","confirm":"move"}}
{"name":"delete_card","arguments":{"at":"1/0"}}
{"name":"delete_card","arguments":{"at":"1/0","confirm":"1/0"}}
```

The first call of each pair returns `applied: false` and the `confirm` text; the second applies it. For a Tree root, `confirm: "delete"` only returns the plan again.

### A Model part with a level on its Model Card

```json
{"name":"create_successor","arguments":{"at":"3/1","kind":"side","title":"Solow model","type":"model","level":"formal"}}
{"name":"create_successor","arguments":{"at":"3/1|a","kind":"side","title":"Setting","facet":"设定","emphasis":"core"}}
```

A `facet` implies `type: model`; `level` and `form` are refused on a part.

### Show a Scholar Archive figure in a Card

```json
{"name":"scholar_archive_read","arguments":{"tool":"list_work_artifacts","arguments":{"file_id":3}}}
{"name":"scholar_archive_artifact","arguments":{"file_id":3,"path":"<path as listed>"}}
{"name":"edit_card","arguments":{"at":"Agent2026/1","body":"... ![FIGURE 1](artifact:<sha256>) ..."}}
```

For a local image, call `{"name":"store_artifact","arguments":{"path":"plot.png","caption":"Baseline estimates"}}` and paste the returned Markdown into the Card body. The path handler rejects empty and NUL-containing paths, UNC and device paths, alternate data streams, and non-regular files. Under a root list it resolves the target and allowed directories before checking directory membership. The inline handler ignores ASCII whitespace and checks standard base64 padding and the decoded size. Both routes validate the image before storing it.

### Add a new tool

1. Add its definition to the `vec![...]` in `tool_definitions()` with `tool(name, title, description, properties, required, read_only, destructive)` (or `scholar_tool(...)` for a bridge read). Every `required` name must be a key of `properties` (the unit test `every_tool_has_a_unique_name_and_object_schema` checks this and unique names).
2. Add a match arm in `call_tool` (Card tools, after `archive_root()`) or in `call_scholar_tool`. Parse arguments with the `string_arg` / `optional_*` helpers so errors read alike. Pass `ACCESS` to every `ops` call; never build an `Access::Owner`.
3. For a destructive tool, return `ops::Outcome` and wrap it with `plan_or_done`; take a `confirm` argument.
4. For tools that accept Card text, use the shared Card operations so artifact verification and the title invariant run inside the write transaction.
5. Mention the tool in `INSTRUCTIONS` if agents must learn when to use it, and in `skills/zt/SKILL.md` and the README's MCP table.
6. Add an integration test that drives it through `TestHome::mcp()` (`tests/workspaces_mcp.rs`), including a refusal on a human Card for a write tool.

## Testing

Unit tests in `src/mcp.rs` (no service needed):

- `initialize_negotiates_a_known_protocol_version` — a known version is echoed; an unknown one falls back to `PROTOCOL_VERSIONS[0]`.
- `initialize_states_the_lock_policy_without_a_route_or_a_token` — the `initialize` answer's `instructions` carry the Lock policy (a Card's `lock`, a locked tree, read and link, another unlocked tree, only the owner changes Locks, `card_locked` as a planning error that is never retried) and name no Lock route, no token field and no unlock tool.
- `operational_requests_require_both_steps_of_initialization` covers `-32002` before readiness, the `ping` exception, and the transition to `Ready`. `notifications_get_no_reply_and_unknown_methods_are_errors` covers the notification and errors `-32601` and `-32700`.
- `every_tool_has_a_unique_name_and_object_schema` — unique names, object schemas, required names present; `get_register` requires `workspace`.
- `new_trees_cannot_target_the_human_workspace` — `target_workspace`.

Integration tests in `tests/workspaces_mcp.rs` build the `zt` binary, make a temp config and archive (`TestHome`, `ZT_CONFIG_DIR`, `ZT_GUI_PORT=0`), run `zt up`, and drive a real `zt mcp` child over pipes (`Mcp::request`, `call`, `ok`, `err`):

- `mcp_reads_both_workspaces_but_changes_only_the_agent_workspace` — the tool list, `list_workspaces` access, reads of human Cards, refusal of every write to the human Workspace, agent Topic and Literature trees, `list_trees` / `get_tree` / `search_cards` / `list_links` filters, `edit_card` (`base`, missing heading), move plan and confirm, Citation key rename, delete plan and Tree root confirmation, Reverse links on a human Card.
- `mcp_refuses_agent_changes_that_would_rewrite_links_in_human_cards` — move, compaction on delete, and rename refused; deleting a linked agent Card leaves a Broken link.
- `mcp_protocol_errors_and_service_state_are_reported` — `ping`, `-32601`, `-32602`, tool errors, and the "service is not available" error after `zt down`, then recovery after `zt up` in the same server.
- `migrating_an_existing_markdown_archive_keeps_authored_cards_and_is_idempotent`, `creating_a_previously_missing_target_keeps_the_broken_links_that_named_it`, `legacy_link_migration_names_a_bad_card_and_can_be_retried_after_repair`, `an_unknown_link_index_version_is_refused_without_changing_the_archive`, `a_live_lock_holder_is_reported_busy_promptly_and_its_lock_file_is_kept` — the derived Link index through the public boundary: migration with repeated, Broken and cross-Workspace occurrences preserves authored bytes and is idempotent; a new Card at a Broken Link's address takes its existing inbound sources at once; an aborted migration leaves no marker, index row or changed Card and one consistent backup; an unknown index version refuses the start without touching a Card; a live lock holder is reported busy without its file being removed, then its stale file is recovered.
- The other tests in the file cover Workspaces through the shell, Session, GUI, migration, and `zt dp`; they are not MCP tests.

`tests/term_structure.rs` drives the computed Term structure through the real MCP reads (S08, #150): `get_terms_reads_the_rows_and_heads_of_one_list` (rows, the wire role `card`, one coverage fault, coverage counts, `complete`, revision); `the_term_role_comes_from_the_exact_name_and_the_placement` (list, head, part of a part, a Side successor of a head, a renamed continuation, a Card under no list, a non-Term Card, and the same facts on `get_tree` and `get_cards`); `get_terms_names_a_list_by_itself_a_descendant_or_an_unambiguous_tree` (descendant selection, a tree with one list, an unrelated Card, a missing Card, a tree with two lists refused by name, a refused page bound); `get_terms_reports_the_seven_structure_faults` (two duplicate heads, row and card coverage both ways, a part-name fault, a seeded Term use with a wrong label, a part target and a missing target, uses counted from another tree, and a valid head with a missing row); `raw_duplicate_rows_are_reported_before_compatibility_dedup_and_names_stay_exact` (exact and case-equivalent raw rows, exact-spelling heads, no case folding in linking); `a_nested_list_reads_separately_and_a_named_term_card_with_no_list_is_refused`; and `a_placement_chain_past_the_depth_limit_fails_visibly` (the typed `term_placement` error from a seeded 130-step chain).

`tests/term_editing.rs` drives the authoring seam of S14 (#161): `list_links_and_card_outbound_name_a_term_use_with_its_kind_and_label` (a Term use and an ordinary citation of the same head stay distinct, and an ordinary row keeps its shape); `tree_counts_and_summaries_recognize_the_sixth_card_type` (`list_trees`/`/api/overview` `terms`, the graph/tree head facts, `get_tree`'s `term` name, the lean `get_cards` facts, and the GUI search chip count/filter); `shell_create_edit_and_insert_accept_type_and_term_arguments` (the new `--type`/`--term` flags, name set/clear, retyping clears, insert after its confirmation, and the early refusals); `gui_create_edit_and_insert_commit_term_names_and_refuse_incompatible_fields`; `a_batch_creates_and_retypes_term_cards_with_their_names`; `an_owner_written_term_list_and_its_heads_may_live_in_a_topic_tree`; `a_term_write_and_preview_return_structured_check_data_and_store_nothing_refused`; and `a_term_list_body_stays_the_unchanged_four_column_table` (R6's own reader still parses the stored body).

Commands:

```powershell
cargo test --bin zt mcp::tests
cargo test --test workspaces_mcp
cargo test --test term_structure
cargo test --test term_editing
```

Related MCP coverage lives in `tests/card_types.rs`, `tests/hub_cards.rs`, `tests/register_entries.rs`, `tests/search_rank.rs`, `tests/ask_spread.rs`, `tests/math_units.rs`, `tests/model_levels.rs`, `tests/model_structure.rs`, `tests/self_sufficient_models.rs` (Card tools), `tests/term_structure.rs` (`get_terms` and the computed Term facts, S08), `tests/term_links.rs` (direct Term links through create/edit/apply_batch and the raw reads, S10), `tests/term_projection.rs` (the label-only read mode, S12), `tests/gate_writes.rs` (the write-check object and the preview/real-batch refusal contract, S04–S05) and `tests/scholar_bridge.rs` (`zt_mcp_offers_the_bridge_as_read_only_tools`, `a_card_shows_a_figure_only_after_zet_keeps_it_from_the_archive`, with a fake archive and `ZT_SCHOLAR_NO_START=1`). `tests/term_projection.rs` drives `get_card`, `get_cards` and `get_tree` on a real service: the raw default keeps the authored macro, `term_links: "label"` returns the visible prose in `body`, `text` and `excerpt`, the reply and every projected Card carry the marker, the statement and authored fingerprints stay raw-based, an explicit `raw` stays raw, an unknown value is refused, `get_tree` refuses the mode without `bodies`, no read advances the revision, and the stored Card is unchanged afterwards. `tests/search_rank.rs` drives `search_cards mode: entry` against the GUI route and checks the same rows, order, counts, and evidence; its `plain_search_and_empty_query_listings_keep_their_contract` test pins the omitted-mode shape. `tests/ask_spread.rs` drives `ask_box` against `POST /api/ask`: the advertised schema, the byte-identical value from both transports, the unchanged archive after the read, the input refusals, and the token guard. Run them all with `cargo test`. The `tests/workspaces_mcp.rs` editor helper uses `powershell`, so those tests expect Windows PowerShell on `PATH`.

Gaps: no test for JSON-RPC batches, for `-32600`, for `resources/*` and `prompts/list`, for `tools/call` with non-object `arguments`, for `scholar_archive_sql`, `scholar_archive_export`, or `scholar_archive_status` through MCP, for `create_successor` with `level`/`form` failing after the Card exists, or for the automatic restart of a dead service from an MCP call (that is covered for the CLI in `tests/cli_service.rs`).

The Lock paragraph itself is checked end to end by `scripts/book-digest/tests/agent-lock-guidance.tests.ps1` (S17, #140): it starts a real `zt mcp` child, reads the `initialize` answer's `instructions`, and requires the policy phrases and the absence of every Lock route, token and unlock tool, together with the same rule in the two skills.

## Decisions and pitfalls

### Decisions

- **One server, fixed agent Access.** The MCP client may read both Workspaces and change only the agent Workspace; the human's tools may change both. Reasons and the full refusal list: `docs/workspaces-and-mcp-design.md` (sections "Access" and "MCP Server").
- **Shared operations.** The tools call the same `src/ops.rs` functions as the GUI, so every Card rule holds and destructive changes need the same typed confirmation (`docs/workspaces-and-mcp-design.md`, "Shared Operations").
- **Tool failures are results, protocol faults are errors.** A failing tool returns `isError: true` with an `error` message so the model can read it and retry; only unknown methods, unknown tools, and malformed calls are JSON-RPC errors (`docs/workspaces-and-mcp-design.md`).
- **Each call checks the service and holds nothing.** An idle agent never blocks `zt down`, and one server process survives service restarts.
- **Bridge tools are read-only and separate from the service.** They reach only the Scholar Archive's read actions and work without the ZT service; only `scholar_archive_artifact` writes, into ZET's own `artifacts/` (`docs/scholar-archive-bridge-design.md`).
- **New Artifact references must be verified.** The Card write verifies new digests and permits retained legacy missing or corrupt references. Store calls only keep the image. Workspace, WriteScope and Tree Lock gates apply when a later call edits the Card.
- **Search has one ranking, shared with the GUI.** The MCP `mode: entry` path is a thin adapter over `entry::search`; the handler does not sort, filter, or count rows, so the two transports cannot drift (D194, D198). The plain path is the deliberate exception: it stays `Snapshot::search_in` in Card order, and the GUI's `All matches` stays `Snapshot::find`, the way each already worked.
- **The question path has one retrieval function, shared with the GUI, and it never writes.** `ask_box` is a thin adapter over `read::ask` → `entry::gather`; the handler parses `AskArgs` and returns the value unchanged, so the MCP tool and `POST /api/ask` cannot answer one question differently. The tool is annotated read-only (`readOnlyHint: true`), as the design's permission row requires (D277): it starts no model, saves no Spread, and changes no Card, so an agent may ask without holding a write path. Keeping the proposal is a separate GUI action (S16, #116) and is not an MCP tool.

### Pitfalls

- **A running `zt mcp` keeps the old binary.** Agent clients start the server once per conversation; after a rebuild, open conversations keep the old tools and old logic, and on Windows they lock `zt.exe`, so `cargo install` fails until it is renamed aside or the processes end.
- **`tools/list` is static per process** (`listChanged: false`); a new tool appears only in a new client conversation.
- **The service is a gate, not a dependency to start.** A service stopped with `zt down` makes every Card tool fail; only a crashed daemon is restarted by the call. Scholar tools other than `scholar_archive_artifact` work anyway.
- **Search remains global.** `search_cards` uses a full Snapshot, because it searches all authored bodies; entry mode also reads the archive's registers from that Snapshot. Targeted Card/tree/model reads use `src/read.rs`; hub policy still enumerates global metadata and index relationships because its policy is global.
- **The entry reply is not the plain reply.** A plain row has `address`, `title`, `kind`, `type`, `facet`, `emphasis`, `level`, `form`, `workspace`, and `snippet`; an entry row keeps those fields (with `tree`, `tree_title`, `field`, `score`) and adds `role`, `rank_tier`, `matched_term`, `matched_line`, `reason`, `origin`, and `entry_targets`. A client that parses the plain reply must ask for `mode: entry` explicitly.
- **Use `base` to guard an edit against the draft the client opened.** The server composes partial edits from the current Card inside the write transaction. `base` also rejects a save based on text that changed before that transaction began.
- **Supply creation metadata with the create or insert.** `create_successor` and `insert_card` validate the final metadata together with the text before storing the Card.
- **The server ignores unknown arguments.** Schemas say `additionalProperties: false`, but the handlers read only the names they know, so a misspelt optional argument is silently dropped.
- **Complete both handshake steps before calling tools.** Read the `initialize` reply, then send `notifications/initialized` without an `id`.
- **Insert and move renumber Cards.** Addresses read before a single `insert_card` or `move_card` may name another Card after it; use the returned `moved` map, or send the moves as one `apply_batch`, whose addresses all name the start state.
- **Keep three texts in step.** `INSTRUCTIONS`, the tool descriptions, and `skills/zt/SKILL.md` all teach the same rules; a change to one Card rule usually needs all three, plus `CONTEXT.md`.
- **`INSTRUCTIONS` breaks its own Card-language rule** in one place ("use insert_card with `before`; A Hub Card"): a semicolon joins two sentences and the next one starts with a capital.

## Change history

- `2027-01-01` — Documented negotiated digest reads and previews.

- `2026-12-25` — Added `store_artifact` for local files and base64 images, the optional owner path policy and bounded JSON-RPC line reads.

- `2026-12-19` — **zt 0.82.0**: Phase 2 orders the indexed Handle lookup, adds `book_audit_edges` and publishes snapshot metadata and Model head identity.

- `2026-12-10` — zt 0.73.0: the server instructions name the six style tools, what a Card style and a Tree style mark, and that a null `style_id` clears a binding.
- `2026-12-10` — Added six style tools, transactional scope checks, and appearance projections for Card and Tree reads.

- `2026-12-09` — `Scope::owners`, `Scope::theories`, and `read::model` resolve promoted Handle aliases to canonical filing addresses cleanly (`docs/model-math-highlighting-lag-proposal.en.md`).
- `2026-12-08` — Batch edit guards, live replay bindings, scoped Link pagination, and version-specific JSON-RPC response shapes match the current server.

- `2026-12-08` — `src/read.rs` shares address and Coordinate resolution across Card reads, reuses projections for canonical addresses, and groups Link lists by source during body parsing. Register and hub reads batch authored body lookups through `src/hub.rs`.
- `2026-12-08` — `src/mcp.rs` uses one transaction for ordinary creates and text edits, and `insert_card` accepts creation levels and forms. Request readers in `src/read.rs` require an existing SQLite file.
- `2026-11-26` — zt 0.70.0, free Connection trees ([Multi-tree coordinates and Connection trees](coordinates.md), docs/connection-trees-free-proposal.md): `create_connection_tree` needs no argument (an untitled root), `seed_connection_tree` and `extract_branch` take an optional `title`; `place_card` takes `targets` (a block of Cards in one call) and lists `expected_revision` and `plan_hash`, which its gloss-review confirmation needs (before, a schema-closed client could not confirm it); `list_connection_trees` takes `sort` and its `query` reads the handle; trees answer `untitled`. `delete_card` answers `plan_hash` and checks it when it is passed back (`ops::delete_reviewed`).
- `2026-11-24` — zt 0.65.0, multi-tree coordinates ([Multi-tree coordinates and Connection trees](coordinates.md)): 21 new tools (`list_connection_trees`, `get_connection_tree`, `list_placements`, `list_connections`, `list_side_mounts`, `get_dependencies`, `create_connection_tree`, `edit_connection_tree`, `place_card`, `create_connection_card`, `edit_placement`, `move_placement`, `unplace`, `rebind_placement`, `connect_placements`, `edit_connection`, `delete_connection`, `extract_branch`, `promote_card`, `seed_connection_tree`, `review_source`), dispatched first in `call_tool` to `connection::run`; their writes pass `WriteScope::check` (a Literature scope or an allow list refuses them). `get_card`/`get_cards` read a promoted handle, a coordinate or `place:<uuid>` (a station read adds `station`); `list_broken_links` adds `missing_mounts`. Tests: `tests/connection_*.rs`, `tests/topic_attachments.rs`, `tests/coordinate_storage.rs`.
- `2026-11-08` — zt 0.61.0 (af6e89e4): `level` takes `empirical` (aliases 3, l3, 实证, 实证模型) wherever a Model Card level is set or filtered, and the tool texts name L3; a `get_model` answer carries the role faults (`empirical_shape`, `estimate_unbound`, `spec_unbound`, `test_unbound`, `variable_uncovered`, `evidence_bound`) and `role` on each order entry. Tests: `tests/model_levels.rs`.
- `2026-11-05` — zt 0.58.0: `set_literature_type`; `create_literature` and batch items take `literature_type`; `list_trees` and `get_card` report it.
- `2026-11-03` — #255: the GUI's `/api/card` became lean (its first 50 inbound entries, the stored text on `text=1`); the MCP `get_card` answer is unchanged. `tests/workspaces_mcp.rs` compares `get_card` with `/api/card?…&sides=all&inbound=all&text=1`, and `tests/term_editing.rs` reads the GUI text with `text=1`.
- `2026-11-02` — #242: the GUI's `/api/card` now carries one Side successor and `sides_count` unless asked for `sides=all`, so `indexed_model_context_matches_the_gui_full_snapshot_for_shared_math_and_human_links` (`tests/workspaces_mcp.rs`) reads its full-Snapshot oracle with `sides=all`. `get_card` itself is unchanged and still lists every Side successor.
- `2026-10-31` — #232, #233 (S4, S5 of PRD #228): six tree tools, each a batch item too: `move_span`, `delete_span`, `indent`, `outdent`, `reorder` (plan first, `move`/`delete` to confirm) and `relink` (applies at once). They run through `ops::tree_tool`, which plans by running `tree_ops::apply_tx` in a transaction that rolls back. Under an allow list they are `structural`; under the Literature scope every Card they name, and every source a relink would rewrite, stays in a Literature tree (`scope::check_literature`). `INSTRUCTIONS` and `skills/zt/SKILL.md` teach them. Tests: `tests/tree_tools.rs`, `tests/write_scope.rs::a_literature_session_keeps_the_tree_tools_inside_literature_trees`, `tree_ops::tests`.
- `2026-10-31` — #231 (S3 of PRD #228): tree operations in `apply_batch` (`move_card`, `insert_card`, `delete_card`), start-state addresses, one refresh per batch, `plan_hash` confirmation, the 2,000-Card cap. Tests: `tests/structural_batch.rs`; `batch::tests::a_tree_operation_into_a_locked_tree_refuses_the_whole_batch_and_previews_the_refusal`, `a_batch_that_renames_more_than_two_thousand_cards_is_refused`, `a_tree_operation_batch_replays_completely_or_not_at_all`, `random_tree_batches_keep_every_card_where_the_plan_says_and_every_link_on_its_card`.
- `2026-10-31` — #227: `INSTRUCTIONS` states the Write scope, `scope_refused` as a planning stop beside `card_locked`, and `topic_exists`. The unit test `initialize_states_the_lock_policy_without_a_route_or_a_token` checks the new phrases.
- `2026-10-31` — #226: `apply_batch` previews take `lean: true` (identities, addresses, refusals and blocked items only) and collect `topic_exists` as a refusal. Tests: `a_lean_preview_reports_refusals_and_addresses_without_bodies`, `a_preview_collects_a_topic_title_refusal`.
- `2026-10-31` — #225 (P1 of PRD #224): the Write scope in the server. `zt mcp --scope literature|open --allow <file> --beneath <file>` (`src/scope.rs`), checked for every writer and every `apply_batch` item, refused with the typed `scope_refused`; the Topic title rule with `topic_exists` and `scope.topic_similarity` (default: equal title keys only). `an_owned_paragraph_cannot_be_hidden_by_the_existing_cards_code_context` now gives its three Topics distinct titles. A connection without arguments keeps today's behaviour. Tests: `tests/write_scope.rs` through a real `zt mcp`, with the shared client `tests/support/mcp_client.rs`.
- `2026-10-31` — #217: `get_cited {at}` (`read::cited`) reads one Cited list's computed structure in one transaction: `rows` (each with the `card` that states it), `cards` (address, title, the `row` it states by order, the row its source line names), `unfiled`, `faults`, `coverage` (rows, cards, missing), `archive_revision` and `archive_identity`; `at` is a list, a Card under one, or a tree with exactly one list. The `type` enum of `create_successor`, `edit_card` and `search_cards` and the tool descriptions name `cited`. Tests: `tests/cited_cards.rs`, `tests/card_types.rs`.
- `2026-10-31` — zt 0.48.2: the server instructions say a part belongs to every Model Card that imports it and how a building block is imported (`**引入**`: `单卡`, `整块`, a whole model; a stray Model Card Link is a false share); the `get_model` description names `import_target`, `import_cycle`, `false_share`, `imports`, `lent`, the `import`/`legacy`/`premise` marks of build-order entries and one `shared` block per import (#205).
- `2026-10-31` — #207, #208 (#205): `read::Scope` follows imports. `Scope::members` reads the head's `**引入**` lines, loads each import's home model (`Scope::range`: every Card filed under it; a whole model is its own home) and expands them with `model::expand_imports`; `Scope::owners` also asks which Model Cards link each Model ancestor of a part (a block root, the filed Model Card), so `get_model` on a part names a borrower that imports its block or its whole model.
- `2026-10-25` — S28 (#170): the `initialize` instructions state the check contract's two answers. Beside the Lock paragraph they now say that an accepted write may carry `warnings` (advice) which are kept, that a `card_check` error is content to fix inside the task's limited fix rounds (never resent unchanged, never silenced with a synonym or a relation-word change), and that the archive's `gate.stage` decides whether a quality rule refuses with no client flag overriding it. The unit test `initialize_states_the_lock_policy_without_a_route_or_a_token` checks the new phrases and the no-route/no-token rule. No tool, argument, reply field, bound or ranking changed; zt 0.40.0.
- `2026-10-25` — S29 (#171): the excerpt is always projected. A raw `get_cards`/`get_tree`/`get_card` read used to show a Term use in its `excerpt` as `均衡@TermBook2026/1|a|a`, which leaked the hidden address into the GUI map node and tooltip; `ops::excerpt` now runs the line through `zt_check::text::strip_term_links` before it drops the emphasis marks, so the excerpt always reads the visible label. `body` and `text` keep the raw/label modes and their reply marker unchanged, and `statement_fingerprint` still comes from the authored body. `tests/term_projection.rs` asserts the new rule in both modes; no other read contract, tool, route or field changed; zt 0.39.0.
- `2026-10-25` — S14 (#161): the reads and writes an editor needs for the sixth Card type. `Snapshot::summary` (so `get_tree`, `/api/tree` and `/api/graph`) adds a Term Card's exact `term` name beside the computed `term_role`/`term_list`; `list_trees` adds `terms`; `list_links` and `get_card`'s `outbound` report a Term use with `kind: "term"` and its authored `label`; and the lean `get_cards` `text` view answers the same computed Term facts as the full view. The `create_successor` and `insert_card` descriptions name `hub` and `term`, and the `list_links` description states the Term fields. No existing field, argument, bound or ranking changed. zt 0.38.0.
- `2026-10-25` — S16 (#158): every `get_cards` `text` entry and every `get_tree` summary publishes the reasoning split of its Links. `links` keeps every authored target (a general reader still sees a Term use); `kinds` names only announced relations, so a plain reference and a Term use are never in it; the new `term_use_targets` names the targets reached with a Term use, which the GUI graph views hide behind one switch and the checker reads as no reasoning Link. `get_cards` `text` reads the three from the derived index in one pass and answers a target with both forms in both lists. No tool argument, page bound, limit or other reply field changed; the `get_cards`/`get_tree` descriptions state the triple. zt 0.37.0.
- `2026-10-25` — S12 (#154): the optional Term-label read mode. `get_card`, `get_cards` and `get_tree` accept `term_links: "raw"` (the default, and an explicit request for it) or `"label"`; a label read projects `body`, stored `text` and `excerpt` through the shared `zt_check::text::strip_term_links`, keeps every ordinary Link and every non-Term byte, and adds `term_links: "label"` to the reply and to each projected Card. `get_tree` refuses the mode without `bodies`, since a summary has no body to project, and an unknown value is refused. Both reads compute `statement_fingerprint`, `restatement` and every other fact from the raw authored body, so a projected body is never an edit base or a fingerprint input; the raw default is unchanged and batch previews keep it. The `initialize` instructions and the three tool descriptions state the mode. New `tests/term_projection.rs` (2 tests) drives the whole contract on a real service. zt 0.33.0 (zt-check 0.9.0).
- `2026-10-25` — S11 (#153): `list_broken_links` reports a Term use whose target row exists but is no Term head (`reason: "not_head"`) beside a missing one, and every Term row carries the authored `label` read from its source's shared parse. The generated tail's `## Term uses` section is written by the derived index, so `get_card` text carries it and `get_terms`/`list_broken_links` agree on the use. No tool argument changed. zt 0.32.0.
- `2026-10-25` — S09 (#152): the `get_terms` reply's coverage faults now carry `rule: "T8"`, and the list audit adds `extra_column` and `hidden_comment`; the `initialize` instructions state the named Term Card's authored template (head lines, section order, the `来源：` trailer, the `自动链接：否`/`自动链接理由：` opt-out) and the continuation part's `类别：`/`续：[[head]]`/`推导（续 k/n）：…` shape. No tool argument or other reply field changed; the checker's T1–T10 rules run on the stored Card through the write gate and `--cards`.
- `2026-10-25` — S10 (#151): the `initialize` instructions teach the direct Term use `[[label@address]]` (1–40-character label, one `@`, a Regular Location that names a Term head); a new use on another Card is refused and a label mismatch is advice. No tool shape changed: `create_successor`, `edit_card`, `apply_batch` and the raw reads carry the same fields, and a written Term use appears in `get_terms` and the Card's own `term_uses` facts. zt 0.30.0 (zt-check 0.7.0 shares the lexical scan).
- `2026-10-25` — S08 (#150): the new read tool `get_terms {at}` returns one Term list's computed structure (rows, raw row duplicates, heads, parts, unfiled Cards, stored Term uses, the seven faults, coverage) with its archive revision and identity in one transaction; it accepts a list, any Card under one, or a tree with exactly one list, refuses an ambiguous tree by address, refuses any page bound, and answers the typed `term_placement` error for a cycle or a chain past 128 steps. `get_card`, the `get_cards` `full` view and `get_tree` now carry `term_role`, `term_list` and `term_uses` on a Term Card. zt 0.29.0 (zt-check 0.6.0 adds the raw row reader).
- `2026-10-24` — S07 (#149): `create_successor`, `edit_card` and `insert_card` accept the `term` field and `type: "term"`; `search_cards` accepts the sixth type. A create with a name on another type fails as an invalid field, and the canonical batch request includes the normalized name so two creates that differ only in it are different requests.
- `2026-10-24` — #148 S06: `initialize` now also declares `zt_check_version` and the three stable check-contract versions of the stdio build, and every `get_cards` reply carries `check_contract` (rule/diagnostic/applicability versions, effective policy and hash, limits, stage, archive identity/revision, term capabilities) from the same read transaction. A client compares the proxy declaration with the read reply's contract; no new tool or endpoint was added. zt 0.27.0.`r

- `2026-10-22` — #140 S17: the `initialize` answer's `INSTRUCTIONS` state the owner's Lock policy in the agent's own terms — a Card whose `lock` is set belongs to a locked tree, it stays readable and linkable, the thought continues in another unlocked tree, only the owner changes Locks, a Card lock never widens Access, and a `card_locked` error is a destination decision and a planning error (no retry, no different Access, no direct database change, no other client's write path). The paragraph names no GUI route, no token and no unlock tool, so the owner's authority stays policy-based (`skills/zt/SKILL.md` and `skills/zettelkasten/SKILL.md` carry the same rule). New unit test `initialize_states_the_lock_policy_without_a_route_or_a_token`; `scripts/book-digest/tests/agent-lock-guidance.tests.ps1` reads the same text from a real `zt mcp` handshake.
- `2026-10-21` — #132 S09: one structured Lock refusal for every MCP writer, and safe identified receipt replay. A refused write answers the design's `card_locked` object (`error`, `message`, `tree`, sorted/deduplicated `cards`, the exact `reason` out of `edit`/`delete`/`move`/`create-inside`/`move-inside`/`pinned-move`/`pinned-delete`, `hint`, optional pin `sources` and the `locks` blockers) in the existing `isError` tool result, mapped by downcasting `tree_lock::Refusal` beside `read::Limit` and `batch::Conflict`; the plan-time index mismatch stays a separate `index_integrity` object. The Workspace denial still answers first, and `plan_changed`/`already_locked`/`not_locked`/invalid arguments/integrity faults stay distinct. A committed receipt replays its stored result verbatim after its Card is locked (no Card write, no re-annotation), while a new `op_key` asking for the same edit is refused; a batch refused at a locked item rolls back every unseen Card, receipt, Topic allocation, Link row and revision and keeps earlier receipts. R052 pins the seal to `card::authored_fingerprint`, never the batch receipt fingerprint.
- `2026-10-21` — #126 S03: every Card object and summary names the active Lock that governs it. `get_card`, both `get_cards` views, `get_tree` (with and without `bodies`), `search_cards` in both modes and `export_titles` add `lock` (`null` or `{lock_id, tree, since}`, `tree` the Locked tree's root address) and `pinned_by` (sorted, deduplicated Locked roots); `list_trees` adds `locked`; `get_card`/`get_cards` `writable` is now this client's Workspace permission **and** no active Lock, so a Locked agent Card answers false while a pinned target stays true. The lean `get_cards` `text` view reads one `LockView` for the whole request and answers the same facts as `full` at the same `archive_revision`. Additive only: the tool arguments, the selection and the ranking of every read are unchanged, and the tool descriptions state the new fields.
- `2026-10-21` — #124 S01: a Tree Lock refusal reaches MCP as the existing `isError` result whose structured content carries the typed refusal object, using the same downcast chain as `Limit` and `Conflict`. No Lock control tool exists; owner authority stays on the GUI routes. S09 (#132) later replaced the shipped `code`/`card`/`lock_id`/`locked_tree`/`pinned_by` fields with the design's `card_locked` vocabulary above.
- `2026-10-19` — #106 S13 re-verification: `get_register` takes an optional `at` and answers `terms_at`/`terms`, the accepted register terms that one Card carries — the rows that name it plus the accepted labels its own substantive title and prose state (§9.1 D196). The derivation reads that one Card's authored body inside the register's read transaction, so the indexed read keeps its economy and `terms_by_card` (the explicit destinations) keeps its size; the tool description states both, and `tests/register_entries.rs` covers a non-target Card, a `来源` line, a navigation list, a Hub Card, a tree root, and a scoped label.
- `2026-10-19` — #105 S12: the hub reads carry the entry-section exception and the cross-book advice. `read::hubs` now keeps Topic Card bodies in its one-pass read (a Topic body holds the `## 入口` section), `list_hubs` reports those sections under `entries` and stops reporting a topic hub a valid section replaces, and `get_hub` adds `one_book` (with the bounded member and register-target bodies it needs) as advice, never a fault. The `get_hub` and `list_hubs` descriptions state both. The projection shapes are otherwise unchanged.
- `2026-10-19` — #104 S11: `get_register`'s view adds the declared `词条分册` parts' accepted labels, the `duplicates` list (an equivalent row left behind by an interrupted publication, counted once), and the `part-label`/`part-unlisted` faults. `read::register` loads every immediate Side successor of the register in its read transaction, so a part the root no longer declares is reported instead of becoming invisible; `read::card` loads the register of a Card whose term row lives in a declared part, so `hubs_of` reports that part's term and target index as membership. The tool descriptions of `get_register` and `get_hub` name the new fields and faults. The projection shape is otherwise unchanged: `entries`, `entry_total`, `entry_next_offset`, `parts`, `faults`, `complete`, `terms_by_card`, `restatements`, `bounds`, `archive_revision`, `archive_identity`.
- `2026-10-19` — #101 S10 re-verification: `get_register` now reports one `ambiguous` fault per term label written with different destinations (every target stays; no sense is chosen), and `get_hub` on a register keeps the hub report's own policy faults (H5 rows, H8 line reasons) in `faults` beside the entry projection's faults instead of replacing the list, with a row fault both check reported once (D276). The tool descriptions state both. Covered by `tests/register_entries.rs`.
- `2026-10-19` — #93 S03 re-verification: the `get_hub` description lists the hub fault names by hand and was missing `anchor-title`; it now names it, in the order `check` computes faults. The fault itself is [Hub Cards](hub-cards.md)' contract.
- `2026-10-19` - The two lock-contention fixtures no longer race a fixed sleep against process startup: the patience fixture holds the stale lock until its refusal is observed (60 s cap), and the acquired-wait fixture holds for 20 s so the write must still wait more than five; a loaded host cannot flip either outcome. `tests/workspaces_mcp.rs`.
- `2026-10-19` — #111 S14: `search_cards mode: entry` folds confirmed restatements. A row of a confirmed group adds `folded`, `member_total`, `representative`, `members` (each member with `role`, `statement` `entry`/`substantive`, `matched`, `kept`, `canonical`), and `members_truncated`; the reply adds `folded_total` beside `total` (matching Cards) and `row_total` (rows after folding, before the page limit), and `bounds.members_max` and `scanned.restatements`/`scanned.statements` state the work. The tool description states what may fold (an accepted `## 同述入口` entry, or two equal exact statement fingerprints of Idea Cards: an equal body on a Model part, Event Card or Finding Card is no demonstrated restatement) and that plain mode is unchanged. Covered by `tests/search_rank.rs`.
- `2026-10-19` — #93 S13 (#106): `search_cards` gains `mode: plain|entry` (`plain` default, so the existing order and the single-`results` shape are untouched). The entry path calls `entry::search`, the same ranking the GUI's `/api/search mode=entry` serves: exact address, register term and its entry Cards, hub member line and the Card it opens, model head, title, body; rows carry `role`, `rank_tier`, `matched_term`/`matched_line`, `reason`, `origin`, and surviving `entry_targets`, and the reply carries `registers`, `register_missing`, `register_faults`, `bounds`, `scanned`, and `archive_fingerprint`. An empty query keeps the existing type/form listing in every mode; an unknown mode is an error. `INSTRUCTIONS` states the mode. Covered by `tests/search_rank.rs`.
- `2026-10-19` — #93 S10 (#101): `get_register` reads the concept register's accepted entries for one Workspace (term, every one of its one to three targets with the bounded authored body, origin, faults, declared parts, `terms_by_card`, confirmed restatements, archive identity/revision, and `entry_offset`/`entry_limit` paging). A register-less Workspace answers `register_missing` with no entries instead of an error. `get_hub` on a register adds the same projection; `get_hub`'s two page arguments never truncate its hub report. `get_card` `hubs` now names a register term's second and third targets with `term` and `target_index`.
- `2026-10-18` — Reverify [issue #68](https://github.com/liudesheng9/zet/issues/68) at the MCP/helper/compiler boundary: assert the durable receipt (operation key, canonical request hash, exact result, UTC commit time) and that a rolled-back batch leaves no receipt, so its corrected retry applies once. Remove the stale "compiler/crash qualification pending" note; the helper and the `terms` compiler now drive this path.

- `2026-10-18` — Reverify [issue #65](https://github.com/liudesheng9/zet/issues/65) at the MCP/CLI boundary: add the T01 legacy-migration oracle and idempotency test, the T02 aborted-migration state assertions, the T10 live-lock-holder refusal, the unknown-index-version refusal (an unsafe downgrade or mixed old/new writer cannot start), and the R067 test that a new target takes over the Broken links that already named it. The migration revision fix is recorded in [Service, CLI and storage](service-and-cli.md).

- `2026-10-17` — Add the lean distinct `outbound_count`, preserving the full view's valid/Broken/repeated/fenced target semantics. Public MCP tests compare the count after a confirmed target deletion; ownership inference needs no full projection.

- `2026-10-17` — Extend the lean text batch with existing summary facts needed by scoped checks and link-candidate exclusion; compare them with the tree/full-Card projections through public MCP tests.

- `2026-10-17` — Add indexed per-request reads, complete model-context loading, `get_cards`, tree bodies and title export, structured read limits and large-context diagnostics. Compare projections with the full GUI Snapshot, including shared/math/plain-citer context, exact tree selection, repeated Broken occurrences and concurrent revisions.

- `2026-10-17` — Extend public integration coverage for Link-index integrity/reindex, scoped title/Link updates, atomic metadata revisions, failed legacy migration recovery and Windows sharing-lock retries. MCP tool schemas are unchanged in this step.

- `2026-10-16` — The `insert_card` description no longer claims every `create_successor` field; it names `level` and `form` as `edit_card` work, checked by a unit test.
- `2026-10-16` `753bd7b` — Finding Cards: `type: finding` in every type enum, Finding counts in `list_trees`, Finding Cards in `INSTRUCTIONS` (zt 0.20.0).
- `2026-10-15` `9918ba6` — Math form: `form` on `create_successor`, `edit_card`, and `search_cards`; `get_card` reports `form`; `get_model` reports `math`; unit and theory rules in `INSTRUCTIONS`.
- `2026-10-15` `9cf4097` — `INSTRUCTIONS` names `印证` and `参照` as kind words and `引出` as a plain reference (zt 0.18.1).
- `2026-10-15` `6b36918` — Document links: `scholar_archive_file` returns `link`; `INSTRUCTIONS` explains figures and Document links (zt 0.18.0).
- `2026-10-15` `33ecec2` — `get_card` finds a Card's hubs with `hub::hubs_of`.
- `2026-10-14` `82eac86` — Hub Cards: `get_hub` and `list_hubs` with their limits, `type: hub`, hub levels through `level`, `get_card` reports `hubs` (zt 0.16.0).
- `2026-10-13` `1bec685` — Derivation chains: `get_model` `build.chains` and `INSTRUCTIONS` (zt 0.15.0).
- `2026-10-13` `4f0414d` — The GUI runs inside the service; the tests set `ZT_GUI_PORT=0` (zt 0.14.0).
- `2026-10-13` `b61f2c4`, `7d636e4` — `delete_card` takes `into` to re-point Links (zt 0.13.1); Model Cards take an elaboration `level`, reported by `get_card` and `get_model` (zt 0.13.0).
- `2026-10-12` `7a878da` — `insert_card`, `move_card` `before` and `alone`, and the `build` report in `get_model` (zt 0.12.0).
- `2026-10-12` `d92f367`, `2026-10-11` `2b05ba6`, `eec0940` — Open models: parts join by Link and Links have kinds (zt 0.10.0); author-chosen facets and emphasis (zt 0.7.0); `get_model`, Model parts with `facet` (zt 0.6.0).
- `2026-10-11` `ea9a8f0` — `scholar_archive_artifact`, and `require_present` on every written text (zt 0.9.0).
- `2026-10-10` `09f7e46`, `4e990a0` — Event and Model Cards with `type` (zt 0.5.0); the five read-only `scholar_archive_*` tools through the Scholar Archive bridge.
- `2026-10-10` `1f0db11`, `db67049`, `d52b4ae` — The first server: Workspaces, agent Access, the Card tools, `.mcp.json`, and `tests/workspaces_mcp.rs`; dump tests for Workspaces.
- `2026-10-16` — Wiki doc created.
- `2026-12-06` — `read::titles` (`export_titles` in `src/read.rs`) now reads stored `card_title` and `is_restatement` columns via SQL `CASE WHEN card_title IS NULL OR is_restatement IS NULL THEN text ELSE '' END` so steady archives skip parsing every Card body, while legacy NULL rows still fall back to `parse_card_text`.
- `2026-11-01` — zt **0.53.1**: the read-reply limit (`reply_bytes`, 8 MiB) is per connection: a program client may raise it for its own `zt mcp` process with `ZT_READ_LIMIT_BYTES` (8–256 MiB; a value below the default keeps the default). LLM clients keep 8 MiB, so a tool result stays small. zt-check's MCP client (used by zt-digest) asks for 64 MiB, because the 4,400-Card tree of atkinson2015lectures was an 8.8 MB `get_tree` reply without bodies. Test `a_program_client_may_raise_the_reply_limit_for_its_connection`.
- `2026-12-11` — **Literature-Attached Connection Subtrees** (`docs/literature-connection-subtrees-proposal.en.md`): `src/scope.rs` enforces Literature write isolation (`literature_target` parses `place:`/`handle`/`~` strictly before `/`), blocking edits, links, and indirect Citation-key renames touching attached subtrees (`Hart1995~1`); `src/read.rs` excludes Connection trees from `zone: "literature"` (`export_titles` / `list_trees`) while serving them under `zone: "connection"`; `src/mcp.rs` exposes `attached_to` in `create_connection_tree` and `seed_connection_tree` schemas.
- `2026-12-15` — **Connection & Coordinate tools in `apply_batch`**: `src/mcp.rs` exposes `create_connection_card`, `move_placement`, `move_coordinate`, `reorder_coordinates`, `detach_coordinate`, and `card_id`-based `delete_card` in `apply_batch`'s `tool` schema enum and description.
- `2026-12-30` — **Phase 5 (`P5.6`)**: `src/mcp.rs` accepts optional `verified_quotes` on `create_successor`, `edit_card`, and `apply_batch` items, and returns persisted `verified_quotes` in revision-pinned `get_card` and `get_cards` readback (`src/read.rs` legacy migration test updated for the `verified_quotes` column).

