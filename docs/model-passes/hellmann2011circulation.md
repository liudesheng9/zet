# Post-Digest Model Passes Report: `hellmann2011circulation`

- Owner: Xingtong Chen
- Generated: 2026-11-28 14:59 UTC
- Updated (Stages 6B + 7): 2026-11-28

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `ok` | zero_move_hygiene resolved (`hellmann2011circulation/2|a` clean) |
| Step 7b Stage 4a Import | `ok` | rounds=0 |
| Step 7c Stage 4b Explain | `skipped` | parts=0 |
| Step 7d Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Stage 6B Creative `zt-literature-organize` | `ok` | 8 top cards (5 sections + Appendix + 2 tail lists; +1 `demote` lead for Appendix, `191 -> 192`), `zt-check --tree` = `no fault`, `term-link -PlanOnly` = 0 |
| Stage 7 Formal `zt-model-illustrate` | `ok` | `hellmann2011circulation/2|a`: 11/11 charts (`verify.mjs` 0 lint / 0 render faults, `--charts` `ok: true`, `--stage final` pass) |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S6`)

- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Stage 6: literature organize (`hellmann2011circulation`)

### Source divisions (`book.zh.md`)
- `摘要` + `# 1. 引言`
- `# 2. 模型`（`2.1`–`2.3`）、`# 3. 共存均衡`（`3.1`–`3.2`）、`# 4. 讨论`、`# 5. 结论`、`# 附录`（命题 1–4 数学证明）、尾表（`术语表`、`参考文献`）

### Final top line
1. `hellmann2011circulation/1` — `1. 引言`（`1|a` 摘要、`1|b..1|b|6` §1、`1|c` 结构卡）
2. `hellmann2011circulation/2` — `2. 模型`（`2|a` 完整形式模型卡保持不动）
3. `hellmann2011circulation/3` — `3. 共存均衡`（`3|b..3|b|3` §3.1、`3|d..3|d|3` §3.2）
4. `hellmann2011circulation/4` — `4. 讨论`（`4|a..4|a|10`）
5. `hellmann2011circulation/5` — `5. 结论`（`5|a..5|a|1`）
6. `hellmann2011circulation/6` — `附录：四个核心命题的完整数学证明`（`demote` 新建汇总引卡；`6|a`–`6|d` 对应命题 1–4 证明）
7. `hellmann2011circulation/7` — `术语表`（32 卡）
8. `hellmann2011circulation/8` — `参考文献`（54 卡）

### Crossers settled & calls that could go the other way
- Split `5` (`§5` + `附录`) so the Appendix sits on top card `6` with 4 side branches (`6|a`–`6|d`) via `demote`; split `3|c` (`§3.1` + `§3.2`) into clean `§3.1` (`3|b..3|b|3`) and `§3.2` (`3|d..3|d|3`); separated `摘要` (`1|a`) from `§1` (`1|b..1|b|6`).
- Calls that could go the other way: `摘要` could stay chained onto `1|a` with `§1`; `2|a` (`§2.1–§3.2`) stays whole at `2` where it opens.

## Stage 7: model illustrate (`hellmann2011circulation/2|a`)

- **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\hellmann2011circulation-2_a.mjs`
- **Head**: `hellmann2011circulation/2|a`（《企业与市场创意流通动态模型：局部声誉保护产生，市场加速完善》）
- **Coverage**: 11 targets written (`2|a` with 3 `part()` subcharts + all 10 owned `设定`/`假设` cards `2|a|a`, `2|a|a|b`, `2|a|a|b|a`, `2|a|a|b|b`, `2|a|a|c`, `2|a|a|d`, `2|a|a|d|a`, `2|a|a|e`, `2|a|a|h`, `2|a|a|h|a` each with figure + 3-line `**直觉**`; 0 chapter `定义` parts).
- **Verification**: `apply.mjs --write` (`written 11, errors 0`), `verify.mjs --model hellmann2011circulation/2|a` (`11 chart(s) in 51 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`), `zt-check --charts` (`ok: true`), `zt-check --stage final` (`pass`), post-Stage-7 `term-link relink` (`+6` links) & `-PlanOnly` (`cards_changed: 0`).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 12 | 3 |

16 cards in all. Gate: `explain-model.mjs check` 1 models, 16 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `2|a|a|h`: only employees who have just finished match Q leave, a share f_G(1-phi)^Q. The paper writes f_I, which is too large for Q > 1. This changes only the constant Phi.
- **The paper's own statement, note added:** `2|a|a|4|b`, `2|a|a|4|b|a|1`: Proposition 4(iii) rests on the paper's U-tilde, which drops a term. The exact recursion divides it by 1 + phi-tilde, and the sign can reverse: -1.2 against +45.8 for phi = .6, delta = .9, Q = 3, q = 10. Part (ii) keeps its sign.
