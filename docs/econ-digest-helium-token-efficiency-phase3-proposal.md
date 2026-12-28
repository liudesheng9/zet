# `/zt-econ-digest-swarm` Phase 3 Proposal & Design: Context-to-Task Matching, Compiler-to-Worker Fidelity, and Bounded Helium Widening

Owner: Xingtong Chen  
Date: 2026-12-28  
Repository Baseline: `E:\zet` (`HEAD 18e61a8c`), `_shared/zt_digest_swarm_core.py`, `zt-econ-digest-swarm`  
Empirical Baseline: Conversation `27db3d1b-9471-4a89-a884-a7ffa914c494` (20 classic economics papers, 100% complete post-Phase-1+2 live Helium run: `1` coordinator + `948/948` workers, `0` missing transcripts)  
Prior Proposals Built Upon: `docs/digest-swarm-2d-optimization-proposal.md` (`VM`/`LE` taxonomy), `docs/econ-digest-helium-token-efficiency-proposal.md` (Phase 1 `P1.1`–`P1.9` + Phase 2 `P2.1`–`P2.12`, already implemented prior to `27db3d1b`)  
Co-Audited With: Astra (`gpt-6.3-astra`, high effort, standard tier, read-only; two full mutual-critique rounds, session `01a2bb63-7bb9-72f0-ac70-e1acb6c72bd8`)  
Chinese Edition: `docs/econ-digest-helium-token-efficiency-phase3-proposal.zh.md`  
Status: Converged read-only engineering proposal and implementation specification (no repository, skill, staging, or archive files modified yet)

---

## 1. Executive Summary

Prior Phase 1 and Phase 2 changes (`docs/econ-digest-helium-token-efficiency-proposal.md`) were already deployed before the 20-paper classic economics run `27db3d1b` executed on **Gemini Helium (High)** (`gemini-helium-high`, with `gemini-4-neon-medium` for Step 2.5 `model-map` and `gemini-4-neon-high` as coordinator). The run completed cleanly (`6,160` cards, `92` models, `1,910` parts, `1,283` terms, `918` figures, `569` verified bridges, `verify` exit `0`, `ok: true`, `residual: 0`), yet gross token consumption remained high at **83.82M tokens/paper** (`76.43M` cache read, `6.10M` uncached input, `1.283M` output; `47.4` workers/paper).

A 100%-complete forensic audit of all `948` worker transcripts, the coordinator transcript, all retained staging artifacts, and the Rust/Python source code — followed by two rounds of rigorous mutual critique with Astra (`gpt-6.3-astra`) — yields one central engineering conclusion:

> **The dominant remaining token sink on Helium is no longer coarse bundling; it is context-to-task mismatch and compiler-to-worker information loss.** Workers repeatedly burn turns reading 37.5 KB of irrelevant role briefs (`652` workers), failing on an unlinked Windows `python` Store alias (`462` failures across `452` workers), fetching skeletons the compiler just created and deliberately stripped (`70/70` `mw` workers), grepping Rust source code because math term packets ship a `concept` JSON example (`49` source reads), repairing `195` missing provenance markers the empirical compiler already knew from `source-review.json`, and wrestling with `217–785 KB` Bridge packets and `188 KB` close-repair packets.

Consequently, Phase 3 splits strictly into two disciplined releases:

- **Phase 3A (Context-to-Task Matching & Verified Bug Fixes: `P3.1`–`P3.13`, `P3.16`–`P3.19`, `P3.21`–`P3.22`):** Eliminates every verified context omission, schema contradiction, withheld skeleton, invalid command template, and environment trap while **preserving or strengthening Step 3c Model quality** (full formal adversarial review, R3+ escalation, and empirical title/head synchronization).
- **Phase 3B (Actual-Input Accounting, Three-Budget Bounded Helium Widening & Coordinator Discipline: `P3.14`, `P3.15`, `P3.20`):** Fixes the generic byte-counting bug (`C:2066–2074`) and internal architect packet cap (`C:4150–4171`), replaces ad-hoc per-stage knobs with **three standard Helium input budgets (`S = 96 KiB`, `M = 160 KiB`, `L = 240 KiB`)**, narrows overloaded empirical architects (`4× → 2×4`), pilots `mre` at `2×24 / M` plus clean cross-book `mb`/`fig`/`ef`/`fg` packing, and benchmarks coordinator context resets while preserving the all-book Bridge visibility barrier.

**Realistic Engineering Token Gauge Target:**
- **Baseline (`27db3d1b`):** **83.82M** gross tokens/paper (`76.43M` cache read, `6.10M` uncached input, `1.283M` output).
- **Converged Phase 3A + 3B Planning Target (overlap-discounted):** **70.45–78.32M** gross tokens/paper (`64.03–71.33M` cache read, `5.22–5.73M` uncached input, `1.195–1.261M` output; central working target **~73–76M/paper**, a conservative **9–16%** measured reduction without weakening review rigor).
- **Coordinator Context-Management Upside Scenario (stretch, benchmark-gated):** **63–69M** gross tokens/paper if supported stage-boundary coordinator compaction or session continuation lowers average coordinator context from `273k` to `100–140k` without fracturing the all-book Bridge barrier.

---

## 2. Exact Post-Phase-1+2 Empirical Baseline (`27db3d1b`)

Path abbreviations used throughout this specification:

