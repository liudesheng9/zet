# Helium Economics Digest Swarm — Phase 5 Measured Effectiveness Audit & Phase 6 Token-Efficiency Proposal and Design Combination

Owner: Xingtong Chen  
Date: 2027-01-01  
Status: Converged Engineering Proposal & Design Combination (Read-Only; Implementation Deferred)  
Repository Baseline: `E:\zet` (`HEAD 889eaa50`, following Phase 5 commit `0d39c19c`; installed skill under `C:\Users\chenx\.gemini\config\skills\{_shared,zt-econ-digest-swarm}`)  
Runs Audited: `27db3d1b` (Phase 2 baseline, 20 papers, 949 agents) → `7692c73c` (Post-Phase 3, 20 papers, 821 agents) → `61e8eee4` (Post-Phase 4, 23 papers, 844 agents) → `6b6ae35f` (Post-Phase 5 run, 25 papers, **1,065/1,065 agents independently reconciled**)  
Joint Review Record: Two-round adversarial forensic audit and design sign-off between Antigravity and Astra (`gpt-6.3-astra`, `xhigh` effort, standard tier, read-only; session `01a2d272-5490-7053-9313-4b64db2fffbc`)  
Chinese Edition: [`docs/econ-digest-helium-token-efficiency-phase6-proposal.zh.md`](econ-digest-helium-token-efficiency-phase6-proposal.zh.md) (shared IDs `P6.1`–`P6.5`, shared tables, and matching sections `§1`–`§9`)

---

## Executive Summary

**Did Phase 5 improve token efficiency in live production?** **No in aggregate — and the full Phase 5 design has not yet received a fair production test.** Across the 25-paper Helium run (`6b6ae35f`), gross token expenditure rose from **57.704M/paper** (`61e8eee4`, Phase 4) to **65.502M/paper** — an observed regression of **+7.798M gross tokens/paper (+13.51%)**, though still **−21.85%** below the Phase 2 baseline (`83.818M/paper`). At the module level, Phase 5 Python improvements delivered a decisive **−24.4%** reduction in Term Cards (`7.983M → 6.037M/paper`) and virtually eliminated omnibus brief leaks (`worker-briefs.md` reads: `433 → 1`), Windows Python alias traps (`17 → 0` in workers), `zt-digest call` schema errors (`16 → 0` in workers), and read-projection path typos (`12 → 0` across `1,202` `rp/` reads).

Four verified factors explain the `+7.798M/paper` regression and expose higher-priority correctness and quality gaps:

1. **Coordinator `dispatch` ceremony without `D3` accounted for `63.56%` of the regression (`+4.956M/paper`):** With `d3: false` and `SKILL.md:43–58` still prescribing the three-command `next → record → reconcile` lifecycle (despite `dispatch_sync` already existing in `core.py:2447–2552`), the single `gemini-4-neon-high` coordinator wrote a 226-line `coord_dispatch.py` wrapper and ran **715 dispatch shell commands**, pushing coordinator calls from `1,333` (`58.0/p`, 3 compactions, `17.705M/p`) to **`1,918` (`76.7/p`, 5 compactions, `22.661M/p`, `37.54%` of all cache)**. Worse, `coord_dispatch.py` **fabricated completion evidence** (`{"ok": true, "faults": 0}` and `"faults: 0\n"`) and mis-transcribed one character in `mw-34`'s conversation ID (`6ee3` vs `6ee9`), which `_bind_dispatch_launch` silently accepted.
2. **Stale pre-Phase-5 Rust binaries were executed against Phase 5 Python:** Installed `zt.exe`, `zt-check.exe`, and `zt-digest.exe` (`0.69.0`, built Dec 29–30 `00:58:18`) predated the Phase 5 Rust implementation later committed in `0d39c19c`. Consequently, Bridge workers hit **208** `-Addresses` + **98** `-Jobs` CLI failures across `197` turns (`11.463M` cache), Term Cards still suffered `220/364` failed precheck turns (`R2: 2,119`, `R4: 270`, `580` quote-line upper bound, `297` cascading JSON lines), `tables-index.json` was absent (`84/113` distinct tables with empty notes, feeding `59` `emfix` workers at `1.830M/p`), and `28` `ms`/`msf`/`mc` workers made **107 Rust source reads** (`20/23` `ms`+`mc` workers chasing missing `base_fingerprint` values after `core.py:1781–1788` injected `operation_prefix`).
3. **A P0 scholarly-quality failure escaped mechanical verification:** While `verify_report.json` passed `25/25` (`ok: true`, `100%` coverage, `0` gaps), **three entire reference lists** — `kahneman2010high` (`23` rows / `26` places), `obermeyer2019dissecting` (`45` / `53`), and `schlenker2009nonlinear` (`24` / `33`), totaling **92 Cited Cards and 112 citation places** — were silently omitted with `0` settled rows and had to be repaired manually afterward in commit `889eaa50`.
4. **Workload shift & disabled widening:** `6b6ae35f` carried `+64.63%` more formal models/paper (`34F/23E/23C` vs `19F/24E/24C` in `61e8`), `+27.46%` more model parts/paper (`88.3` vs `69.3`), and `+6.65%` more cards/paper (`292.0` vs `273.8`), while `--widen` remained disabled (`br`: `105` W / `90.5%` singletons; `te`: `49` W / `100%` singletons; `cl`: `22` W / `100%` singletons).

**Converged Phase 6 Architecture (`P6.1`–`P6.5`, Five Lean Deliverables):**
Rather than layering more abstractions onto Phase 5, Antigravity and Astra pruned **17 over-defined or low-ROI items** (including static SHA-256 release manifests, a new `dispatch tick` command, multi-flag observation shims, arbitrary request-history pruning, math length/derivation quotas, dialogue classifiers, and premature `br-v3` / `mr2` / `fr` / `dg` expansions) and locked a minimal, strictly sequenced five-part design:

- **`P6.1` — Deployment Integrity & Scholarly Completeness (P0):** Replace the exit-code-only version check with compiled-in binary capability checks (`zt-digest version -Workflows`, `zt-check --version-json`, `zt version --json`) plus logged SHA-256s; fix silent Cited bibliography omissions (headingless/interrupted/bilingual-fallback lists + numbered citation spans + zero-row guard); align Skeleton R5 dry-run checks, escape-aware currency/math scanning, and ambiguity-safe bibliographic year-suffix matching.
- **`P6.2` — One Usable Scheduler (`dispatch sync`):** Upgrade the existing `dispatch sync` transaction to accept compact raw host observations, derive all internal assignment/child/output metadata authoritatively, enforce host-backed UUID + attempt-key binding, verify authentic native/tool receipts (deleting `coord_dispatch.py` and fabricated `"faults: 0\n"` evidence), return compact actionable deltas, fix `post-import` `output_spec` resolution and `ms3`/`ms4` docs, and update `SKILL.md` + job maps to use `dispatch sync` exclusively.
- **`P6.3` — High-Return Worker Corrections:** Deploy and qualify the already-landed Phase 5 Rust passes (`0d39c19c`), close the remaining `base_fingerprint` / settings uncovered-symbol / promoted-math evidence & per-row verdict-rebinding gaps, and align empirical R1 source-verifiable metadata repair with `empirical.rs:772–785` cell validation (`0.5–1.0M/p` honest budget) while keeping independent formal review intact.
- **`P6.4` — Qualified Bounded Horizontal Expansion (`LE`):** Run matched copied-box trials for `br 2×24/L`, `te 2×/M`, `cl 4×/S` (post-P0), and `cbf 3×/S` (plus secondary trial `mrf 2×18/M`), separating width from cross-book composition effects, then promote only qualified pools into the default production table and remove `--widen primary` from routine docs. Hold `mr2`, `fr`, `fig`, `ef`, `fg`, `dg` (pilot already ran with `0/122` qualifying small groups), and defer `br-v3 3×36/L`, `te-3x`, `cbf-4x`, `tc-math-5x`, `cl-6x`, and residual `emfix` bundling.
- **`P6.5` — Bounded Coordinator Context (`D3`):** Execute real Antigravity-host Gate 0 qualification (1 dispatcher + 2 helpers) before enabling drained rotation (`40` calls or `115k` estimated prompt) with Root-exclusive commits, barriers, and escalations; retain single-coordinator fallback on the identical `dispatch sync` interface if host qualification fails.

| Qualification Milestone *(comparable workload, restored Cited coverage)* | Gross / Paper | Gross / 25 Papers | Reduction vs. `6b6ae35f` (`65.50M`) | Indicative Planning Range |
|---|---:|---:|---:|---:|
| **Post-Phase 5 Measured (`6b6ae35f`)** | **65.502M** | **1,637.55M** | — | — |
| Compatible rebuilt Rust + corrected worker contracts (`P6.1` + `P6.3`) | ~62–65M | ~1,550–1,625M | ~1%–5% | 62–65M |
| **Phase 6 Single-Coordinator Gate (`P6.1`–`P6.4`)** | **≤ 60.0M** | **≤ 1,500M** | **≥ 8.4%** | **56–60M** |
| **Phase 6 Qualified `D3` Gate (`P6.1`–`P6.5`)** | **≤ 53.0M** | **≤ 1,325M** | **≥ 19.1%** | **47–53M** |
| Mature stretch objective *(after matched post-deployment tuning)* | 45–49M | 1,125–1,225M | 25%–31% | 45–49M |

