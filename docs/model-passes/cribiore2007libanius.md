# Post-Digest Passes Report: `cribiore2007libanius`

- Owner: Xingtong Chen
- Book: Raffaella Cribiore, *The School of Libanius in Late Antique Antioch* (Princeton University Press, 2007), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

Run on the owner's request together with `becker2006fear`, `meredith2026craftworkers` and `stenger2022education` (see `becker2006fear.md` for the request). Live box, tree not locked. Backup before any move: `D:\zt\backups\zt-before-becker-cribiore2007-meredith-stenger-organize-20261214.sqlite3`.

### Source structure

Front matter (title page, contents, preface, a note on references); an Introduction; seven chapters with one or two levels of unnumbered sections; a Conclusion ("Words and Silence"); three appendices; a select bibliography; two indexes. Appendix One, "Dossiers of Students", translates about two hundred letters (numbered 1–206, with Foerster numbers), grouped in 93 dossiers in alphabetical order of the student. Appendix Two estimates each student's length of attendance. Appendix Three is a concordance of the letters. The appendices belong to the whole book, so each is a top Card, and each dossier of Appendix One is a Side branch of `/11`.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 卷首 | 3 |
| `/2` | 导论 (new summary Card) | 15 |
| `/3`–`/9` | chapters 1–7 | 35–66 each |
| `/10` | 结论 | 5 |
| `/11` | 附录一 学生书信卷宗 (94 Side branches: an opening and 93 dossiers) | 249 |
| `/12` | 附录二 学生就学年限 | 49 |
| `/13` | 附录三 书信对照表 | 2 |
| `/14` | structure Card | 1 |
| `/15` | 术语表 | 255 |
| `/16` | 参考文献 | 422 |

The digest had filed the book in about 50 group Cards, which cut chapters and dossiers at fixed sizes. Every Card was placed by its source lines. The 93 dossier sections were generated from the source's dossier headings (lines 5158–8225). The old group Cards of Appendix One went into the dossier that holds most of their content.

**Crossers and how they were settled.** After the leads, five Cards still stood in a neighbouring division, and the subagents' review found them. They were moved in one batch (`fix/crib.txt`, 0 broken Links):
- The Titianus Card of Appendix Two (`11|cp|3`) moved to its place after Themistius III, as `12|a|47`.
- Letter 5 (Agathius II) moved from the Agroecius dossier to its own dossier, as `11|c|1`.
- Letter 134 moved from the Macarius II branch to the Libanius IV dossier, as `11|bi|1`.
- Letter 163 moved from the Philopatris branch to the sons of Philagrius, as `11|bz|2`, before letter 164.
- Chapter 2's "Some Conclusions" (old `4|f|1`–`4|f|3`) became its own section, `4|g`.

The summaries of `/4`, `/11` and `11|d` were corrected for these moves.

**Summary leads.** 52 entries (50 rewrites, 2 demotes): `/1`–`/13`, the chapter section heads `3|c`, `4|c` (demote), `4|d` (demote), `4|e`, `7|e`, `7|f` and `8|e`, and 33 Appendix One heads (the appendix, 22 dossier heads that were old group Cards, and 10 Cards that open a run of letters inside a dossier). Every dossier summary lists its letters in a `书信索引：` with one Link per letter. The root index lists the new top line. The structure Card keeps its digest-group list, as in `stein2005real`. `check.mjs`: no fault. `term-relink`: 1 Link repaired, then 0 on a second run.

**Calls that could go the other way.** A letter whose dossier has a single letter stands as the dossier's head with no summary above it; only dossiers that had a group Card as head got a summary. The structure Card's lines still name the digest's groups ("本组"), although every Link in them reaches a Card inside the part the line describes.

## Original-text subtree (`zt-original-text-subtree`), 2026-12-14

`cribiore2007libanius~1`: 2,676 Cards. Appendix One is a Part (`附录一 学生书信卷宗`) with one `n: 0` chapter per dossier (`附录一·卷宗 1`–`93`), and each letter of a dossier is a section of it, as the edition texts of `sijpesteijn2013shaping~2`. Kinds: 8 divisions, 1 Part, 100 chapters (7 chapters and 93 dossiers), 314 sections, 915 paragraphs, 1,265 notes, 71 lists, 2 tables (1 of 1 images used). There are 26 page splits joined, unplaced 0, and source lines not verbatim 0.

