# Post-Digest Model Passes Report: `acemoglu2020robots`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=3 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=8, same_true=0, synced_terms=0 / 20 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "acemoglu2020robots", "stage": "post-import", "model": "acemoglu2020robots/1|d", "reason": "Potential import cycle withheld: calibration card 1|d|a|3|a cites 1|e", "detail": "acemoglu2020robots/1|d|a|3|a cites [[acemoglu2020robots/1|e]] for β̂_L = -0.39 (1|e|a|5|g) and β̂_W = -0.77 (1|e|a|5|h). Wiring 依赖 would create a transitive import cycle because 1|e|a|5|g -> 1|e|a|3|f -> 1|e|a|3 -> 1|e|a|2 -> 1|e|a|1 -> 1|d|a|1|d / 1|d|a|2|a. Left as prose 引自 [[acemoglu2020robots/1|e]] for owner decision."}`
- `{"key": "acemoglu2020robots", "stage": "post-import", "model": "acemoglu2020robots/2|b", "reason": "Partial restatement of eqs (15)-(16) in 2|b|a|b after wiring 1|e|a|b", "detail": "acemoglu2020robots/2|b|a|b now rests on 1|e|a|b (which defines eqs 15-16), while still retaining the full formulas in items 5-9 alongside industry-specific items 10-13 (CBP, NBER-CES, BEA-IO, Comtrade). Retained untouched to preserve equations; owner may optionally slim items 1-9 to a variant later."}`
- `{"key": "acemoglu2020robots", "stage": "post-import", "model": "acemoglu2020robots/1|d", "reason": "Potential import cycle withheld: calibration card 1|d|a|3|a cites 1|e", "detail": "acemoglu2020robots/1|d|a|3|a cites [[acemoglu2020robots/1|e]] for β̂_L = -0.39 (1|e|a|5|g) and β̂_W = -0.77 (1|e|a|5|h). Wiring 依赖 would create a transitive import cycle because 1|e|a|5|g -> 1|e|a|3|f -> 1|e|a|3 -> 1|e|a|2 -> 1|e|a|1 -> 1|d|a|1|d / 1|d|a|2|a. Left as prose 引自 [[acemoglu2020robots/1|e]] for owner decision."}`
- `{"key": "acemoglu2020robots", "stage": "post-import", "model": "acemoglu2020robots/2|b", "reason": "Partial restatement of eqs (15)-(16) in 2|b|a|b after wiring 1|e|a|b", "detail": "acemoglu2020robots/2|b|a|b now rests on 1|e|a|b (which defines eqs 15-16), while still retaining the full formulas in items 5-9 alongside industry-specific items 10-13 (CBP, NBER-CES, BEA-IO, Comtrade). Retained untouched to preserve equations; owner may optionally slim items 1-9 to a variant later."}`

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3` (taken by the main session before the helium40 organize run).

**Source divisions** (`book.zh.md`): 摘要 and I. 引言, II. 机器人、就业与工资：一个模型 (A–C), III. 数据 (A–C), IV. 行业相关性, V. 机器人对各通勤区的影响 (A–G), VI. 工具变量估计与本地及加总含义 (A–B), VII. 结语. The source prints no appendix (the appendix tables A1–A34 are online).

**Final top line** (own Cards per top Card): `/1` I. 引言 (18, with the structure Card `/1|m`) · `/2` II (39) · `/3` III (6) · `/4` IV (50) · `/5` V (92) · `/6` VI (24) · `/7` VII. 结语 (4) · `/8` 术语表 (76) · `/9` 参考文献 (54). Card count 361 → 364 (three demotes).

**Crossers.** Group 1 held 摘要, §I, §II and §III: §II.A–C and §III.A–C moved under new §II and §III leads, §II.A and §III.A keep their note chains. Group 4 held §VI and §VII, and the figure Cards 8–10 that §V.G discusses: §VII became its own top Card, the figure Cards stand beside the §V.G notes, and 脚注 30 (§VI.B) moved from the §VII note to the §VI.B aggregate-effect note. Table 7 (printed at the end of §V) moved to §VI.A. Group 3's §V chain was cut into §V.A–G Side branches. Every Finding Card now stands beside the note that reports it (by table, footnote and number).

**Leads.** demote: `/2` (§II, old head 封闭均衡模型设定 opens §II.A), `/3` (§III, old head IFR 机器人数据 opens §III.A), `/7` (§VII over the three conclusion notes). rewrite: `/1` 引言, `/4` IV (no subsections, group wording removed), `/5` V, `/6` VI, the structure Card `/1|m` and the root index.

**Model Cards** (none edited): `acemoglu2020robots/2|d` (formal, 28 Cards, level 2 under §II), `acemoglu2020robots/4|b` (empirical industry model, 30 Cards, level 2 under §IV), `acemoglu2020robots/5|i` (empirical commuting-zone IV model, 54 Cards, level 2 under §V). The call that could go the other way: `/5|i` draws its design from §II.C and §III.C, but its estimates start in §V, so it is filed under §V.

**Source corrections.** None.

**Gates.** `check.mjs`: top line as above, "361 Cards before, 364 now", no other fault. `zt-check --tree acemoglu2020robots`: no fault. `term-link relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source (`cited/plan.json` source 5279). 167 place lines: 90 `另见` Links retargeted from old group Cards to the note or section Card of their line (34 Cards), 0 kept, 0 without a line number. 77 place lines had no `另见` Link: addlink added one to each (29 Cards). After the edits: relink `-PlanOnly` cards_changed 0, complete true, cards_refused 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session before the helium40 illustrate run).

