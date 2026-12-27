Owner: Xingtong Chen

# `fournet2019culture` — Culture écrite de l'Antiquité tardive et papyrologie byzantine

Jean-Luc Fournet, annual report of the Collège de France chair, *L'annuaire du Collège de France* 117 (2019), 233–256.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-ahc74-organize-20261226.sqlite3` (made by the main session). Snapshot before the work: `D:\zt-digest\_post\ahc74\org\fournet2019culture.tree.json`. Log: `D:\zt-digest\_post\ahc74\fournet2019culture\log.md`.

**Source divisions.** The report has no numbered sections. Its top headings are ENSEIGNEMENT (the course "Babel sur le Nil (II)", lectures 1–9; the seminar, sessions 1–9; four external lectures in New York), RECHERCHE (the research projects; the team: two collaborators with their publications, the "Monde byzantin" team UMR 8167 with its publications) and PUBLICATIONS (the chair holder's own books and articles). The OpenEdition metadata, the title block and the keywords open it. The sections are numbered in source order, `1.` for the introduction.

**Final top line** (134 Cards; 131 before, plus 3 new leads):

| Card | Title | Cards |
|---|---|---|
| `/1` | 1. 引言：Fournet 教席 2016—2017 学年的年度报告及其主题 | 3 |
| `/2` | 2. 教学：科普特语诞生于希腊化的基督教群体，其使用取决于文书类型 | 28 |
| `/3` | 3. 研究：多语现象专著、Scripta 倡议与团队工作 | 24 |
| `/4` | 4. 出版物：Fournet 2016—2017 年的两部编著与九篇论文 | 4 |
| `/5` | 术语表 | 74 |

The tree has no Cited list (the digest made none).

**Crossers and how they were settled.**
- Group 1 held the whole report body (metadata, all teaching, research and the team). Its chain was split by source label: course (`2|a` chain), seminar (`2|b` chain), external lectures (`2|c` chain) under §2; research project (`3|a`), collaborators (`3|b` → `3|b|1` publications), team (`3|c`, its monographs `3|c|a`) under §3. Card 1 stays the introduction, with the metadata Card `1|b` and the structure Card `1|c`.
- Group 2 held the team's articles and the chair holder's publications. Its head (old `/2`) joined the team side, which holds most of its content: it is now `3|c|a|1`, the team's article list after the team monographs, retitled and rewritten. Fournet's books and articles (`4|a`, `4|b` → `4|b|1`) went to §4.
- Old `1|b|20` (seminar 9) carried the opening paragraph of the external lectures; that paragraph moved into `2|c`, retitled `校外讲座总题与第1—2讲…`.

**Leads.** New summary Cards (created, then moved to the top line): §2, §3, §4. Rewritten: `/1` (introduction), `/2`, `/3`, `/4`, the structure Card `1|c`, the root index. No demote.

**Corrections.** `4|a`: "从第 15 小节起" (a digest file name) became "报告末节". No content fault against the source was found.

**Gates.** `check.mjs`: top line as above, no fault; 131 → 134 Cards (3 new leads). `zt-check --tree`: no fault. Broken links: none.

**Cited Links (2026-12-26).** The tree has no Cited list, and no Term Card carries a `另见` Link: 0 retargeted, 0 added. Term relink: 1 Card changed; PlanOnly `cards_changed` 0, `complete` true, `cards_refused` 0.

## Post-digest Stage 2: illustrate

N/A — history literature, no models; not run at the owner's request.

## Source check against the PDF, 2026-12-26

Label E. Fixes (16 entries in `D:\zt-digest\fournet2019culture\subtree-original\source-fixes.json`, audit in `source-audit.md`): 5 page-split joins (pp. 11, 16, 21; English and Chinese), 3 headings set as plain text made `##` headings (EN + ZH: `COURS – BABEL SUR LE NIL…` p. 3, `COURS À L'EXTÉRIEUR…` p. 14, `TRAVAUX DE L'ÉQUIPE` p. 16). Backup: `D:\zt\backups\source-normalize-20261226\Fournet_2019_Culture_Ecrite_De_LAntiquite_LDCDF.zh-bilingual.md.before-audit-fixes`. Changed: bilingual MD (file 8087). OCR file 8086 unchanged. Not checked: the translation beyond scripted checks; the Russian titles of the Kazanski entries. The paper has no notes.

## Original-text subtree (2026-12-26)

`fournet2019culture~1`, 219 Cards: 4 divisions (front, §2 教学, §3 研究工作, §4 出版物), 35 sections, 171 paragraphs, 8 list Cards (title page, keywords, speaker/date lines, the team's two numbered lists), 1 figure (Figure 1, the Weill codex). 58 Literature Cards have sources; 216 Side coordinates. Unlinked: none after hand links. Hand links (`hand-links.json`): `3|c|a|1` and `4|b` had been matched to the collaborators' heading `Articles ou contributions…` (line 503), a same-text heading of another division; set to their own headings (lines 589, 765). `3|c|a|1|a` lost that stray heading; `4|a`, `3|c|a`, `2|c` got their section headings. The missing page-1 image was imported by hand (see below). `verify.mjs`: exit 0, `sourceBlocksNotVerbatim` 0, no faults. `zt-check --tree`: no fault.

Script fault met: `artifacts.mjs --import` sends `AncientHumanCapital/Aligned/../Assets/…` to `scholar_archive_artifact`, which refuses a non-normalized path. Workaround: called `scholar_archive_artifact` with the normalized path `AncientHumanCapital/Assets/…`.
