# Post-Digest Model Passes Report: `stiglitz1981credit`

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

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before the stage).
- Source divisions (`D:\zt-digest\stiglitz1981credit\book.zh.md`): 引言 (untitled); I. 作为筛选装置的利率 (A. 信贷配给的其他充分条件: 1 项目连续统, 2 两结果项目, 3 风险态度的差异); II. 作为激励机制的利率 (A 充分条件, B 一个例子); III. 抵押品与有限责任理论 (A 不利激励效应); IV. 可观测区分的借款人; "IV". 债务融资与股权融资 (the source prints IV twice; this is §V, since VI follows); VI. 结论.
- Digest shape found: four groups that cut across sections. Group 1 held 引言, §I and §II.A (theorems 7–8); group 2 held the theorem 8 proof, §II.B and §III up to theorem 10; group 3 held the rest of §III, §III.A and the start of §IV; group 4 held the §IV proofs, §V and §VI. Eight Model Cards sat at the end of their groups.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 引言：不完全信息下利率可能经逆向选择与激励效应引发均衡信贷配给 (structure Card `1|d`) | 12 |
| 2 | I. 作为筛选装置的利率：高利率吸引高风险借款人，银行收益可在内部利率处达峰 (§I.A lead `2|c`) | 47 |
| 3 | II. 作为激励机制的利率：高利率诱使企业选择高风险项目，银行收益可能下降 | 20 |
| 4 | III. 抵押品与有限责任理论：提高抵押品要求也可能降低银行收益 | 41 |
| 5 | IV. 可观测区分的借款人：银行按最大预期收益排序放贷，低收益群体可能被划红线 | 18 |
| 6 | §V 分析可推广至委托—代理问题，收益分享安排会导致努力不足 | 15 |
| 7 | §VI 结论：配给限制获贷数量，货币政策经由信贷可得性传导 | 7 |
| 8 | 术语表 | 57 |
| 9 | 参考文献 | 23 |

