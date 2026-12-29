# Helium Economics Digest Swarm — Phase 3 Measured Savings Audit & Phase 4 Token-Efficiency Proposal and Design Combination

Owner: Xingtong Chen  
Date: 2026-12-29  
Status: Converged Engineering Proposal & Design Combination (Read-Only; Implementation Deferred)  
Runs Audited: `27db3d1b-9471-4a89-a884-a7ffa914c494` (Pre-Phase 3, 20 papers, 949 agents) vs. `7692c73c-0385-435f-a166-83d024e869f5` (Post-Phase 3, 20 papers, 821 agents) — **1,770/1,770 transcripts parsed**  
Joint Review Record: Two-round mutual audit and critique between Antigravity and Astra (`gpt-6.3-astra`, high effort, standard tier, read-only, session `01a2c027-a1b6-7671-a0ba-0bb6b8c06973`)

---

## Executive Summary

**Phase 3 (`0d44bef2`) delivered a large, verified token reduction across every major workload denominator.** Across two disjoint 20-paper Helium economics digest batches (`27db3d1b` before Phase 3 vs. `7692c73c` after Phase 3, both achieving `ok: true` and `residual: 0`), total gross tokens dropped from **1,676.35M (`83.818M`/paper)** to **1,199.43M (`59.972M`/paper)** — an observed saving of **476.92M gross tokens (`−23.846M`/paper, `−28.45%`)**, beating even Phase 3's `63–69M`/paper stretch target. Uncached input fell `−25.66%` (`6.102M → 4.537M`/paper), cache read fell `−28.97%` (`76.433M → 54.287M`/paper), output fell `−10.53%` (`1.283M → 1.148M`/paper), and total agents fell by `128` (`949 → 821`). Normalized by output volume, gross tokens declined **`−22.66%` per card**, **`−29.26%` per model part** (parts actually increased `1,910 → 1,932`), **`−28.39%` per term**, and **`−33.15%` per verified bridge** (bridges increased `569 → 609`).

**Three structural conclusions govern Phase 4:**

