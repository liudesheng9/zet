# Post-Digest Model Passes Report: `berry1994estimating`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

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

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ25\berry1994estimating\`.

**Source divisions** (`book.zh.md`): 题头与摘要; 1. 引言; 2. 先前关于差异化产品寡头垄断的实证模型; 3. 模型; 4. 基于平均效用水平的估计; 5. 密度参数的估计; 6. 定价方程与供给端; 7. 替代估计方法; 8. 蒙特卡罗实验; 9. 扩展; 10. 结论; 附录 (逆市场份额函数); 参考文献. No section has subsections.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 1. 引言 (with 题头与摘要; structure Card `1|f`) | 7 |
| 2 | 2. 先前关于差异化产品寡头垄断的实证模型 (formal Model Card `2|b`, 11 Cards) | 16 |
| 3 | 3. 模型 (formal Model Card `3|b`, 31 Cards) | 40 |
| 4 | 4. 基于平均效用水平的估计 | 9 |
| 5 | 5. 密度参数的估计 | 6 |
| 6 | 6. 定价方程与供给端 | 6 |
| 7 | 7. 替代估计方法 | 7 |
| 8 | 8. 蒙特卡罗实验 (formal Model Card `8|b`, 11 Cards; 2 Findings) | 18 |
| 9 | 9. 扩展 (concept Model Card `9|b`, 5 Cards) | 11 |
| 10 | 10. 结论 | 4 |
| 11 | 附录 | 7 |
| 12 | 术语表 | 81 |
| 13 | 参考文献 | 25 |

231 Cards before, 238 after: seven new section Cards (§2, §3, §5, §6, §8, §9, 附录). No demotes.

**Crossers and how they were settled.** All four digest groups were crossers.
- Group 1 (old `1`) held 摘要, §1, §2 and §3 in one chain: 摘要/§1 (`1|c..1|c|2`) stays under the old lead, rewritten as §1. §2 (old `1|c|3..1|c|4`) and the constant-elasticity Model Card (old `1|d`, source s02) went under a new §2 Card. §3 (old `1|c|5..1|c|10`) and the main inversion Model Card (old `1|e`, setting (2)–(9) of §3) went under a new §3 Card. The structure Card `1|f` stays under §1.
- Group 2 (old `2`, now `4`) held §4, §5 and §6: §4 (`4|a..4|a|3`) stays under the old lead; §5 (old `2|a|4..2|a|7`) and §6 (old `2|a|8` with its three examples) went under new §5 and §6 Cards.
- Group 3 (old `3`, now `7`) held §7, §8 and §9: §7 stays under the old lead; §8 (old `3|a|5..3|a|7`) and the Monte Carlo Model Card (old `3|b`) went under a new §8 Card; §9 (old `3|a|8` with its four extension notes) and the concept Model Card (old `3|c`) went under a new §9 Card.
- Group 4 (old `4`, now `10`) held §10 and 附录: §10 stays under the old lead; the appendix chain (old `4|a|3..4|a|7`) went under a new 附录 Card.
- Findings: the two Table 1 Findings (old `3|d`, `3|e`) now stand beside the Table 1 note → `8|a|2|a|a`, `8|a|2|a|b`. Their `来源` lines named the old group Card (now §7) and now read `来源：[[berry1994estimating]] §8`.

**Leads written** (all `rewrite`): `1`–`11` (each a summary with `本节卡片：`, since no section has subsections); the root index and the structure Card `1|f` rewritten to the new top line.

**Source corrections**: none needed. Checked against the source: Table 1 (α true 1: OLS .726 / IV .995 at $\sigma_{\xi d}=1$, OLS .181 / IV .979 at $\sigma_{\xi d}=3$; 100 samples of 500 duopoly markets).

**Gates**: `check.mjs`: top line only, `231 Cards before, 238 now` (the seven new section Cards); `zt-check --tree berry1994estimating`: no fault; `term-link -Step relink`: cards_changed 1, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2027-01-01).** The 另见 Links of the Cited list now point at the section Card that holds the cited passage (map: `D:/zt-digest/_post/econ25/cited/berry1994estimating/map.json`, section level, since the paper has no subsections; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 8519). 88 place lines read in 24 Cited Cards: 69 retargeted, 19 already on the right section, 0 kept as finer, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (taken by the main session before the batch). Heads after Stage 1: `berry1994estimating/2|b`, `berry1994estimating/3|b`, `berry1994estimating/8|b`, all formal Model Cards. No game of the usual kind in 2|b and 8|b, so their Model Card figures follow the econometric form (order of estimation, causal and selection structure, a formal axis chart of the estimator's behaviour).

| Head | Module | Figures | 直觉 written |
| --- | --- | --- | --- |
| `2|b` | `modules/berry1994estimating-2_b.mjs` | 3: Model Card (估计顺序; 因果与选择结构; $N^2$ vs $N$ elasticities on a log axis with an $N$ slider, Bresnahan 1987 point $N=100$, 10,000), `|a` (terms of eq. (1) and a 3-good $\eta_{jk}$ matrix), `|a|b` (price vector and error allowed to move together, both entering eq. (1)) | 0 (digest 直觉 right and complete, kept) |
| `3|b` | `modules/berry1994estimating-3_b.mjs` | 5: Model Card (game + players' problems + 5-step estimation; causal structure with instruments and the pricing feedback; nested-logit markup (33) against $\sigma$ with a $\bar s_{j/g}$ slider next to the logit markup (31), drawing values $\alpha=1$, $s_j=0.1$ stated), `|a` (utility decomposition, shares to pricing (6)–(9), choice split), `|a|b` (independent markets, mean independence, $s_j=q_j/M$), `|a|c` ($\delta_o=0$ number line, $c_j=\bar c+\omega_j$), `|a|d` (share monotonicity and limits, logit example with a $\delta_k$ slider) | 0 (kept) |
| `8|b` | `modules/berry1994estimating-8_b.mjs` | 5: Model Card (DGP and estimation order in 7 steps; causal and selection structure; $\hat\alpha$ OLS/IV means ±1 SE from Table 1 at $\sigma_d=1,3$ against the true value), `|a` (utility and log-cost decompositions, choice split), `|a|b` (table: distribution, enters utility/cost, observed or not), `|a|c` (variance split $\beta_x^2+\sigma_d^2$ = 5 and 13, share $\sigma_d^2/(4+\sigma_d^2)$ with the two scenarios), `|a|1|a` (digest hand-drawn dot chart rebuilt with the kit: three plots of Table 1 means ±1 SE with dashed true values) | 0 (kept) |

13 figures, 0 new 直觉 (every owned 设定/假设 card already had a complete digest 直觉; no 定义 parts). No 解读 or Claude explanation card.

**Gates**: `zt-check --model <head> --charts`: 2|b 3 charts, 3|b 5, 8|b 5; each 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model <head>` (light and dark): 0 lint faults, 0 render failures on all three. `qa-box.mjs --key berry1994estimating`: 0/13 charts faulty. `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `check-settings.mjs`: all three `settings: all in the setting part, as a dependency tree` (advice lines only, pre-existing, in chapter and limit text).

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 1 | 2 |
| `3\|b` | formal | `3\|b\|c` | 7 | 1 |
| `8\|b` | formal | `8\|b\|c` | 2 | 1 |
| `9\|b` | concept | `9\|b\|b` | 0 | 2 |

20 cards in all. Gate: `explain-model.mjs check` 4 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass, except two chart lines whose baseline run read a changing view (after the pass: 3|b 5 charts, 8|b 5 charts, 0 lint faults, 0 without a figure or a full 直觉) (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|b`: the 关联 line called `2|b` a homogeneous-goods supply-demand benchmark; `2|b` is the market-level constant-elasticity demand system for N differentiated goods (Section 2, eq. (1)) with N² price elasticities. The line now says so and states that this model replaces it with discrete-choice utility and share inversion to cut the parameter dimension.
