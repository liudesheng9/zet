# Post-Digest Model Passes Report: `acemoglu2002technical`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=3 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=2, same_true=2, synced_terms=0 / 22 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3` (taken by the main session before the helium40 organize run).

**Source divisions** (`book.zh.md`): 1. 引言 (1.1, 1.2), 2. 经验趋势, 3. 技能溢价理论导论, 4. 稳定需求假说与加速假说 (4.1, 4.2), 5. 技能偏向的加速 (5.1–5.3), 6. 技术进步的延伸影响 (6.1–6.3), 7. 残差不平等的变化 (7.1–7.4), 8. 跨国模式 (8.1, 8.2), 9. 结论, 附录 (A1–A3).

**Final top line** (own Cards per top Card): `/1` 1. 引言 (14, with the structure Card `/1|c`) · `/2` 2. 经验趋势 (33) · `/3` 3 (42) · `/4` 4 (94) · `/5` 5 (90) · `/6` 6 (75) · `/7` 7 (58) · `/8` 8 (40) · `/9` 9. 结论 (1) · `/10` 附录 (64) · `/11` 术语表 (146) · `/12` 参考文献 (166). Card count 820 → 824 (four demotes: `/2`, `/4`, `/7`, `/10`).

**Crossers.** The digest had five group tops, each over two or three source divisions (§1–§2, §3–§4, §5, §6–§7, §8–§9 with the appendix). Each source division now has its own top Card. Inside the old §1–§2 chain, the two §2 notes (white-male wage percentiles, Mincer residuals) stood between the §1.1 and §1.2 chains: they moved into the §2 chain. Each subsection chain is now a Side branch of its section Card. The appendix chain was split into A1, A2 and A3 (the A2 note had stood beside A1). Each Finding Card stands beside the note that reports it: Table 1 (§3), Figure 1 and Figure 2 (§2), the office-computing R&D share (§5.2, beside the footnote note 34–35), Figure 9 (§6.1) and the three Table A2 Findings (A3).

**Leads.** demote: `/2`, `/4`, `/7`, `/10` (new section summaries; the old lead stays as the first note). rewrite: `/1`, `/3`, `/5`, `/6`, `/8`, the structure Card `/1|c` and the root index. `/9` got a clean title only.

**Model Cards** (none edited, all level 2 under the section where they start): §2 `/2|b` (empirical, 25 Cards); §3 `/3|b` (formal, 29); §4 `/4|d` (empirical, 28), `/4|e` (formal, 16), `/4|f` (empirical, 28), `/4|g` (formal, 14); §5 `/5|e` (formal, 14), `/5|f` (formal, 22), `/5|g` (formal, 12), `/5|h` (formal, 11); §6 `/6|e` (16), `/6|f` (15), `/6|g` (14), `/6|h` (14), all formal; §7 `/7|e` (formal, 14), `/7|f` (formal, 15), `/7|g` (conceptual, 5), `/7|h` (formal, 19); §8 `/8|c` (formal, 15), `/8|d` (formal, 18); 附录 A3 `/10|d` (formal, 13), `/10|e` (empirical, 40). The tree holds 22 Model Cards. Every unit size is the same as before the run.

**Source corrections.** None.

**Gates.** `check.mjs`: the top line as above, no fault. `zt-check --tree acemoglu2002technical`: no fault. `term-link relink`, then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. Note: the snapshot `org/acemoglu2002technical.tree.json` was overwritten by mistake with a post-move snapshot before the check. For this reason the Card count and the unit sizes were checked by hand against the untouched outline `org/acemoglu2002technical.txt`: 820 + 4 demotes = 824, and all 22 model sizes are the same.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source (`cited/plan.json` source 5273). The line map (`cited/acemoglu2002technical/map.json`, 169 entries) was built from paragraph matches inside each source subsection (`automap.mjs`). 46 place lines had a `另见` Link to an old group Card: all 46 were retargeted (19 Cards), 0 kept, 0 without a line number. 547 place lines had no `另见` Link: addlink added them (145 Cards). After the edits: relink `-PlanOnly` cards_changed 0, complete true, cards_refused 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

