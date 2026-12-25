# ZT Service GUI High-Lag Investigation (2026-12-25)

Owner: Xingtong Chen

## Environment & Test Setup

- **Date / Time**: 2026-12-25 ~00:15–00:22 CST
- **Service**: `zt` daemon v0.82.0 (PID `59312`), listening on `http://127.0.0.1:4717/`
- **Archive**: `D:\zt\zt.sqlite3` (**1.70 GB**, `1,704,828,928` bytes; WAL `28.4 MB`), **167,898 cards** (8 Human, 167,890 AI agent; 3 topics, 146 literature trees, 0 active locks), revision moving from `375162` → `376303+` due to concurrent background `zt-digest` / `zt mcp --scope literature` writes.
- **Browser**: Live Chrome tab (`http://127.0.0.1:4717/#/place/c042cfca-382e-41f3-abc5-687bfc91180c`), instrumented via Browser MCP (`performance.getEntriesByType('resource')`, `PerformanceObserver` for `longtask`, and a non-invasive `window.fetch` timing hook).
- **Daemon Resource Usage Observed**:
  - At start of investigation: **741.9 s CPU**, **3,036 MB Working Set**
  - ~6 minutes later (end of browsing pass): **1,004.8 s CPU** (**+262.9 CPU seconds burned**), **3,170.9 MB Private Memory** (`2,736.8 MB` Working Set), 14 threads.

---

## Executive Summary

The severe GUI lag (multi-second to **3-minute** freezes and HTTP 400 failures) is **overwhelmingly backend-driven**, amplified by frontend refresh amplification and large unchunked payloads:

1. **Primary Cause — Full-Snapshot Rebuild Livelock & 4-Thread Pool Starvation under Concurrent Writes (11s–185s hangs)**:
   - Rebuilding the 167,898-card `ops::Snapshot` takes **~11–14 seconds of CPU** and duplicates full card structures in RAM (~3.1 GB peak).
   - Several hot read endpoints (`POST /api/connection` `list_connection_trees`, `GET /api/tree`, `GET /api/card?places=1`, `GET /api/places`, `GET /api/resolve?at=place:…`, `GET /api/sky`) force **`fresh = true` Snapshot waits** and/or **3-attempt exact-revision retry loops**.
   - Whenever background digest workers commit faster than the ~11–14 s rebuild time, waiting threads wake up to find `PRAGMA data_version` moved again and trigger **back-to-back full rebuilds** — locking up all **4 `zt-gui` worker threads** (`REQUEST_THREADS = 4`) for **1–3 minutes**, starving even lightweight routes (`/api/search`, `/api/broken`, `/api/card`, `/api/styles`) and finally failing with HTTP 400 (`"the archive kept changing..."`).
2. **Secondary Cause — Frontend `refresh()` Storm & Coherence Retry Amplification**:
   - The 4-second `watchForChanges` poll triggers `refresh()` on every `content_revision` bump, firing **5 concurrent requests at once** (`POST /api/connection`, `/api/spreads`, `/api/styles?bindings=1` [550 KB], `/api/card?places=1`, `/api/tree`), and retrying the whole wave up to 3 times if `listing.archive_revision !== overview.revision`.
   - `needsAppearanceBindings` re-fetches **550 KB** of `/api/styles?bindings=1` on every `content_revision` bump even when `appearance_writes` did not change.
3. **Tertiary Cause — Baseline Heavy Payloads & Uncached/Full-Scan Endpoints (Even When Idle)**:
   - Even with zero background writes:
     - `GET /api/sky` (Constellation): **26.16 MB** JSON, **1,780 ms**, **+55 MB JS heap**, **445 ms** JS LongTask.
     - `GET /api/tree?id=atkinson2015lectures` (7,368 cards): **10.86 MB** JSON, **2,131 ms**, **354 ms** JS LongTask.
     - `GET /api/tree?id=scheiner2022baghdad~1&view=stations` (4,910 stations): **3.23 MB** JSON, **1,401 ms**.
     - `GET /api/locks` (with **0 active locks**): **3.02 MB** JSON (historical ended-lock events/members/pins), **559 ms**, **328 ms** JS LongTask.
     - `GET /api/search?q=growth` (idle): **1,859 ms** (`plain`), **2,215 ms** (`entry`) — full 167,898-card case-folding scan rebuilt on every Snapshot refresh.

