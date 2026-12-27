Owner: Xingtong Chen

# `menon2010children` — Children Playing and Learning: Crafting Ceramics in Ancient Indor Khera

Jaya Menon and Supriya Varma, *Asian Perspectives* 49(1), 2010, 85–109. History literature (run AHC1), no Model Cards. The digest run report is `complete:false` for quality gaps only; the tree was organized as it stands.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\menon2010children.txt`.

**Source divisions.** Title and authors; *Introduction* (notes 1–2); *Children as Novice Crafters*; *Indor Khera* with three subsections (*Chronology*, *Structures*, *Terracotta Finds*; Figures 1–3, Tables 1–3); *Children at Work and at Play in a Potter's House* (Figures 4–7); *Conclusion*; *Acknowledgments*; *Endnotes*; *References Cited*; the *Abstract*, which the journal prints at the end. The paper does not number its sections; the tree numbers them 1–5 and the subsections 3.1–3.3.

**Final top line** (Cards in each division):

| # | Card | Cards |
|---|---|---|
| 1 | 1. 引言：因多尔凯拉出土的微缩器皿，促成对古代印度儿童作为物质文化生产者的研究 | 7 (with the structure Card `1|d`) |
| 2 | 2. 作为新手匠人的儿童：手工艺知识在作坊与家庭中代际相传，新手作品有可辨识的特征 | 11 |
| 3 | 3. 因多尔凯拉遗址：西北边缘的陶工宅邸断代为公元前 200 年至公元 300 年，出土儿童器物 | 20 |
| 4 | 4. 陶工宅邸中劳作与玩耍的儿童：微缩器皿的缺陷与泥块表明儿童经玩耍与观察学习制陶 | 12 |
| 5 | 5. 结论：微缩器皿标出儿童空间，但中间技能阶段仍缺席 | 3 (with the endnotes `5|a` and the abstract `5|b`) |
| 6 | 术语表 | 76 |
| 7 | 参考文献 | 24 |

Inside §3: `3|a` the section's opening note (the site and the excavation layout), `3|b` 3.1 年代学, `3|c` 3.2 建筑遗迹, `3|d` 3.3 赤陶遗物 (the old group Card 2 with its chain and the Table 3 notes).

**Crosser.** The digest made three groups: group 1 (`1`, chain `1|c…1|c|25`) ran from the introduction through *Structures*; group 2 (`2`) was *Terracotta Finds*; group 3 (`3`, chain `3|a…3|a|7`) ran from *Children at Work* to the end. Group 1's chain was cut by its source labels: §2 (`1|c|5…13`) and §3 (`1|c|14…25`, split into the opening, 3.1 and 3.2) went to the top line, and the group-2 Card became subsection 3.3 under §3. In group 3 the conclusion note `3|a|7`, with the endnotes and abstract notes as its Side successors, moved to the top line as §5; the group Card stayed as §4.

**Leads.** Demoted: §3 (new summary; the old head became the opening branch `3|a`, its own chain kept as `3|a|a`). Rewritten: Card `1` (it summarized group 1; now the introduction only, its two `对应` Links kept), Card `4` (the group-3 summary, now the §4 summary), the root index and the structure Card `1|d`. Section and subsection heads were retitled in the `N. 名：主张` / `N.n 名：主张` form, bodies unchanged.

**Gates.** `check.mjs`: no fault. `zt-check --tree`: no fault.

**Cited Links (2026-12-26).** `map.json` by heading (bilingual Markdown line numbers; endnotes to `5|a`, abstract to `5|b`). 28 place lines retargeted, 28 already right, 0 without a line number, 8 Links added (the citations of the two endnotes, to `5|a`). Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Fixes in the bilingual Markdown (file 8123): 5 paragraphs cut by page breaks and Figures 3–7, joined in both languages (10 joins); 3 Figure 7 panel labels misread (`C`, `|`, `0` for c, l, o); and 31 places in 10 Chinese lines where the LaTeX `\times` of the dimensions had lost `\t` to a TAB character, so the formulas showed `imes`. The OCR Markdown (8122) is unchanged (its panel labels keep the misreadings). Details: `D:\zt-digest\menon2010children\subtree-original\source-fixes.json` and `source-audit.md`. Backups under `D:\zt\backups\source-normalize-20261226\`. Script checks: notes 1–2 present with their marks, all headings present. Not checked: the translation sentence by sentence, the bibliography.

## Original-text subtree (2026-12-26)

`menon2010children~1`, 137 Cards: 10 division Cards (篇首, §1–§5, 致谢, 尾注, 参考文献, 摘要), 3 section Cards (3.1–3.3), 28 list Cards, 81 paragraph Cards, 7 figures (44 images), 6 tables (Tables 1–3 with the continued parts of Table 3), 2 note Cards. Literature Cards with sources: 53 (45 from the coverage records, 7 division leads, 1 by text). Side coordinates: 80. Unlinked substantive Cards: none. Hand links (`hand-links.json`): `2` also takes §2·1, `3|b` and `3|c` their section heads, `5` the §5 division and its paragraph (link.mjs gave it only 致谢). `verify.mjs`: exit 0, no faults, `sourceBlocksNotVerbatim` 0. `zt-check --tree`: no fault.

Layout limits of `plan.mjs`, reported to the main session: the two endnotes stand as Side successors of the `尾注` division Card, not of the paragraphs that carry their marks; the 15 panel labels a–o and the scale label `CM` of Figure 7 are read as 16 list Cards in the paragraph chain, not as image labels, and Figure 7 hangs on the last of them.

**Endnotes re-hosted (main session, 2026-12-26).** After the main session fixed `plan.mjs` (a notes division with a single heading now takes its hosts from the division's `sections` map, which may list several body divisions), the subtree was re-planned in `subtree-original-v2` and updated in place with `sync.mjs`: faults none. Each endnote now stands as a Side successor of the paragraph that carries its mark, not of the notes division Card. The Literature Cards' Side successors were re-applied (`sides.mjs --work subtree-original-v2 --prune`: added 0, pruned 0), and `verify.mjs --work subtree-original-v2` gives exit 0, no faults, `sourceBlocksNotVerbatim` 0.
