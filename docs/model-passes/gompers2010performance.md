# Post-Digest Model Passes Report: `gompers2010performance`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `clean` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 12 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

- Backup (batch-wide, taken before Stage 1): `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3`.
- Prerequisites: run report `completeness.complete: true`; `get_terms` coverage `missing = 0` (19 rows, 19 heads); tree unlocked.
- Source divisions (English headings of the bilingual Markdown; the Chinese headings set 3.3 and 3.4 at level 1, the numbering makes them subsections of 3): front matter (article information, abstract), 1. Introduction, 2. Data, 3. Findings (3.1 Success, 3.2 Identifying skill, 3.3 An alternative explanation: entrepreneurial wealth, 3.4 Valuation), 4. Conclusions, References.
- Top line now: `1` 摘要 (front matter, with the article information) → `2` 1. 引言 → `3` 2. 数据 → `4` 3. 研究发现 → `5` 4. 结论 → `6` 术语表 → `7` 参考文献.
- Crossers and how each was settled:
  - Old `1|c` (abstract, at the head of the §1 Direct chain): moved before the introduction as its own top Card `1`; the §1 chain closed up under `2`.
  - Old `3|a` chain (§3.1 cards `3|a`–`3|a|4`, then §3.2 cards `3|a|5`–`3|a|7`): the §3.2 run moved out as its own Side branch `4|b` (3.2); `4|a` keeps §3.1. The §3.1 Finding Cards (old `3|c`–`3|g`) moved under the 3.1 head as `4|a|a`–`4|a|e`.
  - Old top Card `4` (§3.3) became Side branch `4|c` of 3. 研究发现.
  - Old top Card `5` (§3.4 + §4): the head (mostly §3.4) became Side branch `4|d`; the §4 Card (old `5|a|3`) became the top Card `5` (4. 结论).
  - Side order under `4`: 3.1 `4|a`, 3.2 `4|b`, 3.3 `4|c`, 3.4 `4|d`, then the empirical Model Card `4|e` (whole unit, spans s01–s06, left in §3 where its tests are; model structure untouched).
- Summary leads written (`leads.mjs`, rewrite mode): `4` (3. 研究发现: whole-section summary with 小节索引 to 3.1–3.4 and position Links) and `4|d` (3.4. 估值: the §4 material removed, card list kept). Single-Card corrections made false by the moves: `2` (introduction no longer claims the abstract; position line names the abstract), `4|c` (position line now points to 3.1/3.2, not the §3 summary), and the root index (new top line, five groups).
- Gate: `scripts/check.mjs` → `no fault`; top line as above with the Term list then the Cited list last; no crosser left; `list_broken_links` (agent) empty.
- Relink: `zt-digest term-link -Step relink` → cards_changed 0 (leads.mjs had linked the Terms in the new text); `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.
- Judgement calls: Table 10 (`4|c|a|a`) stays in 3.3, because its source line says the table is printed in §3.3; its analysis is in 3.4 and `4|d` lists it. The structure Card `2|e` still lists 3.3 and 3.4 as separate 论证 lines (Links followed the moves; not rewritten).

## Post-digest Stage 2: illustrate (2026-11-29)

N/A — no formal models. The book has two Model Cards: `2|d` (level `concept`) and `4|e` (level `empirical`). No backup taken for Stage 2.

Final `term-link -PlanOnly`: cards_changed 0, complete true, cards_refused 0.
