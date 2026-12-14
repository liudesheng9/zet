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

The digest had cut most chapters across two or three group Cards, and several groups held the end of one chapter with the start of the next. `ops2.txt` moved every section under its chapter (577 Cards renamed) and put the structure Card after the conclusion. 13 summary leads (all rewrites): the chapter Cards `/2`–`/9` and the section heads `2|e`, `4|e`, `6|f`, `7|g`, `8|g`. The root index and `/11` were rewritten. 18 Cards had a wrong 来源 label and were corrected: the three letter sections (`4|f`, `4|g`, `4|h` and their chains) now name their own sections, and six labels named a neighbouring section. `check.mjs`: no fault. `term-relink`: 0 changes.

**No Cited list.** The digest's Cited stage found no bibliography heading (`cited/plan.json`: heading empty, 0 rows), so the tree has no Cited list. The book has a bibliography. Filling it needs a run of the Cited stage with the heading given.

## Source check and normalization

The audit compared the bilingual Markdown (file 4668) with the PDF (file 4634). It found 4 duplicated runs, 6 faults in note marks and notes, 5 missing or merged headings, 1 wrong heading, 33 heading pairs at the wrong level, 13 paragraphs cut at page breaks, 1 wrong English word, 50 lines with italics set as TeX math, and 1 wrong era in the Chinese (chapter 2, note 85). 273 line edits fixed them. The English and Chinese lines of chapter 3's note 54 were then made identical. No Literature Card repeated the wrong era: every 公元前4世纪 in the tree is a correct date. Backup and audit: `D:\zt\backups\source-normalize-20261214\`. The file was relinked with a normalization note; new SHA-256 `8df98c4f5c557decff9f8bdafa0d8c60a8e1e2eb86d476a6a351605f248aaf41`.

## Original-text subtree (`zt-original-text-subtree`)

`cribiore2001gymnastics~1`: 1,414 Cards (2 Parts, 8 chapters, 53 sections, 432 paragraphs, 865 notes, 24 figures, 24 lists). There are 22 of 22 images, 39 page splits joined, unplaced 0, notes whose host shows no mark 0, and source lines not verbatim 0. The 865 notes equal the sum of each chapter's highest note number. Link: 368 Literature Cards with sources (coverage 352, lead 10, heading 5, text 1), unlinked 0. Side coordinates: 1,152. `verify.mjs`: 1,415 stations, 0 faults. Backup: `D:\zt\backups\zt.sqlite3.pre-original-cribiore2001gymnastics-20261214`.
