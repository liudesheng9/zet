Owner: Xingtong Chen

# `bowman1991military` — A Military Strength Report from Vindolanda

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session for the whole AHC1 batch).

Source divisions (JRS 81, 1991, 62–73): an unnumbered introduction (title, authors, tablet number, abbreviations, notes 1–9), `I. MILITARY STRENGTH REPORTS` (its seven kinds of report are numbered paragraphs, not headings), `II. THE FIRST COHORT OF TUNGRIANS`, `III. ORGANIZATION OF THE UNIT AND DISPOSITION OF THE PERSONNEL`, then the edition: `Text (Pl. VIII)`, `Translation` and `Notes` on the lines.

Final top line (83 Cards; 79 before, plus four new division heads):

| Top Card | Cards |
|---|---|
| `1` 引言：88/841 号是不列颠出土的唯一一份兵力报告，约作于公元 90 年 | 7 |
| `2` I. 军事兵力报告：现存兵力报告远不如芬克分类所示统一，88/841 号是一份临时报告 | 10 |
| `3` II. 汤格利人第一步兵队：88/841 号所记是这支部队最早的千人编制 | 4 |
| `4` III. 部队编制与人员部署：752 人中 456 人离营，辅助部队并不固守一座营寨 | 5 |
| `5` 文本、译文与注释（图版 VIII）：88/841 号的拉丁文释文、译文与逐行注释 | 2 |
| `6` 术语表 | 54 |

Crossers: the digest's single group held the whole paper in one Direct chain. It was cut by the notes' source labels: `引言` stays under `1`; `第 I 节` (the `I.1`–`I.7` labels name the numbered paragraphs), `第 II 节`, `第 III 节` and the edition note went under four new heads, created as Side successors of `1` and moved onto the top line in one batch. The numbered kinds of report in §I stay one chain, because the paper prints them as paragraphs. The edition stands as its own top division because the paper sets it apart from §III (a call that could go the other way: it could be the last part of §III).

Leads: `rewrite` of `1`–`5` and of the structure Card `1|c`; the root index rewritten with `edit_card` (body only). Corrections: none needed.

Gates: `check.mjs` top line = the division list, no fault, 79 → 83 Cards (four new heads); `zt-check --tree bowman1991military` no fault; no broken Link.

**Cited Links (2026-12-26).** The tree has no Cited list and no place line with `另见`; nothing to retarget. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

One fix (kind `note-cut`) in the bilingual MD (file 8053): notes 7–9, whose marks stand in the introduction on p. 3, were printed at the foot of p. 4 after the heading `I.`; the twelve lines now stand before the heading, so the notes stay with the introduction. The OCR MD (file 8052) keeps page order and was not changed. Backup: `D:\zt\backups\source-normalize-20261226\Bowman_Thomas_1991_Military_Strength_Report_Vindolanda_JRS.zh-bilingual.md.before-audit-fixes`.

The OCR list's issues (pp. 9 and 11) were already corrected in the MD: the report stands line by line with its line numbers and dotted letters, the translation reads `... 11` and `(?)1`, and no TeX numeral remains. Notes 1–40 are complete in both languages. The abbreviation list and the summary table are English only, as printed lists. Not checked: the dotted letters against the plate. Details: `D:\zt-digest\bowman1991military\subtree-original\source-audit.md`.

## Original-text subtree (2026-12-26)

`bowman1991military~1`, 122 Cards: 6 division Cards (front, 引言, §I, §II, §III, 文本), 1 section (`注释`), 65 paragraphs, 7 list Cards, 1 table, 40 notes (40 of 40, each under the paragraph that carries its mark), 2 figures (one image under 2 KB is an ornament). One page split joined. One image was imported by hand, because `artifacts.mjs --import` sends the path with `../` and the archive refuses it.

Literature Cards with sources: 27 (22 from the coverage records, 5 division leads); 84 Side coordinates. Unlinked: none. Hand links: none. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree` after the write: no fault.

Script fault for the main session: `artifacts.mjs --import` passes `<archiveDir>/../Assets/…` to `scholar_archive_artifact`, which refuses paths with `..`; the path should be normalized first.
