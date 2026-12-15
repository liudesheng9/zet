# Post-Digest Passes Report: `stenger2022education`

- Owner: Xingtong Chen
- Book: Jan R. Stenger, *Education in Late Antiquity: Challenges, Dynamism, and Reinterpretation, 300–550 CE* (Oxford University Press, 2022), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

Run on the owner's request together with `becker2006fear`, `cribiore2007libanius` and `meredith2026craftworkers` (see `becker2006fear.md` for the request). Live box, tree not locked. Backup before any move: `D:\zt\backups\zt-before-becker-cribiore2007-meredith-stenger-organize-20261214.sqlite3`.

### Source structure

Front matter (title page, acknowledgements, contents, abbreviations); an Introduction with no numbered sections; six chapters, each with numbered sections (1.1–1.5, 2.1–2.7, 3.1–3.5, 4.1–4.5, 5.1–5.6, 6.1–6.6); chapter 7, "Conclusion"; references; index. There are no Parts. The chapters are the top line, and each numbered section is a Side branch of its chapter.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 卷首 | 4 |
| `/2` | 导论 (new summary Card) | 18 |
| `/3`–`/8` | chapters 1–6 | 61–87 each |
| `/9` | 结论 | 15 |
| `/10` | structure Card | 1 |
| `/11` | 术语表 | 460 |
| `/12` | 参考文献 | 485 |

The digest's group Cards each held one or two sections, and several held the end of one chapter with the start of the next (for example, the old group that opened chapter 3 also held §2.7). Every Card was placed by its source lines. Each numbered section now opens on its own head, in the source's order.

**Summary leads.** 24 entries, all rewrites: `/1`–`/9` and 15 section heads (`3|c`, `3|d`, `4|c`, `4|e`, `5|b`, `5|c`, `5|e`, `6|b`, `6|c`, `6|d`, `7|c`, `7|d`, `7|e`, `8|c`, `8|e`). A head that had summarized two sections now speaks for its own section only. The Introduction and the Conclusion have no subdivisions, so their summaries carry no 小节索引. The root index lists the new top line. The structure Card keeps its digest-group list, as in `stein2005real`. `check.mjs`: no fault. `term-relink`: 0 changes.

## Original-text subtree (`zt-original-text-subtree`), 2026-12-14

`stenger2022education~1`: 1,882 Cards (4 divisions, 7 chapters with the Conclusion as chapter 7 as the source numbers it, 37 sections, 626 paragraphs, 1,180 notes, 28 lists). There are 19 page splits joined, unplaced 0, and source lines not verbatim 0.

**Notes as first built** (corrected afterwards, see *Source check* below). The counts per chapter showed these faults of the source:
- Notes lost: chapter 1 notes 74 and 75 (the marks stand in the text).
- Notes printed twice: chapter 1 (124, 147, 148), chapter 3 (64–66), chapter 4 (71, 74, 76), chapter 5 (50, 95, 178, 186), chapter 6 (39, 120) and chapter 7 (1).
- Ten notes stand under a paragraph that shows no mark for them. These are reprints filed by position, or notes whose marks the text lost.

Five notes in Latin letters with a Chinese full stop now pair with their English note (the `parse.mjs` fix recorded in `meredith2026craftworkers.md`).

**Link.** 478 Literature Cards with sources (coverage 454, lead 9, heading 14, text 1), unlinked 0. The one text match was wrong: the §3.2 summary `5|b` had matched note 40 and now takes its section heading (`hand-links.json`). Side coordinates: 1,639. `verify.mjs`: 1,883 stations, 0 faults, `sourceBlocksNotVerbatim` 0. Backup: `D:\zt\backups\zt.sqlite3.pre-original-stenger2022education-20261214`.

## Structure Card, 2026-12-14

The owner's rule after this run: organizing always rewrites the structure Card. `/10` now follows the organized tree. It lists 卷首, the Introduction, chapters 1–6 and the Conclusion in order. Each division has one line and its numbered sections as 关键卡片. The Term list and the Cited list follow.

## Source check against the PDF, 2026-12-14

The owner's rule: a subtree build checks the bilingual Markdown against the PDF and corrects what differs. A subagent compared every English block and every Greek line with a Poppler text layer that keeps the Greek. It counted the notes in both languages and checked numbers, eras and negations in all 1,734 body pairs. The owner then limited the check to clear faults. Report and fixes: `D:\zt\backups\source-normalize-20261214\stenger2022education.source-audit.md` and `.source-fixes.json` (214 entries).

| Kind | Fix entries | What |
|---|---:|---|
| Text printed twice | 51 | 18 places, mostly notes repeated at the foot of a note block (chapter 1 notes 124, 146–148; chapter 3 notes 64–66; chapter 4 notes 71, 74, 76; chapter 5 notes 50, 95, 178, 186; chapter 6 notes 39, 120; chapter 7 note 1 and others) |
| Note lost | 1 | chapter 1 notes 74–75, restored from PDF p. 45 with a new Chinese translation |
| Notes cut or glued | 11 | the end of chapter 2 note 115 filed as a paragraph; body text glued into chapter 3 note 121 and chapter 6 note 80 |
| Note marks | 12 | chapter 2 note 199 and chapter 4 notes 118–119 moved under the paragraphs that carry their marks |
| Headings | 60 | chapters 3 and 6 had their number and title as two headings; 27 sections were set at chapter level |
| OCR | 78 | 8 English or Latin places ("sic omnes", "the son of" for "the origin of", "convenirent", "inveniantur", "spiritalis"), 18 Greek places (some change the sense: ἕως, ἀεὶ, Χριστιανοῖς, ἢ), 35 lines of italics set as TeX math |
| Mistranslation | 1 | the Chinese made Proclus a relative of Tatianus; the print says "son", and the Chinese followed the OCR error |

The note count now equals the highest number in every division (Introduction 53, chapters 1–6 159/199/165/204/196/177, Conclusion 5), and notes whose host shows no mark fell from 10 to 0.

**Corrections made.**
- Archive files: the bilingual Markdown (file 4664) and the OCR Markdown, which got 41 English, Latin and Greek word fixes and the restored notes 74–75. Ten Greek fixes and "sic omnes" found no unique place there, because the OCR Markdown spells those lines differently. Backups are `*.before-audit-fixes` in `D:\zt\backups\source-normalize-20261214\`. Relinked in the Scholar Archive on 2026-12-15 with notes that name the new SHA-256.
- Subtree: `stenger2022education~1` was updated in place by `sync.mjs`. It made 547 edits (most are renumbered titles), 8 new Cards, 65 moves, 18 Side reorders and 37 deletions, and 0 stations are out of place. The subtree now has 1,853 Cards: 619 paragraphs and 1,158 notes. Relinked: 478 Literature Cards with sources, unlinked 0, Side coordinates 1,621. `verify.mjs`: 1,854 stations, 0 faults, `sourceBlocksNotVerbatim` 0.
- Literature Cards:
  - `6|b|4|a|1` (Proclus, 塔提阿努斯之子);
  - `4|f` (*scientia spiritalis*);
  - `7|b|2` (*convenirent*).

**Left as they are.** 47 notes keep a Greek or Latin quotation untranslated, as the English notes do. The bibliography's `VI$^{e}$ siècle` superscripts are in the print.

