# Post-Digest Passes Report: `meredith2026craftworkers`

- Owner: Xingtong Chen
- Book: Hallie G. Meredith, *The Roman Craftworkers of Late Antiquity: A Social History of Glass Production and Related Industries* (Cambridge University Press, 2026), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

Run on the owner's request together with `becker2006fear`, `cribiore2007libanius` and `stenger2022education` (see `becker2006fear.md` for the request). Live box, tree not locked. Backup before any move: `D:\zt\backups\zt-before-becker-cribiore2007-meredith-stenger-organize-20261214.sqlite3`.

### Source structure

Front matter (title pages, contents, list of figures, acknowledgements, two lists of abbreviations); four Parts: Part I "Introduction" (chapters 1–3), Part II "Discovering the Unknown Maker" (chapters 4–6), Part III "Late Roman Process Art" (chapters 7–9), Part IV "Tools, Objects and Anonymous Makers in Inter-industry Relations" (chapters 10–11); chapter 12, the Conclusion; references; index. Chapters have up to three levels of sections. The Parts have no text of their own beyond a title page, so the chapters are the top line, and the Parts are named in the root index and in each chapter summary's 在全书中的位置 line.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 卷首 | 11 |
| `/2`–`/13` | chapters 1–12 | 16–61 each |
| `/14` | structure Card | 1 |
| `/15` | 术语表 | 740 |
| `/16` | 参考文献 | 1,350 |

Every Card was placed by its source lines. The Term list (740 Cards) and the Cited list (1,350 Cards) together exceed a batch's limit of 2,000 renamed Cards. So the Cited list was parked as a Side branch of `/1`, the chapters were moved in batches of 20, 6 and then 1 operation, and the Cited list was moved back after the Term list.

**Crossers and how they were settled.** The end of two chapter conclusions had stayed at the head of the next chapter. They were moved after the leads, in one batch (`fix/mer.txt`, 0 broken Links):
- Chapter 3's conclusion (old `5|a`) is now the section `4|g`.
- The last part of chapter 10's conclusion (old `12|a`) now closes that conclusion, as `11|i|2`.

The summaries of `/4`, `/5`, `/11` and `/12` were corrected for these moves.

**Summary leads.** 31 entries (25 rewrites, 6 demotes): `/1`–`/13` and 18 section heads. The demotes are `3|b`, `7|b`, `8|f`, `10|c`, `12|h` and `12|j`: each old head was a paragraph Card that speaks only for the opening of its section, so it now opens that section under a new summary. In `3|b` the note Card `3|b|a` stayed with the old head. The summary of `/1` names the author as Hallie G. Meredith (哈莉·G·梅雷迪思), as the title page and the author biography print her. The root index lists the new top line with the four Parts. The structure Card keeps its digest-group list, as in `stein2005real`. `check.mjs`: no fault. `term-relink`: 5 Term links added and 2 repaired on 4 Cards, then 0 on a second run.

**Calls that could go the other way.** The contents page prints chapter 12 under Part IV, with no Part heading of its own. It is the book's conclusion, so it stands after Part IV on the top line, in the tree and in the subtree.

## Original-text subtree (`zt-original-text-subtree`), 2026-12-14

`meredith2026craftworkers~1`: 2,436 Cards. The top line follows the source: 卷首, the four Parts with their chapters as Side branches, 第 12 章 结语 after Part IV, references, index. Part II's heading (PDF p. 114) is printed in the text; the first build had missed it and took its title from the contents page. Kinds: 4 divisions, 4 Parts, 11 chapters, 149 sections, 733 paragraphs, 1,426 notes, 73 figures (74 of 74 images mapped), 35 lists, 1 table. There are 28 page splits joined and unplaced 0.

**Notes as first built** (corrected afterwards, see *Source check* below). The counts per chapter showed these faults of the source:
- Notes lost: chapter 2 notes 34–40 and chapter 8 notes 66–71 and 134 (their marks stand in the text, but the notes are not printed).
- Note pages printed twice: chapter 2 (83, 84, 86), chapter 3 (8–11), chapter 4 (64, 69, 74, 75, 84, 85, 89, 109, 110), chapter 5 (13 notes), chapter 6 (14, 27, 34) and chapter 10 (9). The reprints stand as their own Cards.
- Note 74 of chapter 4 is printed (twice) before the paragraph that carries its mark. Both prints were filed under that paragraph by hand in `plan.json` before the write.

