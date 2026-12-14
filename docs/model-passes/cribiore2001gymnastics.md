# Post-Digest Passes Report: `cribiore2001gymnastics`

- Owner: Xingtong Chen
- Book: Raffaella Cribiore, *Gymnastics of the Mind: Greek Education in Hellenistic and Roman Egypt* (Princeton University Press, 2001), digested by `zt-history-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-14

Run on the owner's request together with `watts2006city` and `murphy2025pottery` (see `watts2006city.md` for the request). Live box, tree not locked. Backup before any move: `D:\zt\backups\zt-before-watts-cribiore-murphy-organize-20261214.sqlite3`.

### Source structure

Introduction; Part I (chapters 1–4: schools, teachers, women, parents and students); Part II (chapters 5–8: the tools of the trade and the three circles of education); conclusion. Each chapter has one level of unnumbered sections. The audit against the PDF showed that the letters of Isidora, Herennia and Heraidous in chapter 3 are sections of their own, not subsections of "The Women's Letters". The Parts have no text of their own, so the chapters are the top line, and the Parts are named in the root index.

### Shape

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 导论 | 15 |
| `/2`–`/9` | chapters 1–8 | 24–69 each |
| `/10` | 结语 | 15 |
| `/11` | structure Card | 1 |
| `/12` | 术语表 | 230 |
| `/13` | 参考文献 (added 2026-12-14) | 272 |

The digest had cut most chapters across two or three group Cards, and several groups held the end of one chapter with the start of the next. `ops2.txt` moved every section under its chapter (577 Cards renamed) and put the structure Card after the conclusion. 13 summary leads (all rewrites): the chapter Cards `/2`–`/9` and the section heads `2|e`, `4|e`, `6|f`, `7|g`, `8|g`. The root index and `/11` were rewritten. 18 Cards had a wrong 来源 label and were corrected: the three letter sections (`4|f`, `4|g`, `4|h` and their chains) now name their own sections, and six labels named a neighbouring section. `check.mjs`: no fault. `term-relink`: 0 changes.

**Cited list (built by hand, 2026-12-14).** The digest's Cited stage had found no bibliography heading (`cited/plan.json`: heading empty, 0 rows). The OCR wrote the heading as `# \* Select Bibliography \*`, and `is_reference_heading` trimmed the marks only at the end. zt-digest 0.68.1 compares headings through `bare_heading`, which strips them at both ends. The owner asked for the list without the workflow or the swarm, so the stage's steps were run by hand:

- **Rows.** `cited -Step plan` on the normalized source found 271 lines (5053–5325). A script read each line into author, year, title and venue. Four titles were set by hand: Cavallo 1984, Guéraud and Jouguet 1938, Turner 1977, and the volume and edition marks. A dash entry repeats the person, not the editor role. All 5 parts passed `cited -Step precheck`. Every entry was compared with the PDF's text layer and all 271 agree. The five Greek entries agree through the PDF's Greek font (`didaskalikaQ` = διδασκαλικαί). The misspellings "Gottohold", "Hembold", "Rhetoric zwischen" and "Von Schulwesen" are printed so in the book and were kept. `cited -Step apply -Apply` wrote the list. It was then moved after the Term list, to `/13`, and the root index got the line `- 参考文献 → [[cribiore2001gymnastics/13]]`. `/11` lists only chapters and was left as it is.
- **Anchors.** The manifest's group anchors still named the 15 group Cards from before the organize. They were pointed at the chapter Cards `/1`–`/10`. 20 headings that had no anchor were added to their chapters: 第一章, 第三章, 第四章, 第六章/第一环, 第八章, the chapter 2 sections, and the three letter sections. 家长与学生 and 家庭内部的教学 moved to chapter 4, and 习飞之途 to chapter 8. The old manifest is kept as `manifest.before-cited-20261214.json`.
- **Cited Cards.** `cited-cards -Step plan` gave 23 jobs of 12 works. Six Claude subagents each wrote drafts for several jobs until `cited-cards -Step precheck` reported `faults: 0`. A further check required every location to name the work's surname and exact year, letter included, on the line or a neighbouring line. It flagged 11 of 829 locations, and 10 were right (the edition titled *Livre d'écolier*, "ed. Thierfelder", "Youtie 1971a 与 b", "Bouquiaux and Mertens", and Milne's find under note 60). Two corrections followed. Bresciani lost an Index Locorum line. Legras 1998 had taken the notes that cite Legras 1999 (row 145 holds them too) and is now bibliography-only. The 44 works marked bibliography-only were searched for in the body; none is cited there. Two seeming hits were "Bowman and Thomas 1994" and Cribiore 1997b. `cited-cards apply -Apply` published 271 Cards (`/13|a`–`/13|jk`). `get_cited`: 271 of 271 Cards, 0 missing, 0 faults, 0 unfiled, every 引用处 cell filled. Relations: 依赖 127, 背景 78, 参照 54, 对照 23, 反驳 7, 印证 4, 推广 1.
- **Tool fixes met on the way** (zt-digest 0.68.2–0.68.3, 1,204 tests pass). `ids` no longer gives an unlettered work a letter that the list already uses (`Bowman and Thomas 1994` had become `bowman1994a`). A location names its heading without the OCR's marks (导论, not `\* 导论 \*`).
- `check.mjs`: no fault. `term-relink`: 479 Term links on 189 Cards, then 0 on a second run. Backup before the list: `D:\zt\backups\zt.sqlite3.pre-cited-cribiore2001gymnastics-20261214`.

## Source check and normalization

The audit compared the bilingual Markdown (file 4668) with the PDF (file 4634). It found 4 duplicated runs, 6 faults in note marks and notes, 5 missing or merged headings, 1 wrong heading, 33 heading pairs at the wrong level, 13 paragraphs cut at page breaks, 1 wrong English word, 50 lines with italics set as TeX math, and 1 wrong era in the Chinese (chapter 2, note 85). 273 line edits fixed them. The English and Chinese lines of chapter 3's note 54 were then made identical. No Literature Card repeated the wrong era: every 公元前4世纪 in the tree is a correct date. Backup and audit: `D:\zt\backups\source-normalize-20261214\`. The file was relinked with a normalization note; new SHA-256 `8df98c4f5c557decff9f8bdafa0d8c60a8e1e2eb86d476a6a351605f248aaf41`.

## Original-text subtree (`zt-original-text-subtree`)

`cribiore2001gymnastics~1`: 1,414 Cards (2 Parts, 8 chapters, 53 sections, 432 paragraphs, 865 notes, 24 figures, 24 lists). There are 22 of 22 images, 39 page splits joined, unplaced 0, notes whose host shows no mark 0, and source lines not verbatim 0. The 865 notes equal the sum of each chapter's highest note number. Link: 368 Literature Cards with sources (coverage 352, lead 10, heading 5, text 1), unlinked 0. Side coordinates: 1,152. `verify.mjs`: 1,415 stations, 0 faults. Backup: `D:\zt\backups\zt.sqlite3.pre-original-cribiore2001gymnastics-20261214`.
