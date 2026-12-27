Owner: Xingtong Chen

# `laing2022young` — Young Hands at Work. Using Finger Impressions to Explore the Demographic Constitution of Early and Middle Bronze Age Pottery-Making Communities of Practice

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\laing2022young.txt`.

**Source divisions.** All headings of the article are `##`; capitals mark the sections and sentence case the subsections. Sections in order: INTRODUCTION (after the title and Summary), COMMUNITIES OF PRACTICE, FINGER IMPRESSIONS (subsections Creating an interpretive framework, Recording archaeological finger impressions), EARLY BRONZE AGE RUSTICATED BEAKERS, MIDDLE BRONZE AGE ARDLEIGH STYLE URNS, MIDDLE BRONZE AGE DOMESTIC POTTERY, DISCUSSION, CONCLUSION; then Acknowledgements, References and Supporting Information. Numbered 1–8 in source order.

**Final top line:**

| Top | Cards | Division |
|---|---|---|
| 1 | 4 | 1. 引言 (title, Summary, Introduction; structure Card `1|d`) |
| 2 | 1 | 2. 实践共同体 (the single note, now a top Card) |
| 3 | 7 | 3. 指印 (preamble `3|a`, 3.1 `3|b`, 3.2 `3|c`) |
| 4 | 8 | 4. 早期青铜时代粗饰钟杯 |
| 5 | 8 | 5. 中期青铜时代阿德利式骨灰瓮 |
| 6 | 6 | 6. 中期青铜时代居址陶器 |
| 7 | 7 | 7. 讨论 |
| 8 | 1 | 8. 结论 (the single note, now a top Card) |
| 9 | 31 | 术语表 |
| 10 | 59 | 参考文献 |

**Crossers.** Digest group 1 held §1–§5 in one chain; it was cut at each section boundary. Group 2 held §6–§8: its top Card became the §6 summary, the Discussion chain got a new summary top, and the conclusion note became top Card 8. Fig. 11 (Brightlingsea urns, printed on the Billingborough page) moved beside the Brightlingsea note `5|a|4`, which cites it. Acknowledgements and Supporting Information have no Cards (the conclusion note mentions the supplement).

**Leads.** New summaries (created): `3`, `4`, `5`, `7`. Rewrite: `1`, `6` (the old group-2 summary). Retitle: `2`, `8`. The root index and the structure Card `1|d` were rewritten. Corrections: none needed.

**Gates.** `check.mjs`: 129 Cards before, 133 now (+4 new summaries), no fault. `zt-check --tree`: no fault. Broken links: none.

**Cited Links (2026-12-26).** Line numbers count the bilingual Markdown (file 8117, identical to the Cited plan's source before the source fixes). `retarget-C.mjs`: 164 place lines retargeted in 56 Cards (to §2, §3 and its subsections, §4, §5, note 1, §7), 4 already right (§6), 0 without a line number. `addlink.mjs`: no place line without a Link. Term relink: `cards_changed` 0; `-PlanOnly`: complete true, `cards_changed` 0, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Five fixes: footnote 4 ("3148±57BP (BM-1410).", PDF p. 17) was lost and is restored in both languages after the paragraph that carries its mark (also in the OCR file); footnote 3 had no Chinese line (added); one paragraph cut by Tables 3–4 (MD 108 + 128) joined in both languages and in the OCR file; the panel letters "(a)" and "(b)" of Fig. 2 removed from the MD, since they stood as paragraphs and broke the figure's caption. Files changed: bilingual MD file 8117, OCR MD file 8116. Backups: `D:\zt\backups\source-normalize-20261226\Laing_2022_Young_Hands_Work_Using_OJA.{zh-bilingual.md,md}.before-audit-fixes`. Details: `D:\zt-digest\laing2022young\subtree-original\source-audit.md`, `source-fixes.json`. Not checked: translation beyond script checks; the References.

## Original-text subtree (2026-12-26)

`laing2022young~1` 原文（中英对照）, 185 plan Cards: 12 divisions (篇首, §1–§8, 致谢, 参考文献, 补充材料), 2 section headings (the subsections of §3), 145 paragraphs, 3 list Cards, 4 notes (1–4, all hosted on their marked paragraphs), 14 figures, 5 tables. Literature Cards with sources: 42 (33 by coverage, 9 leads); 103 Side coordinates in the Literature tree. Unlinked substantive Cards: none. Hand links: none. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree`: no fault (run under the lock, since sibling writes kept the read view changing).

Script fault met: `plan.mjs` reads a panel letter `(a)` after an image as the image's label, but when the next block is a second label and then a `FIGURE 2` line, the caption is not recognised (it requires the block before it to be an image), the figures fall back to captionless "插图" Cards and the label `(b)` stays unplaced. Worked around in the source (panel letters removed).
