# Post-Digest Model Passes Report: `kahneman1990experimental`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=18, same_true=12, synced_terms=0 / 18 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (taken by the main session before this stage).
- Source divisions (`D:\zt-digest\kahneman1990experimental\book.zh.md`): the title block with the abstract, then seven numbered sections without subsections: 一、引言; 二、重复市场实验; 三、对虚报行为的检验; 四、惜买与惜卖; 五、双边谈判与科斯定理; 六、物品间选择中的禀赋效应; 七、讨论. No appendix.
- Final top line (Cards in each branch): `1` 一 引言 (15, with the abstract `1|c`, a concept model and the structure Card `1|s`), `2` 二 重复市场实验 (66, with the empirical model of experiments 1–7), `3` 三 虚报检验 (2), `4` 四 惜买与惜卖 (10), `5` 五 双边谈判 (44, with the empirical model of experiment 8), `6` 六 物品间选择 (1), `7` 七 讨论 (16), `8` 术语表 (35), `9` 参考文献 (32). 222 Cards before and after.
- Crossers: group 1 held §一–§三 in one Direct chain (`1|c`–`1|c|14`). It was cut at the section boundaries: `1|c`–`1|c|6` stay under 引言; `1|c|7` became the §二 head (`2`) with `1|c|8`–`1|c|12`; `1|c|13` became the §三 head (`3`) with `1|c|14`. Group 2 held §四–§七 in one chain (`2|a`–`2|a|21`). §七 holds most of it (13 notes), so the group-2 lead became the §七 head (`7`) with `2|a|9`–`2|a|21`; `2|a`, `2|a|4` and `2|a|8` became the heads of §四, §五 and §六 with their chains.
- Findings: the 27 Finding Cards appended at `1|f`–`1|r` and `2|c`–`2|p` now stand beside the note each names in its "印证" line (experiment 1 `2|a`; experiments 2–4 `2|a|3`; seller/buyer gap `2|a|4`; experiments 6–7 `4|a`, `4|a|1`, `4|a|2`; experiment 8 `5|a`, `5|a|1`, `5|a|2`; footnote 6 `5|a|2|e`). Their source lines named the old group Card; each now names its own section head.
- Models: `1|d` (concept, 5 Cards) stays under 引言, where the hypothesis is stated. `1|e` (empirical, 46 Cards) is now `2|b` under §二, where experiment 1 starts. `2|b` (empirical, 30 Cards) is now `5|b` under §五. No model Card was edited.
- Leads: no division has subsections, so no demote. 一 引言 (`1`) and 七 讨论 (`7`) rewritten (they were digest group summaries); the heads `2`–`6` got the section number and name in front of their titles. Root index and structure Card `1|s` rewritten to the new top line.
- Source corrections: none needed; the Finding values checked against the source (.91, .31, 3 of 12.5, 7.12/3.12/2.87, 1 of 19, 7.00/3.50/2.00, 29 of 35, $3.14, .414, .296, 6 and 5 of 13) agree.
- Gates: `check.mjs` prints the top line and "no fault" (no Card-count difference); `zt-check --tree kahneman1990experimental` prints "no fault" (first run "changing read view" while siblings wrote; run again under the lock); `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5387, named in `cited/plan.json`), not `book.zh.md`. With a 43-line `map.json` (`D:\zt-digest\_post\econ40\cited\kahneman1990experimental\`), 88 `另见` Links in 31 Cited Cards were retargeted from the old group Cards to the note that holds each passage, 0 kept, 0 lines without a line number. No place line lacked a `另见` Link (`addlink.mjs plan`: 0 lines). Gates afterwards: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree` "no fault".

**Digest charts redrawn with the kit (2026-12-26).** The hand-made digest charts of `kahneman1990experimental/1|d|a|1`, `kahneman1990experimental/1|d|a|2` (HTML-wrapped svg, flagged `svg-only` and other lint or geometry faults in `qa/bad.txt`) were rebuilt with the chart kit of zt-model-illustrate (module `D:\zt-digest\_post\econ40\redraw-R2\mods\kahneman1990experimental.mjs`, previewed with 0 faults in light and dark) and written under the econ40 write lock (tag `redraw-R2`). Only the ```chart fence changed in each Card. The four-comparison matrix is a kit table with a kit chain for $WTA-WTP$ = 惜卖 + 惜买; the indifference curves are two schematic kit plots, one part each. Gates: `qa-box.mjs --key kahneman1990experimental`: 2 charts, 0 faults, every redrawn Card a kit chart with no lint. `term-link -Step relink` and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree kahneman1990experimental`: "no fault".

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|b` | empirical | `2\|b\|d` | 1 | 6 |
| `5\|b` | empirical | `5\|b\|d` | 1 | 4 |

16 cards in all. Gate: `explain-model.mjs check` 3 models, 16 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|b|a|7|a` (stale.json, assumption number): "均值比由假设 77 降至…" read as a reference to an assumption 77, but the 77 is the WTA/WTP mean ratio in the initial hypothetical survey answers of Brookshire and Coursey (1987). It now reads "均值比由最初假设性调查回答中的 77 降至首次可能约束拍卖 6.1" (book.zh.md line 170, end of Section II).
- **Left as it is:** standard errors in `2|b|a|4|d`, `2|b|a|5|e`, `2|b|a|5|f`, `2|b|a|5|g`, `2|b|a|5|h` (notgiven.json): Tables 2-4 print trade counts, prices and median ratios only, with no standard error and no t statistic, so "表中没有给出" is right.
