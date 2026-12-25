# Free Card Images: Proposal and Technical Design

Owner: Xingtong Chen  
Status: Proposal & Technical Design finalized after 2 rounds of review and over-design refutation with Astra (`gpt-6.3-astra`, high effort, standard tier) against baseline ZT `0.82.0` / `zt-check 0.27.0` at commit `6427eb9388192546a58450891daecbcd0c3a685c`.  
Scope: `src/artifact.rs`, `src/ops.rs`, `src/card.rs`, `src/gate.rs`, `src/gui.rs`, `src/gui/app.js`, `src/gui/app.css`, `src/gui/portable.js`, `src/gui/portable-rules.js`, `src/scholar.rs`, `src/hub.rs`, `src/model.rs`, `src/math.rs`, `src/term.rs`, `src/cited.rs`, `src/main.rs`, `src/session/`, `src/mcp.rs`, `src/dump.rs`, `src/export.rs`, `tools/zt-check/src/`, `CONTEXT.md`, `docs/wiki/`, `tests/`

---

## Executive Summary

This document proposes and specifies **Free Card Images**: generalizing ZT's **Artifact** system so users (and authorized agents) can freely **add, edit, and delete** images inside **any Card of any Card type**, independent of the Scholar Archive, while keeping existing Scholar Archive figures and provenance fully intact.

1. **Markdown remains the single source of truth (`![caption](artifact:<sha256>)`):** No parallel `card_images` SQLite table, no persistent per-image UUIDs, and no Card-scoped attachment folders. Every image occurrence lives in the Card's authored Markdown (`cards.text`), so adding, editing, or deleting an image automatically obeys Workspace Access, WriteScope, Tree Locks, multi-coordinate identity (`card_id`), Terminal Session (`$EDITOR`), `zt dp`, and `zt export`.
2. **Origin-agnostic, immutable content-addressed store (`artifacts/`):** `<archive_root>/artifacts/<sha256>.<ext>` stays immutable by SHA-256. Replacing an image stores new bytes under `<new_sha>.<ext>` and updates only the selected Markdown occurrence; deleting an image from a Card removes only that Markdown occurrence and never deletes shared disk bytes eagerly. Sidecar `<sha256>.json` stays flat and backward-compatible with one dominance rule: **Scholar Archive provenance dominates Local provenance** (a local upload of identical bytes never overwrites existing Scholar metadata).
3. **Consistent across all 7 Card types and all legal placements:** Codebase probes revealed that `zt-check` and ZT's structural extractors (`prose_lines`, `plain`, `excerpt`, `formal.rs`, `empirical.rs`, `cited.rs`, `term.rs`, `hub.rs`, `model.rs`, `math.rs`) currently mishandle Markdown images—dropping trailing prose after leading images, counting 64-character SHA-256 digests toward sentence limits, or letting captions satisfy scholarly evidence checks. One shared `pulldown_cmark` image parser and semantic projection (`tools/zt-check/src/markdown_images.rs`) eliminates all of these regressions across `idea`, `event`, `finding`, `model` (L1/L2/L3 and math units), `hub`, `term`, and `cited` Cards, while leaving the authoritative lexical Link scanner untouched so existing Locked trees never break.
4. **Lean v1 surface refined through 2-round Astra debate:** Six over-designs from Astra Round 1 were explicitly refuted and pruned—(a) `.quarantine/` + journal + auto-restore hooks replaced by dry-run / confirmed `--apply --older-than` `zt artifact prune`, (b) MCP bloated from 4 tools + fake `target` object + base64-only to 1 `store_artifact` tool accepting validated local `path` or `data_base64`, (c) `schema_version: 2` multi-origin sidecar matrix replaced by flat Scholar-dominates-Local provenance, (d) heavy `image` decoder crate + 200-frame decode + blanket SVG ban replaced by zero-dependency bounded header validation + static XML-aware SVG validation, (e) 8 CLI subcommands, custom JS undo stack, JS Markdown caret-relocator, `/api/edit` fingerprint migration, and Connection creation dialog rework trimmed to 3 CLI subcommands and native browser undo, and (f) `zt dp` kept non-blocking on missing artifacts with stderr warnings.

---

# Part I. Product Proposal

## 1. What the User Can Do

### 1.1 Add an Image (No Scholar Archive Required)

In the GUI writing desk (`openEditor`), on any writable Card:

- **Upload local file:** Choose **＋ Image or document → Local image…** (alongside the existing Scholar Archive figure and document pickers).
- **Clipboard paste:** Press `Ctrl+V` with an image or screenshot on the clipboard directly inside the Markdown editor.
- **Drag and drop:** Drop one or more image files onto the Markdown editor.
- **Reuse or cross-surface add:** Paste any `![caption](artifact:<sha256>)` returned by `zt artifact add` (CLI) or `store_artifact` (MCP), or copy an existing figure's Markdown from another Card.

Every insertion writes ordinary Markdown at the caret and updates the live preview immediately. A Card may contain multiple images, repeat the same image with different captions, or mix local images with Scholar Archive figures.

### 1.2 Edit an Image Inside a Card

Both inside the writing desk and directly from the **Reader figure lightbox (`showFigure`)** on any writable Card, the user can:

- **Edit caption:** Change the figure's caption text without altering image bytes or other occurrences of the same digest.
- **Replace image:** Upload/pick a replacement image file, storing new bytes under a new SHA-256 and updating **only the selected occurrence** while preserving its caption by default.
- **Copy Markdown:** Copy the canonical `![caption](artifact:<sha256>)` snippet.
- **View source:** When Scholar Archive provenance exists, retain the existing **From Scholar Archive · Work N · open it in the book** link and on-demand Explanation; when the image is local-only, show a quiet **Local image** label.

> [!NOTE]
> **Pixel editing (crop / rotate / draw) is deferred from v1.** Replacing a file covers the essential workflow without building a canvas editor (EXIF orientation, color profiles, animation flattening, lossy re-encoding). Because replacement already creates a new digest and updates the selected occurrence, a future lightweight crop/rotate tool plugs into the exact same replacement API.

