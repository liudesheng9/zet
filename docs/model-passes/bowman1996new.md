Owner: Xingtong Chen

# `bowman1996new` — New Writing-Tablets from Vindolanda

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session for the whole AHC1 batch).

Source divisions (Britannia 27, 1996, 299–328): an unnumbered introduction (with notes 1–4), three numbered texts `1` (Inv. 93.1398), `2` (Inv. 93.1474) and `3` (Inv. 93.1544), each with its edition, translation and line notes, an `APPENDIX` (Inv. 91.1022) and Plates VII–X.

Final top line (104 Cards; 101 before, plus the three new division heads):

| Top Card | Cards |
|---|---|
| `1` 引言：1993 年文多兰达发掘出土约 400 片墨书木片，本文初刊其中三份 | 8 |
| `2` 1. 第 1 号文献（馆藏号 93.1398）：账目同列单价与总价，破译第纳尔分数符号 | 8 |
| `3` 2. 第 2 号文献（馆藏号 93.1474）：家禽账目表明巴塔维亚人第九大队至 104 年仍驻文多兰达 | 18 |
| `4` 3. 第 3 号文献（馆藏号 93.1544）：骑兵分队长 Masclus 致凯里亚利斯的书信 | 6 |
| `5` 附录：馆藏号 91.1022 书信的修订释文与译文 | 4 |
| `6` 图版 VII–X：三份新文献的照片 | 5 |
| `7` 术语表 | 54 |

Crossers: all three digest groups crossed sections. Group 1 held the introduction, all of text 1 and the first half of text 2; its chain was split: the introduction stays under `1`, the text 1 notes went under a new head `2`, the text 2 notes went to the head of text 2. Group 2 (the rest of text 2 and the opening of text 3) became the head of text 2 (`3`); its text 3 notes moved to the head of text 3. Group 3 (the rest of text 3, the appendix and the plates) became the head of text 3 (`4`); the appendix and plate notes went under two new heads (`5`, `6`). The new heads were created as Side successors and moved onto the top line in the same batch. Inside each text the digest's Direct chain stays one chain; the edition, translation and line notes were not split into Side branches because the digest's Cards mix column text and translation (a call that could go the other way).

Leads: `rewrite` of `1`–`6` (summary, main line, place, source line) and of the structure Card `1|c` (one line per text, `## 附录`, `## 参考列表`). The root index was rewritten with `edit_card` (body only). Corrections: none needed; the phrase "本组木片" in `3|a` means the group of tablets and stays.

Gates: `check.mjs` top line = the division list, no fault, 101 → 104 Cards (three new heads); `zt-check --tree bowman1996new` no fault (run under the lock after two "changing read view" answers); no broken Link.

**Cited Links (2026-12-26).** The tree has no Cited list and no place line with `另见`; nothing to retarget. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

25 fixes in the bilingual MD (file 8055), 10 of them also in the OCR MD (file 8054):
- note-mark, 18: the introduction's footnotes 1–4 and the price table's notes 1–5 were written as `1.` lines in both languages, so they read as paragraphs and could not be told from the line commentary (`3. infiblatoria: …`). They are now `$^{n}$` notes.
- heading-wrong, 2: `Section 1 (incoming)` / `第1部分（收入）` were plain lines while `Section 2 (outgoing)` is a heading; both are headings now.
- note-cut, 5: notes 3 and 4 of the introduction were printed at the foot of p. 3, after the heading `1`, so they fell into text 1. They now stand in the introduction, note 3 under the paragraph on p. 2 that carries its mark (MD only; the OCR MD keeps page order).

The OCR list's issue for p. 17 (edition lines run together, `Majas`, `yii`) was already corrected in the MD. Left as found: Latin edition texts and English tables without a Chinese block (translations follow in the Translation sections), the copyright line under each plate, uneven heading levels inside the edition. Backups: `D:\zt\backups\source-normalize-20261226\Bowman_Thomas_1996_New_Writing_Tablets_Vindolanda_Britannia.zh-bilingual.md.before-audit-fixes` and `….md.before-audit-fixes`. Not checked: the Latin letter by letter against the plates. Details: `D:\zt-digest\bowman1996new\subtree-original\source-audit.md`.

## Original-text subtree (2026-12-26)

`bowman1996new~1`, 417 Cards: 10 division Cards (front, 引言, §1, §2, §3, 附录, 图版 VII, VIII, IX, X), 27 section Cards (i, ii, 译文, 注释, the columns and back faces of text 2, and so on), 297 paragraphs, 46 list Cards (title page, edition lines, short lines), 15 tables, 9 notes (introduction 1–4 under their paragraphs, price-table notes 1–5 under the table), 13 figures (Fig. 1 and the plate photographs). Nine page splits joined.

The first write took the plates as one `plates` division, which filed all plate photographs after Plate X. The plan was remade with one `plates` division per plate and applied with `sync.mjs` (408 Cards the same, 6 edited, 3 created, 3 deleted, `wrongPlaces` 0). The working folder is `D:\zt-digest\bowman1996new\subtree-original` (the first plan is kept in `subtree-original-v1`).

Literature Cards with sources: 48 (39 from the coverage records, 6 division leads, 1 by text, then hand links); 188 Side coordinates. Hand links (`hand-links.json`): notes 1–4 of the introduction to their note Cards, and each plate Card `6|a`–`6|a|3` to its own plate division. `verify.mjs`: exit 0, no faults; `sourceBlocksNotVerbatim` 6, all blocks of the edition whose erasure brackets `[[ ]]` are stored as `&#91;`/`&#93;`. `zt-check --tree` after the write: no fault.

Script fault for the main session: a single `plates` division whose plates each open on a heading (`## PLATE VIII`) files every image after the last plate; one `plates` division per plate works.