> **Measurement Note (False-Positive Eliminated)**: When Chrome was occluded behind another window, `requestAnimationFrame` was throttled by Chrome to 1 Hz (1000 ms/frame), inflating synthetic click presentation duration (`event.duration`) to 1.5–3.5 s despite JS click handlers taking only 3–18 ms. All lag measurements below therefore rely on actual network timings (`fetch` TTFB/total), JS `longtask` entries, payload sizes, DOM/heap counters, and daemon CPU/memory rather than occluded-window rAF paint timestamps.

---

## Recorded Measurements

### 1. Pre-existing Session History (Before Clicking — From Browser `ResourceTiming`)

Already captured in the user's open tab (`#/place/c042cfca-382e-41f3-abc5-687bfc91180c`) before any synthetic interaction:

| Time (`t`, s) | Endpoint | Total (ms) | TTFB (ms) | Transfer Size | Notes |
|---:|---|---:|---:|---:|---|
| 1 | `/api/connection` | 1,129 | 1,127 | 16.6 KB | Initial load |
| 192 | `/api/overview` | **11,513** | 11,511 | 109.5 KB | Full Snapshot rebuild |
| 203 | `/api/card?at=~4%239&places=1` | 3,583 | 0 | 0 B | Aborted / failed |
| 204 | `/api/connection` | **18,783** | 18,782 | 16.6 KB | Blocked on `read_cached(true)` |
| 207 | `/api/card?at=~4%238&places=1` | **33,523** | 33,504 | **386 B** | 3× retry → HTTP 400 error |
| 233 | `/api/connection` | **14,330** | 14,329 | 16.6 KB | Blocked on `read_cached(true)` |
| 452 | `/api/overview` | **11,109** | 11,108 | 110.4 KB | Full Snapshot rebuild |
| 763 | `/api/overview` | **8,037** | 8,031 | 110.4 KB | Full Snapshot rebuild |

### 2. Live Click-Through Measurements (Under Background Writes)

| User Action / Trigger | Endpoint | Status | TTFB (ms) | Total (ms) | Payload | JS LongTask |
|---|---|---:|---:|---:|---:|---:|
| Background 4 s poll | `GET /api/overview` | 200 | **11,608** | **11,609** | 110.2 KB | — |
| Auto `refresh()` wave #1 | `POST /api/connection` | 200 | **10,671** | **10,672** | 16.3 KB | — |
| Click `acemoglu2011skills` (966 cards) | `GET /api/tree?id=acemoglu2011skills` | 200 | **6,505** | **6,520** | 1.37 MB | — |
| Click `acemoglu2011skills` (966 cards) | `GET /api/card?at=acemoglu2011skills&places=1` | 200 | **7,650** | **7,651** | 26.5 KB | — |
| Background 4 s poll (next wave) | `GET /api/overview` | 200 | **13,664** | **13,666** | 110.2 KB | — |
| Auto `refresh()` wave #2 | `POST /api/connection` | 200 | **22,217** | **22,219** | 16.3 KB | — |
| Auto `refresh()` wave #2 | `GET /api/styles?bindings=1` | 200 | **12,264** | **12,272** | 550.4 KB | — |
| Auto `refresh()` wave #2 | `GET /api/tree?id=acemoglu2011skills` | 200 | **116,885** | **116,908** | 1.37 MB | — |
| Auto `refresh()` wave #2 | `GET /api/card?at=acemoglu2011skills&places=1` | **400** | **185,141** | **185,141** | **86 B** | — |
| Open Search tray (preview) | `GET /api/card?at=atkinson2015lectures` | 200 | **19,575** | **19,577** | 196.4 KB | — |
| Open Search tray (places) | `GET /api/places?ats=atkinson2015lectures` | **400** | **79,394** | **79,395** | **81 B** | — |
| Type `"growth"` in Search (`entry`) | `GET /api/search?q=growth&ws=all&type=all&mode=entry` | 200 | **71,909** | **71,910** | 61.7 KB | — |
| Search preview re-read | `GET /api/card?at=atkinson2015lectures` | 200 | **46,267** | **46,269** | 196.4 KB | — |
| Click `1 broken` pill | `GET /api/broken` | 200 | **27,790** | **27,796** | 358 B | — |
| Subsequent background poll | `GET /api/overview` | 200 | **22,881** | **22,882** | 110.2 KB | — |

