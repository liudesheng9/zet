# Post-Digest Passes Report: `sijpesteijn2013shaping`

- Owner: Xingtong Chen
- Book: Petra M. Sijpesteijn, *Shaping a Muslim State: The World of a Mid-Eighth-Century Egyptian Official* (Oxford University Press, 2013), digested by `zt-history-digest`

## Source check and normalization, 2026-12-14

The bilingual Markdown (archive file 1295) was made from the Oxford Scholarship Online print of the book. The audit compared it with the OCR Markdown and the PDF (file 1294, 595 pages). Each chapter of this print opens with a running header: the book title and its Chinese, the author, the print date, the ISBN, the online date and the DOI. Each chapter ends on its notes under `Notes:`. The notes are numbered in brackets, `(12)` or `$^{(12)}$`, and their Chinese as `（12）`. Some chapters print their notes as an English block followed by a Chinese block, and others as pairs.

The main fault was that about 350 notes were printed twice. A reprinted note was blanked only where its whole unit (the English line and its Chinese twin) is repeated. Where the first print had no Chinese and a later print had it, both prints were kept, so that no translation was lost. Six note numbers that the OCR had read as superscripts (`(³)`, `(¹)`) were set as digits, and one missing space was added (`(285)Worp`). 630 line edits were made. Backup: `D:\zt\backups\source-normalize-20261214\Sijpesteijn_2013_Shaping_a_Muslim_State_OUP.zh-bilingual.md.before-audit-fixes`; fixes list: `sijpesteijn2013shaping.source-fixes.json`.

A second round fixed two section headings that the source printed as plain text. Heading 4.6 "Public Writing: Government Communication and State Consolidation" had been read into section 4.5. Heading 2.5 "Arab Settlement in the Egyptian Countryside" had been glued to its epigraph. Its English epigraph also stood between the heading and the heading's Chinese twin, so those two lines were swapped. The 2.5 fix adds two blank lines, and `divisions.json` was moved to match. Backup: `….before-heading-fixes`; fixes list: `sijpesteijn2013shaping.source-fixes-2.json`. New SHA-256: `80c2c8c6cbe00c7742ce3bd5a5d3d6a5afa9544d86e0ddd183df4f324a50a953`.

These faults of the source remain:
- 30 notes print in the PDF but are absent from both the OCR and the bilingual file: chapter 3 notes 203–217 and chapter 4 notes 102–116.
- 386 of the 1,520 note Cards have no Chinese, because the source has no translation for them.
- 94 note numbers are printed twice and stand as two Cards. Each has a reprint that holds the only Chinese, or a print that stands inside a block of other notes.
- The book has no text 18. The source and the PDF both go from text 17 to text 19.
- Three notes hang on a Card whose text shows no mark for them.

## Original-text subtree (`zt-original-text-subtree`)

`divisions.json` holds the front matter, the introduction, chapters 1–4, the conclusion, Part II (the edition), its note on orthography and grammar, texts 1–17 and 19–39 (`n: 0` chapters titled `第 N 号文书`), the bibliography and five indexes. The book needed these script changes:
- `chapterHeader`: the running header above every chapter becomes the chain's first Card (`·0 页眉`). Runs of hyphens compare as one, because text 24 prints `Mid--Eighth`.
- Note numbers in brackets in a notes zone, with or without a space after the bracket. A bracketed number may skip ahead of the last note.
- A Chinese note block that the parser could not pair with its English block is cut by number and joined to the English notes of its section.
- A heading printed twice in a row with the same text (`3.2.2 Nājid b. Muslim`, where the translation keeps the name) is one heading.

The subtree was first written as `sijpesteijn2013shaping~1`. The link review then found the 4.6 and 2.5 headings and three doubled section headings. That tree was deleted before any Side successor was added, and the corrected plan was written as `sijpesteijn2013shaping~2` (`write.mjs --opv 2`). The Literature root's pointer line names `~2`.

`sijpesteijn2013shaping~2`: 4,905 Cards (43 chapters, 1 Part, 9 other divisions, 336 sections, 2,579 paragraphs, 1,520 notes, 55 figures, 2 tables, 360 lists, 48 of which are chapter headers):
- All 57 images are used, and 58 page splits are joined.
- Unplaced paragraphs: 0.
- 8 source lines are not verbatim, all because the edition's `[[ ]]` erasure marks are stored as `&#91;`/`&#93;`.

Link: 1,095 Literature Cards with sources (coverage 1,013, lead 46, `within` 19, text 11, heading 4); unlinked: 0. The texts of Part II share their formulae (the basmala, "From Nājid b. Muslim to 'Abd Allāh b. As'ad", the greeting lines). The coverage match therefore gave 90 Cards filed under one text sources from other texts. Those sources were kept to the Card's own text, which dropped 97 matches. Seven Cards were left with no source of their own, and they were matched by hand to the commentary or description of their own text. Further corrections were made by hand:
- The seven group Cards of Part II (`7|h`, `7|l`, `7|s`, `7|y`, `7|ac`, `7|ah`, `7|ao`) take the head Cards of the texts they summarize, in place of scattered address lines.
- `4|d|e` and `5|d` take the section heads they summarize (3.2.4–3.3.1 and 4.3–4.7).
- `1|d|1` and `1|d|2` take the cover images printed after texts 7–9 and 35, 38 and 39.
- `4|e|b|a` takes chapter 3 note 309.

All are recorded in `links.hand.json` (102 entries).

Side coordinates: 1,751. `verify.mjs`: 4,906 stations, 0 faults. The GUI shows the subtree and its Side successors. Backup before the writes: `D:\zt\backups\zt.sqlite3.pre-original-scheiner-sijpesteijn-20261214`.

A rule for `link.mjs` remains open: a Card under a division's main Card could take sources from that division only. This book needed the rule for its edition of 38 texts. The rule is not in the script, because the books already built have not been checked against it.
