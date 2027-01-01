# Post-Digest Model Passes Report: `mccarthy1977resource`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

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

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ25\mccarthy1977resource\`.

**Source divisions** (bilingual file, scholar 5815; the English capitals mark the top sections, title case the subsections): untitled opening (abstract and introduction); 强调剥夺与信念的视角; 资源动员 (preamble, 1. 支持基础, 2. 战略与策略, 3. 与更广泛社会的关系); 理论要素; 要素的应用：例示性假说 (preamble with hypotheses 1–3, 组织结构与资源动员, 联邦制与孤立型结构, 资源波动率与 SMO 的适应); 结论; 参考文献. No appendix.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 导言 (含摘要; note chain `1|c..1|c|3`; concept Model Card `1|d`; structure Card `1|e`) | 13 |
| 2 | 强调剥夺与信念的视角 | 7 |
| 3 | 资源动员 (preamble `3|a`; 1. `3|b`; 2. `3|c`; 3. `3|d`) | 6 |
| 4 | 理论要素 | 20 |
| 5 | 要素的应用：例示性假说 (preamble `5|a`, hypotheses 1–3; 组织结构与资源动员 `5|b`; 联邦制与孤立型结构 `5|c`, hypotheses 4–5; 资源波动率与 SMO 的适应 `5|d`, hypotheses 6–11) | 19 |
| 6 | 结论 | 2 |
| 7 | 术语表 | 65 |
| 8 | 参考文献 | 99 |

232 Cards before, 232 after: no new Card, no demote.

**Crossers and how they were settled.** All three digest groups were crossers.
- Group 1 (导言, 强调剥夺与信念的视角, 资源动员 with 1. and 2.) in one chain: the old lead stays as 导言 with the opening chain `1|c..1|c|3`, the Model Card and the structure Card. The first 剥夺 note (old `1|c|4`) became the top Card `2`, with the rest of that section (`2|b..2|b|2`) as its Side chain. The 资源动员 preamble (old `1|c|8`) and 1. and 2. (old `1|c|9`, `1|c|10`) went to the old group-2 lead.
- Group 2 (3. 与更广泛社会的关系, 理论要素, the hypotheses 1–3, 组织结构与资源动员) in one chain: the old lead became the 资源动员 lead `3`, with its first note (3., old `2|a`) as `3|d`. The first 理论要素 note (old `2|a|1`) became the top Card `4`, with the rest of the section as its Side chain `4|b..4|b|10`. The hypotheses 1–3 chain (old `2|a|13..2|a|17`) and 组织结构与资源动员 (old `2|a|18..2|a|20`) went to the old group-3 lead.
- Group 3 (联邦制与孤立型结构, 资源波动率, 结论) in one chain: the old lead became the 例示性假说 lead `5`; 联邦制 (old `3|a..3|a|3`) → `5|c`, 资源波动率 (old `3|a|4..3|a|6`) → `5|d`; the first 结论 note (old `3|a|7`) became the top Card `6`, with the boundary note `6|a` as its Side branch.
- The concept Model Card (sources s01–s09, whole, 5 Cards) starts in the 导言 and stays there as `1|d`. Footnote Cards stay beside the note that carries their marker.

**Leads written** (all `rewrite`): `1` (导言, old text a group summary), `3` (资源动员), `5` (例示性假说); the root index and the structure Card `1|e` rewritten to the new top line. Title only: the promoted heads `2` and `4` got the section name in front (`强调剥夺与信念的视角：…`, `理论要素：…`); `6` already read `结论：…`. Subsection heads keep their note titles.

**Source corrections**: none. The paper is a theory paper with few numbers; the hypotheses 1–11 (with 4a, 4b), the five emphases of the perspective, the four constituent roles and the five variables held constant agree with the source headings and text that were read.

**Gates**: `check.mjs`: top line only, no fault; `zt-check --tree mccarthy1977resource`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2027-01-01).** The 另见 Links of the Cited list now point at the division Card that holds the cited passage (map: `D:/zt-digest/_post/econ25/cited/mccarthy1977resource/map.json`, 18 entries; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 5815, not `book.zh.md`). Footnotes that the file prints under a later heading map to the footnote Card of their marker: footnote 6 → `3|a|a`, footnote 14 → `5|a|3|a`, footnote 15 → `5|a|4|a`. 256 place lines: 236 retargeted (91 Cited Cards), 20 kept (the opening lines, already on `1`), 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: no place line without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `1|d` concept; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key mccarthy1977resource` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |

2 cards in all. Gate: `explain-model.mjs check` 1 models, 2 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
