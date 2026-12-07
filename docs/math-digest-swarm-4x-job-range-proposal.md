# Proposal: 4× Job-Range Expansion & Rebuilt Job Map for `/zt-math-digest-swarm`

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | Proposal — audited with **Astra** (`gpt-6.2-astra`, `high`, standard tier; session `01a23deb-33fd-73c3-84e5-2ca8c91ce018`), overdesign and over-defending rules adjudicated (`R1`–`R9`); awaiting owner approval (no production code, paused staging, or `D:\zt` modified) |
| **Date** | 2026-12-03 |
| **Empirical Baseline** | Paused `rudin1976principles` swarm archive ([`backups/swarm-records/rudin1976principles-2e94d215/`](backups/swarm-records/rudin1976principles-2e94d215/README.md)) and staging [`D:\zt-digest\rudin1976principles`](file:///D:/zt-digest/rudin1976principles) (`1,652` spawned subagents, `~3.49 GiB` moved off `C:`, `2,213` board posts through Step 3c Batch 5 / `344` of `418` math units) |
| **Code Baseline** | `E:\zet` working tree + `C:\Users\chenx\.gemini\config\skills\{_shared\zt_digest_swarm_core.py, zt-math-digest-swarm\}` |
| **Chinese Edition** | [`docs/math-digest-swarm-4x-job-range-proposal.zh.md`](math-digest-swarm-4x-job-range-proposal.zh.md) (shared decision IDs `X1`–`X6`, refutation IDs `R1`–`R9`, sections `§0`–`§6`) |
| **Related Docs** | [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md), [`docs/math-digest-swarm-proposal.md`](math-digest-swarm-proposal.md), [`docs/math-digest-swarm-large-book-proposal.md`](math-digest-swarm-large-book-proposal.md), [`docs/digest-cost-experience.md`](digest-cost-experience.md), [`docs/digest-group-boundary-proposal.md`](digest-group-boundary-proposal.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) |

---

## 0. Executive Summary

**Problem:** On Walter Rudin's *Principles of Mathematical Analysis* (`rudin1976principles`, `499,596` prepared characters, `11` printed chapters, `108` prepared groups, `418` math units), the current `/zt-math-digest-swarm` job map spawned **`1,652` subagent workers** (`~3.49 GiB` of session DBs/logs on `C:`, `2,213` board posts) **before Step 3c even finished** (`264` units complete, `80` in Batch 5 mid-r2 review, `74` open for Batch 6, plus all of Steps `3e`–`6.5` still ahead — projecting **`~2,200–2,300` workers** for one textbook). **90.7%** (`1,499 / 1,652`) of those workers came from Step `3c` launching one dedicated subagent per unit per round (`mb` `344`, `mw` `344`, `md` `186`, `mr` `186`, `ms`/`ms1` `156`, `mr2` `146`, `ms2..mr5` `70`, `mc` `41`, plus `23` `ma` and `4` `mx`), while Step `2a` (`#digest`) launched `108` workers on tiny H1-split groups (median `3,532` chars; `47/108` ≤ `3,000` chars).

**Core Recommendation (Option X — Coordinator Dispatch Bundling over Unchanged Native Job Atoms):**
1. **Expand the small-worker job range by `4×` at the swarm dispatch layer (`zt_digest_swarm_core.py` / `zt_math_swarm.py`), keeping every native Rust packet, `ledger.sqlite3` claim/token/receipt, `ALLOW` fence, and `SELF-CHECK` unchanged.**
2. **Respect `digest-cost-experience.md` ("One message thinks about what it holds, and no more"):** Never merge 4× material into a single prompt. Deliver up to **`4` compatible native packets (`4 × P`)** to one worker across separate user turns (synchronized by **wave-level follow-up broadcasts**, not 1-by-1 coordinator ping-pong), with each turn receiving only its current packet's file paths, write `ALLOW` file, output path, and `CHECK`/`SELF-CHECK`.
3. **Align bundles with mathematical book structure (`Chapter/Appendix → Level → Round`) without forcing chapter boundaries onto cross-chapter stages:**
   - **Step `3c` (`mb`, `mw`, `md`, `ms`, `mc`, `me`)**: Up to **`4` units/worker** grouped by `(outer_ready_batch, chapter, role, level, round)` — keeping `concept` definitions/axioms separate from `formal` proved theorems, and relaxing `chapter` on sparse repair/close/explain tails (`≤8` remaining jobs) so late rounds do not collapse into singletons. Keep `#models-architect` (`ma`) at `≤16` units (already 16×, median `531 s` / `304 KiB` transcript).
   - **Step `3c-5/6` (`#models-reviewer`)**: Fresh-context reviewer handles up to **`4` units AND `≤12` total `推导` targets** per bundle (since Rudin formal units average only `2.39` `推导` parts).
   - **Steps `0d-1` (`mi`), `1a-1` (`te`), `2a` (`di`)**: Up to **`4 × ~30k` slices** (`mi`, `te`, chapter-aligned as a soft preference) and up to **`4 × 1` same-chapter/appendix groups** (`di`, keeping Rudin's frozen `108`-group layout intact while qualifying `-GroupBy chapter` separately on a fresh copy).
   - **Steps `3e`, `3f`, `3g`, `4b-1a`, `4b-2` (math), `5-pre`, `5c`, `5d-1`, `6b`**: Bundle up to **`4` unchanged native packets** per worker (`4 × 4` Boundary/Proof, `4 × 2` math Terms, `4 × (≤3 groups/≤30 gaps)` Links, `4 × 4` Theory, `4 × 80` Figures, `4 × 12` Bridge, `4 × 8` Finalize fix). Keep already-4-turn/bounded stages (`4a` `≤40` Cards in `12`-Card turns, `4b-1b` `4×12` Cited, `4b-2` `4×12` concept Terms) and 1-book stages (`0d-3`, `1a-2`, `1b`, `5a`, `5b`) unchanged.
4. **Measured Replay & Honest Trade-offs:** Replaying all `1,652` observed Rudin worker assignments under Option X drops Step `3c` from **`1,499` → `~440–454`** workers (`~70%` reduction) and total observed workers from **`1,652` → `~487–501`** (`~3.3×` overall including uncompressible `ma`/1-book steps; full-run scenario **`~665–825`** vs. `2,200–2,300`). Crucially, **4× fewer workers ≠ 4× lower token spend**: archived transcript telemetry (`27.1k`–`27.3k` first input, `33.3k`–`59.9k` retained history growth per job) shows multi-turn history re-reads `(1+2+3)kD` can **increase** cached input tokens unless paired with `context.md` pruning — so `mr` and `mw` quartet vs. singleton A/B pilots are mandatory before declaring cost parity.

### Decision Summary (`X1`–`X6`)

| ID | Decision | Scope | Recommendation |
|---|---|---|---|
| **`X1`** | **Option X: Dispatch Bundling Over Unchanged Native Atoms** | `zt_digest_swarm_core.py`, `zt_math_swarm.py`, `worker-briefs.md` | Bundle up to `4` compatible native job records into one worker (`4 × P`, 1 packet per turn), preserving `ledger.sqlite3`, flat `progress --jobs`, `check-bom`, and per-unit `ALLOW`/`SELF-CHECK`. Do **not** build a composite 4-unit ledger unit or rewrite `compiler.rs` (`Option Y` deferred). |
| **`X2`** | **Math-Structure Bundling Keys & Tail Relaxation** | `3c-1..8`, `2a`, `0d-1`, `1a-1` | Group `3c` by `(outer_batch, chapter, role, level, round)` (`brief` uses indexed level; `fill`/`derive` use accepted `plan.level`); enforce `≤4 units & ≤12 targets` on `#models-reviewer`; relax `chapter` on sparse repair/close/explain tails (`≤8` jobs) so late rounds stay packed. |
| **`X3`** | **Wave-Broadcast Multi-Turn Delivery (No Ping-Pong)** | Coordinator wave loop (`SKILL.md`) | Broadcast Turn `t` (`t = 2..4`) across all waiting workers in the wave at once (`≤3` follow-up wave barriers per wave), avoiding `~1,500` individual 1-by-1 coordinator wakeups while keeping 1 packet per user message. |
| **`X4`** | **Preserve Frozen Rudin Layout; Test `-GroupBy chapter` Separately** | `0c`, `2a`, `terms.rs:141` | On the paused Rudin run, pack `≤4` existing same-chapter/appendix groups per `#digest` worker (`108 → 32`). Test `prepare -GroupBy chapter` (`108 → 28`) and fixing `terms.rs:141` lexicographical sort (`s100` before `s11`) separately on a fresh copied box. |
| **`X5`** | **Protect Attention-Capped & Already-Batched Stages** | `3c-2`, `4a`, `4b-1b`, `4b-2`, `3e`, `3f`, `5d-1` | Keep `#models-architect` (`≤16`), `4a` (`≤40` in `12`-Card turns), `4b-1b` (`4×12`), `4b-2` concept (`4×12`), native `-UnitsPerJob 4`, `-MathPerJob 2`, and Bridge `12` sources/packet unchanged; expand `3e`/`3f`/`4b-2` math/`5-pre`/`5c`/`5d-1`/`6b` via `4 × P` dispatch bundling only. |
| **`X6`** | **Mandatory Copied-Box `mr` & `mw` Paired Pilots + Reconcile `2`-vs-`5` Review Round Doc** | `D:\zt-test\...`, `job-map.md`, `SKILL.md` | Before switching production defaults, run matched quartet vs. singleton A/B trials on `mr` (also testing 1-turn `≤12` targets vs. wave-broadcast 4-turn) and `mw`, measuring position 1–4 fault recall, real token spend, and wall time. Fix the existing doc contradiction (`"at most two review rounds"` vs. observed `5` rounds). |

---

## 1. Empirical Audit of `rudin1976principles` & Math Book Structure

### 1.1 Exact State of the Paused Rudin Swarm (`rudin1976principles-2e94d215`)

Auditing [`members.json`](file:///E:/zet/backups/swarm-records/rudin1976principles-2e94d215/members.json), [`swarm/board.jsonl`](file:///E:/zet/backups/swarm-records/rudin1976principles-2e94d215/swarm/board.jsonl) (`2,213` posts), `brain/*/transcript.jsonl`, and [`D:\zt-digest\rudin1976principles`](file:///D:/zt-digest/rudin1976principles) establishes the exact workload:

- **Source & allocation:** `499,596` prepared characters across `11` printed chapters, `108` prepared groups (`min=1,037`, `median=3,532`, `p90=9,654`, `max=18,609`; `47/108` ≤ `3,000` chars, `77/108` ≤ `6,000` chars), `418` allocated math units (`223` `theorem`, `157` `definition`, `26` `corollary`, `12` `proposition`; indexed `230` `formal` + `188` `concept`), and `418` merged Terms (`terms/out/terms.json`). (`cited/plan.json` has `0` rows.)
- **Pause boundary:** `264` units finished in Batches 1–4; `80` units in Batch 5 completed `brief`, `architect`, `fill`, `derive`, `review` r1, and `split` r1, and paused mid-wave in `review --changed` r2 (`26/36` done); `74` units remain open for Batch 6. Total units planned = **`344`**.

| Stage / Role | Prefix | Spawned Workers | Med. Responses / Tool Calls | Med. Duration | Med. DB Size / Sum MB | Med. Transcript | Observed Problem |
|---|---|---:|---:|---:|---:|---:|---|
| **0d-1** Math Index | `mi`, `mir` | `20 + 1` | `2` read, `3` cmd, `4` write | `143 s` | `1,664 KB` / `34.3 MB` | `43.7 KB` | Only `~25k` chars/worker |
| **0d-3** Notation | `mn` | `1` | `2` read, `3` cmd, `3` write | `126 s` | `1,440 KB` / `1.4 MB` | `32.0 KB` | 1 book (already minimal) |
| **1a-1** Terms Explore | `te` | `21` | `3` read, `4` cmd, `2` write | `85 s` | `1,376 KB` / `28.2 MB` | `64.3 KB` | Only `~24k` chars/worker; `terms.rs` sorts `s100` before `s11` |
| **1a-2 / 1b** Cited / Merge | `cl`, `tm` | `1 + 1` | `1–10` read, `1–15` cmd | `42 s / 262 s` | `3.4 MB` | `22.3 / 121.8 KB` | 1/book (already minimal) |
| **2a** Digest Notes | `di` | **`108`** | `4` read, `2` cmd, `2` write | `96 s` | `1,472 KB` / `158.2 MB` | `55.6 KB` | `108` tiny groups (med `3,532` chars) due to MinerU H1 headings |
| **3c-1** Model Brief | `mb` | **`344`** | `11` resp / `18` tool calls | `93 s` | `1,408 KB` / `488.5 MB` | `59.8 KB` | 1 unit/worker; every worker re-reads `55 KB` `context.md` (`43.9 KB` catalog!) |
| **3c-2** Model Architect | `ma` | `23` | `11` read, `10` cmd, `8` write | `531 s` | `4,032 KB` / `90.2 MB` | `303.8 KB` | Already `≤16` units/worker (max `750 s`) |
| **3c-3** Model Fill | `mw` | **`344`** | `12` resp / `17` tool calls | `187 s` | `1,792 KB` / `603.3 MB` | `58.6 KB` | 1 unit/worker (`158` are `concept` with 1–4 short parts) |
| **3c-4** Model Derive | `md` | **`186`** | `9` resp / `14` tool calls | `130 s` | `1,536 KB` / `280.7 MB` | `46.4 KB` | 1 unit/worker (avg `2.39` `推导` parts/unit; `444` total) |
| **3c-5** Review r1 | `mr` | **`186`** | `5` resp / `9` tool calls | `116 s` | `1,216 KB` / `220.0 MB` | `29.4 KB` | 1 unit/worker (`compiler.rs:4144` forces `all_targets.len().max(1)`) |
| **3c-6** Split + Review r2..5 | `ms`/`ms1`, `mr2..5`, `ms2..4` | **`372`** | `4–8` read, `6–12` cmd | `86–186 s` | `~663 MB` | `60.5–107.2 KB` | 1 unit/worker across `156` r1 splits, `146` r2 reviews, `70` r3–5 |
| **3c-7 / 3c-8** Close / Explain | `mc`, `mx`, `mds` | **`46`** | `3` read, `7` cmd | `94–163 s` | `61.4 MB` | `48.5–59.5 KB` | 1 unit/worker |
| **Total Observed (to B5 mid-r2)** | — | **`1,652`** | — | — | **`~2.52 GiB` DB (`~3.49 GiB` total)** | — | **Step 3c alone = `1,499` (`90.7%`)** |

### 1.2 Four Structural Features of Mathematical Books That Govern Sizing

1. **Nested Chapter/Section Structure vs. Flat H1 Splits:** In MinerU OCR of math textbooks, numbered theorems (`# 3.4 定理。`), short subsections (`# 子序列`), and exercise sets become level-1 `#` headings. Without `-GroupBy chapter`, [`prepare.rs:412`](file:///E:/zet/tools/zt-digest/src/prepare.rs#L412) stops a group on every H1 heading change, shattering `11` Rudin chapters into `108` groups (median `3,532` chars). Yet a chapter's definitions, theorems, examples, and exercises form one coherent mathematical unit of context (`15k–98k` chars/chapter in Rudin).
2. **Sharp Bimodal Split Between `concept` Units and `formal` Units:**
   - Of `344` planned Rudin units: **`158` (`45.9%`) are `concept` plans** (`148` have `1–3` parts, `10` have `4` parts, **`0` `推导` parts**, no independent review), while **`186` (`54.1%`) are `formal` plans** (`444` total `推导` parts, avg `2.39`/unit, max `9` review targets).
   - **Important subtlety caught in audit:** **`9` units indexed as `formal` (with inline proof in `units.json`) became `concept` plans** during architecture (`34|c`, `34|e` Theorem 4.4, `34|g` Theorem 4.6, `34|k`, `34|l` Theorem 4.9, `34|q` Theorem 4.15, `34|x` Theorem 4.23, `41|h` Theorem 5.10, `70|t`). Therefore, dispatch **must** use indexed `level` for `brief`, and **accepted `plan.level`** for `fill`/`derive`, and Step `3f` coverage must verify whether `concept`-planned theorems preserved their source proof (since [`math.rs:135`](file:///E:/zet/tools/zt-digest/src/math.rs#L135) skips `concept` models in `3f`).
3. **Why Step 3c Generated `332` Fix Verdicts Across `361` Review Files (Not Just Random Noise):**
   Inspecting all `361` retained `review-*.json` files across rounds shows:
   - Round 1 (`186` files): `161 ok`, `265 fix`, `19 split` (`156/186` units needed follow-up)
   - Round 2 (`146` files): `225 ok`, `63 fix`, `4 split`
   - Round 3 (`24` files): `34 ok`, `3 fix`, `1 split`
   - Round 4 (`4` files): `8 ok`, `1 fix`; Round 5 (`1` file): `2 ok`
   - Total = **`430 ok`, `332 fix`, `24 split`**.
   - Sampling `review-17.json` / `review-32.json` (`15|ab`, Theorem 3.25) and `review-18.json` (`15|al`) confirms the fixes caught **real mathematical errors** (inconsistent summation indices, dropped hypothesis `(H4)` making an implication invalid, requested 3-way split boundaries). We **cannot** suppress review or waive rounds to shrink worker counts; instead, we bundle up to `4` compatible units (`≤12` total targets) per reviewer worker **and** fix the prompt-check consistency gap (`fill.zh.md` vs. `review.zh.md` hypothesis/index/conclusion checks) separately.
4. **Book-Scoped vs. Locally-Bounded Stages:** `0d-3` (`math-notation`), `1b` (`terms-merge`), `5a` (`organize`), and `5b` (`skeleton`) are inherently 1-book stages (`1` worker/book). Conversely, `0d-1` (`math-index`), `1a-1` (`terms-explore`), `2a` (`digest`), `3c-1/3/4/5/6/7/8`, `3e`, `3f`, `4b-1a`, `4b-2` (math), `5-pre`, `5c`, `5d-1`, and `6b` emit small local packets whose workers can expand `4×` cleanly.

---

## 2. Logical Consistency & Code-Level Audit (`X1`–`X6`)

### 2.1 Option X (Dispatch Bundling) vs. Option Y (Compiler / L5 Redesign)

| Dimension | Option X: Dispatch Bundling (`4 × P`) | Option Y: Rust Compiler Multi-Unit + Skip `concept` Brief | Verdict |
|---|---|---|---|
| **Code surface** | `zt_digest_swarm_core.py`, `zt_math_swarm.py`, `worker-briefs.md` (`0` Rust changes) | `compiler.rs`, `model-steps.ps1`, `math.rs`, `ledger.rs` (deep state-machine changes) | **Option X** |
| **Rudin worker drop** | **`1,652 → ~487–501`** (`3c`: `1,499 → ~440–454`, `-70%`) | Similar worker count, high regression risk | **Option X** |
| **Ledger & recovery safety** | `ledger.sqlite3`, `ALLOW` files, `SELF-CHECK`s, and flat `progress --jobs` stay 100% intact; partial-bundle retry re-dispatches only unfinished child jobs | Must invent composite claim receipts, risk losing `9` formal→concept proof plans if `brief` skipped | **Option X** |
| **Independent review isolation** | Fresh `#models-reviewer` per round (`≤4 units & ≤12 targets`), never shares writer history | Risk of mixing writer/reviewer or skipping `review` on edge cases | **Option X** |

### 2.2 Concrete Code Seams & Logical Traps Verified Against Source

1. **Dispatch bundling must wrap, never replace, the flat native `jobs` array (`X1`):**
   - [`cmd_models_split`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3141) iterates the flat `review_jobs` list reading `_review_kind`, `_work`, `output`, and `addresses`. [`cmd_progress`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L1339) evaluates top-level job existence/size and can report success even if nested `then` entries failed, and cannot prove archive edits (`mw`/`md`/`ms`/`mc`) succeeded.
   - **Rule:** Keep `*_jobs.json` flat and native; emit a separate `*_bundles.json` (`worker_id`, `children: [job_ids]`). Run `progress`, `check-bom`, and `models-split --review-jobs` against the **flat** native jobs array.
2. **Per-turn `ALLOW`, output path, and `(work, address, need)` tracking (`X1`):**
   - Each child unit job in Step `3c` carries its own `_work` directory (Rudin has `111` `models/m-*` directories, `70` holding only `2` plans — bundling only within one `_work` would limit `brief` to `95 → 146` instead of `~95`!), its own `job-*.allow.txt`, and its own `CHECK` / `SELF-CHECK` / `output` JSON.
   - Each worker turn passes **only** the current child job's file, `ALLOW`, `output`, and `CHECK`. Writer `-Need` splits must be reported and collected as `(work, address, need)` tuples so [`cmd_models_derive`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L2987) (`compiler.rs:4889` `;`-delimited `-Need`) defers dependent work cleanly.
3. **Why `Step 2a` keeps the frozen `108` layout on Rudin while `-GroupBy chapter` waits for fresh-box qualification (`X4`):**
   - Replaying [`prepare.rs:71,396`](file:///E:/zet/tools/zt-digest/src/prepare.rs#L396) on Rudin's manifest in `-GroupBy chapter` mode (`--max-chars 25000`, stopping at `CHAPTER_START` `第 N 章`/`附录`) yields **`28` groups** (`1`–`11` sections each; `9` groups have `>4` sections; `s15..s25` = `11` sections) — and increases `math-index` packets from **`20` → `24`** (because `index_jobs` keeps whole groups atomic).
   - Meanwhile, keeping the existing `108` groups and bundling up to **`4` same-chapter/appendix groups** per `#digest` worker yields **`32` workers** (`108 → 32`) with **zero anchor/address drift** and `≤4` turns/worker! Moreover, [`_prepare_argv`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L853) does not currently forward `-GroupBy` or check grouping mode in ledger identity. So **keep Rudin on `108` groups (`4×` bundled to `32`)** and test `-GroupBy chapter` separately on a fresh copied box.
4. **Lexicographical section sorting bug in `terms.rs:141` (`X4`):**
   - [`terms.rs:141`](file:///E:/zet/tools/zt-digest/src/terms.rs#L141) uses `ps::culture_cmp` on `s*.md` filenames (`s08`, `s09`, `s10`, `s100`..`s103` landed in Rudin's `explore-02`, spanning Chapters 1, 2, and 11!). For existing runs, keep emitted explorer slices intact (`21 → 6` bundled); for future runs, sorting sections in manifest order fixes chapter locality cleanly.
5. **`context.md` repeated book catalog (`43.9 KB` UTF-8 / `28.3k` UTF-16) (`X1`, §5):**
   - Across Rudin's `344` `context.md` files (median `35,099` UTF-16 chars / `55,457` UTF-8 bytes), [`context.rs:394`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L394) embeds the `## 本书的其他模型` catalog (`28,302` UTF-16 / `43,893` bytes median). Because `compiler.rs:3302` hashes `context.md` per unit, **do not alter `context.rs` inside this dispatch change**; instead treat catalog deduplication/slimming as a high-leverage follow-up once Option X is qualified.
6. **Resolve the `2`-vs-`5` review-round contradiction in existing docs (`X6`):**
   - Current [`SKILL.md:65`](file:///C:/Users/chenx/.gemini/config/skills/zt-math-digest-swarm/SKILL.md#L65) and [`job-map.md:55`](file:///C:/Users/chenx/.gemini/config/skills/zt-math-digest-swarm/references/job-map.md#L55) state *"at most two review rounds"*, while the live Rudin archive actually ran **5 rounds** (`mr`..`mr5`). The rebuilt map records the exact policy: run up to the configured review-round cap, then halt/surface unresolved addresses via existing recovery rather than silently exceeding or silently dropping open verdicts.

---

## 3. Rebuilt `/zt-math-digest-swarm` Job Map (Target 4× Architecture)

> **Status note:** This rebuilt table defines the **candidate 4× target job map** (`PROPOSED`, pending owner approval, core dispatch implementation, and copied-box pilot). [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md) remains synced to the currently implemented `1×` engine until code changes ship.
>
> **Notation:** **`4 × P`** means **one worker handles up to 4 compatible native packets of size `P` across sequential turns (1 packet per turn via wave-level broadcast)**, preserving each native packet's `output`, `ALLOW`, `CHECK`/`SELF-CHECK`, and ledger claim. `J` = emitted eligible native packets.

### 3.1 Model Roster & Effort

| Role | Model & Effort | Scope |
|---|---|---|
| **Coordinator** | Active session model | Drives `zt_math_swarm.py` (`ZtBatchSession`), packs flat emitted jobs into `*_bundles.json`, runs wave-level Turn `1..4` broadcasts, audits **flat** `jobs` outputs, and serializes `apply`/`publish`/`settle`/`finish-batch`. |
| **Swarm Executors** | `gemini-4-hydrogen-high` | All cognitive pools below; each worker handles `1` bundle (`≤4` compatible packets, 1 packet/turn) or `1` book/architect packet as specified. |
| **Deterministic Steps** | `0 LLM` | `preflight`, `prepare`, `math-skeleton-apply`, `cards`, `models-finish`, `math-boundary-apply/settle`, `math-proof-repair/apply`, `term-link`, `step6-plan`, `step6-finish`, `verify`, `tail-lists`. |

### 3.2 Stage-by-Stage Rebuilt Job Map (`0a`–`6.5`)

| Step / Stage | Worker Pool | Current 1× Range | Rebuilt 4× Target Range | Bundling Key & Mechanism | Self-Check & Gate | Rudin Impact (`Observed → Rebuilt`) |
|---|---|---|---|---|---|---|
| **0a. Preflight & Backup** | `—` (`0 LLM`) | Whole batch | **Whole batch** *(unchanged)* | Deterministic | `VACUUM INTO` + `integrity_check` + dry-run `prepare` | `0 → 0` |
| **0b. Figure-Explain** | `#figure-explain` (`fig-*`) | `8` images | **Up to `4 × 8` images** (`8`/turn) | Pack ≤4 consecutive 8-image packets (`IMAGES_PER_JOB=8` kept) | `explain-check` per packet (`faults: 0`); `explain-finish` | `0 → 0` (Rudin empty; image books `4×`) |
| **0c. Prepare** | `—` (`0 LLM`) | 1 book (`~25k`, `≤3` units) | **1 book** *(keep frozen `108` on resume; test `-GroupBy chapter` separately)* | Deterministic | `ok=true, groups > 0` | `0 → 0` |
| **0d-1. Math Index** | `#math-index` (`mi-*`, `mir-*`) | `1` ~30k slice | **Up to `4 × ~30k` slices** (`~120k` chars/worker) | Pack ≤4 adjacent slices (chapter-local preferred); repair wave `4 ×` repair slice | `index-check` per slice (`faults: 0`); `math-index-join` | `20 → 5` (+ `1 → 1` repair) |
| **0d-2. Math Skeleton** | `—` (`0 LLM`) | 1 book | **1 book** *(unchanged)* | Deterministic | `skeleton_units > 0, settle_refused == 0` | `0 → 0` |
| **0d-3. Notation** | `#math-notation` (`mn-*`) | 1 book (`≤80` symbols) | **1 book** *(unchanged)* | Book-scoped `[*]` | `notation/book@1` settled | `1 → 1` |
| **1a-1. Terms Explore** | `#terms-explore` (`te-*`) | `1` ~30k range | **Up to `4 × ~30k` ranges** (`~120k` chars/worker) | Pack ≤4 adjacent ranges (chapter-local preferred) | `terms-check --kind explore` per slice + `--batch-check` | `21 → 6` |
| **1a-2. Cited List Read** | `#cited-list` (`cl-*`) | 1 entry (`4×60` lines) | **1 entry (`4×60` lines)** *(unchanged, already 4-turn)* | Concurrent `cl-*` pool (`R3`) | `cited -Step precheck` per part; `unit == "done"` | `1 → 1` |
| **1b. Terms Merge** | `#terms-merge` (`tm-*`) | 1 book (fresh) | **1 book (fresh)** *(unchanged)* | Book-scoped `[*]` | `terms-check --kind merge`; `gate_complete=true` | `1 → 1` |
| **2a. Digest Reading Notes** | `#digest` (`di-*`) | `1` group (`~25k`, `≤3` units) | **Existing layout: `4 × 1` group** (same chapter & appendix); *(Fresh chapter layout: 1 native chapter-group conv)* | Pack ≤4 consecutive same-chapter/appendix groups; 1 group/turn | Both `group-finish -CheckOnly` & `coverage` per group (`faults: 0`) | `108 → 32` *(or `28` on fresh chapter layout)* |
| **2b. Offline Cards** | `—` (`0 LLM`) | Per group | **Per group** *(unchanged)* | Deterministic | `_finish_gate_ok`, `gate_complete=true` | `0 → 0` |
| **3c-1. Unit Brief** | `#models-brief` (`mb-*`) | `1` unit | **Up to `4` units/worker** (`4 × 1`, 1 unit/turn) | `(outer_batch, chapter, indexed_level)` | Writes each unit's `brief.md` | `344 → 95` |
| **3c-2. Architect** | `#models-architect` (`ma-*`) | `≤16` todo units | **`≤16` todo units** *(unchanged — already 16×)* | Sequential per book (`arch-<key>-01..NN`) | `validate` (`faults: 0`) | `23 → 23` |
| **3c-3. Fill** | `#models-writer` (`mw-*`) | `1` unit | **Up to `4` units/worker** (`4 × 1`, 1 unit/turn) | `(outer_batch, chapter, planned_level)` | Switch `ALLOW` + `CHECK`/`SELF-CHECK` per unit | `344 → 96` |
| **3c-4. Derive** | `#models-writer` (`md-*`) | `1` unit | **Up to `4` units/worker** (`4 × 1`, 1 unit/turn) | `(outer_batch, chapter, planned_level)`; `-Need` split stays separate | Switch `ALLOW` + `CHECK` per unit; `(work, addr, need)` | `186 → 52` (+ `1` `mds`) |
| **3c-5. Independent Review** | Fresh `#models-reviewer` (`mr-*`) | `1` unit (`all_targets`) | **Fresh reviewer: `≤4` units AND `≤12` total `推导` targets** | `(outer_batch, chapter, round)`; oversized `>12`-target unit runs alone | Flat `review-*.json` per unit; all assigned targets covered | `186 → 53` |
| **3c-6. Split, Fix & Re-review** | `#models-writer` (`ms-*`), fresh `#models-reviewer` (`mr2-*`) | `1` unit/round | **Up to `4` units/worker per round** *(reviewers capped at `≤12` targets; relax `chapter` when `≤8` jobs remain in round)* | `(outer_batch, [chapter if >8], round)` | `review-audit` + `split -StrictAudit`; flat `review_jobs` audit | `370 → ~110–117` |
| **3c-7. Close** | `#models-writer` (`mc-*`) | `1` unit | **Up to `4` units/worker per close round** *(relax `chapter` if `≤8` jobs)* | `(outer_batch, [chapter if >8], round)` | `models-close` (`faults: 0` up to 3 rounds) | `41 → ~11–13` |
| **3c-8. Inline Explain** | `#models-writer` (`me-*`/`mx-*`) | `1` unit | **Up to `4` units/worker** *(relax `chapter` if `≤8` jobs)* | `(outer_batch, [chapter if >8])` | `SELF-CHECK` + `models-explain-apply` (`refused==0`) | `4 → 1–4` *(1 if chapter relaxed)* |
| **3c-9. Finish & Drain** | `—` (`0 LLM`) | Bounded batch | **Bounded batch (`≤64`)** *(unchanged)* | Deterministic | `models-finish --strict-head-r2` | `0 → 0` |
| **3e. Math Boundary** | `#math-boundary` (`bd-*`), fresh `#math-boundary-review` (`bdr-*`) | Write `4` units; Review `1` batch | **Write: `4 × (4 units)` = `≤16` units; Review: `4 × (1 supplied batch)`** | Keep native `-UnitsPerJob 4`; bundle ≤4 packets/worker | `boundary-review-check` per `v-*` packet; `settle` | Scenario: `105 → ~27` write (+ review `4×`) |
| **3f. Math Proof** | Fresh `#math-proof` (`mp-*`, `mpr-*`) | `4` formal results | **Up to `4 × (4 results)` = `≤16` formal results** | Keep native `-UnitsPerJob 4`; bundle ≤4 packets/worker (+ `4 ×` repair) | `proof-check` per packet (`faults: 0`); `proof-apply` | Scenario (`230` res): `58 → ~15` |
| **3g. Explain Drain** | `#models-writer` (`me-*`) | `1` explain unit | **Up to `4` explain units/worker** | Same-book bundle (`4 × 1`) | `explain` ledger gate complete | `J → ⌈J/4⌉` |
| **4a. Whole-Book Cards** | `#card-cycle` (`cb-*`, `cbf-*`) | `≤40` Cards (`12`/part); `16` orphan; `8` fix | **`≤40` Cards (`12`/part); `16` orphan; `8` fix** *(unchanged — already multi-turn; fixes bundle `4 × 8` if needed)* | Native `then` parts | `SELF-CHECK` (`faults: 0`), `quality_complete=true` | Unchanged *(no over-nesting)* |
| **4b-1a. Links** | `#step4b-link-cited` (`lc-*`) | `≤3` groups / `≤30` gaps | **Up to `4 ×` native Link entries** (nominal `≤12` groups / `≤120` gaps) | Bundle ≤4 `Join-LinkJobs` entries; verify **every** group draft (`output` only names 1st!) | `SELF-CHECK` per group; `owned_paragraph` R22 + `gate_complete=true` | `~36 → ~9–11` |
| **4b-1b. Cited Cards** | `#step4b-link-cited` (`lc-*`) | `48` works (`4 × 12`) | **`48` works (`4 × 12`)** *(unchanged — already 4-turn)* | Native 4-part conv | `SELF-CHECK` (`faults: 0`), `book == "done"` | `0–1` (Rudin `0` rows) |
| **4b-2. Term Cards** | `#step4b-term-cards` (`tc-*`) | Concept `4×12`; Math `2` | **Math: `4 × 2` (`≤8` math terms, 2/turn with self-review); Concept: `4 × 12`** *(unchanged)* | Keep `-MathPerJob 2` native; bundle ≤4 math packets/worker; retry `4 × 2` | `SELF-CHECK` + per-row `*-self.json` verdict; `book == "done"` | Scenario (if `418` math): `209 → ~53` |
| **5-pre. Math Theory** | `#math-theory` (`mt-*`) | `1–4` Theory Cards (`chunks(4)`) | **Up to `4 × 4` = `≤16` Theory Cards** (`4`/turn) | Bundle ≤4 native `t-*.json` packets | Exact `t-*.json` coverage + `theory-apply`; `theory/book@N` | `3 → 1` (`11` theories) |
| **5a. Organize** | `#organize` (`org-*`) | 1 book | **1 book** *(unchanged)* | Book-scoped `[*]` | `organize-apply` + `publish organize` | `1 → 1` |
| **5b. Skeleton** | `#skeleton` (`sk-*`) | 1 book | **1 book** *(unchanged)* | Book-scoped `[*]` | `skeleton -Step apply` dry-run + `≤31` chars | `1 → 1` |
| **5c. Figures** | `#figures` (`fr-*`) | `≤80` Cards | **Up to `4 × 80` = `≤320` Cards** (`≤80`/turn) | Read `list.md` once; ≤4 `jNNN.md` turns | `SELF-CHECK` per packet (`faults: 0`); `publish figures` | `0 → 0` on Rudin; `4×` on image books |
| **5d-1. Bridge Judge** | `#bridge` (`br-*`) | `≤12` sources (`≤84` pairs) | **Up to `4 × 12` = `≤48` sources** (`12`/turn) | Bundle ≤4 `br-NNN.md` packets; retain `60`-source book cap | `SELF-CHECK` per packet; `bridge-apply` + publish | `5 → 2` (at `60` sources) |
| **5d-2..6.5** | `—` (`0 LLM`), except `6b` (`4 × ≤8` fix Cards) | `0 LLM` / `6b` `8` Cards | **`0 LLM` / `6b` `4 × ≤8` fix Cards** | Deterministic (`6b` bundles ≤4 fix packets) | `verify` (`math_audit["blocking"]==0`) + `tail-lists` | `0 → 0` (`6b` `4×` if triggered) |

### 3.3 Projected Rudin Worker Count Summary

- **Observed through pause point (Steps `0d`–`2a` + `3c` Batch 1–5):**
  - Baseline: `153` (`0d`–`2a`) + `1,499` (`3c`) = **`1,652` subagents**.
  - Rebuilt 4× Job Map: **`~47` (`0d`–`2a`) + `~440–454` (`3c`) = `~487–501` subagents** (`~3.3×` overall; `69.7%` reduction in `3c`; `3.8–4.0×` across every expanded small-worker pool!).
- **Full-Book Projection (all `418` units + Steps `3e`–`6.5`):**
  - Baseline: `~2,200–2,300` subagents.
  - Rebuilt 4× Job Map: **`~665–825` subagents** (central scenario `~700`, depending on Batch 6 review rounds, Step `4a` Card density, and how many of Rudin's `418` Terms classify as `math` vs. `concept`).

---

## 4. Refutation of Overdesign & Over-Defending Design (`R1`–`R9`)

Per [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) (*"Keep it simple... Do not overbuild"*), we explicitly **reject** nine overdesigned or over-defending extensions — **seven (`R1`–`R7`) confirmed with Astra** and **two (`R8`–`R9`) where we push back against over-defending rules in Astra's own response**:

| ID | Rejected Design / Rule | Why It Is Overdesign or Over-Defending | What We Keep Instead |
|---|---|---|---|
| **`R1`** | **A second scheduler, composite 4-unit ledger unit, or new transactional receipt schema** | `ledger.sqlite3` already owns atomic claims, tokens, outputs, retries, and settlement. Adding a composite "4-unit unit" creates two competing completion truths during recovery. | Keep `jobs` and `ledger.sqlite3` per-unit/per-slice; add only a stateless dispatch manifest `*_bundles.json`. |
| **`R2`** | **Stuffing 4 packets into 1 single prompt, or nesting 4× into already-4-turn stages (`4a`, `4b-1b`, `4b-2` concept)** | [`digest-cost-experience.md:184`](digest-cost-experience.md#L184) proved 1 big message loses depth (`1/12` vs. `9/12` faults). Nesting `4` existing `4×12` jobs produces `16`-turn (`192`-item) conversations with massive context re-reads. | Keep 1 native packet per user turn for expanded pools; leave `4a` (`40`), `4b-1b` (`4×12`), and `4b-2` concept (`4×12`) at their tested 4-turn sizes. |
| **`R3`** | **Forcing `-GroupBy chapter` onto paused Rudin, or promising `4a` drops from `108 → 28`** | Re-grouping in-place invalidates every frozen Card address, `units.json` anchor, and `108` completed reading-note receipts (`108 → 28` only saves 4 more `2a` workers than `108 → 32` while increasing `math-index` `20 → 24`!). | Bundle `≤4` existing same-chapter/appendix groups (`108 → 32`) on Rudin; test `-GroupBy chapter` independently on a fresh copied box. |
| **`R4`** | **Enforcing strict chapter boundaries on cross-chapter stages (`math-index`, `terms-explore`, `math-theory`, `organize`)** | Cross-chapter stages exist precisely to resolve cross-chapter dependencies (deferred proofs, Theory arcs). `terms.rs:141` already mixes chapters via lexicographical sort. | Treat chapter locality as a soft packing preference in `0d-1`/`1a-1`, never a hard barrier. |
| **`R5`** | **Blindly multiplying `ma` (`16 → 64`), `-UnitsPerJob` (`4 → 16`), `-MathPerJob` (`2 → 8`), or Bridge candidates** | `ma` already averages `531 s` (`max 750 s`, `304 KB` transcript) at 16 units; raising `-UnitsPerJob` to `16` bloats `v-b-*` Boundary review and Proof repair blast radius when `4 × (4-unit packet)` already achieves `4×` fewer workers. | Keep `ma` at `≤16` and native `-UnitsPerJob 4` / `-MathPerJob 2`; achieve `4×` via coordinator bundling. |
| **`R6`** | **Option Y (`L5` deleting `mb` for `concept` units, merging `fill`+`derive`, or waiving independent review)** | `9` indexed-`formal` results became `concept` plans in Rudin; `derive` depends on `fill` and `-Need` split; `mr` caught real invalid implications (`332` fixes). Cutting review to inflate "clean pass" rates destroys math accuracy. | Keep `Option X` (`4×` bundling) with full role separation and independent review intact. |
| **`R7`** | **Claiming "4× fewer workers = 4× lower token cost & 4× faster wall time"** | Multi-turn bundles eliminate 3 worker spawns per quartet, cutting `C:` DB overhead (`~3.49 → ~1.1 GiB`), but add `(1+2+3)kD` history re-reads and serialize 4 units per worker. | Report worker count, disk footprint, token spend, wall time, and fault recall separately. |
| **`R8`** | **Refuting Astra Rule 2's strict 1-by-1 per-worker coordinator ping-pong handshakes** | Requiring the coordinator to inspect each single-worker reply and post the next turn 1-by-1 across `501` workers generates **`~1,500` extra coordinator wakeups** and floods `board.jsonl`, turning the coordinator into a single-threaded bottleneck. | **Wave-level Turn `t` broadcast:** Dispatch Turn 1 to all workers in the wave, wait for wave completion, then broadcast Turn 2 (`..4`) to all waiting workers in at most `3` wave-level steps! Also A/B test **1-turn `≤12`-target `mr`** vs. 4-turn `mr` (`9.6` avg targets is already `< 12` optimum!). |
| **`R9`** | **Refuting rigid same-chapter lock on sparse repair/close/explain tails (`ms2..4`, `mr2..5`, `mc`, `mx`)** | When only `4` units fail or need `explain` across `4` different chapters (observed `mx`: `4 → 4`), forcing same-chapter grouping collapses a `4×` bundle back into `4` singletons for zero mathematical benefit. | Enforce `(batch, chapter, role, level)` on main waves (`mb`, `mw`, `md`, `mr1`, `ms1`), and **relax the `chapter` constraint whenever `≤8` jobs remain** in a repair, close, or explain round. |

---

## 5. Token Economics & Cost/Quality Measurement Plan

Archived Rudin worker transcripts (`brain/*/transcript.jsonl`) expose an essential cost warning before rolling Option X across all books:

| Role | Workers Measured | Med. Planner Responses / Tool Invocations | Med. First Input | Med. Retained History Growth (`D`) | Illustrative Extra History Reads per Quartet `(1+2+3)kD` |
|---|---:|---:|---:|---:|---:|
| `mb` (Brief) | `344` | `11` / `18` | `27.1k` | `59.9k` tokens | `~3.96M` tokens (vs. `~81k` saved init) |
| `mw` (Fill) | `344` | `12` / `17` | `27.2k` | `59.2k` tokens | `~4.26M` tokens |
| `md` (Derive) | `186` | `9` / `14` | `27.3k` | `52.5k` tokens | `~2.84M` tokens |
| `mr` (Review r1) | `186` | `5` / `9` | `27.3k` | `33.3k` tokens | `~1.00M` tokens |

Because every tool call inside Turn `2..4` re-reads the retained history of prior turns (largely cached, yet still `1M–4.3M` extra cached input tokens per quartet if `k ≈ 5–12` calls/unit), **two paired copied-box measurements (`D:\zt-test\...`) are mandatory before full qualification**:
1. **`mr` (Review r1) Paired Trial:** Compare `4` singleton `mr` workers vs. `1` 4-turn `mr` quartet (`≤4` units, `≤12` targets) vs. `1` **single-turn `mr` bundle (`≤4` units, `≤12` targets)** on identical Rudin packets (including Theorem `3.25` / `15|ab` and `15|ak`). Measure **fault recall at positions 1–4**, `input_tokens`, `cache_read_tokens`, `output_tokens`, and wall time.
2. **`mw` (Fill) Paired Trial:** Compare `4` singleton `mw` workers vs. `1` 4-turn `mw` quartet on `concept` and `formal` units, checking whether cached re-reads outweigh the `3` saved worker launches and whether Turn 4 keeps full R2/facet/math accuracy.
3. *(Future separate follow-up)* Trim [`context.rs:394`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L394)'s repeated `43.9 KB` book-model catalog into a single read-once batch catalog file so `mb` quartets do not re-read `3 × 43.9 KB` of identical catalog lines.

---

## 6. Scoped Implementation Roadmap & Qualification Checklist

1. **Phase 1 — Coordinator Dispatch Bundling (`zt_digest_swarm_core.py`, `zt_math_swarm.py`, `SKILL.md`, `worker-briefs.md`):**
   - Add a stateless `_pack_job_bundles(jobs, max_bundle=4, ...)` helper emitting `*_bundles.json` while keeping all native `*_jobs.json` flat for `progress`, `check-bom`, `models-split --review-jobs`, and recovery.
   - Update `worker-briefs.md` common instructions to accept a sequential Turn `1..N` bundle (`N ≤ 4`), switching `ALLOW` / `output` / `CHECK` per turn and reporting per-job `(work, address, need)` on splits.
   - Sync `docs/agents/zt-math-digest-swarm-job-map.md` and `skills/zt-math-digest-swarm/references/job-map.md` **only in the same commit that implements and qualifies the bundler**, also resolving the `"at most two review rounds"` doc mismatch (`X6`).
2. **Phase 2 — Unit Tests & Copied-Box Rudin Validation:**
   - Extend `test_zt_math_swarm.py` and `test_zt_econ_swarm.py` to test: `4`-bundle packing keys (`outer_batch`, `chapter`, `role`, `level`, `round`), `≤12`-target reviewer cap + oversized `>12`-target singleton fallback, sparse-tail (`≤8`) chapter relaxation, flat `progress` / `review-audit` compatibility, and zero regression on `/zt-econ-digest-swarm`.
   - Execute the `mr` and `mw` paired A/B pilots on copied-box Rudin packets (`D:\zt-test\...`), plus a full Ch. 1–3 Rudin pilot recording worker counts, token totals, disk footprint, wall time, and `math_audit["blocking"] == 0`.
3. **Phase 3 — Separate Future Follow-ups (Not Coupled Here):**
   - Test `-GroupBy chapter` on a fresh copied box (plus fixing `terms.rs:141` manifest-order section sorting and `context.rs:394` catalog deduplication).
