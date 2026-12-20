# Post-Digest Model Passes Report: `spence1973job`

- Owner: Xingtong Chen
- Generated: 2026-12-19 21:38 UTC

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

## Post-digest Stage 1: literature organize (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`.

**Source divisions.** §1 Introduction, §2 Hiring as investment under uncertainty, §3 Applicant signaling, §4 Informational feedback and the definition of equilibrium, §5 Properties of informational equilibria, §6 The informational impact of indices, Conclusions. No appendix and no printed reference list.

**Top line (Cards).** 1 §1 引言 (5) · 2 §2 不确定性下的雇用作为投资 (44, with the model) · 3 §3 求职者信号传递 (7) · 4 §4 信息反馈与均衡的定义 (3) · 5 §5 信息均衡的性质 (8) · 6 §6 指标的信息影响 (4) · 7 结论 (1) · 8 术语表 (39). The tree has no Cited list, and none was made.

**Model Card.** `spence1973job/1|c` is now `spence1973job/2|b` (37 Cards, level 2, filed under §2, where its source starts).

**Crossers.**
- Old group 1 held §1 to §3: split into top Cards 1, 2 and 3.
- Old group 2 held §4 to §6 and the conclusion: split into top Cards 4, 5, 6 and 7. The old head became the lead of §5.
- The footnote 7 Card moved from §4 to the note that holds its marker, `spence1973job/3|a|2|a` (§3).

**Leads.** Rewritten: 1 and 5. New summary Cards: 2, 3, 4 and 6 (108 Cards became 112). The structure Card `1|d` and the root index are rewritten.

**Source corrections.** `3|a|2|a`: the source line and the opening sentence said "§4 脚注 7"; the marker stands in §3 and the note is printed in §4. No number of a non-model Card is missing from the source.

**Gates.** Relink: `ok` true, `complete` true, `cards_changed` 0, `links_added` 0, `cards_refused` 0. PlanOnly: the same. `zt-check --tree spence1973job`: no fault, exit 0. `check.mjs`: "108 Cards before, 112 now", explained by the four new leads.

## Post-digest Stage 2: illustrate (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-illustrate-20261219.sqlite3`.

**Model.** `spence1973job/2|b`, module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\spence1973job-2_b.mjs`: 17 figures, 1 new 直觉 (the equilibrium definition `2|b|a|f`; the other setting Cards kept theirs).

**Axis charts.** Computed from Table I (products 1 and 2, costs y and y/2): the wage schedule with both cost lines (`|a|g`), general cost slopes (`|a|g|a`), the separating interval 1 < y* < 2 (`|a|1|b`, Figure III), the net income of group II against 2 − q1 (`|a|1|c`), the zero-education case y* > 2q1 (`|a|2|a`, Figure IV), the all-signal case y* < 1 − q1 (`|a|2|b`), the map of the three equilibria over (q1, y*) (Model Card part 3, `|a|2`), and the two gender cases (`|a|3|a|b`, `|a|3|b`, Figures VI and VII).

**Gates.** `zt-check --charts`: 17 charts in 37 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs`: 0 of 17 charts with a fault. Relink and PlanOnly: `cards_changed` 0, `cards_refused` 0, `complete` true.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `/2|b` | formal | `/2|b|c` | 6 | 5 |

12 cards in all. Gate: `explain-model.mjs check` 0 faults; term-link plan: no change; `zt-check --tree` "no fault"; the formal models' other checks as before.