### 1.3 Delete an Image From a Card

- **Remove from Card** (in the Reader lightbox or preview) deletes **only the selected Markdown occurrence** in that Card.
- The user can equally delete the `![caption](artifact:<sha256>)` markup in the writing desk or terminal `$EDITOR`.
- Neither action deletes bytes from `<archive_root>/artifacts/`, so other Cards, Locked trees, and undo/drafts sharing that digest are never broken.
- Disk reclamation of unreferenced artifacts is a separate, explicit owner CLI command (`zt artifact prune`).

### 1.4 The Deciding Example

Suppose `Smith2024/3` contains two occurrences of the same Scholar Archive figure (`aaaa…`, from Work 42, also used by four other Cards) and is mounted twice in Connection tree `~7`:

```markdown
The original estimates are shown below.

![Baseline estimates](artifact:aaaa…)

The robustness exercise uses the same table.

![Robustness comparison](artifact:aaaa…)
```

The user opens the second figure through one of the mounts in `~7` and replaces it with a locally edited chart (`bbbb…`):

| Object | Result |
|---|---|
| First occurrence in `Smith2024/3` | Still `artifact:aaaa…` (`Baseline estimates`) |
| Second occurrence in `Smith2024/3` | Updated to `artifact:bbbb…`, keeping caption `Robustness comparison` |
| Both mounts of `Smith2024/3` in `~7` | Immediately display the updated Card |
| Four other Cards referencing `aaaa…` | Unchanged |
| `artifacts/aaaa….png` & Scholar provenance | Preserved untouched; Explanation stays bound to `aaaa…` |
| `artifacts/bbbb….png` & local sidecar | Stored once with `source: { "kind": "local" }` |
| Authored fingerprint & Reverse links | Fingerprint updates; Link destinations and Reverse links stay intact |
| If `Smith2024` (Home) is Locked | Refused with the standard Tree Lock refusal |
| If only `~7` (host of mount) is Locked | Follows ZET's existing Coordinate-pin advisory-drift rule (`src/coord_lock.rs`) |

If the user later removes the second figure from `Smith2024/3`, `bbbb…` becomes unreferenced on disk and remains untouched until the owner explicitly runs `zt artifact prune --apply`.

### 1.5 Key Product Decisions

| Decision | Choice & Rationale |
|---|---|
| **Storage authority** | **Authored Markdown (`![caption](artifact:<sha256>)`) only.** Zero new SQLite tables or columns; all Card types, Coordinates, Locks, dumps, and exports work uniformly. |
| **Card type coverage** | **All 7 Card types (`idea`, `event`, `finding`, `model`, `hub`, `term`, `cited`) and all 3 Tree kinds** (Topic, Literature, Connection), preserving each type's existing legal placements and scholarly rules. |
| **Images in Card titles** | **Refuse new Artifact images in `# Title` / BibTeX titles.** Titles drive navigation, indices, and bibliographic identity; images belong in Card bodies. |
| **Image-only Idea Cards** | **Allowed when title is nonempty and ≥1 verified Artifact image is present.** Only the `I2` lower-bound prose refusal is waived; title, Broken Links, Locks, missing artifacts, source obligations, and upper bounds remain active. Structured types (`event`, `finding`, `model`, `hub`, `term`, `cited`) retain their required textual fields. |
| **Supported formats** | **PNG, JPEG, GIF, WebP, BMP, and validated static SVG** (16 MiB cap, ≤16,384 px per side, ≤32 MP). |
| **Caption syntax** | **Plain-text lossless captions** in structured editors/generators (`&`, `[`, `]` canonically encoded as `&amp;`, `&#91;`, `&#93;`), so new captions can contain Chinese, brackets, or literal `[[...]]` without accidentally authoring ZT Links. |
| **Tree Locks & Access** | Image edits are authored Card edits: governed by Home Tree Lock, owner Workspace Access (`human` vs `agent`), and MCP WriteScope. |
| **Portable export** | Read-only display of all local and Scholar images offline (fixing the existing BMP omission in `portable-rules.js`); mutation controls hidden. |
| **`zt del --all`** | **Unchanged:** preserves `artifacts/` (`src/archive.rs:3445–3457`), never runs automatic pruning. |

---

# Part II. Technical Design

## 2. Architecture Overview & Invariants

The complete v1 feature adds:
- **0** new SQLite tables or columns (Coordinate schema & writer epoch remain `6`).
- **1** shared Markdown image parser & semantic projection (`tools/zt-check/src/markdown_images.rs`).
- **1** short-lived Artifact-store lock (`<archive_root>/zt.artifacts.lock`).
- **1** backward-compatible flat sidecar provenance rule (`Scholar > Local`).
- **2** new GUI HTTP write routes (`POST /api/artifact/upload`, `POST /api/card/image`).
- **3** CLI subcommands (`zt artifact add`, `info`, `prune`).
- **1** new MCP tool (`store_artifact`).

All Card text mutations flow through ZT's existing transactional edit machinery (`src/ops.rs:792–945`), which already acquires `zt.edit.lock`, opens an `Immediate` SQLite transaction, enforces Workspace Access, WriteScope, Tree Locks, Card-type/model validation, write-gate evaluation, Link-index sync, and `coord::collect_card_trees` dirty-tree notification across every Coordinate of the edited `card_id`. No image endpoint may issue a standalone `UPDATE cards SET text = ...`.

---

## 3. All-Card-Types Audit & Semantic Image Projection

### 3.1 Existing Checker Bugs Uncovered

Offline probes against `zt-check 0.27.0` (`tools/zt-check/src/text.rs:385–395,471–506` and type-specific modules) reproduced concrete bugs that would cause both **false refusals** and **false acceptances** across Card types if local images were enabled without fixing image parsing:

