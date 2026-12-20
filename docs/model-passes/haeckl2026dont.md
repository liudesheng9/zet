# Model passes: `haeckl2026dont`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | concept | `2\|a\|b` | 0 | 1 |
| `4\|b\|a` | empirical | `4\|b\|a\|d` | 1 | 3 |
| `4\|c\|a` | empirical | `4\|c\|a\|d` | 1 | 4 |
| `4\|d\|a` | empirical | `4\|d\|a\|f` | 1 | 7 |
| `8\|a` | formal | `8\|a\|b` | 4 | 2 |
| `11\|c\|a` | concept | `11\|c\|a\|b` | 0 | 1 |

31 cards in all. Gate: `explain-model.mjs check` 6 models, 31 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|d|a|a|8|b|e`: N = 223 is now N = 87 (Table C.8, Panel C).
- **Corrected:** `4|d|a|a|8|b|f`: N = 223 is now N = 775 (Table C.8, Panel D).
- **Corrected:** `4|d|a|a|8|c|c`: N = 142 is now N = 87 (Table C.6, Panel C).
- **The paper's own statement, note added:** `4|d|a|a|d`: Tables C.6 and C.8 have 87 assistant managers (46 control, 41 treatment); Table C.1 has 85 who answered (46, 39).
- **The paper's own statement, note added:** `8|a|a|3|a` and `8|a|a|3|a|a`: the paper says that a higher perceived ρ raises the perceived marginal return. This holds perceived skill fixed. A higher ρ also raises perceived skill, and the paper gives no sign for B_ss or R_ss, so the conclusion needs marginal returns that do not fall fast.
