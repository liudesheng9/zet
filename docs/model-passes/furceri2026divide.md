# furceri2026divide: post-digest model passes

Owner: Xingtong Chen

Furceri et al. (2026), *Divide and Indebt: How Geoeconomic Fragmentation Affects Public Debt and Macro-Fiscal Stability* (IMF WP/26/239), IMEN1 queue paper 9. The digest run report is `complete: true` (Bridge rebuilt 2026-11-14, 48/48 verified). Post-digest sequence (`zt-post-digest`) on the live box at the owner's request (2026-11-21, "Post-digest Furceri"). The papers 6–10 record ([imen1-postdigest-6-10]) left Furceri and Das unstarted on 2026-11-15; this pass starts Furceri.

## Stage 1: fold

Date 2026-11-21, live box. Backup: `D:\zt\backups\zt-before-furceri2026divide-fold.sqlite3` (`VACUUM INTO`, integrity ok).

Survey before: 9 Model Cards (8 empirical, 1 formal), 9 candidate groups (no rests-on Link joined any two; `read` pairs only: 6|a→4|a, 6|a→7|a, 7|a→4|a/8|a/9|a, 8|a→4|a/7|a/9|a, 9|a→4|a, 10|a→6|a).

| Model Card | Section | Model | Surviving head | Reason |
|---|---|---|---|---|
| 6\|a | 结果（五种识别方案、稳健性、传导渠道） | fragmentation shock → public debt | 6\|a | empirical; holds the estimand (effect of a one-s.d. GFI structural shock on debt/GDP at horizons 0–4 in the 90-country panel), the data tree and the specification ladder; the largest card (64 parts), kept as head |
| 1\|c | 摘要 | same | 6\|a | the abstract's verbal version of the whole analysis: same estimand, same panel |
| 3\|a | 引言 | same | 6\|a | the introduction's verbal version of the whole analysis: same estimand, same panel |
| 4\|a | 数据与样本 | same | 6\|a | the data and sample (GFI, macro-fiscal variables, 90 countries 1990–2022) the model uses |
| 5\|a | 实证策略 | same | 6\|a | the first stage of the same estimator: the panel SVAR (recursive and external narrative instrument) that extracts the GFI innovation the local projections use |
| 7\|a | 异质性分析：策略 | same | 6\|a | heterogeneity: the smooth-transition interaction of the same shock in the same local projections |
| 8\|a | 异质性结果：收入与贸易敞口 | same | 6\|a | heterogeneity: income group and trade exposure, same shock, same panel |
| 9\|a | 集团与结构特征 | same | 6\|a | heterogeneity: geopolitical bloc, institutions, financial openness, same shock, same panel |
| 10\|a | 在险债务 | debt-at-risk (location–scale quantile regression) | 10\|a | own model: a different estimand (the conditional quantiles of future debt, location and scale effects, the 95th percentile); its location effect equals 6\|a's mean response, which its 对应 Link already states |

The book holds **2 models**: `6|a` (empirical) and `10|a` (level formal: the location–scale quantile framework with its result). The evidence settled every row by the skill's rules (heterogeneity, the identification first stage, the data and the verbal versions belong to the estimand's model; a different estimand is a model of its own), so the fold ran without a question to the owner.

### Fold (executed 2026-11-21, live box)