| Root Cause | Affected Types & Rules | Observed Defect |
|---|---|---|
| `prose_lines` skips any line starting with `![`, while `plain()` does **not** strip inline images (`tools/zt-check/src/text.rs:385–395,471–506`) | All types (`R2`, `R6`, `R18`, `R19`, `R22`, `I2`) | `![fig](artifact:…)实际陈述。` drops the prose sentence completely (`I2` = 0); `实际陈述。![fig](artifact:…)` counts the 64-hex digest as prose (`R2` = 74 chars); unpaired `$` in caption triggers `R22`; standalone vs inline captions disagree on `R6`; `# Title ![fig](…)` evades `R19`. |
| `src/ops.rs:4552–4581` `excerpt()` mirrors the whole-line skip | All Maps / Table / Reader previews | Blank excerpts on image-only Cards; raw `artifact:<64-hex>` leaked into excerpts on inline images. |
| Raw body scanning without stripping images | `finding` (`F2`, `F3`), `event` (`E1`), `cited` (`C1`, `C2`, `C5`, `src/cited.rs:82–89`) | An image makes an empty `Cited` section pass `C1` or adds a fake sentence; a caption with `来源：` / `参考文献第` / `[[book]]` confuses `F2` / `cited`; blank lines around an image break `F3` result-list counting; raw `|` in caption corrupts table column counts. |
| Raw section/symbol scanning | `model` L1 (`src/model.rs:985–1017`), L2 (`formal.rs`), L3 (`empirical.rs`), `math` (`src/math.rs:232–276`) | A figure inside `引入` becomes a phantom `import_target` fault; an image-only `为什么` section falsely satisfies `FM3`; captions containing `图 2 标准误 3` satisfy `EM1`/`EM2`; captions containing `(H1)` trigger false `math::named_labels` references. |
| Raw member/head scanning | `hub` (`src/hub.rs:186–244`), `term` (`src/term.rs:246–268`, `tools/zt-check/src/term.rs:874–929`) | `- [[3/2]] ![fig](artifact:…)` uses digest chars to pass `reason_chars`; image before Term head's first `##` or after `来源：` fails `T1`; image inside a Term table truncates table parsing. |
| `editMetadata()` ignores body edits (`src/gui/app.js:13990–14011`) | Literature root (`kind == 'literature'`) | Opens the writing desk with an editable Markdown pane + figure button, then discards `_text` on Save (silent data loss). |

### 3.2 Shared Module: `tools/zt-check/src/markdown_images.rs`

Add one reusable, `pulldown_cmark`-based module inside the process-free `zt-check` core crate (available to both `zt` and `zt-check` without the `cli` feature):

```rust
pub enum ImageSyntax {
    Inline,      // ![caption](artifact:<sha> ["title"])
    Reference,   // ![caption][ref] with [ref]: artifact:<sha>
}

pub struct ImageOccurrence {
    pub index: u32,                      // 0-based order in authored body
    pub span: Range<usize>,              // UTF-8 byte span of full image markup
    pub destination: String,
    pub digest: Option<String>,          // Some(64-hex) when artifact:<valid>
    pub caption: String,                 // decoded alt text
    pub syntax: ImageSyntax,
    pub alt_span: Option<Range<usize>>,  // byte span inside [...]
    pub dest_span: Option<Range<usize>>, // byte span of destination
    pub editable: bool,                  // false for nested/ambiguous constructs
}

/// All Markdown image occurrences in authored body (strictly before `<!-- zt:reverse-links -->`).
pub fn occurrences(authored_body: &str) -> Vec<ImageOccurrence>;

/// Semantic projection: replaces non-newline bytes of every parsed image span with spaces,
/// preserving line numbers and surrounding prose. Never mutates persisted Markdown.
pub fn without_images(authored_body: &str) -> Cow<'_, str>;
```

Key design property: replacing removed non-newline bytes with spaces preserves exact line numbers for error diagnostics while stripping image syntax, captions, and 64-character digests completely from prose/structural checks.

### 3.3 Per-Card-Type Rules Matrix

All 7 Card types and all 3 Tree kinds retain their existing legal placement constraints (`src/card_type.rs:69–78`: Tree roots are `idea`; `src/connection.rs:1742–1752`: Connection native Cards are `idea`, `event`, or `finding`; other types may be mounted in Connection trees and edited at their Home).

| Card Type / Kind | Image Behavior & Required Fix |
|---|---|
| **`idea`** (Topic root/regular, Literature note, Connection root/native) | Run `without_images` before `prose_lines`, `plain`, `R2`, `R6`, `R18`, `R19`, `R22`, `I2`, and `ops::excerpt`. Waive **only** the `I2` lower-bound refusal when `without_images` has 0 substantive prose chars AND the Card has a nonempty title + ≥1 verified Artifact image. Excerpt fallback: first prose → first nonempty caption → quiet `Image` label. |
| **Literature root (`kind == 'literature'`)** | Body images supported through `openEditor` body edit and Reader lightbox. Fix `editMetadata()` (`src/gui/app.js:13990–14011`) to render the Markdown pane read-only (with an explicit **Edit Card text** action) so BibTeX-only saves never discard image edits. Refuse Artifact images inside BibTeX titles. |
| **Connection root (`~n`) & native (`~n#k`)** | Edited via existing `e` (`openEditor`) and Reader lightbox; images work identically on titled and untitled Connection roots (`~7`) and native Cards (`~7#4`). Missing Coordinates (`missing`) remain non-editable. |
| **`event`** | Run `without_images` before `E1`–`E5`. Images may sit inside or between sections, but captions cannot satisfy date (`E1`) or required labels (`时间`, `地点`, `参与者`, `经过`, `来源`). |
| **`finding`** | Run `without_images` before `F1`–`F4` and source-book derivation (`src/gate.rs:1026–1032`). Figure-only lines are transparent to `F3` result-list continuity and cannot satisfy `来源：`. |
| **`model` (L1 Concept, L2 Formal, L3 Empirical)** | Run `without_images` before `model::import_lines` (figures in `引入` never trigger `import_target`), `formal.rs` (`FM1`–`FM6`, intuition, notation table, proof steps), and `empirical.rs` (`EM1`/`EM2`, table/figure locators, estimate values/SEs, design/spec extraction). |
| **`model` with `Math form`** (`theory`, `definition`, `axiom`, `theorem`, `proposition`, `lemma`, `corollary`) | Run `without_images` before `math::named_labels`, `part_labels`, premise/membership extraction, and study-order analysis so captions containing `(H1)` or symbols never pollute math structure. |
| **`hub`** (line, topic, field, register; incl. Spread-to-Hub draft) | Run `without_images` in `src/hub.rs` parsing, reports, and draft precheck. Digest chars never count toward `reason_chars`; standalone figures between groups create neither members nor faults. |
| **`term`** (list, head, continuation part) | Run `without_images` in `src/term.rs` and `tools/zt-check/src/term.rs`. Figure-only lines before `##` or after `来源：` do not fail `T1`; images cannot substitute for definitions, head fields, or table rows. |
| **`cited`** (list and individual work) | Run `without_images` in both `src/cited.rs` and `tools/zt-check/src/cited.rs` (`C1`, `C2`, `C5`, `参考文献第` lookup). Empty explanation sections with only an image still fail `C1`. |

