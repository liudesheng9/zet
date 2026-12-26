# Post-Digest Model Passes Report: `autor2013growth`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=4, same_true=0, synced_terms=0 / 18 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work files: `D:\zt-digest\_post\econ40\autor2013growth\` (`b.mjs`, `b1.json`, `b2.json`, `srcfix-0.json`, `srcfix-1.json`, `leads.json`, `fill.mjs`).

Source divisions: abstract and 引言, 一、模型 (A 社会计划者问题, B 渐近劳动力配置, C 渐近工资不平等, D 封闭经济模型小结, E 空间均衡, F 经验含义), 二、数据来源与度量 (A, B), 三、主要结果 (A, B, C), 四、结论, 附录 (A 度量劳动供给与收入, B 通勤区匹配, C 时间一致的职业分类, D 任务匹配), 参考文献.

Final top line (431 Cards before, 431 now: no new Card, no demote):

| Card | Division | Cards |
|---|---|---|
| `/1` | 引言, with the abstract `/1\|c`, the models `/1\|d` and `/1\|e`, and the structure Card `/1\|u` | 61 |
| `/2` | 一、模型 (preamble `/2\|a`, A `/2\|c` to F `/2\|h`) | 51 |
| `/3` | 二、数据来源与度量 (A `/3\|a`, B `/3\|b`) | 64 |
| `/4` | 三、主要结果 (preamble `/4\|a`, A `/4\|b`, B `/4\|c`, C `/4\|d`) | 62 |
| `/5` | 四、结论 | 5 |
| `/6` | 附录 (A `/6\|a`, B `/6\|b`, C `/6\|c`, D `/6\|d`) | 26 |
| `/7` | 术语表 | 98 |
| `/8` | 参考文献 | 64 |

Crossers (old group numbers):

- Group 1 held the introduction, the opening of section 一 and 一.A. The 一 and 一.A notes and the formal model went to Card 2.
- Group 2 held 一.B to 一.E. Its head became the 一、模型 Card. Its chain was cut at the subsection borders.
- Group 3 held 一.F and 二. The 一.F chain went to Card 2, and footnote 20 (一.E) went beside the 一.E note. The head became the 二 Card.
- Group 5 held 三.C, 四 and appendices A–B. The 三.C chain went to Card 4. The head became the 结论 Card. The appendix A and B notes went to Card 6.
- Group 6 held appendices C and D. Its head became the appendix Card.
- Every Finding went beside the note that reports it (each note's 印证 line names it). The Table 1 Findings stand beside the Table 1 note `/1|c|3|b`.

Calls that could go the other way: the source has one "附录" heading with parts A–D, so it is one top Card with four subsections, not four lettered top Cards. The empirical model `/3|c` starts in 二.A and runs through 三 and the appendix; it is filed under 二. The models `/1|d` (baseline) and `/1|e` (figure 2 decomposition) start in the introduction and stay there.

Models after the move: `/1|d` (concept), `/1|e` (empirical), `/2|b` (formal, old `1|f`), `/3|c` (empirical, old `3|b`).

Leads, all by rewrite: `/1` to `/6`, the structure Card `/1|u`, and the root index. `/2`, `/3`, `/4` and `/6` have a `小节索引`.

Corrections: the 来源 Links of 62 Findings named the old group Card; they now name the paper. No number or sign in a non-model Card was found to contradict the source.

Gates: `check.mjs` reports no fault (431 Cards before and now). `zt-check --tree` says "no fault". `term-link` relink and plan: `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5289). `map.json` (built by `cited\mkmap2.mjs` from `cited\autor2013growth\spec.json`) maps every section and subsection, the title-page note, and each footnote that has its own Card, and returns to the subsection after each footnote block. 152 place lines retargeted, 19 already right, 0 without a line number, in 58 Cards. Place lines without a `另见` Link: 7 (D. 将任务匹配至职业, 4 Cards), each now links `/6|d`. Gates afterwards: relink and plan `complete` true, `cards_changed` 0, `cards_refused` 0; `zt-check --tree` "no fault".

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Head: `autor2013growth/2|b` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\autor2013growth-2_b.mjs`. Writes went through `lockrun.mjs` (tag `ill-D1`).

Figures: 9. The Model Card has three parts: the order of the model with each side's problem; the causal structure (computer price, technology, consumption elasticity and routine skill through capital and the routine aggregate to service labour and the two wage ratios); the comparative statics, a plot of the asymptotic allocation of (11) in the plane of $\sigma$ and $\beta$, computed from the boundary $\beta=\mu\sigma/(\sigma-1)$ with $\mu$ on a slider, and panels of the changes each chapter studies. Setting Cards: `|a` (production structure and the routine isoquant of (1), slider $\mu$), `|a|b` (exponential skill density with the threshold $w_m/w_r$, slider), `|a|c` (price path (4), slider $\delta$), `|a|d` (CES indifference curve of (5), slider $\sigma_c$), `|a|e` (table of what assumption 1 fixes and rules out), `|a|f` (structure of the planner's problem and the routine supply $g(L_m)$), `|a|g` (number line of $\beta_j$ and a table of what crosses regions), `|a|g|a` (regional aggregator (15), slider $\nu$).

