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
