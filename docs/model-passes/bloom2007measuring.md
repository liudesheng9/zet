# Post-Digest Model Passes Report: `bloom2007measuring`

- Owner: Xingtong Chen
- Generated: 2026-12-19 21:39 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 18 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

Owner: Xingtong Chen

Live box. Every write ran under the shared write lock (`lockrun.mjs`). No subagents, no DeepSeek calls.

Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`.

### Source divisions

摘要; I 引言; II 管理实践的模型 (II.A, II.B); III 测量管理实践 (III.A–III.E); IV 验证管理实践数据 (opening, IV.A–IV.E); V 解释管理实践的分布 (V.A–V.D); VI 解释企业间与国家间的管理实践 (VI.A, VI.B); VII 结论; 附录 I (I.A–I.C); 附录 II (II.A–II.C); 参考文献.

### Final top line

| Card | Division | Own Cards |
|---|---|---|
| 1 | I. 引言 (摘要 inside; structure Card `1\|f`) | 9 |
| 2 | II. 管理实践的模型 | 18 |
| 3 | III. 测量管理实践 | 110 |
| 4 | IV. 验证管理实践数据 | 59 |
| 5 | V. 解释管理实践的分布 | 58 |
| 6 | VI. 解释企业间与国家间的管理实践 | 41 |
| 7 | VII. 结论 | 7 |
| 8 | 附录 I | 23 |
| 9 | 附录 II | 24 |
| 10 | 术语表 | 93 |
| 11 | 参考文献 | 52 |

Model Cards: `2|a` concept (5 Cards), `3|b|b` concept (5), `3|a` empirical (81). No formal model.

### Crossers

- Groups 2 and 3 were both §II. Group 3 became II.B (`2|c`).
- Groups 4–7 shared §III. They became III.A–III.E (`3|b`–`3|f`). Model `3|a` spans III–VI and stays whole in §III.
- Group 7 held III.E and the start of §IV. Group 11 held IV.E and V.A. Group 14 held V.D and VI.A. Each chain was split at the source heading. The three heads became the leads of IV, V and VI.
- Groups 17–19 became 附录 I.A–I.C. Groups 20 and 21 became 附录 II.A–II.C.
- Footnotes and exhibits that the digest filed by page went to the passage that cites them: notes 7–8 to II.B (`2|c|a|5|a`), note 20 to IV.C (`4|d|a|1|f`), note 33 to V.C (`5|c|a|3|c`), table IV to V.C (`5|c|a|a`), notes 37–39 with figure II to VI.A (`6|a|1|c`).
- 133 findings moved beside the note that reports them.

### Leads and text

- `rewrite` (21): 1–9, `2|c`, `3|c`, `3|e`, `4|c`, `4|d`, `4|e`, `5|b`, `5|c`, `6|b`, `8|a`, `8|b`, `9|c`. No `demote`: every old head was only a group summary.
- The root index and the structure Card were rewritten. 13 subsection heads got the source's numbers in their titles.
- Sentences that the moves made false were corrected in `4|d|a|1`, `4|d|a|1|f`, `5|c|a|3`, `5|c|a|3|c`, `5|c|a|a`, `2|c|a|5|a` and `6|a|1|c`. Three references to old group heads now name the right subsection (`4|c|a`, `7|a|1`, `7|a|2`). The source lines of 15 findings now name their own division.
- Source corrections: the section named in the source line of notes 7–8 (§III.A to §II.B), note 33 (§V.D to §V.C) and table IV (§V.B to §V.C). No number was wrong.
- Left as it stands: `5|b|a|1` cites "第 V.I 节", as the translated source does. The passage meant is §VI.

### Gates

- `check.mjs`: `no fault` (495 Cards before and after).
- `zt-check --tree bloom2007measuring`: `no fault`. Some tries first ended with `incomplete checker inputs: changing read view`, because sibling sessions wrote to the box during the read.
- `term-link -Step relink`: `cards_changed 3`, `links_added 4`, `cards_refused 0`. Then `-PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.

## Post-digest Stage 2: illustrate (2026-12-19)

N/A: no formal models

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `/2|a` | concept | `/2|a|b` | 0 | 1 |
| `/3|a` | empirical | `/3|a|c` | 4 | 15 |
| `/3|b|b` | concept | `/3|b|b|b` | 0 | 1 |

