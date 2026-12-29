# Post-Digest Model Passes Report: `persson1994inequality`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=2 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=16, same_true=4, synced_terms=0 / 29 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\persson1994inequality\`.

**Source divisions** (`book.zh.md`): 引言 (unnumbered, with the abstract), 一 理论 (A 模型, B 经济均衡, C 政治均衡, D 增长动态, E 将模型应用于数据), 二 历史证据 (A 数据, B 结果, C 敏感性分析), 三 战后证据 (A 数据, B 结果, C 讨论), 四 讨论, 五 结语, 数据附录 (历史数据来源, 战后数据来源).

**Final top line** (Cards per branch): 1 引言 (5) · 2 §一 (32) · 3 §二 (53) · 4 §三 (80) · 5 §四 (6) · 6 §五 (3) · 7 数据附录 (3) · 8 术语表 (72) · 9 参考文献 (49). 299 Cards before, 304 after: five new heads (引言, §二, §四, §五, 数据附录).

**Crossers.** Both digest groups crossed divisions. Group 1 (引言–§二): head became §一, with the theory Model Card `2|a` and the five subsection branches (A–E); the 引言 chain with its footnote Card and the structure Card went to a new 引言 head; the three §二 notes, the historical-panel Model Card and the two §二.A Findings went to a new §二 head, the Findings beside the Table 1 note. Group 2 (§三–数据附录): head became §三, with the postwar Model Card `4|a` (it starts in §三 and runs into §四) and the A, B, C branches; the eight §三 Findings now stand beside the notes that report them (A: the data note; B: the full-sample note and the regime-split note); the §四 chain, the §五 note and the two data-appendix notes went to new heads.

**Models after the move:** `2|a` formal (overlapping-generations political-economy growth model), `3|a` empirical (nine-country historical panel, 1830–1985), `4|a` empirical (postwar cross-country regressions and channels, 1960–1985). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b`, heads `1`–`7`. Corrections a move made false: the `来源` lines of the Findings `3|b|a` and `3|b|b` linked the old group Card, which now heads §一; both now read `来源：[[persson1994inequality]] §二.A`. No source contradictions found.

**Gates.** `check.mjs`: top line as above, "299 Cards before, 304 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json` (949 lines). Retargeted 43 `另见` Links in 20 Cards, kept 0, without a line number 0. The addlink plan found 98 place lines without a `另见` Link; all 98 got one (29 Cards), to the subsection Card of their line (data-appendix lines to `7|a` and `7|b`). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

**Backup.** `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session before the batch).

**Head.** `persson1994inequality/2|a` (formal). Module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\persson1994inequality-2_a.mjs`.

**Figures (5).** Model Card in three parts (time line of vote, income, saving and old age with the investor's and the voter's problems; causal graph $e^{\mathrm m}, w, r \to \theta^* \to D \to g^*$; a formal axis chart of $\theta^*$ and $g^*$ against $e^{\mathrm m}$ computed from (6) and the exact (9) with the stated utility $U=c^{1/2}d^{1/2}$, so $D=r(1-\theta)$, slider $w$). Setting Cards `|a` (the two periods and the two parts of old-age income), `|a|b` (budget lines of a poor and a rich individual and the common ray $d/c=D$, slider $\theta_t$), `|a|c` (the endowment distribution and the timing of the vote). The digest's hand-drawn growth-trap sketch in `|a|3|a|a` was rebuilt with the kit as a 示意 axis chart (same message: $g^*(k)$ falls then rises, trap when $g^*(\tilde k)\le 0$; slider shifts the path).

**直觉.** All 3 owned 设定/假设 Cards already had a correct three-line **直觉** from the digest; kept unchanged (0 written). No owned 定义 part.

**Gates.** `zt-check --model … --charts`: 5 charts in 23 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures. `qa-box.mjs --key persson1994inequality`: 0/5 charts faulty. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: `settings: all in the setting part, as a dependency tree`.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 5 | 2 |
| `3\|a` | empirical | `3\|a\|d` | 1 | 3 |
| `4\|a` | empirical | `4\|a\|d` | 1 | 4 |

19 cards in all. Gate: `explain-model.mjs check` 3 models, 19 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a|b`: 假设 1 不含式子；位似偏好的作用在 解读 (5) 与 解读 (6) 中读出
- `2|a|a|c`: 假设 2 不含式子；提前承诺与只有年轻人投票在 解读 均衡定义 中读出
- `3|a|a|3|a`: 只去掉 NOFRAN 与 SCHOOL，变异来源与问题不变；其估计由 解读 −6.911 读出
- `3|a|a|3|a|a`: 同一方程改用滞后工具的 2SLS；工具的含义与限度在 解读 −11.859 中读出
- `3|a|a|3|a|a|a`: 在 2SLS 中加回 NOFRAN，系数 −11.606 与第 (i) 列几乎相同，只加一个控制变量
- `3|a|a|3|b`: 只用插补扩大样本，方程不变；其估计 −6.107 在 解读 −6.911 中读出
- `3|a|a|3|b|a`: 插补样本上的精简回归，只换样本
- `3|a|a|3|c`: 只截去 1930 年后的观测，方程不变；其意义在 直觉 卡与 解读 −11.859 中读出
- `3|a|a|3|c|a`: 截至 1930 子样本的精简回归，只去掉控制变量
- `3|a|a|6`: 第 3 章只有一张口头检验卡，原文未报任何数字，无估计可读；其结论不改变 直觉 卡所述的时期混淆
- `4|a|a|3|a`: 只把样本限于民主国家，方程不变；其估计在 解读 0.398 与 直觉 卡中读出
- `4|a|a|3|a|a`: OECD 13 国上的同一约简型方程，只换样本，系数 0.337 与民主组 0.326 相近
- `4|a|a|3|b`: 只把样本限于非民主国家；其估计在 解读 假设 1 与 解读 0.398 中读出
- `4|a|a|3|c`: 全交互规格的含义与核对在 解读 0.398 中读出
- `4|a|a|3|d`: 全样本 2SLS 与民主国家 2SLS 同一方程；工具的含义与限度在 解读 0.771 中读出
- `4|a|a|3|d|a`: 民主国家 2SLS 规格由 解读 0.771 读出
- `4|a|a|3|d|b`: 非民主国家 2SLS，只换样本
- `4|a|a|3|e`: 投资对增长的 2SLS 系数在 解读 1.024 中读出
- `4|a|a|3|f`: 投资方程全样本，只换样本；系数 0.581 在 解读 1.024 中读出
- `4|a|a|3|f|a`: 民主国家投资方程由 解读 1.024 读出
- `4|a|a|3|f|b`: 非民主国家投资方程，只换样本；系数 0.481 在 解读 1.024 中读出
- `4|a|a|3|g`: OECD 转移支付 OLS，13 国，系数不显著，在 解读 1.024 中旁及
- `4|a|a|3|g|a`: OECD 转移支付 2SLS，在 解读 1.024 中旁及
- `4|a|a|3|h`: 转移支付对中产份额的回归，13 国，在 解读 1.024 中旁及

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|a|a|4|b`, `3|a|a|4|f`, `3|a|a|4|g`, `3|a|a|4|h`, `3|a|a|5|b`: the column was named "Regression" (the table's group header). The cards now read "表 2 第 1 列" and "表 3 第 1 列", the style of their neighbours. Table 2 column (i) gives INCSH -3.481(-1.017), NOFRAN -0.782(-0.670), SCHOOL 2.931(0.913), GDPGAP -2.591(-2.739); Table 3 column (i) gives INCSH -11.859(-2.766).