### 3.4 Authoritative Link Scanner & Locked-Tree Compatibility

Changing `tools/zt-check/src/text.rs:967–1054` globally to exclude image captions would alter the computed Link set of untouched archived Cards, potentially breaking `src/tree_lock.rs:2101–2121` integrity checks on existing Locked trees. Therefore v1 enforces four clean rules:

1. **Rule A — Canonical caption encoding on all new/edited captions:** One shared Rust encoder used by GUI upload/caption edit, Scholar Archive `keep_artifact`, CLI, and MCP encodes `&` → `&amp;`, `[` → `&#91;`, `]` → `&#93;`, escapes `\` and converts newlines to spaces (rejecting NUL/control chars, max 1,024 Unicode scalars). CommonMark renders `&#91;A&#93;` back as `[A]`, while the lexical Link scanner never sees `[[`.
2. **Rule B — Legacy Markdown untouched:** Existing handwritten captions containing `[[…]]` retain their historical Link semantics; zero archive migration or Lock resealing is needed.
3. **Rule C — Strict separation of projections:**

| Consumer | Input Text |
|---|---|
| Prose metrics, `R2`/`R6`/`R18`/`R19`/`R22`/`I2`, `E`/`F`/`FM`/`EM`/`C`/`T`, `hub`/`model`/`math` content analysis, `ops::excerpt` | Image-projected text (`without_images`) |
| Authoritative ordinary & Term Link extraction, Reverse links, Link index, WriteScope, Lock pins & integrity, authored fingerprint | Original authored text |

   *(Do not pass `without_images` blindly into `gate::entry` or `gate::gather`, since both also extract authoritative Links at `src/gate.rs:903–919,1010–1032`.)*
4. **Rule D — Protect legacy Links during Reader quick actions:** If a selected legacy image occurrence contains an authoritative Link span, **Replace** may proceed when it modifies only the destination span; **Caption edit** or **Remove** opens the writing desk with that occurrence selected and explains that it holds ZT Links. Additionally, `POST /api/card/image` verifies before committing that the edit does not unexpectedly alter ordered Link targets or Term uses (e.g., deleting an image that sat between `[` and `[`).

Bump `tools/zt-check/src/contract.rs` rule version (and applicability version if the `I2` image-only signature changes), keeping the legacy ratchet active so old and proposed Cards use the same updated projection.

---

## 4. Artifact Storage, Provenance, Validation & Security

### 4.1 Flat, Backward-Compatible Provenance (`<sha256>.json`)

Keep the existing flat JSON layout `{ sha256, bytes, file, source }` with zero schema-version migration:

```json
{
  "sha256": "<64 lowercase hex>",
  "bytes": 182734,
  "file": "<sha256>.png",
  "source": {
    "kind": "local"
  }
}
```

Existing Scholar Archive records retain `{ scholar_archive, work_id, file_id, path, caption }`. Local records intentionally omit original host filesystem paths, usernames, and upload timestamps to avoid leaking private host metadata.

**Precedence rule (Scholar dominates Local):**

| Existing `<sha256>.json` | Incoming Origin | Action |
|---|---|---|
| Missing | Local | Write `source: { "kind": "local" }` |
| Local | Local | Reuse; refresh blob `mtime` |
| Valid Scholar (`file_id` + `path`) | Local | **Leave entire sidecar untouched**; refresh blob `mtime` |
| Local | Scholar | Upgrade `source` to Scholar provenance |
| Scholar | Scholar | Refresh Scholar provenance as today |
| Parseable JSON with valid Scholar `source` but damaged outer `sha256`/`bytes`/`file` | Either | Repair outer fields while preserving Scholar `source` |
| Unparseable / corrupt JSON | Either | Log repair warning and rewrite with valid incoming provenance |

- `in_document` and on-demand Scholar `explanation` lookups remain unchanged and bound to `image_sha256`.
- Refreshing the blob file's `mtime` on duplicate ingestion guarantees that reusing an old unreferenced image resets its `prune` grace age without rewriting bytes or touching Scholar provenance.

### 4.2 Concurrency & Lock Ordering

Introduce one short-lived archive-wide Artifact lock: `<archive_root>/zt.artifacts.lock` (following `src/archive.rs` lock conventions):

- **Shared lock** (or read coordination): held by `zt dp` / `zt export` from snapshot capture through artifact file staging (released before compression or Scholar network calls), preventing a concurrent `zt artifact prune` from unlinking staged images.
- **Exclusive lock**: held by `artifact::store` during blob + sidecar commit and by `zt artifact prune --apply`. Never held while reading HTTP streams, waiting on Scholar Archive, or waiting on `$EDITOR`.
- **Strict lock acquisition order** whenever both locks are required: `zt.edit.lock → zt.artifacts.lock`.

### 4.3 Zero-Dependency Image Validation & Static SVG Rules

