Owner: Xingtong Chen

# `tinney1999curricular` — On the Curricular Setting of Sumerian Literature

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\ahc74\tinney1999curricular\` (agent B, log `log.md`). Every box write ran under `D:/zt-digest/_post/ahc74/lockrun.mjs`.

**Source divisions** (bilingual Markdown, file 8167): title page with the table of contents and the epigraph; 0. Introduction; 1. Notation and terminology (1.1–1.4); 2. The Tetrad (2.1–2.5; 2.6 with 2.6.1–2.6.4; 2.7 with 2.7.1–2.7.3); 3. The Decad (3.1, 3.2); 4. Conclusions; Appendices 1–4 (source lists of Li B, Id B, Eb A, Nd A). The paper has no reference list (its citations are in footnotes), so the tree has no Cited list.

**Final top line** (Cards per top Card, from `check.mjs`): `1` §0 引言 (4, holds the structure Card `1|c`); `2` §1 记号与术语 (8); `3` §2 四篇集 (24); `4` §3 十篇集 (13); `5` §4 结论 (5); `6` 附录1–4 (5); `7` 术语表 (68). 124 Cards before, 128 now: four new Cards (§1, 2.6, 2.7, 附录1–4).

**Crossers.** Group 1 held §0 and §1 in one chain (`1|b…1|b|8`): the §1 notes moved under the new §1 Card as one Side branch per subsection (preamble `2|a`, 1.1 `2|b` with its two following notes, 1.2 `2|c`, 1.3 `2|d`, 1.4 `2|e`). Group 2 held §2.1–§2.7.2 in one chain: each subsection became a Side branch of the old group Card, now the §2 lead (2.1–2.5 `3|a`–`3|e`), and the 2.6 and 2.7 notes went under two new subsection leads `3|f` and `3|g`. Group 3 held §2.7.3 and §3: the §2.7.3 notes (`3|g|c`, with the Card on notes 39–42) moved into 2.7, and the old group Card became the §3 lead with 3.1 (`4|a`) and 3.2 (`4|b`). Group 4 held §4 and the appendices: the four appendix Cards moved under a new top Card `6`.

**Leads.** rewrite: `1` (old group-1 summary → §0 lead), `3` (old group-2 summary → §2 lead, 小节索引 2.1–2.7), `4` (old group-3 summary → §3 lead, 小节索引 3.1–3.2), `5` (old group-4 summary → §4 lead). New Cards written as leads: `2` (§1, 小节索引), `3|f` (2.6, 小节索引 2.6–2.6.4), `3|g` (2.7, 小节索引 2.7.1–2.7.3), `6` (附录1–4, 附录索引). The root index and the structure Card `1|c` were rewritten to the new top line (no group wording). No content correction was needed.

**Gates.** `check.mjs`: top line as above, "124 Cards before, 128 now", no other fault. `zt-check --tree tinney1999curricular`: no fault. Term relink and `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** The tree has no Cited list and no Term Card place line with `另见` (the one `第 1 行` in a Term Card is a line of the hymn). Nothing to retarget.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Done by script (`D:\zt-digest\_post\ahc74\B\srccheck.mjs`, the plan's page-split and note lists), with the PDF text layer to confirm. Record: `D:\zt-digest\tinney1999curricular\subtree-original\source-audit.md`, fixes in `source-fixes.json` and `source-fixes-2.json` to `-4.json` (later rounds count the lines of the file after the round before).

- Page splits: 2 body paragraphs cut at a page break and not joined.
- Notes cut: note 60 (cut at a page break), note 36 (cut into three pieces, with half and a full copy of its Chinese), note 2 (its tail left as a paragraph).
- Duplicate: the Chinese of note 16 printed twice, with a stray `-->`.
- OCR italic: `$Enlildiriše$` → `*Enlildiriše*` (English and Chinese).
- Note placement: notes 1–8, 33–37 and 44 were printed after the next heading on the same page, so `plan.mjs` filed them under the wrong paragraph; they were moved up before that heading.
- Headings: the four appendix titles were plain text; they are now `##` headings.

Backups: `D:\zt\backups\source-normalize-20261226\Tinney_1999_Curricular_Setting_Sumerian_Literature_Iraq.zh-bilingual.md.before-audit-fixes` and `….md.before-audit-fixes`. Files changed: bilingual Markdown (file 8167), OCR Markdown (file 8166; italic, note 36 join, appendix headings); listed in `source-fixed.txt` (14 faults). No Literature Card repeated a corrected word. Not checked: translation beyond the scripted checks; the appendix tables cell by cell. Notes 46–51 have Chinese lines that repeat the English citation; citations stay English on purpose, so they were kept.

## Original-text subtree (2026-12-26)

`tinney1999curricular~1` 原文（中英对照）: 199 Cards under the root (200 stations): 10 division Cards (篇首, §0–§4, 附录 1–4), 22 subsection headings, 87 paragraphs, 14 lists (the parallel lines of Li B and Eb A and the typology lists), 61 notes (§0 1–8, §1 9–16, §2 17–44, §3 45–58, §4 59–61), 5 tables. `divisions.json`: front 1–20, §0 21, §1 65, §2 227, §3 725, §4 851, 附录 1–4 at 881, 887, 895, 901. Plan gates: `unplaced 0`, `sourceLinesNotVerbatim 0`, `notesWhoseHostShowsNoMark 0`.

Literature Cards with sources: 58 (46 from coverage records, 9 leads, 2 headings, 1 hand link), 178 Side coordinates. Hand link (`hand-links.json`): `6` (附录1–4) → the four appendix division Cards. Unlinked: none. `verify.mjs`: exit 0, 200 stations, `sourceBlocksNotVerbatim 0`, no faults. The Literature root got the pointer line. `zt-check --tree tinney1999curricular` afterwards: no fault.
