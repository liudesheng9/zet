# Post-Digest Model Passes Report: `jones2009burden`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | Stages 1–3 structural & hygiene resolved (`2\|a` empirical & `3\|a` formal clean) |
| Step 7b Stage 4a Import | `clean` | rounds=0 |
| Step 7c Stage 4b Explain | `ok` | parts=14 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 11 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 8 top cards (§§1–4 + Appendices A–B + 2 tail lists; 0 demotes, exact 440 cards), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `jones2009burden/3\|a`: 10 charts / 17 targets (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`jones2009burden`)

- **Source divisions (`book.zh.md`)**: §§1–4, 附录 A, 附录 B. 数据附录, 术语表, 参考文献.
- **Final top line**: `1` §1 引言 (`1|f` Structure Card), `2` §2 计量证据 (`2|a` intact empirical model [140 cards], `2|b` §2.2, `2|c` §2.3), `3` §3 模型 (`3|a` intact formal model [120 cards] moved from `5|a`, `3|b` §3.4, `3|c` §3.5, `3|d` §3.6 with `3|d|b`–`3|d|f`), `4` §4 讨论, `5` 附录 A, `6` 附录 B, `7` 术语表 (38), `8` 参考文献 (32).
- **Crossers settled & calls that could go the other way**: Moved spilled Appendix A footnotes `15|f` -> `5|b|6|a`; kept `2|c|j|a` (Table 4 / fn 7–8) in §2.3 per tie-goes-to-later-division; used `rewrite` on `2` and `3` to keep both whole-section models at depth 2 with exact card count parity (`440`).

## Stage 7: model illustrate (`jones2009burden/3|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\jones2009burden-3_a.mjs`
- **Head**: `jones2009burden/3|a` (知识负担模型：生产部门、创新团队、平衡增长路径与附录 A 完整证明)
- **Coverage**: 17 targets written (`3|a` with 3 `part()` subcharts + all 8 owned `设定`/`假设` cards with figures & 3-line `**直觉**` + 1 owned `均衡定义` card `3|a|a|g|c` replacing legacy unlinted chart + all 7 owned `定义` cards `3|a|a|c`, `3|a|a|d`, `3|a|a|e`, `3|a|a|g|b`, `3|a|a|h|a`, `3|a|a|h|f`, `3|a|a|h|g` with refreshed 3-line `**直觉**`).
- **Verification**: `apply.mjs --write` (`written 17, errors 0`), `verify.mjs --model jones2009burden/3|a` (`10 chart(s) in 120 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), post-Stage-7 `term-link relink` (`+11` links) & `-PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | empirical | `2\|a\|c` | 2 | 13 |
| `3\|a` | formal | `3\|a\|c` | 31 | 4 |

52 cards in all. Gate: `explain-model.mjs check` 2 models, 52 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `3|a|a|19|a`: 重述引理 1 的同一等式；等式与排除角点的理由由 jones2009burden/3|a|a|9|a 的解读卡讲清
- `3|a|a|20|a`: 重述命题 1(i)(ii) 的同一等式（圆周密度处处相等）；由 jones2009burden/3|a|a|10|a 的解读卡讲清
- `3|a|a|21|a`: 推论 1–3 的汇总重述，无新式子；由 jones2009burden/3|a|a|12|a、14|a、14|b、16|a 的解读卡逐条讲清
- `3|a|a|h|f`: 记号与加总恒等式，一看即明；它的作用见 jones2009burden/3|a|a|10|a 与 23|b 的解读卡

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|a|a|15|b`, `6|g|2`: -0.786 was read as the gap to all U.S. patents. The dummies are nested (Table B.3, note ii), so it is the gap to U.S. patents without a zip code.
- **Corrected:** `2|a|a|15|c` (not logged, same table): -0.176 is the result of all controls, not of the assignee codes alone (-0.155). The net gap of the matched patents to U.S. patents without a zip code is 0.052.
- **Corrected:** `2|a|a|9|a`: the result broke off in mid-sentence. It now gives the ranges of Table 2, notes (iv)-(v): 0.018-0.037 (6 classes), 0.007-0.051 (36 classes, smallest t 7.76), 0.005-0.039 (assignee codes, smallest t 5.38).
- **Corrected:** `2|a|a|3|j` and its line in `2|a|a|3`: 授信时滞 is now 创新时滞 (note 8).
- **Corrected:** `3|a|a|h|d`: the card called chi - beta(delta - 1/epsilon) a sum. It is now the elasticity minus the net drag (Assumption 2, Section 3.5.1).
- **Corrected:** `3|a|a|22|a|a|1`, `3|a|a|23|a|a`, `3|a|a|23|a|a|1`: the links to Corollaries 2(i), 1(i) and 2(ii) pointed to the proof of Corollary 3. They now point to `3|a|a|21|a|a|1`, `3|a|a|21|a|a` and `3|a|a|21|a|a|1`.
- **The paper's own statement, note added:** `2|a|a|11|b`: Section 2.3 says that one standard deviation adds about one person for very deep trees. With the coefficients of Table 6 this needs about 12 standard deviations in column (4) and about 7 in column (1).
- **The paper's own statement, note added:** `3|a|a|21|a`: the paper writes both parts of Corollary 3 as 'if and only if'. Team size is rounded up, so in general only the direction from depth or delta to team size holds. `3|a|a|21|a|a|2` already has such a note.
