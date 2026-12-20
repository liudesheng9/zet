# Model passes: `acemoglu2007equilibrium`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 17 | 9 |

27 cards in all. Gate: `explain-model.mjs check` 1 models, 27 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|a|a|6|a` and the chapter card `2|a|a|6`: they said that the technology ratio always moves toward the abundant factor. By (26), (σ−1)/(1+σδ) is negative for σ<1. They now say that the bias of technology is always toward the abundant factor, with the two cases of σ (Section 3, equations 26 and 27).
- **Corrected:** `2|a|a|6|a|a|4`: the title promised (26) but the body derived (27), the same as the next card, and cited the wrong steps for (30) and (31). The body now solves (30) with (31) for (26). `2|a|a|6|a|a|5`: the opening said 'from (27) to (27)'; it now says 'from (26) and (31) to (27)'.
- **Corrected:** `2|a|a|4|a`: the markup was said to raise factor prices. Recomputed from the demand for the intermediate: against pricing at cost it lowers both the output of the intermediate and the factor price. The technology choice is unchanged (Section 2.3).
- **Corrected:** `2|a|a|8|a`, `2|a|a|8|a|a|1`, the list in `2|a`, and `8|ae|1`: '非负半定' (positive semidefinite) stood where Theorem 4 says 'not negative semidefinite'. They now say 负半定失效 / 是否负半定 (Section 5, Theorem 4).
- **The paper's own statement, note added:** `2|a|a|8|c`: Theorem 5(i) prints C²₋[Θ], although G is defined on Z×Θ and the proof uses C²₋[Z×Θ]. Checked in the PDF.
