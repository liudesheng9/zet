# Post-Digest Model Passes Report: `mascolell1995microeconomic`

- Owner: Xingtong Chen
- Generated: 2026-12-01 15:15 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `escalate` | reasons=['fold_candidates'] |
| Step 7b Stage 4 Import | `skipped_escalated` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `skipped_escalated` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "mascolell1995microeconomic", "stage": "post-triage", "route": "escalate", "reasons": ["fold_candidates"], "fold_groups": [["mascolell1995microeconomic/15|b", "mascolell1995microeconomic/258|b"]], "hygiene_heads": [], "escalated_heads": [], "faults": {}, "premises_advisory": {}, "canonical_provenance": {"model_map_option": true, "allocated_json": true}, "skipped_concept_heads": []}`
- `{"key": "mascolell1995microeconomic", "stage": "post-triage", "route": "escalate", "reasons": ["fold_candidates"], "fold_groups": [["mascolell1995microeconomic/15|b", "mascolell1995microeconomic/258|b"]], "hygiene_heads": [], "escalated_heads": [], "faults": {}, "premises_advisory": {}, "canonical_provenance": {"model_map_option": true, "allocated_json": true}, "skipped_concept_heads": []}`

The addresses above are from before the Stage 1 organize of 2026-12-01. After it, `15|b` (古典偏好、效用最大化与支出对偶模型) is `3|d|b|b` and `258|b` (数学附录：约束最优化、包络定理与线性规划对偶) is `8|k|b`.

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-01

Run on the live box (`D:\zt`) on the owner's request (`/zt-post-digest`, organize only: "reorganize based on the book's natural structure, natural structure of the idea"). Stage 2 (`zt-model-illustrate`) was not run. The tree was not locked. The digest run report has `complete: false` only because of two figures that the source leaves unlabeled (`quality_reason: content_gaps`); every other layer is done. Backup: `D:\zt\backups\zt-before-mascolell1995microeconomic-organize.sqlite3` (`zt-digest backup`, integrity ok).

### Shape

The digest left 264 group Cards on the top line, one per digest group, and ended with the Term list (`/265`) and the Cited list (`/266`). The tree now follows the book's own division at four levels: Part → chapter → section → subsection.

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 出版信息与目录 | 4 |
| `/2` | 前言 | 7 |
| `/3` | 第一部分 个体决策 (第 1–6 章) | 784 |
| `/4` | 第二部分 博弈论 (第 7–9 章) | 324 |
| `/5` | 第三部分 市场均衡与市场失灵 (第 10–14 章) | 894 |
| `/6` | 第四部分 一般均衡 (第 15–20 章) | 1,130 |
| `/7` | 第五部分 福利经济学与激励 (第 21–23 章) | 491 |
| `/8` | 数学附录 (M.A–M.N) | 190 |
| `/9` | 术语表 | 1,278 |
| `/10` | 参考文献 | 381 |

Parts are top Cards because each MWG Part has an introduction of its own (the digest groups 第一–第五部分导言), and the Parts are the book's main division of ideas. This differs from earlier books, where the Parts yielded to the chapters, and the call could go the other way. Each chapter is a Side branch of its Part, each section of its chapter, and each subsection of its section. A chapter appendix stays with its chapter as its last section. The root index lists the Parts as `##` headings with their 23 chapters, then the appendix, the Term list and the Cited list.

### Crossers settled

- 1.A/1.B, 2.A–2.D, 7.A/7.B, 15.A/15.B, 18.A/18.B, 19.A/19.B, 22.A/22.B: the X.A card moved out of the X.B chain and became the chapter's first section. Group 2.A–2.D was split into 2.A, 2.B, 2.C and 2.D.
- Group 3.H + 3.I: the 3.I chain (12 Cards) and its model `价格变动的货币度量福利与无谓损失模型` became section 3.I (`3|d|i`), and 3.H keeps its own Cards. The first move took only the chain's first Card, so a second move reattached the other 11.
- Part Five intro + 21.A: the 21.A card became chapter 21's head. 数学附录 intro + M.A: M.A became the appendix's first section.
- Single cards filed in the next section went back to their own section: §1.C note 5, §11.C note 11, §14.C note 22, §17.G note 57, the §21.D multidimensional-median card, §23.F note 54, and figure 15.B.14.
- Model Cards stayed whole, filed under the group where they start (65 models).

### Summary leads

84 divisions with subdivisions got a summary lead (title `<source name>：<main claim>`, one or two paragraphs, `小节索引：`, `在全书中的位置：`, `来源：`). The text was drafted by five subagents from the subdivision heads and written by `leads.mjs`:

- **demote (78):** 23 chapters and 55 sections or subsections got a new summary Card. The old head became its first subdivision and was retitled.
- **rewrite (6):** the five Part heads and the 数学附录 head.

Seven old heads that had described moved material got corrected bodies. Twelve "上接" Links that `leads.mjs` resolved to a chapter summary were pointed back at the X.A section they named. Twelve titles lost their `第 N 组：` prefix, and ten unlabeled section heads got their source label (1.A, 2.A, 2.C, 2.D, 3.I, 7.A, 15.A, 18.A, 19.A, 22.A). The tree grew from 5,406 to 5,484 Cards (+78 summary Cards).

### Method note

A batch renames at most 2,000 Cards, so the Term and Cited lists were parked under `/1` while the moves ran. Then each division was built from the tail, parked, and returned with `after`. Both lists went back to the tail as the last two top Cards (owner rule: they always sit at the tail). Moving the Term list rewrites 57,969 Term links, which takes longer than the 240 s limit of `zt-digest call`, so that move went through the `zt` MCP `apply_batch` directly.

### Gates

- `zt-check --tree mascolell1995microeconomic`: no fault; the top line ends 术语表 then 参考文献.
- `check.mjs`: no fault.
- `list_broken_links`: empty.
- `term-relink.ps1`: 30 Cards, 96 links added, 0 refused. `term-link -Step relink -PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.

### Stage 2

Not run (the owner asked for organize only). The formal Model Cards now sit on final addresses for `zt-model-illustrate`.
