Owner: Xingtong Chen

# `gandon2021preliminary` — A preliminary study of rotation velocity regulation in pottery wheel-throwing: Fieldwork with Indian potters using the low-inertia kick-wheel

Gandon et al., *Journal of Archaeological Science: Reports* 2021 (10 pages). History literature from run AHC1; the tree holds Idea, Term and Cited Cards only.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Snapshot before the moves: `D:\zt-digest\_post\ahc74\org\gandon2021preliminary.tree.json`.

Source divisions: title, article info and abstract; 1. Introduction; 2. Materials and methods (2.1 Experimental setting; 2.2 Data acquisition and analysis, with 2.2.1 Vessel assemblages and 2.2.2 Rotation velocity); 3. Results and discussion (3.1–3.4); 4. Conclusion; Declaration of Competing Interest; Acknowledgments; Funding sources; References.

Final top line (Cards in each branch):

| Top Card | Division | Cards |
|---|---|---|
| `1` | 篇首 (title, article info, abstract; `1|d` structure Card) | 4 |
| `2` | 1. 引言 | 10 |
| `3` | 2. 材料与方法 (§2.1 `3|a`, §2.2.1 `3|a|1`, §2.2.2 `3|a|2`–`3|a|4`) | 6 |
| `4` | 3. 结果与讨论 (§3.1 `4|a`, §3.2 `4|a|2`, §3.3 `4|a|4`, §3.4 `4|a|9`) | 13 |
| `5` | 4. 结论 (the end statements in `5|a|5|a`) | 8 |
| `6` | 术语表 | 40 |
| `7` | 参考文献 | 35 |

Crossers and how they were settled: the digest had five groups that mostly matched the source; group 4 began with the three §2.2.2 notes (rotation-velocity measurement and analysis) before the §3 results. Those three notes moved into the §2 chain after `3|a|1`; group 4 now holds §3 only. The front matter stays its own top Card `1`, because the source numbers its sections from the Introduction. No Card was added or removed.

Leads: all five group leads (`1`–`5`) were rewritten as division summaries (titles carry the source's own section numbers, `小节索引：` per subsection); the structure Card `1|d` and the root index were rewritten. No Card contradicted the source.

Gates: `check.mjs` no fault; `zt-check --tree gandon2021preliminary` no fault; no broken Link.

**Cited Links (2026-12-26).** The place lines count lines of the bilingual Markdown (file 8089). 90 `另见` Links in 34 Cited Cards were retargeted from the group Cards to the subsection heads (`2|a`, `3|a`, `4|a`, `5|a` were the targets used); 0 kept, 0 lines without a line number, 0 place lines without a Link. Term relink: 1 Card changed, then `-PlanOnly` gave `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check` no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

OCR label E. Scripted checks, each finding confirmed on the PDF text.

| Kind | Findings | Line edits |
|---|---|---|
| page-split or figure-split (paragraph joined back) | 9 | 36 |
| page-split with the Chinese printed twice | 1 | 4 |

- Paragraphs joined back across a page or figure: lines 111/121 (Fig. 1), 125/143, 171/191, 263/281, 293/297, 309/335 (Fig. 6), 347/373 (Fig. 6 cont.), 389/395, 451/457.
- Lines 343/347 (PDF p. 7–8): the paragraph "During the pre-forming phase, fashioning of larger clay masses … of larger amplitude and / acceleration compared …" was split, and the Chinese of the second part (line 349) repeated the whole Chinese of the first part (line 345). The English was joined, the full Chinese kept once, the duplicate emptied. It was joined after 347/373, so the paragraph now reads as one.

Left as found: the first sentence of the Conclusion repeats a sentence of the abstract (lines 65 and 385); the print repeats it.

Backup: `D:\zt\backups\source-normalize-20261226\Gandon_et_al_2021_Preliminary_Study_Rotation_Velocity_JASR.zh-bilingual.md.before-audit-fixes`. Changed file: bilingual Markdown, file id 8089. The OCR Markdown (8088) was not changed. Not checked: the translation sentence by sentence, the tables' figures, the reference list.

## Original-text subtree (2026-12-26)

`gandon2021preliminary~1` 原文（中英对照）, written from the checked bilingual Markdown. Divisions (9): front, §1–§4, 利益冲突声明, 致谢, 资助来源, 参考文献. Plan Cards: 107 (9 division, 10 section, 73 paragraph, 10 figure, 3 table, 2 list Cards); 108 stations; all 28 images placed.

Literature Cards with sources: 41 (35 from coverage records, 6 division leads); no text matches. Hand links (`hand-links.json`): `5|a` lost the abstract paragraph (line 65) that the coverage record drew in through the repeated sentence. Unlinked: none of the substantive Cards; the structure Card is an index Card. Side coordinates: 74. `verify.mjs`: exit 0, no faults, `sourceBlocksNotVerbatim` 0. `zt-check` after the write: no fault.

Two body paragraphs that open with "Fig. 5 presents …" (line 259, §3.2) and "Fig. 4 shows …" (line 289, §3.3) were planned as figure Cards: `parse.mjs` takes any block that starts with `Fig. ` as a caption. The text is verbatim; only the Card kind is wrong.
