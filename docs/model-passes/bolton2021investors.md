# Post-Digest Model Passes Report: `bolton2021investors`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=487, same_true=22, synced_terms=0 / 35 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ25\bolton2021investors\`.

**Source divisions** (`book.zh.md`): 文章信息; 摘要; 1. 引言; 2. 数据与样本 (preamble, 2.1–2.4); 3. 实证结果 (preamble, 3.1–3.7; Table 10 printed inside §3.4); 4. 结论. No appendix in the source file (the §3.7 tables are in an online appendix); the reference list is not in `book.zh.md`.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 1. 引言 (文章信息与摘要 `1|c` with the §1 chain `1|c|1..1|c|10`; concept Model Card `1|d`; structure Card `1|e`) | 20 |
| 2 | 2. 数据与样本 (preamble `2|a`; §2.1 `2|b` with empirical Model Card `2|b|a`; §2.2 `2|c`; §2.3 `2|d`; §2.4 `2|e`) | 111 |
| 3 | 3. 实证结果 (preamble `3|a`; §3.1 `3|b`; §3.2 `3|c` with Model Card `3|c|b`; §3.3 `3|d` with Model Card `3|d|a`; §3.4 `3|e` with Model Card `3|e|b`; §3.5 `3|f`; §3.6 `3|g` with Model Card `3|g|b`; §3.7 `3|h`) | 333 |
| 4 | 4. 结论 | 1 |
| 5 | 术语表 | 99 |
| 6 | 参考文献 | 22 |

587 Cards before, 587 after: no new Card, no demote.

**Crossers and how they were settled.**
- Group 2 (§2 + §2.1) stayed the §2 Card; its one chain was cut into the preamble `2|a` and the §2.1 branch `2|b..2|b|8`. The measurement Model Card stands beside the §2.1 head (`2|b|a`).
- Group 3 (§2.2–§2.4) went under §2: its lead became the §2.2 head `2|c` (rewritten) with the §2.2 chain; the §2.3 chain (`2|d`) and the §2.4 chain (`2|e`) became their own branches of §2. Figure 2 and Table 4 (printed in §2.2, discussed in §2.1) now stand beside the 图1/表4 note `2|b|6`; Tables 5–6 beside `2|b|7`; Figure 3 (printed in §2.4, discussed in §2.1) beside `2|b|8`.
- Group 4 (§3 preamble, §3.1, §3.2) stayed the §3 Card; its chain was cut into `3|a`, §3.1 `3|b` and §3.2 `3|c`; the cross-section Model Card stands beside the §3.2 head (`3|c|b`).
- Group 5 (§3.3 + §3.4) went under §3: the §3.3 chain (with Table 10 and the time-series Model Card) became `3|d`; the old lead became the §3.4 head `3|e` (rewritten) with the §3.4 chain and the divestment Model Card. Figure 7 (printed in §3.2) and Table 11 (printed in §3.5, group 6) are discussed in §3.4: both now stand beside the total-ownership note `3|e|a|2`.
- Group 6 (§3.5 + §3.6) went under §3: the §3.5 chain became `3|f`; the old lead became the §3.6 head `3|g` (rewritten) with the §3.6 chain, the Paris-Agreement event and the DiD Model Card.
- Group 7 (§3.7 + §4) went under §3 as the §3.7 head `3|h` (rewritten); the conclusion note (old `7|a|7`) became the top Card `4`, retitled `4. 结论：…`.
- Every Finding (appended at group ends) now stands beside the note that reports it (42 Findings). Their `来源` lines named old group Cards; they now read `来源：[[bolton2021investors]] §x` (42 Cards).

**Leads written** (all `rewrite`): `1`, `2`, `3` and the subsection heads `2|c` (§2.2), `3|e` (§3.4), `3|g` (§3.6), `3|h` (§3.7) taken over from old group leads; the root index and the structure Card `1|e` rewritten to the new top line. Title only: `4`. Other subsection heads keep their note titles.

