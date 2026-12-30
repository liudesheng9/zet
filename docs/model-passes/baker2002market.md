# Post-Digest Model Passes Report: `baker2002market`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 17 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ23\baker2002market\`.

**Source divisions** (`book.zh.md`): 摘要 and an untitled introduction; I. 资本结构与过去的市场估值 (A. 数据与汇总统计 with 表 I; B. 杠杆率年度变化的决定因素 with 表 II; C. 杠杆率的决定因素 with 图 1, 表 III, 表 IV; D. 持久性 with 表 V, 表 VI); II. 讨论 (A. 权衡理论; B. 优序融资理论; C. 管理层壕沟理论; D. 市场择时理论); III. 结论; 附录 (表 AI); 参考文献.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 引言 (with 摘要; structure Card `1|l`) | 14 |
| 2 | I. 资本结构与过去的市场估值 (empirical Model Card `2|a`, 82 Cards; §I.A `2|b`, §I.B `2|c`, §I.C `2|d`, §I.D `2|e`) | 145 |
| 3 | II. 讨论 (§II `3|a`, §II.A `3|b`, §II.B `3|c`, §II.C `3|d`, §II.D `3|e` with the concept Model Card `3|e|a`) | 21 |
| 4 | III. 结论 | 3 |
| 5 | 附录 (表 AI) | 10 |
| 6 | 术语表 | 70 |
| 7 | 参考文献 | 53 |

317 Cards before and after: no new Card, no demote.

**Crossers and how they were settled.**
- Group 1 held 摘要, the introduction and §I.A in one Direct chain: `1|c..1|c|7` (摘要, introduction) stay under the old lead, rewritten as 引言. The §I.A chain old `1|c|8..1|c|11` went under old group Card `2` (now the §I lead) → `2|b..2|b|3`. The empirical Model Card old `1|k` (its data and Table I start in §I.A) went whole to the §I lead → `2|a`.
- Group 2 held §I.B and the first half of §I.C: old `2|a..2|a|4` stay as §I.B (`2|c`); old `2|a|5..2|a|9` became the §I.C chain (`2|d`).
- Group 3 held the rest of §I.C (表 III, 表 IV) and §I.D: old `3|a..3|a|3` was joined after old `2|a|9` (§I.C, now `2|d|5..2|d|8`); old `3|a|4..3|a|6` became §I.D (`2|e`). Old group Card `3` became the §II lead.
- Group 4 held 表 VI (§I.D) and §II.A–C: the 表 VI note old `4|a` (with `4|a|a`) joined the §I.D chain after the 表 VI text (`2|e|3`); old `4|a|1` (§II preamble), `4|a|2..4|a|3` (§II.A), `4|a|4..4|a|5` (§II.B) and `4|a|6` (§II.C) became Side branches of the §II lead. Old group Card `4` became the §III Card.
- Group 5 held §II.D, §III and the 附录: old `5|a..5|a|5` became §II.D (`3|e`), with the concept Model Card old `5|i` as its Side branch (`3|e|a`); old `5|a|6..5|a|7` went under the §III Card (`4|a`); old `5|a|8..5|a|9` stay under old group Card `5`, now the 附录 Card.
- All 37 Finding Cards moved beside the note that reports them (each Finding names it in its `这一结果印证` line): 表 I panels, 表 II, the 表 II decomposition, 图 1, 表 III, 表 IV, 注释 12, 表 VI, 脚注 14 and 表 AI.
- A call that could go the other way: the concept model `3|e|a` draws its setting partly from the introduction, but the theory is stated in §II.D, so it is filed there.

**Leads written** (all `rewrite`): `1` 引言, `2` §I, `3` §II, `4` §III, `5` 附录; the root index and the structure Card `1|l` rewritten to the new top line. §I.A–D and §II.A–D have no subdivisions and keep their first note as head.

**Corrections of text a move made false**: the `来源` lines of the 37 Finding Cards named the old group Card (`[[baker2002market/N]] §…`); now `[[baker2002market]] §…`. In `2|e|2` "（表格本身位于下一组）" became "（表格本身见下一张卡片）".

**Source corrections**: none needed. Spot checks of 表 VI (b2/b1 = 0.73 book, 1.08 market at t+10) and the 表 I and 表 II figures in the Cards agree with the source.

**Gates**: `check.mjs`: top line only, no fault, no Card-count difference; `zt-check --tree baker2002market`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-30).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ23/cited/baker2002market/map.json`; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 8501, not `book.zh.md`). 154 place lines in 52 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | empirical | `2\|a\|e` | 1 | 7 |
| `3\|e\|a` | concept | `3\|e\|a\|b` | 0 | 1 |

11 cards in all. Gate: `explain-model.mjs check` 2 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `2|c|3`: Table II prints IPO+3 Panel B/C/D = -3.69, -0.20, 2.84 (sum -1.05) against Panel A -0.93, and IPO+5 = -3.14, -0.51, 2.70 (sum -0.95) against Panel A -0.03 (each value agrees with its printed t statistic; IPO+10 also differs, -2.16 vs -1.80). The paper still says the three panels sum to Panel A (§I.B, text after equation (2)). The card now attributes the sentence to the authors and carries the note （按本书表 II 计算，IPO+3 行三项之和为 -1.05，面板 A 为 -0.93；IPO+5 行为 -0.95，面板 A 为 -0.03；原文如此。）. All cards copy the cells correctly (`2|a|a|5|a`, `2|a|a|5|b`, `2|a|a|5|d`-`f`, `2|c|2|b`, `2|c|3|b`-`d`); `2|a|a|5|b` and the 解读 card `2|a|a|5|d` already name the IPO+3 gap.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey baker2002market` then `-PlanOnly`: `ok  baker2002market changed 11 added 74 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
