# Post-Digest Model Passes Report: `blundell1998initial`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 5 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Scratch: `D:\zt-digest\_post\econ40\blundell1998initial\`.

**Source divisions** (`book.zh.md`): 摘要, §1 引言, §2 模型, §3 一阶差分估计 (3.1 with 3.1.1, 3.2), §4 非线性矩条件与初始条件过程约束 (4.1–4.5), §5 条件 GLS 估计量, §6 蒙特卡罗结果 (6.1–6.2), §7 就业方程应用 (7.1–7.4), §8 总结与结论, 附录 A (Tables 5–9, no subheadings).

**Final top line** (Cards per branch): 1 §1 (7) · 2 §2 (57, with the formal Model Card) · 3 §3 (11) · 4 §4 (9) · 5 §5 (7) · 6 §6 (21) · 7 §7 (56, with the empirical Model Card) · 8 §8 (2) · 9 附录 A (16) · 10 术语表 (79) · 11 参考文献 (19). 280 Cards before, 285 after: four new section heads (§2, §4, §7, §8) and one demote summary (§3.1).

**Crossers.** All five digest groups crossed sections. Group 1 (§1–§3.1): head stays §1; §2 notes and the theory Model Card to the new §2 head; the §3.1 chain to §3. Group 2 (§3.1.1–§4.2): head becomes §3; §3.1.1 filed under §3.1, footnotes 2–3 beside the GMM-estimator note, §3.2 chain a Side branch of §3; §4.1–§4.2 notes to the new §4 head. Group 3 (§4.3–§6.1): head becomes §5 (most of its notes); §4.3–§4.5 to §4, §6.1 chain to §6. Group 4 (§6.2–§7.3): head becomes §6; §7.1–§7.3 and the empirical Model Card to the new §7 head; the eight §6.2 Findings beside the notes that report them (Tables 2–3). Group 5 (§7.4–附录 A): head becomes 附录 A (most of its notes); the §7.4 note with its two Findings to §7, the §8 note to the new §8 head; the nine Appendix Findings beside their table notes (Tables 5–9). The three §7.3 Findings stand beside the §7.3 note.

**Models after the move:** `2|b` formal (dynamic panel AR(1) theory, starts §2), `7|e` empirical (UK employment equations). No model Card edited.

**Leads.** `rewrite`: root index, structure Card `1|e`, heads `1`–`9`. `demote`: §3.1 (`3|a`), new summary over the standard-moment note, which keeps its chain; §3.1.1 is its Side branch. Corrections a move made false: 22 Finding `来源` lines linked old group Cards, now point at the tree root; `6|b|5` linked "第 4.4 节表 1" to the old group 3 (now §5), now `4|d`; `7|c` linked "第 7.4 节" to the old group 5 (now 附录 A), now `7|d`. No source contradictions found.

**Gates.** `check.mjs`: top line as above, "280 Cards before, 285 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 44 `另见` Links in 18 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Writes under `D:\zt-digest\_post\econ40\lockrun.mjs` (tag `ill-F1`).

**Head** (formal Model Card after Stage 1): `blundell1998initial/2|b` (dynamic panel AR(1), initial conditions, system GMM, CGLS). An econometric model: the Model Card figure takes the three parts as order of estimation, error and instrument structure, and the behaviour of the estimators.

**Module:** `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\blundell1998initial-2_b.mjs`.

**Figures (11).** Model Card (1) nine steps from (2.3) through DIF, weak instruments, (4.4), SYS, CGLS, the Monte Carlo and labour demand, (2) graph of η_i and v_it entering the differenced and levels equations, the lagged levels and lagged differences as their instruments, and the estimators, (3) two formal plots: the T = 3 first-stage limit of the differenced equation from the result Card's formula against α (slider σ_η²/σ_v², readout at α = 0.9) beside the levels equation's 1/2, and the Table 2a means (model A, T = 4, N = 100) of GMM2(DIF) and GMM2(SYS) against true α with the unbiased line. Setting cards `|a` (AR(1) unrolled in time), `|a|b` (moment table of η_i and v_it), `|a|c`, `|a|e`, `|a|h`, `|a|h|a` (graphs of what is allowed to correlate and what is set orthogonal), `|a|d` (bars, 示意), `|a|g` (stacked system and Ω table for T − 1 = 3), `|a|g|a` (line E(η_i | y_i1) = φ y_i1 with a φ slider, 示意), `|a|g|b` (normal density, 示意).

**直觉.** No new section: the digest's 直觉 in all ten setting and assumption Cards was read and kept.

**Gates.** `zt-check --model blundell1998initial/2|b --charts`: 11 charts in 54 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key blundell1998initial`: 0/11 charts faulty. `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: `settings: all in the setting part`. `check-premises.mjs`: hits only in text outside the charts, unchanged by this pass.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 25 | 0 |
| `7\|e` | empirical | `7\|e\|d` | 2 | 3 |

32 cards in all. Gate: `explain-model.mjs check` 2 models, 32 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `7|e|a|3|a`: variant spec: the system GMM columns are read in the 解读 cards on the short- and full-sample estimates and on the level moment conditions
- `7|e|a|3|a|a`: variant spec: same equations as the short-sample system GMM, only the sample period changes
- `7|e|a|3|b`: variant spec: same equation as the baseline, only the sample period changes

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Claude's card checked:** draft 021 (解读 of `2|b|a|2|d`) says the levels first-stage limit printed as (1/2)(1-α)/(1-α²) (PDF p. 125, the print, and Fig. 4 plots that curve, 0.5 to 0.25) is 1/2 under stationarity. Right: with y_it = η_i/(1-α)+u_it and stationary u, Cov(y_i2, Δy_i2) = γ0-γ1 = σ_v²/(1+α) and Var(Δy_i2) = 2σ_v²/(1+α), so plim π̂ = 1/2 for every |α|<1; the printed expression equals 1/(2(1+α)) = π²Var(Δy_i2)/σ_v². The draft's displayed equation is a verbatim copy of the source card (which already carries the 误印 note) and its worked numbers (0.263, 0.0026, ratio about 100) recompute correctly. Left as it is.