Method: the per-card fold script of the IMEN1 passes (`fold.mjs` with batch retry, driven by `drive.mjs`, this session's scratchpad), one Card per run: strip **结构**/**引入**, mask every Link to a Model Card or part, park the parts and the Direct idea chains beside the section anchor, retype (facet, emphasis core, level cleared), move the head `alone` into 6\|a's main line, return the parts, restore the body with the rename map. 5\|a, 4\|a, 3\|a and 1\|c went in that order `after 6|a|a`, so they stand in book order at the top of the main line; 7\|a, 8\|a and 9\|a went to its end. The Direct idea chains 3\|a\|1–10, 7\|a\|1–5, 8\|a\|1–8 and 9\|a\|1–7 moved to their section anchors as Side branches. No folded head had an **引入** line. All 7 runs returned ok.

| Former head | Now | Facet |
|---|---|---|
| 1\|c | 6\|a\|a\|1 | 第 1 章：文字版本：摘要的整项分析 |
| 3\|a | 6\|a\|a\|2 | 第 2 章：文字版本：引言的整项分析 |
| 4\|a | 6\|a\|a\|3 | 数据章：GFI、宏观财政变量与 90 国面板 |
| 5\|a | 6\|a\|a\|4 | 识别章：两阶段面板 SVAR 提取 GFI 冲击 |
| 7\|a | 6\|a\|a\|11 | 异质性章：平滑转移局部投影框架 |
| 8\|a | 6\|a\|a\|12 | 异质性章：收入组与贸易敞口 |
| 9\|a | 6\|a\|a\|13 | 异质性章：地缘政治集团与结构特征 |

The facets are placeholders for the restructure, which rebuilds the spine and its chapter names.

### Gate

- `model-survey.mjs`: 2 Model Cards, `6|a` (313 parts) and `10|a` (7 parts), exactly the decided heads.
- `check-model.mjs 6|a`: every former head is a part; 6 `forward` faults (the design 6\|a\|a\|1 and chapter 13 name their own later parts) and 7 `unanchored` chapter cards (the folded heads), loose 3: left to the settings and restructure passes, as in the earlier books. `check-model.mjs 10|a`: self-sufficient, loose 0.
- Tree 636 Cards before and after; `list_broken_links` empty.
- Term relink: 2 Cards, 4 Links.

## Stage 2: settings (strict)

Date 2026-11-21, live box, under `zt-model-settings`, done in one side session by scripts (no subagent, no DeepSeek job, so no DeepSeek cost). Backup: `D:\zt\backups\zt-before-furceri2026divide-settings.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). The moves and deletes of 6\|a ran as seven `apply_batch` tree batches, one per folded head (11, 12, 13, 1, 2, 4, 3; 11–28 items each), and one reorder batch; each batch was previewed, its `deleted` set compared with the intended set, and committed under the plan hash (`links_that_will_break` empty in all). One preview of the head-3 batch was refused before commit: deleting a main-line or Direct-chain card deletes every later card of its chain, so the chain tail was deleted first and the former data chapter was parked as a Side of the Model Card before its delete. Text ran as `edit_card` calls under `-Allow`. Before each text write a script compared the display formulas of the old and new bodies; every written card was read back and compared with the intended text (0 differences). No display formula and no equation number changed in a card that stays. No `card_locked`, `scope_refused` or `read_view_changed` error occurred. The Literature tree went from 636 Cards to 543: 95 Cards were deleted `into` the cards they restate, 2 were created (the quantile specification of 6\|a and the notation card of 10\|a).

### 6\|a (empirical)

After the fold each of the seven folded chapters carried its own build: a data card, a 变量表, a design with one to seven assumptions, a specification ladder, and its sub-chapters of estimates on the data card's Direct chain. All of it was dissolved into one data tree, one design and one specification ladder. Addresses below are those before the pass unless marked "now".

- **Deleted `into` the card each restates** (Links re-pointed): the seven data cards into the data card `6|a|a`; the seven 变量表 into `6|a|a|a`; the designs 1\|a\|1, 2\|a\|1, 4\|a\|1, 11\|a\|1, 12\|a\|1, 13\|a\|2 into the design (`5`, now `6|a|a|1`); the identification assumptions of chapters 1, 2 and 4 into 假设 1–6 (GFI ordered first, common slopes, instrument relevance and exogeneity, no direct fiscal effect of events, common global shocks absorbed; the abstract's 假设 4 "fiscal stress does not feed back" into 假设 1; the lag length $p=2$, 4\|a\|1\|b, into the baseline specification); the heterogeneity assumptions of chapters 12 and 13 into 假设 7–11 (common shock, year fixed effects, lagged state variable, smooth transition, steepness $\theta$); the restating specifications of chapters 1, 2 and 4 (baseline SVAR, LP, GFI last, global block first, IV-SVAR, corrected and placebo instrument, crisis controls, sign restrictions and mean group, without US and China, sub-components, macro-fiscal outcomes) into the ladder cards they restate; the three copies of (4) of chapters 1, 2, 12 and 13 into the tagged (4) of chapter 11; the income and exposure specifications of chapter 12 into those of chapter 11; the bloc specification of chapter 13 (IPD, median-centred) into the alignment specification; the measures of the instrument (1\|a\|c, 4\|a\|b), of GFI (3\|a\|c), of income (12\|a\|b), IDGDI (12\|a\|c) and IPD (13\|a\|b) into the kept measures; the samples 3\|a\|b and the descriptive estimates 3\|a\|3\|a–c into the sample card; the whole former data chapter 3 (head, design, the two descriptive specifications, chapters 0 and 1 with their estimates) into the data card and the two descriptive cards; 12\|a\|d into the sample-mean description. The quantile specifications of chapters 1 and 2 (1\|a\|2\|a\|b, 2\|a\|2\|a\|b) went into the setting card of 10\|a, the model the fold gave that estimand.
- **Moved, because no card held them:** the state-dependent ladder of chapter 11 (base (4) and the income, exposure, alignment and structural variants) under the linear LP as `6|a|a|2|a|a`; the channel and external-debt specifications of chapter 12 and the bloc channel specification of chapter 13 under their dimension; the WGI and KAOPEN specifications of chapter 13 under the structural variant; the joint five-function and the alternative-form specifications under the base (4); the heterogeneity assumptions 11\|a\|1\|a–e, 12\|a\|1\|f, 13\|a\|2\|d–f to the design as 假设 7–15; the measures of the state variables (11\|a\|b–e, 13\|a\|c–d), of fiscal and financial variables (3\|a\|d), the sample (1\|a\|b) and the income-group sample (12\|a\|e) into the data tree; Table A1 under the sample-mean description; the two limits cards of chapter 3 to the Model Card (`6|a|c`, `6|a|d`); the hypothesis card 13\|a\|1 to chapter 13 (now `6|a|a|12|a`); the sub-chapters of every kept folded chapter up into its first Side slot, ahead of its limits cards.
- **Main line**: data, design, baseline, then the folded chapters 1, 2 and 4 (now `|3`–`|5`), chapters 1–4 (`|6`–`|9`) and the three heterogeneity chapters (`|10`–`|12`). The former data chapter 3 no longer exists.

```
6|a|a    数据：1990—2022 年 90 国非平衡面板                       原始设定
├ a  变量表 (one table, 38 rows; one row names every written form of a letter)
├ b  样本：基准估计样本与国家名单 → b|a 样本：收入分组
├ c  测量：GFI;  d 测量：财政与金融变量;  e 测量：叙事工具
├ f  测量：收入水平 m^GDP;  g 测量：贸易敞口 m^IDGDI;  h 测量：地缘政治结盟 m^IPD (with the B.3 median centring)
├ i  测量：结构性特征 → i|a WGI, i|b KAOPEN
├ j  描述：碎片化与平均债务同向变动 (with the 补写 pairing of Figure 1)
└ k  描述：基准样本的债务均值 (with the 补写 sample moments) → k|a 表 A1
6|a|a|1  设计 (identification and heterogeneity; 13 threats)
├ a 背景；b–g 假设 1–6 (shock identification)
└ h–p 假设 7–15 (common shock, year FE, lagged state, smooth transition, θ, IPD distance, functional form, correlated states, differential not absolute)
6|a|a|2  规格：基准递归 SVAR (1)(2)
├ a 线性局部投影 (3)
│   ├ a 状态依赖局部投影 (4): a 收入 → a|a 渠道; b 贸易敞口 → b|a 外债, b|b 渠道; c 地缘政治结盟 → c|a 集团渠道;
│   │     d 结构性特征 → d|a WGI, d|b KAOPEN; e 五个转移函数联合; f 替代的状态依赖形式
│   └ b 位置—尺度分位数回归 (5) (new)
├ b GFI 排最后; c 全球区块居首; d IV-SVAR → d|a 置换安慰剂, d|b 剔除四起事件
└ e 符号约束; f 均值组; g 剔除美国与中国; h 危机控制; i 四个子成分; j 宏观财政模块 → j|a 收支子成分; k 其他冲击
```

- **Data tree text.** Every sample, measure and description now has a one-line summary, **起点** and **内容** (the check's `start` faults). The data card lists the state variables and the heterogeneity outcomes and carries the two cross-book Links of the deleted data chapter (velic2025inflation/4\|a, rotunno2026industrial/2\|b\|19). The IPD measure took the B.3 median centring and the Western-bloc reading; the income and IDGDI measures took the **直觉** of the chapter-12 copies.
- **Design and assumptions.** The design states the heterogeneity comparison (the cross-regime difference $b_{0}^{h,s}$), seven heterogeneity threats and links all fifteen assumptions. The nine moved assumptions were renumbered 7–15 (titles, facets, the opening `假设 N：`).
- **Ladder text.** The state-dependent base got its facet `规格：状态依赖局部投影 (4)`, a `依赖` line to the linear LP and **相对基准的改动** (year fixed effects and the smooth-transition interaction added to (3)). The WGI and KAOPEN variants now rest on the structural variant. The new quantile specification `6|a|a|2|a|b` carries the source's (5) byte for byte from the deleted chapter-1 copy; the seven estimates of the debt and growth distribution in the verbal chapters (`6|a|a|3`, `3|a|4|a`–`d`, `4|a|3|a`–`b`) now rest on it instead of on 10\|a's setting card.
- **补写 equations (owner rule: every stage of a two-stage system).** Each of the 14 specifications that use the SVAR shock in a second stage (the linear LP, the state-dependent base, its four dimension variants, the three channel variants, external debt, WGI, KAOPEN, the joint and the alternative-form specifications) now also writes the first stage, under the line `第一阶段（原书 §II.B.1 的式 (2)，本卡照录；$\mathrm{shock}_{t}=e^{GFI}_{t}$ 一式按 §II.B 与 §II.B.2 的正文补写）`:
  $$\boldsymbol{A}_{0}\boldsymbol{Y}_{i,t}=\boldsymbol{\gamma}_{i}+\sum_{j=1}^{p}\boldsymbol{A}_{j}\boldsymbol{Y}_{i,t-j}+\boldsymbol{e}_{i,t},\qquad \mathrm{shock}_{t}=e^{GFI}_{t}$$
  The quantile specification writes the same first stage above (5) (15 new 补写 equations). Carried byte for byte from deleted digest copies (each with its source paragraph named): the IV-SVAR's own §II.B.1 form, the instrument as the first VAR variable and the first-stage analogue $u^{GFI}_{i,t} = \rho \, u^{Z}_{t} + v_{i,t}$, $W_{i,t} = \mu_i + \sum_{j=1}^{p} \varphi_j W_{i,t-j} + u_{i,t}$, into `2|d`, with its placebo ($\tilde Z$, $W^{pl}$) and corrected-instrument ($Z^{*}$, $W^{*}$) forms into `2|d|a` and `2|d|b`; the Figure 1 pairing $\bar d_t$ into `j` and the Table A1 sample moments into `k`. The other deleted copies wrote the kept equations in another notation (plain against bold letters, $A_0Y^{L}$ for the GFI-last ordering, $\kappa_1 GFC_t+\kappa_2 COVID_t+\lambda GPR_{i,t}$ for $\boldsymbol{G}\boldsymbol{x}_{i,t}$); they were not carried, so one notation stays.
- The 变量表 was rewritten as one table of 38 rows; bold and plain forms of one letter share a row (`$\boldsymbol{Y}_{i,t}$、$Y_{i,t-j}$`), and the letters with several uses ($\tau$: year effects and quantile operator; $\pi$: IV coefficient and scale coefficient; $d$, $v$, $N$) name all of them. The **结构** section of the Model Card was rebuilt from the build order (all parts except estimates, tests, figures, tables and conversions; 99 lines).

### 10\|a (formal)

```
10|a|a   设定：面板上的条件分位数写成位置成分加尺度成分 (5)          原始设定
├ a  符号表与读法 (new; blocks: 面板与协变量, 分位数与分布, 位置与尺度系数, 术语)
└ b  假设：线性位置—尺度形式、扰动中位数为零、分位数分别估计 (from 10|a|a|1, main line)   ← 10|a|a
```

- The assumption left the main line, so the derivations and the result renumbered: 推导：位置成分 is now `10|a|a|1`, 推导：总效应 `|2`, 结果 `|3` (with its example `3|a` and growth variant `3|b`).
- The setting card is in the format **起点** (原始设定) / **设定** (nine items; $\tau_q$ definition and (5) byte for byte) / **直觉** / **说明**; its symbol and term tables went to the notation card (21 rows, 2 terms), which also covers the indices and $F_Y$, $inv$, $\mathbf{x}$. The assumption card is in the format **起点** / **假设** / **直觉** / **说明**. The derivation `10|a|a|1` cited the assumption as "假设卡的第二条" (`stated`); it now links `[[10|a|a|b]]`. The **结构** section names the notation card.

### Gate

- `check-settings.mjs furceri2026divide/6|a`: `settings: the data tree and the specification ladder are in place` (no fault, no advice line).
- `check-settings.mjs furceri2026divide/10|a`: `settings: all in the setting part, as a dependency tree` (no fault, no advice line; every `reads:` symbol is defined in the setting card).
- `check-model.mjs 6|a`: 219 members (13 main, 203 side, 3 off), loose 3; 4 `forward` faults (the verbal chapter 1 head `6|a|a|3` and chapter 13 head `6|a|a|12` name their own later parts) and 4 `unanchored` folded chapters (`6|a|a|4`, `|5`, `|10`, `|11`), so `self_sufficient` stays false. Left to the restructure, as after stage 1.
- `check-model.mjs 10|a`: 8 members, loose 0, `self_sufficient` true.
- `list_broken_links` (agent): empty, before and after the relink. Tree 543 Cards (636 − 95 deleted + 2 created).
- Term relink: `{"book":"furceri2026divide","applied":true,"rounds":1,"links_added":38,"cards_changed":11,"cards_refused":0,"ok":true,"links_repaired":0}`. Both settings checks and `list_broken_links` were rerun after it and stay clean.

### Open

1. 6\|a: the folded chapters keep their placeholder facets and stand after the ladder; the verbal chapters 1 and 2 (`6|a|a|3`, `|4`) and the identification chapter (`|5`) restate estimates of chapters 1–4 (`|6`–`|9`), and four of them are unanchored. The restructure builds the evidence spine and decides the merges.
2. 6\|a: `6|a|a|2|a|b` restates 10\|a's (5) in 6\|a's notation for the seven distribution estimates of the verbal chapters; stage 4 decides whether it becomes an **引入** of 10\|a, or whether those estimates move to 10\|a.
3. 6\|a: `2|d` keeps the digest's short form $\mathrm{shock}_{t}=\pi Z_{t}+\nu_{t}$ with a second stage on $\widehat{\mathrm{shock}}$ beside the source's internal-instrument form; the short form does not match §II.B.1 (the IRF comes from the augmented VAR, not from an LP on a fitted shock). It was kept because no display formula may change; the owner may decide to drop it.
4. 6\|a: two notations stay side by side in the ladder (bold $\boldsymbol{c}$, $\boldsymbol{Y}$ in (3) and the chapter-11 copies; plain $c$, $Y$ in the chapter-12 and 13 variants); the 变量表 names both.
5. 6\|a: the assumption numbers of the heterogeneity analysis changed (7–15); estimate and test cards that name an assumption by number in prose (not by Link) still use the old chapter-local numbers. The restructure should check them.

## Stage 3: restructure

Date 2026-11-21, live box, under `zt-model-restructure`, done in one side session by scripts (no subagent, no DeepSeek job, so no DeepSeek cost; chapter cards written by hand, estimate and test cards redrafted by a script that rebuilds each card in its role format and carries the facts of the merged duplicates). Backup: `D:\zt\backups\zt-before-furceri2026divide-restructure.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). 6\|a's moves and merges ran as three `apply_batch` tree batches (A: 31 moves; B: 32 deletes `into`; C: 27 deletes `into` and 5 reorders), 10\|a's as two (one `insert_card`; two moves and one reorder); each batch was previewed, its `deleted` set compared with the intended set, and committed under the plan hash (`links_that_will_break` empty in all). Text ran as `edit_card` calls under `-Allow` (6\|a: 96 + 6; 10\|a: 8); every written card was read back and compared with the intended text (0 differences). Before each write a script compared the display formulas and the `\tag` numbers of the old and new bodies, and checked that no image and no Link outside the chapter pointer lists was lost. After the pass the two models hold 61 display formulas (39 distinct) and 6 `\tag` numbers, as before; none of the deleted cards held a display formula. No estimate number was changed; numbers that only a deleted duplicate stated were carried into the card that kept the estimate. No `card_locked`, `scope_refused` or `read_view_changed` error occurred. The Literature tree went from 543 to 485 Cards (59 deleted `into` the cards that hold their content, 1 created: the chapter card of 10\|a).

