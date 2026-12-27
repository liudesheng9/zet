Owner: Xingtong Chen

# `baines1983literacy` — Literacy and Ancient Egyptian Society

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\ahc74\baines1983literacy\` (agent B, log `log.md`). Every box write ran under `D:/zt-digest/_post/ahc74/lockrun.mjs`.

**Source divisions** (bilingual Markdown, file 8045). The Curl Lecture 1981 (Man 18, 1983): title and author; an opening without a heading (abstract and introduction, Figure 1, Table 1); "Description" (with run-in heads such as "Origins and development." and "Status and dissemination; forms of the script.", Figure 2, Tables 2–3); "Stability and change: cognitive aspects" (run-in heads "Texts and their applications." and "Stability and change."); NOTES (endnotes 1–48); REFERENCES. The sections are not numbered.

**Final top line** (Cards per top Card, from `check.mjs`): `1` 引言, with the abstract (8, holds the structure Card `1|d`); `2` 论述 (30); `3` 稳定与变迁：认知维度 (23); `4` 术语表 (99); `5` 参考文献 (129). 289 Cards before, 290 now: one new Card (`2`).

**Crossers.** Group 1 held the opening and "Description" in one chain: the Description Cards (`1|c|5`–`1|c|32`) moved under the new Card `2` (now `2|a`–`2|a|27`).

**Leads.** rewrite: `1` (old group summary, cut to the opening), `3`. New Card written as a lead: `2`. The root index and the structure Card `1|d` were rewritten to the new top line. No content correction was needed.

**Gates.** `check.mjs`: top line as above, "289 Cards before, 290 now", no other fault. `zt-check --tree baines1983literacy`: no fault. Term relink and `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** The map follows the sections and, in the NOTES, the section that carries each endnote's mark (the acknowledgement and note 1 → `1`, notes 2–37 → `2`, notes 38–48 → `3`). Retarget changed 115 place lines in 47 Cards (the Description lines pointed at `1`). 135 place lines from the NOTES had no `另见`; addlink added it (59 Cards). A second plan run: 0 changes, 343 lines right.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Done by script (`D:\zt-digest\_post\ahc74\B\srccheck.mjs`, the plan's note and page-split lists), with the PDF to confirm. Record: `D:\zt-digest\baines1983literacy\subtree-original\source-audit.md`, fixes in `source-fixes.json` and `source-fixes-2.json`.

- Page splits: 15 body paragraphs cut at a page end and continued after a note, figure or table; joined. The Chinese continuations mostly began with "……", which was dropped. Page markers at the head of a continuation stay on their own line.
- The Chinese of the p.3/4 paragraph was printed twice, once cut and once whole; the whole copy was kept.
- Endnotes 7 and 25 continued on the next page; joined.
- The author's note "*The Curl Lecture 1981." (mark ★ in the title) moved onto the title page.

Backup: `D:\zt\backups\source-normalize-20261226\Baines_1983_Literacy_Ancient_Egyptian_Society_Man.zh-bilingual.md.before-audit-fixes`. Changed: bilingual Markdown only (file 8045); listed in `source-fixed.txt` (19 faults). No Literature Card repeated a corrected word. Not changed: the figure captions stay paragraphs; the run-in heads stay inside their paragraphs. Not checked: translation beyond the scripted checks.

## Original-text subtree (2026-12-26)

`baines1983literacy~1` 原文（中英对照）: 274 Cards under the root (275 stations): 6 division Cards (篇首, 引言, 论述, 稳定与变迁, 注释, 参考文献), 203 paragraphs (reference entries included), 2 lists, 4 tables, 1 figure (Figure 2), 59 notes: endnotes 1–48, the table notes of Figure 1 (6) and Table 3 (4), and the asterisk note of Figure 2. `divisions.json`: front 1–18, 引言 19, 论述 84, 稳定与变迁 312, 注释 426 (kind notes), 参考文献 632.

`hand-plan.mjs` patches the plan after every `plan.mjs`: each endnote is hung on the body paragraph that carries its mark (plan.mjs can point a notes division at one division only, and the marks lie in three), and Figure 2 goes back to its place in 论述, with its asterisk note as the figure's Side note. Plan gates after the patch: `unplaced 0`, `sourceLinesNotVerbatim 0`, every numbered note's host shows its mark. The asterisk of the Figure 2 note is printed inside the image, so the figure Card shows no mark (explained). The NOTES division Card keeps only the unnumbered acknowledgement.

Literature Cards with sources: 61 (57 from coverage records, 4 leads), 96 Side coordinates. Unlinked: none. `verify.mjs`: exit 0, 275 stations, `sourceBlocksNotVerbatim 0`, no faults. The Literature root got the pointer line. `zt-check --tree baines1983literacy` afterwards: no fault.
