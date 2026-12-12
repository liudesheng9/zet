# Literature Trees & Subtrees GUI Issue List

Owner: Xingtong Chen

- **Audit date:** 2026-12-11
- **Environment:** `zt` daemon `0.78.0` (`http://127.0.0.1:4717/`), archive `D:\zt` (`83,308` cards, `3` topics, `88` literature trees, `2` connection/subtree trees)
- **Start point:** `bowman2007oxyrhynchus` (`bowman2007oxyrhynchus/7` and subtree `bowman2007oxyrhynchus~1`)
- **Additional trees & views inspected:** Connection tree `~3`, `rudin1976principles` (root, structure card `/12`, theorem `/1|c|g`, Study Desk), `acemoglu2007equilibrium` (root, Model Card `/2|a` + Model Board), ROOT Desk, Table, Constellation, Search Tray, Dark Mode
- **Screenshots directory:** [`literature-gui-issues/screenshots/`](literature-gui-issues/screenshots/)

## Resolution (2026-12-12, zt 0.79.0)

All 16 issues are fixed in zt 0.79.0 and were checked on a copy of the live archive. The block doc `docs/wiki/gui.md` (Views, Change history) records the behaviour. One part of one issue had no cause in zt's own code:

- **GUI-13, part 3 (`postMessage` to `'null'`).** Every `postMessage` call in `app.js` and `chart-frame.js` uses the target origin `'*'`, and no stored Card body calls `postMessage`. The chart on `acemoglu2007equilibrium/2|a` loads with no console error in zt 0.79.0. The errors in the audit most probably came from a script that the inspecting browser injected into the sandboxed frame.

Every issue below was reproduced live in Chrome via Browser MCP and evaluated against two GUI first principles:
1. **Limited attention** — spend salience only on the current focus; keep supporting controls grouped (~4 chunks) and recede lower-rank elements.
2. **Mental mapping** — keep spatial/physical metaphors consistent, avoid clipping/collision/pass-through, and make controls predictable before clicking.

---

## Summary Table (16 Issues)

