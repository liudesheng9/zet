# Model passes: `liu2026managing`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `4\|a` | formal | `4\|a\|b` | 4 | 2 |
| `4\|b\|a` | empirical | `4\|b\|a\|c` | 2 | 10 |
| `5\|g\|a\|1` | empirical | `5\|g\|a\|1\|c` | 1 | 4 |
| `6\|a\|a` | empirical | `6\|a\|a\|d` | 1 | 4 |
| `12\|b\|a` | formal | `12\|b\|a\|b` | 2 | 0 |
| `12\|d\|a` | empirical | `12\|d\|a\|d` | 1 | 4 |

41 cards in all. Gate: `explain-model.mjs check` 6 models, 41 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `6|a|a|a|2`: restates equation (10), explained at liu2026managing/12|b|a|a|1|a

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `6|a|a|a|4|c`, `6|a|a|a|4|c|a`, `6|a|a|a|4`, `12|a`, `12|a|d`, `12|b|a|5`: a slope of 0.68 was called close to 1 and the two rankings almost the same. They now say 'highly correlated', as the paper does (Appendix E.1).
- **Corrected:** `6|a|a|a|4|d`: the slope below 1 was used as evidence that quality value added varies less. The evidence is now the standard deviations, 0.11 against 0.20 (Appendix E.1).
- **The paper's own statement, note added:** `6|a|a|a|6|d`: the text says that embeddings add about 18 percentage points. Figure E4 shows 9.02 + 8.68, so about 18 is the total, not the increase.
- **Corrected:** `5|g|a|1`: the table said that Table G1 gives no uncertainty. It now has the standard errors 1.584 (p = 0.305) and 0.165 (p = 0.210).
- **Corrected:** `4|b|a|a|4|b` and the glossary card `15|cj`: 0.564 was given as the one joint p-value of Figure 6. It belongs to the toxicity panel; positivity has 0.435 and constructiveness 0.116. Read from the PDF page.
- **Left as it is:** `12|d|a` and `12|d|a|a|1|a`: '第 6 章' names section 6 of the paper, not a chapter of the model.