ZT's `Cargo.toml` has only 14 direct dependencies and never decodes or transcodes pixels server-side; the user's browser renders artifacts inside `<img>`. Instead of adding a heavy `image` codec crate, replace `artifact::sniff` with bounded (~100-line) header/container validation:

| Limit | Value |
|---|---|
| Max encoded bytes (GUI / CLI / MCP `path`) | 16 MiB |
| Max decoded bytes (MCP `data_base64`) | 4 MiB |
| Max width or height | 16,384 px (checked arithmetic, `> 0`) |
| Max pixels per image (`width * height`) | 32 megapixels |
| Max caption length | 1,024 Unicode scalar values |

| Format | Structural Validation |
|---|---|
| **PNG** | 8-byte signature, leading `IHDR` chunk, legal dimensions, plausible chunk framing & `IDAT` presence |
| **JPEG** | `SOI` (`FF D8`), bounded marker traversal, valid `SOF*` dimensions, scan data present |
| **GIF** | `GIF87a` / `GIF89a`, logical screen dimensions, valid block framing |
| **WebP** | `RIFF` size, `WEBP` signature, valid `VP8` / `VP8L` / `VP8X` dimensions |
| **BMP** | `BM` file header, supported DIB header (`BITMAPINFOHEADER` / V4 / V5), valid pixel offset and signed dimensions |
| **SVG** | XML-aware static SVG validation (no raw substring check!): root element must be `<svg` (fixing HTML-with-`<svg>` polyglots), well-formed XML, reject `<!ENTITY` / `<!DOCTYPE` entity expansion, `<script>`, `on*=` event attributes, `<foreignObject>`, SMIL animation elements (`<animate*>`, `<set>`), `javascript:` / `data:` executable URLs, external `http(s):` resource URLs in `href`/`xlink:href`/`src`/CSS `url(...)` while **permitting** standard XML namespaces (`xmlns="http://www.w3.org/2000/svg"`) and internal fragment references (`href="#glyph1"`, `url(#clip1)`), plus element/nesting bounds. Test against real matplotlib, Graphviz, Inkscape, and TikZ SVG outputs before freezing the allowlist. |

*(Existing Scholar Archive SVGs that fail stricter static validation are never silently deleted; they report an explicit diagnostic if re-ingested.)*

### 4.4 Verified Availability (`ArtifactStatus`) & Transactional Check

Fix the existing `artifact::path()` vs `artifact::read()` bug where a corrupted file on disk passed `require_present`, `/api/artifact` (`held: true`), and `zt dp` only to fail rendering and export.

Define three statuses:

```rust
pub enum ArtifactStatus {
    Present, // file exists, passes header/format check, and SHA-256 matches filename
    Missing, // no matching file for digest
    Corrupt, // file exists (or multiple conflicting extensions) but fails hash or format check
}
```

- `artifact::verify(root, digest) -> ArtifactStatus` checks all `KINDS` extensions (never letting a corrupt `.png` shadow a valid sibling extension) and verifies SHA-256.
- **Authoritative write-time check moves inside the Card-write transaction** (under `zt.edit.lock`), preventing a race where `zt artifact prune` deletes an image between pre-validation and commit. Pre-lock checks remain as fast UX feedback. Use a small per-operation verified-digest cache for batches.
- **Ratchet for legacy corrupt references:** Newly added artifact references must be `Present`; if an existing Card already references a `Corrupt` or `Missing` digest, permit editing other parts of the Card, replacing that digest, or removing it so users are never trapped.
- Update `artifact::require_present`'s error wording (`src/artifact.rs:185–187`) from Scholar-only to origin-neutral:
  > *"the Card shows `artifact:<sha>`, which this archive does not hold; upload a local image, run `zt artifact add`, call `store_artifact`, or take it from Scholar Archive first."*

### 4.5 HTTP Response Hardening

Keep existing headers on `GET /artifact/<sha>` (`src/gui.rs:5987–5999`)—`Cache-Control: max-age=31536000, immutable`, `X-Content-Type-Options: nosniff`, `Content-Security-Policy: sandbox; default-src 'none'; style-src 'unsafe-inline'`—and add:

```http
Cross-Origin-Resource-Policy: same-origin
```

---

## 5. HTTP API & Occurrence Correlation

### 5.1 New Route 1: Binary Local Upload (`POST /api/artifact/upload`)

```http
POST /api/artifact/upload
X-ZT-Token: <gui-token>
Content-Type: application/octet-stream
Content-Length: <bytes>

<raw image bytes>
```

Response (`200 OK`):

```json
{
  "sha256": "<64 lowercase hex>",
  "address": "artifact:<64 lowercase hex>",
  "media_type": "image/png",
  "bytes": 182734,
  "width": 1600,
  "height": 900,
  "deduplicated": false,
  "markdown": "![](artifact:<64 lowercase hex>)"
}
```

**Server wiring (`src/gui.rs`):**
- Intercept `/api/artifact/upload` **before** the UTF-8 JSON reader at `src/gui.rs:2226–2249` (after existing Host validation, `X-ZT-Token` check, and feature gate).
- Reject declared `Content-Length > 16 MiB` immediately (`413`), and read stream through `.take(16 MiB + 1)` so chunked bodies are equally bounded.
- Add a `PendingWrite::Upload { request, bytes }` variant to `PendingWrite` (`src/gui.rs:286–299`) with bounded queued upload bytes so the writer lane handles storage without blocking request threads or overflowing RAM.

### 5.2 Extended Route: Artifact Metadata (`GET /api/artifact?sha=<sha>`)

Return verified availability and status while keeping all existing fields intact:

```json
{
  "sha256": "<sha256>",
  "held": true,
  "status": "present",
  "media_type": "image/png",
  "bytes": 182734,
  "source": { "kind": "local" },
  "in_document": null
}
```

`held` is `true` only when `status == "present"` (verified hash).

### 5.3 New Route 2: Reader Occurrence Mutation (`POST /api/card/image`)

Added to `writes_on_post` (`src/gui.rs:301–312`). Request body (JSON):

