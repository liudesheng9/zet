# Post-Digest Model Passes Report: `berry1995automobile`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 16 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ23\berry1995automobile\`.

**Source divisions** (`book.zh.md`): 标题与摘要; 1. 引言 (with the unnumbered subsections 汽车行业 and 文章结构概览); 2. 理论：效用与需求 (preamble, 2.1–2.3); 3. 成本函数与多产品企业的定价问题; 4. 工具变量; 5. 估计算法 (preamble, 5.1–5.2); 6. 计算 (preamble, 6.1–6.5); 7. 数据与结果 (7.1–7.4); 8. 应用、问题与拓展 (8.1–8.2); 作者单位 (`以及`); 附录 I：压缩映射; 参考文献.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 1. 引言 (with 摘要, 汽车行业, 文章结构概览; structure Card `1|d`) | 9 |
| 2 | 2. 理论：效用与需求 (formal Model Card `2|b`, 41 Cards) | 57 |
| 3 | 3. 成本函数与多产品企业的定价问题 | 5 |
| 4 | 4. 工具变量 | 4 |
| 5 | 5. 估计算法 | 16 |
| 6 | 6. 计算 | 16 |
| 7 | 7. 数据与结果 (empirical Model Card `7|a`, 73 Cards; 22 Findings) | 130 |
| 8 | 8. 应用、问题与拓展 (with the author-affiliation Card `8|c`) | 6 |
| 9 | 附录 I：压缩映射 | 4 |
| 10 | 术语表 | 138 |
| 11 | 参考文献 | 54 |

439 Cards before, 440 after: one new section Card (§4). No demotes.

**Crossers and how they were settled.**
- Group 1 (old `1`) held 摘要, §1 with its two unnumbered subsections, and the §2 preamble: the 摘要/§1 chain stays under the old lead, rewritten as §1; 汽车行业 (`1|b`) and 文章结构概览 (`1|c`) became Side branches of §1. The §2 preamble note (old `1|c|6`, with footnotes 2–3) and the formal BLP Model Card (old `1|d`, whose setting is the §2 utility and share integral) moved to §2 → `2|a`, `2|b`.
- Group 2 (old `2`) held §2.1–2.3 in one chain: cut into three subsection branches `2|c`, `2|d`, `2|e`.
- Group 3 (old `3`) held §3, §4 and the §5 preamble: §3 stays under the old lead; §4 (old `3|a|3..3|a|4`) went under a new §4 Card; the §5 preamble (old `3|a|5..3|a|8`) went to §5.
- Group 4 (old `4`, now `5`) held §5.1, §5.2 and the §6 preamble: §5.1 and §5.2 became the branches `5|b`, `5|c` of §5; the §6 preamble (old `4|a|8..4|a|9`) went to §6.
- Group 5 (old `5`, now `6`) held §6.1–6.3: cut into `6|b`, `6|c`, `6|d`. Group 6 (old `6`, now `7`) held §6.4, §6.5, §7.1–7.3: §6.4 and §6.5 went to §6 (`6|e`, `6|f`); §7.1, §7.2, §7.3 became `7|b`, `7|c`, `7|d`; the empirical Model Card (old `6|j`, it starts with the §7.1 data) is the first Side branch of §7 → `7|a`.
- Group 7 (old `7`, now `8`) held §7.4, §8.1, §8.2: §7.4 (old `7|a..7|a|11`) went to §7 as `7|e`; §8.1 and §8.2 stay under the old lead, rewritten as §8. Group 8 (old `8`, now `9`) held the author affiliations and 附录 I: the affiliation Card (old `8|a`) went to the end of §8, where the source prints it, and the appendix chain stays as `9|a..9|a|2`.
- Findings: the seven Table I Findings → `7|b|4|a..g`; the Table II price range → `7|b|5|a`; the §7.4 Findings beside the note that reports each number: cost coefficients `7|e|1|a..b`, ln(q) `7|e|2|a`, ω variance and ξ–ω correlation `7|e|3|a..b`, Table IV preference parameters `7|e|5|a..b`, Table V attribute elasticities `7|e|6|a..c`, α and price elasticities `7|e|7|a..c` (the 1990 price-elasticity Finding sits with the price-elasticity note `7|e|7`, not with `7|e|6` that its 印证 line named), Table VI `7|e|8|a`. The 印证 line of `7|e|7|c` now names `7|e|7`. Their `来源` lines, which named old group Cards that now hold §7 and §8, now read `来源：[[berry1995automobile]] §7.1` or `§7.4` (22 Cards).

