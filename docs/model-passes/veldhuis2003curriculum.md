Owner: Xingtong Chen

# `veldhuis2003curriculum` — On the Curriculum of the Neo-Babylonian School

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\ahc74\veldhuis2003curriculum\` (agent B, log `log.md`). Every box write ran under `D:/zt-digest/_post/ahc74/lockrun.mjs`.

**Source divisions** (bilingual Markdown, file 8173). The paper is a review article (JAOS 123, 2003) of Gesche's *Schulunterricht in Babylonien*. It has no numbered sections: the review text runs without headings, then the remarks on the ur5-ra excerpts carry one heading per tablet (BM 36282+ … BM 78113), then one closing paragraph ("In sum …") without a heading, then REFERENCES. The tree takes these three parts as its top line.

**Final top line** (Cards per top Card, from `check.mjs`): `1` 书评正文 (19, holds the structure Card `1|d`); `2` 对《ur5-ra》节选的评注 (21); `3` 结语 (1); `4` 术语表 (50); `5` 参考文献 (4). 95 Cards before, 96 now: one new Card (`2`).

**Crossers.** The digest filed the whole paper as one group chain `1|c…1|c|31`. The review text (`1|c` to `1|c|11`) stays under `1`. The 19 tablet remarks moved under the new Card `2` as Side branches `2|a`–`2|s`, one per tablet heading, in the source order (note 9 rides with BM 36331 at `2|b|a`). The closing paragraph `1|c|31` moved to the top line as `3`.

**Leads.** rewrite: `1` (old group summary → lead of the review text), `3` (old `1|c|31` → 结语, with the source line "结语段（In sum）"). New Card written as a lead: `2` (with a 小节索引 of the 19 tablets). The root index and the structure Card `1|d` were rewritten to the new top line. No content correction was needed.

**Gates.** `check.mjs`: top line as above, "95 Cards before, 96 now", no other fault. `zt-check --tree veldhuis2003curriculum`: no fault. Term relink and `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** 8 place lines in 3 Cited Cards, all from notes 3–5 and 7, whose marks are in the review text. All already pointed at `1`: retarget changed 0, addlink 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Done by script (`D:\zt-digest\_post\ahc74\B\srccheck.mjs`, the plan's page-split and note lists), with the PDF to confirm. Record: `D:\zt-digest\veldhuis2003curriculum\subtree-original\source-audit.md`, fixes in `source-fixes.json` and `source-fixes-2.json`.

- Note placement: notes 7–8 were printed after the heading BM 36282+, and note 9 inside BM 54010, though its mark is in BM 36331. They were moved up to the paragraph that carries the mark.
- Page splits: 3 body paragraphs cut at page breaks (pp. 2/3, 3/4, 5/6) with a note block or the review header between; joined.

Backup: `D:\zt\backups\source-normalize-20261226\Veldhuis_2003_Curriculum_Neo_Babylonian_School_JAOS.zh-bilingual.md.before-audit-fixes`. Changed: bilingual Markdown only (file 8173); listed in `source-fixed.txt` (5 faults). No Literature Card repeated a corrected word. Kept: the unmarked first-page note that names the reviewed book stays a paragraph of §1. Not checked: translation beyond the scripted checks; the transliterations sign by sign.

## Original-text subtree (2026-12-26)

`veldhuis2003curriculum~1` 原文（中英对照）: 84 Cards under the root (85 stations): 5 division Cards (篇首, §1 书评正文, §2 评注, §3 结语, 参考文献), 18 tablet headings (the first, BM 36282+, is shown on the §2 division Card), 39 paragraphs, 8 lists (transliterations), 9 notes, 5 tables. `divisions.json` (`numberedNotes: true`): front 1–15, §1 16, §2 157, §3 375, 参考文献 379. Plan gates: `unplaced 0`, `sourceLinesNotVerbatim 0`, `notesWhoseHostShowsNoMark 0`.

Literature Cards with sources: 41 (37 from coverage records, 4 leads), 81 Side coordinates. Unlinked: none. `verify.mjs`: exit 0, 85 stations, `sourceBlocksNotVerbatim 0`, no faults. The Literature root got the pointer line. `zt-check --tree veldhuis2003curriculum` afterwards: no fault.
