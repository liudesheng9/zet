# Post-Digest Model Passes Report: `lakonishok1994contrarian`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=7, same_true=0, synced_terms=0 / 28 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (taken by the main session before this stage).
- Source divisions (`D:\zt-digest\lakonishok1994contrarian\book.zh.md`): 摘要 with the untitled introduction; 一、研究方法; 二、简单的热门股与价值股策略 (with Table I); 三、逆向策略剖析 (A. 逆向策略的表现 with Table II and Figure 1, B. 大盘股 with Table III, C. 回归分析 with Table IV); 四、外推模型的检验 (Table V); 五、逆向策略风险更高吗 (Tables VI–VIII, Figure 2); 六、研究发现的总结与解释. No appendix.
- Final top line (Cards in each branch): `1` 摘要与引言 (12, with a concept model and the structure Card `1|i`), `2` 一 研究方法 (8), `3` 二 简单策略 (69, with a formal and an empirical model), `4` 三 逆向策略剖析 (60; A `4|a`, B `4|b`, C `4|c`), `5` 四 外推模型的检验 (38), `6` 五 风险 (64), `7` 六 总结与解释 (4), `8` 术语表 (97), `9` 参考文献 (38). 391 Cards before and after.
- Crossers: group 1 held the introduction, §一 and the start of §二 in one chain (`1|c`–`1|c|11`). It was cut at the section boundaries: `1|c`–`1|c|3` stay under 引言; `1|c|4` became the §一 head (`2`) with `1|c|5`–`1|c|8`; `1|c|9` became the §二 head (`3`) with `1|c|10`→`1|c|11`. Group 2 held the rest of §二 (`2|a`–`2|a|6`) and §三.A (`2|a|7`–`2|a|13`): the §二 part was joined to the end of the §二 chain after `1|c|11`, and the §三.A chain became the A branch of the group-2 lead, which is now the §三 lead. Group 3 held §三.B, §三.C and §四: `3|a` (B) and `3|a|1`→`3|a|2` (C) moved to the §三 lead; §四 holds most of the group, so the group-3 lead became the §四 head (`5`) with `3|a|3`–`3|a|8`. Group 4 held §五 and §六: the group-4 lead stays the §五 head (`6`) with `4|a`–`4|a|6`; `4|a|7` became the §六 head (`7`) with `4|a|8`–`4|a|10`. Footnote 10 (`3|a|a`, filed under §三.B) moved to the note that carries its marker (`4|a|3`, §三.A).
- Findings: the 52 Finding Cards appended at `1|g`–`1|h`, `2|b`–`2|n`, `3|d`–`3|t` and `4|c`–`4|v` now stand beside the note each names in its "印证" line (Table I panels `3`, `3|d|4`, `3|d|5`, `3|d|7`; Table II `4|a|2`–`4|a|5`; Table III `4|b`; Table IV `4|c|1`; Table V `5|a|2`–`5|a|4`; Tables VI–VIII `6|a|1`, `6|a|2`, `6|a|4`–`6|a|6`). Their source lines named the old group Card; each now names its own section head.
- Models (levels from `scan.txt`): `1|d` concept stays at `1|d` under 引言; `1|e` formal (Gordon formula) is now `3|e` and `1|f` empirical (Tables I–III) `3|f`, both under §二 where they start; `3|b` empirical (Table IV regression) is now `4|c|b` under §三.C; `3|c` empirical (Table V) is now `5|c` under §四; `4|b` empirical (Tables VI–VIII) is now `6|b` under §五. No model Card was edited.
- Leads: §三 (`4`, with subsections) rewritten as a summary lead with `小节索引`; it was the group-2 summary, so no demote. 引言 (`1`), §四 (`5`) and §五 (`6`) rewritten (they were group summaries); the heads `2`, `3`, `7` and the subsection heads `4|a`, `4|b`, `4|c` got the source's number and name in front of their titles. Root index and structure Card `1|i` rewritten to the new top line.
- Source corrections: none needed; spot checks of Finding values (Table V growth rates 21.0/7.8, 11.2/5.2, 9.5/8.8, 8.9/8.6; worst-25-month returns −8.6%/−10.3%; betas 1.384/1.268) agree with the source.
- Gates: `check.mjs` prints the top line and "no fault" (no Card-count difference); `zt-check --tree lakonishok1994contrarian` prints "no fault"; `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5397, named in `cited/plan.json`), not `book.zh.md`. With a 62-line `map.json` (`D:\zt-digest\_post\econ40\cited\lakonishok1994contrarian\`), 120 `另见` Links in 34 Cited Cards were retargeted from the old group Cards to the note that holds each passage, 0 kept, 0 lines without a line number. No place line lacked a `另见` Link (`addlink.mjs plan`: 0 lines). Gates afterwards: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree` "no fault".

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (taken by the main session before this stage).
- Head: `lakonishok1994contrarian/3|e` (formal; the only formal model of the book). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\lakonishok1994contrarian-3_e.mjs`. Writes through `lockrun.mjs` (lock tag ill-B2).
- Figures: 5 (Model Card with 3 parts; setting `3|e|a`; assumptions `3|e|a|b`, `3|e|a|c`; criterion `3|e|a|d`). The Model Card's third part is a formal axis chart of $r-g=\rho C(+1)/P$ at the paper's Table V numbers ($\hat\rho$ 0.175 and 0.140; $C/P$ 0.080 and 0.279; $D/P$ 0.014 and 0.039). The assumption charts are 示意 (`ticks: [[0,'0']]`). No digest chart was present before this pass.
- 直觉: 0 written. The existing 直觉 sections on `3|e|a`, `3|e|a|b`, `3|e|a|c` and the 定义 part `3|e|a|1|c` were read and kept: they are correct and complete.
- Gates: `zt-check --model 3|e --charts`: 5 charts in 15 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark clean. `qa-box.mjs --key`: the five new charts are clean. One older non-kit chart at `6|b|a|4|b|a` (empirical model `6|b`, outside this stage) shows 2 `line-through-text` faults and 3 `svg-only` lint faults. It was left as it is. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" (advice lines only). `check-premises.mjs`: none used before their card. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Digest charts redrawn with the kit (2026-12-26).** The hand-made digest chart of `lakonishok1994contrarian/6|b|a|4|b|a` (HTML-wrapped svg, flagged `svg-only` and other lint or geometry faults in `qa/bad.txt`) was rebuilt with the chart kit of zt-model-illustrate (module `D:\zt-digest\_post\econ40\redraw-R2\mods\lakonishok1994contrarian.mjs`, previewed with 0 faults in light and dark) and written under the econ40 write lock (tag `redraw-R2`). Only the ```chart fence changed in each Card. The year-by-year bar chart is a kit plot with outlined bars on numeric d3 axes; the 22 values are the 1-Year column of Panel 2 of the paper's year table (book.zh.md), with the R/D marks of the source figure. Gates: `qa-box.mjs --key lakonishok1994contrarian`: 6 charts, 0 faults, every redrawn Card a kit chart with no lint. `term-link -Step relink` and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree lakonishok1994contrarian`: "no fault".

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `3\|e` | formal | `3\|e\|c` | 4 | 1 |
| `3\|f` | empirical | `3\|f\|c` | 1 | 4 |
| `4\|c\|b` | empirical | `4\|c\|b\|c` | 1 | 3 |
| `5\|c` | empirical | `5\|c\|c` | 2 | 2 |
| `6\|b` | empirical | `6\|b\|c` | 1 | 4 |

