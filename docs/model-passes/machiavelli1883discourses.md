# Post-Digest Passes Report: `machiavelli1883discourses`

- Owner: Xingtong Chen
- Book: Niccolò Machiavelli, *Discourses on the First Decade of Titus Livius*, translated by Ninian Hill Thomson (Kegan Paul, Trench & Co., London 1883; OneMoreLibrary digital edition), digested by `zt-history-digest`

## Source check against the PDF, 2026-12-15

The audit compared the bilingual Markdown (Scholar Archive file 2397, 4,764 lines) with the OCR Markdown (file 2395, 2,408 lines) and the PDF (file 2396, 361 pages): sequential word diffs of the TOC and all three Books against `pdftotext -layout`, rendered PNGs of PDF pp. 1–4, duplicate shingle scans, all headings, all 17 inline `[Footnote N: ...]` blocks and `[N]` marks, all page splits, math `$` scans, and a 10% paragraph reading sample plus all chapter headings and footnotes. Report and fixes: `D:\zt\backups\source-normalize-2026-12-15\machiavelli1883discourses.source-audit.md` and `.source-fixes.json` (83 entries across 22 findings).

| Kind | Findings | Fix entries |
|---|---:|---:|
| Text printed twice (Book II TOC chapters XI–XXIII repeated; 2 duplicate footnote citations) | 3 | 28 |
| Cut footnotes (Ch. I.11 and Ch. II.19 Footnote 1 split across blank lines) | 2 | 12 |
| Headings repaired (`BOOK I.` missing `# `; Ch. I.9 and Ch. I.30 split headings) | 3 | 10 |
| Page splits the plan cannot join (capital/digit continuations) | 6 | 24 |
| English OCR (cover title `MACHEAVELLIS` → `MACHIAVELLIS`) | 1 | 1 |
| Chinese line repeating English without Chinese (dedication signature) | 1 | 1 |
| Mistranslations (Book II Ch. VII–X Chinese headings left as `CHAPTER VII–X`; Ch. III.1 "every five years" → `时时更新` and flipped passive) | 6 | 7 |

No note was lost, and alignment between English and Chinese blocks had no other faults.

**Corrections made.**
- Archive files: the bilingual Markdown (file 2397, new SHA-256 `adadb1aee7c94c42231eacd23f3495ea716686787e82c5c5c23f39acb483fd27`) and the OCR Markdown (file 2395, the cover OCR fix `MACHEAVELLIS` → `MACHIAVELLIS`, new SHA-256 `ca6bd0f5007396c2a0f6bc5d754b6496205204d7b8aa16588214a61e1ad6c471`). Backups are `*.before-audit-fixes` in `D:\zt\backups\source-normalize-2026-12-15\`. Both files were relinked in the Scholar Archive on 2026-12-15 with notes naming the new SHA-256.
- Subtree: `machiavelli1883discourses~1` was brought in line in place by `sync.mjs` (`subtree-original-v2`). It made 88 edits, 1 new Card, 69 moves, 1 Side reorder and 22 deletions, with `wrongPlaces: 0` and 0 faults. The subtree now has 1,022 planned Cards (`1` division, `3` parts, `144` chapters, `3` sections, `843` paragraphs, `28` lists; 61 page splits joined; `unplaced: 0`, `notesWhoseHostShowsNoMark: 0`, `sourceLinesNotVerbatim: 0`). Relinked: 1,012 Literature Cards with sources (`coverage` 907, `branch` 92, `within` 5, `lead` 4, `heading` 3, `text` 1; `unlinked` 2: `1|b|2` and `2|bh|a|2`), Side coordinates 1,136 (`sides.mjs --prune`: 2 added, 2 pruned). `verify.mjs`: 1,023 stations (`730` direct, `292` side, `1` root), 0 faults, `sourceBlocksNotVerbatim: 0`. Batch SQLite backup before the sync: `D:\zt\backups\zt.sqlite3.pre-source-sync-16books-20261215`.
- Literature Cards that repeated a corrected error (10 Cards updated): `4|a|a|5` (`若不时时更新` → `若不每五年更新一次`), and nine Term Cards that copied `§CHAPTER VII`/`IX`/`X` from the untranslated Book II chapter headings: `5|er`, `5|es`, `5|et` (`§第七章`), `5|eu` (`§第八章`), `5|ev`, `5|ew`, `5|ex` (`§第九章`), and `5|ey`, `5|ez` (`§第十章`).

**Left as they are.** Misprints of the 1883 print itself are kept (listed in `source-audit.md`, e.g., `lend rather to their ruin`, `chastising then Subjects`, `his distresses`). Minor Chinese seam phrasing on auto-joined lowercase page splits that do not invert meaning was left untouched.
