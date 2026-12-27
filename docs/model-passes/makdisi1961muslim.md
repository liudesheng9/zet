Owner: Xingtong Chen

# `makdisi1961muslim` — Muslim Institutions of Learning in Eleventh-Century Baghdad

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session).
- Source divisions (BSOAS 1961, 57 pages): the opening text before the first heading, then six headed sections. Two have subsections: Unrestricted Institutions (Cathedral Mosque; Centres for Study and Discussion, with Dār al-ʿIlm, Dār al-Kutub, Majlis al-naẓar) and Exclusive Institutions (Some Technical Terms, with Institutions, Teaching Personnel, Students, Law Course, Specializations; Characteristics of Colleges). A List of Colleges has three parts (Ḥanafite, Shāfiʿite, Ḥanbalite). Then Patrons of Learning, The Shāfiʿite Niẓāmīya, Historical Development. Footnotes only, no reference list. Numbered §1 (introduction) to §7.
- Final top line (Cards in each branch): `1` §1 引言 (7, with the structure Card `1|c`), `2` §2 非排他性机构 (18), `3` §3 排他性机构 (18), `4` §4 经学院名录 (28), `5` §5 学术赞助人 (2), `6` §6 沙斐仪派尼扎米亚经学院 (20), `7` §7 历史演变 (19), `8` 术语表 (127). 236 Cards before, 240 after (4 new summary Cards).
- Crossers: digest group 1 held §1–§3 in one Direct chain (`1|b`–`1|b|27`) and group 2 held §4 and §5 (`2|a`–`2|a|23`). The chains were cut at the source headings: the cathedral-mosque Cards and the centre Cards became §2, the technical-term and characteristics Cards §3, the three school lists the three Side branches of §4, and the patrons Card (old `2|a|23`) moved up as `5`. Groups 3 and 4 were §6 and §7 already.
- Leads: four demotes, each with a new summary Card: `2` (§2), `2|b` (研习与讨论中心), `3` (§3), `3|a` (若干专门术语). Rewritten: `1` (was the group summary of §1–§3) and `4` (was the group summary of §4–§5). The subsection heads got their source names in front of their titles (藏书之家, 学术讨论会, 机构, 教学人员, 学生, 教法课程, 教法领域的专门分科, 经学院的特征, 哈乃斐派机构, 沙斐仪派机构, 罕百里派机构). `5`, `6`, `7` got their numbers. Root index and structure Card `1|c` rewritten to the seven sections and the Term list.
- Corrections: group wording removed from `6` and `7` ("本部分", "第一组/第二组/第四组" now name the sections §1–§7) and from `4|a|10|a` ("本组"); Links to the old `3|a` in the `2`, `2|b` and `4` summaries now reach `3`.
- Gates: `check.mjs` no fault; `zt-check --tree makdisi1961muslim` no fault.

**Cited Links (2026-12-26).** The tree has no Cited list (the paper cites only in footnotes) and no `另见` place line in its Term Cards: nothing to retarget. Relink: 2 Cards changed, 5 links added; `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check` no fault.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

Script checks, then the PDF text at each suspect (`D:\zt-digest\makdisi1961muslim\subtree-original\source-audit.md`, `source-fixes.json`). 215 line entries:
- Page splits (44): almost every page break cut a paragraph, and the plan did not join them; joined in both languages.
- Note faults (13 findings): the two verse lines of note 2 on p. 21 stood as paragraphs; three blocks held two or three notes on separate lines with one Chinese block; seven notes were marked by a bare number; the Chinese of note 5 on p. 33 repeated notes 3–4 (translated); notes 1–2 of p. 32 and note 1 of p. 49 stood after the next section heading and moved before it.
- OCR words (5 lines): `Munlažam` (Muntaẓam), circumflex vowels for macrons (Kâmil, Bidâya, Shadharât, Dâr, Rusâfa, Jawâhir, Hamadhâni, Âmul) and `Najjär`; corrected in the bilingual and the OCR Markdown. The four subtree Cards with these words were edited to match.
- Backups: `D:\zt\backups\source-normalize-20261226\Makdisi_1961_Muslim_Institutions_Learning_Eleventh_BSOAS.zh-bilingual.md.before-audit-fixes` and `…BSOAS.md.before-audit-fixes`. Files changed: bilingual Markdown (file 8119) and OCR Markdown (file 8118). Listed in `source-fixed.txt`. No Literature Card repeats a corrected word.
- Not checked: the translation beyond the named blocks; `halläjienne` (the title of a Massignon bibliography) was left as printed in the OCR.

## Original-text subtree (2026-12-26)

- `makdisi1961muslim~1`, 525 Cards: 8 division Cards (front, §1–§7), 15 section Cards (subsection headings), 266 paragraph Cards, 4 list Cards, 232 note Cards. The page splits were joined in the source, so the plan joined none.
- Gates before the write: `unplaced` 0, `sourceLinesNotVerbatim` 0. `notesWhoseHostShowsNoMark` was 28: the notes are numbered per page, and `plan.mjs` looks for a mark only in paragraphs that start on the note's page, so a note whose mark stands in the continuation of a joined paragraph went to the wrong paragraph. Each of the 28 was moved by hand in `plan.json` to the nearest earlier paragraph that carries its mark (0 left). After the write, notes 1–2 of p. 31 turned out to belong to the p. 31 part of the patrons paragraph, not to the next paragraph (which carries the marks of p. 32); the two stations were moved in the subtree.
- Literature Cards with sources: 110 (`link.mjs`: 102 by coverage, 7 leads, 1 heading). Hand links (`hand-links.json`): 27 paragraphs and notes that `link.mjs` left unread were given to their Cards (the patrons paragraph and its notes to `5`), and three notes moved: the p. 49 note to `6|a|16`, the p. 32 notes to `5|a`. 0 unlinked, every paragraph has a reader. Side coordinates in the Literature tree: 529.
- `verify.mjs`: exit 0, 526 stations, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree makdisi1961muslim` no fault after the write.
