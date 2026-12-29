# Post-Digest Model Passes Report: `abadie2010synthetic`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 6 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\abadie2010synthetic\`.

**Source divisions** (`book.zh.md`): 摘要 and §1 引言; §2 比较案例研究中的合成控制法 (2.1 比较案例研究, 2.2 激励模型, 2.3 实施, 2.4 推断); §3 评估加利福尼亚州第99号提案的效应 (3.1 背景, 3.2 数据与样本, 3.3 结果, 3.4 推断); §4 结论; 附录 A 数据来源; 附录 B 技术细节.

**Final top line** (Cards per branch): 1 引言 (11) · 2 §2 (42) · 3 §3 (83) · 4 §4 结论 (1) · 5 附录 A (1) · 6 附录 B (3) · 7 术语表 (55) · 8 参考文献 (42). 239 Cards before and after: no Card created.

**Crossers.** All three digest groups crossed divisions. Group 1 (摘要–§2.3): its head became the 引言 head; the §2.1–§2.3 chains and the formal Model Card moved to §2. Group 2 (§2.4–§3.2): its head became the §2 lead; the §2.4 chain stayed under it; the §3.1 and §3.2 chains (with their events) and the empirical Model Card moved to §3. Group 3 (§3.3–附录 B): its head became the §3 lead; §3.3 and §3.4 split into two chains; §4, 附录 A and 附录 B went to the top line (附录 B's two later notes as Side branches of its first note). Every Finding sits beside the note it confirms (`印证` line).

**Models after the move:** `2|c` formal (synthetic control method and permutation inference; level 2, Side branch of the §2 lead after §2.2), `3|c` empirical (Proposition 99 evaluation; level 2, Side branch of the §3 lead after §3.2). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|f`, heads `1` (引言, clean title and body), `2`, `3`. No source contradictions found.

**Gates.** `check.mjs`: top line as above, no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 128 `另见` Links in 41 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Head: `abadie2010synthetic/2|c` (formal, econometric: no game). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\abadie2010synthetic-2_c.mjs`.

**Figures: 6.** Model Card in three parts: the order of estimation and inference (DGP, identifying restriction, features, weights on the simplex, estimate, placebo permutation); the causal and selection structure (factors, unobserved loadings and shocks through the pre-treatment outcomes into the weights; feedback to the loadings; the $R_{1t}$ source); the App. B bias bound of $E|R_{1t}|$ as a d3 plot over $T_0$ with sliders for $J$, $p$ and $\bar m_p^{1/p}/\bar\sigma$ (example values, stated in the figure). Setting cards `|a` (observed against counterfactual path, 示意, and the $D_{it}$ table), `|a|b` (number line of no anticipation, struck spillover), `|a|c` (the four terms of (1) and what varies and is observed), `|a|c|a` (number lines of the eigenvalue bound and factor bound), `|a|d` (one step of the AR system (5)).

**直觉: 0 written.** Every setting, assumption and definition part already had a full 直觉 from the digest; all were kept.

**Gates.** `zt-check --model --charts`: 6 charts in 27 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures (light and dark). `qa-box.mjs --key`: 0/6 charts faulty. `check-settings.mjs`: all in the setting part, as a dependency tree. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. A rerun of `apply.mjs` prints `same` for every Card.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|c` | formal | `2\|c\|c` | 8 | 3 |
| `3\|c` | empirical | `3\|c\|d` | 1 | 5 |

19 cards in all. Gate: `explain-model.mjs check` 2 models, 19 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|c|a|b`: 假设 1 无显示方程，且无预期与无干扰的含义已在直觉卡的结论条件与实证假设卡中解释。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `3|c|a|4|c`: Table 1 (cigarette sales per capita 1988: 90.10 real, 91.62 synthetic, 114.20 average of 38 states) is a predictor-balance table and prints no standard error or test statistic, so "表中没有给出" is right.