| Abbr | Exact Path |
|---|---|
| `R` | `E:\zet\tools\zt-digest\src\` |
| `Z` | `E:\zet\tools\zt-check\src\` |
| `P` | `E:\zet\scripts\book-digest\` |
| `C` | `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` |
| `W` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\worker-briefs.md` |
| `K` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\SKILL.md` |
| `S` | `C:\Users\chenx\.gemini\antigravity\brain\27db3d1b-9471-4a89-a884-a7ffa914c494\scratch\` |

### 2.1 Grand Token Gauge (20 Classic Economics Papers, 0 Missing Transcripts)

| Model / Role | Agents | Planner Calls | Uncached Input | Cache Read | Output |
|---|---:|---:|---:|---:|---:|
| Helium High (`gemini-helium-high`) workers | 928 | 13,651 | 113,506,724 | 1,064,769,894 | 24,890,144 |
| Neon Medium (`gemini-4-neon-medium`) `mm` workers | 20 | 177 | 1,353,637 | 7,300,605 | 157,513 |
| Neon High (`gemini-4-neon-high`) coordinator | 1 | 1,668 | 7,186,539 | 456,579,968 | 605,951 |
| **20-Paper Total** | **949** | **15,496** | **122,046,900** | **1,528,650,467** | **25,653,608** |
| **Per Paper Gauge** | **47.45** | **774.8** | **6,102,345 (6.10M)** | **76,432,523 (76.43M)** | **1,282,680 (1.283M)** |

**Gross token volume:** **83.818M tokens/paper** (note: cache read, uncached input, and output carry different quota/monetary weights; this proposal tracks all three separately alongside the combined volume gauge).  
**Verification note:** `S\verify_report.json` confirms `ok: true` and `residual: 0` across all 20 books, while recording `workspace_broken_links: 1` (pre-existing workspace-wide metric distinct from per-book broken links, `C:7179–7180, 7300, 7332–7346`).

### 2.2 Reconciled Worker Stage Ranking (Joined to Exact Dispatch Manifests)

All totals below were independently verified by both us and Astra against `telemetry_27db3d1b.json` and the `S\*_bundles.json` manifests:

| Rank | Stage / Prefix | Workers | Calls (Calls/W) | Uncached In | Cache Read (% Helium) | Output | Dominant Measured Friction |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | `tc` (Step 4b-2 Term Cards) | 107 | 2,360 (22.1) | 16.92M | **239.94M (22.5%)** | 5.73M | Missing math JSON example; `220` math terms written by `concept` workers; `4,177` advisory `T4` lines; `572` `sections/` reads; `107` omnibus brief reads; `55` `python` alias fails |
| 2 | `mw` (Step 3c-3 Model Fill) | 70 | 1,269 (18.1) | 9.29M | **101.48M (9.5%)** | 2.15M | **Empirical `50.22M` (`35`W), Formal `45.15M` (`24`W), Concept `6.11M` (`11`W)**; `70/70` workers ran `get_card` (`158` cmds) because `compiler.rs:8158–8163` strips `结构` and truncates head; `66` `python` fails |
| 3 | `mre` (Step 3c R1 Empirical Review) | 115 | 1,562 (13.6) | 10.79M | **88.41M (8.3%)** | 2.32M | `1,140` cards (`82/115` full 12-card pkts), **`604` self-reported corrections**; `job-eNN.md` omits card bodies → `214` `get_card` cmds, `72` `output.txt` spills; `77.6k` cache/card vs `40.3k` formal R1 |
| 4 | `dg` (Step 2 Digest) | 36 | 964 (26.8) | 6.85M | **88.37M (8.3%)** | 1.22M | `shared-prefix.md` omits `VALID_RELATION_KINDS` (`36` invalid `relation_kind` failures + `15` `model_map.rs` reads) and teaches PS `Get-Content` loops (`183` runs); `97` re-reads of `shared-prefix.md` |
| 5 | `br` (Step 5d Bridge) | 36 | 438 (12.2) | 8.29M | **62.46M (5.9%)** | 0.83M | `P2.12` unbounded body inlining: `93` pkts = `22.75 MB` (`med 217 KB`, `max 785 KB`, `med 64` candidates); `MaxCtx = 428k`; ad-hoc PS/Node splitting scripts |
| 6 | `ms` + `ms-r2+` (Step 3c Proof Repairs) | 37 | 679 (18.4) | 4.61M | **55.69M (5.2%)** | 1.06M | Downstream cascade of `71.9%` true R1 formal non-OK rate (`192 fix + 5 split` / `274` R1 cards); `35` `python` alias fails |
| 7 | `cb` (Step 4a Card Cycle) | 48 | 609 (12.7) | 6.73M | **49.56M (4.7%)** | 1.76M | Clean execution (`76` prechecks / `48`W), but all `48` workers read the 37.5 KB `worker-briefs.md` + both instruction files (`49` each) |
| 8 | `cc` (Step 4b-1 Cited Cards) | 30 | 520 (17.3) | 4.52M | **47.28M (4.4%)** | 0.65M | `95` selected pkts = `7.60 MB` (`63/95 > 46 KB`, `1,002` works); weak surname-only hits expanded to full `±2`-line bilingual windows; `68` `ByteOffset` reads, `112` PS greps |
| 9 | `mc` (Step 3c Close Repair) | 29 | 548 (18.9) | 4.29M | **46.59M (4.4%)** | 0.52M | **`69/92` models (`75%`) failed first close**: `195` missing markers (100% from 35 empirical models!), `35` malformed markers, `115` `cite:`, `25` distinct `first:`, `22` `unused:`; `follow-*.md` up to `192.8 KB` |
| 10 | `mb` (Step 3c-1 Model Brief) | 37 | 659 (17.8) | 5.01M | **45.81M (4.3%)** | 1.13M | `18/37` singletons (`book+chapter` key); `dsh-brief-instructions.zh.md:11` lacks executable `search_cards` example → `178` PS cmds / `--help` trials |
| 11 | `ma` (Step 3c-2 Architect) | 11 | 300 (27.3) | 3.08M | **45.70M (4.3%)** | 0.81M | Empirical `ma-8..11` overloaded (`5–12` models, `35–63` calls, `3.70–11.32M` cache, **`MaxCtx = 387k`**); `ma-3` formal singleton got `15` models (`284k` ctx) bypassing outer `max_targets = 12` |
| 12 | `mr` R2–R6 + `mrp*` + `mrf` R1 (Formal Reviews) | 97 | 954 (9.8) | 10.87M | **52.32M (4.9%)** | 2.73M | `R1_formal` (`31`W, `274` cards) = lean `11.04M` (`40.3k`/card, `0` `get_card`, `0` spills); R2–R6 + post-close (`~66`W, `~41.3M`) driven by `71.9%` R1 defect rate and substantive R3–R6 counterexamples |
| 13 | `msf` (Step 3c Provisional `--settings` Fix) | 15 | 393 (26.2) | 1.89M | **24.52M (2.3%)** | 0.35M | Live cards already fetched at `C:4355–4365` were NOT passed to workers; all `32` models had invalid `-Dir ... -Kind fill` validation template → `91` `get_card`, `81` PS cmds |
| 14 | `pi` (Step 7b Post-Import) | 7 | 170 (24.3) | 0.99M | **14.61M (1.4%)** | 0.20M | Lean multi-book bundle; keep existing scope |
| 15 | `lc` (Step 4b-1 Link) | 20 | 181 (9.1) | 2.44M | **13.59M (1.3%)** | 0.29M | `P2.12` inlining succeeded (`1` `get_card` total); `n=1` `494k` → `n=4` `226k` |
| 16 | `md` (Step 3c-4 Derive) | 15 | 185 (12.3) | 1.70M | **12.85M (1.2%)** | 0.43M | `27` derive jobs on `15` workers; smaller target than originally thought |
| 17 | Lean stages (`fg` `12.5M`, `fig` `10.7M`, `te` `7.5M`, `mm` `7.3M`, `ef` `7.2M`, `cl` `6.3M`, `org→sk` `5.0M`, `fr`, `pd`, `ph`, `tm`, `cbf`, `ff`, `mx`, `cn`) | ~276 | ~2,374 | ~21.7M | **~136.6M (12.8%)** | ~3.5M | `org→sk` (`VM4+LE4`, `5`W, `5.03M`) is a proven win; `fig` (`40`W, `10.7M`, `maxCtx=81k`), `ef` (`19`W), `fg` (`21`W) have clean horizontal headroom |

**Step 3c Model Summary (`m*` excluding `mm`):** `436` workers (`46.0%` of swarm), **`481.88M` cache (`45.3%` of Helium)**, `52.59M` uncached input (`46.3%`), `11.65M` output (`46.8%`).

### 2.3 Corrected Step 3c Formal Review Funnel (Deduplicated by Review Wave)

| Review Wave | Cards Reviewed | OK | Fix | Split | Non-OK Rate |
|---|---:|---:|---:|---:|---:|
| **R1 (initial formal review)** | **274** | **77** | **192** | **5** | **71.9%** |
| R2 | 211 | 144 | 66 | 1 | 31.8% |
| R3 | 74 | 64 | 10 | 0 | 13.5% |
| R4 | 12 | 10 | 2 | 0 | 16.7% |
| R5 | 2 | 0 | 2 | 0 | 100.0% |
| R6 | 2 | 2 | 0 | 0 | 0.0% |
| Post-close (incl. Aghion extra pass) | 149 | 135 | 14 | 0 | 9.4% |
| **Pooled all occurrences (`283` unique addrs)** | **724** | **432** | **286** | **6** | **40.3%** |

Keyword audit across all `192` R1 fix reasons confirms that formal reviewers caught **substantive mathematical and economic defects**, not cosmetic nitpicks: `条件` (`113`), `原文` (`86`), `假设` (`51`), `前提` (`44`), explicit provenance marker language (`34`), `解读` (`20`), `起点` (`13`), `思路` (`2`). For example, `imbens2009recent_8_b/review-41.json` (R4) constructed an explicit counterexample exposing a missing left-continuity / no-atom condition, and `review-43.json` (R5) caught a wrong transformation direction and misstated target population distribution. **Adversarial formal review rigor and R3+ escalation (`C:5243–5267`, `K:237`) are strictly non-negotiable.**

---

## 3. Verified Bugs & Logical Inconsistencies Catalog

Every item below has been directly verified against exact source lines and live `27db3d1b` artifacts.

| # | Bug / Logical Inconsistency | Verified Evidence & Code Location | Provenance |
|---:|---|---|---|
| B1 | **Omnibus `worker-briefs.md` pointer leak:** Pointer briefs cite `references/worker-briefs.md#<role>`, but `read_file` ignores Markdown anchors, dumping all `426` lines (`37,526` bytes) into Turn 1 of **`652` workers** (`636` on Turn 1, carried across **`9,122`** subsequent planner calls). Launch templates also repeat the omnibus path. | `C:2252–2260, 2331–2335`; `W:1–426`; `K:46–52` | Ours (exposure expanded to `652`W by Astra) |
| B2 | **Windows `python` Store alias trap:** `462` failed commands across **`452/948` workers (`47.7%` of the swarm!)** hit `Python was not found` (`395` isolated failed turns; **`34.77M`** cache on immediately following turns). Both bare `python` and `py` resolve via WindowsApps; the working host interpreter is `C:\Users\chenx\AppData\Local\Python\bin\python3.exe` (`K:93`). | All `948` transcripts (`mr:166`, `mw:66`, `tc:55`, `mc:22`, `ms:35`, `br:16`, `msf:13`, `md:11`); `K:93` | Ours (R2 discovery; `python3.exe` path verified by Astra) |
| B3 | **Fill compiler actively strips required head skeleton (`结构`) and omits part skeletons:** `models-fill` creates all card skeletons (`R\model\compiler.rs:5718–5779`), instructs `mw` to preserve `**结构**`, `**主要结果**`, `**主要估计**`, and number lines verbatim (`8137–8156`), and then **`R\model\compiler.rs:8158–8163` explicitly removes `结构` (`set_section(..., "结构", "")`) and truncates the rest at 4,000 UTF-16 units** while omitting part skeletons (`writer_packet(..., false)`). Result: **`70/70` `mw` workers** ran `158` `get_card` commands + `731` shell commands (`101.48M` cache). | `R\model\compiler.rs:5718–5779, 5814–5828, 8137–8184`; `P\dsh-fill-instructions.zh.md:168–175` | Ours (`70/70` `get_card` discovery; exact `L8158–8163` stripping line found by Astra) |
| B4 | **All `195` missing `补出标记` close faults caused by empirical skeleton compiler dropping architect `supplied` provenance:** `P\model-architect-empirical.md:106–109` requires reconstructing missing estimating equations as `outcome = supplied`; `R\model\source_review.rs:133–155` validates it; **`R\model\empirical.rs:437–450` emits the equation without the canonical marker**; `P\dsh-fill-instructions.zh.md:99` forbids altering the script-written equation; `validate_job` (`compiler.rs:4834–4930`) skips marker checks; `close` (`7264, 7338–7344`) finally fails all `35/35` empirical models! Also `W:196` prints the invalid shorthand `（补：书中未写/略去）`. | `R\model\empirical.rs:437–450`; `R\model\source_review.rs:85–100, 133–155`; `R\model\compiler.rs:778–793, 834–852, 4834–4930, 7264`; `W:196` | Astra (root cause of all `195` empirical faults; Joint with our `validate_job` hoisting) |
| B5 | **Math term packets ship the `concept` (`牧首`) JSON example & clip defining equations:** `R\term_cards.rs:120, 1267–1274` emits the `concept` example for ALL term jobs, including math jobs (`abadie2010synthetic/term-cards/jobs/t001.md:136`). Plus `220` of `472` math term cards (`47%`) were written by `concept` workers (`43/58` workers promoted ≥1 row; max `23` in one worker). Result: `21` reads of `term_cards.rs` + `28` reads of `Z\term.rs` (`49` total), cross-book output peeking (`tc-10`), and `572` `sections/` reads. Furthermore, `R\term_cards.rs:2104–2116, 2278–2287` classifies on 240-char clipped snippets, dropping defining formulas past the clip boundary. | `R\term_cards.rs:120, 1267–1274, 2093–2116, 2273–2319`; `Z\term.rs:373–493`; `P\term-steps.ps1:206–220` | Joint (ours: missing math example; Astra: `220` promoted rows + pre-clip classification bug) |
| B6 | **Advisory `T4` flood in `term-cards precheck`:** `R\term_cards.rs:2984–2996` prints every approximate LaTeX symbol scan line individually even when `T4` is advisory (`Z\policy.rs:21, 265–270`), producing **`4,177` `T4` lines** across `107` term workers (`205` outputs had `T4` advice with `faults: 0`). | `Z\term.rs:1092–1094`; `Z\policy.rs:21, 265–270, 1454–1456`; `R\term_cards.rs:2984–2996` | Ours (R2 discovery; full `4,177`-line audit + blocking-config preservation by Astra) |
| B7 | **Empirical R1 `job-eNN.md` omits card bodies & unresolved-title `open: 0` quality bug:** `R\model\compiler.rs:3122–3139` forces `214` `get_card` cmds and `72` `output.txt` spills (`88.41M` cache, `77.6k`/card). Worse, `P\dsh-empirical-review-instructions.zh.md:20, 42` forbids editing titles while `R\model\compiler.rs:6609–6630` blocks `open > 0`, causing two real receipts (`thaler1985mental/.../job-e03.json`, `brynjolfsson2023generative/.../job-e18.json`) to report `open: 0` while acknowledging misleading titles in free text — and both titles were also copied into their model heads (`compiler.rs:4239–4252, 7447–7453`; `empirical.rs:586–603`). | `R\model\compiler.rs:3122–3139, 4239–4252, 6609–6630, 7447–7453`; `R\model\empirical.rs:586–603`; `P\dsh-empirical-review-instructions.zh.md:20, 42` | Joint (ours: missing bodies + direct title edit; Astra: `open: 0` quality defect + model-head title duplication) |
| B8 | **`msf` discards live cards it already fetched AND emits an invalid validation command:** `C:4340–4396` fetches live cards to triage `settings-after-fill.json`, then throws the bodies away. Worse, all `32` `msf` model specs in `S\step3_settings_fill_bundles\msf-*.json` emitted `zt-digest model -Step validate -Dir "<dir>" -Kind fill`, which `R\model\compiler.rs:894–916, 1017–1022` rejects (requires `-Plan` or `-Job`). Result: `26.2` calls/worker (`24.52M` cache). | `C:4340–4396`; `R\model\compiler.rs:894–916, 1017–1022, 4417–4421` | Joint (ours: missing bodies/CLI syntax; Astra: live-card double-fetch + invalid `-Dir -Kind fill` template) |
| B9 | **Bridge `P2.12` unbounded body inlining & re-emission marker fragility:** `R\bridge.rs:833–888` inlines full verbatim bodies of `64` median distinct candidates (`22.75 MB` across `93` pkts; `med 217 KB`, `max 785 KB`, `91/93 > 46 KB`). Also `R\bridge.rs:817–827` checks a single legacy prompt string for re-emission, risking stale oversized packets on resume. | `R\bridge.rs:817–827, 833–888, 1054, 1531–1532` | Joint (ours: `217–785 KB` bloat; Astra: `64` median candidates, `+51%` size confound, `8.38%` rank-by-rank acceptance, re-emission check) |
| B10 | **Cited-card weak-match `±2`-line bilingual explosion:** `R\cited.rs:484–515` keeps up to `60` hits (filling capacity with weak surname-only hits even when strong matches exist), and `R\cited_cards.rs:409–431` expands every hit to full `±2`-line bilingual paragraphs (`95` selected pkts = `7.60 MB`, `63/95 > 46 KB`). | `R\cited.rs:75–83, 484–515`; `R\cited_cards.rs:409–438, 772–794` | Joint (ours: window bloat; Astra: exact `95`-file denominator & weak-fill ranking diagnosis) |
| B11 | **Digest prompt self-sabotage (`relation_kind` omission + PowerShell loops):** `P\dsh-model-fragments.zh.md:15` omits `VALID_RELATION_KINDS` (`R\model_map.rs:35–44, 157–164` → `36` invalid-kind failures, `15` `model_map.rs` reads), and `P\dsh-digest-base.zh.md:22–25` instructs PowerShell `Get-Content` loops (`183` runs) instead of embedding section-local line labels directly in `prompt.md`. | `R\model_map.rs:35–44, 157–164`; `P\dsh-model-fragments.zh.md:15`; `P\dsh-digest-base.zh.md:22–25`; `R\prepare.rs:477–481` | Ours (verified by Astra) |
| B12 | **Generic byte-counting bug & internal architect packet bypass:** `C:2066–2074` sums only `job["files"]` (which is **empty** for architect jobs and misses `fallback`, `then`, `context.md`, `tables.json`, and `images`), and `C:2147–2159` + `_pack_architect_packets` (`C:4150–4171`, default `16` models) let `ma-3` run **`15` models** in one worker (`284k` ctx) despite outer `max_targets = 12`, while empirical `ma-8..11` hit `387k` ctx / `11.32M` cache. | `C:2052–2074, 2147–2159, 4150–4171, 4291–4324, 7974` | Astra (confirmed on disk) |
| B13 | **Four secondary contract/documentation inconsistencies:** (a) `P\model-architect-empirical.md:106` forbids `no_equation` whereas `R\model\empirical.rs:128–146` permits it on baselines; (b) `C:1205–1211` hardcodes Hydrogen as figure-explain `made_by` (`R\figure_explain.rs:294–305, 328–339`) even when running Helium; (c) `P\dsh-brief-instructions.zh.md:11` & `dsh-empirical-brief-instructions.zh.md:11` omit an executable `search_cards` example (`178` PS cmds in `mb`); (d) `docs/agents/zt-econ-digest-swarm-job-map.md:137` is stale relative to `C:7021–7032, 7060–7072` (Step 6 cleanup fall-through) and `K:107` disagrees with `C:1234–1239` (`fig` `4×` vs `1×`). | Listed exact files & lines | Astra (with our `mb` `178`-cmd telemetry) |

