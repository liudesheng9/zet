Owner: Xingtong Chen

# `cribiore2008teacher` — A teacher's dipinto from Trimithis (Dakhleh Oasis)

Raffaella Cribiore, Paola Davoli and David M. Ratzan, *Journal of Roman Archaeology* 21 (2008), 170–191.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (main session). Snapshot: `D:\zt-digest\_post\ahc74\org\cribiore2008teacher.tree.json`. Log: `D:\zt-digest\_post\ahc74\cribiore2008teacher\log.md`.

**Source divisions** (bold headings of the PDF): the opening (title, authors, first paragraph; before it the journal cover and Fig. 1), "A 4th-c. house at Trimithis: the archaeological context" (Davoli), "The dipinto" (Cribiore and Ratzan; italic subsections Text, Commentary with Columns 1–5, Translation), "The didactic content of the dipinto", "A teacher's model", "A rhetor in the oasis", Acknowledgements. The paper does not number its sections; they are numbered in source order.

**Final top line** (139 Cards; 134 before, plus 5 new leads):

| Card | Title | Cards |
|---|---|---|
| `/1` | 1. 引言：特里米提斯一处住宅的墙上发现一位教师的诗歌彩绘铭文 | 3 |
| `/2` | 2. 特里米提斯的一座4世纪住宅：铭文所在的15号房原是住宅北侧的学校建筑 | 12 |
| `/3` | 3. 彩绘铭文：约公元340—360年的五栏教诲短诗，书风介于书册体与铭文体之间 | 14 |
| `/4` | 4. 彩绘铭文的教诲内容：短诗用史诗语汇劝勉学生登上修辞的顶峰 | 9 |
| `/5` | 5. 教师的范本：墙上的短诗是教师为学生示范的诗作，墙面或许反复重写 | 6 |
| `/6` | 6. 绿洲中的修辞学家：特里米提斯的精英维系含诗歌训练的高阶希腊教育 | 6 |
| `/7` | 术语表 | 88 |

§3 has four Side branches: the description (`3|a` chain), Text (`3|b`), Commentary (`3|c`, a new summary lead with Column 1 `3|c|a`, Column 2 `3|c|b`, Columns 3–5 `3|c|c`), Translation (`3|d`). The Acknowledgements have no Card (the digest read the authors' address lines into `6|a|3`). The tree has no Cited list.

**Crossers.** Group 1 held the opening and §§2–4 (and the five italic subsections): split by source label. Its head `/1` stays the introduction with `1|b` (the opening paragraph) and the structure Card `1|c`. Group 2 held §5 and §6: its head `/2` became the §5 lead (`/5`), and §6 got a new lead. The Card of notes 26–29 (old `2|a|1|a`), filed by the digest under §5, went to its marks in §4: it is now `4|a|5|a`, beside the Card on σχολαστικοί; its first sentence, made false by the move, was rewritten and the Card retitled.

**Leads.** New: §2, §3, Commentary (`3|c`), §4, §6. Rewritten: `/1`, `/2`, `/3`, `3|c`, `/4`, `/5` (old group head), `/6`, structure Card `1|c`, root index. No demote.

**Corrections.** Only `4|a|5|a` (see above). No content fault against the source was found.

**Gates.** `check.mjs`: top line as above, 134 → 139 Cards (5 new leads), no fault. `zt-check --tree`: no fault. Broken links: none.

**Cited Links (2026-12-26).** No Cited list; no Cited or Term Card carries a `另见` Link (two idea Cards do, `2|a` and `2|a|3|a`, and were left as written). 0 retargeted, 0 added. Term relink: 1 Card changed; PlanOnly `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

Label A (Greek edition, p. 16). Compared the edition of p. 16 with the page image: the alignment had retyped it, and lunate sigmas, brackets and dots under letters agree with the print. The Greek title in n. 26 is in Greek, not in the Cyrillic of the raw OCR. Notes 1–54 present in both languages.

One fix (9 entries, `D:\zt-digest\cribiore2008teacher\subtree-original\source-fixes.json`): notes 26–29 (foot of p. 21), whose marks are in the didactic section, stood after the heading "A teacher's model"; they were moved to the end of the didactic section, so each hangs on its paragraph (the file grew by 16 lines). Backup: `D:\zt\backups\source-normalize-20261226\Cribiore_et_al_2008_Teachers_Dipinto_Trimithis_Dakhleh_JRA.zh-bilingual.md.before-audit-fixes`. Changed: bilingual MD (file 8069); OCR file 8068 unchanged. Not checked: the commentary Greek of pp. 17–19 word by word; the translation beyond scripted checks.

## Original-text subtree (2026-12-26)

`cribiore2008teacher~1`, 174 Cards: 7 divisions (front; §1–§6, the Acknowledgements as the last section of §6 so that notes 47–54, printed after them, reach their marks in §6), 11 sections, 85 paragraphs (5 page splits joined), 54 notes, 15 figures, 2 list Cards. 49 Literature Cards have sources; 148 Side coordinates. Unlinked: none. Hand link: `4|a|5|a` also gets note 29. `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults.

Script fault met: a `back` division's notes printed after its last heading (Acknowledgements) do not reach marks in the previous division; worked around by putting the Acknowledgements inside §6.
