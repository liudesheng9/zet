# Helium Economics Digest Swarm — Phase 4 Measured Effectiveness Audit & Phase 5 Token-Efficiency Proposal and Design Combination

Owner: Xingtong Chen  
Date: 2026-12-30  
Status: Converged Engineering Proposal & Design Combination (Read-Only; Implementation Deferred)  
Repository Baseline: `E:\zet` (`HEAD bad8b120` + 8 mid-run Rust bugfix files in working tree; installed skill at `C:\Users\chenx\.gemini\config\skills\{_shared,zt-econ-digest-swarm}`)  
Runs Audited: `27db3d1b` (Phase 2 baseline, 20 papers, 949 agents, documented) → `7692c73c` (Post-Phase 3, 20 papers, 821/821 transcripts reconciled) → `61e8eee4` (Post-Phase 4, 23 papers, **844/844 transcripts independently reconciled**)  
Joint Review Record: Three-turn adversarial forensic audit and design sign-off between Antigravity and Astra (`gpt-6.3-astra`, high effort, standard tier, read-only; sessions `01a2c605-b733-7bd0-ba47-b451934ce871`, `01a2c619-8566-7970-98ff-f0753e4c5ae8`, `01a2c627-987d-78d0-8568-c16ab1466244`)  
Chinese Edition: [`docs/econ-digest-helium-token-efficiency-phase5-proposal.zh.md`](econ-digest-helium-token-efficiency-phase5-proposal.zh.md) (shared IDs `P5.1`–`P5.18`, shared tables, and matching sections `§1`–`§9`)

---

## Executive Summary

**Did Phase 4 (`bad8b120`) improve token efficiency?** **Yes — modestly in raw observed tokens, meaningfully once operational regressions are separated, and with large unrealized savings because Phase 4B and Phase 4C were never activated in the live run.** Across the 23-paper post-Phase 4 Helium run (`61e8eee4`, `verify_report.json`: `ok: true`, `residual: 0`), gross token expenditure fell from **59.972M/paper** (`7692c73c`, Phase 3) to **57.704M/paper** — an observed reduction of **−2.268M gross tokens/paper (−3.78%)**, bringing cumulative observed savings since Phase 2 (`27db3d1b`, `83.818M/paper`) to **−26.114M gross tokens/paper (−31.16%)**.

Three transparent reporting layers reconcile the exact Phase 4 savings:

