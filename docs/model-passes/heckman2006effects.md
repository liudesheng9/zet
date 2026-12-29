# Post-Digest Model Passes Report: `heckman2006effects`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=7, same_true=0, synced_terms=0 / 13 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\heckman2006effects\`.

**Source divisions** (`book.zh.md`): 摘要 and I 引言; II 使用传统方法得到的部分证据; III 基于潜在技能的模型 (导言, A–E); IV 将行为结果纳入模型; V 将模型解释为显式经济模型的近似; VI 模型的实施; VII 模型的实证证据; VIII 本文研究与既有研究的关系 (Figures 22–27 printed on its pages); IX 结论. The source holds no appendix (the web appendix is not in the file).

**Final top line** (Cards per branch): 1 I (13) · 2 II (42) · 3 III (28) · 4 IV (4) · 5 V (14) · 6 VI (58) · 7 VII (56) · 8 VIII (6) · 9 IX (4) · 10 术语表 (76) · 11 参考文献 (51). Card count unchanged: no Card created.

**Crossers.** Group 1 (摘要–§II): its head became the I head; the §II chain went to the top line under its first note, with the OLS Model Card and twelve §II Findings. Group 2 (§III) stayed as the III lead; its chain split into the §III preamble and A–E; the four factor-share Findings went beside the footnote note they confirm. Group 3 (§IV–§VI): its head became the IV head; §V and §VI went to the top line under their first notes, each with its Model Card. Group 4 (§VII start): its head became the VII lead. Group 5 (rest of §VII): its summary Card stays a Side branch of the VII lead (a digest summary over its detail chain, a reading aid), title kept. Group 6 (§VIII–§IX): its head became the VIII head; §IX went to the top line under its first note. The six figure Cards of Figures 22–27, which the digest filed in §VIII where the figures are printed, went beside the §VII notes that discuss them, with their eleven Findings. All Findings sit beside the note each confirms (`印证` line).

**Models after the move:** `2|b` empirical (NLSY79 OLS baseline; level 2, Side branch of the II head), `3|g` formal (two-factor joint model; level 2, Side branch of the III lead after E), `5|b` formal (life-cycle model; level 2, Side branch of the V head), `6|c` empirical (MCMC estimation and simulation; level 2, Side branch of the VI head). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|u`, heads `1`, `3`, `4`, `7`, `8`. Clean titles with the section numeral for `2`, `5`, `6`, `9`. Corrections a move made false: `7|b|a|10` "本组证据" now "本节证据"; the five figure Cards `7|b|a|8|a–c`, `7|b|a|9|a–b` now say the figure is printed "原文跨页排在第 VIII 节". No source contradictions found.

**Gates.** `check.mjs`: top line as above, no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 198 `另见` Links in 49 Cards, kept 0 (8 already right), without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Heads: `heckman2006effects/3|g` (latent-factor system, econometric: no game) and `heckman2006effects/5|b` (one agent's life-cycle control problem). Modules: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\heckman2006effects-3_g.mjs`, `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\heckman2006effects-5_b.mjs`.

**Figures: 11.** `3|g` (7): Model Card in three parts (order of estimation: factors, dedicated measurements, normalisation, joint system, factor distributions; causal and selection structure from $f^C$, $f^N$, $X$, $s_T$ to tests, schooling, labour-market outcomes and behaviours; selection on $f^N$ computed from index equation (3) with a slider for $\alpha_E^N$, logistic $e_E$ and $N(0,1)$ factor as stated example assumptions); setting cards `|a` (two factors and four equation blocks), `|a|b` (note 6 shares 77/9 and 31/9 as d3 bars, the independence lines), `|a|c` (wage lines by schooling, 示意), `|a|d` (three discrete-choice rules), `|a|e` (expected test score against $f^C$ by $s_T$, 示意), `|a|f` (behaviour indices and the four states). `5|b` (4): Model Card in three parts (the decision; abilities through six structural parameters to choices and states; the discount weight $\exp(-\rho t)$ with a $\rho$ slider and the six channels); setting cards `|a` (given, choices, objective), `|a|b` (one rate $r$ for borrowing and lending), `|a|c` (flow of the three state equations).

**直觉: 0 written.** All existing 直觉 were full and kept.

**Gates.** `zt-check --model --charts`: `3|g` 7 charts in 15 Cards, `5|b` 4 charts in 11 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures for both. `qa-box.mjs --key`: 0/11 charts faulty. `check-settings.mjs`: both all in the setting part, as a dependency tree. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. A rerun of `apply.mjs` prints `same` for every Card.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | empirical | `2\|b\|c` | 1 | 2 |
| `3\|g` | formal | `3\|g\|c` | 5 | 3 |
| `5\|b` | formal | `5\|b\|c` | 2 | 1 |
| `6\|c` | empirical | `6\|c\|c` | 1 | 6 |

25 cards in all. Gate: `explain-model.mjs check` 4 models, 25 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `6|c|a|8|b` and `6|c|a|8|c`: Table 5 prints standardized coefficients only (.107/.066/.097 and .043/.021/.112 for the overall row with schooling dummies), with no standard error or t statistic, so "表中没有给出" is right. The 7 scan2 ratio entries (`2|b|a|3|b`–`h`) all have |value/se| above 2.
