Owner: Xingtong Chen

# `kuijpers2018bronze` — The Bronze Age, a World of Specialists? Metalworking from the Perspective of Skill and Material Specialization

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\kuijpers2018bronze.txt`.

**Source divisions.** The PDF outline gives the levels (the Markdown prints every heading as `##`): INTRODUCTION (subsection The specialist-specialization debate), ECONOMIC SPECIALIZATION, MATERIAL SPECIALIZATION (subsections The good, the bad, and the ugly; Beyond the specialist; towards skill), Discussion (subsections Extrapolating from Helms; What about diversity?), CONCLUSIONS; then Acknowledgements, References, Biographical notes, and French and German abstracts.

**Final top line:**

| Top | Cards | Division |
|---|---|---|
| 1 | 11 | 1. 引言 (abstract and intro chain `1|a`, 1.1 `1|b`, structure Card `1|c`) |
| 2 | 6 | 2. 经济专门化 |
| 3 | 13 | 3. 物质专门化 (preamble `3|a`, 3.1 `3|b`, 3.2 `3|c`) |
| 4 | 4 | 4. 讨论 (preamble `4|a`, 4.1 `4|b`, 4.2 `4|c`) |
| 5 | 4 | 5. 结论 |
| 6 | 1 | 作者简介 (whole-paper appendix) |
| 7 | 1 | 法文与德文摘要 (whole-paper appendix) |
| 8 | 59 | 术语表 |
| 9 | 78 | 参考文献 |

**Crossers.** The digest left the whole paper in one chain of 27 notes under one summary, with the author note and the foreign abstracts as Side branches of the abstract Card. The chain was cut at each section and subsection boundary; the two appendix Cards moved to the top line before the Term list. The Side branches of `1` were reordered so the 1.1 branch stands before the structure Card. Figure and note Cards (`3|c|1|a` note 1, `3|c|1|b` Fig. 8) already stood beside the notes that discuss them.

**Leads.** New summaries (created): `2`, `3`, `4`, `5`. Rewrite: `1` (old whole-paper summary). Root index and structure Card `1|c` rewritten. Corrections: none needed.

**Gates.** `check.mjs`: 174 Cards before, 178 now (+4 new summaries), no fault. `zt-check --tree`: no fault.

**Cited Links (2026-12-26).** Line numbers count the bilingual Markdown (file 8115, identical to the Cited plan's source). `retarget-C.mjs`: 212 place lines retargeted in 61 Cards (to the section and subsection Cards, the figure Cards and note 1), the intro lines already right, 0 without a line number. `addlink.mjs`: none needed. Term relink: `cards_changed` 0; `-PlanOnly`: complete true, `cards_changed` 0, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Six fixes: one paragraph in three blocks (MD 243/245/251, with the third read as a quote by its "> 7wt." opening) joined in both languages; list items 1 and 4 of the four-level classification cut by a footnote and Fig. 8 joined (and a Chinese filler line for item 1 removed); a reference (Hansen 2016) cut at a page break joined; the lost superscript of footnote 1 restored in English. Files changed: bilingual MD file 8115, OCR MD file 8114. Backups: `D:\zt\backups\source-normalize-20261226\Kuijpers_2018_Bronze_Age_World_Specialists_EJA.{zh-bilingual.md,md}.before-audit-fixes`. Details: `D:\zt-digest\kuijpers2018bronze\subtree-original\source-audit.md`, `source-fixes.json`. Not checked: translation beyond script checks; the References.

## Original-text subtree (2026-12-26)

`kuijpers2018bronze~1` 原文（中英对照）, 165 plan Cards: 11 divisions (篇首, §1–§5, 致谢, 参考文献, 作者简介, 法文摘要, 德文摘要), 5 section headings (the subsections), 137 paragraphs, 3 list Cards, 1 note (hosted on §3·15, which carries its mark), 8 figures. Literature Cards with sources: 40 (32 by coverage, 8 leads); 77 Side coordinates in the Literature tree. Unlinked substantive Cards: none. Hand links (in `links.json`, then `sides.mjs --prune`): `7` also gets the 法文摘要 division Card (the matcher gave it only the German one); a false coverage match §1·9 removed from `2|a`. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree`: no fault.