```json
{
  "card_id": "<uuid>",
  "coord_id": "<optional uuid>",
  "base_fingerprint": "<authored-fingerprint>",
  "image": { "index": 1, "sha256": "<old-sha256>" },
  "action": "caption" | "replace" | "remove",
  "caption": "Updated caption",
  "replacement_sha256": "<new-sha256>"
}
```

**Transactional execution (under `zt.edit.lock` + SQLite `Immediate` transaction):**
1. Resolve `card_id` to its live Card; if `coord_id` is present, verify that station resolves to `card_id`.
2. Enforce Access, WriteScope, and Home Tree Lock.
3. Verify current authored fingerprint equals `base_fingerprint` (else `409 card_changed`).
4. Parse authored body via `markdown_images::occurrences`, resolve `image.index`, verify `digest == image.sha256` and `editable == true` (else `409 image_changed`).
5. Apply Rule D (legacy Link guard) and construct the single-span edit:
   - `caption`: encode caption canonically and replace `alt_span` (or rewrite reference-style occurrence inline).
   - `replace`: verify `replacement_sha256` is `Present`; replace `dest_span` (or convert reference-style `[fig]` occurrence to inline `![caption](artifact:<new_sha>)` so shared `[fig]:` definitions stay intact).
   - `remove`: delete `span` (and its now-empty line if standalone; never join adjacent paragraphs or strip surrounding text).
6. Re-parse the candidate body to verify exact expected occurrence delta and unchanged Link/Term targets.
7. Commit through existing `src/ops.rs` Card-edit transaction (preserving typed metadata, running write gate, syncing Links, collecting dirty trees via `coord::collect_card_trees`).
8. Return `{ card_id, address, changed, authored_fingerprint, archive_revision, warnings }`.

**Error codes:** `400` (`invalid_request`, `invalid_digest`), `403` (`invalid_gui_token`, `workspace_read_only`, `scope_refused`), `404` (`card_missing`, `artifact_missing`), `409` (`card_changed`, `image_changed`, `tree_locked`, `artifact_corrupt`), `413` (`image_too_large`), `415` (`unsupported_image`), `422` (`invalid_image`, `card_check`), `503` (`writer_busy`).

### 5.4 Exact `data-image-index` Correlation (Bang-Ordinal Mapping)

`src/gui.rs` preprocesses Card Markdown through `normalize_math_delimiters` (`5340–5393`), `protect_table_pipes` (`5163–5336`), and `fence_html_charts` (`5404–5446`) before `pulldown_cmark` rendering, shifting byte offsets.

**Invariant:** All three preprocessors preserve every literal ASCII `!` byte in its original order (documented as a contract and covered by unit tests).

**Algorithm (10 lines, zero source maps or DOM guessing):**
1. Parse raw authored body with `markdown_images::occurrences` and map `span.start -> ImageOccurrence`.
2. Collect byte offsets of every literal `!` in raw body (`raw_bangs`) and preprocessed source (`rendered_bangs`).
3. If `raw_bangs.len() != rendered_bangs.len()`, omit `data-image-index` (read-only fallback).
4. Otherwise, when rendering `Event::Start(Tag::Image { .. })` at preprocessed offset `span.start`, map its ordinal in `rendered_bangs` to `raw_bangs[ordinal]`, look up the raw `ImageOccurrence` starting at that offset, confirm matching `digest` and `editable == true`, and emit `data-image-index="<index>"` on `<span class="zt-figure">`.
5. Even if `fence_html_charts` hides an intermediate image inside a `<div>`, counting every literal `!` keeps every subsequent visible image mapped to its exact raw occurrence index.

---

## 6. GUI Workflows (`src/gui/app.js`, `src/gui/app.css`)

1. **Writing desk (`openEditor`):**
   - Upgrade `＋ Figure or document` into a compact menu: **Local image…**, **Scholar Archive figure…**, **Scholar Archive document…**.
   - Wire `paste` (intercepting only when clipboard holds an image `File`; leaving plain text/Markdown paste untouched and never auto-fetching clipboard HTML URLs) and `drop` (image files only, without disturbing Map/Card dragging around `app.js:6619`).
   - Upload via `POST /api/artifact/upload`. Track an editor text generation counter so an asynchronous upload never overwrites text typed while pending; if the draft changed during upload, insert at the current caret or surface the snippet without clobbering.
   - Insert using `document.execCommand('insertText', false, snippet)` (with `setRangeText` fallback) to preserve native browser `Ctrl+Z` undo. Clamp the selection strictly above `<!-- zt:reverse-links -->` and refuse silent insertion into the `# Title` line; pad standalone insertions with blank lines.
   - **Fix `editMetadata()` (`app.js:13990–14011`):** Render the Markdown pane read-only during BibTeX-only edits so users cannot lose image changes.
2. **Reader lightbox (`showFigure`) & `wireMarkdown`:**
   - Replace implicit `wireMarkdown(root, card = state.card)` mutation context with an explicit read/write context object `{ cardId, coordId, fingerprint, canEdit, mode }` (`saved` | `preview` | `portable`), defaulting to read-only whenever the exact Card context is absent (e.g., model study views or partial snippets).
   - In `showFigure`, show **Local image** (or existing Scholar source + Explanation), plus when writable: **Edit caption**, **Replace image**, **Remove from Card**, **Copy Markdown**, and **Close**.
   - On `.zt-figure.missing` (when `lost()` triggers), keep a clickable placeholder on writable Cards offering **Replace** and **Remove** so broken figures can be repaired directly.
   - If the same Card is already open in the writing desk, route lightbox actions into the open desk (or offer **Continue in writing desk**) rather than committing behind the draft.
   - Separate `.zt-figure.block` and `.zt-figure.inline` CSS rules (`src/gui/app.css:2103–2116`) so inline images do not force block layout.
   - After commit, invalidate cached Card text/HTML for `card_id`, keep the current Coordinate selected, and refresh Reader, Map excerpts, Table, and open Model Board views.
   - Keep ordinary `/api/edit` raw `base` behavior and Connection creation dialogs unchanged.

