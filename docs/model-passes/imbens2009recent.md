# Post-Digest Model Passes Report: `imbens2009recent`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 4 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** Title page; §1 引言; §2 鲁宾因果模型 (2.1–2.3); §3 被估量与假设检验 (3.1–3.4); §4 随机实验 (4.1, 4.2); §5 无混淆性条件下的估计与推断 (5.1–5.13, with 5.10.1 and 5.10.2); §6 基于不可观测变量的选择 (6.1 边界法; 6.2 敏感性分析 with 6.2.1, 6.2.2; 6.3 工具变量 with 6.3.1, 6.3.2; 6.4 断点回归设计 with 6.4.1–6.4.5; 6.5 双重差分方法 with 6.5.1–6.5.6); §7 多值处理与连续处理 (7.1; 7.2 with 7.2.1; 7.3; 7.4); §8 结论; 参考文献. The headings from 6.3.2 on are printed one level too high in the source file; the numbering decides the level. No appendix.

**Top line (Cards).** 1 §1 引言 (10) · 2 §2 鲁宾因果模型 (30) · 3 §3 被估量与假设检验 (11) · 4 §4 随机实验 (44) · 5 §5 无混淆性 (92) · 6 §6 基于不可观测变量的选择 (164) · 7 §7 多值与连续处理 (40) · 8 §8 结论 (1) · 9 术语表 (219) · 10 参考文献 (314).

**Model Cards (address, level, Cards).** Each is filed where its source starts: inside the subsection head when it lies in one subsection, else as a Side branch of the division right after the subsection where it starts.
- §2: `2|b` (level 2, 21; §2–§3).
- §3: `3|d|a` (level 3, 4; §3.4).
- §4: `4|c|a` (level 3, 14; §4.2), `4|c|2|a` (level 4, 20; Table 1).
- §5: `5|c` (level 2, 19; §5.1–§5.2, §5.10.2), `5|f` (level 2, 28; §5.3–§5.9), `5|o` (level 2, 16; §5.11–§5.12).
- §6: `6|b|a` (level 3, 13; §6.1), `6|c|c` (level 3, 14; §6.2.1–§6.2.2), `6|d|c` (level 3, 19; §6.3.1–§6.3.2), `6|e|b` (level 3, 21; §6.4–§6.4.2), `6|f|b` (level 3, 18; §6.5–§6.5.2), `6|f|g|a` (level 4, 14; §6.5.5), `6|f|h|a` (level 4, 9; §6.5.6).
- §7: `7|c` (level 2, 15; §7.1–§7.2), `7|f` (level 2, 13; §7.3–§7.4).

**Crossers.**
- Old group 1 held §1, §2 and §3 in one Direct chain: split into top Cards 1, 2 and 3, one Side branch per subsection.
- Old group 4 held the §6 preamble, §6.1, §6.2, §6.3 and the §6.4 preamble: split into the §6 Side branches 6.1, 6.2 and 6.3. The §6.4 preamble chain (`4|a|20`–`4|a|21`) went to §6.4.
- Old groups 5 and 6 held §6.4.1–§6.4.3 and §6.4.4–§6.4.5 plus the §6.5 preamble (`6|a|6`): joined in §6.4, and the preamble went to §6.5.
- Old groups 7 and 8 held §6.5.1–§6.5.3 and §6.5.4–§6.5.6: joined in §6.5.
- Old group 9 held §7 and §8: the conclusion note `9|a|10` became top Card 8.
- The three Finding Cards of §4.2 now stand beside the Table 1 note `4|c|2`.

**Leads.** Rewritten (old group summaries): 1 (§1), 4 (§4), 5 (§5), 6 (§6), `6|e` (§6.4, old group 5), `6|f` (§6.5, old group 7), 7 (§7, old group 9). The group summaries of old groups 6 and 8 covered only parts of §6.4 and §6.5, so they were rewritten as the leads of §6.2 (`6|c`) and §6.3 (`6|d`). New summary Cards (demote): 2 (§2, old head `2|a`), 3 (§3, old head `3|a`), `5|m` (§5.10, old head `5|m|a`), `7|d` (§7.2, old head `7|d|a`); 922 Cards became 926. Top Card 8 kept its title "8. 结论：……" and body. The structure Card `1|b` and the root index are rewritten to the new top line.