**Head.** `acemoglu2020robots/2|d` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\acemoglu2020robots-2_d.mjs`.

**Figures (4).** Model Card: three parts (the order of choices in a commuting zone with steps and the order of solution by chapter; the causal graph from $d\theta_i$, $\ell_{ci}$ and $\pi_c$ through exposure and the displacement, productivity and composition effects to local labour demand, $d\ln L_c$, $d\ln W_c$ and the national spillovers; the comparative statics: a d3-axis plot of the closed-economy coefficients (5)–(6) on exposure against $\pi_c$ at the calibrated α = 0.67, ψ = 0.02, $\gamma_M/\gamma_L$ = 3, ε = 0.17 with an η slider and $\pi_0$ = 0.3 marked, the table of national effects from §VI, and four panels). Setting cards: `|a` production and consumption of a closed zone (graph) and the task line with $\theta_i$; `|a|b` the robot supply curve $R^M_c \propto M_c^{\eta}$ (示意, η slider) and the four restrictions; `|a|e` the open-economy demand (Armington varieties, traded goods, non-traded services).

**直觉 (4).** Rewritten on `|a`, `|a|b`, `|a|e` and the 定义 part `|a|c` (the digest versions carried "补：书中未写" notes).

**Gates.** `zt-check --model --charts`: 4 charts in 28 cards, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key`: 0/4 charts faulty. `term-link relink`: 2 cards changed, 2 links added; then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `check-settings.mjs`: settings all in the setting part, as a dependency tree (the balance advice on `|a` predates this pass).

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|d` | formal | `2\|d\|c` | 10 | 2 |
| `4\|b` | empirical | `4\|b\|c` | 1 | 3 |
| `5\|i` | empirical | `5\|i\|d` | 1 | 5 |

25 cards in all. Gate: `explain-model.mjs check` 3 models, 25 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** the ratio entries of `5|i|a|5` and `5|i|a|6`. They are standard errors from the tables. The one entry below 1 (`5|i|a|6|b`, .006 with .070, Table 4 panel A column 2) is correctly called not significant.
- **Left as it is:** `5|i|a|6|d` (notgiven list). Its value is the p-value of the equality test (.42, Table 5 panel A column 2), and the table gives no standard error for it.
