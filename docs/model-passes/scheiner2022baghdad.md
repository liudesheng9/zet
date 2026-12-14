# Post-Digest Passes Report: `scheiner2022baghdad`

- Owner: Xingtong Chen
- Book: Jens Scheiner and Isabel Toral (eds.), *Baghdād: From Its Beginnings to the 14th Century* (Brill, 2022), digested by `zt-history-digest`

## Source check and normalization, 2026-12-14

The audit compared the bilingual Markdown with the OCR Markdown and with the PDF text. The main fault was in the notes. The bilingual file had renumbered about 690 English note lines and 672 of their Chinese twins away from the printed numbers. An order-preserving alignment with the OCR Markdown restored the printed numbers. A check of 288 renumbered notes against the PDF text found all 288 in agreement and none in conflict; the PDF text could not locate the others. Six Chinese twins had numbers of their own and were set to their English note (lines 3842, 3844, 12079, 12083, 16428 and 20391). 38 note units (an English block and its Chinese block with the same numbers) were printed twice, and their 130 reprinted lines were blanked so that line numbers stay stable.

In all, 1,494 line edits were made. Backup: `D:\zt\backups\source-normalize-20261214\Scheiner_Toral_2022_Baghdad_Brill.zh-bilingual.md.before-audit-fixes`; fixes list: `scheiner2022baghdad.source-fixes.json` in the same folder. New SHA-256: `2863ba41c99e32ce405d3a556f84281104a8a782930cb5237c07c43329a12b94`.

These faults of the source remain, because the bilingual and OCR files both lack the text, which only the PDF prints:
- About 230 notes are missing. The runs are chapter 1 note 12, chapter 2 notes 47–66, chapter 4 notes 81–123, chapter 7 notes 20–32, chapter 12 notes 13–18, chapter 13 notes 16–23, chapter 18 notes 46–61, about 52 notes of chapter 19, chapter 21 notes 66–84, chapter 22 notes 4–18, and about 23 notes of the appendix.
- 14 numbered lines stay paragraphs because no paragraph carries their mark: lines 2522, 11998, 13426, 15643, 15647, 17099–17115, and the appendix reprints at 21358, 21367, 21620 and 21681.
- Six marks are printed twice: chapter 8 notes 47 and 48 (a Chinese twin that holds only "。"), chapter 20 notes 176 and 177, chapter 21 note 118, and appendix note 212.

## Original-text subtree (`zt-original-text-subtree`)

`divisions.json` holds 38 divisions in source order: the front matter, chapter 1, six Parts with chapters 2–22, six "More to know" pieces (`n: 0` chapters, labelled 拓展一 to 拓展六), the epilogue (后记), the appendix (附录) and the index. The book needed three script changes. A numbered note line that opens in Chinese (`97 见 Burton…`) is the Chinese twin. A note may wait two paragraphs for its mark (chapter 13 notes 5–7). Two division options were added: `numberLine` for the number line `MORE-TO-KNOW IV` above that piece's title, and `authorLines: 2` for chapter 15, whose subtitle "An Overview" had been read as the author.

`scheiner2022baghdad~1`: 4,762 Cards (28 chapters, 6 Parts, 4 other divisions, 292 sections, 1,879 paragraphs, 2,267 notes, 104 figures, 1 table, 181 lists):
- All 110 images are mapped, and 166 page splits are joined.
- Unplaced paragraphs: 0. Source lines not verbatim: 0. Notes whose host shows no mark: 0.

Link: 1,999 Literature Cards with sources (coverage 1,888, lead 31, `within` 56, heading 17, text 6). The `within` and heading matches were read against their Cards and kept. Three Cards were set by hand (`links.hand.json`): `10|a` and `24|a`, two chapter introductions that the text rule had matched only to notes, now take their chapter's 导论 heading, and `12|e|a|2`, which had no source, takes paragraph 9·40. Unlinked: 0. Side coordinates: 3,556. `verify.mjs`: 4,763 stations, 0 blocks not verbatim, 0 faults. Backup before the write: `D:\zt\backups\zt.sqlite3.pre-original-scheiner-sijpesteijn-20261214`.