| ID | Severity | Area | Title | Primary Repro |
|---|---|---|---|---|
| [GUI-01](#gui-01-focus-card-coordinate-overflow-collides-with-adjacent-map-cards) | **P0** | Map / Subtree | Focus card coordinate stamps overflow fixed `136px` height and collide with the card below | `bowman2007oxyrhynchus~1/1\|b\|1` |
| [GUI-02](#gui-02-map-stage-toolbar-squeezes-title-to-187px-and-transparently-collides-with-scrolled-cards) | **P0** | Map Toolbar | Stage title collapses to `18.7px` (`L..`) and transparent toolbar collides with scrolled cards & arcs | `bowman2007oxyrhynchus`, `rudin1976principles/1\|c\|g` |
| [GUI-03](#gui-03-map-slip-cards-lose-titles-and-addresses-to-fixed-width-pill-crowding) | **P0** | Map Nodes | Math/mounted slip cards squeeze titles to `0px`–1 char; addresses shrink to illegible `…/…` | `rudin1976principles/12`, `~3`, `bowman2007oxyrhynchus/7` |
| [GUI-04](#gui-04-unbundled-dashed-link-arcs-create-opaque-barcode-walls-cutting-through-cards) | **P0** | Map Edges | High-fanout dashed link/crossing arcs form solid moiré walls slicing across cards and toolbar | `bowman2007oxyrhynchus`, `bowman2007oxyrhynchus/7`, `rudin1976principles/12` |
| [GUI-05](#gui-05-one-click--new-subtree-silently-mutates-db-without-confirmation-while-delete-is-heavy-and-clips-text) | **P0** | Subtree Lifecycle | Clicking `+` silently creates an `(untitled)` subtree immediately; deleting requires typing 24-char key & clips text | `bowman2007oxyrhynchus` `#subtree-switcher` |
| [GUI-06](#gui-06-constellation-view-stalls-blank-then-renders-an-unreadable-spiderweb-at-archive-scale) | **P1** | Constellation | Constellation stalls blank (>2 s) with no loader, then opens zoomed into an empty gray spiderweb | `bowman2007oxyrhynchus` → Constellation |
| [GUI-07](#gui-07-floating-subtree-switcher-occludes-top-map-cards-even-with-zero-subtrees) | **P1** | Map / Subtree | Floating `#subtree-switcher` slices across root and top chapter cards (and floats even with 0 subtrees) | `bowman2007oxyrhynchus`, `bowman2007oxyrhynchus~1`, `rudin1976principles` |
| [GUI-08](#gui-08-root-desk-card-clips-title-excerpt-and-wraps-footer-on-bowman2007oxyrhynchus) | **P1** | ROOT Desk | `bowman2007oxyrhynchus` desk stack card slices title vertically, clips excerpt, and breaks footer alignment | `ROOT` → Literature Zone |
| [GUI-09](#gui-09-left-cabinet-rail-badge-collisions-missing-literature-filter-and-stale-scrollselection-sync) | **P1** | Left Cabinet Rail | `1 subtree` / `1842` collide; `AI ag...` clips; 87 literature trees (`6,103px`) lack filter; active tree isn't scrolled into view | `bowman2007oxyrhynchus`, `bowman2007oxyrhynchus~1`, `acemoglu2007equilibrium` |
| [GUI-10](#gui-10-reader-action-bar-clutter-11-buttons-and-unreachable-controls-on-long-cards) | **P1** | Reader | 11–14 flat duplicated action buttons at bottom of Reader become unreachable on long cards (`72,872px` tall) | `bowman2007oxyrhynchus~1/0`, `rudin1976principles/12` |
| [GUI-11](#gui-11-tree--menu-overflows-into-reader-pane-and-floating-trigger-covers-bottom-right-cards) | **P1** | Map / Menu | `Tree ▾` popup overflows across pane divider over Reader buttons; floating button covers lower-right map cards | `bowman2007oxyrhynchus~1/0`, `acemoglu2007equilibrium/2\|a` |
| [GUI-12](#gui-12-study-desk-overlay-leaves-an-exposed-55px-top-strip-of-underlying-views) | **P1** | Study Desk | Study Desk modal fails to cover the top ~55px, exposing underlying Workspace tabs, Map toolbar, and Model strip | `rudin1976principles/1\|c\|g` → `s` |
| [GUI-13](#gui-13-model-board-stations-are-microscopically-unreadable-model-strip-clips-and-charts-log-postmessage-errors) | **P1** | Model Board / Charts | Corkboard Model Board text is ~4px unreadable fuzz; top `MODEL` strip clips without scroll cues; charts throw `postMessage` errors | `acemoglu2007equilibrium/2\|a` |
| [GUI-14](#gui-14-table-view-clips-in-hand-card-off-screen-and-abruptly-collapses-left-rail) | **P2** | Table View | Switching to Table collapses Left Rail abruptly, crowds 10 toolbar controls, and clips `IN HAND` card at bottom edge | `bowman2007oxyrhynchus` → Table |
| [GUI-15](#gui-15-raw-latex-leaks-stale-search-tray-contradictory-card-counts-and-bloated-breadcrumbs) | **P2** | Cross-View Polish | Raw `$Z$` leaks in Map excerpts & Search; Search lacks loader; card counts contradict (`1842` vs `3858`); breadcrumbs repeat 24-char prefix 4× | `acemoglu2007equilibrium/2\|a`, `bowman2007oxyrhynchus~1/1\|b\|1`, Search |
| [GUI-16](#gui-16-whole-tree-fit-to-view-collapses-to-2px-sliver-inverted-focus-toggle-and-dark-mode-low-contrast) | **P2** | Map Zoom & Dark Mode | `Whole tree` + `Fit to view` produces a 2px-tall sliver; `Focus` toggle inverts active highlight; dark mode links/chips have low contrast | `bowman2007oxyrhynchus~1`, Dark Mode |

---

## Detailed Issue List

### GUI-01: Focus Card Coordinate Overflow Collides with Adjacent Map Cards

- **Severity:** P0 (Critical — broken physical layout & overlapping text)
- **Where observed:** `bowman2007oxyrhynchus~1/1|b|1` (`#/place/936c4a44-400d-4174-8ba8-f8fec8fba005`)
- **What is wrong:**
  1. `.node.focus` has a fixed `height: 136px` with `overflow: visible`, while its actual content measures `scrollHeight: 173px` (+37px overflow). Because this paragraph card has 4 coordinate stamps (`…/1|b|1`, `bowman2007oxyrhynchus/1|b|1|a`, `bowman2007oxyrhynchus/1|b|2|a`, `bowman2007oxyrhynchus/1|b|a`), the stamps wrap onto 4 lines and push the card title straight over the yellow `POINTER` pill and out the bottom border onto the sibling card (`…/1|b|2`).
  2. Beside each secondary coordinate stamp, the navigation action is an unbordered, tiny `↗` button (`button.open-tab`) that wraps onto its own line between pills (looking like stray `/` punctuation), while clicking the prominent blue coordinate pill itself only copies the address string instead of jumping to that coordinate.
- **Principles violated:** Mental mapping (solid cards must not pass through each other; clicking a blue coordinate badge should match user expectation), Limited attention (4 redundant long coordinate prefixes steal focus from the card's title).
- **Evidence:**

![Focus card coordinate overflow and collision in bowman2007oxyrhynchus~1](literature-gui-issues/screenshots/04_subtree1_deep_node.jpg)

- **Suggested fix:**
  - Show only the current coordinate in the map focus card header plus a compact `+3 places` chip (expanding on click/hover or in the Reader), or let `.node.focus` grow dynamically with layout recalculation.
  - Make secondary coordinate pills navigate on primary click with a dedicated small copy icon (instead of copy-on-pill + tiny unstyled `↗`).

---

### GUI-02: Map Stage Toolbar Squeezes Title to `18.7px` and Transparently Collides with Scrolled Cards

- **Severity:** P0 (Critical — illegible text & overlapping chrome)
- **Where observed:** `bowman2007oxyrhynchus/7`, `bowman2007oxyrhynchus`, `rudin1976principles/1|c|g`
- **What is wrong:**
  1. When a literature tree shows `Crossings · 1 tree`, the `All crossings` `<select>`, and `Term uses`, the single-row `.stage-bar` runs out of horizontal space and crushes `.stage-title` down to **`width: 18.69px`** (`L..`), hiding both the tree title and `"81 of 3858 cards in view"`.
  2. The entire stage toolbar floats transparently over the map canvas with no opaque backdrop bar. As cards scroll upward (or links arc across the top), card text (`…/1|c 有序集...`, `从百年纪...`) and blue arcs render directly behind `.stage-title` and toolbar buttons, creating unreadable double-exposed text.
- **Principles violated:** Mental mapping (toolbar chrome and canvas content occupy the same visual plane and pass through each other), Limited attention.
- **Evidence:**

![Initial bowman2007oxyrhynchus/7 view showing crushed stage title overlapping card text behind it](literature-gui-issues/screenshots/00_bowman_initial.jpg)

![bowman2007oxyrhynchus root with stage title reduced to single letter L..](literature-gui-issues/screenshots/08_bowman_back_to_book.jpg)

![rudin1976principles/1|c|g with stage title colliding directly over map card text](literature-gui-issues/screenshots/19_rudin_theorem_card.jpg)

- **Suggested fix:**
  - Give the stage toolbar a solid/frosted header bar (`z-index` above the map viewport) with proper padding so map cards scroll *underneath* a dedicated header instead of through floating text.
  - Move `Crossings source` selector into a popover under `Crossings` (or collapse secondary map filters into a `View ▾` menu) so `.stage-title` always keeps a readable minimum width.

---

### GUI-03: Map Slip Cards Lose Titles and Addresses to Fixed-Width Pill Crowding

- **Severity:** P0 (Critical — map nodes become completely unidentifiable)
- **Where observed:** `rudin1976principles/12`, Connection tree `~3`, `bowman2007oxyrhynchus/7`, `bowman2007oxyrhynchus~1/0`, `acemoglu2007equilibrium/2|a`
- **What is wrong:**
  1. In `rudin1976principles/12`, long type badges (`THEOREM · L2 FORMAL`, `DEFINITION · L1 CONCEPT`, `COROLLARY · L1 CONCEPT`) consume 100% of the single-line slip width, reducing the actual card title to **`0px`** — an entire column of 10+ slips shows zero title text.
  2. In Connection tree `~3`, mounted cards pack `[book prefix] + [coord] + [title] + [TERM] + [+N]` into one `236px` row, squeezing titles to a single character (`柏...`).
  3. On `bowman2007oxyrhynchus/7` and `bowman2007oxyrhynchus~1`, `.node.slip .addrs` renders at `10.5px` inside an `18–42px` box, making sibling addresses (`…/1|b|1`, `…/1|b|2`, `…/1`) visually collapse into indistinguishable `…/…` or `—`.
  4. Long literature root citation keys (`acemoglu2007equilibriu` in `18_acemoglu_model_card.jpg`) clip mid-word with no ellipsis.
- **Principles violated:** Limited attention (redundant verbose badge text outranks the card's actual claim title), Mental mapping (cannot identify a card before clicking it).
- **Evidence:**

![rudin1976principles/12 map slips with 0px title width eaten by THEOREM/DEFINITION badges](literature-gui-issues/screenshots/17_rudin_theory_card.jpg)

![Connection tree ~3 mounted cards squeezing titles down to a single character](literature-gui-issues/screenshots/15_connection_tree_3.jpg)

- **Suggested fix:**
  - Use compact 1–3 char glyphs or subtle left-edge color dots/stripes for Card type on collapsed slips (`Thm`, `Def`, `Cor`, `Term`) instead of 20-character uppercase pills, reserving >=70% of slip width for the title.
  - Display only the local suffix segment (`7a`, `7b`, `b|1`) on slips whose parent prefix is already visually connected on the left, avoiding redundant `…/` truncation.

---

### GUI-04: Unbundled Dashed Link Arcs Create Opaque "Barcode Walls" Cutting Through Cards

- **Severity:** P0 (Critical — severe visual noise obscuring map structure)
- **Where observed:** `bowman2007oxyrhynchus` (root), `bowman2007oxyrhynchus/7`, `rudin1976principles/12`, `acemoglu2007equilibrium/2|a`
- **What is wrong:**
  - Whenever the focused card has many outbound links or crossings (index roots, chapter summaries, structure cards), every single link draws an individual high-contrast dashed SVG arc simultaneously.
  - On `bowman2007oxyrhynchus` root (`08_bowman_back_to_book.jpg`), 25+ blue arcs sweep across the right side and slice directly through `奥克西林库斯的纸草与...`, even though all of those targets are already the root's direct tree children stacked immediately below it.
  - On `rudin1976principles/12` (`17_rudin_theory_card.jpg`), hundreds of arcs fuse into a solid striped blue wall that blocks the center of the map and bleeds through the toolbar.
- **Principles violated:** Limited attention (dozens of uniform, high-contrast arcs steal salience from the focused node and its neighbors), Mental mapping (edges pass straight through solid cards).
- **Evidence:**

![Solid blue wall of dashed arcs on rudin1976principles/12](literature-gui-issues/screenshots/17_rudin_theory_card.jpg)

![Blue dashed arc fan slicing through side card on bowman2007oxyrhynchus root](literature-gui-issues/screenshots/08_bowman_back_to_book.jpg)

- **Suggested fix:**
  - Suppress redundant link arcs to direct structural parent/children already connected by tree stems.
  - Bundle or cap simultaneous non-tree arcs (e.g., show faint bundled trunk at low opacity, highlight individual arcs only on node hover, or cap to top-N with a `+M links` indicator).

---

### GUI-05: One-Click `+` ("New Subtree") Silently Mutates DB Without Confirmation, While Delete Is Heavy and Clips Text

- **Severity:** P0 (Critical — accidental database mutation & asymmetric recovery friction)
- **Where observed:** `bowman2007oxyrhynchus` `#subtree-switcher` `+` button & `Tree ▾` → `Delete tree…`
- **What is wrong:**
  1. Clicking the tiny `+` button beside `~1 原文（中英对照）` immediately sends `POST /api/connection` with **no modal, no title input, and no loading spinner**. Because creation takes >500 ms, a user who thinks the click didn't register and clicks again silently creates multiple empty `(untitled)` subtrees (`~2`, `~3`) in the live SQLite archive.
  2. Deleting an accidental empty `(untitled)` subtree takes `Tree ▾` → `Delete tree…` → ~2 s silent wait → a raw CLI verification dump (`delete verification:\ndelete bowman2007oxyrhynchus~3`) whose long lines clip horizontally (`...station(s) ar`) → manually typing the full 24-character key `bowman2007oxyrhynchus~3`.
  3. After confirming deletion, `#subtree-switcher` continues showing the deleted `~2` tab until the page reloads or the next overview poll finishes.
- **Principles violated:** Mental mapping (unpredictable silent mutation on a tiny `+` button; raw CLI dump in a GUI modal; stale object persists after deletion).
- **Evidence:**

![Accidental empty untitled subtree created silently by a single click on +](literature-gui-issues/screenshots/09b_new_subtree_dialog.jpg)

![Delete tree modal showing horizontally clipped CLI verification text and 24-char typing gate](literature-gui-issues/screenshots/12b_delete_subtree_dialog.jpg)

- **Suggested fix:**
  - Open a lightweight "New subtree" dialog (title + optional purpose + Create/Cancel) before firing `POST /api/connection`, and disable the button with a spinner while pending.
  - Wrap text cleanly (`white-space: pre-wrap`) in the Delete dialog, allow simple confirmation for empty 1-station untitled subtrees, and immediately purge deleted tabs from `#subtree-switcher` state on success.

---

### GUI-06: Constellation View Stalls Blank, Then Renders an Unreadable Spiderweb at Archive Scale

- **Severity:** P1 (High — major top-level view unusable on real archives)
- **Where observed:** `bowman2007oxyrhynchus` → `Constellation` (`93–94 trees · 83,308 cards`)
- **What is wrong:**
  1. Clicking `Constellation` shows a completely blank dotted canvas for >2 seconds while `/api/sky` loads and lays out 83,308 cards, with zero loading indicator or progress feedback.
  2. Once drawn, the default viewport lands zoomed into the empty center of the ring, showing nothing but a full-screen wall of faint gray crossing lines with zero visible tree nodes, rings, or labels.
- **Principles violated:** Mental mapping (user cannot tell if Constellation is loading, broken, or empty; no landmarks or scale cues), Limited attention (83k links rendered with zero hierarchy).
- **Evidence:**

![Constellation blank screen >2s after click with no loading indicator](literature-gui-issues/screenshots/11_bowman_constellation_view.jpg)

![Constellation after load showing only an unreadable gray spiderweb with no visible trees](literature-gui-issues/screenshots/11b_constellation_after_wait.jpg)

- **Suggested fix:**
  - Show an immediate loading indicator while `/api/sky` fetches and computes geometry.
  - Fit the full ring of trees into the viewport by default, render tree labels/clusters first, and hide cross-tree link hairballs until a user hovers or selects a specific tree.

---

### GUI-07: Floating Subtree Switcher Occludes Top Map Cards (Even with Zero Subtrees)

- **Severity:** P1 (High — persistent spatial occlusion across every literature tree)
- **Where observed:** `bowman2007oxyrhynchus/7`, `bowman2007oxyrhynchus~1/1|b|1`, `rudin1976principles`, Dark Mode
- **What is wrong:**
  - `#subtree-switcher` (`position: absolute; top: 58.75px`) floats directly inside the map canvas rather than in a dedicated top bar, slicing directly over the root card of `bowman2007oxyrhynchus~1` (`04_subtree1_deep_node.jpg`) and covering upper chapter cards on `bowman2007oxyrhynchus` (`00_bowman_initial.jpg`, `21_bowman_dark_mode.jpg`).
  - Even on literature trees with zero subtrees (`rudin1976principles`, `acemoglu2007equilibrium`), the floating bar still occupies canvas space and uses an inconsistent button label (`+ New subtree` when 0 subtrees vs bare `+` when ≥1 subtree).
- **Principles violated:** Mental mapping (floating tab strip cuts through solid cards underneath), Limited attention (prominent floating pill on trees that have no subtrees).
- **Evidence:**

![Floating subtree switcher slicing the root card in bowman2007oxyrhynchus~1](literature-gui-issues/screenshots/04_subtree1_deep_node.jpg)

![Floating subtree switcher still occupying canvas on rudin1976principles with zero subtrees](literature-gui-issues/screenshots/16_rudin_math_tree.jpg)

![Floating subtree switcher and toolbar slicing top chapter cards in dark mode](literature-gui-issues/screenshots/21_bowman_dark_mode.jpg)

- **Suggested fix:**
  - Dock the subtree tabs into a clean secondary strip inside the fixed stage header (outside the map scroll/pan area) when subtrees exist; when a book has 0 subtrees, move `"New subtree"` into `Tree ▾` instead of floating a permanent tab bar.

---

### GUI-08: ROOT Desk Card Clips Title, Excerpt, and Wraps Footer on `bowman2007oxyrhynchus`

- **Severity:** P1 (High — visibly broken card on primary landing screen)
- **Where observed:** `ROOT` (`#/`) → `LITERATURE ZONE` → `bowman2007oxyrhynchus`
- **What is wrong:**
  - Because `bowman2007oxyrhynchus` has a custom icon, a long citation key (`LITERATURE · BOWMAN2007OXYRHYNCHUS` wraps to 2 lines), and an extra `1 subtree` footer pill inside a fixed-height desk card:
    1. The title's second line (`texts`) is sliced in half vertically.
    2. The Chinese excerpt (`《Oxyrhynchus: A City and its Texts》...`) is clipped at the bottom.
    3. The footer (`1842 cards`) wraps onto two lines and collides with `1 subtree` and `[TERM] ×775`, misaligning the card against its neighbors.
- **Principles violated:** Mental mapping (broken card proportions and chopped typography).
- **Evidence:**

![bowman2007oxyrhynchus card on ROOT desk with vertically sliced title and broken footer](literature-gui-issues/screenshots/13_root_desk_view.jpg)

- **Suggested fix:**
  - Keep the card header (`LITERATURE · BOWMAN2007OXYRHYNCHUS`) strictly single-line with `text-overflow: ellipsis`, use `line-clamp` with matching line-height bounds for title/excerpt, and give the footer `flex-wrap: nowrap` with compact spacing (`1,842 · 1 sub · TERM ×775`).

---

### GUI-09: Left Cabinet Rail Badge Collisions, Missing Literature Filter, and Stale Scroll/Selection Sync

- **Severity:** P1 (High — primary navigation rail hard to scan and loses current context)
- **Where observed:** Left Cabinet Rail across `bowman2007oxyrhynchus`, `bowman2007oxyrhynchus~1`, `acemoglu2007equilibrium`, `rudin1976principles`
- **What is wrong:**
  1. **Badge collision:** On `bowman2007oxyrhynchus`, `1 subtree` and `1842` stack tightly at the right edge so `1842` clips against the active blue border (`00_bowman_initial.jpg`).
  2. **Tab truncation:** The top Workspace tab truncates `"AI agent"` to `"AI ag... 83300"` while `"Human 8"` has ample empty width.
  3. **Useless 1-letter title stubs:** Almost every drawer prints 1–2 truncated letters of the title on row 1 (`borrut2016christians C`, `stuart2006scientists W`, `rudin1976principles P..`), while row 2 already repeats the title/excerpt.
  4. **No Literature filter / collapse:** `LITERATURE ZONE` spans **87 trees (`scrollHeight: 6,103px`)** with no filter box and no collapsible shelf groups (`History 16`, `Economics 69`, `Mathematics 2`), forcing a 10-screen scroll just to reach `CONNECTION TREES` (which ironically has a dedicated filter box for only 2 trees!).
  5. **Stale scroll & lost active state:** Entering `bowman2007oxyrhynchus~1` drops the active border on `bowman2007oxyrhynchus` while `bowman2007oxyrhynchus~1` sits 6,000px off-screen (`01_bowman_subtree1.jpg`). Navigating via URL/links to `acemoglu2007equilibrium` or `bowman2007oxyrhynchus/7` never calls `scrollIntoView()` on the active drawer, leaving the rail parked on unrelated trees (`18_acemoglu_model_card.jpg`, `21_bowman_dark_mode.jpg`).
- **Principles violated:** Mental mapping (lost spatial orientation when navigating trees/subtrees), Limited attention (6,103px uncollapsed list with truncated noise).
- **Evidence:**

![Left rail scrolled to bottom showing 6103px literature list without filter while connection trees has one](literature-gui-issues/screenshots/14_rail_bottom_connections.jpg)

![Entering bowman2007oxyrhynchus~1 drops highlight on parent book while active subtree is off-screen](literature-gui-issues/screenshots/01_bowman_subtree1.jpg)

- **Suggested fix:**
  - Add a unified rail filter input at the top of `LITERATURE ZONE` and make discipline shelves (`History`, `Economics`, `Mathematics`) collapsible.
  - Nest each book's subtrees (`~1`) directly under its Literature drawer (as indented child rows) instead of burying them 6,000px away under `CONNECTION TREES`.
  - Auto-scroll the active drawer into view on route change, drop the 1-letter title stub on row 1, and allocate flexible width to the `AI agent` workspace tab.

---

### GUI-10: Reader Action Bar Clutter (11+ Buttons) and Unreachable Controls on Long Cards

- **Severity:** P1 (High — core card operations hidden 72,000px below the fold)
- **Where observed:** `bowman2007oxyrhynchus~1/0` (`02_subtree1_reader_bottom.jpg`) and `rudin1976principles/12` (`17b_rudin_theory_board.jpg`)
- **What is wrong:**
  1. On a subtree card (`02_subtree1_reader_bottom.jpg`), the Reader renders **11 flat buttons** (`To the Table`, `Edit`, `Style Card`, `Tree appearance`, `Reply`, `Lens`, `Card ▾`, `Connect`, `Mount`, `Side`, `Station ▾`) plus `Lock tree...` and a detached `Add coordinate here` button. Actions are duplicated (`Tree appearance` and `Lock tree...` also live in `Tree ▾`), and labels overlap conceptually (`Card ▾` vs `Station ▾`, `Connect` vs `Mount` vs `Add coordinate here`).
  2. Because the entire action bar sits *after* the card body and `Links out` list with no sticky positioning, on long structure cards like `rudin1976principles/12` (`scrollHeight: 72,872px` — **91 viewports tall!**), `Edit`, `To the Table`, `Reply`, and `Referred by` are effectively unreachable by normal scrolling.
- **Principles violated:** Limited attention (11–14 undifferentiated controls exceed the ~4-chunk budget), Mental mapping (controls for the open card disappear off the bottom of a 91-screen scroll).
- **Evidence:**

![11+ flat and duplicated action buttons below the Reader card in bowman2007oxyrhynchus~1](literature-gui-issues/screenshots/02_subtree1_reader_bottom.jpg)

![Long structure card rudin1976principles/12 with 72,872px scroll burying all Reader actions off-screen](literature-gui-issues/screenshots/17b_rudin_theory_board.jpg)

- **Suggested fix:**
  - Pin a compact sticky action bar (~4 primary controls: `Edit`, `To the Table`, `Reply`/`Study`, and a grouped `More ▾` menu) at the top or bottom edge of the Reader pane.
  - Remove tree-level duplicates (`Tree appearance`, `Lock tree...`) from the card-level toolbar so tree actions live in one predictable place.

---

### GUI-11: `Tree ▾` Menu Overflows Into Reader Pane and Floating Trigger Covers Bottom-Right Cards

- **Severity:** P1 (High — cross-pane collision & redundant menu option)
- **Where observed:** `bowman2007oxyrhynchus~1/0` (`03_subtree1_tree_menu.jpg`), `acemoglu2007equilibrium/2|a` (`18_acemoglu_model_card.jpg`)
- **What is wrong:**
  1. Opening `Tree ▾` at the bottom-right corner of the Map pane right-extends the popup menu **across the pane divider directly on top of the Reader's action buttons** (`To the Table`, `Edit`, `Card ▾`, `Connect`, `Mount`).
  2. The menu's first item is `"Open tree"` — redundant when the user is already inside that tree.
  3. When closed, the floating `Tree ▾` button sits directly on top of map cards near the bottom-right corner (`第1章：均衡可为拟鞍点` in `18_acemoglu_model_card.jpg`).
- **Principles violated:** Mental mapping (menu crosses pane boundary onto unrelated controls; control collides with map cards).
- **Evidence:**

![Tree menu spilling across the Map/Reader boundary onto Reader action buttons](literature-gui-issues/screenshots/03_subtree1_tree_menu.jpg)

![Closed Tree button overlapping lower-right map card in acemoglu2007equilibrium/2|a](literature-gui-issues/screenshots/18_acemoglu_model_card.jpg)

- **Suggested fix:**
  - Move `Tree ▾` into the docked stage header bar (right-aligned inside the Map pane) so it never covers map cards and opens left-aligned cleanly within the Map bounds.
  - Hide `"Open tree"` when the menu targets the currently active tree.

---

### GUI-12: Study Desk Overlay Leaves an Exposed ~55px Top Strip of Underlying Views

- **Severity:** P1 (High — broken modal layering)
- **Where observed:** `rudin1976principles/1|c|g` → press `s` (`Study`)
- **What is wrong:**
  - Opening Study Desk does not cleanly anchor to `top: 0` (or below the global `zt` header); instead, it leaves an exposed ~55px slice across the top showing the Workspace tabs (`Human | AI ag...`), the Map toolbar colliding with `…/1|c`, and the Reader's `MODEL` strip cut off mid-height.
- **Principles violated:** Limited attention (cluttered background chrome peeks above a focused study mode), Mental mapping (broken z-order/inset geometry).
- **Evidence:**

![Study Desk overlay leaving a sliced strip of Workspace tabs, Map toolbar, and Model strip exposed at top](literature-gui-issues/screenshots/20_rudin_study_desk.jpg)

- **Suggested fix:**
  - Anchor the Study Desk overlay cleanly to `inset: 0` (full-viewport modal) or flush below the exact height of the global `<header>` (`top: var(--topbar-h)`), never overlapping mid-way across the stage toolbar.

---

### GUI-13: Model Board Stations Are Microscopically Unreadable, Model Strip Clips, and Charts Log `postMessage` Errors

- **Severity:** P1 (High — unusable diagram & broken iframe messaging)
- **Where observed:** `acemoglu2007equilibrium/2|a` (`18_acemoglu_model_card.jpg`, `18b_acemoglu_model_board.jpg`)
- **What is wrong:**
  1. **Unreadable corkboard diagram:** The Model Board packs 9 detailed station cards into a fixed `605×277px` frame (`18b_acemoglu_model_board.jpg`), shrinking station text to ~4px illegible fuzz with no expand/lightbox or pan/zoom controls.
  2. **Clipped `MODEL` jump strip:** At the top of the Reader (`18_acemoglu_model_card.jpg`), the horizontal jump strip clips mid-item (`● 设定：`) at the right edge with no scroll arrow, scrollbar, or edge fade indicating more items exist.
  3. **Console errors on HTML charts:** Loading the card's embedded sandboxed HTML chart emits 3 `SyntaxError: Failed to execute 'postMessage' on 'Window': Invalid target origin 'null' in a call to 'postMessage'` errors in Chrome DevTools because the sandboxed iframe runs with an opaque `'null'` origin.
- **Principles violated:** Limited attention & Mental mapping (diagram shows unreadable miniature boxes without zoom affordance; truncated strip hides off-screen tabs).
- **Evidence:**

![acemoglu2007equilibrium/2|a showing clipped MODEL strip and raw $Z$ in map excerpt](literature-gui-issues/screenshots/18_acemoglu_model_card.jpg)

![Model Board corkboard diagram with microscopically unreadable ~4px station text](literature-gui-issues/screenshots/18b_acemoglu_model_board.jpg)

- **Suggested fix:**
  - Add a click-to-expand fullscreen/pan-zoom modal for the Model Board (or show compact numbered nodes with hover cards rather than tiny miniature paragraphs).
  - Add subtle scroll fade + left/right chevrons to the horizontal `MODEL` strip.
  - Fix `chart-frame.js` / parent `postMessage` targetOrigin handling so opaque sandboxed iframes don't throw `SyntaxError` on `'null'`.

---

### GUI-14: Table View Clips `IN HAND` Card Off-Screen and Abruptly Collapses Left Rail

- **Severity:** P2 (Medium — disorienting mode transition & clipped control)
- **Where observed:** `bowman2007oxyrhynchus` → `Table` (`10_bowman_table_view.jpg`)
- **What is wrong:**
  1. Switching from `Map` to `Table` abruptly hides the entire Left Cabinet Rail (shifting the page horizontally and introducing a `≡` hamburger button), whereas `Map` and `Constellation` keep the rail open.
  2. The `IN HAND` card at the bottom (`bowman2007oxyrhynchus — Oxyrhynchus : a city and its texts`) is cut off by the bottom viewport edge right below its title, hiding its content and interaction cues.
  3. Ten separate buttons (`Spread 1▾`, `Gather`, `Line up`, `By tree`, `File as card`, `Connection tree`, `Subtree ▾`, `Ask the box`, `Term uses`, zoom controls) crowd the single Table toolbar row.
- **Principles violated:** Mental mapping (unexpected disappearance of the navigation rail; object clipped off-screen), Limited attention (10 flat toolbar controls).
- **Evidence:**

![Table view with abruptly collapsed rail, crowded 10-control toolbar, and IN HAND card clipped at bottom](literature-gui-issues/screenshots/10_bowman_table_view.jpg)

- **Suggested fix:**
  - Position the `IN HAND` slip completely inside the viewport with comfortable bottom clearance (`bottom: 16px`), group secondary Table export/creation commands (`File as card`, `Connection tree`, `Subtree ▾`) under one `Create ▾` menu, and keep rail visibility user-controlled rather than toggling implicitly on tab switch.

---

### GUI-15: Raw LaTeX Leaks, Stale Search Tray, Contradictory Card Counts, and Bloated Breadcrumbs

- **Severity:** P2 (Medium — cross-view consistency & trust issues)
- **Where observed:** `acemoglu2007equilibrium/2|a`, `bowman2007oxyrhynchus`, `bowman2007oxyrhynchus~1/1|b|1`, `rudin1976principles`, Search Tray (`/`)
- **What is wrong:**
  1. **Raw LaTeX leaks:** Unrendered `$Z$` appears verbatim in Map focus card excerpts (`18_acemoglu_model_card.jpg`) and Search Tray snippets (`25_search_tray.jpg`).
  2. **Stale Search Tray with no loader:** Typing `"Oxyrhynchus"` into Search leaves stale `VISITED LAST` entries (`rudin1976principles`, `acemoglu2007equilibrium`, `~3`) visible with no spinner even 1 second after input; also, the result row's address `bowman2007oxyrhynchus~1` collides with the `+` button and disagrees with the preview header `bowman2007oxyrhynchus~1/0`.
  3. **Contradictory card counts:**
     - `bowman2007oxyrhynchus`: Left rail says **`1842`**, while Map stage title says **`81 of 3858 cards in view`**.
     - `rudin1976principles`: Left rail says **`5253`**, while the root focus card badge says **`+1722`** (`16_rudin_math_tree.jpg`).
  4. **Breadcrumb prefix bloat & missing parent book:** Inside `bowman2007oxyrhynchus~1/1|b|1` (`04_subtree1_deep_node.jpg`), the top breadcrumb repeats the 24-character prefix four times (`ROOT › bowman2007oxyrhynchus~1/0 › bowman2007oxyrhynchus~1/1 › bowman2007oxyrhynchus~1/1|b › bowman2007oxyrhynchus~1/1|b|1`), squeezing the command bar and omitting the parent book `bowman2007oxyrhynchus`.
- **Principles violated:** Mental mapping (contradictory counts erode trust; unrendered syntax breaks the card metaphor; repetitive breadcrumbs obscure hierarchy).
- **Evidence:**

![Search tray showing stale VISITED LAST results with no loader and raw $Z$ LaTeX leak](literature-gui-issues/screenshots/25_search_tray.jpg)

![rudin1976principles showing 5253 in rail vs +1722 on root focus card](literature-gui-issues/screenshots/16_rudin_math_tree.jpg)

- **Suggested fix:**
  - Render inline KaTeX (or clean Unicode math fallback) in map excerpts and search snippets.
  - Display a subtle inline loading state in Search Tray immediately on keystroke debounce.
  - Align card-count definitions across Rail, Stage title, and Focus badge (or label distinct counts explicitly, e.g. `1,842 home · 3,858 with coordinates`).
  - Shorten breadcrumb segments after the tree root to relative suffixes (`ROOT › bowman2007oxyrhynchus › ~1/0 › /1 › /1|b › /1|b|1`).

---

### GUI-16: `Whole Tree` Fit-to-View Collapses to 2px Sliver, Inverted Focus Toggle, and Dark Mode Low Contrast

- **Severity:** P2 (Medium — usability at scale & dark theme accessibility)
- **Where observed:** `bowman2007oxyrhynchus~1/1|b|1` (`05_subtree1_unfocused_map.jpg`, `06_subtree1_whole_tree_fit.jpg`), Dark Mode (`22_subtree1_dark_mode.jpg`)
- **What is wrong:**
  1. **Illegible `Whole tree` fit-to-view:** Toggling `Focus` → `Whole tree` and clicking `Fit to view` on `bowman2007oxyrhynchus~1` (3,104 stations) shrinks the entire subtree into a 2-pixel-tall vertical strip leaving ~80% empty canvas on both sides (`06_subtree1_whole_tree_fit.jpg`), with no semantic zoom or chapter-level clustering. Even `"Whole tree"` reports `1376 of 3104 stations in view` (still truncated and hidden off the end of `.stage-title`).
  2. **Inverted toggle highlight:** In the stage toolbar, `Crossings` and `Term uses` highlight orange when **ON**, whereas `Focus` is neutral white when Focus is ON and turns orange when Focus is OFF (`Whole tree`, `05_subtree1_unfocused_map.jpg`).
  3. **Dark Mode low contrast:** In `22_subtree1_dark_mode.jpg`, document links (`中英对照 Markdown · 原书 PDF`) and `REFERRED BY` key text (`bowman2007oxyrhynchus`) have low foreground-to-background contrast against the dark card/rail surfaces.
- **Principles violated:** Mental mapping (inconsistent toggle active-state visual grammar), Limited attention (unhelpful 2px overview; dark-mode links hard to read).
- **Evidence:**

![Whole tree + Fit to view collapsing 3104 stations into an illegible 2px vertical sliver](literature-gui-issues/screenshots/06_subtree1_whole_tree_fit.jpg)

![Inverted orange active state on Whole tree toggle in stage toolbar](literature-gui-issues/screenshots/05_subtree1_unfocused_map.jpg)

![Dark mode on bowman2007oxyrhynchus~1 showing low-contrast document links and REFERRED BY address](literature-gui-issues/screenshots/22_subtree1_dark_mode.jpg)

- **Suggested fix:**
  - Make `Focus` use the same active-orange styling when Focus is ON (or replace with a clear segmented `Focus | Whole` switch).
  - Add semantic zoom / chapter-level folding when zoomed out below readable text scale in `Whole tree` mode.
  - Raise dark-mode contrast for `.zt-doc` links and `.ref-addr` chips to meet WCAG AA (≥4.5:1).
