# Post-Digest Passes Report: `murphy2025pottery`

- Owner: Xingtong Chen
- Book: Elizabeth A. Murphy, *The Pottery Industries of the Roman East: Craft Communities and Working Practices* (Cambridge University Press, 2025), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

Run on the owner's request together with `watts2006city` and `cribiore2001gymnastics` (see `watts2006city.md` for the request). Live box, tree not locked. Backup before any move: `D:\zt\backups\zt-before-watts-cribiore-murphy-organize-20261214.sqlite3`.

### Source structure

Nine chapters and a glossary, then the bibliography and the index. The PDF prints four heading levels: the chapter, sections in small capitals, subsections in italics, and sub-subsections in bold. Chapters 1, 4 and 8 have sections only. Chapter 9 ends on "Final Note". In chapter 8, "Pull Factors" and "Push Factors" are printed at the same level as "Location of Production" and stay so. The chapters are the top line.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1`–`/9` | chapters 1–9 | 13–57 each |
| `/10` | 制陶专业术语汇编 (glossary) | 2 |
| `/11` | structure Card | 1 |
| `/12` | 术语表 | 295 |
| `/13` | 参考文献 | 656 |

Each chapter's opening is its first Side branch, sections are Side branches of the chapter, and subsections and sub-subsections are Side branches of their section or subsection head. Two batches (`opsA.txt` chapters 6–9 and the tail, `opsB.txt` chapters 1–5; 1,124 and 1,315 Cards renamed) moved the Cards. Four digest group Cards that had stood on the top line became section heads: 2.2 "Complicating the Model", 6.2.2 "Wheel Makers and Wheel Users", 7.4 "Mediation Measures" and 8.9 "Late Antique Cities".

There are 21 summary leads. 11 are rewrites: the chapter Cards `/1`–`/9`, plus `2|c` and `7|e`, which now speak for their own section only. 10 are demotes: `2|b`, `3|c`, `3|d`, `5|d`, `6|b`, `6|b|c`, `6|c`, `7|b`, `7|c` and `7|e|d`. In each demote the old head opens the division's first part, and the notes `5|d|a` and `6|b|a` stay with it. The root index and `/11` were rewritten.

These corrections came from reading the Cards against the PDF:
- The first paragraph of "Life in Nucleated Workshops" was moved from the end of the 7.1 opening to the head of its subsection (now `7|b|b`).
- 28 来源 labels carried section numbers the digest had invented. They were set to the printed hierarchy (5.2.1, 5.2.2, 7.1.1, 7.2, 7.2.1, 7.3).
- `3|d|a` said the industry definitions were in chapter 5. They are in the introduction.
- `5|e` (the chapter 5 conclusion) said it continued the previous chapter. It now closes its own chapter.
- Nine Cards and Cited entries now spell Kefar Ḥananya, Naḥf, Shiḥin, Hacıahmet and Domżalski as printed. The Term names are left as they are.

`check.mjs`: no fault. `term-relink`: 0 changes.

## Source check and normalization

The audit compared the bilingual Markdown (file 4640) with the PDF (file 4639). It found no lost text and no note faults. It found these faults:
- 46 headings at the wrong level.
- Duplicated notes: the Chinese of note 11 in chapter 1, and notes 19 and 20 of chapter 1 printed a second time.
- 2 paragraphs cut at page breaks.
- One OCR word in the List of Figures (`CHAPTER I` for `CHAPTER 1`).
- Five names whose diacritics the OCR lost.
- The Chinese translation of the Figure 6 caption was missing.

127 line edits fixed them. Backup and audit: `D:\zt\backups\source-normalize-20261214\`. The file was relinked with a normalization note; new SHA-256 `1b276888775deadc6cecef561d5f5b9a8102456c794c7ac29250e29407a34395`.

## Original-text subtree (`zt-original-text-subtree`)

The book needed four script changes, all released in the skill:
- Table captions in capitals (`TABLE 1`).
- A `*` note that belongs to Table 3, not to the chapter.
- Bare-number figure captions (`numberedCaptions`).
- A unit superscript (`6.74 m²`) that had been read as note mark 2.

`murphy2025pottery~1`: 756 Cards (9 chapters, 94 sections, 441 paragraphs, 131 notes, 27 figures, 5 tables, 45 lists, 4 other divisions):
- All 33 images are used.
- 10 page splits are joined.
- Unplaced paragraphs: 0. Source lines not verbatim: 0.
- Every figure stands on a paragraph that cites it.
- Every chapter's note count equals its highest mark. Chapter 3 has one more note Card, the `*` note under Table 3. That note is the one note whose host does not show the mark as a note mark, which is correct.

Link: 378 Literature Cards with sources (coverage 354, lead 10, heading 14), unlinked 0. Side coordinates: 646. `verify.mjs`: 757 stations, 0 faults. Backup: `D:\zt\backups\zt.sqlite3.pre-original-murphy2025pottery-20261214`.
