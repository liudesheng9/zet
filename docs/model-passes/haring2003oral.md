Owner: Xingtong Chen

# `haring2003oral` — From Oral Practice to Written Record in Ramesside Deir el-Medina

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\ahc74\haring2003oral\` (agent B, log `log.md`). Every box write ran under `D:/zt-digest/_post/ahc74/lockrun.mjs`.

**Source divisions** (bilingual Markdown, file 8101). JESHO 46 (2003): title and author with the author's note; Abstract (English and French, key words); INTRODUCTION; THE ADMINISTRATIVE RECORDS OF DEIR EL-MEDINA; WRITTEN RECORD VERSUS ORAL PRACTICE: A MODEL; ORAL PRACTICE AT DEIR EL-MEDINA; THE PURPOSES OF TEXTS; CONCLUSION; APPENDIX (translations of the texts cited, note 32); Tables 1–3 (no heading); BIBLIOGRAPHY. The sections are not numbered.

**Final top line** (Cards per top Card, from `check.mjs`): `1` 引言, with the abstract (4, holds the structure Card `1|d`); `2` 代尔麦地那的行政记录 (6); `3` 书面记录与口头实践：一个分析模型 (4); `4` 代尔麦地那的口头实践 (7); `5` 文本的用途 (4); `6` 结论 (2); `7` 附录 (1); `8` 表1–3 (4); `9` 术语表 (76); `10` 参考文献 (44). 148 Cards before, 153 now: five new section Cards (`2`, `3`, `4`, `5`, `8`).

**Crossers.** Group 1 held the abstract and the first five sections in one chain, group 2 the conclusion, the appendix and the tables. Each section's Cards moved under a new section Card (`1|c|2`–`1|c|17` → `2|a`…`5|a|2`). The appendix Card (old `2|a|1`) moved to the top line as `7`. The three table Cards moved under the new Card `8`.

**Leads.** rewrite: `1` (old group summary, cut to the opening), `6` (old group summary, cut to the conclusion), `7` (the appendix Card kept its table and got a position line). New Cards written as leads: `2`, `3`, `4`, `5`, `8`. The root index and the structure Card `1|d` were rewritten to the new top line. No content correction was needed.

**Gates.** `check.mjs`: top line as above, "148 Cards before, 153 now", no other fault. `zt-check --tree haring2003oral`: no fault. Term relink: 1 Card changed; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** The map follows the sections (each note lies in the section that carries its mark). Retarget changed 132 place lines in 37 Cards (they pointed at the old groups `1` and `6`). A second plan run: 0 changes, 154 lines right. addlink: no place line without `另见`.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Done by script (`D:\zt-digest\_post\ahc74\B\srccheck.mjs`), with the PDF page tops (pdftotext) to confirm every join. Record: `D:\zt-digest\haring2003oral\subtree-original\source-audit.md`, fixes in `source-fixes.json` and `source-fixes-ocr.json`.

- Page splits: 12 body paragraphs cut at a page end and continued after the notes on the next page; joined. The Chinese continuations began with "……", which was dropped.
- The author's note (mark * after the author's name) was printed inside the introduction; moved onto the title page.
- "APPENDIX: TRANSLATIONS OF TEXTS …" was a plain line; made a heading in the bilingual and in the OCR Markdown.

Backups: `D:\zt\backups\source-normalize-20261226\Haring_2003_Oral_Practice_Written_Record_JESHO.{zh-bilingual.md,md}.before-audit-fixes`. Changed: bilingual Markdown (file 8101) and OCR Markdown (file 8100, the heading only); listed in `source-fixed.txt` (14 faults). No Literature Card repeated a corrected word. Not checked: translation beyond the scripted checks.

## Original-text subtree (2026-12-26)

`haring2003oral~1` 原文（中英对照）: 145 Cards under the root (146 stations): 10 division Cards (篇首, 引言, 行政记录, 分析模型, 口头实践, 文本的用途, 结论, 附录, 表1–3, 参考文献), 89 paragraphs (reference entries included), 5 lists, 1 section, 8 tables, 32 notes. `divisions.json`: front 1–22, 引言 23, 行政记录 67, 模型 165, 口头实践 219, 用途 329, 结论 389, 附录 399, 表 409, 参考文献 457. Tables 1–3 have no heading in the source; their division matches the Literature Card `8`.

`hand-plan.mjs` patches the plan after every `plan.mjs`: note 32, whose mark stands in the APPENDIX heading, is hung on the appendix division Card. Plan gates after the patch: `unplaced 0`, `sourceLinesNotVerbatim 0`, every note's host shows its mark.

Literature Cards with sources: 32 (23 from coverage records, 9 leads); one hand link (`7` → the appendix table, `hand-links.json`). 102 Side coordinates. Unlinked: none. `verify.mjs`: exit 0, 146 stations, `sourceBlocksNotVerbatim 0`, no faults. The Literature root got the pointer line. `zt-check --tree haring2003oral` afterwards: no fault.