---

## 4. Context-to-Task Matching Redesign (Phase 3A)

Phase 3A follows one design rule: **deliver the exact, bounded evidence, schema, and command contract each worker needs on Turn 1, and never make a worker run shell discovery to recover facts the compiler already holds.**

### 4.1 Global Worker & Environment Hygiene

- **`P3.4` — Role-Specific Worker Briefs from Single Source of Truth (`C:2252–2260, 2331–2335`, `W`, `K:46–52`):** Keep `W` (`references/worker-briefs.md`) as the single authoritative document (never fork 15 manually maintained files). At bundle/spec generation time, extract only (1) common invariants (`W:5–10`), (2) applicable dispatch rules (`W:16–20`), and (3) the single target `#<role>` section (and only the applicable formal/empirical branch where distinct), embedding it directly in each worker's `scratch/*_spec.json`. **Update all coordinator launch templates** so zero launch messages point workers to the omnibus `worker-briefs.md` path (`652` workers affected). Preserve every read-only/direct-write rule, `SELF-CHECK`, independence rule, and non-publication constraint.
- **`P3.19` — Windows Python Alias Guard (`W:5–10`):** Add one exact sentence to the shared invariant (automatically propagated into every role-specific spec):
  > *On this Windows host, do not invoke bare `python` or `py`. Prefer native file tools, Node, or PowerShell. When Python is necessary, invoke `C:\Users\chenx\AppData\Local\Python\bin\python3.exe` explicitly.*

