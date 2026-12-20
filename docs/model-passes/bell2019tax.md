# Post-Digest Model Passes Report: `bell2019tax`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | Stages 1–3 hygiene resolved (`bell2019tax/5|a` clean) |
| Step 7b Stage 4a Import | `clean` | rounds=0 |
| Step 7c Stage 4b Explain | `ok` | parts=7 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 3 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 9 top cards (摘要 + §§1–5 + 附录 + 2 tail lists), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `bell2019tax/5|a`: 12/12 charts (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`bell2019tax`)

### Source divisions (`book.zh.md`)
`摘要`, `1. 引言`, `2. 相关文献` (§2.1–2.2), `3. 关于发明人职业轨迹的经验证据` (§3.1–3.2), `4. 发明人职业选择模型` (§4.1–4.4), `5. 结论`, `附录：推导与证明`, plus `术语表` and `参考文献`.

### Final top line
- `1` 摘要 (`1|d` Structure Card), `2` §1 引言, `3` §2 相关文献 (`3|a` §2.1, `3|b` §2.2), `4` §3 经验证据 (`4|a` empirical model [38] whole, `4|b`–`4|j` §3.1–3.2), `5` §4 职业选择模型 (`5|a` formal model [55] whole, `5|b`–`5|e` §4.1–4.4), `6` §5 结论, `7` 附录, `8` 术语表 (23), `9` 参考文献 (51).

### Crossers settled & calls that could go the other way
- Moved §2.2 (`4|b`) under `3`, split §3.1/§3.2 under `4` in source order, and united §4.4 (old `6`) under `5` as `5|e` while keeping both Model Cards (`4|a`, `5|a`) whole at their home addresses; updated root index and Structure Card `1|d`.
- Calls that could go the other way: kept all 7 Finding Cards under `4` as direct Side children alongside `4|a`; kept old `6` as rewritten §4.4 subsection lead `5|e` to avoid card deletion.

## Stage 7: model illustrate (`bell2019tax/5|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\bell2019tax-5_a.mjs`
- **Head**: `bell2019tax/5|a` (发明人职业选择模型：创新接触、收益偏度与减税政策效果及解析证明)
- **Coverage**: 12 targets written (`5|a` with 3 `part()` subcharts + all 7 owned `设定`/`假设` cards + 1 owned `定义` card `5|a|a|d|a` + 3 owned `解概念`/`判据` cards `5|a|a|d`, `5|a|a|e|b`, `5|a|a|f|a`, each with figure + 3-line `**直觉**`).
- **Verification**: `apply.mjs --write` (`written 12, errors 0`), `verify.mjs --model bell2019tax/5|a` (`12 chart(s) in 55 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), post-Stage-7 `term-link relink` (`+1` link) & `-PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `4\|a` | empirical | `4\|a\|c` | 1 | 6 |
| `5\|a` | formal | `5\|a\|c` | 11 | 3 |

23 cards in all. Gate: `explain-model.mjs check` 2 models, 23 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `5|a|a|6|b`: 只把 (A.1)–(A.3) 代回命题 2 与推论 1 作证明，没有新的式子；内容已在 5|a|a|3|a、5|a|a|3|b 与 5|a|a|4|a 的解读卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|a|a|5|c`, `4|a|a|5|c|a`: the rate at age 60 was 0.034, which is the point for age 61. It is now about 0.045, read from Figure 2(c), and agrees with the 66% fall from 0.131.
- **The paper's own statement, note added:** `5|a|a|2|e`: 70.5% and 9.4% are in Section 4.3 and note 14. With the listed calibration, equation (5) gives about 81.5% for both values of theta, and the constant elasticity of (A.8) gives about 21.8% at theta = 1. Neither number can be reproduced.
- **The paper's own statement, note added:** `5|a|a|d`: for theta > 1 utility is negative, so the printed entry condition would let unexposed agents enter. The note gives the meaning of the text: lambda = 1 and V^I > V^Ibar.
