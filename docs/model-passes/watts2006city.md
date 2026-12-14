# Post-Digest Passes Report: `watts2006city`

- Owner: Xingtong Chen
- Book: Edward J. Watts, *City and School in Late Antique Athens and Alexandria* (University of California Press, 2006), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

The owner asked for this run together with `cribiore2001gymnastics` and `murphy2025pottery` (`/zt-literature-organize`). The request had three parts: arrange the Cards by the book's own structure, build the original-text subtree with the `zt-original-text-subtree` skill, and check the bilingual source against the PDF, correcting faults in the Literature tree and in the Scholar Archive. The pass ran on the live box (`D:\zt`); the tree was not locked. Backup before any move: `D:\zt\backups\zt-before-watts-cribiore-murphy-organize-20261214.sqlite3`.

### Source structure

The book has nine chapters and a conclusion, then the notes, the bibliography and the index. Chapter 1 sets out academic life in the Roman Empire. Chapters 2–5 treat Athens and chapters 6–9 Alexandria. The book prints no Part headings for these two halves. Each chapter has unnumbered sections and no lower level. The chapters are therefore the top line, and the root index names the two halves.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1`–`/9` | chapters 1–9 | 25–73 each |
| `/10` | 结论 | 10 |
| `/11` | structure Card | 1 |
| `/12` | 术语表 | 191 |
| `/13` | 参考文献 | 420 |

Every chapter opens on a summary Card (`小节索引：`, `在全书中的位置：`, source line); its sections are Side branches in source order. 18 summary leads were written (rewrite: the chapter Cards and section heads whose old text already spoke for the division). The digest had filed several chapters' closing sections under the next chapter's group Card; these crossers went to their own chapter (`ops1.txt`). Two misfiled note Cards were moved to the paragraph they annotate (`5|e|a|a` → `5|d|7|a`, `7|d|a|a` → `7|c|4|a`). Five 来源 lines named the wrong section and were corrected (`4|d|a|5`, `4|d|a|5|b`, `7|b|7|a`, `8|b|7|a`, `9|e|2|a`). The conclusion's title was rewritten so it states its claim. `check.mjs`: no fault. `term-relink`: 0 changes.

## Source check and normalization

A page-by-page audit compared the bilingual Markdown (Scholar Archive file 4658) with the PDF (file 4657). It found duplicated notes and second runs of Chinese notes (9 findings), notes filed in the wrong place (2), 14 headings at the wrong level, 2 page splits the plan could not join, 1 English OCR error that changes the meaning, 8 notes without Chinese, and 7 pairing hazards. 106 line edits fixed them. The file was backed up (`D:\zt\backups\source-normalize-20261214\`, with `watts2006city.source-audit.md` and `watts2006city.source-fixes.json`) and relinked with a normalization note; new SHA-256 `da0dce58b17145777f6572a90a1e1a70059ba6f197243e99d4390ea6f0aff5c3`.

## Original-text subtree (`zt-original-text-subtree`)

`watts2006city~1`: 1,973 Cards (9 chapters, 35 sections, 628 paragraphs, 1,251 notes, 46 lists), unplaced 0, notes whose host shows no mark 0, source lines not verbatim 0. Link: 466 Literature Cards with sources (coverage 447, lead 10, heading 9), unlinked 0. The contents list was matched by text to `3|a` and `9|a`; this match was removed by hand (`links.hand.json`). Side coordinates: 1,582. `verify.mjs`: 1,974 stations, 0 faults. Backup: `D:\zt\backups\zt.sqlite3.pre-original-watts2006city-20261214`.
