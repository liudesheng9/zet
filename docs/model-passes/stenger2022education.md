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

**Notes.** The counts per chapter show these faults of the source, which the copy keeps as they stand:
- Notes lost: chapter 1 notes 74 and 75 (the marks stand in the text).
- Notes printed twice: chapter 1 (124, 147, 148), chapter 3 (64–66), chapter 4 (71, 74, 76), chapter 5 (50, 95, 178, 186), chapter 6 (39, 120) and chapter 7 (1).
- Ten notes stand under a paragraph that shows no mark for them. These are reprints filed by position, or notes whose marks the text lost.

Five notes in Latin letters with a Chinese full stop now pair with their English note (the `parse.mjs` fix recorded in `meredith2026craftworkers.md`).

**Link.** 478 Literature Cards with sources (coverage 454, lead 9, heading 14, text 1), unlinked 0. The one text match was wrong: the §3.2 summary `5|b` had matched note 40 and now takes its section heading (`hand-links.json`). Side coordinates: 1,639. `verify.mjs`: 1,883 stations, 0 faults, `sourceBlocksNotVerbatim` 0. Backup: `D:\zt\backups\zt.sqlite3.pre-original-stenger2022education-20261214`.
