# atkinson2015lectures: model passes and follow-ups

Owner: Xingtong Chen

The model passes of this book are recorded in `docs/model-merge-proposal.md` §17. This file holds later follow-ups.

## Follow-up: open items fixed (2026-11-21)

The owner asked for the open items to be solved. The work was done by hand on the live box through the zt tools, after the box backup `D:/zt/backups/zt-before-small-items-2026-11-21.sqlite3`.

**Income elasticity in Lecture 10 (the old open item "13|f").** The Cards have moved since the item was recorded. The Card is now `13|e|a|a|4` ("瑞士城市估计：收入弹性约为 1…"), and its Finding is `13|e|a|b` ("…收入弹性为 1.29"). The source (Lecture 10, the test of the median voter model, Scholar Archive files 100 and 101) states both values. The Pommerehne–Schneider equation has the coefficient 1.29 on $\log_e Y_m$, and Table 10–1 lists 1.29 as the income demand elasticity. The text then says that the coefficients "imply an income elasticity of around unity". No Card misstated a number, so no number was changed. The wording was made exact in three Cards: `13|e|a|a|4` now says that "约为 1" is the authors' summary of the coefficient 1.29; the Finding `13|e|a|b` says that the authors summarize its 1.29 estimate as an elasticity of about 1; and the model example `13|b|a|a|a|3|a|b` says that the income coefficient 1.29 is the income elasticity, which the authors call about 1.

**R13 on `19|b|a|a|a|d`.** The setting card "设定：固定收入的家庭、社会福利函数与公共品的预算约束" (model `19|b|a|a`) had 28 own sentences, and the limit is 24. R13 excludes only **直觉**, not **说明**. The card was therefore split by `zt-model-settings`. Four setting items moved to a new Side setting card, `19|b|a|a|a|d|b` "设定：政府信息完全、一次决策，家庭收入外生" (facet `设定：信息与时序`, aside). Those items are the static timing, the government's full information, the exogenous income, and the price normalization with its （补：书中未写） mark. The new card has a **起点** that rests on `|d`, a **设定** section and a three-line **直觉**. The Model Card's **结构** lists the new part. No formula was changed.