### ill-A3: `5|h`, `6|e`–`6|h`

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session). Modules in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`. Each Model Card got a three-part figure (order of moves or of solution, causal structure, comparative statics with a formal d3 axis chart computed from the model's own formulas). Each owned 设定 and 假设 Card got one figure. All ten setting Cards already had a full **直觉** from the digest; it was kept (no new 直觉 written). None of these models has a 定义 part. No 解读 card was written.

| Head | Module | Figures | Formal axis chart |
| --- | --- | --- | --- |
| `5\|h` Beaudry–Green capital dependence | `acemoglu2002technical-5_h.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | Δln w_H and Δln w_L against Δln r from the elasticities −(1−α)/α, −(1−η)/η; α, η sliders |
| `6\|e` organizational change and segregation | `acemoglu2002technical-6_e.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | h_O, A_h h_O and w_L against A_h from (22)(23) at the derivation card's example ρ=1/2, β=2; B_s/B_p = 1 and 1.25; `\|a\|b` plots A_h^β with a β slider |
| `6\|f` SBTC and deunionization | `acemoglu2002technical-6_f.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | w_H/A_h and w_L/A_l against A_h from (25), H=L=A_l=1, β and ψ sliders, threshold 1; `\|a\|b` plots the compression bound (24) |
| `6\|g` two-good trade and the skill premium | `acemoglu2002technical-6_g.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | relative-demand curve (26) with p̂ > p^W > p^US marked, ρ slider |
| `6\|h` trade-induced SBTC | `acemoglu2002technical-6_h.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | long-run A_h/A_l relative to autarky, (H/L)/[(H+Ĥ)/(L+L̂)], against Ĥ/L̂ with an L̂/L slider; price path number line |

Totals: 15 figures (5 Model Card, 10 setting Card), 0 new 直觉 (10 kept).

**Gates.** `preview.mjs`: 0 faults on every module. `zt-check --model <head> --charts`: each head "3 chart(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs --model <head>`: each head "0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `check-settings.mjs <head>`: each head "settings: all in the setting part, as a dependency tree" (advice lines only, on chapter text the pass did not touch). `qa-box.mjs --key acemoglu2002technical`: 40 charts, 2 with a fault (3 `line-through-text`), both outside these models: `7|f|a|1|b|a` and `8|c|a|1|b|a` (old non-kit charts). The book's term-link relink is left to the main session after all siblings finish.

