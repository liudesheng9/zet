Owner: Xingtong Chen

# `robson2001tablet` — The tablet House: a scribal school in old Babylonian Nippur

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\ahc74\robson2001tablet\` (agent B, log `log.md`). Every box write ran under `D:/zt-digest/_post/ahc74/lockrun.mjs`.

**Source divisions** (bilingual Markdown, file 8151): title and author; INTRODUCTION; THE ARCHAEOLOGY OF HOUSE F; ELEMENTARY EDUCATION IN HOUSE F; SUMERIAN LITERATURE IN HOUSE F; SUMERIAN AND AKKADIAN IN HOUSE F AND AREA TA; CONCLUSIONS; ACKNOWLEDGEMENTS; REFERENCES; RÉSUMÉ and ABSTRACT. The paper has no subsections: the headings I–IV and P belong to Table 1, and the four Phase headings belong to Table 2. The paper does not number its sections, so the top line numbers them 1–7 in source order.

**Final top line** (Cards per top Card, from `check.mjs`): `1` §1 引言 (4, holds the structure Card `1|d`); `2` §2 考古学发现 (10); `3` §3 初级教育 (12); `4` §4 苏美尔语文学 (10); `5` §5 苏美尔语和阿卡德语 (4); `6` §6 结论 (9); `7` §7 法文摘要与英文摘要 (1); `8` 术语表 (74); `9` 参考文献 (47). 169 Cards before, 172 now: three new section Cards (§2, §3, §5).

**Crossers.** Group 1 held §1, §2 and §3 in one chain (`1|c…1|c|15`): cut at §2 (`1|c|2`) and §3 (`1|c|7`), and the two chains moved under the new §2 and §3 Cards. Group 2 held §4 and §5: cut at §5 (`2|a|9`). Group 3 held §6 and the abstracts: the abstracts Card (`3|a|6|a`) became top Card `7`. The Card on notes 44–45 (`3|a|a`, filed under the conclusion because the notes are printed on its first page) went beside `5|a|1`, the §5 note whose text carries the marks.

**Leads.** rewrite: `1` (old group-1 summary → §1 lead), `4` (old group-2 summary → §4 lead), `6` (old group-3 summary → §6 lead), `7` (abstracts Card, new title and position line). New section Cards written as short summaries: `2`, `3`, `5`. No section has subsections, so no demote and no 小节索引. The root index and the structure Card `1|d` were rewritten to the new top line (no group wording).

**Corrections.** `7`: "十八世纪尼普尔" → "公元前十八世纪尼普尔" (the abstract means the eighteenth century BCE). `5|a|1|a`: its text said the notes belong to the section "before" and linked the old group Card. It now names §5 and links `5`, and its source line reads §5 (notes 44–45, printed on the first page of the conclusion).

**Gates.** `check.mjs`: top line as above, "169 Cards before, 172 now", no other fault. `zt-check --tree robson2001tablet`: no fault. Term relink: `cards_changed 2`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** Line numbers count the bilingual source (scholar 8151, as `cited/plan.json` names it). `map.json` maps each heading to its section Card; footnotes 1–3 map to §1 and 44–45 to §5, where their marks are. Retarget: 92 place lines changed (§2 → `2`, §3 → `3`, §5 → `5`, notes 44–45 → `5`), 66 already correct, 0 without a line number, 32 Cards edited. Added Links: 0 (every place line had one). Relink `-PlanOnly` afterwards: `cards_changed 0, complete true, cards_refused 0`; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Done by script (`D:\zt-digest\_post\ahc74\B\srccheck.mjs`, the plan's page-split and note lists), with the PDF text layer to confirm. Record: `D:\zt-digest\robson2001tablet\subtree-original\source-audit.md`, fixes in `source-fixes.json` (round 1), `source-fixes-2.json` and `source-fixes-3.json` (later rounds, line numbers of the file after the round before).

- Page splits: 4 paragraphs cut at a page break with a figure, a table or notes between them, which `plan.mjs` did not join (EN and ZH, 16 entries).
- Alignment: the author block at the end had the Chinese name and affiliation out of order and a stray `-->` (3 entries).
- Note placement: footnotes 1–3, 12–14 and 44–45 were printed after the next section heading on the same page, so `plan.mjs` (which looks for a note's mark only inside its division) filed them as paragraphs of the next section. They were moved up before that heading, on the same PDF page (19 entries).
- Note mark: Fig. 8 caption `Level  $10^{12}$` → `Level 10 $^{12}$` (PDF p. 8), in the bilingual and the OCR file.

Backups: `D:\zt\backups\source-normalize-20261226\Robson_2001_Tablet_House_Scribal_School_RDAEDAO.zh-bilingual.md.before-audit-fixes` and `….md.before-audit-fixes`. Files changed: bilingual Markdown (file 8151), OCR Markdown (file 8150); listed in `source-fixed.txt` (9 faults). No Literature Card repeated a corrected word. Not checked: translation beyond the scripted checks, table cells against the PDF.

## Original-text subtree (2026-12-26)

`robson2001tablet~1` 原文（中英对照）: 191 Cards under the root (192 stations): 10 division Cards (篇首, §1–§6, 致谢, 参考文献, §7), 11 table-part headings, 92 paragraphs, 6 lists, 47 notes (§1 1–3, §2 4–14, §3 15–20, §4 21–41, §5 42–45, §6 46–47), 16 figures, 9 tables. `divisions.json`: front 1–15, §1 16, §2 46, §3 188, §4 432, §5 660, §6 702, 致谢 750, 参考文献 758, §7 858; `numberedNotes: true`. Plan gates: `unplaced 0`, `sourceLinesNotVerbatim 0`, `notesWhoseHostShowsNoMark 0`, 10 page splits joined.

Hand step: note 12 is marked in the caption of Fig. 8, and `plan.mjs` files a note only under a paragraph or heading, so it stood as a paragraph. `subtree-original\hand-plan.mjs` (run after `plan.mjs`) made it a note, Side successor of the Fig. 8 Card, and renumbered the later §2 paragraphs.

Literature Cards with sources: 50 (42 from coverage records, 8 leads), 136 Side coordinates; unlinked 0, matches by text alone 0; no hand links. `verify.mjs`: exit 0, 192 stations, `sourceBlocksNotVerbatim 0`, no faults. The Literature root got the pointer line. `zt-check --tree robson2001tablet` afterwards: no fault.
