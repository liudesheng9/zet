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

**Faults of the source as first built** (corrected afterwards, see *Source check* below). The copy keeps what the source holds, so these appear in the subtree:
- Chapter 3: the source prints a second, Chinese-only run of notes 1–80 (lines 6037–6203). Those notes stand as Chinese-only Cards next to the first print.
- Reprinted notes: chapter 8 notes 99 and 102; chapter 9 notes 15, 20, 42, 125, 126 and 134 (a reprint block at lines 9149–9171); Introduction note 38.

**Tool fix met on the way.** Chapter 7 notes 116 and 117 are marked as HTML `<sup>116</sup>` inside a table, a form `plan.mjs` did not read. `markRe` now reads `<sup>N</sup>` as a fifth mark form (test added).

**Link.** 371 Literature Cards with sources (coverage 355, lead 12, heading 3, text 1), unlinked 0. Two text matches were wrong and were corrected in `links.json`: `7|b` now takes the section heading "The Genre of the Cause" (it had matched the subsection heading COLLECTIVE BIOGRAPHY), and `9|d` takes "The Natural Theology of the Cause" (it had matched notes 91 and 96). Side coordinates: 913. `verify.mjs`: 2,417 stations, 0 faults, `sourceBlocksNotVerbatim` 0. Backup: `D:\zt\backups\zt.sqlite3.pre-original-becker2006fear-20261214`.

## Structure Card, 2026-12-14

The owner's rule after this run: organizing always rewrites the structure Card. `/13` now follows the organized tree. It lists 卷首, the Introduction, chapters 1–9 and the Conclusion in order. Each division has one line (its question, its conclusion, and how it follows from the division before) and its section heads as 关键卡片, with the Ḥenānā appendix among chapter 9's sections. The Term list and the Cited list follow. The old text named the digest's groups (`2|d`, `9|d`, `11|f`) as if they were chapters, with wrong chapter numbers.

## Source check against the PDF, 2026-12-14

The owner's rule: a subtree build checks the bilingual Markdown against the PDF for OCR, alignment and translation, and corrects what differs. A subagent checked the whole file. It compared every English block with the PDF text layer and counted the notes per section. It also read rendered pages, and checked translations on 121 body paragraphs and 484 notes. Report and fixes: `D:\zt\backups\source-normalize-20261214\becker2006fear.source-audit.md` and `.source-fixes.json` (182 entries).

| Kind | Findings | Fix entries |
|---|---:|---:|
| Text printed twice (second Chinese run of chapter 3 notes 1–80; chapter 8 notes 99, 102; a chapter 9 reprint block; a second Chinese version of four chapter 7 table rows) | 4 | 104 |
| Note tails filed after a reprint (chapter 3 n. 81, chapter 9 n. 134) | 2 | 8 |
| Section headings at the wrong level | 15 | 30 |
| Page splits the plan cannot join | 5 | 20 |
| English OCR ("Hierothos" → "Hierotheos") | 1 | 1 |
| Chinese line that only repeats the English | 9 | 9 |
| Mistranslations | 9 | 10 |

The mistranslations corrected are these:
- *terminus post quem* rendered 最早下限 (now 年代上限);
- a dropped phrase on the "School of the Persians";
- holy men "around him" (they came from everywhere);
- 很可能 for "it is possible";
- "willingly duped" turned into deliberate deception;
- a page-cut note whose two Chinese halves did not join;
- "it is unclear" left out;
- *gawwā* rendered 社团 where it means "the universal";
- "in versio" read as a Latin translation.

No note was lost, and the alignment of English and Chinese blocks had no fault. The OCR is good: one English word was wrong. Diacritics, Greek and Syriac were compared on rendered pages only.

**Corrections made.**
- Archive files: the bilingual Markdown (file 4629, new SHA-256 `59f3c966…`) and the OCR Markdown (file 4627, the one OCR word; new SHA-256 `74a6cade…`). Backups are `*.before-audit-fixes` in `D:\zt\backups\source-normalize-20261214\`. Relinked in the Scholar Archive on 2026-12-15 with notes that name the new SHA-256.
- Subtree: `becker2006fear~1` was brought in line in place by `sync.mjs`. It made 307 edits (most are renumbered paragraph titles), 1 new Card, 61 moves, 45 Side reorders and 99 deletions, and 0 stations are out of place. The subtree now has 2,318 Cards: 913 paragraphs and 1,259 notes, which equals the highest note number of every section. Relinked: 371 Literature Cards with sources, unlinked 0, Side coordinates 909. `verify.mjs`: 2,319 stations, 0 faults, `sourceBlocksNotVerbatim` 0. Backup before the sync: `D:\zt\backups\zt.sqlite3.pre-source-sync-20261214`.
- Literature Cards that repeated a corrected error: `1|f` (年代上限) and `11|f|10` (the holy men).

**Left as they are.** Misprints of the print itself are kept (listed in the report). *Diodore* is rendered 狄奥多尔, the same as *Theodore*, but a qualifier always stands beside it. The *Cause* has several Chinese titles, always with "Cause" beside them.