- Crossers and how they were settled: group 1 → the 引言 note became the top 引言 Card; the §I chain and §I.A went under the old group-1 Card (now the §I lead); §II.A theorems 7–8 went to §II. Group 2 → the theorem 8 proof joined §II.A, the §II.B example became subsection B, the §III notes went under the §III lead. Group 3 → the §III notes continue the §III chain, the §III.A note became subsection A, the §IV opening note went to §IV. Group 4 → the §IV proofs and example joined the §IV chain under the old group-4 Card (now the §IV Card); the §V and §VI chains went to the top line.
- Model Cards (address, depth after the move): `不完全信息信贷配给机制框架` (5, concept) `1|d` → `1|c` (Side of 引言); `利率筛选与逆向选择信贷配给模型` (35) `1|e` → `2|a` (§I); `利率激励效应与企业项目选择模型` (15) `1|f` → `3|a` (§II); `抵押品与有限责任筛选模型` (16) `2|b` → `4|a` (§III); `多期信贷额度与不利激励效应模型` (11) `3|b` → `4|c|b` (Side of the §III.A note); `可观测区分借款人群体与划红线模型` (14) `3|c` → `5|a` (§IV); `债务与股权合同的委托—代理推广模型` (11) `4|b` → `6|b` (§V); `不完全信息下的超额供给均衡机制框架` (4, concept) `4|c` → `7|c` (§VI). None was edited.
- Leads: `rewrite` of the four group summaries into `2` (§I), `3` (§II), `4` (§III), `5` (§IV); one `demote` at `2|c`: a new summary Card for §I.A takes the place of the §I.A.1 note, which with §I.A.2 and §I.A.3 became its Side branches (+1 Card). The root index and the structure Card `1|d` were rewritten to the new top line.
- Sentences a move made false, corrected: `3|b|1` and `3|b|2` (theorem 8 and its proof, "下一组/第 1 组" pointers), `4|b|3` (theorem 10 "本组…第 3 组" pointers).
- Source corrections: none in the Cards. The source text numbers the debt–equity section "IV" a second time; the root and structure Card call it §V.
- Gates: `check.mjs` → only `240 Cards before, 241 now` (the demote); `zt-check --tree stiglitz1981credit` → `no fault`; `term-link -Step relink` → cards_changed 1, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/stiglitz1981credit/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 50 place lines in 22 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-illustrate-20261221.sqlite3` (taken by the main session before the stage).
- Heads (all formal): `stiglitz1981credit/2|a`, `3|a`, `4|a`, `4|c|b`, `5|a`, `6|b`.
- Modules (in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`): `stiglitz1981credit-2_a.mjs`, `-3_a.mjs`, `-4_a.mjs`, `-4_c_b.mjs`, `-5_a.mjs`, `-6_b.mjs`. Every axis chart is computed from the model's own formulas with parameters stated in its caption (示意, named ticks only).
- Figures: 25 in all. `2|a` 7 (Model Card with Fig. 3 two-group drop, Fig. 1 hump from (11), Fig. 4 supply/demand gap; `|a` MPS densities and (4a)(4b) payoffs, `|a|b` assumptions table, `|a|c` equilibrium chain, `|a|d` truncated g(θ), `|a|e` p(R) from (9) and outcome tree, `|a|f` two risk attitudes). `3|a` 4 (Model Card with π^a, π^b crossing at r̂* and Fig. 6 jump; `|a` timing, `|a|b` limited liability, `|a|c` two projects). `4|a` 3 (Model Card with Fig. 7 utility gains under U = ln W and Fig. 8 drop in ρ(C) under U = -1/W, 1 + r̂ = 2.2, p(R) = ((5 - R)/4)^2, wealth groups 0.4 and 1.9, low-wealth share 0.9 by default, C from 0 to 0.19; `|a` three-option tree, `|a|b` DARA and wealth zones). `4|c|b` 3 (Model Card with bank net return per L against M/L; `|a` two-period event tree, `|a|b` assumptions and r_2 zones). `5|a` 4 (Model Card with Fig. 9 three humps from (11) and status table; `|a` group order, `|a|b` two single-peaked curves, `|a|c` equilibrium conditions). `6|b` 4 (Model Card with Fig. 10 payoffs against a share contract and the usury-law example; `|a` Fig. 10a/10b and isomorphism table, `|a|b` action and default, `|a|c` criterion order).
- 直觉: 0 written; the 16 digest-written 直觉 sections of the setting and assumption cards were read and kept. No 定义 part in these models; the 均衡定义/判据 cards got figures only.
- Gates: `zt-check --model <head> --charts` → 0 lint faults, 0 Cards without a figure, 0 without a full 直觉 for each of the six heads; `verify.mjs --model <head>` → 0 lint faults, 0 render failures (light and dark) for each; `qa-box.mjs --key stiglitz1981credit` → 0/26 charts faulty; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.
- Noted, not changed: setting card `4|a|a` item 4 names (17) for V̂ but displays equation (21).
- Fix on request of the coordinator (same day): the first Fig. 8 parameters gave a small drop and a curve that climbed past its earlier peak. The new parameters give the paper's shape: ρ(C) rises to a peak, falls to about its starting level when the low-wealth group stops borrowing (C about 0.087), and the second segment ends where the high-wealth group stops borrowing (C about 0.173), below the first peak. The caption states both parameter sets and no longer says the return can come back. Gates after the fix: `zt-check --model stiglitz1981credit/4|a --charts` → 3 chart(s) in 16 card(s), 0 lint faults, 0 Cards without a figure, 0 without a full 直觉; `verify.mjs` → 0 lint faults, 0 render failures (light and dark); `qa-box.mjs` → 0/26 charts faulty; relink → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → the same.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|c` | concept | `1\|c\|b` | 0 | 1 |
| `2\|a` | formal | `2\|a\|b` | 7 | 7 |
| `3\|a` | formal | `3\|a\|b` | 2 | 1 |
| `4\|a` | formal | `4\|a\|b` | 5 | 0 |
| `4\|c\|b` | formal | `4\|c\|b\|b` | 3 | 0 |
| `5\|a` | formal | `5\|a\|b` | 3 | 2 |
| `6\|b` | formal | `6\|b\|b` | 1 | 3 |
| `7\|c` | concept | `7\|c\|b` | 0 | 1 |

44 cards in all. Gate: `explain-model.mjs check` 8 models, 44 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `5|a|a|b`: 假设卡的显示式重述设定卡的严格排序 max ρ_i > max ρ_j，已在群体排序的解读卡（stiglitz1981credit/5|a|a 下）逐项说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|a|a`: item 4 called the displayed equation the self-financing utility $\hat V(W_0)$, eq. (17), but the display is eq. (21), the borrowing utility $V_B(W_0)$. Item 4 now states (17) for $\hat V$ inline and introduces the display as (21), $V_B$ (paper §III, eqs. 17 and 21).
- **The paper's own statement, note already present:** the usury-law inequality in §V is printed reversed; the boundary card `6|b|a|1|b|a` notes it and Claude's 解读 card uses the corrected form.
