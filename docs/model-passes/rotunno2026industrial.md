# rotunno2026industrial: post-digest model passes

Owner: Xingtong Chen

Rotunno, Ruta and Verma, *Industrial Policy and Trade Tensions in Strategic Sectors* (IMF WP/26/155), Work 29955. The digest is settled with two gaps the owner accepted (skeleton/book@2 and the cleanup wait); see `D:\zt-digest\_queue\imen1-queue.md`. All passes ran on the live box (`D:\zt`), 2026-11-14.

## Stage 1: fold

Backup: `D:\zt\backups\zt-before-rotunno2026industrial-fold.sqlite3` (integrity_check ok).

The survey found 5 Model Cards and 5 candidate groups. No rests-on Link joined any two of them. The evidence settles every row, so the fold ran at once.

| Model Card | Level | Model | Surviving head | Reason |
|---|---|---|---|---|
| 4\|a | formal | quantitative trade model | 4\|a | the §3 model: N countries, J sectors, external economies of scale, subsidies and tariffs as price wedges |
| 2\|a | concept | quantitative trade model | 4\|a | the §1 verbal version of 4\|a; the Card itself says it is only the conceptual entry to the same framework; it becomes the model's first chapter |
| 9\|a\|3 | formal | quantitative trade model | 4\|a | Appendix A.1: the equilibrium conditions and the hat-algebra form of the same model; same agents, technology and policy instruments; its five **引入** lines all named 4\|a's own parts and were dropped |
| 3\|a | empirical | subsidy measurement | 3\|a | §2: the amount–count relation estimated on NIPO and the back-cast subsidy rates; own data and estimand; the theory only takes its rates as input |
| 10\|a | empirical | subsidy measurement | 3\|a | Appendix A.2: the test of 3\|a's extrapolation (GTA prediction against NIPO observation, Table A.2), same data and estimand; it becomes the model's fifth chapter |

The book holds **2 models**: `4|a` (formal) and `3|a` (empirical).

### Fold (executed 2026-11-14, live box)

- 2\|a → `4|a|a|1`, facet "第 1 章：文字版本：补贴、规模经济与三类效应（§1）", its setting chain filed under it.
- 9\|a\|3 → `4|a|a|13`, facet "附录章：均衡条件与变化率形式（附录 A.1）", its setting and solution parts filed under it. The idea notes 9\|a\|4–6 stay in section 9.
- 10\|a → `3|a|a|7`, facet "第 5 章：预测检验（附录 A.2）", its data and limitation parts filed under it. Its 17 idea notes (the A.2 tables and figures) moved to section 10 as `10|e` and its chain.
- Incident: the first retype of 10\|a was refused because the facet was longer than 32 characters, after the parking had applied. The retype, the move and the body restore were completed by a recovery script; the masked body Links were restored to the new addresses.

### Gate

- `model-survey.mjs`: exactly 2 Model Cards, 3\|a (63 parts) and 4\|a (40 parts).
- `check-model.mjs`: every former head is a part. Remaining faults are the unanchored new chapters (`4|a|a|1`, `4|a|a|13`, `3|a|a|7`), which the restructure fixes.
- `list_broken_links`: empty. `term-relink.ps1`: 1 Link added, 1 Card changed.

### Open

- 3\|a and its new chapter 5 both carry the Table A.2 specifications and estimates (3\|a\|a\|4 and 3\|a\|a\|7). The settings and restructure passes reconcile the duplication.

## Stage 2: settings (strict)