**Corrections.** The Table 11 note `3|e|a|2|a` said the table "对应上一节"; it now says it is printed in §3.5 and belongs to §3.4. No Card contradicts the source (checked 3481/3421 firms, AR(1) 0.977, correlation 0.60, LOGSIZE 9.64 vs 8.22, 2,697,225 → 1,922,550, 1.14%, 0.043/0.164/0.177, 13 bp, 0.127 → 0.205, 0.640/0.643, 10.705, −0.007, 1.3 percentage points against `book.zh.md`). One draft sentence of the §3 lead misstated the book-to-market sign and was fixed before the write.

**Gates**: `check.mjs`: top line only, no fault; `zt-check --tree bolton2021investors`: no fault (one earlier run reported "changing read view" while a sibling wrote; the rerun was clean); `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2027-01-01).** The 另见 Links of the Cited list now point at the division Card that holds the cited passage (map: `D:/zt-digest/_post/econ25/cited/bolton2021investors/map.json`, 19 entries; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 6921, not `book.zh.md`). 56 place lines: 8 retargeted (4 Cited Cards), 48 kept (already on the right Card: 40 §1 lines on `1`, 8 on `3|e`/`3|h`), 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: no place line without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `1|d` concept, `2|b|a` empirical, `3|c|b` empirical, `3|d|a` empirical, `3|e|b` empirical, `3|g|b` empirical; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key bolton2021investors` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|b\|a` | empirical | `2\|b\|a\|e` | 1 | 4 |
| `3\|c\|b` | empirical | `3\|c\|b\|d` | 1 | 5 |
| `3\|d\|a` | empirical | `3\|d\|a\|e` | 1 | 4 |
| `3\|e\|b` | empirical | `3\|e\|b\|d` | 1 | 5 |
| `3\|g\|b` | empirical | `3\|g\|b\|f` | 1 | 5 |

35 cards in all. Gate: `explain-model.mjs check` 6 models, 35 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|b|a`: in the main-estimate table the row for `2|b|a|a|3|g` (0.190) named the column "未命名表 s02-3 SCOPE 1 INT"; it now names "表 3 Panel B (6) ΔSCOPE 3" (column 7 is SCOPE 1 INT with 0.945). The rows for `2|b|a|a|3|b` and `2|b|a|a|3|g` also said the standard-error type is not stated; Table 3's note states standard errors clustered by firm and year, and the rows now say so.
- **Left as it is:** `3|d|a|a|6|j` (notgiven list): this is a test card about the Newey-West lag of Table 10, not an estimate card; Table 10's note states standard errors with 12-lag Newey-West, and the card says so correctly.
- **Left as it is:** Table 8 stars: Table 8 Panel A column 1 prints 0.043** (0.023), ratio 1.87, below the 5% critical value (recomputed). The source card `3|c|b|a|4|i` already attributes the stars to the table and states the check, so no further note is needed.
- **Left as it is:** the "10%–20%" text (Section 3.3 on Table 10 Panel A): recomputed reductions are 8.6% (scope 1, 0.058 to 0.053), 17.6% (scope 2, 0.085 to 0.070) and 36.9% (scope 3, 0.103 to 0.065). The source cards of `3|d|a` already attribute the 10%–20% to the text and state the discrepancy.
- **Corrected:** sweep of "原书未写明类型": 21 rows of the main-estimate tables of the Model Cards `2|b|a` (3 rows, Table 7), `3|c|b` (5, Table 8), `3|d|a` (5, Table 10), `3|e|b` (4, Tables 11 and 13) and `3|g|b` (4, Table 15) said the standard-error type is not stated. Each table note states it, and the rows now say: standard errors clustered by firm and year (Tables 7, 8), Newey-West standard errors with 12 lags (Table 10), clustered by industry and year (Tables 11, 13), clustered by firm and year-month (Table 15). The estimate cards themselves already gave the right type and star levels; no card of the tree says "表注未说明显著性水平".
