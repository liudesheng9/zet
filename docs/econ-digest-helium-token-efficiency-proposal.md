# Proposal & Design: Token-Per-Paper Efficiency for `/zt-econ-digest-swarm` on Gemini Helium (High)

Owner: Xingtong Chen

| Field | Value |
|---|---|
| **Status** | **Converged Design Proposal (Implementation Deferred)** — Jointly audited and converged across 2 full rounds with **Astra** (`gpt-6.3-astra`, `high` effort, standard tier, read-only; `ASTRA_SESSION=01a2b6b5-e1de-7923-bcf0-8b478ff032a4`). No production code, skill files, job maps, or `D:\zt` cards modified. |
| **Date** | 2026-12-27 |
| **Scope** | `/zt-econ-digest-swarm` ([`_shared/zt_digest_swarm_core.py`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py), [`zt_econ_swarm_commands.py`](file:///C:/Users/chenx/.gemini/config/skills/zt-econ-digest-swarm/scripts/zt_econ_swarm_commands.py), [`worker-briefs.md`](file:///C:/Users/chenx/.gemini/config/skills/zt-econ-digest-swarm/references/worker-briefs.md)) and `E:\zet` (`86058ebf`: `tools/zt-digest/src/`, `tools/zt-check/src/`, `scripts/book-digest/*.md`) |
| **Target Gauge** | **Total token expenditure per completed paper** (separating `gemini-4-neon-high` coordinator and `gemini-helium-high` worker spend) while **preserving or strengthening Model quality (`Step 3c`)** |
| **Empirical Baseline** | (1) 20-paper Econ Classics Helium swarm `7781c14e` (`891` workers: `871` `gemini-helium-high` + `20` `gemini-4-neon-medium`; `1,781` `gemini-4-neon-high` coordinator calls; `5,694` cards, `97` models, `1,634` model parts, `1,143` term cards, `680` bridges; all 20 `D:\zt-digest\` staging dirs intact); (2) same-day 74-paper History Helium swarm `94b224e0` (`1,135` retained live `gemini-helium-high` worker transcripts, `16,366` `PLANNER_RESPONSE` records) |
| **Chinese Edition** | [`docs/econ-digest-helium-token-efficiency-proposal.zh.md`](econ-digest-helium-token-efficiency-proposal.zh.md) (shared IDs `B1`–`B6`, `N1`–`N3`, `A1`–`A12`, `R1`–`R5`, `P1.1`–`P1.9`, `P2.1`–`P2.13`, and sections `§0`–`§10`) |
| **Related Docs** | [`docs/digest-swarm-2d-optimization-proposal.md`](digest-swarm-2d-optimization-proposal.md), [`docs/digest-cost-experience.md`](digest-cost-experience.md), [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md), [`docs/agents/workflow-principles.md`](agents/workflow-principles.md) |

---

## 0. Executive Summary

> [!IMPORTANT]
> **Core Strategic Diagnosis:** High token spend per paper on Gemini Helium is **NOT** primarily solved by blindly raising horizontal bundle sizes (`K`). Across our live 20-paper Econ Classics run (`7781c14e`) and 1,135 live Helium worker transcripts (`94b224e0`), token waste is overwhelmingly driven by **four compounding root causes**:
> 1. **Context-to-task mismatch in Step 3c (Models):** The compiler simultaneously **repeats** `2.73 MB` of source lines across `97` fill jobs (`5.69 MB` total) and `1.32 MB` across `80` empirical reviews (`2.80 MB`), expands follow-up `ms`/`mc1` packets to `3.33 MB` / `6.60 MB` via `fallback`, and **withholds** exact acceptance targets (`inventory.json` pinned equations, standalone `来源：` rules, early `first:` / `formal` / `empirical` checks) — manufacturing a **`100%` initial `close` failure rate (`51/50` formal+empirical models, `674` repair headings)** and contributing to an **`85.66%` Round-1 formal review failure rate (`245/286` cards)**.
> 2. **Mandatory full general-skill reads (`54.4 KB` / `~15k` uncached tokens per worker):** Reading `zettelkasten/SKILL.md` (`38,483 B`) and `asd-ste100-zh/SKILL.md` (`15,920 B`) (`1,667` reads in `94b224e0`) re-multiplies across every subsequent tool call in each worker session.
> 3. **Tool-call loops from broken/missing packet evidence:** `bridge.rs:872` emits a PowerShell 7-only `ConvertFrom-Json -AsHashtable -DateKind String` command that fails on Windows PowerShell 5.1 (triggering `198` failed `python` fallbacks, `338` `output.txt` spill reads, and `760` `ByteOffset` reads in `94b224e0`); `link` triggers `362` manual `get_card` shell commands; `cited-cards` prompts workers to scan entire raw papers; `organize/survey.md` lacks concise thesis evidence.
> 4. **Coordinator choreography overhead on `gemini-4-neon-high`:** The Econ coordinator spent **`531.23M` cache reads (`26.56M`/paper!)** across `1,781` calls (orbiting up to **`511,865` context tokens**), of which **`44.54%` (`236.61M`, `780` calls)** were pure `read_board`/`swarm_wait` wakeups and another `~39%` were multi-turn handoffs (`308` calls) and 1-by-1 worker kills (`365` single-kill turns).

**Converged Two-Phase Architecture (No New Orchestration Framework, No New CLI Flags, No Fallback Switches):**
- **Phase 1 — Zero-Rust Python, Prompts & Dispatch (`P1.1`–`P1.9`):** Remove mandatory full general-skill reads from Antigravity workers after consolidating compact stage-native rules; fix `dsh-fill-instructions.zh.md:117` (`来源：`), JSON/TeX escaping, first-use discipline, and `tc` targeted `edit_file`; switch stateless bundles to pointer-only one-shot dispatch with grouped retirement; enable `VM2` direct Econ `concept` planning (`47/97` models); split `ma` Architect packets by instruction family (`formal+concept` vs. `empirical`, dropping `18 → 12` workers); set `fig` provisionally to `1×`; allow cross-book small formal rereview tails (`≤12` targets) and compact `concept` fills (`≤4` packets); make unresolved R3 escalation a genuine coordinator recovery decision; run provisional `--settings` diagnostics after `fill`.
- **Phase 2 — Targeted Rust Compiler, Validation & Evidence Upgrades (`P2.1`–`P2.13`):** Close P0 correctness holes (empirical review receipt enforcement + reject unresolved addresses; changed formal review `get_card` on claim-only packets + remove false writer-continuation prompt; fix double `inventory.rs` global scope fallback + narrow terminal punctuation normalization + `tables.rs` date-range parsing + `network_blocking` duplicate suppression + `term_link` standalone bold headings + guarded post-import writes); deduplicate job source spans and eliminate `source_lines()` 12k mid-table truncation; embed pinned equations & run local final checks in `fill`/`derive` *before* R1 review; fix multi-symbol `first:` notation rows; generate compact repair packets with scoped `ALLOW`; attach selective `结果`/`论证` source spans and deduplicated neighbors in `review-*.md`; add fault-kind rereview routing (formal + empirical changed-review support); inline Bridge & Link candidates, expand Cited discovery + `±2`-line windows, and enrich `organize/survey.md`; then re-benchmark `mre 2×12` and heavy bundle bounds on the shrunk packets.

---

## 1. Empirical Baseline & Verified Helium Token Physics

### 1.1 Exact Measured Token Telemetry (`PLANNER_RESPONSE` Sums)

Both we and Astra independently summed every `PLANNER_RESPONSE` record in the retained transcripts. All numbers matched to the exact token:

| Metric | Econ Coordinator (`7781c14e`, 20 papers) | History Workers (`94b224e0`, 74 papers, shared engine) |
|---|---:|---:|
| **Actual Model Logged** | **`gemini-4-neon-high`** (all 1,781 calls) | **`gemini-helium-high`** (all 16,366 calls) |
| Conversations | 1 | 1,135 |
| LLM Calls | 1,781 (`89.1`/paper) | 16,366 (`221.2`/paper) |
| Uncached Input | 7,210,899 (**360,545/paper**) | 124,725,688 (**1,685,482/paper**) |
| Cache Reads | 531,231,559 (**26,561,578/paper**) | 1,299,293,643 (**17,558,022/paper**) |
| Output | 706,048 (**35,302/paper**) | 29,312,242 (**396,111/paper**) |

> [!NOTE]
> **Accounting Honesty (Astra §1.1 & §10):** Because the 891 individual Econ worker `.db`/transcript files from `7781c14e` were removed during subsequent C-drive cleanup (while `board.jsonl`, `members.json`, `scratch/*`, coordinator `transcript.jsonl`, and all 20 `D:\zt-digest\` staging directories remain 100% intact), we do **not** claim an extrapolated percentage total savings across Step `3c` before running matched copied-box benchmarks. Moreover, because the coordinator ran on `gemini-4-neon-high` while workers ran on `gemini-helium-high`, coordinator and worker tokens must always be priced separately.

### 1.2 Econ 20-Paper Worker Distribution (`7781c14e`: `891` Workers = `44.55`/Paper)

- **Model mix:** `871` `gemini-helium-high` + `20` `gemini-4-neon-medium` (`mm` Step 2.5).
- **Step `3c` (Models) share:** **`386` workers (`43.3%` of swarm; `19.3`/paper)** covering `97` models (`47` `concept` [med `3` parts, max `5`], `27` `formal` [med `15`, max `51`], `23` `empirical` [med `31`, max `65`]).
- **Top worker pools & singleton rates in `7781c14e`:**

| Stage / Prefix | Workers | Packets | Avg Pkts/W | Singleton Bundles | Root Structural Cause |
|---|---:|---:|---:|---:|---|
| `tc` (4b-2 Term Cards) | 94 | 201 | 2.16 | 54/93 (58.1%) | `50` `concept` jobs (`1×` native `4×12` `then`) + `151` `math` jobs (`4×` bundled) |
| **`mre` (3c-5 Empirical Review)** | **80** | **80** | **1.00** | **80/80 (100.0%)** | `Core:4673` `max_targets=12` across multi-turn worker vs. 12-card native packets (`B1`) |
| `dg` (2a Digest) | 74 | 74 | 1.00 | — | Strictly `1×` by design |
| `mw` (3c-3 Model Fill) | 66 | 97 | 1.47 | 35/66 (53.0%) | Book-scoped keys (`B5`); `17` singletons `≤30` parts (`7` `concept` singletons) |
| `mb` (3c-1 Model Brief) | 46 | 97 | 2.11 | 23/46 (50.0%) | All `47` tiny `concept` models still ran `mb` (`B3`) + book-scoped keys (`B5`) |
| `cb` + `cbf` + `cn` (4a/5a Card Cycle) | 72 | 90 | 1.25 | — | Native `4`-part `then` jobs + book-scoped `fix` |
| `mrf` + `mrr2..r6` (3c-5/6 Formal Review) | **88** | **110** | 1.25 | 75–100% | `85.66%` R1 failure rate (`245/286` cards) + book-scoped small tails (`B6`, `B5`) |
| `ms..ms5` (3c-6 Formal Repair/Split) | **42** | **59** | 1.40 | 71–100% | Driven by R1–R5 cascade + `3.33 MB` `fallback` expansion |
| `mc1` + `mc` + `mc2` (3c-7 Close Repair) | **27** | **53** | 1.96 | 52–100% | `100%` formal+empirical close failure (`51` jobs, `674` repair headings, `6.60 MB` fallback) (`B2`) |
| `te` (1a-1 Terms Explore) | 38 | 38 | 1.00 | — | Strictly `1×` isolated slice by design |
| `br` (5d Bridge) | 35 | 92 | 2.63 | 15/35 (42.9%) | Book-scoped keys + broken PS7 `bridge.rs:872` tool loop |
| `ma` (3c-2 Model Architect) | 18 | 22 | 1.22 | 16/18 (88.9%) | `14/20` books classified `kind="mixed"` → `solo_if_fn` (`B4`) |
| `fig` (0b Figure Explain) | 17 | 19 | 1.12 | 15/17 (88.2%) | Book-scoped keys; image accumulation makes `1×` preferable provisionally |
| `cl`, `cc`, `ef`, `fg`, `lc`, `fr`, `mm`, `tm`, `org`, `sk`, `pi`, `pd`, `hyg`, `me`, `gw` | 200 | 269 | — | 14–100% | Book-scoped small-paper stages (`ef` 72%, `fg` 65%, `lc` 70%, `fr` 65%) |

### 1.3 Shared-Engine Helium Worker Telemetry (`94b224e0`: 1,135 Workers) & Key Physics

Top Helium worker sinks in `94b224e0` (sorted by uncached input, with exact cache-read multipliers):

| Stage | Workers | LLM Calls | Uncached In | Cache Read | Output | MaxCtx | Calls/W | Reads/W | Cmds/W |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `di` (Digest) | 159 | 2,125 | 18.26M | 157.75M | 4.31M | 178.6k | 13.4 | 13.0 | 6.4 |
| **`br` (Bridge)** | 70 | 1,785 | 17.55M | **230.43M** | 2.44M | **439.2k** | **25.5** (`6.4`/pkt) | 17.8 | 11.7 |
| **`tc` (Term Cards)** | 140 | 2,336 | 16.64M | **201.05M** | **5.68M** | 179.2k | 16.7 | 8.6 | 6.4 |
| `cb` (Card Cycle) | 125 | 1,342 | 14.52M | 99.43M | 5.08M | 197.1k | 10.7 | 9.4 | 1.4 |
| **`cc` (Cited Cards)** | 95 | 1,969 | 12.38M | **172.20M** | 2.26M | 208.1k | 20.7 | 12.7 | 11.0 |
| **`lc` (Links)** | 74 | 1,573 | 10.93M | **150.19M** | 1.84M | 234.0k | 21.3 | 12.1 | 14.4 |
| `te` (Terms Explore) | 119 | 635 | 7.00M | 22.55M | 1.91M | 80.4k | 5.3 | 8.3 | 1.2 |
| `fig` (Figure Explain) | 53 | 650 | 4.22M | 33.23M | 0.62M | 125.2k | 12.3 | 17.3 | 2.9 |
| `org` (Organize→Skel) | 19 | 756 | 2.75M | 43.86M | 0.29M | 126.2k | 39.8 | 15.7 | 19.8 |
| `tm` (Terms Merge) | 28 | 557 | 2.31M | 28.28M | 0.57M | 91.7k | 19.9 | 9.3 | 7.5 |

**Three Critical Helium Token-Physics Facts (Jointly Verified):**
1. **Startup context is NOT uniform:** Turn-1 Step-1 context median is `27,235` tokens (`24,253` cross-session cached + `3,265` uncached on `669/1,135` workers, but only `1/53` on `fig` — cached prefix availability varies by stage). Reading `zettelkasten/SKILL.md` (`38.5 KB`) + `asd-ste100-zh/SKILL.md` (`15.9 KB`) then immediately adds `14.6k–19.9k` uncached tokens on Call 2, re-read on every subsequent call.
2. **Exact horizontal (`LE`) break-even formula (Astra §7.1 refinement):**
   $$\Delta = -\sum_{j=2}^{K} F_j + p_c \sum_{j=2}^{K} c_j \sum_{i<j} P_i + \Delta_{\text{output}} + \Delta_{\text{retry}} + \Delta_{\text{coord}}$$
   where $F_j$ is avoided startup (cached + uncached, net of next-turn prompt), $P_i$ is accumulated packet context + output, and $c_j$ is planner calls **per packet** (not per worker). Two immediate corollaries: (a) slimming fixed startup $F_j$ (removing `SKILL.md` bloat) makes aggressive `K`-bundling *less* necessary; (b) when ordering is free, placing smaller $P_i/c_i$ packets earlier minimizes cumulative cache reads.
3. **Equal-image-count `fig` evidence (Astra §9.1):** Raw `fig`/`tm`/`di` `1×` vs. `4×` averages were confounded by payload size (e.g., `fig` singletons averaged `3.32` images vs. `7.55` at `4×`; `di` singletons averaged `15.3k` chars vs. `3.5k`). Controlling strictly for full `8`-image `fig` packets inside `4×` bundles shows cache reads climbing steeply by packet position: **`116k` (pos 1) → `322k` (pos 2) → `468k` (pos 3) → `554k` (pos 4)** (`equiv@0.25`: `105.4k → 126.2k → 162.6k → 185.9k`). Setting `fig` to `1×` provisionally is well-justified, especially at `p_c/p_u = 0.25`.

---

## 2. Verified Bugs & Logical Inconsistencies Catalog

Every item below has been code-verified directly against `E:\zet` (`86058ebf`), `_shared/zt_digest_swarm_core.py`, and retained `D:\zt-digest\` artifacts. Ownership is labeled explicitly (`Ours` = found in our audit, `Astra` = found independently by Astra, `Joint` = refined across Rounds 1–2).

### 2.1 Critical Correctness & Loop-Manufacturing Defects (`P0` / `Critical`)

| ID | Source | Location (`file:line`) | Verified Defect / Logical Inconsistency | Impact & Fix |
|---|---|---|---|---|
| **`B2`** | Joint | `compiler.rs:3997-4022, 6485-6529`; `dsh-fill-instructions.zh.md:117` | **Close failure loop (`100%` incidence: `51` jobs across `27` formal + `23` empirical + `1` concept, `674` repair headings, `550` distinct cards):** `mw`/`md` `CHECK:` only runs `zt-check --addresses`, omitting `formal_check`, `printed_mismatch`, `evidence_check`, and `settings` enforced later at `close`. Worse: `dsh-fill-instructions.zh.md:117` (FM3) omits the standalone `来源：` line required by `formal.rs:201-221` (`113` faults), and `0/97` fill jobs + `0/23` derive jobs supply pinned equations from `inventory.json` (`194` `printed_mismatch` faults). | Add standalone `来源：` to FM3 instructions (`P1.2`), embed relevant pinned equations per part (`P2.7`), and run local final checks inside `fill`/`derive` *before* R1 review (`P2.7`). Keep `close` as deterministic final gate. |
| **`N1`** | Ours + Astra | `model/inventory.rs:692-701, 623-648, 707-748` | **Trailing OCR punctuation in `printed_mismatch` + double global scope fallback:** `normalize_tex_for_compare` strips `\tag`/`(n)`/whitespace but leaves MinerU's trailing `,`/`.`/`;` — **161 of 194 (`83%`)** `printed_mismatch` diagnostics match inventory equations ending in punctuation before `\tag`! Independently, Astra caught that BOTH `inventory.rs:623-648` (plan `to`) and `:707-748` (written card) silently fall back to the *global* equation pool when the scoped source file yields no entries. | Strip at most one terminal prose punctuation mark (preserving `\right.`, decimals, `\text{...}`, operators, and `^{\prime}` vs. `'`) and unify scoped lookup to reject missing scoped evidence (`P2.3`). |
| **`N3`** | Ours + Astra | `model-architect.md:152`; `formal.rs:826-849`; `dsh-fill-instructions.zh.md:115`; `settings.rs:255-301, 1101-1138`; `compiler.rs:2133-2148` | **`206` `first:` close faults across `24` notation cards (`8.6`/card) + unsolvable multi-symbol rows:** `plan.json` fixes `符号表与读法` `首次出现` before prose is written, while `dsh-fill-instructions.zh.md:115` forbids editing the table. Worse, Astra discovered `settings.rs:255-301` parses multi-symbol rows (e.g., `["$P(q), q^*$", ..., "R4a"]` in `rothschild/plan.json:41`) with one shared link then checks each symbol independently — creating **≥16 structurally unsolvable rows** where no single pointer can satisfy both symbols! | Plan grouped symbols only when they share first-use; allow `mw` to update/split owned notation rows; run provisional `--settings` after `fill` (deferring derive-only/borrowed obligations) and full `--settings` after `derive`; route `first:` faults to both notation and `reads` cards (`P1.9`, `P2.8`). |
| **`A1`** | Astra | `compiler.rs:5389-5396, 2763`; `Core:4694-4696, 4734-4743`; `ledger.rs:16621-16632` | **Weak empirical review completion gate:** `compiler.rs:5393` marks empirical models `reviewed` immediately upon emitting review jobs, `Core` skips empirical outputs during review validation, and `compiler.rs:2763` silently skips unresolved owned empirical addresses. | Enforce per-packet completion receipt (`checked == distinct assigned addresses`, `open == 0`) and fail planning on unresolved owned addresses (`P2.1`). |
| **`A2`** | Astra | `compiler.rs:3952-3992` | **Silent 12,000 UTF-16 mid-table source truncation:** `source_lines()` cuts text mid-HTML-table with `……` while keeping the full advertised line range (`9` fill jobs + `3` empirical review jobs, e.g., `lakonishok/job-e13.md:90-92`), violating `dsh-empirical-review-instructions.zh.md:42`. | Deduplicate spans first, preserve whole lines/equations/HTML tables with headers and notes, and explicitly mark any omitted range (`P2.6`). |
| **`A3`** | Astra | `compiler.rs:5434-5437, 5519-5531, 5620` | **Broken changed formal review instructions:** `review_reread_text` omits `get_card` instructions on claim-only packets (**`17/38` R2, `6/19` R3, `7/11` R4, `2/2` R5, `1/1` R6**!) and `compiler.rs:5620` falsely tells the fresh independent reviewer *"这次复核接着你写这些分卡的对话"*. Also `5534-5546` repeats assigned addresses `49` times as chain neighbors across `23/39` R1 packets. | Emit one exact batch `get_card` command for *all* changed packets (including claim-only), remove false writer-continuation prose, and deduplicate neighbor bodies (`P2.2`, `P2.10`). |
| **`A4`** | Astra | `compiler.rs:6881-6972`; `Core:1871-1876` | **Follow-up packet & `ALLOW` bloat:** `ms` follow-ups (`158 KB` raw) expand to **`3.33 MB`** via `fallback` promotion; `mc1` follow-ups (`326 KB` raw) expand to **`6.60 MB`** with **`1,341` `ALLOW` entries** for only `550` repair addresses! | Emit self-contained compact repair packets containing only affected cards, dependencies, pinned faults, and scoped `ALLOW` (`P2.9`). |
| **`A5`** | Astra | `bridge.rs:849-882` | **PS7-only command crashing Windows PowerShell 5.1:** `bridge.rs:872` instructs workers to run `ConvertFrom-Json -AsHashtable -DateKind String`, which does not exist in Windows PS 5.1 — causing `198` failed `python` fallbacks, `338` `output.txt` spill reads, and `760` `ByteOffset` reads in `94b224e0`! | Render deduplicated frozen candidate bodies directly inline in `br-NNN.md` (or job-local appendix) and drop `jobs.json` read (`P2.12`). |

### 2.2 High-Impact Bundling, Parsing, Gate & Live-Run Defects (`P1` / `Medium-High`)

| ID | Source | Location (`file:line`) | Verified Defect / Logical Inconsistency | Impact & Fix |
|---|---|---|---|---|
| **`B1`** | Ours + Astra | `Core:1843-1856, 1960-1984, 4665-4678` | **Empirical review `100%` singleton packing (`80/80` workers):** `max_targets=12` applies across a multi-turn worker while `compiler.rs:2755-2781` already chunks empirical jobs to `12` cards (`57/80` jobs = `12` cards). Replay shows cap `24` → `44` workers, cap `48` → `25` workers. | Keep `12` cards/packet; after `P2.6` source deduplication, benchmark `2×12` (cap `24`) (`P2.13`). |
| **`B3`** | Ours + Astra | `Core:3738-3751, 3812-3819, 3920-3937` | **Three barriers block `VM2` for Econ `concept` models:** All `47` tiny `concept` models (`48.5%` of all models; med `3` parts; `476.9 KB` of `brief.md`) still ran `17` `mb` workers. | Enable Econ `concept` direct planning across all 3 guards while preserving native `brief` step, `context_hash`, resumed jobs, and `source-review.json` (`P1.4`). |
| **`B4`** | Ours + Astra | `Core:3940-3945, 3978-4009` | **Architect `kind="mixed"` singleton explosion (`16/18` singletons):** `14/20` books mixed model types; `12` had to read both `model-architect.md` (`24.5 KB`) and `model-architect-empirical.md` (`19.9 KB`). | Split `ma` by instruction family (`formal+concept` vs. `empirical`), preserving `model-map` ownership summary & exclusive staging waves (`18 → 12` simulated workers) (`P1.5`). |
| **`B6`** | Joint | `review-*.json` R1–R6; `Core:4457-4462, 4635-4636, 4810-4816` | **Formal R1 `85.66%` non-OK rate (`41 ok / 241 fix / 4 split`) + R3 halt mismatch:** Independent review catches real math errors (must preserve!), but mechanical/attribution/pinned-equation/escape errors flood R1 and cascade to R6; meanwhile `Core:4457` logs R3 escalation as a warning while `SKILL.md:228` documents a halt. | Move mechanical checks & pinned equations upstream (`P1.2`, `P2.7`), reject malformed decoded TeX control chars (`\x08`/`\x0c`/`\t`) before first write, and make unresolved R3 an explicit coordinator recovery decision (`P1.8`). |
| **`N2`** | Ours + Astra | `model/tables.rs:42-44, 100-105, 149-169` | **Hyphen/en-dash date ranges parsed as negative numbers + loose comma mantissa:** `1975-1990` parses as `["1975", "-1990"]` (`5/75` empirical number close faults in Abadie & Blanchard); `\d[\d,]*` also merges `1,2,3` → `123`. | Recognize four-digit prose year ranges in `tables::numbers()` without breaking signed coefficients, scientific notation (`1.2e-3`), or math subtraction (`1-0.34`), and tighten thousands-separator grouping (`P2.3`). |
| **`A6`** | Astra | `compiler.rs:2239-2265`; `network.rs:785-789` | **Duplicate `network_blocking` head repairs:** Layer 1 formal faults filtered out at `:2250` still cause `report.ok == false`, emitting generic `network_blocking` on `21` models (`17/21` already had missing `来源：`). | Suppress generic `network_blocking` when all underlying failures were already routed (`P2.4`). |
| **`A7`** | Astra | `term_link/spans.rs:628-644`; `check/empirical.rs:437-448` | **`term-link` corrupts standalone bold headings:** Turned `**识别假设**` into `**[[识别假设@...]]**` in `blanchard1989dynamic/2|b|a|2`, breaking `EM4`. | Protect structural standalone bold template headings in `term_link/spans.rs` (`P2.4`). |
| **`A8`** | Astra | `Econ:586-635`; `post_digest/draft_diff.rs:289-291`; `calls.rs:430, 787-798` | **Non-atomic post-import writes & inherited `本模型`/`该模型` refusals:** Sequential `edit_card` calls can leave partial writes on error (note `calls.rs` guarantees chunk-level, not global, atomicity); `draft_diff` rejects pre-existing `本模型`/`该模型` prose. | Use guarded-write infrastructure with original-body binding and duplicate-target rejection; distinguish inherited vs. newly introduced `本模型`/`该模型` wording (`P2.5`). |
| **`A9`** | Astra | `compiler.rs:5374-5397, 6327, 6485-6618` | **Post-close rereview gap & empirical `--changed` exclusion:** Close repairs touching math/evidence have no automatic rereview path, AND `compiler.rs:5390` excludes empirical models from `--changed` while `rereview` stores `<model>#<part-id>` (not bare addresses). | Route substantive post-close faults by fault-kind using stable part IDs, and extend empirical `--changed` review support (`P2.11`). |
| **`A10`–`A12`** | Joint (Working Tree Audit) | `check/text.rs:662-701`; `cited_cards.rs:598-622, 687-744, 791-831`; `cited.rs:380-410`; `ledger.rs:1988-2020, 8352-8390` | **Working-tree fixes needing narrow follow-up tests:** (1) `split_avoid_cell` fixed `1/n` & `B/M` but still splits `GDP/GNP` and `10/20`; (2) `cited_cards.rs` numbered-bracket parser lives only in precheck (not `cited.rs:380-410` discovery!) and misses ranges `[1–3]`, while `B.` title exemption is overly broad; (3) `ledger.rs` backfill supersedes all older failed units rather than `plan_stale` only — verify failure audit trail survives. | Add targeted regression tests, port numbered-bracket + year-free surname discovery into `cited.rs`, and narrow `B.` exemption to generated location text (`P2.12`). |

---

## 3. Context-to-Task Matching Redesign

### 3.1 Retire Mandatory Full General-Skill Reads (`54.4 KB` Saved Per Worker Startup)

In `94b224e0`, workers performed **`1,667` full reads** of `zettelkasten/SKILL.md` (`38,483 B`, `598` reads — of which lines `143–217` cover manual filing, Topics, hubs, collector's fallacy, and maintenance irrelevant to automated Literature workers) and `asd-ste100-zh/SKILL.md` (`15,920 B`, `1,069` reads — of which only lines `41–94` contain card-writing rules), totaling **`~40 MB` of raw reads before `10×–25×` cached re-reads**.

- **Action (`P1.1`):** Remove mandatory full reads of both general skills from every routine Antigravity worker brief *after* verifying that every applicable rule (atomicity, claim titles, typed link reasons, `≤40`-char sentences, no semicolons, active voice, exact modality, no metaphor/filler) is concisely stated in the stage's `dsh-*-instructions.zh.md`.
- **DeepSeek Compatibility Guard (Astra §10):** Rust-managed job manifests still emit explicit `skills` metadata (`term_cards.rs:138-141, 1785, 5545-5554`, `cited_cards.rs:464`). Phase 1 adjusts only the Antigravity dispatch projection and `worker-briefs.md`, leaving the managed DeepSeek contract untouched.

### 3.2 Deduplicate Step 3c Evidence by Source Coordinates & Fix Mid-Table Truncation

Astra independently measured exact line-coordinate duplication across the dispatched Econ manifests:

| Dispatched Pool | Total Bytes | Repeated Source-Line Bytes (Upper Bound) | Files > `46,080 B` (`read_file` Limit) | Est. `read_file` Calls After Dedup |
|---|---:|---:|---:|---:|
| `97` `fill` jobs (`job-f*.md`) | `5.69 MB` | **`2.73 MB` (`48.0%`)** | `35` (max `321.4 KB`) | `183 → ~127` |
| `80` empirical reviews (`job-e*.md`) | `2.80 MB` | **`1.32 MB` (`47.1%`)** | `20` (max `89.7 KB`) | `100 → ~84` |

- **Action (`P2.6`):** Emit one deduplicated `## 共享原文附录` (`S01`, `S02`, ...) per job Markdown file keyed by canonical `(file, line_range)` with overlapping-span merging, referencing `[S04]` inside each part block. Simultaneously remove `source_lines()`'s silent 12,000 UTF-16 mid-table cut (`compiler.rs:3952-3992`) so equations and HTML tables always include complete headers, rows, and table notes (never truncating mid-table to chase a file-size cap).

### 3.3 Step 3c (Models) Context Contract — Exact Matching by Role

| Step 3c Role | Retain / Add (Exact Evidence Needed) | Remove (Bloat / Redundancy) |
|---|---|---|
| **`mb` Brief** (`formal`/`empirical`; `concept` eliminated via `VM2`) | `context.md`, exact source lines, claim force, omissions, equation/table IDs | Full prose re-copying of tables already structured in `tables.json` |
| **`ma` Architect** | `context.md`, evidence summary, `model-map` ownership summary, **only** the applicable family doc (`model-architect.md` *or* `model-architect-empirical.md`), `validate_cmd` | Irrelevant architecture family doc (`20–24.5 KB` saved), duplicated descriptions |
| **`mw` Fill** | Per-part skeleton, **pinned `inventory.json` equation TeX** for assigned parts, **standalone `来源：` rule**, card-instantiated dependencies & constraints, concise role format, early local `CHECK:` + provisional `--settings` | General `SKILL.md` (`54.4 KB`), unrelated model roles, repeated source blocks |
| **`md` Derive** | Premise bodies, exact start/end pinned equations, domain/sign restrictions, source derivation, early local `CHECK:` | Unrelated fill parts, unrelated tables, general `SKILL.md` |
| **`mrf`/`mrr` Formal Review** | `setting.md`, deduplicated current bodies (`5534-5546`), **selective deduplicated source spans for `结果` (`135` R1 targets) + `论证` (`65` targets)**, dependent `判据` text as supporting evidence, exact batch `get_card` on `--changed` (including claim-only!) | False writer-continuation text (`5620`), repeated chain-neighbor bodies (`49` dups), raw prose proofs for pure algebraic `推导` steps, general `SKILL.md` |
| **`mre` Empirical Review** | Complete deduplicated tables (headers + notes) & source passages, one batch `get_card`, receipt contract (`checked`/`fixed`/`open`/`notes`) | Mid-table truncation, repeated excerpts (`1.32 MB`), general `SKILL.md` |
| **`ms` Split / `mc` Close** | Self-contained compact repair packet: exact fault reason, affected current bodies, neighboring endpoints, split cuts, **repair-scoped `ALLOW`** | Expanded `fallback` historical fill/derive packets (`3.33 MB` `ms` / `6.60 MB` `mc1`!), unioned model-wide `ALLOW` (`1,341` entries) |

### 3.4 Eliminating Non-Model Tool-Call Loops (`br`, `lc`, `cc`, `org`, `tc`)

| Stage | Observed Loop in `94b224e0` | Lean Fix |
|---|---|---|
| **`br` Bridge** | `bridge.rs:872` PS7-only `ConvertFrom-Json -AsHashtable` fails on PS 5.1 → `198` `python` errors, `338` `output.txt` reads, `760` `ByteOffset` reads | Inline deduplicated frozen candidate bodies directly in `br-NNN.md` (or job-local appendix); drop `jobs.json` read (`P2.12`). Preserve frozen `plan_id` & snapshot revision. |
| **`lc` Link** | `362` shell `get_card` commands across `74` workers | At `link_start`, batch-read distinct candidate addresses from `link-gap-gNN.json` via existing `Zt` connection and render compact deduplicated candidate appendix in `link-gNN.md` (`P2.12`). Preserve fingerprints, revision, and full-body access for huge sets. |
| **`cc` Cited Cards** | `20.7` calls/w, `11.0` cmds/w — workers read raw `scholar-cache` papers + run 5–8 PS greps | Port numbered-bracket matching + year-free surname occurrences into `cited.rs:380-410`, attach deduplicated `±2`-line windows, and update `cited_cards.rs:35-37, 422` prompts so workers investigate full source only for empty, truncated, or ambiguous rows (`P2.12`, see `R3b`). |
| **`org` Organize** | `19.8` cmds/w — workers `Get-ChildItem`, read full `cards-all.md`, grep `source-faults.md` | Enrich `organize/survey.md` with paper title, section headings, principal findings/argument titles, and unresolved issue excerpts; omit empty Topics (`P2.12`). |
| **`tc` Term Cards** | `33` full `write_file` rewrites of existing `12k`-token JSONs on minor precheck failures | Mandate `edit_file` after first draft in `worker-briefs.md` (`P1.2`), emit exact term/row/field/fragment in precheck, and load `dsh-term-review-instructions.zh.md` only when math is present or promoted. Keep native `12`-term packet cap (`docs/digest-cost-experience.md:119-125`). |

---

## 4. Vertical (`VM`) × Horizontal (`LE`) Task Range Re-Evaluation

### 4.1 Vertical Changes (`VM`)

| ID | Vertical Change | Decision | Rationale & Quality Guard |
|---|---|---|---|
| **Early Close Checks** | Run local `formal` (`来源：`, `FM1–FM6`), `printed_mismatch`, `empirical` number check, and provisional `--settings` inside `fill`/`derive` `CHECK:` **before** R1 review | **Highest Priority (`P1.2`, `P1.9`, `P2.7`)** | Eliminates the `100%` initial `close` failure loop (`51` jobs, `25+` `mc1` workers) and strips mechanical noise out of R1 formal review (`85.66%` non-OK) while keeping `close` as the independent deterministic final gate. |
| **`VM2` Econ `concept`** | Suppress cognitive `mb` Brief worker for Econ `concept` models (`47/97` models; med `3` parts) | **Adopt Phase 1 (`P1.4`)** | Removes `17` `mb` bundles (`476.9 KB` briefs) with zero Rust changes. Retains native `model -Step brief`, `context_hash`, resumed jobs, and `source-review.json`; `ma` reads relevant source spans directly. |
| **`VM4` `org → sk`** | Warm continuation across deterministic `step5a-finish` + `skeleton-start` | **Retain (`P2.12`)** | Keep existing publication/continuation gates; slimmed `survey.md` cuts `org`'s `19.8` cmds/w. |
| **`VM5` Review Cascade** | Card-instantiated writer evidence + pre-review local checks + R3+ substance-only + explicit R3 recovery decision | **Strengthen (`P1.2`, `P1.8`, `P2.7`)** | Preserves 100% independent math review (`mrf`/`mrr`) while attacking the root causes of R1–R6 cascades. |
| **`VM1` Warm `fill → derive`** | Keep `mw` alive across `fill → derive` | **Defer** | Still token-negative on heavy writers (`digest-swarm-2d-optimization-proposal.md` `A3`/`R4`). |
| **`VM3` Events + Findings** | Fuse `3a` + `3b` | **Defer** | Near-zero group-list overlap (`0/35` MWG, `11/92` papers). |

### 4.2 Horizontal Dispatch Policy (`LE`) Under Helium Cache Physics

All changes use `_shared/zt_digest_swarm_core.py`'s existing `pack_job_bundles` hooks (`max_bundle_fn`, `max_targets_fn`, `target_weight_fn`, `max_bytes_fn`, `exclusive_wave_key_fn`) — **zero new CLI flags**.

| Pool | Revised Policy | Phase | Reason / Guard |
|---|---|---|---|
| **`fig` (0b)** | **Provisional `1×`** (down from `4×`) | Phase 1 (`P1.6`) | Equal-image-count `8`-image packets climbed `116k → 554k` cache reads across positions 1–4. Re-test once `c=0.1` vs `0.25` matched benchmark runs. |
| **`te` (1a-1), `dg` (2a)** | Keep **`1×`** | Unchanged | Preserves term discovery & source depth (History `di` `4×` win was payload-confounded). |
| **`tm` (1b)** | Keep **`≤4×` cross-book** (`≤300` rows, `>150` solo) | Unchanged | Fresh worker only; small payload + shared merge instructions. |
| **`mb` (3c-1)** | Eliminate `concept` (`VM2`); `1–2×` heavy / `≤4×` small `formal`/`empirical` | Phase 1 (`P1.4`) | Preserves full source extraction for heavy models. |
| **`ma` (3c-2)** | **Group by instruction family** (`formal+concept` vs. `empirical`), cap `12` bundled / `16` solo, `≤4` packets, exclusive staging waves | Phase 1 (`P1.5`) | Eliminates `12` dual-doc `mixed` reads (`18 → 12` workers, `3 → 4` waves); preserve `model-map` ownership summary. |
| **`mw` (3c-3)** | **`≤4×` cross-book compact `concept`**; `1×` heavy / `2×` small `formal`; **`1×` `empirical`** (med `113 KB`!) | Phase 1 (`P1.7`) + Phase 2 recheck | Protects math/empirical quality and avoids `200k+` cache accumulation on heavy empirical fills. |
| **`md` (3c-4)** | `1×` heavy, `2×` small | Unchanged | Derivation + premise accumulation. |
| **`mrf` R1 (3c-5)** | Keep **`≤12` target aggregate** | Unchanged | Protects independent line-by-line recomputation. |
| **`mrr2+` (3c-6)** | **Cross-book small tails** (`≤12` total targets, same round & kind, fresh reviewer) | Phase 1 (`P1.7`) | Eliminates whole-worker spawns for 1-card tail reviews across 9 books. |
| **`mre` (3c-5 Emp)** | Keep `12` cards/pkt; **test `2×12` (cap `24`) *after* `P2.6` deduplication** | Phase 2 (`P2.13`) | `80 → 44` workers if cache reads stay below startup savings; verify empirically first. |
| **`ms`, `mc` (3c-6/7)** | **`2–4×` compact follow-ups** *after* `P2.9` strips `fallback` bloat | Phase 2 (`P2.9`) | Safe once packets drop from `3.3–6.6 MB` to compact repair slices. |
| **`ef`, `fg`, `fr`** | `2–4×` small text-only packets across books (keep image-heavy `fr` solo) | Phase 2 | Removes `65–72%` small-paper singletons without heavy cache accumulation. |
| **`tc`, `cc`, `lc`, `br`, `pi`, `pd`** | Keep `tc` `12`-term cap & `pi`/`pd`; keep `cc`/`lc` unexpanded until `P2.12`; `br` `1×` heavy / `2×` compact after `P2.12` | Phase 2 (`P2.13`) | Fix tool loops & payload bloat *before* tuning `K`. |

---

## 5. Coordinator Choreography Compression (`gemini-4-neon-high`)

In `7781c14e`, the `gemini-4-neon-high` coordinator burned **`531.23M` cache reads (`26.56M`/paper)** across `1,781` calls, peaking at **`511,865` tokens** (`285` calls `>450k`):

| Coordinator Activity (`7781c14e`) | Calls | Cache Reads | Share of Coordinator Cache |
|---|---:|---:|---:|
| Pure `read_board` / `swarm_wait` wakeups | 780 | 236.61M | **44.54%** |
| `swarm` (`kill`/`add`) + `swarm_wait` (no `post_message`) | 371 | 112.94M | **21.26%** |
| Responses containing `post_message` (multi-turn handoffs) | 308 | 95.46M | **17.97%** |
| Coordinator deterministic CLI (`run_command`) & other tools | 322 | 86.22M | 16.23% |
| *Note:* Single-worker `kill` turns: `365`; kill+wait-only turns: `224` | — | — | — |

**Converged Coordinator Protocol (`P1.3` — Zero New Framework):**
1. **Pointer-only dispatch:** Generate per-bundle spec files deterministically in `scratch/`; post a short role brief + path pointer rather than pasting `1.5 KB × 891` briefs into coordinator history.
2. **One-shot stateless bundle execution:** For stateless bundles (`fig`, `tm`, `ef`, `fg`, `mb`, `ma`, `mrf`, `mrr2+`, `tc`, `cc`, `lc`, `br`, `pi`, `pd`), give the worker its complete preassigned packet list at launch to process sequentially (preserving per-packet `ALLOW`, isolated outputs, and `SELF-CHECK`) and emit **one final compact completion message** (posting immediately only on genuine blockers/faults/splits). Keep explicit coordinator boundaries for `org → sk` (needs `step5a-finish` + `skeleton-start`) and exercise care on direct archive writers (`mw`, `md`, `ms`, `mc`, `mre`).
3. **Grouped retirement & batch consumption:** Consume all arrived completions together and issue parallel `swarm(action="kill")` calls in one response instead of `365` single-worker kill turns.
4. **Stage-boundary context hygiene:** Keep resume-critical state in existing scratch/staging artifacts so stage-boundary compaction (e.g., after Step 2 and Step 3c, when supported by the runtime) prevents the `gemini-4-neon-high` coordinator from orbiting `450k–512k` context for hundreds of calls.
5. **Distinguish artifact vs. side-effect crash recovery (Astra §8.4):** Because `Core:1570-1579` treats any non-empty JSON as complete and `Core:1543-1566` guesses paths for live-edit Model jobs, recover interrupted one-shot bundles using native validators/ledger evidence (for JSON-producing stages) and live owned bodies + unresolved obligations (for direct archive writers).

---

## 6. Full Debate & Mutual-Critique Record with Astra

Both sides verified every code claim directly against `E:\zet`, refuted over-design/over-defending proposals, and caught each other's blind spots.

### 6.1 Refutations of Astra's Over-Design / Over-Defending Proposals (`R1`–`R5`)

| ID | Astra Round 1 Proposal | Our Refutation (Why Over-Design / Over-Defending / Token-Negative) | Converged Resolution (Round 2) |
|---|---|---|---|
| **`R1`** | Semantic post-close rereview router (*"route changes to mathematical expressions, assumptions, dependencies, statement force or empirical claims back to review; keep pure formatting/attribution outside"*) | Building a prose-vs-statement-force diff classifier inside `step_close` is brittle over-engineering and violates *"One structure, no fallback"*; moreover, moving `printed_mismatch`/`来源：`/`FM`/`EM` upstream removes those failures *before* R1 review. | **Accepted by Astra** with binding engineering amendment: route strictly by **fault kind** (zero diff classifier), using stable `<model>#<part-id>` keys (not bare addresses) and extending empirical `--changed` support (`compiler.rs:5390`) so empirical rereviews are actually consumable (`P2.11`). |
| **`R2`** | Unconditional original source + conditions + proof disposition injection into every reviewed formal card | Injecting raw proof text into every `推导` card would bloat `review-*.md` past the `46 KB` truncation wall and *increase* Step 3c tokens; R1 already caught `85.66%` without raw proofs. | **Accepted by Astra** with binding amendment: attach deduplicated short source spans selectively for **`结果` (`135` R1 targets) AND `论证` (`65` targets)** (both are directly reviewed at `compiler.rs:5448-5474`), supply `判据` as supporting context (not `28` new verdicts), and keep pure algebraic `推导` steps lean (`P2.10`). |
| **`R3a`** | Generate executable PowerShell batch `get_card` command for `link` workers | Still wastes an extra LLM turn + shell invocation + JSON parsing when `link_start` already holds an open `Zt` connection. | **Accepted by Astra** (`prepare.rs:1412-1628`, `ledger.rs:14320-14447`): batch-read distinct candidates from `link-gap-gNN.json` at `link_start` and render a deduplicated compact candidate appendix directly in `link-gNN.md`, bounding very large sets (`P2.12`). |
| **`R4`** | One-shot bundle dispatch alone to cut coordinator cache reads | Kills the `308` handoff turns (`95.5M`), but leaves `780` pure `read_board`/`swarm_wait` wakeups (`236.6M`), `365` 1-by-1 kills, and `512k` Neon High context unaddressed. | **Accepted by Astra** with recovery amendment: combine pointer-only briefs, one-shot stateless bundles, grouped kills, and stage-boundary compaction, while recovering direct archive writers from live bodies/obligations rather than JSON file presence (`P1.3`). |
| **`R5`** | Defer zero-Rust Python wins (`VM2` Econ concept, `ma` family grouping, `fig 1×`) to Release 2 behind 7 Rust compiler rewrites | Those Python/prompt changes are independent of Rust compiler refactors and deliver immediate token-per-paper relief. | **Accepted by Astra:** Re-ordered into **Phase 1 (Zero-Rust Python/Prompts/Dispatch)** and **Phase 2 (Targeted Rust Compiler/Gates)**, keeping unmeasured `K` changes provisional (`§7`). |

### 6.2 Mutual Blind-Spot Catches (Where Each Side Corrected the Other)

- **Blind spots Astra caught in our audit (all verified and incorporated):**
  1. Coordinator ran on `gemini-4-neon-high` (separate pricing from Helium workers).
  2. Raw `fig`/`tm`/`di` `1×` vs. `4×` comparisons were confounded by payload size (corrected via Astra's equal-8-image-count `fig` check).
  3. `br` `25.5 calls/worker` = `6.4 calls/packet` across 4 packets (History Bridge Wave 1 already ran one-shot 4-packet turns).
  4. `75` `step3_close_jobs.json` diagnostics were empirical number-fidelity faults, not `R2` sentence-length faults (`0` explicit `R2` in initial close).
  5. **`R3b` Refutation of our zero-candidate-only Cited Card rule:** Astra proved `cited.rs:380-410` does **not** discover numbered brackets (only `cited_cards.rs:735-745` precheck does), and across `870` completed Econ rows, **`38` rows with existing candidates had `93` additional valid locations outside `±2` lines** (e.g., Porter in `glaeser1992growth`: `2` candidate lines vs. `12` retained locations in `t002.json:95-111`). Therefore, **expand deterministic discovery first** (port numbered brackets + year-free surname occurrences + `±2`-line windows) before narrowing worker full-text searches (`P2.12`).
  6. **`N2` Narrowing:** Globally disabling `-` after any digit breaks `$x=1-0.34$` and `0.3−0.6`; narrow `N2` specifically to four-digit prose year ranges + valid comma grouping (`P2.3`).
  7. **`N3` Multi-Symbol Rows & Pre-Derive Provisionals:** `settings.rs:255-301` creates ≥16 structurally unsolvable multi-symbol notation rows; running `--settings` during `fill` must be provisional because `8/206` first-use destinations live in not-yet-written `derive` cards (`P1.9`, `P2.8`).
  8. **`A1`–`A9` & `A12`:** Empirical early-`reviewed` bug, 12k mid-table truncation, claim-only `get_card` omission, `fallback` `3.33 MB`/`6.60 MB` bloat, `network_blocking` duplicate, `bridge.rs:872` PS7 crash, `inventory.rs` double global fallback, `calls.rs` chunk-level atomicity, and DeepSeek `skills` metadata preservation.
- **Blind spots we caught in Astra's Round 1 (all verified and incorporated by Astra in Round 2):**
  1. **`N1`:** `161/194` (`83%`) `printed_mismatch` diagnostics hit MinerU trailing prose punctuation before `\tag` (`inventory.rs:692-701`).
  2. **`N2`:** `tables.rs:42-44` parsed `1975-1990` / `1980–1988` as negative numbers (`-1990`, `-1988`) in `5/75` empirical close faults.
  3. **`N3`:** Root structural cause of `206` `first:` faults across `24` notation cards (`8.6`/card) being the #1 close fault.
  4. **`R1`–`R5`:** Over-design in post-close semantic diff routing, token-negative unconditional proof injection in `review-*.md`, unnecessary shell `get_card` turn in `link`, incomplete coordinator wakeup/context diagnosis, and inverted release ordering.

---

## 7. Locked Two-Phase Implementation Blueprint (Deferred Until Ordered)

### Phase 1 — Zero-Rust: Python, Prompts & Dispatch

| ID | Target Files | Concrete Change |
|---|---|---|
| **`P1.1`** | `worker-briefs.md`, `scripts/book-digest/dsh-*-instructions.zh.md`, `SKILL.md` | Remove mandatory full `zettelkasten/SKILL.md` & `asd-ste100-zh/SKILL.md` reads from Antigravity workers after confirming all essential stage-native rules live in each `dsh-*-instructions.zh.md`. Keep Rust `skills` metadata for managed DeepSeek untouched. |
| **`P1.2`** | `dsh-fill-instructions.zh.md:115-117`, `worker-briefs.md` | Add explicit standalone `来源：` line to FM3 (`结果`), add JSON/TeX control-char escape guard (`\\text`, `\\beta`), permit `mw` to fix/split owned notation first-use rows, and mandate `edit_file` (not full `write_file` rewrite) on `tc` precheck retries. |
| **`P1.3`** | `zt_digest_swarm_core.py`, `SKILL.md`, `worker-briefs.md` | Pointer-only dispatch (bundle specs in `scratch/`), one-shot sequential processing for stateless bundles with 1 final compact `[done]` report, grouped parallel `swarm(action="kill")`, stage-boundary context hygiene, and live-state recovery for direct archive writers. |
| **`P1.4`** | `zt_digest_swarm_core.py:3738-3751, 3812-3819, 3920-3937` | Enable `VM2` direct Econ `concept` planning across all 3 guards while preserving native `brief` extraction, `context_hash`, resumed jobs, and `source-review.json`. |
| **`P1.5`** | `zt_digest_swarm_core.py:3940-3945, 3978-4009` | Split Econ `ma` Architect packets by instruction family (`formal+concept` vs. `empirical`), keeping `12` bundled / `16` solo caps, `model-map` ownership summary, and exclusive staging-directory waves. |
| **`P1.6`** | `zt_digest_swarm_core.py` | Set `fig` (`0b`) provisionally to `1×` default. |
| **`P1.7`** | `zt_digest_swarm_core.py` | Enable cross-book small formal rereview tails (`mrr2+`, `≤12` total targets, same round & kind) and compact `concept` fills (`≤4` small packets). |
| **`P1.8`** | `zt_digest_swarm_core.py:4457-4462, 4635-4636, 4810-4816` | Make unresolved R3 formal escalation an explicit coordinator recovery decision (aligning code with `SKILL.md:228`). |
| **`P1.9`** | `worker-briefs.md`, `zt_digest_swarm_core.py` | Run provisional `zt-check --model <head> --settings --format json` after `fill` to fix owned `first`/`notation`/`uncovered` faults early without blocking on not-yet-written `derive` or borrowed cards. |

### Phase 2 — Targeted Rust Compiler, Validation & Evidence Upgrades (`E:\zet\tools\`)

| ID | Target Files | Concrete Change |
|---|---|---|
| **`P2.1`** | `compiler.rs:5389-5396, 2763`; `Core:4694-4743`; `ledger.rs:16621-16632` | Require empirical review completion receipts (`checked == distinct assigned addresses`, `open == 0`) and fail planning on unresolved owned empirical addresses. |
| **`P2.2`** | `compiler.rs:5434-5437, 5519-5531, 5620` | Emit exact batch `get_card` command for *all* `--changed` formal review packets (including claim-only) and remove false *"接着你写这些分卡的对话"* text from independent review. |
| **`P2.3`** | `model/inventory.rs:623-648, 692-748`; `model/tables.rs:42-44, 100-169` | Unify strict scoped inventory lookup (no global fallback when scope is supplied), strip at most one terminal prose punctuation mark (preserving `\right.`, decimals, `^{\prime}` vs `'`), fix four-digit prose year ranges (`1975-1990`) + valid comma grouping in `tables::numbers()`, and reject malformed control chars (`\x08`/`\x0c`/`\t`) before first write. |
| **`P2.4`** | `compiler.rs:2239-2265`; `term_link/spans.rs:628-644` | Suppress duplicate `network_blocking` head fault when all underlying formal faults are already routed; protect standalone bold structural headings (`**识别假设**`, etc.) from `term-link`. |
| **`P2.5`** | `zt_econ_swarm_commands.py:586-635`; `post_digest/draft_diff.rs:289-291` | Use guarded-write infrastructure with original-body binding and duplicate-target rejection (respecting `calls.rs:430,787-798` chunk-level atomicity); distinguish inherited vs. newly introduced `本模型`/`该模型` prose. |
| **`P2.6`** | `compiler.rs:2764-2776, 3952-3992, 4170-4175, 7386-7393` | Deduplicate source spans into one `## 共享原文附录` per fill/empirical-review job by canonical coordinates; eliminate silent 12k mid-table truncation and mark any omitted range explicitly. |
| **`P2.7`** | `compiler.rs:3997-4022, 4117-4133` | Embed relevant pinned `inventory.json` equations beside assigned parts and reuse local `formal`/`inventory`/`empirical` checks inside `fill`/`derive` `CHECK:` before R1 review. |
| **`P2.8`** | `settings.rs:255-301`; `compiler.rs:2133-2148`; `model-architect.md:152` | Fix multi-symbol notation row checking/planning and route `first:` repairs to both notation and `reads` cards. |
| **`P2.9`** | `compiler.rs:6881-6972`; `Core:1871-1876` | Generate self-contained compact `ms`/`mc` repair packets (affected cards, dependencies, pinned faults) with repair-scoped `ALLOW`, stopping `3.33 MB`/`6.60 MB` `fallback` expansion. |
| **`P2.10`** | `compiler.rs:5448-5548` | Deduplicate chain-neighbor bodies in `review-*.md`, attach deduplicated selective source spans for `结果` and `论证` cards, and attach dependent `判据` text as supporting context. |
| **`P2.11`** | `compiler.rs:5374-5397, 6327, 6485-6618` | Implement fault-kind rereview routing using stable `<model>#<part-id>` keys and extend `--changed` review generation to empirical models; execute newly opened rereviews before close completion. |
| **`P2.12`** | `bridge.rs:849-882`; `prepare.rs:1412-1628` + `ledger.rs:14320-14447`; `cited.rs:380-410` + `cited_cards.rs:35-37, 417-425, 598-622`; `organize/survey.rs:517-545` | Inline deduplicated frozen candidate bodies in Bridge; batch-read & inline compact candidate appendix at `link_start`; port numbered-bracket + year-free surname discovery + `±2`-line windows into Cited Cards (and tighten `B.` exemption & `split_avoid_cell` tests); enrich `organize/survey.md` without empty Topics. |
| **`P2.13`** | `zt_digest_swarm_core.py` | Re-benchmark `mre 2×12` (cap `24`), `fig`, `br`, `mw`, and `md` bundle limits *after* Phase 2 shrinks packet bytes. |

---

## 8. Preserved Invariants & Hard Guardrails

1. **Context & plan hashes (`ledger.rs:16585-16615`):** Compact context must be generated *before* hashing; never mutate accepted context behind the ledger.
2. **One active validator per staging dir (`faults.rs:418-445`, `Core:2020-2027, 4007-4008`):** Keep exclusive waves active for the entire duration of multi-book `ma` workers.
3. **Packet-local `ALLOW` (`Core:1828-1882`):** Never union write permissions across books or independent packets.
4. **Strict reviewer independence:** Never warm a writer into a reviewer or reuse a repair writer as its own next reviewer.
5. **Mathematical fidelity:** Never resolve `printed_mismatch` by removing `\tag{n}`, weakening algebraic/sign equality, or borrowing equations from unrelated source files.
6. **Serialized archive writes & frozen Bridge snapshots:** Keep coordinator-only `apply`/`publish`/`finish` and preserve Bridge `plan_id`/revision validation (`bridge.rs:313-364, 683-688`).
7. **Existing revision protection (`ledger.rs:1999-2020`):** Never supersede an actively claimed older revision; preserve failure evidence for non-`plan_stale` faults.

---

## 9. Acceptance Verification Plan (Copied-Box Matched Benchmark)

Per `docs/agents/workflow-principles.md:10-16, 196-207`, validate Phase 1 and Phase 2 on a matched copied-box slice drawn from the retained staging directories covering all three model archetypes — **formal derivation-heavy** (`glaeser1992growth` / `rothschild1976equilibrium`), **empirical table-heavy** (`autor2013china` / `lakonishok1994contrarian`), and **concept-heavy** (`barberis2003survey`) — plus 0-LLM Rust/Python unit tests for every deterministic bug (`N1`–`N3`, `A1`–`A12`):

- **Token gauges (separated by model):** Exact summed `PLANNER_RESPONSE` uncached input, cache reads, and output per completed paper for `gemini-4-neon-high` coordinator and `gemini-helium-high` workers independently.
- **Model quality gates (non-negotiable):** R1 substantive vs. mechanical fault split, close repair addresses & follow-up bytes, independent review coverage (`100%` formal + empirical receipts), evidence/equation fidelity (`verify ok=true, blocking=0`), and manual spot-check of definition depth, omitted conditions, and empirical claims.
- **Documentation sync:** Update `docs/agents/zt-econ-digest-swarm-job-map.md`, `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\job-map.md`, and relevant `docs/wiki/` block docs in the same commit when implementation is ordered.

---

## 10. Open Operational Decision

- **Implementation timing:** Per this proposal's read-only design scope, no production code, skill files, job maps, or `D:\zt` cards have been changed. Ready to execute **Phase 1 (Zero-Rust)** immediately upon owner approval, followed by **Phase 2 (Rust)** and the matched copied-box benchmark.
