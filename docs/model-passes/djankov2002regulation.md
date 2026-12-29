# Post-Digest Model Passes Report: `djankov2002regulation`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=16, same_true=0, synced_terms=0 / 31 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\djankov2002regulation\`.

**Source divisions** (`book.zh.md`): 摘要 (title page "进入管制"), 一、引言, 二、数据 (A. 数据库构建, B. 变量定义; the headings "1. 筛选程序" to "5. 环境相关要求" are rows of Table I, not divisions), 三、基本结果, 四、谁从管制中获得租金？ (Tables IV and V in the text), 五、谁在管制进入？, 六、结论. No appendix (the country data appendix is "available from the authors").

**Final top line** (Cards per branch): 1 §一 引言 (20, with the two conceptual Model Cards) · 2 §二 数据 (13) · 3 §三 (48, with the empirical Model Card) · 4 §四 (59) · 5 §五 (55) · 6 §六 (2) · 7 术语表 (53) · 8 参考文献 (38). 284 Cards before, 286 after: two new heads (§一, §六).

**Crossers.** Group 1 (§一–§二): its head became the §二 lead (most notes); the §一 notes, the two theory Model Cards and the structure Card went to a new §一 head; the §二 chain was cut into subsections A and B. Group 4 (§五–§六): its head became the §五 lead; the §六 note went to a new head. Groups 2 and 3 matched §三 and §四. All 47 Findings were appended at the group ends; each now stands beside the note its "印证" line names (for example the Table IV Findings at `4|a|2`, the Table V Findings at `4|a|5`, the Table VII Findings at `5|a|4` and `5|a|6`). Their `来源` lines link the old group heads, which now lead the right divisions, so they stay.

**Models after the move:** `1|b` conceptual (公共利益理论), `1|c` conceptual (公共选择理论), `3|b` empirical (85 国指标与四分位检验, §三), `4|b` empirical (社会结果与腐败, §四), `5|b` empirical (政治属性与法律渊源, §五). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|d`, heads `1`–`6` (`2`–`5` were digest group summaries; `1`, `6` new). No source contradictions found.

**Gates.** `check.mjs`: top line as above, "284 Cards before, 286 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json` (file 5335). Map: section Cards, subsections A and B, and the table notes (Table I `2|b|4`, Tables II and III `3|a|a` and `3|a|1|a`, Table IV `4|a|2`, its discussion `4|a|3`, Table V `4|a|5`). Retargeted 50 `另见` Links in 30 Cards, kept 0, already right 3–15, without a line number 0. Added a `另见` Link to 9 place lines without one, in 4 Cards. Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|b` | concept | `1\|b\|b` | 0 | 1 |
| `1\|c` | concept | `1\|c\|b` | 0 | 1 |
| `3\|b` | empirical | `3\|b\|c` | 1 | 4 |
| `4\|b` | empirical | `4\|b\|c` | 1 | 4 |
| `5\|b` | empirical | `5\|b\|c` | 1 | 4 |

22 cards in all. Gate: `explain-model.mjs check` 5 models, 22 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
