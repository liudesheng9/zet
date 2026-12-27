Owner: Xingtong Chen

# `minar2001learning` — Learning and Craft Production: An Introduction

C. Jill Minar and Patricia L. Crown, *Journal of Anthropological Research* 57(4), 2001, 369–380. History literature (run AHC1), no Model Cards.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\minar2001learning.txt`.

**Source divisions.** The paper has an untitled opening (title, authors, abstract and the text before the first heading) and three headed sections: *The Learning Process: A Preliminary Discussion*, *Archaeological Perspectives on Learning Crafts*, *Papers in This Issue*. One endnote (acknowledgments, its mark in the first paragraph) and *References Cited* follow. No subsections.

**Final top line** (Cards in each division):

| # | Card | Cards |
|---|---|---|
| 1 | 1. 引言：学习过程影响工艺传统的延续与变迁，本辑从多个学科切入 | 5 (with the structure Card `1|d`) |
| 2 | 2. 学习过程初探：没有单一理论能解释学习，多种视角共同提供阐释工具 | 9 |
| 3 | 3. 手工艺学习的考古学视角：识别学习者产品与追溯动作习惯是两条路径 | 5 |
| 4 | 4. 本期论文概览：各文用不同数据检验学习对物质文化属性的影响 | 5 |
| 5 | 术语表 | 33 |
| 6 | 参考文献 | 43 |

**Crosser.** The digest made one group: Card `1` with one Direct chain `1|c` … `1|c|19` over all four sections. The chain was cut by its source labels. The first note of each later section (`1|c|3`, `1|c|11`, `1|c|15`) went to the top line as the section head, and the rest of each section's notes became that head's Side chain (`2|a…`, `3|a…`, `4|a…`). The intro notes `1|c`–`1|c|2` stay under Card `1`. The group's conclusion Card `1|d` is also the structure Card, so it stays as the last Side branch of `1`.

**Leads.** No division has subsections, so no demote. Rewritten: Card `1` (now the introduction only: it was the summary of the whole paper), the root index, and the structure Card `1|d` (one line per section, `关键卡片：`, `## 参考列表`). The three new section heads kept their bodies (each is the opening note of its section) and got section titles.

**Corrections.** None needed. The 1996 date of the SAA luncheon in `1|c|2` matches the PDF (p. 2).

**Gates.** `check.mjs`: top line as above, no fault, 24 note Cards before and after. `zt-check --tree`: no fault. Broken links: none.

**Cited Links (2026-12-26).** `map.json` by section heading (line numbers of the bilingual Markdown, as `cited/plan.json` names it). 92 place lines retargeted (62 to §2, 28 to §3, 2 to §4), 18 already right (§1), 0 without a line number, 0 links added. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Fixes: 3 page splits joined in both languages (6 lines): the opening paragraph cut by the page-1 footer (PDF p. 1–2), the Lave and Wenger paragraph (p. 4–5), and "with regard / to handedness" (p. 8–9). The journal footer lines stay after the joined paragraph. Backup: `D:\zt\backups\source-normalize-20261226\Minar_Crown_2001_Learning_Craft_Production_Introduction_JAR.zh-bilingual.md.before-audit-fixes`. File changed: bilingual Markdown (file 8129). The OCR Markdown (8128) is unchanged. Script checks found no English block without Chinese, no repeated block and no lost heading. The note mark and note line are present in both languages. Not checked: the translation sentence by sentence and the bibliography entries. Details: `D:\zt-digest\minar2001learning\subtree-original\source-audit.md`.

## Original-text subtree (2026-12-26)

`minar2001learning~1`, 77 Cards: 7 division Cards (篇首, §1–§4, 注释, 参考文献), 2 list Cards (title page, the page-1 journal footer), 67 paragraph Cards, 1 note Card, 1 image (the journal logo on the title page). Literature Cards with sources: 24 (19 from the coverage records, 5 division leads). Side coordinates: 32. Unlinked substantive Cards: none. Hand links: 3 (`hand-links.json`): the three section heads `2`, `3`, `4` are opening notes as well as leads, so each also takes its first paragraph (§2·1, §3·1, §4·1) beside the division head. `verify.mjs`: exit 0, no faults, `sourceBlocksNotVerbatim` 0.

The single endnote stands as a Side successor of the `注释` division Card, not of `§1·1`, which carries its mark (`notesWhoseHostShowsNoMark` 1). `plan.mjs` takes a notes division's own heading as its title, so a notes block with only one heading (`NOTE`) has no section to map, and its notes do not reach their host.

**Endnotes re-hosted (main session, 2026-12-26).** After the main session fixed `plan.mjs` (a notes division with a single heading now takes its hosts from the division's `sections` map, which may list several body divisions), the subtree was re-planned in `subtree-original-v2` and updated in place with `sync.mjs`: faults none. Each endnote now stands as a Side successor of the paragraph that carries its mark, not of the notes division Card. The Literature Cards' Side successors were re-applied (`sides.mjs --work subtree-original-v2 --prune`: added 0, pruned 0), and `verify.mjs --work subtree-original-v2` gives exit 0, no faults, `sourceBlocksNotVerbatim` 0.
