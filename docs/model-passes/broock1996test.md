# Post-Digest Model Passes Report: `broock1996test`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 10 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3`. Scratch: `D:\zt-digest\_post\econ25\broock1996test\`.

**Source divisions** (`book.zh.md`): cover and 摘要; §1 引言; §2 独立性检验 (2.1 定义与记号, 2.2 相关积分, 2.3 相关积分的渐近分布); §3 诊断检验 (3.1 数据生成过程, 3.2 基本定理); §4 应用; §5 检验水平与功效实验 (Tables I–V inside the text, no subsections); §6 总结与结论; §7 证明. No appendix.

**Final top line** (Cards per branch): 1 §1 引言（含摘要）(12) · 2 §2 独立性检验 (52, with the formal model `2|b`) · 3 §3 诊断检验 (15, new head) · 4 §4 应用 (8) · 5 §5 检验水平与功效实验 (87, with the formal model `5|c` and the simulation model `5|d`) · 6 §6 总结与结论 (9) · 7 §7 证明 (12) · 8 术语表 (96) · 9 参考文献 (76). 367 Cards before, 368 after: one new section head (§3), made as a Side branch of `2` and moved onto the top line before the old `3`.

**Crossers.** Group 1 (cover, 摘要, §1, §2.1, BDS model): §2.1 chain and the model moved to §2 (`2|a`, `2|b`). Group 2 (§2.2, §2.3, §3.1, §3.2): head leads §2; its chain split into §2.2 `2|c`, §2.3 `2|d`, and §3.1 `3|a`, §3.2 `3|b` under the new §3 head. Group 3 (§4, first half of §5, two models, eight Findings): head leads §4 (now `4`) and keeps the §4 chain; the §5 notes (Table I, the comparison tests, the alternatives, Table II), both models and the Findings moved to §5. Group 4 (rest of §5, Tables III–V): head leads §5 (now `5`); its chain now continues the §5 chain after the Table II note (`5|b|6`–`5|b|10`). Groups 5 and 6 are §6 and §7 alone. Findings stand beside their table notes: Table I `5|b` (3), Table II `5|b|5` (5), Tables III–V `5|b|7`–`5|b|9` (1 each).

**Models after the move** (not edited): `2|b` formal (45 Cards, was `1|d`), `5|c` formal (16 Cards, was `3|b`), `5|d` empirical/simulation (48 Cards, was `3|c`).

**Leads** (all `rewrite`; no demote): root index (through `edit_card`), structure Card `1|e`, heads `1`–`7` (the new §3 head written at creation and rewritten with its index); 小节索引 in §2 and §3. Eleven Finding source lines `来源：[[broock1996test/3]] §5` / `[[broock1996test/4]] §5` now read `来源：[[broock1996test]] §5`. Two sentences made false by the move were corrected: `5|b|5` "（见第 4 组）" now links `5|b|6`, and `5|b|6` "承接第 3 组末尾" now links `5|b|5`. No Card contradicted the source (Table I and II figures checked).

**Gates.** `check.mjs`: top line as above, "367 Cards before, 368 now", no fault. `zt-check --tree broock1996test`: no fault. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** Line numbers match the bilingual source of `cited/plan.json` (2,059 lines), not `book.zh.md`. Map at subsection level, finer in §5 (Table I, Tsay test, Engle test, alternatives, Table II, Table II continuation) and §6 (the four questions, footnotes 21–22, conclusion); footnote 20 to `4|a|1|a`. Retargeted 230 `另见` Links in 67 Cards, kept 0, already right 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3`. Skill: `zt-model-illustrate` (chart kit, SVG only). Every render went through `renderrun.mjs`, every write through `lockrun.mjs`.

**Heads and modules.** `broock1996test/2|b` (formal, 45 Cards): `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\broock1996test-2_b.mjs`. `broock1996test/5|c` (formal, 16 Cards): `modules\broock1996test-5_c.mjs`. Both are econometric models (a test statistic and a Monte Carlo design), so the Model Card figure takes the three parts as the order of the test, the causal structure, and a formal axis chart.

**Figures (8).** `2|b`: Model Card (order from the invertible model (1.1) to the BDS statistic (2.14) and the residual results; causal structure of errors, parameter estimation and dependence; plot of the asymptotic sd V_m of √n T_{m,n} for m = 2, 3, 4 against the bandwidth ε, computed from (2.6) and (2.11) with IID standard normal errors as a drawing assumption, vertical line at ε = σ/2), `|a` (invertible model and residuals, the m-history), `|a|c` (single-lag model (3.1)–(3.3) and the applied residual (4.2)), `|a|c|a` (Taylor split (3.7)–(3.8) and what (3.4)–(3.6) restrict), `|a|c|b` ((A1)–(A9) in three groups, even kernel φ 示意). `5|c`: Model Card (order of the power experiment; mechanisms of the five alternatives, the three statistics and the simulated critical values; bar charts of Table II, n = 250 and the lower panel read as n = 500 per the boundary card, with the full seven-column table), `|a` (the comparison framework), `|a|d` (table of the five alternatives and the TAR conditional mean drawn from its own equation).

**直觉.** 0 new: the digest's 直觉 sections on every 设定/假设/定义 Card were read, found right and complete, and kept.

**Gates.** `zt-check --model … --charts`: `2|b` 5 charts in 45 Cards, `5|c` 3 charts in 16 Cards; 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `zt-check --model … --skip-shared`: faults 0 on both. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark, on both. `qa-box.mjs --key broock1996test`: 0/8 charts faulty. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" on both. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 17 | 1 |
| `5\|c` | formal | `5\|c\|c` | 3 | 3 |
| `5\|d` | empirical | `5\|d\|d` | 1 | 4 |

32 cards in all. Gate: `explain-model.mjs check` 3 models, 32 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `2|b|a|1|b|b` and `2|b|a|1|c|a|2` (stale list, '第 5 章'): both cite Serfling (1980), Chapter 5, a chapter of a book, not of the model.