Date 2026-11-14, live box, under `zt-model-settings`, done in one side session by scripts (no subagent, no DeepSeek job, so no DeepSeek cost). Backup: `D:\zt\backups\zt-before-rotunno2026industrial-settings.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). The moves, the deletes and the creation of the 4\|a notation card ran as two `apply_batch` tree batches, one per model (preview, then commit under the plan hash; `links_that_will_break` empty in both). Text ran as `edit_card` calls under `-Allow`. Before each text write a script compared the display formulas and the `\tag` numbers of the old and new bodies, and every written card was read back and compared with the intended text (0 differences). No display formula and no equation number changed in a card that stays; the deleted restatements carried their own copies of the Table A.2 equations, which are named below. No `card_locked` error, no `read_view_changed` error and no failed batch occurred. The Literature tree went from 547 Cards to 530: 3\|a lost 17 Cards, 4\|a lost one restating assumption card and gained one notation card.

### 3\|a (empirical)

The folded chapter 5 (`3|a|a|7`, Appendix A.2) carried a second build of the model: its own data card, 变量表, design, four identifying assumptions, a five-step specification ladder and three sub-chapters of estimates and tests. It was dissolved into the model's own data tree, design and ladder in one batch of 25 items.

- Deleted `into` the card each restates (Links re-pointed): the A.2 变量表 into `3|a|a|a` (the main table already had every A.2 symbol in the ladder's notation); the A.2 design into the design `3|a|a|1`; 假设 1 (predicted and observed values measure the same object) into 假设 3 `3|a|a|1|c`; the A.2 specifications 基准, 部门固定效应, 国家固定效应 and 两类固定效应 into `3|a|a|2|c`, `2|c|a`, `2|c|b` and `2|c|c`; the A.2 cross-validation specification (no fixed effects) into `3|a|a|2|b`; the A.2 table card into `3|a|a|4|a`; the 0.594 and 0.407 estimates into `3|a|a|4|b` and `4|c`; the fixed-effects test into `4|c|a`; the 47.3 estimate into `3|a|a|5|a`; the functional-form test into `3|a|a|5|a|a`; the three A.2 sub-chapters into chapter 2 (`3|a|a|4`, two of them) and chapter 3 (`3|a|a|5`). The four deleted specifications wrote the Table A.2 regressions as $\Delta S_{ij}^{GTA}=\alpha+\beta\,\Delta S_{ij}^{NIPO}+\ldots+\varepsilon_{ij}$; the kept ladder writes the same regressions as $\kappa+\theta_3\,\Delta S_{ij}^{NIPO}+\ldots+u_{ij}$, so one notation stays. The A.2 cross-validation equation $\hat f=\arg\min_{f\in\mathcal F}\mathrm{MAD}^{\mathrm{CV}}(f)$ is the same selection as the kept 补写 equation of `3|a|a|2|b`.
- Moved, because no card held them: the A.2 data card to the data tree as `样本：表 A.2 的 2023 年单元` (`3|a|a|e`, **起点** now rests on the data card); its measure of the predicted change to `3|a|a|f`; the A.2 assumptions 2–4 to the design as 假设 5–7 (`3|a|a|1|e` relation not driven by country or sector differences, `1|f` linear form preferred, `1|g` 2023 reporting basis does not distort the observed values); the sector-FE and country-FE slopes (0.526, 0.543) to chapter 2 as `3|a|a|4|d`, `4|e` (their 估计量 now names $\theta_3$); the no-FE MAD estimate (about 20) to chapter 3 as `3|a|a|5|b`.
- Text merged into the kept cards: the design took the A.2 comparison sentence, 假设 5–7 in its list and two threats (the 2022 zero-subsidy basis, 1–2 log-point errors); 假设 3 took the A.2 reading of the same-object assumption; `3|a|a|4|a` took the four-column estimates table of Table A.2; `4|b` and `4|c` took **对应** lines to 假设 3 and 假设 5; the tests `4|c|a` and `5|a|a` now also cite 假设 5 and 假设 6; chapters 2 and 3 list their new estimates; the chapter-5 head points to the ladder and to chapter 2.
- The measures `3|a|a|b`, `c`, `d` and `f` now have a one-line summary, **起点** and **内容**. `3|a|a|2|b` now names $\mathcal{F}$ in prose (its equation writes it only in a subscript, so the 变量表 row read as unused).
- One specification ladder remains: `规格：基准` (1) with the variants 不含固定效应, 10 折交叉验证选模, 表 A.2 无固定效应 (with its three fixed-effects variants) and 回溯. Every specification already had its estimating equation (the variants as 补写 equations); none is an IV specification, so no equation was added.

### 4\|a (formal)

```
4|a|a   设定：N 国 J 部门、两层偏好与三种政策工具 (2)        原始设定
├ a  符号表与读法 (new; blocks: 国家与部门, 技术, 劳动供给、政府与贸易逆差, 推导中的辅助符号, 术语)
├ b  设定：概述（§1） (from 4|a|a|1|a, the §1 verbal setting)  原始设定
├ c  设定：部门单位成本指数 (3) (from 4|a|a|2)                ← 4|a|a
│    c|1 假设：Fréchet 生产率 (4) (from 4|a|a|3)              ← 4|a|a, c
├ d  设定：劳动供给、政府与逆差 (from 4|a|a|13|a, A.1; 4|a|a|4 merged in)  ← 4|a|a, c, c|1
│    d|1 假设：补贴先于关税征收 (from 13|a|1)                  ← d
│    d|2 设定：总收入 (A.3) 与最终消费价格指数 (A.4) (from 13|a|2, formerly facet 定义)  ← d, d|1
└ e  设定：校准（2015 年基年） (from 4|a|b, formerly facet 校准与求解)  ← 4|a|a, c, c|1
```

- The settings on the main line (4\|a\|a\|2–4) and in the folded chapters (1\|a, 13\|a with 13\|a\|1–2) left for the setting part, so the main line renumbered: the derivations 5–12 are now 4\|a\|a\|2–9 and the appendix chapter 13 is now `4|a|a|10`. Chapter 1's mechanism chain rose into its Side slot (`4|a|a|1|a`, `1|a|1`, `1|a|1|a`); chapter 10 opens on its derivation chain `10|a`–`10|a|13|a`, and the solution algorithm stays there as `10|b`.
- Deleted `into` `4|a|a|d`: the §3 assumption 4\|a\|a\|4 (trade balance fixed, government net spending returned lump sum), which the A.1 setting restates with symbols. Its fixed-at-base-year statement went into item 3 of `d`, and its remark that §3 shows only the gravity equation into **说明**. It held no display formula.
- Every setting card is in the format **起点** / **设定** (or **假设**) / **直觉** / **说明**. The two symbol tables and two term tables went into the notation card (43 rows, 7 terms), which covers every symbol of every setting and the auxiliary symbols of the derivations ($\pi_{in}^j$, $Exp_i^j$, $\bar r_{ni}^j$, $\Delta$, $q_i^j$, $Z_{in}^j$, $\nu_{in}^j$, $\lambda_i^j$, $\zeta$, $\xi_n^j$, $\kappa_n^{js}$). Each row names the card where a reader meets the symbol first, as the check reads it.
- Statements moved and pointers: `d` dropped the restated countries, sectors and varieties of the setting card; `d|1` dropped its restated exogenous deficit; the calibration `e` dropped the solution-algorithm sentences, which `10|b` states, and points to it in **说明**; it describes the subsidy-rate change in words, since the inline $\hat{\tilde s}_i^j$ was read as two symbols. The setting card names its block order in **说明**. The chapter-10 overview now opens its first part on `10|a`, with a pointer to `d`.
- Definitions added at first use: $U_i$ and $C_i^j(\omega)$ in the setting card; $z_i^j(\omega)$ (with a look-up to `c|1`) in `c`; $Y_i$ (look-up to `d|2`), $X_i^j$ and $X_{in}^j$ in `d`; $P_n$ and $\alpha_n^j$ in `d|2`.

The **结构** sections of the Model Cards 3\|a and 4\|a were rebuilt from the build order (setting part first, then the main line).

### Gate

- `check-settings.mjs rotunno2026industrial/3|a`: `settings: the data tree and the specification ladder are in place`.
- `check-settings.mjs rotunno2026industrial/4|a`: `settings: all in the setting part, as a dependency tree`.
- `check-model.mjs 3|a`: 46 members (8 main, 37 side, 1 off), loose 2; `unanchored` on chapter 5 (`3|a|a|7`), so `self_sufficient` stays false. Left to the restructure.
- `check-model.mjs 4|a`: 40 members (11 main, 29 side), loose 0; `unanchored` on chapter 1 (`4|a|a|1`) and the appendix chapter (`4|a|a|10`), as after stage 1. Left to the restructure.
- `list_broken_links` (agent): empty, before and after the relink.
- Term relink: `{"cards_changed":12,"book":"rotunno2026industrial","links_added":46,"cards_refused":0,"rounds":1,"links_repaired":0,"ok":true,"applied":true}`. Both settings checks and `list_broken_links` were rerun after it and stay clean.

### Open

1. 3\|a: chapter 5 (`3|a|a|7`, Appendix A.2) now holds only its head and the limits card `3|a|a|7|b` (Side slot `a` is free). The head restates the Table A.2 regression with its own display formula ($\alpha,\beta,\gamma_j,\delta_c$ notation), which is kept because it stands nowhere else byte for byte; chapter 2 (`3|a|a|4`) holds the same test's estimates. The restructure decides whether chapter 5 is merged into chapter 2.
2. 3\|a: chapter 2 lists its slopes in the order (1), (4), (2), (3) (`4|b`, `4|c`, `4|d`, `4|e`); a reorder is left to the restructure.
3. 4\|a: the notation card carries a row `$A$` for the appendix equation prefix, because the check reads the `A` of `(A.3)` inside the display formula as a symbol; the formula was not changed.
4. 4\|a: the §1 verbal setting `b` restates the calibration scope (ten countries plus ROW, 20 sectors) that `e` states; the check finds no repeat and it stays as the overview.
5. 4\|a: chapters 1 and 10 are unanchored; the derivations of §3 (`4|a|a|2`–`9`) stand on the main line between them. The restructure builds the spine.

## Stage 3: restructure

Date 2026-11-14, live box, under `zt-model-restructure`, done in one side session by scripts (no subagent, no DeepSeek job, so no DeepSeek cost; the chapter leads were written by hand). Backup: `D:\zt\backups\zt-before-rotunno2026industrial-restructure.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). Moves ran as two `apply_batch` tree batches (4\|a: one batch of 26 items, four of them the creates of the new chapter cards; 3\|a with one reorder in 4\|a: one batch of 4 items), each previewed, then committed under the plan hash; `links_that_will_break` was empty in both previews. Text ran as 25 `edit_card` calls under `-Allow` (23 edits, then the two **结构** sections rebuilt from the edited tree); every written card was read back and compared with the intended text (0 differences). Before each text write a script compared the display formulas and the equation numbers of the old and new bodies, and after the pass a script compared the whole book with the backup: 859 display formulas and 41 `\tag`/`(N)` equation numbers before and after, no difference. The one equation label that left a body is `(A.7)` in the title of a Link line inside the stale **分部** list of chapter 5, which was removed (no formula). No `card_locked` error, no `read_view_changed` error and no failed batch occurred. The Literature tree went from 530 to 534 Cards (four new chapter cards in 4\|a); no Card was deleted. Titles changed on five cards (the chapter 1 and chapter 5 cards, the A.2 test card, the two 命题 cards, now `结果：…`).

### 3\|a (empirical): the evidence spine

Main line: 数据 `3|a|a` → 设计 `|1` → 规格：基准 `|2` → 第 1 章 主要估计 `|3` → 第 2 章 识别检验 `|4` → 第 3 章 稳健性 `|5` → 第 4 章 异质性与回溯结果 `|6`. The paper has no hypothesis here (measurement). Network: chapters 1–4 under the baseline specification.