| Reporting Layer | Phase 3 (`7692c73c`, 20p) | Post-Phase 4 (`61e8eee4`, 23p) | Delta / Paper | % Change |
|---|---:|---:|---:|---:|
| **Observed gross tokens** *(all `PLANNER_RESPONSE`)* | **59.972M** | **57.704M** | **−2.268M** | **−3.78%** |
| **Mid-run Rust bugfix-adjusted** *(symmetric heuristic: −8.557M P3, −20.453M P4)* | 59.544M | 56.815M | **−2.729M** | **−4.58%** |
| **Bugfix + omnibus-brief regression sensitivity** *(431 full reads of 41 KiB `worker-briefs.md` after compaction #1; 7k–11k tok/exposure, central 10k = 2.36M/p)* | 59.544M | **54.22–55.16M** *(central ~54.45M)* | **−4.38 to −5.33M** | **−7.4% to −8.9%** |

*(Causal caveat: `7692c73c` and `61e8eee4` have zero overlapping papers and materially different workloads — `61e8eee4` had `−28.3%` fewer model parts/paper, `−3.9%` fewer cards/paper, `+13.7%` more terms/paper, and `+38.5%` more verified bridges/paper. Observed card-normalized gross was flat at `210.5k → 210.7k`/card. The conditional `~54.45M/p` sensitivity aligns with Phase 4's documented `54M/p` single-coordinator fallback band, but is not an isolated causal treatment effect.)*

**Why Phase 4 stopped at `57.70M/p` instead of reaching `44–51M/p`:**
1. **Operational noncompliance and a P0 model-routing bug blocked Phase 4B & 4C:** Zero calls were made to `stage-checkpoint`, `project-wave`, `bind-conversation`, `recovery-specs`, `--widen`, or D3 sub-coordinators. Crucially, Astra proved `_swarm_worker_model` (`core.py:1012–1022`) defaults **629/641** projected specs to `gemini-4-hydrogen-high` instead of the run's Helium model, while 438 post-compaction launch prompts leaked the 40,996-byte omnibus `worker-briefs.md` into 433 workers (~2.36M/p wasted).
2. **Phase 4A delivered genuine engineering wins alongside concrete remaining sinks:** `P4.11b` read projections cut `ByteOffset` reads `314 → 17` (`13.35M → 0.81M` cache, −93.9%), `P4.3` cut `zt-digest call` schema errors `168 → 16`, `P4.12` eliminated `mb` `search_cards` (`47 → 0`) and SQLite Error 13, and `P4.5`/`P4.6` reduced empirical R1 open packets `50.0% → 29.21%` (`143 → 75` open cards). Yet **three dominant sinks remained largely unreduced**: the single Neon High coordinator (`17.705M/p`, 33.4% of all cache), Term Cards (`7.983M/p`, #1 worker sink, where **315/541 precheck turns failed** with **2,884** `R2/R4/R5/R3` prose faults — including **234** on verbatim `「…」` book quotes — and **336** cascading invalid-JSON lines), and disabled horizontal widening (leaving Bridge at `88.7%` singletons under `M = 160 KiB` because two `85 KiB` packets total `170 KiB`).

**Converged Phase 5 Architecture (`P5.1`–`P5.18`, Four Disciplined Phases):**
- **Phase 5A (`P5.1`–`P5.9`):** Make execution reproducible and fix verified correctness bugs first — freeze run `executor_model`, strip worker-facing `brief_ref`/legacy `skills`, consolidate and delete the four unused Phase 4B CLI stubs into one unified `dispatch next / record / reconcile` lifecycle, shorten read-projection paths (`rp/<short-digest>/01.md`), fix Bridge advisory `R6` promotion + add grouped precheck/lookup, fix Term Card prose/quote/JSON precheck churn (Option B verified-span exemption + exact Rust-aligned micro-rules + activate existing grouped `-Jobs` precheck), fix the P0 `card.rs:2365–2399` stale-join & retry bug, add `model_map.rs` schema output + frozen `ef` event index, and repair telemetry.
- **Phase 5B (`P5.10`–`P5.11`):** Qualify bounded horizontal expansion (`LE`) cleanly — immediate 6-pool draft-only widening (`−92` workers in replay: `br 2×24/L`, `te 2×/M`, `cl 4×/S`, `cbf 3×/S`, `fr 2×/M`, `tc-math` residual `4×8/M`) plus separate controlled pilots for a deterministic book-aware Digest bucket estimator (`−3` W reference, `260 KiB` cap), strict `2×18/M` formal `mr-formal`/`mr2-formal` pairing (`−16` W), selective `cb` 5th-orphan-part execution split under one native job, light `te 3×/M`, and cross-book `cbf 4×/S`.
- **Phase 5C (`P5.12`–`P5.16`):** Restructure high-cost evidence without adding dual-source-of-truth abstractions (we explicitly dropped both a separate proof JSON record and a secondary general book evidence index) — book-level `tables-index.json` with full `rowspan`/`colspan` grid & pre/post-table notes (followed by `mre` residual `2×24/M`), formal repair snapshot polish + `calls.rs` compact mutation receipts, lean Term Card mathematical-risk evidence enrichment (`+` post-fix `5×8/M` pilot), adaptive Cited Cards argumentative windows, and Bridge `compact-v3` bundle-level candidate deduplication + 3-way packer (`40–42` W experimental target).
- **Phase 5D (`P5.17`–`P5.18`):** Qualify **bounded-context Ephemeral Stage Sub-Coordinators (`D3`)** via an expanded Gate 0 suite, using drained intra-stage rotation (`ACTIVE → DRAINING → QUIESCENT → CHECKPOINTED → SUPERSEDED`, triggered at 40 calls or 110–120k prompt) with Root-exclusive archive commits, barriers, and escalations.

| Planning Scenario | Workers M/p | Root + Dispatchers M/p | Combined Gross M/p | vs. `61e8` (`57.70M`) | vs. Phase 2 (`83.82M`) |
|---|---:|---:|---:|---:|---:|
| **Post-Phase 4 Observed (`61e8eee4`)** | 40.00 | 17.70 | **57.70** | — | −31.2% |
| Corrected execution (current single coordinator) | 37–38 | 16–17 | **53–55** | −4.7% to −8.1% | −34% to −37% |
| Qualified 5A–5C workers, single-coordinator fallback | 34–37 | 12–15 | **46–52** | −9.9% to −20.3% | −38% to −45% |
| **Phase 5 Primary Integrated Target (first D3)** | **34–36** | **7–10** | **42–46** | **−20.3% to −27.2%** | **−45% to −50%** |
| **Phase 5 Ambitious Qualification Target** | **31–34** | **6–8** | **38–42** | **−27.2% to −34.1%** | **−50% to −55%** |
| Stretch Scenario *(requires strong formal & `tc` wins)* | 28–31 | 5–7 | **33–36** | −37.6% to −42.8% | −57% to −61% |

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
| `S` | `C:\Users\chenx\.gemini\antigravity\brain\61e8eee4-b57c-4aea-9cb6-ed3382f2745b\scratch\` |

---

## 1. Retrospective Effectiveness & Token-Savings Audit of Phase 4 (`61e8eee4`)

### 1.1 Independent Full-Transcript Reconciliation (`844/844` Agents)

Both Antigravity and Astra independently parsed every `PLANNER_RESPONSE` record across all 844 distinct conversation IDs in `61e8eee4` (1 coordinator + 843 workers, 0 missing transcripts) and reconciled coordinator totals to the exact integer against `zt_econ_swarm.py telemetry usage` (`5,980,489` uncached / `400,730,038` cache / `498,582` output):

| Metric | `27db3d1b` (Phase 2, 20p)* | `7692c73c` (Phase 3, 20p) | `61e8eee4` (Post-Phase 4, 23p) | `61e8` vs. `7692` / Paper | `61e8` vs. `27db` / Paper |
|---|---:|---:|---:|---:|---:|
| Transcripts reconciled | 949 (doc) | 821/821 | **844/844** | — | — |
| Agents / paper | 47.45 | 41.05 | **36.70** | −10.60% | −22.66% |
| Planner calls / paper | 774.8 | 590.1 | **524.7** (12,068) | −11.08% | −32.28% |
| Uncached Input / paper | 6.102M | 4.537M | **4.437M** (102,044,436) | −2.20% (−0.100M) | −27.29% (−1.665M) |
| Cache Read / paper | 76.433M | 54.287M | **52.187M** (1,200,299,783) | −3.87% (−2.100M) | −31.72% (−24.246M) |
| Output / paper | 1.283M | 1.148M | **1.081M** (24,853,142) | −5.84% (−0.067M) | −15.74% (−0.202M) |
| **Gross Tokens / paper** | **83.818M** | **59.972M** | **57.704M** (1,327,197,361) | **−3.78% (−2.268M)** | **−31.16% (−26.114M)** |

*\*Note: For `27db3d1b`, worker transcripts were relocated/removed after Phase 4's audit, so `83.818M/p` is carried from the previously reconciled Phase 3/4 reports. Both `7692c73c` and `61e8eee4` also contain 3 `CHECKPOINT` token records excluded under the planner-only convention; including them yields `60.050M` and `57.772M/p` respectively, leaving the delta unchanged.*

**Model & Role Split (`61e8eee4`, 23 Papers):**

| Role / Model | Agents | Calls | Uncached In | Cache Read | Output | Gross | Gross / Paper | Share of Total Cache |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Coordinator (`gemini-4-neon-high`) | 1 | 1,333 | 5.980M | 400.730M | 0.499M | 407.209M | **17.705M** | **33.39%** |
| Model Map (`gemini-4-neon-medium`) | 23 | 273 | 1.653M | 10.701M | 0.171M | 12.525M | **0.545M** | 0.89% |
| Helium Workers (`gemini-helium-high`) | 820 | 10,462 | 94.411M | 788.868M | 24.183M | 907.463M | **39.455M** | **65.72%** |

### 1.2 Workload Normalization & Module-Specific Unit Rates (Raw vs. Omnibus-Adjusted)

Both `7692c73c` and `61e8eee4` passed `verify_report.json` (`ok: true`, `zt_ok: true`, `residual: 0`, 1 pre-existing workspace-wide broken link; `61e8eee4` also reports 65 nonblocking Bridge open entries corresponding to 65 already-linked outcomes and 0 unresolved outcomes). Because the two batches share **zero papers**, whole-run denominators must be read alongside workload shifts:

| Output Denominator | `7692` (20p) | `61e8` (23p) | Per-Paper Shift | Whole-Run Gross / Unit (`7692` → `61e8`) | Change |
|---|---:|---:|---:|---:|---:|
| Cards | 5,699 (285.0/p) | 6,298 (273.8/p) | −3.9% | 210.5k → 210.7k | **+0.13%** |
| Models *(61e8: 19F / 24E / 24C)* | 75 (3.75/p) | 67 (2.91/p) | −22.3% | 15.99M → 19.81M | +23.86% |
| Model Parts | 1,932 (96.6/p) | 1,593 (69.3/p) | **−28.3%** | 620.8k → 833.1k | +34.20% |
| Terms | 1,282 (64.1/p) | 1,676 (72.9/p) | **+13.7%** | 935.6k → 791.9k | −15.36% |
| Figures Shown | 727 (36.4/p) | 717 (31.2/p) | −14.2% | 1,649.8k → 1,851.0k | +12.20% |
| Verified Bridges | 609 (30.5/p) | 970 (42.2/p) | **+38.5%** | 1,969.5k → 1,368.2k | −30.53% |

Dividing whole-run gross by terms or verified bridges overstates module gains because model volume fell while term and bridge volume rose. Conversely, raw module gross per assigned unit is heavily confounded by the post-compaction `worker-briefs.md` regression (which hit **0%** of `7692` workers and **0%** of `61e8` Digest `dg` full reads, yet hit **100%** of `61e8` `tc`, `br`, `cc`, and `mr` workers). Showing **both raw and omnibus-brief-adjusted module unit rates** (counting confirmed full-file exposures after Turn 1, excluding partial readers `tc-47` and `dg-28`) clarifies the true module picture:

| Responsible Module / Assigned Unit | Phase 3 (`7692`) | `61e8` Raw | Confirmed Full-Read Exposures | `61e8` Adjusted (7k / **10k** / 11k) | Adjusted Change (@10k) |
|---|---:|---:|---:|---:|---:|
| `tc` / term | 99.34k | 109.55k (+10.3%) | 1,728 | 102.33k / **99.24k** / 98.21k | **−0.1%** *(flat)* |
| `br` / assigned source | 50.07k | 55.60k (+11.0%) | 764 | 51.40k / **49.60k** / 49.00k | **−0.9%** *(flat)* |
| `cc` / cited row | 35.27k | 41.52k (+17.7%) | 512 | 37.98k / **36.46k** / 35.95k | **+3.4%** *(slight rise)* |
| `mre + emfix` / R1 empirical address | 60.18k | 82.60k (+37.3%) | 697 | 77.56k / **75.40k** / 74.69k | **+25.3%** *(fallback reads)* |
| `dg` / native group job | 514.7k | 412.8k (−19.8%) | 0 | **412.8k** | **−19.8%** *(clean win)* |

**Key takeaway:** Under a 10k-token effective brief assumption, the apparent `+10–11%` per-unit regressions in Term Cards and Bridge vanish (leaving them flat), Cited Cards retain a small increase, Digest improves markedly, and empirical review + recovery stays more expensive per address because `P4.6` same-book `sections/` fallback improved completion while adding source reads.

### 1.3 Stage-by-Stage Gross Comparison (`7692c73c` vs. `61e8eee4`) & Coordinator Attribution

| Stage (Workers + Stage Recovery) | Phase 3 M/p | `61e8` M/p | Δ M/p | `61e8` Key Worker Detail (23 Papers) |
|---|---:|---:|---:|---|
| Step 0 (`fig`) | 0.208 | 0.155 | −0.053 | 12 W, 3.57M gross, 0% singletons (`2×/S`) |
| Step 1 (`te`, `cl`, `tm`, Adrian rec.) | 0.947 | 1.023 | +0.076 | 42+3 `te`, 21 `cl` (20 read `SKILL.md`), 9+1 `tm` |
| Step 2 (`dg`) | 1.879 | 1.759 | −0.120 | 36 W (`98` groups: 10×2, 26×3), 40.45M gross, `MaxCtx 154k` |
| Step 2.5 + 3a/3b (`mm`, `ef`, `fg`) | 1.166 | 1.380 | +0.214 | 23 `mm` (12.53M), 7 `ef` (9.32M, `83` `search_cards`), 10 `fg` (9.89M) |
| **Step 3c (Models + Recovery)** | **21.570** | **17.760** | **−3.810** | 348 W (`mw` 79.3M, `mr` 80.6M, `ma` 47.4M, `mb` 45.0M, `ms*` 49.9M, `mc` 19.8M, `mr2..6` 21.2M, `mcr*` 16.3M, `emfix` 11.8M, `msf*` 11.7M, `md` 19.9M, `pcfix` 3.1M, `mx` 2.5M) |
| Step 4a (`cb`, `cbf`) | 2.568 | 2.803 | +0.235 | 50 `cb` (59.49M; 7 5-part orphan jobs avg 1.87M cache), 21 `cbf` (4.99M) |
| **Step 4b (`lc`, `cc`, `tc`)** | **8.911** | **10.650** | **+1.739** | 106 `tc` (**183.60M**, #1 sink), 31 `cc` (42.02M), 23 `lc` (19.33M) |
| Step 5 (`org`, `sk`, `cn`, `fr`, `br`) | 3.052 | 3.837 | +0.785 | 97 `br` (70.83M, 88.7% singletons), 6 `org`+1 `sk` (11.18M), 17 `fr` (5.99M) |
| Step 7 (`ph`, `pi`, `pd`) | 0.776 | 0.634 | −0.142 | 4 `pi` (10.99M), 2 `ph` (2.66M), 3 `pd` (0.94M) |
| **Coordinator (`gemini-4-neon-high`)** | **18.895** | **17.705** | **−1.190** | 1,333 calls, 3 compactions (`290`, `558`, `896` at ~511k), 434 `read_board`-only (134.62M), 308 `swarm+wait` (104.68M), 81 `swarm`-only (16.10M), 76 `swarm_wait`-only (19.92M), 68 bugfix calls (20.45M gross) |
| **Total** | **59.972** | **57.704** | **−2.268** | **1,327.20M gross across 23 papers** |

### 1.4 Phase 4 Implementation Fidelity & Deployment Scorecard (`P4.1`–`P4.20`)

| Phase / Item | Implemented in Code? | Activated in `61e8eee4`? | Verified Live Outcome & Root Cause |
|---|---|---|---|
| **4A: `P4.1`–`P4.2`** Telemetry & recursive accounting | Partial (`C`, `E`) | Not invoked (`0` CLI calls) | `_SWARM_STAGE_BY_PREFIX` (`C:1181–1205`) misses `emfix`, `pcfix`, `ms3+`, `mr3+`, `cn`, `hyg`; `20` `(generation, worker_name)` collisions across manifests |
| **4A: `P4.3`** `zt-digest call` JSON schema + `calls.rs` | Yes (`W`, `R/calls.rs`) | Yes | **Major win:** CLI schema failures fell **168 → 16** (not 0; backticked diagnostics & malformed JSON remain) |
| **4A: `P4.4`** Deterministic `recovery-specs` | Partial (`C:3625–3681`, `E:2002`) | **No (0 calls)** | Coordinator hand-wrote `emfix`, `pcfix`, `ms3..5` briefs → **17 `'Python was not found'` failures** (0 in emitted pools) |
| **4A: `P4.5`–`P4.6`** Table notes & `mre` fallback | Partial (`R/model/tables.rs`, `W`) | Yes | **Real win, incomplete:** R1 empirical open packets fell `59/118 (50.0%) → 26/89 (29.21%)`, open cards `143 → 75`, yet `tables.rs:358–377` still breaks on `rowspan="2"`, star-less numeric headers, and pre-table notes |
| **4A: `P4.7`** Pre-R1 formal diagnostics + split `目的：` | Yes (`R/model/formal.rs`, `compiler.rs`) | Yes | Split `目的：` fixed (`compiler.rs:7044,7085`), but formal R1 non-OK stayed flat (`74.64% → 71.66%`) and R2 rose (`26.05% → 35.33%`, concentrated in 4 theorem-heavy books) |
| **4A: `P4.8`** Skeleton R4 + Post-import R19 | Yes (`R/skeleton.rs`, `E`) | Yes | Clean `verify_report.json` (`0` post-import R19 / skeleton R4 failures) |
| **4A: `P4.9`** Term Cards evidence & clipping | Partial (`R/term_cards.rs`) | Yes | Heading-only defs `76 → 0`, unescaped odd-`$` `73 → 0`; yet `272/458` (`59.4%`) final math cards still promoted in `tc-concept`, and **3,284** blocking precheck faults drove **315/541** failed turns |
| **4A: `P4.10`** Cited Cards bilingual alignment | Yes (`R/cited_cards.rs`) | Yes | Files compact (`p50=12.1 KiB`), yet raw `scholar-cache` accesses **rose `223 → 361`** (`258` `read_file` + `103` `run_command`) due to 240-char sentence clipping |
| **4A: `P4.11`** Bridge `compact-v2` | Yes (`R/bridge.rs`) | Yes | Shrank packets (`p50` `105.9 → 84.6 KiB`, `max` `161.0 → 113.3 KiB`), yet `M = 160 KiB` still forced **86/97 (88.7%)** singletons, and `bridge/answer.rs` promoted advisory `R6` to blocking faults |
| **4A: `P4.11b`** Immutable `≤43 KiB` read projections | Yes (`C:2890–2926`) | Yes (`938` reads) | **Major win:** `ByteOffset` reads plunged **314 → 17** (`13.35M → 0.81M` cache, **−93.9%**); 12 failed reads across 6 workers were LLM copy typos on 64-hex SHA-256 paths (`0.211M` affected cache) |
| **4A: `P4.12`** `mb` `dependency-index.md` + concurrency | Yes (`R/model/context.rs`, `src/archive.rs`) | Yes (`37` reads) | **Major win:** `mb` `search_cards` dropped **47 → 0**, SQLite Error 13 **→ 0** |
| **4B: `P4.13`–`P4.16`** `project-wave`, checkpoints, bindings, `D3` | **Incomplete primitives + P0 bug** (`C:978–1081`) | **No (0 calls)** | **`_swarm_worker_model` (`C:1012–1022`) projected 629/641 specs to Hydrogen!** Disconnected primitives + no Gate 0 run left single Neon High coordinator at `407.21M` gross (`17.70M/p`) and enabled post-compaction `worker-briefs.md` drift (`438` calls) |
| **4C: `P4.17`–`P4.20`** Bounded widening (`--widen`) | Yes (`C:52–118`) | **No (correctly gated off)** | Disabled by default pending copied-box qualification; replaying `61e8eee4` shows `−92` W immediately across 6 draft-only pools (`−114` W across all 11 Phase 4C pools) |

---

## 2. Subagent Context-to-Task Quality Audit & Verified Code Defects

### 2.1 Post-Compaction Omnibus Brief Drift & Legacy Metadata Leaks (`P5.1`, `P5.2`)

- **Omnibus `worker-briefs.md` regression:** At coordinator call `289`, the coordinator launched `ma-1..9` with clean pointer-only briefs. Call `290` hit the `512k` auto-compaction ceiling and re-read `SKILL.md`. Starting at Call `291`, the coordinator began hand-writing `references/worker-briefs.md` into launch prompts (`432` `swarm(add)` + `6` `post_message` = `438` calls). **433 workers** read the 40,996-byte file (`431` confirmed full reads, `432` on Turn 1), carrying it across `5,002` confirmed post-read reuse calls (**~1.65–2.60M/paper**, central **~2.36M/paper** at 10k effective tokens). Simultaneously, `641/641` emitted bundle specs still carried `"brief_ref": "references/worker-briefs.md#<role>"` beside the already-embedded `"brief"`.
- **Legacy `skills` and conflicting model leaks:** Non-bundled specs (`step1_cl_specs/cl-1.json`, `cc`, `tc`) retained DeepSeek-era `"skills": ["asd-ste100-zh"]` / `["zettelkasten", "asd-ste100-zh"]` and `"model": "deepseek-official/deepseek-flash"`, causing **20/21 `cl`**, **9 `cc`**, and **6 `tc`** workers to read `asd-ste100-zh/SKILL.md` (`4` `tc` workers also read `zettelkasten/SKILL.md`). Meanwhile, `_swarm_worker_model` (`C:1012–1022`) fell back to `gemini-4-hydrogen-high` on **629/641** specs.

### 2.2 Term Cards (`tc`, #1 Worker Sink: `183.60M` Gross / `7.98M/paper`) (`P5.6`, `P5.14`)

Full-output forensic parsing of all **604** retained `output.txt` precheck logs across 106 Term Card workers (`1,848` planner calls, `541` precheck turns carrying `54.461M` cache, `839` native `faults: N` summaries) uncovered the real bottleneck:

| Metric / Blocking Diagnostic (`tc`) | Verified Full-Output Count | Share / Impact |
|---|---:|---|
| Precheck turns failing (`faults > 0`) | **315 / 541** | **58.23%** (`29.645M` cache on failed turns; `426` `edit_file` turns) |
| **`R2`** (>40 Chinese chars/sentence) | **1,894** | 57.67% of all 3,284 blocking diagnostics |
| **`R4`** (passive `被` outside lexical exemptions) | **704** | 21.44% |
| **`R5`** (`进行`/`加以`/`予以`/`作出`/`做出` + CJK) | **242** | 7.37% |
| **`R3`** (Chinese/ASCII semicolons) | **44** | 1.34% |
| **Four-rule prose subtotal (`R2/R4/R5/R3`)** | **2,884 / 3,284** | **87.82% of diagnostics**; `271/315` failed turns (86.03%); **`217/315` pure four-rule turns (`20.038M` cache)** |
| **Invalid JSON cascading as missing rows** | **336** | **53** failed job checks across **48** turns (`4.743M` cache); 1 syntax typo emits a missing-row line for every assigned term |
| `R7` (11), `R9` (10), `T10` (5), `T6` (3), schema (33), render (2), blocking `T4` (0) | 64 | Only **8** math/formula (`T10`/`T6`) faults across 1,676 terms! |

Two concrete Rust/workflow defects compound this churn:
1. **Prose rules fire on verbatim book quotes:** `Z/term.rs:1680–1682` renders `book_definition.quote` as `「{}」`, which `Z/text.rs:474–505` does not exempt from sentence checks (`Z/core.rs:1846–1918`). Across `61e8eee4`, **234 blocking diagnostics** (`138` `R2`, `54` `R4`, `31` `R5`, `6` `R3`, `5` `R7`) fired on `「…」` lines across `89` failed turns — and **224/234 matched the staged primary source verbatim** (e.g., `tc-1/t017/r022` on `kahneman2013prospect/sections/s07.md:5`, `tc-102/t002/r003` on `adrian2016covar/sections/s02.md:3`), pressuring workers to delete or truncate faithful quotations.
2. **Existing grouped precheck is unused, and concept→math promotion splits the concept pool:** `R/term_cards.rs:382–396, 2863–2877, 3439–3445` *already* accepts comma-separated `-Jobs "t001,t004,t007"`, yet `0` turns used it (and `term_cards.rs:3508–3509` returns exit `0` even with blocking faults). Separately, `272/458` (`59.4%`) final math terms were promoted inside `tc-concept` workers (`0` promotions: 7 W, `30.5k`/row; `1–4` promotions: 29 W, `64.8k`/row; `5+` promotions: 26 W, `86.2k`/row), driving `396` `sections/` reads (`158` turns, `104` read-only). Naive reclassification of all 272 rows into `tc-math` (`271.5k`/row at `k=4`) would risk ~73.8M cache — so **fixing prose/quote/JSON precheck churn and enriching ambiguous concept rows in place** dominates mass reclassification.

### 2.3 Bridge (`br`, `70.83M` Gross, `88.7%` Singletons) (`P5.5`, `P5.10`, `P5.16`)

- **Advisory `R6` promoted to blocking (`R/bridge/answer.rs:17,93–94,276`, `bridge.rs:1412–1417`):** `DRAFT_FAULT` matches `R6` without checking advisory severity, causing **18/34** failed Bridge prechecks to include advisories (**16/34 purely advisory**).
- **Ad-hoc Node lookup loops:** `30` failed shell/Node commands, **143** truncated `run_command` outputs referencing `output.txt`, `34` explicit `output.txt` rereads, and **199** planner calls running Node scripts against frozen `plan.json`.
- **Packet anatomy & overlap reality:** Across all 108 Bridge jobs (`9,100,948 B`, `6,738` candidate blocks, `4,445` distinct candidate addresses, `p50=84.63 KiB`, `max=113.27 KiB`), stripping `**关联**`/`**来源**`/`跨书关联` removes only **1.96%** of candidate bytes (`1.39%` of job Markdown). By contrast, **bundle-level cross-packet candidate deduplication** removes **5.20%** (`473,245 B`, `487/6,738` blocks) at `2×24/L` and **7.68%** (`699,145 B`, `721/6,738` blocks) in unrestricted triples, improving `3×36/L` feasibility from `47 W` (15 triples) down to **40–42 W** (25–29 triples) once `C:3247–3257` is extended beyond pair-only matching.

### 2.4 Empirical Tables, Formal Reviews, Cited Cards, Model Map, Events & Card Cycle

- **Empirical tables (`R/model/tables.rs:358–377`) (`P5.12`):** Across 101 distinct staged table locations (`79` empty notes, `22` populated), the parser still breaks on `rowspan="2"` two-level headers (`baker2002market/sections/s14.md:25`, mislabeling `N`/`b`/`t(b)` across 6 open cards), classifies star-less numeric data rows as headers (`baker2002market/sections/s05.md:17`), and misses pre-table uncertainty prose & letter-coded legends (`claessens2002disentangling/sections/s11.md:45`). Empirical R1+recovery cost rose to `75.40k`/address even after `worker-briefs.md` adjustment due to `186` `sections/` fallback reads.
- **Formal reviews & repairs (`P5.13`):** R1 non-OK was `177/247` (`71.66%`: `175` fix, `2` split); R2 non-OK rose `26.05% → 35.33%` (`65/184`), heavily concentrated in 4 theorem-dense papers (`milgrom1982theory`, `kahneman2013prospect`, `glosten1985bid`, `holmstrom1991multitask`: `40/88 = 45.5%` vs. `25/96 = 26.0%` for the other 19 books). Sampling 10 R1 `fix` verdicts proves defects are deep mathematical reasoning nuances (circular `iff` premise, missing positivity before division, same-decision-maker modal fallacy, differentiability at `±x`). Crucially, `R/model/compiler.rs:8473–8566` *already* embeds `当前正文`, `proof_obligation_block`, and `只读依赖` in `19/19 ms`, `15/15 ms2`, and `28/30 mc` packets — yet workers still ran **102** `get_card`/`get_cards` commands (`98` turns) partly because `follow-*.md` omits target `title` + base fingerprint and `W:194–204` displays generic read examples inside the repair procedure.
- **Cited Cards (`cc`, `42.02M` gross) (`P5.15`):** `31` top-level assignments cover `93` native parts (`1,012` rows, `20` assignments `>24` rows, max `48` rows / `78.19 KiB` worker input). `240`-char clipping (`R/cited_cards.rs:398–545`, `442` rows with ellipses, `83` ambiguous, `19` no-candidate) drove **361** raw `scholar-cache` accesses (`258` `read_file` across `101` turns + `103` `run_command`).
- **Model Map (`mm`, `12.53M`), Events (`ef`, `9.32M`), Card Cycle (`cb`, `59.49M`) (`P5.7`, `P5.8`, `P5.11`):** `9` distinct `mm` workers made `18` reads of `model_map.rs` due to missing output-schema examples in `packet.md`. `ef` issued `83` `search_cards` literals across `15` commands for duplicate checking. `cb` had `7` hidden 5-part orphan workers (`cb-9` `3.93M`, `cb-31` `2.82M`, `cb-26` `2.58M` vs. 4-part avg `0.96M`), AND Astra caught **two P0 bugs in `R/card.rs`**: `card.rs:2365–2379` discards `join_parts(job)` failure before checking `Path::new(&out).exists()` (stale-draft risk), and `card.rs:2380–2399,2440–2446,2650` lets refused-write retries bypass the join loop (`-File` precheck at `3354–3356` also bypasses joining).
- **Read projections (`P5.4`):** All `12` failed projection reads across `6` workers (`br-27`, `br-94`, `cb-28`, `cb-41`, `fr-14`, `ms-5`) were LLM copy/truncation typos on 64-hex SHA-256 paths (`0.211M` affected cache), never missing disk chunks.

---

## 3. Vertical (`VM`) × Horizontal (`LE`) Task-Range Evaluation

### 3.1 Horizontal Expansion (`LE`) Replay & Phased Frontier

Using the installed `pack_job_bundles` logic replayed against all retained `61e8eee4` inputs (explicitly noting that several widened assignments sit near byte ceilings — e.g., `te` pairs `156.85 KiB`, `mre` pairs `159.86 KiB`, `br` pairs `219.49 KiB` — so packing must be regenerated after Phase 5A brief/projection changes, and book-qualified `child_keys` are mandatory since `13/21` widened `te`, `5` `cl`, and `5` `cbf` bundles have colliding local IDs):

| Stage / Pool | Observed `61e8` W | Replayed Target W | Δ W | Locked Policy & Qualification Gate |
|---|---:|---:|---:|---|
| **Phase 5B — Primary 6-Pool Draft-Only Set** | | | | *(Independently qualified after Phase 5A)* |
| `br` (Bridge) | 97 | **54** | −43 | `2×` / 24 sources / `L (240 KiB)` (13 cross-book pairs; `k=1` 50.2k → `k=2` 30.7k/source, `MaxCtx 134k`) |
| `te` (Terms Explore) | 42 | **21** | −21 | `2×` slices / `M (160 KiB)`; separate small-slice `3×/M` pilot (`→ 15` W) |
| `cl` (Cited List) | 21 | **6** | −15 | `4×` cross-book / `S (96 KiB)` (after stripping legacy `skills`) |
| `cbf` (Step 4a Fix) | 21 | **15** | −6 | `3×` cross-book / `S`; separate `4×/S` pilot (`→ 12` W; scaled `203k → 48k`/job) |
| `fr` (Figures) | 17 | **14** | −3 | `2×` cross-book / `M` (`3×/M` replay yielded 0 additional drop → deprioritized) |
| `tc-math` (Math Terms) | 44 | **40** | −4 | Cross-book residual `4×8 / M` (separate notation/verdict namespaces) |
| **Primary 6-Pool Subtotal** | **242** | **150** | **−92** | *10.9% of run's 844 agents* |
| **Phase 5B — Separate Controlled Pilots** | | | | *(Isolated from draft-only pools)* |
| `dg` (Digest, direct write) | 36 | **33** *(ref)* | −3 | Deterministic book-aware capacity estimator: 3 ordinary / 4 small groups, **`260 KiB` Digest-specific cap**, reject 5-group buckets |
| `mr-formal` R1 | 27 | **17** | −10 | Strict `2×` / 18 parts / `M` (separate controlled qualification) |
| `mr2-formal` R2 | 20 | **14** | −6 | Strict `2×` / 18 parts / `M` (enforce width 2 before native grouping; no 3-pkt bypass) |
| `cb` (Card Cycle 5th orphan) | 50 | 50 + selective | — | Split only expensive 5-part orphan tails (`cb-9/26/31/33`) into a separate execution assignment subordinate to **one native `fix-NN` job** (after `P5.7` join fix) |
| **Phase 5C — Post-Evidence-Redesign Pilots** | | | | *(Only after 5C evidence upgrades pass)* |
| `mre` R1 (Empirical) | 49 | **45** | −4 | Residual pairing `2×24 / M` **after** `P5.12` `tables-index.json` qualification |
| `tc-math` (Post-5C) | 40 | **~32–36** | −4 to −8 | Fresh replay of **`5×8 / M`** (tests packet amortization without raising row count above 8) |
| `br` (Bridge v3) | 54 | **40–42** | −12 to −14 | `3×36 / L` **after** `2×24/L` blinded equivalence + `P5.16` dedup + 3-way packer (`36` W is theoretical lower bound only) |
| `cc` (Cited Cards) | 31 | 31 *(replan)* | 0 | Replan native units after `P5.15` adaptive windows before testing `2×24 / M` |
| **Deferred / Protected Pools** | | | | `mcr` (21, defer), `lc` `4×/L` (only −1 W, low ROI), `tc-concept` (52), `mw` (56), `ma` (25), `mb` (30), `mm` (23), `mc` (19), `ms*` (31), `md` (9), `msf` (11), `ef`/`fg`/`org`/`sk`/`pi`/`pd`/`ph`/`mx` |

### 3.2 Practical Vertical Merging (`VM`) Boundaries (Antigravity-Native Tools Only)

Phase 5 keeps all vertical merges strictly to **adjacent mechanical operations around scholarly decisions** using Antigravity's native `write_file` + `run_command` + `zt-digest` CLI — zero unsupported custom submission MCP tools and zero fusion of scholarly roles:

| Approved Mechanical VM | Implementation | Rejected Scholarly Fusions (Non-Negotiable) |
|---|---|---|
| Draft write + grouped precheck | `write_file` → mechanically emitted grouped `term-cards -Step precheck -Jobs "t001,..."` & new `bridge -Step precheck -Jobs` | Never fuse `mm` ownership, `mb`/`ma`/`mw`/`md`, or writer + fresh-context independent reviewer |
| Frozen Bridge inspection | New bounded `zt-digest bridge -Step lookup` CLI (replaces 199 ad-hoc Node calls & 143 output spills) | Never let Bridge dedup expand per-source candidate eligibility |
| Scoped direct card edits | Reuse `R/calls.rs:867–1007` identified-batch machinery returning compact mutation receipts (address, revision/fingerprint, blocking/advisory counts, failed op) | Never hide non-global atomicity of multi-chunk edit batches |
| Coordinator launch/reconcile | Unified `dispatch next / record / reconcile` eliminating manual prompt reconstruction & ad-hoc recovery | Never delegate archive commits, barriers, or escalations away from Root |

---

## 4. Unified Scheduling Contract & Bounded-Context `D3` Coordinator (`P5.3`, `P5.17`–`P5.18`)

### 4.1 One Dispatch Lifecycle (Deleting Legacy Phase 4B Stubs)

Per `docs/agents/workflow-principles.md` (*"One structure, no fallback — delete the old path in the same change"*), `P5.3` replaces and **deletes** the four disconnected standalone Phase 4B operational subcommands (`project-wave`, `stage-checkpoint`, `bind-conversation`, `recovery-specs`, along with obsolete CLI tests and callers, reusing internal helpers where useful) with one authoritative three-command interface used identically by single-coordinator mode and nested `D3` dispatchers:

- **`dispatch next`:** Atomically reserves eligible slots under a run-wide capacity and ownership lock (`PENDING → RESERVED`, counting `RESERVED` against capacity), enforces frozen run `executor_model` (preserving Neon Medium for `mm`), resolved `archive_pin` (including standalone figure jobs), `book:job_id:rev` `child_keys`, spec + projection SHA-256 verification, and emits ready-to-execute `swarm(action="add")` payloads with mechanical pointer-only `brief` (zero `brief_ref`, zero legacy `skills`) and unique attempt-qualified host names (`run_id / manifest_id / stage / round / generation / worker_id / attempt`).
- **`dispatch record`:** Persists `swarm(action="add")` conversation IDs (`RESERVED → LAUNCHED`), in-place quota model switches (separately logged for measurement qualification), ordered `then` continuations, completion receipts, and retirement confirmations (`RETIRE_PENDING → CLOSED`). Definitive launch refusal releases `RESERVED`; an ambiguous launch remains held until authoritative reconciliation (never silently re-eligible).
- **`dispatch reconcile`:** Ingests structured host observations (normal authority: `swarm(action="status")` + persisted `swarm(add)` conversation IDs + board receipts; crash-recovery fallback between `RESERVED` and `LAUNCHED` only: a version-checked read-only roster adapter validated in Gate 0), reconciles against staged native outputs & ledger state, permits `RESERVED → TERMINAL_PENDING_RECONCILE` when recovered identity and native output match, tracks child outcomes independently (retrying only unresolved children on partial bundle failure while preserving completed receipts), fences all launches/receipts/mutations against `ownership_generation` (distinct from `manifest_generation`), requires mutation-time ownership protection or verified quiescence before reassigning any direct writer, and emits deterministic recovery assignments (`emfix`, `pcfix`, `ms3+`, `mcf`, `mcv`, `mcr2`).

### 4.2 Corrected `D3` Sensitivity & Drained Intra-Stage Rotation

Replaying `61e8eee4`'s 1,333 coordinator calls using total prompt growth $P_t = I_t + C_t$, $\Delta_t = \max(0, P_t - P_{t-1})$ (fixing our Turn 2 cache-miss inflation bug) plus 35 Root turns at 70k demonstrates the decisive leverage of context-lifetime compression:

| Dispatcher Start Context | Static 16 Segments | Drained Rotation *(~40–50 calls / 110–120k trigger)* | Actual `61e8eee4` Single Coordinator |
|---|---:|---:|---:|
| 40k | **7.23M/p** | **5.12M/p** *(29 contexts)* | 17.705M/p |
| 60k | **8.39M/p** | **6.38M/p** *(29 contexts, max ~215k)* | 17.705M/p |
| 80k | **9.55M/p** | **7.25M/p** *(33 contexts)* | 17.705M/p |

*(Sensitivity holding call count fixed and omitting some startup/recap overhead; first complete D3 deployment is budgeted realistically at **7–10M/p**, maturing to **6–8M/p**.)*

**Drained Rotation State Machine (Deadlock-Free):**
```text
ACTIVE → DRAINING → QUIESCENT → CHECKPOINTED → SUPERSEDED
```
1. Trigger `ACTIVE → DRAINING` at **40 calls** or **110–120k** estimated prompt (stop refilling new waves).
2. Finish live helpers, reconcile native outputs/receipts, and retire helpers (`RETIRE_PENDING → CLOSED`).
3. **Anti-deadlock rule:** A draining dispatcher MUST be allowed to checkpoint **unresolved recovery obligations and escalations** into the durable checkpoint *without* launching their replacements (`QUIESCENT → CHECKPOINTED`), eliminating the deadlock where draining forbids refills while stage completion requires recovery.
4. Root verifies zero live or ambiguously launched helpers, advances `ownership_generation` (`SUPERSEDED`), and launches the successor dispatcher inheriting unresolved obligations. Root retains exclusive ownership of archive commits (`apply`/`publish`/`finish-batch`), all-book barriers, substantive R3+ escalations, and `same: true` dialogue audits.

---

## 5. Complete Converged Phase 5 Design Combination (`P5.1`–`P5.18`)

| Phase | ID | Target Files | Locked Engineering Specification |
|---|---|---|---|
| **5A** *(Correctness, Reproducibility & Precheck Hygiene)* | **`P5.1`** | `C:1012–1022`, `W` | Freeze run `executor_model` into every dispatch record (reject unresolved defaults; keep Neon Medium independently pinned for `mm`) and record actual quota-switch model history separately. |
| | **`P5.2`** | `C:3568,3668`, `K`, `W` | Strip worker-facing `brief_ref`, DeepSeek legacy `skills`, and conflicting Hydrogen/DeepSeek strings from Antigravity executor specs while leaving canonical DeepSeek manifests intact. |
| | **`P5.3`** | `C:978–1081,3537–3784`, `E:2002–2064`, `K` | Implement unified `dispatch next / record / reconcile` covering flat, bucket, bundled, ordered `then`, and all recovery roles (`emfix`, `pcfix`, `ms3+`, `mcf`, `mcv`, `mcr2`) with all 6 lifecycle amendments (atomic lock, ambiguous-launch hold, `RESERVED→TERMINAL`, child-level partial retries, `RETIRE_PENDING`, `manifest_generation` vs `ownership_generation` fencing + direct-writer quiescence); delete legacy `project-wave`, `stage-checkpoint`, `bind-conversation`, `recovery-specs`. |
| | **`P5.4`** | `C:2890–2926` | Implement short collision-checked content-addressed projection paths (`<scratch>/rp/<short-digest>/01.md`, extending 10→16+ hex on collision, never reassigning issued paths) verifying projection revision, canonical SHA-256, and ordered chunk hashes; land before or atomically with `P5.3`. |
| | **`P5.5`** | `R/bridge/answer.rs:17,93–94,276`, `R/bridge.rs:1402–1446`, `bridge/{report,apply}.rs` | Separate blocking vs. advisory severity consistently across precheck, report, accepted-selection validation, and live apply (preserving configured genuinely blocking R6 cases); add grouped `bridge -Step precheck -Jobs` and bounded read-only `bridge -Step lookup`. |
| | **`P5.6`** | `Z/term.rs:58–60,367–370,1207`, `Z/core.rs:727,1846–1928`, `R/term_cards.rs:382–396,3404–3509`, `R/term_link/spans.rs`, `P/dsh-term-card-instructions.zh.md` | Adopt **Corrected Option B** for verified book quotes: implement exact staged-section substring provenance bound to `type == "term"` / `## 书中的说法` / source fingerprint / rendered span, exempting only `R2/R3/R4/R5/R7` (preserving prose-unit measurement, `R6`, `R9`, `T10`/R22, and term-link protection; reject fabricated spans). Add Rust-aligned 4-line prose micro-rules; collapse whole-file JSON parse errors into 1 root error + affected row range (preserving row obligations internally); mechanically emit existing grouped `term-cards -Step precheck -Jobs "t001,..."` and require `faults: 0` (since exit code is 0 on faults). |
| | **`P5.7`** | `R/card.rs:2365–2399,2440–2446,2650,3354–3356` | **P0 correctness fix:** Stop discarding `join_parts(job)` errors; bind joined drafts and refused-write retries to validated immutable part fingerprints; prevent `-File` precheck from certifying multipart completeness. |
| | **`P5.8`** | `R/model_map.rs:521+`, `R/event.rs` | Emit complete output schema, minimal valid example, canonical-span & zero-fragment rules, and structured errors in `model-map` packets; emit a frozen book-level event index (normalized names, dates, actors, aliases, card summaries) for `ef` while keeping archive escalation on genuine ambiguity. |
| | **`P5.9`** | `C:1084–1286`, `E:2096+` | Land before qualification: expand `_SWARM_STAGE_BY_PREFIX`, update removed-command references (`C:1094`), parse full `steps/<step>/output.txt` logs, fix backtick-aware CLI error matching, and distinguish planner turns / tool calls / native checks / blocking diagnostics. |
| **5B** *(Bounded Horizontal Expansion)* | **`P5.10`** | `C:52–118,2974–3340`, `K` | Qualify the primary 6-pool draft-only widening set (`−92` W historical replay; repack after 5A brief/projection changes; supersede obsolete same-book restrictions for qualified cross-book pools): `br 2×24/L`, `te 2×/M`, `cl 4×/S`, `cbf 3×/S`, `fr 2×/M`, `tc-math` residual `4×8/M`. |
| | **`P5.11`** | `C:2318–2375,3152–3160`, `R/card.rs` | Separate controlled pilots: deterministic book-aware `dg` bucket capacity estimator (`3` ordinary / `4` small, `260 KiB` Digest cap, no 5-group buckets); strict `2×18/M` formal `mr-formal` R1 & `mr2-formal` (enforcing width 2 before native grouping); selective `cb` 5th-orphan-part execution split subordinate to 1 native `fix-NN` job with exclusive part ownership & full join; light `te 3×/M` and cross-book `cbf 4×/S`. |
| **5C** *(Evidence & Revision Efficiency)* | **`P5.12`** | `R/model/tables.rs:105+,358–390`, `R/model/empirical.rs`, `C` | Implement single book-level immutable `tables-index.json` (full `rowspan`/`colspan` rectangular grid, multi-row headers, above-table captions/prose, below-table notes/legends, explicit `uncertainty_kind` + unresolved state, shared source-cell coordinates feeding model views); then qualify `mre` R1 residual `2×24/M` (`−4` W separately). |
| | **`P5.13`** | `R/model/compiler.rs:8473–8566`, `R/calls.rs:867–1007`, `W:194–204` | Polish formal repair packets without adding a parallel proof JSON: include target `title` + authored base fingerprint alongside existing `当前正文`/`只读依赖`, state snapshot is authoritative starting material, clean generic read examples from `W:194–204`, reuse `calls.rs:867–1007` compact mutation receipts, and add evaluation-only R2 defect taxonomy. |
| | **`P5.14`** | `R/term_cards.rs:2392–2520,2759+`, `C` | Enrich ambiguous concept rows with local equations/notation/derivation spans without automatic mass reclassification; then run fresh replay & qualification of `tc-math` `5×8/M`. |
| | **`P5.15`** | `R/cited_cards.rs:398–545` | Replace fixed 240-char clipping with bounded adaptive argumentative-context windows (bilingual aligned, deduplicated occurrence windows, complete/clipped/ambiguous/unresolved markers, exact source escalation); replan native `cc` assignments before revisiting widening. |
| | **`P5.16`** | `R/bridge.rs:995–1035`, `C:3247–3257` | Build `bridge-compact-v3` worker-facing projection from frozen plan (keeping canonical `br-NNN.md` untouched): rebuild bundle-level `Cnn` & `Mnn` dictionaries, preserve per-source candidate eligibility/`via`/direction, chunk `shared-cands.md` (`≤43 KiB`), compact oversized sources, extend `C:3247–3257` to 3-way packing charging projected bytes & verifying serialized bytes before reservation, and qualify `3×36/L` (`40–42` W target) only after `2×24/L` passes blinded equivalence. |
| **5D** *(Bounded Coordinator `D3`)* | **`P5.17`** | `C`, `K` | Execute expanded synthetic **Gate 0** (1 dispatcher + 2 helpers, 13 failure/concurrency/drain tests); Gate 0 failure cleanly retains single-coordinator execution through the identical `P5.3` scheduler. |
| | **`P5.18`** | `C`, `K` | Deploy bounded-context Ephemeral Stage Sub-Coordinators (`D3`) with drained rotation (`ACTIVE → DRAINING → QUIESCENT → CHECKPOINTED → SUPERSEDED`), Root-exclusive commits/barriers/escalations, and combined Root+dispatcher telemetry targeting **42–46M/p** primary (**38–42M/p** ambitious). |

---

## 6. Three-Turn Antigravity ↔ Astra Adversarial Debate & Refutation Record

Both models independently parsed transcripts, Rust/Python source code, and staging artifacts across three full rounds (`01a2c605`, `01a2c619`, `01a2c627`).

### 6.1 Verified Astra Catches Adopted by Antigravity

| # | Astra Finding (Code- & Data-Verified) | Impact on Final Phase 5 Design |
|---|---|---|
| **A1** | `_swarm_worker_model` (`C:1012–1022`) projected **629/641** retained specs to `gemini-4-hydrogen-high` | Made `P5.1` (frozen run `executor_model`) a P0 prerequisite before enabling any scheduler |
| **A2** | `R/card.rs:2365–2399,2440–2446,2650,3354–3356` discards `join_parts` errors, allows refused-write retries to bypass joins, and `-File` precheck bypasses joining | Added `P5.7` P0 correctness fix before any `cb` orphan splitting |
| **A3** | Full `output.txt` `tc` census (`3,284` blocking diagnostics, `336` cascading invalid-JSON lines across 48 turns = `4.743M` cache, `224/234` verbatim quote matches) + existing grouped `term_cards.rs:382–396` `-Jobs` CLI | Expanded `P5.6` with root JSON parse error collapsing and activation of existing grouped precheck |
| **A4** | Rejected quote Option A (`> 「{}」`) via `term.rs:1073–1085` (prose unit measurement), `core.rs:893–989` (R6/R9 bypass), and `publish.rs:704–730` (render hash break); fixed predicate to `type == "term"` + `## 书中的说法` | Locked **Corrected Option B** with durable verified-span provenance |
| **A5** | `R/bridge/answer.rs:17,93–94,276` promotes advisory `R6` (`16/34` purely advisory); `C:3247–3257` pairs max 2; Bridge metadata stripping saves only `1.96%` while bundle dedup enables `40–42` W triples (`5.20%`/`7.68%` overlap) | Reshaped `P5.5` and `P5.16` around bundle-level `Cnn`/`Mnn` dedup, chunked `shared-cands.md`, and 3-way packer |
| **A6** | `R/model/compiler.rs:8473–8566` already embeds `当前正文` + `只读依赖` (`19/19 ms`, `15/15 ms2`, `28/30 mc`); `R/model/tables.rs:358–377` breaks on `rowspan="2"` & star-less numeric headers | Replaced redundant formal-inlining plan with `P5.13` title/fingerprint/receipt polish; anchored `P5.12` |
| **A7** | Corrected our D3 simulation bug (cache-miss dips in `cache_read_tokens` inflated static 16-segment replay from `7.23–9.55M/p` to `11.90–14.24M/p`), caught D3 drain-with-recovery deadlock, caught 6 scheduler lifecycle gaps, and verified `swarm(action="status")` lacks conversation IDs (`step 958`) | Locked `P5.3` 6-amendment state machine, `ACTIVE→DRAINING→QUIESCENT→CHECKPOINTED→SUPERSEDED`, and host-authority contract |
| **A8** | Telemetry corrections: `zt-digest call` `168 → 16` (not `0`), `12` projection errors were LLM 64-hex copy typos (`0.211M`), `cc` raw accesses `223 → 361`, empirical R1 `26/89`, `tc` `0` unescaped odd-`$`, `mm` `9` distinct workers, `20` `(generation, worker_name)` collisions, and exact post-Turn-1 `worker-briefs.md` exposure counts | Incorporated every corrected baseline figure verbatim into §1–§2 |

### 6.2 Substantive Antigravity Refutations & Discoveries Adopted by Astra

| # | Antigravity Pushback / Discovery | Converged Resolution |
|---|---|---|
| **R1** | Uncovered the **#1 worker bottleneck in `tc`**: `315/541` (`58.2%`) failed precheck turns driven by mechanical `R2/R4/R5/R3` prose faults, including `R5`/`R7` firing on verbatim `「…」` book quotes | Strongly accepted by Astra (`P5.6` became top worker priority; independent 3-tier math classifier dropped) |
| **R2** | Refuted Astra's Turn 1 parallel 8-field `Structured Proof Record` (10 sampled R1 `kahneman2013prospect` verdicts proved defects are deep mathematical reasoning nuances; parallel JSON violates *"One structure, no fallback"*) and secondary `Shared Book Evidence Index` | Both dropped by Astra; retained only `P5.12` book-level `tables-index.json` + existing `dependency-index.md` + `P5.13` polish |
| **R3** | Identified the `worker-briefs.md` module-level confound in Astra's Turn 1 §1.2 table (`dg` ran pre-compaction vs `100%` of `tc`/`br`/`cc`/`mr` post-compaction) | Accepted by Astra; report publishes both raw and `7k/10k/11k`-adjusted module unit rates |
| **R4** | Pushed for intra-stage **drained D3 rotation**, **deleting** the four unused Phase 4B CLI subcommands when `dispatch` lands, and **short content-addressed projection paths** (`rp/<short-digest>/01.md`) over per-worker symlinks/copies | All three adopted by Astra (refined with anti-deadlock checkpointing and collision-safe hash extension) |
| **R5** | Challenged abstract VM draft-submission tools against Antigravity's native `write_file`/`run_command` surface | Converged on practical Antigravity-native grouped CLI prechecks, bounded lookup, and `calls.rs:867–1007` compact receipts |

---

## 7. Lean Tier 0–3 Qualification & Scholarly-Quality Acceptance Protocol

Every qualification run uses **frozen, version-pinned, pre-repair inputs** on a copied archive box (`D:\zt` live archive untouched), comparing the exact same papers, stages, assigned addresses, and source evidence:

| Tier | Budget | Mandatory Scope & Exit Gate |
|---|---:|---|
| **Tier 0 — Expanded Gate 0 (Synthetic D3 + Scheduler)** | **`<0.5M`** | Synthetic 1 stage dispatcher + 2 helpers (no archive mutation): verify (1) helper creation/ownership, (2) Root `mentions_only=true` sleep, (3) helper→dispatcher posts, (4) `read_board(seqs=[...])`, (5) unread/stop-hook compliance, (6) helper retirement, (7) Root orphan recovery, (8) crash wakeups, (9) checkpoint resume without duplication, (10) `swarm_pane`/concurrency, **(11) concurrent `dispatch next` atomic reservation**, **(12) partial bundle child retry**, **(13) drain-with-pending-recovery handoff**, plus roster-adapter verification for ambiguous launches. Failure keeps single-coordinator mode on the identical `dispatch` scheduler without blocking 5A–5C. |
| **Tier 1 — Deterministic Regression & Replay Suite** | **`0`** | Unit + replay tests covering `P5.1`–`P5.9` (`_swarm_worker_model`, `brief_ref`/`skills` stripping, `dispatch` 6-amendment state machine, `rp/` collision safety, `bridge/answer.rs` severity, `term.rs` verified-span provenance, root JSON error collapse, `card.rs` join/retry fingerprint binding, `tables.rs` `rowspan`/numeric-header/pre-table-note fixtures, and `P5.9` telemetry parser). |
| **Tier 2 — Frozen Stage-Specific Replays** | **`15–25M`** | Matched pre-repair replays isolating width vs. evidence changes: (a) 6-pool `P5.10` widening (`br 2×24/L`, `te 2×/M`, `cl 4×/S`, `cbf 3×/S`, `fr 2×/M`, `tc-math` residual `4×8/M`), (b) `P5.6` Term Card prose/quote/grouped-precheck benchmark, (c) `P5.12` `baker2002market` Table AI & `s05.md:17` + `claessens2002disentangling` Table VIII + `mre` residual `2×24/M`, (d) `P5.11` separate `dg` / formal `2×18/M` / `cb` orphan-split pilots, and (e) `P5.15`/`P5.16` Cited windows & Bridge v3 `3×36/L`. |
| **Tier 3 — Stratified Integrated Copied-Box Pilot** | **`120–150M`** | Full end-to-end copied-box digest on 3 stratified papers from `61e8eee4` covering heavy formal theorems (`milgrom1982theory` or `kahneman2013prospect`), multi-row HTML empirical tables (`baker2002market`), and dense terms/bridges (`bertrand2003managing` or `adrian2016covar`), recording per-pool gross & cache/unit, planner calls, actual tool concurrency, p90/max context, first-pass/final validation outcomes, retries/escalations, and **blinded scholarly comparisons** (Bridge omitted qualifiers & false positives; Term distinctions/definitions/derivations/examples; empirical cells/uncertainty/qualifications; formal hypotheses/logical force/endpoints/reasoning). |

**Non-negotiable acceptance rule:** Any token reduction accompanied by thinner Term Card distinctions or derivations, altered or fabricated quotations, mislabeled empirical table cells or uncertainty statistics, weakened formal adversarial scrutiny, lost citation nuance, false-positive Bridges, out-of-scope edits, or unresolved recovery obligations **fails acceptance**.