### 4.2 Step 3c Models — Protecting Quality While Cutting Waste (Top Priority)

Step 3c accounts for **45.3% of all Helium cache (`481.88M`)**. The primary driver of waste is **cross-stage information loss** between Architect → Fill/Derive → Settings → Review → Close, NOT overly strict reviewing.

| ID | Stage | Exact Context-to-Task Fix | Quality Invariant Preserved |
|---|---|---|---|
| **`P3.18`** | `mw` (`101.48M`, `70/70` `get_card`) | **Inline exact fill skeletons (`R\model\compiler.rs:8137–8184`):** Stop stripping `**结构**` and truncating head text at 4,000 UTF-16 units. For every assigned card (head + parts), embed Title, Facet, exact compiler-generated skeleton body (including protected `**结构**`, `**目标对象与标签**`, `**主要结果**`, `**主要估计**`, number lines, and `**起点**` links), writing obligation, source span, and applicable `source-review.json` decision. Remove redundant duplicates inside `job-fNN.md`. **Resume safety (`compiler.rs:5266–5276`):** initial dispatch embeds newly committed skeletons; replayed/interrupted dispatch refreshes from live archive bodies so a resumed worker never overwrites partial prose with a stale skeleton. | Zero loss of compiler-owned sections; zero stale overwrites on resume. |
| **`P3.6`** | `empirical.rs` + `mw`/`md` `CHECK:` (`195` missing + `35` malformed close faults) | **Render known empirical provenance at skeleton generation (`R\model\empirical.rs:437–450`) & hoist marker checks into `validate_job` (`R\model\compiler.rs:4834–4930`):** When accepted `source-review.json` marks an empirical specification equation as `outcome = supplied`, emit the canonical marker (`（补：书中未写）` / `（补：书中略去）`) adjacent to the equation (outside `$$...$$`) at build time. For non-skeleton supplied mathematical steps, pass the architect's `outcome` and `note` to the writer so the writer places the marker on the exact supplied sentence. Reuse `R\model\source_review.rs:85–100` (`markers_ok`, `supplied_marked`) inside `validate_job` for assigned, completed, owned cards (exempting unwritten future derivations). Fix invalid shorthand `（补：书中未写/略去）` at `W:196`. | Eliminates `35/35` empirical model close failures before close without regex-gaming prose. |
| **`P3.7`** | `mw`/`md` `CHECK:` (`115` `cite:` close faults) | **Supply named-assumption address table & check resolvable citations early:** Emit a compact `label → [[address]]` map for the model's already-allocated assumptions in `setting.md` / `job-*.md`, and reuse `Z\post_digest\settings.rs:1327–1353` in `validate_job` for named assumptions whose target addresses exist; defer unresolved cross-card references to `--settings` / `close`. | Prevents wrong/missing assumption links early without duplicating the full settings audit. |
| **`P3.16`** | Formal `mw`/`md`/`ms` (`71.9%` true R1 non-OK rate) | **Replace generic VM5 reminders with model-specific proof obligations (`compiler.rs:4472–4547, 4894–4928, 6062–6103, 7716–7758`; `formal.rs:1296+`):** For every formal result/argument/derivation/repair card, explicitly attach from the already-accepted `plan.json` + `source-review.json` + `inventory.json`: exact claim & scope, required named hypotheses & their addresses, source theorem/equation & qualifiers, exact `from`/`to` & premise bodies, domain/parameter restrictions, and justification status (`proved`/`supplied`/`heuristic`/`external`). Keep cognitive checks (sufficiency, equivalence, boundary/singular cases, counterexamples, logical force) strictly in independent fresh-context adversarial reviewers (`R1–R6` + `C:5243–5267` escalation untouched). | Directly targets the `113` `条件` / `86` `原文` / `51` `假设` R1 defect classes while preserving 100% of independent review rigor. |
| **`P3.9`** | `msf` (`24.52M`, `26.2` calls/W) | **Generate native `settings-after-fill.md` from live cards already fetched at `C:4355–4365`:** Include immediate faults only (keep deferred faults in JSON for coordinator), writable `ALLOW` addresses, current live bodies of `repair_targets`, minimal read-only supporting context, exact `zt-digest call - -Allow <ALLOW>` `edit_card` template, exact `zt-check --model <M> --settings` recheck, and the valid compiler-generated `-Job` validation command (`compiler.rs:4417–4421` — deleting the broken `-Dir ... -Kind fill` template). | Eliminates 10–12 turns of CLI discovery and double card reads per worker; preserves `C:4399–4413` gating. |
| **`P3.5`** | `mre` R1 (`88.41M`, `214` `get_card`, `72` spills) | **Compile self-contained R1 empirical review packet (`R\model\compiler.rs:3122–3139, 4311–4382, 5997, 6085–6103`):** Mirror `R1_formal` by embedding assigned card titles, facets, and current authored bodies alongside `ALLOW`, relevant variable definitions/specification, table cells/headings/notes/units, source spans with original line numbers, exact `edit_card` JSON envelope, address-scoped `zt-check` command (`P\dsh-empirical-review-instructions.zh.md:20–22`, never `-Step validate -Job e*`), and receipt schema. **Resume safety:** interrupted/replayed packets and changed reviews (`--changed`) must refresh from live cards, never stale snapshots. | Cuts `mre` discovery turns and spills while preserving direct-write accuracy across `604` real corrections. |
| **`P3.17`** | `mre` Title Defects (`thaler1985mental`, `brynjolfsson2023generative`) | **Permit evidence-supported empirical title edits + compiler-side head synchronization:** Update `P\dsh-empirical-review-instructions.zh.md:20, 42` so `mre` may edit `title` within `ALLOW` strictly to correct factual errors, unsupported causal/significance/exclusion wording, or unit/direction mismatches (preserving facet, topic, protected number lines, and links, logged in `notes`). In `R\model\compiler.rs` close path (before `snapshot_structures()` at `7250–7257`), synchronize live part titles into compiler-owned `**结构**` (`4239–4252, 7447–7453`) and `**主要估计**` (`empirical.rs:586–603`) slots without mutating `plan.json` or granting workers write access to the model head. **Keep `open > 0` mandatory** for truly out-of-scope defects (OCR/script-written number mismatches, missing cards/sources, structural/facet changes). | Closes the verified `open: 0` silent-title-defect quality gap with zero extra review rounds and full model-head consistency. |
| **`P3.8`** | `mc` Close Repair (`46.59M`, `follow-*.md` up to `192.8 KB`) | **Fault-kind-scoped follow-up packets (`R\model\compiler.rs:437–500, 7716–7758`):** Emit only the context required by the packet's actual structured fault kinds: malformed marker → target body + permitted literals; missing marker → target body + `source-review` note + equation/source; `cite:` → target line + named assumption & address; `first:` → affected body + notation rows + first-use destination; `unused:` → notation row + usage evidence; mathematical/empirical defect → full proof, dependencies, original expressions, and source. Preserve `compiler.rs:7200–7247` substantive rereview propagation untouched. | Shrinks routine `follow-*.md` by 60–80% while keeping 100% of substantive proof context. |