**Source corrections.** None. The leads' numbers (8 training experiments in Table 1; 185 NSW and 15,992 CPS units, 4 of 10 covariates over 1 standard deviation; 370 after matching) were read from the notes and checked against §4.2 and §5.10.

**Gates.** `check.mjs`: "922 Cards before, 926 now" (the four new summaries), top line as above, no fault. `zt-check --tree imbens2009recent`: "no fault". Relink: `ok` true, `complete` true, `cards_changed` 0, `cards_refused` 0. PlanOnly: the same.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source file named in `cited/plan.json` (3,431 lines), not `book.zh.md`. `map.json` maps each heading to its subsection Card, and the preamble of a division with subdivisions to the division's lead. 991 place lines in all: 271 retargeted in 99 Cards (the largest moves: 74 lines of §6.4 from `6` to `6|e`, 40 of §6.5 from `6|c` to `6|f`, 30 of §7.2 from `7` to `7|d`), 208 already right (§1, §4, §5 preambles), 0 kept as finer, and 512 lines without a 另见 Link got one (175 Cards). 1 prose line without a line number was kept. After the edits: relink `cards_changed` 0, `complete` true, `cards_refused` 0. PlanOnly: the same. `zt-check --tree`: "no fault".

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Three agents (ill-B1, ill-B2, ill-B3) illustrated the formal models of this book; each subsection below is one agent's share. The term-link relink of the book runs in the main session after all three finish.

### ill-B3: 6|e|b, 6|f|b, 6|f|g|a, 6|f|h|a, 7|c, 7|f

All six are econometric estimators (no game). Each Model Card figure has three parts: (1) the order of identification and estimation, (2) the causal and selection structure, (3) a formal axis chart of how the bias or the estimator's behaviour moves with a parameter. Modules in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`.

- `6|e|b` RD, `imbens2009recent-6_e_b.mjs`: 4 figures. Model Card; `|a` (SRD/FRD treatment probability); `|a|b` (continuous potential-outcome regressions, τ_SRD at c); `|a|c` (probability jump and the monotone types). 直觉: 3 kept from the digest. Part 3: h_opt against N from the printed bandwidth formula (C_K = 2.70), sliders p, curvature, σ².
- `6|f|b` DID, `imbens2009recent-6_f_b.mjs`: 3 figures. Model Card; `|a` (four cell means of (33)); `|a|b` (constant additive effect, error table). 直觉: 2 kept. Part 3: Var(τ̂_DID) = 4σ_η² + 4σ_ν²/N_gt against cell size, slider σ_η².
- `6|f|g|a` CIC, `imbens2009recent-6_f_g_a.mjs`: 3 figures. Model Card; `|a|a` (h_0(u,0), h_0(u,1)); `|a|a|b` (U given G densities). 直觉: 2 rewritten (the old ones held a Link and 补 notes). Part 3: CIC against DID counterfactual mean as h_0 rescales (example DGP), slider μ.
- `6|f|h|a` synthetic control, `imbens2009recent-6_f_h_a.mjs`: 3 figures. Model Card; `|a|a` (group × period table); `|a|a|b` (simplex, convex hull). 直觉: 2 rewritten (the old ones held a Link and 补 notes). Part 3: pre-period fit and counterfactual against λ_0 (two example donors).
- `7|c` GPS, `imbens2009recent-7_c.mjs`: 3 figures. Model Card; `|a` (multi-valued and continuous levels); `|a|b` (weak against strong unconfoundedness). 直觉: 2 kept, and the 定义 `|a|c` kept. Part 3: naive dose comparison against E[Y(w)], sliders ρ, c (example DGP).
- `7|f` IV / control function, `imbens2009recent-7_f.mjs`: 3 figures. Model Card; `|a` (triangular system); `|a|b` (strict monotonicity in η). 直觉: 2 kept. Part 3: plim of the W coefficient without η against Corr(η, ε), slider π (linear example).