30 cards in all. Gate: `explain-model.mjs check` 6 models, 30 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|f|a|4|c`, `3|f|a|4|e`, `3|f|a|5|c`, `3|f|a|5|e`, `3|f|a|5|f`, `3|f|a|6|b` and the Model Card `3|f` result table: the estimand is a value-minus-glamour difference but 值 gave the value portfolio's level. 值 now gives the difference with its two terms: B/M 0.105 (0.198 − 0.093, Table I Panel A AR); E/P 0.076 (0.190 − 0.114, Panel C) and GS 0.068 (0.195 − 0.127, Panel D); (C/P, GS) 0.107 (0.221 − 0.114, Table II Panel A); high-B/M low-GS minus high-GS 0.044 (0.212 − 0.168, Table II Panel C); (B/M, C/P) 0.100 (0.203 − 0.103, Table II Panel E; the column locator now reads 第 9 列减第 1 列 instead of 第 7 列, which held the (3,1) cell 0.189); large-firm (C/P, GS) SAAR 0.087 (0.048 − (−0.039), Table III Panel A).
- **Corrected:** `6|b|a|6|b` and the Model Card `6|b` result table: 值 gave the value portfolio's beta 1.322 while the title states the difference; it now reads 0.073 (1.322 − 1.249), and the locator 「表 VIII 3」 now reads 表 VIII Panel 2 (Panel 3 is the B/M sort).
- **Corrected:** `5|c`: the Link to `6|b` was explained as 「该卡展开戈登公式的隐含增速写法」; `6|b` is the risk test of section 五 (the Gordon formula is `3|e`, already linked on the line above). The reason now reads 「该卡检验价值策略是否风险更高（第五节）」; the Link target is unchanged.
- **Corrected:** standard errors filled in 2 cards: `4|c|b|a|4|c` (Table IV prints a t statistic, −2.200, under the GS coefficient) and `6|b|a|5|e` (Table VII Panel 2A prints t = 2.485 beside the 0.050 difference) now say the table gives the t statistic; the `6|b` result table cell adds the t statistic. The other 'not given' cards (`3|f|a|4|c`, `4|e`, `5|c`, `5|e`, `5|f`, `6|b`, `5|c|a|4|b`, `5|c|a|5|a`, `5|c|a|5|b`, `5|c|a|5|c`, `6|b|a|6|b`) rest on Tables I–III, V and VIII, which print portfolio means, betas and standard deviations with no standard error or t statistic: left as they are.