### ill-A2: `3|b`, `4|e`, `4|g`, `5|e`, `5|f`, `5|g`

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session). Modules in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`. Each Model Card got a three-part figure (order of moves or of the argument, causal structure, comparative statics with a formal d3 axis chart). Each owned 设定 and 假设 Card got one figure. All setting Cards and the two 定义 parts (`3|b|a|f`, `4|e|a|c`) already had a full **直觉** from the digest; it was kept (no new 直觉 written). No 解读 card was written. The six models share one palette: technology and supply exogenous in grey, skilled in series 1, unskilled in series 2, the premium in the topic tone.

| Head | Module | Figures | Formal axis chart |
| --- | --- | --- | --- |
| `3\|b` two-skill CES | `acemoglu2002technical-3_b.mjs` | 5 (Model Card, `\|a`, `\|a\|b`, `\|a\|c`, `\|a\|d`) | Figure 4 as ln ω against ln(H/L) from (5), σ = 1.4 (Table 1), supply, technology and σ sliders; Table 1 demand index D (college equivalent, σ = 1.4 and 2) by year; `\|a` CES isoquant with a ρ slider; `\|a\|c` the note-14 region with a σ slider |
| `4\|e` Krusell et al. nested CES | `acemoglu2002technical-4_e.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | ω against K_e from (12), b1 = 1/4, b2 = 1/2, H = L = 1, μ and λ sliders; `\|a\|b` the region μ > λ in the (λ, μ) plane |
| `4\|g` unobserved skill price and residual variance | `acemoglu2002technical-4_g.mjs` | 4 (Model Card, `\|a`, `\|a\|b`, `\|a\|c`) | Var(ln w) = θ²(a2 − a1)² against θ with gap and θ_t' sliders; `\|a` ln w against a (示意) with a θ_t slider |
| `5\|e` Galor–Moav erosion | `acemoglu2002technical-5_e.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | ln ω against g from (15) (示意: the paper gives no φ_l(g)), σ slider; low-skill wage growth g(1 + ε_φ) against ε_φ with a g slider, threshold −1; `\|a\|b` φ_l(g) against φ_h (示意) |
| `5\|f` directed technical change (specialized machines) | `acemoglu2002technical-5_f.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | short-run (slope −1/σ) and long-run (slope σ − 2) relative demand from (16) and (19), σ and supply sliders (Figures 7 and 8) |
| `5\|g` scarce-capital reallocation | `acemoglu2002technical-5_g.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | the two sectors' marginal products of capital against K_l from (20)(21), α = 0.6, K = H = L = A_l = 1, A_h slider; w_L against A_h/A_l with the corrected wage formula |

Totals: 21 figures (6 Model Card, 15 setting Card), 0 new 直觉 (17 kept: 15 setting Cards, 2 定义 parts).

**Gates.** `preview.mjs`: 0 faults on every module. `zt-check --model <head> --charts`: 3|b "5 chart(s) in 29 card(s)", 4|e "3 chart(s) in 16", 4|g "4 chart(s) in 14", 5|e "3 chart(s) in 14", 5|f "3 chart(s) in 22", 5|g "3 chart(s) in 12", each "0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs --model <head>`: each head "0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `check-settings.mjs <head>`: each head "settings: all in the setting part, as a dependency tree" (advice lines only; 4|g also shows the old balance advice on `4|g|a`). `check-network.mjs`: each head "network: clean". `check-premises.mjs`: 4|g and 5|g "none used before their card"; the hits on 3|b (5), 4|e (1), 5|e (2) and 5|f (2) are equation numbers in Card text outside the charts, which the pass did not change. `qa-box.mjs --key acemoglu2002technical`: 40 charts, the same 2 faulty charts outside these models (`7|f|a|1|b|a`, `8|c|a|1|b|a`). The book's term-link relink is left to the main session after all siblings finish.