- Decision on chapter 5 (`3|a|a|7`, Appendix A.2): merged into chapter 2, not kept as a chapter. After stage 2 it held only its head and a limits card, with no estimate or test of its own; the skill asks that a chapter hold at least one estimate or test, and the four Table A.2 estimates and the fixed-effects test already stand in chapter 2, which is the identification test of the same prediction relation. Keeping it as a chapter resting on chapter 2 would have left a chapter whose table of contents points only into another chapter. The head moved as the first Side card of chapter 2 (`3|a|a|4|a`, facet `检验：附录 A.2 的预测检验`, title `检验：GTA 计数外推的补贴变化能复现 NIPO 观测的变化（附录 A.2）`) with its limits card under it (`3|a|a|4|a|b`). It keeps its display formula (the Table A.2 regression in $\alpha,\beta,\gamma_j,\delta_c$ notation) and its estimates table; it now rests on the specification `3|a|a|2|c` and on 假设 3 `3|a|a|1|c` (`依赖`), and `本章`/`本模型` became `本检验`. No Card was deleted.
- Chapter 2's Side branches are in the order of Table A.2: `4|a` the A.2 test, `4|b` the table card, then the slopes `4|c` column (1) 0.594, `4|d` (2) 0.526, `4|e` (3) 0.543, `4|f` (4) 0.407 with its test `4|f|a`. **本章估计** lists them in this order.
- The limits card 覆盖与口径 (former 3\|a\|b) moved under chapter 4 (`3|a|a|6|c`), whose **承上启下** already pointed to it; the two limits cards got one plain reference line each (`见 [[…]]`), so loose fell from 2 to 0.
- **直觉** leads added to the data, design and specification cards (one sentence each, prepended). **结构** rebuilt from the tree (main line and one level under it).

### 4\|a (formal): the intuition spine

```
4|a|a  设定 (setting part as the settings pass left it)
4|a|a|1  第 1 章：文字版本（§1）                         ← 4|a|a, 4|a|a|b
    a 机制 → a|1 结论 → a|1|a 例子 (unchanged)
4|a|a|2  第 2 章：价格指数与引力方程（§3） (new)         ← 4|a|a|c, c|1, d
    a 结果：引力方程 (6)              (proof a|a 最低到岸价格的分布 → a|a|1 价格指数 (5); former 2, 3, 4)
4|a|a|3  第 3 章：变化率形式（§3） (new)                 ← 第 2 章
    a 结果：补贴改变份额的方向 (7)    (proof a|a 变化率形式 (7); former 5, 6)
4|a|a|4  第 4 章：补贴对出口的六项分解（§3） (new)       ← 第 2 章, 第 3 章
    a 结果：出口变化的六项分解 (8)    (proof a|a 对数差 → a|a|1 六项分解 (8); a|b 解读; a|c 例子; former 7, 8, 9)
4|a|a|5  第 5 章：均衡条件（附录 A.1） (former 10)       ← 第 2 章, 4|a|a|d
    a 结果：劳动需求与劳动出清 (A.1)(A.2)  (proof a|a 部门就业 (A.1))
    b 结果：均衡由四个条件决定             (proof b|a 部门产品市场出清 (A.5))
4|a|a|6  第 6 章：变化率系统与求解（附录 A.1） (new)     ← 第 5 章, 第 3 章
    a 结果：价格指数与就业的变化 (A.7)(A.9) (proof a|a (A.6) → (A.7) → (A.8) → (A.9))
    b 结果：变化率系统只需基准份额          (proof b|a (A.10) → (A.11) → (A.12) → (A.13); b|b 传导图)
    c 求解：四个变化率变量的迭代
```

- The §3 derivations (former main-line 4\|a\|a\|2–9) left the main line: three new chapter cards hold the gravity equation, the hat form and the six-term decomposition, each result with its proof chain as a Side branch. On chapter 4 the proof chain is the result's first Side branch, before the reading and the example.
- Decision on the appendix: A.1 stays as chapters of its own, not as proof chains of §3 results. No §3 result states the equilibrium conditions (A.1), (A.2), (A.5) or the hat system (A.6)–(A.13): §3 shows only the gravity equation (as the setting `d` says), so the appendix proves results of its own (the equilibrium proposition and the hat-algebra proposition). It was split by those results into two chapters: chapter 5 (the former A.1 chapter card, equilibrium conditions) and a new chapter 6 (hat system and solution algorithm), because the former single chapter already held two parts (its **分部**) and 18 Cards. Its stale **分部** section was removed from the chapter card; the Model Card holds the parts.
- Every chapter card got **直觉** (a lead of 20+ characters), **本章结果** (pointers `结果：`, `求解：`) and **承上启下** with `依赖` lines to the setting or earlier chapter it builds on, and a 来源 line; chapters 1 and 5 keep their old 问题/概要/关联 text below the new sections (`本卡` → `本章`). This anchored chapters 1 and 5 and the four new chapters. Chapter 1's title now states its mechanism (`第 1 章：补贴吸引资源，规模经济放大降价，形成三类效应`); chapter 5's facet and title read `第 5 章：…`.
- Result facets read `结果：…` (7 Cards; the former `结果` and `命题` facets; the two 命题 titles now start with `结果：`).
- With results now ahead of their proofs, `check-settings` found eight symbols first met in a result card. The result cards now define them in one sentence ($Exp_i^j$, $\bar r_{ni}^j$, $\Delta$ in 4\|a; $Z_{in}^j$, $\nu_{in}^j$ in 6\|a; $\lambda_i^j$, $\xi_n^j$, $\kappa_n^{js}$ in 6\|b), and the notation rows point to those cards.
- The Model Card: **结构** rebuilt from the tree; **分部** rewritten (设定与直觉 from 4\|a\|a; 价格、引力方程与分解（§3） from 第 2 章; 均衡与求解（附录 A.1） from 第 5 章), since two of the old parts started off the main line; its two stale lines to its own chapters (对应 the A.1 chapter, 对照 chapter 1) were dropped. Title, 问题 and 概要 unchanged.

Network (`check-network.mjs`): 设定 → {1, 2, 5}; 2 → 3 → 4; 5 → 6.

### Gate

- `check-model.mjs 3|a`: 46 members (7 main, 39 side), loose 0, no closure, forward or unanchored fault, `self_sufficient` true (was false). `4|a`: 44 members (7 main, 37 side), loose 0, no fault, `self_sufficient` true (was false).
- `check-network.mjs`: `network: clean` for both (advice only: chapter 1 of 4\|a has no `结果：` card, right for the verbal chapter).
- `check-premises.mjs`: 3\|a 2 hits, 4\|a 1 hit, all pointers, kept with this reason:
  - 3\|a: `3|a|a|a` (变量表) and `3|a|a|e` (the A.2 sample) name the column (1) of Table A.2, not equation (1) of the baseline specification.
  - 4\|a: `4|a|a|e` (calibration **说明**) says the solution algorithm computes trade shares with (7) and points to `4|a|a|6|c`; it does not use (7), as after stage 2.
- `check-settings.mjs`: 3\|a `settings: the data tree and the specification ladder are in place`; 4\|a `settings: all in the setting part, as a dependency tree`.
- `list_broken_links` (agent): `{"broken":[]}`. Literature tree 530 → 534 Cards.
- Term relink: `{"links_added":39,"links_repaired":0,"rounds":1,"ok":true,"cards_changed":12,"cards_refused":0,"applied":true,"book":"rotunno2026industrial"}`. All checks above, `list_broken_links` and the formula comparison with the backup were rerun after it and stay as listed.

### Open

