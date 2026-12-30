# Post-Digest Model Passes Report: `claessens2000separation`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 12 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3`. Scratch: `D:\zt-digest\_post\econ23\claessens2000separation\`.

**Source divisions** (`book.zh.md`): 摘要, 1. 引言, 2. 关于东亚所有权结构的文献, 3. 数据构建, 4. 变量定义, 5. 所有权结构案例, 6. 所有权与控制权分离, 7. 是什么决定了控制权的集中度？, 8. 裙带资本主义的证据, 9. 结论, 参考文献. No numbered subsections.

**Final top line** (Cards per branch): 1 §1 引言（含摘要）(8) · 2 §2 文献 (4) · 3 §3 数据构建 (59, with the empirical model) · 4 §4 变量定义 (14) · 5 §5 所有权结构案例 (5) · 6 §6 所有权与控制权分离 (5) · 7 §7 控制权集中度的决定因素 (13) · 8 §8 裙带资本主义的证据 (13, with the concept model) · 9 §9 结论 (2) · 10 术语表 (57) · 11 参考文献 (44). 219 Cards before, 225 after: six new section heads (§2, §3, §5, §6, §8, §9).

**Crossers.** All three digest groups were crossers. Group 1 (§1–§3): its head stays as §1 with 摘要 `1|c` and the §1 notes; the §2 chain (`1|c|4..6`, now `2|a..2|a|2`) and the §3 chain (`1|c|7..13`, now `3|a..3|a|6`) moved under new heads. Group 2 (§4–§6): its head became §4; the §5 note with its three cases (`2|a|6`, now `5|a`) and the §6 chain (`2|a|7..8`, now `6|a..6|a|1`) moved under new heads. Group 3 (§7–§9): its head became §7; the §8 chain (`3|a|6..10`, now `8|a..8|a|4`) and the §9 note (`3|a|11`, now `9|a`) moved. The Table 5 note (`3|a|a`) is discussed in §6 and went beside `6|a|1`. Every Finding moved beside the note that reports it (`1|c|2|a-b`, `3|a|3|b`, `4|a|2|b`, `4|a|3|a-b`, `4|a|4|a`, `7|a|a`, `7|a|1|a`, `7|a|4|a`, `7|a|5|a|a`, `7|a|5|b`, `8|a|a`).

**Models after the move:** `3|b` empirical (48 Cards, was `1|g`; it starts with the §3 sample), `8|b` concept (5 Cards, was `3|h`). No model Card edited.

**Leads** (all `rewrite`, no division has subdivisions): root index, structure Card `1|h`, heads `1`–`9` with source-form titles. Two Finding source lines made false by the moves were corrected: `3|a|3|b` (`[[…/1]] §3` → `[[…/3]] §3`) and `8|a|a` (`[[…/7]] §8` → `[[…/8]] §8`). No source contradictions found.

**Gates.** `check.mjs`: top line as above, "219 Cards before, 225 now", no fault. `zt-check --tree` (under the lock): no fault. `term-link relink` (3 Cards changed) then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-30).** Line numbers match the bilingual source of `cited/plan.json` (745 lines), not `book.zh.md`. Map: one entry per section heading. Retargeted 64 `另见` Links in 32 Cards (§2 lines 1 → 2: 34, §3 lines 1 → 3: 25, §6 lines 4 → 6: 5), 40 already right, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | empirical | `3\|b\|d` | 1 | 5 |
| `8\|b` | concept | `8\|b\|b` | 0 | 1 |

9 cards in all. Gate: `explain-model.mjs check` 2 models, 9 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `3|b|a|4|d`: the card matches Table 7, which marks only Indonesia (0.241), Malaysia (0.308) and Taiwan (0.278) significant at 5% and leaves Hong Kong 0.212, Korea 0.139 and Japan -0.204 unmarked; the text says the same. The doubt that these would be significant with all sample firms rests on per-country n that the paper does not report for the correlations (age data may cover fewer firms), so it cannot be decided; the 解读 card already states the check as conditional.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey claessens2000separation` then `-PlanOnly`: `ok  claessens2000separation changed 9 added 28 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