### ill-A4: `7|e`, `7|f`, `7|h`, `8|c`, `8|d`, `10|d`

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session). Modules in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`. Each Model Card got a three-part figure (order of moves, of the argument or of the decomposition; causal structure; comparative statics with a formal d3 axis chart computed from the model's own formulas). Each owned 设定 and 假设 Card got one figure. Four digest charts with hand-placed svg (two of them with two bare axis lines) were rebuilt with the kit in place and keep their message: `7|f|a|1|b|a`, `8|c|a|1|b|a`, `8|d|a|2|a|a`, `10|d|a|2|a|a`. All setting Cards and the two 定义 parts (`7|f|a|d`, `7|h|a|e`) already had a full **直觉** from the digest; it was kept (no new 直觉 written). The 判据 and 均衡定义 Cards (`7|e|a|c`, `8|c|a|c`, `8|d|a|d`, `7|h|a|f`) got no figure (optional). No 解读 card was written. The palette follows ill-A2: skilled or high group in series 1, unskilled or low group in series 2.

| Head | Module | Figures | Formal axis chart |
| --- | --- | --- | --- |
| `7\|e` single-index model | `acemoglu2002technical-7_e.mjs` | 3 (Model Card, `\|a`, `\|a\|b`) | ω^c(ω) and ω^within = ω against ω, φ_c and φ_n sliders (examples; the paper gives no numbers) |
| `7\|f` educational sorting | `acemoglu2002technical-7_f.mjs` | 5 (Model Card, `\|a`, `\|a\|b`, `\|a\|c`, rebuilt `\|a\|1\|b\|a`) | Var(a\|h=1) and Var(a\|h=0) against the threshold, truncated standard normal (示意, no axis numbers), threshold slider; `\|a\|b` density split at the threshold |
| `7\|h` two-index model | `acemoglu2002technical-7_h.mjs` | 5 (Model Card, `\|a`, `\|a\|b`, `\|a\|c`, `\|a\|d`) | ln ω and ln(w_Hs/w_Hu) over time after an H/L jump, from (29) and the closed-form premium with an assumed slow technology path (示意, as Figure 7), ρ and τ sliders |
| `8\|c` Krugman hypothesis | `acemoglu2002technical-8_c.mjs` | 4 (Model Card, `\|a`, `\|a\|b`, rebuilt `\|a\|1\|b\|a`) | relative demand from eq. (4) with an ω̄ slider, H/l and the unemployment rate as read-outs (A_h/A_l = 2, ρ = 0.5, H = L as examples) |
| `8\|d` wage compression and technology adoption | `acemoglu2002technical-8_d.mjs` | 5 (Model Card, `\|a`, `\|a\|b`, `\|a\|c`, rebuilt `\|a\|2\|a\|a`) | γ^S, γ^U and α (in units of α) against β, η slider, the region γ^U < γ < α shaded; `\|a` the wage rule max{βA_j, w̲} |
| `10\|d` composition effects | `acemoglu2002technical-10_d.mjs` | 5 (Model Card, `\|a`, `\|a\|b`, `\|a\|c`, rebuilt `\|a\|2\|a\|a`) | A_0 and A_1 against the threshold under the uniform distribution (named ticks b_0, b_0 + b_1), threshold slider, gap b_1/2 |

Totals: 27 figures (6 Model Card, 17 setting Card, 4 rebuilt digest charts), 0 new 直觉 (19 kept: 17 setting Cards, 2 定义 parts).

**Gates.** `preview.mjs`: 0 faults on every module. `apply.mjs --write` (under `lockrun.mjs`): written 3, 5, 5, 4, 5, 5, errors 0. `zt-check --model <head> --charts`: 7|e "3 chart(s) in 14 card(s)", 7|f "5 chart(s) in 15", 7|h "5 chart(s) in 19", 8|c "4 chart(s) in 15", 8|d "5 chart(s) in 18", 10|d "5 chart(s) in 13", each "0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs --model <head>`: each head "0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `check-settings.mjs <head>`: each head "settings: all in the setting part, as a dependency tree" (advice lines only, on chapter text the pass did not touch). `check-premises.mjs`: 7|e, 7|f, 8|d, 10|d "none used before their card"; the hits on 7|h (2) and 8|c (3) are equation numbers in Card text outside the charts (pointers such as "第 3 节式（4）"), which the pass did not change. `qa-box.mjs --key acemoglu2002technical`: 63 charts, 0 with a fault (the two faulty old charts named above are now rebuilt). The book's term-link relink is left to the main session after all siblings finish.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | empirical | `2\|b\|d` | 1 | 3 |
| `3\|b` | formal | `3\|b\|c` | 9 | 1 |
| `4\|d` | empirical | `4\|d\|d` | 1 | 3 |
| `4\|e` | formal | `4\|e\|c` | 2 | 2 |
| `4\|f` | empirical | `4\|f\|d` | 1 | 3 |
| `4\|g` | formal | `4\|g\|c` | 2 | 2 |
| `5\|e` | formal | `5\|e\|c` | 3 | 0 |
| `5\|f` | formal | `5\|f\|c` | 5 | 2 |
| `5\|g` | formal | `5\|g\|c` | 3 | 0 |
| `5\|h` | formal | `5\|h\|c` | 2 | 2 |
| `6\|e` | formal | `6\|e\|c` | 6 | 0 |
| `6\|f` | formal | `6\|f\|c` | 4 | 1 |
| `6\|g` | formal | `6\|g\|c` | 3 | 1 |
| `6\|h` | formal | `6\|h\|c` | 4 | 1 |
| `7\|e` | formal | `7\|e\|c` | 1 | 3 |
| `7\|f` | formal | `7\|f\|c` | 4 | 2 |
| `7\|g` | concept | `7\|g\|b` | 0 | 1 |
| `7\|h` | formal | `7\|h\|c` | 6 | 2 |
| `8\|c` | formal | `8\|c\|c` | 3 | 2 |
| `8\|d` | formal | `8\|d\|c` | 5 | 2 |
| `10\|d` | formal | `10\|d\|b` | 5 | 0 |
| `10\|e` | empirical | `10\|e\|d` | 2 | 6 |