24 cards in all. Gate: `explain-model.mjs check` 0 faults; term-link plan: no change; `zt-check --tree` "no fault"; the formal models' other checks as before.

Optional parts without a card, with the reason:

- `/2|a|a`: the reasons for bad management are read in the 直觉 card of 2|a and cited from 3|a|a|7|b
- `/3|b|b|a`: choice and neutrality of the tool are read in the 直觉 card of 3|b|b
- `/3|a|a|3|a`: column without capital and materials; compared in the 解读 card of 3|a|a|5|b
- `/3|a|a|3|b`: nested column of Table I; compared in the 解读 card of 3|a|a|5|b
- `/3|a|a|3|c`: nested column of Table I (0.032); compared in the 解读 card of 3|a|a|5|b
- `/3|a|a|3|d`: same equation by Olley-Pakes; result 0.038 named in the 解读 card of 3|a|a|5|b
- `/3|a|a|3|e`: same right side, other outcome (ROCE)
- `/3|a|a|3|f`: read with its estimate, the 解读 card of 3|a|a|5|e
- `/3|a|a|3|g`: read with its estimate, the 解读 card of 3|a|a|5|f
- `/3|a|a|3|h`: read with its estimate, the 解读 card of 3|a|a|5|g
- `/3|a|a|3|j`: read with its result, the 解读 card of 3|a|a|6|a
- `/3|a|a|3|k`: side check on CEO pay, not part of the main argument
- `/3|a|a|3|l`: read in the 解读 card of 3|a|a|7|b
- `/3|a|a|3|l|a`: read in the 解读 card of 3|a|a|7|b
- `/3|a|a|3|l|b`: read in the 解读 card of 3|a|a|7|b
- `/3|a|a|3|l|b|a`: read in the 解读 card of 3|a|a|7|b
- `/3|a|a|3|l|b|a|a`: same as column 4 with average wage for skill
- `/3|a|a|3|m`: import penetration; compared in the 解读 card of 3|a|a|7|d
- `/3|a|a|3|m|a`: Lerner index alone; its joint estimate is read in the 解读 card of 3|a|a|7|f
- `/3|a|a|3|m|b`: read with its estimate, the 解读 card of 3|a|a|7|d
- `/3|a|a|3|m|c`: read with its estimate, the 解读 card of 3|a|a|7|f
- `/3|a|a|3|n`: one indicator of the nested set read in the 解读 card of 3|a|a|3|n|c
- `/3|a|a|3|n|a`: one indicator of the nested set read in the 解读 card of 3|a|a|3|n|c
- `/3|a|a|3|n|b`: one indicator of the nested set read in the 解读 card of 3|a|a|3|n|c
- `/3|a|a|3|n|b|a`: fewer controls only
- `/3|a|a|3|n|c|a`: result -0.379 named in the 解读 card of 3|a|a|7|i
- `/3|a|a|3|o`: step of the decomposition read in the 解读 card of 3|a|a|3|o|a|a|a
- `/3|a|a|3|o|a`: step of the decomposition read in the 解读 card of 3|a|a|3|o|a|a|a
- `/3|a|a|3|o|a|a`: step of the decomposition read in the 解读 card of 3|a|a|3|o|a|a|a
- `/3|a|a|3|o|a|a|a|a`: adds education; result named in the 解读 card of 3|a|a|8|d

Statements of the digest's own cards found wrong or doubtful while writing, then checked against the paper on 2026-12-19 (backup `D:\zt\backups\zt-before-econ10-corrections-20261219.sqlite3`):

- **Corrected:** `/3|a|a|5|f` listed 0.024 as a standard error; it is a p-value.
- **Corrected:** `/3|a|a|7|d` and the table of `/3|a` gave the standard error 0.043; Table III gives 0.040.
- **Corrected:** `/3|a|a|7|e` and `|f` said no standard error is given; Table III gives 0.073 and 0.562.
- **The paper's own statement, note added:** the Lerner index is defined as 1 − profit/sales, while its mean 0.055 in Table A.1 has the size of profit/sales. `/3|a|a|b` and `/3|a|a|4|a` say so.
- **The paper's own statement, note added:** the two panels of Figure II hold 722 firms, not 732; the paper gives no reason. `/3|a|a|8|a` says so.
- **The paper's own statement, note added:** competition is slightly lower in the UK than in the US. Table A.1 gives 2.56 for both; `/3|a|a|8|e` says so.
