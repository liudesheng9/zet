# Post-Digest Model Passes Report: `eaton2002technology`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 14 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work files: `D:\zt-digest\_post\econ40\eaton2002technology\` (`b1.mjs`, `b1.json`, `srcfix-0.json`, `leads.json`, `e3.json`).

Source divisions: abstract, 1 引言, 2 技术、价格与贸易流量模型 (2.1–2.3), 3 贸易、地理与价格：初步考察, 4 均衡投入成本 (4.1–4.4), 5 估计贸易方程 (5.1–5.4), 6 反事实分析 (6.1–6.4; 6.4 has three run-in headings, kept as paragraphs of one chain), 7 结论, 附录 (贸易数据, 价格数据, 地理壁垒代理变量, 制造业就业与工资, 总收入, 替代参数数据), 参考文献.

Final top line (396 Cards before, 398 now: new Cards for §2 and the appendix, no demotes):

| Card | Division | Cards |
|---|---|---|
| `/1` | 1 引言, with the abstract in `/1\|c` and the structure Card `/1\|g` | 13 |
| `/2` | 2 模型 (new Card; §2 `/2\|a`, 2.1 `/2\|c`, 2.2 `/2\|d`, 2.3 `/2\|e`) | 71 |
| `/3` | 3 初步考察 | 76 |
| `/4` | 4 均衡投入成本 (4.1 `/4\|b` to 4.4 `/4\|e`) | 17 |
| `/5` | 5 估计贸易方程 (5.1 `/5\|a` to 5.4 `/5\|d`) | 22 |
| `/6` | 6 反事实分析 (6.1 `/6\|b` to 6.4 `/6\|e`) | 28 |
| `/7` | 7 结论 | 2 |
| `/8` | 附录 (new Card; five data notes `/8\|a` to `/8\|e`) | 7 |
| `/9` | 术语表 | 100 |
| `/10` | 参考文献 | 61 |

Crossers (old group numbers):

