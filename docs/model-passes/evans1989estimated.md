# Post-Digest Model Passes Report: `evans1989estimated`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 5 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

Live box (`D:\zt`, owner request, batch of 17 IOF papers; every write ran under the shared batch write lock). Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch-wide, taken before Stage 1). Prerequisite: `get_terms evans1989estimated` shows 8 rows, 8 published, `coverage.missing 0`, so the run report's `termcards ... plan_stale` gap is understood. Tree unlocked. Scratch: `D:\zt-digest\_post\evans1989estimated`.

### Source divisions

From `D:\zt-digest\evans1989estimated\book.zh.md` (JPE 1989 paper): abstract, `I. 引言`, `II. 模型` (untitled opening, then the unnumbered subsections `企业家的投资决策`, `进入创业的选择`, `θ 与 z 的联合分布`), `III. 数据与简化式结果`, `IV. 最大似然估计`, `V. 结论`, references. The Chinese file prints all headings at one level; the Roman numerals mark the top level and the unnumbered headings are subsections of §II (as in the English original).

### Final tree (top line, 7 Cards, 144 Cards in the tree, unchanged)

```
1  摘要与 I. 引言 (7)       1|c abstract → 1|c|1..1|c|3 §I (+ 1|c|1|a footnotes) · 1|d structure Card
2  II. 模型 (40, rewrite)    2|a..2|a|1 §II opening · 2|b formal Model Card (whole) · 2|c 企业家的投资决策 · 2|d 进入创业的选择 · 2|e θ 与 z 的联合分布
3  III. 数据与简化式结果 (47, rewrite)  3|a..3|a|3 (+ 3|a|3|a notes 21–24) · 3|b empirical Model Card (whole) · 3|c..3|f Findings
4  IV. 最大似然估计 (11, rewrite)      4|a..4|a|4 · 4|b..4|f Findings
5  V. 结论 (1)
6  术语表 (10)
7  参考文献 (27)
```

### Moves, crossers, and leads

- One `batch.mjs --commit` batch (`A.ops`, 6 moves, 103 renames, 0 breaks, 0 refusals): `6|a|5` after `6` (V. 结论 becomes a top Card); `6|g` side_of `5`; `6|a|a` side_of `5|a|4`; `3`, `4`, `5|a` side_of `2` (in that order).
- Crossers: old top `5` (§II joint distribution + §III) went to §III, which holds most of its Cards; its §II Card `5|a` (equation (12)) moved out as the head of the §II subsection `θ 与 z 的联合分布` (`2|e`). Old top `6` (§III notes 21–24 + §IV + §V) went to §IV; the §III notes Card `6|a|a` moved to §III as a Side branch of the Card it annotates (`3|a|3`), the §III Finding `6|g` (asset growth of successes and failures, note 22) moved to §III's Findings (`3|f`), and the §V conclusion Card `6|a|5` became the top Card `5`. Old tops `3` and `4` (two §II subsections filed as top Cards) became the Side branches `2|c` and `2|d` of §II.
- Judgement calls: the abstract stays one top Card with §I (`1`), as in the other batch papers, since the abstract has one Card and §I runs on from it as its Direct chain. The formal Model Card `2|b` stays right after the §II opening (where it starts) and before the three subsections, so its address did not change.
- Summary leads (`leads.mjs --commit`, mode rewrite): `2` (§II, with 小节索引 of `2|a`, `2|c`, `2|d`, `2|e`), `3` (§III, crosser text removed), `4` (§IV, §III notes and §V text removed). Hand edits (locked `zt-digest call`): root index rewritten to the new top line; structure Card `1|d` argument section rewritten; titles of `1`, `2|c` ("第 N 组" removed), `2|d` ("II." prefix removed) and `5` ("V. 结论：…"); one sentence in `2|d` corrected (the joint distribution is now `2|e`, not §III).

### Gate result