133 cards in all. Gate: `explain-model.mjs check` 22 models, 133 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `4|e|a|d`: 均衡定义只把竞争性边际产出定价用于式 (12)，没有自己的式子；溢价式与其推导已在 4|e|a|1|a 的解读卡中逐项说明。
- `5|e|a|c`: 均衡定义沿用第 3 节的 CES 竞争定价，没有自己的式子；该定价已在 3|b|a|e 与 3|b|a|1|a 的解读卡中说明，本模型的用法在 5|e|a|1|a 与 5|e|a|2|a 的卡中说明。
- `5|g|a|c`: 均衡定义只重述 5|g|a|1|a 的资本配置条件，式子相同；该条件的来历与含义已在 5|g|a|1|a 的解读卡中说明。
- `7|h|a|e`: 定义卡只写出两组人数之和与按人数加权的平均工资，是读者一眼可见的记账式；它在大学溢价闭式解中的作用已由该结果的解读卡说明（式中的 $(1+\phi_l)/(1+\phi_h)$ 与平均工资作比）。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `10|e|a|3|a|a` and `10|e|a|2|c`: the paper's eq. (34) (Appendix A3, PDF p. 61, checked on the PDF page) states that the double difference equals gamma_{t'} - gamma_{t''}. Recomputed under the paper's own assumption gamma_{st} = gamma_s + gamma_t, it equals gamma_{t'} - 2 gamma_t + gamma_{t''} (the difference of two decade increases). Both cards now attribute the claim to the paper (原书称…) and carry the note （按 γ_st=γ_s+γ_t 推算应为 γ_{t'} − 2γ_t + γ_{t''}…；原文如此。）; the 各项 line of the specification card is attributed as well. The displayed formula (34) is kept verbatim. The Claude drafts (j15 004, 006, 009) already explain the slip and needed no change.
- **The paper's own statement, note added:** `4|f|a|1`, `4|e|a|b`, `4|e|a|1|b|b`, `4|e`: the paper (Section 4, eq. (12) text) writes 'If sigma_1 > sigma_2 (i.e., mu > lambda)', but sigma_1 = 1/(1-lambda) and sigma_2 = 1/(1-mu) give mu > lambda <=> sigma_1 < sigma_2. `4|f|a|1` now says the model needs mu > lambda, that the paper writes sigma_1 > sigma_2, and adds the note that the definitions give sigma_1 < sigma_2. The title of `4|e|a|b` is now '参数为正且 μ > λ（原文写作 σ1 > σ2）' (its body already had the note). The title of the boundary card `4|e|a|1|b|b` stated the false equivalence σ1 > σ2 ⇔ μ > λ in its own voice. It is corrected to μ > λ ⇔ σ1 < σ2, and the Model Card `4|e` list lines now carry both new titles.
- **Left as it is:** standard errors in the 14 notgiven cards (`10|e|a|4|b`, `4|c`, `5|a`–`5|e`, `6|b`, `7|b`–`7|e`, `8|a`, `8|b`): Table A2 (panels A–C) prints only college-premium levels and their single and double differences, with no standard errors and no t statistics. The cards and the Model Card table ('表中没有给出') are right.
- **Left as it is:** scan2 ratio entries `4|f|a|4|e` (-0.051, 0.084) and `4|f|a|4|f` (-0.056, 0.167): Table 2 columns (4) and (5) print these standard errors in parentheses, and the text says the relative price 'is not significant'. The cards call the estimates 不显著, which is right, and the number under 标准误 is a standard error.
