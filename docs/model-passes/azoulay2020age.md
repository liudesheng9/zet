# azoulay2020age: post-digest model passes

Owner: Xingtong Chen

Azoulay, Jones, Kim, and Miranda (2020), *Age and High-Growth Entrepreneurship*, *American Economic Review: Insights* 2(1), 65–82. Post-digest sequence (`zt-post-digest`) on the live box `D:\zt`.

Pre-Stage-1 backup: `D:\zt\backups\zt-before-iof10-postdigest-2026-11-27.sqlite3`.

## Stage 1: fold

Date: 2026-11-27 (UTC 2026-11-28), live box `D:\zt`.

Survey before: 3 Model Cards (all `empirical`), 3 candidate groups (`G1: 2|a`, `G2: 3|a`, `G3: 5|a`); no `rests-on` Link or legacy share joined any two (`read` pair: `2|a -> 5|a: kin 1`).

### Decision table

| Model Card | Section | Model | Surviving head | Reason |
|---|---|---|---|---|
| `azoulay2020age/2\|a` | §1 | Administrative data construction and cross-legal-form founder-identification validation | `azoulay2020age/2\|a` | empirical; standalone measurement/validation model with its own estimands ($p_{\text{no-worker}} \approx 20\%$ S-corps with no owner-worker; $p_{\text{top3}} = 90\%$ owner-worker top-3 W-2 coverage) and shared de novo firm, founder, ex-ante tech, and ex-post high-growth/exit definitions consumed by both `3\|a` and `5\|a` (to be imported via `**引入**` in Stage 4) |
| `azoulay2020age/3\|a` | §2, §2.1–§2.2 (Tables 1–2) | Stratified mean founder age across geography, ex-ante tech orientation, and ex-post upper-tail success | `azoulay2020age/3\|a` | empirical; distinct descriptive estimand $E[\text{Age} \mid \text{region}, \text{tech}, \text{success}]$ (unconditional/stratified subsample means and SDs in Tables 1–2 plus sole-proprietor, 3/7-year window, industry, year, legal-form, and team-age robustness) |
| `azoulay2020age/5\|a` | §2.3–§2.4 (Figures 1–2) | Conditional LPM of extreme startup success on single-year founder age fixed effects | `azoulay2020age/5\|a` | empirical; distinct conditional estimand $\Pr(\text{Success}_i = 1 \mid \text{Age}_i = a) - \Pr(\text{Success}_i = 1 \mid \text{Age}_i \le 20)$ ("batting average" via OLS LPM on single-year age FEs with robust SEs for M&A/IPO exit and top-0.1% 5-year employment growth, bridged from Figure 1's age distribution and checked with industry FE, sales growth, and prior industry experience/wage mechanisms) |

The book holds **3 empirical models**: `azoulay2020age/2|a`, `azoulay2020age/3|a`, and `azoulay2020age/5|a`. Under `zt-model-fold` (empirical rule, `docs/empirical-models-proposal.md` §9.1), `2|a` is a shared measurement/validation model with its own S-corp validation estimands rather than measurement private to `3|a`, while `3|a` ($E[\text{Age} \mid S]$) and `5|a` ($E[\text{Success} \mid \text{Age}]$) estimate fundamentally different estimands on the same linked administrative data.

### Fold actions

None required (0 folds executed; no Cards edited, retyped, or moved on `D:\zt`).

### Surviving heads

| Head | Level | Parts | Main line |
|---|---|---|---|
| `azoulay2020age/2\|a` | `empirical` | 24 (`main: 5, side: 18, off: 1`) | `H\|a` 数据 → `H\|a\|1` 设计 → `H\|a\|2` 规格：基准 → `H\|a\|3` 第 1 章：主要估计 → `H\|a\|4` 第 2 章：识别检验 |
| `azoulay2020age/3\|a` | `empirical` | 41 (`main: 6, side: 34, off: 1`) | `H\|a` 数据 → `H\|a\|1` 设计 → `H\|a\|2` 规格：基准（表 1 第 1 列） → `H\|a\|3` 第 1 章：地区与事前技术均值 → `H\|a\|4` 第 2 章：事后上尾部成功均值 → `H\|a\|5` 第 3 章：识别检验与稳健性 |
| `azoulay2020age/5\|a` | `empirical` | 24 (`main: 7, side: 16, off: 1`) | `H\|a` 数据 → `H\|a\|1` 假说：条件成功概率与年龄 → `H\|a\|2` 设计 → `H\|a\|3` 规格：基准（成功退出） → `H\|a\|4` 第 0 章：无条件年龄分布 → `H\|a\|5` 第 1 章：条件极端成功概率 → `H\|a\|6` 第 2 章：识别检验与机制对照 |

### Gate

- `node E:\zet\skills\zt-model-fold\scripts\model-survey.mjs azoulay2020age`: 3 Model Cards (`2|a`, `3|a`, `5|a`), 3 candidate groups, matching the decided surviving heads.
- `zt-check --model 'azoulay2020age/2|a' --stage fold`: exit 0 (`members 24`, `loose 1`, `self_sufficient true`, `evidence_bound true`, `stage(fold) pass`).
- `zt-check --model 'azoulay2020age/3|a' --stage fold`: exit 0 (`members 41`, `loose 1`, `self_sufficient true`, `evidence_bound true`, `stage(fold) pass`).
- `zt-check --model 'azoulay2020age/5|a' --stage fold`: exit 0 (`members 24`, `loose 1`, `self_sufficient true`, `evidence_bound true`, `stage(fold) pass`).
- `list_broken_links` (`workspace: agent`): 0 broken links overall, 0 for `azoulay2020age/`.
- Tree card count: 216 Cards (unchanged).
- Term relink: not required (0 Cards edited/folded).

### Next stages

All three surviving heads (`azoulay2020age/2|a`, `azoulay2020age/3|a`, `azoulay2020age/5|a`) are `empirical` models and proceed to Stage 2 (`zt-model-settings`), Stage 3 (`zt-model-restructure`), Stage 4 (`zt-model-import`, where `3|a` and `5|a` import `2|a`'s shared administrative data/measurement blocks), and Stage 6 (`zt-evidence-dialogue`), followed by Stage 7 (`zt-literature-organize`). Stage 5 (`zt-model-illustrate`) does not apply (no formal models).

## Stage 2: settings

Date: 2026-11-27 (UTC 2026-11-28), live box `D:\zt`.

Pre-Stage-2 backup: `D:\zt\backups\zt-before-iof10-stage2-settings-2026-11-27.sqlite3`.

### Baseline audit and per-model changes

All writes executed via `zt-digest call -Allow` serialized with `zt_mutex.py`. Formula and term-macro preservation verified programmatically before write (0 display formulas altered or dropped across all 5 edited Cards; 0 Cards moved; 0 Cards added or deleted).

1. **`azoulay2020age/2|a` (empirical, 24 parts)**
   - Baseline faults: 4 `start` faults (`2|a|a|b`, `2|a|a|c`, `2|a|a|d`, `2|a|a|e` lacked `**起点**`).
   - Edits (4 Cards): added a one-line summary, `**起点**` (`- 依赖 [[azoulay2020age/2|a|a]]：…`), and `**内容**` heading to `azoulay2020age/2|a|a|b`, `2|a|a|c`, `2|a|a|d`, and `2|a|a|e`, preserving all existing prose and `[[label@address]]` term macros verbatim.
2. **`azoulay2020age/3|a` (empirical, 41 parts)**
   - Baseline faults: 1 `unused` fault (`azoulay2020age/3|a|a|a` listed `$S$`, which appears only inside summation subscripts `\sum_{i \in S_{g,k}}` / `\sum_{i \in S_{k,m}}`).
   - Edits (1 Card): dropped the unused `$S$` row from `azoulay2020age/3|a|a|a` (`变量表`).
3. **`azoulay2020age/5|a` (empirical, 24 parts)**
   - Baseline faults: none (already clean).
   - Edits: 0 Cards; re-verified after term relink.

### Term relink

- `zt-digest term-link -Step relink -CitationKey azoulay2020age` (via `zt_mutex.py`): `{"ok":true,"complete":true,"book":"azoulay2020age","cards_changed":1,"links_added":1,"links_repaired":0,"cards_refused":0,"rounds":1,"applied":true}`.
- `zt-digest term-link -Step relink -CitationKey azoulay2020age -PlanOnly`: `{"ok":true,"complete":true,"book":"azoulay2020age","cards_changed":0,"links_added":0,"links_repaired":0,"cards_refused":0,"rounds":0,"applied":false}`.

### Gate (post term-relink)

- `zt-check --model 'azoulay2020age/2|a' --settings`: exit 0 (`data azoulay2020age/2|a|a  variables azoulay2020age/2|a|a|a`; `settings: data tree and specification ladder are clean`).
- `zt-check --model 'azoulay2020age/2|a' --stage settings`: exit 0 (`members 24 {"main":5,"off":1,"side":18}`, `relations {"corresponds":5,"refers":20,"rests-on":15}; loose 1; self_sufficient true; evidence_bound true; stage(settings) pass`).
- `zt-check --model 'azoulay2020age/3|a' --settings`: exit 0 (`data azoulay2020age/3|a|a  variables azoulay2020age/3|a|a|a`; `settings: data tree and specification ladder are clean`).
- `zt-check --model 'azoulay2020age/3|a' --stage settings`: exit 0 (`members 41 {"main":6,"off":1,"side":34}`, `relations {"refers":84,"rests-on":12}; loose 1; self_sufficient true; evidence_bound true; stage(settings) pass`).
- `zt-check --model 'azoulay2020age/5|a' --settings`: exit 0 (`data azoulay2020age/5|a|a  variables azoulay2020age/5|a|a|a`; `settings: data tree and specification ladder are clean`).
- `zt-check --model 'azoulay2020age/5|a' --stage settings`: exit 0 (`members 24 {"main":7,"off":1,"side":16}`, `relations {"corresponds":2,"refers":30,"rests-on":15}; loose 1; self_sufficient true; evidence_bound true; stage(settings) pass`).
- `list_broken_links` (`workspace: agent`): 0 broken links overall, 0 for `azoulay2020age/`.

## Stage 3: restructure

Date: 2026-11-27 (UTC 2026-11-28), live box `D:\zt`.

Pre-Stage-3 backup: `D:\zt\backups\zt-before-iof10-stage3-restructure-2026-11-27.sqlite3`.

### Baseline audit and per-model changes

All 12 Card edits executed via `zt-digest call -Allow` serialized with `zt_mutex.py`. Zero Cards moved, added, or deleted; all display formulas (`$$...$$`) and empirical estimate numbers verified unchanged programmatically before write.

1. **`azoulay2020age/2|a` (empirical, 24 parts; 3 Cards edited)**
   - Baseline faults: 2 `lead` faults (`2|a|a|1`, `2|a|a|2` lacked `**直觉**`); `loose 1` (`2|a|b`).
   - Edits: prepended `**直觉**` leads (>=20 chars) to `2|a|a|1` (设计) and `2|a|a|2` (规格); appended plain reference `见设计 [[azoulay2020age/2|a|a|1]]。` to `2|a|b` (局限) so `loose: 1 → 0`.
2. **`azoulay2020age/3|a` (empirical, 41 parts; 4 Cards edited)**
   - Baseline faults: 3 `lead` faults (`3|a|a`, `3|a|a|1`, `3|a|a|2` lacked `**直觉**`); `loose 1` (`3|a|b`).
   - Edits: prepended `**直觉**` leads (>=20 chars) to `3|a|a` (数据), `3|a|a|1` (设计), and `3|a|a|2` (规格); appended plain reference `见设计 [[azoulay2020age/3|a|a|1]]。` to `3|a|b` (局限) so `loose: 1 → 0`.
3. **`azoulay2020age/5|a` (empirical, 24 parts; 5 Cards edited)**
   - Baseline faults: 4 `lead` faults (`5|a|a`, `5|a|a|1`, `5|a|a|2`, `5|a|a|3` lacked `**直觉**`); 1 `R22` bare LaTeX fault on `5|a|a|3` (`D_{ia}` outside `$...$`); `loose 1` (`5|a|b`).
   - Edits: prepended `**直觉**` leads (>=20 chars) to `5|a|a` (数据), `5|a|a|1` (假说), `5|a|a|2` (设计), and `5|a|a|3` (规格); wrapped `$Exit_i$`, `$D_{ia}$`, and `$a=21,\dots,65$` in `5|a|a|3`'s `**各项**` (display formula untouched); inserted plain reference `见设计 [[azoulay2020age/5|a|a|2]]。` before `来源：` on `5|a|b` (局限) so `loose: 1 → 0`.

### Term relink

- `zt-digest term-link -Step relink -CitationKey azoulay2020age` (via `zt_mutex.py`): `{"ok":true,"complete":true,"book":"azoulay2020age","cards_changed":4,"links_added":5,"links_repaired":0,"cards_refused":0,"rounds":1,"applied":true}`.
- `zt-digest term-link -Step relink -CitationKey azoulay2020age -PlanOnly`: `{"ok":true,"complete":true,"book":"azoulay2020age","cards_changed":0,"links_added":0,"links_repaired":0,"cards_refused":0,"rounds":0,"applied":false}`.

### Gate (post term-relink)

| Model | members (main/side/off) | loose | `--stage restructure` | `--network` | `--settings` | `--skip-shared` | `--premises` |
|---|---|---|---|---|---|---|---|
| `azoulay2020age/2\|a` | 24 (5/18/1) | 0 | pass (rc=0) | clean (6 blocks, 4 layers, rc=0) | clean (rc=0) | faults: 0 (rc=0) | none (rc=0) |
| `azoulay2020age/3\|a` | 41 (6/34/1) | 0 | pass (rc=0) | clean (7 blocks, 5 layers, rc=0) | clean (rc=0) | faults: 0 (rc=0) | none (rc=0) |
| `azoulay2020age/5\|a` | 24 (7/16/1) | 0 | pass (rc=0) | clean (8 blocks, 5 layers, rc=0) | clean (rc=0) | faults: 0 (rc=0) | none (rc=0) |

- `list_broken_links` (`workspace: agent`): `{"broken":[]}` (0 broken links overall, 0 for `azoulay2020age/`).
- Advisory `R20` lines only on chapter `**本章估计**` headings (0 blocking faults).
- Tree unlocked throughout; no `card_locked` met.

## Stage 4: imports and explanations

Date: 2026-11-27 (UTC 2026-11-28), live box `D:\zt`.

Pre-Stage-4 backup: `D:\zt\backups\zt-before-iof10-stage4-import-2026-11-27.sqlite3`.

### Imports and per-model changes

All writes executed via `zt-digest call -Allow` and `imports.mjs apply` serialized with `zt_mutex.py`. Zero Cards moved, added, or deleted; no `card_locked` encountered.

1. **`azoulay2020age/2|a` (empirical, lender; 0 Cards edited)**
   - No imports (`imports.mjs check` exit 0, `plan` `nothing to import`; `false_share: []`, `tolerated: []`).
   - Lends its shared administrative data and measurement block `整块 [[azoulay2020age/2|a|a]]` (6 Cards: `2|a|a`, `2|a|a|a`, `2|a|a|b`, `2|a|a|c`, `2|a|a|d`, `2|a|a|e`) to both `3|a` and `5|a`.
2. **`azoulay2020age/3|a` (empirical; 2 Cards edited: `3|a|a`, `3|a`)**
   - Replaced `- 原始设定：不依赖其他设定。` in `3|a|a`'s `**起点**` with five `依赖` lines pointing to `2|a|a` (linked Census/IRS administrative database), `2|a|a|b` (de novo startup definition), `2|a|a|c` (founder identification), `2|a|a|d` (ex-ante tech indicators), and `2|a|a|e` (ex-post 5-year employment growth & exit definitions).
   - `imports.mjs plan` collapsed all five premises into one `整块 [[azoulay2020age/2|a|a]]` (absorbing `2|a|a|b..e`); `imports.mjs apply` wrote the import line (`tolerated 0 -> 0`; subsequent `plan`: `nothing to import`).
   - Refined the text after `：` on `3|a`'s `**引入**` line to state what `3|a` uses for Tables 1–2.
   - Symbols: `3|a|a|a` (`变量表`) unchanged; `zt-check --settings` clean.
3. **`azoulay2020age/5|a` (empirical; 2 Cards edited: `5|a|a`, `5|a`)**
   - Replaced `- 原始设定：不依赖其他设定。` in `5|a|a`'s `**起点**` with four `依赖` lines pointing to `2|a|a`, `2|a|a|b`, `2|a|a|c`, and `2|a|a|e` (for $Exit_i$ and $TopEmp_i$).
   - `imports.mjs plan` collapsed all four premises into one `整块 [[azoulay2020age/2|a|a]]` (absorbing `2|a|a|b`, `c`, `e`); `imports.mjs apply` wrote the import line (`tolerated 0 -> 0`; subsequent `plan`: `nothing to import`).
   - Refined the text after `：` on `5|a`'s `**引入**` line (shortened to 73 chars after an initial 81-char `R2` lint catch).
   - `5|a|a|1` (`假说`) tests general literature hypotheses (Planck principle vs. capital accumulation) rather than a formal model in the box, so no `单卡` theory import applies.
   - Symbols: `5|a|a|a` (`变量表`) unchanged; `zt-check --settings` clean.

| Model | `**引入**` lines | Absorbed | Members (main/side/shared/off) | Tolerated before → after |
|---|---|---|---|---|
| `azoulay2020age/2\|a` | none (lender of `2\|a\|a` block) | — | 24 (5/18/0/1) | 0 → 0 |
| `azoulay2020age/3\|a` | `整块 [[azoulay2020age/2\|a\|a]]` | `2\|a\|a\|b`, `c`, `d`, `e` | 47 (6/34/6/1) | 0 → 0 |
| `azoulay2020age/5\|a` | `整块 [[azoulay2020age/2\|a\|a]]` | `2\|a\|a\|b`, `c`, `e` | 30 (7/16/6/1) | 0 → 0 |

### Explanation refresh (step 8)

- `zt-digest model-explain -Step plan` on `azoulay2020age/2|a`, `3|a`, and `5|a`: `nothing to explain` (`parts: 0, jobs: []`) on all three models (no `推导：估计式` parts; no estimate premise content changed). Zero DeepSeek calls.

### Term relink

- After edits + import refinement: `zt-digest term-link -Step relink -CitationKey azoulay2020age` (via `zt_mutex.py`): round 1 `cards_changed: 2, links_added: 4, links_repaired: 0, cards_refused: 0`; round 2 (after shortening `5|a`'s `**引入**` line for `R2`): `cards_changed: 1, links_added: 1, links_repaired: 0, cards_refused: 0`.
- Verification `-PlanOnly`: `{"ok":true,"complete":true,"book":"azoulay2020age","cards_changed":0,"links_added":0,"links_repaired":0,"cards_refused":0,"rounds":0,"applied":false}`.

### Gate (post term-relink)

| Model | `imports.mjs check` | `--stage final` | `--settings` | `--network` | `--skip-shared` |
|---|---|---|---|---|---|
| `azoulay2020age/2\|a` | pass (rc=0) | pass (`self_sufficient true`, `evidence_bound true`, `loose 0`, rc=0) | clean (rc=0) | clean (6 blocks, 4 layers, rc=0) | faults: 0 (rc=0) |
| `azoulay2020age/3\|a` | pass (rc=0) | pass (`self_sufficient true`, `evidence_bound true`, `loose 0`, rc=0) | clean (rc=0) | clean (8 blocks, 6 layers, `共用` 6 张, rc=0) | faults: 0 (rc=0) |
| `azoulay2020age/5\|a` | pass (rc=0) | pass (`self_sufficient true`, `evidence_bound true`, `loose 0`, rc=0) | clean (rc=0) | clean (9 blocks, 6 layers, `共用` 6 张, rc=0) | faults: 0 (rc=0) |

- `list_broken_links` (`workspace: agent`): `total_broken: 0`, `azoulay_broken: 0`.
- Advisory `R20` lines only on chapter `**本章估计**` headings (0 blocking faults).

## Stage 5: evidence dialogue

Date: 2026-11-27, live box (`D:\zt`, user-authorized autonomous run; judged by Gemini 4 Neon Medium swarm workers, 0 DeepSeek cost). Backup: `D:\zt\backups\zt-before-iof10-stage5-dialogue-2026-11-27.sqlite3`.

| Model | Unique pairs judged | Same estimand (印证 / 反驳 / 对照) | Cards written | Check |
|---|---|---|---|---|
| `2|a` | 0 | 0 (0 / 0 / 0) | 0 | 0 candidate pairs |
| `3|a` | 4 | 0 (0 / 0 / 0) | 0 | `{"head":"azoulay2020age/3|a","broken":0,"proposed_again":0,"ok":true}` |
| `5|a` | 0 | 0 (0 / 0 / 0) | 0 | `{"head":"azoulay2020age/5|a","broken":0,"proposed_again":0,"ok":true}` |

- Term relink: not needed (0 Cards edited).

## Stage 6: literature organize

Date: 2026-11-27 (UTC 2026-11-28), live box `D:\zt` (under `zt-literature-organize`, all writes serialized with `zt_mutex.py`, 0 DeepSeek calls).

Pre-Stage-6 backup: `D:\zt\backups\zt-before-iof10-stage6-organize-2026-11-27.sqlite3`.

### Source divisions

From the paper's headings (`# 年龄与高增长创业†` to before `参考文献`, no front matter or appendix in the digested source): 引言 (untitled opening); 一、数据与度量 (`§1`); 二、结果 (`§2`, untitled opening plus （一）事前增长导向 `§2.1`, （二）事后高绩效企业 `§2.2`, （三）创始人年龄分布 `§2.3`, （四）成功的可能性 `§2.4`); 三、扩展与讨论 (`§3`: （一）跨行业、创立年份、法律形式和创始团队定义的稳健性 `§3.1`, （二）创始团队内部的年龄差异 `§3.2`, （三）创业异常值 `§3.3`, （四）行业经验 `§3.4`, （五）以往工资 `§3.5`, （六）风险投资行为 `§3.6`); 四、结论 (`§4`); followed by the two reference lists at the tail (术语表, 参考文献).

### Final tree (top line and divisions)

```
1  引言 (old 1)                              1|c..1|c|5 §引言 chain · 1|d structure Card
2  一、数据与度量 (old 2)                    2|a model (25, old 2|a) · 2|b..2|b|4 §1 chain (old 2|a|1..5) · 2|c–d findings
3  二、结果 (new, demote of old 3)           3|a 开篇 (old 3|a|1 + finding 3|b) · 3|b model (42, old 3|a)
                                             3|c （一）事前增长导向 (old 3, trimmed; chain old 3|a|2..4 + 3 findings)
                                             3|d （二）事后高绩效企业 (old 4, trimmed; chain old 4|a..4|a|1 + 2 findings)
                                             3|e （三）创始人年龄分布 (old 4|a|2 + finding 4|d)
                                             3|f （四）成功的可能性 (old 5; model 3|f|a (25), chain, 3 findings)
4  三、扩展与讨论 (old 6, rewrite)           4|a （一）稳健性 (old 6|a + finding 6|b) · 4|b （二）团队内部年龄 (old 6|a|1 + finding 6|c)
                                             4|c （三）创业异常值 (old 6|a|2..4 + finding 6|d + footnote 17 old 7|a|a on 4|c|2)
                                             4|d （四）行业经验 (old 7; chain + 2 findings)
                                             4|e （五）以往工资 (old 8|a) · 4|f （六）风险投资行为 (old 8|a|1)
5  四、结论 (old 8, trimmed)                 5|a §4 detail Card (old 8|a|2)
6  术语表 (Term list, from 1|b)              19 Cards
7  参考文献 (Cited list, from 1|a)           46 Cards
```

Batches (tail-to-head via `batch.mjs --commit`, all previewed with `complete: true, refusals: [], breaks: 0`):
1. `01-sec3.ops`: 17 Cards renamed, 54 rewrites (reconciled `§3.1–§3.6` under `6`, moved misfiled footnote 17 `7|a|a` to `6|a|4`, left `§4` under `8`).
2. `02-sec2.ops`: 108 Cards renamed, 724 rewrites (separated `§2` opening `3|a|1 + 3|b` and `§2.1` chain `3|a|2..4` off model `3|a`; split `§2.3` `4|a|2 + 4|d` off `4`; nested `§2.2`, `§2.3`, `§2.4` under `3` and reordered).
3. `03-sec1-and-lists.ops`: 72 Cards renamed, 272 rewrites (separated `§1` reading notes `2|a|1..5` off model `2|a`; moved Term list `1|b` to `6` and Cited list `1|a` to `7`).

### Crossers and how each was settled

- Old `1` held 引言 and both reference lists: Term list (`1|b`) moved to `6`, Cited list (`1|a`) moved to `7`; the structure Card stays under 引言 as `1|d`.
- Old `2|a` held the `§1` reading-note chain (`2|a|1..5`) on the Model Card's Direct line: moved to `2|b..2|b|4`, leaving `2|a` as a pure 25-Card Model Card (head + 24 parts).
- Old `3` combined the `§2` opening (`3|a|1`) and `§2.1` (`3|a|2..4`): demoted via `leads.mjs`. A new `二、结果` summary took `3`; the `§2` opening (`3|a` + finding `3|a|a`) and the Table 1–2 empirical model (`3|b`, pure 42 Cards spanning `§2`–`§2.2`) stand first, followed by old `3` trimmed to `（一）事前增长导向` (`3|c`).
- Old `4` combined `§2.2` (4 Cards) and `§2.3` (2 Cards): old `4` stayed with `§2.2` (`3|d`, trimmed to `§2.2`), and `4|a|2` + finding `4|d` became `3|e` (`（三）创始人年龄分布`).
- Old `6` combined `§3.1–§3.3` on one chain: split into `4|a` (`§3.1`), `4|b` (`§3.2`), and `4|c` (`§3.3`), with each Finding moved under its subdivision; old `6` was rewritten via `leads.mjs` as the full `三、扩展与讨论` summary lead (`4`).
- Old `7|a|a` (`§3.3 脚注 17`, five-year stock price multiple definition and Facebook omission) was misfiled under `§3.4`: moved to `4|c|2|a` under the `§3.3` four-tech-giants Card.
- Old `8` combined `§3.5`, `§3.6`, and `§4` (1-1-1 tie): `8|a` (`§3.5`) and `8|a|1` (`§3.6`) moved into `4` as `4|e` and `4|f`; by the tie-to-later-division rule, old `8` stayed at `5` (`四、结论`, trimmed to `§4`) with `5|a` (`8|a|2`).

### Summary leads, titles, index, and term relink

- `leads.mjs --commit`: `demote azoulay2020age/3` (new `二、结果` summary lead) and `rewrite azoulay2020age/4` (`三、扩展与讨论` summary lead).
- 31 scripted `edit_card` updates: updated root index (`azoulay2020age`, 7 top Cards) and structure Card (`azoulay2020age/1|d`, 5 body divisions + 3 final Model Card addresses); retitled subdivision heads (`3|a`, `3|e`, `4|a`–`4|c`, `4|e`–`4|f`); trimmed former group heads (`3|c`, `3|d`, `3|f`, `4|d`, `5`); normalized all 17 Finding Cards' `来源：` lines to `[[azoulay2020age]]`.
- `zt-check --cards` on root, structure Card, leads, and edited heads: `faults: 0` (RC=0, advisory L1/L2/I4 only).
- Term relink: `zt-digest term-link -Step relink -CitationKey azoulay2020age`: `cards_changed: 0, links_added: 0, links_repaired: 0, cards_refused: 0`; `-PlanOnly`: 0 changes.

### Gate (post term-relink)

- `zt-check --tree azoulay2020age`: exit 0 (`no fault`; top line `1` 引言 [8], `2` 一、数据与度量 [33], `3` 二、结果 [91], `4` 三、扩展与讨论 [17], `5` 四、结论 [2], `6` 术语表 [19], `7` 参考文献 [46]; 217 Cards total = 216 + 1 new `二、结果` summary lead).
- Snapshot diff: +1 Card (new `3` summary lead) and two expected Model Card Direct-chain trims where reading notes moved off the Model Cards (`2|a` 30 → 25, `3|b` 46 → 42; 0 model parts moved out).
- `model-survey.mjs azoulay2020age`: 3 surviving empirical models at final addresses `azoulay2020age/2|a` (24 parts), `azoulay2020age/3|b` (47 parts incl. 6 shared), `azoulay2020age/3|f|a` (30 parts incl. 6 shared).
- Per-model checks at final addresses:
  - `azoulay2020age/2|a`: `--stage final` pass (RC=0, `loose 0`), `--settings` clean (RC=0), `--network` clean (6 blocks, 4 layers, RC=0).
  - `azoulay2020age/3|b`: `--stage final` pass (RC=0, `loose 0`), `--settings` clean (RC=0), `--network` clean (8 blocks, 6 layers, `共用` 6, RC=0).
  - `azoulay2020age/3|f|a`: `--stage final` pass (RC=0, `loose 0`), `--settings` clean (RC=0), `--network` clean (9 blocks, 6 layers, `共用` 6, RC=0).
- `list_broken_links`: `total_broken: 0`, `azoulay_broken: 0`.


## Stage 7: illustrate

Not applicable (`azoulay2020age` holds 3 empirical models, 0 formal models; Stage 7 applies to formal models only).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | empirical | `2\|a\|c` | 1 | 3 |
| `3\|b` | empirical | `3\|b\|c` | 1 | 4 |
| `3\|f\|a` | empirical | `3\|f\|a\|c` | 1 | 5 |

18 cards in all. Gate: `explain-model.mjs check` 3 models, 18 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|f|a|a|5|c`: the Figure 2 Panel B values were read too high. Read again against the gridlines: 0.0010 at 30, 0.0008 to 0.0016 at 35 to 45, 0.0019 at 46 and at 50, 0.0025 to 0.0026 at 56 and 59, 0.0009 at 65, marked 据图读数.
- **The paper's own statement, note added:** `3|f|a|a|5|d`: the paper reports the jump at 46 without separating the panels. It is visible in Panel B; in Panel A the values at 45 to 47 are about 0.0018 to 0.0020, and the clearer rise is at 51.
- **Left as it is:** `3|f|a|a|6|b`: note 15 is attached to the sentence on Figure 1, so Figure A4 may be an age distribution. It is in the online appendix, which is not in the archive, so this cannot be decided.
