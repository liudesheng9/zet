# Post-Digest Model Passes Report: `laporta1998law`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:31 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=125, same_true=0, synced_terms=0 / 51 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3`. Work files: `D:\zt-digest\_post\econ20\laporta1998law\` (`c1.json`, `b1.ops`, `leads.json`, `edits.json`).

Source divisions (`book.zh.md`): 摘要, I. 问题概述, II. 国家、法系与法律规则 (国家, 法系, 法律规则, 若干概念问题), III. 股东权利, IV. 债权人权利, V. 法律执行, VI. 所有权, VII. 结论. Tables 1 to 8 are printed inside their sections. No appendix.

Final top line (323 Cards before, 326 now; the three new Cards are the leads of §II, §IV and §VI):

| Card | Division | Cards |
|---|---|---|
| `/1` | I. 问题概述, with 摘要 `/1\|c`, the concept model `/1\|d` and the structure Card `/1\|f` | 13 |
| `/2` | II. 国家、法系与法律规则: 国家 `/2\|a`, 法系 `/2\|b`, 法律规则 `/2\|c`, 若干概念问题 `/2\|d`, model `/2\|e` | 67 |
| `/3` | III. 股东权利 | 20 |
| `/4` | IV. 债权人权利 | 7 |
| `/5` | V. 法律执行, with model `/5\|b` | 50 |
| `/6` | VI. 所有权, with model `/6\|b` | 43 |
| `/7` | VII. 结论 | 2 |
| `/8` | 术语表 | 71 |
| `/9` | 参考文献 | 52 |

Crossers (old digest groups):

- Group 1 held 摘要, §I and §II. The 摘要 and §I chain stayed under `/1`. The §II chain was cut into its four subsections under a new §II Card, and the Tables 1–4 model went with them.
- Group 2 held §III and §IV. Its head became the §III lead. The §IV chain went under a new §IV Card. The 12 §III Findings went beside the notes that report them (Table 2, Table 3 and the one-share-one-vote and antidirector-rights notes).
- Group 3 held §V, §VI and §VII. Its head became the §V lead, with the nine §V Findings beside the Table 5 and Table 6 notes. The §VI chain, its model and its Finding went under a new §VI Card. The first §VII note became the §VII top Card, with the second as its Side branch.
- Table 1 is printed in the part of the text headed 若干概念问题, but the text cites it in 法律规则. The two Table 1 notes stay in the 法律规则 chain.

Models after the move: `/1|d` (concept, level 1; old `1|d`), `/2|e` (empirical, level 3; old `1|e`), `/5|b` (empirical, level 3; old `3|b`), `/6|b` (empirical, level 3; old `3|c`). Each is a Side branch of its section Card.

Leads: rewrite `/1` (§I), `/3` (§III), `/5` (§V), the structure Card `/1|f`, and the root index. New summary Cards `/2` (§II, with 小节索引), `/4` (§IV) and `/6` (§VI). Titles with the source label: `/2|a`, `/2|b`, `/2|c`, `/2|d`, `/7`.

Source corrections: none. A spot check of the §III, §V and §VI numbers against the source found no contradiction.

Gates: `check.mjs` prints only "323 Cards before, 326 now". `zt-check --tree laporta1998law`: "no fault". `term-link -Step relink`: 3 Cards changed, 37 Links added. The `-PlanOnly` run gives `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

Later fix (same day): the source lines of the 22 Findings linked the old group Cards. They now link the Literature Card, for example `来源：[[laporta1998law]] §III`. The gates were run again after this fix.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/laporta1998law/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 75 place lines in 32 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. 41 place lines carry no 另见 Link and were left as they are. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

**Cited Links added (2026-12-22).** 41 place lines in 21 Cited Cards had no 另见 Link. Each now ends with `另见 [[laporta1998law/…]]` to the Card that holds the cited passage, taken from the same line-to-Card map as the retargeting. One map line was corrected first: the conceptual-issues text that continues after Table 1 (lines 229–231) maps to 2|d, not to the table Card. Backup `D:\zt\backups\zt-before-econ20-citedadd-20261222.sqlite3`. Gates: `zt-check --tree` no fault; term-link -PlanOnly cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|e` | empirical | `2\|e\|d` | 1 | 4 |
| `5\|b` | empirical | `5\|b\|c` | 1 | 4 |
| `6\|b` | empirical | `6\|b\|e` | 1 | 4 |

20 cards in all. Gate: `explain-model.mjs check` 4 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `1|d|a`: 设定卡没有式子；它界定的权利、参与者与外生法系由直觉卡推理链条第 1 步读出。
- `2|e|a|2|a`: 变体规格只把因变量换成表 2 其余八列，式子与基准相同，读法见基准规格的解读卡。
- `2|e|a|2|b`: 变体规格只把分组换成收入三组，式子与基准相同；收入分组的结果由第 2 章估计卡解读。
- `2|e|a|2|c`: 变体规格只把因变量换成表 4 债权人指标，式子与基准相同；结果由第 3 章估计卡解读。
- `5|b|a|2|a`: 变体规格把三个大陆法虚拟变量合成一个，读法与基准回归相同，基准回归的解读卡已说明。
- `5|b|a|2|b`: 变体规格是不控制收入的组均值差，式子与成文权利模型的基准规格相同，结果由第 1 章估计卡解读。
- `5|b|a|2|c`: 变体规格只把 OLS 换成上限截尾 Tobit，原书未报告结果，没有可解读的估计。
- `6|b|a|2|a`: 变体规格在基准式上加入七项保护指标，加入后的变化由第 2 章法国法系系数的解读卡说明。
- `6|b|a|2|b`: 变体规格是不控制变量的组均值差，式子与成文权利模型的基准规格相同，结果由第 1 章估计卡解读。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|e|a|3|e`: the value line read .71 (the Sample average of column 3, Shares Not Blocked before Meeting) and the source line named a garbled table column. It now reads .22 from Table 2, column 1 (One Share-One Vote), Sample average row, and the note about the misread column is removed. Title, lead and the chapter and Model Card lines already said .22.
- **Corrected:** `2|e|a|5|d`: the value read 1.04 with no star (the column-2 t statistic). It now reads 2.65 with one star (1 percent level), from Table 4, column 1 (No Automatic Stay on Assets), Common vs. civil law row. The note about the misread column is removed.
- **Corrected:** `2|e|a|5|e`: the value read 3.61 with one star (the column-5 Creditor Rights t statistic). It now reads 1.04 with no star, from Table 4, column 2 (Secured Creditors First Paid), Common vs. civil law row. The note about the misread column is removed. A check of all 35 estimate cards against Tables 2-5, 7 and 8 found no other misread column.
- **Left as it is:** standard errors, 35 cards (`2|e|a|3|b`-`3|l`, `2|e|a|4|b`-`4|e`, `2|e|a|5|b`-`5|i`, `5|b|a|3|b`-`3|g`, `6|b|a|3|b`-`3|f`, `6|b|a|4|j`). Tables 2, 3, 4, 5 and 7 print only group means and t statistics of mean-difference tests, with no standard errors. Where a card's value is itself that t statistic, nothing more is printed. `6|b|a|4|j` is an adjusted R-squared from Table 8, which has no standard error.
- **Left as it is:** stale number `2|e|a|5|h` ('第 11 章'): it names Chapter 11 of the US bankruptcy code (paper section IV), not a chapter of the model, so it is correct.