### 3. Baseline Heavy Views (Idle / Not Blocked on Snapshot Rebuild)

| User Action | Endpoint | TTFB (ms) | Total (ms) | Payload | JS LongTask | DOM / Heap |
|---|---|---:|---:|---:|---:|---|
| Click `atkinson2015lectures` (7,368 cards) | `GET /api/tree?id=atkinson2015lectures` | 1,702 | **2,131** | **10.86 MB** | **354 ms** | 3,073 DOM / 57 MB |
| Click `atkinson2015lectures` root card | `GET /api/card?at=atkinson2015lectures&places=1` | 25 | 26 | 197.1 KB | — | — |
| Switch to `Constellation` (167.9k cards) | `GET /api/sky` | 1,171 | **1,780** | **26.16 MB** | **445 ms** | +55 MB heap (→114 MB) |
| Click `scheiner2022baghdad~1` (4,910 stations) | `GET /api/tree?id=scheiner2022baghdad~1&view=stations` | 1,366 | **1,401** | **3.23 MB** | — | 4,781 DOM / 75 MB |
| Click `Locks` (0 active locks!) | `GET /api/locks` | 147 | **559** | **3.02 MB** | **328 ms** | — |
| Click `ROOT` (Desk view) | *(client render)* | — | — | — | **142 ms + 118 ms** | 4,613 DOM |
| Idle Search (`plain`, `"growth"`) | `GET /api/search?q=growth&ws=all&type=all&mode=plain` | — | **1,859** | 41.8 KB | — | — |
| Idle Search (`entry`, `"growth"`) | `GET /api/search?q=growth&ws=all&type=all&mode=entry` | — | **2,215** | 61.7 KB | — | — |

---

## Root Cause Analysis (With Code Locations)

### RC-1: `Snapshots::read_cached_cancellable` Full-Rebuild Livelock & Ephemeral Discard
- **Location**: `src/gui.rs:1254-1416` (`Snapshots::read_cached_cancellable`) and `src/ops.rs:2280-2680` (`Snapshot::load_cancellable` / `from_cards_aliased_cancellable`).
- **Mechanism**:
  1. Every external commit that changes `content_revision` invalidates the entire 167,898-card `Snapshot` and forces `Snapshot::load_cancellable` to reload every row from `zt.sqlite3` (1.70 GB), re-parse all 167,898 Markdown texts, rebuild all link/inbound/reverse/term graphs, and duplicate all 167,898 `Card` structs (`cards: Vec<Card>` + `by_address: BTreeMap<String, Card>` + `parsed: BTreeMap<String, ParsedCard>`).
  2. One rebuild takes **~11–14 seconds** and keeps two `Snapshot`s resident simultaneously (`prev` + newly built `snapshot`), driving daemon memory to **3.17 GB**.
  3. When a background writer commits *during* that 11–14 s build, the probe check (`observed != version`) marks `coherent_version = false` (after up to 8 retries) and **throws away the finished 11 s Snapshot without installing it into `installed.current`** (`src/gui.rs:1384-1402`). The very next request must start another 11–14 s full rebuild from scratch.
  4. Worse, any caller passing `fresh = true` loops in `'read: loop` (`src/gui.rs:1268-1290`), waking from `self.built.wait(state)` only to find `cached.version != version` again and re-entering another full rebuild — creating an **unbounded livelock** whenever background writes occur faster than ~1 every 12 seconds.

