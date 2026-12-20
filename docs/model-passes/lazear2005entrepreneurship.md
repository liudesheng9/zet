# Post-Digest Model Passes Report: `lazear2005entrepreneurship`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | Stages 1–3 structural & hygiene resolved (`2\|a` formal & `3\|a` empirical clean) |
| Step 7b Stage 4a Import | `ok` | rounds=1 |
| Step 7c Stage 4b Explain | `ok` | parts=3 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 13 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 7 top cards (创业精神 + 模型 + 实证分析 + 结论 + 附录 + 2 tail lists; +1 `demote` on `3`), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `lazear2005entrepreneurship/2\|a`: 18/18 charts (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`lazear2005entrepreneurship`)

- **Source divisions (`book.zh.md`)**: 创业精神, 成为创业者选择的模型 (6 subsections), 实证分析 (7 subsections), 结论, 附录：潜在经济结构, 术语表, 参考文献.
- **Final top line**: `1` 创业精神 (`1|d` Structure Card), `2` 成为创业者选择的模型 (`2|a` intact formal model [83 cards], `2|b`–`2|g`), `3` 实证分析 (`demote`, `3|a` intact empirical model [135 cards] moved from `7|a`, `3|b`–`3|h`), `4` 结论 (`4`, `4|a`), `5` 附录：潜在经济结构, `6` 术语表 (22), `7` 参考文献 (20).
- **Crossers settled & calls that could go the other way**: Moved `7|b` (创新) to `2|g`; demoted `3` for 实证分析 with `3|a` empirical model placed `first`; split `14` (结论 + 附录) into `4` and `5`; nested 创业溢价 and 人力资本投资 as siblings under `2|f`.

## Stage 7: model illustrate (`lazear2005entrepreneurship/2|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\lazear2005entrepreneurship-2_a.mjs`
- **Head**: `lazear2005entrepreneurship/2|a` (创业选择统一理论模型：极值收入、比较静态、均衡 $\lambda$、人力资本投资与附录微基)
- **Coverage**: 18 targets written (`2|a` with 3 `part()` subcharts + all 15 owned `设定`/`假设` cards each with figure & refreshed 3-line `**直觉**` fixing stale chapter refs + clean `draw.mjs` `axes()` replacements for 2 legacy chapter charts `2|a|a|7|a|b` and `2|a|a|8|b|b` clearing both `axis-label` faults; 0 owned `定义` parts).
- **Verification**: `apply.mjs --write` (`written 18, errors 0`), `verify.mjs --model lazear2005entrepreneurship/2|a` (`18 chart(s) in 83 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), post-Stage-7 `term-link relink` (`+6` links) & `-PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 18 | 9 |
| `3\|a` | empirical | `3\|a\|c` | 2 | 14 |

45 cards in all. Gate: `explain-model.mjs check` 2 models, 45 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a|c`: 比较式 (1) 与式 (2) 的择业判据，内容就是条件 (3)，已由 2|a|a|d|b 的解读卡说明
- `2|a|a|d|d|b`: 沿用条件 (3)–(5) 的重述，已由 2|a|a|d|b 与 2|a|a|2|a 的解读卡说明
- `2|a|a|d|f`: 总供给等于式 (6) 乘以 N，已由 2|a|a|2|a 与 2|a|a|d|f|b 的解读卡说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|a|a|7|a` to `3|a|a|7|f`: the cards said that the table gives no standard error. Table 3, panel B prints them: .003, .005, .009, .011, .012, .022.
- **The paper's own statement, note added:** `2|a|a|d|d`: Section 4 calls rho the correlation of x1 and x2. With equal variances of x1 and nu the correlation is rho/sqrt(rho^2+(1-rho)^2), about 0.71 at rho = 0.5. The direction of the result is not affected.
- **The paper's own statement, note added:** `3|a|a|i`, `3|h|c`: Section 13 says about one fifth of a standard deviation. Table 2 gives (2.51 - 2.36)/1.13, about 0.13. The titles now attribute 0.2 to the paper.
- **The paper's own statement, note added:** `3|a|a|15|c`, `3|a|a|15|d`: Section 12 makes absolute statements about women. The MALE coefficients compare only the relative odds of men and women (0.60 and 1.78 times); the cards now attribute the statements and say this.
- **Left as it is:** `3|a|a|10|d`: Table 4 prints .0786 (.0060) for YRLEFT without a minus sign, and the text does not discuss the sign. The means in Table 2 make a lost minus sign possible, but the paper does not decide it.