1. **The coordinator is now the single largest token sink.** The `gemini-4-neon-high` coordinator burned **`372.791M` cache reads (`18.640M`/paper)** — **`34.34%` of all cache reads** and **`31.51%` of gross tokens** in `7692c73c` — riding up to the `512k` auto-compaction ceiling three times while executing `488` `read_board`-only turns (`146.44M` cache) and `480` swarm-management turns (`144.73M` cache). Solving coordinator context accumulation via Antigravity's sanctioned native `swarm` worker-helper hierarchy (**Ephemeral Stage Sub-Coordinators**, `P4.15`, gated by a synthetic Tier-0 test) is the single highest-leverage Phase 4 move.
2. **High-value compiler, parser, and context-matching defects remain in workers.** Six concrete defects still burn tens of millions of worker tokens and threaten scholarly fidelity: (a) `zt-digest call -` JSON schema amnesia (`145` explicit failure records, zero `"arguments"` examples in `worker-briefs.md`), (b) a systematic empirical table-note parser bug (`10/10` empty notes in `hausmann2007export`, `8/8` in `rodriguez2000trade`, producing negative "standard errors" and driving `143` open cards across `59` empirical review packets into `15` ad-hoc `mre-fix` workers burning `21.18M` cache), (c) persistent formal R1 proof defects (`71.9% → 74.64%` non-OK) and missing `目的：` in split-derivation skeletons, (d) Term Cards (`tc`, still #1 worker sink at `112.16M` cache) leaving `114/144` initial math rows off the dedicated `P3.2` evidence path while `209/353` (`59%`) eventual math rows arrive via `tc-concept` promotions and `76` heading-only / `73` odd-`$` definitions pollute `275` dispatched files, (e) `314` `ByteOffset` pagination reads (`150` offset-only turns, `13.35M` affected cache) across `>46 KiB` packet files, and (f) Bridge over-fragmentation (`36 → 78` workers, `91%` singletons at `M = 160 KiB` despite `max_ctx = 116k`).
3. **Horizontal widening (`LE`) works best as bounded singleton elimination, guided by parallel tool-call amortization.** Target-normalized `7692c73c` data show that Helium parallelizes tool calls across paired packets, making `k=1 → k=2` singleton folding strongly cache-reducing for both workers and coordinator (`mre`: `64.7k → 33.8k`/card; `br`: `43.9k → 28.5k`/source; `mr-formal`: `34.4k → 16.3k`/part; `tc-math`: `895.6k → 238–245k`/row). At the same time, native `then`-continuation chains (`cc` has `94` files / `1,033` entries; `tc-concept` has `168` files / `1,138` rows), semantic target caps (`121` figures, `1,528` term-merge rows, `75/85` 12-source Bridge packets), and selection-bias/thinning checks (`tc-math` singletons average `3.43` derivations vs. `2.15` at `k=4`) prohibit aggressive unbounded widening. We lock a realistic, quality-safe band of **`695–730` task workers** (down from `820`, plus `14–16` ephemeral stage dispatchers counted separately when D3 is enabled).

| Pipeline Version | Gross Tokens / Paper | Uncached In / Paper | Cache Read / Paper | Output / Paper | Relative to Phase 2 |
|---|---:|---:|---:|---:|---:|
| **Phase 2 Baseline (`27db3d1b`, measured)** | **83.818M** | 6.102M | 76.433M | 1.283M | — |
| **Phase 3 (`7692c73c`, measured)** | **59.972M** | 4.537M | 54.287M | 1.148M | **−28.45%** |
| **Phase 4 Fallback (without D3, projected)** | **51–57M** *(central ~54M)* | 3.96–4.44M | 46.0–51.5M | 1.10–1.21M | **−35.6%** *(central)* |
| **Phase 4 Full (with D3, projected)** | **44–51M** *(central ~47M)* | 4.05–4.60M | 39.0–45.0M | 1.11–1.23M | **−43.9%** *(central)* |

### Source Path Abbreviations Used Throughout

| Abbr | Path |
|---|---|
| `R` | `E:\zet\tools\zt-digest\src\` |
| `Z` | `E:\zet\tools\zt-check\src\` |
| `C` | `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` |
| `W` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\worker-briefs.md` |
| `K` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\SKILL.md` |
| `E` | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm_commands.py` |
| `S` | `C:\Users\chenx\.gemini\antigravity\brain\7692c73c-0385-435f-a166-83d024e869f5\scratch\` |

---

## 1. Measured Phase 3 Effectiveness & Token-Savings Audit (`27db3d1b` vs. `7692c73c`)

### 1.1 Reconciled Grand Token Gauge (1,770/1,770 Agent Transcripts)

Both cohorts were reconciled by summing `input_tokens` (uncached), `cache_read_tokens`, and `output_tokens` across every `PLANNER_RESPONSE` event (retaining usage on failed planner calls), using the logical digest completion cutoff at call `1,668` (`2026-12-28T06:24:41Z`) for `27db3d1b` (the 9 subsequent calls in `27db3d1b`'s coordinator transcript handled an unrelated post-run archiving task) and all `1,272` coordinator calls + `820` worker transcripts for `7692c73c`. The relocated 948 worker transcripts of `27db3d1b` under `E:\antigravity-subagent-records\` were independently re-parsed by Astra and cross-checked against `docs/econ-digest-helium-token-efficiency-phase3-proposal.md:45–95`.

| Metric | `27db3d1b` (Pre-Phase 3) | `7692c73c` (Post-Phase 3) | Absolute Delta (20 Papers) | Delta / Paper | % Change |
|---|---:|---:|---:|---:|---:|
| Agents (1 coord + workers) | 949 | 821 | −128 | −6.40 | −13.49% |
| Planner Calls | 15,496 | 11,802 | −3,694 | −184.7 | −23.84% |
| Uncached Input | 122,046,900 | 90,733,417 | −31,313,483 | **−1.566M** | **−25.66%** |
| Cache Read | 1,528,650,467 | 1,085,745,725 | −442,904,742 | **−22.145M** | **−28.97%** |
| Output | 25,653,608 | 22,951,362 | −2,702,246 | **−0.135M** | **−10.53%** |
| **Gross Tokens** | **1,676,350,975** | **1,199,430,504** | **−476,920,471** | **−23.846M** | **−28.45%** |

### 1.2 Role & Model Split (`7692c73c` vs. `27db3d1b`)

| Role / Model | Agents (`27db` → `7692`) | Calls (`27db` → `7692`) | Uncached In (`7692`) | Cache Read (`7692`) | Output (`7692`) | Gross (`7692`) | Share of `7692` Cache |
|---|---:|---:|---:|---:|---:|---:|---:|
| Coordinator (`gemini-4-neon-high`) | 1 → 1 | 1,668 → 1,272 | 4.624M | **372.791M** | 0.483M | 377.897M (`18.89M`/p) | **34.34%** |
| Model Map (`gemini-4-neon-medium`) | 20 → 20 | 177 → 248 | 1.374M | 9.024M | 0.127M | 10.526M (`0.53M`/p) | 0.83% |
| Helium Workers (`gemini-helium-high`) | 928 → 800 | 13,651 → 10,282 | 84.736M | 703.931M | 22.341M | 811.007M (`40.55M`/p) | 64.83% |

### 1.3 Workload Normalization & Causal Caveat

Both runs passed full archive verification (`verify_report.json`: `ok: true`, `zt_ok: true`, `residual: 0`, `workspace_broken_links: 1` workspace-wide). Because the two 20-paper cohorts are disjoint (zero overlapping citation keys), `−28.45%` is the **observed run-level reduction** rather than an isolated causal treatment effect. Workload normalization confirms that savings hold across every output unit:

| Output Denominator | `27db3d1b` | `7692c73c` | Workload Delta | Gross Tokens / Unit (`27db` → `7692`) | Normalized Savings |
|---|---:|---:|---:|---:|---:|
| Papers | 20 | 20 | 0.0% | 83.82M → 59.97M | **−28.45%** |
| Cards | 6,160 | 5,699 | −7.5% | 272.1k → 210.5k | **−22.66%** |
| Models | 92 | 75 | −18.5% | 18.22M → 15.99M | **−12.23%** |
| Model Parts *(20.8 → 25.8 parts/model)* | 1,910 | 1,932 | +1.2% | 877.7k → 620.8k | **−29.26%** |
| Terms | 1,283 | 1,282 | −0.1% | 1,306.6k → 935.6k | **−28.39%** |
| Figures Shown | 918 | 727 | −20.8% | 1,826.1k → 1,649.8k | **−9.65%** |
| Verified Bridges | 569 | 609 | +7.0% | 2,946.1k → 1,969.5k | **−33.15%** |

### 1.4 Transcript-Derived Stage-by-Stage Comparison (Cache Read, Millions)

| Stage | `27db` W | `7692` W | `27db` Cache | `7692` Cache | Delta Cache | % Change | Diagnostic Note |
|---|---:|---:|---:|---:|---:|---:|---|
| Coordinator (Neon High) | 1 | 1 | 456.58M | 372.79M | −83.79M | **−18.4%** | Standalone waits `395 → 28`; `read_board`-only still `488` (`146.44M`) |
| Term Cards (`tc`) | 107 | 85 | 239.94M | 112.16M | **−127.78M** | **−53.3%** | #1 worker Phase 3 win (`P3.1`, `P3.4`, `P3.19`, `P3.21`), still #1 worker sink |
| Digest (`dg`) | 36 | 16 | 88.37M | 33.54M | **−54.83M** | **−62.0%** | `P3.12` + `P3.13` relation enum & native line coordinates |
| Empirical R1 (`mre`, pre-recovery) | 115 | 62 | 88.41M | 44.82M | **−43.59M** | **−49.3%** | `P3.5` + `2×24/M` (`−48.1%` gross pre-recovery), partially offset by `mre-fix` (`+21.18M`) |
| Model Fill (`mw`) | 70 | 56 | 101.48M | 62.10M | **−39.38M** | **−38.8%** | `P3.18` skeleton inlining cut `mw` `get_card` `158 → 2` |
| Bridge (`br`) | 36 | 78 | 62.46M | 40.64M | −21.82M | **−34.9%** | `P3.10` cut worker cache despite `+42` extra workers (`91%` singletons!) |
| Cited Cards (`cc`) | 30 | 30 | 47.28M | 32.33M | −14.95M | **−31.6%** | `P3.11` helped, but `223` raw `scholar-cache` reads remain |
| Settings Fix (`msf` incl. fixes) | 15 | 12 | 24.52M | 10.40M | −14.12M | **−57.6%** | `P3.9` native packet & valid validation command succeeded |
| Cards-Book (`cb`) | 48 | 31 | 49.56M | 41.73M | −7.83M | **−15.8%** | `P3.4` role briefs + `P3.19`; `48` `ByteOffset` reads remain |
| Model Brief (`mb`) | 37 | 30 | 45.81M | 38.79M | −7.02M | **−15.3%** | Hit `8` SQLite Error 13 failures under `15` concurrent launch |
| Model Architect (`ma`) | 11 | 25 | 45.70M | 40.51M | −5.19M | **−11.4%** | Narrowing protected against `387k` peak blowups (`max` now `195k`) |
| Formal R1 (`mrf`) | 31 | 31 | 11.04M | 8.58M | −2.46M | **−22.3%** | Lean (`p50=78k, max=104k`), `81%` singletons (`25/31`) |
| Link Cards (`lc`) | 20 | 17 | 13.59M | 11.72M | −1.87M | **−13.8%** | Clean; `25` `ByteOffset` reads on `link-gN.md` |
| Split R1+R2 (`ms`+`ms2` / all ordinary splits) | 37 | 34 | 55.69M | 47.22M | −8.47M | **−15.2%** | Still heavy (`ms+ms2` `−11.0%`) due to `74.6%` formal R1 non-OK & `call -` errors |
| Close Family (`mc*`/`mrp*`/`mspc*` vs. `mc*`) | 65 | 73 | 68.12M | 64.52M | −3.60M | **−5.3%** | Only `−6.2%` gross (`77.13 → 72.33M`) despite `−18.5%` models; `117` nonzero cmds in `mc` |
| Formal R2 (`mr2` native) | 24 | 23 | 15.60M | 14.71M | −0.89M | **−5.7%** | Flat; R1 non-OK did not fall (`71.9% → 74.64%`) |
| Formal R3+ (`mr3+`) | 12 | 9 | 8.87M | 6.54M | −2.33M | **−26.2%** | Fewer R4–R6 loops than `27db3d1b` |
| Derive (`md`) | 15 | 13 | 12.85M | 13.51M | +0.66M | **+5.1%** | Slight rise from larger average model size (`25.8` parts/model) |
| Model Map (`mm`, Neon Med) | 20 | 20 | 7.30M | 9.02M | +1.72M | **+23.6%** | More calls (`177 → 248`) on larger/denser papers |
| **Empirical Recovery (`mre-fix`, new ad-hoc)** | 0 | 15 | 0.00M | **21.18M** | **+21.18M** | *(new)* | `59` empirical packets with `143` open cards; `12` `Python was not found` fails |

### 1.5 Phase 3 Implementation Audit (`P3.1`–`P3.22` + Mid-Run Commits)

All Rust changes landed in commit `0d44bef2` (30 files, +4,785 / −418 lines); skill/orchestrator updates landed in `C`, `E`, `K`, `W` on `2026-12-28`.

| ID | Summary | Status | Live `7692c73c` Evidence & Code Citation |
|---|---|---|---|
| `P3.1` | Parser-tested math term JSON | **Effective** | `R/term_cards.rs:126–178,1337–1342,4515–4550`; JSON format errors largely gone |
| `P3.2` | Defining-equation math evidence | **Partial** | `R/term_cards.rs:1184–1202,2197–2273`; **only `30/144`** initial math rows took dedicated evidence path (`114/144` fell back to clipped snippets!) |
| `P3.3` | Conditional term review loading | **Effective** | `W:271–275`; loaded on `33/33` math workers and `43/52` concept workers (those with math promotions) |
| `P3.4` | Role-specific worker briefs | **Highly effective** | `C:2486–2526,2603–2642`; omnibus `worker-briefs.md` reads dropped to `1` (`ms-16`) across `820` workers |
| `P3.5` | Inline empirical R1 live bodies | **Effective, incomplete source** | `R/model/compiler.rs:3138–3250,10594+`; all `118` packets carry live bodies, but missing cross-referenced `sections/` drove `20/59` `mre-fix` packets |
| `P3.6` | Empirical supplied provenance | **Effective** | `R/model/empirical.rs:381–393,511`, `compiler.rs:5245–5253`; all `30` empirical fills carry provenance |
| `P3.7` | Early writer citation checks | **Effective** | `compiler.rs:5254–5257`, `Z/post_digest/settings.rs:173–196,1373` |
| `P3.8` | Fault-scoped close `follow-*.md` | **Partial** | `compiler.rs:486–541,8174–8290`; `38` close packets median `11.5 KiB` (max `87.6 KiB`), but close family still `72.33M` gross |
| `P3.9` | Native `msf` packet & validator | **Highly effective** | `C:4719–4844`; `msf` cache dropped **−57.6%** (`24.52 → 10.40M`) |
| `P3.10` | Bridge compact frozen projection | **Effective, needs v2** | `R/bridge.rs:264–354,966–1000`; saved `21.82M` worker cache, but `85` packets still `8,672 KiB` (`79/85 > 46 KiB`, `91%` singletons at `M`) |
| `P3.11` | Cited-card ranked windows | **Partial** | `R/cited_cards.rs:399–493`; `94` dispatched files (`~1,110 KiB`), yet `223` raw `scholar-cache` reads remain |
| `P3.12` | Digest relation enum | **Highly effective** | `scripts/book-digest/dsh-model-fragments.zh.md:15–22`; `dg` cache fell **−62.0%** |
| `P3.13` | Digest coordinates & shared instructions | **Highly effective** | `R/ledger.rs:10252–10275,10434–10484`, `C:1930–1950`, `W:114–118` |
| `P3.14` | Actual input byte accounting | **Partial** | `C:2226–2282,2353–2383,4506–4529`; skips bytes when no cap is set, misses `pd` `message` (`1,636 KiB`), under-counts nested `then` rows |
| `P3.15` | Bounded Helium LE (`S/M/L`) | **Mostly effective** | `C:4267–4278,4567–4572,5611–5627,6630–6637,7300–7309`; `br` over-restricted to `M` (`36 → 78` W); `mb` breached `max_concurrent: 12` (`15` launched) |
| `P3.16` | Formal proof obligations | **Implemented, unproven** | `compiler.rs:4563,8289,10806+`; present in all formal fill/derive/split packets, yet formal R1 non-OK rose `71.9% → 74.64%` |
| `P3.17` | Empirical title edit + head sync | **Effective** | `compiler.rs:7668,7942–7960`, `W:224–227`; title fixes observed in receipts |
| `P3.18` | Fill full skeletons | **Highly effective** | `compiler.rs:8728–8776,10405+`; `mw` `get_card` calls dropped `158 → 2` |
| `P3.19` | Windows `python3.exe` guard | **Effective on native pools** | `0` failures in emitted pools; **`38` failures** leaked in hand-spawned ad-hoc recovery workers (`mre-fix`, `mcf`, `mcv`, `mcr2`, etc.) |
| `P3.20` | Coordinator choreography | **Partial** | `K:47–54`; `swarm_wait`-only fell `395 → 28`, but `read_board`-only (`488`, `146.44M`) + `3` `512k` compactions leave coordinator at `34.34%` of cache |
| `P3.21` | Compact advisory `T4` | **Highly effective** | `R/term_cards.rs:3228–3284`; `4,177` lines collapsed to `576` compact lines |
| `P3.22` | Pre-clip math classification | **Effective** | `R/term_cards.rs:2330–2373,2552–2588`; preserves `R0316` |

*Mid-run bug fixes already landed during `7692c73c` (not duplicated in Phase 4):* `e61a339e` (`proof_unbound`/`uncovered` close routing & OCR-spaced math decimals), `1d650f99` (period-numbered refs, multi-letter years & adjacent transpositions in cited `C3`), `029cb398` (fixed mathematical/econometric noun exemptions in `Z/text.rs:632–634,2409–2416` for `R4`), and `e7a88635` (20 post-digest reports).

---

## 2. Context-to-Task Matching Audit & Verified Code Defects (`7692c73c`)

### 2.1 `zt-digest call -` Schema Amnesia & Ad-Hoc Recovery Leakage (`P4.3`, `P4.4`)

Across `7692c73c`, we recorded **`145` explicit `zt-digest call` failure records** (`90` `missing string argument 'at'`, `30` `failed to read --help`, `21` `unknown tool 'read_card'`, `2` `unknown tool 'update_card'`, `2` other aliases), preceding `~7.46M` cache reads on immediately following planner turns (diagnostic upper bound).
- **Root cause in briefs (`W`):** Zero sections of `worker-briefs.md` include the exact JSON key `"arguments"`. Workers in `mc`, `ms`, `ms2`, `msf`, `org`, `pi`, `mcf`, and `mb` repeatedly guessed `{"tool":"get_card","args":{"address":"..."}}`, `{"tool":"get_card","at":"..."}`, or `{"tool":"read_card",...}`.
- **Root cause in Rust (`R/calls.rs`):** `calls.rs:411–413` defaults a missing `arguments` field to `{}` (so mistyped `args` silently reaches MCP as empty arguments -> `missing string argument 'at'`), and `calls.rs:1282–1313` treats any unrecognized positional flag such as `--help` as a file path (`os error 2`).
- **Ad-hoc recovery leak:** Coordinator hand-wrote prompts for `mre-fix`, `mcf`, `mcv`, `mcr2`, and `mcf-*`/`mcv-*` without emitting deterministic specs, causing **`38` `'Python was not found'` failures** (zero in all natively emitted pools).

### 2.2 Systematic Empirical Table-Note Parser Defect & Missing Same-Book Fallback (`P4.5`, `P4.6`)

`59/118` (`50%`) empirical R1 review packets returned `open > 0` (`143` open cards total), forcing `15` `mre-fix` workers (`21.18M` cache).
- **Compiler correctness bug (`R/model/tables.rs`):** `tables.rs:22–25` only recognizes notes starting with explicit labels (`注：`, `Note:`, or a narrow star regex), `tables.rs:289–295` scans only **4 physical lines** after a table, and `tables.rs:393–420` silently defaults parenthetical statistics to **`se`**, which `R/model/empirical.rs:302–316` renders as a factual `- 标准误：` line (and `empirical.rs:320–330` can emit `见表注` even when no legend was captured).
- **Verified damage:** `hausmann2007export/tables.json` has **`10/10` empty notes** despite `sections/s10.md:19,49,67` explicitly stating `括号内为稳健 $t$ 统计量`. Worse, **`rodriguez2000trade/tables.json` has `8/8` empty notes** and accounted for **`63/143` (`44%`) of all open empirical cards**, including **negative values labeled as standard errors** (`-3.128`, `-1.851`, `-2.182`)!
- **Missing same-book source fallback (`W:211,224–227`):** `20/59` (`33.9%`) open empirical packets cited `"缺原文"` / `"不在所附原文中"` for cross-referenced sections, tables, or figures in the same staged paper because `mre` lacked an explicit read-only same-book `sections/` fallback locator.

### 2.3 Formal First-Pass Proof Defect Rate & Split-Derivation Contract Mismatch (`P4.7`)

Deduplicated formal review outputs across `7692c73c` (`S/step3_split*_jobs.json.summary.json`):

| Formal Review Wave | Cards Reviewed | OK | Fix | Split | Non-OK Rate |
|---|---:|---:|---:|---:|---:|
| **Formal R1** *(vs. `71.9%` in `27db3d1b`)* | **280** | **71** | **206** | **3** | **74.64%** |
| Formal R2 | 215 | 159 | 56 | 0 | 26.05% |
| Formal R3 | 63 | 61 | 2 | 0 | 3.17% |
| Post-close formal | 122 | 109 | 13 | 0 | 10.66% |

Despite `P3.16` proof obligations appearing in every formal fill/derive/split packet, aggregate R1 non-OK did not fall (`71.9% → 74.64%`), keeping `ms`/`ms2` (`47.22M` cache) and `mc*` (`64.52M` cache) expensive. Furthermore, `R/model/compiler.rs:6801–6802` initializes split derivations without `目的：`, directly contradicting `Z/post_digest/draft_diff.rs:303–320` (observed live on `persson1994inequality/1|d|a|2|a|a|2`).

### 2.4 Term Cards Evidence & Promotion Gaps (`P4.9`)

`tc` remains the #1 worker sink (`112.16M` cache, `85` workers, `356` `sections/` reads):
- **Hidden workload via nested `then` lists:** `tc-concept` (`52` W, `71.77M` cache) actually processed **`168` native files and `1,138` rows** (`p50=19`, `max=48`), including **`209` promoted math rows** — meaning **`59%` of all `353` eventual math rows** were written through the concept pathway (`144` started in `tc-math`)!
- **`P3.2` coverage gap:** `R/term_cards.rs:1185–1201,2197–2206` only runs dedicated `write_math_evidence` when `definition_formula` succeeds; symbol-table-classified math terms skip it. **Only `30/144` initial math rows took the dedicated path**, leaving `114/144` on generic clipped snippets (`33/33` math workers read `sections/`, `211` reads).
- **Heading-only & mid-formula snippet defects:** Across all `275` dispatched files (`159` top-level + `116` `then`), `R/term_cards.rs:2374–2396` produced **`76/2,237` heading-only `定义句`**, **`76/2,055` heading-only `书中原文`**, and **`73/2,237` odd-`$` clipped definitions** (e.g., `persson1994inequality` `t004.md` clipped right before `$\tilde{k}$`), and `1192–1200` omits stored line coordinates on generic snippets.

### 2.5 Cited Cards Bilingual Duplication & Raw-Source Fallback (`P4.10`)

`cc` (`30` W, `32.33M` cache) actually processed **`94` native files and `1,033` citation entries** (`p50=42` entries/W, `max=48`, `20/30` workers `>24` entries) via `then` lists:
- `56` entries (`5.42%`) had `"没有找到候选行"` and `56` carried ambiguity warnings.
- `R/cited_cards.rs:45–47,399–450` clips excerpts at `240` chars and deduplicates only by line number, rendering paired English + Chinese lines in bilingual Markdown as two separate clipped fragments (`3,041` candidate lines), driving **`223` raw `scholar-cache` accesses** (`96` `read_file`, `127` Python grep commands, `19` spills).

### 2.6 Bridge Candidate Anatomy & Over-Fragmentation (`P4.11`)

Across all `85` Bridge packets (`8,672 KiB`, `971` sources, `6,016` candidate references):
- `R/bridge.rs:975–983` already deduplicates candidates per packet into **`5,142` rendered candidate blocks** (`3,801` distinct addresses, `~6,783 KiB`, **median `1,339 B`/block**). Because `bridge.rs:46` sets `CANDIDATE_DIGEST_CHARS = 850` in **characters** (not UTF-8 bytes, where Chinese averages `~3 B/char`), each block averages `~101 B` header + `81 B` repeated metadata + `44 B` locator + `~1,090 B` prose.
- `79/85` packets exceed `46 KiB` (`median 105.9 KiB`, `p90 123.4 KiB`, `max 161.0 KiB`), driving **`125` `ByteOffset` reads**. Because `M = 160 KiB` rejected pairing two `~106 KiB` packets, **`71/78` (`91%`) Bridge workers became singletons** (`36 → 78` W) despite low peak context (`p50=93k, max=116k`).
- **Crucial compression reality check:** Even clipping candidate blocks to `600–700 B` leaves `72–75/85` packets `>46 KiB` (`median 61–67 KiB`), and `75/85` packets have `12` sources (so a `30`-source cap mathematically requires `≥38` W; FFD gives `40–43` W). Therefore, **byte-aware `bridge-compact-v2` + `≤43 KiB` read projections (`P4.11b`) + `2×24 / L` pairing** solves both pagination and fragmentation without destructive evidence clipping!

### 2.7 Residual Correctness, Concurrency & Accounting Defects (`P4.1`, `P4.2`, `P4.8`, `P4.12`)

- **Skeleton R4 gap (`P4.8`):** `R/skeleton.rs:372–571` omits `Z/core.rs:1884–1886` passive checks, letting `brynjolfsson2000beyond/1|e` fail later in `zt-check`.
- **Post-import R19 (`P4.8`):** `W:395–399` and `E:662–684,1046–1064` do not reject repeated `# Title` lines in `body` (`Z/core.rs:354–359`), forcing `pi-fix-4` on `hausmann2007export`.
- **SQLite Error 13 in `mb` (`P4.12`):** **`8` `database or disk is full: Error code 13` failures across `7` `mb` workers (`mb-18..26`)** occurred when the coordinator launched **`15` concurrent `mb` workers** despite `step3_brief_bundles.json` declaring `max_concurrent: 12`. Each `search_cards` call loads a full sorted archive snapshot (`src/archive.rs:1465–1474`) for literal substring matching (`src/ops.rs:4795–4835`), risking temporary sort-storage exhaustion under excess concurrency.
- **Dispatch & telemetry accounting gaps (`P4.1`, `P4.2`):** `C:2353–2368` skips byte calculation whenever no byte cap is active; `_bundle_inputs` misses `pd`'s `message` field (`1,636 KiB` across `69` jobs); `C:2274–2276` walks `then` files for bytes but target weighting under-counts nested `then` rows; oversized singletons (`C:2371–2382`: `3` `br` > M, `2` formal `mw` up to `230.5 KiB`, `1` `msf` at `13` targets) lack explicit diagnostics; and mutable manifest overwrites (`step3_derive_settings_bundles.json` reporting `0` bundles while `11` workers ran `25` packets; `step3_close_rereview_bundles.json` naming `mr2-*` for `mcr-*`) hinder post-run audits.

---

## 3. Vertical (`VM`) × Horizontal (`LE`) Task-Range Evaluation & Cache Physics

### 3.1 Empirical Parallel Tool-Call Amortization & Revised Cache Model

A naive linear cache model assuming zero turn amortization (`ΔC_worker ≈ (T-1)(L-F) - L`) fails sharply on Helium workers because Helium executes **parallel `read_file` and `write_file` tool calls across bundled packets**. Target-normalized measurements from `7692c73c` prove that eliminating `k=1` singletons into `k=2` (or `k=3–4` for small jobs) cuts worker cache per semantic unit by **35%–73%** before counting coordinator savings:

| Pool (`7692c73c`) | Packets (`k`) | `n` | Avg Units | Calls/W | Tools/W | Mean Max Parallel Reads | Avg Max Ctx | Input/Unit | **Cache / Unit** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mre` (emp R1, cards) | 1 | 6 | 11.3 | 11.7 | 16.7 | 3.5 | 90.9k | 6.8 KiB | **64.7k** |
| | 2 | 56 | 21.4 | **12.0** | 21.0 | 4.2 | 89.3k | 3.6 KiB | **33.8k (−47.8%)** |
| `br` (Bridge, sources) | 1 | 71 | 11.8 | 9.0 | 13.5 | 2.5 | 92.1k | 10.0 KiB | **43.9k** |
| | 2 | 7 | 18.7 | **8.4** | 16.0 | 3.0 | 101.4k | 7.4 KiB | **28.5k (−35.1%)** |
| `mr-formal` (parts) | 1 | 25 | 8.4 | 6.7 | 10.6 | 3.0 | 74.6k | — | **34.4k** |
| | 2 | 4 | 11.2 | **5.2** | 11.8 | 5.0 | 74.3k | — | **16.3k (−52.6%)** |
| | 3 | 2 | 12.0 | 6.5 | 18.5 | 7.0 | 82.2k | — | **24.9k** *(knee bends)* |
| `tc-math` (rows) | 1 | 6 | 1.2 | 16.7 | 29.2 | 4.3 | 89.6k | — | **895.6k** |
| | 3 | 5 | 4.2 | **13.6** | 36.2 | 5.0 | 110.3k | — | **238.4k (−73.4%)** |
| | 4 | 21 | 5.4 | 15.0 | 42.9 | 6.1 | 128.1k | — | **245.3k** *(saturates)* |
| `mb-empirical` (models) | 1 | 5 | 1.0 | 20.4 | — | — | 106.5k | 71.9 KiB | **1,425.9k** |
| | 2 | 5 | 2.0 | 17.8 | — | — | 118.5k | 36.1 KiB | **670.1k (−53.0%)** |
| | 3 | 5 | 3.0 | 16.0 | — | — | 133.5k | 28.8 KiB | **423.7k (−70.3%)** |
| `pd` (dialogue jobs) | 1 | 1 | 1.0 | 6.0 | 8.0 | 2.0 | 41.1k | — | **183.3k** |
| | 4 | 17 | 4.0 | **5.6** | 13.9 | 4.0 | 80.0k | — | **67.5k (−63.2%)** |

**Two critical qualifications (caught by Astra in Round 2):**
1. **Input-size selection bias:** In `mre`, `k=1` singletons carried `6.8 KiB/card` vs. `3.6 KiB/card` in `k=2` pairs; in `br`, `k=1` carried `5.43` candidate blocks/source vs. `4.40` in `k=2`. Pairing small/moderate packets works cleanly; pairing two already-heavy packets risks blowing past the batching saturation knee `k_*`.
2. **Scholarly thinning check in `tc-math`:** Inspecting actual `tc-math` JSON drafts shows `k=1` averaged `23,816 B`, `3.43` derivations, `8.14` hypotheses, `28.86` symbols, `4.00` limits per row vs. `k=4` averaging `12,848 B`, `2.15` derivations, `6.20` hypotheses, `18.18` symbols, `2.80` limits. Observational data cannot distinguish intrinsic term complexity from assignment thinning, so `tc-math` residual pairing requires matched semantic quality verification.

**Converged Piecewise Cache Model & Acceptance Rule:**
Model planner calls as `T(k, B, U, E, O) = T_0 + α_1 (k - 1) + α_2 max(0, k - k_*) + g(B, U, E, O)` (where `k` = packets, `B` = deduplicated mandatory bytes, `U` = actual semantic targets incl. `then`, `E` = conditional rereads, `O` = authored output, `k_*` = batching saturation knee). Accept merging `A` and `B` into `AB` only when `C_AB + R_AB < C_A + C_B + H_saved` (evaluated separately for uncached input, cache read, output, and gross, where `R_AB` is incremental recovery/rereview cost and `H_saved` is marginal coordinator saving under the active coordinator architecture). Revise `W:18` to explicitly permit parallel tool calls for independent reads and disjoint draft writes while keeping sequential ordering for check-dependent edits, live archive mutations, claims, and publications.

### 3.2 Locked Horizontal Widening Decision Matrix (`P4.17–P4.20`)

Replay-verified against all retained `7692c73c` manifests (including `then` chains, `pd` `message` bytes, image caps, and review-round boundaries):

| Pool | `7692` W | Phase 4 Target W | Locked Bounds & Quality Guardrails |
|---|---:|---:|---|
| `br` (Bridge) | 78 | **43–46** | `2×` / `24` sources / `L (240 KiB)` initially (same-book preferred, cross-book residuals with isolated frozen plans) + `P4.11`/`P4.11b`. Replay with current sizes already hits `43` W without aggressive clipping! |
| `te` (Terms Explore) | 37 | **19–22** | `2×` slices / `M` (`3×` only in separately validated small-slice pilot); preserve independent outputs |
| `cl` (Cited List) | 20 | **5–8** | Cross-book `4×` / `S (96 KiB)` |
| `pd` (Post-Dialogue) | 18 | **12–14** | Cross-book `6×` / `M`, counting `1,636 KiB` `message` files; preserve independent pair verdicts |
| `fr` (Figure Review) | 14 | **10–12** | `2×` / `M` (`3×` small inputs); actual inputs total `1,331 KiB` |
| `cbf` (Step 4a Fix) | 14 | **7–9** | Cross-book `3×` independent draft repair packets / `S`; preserve child checks |
| `fig` (Figures) | 12 | **9–10** | `3–4×` / `S`, strictly retaining existing `16`-image cap (`121` images → min `8` W) |
| `tm` (Terms Merge) | 9 | **7–8** | `4×` / `300` rows / `S`, preserving `>150`-row single-book isolation (`C:3175–3178`) |
| `mr-formal` (R1) | 31 | **19–22** | Pair eligible singletons `2×` / `16–18` parts / `M`; disjoint `ALLOW`, fresh reviewer context |
| `mr2-formal` (R2) | 23 | **18–20** | Pair eligible singletons `2×` / `16–18` parts / `M` after bulk `get_cards` live reread (`P4.3`) |
| `mcr-formal` | 13 | **12–13** | Pair only within identical review round, `16–18` parts / `M` *(paired `mcr` showed `81.2k` vs `75.9k`/part)* |
| `mcr-empirical` | 11 | **11** | **Hold solo** (changed empirical reviews stay isolated) |
| `tc-math` | 33 | **28–31** | Cross-book small residuals only (`≤4` pkts / `≤8` rows / `M`), separate notation & source namespaces, matched semantic quality audit |
| `mre` (emp R1) | 62 | **60–62** | **Retain `2×24 / M`** (reject `3×36`); conditional cross-book pairing of small singletons only (`mr-32` `133.4 KiB` stays solo under `M`) |
| `cc` (Cited Cards) | 30 | **28–30** | **Hold heavy jobs** (`20/30 > 24` entries); optional tiny-tail pairing only (`≤24` actual entries / `M`, e.g., `2+14`, `7+8`) |
| `mre-fix` (emp recovery) | 15 | **6–10** | Shrink via upstream prevention (`P4.5` tables + `P4.6` source fallback); emit remainder natively (`P4.4`) |
| **Protected pools** *(400 W)* | 400 | **400** | **Explicitly protected from widening:** `tc-concept` (`52`), `mw` (`56`), `cb` (`31`), `ma` (`25`), `mb` (`30`), `dg` (`16`), `mm` (`20`), `mc` (`19`), `ms`/`ms2` (`34`), `md` (`13`), `msf` (`11`), `lc` (`17`), `mr3+` (`9`), `ef`/`fg`/`mx`/`org`/`ph`/`pi` (`32`), ad-hoc `mc*` tail (`35`) |
| **Total Task Workers** | **820** | **695–730** | Exact replay arithmetic `694–728` (central `~710`). **Separately add `14–16` stage dispatchers if D3 passes.** |

### 3.3 Vertical Task-Range (`VM`) Decisions

| Vertical Candidate | Decision | Rationale |
|---|---|---|
| `org → sk` (`VM4`) | **Retain** | Proven `5` W (`7.25M` cache) with publication and `skeleton-start` barriers |
| `mre → local ALLOW fix` | **Retain & strengthen** | Keep direct evidence-supported prose/title fixes within `ALLOW` + same-book `sections/` fallback (`P4.6`) |
| `mre → compiler numerical repair` | **Reject** | Compiler-owned table/cell numbers must route through deterministic `tables.rs` correction & revalidation |
| `cb → cbf` warm continuation | **Conditional only** | Only after authoritative gate and only if remaining `cb` context makes `3` extra turns cheaper than a fresh `47k` `cbf` worker |
| `te → cl`, `te → tm`, `cl → cc` | **Reject** | Distinct evidence domains, full-pool merge dependency, and intermediate gates |
| `mr → ms`, `ms → changed mr`, `brief → architect → writer` | **Reject fusion** | Independent adversarial review and professional role separation are non-negotiable scholarly invariants |

---

## 4. Coordinator Compression & Ephemeral Stage Sub-Coordinators (`D1–D3`, `P4.13–P4.16`)

### 4.1 Measured Coordinator Bottleneck (`7692c73c`)

The `gemini-4-neon-high` coordinator burned **`372.791M` cache reads (`18.640M`/paper)** across `1,272` calls, hitting the `512k` auto-compaction ceiling three times (planner indices `338`: `512,067 → 39,177`; `687`: `511,547 → 40,105`; `975`: `510,500 → 40,939`; mean `~293k` cache/call). `read_board`-only turns (`488` calls, `146.44M`) and swarm-management turns (`480` calls, `144.73M`) consumed `78.1%` of coordinator cache, with `300` single-worker kills, `142` single-worker adds, `291` board notifications, and `200` stop-hook blocks requiring unread-message handling. Marginal coordinator cache varies strongly by context regime (`~106k`/W in early `te+cl`, `~246k`/W in `mr`, `~528k`/W in `mw`, `~416k`/W in `tc`, `~258k`/W in `br`).

### 4.2 Ephemeral Stage Sub-Coordinator Architecture (`P4.15`, Realizing D3 Natively)

Rather than depending on an unsupported manual `/compact` API, Phase 4 uses **Antigravity's documented, sanctioned `swarm` worker-helper hierarchy**:
- The `swarm` tool specification explicitly permits workers to call `swarm(action="add"/"kill"/"status"/"models")` to spawn and retire their own helpers, while the Root Coordinator retains global `kill`/`model` authority.
- `members.json` confirms every newly spawned member initializes with `"wait_since": <current_seq>, "last_read_seq": <current_seq>` (zero historical board replay), `role: "coordinator"` supports `"wake_mode": "mentions"`, `org-1` demonstrated native `mentions_only: true`, and coordinator step `589` demonstrated selective `read_board(seqs=[221])`.

**16-Segment Stage Decomposition & Counterfactual Replay (Verified by Astra on `7692c73c`'s Exact Context Trajectory):**
Splitting initial model review (`stage-3c-review`) from split/changed-rereview (`stage-3c-revise`) saves an extra `21.8M` cache over a 15-segment layout:

| Segment | Scope | Simulated 16-Segment Coordinator Cache (20 Papers) |
|---|---|---|
| `stage-00`..`stage-025` | Prep+Figures (`00`), Terms+CitedList+Merge (`01`), Digest (`02`), Model-Map+Events+Findings (`025`) | At `40k` fresh start: **`142.12M`** (`7.11M`/p) |
| `stage-3c-plan`..`close` | Brief+Arch (`plan`), Fill+Settings+Derive (`write`), Initial Review+Emp Recovery (`review`), Split+Changed Review (`revise`), Close+Explain (`close`) | At `60k` fresh start: **`167.10M`** (`8.36M`/p) |
| `stage-4a`..`stage-7` | Card Cycle (`4a`), Link+Cited (`4b-link`), Term Cards (`4b-term`), Org+VM4+FigReview (`5-structure`), All-Book Bridge (`5-bridge`), Term-Link+Verify (`6`), Post-Digest (`7`) | At `80k` fresh start: **`192.08M`** (`9.60M`/p) |

*(Initial `stage-00` and final `stage-6`/`stage-7` verification may remain root-owned for authority simplicity; Benchmark 1 runs **Neon High** on every stage dispatcher to isolate context-reset effects before testing Neon Medium on mechanical dispatch stages.)*

### 4.3 Five Mandatory Hidden-Bug Mitigations in D3

1. **Selective Board Consumption (`read_board(seqs=[...])`):** Even when `mentions_only: true` sleeps Root during a stage, calling `read_board(since=...)` ingests all intervening helper traffic (`org-1` behavior). Root MUST read only the notified completion sequence via `read_board(seqs=[...])` (Gate 0 must confirm this satisfies unread-message / stop-hook enforcement).
2. **Eliminating Literal `@coordinator` in Child Briefs:** `826/827` board posts in `7692c73c` contained literal `@coordinator` from generated briefs. Emit an explicit `"report_to": "stage-3c-review-01"` field in every child spec and enforce a deterministic linter rejecting unintended literal root mentions in nested dispatch payloads.
3. **Explicit Root vs. Stage-Dispatcher Authority Split:**

| Responsibility | Root Coordinator | Stage Dispatcher (`stage-*`) | Helpers |
|---|---|---|---|
| Global batch identity, `swarm_pane`, all-book barriers | **Owns** | Read-only | Scoped read |
| Stage wave scheduling & helper lifecycle | Emergency `kill`/`model` | **Owns its helpers** | None |
| Archive commit / `apply` / `publish` / `finish-batch` | **Owns (Benchmark 1)** *(explicit lease later)* | Prepares compact transition receipts | Never (`W:9`) |
| R3 substantive escalation & `same: true` dialogue audit | **Owns** (`K:239,361`) | Escalates | Reports |
| Scoped direct writes (`ALLOW` cards) | Supervises | Supervises | Permitted roles only |

4. **Compact Scheduling Projections (`P4.14`):** Full bundle manifests reach `814 KiB` (`step4b_term_bundles.json`) and `386 KiB` (`step3_review_bundles.json`). Fresh stage dispatchers MUST load only a compact scheduling projection (`worker_id`, `generation`, `spec_path`, `sha256`, `role`, `model`, `wave`, `book`, `write_scope`, `expected_receipt`) for the active wave, never the raw manifest.
5. **Crash, Deadlock & Orphan-Helper Recovery + Ordered Fallback:** Persist `attempt_id` and parent-child ownership before dispatch; never retire `stage-*` until `swarm(action="status")` proves zero live helpers (since *"killing a worker does not kill its helpers"*); verify committed writes from ledger receipts before reissuing unresolved work. Gate 0 must confirm crash/termination visibility while Root waits. **Ordered fallback if Gate 0 fails:** disable nested dispatch and run single-coordinator with `P4.13` compact receipts, grouped retirement, pointer-only dispatch, and Phase 4A+4C (`51–57M`/paper).

---

## 5. Universal `≤43 KiB` Immutable Read Projections (`P4.11b`)

Across `7692c73c`, workers issued **`314` `ByteOffset` reads** across `291` distinct planner responses (`150` offset-only turns, `13.35M` cache on affected turns: `br` `125`, `cb` `48`, `lc` `25`, `cc` `22`, `fr` `14`, `mr` `14`, `ms` `14`, `mw` `13`), with UTF-8 boundary offsets (`46078`, `46079`) proving naive arithmetic chunking is unsafe.

**Seven Downstream Contracts Protected (Caught by Astra in Round 2):** Naive replacement of canonical `.md` files with `.p1.md`/`.p2.md` shards would break: (1) `R/card.rs:908–935` existing `.pN.md` native continuation semantics (`41` reads hit `fix-*.pN.md`), (2) `C:2142–2154` `ALLOW` extraction from `files[-1]`, (3) `C:1596–1615,5550–5569` output/receipt derivation from `files[-1]`, (4) `C:2908–2909` frozen term prompt validation, (5) `R/ledger.rs:14065–14083,14475–14519` link ledger input hashes, (6) `R/bridge.rs:936–946,1023–1032` resume headers, and (7) `R/model/compiler.rs`/`C:2197–2206` packet normalization.

**Locked Sidecar Contract (`zt-read-projection-v1`):**
- Keep every canonical `files`, `fallback`, `then`, job ID, output, receipt, and `ALLOW` path **100% untouched**; derive all checks, targets, receipts, and `ALLOW` before projecting.
- For any canonical `.md` input exceeding **`43,008` UTF-8 bytes or `720` lines**, emit immutable sidecar chunks under `read-projections/<canonical-sha256>/manifest.json` + `chunk-0001.md`, `chunk-0002.md`, ... (or batch scratch when staging ownership requires) and expose them via a separate worker-facing `read_files` / `read_projection` field.
- **Byte-exact reconstruction invariant:** Concatenating chunks in manifest order MUST reproduce the canonical file byte-for-byte (splitting cleanly on card/source/section/paragraph/math boundaries, never mid-UTF-8 or mid-equation; count dispatched read bytes once; rebuild atomically on canonical refresh). Workers read all chunks **in parallel in a single turn**, turning 2–3 sequential pagination turns into 1 turn with zero semantic loss (`~5–12M` batch cache opportunity).

---

## 6. Complete Phase 4 Design Combination (`P4.1–P4.20`) & Token Gauge

### 6.1 Phased Worklist

**Phase 4A — Correctness, Context Fidelity, Sharding & Accounting (Ship First, Zero Widening Risk):**
- **`P4.1`** Reconciled dual-run transcript telemetry (logical run cutoff, failed-call retention) + immutable dispatch generation manifests (`conversation_id`, `worker_name`, `spec_hash`, `stage`, `round`, `parent_recovery`).
- **`P4.2`** Recursive native workload accounting (native packets, `then` continuations, actual semantic targets, `pd` `message` bytes, image counts, conditional reads) + explicit oversized-singleton diagnostics.
- **`P4.3`** Canonical `zt-digest call -` JSON schemas (`get_card`, `get_model`, `get_cards` bulk live reread, scoped edit templates) injected into all relevant role briefs (`W`) + `--help`/`-h` and pre-mutation array validation in `R/calls.rs`.
- **`P4.4`** Deterministic recovery spec emission in `zt_econ_swarm.py` for `mre-fix`, `mcf`, `mcv`, `mcr2` inheriting `python3.exe`, `zt-digest call -`, and `ALLOW` contracts (zero hand-written ad-hoc briefs).
- **`P4.5`** Systematic empirical table-note extraction (`R/model/tables.rs`) and uncertainty typing (`se`, `t`, `z`, `ci`, `unknown`): bounded multi-line note region, unlabeled parentheticals, bilingual/TeX notes, exact source-line coordinates, **reject negative SEs**, explicit unresolved significance legends, table heading+note attached to review packets.
- **`P4.6`** Targeted read-only same-book `sections/` fallback for `mre` via compiler-generated locator index, while keeping `open > 0` mandatory for unsupported numbers, structural defects, missing cards, and out-of-scope repairs.
- **`P4.7`** Pre-R1 mechanical formal proof diagnostics (missing hypotheses, unbound claims, assumption coverage, `from`/`to` endpoints, supplied/proved consistency) + add `目的：` to split-derivation skeletons (`R/model/compiler.rs:6801–6802`).
- **`P4.8`** Final-predicate reuse in `R/skeleton.rs` (`Z/core.rs:1884–1886` R4) and `E` post-import validator (`Z/core.rs:354–359` R19 body-only example + pre-apply check).
- **`P4.9`** Term Cards evidence redesign (`R/term_cards.rs`): exclude headings from `定义句`/`书中原文`, balanced math-boundary clipping, attach `file:line` to generic snippets, generate defining evidence for symbol-table math terms (`114/144` gap) and likely concept→math promotions (`209` rows) without frequency-only forcing, deduplicate shared bundle evidence.
- **`P4.10`** Cited Cards bilingual EN/ZH alignment (`R/cited_cards.rs`) preserving both line numbers, qualifiers, and English verification access + improved `no_cand` discovery (`5.42%`) distinguishing genuinely uncited references.
- **`P4.11`** Byte-aware `bridge-compact-v2` (`R/bridge.rs`): preserve decisive card-type facts, packet-local metadata dictionary, immutable frozen-plan address lookup (no mandatory full-body lookup for every accepted bridge).
- **`P4.11b`** Universal immutable sidecar read projections (`≤43,008` UTF-8 bytes / `≤720` lines, `zt-read-projection-v1`) preserving all 7 canonical downstream contracts.
- **`P4.12`** Snapshot-efficient `mb` dependency discovery (once-generated revision-bound same-book index instead of full-archive snapshot sorts per call), enforce `max_concurrent: 12`, log SQLite extended error/temp-space diagnostics, and update stale `docs/agents/zt-econ-digest-swarm-job-map.md` header.

**Phase 4B — Coordinator Optimization (Gate-0 Controlled):**
- **`P4.13`** Compact deterministic completion receipts + grouped retirement (`W:18` parallel-safe read/draft rule; retain native mention-based board protocol, no shell polling).
- **`P4.14`** Durable stage checkpoints + compact active-wave scheduling projections (replacing `814 KiB` manifest loads).
- **`P4.15`** Ephemeral Stage Sub-Coordinators (16-segment hierarchy, `read_board(seqs=[...])`, generated `report_to` + anti-`@coordinator` linter, explicit Root/Dispatcher authority table, Neon High in Benchmark 1, ordered single-coordinator fallback).
- **`P4.16`** Coordinator lifecycle telemetry segmented by stage and context regime.

**Phase 4C — Conditional Bounded Horizontal Widening (Individually Reversible, Benchmarked After 4A):**
- **`P4.17`** Low-turn extraction & draft-only tail pools (`te`, `cl`, `pd`, `fr`, `cbf`, `fig`, `tm`).
- **`P4.18`** Paired Bridge packets (`2×24 / L` initially, same-book preferred, cross-book residuals → `43–46` W).
- **`P4.19`** Independent formal review singleton pairing (`mr-formal` `19–22`, `mr2-formal` `18–20` with bulk `get_cards`, `mcr-formal` `12–13` same-round only; `mcr-empirical` solo).
- **`P4.20`** Selective residual pairing (`tc-math` `28–31`, `mre` `60–62` retaining `2×24 / M`, optional `cc` tiny tail `28–30`), promoted only on verified positive combined break-even and blinded scholarly equivalence.

### 6.2 Locked Phase 4 Token-Per-Paper Gauge (`M tokens / paper`, Overlap-Discounted)

Isolated 20-paper worker batch cache opportunities before overlap discounting: CLI/recovery hygiene `6–12M`, table-note & empirical evidence `10–22M`, term evidence & promotions `12–28M`, citation alignment `3–8M`, Bridge projection `5–14M`, pre-sharding `5–12M`, formal diagnostics & close `5–16M`, bounded LE `10–28M`. Discounting overlap and reserving margin for verification yields `31.0–34.0M` worker cache/paper (down from `35.65M`/paper):

| Scenario | Component | Uncached In | Cache Read | Output | Gross / Paper |
|---|---|---:|---:|---:|---:|
| **Phase 3 Measured (`7692c73c`)** | Coordinator + Workers | 4.54M | 54.29M | 1.15M | **59.97M** |
| **Phase 4 WITH D3 (`P4.15` passes)** | Root + Stage Dispatchers | 0.30–0.45M | 8.0–11.0M | 0.03–0.06M | 8.33–11.51M |
| | All Cognitive Workers (incl. `mm`) | 3.75–4.15M | 31.0–34.0M | 1.08–1.17M | 35.83–39.32M |
| | **Total (With D3)** | **4.05–4.60M** | **39.0–45.0M** | **1.11–1.23M** | **44–51M** *(central ~47M, −21.6% vs P3)* |
| **Phase 4 WITHOUT D3 (Fallback)** | Single Coordinator | 0.21–0.29M | 15.0–17.5M | 0.02–0.04M | 15.23–17.83M |
| | All Cognitive Workers (incl. `mm`) | 3.75–4.15M | 31.0–34.0M | 1.08–1.17M | 35.83–39.32M |
| | **Total (Fallback)** | **3.96–4.44M** | **46.0–51.5M** | **1.10–1.21M** | **51–57M** *(central ~54M, −10.0% vs P3)* |

### 6.3 Explicit Non-Goals

- No weakening of independent adversarial formal review, `R3+` escalation, or `open > 0` enforcement.
- No reduction in scholarly output depth (note projected output stays `~1.10–1.23M`/paper).
- No frequency-only mathematical term classification (`R0316` preserved), no mandatory secondary full-body lookup for every accepted Bridge, no `3×36` empirical R1 widening, no broad `tc-concept`/`cc`/`mw`/`dg`/`cb`/`ma`/`mc`/`ms`/`mm` widening.
- No shell-polling loops replacing native swarm waiting, no undocumented/unsupported runtime compaction hacks, and no silent auto-translation of guessed mutating CLI calls.

---

## 7. Multi-Turn Antigravity ↔ Astra Mutual-Critique & Refutation Record

Both models independently parsed transcripts, code, and staging artifacts across two full rounds (`01a2c027-a1b6-7671-a0ba-0bb6b8c06973`) and verified every accepted claim directly against source files.

### 7.1 Major Corrections & Blind Spots Caught by Astra (Independently Verified & Accepted by Antigravity)

| # | Our Initial Claim / Blind Spot | Astra's Evidence-Backed Critique | Converged Resolution |
|---|---|---|---|
| C1 | Hard-coded `27db3d1b` baseline stage table (`stage_diff_p3.py`, incl. `1.044M` coord output typo) | Re-parsed all 948 relocated `27db3d1b` worker transcripts in `E:\antigravity-subagent-records\` + verified call-1,668 cutoff (`605,951` out, `tc 239.94M`, `dg 88.37M`, `mr2 15.60M`) | **Accepted:** Retired manual table; `tc −53.3%` and `dg −62.0%` are the true top worker Phase 3 wins, while `mr2` fell only `−5.7%`. |
| C2 | Horizontal target of `598` workers (`−222` W) and flat `0.355M`/W coordinator savings | Missed nested `then` lists (`cc`: `94` files / `1,033` entries; `tc-concept`: `168` files / `1,138` rows, `209` promoted math), `pd` `message` (`1,636 KiB`), `fig` `121` images, `tm` `1,528` rows, `msf` `25` pkts, `br` `75/85` 12-source pkts, and average-vs-marginal coordinator cost | **Accepted:** Withdrew `598` W; locked `695–730` task workers (+ `14–16` dispatchers separately) + `P4.2` recursive accounting + stage-varying marginal coordinator tracking. |
| C3 | Narrow `hausmann` table-parser diagnosis | Found `rodriguez2000trade` (`8/8` empty notes, `63/143` open empirical cards, negative "standard errors" `-3.128`/`-1.851`/`-2.182`) and `tables.rs:22–25,289–295,393–420` 4-line scan + `se` default | **Accepted:** Promoted `P4.5` (table-note extraction + uncertainty typing + negative-SE rejection) to top-tier correctness priority. |
| C4 | Bridge `600–700 B` clipping assumed to kill `125` `ByteOffset` reads and reach `32` W | Showed `5,142` deduplicated blocks (`median 1,339 B`), `600–700 B` still leaves `72–75/85 > 46 KiB`, and `75/85` 12-source packets make `32` W impossible under `30`-source cap (`2×24/L` already hits `43` W!) | **Accepted:** Locked `43–46` Bridge workers using `2×24 / L` + `bridge-compact-v2` + `P4.11b` sidecar projections. |
| C5 | Missed `tc-math` `P3.2` gap (`30/144`), formal R1 `74.64%` non-OK, `mb` concurrency breach (`15` vs `12`), and `tc-math` thinning check | Verified `114/144` math rows bypassed `write_math_evidence`, `209/280` formal R1 non-OK, `15` concurrent `mb` workers during `8` SQLite Error 13 records, and `tc-math` `k=1` vs `k=4` draft-depth gap | **Accepted:** Added `P4.7`, `P4.9`, `P4.12`, and mandatory matched semantic quality gate on `tc-math` residual pairing. |
| C6 | Five hidden bugs in D3 Stage Sub-Coordinators & seven downstream contracts in `.pN.md` sharding | Identified `read_board(since=...)` leakage (`org-1`), `826/827` literal `@coordinator` posts, `W:9`/`K:66,239,361` authority split, `814 KiB` manifest bloat, parked-root deadlock; and `card.rs:908–935` `.pN.md`, `ALLOW`/`files[-1]`, frozen term/link/bridge contracts | **Accepted:** Locked all 5 D3 mitigations (`read_board(seqs=[...])`, `report_to` linter, authority table, compact projections, Gate 0) and immutable sidecar `zt-read-projection-v1` (`chunk-0001.md`). |

### 7.2 Substantive Refutations & Architectural Upgrades by Antigravity (Verified & Accepted by Astra)

| # | Astra Round 1 Claim / Gap | Antigravity's Refutation / Upgrade | Converged Resolution |
|---|---|---|---|
| R1 | Stylized linear formula `ΔC_worker ≈ (T-1)(L-F) - L` predicted large worker-cache penalties (`+427k` `br`, `+596k` `mre`, `+1,161k` `tc-math`) | Target-normalized `7692c73c` data proved Helium's parallel tool calls hold `calls/W` nearly flat from `k=1 → k=2`, cutting worker cache/unit by `35%–73%` (`mre −47.8%`, `br −35.1%`, `mr-formal −52.6%`, `tc-math −73%`) | **Accepted by Astra** (with selection-bias & `tc-math` thinning caveats): Replaced formula with piecewise parallel-amortization model; approved singleton folding on `br`, `mr-formal`, `mr2-formal`, `tc-math` residuals, and `mre`/`cc` tiny tails. |
| R2 | D3 coordinator reset blocked on unproven manual `/compact` runtime API (leaving central target stuck at `53–57M`) | Designed **Ephemeral Stage Sub-Coordinators** using Antigravity's documented native `swarm(action="add"/"kill")` worker-helper hierarchy + `wait_since` zero-replay initialization | **Endorsed by Astra** as the preferred D3 candidate (expanded to 16 segments splitting review from revise, saving `21.8M` more cache, gated by Tier 0). |
| R3 | Bridge-local block partitioning left `189` non-Bridge `ByteOffset` reads unresolved | Generalized into universal `≤43 KiB` pre-sharded read projections turning 2–3 sequential pagination turns into 1 parallel read turn across all stages (`314` offset reads) | **Endorsed by Astra** via immutable sidecar `zt-read-projection-v1` preserving canonical files and hashes. |
| R4 | 5-arm full-digest experimental matrix (`~750M` verification tokens) | Proposed lean 4-tier protocol (Tier 0 `<0.5M`, Tier 1 `0`, Tier 2 `15–25M` frozen replays, Tier 3 `140–160M` 3-paper pilot reusing `7692c73c` as historical reference) | **Accepted by Astra** with frozen-control input-versioning amendment. |

---

## 8. Lean Tier 0–3 Verification & Scholarly-Quality Acceptance Protocol

| Tier | Token Budget | Mandatory Scope & Exit Gate |
|---|---:|---|
| **Tier 0 — Native D3 Hierarchy Gate** | **`<0.5M`** | Synthetic `1` stage dispatcher + `2` helpers (no archive mutation): verify (1) helper creation/ownership, (2) Root `mentions_only=true` sleep, (3) unrelated helper→dispatcher posts, (4) `read_board(seqs=[...])` selective consumption, (5) unread-message/stop-hook compliance, (6) dispatcher helper retirement, (7) Root recovery of abandoned helper, (8) crash/termination wake visibility, (9) checkpoint resume without duplication, (10) `swarm_pane` / concurrency behavior. **Fail disables D3 (`P4.15`) without blocking `4A`/`4C`.** |
| **Tier 1 — Deterministic Regression & Replay Suite** | **`0`** | 13 regression groups (`Telemetry`, `Accounting`, `Packing`, `CLI`, `Tables`, `Empirical`, `Formal`, `Term`, `Citation`, `Bridge`, `Sharding`, `Resume`, `Final gates`) + exact replay of all retained `7692c73c` manifests verifying target-level and output-level identity. |
| **Tier 2 — Frozen Stage-Specific Replays** | **`15–25M`** | Matched copied-box replays on version-pinned pre-repair inputs: `hausmann` Tables 8–10 + `rodriguez` negative-SE sample (`P4.5`/`P4.6`), large `br` packets (`P4.11`/`P4.11b`/`P4.18`), `persson` + `imbens` + expensive singleton math terms (`P4.9`/`P4.20`), known R1 formal proof-defect packets (`P4.7`/`P4.19`), and `fix-*.pN.md` / `link-gN.md` sharding (`P4.11b`). |
| **Tier 3 — 3-Paper Stratified Integrated Pilot** | **`140–160M`** | Full end-to-end copied-box digest of **`rodriguez2000trade`** (`233` emp R1 cards, `14` formal parts, `4` init + `26` promoted math), **`borusyak2024revisiting`** (`70` emp R1, `16` formal, `18+18` math, large Bridge), and **`imbens2008regression`** (`0` emp, `10` formal, `18+20` math, heading snippets). Blinded scholarly review against frozen `7692c73c` control outputs; measure coordinator steady-state separately from 3-paper amortization. |

**Non-negotiable acceptance rule:** Lower token usage with thinner mathematical derivations, dropped hypotheses/conditions, mislabeled uncertainty statistics, weakened formal proof scrutiny, lost citation nuance, out-of-scope edits, or unresolved recovery obligations **fails acceptance**.