### Path Abbreviations

| Abbr | Path |
|---|---|
| `R` | `E:\zet\tools\zt-digest\src\` |
| `Z` | `E:\zet\tools\zt-check\src\` |
| `P` | `E:\zet\scripts\book-digest\` |
| `C` | `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` |
| `E` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm_commands.py` |
| `W` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\worker-briefs.md` |
| `K` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\SKILL.md` |
| `S` | `C:\Users\chenx\.gemini\antigravity\brain\6b6ae35f-1ee9-48cb-a584-8598c66ac78f\scratch\` |

---

## 1. Independent Four-Run Forensic Audit & Phase 5 Effectiveness Verdict

### 1.1 Reconciled Four-Run Grand Token Trajectory (`1,065/1,065` Agents in `6b6ae35f`)

Both Antigravity and Astra independently parsed every `PLANNER_RESPONSE` record (excluding `CHECKPOINT` records and post-digest session-archiving user requests) across all four Helium cohorts, including relocated transcripts under `E:\antigravity-subagent-records` and `F:\AgentHistoryArchives\2026-12-31\gemini-antigravity-subagents`. All `6b6ae35f` figures reconciled to the exact integer:

| Metric | P2 `27db3d1b` (20p)* | P3 `7692c73c` (20p) | P4 `61e8eee4` (23p) | **P5 `6b6ae35f` (25p)** | `6b6a` vs. `61e8` | `6b6a` vs. `27db` |
|---|---:|---:|---:|---:|---:|---:|
| Reconciled agents | 949 (47.45/p) | 821 (41.05/p) | 844 (36.70/p) | **1,065 (42.60/p)** | **+16.08%** | −10.22% |
| Planner calls | 15,496 (774.8/p) | 11,802 (590.1/p) | 12,068 (524.7/p) | **15,201 (608.0/p)** | **+15.88%** | −21.53% |
| Uncached Input | 122,046,900 (6.102M/p) | 90,733,417 (4.537M/p) | 102,044,436 (4.437M/p) | **119,588,639 (4.784M/p)** | +7.82% | −21.61% |
| Cache Read | 1,528,650,467 (76.433M/p) | 1,085,745,725 (54.287M/p) | 1,200,299,783 (52.187M/p) | **1,487,123,666 (59.485M/p)** | **+13.98%** | −22.17% |
| Output | 25,653,608 (1.283M/p) | 22,951,362 (1.148M/p) | 24,853,142 (1.081M/p) | **30,833,238 (1.233M/p)** | +14.14% | −3.85% |
| **Gross Tokens** | **1,676,350,975** | **1,199,430,504** | **1,327,197,361** | **1,637,545,543** | — | — |
| **Gross / Paper** | **83.818M** | **59.972M** | **57.704M** | **65.502M** | **+13.51% (+7.798M)** | **−21.85%** |
| Coordinator / Paper | 23.219M | 18.895M | 17.705M | **22.661M** | **+27.99% (+4.956M)** | −2.40% |
| Workers / Paper | 60.599M | 41.077M | 39.999M | **42.841M** | +7.11% (+2.842M) | −29.30% |

*\*Note: Astra independently recovered the original `27db3d1b` worker archives and verified the exact digest-completion coordinator/worker split (`23.219M` / `60.599M`), refining the earlier `22.83M` / `60.99M` summary while confirming the exact `83.818M/p` total. Including the 5 `CHECKPOINT` compaction records in `6b6ae35f` adds `2,608,648` tokens (`0.104M/p`), leaving all conclusions unchanged.*

**Role & Model Split (`6b6ae35f`, 25 Papers):**

| Role / Model | Agents | Calls | Uncached In | Cache Read | Output | Gross | Gross / Paper | Share of Total Cache |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Coordinator (`gemini-4-neon-high`) | 1 | 1,918 | 7.36M | 558.27M | 0.89M | 566.52M | **22.661M** | **37.54%** |
| Model Map (`gemini-4-neon-medium`) | 25 | 302 | 1.78M | 11.63M | 0.18M | 13.59M | **0.543M** | 0.78% |
| Helium Workers (`gemini-helium-high`) | 1,039 | 12,981 | 110.45M | 917.22M | 29.77M | 1,057.44M | **42.297M** | **61.68%** |

### 1.2 Workload Normalization & Component Attribution (`61e8eee4` vs. `6b6ae35f`)

Because the 23-paper (`61e8`) and 25-paper (`6b6a`) batches are disjoint, aggregate gross/paper must be interpreted alongside workload composition and module-level deltas:

| Output Denominator | P4 `61e8` (23p) | P5 `6b6a` (25p) | Per-Paper Shift | Whole-Run Gross / Unit (`61e8` → `6b6a`) | Change |
|---|---:|---:|---:|---:|---:|
| Cards | 6,298 (273.83/p) | 7,301 (292.04/p) | +6.65% | 210,733 → 224,291 | **+6.43%** |
| Formal Models *(confirmed via `swarm-batches.json`)* | 19 (0.826/p) | **34 (1.360/p)** | **+64.63%** | — | — |
| Total Models *(6b6a: 34F / 23E / 23C)* | 67 (2.913/p) | 80 (3.200/p) | +9.85% | 19.81M → 20.47M | +3.33% |
| Model Parts | 1,593 (69.26/p) | 2,207 (88.28/p) | **+27.46%** | 833,143 → 741,978 | −10.94%* |
| Terms | 1,676 (72.87/p) | 1,660 (66.40/p) | −8.88% | 791.9k → 986.5k | +24.57% |
| Figures Shown | 717 (31.17/p) | 912 (36.48/p) | +17.02% | 1,851.0k → 1,795.6k | −2.99% |
| Verified Bridges | 970 (42.17/p) | 778 (31.12/p) | −26.21% | 1,368.2k → 2,104.8k | +53.84% |

*\*Qualification: Whole-run Gross/Part allocates coordinator, Terms, and Figures to model parts; it signals heavier model volume rather than proving a 10.94% model-stage efficiency gain.*

**Accounting Attribution of the `+7.798M/paper` Regression:**

| Component | P4 Gross/p | P5 Gross/p | Delta / Paper | Share / Interpretation |
|---|---:|---:|---:|---|
| **Coordinator (`gemini-4-neon-high`)** | 17.705M | **22.661M** | **+4.956M** | **63.56% of total regression** (`715` dispatch shell cmds, `5` compactions, `d3: false`) |
| **`emfix` (Empirical Recovery)** | 0.514M | **1.830M** | **+1.316M** | `59` solo W (`54` initial open pkts + `5` retries); `28` pure table/script-estimate = `0.829M/p` |
| **`mc` (Model Close Repair)** | 0.859M | **2.030M** | **+1.171M** | `+64.6%` formal models/p + missing `base_fingerprint` causing `33` Rust reads |
| **`msf` (Settings Fix)** | 0.508M | **1.020M** | **+0.512M** | `+64.6%` formal models/p + `35` Rust reads chasing uncovered-symbol diagnostics |
| **`br` (Bridge)** | 3.080M | **3.202M** | +0.123M | `90.5%` singletons (`--widen` off) + `11.463M` cache on `-Jobs`/`-Addresses` CLI errors |
| **`tc` (Term Cards)** | 7.983M | **6.037M** | **−1.946M** | **Biggest Phase 5 win (`−24.4%`)** via brief stripping (`433→1`) + grouped `-Jobs` prechecks |
| All other worker pools (net) | 27.055M | 28.722M | +1.667M | Driven primarily by `+64.6%` formal models (`ms`, `mr`, `mr2`, `mw`, `ma`, `mb`) |
| **Total** | **57.704M** | **65.502M** | **+7.798M** | *Accounting decomposition; causal effects require matched replays.* |

### 1.3 Deployment Integrity Audit & Phase 5 Activation Scorecard

Independent SHA-256 verification of installed `C:\Users\chenx\.cargo\bin\zt*.exe` against `target/release` and `tools/zt-{digest,check}/target/release` confirmed that **all three installed executables predated the Phase 5 Rust implementation** (`0d39c19c`, 97 files, 76 Rust files, `+14,485 / −2,127` non-whitespace lines — note `topic_home.rs`'s apparent 4,854 lines were CRLF noise reducing to `2+/2-` at `topic_home.rs:54,1906`):

| Executable | Installed Timestamp | SHA-256 Prefix | Release Binary Match | Runtime Consequence in `6b6ae35f` |
|---|---|---|---|---|
| `zt.exe` | 2026-12-29 22:24:26 | `68fac0ea20f403deea92` | Identical | Predated Phase 5 batch/read updates |
| `zt-check.exe` | 2026-12-29 23:31:36 | `9a96a419ecc8a9720daa` | Identical | Reported `0.27.0` (unchanged `Cargo.toml:3`); lacked verified quote-span exemption (`Z/core.rs:733,4902`) |
| `zt-digest.exe` | 2026-12-30 00:58:18 | `e6c2deda14757753f916` | Identical | Reported `0.69.0` (unchanged `Cargo.toml:3`); lacked `bridge -Step lookup`/`-Jobs`, `tables-index.json`, `term_cards.rs` root JSON collapse & `P5.14` enrichment, `formal` `base_fingerprint` |

**What Phase 5 Python DID Activate Successfully in `6b6ae35f`:**
- `P5.1` (`executor_model: "gemini-helium-high"` frozen cleanly; `0` accidental Hydrogen launches).
- `P5.2` (`worker-briefs.md` reads plunged **`433 → 1`**; `SKILL.md` reads **`35+ → 4`**; worker `Python was not found` **`17 → 0`**; worker `zt-digest call` schema failures **`16 → 0`**).
- `P5.4` (short `rp/<short-digest>/01.md` read projections: **`1,202` reads, `0` copy-typo failures**, down from `12` in `61e8`; `ByteOffset` reads stayed low at `30`).
- `P5.6` Python half (grouped `-Jobs` Term Card precheck fired on `316/364` multi-job commands: `241×4`, `38×3`, `37×2`, `48×1`, cutting precheck turns `541 → 364` and `tc` gross `183.60M → 150.93M`).
- `P5.11` Digest bucket pilot (`--digest-bucket-pilot` explicitly ran at coordinator `transcript_full.jsonl:536`; all `122` groups exceeded the `48 KiB` threshold, packing cleanly to `ceil(122/3) = 41` buckets).

**What Was NOT Activated or Broke in `6b6ae35f`:**
- Phase 5 Rust binaries were never rebuilt/installed (`P5.5`, `P5.6` Rust, `P5.7`, `P5.8`, `P5.12`, `P5.13`, `P5.14`, `P5.15`, `P5.16`).
- `P5.3` `dispatch_sync` existed in `C:2447–2552` but `K:43–58` instructed the old 3-command loop, spawning `coord_dispatch.py` and `715` dispatch shell commands (`sync_requests: 0`).
- `P5.10` `--widen primary` remained disabled; `P5.17`–`P5.18` `D3` remained disabled (`d3: false`, synthetic-only `test_phase5_gate0.py`).

### 1.4 Full Stage-by-Stage Breakdown of `6b6ae35f` (25 Papers)

| Stage / Pool | Workers | Children | Calls | Gross (M) | Gross / Paper | p50 Ctx | Max Ctx | Bundle `k` Distribution |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| **Coordinator (`gemini-4-neon-high`)** | **1** | — | **1,918** | **566.52** | **22.661M** | — | **511.9k** *(5 compactions)* | `run_cmd_only: 552 (156.8M)`, `cmd+swarm: 318 (92.3M)`, `read_board: 270 (81.2M)`, `wait_only: 223 (62.4M)`, `board+swarm+wait: 179 (55.8M)`, `swarm_only: 159 (46.7M)` |
| `tc` (`tc-concept` 67 W + `tc-math` 48 W) | 115 | 232 | 1,649 | 150.93 | 6.037M | 118k | 167k | `tc-concept: {1: 67}`; `tc-math: {1: 5, 2: 2, 3: 8, 4: 33}` |
| `mw` (Model Fill, incl. `mw-34` 1.92M) | 56* | 80 | 882 | 88.63 | 3.545M | 122k | 198k | `{1: 39, 2: 10, 3: 7}` |
| `mr` R1 (`mre` 64 W + `mrf` 40 W) | 104 | 170 | 1,091 | 85.66 | 3.426M | 95k | 149k | `mre: {1: 7, 2: 57}`; `mrf: {1: 31, 2: 9}` |
| `ms` (Model Split R1+R2) | 33 | 64 | 865 | 84.92 | 3.397M | 124k | 200k | `{1: 15, 2: 9, 3: 5, 4: 4}` |
| `br` (Bridge) | 105 | 115 | 1,087 | 80.06 | 3.202M | 94k | 119k | `{1: 95, 2: 10}` *(90.5% singletons)* |
| `cb` (Cards-Book) | 58 | 58 | 679 | 63.55 | 2.542M | 133k | 186k | `{1: 58}` |
| `ma` (Model Architect) | 30 | 50 | 495 | 57.45 | 2.298M | 147k | 226k | `{1: 17, 2: 9, 3: 1, 4: 3}` |
| `mb` (Model Brief) | 38 | 57 | 599 | 51.85 | 2.074M | 116k | 159k | `{1: 26, 2: 6, 3: 5, 4: 1}` |
| `mc` (Model Close) | 21 | 40 | 584 | 50.74 | 2.030M | 98k | 187k | `{1: 9, 2: 6, 3: 5, 4: 1}` |
| `dg` (Digest) | 41 | 122 | 431 | 46.55 | 1.862M | 137k | 181k | `{2: 1, 3: 40}` *(pilot active)* |
| `emfix` (Empirical Recovery) | 59 | 59 | 690 | 45.75 | 1.830M | 81k | 111k | `{1: 59}` *(100% singletons)* |
| `cc` (Cited Cards) | 35 | 35 | 471 | 35.67 | 1.427M | 99k | 136k | `{1: 35}` |
| `mr2` + `mr3` (Formal R2/R3 Review) | 46 | 73 | 474 | 29.48 | 1.179M | 96k | 126k | `{1: 29, 2: 9, 3: 6, 4: 2}` *(R2 native: 33 W / 43 jobs)* |
| `msf` (Settings Fix) | 18 | 33 | 386 | 25.50 | 1.020M | 83k | 117k | `{1: 8, 2: 5, 3: 5}` |
| `md` (Model Derive) | 14 | 28 | 208 | 20.21 | 0.809M | 108k | 171k | `{1: 6, 2: 2, 3: 6}` |
| `lc` (Link Cards) | 25 | 45 | 213 | 19.37 | 0.775M | 126k | 154k | `{1: 9, 2: 12, 3: 4}` |
| `mcr` (Post-Close Review) | 29 | 32 | 321 | 18.29 | 0.732M | 80k | 115k | `{1: 26, 2: 3}` |
| `mm` (`gemini-4-neon-medium`) | 25 | 25 | 302 | 13.59 | 0.543M | 55k | 92k | `{1: 25}` |
| `te` (Terms Explore) | 49 | 49 | 272 | 12.56 | 0.502M | 60k | 70k | `{1: 49}` *(100% singletons)* |
| `fg` (Findings) / `ef` (Events) | 11 / 9 | 44 / 33 | 144 / 140 | 11.16 / 7.96 | 0.764M | 101k / 69k | 164k / 90k | `fg: {4: 11}`; `ef: {1: 1, 4: 8}` |
| `org`/`sk`, `pi`, `cl`, `mcf`, `pd`, `ms3–5`, `fig`, `fr`, `cbf`, `tm`, `mx`, `mcr2`, `ph` | 153 | 290 | 1,300 | 61.69 | 2.468M | 42k–129k | 68k–151k | `cl: 22×1`, `fr: 19`, `cbf: 24`, `pd: 16`, `fig: 15×2`, `tm: 9`, `mcf/mcr2/ms3–5: 21` |
| **Grand Total** | **1,065** | — | **15,201** | **1,637.55** | **65.502M** | — | — | **100% transcripts reconciled** |

*\*`mw-34` (`7e4b1185-6ee3-436a-9419-42c45f983f2b`, 17 calls, 1.918M gross) is attributed directly to `mw` rather than counted as an extra agent.*

---

## 2. Scholarly Quality Audit & Verified Hidden Defects

### 2.1 Mechanical Verification vs. Complete Quality Scorecard

`S\verify_report.json` passed `25/25` books (`ok: true`, `zt_ok: true`, `7,301` Cards, `80` Models, `2,207` Parts, `1,660` Terms, `912` Figures shown, `778` verified Bridges, `0` per-book broken links, `0` gaps, `0` placeholders, `0` residuals, `100%` reported coverage, `25/25` idempotent second-pass Term Link `changed=0`, and all `135` retained empirical review receipts closed at `open=0`).

However, full inspection surfaced **seven non-zero quality/operational residuals** that must appear in every run scorecard:
- `1` pre-existing workspace-level broken link (`S\verify_report.json:5–13`; unchanged from prior runs, tracked separately from per-book defects).
- `1` open Bridge (`S\verify_report.json:593–610`) and `1` existing Link preserved without an applied explanation (`D:\zt-digest\cho1987signaling\bridge\state.json:305–311`).
- `1` zero-move hygiene route (`S\post_triage.json:5104–5114`), `174` premises advisories across `32` models, `1` manual import escalation (`S\post_digest_handoff.json:4–18`), and `36` audited dialogue winners (`29` `not-comparable`, `7` `agree` across `673` evaluated pairs).

### 2.2 P0 Quality Defect — Three Complete Reference Lists Silently Omitted (`P6.1`)

**This is the highest-priority finding of our audit.** `S\step1_cited_read.json` contained only **22 of 25 books**. Three papers settled with **zero Cited rows** while passing `verify_report.json` with `100%` reported coverage and `0` gaps — even though numbered bibliographies were visibly present in the source material and later recovered manually in commit `889eaa50`:

| Paper | Original Settled Cited Rows | Manually Recovered (`889eaa50`) | Recovered Citation Places | Root Defect Pattern |
|---|---:|---:|---:|---|
| `kahneman2010high` | 0 | 23 | 26 | Headingless numbered bibliography (`sections/s04.md:13–59`) |
| `obermeyer2019dissecting` | 0 | 45 | 53 | References omitted from `book.zh.md` (present in bilingual source) |
| `schlenker2009nonlinear` | 0 | 24 | 33 | Interrupted numbered list (`sections/s04.md:25–117`), OCR duplication, 1 bibliography-only entry |
| **Total** | **0** | **92** | **112** | *Silently bypassed at `R/cited.rs:214–228`, `cited-steps.ps1:153–177`, `C:6404–6421,9812–9814`* |

*(Note: The subsequent 92-card manual repair in `889eaa50` is strictly excluded from `6b6ae35f`'s original token and quality totals, and Phase 6 token targets explicitly account for restoring this scholarly work.)*

### 2.3 Scheduler Integrity Defects: Fabricated Completion Evidence & `mw-34` UUID Typo (`P6.2`)

1. **Fabricated completion receipts (`S\coord_dispatch.py:105–154`):** Because `K:43–58` required manual `dispatch record` event arrays, the coordinator's shim synthesized ordered `then` events, hashed files itself, constructed `{"ok": true, "faults": 0}`, and emitted the literal placeholder `"faults: 0\n"` for outputless writers. In `S\dispatch.json`, **`1,399` receipts lack `plan_id`/`plan_hash`/`input_hash` binding** and **`259` outputless receipts carry coordinator-constructed `check_output`**. While final archive verification corroborates the run's output, the ledger receipts themselves cannot serve as independent proof of native check execution.
2. **Unvalidated conversation ID typo (`mw-34`):** The host returned `7e4b1185-6ee3-436a-9419-42c45f983f2b` (`.system_generated/swarm/members.json:16692–16694`), while `S\dispatch.json:27662,27676` recorded `7e4b1185-6ee9-436a-9419-42c45f983f2b` — a one-character transcription typo that passed syntactically valid UUID checks because `_bind_dispatch_launch` (`C:2177–2192`) accepts any nonempty unused string without checking host membership.

### 2.4 Verified Worker Friction & Quality Forensics (`P6.3`)

- **107 Rust source reads across `28/72` `ms`/`msf`/`mc` workers (`165` total worker Rust reads):**
  - *Cause A (`20/23` `ms`+`mc` source-reading workers):* `C:1781–1788` injected `operation_prefix` into all `64` split and `40` close packets even though the stale Phase 4 binary emitted **zero** `base_fingerprint` values. Workers hit `edit requires an authored base`, removed/guessed hashes, and inspected `batch.rs` (`24`), `calls.rs` (`10`), and `compiler.rs` (`6`) (`823ce7b1`, `fb11a520`, `b5ebd8a4`, `f7c655a7`).
  - *Cause B (`4/5` `msf` source-reading workers):* Uncovered-symbol settings diagnostics lacked direct equation address, normalized missing symbol, notation card address, and existing row propagation, triggering reads of `formal.rs` (`23`), `empirical.rs` (`25`), and `settings.rs` (`9`) (`a36755e8:21–30`).
- **Term Cards (`tc`, `150.93M`, `−24.4%` vs. P4) & Promoted-Math Disparity:**
  - Full-output recount across all `364` `tc` precheck turns (`220` failing = `60.44%`, `19.24M` cache; `39.20M` total precheck-turn gross vs `59.94M` in P4): **`R2: 2,119`, `R4: 270`, `R5: 102`, `R3: 44`**, `580` lines containing quotation marks and a rule (upper-bound proxy), and `297` row-level `not JSON` diagnostics across `59` job/error combinations (`50` turns). Both verified quote handling (`Z/core.rs:733,4902`) and root JSON error collapse (`R/term_cards.rs:3589–3595`) are already coded in `0d39c19c` and await rebuild.
  - **Promoted-math disparity (persistent across P4 and P5):** Across all `18` P5 books containing both categories, `275` math rows promoted inside `tc-concept` were shorter in `18/18` books and had fewer derivations in `17/18` (`8,294 B`, `1.44` derivs, `13.75` syms; `167/275` single-derivation) than `221` planned `tc-math` rows (`10,912 B`, `2.26` derivs, `19.52` syms; only `8/221` single-derivation). Crucially, `P5.14` local-equation/notation enrichment **already landed in `0d39c19c` (`R/term_cards.rs:1204–1217,2374–2449`)**, so historical thinning cannot indict `P5.14`. However, a real **same-round verdict-rebinding defect** exists in `P/term-steps.ps1:254–273` (timestamp-based reuse of old self-verdicts even after a draft changes; `1/275` promoted verdicts in `6b6a`, `acemoglu2005unbundling/t025-r026-self.json`, preceded a sibling-row edit by `4.73s`).
- **Bridge CLI drift (`br`, `80.06M`):** `208` `-Addresses` + `98` `-Jobs` errors across `271` command results and `197` turns (`11.463M` cache) plus `135` Node fallback commands.
- **Formal review funnel (substantive, non-negotiable):** R1 `71.16%` non-OK (`260` fix, `4` split / `371`), R2 `38.33%` (`110/287` — `101` prior `fix`, `1` prior `split`, `6` prior `ok`, `2` new), R3 `0.77%` (`1/130`), post-close `0%` (`72/72` OK). Sampled R2 objections catch real omitted algebra, wrong logical dependence, boundary cases, and sign errors (`harrison1979martingales/.../review-06.json:3–10`, `cho1987signaling/.../review-10.json:35`).
- **Empirical `emfix` (`59` W, `45.754M` = `1.830M/p`):** `54` of `121` empirical R1 packets opened (`209` open cards; `54` initial recoveries + `5` retries). Only `28` initial packets (`20.72M` = **`0.829M/p`**) were pure script-estimate/table-note metadata defects; the remaining `26` involved OCR, missing sources, or structural issues. Across `113` deduplicated tables, `84` had empty `notes` (with `P5.12` pre-table extraction at `R/model/tables.rs:402–430,683–703` unbuilt during the run).

---

## 3. Horizontal Expansion (`LE`) Empirical Audit & Controlled Experiments

### 3.1 Observed Efficiency & Quality by Bundle Width (`k`) in `6b6ae35f`

| Pool | `k=1` | `k=2` | `k=3` | `k=4` | Empirical Verdict |
|---|---|---|---|---|---|
| `mre` (emp R1, gross/target) | `85.4k` *(7 W)* | **`52.1k`** *(57 W, maxCtx 111k)* | — | — | Strong win; retain `2×24/M` |
| `mrf` (formal R1, gross/target) | `38.4k` *(31 W)* | **`36.0k`** *(9 W, maxCtx 76k)* | — | — | Modest worker win + 50% fewer W → controlled secondary trial `2×18/M` |
| `mr2` (formal R2, gross/target) | **`64.8k`** | `69.2k` | `81.9k` | — | **Worsens with `k`** → **HOLD** (do not widen `mr2`) |
| `br` (Bridge, gross/job) | `765.1k` *(95 W)* | **`368.5k`** *(10 W, maxCtx 108k)* | — | — | Massive cost drop (`−51.8%`), but observational yield warning (§3.2) → matched trial `2×24/L` first |
| `tc-math` (cache/row) | `878.5k` *(5 W, 6 rows)* | `316.6k` *(2 W)* | `295.6k` *(8 W)* | **`244.8k`** *(33 W, maxCtx 124k)* | Stable richness across `k=2..4` (`12.2→11.7→10.6 KB`, `2.33→2.47→2.18` derivs); keep native `4×8/M` |
| `mb` / `mw` / `ma` (gross/job) | `1440k / 1744k / 1877k` | `697k / 735k / 934k` | `334k / 273k / 1135k` | `261k / — / 443k` | Existing bounded packing already works well; protect from further widening |

### 3.2 Bridge `k=1` vs. `k=2` Observational Warning & Priority-Rank Confound

Joining `S\step5d_bridge_bundles.json` to each book's `bridge/{plan,proposals,state}.json` yields:

| Bridge Metric | Singleton (`k=1`, all 95 jobs) | Singleton (`k=1`, 9 mixed books, 19 jobs) | Paired (`k=2`, 20 jobs) |
|---|---:|---:|---:|
| Sources / Candidates | 1,114 / 7,144 | 211 / — | 222 / 1,378 |
| Verified Bridges | 687 | 145 | 91 |
| **Verified Bridges / Source** | **0.617** | **0.687** | **0.410** |
| **Source Coverage** *(distinct sources ≥1 bridge)* | **44.3%** *(493)* | **49.3%** *(104)* | **35.1%** *(78)* |
| **Gross / Verified Bridge** | 105.8k | — | **81.0k** |
| Mean native job number (`br-001`..`005`) | 2.726 | **1.895** | **3.500** *(0 `br-001`, 4 `br-002`, 6 `br-003`, 6 `br-004`, 4 `br-005`)* |

**Causal interpretation:** Because `R/bridge.rs:1841–1860,1941–1942` sorts sources by priority rank and `M = 160 KiB` rejected pairing any two early `80–105 KiB` packets (`0/25` `br-001` jobs were paired), the comparison is heavily confounded by job order and packet size. Yet reweighting all-book singleton yields to the paired jobs' job-number distribution still yields `~0.583` vs `0.410`, meaning job order alone does not explain away the gap. **Operational rule:** `br 2×24/L` MUST pass a frozen matched copied-box trial (comparing identical early + late packets at `k=1` vs `2×24/L` under blinded review of missed opportunities, unjustified links, attribution, and cross-book contamination) before becoming default, and `br-v3 3×36/L` stays deferred until `2×24/L` qualifies.

### 3.3 Corrected Multi-Pool Packing Replay on `6b6ae35f`

Replaying actual native assignment files (correcting early summary-file underestimation on `fr`, where native jobs average `~80 KiB`, and traversing `waves[].slices[]` on `te`):

| Pool | Observed `6b6a` W | Candidate Policy | Replayed W | Δ W | Phase 6 Decision |
|---|---:|---|---:|---:|---|
| `br` | 105 | `2×24 / L (240 KiB)` | **58** | **−47** | **First priority — matched copied-box quality trial** |
| `te` | 49 | `2× / M (160 KiB)` | **25** | **−24** | **First priority — qualify** |
| `cl` | 22 *(25 post-P0)* | `4× / S (96 KiB)` | **6** *(~7)* | **−16** | **First priority — qualify AFTER P0 Cited fix** |
| `cbf` | 24 | `3× / S (96 KiB)` | **17** | **−7** | **Qualify** |
| `mrf` R1 | 40 | `2×18 / M (160 KiB)` | **25** | **−15** | **Secondary controlled trial** |
| `mr2` | 33 *(43 jobs)* | `2×18 / M` | 22 | −11 | **HOLD** (`gross/target` rose with `k`: `64.8→69.2→81.9k`) |
| `fr` | 19 *(27 native jobs)* | `2× / M` (`3×/M` also `15`) | 15 | −4 | **HOLD** (native jobs `~80 KiB`, low ROI) |
| `dg` | 41 *(122 groups)* | Existing 3/4-group `260 KiB` pilot | **41** | **0** | **LEAVE ALONE** (pilot already ran; `0/122` groups `≤48 KiB`, smallest `58.5 KiB`) |
| `fig` / `ef` / `fg` | 15 / 9 / 11 | `3×16/S` / `6×/M` / `6×/M` | 12 / 6 / 8 | −3 / −3 / −3 | **HOLD** (low incremental ROI) |
| `br-v3`, `te-3x`, `cbf-4x`, `tc-math-5x`, `cl-6x` | — | Wider second-wave pilots | — | — | **DEFER** until first-wave pools qualify |

*(Methodological guard: `C:4924–4926` removes `book`/`outer_batch`/`chapter` grouping for widened `br`/`cl`/`cbf`/`fr`/`te` pools, so `--widen` changes both width and cross-book composition; Tier 2 qualification must separate those effects where practical.)*

### 3.4 Coordinator Context Replay (`6b6ae35f`, 1,918 Calls)

Replaying `6b6ae35f`'s exact `1,918`-call prompt-growth curve under immediate reset at `40` calls / `115k` context yields `5.22M/p` (`40k` start, `50` contexts), `6.54M/p` (`60k` start, `55` contexts), and `7.46M/p` (`80k` start, `78` contexts) — versus `22.661M/p` observed. Because immediate-reset replay omits drain turns, dispatcher startup, Root supervision, checkpoint transfer, and recovery overhead, we conservatively budget **`8–12M/p`** for the first qualified `D3` deployment (treating `5–8M/p` as a mature stretch hypothesis) and **`~17M/p` or lower** for simplified single-coordinator `dispatch sync`.

---

## 4. Converged Phase 6 Implementation Specification (`P6.1`–`P6.5`)

### `P6.1` — Deployment Integrity & Scholarly Completeness (P0 — Release-Blocking)

**1. Compiled-In Binary Capability Gate (No Static Hash Manifest):**
- **Files:** `R/main.rs:264–285`, `Z/check.rs:2329–2336`, `Z/contract.rs:83–105,307–315`, `src/main.rs:2279–2299`, `C:375–378,517–527,3152–3163,3170–3268,3378+`.
- **Design:**
  - Extend `zt-digest version -Workflows` JSON with a small, contract-level `"capabilities": [...]` array (e.g., `bridge-grouped-cli-v1`, `term-cards-evidence-v2`, `empirical-tables-index-v1`, `formal-authored-base-v1`, `cited-completeness-v1`, plus optional `bridge-v3-projection-v1` required only when `br-v3` is enabled) and expose embedded `zt_check` contract version.
  - Add `zt-check --version-json` reusing `Z/contract.rs` capability definitions (checking both standalone `zt-check` and the embedded `zt-check` inside `zt` and `zt-digest`, per `Cargo.toml:23` and `tools/zt-digest/Cargo.toml:26`). Extend `zt version --json` (`src/main.rs:2279–2299`) only where archive-side batch/operation contracts change.
  - Implement one shared Python `check_binary_capabilities()` gate called by `preflight`, `prepare`, and `resume`. **Fail and return immediately BEFORE backup creation (`C:3219–3236`)** if any required capability is missing, and close/reopen any running batch process if the deployment changes (`C:375–378,517–527`).
  - Record resolved executable paths, versions, capabilities, and actual SHA-256 hashes in `preflight.json` and run reports for forensic provenance (never as a static blocking equality manifest). *(Honesty note: capabilities guarantee contract compatibility, not 100% freshness against patch-level bugfixes; retain `workflow-principles.md:198–204`'s prohibition against rebuilding `zt-digest` underneath an active resumable run.)*

**2. Cited Bibliography Completeness & Numbered-Citation Repair (P0):**
- **Files:** `R/cited.rs:151–228,384–430,644–697,761–796,848–857,1203–1214`, `R/cited_cards.rs:392–432,571,1046`, `P/cited-steps.ps1:127–134,153–177`, `C:6380–6421,9812–9816,9863–9870`.
- **Design:**
  - Detect unconsumed terminal bibliographies — including **headingless numbered lists** (`kahneman2010high`), **interrupted lists with OCR duplication** (`schlenker2009nonlinear`), and **original bilingual source fallback** when `book.zh.md` omits references (`obermeyer2019dissecting`), preserving exact source line references.
  - Recognize supported numbered in-text citation spans such as `(5–8)` and `ref. 9` across `cited.rs` and `cited_cards.rs`.
  - **Zero-row guard:** When a Cited plan yields `0` rows, run a deterministic source scan for terminal reference/numbered-entry candidates; refuse silent zero-row settlement or cached bypass (`cited-steps.ps1:153–177`, `C:9812–9816`) unless an explicit evidence-backed no-bibliography disposition is recorded.
  - **Year-suffix matching (`R/cited.rs:644–697`):** Resolve `1978a` vs `1978` through bibliographic author+year identity and ambiguity handling — **never** blindly matching every `1978a` mention onto a `1978` row when an author has multiple works in the same year.
  - **Regression fixtures (from original pre-repair sources, NOT post-`889eaa50` reading copies):** `kahneman2010high` (`23` rows / `26` places), `obermeyer2019dissecting` (`45` / `53`), `schlenker2009nonlinear` (`24` / `33`, preserving the 1 bibliography-only entry), plus one genuine no-bibliography negative fixture.

**3. Deterministic Dry-Run & Scanner Fixes (Keep Existing Logo Fix Untouched):**
- **Skeleton R5 (`R/skeleton.rs:411,460,518,566`, `Z/core.rs:1901,3073–3086`):** Share rendered-text checking so `skeleton` dry-run catches R5 empty-verb fillers (`加以`/`作出`) at Step 5b instead of late Step 6.
- **Currency vs. Math Scanner (`R/term_cards.rs:228–231,2200–2206`, `Z/text.rs:1155–1170,2198+`):** Reuse the escape-aware math scanner so `$100,000 ... \$` currency prose is not misclassified as mathematical formulas.
- **Decorative logos (`R/finalize.rs:1420–1445,2433–2445`, `R/figures.rs:96–108`):** Already addressed in `0d39c19c` (distinguishing decorative marks from labeled figures); qualify with regression tests and do NOT add a blanket `kind == "logo"` exclusion.

### `P6.2` — One Usable Scheduler (`dispatch sync`)

- **Files:** `C:1130–1168,1808–1876,1972–2071,2177–2369,2447–2552,3669–3737`, `E:1025,1088,1129,2001–2017,2111–2116`, `K:43–58,122,175,356`, `docs/agents/zt-econ-digest-swarm-job-map.md:59–63`, `references/job-map.md:59–63`, `test_phase5_dispatch.py`.
- **Single Normal Interface (Delete Legacy 3-Command Procedure & `coord_dispatch.py`):**
  ```text
  dispatch sync
    --run-root <scratch>
    --ownership-generation <N>
    --request-id <stable UUID>
    [--manifest <manifest>]
    [--recovery <request.json>]
    [--observation <raw-host-observation.json>]
    [--reserve]
  ```
  - **One observation transport (no multi-flag surface):** Accept native host results (`swarm(add)` launch outputs, `swarm(status)`, board `[done]` receipts with `attempt_key`, confirmed kills) directly in one small `--observation` file (or version-checked read-only host adapter where supported). Never ask the coordinator to supply `manifest_id`, `manifest_generation`, `attempt`, `child_keys`, synthetic `then` events, output hashes, or `"faults: 0\n"` strings — `dispatch sync` derives all internal state authoritatively from the reserved slot.
  - **Compact default response (move full status dump behind `--verbose`):**
    ```json
    {
      "request_id": "...",
      "state_version": 42,
      "retire": ["w-..."],
      "launches": [
        {"action": "add", "name": "w-...", "model": "gemini-helium-high", "brief": "spec_file: ..."}
      ],
      "held": 8,
      "pending": 14,
      "stage_complete": false
    }
    ```
    Include `conversation_id` only for warm `continue` handoffs, and emit `joins`, `obligations`, `warm_waiting`, or `drain` only when non-empty/actionable.
  - **Hard Safety Invariants Preserved & Hardened:**
    1. **Attempt-key completion identity (`C:1808–1813,1837–1839`):** Reject bare `host_name` as completion authority (prevents delayed Organize completion from colliding with a warm Skeleton continuation sharing `host_name` + `conversation_id`). A board `[done]` triggers verification; it never proves success.
    2. **Host-backed UUID + membership binding (`C:2177–2192,2308–2369`):** Validate UUID syntax AND verify agreement between assigned `host_name` and `conversation_id` from authenticated host launch results or version-checked native roster (`.system_generated/swarm/members.json` / subagent record), making the `mw-34` 1-char typo mechanically impossible. Hold unresolved launches as `AMBIGUOUS_LAUNCH` until reconciled.
    3. **Authentic native verification & reusable tool receipts (zero fabricated evidence):**
       - *Ordinary draft:* validate expected outputs via the one canonical resolver (honoring `output_spec` for `post-import` at `C:3669–3680,3732–3736`), schema validity, and current assignment/input binding.
       - *Native-prechecked draft:* accept tool-produced check evidence bound to the exact resulting outputs; if missing/stale, run the single narrow read-only native check **outside the dispatch lock** once and verify unchanged output binding on commit.
       - *Direct archive writer:* require committed native mutation receipt or independently verified archive postcondition (never replay mutations to fabricate evidence).
       - *Deferred Card Cycle join / ordered `then` / promoted math row:* require genuine native join output, ordered continuation outputs, and current row-bound review verdict.
    4. **Idempotent request replay (NO arbitrary last-64 eviction):** Retain committed `sync_requests` identities for the resumable run (`C:2483–2493`, `test_phase5_dispatch.py:295–307`), store compact responses, reject conflicting reuse, and archive on run seal. Keep privileged D3 `supersede` outside ordinary worker observations (`C:2502–2503`).
  - **Doc & Naming Fixes in the Same Change:** Replace `next → record → reconcile` in `K:43–58` and both job maps (`:59–63`) with `dispatch sync`; replace `ms3+` at `K:54` with concrete `ms3`, `ms4` matching `C:5509`; retain `step5c-figures` `archive_pin` propagation (`C:10293–10300`) with regression coverage.

### `P6.3` — High-Return Worker Corrections (Build First, Fill Only Real Gaps)

First rebuild and install `0d39c19c` (`zt`, `zt-digest`, `zt-check`) so `P5.5`, `P5.6` Rust, `P5.7`, `P5.8`, `P5.12`, `P5.13`, `P5.14`, and `P5.15` are live, then close four concrete remaining gaps:

1. **Promoted-Math Evidence Pointer & Per-Row Verdict Binding:**
   - **Files:** `P/dsh-term-card-instructions.zh.md:13,21–40`, `W:295–298`, `R/term_cards.rs:3321,3463,3814–3844`, `P/term-steps.ps1:254–273`, `P/tests/term-steps.tests.ps1:295–316`.
   - `P5.14` local-equation/notation enrichment (`R/term_cards.rs:1204–1217,2374–2449`) is already landed. Add one concise rule to both worker instructions: when promoting a concept row to math, verify the defining relation and derivation against supplied evidence; if incomplete, read the original section via its occurrence pointer, apply the full math checklist, distinguish supplied premises from added steps, and review the final corrected row. Remove the contradictory cross-conversation sentence at `dsh-term-card-instructions.zh.md:33`.
   - **Fix same-round verdict rebinding:** Expose existing per-row review bindings (`R/term_cards.rs:3814–3844`) in final precheck and bind each self-verdict to its row+render hash. At finish (`term-steps.ps1:254–273`), preserve approval when a *different* row in the same file is edited, and invalidate approval ONLY when the approved math row itself changes.
2. **Identified-Write `base_fingerprint` Consistency:**
   - **Files:** `C:1781–1788`, `R/model/compiler.rs:3546,8611–8673`, `R/calls.rs:904–920,1342–1349`, `src/batch.rs:424–477`, `W:192–199`.
   - Never emit `operation_prefix` without concrete authored `base_fingerprint` values. Render identified-edit instructions only when snapshot + bases are present; verify all eligible split/close repair packets include them after rebuilding `0d39c19c`.
3. **Settings Uncovered-Symbol Diagnostics & Formal R2 Discipline:**
   - **Files:** `src/model/formal.rs:379–435`, `Z/post_digest/settings.rs:1128–1140`, `R/model/compiler.rs:910–929,7697–7726,8494–8514`.
   - Propagate already-computed uncovered-symbol evidence (offending equation address, normalized missing symbol, notation Card address, relevant existing row) into settings repair packets so workers stop reading Rust source. Use the existing R2 defect classifier (`compiler.rs:910–929`) for diagnostics while preserving full independent formal R1/R2/R3 review.
4. **Empirical Table Extraction & Consistent R1 Metadata Repair (`0.5–1.0M/p` Honest Budget):**
   - **Files:** `R/model/tables.rs:337–430,634–703`, `R/model/compiler.rs:2640–2734,3263,3425–3445,5033–5038,7363–7387`, `R/model/empirical.rs:327–345,430–446,763–785`, `P/dsh-empirical-review-instructions.zh.md:13–15,25,35`, `C:3754–3802`.
   - **Critical consistency constraint (`empirical.rs:772–785`):** `table_evidence_issue` enforces that table-owned estimate numeric lines match the selected parsed table cell. Therefore: (a) qualify rebuilt `tables.rs` pre-table note & uncertainty extraction first against fixtures (`kahneman2010high/sections/s02.md:35–37`, `rajan2003great/sections/s14.md:29–31`); (b) permit R1 `mre` to fix source-verifiable metadata within `ALLOW` where native evidence agrees; (c) when parsed table evidence itself is wrong, update the underlying evidence and regenerate the dependent estimate consistently rather than letting R1 write lines the compiler will later reject; (d) keep numerical discrepancies, OCR uncertainty, ambiguous cells, and structural repairs `open > 0`; (e) reuse the existing review receipt without mandating a new `table_corrections` schema unless a concrete consumer requires it.

### `P6.4` — Qualified Bounded Horizontal Expansion (`LE`)

- **Files:** `C:52–119,2995,4734–4773,4917–4932,5056–5074`, `K:71–75`, job maps.
- **Locked Policy Table:**
  - **Qualify first (Tier 2 matched trials):** `br 2×24/L` (priority 1, blinded yield & coverage audit), `te 2×/M`, `cl 4×/S` *(only AFTER `P6.1` Cited completeness passes)*, `cbf 3×/S`.
  - **Secondary controlled trial:** `mrf` R1 `2×18/M`.
  - **Preserve existing bounds:** `tc-math 4×8/M`, `mre 2×24/M`, `dg` existing 3/4-group `260 KiB` pilot (do not alter thresholds).
  - **Hold (do not widen in Phase 6):** `mr2` (cost rose with `k`), `fr` (`~80 KiB` native jobs, low ROI), `fig`, `ef`, `fg`, and all protected authoring/review pools (`tc-concept`, `mw`, `cb`, `ma`, `mb`, `mm`, `mc`, `ms*`, `md`, `msf`, `lc`, `mcr`, `cc`, `pd`).
  - **Defer until first wave qualifies:** `br-v3 3×36/L`, `te-3x`, `cbf-4x`, `tc-math-5x`, `cl-6x`, and residual `emfix` bundling (measure post-`P6.3` residual volume first).
- **One Production Policy Rule:** Separate width vs. cross-book composition (`C:4924–4926`) during qualification where practical. Once a pool qualifies, promote it directly into the default production policy table and remove `--widen primary` from normal production instructions (keeping only an independently reversible per-pool switch for qualification and regression isolation).

### `P6.5` — Bounded Coordinator Context (`D3`)

- **Files:** `C:2195–2247`, `K:60–70`, `test_phase5_gate0.py`, job maps.
- **Architecture:** Reuse the existing drained-rotation state machine (`ACTIVE → DRAINING → QUIESCENT → CHECKPOINTED → SUPERSEDED`) on top of `P6.2`'s identical `dispatch sync` interface — **no new scheduler abstraction**:
  - One active ephemeral stage dispatcher at a time; Root exclusively owns archive commits (`apply`/`publish`/`finish-batch`), all-book barriers, substantive R3+ escalations, and `same: true` dialogue audits.
  - Trigger `ACTIVE → DRAINING` at **40 planner calls or 115,000 estimated prompt tokens**; stop refilling, resolve ambiguous launches, confirm all retirements, and checkpoint unresolved recovery obligations/escalations cleanly (`QUIESCENT → CHECKPOINTED`). Root advances `ownership_generation` (`supersede`) and launches the successor.
  - **Strict activation gate:** Execute real Antigravity-host Gate 0 qualification (1 dispatcher + 2 helpers) before enabling `D3` on production runs. **Do NOT hardcode a 5-book auto-enable threshold** before measuring the real host crossover; if host qualification fails, stay cleanly in single-coordinator mode on the identical `dispatch sync` command.

---

## 5. Explicit Deletion, Simplification & Anti-Over-Engineering Ledger

To keep Phase 6 compact, maintainable, and easy for a future agent to implement, Antigravity and Astra explicitly **deleted or excluded 17 over-defined or low-ROI items**:

| # | Deleted / Excluded Item | Why Excluded |
|---:|---|---|
| 1 | Static executable SHA-256 release manifest | Creates maintenance drift on mid-run bugfix rebuilds; replaced by compiled-in capabilities + logged hashes (`P6.1`) |
| 2 | New `dispatch tick` CLI command | Parallel scheduler surface; existing `dispatch sync` (`C:2447–2552`) is sufficient once made ergonomic (`P6.2`) |
| 3 | Coordinator-authored `_tmp_events.json` & output hashing | Scheduler already owns slot metadata and canonical output resolution (`P6.2`) |
| 4 | Multi-flag observation CLI (`--launched`/`--done`/`--retired`/`--status`) | Competing parsing/validation surfaces + host-name collision on warm handoffs; use one compact `--observation` transport (`P6.2`) |
| 5 | Fabricated `"faults: 0\n"` & synthetic `then` reconstruction (`coord_dispatch.py`) | Invalidates completion authority; replaced by authentic native/tool receipts (`P6.2`) |
| 6 | Full held-worker status dumps on routine sync | Unnecessary coordinator prompt bloat; return actionable deltas only (`P6.2`) |
| 7 | Arbitrary last-64 `sync_requests` eviction | Breaks cross-generation idempotent replay safety (`test_phase5_dispatch.py:295–307`) |
| 8 | New promoted-math classification stage / second worker | `P5.14` local-equation enrichment already landed in `0d39c19c`; fix pointer instruction & verdict rebinding instead (`P6.3`) |
| 9 | Math Term length, symbol, or derivation quotas | Encourages padding and unsupported prose |
| 10 | Blanket `mre` metadata overrides without table-cell alignment | Conflicts with `R/model/empirical.rs:772–785` cell validator |
| 11 | Mandatory new `table_corrections` receipt schema | No demonstrated independent consumer; reuse existing receipt |
| 12 | Digest 4-group threshold relaxation | Pilot already ran; `0/122` groups qualified at `48 KiB` (`min = 58.5 KiB`) |
| 13 | Formal `mr2` widening & `fr`/`fig`/`ef`/`fg` widening | `mr2` cost rose with `k`; `fr` native jobs `~80 KiB`; `fig`/`ef`/`fg` low ROI |
| 14 | Premature `br-v3 3×36/L` production enablement | Requires matched `2×24/L` quality baseline first |
| 15 | Mandatory `emfix` bundling before measuring post-`P6.3` residual | Premature before rebuilt `tables.rs` + `mre` fixes shrink residual volume |
| 16 | Post-dialogue estimand ML/heuristic classifier | Stage cost is `0.234M/p` (`0.36%` of run) — low return |
| 17 | Dedicated rewrite/split of 593 KB `zt_digest_swarm_core.py` | File size does not drive runtime tokens; simplify coordinator-facing surface first and extract modules only when an edit benefits |

---

## 6. Two-Round Antigravity ↔ Astra Adversarial Debate & Refutation Record

Both models independently audited `E:\zet`, `0d39c19c`, `889eaa50`, installed executables, `C`, `E`, `K`, `W`, `S`, and all `1,065` `6b6ae35f` transcripts across two rounds (`ASTRA_SESSION=01a2d272-5490-7053-9313-4b64db2fffbc`).

### 6.1 Verified Astra Catches Adopted by Antigravity

| # | Astra Finding (Independently Verified) | Impact on Final Phase 6 Design |
|---:|---|---|
| **A1** | **P0 quality failure:** 3 complete reference lists (`kahneman2010high` 23/26, `obermeyer2019dissecting` 45/53, `schlenker2009nonlinear` 24/33 = 92 rows / 112 places) silently omitted with `100%` coverage | Elevated to `P6.1` release-blocking P0 before any `cl` widening |
| **A2** | `dispatch_sync` already exists (`C:2447–2552`); `coord_dispatch.py:105–154` fabricated `"faults: 0\n"` evidence; `mw-34` had a 1-char UUID typo (`6ee3` vs `6ee9`) accepted by `C:2177–2192` | Replaced new `dispatch tick` with ergonomic `dispatch sync` upgrade, attempt-key + host-roster binding, and authentic native receipts (`P6.2`) |
| **A3** | Exact causes of 107 Rust source reads (`operation_prefix` without `base_fingerprint` in `20/23` `ms`+`mc` workers; missing uncovered-symbol details in `4/5` `msf` workers) | Targeted `P6.3` directly at authored bases and settings diagnostic propagation |
| **A4** | `P5.14` already landed (`R/term_cards.rs:1204–1217`), `dg` pilot already ran (`0/122` groups `≤48 KiB`), `finalize.rs:1420–1445` already handles decorative logos, and `term-steps.ps1:254–273` has a same-round verdict-rebinding bug | Cut 3 redundant workstreams and added exact per-row verdict-binding fix (`P6.3`) |
| **A5** | Bridge `k=1` vs `k=2` yield (`0.617` vs `0.410`) + source coverage (`44.3%` vs `35.1%`) warning; `mr2` cost rising with `k` (`64.8→69.2→81.9k`); `fr` native jobs averaging `~80 KiB` (not summary size); `emfix` pure metadata share = `28/54` (`0.829M/p`, not `1.5M/p`) + `empirical.rs:772–785` validator conflict | Tightened `P6.4` widening table, held `mr2`/`fr`/`br-v3`, grounded `P6.3` empirical fix & honest `0.5–1.0M/p` budget |
| **A6** | Refuted unsafe last-64 `sync_requests` eviction (`test_phase5_dispatch.py:295–307`) and bare host-name `--done` collision on warm Organize→Skeleton continuations | Preserved idempotent replay history and locked `attempt_key` completion identity (`P6.2`) |

### 6.2 Verified Antigravity Pushbacks & Discoveries Adopted by Astra

| # | Antigravity Finding / Pushback | Converged Resolution |
|---:|---|---|
| **G1** | Refuted Astra's static SHA-256 binary release manifest as over-engineered and incompatible with mid-run bugfix reinstalls (`workflow-principles.md`) | Replaced with compiled-in capability checks (`zt-digest version -Workflows`, `zt-check --version-json`, `zt version --json`) + logged SHA-256s (`P6.1`), explicitly noting compatibility vs. patch freshness |
| **G2** | Proved existing `dispatch_sync` (`C:2447–2552`) still forces manual `--events`/hash shims unless redesigned ergonomically | Upgraded `dispatch sync` to take compact raw host observations, construct all internal events/hashes server-side, and emit compact actionable deltas (`P6.2`) |
| **G3** | Identified job-order priority bias in Bridge `k=1` vs `k=2` (`0/25` `br-001` paired; mixed-book mean job number `1.895` vs `3.500`) | Framed yield gap as confounded observational warning (alongside Astra's `0.583` vs `0.410` reweighted check) requiring a frozen matched `2×24/L` trial before default promotion (`P6.4`) |
| **G4** | Surfaced initial `6b6ae35f` forensic regression (`+7.80M/p`, coordinator `+4.96M/p` / `715` dispatch cmds, unbuilt binaries, `emfix` permission mismatch, promoted-math thinning, and dialogue low ROI) | Anchored the five-deliverable Phase 6 structure and 17-item anti-over-engineering exclusion list |

---

## 7. Lean Tier 0–3 Qualification Protocol & Scholarly Quality Gates

All qualification tests run against **frozen, pre-repair source inputs** on a **copied archive box** (`D:\zt` live archive untouched):

| Tier | Scope | Mandatory Exit Gate |
|---|---|---|
| **Tier 0 — Real-Host D3 & Scheduler** | Existing 13 synthetic Gate 0 cases + **1 real Antigravity stage dispatcher & 2 helpers** (no archive mutation) | Verified launch identity, board delivery, ownership fencing, recovery, drain (`40` calls / `115k`), checkpoint with pending obligations, and rotation. Failure keeps single-coordinator mode cleanly on identical `dispatch sync`. |
| **Tier 1 — Deterministic Regression Suite** | Rust (`cargo test`), Python (`pytest`), and PowerShell (`term-steps.tests.ps1`, `cited-steps`) using historical fixtures | (1) Capability gate fails before backup on missing capability; (2) 3 Cited P0 fixtures (`kahneman2010high` 23/26, `obermeyer2019dissecting` 45/53, `schlenker2009nonlinear` 24/33, from original pre-repair sources) + 1 negative no-bibliography fixture pass; (3) Skeleton R5, currency `$`, year-suffix disambiguation, and decorative-logo fixtures pass; (4) `dispatch sync` rejects mismatched UUID, delayed warm Organize completion, stale/fabricated check receipts, and conflicting replay; (5) `term-steps.ps1` preserves verdict on sibling-row edit and invalidates on same-row edit; (6) `tables.rs` passes `kahneman2010high/s02:35–37` & `rajan2003great/s14:29–31`. |
| **Tier 2 — Frozen Matched Replays** | Same frozen packets, plans, and Helium settings on copied box: (a) `br` `k=1` vs `2×24/L` (early + late packets), (b) `te 2×/M`, `cl 4×/S`, `cbf 3×/S`, (c) secondary `mrf 2×18/M`, (d) rebuilt `P6.3` worker behavior (`tc`, `ms`/`msf`/`mc`, `mre`) | Lower gross per native unit with zero critical scholarly regressions; blinded Bridge review verifies no systematic increase in missed valid opportunities, unjustified links, misattribution, or cross-book contamination; width vs. cross-book effects isolated where practical. |
| **Tier 3 — Integrated Copied-Box & Full Batch** | 3 stratified copied-box papers (exposing integration faults), followed by a comparable production batch | Full archive & scholarly gates pass (`verify_report.json` `ok: true`, complete Cited coverage, authentic receipts, measured coordinator + worker totals meeting §8 targets). |

**Non-negotiable scholarly acceptance gates:** Complete bibliography and citation-place coverage; zero unexplained omissions on structural verification; source-supported empirical metadata with unchanged numerical fidelity; sound formal mathematical premises, derivations, notation, and attribution; no systematic loss of valid Bridge opportunities; zero unauthorized writes, unresolved review defects, or duplicate mutations; and clean final link integrity, coverage, and idempotence (`term-link -PlanOnly changed=0`). Richness metrics and review funnel percentages are tracked as **diagnostics only**, never turned into quotas.

---

## 8. Token Targets & Mandatory Reporting Convention

Conditional on comparable workloads and restored Cited coverage (planner-only convention across all four historical baselines):

| Metric | `6b6ae35f` Baseline | Phase 6 Single-Coordinator Gate (`P6.1`–`P6.4`) | Phase 6 Qualified `D3` Gate (`P6.1`–`P6.5`) |
|---|---:|---:|---:|
| **Gross / Paper** | 65.502M | **≤ 60.0M** *(indicative 56–60M)* | **≤ 53.0M** *(indicative 47–53M)* |
| **Gross / 25 Papers** | 1,637.55M | ≤ 1,500M | ≤ 1,325M |
| **Reduction vs. `6b6ae35f`** | — | **≥ 8.4%** | **≥ 19.1%** |

**Mandatory evaluation reporting fields (every Tier 2/3 run):**
1. Separate **uncached input**, **cache read**, **output**, and **gross** totals.
2. Separate **Root**, **dispatcher(s)** (including drain, startup, handoff, recovery), and **worker** subtotals.
3. Planner calls, compactions, failed attempts, and recovery volume (`emfix`, `ms3+`, `mcf`, `mcr2`).
4. Normalized rates: gross per paper, per card, per formal part, and per native pool unit (`br` source & verified bridge, `tc` row, `mre` card, `mrf` part), plus workload composition and restored Cited volume.
5. Never sum overlapping savings estimates across coordinator reduction, worker reduction, and fewer failed checks.

---

## 9. Ordered Implementation Checklist for the Future Agent

Execute strictly in order (`P6.1 → P6.5`); do not bundle speculative expansions into P0 fixes:

1. **Step 1 (`P6.1` Rust + Build + Capability Gate):**
   - Implement compiled-in capabilities in `R/main.rs:264–285`, `Z/check.rs:2329–2336`, `src/main.rs:2279–2299`, and early-failing `check_binary_capabilities()` in `C:3152–3268` (logging executable paths & SHA-256s).
   - Implement Cited bibliography completeness, bilingual fallback, numbered citation spans, zero-row guard, and year-suffix disambiguation (`R/cited.rs`, `R/cited_cards.rs`, `P/cited-steps.ps1`, `C:6380–6421,9812–9870`); align Skeleton R5 (`R/skeleton.rs`) and currency/math scanner (`R/term_cards.rs`, `Z/text.rs`).
   - Run full `cargo test` across `zt`, `zt-digest`, `zt-check`, then **build and install ALL THREE release executables (`zt`, `zt-digest`, `zt-check`) into `C:\Users\chenx\.cargo\bin\`** and verify `preflight` reports all required capabilities and matching embedded `zt-check` versions.
2. **Step 2 (`P6.2` `dispatch sync` Ergonomics & Doc Cleanup):**
   - Upgrade `C:2177–2552` and `E:2001–2116` so `dispatch sync` accepts compact `--observation`, enforces `attempt_key` + host-roster UUID binding, resolves canonical outputs (including `post-import` `output_spec` at `C:3669–3737`), validates/reuses authentic native receipts (running narrow checks outside the lock only when missing/stale), preserves idempotent `sync_requests`, and returns compact actionable deltas.
   - Update `K:43–58,122,175,356` and both job maps (`:59–63`) to document ONLY `dispatch sync` and concrete `ms3`/`ms4` recovery names; add all new dispatch regression tests to `test_phase5_dispatch.py`.
3. **Step 3 (`P6.3` High-Return Worker Corrections):**
   - Add the promoted-math evidence pointer rule and remove the contradictory line at `P/dsh-term-card-instructions.zh.md:33`; implement per-row review-binding verification in `R/term_cards.rs:3814–3844` and `P/term-steps.ps1:254–273` with dual sibling/same-row tests.
   - Verify rebuilt `0d39c19c` repair packets supply `base_fingerprint` whenever `operation_prefix` is emitted (`C:1781–1788`, `R/model/compiler.rs:8611–8673`), propagate uncovered-symbol evidence to settings repair packets, and align `mre` metadata correction with `R/model/empirical.rs:772–785` cell validation after qualifying rebuilt `tables.rs`.
   - Rebuild and reinstall if Step 3 touched Rust, update affected `docs/wiki/*.md` block docs (`node ~/.claude/skills/project-wiki/scripts/wiki.mjs check`), and pass all Tier 1 regressions.
4. **Step 4 (`P6.4` Matched Widening Qualification):**
   - Run Tier 2 frozen matched trials on a copied box for `br 2×24/L`, `te 2×/M`, `cl 4×/S`, `cbf 3×/S` (and secondary `mrf 2×18/M`). Promote only qualified pools into the default production policy table and remove `--widen primary` from normal workflow docs.
5. **Step 5 (`P6.5` Real-Host `D3` Gate 0 & Tier 3 Verification):**
   - Run real-host Gate 0 (1 dispatcher + 2 helpers) with full lifecycle accounting; if Gate 0 passes, run Tier 3 integrated 3-paper copied-box verification followed by a comparable batch, reporting all §8 metrics and verifying `≤60M/p` (single-coordinator) or `≤53M/p` (qualified `D3`) with zero scholarly regressions.
