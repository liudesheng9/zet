Owner: Xingtong Chen

# `nutton1984galen` — From Galen to Alexander, Aspects of Medicine and Medical Practice in Late Antiquity

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session).

**Source divisions.** The paper (Dumbarton Oaks Papers 38, 1984) prints no section headings: only the title, the author and running text with 123 footnotes. The author names a "second broad section" (the position of medicine in a Christian society) but no headings. The division is therefore derived from the argument's moves, in source order, and each piece is one stretch of the text: §1 introduction (PDF p. 2), §2 Galenism and medical learning (pp. 3–6), §3 medicine in a Christian society (pp. 6–10), §4 Christian hospitals (pp. 10–12), §5 the medical profession and the conclusion of the whole paper (pp. 12–15). The conclusion is the last paragraph of §5 and has no Card of its own, so it stays at the end of §5.

**Final top line** (85 Cards, 81 before; the 4 new Cards are the heads of §2–§5):

| Top | Title | Cards |
|---|---|---|
| 1 | 1. 引言：拜占庭医学被误读为静止整体，应把晚期古代医学放回社会与思想语境 | 3 |
| 2 | 2. 盖伦主义与医学学问：晚期的编纂者与实践者并非只是“医学冰箱” | 9 |
| 3 | 3. 基督教社会中的医学：疗愈宗教与世俗医学既相争又相借 | 8 |
| 4 | 4. 基督教医院：一项源自基督教慈善的新制度及其两项保留 | 4 |
| 5 | 5. 医疗职业与医师的公共形象：等级加深，医师走出城邦，全文呼唤动态的医学史 | 7 |
| 6 | 术语表（53 Terms） | 54 |

**Crossers.** The digest held the whole paper in one group (`1`, chain `1|b`–`1|b|20`). The chain was cut at the derived boundaries: `1|b|1..6` → `2|a..2|a|5`, `1|b|7..12` → `3|a..3|a|5`, `1|b|13..15` → `4|a..4|a|2`, `1|b|16..20` → `5|a..5|a|4`, each under a new head Card (created as a Side successor of `1` and moved onto the top line in the same batch). `1|b` (the opening) and the structure Card `1|c` stay under §1. The paper has no Cited list, so the Term list is the only tail Card.

**Leads.** rewrite: `1` (was a summary of the whole paper, now the introduction head with the derived plan), `2`–`5` (new heads, summary bodies written from their chains), the structure Card `1|c` and the root index (the root title is BibTeX's and was not touched). No demote.

**Corrections.** None needed: no Card contradicted the source.

**Gates.** `check.mjs`: top line as above, no crosser left, 81 → 85 Cards (4 heads), no broken Link. `zt-check --tree nutton1984galen`: no fault.

**Cited Links (2026-12-26).** The tree has no Cited list and no `另见` Link in any Term Card: 0 retargeted, 0 kept, 0 without a line number. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check`: no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label B (600 DPI scans, no text layer). Scripted checks, then the fixes (36 entries in `D:\zt-digest\nutton1984galen\subtree-original\source-fixes.json`, audit in `source-audit.md` there):
- page-split: 2 paragraphs cut by the page-foot notes and not joined (p. 5/6 "such as we can see in Galen, and / earlier in Rufus", p. 10/11 "could devote a / long simile"), joined in both languages;
- zh-mistranslation: 1, the Chinese of n. 31 dropped "p. 537";
- note placement: notes 29–32, 70–76 and 90 stood after the first paragraph of the next derived division; they were moved up under the paragraph that carries their marks.

Backup: `D:\zt\backups\source-normalize-20261226\Nutton_1984_Galen_Alexander_Aspects_Medicine_DOP.zh-bilingual.md.before-audit-fixes`. Changed: the bilingual Markdown (file id 8143). The OCR Markdown (8142) is unchanged. Not checked: the Greek accents and note numbers against the scan (no text layer); the post-OCR check had found the Greek of p. 5 correct.

## Original-text subtree (2026-12-26)

`nutton1984galen~1`, 168 Cards from the plan: 6 division Cards (篇首, §1–§5, each labelled 派生分段), 3 list Cards (title page, the abbreviations line, the address line), 36 paragraph Cards, 123 note Cards (notes 1–123, every one on the paragraph that carries its mark). The author's acknowledgement note (`\*`) stands as paragraph §1·4. 30 Literature Cards have sources (25 from the digest's coverage records, 5 division leads), 158 Side coordinates. No unlinked substantive Card, no text-only match, no hand link. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree nutton1984galen` after the write: no fault.
