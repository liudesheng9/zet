# Post-Digest Model Passes Report: `heckman1979sample`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:31 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before the batch).
- Source divisions (`D:\zt-digest\heckman1979sample\book.zh.md`): 摘要 + 引言 (unnumbered), §1 选择偏误的简单刻画, §2 正态扰动项下的简单估计量及其性质, §3 总结. No subsections, no appendix.
- Before: the whole paper sat in one digest group (`/1`, "本组覆盖全文"), with the note chain `1|c … 1|c|10`, the Model Card `1|d` and the structure Card `1|e` as its Side branches.
- Final top line (Cards per top Card):
  - `1` 引言：样本选择偏误是一种设定误差，删失样本下可用两阶段法消除 (5)
  - `2` 1. 选择偏误的简单刻画：非随机选择规则使子样本回归遗漏一项条件期望 (35, incl. Model Card `2|b`, 31 Cards)
  - `3` 2. 正态扰动下的简单估计量及其性质：以逆米尔斯比率为回归元可一致估计行为方程 (10)
  - `4` 3. 总结：本文定位、截断样本替代估计量与多元及联立方程扩展 (1)
  - `5` 术语表 (24), `6` 参考文献 (13)
- Crosser: the single group held all four divisions. Settled by splitting the note chain by `来源`: `1|c..1|c|1` (引言) stayed under `/1`; `1|c|2..1|c|3` (§1) and `1|c|4..1|c|9` (§2) became Side chains of two new section leads; `1|c|10` (§3) went to the top line alone. The Model Card (§1–§2) is filed whole under §1, where it starts (`2|b`).
- Leads: `/1` rewrite (old whole-paper group summary → 引言 lead); §1 and §2 demote (new summary Cards; the first note of each section opens the chain under it); §3 head retitled only. Root index and structure Card `1|e` rewritten to the new top line.
- Source correction: `3|a|1` said the second moments (4f)–(4h) hold "对于不同的个体 $i \neq i'$". In the source, "$i \neq i'$" belongs to (4e); (4f)–(4h) are same-observation moments. Text corrected to "子样本误差项的条件二阶矩满足".
- Gates: `check.mjs` — 87 Cards before, 89 now (two demotes), `no fault`; `zt-check --tree heckman1979sample` — `no fault`; `term-link -Step relink` then `-PlanOnly` — `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:\zt-digest\_post\econ20\cited\heckman1979sample\map.json`, source line numbers of the bilingual source file that the Cited plan read). 19 place lines in 6 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

**Cited Links added (2026-12-22).** 12 place lines in 6 Cited Cards had no 另见 Link. Each now ends with `另见 [[heckman1979sample/…]]` to the Card that holds the cited passage, taken from the same line-to-Card map as the retargeting. Backup `D:\zt\backups\zt-before-econ20-citedadd-20261222.sqlite3`. Gates: `zt-check --tree` no fault; term-link -PlanOnly cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-12-21)

- Owner: Xingtong Chen
- Backup: `D:\zt\backups\zt-before-econ20-illustrate-20261221.sqlite3` (taken by the main session before the batch).
- Head: `heckman1979sample/2|b` (formal Model Card, econometric). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\heckman1979sample-2_b.mjs`. Every write ran under `lockrun.mjs heckman1979sample`.
- Figures (6):
  - `2|b` Model Card, three parts: the four-step estimation order with the chapter panels; the causal and selection structure (U1 and U2 correlated through σ12, the selection rule admitting the subsample); a formal axis chart of λ(Z) = φ(Z)/Φ(−Z) and δ(Z) = 1 + λZ − λ² computed exactly over Z ∈ [−3, 3] with the bound (5), and the subsample regression line against the population line with a ρ slider (worked example Y1 = x + U1, Y2 = x + U2, σ11 = σ22 = 1, stated in the caption).
  - `2|b|a` the two-equation system and the observed share I1 of I (示意).
  - `2|b|a|b` the covariance pattern table.
  - `2|b|a|c` the bivariate normal ellipse with the truncation threshold and a σ12 slider.
  - `2|b|a|d` the number line of k ∈ (0, 1) and the rank-condition panels.
  - `2|b|a|e` the standard normal density with the tail beyond Z shaded, readouts Φ(−Z) and λ.
- 直觉: 0 rewritten. Every setting, assumption and 定义 card already held a right and complete digest 直觉, kept as written.
- Gates:
  - preview: `6 figure(s); 0 fault(s)`; every PNG looked at, light and dark.
  - apply `--write`: `written 6, errors 0`.
  - `zt-check --model "heckman1979sample/2|b" --charts`: `6 chart(s) in 31 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`.
  - `verify.mjs --model`: `6 chart(s) in 31 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`.
  - `qa-box.mjs --key heckman1979sample`: `0/6 charts faulty, 0 faults`.
  - `term-link -Step relink`: `complete true, cards_changed 0, links_added 0, cards_refused 0`; then `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 9 | 1 |

11 cards in all. Gate: `explain-model.mjs check` 1 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: 假设 1 无显示式；它的作用（外生与随机抽样）在 (1b) 与 (2) 的解读卡中说明
- `2|b|a|c`: 假设 2 无显示式；二元正态的作用在条件回归与 (4f) 的解读卡中说明
