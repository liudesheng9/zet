# Model passes: `acemoglu2010labor`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|b` | 32 | 16 |

49 cards in all. Gate: `explain-model.mjs check` 1 models, 49 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a|f`: 它的唯一式子 F≡G−C 与 acemoglu2010labor/2|a|a|d|b 的净收益定义相同，已由 d|b 的解读卡（解读 净收益 F）逐项解释；其余内容是时点与假设 1 的复述。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|a|a|1|a`, `2|a|a|1`: the equilibrium technology read as if it did not vary with labour supply; now θ* does vary, and only its first-order effect on net output is zero (Section 2.1, before and at equation (5)).
- **Corrected:** `2|a|a|10|b|a`, `2|a|a|10|b|a|1`, `2|a|a|10|b|a|2`: the derivation started from Y_θ = 0; now the monopolist maximizes G − C, so G_θ = C' and the positive term is (2−α)C'S_L/L (Proposition 3, equation (13)). The first card has a new title and a new dependency Link to `2|a|a|3|a`, because the old premise was the error.
- **Corrected:** `2|a|a|11|a`, `2|a|a|11`, `2|a`: θ* read as independent of the exogenous parameters; now it is unique and independent of the knowledge stock and the fixed factor, and depends on the capital-labour ratio, ε and γ (Section 5.1).
- **Corrected:** `2|a|a|14`: the marginal product of labour read as never falling when labour rises; now weak bias covers only the technology response, which offsets part of the direct effect (appendix).
- **Corrected:** `2|a|a|9|a`, `2|a|a|9`: γ < 1 read as an effect of capital augmentation; now it means decreasing returns to L and K with T fixed (Section 4.2).
- **Corrected:** `2|a|a|15`: each oligopolist read as maximizing net output less its cost; now G less its own cost C_s (appendix, Proposition 4).
- **The paper's own statement, note added:** `2|a|a|6|b`, `2|a|a|6`, `2|a`, `3|d|c|b|1`: the paper says that net output falls when α is close to zero. By equation (14) with ΔG = 33/400 and ΔC = 93/800, the limit is +39/800, and the change is positive for every α.
- **The paper's own statement, note added:** `2|a|a|6|c`, `2|a|a|6|c|a|2`, `2|a|a|6`: condition (2) lacks C''. As α goes to 1 the exact condition is G_L(C''+|G_θθ|) < G_θ|G_Lθ|; Example 1 satisfies (2) always but fails the exact condition for L ≥ 1/8.
- **The paper's own statement, note added:** `2|a|a|7|b`, `2|a|a|7|d`: the paper says that the carbon tax obviously raises θ*. The tax also shrinks the machine market. In the counterexample the optimum falls from 0.50 to 0.44 (0.4449; the log has 0.45) as τ goes from 0 to 0.3.
- **The paper's own statement, note added:** `2|a|a|10|b`, `4|c|e`: the positive term is printed (2−α)C'S_L; from G_θ = C' and S_L = G_L L/((2−α)G) it is (2−α)C'S_L/L. The signs do not change.
- **The paper's own statement, note added:** `2|a|a|c|a`, `5|b|i`: the paper writes only γ < 0; for γ < −1 the first-order condition gives a minimum, so γ > −1 is also needed.
- **The paper's own statement, note added:** `2|a|a|13|c`, `2|a|a|13`, `2|a|a|13|c|a|2`, `5|d|c|a|1`: the paper says that technology is most advanced at w = 3. By θ* = 1 − L^(2/3), θ* is 0, −3 and −8 at L = 1, 8 and 27, so it is lowest there. The card's own argument, which had the same error, was rewritten.