---

## 7. CLI, Terminal Session, and MCP

### 7.1 CLI (`zt artifact ...`) — 3 Subcommands

Dispatched adjacent to `zt scholar` in `src/main.rs:112–125`:

| Command | Behavior |
|---|---|
| `zt artifact add <file\|-> [--caption <text>] [--json]` | Validates and stores a local image (file path or binary stdin `-`), refreshes `mtime` on duplicate, prints canonical `![caption](artifact:<sha>)` (or JSON metadata). |
| `zt artifact info <sha256> [--json]` | Reports verified status (`present`/`missing`/`corrupt`), media type, bytes, dimensions, provenance (`source`), and all referencing live Cards (grouped by `card_id` with occurrence counts and addresses). |
| `zt artifact prune [--apply] [--older-than 7d] [--move-to <dir>] [--json]` | Default is dry-run: scans all live Cards across both Workspaces and prints referenced, unreferenced, and corrupt counts/bytes. `--apply` returns a confirmation plan binding candidate digests, sizes, mtimes, and archive revision (matching ZT's `confirm` pattern); upon confirmation it acquires `zt.edit.lock → zt.artifacts.lock`, re-scans all live Cards, skips files newer than `--older-than` (default `7d`), never touches corrupt/unrecognized files, and unlinks (or verifies-then-moves to `--move-to`) confirmed unreferenced blobs + sidecars. |

> [!NOTE]
> **Explicit `prune` boundary:** `--older-than` measures blob `mtime` (refreshed on duplicate ingestion), not time since a Card stopped referencing the blob, and cannot observe arbitrary unsaved external `$EDITOR` buffers. That is why `prune` is dry-run by default and requires explicit owner confirmation on `--apply`.

Terminal Session (`zt`) users ingest local files with `zt artifact add` (or a thin `artifact add <file>` Session shortcut) and paste the returned Markdown inside `$EDITOR`.

### 7.2 MCP (`zt mcp`) — 1 New Tool (`store_artifact`)

Add exactly **one** new MCP tool (`store_artifact`) alongside existing `scholar_archive_artifact` (updating `scholar_archive_artifact`'s description at `src/mcp.rs:1702–1709` so it no longer claims Scholar Archive is the only source):

```json
{
  "name": "store_artifact",
  "arguments": {
    "path": "E:\\Research\\figures\\chart.png",
    "caption": "Baseline estimates"
  }
}
```
or mutually exclusive:
```json
{
  "name": "store_artifact",
  "arguments": {
    "data_base64": "<base64 image bytes>",
    "caption": "Baseline estimates"
  }
}
```

- **Why both `path` and `data_base64`?** LLM agents cannot emit a 1–3 MiB PNG as base64 in JSON-RPC arguments (hundreds of thousands of tokens); agents typically write plots/diagrams to local files and pass `path` (≤16 MiB), while `data_base64` (≤4 MiB decoded) serves tiny inline generated images. Also bound `src/mcp.rs:171` JSON-RPC line reading before allocation.
- **No dummy `target` parameter:** Like `scholar_archive_artifact`, storing an image blob touches zero Cards, Locks, or Workspaces; Workspace Access, WriteScope, and Tree Lock checks run on the subsequent `edit_card` / `create_successor` / `apply_batch` call.
- **Filesystem security boundary for `path`:**
  - Reject UNC paths (`\\server\share`), Windows device namespaces (`\\.\`, `\\?\`), alternate data streams (`file:stream`), and non-regular files before reading.
  - Read through a bounded file handle (`16 MiB + 1`), validate strictly as a supported image, never echo rejected file bytes, and return only `{ sha256, address, media_type, bytes, markdown, deduplicated }`.
  - Provide an optional owner config setting (`mcp_artifact_roots` or disable flag) for restricted deployments that wish to confine `path` (after canonicalization/junction resolution) to specific directories or disable `path` altogether.
- **No redundant MCP tools:** Agents already inspect Markdown via `get_card` and edit/replace/delete images via `edit_card` and `apply_batch`.

---

## 8. Backup (`zt dp`) and Portable Export (`zt export`)

### 8.1 `zt dp` (`src/dump.rs:628–647`)

- Acquire the shared Artifact lock from snapshot capture through artifact staging (released before archive compression).
- Copy both verified `<sha256>.<ext>` **and** existing valid `<sha256>.json` sidecars into `artifacts/` inside the dump archive so Scholar and local provenance survive backup/restore.
- **Never fail a backup by default** on missing/corrupt artifacts: skip broken files, synthesize no fake JSON, and print unmistakable warnings to stderr naming each missing/corrupt digest (or missing sidecar) and its referencing Card addresses.

### 8.2 Portable Export (`src/export.rs` & `src/gui/portable-rules.js`)

- Embed all verified local and Scholar artifacts once per digest in `cards.json` (`src/export.rs:219–221,472–515,1128–1130`).
- Skip Scholar Archive bridge calls whenever no Scholar provenance exists (local-only trees export cleanly with Scholar Archive offline).
- **Fix confirmed BMP bug (`src/gui/portable-rules.js:1202–1205`):** Add `bmp` to `figureSource()`'s media-type allowlist (`/^image\/(png|jpeg|gif|webp|bmp|svg\+xml)$/`).
- Hide all image upload/edit/remove controls in Portable mode; retain zoom, caption, Copy Markdown, exported Explanations, and missing-image placeholders.

---

# Part III. Astra Debate & Refutation Summary

This design was forged across two review rounds with Astra (`gpt-6.3-astra`, high effort, standard tier).

### High-Value Bugs Astra Uncovered & Kept
1. **Systemic `zt-check` & extractor bugs across all 7 Card types** (`prose_lines` vs `plain()`, `ops::excerpt`, `formal.rs`, `empirical.rs`, `cited.rs`, `term.rs`, `hub.rs`, `model.rs`, `math.rs`), solved cleanly by one shared `markdown_images.rs` projection.
2. **`editMetadata()` silent text-discard hazard** (`src/gui/app.js:13990–14011`).
3. **`wireMarkdown(root, card = state.card)` unsafe default mutation context** (`src/gui/app.js:11315`).
4. **`artifact::path()` vs `artifact::read()` corruption-verification gap** across write gate, `/api/artifact`, and `zt dp`.
5. **Bang-ordinal (`!`) correlation algorithm** mapping rendered `.zt-figure` spans back to exact raw authored occurrences through all 3 GUI preprocessors in ~10 lines.
6. **Locked-tree compatibility rule** keeping the lexical Link scanner unchanged while canonically encoding new captions (`&amp;`, `&#91;`, `&#93;`) and guarding legacy Links on quick actions.
7. **Prune & MCP edge-case safeguards:** blob `mtime` refresh on duplicate store, in-transaction artifact verification, shared lock during `zt dp` staging, and Windows UNC/device/ADS rejection + optional root confinement on MCP `path`.

### Six Round 1 Over-Designs Refuted & Pruned

| Round 1 Proposal | Refutation & Final Pruned Design |
|---|---|
| **`.quarantine/` + manifest journal + `restore` + auto-resurrection inside Card writes** (§17) | Moving files within `artifacts/` frees 0 bytes while coupling a hidden state machine into Card writes. Replaced by dry-run / confirmed `zt artifact prune --apply --older-than 7d [--move-to <dir>]`. |
| **4 MCP tools + fake `target: { action, at }` + base64-only input** (§15) | Base64-only is unusable for real LLM agents (hundreds of thousands of tokens); extra tools bloat every prompt; storing blobs mutates no Card. Pruned to 1 `store_artifact` tool accepting validated `path` or `data_base64` with no `target` object. |
| **`schema_version: 2` + `origins[]` array + multi-origin conflict/fallback probing** (§7) | Over-built for the actual requirement (preserving Scholar provenance). Pruned to flat backward-compatible `{ sha256, bytes, file, source }` with `Scholar > Local` precedence. |
| **Heavy `image` decoder crate + 200-frame animation decode + blanket ban on local SVG** (§8) | ZT has 14 lean deps (`Cargo.toml`) and never decodes pixels server-side; researchers need SVG diagrams. Replaced by zero-dependency bounded header validation + XML-aware static SVG validation + 3-state `ArtifactStatus`. |
| **8 CLI subcommands + custom JS undo stack + JS AST caret-relocator + `/api/edit` migration + Connection dialog rework** (§5.2, §12, §14) | Scope creep. Pruned to 3 CLI subcommands (`add`, `info`, `prune`), native `execCommand('insertText')` undo + Reverse-marker clamping, unchanged `/api/edit`, and unchanged Connection creation dialogs (keeping the real `editMetadata()` fix). |
| **Making `zt dp` hard-fail by default on missing artifacts + synthetic JSON** (§16) | A backup tool should not refuse to back up the SQLite archive over one missing image. Kept non-blocking with verified copies, existing sidecars, and clear stderr warnings. |

---

# Part IV. Implementation Order & Acceptance Gates

### Recommended Implementation Order
1. **Shared parser & checker fixes:** `tools/zt-check/src/markdown_images.rs`, `text.rs`, `core.rs`, `formal.rs`, `empirical.rs`, `cited.rs`, `term.rs`, `src/hub.rs`, `src/model.rs`, `src/math.rs`, `src/ops.rs::excerpt`, rule version bump, and regression tests for all 7 Card types.
2. **Artifact store, validation & lock:** Bounded header/container + static XML SVG validator, `ArtifactStatus` (`Present`/`Missing`/`Corrupt`), flat Scholar-dominates-Local provenance merge, `mtime` refresh on duplicate, `zt.artifacts.lock`, shared caption encoder, and in-transaction `require_present`.
3. **Occurrence edit engine & CLI:** `POST /api/card/image` transactional occurrence mutation (Rule D legacy Link guard + `base_fingerprint`), `zt artifact add | info | prune`.
4. **GUI upload, editor & lightbox:** `POST /api/artifact/upload` (`PendingWrite::Upload`, 16 MiB bound, CORP header), bang-ordinal `data-image-index` mapping, Writing Desk upload/paste/drop, `editMetadata()` read-only text fix, Reader `showFigure` quick actions, explicit `wireMarkdown` context, and block/inline/missing CSS.
5. **MCP, Dump & Portable Export:** `store_artifact` (with Windows UNC/device/ADS checks + bounded JSON-RPC reader), `zt dp` sidecars + shared Artifact lock + stderr warnings, `zt export` local-only support + `portable-rules.js` BMP fix, plus `CONTEXT.md` and `docs/wiki/` updates.

### Acceptance Gates
- **All 7 Card types & all 3 Tree kinds:** Add, edit caption, replace, and remove on `idea` (prose & image-only), `event`, `finding`, `model` (L1/L2/L3 & math units), `hub`, `term` (list/head/part), `cited` (list/work), Topic/Literature/Connection roots, Secondary Coordinates, Reply, Hub draft, and Insert.
- **Checker regressions:** Leading/inline images, captions with `$` / `[[…]]` / `(H1)` / `图 2 标准误 3` / `|`, empty `Cited`/`Formal` sections with images, and Term head/trailer placement all behave cleanly without breaking existing Locked-tree Link integrity.
- **Occurrence precision & concurrency:** Duplicate digests in one Card, reference-style `[fig]` images, chart-hidden intermediate images (`!` ordinal preservation), stale `base_fingerprint` conflict (`409`), Home Lock refusal vs host-mount Coordinate pin, and concurrent `zt dp` vs `zt artifact prune`.
- **Provenance & security:** All store orderings (`Local→Local`, `Local→Scholar`, `Scholar→Local`, `Scholar→Scholar`, malformed sidecar repair), hostile inputs (truncated headers, HTML-with-`<svg>`, SVG `<script>`/`on*=`/`foreignObject`/external `href`, >16 MiB chunked upload, UNC/ADS MCP paths), and offline portable rendering including BMP and static SVG.
