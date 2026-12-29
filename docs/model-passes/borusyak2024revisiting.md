# Post-Digest Model Passes Report: `borusyak2024revisiting`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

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

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\borusyak2024revisiting\`.

**Source divisions** (`book.zh.md`): 摘要 and §1 引言; §2 模型设定; §3 与传统做法相关的挑战 (3.1–3.4); §4 基于插补的估计与检验 (导言, 4.1–4.4); §5 实证应用 (5.1, 5.2 with 5.2.1–5.2.3, 5.3); §6 结论 (with 致谢, 补充数据, 数据可得性). The source has no appendix of its own (the supplementary appendix is not in the file).

**Final top line** (Cards per branch): 1 引言 (15) · 2 §2 (49) · 3 §3 (15) · 4 §4 (19) · 5 §5 (100) · 6 §6 结论 (2) · 7 术语表 (96) · 8 参考文献 (51). Card count unchanged: no Card created.

**Crossers.** All five digest groups crossed divisions. Group 1 (摘要–§3.1): its head became the 引言 head; the §2 chain went to the top line under its first note (with the formal Model Card); the §3.1 chain went to §3. Group 2 (§3.2–§3.4): its head became the §3 lead; its chain split into §3.2, §3.3, §3.4. Group 3 (§4–§4.2): its head became the §4 lead; its chain split into the §4 preamble, §4.1, §4.2. Group 4 (§4.3–§5.1): its head became the §5 lead; §4.3 and §4.4 moved to §4; §5.1 and the empirical Model Card stayed. Group 5 (§5.2–§6): its head became the §5.2 lead under §5; its chain split into the §5.2 preamble and §5.2.1–§5.2.3; §5.3 moved to the §5 lead; §6 went to the top line. The ten §5.2 Findings sit beside the note each confirms (`印证` line).

**Models after the move:** `2|c` formal (identification, conventional TWFE flaws, imputation estimator; level 2, Side branch of the §2 head), `5|b` empirical (2008 rebate MPX; level 2, Side branch of the §5 lead after §5.1). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|e`, heads `1` (引言), `3`, `4`, `5`, `5|c` (§5.2). Clean titles for `2` and `6`. Correction a move made false: `1|c|4` "依托本组建立的识别假设" now reads "依托该模型建立的识别假设". No source contradictions found.

**Gates.** `check.mjs`: top line as above, no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 195 `另见` Links in 49 Cards, kept 0 (1 already right), without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Head: `borusyak2024revisiting/2|c` (formal, econometric: no game). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\borusyak2024revisiting-2_c.mjs`.

**Figures: 12.** Model Card in three parts: target, assumptions and the order of estimation (fit on $\Omega_0$, impute, weight, conservative variance, Test 1); the causal and selection structure (unit and period effects, event date, heterogeneous effects; which observations the imputation estimator and the static TWFE compare, with the forbidden comparison dashed); Proposition 3 as a d3 plot of $\tau^{\rm static}=\tau_{A2}+\tfrac12\tau_{B3}-\tfrac12\tau_{A3}$ against the equal-weight ATT over $\tau_{A3}$, sliders for $\tau_{A2}$, $\tau_{B3}$ (example values). Setting cards `|a` (example panel of $K_{it}$ with $\Omega_1$ shaded), `|a|b` (four regressions and the restriction each imposes), `|a|c` (which sample each of (4)–(9) uses), `|a|d` (parallel trends, 示意), `|a|d|a` (unit-specific trend with a slope slider), `|a|e` (number line of $K_{it}$), `|a|f` (the $(\tau_1,\tau_2)$ plane cut by $B\tau=0$), `|a|f|a` ($\tau=\Gamma\theta$ and the two extremes), `|a|c|a` ($\sigma^2\mathbb{I}_N$), `|a|c|b` (block-diagonal clustered covariance), `|a|c|c` ($\|v\|_{\mathrm H}^2$ over $n$: spread $1/n$ against a concentrated share $s$, slider).

**直觉: 0 written.** All existing 直觉 were full and kept. One check-settings `first` fault that the first write caused (unit label "$B$" in `|a|d|a` before the matrix $B$ of `|a|f`) was fixed by naming the units 个体 1 / 个体 2 and rewriting `|a|d`, `|a|d|a`.

**Gates.** `zt-check --model --charts`: 12 charts in 38 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures. `qa-box.mjs --key`: 0/12 charts faulty. `check-settings.mjs`: all in the setting part, as a dependency tree. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. A rerun of `apply.mjs` prints `same` for every Card.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|c` | formal | `2\|c\|c` | 8 | 9 |
| `5\|b` | empirical | `5\|b\|f` | 1 | 5 |

25 cards in all. Gate: `explain-model.mjs check` 2 models, 25 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** the ratio entries `5|b|a|4|b`–`5|b|a|4|o`. The numbers in parentheses in Table 2 are standard errors clustered by household. The entries below 1 (`4|e`, `4|l`, `4|n`, `4|o`) are not called significant (`4|n` says 不显著).
- **Left as it is:** `5|b|a|6|c` and `5|b|a|6|d` (notgiven list). Table 3 prints the MPX shares only, with no standard error and no t statistic.
