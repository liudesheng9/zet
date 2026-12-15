Owner: Xingtong Chen

# `bowman2007oxyrhynchus` — Oxyrhynchus : a city and its texts

## Source check against the PDF, 2026-12-15

Checked the bilingual Markdown and OCR/source Markdown against the Scholar Archive PDF (`file_id` 1880) and applied 788 verified fixes (`D:\zt\backups\source-normalize-2026-12-15\bowman2007oxyrhynchus.source-audit.md` and `bowman2007oxyrhynchus.source-fixes.json`): `page-split`: 395, `ocr`: 128, `note-mark`: 88, `duplicate`: 76, `zh-missing`: 64, `note-cut`: 11, `ocr-italic-math`: 8, `heading-wrong`: 6, `heading-missing`: 5, `zh-mistranslation`: 4, `note-lost`: 2, `zh-misaligned`: 1.

- Backups: `D:\zt\backups\source-normalize-2026-12-15\` (unedited bilingual MD and OCR MD `.before-audit-fixes`, plus SQLite batch backup `D:\zt\backups\zt.sqlite3.pre-source-sync-16books-20261215`).
- Bilingual Markdown (`file_id` 1881): 788 fixes applied (0 missed); new SHA-256 `81d16fffde3814f1130085a4d00832847f81831bd2fc8084bebda0e108de5034`.
- OCR/Source Markdown (`file_id` 1879): synced 85 OCR/italic-math fixes (+ 5 twin-covered) and 1 `note-lost` anchors (1 English notes restored), 0 missed; new SHA-256 `d363ec9e9b4d4fa4d4c8e94f04b3739d4019428c3044981f097609950427deee`.
- `bowman2007oxyrhynchus~1` (`subtree-original-v2`): 3057 Cards (division: 5, list: 139, section: 93, p: 1316, part: 4, chapter: 29, note: 1319, figure: 126, table: 26); `unplaced: 0`.
- `sync.mjs`: `edited: 1170, created: 76, moved: 275, reordered: 52, deleted: 122, wrongPlaces: 0, faults: []`.
- `link.mjs` + `sides.mjs --prune` + `verify.mjs`: 1030 Literature Cards with sources (coverage: 989, lead: 31, heading: 8, text: 1, within: 1; unlinked 0; No hand-links.json or links.hand.json), `sides.mjs --prune` (`cardsChanged: 86, added: 71, pruned: 54`), 1999 side coordinates, 3058 stations, `sourceBlocksNotVerbatim: 7`, `faults: []`.
- Literature Cards updated (3 Cards): `13|a|7` (`sittybos` → `sillybos`); `28|c|1` (`BM EA 0808` → `BM EA 10808`); `29|b|6|a` (`I I` → `I 1`).
- Scholar Archive relinked: `file_id` 1881 and `file_id` 1879 both `committed`.
