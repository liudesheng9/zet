Owner: Xingtong Chen

# `peterson2011personal` — The Personal Name Lists in the Scribal Curriculum of Old Babylonian Nippur: an Overview

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\ahc74\peterson2011personal\` (agent B, log `log.md`). Every box write ran under `D:/zt-digest/_post/ahc74/lockrun.mjs`.

**Source divisions** (bilingual Markdown, file 8147): an introduction without a heading; numbered sections 1–8, one per personal name list (Nin-nin, dInana-teš₂, Ba-[...], A-a-kal-la, the Diverse Initial Element list, Lu₂-dEn-lil₂, the Theophoric list, Ur-ki); "Other PN Lists" with a)–c); "Function of the Personal Name Lists in the Scribal Curriculum" with Tables 1–2; the Appendix (a catalog of sources, one block per list); the Bibliography.

**Final top line** (Cards per top Card, from `check.mjs`): `1` 引言 (7, holds the structure Card `1|d`); `2` §1 《Nin-nin》 (5); `3` §2 《dInana-teš₂》 (4); `4` §3 《Ba-[...]》 (4); `5` §4 《A-a-kal-la》 (2); `6` §5 多样首要素人名表 (3); `7` §6 《Lu₂-dEn-lil₂》 (3); `8` §7 含神名人名表 (3); `9` §8 《Ur-ki》 (9); `10` 其他人名表 (9); `11` 人名表在书吏课程中的功能 (9); `12` 附录 (55); `13` 术语表 (80); `14` 参考文献 (46). 235 Cards before, 240 now: five new Cards (§3, §5, §7, 其他人名表, 功能).

**Crossers.** The digest groups joined two sections each: group 3 held §2 and §3, group 4 held §4 and §5, group 5 held §6 and §7, group 6 held §8, Other PN Lists and Function. The second section of each pair moved to a new top Card. Group 6 was split three ways (§8 stays on the old Card `9`). Group 8 (the catalog of Ur-ki and Ur-dNanše) was the end of the appendix: it now follows the theophoric catalog inside the appendix chain as `12|a|31`. Three note Cards were filed under the section after their own: the continuation of notes 5–6 (now `1|c|1|a|a`), of notes 10–11 (now `2|a|2|a`) and of note 14 (now `3|a|1|a`).

**Leads.** rewrite: `1`, `2`, `3`, `5`, `7`, `9` (old group summaries, cut to their own section), `12` (with an index of the nine catalog blocks), `12|a|31` (catalog lead, its index now links each block). New Cards written as leads: `4`, `6`, `8`, `10` (小节索引 a–c), `11` (with Tables 1–2). The root index and the structure Card `1|d` were rewritten to the new top line. No content correction was needed.

**Gates.** `check.mjs`: top line as above, "235 Cards before, 240 now", no other fault. `zt-check --tree peterson2011personal`: no fault. Term relink and `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** 106 place lines in the Cited Cards; the map from bilingual lines to sections retargeted 43 lines in 16 Cards (mostly the old group anchors `3`, `5`, `9` to their own section), 63 were already right. A second plan run: changed 0. addlink: 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Done by script (`D:\zt-digest\_post\ahc74\B\srccheck.mjs`, the plan's note and page-split lists, a mixed-language duplicate finder), with the PDF to confirm. Record: `D:\zt-digest\peterson2011personal\subtree-original\source-audit.md`, fixes in `source-fixes.json` and `source-fixes-2.json`. The paper prints its footnotes at the foot of each page, and the Markdown kept the page order, so most faults are breaks at page ends.

- Page splits: 8 body paragraphs cut at a page end and continued after the notes on the next page; joined.
- Notes cut: notes 5, 29 and 58 continued on a later page or after broken copies; joined.
- Note placement: 20 notes (6, 10–11, 14, 15–16, 21–23, 31–34, 36–41, 61) were printed under the next heading or in the bibliography; moved to the section that carries the mark. Note 1 (the author's thanks) moved onto the title page, where its mark is.
- Note marks: notes 45 and 49 began with a plain number (also fixed in the OCR file).
- Duplicates: 6 half-translated copies of catalog lines and of note 58, and one Chinese fragment "（承上）"; removed.
- One catalog line cut in two, its second half read as a note; joined.

Backups: `D:\zt\backups\source-normalize-20261226\Peterson_2011_Personal_Name_Lists_Scribal_ZFAUVA.zh-bilingual.md.before-audit-fixes` and `….md.before-audit-fixes`. Changed: bilingual Markdown (file 8147), OCR Markdown (file 8146, the two note marks); listed in `source-fixed.txt` (30 faults). No Literature Card repeated a corrected word. Explained: note 49's mark stands in the appendix heading "Type II reverse", so its host list shows no mark. Not checked: translation beyond the scripted checks; the catalog entry by entry.

## Original-text subtree (2026-12-26)

`peterson2011personal~1` 原文（中英对照）: 342 Cards under the root (343 stations): 14 division Cards (篇首, 引言, §1–§8, 其他人名表, 功能, 附录, 参考文献), 66 subsection headings, 111 paragraphs, 87 lists (catalog blocks and the Ur-ki paradigm), 60 notes (note 1 stands on the title page Card), 4 tables. `divisions.json`: front 1–14, 引言 15, §1 49, §2 79, §3 105, §4 117, §5 135, §6 165, §7 185, §8 203, 其他 269, 功能 361, 附录 429, 参考文献 2730. Plan gates: `unplaced 0`, `sourceLinesNotVerbatim 0`, `notesWhoseHostShowsNoMark 1` (note 49, explained above).

Literature Cards with sources: 113 (99 from coverage records, 13 leads, 1 heading), 300 Side coordinates. Unlinked: none. `verify.mjs`: exit 0, 343 stations, `sourceBlocksNotVerbatim 0`, no faults. The Literature root got the pointer line. `zt-check --tree peterson2011personal` afterwards: no fault.
