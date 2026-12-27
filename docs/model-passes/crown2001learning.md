Owner: Xingtong Chen

# `crown2001learning` — Learning to Make Pottery in the Prehispanic American Southwest

Patricia L. Crown, *Journal of Anthropological Research* 57(4), 2001, 451–469. History literature (run AHC1), no Model Cards.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\crown2001learning.txt`.

**Source divisions.** Title, author, abstract and an untitled opening (with Figure 1), then three headed sections: *Learning to Make Pottery*, *Becoming a Potter in the American Southwest* (Tables 1–3), *Summary and Conclusions*. Six endnotes (marks in the opening and in §2) and *References Cited* follow. No subsections.

**Final top line** (Cards in each division):

| # | Card | Cards |
|---|---|---|
| 1 | 1. 引言：低技能彩陶出自儿童学习者，可借此比较两地的学习语境 | 7 (with the structure Card `1|d`) |
| 2 | 2. 学习制陶：制陶工序复杂，儿童借多种教学框架逐步掌握 | 2 |
| 3 | 3. 在美国西南部成长为陶工：两地儿童的学习路径与成人参与方式不同 | 7 |
| 4 | 4. 总结与结论：封闭式与开放式学习解释霍霍卡姆与明布雷斯的演变差异 | 1 |
| 5 | 术语表 | 38 |
| 6 | 参考文献 | 59 |

**Crosser.** The digest made one group: Card `1` with one Direct chain `1|c` … `1|c|14` over all four sections. The chain was cut by its source labels. The first note of each later section (`1|c|5`, `1|c|7`, `1|c|14`) went to the top line as the section head, and the rest of each section's notes became that head's Side chain (`2|a`, `3|a…3|a|5`). The opening's notes `1|c`–`1|c|4` stay under Card `1`. The group's conclusion Card `1|d` is also the structure Card and stays as the last Side branch of `1`.

**Leads.** No division has subsections, so no demote. Rewritten: Card `1` (now the opening only: it was the summary of the whole paper), the root index, and the structure Card `1|d`. The three new section heads kept their bodies (each is the opening note of its section) and got section titles.

**Corrections.** None needed.

**Gates.** `check.mjs`: top line as above, no fault, 17 note Cards before and after. `zt-check --tree`: no fault. Broken links: none.

**Cited Links (2026-12-26).** `map.json` by section heading, the six notes mapped to the section that carries their marks (bilingual Markdown line numbers, as `cited/plan.json` names). 88 place lines retargeted (64 to §2, 24 to §3), 70 already right (§1), 1 without a line number (`6|bb`, Washburn 1999, kept), 0 links added. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Fixes: 4 page splits joined in both languages (8 lines): the paragraph on the five hypotheses cut by Figure 1 (PDF p. 2–4), "are the work of / child learners" (p. 5–6), "previous experience, and / social factors" (p. 6–7), "however, / several researchers" (p. 7–8). Backup: `D:\zt\backups\source-normalize-20261226\Crown_2001_Learning_Make_Pottery_Prehispanic_JAR.zh-bilingual.md.before-audit-fixes`. File changed: bilingual Markdown (file 8071). The OCR Markdown (8070) is unchanged. Script checks: notes 1–6 present with their marks in both languages, all headings present, no repeated block. The five panel labels `a.`–`e.` of Figure 1 are English only, as printed. Not checked: the translation sentence by sentence, the tables cell by cell, the bibliography.

## Original-text subtree (2026-12-26)

`crown2001learning~1`, 116 Cards: 7 division Cards (篇首, §1–§4, 注释, 参考文献), 1 list Card (title page), 98 paragraph Cards, 1 figure (Figure 1, five images), 3 tables, 6 note Cards. Literature Cards with sources: 17 (12 from the coverage records, 5 division leads). Side coordinates: 44. Unlinked substantive Cards: none. Hand links (`hand-links.json`): the section heads `2`, `3`, `4` also take their own paragraphs (§2·1–2, §3·1–2, §4·1–4), and `3|a` takes Table 1 (§3·4). `verify.mjs`: exit 0, no faults, `sourceBlocksNotVerbatim` 0.

Two layout limits of `plan.mjs`, reported to the main session: (1) the six endnotes stand as Side successors of the `注释` division Card, not of the paragraphs that carry their marks, because a notes block with only one heading (`NOTES`) gives the notes division no section to map; (2) the panel labels `a.`–`e.` under the Figure 1 images are not read as image labels (only `(a)` is), so they stand as five short paragraph Cards §1·5–§1·9.

**Endnotes re-hosted (main session, 2026-12-26).** After the main session fixed `plan.mjs` (a notes division with a single heading now takes its hosts from the division's `sections` map, which may list several body divisions), the subtree was re-planned in `subtree-original-v2` and updated in place with `sync.mjs`: faults none. Each endnote now stands as a Side successor of the paragraph that carries its mark, not of the notes division Card. The Literature Cards' Side successors were re-applied (`sides.mjs --work subtree-original-v2 --prune`: added 0, pruned 0), and `verify.mjs --work subtree-original-v2` gives exit 0, no faults, `sourceBlocksNotVerbatim` 0.
