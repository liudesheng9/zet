# Post-Digest Model Passes Report: `hanushek1986economics`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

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

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (made by the main session before the batch).

**Source divisions** (`book.zh.md` headings): 题头 (author, affiliation, acknowledgement note), §I 引言 (A 研究的局限, B 中小学部门, C 概述), §II 概念与设定问题 (A 产出的设定与计量, B 标准化考试成绩, C 实证设定), §III 结果 (A 教师之间是否存在差异, B 支出关系汇总, C 其他结果, D 教师技能差异, E 学校的效率), §IV 若干政策含义, §V 若干研究启示, 参考文献. The paper has no abstract and no appendix.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | §I (导言 chain `/1|a`, I.A `/1|b`, I.B `/1|c`, I.C `/1|d`, structure Card `/1|e`) | 28 |
| `/2` | §II (导言 `/2|a`, II.A `/2|b`, II.B `/2|c`, II.C `/2|d`, concept Model Card `/2|e`, empirical Model Card `/2|f`) | 53 |
| `/3` | §III (III.A `/3|a`, III.B `/3|b`, III.C `/3|c`, III.D `/3|d`, III.E `/3|e`) | 9 |
| `/4` | §IV 若干政策含义 | 15 |
| `/5` | §V 若干研究启示 | 3 |
| `/6` | 术语表 | 55 |
| `/7` | 参考文献 | 170 |

**Crossers and how they were settled.** The digest had three groups. Group 1 (§I) held one section. Its single Direct chain was split into the §I opening notes, I.A, I.B and I.C, and these became Side branches of `/1`. Group 2 held §II and §III. Its head became the §II Card, and the §II chain split into the opening note, II.A, II.B and II.C. The first §III note (`教师总效应证据表明…`, §III and III.A) became the §III top Card, and III.B–III.E became its Side branches. Both Model Cards (concept, 5 Cards; empirical, 40 Cards) are whole and are filed under §II, where they start. The empirical one starts at II.C (`sections/s02.md:63`) and reports its results in §III. This call could go the other way. Group 3 held §IV and §V. Its head became the §IV Card with the §IV chain, and the first §V note became the §V top Card, retitled `V. 若干研究启示：…`. The footnote Card for notes 45–48 (`§III.E–IV`) moved from §IV to III.E (`/3|e|a`), because the markers of notes 45–47 stand in III.E. Note 48 (marker in §IV, on class size) stays in that Card. This call could go the other way. Each of the 15 Finding Cards now stands as a Side branch of the note it confirms (the note named in its `印证` line). Their 15 source lines now read `来源：[[hanushek1986economics]] §x` in place of a Link to the group Card.

**Leads.** rewrite: `/1` (§I), `/2` (§II), `/4` (§IV). demote: `/3` (§III). The old head is now `/3|a`, retitled `III.A 教师之间是否存在差异：教师总效应表明教师与学校效能差异巨大`. This demote explains the Card count change, from 333 to 334. The root index and the structure Card `/1|e` were rewritten to the new top line, with `## 事件` (new addresses), `## 附录` (none) and `## 参考列表`. §V keeps its own note as head, with a clean title.

**Source corrections.** None made. Key numbers in the leads (4% of GNP, +135%, over 25%, 147 studies, 112/23/9/14 and 109/33 in Table 8, 15–40 pupils, under 3.5%) were taken from the notes and agree with the source. The notes were not audited line by line.

**Gates.** `check.mjs hanushek1986economics org/hanushek1986economics.tree.json`: only `333 Cards before, 334 now` (the demote). No broken Link, and the lists are at the tail. `zt-check --tree hanushek1986economics`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 2482, 1,055 lines), so `map.json` uses its headings. Footnote blocks that the file prints after a later heading map to the Card that holds the marker: notes 13–14 to II.B, 22–23 to III.A, 38 to III.C and 45–47 to `/3|e|a`. Of 112 place lines with a `另见` Link, 34 were retargeted (17 Cards edited). The 12 lines for notes 45–47 now point to `/3|e|a`, 21 §V lines to `/5`, and 1 §III line to `/3`. 78 lines already named the right Card, 0 were kept as finer Links, and 0 had no line number. `addlink.mjs` added a `另见` Link to 369 place lines without one (122 Cited Cards, four calls). After the edits, relink and `-PlanOnly` gave `cards_changed` 0, `complete` true and `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `2|e` concept, `2|f` empirical; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key hanushek1986economics` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | concept | `2\|e\|b` | 0 | 2 |
| `2\|f` | empirical | `2\|f\|e` | 1 | 4 |

9 cards in all. Gate: `explain-model.mjs check` 2 models, 9 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
