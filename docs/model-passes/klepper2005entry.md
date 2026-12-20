# Post-Digest Model Passes Report: `klepper2005entry`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:23 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 8 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

- Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch backup taken before Stage 1 for all 17 IOF papers).
- Prerequisites: run report `complete:true`; `get_terms klepper2005entry` coverage missing 0 (27 rows, 27 heads, 0 faults); tree unlocked.
- Source divisions (English headings of the bilingual source, scholar file 2902): front matter (title, authors, abstract), §1 Introduction, §2 Prior Work on Spinoffs, §3 Theory (§3.1 Model, §3.2 Testable Hypotheses), §4 Overview of the Laser Industry and the Spinoff Process, §5 Statistical Analysis, §6 Discussion, Acknowledgments, References. The paper's top division is its numbered sections.
- Top line after the pass: `1` 引言 (with the abstract), `2` 既有研究, `3` 理论, `4` 激光产业与衍生企业形成过程概述, `5` 统计分析, `6` 讨论, `7` 术语表, `8` 参考文献. The Term list and then the Cited list stay at the tail. The acknowledgments have no Card (the digest source ends before 致谢).
- Crosser: top Card `4` held §3.2 (its first Side branch `4|a`, the testable-hypotheses Card) and all of §4 (the Direct chain under `4|a` and Finding Cards `4|b`–`4|f`). Settled: the §3.2 Card moved into division 3 as its last Side branch (`3|d`); the §4 chain closed up under `4` (old `4|a|1`..`4|a|9` are now `4|a`..`4|a|8`, Table 1 and its Event Cards now `4|a|6|a`..). Top Card `4` stays the head of §4.
- Division 3 now nests its own subdivisions as Side branches of `3`: `3|a` the §3 preamble (modelling motive), `3|b` the head of §3.1 (old `3|a|1`, with its Direct chain `3|b|1`..`3|b|5`), `3|c` the formal Model Card (old `3|b`, moved whole with all its parts), `3|d` §3.2.
- Summary leads (rewrite): `3` now summarizes all of §3 (title, question and path through §3.1 and §3.2, 小节索引 with three entries, 在全书中的位置, 来源 §3); `4` was rewritten to cover §4 only, because its old text described §3.2 as well. No lead needed a demote. Leads of `1`, `2`, `5`, `6` have no subdivisions and were left as they are.
- Sentences a move made false: the root index lines for groups 3 and 4 and the structure Card `1|d` lines for `3` and `4` were corrected (one locked `zt-digest call`).
- Gate: `scripts/check.mjs` no fault; `list_broken_links` empty; `term-link -Step relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.
- Judgement calls: the formal Model Card `3|c` is a Side branch of `3` after the §3.1 text chain, not nested under the §3.1 head `3|b`. The title of top Card `5` still reads 「第 5 组：…」 (a digest group label, not the source's 「5. 统计分析」); it was left because the lead has no subdivisions and no move made it false.

## Post-digest Stage 2: illustrate (2026-11-29)

- Backup: `D:\zt\backups\zt-before-klepper2005entry-illustrate-2026-11-29.sqlite3` (`zt-digest backup`, integrity ok).
- Model levels: `klepper2005entry/3|c` formal (the only formal head); `klepper2005entry/5|b` empirical (no Stage 2).
- `3|c` illustrated with module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\klepper2005entry-3_c.mjs`: the Model Card figure in three parts (一 · 博弈与时序, 二 · 因果结构, 三 · 模型研究的变化) and one figure each in the setting cards `3|c|a` (product space and threshold α), `3|c|a|b` (learning lowers the in-region threshold to α*, with the α* range on a number line), `3|c|a|b|a` (who can know the variant, independent identification p_f and p_e, region boundary) and `3|c|a|b|b` (move order and the non-contractible threat). The digest's **直觉** sections were complete and are kept unchanged. The criterion card `3|c|a|c` has no figure (optional).
- Gate: `zt-check --model klepper2005entry/3|c --charts`: 5 charts in 24 cards, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model klepper2005entry/3|c`: 0 lint faults, 0 render failures, light and dark PNGs (whole figures and each part) inspected. `check-settings` unchanged from before the write (settings all in the setting part; the same two advice lines), `check-model --stage final` pass, `check-network` clean, `check-premises` none used before their card, `zt-check --model --skip-shared` faults 0. A rerun of `apply.mjs` prints `same` for all 5 Cards.

## Final term-link convergence (2026-11-29)

- `zt-digest term-link -Step relink -CitationKey klepper2005entry -PlanOnly`: cards_changed 0, complete true, cards_refused 0. `list_broken_links` empty.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|c` | formal | `3\|c\|c` | 0 | 8 |
| `5\|b` | empirical | `5\|b\|c` | 2 | 6 |

18 cards in all. Gate: `explain-model.mjs check` 2 models, 18 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `5|b|a|5|d`, `5|c`: the paper says "12 times higher" and "1.1 greater still" for each year. The odds become about 12 times as large (e^2.484), and each year multiplies them by about 1.15 (e^0.139).
- **The paper's own statement, note added:** `5|b|a|5|g`, `5|j`: Table 2 marks 4.382 (1.718) at 1%. The ratio is 2.55 (p about 0.011), so it reaches 5% only.
