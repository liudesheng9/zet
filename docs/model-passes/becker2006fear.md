# Post-Digest Passes Report: `becker2006fear`

- Owner: Xingtong Chen
- Book: Adam H. Becker, *Fear of God and the Beginning of Wisdom: The School of Nisibis and Christian Scholastic Culture in Late Antique Mesopotamia* (University of Pennsylvania Press, 2006), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

Run on the owner's request together with `cribiore2007libanius`, `meredith2026craftworkers` and `stenger2022education`. The request asked for the source's own structure, a look at how the sibling books were organized, and then the original-text subtree. Live box, tree not locked. Backup before any move: `D:\zt\backups\zt-before-becker-cribiore2007-meredith-stenger-organize-20261214.sqlite3`.

### Source structure

Front matter (title page, contents, preface, a note on transliteration, a chronology); an Introduction with its own sections; nine chapters, each with one or two levels of sections; a Conclusion; the notes gathered at the back by chapter; bibliography; index. There are no Parts. The appendix on Ḥenānā of Adiabene ("Ḥenānā of Adiabene and the Decline of the School of Nisibis") is printed at the end of chapter 9 and belongs to that chapter, so it is a section of chapter 9, not a top Card. Chapters are the top line.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 卷首 | 8 |
| `/2` | 导论 (new summary Card) | 42 |
| `/3`–`/11` | chapters 1–9 (the Ḥenānā appendix inside `/11`) | 18–52 each |
| `/12` | 结论 | 9 |
| `/13` | structure Card | 1 |
| `/14` | 术语表 | 432 |
| `/15` | 参考文献 | 246 |

The digest had filed the book in 14 group Cards, several of which held the end of one chapter and the start of the next. Every Card was placed by its source lines (coverage, section files and audit Cards). The planner took the upper median of a Card's lines, so a Card that cites an earlier page goes with the page it summarizes. The moves went in one batch with 0 broken Links.

**Crossers and how they were settled.**
- The old `/2` (the Introduction's account of the "East-Syrian school movement") became the head of that Introduction section, `2|d`. A new Card `/2` leads the whole Introduction.
- The old `/10`, a group that began with chapter 7's natural theology, became the head of that section (`9|d`).
- The old `/13` became the head of chapter 9's section on the explicit criticism of "philosophy" (`11|f`).
- In chapter 5, the head of "The Genre of the Cause" (`7|b`) holds the four genre subsections (CAUSE, PROTREPTIC, CHAIN, COLLECTIVE BIOGRAPHY).

**Summary leads.** 16 entries (15 rewrites, 1 demote): `/1`–`/12` and the section heads `2|d`, `7|b` (demote: the old Card is the section's own first paragraph and now opens it), `9|d` and `11|f`. The root index lists the new top line. The structure Card keeps its digest-group list, as in `stein2005real`: each line links a Card that is still inside the part the line describes. `check.mjs`: no fault. `term-relink`: 5 Links repaired on 8 Cards, then 0 on a second run.

## Original-text subtree (`zt-original-text-subtree`), 2026-12-14

`becker2006fear~1`: 2,416 Cards (7 divisions, 9 chapters, 59 sections, 918 paragraphs, 1,352 notes, 67 lists, 4 tables). There are 40 page splits joined, unplaced 0, notes whose host shows no mark 0, and source lines not verbatim 0. The notes stand in the back `notes` division of the source, and each one is filed as the Side successor of the paragraph that carries its mark.

**Faults of the source, kept as they stand.** The copy keeps what the source holds, so these appear in the subtree:
- Chapter 3: the source prints a second, Chinese-only run of notes 1–80 (lines 6037–6203). Those notes stand as Chinese-only Cards next to the first print.
- Reprinted notes: chapter 8 notes 99 and 102; chapter 9 notes 15, 20, 42, 125, 126 and 134 (a reprint block at lines 9149–9171); Introduction note 38.

**Tool fix met on the way.** Chapter 7 notes 116 and 117 are marked as HTML `<sup>116</sup>` inside a table, a form `plan.mjs` did not read. `markRe` now reads `<sup>N</sup>` as a fifth mark form (test added).

**Link.** 371 Literature Cards with sources (coverage 355, lead 12, heading 3, text 1), unlinked 0. Two text matches were wrong and were corrected in `links.json`: `7|b` now takes the section heading "The Genre of the Cause" (it had matched the subsection heading COLLECTIVE BIOGRAPHY), and `9|d` takes "The Natural Theology of the Cause" (it had matched notes 91 and 96). Side coordinates: 913. `verify.mjs`: 2,417 stations, 0 faults, `sourceBlocksNotVerbatim` 0. Backup: `D:\zt\backups\zt.sqlite3.pre-original-becker2006fear-20261214`.
