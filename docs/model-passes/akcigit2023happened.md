# Post-Digest Model Passes Report: `akcigit2023happened`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | zero_move_hygiene resolved (`akcigit2023happened/3\|b\|a` clean) |
| Step 7b Stage 4a Import | `clean` | rounds=0 |
| Step 7c Stage 4b Explain | `ok` | parts=5 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 12 top cards (§§I–X + 2 tail lists; +3 `demote` leads `4`/`6`/`9`, `349 -> 352`), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `akcigit2023happened/3\|b\|a`: 10/10 charts (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`akcigit2023happened`)

- **Source divisions (`book.zh.md`)**: §§I–X, 术语表, 参考文献.
- **Final top line**: `1` §I 引言 (`1|d` Structure Card), `2` §II 经验规律与文献综述, `3` §III 模型 (`3|b|a` intact formal model [58 cards] moved from `4|a`), `4` §IV 初始 BGP 校准 (`demote`), `5` §V 孤立考察各机制, `6` §VI 共同作用力的考察 (`demote`), `7` §VII 市场势力与福利, `8` §VIII 替代机制与稳健性, `9` §IX 关于知识扩散的新证据 (`demote`), `10` §X 结论, `11` 术语表 (53), `12` 参考文献 (125).
- **Crossers settled & calls that could go the other way**: Separated `13` (`§V.D`/`§VI`), moved `17|a|a` (fn 34) back to §VI.C (`6|d|b|2|a`), separated `22` (`§VIII.A.4` fn 42 + `§VIII.B` + `§IX.A`) cleanly across `8|d`, `8|e`, and `9|a`–`9|b`; flattened §VIII.A.1–4 alongside §VIII.B under `8` to avoid an empty wrapper.

## Stage 7: model illustrate (`akcigit2023happened/3|b|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\akcigit2023happened-3_b_a.mjs`
- **Head**: `akcigit2023happened/3|b|a` (内生企业动态模型：原语、动态一般均衡、平滑转型与反事实渠道分解)
- **Coverage**: 10 targets written (`3|b|a` with 3 `part()` subcharts + all 6 owned `设定` cards + all 3 owned `假设` cards, each with figure & 3-line `**直觉**`; 0 owned `定义` cards).
- **Verification**: `apply.mjs --write` (`written 10, errors 0`), `verify.mjs --model akcigit2023happened/3|b|a` (`10 chart(s) in 58 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), post-Stage-7 `term-link relink` (`+7` links) & `-PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b\|a` | formal | `3\|b\|a\|c` | 15 | 7 |

23 cards in all. Gate: `explain-model.mjs check` 1 models, 23 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `3|b|a|a|6|a`: its only equation is the exponential path of 3|b|a|a|d, explained there term by term, with both curvature limits derived and the weights computed

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `3|b|a|a|3|b`: (14) prints v_{m+1,t}; the first-order condition of (13) gives v_{−m+1,t}. Both checked on PDF p. 2079. The existing note now states the corrected subscript.
- **The paper's own statement, note added:** `3|b|a|a|3|a`: (11) has no term ½x̃₀(V₋₁−V₀). The text lets the entrant replace either incumbent with equal probability and lead by one step, so the surviving incumbent falls one step behind.
- **The paper's own statement, note added:** `3|b|a|a|c`: the paper writes log in the definition of μ. The relative productivity is λ^F(m), so the log must be to base λ; the natural log gives F(m) ln λ.
- **The paper's own statement, note added:** `3|b|a|a|b|b|a`: the paper sums f from 0 to m. With F(m)=m^ψ and f(m)=(m+1)^ψ−m^ψ in Section IV, the upper limit must be m−1.
- **Corrected:** `3|b|a|a|7|b`, its line in `3|b|a|a|7`, and the list and table of `3|b|a`: the title claimed the right direction and size for all seven untargeted moments. Table 5 supports the direction for seven and a close size for four; concentration, young-firm employment and the productivity gap differ by a factor of about two.
