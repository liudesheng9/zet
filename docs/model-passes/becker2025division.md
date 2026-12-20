# Model passes: `becker2025division`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|g\|f` | empirical | `2\|g\|f\|c` | 0 | 5 |
| `3\|a` | formal | `3\|a\|b` | 36 | 8 |
| `6\|g` | empirical | `6\|g\|c` | 1 | 4 |

57 cards in all. Gate: `explain-model.mjs check` 3 models, 57 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `6|g|a|4|k`: called v a plant demand shock; v is the log plant-specific part of the fixed operating cost, which the card says now (Sections 3.2 and 4.1).
- **Corrected:** `6|g|a|4|n`: said the high ρ_uz makes productive plants export more often. z enters (34c) with a minus sign, so productivity and export fixed cost nearly cancel; computed from Table 2 without the truncation, corr(u, u−z) is about -0.10. The line under 对应 changed from support to contrast. Claude's card below it already agreed and is unchanged.
- **Corrected:** `6|g|a|4|o`: the same two errors for ρ_vz: v is the operating fixed cost, and its relation to exporting is weakly positive (about 0.13 from Table 2), not negative.
- **Corrected:** `6|g|a|4|m` (not logged): described u and v as two components of productivity; now high augmented productivity goes with low operating fixed cost (Table 2, ρ_uv = -0.975).
- **Corrected:** `3|a|a|h|b`: title and lead said the advertising cost falls with the employment rate; it rises, w^s B(1-u)^ε with ε > 0 (Section S2.1).
- **Corrected:** `3|a|a|13|c|a|4`: said a fall in the trade cost raises the home share; it raises t and lowers the home share because Γ < 0 (Section S3).
- **Corrected:** `3|a|a|10|a`: read the fall of o in u as a fall of wage dispersion; o is the log of dispersion times the task range, inversely proportional to average efficiency (Section 6, Eq. (34b)).
- **Corrected:** `3|a|a|13|a|a`: φ̃ is factor productivity, not augmented productivity, and the factor (1+τ^{1-σ})^{ξ/γ} holds only the finer division of labor; the revenue ratio t holds both parts (Section S3, Eq. (24)).
- **The paper's own statement, note added:** `3|a|a|12|b`, `3|a|a|12|b|a|1`, `11|a|a|8`: the no-quit condition B > (π/2)^{1+ε} needs η > 0 when the wage floor must fall in n. Recomputed: the derivative has the sign of η(2-π); at η = -1 and νn+1 = 1 the floor is 0.467w, below 2w/π = 0.637w. `3|a|a|12` and `3|a|a|12|b|a` name η > 0 now (Section S2.1).
- **Left as it is:** `6|g`, chapter 6: it names the chapter of the book (reason: correct as written).
