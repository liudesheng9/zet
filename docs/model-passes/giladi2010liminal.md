Owner: Xingtong Chen

# `giladi2010liminal` — Liminal Craft, Exceptional Law: Preliminary Notes on Midwives in Medieval Islamic Writings

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session).
- Source divisions (IJMES 42, 2010, pp. 185–202): the article has no section headings. The text runs as one piece (pp. 185–195), followed by an author's note and 117 endnotes. Numbered §1 (正文).
- Final top line (Cards in each branch): `1` §1 正文 (24, with the structure Card `1|c`), `2` 术语表 (48). No Card added or removed.
- Crossers: none. The one digest group already held the whole text in one chain (`1|b`–`1|b|17`) under `1`.
- Leads: no division, so no demote. `1` got the title form `1. 正文：…` and kept its body; its group wording ("本组涵盖全文", the bare `§1 -` line) was rewritten. Root index and structure Card `1|c` rewritten: the structure Card names four stages of the one argument, each with its key Cards.
- Corrections: none needed.
- Gates: `check.mjs` no fault; `zt-check --tree giladi2010liminal` no fault.

**Cited Links (2026-12-26).** The tree has no Cited list (the digest's Cited pass found no reference list: the paper cites only in endnotes) and no `另见` place line in its Term Cards: nothing to retarget. Relink: 0 Cards changed; `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check` no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

Script checks, then the PDF text at each suspect (`D:\zt-digest\giladi2010liminal\subtree-original\source-audit.md`, `source-fixes.json`). 25 line entries:
- The author line printed twice (one removed); the unmarked author footnote moved from the text to the title page.
- OCR letters (19 note lines): ʿayn and hamza read as superscript letters (`al- $^{c}$ Abdari`, `Ta$^{r}$rikh`), and circumflex vowels in note 108; written as ʿ, ʾ and macrons, as in the Chinese lines.
- Note 106 cut at a page break; its end stood as a paragraph; joined.
- Backups: `D:\zt\backups\source-normalize-20261226\Giladi_2010_Liminal_Craft_Exceptional_Law_IJMES.zh-bilingual.md.before-audit-fixes` and `…IJMES.md.before-audit-fixes`. Files changed: bilingual Markdown (file 8099) and OCR Markdown (file 8098). Listed in `source-fixed.txt`. No Literature Card repeats a corrected word.
- Not checked: the translation beyond the named blocks.

## Original-text subtree (2026-12-26)

- `giladi2010liminal~1`, 158 Cards: 2 division Cards (front, §1 正文), 1 title-page list Card, 37 paragraph Cards, 1 section Card (注释), 117 note Cards (notes 1–117, all on the paragraph that carries the mark). 3 page splits joined by the plan.
- Divisions: front, then §1 to the end, with `notesHeading: "NOTES"`. A `notes` division does not work here: `plan.mjs` reads a notes division's sections from headings after its own, and this paper has one `NOTES` heading.
- Gates before the write: `unplaced` 0, `sourceLinesNotVerbatim` 0, `notesWhoseHostShowsNoMark` 0.
- The OCR-letter and note-106 fixes came after the write: the 19 changed Cards were edited and the Card of the stray note-106 tail was deleted from the subtree (it had no Side successors and no reader).
- Literature Cards with sources: 23 (`link.mjs`: 22 by coverage, 1 lead). Hand link (`hand-links.json`): the author's note to `1`. 0 unlinked except the structure Card. Side coordinates in the Literature tree: 39.
- `verify.mjs`: exit 0, 159 stations, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree giladi2010liminal` no fault after the write.