- `scripts/check.mjs` and `zt-check --tree evans1989estimated`: `no fault`. Top line follows the paper's sections; `术语表` then `参考文献` last; no crosser left.
- `list_broken_links` (agent): empty.
- `zt-digest term-link -Step relink -CitationKey evans1989estimated`, then `-PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.

## Post-digest Stage 2: illustrate (2026-11-29)

- Backup: `D:\zt\backups\zt-before-evans1989estimated-illustrate-2026-11-29.sqlite3` (integrity ok).
- Model Cards: `evans1989estimated/2|b` (`level: formal`, 27 parts) and `evans1989estimated/3|b` (`level: empirical`, not illustrated). Formal heads illustrated: `2|b`.
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\evans1989estimated-2_b.mjs`. 5 figures: the Model Card (three parts: 决策顺序, 因果结构, 变化与传导) and the setting cards `2|b|a` (two-date choice, equations (1)–(2)), `2|b|a|b` (feasible investment under $0\le k\le\lambda z$), `2|b|a|c` (the assumption: concave $\theta k^\alpha$, complementarity, normalized shocks), `2|b|a|d` (log-linear joint distribution (12), three signs of $\delta_1$). The digest had written no figure; its **直觉** sections were right and kept (the module writes no intuitions). The criterion cards `2|b|a|e`, `2|b|a|f` have no figure (optional).
- `node scripts/verify.mjs --model evans1989estimated/2|b`: 5 charts in 28 Cards, 0 lint faults, 0 render failures, 0 Cards without a figure, 0 without a full 直觉; light and dark PNGs (and the three part PNGs) read by eye; two overlaps found and fixed (a causal arrow and two labels).
- `zt-check --model evans1989estimated/2|b --charts`: 5 charts, 0 lint faults, 0 without a figure, 0 without a full 直觉. `zt-check --model … --skip-shared`: faults 0 (4 advisory R20 on chapter/derivation cards, not from this pass).
- Step-4 checks (run from `E:\zet\skills`): check-settings `settings: all in the setting part, as a dependency tree`, output identical before and after the write (no new fault); check-model `self_sufficient true`, stage final pass; check-network `network: clean`; check-premises 4 pointer hits (the text of `2|b|a|c` naming (11), and chapter card `2|b|a|1` listing its results (8)–(10)), none from a figure.
- Term relink after Stage 2: `cards_changed 0`, `complete true`, `cards_refused 0`.

## Final term-link convergence (2026-11-29)

`zt-digest term-link -Step relink -CitationKey evans1989estimated -PlanOnly`: `ok true`, `complete true`, `cards_changed 0`, `links_added 0`, `cards_refused 0`. `list_broken_links`: empty.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 8 | 2 |
| `3\|b` | empirical | `3\|b\|c` | 2 | 7 |

21 cards in all. Gate: `explain-model.mjs check` 2 models, 21 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|c`: 参数与矩条件的作用已在 (2)、(6)、(11) 的解读卡中说明
- `3|b|a|3|a`: 只加入上期工资，作用在表 2 财富系数的解读卡中说明
- `3|b|a|3|b`: 收入回归的读法在弹性 .1424 的解读卡中说明
- `3|b|a|3|b|a`: 只换年份与样本，在弹性 .1424 与留存检验的解读卡中说明
- `3|b|a|3|c|a`: 只令 δ₁=0，在联合似然与 δ₁ 的解读卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `3|b|a|4|a`, `3|b|a|4|b`, `3|a|1`: F = 2.24 gives p of about .107, not .0107, and the standard error .0282 does not fit 10% significance; probably .0028 (Table 2).
- **The paper's own statement, note added:** `3|b|a|5|b`, `4|a|1`, `4|b`: 1.4401 ± 3 × .0429 has the upper end 1.57, the paper prints 1.59 (Section IV).
- **The paper's own statement, note added:** `3|b|a|6|a`, `3|a|3|a`: the smaller coefficient of about .6 exceeds .1424 of the main sample; probably .06 (note 23, Table 3).
- **The paper's own statement, note added:** `3|b|a|6|a`, `3|a|3|a`, `3|f`: a price rise of 159.7% does not fit note 30; probably an index with 1976 = 100. If 111% is a true increase, failures' real assets grew (note 22). The titles keep the paper's claim.
- **The paper's own statement, note added:** `3|b|a|7|b`, `4|a|3`: a person three standard deviations above the mean with $5,927 cannot use the optimal capital of $16,739, the limit is about $8,535; one standard deviation ($4,421) fits (Section IV).
- **The paper's own statement, note added:** `4|a|3`: the paper swaps the labels 1' and 2' of Section II for constrained and unconstrained entrepreneurs.
- **Left as it is:** `3|b|a|7|a`: it assigns 3.75% and 0.06% to the right groups (reason: the swapped labels are noted in `4|a|3`).
