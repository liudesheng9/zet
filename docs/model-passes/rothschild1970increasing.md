# Post-Digest Model Passes Report: `rothschild1970increasing`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** §I 引言 (subsections 1–4), §II 积分条件 (1–4), §III 分布函数的偏序 (1–6), §IV 均值-方差分析; then 致谢 and REFERENCES in the bilingual source (book.zh.md ends at §IV, and the digest has no 致谢 Card).

**Final top line (Cards per top Card).** `1` I. 引言 (8, with the structure Card `1|f`), `2` II. 积分条件 (34, with the formal model `2|e` of 27 Cards), `3` III. 分布函数的偏序 (9), `4` IV. 均值-方差分析 (7), `5` 术语表 (36), `6` 参考文献 (9).

**Crossers.** Group `1` held §I–§III in one Direct chain `1|c…1|c|18`. It was cut at the section borders: `1|c|6` (II.1) and `1|c|12` (III.1–III.2) became the heads of §II and §III on the top line, and every subsection card became a Side branch of its section, in source order (a subsection with several Cards keeps its Direct chain: II.4, III.5, III.6, and I.4 with the notation Card). The model `2|e` (formerly `1|d`) is filed under §II, where it starts (s02.md:5). Group `2` (§IV) was already one section.

**Leads.** `1` rewritten (old text was the group summary of §I–III). `2` and `3` demoted: new summary leads, with the old heads kept as `2|a` (II.1) and `3|a` (III.1–III.2). `4` retitled to the section form and its group wording corrected. The root index and the structure Card `1|f` were rewritten to the new top line. No source correction was needed.

**Gates.** `check.mjs`: no fault, "102 Cards before, 104 now" (the two demotes). `zt-check --tree rothschild1970increasing`: no fault. `term-link relink`: cards_changed 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The place-line numbers count lines of the bilingual source (cache file 5831), so `map.json` uses its headings. Retargeted 0, kept 4 (same target, §IV `4`). Added 8 Links to lines that had none (2 Cards: §II.4 `2|d`, §III.5 `3|d`, §I.4 `1|e`). 10 lines from the 致谢 section (lines 941–943, in 6 Cards) were left without a Link, because no Card of the tree holds the acknowledgements. 0 lines without a line number. Relink and `zt-check` gates clean afterwards.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`.

**Head.** `rothschild1970increasing/2|e` (formal, mathematical; no game). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rothschild1970increasing-2_e.mjs`. The model had no chart before; the digest's four **直觉** sections were rewritten (the `|a|d` one named a result of 第 2 章).

**Figures (5 charts, 9 parts) and 直觉 (4).**
- Model Card `2|e`: (1) 论证顺序, a stepped sequence from the four intuitions through the definitions to chapters 1–3; (2) 三种风险序的蕴涵, a graph of MPS sequences, $\leqslant_I$, $\leqslant_u$, $\leqslant_a$ (the Theorem 2 cycle and Theorem 1 a/b) and $\leqslant_u \Rightarrow \leqslant_V$; (3) 均值-方差的边界, two d3-axis plots computed from footnote 14's $F(x;a,c)$ for $(0.2,0.3)$ and $(0.15,1.42291)$ (equal means, variances 1.465 against 1.376): the two CDFs and the integral of $F_2-F_1$, which changes sign at $y\approx 2.354$.
- `|a` 设定: the four answers as panels and a plot of answer 3 (triangular $f$, $g=\tfrac12+\tfrac12 f$, 示意) + 直觉.
- `|a|b` 假设 1: a plot of admissible bounded concave $U$ on $[0,1]$ (increasing, decreasing, hump, kinked; 示意) and the three conditions + 直觉.
- `|a|c` 定义 MPS: part 1 stacked plots of $f$ and $g=f+s$, $S=G-F$ (single crossing at $z$), $T(y)$ with (6)–(7), computed from (3) with $f=1$, $a=t=0.1$, $d=0.2$, $b=0.5$, $e=0.3$, $\alpha=0.6$, $\beta=0.4$ (named ticks); part 2 a stem plot of the discrete $\gamma_k$ of (4.i)–(4.ii) + 直觉.
- `|a|d` 定义 three orders: panels of $\leqslant_I$, $\leqslant_u$, $\leqslant_a$ and the table of the finite transition matrix with (14′), (15′), (16) + 直觉.

**Gates.** `preview.mjs`: 0 faults. `apply.mjs --write` (under lockrun): written 5, errors 0. `zt-check --model 2|e --charts`: 5 charts in 27 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model 2|e`: 0 lint faults, 0 render failures, light and dark looked at. `qa-box.mjs --key rothschild1970increasing`: 0/5 charts faulty. `term-link relink`: cards_changed 3, links_added 6, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `check-settings.mjs 2|e`: settings all in the setting part, as a dependency tree. `check-premises.mjs`: 2 hits, both in text this pass did not change (`|a` 说明 names (1); `|a|2|c|a` 思路 names (17)).

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | formal | `2\|e\|c` | 4 | 7 |

12 cards in all. Gate: `explain-model.mjs check` 1 models, 12 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|e|a|b`: assumption with no display equation; its three conditions are read in the 解读 of (2) and the model 直觉 card
