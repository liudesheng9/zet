# Model passes: `acemoglu2001colonial`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|c` | concept | `1\|c\|b` | 0 | 1 |
| `2\|a` | concept | `2\|a\|b` | 0 | 1 |
| `2\|d` | concept | `2\|d\|b` | 0 | 1 |
| `3\|d\|b` | empirical | `3\|d\|b\|c` | 1 | 4 |
| `5\|c\|a` | formal | `5\|c\|a\|c` | 2 | 1 |
| `5\|q\|a` | empirical | `5\|q\|a\|d` | 1 | 4 |
| `10\|a` | formal | `10\|a\|b` | 2 | 0 |

25 cards in all. Gate: `explain-model.mjs check` 7 models, 25 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `10|a|a|1|a|a|2`: the constant in (7) is printed as mu + phi pi; the derivation gives mu_1 + phi mu_0. The covariance and the bias formula do not change.