### 4.3 Non-Model Heavy Sinks (`tc`, `dg`, `br`, `cc`, `mb`, and Deterministic Cleanups)

- **`P3.1` + `P3.2` + `P3.3` + `P3.21` + `P3.22` — Term Cards (`tc`, #1 sink at `239.94M` cache):**
  1. **`P3.1`:** Add a compact, mathematically sound, **parser-and-precheck-tested math term JSON example** (outer `{"terms":[...]}` envelope + `hypotheses[]`, `definition{formula, reading[]}`, `symbols[]`, `equivalent_forms[]`, `derivations[]{claim, steps[], result}`, `limits[]`, `example[]`, `intuition[]`) to `P\dsh-term-card-instructions.zh.md` / `R\term_cards.rs:1267–1274` (replacing the concept-only `牧首` sample on math packets and covering promoted concept rows).
  2. **`P3.2`:** For math candidates, emit the defining equation, immediately associated assumptions, display block, and key derivation span (deduplicated, with exact `sections/sNN.md:from-to` pointers when exceeding budget).
  3. **`P3.3`:** Remove `dsh-term-review-instructions.zh.md` from unconditional `P\term-steps.ps1:206–220` initial files; load it once conditionally only when a worker handles or promotes math rows (`W:276–279`).
  4. **`P3.21`:** In `R\term_cards.rs:2984–2996`, compact advisory `T4` warnings to one summary line per term (`t004/r017 T4 (advisory) 8 possible unlisted symbols: ...`) while preserving all blocking lines, detailed audit objects, and blocking severity when `Z\policy.rs:1454–1456` configures `T4` as blocking.
  5. **`P3.22`:** In `R\term_cards.rs:2104–2116, 2278–2287`, evaluate defining-equation evidence on the **complete defining statement before 240-char presentation clipping** (including an adjacent display equation belonging to that definition), while **preserving `R0316`'s distinction** between formal symbol tables (triggers `math`) and terminology tables (naming context only) and **rejecting frequency-based `formula_candidates >= 2` forcing** (which empirically mis-forces `242` conceptual terms like `心理账户`, `替代效应`, `生产率效应` into fake math!).
- **`P3.10` — Bridge Compact Frozen Projection (`br`, `62.46M` cache):**
  - Keep `-Candidates 5` and `-MaxSources 60` (rank-by-rank audit proved ranks `4–5` produced `141` verified bridges and term-only produced `93` of `569` verified bridges; overall verified rate `8.38%` over `6,787` pairs).
  - Deduplicate candidate metadata once per packet with local indices in source-to-candidate lists (`R\bridge.rs:856–885`).
  - Render **role-aware structured candidate digests** (~`600–900` chars targeting claim, thesis, results, and decisive conditions while stripping lengthy algebraic step chains and raw table grids — bringing median packet size from `217 KB` down to `~90–103 KiB` before metadata compression).
  - Attach exact frozen-evidence locators for genuinely unresolved conditions (supporting grouped lookup), **never requiring a mandatory secondary read solely because a bridge is proposed**. Update `R\bridge.rs:817–827` re-emission detection so resumed runs refresh old oversized packets cleanly, while keeping `plan.json` and endpoint fingerprints 100% unchanged.
- **`P3.11` — Cited Cards Ranked & Compact Windows (`cc`, `47.28M` cache):**
  - Render strong matches first (`R\cited.rs:75–83, 484–515`), showing weak surname-only matches only when strong matches are absent or ambiguous.
  - Show `4–6` compact sentence-centered excerpts per work with original line numbers, and emit all remaining matches as a compact overflow index (line number + match tier) for targeted inspection on ambiguity/multi-use. Preserve C3 evidence checks (`R\cited_cards.rs:772–794`); do not impose a universal year filter (breaks numbered citations) or blindly drop a language.
- **`P3.12` + `P3.13` — Digest Contract & Native Coordinates (`dg`, `88.37M` cache):**
  - Publish the exact 8-value `VALID_RELATION_KINDS` enum (`rests-on`, `illustrates`, `contrasts`, `relaxes`, `corresponds`, `objects`, `specializes`, `refers`) + one valid `note_bindings` example in `P\dsh-model-fragments.zh.md:15`.
  - Emit section-local line labels directly in `prompt.md` and remove the PowerShell `Get-Content` loop instruction (`P\dsh-digest-base.zh.md:22–25`), preserving `R\ledger.rs:10288–10298, 10361` input hash binding.
  - Load static boilerplate instructions once per `dg` worker bucket while keeping book-specific metadata, `terms.md`, `earlier-context.md`, and anchors per group.
- **Deterministic Contract Cleanups:** Unify empirical equation requirement (`P\model-architect-empirical.md:106` vs `R\model\empirical.rs:128–146`, confirming any non-econ compiler callers first); fix hardcoded Hydrogen `made_by` in figure-explain (`C:1205–1211`); add an executable `search_cards` command to `P\dsh-brief-instructions.zh.md:11` and `dsh-empirical-brief-instructions.zh.md:11`; update stale Step 6 / `fig` notes in `docs/agents/zt-econ-digest-swarm-job-map.md` and `K:107`; report round-specific R1 vs R2+ formal review denominators cleanly in telemetry.

---

## 5. Vertical (`VM`) × Horizontal (`LE`) Analysis & Bounded Helium Widening (Phase 3B)

Using the taxonomy of `docs/digest-swarm-2d-optimization-proposal.md`:
- **Vertical Merging (`VM`):** Collapsing sequential stages/checks for the same literature unit to eliminate cold starts and cross-stage handoffs.
- **Horizontal Expansion (`LE`):** Packing multiple independent same-role packets (same-book or cross-book) into one stateless or checkpointed Helium worker to amortize startup and instruction cache.

### 5.1 Why Unbounded Widening Backfires on Helium (Live Evidence)

One uncontrolled run does not prove a single universal Helium cutoff, yet `27db3d1b` provides clear operational guardrails:
1. **Context overload zones:** `ma-8..11` (empirical architect `4×`, `5–12` models) reached `232k–387k` peak context and burned `3.70–11.32M` cache (`34–63` calls); `ma-3` (15-model formal singleton) hit `284k` context; `br 4×` hit `428k` peak context.
2. **Confounded naive scaling:** In `br`, `4×` packets averaged `262 KB` vs `173 KB` at `1×` (`+51%` larger packets); in `dg`, `2`-group and `3`-group buckets carried similar total file weight (`C:1790–1808` greedy weight packing). Widening must therefore be **measured by actual input bytes + target count, never packet count alone**.
3. **Operating discipline:** Target observed peak context `< ~200k`, investigate repeated excursions `> 250k`, and inspect heavy individual packets before assuming bundle count is the sole cause.

### 5.2 Fixing Actual Input Accounting & Architect Internal Limits (`P3.14`)

Before widening any stage, fix two structural bugs in `C`:
1. **Actual-input byte counter (`C:2046–2074`):** Count selected primary files (`fallback` when chosen), continuation (`then`) files, indirectly referenced mandatory context (`context.md`, `tables.json`, `inventory.json`), nested architect inputs (`batches[].models[]`), inline skeletons/bodies, and deduplicated shared instructions (counted once per bundle). Track image count as a separate constraint (`fig`).
2. **Internal architect cap (`C:4150–4171`):** Enforce the model-count cap (`8` formal/concept, `4` empirical) and input budget **inside `_pack_architect_packets`** before outer bundling so oversized jobs cannot bypass caps through the singleton path (`C:2147–2159`).

### 5.3 Three Standard Helium Input Budgets & Converged Widening Table (`P3.15`)

Rather than maintaining ten arbitrary stage-specific byte limits, Phase 3B uses **three standard input-budget constants**:

| Budget Tier | Input Cap | Intended Workload |
|---|---:|---|
| **`S`** | **96 KiB** | Compact judgment, briefs, figure-explain (`+16` images cap), and scoped settings repairs |
| **`M`** | **160 KiB** | Heavy authoring, empirical verification, narrow empirical architect, and compacted Bridge packets |
| **`L`** | **240 KiB** | Broad structural reading, formal architect planning, and Link verification |

Only changed or benchmarked stages receive updated bounds (all unchanged lean stages — `te`, `cl`, `mm`, `cb`/`cn`, `cc`, `tc-concept`, formal `mr`, changed `mre`, `org→sk`, `ph`, `pi`, `pd` — keep their existing scopes):

| Stage | Max Bundle | Max Targets | Budget | Cross-Book? | Replay on `27db3d1b` / Rationale |
|---|---:|---|---:|---|---|
| `fig` | 2 | 16 images | `S` | Yes (pilot) | `40 → 20` W (`-20`); `maxCtx = 81k` at `1×` |
| `mb` formal | 4 | 4 models | `S` | Yes | `17 → 10` W (`-7`); `n=1` `1,080k` → `n=4` `333k` (`maxCtx = 188k`) |
| `mb` empirical | 3 | 3 models | `S` | Yes | `20 → 12` W (`-8`) |
| `ma` formal/concept | 4 | **8 models** (internal + outer) | `L` | Existing exclusivity | Blocks `15`-model `ma-3` bypass (`284k` ctx) |
| `ma` empirical | **2** | **4 models** (internal + outer) | `M` | Existing exclusivity | **Narrowed** to fix `387k` ctx / `11.32M` cache overload on `ma-8..11` |
| `mw` formal | 2 | 60 parts | `M` | Eligible pilot | `24 → 22` W (`-2`); primary win is `P3.18` skeleton inlining |
| `mw` concept | 3 | 16 parts | `M` | Existing | `11 → 7` W (`-4`, `maxCtx = 70k`) |
| `mw` empirical | 1 | 1 model | Solo | No | `35` W (`50.22M`); primary win is `P3.18` skeletons + `P3.6` provenance |
| `msf` | 3 | 12 writable cards | `S` | Eligible | Paired with `P3.9` native packet |
| `md` | 3 | 12 derivation cards | `M` | Eligible pilot | `15 → 11` W (`-4`) |
| **`mre` R1 empirical** | **2** | **24 cards** (`2 × ≤12`) | **`M`** | **Keep book + chapter** | **Actual body-size replay: `115 → 63` W (`-52`, `p50` projected peak `~140k`, `max ~170k`)**; preserves internal `≤12`-card packets & separate `ALLOW` scopes; promote to default only if combined worker+coordinator cost/card drops |
| `tc` math | 4 | 8 rows | `M` | Defer until post-`P3.1` | `49 → 47` W; primary win is Phase 3A schema/evidence/T4 fixes |
| `br` | **2** | 24 sources | `M` | No initially | **Narrowed** from `4×` until compacted projection (`P3.10`) is benchmarked |
| `ef` / `fg` | 4 | 4 native jobs | `S` | Yes (pilot) | `ef`: `19 → 7` (`-12`); `fg`: `21 → 10` (`-11`) |
| `lc` | 3 | 3 native jobs | `L` | Yes (pilot) | `maxCtx = 153k`, `1` `get_card` total |

**Cross-book mechanical invariants (mandatory for every cross-book bundle):** identical `ZT_CONFIG_DIR` pin (`C:930–933, 7386–7391`); compound `book:id` packet identity (`C:2046–2063, 2171–2188`); **separate per-packet `ALLOW` files** (never union write permissions, `R\calls.rs:25–27, 62–84`); native lock/claim checks (`compiler.rs:1299–1382`); same-book architect wave exclusivity (`C:2200–2208, 4318–4324`); immutable `plan_hash` (`compiler.rs:5380–5402`); and fresh independent reviewer isolation on all changed claims.

### 5.4 Vertical Merge (`VM`) Decisions — What to Merge vs. Never Merge

| Candidate Vertical Merge | Decision | Rationale |
|---|---|---|
| Known `supplied` provenance → empirical skeleton generation (`P3.6`) | **Approve** | Deterministic compiler fact already validated in `source-review.json`; zero extra lifecycle. |
| Scoped marker + resolvable `cite:` checks → writer `CHECK:` (`P3.6`, `P3.7`) | **Approve** | Reuses exact final predicates while writer context is warm. |
| Evidence-supported empirical title fix + close-time head sync (`P3.17`) | **Approve** | Reuses existing `ALLOW` scope and close pass; eliminates silent `open: 0` defects without extra rounds. |
| `org → sk` warm handoff (`VM4`) | **Preserve** | Proven `5.03M` total across 20 books with clean publication gate. |
| Fold `msf` fully into `mw` | **Reject** | Global first-use / variable-coverage faults only become observable after sibling fill work finishes. |
| Fold `te` + `tm` or `te` + `cl` | **Reject** | Violates fresh-context merge discipline (`W:20, 86`) and `K:125–130` isolation; `te` costs only `7.54M` total. |
| Fold `mb` + `ma`, `ma` + `mw`, or `mw` + `md` | **Reject** | Erodes planning/ownership checks (`mb`+`ma`), causes silent plan drift (`ma`+`mw`), or breaks premise-body dependencies (`mw`+`md`). |
| Fold writer + formal reviewer, or formal reviewer + repair writer | **Absolute Reject** | Destroys adversarial mathematical independence (`71.9%` real R1 defect detection proves its value). |

### 5.5 Coordinator Overhead & Context Discipline (`P3.20`)

The coordinator consumed **`456.58M` cache (`22.83M`/paper — 30% of the gross gauge)** across `1,668` turns (`p50 = 273k`, `p90 = 462k`, `max = 511.9k`, `3` auto-compactions near `510k`, `216` `read_board → swarm_wait` pairs = `107.15M` cache).

- **Adopt immediately:** batch retirement (`swarm(kill)`), slot refill (`swarm(add)`), and `swarm_wait` in the same planner turn whenever dependencies permit; read all newly available board messages in one call; keep command summaries compact with full details in scratch; never issue speculative `swarm_wait` before inspecting an unread board sequence (which may hold a blocker or fault).
- **Benchmark carefully (do NOT hardcode 5-paper splits as permanent policy yet):** Astra's segment replay proved two crucial constraints: (1) `27db3d1b` already experienced **4 context segments** (`~442k` growth each), so 4 five-paper sessions yield `~21.5M`/p (near the observed `22.83M`) unless effective resets reach **8–10 segments** (`~11–13M`/p); and (2) splitting into independent 5-paper runs would forfeit **`60` verified cross-partition Bridge links** (`48` at 6-paper partitions) because early partitions cannot see later uncommitted papers (`K:64, 298–302`). Therefore, keep **one logical batch and one all-book Bridge barrier**, and benchmark stage-boundary coordinator compaction or fresh coordinator continuation (resuming the same logical batch from scratch/staging artifacts) rather than independent sub-batch Bridge finalization.

---

## 6. Mutual-Critique & Refutation Record (Antigravity ↔ Astra)

Per the user's requirement to check each other's blind spots and explicitly refute any over-design or over-defending:

### 6.1 Verified Astra Catches Adopted by Us
1. **True R1 formal non-OK rate (`71.9%`, `197/274`):** Caught that our `40.3%` (`292/724`) pooled multi-round occurrences.
2. **Exact root cause of all `195` missing `补出标记` faults:** Traced 100% of them to `R\model\empirical.rs:437–450` dropping architect `supplied` provenance on empirical specifications.
3. **Reconciled stage totals (`mw = 101.48M`, `cb = 49.56M`, `mb = 45.81M`, `md = 12.85M` / `15`W, `te = 7.54M` / `45`W)** and **`652`-worker** omnibus brief exposure.
4. **Silent `open: 0` empirical title quality bug** (`thaler1985mental/job-e03.json`, `brynjolfsson2023generative/job-e18.json`) and **head-title duplication** (`compiler.rs:4239–4252, 7447–7453`; `empirical.rs:586–603`).
5. **Broken `msf` `-Dir ... -Kind fill` template** in all `32` models, **generic byte-counting bug (`C:2066–2074`)**, **internal `16`-model architect bypass (`ma-3`)**, **`220` math rows written by `concept` workers**, and **preserving `R0316`** (proving `formula_candidates >= 2` would falsely force `242` conceptual terms into fake math) plus **preserving the all-book Bridge barrier** (`60` cross-partition bridges at stake).
6. **Exact line `R\model\compiler.rs:8158–8163`** showing active `结构` stripping, and verifying host interpreter `C:\Users\chenx\AppData\Local\Python\bin\python3.exe` (rejecting bare `py`).

### 6.2 Verified Round-2 Catches We Surfaced
1. **`70/70` `mw` workers calling `get_card`** (`158` cmds, `731` shell cmds, `101.48M` cache) due to withheld skeletons (`P3.18`).
2. **`462` `'Python was not found'` alias failures across `452/948` workers (`47.7%`)** (`34.77M` immediate follow-up turn cache, `P3.19`).
3. **Coordinator `511.9k` auto-compaction ceiling** and `216` `read_board → swarm_wait` pairs (`107.15M` cache, `P3.20`).
4. **Advisory `T4` flood** (`4,177` lines across `107` term workers, `205` clean `faults: 0` runs with `T4` noise, `P3.21`).

### 6.3 Our Five Explicit Refutations of Astra Over-Design / Over-Defending (and Converged Resolution)

| # | Astra Round 1 Proposal | Our Refutation | Converged Resolution |
|---:|---|---|---|
| R1 | `mre` R1 capped at `2× / 16 cards` (`115 → 98` W) | **Logical inconsistency:** `82/115` (`71%`) of `mre` packets already have `12` cards (`12 + 12 = 24 > 16`), leaving the main 12+12 population unbundled despite actual body-inclusive packets averaging only `27.6 KiB` (`max 88.5 KiB`). | **Accepted by Astra:** Pilot **`2× / 24 cards / M (160 KiB)`**, book+chapter scoped (`115 → 63` W, projected `p50 ~140k`, `max ~170k`), keeping internal `≤12`-card packets and disjoint `ALLOW` files. Promote only if net worker+coordinator cost/card improves. |
| R2 | Bridge `P3.10` mandatory full frozen-body secondary lookup for every proposed bridge (`569` bridges) + ambiguous candidates | **Over-design & token-negative risk:** Forcing secondary reads into multi-MB `plan.json` for every accepted proposal adds 6–12 turns (`1–2M` cache/W), erasing compaction gains. | **Accepted by Astra:** Mandatory lookup for proposed bridges **withdrawn**. Use single-pass role-aware structured digests (`~600–900` chars, median `~90–103 KiB`) with optional grouped frozen-locator fallback **only** when a decisive condition is truncated/unresolved. |
| R3 | Empirical title defects forced to `open > 0` → coordinator recovery → separate edit → fresh rereview (`P3.17`) | **Over-defending:** `mre` already holds `ALLOW` write authority on those cards and edits the identical causal/significance verbs in `body`; `R\ledger.rs:16815–16829` does not lock part titles to `plan.json`. | **Accepted by Astra with essential amendment:** Allow `mre` to fix evidence-supported factual/hedging title errors directly within `ALLOW`, **plus** compiler-side synchronization of `**结构**` and `**主要估计**` in the model head during `close` (`compiler.rs:7250–7257`). Keep `open > 0` strictly for OCR/script-number, missing-card, or structural/facet defects. |
| R4 | `§5.2` table with **10 distinct unbenchmarked byte ceilings** (`64..320 KiB`) across 37 rows | **Over-parameterization:** Ten arbitrary thresholds invite maintenance drift without statistical backing. | **Accepted without reservation:** Replaced by **3 standard input budgets (`S = 96 KiB`, `M = 160 KiB`, `L = 240 KiB`)**, attached only to changed/benchmarked stages. |
| R5 | 7-paper full-digest live acceptance gate (`~500M+` tokens) | **Over-heavy verification:** Redundant full digests waste budget when deterministic tests + stratified sampling cover all 10 failure classes. | **Accepted by Astra:** **16 deterministic unit/integration tests** + **3-paper stratified copied-box pilot** (`thaler1985mental`, `abadie2010synthetic`, `imbens2009recent`) + retained fixtures from `chernozhukov2018double` and `brynjolfsson2023generative` (plus optional matched empirical-only replay if `2×24` economics need more packets). |

---

## 7. Quantified Token-Per-Paper Gauge Projection

### 7.1 Isolated Batch Cache Opportunities (Before Overlap Discount)

| Optimization Group | Isolated 20-Paper Cache Opportunity |
|---|---:|
| Role-specific worker briefs (`P3.4`) | 35–60M |
| Windows `python` alias fix (`P3.19`) | 22–35M |
| Fill skeleton inlining (`P3.18`) | 12–23M |
| Math term schema, defining evidence & compact `T4` (`P3.1`–`P3.3`, `P3.21`, `P3.22`) | 18–38M |
| Bridge & cited-card evidence compaction (`P3.10`, `P3.11`) | 12–30M |
| Empirical R1 bodies & native `msf` packet (`P3.5`, `P3.9`) | 10–23M |
| Empirical provenance & early close-fault prevention (`P3.6`–`P3.8`) | 10–22M |
| Digest relation enum, source coordinates & shared instructions (`P3.12`, `P3.13`) | 8–18M |

Because improvements overlap (e.g., removing a skeleton `get_card` simultaneously removes a failed `python` command, a spill read, and 3 replays of the omnibus brief), the joint projection below applies a strict overlap discount.

### 7.2 Consolidated Per-Paper Savings & Resulting Gauge (`M tokens / paper`)

| Phase | Component | Cache Saved | Uncached In Saved | Output Saved |
|---|---|---:|---:|---:|
| **Phase 3A** | Helium workers | 4.50–8.00 | 0.30–0.65 | 0.020–0.060 |
| **Phase 3A** | Coordinator | 0.30–0.90 | 0.01–0.03 | 0.001–0.004 |
| **Phase 3B** | Helium widening *(intentional negative lower bound for carryover risk)* | −0.50–1.20 | 0.05–0.16 | 0.000–0.020 |
| **Phase 3B** | Coordinator choreography & fewer retirements | 0.80–2.30 | 0.01–0.04 | 0.001–0.004 |
| **Combined Phase 3A + 3B** | **All roles** (`mm` held constant) | **5.10–12.40** | **0.37–0.88** | **0.022–0.088** |

| Gauge Metric | `27db3d1b` Baseline | Converged Phase 3 Target | Coordinator-Compaction Stretch |
|---|---:|---:|---:|
| Cache read / paper | 76.43M | **64.03–71.33M** | ~56–62M |
| Uncached input / paper | 6.10M | **5.22–5.73M** | ~5.1–5.6M |
| Output / paper | 1.283M | **1.195–1.261M** | ~1.20–1.26M |
| **Gross tokens / paper** | **83.82M** | **70.45–78.32M** *(central ~73–76M)* | **~63–69M** *(benchmark-gated)* |
| **Workers / 20 papers** | 948 | **~800–870** *(~120 direct replay cuts offset by tighter `ma`/`br`)* | ~780–850 |

---

## 8. Phased Implementation Blueprint & Explicit Non-Goals

### 8.1 Execution Order

1. **Phase 3A — Context Fidelity & Verified Bug Fixes (ship first, zero widening risk):**
   - Telemetry denominator fix (`R1` vs `R2+` formal non-OK, manifest-joined stage totals).
   - `P3.4` + `P3.19`: Role-specific briefs from `W` + remove omnibus launch paths + Windows `python3.exe` invariant.
   - `P3.6` + `P3.7` + `P3.16` + `P3.17` + `P3.18` + `P3.8` + `P3.9` + `P3.5`: Step 3c compiler-to-worker fidelity package (empirical skeleton provenance, writer `validate_job` marker+cite checks, formal proof obligations, empirical title edit + close-time head sync, full fill skeletons with resume safety, fault-scoped `follow-*.md`, native `msf` packet without invalid `-Dir -Kind fill`, inline empirical R1 bodies with resume safety).
   - `P3.1` + `P3.2` + `P3.3` + `P3.21` + `P3.22`: Term-cards parser-tested math JSON example, defining-equation evidence, conditional review loading, compact advisory `T4`, pre-clip classification preserving `R0316`.
   - `P3.12` + `P3.13` + `P3.10` + `P3.11`: Digest relation enum + native line coordinates + once-per-bucket static instructions; Bridge compact frozen projection; Cited-card ranked compact windows; deterministic doc/contract cleanups (`no_equation`, figure `made_by`, `mb` `search_cards` example, stale job-map notes).
2. **Phase 3B — Bounded Helium Widening & Coordinator Compression (after Phase 3A passes acceptance):**
   - `P3.14`: Actual-input byte accounting (`C:2046–2074`) + internal `_pack_architect_packets` model limits (`C:4150–4171`).
   - `P3.15`: Three standard budgets (`S/M/L`) + targeted widening pilots (`ma-empirical` narrowed `2×4`, `mre` `2×24 / M`, `br` `2× / M`, cross-book `mb`/`fig`/`ef`/`fg`, conditional `mw`/`md`).
   - `P3.20`: Batched coordinator choreography + benchmark stage-boundary compaction/continuation preserving the all-book Bridge barrier.

### 8.2 Explicit Non-Goals

- No new worker lifecycle, fallback CLI flag, or orchestration state machine (`docs/agents/workflow-principles.md`).
- No wholesale cross-book key deletion across stages.
- No frequency-only mathematical term classification (`formula_candidates >= 2`).
- No additional routine reviewer round, and **zero weakening** of independent adversarial formal review or R3+ escalation.
- No automatic acceptance of unresolved review findings.
- No blind truncation of hypotheses, empirical numbers, or decisive source evidence.

---

## 9. Acceptance & Regression Verification Protocol

### 9.1 16 Mandatory Deterministic Regression Tests (Rust `zt-digest`/`zt-check` + Python `zt_digest_swarm_core.py`)

1. Math term JSON example passes the live term parser and `precheck` with `faults: 0`.
2. A defining formula past the 240-char snippet clip boundary is still detected by `term_cards::classify`.
3. A conceptual term with incidental formulas (`formula_candidates >= 2`) stays `concept` (`R0316` preserved).
4. Advisory `T4` renders compactly per term, while configured blocking `T4` (`Z\policy.rs:1454–1456`) stays blocking.
5. Empirical specification with `source_review.outcome = supplied` emits the canonical marker at skeleton generation.
6. Assigned malformed or missing provenance markers fail writer `validate_job`.
7. Resolvable named assumption citations fail writer `validate_job` when unlinked.
8. Initial `job-fNN.md` contains complete protected head (`**结构**`, `**主要结果**`, `**主要估计**`) and part skeletons.
9. Interrupted/replayed fill or empirical review packets refresh from live archive cards rather than stale snapshots.
10. Empirical part title correction synchronizes into compiler-owned model head `**结构**` and `**主要估计**` during `close`.
11. An unresolved OCR/script-number defect cannot pass empirical review receipt validation with `open: 0`.
12. Generated role-specific worker specs omit unrelated roles while retaining every permission, check, and the `python3.exe` invariant.
13. Architect nested inputs count actual bytes and `_pack_architect_packets` enforces internal model limits (no `15`-model singleton bypass).
14. Inside a `2×24` empirical review bundle, each inner packet retains its `≤12`-card limit and separate `ALLOW` file.
15. Bridge compact projection preserves frozen `plan.json` endpoint fingerprints and re-emission refresh on resumed runs.
16. The `imbens2009recent` R4 counterexample fixture continues to reject an insufficient formal statement.

### 9.2 Three-Paper Stratified Copied-Box Helium Pilot

Execute on an isolated copied archive (`docs/agents/workflow-principles.md:10–16, 196–207`) using three papers plus retained fixtures:

| Pilot Paper / Fixture | Targeted Coverage |
|---|---|
| `thaler1985mental` | Formal + empirical models, empirical title correction + head sync, concept→math term promotion, Bridge |
| `abadie2010synthetic` | Math terms (`t001`), supplied empirical equations (`195`-fault class), `msf` provisional settings repair |
| `imbens2009recent` | Hard formal proof chains (`R3–R6` counterexamples), `55` term promotions, largest Bridge & cited-card packets |
| Retained fixtures (`chernozhukov2018double`, `brynjolfsson2023generative`) | `192.8 KB` close-repair scoping & second empirical title-sync regression without extra full digests |

*(If the 9 empirical R1 packets across the 3 pilot papers leave `mre 2×24` token economics ambiguous, run a matched empirical-only stage replay on retained staging data rather than a 7-paper full digest.)*

**Gate rule:** Do NOT accept lower token consumption if it degrades R1/R2 substantive review detection, drops hypotheses/conditions/empirical numbers, introduces silent unresolved title defects, or breaks native `verify` / ledger integrity.