1. Step 3 card text was not redrafted: result cards keep their old body (they rest on their last proof card by `依赖`, without the `**为什么**`/`**证明**` sections of the result format), and derivation cards keep their digest format. Chapter 5 keeps its old 概要, which also summarizes the hat system that now forms chapter 6.
2. 3\|a: the A.2 test card `3|a|a|4|a` keeps its own display formula of the Table A.2 regression ($\alpha,\beta,\gamma_j,\delta_c$), beside the ladder's $\kappa,\theta_3,\gamma_j,\eta_i$ notation (stage 2 open item 1); the import stage may decide whether it should cite the ladder instead.
3. 3\|a: the 变量表 row of $\theta_3$ reads `表 A.2 第 (1) 列系数`, although $\theta_3$ is the slope in all four columns.
4. The stage 2 open items 3 (the notation row `$A$`) and 4 (the §1 verbal setting restates the calibration scope) stay.
5. Tree unlocked throughout; no `card_locked` met. Other sessions wrote other books on the box at the same time; no read-view error occurred.

## Stage 4: imports and explanations

Date 2026-11-14, live box, under `zt-model-import` steps 1–8, done in one side session by scripts (no subagent; one DeepSeek job, for the explanation refresh). Backup: `D:\zt\backups\zt-before-rotunno2026industrial-imports.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). Text ran as one `edit_card` call (the premise line on `4|a|a|e`) and one scripted batch of 3 `edit_card` calls under `-Allow` (the import-line wording on 4\|a and the two stage-3 leftovers); before the batch a script compared the display formulas and `\tag` numbers of the old and new bodies, and every written card was read back and compared with the intended text (`same` on all three). After the pass a script compared the whole book with the backup: 534 Cards before and after, 859 display formulas and 48 `\tag` numbers identical, no estimate card changed. No `card_locked`, no `read_view_changed` and no failed batch occurred. Order: 3\|a, then 4\|a. Before any edit, `check` exited 0 and `plan` said `nothing to import` on both heads: the calibration named the measurement only in words (`取自第 2 节的 2015—23 年估计`).

### 3\|a (empirical: subsidy measurement)

- No import. The measurement takes nothing from another model: its data (NIPO, GTA), its specifications and its back-cast are the paper's own, and it tests no theory prediction (no `假说：` part; the paper's §2 is measurement). Its Model Card's `参照 [[rotunno2026industrial]]` (the rates are the source of the policy shock) is a plain reference to the Literature root, no false share. Tolerated 0, false shares 0.
- It now lends `3|a|a|2|d` (the back-cast) with its closure to 4\|a (`lent`).

### 4\|a (formal: the quantitative trade model)

- Decision: the theory imports the measurement block it takes as input, the case "a measurement block a theory uses as input". The calibration `4|a|a|e` item 2 takes the subsidy-rate changes (the change of $\tilde s_i^j$) from the §2 back-cast; that back-cast is the specification `3|a|a|2|d` (the coefficient 35.8 times the GTA count changes, summed over years, giving the amounts by country, sector and year). The block root is the specification, not an estimate card: the estimates `3|a|a|6|a` (China 1.8%) and `6|b` (strategic 1.8% vs 0.9%) are summaries of the back-cast series, and the model uses the whole series, not those numbers. The measure `3|a|a|f` states the same multiplication in words; the specification carries the equation and the rate $r_{iT}^j$, so it was chosen.
- `4|a|a|e` **起点** gained `依赖 [[rotunno2026industrial/3|a|a|2|d]] 的回溯：补贴率变化所用的各国、各部门、各年补贴金额来自这张规格。` (no symbol, so the notation card stays complete).
- Import: `plan` round 1 `单卡 [[3|a|a|2|d]]` (tolerated 0 → 1), round 2 upgraded it to `整块` (tolerated 1 → 0); the closure brings `3|a|a|2` (规格：基准), `3|a|a` (数据) and `3|a|a|1` (设计): 48 members (44 own + 4 shared). The line was reworded: `整块 [[rotunno2026industrial/3|a|a|2|d]]：校准的政策输入，第 2 节回溯的各国、各部门、各年补贴金额，除以 2015 年部门总产出得到补贴率变化`.
- Symbols (step 6): 4\|a keeps its own notation card; the calibration names no symbol of 3\|a, so no `沿用` line. `check-settings` clean.
- No copy: no part of 4\|a restates a 3\|a setting. False shares 0.

### Cross-book blocks

`plan` proposed no cross-book line, and no part of either model rests on another book's Card. Searched by hand: the box holds no other Caliendo–Parro / Ju et al. trade model or Fréchet-productivity block (becker2025division/3\|a\|a\|13\|d\|a has a relative gravity equation (S.10), a derivation of that model's own, not a block 4\|a restates). The cross-book Links (4\|a `对照` acemoglu2025nobel/3\|h\|e\|1 and atkinson2015lectures/17\|b\|a\|b\|4; chapter 5 `对照` gomezcram2026government/3\|i\|a\|13; 3\|a `对应` brandimarti2026reorganizing/10\|a\|7) are comparisons, kept; the 3\|a one is for the evidence dialogue.

### Stage-3 leftovers fixed (no formula change)

1. Chapter 5 `4|a|a|5`: the 问题 dropped its second sentence (whether the system can be written in change form, which is chapter 6's question); the 概要 sentence on (A.6)–(A.13) became `同一系统的变化率形式 (A.6)–(A.13) 不在本章，归第 6 章 [[rotunno2026industrial/4|a|a|6]]。` The inline $\theta^j,\psi^j,\beta_i^j,\gamma_i^{sj}$ of the old sentence went with it (no display formula).
2. 3\|a 变量表 `3|a|a|a`: the $\theta_3$ row now reads `NIPO 观测变化的斜率，表 A.2 四列共同的系数` (was `表 A.2 第 (1) 列系数`). `check-premises` on 3\|a went from 2 to 1 hit.

### Explanation refresh (step 8)

- `explain.mjs plan`: 4\|a 4 Derivation parts in 1 job; 3\|a `nothing to explain`.
- One DeepSeek conversation (`opencode-go/deepseek-v4.1-flash`, effort high, the box's drive model; OpenCode Go account Primary, 8 requests, 131 s, 1 turn, context 66k of 1M; tools: 4 pwsh, 2 read, 1 write; only `out/explain-01.json` was written; no approval was asked): answer `{"done":4,"blocked":0}`. Cost: OpenCode Go subscription, the Harness ledger books 0 CNY; the 2026-11-14 opencode-go day line went from 5,000 to 5,008 calls during the job (cache miss +66,021, cached read +385,152, output +10,855 tokens), matching the job's 8 requests. Conversation 219a3693 deleted, workspace removed. Conversation 3b1d187b was not touched.
- `apply`: `applied 4, refused 0, blocked 0, follow-up jobs 0`. `finish` 4\|a: `explained 4 part(s); Term links changed 3 Card(s), second plan 0; left 0; refused 0` (exit 0); parts 4\|a\|a\|6\|a\|a and \|1–\|3 (the chain (A.6)–(A.9)). `finish` 3\|a: `explained 0 part(s) … left 0; refused 0` (exit 0).

### Gate

- `imports.mjs check`: exit 0 on 3\|a and 4\|a; `plan`: `nothing to import` on both.
- `get_model`: `self_sufficient: true` on both; tolerated 0 and false shares 0 on both; 3\|a 46 parts, lends `3|a|a|2|d` to 4\|a; 4\|a 48 parts, one `整块` import (closure 3\|a\|a\|2, 3\|a\|a, 3\|a\|a\|1).
- `explain.mjs finish`: exit 0 on both (`left 0; refused 0`); a later `plan`: `nothing to explain` on both.
- `check-model.mjs`: 3\|a 46 members `{"main":7,"side":39}`, `relations {"refers":68,"rests-on":23,"illustrates":5}; loose 0; self_sufficient true`; 4\|a 48 members `{"shared":4,"main":7,"side":37}`, `relations {"refers":37,"rests-on":72,"illustrates":3}; loose 0; self_sufficient true`.
- `check-network.mjs`: `network: clean` on both (advice only: chapter 1 of 4\|a has no result card, as at stage 3).
- `check-premises.mjs`: 1 hit each, both pointers kept: 3\|a `3|a|a|e` names column (1) of Table A.2, not equation (1); 4\|a `4|a|a|e` **说明** names (7) for the solution algorithm and points to `4|a|a|6|c` (as at stage 3).
- `check-settings.mjs`: 3\|a `settings: the data tree and the specification ladder are in place`; 4\|a `settings: all in the setting part, as a dependency tree`.
- `list_broken_links` (agent): `{"broken":[]}`.
- Term relink: `{"links_added":4,"applied":true,"cards_refused":0,"links_repaired":0,"book":"rotunno2026industrial","ok":true,"cards_changed":2,"rounds":1}`. All checks above, `list_broken_links` and the formula comparison with the backup were rerun after it and stay as listed.

### Open

1. Denominator: the back-cast `3|a|a|2|d` defines the rate $r_{iT}^j$ over sector value added (as Figure 3), while the calibration `4|a|a|e` item 2 divides the back-cast amounts by 2015 gross output. Both follow the paper; the import takes the amounts, and the import line names the 2015-output division. Not changed.
2. The measure `3|a|a|f` and the specification `3|a|a|2|d` state the same multiplication (35.8 times the GTA count changes, summed); left as stage 2 left them.
3. Stage-3 open items 1 (result and derivation text not redrafted; chapter 5 keeps its old **关联** line naming the Literature notes 9\|a\|4–5 on the hat form and the decomposition), 2 (the A.2 test card's own $\alpha,\beta,\gamma_j,\delta_c$ regression) and 4 (stage-2 items 3 and 4) stay. The A.2 test card was not changed here: it imports nothing, and citing the ladder instead of its own equation would delete a display formula.
4. Tree unlocked throughout; no `card_locked` met. Other sessions wrote other books on the box at the same time; no read-view error occurred.

## Stage 5: illustrate

Date 2026-11-14, live box (owner's request), under `zt-model-illustrate`, done in one side session by scripts. No subagent and no DeepSeek job ran, so there is no DeepSeek cost. Backup: `D:\zt\backups\zt-before-rotunno2026industrial-illustrate.sqlite3` (`VACUUM INTO`, 406 MB, `PRAGMA integrity_check` ok). Only the formal model 4\|a was illustrated; the empirical model 3\|a has no figures (owner, 2026-11-11), and its imported block (`3|a|a|2|d` with its closure) was skipped as an imported part. Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rotunno2026industrial-4_a.mjs` (uncommitted, under `~/.claude`). Before the live write, every figure was rendered locally from the module (a copy of `verify.mjs` that reads the figures from the module, session scratchpad `local.mjs`) in light and dark, and the PNGs were inspected; faults fixed there: a curve label over a note (c), a curve label over its own curve (c\|1), a note over the dashed arrow and another note (d), and two causal-figure labels crossed by the dashed input-price arrow (Model Card part 二). `apply.mjs --write` then wrote 9 Cards (the Model Card and 8 setting cards) in one write, `written 9, errors 0`. No display formula, equation number or text outside the chart and the **直觉** section changed (apply guard). The model has no 定义 part: the former 定义 card became the setting `4|a|a|d|2` at stage 2. The Model Card figure has three parts (`part()`, top-level `data-part`): 一 · 主体与求解次序, 二 · 因果结构, 三 · 模型研究的变化.

