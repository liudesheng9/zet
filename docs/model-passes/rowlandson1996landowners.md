Owner: Xingtong Chen

# `rowlandson1996landowners` — Landowners and Tenants in Roman Egypt

## Source check against the PDF, 2026-12-15

Checked the MinerU bilingual Markdown and English OCR Markdown against the Scholar Archive PDF (`file_id` 1874) and applied 339 verified fixes (`D:\zt\backups\source-normalize-2026-12-15\rowlandson1996landowners.source-audit.md` and `rowlandson1996landowners.source-fixes.json`): restored missing footnotes (`note-lost`, 83 anchors / 137 English footnote blocks), fixed OCR typos (`ocr`, 79), restored italic math formatting (`ocr-italic-math`, 22), joined split paragraphs (`page-split`, 53), dropped duplicate lines (`duplicate`, 23), repaired note marks (`note-mark`, 18) and cut/misplaced notes (`note-cut`, 15), added missing headings (`heading-missing`, 8), and repaired/aligned Chinese translations (`zh-missing`, 24; `zh-mistranslation`, 8; `zh-misaligned`, 6).

- Backups: `D:\zt\backups\source-normalize-2026-12-15\` (unedited bilingual MD and OCR MD `.before-audit-fixes`, plus SQLite batch backup `D:\zt\backups\zt.sqlite3.pre-source-sync-16books-20261215`).
- Bilingual Markdown (`file_id` 1875): 339 fixes applied; new SHA-256 `c4a77408b5c78867a9b7d384be47908fdc5c84d67c3f9ceba7799cc758d3db2c`.
- OCR Markdown (`file_id` 1873): synced 78 OCR/italic-math fixes (+ 3 twin-covered, 0 missed) and 83 `note-lost` anchors restoring 137 English footnote blocks; new SHA-256 `dbea6a322000ea04ecdc4e82013f6507a3d679f53fb2ae2fe4b3586118457152`.
- `rowlandson1996landowners~1` (`subtree-original-v2`): 1,736 Cards (`division: 6, chapter: 7, section: 84, list: 22, p: 727, table: 70, figure: 9, note: 811`); all 17 images mapped, 114 page splits joined, `unplaced: 0`, `notesWhoseHostShowsNoMark: 11`, `sourceLinesNotVerbatim: 0`.
- `sync.mjs`: `edited: 1107, created: 188, moved: 333, reordered: 29, deleted: 94, wrongPlaces: 0, faults: []`.
- `link.mjs` + `sides.mjs --prune` + `verify.mjs`: 751 Literature Cards with sources (`coverage: 707, heading: 26, lead: 12, text: 5, within: 1`; unlinked `1`: `9|h` summary card), 1,231 side coordinates, 1,737 stations, `sourceBlocksNotVerbatim: 0`, `faults: []`.
- Literature Cards updated (9 Cards): `3|b`, `3|b|1` (`Palmis` → `Paimis`), `5|c|1` (`*diamisthesis*` → `*diamisthosis*`), `5|c|9` (`*echomenon*` → `*echomenion*`), `6|b|17` (`Thmoiseopho` → `Thmoisepho`, `Ptoochis` → `Pthochis`), `6|b|18` (`Psothis` → `Psobthis`), `6|c|9`, `9|h|15` (`Fikman` → `Fikhman`), `8|a|1` (`及其前后` → restored pre-Macedonian continuation summary).
- Scholar Archive relinked: `file_id` 1875 and `file_id` 1873 both `committed`.
