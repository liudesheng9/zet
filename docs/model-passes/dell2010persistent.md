# Model passes: `dell2010persistent`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|c` | concept | `1\|c\|b` | 0 | 1 |
| `2\|e\|a` | empirical | `2\|e\|a\|c` | 0 | 3 |
| `3\|d\|a` | empirical | `3\|d\|a\|f` | 1 | 5 |
| `4\|b\|a` | empirical | `4\|b\|a\|c` | 0 | 5 |
| `4\|c\|a` | empirical | `4\|c\|a\|c` | 1 | 3 |
| `4\|c\|b` | empirical | `4\|c\|b\|c` | 1 | 4 |
| `4\|d\|a` | empirical | `4\|d\|a\|c` | 1 | 4 |

36 cards in all. Gate: `explain-model.mjs check` 7 models, 36 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|b|a|a|1` (title, also in `4|b|a`): said the mita lowered land inequality; the 1994 land Gini is higher in mita districts (Table VI, column 5).
- **Corrected:** `4|b|a`: said more dispersed tenure raises public goods and market participation; secure large landowners do (Section 4).
- **Corrected:** `4|d|a|a|1`: called the mita a system of large landowners; it restricted them, which is why outcomes should be worse (Section 4).
- **Corrected:** `3|d|a|a|6|e`, and `6|ao` (not logged): the consumption effect is always significant only in the relatively parsimonious specifications (Section 3.3, Table III).
- **Corrected:** `4|c|b|a|2|a`: said no variable differs at the boundary; slope differs, and tribute shares differ a little in the 100 and 75 km samples (Section 3.2, Table I).
- **Corrected:** `3|d|a|a|3|b|e`: the dependent variable is log household consumption, not equivalent consumption (Table IV note, column 6). The share of children in household members follows the table note; the card now adds that the text says the ratio of children to adults.
- **Corrected:** `4|b|a|a|5`: said the land policy of 1573 favoured mita districts; now no landed elite existed in 1573 and later land sales were almost all in non-mita districts (Section 4.1).
