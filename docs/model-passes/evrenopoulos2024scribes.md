Owner: Xingtong Chen

# `evrenopoulos2024scribes` — Scribes and their handnotes: The Linear B documents from Rooms 7–8 in The Mycenaean palace of Pylos

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\evrenopoulos2024scribes.txt`.

**Source divisions.** Title, abstract, then six unnumbered sections: Introduction; Morphological and syntactical features; Textual peculiarities; Writing material and pinacological data; Physical context and its relationship with the Linear B finds (three subsections: Re-examining space exploitation, … classification patterns, … the status of scribes and issues of collaboration); Conclusions. Then References. 105 footnotes, 8 figures, 1 table.

**Final top line:**

| Top | Cards | Division |
|---|---|---|
| 1 | 7 | 1. 引言 (abstract `1|c`, intro chain, structure Card `1|d`) |
| 2 | 1 | 2. 形态与句法特征 (one Card, no lead needed) |
| 3 | 17 | 3. 文本特异之处 |
| 4 | 10 | 4. 书写材料与泥板学数据 |
| 5 | 21 | 5. 物理语境 (5|a preamble; 5|b 5.1 空间利用; 5|c 5.2 分类模式; 5|d 5.3 书吏身份与协作) |
| 6 | 5 | 6. 结论 |
| 7 | 105 | 术语表 |
| 8 | 91 | 参考文献 |

**Crossers.** The digest filed the paper in two groups. Group 1 ran from the abstract through §3: its §2 Card went up as top 2 and its §3 Cards (`1|c|5`–`1|c|20`) went under a new summary at top 3. Group 2 ran from §4 to the conclusion: it was cut at the §5 boundary; §5's preamble and its three subsections (each a chain under its first Card) went under a new summary at top 5, and the four conclusion Cards under a new summary at top 6. The old group summaries now lead §1 and §4.

**Leads.** New summaries (created): `3`, `5`, `6`. Rewrite: `1`, `4`. Card `2` (a single content Card, no lead) was retitled with its section number. Root index and structure Card `1|d` rewritten. Corrections: none needed.

**Gates.** `check.mjs`: 255 Cards before, 258 now (+3 new summaries), no fault. `zt-check --tree`: no fault.

**Cited Links (2026-12-26).** Line numbers count the bilingual Markdown before the source fixes (file 8079, identical to the Cited plan's source). `retarget-C.mjs`: 254 place lines retargeted in 68 Cards (§2 → `2`, §3 → `3`, §5 subsections → `5|b`/`5|c`/`5|d`, Conclusions → `6`), 18 already right, 1 Card's place line without a line number (left as is). `addlink.mjs`: none needed. Term relink: `cards_changed` 0; `-PlanOnly`: complete true, `cards_changed` 0, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

22 fixes: seven paragraphs cut by figure or table pages joined in both languages; twelve figure panel letters ("a.", "b." …) that stood as paragraphs removed; two note marks restored (note 61 read into math with "8"; note 105 lost in the English); the dedication's Chinese joined into one block. Files changed: bilingual MD file 8079, OCR MD file 8078. Backups: `D:\zt\backups\source-normalize-20261226\Evrenopoulos_2024_Scribes_Their_Handnotes_Linear_CCJ.{zh-bilingual.md,md}.before-audit-fixes`. Details: `D:\zt-digest\evrenopoulos2024scribes\subtree-original\source-audit.md`, `source-fixes.json`. Not checked: translation beyond script checks; the References.

## Original-text subtree (2026-12-26)

`evrenopoulos2024scribes~1` 原文（中英对照）, 276 plan Cards: 8 divisions (篇首, §1–§6, 参考文献), 3 subsection Cards in §5, 146 paragraphs, 2 list Cards (title page, dedication), 1 table, 10 figures, 105 notes (all on the paragraph or heading that carries the mark). Literature Cards with sources: 61 (54 by coverage, 7 leads); 184 Side coordinates in the Literature tree. Unlinked substantive Cards: none. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree`: no fault.

Build notes. `plan.json` was patched by hand before the write (`D:\zt-digest\_post\ahc74\agentA\evrpatch.mjs`, `patchplan.mjs --notes`, and two moves): (1) the Linear B transliterations printed inside Figs. 4f and 5c–d were read as a list and a paragraph in the text chain; merged into their figure Cards; (2) Table I's caption, its two parts and the "(Continued)" line merged into one table Card; (3) 7 footnotes hung on the first paragraph of their page rather than the paragraph with the mark were moved; note 1 (mark in the Introduction heading) hangs on the §1 division Card; (4) Fig. 5 moved beside §3·15, the paragraph that cites it. Hand link fixes in `links.json` (`links.auto.json` keeps the script's version): Card `2` linked to §2·1, its notes and Fig. 1 (the script gave it only the §2 heading); notes 44–45 moved from `4|a` to `3|a|15`, whose paragraph carries their marks.
