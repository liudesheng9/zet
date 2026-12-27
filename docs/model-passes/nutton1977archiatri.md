Owner: Xingtong Chen

# `nutton1977archiatri` — Archiatri and the Medical Profession in Antiquity

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session for the whole AHC1 batch).

Source divisions (PBSR 45, 1977, 191–226, Plates XXXI–XXXII): an unheaded introduction, sections I–VIII (`VIII` is the conclusion, signed by the author), Appendix 1 `MEDICUS PALATINUS`, Appendix 2 `VALENTINIAN'S LAW: CT 13.3.8`, Appendix 3 (the catalogue of archiatri, nos. 1–98, with forgeries, misreadings and doubtful items), Plates XXXI and XXXII.

Final top line (217 Cards; 210 before, plus seven new division heads):

| Top Card | Cards |
|---|---|
| `1` 引言：古代有无公共卫生服务，须按年代与地区分别考察首席医师 | 4 |
| `2` I. 阿佛洛狄西亚斯新发现的铭文：三件首席医师铭文及其断代 | 5 |
| `3` II. 作为王室医师的首席医师：头衔起于希腊化宫廷，后为罗马皇室沿用 | 9 |
| `4` III. 希腊东方作为城邦医师的首席医师：庇护敕令之后，首席医师多指定额名册中的豁免医师 | 19 |
| `5` IV. 西方行省：首席医师铭文罕见，但有公职医师与定额名册的迹象 | 2 |
| `6` V. 罗马：瓦伦提尼安在 368 年设立分区首席医师协会 | 8 |
| `7` VI. 君士坦丁堡：是否有与罗马相同的医疗组织，尚无确证 | 6 |
| `8` VII. 埃及：公职医师依官方查验出具鉴定，首席医师头衔晚出 | 14 |
| `9` VIII. 结语：首席医师的职能须按年代与地区区分，历十二个世纪而演变 | 2 |
| `10` 附录 1：宫廷医师——《亚历山大·塞维鲁传》第 42 章不足为史料 | 8 |
| `11` 附录 2：瓦伦提尼安的法律 CT 13.3.8——exceptis 省略的是首席医师，portus 是讹文 | 5 |
| `12` 附录 3：铭文、纸草与钱币中的首席医师目录（编号 1–98） | 11 |
| `13` 图版 XXXI–XXXII：阿佛洛狄西亚斯铭文 1–3 与普泰奥利铭文 | 3 |
| `14` 术语表 | 120 |

Crossers: the digest's six groups each held several source sections: group 1 = introduction + I + II, group 2 = III–VI, group 4 = VIII + Appendix 1, group 6 = Appendix 3 + the plates. They were cut by the notes' source labels: seven new heads (I, II, IV, V, VI, Appendix 1, Plates; created as Side successors of `1`) took their chains in one batch, and the old group heads became the heads of III, VII, VIII, Appendix 2 and Appendix 3. Six note Cards that the digest had filed under the next section (because the source prints their notes after the next heading) were moved beside the last Card of the section that carries their marks: notes 49–52 to II, 129–134 to V, 146–151 to VI, 172–174 to VII, 180–181 to Appendix 1, 189–190 to Appendix 2.

Leads: `rewrite` of `1`–`13` and of the structure Card `1|c`; the root index rewritten with `edit_card` (body only). Corrections: none needed.

Gates: `check.mjs` top line = the division list, no fault, 210 → 217 Cards (seven new heads); `zt-check --tree nutton1977archiatri` no fault; no broken Link.

**Cited Links (2026-12-26).** The tree has no Cited list and no place line with `另见`; nothing to retarget. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

75 fix entries in the bilingual MD (file 8141):
- note-mark, 4: notes 2 and 3 printed with Unicode superscripts; now `$^{2}$`, `$^{3}$` in both languages.
- note-cut, 1: the unnumbered run-on of note 180 joined to its note.
- note-move, 70 (8 blocks): notes printed after the next heading although their marks stand in the section before (notes 7–9, 49–52, 106–110, 129–134, 146–151, 172–174, 180–181, 189–190); each block was moved before the heading.

The OCR list's faults (catalogue Greek as LaTeX on p. 33, nos. 82–84 as running text, Latin letters inside Greek) are not in the bilingual MD, which already holds the catalogue as tables. The OCR MD (file 8140) keeps page order and was not changed. Backup: `D:\zt\backups\source-normalize-20261226\Nutton_1977_Archiatri_Medical_Profession_Antiquity_PBSAR.zh-bilingual.md.before-audit-fixes`. Not checked: the Greek and Latin letter by letter against the page images. Details: `D:\zt-digest\nutton1977archiatri\subtree-original\source-audit.md`.

## Original-text subtree (2026-12-26)

`nutton1977archiatri~1`, 304 Cards: 15 division Cards (front, 引言, I–VIII, 附录 1–3, 图版 XXXI, 图版 XXXII), 70 paragraphs, 11 list Cards, 14 tables (the catalogue), 190 notes (190 of 190), 4 figures (the plate photographs with their captions, `imgCaption`). Ten page splits joined. One note is not under the Card that shows its mark: note 5 is marked in the heading of §I and stands under the paragraph I·6.

Literature Cards with sources: 95; 326 Side coordinates. Unlinked: none. Hand links (`hand-links.json`): `1|b|a` given notes 1–3; `12|a|1` and `12|a|4` cleared of the §I inscription table; `13|a` cleared of the title page; `13` pointed at the head of Plate XXXI. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree` after the write: no fault.
