# Post-Digest Model Passes Report: `franco2006spinouts`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | Stages 1–3 hygiene resolved (`franco2006spinouts/3|a` clean) |
| Step 7b Stage 4a Import | `clean` | rounds=0 |
| Step 7c Stage 4b Explain | `skipped` | parts=0 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 6 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 8 top cards (6 sections + 2 tail lists), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `franco2006spinouts/3|a`: 9/9 charts (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`franco2006spinouts`)

### Source divisions
`book.zh.md` has 6 top-level sections and no subsections:
1. `1. 引言` (§1)
2. `2. 硬盘驱动器产业简史` (§2)
3. `3. 理论模型` (§3)
4. `4. 数值模拟` (§4)
5. `5. 硬盘驱动器产业的实证检验` (§5)
6. `6. 结论` (§6)

### Final top line
- `1`: 引言 (§1; includes Structure Card `1|d`)
- `2`: 硬盘驱动器产业简史 (§2)
- `3`: 理论模型 (§3; holds formal Model Card `3|a` `<§3–§4>` whole where it starts)
- `4`: 数值模拟 (§4; receives `5|b|b` -> `4|b|5`)
- `5`: 硬盘驱动器产业的实证检验 (§5; holds empirical Model Card `5|a`, rewritten to cover §5 only)
- `6`: 结论 (§6; former `5|b|8` as head, `5|b|9` as Side branch `6|a`)
- `7`: 术语表 (`[term 23]`)
- `8`: 参考文献 (`[cited 27]`)

### Crossers settled & whole units
- Split §6 (`5|b|8..9`) out of §5's Direct chain onto top card `6` + `6|a`, and rewrote `5` to speak exclusively for §5.
- Moved `5|b|b` (Figures 5–8, §4 simulation figures typeset on §5 PDF pages) to `4|b|5` (`after 4|b|4`).
- Kept formal Model Card `3|a` (44 cards) and empirical Model Card `5|a` (44 cards) whole at their original addresses; updated root index and Structure Card `1|d`.
- Calls that could go the other way: `5|b|b` placed in §4 by content rather than §5 by physical page layout; §6 kept directly on `5|b|8` (`6` + `6|a`) without a synthetic wrapper.

## Stage 7: model illustrate (`franco2006spinouts/3|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\franco2006spinouts-3_a.mjs`
- **Head**: `franco2006spinouts/3|a` (formal model: employee imitation, spin-outs, Pareto-optimal competitive equilibrium, and 3-tier 20-period simulation)
- **Coverage**: 9 targets written (`3|a` with 3 `part()` subcharts + all 8 owned `设定`/`假设` cards `3|a|a`, `3|a|a|b`, `3|a|a|c`, `3|a|a|c|a`, `3|a|a|c|a|a`, `3|a|a|e`, `3|a|a|f`, `3|a|a|f|a` each with figure + 3-line `**直觉**`; 0 chapter `定义` parts).
- **Verification**: `apply.mjs --write` (`written 9, errors 0`), `verify.mjs --model franco2006spinouts/3|a` (`9 chart(s) in 44 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), `term-link -PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|a` | formal | `3\|a\|c` | 4 | 9 |
| `5\|a` | empirical | `5\|a\|d` | 2 | 4 |

21 cards in all. Gate: `explain-model.mjs check` 2 models, 21 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|a|a|3|b`: the artifact address of Figure 2 had lost nine characters; it now has the full 64-character address of book.zh.md, the same as in `4|b|2`.
- **Corrected:** `3|a|a|5|b|a`: the second dependency cited Figure 4 but linked to the card of Figures 1-3. The line is deleted; the line above it already cites Figure 4 with the right link.
- **Corrected:** `3|a|a|4` and its line in `3|a` (not logged, same cause as `3|a|a|4|b`): they said that average profit rises under both definitions. Figure 7 (without R&D) peaks in period 2 and then falls; the chapter card now says so and attributes the claim to the paper.
- **The paper's own statement, note added:** `5|a|a|4|b`, `5|a|a|4|c`, `5|a|a|5|b`, `5|a|a|5|c`: the probabilities are printed in Section 5, but they do not follow from the probit coefficients. The changes need index steps of 0.31, 0.25, 0.32 and 0.14; the coefficients give 0.56, 0.49, 0.50 and 0.27. A logistic function reproduces the printed values closely.
- **The paper's own statement, note added:** `5|a|a|6|a`: Table 8 prints sigma .70*** (.41) in column 8(b). The ratio is 1.7, too small for three stars; the other standard errors are about .2, so .41 is probably a misprint.
- **The paper's own statement, note added:** `3|a|a|c|a|a`: the paper states psi = F(j|f)G(L) without a limit on j. For j = f the term 1 - G(L) must be added, or the probabilities do not sum to 1 and axiom (ii) fails.
- **The paper's own statement, note added:** `3|a|a|3|c`: Section 4 says that net entry peaks near period 10. By the readings of Figure 2 the share that runs firms rises fastest in periods 2 and 3 and levels off near period 10.
- **The paper's own statement, note added:** `4|b|3`: Section 4 says that both profit series rise. The note gives the Figure 7 readings (about 0.41, then about 0.28).
- **Left as it is:** `3|a|a|4|b`: the card already attributes the claim of two rising series to the paper and states the fall in Figure 7.
- **Left as it is:** `3|a|a|b`: the paper assumes that some agents always work outside the industry. The figure readings for period 1 (about 32% and 68%) leave nobody outside, but they are approximate, so this cannot be decided.