19 figures; 4 直觉 rewritten, 10 kept (9 setting/assumption cards, 1 定义). Example values the paper does not give are marked 示例 in each figure.

**Gates.** `zt-check --model <head> --charts` for each head: 0 lint faults, 0 cards without a figure, 0 without a full 直觉 (6|e|b: 4 charts in 21 cards; 6|f|b: 3 in 18; 6|f|g|a: 3 in 14; 6|f|h|a: 3 in 9; 7|c: 3 in 15; 7|f: 3 in 13). `verify.mjs --model <head>`: 0 lint faults, 0 render failures, light and dark, for all six. `qa-box.mjs --key imbens2009recent`: 0 / 42 charts faulty. `check-settings.mjs <head>`: "settings: all in the setting part, as a dependency tree" for all six (only advice lines from chapter cards, unchanged). A rerun of `apply.mjs` prints `same` for every card.

### ill-B2: 5|f, 5|o, 6|b|a, 6|c|c, 6|d|c

Five formal econometric Model Cards, written with `scripts/apply.mjs --write` under `lockrun.mjs imbens2009recent`. These models have no game, so each Model Card figure has three parts: the order of estimation or of identification, the causal and selection structure, and one formal axis chart computed from the model's own formulas.

| Head | Module | Figures | 直觉 |
| --- | --- | --- | --- |
| `imbens2009recent/5|f` | `modules\imbens2009recent-5_f.mjs` | 3: Model Card (估计顺序; 选择结构与三条通道; 式 (17) 的逆概率权重 $1/e$、$1/(1-e)$ 与 $\sqrt N\cdot N^{-1/K}$ 匹配偏误阶，$K$ 滑块), `|a` (μ0、μ1 与 τ(x)，示意; 线性加权型), `|a|b` (无混淆图; 重叠性分配概率，示意) | 2 kept (digest) |
| `imbens2009recent/5|o` | `modules\imbens2009recent-5_o.mjs` | 3: Model Card (检验顺序; 组别偏误结构; $\tau(x)=c+a(x-\tfrac12)$ 与 (30)/(31)，作图形式), `|a` (各组观测/缺失的潜在结果表), `|a|b` ((24)⇒(23) 与 (29) 两行) | 2 kept |
| `imbens2009recent/6|b|a` | `modules\imbens2009recent-6_b_a.mjs` | 3: Model Card (识别与推断顺序; 已知与缺失成分; 按闭式算出的 $\tau_l,\tau_u$ 对 $\mathrm{pr}(W_i=1)$，两均值滑块，1.645 与 1.96 区间数轴), `|a|a` (8 成分表), `|a|a|b` (两个反事实期望的 $[0,1]$ 数轴) | 2 kept |
| `imbens2009recent/6|c|c` | `modules\imbens2009recent-6_c_c.mjs` | 3: Model Card (两种方法的步骤; $U_i$ 的选择结构; 优势比界允许的 $e(x_j)$ 带，$\Gamma$ 滑块，1.5 与 10 为原文例子), `|a|a` ($U_i$ 条件独立图与伯努利分布，示意), `|a|a|b` (参数约束链与 $[1/\Gamma,\Gamma]$ 数轴) | 2 kept |
| `imbens2009recent/6|d|c` | `modules\imbens2009recent-6_d_c.mjs` | 4: Model Card (识别顺序; 工具与潜类型结构; 潜单指标下依从者带、$\tau_{\mathrm{LATE}}$ 与 $\tau_{\mathrm{PATE}}$，MTE 形状为作图所设), `|a|a` (四类依从类型表), `|a|a|b` (联合独立与排他性图), `|a|a|c` (违抗者划去与表 4) | 3 kept |

Totals: 16 figures (5 Model Cards, 11 setting cards), 0 new 直觉 (the 11 digest 直觉 sections were read and kept as right and complete), no 定义 part in these models, no 解读 card written.

