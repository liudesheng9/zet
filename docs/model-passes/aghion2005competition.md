# Post-Digest Model Passes Report: `aghion2005competition`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 9 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3` (taken by the main session before the helium40 organize run).

**Source divisions** (`book.zh.md`): 摘要 and I. 引言, II. 竞争对创新的影响 (A–D), III. 解释倒U型 (A–E), IV. 结论, 附录 1：证明 (proofs of Propositions 1–5), 附录 2：汇总统计.

**Final top line** (own Cards per top Card): `/1` I. 引言 (7, with the structure Card `/1|d`) · `/2` II (74) · `/3` III (51) · `/4` IV. 结论 (1) · `/5` 附录 1 (8) · `/6` 附录 2 (7) · `/7` 术语表 (45) · `/8` 参考文献 (28). Card count unchanged (no demote; every new division head is an existing Card).

**Crossers.** The old group tops of §II.C, §II.D, §III.C and §III.D stood on the top line: each became the Side head of its subsection under its section. Group 7 held §III.D and §III.E: §III.E (from 式 (12)) is its own subsection. Group 8 held §IV, 附录 1 and 附录 2: the §IV note became the §IV top Card, the old group top became the 附录 1 lead over the proof chain, and the 附录 2 note became the 附录 2 top Card with its six summary-statistics Findings. Footnote 13 (§II.D, typeset in §III.A) moved beside the control-function note of §II.D. Every Finding Card stands beside the note that reports it (Table I columns, robustness checks, Table III).

**Leads.** rewrite: `/1` 引言, `/2` II, `/2|d` II.C, `/2|e` II.D, `/3` III, `/3|c` III.C, `/3|d` III.D, `/5` 附录 1, the structure Card `/1|d` and the root index; `/4` got a clean title only. No demote.

**Model Cards** (none edited): `aghion2005competition/2|f` (empirical, 43 Cards, level 2 under §II), `aghion2005competition/3|a|b` (conceptual review of existing theories, 4 Cards, level 3 under §III.A), `aghion2005competition/3|f` (formal, 25 Cards, level 2 under §III).

**Source corrections.** None.

**Gates.** `check.mjs`: top line as above, no fault, no Card-count difference. `zt-check --tree aghion2005competition`: no fault. `term-link relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source (`cited/plan.json` source 3510). 77 place lines: 75 `另见` Links retargeted from old group Cards to the note or subsection Card of their line (24 Cards), 0 kept, 0 without a line number. 2 place lines had no `另见` Link: addlink added them (1 Card, 附录 2). After the edits: relink `-PlanOnly` cards_changed 0, complete true, cards_refused 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session before the helium40 illustrate run).

**Head.** `aghion2005competition/3|f` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\aghion2005competition-3_f.mjs`.

**Figures (4).** Model Card: three parts (the states of a sector and who does research in each, with steps, and the order of solution by chapter; the causal graph from Δ, γ and h through the profit flows to $n_0$ and $n_{-1}$ (escape-competition and Schumpeterian effects), the sector composition $\mu_0,\mu_1$, the aggregate innovation rate $I$ and the expected gap $G$; the comparative statics: two d3-axis plots computed from the closed forms (20)–(21) and (10) at r = 0 with π₁ = 0.5 and an h slider, $n_0$ and $n_{-1}$ against Δ, and the inverted U of $I$ against Δ with its maximum $\tilde\Delta$ marked; innovation axes 示意 because the paper gives no parameter values; four panels). Setting cards: `|a` consumers, the duopoly and the sector state $(l,m)$; `|a|b` the two-state transition and the cost $\psi(n)=n^2/2$ on numeric axes; `|a|c` $\pi_0=(1-\Delta)\pi_1$ and the incremental profit $\Delta\pi_1$ against Δ in units of $\pi_1$, with the three profit flows.

**直觉 (3).** Rewritten on `|a`, `|a|b` and `|a|c` (the digest version of `|a|b` carried a "补：书中未写" note). The model has no owned 定义 part.

**Gates.** `zt-check --model --charts`: 4 charts in 25 cards, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key`: 0/4 charts faulty. `term-link relink`: 2 cards changed, 2 links added; then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `check-settings.mjs`: settings all in the setting part, as a dependency tree.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|f` | empirical | `2\|f\|c` | 1 | 6 |
| `3\|a\|b` | concept | `3\|a\|b\|b` | 0 | 1 |
| `3\|f` | formal | `3\|f\|c` | 7 | 1 |

19 cards in all. Gate: `explain-model.mjs check` 3 models, 19 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `3|f|a|b`: 假设 1 不含式子；一步差距封顶与二次成本的作用在 解读 (7) 与 解读 命题 1 中读出
- `3|a|b|a`: 设定不含式子，只列三类文献；其内容在 直觉 卡与 解读 机制 中读出
- `2|f|a|3|a`: 只去掉产业 FE，方程不变；其系数在 解读 假设 1 与 解读 −204.55 中读出
- `2|f|a|3|b`: 五年平均面板，方程不变；其系数在 解读 −204.55 中读出
- `2|f|a|3|c`: 控制函数规格由 解读 385.13 读出
- `2|f|a|3|d`: 样条对照，原文无估计数字；形状在 直觉 卡中读出
- `2|f|a|3|e`: 仅年份 FE 的差距回归，系数 2.858 在 解读 0.942 中读出
- `2|f|a|3|e|a`: 双 FE 差距回归由 解读 0.942 读出
- `2|f|a|3|f`: 仅年份 FE 的交互项回归，只去掉产业 FE
- `2|f|a|3|f|a`: 双 FE 交互项规格由 解读 7.93 读出

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|f|a|4|b`: the 标准误 line gave 0.023, which Table IV prints as the sample standard deviation ("Mean (s.d.)" 0.95(0.023)). It now reads "标准误：表中没有给出，括号内是样本标准差 0.023。".
- **Corrected:** `2|f|a|7|c`: the 标准误 line gave 0.02, which is the p-value of the joint likelihood-ratio test 7.93 in Table III column (4) (the note says the tests give the statistic and the P value). It now reads "标准误：表中没有给出，括号内是联合显著性检验的 p 值 0.02。".
- **Left as it is:** ratio entries `2|f|a|5|b`, `2|f|a|5|c`, `2|f|a|5|d`, `2|f|a|6|b`, `2|f|a|7|b`: the numbers under 标准误 are the standard errors in parentheses of Tables I and III (the notes say so), and |value/se| is above 2 in each, so the statements of significance are right.
