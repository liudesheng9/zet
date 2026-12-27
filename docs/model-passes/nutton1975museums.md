Owner: Xingtong Chen

# `nutton1975museums` — Museums and Medical Schools in Classical Antiquity

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session for the whole AHC1 batch).

Source divisions (History of Education 4, 1975, 3–15): the publisher's cover page, the author's name, the title, an essay with no section headings, the author's place, then `References` (82 endnotes). The top line is one division.

Final top line (207 Cards; no change in count):

| Top Card | Cards |
|---|---|
| `1` 1. 古典时代的博学院与医学校：医学教学多靠个人师徒，只有亚历山大里亚形成了延续的正典 | 21 |
| `2` 术语表 | 50 |
| `3` 参考文献 | 136 |

Crossers: none; the digest's single group held the whole essay in source order. No move.

Leads: `rewrite` of `1` and of the structure Card `1|d`; the root index rewritten with `edit_card` (body only). Corrections: none needed.

Gates: `check.mjs` top line = the division list, no fault, 207 → 207 Cards; `zt-check --tree nutton1975museums` no fault; no broken Link.

**Cited Links (2026-12-26).** 43 place lines retargeted in 28 Cards (one call under the lock): every `另见` named the old group Card `1`, now each names the chain Card that holds the cited passage (`1|c` to `1|c|14`), by a `map.json` built from the digest's coverage records (the `第 n 行` numbers count the bilingual MD, file 8139). Kept: 0. Without a line number: 1 (a prose sentence in `3|ed`, not a place line). Place lines without a Link: 0. Then `term-link -Step relink` and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree` no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

No fix. The 82 endnotes are complete and each text mark has its note; the page breaks in the text are joined by the plan. Found and left: 68 of the 82 endnotes have no Chinese. Most are bare citations, kept in English like a bibliography; a few carry the author's prose and were not translated (among them notes 10, 17, 21, 25, 26, 28, 30, 38, 46, 51, 53, 62, 76). This is a translation gap for the main session, not a fault of the copy. Details: `D:\zt-digest\nutton1975museums\subtree-original\source-audit.md`.

## Original-text subtree (2026-12-26)

`nutton1975museums~1`, 110 Cards: 2 division Cards (front: the publisher's cover page and the author; §1 the essay), 2 sections (`VIVIAN NUTTON`, `注释与参考文献`), 19 paragraphs, 5 list Cards, 82 notes (82 of 82, each under the paragraph that carries its mark). Seven page splits joined. The four cover-page icons were imported by hand and are left out as ornaments.

The endnotes are read with `notesHeading: "References"`: a `notes` division takes `References` as its own heading and then files every note under that heading, not under the paragraph that carries its mark.

Literature Cards with sources: 21; 24 Side coordinates. Unlinked: none. Hand links (`hand-links.json`): `1|c` narrowed to the title page and the first paragraph (the text match had taken the cover page), `1|c|7` and `1|c|11` narrowed to their own paragraphs, the structure Card `1|d` given none. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree` after the write: no fault.
