# Post-Digest Model Passes Report: `guzman2020state`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | Stages 1–3 structural & hygiene resolved (`3\|a` formal, `4\|a` & `8\|b` empirical clean; concept `2\|a` skipped) |
| Step 7b Stage 4a Import | `clean` | rounds=0 |
| Step 7c Stage 4b Explain | `skipped` | parts=0 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 14 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 12 top cards (引言 + §§I–VIII + 附录 + 2 tail lists; 0 demotes), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `guzman2020state/3\|a`: 7/7 charts (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`guzman2020state`)

- **Source divisions (`book.zh.md`)**: 引言, §§I–VIII, 附录, 术语表, 参考文献.
- **Final top line**: `1` 引言 (`1|e` Structure Card), `2` §I 创业质量 (`2|a` concept model whole), `3` §II 创业质量与绩效的测度 (`3|a` intact formal model [19 cards], `3|b`–`3|e` §II.A–C), `4` §III 数据与创业质量估计 (`4|a` intact empirical model [128 cards], `4|f`–`4|i` §III.A–D), `5` §IV 美国创业现状, `6` §V REAI 趋势, `7` §VI 股权与就业成长对比, `8` §VII 经济周期 (`8|b` intact SVAR empirical model), `9` §VIII 结论, `10` 附录, `11` 术语表 (35), `12` 参考文献 (74).
- **Crossers settled & calls that could go the other way**: Nested §III.C (`5` -> `4|h`) and §III.D (`6|b..e` -> `4|i`) under `4` while keeping `6` -> `5` for §IV; lifted §II.A–C (`3|c`–`3|e`) as Side siblings without shifting `3|a`.

## Stage 7: model illustrate (`guzman2020state/3|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\guzman2020state-3_a.mjs`
- **Head**: `guzman2020state/3|a` (创业质量预测方程与 EQI、RECPI、REAI 三项指标的实证测度框架)
- **Coverage**: 7 targets written (`3|a` with 3 `part()` subcharts + all 2 owned `设定` + 3 owned `假设` cards + `3|a|a|f` `判据` replacing legacy unlinted SVG, each with figure & 3-line `**直觉**`; 0 owned `定义` parts).
- **Verification**: `apply.mjs --write` (`written 7, errors 0`), `verify.mjs --model guzman2020state/3|a` (`7 chart(s) in 19 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), `term-link -PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | concept | `2\|a\|b` | 0 | 1 |
| `3\|a` | formal | `3\|a\|c` | 4 | 1 |
| `4\|a` | empirical | `4\|a\|c` | 3 | 11 |
| `8\|b` | empirical | `8\|b\|c` | 1 | 3 |

28 cards in all. Gate: `explain-model.mjs check` 4 models, 28 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `3|a|a|b`: restates equations (1)-(4), each explained under its own 结果 card: 3|a|a|1|a, 3|a|a|2|a, 3|a|a|2|b, 3|a|a|2|c
- `2|a|a`: actors and information only; explained in the 直觉 card and the 机制 card
- `3|a|a`: actors and timing, no equation; explained in the 直觉 card
- `3|a|a|c`: no equation; explained in the cards of 3|a, 3|a|a|f and 3|a|a|2|a
- `3|a|a|d`: no equation; explained in the cards of 3|a, 3|a|a|f and 3|a|a|2|a
- `3|a|a|e`: no equation; explained in the cards of 3|a, 3|a|a|f and 3|a|a|2|a
- `4|a|a|3|a`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|b|a`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|b|b`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|b|c`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|b|d`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|b|e`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|c|a`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|c|b`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|c|c`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|c|d`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|d`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|d|a`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|d|b`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|d|c`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|d|d`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|e`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|e|a`: variant of an explained specification; its result is explained in the card of its chapter
- `4|a|a|3|e|b`: variant of an explained specification; its result is explained in the card of its chapter
- `8|b|a|3|a`: variant of equation (6) with another measure or lag; read in the cards of 8|b, 8|b|a|3 and 8|b|a|4|b
- `8|b|a|3|b`: variant of equation (6) with another measure or lag; read in the cards of 8|b, 8|b|a|3 and 8|b|a|4|b
- `8|b|a|3|b|a`: variant of equation (6) with another measure or lag; read in the cards of 8|b, 8|b|a|3 and 8|b|a|4|b
- `8|b|a|3|c`: variant of equation (6) with another measure or lag; read in the cards of 8|b, 8|b|a|3 and 8|b|a|4|b

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|a|a|8|b|a`: 假设 2, now 假设 8, the linked card.
- **Corrected:** `4|a|a|8|e`, `4|a|a|8|f`: 假设 1, now 假设 7, the linked card.
- **Corrected:** `4|a|a|9|c|a`: 假设 3, now 假设 9, the linked card.
- **Corrected:** `4|a|a|10|b|a`: 假设 4, now 假设 10, the linked card.
- **Corrected:** `4|a|a|13|k`: 假设 1, now 假设 15, the linked card.
- **Corrected:** `4|a|a|2|g`, `4|a|a|2|h`, `4|a|a|2|i`, `4|a|a|2|j`: old chapter numbers; now 第 5 and 6 章, 第 5 章, 第 6 章 and 第 7 章, as in the model.
- **Corrected:** `4|a|a|2|n`, `4|a|a|2|o`, `4|a|a|2|q`: old chapter numbers for the Table 4 results; now 第 8 章至第 10 章, and 第 8 章与第 10 章 for the last two.
- **Corrected:** `4|a|a|5`, `4|a|a|6`, `4|a|a|11`: the sentence on the next step named the wrong chapter; now 第 3 章, 第 4 章 and 第 9 章.
- **Corrected:** `4|a|a|4` (not logged, same cause): 下游第 5 组模型 is now 第 2 章与第 3 章, where the Logit models are.
- **The paper's own statement, note added:** `4|a|a|4|b`, `4|a|a|b`: the PDF prints 1998 to 2008 for the 13,406 growth firms (Section III). 13,406 / 18,764,856 = 0.0714%, the share for 1988-2008, so the first year is probably 1988.
- **The paper's own statement, note added:** `4|a|a|5|a`: the PDF itself prints 1.823 (0.542) for the e-commerce sector in Table 2, so this is not an OCR error. A rough recomputation from the sample frequencies gives a standard error of about 0.055, so 0.0542 is probable.
- **The paper's own statement, note added:** `4|a|a|9|c`: Section IV ranks nowcasted RECPI in 2014 third-highest; the conclusion calls the rate of expected successful start-ups second-highest. Both are in the PDF; the card now names both.
- **The paper's own statement, note added:** `8|b|a|3`: the text after equation (6) uses a rise of one percentage point, the discussion of Figure 6 uses a doubling of the growth rate. The note says that the coefficient of the logged variable reads as an elasticity.
- **Left as it is:** `3|a|a|e`: the paper excludes location-specific measures from the features (Section II) but has state fixed effects in the Logit (note 15). It does not say whether the state intercept enters predicted quality, so this cannot be decided.