直觉: 7 setting Cards rewritten (`|a`, `|a|b`, `|a|c`, `|a|d`, `|a|e`, `|a|g`, `|a|g|a`). The digest's sections carried "（补：书中未写）" notes, and `|a|g` had a Link inside 直觉; both are gone. No 定义 part in this model.

Gates: `zt-check --model --charts`: "9 chart(s) in 28 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key`: 0 of 9 charts faulty. Term-link relink: 4 Cards, 8 Links added; plan: `complete` true, `cards_changed` 0, `cards_refused` 0. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" (balance advice on `|a` and `|a|b` and three assumption advice lines, all in text this pass did not change). A rerun of `apply.mjs` prints `same` for all 9 Cards.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `1\|e` | empirical | `1\|e\|d` | 1 | 3 |
| `2\|b` | formal | `2\|b\|c` | 10 | 1 |
| `3\|c` | empirical | `3\|c\|e` | 2 | 4 |

26 cards in all. Gate: `explain-model.mjs check` 4 models, 26 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `1|e|a|4|b`: the card listed 11.9 as the standard error of the 30% growth in the service-occupation share; 11.9 is the growth per ten years printed in parentheses in Table 1, column 1980-2005 ("Percent growth/(growth per 10 yrs)"). The 标准误 line now says the table gives no standard error and that 11.9 is the growth per ten years; the Model Card `1|e` result table now reads 未给出标准误 instead of 标准误 11.9.
- **Corrected:** `3|c|a|5|j`: the 估计 section gave 0.105 (0.032), which is Table 5 Panel A OLS column (1); it now gives the baseline 2SLS value of Panel B column (1), 0.192 (0.035), and the 量级 paragraph about the misaligned row now states the 2SLS value and names 0.105 (0.032) as the same column's OLS estimate. The Model Card `3|c` result table row is corrected to 0.192 / 0.035.
- **Corrected:** `3|c|a|5|k`: the 估计 section gave 0.111 (0.034), which is Table 5 Panel A OLS column (7); it now gives the full-control 2SLS value of Panel B column (7), 0.149 (0.056), and the 量级 paragraph names 0.111 (0.034) as the same column's OLS. The Model Card `3|c` result table row is corrected to 0.149 / 0.056.
- **Left as it is:** scan2 ratio list: no entry has |value/se| below 1; the other twelve listed standard errors (`3|c|a|4|e`, `3|c|a|5|d`, `5|e`, `5|i`, `6|c`-`6|e`, `7|d`, `7|f`, `7|g`) match the parenthesised standard errors of Tables 3-7 and none is a t statistic, p-value, standard deviation or mean.
