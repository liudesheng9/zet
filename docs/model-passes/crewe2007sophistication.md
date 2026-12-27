Owner: Xingtong Chen

# `crewe2007sophistication` — Sophistication in Simplicity: The First Production of Wheelmade Pottery on Late Bronze Age Cyprus

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\crewe2007sophistication.txt`.

**Source divisions.** The Markdown prints every heading as `##`; the PDF fonts give the levels (bold = section, italic = subsection). Sections: Introduction (after the Abstract); Pottery Manufacturing Techniques and Recent Research; The Beginning of the Late Bronze Age on Cyprus (subsection The Situation at Enkomi); Late Cypriot Pottery Production (subsection The LC I–IIB Enkomi Pottery Assemblage); Wheelmade Pottery Island-wide; Pottery Styles, Manufacturing Techniques and LC I Society (subsection How Did the Transfer of Techniques Occur?); The Role of Urban-style Pottery in Constructing Group Identity at Enkomi (subsection Wheelmade Pottery and Feasting); Conclusions. Then Acknowledgments, About the Author, Notes (3), References.

**Final top line:**

| Top | Cards | Division |
|---|---|---|
| 1 | 7 | 1. 引言 (abstract and intro chain, structure Card `1|d`) |
| 2 | 4 | 2. 陶器制造技术与近期研究 |
| 3 | 12 | 3. 塞浦路斯青铜时代晚期的开端 (3.1 `3|b`) |
| 4 | 13 | 4. 塞浦路斯晚期的陶器生产 (preamble `4|a`, 4.1 `4|b`) |
| 5 | 4 | 5. 全岛范围的轮制陶器 |
| 6 | 6 | 6. 陶器风格、制造技术与LC I社会 (6.1 `6|a`) |
| 7 | 7 | 7. 都市风格陶器与群体身份 (7.1 `7|b`) |
| 8 | 5 | 8. 结论 |
| 9 | 1 | 作者简介 (whole-paper appendix) |
| 10 | 100 | 术语表 |
| 11 | 116 | 参考文献 |

**Crossers.** Digest group 1 held §1–§4 up to the subsection (16 notes in one chain); group 2 held §4.1–§7 (21 notes); group 3 held the conclusion and the author note. Group 1 was cut at each section boundary; the old group-2 summary became the §4 lead, with the §4 preamble moved in as its first Side branch (`reorder`); group 2's chain was cut into §4.1, §5, §6.1, §7 and §7.1; the old group-3 summary became the §8 lead and the author Card moved to the top line. Fig. 1 and Table 1 moved from the §2 note to the first §3 note `3|a`, which cites them (they are printed in §2 but cited in §3).

**Leads.** New summaries (created): `2`, `3`, `5`, `6`, `7`. Rewrite: `1`, `4` (old group 2), `8` (old group 3). Root index and structure Card `1|d` rewritten. Corrections: none needed.

**Gates.** `check.mjs`: 271 Cards before, 276 now (+5 new summaries), no fault. `zt-check --tree`: no fault.

**Cited Links (2026-12-26).** Line numbers count the bilingual Markdown before the source fixes (file 8067, identical to the Cited plan's source). `retarget-C.mjs`: 196 place lines retargeted in 67 Cards, the intro and conclusion lines already right, 0 without a line number. `addlink.mjs`: 10 lines in 5 Cards (citations inside notes 1 and 2) got a Link to the note's host (`2`, `3|b`). Term relink: `cards_changed` 0; `-PlanOnly`: complete true, `cards_changed` 0, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E, but the bilingual file had many cut paragraphs. 20 fixes: 7 English paragraphs cut at a column or page break whose Chinese was already whole; 9 page splits in both languages (two in notes, two around Table 2, one around Fig. 2, one around Fig. 12, one each in §4.1, §6 and §8); 2 references cut at a page break; 2 places where a Chinese block stood on the line right after another (no blank line), so the parser read two paragraphs as one and the next English paragraph lost its Chinese. Files changed: bilingual MD file 8067, OCR MD file 8066 (the English joins). Backups: `D:\zt\backups\source-normalize-20261226\Crewe_2007_Sophistication_Simplicity_First_Production_JMA.{zh-bilingual.md,md}.before-audit-fixes`. Details: `D:\zt-digest\crewe2007sophistication\subtree-original\source-audit.md`, `source-fixes.json`. Not checked: translation beyond script checks.

## Original-text subtree (2026-12-26)

`crewe2007sophistication~1` 原文（中英对照）, 299 plan Cards (work folder `subtree-original-v2`): 13 divisions (篇首, §1–§8, 致谢, 作者简介, 注释, 参考文献), 5 section headings, 243 paragraphs, 23 list Cards, 3 tables, 12 figures, 3 notes. Literature Cards with sources: 59 (49 by coverage, 10 leads); 97 Side coordinates in the Literature tree. Unlinked substantive Cards: none. `verify.mjs --work subtree-original-v2`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree`: no fault.

Build notes. The first write (`subtree-original`) showed three more page splits (§6·4, §8·3 and one reference); they were fixed in the source and the subtree was updated in place with `sync.mjs --to subtree-original-v2` (211 Cards kept, 88 edited, 3 deleted, `wrongPlaces` 0) before the Side successors were added. `plan.json` was patched by hand (script `D:\zt-digest\_post\ahc74\agentA\patchplan.mjs`) for three `plan.mjs` faults: (1) a table caption printed below its table (Tables 1–3, as in the PDF) stays a separate paragraph and the table Card is titled "表格" — the captions (and Table 3's asterisk note) were merged into their table Cards; (2) the body paragraph "Figure 11 shows the proportions…" was read as a figure caption — made a paragraph in the §4 chain; (3) the three endnotes sit under one `Notes` heading but their marks lie in §2, §3 and §4, which a `notes` division cannot map — each note was hung on the paragraph that carries its mark. Paragraph numbers were renumbered after the merges. One image (a 1.9 KB detail of Fig. 7) had no artifact; it was imported with `scholar_archive_artifact` by hand, and `plan.mjs` counts it as an ornament.
