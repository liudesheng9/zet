# Post-Digest Model Passes Report: `gompers2005entrepreneurial`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:23 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `clean` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 14 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

Live box `D:\zt`. Every write ran under the shared batch lock (`zt-write-lock.mjs`). Scripts were run from `E:\zet\skills\zt-literature-organize\scripts`. Scratch: `D:\zt-digest\_post\gompers2005entrepreneurial`.

- Backup: the batch-wide Stage 1 backup `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (no separate backup for this paper).
- Prerequisites: tree not locked; run report `completeness.complete` true; `get_terms gompers2005entrepreneurial` shows 27 rows, 27 published, `coverage.missing` 0, 0 faults.
- Source divisions (`D:\zt-digest\gompers2005entrepreneurial\book.zh.md`): 摘要 with the untitled introduction; I. 构建数据集 (with Tables I–III); II. 分析 (opening, A with Tables IV–V, B with Table VI, C with Table VII, D with Tables VIII–IX, E with Table X); III. 结论与未来研究建议. The digest had made each heading (each section and each table) a top Card, 15 in all. The tables are floats inside their sections, so they nest under the section that discusses them.

Final top line:

```
1  摘要与引言 (rewrite: title and position line only)    1|c introduction chain · 1|d concept Model Card · 1|e–1|h findings · 1|i structure Card
2  I. 构建数据集 (rewrite)        2|a §I text · 2|b empirical Model Card (whole, unchanged) · 2|c–2|d findings · 2|e Table I (old 3) · 2|f Table II (old 4) · 2|g Table III (old 5)
3  II. 分析 (new summary Card, demote of old 6)
                                 3|a §II opening (old 6|a) · 3|b A (old 6, rewrite; Table IV old 7 = 3|b|f, Table V old 8 = 3|b|g)
                                 3|c B (old 9, rewrite; Table VI old 10 = 3|c|f) · 3|d C (old 11) · 3|e D (old 12) · 3|f E (old 13, rewrite; Table X old 14 = 3|f|d)
4  III. 结论与未来研究建议 (old 15, unchanged)
5  术语表 (Term list)
6  参考文献 (Cited list)
```

Moves: `01-all.ops` (13 items; preview complete true, refusals [], breaks 0, 10,155 Link rewrites, 182 Cards renamed; committed) and `02-table3.ops` (3 items; complete true, breaks 0; committed).

Crossers and how each was settled:
- Old top Card 6 held the §II opening (6|a) and §II.A (the Direct chain 6|a|1–6|a|5 and findings 6|b–6|d). The §II.A chain was cut from 6|a into its own Side branch of 6, and old 6 was demoted: a new §II summary took its place, 6|a stands first under it as the §II opening, and old 6 became §II.A, retitled and rewritten for §II.A only.
- Findings old 4|d and 4|e (median sales/assets and Tobin's Q of spawners, source line §I / 表 III) were filed under Table II; they moved to Table III (`2|g|b`, `2|g|c`), after its sample-definition Card.

Summary leads (`leads1.json`, `leads2.json`): demote 3 (new §II summary); rewrite 2 (§I), 3|b (§II.A), 3|c (§II.B), 3|f (§II.E). Each has the source's division name in the title, a summary written from the Cards under it, `小节索引：`, `在全书中的位置：` and the source line. Card 1 got a new title (the digest's "第 1 组" label replaced by 摘要与引言) and a corrected position line (§II now links the §II summary). §II.C (3|d), §II.D (3|e) and §III (4) have no subdivisions and were left as they were. The root index was rewritten to list the new top line with the §II subsections (one locked `zt-digest call` edit_card, body only).

Calls that could go the other way: the tables are nested as Side branches of their sections, though the source sets them as headings of the same level as the sections; Card 2|f|a|2 (a §I paragraph about the Table III comparison, filed in the Table II chain by its source position) and 2|e|a|2 (a Table II preview in the Table I chain) stay where the source text sits; the empirical Model Card `2|b` (§I–§II) stays whole under §I, where its data start; the title of D (3|e) still carries the digest label "第 12 组", and the title of the Table IV Card (3|b|f) "第 7 组", because heads without subdivisions are left alone.

Gate: `scripts/check.mjs` and `zt-check --tree gompers2005entrepreneurial` no fault; the top line follows the paper's top divisions; 术语表 then 参考文献 at the tail; no crosser left; `list_broken_links` empty. Term relink: `zt-digest term-link -Step relink -CitationKey gompers2005entrepreneurial` gave cards_changed 0, complete true, cards_refused 0; `-PlanOnly` gave cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

N/A — no formal models. `get_model` levels: `gompers2005entrepreneurial/1|d` concept, `gompers2005entrepreneurial/2|b` empirical. No Stage 2 backup was taken, because nothing was written.

Final `term-link -PlanOnly`: cards_changed 0, complete true, cards_refused 0.