### Figures

- Model Card 4\|a (**图**, before **结构**): (一) the agents of a static general equilibrium with no order of moves: the governments set $s_i^j$ and $t_{in}^j$ ($\tau_{in}^j$, $D_i$ given); competitive producers with Fréchet productivities (4) pricing at the unit cost (3) with external scale economies; buyers (consumers by (2), and intermediate users) buying from the cheapest landed source; the labour market ($\bar L_i$ fixed, mobile across sectors, $w_i$ clears); income ($R_i$ lump sum, $Y_i=w_i\bar L_i+R_i+D_i$); the solution order by chapter (2: (5)(6); 3: (7); 4: (8); 5: the four equilibrium conditions; 6: the hat system and the iteration; 1: the §1 verbal version). (二) four rows: elasticities $\theta^j,\psi^j$, subsidy factor, tariff and iceberg, fixed labour and deficit → unit cost (3), landed price, sector price index (5) → export (8), share (6)(7), labour demand (A.1) → real income and welfare, wage and employment (A.2); multilateral resistance from the price index to the share; dashed feedback of wages and sector size, and of input prices, into the unit cost. (三) eight panels: 第 2 章 the subsidy in the augmented productivity $T_i^j(\tilde s_i^j)^{\theta^j}$; 第 3 章 own and others' subsidies; 第 4 章 the six channels and the $\psi^j=0$ case; 第 5 章 labour reallocation; 第 6 章 base shares suffice; 第 1 章 the three effects and welfare, and the China-only example. Each box opens its Card.
- 4\|a setting cards (8), at the end of **说明**: setting card (the country × sector grid with varieties, the two-layer preferences with $\alpha_i^j$ and $\sigma^j$, the three wedges from the producer's cost to the landed price: subsidy lowers, iceberg and tariff raise; $\tau_{ii}^j=1$, static, $\hat x$); b (ten countries plus ROW, 20 sectors with 8 strategic and 1 service, labour and tradable intermediates → competitive sector production with scale economies, the wedges and the transfer, the 2015 base year and the shock years 2015—23, 2018—19, 2025); c (the three factors of (3): scale term, wage term, input term with weights summing to one; unit cost against sector employment for $\psi^j=0$ and $\psi^j>0$, 示意); c\|1 (Fréchet densities for a base, doubled $T_i^j$ and doubled $\theta^j$, 示意; the number line $\theta^j>\max\{\sigma^j-1,1\}$); d (the fixed $\bar L_i$ split across sectors, 示意, no move across countries; tariff revenue minus subsidy outlay → $R_i$, deficit $D_i$, → $Y_i$ (opens d\|2); the four variables determined together and the solution order); d\|1 (subsidy before tariff along one export, the government budget with the lump-sum tax, the Cobb-Douglas split $\alpha_i^j$, 示意); d\|2 ((A.3) as three blocks, $R_i$ as tariff revenue minus subsidy outlay, (A.4) as the weighted merge of sector price indices); e (ICIO 2015 → $\alpha,\beta,\gamma$; Bartelme et al. → $\theta,\psi$; the §2 back-cast (opens `3|a|a|2|d`) → the subsidy-factor change; the ranges $\theta^j$ 2.9–8.9 and $\psi^j$ 0.06–0.22, non-manufacturing $\psi^j=0$; a box opening the algorithm `6|c`).

### 直觉

The **直觉** section was rewritten on all 8 setting cards. Every card had a stage-2 section. These named later equation numbers (d: (A.2), (A.3), (A.5); d\|1: (A.3)–(A.5); d\|2: (A.5)) and the model's parts (`第二部分`, `第三部分`) instead of chapters. The new sections name chapters in words (第 1–6 章), with no Link, no result, no later equation number and no assumption name; they use $TeX$ only for a symbol the card or an earlier setting defines.

### Chart fixes outside the setting part

None. `verify.mjs --model` also linted the digest's own charts in `4|a|a|6|c` (the iteration loop) and `4|a|a|6|b|b` (the transmission chain): 0 faults, so they were not changed.

### Gate

All lines below are the reruns after the Term relink.

- `verify.mjs --model rotunno2026industrial/4|a` (light and dark): `11 chart(s) in 49 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 setting card(s) without a full 直觉`. 0 dead targets. The PNGs, one per part, were inspected.
- `apply.mjs` rerun: `same` for all 9 Cards.
- `check-settings.mjs`: `settings: all in the setting part, as a dependency tree`.
- `check-model.mjs`: `members 48 {"shared":4,"main":7,"side":37}`, `relations {"refers":37,"rests-on":72,"illustrates":3}; loose 0; self_sufficient true`.
- `check-network.mjs`: `network: clean` (advice only: chapter 1 has no `结果：` card, as at stages 3 and 4).
- `check-premises.mjs`: 1 hit, the existing pointer of `4|a|a|e` **说明** to (7) and `4|a|a|6|c` (as at stages 3 and 4); none is in a figure or a 直觉 section.
- `zt-check --cards` on the 9 written Cards: `faults: 3`, all R3 in existing text: the **说明** of the setting card `4|a|a`, the **说明** of `b`, the summary line of `d|2`. None is in a 直觉 section or a chart.
- `list_broken_links` (agent): `{"broken":[]}`, before and after the relink.
- Term relink: `{"cards_changed":7,"links_added":19,"ok":true,"applied":true,"cards_refused":0,"links_repaired":0,"book":"rotunno2026industrial","rounds":1}`; `-PlanOnly` afterwards: `{"ok":true,"cards_refused":0,"applied":false,"book":"rotunno2026industrial","rounds":0,"cards_changed":0,"links_added":0,"links_repaired":0}`.

### Open

1. Stage 7 (literature organize) will renumber addresses. zt 0.63+ rewrites chart `data-zt` targets with the Links on a move, but the module's `head` (`rotunno2026industrial/4|a`, and with it every `A()` address built from it) must be changed to the model's new address, and so must the one hard-coded imported address `${BOOK}/3|a|a|2|d` in the calibration figure if 3\|a moves. Then run `apply.mjs --write` on the new head and `verify.mjs --model` on it, which must show 0 dead targets and `same` on a second `apply.mjs`.
2. The 3 R3 faults (semicolons in the **说明** of `4|a|a` and `b`, and the summary line of `d|2`) predate this pass and were not changed.
3. The stage-4 open items (the back-cast denominator, the duplicate multiplication in `3|a|a|f`, result and derivation text not redrafted) stay.
4. No `card_locked`, no `read_view_changed` and no failed write. Other sessions wrote other books on the box at the same time. Nothing committed (stage brief).

## Stage 6: evidence dialogue

Date 2026-11-14, live box (owner's request), under `zt-evidence-dialogue` steps 1–5, done in one side session by scripts (`dialogue.mjs survey | check`). No subagent ran. Backup: `D:\zt\backups\zt-before-rotunno2026industrial-dialogue.sqlite3` (`VACUUM INTO`, 406 MB, `PRAGMA integrity_check` ok; drive D had 229 GB free). The Terms were relinked at the end of stage 5 (`-PlanOnly` 0), so the survey ran without a first relink. Only the empirical model 3\|a took this pass; the formal model 4\|a is not on the dialogue's other side. No Card was written, and no DeepSeek job ran, so there is no DeepSeek cost.

### Survey

- `survey 3|a`: `{"head":"rotunno2026industrial/3|a","ours":10,"theirs":1516,"pairs":0,"messages":[]}`. The 10 estimates are 3\|a\|a\|3\|a (ΔNS 35.8, s.e. 9.5), 3\|b (MAD about 17), 4\|c–4\|f (Table A.2 slopes 0.594 / 0.526 / 0.543 / 0.407), 5\|a (47.3, s.e. 12.7, no fixed effects), 5\|b (MAD about 20), 6\|a (China 2015—23, 1.8% of value added) and 6\|b (2023, strategic 1.8%, other 0.9%). The estimand Terms are 补贴金额 (1\|a\|bb), 战略部门 (1\|a\|a), 补贴措施 (1\|a\|g), and the book root (the survey's `equiv` takes the source line of each Term Card, as noted in arrocannarsa2026flight Stage 6 Open 3; it forms no pair).
- **No pair, and none was forced.** As in bergin2026exchange, assenza2026louder and arrocannarsa2026flight, the survey pairs on shared Term addresses, widened only by zt-term-sync Links. All 184 Term Cards of the book were read: none has an outbound or inbound Link to another book's Card. The other side was also read in full by text, beyond the Terms: of the 925 Finding Cards of other books, the 63 other empirical model heads and their 591 estimate parts, none names 补贴, 产业政策, 政府援助 or 国家援助 (the same scan finds 关税 in 3 Finding Cards, so the scan reads the bodies). The other books' Cards that name subsidies or industrial policy are Idea, Term, Cited or formal-model Cards (for example ebrill2001modern/8\|f\|a, a formal subsidy-rate model; furceri2026divide and bergin2026exchange Term Cards on 产业政策), none an estimate of the same estimand.
- The book's own Finding Cards (2\|f, 2\|g, 10\|b–d) are not on the other side: the skill pairs an estimate with other empirical models and with the Finding Cards of other books. The relation of 3\|a to them is the book's own and stays as the earlier stages wrote it.
- Pairs surveyed 0, judged 0, written 0. The judged record was not changed (no apply).

### Gate

All lines below are the reruns after the Term relink.

- `dialogue.mjs check`: `{"head":"rotunno2026industrial/3|a","broken":0,"proposed_again":0,"ok":true}` (exit 0).
- No judged pair, so no **对应** line to check.
- `check-settings.mjs`: 3\|a `settings: the data tree and the specification ladder are in place`; 4\|a `settings: all in the setting part, as a dependency tree`.
- `check-model.mjs`: 3\|a `members 46 {"main":7,"side":39}`, `relations {"refers":68,"rests-on":23,"illustrates":5}; loose 0; self_sufficient true`; 4\|a `members 48 {"shared":4,"main":7,"side":37}`, `relations {"refers":37,"rests-on":72,"illustrates":3}; loose 0; self_sufficient true`.
- `list_broken_links` (agent): `{"broken":[]}`, before and after the relink.
- Term relink: `{"links_repaired":0,"book":"rotunno2026industrial","links_added":0,"rounds":0,"cards_refused":0,"cards_changed":0,"applied":false,"ok":true}`.

### Open

1. No cross-book pair: the book's Terms (补贴金额, 补贴措施, 补贴率, 战略部门, …) link to no Term Card of another book, and no other book's Finding Card or empirical estimate names subsidies. After a zt-term-sync pass on the economics shelf, or after another book with subsidy estimates is digested, survey 3\|a again.
2. The stage-5 Open items (head and hard-coded address in the 4\|a figures to update after stage 7, the 3 R3 faults, the stage-4 items) stay.
3. No script fault was found; no skill file changed. No `card_locked`, no `read_view_changed` and no failed read occurred. Nothing committed (stage brief).

## Stage 7: literature organize

Date 2026-11-14, live box (owner's request), under `zt-literature-organize`, done in one side session by scripts (`outline.mjs`, two structure batches through `batch.mjs`, one `leads.mjs` run, one scripted `edit_card` batch for titles, position lines, the root index and the structure card, and one fix round). No subagent and no DeepSeek job ran, so there is no DeepSeek cost. Backup: `D:\zt\backups\zt-before-rotunno2026industrial-organize.sqlite3` (`VACUUM INTO`, `PRAGMA integrity_check` ok). Every batch was previewed first (complete true, refusals none, `links_that_will_break` empty) and then committed under its plan hash. Before the text batch a script compared the display formulas of the old and new bodies (no difference). The tree went from 534 to 535 Cards (one new summary lead, §4). No Card was deleted, and no formula, equation number or estimate changed. Only Cards of rotunno2026industrial were written. No `card_locked`, no `read_view_changed` and no failed batch occurred; the tree was unlocked throughout. Other sessions wrote other books on the box.

### Source divisions

From `D:\zt-digest\rotunno2026industrial\book.zh.md`: the title page and IMF working-paper front matter (title, authors, WP/26/155, disclaimer, 摘要, JEL codes and keywords, acknowledgement footnote); 1 引言; 2 估计补贴 (three run-in subsections that open a paragraph, labelled 2.1 补贴金额与计数之间的关系, 2.2 补贴的回溯, 2.3 估计的补贴因国家和部门而异 on the digest's Cards); 3 模型 (run-in paragraphs 模型假设, 均衡, 贸易效应的分解, 校准, all inside the formal model); 4 结果 (a preamble, `## 4.1`, then 4.2 机制, 4.3 近期关税行动的贸易效应, 4.4 效率与福利含义, which the translation marks as top-level `#` but which are subsections of 4); 5 结论; A 附录 (A.1 量化模型 with 均衡条件, 差分模型, 分解; A.2 补充表格与图形, also marked `#` in the translation). The Markdown has no reference list. The top line takes the numbered sections and the appendix, with the front matter first.

The digest had filed the paper as 10 groups: old 1 front matter with the Term list, the Cited list and the structure Card under it; old 2–4 = §1–§3; old 5 = §4 preamble + 4.1; old 6–8 = 4.2–4.4 as top Cards; old 9 = §5 + A.1 (one top Card for two divisions); old 10 = A.2 as a top Card.

### Final tree (top line and divisions)

```
1   前置页 (old 1, rewrite)               a 文献信息 (old 1|c; a|a 致谢) · b 摘要 (old 1|c|1–7, now its own branch, to JEL) · c 结构卡 (old 1|d)
2   1 引言 (old 2, retitled)              unchanged (2|b chain, findings 2|c–g)
3   2 估计补贴 (old 3, rewrite)           a §2 preamble (old 3|b, 3|b|1)
                                          b 2.1 (old 3|b|2–6; findings b|1|a, b|1|b old 3|c, 3|d)
                                          c 2.2 (old 3|b|7–9, event c|1|a) · d 2.3 (old 3|b|10–13)
                                          e empirical model (old 3|a)
4   3 模型 (old 4, retitled)              a formal model 4|a (unchanged address)
5   4 结果 (new summary, demote)          a §4 preamble (old 5|a) · b 4.1 (old 5; notes b|b chain old 5|a|1–8, findings b|c–k)
                                          c 4.2 (old 6) · d 4.3 (old 7) · e 4.4 (old 8)
6   5 结论 (old 9|a)                      a (old 9|a|1) → a|1 (old 9|a|2)
7   A 附录 (old 9, rewrite)               a A.1 (old 9|a|3 均衡条件 → a|1 差分模型 → a|2 分解)
                                          b A.2 (old 10; findings under the notes they report: e|4|a, e|5|a, e|5|b)
8   术语表 (Term list, from 1|a)
9   参考文献 (Cited list, from 1|b)
```

Batches: one structure batch (21 items, 429 Cards renamed), one batch of 3 items (the A.2 findings), then `leads.mjs` (one demote, three rewrites), then 12 `edit_card` writes and one fix.

### Crossers and how each was settled

- Old 1 held the front matter, the Term list and the Cited list: the two lists went to the tail (`8`, `9`). The abstract chain (old 1\|c\|1–7), which ran on the cover card's Direct line, became its own Side branch `1|b`.
- Old 5 led §4 and 4.1 and spoke for both (`§4–§4.1`): demoted. A new §4 summary took its place. Old 5 is the 4.1 head (`5|b`, retitled, its first sentences on the §4 set-up and its `§4 -` line dropped, its position line and source line rewritten to 4.1). Old 5\|a (`§4`) is the §4 preamble `5|a`; its Direct chain (old 5\|a\|1–8, all `§4.1`) moved under the 4.1 head. Old 6–8 (4.2–4.4, top Cards that are subdivisions) moved under the summary.
- Old 9 was two divisions at once (§5 and A.1), three Cards each. The tie went to the later division: old 9 is the A summary (`7`, rewritten for A.1 and A.2). The §5 Card old 9\|a became the top Card `6`, with old 9\|a\|1–2 as its Side chain. Old 9\|a\|3–5 (A.1) stay under old 9 as the A.1 head `7|a` and its chain. Old 10 (A.2) moved under the A summary as `7|b`.
- Old 3 held one Direct chain across §2's preamble and 2.1–2.3: cut by source line and content into the preamble (`3|a`) and 2.1, 2.2, 2.3 (`3|b`–`3|d`). Old 3\|b\|7 (no source line; the back-cast itself) heads 2.2. The two §2 findings (cross-validation, 47.3 without fixed effects) went under the cross-validation note `3|b|1`.
- Whole units: the empirical model 3\|a moved once, as the last Side branch of the §2 summary (`3|e`, 47 Cards, unchanged in size); the formal model 4\|a stays under the §3 Card at `4|a` (65 Cards). Both span sections (3\|a: §2 and A.2; 4\|a: §1, §3 and A.1) and are filed where the source presents them.

Calls that could go the other way: the run-in subsections of §2 nested as divisions (they are unnumbered in the translation); the three unnumbered parts of A.1 (均衡条件, 差分模型, 分解, one Card each) kept as the A.1 Direct chain under its first Card rather than nested under a new A.1 summary; old 9 given to A by the tie rule (its text was mostly A.1); old 5 demoted rather than rewritten; the abstract chain inside the front matter rather than its own top Card; 3\|e filed as the last Side branch of the §2 summary rather than under 2.1, where its head was first written; the A.2 findings moved behind the notes that report them.

### Summary leads and other text

- `leads.mjs`: new summary `5` (4 结果, demote of old 5, `first` the §4 preamble, `keep` the 4.1 chain and findings); rewrites `1` (前置页), `3` (2 估计补贴), `7` (A 附录). Each has the source's name and main claim as title, one or two paragraphs that walk the subdivisions, `小节索引：`, `在全书中的位置：` and the source line; `leads.mjs` turned Term names into Term uses. The front-matter and §2 summaries keep the old first paragraph; the A summary keeps old 9's A.1 paragraphs, with its inline $3 \times \mathrm{N} \times \mathrm{J} + \mathrm{N}$ copied unchanged.
- Hand edits (one scripted batch): `5|b` (4.1 head, above); `5|e` (4.4: position line now points to 5 结论 `6` and to A.2 `7|b`, which a move had made false, and a source line `§4.4`); `4` and `2` (position lines: `[[5]]` for the §4 results, A.1 `7|a`, 结论 `6`; 引言 is no longer 全书的入口); `3|c` (its inline source line moved to a line of its own). Retitled with the section number: `2` (1 引言), `3|b` (2.1), `3|c` (2.2), `3|d` (2.3), `4` (3 模型), `5|d` (4.3), `5|e` (4.4), `6` (5 结论), `7|a` (A.1 量化模型（均衡条件）). `5|c` (4.2) and `7|b` (A.2) already had their numbers.
- The root index lists the nine top Cards. The structure Card `1|c` lists the seven parts and the two models only (its old model list named 4\|a's chapters 1 and 5 and 3\|a's A.2 test as models, stale since the fold).
- `zt-check --cards` on the root and the 15 written Cards: first run `faults: 1` (R2, a 42-character sentence in `1|c`), split once; second run `faults: 0`, exit 0 (advisory L1/L2/I4 lines only).

### Chart targets

Backup: `D:\zt\backups\zt-before-rotunno2026industrial-chart-targets.sqlite3` (integrity ok). The formal model kept its address `4|a`, so `head` in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rotunno2026industrial-4_a.mjs` stays `rotunno2026industrial/4|a` and the file name stays. The one hard-coded imported target in the calibration figure now reads `${BOOK}/3|e|a|2|d` (was `3|a|a|2|d`), and the header comment records the move. `apply.mjs --write`: `same` for all 9 Cards, `nothing to write`: zt had already rewritten the `data-zt` target with the moves. Gate: `verify.mjs --model rotunno2026industrial/4|a` (light and dark): `11 chart(s) in 49 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 setting card(s) without a full 直觉`; 0 dead targets (`dead-target` is a lint rule).

### Gate

All lines below are the reruns after the Term relink.

- `check.mjs rotunno2026industrial`: top line 1 前置页 (11), 2 1 引言 (34), 3 2 估计补贴 (65), 4 3 模型 (66), 5 4 结果 (81), 6 5 结论 (3), 7 A 附录 (25), 8 Term list (185), 9 Cited list (64); `no fault`. The start snapshot was overwritten by a later outline run in the shared scratch folder, so the comparison was made by hand against the start outline: 534 → 535 Cards (the §4 summary), whole units unchanged (3\|a → 3\|e 47, 4\|a 65, Term list 185, Cited list 64).
- Source-line walk (172 Cards with a source line, whole units excluded): every Card under its own top division, and every second-level branch holds only its own subsection's label (3\|b 2.1, 3\|c 2.2, 3\|d 2.3, 5\|b–e 4.1–4.4, 7\|a A.1, 7\|b A.2). No crosser left.
- `list_broken_links` (agent): `{"broken":[]}`, before and after the relink.
- `check-model.mjs`: `3|e` `members 46 {"main":7,"side":39}`, `relations {"refers":68,"rests-on":23,"illustrates":5}; loose 0; self_sufficient true`; `4|a` `members 48 {"shared":4,"main":7,"side":37}`, `relations {"refers":37,"rests-on":72,"illustrates":3}; loose 0; self_sufficient true` (as at stages 4–6; the shared four are now 3\|e\|a\|2\|d and its closure).
- `check-network.mjs`: `network: clean` on both (advice only: chapter 1 of 4\|a has no result card, as before).
- `check-settings.mjs`: `3|e` `settings: the data tree and the specification ladder are in place`; `4|a` `settings: all in the setting part, as a dependency tree`.
- `imports.mjs check`: exit 0 on both.
- `zt-check --cards` on the written leads, heads, root and structure Card: `faults: 0`, exit 0.
- Term relink: `{"book":"rotunno2026industrial","rounds":1,"applied":true,"cards_refused":0,"links_repaired":0,"links_added":6,"cards_changed":4,"ok":true}`; `-PlanOnly` afterwards: `{"cards_changed":0,"links_added":0,"rounds":0,"cards_refused":0,"links_repaired":0,"book":"rotunno2026industrial","ok":true,"applied":false}`. No relink bug.

## Result

Final top line: 前置页 · 1 引言 · 2 估计补贴 · 3 模型 · 4 结果 · 5 结论 · A 附录 · 术语表 · 参考文献.

Models (final addresses):

- `rotunno2026industrial/4|a`, formal (level 2): the multi-country multi-sector trade model with external economies of scale, 48 members (44 own, 4 imported: the back-cast block `3|e|a|2|d` with its closure), setting card `4|a|a`, chapters `4|a|a|1`–`6` (§1 verbal version, §3, A.1), illustrated (11 charts); filed under the §3 Card.
- `rotunno2026industrial/3|e`, empirical (level 3): the subsidy measurement (NIPO amount–count relation, back-cast, A.2 prediction test), 46 members; filed as the last Side branch of the §2 summary. It lends `3|e|a|2|d` to 4\|a.

All seven stages passed their gates. Open items across the sequence:

1. Restructure step 3 text was not redrafted in 4\|a: result cards keep their old body without **为什么**/**证明**, derivation cards keep their digest format, chapter 5 keeps its old **关联** line on the Literature notes of the hat form (Stages 3–4).
2. The A.2 test card `3|e|a|4|a` keeps its own display formula of the Table A.2 regression ($\alpha,\beta,\gamma_j,\delta_c$) beside the ladder's $\kappa,\theta_3$ notation; the measure `3|e|a|f` and the specification `3|e|a|2|d` state the same multiplication (Stages 2–4).
3. Denominator: the back-cast defines the rate over value added, the calibration divides by 2015 gross output; both follow the paper (Stage 4).
4. The notation row `$A$` in 4\|a, the §1 verbal setting restating the calibration scope, and 3 R3 faults (semicolons) in existing setting text of 4\|a stay (Stages 2, 5).
5. No cross-book evidence pair: survey 3\|e again after a zt-term-sync pass on the economics shelf (Stage 6).
6. The A.1 notes `7|a` keep two plain `另见` lines to 4\|a parts (L2 advisory), and the A.1 parts were not nested under a separate A.1 summary (Stage 7).
7. The illustrate module keeps its file name; only the imported target and the header comment changed (Stage 7). This pass doc is not committed (the stage brief said no commit).

## Follow-up: open items fixed (2026-11-21)

Live box, by the owner's request ("solve them"), one side session, scripts plus `edit_card` (no subagent, no DeepSeek job). Box backup taken by the parent: `D:/zt/backups/zt-before-small-items-2026-11-21.sqlite3`. Only Cards of this book were written; no `card_locked` or `scope_refused` error; no number or estimate changed.

- **Result item 2a (A.2 test card's own notation): fixed.** The source writes no equation for Table A.2 (column heads and note only), so both notations were the digest's. The test card `3|e|a|4|a` now writes the regression in the ladder's notation, $\Delta S_{ij}^{GTA}=\kappa+\theta_3\,\Delta S_{ij}^{NIPO}+\gamma_j+\eta_i+u_{ij}$ (byte-identical to `3|e|a|2|c|c`), names the 变量表 `3|e|a|a`, and says which of $\gamma_j,\eta_i$ each column drops, with Links to `2|c`, `2|c|a`, `2|c|b`. The $\alpha,\beta,\delta_c,\varepsilon_{c,j}$ symbols are gone; no 变量表 row was needed.
- **Result item 2b (the multiplication stated twice): fixed.** The measure `3|e|a|f` (retitled `测量：2023 年的预测补贴变化取自回溯的外推`) no longer states the multiplication. It defines $\Delta S_{ij}^{GTA}$ as the 2023 extrapolated change, says the multiplication (35.8 times the GTA count changes, summed) is written once in the specification `3|e|a|2|d`, and keeps the coefficient's standard error 9.5 with its Link to `3|e|a|3|a`. The **起点** is unchanged.

Cards changed: `3|e|a|4|a`, `3|e|a|f`.

Gate (after the Term relink): `check-settings.mjs` 3\|e `settings: the data tree and the specification ladder are in place`, 4\|a `settings: all in the setting part, as a dependency tree`; `check-model.mjs` 3\|e 46 members, `relations {"refers":72,"rests-on":23,"illustrates":5}; loose 0; self_sufficient true`, 4\|a 48 members, self-sufficient; `check-network.mjs` `network: clean` on both; `check-premises.mjs` 1 hit each, the same pointers as at stage 4; `imports.mjs check` exit 0 on both; `list_broken_links` (agent) `{"broken":[]}`; Term relink `{"links_added":1,"cards_changed":1,"cards_refused":0,"ok":true}`.

Left open: Result items 1, 3, 4, 5, 6 and 7 (not in this brief).

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|e` | empirical | `3\|e\|b` | 2 | 5 |
| `4\|a` | formal | `4\|a\|b` | 9 | 2 |

20 cards in all. Gate: `explain-model.mjs check` 2 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|a|a|5|b|a`: the card's own reason for the absent subsidy factor was false. By the derivation of (A.1) the cost base includes it.
- **The paper's own statement, note added:** `4|a|a|5|b|a`: (A.5) is printed without the subsidy factor (checked in the PDF). The two forms agree when the subsidy is zero.
- **Corrected:** `4|a|a|6|b|a|3`: step 3 called (A.13) the same identity as (A.8). It is not.
- **The paper's own statement, note added:** `4|a|a|6|b|a|3`: (A.13) is printed with a sum over origins (checked in the PDF). From (A.5) and (A.8) it should be the sales of country n summed over destinations.
