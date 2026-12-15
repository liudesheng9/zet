Owner: Xingtong Chen

# `kennedy2025land` — Land and Trade in Early Islam

## Source check against the PDF, 2026-12-15

Checked the MinerU bilingual Markdown and English OCR Markdown against the Scholar Archive PDF (`file_id` 1868) and applied 790 verified fixes (`D:\zt\backups\source-normalize-2026-12-15\kennedy2025land.source-audit.md` and `kennedy2025land.source-fixes.json`): deduplicated repeated blocks (`duplicate`, 235), repaired note marks (`note-mark`, 171), joined split paragraphs (`page-split`, 150), restored italic math formatting (`ocr-italic-math`, 74), aligned Chinese translations (`zh-misaligned`, 68), repaired cut/misplaced notes (`note-cut`, 61), filled missing Chinese blocks (`zh-missing`, 19), fixed OCR typos and a stray map-scale line (`ocr`, 7), and corrected heading markers (`heading-wrong`, 4; `heading-missing`, 1).

- Backups: `D:\zt\backups\source-normalize-2026-12-15\` (unedited bilingual MD and OCR MD `.before-audit-fixes`, plus SQLite batch backup `D:\zt\backups\zt.sqlite3.pre-source-sync-16books-20261215`).
- Bilingual Markdown (`file_id` 1869): 790 fixes applied; new SHA-256 `43aa3d10c786f0c92092600907ea7cf08ea0bf1b5c86253d2438f8ce7a2d3b67`.
- OCR Markdown (`file_id` 1867): synced 43 OCR/italic-math fixes (+ 1 twin-covered, 0 missed), including removing the stray map scale after Fig. 17.8 and fixing `Istoriiia`/`Ľanp‘oladyan`/`Mižnadaryan`/`Mi’jnadaryan`; new SHA-256 `daf3bf92db90b3e08005beb3d568ad353cb6f6016cd372633d41e852cf02e773`.
- `kennedy2025land~1` (`subtree-original-v2`): 3,691 Cards (`division: 2, part: 3, chapter: 21, section: 184, list: 156, p: 1389, table: 14, figure: 84, note: 1838`); all 89 images mapped, 102 page splits joined, `unplaced: 0`, `notesWhoseHostShowsNoMark: 1`, `sourceLinesNotVerbatim: 0`.
- `sync.mjs`: `edited: 2065, created: 49, moved: 346, reordered: 109, deleted: 304, wrongPlaces: 0, faults: []`.
- `link.mjs` + `sides.mjs --prune` + `verify.mjs`: 1,250 Literature Cards with sources (`coverage: 1204, heading: 22, lead: 21, text: 1, within: 1`; 7 `hand-links.json` entries carried over including `drop:3·44` on `12|k|1`; unlinked `1`: `1|b|a` cover photo card), 1,987 side coordinates, 3,692 stations, `sourceBlocksNotVerbatim: 0`, `faults: []`.
- Literature Cards updated (2 Cards): `23` and `23|aqo` (`‘Janp‘oladyan` → `Janp‘oladyan`, `Mi’jnadaryan` → `Miǰnadaryan`).
- Scholar Archive relinked: `file_id` 1869 and `file_id` 1867 both `committed`.
