# Post-Digest Model Passes Report: `rodrik2004institutions`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=7, same_true=2, synced_terms=0 / 22 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (taken by the main session before the stage).
- Source divisions (`D:\zt-digest\rodrik2004institutions\book.zh.md`): 1. 引言 (with 首页 and 摘要); 2. 核心结果与稳健性 (2.1 数据与描述性统计, 2.2 核心设定下的 OLS 与 IV 结果, 2.3 稳健性检验); 3. 这意味着什么？ (a short opening, 3.1 工具变量不能替代理论, 3.2 制度质量的首要性并不意味着政策无效, 3.3 艰巨的工作仍在前方); 附录 A：实际开放度指标的问题 (opening, 初步考察, 理论问题, 经验证据); 附录 B：数据与来源. Tables and figures are printed in the text.
- Digest shape found: five groups. Group 1 held 引言 and §2.1 (one Model Card, six Findings); group 2 held §2.2 (one Model Card, fifteen Findings); group 3 held §2.3, §3.1 and §3.2 in one chain (three Model Cards, sixteen Findings); group 4 held §3.3 and the first half of 附录 A (one Model Card, four Findings); group 5 held the rest of 附录 A and 附录 B (one Model Card, four Findings).

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 1. 引言：制度质量胜过地理与一体化，是跨国收入差距的深层决定因素 (structure Card `1|k`) | 18 |
| 2 | 2. 核心结果与稳健性：控制制度后，地理与一体化对收入没有显著的直接效应 | 116 |
| 3 | 3. 这意味着什么？：工具变量不是理论，制度首要也不等于政策无效 | 49 |
| 4 | 附录 A：实际开放度叠加了价格水平，在原假设下产生虚假的正向偏误 | 55 |
| 5 | 附录 B：数据与来源：全文变量的定义与出处 | 7 |
| 6 | 术语表 | 88 |
| 7 | 参考文献 | 31 |

