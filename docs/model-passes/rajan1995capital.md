# Post-Digest Model Passes Report: `rajan1995capital`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=4 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=3, same_true=0, synced_terms=0 / 24 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before this stage).
- Source divisions (`D:\zt-digest\rajan1995capital\book.zh.md`): 摘要 and an untitled 引言; I. 数据描述 (A. 数据); II. 杠杆率与融资的国际比较 (A. 资产负债表, B. 杠杆率的衡量指标, C. 针对会计差异调整杠杆率, D. 进一步的稳健性检验, E. 与先前文献结果的比较, F. 总体层面的融资流量, with Table IV printed before F); III. 制度差异与杠杆率 (preamble, A. 税收, B. 破产法, C. 银行导向型与市场导向型国家, D. 所有权与控制权); IV. 横截面证据 (preamble, A. 与杠杆率相关的因素, B. 美国的因素相关性, C. 国际数据中的横截面相关性, D. 这些因素背后是什么？ with D.1–D.4); V. 结论. No appendix.
- Final top line (Cards in each branch): `1` 引言 (6), `2` I. 数据描述 (40), `3` II. 杠杆率与融资的国际比较 (56), `4` III. 制度差异与杠杆率 (46), `5` IV. 横截面证据 (70), `6` V. 结论 (2), `7` 术语表 (113), `8` 参考文献 (63). 396 Cards before, 397 after (one demote).
- Crossers, all six digest groups: group 1 (摘要, §I.A, §II.A) was cut into 引言 (`1|c`→`1|c|1`), §I.A (`1|c|2`–`1|c|4`) and §II.A (`1|c|5`–`1|c|8`, now `3|a`…). Group 2 (§II.B–E) was cut into its four subsections; its Side Cards on footnote 9 and Table II went to §II.A. Group 3 (§II.F, §III preamble, §III.A): Table IV and §II.F went to §II; the §III preamble and §III.A stayed; the Table V Card went to the §III.A head. Group 4 (§III.B–D, §IV preamble, §IV.A): §III.B–D went to §III, the rest stayed under group 4's lead, now the §IV lead. Group 5 (§IV.B, §IV.C, §IV.D.1) and group 6 (§IV.D.2–4, §V): §IV.B and §IV.C went to §IV, §IV.D.1–4 became Side branches of group 5's lead (now the §IV.D lead), and the §V Card stayed under group 6's lead (now §V). Each old group lead became the lead of the division that holds most of its content: 1→引言, 2→§II, 3→§III, 4→§IV, 5→§IV.D, 6→§V.
- Findings: every Finding Card now stands beside the note that its 印证 line names (45 Cards). Their `来源` lines linked the old group Cards; they now link the root `[[rajan1995capital]]` with the section label, as every note does, so that no source line points at a wrong division.
- Models (none edited): `2|a|c` empirical (measurement, adjustments, flows; starts in §I.A), `3|b|c` concept (§II.B), `4|b|c` concept (Miller tax framework, §III.A), `4|b|1|b` empirical (tax-reform test, §III.A), `4|c|b` concept (three institutional channels, §III.B), `5|b|b` concept (four factors, §IV.A), `5|c|a` empirical (Tobit regressions, §IV.B).
- Leads: §I demote (new summary `2`, old §I.A head `2|a`); rewrite of 引言 `1`, §II `3`, §III `4`, §IV `5`, §IV.D `5|e`, §V `6`; root index and structure Card `1|l` rewritten.
- Source corrections: none; the numbers used in the leads (Table I shares, the 0.38→0.18 and 0.53→0.37 adjustments, 19% explained variance, the Table IX coefficients) were checked against the source.
- Gates: `check.mjs`: "396 Cards before, 397 now" only; `zt-check --tree rajan1995capital`: "no fault"; `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/rajan1995capital/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 151 place lines in 54 Cited Cards retargeted, 2 kept, 0 without a line number; Term Cards carry no such Links. The 2 kept lines (913, 915) already named 5|e, the §IV.D division that holds the passage. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a\|c` | empirical | `2\|a\|c\|c` | 1 | 5 |
| `3\|b\|c` | concept | `3\|b\|c\|b` | 0 | 1 |
| `4\|b\|1\|b` | empirical | `4\|b\|1\|b\|c` | 1 | 2 |
| `4\|b\|c` | concept | `4\|b\|c\|b` | 1 | 1 |
| `4\|c\|b` | concept | `4\|c\|b\|b` | 0 | 1 |
| `5\|b\|b` | concept | `5\|b\|b\|b` | 0 | 1 |
| `5\|c\|a` | empirical | `5\|c\|a\|c` | 1 | 4 |

26 cards in all. Gate: `explain-model.mjs check` 7 models, 26 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|a|c|a|4|b`: the estimate listed '标准误：0.72'; Table III panel A (book.zh.md:147) is headed Medians (Means), so 0.72 in Germany's '0.73 (0.72)' is the mean, and the table reports no standard errors. The line now reads '标准误：表中没有给出（括号内的 0.72 是均值）'. The same error in the Model Card `2|a|c` result table ('标准误 0.72') now reads '表中没有给出'.
- **Left as it is:** standard errors 'not given' in `2|a|c|a|3|b` (Table II balance-sheet shares, book.zh.md:115), `2|a|c|a|6|b` (Table IV external-financing composition, book.zh.md:265) and `4|b|1|b|a|4|d` (Table VI pre-tax dollar shares, book.zh.md:333): all three are descriptive tables that print neither standard errors nor t statistics.
