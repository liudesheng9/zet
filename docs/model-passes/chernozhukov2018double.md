# Post-Digest Model Passes Report: `chernozhukov2018double`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=26, same_true=0, synced_terms=0 / 21 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\chernozhukov2018double\`.

**Source divisions** (`book.zh.md`): 摘要 and §1 引言与动机 (研究动机, 文献综述); §2 Neyman 正交得分／矩函数的构造 (2.1; 2.2 with 2.2.1–2.2.5); §3 DML (3.1–3.4); §4 部分线性模型中的推断 (4.1, 4.2); §5 交互模型中处理效应的推断 (5.1, 5.2); §6 实证算例 (导言, 6.1–6.4); 附录：结果证明; 支持信息 (two lines: replication files online).

**Final top line** (Cards per branch): 1 §1 (16) · 2 §2 (52) · 3 §3 (55) · 4 §4 (35) · 5 §5 (33) · 6 §6 (125) · 7 附录 (12) · 8 术语表 (145) · 9 参考文献 (92). 565 Cards before, 566 after: one new summary Card (the §2.2 demote).

**Crossers.** Group 1 (摘要–§1) stayed; its chain split into 摘要, 研究动机, 文献综述. Group 2 (§2) stayed; the §2.2 chain became the 2.2.1 note with 2.2.2–2.2.5 beside it, then a demote gave §2.2 its summary. Group 3 (§3.1–§3.3) stayed as the §3 lead; its chain split into 3.1–3.3; §3.4 came from group 4. Group 4 (§3.4–§4.2): its head became the §4 lead; §3.4 moved to §3; 4.1 and 4.2 split. Group 5 (§5–§6.1): its head stayed the §5 lead with 5.1 and 5.2; the §6 preamble, §6.1 and the bonus-experiment Model Card moved to §6. Group 6 (§6.2–§6.3) became the §6 lead; seven Findings sit beside the table notes they confirm. Group 7 (§6.4–附录): its head became the 附录 head; the §6.4 note moved to §6. 支持信息 got no top Card: its one sentence lives in the last proof note `7|b|10`, and the 附录 lead says so (a call that could go the other way).

**Models after the move:** `2|c` formal (orthogonal scores; level 2, Side branch of the §2 lead), `3|b` formal (DML1/DML2 framework; level 2, after §3.1), `4|b` formal (PLR and PLIV; level 2, after §4.1), `5|c` formal (ATE, ATTE, LATE; level 2, after §5.2), `6|c` empirical (bonus experiment; level 2, after §6.1), `6|e` empirical (401(k); level 2, after §6.2), `6|g` empirical (institutions; level 2, after §6.3). No model Card edited.

**Leads**: `demote` §2.2 (new summary `2|b`, old 2.2.1 head now `2|b|a` with its remarks); `rewrite` root index, structure Card `1|d`, heads `1`–`7`. No source contradictions found.

