# Model passes: `ebrill2001modern`

Owner: Xingtong Chen

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e\|a` | formal | `2\|e\|a\|b` | 0 | 2 |
| `3\|b\|a` | concept | `3\|b\|a\|b` | 0 | 1 |
| `3\|b\|b` | concept | `3\|b\|b\|b` | 0 | 0 |
| `3\|c\|a` | formal | `3\|c\|a\|b` | 2 | 0 |
| `3\|c\|b` | concept | `3\|c\|b\|b` | 0 | 1 |
| `4\|d\|a` | empirical | `4\|d\|a\|c` | 0 | 9 |
| `5\|a` | empirical | `5\|a\|c` | 1 | 6 |
| `6\|b\|a` | concept | `6\|b\|a\|b` | 0 | 1 |
| `8\|d\|a` | concept | `8\|d\|a\|b` | 0 | 1 |
| `8\|e\|a` | concept | `8\|e\|a\|b` | 0 | 1 |
| `8\|f\|a` | formal | `8\|f\|a\|b` | 2 | 1 |
| `8\|g\|a` | concept | `8\|g\|a\|b` | 0 | 1 |
| `9\|b\|a` | concept | `9\|b\|a\|b` | 0 | 1 |
| `9\|c\|a` | concept | `9\|c\|a\|b` | 0 | 1 |
| `9\|d\|a` | concept | `9\|d\|a\|b` | 0 | 1 |
| `9\|e\|a` | concept | `9\|e\|a\|b` | 0 | 1 |
| `9\|f\|a` | concept | `9\|f\|a\|b` | 0 | 1 |
| `9\|f\|b` | formal | `9\|f\|b\|b` | 1 | 0 |
| `9\|g\|a` | formal | `9\|g\|a\|b` | 1 | 2 |
| `9\|g\|d` | concept | `9\|g\|d\|b` | 0 | 1 |
| `11\|b\|a` | concept | `11\|b\|a\|b` | 0 | 1 |
| `11\|c\|a` | concept | `11\|c\|a\|b` | 0 | 1 |
| `12\|b\|a` | formal | `12\|b\|a\|b` | 2 | 2 |
| `14\|a\|a` | concept | `14\|a\|a\|b` | 0 | 1 |
| `14\|b\|a` | concept | `14\|b\|a\|c` | 0 | 1 |
| `14\|c\|a` | concept | `14\|c\|a\|b` | 0 | 1 |
| `15\|a\|a` | concept | `15\|a\|a\|b` | 0 | 1 |
| `15\|b\|a` | concept | `15\|b\|a\|b` | 0 | 1 |
| `16\|b\|a` | formal | `16\|b\|a\|b` | 1 | 0 |
| `16\|d\|a\|a` | concept | `16\|d\|a\|a\|b` | 0 | 1 |
| `17\|c\|m` | empirical | `17\|c\|m\|c` | 0 | 5 |
| `17\|d\|a` | concept | `17\|d\|a\|b` | 0 | 1 |
| `18\|a\|d` | concept | `18\|a\|d\|b` | 0 | 1 |
| `18\|b\|a` | concept | `18\|b\|a\|b` | 0 | 1 |
| `18\|c\|a` | formal | `18\|c\|a\|b` | 0 | 0 |
| `18\|d\|a` | concept | `18\|d\|a\|b` | 0 | 1 |
| `18\|e\|a` | concept | `18\|e\|a\|b` | 0 | 1 |
| `18\|g\|a` | concept | `18\|g\|a\|b` | 0 | 1 |
| `21\|b\|a` | formal | `21\|b\|a\|c` | 2 | 0 |
| `21\|c\|a` | formal | `21\|c\|a\|b` | 1 | 0 |
| `22\|a` | formal | `22\|a\|b` | 2 | 0 |

109 cards in all. Gate: `explain-model.mjs check` 41 models, 109 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `17|c|m|a|3|a`: 只把开放度换成人口倒数，已在 17|c|m|a|6|b 的解读与基准规格的解读中读出
- `17|c|m|a|3|a|a`: 只换因变量的分母，已在 17|c|m|a|6|b 的解读中读出
- `17|c|m|a|3|b`: 同一式子已在检验卡 17|c|m|a|5|a 的解读中逐项读出
- `18|c|a|a`: 只给数值与记号，直觉卡已用这些数值
- `18|c|a|a|1`: 没有公式，直觉卡说明了它的作用
- `18|c|a|a|2`: 没有公式，直觉卡说明了它的作用
- `21|b|a|a|2`: 没有公式，直觉卡说明了它的作用
- `21|c|a|a`: 没有公式，由 (II.7) 的解读覆盖
- `22|a|a`: 没有独立的显示公式，直觉卡与 (III.4)、(III.7) 的解读覆盖
- `16|b|a|a`: 没有显示公式，退税比例公式的解读逐项读出各参数
- `15|b|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `16|d|a|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `17|d|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `18|a|d|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `18|b|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `18|d|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `18|e|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖
- `18|g|a|a`: 概念模型的设定，没有公式，直觉卡与机制的解读已覆盖

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `17|c|m`: the main table labelled 2.39, 3.22 and 2.59 as standard errors. They are t statistics (note to Table 16.2). Column B now gives t = 1.81.
- **Corrected:** `5|a|a|4|b`, `5|a|a|6|a`, `5|a|a|6|b`, `5|a|a|6|d`, the table in `5|a`, and the comparison in `17|c|m|a|4|b`: the cards said that the table gives no uncertainty and no significance mark. Table 4.2 prints t = 1.88, 1.86, 1.94 and -2.04, each with the 10% mark.
- **Corrected:** `5|a|a|6`: RANGE is not the only variable that is positive in both columns, because GS is too. RANGE is the only one that is significant in both (Table 4.2).
- **Corrected:** `4|d|a|a|4|b|a`: the argument said that the negative interactions offset at most 0.21. It left out the interaction with ln(OPEN), -0.42 (Table 3.3, column E). The card now gives both, attributes the result for all countries to the authors, and says that the coefficients alone cannot verify it.
- **Corrected:** `12|b|a|a|2|b|a|2`: M - N is the weighted cost of the alternative tax itself, not a cost difference; the left side is t over tau*nu, not over the VAT rate (recomputed from M and N).
- **Corrected:** `12|b|a|a|1|a`, `12|b|a|a|1|b`: (delta - 1)*tau*nu is the net social cost per dollar of turnover, not per dollar of revenue (Section 11.2).
- **Corrected:** `17|d|a|a|2|a`: the card said that the book does not show the calculation of 1.75%. Footnote 154 shows it, and the card now gives it.
- **Corrected:** `18|e|a|a|1`: the CVAT keeps the zero rate of the state VAT on interstate sales and adds a compensating tax; only the clearing house and VIVAT drop the zero rate (CVAT section of Chapter 17).
- **The paper's own statement, note added:** `17|d|a|a|2|a`: footnote 154 values revenue at 1.25, but the text of Chapter 16 values only the excess over 1. That gives 0.25% + 0.5% = 0.75% of GDP.
- **The paper's own statement, note added:** `18|c|a|a|4`: Box 17.2 gives 2.2 for a switch by the UK alone. Recomputed for trade between the countries: 2.2 holds when both switch; when only the UK switches, German goods at 2 euros must equal 1.10 pounds, so the rate is about 1.818, and British goods in Germany give the same rate. Claude's card `18|c|a|b` already says this and is unchanged.
- **The paper's own statement, note added:** `9|c|a|a|1|a`: Section 8.5 says that the S-type rate is higher for lightly taxed outputs made from heavily taxed inputs. Appendix II, (II.7)-(II.8), and the restaurant example give the opposite direction.
- **Left as it is:** `12|b|a|a|1|d`, `17|c|m`, `17|c|m|a`, `17|c|m|a|3` (stale-number list): the chapter numbers 14, 16 and 4 name chapters of the book, so they are right.
