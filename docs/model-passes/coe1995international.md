# Post-Digest Model Passes Report: `coe1995international`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 14 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work folder `D:\zt-digest\_post\econ40\coe1995international\`.

**Source divisions** (`book.zh.md`): 摘要, 1. 引言, 2. 理论, 3. 数据, 4. 经验发现, 5. 结语, 附录 A：数据来源与定义, 附录 B：额外估计结果. No section has numbered subsections.

**Final top line** (Cards per branch): `1` 1. 引言 with the abstract (8, holds the structure Card `1|k`) · `2` 2. 理论 (13, model `2|b`, level concept) · `3` 3. 数据 (12) · `4` 4. 经验发现 (91, empirical model `4|b`) · `5` 5. 结语 (5) · `6` 附录 A (14) · `7` 附录 B (15) · `8` 术语表 (74) · `9` 参考文献 (22). 252 Cards before, 255 after (three new Cards: §2, §3, 附录 A).

**Crossers.** Group 1 held the abstract and §1–§3. It kept the abstract and §1 at `1`. Its §2 notes (`1|c|5..1|c|9`) and the theory model `1|d` went under a new §2 Card. Its §3 notes (`1|c|10..1|c|14`) went under a new §3 Card. Table 1 is printed at the end of §2 but discussed in §3, so its note opens the §3 chain. Group 3 held §5 and Appendix A. It kept §5 at `5`, and its Appendix A notes (`3|a|3..3|a|7`, with the Table A.1–A.7 Cards) went under a new 附录 A Card. Group 2 (§4) and group 4 (附录 B) were single divisions. The 27 findings moved beside the notes that report them: the §3 findings beside `3|a|1` to `3|a|4`, the §4 findings beside `4|a|3`, `4|a|4` (with its footnote Cards 8–9 and 10), `4|a|5` and `4|a|6`, the 附录 B findings beside `7|a` to `7|a|3`. The six §3 findings' source lines named the old group Card (`[[…/1]] §3`), which became the §1 Card: they now read `来源：[[coe1995international]] §3`.

**Leads.** All `rewrite`: `1`, `4`, `5`, `7` (old group or section summaries) and the new `2`, `3`, `6`. No division has numbered subsections, so no Card has a 小节索引. The root index and the structure Card `1|k` were rewritten to the seven divisions.

**Source corrections.** None needed. (Note `3|a` already records that Table 1's third column header is printed as $S^{f}_{1990}/S^{d}_{1971}$ and should read $S^{f}_{1990}/S^{f}_{1971}$.)

**Gates.** `check.mjs`: top line as above, "252 Cards before, 255 now", no fault. `zt-check --tree coe1995international`: no fault (run under the lock after "changing read view"). `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json` (scholar file 5733). Map: 摘要 and §1→`1`, §2→`2`, §3→`3`, §4→`4`, §5 and 致谢→`5`, 附录 A→`6`, 附录 B→`7`. 14 place lines retargeted (12 §2 lines from `1` to `2`, 2 附录 A lines from `5` to `6`), 62 already right, 0 without a line number, 5 Cards edited. No place line lacked a `另见` Link. Relink and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

**Digest charts redrawn with the kit (2026-12-26).** The hand-made digest chart of `coe1995international/2|b|a|1` (HTML-wrapped svg, flagged `svg-only` and other lint or geometry faults in `qa/bad.txt`) was rebuilt with the chart kit of zt-model-illustrate (module `D:\zt-digest\_post\econ40\redraw-R2\mods\coe1995international.mjs`, previewed with 0 faults in light and dark) and written under the econ40 write lock (tag `redraw-R2`). Only the ```chart fence changed in each Card. The R&D transmission diagram is now a kit graph with two kit panels for the trade extremes; the import share is typeset as $m_i$. Gates: `qa-box.mjs --key coe1995international`: 1 chart, 0 faults, every redrawn Card a kit chart with no lint. `term-link -Step relink` and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree coe1995international`: "no fault".

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | concept | `2\|b\|b` | 1 | 1 |
| `4\|b` | empirical | `4\|b\|c` | 1 | 7 |

12 cards in all. Gate: `explain-model.mjs check` 2 models, 12 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `4|b|a|3|a`: Uniform-slope variant of the same pooled design; its coefficients are compared in the baseline-spec card.
- `4|b|a|3|b`: Adds the G7 slope only; its 0.134 increment is compared in the card on 4|b|a|5|c.
- `4|b|a|3|c`: Same design with 15% depreciation; the robustness is summarised in the model's 直觉 card and the card on 4|b|a|5|d.
- `4|b|a|3|d`: Same design with 15% depreciation; no new source of variation.
- `4|b|a|3|e`: Baseline with 15% depreciation; its 0.197 coefficient is read in the cards on 4|b|a|5|d and 4|b|a|8|h.
- `4|b|a|3|f`: Adds year dummies to the baseline; its 0.122 coefficient is read in the card on 4|b|a|7|d.
- `4|b|a|3|g`: Time-trend interactions on the baseline; its path is explained in the card on 4|b|a|7|d.
- `4|b|a|3|h`: 1981 break on the baseline; its 0.050 post-break coefficient is read in the card on 4|b|a|7|d.
- `4|b|a|3|i`: Output specification with free K and L slopes; its returns-to-scale result is cited in the TFP-definition card.
- `4|b|a|3|j`: Output specification variant; no new source of variation.
- `4|b|a|3|k`: Output specification variant; no new source of variation.
- `4|b|a|3|l`: Output specification variant; no new source of variation.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `4|b|a|7|d`, `4|b|a|7|e`, `7|a|2`: Appendix B (English text and Table B.1 agree) says the G7 domestic R&D elasticity falls from 0.179 to 0.103 under eq. (v) and falls in the 1980s under eq. (vi); these are the G7 difference terms alone. Recomputed totals: eq. (v) (0.041+0.183)+(0.005-0.004)T rises from 0.225 (1971) to 0.244 (1990); eq. (vi) 0.060+0.162=0.222 rises to 0.291 after 1981. The statements stay attributed to the paper; each card now carries the short check with these totals (原文如此).
- **Left as it is:** standard errors in 11 cards (`4|b|a|5|b`-`5|g`, `7|b`, `7|c`, `8|b`, `8|d`, `8|e`): footnote 8 says the coefficient standard errors are not reported, by the convention for cointegrating equations; the tables' "Standard error" row is the regression's standard error, not a coefficient's, so 表中没有给出 is correct.
