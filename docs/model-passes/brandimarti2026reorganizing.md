# Model passes: `brandimarti2026reorganizing`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `4\|b\|e` | empirical | `4\|b\|e\|d` | 1 | 5 |
| `5\|e` | formal | `5\|e\|a` | 0 | 0 |
| `5\|f` | formal | `5\|f\|a` | 0 | 0 |
| `6\|b\|g` | empirical | `6\|b\|g\|d` | 1 | 5 |
| `6\|c\|e` | empirical | `6\|c\|e\|d` | 0 | 6 |
| `6\|e\|f` | empirical | `6\|e\|f\|d` | 1 | 4 |
| `7\|c\|f` | empirical | `7\|c\|f\|c` | 1 | 4 |
| `13\|a\|a` | formal | `13\|a\|a\|b` | 34 | 9 |

79 cards in all. Gate: `explain-model.mjs check` 8 models, 79 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass except one: `5|e` and `5|f` now link `13|a|a|a|5|f` (the exact condition in the full model), so get_model counts that card as a loose part of both (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|b|e`: 0.265 and 0.133 are the main effects for low-tenure workers in city branches (Table A.3, Panel A), not average effects.
- **Corrected:** `4|b|e|a|4|b|a`, `11|a|1`: the statement that more employees explain the smaller rise per worker is not in the paper; it came from a machine description of the figure. Table A.4 shows no significant change of hires or exits. The rise per worker is about 70% of the total rise by the figure's own values (0.20 against 0.27 to 0.29), not one half; `11|e` is corrected too.
- **Corrected:** `6|b|g|a|5|c`, `6|b|g|a|2|d`, the list line in `6|b|g`: in Panel B of Table A.1 the early group is larger and more urban (8.488 against 7.210 workers, 0.899 against 0.801).
- **Corrected:** `6|b|g|a|6`: the re-estimated columns are total trades and trades without SME loans, not SME trades (Table A.2).
- **Corrected:** `6|c|e|a|6|i`, `6|c|e|a|6|i|a`: the values were those of Figure A.8; they are now those of Figure A.7.
- **Corrected:** `5|e`, `5|f`: coaching raises the other complex work only under a condition, now stated: demand is slack, or χ is small or the cost saving on that work is at least that on SME loans ((A.15), Corollary A.6). The figure label says so too.
- **Corrected:** `13|a|a|a|3|e`: the analytical responses are always ordered opposite to routine effort; ε>1 reverses both orderings, and routine effort itself falls only above the release threshold (Corollaries A.2(ii), A.3(ii)).
- **Corrected:** `13|a|a|a|3|g|a`: only the release threshold falls with γ_A; the depletion threshold is always 1.
- **Corrected:** `13|a|a|a|5|c|a|1`, `13|a|a|a|5|c|a|3`: the doses need not be interior, and the end points of the superdifferential were reversed.
- **Corrected:** `13|a|a|a|5|f|a`, `13|a|a|a|5|g|a`: at χ=0 the condition is strict only if coaching lowers that cost (note 34); the bound for SME loans has c̄_S in the denominator, not c̄_O.
- **Corrected:** `13|a|a|a|6|b`, `13|a|a|a|6|b|a|1`: −η is an upper bound, not a lower bound.
- **Corrected:** `13|a|a|a|6|b|a`: at Δp_S/2=ω_S the gain is zero; it is largest at Δp_S=ω_S (§B.6).
- **Corrected:** `13|a|a|a|6|d|a|2`, `13|a|a|a|a`: (1752) is not an equation number, and the row of κ had the wrong meaning and the wrong card; κ is the lower bound of the slope in m, first used in `13|a|a|a|6|c|a`.
- **The paper's own statement, note added:** `7|c|f|a|4|a`: Table 3 prints 27,436,788 and 1,646,207 for complex loans; 821 × 20,633 is 16,939,693, and 6% of it 1,016,382. The printed figures stay. The logged remark that the "2% of complex loans" in the text also fits Table 1 badly is not in the note.
- **The paper's own statement, note added:** `6|e|f|a|d`: note 18 and the caption of Figure 10 give different pre-intervention means of training hours.
- **The paper's own statement, note added:** `3|c|3`: §3.2 says early branches are smaller and less urban for both interventions; Table A.1 supports this for the technology rollout only.
- **Left as it is:** `6|b|g|a|5|a` (logged as a stale assumption number): the card tests assumptions 1 and 2, and the numbers are right.
