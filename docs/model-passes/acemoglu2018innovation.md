# Post-Digest Model Passes Report: `acemoglu2018innovation`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | Stages 1–3 structural & hygiene resolved (`2\|a` formal & `3\|a` empirical clean) |
| Step 7b Stage 4a Import | `clean` | rounds=0 |
| Step 7c Stage 4b Explain | `skipped` | parts=0 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 19 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 9 top cards (引言 + §§I–VI + 2 tail lists; 3 `demote` leads `2`/`5`/`6`, `433 -> 436`), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `acemoglu2018innovation/2\|a`: 24 charts / 26 targets (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`acemoglu2018innovation`)

- **Source divisions (`book.zh.md`)**: 引言, §§I–VI, 术语表, 参考文献.
- **Final top line**: `1` 引言 (`1|d` Structure Card), `2` §I 理论模型 (`2|a` formal model [122 cards] preserved whole via `first`, `2|b`–`2|d` §I.A–I), `3` §II 参数估计与定量分析 (`3|a` empirical model moved whole from `5|a`), `4` §III 实证与定量结果, `5` §IV 政策实验与配置效率 (`5|a`–`5|b`), `6` §V 稳健性检验 (`6|a`–`6|c`), `7` §VI 结论, `8` 术语表 (49), `9` 参考文献 (62).
- **Moves & leads**: 5 batch ops (`8726` rewrites, `294` renamed) + 3 `demote` summary leads (`2`, `5`, `6`); updated root index and Structure Card `1|d`; 0 non-model crossers.
- **Calls that could go the other way**: Formal model `2|a` kept as `first` under `2` rather than inside `2|b`; §§II–III kept their already-complete top leads without rewriting.

## Stage 7: model illustrate (`acemoglu2018innovation/2|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\acemoglu2018innovation-2_a.mjs`
- **Head**: `acemoglu2018innovation/2|a` (异质性企业创新、内生退出、政策实验与扩展理论模型，§I、§IV、§V.D–§V.G)
- **Coverage**: 26 targets written (`2|a` with 3 `part()` subcharts + all 13 owned `设定` cards + all 10 owned `假设` cards with figures & 3-line `**直觉**` + 2 owned `定义` cards `2|a|a|c|a`, `2|a|a|7|a|b` with refreshed 3-line `**直觉**`; fixed 5 stale pre-fold chapter refs and canonicalized `退出阈值`).
- **Verification**: `apply.mjs --write` (`written 26, errors 0`), `verify.mjs --model acemoglu2018innovation/2|a` (`24 chart(s) in 122 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), post-Stage-7 `term-link relink` (`+22` links) & `-PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 32 | 11 |
| `3\|a` | empirical | `3\|a\|c` | 1 | 8 |

54 cards in all. Gate: `explain-model.mjs check` 2 models, 54 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a|g`: 记账恒等式：三种产品线份额之和为 1，读者一看即明；份额的含义与数值已在 2|a|a|4|a 与 2|a|a|g|b 的解读卡中说明
- `2|a|a|k|b`: 重述：技能劳动出清式 (22) 只多加一个类型，已在 2|a|a|g|b 的解读卡中说明；福利式 (24) 已在 2|a|a|7|a 的解读卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|a|a|10`, `2|a|a|10|b`, `2|a|a|10|b|b` (title): 45.7% was given as the share of skilled labour used in operations. Now it is the share of operating labour that is skilled (§V.D; in Table 16 operations use 71.3% of skilled labour).
- **Corrected:** `2|a|a|f`: q̂ of a product line was called constant in steady state. Now it falls at rate g between innovations, and its distribution is constant (§I.F).
- **Corrected:** `2|a|a|g|a`: the lead normalized relative productivity; now it normalizes the expectation of q_0^(ε−1) (§I.I).
- **Corrected:** `2|a|a|9`: the later optimal policy was called a tax by firm type; now it is a uniform operation tax (§IV.E).
- **Corrected:** `2|a|a|8|d`, `2|a|a|8|d|b` (title): the entry subsidy was said to shorten the life of incumbent lines through entry. τ falls from 17.16 to 17.09 in Table 9, so displacement does not rise. Now the cards name skilled labour, wages and higher exit thresholds, and mark the wage channel as not in the paper (§IV.C gives no mechanism).
- **The paper's own statement, note added:** `2|a|a|f|d`: equations (15) and (16) have r on the left side. With V = QṼ and Q growing at g, the exact rate is r − g. Equation (17) has the same convention; its card has no separate note.
- **The paper's own statement, note added:** `2|a|a|9|a|a`: the text says that row 4 of Table 11 keeps the entry rate at the baseline, but the row prints 0.94 and the baseline is 0.51 (checked in the PDF).
