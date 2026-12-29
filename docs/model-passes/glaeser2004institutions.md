# Post-Digest Model Passes Report: `glaeser2004institutions`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=594, same_true=8, synced_terms=0 / 61 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\glaeser2004institutions\`.

**Source divisions** (`book.zh.md`): 标题与摘要, 1. 引言, 2. 制度的衡量, 3. 政治制度、人力资本与经济增长, 4. 1960 年后贫困国家的政治与增长, 5. 工具变量, 6. 从教育到制度, 7. 结论, 附录. 变量定义. Table 3 is printed in §3 but discussed in §2; Table 9 is printed in §5 but discussed in §4; Table 12 is printed in §7 but discussed in §6. Each stays with the section that discusses it.

**Final top line** (Cards per branch): 1 §1 引言 (8) · 2 §2 (47, with the indicator Model Card) · 3 §3 (63, with the OLS Model Card) · 4 §4 (10) · 5 §5 (83, with the IV Model Card) · 6 §6 (44, with the panel Model Card) · 7 §7 (9, with the conceptual Model Card) · 8 附录 (1) · 9 术语表 (59) · 10 参考文献 (49). 368 Cards before, 372 after: four new heads (§1, §3, §4, §7).

**Crossers.** All three digest groups crossed divisions. Group 1 (摘要–§3): its head became the §2 lead (most notes); the abstract and §1 notes and the structure Card went to a new §1 head, the §3 notes and the OLS Model Card to a new §3 head. Group 2 (§4–§5): its head became the §5 lead; the §4 chain and its four Findings went to a new §4 head. Group 3 (§6–附录): its head became the §6 lead; the §7 notes and the opportunity-set Model Card went to a new §7 head. The appendix note, which the digest had filed under the last §7 note, became the 附录 top Card, retitled "附录. 变量定义：十项制度指标与九项其他变量的来源与定义" (its text unchanged). Every Finding and Event stands beside the note that reports it.

**Models after the move:** `2|b` empirical (制度指标的波动性与持久性, §2), `3|b` empirical (跨国 OLS 增长回归, §3), `5|b` empirical (殖民工具变量与 2SLS, §5), `6|b` empirical (五年间隔面板回归, §6), `7|b` conceptual (制度机会集, §7). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b` (event list rebuilt with the new addresses, appendix line added), heads `1`–`7` (`2`, `5`, `6` were digest group summaries; `1`, `3`, `4`, `7` new). Corrections a move made false: the `来源` lines of five Findings (`1|a|1|a|b` in §1, `4|a|a`, `4|a|1|a`, `4|a|1|b`, `4|a|3|a|a` in §4) linked a group head that now leads another section; they now link the tree root. No source contradictions found.

**Gates.** `check.mjs`: top line as above, "368 Cards before, 372 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json` (file 5351). Map: section Cards, the appendix Card, and the notes of Tables 1–5, 9 and 12 where those tables are printed away from their section. Retargeted 83 `另见` Links in 38 Cards, kept 0, already right 49–64, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | empirical | `2\|b\|d` | 1 | 4 |
| `3\|b` | empirical | `3\|b\|d` | 1 | 4 |
| `5\|b` | empirical | `5\|b\|e` | 1 | 5 |
| `6\|b` | empirical | `6\|b\|d` | 1 | 3 |
| `7\|b` | concept | `7\|b\|b` | 0 | 1 |

26 cards in all. Gate: `explain-model.mjs check` 5 models, 26 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|b|a|3|b`, `3|b|a|6|e|b`, `3|b|c`: the phrases "同期均值回归", "均值回归" and "滞后十年均值回归" mean a regression on averages, but they carried a Term link to 均值回归 (mean reversion, `9|x`). Section 3 of the paper uses period averages of institutional quality and regresses 10-year growth on the previous decade's average. The phrases now read "对同期均值作回归的结果", "的均值作回归" and "以滞后十年均值作回归的检验", so the wrong Term link is gone and the text no longer matches the term.
- **Left as it is:** ratio entries `3|b|a|5|f`, `3|b|a|5|g`, `3|b|a|5|h`, `3|b|a|5|i`, `3|b|a|6|c`, `3|b|a|7|b`, `3|b|a|7|e`: the numbers under 标准误 are the robust standard errors in parentheses of Tables 4, 5 and 6, and every card says the estimate is not significant (无显著关联 / 不显著), which agrees with the tables (no superscript).
- **Left as it is:** notgiven entries `2|b|a|5|d`, `2|b|a|5|e`: Table 3 is a correlation matrix with significance superscripts only. It prints no standard error or t statistic for 0.0279 and -0.0649.