**Gates.** `19|b|a|a` and `13|b|a|a`: check-model self_sufficient true, check-network clean, check-premises none, check-settings clean, `imports.mjs check` exit 0. zt-check reports no R13 fault. The language advisories it still reports (R2, R3, R20, R21 on other parts of `19|b|a|a`; F2 and L1 on the Finding `13|e|a|b`) were not written by this pass. `list_broken_links` is empty, and the Term relink added 4 Links in 1 Card.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|c\|a\|a` | concept | `1\|c\|a\|a\|b` | 0 | 0 |
| `1\|e\|d\|a\|a` | concept | `1\|e\|d\|a\|a\|b` | 0 | 0 |
| `1\|g\|a` | concept | `1\|g\|a\|b` | 0 | 0 |
| `4\|b\|b\|a` | concept | `4\|b\|b\|a\|b` | 0 | 0 |
| `5\|a\|a` | concept | `5\|a\|a\|b` | 0 | 0 |
| `5\|a\|d\|a` | concept | `5\|a\|d\|a\|b` | 0 | 0 |
| `5\|b\|a\|a` | formal | `5\|b\|a\|a\|b` | 12 | 5 |
| `5\|f\|a` | formal | `5\|f\|a\|b` | 6 | 0 |
| `6\|a\|b\|a` | concept | `6\|a\|b\|a\|b` | 0 | 0 |
| `6\|b\|a\|a` | formal | `6\|b\|a\|a\|b` | 21 | 11 |
| `6\|c\|d\|a` | concept | `6\|c\|d\|a\|b` | 1 | 0 |
| `7\|a\|a` | formal | `7\|a\|a\|b` | 17 | 13 |
| `7\|d\|b\|a` | formal | `7\|d\|b\|a\|b` | 3 | 1 |
| `7\|d\|c\|a` | formal | `7\|d\|c\|a\|d` | 1 | 2 |
| `7\|f\|a` | formal | `7\|f\|a\|b` | 3 | 0 |
| `8\|a\|b\|a` | formal | `8\|a\|b\|a\|c` | 14 | 6 |
| `8\|b\|b\|b` | formal | `8\|b\|b\|b\|b` | 10 | 5 |
| `8\|d\|b\|a` | concept | `8\|d\|b\|a\|b` | 0 | 0 |
| `8\|d\|b\|b` | concept | `8\|d\|b\|b\|b` | 0 | 0 |
| `8\|d\|b\|c` | concept | `8\|d\|b\|c\|b` | 0 | 0 |
| `8\|d\|c\|a` | concept | `8\|d\|c\|a\|b` | 0 | 0 |
| `9\|a\|b\|a` | concept | `9\|a\|b\|a\|b` | 1 | 0 |
| `9\|b\|a\|a` | formal | `9\|b\|a\|a\|b` | 32 | 23 |
| `9\|e\|a\|a` | formal | `9\|e\|a\|a\|c` | 3 | 2 |
| `9\|h\|a\|a` | formal | `9\|h\|a\|a\|c` | 6 | 0 |
| `10\|c\|a\|a` | formal | `10\|c\|a\|a\|b` | 14 | 4 |
| `10\|d\|b` | formal | `10\|d\|b\|c` | 2 | 2 |
| `11\|b\|a\|a` | formal | `11\|b\|a\|a\|c` | 24 | 11 |
| `11\|d\|a\|a` | formal | `11\|d\|a\|a\|b` | 12 | 9 |
| `11\|e\|a\|a` | concept | `11\|e\|a\|a\|b` | 1 | 0 |
| `11\|e\|c\|a` | formal | `11\|e\|c\|a\|b` | 0 | 1 |
| `12\|a\|c\|a` | formal | `12\|a\|c\|a\|c` | 1 | 1 |
| `12\|a\|d\|a` | formal | `12\|a\|d\|a\|c` | 5 | 0 |
| `12\|b\|a\|a` | formal | `12\|b\|a\|a\|c` | 15 | 3 |
| `12\|d\|b\|b` | concept | `12\|d\|b\|b\|b` | 0 | 0 |
| `13\|b\|a\|a` | formal | `13\|b\|a\|a\|c` | 3 | 4 |
| `13\|b\|a\|b` | concept | `13\|b\|a\|b\|b` | 0 | 0 |
| `13\|b\|a\|c` | concept | `13\|b\|a\|c\|b` | 0 | 0 |
| `13\|b\|b\|a` | concept | `13\|b\|b\|a\|b` | 0 | 0 |
| `13\|c\|a\|a` | concept | `13\|c\|a\|a\|b` | 0 | 0 |
| `13\|c\|b\|a` | concept | `13\|c\|b\|a\|b` | 0 | 0 |
| `13\|c\|c\|a` | formal | `13\|c\|c\|a\|b` | 0 | 1 |
| `13\|d\|a` | concept | `13\|d\|a\|b` | 0 | 0 |
| `13\|d\|b` | concept | `13\|d\|b\|b` | 0 | 0 |
| `13\|d\|c` | concept | `13\|d\|c\|b` | 0 | 0 |
| `13\|e\|b\|a` | concept | `13\|e\|b\|a\|c` | 0 | 0 |
| `13\|e\|b\|b` | concept | `13\|e\|b\|b\|b` | 0 | 0 |
| `14\|b\|a` | formal | `14\|b\|a\|c` | 3 | 4 |
| `14\|c\|a\|a` | concept | `14\|c\|a\|a\|b` | 0 | 0 |
| `14\|c\|b\|a` | formal | `14\|c\|b\|a\|c` | 7 | 1 |
| `14\|c\|c\|b` | concept | `14\|c\|c\|b\|b` | 1 | 0 |
| `14\|c\|c\|c` | concept | `14\|c\|c\|c\|b` | 0 | 0 |
| `14\|d\|b\|a` | formal | `14\|d\|b\|a\|c` | 2 | 0 |
| `14\|e\|c\|a` | concept | `14\|e\|c\|a\|b` | 0 | 0 |
| `14\|e\|d\|a` | concept | `14\|e\|d\|a\|b` | 0 | 0 |
| `15\|b\|a\|a` | formal | `15\|b\|a\|a\|b` | 24 | 7 |
| `15\|e\|b\|a` | formal | `15\|e\|b\|a\|c` | 1 | 2 |
| `16\|a\|b\|a` | formal | `16\|a\|b\|a\|c` | 1 | 2 |
| `16\|b\|a\|a` | formal | `16\|b\|a\|a\|b` | 10 | 7 |
| `16\|c\|a\|a` | formal | `16\|c\|a\|a\|b` | 15 | 6 |
| `17\|c\|b\|a` | formal | `17\|c\|b\|a\|c` | 1 | 2 |
| `17\|d\|a\|a` | formal | `17\|d\|a\|a\|b` | 10 | 1 |
| `18\|a\|c\|a` | concept | `18\|a\|c\|a\|b` | 0 | 0 |
| `18\|b\|a\|a` | formal | `18\|b\|a\|a\|b` | 8 | 12 |
| `18\|d\|a` | formal | `18\|d\|a\|d` | 6 | 0 |
| `19\|a\|b\|a` | concept | `19\|a\|b\|a\|b` | 0 | 0 |
| `19\|b\|a\|a` | formal | `19\|b\|a\|a\|c` | 16 | 1 |
| `19\|d\|a\|a` | formal | `19\|d\|a\|a\|b` | 9 | 0 |
| `19\|d\|c\|a` | formal | `19\|d\|c\|a\|b` | 1 | 1 |
| `19\|e\|b` | formal | `19\|e\|b\|b` | 4 | 0 |
| `19\|e\|c` | formal | `19\|e\|c\|c` | 2 | 0 |
| `19\|f\|a\|a` | formal | `19\|f\|a\|a\|c` | 3 | 0 |
| `19\|f\|b\|a` | formal | `19\|f\|b\|a\|c` | 0 | 1 |
| `20\|a\|b` | concept | `20\|a\|b\|c` | 0 | 0 |
| `20\|b\|c\|a` | formal | `20\|b\|c\|a\|b` | 8 | 9 |
| `20\|b\|f\|a` | formal | `20\|b\|f\|a\|c` | 1 | 1 |
| `20\|d\|a\|a` | formal | `20\|d\|a\|a\|c` | 3 | 1 |
| `20\|d\|b\|a` | formal | `20\|d\|b\|a\|e` | 3 | 1 |
| `20\|d\|c\|a` | formal | `20\|d\|c\|a\|c` | 1 | 1 |
| `20\|d\|c\|b` | formal | `20\|d\|c\|b\|d` | 1 | 2 |
| `20\|e\|a\|a` | concept | `20\|e\|a\|a\|b` | 0 | 0 |
| `20\|e\|b\|a` | concept | `20\|e\|b\|a\|b` | 0 | 0 |
| `21\|c\|a\|a` | concept | `21\|c\|a\|a\|b` | 0 | 0 |
| `21\|c\|b\|a` | formal | `21\|c\|b\|a\|c` | 0 | 2 |
| `21\|d\|a\|a` | concept | `21\|d\|a\|a\|b` | 0 | 0 |
| `21\|d\|b\|a` | concept | `21\|d\|b\|a\|b` | 0 | 0 |

602 cards in all. Gate: `explain-model.mjs check` 86 models, 602 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `6|b|a|a|a|c`: 设定卡所示的式 (3-1) 就是 6|b|a|a|a|1|a 的一生预算约束，已在该结果的解读卡 (3-1) 中逐项解释；两种比例税怎样作用于它，由 6|b|a|a|a|2|a 的解读卡说明。
- `12|b|a|a|a|e`: 设定卡并列的两条差分方程已各有解读卡：(9-16) 在 12|b|a|a|a|1|b，(9-15) 在 12|b|a|a|a|2|a。本卡另外的内容是独立性与 s_2=a_2=0 两条简化，已在这两张卡和 3|d、3|e 的解读卡中说明。
- `15|b|a|a|a|3|b`: (12-39) 的解读卡写在推导卡 atkinson2015lectures/15|b|a|a|a|3|b|a|2 上，那里有同一条公式的完整形式
- `20|b|c|a|a|4|a|a`: 本定义卡重述 (17-7) 与 (17-3)：(17-7) 已在设定卡 20|b|c|a|a|c 下解读，(17-3) 已在 20|b|c|a|a|2|a 下解读。
- `20|b|c|a|a|d`: 本卡唯一的算式是重述的预算 (17-2)，已在设定卡 20|b|c|a|a 下解读；总人口固定为 2N* 的作用在 20|b|c|a|a|4|a 的解读卡中说明。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `5|b|a|a|a|5|a`, `5|b|a|a|a|5`: said the tax lowers the marginal utility of income; now the tax lowers the after-tax wage and raises that marginal utility, by more when the elasticity exceeds 1 (§2–2, (2–21) to (2–23)).
- **Corrected:** `5|b|a|a|a|4|b`, `5|b|a|a|a|4`, `5|b|c|c|b`, and the list and figure of `5|b|a|a`: said the order of the two taxes depends on the basis of comparison; now work is higher under the lump-sum tax on both bases, and with equal utility revenue is higher too. Four titles or list entries changed with it (§2–2, text after Fig. 2–4).
- **Corrected:** `5|b|a|a|a|6|a`, `5|b|a|a|a|6`, and the list of `5|b|a|a`: the titles said the distortion is larger; now it may be larger (§2–3, the likelihood that this distortion is large).
- **Corrected:** `5|f|a|a|4|b`: said the last term of (II-10) is positive; now the sign before it is plus, and its value is negative when leisure is normal (Note to Lecture 2; §2–2 after (2–4)).
- **Corrected:** `6|b|a|a|a|2|c`: said leaving inheritance out of the base makes the left side smaller than (3-3a) by I; now it is larger by tI (§3–2, (3–3a)).
- **Corrected:** `6|b|a|a|a|2|e`, `6|b|b|b|6`: said savings, the increase in wealth, equal A_{j+1}/(1+r). In the English that expression is the wealth at the end of the period, so this is a translation error, not the book's own slip as logged (§3–2, after (3–4')).
- **Corrected:** `6|b|a|a|a|4|d`: the reason asked only for a positive after-tax return; now it must exceed the growth rate (§3–2, after (3–19)).
- **Corrected:** `6|b|a|a|a|4|e`: said the two periods have the same price when r = n; now the private price 1/(1+r) equals the population weight 1/(1+n) (§3–2, (3–18) to (3–20)).
- **Corrected:** `6|b|a|a|a|6|a`: said the interest tax works only through the income term; now it has a substitution and an income effect, and C2−w2 sets the size of the second (§3–3, (3–21)).
- **Corrected:** `6|b|a|a|a|6|c`: wrote discount factor for δ, twice; now rate of time preference (§3–3, (3-11')).
- **Corrected:** `6|b|a|a|a|7|a`: called a lower return and a dearer insurance two opposite forces; they are one force. The opposite force is the need to save more to keep a minimum consumption when unemployed (§3–3, Precautionary Savings).
- **Corrected:** `6|b|a|a|a|a`: the row for ρ gave only the inflation rate but pointed to `6|b|a|a|a|3|d`, where ρ is the auxiliary power 1−1/σ; the row now gives both meanings (§3–2, (3–16)).
- **Corrected:** `7|a|a|a|6|a|a|1`: said the wealth effect is zero at a wealth elasticity of 1; now at 0, where the locus has slope 45° (§4–1, Fig. 4–2d; §4–3).
- **Corrected:** `7|a|a|a|5|c`, `7|a|a|a|5`, `7|c|a`: said the spread keeps the mean of the return; now it keeps the mean of utility (§4–3, before (4–18)).
- **Corrected:** `7|a|a|a|2`: said strong risk aversion also leads to the corner a = 0; now only an expected return below the safe return does (§4–1, (4–2b)).
- **Corrected:** `7|a|a|a|8|a`: presented the two utility functions as a complete list; now they are examples of special utility functions (§4–4, More Than One Risky Asset).
- **Corrected:** `7|d|c|a|a|1|a`: said tax changes who bears risk but not how much; now that holds only for the wealth tax, and the income tax raises the risky share and social risk-taking (§4–4, after (4–38)).
- **Corrected:** `7|d|c|a|a|2|a|a|1`: said the savings rate always rises with y; now it rises for ε < 1 and falls for ε > 1, where y < 0 (computed from the first-order condition after (4–39)).
- **Corrected:** `8|b|b|b|a|3|b|a`: said χ_u is the net flow from companies to persons and cannot be negative; now it counts shareholders only and is negative when only new shares are issued (§5–2, (5–10) and the text after Fig. 5–1).
- **Corrected:** `8|a|b|a|a|c`, `8|a|b|a|a|a`: took u* for the date of scrapping; now it is the date of valuation, and scrapping is where Ψ = 0 (§5–3, (5–18), (5–20)).
- **Corrected:** `8|a|b|a|a|3|a|a|2`: step 2 said the upper limit moves; now the lower limit (§5–3, (5–18)).
- **Corrected:** `8|a|b|a|a|7|a|a` (title too), `8|a|b|a|a|d|c`: misread the last two terms of (5–34); now the first is the after-tax cost of replacing wear and the second the saving on one unit of investment next period (§5–4, after (5–34)).
- **Corrected:** `8|a|b|a|a|8|b`: said the critics treat output as exogenous; now the estimates do and the critics object (§5–5).
- **Corrected:** `8|b|b|b|a|5`: took (5–15a) as the condition for all-equity firms; now its reverse at τ = t_p (§5–2, (5–15a)).
- **Corrected:** `8|b|b|b|a|4|a|a|2`: said a lower t_g always raises the present value; now the sum rises but the multiplier falls, and with equal dividends in every period the two cancel (computed from (5–14)).
- **Corrected:** `9|b|a|a|a|3|a`: the definition of σ_D lacked its minus sign (§6–2, (6–9)).
- **Corrected:** `9|b|a|a|a|9|b`: gave the sign of the coefficient as that of s_2−s_1; now s_1−s_2 (§6–5, after (6–42)).
- **Corrected:** `9|b|a|a|a|14|b`, `9|b|a|a|a|14|c`: said a higher w/r makes both sectors use labour in place of capital; now capital in place of labour, which lowers employment (§7–5, fifth item after (7–62)).
- **Corrected:** `9|b|a|a|a|13|c`: called the fall of the return and the rise of the gross return inconsistent; now they are two quantities, net r and gross rT_KX (§7–5, after (7–56)).
- **Corrected:** `9|b|a|a|a|6|d`: grouped the factor-tax subscripts by sector; now T_LX=T_LY=T_L and T_KX=T_KY=T_K (§6–4, Table 6–1).
- **Corrected:** `9|b|a|a|a|10|c`, `9|b|a|a|a|10`: said the functions are close to Cobb–Douglas; now they are Cobb–Douglas (§6–6).
- **The paper's own statement, note added:** `7|a|a|a|5|b`, `7|a|a|a|5|b|a|1`: differentiated (4–17) again: A_0 multiplies only the second term in the bracket. The sign does not change. PDF page 124 prints it outside.
- **The paper's own statement, note added:** `8|b|b|b|a|5|b`, `8|b|e|a|3`: the book cites (5–15a) for the all-equity policy; a positive arbitrage return needs the reverse inequality at τ = t_p (§5–2).
- **The paper's own statement, note added:** `9|b|a|a|a|11|c`: the two sides of (7–10) are equal only with θ_LYθ_KX in the second term; PDF page 200 prints θ_LYθ_KY.
- **The paper's own statement, note added:** `9|b|a|a|a|9|a`: spending on Y must be p_YY_i; PDF page 189 prints p_XY_i.
- **The paper's own statement, note added:** `9|b|a|a|a|7|e`: an untaxed factor has T = 1, as the same page says earlier; PDF page 182 prints T_ij = T_j = 0.
- **The paper's own statement, note added:** `9|b|a|a|a|e|e|a|1`: (7–61) should read c_LX X + c_LY Y = L^D < L^S; PDF page 217 prints a minus sign.
- **The paper's own statement, note added:** `9|b|a|a|a|12|a|1`: by (7–12) monopoly profit is m/(1+m)·p_XX; PDF page 203 prints m p_XX.
- **The paper's own statement, note added:** `9|b|a|a|a|5|b`: Fig. 6–2 has X/Y on the vertical axis. With θ*λ* > 0 supply slopes up and the statement holds at once. With θ*λ* < 0, D > 0 means the steeper curve is supply on these axes, and demand only with price on the vertical axis. `9|c|b|b|4` reports the same sentence as the authors' and was left without a note.
- **Left as it is:** `1|g|a`, `5|a|a`, `7|f|a|a`, `8|d|c|a` (stale.json): the chapter numbers are right. They belong to linked cards of other models, or to a chapter of Malinvaud (1972).
- **Corrected:** `10|c|a|a|a|2|a`, `10|c|a|a|a|2`, `10|c|a|a`, `10|c`, `10|c|a`: "more firms, smaller mark-up" was stated without a condition and the title tied it to a stronger taste for variety; now it holds for given ρ and c_X, as the book says, and the result card adds that the mark-up rises when ρ falls (§7-3, equations (7-21) and (7-24)).
- **Corrected:** `10|c|a|a|a|3|b|a|2`: γ/(n−γ) was said to rise with n; it falls with n, so the effect of more firms on the relative price weakens as n grows (§7-3).
- **Corrected:** `10|c|a|a|a|3|c|a`: the labels of the labour condition (7-25a) and the capital condition (7-25b) were exchanged in steps 1 and 5; now they match the book (§7-3).
- **Corrected:** `10|c|a|a|a|d`: the market-clearing conditions (7-49) for the intermediate good and (7-50) for labour were missing; added to the setting (§7-4). The symbol table now names this card as the place where X^m first appears.
- **Corrected:** `10|c|a|a|a|a`, `10|c|a|a|a|c|a`, `10|c|a|a|a|d`: wrong section numbers; the corporation tax is §7-3 and the manufacturing-retail model is §7-4.
- **Corrected:** `11|b|a|a|a|5|d`: the reason given was that less capital makes labour scarcer; now less capital makes capital scarcer, and for σ>1 its relative return rises by less than k falls, so the labour share rises (Lecture 8, balanced growth incidence).
- **Corrected:** `11|b|a|a|a|6|a`: the tax was said not to fall on capital at all; now it is fully shifted only when wages are not saved, otherwise capital bears a part (equations (8-22) and (8-24)).
- **Corrected:** `11|b|a|a|a|e|b|1`: incomes of the two classes were called savings; now they are incomes, of which the shares s_r and s_w are saved.
- **Corrected:** `11|d|a|a|a|3|c`: "elasticity of substitution and intertemporal elasticity both 1"; now σ_D and the wealth elasticity η of first-period consumption are both 1 (§8-4).
- **Corrected:** `11|d|a|a|a|4|a`, `11|d|a|a|a|4`: replacing the old generation's transfer by one to the young was said to have no effect on capital; now it raises saving by dT_2/(1+r) and acts on capital like the equivalent cut in debt. The chapter card said "tax on the young" where the book has a transfer to the young (§8-4).
- **Corrected:** `11|d|a|a|a|5|b`: "1+n alone overstates the fall of capital"; now the actual fall can be larger or smaller than one for one (§8-5, equation (8-62)).
- **Corrected:** `11|d|a|a|a|5|c|a`, `11|d|a|a|a|5|c`: the sign of the tax term ignored the minus sign before the bracket in (8-57′); now, with r>n, a positive bracket strengthens the fall of k. The neighbouring card now refers to the left side minus the right side of (8-62).
- **Corrected:** `11|d|a|a|a|e|b`, `11|d|a|a|a|5`, `11|d|a|a|a|a`, `11|d|a|a`, `11|e|b`: T_1 was called a tax and T_2 a transfer; both are lump-sum transfers (negative = tax) tied by dT_2 = ψdT_1. Titles, symbol table, Model Card lists and chart labels follow (§8-5).
- **Corrected:** `12|a|c|a|a|1|b|b`, `12|a|c|a`, `12|a|c|b|9`: "income tax base" was ambiguous; the book's English says "receipts base", that is W+M without interest, for which the equal present value is right. For a tax on current income W+M+rA the present values differ, and the card says so (§9-1).
- **Corrected:** `12|a|d|a|a|3|a`: the right side of (9-11) is the labour share over the capital share, and a larger capital share makes the condition easier, not harder (§9-1).
- **Corrected:** `12|b|a|a|a|5|b`: the dispersion falls when the retention rate T_e falls, not when it rises (equation (9-37)).
- **Corrected:** `12|b|a|a|a|5|b`: the substitution a_3T_e for a_3 was said to give (9-37) from (9-32) outright; now it is called similar, and the card names the one factor, (1−a_3)², that does not contain T_e.
- **Corrected:** `12|b|a|a|a|3|e|a|5`: V_N² was var[N]/(wN̄)²; now it is var[N]/N̄².
- **Corrected:** `12|b|a|a|a|3|c`: Z is upper triangular only after the order is changed to (var B, cov, var N); the card now says this and lists the diagonal in that order.
- **Corrected:** `12|d|b|b|a|2`: each person's marginal valuation was compared with marginal cost; now it is the sum of the valuations.
- **Corrected:** `13|b|a|c|a|2|a`: L was said to have the lowest rank score; H has it, and L wins the choice between L and M.
- **Corrected:** `13|b|a|b|a|2`: M was said to lose alternately to both ends; M loses to L and beats H.
- **Corrected:** `14|b|a|a|1|c|a|4`: M_ρ is strictly smaller, not larger, than the minimum utility.
- **Corrected:** `14|b|a|a|1|c|b`: the coordinates of Figure 11-1 were wrong and the chart drew the frontier from P to T; all nine points are read again （据图读数）, the chart and its curve are redrawn with the 45° line, and E is explained as the egalitarian point (PDF page 312). The curve between the points is drawn by eye.
- **Corrected:** `14|b|a|a|2|a|b`, `14|b|c|b|2`: the coordinates of Figure 11-2 were wrong and put R below the 45° line; now B(0.43, 0.86), R(0.53, 0.69), E(0.15, 0.15), with R above the line; text, chart and caption agree (PDF page 315).
- **Corrected:** `14|c|b|a|a|1|b|c` (found while checking the figures, not logged): the points of Figure 11-3 were read again, because E was off the 45° line (PDF page 319).
- **Corrected:** `14|c|b|a|a|1|b`: the concave part was explained by less labour, but labour is already zero there; now the reason is that each further unit of utility needs more and more consumption.
- **Corrected:** `14|c|a|a|a|3|a`: the card promised a proof that the book does not give; now it names the references the book gives, Arrow and Hahn (1971) and Malinvaud (1972).
- **Corrected:** `15|b|a|a|a|4|a|a|5`: at ρ=0, H^L was 0; now H^L = −L/(L_0−L), and the uniform rate still follows from (12-42).
- **Corrected:** `15|b|a|a|a|6|c`, `15|b|a|a|a|6|c|a|1`: the distributional term was said to shrink when μ falls; it shrinks when μ rises, that is when ability is more equal (the example with Pareto wages).
- **Corrected:** `15|b|a|a|a|6|a|a|3`: "net" was read as a deduction; now the extra tax flows back to the government and is added to the gain (equation (12-54a)).
- **Corrected:** `15|b|a|a|a|10`: b^h was called the reciprocal of the marginal utility of income; now it is 1/(λw^h), inversely proportional to the wage.
- **Corrected:** `15|b|a|a|a|10|a|a`: the converse was stated; now equal wages give zero variance and unequal wages a positive one.
- **Corrected:** `15|b|a|a|a|1|a`: the wage tax was said to raise all commodity taxes in proportion; now it raises all consumer prices by the factor 1/(1−τ).
- **Corrected:** `15|e|b|a|a|1|a|a`: the digest's own derivation used weights that fit only elasticities above 1; now the card gives the negative weights for elasticities below 1, with the same conclusion (12-67).
- **Corrected:** `16|a|b|a|a|3|a`, `16|a|b|a|a|3`, `16|a|b|a|a|3|a|a`: T ≥ 0 was said to stop the government from lowering the after-tax income of untaxed types; it stops the government from raising it, because that needs a negative tax.
- **The paper's own statement, note added:** `11|b|a|a|a|9|e`, `11|b|a|a|a|9|e|a|1`: the book says the second term may reverse the debt effect. Recomputed: the steady state needs s_r·r < n, a reversal needs r ≥ n/s_r, so no reversal occurs in this model.
- **The paper's own statement, note added:** `15|b|a|a|a|3|b`: (12-39) is printed with one equals sign too many; the display stays and the note derives that H^k is inversely proportional to the income elasticity (PDF page 347).
- **The paper's own statement, note added:** `15|b|a|a|a|f|b|c`: the book defines U_N^h as a derivative with respect to X_n^h; its use in (14-79) and (14-82) shows the derivative with respect to N^h, and the note says so (PDF page 409).
- **The paper's own statement, note added:** `15|b|a|a|a|11|b`: the book prints HX̄_k in the denominator; (14-78) and (14-79) give HX̄_n, and the note says so (PDF page 411).
- **Left as it is:** `12|a|c|a`, `9|e|a|a` (stale chapter numbers): the chapter numbers are in the titles of linked cards of other models, so they are right.
- **Corrected:** `10|a|a|2`, `9|b|d|a|3`: both cite §7-5 but linked to the branch on production structure (§7-4); now `10|e`, the branch on non-market-clearing.
- **The paper's own statement, note added:** 16|c|a|a|a|2|a and 16|c|c|a|1: (13-39), printed page 341, prints the fall of b at w0 as (1-a)/(1-t). From (13-35) and (13-38) it is t(1-a)/(1-t). The result card, its figure label and its caption now give the factor t, and both cards carry a note on the printed form.
- **The paper's own statement, note added:** 16|b|a|a|a|3|c and 16|b|c|b|1: the ν=2 row of Table 13-1 is printed as 33, 18, 9; a recomputation with the model of §13-2 gives about 31, 16, 10, while every other row agrees within one point. The printed numbers stay.
- **Corrected:** 16|c|a|a|a|1|b and 16|c|a|a|a|1|b|a|2: the cards said that only the Ψ term stays for non-workers and that the integral covers workers only. Non-workers contribute Ψ'∂U/∂G−λ to (13-32a) and no λ term to (13-32b), and they stay in the integral (text after (13-32b)).
- **Corrected:** 16|c|a|a|a|3|a: the ν→∞ column of Table 13-2 has 15 numbers in three panels, from 62.1 to 95.0+; the five numbers with R0=0 run from 62.1 to 92.6.
- **Corrected:** 16|c|a|a|a|3|b: the mechanism with the ability distribution is not in the book and was removed. The card now says that weaker substitution lowers the efficiency loss (marked as not in the book), names the two ν=0, R0>0 columns as the exceptions, and says that the book gives no mechanism (§13-3, Table 13-2).
- **Corrected:** 16|c|a|a|a|3|c: the rise of about 5 points is an average, not a constant. The three examples all take ν=2 (5.4 to 6.3 points); over the 20 cells of Table 13-2 the rise runs from 1.2 to 7.9 points.
- **Corrected:** 16|c|a|a|a|3|a|a: a small σ weakens only the compensated response of labour; the uncompensated response is not ordered by σ, and with G=0 and σ=1 labour does not respond (derived from (13-44)).
- **Corrected:** 16|c|a|a|a|5|a|a|5 and 16|c|a|a|a|5|a: the zero top rate needs a wage distribution with a finite upper bound (and positive density there). Without a bound, wf also goes to zero and the limit of T' need not be zero (§13-4).
- **Corrected:** 16|c|a|a|a|6|a: the Link for the picture pointed to 6|b, a comparison card; it now points to the figure card 6|a|b.
- **Corrected:** 16|c|a|a|a|7|a: ζ is the multiplier on the state equation (14-34) and weights the change of the marginal rate of substitution; it does not measure that change. At a finite end-point ζ=0, so t_k=0 there.
- **Corrected:** 16|b|a|a|a|3|e: the lost return is the return to education, because §13-2 is the education model; the card said "to working more".
- **Corrected:** 17|d|a|a|a|1, 1|a and 1|a|a|1: the one-to-one relation holds for totals with savings given. One more unit of debt per worker lowers next-period capital per worker by 1/(1+n) ((14-53)).
- **Corrected:** 17|d|a|a|a|2|c: only the coefficient −γ/(1+n)² of (14-59b)-(14-59d) is negative; Γ4, Γ5, Γ6 have the sign opposite to the consumption responses.
- **Corrected:** 17|d|a|a|a|3|a|a|2: the derivative of k(u+1) is (1+g')/(1+n) from the start, because d[L g(k/L)]/dk = g'. The steps with 1+Lg', the appeal to the steady state and the reading of g' as a growth rate were removed. (14-67) is unchanged.
- **Corrected:** 17|d|a|a|a|3|a|a|4: steps 1 to 7 were derived again from the first-order conditions with λ, and (14-67) turns λ/Γ1+γ/(1+n) into 1/(1+g'). The old steps used (14-58a), which has no λ, and moved the left-over term into θ*. Both final equations are unchanged.
- **Corrected:** 17|d|a|a|a|3|c|a|1: σ_LL and σ_2L are both 1−a1−a2, not zero, because labour falls with lump-sum income; σ_22=a2−1 follows directly, without the invented normalization a1+a2=1 ((14-65), (14-71), (14-72)).
- **Corrected:** 17|d|a|a|a|3|c|a|2: σ_L2 comes from L_p=0 and the income term c2·L_M=−a2(1−a1−a2)/p; the old steps set L_M=0. The final equation is unchanged.
- **Corrected:** 17|d|a|a|a|3|d|a: the first relation now follows from Lg=g'k/a3 and (1+n)k=a2ω, without (14-73); n is given, and the two relations determine g' and p for given n and R0/k ((14-54), (14-55), (14-72)).
- **Corrected:** 17|d|a|a (overview) and 17|d|a|a|a|3|b|a, found on the way: the capital gap shrinks under the optimal tax with R0=0, not "without an interest tax" ((14-74)); ζ is (g'−δ)/(1+δ), from the marginal product of capital ((14-69)).
- **Corrected:** 18|b|a|a|a|3|a|a|2: λ>0 means that (15-3) holds with equality; λ=α means that it does not move price away from marginal cost. The card said that the constraint does not bind.
- **Corrected:** 18|b|a|a|a|3|b|a: the sentence that gave the name Z_A to the break-even point was deleted; Z_A is the output at marginal-cost pricing and Z_B the break-even output (Fig. 15-1).
- **The paper's own statement, note added:** 18|b|a|a|a|4|b and 18|b|b|b|6: the book says "reduced by less" after (15-19), but with θ>0 the right side θ(Z_k−∂I/∂p_k) rises when profits fall, as in (15-21) and (15-23). The sentence is now attributed to the book, and the reason part of 4|b was rewritten.
- **Corrected:** 18|b|a|a|a|4: the rule reduces to the inverse elasticity rule at τ=1 or with infinitely elastic supply, not at τ=0 ((15-23)).
- **Corrected:** 18|b|a|a|a|a: the definition of θ now includes the private-goods term −Σ_j(q_j−s_j)∂X_j/∂M, as in (15-19).
- **Corrected:** 18|b|a|a|a|7|a|a and 7|a|a|1 (title included): the level equation with p_j left out the price adjustment. It now has ρ_j, the social value of the output of firm j, which cancels in the ratio. (15-28), the only equation that the book prints, is unchanged.
- **The paper's own statement, note added:** 18|d|a|a|1|a|a|2 and 18|d|b|5: (15-36), printed page 400, has ω_u as the last argument of Γ. The retired generation's consumption depends on ω_(u−1), as in Lecture 14.
- **Corrected:** 18|d|a|a|1|a|a|6: (15-38) and (15-39) share the factor γΓ_k(u+1)/(1+n)+λ_u, so their ratio holds for any λ_u; λ_u=0 is needed only for Γ_g=Γ_k through (15-37).
- **Corrected:** 19|b|a|a|a|3|a and 19|b|c|b|1: the transformation frontier is concave to the origin (English text of §16-2); the Chinese text has the opposite. Claude's card there was already right.
- **Corrected:** 19|b|a|a|a|3|b|a: the denominator of (16-24) is below 1 when consumption falls with the tax, so it makes the frontier steeper; the card said that the slope shrinks.
- **Corrected:** 19|d|a|a|a|3|c: the reason part compared free provision with uniform provision. It now compares it with private provision at price p: each household over-uses by the same amount, so no variance appears ((16-55)).
- **Corrected:** 19|f|a|a|a|1|b: with κ^h as footnote 17 words it, the tax is the difference of the two brackets plus p_G·G**. The card now has this term, says that it does not depend on the report of h, and says that the net form of κ^h removes it.
- **Corrected:** 20|b|c|a|a|3|b|a: (17-5b) is the condition for choosing N with G given, not the condition of the fixed-N problem.
- **Corrected:** 20|b|c|a|a|3|b: (17-16) gives the sign of V'' only where V'=0, so V bends down at every stationary point, not everywhere.
- **The paper's own statement, note added:** 20|b|c|a|a|4|a and 20|b|e|a|1: (17-20), printed page 443, has coefficient 1 on V'; substitution in (17-19) gives 2. The claim that both forms always agree was replaced: the sign can differ when V'>0, and the three population cases hold with both.
- **Corrected:** 20|d|b|a|a|1|a|a|5 and 1|a|a|3: one person who moves pays 1/(P_o+1), or 1/(P_m+P_o+1), not the tax of a whole group that moves. The conclusions stay, and the wrong check in 1|a|a|3 was replaced ((17-46), (17-47)).
- **The paper's own statement, note added:** 20|d|c|a|a: (17-48) is a distance, so a smaller value is better; read as utility it needs a minus sign.
- **Corrected:** 20|d|c|a, 20|d|c|b, 20|d|c|c and 13 cards below them: the source line said §17-3; land values and the rich/poor model are in §17-4. 20|d|b|a called the land-value model one of rich and poor communities; it is the model of residents with different tastes.
- **Corrected:** 20|e|b|a, 20|e|b|a|a|1 and 1|a: the two grants are compared at the same tax/expenditure possibility, so the matching-grant line passes through the point chosen under the lump-sum grant; the cards said "the same utility level" (§17-5).
- **Corrected:** 21|c|b|a|a|1|a and 1|b: the source line said Lecture 17; the passage is in §18-2.
- **Corrected:** 21|c|b|a|a|1|b and its figure 1|b|b: with exempt bonds the local interest cost is r(1−t), and the deductible local tax leaves the taxpayer r(1−t)², equal to tax finance. The text gives this step, marked as omitted by the book, and the third bar, its formula, the read-outs and the caption show r(1−t)².
- **Left as it is:** 21|c|b|a|a|1|a, the cause of the bias: the source card reports the book. The recomputation confirms Claude's card: without the deduction the comparison is r(1−t) with r and the bias stays. That card keeps its marked claim and now also says how the book introduces the bias.