### RC-2: Hot Read Endpoints Demand `fresh = true` and Exact-Revision Retry Loops
- **Locations**:
  - `src/gui.rs:3802-3840` (`App::list_connection_trees`, behind `POST /api/connection`): **After already computing `value` from SQLite (~10 ms)**, it calls `self.snapshots.read_cached(true, ...)` solely to decide whether to insert `value` into `conn_list_cache`! Under background writes, this blocks a 10 ms query for **10.7–22.2 seconds**.
  - `src/gui.rs:2144-2194` (`App::tree_query_raw`, behind `GET /api/tree`): Starts with `read_cached(true, ...)` and loops up to 3× if `observed.revision != stamp.revision`. Observed **116.9 s**.
  - `src/gui.rs:3023-3047` (`App::card` with `places=1`, used by **every card click**): Loops up to 3× calling `self.snapshots.fresh()?` whenever `link_index::revision(&read)? != snapshot.revision()`. Observed **33.5 s** (pre-existing session) and **185.1 s** (live pass), both ending in HTTP 400 `"the archive kept changing while the Card's places were read; read it again"`.
  - `src/gui.rs:2493-2522` (`App::places`, behind `GET /api/places`): Same 3× `fresh()` retry loop. Observed **79.4 s → HTTP 400**.
  - `src/gui.rs:2566-2608` (`App::resolve` for `place:`): Same 3× `fresh()` retry loop.
  - `src/gui.rs:2652-2703` (`App::sky_raw`): Same 3× `read_cached(true)` retry loop.

### RC-3: 4-Thread Worker Pool Starvation (`REQUEST_THREADS = 4`)
- **Location**: `src/gui.rs:193` (`const REQUEST_THREADS: usize = 4`).
- **Mechanism**: Because `POST /api/connection` (`list_connection_trees`), `GET /api/tree`, `GET /api/card?places=1`, and `GET /api/places` all block inside `fresh = true` rebuild waits, a single `refresh()` wave occupies **all 4 `zt-gui` threads simultaneously**. While all 4 threads are trapped in 11–185 s waits, unrelated lightweight endpoints that only need `snapshots.get()` (`fresh = false`) — such as `/api/styles?bindings=1` (12.3 s), `/api/card` without `places=1` (19.6 s / 46.3 s), `/api/broken` (27.8 s), and `/api/search` (71.9 s) — cannot even be accepted from the `tiny_http` socket queue.

### RC-4: Frontend `refresh()` Storm, Coherence Retries, and Redundant 550 KB Style Downloads
- **Locations**:
  - `src/gui/app.js:4092-4240` (`refresh()`), `src/gui/app.js:14425-14460` (`watchForChanges()`), `src/gui/app.js:14395-14402` (`needsAppearanceBindings()`).
- **Mechanism**:
  1. `watchForChanges()` polls `/api/overview` every **4 seconds**. Any background write bumps `content_revision`, immediately triggering `refresh()`, which dispatches up to **5 concurrent API calls** (`POST /api/connection`, `GET /api/spreads`, `GET /api/styles?bindings=1`, `GET /api/card?places=1`, `GET /api/tree`).
  2. `requireCoherent(... && sameRevision(listing, overview.revision))` (`src/gui/app.js:4151`) throws `archive_moved` whenever a background commit landed between `/api/overview` and `POST /api/connection`, causing `refresh()` to **re-fire the entire 5-request wave up to 3 times** (`attempt < 2`).
  3. `needsAppearanceBindings` checks `appearance.bindingsContentRevision !== overview.content_revision`, forcing a full **550 KB** `GET /api/styles?bindings=1` download on *every* card write even when `overview.appearance_writes` did not change.
  4. `refresh()` does not abort in-flight superseded fetches via `AbortController`, so old requests stay queued in Chrome's 6-connection-per-origin pool and on the server's 4 worker threads.

