# Post-Digest Model Passes Report: `claessens2002disentangling`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 15 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3`. Scratch: `D:\zt-digest\_post\econ23\claessens2002disentangling\`.

**Source divisions** (`book.zh.md`): 摘要 with the unheaded 引言; I. 样本选择与数据 (A 样本选择, B 所有权与控制权定义, C 样本特征, D 估值指标); II. 所有权与控制权集中度及其对公司价值的影响 (A 图形证据, B 回归结果, C 稳健性检验 with C.1 考虑集团效应, C.2 分经济体结果 and Table VI, C.3 反向因果关系); III. 所有者类型与分离所有权和控制权的机制; IV. 结论; 参考文献.

**Final top line** (Cards per branch): 1 引言（含摘要）(11) · 2 §I 样本选择与数据 (72, with the empirical model `2|e`) · 3 §II (41, with the concept model `3|d`) · 4 §III (14) · 5 §IV (4) · 6 术语表 (67) · 7 参考文献 (23). 231 Cards before, 233 after: two new heads (§IV `5`, §II.C `3|c`).

**Crossers.** All four digest groups were crossers. Group 1 (引言 + §I.A–B): head stays as 引言; the §I.A chain (now `2|a..2|a|3`) and §I.B chain (now `2|b..2|b|3`) moved under §I. Group 2 (§I.C–D + §II.A): its head became §I; the §II.A chain (now `3|a..3|a|2`) moved under §II. Group 3 (§II.B–C.2): its head became §II; the C.1 chain and the C.2 note moved under the new §II.C lead `3|c`. Group 4 (Table VI, C.3, §III, §IV): its head became §III; the Table VI notes joined the C.2 chain (`3|c|b|1..3`), the C.3 note became `3|c|c`, the §IV chain went under the new head `5`. Every Finding moved beside the note that reports it.

**Models after the move:** `2|e` empirical (43 Cards, was `1|g`; it starts with the §I sample), `3|d` concept (5 Cards, was `2|i`; the §II hypotheses). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|h`, `1`, `2` (with 小节索引 A–D), `3` (小节索引 A–C), `3|c` (小节索引 C.1–C.3), `4`, `5`. Sentences made false by the moves, corrected: `3|c|b` "该表本身列于下一组" → "该表的说明见本卡之后的卡片"; Finding source Links pointing at the wrong section head (`2|a|3|a|a`, `2|a|3|b`, `2|b|1|b` → `2`; `3|a|1|a` → `3`; `3|c|b|2|a|a`, `3|c|b|2|b`, `3|c|b|2|c` → `3`). No source contradictions found.

**Gates.** `check.mjs`: top line as above, "231 Cards before, 233 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-30).** Line numbers match the bilingual source of `cited/plan.json` (702 lines), not `book.zh.md`. Map at subsection level (§I.A–D, §II.A–C.3, Table VI). Retargeted 46 `另见` Links in 12 Cards, 40 already right, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | empirical | `2\|e\|d` | 1 | 6 |
| `3\|d` | concept | `3\|d\|b` | 0 | 1 |

10 cards in all. Gate: `explain-model.mjs check` 2 models, 10 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `2|e|a|7|b`, `2|e|a|6`: stars that disagree with t values are the paper's own (the text also calls the Table IV high-divergence dummy -0.1260 significant at the one percent level, with SE 0.0552, |t| about 2.28). Indonesia's wedge -0.0133 (0.0059, |t| about 2.25) and Table V's -0.1416 (0.0627) and -0.1387 (0.0583) carry 'a' but reach only the 5% level; notes with the check were added. `2|e|a|5|d` already carried this check and the limitation card `2|e|c` lists all the mismatches; no card calls an estimate significant that the paper does not.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey claessens2002disentangling` then `-PlanOnly`: `ok  claessens2002disentangling changed 10 added 42 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