**Leads written** (all `rewrite`): `1` §1, `2` §2, `3` §3, `4` §4, `5` §5, `6` §6, `7` §7, `8` §8, `9` 附录 I; the root index and the structure Card `1|d` rewritten to the new top line.

**Source corrections**: none needed. Checked against the source: Table I trends (72 → 150 models, nearly 50% price rise in the 1980s, MP$ 18.50 → 28.52, air 30.8%, domestic 93.2% → 68.2%, Japan 4.0% → 27.6%, size about −17%), Table II price range (3,393 and 68,597 dollars), ω share of about 22%.

**Gates**: `check.mjs`: top line only, `439 Cards before, 440 now` (the new §4 Card); `zt-check --tree berry1995automobile`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-30).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ23/cited/berry1995automobile/map.json`, note-level; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 8521). 134 place lines in 46 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

**Backup**: `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`.

**Head**: `berry1995automobile/2|b` (formal). **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\berry1995automobile-2_b.mjs`.

**Figures (11)**:
- `2|b` Model Card, three parts: (1) the game (characteristics given, firms set prices in a static multi-product Nash equilibrium, consumers choose, the researcher observes), the two players' problems, and the four estimation steps as a stepped sequence; (2) the causal structure from $x_j,\xi_j,w_j,\omega_j,\nu_i$ through $p$, $mc_j$, $\delta_j$, $\mu_{ij}$ to $s_j$, $Ms_j$, $\Pi_f$, with the instruments; (3) a formal axis chart computed from (2.5): cross-price derivatives of two equal-share cars (Yugo, Mercedes) with respect to the BMW price as the random-coefficient standard deviation $\sigma$ grows (stated drawing values), and the panels of what each chapter studies.
- `2|b|a`: discrete choice graph (2.1)–(2.2) and a 示意 split of consumers over the options.
- `2|b|a|b`: share vector inside the simplex (示意 split) and the four conditions of assumption 1.
- `2|b|a|c`: $U_{ij}=\delta_j+\mu_{ij}$, and a 示意 density of the marginal utility of characteristic $k$ with a slider for $\sigma_k$.
- `2|b|a|d`: marginal cost (3.1) and profit (3.2) graph, and a firm's product set.
- `2|b|a|e`: mean independence graph and the table of what $z$ includes.
- `2|b|a|f`: from $\theta_0,P_0$ to $s^0$, $s^n$ and the sample moment $G_J$.
- `2|b|a|f|a`: exchangeability as a reordering that keeps $f[J]$.
- `2|b|a|g`: nested utility (6.1), the four computation steps, and a 示意 log-normal income density.
- `2|b|a|4|c`: the digest's hand-drawn four-step chart rebuilt with the kit (same message: four steps and the Nelder-Mead loop).
- `2|b|a|5|a`: the digest's hand-drawn contraction chart rebuilt as a formal axis chart: the operator $f(\delta)=\ln s_j+\ln(1+e^\delta)$ for one product without interaction terms, the 45° line, the cobweb iterates and the unique fixed point, with a slider for $s_j$.

**直觉**: 0 written. The digest's 直觉 sections on all eight owned setting and assumption cards are right and complete and were kept. No 定义 part in the model.

**Gates**: `zt-check --model "berry1995automobile/2|b" --charts`: 11 charts in 41 cards, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key berry1995automobile`: 0/11 charts faulty. `check-settings.mjs`: all in the setting part, as a dependency tree (advice only: `H|a`, `H|a|c`, `H|a|f` state 11 things each, which predates this pass). `term-link -Step relink`, then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 17 | 2 |
| `7\|a` | empirical | `7\|a\|e` | 2 | 5 |

28 cards in all. Gate: `explain-model.mjs check` 2 models, 28 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `7|a|a|3|e`: Table III prints the IV logit price coefficient -0.216(0.123); the card copies it, gives 0.123 as the standard error, says the table has no stars and does not call the estimate significant. The statement that the absolute value more than doubles the OLS 0.089 is true (ratio 2.43).
- **Left as it is:** `7|a|a|7|c` (notgiven list): footnote 29 reports the demand-only and 22-firm-dummy specifications in words only (point estimates close to Table IV, much larger standard errors) and prints no numbers, so '原书未报告具体数值' is true.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey berry1995automobile` then `-PlanOnly`: `ok  berry1995automobile changed 25 added 75 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