### RC-5: High Baseline Latency & Memory Overhead on Large Archives (167.9k Cards)
- **Locations**:
  - `src/ops.rs:2135-2188`, `2536` (`SnapshotCore` memory duplication): Stores `cards: Vec<Card>`, `by_address: BTreeMap<String, Card>` (full clone of all 167.9k cards), `parsed: BTreeMap<String, ParsedCard>`, plus string-cloned `BTreeMap<String, BTreeSet<String>>` inbound graphs (~1.5 GB per Snapshot, **~3.1 GB** during rebuild overlap).
  - `src/ops.rs:2168` (`folded: OnceLock<Vec<Folded>>`) & `src/gui.rs:3129-3165` (`/api/search`): Re-lowercasing and linearly scanning all 167,898 cards takes **1.86–2.22 s** even when completely idle, and is wiped on every Snapshot rebuild.
  - `src/gui.rs:2139-2472` (`/api/tree`): Serializes full trees unpaged — **10.86 MB** for `atkinson2015lectures` (2.13 s + 354 ms JS LongTask) and **3.23 MB** for `scheiner2022baghdad~1` (1.40 s).
  - `src/gui.rs:2652-2790` (`/api/sky`): Sends all 167,898 nodes in one **26.16 MB** JSON payload (1.78 s, +55 MB JS heap, 445 ms JS LongTask).
  - `src/gui.rs:3651-3667` (`/api/locks`): Exports full historical ended-lock member/pin payloads — **3.02 MB** (559 ms + 328 ms JS LongTask) even when `active_locks == 0`.

---

## Prioritized Remediation Recommendations

1. **Eliminate unnecessary `fresh = true` waits and exact-revision retry livelocks (Highest impact — fixes 11s–185s freezes)**:
   - In `list_connection_trees` (`src/gui.rs:3826`), **never** call `snapshots.read_cached(true, ...)` after the SQLite query. Check the currently installed Snapshot non-blockingly (`try_lock` / `peek`) and only cache if it already matches; otherwise return `Ok(value)` immediately.
   - In `card?places=1`, `places`, `resolve?at=place:`, and `tree_query_raw`: read places/coordinates against the *cached* Snapshot (`fresh = false`) or allow reading from a slightly older Snapshot revision when only unrelated trees changed (e.g., compare per-tree revision or read places directly by `card_id` without requiring global archive revision equality!).
   - In `Snapshots::read_cached_cancellable`: even when `coherent_version == false`, install the newly built Snapshot with its actual captured `stamp` (or bounded single-flight coalesce with a minimum rebuild cooldown / debounce when background writers are active) instead of discarding 11 s of work.
2. **Decouple GUI thread pool & prevent starvation**:
   - Increase `REQUEST_THREADS` (or separate fast/cached read threads from Snapshot-building / SQLite-heavy threads) so a Snapshot rebuild can never consume all 4 request handlers and block `/api/ping`, `/api/card`, `/api/styles`, `/api/broken`, and `/api/search`.
3. **Calm frontend `watchForChanges` / `refresh()` storms**:
   - Pause or back off `refresh()` auto-reloads while background writers are actively advancing `revision` (or show a subtle "archive updating" indicator instead of hammering the server every 4 s with 5-request waves).
   - Remove `appearance.bindingsContentRevision !== overview.content_revision` from `needsAppearanceBindings` (re-fetch bindings only when `appearance_writes` or `reset_gen` changes, saving 550 KB per refresh).
   - Relax `requireCoherent` for `list_connection_trees` vs `overview` revision so unrelated literature writes don't trigger 3× full refresh retries.
   - Use `AbortController` on superseded navigation/search/refresh fetches.
4. **Reduce Snapshot rebuild cost & memory footprint (11–14 s → sub-second; 3.1 GB → <1 GB)**:
   - Remove the duplicate `by_address: BTreeMap<String, Card>` clone in `SnapshotCore` (use `address_index: HashMap<String, usize>` into `cards`).
   - Consider incremental Snapshot patching (applying only changed/deleted rows since the previous revision using SQLite revision/changelog) or SQLite-backed FTS5 for `/api/search` instead of rebuilding all 167,898 cards and `folded` strings on every single write.
5. **Trim heavy idle payloads**:
   - `/api/locks`: omit or lazy-load ended-lock `members`/`pins` arrays on initial panel open (cuts 3.02 MB → a few KB when 0 active locks).
   - `/api/tree` & `/api/sky`: consider HTTP gzip compression (`Accept-Encoding: gzip`) on large JSON responses (> 64 KB) and/or progressive loading for >2,000-card trees.
