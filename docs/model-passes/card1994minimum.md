# Post-Digest Model Passes Report: `card1994minimum`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=2, same_true=0, synced_terms=0 / 16 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Scratch: `D:\zt-digest\_post\econ40\card1994minimum\`.

**Source divisions** (`book.zh.md`): 摘要与引言 (unnumbered), 一 新泽西州的法律, 二 样本设计与评估, 三 最低工资上调的就业效应 (A 双重差分, B 回归调整模型, C 设定检验, D 全职与兼职替代, E 其他与就业相关的度量指标), 四 非工资抵消, 五 价格效应, 六 新开门店, 七 更广泛证据, 八 解释 (A 标准竞争模型, B 替代模型), 九 结论. No appendix.

**Final top line** (Cards per branch): 1 引言 (6) · 2 一 (5) · 3 二 (10) · 4 三 (97) · 5 四 (10) · 6 五 (13) · 7 六 (32) · 8 七 (19) · 9 八 (29) · 10 九 (3) · 11 术语表 (45) · 12 参考文献 (21). 285 Cards before, 291 after: six new section heads (引言, 一, 四, 六, 七, 九).

**Crossers.** All four digest groups crossed sections. Group 1 (引言–§III.A): its head became §II (the most notes); 引言 and §I notes to new heads; §III.A note and the DiD Model Card to §III; the four §II Findings beside the Table 1 note. Group 2 (§III.B–D): head became §III; B, C, D split into Side branches of §III, seven §III.B Findings beside their notes. Group 3 (§III.E–§VII): head became §V (the most notes); §III.E with its Finding to §III, footnote 24 beside the Table 6 note of §III.D, §IV to a new head (five Findings beside the meal and wage-profile notes), §VI and §VII notes with their Model Cards to new heads; four §V Findings beside the price notes. Group 4 (§VIII–§IX): head stays §VIII with preamble, A and B as Side branches; the competitive Model Card beside the §VIII.A note, the monopsony and search Model Cards beside their notes; four Findings beside the price and recruitment-bonus notes; §IX notes to a new head.

**Models after the move:** `4|f` empirical (DiD and reduced form), `4|g` concept (full/part-time substitution), `7|b` empirical (McDonald's openings), `8|b` empirical (CPS employment rates), `9|b|a` concept (competitive model), `9|c|b` concept (monopsony), `9|c|1|a` concept (equilibrium search). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b`, heads `1`–`10`. Corrections a move made false: 25 Finding `来源` lines linked old group Cards, now the tree root; footnote 24 Card `4|d|1|b` linked "§3.D" to the old group 2 (now §III), now `4|d`. No source contradictions found (the §III lead uses the text's 2.76 FTE, t = 2.03; Table 3 prints 2.75, s.e. 1.34).

**Gates.** `check.mjs`: top line as above, "285 Cards before, 291 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 55 `另见` Links in 20 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `4\|f` | empirical | `4\|f\|d` | 2 | 6 |
| `4\|g` | concept | `4\|g\|b` | 0 | 1 |
| `7\|b` | empirical | `7\|b\|c` | 1 | 2 |
| `8\|b` | empirical | `8\|b\|c` | 1 | 2 |
| `9\|b\|a` | concept | `9\|b\|a\|b` | 0 | 1 |
| `9\|c\|1\|a` | concept | `9\|c\|1\|a\|b` | 0 | 1 |
| `9\|c\|b` | concept | `9\|c\|b\|b` | 0 | 1 |

25 cards in all. Gate: `explain-model.mjs check` 7 models, 25 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `4|f|a|2|a`: 表 3 简单双重差分的均值比较，由 解读 2.76 读出
- `4|f|a|2|b`: 基准 (1a) 去掉控制，只改控制集；系数 2.33 在 解读 (1a) 中读出
- `4|f|a|2|c|a`: (1b) 去掉控制，只改控制集
- `4|f|a|2|c|b`: (1b) 加地区虚拟变量，只加控制；其含义由 测量误差核算 的解读卡读出
- `4|f|a|2|c|c`: 同时放入 GAP 与 NJ 的检验规格，在 假设 1 的解读卡中读出
- `4|f|a|2|c|d`: 以收银机为工具的一阶差分检验，在 解读 (1a) 与 解读 2.76 中读出
- `4|f|a|2|c|e`: 招聘奖金交互规格，在买方垄断模型的 直觉 卡中读出
- `4|f|a|2|d`: 因变量改为比例变化，同一比较；由 解读 0.13 读出
- `4|f|a|2|d|a`: 比例变化模型按初始就业加权，由 解读 0.13 读出
- `4|f|a|2|e`: 同一回归换因变量（表 6），全职比例部分由全职替代模型的 直觉 卡读出
- `4|f|a|2|f`: 同一回归换因变量为价格，由 解读 0.033 读出
- `4|g|a`: 概念设定卡没有式子；两类工人与同酬事实在 直觉 卡与渠道解读卡中读出
- `7|b|a|2|a`: 只换最低工资压力指标
- `7|b|a|2|a|a`: 换指标并加控制，由 解读 0.47 读出
- `7|b|a|2|a|a|a`: 换因变量为新开率，其余同第 (iv) 列
- `7|b|a|2|a|b`: 换因变量为新开率，其余同第 (ii) 列
- `7|b|a|2|b`: 基准加人口与失业控制，由 假设 1 的解读卡读出
- `7|b|a|2|b|a`: 换因变量为新开率，其余同第 (iii) 列
- `7|b|a|2|c`: 换因变量为新开率，其余同基准
- `8|b|a|2|a`: 各州各年龄组的单差，是基准双重差分的组成部分，成年人部分由 假设 2 的解读卡读出
- `9|b|a|a`: 概念设定卡没有式子；价格接受与市场边界在 直觉 卡与机制解读卡中读出
- `9|c|1|a|a`: 概念设定卡没有式子；工资发布与搜寻在 直觉 卡中读出
- `9|c|b|a`: 概念设定卡没有式子；向上倾斜的供给曲线在 直觉 卡与机制解读卡中读出

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** scan2 ratio entries below 1 (`4|f|a|5|g` 10.91 (14.09), `4|f|a|6|d` -0.11 (0.12), `4|f|a|6|e` -2.01 (5.63), `4|f|a|6|f` 0.49 (4.50), `4|f|a|6|g` 0.01 (0.10), `4|f|a|6|j` 0.063 (0.089), `7|b|a|3|d` 0.13 (0.19), `7|b|a|3|h` 0.16 (0.21)): every card says the estimate is not significant, and each value and standard error matches Tables 5, 6, 7 and 8, which print standard errors in parentheses. The entries with a ratio above 1 needed no change.