**Tool fixes met on the way** (tests added).
- The OCR had glued six runs of notes under the last lines of a paragraph. In chapter 2, for example, notes 25–29 were glued to a quotation. `parse.mjs` now cuts the notes off the paragraph and pairs them with their glued translation by number.
- A Chinese note line in Latin letters that ends on `。` is read as the Chinese twin of its note.
- A chapter title that opens on its bare number (`2 二元对立之外…`) gives the Card title `第 2 章 二元对立之外…`.
- A `back` division takes a `title`, so chapter 12 stands as `第 12 章 结语`.

**Link.** 515 Literature Cards with sources (coverage 484, lead 13, heading 18), unlinked 0. One heading match was wrong: `3|c` now takes its section heading "Reductive Binaries in Art History" in place of the subheading "Production Processes" (`hand-links.json`). Side coordinates: 2,182. `verify.mjs`: 2,437 stations, 0 faults. `sourceBlocksNotVerbatim` 2: the two halves of chapter 4's note 2, whose epigraphic `[[—]]` is stored as `&#91;—]&#93;` so that it does not read as a Link. Backup: `D:\zt\backups\zt.sqlite3.pre-original-meredith2026craftworkers-20261214`.

## Structure Card, 2026-12-14

The owner's rule after this run: organizing always rewrites the structure Card. `/14` now follows the organized tree. It lists 卷首 and chapters 1–11 under the headings of the four Parts, then chapter 12, the Conclusion. Each division has one line and its section heads as 关键卡片. The Term list and the Cited list follow.

## Source check against the PDF, 2026-12-14

The owner's rule: a subtree build checks the bilingual Markdown against the PDF and corrects what differs. A subagent compared the English with the PDF text layer and counted the notes in both languages. It checked headings, figures and Greek on rendered pages and read 72 translated paragraphs. Report and fixes: `D:\zt\backups\source-normalize-20261214\meredith2026craftworkers.source-audit.md` and `.source-fixes.json` (396 entries).

**The "lost" notes are in the book.** Chapter 2 notes 34–40 (PDF p. 63), chapter 8 notes 66–71 (PDF p. 245) and note 134 (PDF p. 258) are printed in the PDF. Both the bilingual and the OCR Markdown had dropped them. The 14 notes were restored from the PDF, with a new Chinese translation that no one has reviewed yet.

| Kind | Fix entries | What |
|---|---:|---|
| Text printed twice | 60 | 29 notes printed twice (chapters 2–6, 10), 10 extra Chinese renderings in the front matter, a repeated Chinese sentence (chapter 9) |
| Notes lost | 4 | the 14 notes above |
| Notes cut or glued | 40 | 10 notes whose continuation on the next page stood as a paragraph, including the runs glued under paragraphs |
| Note marks | 20 | chapter 4 note 74 moved under its mark, 8 notes that began with a bare number, a repeated mark 17 (chapter 10), a mark inside math (chapter 9) |
| Page splits | 6 | two paragraphs the plan could not join |
| Headings | 230 | chapter subtitles of chapters 2, 4 and 7 written as plain lines; levels made to follow the print |
| English OCR | 36 | Greek in chapter 3 note 3 and chapter 8 notes 63–64, "Ḳuḳ", "helixes", 27 lines of italics set as TeX math |
| Mistranslations | 0 | none that changes the meaning in the sample |

The note count now equals the highest number in every chapter (1,407 notes). Chapter titles read "Title: Subtitle" where the print has a subtitle, and Part II stands at its printed heading.

**Corrections made.**
- Archive files: the bilingual Markdown (file 4646) and the OCR Markdown, which got 18 English word fixes and the 14 restored English notes. Four italic or Greek fixes found no unique place in the OCR Markdown and were left there. Backups are `*.before-audit-fixes` in `D:\zt\backups\source-normalize-20261214\`. Relinked in the Scholar Archive on 2026-12-15 with notes that name the new SHA-256.
- Subtree: `meredith2026craftworkers~1` was updated in place by `sync.mjs`. It made 1,171 edits (renumbered titles, and the chapter titles with subtitles), 28 new Cards, 530 moves, 31 Side reorders and 73 deletions, and 0 stations are out of place. The subtree now has 2,391 Cards: 712 paragraphs and 1,407 notes. Relinked: 515 Literature Cards with sources (the hand link of `3|c` kept), unlinked 0, Side coordinates 2,146. `verify.mjs`: 2,392 stations, 0 faults, `sourceBlocksNotVerbatim` 2 (chapter 4 note 2's escaped `[[—]]`, as before). The plan no longer needs the hand rehost of note 74.
- Literature Card: `1|e|1` (Mosad ha-Rav Ḳuḳ).

**Left as they are.** The print's misprints (instucto, aften, eight-century, "Stanwood, WI"). The lunate sigma and the underdots of the print's Greek. The subtitle of chapter 12, which stands as a section Card because the chapter is a back division.