- Crossers and how they were settled: the five group Cards became the five division heads (group 1 → 引言, 2 → §2, 3 → §3, 4 → 附录 A, 5 → 附录 B; each joined the division where most of its own text belongs, or the only free one). §2.1 (`1|c|9`–`1|c|10`) moved under §2 as `2|b`; §2.2 became `2|c`; the §2.3 chain moved from group 3 to §2 as `2|d`; §3.1 and §3.2 were cut out of the group-3 chain as `3|a` and `3|b`; §3.3 moved from group 4 to §3 as `3|c`; 附录 A was split into its opening note `4|a` and its three parts `4|b` 初步考察, `4|c` 理论问题, `4|d` 经验证据 (the last one from group 5). All 45 Findings went beside the note each one supports (the note named in its own 印证 line), in their source order.
- Model Cards (address, level, size), none edited: `收入深层决定因素的因果网络（图 1）与双工具变量思路` (concept, 5) `1|d` → `1|d`, under 引言; `跨国人均收入决定因素的同时工具变量回归与稳健性检验` (empirical, 47) `2|b` → `2|a`, first Side branch of §2 (its data part is §2.1; its source line also names two sentences of §1); `工具变量与因果理论区分框架` (concept, 5) `3|b` → `3|a|a`, under §3.1; `政策流量—制度存量演化与收入增长回归模型` (formal, 11) `3|c` → `3|b|a` and `1970—1990 年代制度可变性与分年代第一阶段回归` (empirical, 16) `3|d` → `3|b|b`, under §3.2; `小型禀赋经济中名义开放度与实际开放度偏误模型` (formal, 16) `4|b` → `4|c|a`, under 理论问题; `实际开放度的价格水平分解与弱工具变量效力检验` (empirical, 18) `5|b` → `4|d|a`, under 经验证据.
- Leads: `rewrite` of all five group Cards: `1` (引言), `2` (§2 lead with 小节索引), `3` (§3 lead with 小节索引), `4` (附录 A lead with 小节索引), `5` (附录 B); no demote. The root index and the structure Card `1|k` were rewritten to the new top line.
- Sentences a move made false, corrected: the source lines of 25 Findings linked their old group Card with a section that the Card no longer holds (§2.1 Findings → old Card `1`, §2.3 Findings → old Card `3`, 附录 A Findings → old Card `5`); they now cite `[[rodrik2004institutions]]` with the same section label.
- Source corrections: none. Noted, not changed: `3|b|2` gives the 1990s settler-mortality coefficient as "0.86（原文如此）"; the Card already flags the source's sign.
- Gates: `check.mjs` → top line as above, `no fault`, no Card-count change; `zt-check --tree rodrik2004institutions` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links of the Cited list now point at the subsection Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/rodrik2004institutions/map.json`; line numbers are those of the bilingual source file named in the Cited plan). 82 place lines in 20 Cited Cards retargeted (2.1 → `2|b` 3, 2.2 → `2|c` 16, 2.3 → `2|d` 30, 3.1 → `3|a` 12, 3.2 → `3|b` 5, 3.3 → `3|c` 6, 附录 A → `4|a` 2, `4|b` 2, `4|d` 6), 56 already right, 0 kept as deeper Links, 0 without a line number. Place lines without a 另见 Link: 0. Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (taken by the main session before the stage).
- Heads (formal): `rodrik2004institutions/3|b|a`, `rodrik2004institutions/4|c|a`.
- Modules (in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`): `rodrik2004institutions-3_b_a.mjs`, `rodrik2004institutions-4_c_a.mjs`. The paper gives no numbers: the curves are computed from the models' own equations with the choices stated in each caption (示意).
- Figures: 7. `3|b|a` 3: Model Card (the derivation order from $\dot I=\sum\alpha_i p_i-\delta I$ and $\ln y=\beta I+u$ to the growth regression; the causal structure from past and current policy flows through $\dot I$ and $I$ to income level and growth, with the decay as feedback and the note on the level regression that controls for $I$; a policy reform traced through $I(t)=I_1+(I_0-I_1)e^{-\delta t}$ and $d\ln y/dt=\beta\dot I$ with a δ slider, and three result panels); `|a` the stock-flow "bath" (policy inflows weighted by α_i, decay outflow δI); `|a|b` the income-level equation and the excluded direct terms. `4|c|a` 4: Model Card (the model's order: endowments, world market, market clearing, the two measures, the cross-country regression; the causal structure in which T_i drives income and both measures and PN_i absorbs T_i only in ON_i; ON_i and OR_i against T_i under a σ slider, computed from the definition card and market clearing with CES demand of equal weights and N_i = PB = 1, and three result panels); `|a` one small endowment economy and the world market; `|a|b` two economies' spending split under fixed shares (示意) and the two restrictions; `|a|c` the two measures as numerator ÷ denominator, differing only in the price of the nontraded good.
- 直觉: 0 written; the 5 digest-written 直觉 sections (`3|b|a|a`, `3|b|a|a|b`, `4|c|a|a`, `4|c|a|a|b`, and the 定义 card `4|c|a|a|c`) were read and kept. The 判据 card `3|b|a|a|c` and the 均衡定义 card `4|c|a|a|d` got no figure (optional).
- Fix during the pass: the first `3|b|a` Model Card figure linked a note to `3|b|a|a|a|c` (a module address slip); zt-check reported `dead-target`; the note now opens the 判据 card `3|b|a|a|c`.
- Gates: `zt-check --model <head> --charts` → `3|b|a`: 3 chart(s) in 11 card(s), `4|c|a`: 4 chart(s) in 16 card(s); each 0 lint fault(s), 0 card(s) without a figure, 0 card(s) without a full 直觉. `verify.mjs --model <head>` → 0 lint fault(s), 0 render failure(s) (light and dark) for each. `qa-box.mjs --key rodrik2004institutions` → 0/7 charts faulty. `check-settings.mjs` → settings: all in the setting part, as a dependency tree, for each head. `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → the same.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|a` | empirical | `2\|a\|c` | 1 | 8 |
| `3\|a\|a` | concept | `3\|a\|a\|b` | 0 | 1 |
| `3\|b\|a` | formal | `3\|b\|a\|c` | 4 | 0 |
| `3\|b\|b` | empirical | `3\|b\|b\|c` | 1 | 3 |
| `4\|c\|a` | formal | `4\|c\|a\|c` | 4 | 1 |
| `4\|d\|a` | empirical | `4\|d\|a\|c` | 1 | 3 |

35 cards in all. Gate: `explain-model.mjs check` 7 models, 35 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `2|a|a|4|c`, `1|d|a|3` and the introduction note `1|c|6`: 'a two log-points rise in per capita incomes, or a 6.4-fold difference' is the paper's sentence (section 1; checked in the PDF). exp(2) ≈ 7.4 and 6.4-fold is about 1.86 log points. `2|a|a|4|c` now attributes the sentence to the paper; all three cards carry the note 「按 e^2≈7.4 计算，2 个对数点约合 7.4 倍，6.4 倍约对应 1.86 个对数点；原文如此」.
- **Left as it is:** `3|b|b|a|4|c`: the 1990s first-stage coefficient 0.86 is printed without a minus sign in the English text and in the PDF ('declines from −1.14 … −1.04 … and 0.86'), so it is the paper's own; the card already says 原文如此 and explains the likely missing minus sign.