**Notes as first built** (corrected afterwards, see *Source check* below). Every chapter's notes equal its highest note number, with these faults of the source:
- Chapter 4 note 1: its mark stands in the Chinese text, but the note itself is missing from the source.
- Introduction notes 23–25 are printed twice (two translations). The copy keeps both prints.
- 36 notes of Appendix One stand beside a letter whose English text lost their marks (the Chinese keeps some). Each note is filed under the letter it follows, which is its place by position.

**Tool fixes met on the way** (tests added). A paragraph glued after a run of notes (line 2243, mark 34) had been read as part of note 31. `parse.mjs` now cuts such a line off as a paragraph and pairs it with its glued translation, so note 34 finds its host. 16 notes in Latin letters with a Chinese full stop now pair with their English note.

**Link.** 676 Literature Cards with sources (coverage 553, lead 106, heading 14, text 2, and 1 set by hand). Ten Appendix One Cards that summarize a run of letters inside a dossier had matched a dossier heading, another letter or unrelated notes. Each now takes the headings of the letters it covers (`hand-links.json`, 10 entries). Side coordinates: 2,261. `verify.mjs`: 2,677 stations, 0 faults, `sourceBlocksNotVerbatim` 0. Backup: `D:\zt\backups\zt.sqlite3.pre-original-cribiore2007libanius-20261214`.

## Structure Card, 2026-12-14

The owner's rule after this run: organizing always rewrites the structure Card. `/14` now follows the organized tree. It lists 卷首, the Introduction, chapters 1–7 and the Conclusion in order, each with one line and its section heads as 关键卡片. It describes the three appendices under `## 附录`: Appendix One's 93 dossiers in the alphabetical order of the students, with the opening and eight representative dossiers as key Cards. The Term list and the Cited list follow.

## Source check against the PDF, 2026-12-14

The owner's rule: a subtree build checks the bilingual Markdown against the PDF and corrects what differs. A subagent compared the English with the PDF text layer and counted the notes in both languages. It checked headings and page splits on the PDF and read 71 translated paragraphs. The owner then limited the check to clear faults. Report and fixes: `D:\zt\backups\source-normalize-20261214\cribiore2007libanius.source-audit.md` and `.source-fixes.json` (1,024 entries, one per line).

| Kind | Fix entries | What |
|---|---:|---|
| Text printed twice | 12 | Introduction lines 453–467 (two paragraphs and notes 23–25), the tail of a chapter 2 paragraph |
| Note lost | 2 | chapter 4 note 1, restored from PDF p. 125 with a new Chinese translation |
| Note marks | 2 | chapter 4 marks 5–8 written as Unicode superscripts |
| Notes in the wrong place | 98 | the 36 Appendix One notes: their marks stand in the English letters, but the note lines stood after the next letter's heading. They now follow the letter that carries the mark |
| Page splits | 130 | a chapter 3 paragraph glued into a note block, 11 paragraphs cut at a page, 27 letters cut at their section numbers |
| Headings | 728 | "CHAPTER TWO"–"CHAPTER FIVE" missing, "CHAPTER ONE" set as a paragraph, chapters 6–7 number and title merged; levels made to follow the print |
| English OCR | 50 | Olympus → Olympius, "declined" → "declaimed" (letter 111), CTb → CTh, a contents title, 45 lines of italics set as TeX math |
| Mistranslations | 2 | letter 111 translated the OCR error (推辞不就); "in Athens" attached to Libanius instead of to the oath |

The OCR is good apart from the italics and four words. The alignment had no fault. The note counts now equal the highest number in every division (Introduction 47, chapters 1–7 159/230/125/95/201/120/168, Conclusion 13, Appendix One 105).

**Corrections made.**
- Archive files: the bilingual Markdown (file 4671) and the OCR Markdown, which got the four English words and chapter 4 note 1. Backups are `*.before-audit-fixes` in `D:\zt\backups\source-normalize-20261214\`. Relinked in the Scholar Archive on 2026-12-15 with notes that name the new SHA-256.
- Subtree: `cribiore2007libanius~1` was updated in place by `sync.mjs`. It made 735 edits (most are renumbered titles), 6 new Cards, 91 moves, 2 Side reorders and 44 deletions, and 0 stations are out of place. The subtree now has 2,638 Cards: 880 paragraphs and 1,263 notes. Relinked: 676 Literature Cards with sources (`11|e|3` and the nine other run summaries keep their hand links), Side coordinates 2,235. `verify.mjs`: 2,639 stations, 0 faults, `sourceBlocksNotVerbatim` 0.
- Literature Cards that repeated a corrected error:
  - `11|az|5` (letter 111: 发表模拟演说);
  - `8|e|2` (the oath in Athens);
  - `16` and `16|ey` (CTh).

