Owner: Xingtong Chen

# `hruby2010mycenaean` — Mycenaean Pottery from Pylos: An Indigenous Typology

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\hruby2010mycenaean.txt`.

**Source divisions.** Abstract, then six capitalized sections without subsections: INTRODUCTION; VESSEL NAMES AS EVIDENCE FOR PYLIAN AXES OF TAXONOMIC DELINEATION; VESSEL IDEOGRAMS AS EVIDENCE FOR …; LINEAR B DESCRIPTIONS AS EVIDENCE FOR …; APPLYING CRITERIA; CONCLUSIONS. Then the author's address and Works Cited. 64 footnotes.

**Final top line:**

| Top | Cards | Division |
|---|---|---|
| 1 | 16 | 1. 引言 (abstract and intro chain `1|c`, structure Card `1|d`) |
| 2 | 10 | 2. 器物名称 |
| 3 | 8 | 3. 器物表意符号 |
| 4 | 3 | 4. 线形文字B描述 |
| 5 | 12 | 5. 应用标准 |
| 6 | 8 | 6. 结论 |
| 7 | 64 | 术语表 |
| 8 | 64 | 参考文献 |

**Crossers.** Digest group 2 held §2 and §3 in one chain; it was cut at the §3 boundary and the §3 notes moved under a new summary. Group 3 held §4 (one note) and §5; it was cut at the §5 boundary and the §5 notes moved under a new summary. The old group summaries now lead §2 and §4. Note and figure Cards already stood beside the notes that discuss them.

**Leads.** New summaries (created): `3`, `5`. Rewrite: `1`, `2`, `4`, `6`. Root index and structure Card `1|d` rewritten. Corrections: none needed.

**Gates.** `check.mjs`: 184 Cards before, 186 now (+2 new summaries), no fault. `zt-check --tree`: no fault.

**Cited Links (2026-12-26).** Line numbers count the bilingual Markdown before the source fixes (file 8107, identical to the Cited plan's source). `retarget-C.mjs`: 30 place lines retargeted in 10 Cards (to §3, §5 and Table 1), 156 already right (§1, §2, §6), 0 without a line number. `addlink.mjs`: none needed. Term relink: `cards_changed` 0; `-PlanOnly`: complete true, `cards_changed` 0, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. 12 fixes: English paragraphs and notes cut by the two-column layout whose Chinese was already whole (4); two long paragraphs cut by Table 2 and by Figs. 13–17 joined in both languages, with one repeated Chinese block removed; a section heading broken over two lines; the mark of note 3 hidden inside the math of "$AJA$"; the notes under Table 2 out of EN/ZH order; notes 49 and 64 glued to the ends of notes 48 and 63 in both languages and given their own pairs. Files changed: bilingual MD file 8107, OCR MD file 8106. Backups: `D:\zt\backups\source-normalize-20261226\Hruby_2010_Mycenaean_Pottery_Pylos_Indigenous_AJA.{zh-bilingual.md,md}.before-audit-fixes`. Details: `D:\zt-digest\hruby2010mycenaean\subtree-original\source-audit.md`, `source-fixes.json`. Not checked: translation beyond script checks; the Works Cited.

## Original-text subtree (2026-12-26)

`hruby2010mycenaean~1` 原文（中英对照）, 216 plan Cards: 9 divisions (篇首, §1–§6, 作者通讯地址, 参考文献), 118 paragraphs, 3 list Cards, 3 tables, 18 figures, 64 notes (all on the paragraph that carries the mark). Literature Cards with sources: 57 (50 by coverage, 7 leads); 147 Side coordinates in the Literature tree. Unlinked substantive Cards: none. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree`: no fault.

Build notes. `plan.json` was patched by hand before the write (`D:\zt-digest\_post\ahc74\agentA\hrubypatch.mjs` and `patchplan.mjs --notes`): (1) Fig. 2 (Rawson's typology) is printed as a table with a "Fig." caption below it; `plan.mjs` made an untitled table Card and a figure Card without an image — merged into one table Card titled "图2. Rawson的编号类型学。"; (2) the notes under Table 2 merged into the table Card; (3) 15 footnotes printed at the foot of a page that begins a new section (notes 30–31, 41–45, 47–49, 60–64) were hung by `plan.mjs` on the first paragraph of that page, not on the paragraph with the mark; each was moved to the paragraph that carries its mark (notes 61–64 are printed inside the Works Cited pages).