- Group 1 held the abstract, §1, §2 and §2.1. Its head became the §1 Card. The §2 and §2.1 notes and the formal model went to a new §2 Card.
- Group 2 held §2.2, §2.3 and §3. The §2.2 and §2.3 chains went to the §2 Card as its subsections. The head became the §3 Card.
- Groups 3, 4 and 5 each held one section as one Direct chain. The chains were cut at the subsection borders, and each subsection now opens a Side branch of its section Card.
- Group 6 held §6.4, §7 and the appendix. The §6.4 chain went to §6. The head became the §7 Card. The appendix notes went to a new appendix Card, one Side branch per data source.
- The empirical model (old `4|b`) starts with figures 1 and 2 of §3 and runs through §5 and the appendix. It is filed under §3, where it starts.
- Every Finding went beside the note that reports it (each note's 印证 line names it).

Call that could go the other way: the empirical model could stand under §5, where most of its estimates are; the rule "file it where it starts" put it under §3.

Models after the move: `/2|b` (formal, old `1|d`), `/3|b` (empirical, old `4|b`).

Leads, all by rewrite: `/1` to `/8` (`/2` and `/8` new Cards), the structure Card `/1|g`, and the root index. `/2`, `/4`, `/5`, `/6` and `/8` have a `小节索引`.

Corrections: the 来源 Links of 20 Findings named the old group Card; they now name the paper. No number or sign in a non-model Card was found to contradict the source. (A first draft of the §3 lead read Table II's range 1.25–3.25 as values of $D_{ni}$; the lead now names Table II only.)

Gates: `check.mjs` reports no fault, only "396 Cards before, 398 now". `zt-check --tree` says "no fault". `term-link` relink and plan: `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 6959). `map.json` (built by `cited\eaton2002technology\mkmap.mjs`) maps each section and subsection and each footnote that has its own Card (footnotes 1–50), and returns to the subsection after each footnote block. 150 place lines retargeted, 6 already right, 0 without a line number, in 60 Cards. Place lines without a `另见` Link: 6 (替代参数数据, 3 Cards), each now links `/8|e`. Gates afterwards: relink and plan `complete` true, `cards_changed` 0, `cards_refused` 0; `zt-check --tree` "no fault".

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Head: `eaton2002technology/2|b` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\eaton2002technology-2_b.mjs`. Writes went through `lockrun.mjs` (tag `ill-D1`).

Figures: 8. The Model Card has three parts: the order of the model with each side's problem; the causal structure (technology, dispersion and barriers through the price parameter to prices, shares, trade, labour and welfare, with the intermediate-input and wage feedback as dashed arrows); the comparative statics. The statics part holds two plots computed from the model's formulas with Table VIII values ($\alpha=0.13$, $\beta=0.21$, $\theta$ on a slider from 3.60 to 12.86): the autarky welfare change of footnote 42 against the home share, and the zero-gravity relative wage (22). A third plot shows the Fig. 3 readings of Denmark and Germany as points only (the card and the figure description give them; no interpolation). Setting Cards: `|a` (quote chain and the lowest quote, 示意 bars), `|a|b` (direct against trans-shipped route, number line), `|a|c` (Fréchet cdf (4), sliders $T_i$ and $\theta$), `|a|d` (cost (14), the $\beta=0.21$ split, the cost–price feedback), `|a|e` (manufacturing spending and the two closures), `|a|f` (the equilibrium as a coupled system, optional for 均衡定义), `|a|g` (tariff split and the revenue share at $t=5\%$). The image of the paper's Fig. 3 in the Model Card and `|a|6|d` stays as it was.

直觉: 6 setting Cards rewritten (`|a`, `|a|b`, `|a|c`, `|a|d`, `|a|e`, `|a|g`). The digest's sections were kept in content; the `|a|b` line that stated a later result now names the chapter only. No 定义 part in this model.

Gates: `zt-check --model --charts`: "8 chart(s) in 51 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key`: 0 of 8 charts faulty. Term-link relink: 4 Cards, 5 Links added; plan: `complete` true, `cards_changed` 0, `cards_refused` 0. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" (three earlier advice lines, unchanged). A rerun of `apply.mjs` prints `same` for all 8 Cards.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 17 | 1 |
| `3\|b` | empirical | `3\|b\|c` | 1 | 5 |

26 cards in all. Gate: `explain-model.mjs check` 2 models, 26 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: 冰山壁垒与三角不等式已在到岸价 (1) 与归一化份额 (12) 两张解读卡中说明（无套利上限 1）
- `3|b|a|3|a`: 零截距矩估计已在 θ=8.28 的解读卡中写出公式并解释
- `3|b|a|3|b`: 含常数项价格回归的衰减（−4.57）已在 θ=8.28 解读卡中比较
- `3|b|a|3|b|a`: 零截距 OLS（−8.03）已在 θ=8.28 解读卡中比较
- `3|b|a|3|b|b`: 分项回归只是符号检验，θ=8.28 解读卡已说明三种估计的来源
- `3|b|a|3|c`: 竞争力方程 OLS 是 2SLS 的对照，θ=8.28 解读卡已比较 3.60 与工资变异
- `3|b|a|3|c|a`: 竞争力方程 2SLS 的 θ=3.60 已在 θ=8.28 解读卡与 直觉 卡中比较
- `3|b|a|3|d`: 价格指标贸易回归 OLS（2.44）是 2SLS 的对照，衰减原因已在 θ=8.28 解读卡说明
- `3|b|a|3|d|a`: 价格 2SLS 的 θ=12.86 已在 θ=8.28 解读卡与 直觉 卡中比较

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** standard errors filled in 7 cards: `3|b|a|5|d` (1.02) and `3|b|a|5|e` (1.21) from Table V; `3|b|a|6|b` (0.16), `3|b|a|6|c` (0.10), `3|b|a|6|d` (0.15), `3|b|a|6|e` (0.13), `3|b|a|6|f` (0.11) from Table III. Each **估计** said 表中没有给出. The same fault was corrected in the Model Card `3|b` result table (rows for `3|b|a|5|e` and `3|b|a|6|c`).
- **Left as it is:** `3|b|a|5|f`, `3|b|a|5|g` (notgiven list) already give the standard errors 0.49 and 1.64 from §5.3; `3|b|a|7|e`–`3|b|a|7|h` are computed Table VI/VII values, and the tables print no standard error.
- **Left as it is:** scan2 entries `3|b|a|6|g`, `3|b|a|6|h`, `3|b|a|6|i`: |value/se| is above 1 and the numbers are Table III standard errors.
