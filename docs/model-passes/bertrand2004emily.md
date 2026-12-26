# Post-Digest Model Passes Report: `bertrand2004emily`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 16 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work folder `D:\zt-digest\_post\econ40\bertrand2004emily\`.

**Source divisions** (`book.zh.md`): introduction with the abstract (no heading), I. 先前研究, II. 实验设计 (A. 构建简历库, B. 虚构求职者的身份, C. 回复招聘广告, D. 衡量回应, E. 实验的局限性), III. 结果 (A. 回电中是否存在种族差距, B. 简历质量回报, C. 求职者地址, D. 职位与雇主特征), IV. 解释 (A. 解读回电率, B. 潜在的混淆因素, C. 与现有理论的关系), V. 结论, then Table A1 (the names) printed at the end.

**Final top line** (Cards per branch): `1` 引言 (7, structure Card `1|e`) · `2` I. 先前研究 (6) · `3` II. 实验设计 (101, subsections `3|a` to `3|e`, empirical model `3|f`) · `4` III. 结果 (30, subsections `4|a`, `4|r`, `4|s`, `4|t`) · `5` IV. 解释 (36, subsections `5|a`, `5|o`, `5|p`; concept models `5|a|a`, `5|p|b`) · `6` V. 结论 (2) · `7` 术语表 (70) · `8` 参考文献 (34). 284 Cards before, 287 after (three new Cards: §I, §II, §V).

**Crossers.** Group 1 held the introduction, §I and §II. It kept the introduction at `1`. Its §I notes (`1|c|5..1|c|8`) went under a new §I Card. Its §II notes became five subsection branches of a new §II Card (`3|a` to `3|e`), with the experiment model `1|d` after them. Group 3 held §IV, §V and Table A1. It kept §IV at `5` and its chain was cut into the three subsections; model `3|b` (种族中性审查与人口基准比例规则, §IV.A) went under `5|a`, model `3|c` (歧视理论与字典序搜索, §IV.C) under `5|p`. The §V note went under a new §V Card. Group 2 (§III) was cut into its four subsections. Table 1, printed inside §II.D but discussed in §III.A, moved beside `4|a`. Table A1 (the names), printed at the end, moved beside the §II.B note on the names (`3|b|a`). The footnote Card for footnotes 28–29 (§II.E) moved from §III.A to `3|e|a`. The 29 findings moved beside the notes that report them. Subsection heads kept their old Side labels after the findings left (`4|r`, `4|s`, `4|t`, `5|o`, `5|p`): the labels are not consecutive, the order is the source's.

**Leads.** All `rewrite`: `1`, `4`, `5` (old group summaries) and the new `2`, `3`, `6`. `3`, `4` and `5` carry a 小节索引 of their subsections. The root index and the structure Card `1|e` were rewritten to the six divisions.

**Source corrections.** None needed.

**Gates.** `check.mjs`: top line as above, "284 Cards before, 287 now", no fault. `zt-check --tree bertrand2004emily`: no fault (under the lock). `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json` (scholar file 5313). Map: introduction→`1`, §I→`2`, §II→`3` with §II.A–E→`3|a`–`3|e`, §III→`4` with §III.A–D→`4|a`, `4|r`, `4|s`, `4|t`, §IV→`5` with §IV.A–C→`5|a`, `5|o`, `5|p`, §V→`6`. 34 place lines retargeted (all §I lines, from `1` to `2`), 18 already right, 0 without a line number, 13 Cards edited. 28 place lines had no `另见` Link and got one (20 to `5|p`, 4 to `5|o`, 2 to `4|a`, 2 to `5|a`), 13 Cards edited. Relink and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.
