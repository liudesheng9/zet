# Post-Digest Model Passes Report: `debondt1985overreact`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 8 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before this stage).
- Source divisions (`D:\zt-digest\debondt1985overreact\book.zh.md`): 摘要 and an untitled 引言; I. 过度反应假说：实证检验 (A. 检验程序：细节, B. 讨论); II. 过度反应假说：实证结果 (A. 主要发现, B. 对其他实证研究的启示); III. 结论. No appendix; the source prints no reference list (the Cited list stays as the tail).
- Final top line (Cards in each branch): `1` 引言 (13), `2` I. 实证检验 (68, with the empirical model), `3` II. 实证结果 (27), `4` III. 结论 (1), `5` 术语表 (42), `6` 参考文献 (29). 180 Cards before, 181 after (one demote).
- Crossers: group 1 held the 引言, §I and §I.A in one Direct chain (`1|c`–`1|c|8`). It was cut at the §I boundary: `1|c`–`1|c|4` stay under 引言, `1|c|5`→`1|c|6` became the §I opening chain, `1|c|7`→`1|c|8` became §I.A. Group 2 held §I.B, §II.A, §II.B and §III in one chain (`2|a`–`2|a|10`). §I.B (`2|a`) moved to §I. §II.A and §II.B became Side branches of the §II lead. The §III Card became its own top Card. The group-2 lead holds mostly §II text, so it became the §II lead.
- Findings: the 16 Finding Cards appended at `2|b`–`2|q` now stand beside the note that reports them: main result (`3|b`), Table I (`3|b|2`), betas (`3|b|4`), Figure 3 (`3|b|6`).
- Models: `1|d` (concept, 5 Cards) stays under 引言. `1|e` (empirical, 59 Cards) is now `2|b|b`, a Side branch of the §I.A head where its data and design start. Neither model was edited.
- Leads: §I demote (new summary `2`, old head `2|a`); 引言 (`1`), §II (`3`) rewrite; §III (`4`) retitled "III. 结论：…". Root index and structure Card `1|f` rewritten to the new top line.
- Source corrections: none needed; the Finding values checked against Table I and §II.A agree with the source.
- Gates: `check.mjs` shows only "180 Cards before, 181 now" (the demote); `zt-check --tree debondt1985overreact` prints "no fault"; `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|b\|b` | empirical | `2\|b\|b\|d` | 1 | 5 |

9 cards in all. Gate: `explain-model.mjs check` 2 models, 9 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `1|d|a`: 设定卡不含显示式；投资者与信息环境已在直觉卡与机制解读中说明
- `2|b|b|a|3|a`: 只改变构建期与组合宽度，不改变变异来源；结果在第 60 月差值的解读中并排说明
- `2|b|b|a|3|b`: 只改变构建期长度，结果在第 60 月差值的解读表中说明
- `2|b|b|a|3|c`: 只改变构建期长度，结果在第 60 月差值的解读表中说明
- `2|b|b|a|3|d`: 只放宽组合宽度，结果在第 60 月差值的解读表中说明
- `2|b|b|a|3|e`: 只放宽组合宽度，结果在第 60 月差值的解读表中说明
- `2|b|b|a|3|f`: 只缩短构建期，结果在第 60 月差值与一月效应的解读中说明
- `2|b|b|a|3|g`: 单月残差检验，数值在 36 月差值与一月效应的解读中说明
- `2|b|b|a|3|h`: 贝塔回归，结果在赢家与输家贝塔差的解读中说明
- `2|b|b|a|3|i`: 重叠期描述，不做检验，形态在一月效应的解读中说明
- `2|b|b|a|3|j`: 替代残差结果原书未附表，作用在假设 2 的解读中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** 14 estimate cards of the empirical model `2|b|b` (`2|b|b|a|4|c` … `6|j`) labelled the bracketed t statistics of Tables I and II (2.20, 3.29, 2.45, …) as 标准误. Each now reads `标准误：表中没有给出，括号内是t 统计量 <n>`; every value was found in brackets in the paper (script `work/tfix.mjs`).
