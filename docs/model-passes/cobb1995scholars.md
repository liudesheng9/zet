Owner: Xingtong Chen

# `cobb1995scholars` — Scholars and Society at Early Islamic Ayla

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session).
- Source divisions: title page and abstract, then five headed sections and a conclusion, no subsections: Introduction; Historical and Archaeological Context; The Scholarly Community of Ayla; The mawālī of Ayla; Emigration and Immigration; Conclusion. 52 footnotes and an author note, one figure (family tree), no reference list. Numbered §1 (abstract and Introduction) to §6.
- Final top line (Cards in each branch): `1` §1 摘要与导言 (6, with the structure Card `1|c`), `2` §2 历史与考古背景 (7), `3` §3 艾拉的学者群体 (7), `4` §4 艾拉的马瓦里 (9), `5` §5 迁出与迁入 (4), `6` §6 结论 (2), `7` 术语表 (45). 74 Cards before and after.
- Crossers: the one digest group held the whole paper in one Direct chain (`1|b`–`1|b|14`). It was cut at the section boundaries by the source labels: `1|b` (abstract) and `1|b|1` (introduction) stay under `1`; `1|b|2`, `1|b|5`, `1|b|8`, `1|b|12`, `1|b|14` became the heads of §2–§6 with the rest of each section as their Side chain. Every note Card stays beside the note it documents.
- Leads: no section has subsections, so no demote. Rewritten: `1` (was the group summary of the whole paper). The heads of §2–§5 got the section name in front of their titles; §6 got its number. Root index and structure Card `1|c` rewritten to the six sections and the Term list.
- Corrections: none needed.
- Gates: `check.mjs` no fault; `zt-check --tree cobb1995scholars` no fault.

**Cited Links (2026-12-26).** The tree has no Cited list (the paper cites only in footnotes) and no `另见` place line in its Term Cards: nothing to retarget. Relink: 1 Card changed, 5 links added; `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check` no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

Script checks, then the PDF text at each suspect (`D:\zt-digest\cobb1995scholars\subtree-original\source-audit.md`, `source-fixes.json`). 120 line entries:
- Note form (104 note lines): the JESHO footnote numbers `N)` were written as `$^{N}$`, because `parse.mjs` does not read the `N)` form (a workaround; see the last message of agent G).
- Notes out of place (7 findings): notes 2, 12–13, 21–22 and 37 stood after the next section heading and moved to the end of the section that carries their marks; the author note `*)` moved from the Introduction to the title page; notes 11 and 23 ran on past a page break as paragraphs and were joined.
- Page splits (2): the end of the Crone quotation glued to the next paragraph; one paragraph cut across notes 18–20 and the figure.
- Backup: `D:\zt\backups\source-normalize-20261226\Cobb_1995_Scholars_Society_Early_Islamic_JESHO.zh-bilingual.md.before-audit-fixes`. File changed: bilingual Markdown (file 8063). The OCR Markdown (file 8062) needed no word fix and was not changed. Listed in `source-fixed.txt`.
- Not checked: the translation beyond the named blocks; the figure image.

## Original-text subtree (2026-12-26)

- `cobb1995scholars~1`, 94 Cards: 7 division Cards (front, §1–§6), 1 title-page list Card, 1 section Card (摘要), 32 paragraph Cards, 52 note Cards (notes 1–52, all on the paragraph that carries the mark), 1 figure. 4 page splits joined by the plan.
- Gates before the write: `unplaced` 0, `sourceLinesNotVerbatim` 0, `notesWhoseHostShowsNoMark` 0.
- Literature Cards with sources: 34. `link.mjs` matched 11 by coverage, 6 leads, the note Cards by text and `within`; its matches of the note Cards were wrong or partial (notes of the wrong number), so all 18 note Cards (`注N至注M`) got hand links to exactly their notes (`hand-links.json`). 0 unlinked. Side coordinates in the Literature tree: 81.
- `verify.mjs`: exit 0, 95 stations, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree cobb1995scholars` no fault after the write.