**Gates.** `check.mjs`: top line as above, "565 Cards before, 566 now" (the demote). `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json` (its references stand before the appendix). Retargeted 310 `另见` Links in 91 Cards, kept 0, without a line number 1 (`9|au`, a prose sentence "另见该文献…", not a place line; kept). No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Heads (after Stage 1): `2|c`, `3|b`, `4|b`, `5|c`, all formal econometric models (no game: each Model Card figure is order of estimation, causal/selection structure, and a formal axis chart computed from the model's own formulas).

**Modules** (`C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`): `chernozhukov2018double-2_c.mjs`, `-3_b.mjs`, `-4_b.mjs`, `-5_c.mjs`.

**Figures: 18.** `2|c` 2 (Model Card; setting `|a`). `3|b` 6 (Model Card; `|a`, `|a|e`, `|a|e|a`, `|a|f`, `|a|f|a`). `4|b` 5 (Model Card; `|a`, `|a|b`, `|a|d`, `|a|b|a`). `5|c` 5 (Model Card; `|a`, `|a|b`, `|a|d`, `|a|b|a`). Axis charts: `2|c` expected PLR score along the convex path (original against orthogonal score, slider); `3|b` $\sqrt N\varepsilon_N^2=N^{1/2-2\varphi}$ on log axes (slider $\varphi$, boundary 1/4) with the (3.8)/(3.9) number line; `4|b` naive $b$ against DML $b^*$ order on log axes (sliders $\varphi_g,\varphi_m$, start 1/3 as in the card's check) and the remark 4.3 sparsity regions; `5|c` the score (5.3) weight variance $1/(m_0(1-m_0))$ with the overlap bound (slider $\varepsilon$). No digest chart existed before.

**直觉: 18 setting/定义 cards carry a full 直觉.** 13 digest sections kept as right and complete; 5 rewritten because 怎样进入模型 held a Link or a bare assumption name: `3|b|a|e`, `4|b|a|b`, `4|b|a|b|a`, `5|c|a|b`, `5|c|a|b|a`.

**Gates.** `zt-check --model <head> --charts`: 2/6/5/5 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉 (each head). `verify.mjs --model <head>`: 0 lint faults, 0 render failures, 0 missing (each head, light and dark). `qa-box.mjs --key chernozhukov2018double`: 0/18 charts faulty. `term-link relink` (cards_changed 4, links_added 6), then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: `settings: all in the setting part, as a dependency tree` for all four heads (a first `first` fault on `4|b`, from $\varphi_g,\varphi_m$ in the `|a|d` chart, was fixed by naming the exponents in words).

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|c` | formal | `2\|c\|c` | 12 | 0 |
| `3\|b` | formal | `3\|b\|c` | 14 | 2 |
| `4\|b` | formal | `4\|b\|c` | 7 | 0 |
| `5\|c` | formal | `5\|c\|c` | 6 | 0 |
| `6\|c` | empirical | `6\|c\|c` | 1 | 3 |
| `6\|e` | empirical | `6\|e\|c` | 3 | 4 |
| `6\|g` | empirical | `6\|g\|c` | 1 | 3 |

63 cards in all. Gate: `explain-model.mjs check` 7 models, 63 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `6|e|b`: item 2 under 原文矛盾与笔误 said that the (1−Z) terms of the §5.2 binary-IV (LATE) score misprint both μ(1,X) and m(1,X), with two misprints, at s13.md:33. In the English original and in s13.md:32, only the outcome term is misprinted: it reads (1−Z)(Y−μ(1,X))/(1−p(X))), where μ(0,X) is meant. The participation term correctly reads (1−Z)(D−m(0,X))/(1−p(X)). The item now gives one misprint, μ(1,X) for μ(0,X), and states that m(0,X) is printed correctly. The line reference is now s13.md:32. The spec card 6|e|a|3|i, the bound card 5|c|a|2|a|b and the criterion card 5|c|a|c already stated this correctly, and no draft repeated the error.
- **The paper's own statement, note added:** `6|g|a|4|a`: Table 4 labels brackets as median standard errors and parentheses as standard errors adjusted for split variability. By (3.14), σ̂²,median = median{σ̂_s² + (θ̂_s − θ̃)²} ≥ median{σ̂_s²}, so the adjusted SE cannot be smaller. In all 14 cells the parenthesised value is smaller, and §6.3 also says that the adjustment increases the SEs. The table note in the English original prints these labels, so the card keeps them and now has a note that the labels look swapped (原文如此). Cards 6|g|a|5|b and 6|g|b and the 解读 draft 013 already record this contradiction.
- **Left as it is:** the 13 stale.json entries for this tree, in `4|b`, `4|b|a|2|a`, `4|b|a|3`, `4|b|a|3|a`, `4|b|a|3|a|a`, `4|b|a|3|a|a|1`, `4|b|a|3|a|a|2`, `5|c|a|1|a|a`, `5|c|a|1|a|a|1`, `5|c|a|1|a|b` and `5|c|a|2|a|a`. Their 假设 3.1 / 3.2 are the paper's own Assumptions 3.1–3.2 of Section 3 (cards 3|b|a|e, 3|b|a|e|a). The appendix proofs of Theorems 4.2 and 5.1 verify exactly these assumptions, so the numbers are not stale. In `6|e` and `6|e|a|2`, 假设 5.2 is the paper's Assumption 5.2 (card 5|c|a|b|a), which Theorem 5.2 cites. It is not a stale number of the empirical model's 假设 1–4.
- **Left as it is:** notgiven.json and scan2.json have no entries for this tree (ratio, none, notgiven and median are all empty).
