# Post-Digest Model Passes Report: `helpman2004export`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=3 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=7, same_true=0, synced_terms=0 / 20 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3` (made by the main session). Agent D of the helium40 run, live box, all writes under `lockrun.mjs`.

**Source divisions** (`book.zh.md`, bilingual file scholar:5789): 引言 (no heading, no separate 摘要); §I 理论框架 (§I.A 出口与FDI销售额, §I.B 可检验的推论); §II 数据 (§II.A 国际商务的构成, §II.B 临近—集中变量, §II.C 离散度指标); §III 模型设定与结果; §IV 结论; 参考文献. The paper has no appendix.

**Final top line** (Cards in each branch): `1` 引言 (28); `2` §I 理论框架 (48); `3` §II 数据 (45); `4` §III 模型设定与结果 (64); `5` §IV 结论 (1); `6` 术语表 (64); `7` 参考文献 (26). Total 277 Cards: 276 before, plus the one §II summary that the demote made.

**Crossers and how they were settled.** The digest had three groups. Group 1 held 引言, §I and §I.A: its intro chain stayed under `1` with the Table 1 model `1|e` and its three Findings beside the Table 1 note `1|c|1`. The §I preamble chain (now `2|a`–`2|a|4`), the formal model (now `2|b`) and the §I.A chain (now `2|c`) moved under Card `2`. Group 2 held §I.B and §II: its Card `2` became the §I lead with the §I.B chain (`2|d`). The §II overview note went to the top line, and the §II.A, §II.B and §II.C chains and the dispersion model (now `3|e`) became its Side branches. Its two Findings went beside the Amadeus note and the figure 2–3 note. Group 3 held §III and §IV: its Card `4` became the §III head, the 13 §III Findings went beside the notes for Tables 3, 4 and 5 and for the outlier and control-variable notes, and the §IV note became the top Card `5`.

**Model Cards after the move.** `helpman2004export/1|e` (empirical, 引言), `helpman2004export/2|b` (formal, §I), `helpman2004export/3|e` (empirical, §II.C dispersion measures, under the §II lead), `helpman2004export/4|b` (empirical, §III). All are whole and unedited.

**Leads written.** Demote: `3` (§II). The old overview note is now `3|a`, the first Side branch, and it keeps its title. Rewrite: `1` (引言), `2` (§I lead), `4` (§III head), the structure Card `1|i`, and the root index. The §IV Card `5` got the title `IV. 结论：…` (body unchanged).

**Source corrections.** None found. The numbers used in the leads (15%, 3,202 firms, 55,339 and 15,148 firms, beta −0.26 and −0.27) come from the Cards and agree with the source.

**Gates.** `check.mjs helpman2004export org/helpman2004export.tree.json`: top line as above, `276 Cards before, 277 now` (the demote). `zt-check --tree helpman2004export` (under the lock): `no fault`. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual file (scholar:5789, 699 lines), and `map.json` uses its headings. 62 place lines: 30 retargeted (§I → `2|a` 6, §II.A → `3|b` 4, §II.B → `3|c` 6, §II.C → `3|d` 4, §III → `4|a` 10), 32 unchanged (引言 lines already on `1`), 0 kept as finer. 9 Cited Cards edited. No line lacked a number, and no place line lacked a `另见` Link (addlink plan: 0 lines). Gates after: relink `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree` reported `no fault`.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (made by the main session). Agent ill-D of the helium40 run, live box, all writes under `lockrun.mjs`.

**Head.** `helpman2004export/2|b` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\helpman2004export-2_b.mjs`.

**Figures (8).** Model Card: the order of the firm's choices, the causal structure, and two formal plots: the paper's Figure 1 (three profit lines and their cutoffs) with a slider for $\tau$, and the relative export sales of eq. (7) against $\tau$ with sliders for $k$ and $\varepsilon$ (示意, the theory part gives no parameter values). Setting cards `|a`, `|a|b`, `|a|b|a`, `|a|c`, `|a|d`, `|a|e`, `|a|f`: one figure each (the entry tree, the profit lines, the cost ranking, the factor-price equalization and excluded modes, the Pareto density with a $k$ slider, the path from eqs. (8)–(9) to (10), the four conditions). No digest axis chart existed.

**直觉.** 1 rewritten: `|a|b` (the old one held a Link). All other setting cards kept their 直觉. The model has no 定义 part.

**Gates.** `zt-check --model --charts`: 8 charts in 30 cards, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs`: 0 lint faults, 0 render failures. `qa-box.mjs --key helpman2004export`: 0 / 8 charts with a fault. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree", with one older balance advice line (`H|a|b` states 12 things).

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|e` | empirical | `1\|e\|c` | 1 | 2 |
| `2\|b` | formal | `2\|b\|c` | 10 | 1 |
| `3\|e` | empirical | `3\|e\|d` | 1 | 3 |
| `4\|b` | empirical | `4\|b\|d` | 1 | 4 |

27 cards in all. Gate: `explain-model.mjs check` 4 models, 27 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: restates eq (1); the equation is explained at the card under helpman2004export/2|b|a|b|a

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `1|e|a|4|c`, `1|e|a|4|d` and the structure table of `1|e`: the location reference gave the multinational row's cell 0.537(14.432), which is a table-parse residue. It now gives the row's own cell: 0.388(9.535) for the nonmultinational exporter and 0.150(3.694) for the coefficient difference (Table 1).
- **Left as it is:** standard errors in `3|e|a|5|b`–`3|e|a|5|e` and `4|b|a|5|b`, `4|b|a|5|c` (notgiven list). Table 2 prints plain correlations, and Table 4 prints beta coefficients beside the variables' means and standard deviations. Neither table prints a standard error or a t statistic.
- **Left as it is:** `2|b|a|b` (stale list, says 假设 2 while it links to 假设 1). The "（见假设 2）" refers to the numeraire assumption 2|b|a|c, which is 假设 2 and is the source of w = 1. The Link to 假设 1 is for inequality (1). The number is not stale.