### 6\|a (empirical): the evidence spine

```
6|a|a     数据 → |1 设计 (假设 1–15) → |2 规格：基准递归 SVAR (ladder as stage 2 left it)
6|a|a|3   第 1 章：直觉（摘要与引言）            ← 规格                     a 局限：引言只给摘要
6|a|a|4   第 2 章：主要估计（§II.C.1）           ← 规格                     a 图 2; b 基准递归 → b|a 换算; c 局部投影; d GFI 居末 → d|a 检验;
                                                                         e 全球区块居首 → e|a 检验; f IV-SVAR; g 引言的 1–3 个百分点 → g|a 检验;
                                                                         h 幅度比较 → h|a 图 3; i 子成分 → i|a 图 4; j 外部有效性
6|a|a|5   第 3 章：识别检验（§II.B.1）           ← 2|d, 第 2 章              a 检验：第一阶段; b, c 局限
6|a|a|6   第 4 章：稳健性（§II.C.2）             ← 规格, 第 2 章             a 表 1; b 符号约束; c 均值组 → c|a 检验; d 剔除美中 → d|a 检验;
                                                                         e 安慰剂 → e|a 检验; f 剔除四起事件 → f|a 检验, f|b 表 s13-2;
                                                                         g 危机控制 → g|a 检验, g|b 表 s13-3
6|a|a|7   第 5 章：传导渠道（§II.C.3）           ← 2|j, 第 2 章              a 图 8; b–g 产出、物价、总赤字、支出与收入、税种与支出类别、利差
6|a|a|8   第 6 章：状态依赖框架（§III.A）         ← 2|a|a, 第 2 章, 数据      a θ 的敏感性 → a|a 检验; b 局限
6|a|a|9   第 7 章：收入水平（§III.B.1）          ← 2|a|a|a, 第 6 章          a 图 10; b, c 估计; d 表 s13-4; e 发达与西方（引言）; f 图 11; g–i 估计; j 局限
6|a|a|10  第 8 章：贸易敞口（§III.B.2）          ← 2|a|a|b, 第 7 章          a 图 12; b, c 估计; d 图 13; e, f 估计
6|a|a|11  第 9 章：地缘政治集团（§III.B.3）       ← 2|a|a|c, 第 7 章          a 图 14; b 估计; c 表 s13-5; d 图 15; e–g 估计; h 局限
6|a|a|12  第 10 章：制度与金融开放（§III.B.4）    ← 2|a|a|d (d|a, d|b), 第 9 章  a 假说; b 图 16; c, d 估计
6|a|a|13  第 11 章：状态依赖的稳健性（§III.B.5）  ← 2|a|a, 第 10 章          a 图 17; b 联合 → b|a 检验; c 图 18; d 替代形式 → d|a 检验
6|a|a|14  第 12 章：债务分布与在险债务（§IV）     ← 2|a|b, 第 2 章            a 位置; b 尺度; c 在险债务 → c|a 换算; d 在险增长
6|a|b, c, d  局限 (Model Card side, unchanged place)
```

Network (`check-network.mjs`): 数据 → 设计 → 规格; under 规格 chapters 1, 2, 3, 4, 9, 10, 11; under 第 2 章 chapters 5, 6 and 12; 6 → 7 → 8. **分部** (new in the Model Card): 数据与识别 from `6|a|a`; 平均效应 from 第 1 章; 国家之间的差异 from 第 6 章; 债务分布的尾部 from 第 12 章.

