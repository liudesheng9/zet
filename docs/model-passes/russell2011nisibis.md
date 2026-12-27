Owner: Xingtong Chen

# `russell2011nisibis` — Nisibis as the Background to the Life of Ephrem the Syrian

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session).

**Source divisions.** Russell, Hugoye 14.2 (2011): title and author, then nine headed sections with numbered paragraphs [1]–[96] and no subsections: ABSTRACT (in fact the introduction, [1]–[11]); PHYSICAL SITUATION; ETHNIC MIX; RELIGIOUS MIX; CULTURAL ELEMENTS; POLITICAL HISTORY; HISTORY OF CHRISTIANS IN NISIBIS; POST SCRIPT; BIBLIOGRAPHY. 153 footnotes.

**Final top line** (276 Cards, 271 before; 5 new heads, §2, §3, §4, §6, §8):

| Top | Title | Cards |
|---|---|---|
| 1 | 1. 摘要：以法莲应放回尼西比斯而非埃德萨的背景中阅读 | 10 |
| 2 | 2. 地理环境：尼西比斯扼守高地要道，是自治的边境城市 | 4 |
| 3 | 3. 族群构成：尼西比斯属阿拉米语世界，基督教社群的背景多元 | 5 |
| 4 | 4. 宗教构成：多神教、犹太教、摩尼教与琐罗亚斯德教在边境城市并存 | 13 |
| 5 | 5. 文化要素：尼西比斯受多种文化影响，边境促进往来 | 10 |
| 6 | 6. 政治史：交通枢纽与边境重镇的地位造就富庶，也带来围城 | 8 |
| 7 | 7. 尼西比斯基督徒的历史：从215年以前的证据到363年西迁 | 18 |
| 8 | 8. 附言：本文的修订版将作以法莲著作指南的导论 | 2 |
| 9 | 术语表（93 Terms） | 94 |
| 10 | 参考文献（111 Cited Cards） | 112 |

**Crossers.** The digest's group 1 held four sections: its chain `1|c|7..9` became §2, `1|c|10..13` §3 and `1|c|14..24` §4, each under a new head; `1|c..1|c|6` and the structure Card `1|d` stay under §1. Group 2 held two: `2|a..2|a|5` stay as §5, `2|a|6..11` became §6. Group 3 held two: `3|a|13` (the post script) became §8. Side Cards moved with their hosts.

**Leads.** rewrite: `1`–`8` (old group summaries and new heads, now section summaries), the structure Card `1|d` (body only), the root index. No demote. **Corrections:** none needed.

**Gates.** `check.mjs`: top line as above, no crosser, no broken Link. `zt-check --tree russell2011nisibis`: no fault.

**Cited Links (2026-12-26).** Map at section level (`D:\zt-digest\_post\ahc74\cited\russell2011nisibis\map.json`, lines of the cached source 8155, the same file the place lines count). 358 place lines: 154 retargeted (宗教构成 80 → §4, 政治史 46 → §6, 族群构成 18 → §3, 地理环境 10 → §2), 204 already right (摘要, 文化要素, 基督徒的历史: links followed the moves), 0 kept by the subsection rule, 0 without a line number; 45 Cards in 2 calls, all ok. No place line without a Link. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

431 entries in 6 passes (`D:\zt-digest\russell2011nisibis\subtree-original\source-fixes.json`, audit in `source-audit.md`):
- paragraph numbers (234 entries): 73 numbers stacked by the OCR on their own lines at page tops, 6 dropped, 3 Chinese twins without theirs; each put back on its paragraph, found by its opening words in the PDF;
- page-split (144 entries): 33 body paragraphs, 6 footnotes and 1 bibliography entry joined; 2 Chinese ellipses across a cut replaced by the full translation;
- list fragments (21): the bishop list of [83] rebuilt as three items;
- missing note (1): n. 76 added from the PDF;
- note marks (13): nn. 35, 73, 117, 119, 142 written as plain numbers, mark 75 as `[75]`, mark 138 as a Unicode superscript;
- note placement (18): nn. 1, 18, 27–28, 98–100 moved to the section that carries their marks.

Backup: `D:\zt\backups\source-normalize-20261226\Russell_2011_Nisibis_As_Background_Life_HJSS.zh-bilingual.md.before-audit-fixes`. Changed: the bilingual Markdown (file id 8155); the OCR Markdown (8154) unchanged. Not checked: a full reading of the translation, the Greek inscription text.

## Original-text subtree (2026-12-26)

`russell2011nisibis~1`, 422 Cards: 10 division Cards (篇首, §1–§8, 参考文献), 4 list Cards, 254 paragraph Cards (113 of them bibliography entries, English only as in the source), 153 note Cards, 1 figure Card (the baptistery inscription image). 70 Literature Cards have sources (61 from the coverage records, 9 division leads), 302 Side coordinates. No unlinked substantive Card, no text-only match. Hand link: the title-page Card removed from `1|c` (it covers the abstract paragraphs only; `hand-links.json`). `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check`: no fault.