Gates (real output):
- `zt-check --model <head> --charts`: 5|f "3 chart(s) in 28 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉"; 5|o "3 chart(s) in 16 card(s); 0 …; 0 …; 0 …"; 6|b|a "3 chart(s) in 13 card(s); 0 …"; 6|c|c "3 chart(s) in 14 card(s); 0 …"; 6|d|c "4 chart(s) in 19 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉".
- `verify.mjs --model <head>`: all five "0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉", light and dark PNGs read.
- `qa-box.mjs --key imbens2009recent`: "39 chart(s) in 39 card(s) … charts with a fault: 0 / 39" (includes the sibling batches' charts at that time).
- `check-settings.mjs <head>`: all five "settings: all in the setting part, as a dependency tree" (advice lines only, all in chapter cards that this batch did not touch).
- Term-link relink: not run by this batch; the main session runs it after ill-B1, ill-B2 and ill-B3 finish.

### ill-B1: 2|b, 4|c|a, 5|c

Three formal Model Cards, written with `scripts/apply.mjs --write` under `lockrun.mjs imbens2009recent`. These models have no game: each Model Card figure has the order of the framework or test, the causal and selection structure, and one formal chart computed from the model's own formulas or the paper's table.

| Head | Module | Figures | 直觉 |
| --- | --- | --- | --- |
| `imbens2009recent/2|b` | `modules\imbens2009recent-2_b.mjs` | 4: Model Card (框架顺序; 三类分配机制的结构与表; 结果卡例子 $Y(0)\sim U[0,1]$、$Y(1)=Y(0)^2$ 下精确算出的 $\tau_q=q^2-q$ 与 $\tilde\tau_q=(q^2-1)/4$，$q=0.5$ 处 −0.25 与 −3/16; 四类平均被估量表), `|a` (潜在结果与“？”缺失表、实现映射), `|a|b` (无交互：他人处理被划去), `|a|c` (给定 $X_i$ 的条件独立图) | 6 kept (3 setting cards, 定义 `|a|e`, `|a|f`, `|a|g`) |
| `imbens2009recent/4|c|a` | `modules\imbens2009recent-4_c_a.mjs` | 3: Model Card (精确检验六步; 随机来源结构; $N=8$、处理 4 人时枚举 70 种分配得到的平均秩差精确分布与双侧 $p$ 值，$|T|=4$ 时 $p=2/70$，$N$ 与人数为示例), `|a|a` (固定与随机的有限总体表), `|a|a|b` (4 人中 2 人完全随机化的分配概率表示例、无交互) | 2 kept |
| `imbens2009recent/5|c` | `modules\imbens2009recent-5_c.mjs` | 4: Model Card (识别到截尾的顺序; 经 $e(X_i)$ 的选择结构; 方差权重 $1/[e(1-e)]$ 与原文阈值 0.0914、经验法则 0.10; 表 3 五个协变量截尾前后标准化差 $N=496\to388$), `|a` (设定对象图与恒定效应回归链), `|a|b` (无混淆图与被排除的混杂通道), `|a|c` (满足与违反重叠的 $e(x)$，示意) | 2 kept, 1 rewritten (`|a`: 怎样进入模型 held two card Links and was over 80 characters) |

Totals: 11 figures (3 Model Cards, 8 setting cards); 直觉 10 kept, 1 rewritten; no 解读 card written.

Gates (real output):
- `zt-check --model <head> --charts`: 2|b "4 chart(s) in 21 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉"; 4|c|a "3 chart(s) in 14 card(s); 0 …; 0 …; 0 …"; 5|c "4 chart(s) in 19 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉" (after the 直觉 rewrite; the first run showed 2 lint faults on `|a`).
- `verify.mjs --model <head>`: all three "0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉", light and dark PNGs read.
- `qa-box.mjs --key imbens2009recent`: "charts with a fault: 0 / 46" (all three batches' charts at that time).
- `check-settings.mjs <head>`: all three "settings: all in the setting part, as a dependency tree" (advice lines only, in chapter cards).
- Term-link relink: not run by this batch; the main session runs it after all three batches.

**Stage 2 relink (main session, after ill-B1, ill-B2 and ill-B3).** `zt-digest term-link -Step relink -CitationKey imbens2009recent`: 2 cards changed, 8 links added, 0 refused. PlanOnly: `cards_changed` 0, `complete` true, `cards_refused` 0. Across the three batches: 46 figures on 14 formal heads, `qa-box` 0 / 46 charts faulty.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 5 | 4 |
| `3\|d\|a` | concept | `3\|d\|a\|b` | 0 | 1 |
| `4\|c\|2\|a` | empirical | `4\|c\|2\|a\|d` | 1 | 2 |
| `4\|c\|a` | formal | `4\|c\|a\|c` | 2 | 1 |
| `5\|c` | formal | `5\|c\|c` | 7 | 0 |
| `5\|f` | formal | `5\|f\|c` | 11 | 1 |
| `5\|o` | formal | `5\|o\|c` | 6 | 0 |
| `6\|b\|a` | formal | `6\|b\|a\|c` | 2 | 1 |
| `6\|c\|c` | formal | `6\|c\|c\|c` | 4 | 0 |
| `6\|d\|c` | formal | `6\|d\|c\|c` | 8 | 0 |
| `6\|e\|b` | formal | `6\|e\|b\|c` | 8 | 0 |
| `6\|f\|b` | formal | `6\|f\|b\|c` | 6 | 0 |
| `6\|f\|g\|a` | formal | `6\|f\|g\|a\|c` | 4 | 1 |
| `6\|f\|h\|a` | formal | `6\|f\|h\|a\|c` | 2 | 0 |
| `7\|c` | formal | `7\|c\|c` | 4 | 2 |
| `7\|f` | formal | `7\|f\|c` | 1 | 4 |

104 cards in all. Gate: `explain-model.mjs check` 16 models, 104 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|c|2|a|a|4|b`, `4|c|2|a|a|4|c`, `4|c|2|a|a|4|d` and the Model Card `4|c|2|a` result table: the 值 came from the wrong rows of Table 1 (0.836 GAIN Alameda FET levels, 0.890 GAIN Alameda FET ranks, 0.805 WIN Arkansas FET ranks), and the column numbers were one off. The cards now give 0.013 (largest t-test vs FET (levels) gap, GAIN Los Angeles 0.544 vs 0.531, 表 1 第 5 列与第 6 列之差), 0.018 (GAIN San Diego, 表 1 第 7 列) and 0.024 (WIN San Diego, 表 1 第 7 列); the 量级 sentences that explained the wrong 摘录值 were removed. Table 1 columns: Program, Location, Controls, Treated, t-test (5), FET (levels) (6), FET (ranks) (7); paper s04.md:47-49 (English source line 489).
- **The paper's own statement, note added:** GAIN/WIN San Diego levels p-values swapped in the text (paper: WIN 0.068 -> 0.024, GAIN 0.136 -> 0.018; Table 1: GAIN 0.068, WIN 0.137) and the GAIN San Diego sample written as 4,779 while Table 1 gives 1,154 + 6,978 = 8,132 (English source lines 475, 491). The notes already stood in `4|c|2|a|a|4|b`, `4|c|2|a|a|4|c`, `4|c|2|a|a|4|d`, `4|c|2`, `4|c|2|a|a` and `4|c|2|b`; they were kept, no new note written.
- **Left as it is:** standard errors in `4|c|2|a|a|4|b`, `4|c|2|a|a|4|c`, `4|c|2|a|a|4|d` (notgiven list): Table 1 prints only p-values, no standard error and no t statistic, so 标准误：表中没有给出 is right.
- **Corrected:** `5|f|a|2|b|a` (stale list): the derivation said 假设 2（重叠性） twice while it links the model's only assumption card `5|f|a|b` (假设 1, unconfoundedness and overlap together); the paper numbers no assumptions. It now says `[[imbens2009recent/5|f|a|b]]` 中的重叠性 (the first edit wrote 假设 1 as plain text, which `check-settings.mjs` refuses as `cite`; the main session put the Link in its place).