- **Stage-2 open item 1 (the verbal and identification chapters) resolved.** The abstract chapter (former `|3`) became 第 1 章：直觉. Its **直觉** states the paper's question in three layers, the data and the two identifications; its **本章估计** are pointer lines from each statement of the abstract and the introduction to the estimate card that gives it (no premise; the chapter rests on the baseline specification only). The introduction chapter (former `|4`) was deleted `into` it after its limits card moved under it. The identification chapter (former `|5`) was deleted `into` the identification-test chapter (now 第 3 章), whose **直觉** took its two-stage description and whose **关联** took its four Links (book §II.B.1, Literature card 6, riboni2026presidential/4\|f, goldsmithpinkham2020bartik/2\|b\|a).
- **Duplicates merged** (delete `into`, leaf first, Links re-pointed): from the abstract chapter 29 cards (its five inner chapters into 第 2, 3, 4, 5 章 and 第 12 章's head; 24 estimates, tests and figures into the cards of chapters 2, 4, 5, 7–9, 11 that state the same estimate), from the introduction chapter 10, from the identification chapter 16, and the three inner chapter cards `10|a`, `11|a`, `12|b` into their chapter heads. Facts only a deleted copy stated were carried into the kept card: the LP readings of Figure 2 (2.7, 1.3, 1.0), the Figure 3 readings (−0.9, +1.9, 2.3/3.2/2.8), the year-4 value and 60% interval of the corrected instrument (2.8; 3.3–4.1), the year-0/1 values of the crisis controls (1.95, 1.60), the four removed events, the crisis years, the Figure 5 middle-panel range (2.8–2.9) and right-panel band (−5 to 5), the introduction's output (1.5%–1.6%), spending (0.4 pp in the medium term) and spread wording, the Figure 12 year-4 reading, the Figure 16 starting values (2.3, 1.3), and the reading lines of five estimates. Links of deleted cards carried: `对应 [[furceri2026divide/1|e]]`, `/3|b`, `/3|c`, `/3|d` into the estimates of chapters 4 and 5; 假设 1 into the test of the US–China exclusion; 假设 10 into the functional-form test; the mean-group and sign-restriction specifications into the slope test. Images of deleted cards that the kept card lacked were appended to it.
- **Moved, because no card held them:** the introduction's 1–3 pp estimate with its test (`4|g`), the two ordering tests (`4|d|a`, `4|e|a`), the slope-homogeneity test (`6|c|a`), Tables s13-2 to s13-5, the introduction's advanced-and-Western estimate (`9|e`), the θ estimate, the hypothesis card (to 第 10 章, the chapter whose dimension it predicts) and the limits cards. The distribution chapter (former abstract inner chapter 5) went to the end of the main line as 第 12 章; the exposure, structure and state-robustness inner chapters went to the main line as 第 8, 10 and 11 章.
- **Step 3 redraft done.** Every estimate card now reads: one sentence; **估计** (估计量 with its specification Link and the table, figure or text it comes from; 值; 标准误 or 不确定性; 显著性; 样本量; the digest's separate 规格 and 出处 items folded into 估计量); **量级**; **为什么**; **依据** (`依赖` the specification, `识别见设计`, `检验见` its tests, rests-on Links to figure cards kept); **对应**; 来源 with the section. Every test card reads: one sentence; **检验什么** (`依赖` the assumption); **做法** (`依赖` the specification); **结果**; **结论**; `印证` the estimate; 来源. The lines that only said a card belongs to a chapter (`它属于第 k 章`, `本估计是该章的一张估计卡`) were dropped; figures, tables and limits filed directly under a chapter say `本卡属于第 k 章 [[…]]`. Every chapter card is **直觉** (lead of 20+ characters), **本章估计** (pointer lines), **承上启下** (`依赖` the specification and the chapter it extends), **关联** (cross-book and book Links of the former heads), 来源; none of the old 问题/概要/估计对象/设计/主要估计/结构 text stays. The Model Card's **结构** keeps its setting lines and lists the twelve chapters with one level under each; its 关联 and source lines now cover §摘要–§IV.
- **Stage-2 open item 5 resolved.** The prose mentions of assumptions by old chapter-local numbers were in the folded heads' **结构** lists (rewritten) and in the θ test (`假设 5` → `假设 11`, beside its Link). A scan finds no assumption named by number in prose without its Link, and every number matches the assumption card's facet.
- **Setting part, text only:** a **直觉** lead was prepended to the data, design and baseline specification cards (the network's `lead` check); in the 变量表 the row of $F(m)$ said `基于中位数的虚拟变量`, which zt read as a rests-on cue to the specification it names (a `forward` fault from the 变量表); it now says `按中位数构造的虚拟变量`. The two loose Model Card limits (`6|a|c`, `6|a|d`) got one plain reference line each, to the descriptions `j` and `k`/表 A1.

### 10\|a (formal): the intuition spine

```
10|a|a        设定 (a 符号表与读法, b 假设; as stage 2 left them)
10|a|a|1      第 1 章：位置与尺度（§IV） (new)        ← 10|a|a, 10|a|a|b
  a  结果：上尾响应大于下尾 (former 10|a|a|3)
     a  推导：位置成分 → a|1 推导：总效应   (proof chain, former main line |1, |2)
     b  数值例子;  c  变体：增长分布
```

The derivations left the main line: a new chapter card holds the result as its Side branch, and the two-step proof chain hangs under the result. The result card is in the result format (one sentence, **结果** with the original text and figure, **为什么**, **证明** with its two `依赖` lines). The derivations got a `目的` line, `推导链第 k 步，共 2 步`, the mark `（论文略去，此处补出）` for the skipped steps, and pointers to the next step and to the result. The notation card got a **怎样读卡片上的记号** section. **结构** rebuilt. One chapter, so no **分部**.

### Gate

- `check-model.mjs 6|a`: `members 160 {"main":15,"side":142,"off":3}`, `relations {"rests-on":152,"refers":257,"corresponds":3,"illustrates":12}; loose 0; self_sufficient true`; no closure, forward or unanchored fault (was 4 forward, 4 unanchored, loose 3).
- `check-model.mjs 10|a`: `members 9 {"main":2,"side":7}`, loose 0, `self_sufficient` true.
- `check-network.mjs`: `network: clean` for both (6\|a: 16 blocks, 7 layers; 10\|a: 2 blocks, 2 layers).
- `check-premises.mjs 10|a`: `premises: none used before their card`. `6|a`: 9 hits, all in the setting part and all pointers: Table A1 (`6|a|a|k|a`) labels its five columns `(1)`–`(5)`, which the check reads as equation numbers; 假设 2, 5 and 6 (`1|c`, `1|f`, `1|g`) say how they enter (1) and (2). The data → design → specification order of the evidence spine is fixed, as in riboni2026presidential.
- `check-settings.mjs`: 6\|a `settings: the data tree and the specification ladder are in place`; 10\|a `settings: all in the setting part, as a dependency tree`, with one advice line (the chapter card rests on the assumption card by its Link, which is the intended citation).
- `list_broken_links` (agent): `{"broken":[]}`. Literature tree 543 → 485 Cards.
- Term relink: `{"book":"furceri2026divide","applied":true,"rounds":1,"links_added":100,"cards_changed":30,"cards_refused":0,"ok":true,"links_repaired":0}`. All checks above and `list_broken_links` were rerun after it and stay as listed.

### Open

1. Stage-2 open item 2 stays for stage 4: `6|a|a|2|a|b` restates 10\|a's (5); the four distribution estimates of 第 12 章 (`6|a|a|14|a`–`d`) rest on it.
2. Stage-2 open items 3 and 4 (the IV short form in `2|d`; two notations in the ladder) stay.
3. Some estimate cards keep the digest's source pointers in the source-file form (`s10.md:7`, `s11.md:5`) inside 估计量 and 量级; the 来源 line now names the section.
4. 第 1 章 has no estimate card of its own (pointer lines only), as the intuition chapter of the spine.
5. Tree unlocked throughout; no `card_locked` met.

## Stage 4: imports and explanations

Date 2026-11-21, live box, under `zt-model-import` steps 1–8, done in one side session by scripts (no subagent; one DeepSeek job, for the explanation refresh). Backup: `D:\zt\backups\zt-before-furceri2026divide-imports.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). Text ran as 3 `edit_card` calls under `-Allow` (furceri2026divide Cards only): the Model Card 6\|a (one **引入** line), the specification `6|a|a|2|a|b` (variant wording) and one repair of that card (a `\t` in `$\text{shock}$` was written as a tab by the edit script; rewritten as `$\mathrm{shock}_{t}$`, the form the card's first stage uses). Before the write a script compared the display formulas of the old and new bodies (identical); both cards were read back (`same` after the repair, no tab). `explain.mjs apply` wrote 2 Derivation parts of 10\|a. No display formula, equation number or estimate changed. No `card_locked`, `scope_refused` or `read_view_changed` error occurred. Order: 10\|a (the lender), then 6\|a.

Before any edit: `check` exit 0 and `plan` `nothing to import` on both heads, with no advice: the stage-2 restatement had left `6|a|a|2|a|b` with refers-only Links to 10\|a, so the scripts saw no premise and no copy.

### 10\|a (formal, location–scale quantile regression)

- No import. Its setting card is a primitive setting (原始设定); item 4 names the SVAR shock of 6\|a in prose as the regressor it takes as given, and nothing in 10\|a rests on a part of 6\|a. The Model Card's `对应 [[6|a]]` is a Link between two Model Cards (no member). Tolerated 0, false shares 0.
- It now lends `10|a|a` (with `10|a|a|a`, `10|a|a|b`) to 6\|a (`lent`).

### 6\|a (empirical): the decision on `6|a|a|2|a|b`

- **Decision: import 10\|a's setting block `整块`, keep 6\|a's specification card as a variant that rests on it.** `6|a|a|2|a|b` wrote (5), the location and scale coefficients and the median-zero reading that 10\|a's setting card `10|a|a` states, its notation card `10|a|a|a` reads and its assumption card `10|a|a|b` assumes: a restated copy. Chapter 12 (`6|a|a|14` and its four estimates) estimates exactly that framework, so the framework is a premise of 6\|a, which the skill writes as an import, not a copy. The models stay two (fold, stage 1: a different estimand); an import keeps them two.
- **Why `整块 [[10|a|a]]` and not `整块 [[10|a]]`.** 6\|a uses the setting (the estimating form, the coefficients and the assumption), not 10\|a's chapter: 10\|a's result card `10|a|a|1|a` states the same §IV estimates that 6\|a's chapter 12 holds, so a whole-model import would make one statement of the estimates a member of 6\|a twice. The block stops at the chapter boundary (`10|a|a|1`, a Direct successor, does not come). Closure empty (the notation and assumption cards are the block's Side successors).
- **Why the card stays (not deleted `into` 10\|a\|a).** The card is a rung of 6\|a's ladder: it adds the first stage (2) with the 补写 `shock = e^{GFI}` and is the specification each chapter-12 estimate names in **估计量**; the owner rule (formal estimating equations, 2026-11-12) wants every 规格 card to show its equation, both stages. So (5) stays written in full on the card, and the card now says that it is taken from the import.
- Line written (by hand: `plan` proposes no line where nothing rests on the target) before **结构**: `整块 [[furceri2026divide/10|a|a]]：形式模型的位置—尺度分位数设定 (5)，连同它的符号表与假设；第 12 章的规格 [[furceri2026divide/6|a|a|2|a|b]] 用它估计碎片化冲击对债务分布与增长分布的位置效应、尺度效应与第 $q$ 分位数总效应`.
- `6|a|a|2|a|b` rewritten as a variant: the opening sentence says it uses the imported setting; **各项** gained `依赖 [[10|a|a]]：式 (5) 的位置—尺度设定（经 **引入**）。本卡沿用它的式 (5)、位置系数与尺度系数的定义，以及假设 [[10|a|a|b]]。` (after the kept `依赖 [[6|a|a|2|a]]`); **说明** now names the block, the notation card, and the two changes (the shock from 6\|a's first stage (2); controls and fixed effects in 6\|a's 变量表 notation), and why (5) stays written. The four estimates of 第 12 章 (`6|a|a|14|a`–`d`) keep their text, values and their `依赖 [[6|a|a|2|a|b]]`; every estimate and fact stays.
- Result: members 160 → 163 (3 shared: 10\|a\|a, \|a\|a, \|a\|b); tolerated 0; false shares 0; `imports` one line, mode block, closure []. Symbols (step 6): 6\|a keeps its own 变量表, whose rows already cover every symbol of (5) (it names $v_i$ for the quantile regression); no `沿用` line; `check-settings` clean.

### Cross-book blocks

None written. `plan` proposed none, and no part of either model rests on another book's Card. Searched the Model Cards for 分位数回归 and GFI: only furceri2026divide holds the location–scale quantile regression, the GFI index or its narrative instrument. The cross-book Links stay comparisons: velic2025inflation/4\|a and rotunno2026industrial/2\|b\|19 on the data card, riboni2026presidential/4\|f and goldsmithpinkham2020bartik/2\|b\|a on 第 3 章, becker2025division/11\|d\|d and atkinson2015lectures/16\|c\|b\|a\|1 on 10\|a (left for the evidence dialogue). The false share riboni2026presidential recorded on furceri's former 8\|a (riboni stage 4, Open 2) no longer exists: `false_share` is empty.

### Explanation refresh (step 8)

- `explain.mjs plan`: 10\|a 2 Derivation parts in 1 job (`10|a|a|1|a|a` 推导：位置成分 and `10|a|a|1|a|a|1` 推导：总效应, moved under the result by stage 3); 6\|a `nothing to explain` (no `推导：估计式` part).
- One DeepSeek conversation (`opencode-go/deepseek-v4.1-flash`, effort high, the box's drive model as in ozhan2026monetary; OpenCode Go account chenxt200409_002, 14 requests, 151 s, 1 turn, context 68k of 1M; tools: 1 skill, 9 pwsh, 3 read, 1 grep, 1 write; only `out/explain-01.json` written; no approval asked): answer `{"done":2,"blocked":0}`. Cost: OpenCode Go subscription, the Harness ledger books 0 CNY; the 2026-11-21 opencode-go line went from absent to 14 calls (cache miss 68,729, cached read 736,768, output 11,397 tokens); the deepseek-official line did not move (790 calls, 4.8764 CNY before and after). Conversation 2d48f305 deleted, workspace removed.
- `apply`: `applied 2, refused 0, blocked 0, follow-up jobs 0`. `finish` 10\|a: `explained 2 part(s); Term links changed 0 Card(s), second plan 0; left 0; refused 0` (exit 0); 6\|a: `explained 0 part(s) … left 0; refused 0` (exit 0).

### Gate

- `imports.mjs check`: exit 0 on 10\|a and 6\|a; `plan`: `nothing to import` on both.
- `get_model`: `self_sufficient: true` on both; tolerated 0 and `false_share` [] on both; no `closure`, `reach_in`, `forward`, `unanchored`, `import_target` or `import_cycle` fault. 6\|a imports `整块 10|a|a` (members 10\|a\|a, \|a\|a, \|a\|b; closure []); 10\|a lends `10|a|a` to 6\|a.
- `explain.mjs finish`: exit 0 on both; a later `plan`: `nothing to explain` on both.
- `check-model.mjs`: 10\|a 9 members `{"main":2,"side":7}`, `relations {"refers":7,"rests-on":9}; loose 0; self_sufficient true`; 6\|a 163 `{"main":15,"side":142,"shared":3,"off":3}`, `relations {"rests-on":154,"refers":261,"corresponds":3,"illustrates":12}; loose 0; self_sufficient true`.
- `check-network.mjs`: `network: clean` on both.
- `check-settings.mjs`: 10\|a `settings: all in the setting part, as a dependency tree` (advice only: the chapter's derivation cites the assumption card by its Link, as at stage 3); 6\|a `settings: the data tree and the specification ladder are in place`.
- `list_broken_links` (agent): `{"broken":[]}`.
- Term relink: `{"links_added":4,"rounds":1,"applied":true,"ok":true,"links_repaired":0,"cards_refused":0,"book":"furceri2026divide","cards_changed":2}`. All checks above and `get_model` were rerun after it and stay as listed.

### Open

1. `6|a|a|2|a|b` keeps (5) written in full (owner rule on 规格 equations) beside the imported setting; a reader sees the formula twice on the GUI board (shelf and ladder). If the owner prefers, the second stage could become `沿用 [[10|a|a]] 的式 (5)` and the card keep only the first stage.
2. 10\|a's (5) mixes $\tau_q(u_i)$ (first line) and $\tau_q(v_i)$ (second line), as the source does; 6\|a's card and 变量表 use $v_i$, the estimate `6|a|a|14|c` writes $\tau_q(u_i)$. Not changed (no display formula changes).
3. Stage-3 open items 2–4 stay (the IV short form in `2|d`; two notations in the ladder; source-file pointers in some estimate cards; 第 1 章 without an estimate card).
4. Tree unlocked throughout; no `card_locked` met.

## Stage 5: illustrate

Date 2026-11-21, live box, under `zt-model-illustrate`, done in one side session by scripts. No subagent and no DeepSeek job ran, so there is no DeepSeek cost. Backup: `D:\zt\backups\zt-before-furceri2026divide-illustrate.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). Only the formal model 10\|a was illustrated; the empirical model 6\|a has no figures (owner, 2026-11-11), and the block it imports (`10|a|a` with its notation and assumption cards) is 10\|a's own setting part, illustrated here in its home model. Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\furceri2026divide-10_a.mjs` (outside the repo, uncommitted, under `~/.claude`). Before the live write, every figure was rendered from the module with a copy of `verify.mjs` that reads the figures from the module (session scratchpad `local.mjs`), in light and dark, and the PNGs were inspected; faults fixed there: two box titles whose nested subscripts ran into the second line (setting card: $\tau_q(y_{i,t+h})$ and $\tau_q(u_i)$ moved to the second line; Model Card part 二: the quantile box), the labels $\tau_q(u_i)<0$ and $>0$ over the heading of the assumption card's number line, and the $\tau_{0.95}(u_i)>0$ label over its arrow. `apply.mjs --write` then wrote 3 Cards in one write, `written 3, errors 0`. No display formula, equation number or text outside the chart and the **直觉** section changed (apply guard).

### Figures

- Model Card 10\|a (**图**, before **结构**), three parts (`part()`, top-level `data-part`): (一 · 估计次序) ① the first stage: the panel SVAR of 6\|a gives the GFI structural innovation $shock_t$, taken as a given regressor (opens 6\|a); ② the covariates $X$: current and $p$ lagged shocks, lagged macro-fiscal variables, country terms and constants; ③ one regression per $q$, coefficients by horizon and quantile (opens the assumption card); ④ the readings: location effect $\beta_0^{h,q}$, scale effect $\pi_0^{h,q}$, total effect; the solution order (第 1 章: the median step, then the total-effect step, then the result card reads Figure 19). (二 · 因果结构) the shock, the controls and $\tau_q(u_i)$ → location part $X'\beta$ (coefficient $\beta_0^{h,q}$) and scale part $(X'\pi)\tau_q(u_i)$ (coefficient $\pi_0^{h,q}$) → the $q$-th quantile, (5) → the median (only $\beta_0^{h,q}$, opens 推导：位置成分), the total effect $\beta_0^{h,q}+\pi_0^{h,q}\tau_q(u_i)$ (opens 推导：总效应), the 95th percentile (在险债务, opens the result); a dashed arrow: the disturbance quantile multiplies only the scale part. (三 · 模型研究的变化) six panels for a one-s.d. shock: centre up (coincides with the baseline LP IRF), distribution wider (about 1 pp of GDP in the medium term), upper tail above lower tail, debt-at-risk (95th percentile close to 4 pp on impact, insignificant after about two years), the numerical example (0.75 s.d. of the 5.3 pp annual variation, opens `|1|a|b`), the growth variant (5th percentile down, opens `|1|a|c`). Each box opens its Card.
- Setting card `10|a|a` (end of **说明**): (5) as boxes, $q$-th quantile = location part $X'\beta$ + scale part $X'\pi$ × $\tau_q(u_i)$ (each opening the notation card); the covariates both parts share (the shock box opens 6\|a); two density plots, 示意 (x: 债务—GDP 比 $y$, y: 条件密度): a larger location part shifts the whole distribution, a larger scale part widens it around the centre. No estimate and no sign of an effect is drawn.
- Assumption card `10|a|a|b` (end of **说明**): linear form (x: 碎片化冲击 $shock_t$, y: 第 $q$ 分位数 $\tau_q(y_{i,t+h})$; three straight lines for $q$ = 0.05, 0.5, 0.95, positions and slopes 示意); median zero (the $q$ number line: $\tau_q(u_i)<0$ below the median, $\tau_{0.5}(u_i)=0$, $>0$ above, so the scale part is multiplied by 0 at the median); separate estimation (one coefficient set per $q$). No assumption is named by number.
- The model has no 定义 part.

### 直觉

Both setting cards had a stage-2 **直觉**. 是什么 and 为什么需要 were kept as written. 怎样进入模型 was rewritten on both to name the chapter in words (第 1 章) instead of "推导卡"/"结果卡": `10|a|a` (第 1 章用这些系数算第 $q$ 分位数的总效应) and `10|a|a|b` (第 1 章靠第一条写出斜率、靠第二条化简中位数处的效应，第三条让第 1 章逐分位数报出估计). The notation card `10|a|a|a` is neither 设定 nor 假设 and needs no figure or **直觉**.

### Gate

All lines below are the reruns after the Term relink.

- `verify.mjs --model furceri2026divide/10|a` (light and dark): `3 chart(s) in 10 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 setting card(s) without a full 直觉`; 0 dead targets; lint 0 incl. `axis-label`, `parts` and `dead-target`. The PNGs, one per part, were inspected (`%TEMP%\zt-illustrate\furceri2026divide-10-a\`).
- `apply.mjs` rerun: `same` for all 3 Cards.
- `check-settings.mjs`: 10\|a `settings: all in the setting part, as a dependency tree` (the advice line of stages 3–4 only); 6\|a `settings: the data tree and the specification ladder are in place`.
- `check-model.mjs`: 10\|a `relations {"refers":7,"rests-on":9}; loose 0; self_sufficient true`; 6\|a `relations {"rests-on":154,"refers":261,"corresponds":3,"illustrates":12}; loose 0; self_sufficient true`.
- `check-network.mjs`: `network: clean` on both. `check-premises.mjs 10|a`: `premises: none used before their card`.
- `imports.mjs check`: 10\|a and 6\|a `take what they use from other models by import lines`.
- `zt-check --cards` on the 3 written Cards: `faults: 3`, all R3 in existing text (item 7 of the setting card's **设定**, its **说明**, the opening sentence of the assumption card); none is in a 直觉 section or a chart.
- `list_broken_links` (agent): `{"broken":[]}`.
- Term relink: `{"cards_changed":0,"applied":false,"rounds":0,"ok":true,"cards_refused":0,"book":"furceri2026divide","links_repaired":0,"links_added":0}`.

### Open

1. The three R3 faults of the existing text in `10|a|a` and `10|a|a|b` (semicolons from stage 2) stay; this pass changes only figures and 直觉.
2. Stage-4 open items 1–3 stay.
3. Tree unlocked throughout; no `card_locked` or `scope_refused` met. Stage 6 (evidence dialogue on 6|a) not started.

## Stage 6: evidence dialogue

Date 2026-11-21, live box (owner's request), under `zt-evidence-dialogue` steps 0–5, done in one side session by scripts (`dialogue.mjs survey | check`). No subagent and no DeepSeek job ran (the survey found no pair, so there was nothing to judge). Backup: `D:\zt\backups\zt-before-furceri2026divide-dialogue.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). The Term relink at the end of stage 5 changed nothing (`applied: false`) and no Card changed since, so the survey ran without a first relink (step 0). Only 6\|a is empirical; 10\|a is formal and has no dialogue. No Card was written.

### Survey

- `survey 6|a` (out folder `D:\zt-dialogue\furceri2026divide`): `{"head":"furceri2026divide/6|a","ours":43,"theirs":1438,"pairs":0,"messages":[]}` (about 58 s). Estimand Terms: 地缘经济碎片化 (`1|a|c`), 公共债务 (`1|a|a`) and the book root (the `equiv` observation of arrocannarsa2026flight Stage 6 Open 3; it forms no pair). Neither Term Card has a Link to or from a Term Card of another book (their outbound Links and Term uses are all within furceri2026divide), so zt-term-sync has widened nothing; no estimate of another book links these Terms. The judged record held no furceri2026divide line before or after.
- **Hand search for other books' estimates of public-debt responses to shocks** (`search_cards`, Finding Cards and Model Cards, 公共债务, 债务, 财政, 局部投影, 碎片化): no other book estimates the response of public debt (or debt/GDP) to any shock.
  - das2026domestic: Finding Cards on debt levels and debt-exchange outcomes in single countries (`9|b` debt 57% → 92% of GDP, `8|f` the exchange took debt to 116% of GDP, `9|f` DDEP cut the PV of domestic debt by 9 pp, `6|h`, `8|g`, `9|c` interest-to-revenue ratios); its one empirical model `5|b` is an event-time median study of four monetary indicators around 17 domestic debt restructurings. Descriptive levels and restructuring outcomes, not a shock response: not the same estimand.
  - atkinson2015lectures: the debt results (`11|b|a|a|a|9`, `11|d|a|a|a|4`–`5`, `11|e|a|a`, `11|e|c|a`) are formal or concept models of steady-state capital under government debt; no estimate. ebrill2001modern: VAT revenue and administration findings only. hart1995firms: corporate debt renegotiation findings. rotunno2026industrial/5\|e\|c: a model-simulated welfare result on subsidies.
  - 碎片化 (200 hits) and 局部投影 match only furceri2026divide Cards. The cross-book Links already on 6\|a (velic2025inflation/4\|a and rotunno2026industrial/2\|b\|19 on the data card; riboni2026presidential/4\|f and goldsmithpinkham2020bartik/2\|b\|a on 第 3 章) compare data and identification, not estimates, and stay as written.
- The book's own Finding Cards that state 6\|a's estimates (`1|e`, `6|b`–`6|j`, `8|b`–`8|g`, `9|b`, `9|g`, `10|c`–`10|j`, `11|b`–`11|f`) are of the same book, so the survey does not pair them (Finding Cards of other books only).

### Pairs judged and written

| Head | Pairs | Same estimand | Agree / disagree / not comparable | Links written |
|---|---|---|---|---|
| 6\|a | 0 | 0 | 0 / 0 / 0 | 0 |

No `apply` ran (no pair). No DeepSeek conversation was started, so there is no DeepSeek cost and nothing to delete or remove.

### Gate

- `dialogue.mjs check`: `{"head":"furceri2026divide/6|a","broken":0,"proposed_again":0,"ok":true}` (the second survey inside the check proposes nothing).
- No pair, so no **对应** line to check.
- `check-model.mjs 6|a`: `members 163 {"main":15,"side":142,"shared":3,"off":3}`, `relations {"rests-on":154,"refers":261,"corresponds":3,"illustrates":12}; loose 0; self_sufficient true` (unchanged from stage 5).
- `check-network.mjs 6|a`: `network: clean`. `check-settings.mjs 6|a`: `settings: the data tree and the specification ladder are in place`. `imports.mjs check 6|a`: `takes what it uses from other models by import lines`.
- `list_broken_links` (agent): `{"broken":[]}`.
- Term relink: `{"rounds":0,"links_added":0,"applied":false,"cards_refused":0,"links_repaired":0,"ok":true,"cards_changed":0,"book":"furceri2026divide"}`.

### Open

1. No cross-book pair: 公共债务 and 地缘经济碎片化 link to no Term Card of another book, and no other book on the box estimates a public-debt response to a shock. After a zt-term-sync pass on the economics shelf (and after stage 7, at 6\|a's new address), survey again; das2026domestic's debt levels would still be a different estimand.
2. The stage-4 and stage-5 open items stay. No `card_locked`, `scope_refused` or `read_view_changed` error occurred. Stage 7 (literature organize) not started.

## Stage 7: literature organize

Date 2026-11-21, live box (owner's request), under `zt-literature-organize`, done in one side session by scripts (`outline.mjs`, two structure batches through `batch.mjs`, one `leads.mjs` run, two scripted `edit_card` batches and one fix write). No subagent and no DeepSeek job ran, so there is no DeepSeek cost. Backup: `D:\zt\backups\zt-before-furceri2026divide-organize.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). Every batch was previewed first (complete true, refusals none, `links_that_will_break` empty) and committed under its plan hash. The tree went from 485 to 487 Cards (two new summary leads: §II and §III). No Card was deleted, and no formula, equation number or estimate changed; the hand edits touched no display formula and no model part. Only Cards of furceri2026divide were written. No `card_locked`, `scope_refused` or `read_view_changed` error occurred; the tree was unlocked throughout.

### Source divisions

From `D:\zt-digest\furceri2026divide\book.zh.md`: front matter (title page with the IMF disclaimer and logo, a second title page with 摘要, JEL codes, keywords and the acknowledgement footnote, a third title page; 目录; 图 list; 表 list); I. 引言; II. 对公共债务的影响与传导渠道 (A. 数据与样本; B. 实证策略 with B.1 面板 SVAR 识别 and B.2 使用局部投影方法进行估计; C. 结果 with C.1 对公共债务的影响, C.2 稳健性检验, C.3 宏观经济传导渠道); III. 异质性分析 (A. 实证策略; B. 结果 with B.1–B.5); IV. 债务预测分布（在险债务）; 五、结论; 图与表 (图 1–20, 表 1); 附录 (表 A1, A2, A3); 出版物 (back cover, no Card). The Markdown has no reference list; the Cited list holds it. The top line takes the front matter, the five numbered sections, 图与表 and the appendix, then the two lists.

The digest had filed the paper as 12 groups: old 1 cover and abstract with the Term list, the Cited list and the structure Card under it; old 2 the second title page, 目录 and 图 list; old 3 §I (source line `§表、§I`, though no 表-list Card is in it); old 4 §II preamble + II.A; old 5 II.B + B.1; old 6 II.C with the empirical model 6\|a; old 7 III.A; old 8 the III.B preamble + B.1 + B.2; old 9 B.3 + B.4; old 10 B.5 + §IV with the formal model 10\|a; old 11 五、结论 + 图与表; old 12 附录.

### Final tree (top line and divisions)

```
1   前置页 (old 1, rewrite)                  a 封面 (old 1|d) · b 摘要 (old 1|d|1 chain, findings old 1|e–g) · c 目录与图目录 (old 2) · d 结构卡 (old 1|h)
2   I. 引言 (old 3)                          b–d findings · e §I chain
3   II. 对公共债务的影响与传导渠道 (new, demote of old 4)
      a §II preamble (old 4|b) · b A. 数据与样本 (old 4; chain old 4|b|1..4, finding old 4|c)
      c B. 实证策略 (old 5, rewrite; b two-stage preamble with the B.1 chain)
      d C. 结果 (old 6, rewrite; a the C.1–C.3 note chain, b–n findings) · e empirical model (old 6|a)
4   III. 异质性分析 (new, demote of old 7)
      a A. 实证策略 (old 7, with the III.A chain)
      b B. 结果 (old 8, rewrite): a preamble (old 8|i) · b B.1 (old 8|i|1..3, findings old 8|b–e)
        c B.2 (old 8|i|4..7, findings old 8|f–h) · d B.3 (old 9, trimmed; chain old 9|h..h|4, findings old 9|b–f)
        e B.4 (old 9|h|5..6, finding old 9|g) · f B.5 (old 10|b..b|1, findings old 10|c, d)
5   IV. 债务预测分布（在险债务） (old 10, trimmed)  a §IV chain (old 10|b|2..6) · b–g findings · h formal model (old 10|a)
6   V. 结论 (old 11|a)                       a chain (old 11|a|1..2) · b finding (old 11|b)
7   图与表 (old 11, trimmed)                  a figure chain 图 1–20, 表 1 (old 11|a|3..23) · c–f findings
8   附录 (old 12, rewrite)                    a 表 A1 (findings a–c) · f 表 A2 (finding a) · g 表 A3
9   术语表 (Term list, from 1|a)             98 Cards
10  参考文献 (Cited list, from 1|b)          46 Cards
```

Batches: one structure batch (36 moves, 480 Cards renamed); one reorder batch (4 reorders, 275 renamed); `leads.mjs` (two demotes, five rewrites); one text batch (21 `edit_card` writes); one source-line batch (29 writes); one fix write (root and structure Card).

### Crossers and how each was settled

- Old 1 held the front matter and both lists: the lists went to the tail (`9`, `10`); old 2 (目录, 图 list) moved under the front-matter summary as `1|c`; the abstract chain (old 1\|d\|1–3, hanging on the cover Card) became its own branch `1|b` with the three abstract findings under it.
- Old 3 named `§表` in its source line and index, but no Card of the 表 list exists; the line and the label were dropped (source line now `§I`).
- Old 4 was the §II preamble and II.A: demoted. A new §II summary took its place; old 4\|b (the §II preamble, source §II) became `3|a`; its Direct chain (II.A) moved to old 4, now the II.A head `3|b` (title `A. …`, the `§II -` line and the `§II.A -` index line dropped, source line `§II.A`).
- Old 5 (II.B, B.1) and old 6 (II.C) moved under the §II summary. B.2 has no reading note of its own (its content is the linear LP specification inside the model); the II.B summary names B.2 and links the specification card `3|e|a|2|a`.
- Old 6\|a (the empirical model) had a Direct chain of 13 reading notes (C.1–C.3, plus one Side card), which the outline counted with the model (176). The model moved `side_of` the §II summary, and the chain stayed under II.C as `3|d|a` (check.mjs: "176 Cards before, 161 now" for the unit; the 15 Cards are reading notes, not members; the model's members are unchanged, 163).
- Old 7 led III and III.A: demoted. A new §III summary took its place; old 7 is the III.A head `4|a` (title `A. …`, source line `§III.A` added, its position line made true).
- Old 8 (III.B preamble + B.1 + B.2 on one chain) was rewritten as the III.B summary `4|b`; its preamble old 8\|i stays first (`4|b|a`); the B.1 and B.2 parts of its chain became Side branches `4|b|b`, `4|b|c`, each with its findings.
- Old 9 held B.3 and B.4 (six Cards against two): the head went to B.3 by majority and was trimmed to B.3 (`4|b|d`; the B.4 sentences are in `4|b|e|1`, which states them); the B.4 chain (old 9\|h\|5–6) became `4|b|e` with its finding.
- Old 10 held B.5 (four Cards) and §IV (14 Cards and the model): the head went to §IV by majority and was trimmed to §IV (`5`); the B.5 chain (old 10\|b..b\|1) moved to III.B as `4|b|f` with its two findings; the §IV chain (old 10\|b\|2–6) closed up under `5`.
- Old 11 held 五、结论 (four Cards) and 图与表 (25): the head went to 图与表 by majority (`7`, conclusion paragraph and `五、结论` index line dropped; the conclusion text is in `6` and `6|a`); old 11\|a (the conclusion's first Card, §五) became the top Card `6` with its chain and its finding as Side branches.
- Old 12 (附录): its A1–A3 chain was cut into three Side branches (`8|a`, `8|f`, `8|g`), each table finding under its table.
- Whole units: each model moved once with all its parts. 6\|a → `3|e` (163 members, 3 shared), filed as the last Side branch of the §II summary, where its data, identification and main results are; it also holds §III and §IV chapters. 10\|a → `5|h` (9 members), last Side branch of §IV. Term list 98 and Cited list 46 Cards, unchanged.

Calls that could go the other way: II.C's subsections C.1–C.3 and II.B's B.1 have no lead of their own (C.1–C.3 are one Direct chain of reading notes with the findings flat beside it; B.1 runs on from the II.B preamble), and the II.B and II.C summaries index the first Card of each; 6\|a filed under §II rather than as a top Card; 图与表 kept as one top Card (the source's own heading) with its figures on one chain; old 9 given to B.3 by Card count.

### Summary leads and other text

- `leads.mjs`: demotes `3` (§II), `4` (§III); rewrites `1` (前置页), `3|c` (II.B), `3|d` (II.C), `4|b` (III.B), `8` (附录). Each has the source's name and main claim as title, one paragraph that walks the subdivisions, `小节索引：` with a Link to each subdivision head, `在全书中的位置：` and the source line; `leads.mjs` turned Term names into Term uses. Two position Links that leads.mjs read as "the division" (II.B's and III.B's "上一节" Link to `3` and `4`) were turned to the A heads `3|b` and `4|a` in the text batch.
- Hand edits (text batch): titles with the section number on `2` (I.), `6` (V.), `4|b|d` (B.3), `5` (IV.), `7` (图与表); trimmed heads `4|b|d`, `5`, `7`; position lines made true in `2`, `3|b`, `4|a`, `6`, `1|c`; Links that meant a narrower division turned to it: `4|b|d|h` → B.2 `4|b|c`, `4|b|d|h|4`, `4|b|e|1`, `8|f` → B.1 `4|b|b`, `1|c`, `1|c|a` → the abstract `1|b`.
- Source lines: 29 Finding Cards named their old group head as source Link (`来源：[[…/4|b]] §B.1`); after the moves these are no longer anchors (zt-check F2). All 29 now link the book root with the full label (`来源：[[furceri2026divide]] §III.B.1`, `§II.C.2`, …); `6|b` now links `6`.
- The root index lists the ten top Cards (the old 12-group list named digest groups). The structure Card `1|d` lists the eight parts and the two models only (its old model list named 6\|a's chapters as models, stale since the fold).
- `zt-check --cards` on the root, the structure Card and the 52 written Cards: first run `faults: 10` (R2/R3 in new lines of the root and `1|d`), fixed once; second run `faults: 0` (advisory L1/L2/I4 lines only).

### Chart targets

In `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\furceri2026divide-10_a.mjs` the `head` is now `furceri2026divide/5|h` and `EMP` (the empirical model the first-stage box opens) `furceri2026divide/3|e`, each with a comment naming the old address; every target is built from these two constants. The file name stays. `apply.mjs`: `same` on all 3 Cards (zt had already rewritten every `data-zt` target with the moves). No other Card of the book holds a chart. Gate: `verify.mjs --model furceri2026divide/5|h` (light and dark): `3 chart(s) in 10 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 setting card(s) without a full 直觉`; 0 dead targets (29 `data-zt` targets in the three Cards, all live).

### Gate

All lines below are the reruns after the Term relink.

- `check.mjs furceri2026divide`: top line 1 前置页 (16), 2 I. 引言 (15), 3 II. 对公共债务的影响与传导渠道 (206), 4 III. 异质性分析 (42), 5 IV. 债务预测分布 (24), 6 V. 结论 (4), 7 图与表 (26), 8 附录 (9), 9 Term list (98), 10 Cited list (46); `no fault`. Against the start snapshot: `485 Cards before, 487 now`.
- Source-line walk (every Card with a source line, model parts excluded): every Card stands under its own top division, and every second- and third-level branch holds only its own subsection's labels (3\|b §II.A; 3\|c §II.B/B.1; 3\|d §II.C.1–3; 4\|a §III.A; 4\|b\|a §III.B; 4\|b\|b–f §III.B.1–B.5; 5 §IV; 6 §五; 7 图与表; 8\|a, f, g 表 A1–A3). No crosser left.
- `list_broken_links` (agent): `{"broken":[]}`.
- `check-model.mjs`: `3|e` `members 163 {"main":15,"side":142,"shared":3,"off":3}`, `relations {"rests-on":154,"refers":261,"corresponds":3,"illustrates":12}; loose 0; self_sufficient true`; `5|h` `members 9 {"main":2,"side":7}`, `relations {"refers":7,"rests-on":9}; loose 0; self_sufficient true` (as at stages 5–6).
- `check-network.mjs`: `network: clean` on both. `check-settings.mjs`: `3|e` `settings: the data tree and the specification ladder are in place`; `5|h` `settings: all in the setting part, as a dependency tree` (the advice line of stages 3–6). `imports.mjs check`: both `take what they use from other models by import lines`.
- Chart verify: see **Chart targets**.
- Term relink: `{"applied":true,"links_added":29,"ok":true,"cards_refused":0,"rounds":1,"cards_changed":4,"links_repaired":0}`; `-PlanOnly` afterwards: `{"cards_changed":0,"applied":false,"links_added":0,"rounds":0,…}`. No relink bug.

## Result

Final top line: 前置页 · I. 引言 · II. 对公共债务的影响与传导渠道 · III. 异质性分析 · IV. 债务预测分布（在险债务） · V. 结论 · 图与表 · 附录 · 术语表 · 参考文献. 487 Cards.

Models (final addresses):

- `furceri2026divide/3|e`, empirical (level 3): the effect of a GFI structural shock on public debt (panel SVAR first stage, local projections; data tree, design with 15 assumptions, specification ladder, twelve chapters from the abstract to §IV), 163 members (3 imported: the setting block `5|h|a` of the formal model); filed as the last Side branch of the §II summary.
- `furceri2026divide/5|h`, formal (level 2): the location–scale quantile regression of §IV (setting, notation, assumption, one chapter with the result and its two-step proof), 9 members, illustrated (3 charts); lends `5|h|a` to `3|e`; filed as the last Side branch of §IV.

All seven stages passed their gates. Open items across the sequence (addresses as they now stand):

1. `3|e|a|2|d` (IV-SVAR) keeps the digest's short form $\mathrm{shock}_{t}=\pi Z_{t}+\nu_{t}$ beside the source's internal-instrument form; it does not match §II.B.1 and waits for the owner (stage 2).
2. Two notations side by side in 3\|e's ladder (bold and plain $c$, $Y$); the 变量表 names both (stage 2).
3. Some estimate cards keep source-file pointers (`s10.md:7`) inside 估计量 and 量级; 第 1 章 has no estimate card of its own (stage 3).
4. `3|e|a|2|a|b` writes (5) in full beside the imported setting `5|h|a` (owner rule on 规格 equations); it could become `沿用 [[5|h|a]] 的式 (5)` if the owner prefers. (5) mixes $\tau_q(u_i)$ and $\tau_q(v_i)$ as the source does (stage 4).
5. Three R3 faults (semicolons) in the existing text of `5|h|a` and `5|h|a|b` (stage 5).
6. No cross-book evidence pair for `3|e`: survey again after a zt-term-sync pass on the economics shelf (stage 6).
7. Advice lines stay: check-settings on `5|h` (the chapter cites the assumption card by its Link); check-premises on `3|e` (9 pointer hits in the setting part: Table A1 columns, 假设 2, 5, 6) (stage 3).
8. Stage 7: II.B's B.1 and II.C's C.1–C.3 have no lead of their own (see **Crossers**); the illustrate module keeps its file name `furceri2026divide-10_a.mjs` (head changed); the model part `3|e|a|11` keeps `对应 [[4|b]]` (now the III.B summary, which holds the income and exposure results it means), and `4|a|b|3` names `4|b` and `4|b|d` for the results; both stay true and were not touched.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|e` | empirical | `3\|e\|e` | 3 | 12 |
| `5\|h` | formal | `5\|h\|b` | 1 | 1 |

19 cards in all. Gate: `explain-model.mjs check` 2 models, 19 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|e|a|11|e`: the card said that log points cannot be compared with the percentages of the text. 0.01 log point is about 1%, and the readings of Figure 15 are now given.
- **Corrected:** `3|e|a|11|d`, `7|a|14` (not logged): wrong readings of Figure 15. Output is about -0.0075 on impact and -0.02 in year 4 (were -0.005 and -0.013); prices in year 3 are about -0.022 (was -0.03).
- **Corrected:** `3|e|a|14|a`, `7|a|18`, `3|e|a|14|d` (not logged): small misreadings of Figures 19 and 20 (year 1 about 2.7, was 2.6; year 4 about -0.002, was -0.003).
- **Corrected:** `3|e|a|4|c`, `3|e|a|6|e`, `3|e|a|6|e|a`, `3|e|a|6|f`, `3|e|a|6|g`, `3|e|a|9`, `3|e|a|9|c`, `3|e|a|10`, `3|e|a|10|b`, `3|e|a|11|b`, `3|e|a|14|a`, `3|e|a|14|d`: values read from a figure now carry 据图读数.
- **The paper's own statement, note added:** `3|e|a|14|b`, `3|e|a|14`, `5|c`, `5|h|a|1|a`: the text says that dispersion rises by about 1 percentage point in the medium term. The middle panel of Figure 19 reads about 0.6, 0.4, 0, -0.15 and -0.4.
